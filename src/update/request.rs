//! The request file: one dashboard update, as the requester wrote it.

use super::format::{check_id, refuse, Fields, FormatError};
use std::fs;
use std::path::{Path, PathBuf};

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
    /// Reads the request file at `path`, refusing another version, a missing field, an unknown
    /// field and a value outside the rules, each by the field's name.
    pub fn read(path: &Path) -> Result<Self, FormatError> {
        let text = fs::read_to_string(path).map_err(|source| FormatError::io(path, source))?;
        let mut fields = Fields::parse(&text)?;
        let base = path.parent().unwrap_or(Path::new(""));
        let id = fields.string("id")?;
        check_id(&id)?;
        let target = resolve(base, "target", fields.string("target")?)?;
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
                format!("expected fewer than deadline_seconds ({deadline_seconds}), found {duty_deadline_seconds}"),
            ));
        }
        let result = resolve(base, "result", fields.string("result")?)?;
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

    /// The request's id: letters, digits, `-` and `_` alone.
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

/// Reads `value` against `base`. The path must be UTF-8, since the instructions carry it as text.
fn resolve(base: &Path, field: &str, value: String) -> Result<PathBuf, FormatError> {
    let path = base.join(value);
    match path.to_str() {
        Some(_) => Ok(path),
        None => Err(refuse(field, "expected a path that reads as UTF-8 text")),
    }
}
