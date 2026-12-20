//! The request file: one dashboard update, as the requester wrote it.

use super::format::{check_id, refuse, Fields, FormatError};
use super::result::holds_result;
use std::fs;
use std::path::{Path, PathBuf};

/// The rule of the request's `result` field, which a refusal states.
const RESULT_RULE: &str =
    "expected a path of UTF-8 text that ends with a file name outside the writer's staging names";

/// A request that the reader accepted. Every field holds a value inside the format's rules, and
/// a relative path is resolved against the directory that holds the request file.
#[derive(Clone, Debug, PartialEq, Eq)]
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
        check_id(&id)?;
        let target = base.join(fields.string("target")?);
        if target
            .to_str()
            .is_none_or(|text| text.contains(['\n', '\r']))
        {
            let problem =
                "expected a path that, read against the request's directory, is one line \
                           of UTF-8 text";
            return Err(refuse("target", problem));
        }
        let change = fields.string("change")?;
        if change.contains(['\n', '\r']) {
            return Err(refuse("change", "expected one line of text"));
        }
        let owner = fields.string("owner")?;
        let successor = fields.string("successor")?;
        if successor == owner {
            return Err(refuse(
                "successor",
                "expected a name other than the owner's",
            ));
        }
        let duty_deadline_seconds = fields.seconds("duty_deadline_seconds")?;
        let deadline_seconds = fields.seconds("deadline_seconds")?;
        if duty_deadline_seconds >= deadline_seconds {
            return Err(refuse(
                "duty_deadline_seconds",
                format!(
                    "expected fewer than deadline_seconds ({}), found {}",
                    deadline_seconds, duty_deadline_seconds
                ),
            ));
        }
        let field = fields.string("result")?;
        if !holds_result(Path::new(&field)) {
            return Err(refuse("result", RESULT_RULE));
        }
        let result = base.join(&field);
        if result.to_str().is_none() {
            return Err(refuse("result", RESULT_RULE));
        }
        fields.finish()?;
        Ok(Request {
            id,
            target,
            change,
            owner,
            successor,
            duty_deadline_seconds,
            deadline_seconds,
            result,
        })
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
}
