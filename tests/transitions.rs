//! The two functions of the update's record, walked with no stack, and the events of one task.
//!
//! Group 1, the walk: from an accepted request it delivers, at every record it reaches and at
//! every moment an engine can deliver it, each event that what the record keeps open lets reach
//! the update: an answer in the owner's, the successor's or a stranger's name that names no
//! version or one of the first three, an answer in nobody's name, a transfer to each of the three
//! that expects version 1 or 2 (one taken transfer a walk), each end of each open activity, an
//! install's and an application's by the runner's three reports, and
//! each open timer at or behind its due moment. Beside each record it keeps [`Rules`], what
//! the parent specification's D2 to D4 make of the events so far, read from the events alone
//! and never from the two functions, and it holds the rules behind every delivery. Each other
//! event leaves the record equal. An answer that does not count leaves the fields the two
//! functions act on equal, which the walk reads as the record's read-out with no `answers`, and
//! adds one entry to `answers`, `refused` with its reason; a refused transfer leaves the whole
//! read-out equal. Behind every delivery the read-out's `state`, `open`, `target_revision`,
//! `result` and each action's evidence and revision are what the rules give. Rejects a handoff
//! that raises no version, a judgement of an answer by name alone, a transfer taken with no
//! compare, a transition that takes any answer, one that sets the request's deadline again at a
//! handoff or a transfer, a stage left open at or behind the request's deadline, a holder that
//! stays the owner's behind the handoff, a read-out that states a result ahead of its file or
//! drops what a failed end brought, an instruction, an answer or an action under a version whose
//! install has not returned, and a late end of an application left at a transfer that counts.
//! At every record it reaches the walk also holds W1 of the
//! specification of scaling: an open record has the one work state and the `may_move` that the
//! rules give from the stage, whether the present instruction stands and whether a task read the
//! duty's deadline, and a closed one has none and may not move; and the walk counts the open
//! records of each word, those that may move and those that may not, each count failing at 0.
//! Rejects a duty counted under no word or a word other than the rules', a closed duty with a
//! word, and `may_move` behind a read deadline or over an open application.
//!
//! Group 2, one task's events: the deadlines first by the task's time, then the answers, the
//! transfers, and last the ends. Rejects an answer taken ahead of a due handoff, an end counted
//! in a task at or behind the request's deadline, a transfer read ahead of an answer of its task,
//! and an end read ahead of a transfer.
//!
//! Group 3, a request with no pair (the parent's D8): the duty is unassigned until the
//! resolution of its address returns. Rejects an answer counted while the duty is unassigned,
//! and an unresolved address that waits for a deadline.
//!
//! Group 4, the summary a duty tells the allocation: each field as written by hand from the
//! case's request and events, and one JSON object of the summary's table alone.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use factory_runtime::update::record::{
    self, Acted, Deadline, Ended, Event, Open, Reading, Record, Summary, WorkState,
};
use factory_runtime::update::{rfc3339, Holding, Request, RequestFile, Stage};
use serde_json::{json, Map, Value};

const OWNER: &str = "ada";
const SUCCESSOR: &str = "lin";
/// A name that is neither the owner's nor the successor's.
const STRANGER: &str = "noor";
/// The request's deadlines, in seconds from its acceptance.
const DUTY_SECONDS: u64 = 20;
const DEADLINE_SECONDS: u64 = 120;

/// The moment `seconds` behind the walk's acceptance, which stands off a whole second, as an
/// engine records a start.
fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::new(1_000_000 + seconds, 250_000_000)
}

/// The moments an event can reach the update at: the two due moments and the last nanosecond
/// ahead of each. Every rule turns on which side of a due moment a task stands, and the
/// acceptance's own moment stands on the side of the last nanosecond ahead of the duty's.
fn moments() -> [SystemTime; 4] {
    let (duty, deadline) = (at(DUTY_SECONDS), at(DEADLINE_SECONDS));
    let last = Duration::from_nanos(1);
    [duty - last, duty, deadline - last, deadline]
}

/// The evidence a passed verification returns, and the one a failed last attempt reports.
fn evidence(name: &str) -> PathBuf {
    PathBuf::from(format!("/updates/runs/walk-1/verify/{name}/evidence.md"))
}

/// What the verifier's evidence of `name` states.
fn reading(name: &str) -> Reading {
    Reading {
        evidence: evidence(name),
        revision: Some(format!("revision-{name}")),
        found: None,
    }
}

/// The evidence a passed application returns.
fn application() -> PathBuf {
    PathBuf::from("/updates/runs/walk-1/apply/attempt-1/evidence.md")
}

/// What an action entry of the read-out holds: its kind, its version, its outcome, its evidence
/// and, on a verification, the revision.
type Act = (
    &'static str,
    u64,
    &'static str,
    Option<PathBuf>,
    Option<String>,
);

/// The entry of an action of `kind` under `version` that is open.
fn opened(kind: &'static str, version: u64) -> Act {
    (kind, version, "open", None, None)
}

/// The record's read-out as JSON.
fn read_out(record: &Record) -> Value {
    serde_json::from_str(&record.read_out()).expect("the read-out is one JSON object")
}

/// The read-out with no `answers`: the fields the two functions act on and what they leave.
fn acting(out: &Value) -> Vec<(&String, &Value)> {
    let fields = out.as_object().expect("an object");
    fields
        .iter()
        .filter(|(name, _)| *name != "answers")
        .collect()
}

/// The fields of `fields` that a node's key holds: each but `answers` at the top and every moment
/// of a past event, the fields `at`, `started_at` and `ended_at`.
fn kept(fields: &Map<String, Value>, top: bool) -> impl Iterator<Item = (&String, &Value)> {
    let past = ["at", "started_at", "ended_at"];
    let kept = move |name: &str| !(top && name == "answers" || past.contains(&name));
    fields.iter().filter(move |(name, _)| kept(name))
}

/// Whether the read-outs `a` and `b`, at the top where `top` holds, are equal in the fields that
/// [`kept`] keeps, at every depth, as values.
fn same(a: &Value, b: &Value, top: bool) -> bool {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => {
            let (mut a, mut b) = (kept(a, top), kept(b, top));
            loop {
                match (a.next(), b.next()) {
                    (None, None) => return true,
                    (Some((n, v)), Some((m, w))) if n == m && same(v, w, false) => {}
                    _ => return false,
                }
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(v, w)| same(v, w, false))
        }
        _ => a == b,
    }
}

/// Feeds to `state` the names and the text of the fields of `out` that [`same`] compares, so two
/// read-outs it finds equal feed the same.
fn digest(out: &Value, top: bool, state: &mut DefaultHasher) {
    match out {
        Value::Object(fields) => kept(fields, top).for_each(|(name, value)| {
            name.hash(state);
            digest(value, false, state);
        }),
        Value::Array(entries) => entries.iter().for_each(|entry| digest(entry, false, state)),
        Value::String(text) => text.hash(state),
        _ => {}
    }
}

fn answers_of(out: &Value) -> &[Value] {
    out["answers"].as_array().map_or(&[], Vec::as_slice)
}

/// The walk's request, read by the one reader from a made-up file.
fn request() -> Request {
    parsed(&format!(
        r#"{{"version": 0, "id": "walk-1", "scope": "reports", "responsibility": "board",
        "target": "dashboard", "change": "Add a row",
        "owner": "{OWNER}", "successor": "{SUCCESSOR}", "duty_deadline_seconds": {DUTY_SECONDS},
        "deadline_seconds": {DEADLINE_SECONDS}, "result": "result.json"}}"#
    ))
}

/// The request of `text`, read by the one reader as the walk's file holds it.
fn parsed(text: &str) -> Request {
    let carried = serde_json::json!({ "path": "/updates/request.json", "text": text });
    let file: RequestFile = serde_json::from_value(carried).expect("the carried form decodes");
    Request::parse(file).expect("the walk's request reads")
}

fn accepted() -> Record {
    Record::accept(request(), at(0))
}

/// An answer in `name` that names `authority` where given.
fn answer_as(name: &str, authority: Option<u64>) -> Event {
    Event::Answer {
        name: Some(name.to_owned()),
        authority,
    }
}

/// An answer in `name` that names no version, as the first increment's command sends it.
fn answer(name: &str) -> Event {
    answer_as(name, None)
}

fn transfer(to: &str, expect: u64) -> Event {
    Event::Transfer {
        to: to.to_owned(),
        expect,
    }
}

fn laid(name: &str, version: u64, ok: bool) -> Event {
    Event::Laid {
        name: name.to_owned(),
        version,
        ok,
    }
}

/// The ends an engine can deliver for `action`; an awaited answer has none of its own.
fn ends_of(action: &Open) -> Vec<Event> {
    let acted = [
        Acted::Completed(application()),
        Acted::Refused(Some(application())),
        Acted::Failed(Some(application())),
        Acted::Failed(None),
    ];
    match action {
        Open::Timer { deadline, .. } => vec![Event::Due(*deadline)],
        Open::Lay { name, version } => [true, false].map(|ok| laid(name, *version, ok)).to_vec(),
        Open::Install { version } => acted
            .map(|ended| Event::Installed {
                version: *version,
                ended,
            })
            .to_vec(),
        Open::Apply { version } => acted
            .map(|ended| Event::Applied {
                version: *version,
                ended,
            })
            .to_vec(),
        Open::Verify { version } => [
            Ok(reading("passed")),
            Err(Some(reading("failed"))),
            Err(None),
        ]
        .map(|ended| Event::Verified {
            version: *version,
            ended,
        })
        .to_vec(),
        Open::Reply { .. } => [true, false].map(|ok| Event::Replied { ok }).to_vec(),
        Open::Answer => Vec::new(),
        Open::Resolve => {
            let holding = Holding {
                owner: STRANGER.to_owned(),
                successor: SUCCESSOR.to_owned(),
            };
            vec![Event::Resolved(Some(holding)), Event::Resolved(None)]
        }
    }
}

