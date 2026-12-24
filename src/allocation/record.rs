//! The allocation's record (D1 to D8 of the specification of scaling): the limits a factory
//! requested, under a version; the latest summary of each open duty of the namespace; the leads
//! on record; the unsettled moves; and what the record keeps of each key's last evaluation of the
//! rule. It changes by [`transition`], one event at a time, and by [`settle`] and [`task`], which
//! apply the events of one workflow task in their one written order, read the record once behind
//! its changes and tells and once behind the rest, and, in [`task`], evaluate the rule at most once
//! for each key. None
//! reads a
//! clock, a file or an engine: the task's time is an argument. [`open`] names what a driver
//! starts, and [`Record::read_out`] writes the record as one JSON object with the requested limits
//! beside the actual leads and counts; [`read_back`] reads from such a text the standing version
//! and whether its limits are a file's. [`Record::carry`] encodes the record whole as the one value
//! a turn of the allocation's history carries, its limits as their file's path and text, under a
//! version of that form, and [`Record::carried`] reads it back equal.
//!
//! A change, a tell, an answer and the ends of a laying and of a move are judged as [`transition`]
//! states; the leads the factory named, the settling of a move and the overdue duties as
//! [`Record`]'s reading of itself states; and the rule's rulings as [`task`] takes them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use self::view::{Place, View};
use super::rule::{rule, Kept, Lead as Ranked, Move, Ruling};
use super::Limits;
use crate::update::record::{unnameable, Summary, WorkState};
use crate::update::rfc3339;

mod view;

/// The version of the read-out's form.
const VERSION: u64 = 0;

/// The version of the carried form, the record's own encoding, which a turn of the allocation's
/// history hands to the next run.
const CARRIED_VERSION: u64 = 0;

/// A key: a scope and a responsibility.
type Key = (String, String);

/// The key as a borrowed pair, which has the owned pair's order.
fn spelled(key: &Key) -> (&str, &str) {
    (&key.0, &key.1)
}

/// What reaches the allocation's record: a change of the limits, a duty's tell, an asked lead's
/// answer, the end of a laying, or the end of a move.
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
    /// The answer of the asked lead of number `lead`: the name it serves under.
    Answer { lead: u64, name: String },
    /// The laying of lead `lead`'s ask instruction, or of its retire instruction where `retire`,
    /// ended: it stands, or its attempts are spent.
    Laid { lead: u64, retire: bool, ok: bool },
    /// The end of the move of the duty `request` that expects the version `expect`.
    Moved {
        request: String,
        expect: u64,
        ended: Ended,
    },
}

/// How a move's transfer ended at its duty: taken, refused, or with no outcome read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ended {
    Taken,
    Refused,
    Unknown,
}

impl Event {
    /// The place of an event among the events of one workflow task, which [`settle`] applies in
    /// this order: the changes, then the open tells, then the closing ones, then the answers,
    /// the layings' ends and the moves' ends together, each in the order of its arrival; so each
    /// duty's close applies behind that duty's open tells of the task.
    fn place(&self) -> u8 {
        match self {
            Event::Change { .. } => 0,
            Event::Tell(summary) if summary.work_state.is_some() => 1,
            Event::Tell(_) => 2,
            Event::Answer { .. } | Event::Laid { .. } | Event::Moved { .. } => 3,
        }
    }
}

/// What [`open`] names for a driver to start, each once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Open {
    /// Lay the ask instruction of lead `number` of the key, or its retire instruction where
    /// `retire`, as `file`.
    Lay {
        scope: String,
        responsibility: String,
        number: u64,
        retire: bool,
        file: PathBuf,
    },
    /// Send the move's transfer under its duty's request's id.
    Move(Move),
    /// The one timer, due at `due`. It wakes a task and decides nothing.
    Timer { due: SystemTime },
}

/// The allocation of one namespace. It starts empty, at version 0 with no limits, no duty, no
/// lead and no move ([`Record::default`]), and changes by [`transition`], [`settle`] and [`task`]
/// alone. Each moment in
/// it is the time of the task that took it.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    /// Each version the record took, with the moment of its task, in order; the last one
    /// stands. It keeps no earlier limits.
    versions: Vec<(u64, SystemTime)>,
    /// The limits that stand; none at version 0.
    requested: Option<Requested>,
    /// Each open duty's summary, by its request's id.
    duties: BTreeMap<String, Summary>,
    /// The leads on record, in the order they entered it: each under the count of its entering,
    /// which the carried form leaves out.
    #[serde(with = "entered")]
    leads: BTreeMap<u64, Lead>,
    /// The number the last ask took; the next ask takes the one above it.
    numbered: u64,
    /// The unsettled moves, in the order of their rulings, each under the count of its entering.
    #[serde(with = "entered")]
    moves: BTreeMap<u64, Moving>,
    /// What the record keeps of each key's last evaluation, where it keeps anything.
    #[serde(with = "pairs")]
    keys: BTreeMap<Key, Ruled>,
    /// The members by key, which the carried form leaves out.
    #[serde(skip)]
    view: View,
}

/// Two records are equal where the members that the carried form holds are, the leads and the
/// moves each as a list.
impl PartialEq for Record {
    fn eq(&self, other: &Record) -> bool {
        // Naming each member here refuses a new one until this function places it.
        let Record {
            versions,
            requested,
            duties,
            leads,
            numbered,
            moves,
            keys,
            view: _,
        } = self;
        (*versions == other.versions && *requested == other.requested)
            && (*duties == other.duties && leads.values().eq(other.leads.values()))
            && (*numbered == other.numbered && moves.values().eq(other.moves.values()))
            && *keys == other.keys
    }
}

impl Eq for Record {}

/// The limits that stand, with the file's path and text that the carried form holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "File", try_from = "File")]
struct Requested {
    file: File,
    limits: Limits,
}

/// A limits' file as a change carries it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    path: String,
    text: String,
}

impl From<Requested> for File {
    fn from(requested: Requested) -> File {
        requested.file
    }
}

impl TryFrom<File> for Requested {
    type Error = crate::update::FormatError;

    fn try_from(file: File) -> Result<Requested, Self::Error> {
        let limits = Limits::parse(&file.path, &file.text)?;
        Ok(Requested { file, limits })
    }
}

/// A lead on record: its key, its number where the runtime asked for it, the name it serves
/// under, the moment the record first read it or the task of its ask, and, for an asked lead,
/// the directory of its instructions, its ask's laying, its counted answer's moment, its latest
/// refused answer with the reason, and the task that retired it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lead {
    scope: String,
    responsibility: String,
    number: Option<u64>,
    name: Option<String>,
    since: SystemTime,
    instructions: Option<PathBuf>,
    ask: Option<Laying>,
    answered_at: Option<SystemTime>,
    refused: Option<(String, String)>,
    retired_at: Option<SystemTime>,
}

/// An ask's laying: owed, standing since its end, from which its lead's time to answer counts, or
/// ended with its attempts spent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Laying {
    Owed,
    Stands(SystemTime),
    Spent,
}

/// The carried form: the record under the form's version, which is read ahead of the record.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Carried {
    version: u64,
    record: serde_json::Value,
}

/// An unsettled move of a key, and how its transfer last ended: `open` while no end is read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Moving {
    scope: String,
    responsibility: String,
    change: Move,
    outcome: Outcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Outcome {
    Open,
    Accepted,
    Refused,
    Unknown,
}

/// What the record keeps of a key's last evaluation: the rule's own memory, the leaving leads and
/// `waiting` for the read-out, and the end of the spare span that stands where it is later than
/// the evaluation's task.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ruled {
    kept: Kept,
    leaving: Vec<u64>,
    waiting: Option<u64>,
    due: Option<SystemTime>,
}

impl Ruled {
    /// What an evaluation leaves of a key with the limits `limit`, no open duty and no lead: the
    /// bound it used, nothing waiting and nothing else. For such a key [`rule`] returns no
    /// transfer, no ask and no retirement and reads neither the task's time nor another key's
    /// names, so a further evaluation leaves the same.
    fn at_rest(limit: &super::Limit) -> Ruled {
        Ruled {
            kept: Kept {
                bound: Some(limit.leads_at_most),
                ..Kept::default()
            },
            waiting: Some(0),
            ..Ruled::default()
        }
    }
}

/// Members under the counts of their entering, carried as the list of them in that order; read
/// back, each takes its place in the list as its count.
mod entered {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;

    pub fn serialize<S: Serializer, V: Serialize>(
        members: &BTreeMap<u64, V>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(members.values())
    }

    pub fn deserialize<'de, D, V>(deserializer: D) -> Result<BTreeMap<u64, V>, D::Error>
    where
        D: Deserializer<'de>,
        V: Deserialize<'de>,
    {
        Ok((0..).zip(Vec::deserialize(deserializer)?).collect())
    }
}

/// The count under which the next member enters `members`: one above the last one's.
fn next<V>(members: &BTreeMap<u64, V>) -> u64 {
    members.last_key_value().map_or(0, |(last, _)| last + 1)
}

/// A map carried as the list of its pairs, since a key of two strings is no JSON object's key.
mod pairs {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;

    pub fn serialize<S: Serializer, K: Serialize, V: Serialize>(
        map: &BTreeMap<K, V>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(map)
    }

    pub fn deserialize<'de, D, K, V>(deserializer: D) -> Result<BTreeMap<K, V>, D::Error>
    where
        D: Deserializer<'de>,
        K: Deserialize<'de> + Ord,
        V: Deserialize<'de>,
    {
        Ok(Vec::<(K, V)>::deserialize(deserializer)?
            .into_iter()
            .collect())
    }
}

impl Lead {
    /// A lead of the key that enters the record at `since`, with nothing else known of it.
    fn entering(scope: &str, responsibility: &str, since: SystemTime) -> Lead {
        let (scope, responsibility) = (scope.to_owned(), responsibility.to_owned());
        let (number, name, instructions, ask) = (None, None, None, None);
        let (answered_at, refused, retired_at) = (None, None, None);
        Lead {
            scope,
            responsibility,
            number,
            name,
            since,
            instructions,
            ask,
            answered_at,
            refused,
            retired_at,
        }
    }
    /// D6's joining order within a key: the leads the factory named by the moment the record
    /// first read each, then by name, then the asked ones by number.
    fn order(&self) -> (&str, &str, Option<u64>, SystemTime, Option<&str>) {
        let key = (self.scope.as_str(), self.responsibility.as_str());
        (key.0, key.1, self.number, self.since, self.name.as_deref())
    }

    /// The moment of the task that read the lead's ask laid; none while its laying is owed or spent.
    fn laid_at(&self) -> Option<SystemTime> {
        match self.ask {
            Some(Laying::Stands(at)) => Some(at),
            _ => None,
        }
    }

    fn key(&self) -> Key {
        (self.scope.clone(), self.responsibility.clone())
    }

