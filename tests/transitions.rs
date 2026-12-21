//! The two functions of the update's record, walked with no stack, and the events of one task.
//!
//! Group 1, the walk: from an accepted request it delivers, at every record it reaches and at
//! every moment an engine can deliver it, each event that what the record keeps open lets reach
//! the update: an answer in the owner's, the successor's or a stranger's name, either end of each
//! open activity, and each open timer at or behind its due moment. Beside each record it keeps
//! [`Rules`], what the first increment's rules make of the events so far, read from the events
//! alone and never from the two functions, and it holds the rules behind every delivery. Each
//! other event leaves the record equal. An answer that does not count leaves the fields the two
//! functions act on equal, which the walk reads as the record's read-out with no `answers`, and
//! adds one entry to `answers`, `refused` with its reason. Behind every delivery the read-out's
//! `state`, `open`, `target_revision`, `result` and each action's evidence and revision are what
//! the rules give. Rejects a transition that takes any answer, one that sets the request's
//! deadline again at the handoff, a function of what is open with no deadline over the
//! verification, a holder that stays the owner's behind the handoff, and a read-out that states
//! a result ahead of its file or drops what a failed end brought.
//!
//! Group 1 also holds the read-in and the safe pause at every record the walk reaches: the
//! read-in of its read-out reads out equal byte for byte, keeps open what the record kept open
//! and holds the same counted answer, result and reply, and [`record::safe_pause`] passes it
//! exactly where the rule read from the read-out's own JSON does, where `open` holds timers and
//! the answer alone and no `outcome` reads `open`. This relation is between two outputs of the
//! code under test. Rejects a read-in that drops an entry or takes a derived field on trust,
//! and a predicate that passes a closed duty with an entry that reads `open`.
//!
//! Group 2, one task's events: the owner's answer in the task of the duty's timer counts for
//! nothing, and a stage's end in the task of the request's timer fails that stage. Rejects an
//! answer taken ahead of a due handoff and an end counted in the deadline's task.

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use factory_runtime::update::record::{self, Deadline, Ended, Event, Open, Reading, Record};
use factory_runtime::update::{rfc3339, Request, RequestFile, Stage};
use serde_json::{json, Value};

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

/// The moments an event can reach the update at: the acceptance, the two due moments and the
/// last nanosecond ahead of each. Every rule turns on which side of a due moment a task stands.
fn moments() -> [SystemTime; 5] {
    let (duty, deadline) = (at(DUTY_SECONDS), at(DEADLINE_SECONDS));
    let last = Duration::from_nanos(1);
    [at(0), duty - last, duty, deadline - last, deadline]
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

/// What an action entry of the read-out holds of its end: its outcome, its evidence and, on a
/// verification, the revision.
type Act = (&'static str, Option<PathBuf>, Option<String>);

/// The entry of an action that is open.
const OPENED: Act = ("open", None, None);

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

fn answers_of(out: &Value) -> Vec<Value> {
    out["answers"].as_array().cloned().unwrap_or_default()
}

/// The walk's request, read by the one reader from a made-up file.
fn request() -> Request {
    let text = format!(
        r#"{{"version": 0, "id": "walk-1", "target": "dashboard", "change": "Add a row",
        "owner": "{OWNER}", "successor": "{SUCCESSOR}", "duty_deadline_seconds": {DUTY_SECONDS},
        "deadline_seconds": {DEADLINE_SECONDS}, "result": "result.json"}}"#
    );
    let carried = serde_json::json!({ "path": "/updates/request.json", "text": text });
    let file: RequestFile = serde_json::from_value(carried).expect("the carried form decodes");
    Request::parse(file).expect("the walk's request reads")
}

fn accepted() -> Record {
    Record::accept(request(), at(0))
}

fn answer(name: &str) -> Event {
    Event::Answer(name.to_owned())
}

fn laid(name: &str, ok: bool) -> Event {
    Event::Laid {
        name: name.to_owned(),
        ok,
    }
}

