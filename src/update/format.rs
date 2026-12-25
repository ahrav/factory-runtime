//! The reading rules that the request, the holders file, the limits' file, the result, the
//! record's read-out and a checkpoint's manifest share: one JSON object whose `version` is 0,
//! read field by field so that every refusal names its field; and the RFC 3339 form of a moment.

use serde::de::{Deserialize, DeserializeOwned, Deserializer, MapAccess, Visitor};
use serde_json::value::RawValue;
use std::collections::btree_map::{BTreeMap, Entry};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{error, fmt, io};

/// The one version of the request, the holders file, the limits' file, the result, the record
/// and a checkpoint's layout. The value 0 names what a release states in `docs/contract/v0.md`
/// for the request, the result and the limits' file, and since its part 11 for the record's
/// read-out; the holders file and a checkpoint's layout stand outside that contract. The value
/// promises nothing from one release to the next.
pub(crate) const VERSION: u64 = 0;

/// The one form of a moment that [`rfc3339`] writes and [`parse_rfc3339`] reads, as a refusal
/// names it.
pub const MOMENT_FORM: &str = "YYYY-MM-DDTHH:MM:SS.mmmZ";

/// Why a request, a holders file, a limits' file, a result, a record's read-out or a manifest
/// was refused, or could not be read or written.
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
    /// A text that the record's read-in refused: the record it gives reads out otherwise from
    /// this line on, ahead of its first member or at the end of the text.
    ReadOut { line: usize },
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

    /// The refusal of a field of the entry `place` of a list, named as `<place>.<field>`.
    pub(crate) fn within(self, place: &str) -> Self {
        match self {
            FormatError::Field { field, problem } => FormatError::Field {
                field: format!("{place}.{field}"),
                problem,
            },
            other => other,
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
            FormatError::ReadOut { line } => {
                write!(f, "the record read in reads out otherwise at line {line}")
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

/// The system's `error` at `path`, of its kind, with the path ahead of its words.
pub fn named(path: &Path, error: io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}

/// `text` with each control character escaped, so that a text from a file opens no line in what
/// prints it and reaches no terminal as a control; any other character stands as it is.
pub fn shown(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_control() {
            out.extend(c.escape_default());
        } else {
            out.push(c);
        }
    }
    out
}

/// The characters of a refused value that a refusal shows: its first 64, and `...` where it runs
/// on. JSON text gets its control characters alone escaped. The refusals of a value by the
/// request's, the result's, the holders file's and the limits' file's readers show it through
/// this one function, so each is one line of a bounded length whatever the file holds.
fn cut(value: &str) -> String {
    const SHOWN: usize = 64;
    let mut chars = value.chars();
    let head: String = chars.by_ref().take(SHOWN).collect();
    let more = if chars.next().is_some() { "..." } else { "" };
    head + more
}

pub(crate) fn excerpt(value: &str) -> String {
    cut(value).escape_debug().to_string()
}

fn raw_excerpt(found: &RawValue) -> String {
    shown(&cut(found.get()))
}

/// The fields of one file, each held as its JSON text until a rule takes it by name. Fields
/// remaining after validation are unknown.
pub(crate) struct Fields(BTreeMap<String, Box<RawValue>>);

impl Fields {
    /// A repeated `version` takes precedence over a missing or invalid `version`, and `version`
    /// errors take precedence over other repeated fields, so the field rules run only on a file
    /// of this version.
    pub(crate) fn parse(bytes: &[u8]) -> Result<Self, FormatError> {
        let Distinct { fields, repeated } = Distinct::parse(bytes)?;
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
                format!("expected {VERSION}, found {}", raw_excerpt(&found)),
            ));
        }
        match repeated.first() {
            Some(name) => Err(refuse(name, "repeated")),
            None => Ok(fields),
        }
    }

    /// The fields of one JSON object that states no version of its own, with a repeated field
    /// refused by its name.
    pub(crate) fn unversioned(bytes: &[u8]) -> Result<Self, FormatError> {
        let Distinct { fields, repeated } = Distinct::parse(bytes)?;
        match repeated.first() {
            Some(name) => Err(refuse(name, "repeated")),
            None => Ok(Fields(fields)),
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
                    raw_excerpt(&found)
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
                format!("expected whole seconds, found {}", raw_excerpt(&found)),
            )
        })
    }

    /// Takes a field and reads its value as a `T`, where the field stands. The reader's message
    /// can quote a key of the file, so its control characters are escaped: a refusal is one line.
    pub(crate) fn take<T: DeserializeOwned>(
        &mut self,
        name: &str,
    ) -> Result<Option<T>, FormatError> {
        let Some(found) = self.0.remove(name) else {
            return Ok(None);
        };
        serde_json::from_str(found.get())
            .map(Some)
            .map_err(|e| refuse(name, shown(&e.to_string())))
    }

    /// Takes a field that must stand and reads its value as a `T`.
    pub(crate) fn require<T: DeserializeOwned>(&mut self, name: &str) -> Result<T, FormatError> {
        self.take(name)?.ok_or_else(|| refuse(name, "missing"))
    }

    /// Takes a field that must hold a whole number of 1 or more.
    pub(crate) fn positive(&mut self, name: &str) -> Result<u64, FormatError> {
        let found = self.0.remove(name).ok_or_else(|| refuse(name, "missing"))?;
        match serde_json::from_str::<u64>(found.get()) {
            Ok(number) if number > 0 => Ok(number),
            _ => Err(refuse(
                name,
                format!(
                    "expected a whole number of 1 or more, found {}",
                    raw_excerpt(&found)
                ),
            )),
        }
    }

    /// Takes a field that must hold a list of JSON objects, each read as the file is, with no
    /// version of its own, and returns each with its place, `<name>[<n>]`, where the first
    /// entry's `n` is 0: a repeated field of an entry is refused here, and an entry that is no
    /// object as well, each by its place.
    pub(crate) fn entries(&mut self, name: &str) -> Result<Vec<(String, Fields)>, FormatError> {
        let found = self.0.remove(name).ok_or_else(|| refuse(name, "missing"))?;
        let items: Vec<Box<RawValue>> = serde_json::from_str(found.get()).map_err(|_| {
            refuse(
                name,
                format!("expected a list of objects, found {}", raw_excerpt(&found)),
            )
        })?;
        let entry = |(n, item): (usize, Box<RawValue>)| {
            let place = format!("{name}[{n}]");
            match serde_json::from_str::<Distinct>(item.get()) {
                Err(_) => Err(refuse(&place, "expected an object")),
                Ok(Distinct { repeated, .. }) if !repeated.is_empty() => {
                    Err(refuse(&format!("{place}.{}", repeated[0]), "repeated"))
                }
                Ok(Distinct { fields, .. }) => Ok((place, Fields(fields))),
            }
        };
        items.into_iter().enumerate().map(entry).collect()
    }

    /// Refuses a field that no rule took, naming one of them.
    pub(crate) fn finish(self) -> Result<(), FormatError> {
        match self.0.keys().next() {
            Some(name) => Err(refuse(name, "unknown field")),
            None => Ok(()),
        }
    }
}

