//! The result file: the one reply to a request, written once.

use super::format::{check_id, refuse, Fields, FormatError, VERSION};
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// The stage at which an update failed. Its serde form carries it between the runtime's own
/// processes and is no file's format: a result file names a stage as [`UpdateResult::write`]
/// renders it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Assignment,
    Application,
    Verification,
}

impl Stage {
    const ALL: [Stage; 3] = [Stage::Assignment, Stage::Application, Stage::Verification];

    /// The stage's name as a result file holds it.
    pub fn name(self) -> &'static str {
        match self {
            Stage::Assignment => "assignment",
            Stage::Application => "application",
            Stage::Verification => "verification",
        }
    }
}

/// How an update ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Completed,
    Failed(Stage),
}

/// The reply to one request. The file's `live_adoption` is no field of this type: every result
/// file reads `pending`, so no file grants a use of the runtime. The outcome binds the other
/// fields as [`UpdateResult::read`] states; [`UpdateResult::write`] refuses what `read` would
/// refuse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateResult {
    /// The request's id.
    pub id: String,
    pub outcome: Outcome,
    /// The name whose answer was accepted; `None` where nobody answered, which is where the
    /// assignment failed.
    pub answered_by: Option<String>,
    /// The absolute path of the verifier's evidence; `None` where no verification ran, and
    /// possibly where the verification failed.
    pub evidence: Option<PathBuf>,
}

/// The file's fields in the format's order.
#[derive(Serialize)]
struct Repr<'a> {
    version: u64,
    id: &'a str,
    outcome: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    failed_stage: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    answered_by: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    evidence: Option<&'a str>,
    live_adoption: &'static str,
}

/// Tells apart the temporary files of writers in one process.
static TEMPORARY: AtomicU64 = AtomicU64::new(0);

impl UpdateResult {
    /// Reads the result file at `path` by the request's rules. It also refuses a `failed` outcome
    /// with no `failed_stage` and a `completed` one with one; a `completed` one with no evidence;
    /// an answer where the assignment failed and none where it passed; evidence where the update
    /// failed ahead of its verification; and an evidence path that is not absolute.
    pub fn read(path: &Path) -> Result<Self, FormatError> {
        let text = fs::read_to_string(path).map_err(|source| FormatError::io(path, source))?;
        Self::parse(&text)
    }

    fn parse(text: &str) -> Result<Self, FormatError> {
        let mut fields = Fields::parse(text)?;
        let id = fields.string("id")?;
        check_id("id", &id)?;
        let outcome = fields.string("outcome")?;
        let stage = fields.optional_string("failed_stage")?;
        let outcome = match (outcome.as_str(), stage) {
            ("completed", None) => Outcome::Completed,
            ("completed", Some(_)) => {
                return Err(refuse(
                    "failed_stage",
                    "present where the outcome is completed",
                ))
            }
            ("failed", None) => return Err(refuse("failed_stage", "missing")),
            ("failed", Some(stage)) => match Stage::ALL.into_iter().find(|s| s.name() == stage) {
                Some(stage) => Outcome::Failed(stage),
                None => return Err(refuse("failed_stage", format!("unknown stage {stage:?}"))),
            },
            (other, _) => {
                return Err(refuse(
                    "outcome",
                    format!("expected completed or failed, found {other:?}"),
                ))
            }
        };
        let answered_by = fields.optional_string("answered_by")?;
        let evidence = fields.optional_string("evidence")?.map(PathBuf::from);
        let assignment_failed = outcome == Outcome::Failed(Stage::Assignment);
        if assignment_failed && answered_by.is_some() {
            return Err(refuse("answered_by", "present where the assignment failed"));
        }
        if !assignment_failed && answered_by.is_none() {
            return Err(refuse("answered_by", "missing where the assignment passed"));
        }
        if evidence.as_deref().is_some_and(|path| !path.is_absolute()) {
            return Err(refuse("evidence", "expected an absolute path"));
        }
        if outcome == Outcome::Completed && evidence.is_none() {
            return Err(refuse("evidence", "missing where the outcome is completed"));
        }
        if matches!(
            outcome,
            Outcome::Failed(Stage::Assignment | Stage::Application)
        ) && evidence.is_some()
        {
            return Err(refuse("evidence", "present where no verification ran"));
        }
        match fields.string("live_adoption")?.as_str() {
            "pending" => {}
            other => {
                return Err(refuse(
                    "live_adoption",
                    format!("expected pending, found {other:?}"),
                ))
            }
        }
        fields.finish()?;
        Ok(UpdateResult {
            id,
            outcome,
            answered_by,
            evidence,
        })
    }

