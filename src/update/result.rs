//! The result file: the one reply to a request, written once.

use super::durable::{sync, Durable};
use super::format::{check_id, excerpt, refuse, Fields, FormatError, VERSION};
use super::record::Ended;
use super::request::{usable, MAX_TEXT_BYTES};
use crate::checkpoint::lent;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// A stage of an update; a failed result names one. Its serde form spells the stage as a result
/// file does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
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

/// What a result that failed at the application or the verification states of the target (the
/// parent's D6): the change `applied` or `absent`, by the read whose evidence the result names, or
/// `unread`, with no evidence, where no read stated either. A result that reads `unread` says
/// nothing of the target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Applied,
    Absent,
    Unread,
}

impl Effect {
    const ALL: [Effect; 3] = [Effect::Applied, Effect::Absent, Effect::Unread];

    /// The effect's name as a result file holds it.
    pub fn name(self) -> &'static str {
        match self {
            Effect::Applied => "applied",
            Effect::Absent => "absent",
            Effect::Unread => "unread",
        }
    }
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
    /// The name whose answer counted last; `None` where none counted, which is where the
    /// assignment failed.
    pub answered_by: Option<String>,
    /// What a result that failed at the application or the verification states of the target;
    /// `None` for a completed result and a failed assignment.
    pub effect: Option<Effect>,
    /// The absolute path of the evidence of the verifier's read that completed the update or that
    /// stated the effect; `None` at a failed assignment and where the effect is `unread`. The
    /// file holds the path as text, so [`UpdateResult::write`] refuses a path that is not UTF-8.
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
    effect: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    evidence: Option<&'a str>,
    live_adoption: &'static str,
}

/// The writer reserves this prefix, in any ASCII letter case, for staging files in the result's
/// directory; the request's reader names it in its refusal of a `result` that holds no file name.
pub(crate) const STAGING: &str = ".result-staging-";

/// A working value: a result's text holds at most 64 KiB. The reader reads one byte above it and
/// the parser refuses a longer text by `text`, so the writer, which lays only what the parser
/// accepts, lays no longer text, and each look of `request` at a result, which reads it by
/// [`UpdateResult::read`], refuses none that the runtime laid. A result the runtime lays stays
/// under 26 KiB: its evidence path is one the system opened, of at most 4,096 bytes, each escaped
/// at most six times over, and its id and the name it gives hold letters, digits, `-` and `_`
/// alone, at most 200 bytes each. It is public for the line in which `request` prints it.
pub const RESULT_BYTES: usize = 64 * 1024;

/// A working value: the writer's check of a file that stands at its path reads at most 256 KiB,
/// and a longer file stands as another's. The longest text it checks is a holder's instruction
/// under `assignments`, which holds the request's `change`, so the bound stands above the
/// request's text by the room of the instruction's own lines.
const STANDING_BYTES: usize = 256 * 1024;

/// The room above the request's text bound that the longest instruction may take, beside the
/// request's text: 4,096 bytes twice, the system's bound on a path, for the directories that make
/// the paths in its items `- target: ` and `- result: ` absolute, and 4,096 for the instruction's
/// own lines, with the names and the ids they repeat.
const INSTRUCTION_ROOM: usize = 2 * 4096 + 4096;

const _: () = assert!(STANDING_BYTES >= MAX_TEXT_BYTES + INSTRUCTION_ROOM);
const _: () = assert!(STANDING_BYTES >= RESULT_BYTES);

/// The writer's staging names count up across every write of the process, so no two writes of
/// one process stage under one name, also in two directories that stood at one path in turn.
static NEXT_STAGE: AtomicU64 = AtomicU64::new(0);

/// Whether `path`, as spelled, ends with a file name outside the writer's staging names. A
/// spelling that ends with `/` or `/.` names a directory and holds no result, though
/// [`Path::file_name`] reads a name there. A name is a staging name where it begins with
/// [`STAGING`] in any ASCII letter case, so a directory that folds case joins no result's name to
/// a staging name of the writer's. Not told: a name that a file system's own folding joins to the
/// prefix through a letter outside ASCII, such as `ſ` for `s`.
pub(crate) fn holds_result(path: &Path) -> bool {
    names_a_file(path) && !staging_name(path)
}

/// Whether `path`, as spelled, ends with a file name: not with `/` or `/.`, which name a
/// directory.
pub(crate) fn names_a_file(path: &Path) -> bool {
    path.file_name().is_some_and(|name| {
        let name = name.as_encoded_bytes();
        path.as_os_str().as_encoded_bytes().ends_with(name)
    })
}

/// Whether the final name of `path` begins, in any ASCII case, with the reserved `STAGING`.
pub fn staging_name(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_ascii_lowercase();
    name.as_encoded_bytes().starts_with(STAGING.as_bytes())
}

/// The refusal of a path that [`holds_result`] refuses.
fn no_result_name(path: &Path) -> FormatError {
    let problem = "expected a path that ends with a file name outside the writer's staging prefix";
    FormatError::io(path, io::Error::new(ErrorKind::InvalidInput, problem))
}