const NAMES: [&str; 3] = [OWNER, SUCCESSOR, STRANGER];

/// The answers of the walk: each name with no version or one of the first three, and one in
/// nobody's name.
fn answers() -> Vec<Event> {
    let named = [None, Some(1), Some(2), Some(3)];
    let mut answers: Vec<Event> = NAMES
        .iter()
        .flat_map(|name| named.map(|authority| answer_as(name, authority)))
        .collect();
    answers.push(Event::Answer {
        name: None,
        authority: None,
    });
    answers
}

/// The transfers of the walk: to each name, expecting version 1 or 2.
fn transfers() -> Vec<Event> {
    NAMES
        .iter()
        .flat_map(|to| [1, 2].map(|expect| transfer(to, expect)))
        .collect()
}

/// Every event of the walk: the answers, the transfers and the ends of every action a record can
/// name, a laying, an install and an application under each version a walk reaches among them.
fn alphabet() -> Vec<Event> {
    let reply = Open::Reply {
        answered_by: None,
        ended: Err((Stage::Assignment, None)),
    };
    let lays = NAMES.iter().flat_map(|name| {
        (1..=4).map(|version| Open::Lay {
            name: name.to_string(),
            version,
        })
    });
    let acts = (1..=4).flat_map(|version| {
        [
            Open::Install { version },
            Open::Apply { version },
            Open::Verify { version },
        ]
    });
    let actions = [timer(Deadline::Duty), timer(Deadline::Request)]
        .into_iter()
        .chain(lays)
        .chain([Open::Resolve])
        .chain(acts)
        .chain([reply]);
    answers()
        .into_iter()
        .chain(transfers())
        .chain(actions.flat_map(|action| ends_of(&action)))
        .collect()
}

/// Each event that `record` lets an engine deliver at the walk's moment `now` or behind it, with
/// the moment of its task: an answer at any moment, a transfer at any moment where `expected`
/// holds of the version it expects, either end of each open activity, each open timer at its
/// due moment or behind it, and the end of the laying the task at `now` stopped naming, in that
/// task (`unnamed`). An answer and a transfer pass over the last second ahead of the request's
/// deadline, which stands on the same side of both due moments as the duty's due moment does.
fn deliveries_of(
    record: &Record,
    now: SystemTime,
    expected: &dyn Fn(u64) -> bool,
    unnamed: &Option<(String, u64, SystemTime)>,
) -> Vec<(Event, SystemTime)> {
    let from = |start: SystemTime| moments().into_iter().filter(move |t| *t >= start);
    let mut delivered: Vec<(Event, SystemTime)> = Vec::new();
    let transfer = |event: &Event| match event {
        Event::Transfer { expect, .. } => expected(*expect),
        _ => true,
    };
    let messages = answers()
        .into_iter()
        .chain(transfers().into_iter().filter(transfer));
    let spans = from(now).filter(|t| *t != at(DEADLINE_SECONDS) - Duration::from_nanos(1));
    for event in messages {
        delivered.extend(spans.clone().map(|t| (event.clone(), t)));
    }
    for action in record::open(record) {
        let start = match action {
            Open::Timer { due, .. } => now.max(due),
            _ => now,
        };
        for event in ends_of(&action) {
            delivered.extend(from(start).map(|t| (event.clone(), t)));
        }
    }
    if let Some((name, version, _)) = unnamed.as_ref().filter(|(.., t)| *t == now) {
        delivered.extend([true, false].map(|ok| (laid(name, *version, ok), now)));
    }
    delivered
}

/// What D2 to D4 make of the events so far, read from the events alone.
#[derive(Clone, Debug, PartialEq)]
struct Rules {
    /// Each version's holder and cause, from version 1; the last one stands.
    versions: Vec<(String, &'static str)>,
    /// A task at or behind the duty's deadline read it while a stage was open.
    duty_read: bool,
    /// The instruction of the present version stands.
    laid: bool,
    /// The answer that counted.
    counted: Option<String>,
    /// The application passed.
    applied: bool,
    /// The result, once a stage failed, the request's deadline came over a stage, or the
    /// verification ended.
    ended: Option<Ended>,
    /// Each stage that ended, with the moment of its task.
    ends: Vec<(Stage, SystemTime)>,
    /// How the reply ended: whether the result is written.
    replied: Option<bool>,
    /// The instructions that stand, to whom and under which version, in the order of their
    /// layings' ends.
    stood: Vec<(String, u64)>,
    /// Each install, application and verification the rules open, as the read-out holds its
    /// entry: `open` from the task that opens it, `unknown` where the duty moved while an install
    /// or an application was open, then what its end brought.
    acts: Vec<Act>,
    /// The laying the rules last stopped naming ahead of its end, with the moment of that task.
    unnamed: Option<(String, u64, SystemTime)>,
    /// The moment of the delivery that named the present laying.
    since: SystemTime,
}

impl Rules {
    /// The rules of the accepted request: the owner holds version 1.
    fn new() -> Rules {
        Rules {
            versions: vec![(OWNER.to_owned(), "accepted")],
            duty_read: false,
            laid: false,
            counted: None,
            applied: false,
            ended: None,
            ends: Vec::new(),
            replied: None,
            stood: Vec::new(),
            acts: Vec::new(),
            unnamed: None,
            since: at(0),
        }
    }

    /// The stage the rules hold open.
    fn stage(&self) -> Option<Stage> {
        match (&self.ended, &self.counted, self.applied) {
            (Some(_), _, _) => None,
            (None, None, _) => Some(Stage::Assignment),
            (None, Some(_), false) => Some(Stage::Application),
            (None, Some(_), true) => Some(Stage::Verification),
        }
    }

    /// How many transfers the rules took.
    fn transfers(&self) -> usize {
        let taken = |(_, cause): &&(String, &str)| *cause == "transfer";
        self.versions.iter().filter(taken).count()
    }

    /// The version that stands.
    fn version(&self) -> u64 {
        self.versions.len() as u64
    }

    /// Who holds the duty: the holder of the version that stands.
    fn holds(&self) -> &str {
        &self.versions.last().expect("version 1 stands").0
    }

    /// Whether an answer in `name`, naming `authority`, counts: in the assignment of a duty that
    /// is held, in the holder's name, under the present version, or naming none where that
    /// version is the first the name holds.
    fn counts(&self, name: Option<&str>, authority: Option<u64>) -> bool {
        let first = |name| self.versions.iter().position(|(held, _)| held == name);
        let version = authority.or_else(|| name.and_then(first).map(|at| at as u64 + 1));
        self.stage() == Some(Stage::Assignment)
            && self.held()
            && name == Some(self.holds())
            && version == Some(self.version())
    }

    /// Whether the duty is held: the present version is the first, or its install returned.
    fn held(&self) -> bool {
        let version = self.version();
        let installed = |a: &Act| (a.0, a.1, a.2) == ("install", version, "completed");
        version == 1 || self.acts.iter().any(installed)
    }

    /// The open action of `kind`, where one is.
    fn open(&mut self, kind: &str) -> Option<&mut Act> {
        self.acts.iter_mut().find(|a| a.0 == kind && a.2 == "open")
    }

    /// Why the rules refuse an answer in `name` that names `authority`, or none where it counts:
    /// the result is fixed, it names nobody, the duty is another's, it names another version, or
    /// it names none under a version that is not the first its name holds, or an answer counted.
    fn reason(&self, name: Option<&str>, authority: Option<u64>) -> Option<String> {
        let version = self.version();
        let first = |name: &str| self.versions.iter().position(|(held, _)| held == name);
        match (self.stage(), name, authority) {
            _ if self.counts(name, authority) => None,
            (None, ..) => Some("the duty is closed".to_owned()),
            (_, None, _) => Some(
                "the answer is no object with a string name and an optional whole-number authority"
                    .to_owned(),
            ),
            (Some(Stage::Assignment), Some(_), _) if !self.held() => Some(format!(
                "the duty moves to version {version}, whose install has not returned"
            )),
            (Some(Stage::Assignment), Some(name), _) if name != self.holds() => {
                Some(format!("the duty is {}'s", self.holds()))
            }
            (Some(Stage::Assignment), _, Some(named)) => Some(format!(
                "the answer names version {named}, and the duty stands at version {version}"
            )),
            (Some(Stage::Assignment), Some(name), None) if first(name).is_some() => Some(format!(
                "the answer names no version, and {name} held the duty ahead of version {version}"
            )),
            _ => Some("an answer counted already".to_owned()),
        }
    }

    /// Whether a transfer to `to` that expects `expect` is taken: over an open stage, at the
    /// present version, to another than the holder.
    fn takes(&self, to: &str, expect: u64) -> bool {
        self.stage().is_some() && expect == self.version() && to != self.holds()
    }

    /// The next version for `to` by `cause`, with its install open: every open action ends
    /// `unknown`, an open application or verification gives way to the assignment of `to`, and
    /// an open assignment waits for its instruction.
    fn raise(&mut self, to: &str, cause: &'static str) {
        for act in &mut self.acts {
            if act.2 == "open" {
                act.2 = "unknown";
            }
        }
        self.versions.push((to.to_owned(), cause));
        self.laid = false;
        if self.stage().is_some() {
            self.counted = None;
            self.applied = false;
        }
        self.acts.push(opened("install", self.version()));
    }