    /// The file of the lead's ask instruction, or of its retire instruction where `retire`, under
    /// the directory that stood at its ask; none for a lead the factory named.
    fn file(&self, retire: bool) -> Option<PathBuf> {
        let name = if retire { "retire.md" } else { "ask.md" };
        let leads = self.instructions.as_ref()?.join("leads");
        Some(leads.join(self.number?.to_string()).join(name))
    }
}

impl Record {
    /// The standing version: the last one the record took, and 0 until a change is taken.
    pub fn allocation_version(&self) -> u64 {
        self.versions.last().map_or(0, |&(version, _)| version)
    }

    /// The record in its carried form: one JSON object of the form's `version` and the `record`
    /// whole.
    pub fn carry(&self) -> serde_json::Value {
        let record = serde_json::to_value(self).expect("the record encodes");
        let version = CARRIED_VERSION;
        serde_json::to_value(Carried { version, record }).expect("the carried form encodes")
    }

    /// Reads the text of a carried form back into the record it carries, or says why it does not
    /// read: a text of another shape or with a member that the form does not hold, a form of
    /// another version, or limits that the limits' reader refuses. It holds no rule that one of
    /// the record's parts keeps with another: a run's record is the one the run ahead of it wrote.
    /// A change of the form takes its next version.
    pub fn carried(text: &[u8]) -> Result<Record, String> {
        let carried: Carried = serde_json::from_slice(text).map_err(|e| e.to_string())?;
        if carried.version != CARRIED_VERSION {
            let version = carried.version;
            return Err(format!(
                "expected a carried record of version {CARRIED_VERSION}, found version {version}"
            ));
        }
        serde_json::from_value(carried.record).map_err(|e| e.to_string())
    }

    /// Each version the record took, its number with the moment of its task, in order.
    pub fn versions(&self) -> &[(u64, SystemTime)] {
        &self.versions
    }

    /// The limits that stand; none at version 0.
    pub fn requested(&self) -> Option<&Limits> {
        self.requested.as_ref().map(|requested| &requested.limits)
    }

    /// Each open duty's latest summary, by its request's id.
    pub fn duties(&self) -> impl Iterator<Item = &Summary> {
        self.duties.values()
    }

    /// The record as one JSON object of `version` 0, with a line's end behind it, in the order of
    /// D7's table: the standing version, each version's number and moment, the requested limits
    /// (the resolved `instructions` and the entries by key); `actual`, for each key with an open
    /// duty or a lead, its leads counted by state (`asked`, `serving`, `leaving`, `retired`),
    /// each holder's open duties counted under the four words and, where the key has limits,
    /// `waiting`; each lead with its number where it was asked for, its key, its name, its state
    /// and moments; each ask instruction that stands; each lead's counted answer and its latest
    /// refused one; and what stands open: the timer, each laying and each unsettled move with how
    /// its transfer last ended. As in a duty's read-out, a field that holds nothing is left out
    /// and a moment reads as RFC 3339. Keys stand by scope and then responsibility, holders by
    /// name, the duties that name no holder counted first in one entry that names none, and leads
    /// in joining order; so the text is a function of the record alone, and two read-outs of one
    /// record are equal byte for byte. No single duty is listed outside `open`.
    pub fn read_out(&self) -> String {
        let mut actual: BTreeMap<(&str, &str), Tally> = BTreeMap::new();
        for duty in self.duties.values() {
            let key = (duty.scope.as_str(), duty.responsibility.as_str());
            let holders = &mut actual.entry(key).or_default().holders;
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
        let mut leads: Vec<&Lead> = self.leads.values().collect();
        leads.sort_by(|a, b| a.order().cmp(&b.order()));
        for lead in &leads {
            let key = (lead.scope.as_str(), lead.responsibility.as_str());
            let states = &mut actual.entry(key).or_default().leads;
            match self.state(lead) {
                "asked" => states.asked += 1,
                "serving" => states.serving += 1,
                "leaving" => states.leaving += 1,
                _ => states.retired += 1,
            }
        }
        let at = |moment: Option<SystemTime>| moment.map(rfc3339);
        let open = open(self).into_iter().filter_map(|item| match item {
            Open::Timer { due } => Some(Opening::Timer { due: rfc3339(due) }),
            Open::Lay { number, file, .. } => Some(Opening::Lay { number, file }),
            Open::Move(_) => None,
        });
        let moves = self.moves.values().map(|m| Opening::Move {
            request: &m.change.request,
            from: &m.change.from,
            to: &m.change.to,
            expect: m.change.expect,
            outcome: m.outcome,
        });
        let out = ReadOut {
            version: VERSION,
            allocation_version: self.allocation_version(),
            versions: (self.versions.iter())
                .map(|&(version, at)| Taken {
                    version,
                    at: rfc3339(at),
                })
                .collect(),
            requested: self.requested().map(Standing::of),
            actual: (actual.into_iter())
                .map(|((scope, responsibility), tally)| KeyOut {
                    scope,
                    responsibility,
                    leads: tally.leads,
                    holders: (tally.holders.into_iter())
                        .map(|(holder, counts)| Held { holder, counts })
                        .collect(),
                    waiting: (self
                        .keys
                        .get(&(scope.to_owned(), responsibility.to_owned())))
                    .and_then(|ruled| ruled.waiting),
                })
                .collect(),
            leads: (leads.iter())
                .map(|lead| LeadOut {
                    number: lead.number,
                    scope: &lead.scope,
                    responsibility: &lead.responsibility,
                    name: lead.name.as_deref(),
                    state: self.state(lead),
                    since: rfc3339(lead.since),
                    answered_at: at(lead.answered_at),
                    retired_at: at(lead.retired_at),
                })
                .collect(),
            instructions: (leads.iter())
                .filter_map(|lead| {
                    Some(Instruction {
                        number: lead.number?,
                        file: lead.file(false)?,
                        at: rfc3339(lead.laid_at()?),
                    })
                })
                .collect(),
            answers: (leads.iter())
                .filter_map(|lead| Some((lead.number?, lead)))
                .flat_map(|(number, lead)| {
                    let counted = lead
                        .answered_at
                        .and(lead.name.as_deref())
                        .map(|name| Answer {
                            number,
                            name,
                            verdict: "counted",
                            at: at(lead.answered_at),
                            reason: None,
                        });
                    let refused = lead.refused.as_ref().map(|(name, reason)| Answer {
                        number,
                        name,
                        verdict: "refused",
                        at: None,
                        reason: Some(reason),
                    });
                    counted.into_iter().chain(refused)
                })
                .collect(),
            open: open.chain(moves).collect(),
        };
        // The limits' directory comes from the file's text and path, which are UTF-8 text.
        let mut text = serde_json::to_string_pretty(&out).expect("the record reads as UTF-8 text");
        text.push('\n');
        text
    }

    /// A lead's state as the read-out names it: `retired` once the rule retired it, else
    /// `leaving` where its key's last evaluation found it leaving, else `asked` while no answer of
    /// it counted, else `serving`.
    fn state(&self, lead: &Lead) -> &'static str {
        let ruled = self.keys.get(&lead.key());
        let leaving = |n: u64| ruled.is_some_and(|ruled| ruled.leaving.contains(&n));
        match (lead.retired_at, lead.number, &lead.name) {
            (Some(_), ..) => "retired",
            (None, Some(n), _) if leaving(n) => "leaving",
            (None, Some(_), None) => "asked",
            _ => "serving",
        }
    }

    /// The moment at which the ask of `lead` lapses, by the limits that stand, where it waits: the
    /// lead has a number, no counted answer and no retirement, and its ask stands.
    fn lapse(&self, lead: &Lead) -> Option<SystemTime> {
        let waits = lead.number.is_some() && lead.name.is_none() && lead.retired_at.is_none();
        let limit = self.requested()?.limit(&lead.scope, &lead.responsibility)?;
        limit.lapse(lead.laid_at().filter(|_| waits)?)
    }

    /// Judges the answer of lead `number` in `name` at `at`: it counts where the lead is asked and
    /// not retired, the name passes the rule of a transfer's target and no other lead on record
    /// serves under it; any other answer of a lead on record is kept as its latest refused one,
    /// with the reason, and the answer of a number that no lead on record holds changes nothing.
    fn answer(&mut self, number: u64, name: &str, at: SystemTime) {
        let Some(&entry) = self.view.asked.get(&number) else {
            return;
        };
        let named = |(k, l): (&u64, &Lead)| *k != entry && l.name.as_deref() == Some(name);
        let other = self.leads.iter().any(named);
        let Some(lead) = self.leads.get_mut(&entry) else {
            return;
        };
        let refused = match &lead.name {
            _ if lead.retired_at.is_some() => Some(format!("lead {number} is retired")),
            Some(serving) => Some(format!("lead {number} serves as {serving}")),
            None => {
                unnameable(name).or_else(|| other.then(|| format!("another lead serves as {name}")))
            }
        };
        match refused {
            None => {
                self.view.lead(entry, lead, false);
                (lead.name, lead.answered_at) = (Some(name.to_owned()), Some(at));
                self.view.lead(entry, lead, true);
            }
            Some(reason) => lead.refused = Some((name.to_owned(), reason)),
        }
    }

    /// Reads the end of a laying of lead `number` at `at`: the end of its retire instruction's
    /// laying takes a retired lead off the record, and the end of an owed ask's laying leaves the
    /// ask standing or spent; any other end changes nothing.
    fn laid(&mut self, number: u64, retire: bool, ok: bool, at: SystemTime) {
        let Some(&entry) = self.view.asked.get(&number) else {
            return;
        };
        let Some(lead) = self.leads.get_mut(&entry) else {
            return;
        };
        match (retire, lead.retired_at, lead.ask) {
            (true, Some(_), _) => {
                self.view.lead(entry, lead, false);
                self.leads.remove(&entry);
            }
            (false, None, Some(Laying::Owed)) if ok => {
                self.view.lead(entry, lead, false);
                lead.ask = Some(Laying::Stands(at));
                self.view.lead(entry, lead, true);
            }
            (false, None, Some(Laying::Owed)) => lead.ask = Some(Laying::Spent),
            _ => {}
        }
    }