/// The moment `at` as RFC 3339 in UTC to the millisecond, `YYYY-MM-DDTHH:MM:SS.mmmZ`, by the
/// arithmetic of the proleptic Gregorian calendar: a fraction of a millisecond is dropped, and a
/// moment ahead of 1970 counts back from it.
pub fn rfc3339(at: SystemTime) -> String {
    let nanos = match at.duration_since(UNIX_EPOCH) {
        Ok(since) => since.as_nanos() as i128,
        Err(ahead) => -(ahead.duration().as_nanos() as i128),
    };
    let millis = nanos.div_euclid(1_000_000);
    let (days, of_day) = (millis.div_euclid(86_400_000), millis.rem_euclid(86_400_000));
    // The civil date of a day count, in years that begin on 1 March, so a leap day ends a year,
    // and in eras of 400 years of 146097 days each.
    let shifted = days + 719_468;
    let (era, of_era) = (shifted.div_euclid(146_097), shifted.rem_euclid(146_097));
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let day_of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = era * 400 + year_of_era + i128::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        of_day / 3_600_000,
        of_day / 60_000 % 60,
        of_day / 1000 % 60,
        of_day % 1000
    )
}

/// The moment that `text` gives in the one form [`rfc3339`] writes, `YYYY-MM-DDTHH:MM:SS.mmmZ`,
/// or `None` for any other text: an offset in place of `Z`, a fraction of another length, or a
/// date or a time outside the calendar, which [`rfc3339`] would write otherwise.
pub fn parse_rfc3339(text: &str) -> Option<SystemTime> {
    let form = b"0000-00-00T00:00:00.000Z";
    let shaped = text.len() == form.len()
        && text.bytes().zip(form).all(|(c, f)| match f {
            b'0' => c.is_ascii_digit(),
            f => c == *f,
        });
    if !shaped {
        return None;
    }
    let n = |from: usize, to: usize| text[from..to].parse::<i128>().unwrap_or_default();
    let (year, month, day) = (n(0, 4), n(5, 7), n(8, 10));
    let of_day = ((n(11, 13) * 60 + n(14, 16)) * 60 + n(17, 19)) * 1000 + n(20, 23);
    // The day count of a civil date, in years that begin on 1 March: the inverse of `rfc3339`'s.
    let shifted = year - i128::from(month <= 2);
    let (era, year_of_era) = (shifted.div_euclid(400), shifted.rem_euclid(400));
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let days = era * 146_097 + year_of_era * 365 + year_of_era / 4 - year_of_era / 100
        + day_of_year
        - 719_468;
    let millis = days * 86_400_000 + of_day;
    let since = Duration::from_millis(u64::try_from(millis.unsigned_abs()).ok()?);
    let at = if millis < 0 {
        UNIX_EPOCH.checked_sub(since)?
    } else {
        UNIX_EPOCH.checked_add(since)?
    };
    (rfc3339(at) == text).then_some(at)
}

/// The rule of an `id`: ASCII letters, digits, `-` and `_`, one at least; refused by `field`.
pub fn check_id(field: &str, value: &str) -> Result<(), FormatError> {
    if !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        Ok(())
    } else {
        Err(refuse(
            field,
            format!(
                "expected ASCII letters, digits, - and _ alone, found \"{}\"",
                excerpt(value)
            ),
        ))
    }
}

/// The rule of every string of the request, the holders file, the limits' file and the result:
/// not empty, and free of NUL, which no path or process argument can carry. The readers hold a
/// file's strings to it, and the request's and the limits' readers hold the path they are handed
/// to it as well.
pub(crate) fn holds_string(text: &str) -> bool {
    !text.is_empty() && !text.contains('\0')
}

/// A JSON object's fields with the first value of each name, and each name that repeats, so
/// that a file's reader refuses a repeated field by its name, and an answer's one of its two.
pub(super) struct Distinct {
    pub(super) fields: BTreeMap<String, Box<RawValue>>,
    pub(super) repeated: Vec<String>,
}

impl Distinct {
    fn parse(bytes: &[u8]) -> Result<Self, FormatError> {
        serde_json::from_slice(bytes).map_err(FormatError::Json)
    }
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