    /// Reads the deadlines that a task at `t` reaches: the request's ends the open stage, and the
    /// duty's, read once over an open stage, hands an open assignment to the successor.
    fn reckon(&mut self, t: SystemTime) {
        if let Some(stage) = self.stage().filter(|_| t >= at(DEADLINE_SECONDS)) {
            self.ended = Some(Err((stage, None)));
            self.ends.push((stage, t));
        }
        if self.stage().is_some() && !self.duty_read && t >= at(DUTY_SECONDS) {
            self.duty_read = true;
            if self.stage() == Some(Stage::Assignment) && self.holds() != SUCCESSOR {
                self.raise(SUCCESSOR, "deadline");
            }
        }
    }

    /// The laying the rules name: the holder's under the present version while the assignment
    /// of a held duty is open and its instruction does not stand.
    fn lay(&self) -> Option<(String, u64)> {
        let assigning = self.stage() == Some(Stage::Assignment) && self.held() && !self.laid;
        assigning.then(|| (self.holds().to_owned(), self.version()))
    }

    /// The work state and `may_move` the rules give (W1 of the specification of scaling), from
    /// the stage, whether the present instruction stands, whether a task read the duty's
    /// deadline and whether the present version's install has returned, is open or is spent: a
    /// moving duty is `active` while its install is open and `blocked` once its install's
    /// attempts are spent, and may not move; an open application or verification is `active`;
    /// an open assignment is `queued` while its laying is owed and `idle` once the instruction
    /// stands; a closed duty has none. The duty may move in the assignment of a held duty alone,
    /// until a task reads its own deadline.
    fn work(&self) -> (Option<WorkState>, bool) {
        let version = self.version();
        let installing = |a: &Act| (a.0, a.1, a.2) == ("install", version, "open");
        match self.stage() {
            None => (None, false),
            Some(_) if !self.held() && self.acts.iter().any(installing) => {
                (Some(WorkState::Active), false)
            }
            Some(_) if !self.held() => (Some(WorkState::Blocked), false),
            Some(Stage::Assignment) if self.laid => (Some(WorkState::Idle), !self.duty_read),
            Some(Stage::Assignment) => (Some(WorkState::Queued), !self.duty_read),
            Some(Stage::Application | Stage::Verification) => (Some(WorkState::Active), false),
        }
    }

    /// Reads one event that reached the update in a task at `t`. The end of a laying that
    /// stands is listed where it is the laying the rules name, or the one a step of the same
    /// task stopped naming; a laying stops being named, other than by its own end, where the
    /// version moves on, an answer counts or the stage closes.
    fn read(&mut self, event: &Event, t: SystemTime) {
        let named = self.lay();
        let own = |name: &String, version: &u64| named == Some((name.clone(), *version));
        if let Event::Laid {
            name,
            version,
            ok: true,
        } = event
        {
            if !own(name, version) && self.unnamed == Some((name.clone(), *version, t)) {
                self.stood.push((name.clone(), *version));
            }
        }
        if let Event::Laid { name, version, .. } = event {
            if self
                .unnamed
                .as_ref()
                .is_some_and(|(n, v, at)| n == name && v == version && *at == t)
            {
                self.unnamed = None;
            }
        }
        let earlier = matches!(self.unnamed, Some((.., at)) if at == t);
        let started = self.since < t;
        self.step(event, t);
        let failed =
            matches!(event, Event::Laid { name, version, ok: false } if own(name, version));
        let ended = matches!(event, Event::Laid { name, version, .. } if own(name, version));
        if self.lay().is_some() && self.lay() != named {
            self.since = t;
        }
        if named.is_some() && self.lay() != named && !ended && !earlier && started {
            self.unnamed = named.clone().map(|(name, version)| (name, version, t));
        }
        // A laying that fails to its end stops being named by its own end, and the record
        // keeps no laying behind it, unless a step of the same task stopped naming another.
        if failed && !earlier {
            self.unnamed = None;
        }
    }

