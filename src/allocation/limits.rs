//! The limits' file: one JSON object of `version` 0 that names the directory of the leads'
//! instructions and, for each scope and responsibility, the factory's limits.

use crate::update::{check_id, holds_string, refuse, Fields, FormatError, MAX_DEADLINE_SECONDS};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The limits of one scope and responsibility, a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limit {
    /// The most leads of the key that are not retired, those the factory named counted; 1 or
    /// more.
    pub leads_at_most: u64,
    /// The most open duties of the key that one lead holds; 1 or more.
    pub held_at_most: u64,
    /// The span that spare lasts ahead of a retirement, in whole seconds: 0 or more, and at most
    /// 100 years.
    pub spare_seconds: u64,
    /// How long an asked lead has to answer once its ask is laid, in whole seconds: 1 or more, and
    /// at most 100 years.
    pub ask_seconds: u64,
}

impl Limit {
    /// The moment at which an ask laid at `laid` lapses where no answer of it has counted; none
    /// where it passes what a moment holds, which no task reaches.
    pub(super) fn lapse(&self, laid: SystemTime) -> Option<SystemTime> {
        laid.checked_add(Duration::from_secs(self.ask_seconds))
    }
}

/// A limits' file that the reader accepted: the directory of the leads' instructions, absolute,
/// and each key's limits, a key at most once. Two limits are equal where the directories, as
/// the reader gives them, and the entries, as a set by key, are equal. It has no serde form: in a
/// message or a carried record it travels as the file's path and text, which [`Limits::parse`]
/// reads again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    instructions: PathBuf,
    limits: BTreeMap<(String, String), Limit>,
}

impl Limits {
    /// The one reader of a limits' file, by the request's rules, from the file's absolute path
    /// and its text alone: no file, no clock and no working directory. It refuses a `path` that
    /// is not absolute or holds a NUL, as a value of `path`; a text that is not one JSON object,
    /// as such, with no field named; and, each by the field's name, another version, a repeated
    /// field, a missing field, a value of another type and an unknown field.
    ///
    /// `instructions` is a directory read against the directory of `path`, with its `.` parts
    /// dropped. `limits` lists objects of `scope`, `responsibility`, `leads_at_most`,
    /// `held_at_most`, `spare_seconds` and `ask_seconds`, all required: the first two are ids by
    /// the request's rule, the two bounds whole numbers of 1 or more, `spare_seconds` whole seconds
    /// of at most 100 years, and `ask_seconds` the same but 1 or more. The field of an entry reads
    /// `limits[<n>].<field>`, the first entry's `n`
    /// being 0, an entry that is no object `limits[<n>]`, and a key that stands a second time is
    /// refused by that entry's `responsibility`. An empty list is taken and rules no key.
    ///
    /// Reading the file authorizes nothing and lays nothing under `instructions`.
    pub fn parse(path: &str, text: &str) -> Result<Limits, FormatError> {
        if !Path::new(path).is_absolute() || !holds_string(path) {
            return Err(refuse(
                "path",
                "expected the limits' file's absolute path, free of NUL",
            ));
        }
        let mut fields = Fields::parse(text.as_bytes())?;
        let named = fields.string("instructions")?;
        let entries = fields.entries("limits")?;
        fields.finish()?;
        let path = Path::new(path);
        let base = path.parent().unwrap_or(path);
        let instructions = base.join(named).components().collect();
        let mut limits = BTreeMap::new();
        for (place, mut entry) in entries {
            let read = || {
                let scope = entry.string("scope")?;
                let responsibility = entry.string("responsibility")?;
                let limit = Limit {
                    leads_at_most: entry.positive("leads_at_most")?,
                    held_at_most: entry.positive("held_at_most")?,
                    spare_seconds: entry.seconds("spare_seconds")?,
                    ask_seconds: entry.positive("ask_seconds")?,
                };
                entry.finish()?;
                check_id("scope", &scope)?;
                check_id("responsibility", &responsibility)?;
                for (name, seconds) in [
                    ("spare_seconds", limit.spare_seconds),
                    ("ask_seconds", limit.ask_seconds),
                ] {
                    if seconds > MAX_DEADLINE_SECONDS {
                        return Err(refuse(
                            name,
                            format!("expected at most {MAX_DEADLINE_SECONDS}, 100 years"),
                        ));
                    }
                }
                Ok(((scope, responsibility), limit))
            };
            let (key, limit) = read().map_err(|e| e.within(&place))?;
            if limits.insert(key, limit).is_some() {
                let problem = "the scope and responsibility stand at an earlier entry";
                return Err(refuse(&format!("{place}.responsibility"), problem));
            }
        }
        Ok(Limits {
            instructions,
            limits,
        })
    }

    /// The directory under which the runtime lays the leads' instructions.
    pub fn instructions(&self) -> &Path {
        &self.instructions
    }

    /// The limits of the key of `scope` and `responsibility`, where the file names it.
    pub fn limit(&self, scope: &str, responsibility: &str) -> Option<&Limit> {
        self.limits
            .get(&(scope.to_owned(), responsibility.to_owned()))
    }

    /// Each key with its limits, by scope and then responsibility.
    pub fn entries(&self) -> impl Iterator<Item = ((&str, &str), &Limit)> {
        (self.limits.iter()).map(|((scope, responsibility), limit)| {
            ((scope.as_str(), responsibility.as_str()), limit)
        })
    }
}