/// Opens `path` for a read, a link followed, with no wait on a writer where it is a FIFO, and
/// refuses a handle that is no regular file.
fn open_regular(path: &Path) -> io::Result<File> {
    use rustix::fs::{Mode, OFlags};
    let flags = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let file = File::from(rustix::fs::open(path, flags, Mode::empty())?);
    if file.metadata()?.is_file() {
        Ok(file)
    } else {
        let problem = "expected a regular file, or a link to one";
        Err(io::Error::new(ErrorKind::InvalidInput, problem))
    }
}

/// The refusal of a result's text of `found` bytes, above [`RESULT_BYTES`].
fn too_long(found: impl std::fmt::Display) -> FormatError {
    refuse(
        "text",
        format!("expected at most {RESULT_BYTES} bytes, found {found}"),
    )
}

impl UpdateResult {
    /// Reads the result file at `path` by the request's rules, a repeated field and a string
    /// with a NUL in it refused among them. It also refuses a `failed` outcome
    /// with no `failed_stage` and a `completed` one with one; a `completed` one with no evidence;
    /// an answer where the assignment failed and none where it passed; an effect where the
    /// outcome is `completed` or the assignment failed, and none where the application or the
    /// verification failed; evidence where the assignment failed or the effect is `unread`, and
    /// none where it is `applied` or `absent`; and an evidence path that is not absolute. A path
    /// that ends with `/` or `/.`, or whose file name has the writer's staging prefix in any ASCII
    /// letter case, gets [`FormatError::Io`]: a staging file is no result.
    ///
    /// The reader opens `path` as the caller names it and follows a link to a regular file; an
    /// entry of another type, a link to one among them, gets [`FormatError::Io`] that names the
    /// path, and a FIFO there is refused with no wait on a writer. It reads no further than one
    /// byte above the bound of a result's text, 65,536 bytes: a longer file is refused as its text
    /// is, by `text`, with the bound and the file's whole size. The file is the caller's to name.
    pub fn read(path: &Path) -> Result<Self, FormatError> {
        if !holds_result(path) {
            return Err(no_result_name(path));
        }
        let fail = |source| FormatError::io(path, source);
        let file = open_regular(path).map_err(fail)?;
        let mut bytes = Vec::new();
        let mut head = Read::take(&file, RESULT_BYTES as u64 + 1);
        head.read_to_end(&mut bytes).map_err(fail)?;
        if bytes.len() > RESULT_BYTES {
            return Err(too_long(file.metadata().map_err(fail)?.len()));
        }
        Self::parse(&bytes)
    }