    /// Writes the result to `path` once, or refuses it by the reader's rules. The text is laid
    /// under a temporary name beside `path`, synced, and linked to `path`. The link fails where a
    /// file stands there, so a reader sees a whole file or none and a later writer never replaces
    /// it. Where a result stands at `path` already, an equal one counts as written and a
    /// different one, or a file that does not read as a result, is refused with
    /// [`FormatError::Stands`]. Before it returns `Ok`, the writer syncs the directory, so the
    /// name stands after a crash too. The directory must exist, and its own name in its parent
    /// is the caller's to make durable. An `Err` other than a refusal can leave the result at
    /// `path`, with its directory's sync unproven; an `Ok` behind such an `Err` rests on the later
    /// sync alone. A writer that crashes can leave its temporary file behind.
    pub fn write(&self, path: &Path) -> Result<(), FormatError> {
        let text = self.render()?;
        // The reader's rules bind the writer: a result the reader would refuse is never written.
        Self::parse(&text)?;
        match self.standing(path)? {
            Standing::Equal => return sync_directory(path),
            Standing::Different => return Err(FormatError::stands(path)),
            Standing::Absent => {}
        }
        let temporary = create_temporary(path, &text)?;
        let linked = fs::hard_link(&temporary, path);
        // The link holds the text now, or it failed; the temporary name goes either way.
        let _ = fs::remove_file(&temporary);
        match linked {
            Ok(()) => sync_directory(path),
            // Another writer linked its result between the check above and the link.
            Err(error) if error.kind() == ErrorKind::AlreadyExists => match self.standing(path)? {
                Standing::Equal => sync_directory(path),
                Standing::Different => Err(FormatError::stands(path)),
                Standing::Absent => Err(FormatError::io(path, error)),
            },
            Err(error) => Err(FormatError::io(path, error)),
        }
    }

    /// What stands at `path`. Bytes that are not UTF-8 read as no result.
    fn standing(&self, path: &Path) -> Result<Standing, FormatError> {
        match fs::read(path) {
            Ok(bytes) => match String::from_utf8(bytes).ok().map(|text| Self::parse(&text)) {
                Some(Ok(standing)) if standing == *self => Ok(Standing::Equal),
                _ => Ok(Standing::Different),
            },
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Standing::Absent),
            Err(error) => Err(FormatError::io(path, error)),
        }
    }

    fn render(&self) -> Result<String, FormatError> {
        let evidence = self
            .evidence
            .as_deref()
            .map(|path| {
                path.to_str()
                    .ok_or_else(|| refuse("evidence", "expected a path that reads as UTF-8 text"))
            })
            .transpose()?;
        let (outcome, failed_stage) = match self.outcome {
            Outcome::Completed => ("completed", None),
            Outcome::Failed(stage) => ("failed", Some(stage.name())),
        };
        let repr = Repr {
            version: VERSION,
            id: &self.id,
            outcome,
            failed_stage,
            answered_by: self.answered_by.as_deref(),
            evidence,
            live_adoption: "pending",
        };
        let mut text = serde_json::to_string_pretty(&repr).expect("strings and a number serialize");
        text.push('\n');
        Ok(text)
    }
}

/// What stands at a result's path.
enum Standing {
    /// No file.
    Absent,
    /// A file that reads equal to the result being written.
    Equal,
    /// Another result, or a file that reads as no result.
    Different,
}

/// Lays `text` into a new file beside `path`, syncs it so it is whole before it is linked, and
/// returns its path. A name that stands already, left by a writer that crashed or held by
/// another, is passed over for the next.
fn create_temporary(path: &Path, text: &str) -> Result<PathBuf, FormatError> {
    let name = path
        .file_name()
        .ok_or_else(|| FormatError::io(path, ErrorKind::InvalidInput.into()))?;
    let (temporary, mut file) = loop {
        let temporary = path.with_file_name(format!(
            ".{}.{}-{}.tmp",
            name.to_string_lossy(),
            std::process::id(),
            TEMPORARY.fetch_add(1, Ordering::Relaxed)
        ));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => break (temporary, file),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(FormatError::io(&temporary, error)),
        }
    };
    match file
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
    {
        Ok(()) => Ok(temporary),
        Err(error) => {
            let _ = fs::remove_file(&temporary);
            Err(FormatError::io(&temporary, error))
        }
    }
}

/// Syncs the directory that holds `path`, so that its name stands after a crash.
fn sync_directory(path: &Path) -> Result<(), FormatError> {
    let directory = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    File::open(directory)
        .and_then(|directory| directory.sync_all())
        .map_err(|error| FormatError::io(directory, error))
}
