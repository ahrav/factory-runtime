//! The request file: one dashboard update, as the requester wrote it.

use super::format::{check_id, holds_string, refuse, Fields, FormatError};
use super::result::holds_result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Component, Path, PathBuf};

/// The directory of the owners' instructions that the runtime lays beside the result.
pub(crate) const ASSIGNMENTS: &str = "assignments";
/// The directory of the stages' attempts that the runtime lays beside the result.
pub(crate) const RUNS: &str = "runs";
/// `Request::check` rejects `deadline_seconds` values above 100 years of 365 days each.
const MAX_DEADLINE_SECONDS: u64 = 100 * 365 * 24 * 60 * 60;
const MAX_NAME_BYTES: usize = 200;

/// The rule of the request's `result` field, which a refusal states.
const RESULT_RULE: &str =
    "expected a path of UTF-8 text that ends with a file name outside the writer's staging names";

/// A request that the reader accepted. Every field holds a value inside the format's rules, and
/// a relative path is resolved against the directory that holds the request file. Its serde form
/// carries an accepted request between the runtime's own processes and is not the request
/// format: [`Request::read`] alone reads a request file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    id: String,
    target: PathBuf,
    change: String,
    owner: String,
    successor: String,
    duty_deadline_seconds: u64,
    deadline_seconds: u64,
    result: PathBuf,
}

impl Request {
    /// Reads the request file at `path`, refusing another version, a missing field, a repeated
    /// field, an unknown field and a value outside the rules, each by the field's name; a
    /// string with a NUL in it is a value outside the rules. Its relative paths are
    /// read against the directory that holds it and come out absolute. Since the target's path
    /// stands in the instructions as one line of text, a target that, read so, is not UTF-8 or
    /// holds a line break is refused as a value of `target`.
    ///
    /// The resolved `result` path must be UTF-8 text and end with a file name outside the
    /// writer's staging names, not with `/` or `/.`.
    ///
    /// The reader opens `path` as the caller names it and reads it whole, with no bound on its
    /// size and no check of its type: a FIFO there blocks the read until a writer opens it, and
    /// a symbolic link is followed. The file is the caller's to name.
    pub fn read(path: &Path) -> Result<Self, FormatError> {
        let path = std::path::absolute(path).map_err(|source| FormatError::io(path, source))?;
        let bytes = fs::read(&path).map_err(|source| FormatError::io(&path, source))?;
        let mut fields = Fields::parse(&bytes)?;
        let mut base = path.clone();
        base.pop();
        let id = fields.string("id")?;
        let target = base.join(fields.string("target")?);
        let change = fields.string("change")?;
        let owner = fields.string("owner")?;
        let successor = fields.string("successor")?;
        let duty_deadline_seconds = fields.seconds("duty_deadline_seconds")?;
        let deadline_seconds = fields.seconds("deadline_seconds")?;
        let result = base.join(fields.string("result")?);
        fields.finish()?;
        let request = Request {
            id,
            target,
            change,
            owner,
            successor,
            duty_deadline_seconds,
            deadline_seconds,
            result,
        };
        request.check_values()?;
        Ok(request)
    }

