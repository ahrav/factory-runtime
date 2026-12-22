//! The allocation's record (D1, D2, D3 and D7 of the specification of scaling): the limits a
//! factory requested, under a version, and the latest summary of each open duty of the
//! namespace. It changes by [`transition`] alone, and [`task`] applies the events of one
//! workflow task in their one written order. Neither reads a clock, a file or an engine: the
//! task's time is an argument. [`Record::read_out`] writes the record as one JSON object with the
//! requested limits beside the actual counts, and [`read_back`] reads from such a text the
//! standing version and whether its limits are a file's.
//!
//! A change carries a limits' file as its path and its text, and the version it expects. Where
//! that is the standing version and the limits' reader takes the text, the record takes the next
//! version with the file's limits, in one step that touches no duty; any other change changes
//! nothing, so a version never falls. A tell carries a duty's summary: the record keeps, for each
//! open duty, the one of the greatest `authority_version`, then of the greatest `number`, and a
//! closed summary drops the duty. A task drops each duty whose `closes_by` its time reaches, so
//! the record holds no summary at or past that moment.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::SystemTime;

use serde::Serialize;

use super::Limits;
use crate::update::record::{Summary, WorkState};
use crate::update::rfc3339;

/// The version of the read-out's form.
const VERSION: u64 = 0;

/// What reaches the allocation's record: a change of the limits or a duty's tell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A change to the limits' file of this path and this text, which expects the record to
    /// stand at the version `expect`; the limits' reader refuses a path that is not absolute.
    Change {
        path: String,
        text: String,
        expect: u64,
    },
    /// A duty's summary, as the duty told it.
    Tell(Summary),
}

impl Event {
    /// The place of an event among the events of one workflow task, which [`task`] applies in
    /// this order: the changes, then the open tells, then the closing ones, each in the order of
    /// its arrival; so each duty's close applies behind that duty's open tells of the task.
    fn place(&self) -> u8 {
        match self {
            Event::Change { .. } => 0,
            Event::Tell(summary) if summary.work_state.is_some() => 1,
            Event::Tell(_) => 2,
        }
    }
}

/// The allocation of one namespace: the standing version with the moment of each version, the
/// limits that stand, and each open duty's latest summary by its request's id. It starts empty, at
/// version 0 with no limits and no duty ([`Record::default`]), and changes by [`transition`]
/// alone. Each moment of `versions` is the time of the task that took its change.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    /// Each version the record took, with the moment of its task, in order; the last one
    /// stands. It keeps no earlier limits.
    versions: Vec<(u64, SystemTime)>,
    /// The limits that stand; none at version 0.
    requested: Option<Limits>,
    /// Each open duty's summary, by its request's id.
    duties: BTreeMap<String, Summary>,
}

impl Record {
    /// The standing version: the last one the record took, and 0 until a change is taken.
    pub fn allocation_version(&self) -> u64 {
        self.versions.last().map_or(0, |&(version, _)| version)
    }

    /// Each version the record took, its number with the moment of its task, in order.
    pub fn versions(&self) -> &[(u64, SystemTime)] {
        &self.versions
    }

    /// The limits that stand; none at version 0.
    pub fn requested(&self) -> Option<&Limits> {
        self.requested.as_ref()
    }

    /// Each open duty's latest summary, by its request's id.
    pub fn duties(&self) -> impl Iterator<Item = &Summary> {
        self.duties.values()
    }

    /// The record as one JSON object of `version` 0, with a line's end behind it: the standing
    /// version, each version's number and moment, the requested limits (the resolved
    /// `instructions` and the entries by key) and, for each key with an open duty, each holder's
    /// open duties counted under the four words. As in a duty's read-out, a field that holds
    /// nothing is left out and a moment reads as RFC 3339. Keys stand by scope and then
    /// responsibility, and holders by name, the duties that name no holder counted first in one
    /// entry that names none; so the text is a function of the record alone, and two read-outs of
    /// one record are equal byte for byte. It lists no single duty.
    pub fn read_out(&self) -> String {
        // A duty that names no holder is keyed by `None`, which orders ahead of every name.
        let mut actual: BTreeMap<(&str, &str), BTreeMap<Option<&str>, Counts>> = BTreeMap::new();
        for duty in self.duties.values() {
            let key = (duty.scope.as_str(), duty.responsibility.as_str());
            let holders = actual.entry(key).or_default();
            let counts = holders.entry(duty.holder.as_deref()).or_default();
            match duty.work_state {
                Some(WorkState::Active) => counts.active += 1,
                Some(WorkState::Queued) => counts.queued += 1,
                Some(WorkState::Idle) => counts.idle += 1,
                Some(WorkState::Blocked) => counts.blocked += 1,
                // The record holds no closed duty.
                None => {}
            }
        }
        let out = ReadOut {
            version: VERSION,
            allocation_version: self.allocation_version(),
            versions: (self.versions.iter())
                .map(|&(version, at)| Taken {
                    version,
                    at: rfc3339(at),
                })
                .collect(),
            requested: self.requested.as_ref().map(Requested::of),
            actual: (actual.into_iter())
                .map(|((scope, responsibility), holders)| Key {
                    scope,
                    responsibility,
                    holders: (holders.into_iter())
                        .map(|(holder, counts)| Held { holder, counts })
                        .collect(),
                })
                .collect(),
        };
        // The limits' directory comes from the file's text and path, which are UTF-8 text.
        let mut text = serde_json::to_string_pretty(&out).expect("the record reads as UTF-8 text");
        text.push('\n');
        text
    }