    /// Reads one event that reached the update in a task at `t`, behind the deadlines `t`
    /// reaches.
    fn step(&mut self, event: &Event, t: SystemTime) {
        // A laying that stands is listed ahead of the deadlines of its task.
        if let Event::Laid {
            name,
            version,
            ok: true,
        } = event
        {
            let assigning = self.stage() == Some(Stage::Assignment) && self.held();
            if assigning && name == self.holds() && *version == self.version() && !self.laid {
                self.laid = true;
                self.stood.push((name.clone(), *version));
            }
        }
        self.reckon(t);
        let Some(stage) = self.stage() else {
            if let (None, Event::Replied { ok }) = (self.replied, event) {
                self.replied = Some(*ok);
            }
            return;
        };
        let fail = |evidence| Some(Err((stage, evidence)));
        match event {
            Event::Answer { name, authority } if self.counts(name.as_deref(), *authority) => {
                self.counted = name.clone();
                self.acts.push(opened("apply", self.version()));
            }
            Event::Transfer { to, expect } => {
                if self.takes(to, *expect) {
                    self.raise(to, "transfer");
                }
            }
            Event::Laid { name, version, ok } if stage == Stage::Assignment => {
                if name == self.holds() && *version == self.version() && !self.laid && self.held() {
                    self.laid = *ok;
                    self.ended = if *ok { None } else { fail(None) };
                    if *ok {
                        self.stood.push((name.clone(), *version));
                    }
                }
            }
            Event::Installed { version, ended } => {
                if let Some(install) = self.open("install").filter(|a| a.1 == *version) {
                    (install.2, install.3) = entry(ended);
                    if matches!(ended, Acted::Refused(_)) {
                        self.ended = fail(None);
                    }
                }
            }
            Event::Applied { version, ended }
                if stage == Stage::Application && *version == self.version() =>
            {
                let completed = matches!(ended, Acted::Completed(_));
                let apply = self.open("apply").expect("the application is open");
                (apply.2, apply.3) = entry(ended);
                self.applied = completed;
                self.ended = if completed { None } else { fail(None) };
                if completed {
                    self.acts.push(opened("verify", self.version()));
                }
            }
            Event::Verified { version, ended }
                if stage == Stage::Verification && *version == self.version() =>
            {
                let outcome = if ended.is_ok() { "completed" } else { "failed" };
                let read = ended.clone().map_or_else(|read| read, Some);
                let (evidence, revision) = read.map(|r| (r.evidence, r.revision)).unzip();
                let verify = self.open("verify").expect("the verification is open");
                (verify.2, verify.3, verify.4) = (outcome, evidence, revision.flatten());
                let ended = ended.clone().map(|read| read.evidence);
                let ended = ended.map_err(|read| (stage, read.map(|read| read.evidence)));
                self.ended = Some(ended);
            }
            _ => {}
        }
        if self.stage() != Some(stage) {
            self.ends.push((stage, t));
        }
    }
}

/// The refusal of W1, which the walk names at the accepted request and behind every delivery.
const W1: &str = "W1: the work state or may_move is not the one the rules give";

fn timer(deadline: Deadline) -> Open {
    let seconds = match deadline {
        Deadline::Duty => DUTY_SECONDS,
        Deadline::Request => DEADLINE_SECONDS,
    };
    Open::Timer {
        deadline,
        due: at(seconds),
    }
}

/// The outcome and the evidence an action's entry takes from how it ended, by the runner's
/// report alone.
fn entry(ended: &Acted) -> (&'static str, Option<PathBuf>) {
    match ended {
        Acted::Completed(evidence) => ("completed", Some(evidence.clone())),
        Acted::Refused(evidence) => ("refused", evidence.clone()),
        Acted::Failed(evidence) => ("failed", evidence.clone()),
    }
}

/// A measure that every event that changes a record must raise: the version, the stage, whether
/// the duty is held, the reading of the duty's deadline, the laying, the count of the listed
/// instructions, then the count of the ended actions.
fn rank(record: &Record) -> (u64, u8, bool, bool, bool, usize, usize) {
    let open = record::open(record);
    let phase = match (record.stage(), record.replied()) {
        (Some(Stage::Assignment), _) => 0,
        (Some(Stage::Application), _) => 1,
        (Some(Stage::Verification), _) => 2,
        (None, None) => 3,
        (None, Some(_)) => 4,
    };
    let out = read_out(record);
    let held = out["state"] != "moving";
    let read = phase == 0 && !open.contains(&timer(Deadline::Duty));
    let laid = phase == 0 && !open.iter().any(|action| matches!(action, Open::Lay { .. }));
    let listed = out["instructions"].as_array().map_or(0, Vec::len);
    let actions = out["actions"].as_array().cloned().unwrap_or_default();
    let ended = actions.iter().filter(|a| a["outcome"] != "open").count();
    (record.version(), phase, held, read, laid, listed, ended)
}

/// Holds the rules of group 1 over one delivery: `before`, with the rules `was` up to it, took
/// `event` in a task at `t` and gave `after`, with the rules `rules` up to it; each record comes
/// with its read-out, and `due` holds the rules and the read-out of `before` as the deadlines
/// that `t` reaches leave them, ahead of `event`.
fn hold(
    (before, out_before): (&Record, &Value),
    was: &Rules,
    (event, t): (&Event, SystemTime),
    (after, out_after): (&Record, &Value),
    rules: &Rules,
    (due, out_due): (&Rules, &Value),
) -> Result<(), &'static str> {
    let open = record::open(after);
    let opens = |action: &Open| open.contains(action);
    if let Event::Answer { name, authority } = event {
        let counts = due.counts(name.as_deref(), *authority);
        if !counts && acting(out_due) != acting(out_after) {
            return Err("A3: an answer that does not count changed more than the answers");
        }
        let (kept, read) = (answers_of(out_due), answers_of(out_after));
        let last = read
            .last()
            .filter(|_| read.len() == kept.len() + 1 && read.starts_with(kept));
        let verdict = if counts { "counted" } else { "refused" };
        let named = |field: &str, value: Value| last.is_some_and(|last| last[field] == value);
        if !(named("name", name.clone().into())
            && named("version", (*authority).into())
            && named("verdict", verdict.into())
            && named("reason", due.reason(name.as_deref(), *authority).into()))
        {
            return Err("an answer did not add its one entry, with its verdict, to the answers");
        }
    }
    if let Event::Transfer { to, expect } = event {
        if !due.takes(to, *expect) && out_due != out_after {
            return Err("A1: a transfer that is refused changed the record");
        }
    }
    let counted = answers_of(out_after)
        .iter()
        .filter(|answer| answer["verdict"] == "counted")
        .count();
    let applications: Vec<u64> = (rules.acts.iter())
        .filter(|act| act.0 == "apply")
        .map(|act| act.1)
        .collect();
    if counted != applications.len() || !applications.is_sorted_by(|a, b| a < b) {
        return Err("A3: the answers counted are not one for each application, under its version");
    }
    let list = |field: &str, key: &str| -> Vec<Value> {
        let entries = out_after[field].as_array().map_or(&[][..], Vec::as_slice);
        entries.iter().map(|entry| entry[key].clone()).collect()
    };
    let versions: Vec<(Value, Value)> = (list("versions", "holder").into_iter())
        .zip(list("versions", "cause"))
        .collect();
    let expected: Vec<(Value, Value)> = (rules.versions.iter())
        .map(|(holder, cause)| (holder.clone().into(), (*cause).into()))
        .collect();
    let numbers: Vec<Value> = (1..=rules.version()).map(Value::from).collect();
    if versions != expected || list("versions", "version") != numbers {
        return Err("A1, A2: the versions are not the ones the transfers and the handoff give");
    }
    let taken = list("versions", "at");
    if rules.versions.len() > was.versions.len() && taken.last() != Some(&rfc3339(t).into()) {
        return Err("a version taken in this task stands at another moment than the task's");
    }
    if out_after["holder"] != rules.holds() || out_after["authority_version"] != rules.version() {
        return Err("the record's holder or version is not the one the rules give");
    }
    let stood: Vec<(Value, Value)> = (list("instructions", "to").into_iter())
        .zip(list("instructions", "version"))
        .collect();
    let laid: Vec<(Value, Value)> = (rules.stood.iter())
        .map(|(to, version)| (to.clone().into(), (*version).into()))
        .collect();
    read_out_holds(out_after, &open, rules)?;
    if stood != laid {
        return Err("the instructions are not the ones the rules give");
    }
    let actions: Vec<(Value, Value, Value)> = (list("actions", "kind").into_iter())
        .zip(list("actions", "version"))
        .zip(list("actions", "outcome"))
        .map(|((kind, version), outcome)| (kind, version, outcome))
        .collect();
    let opened: Vec<(Value, Value, Value)> = (rules.acts.iter())
        .map(|act| (act.0.into(), act.1.into(), act.2.into()))
        .collect();
    if actions != opened {
        return Err(
            "the actions, their versions or their outcomes are not the ones the rules give",
        );
    }
    let installed = |version: u64| {
        let completed = |a: &Act| (a.0, a.1, a.2) == ("install", version, "completed");
        rules.acts.iter().any(completed)
    };
    let returned: Vec<bool> = (1..=rules.version()).map(installed).collect();
    let stated: Vec<bool> = (list("versions", "installed_at").iter())
        .map(Value::is_string)
        .collect();
    if stated != returned {
        return Err("a version states an install's return other than where its install returned");
    }
    let moving = rules.stage().is_some() && !rules.held();
    let acting_open = |action: &Open| {
        matches!(
            action,
            Open::Lay { .. } | Open::Answer | Open::Apply { .. } | Open::Verify { .. }
        )
    };
    if moving && open.iter().any(acting_open) {
        return Err("T2: an instruction or an action is open under a version not installed");
    }
    let install = (rules.acts.iter())
        .find(|act| act.0 == "install" && act.2 == "open")
        .filter(|_| rules.stage().is_some())
        .map(|act| Open::Install { version: act.1 });
    let installs: Vec<&Open> = (open.iter())
        .filter(|action| matches!(action, Open::Install { .. }))
        .collect();
    if installs != install.iter().collect::<Vec<_>>() {
        return Err("T2: the install open is not the open install of the present version");
    }
    let changed = acting(out_before) != acting(out_after);
    if changed && rank(after) <= rank(before) {
        return Err("an event moved the update backwards");
    }
    let ended = |open: &[Open]| open.iter().any(|action| ends_of(action).contains(event));
    if ended(&record::open(before)) && ended(&open) {
        return Err("the end of an action left the action open");
    }
    if after.answered_by() != rules.counted.as_deref() {
        return Err("A3: the answer that counted is not the one the rules give");
    }
    if after.accepted_at() != at(0) || after.request() != before.request() {
        return Err("A4: an event moved the acceptance or the request");
    }
    for action in &open {
        if let Open::Timer { deadline, .. } = action {
            if *action != timer(*deadline) {
                return Err("A4: an event moved a due moment");
            }
        }
    }
    if before.result().is_some() && after.result() != before.result() {
        return Err("P6: a fixed result changed");
    }
    match after.result() {
        Some(Ok(_)) if !matches!(rules.ended, Some(Ok(_))) => {
            return Err("P6: completed with no passed verification");
        }
        Some(Err((stage, _))) if before.result().is_none() && Some(*stage) != was.stage() => {
            return Err("P6: the result names another stage than the one that was open");
        }
        ended if ended != rules.ended.as_ref() => {
            return Err("P6: the result is not the one the rules fix");
        }
        _ => {}
    }
    if after.ends() != rules.ends || after.replied() != rules.replied {
        return Err("a stage's or the reply's end is not the one of the task that ended it");
    }
    if after.stage() != rules.stage()
        || after.stage().is_some() != opens(&timer(Deadline::Request))
        || after.stage().is_some() && t >= at(DEADLINE_SECONDS)
    {
        return Err("a stage is open other than exactly while the task is ahead of the deadline");
    }
    let reply = open
        .iter()
        .find(|action| matches!(action, Open::Reply { .. }));
    let replying = rules.ended.is_some() && rules.replied.is_none();
    if reply.is_some() != replying || open.len() > 1 && replying {
        return Err("P6: no reply alone is open over the fixed result");
    }
    if let Some(Open::Reply { answered_by, ended }) = reply {
        if answered_by.as_deref() != rules.counted.as_deref() || Some(ended) != rules.ended.as_ref()
        {
            return Err("P6: the reply carries another result than the one fixed");
        }
    }
    let place = |action: &Open| open.iter().position(|named| named == action);
    let lay = place(&Open::Lay {
        name: rules.holds().to_owned(),
        version: rules.version(),
    });
    let lays = open
        .iter()
        .filter(|a| matches!(a, Open::Lay { .. }))
        .count();
    if rules.stage().is_some() && place(&timer(Deadline::Request)) != Some(0)
        || place(&timer(Deadline::Duty))
            .zip(lay)
            .is_some_and(|(duty, lay)| duty > lay)
    {
        return Err("the request's timer is not named first, or the laying ahead of the duty's");
    }
    let assigning = rules.stage() == Some(Stage::Assignment) && rules.held();
    if opens(&Open::Answer) != assigning {
        return Err("an answer is awaited outside the assignment of a held duty, or none in it");
    }
    match rules.stage() {
        Some(Stage::Assignment) => {
            if lay.is_some() != (assigning && !rules.laid) || lays != usize::from(lay.is_some()) {
                return Err("the holder's laying is open while its instruction stands, or not");
            }
            if opens(&timer(Deadline::Duty)) == rules.duty_read {
                return Err("A2: the duty's timer is open other than until its deadline is read");
            }
        }
        Some(Stage::Application)
            if !opens(&Open::Apply {
                version: rules.version(),
            }) =>
        {
            return Err("P6: an answer counted and no application is open");
        }
        Some(Stage::Verification)
            if !opens(&Open::Verify {
                version: rules.version(),
            }) =>
        {
            return Err("P6: the application passed and no verification is open");
        }
        _ => {}
    }
    let applying = open.iter().any(|a| matches!(a, Open::Apply { .. }));
    let verifying = open.iter().any(|a| matches!(a, Open::Verify { .. }));
    if applying && rules.counted.is_none() || verifying && !rules.applied {
        return Err("P8: a stage is open with no answer that counted or no passed application");
    }
    if (after.work_state(), after.may_move()) != rules.work() {
        return Err(W1);
    }
    Ok(())
}

