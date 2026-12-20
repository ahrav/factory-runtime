//! The request file: one dashboard update, as the requester wrote it.

use super::format::{check_id, refuse, Fields, FormatError};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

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
    /// Reads the request file at `path`, refusing another version, a missing field, an unknown
    /// field and a value outside the rules, each by the field's name. Its relative paths are
    /// read against the directory that holds it and come out absolute. Since the target's path
    /// stands in the instructions as one line of text, a target that, read so, is not UTF-8 or
    /// holds a line break is refused as a value of `target`.
    pub fn read(path: &Path) -> Result<Self, FormatError> {
        let text = fs::read_to_string(path).map_err(|source| FormatError::io(path, source))?;
        let mut fields = Fields::parse(&text)?;
        let path = std::path::absolute(path).map_err(|source| FormatError::io(path, source))?;
        let base = path.parent().unwrap_or(Path::new("/"));
        let id = fields.string("id")?;
        check_id("id", &id)?;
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

    /// Refuses an id, an owner or a successor that holds a character outside those of an id, by
    /// the field's name, since each names a file or a directory. [`Request::read`] checks the id
    /// already; a request that reached a process by its serde form is checked here again.
    pub fn check_names(&self) -> Result<(), FormatError> {
        check_id("id", &self.id)?;
        check_id("owner", &self.owner)?;
        check_id("successor", &self.successor)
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