/// The ends an engine can deliver for `action`; an awaited answer has none of its own.
fn ends_of(action: &Open) -> Vec<Event> {
    match action {
        Open::Timer { deadline, .. } => vec![Event::Due(*deadline)],
        Open::Lay(name) => vec![laid(name, true), laid(name, false)],
        Open::Apply => vec![
            Event::Applied(Ok(application())),
            Event::Applied(Err(Some(application()))),
            Event::Applied(Err(None)),
        ],
        Open::Verify => vec![
            Event::Verified(Ok(reading("passed"))),
            Event::Verified(Err(Some(reading("failed")))),
            Event::Verified(Err(None)),
        ],
        Open::Reply { .. } => [true, false].map(|ok| Event::Replied { ok }).to_vec(),
        Open::Answer => Vec::new(),
    }
}

fn answers() -> Vec<Event> {
    [OWNER, SUCCESSOR, STRANGER].map(answer).to_vec()
}

/// Every event of the walk: the answers and the ends of every action a record can name.
fn alphabet() -> Vec<Event> {
    let reply = Open::Reply {
        answered_by: None,
        ended: Err((Stage::Assignment, None)),
    };
    let lay = |name: &str| Open::Lay(name.to_owned());
    let actions = [
        timer(Deadline::Duty),
        timer(Deadline::Request),
        lay(OWNER),
        lay(SUCCESSOR),
    ];
    let actions = actions
        .into_iter()
        .chain([Open::Apply, Open::Verify, reply]);
    answers()
        .into_iter()
        .chain(actions.flat_map(|action| ends_of(&action)))
        .collect()
}