/// Holds the read-out `out` of a record that keeps `open` open to what the rules `rules` give
/// from the events alone: `state`, what is open with the file or directory each writes, each
/// action's evidence and revision, `target_revision`, and the result once the reply wrote it,
/// each written here by hand. Rejects a result read out ahead of its file or behind a failed
/// reply, a failed end that drops its evidence or its revision, and an open action that names
/// another's files.
fn read_out_holds(out: &Value, open: &[Open], rules: &Rules) -> Result<(), &'static str> {
    let state = match rules.stage() {
        None => "closed",
        Some(_) if !rules.held() => "moving",
        Some(_) => "held",
    };
    if out["state"] != state {
        return Err("the state is not held, moving or closed as the stage and the install give it");
    }
    let named: Vec<Value> = open
        .iter()
        .map(|action| match action {
            Open::Timer { deadline, due } => {
                let deadline = match deadline {
                    Deadline::Duty => "duty",
                    Deadline::Request => "request",
                };
                json!({ "kind": "timer", "deadline": deadline, "due": rfc3339(*due) })
            }
            Open::Lay { name, .. } => {
                let file = format!("/updates/assignments/{name}/walk-1.md");
                json!({ "kind": "lay", "name": name, "evidence": file })
            }
            Open::Answer => json!({ "kind": "answer", "name": rules.holds() }),
            Open::Resolve => json!({ "kind": "resolve" }),
            Open::Install { .. } => {
                json!({ "kind": "install", "evidence": "/updates/runs/walk-1/install" })
            }
            Open::Apply { .. } => {
                json!({ "kind": "apply", "evidence": "/updates/runs/walk-1/apply" })
            }
            Open::Verify { .. } => {
                json!({ "kind": "verify", "evidence": "/updates/runs/walk-1/verify" })
            }
            Open::Reply { .. } => json!({ "kind": "reply", "evidence": "/updates/result.json" }),
        })
        .collect();
    if out.get("open").cloned().unwrap_or_else(|| json!([])) != Value::Array(named) {
        return Err("open is not what the second function names, with the file each writes");
    }
    let entries = out["actions"].as_array().cloned().unwrap_or_default();
    let ended = |act: &Act| json!([act.3, act.4]);
    if !entries
        .iter()
        .map(|entry| json!([entry["evidence"], entry["revision"]]))
        .eq(rules.acts.iter().map(ended))
    {
        return Err("an action's evidence or revision is not the one its end brought");
    }
    let verified = rules.acts.iter().rev().find(|act| act.0 == "verify");
    let revision = verified.and_then(|act| act.4.as_deref());
    if out["target_revision"] != json!(revision) {
        return Err("target_revision is not the revision of the latest verification");
    }
    let result = match (&rules.ended, rules.replied) {
        (Some(ended), Some(true)) => {
            let (outcome, stage, evidence) = match ended {
                Ok(evidence) => ("completed", None, Some(evidence)),
                Err((stage, evidence)) => ("failed", Some(stage.name()), evidence.as_ref()),
            };
            let mut result = json!({
                "version": 0, "id": "walk-1", "outcome": outcome, "live_adoption": "pending",
            });
            let fields = [
                ("failed_stage", stage.map(Value::from)),
                ("answered_by", rules.counted.clone().map(Value::from)),
                ("evidence", evidence.map(|path| json!(path))),
            ];
            for (field, value) in fields {
                if let Some(value) = value {
                    result[field] = value;
                }
            }
            result
        }
        _ => Value::Null,
    };
    if out["result"] != result {
        return Err("the result is not read out once the reply wrote it, as the reply wrote it");
    }
    Ok(())
}

/// A node of the walk: a record, the moment its last event reached it, and the rules up to it,
/// with the node and the delivery it was first reached by.
type Node = (
    Record,
    SystemTime,
    Rules,
    Option<(usize, Event, SystemTime)>,
);

/// The keys of the walk's nodes, in the order of the nodes: each node's read-out, the moment of
/// its last event and its rules with no moment of a stage's end and, of the layings, what a rule
/// reads, found by a digest of each.
#[derive(Default)]
struct Seen {
    keys: Vec<(Value, SystemTime, Rules)>,
    digests: HashMap<u64, Vec<usize>>,
}

impl Seen {
    /// Keeps the key of a record with the read-out `out`, reached at `t` under `rules`, where no
    /// node holds it: the read-out as [`same`] compares it, `t` and the rules.
    fn insert(&mut self, out: &Value, t: SystemTime, rules: &Rules) -> bool {
        let mut rules = rules.clone();
        rules.ends.iter_mut().for_each(|(_, t)| *t = at(0));
        // Of the laying named and the one last unnamed, a rule reads whether a task ahead of
        // `t` named the first, and the second only where `t` unnamed it.
        rules.since = if rules.since < t { at(0) } else { t };
        rules.unnamed = rules.unnamed.filter(|(.., at)| *at == t);
        let mut state = DefaultHasher::new();
        digest(out, true, &mut state);
        (t, &rules.versions).hash(&mut state);
        let found = self.digests.entry(state.finish()).or_default();
        let keys = &self.keys;
        let held = |&node: &usize| keys[node].1 == t && keys[node].2 == rules;
        if found
            .iter()
            .any(|node| held(node) && same(&keys[*node].0, out, true))
        {
            return false;
        }
        found.push(keys.len());
        self.keys.push((out.clone(), t, rules));
        true
    }
}

/// What a walk that held every rule covered: its nodes, its deliveries, each result it fixed, and
/// W1's count of the open nodes by their work state and whether they may move.
struct Report {
    nodes: usize,
    deliveries: usize,
    results: Vec<Ended>,
    worked: HashMap<(WorkState, bool), usize>,
}

/// The deliveries from the accepted request to the node `node`, then `last`.
fn trace(nodes: &[Node], mut node: usize, last: String) -> String {
    let mut steps = vec![last];
    while let Some((from, event, t)) = &nodes[node].3 {
        let behind = t.duration_since(at(0)).unwrap_or_default();
        steps.push(format!("{event:?} at {behind:?}"));
        node = *from;
    }
    steps.reverse();
    steps.join(", ")
}

/// Walks every order of deliveries from the accepted request and holds the rules at each one.
/// Two records that differ in their answers alone are one node, so the answers of every order
/// end the walk.
fn walk() -> Result<Report, String> {
    let mut nodes: Vec<Node> = vec![(accepted(), at(0), Rules::new(), None)];
    // Each node's key: its read-out with no answers, the moment of its last event and its rules,
    // all with no moment of a past event, which no rule reads ahead: two nodes that differ in
    // those moments alone take the same deliveries to the same ends.
    let mut seen = Seen::default();
    seen.insert(&read_out(&nodes[0].0), at(0), &nodes[0].2);
    // W1 at the accepted request; `hold` holds it at every record a delivery reaches.
    if (nodes[0].0.work_state(), nodes[0].0.may_move()) != nodes[0].2.work() {
        return Err(W1.to_owned());
    }
    let (mut deliveries, mut next) = (0, 0);
    while next < nodes.len() {
        let (record, now, was, _) = nodes[next].clone();
        let out = seen.keys[next].0.clone();
        // One taken transfer a walk; behind it, the transfers that expect a former version.
        let stale = |expect: u64| was.transfers() < 1 || expect < was.version();
        let delivered = deliveries_of(&record, now, &stale, &was.unnamed);
        for event in alphabet() {
            let after = record::transition(record.clone(), &event, now);
            let message = matches!(event, Event::Transfer { .. });
            if !message && !delivered.iter().any(|(known, _)| *known == event) && after != record {
                let broken = "an event the record does not wait for changed it".to_owned();
                return Err(trace(&nodes, next, format!("{broken}: {event:?}")));
            }
        }
        let mut ahead: Vec<(SystemTime, Rules, Value)> = Vec::new();
        for (event, t) in delivered {
            deliveries += 1;
            let after = record::transition(record.clone(), &event, t);
            let mut rules = was.clone();
            rules.read(&event, t);
            // The read-out is a function of the record alone.
            let read;
            let out_after = if after == record {
                &out
            } else {
                read = read_out(&after);
                &read
            };
            if !ahead.iter().any(|(at, ..)| *at == t) {
                let mut due = was.clone();
                due.reckon(t);
                let reckoned = record::task(record.clone(), Vec::new(), t);
                let out_due = if reckoned == record {
                    out.clone()
                } else {
                    read_out(&reckoned)
                };
                ahead.push((t, due, out_due));
            }
            let (_, due, out_due) = ahead.iter().find(|(at, ..)| *at == t).expect("kept");
            let delivery = (&event, t);
            if let Err(rule) = hold(
                (&record, &out),
                &was,
                delivery,
                (&after, out_after),
                &rules,
                (due, out_due),
            ) {
                let behind = t.duration_since(at(0)).unwrap_or_default();
                let last = format!("{event:?} at {behind:?}: {rule}");
                return Err(trace(&nodes, next, last));
            }
            if seen.insert(out_after, t, &rules) {
                nodes.push((after, t, rules, Some((next, event, t))));
            }
        }
        next += 1;
    }
    let mut results: Vec<Ended> = Vec::new();
    let mut worked = HashMap::new();
    for (record, ..) in &nodes {
        if let Some(ended) = record.result().filter(|ended| !results.contains(ended)) {
            results.push(ended.clone());
        }
        if let Some(word) = record.work_state() {
            *worked.entry((word, record.may_move())).or_insert(0) += 1;
        }
    }
    Ok(Report {
        nodes: nodes.len(),
        deliveries,
        results,
        worked,
    })
}

