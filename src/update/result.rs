//! The result file: the one reply to a request, written once.

use super::format::{check_id, refuse, Fields, FormatError, VERSION};
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// The stage at which an update failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Assignment,
    Application,
    Verification,
}

impl Stage {
    const ALL: [Stage; 3] = [Stage::Assignment, Stage::Application, Stage::Verification];

    fn name(self) -> &'static str {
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
/// file reads `pending`, so no file grants a use of the runtime.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateResult {
    /// The request's id.
    pub id: String,
    pub outcome: Outcome,
    /// The name whose answer was accepted; `None` where nobody answered.
    pub answered_by: Option<String>,
    /// The path of the verifier's evidence; `None` where no verification ran.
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
    /// Reads the result file at `path` by the request's rules, and also refuses a `failed`
    /// outcome with no `failed_stage` and a `completed` one with no answer or no evidence.
    pub fn read(path: &Path) -> Result<Self, FormatError> {
        let text = fs::read_to_string(path).map_err(|source| FormatError::io(path, source))?;
        Self::parse(&text)
    }

    fn parse(text: &str) -> Result<Self, FormatError> {
        let mut fields = Fields::parse(text)?;
        let id = fields.string("id")?;
        check_id(&id)?;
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
        if outcome == Outcome::Completed && answered_by.is_none() {
            return Err(refuse(
                "answered_by",
                "missing where the outcome is completed",
            ));
        }
        if outcome == Outcome::Completed && evidence.is_none() {
            return Err(refuse("evidence", "missing where the outcome is completed"));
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

    /// Writes the result to `path` once. The text is laid under a temporary name beside `path`
    /// and linked to `path`, which fails where a file stands there, so a reader sees a whole
    /// file or none and a later writer never replaces it. Where a result stands at `path`
    /// already, an equal one counts as written and a different one is refused.
    pub fn write(&self, path: &Path) -> Result<(), FormatError> {
        let text = self.render()?;
        // The reader's rules bind the writer: a result the reader would refuse is never written.
        Self::parse(&text)?;
        if let Some(equal) = self.standing(path)? {
            return if equal {
                Ok(())
            } else {
                Err(FormatError::Stands {
                    path: path.to_path_buf(),
                })
            };
        }
        let name = path
            .file_name()
            .ok_or_else(|| FormatError::io(path, ErrorKind::InvalidInput.into()))?;
        let temporary = path.with_file_name(format!(
            ".{}.{}-{}.tmp",
            name.to_string_lossy(),
            std::process::id(),
            TEMPORARY.fetch_add(1, Ordering::Relaxed)
        ));
        let linked = write_synced(&temporary, &text).and_then(|()| fs::hard_link(&temporary, path));
        // The link holds the text now, or the write failed; the temporary name goes either way.
        let _ = fs::remove_file(&temporary);
        match linked {
            Ok(()) => Ok(()),
            // Another writer linked its result between the check above and the link.
            Err(error) if error.kind() == ErrorKind::AlreadyExists => match self.standing(path)? {
                Some(true) => Ok(()),
                _ => Err(FormatError::Stands {
                    path: path.to_path_buf(),
                }),
            },
            Err(error) => Err(FormatError::io(path, error)),
        }
    }

    /// What stands at `path`: `None` for no file, otherwise whether it reads equal to this result.
    fn standing(&self, path: &Path) -> Result<Option<bool>, FormatError> {
        match fs::read_to_string(path) {
            Ok(text) => Ok(Some(
                Self::parse(&text).is_ok_and(|standing| standing == *self),
            )),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(FormatError::io(path, error)),
        }
    }

    fn render(&self) -> Result<String, FormatError> {
        let evidence =
            match &self.evidence {
                None => None,
                Some(path) => Some(path.to_str().ok_or_else(|| {
                    refuse("evidence", "expected a path that reads as UTF-8 text")
                })?),
            };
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
        let mut text = serde_json::to_string_pretty(&repr).map_err(FormatError::Json)?;
        text.push('\n');
        Ok(text)
    }
}

/// Writes `text` to a new file at `path` and syncs it, so that the file is whole before it is
/// linked.
fn write_synced(path: &Path, text: &str) -> std::io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}
