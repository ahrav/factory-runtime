//! The reading rules that the request and the result share: one JSON object whose `version` is 0,
//! read field by field so that every refusal names its field.

use serde::de::{self, Deserialize, Deserializer, MapAccess, Visitor};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::{error, fmt, io};

/// The one version of both formats. The value 0 marks them as unstable until the first release.
pub(crate) const VERSION: u64 = 0;

/// Why a request or result file was refused, or could not be read or written.
#[derive(Debug)]
pub enum FormatError {
    /// The file could not be read or written.
    Io { path: PathBuf, source: io::Error },
    /// The text is not one JSON object with distinct field names.
    Json(serde_json::Error),
    /// A field is missing, unknown, or holds a value outside the format's rules.
    Field { field: String, problem: String },
    /// A file other than this result stands at the path already: another result, or a file that
    /// reads as no result. This writer leaves it in place; its durability is its own writer's.
    Stands { path: PathBuf },
}

impl FormatError {
    /// The name of the refused field, where the refusal is about one field.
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
            FormatError::Json(source) => {
                write!(f, "not one JSON object with distinct fields: {source}")
            }
            FormatError::Field { field, problem } => write!(f, "field `{field}`: {problem}"),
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

/// The fields of one file, taken one by one. A field that no rule takes is unknown.
pub(crate) struct Fields(Map<String, Value>);

impl Fields {
    /// Parses `text` and checks its version ahead of every other field, so that a file of
    /// another version is never read as this one.
    pub(crate) fn parse(text: &str) -> Result<Self, FormatError> {
        let Distinct(map) = serde_json::from_str(text).map_err(FormatError::Json)?;
        let mut fields = Fields(map);
        match fields.0.remove("version") {
            None => Err(refuse("version", "missing")),
            Some(found) if found.as_u64() == Some(VERSION) => Ok(fields),
            Some(found) => Err(refuse(
                "version",
                format!("expected {VERSION}, found {found}"),
            )),
        }
    }

    /// Takes a field that must hold a non-empty string.
    pub(crate) fn string(&mut self, name: &str) -> Result<String, FormatError> {
        self.optional_string(name)?
            .ok_or_else(|| refuse(name, "missing"))
    }

    /// Takes a field that may be absent and otherwise holds a non-empty string.
    pub(crate) fn optional_string(&mut self, name: &str) -> Result<Option<String>, FormatError> {
        match self.0.remove(name) {
            None => Ok(None),
            Some(Value::String(text)) if !text.is_empty() => Ok(Some(text)),
            Some(found) => Err(refuse(
                name,
                format!("expected a non-empty string, found {found}"),
            )),
        }
    }

    /// Takes a field that must hold a whole number of seconds.
    pub(crate) fn seconds(&mut self, name: &str) -> Result<u64, FormatError> {
        match self.0.remove(name) {
            None => Err(refuse(name, "missing")),
            Some(found) => found
                .as_u64()
                .ok_or_else(|| refuse(name, format!("expected whole seconds, found {found}"))),
        }
    }

    /// Refuses a field that no rule took, naming one of them.
    pub(crate) fn finish(self) -> Result<(), FormatError> {
        match self.0.keys().next() {
            Some(name) => Err(refuse(name, "unknown field")),
            None => Ok(()),
        }
    }
}

/// Checks the value of the field `field` as an id: ASCII letters, digits, `-` and `_` alone,
/// since the value names a file or a directory. The caller has refused an empty value already.
pub(crate) fn check_id(field: &str, value: &str) -> Result<(), FormatError> {
    if value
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

/// A JSON object read with every field name distinct, so that a repeated `version` cannot hide
/// behind a later one.
struct Distinct(Map<String, Value>);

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
        let mut map = Map::new();
        while let Some(name) = access.next_key::<String>()? {
            let value: Value = access.next_value()?;
            if map.contains_key(&name) {
                return Err(de::Error::custom(format!("duplicate field `{name}`")));
            }
            map.insert(name, value);
        }
        Ok(Distinct(map))
    }
}
