//! The request file: one update of a target, as the requester wrote it.

use super::format::{check_id, excerpt, holds_string, refuse, Fields, FormatError};
use super::holders::Holding;
use super::result::{holds_result, names_a_file, STAGING};
use crate::checkpoint::lent;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Component, Path, PathBuf};
use std::{fs, io};

/// The directory of the owners' instructions that the runtime lays beside the result.
pub(crate) const ASSIGNMENTS: &str = "assignments";
/// The directory of the stages' attempts that the runtime lays beside the result.
pub(crate) const RUNS: &str = "runs";
/// The directory of the holds that the runtime lays beside the result: one file a result's path.
pub(crate) const HOLDS: &str = "holds";
/// The name of the application's directory under `runs/<id>/`. The runner numbers each run's
/// directory under it, `attempt-<n>`, so a retry and a run that is still alive never share one.
pub(crate) const APPLY: &str = "apply";
/// The name of the verification's directory under `runs/<id>/`, numbered as the application's.
pub(crate) const VERIFY: &str = "verify";
/// The name of the installs' directory under `runs/<id>/`, numbered as the application's.
pub(crate) const INSTALL: &str = "install";
/// The readers refuse a request's `deadline_seconds` and a limit's `spare_seconds` above 100 years
/// of 365 days each.
pub(crate) const MAX_DEADLINE_SECONDS: u64 = 100 * 365 * 24 * 60 * 60;
pub(crate) const MAX_NAME_BYTES: usize = 200;
/// The one value of a request's `tell`: the duty tells the allocation of its namespace.
const ALLOCATION: &str = "allocation";
/// The reader refuses a request whose text holds more than 192 KiB, counted in UTF-8 bytes: the
/// engine refuses a payload above its limit, and each carried form escapes the text again.
/// Measured on a quote-dense request, the record's read-out as a query's encoded answer already
/// exceeded 1 MiB, the cap on that answer, at 256 KiB at acceptance; at 192 KiB it
/// was 786,757 bytes, leaving 261,819 bytes of that 1 MiB for other record data.
pub(crate) const MAX_TEXT_BYTES: usize = 192 * 1024;
/// The reader refuses a carried path of more than 4,096 bytes: a path the system opened is at
/// most 4,095, and with no bound a client that starts the workflow itself could carry a path that
/// makes a payload larger than its limit whatever the text holds.
const MAX_PATH_BYTES: usize = 4096;

/// The rule of the request's `result` field, which a refusal states with the writer's own
/// staging prefix.
fn result_rule() -> String {
    format!(
        "expected the path of a file whose name does not begin with `{STAGING}` in any letter \
         case, the prefix of the names the runtime stages a result under; a path that ends with \
         `/` or `/.` names a directory"
    )
}

/// A request as the runtime hands it between its processes: the request file's absolute path
/// and its text, as the file gave them. The text keeps its `version`, and [`Request::parse`]
/// alone reads it, so every process holds a request to the one set of rules.
///
/// It encodes as one JSON object with the fields `path` and `text`, and its decoding refuses a
/// field of another name and a missing field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequestFile {
    path: String,
    text: String,
}

impl RequestFile {
    pub(crate) fn new(path: String, text: String) -> Self {
        RequestFile { path, text }
    }
}

/// A request that the reader accepted. Every field holds a value inside the format's rules, and
/// a relative path is resolved against the directory that holds the request file. It has no
/// serde form: between the runtime's processes it travels as its [`RequestFile`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    file: RequestFile,
    id: String,
    scope: String,
    responsibility: String,
    target: PathBuf,
    change: String,
    pair: Option<Holding>,
    duty_deadline_seconds: u64,
    deadline_seconds: u64,
    result: PathBuf,
    tells: bool,
}

impl Request {
    /// Reads the request file at `path` by [`read_text`], and its text by [`Request::parse`].
    /// Ahead of any read it refuses a path that, as spelled, ends with `/` or `/.`, which names a
    /// directory, with [`FormatError::Io`], which names the path as spelled.
    pub fn read(path: &Path) -> Result<Self, FormatError> {
        if !names_a_file(path) {
            let problem = "expected the path of a file; a path that ends with `/` or `/.` names a \
                           directory";
            let source = io::Error::new(io::ErrorKind::InvalidInput, problem);
            return Err(FormatError::io(path, source));
        }
        let (path, text) = read_text(path)?;
        Request::parse(RequestFile { path, text })
    }

