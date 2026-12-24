//! The holders file: who holds each address, as the caller gives it to the worker. The runtime
//! reads it and grants no use by it; who may write it is the caller's to decide.

use super::format::{check_id, refuse, Fields, FormatError};
use super::request::MAX_NAME_BYTES;
use super::result::open_regular;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

/// The holder of a duty and its successor: a request's pair, or an entry of the holders file.
/// Both are ids, since each names a directory, and they differ.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Holding {
    pub owner: String,
    pub successor: String,
}

impl Holding {
    /// Holds the pair to the request's rules for a name, each refusal by the field's name: each
    /// is an id of at most [`MAX_NAME_BYTES`] bytes, since each names a directory, and they
    /// differ. The request's reader and the holders file's reader both call it.
    pub(crate) fn check(&self) -> Result<(), FormatError> {
        for (field, name) in [("owner", &self.owner), ("successor", &self.successor)] {
            check_id(field, name)?;
            if name.len() > MAX_NAME_BYTES {
                let problem = format!("expected at most {MAX_NAME_BYTES} bytes");
                return Err(refuse(field, problem));
            }
        }
        if self.successor == self.owner {
            return Err(refuse(
                "successor",
                "expected a name other than the owner's",
            ));
        }
        Ok(())
    }
}

/// The most bytes of a holders file: 1 MiB, a working value, which holds over a thousand entries
/// of the longest owner and successor. A file named by mistake ends the worker's start, and not
/// its memory.
const HOLDERS_BYTES: usize = 1024 * 1024;

/// A holders file that the reader accepted: each address, a scope and a responsibility, with
/// its holding. A worker given no file holds the default, which names no address.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Holders(BTreeMap<(String, String), Holding>);

impl Holders {
    /// Reads the file at `path` whole by [`Holders::parse`], and no further than one byte above
    /// 1,048,576 bytes: a longer file is refused by `text`, with that bound. An entry that is no
    /// regular file and no link to one, on which it waits for no writer, and a failed read are
    /// refused with [`FormatError::Io`], which names the path.
    pub fn read(path: &Path) -> Result<Self, FormatError> {
        let fail = |source| FormatError::io(path, source);
        let (mut bytes, limit) = (Vec::new(), HOLDERS_BYTES as u64 + 1);
        let file = open_regular(path).map_err(fail)?;
        file.take(limit).read_to_end(&mut bytes).map_err(fail)?;
        if bytes.len() > HOLDERS_BYTES {
            let problem = format!("expected at most {HOLDERS_BYTES} bytes, found more");
            return Err(refuse("text", problem));
        }
        Holders::parse(&bytes)
    }

    /// The one reader of a holders file, by the request's rules: one JSON object of `version` 0,
    /// its version read first, whose one other field `holders` lists objects of `scope`,
    /// `responsibility`, `owner` and `successor`, each an id by the request's rules for a name,
    /// with the successor other than the owner. A missing, repeated or unknown field, and a
    /// value outside the rules, are refused by the field's name, which for an entry's field
    /// reads `holders[<n>].<field>`, the first entry's `n` being 0; an address that stands a
    /// second time is refused by that entry's `responsibility`.
    pub fn parse(bytes: &[u8]) -> Result<Self, FormatError> {
        let mut fields = Fields::parse(bytes)?;
        let entries = fields.entries("holders")?;
        fields.finish()?;
        let mut holders = BTreeMap::new();
        for (place, mut entry) in entries {
            let read = || {
                let scope = entry.string("scope")?;
                let responsibility = entry.string("responsibility")?;
                let holding = Holding {
                    owner: entry.string("owner")?,
                    successor: entry.string("successor")?,
                };
                entry.finish()?;
                check_id("scope", &scope)?;
                check_id("responsibility", &responsibility)?;
                holding.check()?;
                Ok::<_, FormatError>(((scope, responsibility), holding))
            };
            let (address, holding) = read().map_err(|e| e.within(&place))?;
            if holders.insert(address, holding).is_some() {
                let problem = "the address stands at an earlier entry";
                return Err(refuse(&format!("{place}.responsibility"), problem));
            }
        }
        Ok(Holders(holders))
    }

    /// The holding of the address of `scope` and `responsibility`, where the file names one.
    pub fn holding(&self, scope: &str, responsibility: &str) -> Option<&Holding> {
        self.0.get(&(scope.to_owned(), responsibility.to_owned()))
    }
}