    /// Reads a result from the `bytes` of a file by the rules that [`read`](Self::read) states
    /// for its text, a text of more than 65,536 bytes refused among them, by `text`.
    pub fn parse(bytes: &[u8]) -> Result<Self, FormatError> {
        if bytes.len() > RESULT_BYTES {
            return Err(too_long(bytes.len()));
        }
        let mut fields = Fields::parse(bytes)?;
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
                None => {
                    let problem = format!("unknown stage \"{}\"", excerpt(&stage));
                    return Err(refuse("failed_stage", problem));
                }
            },
            (other, _) => {
                return Err(refuse(
                    "outcome",
                    format!("expected completed or failed, found \"{}\"", excerpt(other)),
                ))
            }
        };
        let answered_by = fields.optional_string("answered_by")?;
        let effect = match fields.optional_string("effect")? {
            None => None,
            Some(effect) => match Effect::ALL.into_iter().find(|e| e.name() == effect) {
                Some(effect) => Some(effect),
                None => {
                    let problem = format!("unknown effect \"{}\"", excerpt(&effect));
                    return Err(refuse("effect", problem));
                }
            },
        };
        let evidence = fields.optional_string("evidence")?.map(PathBuf::from);
        let assignment_failed = outcome == Outcome::Failed(Stage::Assignment);
        if assignment_failed && answered_by.is_some() {
            return Err(refuse("answered_by", "present where the assignment failed"));
        }
        if !assignment_failed && answered_by.is_none() {
            return Err(refuse("answered_by", "missing where the assignment passed"));
        }
        match (outcome, effect) {
            (Outcome::Completed, Some(_)) => {
                return Err(refuse("effect", "present where the outcome is completed"))
            }
            (Outcome::Failed(Stage::Assignment), Some(_)) => {
                return Err(refuse("effect", "present where the assignment failed"))
            }
            (Outcome::Failed(Stage::Application | Stage::Verification), None) => {
                return Err(refuse("effect", "missing where an application started"))
            }
            _ => {}
        }
        if evidence.as_deref().is_some_and(|path| !path.is_absolute()) {
            return Err(refuse("evidence", "expected an absolute path"));
        }
        if outcome == Outcome::Completed && evidence.is_none() {
            return Err(refuse("evidence", "missing where the outcome is completed"));
        }
        if assignment_failed && evidence.is_some() {
            return Err(refuse("evidence", "present where no application started"));
        }
        match (effect, &evidence) {
            (Some(Effect::Unread), Some(_)) => {
                return Err(refuse("evidence", "present where the effect is unread"))
            }
            (Some(Effect::Applied | Effect::Absent), None) => {
                return Err(refuse("evidence", "missing where a read stated the effect"))
            }
            _ => {}
        }
        match fields.string("live_adoption")?.as_str() {
            "pending" => {}
            other => {
                return Err(refuse(
                    "live_adoption",
                    format!("expected pending, found \"{}\"", excerpt(other)),
                ))
            }
        }
        fields.finish()?;
        Ok(UpdateResult {
            id,
            outcome,
            answered_by,
            effect,
            evidence,
        })
    }

    /// Writes the result to `path` once. The writer publishes only results that
    /// [`UpdateResult::read`] accepts. It makes a relative `path` absolute once, at the start,
    /// lays the text under a staging name beside `path`, syncs it, and hard-links it to `path`,
    /// so the directory's filesystem must support hard links. The link fails where an entry
    /// stands at `path`, so a reader sees a whole file or none and a later writer leaves the
    /// first result in place.
    ///
    /// An equal result at `path` counts as written. A different result, a file that fails to
    /// parse as a result, a file of more than 262,144 bytes, which the writer reads no further,
    /// and an entry other than a regular file get [`FormatError::Stands`]. A result whose text
    /// holds more than 65,536 bytes, a path that ends with `/` or `/.`, or a file name with the
    /// staging prefix `.result-staging-` in any ASCII letter case, get their refusal, and nothing
    /// is written.
    ///
    /// Before `Ok`, the writer syncs the result's file and then its directory. `Ok` means that
    /// the result was visible at `path` and that the syncs of its file and of its directory
    /// succeeded in this call. An equal retry that returns `Ok` behind an earlier sync error
    /// does not establish that the earlier publication survives a crash. The writer names the
    /// staging file, the link and the directory by path, so a rename or a replacement of a
    /// directory on the path from the start of the write to its end can leave the result in
    /// another directory than the one synced, or settle on a result in the replacement. For an
    /// equal result, the writer syncs the same open file handle it used to verify equality. The
    /// directory must exist, and its own name in its parent is the caller's to make durable. A
    /// sync error can leave the result at `path` with its durability unconfirmed. A writer that
    /// crashes can leave its staging file behind. The writer syncs no file that the result
    /// names: the evidence file and its directories are the caller's to make durable, ahead of
    /// the return of the activity that reports the evidence, and so ahead of the write.
    ///
    /// The check of the entry at `path` and its open are two steps. A party that writes in the
    /// result's directory can swap a regular file there for a FIFO or a symbolic link between
    /// them; the open can then block on the FIFO or follow the link. The directory is the
    /// caller's, and the writer does not defend it against such a party. It hands 600, its owner's
    /// alone, to [`Self::write_as`], since it has no request: the kernel masks that by the umask,
    /// but not under a default ACL of the directory, under which no final mode is stated here.
    pub fn write(&self, path: &Path) -> Result<(), FormatError> {
        self.write_as(path, 0o600)
    }

    /// [`UpdateResult::write`] with a new file created at `mode`, which goes to the create call
    /// as it is: the kernel masks it by the umask, but not under a default ACL of the directory,
    /// so a caller hands a mode with no bit it masks, as [`modes`](super::modes) gives a
    /// request's. An equal retry reads the file that stands, so a `mode` short of owner read is
    /// refused ahead of the staging file, where no equal result stands to settle.
    pub fn write_as(&self, path: &Path, mode: u32) -> Result<(), FormatError> {
        if !holds_result(path) {
            return Err(no_result_name(path));
        }
        let path = &std::path::absolute(path).map_err(|source| FormatError::io(path, source))?;
        let text = self.render()?;
        // The writer publishes only text that `Self::parse` accepts.
        Self::parse(text.as_bytes())?;
        publish_once(path, &text, mode, &|bytes| self.stands_in(bytes)).map(drop)
    }

    /// Whether `bytes` read as a result equal to this one.
    fn stands_in(&self, bytes: &[u8]) -> bool {
        Self::parse(bytes).is_ok_and(|standing| standing.same_as(self))
    }

    /// Settles an equal result that stands at `path` as [`UpdateResult::write`] does, and writes
    /// nothing: `Ok(true)` behind the syncs of that file and its directory, `Ok(false)` where
    /// nothing stands at `path`, and [`FormatError::Stands`] for another entry, which stays.
    pub(crate) fn settle_standing(&self, path: &Path) -> Result<bool, FormatError> {
        let path = &std::path::absolute(path).map_err(|source| FormatError::io(path, source))?;
        match standing(path, &|bytes| self.stands_in(bytes))? {
            Some(file) => settle(&file, path).map(|()| true),
            None => Ok(false),
        }
    }

    /// Result equality compares evidence paths as written because `Path` equality treats `/a/`
    /// and `/a` as equal.
    fn same_as(&self, other: &Self) -> bool {
        self == other
            && self.evidence.as_deref().map(Path::as_os_str)
                == other.evidence.as_deref().map(Path::as_os_str)
    }

    fn render(&self) -> Result<String, FormatError> {
        let mut text =
            serde_json::to_string_pretty(&self.repr()?).expect("strings and a number serialize");
        text.push('\n');
        Ok(text)
    }

    /// The result's fields in the file's order. An evidence path that is not UTF-8 text is
    /// refused.
    fn repr(&self) -> Result<Repr<'_>, FormatError> {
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
        Ok(Repr {
            version: VERSION,
            id: &self.id,
            outcome,
            failed_stage,
            answered_by: self.answered_by.as_deref(),
            effect: self.effect.map(Effect::name),
            evidence,
            live_adoption: "pending",
        })
    }

    /// The result of the request `id` that ended as `ended`, with `answered_by` the name whose
    /// answer counted last, which a failed assignment leaves out.
    pub fn of(id: &str, answered_by: Option<String>, ended: Ended) -> UpdateResult {
        let (outcome, effect, evidence) = match ended {
            Ok(evidence) => (Outcome::Completed, None, Some(evidence)),
            Err((stage, None)) => (Outcome::Failed(stage), None, None),
            Err((stage, Some(stated))) => {
                let (effect, evidence) = stated.split();
                (Outcome::Failed(stage), Some(effect), evidence)
            }
        };
        UpdateResult {
            id: id.to_owned(),
            outcome,
            answered_by: answered_by.filter(|_| outcome != Outcome::Failed(Stage::Assignment)),
            effect,
            evidence,
        }
    }
}