    /// The one reader of a request. It refuses a path of `file` that is not absolute or holds a
    /// NUL, as a value of `path`; a text that is not one JSON object, as such, with no field
    /// named; and, each by the field's name, another version, a repeated field, a missing field,
    /// a value of another type, an empty string, a string with a NUL in it and an unknown field.
    /// Ahead of the text's reading it refuses a text of more than 196,608 bytes, by `text`, and a
    /// path of more than 4,096 bytes, by `path`.
    ///
    /// The text's relative paths are read against the directory of the file's path and come out
    /// absolute. `owner` and `successor` are a pair that the request may leave out whole: one
    /// without the other is refused by the missing one's name. `tell` may be left out as well,
    /// and its one value is `allocation`. The values are then held to the
    /// rules in this order: `id`, `scope` and `responsibility` are ids; the target, so read, is
    /// one line of text, since it stands in the instructions as one line; `change` is one line
    /// of text; `owner` and `successor`, where given, are each an id and then of at most 200 bytes, since each names a directory, and
    /// they differ; `duty_deadline_seconds` is below `deadline_seconds`, which is
    /// at most 100 years; the `result` path ends with a file name outside the writer's staging
    /// names, not with `/` or `/.`; the id and the result's file name
    /// hold at most 200 bytes, the bound a transfer's name holds to.
    ///
    /// It reads the path and the text alone: no file, no clock and no working directory, so it
    /// gives one answer in every process and on every replay. The paths' relation to the
    /// runtime's own directories, as they resolve in the file system, is
    /// [`Request::check_paths`]'s.
    pub fn parse(file: RequestFile) -> Result<Self, FormatError> {
        let path = Path::new(&file.path);
        if !path.is_absolute() || !holds_string(&file.path) {
            return Err(refuse(
                "path",
                "expected the request file's absolute path, free of NUL",
            ));
        }
        if file.path.len() > MAX_PATH_BYTES {
            let problem = format!(
                "expected at most {MAX_PATH_BYTES} bytes, found {}",
                file.path.len()
            );
            return Err(refuse("path", problem));
        }
        if file.text.len() > MAX_TEXT_BYTES {
            return Err(too_long(file.text.len()));
        }
        let mut fields = Fields::parse(file.text.as_bytes())?;
        let mut base = path.to_path_buf();
        base.pop();
        let id = fields.string("id")?;
        let scope = fields.string("scope")?;
        let responsibility = fields.string("responsibility")?;
        let target = base.join(fields.string("target")?);
        let change = fields.string("change")?;
        let pair = match (
            fields.optional_string("owner")?,
            fields.optional_string("successor")?,
        ) {
            (Some(owner), Some(successor)) => Some(Holding { owner, successor }),
            (None, None) => None,
            (Some(_), None) => return Err(refuse("successor", "missing beside the owner")),
            (None, Some(_)) => return Err(refuse("owner", "missing beside the successor")),
        };
        let duty_deadline_seconds = fields.seconds("duty_deadline_seconds")?;
        let deadline_seconds = fields.seconds("deadline_seconds")?;
        let result = base.join(fields.string("result")?);
        let tells = match fields.optional_string("tell")?.as_deref() {
            None => false,
            Some(ALLOCATION) => true,
            Some(other) => {
                let problem = format!("expected {ALLOCATION}, found \"{}\"", excerpt(other));
                return Err(refuse("tell", problem));
            }
        };
        fields.finish()?;
        let request = Request {
            file,
            id,
            scope,
            responsibility,
            target,
            change,
            pair,
            duty_deadline_seconds,
            deadline_seconds,
            result,
            tells,
        };
        request.hold_to_rules()?;
        Ok(request)
    }