    /// Reads the record at `at`: drops each duty whose `closes_by` `at` reaches; settles each move
    /// whose duty the record no longer holds, or reads above the version the move expects either
    /// `held` or naming another holder than the move's target; takes off each lead the factory
    /// named that no open duty of its key names and no move of its key names as its target; and
    /// enters, at `at`, each holder of an open duty that no lead of its key, not retired, serves
    /// under.
    ///
    /// It reads what changed since the record was last read, as the view holds it. A move settles
    /// by its duty's summary alone, so the moves of the stirred duties are the ones to read. A lead
    /// the factory named leaves only behind a duty or a move that let its name go. And only a
    /// stirred duty can name a holder with no lead: at the last reading every holder had one, and a
    /// lead goes only where no open duty of its key names it.
    fn reckon(&mut self, at: SystemTime) {
        while (self.view.closing.first()).is_some_and(|(closes_by, _)| *closes_by <= at) {
            let closed = self.view.closing.pop_first();
            if let Some(duty) = closed.and_then(|(_, request)| self.duties.remove(&request)) {
                self.view.duty(&duty, false);
            }
        }
        let stirred = std::mem::take(&mut self.view.stirred);
        for request in &stirred {
            let duty = self.duties.get(request);
            let settles = |m: &Moving| {
                duty.is_none_or(|d| {
                    d.authority_version > m.change.expect
                        && (d.state == "held" || d.holder.as_ref() != Some(&m.change.to))
                })
            };
            for entry in self.view.flights.get(request).cloned().unwrap_or_default() {
                if self.moves.get(&entry).is_some_and(settles) {
                    if let Some(moving) = self.moves.remove(&entry) {
                        self.view.moving(entry, &moving, false);
                    }
                }
            }
        }
        for (key, name) in std::mem::take(&mut self.view.left) {
            let Some(place) = self.view.places.get(&key) else {
                continue;
            };
            if place.held.contains_key(&name) || place.toward.contains_key(&name) {
                continue;
            }
            let named = |l: &Lead| l.number.is_none() && l.name.as_ref() == Some(&name);
            let goes = |entry: &&u64| self.leads.get(entry).is_some_and(named);
            if let Some(entry) = place.leads.iter().find(goes).copied() {
                if let Some(lead) = self.leads.remove(&entry) {
                    self.view.lead(entry, &lead, false);
                }
            }
        }
        for request in &stirred {
            let Some(duty) = self.duties.get(request) else {
                continue;
            };
            let Some(holder) = &duty.holder else { continue };
            let place = self.view.places.get(&view::key_of(duty));
            if !place.is_some_and(|place| place.served.contains_key(holder)) {
                let lead = Lead::entering(&duty.scope, &duty.responsibility, at);
                let name = Some(holder.clone());
                self.enter(Lead { name, ..lead });
            }
        }
    }

    /// `lead` enters the record behind its last lead.
    fn enter(&mut self, lead: Lead) {
        let entry = next(&self.leads);
        self.view.lead(entry, &lead, true);
        self.leads.insert(entry, lead);
    }

    /// Evaluates the rule once at `at` for each marked key, in the keys' order, each from the
    /// record as the task's events left it, and takes the rulings.
    ///
    /// What a key's ruling reads: its limits; its leads, open duties and unsettled moves; what the
    /// record kept of it; the names of its asked leads that another key's duties and moves hold;
    /// and the task's time, against two moments: the end of its spare span, and the lapse of an ask
    /// of it that stands with no counted answer. The view marks the key where
    ///
    /// 1. an event, a reading of the record or a taken ruling changes its duties, leads or moves as
    ///    [`rule`] reads them, an ask's laying that stands among them. Three changes of a member set
    ///    no mark, since it reads none of them: a refused answer kept on a lead, the kept end of a
    ///    move, and an ask's laying that is spent, which it reads as one that is not laid;
    /// 2. a taking changes what the record keeps of it;
    /// 3. the duties and moves of every key come to hold a name of its asked leads, or hold it no
    ///    more: D6's gate lets a lead go only where none holds its name, so between the first one
    ///    and the last one the gate reads the same;
    /// 4. `at` reaches the kept end of its spare span or the earliest lapse of its asks, which each
    ///    taking keeps by the limits that stand.
    ///
    /// A taken change of the limits, a record read back and an evaluation earlier than the last
    /// one mark every key ([`Record::every`]).
    ///
    /// So a key left unruled is one whose last taking changed nothing of the record, and for which
    /// nothing that the rule reads has changed since: the rule rules the same for it, and the
    /// taking changes nothing again. That holds though [`Record::take`] reads the leads' counter
    /// and the task's time: it reads them where it asks, retires or starts a span, each of which
    /// changes the record and marks the key, and where it keeps a span's end, which it does only
    /// while the end is later than its task. An end already due at the key's last ruling is due at
    /// every later task, so it needs no wake; nor does a lapse, since that ruling retired its lead.
    ///
    /// Two marks are redundant and kept. Mark 2: the rule rules the same from what it just kept.
    /// And every key of a record read back: the view's making marks each key that holds a member,
    /// and the others are at rest.
    fn evaluate(&mut self, at: SystemTime) {
        let view = &mut self.view;
        view.all |= view.last.replace(at).is_some_and(|last| at < last);
        for moments in [&mut view.spans, &mut view.lapses] {
            while moments.first().is_some_and(|(moment, _)| *moment <= at) {
                let woken = moments.pop_first();
                view.dirty.extend(woken.map(|(_, key)| key));
            }
        }
        let marked = std::mem::take(&mut view.dirty);
        let every = std::mem::take(&mut view.all);
        let keys = if every { self.every() } else { marked };
        let rulings: Vec<(Key, Ruling)> = (keys.into_iter())
            .map(|key| {
                let ruling = self.rule(&key, at);
                (key, ruling)
            })
            .collect();
        for (key, ruling) in rulings {
            self.take(key, ruling, at);
        }
    }

    /// Each key with limits, an open duty, a lead or a kept evaluation that is not at rest. A key
    /// is at rest where it has limits, no open duty and no lead, and the record keeps of it
    /// exactly [`Ruled::at_rest`]: evaluating it again changes nothing. A key with an unsettled
    /// move has a lead, the move's target.
    fn every(&self) -> BTreeSet<Key> {
        let owned = |(s, r): (&str, &str)| -> Key { (s.to_owned(), r.to_owned()) };
        let mut keys: BTreeSet<Key> = self.view.places.keys().cloned().collect();
        // The limits and the kept evaluations stand in one order of keys, so one pass over both
        // finds what the record keeps of each limited key.
        let mut kept = self.keys.iter().peekable();
        for (key, limit) in self.requested().into_iter().flat_map(Limits::entries) {
            while let Some((unlimited, _)) = kept.next_if(|(k, _)| spelled(k) < key) {
                keys.insert(unlimited.clone());
            }
            let stood = kept.next_if(|(k, _)| spelled(k) == key);
            if stood.is_none_or(|(_, ruled)| *ruled != Ruled::at_rest(limit)) {
                keys.insert(owned(key));
            }
        }
        keys.extend(kept.map(|(unlimited, _)| unlimited.clone()));
        keys
    }

    /// D8's `rule` for `key` at `at`, over the record's limits for the key, its leads that are not
    /// retired, its open duties' summaries, its unsettled moves, what the record kept of its last
    /// evaluation, and, of the names that the other keys' open duties and unsettled moves hold,
    /// those that an asked lead of the key serves under, the only ones [`rule`] looks for.
    fn rule(&self, key: &Key, at: SystemTime) -> Ruling {
        #[cfg(test)]
        tests::RULED.with_borrow_mut(|ruled| ruled.insert(key.clone()));
        let limit = self
            .requested()
            .and_then(|limits| limits.limit(&key.0, &key.1));
        let nothing = Place::default();
        let place = self.view.places.get(key).unwrap_or(&nothing);
        let entered = |entry| self.leads.get(entry);
        let leads = place.leads.iter().filter_map(entered);
        let leads: Vec<&Lead> = leads.filter(|l| l.retired_at.is_none()).collect();
        let duties = place.duties.iter().filter_map(|d| self.duties.get(d));
        let duties: Vec<Summary> = duties.cloned().collect();
        let moves = place.moves.iter().filter_map(|m| self.moves.get(m));
        let moves: Vec<Move> = moves.map(|m| m.change.clone()).collect();
        // The view counts a name over every key: more than the key's own duties and moves hold is
        // another key's.
        let mut own: BTreeMap<&String, u64> = place.held.iter().map(|(n, &c)| (n, c)).collect();
        for name in moves.iter().flat_map(|m| [&m.from, &m.to]) {
            *own.entry(name).or_default() += 1;
        }
        let elsewhere = |name: &&String| {
            let own = own.get(name).copied().unwrap_or(0);
            self.view.names.get(*name).is_some_and(|&all| all > own)
        };
        let others: Vec<String> = (leads.iter())
            .filter(|l| l.number.is_some())
            .filter_map(|l| l.name.as_ref())
            .filter(elsewhere)
            .cloned()
            .collect();
        let leads: Vec<Ranked> = (leads.iter())
            .map(|l| match l.number {
                Some(number) => Ranked::Asked {
                    number,
                    laid: l.laid_at(),
                    name: l.name.clone(),
                },
                None => Ranked::Named {
                    name: l.name.clone().unwrap_or_default(),
                    since: l.since,
                },
            })
            .collect();
        let kept = self
            .keys
            .get(key)
            .map(|ruled| ruled.kept.clone())
            .unwrap_or_default();
        rule(limit, &leads, &duties, &moves, &kept, &others, at)
    }

    /// Takes `ruling` of `key` at `at`: each transfer an unsettled move; the ask that many leads
    /// under the next numbers, each owing its ask's laying under the standing `instructions`; each
    /// retirement; and D5's moment of spare, none behind a task where spare does not hold or holds
    /// no more behind the ruling's transfers for the leads that remain, this task's behind an ask or
    /// a retirement where it does, and else the one that stood, with the end of its span where that
    /// is later than `at` and fits a moment; and the rest of the ruling as it is.
    fn take(&mut self, key: Key, ruling: Ruling, at: SystemTime) {
        let (scope, responsibility) = key.clone();
        for change in ruling.transfers {
            let (scope, responsibility) = (scope.clone(), responsibility.clone());
            let outcome = Outcome::Open;
            let moving = Moving {
                scope,
                responsibility,
                change,
                outcome,
            };
            let entry = next(&self.moves);
            self.view.moving(entry, &moving, true);
            self.moves.insert(entry, moving);
        }
        let instructions = self.requested().map(|l| l.instructions().to_owned());
        for _ in 0..ruling.ask {
            // A counter at its greatest asks for no lead, so no number stands twice.
            let Some(number) = self.numbered.checked_add(1) else {
                break;
            };
            self.numbered = number;
            self.enter(Lead {
                number: Some(number),
                instructions: instructions.clone(),
                ask: Some(Laying::Owed),
                ..Lead::entering(&scope, &responsibility, at)
            });
        }
        for number in &ruling.retirements {
            let entry = self.view.asked.get(number).copied();
            let lead = entry.and_then(|entry| Some((entry, self.leads.get_mut(&entry)?)));
            if let Some((entry, lead)) = lead {
                self.view.lead(entry, lead, false);
                lead.retired_at = Some(at);
                self.view.lead(entry, lead, true);
            }
        }
        let stood = self.keys.get(&key).and_then(|ruled| ruled.kept.spare_since);
        let restarts = ruling.ask > 0 || !ruling.retirements.is_empty();
        let spare_since = match (ruling.spare_stands, restarts) {
            (false, _) => None,
            (true, true) => Some(at),
            (true, false) => stood.or(Some(at)),
        };
        let limit = self
            .requested()
            .and_then(|limits| limits.limit(&scope, &responsibility));
        let span = |l: &super::Limit| Duration::from_secs(l.spare_seconds);
        let due = (limit.zip(spare_since))
            .and_then(|(limit, since)| since.checked_add(span(limit)))
            .filter(|due| *due > at);
        let kept = Kept {
            spare_since,
            bound: ruling.bound,
            marked: ruling.marked,
        };
        let (leaving, waiting) = (ruling.leaving, ruling.waiting);
        let ruled = Ruled {
            kept,
            leaving,
            waiting,
            due,
        };
        let stood = self.keys.remove(&key).unwrap_or_default();
        self.view.keep(&key, &stood, &ruled);
        self.view.wait(&key, self.view.lapse(self, &key));
        if ruled != Ruled::default() {
            self.keys.insert(key, ruled);
        }
    }
}