/// The result as its file holds it, with its fields in the file's order.
impl Serialize for UpdateResult {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let repr = self.repr().map_err(serde::ser::Error::custom)?;
        repr.serialize(serializer)
    }
}

/// Publishes `text` at `path` once, as [`UpdateResult::write`] states it for a result: the text
/// is staged beside `path`, synced and hard-linked, an entry that stands at `path` stays, and
/// the file and its directory are synced before `Ok`. `same` tells whether the bytes of a
/// regular file that stands at `path` count as this text: such a file counts as published, and
/// every other entry gets [`FormatError::Stands`]. `Ok(true)` where this call linked `text` at
/// `path`, and `Ok(false)` where an equal file stood or another writer linked one first.
/// `path` is absolute and its directory exists.
/// The staging file's create call takes `mode` as the caller hands it, and the link keeps the
/// mode the file then has.
pub(crate) fn publish_once(
    path: &Path,
    text: &str,
    mode: u32,
    same: &dyn Fn(&[u8]) -> bool,
) -> Result<bool, FormatError> {
    if let Some(standing) = standing(path, same)? {
        return settle(&standing, path).map(|()| false);
    }
    let staged = stage(path, text, mode)?;
    publish(&staged, path, same)
}

/// Puts `text` at `path` in the place of the entry that stands there: staged and synced beside
/// `path`, renamed into place, and the directory synced before `Ok`. The staging file's create
/// call takes the bits both `mode` and a regular file there hold, that file's as [`lent`] gives them in
/// their directory, `mode` where none stands, and the
/// rename keeps them; another entry, or a lookup that fails, fails ahead of staging. The
/// lookup and the rename are two steps on the path, and an entry that came between is replaced.
pub(crate) fn replace(path: &Path, text: &str, mode: u32) -> Result<(), FormatError> {
    replace_in(path, text, mode, || Ok(()))
}

/// [`replace`], with the rename made under what `turn` gives behind the staged file's sync; where
/// `turn` fails, the staged file goes and nothing is replaced.
pub(crate) fn replace_in<T>(
    path: &Path,
    text: &str,
    mode: u32,
    turn: impl FnOnce() -> Result<T, FormatError>,
) -> Result<(), FormatError> {
    use rustix::fs::{Mode, OFlags};
    let look = OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let held = rustix::fs::open(path, look, Mode::empty()).map(File::from);
    let dir = path.parent().unwrap_or(Path::new("/"));
    let asked = |file: File| Ok((file.metadata()?.is_file(), lent(&file, dir)?));
    let mode = match held.map_err(io::Error::from).and_then(asked) {
        Ok((true, bits)) => bits & mode,
        Ok(_) => return Err(FormatError::stands(path)),
        Err(error) if error.kind() == ErrorKind::NotFound => mode,
        Err(error) => return Err(FormatError::io(path, error)),
    };
    let staged = stage(path, text, mode)?;
    let rename = |_turn| fs::rename(&staged, path).map_err(|e| FormatError::io(path, e));
    if let Err(error) = turn().and_then(rename) {
        let _ = fs::remove_file(&staged);
        return Err(error);
    }
    sync_directory(path)
}