    /// Refuses values outside the format's rules, each by the field's name, in the order that
    /// [`Request::parse`] states them.
    fn hold_to_rules(&self) -> Result<(), FormatError> {
        check_id("id", &self.id)?;
        check_id("scope", &self.scope)?;
        check_id("responsibility", &self.responsibility)?;
        if self.target.to_string_lossy().contains(['\n', '\r']) {
            let problem = "expected a path that, read against the request's directory, is one line";
            return Err(refuse("target", problem));
        }
        if self.change.contains(['\n', '\r']) {
            return Err(refuse("change", "expected one line of text"));
        }
        if let Some(pair) = &self.pair {
            pair.check()?;
        }
        if self.duty_deadline_seconds >= self.deadline_seconds {
            return Err(refuse(
                "duty_deadline_seconds",
                format!(
                    "expected fewer than deadline_seconds ({}), found {}",
                    self.deadline_seconds, self.duty_deadline_seconds
                ),
            ));
        }
        if self.deadline_seconds > MAX_DEADLINE_SECONDS {
            return Err(refuse(
                "deadline_seconds",
                format!("expected at most {MAX_DEADLINE_SECONDS}, 100 years"),
            ));
        }
        if !holds_result(&self.result) {
            return Err(refuse("result", result_rule()));
        }
        if self.result.to_string_lossy().contains(['\n', '\r']) {
            let problem = "expected a path that, read against the request's directory, is one line";
            return Err(refuse("result", problem));
        }
        let named = [
            ("id", self.id.len()),
            ("result", self.result.file_name().map_or(0, |n| n.len())),
        ];
        for (field, length) in named {
            if length > MAX_NAME_BYTES {
                return Err(refuse(
                    field,
                    format!("expected at most {MAX_NAME_BYTES} bytes"),
                ));
            }
        }
        Ok(())
    }