/// The record behind `event`, which reached it in a task at the workflow's time `at`: [`settle`]
/// over that one event. The record is read at `at` as [`Record`] states, behind a change or a tell,
/// and both ahead of an answer or an end and behind it: each duty whose `closes_by` `at` reaches
/// dropped, the moves that settle settled and the leads the factory named entered or taken off,
/// whatever the event. So an answer or an end is judged by the record as it reads at `at`. A
/// change that expects the standing version and whose text the limits' reader takes sets the next
/// version, at `at`, with the file's limits, and touches no duty and no lead; another change
/// changes nothing. A tell whose state and work state disagree, as one in an open state that names
/// no work state, changes nothing and fails no task; one that is closed drops its duty; another one
/// stands where the record holds no summary of its duty
/// or one of a lower `authority_version`, or of the same and a lower `number`, and else changes
/// nothing. So, while its duty stands open, a tell read twice, or behind a later one, changes
/// nothing. An answer is judged as [`Record`] states; a laying's end lists an ask that stands or
/// takes a retired lead off the record; a move's end is kept on the unsettled move it names,
/// whose end is unread or unknown, and settles nothing.
///
/// A workflow task's events go to [`task`] together.
pub fn transition(record: Record, event: &Event, at: SystemTime) -> Record {
    settle(record, vec![event.clone()], at)
}

impl Record {
    /// The step of `event` alone at `at`. [`settle`] reads the record at `at` behind a task's
    /// changes and tells, so ahead of the step of an answer or an end, and again behind those.
    fn apply(&mut self, event: &Event, at: SystemTime) {
        let record = self;
        match event {
            Event::Change { path, text, expect } if *expect == record.allocation_version() => {
                if let (Some(next), Ok(limits)) = (expect.checked_add(1), Limits::parse(path, text))
                {
                    record.versions.push((next, at));
                    let file = File {
                        path: path.clone(),
                        text: text.clone(),
                    };
                    record.requested = Some(Requested { file, limits });
                    record.view.all = true;
                }
            }
            Event::Change { .. } => {}
            Event::Tell(summary) if !agrees(summary) => {}
            Event::Tell(summary) if summary.work_state.is_none() => {
                if let Some(duty) = record.duties.remove(&summary.request) {
                    record.view.duty(&duty, false);
                }
            }
            Event::Tell(summary) => {
                let order = |s: &Summary| (s.authority_version, s.number);
                let held = record.duties.get(&summary.request);
                if held.is_none_or(|held| order(held) < order(summary)) {
                    let request = summary.request.clone();
                    match record.duties.insert(request, summary.clone()) {
                        Some(earlier) => record.view.retell(&earlier, summary),
                        None => record.view.duty(summary, true),
                    }
                }
            }
            Event::Answer { lead, name } => record.answer(*lead, name, at),
            Event::Laid { lead, retire, ok } => record.laid(*lead, *retire, *ok, at),
            Event::Moved {
                request,
                expect,
                ended,
            } => {
                let unread = |m: &Moving| {
                    m.change.expect == *expect
                        && matches!(m.outcome, Outcome::Open | Outcome::Unknown)
                };
                let flights = record.view.flights.get(request).into_iter().flatten();
                let first = { flights }.find(|m| record.moves.get(m).is_some_and(unread));
                if let Some(moving) = first.and_then(|entry| record.moves.get_mut(entry)) {
                    moving.outcome = match ended {
                        Ended::Taken => Outcome::Accepted,
                        Ended::Refused => Outcome::Refused,
                        Ended::Unknown => Outcome::Unknown,
                    };
                }
            }
        }
    }
}

/// Whether the state of a tell's summary and its work state agree: a closed duty has no work state,
/// and one in each other state has one. A duty's workflow of another build can be the sender.
fn agrees(summary: &Summary) -> bool {
    matches!(
        (summary.state.as_str(), summary.work_state),
        ("closed", None) | ("unassigned" | "held" | "moving" | "closing", Some(_))
    )
}

/// The record behind the events of one workflow task, which reached it together at the
/// workflow's time `at`, ahead of the rule: the changes and the tells, in the order [`Event`]
/// writes for one task, then the record read at `at` once, then the answers and the ends, then
/// the record read again. So the leads that the tells name stand whatever the order of the tells,
/// ahead of an answer in their name, and a task with no event drops the overdue duties too. A
/// close is a duty's last tell, so every open tell of that duty in the same task is an earlier
/// one, and the task ends with no summary of that duty whatever the order of its list.
pub fn settle(mut record: Record, mut events: Vec<Event>, at: SystemTime) -> Record {
    if !record.view.made {
        record.view = View::of(&record);
    }
    events.sort_by_key(Event::place);
    let (tells, rest): (Vec<Event>, Vec<Event>) = events.into_iter().partition(|e| e.place() < 3);
    for events in [tells, rest] {
        events.iter().for_each(|event| record.apply(event, at));
        record.reckon(at);
    }
    record
}

/// The standing version that the read-out `text` states, with `true` where the limits it states
/// are `limits`, compared as [`Record::read_out`] writes both; none where `text` is no read-out.
pub fn read_back(text: &str, limits: &Limits) -> Option<(u64, bool)> {
    let out: serde_json::Value = serde_json::from_str(text).ok()?;
    let version = out.get("allocation_version")?.as_u64()?;
    let requested = serde_json::to_value(Standing::of(limits)).ok()?;
    Some((version, out.get("requested") == Some(&requested)))
}

/// The record behind the events of one workflow task at `at`, as [`settle`] gives it, and then the
/// rule evaluated once over that record for each key that the task reaches, its rulings taken.
pub fn task(record: Record, events: Vec<Event>, at: SystemTime) -> Record {
    let mut record = settle(record, events, at);
    record.evaluate(at);
    record
}

/// What `record` names for a driver to start, each once: one timer, due at the earliest of the end
/// of the earliest spare span that is later than the task that kept it, the earliest `closes_by` of
/// the record's summaries and the earliest lapse of a laid ask that waits, which is later than the
/// last [`task`], since that one retired each lead whose ask had lapsed; the laying of each owed ask
/// instruction of a lead that
/// is not retired, and of the retire instruction of each retired lead, under the directory that
/// stood at its ask, by the lead's number; and each unsettled move whose end is unread or unknown,
/// of a key the standing limits name.
pub fn open(record: &Record) -> Vec<Open> {
    let layings = record.leads.values().filter_map(|lead| {
        let retire = lead.retired_at.is_some();
        if !retire && lead.ask != Some(Laying::Owed) {
            return None;
        }
        Some(Open::Lay {
            scope: lead.scope.clone(),
            responsibility: lead.responsibility.clone(),
            number: lead.number?,
            retire,
            file: lead.file(retire)?,
        })
    });
    let limited = |m: &Moving| {
        let limits = record.requested();
        limits.is_some_and(|l| l.limit(&m.scope, &m.responsibility).is_some())
    };
    let moves = (record.moves.values())
        .filter(|m| matches!(m.outcome, Outcome::Open | Outcome::Unknown) && limited(m))
        .map(|m| Open::Move(m.change.clone()));
    let spans = record.keys.values().filter_map(|ruled| ruled.due);
    let closes = record.duties.values().map(|d| d.closes_by);
    let lapses = record.leads.values().filter_map(|lead| record.lapse(lead));
    let due = spans.chain(closes).chain(lapses).min();
    let timer = due.map(|due| Open::Timer { due });
    (timer.into_iter().chain(layings).chain(moves)).collect()
}

/// A key's leads counted by state, and each holder's open duties under the four words.
#[derive(Default)]
struct Tally<'a> {
    leads: States,
    holders: BTreeMap<Option<&'a str>, Counts>,
}

/// A key's leads by state.
#[derive(Default, Serialize)]
struct States {
    asked: u64,
    serving: u64,
    leaving: u64,
    retired: u64,
}

impl States {
    /// Whether the key has no lead, as where its open duties name no holder.
    fn none(&self) -> bool {
        self.asked + self.serving + self.leaving + self.retired == 0
    }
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
    requested: Option<Standing<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    actual: Vec<KeyOut<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    leads: Vec<LeadOut<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    instructions: Vec<Instruction>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    answers: Vec<Answer<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    open: Vec<Opening<'a>>,
}

/// A version the record took, with the moment of its task.
#[derive(Serialize)]
struct Taken {
    version: u64,
    at: String,
}

/// The limits that stand, as the limits' file names them.
#[derive(Serialize)]
struct Standing<'a> {
    instructions: &'a std::path::Path,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    limits: Vec<Entry<'a>>,
}

impl<'a> Standing<'a> {
    /// The read-out's form of `limits`.
    fn of(limits: &'a Limits) -> Self {
        Standing {
            instructions: limits.instructions(),
            limits: (limits.entries())
                .map(|((scope, responsibility), limit)| Entry {
                    scope,
                    responsibility,
                    leads_at_most: limit.leads_at_most,
                    held_at_most: limit.held_at_most,
                    spare_seconds: limit.spare_seconds,
                    ask_seconds: limit.ask_seconds,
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
    ask_seconds: u64,
}

/// A key with an open duty or a lead: its leads by state, each holder's counts, and `waiting`
/// where the key has limits.
#[derive(Serialize)]
struct KeyOut<'a> {
    scope: &'a str,
    responsibility: &'a str,
    #[serde(skip_serializing_if = "States::none")]
    leads: States,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    holders: Vec<Held<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    waiting: Option<u64>,
}

/// A holder's counts; the duties that name no holder stand in one entry with no `holder`.
#[derive(Serialize)]
struct Held<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    holder: Option<&'a str>,
    #[serde(flatten)]
    counts: Counts,
}

/// A lead as the read-out lists it.
#[derive(Serialize)]
struct LeadOut<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    number: Option<u64>,
    scope: &'a str,
    responsibility: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
    state: &'static str,
    since: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    answered_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    retired_at: Option<String>,
}

/// An ask instruction that stands, by its lead's number, and when its laying ended.
#[derive(Serialize)]
struct Instruction {
    number: u64,
    file: PathBuf,
    at: String,
}

/// A lead's counted answer, with its moment, or its latest refused one, with the reason.
#[derive(Serialize)]
struct Answer<'a> {
    number: u64,
    name: &'a str,
    verdict: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'a str>,
}