/// Group 1: every order of deliveries holds the rules, and the walk reaches each end the rules
/// name, so no rule holds for want of a record that reaches it.
#[test]
fn every_order_of_events_holds_the_rules() {
    let report = walk().unwrap_or_else(|broken| panic!("{broken}"));
    eprintln!(
        "the walk: {} nodes, {} deliveries",
        report.nodes, report.deliveries
    );
    // W1: each count fails at 0, so the walk reaches every word that a record at this base
    // reaches, open records that may move and that may not, an assignment whose own deadline
    // a task read, and a moving duty whose install's attempts are spent, which keeps timers
    // alone open.
    let count = |kept: &dyn Fn(WorkState, bool) -> bool| -> usize {
        let kept = |((word, may_move), _): &(&(WorkState, bool), &usize)| kept(*word, *may_move);
        report.worked.iter().filter(kept).map(|(_, n)| n).sum()
    };
    let assigning = |word| matches!(word, WorkState::Queued | WorkState::Idle);
    let counts = [
        ("active", count(&|word, _| word == WorkState::Active)),
        ("queued", count(&|word, _| word == WorkState::Queued)),
        ("idle", count(&|word, _| word == WorkState::Idle)),
        ("blocked", count(&|word, _| word == WorkState::Blocked)),
        ("may move", count(&|_, may_move| may_move)),
        ("open, may not move", count(&|_, may_move| !may_move)),
        (
            "assigning, may not move",
            count(&|word, may_move| assigning(word) && !may_move),
        ),
    ];
    eprintln!("W1's counts: {counts:?}");
    for (name, counted) in counts {
        assert!(counted > 0, "W1: no record of the walk is {name}");
    }
    let mut ends: Vec<Ended> = vec![
        Ok(evidence("passed")),
        Err((Stage::Assignment, None)),
        Err((Stage::Application, None)),
        Err((Stage::Verification, None)),
        Err((Stage::Verification, Some(evidence("failed")))),
    ];
    let mut reached = report.results;
    let key = |ended: &Ended| format!("{ended:?}");
    ends.sort_by_key(key);
    reached.sort_by_key(key);
    assert_eq!(reached, ends);
}

/// The laying of `name`'s instruction under `version`.
fn lay(name: &str, version: u64) -> Open {
    Open::Lay {
        name: name.to_owned(),
        version,
    }
}

/// Group 2: a task at or behind the duty's deadline hands the duty to the successor under
/// version 2 ahead of its answers, with or without the timer's end among its events, and so at
/// the first task too: the owner's answer counts for nothing, and the duty moves, with the
/// install of version 2 open and nothing laid. The successor's answer in that task is refused
/// as well, since the install has not returned; behind its return the successor's instruction is
/// laid and its answer counts. The failed end of the owner's laying in the handoff's task comes
/// last, and counts for nothing, since the record no longer names that laying. Rejects an
/// answer taken ahead of a due handoff, a handoff that raises no version, an end read ahead of
/// the handoff, and a version that takes an instruction or an answer ahead of its install.
#[test]
fn a_task_at_the_duty_deadline_hands_the_duty_on_ahead_of_its_answers_and_ends() {
    let task = |events| record::task(accepted(), events, at(DUTY_SECONDS));
    let install = Open::Install { version: 2 };
    for owner in [
        task(vec![answer(OWNER), Event::Due(Deadline::Duty)]),
        task(vec![answer(OWNER)]),
    ] {
        assert_eq!(owner.answered_by(), None);
        assert_eq!((owner.holder(), owner.version()), (Some(SUCCESSOR), 2));
        assert!(record::open(&owner).contains(&install));
        assert!(!record::open(&owner).contains(&lay(SUCCESSOR, 2)));
        assert_eq!(read_out(&owner)["state"], "moving");
    }
    let moving = task(vec![Event::Due(Deadline::Duty), answer(SUCCESSOR)]);
    assert_eq!(moving.answered_by(), None);
    let installed = Event::Installed {
        version: 2,
        ended: Acted::Completed(application()),
    };
    let held = record::transition(moving, &installed, at(21));
    assert!(record::open(&held).contains(&lay(SUCCESSOR, 2)));
    let out = read_out(&held);
    assert_eq!(out["state"], "held");
    assert_eq!(out["versions"][1]["installed_at"], rfc3339(at(21)));
    let successor = record::transition(held, &answer(SUCCESSOR), at(21));
    assert_eq!(successor.answered_by(), Some(SUCCESSOR));
    assert!(record::open(&successor).contains(&Open::Apply { version: 2 }));
    let unlaid = task(vec![laid(OWNER, 1, false), Event::Due(Deadline::Duty)]);
    assert_eq!(unlaid.result(), None);
    assert!(record::open(&unlaid).contains(&install));
}

/// Group 2: a stage's end, or the holder's answer, in a task at or behind the request's
/// deadline fails the stage that was open, whether or not the timer's end stands in that task;
/// an answer comes ahead of the end of its instruction's laying that failed and behind one that
/// stands, which the record then lists also in a task at the request's deadline, and each answer
/// of one task is read. Rejects an end counted in a task behind the deadline, a deadline read
/// from the timer's event alone, a task that reads the first or the last of its answers alone,
/// and a laying that stands dropped from `instructions` behind the answer of its task (panel
/// finding C15 of the record's read-out).
#[test]
fn a_stages_end_in_a_task_at_the_request_deadline_fails_that_stage() {
    let due = Event::Due(Deadline::Request);
    let task = |record, end| record::task(record, vec![end], at(DEADLINE_SECONDS));
    let failed = |stage| Some(Err((stage, None)));

    let assigned = task(accepted(), answer(SUCCESSOR));
    assert_eq!(assigned.result().cloned(), failed(Stage::Assignment));
    assert_eq!(assigned.answered_by(), None);
    let applying = record::transition(accepted(), &answer(OWNER), at(0));
    let applied = |version| Event::Applied {
        version,
        ended: Acted::Completed(application()),
    };
    let ended = task(applying.clone(), applied(1));
    assert_eq!(ended.result().cloned(), failed(Stage::Application));
    let verifying = record::transition(applying, &applied(1), at(0));
    let passed = Event::Verified {
        version: 1,
        ended: Ok(reading("passed")),
    };
    let ends = vec![passed, due];
    let verified = record::task(verifying, ends, at(DEADLINE_SECONDS));
    assert_eq!(verified.result().cloned(), failed(Stage::Verification));

    let answered = record::task(
        accepted(),
        vec![laid(OWNER, 1, false), answer(OWNER)],
        at(0),
    );
    assert_eq!(answered.answered_by(), Some(OWNER));
    assert_eq!(answered.result(), None);
    let answers = vec![answer(STRANGER), answer(OWNER), answer(SUCCESSOR)];
    assert_eq!(
        record::task(accepted(), answers, at(0)).answered_by(),
        Some(OWNER)
    );
    let stood = record::task(accepted(), vec![answer(OWNER), laid(OWNER, 1, true)], at(0));
    assert_eq!(stood.answered_by(), Some(OWNER));
    let out = read_out(&stood);
    assert_eq!(out["instructions"][0]["to"], OWNER);
    assert_eq!(out["actions"][0]["holder"], OWNER);
    let late = task(accepted(), laid(OWNER, 1, true));
    assert_eq!(late.result().cloned(), failed(Stage::Assignment));
    assert_eq!(read_out(&late)["instructions"][0]["to"], OWNER);
}

/// Group 2: the workflow judges a task's messages in their handlers and hands the task's ends
/// to the record behind them, so a laying that stands, in the task of an answer that counts, of
/// a transfer that is taken, or at the duty's deadline, reaches the record behind the step that
/// stopped naming it; the record lists its instruction all the same, as `task` does with the
/// laying read first. Rejects a record whose instructions depend on whether a message shared the
/// laying's task (a finding of a second reviewer, W1).
#[test]
fn a_laying_that_stands_is_listed_behind_the_messages_of_its_task() {
    let behind = |message: Event, at: SystemTime| {
        let moved = record::transition(accepted(), &message, at);
        let driven = record::task(moved, vec![laid(OWNER, 1, true)], at);
        let first = record::task(accepted(), vec![message, laid(OWNER, 1, true)], at);
        (read_out(&driven), read_out(&first))
    };
    for (message, at) in [
        (answer(OWNER), at(1)),
        (transfer(STRANGER, 1), at(1)),
        (answer(STRANGER), at(DUTY_SECONDS)),
    ] {
        let (driven, written) = behind(message.clone(), at);
        assert_eq!(
            driven["instructions"][0]["to"], OWNER,
            "{message:?}: {driven}"
        );
        assert_eq!(acting(&driven), acting(&written), "{message:?}");
    }
    let later = record::transition(accepted(), &answer(OWNER), at(1));
    let late = record::task(later, vec![laid(OWNER, 1, true)], at(DUTY_SECONDS - 1));
    assert!(
        read_out(&late).get("instructions").is_none(),
        "a later task listed it"
    );
}

/// Group 2: the answers of a task come ahead of its transfers, and its transfers ahead of its
/// ends, whatever order they reach it in: the owner's answer counts and the transfer of the same
/// task still raises the version over the open application, whose entry ends `unknown`, and the
/// duty moves to the successor with its install open; the application's later end counts for
/// nothing. A transfer hands the duty on ahead of the end of the former holder's laying, which
/// then counts for nothing; of two transfers that expect version 1 the first takes it. Rejects a
/// transfer read ahead of an answer of its task, an end read ahead of a transfer, a second
/// transfer that passes the same compare, and a late completion that is counted.
#[test]
fn a_task_reads_its_answers_then_its_transfers_then_its_ends() {
    let task = |events| record::task(accepted(), events, at(0));
    let both = task(vec![transfer(SUCCESSOR, 1), answer(OWNER)]);
    assert_eq!(answers_of(&read_out(&both))[0]["verdict"], "counted");
    assert_eq!(both.answered_by(), None);
    assert_eq!((both.holder(), both.version()), (Some(SUCCESSOR), 2));
    assert!(record::open(&both).contains(&Open::Install { version: 2 }));
    let late = Event::Applied {
        version: 1,
        ended: Acted::Completed(application()),
    };
    let late = record::transition(both.clone(), &late, at(1));
    assert_eq!(late, both);
    let out = read_out(&late);
    assert_eq!(out["actions"][0]["kind"], "apply");
    assert_eq!(out["actions"][0]["outcome"], "unknown");

    let moved = task(vec![laid(OWNER, 1, false), transfer(STRANGER, 1)]);
    assert!(record::open(&moved).contains(&Open::Install { version: 2 }));
    assert_eq!(moved.result(), None);
    let out = read_out(&moved);
    assert!(out.get("instructions").is_none(), "{out}");

    let two = task(vec![transfer(STRANGER, 1), transfer(SUCCESSOR, 1)]);
    assert_eq!((two.holder(), two.version()), (Some(STRANGER), 2));
    assert_eq!(
        two.refusal(SUCCESSOR, 1).as_deref(),
        Some("expected version 1, the duty stands at version 2")
    );
}

