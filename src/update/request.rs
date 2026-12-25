//! The request file: one update of a target, as the requester wrote it.

use super::format::{check_id, excerpt, holds_string, refuse, Fields, FormatError};
use super::holders::Holding;
use super::result::{holds_result, names_a_file, STAGING};
use crate::checkpoint::lent;
use rustix::fs::{FsWord, PROC_SUPER_MAGIC};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use std::collections::BTreeMap;
use std::ffi::OsStr;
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
        let file = RequestFile { path, text };
        Request::parse(file.clone()).map_err(|e| misnamed(e, &file.text))
    }

    /// The one reader of a request. It refuses a path of `file` that is not absolute or holds a
    /// NUL, as a value of `path`; a text that is not one JSON object, as such, with no field
    /// named; and, each by the field's name, another version, a repeated field, a missing field,
    /// a value of another type, an empty string, a string with a NUL in it and an unknown field.
    /// Ahead of the text's reading it refuses a path of more than 4,096 bytes, by `path`, and then
    /// a text of more than 196,608 bytes, by `text`.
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
    /// They tell each name in any ASCII letter case, since a directory can fold its spellings, and
    /// the `target`'s two [`places`] in the three by `Request::tree_of`, which tells the result's
    /// directory under another spelling as well. A path is read at the place it reaches once what is
    /// missing on it is made, so no later making of the runtime's changes the answer, and one whose
    /// links do not end is refused by the field.
    ///
    /// Where `result` holds a `..`, its path up to and including the last `..` must be a
    /// directory that stands: the file system reads `sub/..` as nothing while `sub` does not
    /// stand, and the runtime's later writes make `sub`, so the checks and the writes of one
    /// request would read different files.
    ///
    /// A lookup on either path that fails otherwise than [`resolved`] reads as absence is
    /// [`FormatError::Io`] with that path: it does not tell that the path lies outside the three.
    pub fn check_paths(&self) -> Result<(), FormatError> {
        self.check_paths_by(folds)
    }

    /// [`Request::check_paths`] for the reply, which writes nothing at the `target`: a lookup on the
    /// `target`'s path that fails is no refusal here, and one on the `result`'s is the error.
    pub(crate) fn check_paths_of_a_reply(&self) -> Result<(), FormatError> {
        self.judge_paths(folds).map(drop)
    }

    /// [`Request::check_paths`], with a directory's rule read by `folds`.
    fn check_paths_by(&self, folds: impl Fn(&Path) -> io::Result<bool>) -> Result<(), FormatError> {
        self.judge_paths(folds)?.map_or(Ok(()), Err)
    }

    /// The judgment of [`Request::check_paths`], with the error of a failed lookup on the `target`'s
    /// path handed back apart from every other refusal and error.
    fn judge_paths(
        &self,
        folds: impl Fn(&Path) -> io::Result<bool>,
    ) -> Result<Option<FormatError>, FormatError> {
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
                Err(e) if endless(&e) => {
                    return Err(refuse("result", "expected a path whose links end"))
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
        let untold = |field: &str, path: &Path, e: io::Error| {
            if endless(&e) {
                return refuse(field, "expected a path whose links end");
            }
            FormatError::io(path, e)
        };
        let beside = resolved(self.beside()).map_err(|e| untold("result", self.beside(), e))?;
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
        let (places, unseen) = match places(&self.target) {
            Ok(places) => (Some(places), None),
            Err(e) if endless(&e) => return Err(untold("target", &self.target, e)),
            Err(e) => (None, Some(untold("target", &self.target, e))),
        };
        let held = places
            .iter()
            .flatten()
            .find_map(|at| Self::tree_of(at, &beside, &folds));
        for name in [ASSIGNMENTS, RUNS, HOLDS] {
            if named(&result, &beside, name) {
                return Err(refuse(
                    "result",
                    format!("expected a name other than the runtime's {name} in any letter case"),
                ));
            }
            if held == Some(name) {
                return Err(refuse(
                    "target",
                    format!(
                        "expected a path outside {} in any letter case",
                        beside.join(name).display()
                    ),
                ));
            }
        }
        Ok(unseen)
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
    /// result. A result of more than one link, as one whose staging name stayed, has another entry
    /// at `path` only where the directory's listing holds the result's final name and `path`'s,
    /// each byte for byte; a name that it does not hold found the file by the directory's folding.
    /// A listing that fails is the error. Where the names are one without regard to case a failed
    /// lookup, a parent that is no directory, or a directory whose rule cannot be read is the
    /// error, but for a result's directory plainly absent; under any name a lookup that fails
    /// otherwise than by [`none_at`] is. The errors of the two directories' lookups and of the
    /// listing name their directory, as does that of a rule that is not told; where the directory
    /// cannot be opened for its rule, the error is the system's as it comes and names none. Not
    /// told: a pending result under a name that `Request::one_name` does not tell.
    pub fn is_result(&self, path: &Path) -> io::Result<bool> {
        self.is_result_by(path, |at| fs::symlink_metadata(at), folds)
    }

    /// [`Request::is_result`], with the entries at `path` and at the result looked up, no link
    /// followed, by `entry`, and each directory's rule read by `folds`. The directory is listed
    /// only where both lookups find one file and the result's counts more than one link.
    fn is_result_by(
        &self,
        path: &Path,
        entry: impl Fn(&Path) -> io::Result<fs::Metadata>,
        folds: impl Fn(&Path) -> io::Result<bool>,
    ) -> io::Result<bool> {
        // Two directories are looked up here and one is listed, so the error says which failed.
        let of =
            |dir: &Path, e: io::Error| io::Error::new(e.kind(), format!("{}: {e}", dir.display()));
        let id = |dir: &Path| identity(dir).map_err(|e| of(dir, e));
        let at = |path: &Path| entry(path).map(|f| ((f.dev(), f.ino()), f.nlink()));
        let parent = path.parent().filter(|dir| !dir.as_os_str().is_empty());
        let dir = parent.unwrap_or(Path::new("."));
        let same = path.file_name() == self.result.file_name();
        let near = Self::one_name(path, &self.result, true);
        // The result's count alone: its writer can remove the staging name between the lookups.
        let links = match (at(path), at(&self.result)) {
            (Ok((a, _)), Ok((b, links))) if a == b => links,
            _ => 0,
        };
        let shared = id(dir).and_then(|out| match id(self.beside()) {
            Err(e) if e.kind() == io::ErrorKind::NotFound && absent(self.beside()) => Ok(false),
            at => Ok(at? == out),
        });
        let shared = match shared {
            Err(e) if !near && none_at(&e) => false,
            shared => shared?,
        };
        if !shared {
            return Ok(false);
        }
        let listed = || lists_both(dir, path, &self.result).map_err(|e| of(dir, e));
        let found = links == 1 || !same && links > 1 && !listed()?;
        Ok(same || found || near && Self::one_name(path, &self.result, folds(dir)?))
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

    /// The tree, `ASSIGNMENTS`, `RUNS` or `HOLDS`, that holds the resolved `at` beside the resolved
    /// `beside`, however `at` spells that directory. The part of `beside` that stands is told by its
    /// identity in each directory above `at`; the names behind it, which do not stand yet, by
    /// [`Request::one_name`] under that part's rule, folded where `folds` cannot tell the rule; and
    /// the tree's own name in any ASCII letter case. [`resolved`] passed on each lookup that failed
    /// otherwise than by absence or length, so a directory whose identity is not found here is one
    /// that does not stand, or whose path is too long, and is no match.
    fn tree_of(
        at: &Path,
        beside: &Path,
        folds: impl Fn(&Path) -> io::Result<bool>,
    ) -> Option<&'static str> {
        let mut above = beside.ancestors();
        let (stands, place) = above.find_map(|dir| Some((dir, identity(dir).ok()?)))?;
        let behind = beside.strip_prefix(stands).ok()?;
        let folded = stands != beside && folds(stands).unwrap_or(true);
        // `stands` under its own spelling needs no second look, whose failure would take the path.
        let same = |dir: &&Path| *dir == stands || identity(dir).is_ok_and(|found| found == place);
        at.ancestors().skip(1).filter(same).find_map(|dir| {
            let mut rest = at.strip_prefix(dir).ok()?.iter().map(Path::new);
            let mut names = behind.iter().map(Path::new);
            let begins = names.all(|name| {
                rest.next()
                    .is_some_and(|at| Self::one_name(at, name, folded))
            });
            let next = rest.next().filter(|_| begins)?.as_os_str();
            let mut trees = [ASSIGNMENTS, RUNS, HOLDS].into_iter();
            trees.find(|tree| next.eq_ignore_ascii_case(tree))
        })
    }

    /// Whether one of the two [`places`] of `out`, its directory made absolute, is in a tree by
    /// `Request::tree_of`; an error where its directory has no absolute path, where [`resolved`]
    /// cannot tell a place of it or the result's directory, as where the links of either do not end,
    /// or where its directory, outside the trees, does not resolve.
    pub fn in_trees(&self, out: &Path) -> io::Result<bool> {
        let (dir, places) = Self::placed(out)?;
        let beside = resolved(self.beside())?;
        let held = places
            .iter()
            .any(|at| Self::tree_of(at, &beside, folds).is_some());
        if held {
            return Ok(true);
        }
        dir.canonicalize().map(|_| false)
    }

    /// The directory of `out` made absolute, and the two [`places`] of `out` in it.
    fn placed(out: &Path) -> io::Result<(PathBuf, [PathBuf; 2])> {
        let dir = out.parent().filter(|dir| !dir.as_os_str().is_empty());
        let dir = std::path::absolute(dir.unwrap_or(Path::new(".")))?;
        let places = places(&dir.join(out.file_name().unwrap_or_default()))?;
        Ok((dir, places))
    }

    /// Whether the path of `out` alone tells that [`Request::in_trees`] gives, for every request,
    /// no answer but an error: the lookup of its directory finds nothing, and no name of either
    /// place of `out` is a tree's in any ASCII letter case, so no request's trees hold it now.
    pub fn stands_nowhere(out: &Path) -> bool {
        let trees = [ASSIGNMENTS, RUNS, HOLDS];
        let tree = |name: &OsStr| trees.iter().any(|tree| name.eq_ignore_ascii_case(tree));
        Self::placed(out).is_ok_and(|(dir, places)| {
            let found = dir.canonicalize();
            let named = places.iter().flatten().any(tree);
            !named && found.is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
        })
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
/// the reader follows it, but for one of a process's own, by [`of_a_process`]: the file it names
/// here can be another than the submitter's, and wider, so such a path gives 600 and 700 as well.
/// Neither mode holds
/// a bit that the calling thread's umask masks, as `/proc/thread-self/status` gives it (no group
/// or other bit where that gives none): under a parent's default ACL the kernel applies no umask
/// to a create call's mode.
pub fn modes(request: &Path, text: Option<&str>, dir: &Path) -> (u32, u32) {
    use rustix::fs::{Mode, OFlags};
    let eligible = request.is_absolute()
        && fs::metadata(request).is_ok_and(|f| f.is_file())
        && !of_a_process(request);
    let flags = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let file = eligible.then(|| rustix::fs::open(request, flags, Mode::empty()).ok());
    handed(file.flatten().map(fs::File::from), text, dir, umask())
}

/// Whether `path`, an absolute path that resolves, passes a link that a proc file system holds,
/// itself or through another link's target: `/proc/self`, `/proc/thread-self` and each link below
/// a process's directory there, and so `/dev/fd`, `/dev/stdin`, `/dev/stdout` and `/dev/stderr`.
/// A procfs link can resolve to a different file in each process.
fn of_a_process(path: &Path) -> bool {
    passes_proc(path, &|dir| Ok(rustix::fs::statfs(dir)?.f_type))
}

/// `passes_proc` also returns `true` if `read_link` fails with an error other than `EINVAL`, or if
/// `type_of` or `canonicalize` fails on a link's parent. The walk resolves a relative target
/// against the link's canonical parent.
fn passes_proc(path: &Path, type_of: &dyn Fn(&Path) -> io::Result<FsWord>) -> bool {
    // `components` drops a trailing separator, behind which the kernel would follow the last link.
    path.components().as_path().ancestors().any(|link| {
        let dir = link.parent().unwrap_or(link);
        let to = match fs::read_link(link) {
            Err(e) => return e.kind() != io::ErrorKind::InvalidInput,
            Ok(to) => to,
        };
        let plain = type_of(dir).is_ok_and(|held_by| held_by != PROC_SUPER_MAGIC);
        let through = |dir: PathBuf| passes_proc(&dir.join(to), type_of);
        !plain || dir.canonicalize().map_or(true, through)
    })
}

/// The modes that [`modes`] gives for `file`, opened at a request's path, and the request's `text`,
/// of an entry made in `dir`, under `umask`, that of the calling thread, or `None` where its status
/// states none.
fn handed(
    file: Option<fs::File>,
    text: Option<&str>,
    dir: &Path,
    umask: Option<u32>,
) -> (u32, u32) {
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
    let kept = !umask.unwrap_or(0o077);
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
    let mask = umask().map_or("the fallback mask 0077".into(), |umask| {
        format!("the creating thread's umask {umask:04o}")
    });
    let problem = format!(
        "refused ahead of its creation: the mode {mode:04o} lacks the owner bits {:04o} under {mask}",
        owner & !mode
    );
    let denied = io::Error::new(io::ErrorKind::PermissionDenied, problem);
    Err(FormatError::io(path, denied))
}

/// The calling thread's umask, read and not set, as `/proc/thread-self/status` states it at this
/// call: a thread can hold a file-system context, and so a umask, of its own. `None` where that
/// status gives none.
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

/// `identity` follows symbolic links and returns the device and the inode of the directory `dir`,
/// or `ENOTDIR` if the resolved entry is not a directory.
fn identity(dir: &Path) -> io::Result<(u64, u64)> {
    // A trailing separator would push a 4,095-byte `dir` past the kernel's pathname limit.
    let entry = fs::metadata(dir)?;
    let place = entry.is_dir().then(|| (entry.dev(), entry.ino()));
    place.ok_or(rustix::io::Errno::NOTDIR.into())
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

/// Whether the listing of `dir` holds the final names of `a` and of `b`, each byte for byte.
fn lists_both(dir: &Path, a: &Path, b: &Path) -> io::Result<bool> {
    let names = fs::read_dir(dir)?.map(|entry| Ok(entry?.file_name()));
    let names = names.collect::<io::Result<Vec<_>>>()?;
    let listed = |path: &Path| {
        names
            .iter()
            .any(|name| Some(name.as_os_str()) == path.file_name())
    };
    Ok(listed(a) && listed(b))
}

/// `folds` returns `Err` if opening `dir`, `FS_IOC_GETFLAGS`, or `fstatfs` fails, or if
/// [`folding`] returns `None`.
fn folds(dir: &Path) -> io::Result<bool> {
    let open = fs::File::open(dir)?;
    let told = rustix::fs::ioctl_getflags(&open).and_then(|flags| {
        let told = folding(flags.bits(), rustix::fs::fstatfs(&open)?.f_type);
        told.ok_or(rustix::io::Errno::OPNOTSUPP)
    });
    told.map_err(|e| {
        let e = io::Error::from(e);
        let problem = format!("whether {} folds case is not told: {e}", dir.display());
        io::Error::new(e.kind(), problem)
    })
}

/// The kernel's `linux/fs.h` defines the directory case-folding flag `FS_CASEFOLD_FL` as
/// `0x4000_0000`. `folding` treats a clear flag as conclusive on ext4, F2FS, tmpfs and Btrfs, by
/// their type numbers in `linux/magic.h`. `None` signals that the directory's rule is unknown.
fn folding(flags: u32, held_by: FsWord) -> Option<bool> {
    let folds = flags & 0x4000_0000 != 0;
    let told = folds || matches!(held_by, 0xef53 | 0xf2f5_2010 | 0x0102_1994 | 0x9123_683e);
    told.then_some(folds)
}

/// The refusal of a text above [`MAX_TEXT_BYTES`], by the field `text`, with the size `found`.
fn too_long(found: impl std::fmt::Display) -> FormatError {
    let problem = format!("expected at most {MAX_TEXT_BYTES} bytes, found {found}");
    refuse("text", problem)
}

/// The names of a request's fields: each name that [`Request::parse`] takes.
const FIELDS: &str = "version id scope responsibility target change owner successor \
                      duty_deadline_seconds deadline_seconds result tell";

/// Behind the refusal `e` of a missing field, the first field of `text`, in the file's order,
/// that is none of a request's, and how many more there are: a misspelled name leaves its field
/// missing. Any other refusal, and one over a text with no such field, stays as it is.
fn misnamed(e: FormatError, text: &str) -> FormatError {
    // Each value borrows its text from `text`, so the values' addresses give the file's order.
    let fields: BTreeMap<String, &RawValue> = serde_json::from_str(text).unwrap_or_default();
    let known = |name: &str| FIELDS.split(' ').any(|field| field == name);
    let mut others: Vec<_> = fields.iter().filter(|(name, _)| !known(name)).collect();
    others.sort_by_key(|(_, value)| value.get().as_ptr());
    match (e, others.first()) {
        (FormatError::Field { field, problem }, Some((name, _)))
            if problem.starts_with("missing") =>
        {
            let name = excerpt(name);
            let held = format!("the file holds `{name}`, a field that a request does not have");
            let more = others.len() - 1;
            let more = (more > 0).then(|| format!(", and {more} more such"));
            refuse(
                &field,
                format!("{problem}; {held}{}", more.unwrap_or_default()),
            )
        }
        (e, _) => e,
    }
}

/// The file at `path` as a reader of the runtime takes it: its path made absolute against the
/// working directory, and its text. The file's bytes are read no further than one byte above the
/// text's bound of 196,608 bytes, judged by their count, and decoded as UTF-8 text only then. A
/// longer file is refused by `text`, with its whole size where a regular file states one above the
/// bound, and else with `more`; a path that, made absolute, is not UTF-8 text, a failed read
/// and bytes that are not UTF-8 text are refused with [`FormatError::Io`], which names the path.
/// The reader opens the path returned by [`std::path::absolute`] regardless of file type.
/// A blocking read-only open on a FIFO waits for a writer.
/// The reader follows symbolic links.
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

/// Whether `error`, a lookup's, says that no entry stands at the path: none is found, or a file
/// stands where the path needs a directory. Any other failure does not tell where the path leads.
fn none_at(error: &io::Error) -> bool {
    use io::ErrorKind::{NotADirectory, NotFound};
    matches!(error.kind(), NotFound | NotADirectory)
}

/// Whether `error` says that a path takes more links than one lookup follows, as [`resolved`] and
/// the system say it.
fn endless(error: &io::Error) -> bool {
    error.raw_os_error() == Some(rustix::io::Errno::LOOP.raw_os_error())
}

/// The most links that [`resolved`] follows in one path, as the kernel follows in one lookup.
const LINKS: usize = 40;

/// The place that the absolute `path` reaches once each directory missing on it is made. A path
/// that stands whole is as `canonicalize` gives it. Else the walk takes one name at a time: a link
/// is followed also where nothing stands at its end, its text read against the link's directory; a
/// name that does not stand is a plain directory, with no look at the names below it; and a `..`
/// steps up from where the walk stands, behind such a name as well. A name does not stand where its
/// lookup fails by [`none_at`], and one too long for the system, which that spelling cannot tell, is
/// read so too. A lookup that fails otherwise is the error, and so is a path of more than [`LINKS`]
/// links, by [`endless`].
fn resolved(path: &Path) -> io::Result<PathBuf> {
    let unfound = |e: &io::Error| none_at(e) || e.kind() == io::ErrorKind::InvalidFilename;
    // `components` drops a trailing separator, which would ask a search right of the last name.
    match path.components().as_path().canonicalize() {
        // The walk below counts the links itself.
        Err(e) if unfound(&e) || endless(&e) => {}
        looked => return looked,
    }
    let names = |path: &Path| path.iter().rev().map(OsStr::to_owned).collect::<Vec<_>>();
    let (mut out, mut rest) = (PathBuf::new(), names(path));
    // How many names of `out`, its last ones, do not stand; and the links followed.
    let (mut missing, mut links) = (0usize, 0);
    while let Some(name) = rest.pop() {
        if name == ".." {
            out.pop();
            missing = missing.saturating_sub(1);
            continue;
        }
        // The root of an absolute link's text takes the place of `out`.
        out.push(&name);
        if missing > 0 {
            missing += 1;
            continue;
        }
        match fs::read_link(&out) {
            Ok(_) if links == LINKS => return Err(rustix::io::Errno::LOOP.into()),
            Ok(text) => {
                links += 1;
                out.pop();
                rest.extend(names(&text));
            }
            // The kernel's answer for an entry that is no link.
            Err(e) if e.kind() == io::ErrorKind::InvalidInput => {}
            Err(e) if unfound(&e) => missing = 1,
            Err(e) => return Err(e),
        }
    }
    Ok(out)
}

/// The two places of the absolute `path` that a use of it can write: as it is [`resolved`] whole,
/// where a write through it lands, and as its resolved directory with its last name as given, the
/// entry that a rename over it replaces.
fn places(path: &Path) -> io::Result<[PathBuf; 2]> {
    let whole = resolved(path)?;
    let entry = match (path.parent(), path.file_name()) {
        (Some(dir), Some(name)) => resolved(dir)?.join(name),
        _ => whole.clone(),
    };
    Ok([whole, entry])
}

#[cfg(test)]
mod tests {
    use super::{
        folding, folds, handed, modes, of_a_process, passes_proc, umask, umask_in, usable,
        FormatError, Request, RequestFile,
    };
    use crate::update::child;
    use std::fs;
    use std::io::{Error, ErrorKind};
    use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
    use std::path::{Path, PathBuf};

    /// The request `stdin` in a child's directory `dir`, its standard input too, at mode 644 with
    /// the text `{}\n`.
    fn at_644(dir: &Path) -> PathBuf {
        let request = dir.join("stdin");
        fs::write(&request, "{}\n").unwrap();
        fs::set_permissions(&request, fs::Permissions::from_mode(0o644)).unwrap();
        request
    }

    /// The names of a result's directory that does not stand yet are told by the rule of the deepest
    /// directory above it that stands, handed here as a value, by hand from the ticket's words: a
    /// spelling of `out`, or of the two names of `a/b`, in other letter case is the result's
    /// directory where that rule folds and where it is an error, and another where it does not; a
    /// name that differs by more than case is another, and the same bytes are the same, under each.
    /// A name whose letter lies outside ASCII, `CAFÉ` for `café`, is told as `str::to_lowercase`
    /// joins the two, and a tree's name behind another name beside the result, `out/notes/runs`,
    /// is no tree.
    /// Once `out` and `OUT` stand as two directories no rule is read, and the identity tells them
    /// apart; that part is passed over where the file system keeps one entry for both. With `out`
    /// standing, `gone`, which does not stand, has no identity and is no match, and `/sys`, which
    /// shares its inode number with `/proc` on another device, is not `/proc`; that part is passed
    /// over where the two do not read so. Rejects an
    /// error read as a rule that does not fold, a rule that is not read, the first name alone
    /// compared, directories that stand compared by a rule, names folded in ASCII alone, every
    /// later name held to the trees, a directory that cannot be looked at read as the result's, and
    /// an identity without its device (issue #271).
    ///
    /// At the kernel's 4,095-byte pathname limit, `check_paths` identifies the result's directory by
    /// device and inode.
    ///
    /// The handed rule of the last row moves the directory `up`, which stands, away: each look at it
    /// behind the first fails, and `up/out/runs/x` stays refused beside `up/out/result.json`. Rejects
    /// a second look at the same path that decides, under which a path is taken that a comparison of
    /// the spellings refuses.
    #[test]
    fn a_results_directory_is_told_by_its_folded_names_until_it_stands() {
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let dir = base.join(format!("factory-runtime-folded-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let refused = |result: &str, target: &str, rule: &dyn Fn(&Path) -> Result<bool, Error>| {
            let text = format!(
                r#"{{"version": 0, "id": "update-7", "scope": "reports",
                "responsibility": "board", "target": "{target}", "change": "Add a row",
                "duty_deadline_seconds": 5, "deadline_seconds": 30, "result": "{result}"}}"#
            );
            let path = dir.join("request.json").to_str().unwrap().into();
            let request = Request::parse(RequestFile { path, text }).unwrap();
            let checked = request.check_paths_by(rule);
            checked.is_err_and(|e| e.field() == Some("target") || panic!("{target}: {e}"))
        };
        // Each row says whether the target is refused under a rule that folds, one that does not,
        // and an error.
        let cases = [
            ("out/result.json", "OUT/runs/x", [true, false, true]),
            ("out/result.json", "OUTER/runs/x", [false; 3]),
            ("out/result.json", "out/runs/x", [true; 3]),
            ("out/result.json", "out/notes/runs/x", [false; 3]),
            ("café/result.json", "CAFÉ/runs/x", [true, false, true]),
            ("a/b/result.json", "A/B/holds/y", [true, false, true]),
            ("a/b/result.json", "A/c/holds/y", [false; 3]),
        ];
        let found = cases.map(|(result, target, _)| {
            let under = [Some(true), Some(false), None].map(|rule| {
                let told = move |_: &Path| rule.ok_or(Error::from(ErrorKind::Unsupported));
                refused(result, target, &told)
            });
            (result, target, under)
        });
        fs::create_dir(dir.join("out")).unwrap();
        let kept = fs::create_dir(dir.join("OUT"));
        let unread = |at: &Path| panic!("the rule of {} is read", at.display());
        let stand = ["out/runs/x", "gone/runs/x", "OUT/runs/x"]
            .map(|at| refused("out/result.json", at, &unread));
        let name = "d".repeat(200);
        symlink(&name, dir.join("link")).unwrap();
        let first = dir.canonicalize().unwrap().join(&name);
        let mut deep = first.clone();
        while deep.as_os_str().len() < 3839 {
            deep.push(&name);
        }
        deep.push("d".repeat(4094 - deep.as_os_str().len()));
        fs::create_dir_all(&deep).unwrap();
        let deepest = deep.strip_prefix(&first).unwrap().to_str().unwrap();
        let long = ["runs/x", "board"].map(|at| {
            let beside = |name: &str| format!("link/{deepest}/{name}");
            refused(&beside("result.json"), &beside(at), &unread)
        });
        fs::create_dir(dir.join("up")).unwrap();
        let moves = |up: &Path| fs::rename(up, dir.join("moved")).map(|()| false);
        let unseen = refused("up/out/result.json", "up/out/runs/x", &moves);
        let moved = dir.join("moved").is_dir();
        // The roots of two file systems, one inode number on two devices as this case reads them.
        let id = |dir: &str| fs::metadata(dir).map(|at| (at.dev(), at.ino()));
        let twins = matches!((id("/proc"), id("/sys")), (Ok(a), Ok(b)) if a.0 != b.0 && a.1 == b.1);
        let apart = !refused("/proc/result.json", "/sys/runs/x", &unread);
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!((moved, unseen), (true, true));
        assert_eq!((deep.as_os_str().len(), long), (4095, [true, false]));
        assert_eq!(found, cases);
        assert_eq!(stand[..2], [true, false]);
        if twins {
            assert!(apart, "/sys/runs/x beside /proc/result.json");
        } else {
            eprintln!("/proc and /sys share no inode number here, that part passed over");
        }
        if let Err(e) = kept {
            return eprintln!("one entry for out and OUT here, that part passed over: {e}");
        }
        assert!(!stand[2], "OUT/runs/x beside out and OUT");
    }

    /// `Request::tree_of` tells the result's directory in a path by its identity, here under names
    /// that are links to it, which its callers hand it resolved: so the comparison that a second
    /// mount and a directory that folds case need runs on every host. `again` names `out`. `self`
    /// and `runs/back` name `out` from inside it, so three directories above
    /// `again/self/runs/back/x` are `out`, and the middle one alone has a tree behind it. With
    /// `out/new` pending, `again` is told by its identity and `new` by its bytes. Rejects a
    /// comparison of the spellings, a judgment that tries the nearest directory alone or the
    /// farthest, and an identity asked only where the whole of the result's directory stands (issue
    /// #271).
    #[test]
    fn a_results_directory_is_told_by_its_identity_under_another_name() {
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let dir = base.join(format!("factory-runtime-identity-{}", std::process::id()));
        fs::create_dir_all(dir.join("out/runs")).unwrap();
        symlink("out", dir.join("again")).unwrap();
        symlink(".", dir.join("out/self")).unwrap();
        symlink("..", dir.join("out/runs/back")).unwrap();
        let told = |at: &str, beside: &str| {
            Request::tree_of(&dir.join(at), &dir.join(beside), |_| Ok(false))
        };
        let found = [
            told("again/runs/x", "out"),
            told("again/board", "out"),
            told("again/self/runs/back/x", "out"),
            told("again/new/runs/x", "out/new"),
        ];
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(found, [Some("runs"), None, Some("runs"), Some("runs")]);
    }

    /// Where the folding rule of the result's directory cannot be read, a name that differs from a
    /// pending result's by case alone is not told apart from it: `Request::is_result` ends with
    /// the rule's error, by which `record --out` writes nothing. The rule is handed as the error
    /// here; the result's own name is told with no rule read, and a name that differs by more
    /// than case is another. A directory of `/proc`, whose file system does not support the
    /// attribute's call, gives such an error, which names it. A directory whose attribute's call
    /// answers on one of the four file systems that the attribute settles, as tmpfs at `/dev/shm`
    /// on a kernel that answers it there, tells its rule, by this case's own reading of that
    /// directory. Rejects an
    /// unsupported call read as
    /// a directory that does not fold case, as on `main` at 51ea7db, under which the read-out can
    /// take the pending reply's place (pull request 86, round C3), a rule read for every name,
    /// and a rule told for no directory, which refuses a name on ext4 that `main` writes.
    #[test]
    fn a_name_equal_but_for_case_is_not_told_where_the_folding_rule_is_not_read() {
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let request = Request::parse(RequestFile {
            path: base.join("request.json").to_str().unwrap().into(),
            text: r#"{"version": 0, "id": "update-7", "scope": "reports",
                "responsibility": "board", "target": "board", "change": "Add a row",
                "duty_deadline_seconds": 5, "deadline_seconds": 30,
                "result": "factory-runtime-pending.json"}"#
                .into(),
        })
        .unwrap();
        let told = |name: &str| {
            let unread = |_: &Path| Err(Error::from(ErrorKind::Unsupported));
            let told =
                request.is_result_by(&base.join(name), |at| fs::symlink_metadata(at), unread);
            told.map_err(|e| e.kind())
        };
        let case = told("Factory-Runtime-Pending.json");
        assert_eq!(case, Err(ErrorKind::Unsupported));
        assert_eq!(told("factory-runtime-pending.json"), Ok(true));
        assert_eq!(told("factory-runtime-other.json"), Ok(false));
        let unsupported = folds(Path::new("/proc")).unwrap_err().to_string();
        let named = "whether /proc folds case is not told: ";
        assert!(unsupported.starts_with(named), "{unsupported}");
        // A clear case-folding bit means case folding is off for ext4, F2FS, tmpfs, and Btrfs; it
        // leaves the status unknown for XFS and NTFS3.
        for (held_by, clear) in [
            (0xef53, Some(false)),
            (0xf2f5_2010, Some(false)),
            (0x0102_1994, Some(false)),
            (0x9123_683e, Some(false)),
            (0x5846_5342, None),
            (0x7366_746e, None),
        ] {
            let told = [0, 0x4000_0000].map(|flags| folding(flags, held_by));
            assert_eq!(told, [clear, Some(true)], "{held_by:#x}");
        }
        // What the kernel answers for each of these directories, read here: the attribute where
        // its call answers and it is set or the file system is one of the four, else no rule.
        let mut told = 0;
        for dir in ["/dev/shm", "/run", "/tmp", "/"].map(Path::new) {
            let Ok(open) = fs::File::open(dir) else {
                continue;
            };
            let held_by = rustix::fs::fstatfs(&open).unwrap().f_type;
            let four = [0xef53, 0xf2f5_2010, 0x0102_1994, 0x9123_683e].contains(&held_by);
            let set =
                rustix::fs::ioctl_getflags(&open).map(|flags| flags.bits() & 0x4000_0000 != 0);
            let rule = set.ok().filter(|set| *set || four);
            assert_eq!(folds(dir).ok(), rule, "{dir:?}");
            told += usize::from(rule.is_some());
        }
        if told == 0 {
            eprintln!("no directory here tells its folding rule: that half passed over");
        }
    }

    /// A result of two links in a directory that joins two normal forms of one letter, which
    /// `str::to_lowercase` does not: each path that finds the result's file is its entry, unless
    /// the directory lists the result's name and the path's, each byte for byte. No directory of a
    /// test host joins the two, so the case hands in a lookup that finds the stored one under
    /// either; the listing is the directory's own. By hand, a row each: the name the result is
    /// stored under, its second link, the path asked, and whether that is the result's entry. The
    /// request spells the composed letter. Rejects the count of one link kept, under which
    /// `record --out` replaces a result whose staging name stayed (row 1), device and inode alone
    /// (rows 2 and 3), and the result's entry taken as the one the request spells (rows 4 and 5).
    /// Where the directory gives no listing the answer is its error, which rejects a failed
    /// listing taken for another entry; that part is skipped for a user who reads every directory.
    #[test]
    fn a_path_that_finds_a_result_of_two_links_is_its_entry_unless_both_names_are_listed() {
        let (composed, apart) = ("r\u{e9}sult.json", "re\u{301}sult.json");
        let staging = ".result-staging-4Kx2";
        let rows = [
            (composed, staging, apart, true),
            (composed, staging, staging, false),
            (composed, "copy.json", "copy.json", false),
            (apart, staging, apart, true),
            (apart, staging, staging, true),
            (apart, staging, composed, true),
        ];
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let base = base.join(format!("factory-runtime-two-links-{}", std::process::id()));
        let asked = |dir: &Path, stored: &str, name: &str| {
            let request = Request::parse(RequestFile {
                path: dir.join("request.json").to_str().unwrap().into(),
                text: format!(
                    r#"{{"version": 0, "id": "update-7", "scope": "reports",
                    "responsibility": "board", "target": "board", "change": "Add a row",
                    "duty_deadline_seconds": 5, "deadline_seconds": 30,
                    "result": "{composed}"}}"#
                ),
            })
            .unwrap();
            let joined = |at: &Path| {
                let one = [composed, apart].iter().any(|name| at.ends_with(name));
                fs::symlink_metadata(if one { dir.join(stored) } else { at.into() })
            };
            let unread = |_: &Path| Err(Error::from(ErrorKind::Unsupported));
            let told = request.is_result_by(&dir.join(name), joined, unread);
            told.map_err(|e| (e.kind(), e.to_string()))
        };
        let mut told = Vec::new();
        for (n, (stored, second, name, _)) in (1..).zip(rows) {
            let dir = base.join(format!("row-{n}"));
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join(stored), "{}\n").unwrap();
            fs::hard_link(dir.join(stored), dir.join(second)).unwrap();
            told.push(asked(&dir, stored, name));
        }
        let dir = base.join("row-1");
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o300)).unwrap();
        let unlisted = fs::read_dir(&dir).is_err();
        let failed = asked(&dir, composed, apart);
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        fs::remove_dir_all(&base).unwrap();
        for (n, (told, row)) in (1..).zip(told.into_iter().zip(rows)) {
            assert_eq!(told, Ok(row.3), "row {n}: {row:?}");
        }
        if unlisted {
            let (kind, text) = failed.unwrap_err();
            assert_eq!(kind, ErrorKind::PermissionDenied);
            assert!(text.starts_with(dir.to_str().unwrap()), "{text}");
        } else {
            eprintln!("this user reads every directory: the failed listing is passed over");
        }
    }

    /// The result's directory is spelled through `locked/way`, a link to `open`. While `locked`
    /// gives no search right, no lookup shows that `open/assignments` and `open/runs` are the
    /// trees beside the result: `Request::is_result` and `Request::in_trees` of a path in the
    /// first, and `Request::check_paths` over a target in the second, each end with the lookup's
    /// error. So does the check of a target spelled through `locked/way` behind a `..` through
    /// `sub`, which does not stand, beside a result in `open`. With the right back the path is no
    /// result and lies in a tree, and each target is refused. Rejects a failed lookup taken for a
    /// path outside (pull request 231, round C10), also behind a name that does not stand.
    /// The first half passes over itself for a user that searches every directory, as root.
    #[test]
    fn a_path_is_not_told_outside_where_the_results_directory_gives_no_search_right() {
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let dir = base.join(format!("factory-runtime-search-{}", std::process::id()));
        let (locked, file) = (dir.join("locked"), dir.join("request.json"));
        fs::create_dir_all(dir.join("open/assignments")).unwrap();
        fs::create_dir(&locked).unwrap();
        symlink("../open", locked.join("way")).unwrap();
        let text = r#"{"version": 0, "id": "update-7", "scope": "reports",
            "responsibility": "board", "target": "open/runs/board", "change": "Add a row",
            "duty_deadline_seconds": 5, "deadline_seconds": 30,
            "result": "locked/way/result.json"}"#;
        fs::write(&file, text).unwrap();
        let request = Request::read(&file).unwrap();
        let text = text.replacen("open/runs/board", "sub/../locked/way/runs/board", 1);
        let text = text.replacen("locked/way/result.json", "open/result.json", 1);
        fs::write(&file, text).unwrap();
        let behind = Request::read(&file).unwrap();
        let out = dir.join("open/assignments/record.json");
        let told = |mode| {
            fs::set_permissions(&locked, fs::Permissions::from_mode(mode)).unwrap();
            let kind = |told: Result<bool, Error>| told.map_err(|e| e.kind());
            let paths = [&request, &behind].map(|request| {
                request.check_paths().map_err(|e| match e {
                    FormatError::Io { source, .. } => source.kind().to_string(),
                    refused => refused.field().unwrap().to_owned(),
                })
            });
            (
                kind(request.is_result(&out)),
                kind(request.in_trees(&out)),
                paths,
            )
        };
        let shut = told(0o600);
        let searched = fs::metadata(locked.join("way")).is_ok();
        let open = told(0o700);
        fs::remove_dir_all(&dir).unwrap();
        let refused = [(); 2].map(|()| Err("target".to_owned()));
        assert_eq!(open, (Ok(false), Ok(true), refused));
        if searched {
            return eprintln!("this user searches every directory: that half passed over");
        }
        let denied = ErrorKind::PermissionDenied;
        let unseen = [(); 2].map(|()| Err(denied.to_string()));
        assert_eq!(shut, (Err(denied), Err(denied), unseen));
    }

    /// A request at 644 that is reached through a link of a process's own gives 600 and 700, by
    /// hand, though the file it names in this process, the test's own, holds the request's text
    /// at 644: its standard input as `/dev/stdin`, a descriptor below `/dev/fd`, `/proc/self` and
    /// `/proc/thread-self`, the working directory below `/proc/self`, the root below another
    /// process's directory, its parent's, and a link in the request's directory to such a
    /// descriptor. By its own path, and through a plain link to
    /// it, the file gives 644 and 755 at umask 022. Rejects the bits of the file that such a link
    /// names in the process that asks, 644 and 755 in each row, which can be wider than the
    /// submitter's (pull request 92, round C4), a look at the path's own text, which passes the
    /// link in the directory, and a refusal of every link. A request read at `/dev/stdin` gives
    /// its makers 600 and 700 by `Request::modes`, and 644 and 755 read at the file's own path,
    /// which rejects modes that a request takes with no look for such a link.
    #[test]
    fn a_request_path_through_a_link_of_a_processs_own_lends_no_bits() {
        let name = "a_request_path_through_a_link_of_a_processs_own_lends_no_bits";
        let Some(dir) = child::body(module_path!(), name) else {
            return;
        };
        let request = at_644(&dir);
        std::env::set_current_dir(&dir).unwrap();
        let [own, plain] = ["own", "plain"].map(|link| dir.join(link));
        symlink("/proc/self/fd/0", &own).unwrap();
        symlink("stdin", &plain).unwrap();
        symlink("/proc/self/cwd", dir.join("cwd")).unwrap();
        symlink("cwd/", dir.join("slashed")).unwrap();
        symlink("cwd/.", dir.join("dotted")).unwrap();
        let numbered = format!("/proc/{}/cwd/", std::process::id());
        symlink(numbered, dir.join("numbered")).unwrap();
        let parent = std::os::unix::process::parent_id();
        let of_the_parent = format!("/proc/{parent}/root{}", request.display());
        fs::create_dir(dir.join("sub")).unwrap();
        symlink("sub/../", dir.join("back")).unwrap();
        // The kernel follows at most 40 links in one lookup, and counts on where it begins that
        // lookup again, as it can where any file system of the host is mounted or unmounted
        // meanwhile: three counts of these 12 stay below 40.
        let back = "back/".repeat(12) + "stdin";
        let chain = dir.join(&back);
        for (path, given) in [
            (Path::new("/dev/stdin"), (0o600, 0o700)),
            (Path::new("/dev/fd/0"), (0o600, 0o700)),
            (Path::new("/proc/self/fd/0"), (0o600, 0o700)),
            (Path::new("/proc/thread-self/fd/0"), (0o600, 0o700)),
            (Path::new("/proc/self/cwd/stdin"), (0o600, 0o700)),
            (&own, (0o600, 0o700)),
            (&dir.join("slashed/stdin"), (0o600, 0o700)),
            (&dir.join("dotted/stdin"), (0o600, 0o700)),
            (&dir.join("numbered/stdin"), (0o600, 0o700)),
            (Path::new(&of_the_parent), (0o600, 0o700)),
            (&request, (0o644, 0o755)),
            (&plain, (0o644, 0o755)),
            (&chain, (0o644, 0o755)),
        ] {
            assert_eq!(fs::read_to_string(path).unwrap(), "{}\n", "{path:?}");
            assert_eq!(modes(path, Some("{}\n"), &dir), given, "{path:?}");
        }
        // On a host that refuses `statfs`, `passes_proc` returns `true` through the plain link and
        // `false` for the direct path to `stdin`.
        let refused = |_: &Path| Err(Error::from(ErrorKind::PermissionDenied));
        let dir = dir.canonicalize().unwrap();
        assert!(passes_proc(&dir.join("plain"), &refused));
        assert!(!passes_proc(&dir.join("stdin"), &refused));
        // By hand: the walk asks once for each of the 12 links. One that repeats the earlier links
        // at each link asks 2^12 - 1 times.
        let asked = std::cell::Cell::new(0);
        let counted = |dir: &Path| {
            asked.set(asked.get() + 1);
            Ok(rustix::fs::statfs(dir)?.f_type)
        };
        assert!(!passes_proc(&dir.join(&back), &counted));
        assert_eq!(asked.get(), 12);
        assert!(of_a_process(&dir.join("gone")), "a failed `read_link`");
        // The file holds a request's text from here on, as each maker of its entries asks.
        let text = r#"{"version": 0, "id": "update-7", "scope": "reports",
            "responsibility": "board", "target": "board", "change": "Add a row",
            "duty_deadline_seconds": 5, "deadline_seconds": 30, "result": "result.json"}"#;
        fs::write(&request, text).unwrap();
        let read = |path: &Path| {
            let (path, text) = (path.to_str().unwrap().into(), text.into());
            Request::parse(RequestFile { path, text }).unwrap().modes()
        };
        assert_eq!(read(Path::new("/dev/stdin")), (0o600, 0o700));
        assert_eq!(read(&request), (0o644, 0o755));
    }

    /// The mask is the calling thread's own: in a process at umask 022 a request at 644 gives 644
    /// and 755, and 600 and 700 on a thread with a file-system context of its own at umask 077,
    /// whose refusal of a directory mode short of the owner's write names 0077. A status with no
    /// `Umask:` line gives 600 and 700 too. Each by hand. Rejects the umask of the process's
    /// first thread, read from `/proc/self/status`, 644 and 755 on that thread (pull request 92,
    /// round C3), a parser of the status that `modes` does not call (its later runs' C15 and C4),
    /// a refusal that names another mask than the modes took, and a missing umask read as 000,
    /// 644 and 755 (round C2, second run C5).
    #[test]
    fn a_thread_with_a_umask_of_its_own_masks_by_it_and_a_status_with_none_by_077() {
        let name = "a_thread_with_a_umask_of_its_own_masks_by_it_and_a_status_with_none_by_077";
        let Some(dir) = child::body(module_path!(), name) else {
            return;
        };
        let request = at_644(&dir);
        assert_eq!(modes(&request, Some("{}\n"), &dir), (0o644, 0o755));
        let own = std::thread::scope(|scope| {
            let own = scope.spawn(|| {
                use rustix::thread::{unshare_unsafe, UnshareFlags};
                // SAFETY: `CLONE_FS` alone gives this thread a copy of its own of the working
                // directory, the root and the umask; it closes no descriptor and shares no memory
                // anew.
                unsafe { unshare_unsafe(UnshareFlags::FS) }.unwrap();
                rustix::process::umask(rustix::fs::Mode::from_raw_mode(0o077));
                let refused = usable(&dir, 0o500, 0o700).unwrap_err();
                (modes(&request, Some("{}\n"), &dir), refused.to_string())
            });
            own.join().unwrap()
        });
        assert_eq!(own.0, (0o600, 0o700));
        let named =
            "the mode 0500 lacks the owner bits 0200 under the creating thread's umask 0077";
        assert!(own.1.ends_with(named), "{}", own.1);
        let file = fs::File::open(&request).unwrap();
        let none = umask_in(b"Name:\tworker\nState:\tR (running)\n");
        let given = handed(Some(file), Some("{}\n"), &dir, none);
        assert_eq!(given, (0o600, 0o700));
    }

    /// The calculation of the modes on a handle that reads the request's bytes: a file opened
    /// while its owner reads it and then set to 266 still lends its bits, as a read that succeeds
    /// does. By hand, 266 with owner read is 666, and a directory 777 with search where read
    /// stands; umask 022 leaves 644 and 755, the modes handed to the create calls. Rejects a clear
    /// owner read bit taken for a failed read, 600 and 700, and group and other write left to the
    /// kernel's masking, 666 and 777 (issue #124, decision 2). The umask is set in a child.
    #[test]
    fn a_readable_handle_at_266_that_gives_the_requests_bytes_lends_its_bits() {
        let name = "a_readable_handle_at_266_that_gives_the_requests_bytes_lends_its_bits";
        let Some(dir) = child::body(module_path!(), name) else {
            return;
        };
        let request = at_644(&dir);
        let file = fs::File::open(&request).unwrap();
        fs::set_permissions(&request, fs::Permissions::from_mode(0o266)).unwrap();
        let given = handed(Some(file), Some("{}\n"), &dir, umask());
        assert_eq!(given, (0o644, 0o755));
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