/// What stands open as the read-out states it: the timer, a laying by its lead's number and its
/// file, and each unsettled move by its duty's request's id, with how its transfer last ended.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Opening<'a> {
    Timer {
        due: String,
    },
    Lay {
        number: u64,
        file: PathBuf,
    },
    Move {
        request: &'a str,
        from: &'a str,
        to: &'a str,
        expect: u64,
        outcome: Outcome,
    },
}

#[cfg(test)]
mod tests {
    //! The walk that holds [`task`] to a whole task kept apart here. It stands beside the record
    //! since it reads what no caller sees: what the record keeps of a key's evaluation.

    use std::cell::RefCell;

    use super::*;
    use crate::allocation::Limit;

    // The keys handed to the rule since a case last took them: a count for the tests alone.
    thread_local! {
        pub(super) static RULED: RefCell<BTreeSet<Key>> = const { RefCell::new(BTreeSet::new()) };
    }

    /// The whole task: the functions behind [`task`] as they stood before a task passed over any
    /// key and before the record kept a view, under names of their own, over the members alone. A
    /// later change of those functions changes these too. They share with [`task`] each event's
    /// step, for which the view is made anew.
    impl Record {
        /// The leads, and below the moves, in the order in which the carried form lists them.
        fn leads(&self) -> impl Iterator<Item = &Lead> {
            self.leads.values()
        }

        fn moves(&self) -> impl Iterator<Item = &Moving> {
            self.moves.values()
        }

        fn task_whole(mut self, mut events: Vec<Event>, at: SystemTime) -> Record {
            events.sort_by_key(Event::place);
            let (tells, rest): (Vec<Event>, Vec<Event>) =
                events.into_iter().partition(|e| e.place() < 3);
            for events in [tells, rest] {
                for event in &events {
                    self.view = View::of(&self);
                    self.apply(event, at);
                }
                self.reckon_whole(at);
            }
            self.evaluate_whole(at);
            self
        }

        fn reckon_whole(&mut self, at: SystemTime) {
            self.duties.retain(|_, duty| duty.closes_by > at);
            let duties = &self.duties;
            self.moves.retain(|_, m| {
                duties.get(&m.change.request).is_some_and(|d| {
                    let named = |name: &str| d.holder.as_deref() == Some(name);
                    d.authority_version <= m.change.expect
                        || (d.state != "held" && named(&m.change.to))
                })
            });
            let mine = |scope: &str, responsibility: &str, lead: &Lead| {
                (scope, responsibility) == (lead.scope.as_str(), lead.responsibility.as_str())
            };
            let moves: Vec<&Moving> = self.moves.values().collect();
            self.leads.retain(|_, lead| {
                let Some(name) = lead.name.as_deref().filter(|_| lead.number.is_none()) else {
                    return true;
                };
                let holds = |d: &Summary| d.holder.as_deref() == Some(name);
                let toward = |m: &Moving| m.change.to == name;
                duties
                    .values()
                    .any(|d| mine(&d.scope, &d.responsibility, lead) && holds(d))
                    || moves
                        .iter()
                        .any(|m| mine(&m.scope, &m.responsibility, lead) && toward(m))
            });
            for duty in duties.values() {
                let Some(holder) = &duty.holder else { continue };
                let serves = |l: &Lead| {
                    mine(&duty.scope, &duty.responsibility, l)
                        && l.name == duty.holder
                        && l.retired_at.is_none()
                };
                if !self.leads().any(serves) {
                    self.leads.insert(
                        above(&self.leads),
                        Lead {
                            name: Some(holder.clone()),
                            ..Lead::entering(&duty.scope, &duty.responsibility, at)
                        },
                    );
                }
            }
        }
        /// Rules every key with limits, an open duty, a lead or a kept evaluation.
        fn evaluate_whole(&mut self, at: SystemTime) {
            let mut keys: BTreeSet<Key> = self.keys.keys().cloned().collect();
            let limited = self.requested().into_iter().flat_map(Limits::entries);
            keys.extend(limited.map(|((s, r), _)| (s.to_owned(), r.to_owned())));
            keys.extend(
                self.duties
                    .values()
                    .map(|d| (d.scope.clone(), d.responsibility.clone())),
            );
            keys.extend(self.leads().map(Lead::key));
            let rulings: Vec<(Key, Ruling)> = (keys.into_iter())
                .map(|key| {
                    let ruling = self.rule_whole(&key, at);
                    (key, ruling)
                })
                .collect();
            for (key, ruling) in rulings {
                self.take_whole(key, ruling, at);
            }
        }

        fn take_whole(&mut self, key: Key, ruling: Ruling, at: SystemTime) {
            let (scope, responsibility) = key.clone();
            for change in ruling.transfers {
                let (scope, responsibility) = (scope.clone(), responsibility.clone());
                let outcome = Outcome::Open;
                self.moves.insert(
                    above(&self.moves),
                    Moving {
                        scope,
                        responsibility,
                        change,
                        outcome,
                    },
                );
            }
            let instructions = self.requested().map(|l| l.instructions().to_owned());
            for _ in 0..ruling.ask {
                let Some(number) = self.numbered.checked_add(1) else {
                    break;
                };
                self.numbered = number;
                self.leads.insert(
                    above(&self.leads),
                    Lead {
                        number: Some(number),
                        instructions: instructions.clone(),
                        ask: Some(Laying::Owed),
                        ..Lead::entering(&scope, &responsibility, at)
                    },
                );
            }
            for lead in self.leads.values_mut() {
                if lead.number.is_some_and(|n| ruling.retirements.contains(&n)) {
                    lead.retired_at = Some(at);
                }
            }
            let stood = self.keys.get(&key).and_then(|ruled| ruled.kept.spare_since);
            let restarts = ruling.ask > 0 || !ruling.retirements.is_empty();
            let spare_since = match (ruling.spare_stands, restarts) {
                (false, _) => None,
                (true, true) => Some(at),
                (true, false) => stood.or(Some(at)),
            };
            let limit = self
                .requested()
                .and_then(|limits| limits.limit(&scope, &responsibility));
            let span = |l: &Limit| Duration::from_secs(l.spare_seconds);
            let due = (limit.zip(spare_since))
                .and_then(|(limit, since)| since.checked_add(span(limit)))
                .filter(|due| *due > at);
            let kept = Kept {
                spare_since,
                bound: ruling.bound,
                marked: ruling.marked,
            };
            let (leaving, waiting) = (ruling.leaving, ruling.waiting);
            match (Ruled {
                kept,
                leaving,
                waiting,
                due,
            }) {
                ruled if ruled == Ruled::default() => self.keys.remove(&key),
                ruled => self.keys.insert(key, ruled),
            };
        }
        /// The rule for `key` with every name that the other keys' duties and moves hold.
        fn rule_whole(&self, key: &Key, at: SystemTime) -> Ruling {
            let mine = |scope: &String, responsibility: &String| {
                (scope, responsibility) == (&key.0, &key.1)
            };
            let limit = self
                .requested()
                .and_then(|limits| limits.limit(&key.0, &key.1));
            let leads: Vec<Ranked> = (self.leads())
                .filter(|l| mine(&l.scope, &l.responsibility) && l.retired_at.is_none())
                .map(|l| match l.number {
                    Some(number) => Ranked::Asked {
                        number,
                        laid: l.laid_at(),
                        name: l.name.clone(),
                    },
                    None => Ranked::Named {
                        name: l.name.clone().unwrap_or_default(),
                        since: l.since,
                    },
                })
                .collect();
            let (duties, others): (Vec<&Summary>, Vec<&Summary>) =
                (self.duties.values()).partition(|d| mine(&d.scope, &d.responsibility));
            let (moves, apart): (Vec<&Moving>, Vec<&Moving>) =
                (self.moves()).partition(|m| mine(&m.scope, &m.responsibility));
            let names = (others.iter().filter_map(|d| d.holder.clone())).chain(
                apart
                    .iter()
                    .flat_map(|m| [m.change.from.clone(), m.change.to.clone()]),
            );
            let duties: Vec<Summary> = duties.into_iter().cloned().collect();
            let moves: Vec<Move> = moves.iter().map(|m| m.change.clone()).collect();
            let kept = self
                .keys
                .get(key)
                .map(|ruled| ruled.kept.clone())
                .unwrap_or_default();
            let others: Vec<String> = names.collect();
            rule(limit, &leads, &duties, &moves, &kept, &others, at)
        }
    }

    /// The count behind every member's in `members`.
    fn above<V>(members: &BTreeMap<u64, V>) -> u64 {
        members.keys().max().map_or(0, |last| last + 1)
    }

    /// The view made anew from the members of `record`, with nothing left to read, and the keys to
    /// rule as the record's own view has them, which are no function of the members.
    fn anew(record: &Record) -> View {
        View {
            stirred: BTreeSet::new(),
            left: BTreeSet::new(),
            dirty: record.view.dirty.clone(),
            all: record.view.all,
            last: record.view.last,
            ..View::of(record)
        }
    }

    /// How many moves of `record` go toward each name in each key, tallied from the moves alone.
    fn toward(record: &Record) -> BTreeMap<(&str, &str, &str), u64> {
        let mut toward = BTreeMap::new();
        for m in record.moves() {
            let target = (&*m.scope, &*m.responsibility, &*m.change.to);
            *toward.entry(target).or_default() += 1;
        }
        toward
    }

    /// The same as the view of `record` kept it.
    fn kept_toward(record: &Record) -> BTreeMap<(&str, &str, &str), u64> {
        let places = record.view.places.iter();
        let counts = places.flat_map(|(key, place)| {
            let counts = place.toward.iter();
            counts.map(|(name, &count)| ((&*key.0, &*key.1, &**name), count))
        });
        counts.collect()
    }

    const KEYS: [(&str, &str); 4] = [("s", "a"), ("s", "b"), ("t", "a"), ("u", "c")];
    const NAMES: [&str; 5] = ["ada", "kay", "lin", "n1", "n2"];
    const STATES: [WorkState; 4] = [
        WorkState::Active,
        WorkState::Queued,
        WorkState::Idle,
        WorkState::Blocked,
    ];

    /// One walk's course: the number last drawn, the number of the last tell and the last task's
    /// second.
    struct Course {
        drawn: u64,
        told: u64,
        seconds: u64,
    }

    impl Course {
        /// The next number below `n` of the sequence that the course's first number fixes.
        fn below(&mut self, n: u64) -> u64 {
            let next = self.drawn.wrapping_mul(6_364_136_223_846_793_005);
            self.drawn = next.wrapping_add(1_442_695_040_888_963_407);
            (self.drawn >> 33) % n
        }