/// Links the staged file to `path`, then removes the staging name on a best-effort basis.
/// If another writer wins the link race, `publish` checks its file with `standing` and
/// settles an equal one. `Ok(true)` where this call's link made the file at `path`.
fn publish(staged: &Path, path: &Path, same: &dyn Fn(&[u8]) -> bool) -> Result<bool, FormatError> {
    let linked = fs::hard_link(staged, path);
    let _ = fs::remove_file(staged);
    match linked {
        Ok(()) => sync_directory(path).map(|()| true),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => match standing(path, same)? {
            Some(standing) => settle(&standing, path).map(|()| false),
            None => Err(FormatError::io(path, error)),
        },
        Err(error) => Err(FormatError::io(path, error)),
    }
}

/// Returns the handle that read a file at `path` whose bytes `same` takes as equal, or `None`
/// where `path` is missing at lookup or open. It returns [`FormatError::Stands`], and leaves the
/// entry in place, for bytes that `same` refuses, a file of more than [`STANDING_BYTES`], of which
/// it reads one byte more and no further, or an entry other than a regular file, a symbolic link
/// among them, since the writer lays regular files alone. It returns an I/O error for any read
/// failure and for lookup or open failures other than `NotFound`. `standing` checks the file type
/// first by path and again on the opened handle.
pub(crate) fn standing(
    path: &Path,
    same: &dyn Fn(&[u8]) -> bool,
) -> Result<Option<File>, FormatError> {
    match fs::symlink_metadata(path) {
        Ok(entry) if entry.is_file() => {}
        Ok(_) => return Err(FormatError::stands(path)),
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(FormatError::io(path, error)),
    }
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(FormatError::io(path, error)),
    };
    let entry = file
        .metadata()
        .map_err(|error| FormatError::io(path, error))?;
    if !entry.is_file() {
        return Err(FormatError::stands(path));
    }
    let mut bytes = Vec::new();
    let mut head = Read::take(&file, STANDING_BYTES as u64 + 1);
    head.read_to_end(&mut bytes)
        .map_err(|error| FormatError::io(path, error))?;
    if bytes.len() <= STANDING_BYTES && same(&bytes) {
        Ok(Some(file))
    } else {
        Err(FormatError::stands(path))
    }
}

/// Writes `text` to a new file beside `path` and returns its path only after the sync
/// of its content succeeds, so the caller links a complete file. A mode short of owner read is
/// refused ahead of the create call, since the writer reads a file that stands at `path` back.
fn stage(path: &Path, text: &str, mode: u32) -> Result<PathBuf, FormatError> {
    usable(path, mode, 0o400)?;
    let (staged, mut file) = loop {
        let n = NEXT_STAGE.fetch_add(1, Ordering::Relaxed);
        let staged = path.with_file_name(format!("{STAGING}{}-{n}", std::process::id()));
        let mut new = File::options();
        match new.write(true).create_new(true).mode(mode).open(&staged) {
            Ok(file) => break (staged, file),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(FormatError::io(&staged, error)),
        }
    };
    let written = file
        .write_all(text.as_bytes())
        .map_err(|error| FormatError::io(&staged, error))
        .and_then(|()| {
            sync(Durable::File {
                path: &staged,
                handle: Some(&file),
            })
        });
    match written {
        Ok(()) => Ok(staged),
        Err(error) => {
            let _ = fs::remove_file(&staged);
            Err(error)
        }
    }
}

/// Syncs the equal result's file through `standing`, the handle that read it, then the parent
/// directory of `path`.
fn settle(standing: &File, path: &Path) -> Result<(), FormatError> {
    sync(Durable::File {
        path,
        handle: Some(standing),
    })?;
    sync_directory(path)
}

/// Syncs the directory that holds `path`: a walk of one level.
pub(crate) fn sync_directory(path: &Path) -> Result<(), FormatError> {
    let directory = path.parent().unwrap_or(Path::new("/"));
    sync(Durable::Directories {
        from: directory,
        upto: directory,
    })
}

#[cfg(test)]
mod tests {
    use super::super::durable::recorder;
    use super::*;

    /// The look of `request` at a result reads at most 65,537 bytes, the bound written by hand
    /// and one more, of an entry of 1 MiB, and refuses it: the kernel's count of the bytes this
    /// thread read, less its own read ahead of the look. Rejects a look that reads the file whole
    /// and then refuses its length (issue 144, C21 of the later round). Passed over where the
    /// kernel keeps no such count.
    #[test]
    fn a_result_past_its_bound_is_read_no_further_than_one_byte_above_it() {
        let dir = unit_dir("read-bound");
        let path = dir.join("result.json");
        fs::write(&path, "x".repeat(1 << 20)).unwrap();
        let counted = || {
            let io = fs::read_to_string("/proc/thread-self/io").ok()?;
            let read = io.lines().find_map(|line| line.strip_prefix("rchar: "))?;
            Some((read.parse::<usize>().unwrap(), io.len()))
        };
        let ahead = counted();
        let read = UpdateResult::read(&path);
        let behind = counted();
        fs::remove_dir_all(&dir).unwrap();
        assert!(read.is_err(), "{read:?}");
        let Some(((ahead, own), (behind, _))) = ahead.zip(behind) else {
            eprintln!("no count of a thread's read bytes here: case passed over");
            return;
        };
        let bytes = behind - ahead - own;
        assert!((65_536..=65_537).contains(&bytes), "{bytes} bytes read");
    }