    /// Drops each duty whose `closes_by` the task's time `at` reaches.
    fn reckon(&mut self, at: SystemTime) {
        self.duties.retain(|_, duty| duty.closes_by > at);
    }
}

/// The record behind `event`, which reached it in a task at the workflow's time `at`, and behind
/// the duties' deadlines that `at` reaches, which drop each duty whose `closes_by` it reaches
/// whatever the event. A change that expects the standing version and whose text the limits'
/// reader takes sets the next version, at `at`, with the file's limits, and touches no duty;
/// another change changes nothing. A tell whose summary is closed (it names no work state, as a
/// closed record's alone does) drops its duty; another one stands where the record holds no
/// summary of its duty or one of a lower `authority_version`, or of the same and a lower
/// `number`, and else changes nothing. So, while its duty stands open, a tell read twice, or
/// behind a later one, changes nothing.
pub fn transition(mut record: Record, event: &Event, at: SystemTime) -> Record {
    match event {
        Event::Change { path, text, expect } if *expect == record.allocation_version() => {
            if let (Some(next), Ok(limits)) = (expect.checked_add(1), Limits::parse(path, text)) {
                record.versions.push((next, at));
                record.requested = Some(limits);
            }
        }
        Event::Change { .. } => {}
        Event::Tell(summary) if summary.work_state.is_none() => {
            record.duties.remove(&summary.request);
        }
        Event::Tell(summary) => {
            let order = |s: &Summary| (s.authority_version, s.number);
            let held = record.duties.get(&summary.request);
            if held.is_none_or(|held| order(held) < order(summary)) {
                record
                    .duties
                    .insert(summary.request.clone(), summary.clone());
            }
        }
    }
    record.reckon(at);
    record
}

/// The record behind the events of one workflow task, which reached it together at the
/// workflow's time `at`: the changes in their order of arrival, then the open tells in theirs,
/// then the closing tells in theirs, each through [`transition`], and then the duties whose
/// `closes_by` `at` reaches dropped, so a task with no event drops them too. A close is a duty's
/// last tell, so every open tell of that duty in the same task is an earlier one, and the task
/// ends with no summary of that duty whatever the order of its list.
pub fn task(record: Record, mut events: Vec<Event>, at: SystemTime) -> Record {
    events.sort_by_key(Event::place);
    let mut record = (events.iter()).fold(record, |record, event| transition(record, event, at));
    record.reckon(at);
    record
}

/// The standing version that the read-out `text` states, with `true` where the limits it states
/// are `limits`, compared as [`Record::read_out`] writes both; none where `text` is no read-out.
pub fn read_back(text: &str, limits: &Limits) -> Option<(u64, bool)> {
    let out: serde_json::Value = serde_json::from_str(text).ok()?;
    let version = out.get("allocation_version")?.as_u64()?;
    let requested = serde_json::to_value(Requested::of(limits)).ok()?;
    Some((version, out.get("requested") == Some(&requested)))
}

/// A holder's open duties under the four words.
#[derive(Default, Serialize)]
struct Counts {
    active: u64,
    queued: u64,
    idle: u64,
    blocked: u64,
}

/// The read-out's object, in the order of D7's table.
#[derive(Serialize)]
struct ReadOut<'a> {
    version: u64,
    allocation_version: u64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    versions: Vec<Taken>,
    #[serde(skip_serializing_if = "Option::is_none")]
    requested: Option<Requested<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    actual: Vec<Key<'a>>,
}

/// A version the record took, with the moment of its task.
#[derive(Serialize)]
struct Taken {
    version: u64,
    at: String,
}

/// The limits that stand, as the limits' file names them.
#[derive(Serialize)]
struct Requested<'a> {
    instructions: &'a Path,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    limits: Vec<Entry<'a>>,
}

impl<'a> Requested<'a> {
    /// The read-out's form of `limits`.
    fn of(limits: &'a Limits) -> Self {
        Requested {
            instructions: limits.instructions(),
            limits: (limits.entries())
                .map(|((scope, responsibility), limit)| Entry {
                    scope,
                    responsibility,
                    leads_at_most: limit.leads_at_most,
                    held_at_most: limit.held_at_most,
                    spare_seconds: limit.spare_seconds,
                })
                .collect(),
        }
    }
}

/// One key's limits.
#[derive(Serialize)]
struct Entry<'a> {
    scope: &'a str,
    responsibility: &'a str,
    leads_at_most: u64,
    held_at_most: u64,
    spare_seconds: u64,
}

/// A key with an open duty, and each holder's counts.
#[derive(Serialize)]
struct Key<'a> {
    scope: &'a str,
    responsibility: &'a str,
    holders: Vec<Held<'a>>,
}

/// A holder's counts; the duties that name no holder stand in one entry with no `holder`.
#[derive(Serialize)]
struct Held<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    holder: Option<&'a str>,
    #[serde(flatten)]
    counts: Counts,
}