        fn one<T: Copy>(&mut self, of: &[T]) -> T {
            of[self.below(of.len() as u64) as usize]
        }

        /// The next task's time: one task in eight falls 1 to 3 seconds behind the last one's, two
        /// stand at it, and the others move 1 to 3 seconds on.
        fn time(&mut self) -> SystemTime {
            let step = 1 + self.below(3);
            self.seconds = match self.below(8) {
                0 => self.seconds.saturating_sub(step),
                1 | 2 => self.seconds,
                _ => self.seconds + step,
            };
            moment(self.seconds)
        }

        /// One event for `record`: a change, a tell, or an answer or an end that names one of the
        /// three leads last asked for or one of the twelve duties.
        fn event(&mut self, record: &Record) -> Event {
            let lead = (record.numbered.saturating_sub(self.below(3))).max(1);
            match self.below(10) {
                0 | 1 => self.change(record.allocation_version()),
                2..=6 => Event::Tell(self.summary()),
                7 => Event::Answer {
                    lead,
                    name: self.one(&NAMES).to_owned(),
                },
                8 => Event::Laid {
                    lead,
                    retire: self.one(&[true, false]),
                    ok: self.one(&[true, true, false]),
                },
                _ => Event::Moved {
                    request: format!("duty-{}", self.below(12)),
                    expect: 1 + self.below(3),
                    ended: self.one(&[Ended::Taken, Ended::Refused, Ended::Unknown]),
                },
            }
        }