    /// The standing check's bound reads the longest text it is to check whole (the panel's C5,
    /// the ticket's Risk): a text of the request's text bound and the room of an instruction's
    /// lines, published once and then again, counts as published the second time and stays one
    /// file. The bound is the ticket's figure, 262,144 bytes, written here by hand: a text of
    /// that length, published again, counts as published; a text one byte above it, published
    /// again, stands as another's; and so does a file one byte longer than a text of that length,
    /// whose first 262,144 bytes are the text. Rejects a standing bound below the longest
    /// instruction, such as the result's bound in its place, which takes an instruction that
    /// stands for another's; a bound of another figure; a bound that takes a file at it for
    /// another's; and a check that reads to the bound alone, which takes the head of a longer
    /// file for the text.
    #[test]
    fn the_longest_instruction_stands_as_published_and_one_byte_above_the_bound_as_anothers() {
        let dir = unit_dir("standing-bound");
        let again = |path: &Path, text: &str| {
            publish_once(path, text, 0o600, &|bytes| bytes == text.as_bytes())
        };
        let publish_twice = |name: &str, len: usize| {
            let (path, text) = (dir.join(name), "i".repeat(len));
            again(&path, &text).expect("the first publication");
            again(&path, &text)
        };
        let longest = publish_twice("longest.md", MAX_TEXT_BYTES + INSTRUCTION_ROOM);
        let at = publish_twice("at.md", 262_144);
        let above = publish_twice("above.md", 262_145);
        let longer = dir.join("longer.md");
        fs::write(&longer, "i".repeat(262_145)).unwrap();
        let longer = again(&longer, &"i".repeat(262_144));
        let count = fs::read_dir(&dir).unwrap().count();
        fs::remove_dir_all(&dir).unwrap();
        assert!(longest.is_ok(), "{longest:?}");
        assert!(at.is_ok(), "a text of 262,144 bytes: {at:?}");
        for (case, stands) in [
            ("one byte above the bound", above),
            ("a longer file", longer),
        ] {
            assert!(
                matches!(stands, Err(FormatError::Stands { .. })),
                "{case}: {stands:?}"
            );
        }
        assert_eq!(count, 4, "one file each, and no staging file");
    }

    /// `STANDING` represents `completed()` and supplies the exact bytes `publish` must preserve.
    const STANDING: &str = r#"{"version": 0, "id": "update-7", "outcome": "completed", "answered_by": "tomas", "evidence": "/results/update-7/verify/evidence.md", "live_adoption": "pending"}"#;

    fn completed() -> UpdateResult {
        UpdateResult {
            id: "update-7".into(),
            outcome: Outcome::Completed,
            answered_by: Some("tomas".into()),
            effect: None,
            evidence: Some("/results/update-7/verify/evidence.md".into()),
        }
    }

    /// A new directory of its own under the system's temporary directory, passing over one
    /// that an earlier, interrupted run left under the same name.
    fn unit_dir(name: &str) -> PathBuf {
        let mut n: u64 = 0;
        loop {
            let dir = std::env::temp_dir().join(format!(
                "factory-runtime-unit-{}-{name}-{n}",
                std::process::id()
            ));
            match fs::create_dir(&dir) {
                Ok(()) => return dir,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => n += 1,
                Err(error) => panic!("create {}: {error}", dir.display()),
            }
        }
    }

    /// What `publish_behind` leaves: the publication's end, the text that stands at the path,
    /// the count of the directory's entries, and each sync from the stage on, by the name of
    /// what it synced and whether it went through a handle the writer held.
    struct Behind {
        outcome: Result<bool, FormatError>,
        text: String,
        count: usize,
        synced: Vec<(&'static str, bool)>,
    }

    /// `publish_behind` simulates a competing writer creating `result.json` between `stage` and
    /// `publish`. The sync of index `fail`, counted from the stage's own at 0, fails.
    fn publish_behind(
        name: &str,
        result: &UpdateResult,
        standing: &str,
        fail: Option<usize>,
    ) -> Behind {
        let dir = unit_dir(name);
        let path = dir.join("result.json");
        recorder::start(fail, None);
        let staged = stage(&path, &result.render().unwrap(), 0o600).unwrap();
        fs::write(&path, standing).unwrap();
        let outcome = publish(&staged, &path, &|bytes| result.stands_in(bytes));
        let names = [(&staged, "<staging>"), (&path, "result.json"), (&dir, ".")];
        let synced = recorder::take()
            .iter()
            .map(|call| {
                let named = names.iter().find(|(at, _)| **at == call.path);
                (named.map_or("another path", |(_, name)| name), call.held)
            })
            .collect();
        let text = fs::read_to_string(&path).unwrap();
        let count = fs::read_dir(&dir).unwrap().count();
        fs::remove_dir_all(&dir).unwrap();
        Behind {
            outcome,
            text,
            count,
            synced,
        }
    }

