//! The reading rules that the request and the result share: one JSON object whose `version` is 0,
//! read field by field so that every refusal names its field.

use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde_json::value::RawValue;
use std::collections::btree_map::{BTreeMap, Entry};
use std::path::{Path, PathBuf};
use std::{error, fmt, io};

/// The one version of both formats. The value 0 names what a release states in
/// `docs/contract/v0.md`, and it promises nothing from one release to the next.
pub(crate) const VERSION: u64 = 0;

/// Why a request or result file was refused, or could not be read or written.
#[derive(Debug)]
pub enum FormatError {
    /// The file could not be read or written, or its path names no result: a path that ends
    /// with `/` or `/.`, or a file name with the writer's staging prefix. A request file whose
    /// absolute path or whose bytes are not UTF-8 text is refused as one that could not be read.
    Io { path: PathBuf, source: io::Error },
    /// A failure to parse the bytes as one JSON object in UTF-8.
    Json(serde_json::Error),
    /// A field is missing, repeated, unknown, or holds a value outside the format's rules.
    Field { field: String, problem: String },
    /// An entry other than this result stands at the path already: another result, a file that
    /// reads as no result, or an entry other than a regular file, such as a symbolic link, a
    /// directory or a pipe. This writer leaves it in place; its durability is its own writer's.
    Stands { path: PathBuf },
}

impl FormatError {
    /// The name of the refused field, where the refusal is about one field. The name of an
    /// unknown or a repeated field is given as the file holds it, with any control character
    /// in it; `Display` shows it escaped.
    pub fn field(&self) -> Option<&str> {
        match self {
            FormatError::Field { field, .. } => Some(field),
            _ => None,
        }
    }

    pub(crate) fn io(path: &Path, source: io::Error) -> Self {
        FormatError::Io {
            path: path.to_path_buf(),
            source,
        }
    }

    pub(crate) fn stands(path: &Path) -> Self {
        FormatError::Stands {
            path: path.to_path_buf(),
        }
    }
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FormatError::Io { path, source } => write!(f, "{}: {source}", path.display()),
            FormatError::Json(source) => write!(f, "not one JSON object: {source}"),
            // An unknown or a repeated field's name comes from the file, so it is shown escaped:
            // no control character of the file reaches a terminal or opens a line in a log.
            FormatError::Field { field, problem } => {
                write!(f, "field `{}`: {problem}", field.escape_debug())
            }
            FormatError::Stands { path } => {
                write!(
                    f,
                    "{}: another file stands there already and stays",
                    path.display()
                )
            }
        }
    }
}

/// `Display` prints the inner error, so `source` gives none: a reporter that walks the chain
/// prints each message once.
impl error::Error for FormatError {}

/// A refusal of the field `field`.
pub(crate) fn refuse(field: &str, problem: impl Into<String>) -> FormatError {
    FormatError::Field {
        field: field.to_owned(),
        problem: problem.into(),
    }
}

/// The fields of one file, each held as its JSON text until a rule takes it by name. Fields
/// remaining after validation are unknown.
pub(crate) struct Fields(BTreeMap<String, Box<RawValue>>);

impl Fields {
    /// A repeated `version` takes precedence over a missing or invalid `version`, and `version`
    /// errors take precedence over other repeated fields, so the field rules run only on a file
    /// of this version.
    pub(crate) fn parse(bytes: &[u8]) -> Result<Self, FormatError> {
        let Distinct { fields, repeated } =
            serde_json::from_slice(bytes).map_err(FormatError::Json)?;
        let mut fields = Fields(fields);
        if repeated.iter().any(|name| name == "version") {
            return Err(refuse("version", "repeated"));
        }
        let found = fields
            .0
            .remove("version")
            .ok_or_else(|| refuse("version", "missing"))?;
        if serde_json::from_str::<u64>(found.get()).ok() != Some(VERSION) {
            return Err(refuse(
                "version",
                format!("expected {VERSION}, found {}", found.get()),
            ));
        }
        match repeated.first() {
            Some(name) => Err(refuse(name, "repeated")),
            None => Ok(fields),
        }
    }

    /// Takes a field that must hold a non-empty string.
    pub(crate) fn string(&mut self, name: &str) -> Result<String, FormatError> {
        self.optional_string(name)?
            .ok_or_else(|| refuse(name, "missing"))
    }

    /// When present, the field must contain a string that [`holds_string`] passes.
    pub(crate) fn optional_string(&mut self, name: &str) -> Result<Option<String>, FormatError> {
        let Some(found) = self.0.remove(name) else {
            return Ok(None);
        };
        match serde_json::from_str::<String>(found.get()) {
            Ok(text) if holds_string(&text) => Ok(Some(text)),
            _ => Err(refuse(
                name,
                format!(
                    "expected a non-empty string free of NUL, found {}",
                    found.get()
                ),
            )),
        }
    }

    /// Takes a field that must hold a whole number of seconds.
    pub(crate) fn seconds(&mut self, name: &str) -> Result<u64, FormatError> {
        let found = self.0.remove(name).ok_or_else(|| refuse(name, "missing"))?;
        serde_json::from_str::<u64>(found.get()).map_err(|_| {
            refuse(
                name,
                format!("expected whole seconds, found {}", found.get()),
            )
        })
    }

    /// Refuses a field that no rule took, naming one of them.
    pub(crate) fn finish(self) -> Result<(), FormatError> {
        match self.0.keys().next() {
            Some(name) => Err(refuse(name, "unknown field")),
            None => Ok(()),
        }
    }
}

pub(crate) fn check_id(field: &str, value: &str) -> Result<(), FormatError> {
    if !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        Ok(())
    } else {
        Err(refuse(
            field,
            format!("expected ASCII letters, digits, - and _ alone, found {value:?}"),
        ))
    }
}

/// The rule of every string of both formats: not empty, and free of NUL, which no path or
/// process argument can carry. The readers hold a file's strings to it, and the request's reader
/// holds the path it is handed to it as well.
pub(crate) fn holds_string(text: &str) -> bool {
    !text.is_empty() && !text.contains('\0')
}

/// A JSON object's fields with the first value of each name, and each name that repeats, so
/// that the reader refuses a repeated field by its name.
struct Distinct {
    fields: BTreeMap<String, Box<RawValue>>,
    repeated: Vec<String>,
}

impl<'de> Deserialize<'de> for Distinct {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(DistinctVisitor)
    }
}

struct DistinctVisitor;

impl<'de> Visitor<'de> for DistinctVisitor {
    type Value = Distinct;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Distinct, A::Error> {
        let mut fields = BTreeMap::new();
        let mut repeated = Vec::new();
        while let Some(name) = access.next_key::<String>()? {
            let value: Box<RawValue> = access.next_value()?;
            match fields.entry(name) {
                Entry::Occupied(entry) => repeated.push(entry.key().clone()),
                Entry::Vacant(entry) => {
                    entry.insert(value);
                }
            }
        }
        Ok(Distinct { fields, repeated })
    }
}