        /// A change that names three keys of four at the mean, one in five of them stale.
        fn change(&mut self, version: u64) -> Event {
            let mut entries = Vec::new();
            for (scope, responsibility) in KEYS {
                let (leads, held) = (1 + self.below(3), 1 + self.below(2));
                let spare = self.one(&[0, 2, 5]);
                let ask = self.one(&[2, 5, 3600]);
                if self.below(4) > 0 {
                    entries.push(format!(
                        r#"{{"scope": "{scope}", "responsibility": "{responsibility}",
                        "leads_at_most": {leads}, "held_at_most": {held}, "spare_seconds": {spare},
                        "ask_seconds": {ask}}}"#
                    ));
                }
            }
            let entries = entries.join(", ");
            Event::Change {
                path: "/factory/limits.json".to_owned(),
                text: format!(
                    r#"{{"version": 0, "instructions": "leads", "limits": [{entries}]}}"#
                ),
                expect: version.saturating_sub(u64::from(self.below(5) == 0)),
            }
        }

        /// A tell of one of twelve duties, three a key, one in five of them closed.
        fn summary(&mut self) -> Summary {
            let duty = self.below(12);
            let (scope, responsibility) = KEYS[(duty % 4) as usize];
            let open = self.below(5) > 0;
            self.told += 1;
            Summary {
                request: format!("duty-{duty}"),
                number: self.told,
                scope: scope.to_owned(),
                responsibility: responsibility.to_owned(),
                accepted_at: moment(duty),
                closes_by: moment(60 + 40 * duty),
                holder: (self.below(6) > 0).then(|| self.one(&NAMES).to_owned()),
                authority_version: 1 + self.below(3),
                cause: None,
                successor: None,
                state: if open {
                    self.one(&["held", "moving"])
                } else {
                    "closed"
                }
                .to_owned(),
                work_state: open.then(|| self.one(&STATES)),
                may_move: self.one(&[true, false]),
            }
        }
    }

    fn moment(seconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_798_761_600 + seconds)
    }

    /// Whether the evaluation at `at` rules a key of `record`, as it stands behind the task's `events`
    /// and its reading, for the lapse of an unanswered ask alone: the events are tells of other keys,
    /// no mark of the key and none of every key stands, the time does not fall and no span of the key
    /// is due.
    fn lapses_alone(record: &Record, events: &[Event], at: SystemTime) -> bool {
        let view = &record.view;
        let elsewhere =
            |key: &Key, event: &Event| matches!(event, Event::Tell(d) if view::key_of(d) != *key);
        let alone = |key: &Key| {
            let mut spans = view.spans.iter();
            let spans = spans.any(|(end, spare)| *end <= at && spare == key);
            let quiet = events.iter().all(|event| elsewhere(key, event));
            quiet && !spans && !view.dirty.contains(key)
        };
        let due = |lead: &Lead| record.lapse(lead).is_some_and(|due| due <= at);
        let mut leads = record.leads();
        (!view.all && view.last.is_some_and(|last| last <= at))
            && leads.any(|lead| due(lead) && alone(&lead.key()))
    }

    /// What the walk must meet, and whether `record` holds it behind a task, which `fell` says
    /// stood earlier than the task ahead of it and `lapsed` says ruled a key by [`lapses_alone`].
    fn met(record: &Record, fell: bool, lapsed: bool) -> [(&'static str, bool); 10] {
        let asked = || record.leads().filter(|l| l.number.is_some());
        let rests = |((scope, responsibility), limit): ((&str, &str), &Limit)| {
            let key = (scope.to_owned(), responsibility.to_owned());
            let told = |d: &Summary| (&d.scope, &d.responsibility) == (&key.0, &key.1);
            record.keys.get(&key) == Some(&Ruled::at_rest(limit))
                && !record.duties.values().any(told)
                && !record.leads().any(|l| l.key() == key)
        };
        let mut limited = record.requested().into_iter().flat_map(Limits::entries);
        let rests = limited.any(rests);
        let elsewhere = |lead: &Lead| {
            let other = |s: &String, r: &String| (s, r) != (&lead.scope, &lead.responsibility);
            let is = |name: &String| lead.name.as_ref() == Some(name);
            let told = |d: &Summary| {
                other(&d.scope, &d.responsibility) && d.holder.as_ref().is_some_and(is)
            };
            let moved = |m: &Moving| {
                other(&m.scope, &m.responsibility) && (is(&m.change.from) || is(&m.change.to))
            };
            record.duties.values().any(told) || record.moves().any(moved)
        };
        let ruled = RULED.take();
        [
            ("an asked lead", asked().next().is_some()),
            ("a move", !record.moves.is_empty()),
            ("a retired lead", asked().any(|l| l.retired_at.is_some())),
            ("a key at rest", rests),
            (
                "a key at rest beside an open duty",
                rests && !record.duties.is_empty(),
            ),
            ("a task earlier than the last", fell),
            (
                "an asked lead's name that another key's duty or move holds",
                asked().any(|l| l.retired_at.is_none() && elsewhere(l)),
            ),
            (
                "a key with members that the task did not rule",
                record.view.places.keys().any(|key| !ruled.contains(key)),
            ),
            ("a kept end of a spare span", !record.view.spans.is_empty()),
            ("a lapse with no event of its key", lapsed),
        ]
    }

    /// [`task`] leaves the record that a whole task leaves. Forty walks of four hundred tasks, over
    /// four keys, twelve duties and five names: each task brings none to three events and is read
    /// both ways, each on its own record, and behind every task the two records are equal and the
    /// view that [`task`] kept equals one made anew. Every 37th task the record goes on from its
    /// carried form, which holds no view. The walk fails where it meets nothing of one of the kinds
    /// that [`met`] names.
    ///
    /// Rejects a key passed over while the record keeps of it something other than rest; a rule
    /// handed no name of the other keys' duties; a view that keeps a settled move or misses a
    /// dropped duty's holder; and a key left unruled where its span ends, where an ask of it lapses
    /// or its laying stands, where another key takes or lets go the name of its asked lead, where an
    /// event or a change of the limits reaches it, and where a task's time falls back. The walk does
    /// not reach a lead that a move of
    /// another key alone keeps from retiring: `a_lead_retires_by_the_names_of_every_key` of
    /// `tests/allocation.rs` states that one. The steps that both sides share are held by the
    /// stated cases of that file.
    #[test]
    fn a_task_leaves_the_record_that_a_whole_task_leaves() {
        let mut tasks: BTreeMap<&str, u64> = BTreeMap::new();
        for walk in 0..40 {
            let (mut record, mut whole) = (Record::default(), Record::default());
            let mut course = Course {
                drawn: walk,
                told: 0,
                seconds: 0,
            };
            let mut last = moment(0);
            for step in 0..400 {
                let at = course.time();
                let events: Vec<Event> =
                    (0..course.below(4)).map(|_| course.event(&whole)).collect();
                let settled = settle(record.clone(), events.clone(), at);
                let lapsed = lapses_alone(&settled, &events, at);
                record = task(record, events.clone(), at);
                whole = whole.task_whole(events, at);
                assert_eq!(record, whole, "walk {walk}, task {step}");
                assert_eq!(record.view, anew(&record), "walk {walk}, task {step}");
                for (what, met) in met(&record, at < last, lapsed) {
                    *tasks.entry(what).or_default() += u64::from(met);
                }
                assert_eq!(
                    kept_toward(&record),
                    toward(&record),
                    "walk {walk}, task {step}"
                );
                if step % 37 == 36 {
                    let text = record.carry().to_string();
                    record = Record::carried(text.as_bytes()).expect("the carried form reads");
                    assert_eq!(record, whole, "walk {walk}, task {step}, read back");
                }
                last = at;
            }
        }
        assert!(tasks.values().all(|&met| met > 0), "{tasks:?}");
    }

    /// A duty told again, under a higher number, at another key and a later `closes_by`: a task at
    /// the first `closes_by` leaves it standing, and `ada` leads the second key alone. Behind each
    /// of the three tasks the record is the whole task's and the view is one made anew. Rejects a
    /// view that takes the earlier summary's entries out by the later one's key or deadline.
    #[test]
    fn a_duty_told_again_at_another_key_and_deadline_leaves_nothing_behind() {
        let told = |number, (scope, responsibility): (&str, &str), closes| Summary {
            request: "duty-0".to_owned(),
            number,
            scope: scope.to_owned(),
            responsibility: responsibility.to_owned(),
            accepted_at: moment(0),
            closes_by: moment(closes),
            holder: Some("ada".to_owned()),
            authority_version: 1,
            cause: None,
            successor: None,
            state: "held".to_owned(),
            work_state: Some(WorkState::Idle),
            may_move: true,
        };
        let (first, second) = (told(1, KEYS[0], 10), told(2, KEYS[1], 20));
        let (mut record, mut whole) = (Record::default(), Record::default());
        for (events, seconds, stands, key) in [
            (vec![Event::Tell(first.clone())], 1, &first, KEYS[0]),
            (vec![Event::Tell(second.clone())], 2, &second, KEYS[1]),
            (vec![], 10, &second, KEYS[1]),
        ] {
            record = task(record, events.clone(), moment(seconds));
            whole = whole.task_whole(events, moment(seconds));
            assert_eq!(record.duties.values().collect::<Vec<_>>(), [stands]);
            let led: Vec<Key> = record.leads().map(Lead::key).collect();
            assert_eq!(led.iter().map(spelled).collect::<Vec<_>>(), [key]);
            assert_eq!(record, whole, "at {seconds}");
            assert_eq!(record.view, anew(&record), "at {seconds}");
        }
    }

    /// Which keys each task hands to the rule, by hand. `s/a` and `t/a` have limits; `s/a` asks for
    /// a lead, which answers as `lin`, the holder of `s/b`'s one duty. The answer's taking starts a
    /// span, so the task behind it rules `s/a` once more, and behind that one that duty's first tell
    /// marks `s/a` by `lin`'s name alone; one under the same holder marks `s/b` alone, and one that
    /// names another holder marks both. A task at the last one's time, a refused answer and the kept
    /// end of a move each rule no key, and the end of an ask's laying that stands rules `s/a`; the
    /// move is `a-3`'s, which `ada` holds above her bound and the rule sends to `lin`. A task 2
    /// seconds earlier than the last one
    /// rules each key with a member, and the task 1 second behind that one rules none. Rejects a
    /// name let go and taken again by each tell of its duty, under which one key's tells have
    /// another key ruled at every task; marks that stand joined to the keys that a change of the
    /// limits rules, under which a second change rules each key at rest; no mark where the first
    /// holder of a name comes; every key ruled at a task that stands at the last one's time, or
    /// behind a fall at each task until the time ahead of the fall is reached again; a mark by a
    /// refused answer or by the kept end of a move, which the rule does not read; and no mark by a
    /// laying that stands, which it does.
    #[test]
    fn a_task_rules_the_keys_that_it_reaches_and_no_other() {
        let told =
            |request: &str, number, (scope, responsibility): (&str, &str), holder: &str| Summary {
                request: request.to_owned(),
                number,
                scope: scope.to_owned(),
                responsibility: responsibility.to_owned(),
                accepted_at: moment(0),
                closes_by: moment(900),
                holder: Some(holder.to_owned()),
                authority_version: 1,
                cause: None,
                successor: None,
                state: "held".to_owned(),
                work_state: Some(STATES[number as usize % 4]),
                may_move: true,
            };
        let limits = |expect| Event::Change {
            path: "/factory/limits.json".to_owned(),
            text: r#"{"version": 0, "instructions": "leads", "limits": [
                {"scope": "s", "responsibility": "a", "leads_at_most": 2, "held_at_most": 1,
                 "spare_seconds": 600, "ask_seconds": 3600},
                {"scope": "t", "responsibility": "a", "leads_at_most": 2, "held_at_most": 1,
                 "spare_seconds": 600, "ask_seconds": 3600}]}"#
                .to_owned(),
            expect,
        };
        let [a, b, c, _] = KEYS;
        let closed = Summary {
            state: "closed".to_owned(),
            work_state: None,
            ..told("a-2", 2, a, "ada")
        };
        let answered = Event::Answer {
            lead: 1,
            name: "lin".to_owned(),
        };
        let tell = Event::Tell;
        let refused = Event::Answer {
            lead: 1,
            name: "kay".to_owned(),
        };
        let stands = Event::Laid {
            lead: 1,
            retire: false,
            ok: true,
        };
        let taken = Event::Moved {
            request: "a-3".to_owned(),
            expect: 1,
            ended: Ended::Taken,
        };
        let twice = task(Record::default(), vec![limits(0)], moment(1));
        RULED.take();
        task(twice, vec![limits(1)], moment(2));
        assert_eq!(RULED.take(), BTreeSet::new());
        let mut record = Record::default();
        for (step, (seconds, events, ruled)) in [
            (1, vec![limits(0)], vec![a, c]),
            (
                2,
                vec![
                    tell(told("a-1", 1, a, "ada")),
                    tell(told("a-2", 1, a, "ada")),
                ],
                vec![a, c],
            ),
            (3, vec![tell(closed), answered], vec![a]),
            (4, vec![], vec![a]),
            (5, vec![tell(told("b-1", 1, b, "lin"))], vec![a, b]),
            (6, vec![], vec![]),
            (7, vec![tell(told("b-1", 2, b, "lin"))], vec![b]),
            (8, vec![tell(told("b-1", 3, b, "kay"))], vec![a, b]),
            (8, vec![], vec![]),
            (9, vec![refused], vec![]),
            (10, vec![stands], vec![a]),
            (11, vec![tell(told("a-3", 1, a, "ada"))], vec![a]),
            (12, vec![], vec![a]),
            (13, vec![taken], vec![]),
            (11, vec![], vec![a, b]),
            (12, vec![], vec![]),
        ]
        .into_iter()
        .enumerate()
        {
            record = task(record, events, moment(seconds));
            let keys = RULED.take();
            assert_eq!(
                keys.iter().map(spelled).collect::<Vec<_>>(),
                ruled,
                "step {step}, at {seconds}"
            );
        }
        let lead = record.leads().find(|l| l.number == Some(1));
        let lead = lead.expect("lead 1 stands");
        let kept = ("kay".to_owned(), "lead 1 serves as lin".to_owned());
        assert_eq!(lead.refused, Some(kept));
        assert_eq!(lead.ask, Some(Laying::Stands(moment(10))));
        let ends: Vec<(&str, Outcome)> = (record.moves())
            .map(|m| (&*m.change.request, m.outcome))
            .collect();
        assert_eq!(ends, [("a-3", Outcome::Accepted)]);
        assert_eq!(
            record.leads().filter_map(|l| l.number).collect::<Vec<_>>(),
            [1]
        );
    }

    /// A duty's summary by hand: `request` of the key, held by `holder`, queued, free to move, with
    /// `closes_by` at `closes` seconds.
    fn open_duty(request: &str, key: (&str, &str), holder: &str, closes: u64) -> Summary {
        Summary {
            request: request.to_owned(),
            number: 1,
            scope: key.0.to_owned(),
            responsibility: key.1.to_owned(),
            accepted_at: moment(0),
            closes_by: moment(closes),
            holder: Some(holder.to_owned()),
            authority_version: 1,
            cause: None,
            successor: None,
            state: "held".to_owned(),
            work_state: Some(WorkState::Queued),
            may_move: true,
        }
    }

    /// The closing tell of `duty`.
    fn close_of(duty: &Summary) -> Event {
        Event::Tell(Summary {
            number: duty.number + 1,
            state: "closed".to_owned(),
            work_state: None,
            ..duty.clone()
        })
    }

    /// The first change of the limits, with the entries `entries`: each a key with its
    /// `leads_at_most`, `held_at_most` and `spare_seconds`.
    fn first_limits(entries: &[((&str, &str), u64, u64, u64)]) -> Event {
        let entry = |&((scope, responsibility), leads, held, spare): &_| {
            format!(
                r#"{{"scope": "{scope}", "responsibility": "{responsibility}",
                "leads_at_most": {leads}, "held_at_most": {held}, "spare_seconds": {spare}, "ask_seconds": 3600}}"#
            )
        };
        let entries: Vec<String> = entries.iter().map(entry).collect();
        let entries = entries.join(", ");
        Event::Change {
            path: "/factory/limits.json".to_owned(),
            text: format!(r#"{{"version": 0, "instructions": "leads", "limits": [{entries}]}}"#),
            expect: 0,
        }
    }

    /// One task of a scripted history, read both ways: the record behind [`task`], which is the
    /// whole task's and whose view is one made anew.
    fn both(record: Record, whole: &mut Record, events: Vec<Event>, seconds: u64) -> Record {
        let record = task(record, events.clone(), moment(seconds));
        *whole = std::mem::take(whole).task_whole(events, moment(seconds));
        assert_eq!(record, *whole, "at {seconds}");
        assert_eq!(record.view, anew(&record), "at {seconds}");
        record
    }

    /// Two keys whose spare spans end at one moment. `s/a` and `t/a` each hold two duties under one
    /// holder with `held_at_most` 1, so each asks for a lead at 1 second: leads 1 and 2. One duty of
    /// each closes at 2 seconds, from which spare holds at both keys, and with `spare_seconds` 5
    /// both spans end at 7. The task at 4 seconds rules both keys once more and changes nothing, so
    /// no mark stands; the task at 7 seconds, with no event, rules both keys and retires both
    /// leads. Rejects a task that wakes one key for the span's ends it reaches, under which lead 2
    /// serves on behind its span.
    #[test]
    fn two_spans_that_end_by_one_task_wake_both_keys() {
        let [a, _, c, _] = KEYS;
        let duties = [
            open_duty("a-1", a, "ada", 900),
            open_duty("a-2", a, "ada", 900),
            open_duty("c-1", c, "kay", 900),
            open_duty("c-2", c, "kay", 900),
        ];
        let mut events = vec![first_limits(&[(a, 2, 1, 5), (c, 2, 1, 5)])];
        events.extend(duties.iter().cloned().map(Event::Tell));
        let mut whole = Record::default();
        let record = both(Record::default(), &mut whole, events, 1);
        let asked = |record: &Record| -> Vec<(Key, u64, Option<SystemTime>)> {
            let asked = record.leads().filter_map(|l| Some((l, l.number?)));
            asked.map(|(l, n)| (l.key(), n, l.retired_at)).collect()
        };
        let owned =
            |(scope, responsibility): (&str, &str)| (scope.to_owned(), responsibility.to_owned());
        assert_eq!(asked(&record), [(owned(a), 1, None), (owned(c), 2, None)]);
        let closes = vec![close_of(&duties[1]), close_of(&duties[3])];
        let record = both(record, &mut whole, closes, 2);
        let ends: Vec<(SystemTime, Key)> = record.view.spans.iter().cloned().collect();
        assert_eq!(ends, [(moment(7), owned(a)), (moment(7), owned(c))]);
        let record = both(record, &mut whole, vec![], 4);
        RULED.take();
        let record = both(record, &mut whole, vec![], 7);
        let ruled = RULED.take();
        assert_eq!(ruled.iter().map(spelled).collect::<Vec<_>>(), [a, c]);
        let retired = Some(moment(7));
        assert_eq!(
            asked(&record),
            [(owned(a), 1, retired), (owned(c), 2, retired)]
        );
    }

    /// An ask's laying that stands and its lapse each rule its key, by hand. Under `ask_seconds` 10,
    /// `ada` holds two duties at `s/a` above her one place, so lead 1 is asked for at 1 second, and
    /// `kay` holds one at `t/a`; the task at 3 seconds finds no key marked. Each course goes on from
    /// there with the keys that each task rules. The ask laid at 4 seconds lapses at 14, where lead 1
    /// retires at a task with no event and at one that brings a tell of `t/a` alone, and a task at 13
    /// does not rule `s/a`. A change to 5 seconds at 6 retires it at the first task behind 9, and one
    /// to 20 at 24. A record read back from its carried form behind the laying retires it at 14 too,
    /// with a task between the two and with none. A spent laying rules no key, then or later, and
    /// neither does the lapse of a lead that has answered or, behind its retirement, that lead's own.
    /// A lead with no number whose ask stands, which no run writes and a carried record can hold,
    /// wakes no key and names no timer.
    /// Rejects a lapse that wakes no key, or one that wakes it a second early; a laying that stands
    /// and marks no key, or a spent one that marks it; a lapse kept by the limits of the laying's
    /// task; and one kept for a lead that does not wait.
    #[test]
    fn a_standing_ask_rules_its_key_at_its_laying_and_at_its_lapse() {
        let [a, _, c, _] = KEYS;
        let asks = |seconds: u64, expect| match first_limits(&[(a, 2, 1, 600), (c, 2, 1, 600)]) {
            Event::Change { path, text, .. } => Event::Change {
                path,
                text: text.replace("3600", &seconds.to_string()),
                expect,
            },
            other => other,
        };
        let end = |ok| Event::Laid {
            lead: 1,
            retire: false,
            ok,
        };
        let tell = |number| {
            let duty = open_duty("c-1", c, "kay", 900);
            Event::Tell(Summary { number, ..duty })
        };
        let duty = |request| Event::Tell(open_duty(request, a, "ada", 900));
        let answer = Event::Answer {
            lead: 1,
            name: "lin".to_owned(),
        };
        let start = [
            (
                1,
                vec![asks(10, 0), duty("a-1"), duty("a-2"), tell(1)],
                vec![a, c],
            ),
            (2, vec![], vec![a, c]),
            (3, vec![], vec![]),
        ];
        let stands = (4, vec![end(true)], vec![a]);
        let quiet = |seconds| (seconds, vec![], vec![]);
        let alone = |seconds| (seconds, vec![], vec![a]);
        // Each course with the second ahead of whose task the record is read back, and the second of
        // the task that retires lead 1. Its retirement brings the ask of lead 2 at the next task.
        for (course, back, retires) in [
            (
                vec![
                    stands.clone(),
                    quiet(13),
                    alone(14),
                    alone(15),
                    alone(16),
                    quiet(17),
                ],
                None,
                Some(14),
            ),
            (
                vec![
                    stands.clone(),
                    (13, vec![tell(2)], vec![c]),
                    (14, vec![tell(3)], vec![a, c]),
                ],
                None,
                Some(14),
            ),
            (
                vec![
                    stands.clone(),
                    (6, vec![asks(5, 1)], vec![a, c]),
                    quiet(8),
                    alone(11),
                ],
                None,
                Some(11),
            ),
            (
                vec![
                    stands.clone(),
                    (6, vec![asks(20, 1)], vec![a, c]),
                    quiet(14),
                    quiet(23),
                    alone(24),
                ],
                None,
                Some(24),
            ),
            (
                vec![
                    stands.clone(),
                    (5, vec![], vec![a, c]),
                    quiet(13),
                    alone(14),
                ],
                Some(5),
                Some(14),
            ),
            (
                vec![stands.clone(), (14, vec![], vec![a, c])],
                Some(14),
                Some(14),
            ),
            (
                vec![(4, vec![end(false)], vec![]), quiet(14), quiet(599)],
                None,
                None,
            ),
            (
                vec![
                    stands.clone(),
                    (5, vec![answer], vec![a]),
                    alone(6),
                    quiet(14),
                ],
                None,
                None,
            ),
        ] {
            let (mut record, mut whole) = (Record::default(), Record::default());
            for (seconds, events, ruled) in start.iter().cloned().chain(course.clone()) {
                if back == Some(seconds) {
                    let text = record.carry().to_string();
                    record = Record::carried(text.as_bytes()).expect("the carried form reads");
                }
                RULED.take();
                record = both(record, &mut whole, events, seconds);
                let keys = RULED.take();
                let keys: Vec<_> = keys.iter().map(spelled).collect();
                assert_eq!(keys, ruled, "at {seconds} of {course:?}");
            }
            let lead = record.leads().find(|l| l.number == Some(1));
            let retired = lead.expect("lead 1 stands").retired_at;
            assert_eq!(retired, retires.map(moment), "{course:?}");
        }
        let mut record = Record::default();
        for (seconds, events, _) in start.into_iter().chain([stands]) {
            record = task(record, events, moment(seconds));
        }
        let mut leads = record.leads.values_mut();
        let lead = leads.find(|l| l.number == Some(1));
        lead.expect("lead 1 stands").number = None;
        let text = record.carry().to_string();
        let mut record = Record::carried(text.as_bytes()).expect("the carried form reads");
        for seconds in [5, 6, 14] {
            RULED.take();
            record = task(record, vec![], moment(seconds));
        }
        assert_eq!(RULED.take(), BTreeSet::new());
        assert_eq!(open(&record), [Open::Timer { due: moment(900) }]);
    }

    /// An answer in the task that reaches a duty's `closes_by` is judged behind that deadline. At
    /// `s/a`, with `held_at_most` 2, `ada` holds three duties and `lin` one, so `a-3` moves toward
    /// `lin`; `lin`'s own duty closes at 2 seconds, and `lin` stands by the move alone. At `t/a`
    /// lead 1 is asked for. The task at 50 seconds, `a-3`'s `closes_by`, brings lead 1's answer as
    /// `lin`: the record read at that time holds no `a-3`, so its move is settled and `lin`'s lead
    /// is off the record, and the answer counts. Rejects a reading that takes the changed duties
    /// ahead of the deadlines, under which the move stands through the answer, which is refused
    /// for a lead that the record no longer holds behind the task.
    #[test]
    fn an_answer_is_judged_behind_the_deadline_that_its_task_reaches() {
        let [a, _, c, _] = KEYS;
        let lin = open_duty("l-1", a, "lin", 900);
        let duties = [
            open_duty("a-1", a, "ada", 900),
            open_duty("a-2", a, "ada", 900),
            open_duty("a-3", a, "ada", 50),
            lin.clone(),
            open_duty("c-1", c, "kay", 900),
            open_duty("c-2", c, "kay", 900),
        ];
        let mut events = vec![first_limits(&[(a, 3, 2, 600), (c, 2, 1, 600)])];
        events.extend(duties.iter().cloned().map(Event::Tell));
        let mut whole = Record::default();
        let record = both(Record::default(), &mut whole, events, 1);
        let moves = |record: &Record| -> Vec<(String, String, String)> {
            let moves = record.moves().map(|m| m.change.clone());
            moves.map(|m| (m.request, m.from, m.to)).collect()
        };
        let moving = ("a-3".to_owned(), "ada".to_owned(), "lin".to_owned());
        assert_eq!(moves(&record), std::slice::from_ref(&moving));
        let record = both(record, &mut whole, vec![close_of(&lin)], 2);
        assert_eq!(moves(&record), [moving]);
        let named = |record: &Record| -> Vec<(Key, Option<u64>)> {
            let lin = |l: &&Lead| l.name.as_deref() == Some("lin");
            let leads = record.leads().filter(lin);
            leads.map(|l| (l.key(), l.number)).collect()
        };
        let owned =
            |(scope, responsibility): (&str, &str)| (scope.to_owned(), responsibility.to_owned());
        assert_eq!(named(&record), [(owned(a), None)]);
        let answer = Event::Answer {
            lead: 1,
            name: "lin".to_owned(),
        };
        let record = both(record, &mut whole, vec![answer], 50);
        assert!(!record.duties.contains_key("a-3"));
        assert!(moves(&record).iter().all(|(request, ..)| request != "a-3"));
        assert_eq!(named(&record), [(owned(c), Some(1))]);
        let lead = record.leads().find(|l| l.number == Some(1));
        let lead = lead.expect("lead 1 stands");
        assert_eq!((lead.answered_at, &lead.refused), (Some(moment(50)), &None));
    }

    /// A duty told again at another key under an unsettled move is moved there as well, and both
    /// moves settle with it. At `s/a`, with `held_at_most` 1, `ada` holds two duties and lead 1
    /// answers as `lin`, so `a-2` moves toward `lin` under version 1. Behind a task with no event,
    /// its next tell, of the same version, names `kay` at `s/b`, where `kay` holds a duty that may
    /// not move: the first move stands, and at `s/a`, which the tell alone marks, spare holds from
    /// that task, `ada` holding one duty and `lin` none. Lead 2 is asked for at `s/b` and answers as
    /// `bo`, and `a-2` moves toward `bo`. Its closing tell settles both moves. Rejects a reading
    /// that settles the first move of a changed duty alone, under which the second stands with no
    /// duty; and a tell at another key that leaves the earlier key unmarked, under which no span
    /// starts there.
    #[test]
    fn a_duty_moved_at_two_keys_settles_both_moves() {
        let [a, b, ..] = KEYS;
        let stays = Summary {
            may_move: false,
            ..open_duty("b-1", b, "kay", 900)
        };
        let first = open_duty("a-2", a, "ada", 900);
        let events = vec![
            first_limits(&[(a, 2, 1, 600), (b, 2, 1, 600)]),
            Event::Tell(open_duty("a-1", a, "ada", 900)),
            Event::Tell(first.clone()),
            Event::Tell(stays),
        ];
        let answer = |lead, name: &str| Event::Answer {
            lead,
            name: name.to_owned(),
        };
        let moves = |record: &Record| -> Vec<(Key, String, String, String)> {
            let moves = record.moves().map(|m| (m, m.change.clone()));
            let moves = moves.map(|(m, c)| ((m.scope.clone(), m.responsibility.clone()), c));
            moves.map(|(k, c)| (k, c.request, c.from, c.to)).collect()
        };
        let moving = |key: (&str, &str), from: &str, to: &str| {
            let key = (key.0.to_owned(), key.1.to_owned());
            (key, "a-2".to_owned(), from.to_owned(), to.to_owned())
        };
        let mut whole = Record::default();
        let record = both(Record::default(), &mut whole, events, 1);
        let record = both(record, &mut whole, vec![answer(1, "lin")], 2);
        assert_eq!(moves(&record), [moving(a, "ada", "lin")]);
        let record = both(record, &mut whole, vec![], 3);
        let spare = |record: &Record| {
            let kept = record.keys.get(&(a.0.to_owned(), a.1.to_owned()));
            kept.and_then(|ruled| ruled.kept.spare_since)
        };
        assert_eq!(spare(&record), None);
        let second = Summary {
            number: 2,
            ..open_duty("a-2", b, "kay", 900)
        };
        let record = both(record, &mut whole, vec![Event::Tell(second.clone())], 4);
        assert_eq!(spare(&record), Some(moment(4)));
        let record = both(record, &mut whole, vec![answer(2, "bo")], 5);
        let two = [moving(a, "ada", "lin"), moving(b, "kay", "bo")];
        assert_eq!(moves(&record), two);
        let record = both(record, &mut whole, vec![], 6);
        assert_eq!(moves(&record), two);
        let record = both(record, &mut whole, vec![close_of(&second)], 7);
        assert_eq!(moves(&record), []);
        assert!(!record.duties.contains_key("a-2"));
    }
}