    /// `staging_name` tells the writer's prefix in any ASCII case and at the start of the final
    /// name alone: `.result-staging-1-0`, `.Result-STAGING-1-0` and `.result-staging-notes`, whose
    /// suffix is no number, are reserved, and `record.result-staging-1-0`, which holds the prefix
    /// further in, and `record.json` under a directory of a staging name are free. Rejects a
    /// comparison that heeds case, one that asks the writer's numbers behind the prefix, one that
    /// finds the prefix anywhere in the name, and one that reads the whole path.
    #[test]
    fn a_staging_name_is_told_in_any_letter_case_and_at_the_names_start_alone() {
        let told = |path: &str| staging_name(Path::new(path));
        assert!(told(".result-staging-1-0") && told("out/.Result-STAGING-1-0"));
        assert!(told(".result-staging-notes"), "a suffix that is no number");
        assert!(
            !told("out/record.result-staging-1-0"),
            "the prefix further in"
        );
        assert!(
            !told(".result-staging-1-0/record.json"),
            "a directory's name"
        );
    }

    #[test]
    fn a_different_result_linked_first_stays() {
        let other = UpdateResult {
            outcome: Outcome::Failed(Stage::Verification),
            ..completed()
        };
        let behind = publish_behind("different", &other, STANDING, None);
        assert!(
            matches!(behind.outcome, Err(FormatError::Stands { .. })),
            "{:?}",
            behind.outcome
        );
        assert_eq!(behind.text, STANDING);
        assert_eq!(behind.count, 1, "the staging name is gone");
    }

    /// An equal result that another writer linked first counts as written by the equal retry's
    /// sequence, worked by hand from ticket 42's order: behind its own staging file, the writer
    /// that lost the link syncs the standing file through the handle that read it, then the
    /// directory. Where either of those two syncs fails, so does the publication, with the error
    /// of what it was to sync, and the standing file stays. Rejects a lost link that returns `Ok`
    /// with no sync of the file it settles on, and one that drops a failed sync's error there.
    #[test]
    fn an_equal_result_linked_first_counts_as_written_and_stays() {
        let behind = publish_behind("equal", &completed(), STANDING, None);
        assert!(matches!(behind.outcome, Ok(false)), "{:?}", behind.outcome);
        assert_eq!(behind.text, STANDING);
        assert_eq!(behind.count, 1, "the staging name is gone");
        let by_hand = [("<staging>", true), ("result.json", true), (".", false)];
        assert_eq!(behind.synced, by_hand);
        for (fail, of_the_file) in [(1, true), (2, false)] {
            let behind = publish_behind("equal-fails", &completed(), STANDING, Some(fail));
            let Err(FormatError::Io { path, .. }) = &behind.outcome else {
                panic!("call {fail}: {:?}", behind.outcome)
            };
            assert_eq!(path.ends_with("result.json"), of_the_file, "call {fail}");
            assert_eq!(behind.synced, by_hand[..=fail], "call {fail}");
            assert_eq!(behind.text, STANDING, "call {fail}");
            assert_eq!(behind.count, 1, "call {fail}: the staging name is gone");
        }
    }

    /// A failed assignment's result names nobody, also where a name is handed beside it: the
    /// contract's part 3 has `answered_by` in every result but that one. A failure at a later
    /// stage keeps the name. Rejects an `of` that keeps the name for each end.
    #[test]
    fn a_failed_assignment_names_nobody() {
        let ended = |stage| UpdateResult::of("update-7", Some("ada".into()), Err((stage, None)));
        assert_eq!(ended(Stage::Assignment).answered_by, None);
        let applied = ended(Stage::Application).answered_by;
        assert_eq!(applied.as_deref(), Some("ada"));
    }

    /// A writer whose directory was replaced between its stage and its link must not publish
    /// the stage of a later write that the same process made in the replacement. With a
    /// counter that starts again at 0 on each write, both stages share one name, and the first
    /// writer links the second one's file as its own result.
    #[test]
    fn a_stage_made_in_a_replaced_directory_is_not_linked_by_the_first_writer() {
        let dir = unit_dir("replaced");
        let first_dir = dir.join("out");
        fs::create_dir(&first_dir).unwrap();
        let path = first_dir.join("result.json");
        let first = stage(&path, &completed().render().unwrap(), 0o600).unwrap();
        fs::rename(&first_dir, dir.join("out-moved")).unwrap();
        fs::create_dir(&first_dir).unwrap();
        let other = UpdateResult {
            outcome: Outcome::Failed(Stage::Verification),
            ..completed()
        };
        let second = stage(&path, &other.render().unwrap(), 0o600).unwrap();
        let outcome = publish(&first, &path, &|bytes| completed().stands_in(bytes));
        let linked = path.exists();
        let second_stands = second.exists();
        fs::remove_dir_all(&dir).unwrap();
        assert!(outcome.is_err(), "{outcome:?}");
        assert!(!linked, "no result stands in the replacement");
        assert!(second_stands, "the second stage stays its own writer's");
    }

