//! The limits' file: one JSON object of `version` 0 that names the directory of the leads'
//! instructions and, for each scope and responsibility, the factory's limits.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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
}

/// A limits' file that the reader accepted: the directory of the leads' instructions, absolute,
/// and each key's limits, a key at most once. Two limits are equal where the directories, as
/// the reader gives them, and the entries, as a set by key, are equal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    instructions: PathBuf,
    limits: BTreeMap<(String, String), Limit>,
}

impl Limits {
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