/// Each event that `record` lets an engine deliver at the walk's moment `now` or behind it, with
/// the moment of its task: an answer at any moment, either end of each open activity, and each
/// open timer at its due moment or behind it.
fn deliveries_of(record: &Record, now: SystemTime) -> Vec<(Event, SystemTime)> {
    let from = |start: SystemTime| moments().into_iter().filter(move |t| *t >= start);
    let mut delivered: Vec<(Event, SystemTime)> = Vec::new();
    for event in answers() {
        delivered.extend(from(now).map(|t| (event.clone(), t)));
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
    delivered
}

/// What the first increment's rules make of the events so far, read from the events alone.
#[derive(Clone, Debug, Default, PartialEq)]
struct Rules {
    /// The duty's timer reached the assignment ahead of a counted answer.
    handed: bool,
    /// The instruction of the present turn stands.
    laid: bool,
    /// The first answer in the holder's name at its task's time.
    counted: Option<String>,
    /// The application passed.
    applied: bool,
    /// The result, once a stage failed, the request's timer fired over a stage, or the
    /// verification ended.
    ended: Option<Ended>,
    /// Each stage that ended, with the moment of its task.
    ends: Vec<(Stage, SystemTime)>,
    /// How the reply ended: whether the result is written.
    replied: Option<bool>,
    /// Whose instructions stand, in the order of their layings' ends.
    stood: Vec<&'static str>,
    /// What each action entry holds of its end, the application's and then the verification's:
    /// `open` from the task that opens its stage, then what its end brought.
    acts: Vec<Act>,
}

impl Rules {
    /// The stage the rules hold open.
    fn stage(&self) -> Option<Stage> {
        match (&self.ended, &self.counted, self.applied) {
            (Some(_), _, _) => None,
            (None, None, _) => Some(Stage::Assignment),
            (None, Some(_), false) => Some(Stage::Application),
            (None, Some(_), true) => Some(Stage::Verification),
        }
    }

    /// The duty's holder at `t`: the owner ahead of the duty's deadline, the successor from then.
    fn holder(t: SystemTime) -> &'static str {
        if t < at(DUTY_SECONDS) {
            OWNER
        } else {
            SUCCESSOR
        }
    }

    /// Whose instruction is the one to lay: the owner's, and behind the handoff the successor's.
    fn turn(&self) -> &'static str {
        if self.handed {
            SUCCESSOR
        } else {
            OWNER
        }
    }

    /// Who holds the duty: the owner, and the successor behind the handoff or behind the
    /// successor's answer that counted.
    fn holds(&self) -> &'static str {
        if self.counted.as_deref() == Some(SUCCESSOR) {
            SUCCESSOR
        } else {
            self.turn()
        }
    }

    /// Whether an answer in `name` at `t` counts.
    fn counts(&self, name: &str, t: SystemTime) -> bool {
        self.stage() == Some(Stage::Assignment) && name == Rules::holder(t)
    }

    /// Reads one event that reached the update in a task at `t`.
    fn read(&mut self, event: &Event, t: SystemTime) {
        let Some(stage) = self.stage() else {
            if let (None, Event::Replied { ok }) = (self.replied, event) {
                self.replied = Some(*ok);
            }
            return;
        };
        let fail = |evidence| Some(Err((stage, evidence)));
        match event {
            Event::Due(Deadline::Request) => self.ended = fail(None),
            Event::Answer(name) if self.counts(name, t) => {
                self.counted = Some(name.clone());
                self.acts.push(OPENED);
            }
            Event::Laid { name, ok } if stage == Stage::Assignment => {
                if name == self.turn() && !self.laid {
                    self.laid = *ok;
                    self.ended = if *ok { None } else { fail(None) };
                    if *ok {
                        let turn = self.turn();
                        self.stood.push(turn);
                    }
                }
            }
            Event::Due(Deadline::Duty) if stage == Stage::Assignment && !self.handed => {
                (self.handed, self.laid) = (true, false);
            }
            Event::Applied(ended) if stage == Stage::Application => {
                self.applied = ended.is_ok();
                self.ended = if ended.is_ok() { None } else { fail(None) };
                let evidence = ended.clone().map_or_else(|evidence| evidence, Some);
                let outcome = if ended.is_ok() { "completed" } else { "failed" };
                self.acts = vec![(outcome, evidence, None)];
                self.acts.extend(ended.is_ok().then_some(OPENED));
            }
            Event::Verified(ended) if stage == Stage::Verification => {
                let outcome = if ended.is_ok() { "completed" } else { "failed" };
                let read = ended.clone().map_or_else(|read| read, Some);
                let (evidence, revision) = read.map(|r| (r.evidence, r.revision)).unzip();
                self.acts[1] = (outcome, evidence, revision.flatten());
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

/// A measure that every event that changes a record must raise: the stage, then the handoff,
/// then the laying.
fn rank(record: &Record) -> (u8, bool, bool) {
    let open = record::open(record);
    let phase = match (record.stage(), record.replied()) {
        (Some(Stage::Assignment), _) => 0,
        (Some(Stage::Application), _) => 1,
        (Some(Stage::Verification), _) => 2,
        (None, None) => 3,
        (None, Some(_)) => 4,
    };
    let handed = phase == 0 && !open.contains(&timer(Deadline::Duty));
    let laid = phase == 0 && !open.iter().any(|action| matches!(action, Open::Lay(_)));
    (phase, handed, laid)
}

/// Holds the rules of group 1 over one delivery: `before`, with the rules `was` up to it, took
/// `event` in a task at `t` and gave `after`, with the rules `rules` up to it; each record comes
/// with its read-out.
fn hold(
    (before, out_before): (&Record, &Value),
    was: &Rules,
    (event, t): (&Event, SystemTime),
    (after, out_after): (&Record, &Value),
    rules: &Rules,
) -> Result<(), &'static str> {
    let open = record::open(after);
    let opens = |action: &Open| open.contains(action);
    let changed = acting(out_before) != acting(out_after);
    if let Event::Answer(name) = event {
        let counts = was.counts(name, t);
        if !counts && changed {
            return Err("P8: an answer that is not the holder's first changed more than answers");
        }
        let (kept, read) = (answers_of(out_before), answers_of(out_after));
        let last = read
            .last()
            .filter(|_| read.len() == kept.len() + 1 && read.starts_with(&kept));
        let verdict = if counts { "counted" } else { "refused" };
        // Why the rules refuse it: the result is fixed, the duty is the holder's of the task's
        // time, or an answer counted.
        let reason = match was.stage() {
            _ if counts => Value::Null,
            None => json!("the duty is closed"),
            Some(Stage::Assignment) => json!(format!("the duty is {}'s", Rules::holder(t))),
            Some(_) => json!("an answer counted already"),
        };
        if !last.is_some_and(|last| {
            last["name"] == *name && last["verdict"] == verdict && last["reason"] == reason
        }) {
            return Err("an answer did not add its one entry, with its verdict, to the answers");
        }
    }
    if out_after["holder"] != rules.holds() {
        return Err("the record's holder is not the one the rules give");
    }
    read_out_holds(out_after, &open, rules)?;
    let list = |field: &str, key: &str| -> Vec<Value> {
        let entries = out_after[field].as_array().cloned().unwrap_or_default();
        entries.iter().map(|entry| entry[key].clone()).collect()
    };
    let outcomes: Vec<&str> = rules.acts.iter().map(|act| act.0).collect();
    if list("instructions", "to") != rules.stood || list("actions", "outcome") != outcomes {
        return Err("the instructions or the actions' outcomes are not the ones the rules give");
    }
    if list("actions", "kind") != ["apply", "verify"][..rules.acts.len()] {
        return Err("the actions are not an application and then a verification");
    }
    if *event == Event::Due(Deadline::Duty) && was.stage() == Some(Stage::Assignment) {
        let lay = Open::Lay(SUCCESSOR.to_owned());
        if !was.handed && !(opens(&lay) && !opens(&timer(Deadline::Duty))) {
            return Err("P7: the duty's deadline did not hand the instruction to the successor");
        }
    }
    if changed && rank(after) <= rank(before) {
        return Err("an event moved the update backwards");
    }
    let ended = |open: &[Open]| open.iter().any(|action| ends_of(action).contains(event));
    if ended(&record::open(before)) && ended(&open) {
        return Err("the end of an action left the action open");
    }
    if after.answered_by() != rules.counted.as_deref() {
        return Err("P8: the answer that counted is not the holder's first");
    }
    if after.accepted_at() != at(0) || after.request() != before.request() {
        return Err("P9: an event moved the acceptance or the request");
    }
    for action in &open {
        if let Open::Timer { deadline, .. } = action {
            if *action != timer(*deadline) {
                return Err("P9: an event moved a due moment");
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
    if after.stage() != rules.stage() || after.stage().is_some() != opens(&timer(Deadline::Request))
    {
        return Err("P9: a stage is open where the request's deadline does not stand over it");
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
    let lay = place(&Open::Lay(rules.turn().to_owned()));
    if rules.stage().is_some() && place(&timer(Deadline::Request)) != Some(0)
        || place(&timer(Deadline::Duty))
            .zip(lay)
            .is_some_and(|(duty, lay)| duty > lay)
    {
        return Err("the request's timer is not named first, or the laying ahead of the duty's");
    }
    if opens(&Open::Answer) != (rules.stage() == Some(Stage::Assignment)) {
        return Err("P8: an answer is awaited outside the assignment, or none in it");
    }
    match rules.stage() {
        Some(Stage::Assignment) => {
            if lay.is_some() == rules.laid {
                return Err("P7: the turn's instruction is open while it stands, or not while not");
            }
            if opens(&timer(Deadline::Duty)) == rules.handed {
                return Err("P7: the duty's timer is open exactly while the owner's turn is not");
            }
        }
        Some(Stage::Application) if !opens(&Open::Apply) => {
            return Err("P6: an answer counted and no application is open");
        }
        Some(Stage::Verification) if !opens(&Open::Verify) => {
            return Err("P6: the application passed and no verification is open");
        }
        _ => {}
    }
    if opens(&Open::Apply) && rules.counted.is_none() || opens(&Open::Verify) && !rules.applied {
        return Err("P8: a stage is open with no answer that counted or no passed application");
    }
    Ok(())
}

/// The read-in and the safe pause at `record`, whose read-out is `out`.
fn read_in_holds(record: &Record, out: &Value) -> Result<(), String> {
    let text = record.read_out();
    let read = Record::read_in(&text).map_err(|e| format!("P1: a read-out was refused: {e}"))?;
    if read.read_out() != text || record::open(&read) != record::open(record) {
        return Err("P1: the record read in reads out or keeps open otherwise".to_owned());
    }
    let derived = |r: &Record| {
        (
            r.answered_by().map(str::to_owned),
            r.result().cloned(),
            r.replied(),
        )
    };
    if derived(&read) != derived(record) {
        return Err("P1: the record read in counts another answer, result or reply".to_owned());
    }
    let kinds = out["open"].as_array().cloned().unwrap_or_default();
    let waits = kinds
        .iter()
        .all(|item| item["kind"] == "timer" || item["kind"] == "answer");
    let actions = out["actions"].as_array().cloned().unwrap_or_default();
    let paused = waits && actions.iter().all(|action| action["outcome"] != "open");
    if record::safe_pause(record).is_ok() != paused {
        return Err("D4: the safe pause is not the one the read-out's JSON gives".to_owned());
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
    let state = if rules.stage().is_some() {
        "held"
    } else {
        "closed"
    };
    if out["state"] != state {
        return Err("the state is not held while a stage is open and closed from then on");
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
            Open::Lay(name) => {
                let file = format!("/updates/assignments/{name}/walk-1.md");
                json!({ "kind": "lay", "name": name, "evidence": file })
            }
            Open::Answer => json!({ "kind": "answer", "name": rules.holds() }),
            Open::Apply => json!({ "kind": "apply", "evidence": "/updates/runs/walk-1/apply" }),
            Open::Verify => json!({ "kind": "verify", "evidence": "/updates/runs/walk-1/verify" }),
            Open::Reply { .. } => json!({ "kind": "reply", "evidence": "/updates/result.json" }),
        })
        .collect();
    if out.get("open").cloned().unwrap_or_else(|| json!([])) != Value::Array(named) {
        return Err("open is not what the second function names, with the file each writes");
    }
    let entries = out["actions"].as_array().cloned().unwrap_or_default();
    let ended = |act: &Act| json!([act.1, act.2]);
    if !entries
        .iter()
        .map(|entry| json!([entry["evidence"], entry["revision"]]))
        .eq(rules.acts.iter().map(ended))
    {
        return Err("an action's evidence or revision is not the one its end brought");
    }
    let revision = rules.acts.get(1).and_then(|act| act.2.as_deref());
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

/// What a walk that held every rule covered: its nodes, its deliveries, the nodes at a safe pause
/// and each result it fixed.
struct Report {
    nodes: usize,
    deliveries: usize,
    paused: usize,
    results: Vec<Ended>,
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
    let mut nodes: Vec<Node> = vec![(accepted(), at(0), Rules::default(), None)];
    // Each node's key: its read-out with no answers, its moment and its rules.
    let key =
        |out: &Value, t: SystemTime, rules: &Rules| format!("{:?} {t:?} {rules:?}", acting(out));
    let mut seen = HashSet::from([key(&read_out(&nodes[0].0), at(0), &nodes[0].2)]);
    let (mut deliveries, mut next) = (0, 0);
    while next < nodes.len() {
        let (record, now, was, _) = nodes[next].clone();
        let out = read_out(&record);
        read_in_holds(&record, &out).map_err(|rule| trace(&nodes, next, rule))?;
        let delivered = deliveries_of(&record, now);
        for event in alphabet() {
            let after = record::transition(record.clone(), &event, now);
            if !delivered.iter().any(|(known, _)| *known == event) && after != record {
                let broken = "an event the record does not wait for changed it".to_owned();
                return Err(trace(&nodes, next, format!("{broken}: {event:?}")));
            }
        }
        for (event, t) in delivered {
            deliveries += 1;
            let after = record::transition(record.clone(), &event, t);
            let mut rules = was.clone();
            rules.read(&event, t);
            let out_after = read_out(&after);
            let delivery = (&event, t);
            if let Err(rule) = hold(
                (&record, &out),
                &was,
                delivery,
                (&after, &out_after),
                &rules,
            ) {
                let behind = t.duration_since(at(0)).unwrap_or_default();
                let last = format!("{event:?} at {behind:?}: {rule}");
                return Err(trace(&nodes, next, last));
            }
            if seen.insert(key(&out_after, t, &rules)) {
                nodes.push((after, t, rules, Some((next, event, t))));
            }
        }
        next += 1;
    }
    let mut results: Vec<Ended> = Vec::new();
    for (record, ..) in &nodes {
        if let Some(ended) = record.result().filter(|ended| !results.contains(ended)) {
            results.push(ended.clone());
        }
    }
    let paused = nodes
        .iter()
        .filter(|(record, ..)| record::safe_pause(record).is_ok())
        .count();
    Ok(Report {
        nodes: nodes.len(),
        deliveries,
        paused,
        results,
    })
}

/// Group 1: every order of deliveries holds the rules, and the walk reaches each end the rules
/// name, so no rule holds for want of a record that reaches it.
#[test]
fn every_order_of_events_holds_the_rules() {
    let report = walk().unwrap_or_else(|broken| panic!("{broken}"));
    eprintln!(
        "the walk: {} nodes, {} deliveries, {} nodes at a safe pause",
        report.nodes, report.deliveries, report.paused
    );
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
    assert!(report.paused > 0, "the walk reaches a safe pause");
}

/// Group 2: the owner's answer in the task of the duty's timer counts for nothing, and the
/// successor's in that task counts; the failed end of the owner's laying in that task fails the
/// assignment. Rejects an answer taken ahead of a due handoff, and a handoff taken ahead of the
/// laying's end.
#[test]
fn the_owners_answer_in_the_task_of_the_duty_timer_counts_for_nothing() {
    let task = |events| record::task(accepted(), events, at(DUTY_SECONDS));
    let owner = task(vec![answer(OWNER), Event::Due(Deadline::Duty)]);
    assert_eq!(owner.answered_by(), None);
    assert_eq!(owner.stage(), Some(Stage::Assignment));
    assert!(record::open(&owner).contains(&Open::Lay(SUCCESSOR.to_owned())));
    let successor = task(vec![Event::Due(Deadline::Duty), answer(SUCCESSOR)]);
    assert_eq!(successor.answered_by(), Some(SUCCESSOR));
    assert!(record::open(&successor).contains(&Open::Apply));
    let unlaid = task(vec![Event::Due(Deadline::Duty), laid(OWNER, false)]);
    assert_eq!(unlaid.result(), Some(&Err((Stage::Assignment, None))));
}

/// Group 2: a stage's end, or the holder's answer, in the task of the request's timer fails the
/// stage that was open; an answer comes ahead of the end of its instruction's laying that
/// failed and behind one that stands, which the record then lists also in the task of the
/// request's timer, and each answer of one task is read. Rejects an end counted in the
/// deadline's task, a task that reads the first or the last of its answers alone, and a laying
/// that stands dropped from `instructions` behind the answer of its task (panel finding C15).
#[test]
fn a_stages_end_in_the_task_of_the_request_timer_fails_that_stage() {
    let due = Event::Due(Deadline::Request);
    let task = |record, end| record::task(record, vec![end, due.clone()], at(DEADLINE_SECONDS));
    let failed = |stage| Some(Err((stage, None)));

    let assigned = task(accepted(), answer(SUCCESSOR));
    assert_eq!(assigned.result().cloned(), failed(Stage::Assignment));
    assert_eq!(assigned.answered_by(), None);
    let applying = record::transition(accepted(), &answer(OWNER), at(0));
    let applied = task(applying.clone(), Event::Applied(Ok(application())));
    assert_eq!(applied.result().cloned(), failed(Stage::Application));
    let verifying = record::transition(applying, &Event::Applied(Ok(application())), at(0));
    let verified = task(verifying, Event::Verified(Ok(reading("passed"))));
    assert_eq!(verified.result().cloned(), failed(Stage::Verification));

    let answered = record::task(accepted(), vec![laid(OWNER, false), answer(OWNER)], at(0));
    assert_eq!(answered.answered_by(), Some(OWNER));
    assert_eq!(answered.result(), None);
    let answers = vec![answer(STRANGER), answer(OWNER), answer(SUCCESSOR)];
    assert_eq!(
        record::task(accepted(), answers, at(0)).answered_by(),
        Some(OWNER)
    );
    let stood = record::task(accepted(), vec![answer(OWNER), laid(OWNER, true)], at(0));
    assert_eq!(stood.answered_by(), Some(OWNER));
    let out = read_out(&stood);
    assert_eq!(out["instructions"][0]["to"], OWNER);
    assert_eq!(out["actions"][0]["holder"], OWNER);
    let late = task(accepted(), laid(OWNER, true));
    assert_eq!(late.result().cloned(), failed(Stage::Assignment));
    assert_eq!(read_out(&late)["instructions"][0]["to"], OWNER);
}
