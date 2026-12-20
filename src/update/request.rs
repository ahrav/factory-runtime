//! The request file: one dashboard update, as the requester wrote it.

use super::format::{check_id, refuse, Fields, FormatError};
use std::fs;
use std::io::{self, ErrorKind};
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
    /// field and a value outside the rules, each by the field's name. Its relative paths are
    /// read against the directory that holds it and come out absolute. Since the target's path
    /// stands in the instructions as one line of text, a directory whose path is not UTF-8 or
    /// holds a line break is refused with [`FormatError::Io`].
    pub fn read(path: &Path) -> Result<Self, FormatError> {
        let text = fs::read_to_string(path).map_err(|source| FormatError::io(path, source))?;
        let mut fields = Fields::parse(&text)?;
        let path = std::path::absolute(path).map_err(|source| FormatError::io(path, source))?;
        let base = path.parent().unwrap_or(Path::new("/"));
        if base.to_str().is_none_or(|text| text.contains(['\n', '\r'])) {
            let problem = "the directory's path is not one line of UTF-8 text";
            return Err(FormatError::io(
                base,
                io::Error::new(ErrorKind::InvalidData, problem),
            ));
        }
        let id = fields.string("id")?;
        check_id(&id)?;
        let target = fields.string("target")?;
        one_line("target", &target)?;
        let target = base.join(target);
        let change = fields.string("change")?;
        one_line("change", &change)?;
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
        let result = base.join(fields.string("result")?);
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

/// Refuses a value that would end its line in an instruction's list.
fn one_line(field: &str, value: &str) -> Result<(), FormatError> {
    if value.contains(['\n', '\r']) {
        return Err(refuse(field, "expected one line of text"));
    }
    Ok(())
}