/// Group 2: a transfer in one task with the passed end of the open verification reads ahead of
/// that end: the verification's entry ends `unknown`, the end closes nothing, and the duty moves
/// to the successor under version 2 with its install open and no result (panel finding C11).
/// Rejects a verification of a former version that closes the duty ahead of the new version's
/// install.
#[test]
fn a_transfer_in_one_task_with_the_verifications_end_closes_nothing() {
    let applying = record::transition(accepted(), &answer(OWNER), at(0));
    let applied = Event::Applied {
        version: 1,
        ended: Acted::Completed(application()),
    };
    let verifying = record::transition(applying, &applied, at(0));
    let events = vec![
        Event::Verified {
            version: 1,
            ended: Ok(reading("passed")),
        },
        transfer(SUCCESSOR, 1),
    ];
    let moved = record::task(verifying, events, at(1));
    assert_eq!(moved.result(), None);
    assert_eq!(
        (moved.stage(), moved.version()),
        (Some(Stage::Assignment), 2)
    );
    assert!(record::open(&moved).contains(&Open::Install { version: 2 }));
    let out = read_out(&moved);
    assert_eq!(out["actions"][1]["kind"], "verify");
    assert_eq!(out["actions"][1]["outcome"], "unknown");
}

/// Group 2: a transfer in one task with the end of the open application reads ahead of that end
/// (the parent's D4 and D5, as issue #29 has them): the application's entry ends `unknown`, its
/// end counts for nothing, and the duty moves to the successor under version 2 with its install
/// open; the successor's answer counts only behind the install's return, and the application it
/// opens then is the target's to admit or find done. Rejects a late completion that is counted,
/// and a second application under the former version.
#[test]
fn a_transfer_in_one_task_with_the_applications_end_leaves_that_end_unknown() {
    let applying = record::transition(accepted(), &answer(OWNER), at(0));
    let applied = Event::Applied {
        version: 1,
        ended: Acted::Completed(application()),
    };
    let events = vec![applied, transfer(SUCCESSOR, 1)];
    let moved = record::task(applying, events, at(DUTY_SECONDS));
    assert_eq!((moved.holder(), moved.version()), (Some(SUCCESSOR), 2));
    assert_eq!(moved.stage(), Some(Stage::Assignment));
    assert_eq!(record::open(&moved)[1..], [Open::Install { version: 2 }]);
    let out = read_out(&moved);
    let field = |out: &Value, key: &str| -> Vec<Value> {
        let actions = out["actions"].as_array().expect("the actions");
        actions.iter().map(|action| action[key].clone()).collect()
    };
    assert_eq!(field(&out, "kind"), ["apply", "install"]);
    assert_eq!(field(&out, "outcome"), ["unknown", "open"]);
    assert_eq!(field(&out, "holder"), [OWNER, SUCCESSOR]);
    let early = record::transition(
        moved.clone(),
        &answer_as(SUCCESSOR, Some(2)),
        at(DUTY_SECONDS),
    );
    assert_eq!(early.answered_by(), None);
    let installed = Event::Installed {
        version: 2,
        ended: Acted::Completed(application()),
    };
    let held = record::transition(early, &installed, at(DUTY_SECONDS));
    let counted = record::transition(held, &answer_as(SUCCESSOR, Some(2)), at(DUTY_SECONDS));
    assert_eq!(counted.answered_by(), Some(SUCCESSOR));
    assert!(record::open(&counted).contains(&Open::Apply { version: 2 }));
}

/// Group 2: a transfer to a name that is no id of a request's form, such as one that leaves its
/// directory or one longer than a request's names may be, is refused and leaves the record
/// equal, since the name becomes a directory of its instruction's path. Rejects a transfer that
/// admits any name, which raises the version and then fails the update at its laying.
#[test]
fn a_transfer_to_no_name_is_refused_and_changes_nothing() {
    let long = "k".repeat(201);
    for name in ["../lin", "", "lin kai", &long] {
        let refused = accepted().refusal(name, 1).expect("no name is refused");
        assert!(
            refused.contains("field `to`") || refused.contains("at most 200"),
            "{refused}"
        );
        assert_eq!(
            record::task(accepted(), vec![transfer(name, 1)], at(0)),
            accepted()
        );
    }
    assert_eq!(accepted().refusal(&"k".repeat(200), 1), None);
}