    /// Holds the request's paths to the three directories that the runtime makes beside the result,
    /// `assignments`, `runs` and `holds`: `result` takes none of the three names and lies in no
    /// directory named `holds`, and `target` lies in none of the three. Both are compared as they
    /// resolve in the file system, so these rules stand outside the reader, behind it.
    /// They tell each name in any ASCII letter case, since a directory can fold its spellings.
    ///
    /// Where `result` holds a `..`, its path up to and including the last `..` must be a
    /// directory that stands: the file system reads `sub/..` as nothing while `sub` does not
    /// stand, and the runtime's later writes make `sub`, so the checks and the writes of one
    /// request would read different files.
    pub fn check_paths(&self) -> Result<(), FormatError> {
        let parts: Vec<Component> = self.result.components().collect();
        if let Some(last) = parts.iter().rposition(|part| *part == Component::ParentDir) {
            let through: PathBuf = parts[..=last].iter().collect();
            // A stat that fails for another cause than a missing directory is a system error.
            let standing = match fs::metadata(&through) {
                Ok(entry) if entry.is_dir() => Ok(()),
                Ok(_) => Err(io::Error::from(io::ErrorKind::NotADirectory)),
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::NotFound
                            | io::ErrorKind::NotADirectory
                            | io::ErrorKind::InvalidFilename
                    ) =>
                {
                    Err(e)
                }
                Err(e) => return Err(FormatError::io(&through, e)),
            };
            if let Err(why) = standing {
                return Err(refuse(
                    "result",
                    format!(
                        "expected {} to be a directory that stands: {why}",
                        through.display()
                    ),
                ));
            }
        }
        let beside = resolved(self.beside());
        let named = |at: &Path, dir: &Path, name: &str| {
            let first = at.strip_prefix(dir).ok().and_then(|at| at.iter().next());
            first.is_some_and(|first| first.eq_ignore_ascii_case(name))
        };
        let above = beside.parent().unwrap_or(&beside);
        if named(&beside, above, HOLDS) {
            return Err(refuse(
                "result",
                format!("expected a directory other than the runtime's {HOLDS} in any letter case"),
            ));
        }
        let result = beside.join(self.result.file_name().unwrap_or_default());
        let target = resolved(&self.target);
        for name in [ASSIGNMENTS, RUNS, HOLDS] {
            let tree = beside.join(name);
            if named(&result, &beside, name) {
                return Err(refuse(
                    "result",
                    format!("expected a name other than the runtime's {name} in any letter case"),
                ));
            }
            if named(&target, &beside, name) {
                return Err(refuse(
                    "target",
                    format!(
                        "expected a path outside {} in any letter case",
                        tree.display()
                    ),
                ));
            }
        }
        Ok(())
    }

    /// The file this request was read from, as it travels between the runtime's processes.
    pub fn file(&self) -> &RequestFile {
        &self.file
    }

    /// The request's id: ASCII letters, digits, `-` and `_` alone.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The path of the target.
    pub fn target(&self) -> &Path {
        &self.target
    }

    /// The change to the target, one line of text.
    pub fn change(&self) -> &str {
        &self.change
    }

    /// The scope of the request's address, an id.
    pub fn scope(&self) -> &str {
        &self.scope
    }

    /// The responsibility of the request's address, an id.
    pub fn responsibility(&self) -> &str {
        &self.responsibility
    }

    /// The duty's owner and successor where the request names them; else the address resolves
    /// them.
    pub fn pair(&self) -> Option<&Holding> {
        self.pair.as_ref()
    }

    /// The duty's deadline, in whole seconds from the moment the request is accepted.
    pub fn duty_deadline_seconds(&self) -> u64 {
        self.duty_deadline_seconds
    }

    /// The request's deadline, in whole seconds from the moment the request is accepted; above the
    /// duty's deadline and at most 100 years.
    pub fn deadline_seconds(&self) -> u64 {
        self.deadline_seconds
    }

    /// The path of the result file.
    pub fn result(&self) -> &Path {
        &self.result
    }

    /// Whether the duty tells the allocation of its namespace each change of its summary: the
    /// request holds `tell`.
    pub fn tells(&self) -> bool {
        self.tells
    }

    /// Whether `path` names the result's entry: its parent directory, as a writer of `path`
    /// reaches it, is the result's by device and inode, and its final name is the result's by
    /// `Request::one_name` under the directory's rule, or finds, no link followed, the standing
    /// result of one link. Where the names are one without regard to case a failed lookup, or a
    /// parent that is no directory, is the error, but for a result's directory plainly absent.
    pub fn is_result(&self, path: &Path) -> io::Result<bool> {
        // The trailing separator that `join("")` adds asks the kernel for a directory.
        let id = |dir: &Path| fs::metadata(dir.join("")).map(|dir| (dir.dev(), dir.ino()));
        let at = |path: &Path| fs::symlink_metadata(path).map(|f| (f.dev(), f.ino(), f.nlink()));
        let parent = path.parent().filter(|dir| !dir.as_os_str().is_empty());
        let dir = parent.unwrap_or(Path::new("."));
        let same = path.file_name() == self.result.file_name();
        let near = Self::one_name(path, &self.result, true);
        let alone = matches!((at(path), at(&self.result)), (Ok(a), Ok(b)) if a == b && a.2 == 1);
        let shared = id(dir).and_then(|out| match id(self.beside()) {
            Err(e) if e.kind() == io::ErrorKind::NotFound && absent(self.beside()) => Ok(false),
            at => Ok(at? == out),
        });
        Ok(shared.or_else(|e| if near { Err(e) } else { Ok(false) })?
            && (same || alone || near && Self::one_name(path, &self.result, folds(dir)?)))
    }

    /// Whether the final names of `a` and `b`, two entries of one directory, are one name: equal
    /// as bytes, or, where the directory's rule `folds` case, equal by `str::to_lowercase`; a name
    /// that is not UTF-8 compares as bytes. Not told: a pair that the file system's own folding
    /// joins and lowercasing does not, such as two normal forms of one letter.
    pub fn one_name(a: &Path, b: &Path, folds: bool) -> bool {
        let lower = |path: &Path| path.file_name()?.to_str().map(str::to_lowercase);
        a.file_name() == b.file_name() || folds && lower(a).is_some_and(|a| lower(b) == Some(a))
    }

    /// The result's directory, in which the runtime lays its three trees.
    pub(crate) fn beside(&self) -> &Path {
        self.result.parent().unwrap_or(Path::new("/"))
    }

    /// The tree, `ASSIGNMENTS`, `RUNS` or `HOLDS`, holding the resolved `at` beside the resolved
    /// `beside`.
    fn tree_of(at: &Path, beside: &Path) -> Option<&'static str> {
        let tree = |name: &&str| at.starts_with(beside.join(name));
        [ASSIGNMENTS, RUNS, HOLDS].into_iter().find(tree)
    }

    /// Whether `out`, its directory made absolute and resolved, its name as given, is in a tree;
    /// an error where its directory has no absolute path, or, outside the trees, does not resolve.
    pub fn in_trees(&self, out: &Path) -> io::Result<bool> {
        let dir = out.parent().filter(|dir| !dir.as_os_str().is_empty());
        let dir = std::path::absolute(dir.unwrap_or(Path::new(".")))?;
        let at = resolved(&dir).join(out.file_name().unwrap_or_default());
        Self::tree_of(&at, &resolved(self.beside()))
            .map_or_else(|| dir.canonicalize().map(|_| false), |_| Ok(true))
    }

    /// `runs/<id>` beside the result file groups attempts by stage.
    pub fn runs(&self) -> PathBuf {
        self.beside().join(RUNS).join(&self.id)
    }

    /// `assignments` beside the result file: the directory of the owners' instructions.
    pub fn assignments(&self) -> PathBuf {
        self.beside().join(ASSIGNMENTS)
    }

    /// `assignments/<name>/<id>.md` beside the result file: the instruction laid for `name`.
    pub fn instruction(&self, name: &str) -> PathBuf {
        self.assignments()
            .join(name)
            .join(format!("{}.md", self.id))
    }

    /// `holds/<the result's file name>` beside the result file: the hold of the result's path.
    pub fn hold(&self) -> PathBuf {
        let name = self.result.file_name().unwrap_or_default();
        self.beside().join(HOLDS).join(name)
    }

    /// The first instruction of this id that stands under `assignments/` beside the result, under
    /// any name, as a directory listing gives the names; `None` where none stands, also with no
    /// such directory. A listing, an entry or a look at a candidate that fails otherwise is that
    /// path's error; under an entry that is no directory none can stand.
    pub fn standing_instruction(&self) -> Result<Option<PathBuf>, FormatError> {
        use io::ErrorKind::{NotADirectory, NotFound};
        let tree = self.assignments();
        let names = match fs::read_dir(&tree) {
            Err(e) if e.kind() == NotFound => return Ok(None),
            names => names.map_err(|e| FormatError::io(&tree, e))?,
        };
        for name in names {
            let name = name.map_err(|e| FormatError::io(&tree, e))?;
            let path = name.path().join(format!("{}.md", self.id));
            match path.symlink_metadata() {
                Ok(_) => return Ok(Some(path)),
                Err(e) if matches!(e.kind(), NotFound | NotADirectory) => {}
                Err(e) => return Err(FormatError::io(&path, e)),
            }
        }
        Ok(None)
    }

    /// The modes of a new file and of a new directory of this request: [`modes`] of its file and
    /// its text in the result's directory.
    pub fn modes(&self) -> (u32, u32) {
        self.modes_in(self.beside())
    }

    /// [`Request::modes`] of an entry made in `dir`, or where that does not stand in the deepest
    /// directory above it, whose default ACL each one made below it takes. The walk up ends at a
    /// look that fails for another reason than absence, so that [`modes`] asks that directory.
    pub(crate) fn modes_in(&self, dir: &Path) -> (u32, u32) {
        let none = |e: io::Error| e.kind() == io::ErrorKind::NotFound;
        let mut up = dir.ancestors();
        let dir = up.find(|at| !fs::metadata(at).is_err_and(none));
        let dir = dir.unwrap_or(Path::new("/"));
        modes(Path::new(&self.file.path), Some(&self.file.text), dir)
    }

    /// Makes `dir` and each directory missing above it at this request's directory mode, as one
    /// lookup by [`Request::modes_in`] ahead of the create call gives it. Where `dir` does not
    /// stand, [`usable`] refuses a mode short of owner `rwx` ahead of the first directory, so a
    /// refused making leaves none; where it stands, no mode is judged.
    pub(crate) fn make(&self, dir: &Path) -> Result<(), FormatError> {
        let (_, dirs) = self.modes_in(dir);
        fs::metadata(dir).map_or_else(|_| usable(dir, dirs, 0o700), |_| Ok(()))?;
        let made = fs::DirBuilder::new().mode(dirs).recursive(true).create(dir);
        made.map_err(|e| FormatError::io(dir, e))
    }
}