    /// Refuses values outside the format's rules, each by the field's name. [`Request::read`]
    /// applies these rules when reading a file; [`Request::check`] applies them to an existing
    /// `Request`.
    fn check_values(&self) -> Result<(), FormatError> {
        check_id("id", &self.id)?;
        if !self.target.is_absolute()
            || self
                .target
                .to_str()
                .is_none_or(|text| !holds_string(text) || text.contains(['\n', '\r']))
        {
            let problem =
                "expected a path that, read against the request's directory, is one line \
                           of UTF-8 text";
            return Err(refuse("target", problem));
        }
        if !holds_string(&self.change) || self.change.contains(['\n', '\r']) {
            return Err(refuse("change", "expected one line of text"));
        }
        if self.successor == self.owner {
            return Err(refuse(
                "successor",
                "expected a name other than the owner's",
            ));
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
        if !self.result.is_absolute() {
            return Err(refuse("result", "expected an absolute path"));
        }
        if self.result.to_str().is_none_or(|text| !holds_string(text))
            || !holds_result(&self.result)
        {
            return Err(refuse("result", RESULT_RULE));
        }
        Ok(())
    }

    /// `Request::check` reports the first format or runtime constraint violation by field name.
    /// `owner` and `successor` must be valid ids, and `deadline_seconds` must be at most
    /// `MAX_DEADLINE_SECONDS`. `Request::check` depends only on request values, so its result is
    /// stable across workflow replay.
    pub fn check(&self) -> Result<(), FormatError> {
        self.check_values()?;
        check_id("owner", &self.owner)?;
        check_id("successor", &self.successor)?;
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
        if self.deadline_seconds > MAX_DEADLINE_SECONDS {
            return Err(refuse(
                "deadline_seconds",
                format!("expected at most {MAX_DEADLINE_SECONDS}, 100 years"),
            ));
        }
        Ok(())
    }

    /// `ASSIGNMENTS` and `RUNS` are reserved names in `result`'s directory: `result` must have a
    /// distinct name within its resolved parent directory. The resolved `target` must lie outside
    /// both trees formed by joining that parent with each reserved name.
    ///
    /// Where `result` holds a `..`, its path up to and including the last `..` must be a
    /// directory that stands: the file system reads `sub/..` as nothing while `sub` does not
    /// stand, and the runtime's later writes make `sub`, so the checks and the writes of one
    /// request would read different files.
    pub fn check_paths(&self) -> Result<(), FormatError> {
        let parts: Vec<Component> = self.result.components().collect();
        if let Some(last) = parts.iter().rposition(|part| *part == Component::ParentDir) {
            let through: PathBuf = parts[..=last].iter().collect();
            if !through.is_dir() {
                return Err(refuse(
                    "result",
                    format!(
                        "expected {} to be a directory that stands",
                        through.display()
                    ),
                ));
            }
        }
        let beside = resolved(self.result.parent().unwrap_or(Path::new("/")));
        let result = beside.join(self.result.file_name().unwrap_or_default());
        let target = resolved(&self.target);
        for name in [ASSIGNMENTS, RUNS] {
            let tree = beside.join(name);
            if result == tree {
                return Err(refuse(
                    "result",
                    format!("expected a name other than {name}, a directory of the runtime"),
                ));
            }
            if target.starts_with(&tree) {
                return Err(refuse(
                    "target",
                    format!("expected a path outside {}", tree.display()),
                ));
            }
        }
        Ok(())
    }

    /// The request's id: ASCII letters, digits, `-` and `_` alone.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The directory of the dashboard target.
    pub fn target(&self) -> &Path {
        &self.target
    }

    /// The change to the dashboard, one line of text.
    pub fn change(&self) -> &str {
        &self.change
    }

    /// The name of the duty's owner.
    pub fn owner(&self) -> &str {
        &self.owner
    }

    /// The name of the owner's successor, other than the owner's.
    pub fn successor(&self) -> &str {
        &self.successor
    }

    /// The duty's deadline, in whole seconds from the moment the request is accepted.
    pub fn duty_deadline_seconds(&self) -> u64 {
        self.duty_deadline_seconds
    }

    /// The request's deadline, in whole seconds from the moment the request is accepted; above the
    /// duty's deadline.
    pub fn deadline_seconds(&self) -> u64 {
        self.deadline_seconds
    }

    /// The path of the result file.
    pub fn result(&self) -> &Path {
        &self.result
    }

    /// `runs/<id>` beside the result file groups attempts by stage.
    pub fn runs(&self) -> PathBuf {
        let beside = self.result.parent().unwrap_or(Path::new("/"));
        beside.join(RUNS).join(&self.id)
    }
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