/// Group 2: the answer's input in each form: an object with a string `name` and a whole-number
/// `authority`, or no `authority`, answers in that name, an unknown field of any JSON value
/// aside; any other input answers in nobody's name. Rejects an answer read by a name alone, one
/// whose version does not read as a whole number, and one refused for a field it does not know.
#[test]
fn an_answer_is_an_object_with_a_name_and_an_optional_whole_number_version() {
    let read = |text: &str| Event::answer_of(text.as_bytes());
    let nobody = Event::Answer {
        name: None,
        authority: None,
    };
    let cases = [
        (
            r#"{"name": "ada", "authority": 2}"#,
            answer_as(OWNER, Some(2)),
        ),
        (r#"{"name": "ada", "spare": true}"#, answer(OWNER)),
        (
            r#"{"name": "ada", "authority": 1, "spare": 1e400}"#,
            answer_as(OWNER, Some(1)),
        ),
        (r#"{"name": "ada", "authority": 1e400}"#, nobody.clone()),
        (r#""ada""#, nobody.clone()),
        ("ada", nobody.clone()),
        ("", nobody.clone()),
        (r#"{"name": "ada", "authority": "2"}"#, nobody.clone()),
        (r#"{"name": "ada", "authority": -1}"#, nobody.clone()),
        (r#"{"name": "ada", "authority": null}"#, nobody.clone()),
        (r#"{"authority": 1}"#, nobody.clone()),
        ("null", nobody),
    ];
    for (text, event) in cases {
        assert_eq!(read(text), event, "{text}");
    }
}

/// The walk's request with its address alone, accepted at the walk's acceptance.
fn unassigned() -> Record {
    let text = format!(
        r#"{{"version": 0, "id": "walk-1", "scope": "reports", "responsibility": "board",
        "target": "dashboard", "change": "Add a row", "duty_deadline_seconds": {DUTY_SECONDS},
        "deadline_seconds": {DEADLINE_SECONDS}, "result": "result.json"}}"#
    );
    Record::accept(parsed(&text), at(0))
}

fn resolved(owner: &str, successor: &str) -> Event {
    Event::Resolved(Some(Holding {
        owner: owner.to_owned(),
        successor: successor.to_owned(),
    }))
}

/// Group 3, a request that names no pair (the parent's D8): the duty is unassigned, the
/// resolution alone is open beside the request's timer, and an answer or a transfer counts for
/// nothing until the resolution returns. The return names the holder and the successor under
/// version 1, with the duty's timer, the holder's laying and the awaited answer; a return at or
/// behind the duty's deadline hands the duty to the successor in the same task, and the
/// successor stays the record's; a return in a task at the request's deadline counts for
/// nothing, as every other end there; a resolution that finds no holder fails the assignment at
/// once, and the duty it closes refuses a transfer as closed. Rejects an answer counted while
/// the duty is unassigned, a holder taken from a default, an unresolved address that waits for
/// the deadline, a return read ahead of the request's deadline, which names a holder on a duty
/// that is closed, a closed duty that still reads as unassigned to a transfer, a resolved
/// holder whose silence wakes nobody at the duty's deadline, and a successor that a version
/// above 1 takes from the request's pair, which a resolved duty has not.
#[test]
fn an_unassigned_duty_waits_for_its_resolution_alone() {
    let waiting = unassigned();
    let request_timer = Open::Timer {
        deadline: Deadline::Request,
        due: at(DEADLINE_SECONDS),
    };
    assert_eq!(record::open(&waiting), [request_timer, Open::Resolve]);
    let out = read_out(&waiting);
    assert_eq!(out["state"], "unassigned");
    assert_eq!(out["authority_version"], 1);
    for field in ["holder", "versions", "successor", "instructions"] {
        assert!(out.get(field).is_none(), "{field}: {out}");
    }

    let early = vec![answer(STRANGER), transfer(OWNER, 1)];
    let early = record::task(waiting.clone(), early, at(1));
    assert_eq!(acting(&read_out(&early)), acting(&out));
    let reasons: Vec<Value> = answers_of(&read_out(&early))
        .iter()
        .map(|a| a["reason"].clone())
        .collect();
    assert_eq!(reasons, ["the duty is unassigned"]);
    assert_eq!(
        waiting.refusal(OWNER, 1).as_deref(),
        Some("the duty is unassigned")
    );

    let held = record::transition(early, &resolved(STRANGER, SUCCESSOR), at(2));
    assert_eq!((held.holder(), held.version()), (Some(STRANGER), 1));
    let out = read_out(&held);
    assert_eq!(
        (&out["state"], &out["successor"]),
        (&"held".into(), &SUCCESSOR.into())
    );
    let first = serde_json::json!([
        { "version": 1, "holder": STRANGER, "cause": "accepted", "at": rfc3339(at(2)) }
    ]);
    assert_eq!(out["versions"], first);
    let named = [
        timer(Deadline::Request),
        timer(Deadline::Duty),
        lay(STRANGER, 1),
        Open::Answer,
    ];
    assert_eq!(record::open(&held), named);
    let counted = record::transition(held, &answer(STRANGER), at(3));
    assert_eq!(counted.answered_by(), Some(STRANGER));

    let late = record::transition(
        unassigned(),
        &resolved(STRANGER, SUCCESSOR),
        at(DUTY_SECONDS),
    );
    assert_eq!((late.holder(), late.version()), (Some(SUCCESSOR), 2));
    assert_eq!(read_out(&late)["successor"], SUCCESSOR);

    let missing = record::transition(unassigned(), &Event::Resolved(None), at(1));
    assert_eq!(missing.result(), Some(&Err((Stage::Assignment, None))));
    assert_eq!(missing.ends(), [(Stage::Assignment, at(1))]);
    assert_eq!(
        missing.refusal(OWNER, 1).as_deref(),
        Some("the duty is closed")
    );
    let due = vec![Event::Due(Deadline::Request)];
    let spent = record::task(unassigned(), due, at(DEADLINE_SECONDS));
    assert_eq!(spent.result(), Some(&Err((Stage::Assignment, None))));
    let returned = resolved(STRANGER, SUCCESSOR);
    let over = record::transition(unassigned(), &returned, at(DEADLINE_SECONDS));
    assert_eq!(over.result(), Some(&Err((Stage::Assignment, None))));
    let out = read_out(&over);
    for field in ["holder", "versions", "successor"] {
        assert!(out.get(field).is_none(), "{field}: {out}");
    }
}

/// The summary of a duty's `number`th tell as written here by hand from the walk's request: its
/// id and address, the acceptance, the request's deadline 120 seconds behind it, and the state
/// the case names. `held` names the holder, the version and its cause, beside the request's
/// successor; where it is none, the duty is unassigned and reads version 1.
fn told(
    number: u64,
    held: Option<(&str, u64, &str)>,
    state: &str,
    work_state: Option<WorkState>,
    may_move: bool,
) -> Summary {
    let named = |name: &str| Some(name.to_owned());
    Summary {
        request: "walk-1".to_owned(),
        number,
        scope: "reports".to_owned(),
        responsibility: "board".to_owned(),
        accepted_at: at(0),
        closes_by: at(120),
        holder: held.and_then(|(holder, ..)| named(holder)),
        authority_version: held.map_or(1, |(_, version, _)| version),
        cause: held.and_then(|(.., cause)| named(cause)),
        successor: held.and_then(|_| named(SUCCESSOR)),
        state: state.to_owned(),
        work_state,
        may_move,
    }
}

/// Group 4, the summary a duty tells the allocation (D1 and D7 of the specification of scaling),
/// for a record of each word a record at this base reaches and for a closed one, each field
/// written by hand from the case's request and events: the cause reads `accepted`, `deadline`
/// and `transfer` in turn. A duty moving to a version whose install has not returned reads
/// `moving`, is `active` while that install is open and `blocked` once its attempts are spent,
/// and may not move. A duty whose own deadline a task read while the successor held it
/// keeps its version and may not move, and nor may one that a transfer moves over an open
/// application, which issue 29 assigns anew: behind its install's return it is held and may
/// move again where no task read its deadline. A duty
/// whose address resolved has the holder and the successor the resolution returned. Rejects a
/// word taken from the stage alone, a word on a closed record or on one whose reply is open, a
/// `may_move` that holds behind a read deadline, over an open application or while the duty
/// moves, an install read as no action on the target, a spent install read as anything but
/// timers alone, a cause of an earlier version, a holder or successor read from the request
/// rather than the record, and a summary that carries a field of the record beyond its table.
#[test]
fn a_summary_states_the_duty_as_its_record_holds_it() {
    let (queued, idle, active, blocked) = (
        Some(WorkState::Queued),
        Some(WorkState::Idle),
        Some(WorkState::Active),
        Some(WorkState::Blocked),
    );
    let installed = |version| Event::Installed {
        version,
        ended: Acted::Completed(application()),
    };
    let accepted_by_owner = Some((OWNER, 1, "accepted"));
    let waiting = accepted();
    assert_eq!(
        waiting.summary(1),
        told(1, accepted_by_owner, "held", queued, true)
    );
    let laid_for_owner = record::transition(waiting, &laid(OWNER, 1, true), at(1));
    assert_eq!(
        laid_for_owner.summary(2),
        told(2, accepted_by_owner, "held", idle, true)
    );
    let handed = record::task(laid_for_owner.clone(), Vec::new(), at(DUTY_SECONDS));
    let by_deadline = Some((SUCCESSOR, 2, "deadline"));
    assert_eq!(
        handed.summary(3),
        told(3, by_deadline, "moving", active, false)
    );
    let handed = record::transition(handed, &installed(2), at(DUTY_SECONDS));
    assert_eq!(
        handed.summary(4),
        told(4, by_deadline, "held", queued, false)
    );

    let moving = record::transition(accepted(), &transfer(SUCCESSOR, 1), at(1));
    let to_successor = Some((SUCCESSOR, 2, "transfer"));
    assert_eq!(
        moving.summary(1),
        told(1, to_successor, "moving", active, false)
    );
    let spent = Event::Installed {
        version: 2,
        ended: Acted::Failed(None),
    };
    let spent = record::transition(moving.clone(), &spent, at(1));
    assert_eq!(
        spent.summary(2),
        told(2, to_successor, "moving", blocked, false)
    );
    let moved = record::transition(moving, &installed(2), at(1));
    assert_eq!(
        moved.summary(2),
        told(2, to_successor, "held", queued, true)
    );
    let read = record::task(moved, Vec::new(), at(DUTY_SECONDS));
    assert_eq!(
        read.summary(3),
        told(3, to_successor, "held", queued, false)
    );

    let applying = record::transition(laid_for_owner, &answer(OWNER), at(2));
    assert_eq!(
        applying.summary(3),
        told(3, accepted_by_owner, "held", active, false)
    );
    let over = record::transition(applying, &transfer(STRANGER, 1), at(3));
    let to_stranger = Some((STRANGER, 2, "transfer"));
    assert_eq!(
        over.summary(4),
        told(4, to_stranger, "moving", active, false)
    );
    let anew = record::transition(over.clone(), &installed(2), at(4));
    assert_eq!(anew.summary(5), told(5, to_stranger, "held", queued, true));
    let refused = Event::Installed {
        version: 2,
        ended: Acted::Refused(None),
    };
    let failed = record::transition(over, &refused, at(4));
    assert!(matches!(record::open(&failed)[..], [Open::Reply { .. }]));
    assert_eq!(
        failed.summary(5),
        told(5, to_stranger, "closed", None, false)
    );
    let replied = record::transition(failed, &Event::Replied { ok: true }, at(5));
    assert_eq!(
        replied.summary(6),
        told(6, to_stranger, "closed", None, false)
    );

    let resolution = record::transition(unassigned(), &resolved(STRANGER, SUCCESSOR), at(2));
    let found = Some((STRANGER, 1, "accepted"));
    assert_eq!(resolution.summary(1), told(1, found, "held", queued, true));
}

/// The summary encodes for the engine as one JSON object of the table's fields alone, with no
/// file, no version and no engine name; a field that holds nothing is left out, and the object
/// decodes to the summary it came from, each moment to its last nanosecond. An unassigned duty
/// has no holder, cause or successor, reads version 1, is `queued` and may not move. Rejects a
/// summary that carries the request's file or a version, a field written as null, a moment cut
/// to the read-out's millisecond, and an unassigned duty read as idle, blocked or free to move.
#[test]
fn a_summary_encodes_as_one_object_of_its_table() {
    let waiting = unassigned().summary(1);
    let queued = Some(WorkState::Queued);
    assert_eq!(waiting, told(1, None, "unassigned", queued, false));
    let closed = record::transition(accepted(), &laid(OWNER, 1, false), at(1)).summary(2);
    assert_eq!(
        closed,
        told(2, Some((OWNER, 1, "accepted")), "closed", None, false)
    );
    // An acceptance a nanosecond off the millisecond, and the request's deadline 120 seconds
    // behind it.
    let odd = UNIX_EPOCH + Duration::new(1_000_000, 250_000_001);
    let fine = Record::accept(request(), odd).summary(1);
    let closes_by = UNIX_EPOCH + Duration::new(1_000_120, 250_000_001);
    assert_eq!((fine.accepted_at, fine.closes_by), (odd, closes_by));
    let table = [
        "request",
        "number",
        "scope",
        "responsibility",
        "accepted_at",
        "closes_by",
        "holder",
        "authority_version",
        "cause",
        "successor",
        "state",
        "work_state",
        "may_move",
    ];
    let left_out = |absent: &[&str]| -> Vec<&str> {
        let mut names: Vec<&str> = table.into_iter().filter(|n| !absent.contains(n)).collect();
        names.sort_unstable();
        names
    };
    for (summary, fields, word) in [
        (
            waiting,
            left_out(&["holder", "cause", "successor"]),
            json!("queued"),
        ),
        (accepted().summary(7), left_out(&[]), json!("queued")),
        (fine, left_out(&[]), json!("queued")),
        (closed, left_out(&["work_state"]), Value::Null),
    ] {
        let encoded = serde_json::to_value(&summary).expect("a summary encodes");
        let mut names: Vec<&str> = (encoded.as_object().expect("one JSON object").keys())
            .map(String::as_str)
            .collect();
        names.sort_unstable();
        assert_eq!(names, fields);
        assert_eq!(
            encoded.get("work_state").cloned().unwrap_or(Value::Null),
            word
        );
        let decoded: Summary = serde_json::from_value(encoded).expect("a summary decodes");
        assert_eq!(decoded, summary);
    }
}