/// The modes, a file's and then a directory's, at which the runtime creates an entry for the
/// request whose file stands at `request` with the accepted `text`, by that file at this call.
/// Only an absolute path that resolves to a regular file, opened with no wait on a writer, whose
/// handle is a regular file and gives the text's bytes and then its end, lends its bits: a file
/// takes its read and write bits and owner read, and no execute bit; a directory takes owner `rwx`
/// and its group and other bits, with search where read stands. A file with an extended ACL, or
/// whose ACL cannot be asked for through that handle, lends its owner's bits alone, unless `dir`,
/// the directory in which the entry is made, holds a default ACL. Any other path, file or text, a
/// missing text and a failed open or read among them, gives 600 and 700. A link is followed, as
/// the reader follows it; one of a process's own, such as `/dev/stdin`, resolves in the calling
/// process. Neither mode holds
/// a bit that the calling thread's umask masks, as `/proc/thread-self/status` gives it (no group
/// or other bit where that gives none): under a parent's default ACL the kernel applies no umask
/// to a create call's mode.
pub fn modes(request: &Path, text: Option<&str>, dir: &Path) -> (u32, u32) {
    use rustix::fs::{Mode, OFlags};
    let eligible = request.is_absolute() && fs::metadata(request).is_ok_and(|f| f.is_file());
    let flags = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let file = eligible.then(|| rustix::fs::open(request, flags, Mode::empty()).ok());
    handed(file.flatten().map(fs::File::from), text, dir)
}