    /// Staging names left by a crashed writer of this process, at the next numbers the counter
    /// gives, are passed over and left in place.
    #[test]
    fn a_stale_staging_file_beside_the_path_is_passed_over() {
        let dir = unit_dir("stale");
        let next = NEXT_STAGE.load(Ordering::Relaxed);
        let stale: Vec<PathBuf> = (next..next + 64)
            .map(|n| dir.join(format!("{STAGING}{}-{n}", std::process::id())))
            .collect();
        for name in &stale {
            fs::write(name, "left by a crashed writer").unwrap();
        }
        let path = dir.join("result.json");
        let written = completed().write(&path);
        let read = UpdateResult::read(&path);
        let kept = stale
            .iter()
            .all(|name| fs::read_to_string(name).unwrap() == "left by a crashed writer");
        let count = fs::read_dir(&dir).unwrap().count();
        fs::remove_dir_all(&dir).unwrap();
        assert!(written.is_ok(), "{written:?}");
        assert_eq!(read.unwrap(), completed());
        assert!(kept, "the stale files stay as they were");
        assert_eq!(
            count,
            stale.len() + 1,
            "the writer's own staging name is gone"
        );
    }

    /// `replace` by each entry that its lookup can meet, each expected value by hand (issue
    /// #124, decision 5): a directory and a link to a regular file stand, are refused as
    /// `Stands` and stay, the link's target with its bytes; a path below a regular file is
    /// reported as the lookup's I/O error at that path; a missing path takes the text at the
    /// handed 600, which no usual umask narrows; and a regular file at 200 under a handed 600
    /// gives 200, which lacks owner read and is refused ahead of staging, the file kept at 200
    /// with its bytes. No row leaves a staging entry. Rejects a lookup that follows the link,
    /// one that takes a lookup error for a missing entry, and a check of the handed mode alone,
    /// which stages the 200 file's replacement.
    #[test]
    fn replace_bounds_its_mode_by_a_regular_file_and_refuses_any_other_entry() {
        use std::os::unix::fs::PermissionsExt;
        let dir = unit_dir("replace");
        let mode = |path: &Path| fs::symlink_metadata(path).unwrap().permissions().mode() & 0o777;
        fs::create_dir(dir.join("held")).unwrap();
        fs::write(dir.join("target.md"), "# Target\n").unwrap();
        std::os::unix::fs::symlink(dir.join("target.md"), dir.join("link.md")).unwrap();
        fs::write(dir.join("file"), "").unwrap();
        fs::write(dir.join("narrow.md"), "# Narrow\n").unwrap();
        fs::set_permissions(dir.join("narrow.md"), fs::Permissions::from_mode(0o200)).unwrap();
        let ends = [
            "held",
            "link.md",
            "file/below.md",
            "missing.md",
            "narrow.md",
        ]
        .map(|name| replace(&dir.join(name), "# New\n", 0o600));
        let narrow = mode(&dir.join("narrow.md"));
        fs::set_permissions(dir.join("narrow.md"), fs::Permissions::from_mode(0o600)).unwrap();
        let kept = ["target.md", "narrow.md"].map(|name| fs::read_to_string(dir.join(name)));
        let (missing, count) = (
            mode(&dir.join("missing.md")),
            fs::read_dir(&dir).unwrap().count(),
        );
        let link = fs::symlink_metadata(dir.join("link.md"))
            .unwrap()
            .file_type()
            .is_symlink();
        let added = fs::read_to_string(dir.join("missing.md"));
        fs::remove_dir_all(&dir).unwrap();
        let [held, linked, below, made, refused] = ends;
        assert!(matches!(held, Err(FormatError::Stands { .. })), "{held:?}");
        assert!(
            matches!(linked, Err(FormatError::Stands { .. })),
            "{linked:?}"
        );
        assert!(link, "the link stays");
        let below_path = dir.join("file/below.md");
        assert!(
            matches!(&below, Err(FormatError::Io { path, .. }) if *path == below_path),
            "{below:?}"
        );
        made.unwrap();
        assert_eq!((added.unwrap(), missing), ("# New\n".into(), 0o600));
        let text = format!(
            "{}: refused ahead of its creation: the mode 0200 lacks the owner bits 0400 under ",
            dir.join("narrow.md").display()
        );
        let refused = refused
            .expect_err("a mode that lacks owner read")
            .to_string();
        assert!(refused.starts_with(&text), "{refused}");
        assert_eq!(narrow, 0o200, "the narrow file keeps its mode");
        assert_eq!(kept.map(Result::unwrap), ["# Target\n", "# Narrow\n"]);
        // held, target.md, link.md, file, narrow.md and missing.md: no staging entry.
        assert_eq!(count, 6);
    }
}