/// The modes that [`modes`] gives for `file`, opened at a request's path, and the request's `text`.
pub(crate) fn handed(file: Option<fs::File>, text: Option<&str>, dir: &Path) -> (u32, u32) {
    let lent = file.zip(text).and_then(|(file, text)| {
        file.metadata().ok().filter(fs::Metadata::is_file)?;
        let bits = lent(&file, dir).ok()?;
        let mut bytes = Vec::new();
        file.take(text.len() as u64 + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        (bytes == text.as_bytes()).then_some(bits)
    });
    let bits = lent.map_or(0o600, |bits| bits | 0o400);
    let status = fs::read("/proc/thread-self/status").unwrap_or_default();
    let kept = !umask_in(&status).unwrap_or(0o077);
    let dirs = 0o700 | bits & 0o077 | (bits & 0o044) >> 2;
    (bits & 0o666 & kept, dirs & kept)
}

/// Refuses `mode`, of a new entry at `path` that the calling thread creates, where it lacks a bit
/// of `owner`: `rwx` of a directory the runtime creates in, read of a file it reads back. It
/// judges the mode handed, and names the mask that [`modes`] took, the umask or the fallback.
pub(crate) fn usable(path: &Path, mode: u32, owner: u32) -> Result<(), FormatError> {
    if mode & owner == owner {
        return Ok(());
    }
    let status = fs::read("/proc/thread-self/status").unwrap_or_default();
    let mask = umask_in(&status).map_or("the fallback mask 0077".into(), |umask| {
        format!("the creating thread's umask {umask:04o}")
    });
    let problem = format!(
        "refused ahead of its creation: the mode {mode:04o} lacks the owner bits {:04o} under {mask}",
        owner & !mode
    );
    let denied = io::Error::new(io::ErrorKind::PermissionDenied, problem);
    Err(FormatError::io(path, denied))
}

/// The calling thread's umask, read and not set; `None` where its `/proc` status gives none.
pub fn umask() -> Option<u32> {
    umask_in(&fs::read("/proc/thread-self/status").unwrap_or_default())
}

/// The umask that the text of a task's `/proc` status states, read as bytes, since the task's
/// name in it need not be UTF-8; `None` where no `Umask:` line holds an octal number.
fn umask_in(status: &[u8]) -> Option<u32> {
    let mut lines = status.split(|byte| *byte == b'\n');
    let mask = lines.find_map(|line| line.strip_prefix(b"Umask:"))?;
    u32::from_str_radix(std::str::from_utf8(mask).ok()?.trim(), 8).ok()
}

/// Whether `dir`, which a lookup did not find, does not stand yet: its first component that does
/// not resolve is no entry at all, no link followed, and no `..` stands behind it.
fn absent(dir: &Path) -> bool {
    let parts: Vec<Component> = dir.components().collect();
    let mut at = PathBuf::new();
    for (n, part) in parts.iter().enumerate() {
        at.push(part);
        if fs::metadata(&at).is_err() {
            let none =
                fs::symlink_metadata(&at).is_err_and(|e| e.kind() == io::ErrorKind::NotFound);
            return none && !parts[n..].contains(&Component::ParentDir);
        }
    }
    false
}

/// Whether directory `dir` folds case: its attribute `FS_CASEFOLD_FL` (`0x4000_0000` in the
/// kernel's `linux/fs.h`, unnamed in `rustix`) by `FS_IOC_GETFLAGS`; where unsupported, no.
fn folds(dir: &Path) -> io::Result<bool> {
    match rustix::fs::ioctl_getflags(fs::File::open(dir)?) {
        Ok(flags) => Ok(flags.bits() & 0x4000_0000 != 0),
        Err(e) if e == rustix::io::Errno::NOTTY || e == rustix::io::Errno::OPNOTSUPP => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// The refusal of a text above [`MAX_TEXT_BYTES`], by the field `text`, with the size `found`.
fn too_long(found: impl std::fmt::Display) -> FormatError {
    let problem = format!("expected at most {MAX_TEXT_BYTES} bytes, found {found}");
    refuse("text", problem)
}

/// The file at `path` as a reader of the runtime takes it: its path made absolute against the
/// working directory, and its text, read whole as UTF-8 text and no further than one byte above
/// the text's bound of 196,608 bytes. A longer file is refused by `text`, with its whole size
/// where a regular file states one; a path that, made absolute, is not UTF-8 text, a failed read
/// and bytes that are not UTF-8 text are refused with [`FormatError::Io`], which names the path.
/// It opens `path` as the caller names it, with no check of its type: a FIFO there blocks the read
/// until a writer opens it, and a symbolic link is followed; the file is the caller's to name. The
/// request's and the limits' files are read by it.
pub fn read_text(path: &Path) -> Result<(String, String), FormatError> {
    let path = std::path::absolute(path).map_err(|source| FormatError::io(path, source))?;
    let Some(name) = path.to_str() else {
        let problem = "the path is not UTF-8 text";
        let source = io::Error::new(io::ErrorKind::InvalidData, problem);
        return Err(FormatError::io(&path, source));
    };
    let fail = |source| FormatError::io(&path, source);
    let mut file = fs::File::open(&path).map_err(fail)?;
    let (mut bytes, limit) = (Vec::new(), MAX_TEXT_BYTES as u64 + 1);
    let mut head = file.by_ref().take(limit);
    head.read_to_end(&mut bytes).map_err(fail)?;
    if bytes.len() > MAX_TEXT_BYTES {
        let size = file.metadata().map_err(fail)?;
        let whole = (size.is_file() && size.len() >= limit).then(|| size.len().to_string());
        return Err(too_long(whole.unwrap_or("more".to_owned())));
    }
    let invalid = |e| fail(io::Error::new(io::ErrorKind::InvalidData, e));
    let text = String::from_utf8(bytes).map_err(invalid)?;
    Ok((name.to_owned(), text))
}

/// `resolved` canonicalizes the longest prefix for which `canonicalize` succeeds, then appends
/// the suffix while folding `.` and `..`. If every prefix fails to canonicalize, `resolved`
/// returns `path` unchanged.
fn resolved(path: &Path) -> PathBuf {
    let parts: Vec<Component> = path.components().collect();
    for cut in (1..=parts.len()).rev() {
        let head: PathBuf = parts[..cut].iter().collect();
        if let Ok(mut out) = head.canonicalize() {
            for part in &parts[cut..] {
                match part {
                    Component::ParentDir => {
                        out.pop();
                    }
                    Component::CurDir => {}
                    other => out.push(other),
                }
            }
            return out;
        }
    }
    path.to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::{handed, modes, umask_in};
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    /// The calculation of the modes on a handle that reads the request's bytes: a file opened
    /// while its owner reads it and then set to 266 still lends its bits, as a read that succeeds
    /// does. By hand, 266 with owner read is 666, and a directory 777 with search where read
    /// stands; umask 022 leaves 644 and 755, the modes handed to the create calls. Rejects a clear
    /// owner read bit taken for a failed read, 600 and 700, and group and other write left to the
    /// kernel's masking, 666 and 777 (issue #124, decision 2). The umask is set in a child.
    #[test]
    fn a_readable_handle_at_266_that_gives_the_requests_bytes_lends_its_bits() {
        const CHILD: &str = "FACTORY_RUNTIME_HANDLE_AT_266";
        if let Some(dir) = std::env::var_os(CHILD) {
            let (dir, request) = (Path::new(&dir), Path::new(&dir).join("request.json"));
            let file = fs::File::open(&request).unwrap();
            fs::set_permissions(&request, fs::Permissions::from_mode(0o266)).unwrap();
            let (files, dirs) = handed(Some(file), Some("{}\n"), dir);
            fs::write(dir.join("found"), format!("{files:o} {dirs:o}")).unwrap();
            return;
        }
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let dir = base.join(format!("factory-runtime-handle-{}", std::process::id()));
        fs::create_dir(&dir)
            .and_then(|()| fs::write(dir.join("request.json"), "{}\n"))
            .unwrap();
        let child = std::process::Command::new("sh")
            .args(["-c", r#"umask 022 && exec "$@""#, "sh"])
            .arg(std::env::current_exe().unwrap())
            .args(["--exact", "update::request::tests::a_readable_handle_at_266_that_gives_the_requests_bytes_lends_its_bits"])
            .env(CHILD, &dir)
            .output()
            .unwrap();
        let found = fs::read_to_string(dir.join("found"));
        fs::remove_dir_all(&dir).unwrap();
        assert!(child.status.success(), "{child:?}");
        assert_eq!(found.unwrap(), "644 755");
    }

    /// A request file at 600 on which an access list names one user, `user::rw-, user:<the
    /// caller>:r--, group::---, mask::r--, other::---`, reads 640: its group bits are the list's
    /// mask and not its group's own entry. By hand that entry is `---`, so the file lends 600 and
    /// 700, at umask 022 in a child. Rejects a lending of the mask as the group's bits, 640 and
    /// 750, under which each entry the runtime creates for the request is open to the group that
    /// the request's own list denied. Skipped where the file system keeps no access list.
    #[test]
    fn a_request_file_with_an_access_list_lends_its_group_no_bit_that_the_list_denied_it() {
        const CHILD: &str = "FACTORY_RUNTIME_LISTED_REQUEST";
        if let Some(dir) = std::env::var_os(CHILD) {
            let (dir, request) = (Path::new(&dir), Path::new(&dir).join("request.json"));
            let read = fs::metadata(&request).unwrap().permissions().mode() & 0o7777;
            let (files, dirs) = modes(&request, Some("{}\n"), dir);
            fs::write(
                dir.join("found"),
                format!("{read:o} lends {files:o} {dirs:o}"),
            )
            .unwrap();
            return;
        }
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let dir = base.join(format!("factory-runtime-listed-{}", std::process::id()));
        let request = dir.join("request.json");
        fs::create_dir(&dir)
            .and_then(|()| fs::write(&request, "{}\n"))
            .and_then(|()| fs::set_permissions(&request, fs::Permissions::from_mode(0o600)))
            .unwrap();
        // The attribute of the list above: its version, then each entry's tag and bits with the
        // id it names.
        let (user, r) = (rustix::process::getuid().as_raw(), 0x4_0000);
        let words = [2, 0x6_0001, !0, r | 2, user, 4, !0, r | 16, !0, 32, !0];
        let acl: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        let none = rustix::fs::XattrFlags::empty();
        if let Err(e) = rustix::fs::setxattr(&request, "system.posix_acl_access", &acl, none) {
            fs::remove_dir_all(&dir).unwrap();
            return eprintln!("acl: skipped: no ACL here: {e}");
        }
        let child = std::process::Command::new("sh")
            .args(["-c", r#"umask 022 && exec "$@""#, "sh"])
            .arg(std::env::current_exe().unwrap())
            .args(["--exact", "update::request::tests::a_request_file_with_an_access_list_lends_its_group_no_bit_that_the_list_denied_it"])
            .env(CHILD, &dir)
            .output()
            .unwrap();
        let found = fs::read_to_string(dir.join("found"));
        fs::remove_dir_all(&dir).unwrap();
        assert!(child.status.success(), "{child:?}");
        assert_eq!(found.unwrap(), "640 lends 600 700");
    }

    /// By hand: a status whose task name is no UTF-8 gives the umask its own line states, 022,
    /// and one with no such line, or with a line that holds no octal number, gives none. Rejects
    /// a reading of the whole text as UTF-8, which gives none for the first (the panel's C1).
    #[test]
    fn a_status_whose_task_name_is_no_utf8_still_gives_its_umask() {
        let status = b"Name:\t\xff\xfe\nUmask:\t0022\nState:\tR (running)\n";
        assert_eq!(umask_in(status), Some(0o022));
        assert_eq!(umask_in(b"Name:\tworker\nState:\tR (running)\n"), None);
        assert_eq!(umask_in(b"Name:\tworker\nUmask:\t0o22\n"), None);
    }
}
