//! The two functions of the update's record, walked with no stack, and the events of one task.
//!
//! Group 1, the walk: from an accepted request it delivers, at every record it reaches and at
//! every moment an engine can deliver it, each event that what the record keeps open lets reach
//! the update: an answer in the owner's, the successor's or a stranger's name that names no
//! version or one of the first three, an answer in nobody's name, a transfer to each of the three
//! that expects version 1 or 2 (one taken transfer a walk), a cancel request, each end of each
//! open action, an
//! install's and an application's by the runner's three reports or with no report, a read's
//! with the change present, absent or neither, and each open timer at or behind its due moment.
//! Ends that leave the target uncertain and the record waiting for another action of its own, a
//! failed or unreported install or application and a read that states no presence, are the
//! close's alone in this walk; a second walk delivers every end from the counted answer but a
//! read's that state no presence and carry a report, with no message, at 10 and 15 seconds, ahead
//! of the request's deadline and at it, so the counted attempts run out; two walks more deliver
//! those ends from a transfer over the owner's open application, where they reach the install of
//! a version, and from the successor's counted answer under version 2; and one more walks from a
//! task at the request's deadline that fixed the result with the owner's laying still out. Beside
//! each record it keeps [`Rules`], what the parent specification's D2 to D6 make of the events so
//! far, read from the events alone and never from the two functions, and it holds the rules
//! behind every delivery. Each other event leaves the record equal. An answer that does not count
//! leaves the fields the two functions act on equal, which the walk reads as the record's
//! read-out with no `answers`, and adds one entry to `answers`, `refused` with its reason; a
//! refused transfer leaves the whole read-out equal. Behind every delivery the read-out's `state`,
//! `open`, `target_revision`, `result` and each action's reason, evidence and revision are what
//! the rules give, each action's start and end are the moment of the task that made them, and
//! its actions hold E1, an application behind one of failed or unknown end only behind
//! a read that found the change absent, and E2, a close that installs its version ahead of its
//! read, and a result over an application of unknown end with no read behind it only behind a
//! close. Behind a message that ends the duty at the request's deadline, a cancel request of the
//! same task leaves the record equal. Rejects a handoff that raises no version, a judgement of an answer by name alone, a
//! transfer taken with no compare, a transition that takes any answer, one that sets the
//! request's deadline again at a handoff or a transfer, a stage left open at or behind the
//! request's deadline, a holder that stays the owner's behind the handoff, a read-out that states
//! a result ahead of its file or drops what a failed end brought, an instruction, an answer or an
//! action under a version whose install has not returned, a late end of an action left open that
//! counts, a retry with no read, a reply with no install, a laying's end, laid or failed with its
//! reason, left out of `instructions`, a laying that the deadline bounding its tries overtook
//! with no end in that task left unlisted (issue 154), and of issue 135's wait an attempt
//! opened at once behind a failed one, a wait kept across a transfer, and one opened as an action.
//! At every delivery, ahead of the
//! rules, the model of the two transitions (`transitions/model.rs`) judges the step by the
//! read-outs ahead of it and behind it, and the walk of every order of events fails where the
//! model counts one of its states or kinds of step 0 times. At every record it reaches each
//! walk also holds W1 of the specification of scaling: an open record has the one work state and
//! the `may_move` that the rules give from the stage, whether the present instruction stands,
//! whether a task read the duty's deadline and whether an install, an application or a read is
//! open, the present version's install open, returned or spent among them and a close's install
//! and read as well; a closed one has none and may not move, and a closing one that keeps nothing
//! open is refused, since its word waits for the lead. The first walk counts the open records of
//! each word, those that may move and those that may not, each count failing at 0. Rejects a
//! duty counted under no word or a word other than the rules', a closed duty with a word, an
//! install or a close's read read as no action on the target, and `may_move` behind a read
//! deadline, over an open application, while the duty is `moving` or while it is `closing`.
//!
//! Group 1 also holds the read-in and the safe pause at every node of each walk, and in a walk
//! with no message at each record that merges into a node as well: the
//! read-in of its read-out reads out equal byte for byte, keeps open what the record kept open
//! and holds the same holder, version and due handoff, and the same counted answer, result and
//! reply, and [`record::safe_pause`] passes it exactly where the rule read from the read-out's
//! own JSON does, where `open` holds the deadlines' timers and the answer alone, no timer of a
//! next attempt, no `outcome` reads `open`, and, while the duty is open, no entry of unknown end
//! owes a read or a fence.
//! This relation is between two outputs of the code under test. Rejects a read-in that drops an
//! entry or takes a derived field on trust, one that refuses a record a transfer or a handoff
//! made, a predicate that passes a closed duty with an entry that reads `open`, and one that
//! refuses a closed duty for an earlier attempt of unknown end. Group 3
//! holds the same relation at each record of its course, the unassigned and the resolved ones.
//!
//! Group 2, one task's events: the deadlines first by the task's time, then the answers, the
//! transfers, and last the ends. Rejects an answer taken ahead of a due handoff, an end counted
//! in a task at or behind the request's deadline, a transfer read ahead of an answer of its task,
//! and an end read ahead of a transfer. Beside them, the ends of the effect that no stack case
//! forces, each as a course of its own; and a cancel request over each state, and in one task with
//! an answer, a due handoff or a message that ends the duty at the request's deadline; and one over
//! each state of a duty that a resume took up.
//!
//! Group 3, a request with no pair (the parent's D8): the duty is unassigned until the
//! resolution of its address returns. Rejects an answer counted while the duty is unassigned,
//! and an unresolved address that waits for a deadline.
//!
//! Group 4, the summary a duty tells the allocation: each field as written by hand from the
//! case's request and events, and one JSON object of the summary's table alone.
//!
//! Group 5, in `transitions/model.rs`: the model's own steps, on read-outs written by hand.
//!
//! Group 6, the bounds (issue 71): the due moment at which the tries of each action that a record
//! keeps open end. Rejects a laying bound by its holder's name where the handoff that is due
//! decides, and a bound on the reply. The walk holds beside its rules that no record a task
//! leaves keeps an action open at or behind that moment, where the driver would start nothing.
//! Beside it, what a laying's input takes of the record at the task that opens it (issue 156).
//!
//! Group 7, the walk across a resume: from every safe pause of the first walk whose duty is open,
//! what a resume's record keeps, raises, names open and ends with, each held to the note's D8 read
//! from the pause's own read-out.
//!
//! Group 8, the kept verdicts (issue 326): what the read-in makes of each read-out of the walk of
//! every order of events and of one edit of each, and of the read-outs of seeded courses and of
//! their edits, held to `transitions/read_in_verdicts`. The read-in made it ahead of its change to
//! one pass over a record's entries, but for ten seeded lines, which issue 355 wrote again. Beside
//! it, texts edited by hand, each refused by one rule, and what a record read in gives a later task.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::collections::HashSet;
use std::fs::File;
use std::hash::{Hash, Hasher};
use std::io::{Cursor, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::OnceLock;
use std::thread;
use std::time::Instant;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use factory_runtime::checkpoint;
use factory_runtime::update::parse_rfc3339;
use factory_runtime::update::record::{
    self, Acted, Deadline, Ended, Event, Laying, Open, Read, Reading, Record, Stated, Summary,
    WorkState, ATTEMPTS,
};
use factory_runtime::update::{rfc3339, Holding, Request, RequestFile, Stage, Terms};
use serde_json::{json, Map, Value};

#[path = "transitions/model.rs"]
mod model;

const OWNER: &str = "ada";
const SUCCESSOR: &str = "lin";
/// A name that is neither the owner's nor the successor's.
const STRANGER: &str = "noor";
/// The request's deadlines, in seconds from its acceptance.
const DUTY_SECONDS: u64 = 20;
const DEADLINE_SECONDS: u64 = 120;
/// Why the engine ended an attempt with no report, as the walk delivers it.
const LOST: &str = "it missed its heartbeat";
/// Why an entry that was open ends `unknown` with no end of its own, as the read-out states it:
/// the duty moved to a further version at a transfer or the handoff, or it ended, in a close or
/// at a fixed result.
const MOVED: &str = "the duty moved while it was open";
const ENDED: &str = "the duty ended while it was open";

/// The moment `seconds` behind the walk's acceptance, which stands off a whole second, as an
/// engine records a start.
fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::new(1_000_000 + seconds, 250_000_000)
}

/// The last nanosecond ahead of the moment `seconds` behind the walk's acceptance.
fn ahead(seconds: u64) -> SystemTime {
    at(seconds) - Duration::from_nanos(1)
}

/// The moments an event can reach the update at: the two due moments and the last nanosecond
/// ahead of each. Every rule turns on which side of a due moment a task stands, and the
/// acceptance's own moment stands on the side of the last nanosecond ahead of the duty's.
fn moments() -> Vec<SystemTime> {
    vec![
        ahead(DUTY_SECONDS),
        at(DUTY_SECONDS),
        ahead(DEADLINE_SECONDS),
        at(DEADLINE_SECONDS),
    ]
}

/// The evidence of a read whose evidence is `name`.
fn evidence(name: &str) -> PathBuf {
    PathBuf::from(format!("/updates/runs/walk-1/verify/{name}/evidence.md"))
}

/// What the verifier's evidence of `name` states, with `found` its finding where it states one.
fn reading(name: &str, found: Option<&str>) -> Reading {
    Reading {
        evidence: evidence(name),
        revision: Some(format!("revision-{name}")),
        found: found.map(str::to_owned),
    }
}

/// The ends of a read the walk delivers: passed with the change present, passed with no
/// finding, failed with the change absent, failed with no evidence, and no report.
fn reads() -> [Read; 5] {
    [
        Read::Passed(reading("present", Some("present"))),
        Read::Passed(reading("passed", None)),
        Read::Failed(Some(reading("absent", Some("absent")))),
        Read::Failed(None),
        Read::Unknown(LOST.to_owned()),
    ]
}

/// The evidence a passed application returns.
fn application() -> PathBuf {
    PathBuf::from("/updates/runs/walk-1/apply/attempt-1/evidence.md")
}

/// The ends of an install or an application the walk delivers: the runner's reports, a failure
/// with or with no evidence among them, and no report.
fn acts() -> [Acted; 5] {
    [
        Acted::Completed(application()),
        Acted::Refused(Some(application())),
        Acted::Failed(Some(application())),
        Acted::Failed(None),
        Acted::Unknown(LOST.to_owned()),
    ]
}
/// `path` as the entry `number` brings it: a file of that entry's own.
fn numbered(path: &Path, number: usize) -> PathBuf {
    let file = path.file_name().expect("a file");
    path.with_file_name(format!("attempt-{number}")).join(file)
}

/// The path that [`numbered`] made of, with no entry's number.
fn unnumbered(path: &Path) -> PathBuf {
    let file = path.file_name().expect("a file");
    let entry = path.parent().expect("an entry's directory");
    entry.with_file_name(file)
}

/// The end `ended` as the install or the application of the entry `number` brings it: with
/// evidence of that entry's own, so one entry's end cannot pass for another's.
fn own_act(ended: Acted, number: usize) -> Acted {
    match ended {
        Acted::Completed(path) => Acted::Completed(numbered(&path, number)),
        Acted::Refused(Some(path)) => Acted::Refused(Some(numbered(&path, number))),
        Acted::Failed(Some(path)) => Acted::Failed(Some(numbered(&path, number))),
        other => other,
    }
}

/// The end `ended` as the read of the entry `number` brings it: with evidence and a revision
/// of that entry's own.
fn own_read(ended: Read, number: usize) -> Read {
    let own = |read: Reading| Reading {
        evidence: numbered(&read.evidence, number),
        revision: read.revision.map(|revision| format!("{revision}-{number}")),
        found: read.found,
    };
    match ended {
        Read::Passed(read) => Read::Passed(own(read)),
        Read::Failed(Some(read)) => Read::Failed(Some(own(read))),
        other => other,
    }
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

/// The fields of `fields` that a node's key holds: each but `answers` at the top, every moment of
/// a past event, the fields `at`, `started_at` and `ended_at`, and the `reason` of a failed entry
/// of `instructions`, whose entries name no `kind` as those of `actions` and `open` do. No
/// transition reads that text, and [`hold`] compares it at each delivery, ahead of the key.
fn kept(fields: &Map<String, Value>, top: bool) -> impl Iterator<Item = (&String, &Value)> {
    let past = ["at", "started_at", "ended_at"];
    let listed = !fields.contains_key("kind");
    let kept = move |name: &str| {
        !(top && name == "answers" || listed && name == "reason" || past.contains(&name))
    };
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
    Record::accept(request(), at(0)).expect("the acceptance reads")
}

/// An answer in `name` that names `authority` where given.
fn answer_as(name: &str, authority: Option<u64>) -> Event {
    Event::Answer {
        name: Ok(name.to_owned()),
        authority,
    }
}

/// Why an input that is no answer of the present form is in nobody's name.
const NO_ANSWER: &str =
    "the answer is no object with a string name and an optional whole-number authority";

/// An answer in nobody's name, for `reason`.
fn nobody(reason: &str) -> Event {
    Event::Answer {
        name: Err(reason.to_owned()),
        authority: None,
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

/// The reason of a laying of the walk that fails for good.
const REFUSED: &str = "the instruction's directory refused its name";
/// The last error of a laying of the walk whose tries the engine ended at their bound.
const OUTLASTED: &str = "the instruction's directory refused its name to the bound";
/// The reason of a resolution that found no holder.
const NO_HOLDER: &str = "the holders file names no holder of the address";

/// The end of the laying of `name`'s instruction under `version`: its file laid where `ok`, else
/// none for good, with [`REFUSED`].
fn laid(name: &str, version: u64, ok: bool) -> Event {
    let ended = match ok {
        true => Laying::Laid,
        false => Laying::Failed(REFUSED.to_owned()),
    };
    Event::Laid {
        name: name.to_owned(),
        version,
        ended,
    }
}

/// Each end of the laying of `name`'s instruction under `version`: laid, failed for good, and
/// ended by the engine at its bound, with [`OUTLASTED`].
fn layings(name: &str, version: u64) -> [Event; 3] {
    let outlasted = Event::Laid {
        name: name.to_owned(),
        version,
        ended: Laying::Outlasted(OUTLASTED.to_owned()),
    };
    [
        laid(name, version, true),
        laid(name, version, false),
        outlasted,
    ]
}

/// The ends an engine can deliver for `action`, an install's, an application's and a read's
/// each with what that entry alone brings; an awaited answer has none of its own.
fn ends_of(action: &Open) -> Vec<Event> {
    match action {
        Open::Timer { deadline, .. } => vec![Event::Due(*deadline)],
        Open::Lay { name, version } => layings(name, *version).to_vec(),
        Open::Install { number, .. } => acts()
            .map(|ended| Event::Installed {
                number: *number,
                ended: own_act(ended, *number),
            })
            .to_vec(),
        Open::Apply { number, .. } => acts()
            .map(|ended| Event::Applied {
                number: *number,
                ended: own_act(ended, *number),
            })
            .to_vec(),
        Open::Verify { number, .. } => reads()
            .map(|ended| Event::Verified {
                number: *number,
                ended: own_read(ended, *number),
            })
            .to_vec(),
        Open::Reply { .. } => [true, false].map(|ok| Event::Replied { ok }).to_vec(),
        Open::Answer => Vec::new(),
        Open::Resolve => {
            let holding = Holding {
                owner: STRANGER.to_owned(),
                successor: SUCCESSOR.to_owned(),
            };
            vec![
                Event::Resolved(Ok(holding)),
                Event::Resolved(Err(NO_HOLDER.to_owned())),
            ]
        }
    }
}

/// Whether `event` is an end that leaves the target uncertain and the record waiting for
/// another action of its own: an install or an application with no pass and no refusal, or a
/// read that states the change neither present nor absent.
fn uncertain(event: &Event) -> bool {
    match event {
        Event::Installed { ended, .. } | Event::Applied { ended, .. } => {
            matches!(ended, Acted::Failed(_) | Acted::Unknown(_))
        }
        Event::Verified { ended, .. } => states(ended).is_none(),
        _ => false,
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
    answers.push(nobody(NO_ANSWER));
    answers
}

/// The transfers of the walk: to each name, expecting version 1 or 2.
fn transfers() -> Vec<Event> {
    NAMES
        .iter()
        .flat_map(|to| [1, 2].map(|expect| transfer(to, expect)))
        .collect()
}

/// Every event of the walk that a record of `entries` actions can be handed: the answers, the
/// transfers, a cancel request, the ends of the two timers, of a laying for each name under each
/// version a walk
/// reaches, and of the reply, and, for each entry and the next one, a passed end of an install,
/// an application and a read.
fn alphabet(entries: usize) -> Vec<Event> {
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
    let actions = [timer(Deadline::Duty), timer(Deadline::Request)]
        .into_iter()
        .chain([timer(Deadline::Attempt)])
        .chain(lays)
        .chain([Open::Resolve])
        .chain([reply]);
    let passed = (1..=entries + 1).flat_map(|number| {
        let returned = own_act(Acted::Completed(application()), number);
        [
            Event::Installed {
                number,
                ended: returned.clone(),
            },
            Event::Applied {
                number,
                ended: returned,
            },
            Event::Verified {
                number,
                ended: own_read(reads()[0].clone(), number),
            },
        ]
    });
    answers()
        .into_iter()
        .chain(transfers())
        .chain(actions.flat_map(|action| ends_of(&action)))
        .chain(passed)
        .chain([Event::Cancelled])
        .collect()
}

/// Whether a cancel request ends a stage of `record`: one runs, and the duty does not close.
fn ends_by_cancel(record: &Record) -> bool {
    let deadline = |open: &Open| *open == timer(Deadline::Request);
    record::open(record).iter().any(deadline)
}

/// How a walk delivers: whether it sends answers and transfers, at which moments, and whether it
/// delivers the ends that leave the target uncertain outside a close, of a read's ends that
/// state no presence then the one with no report alone.
struct Walk {
    messages: bool,
    moments: Vec<SystemTime>,
    retries: bool,
}

/// Each event that `record` lets an engine deliver by `walk` at its moment `now` or behind it,
/// with the moment of its task: where the walk sends messages, an answer at any moment and a
/// transfer at any moment where `expected` holds of the version it expects; each end of each
/// open action that the walk delivers, and a passed verification's always; each open timer at
/// its due moment or behind it; and the end of the laying the task at `now` stopped naming, in
/// that task (`unnamed`). An answer and a transfer pass over the last nanosecond ahead of the
/// request's deadline, which stands on the same side of both due moments as the duty's due
/// moment does. Behind a cancel request that ended the duty no deadline is left to read, and the
/// record closes as behind the request's deadline, where the walk sends its messages, so what
/// comes behind it is each end alone, in the task at `now` and at the request's deadline.
fn deliveries_of(
    walk: &Walk,
    record: &Record,
    now: SystemTime,
    expected: &dyn Fn(u64) -> bool,
    rules: &Rules,
) -> Vec<(Event, SystemTime)> {
    let cancelled = rules.cancelled;
    let reaches = move |t: SystemTime| !cancelled || t == now || t == at(DEADLINE_SECONDS);
    let from = |start: SystemTime, own: Option<SystemTime>| {
        let fixed = walk
            .moments
            .clone()
            .into_iter()
            .filter(move |t| reaches(*t));
        let fixed = fixed.filter(move |t| *t >= start && Some(*t) != own);
        own.into_iter().chain(fixed)
    };
    let mut delivered: Vec<(Event, SystemTime)> = Vec::new();
    let transfer = |event: &Event| match event {
        Event::Transfer { expect, .. } => expected(*expect),
        _ => true,
    };
    let messages = answers()
        .into_iter()
        .chain(transfers().into_iter().filter(transfer))
        .filter(|_| walk.messages && !cancelled);
    let spans = from(now, None).filter(|t| *t != ahead(DEADLINE_SECONDS));
    for event in messages {
        delivered.extend(spans.clone().map(|t| (event.clone(), t)));
    }
    let verifying = record.stage() == Some(Stage::Verification);
    // A cancel request over a stage that runs comes in the task at `now`, and, where a handoff
    // is ahead, in the task that would take it as well, ahead of that handoff; over a duty that
    // closes or is closed it is an event that changes nothing, which the walk holds at each record.
    if ends_by_cancel(record) {
        let due = Some(at(DUTY_SECONDS)).filter(|due| *due > now && record.handoff_due());
        delivered.extend(
            [Some(now), due]
                .into_iter()
                .flatten()
                .map(|t| (Event::Cancelled, t)),
        );
    }
    for action in record::open(record) {
        // The timer of the next attempt is delivered at its own due moment as well.
        let (start, closing, own) = match action {
            Open::Timer { deadline, due } => {
                let own = deadline == Deadline::Attempt && due >= now;
                (now.max(due), false, own.then_some(due))
            }
            Open::Install { closing, .. } | Open::Verify { closing, .. } => (now, closing, None),
            _ => (now, false, None),
        };
        for event in ends_of(&action) {
            let (passed, reported) = match &event {
                Event::Verified { ended, .. } => (
                    verifying && matches!(ended, Read::Passed(_)),
                    !matches!(ended, Read::Unknown(_)),
                ),
                _ => (false, true),
            };
            let delivers = match uncertain(&event) && !closing && !passed {
                true => walk.retries && !(reported && matches!(event, Event::Verified { .. })),
                false => true,
            };
            if delivers {
                delivered.extend(from(start, own).map(|t| (event.clone(), t)));
            }
        }
    }
    if let Some((name, version, _)) = rules.unnamed.as_ref().filter(|(.., t)| *t == now) {
        delivered.extend(layings(name, *version).map(|end| (end, now)));
    }
    delivered
}

/// A stage the rules hold open, or the close of a duty that ended at a stage.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Assignment,
    Application,
    Verification,
    Closing(Stage),
}

/// An install, an application or a read as the rules open and end it: its kind, its version,
/// how it ended, why its end is unknown, what a read stated of the change or, on an
/// application, what a read behind it found, the evidence its end brought and, on a read, the
/// revision.
#[derive(Clone, Debug, PartialEq)]
struct Entry {
    kind: &'static str,
    version: u64,
    holder: Option<String>,
    outcome: &'static str,
    reason: Option<String>,
    found: Option<&'static str>,
    evidence: Option<PathBuf>,
    revision: Option<String>,
}

impl Rules {
    /// Opens an entry of `kind` under the present version and its holder, none under the
    /// close's.
    fn opening(&mut self, kind: &'static str) {
        let taken = |k: &str| k == kind || kind == "apply" && k == "verify";
        self.waits.retain(|(k, _)| !taken(k));
        self.actions.push(Entry {
            kind,
            version: self.version(),
            holder: self.holds().map(str::to_owned),
            outcome: "open",
            reason: None,
            found: None,
            evidence: None,
            revision: None,
        });
    }

    /// Whether an application ended `unknown` under a version that no returned install of a
    /// later version fences.
    fn unfenced(&self) -> bool {
        let fenced = |version: u64| {
            let later = |e: &Entry| e.kind == "install" && e.outcome == "completed";
            self.actions.iter().any(|e| later(e) && e.version > version)
        };
        let unknown = |e: &&Entry| e.kind == "apply" && e.outcome == "unknown";
        self.actions
            .iter()
            .filter(unknown)
            .any(|e| !fenced(e.version))
    }
}

/// What D2 to D6 make of the events so far, read from the events alone.
#[derive(Clone, Debug, PartialEq)]
struct Rules {
    /// Each version's holder, none for the close's, and cause, from version 1; the last stands.
    versions: Vec<(Option<String>, &'static str)>,
    /// A task at or behind the duty's deadline read it while a stage was open.
    duty_read: bool,
    /// The instruction of the present version stands.
    laid: bool,
    /// The answer that counted last, and the version of each answer that counted.
    counted: Option<String>,
    counted_under: Vec<u64>,
    /// The stage that is open, or the close; none once the result is fixed.
    phase: Option<Phase>,
    /// The result, once it is fixed.
    ended: Option<Ended>,
    /// Each stage that ended, with the moment of its task.
    ends: Vec<(Stage, SystemTime)>,
    /// How the reply ended: whether the result is written.
    replied: Option<bool>,
    /// The end of each laying, to whom and under which version, in the order of the ends, with
    /// the reason of one that laid no file.
    stood: Vec<(String, u64, Option<String>)>,
    /// Each install, application and read the rules open, in order; the entry `n` is the
    /// record's action `n + 1`.
    actions: Vec<Entry>,
    /// The laying the rules last stopped naming ahead of its end, with the moment of that task.
    unnamed: Option<(String, u64, SystemTime)>,
    /// Its reason, where the delivery that stopped naming it read the deadline that bounds its
    /// tries: the driver's step of that task lists it as failed, with no end of its own.
    overtaken: Option<String>,
    /// The engine's end of the named laying's tries at their bound, ahead of that deadline.
    tried: Option<(String, u64)>,
    /// The moment of the delivery that named the present laying.
    since: SystemTime,
    /// The moment of the task that fixed the result, which the read-out keeps no moment of: the
    /// walk hands it to the model beside the read-out.
    fixed: Option<SystemTime>,
    /// An answer counted in a task whose driver's step has not come: what it makes due has no
    /// entry, since an attempt's entry stands for an attempt the driver starts (D5).
    due: bool,
    /// The wait of issue 135's rule, from its four sentences: behind an entry that ended `failed`
    /// outside a close, the due moment of the next of its kind, 1 second behind the first such end
    /// of the kind under the version, a read's behind the latest application, and 2 behind the
    /// second. An entry of the kind, an application for a read's, a version or the result ends it.
    waits: Vec<(&'static str, SystemTime)>,
    /// A cancel request ended the duty.
    cancelled: bool,
    /// The entries that a driver started: those that stood at the last task's end.
    driven: usize,
}

impl Rules {
    /// The rules of the accepted request: the owner holds version 1.
    fn new() -> Rules {
        Rules {
            versions: vec![(Some(OWNER.to_owned()), "accepted")],
            duty_read: false,
            laid: false,
            counted: None,
            counted_under: Vec::new(),
            phase: Some(Phase::Assignment),
            ended: None,
            ends: Vec::new(),
            replied: None,
            stood: Vec::new(),
            actions: Vec::new(),
            unnamed: None,
            overtaken: None,
            tried: None,
            since: at(0),
            fixed: None,
            due: false,
            waits: Vec::new(),
            cancelled: false,
            driven: 0,
        }
    }

    /// The stage the rules hold open, or at which a closing duty ended.
    fn stage(&self) -> Option<Stage> {
        self.phase.map(|phase| match phase {
            Phase::Assignment => Stage::Assignment,
            Phase::Application => Stage::Application,
            Phase::Verification => Stage::Verification,
            Phase::Closing(stage) => stage,
        })
    }

    /// The stage that is open, where the duty neither closes nor is closed.
    fn running(&self) -> Option<Stage> {
        self.stage()
            .filter(|_| !matches!(self.phase, Some(Phase::Closing(_))))
    }

    /// How many transfers the rules took.
    fn transfers(&self) -> usize {
        let taken = |(_, cause): &&(Option<String>, &str)| *cause == "transfer";
        self.versions.iter().filter(taken).count()
    }

    /// The version that stands.
    fn version(&self) -> u64 {
        self.versions.len() as u64
    }

    /// Who holds the duty: the holder of the version that stands, nobody under the close's.
    fn holds(&self) -> Option<&str> {
        self.versions
            .last()
            .and_then(|(holder, _)| holder.as_deref())
    }

    /// Whether an answer in `name`, naming `authority`, counts: in the assignment of a duty that
    /// is held, in the holder's name, under the present version, or naming none where that
    /// version is the first the name holds.
    fn counts(&self, name: Option<&str>, authority: Option<u64>) -> bool {
        let first = |name: &str| {
            let held = |(holder, _): &(Option<String>, &str)| holder.as_deref() == Some(name);
            self.versions.iter().position(held)
        };
        let version = authority.or_else(|| name.and_then(first).map(|at| at as u64 + 1));
        self.phase == Some(Phase::Assignment)
            && self.held()
            && name.is_some()
            && name == self.holds()
            && version == Some(self.version())
    }

    /// Whether the duty is held: the present version is the first, or an install of it returned.
    fn held(&self) -> bool {
        let installed =
            |e: &Entry| (e.kind, e.version, e.outcome) == ("install", self.version(), "completed");
        self.version() == 1 || self.actions.iter().any(installed)
    }

    /// Whether a transfer to `to` that expects `expect` is taken: over an open stage of a duty
    /// that does not close, at the present version, to another than the holder.
    fn takes(&self, to: &str, expect: u64) -> bool {
        self.running().is_some() && expect == self.version() && Some(to) != self.holds()
    }

    /// The place of the latest application among the entries, where one started.
    fn applied(&self) -> Option<usize> {
        self.actions.iter().rposition(|e| e.kind == "apply")
    }

    /// The latest read behind the latest application that stated the change.
    fn statement(&self) -> Option<&Entry> {
        let behind = self.applied()?;
        let reads = self.actions[behind + 1..].iter().rev();
        reads
            .filter(|e| e.kind == "verify")
            .find(|e| e.found.is_some())
    }

    /// Whether a read is owed (E1): the latest application ended `failed` or `unknown`, and no
    /// read behind it stated the change behind the install of the version that stands or of a
    /// later version than the application's (the contract's part 5, the install).
    fn owed(&self) -> bool {
        let uncertain = |at: &usize| matches!(self.actions[*at].outcome, "failed" | "unknown");
        let Some(applied) = self.applied().filter(uncertain) else {
            return false;
        };
        let behind =
            |e: &&Entry| e.version == self.version() || e.version > self.actions[applied].version;
        self.statement().filter(behind).is_none()
    }

    /// The attempts of `kind` under the present version, a read's behind the latest application.
    fn attempts(&self, kind: &str) -> usize {
        let from = match kind {
            "verify" => self.applied().map_or(0, |at| at + 1),
            _ => 0,
        };
        let counted = |e: &&Entry| e.kind == kind && e.version == self.version();
        self.actions[from..].iter().filter(counted).count()
    }

    /// The open entry, where one is.
    fn open(&mut self, kind: &str, number: usize) -> Option<&mut Entry> {
        let entry = self.actions.get_mut(number.checked_sub(1)?)?;
        Some(entry).filter(|e| e.kind == kind && e.outcome == "open")
    }

    /// Every open entry ends `unknown` for `reason`: its process is left to run.
    fn leave(&mut self, reason: &str) {
        for entry in &mut self.actions {
            if entry.outcome == "open" {
                entry.outcome = "unknown";
                entry.reason = Some(reason.to_owned());
            }
        }
    }

    /// The next version for `holder` by `cause`, with its install open; an open entry ends
    /// `unknown`, since the duty moved or, where the close takes the version, ended, and an open
    /// application gives way to the assignment of the holder.
    fn raise(&mut self, holder: Option<&str>, cause: &'static str) {
        self.leave(if cause == "close" { ENDED } else { MOVED });
        self.waits.clear();
        self.versions.push((holder.map(str::to_owned), cause));
        self.laid = false;
        if self.phase == Some(Phase::Application) {
            self.phase = Some(Phase::Assignment);
        }
        self.opening("install");
    }

    /// What a failed result states of the target: what the read behind the latest application
    /// stated, with its evidence, or unread.
    fn effect(&self) -> Stated {
        match self.statement().map(|e| (e.found, e.evidence.clone())) {
            Some((Some("present"), Some(evidence))) => Stated::Applied(evidence),
            Some((Some("absent"), Some(evidence))) => Stated::Absent(evidence),
            _ => Stated::Unread,
        }
    }

    /// Fixes the result, and every open entry ends `unknown`.
    fn fix(&mut self, ended: Ended) {
        self.leave(ENDED);
        self.waits.clear();
        self.phase = None;
        self.ended = Some(ended);
    }

    /// The duty ends with a failure (D6): at the application where one started, else at the
    /// assignment. Behind an application of unknown end that no install fences, over an open
    /// entry, or over an entry of unknown end with no read behind it that stated the change, it
    /// closes (E2): the next version with no holder and its install. Where an answer that counted
    /// in this task made an application due and none started, `assignment` is the failed stage,
    /// which D6 names where no application started.
    fn fail(&mut self) {
        let Some(stage) = self.running() else {
            return;
        };
        let stage = match stage {
            Stage::Assignment if self.applied().is_some() => Stage::Application,
            Stage::Application if self.applied().is_none() => Stage::Assignment,
            stage => stage,
        };
        let stated = |at: usize| {
            let behind = &self.actions[at + 1..];
            behind
                .iter()
                .any(|e| e.kind == "verify" && e.found.is_some())
        };
        let uncertain = self
            .actions
            .iter()
            .enumerate()
            .any(|(at, e)| e.outcome == "open" || e.outcome == "unknown" && !stated(at));
        if stage == Stage::Assignment {
            self.fix(Err((stage, None)));
        } else if self.unfenced() || uncertain {
            self.raise(None, "close");
            self.phase = Some(Phase::Closing(stage));
        } else {
            self.fix(Err((stage, Some(self.effect()))));
        }
    }

    /// Fixes the result of a closing duty with `stated`, failed at the stage it closed at.
    fn closed(&mut self, stated: Stated) {
        if let Some(Phase::Closing(stage)) = self.phase {
            self.fix(Err((stage, Some(stated))));
        }
    }

    /// Opens the next action on the target where none is open and the duty runs (D4, D5): the
    /// install while the version waits for one, else an owed read, else in the application an
    /// application and in the verification a read, while its attempts under the version allow,
    /// at its wait's due moment where one stands for its kind and `t` has not reached it. A
    /// spent install leaves the duty moving, and a spent application or read ends it.
    fn next(&mut self, t: SystemTime) {
        let Some(kind) = self.kind() else {
            return;
        };
        if kind == "apply" && self.unfenced() {
            self.fail();
        } else if self.attempts(kind) >= ATTEMPTS {
            if kind != "install" {
                self.fail();
            }
        } else if self.wait_of(kind).is_none_or(|due| due <= t) {
            self.opening(kind);
        }
    }

    /// The kind of the next action on the target where none is open and the duty runs.
    fn kind(&self) -> Option<&'static str> {
        let stage = self.running()?;
        if self.actions.iter().any(|e| e.outcome == "open") {
            return None;
        }
        Some(match stage {
            _ if !self.held() => "install",
            _ if self.owed() => "verify",
            Stage::Application => "apply",
            Stage::Verification => "verify",
            Stage::Assignment => return None,
        })
    }

    /// The due moment of the wait that stands for `kind`.
    fn wait_of(&self, kind: &str) -> Option<SystemTime> {
        self.waits
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, due)| *due)
    }

    /// The due moment the rules wait for: the wait of the next action's kind while its attempts
    /// allow it.
    fn waiting(&self) -> Option<SystemTime> {
        let kind = self.kind().filter(|kind| self.attempts(kind) < ATTEMPTS)?;
        self.wait_of(kind)
    }

    /// Enters the wait behind the entry of `kind` that ended `failed` at `t` outside a close.
    fn failed(&mut self, kind: &'static str, t: SystemTime) {
        let from = match kind {
            "verify" => self.applied().map_or(0, |at| at + 1),
            _ => 0,
        };
        let version = self.version();
        let failed = |e: &&Entry| (e.kind, e.version, e.outcome) == (kind, version, "failed");
        let first = self.actions[from..].iter().filter(failed).count() == 1;
        let seconds = if first { 1 } else { 2 };
        self.waits.push((kind, t + Duration::from_secs(seconds)));
    }

    /// The driver's step behind a task's messages at `t`: it starts what is due, and so opens
    /// its entry.
    fn drive(&mut self, t: SystemTime) {
        // A laying that the deadline bounding its tries stopped naming in this task, with no
        // end in it, ends with the deadline.
        if let (Some(reason), Some((name, version, _))) = (self.overtaken.take(), &self.unnamed) {
            self.stood.push((name.clone(), *version, Some(reason)));
            self.unnamed = None;
        }
        self.due = false;
        self.next(t);
        self.driven = self.actions.len();
    }

    /// Enters at `t` the end of the stage `before`, where it no longer runs.
    fn ended_at(&mut self, before: Option<Stage>, t: SystemTime) {
        if let Some(stage) = before.filter(|stage| self.running() != Some(*stage)) {
            self.ends.push((stage, t));
        }
    }

    /// Reads the deadlines that a task at `t` reaches: the request's ends the duty, and the
    /// duty's, read once over an open stage, hands an open assignment to the successor.
    fn reckon(&mut self, t: SystemTime) {
        let before = self.running();
        if before.is_some() && t >= at(DEADLINE_SECONDS) {
            self.fail();
        }
        if self.running().is_some() && !self.duty_read && t >= at(DUTY_SECONDS) {
            self.duty_read = true;
            if self.phase == Some(Phase::Assignment) && self.holds() != Some(SUCCESSOR) {
                self.raise(Some(SUCCESSOR), "deadline");
            }
        }
        self.ended_at(before, t);
    }

    /// The laying the rules name: the holder's under the present version while the assignment
    /// of a held duty is open and its instruction does not stand.
    fn lay(&self) -> Option<(String, u64)> {
        let assigning = self.phase == Some(Phase::Assignment) && self.held() && !self.laid;
        let holder = self.holds().filter(|_| assigning);
        holder.map(|name| (name.to_owned(), self.version()))
    }

    /// The work state and `may_move` the rules give (W1 of the specification of scaling), from
    /// the stage, whether the present instruction stands, whether a task read the duty's
    /// deadline and whether an install, an application or a read is open, the present version's
    /// install among them: a duty that keeps one open is `active`, a close's install and read
    /// among them; a moving duty whose install's attempts are spent is `blocked`, and so are a
    /// duty that waits for its next attempt behind a failed one (issue 135), which keeps timers
    /// alone, and an
    /// application or a verification due behind the driver's step of its task, which keep the
    /// request's timer alone; an open assignment is `queued` while its laying is owed and `idle`
    /// once the instruction stands; a closed duty has none. The duty may move in the
    /// assignment of a held duty alone, until a task reads its own deadline, also behind a
    /// transfer over an open application, which opens the assignment anew.
    fn work(&self) -> (Option<WorkState>, bool) {
        let on_target = self.actions.iter().any(|e| e.outcome == "open");
        let assigning = self.phase == Some(Phase::Assignment) && self.held();
        let word = match self.phase {
            None => return (None, false),
            _ if on_target => WorkState::Active,
            // A closing duty that keeps nothing open has no word: it waits for the lead's
            // answer, and `hold` refuses it ahead of W1.
            Some(Phase::Closing(_)) => return (None, false),
            _ if !self.held() => WorkState::Blocked,
            Some(Phase::Assignment) if self.laid => WorkState::Idle,
            Some(Phase::Assignment) => WorkState::Queued,
            Some(Phase::Application | Phase::Verification) => WorkState::Blocked,
        };
        (Some(word), assigning && !self.duty_read)
    }

    /// Why the rules refuse an answer in `name` that names `authority`, or none where it counts:
    /// the duty is closed or closing, it names nobody, the duty is another's, the version's
    /// install failed or has not returned, it names another version, or it names none under a
    /// version that is not the first its name holds, or an answer counted.
    fn reason(&self, name: Option<&str>, authority: Option<u64>) -> Option<String> {
        let version = self.version();
        let holder = self.holds().unwrap_or_default();
        let first = |name: &str| {
            let held = |(holder, _): &(Option<String>, &str)| holder.as_deref() == Some(name);
            self.versions.iter().position(held)
        };
        match (self.running(), name, authority) {
            _ if self.counts(name, authority) => None,
            (None, ..) => Some("the duty is closed".to_owned()),
            (_, None, _) => Some(NO_ANSWER.to_owned()),
            (Some(Stage::Assignment), Some(name), _) if name != holder => {
                Some(format!("the duty is {holder}'s"))
            }
            (Some(Stage::Assignment), Some(_), _)
                if self.kind() == Some("install") && self.attempts("install") >= ATTEMPTS =>
            {
                Some(format!(
                    "the install of version {version} failed; a transfer, the handoff or the \
                     request's deadline moves the duty on"
                ))
            }
            (Some(Stage::Assignment), Some(_), _) if !self.held() => Some(format!(
                "the duty moves to version {version}, whose install has not returned"
            )),
            (Some(Stage::Assignment), _, Some(named)) => Some(format!(
                "the answer names version {named}, and the duty stands at version {version}"
            )),
            (Some(Stage::Assignment), Some(name), None) if first(name).is_some() => Some(format!(
                "the answer names no version, and {name} held the duty ahead of version {version}"
            )),
            _ => Some("an answer counted already".to_owned()),
        }
    }

    /// Reads one event that reached the update in a task at `t`. The end of a laying that
    /// stands is listed where it is the laying the rules name, or the one a step of the same
    /// task stopped naming; a laying stops being named, other than by its own end, where the
    /// version moves on, an answer counts or the stage closes.
    fn read(&mut self, event: &Event, t: SystemTime) {
        // A cancel request in the task of an answer leaves what that answer overtook to be listed.
        if *event != Event::Cancelled {
            self.overtaken = None;
        }
        let named = self.lay();
        let own = |name: &String, version: &u64| named == Some((name.clone(), *version));
        // The deadline that bounds the named laying's tries: the duty's while the handoff is due.
        let handoff = self.phase == Some(Phase::Assignment)
            && !self.duty_read
            && self.holds() != Some(SUCCESSOR);
        let bound = match handoff {
            true => (at(DUTY_SECONDS), "duty's"),
            false => (at(DEADLINE_SECONDS), "request's"),
        };
        let entries = self.stood.len();
        let reason = |ended: &Laying| match ended {
            Laying::Laid => None,
            Laying::Failed(reason) | Laying::Outlasted(reason) => Some(reason.clone()),
        };
        if let Event::Laid {
            name,
            version,
            ended,
        } = event
        {
            let unnamed = self.unnamed == Some((name.clone(), *version, t));
            if unnamed && !own(name, version) {
                self.stood.push((name.clone(), *version, reason(ended)));
            }
            if unnamed {
                self.unnamed = None;
            }
        }
        let earlier = matches!(self.unnamed, Some((.., at)) if at == t);
        let started = self.since < t;
        self.step(event, t);
        let laying = |ok: Option<bool>| match event {
            Event::Laid {
                name,
                version,
                ended,
            } => own(name, version) && ok.is_none_or(|ok| ok == (*ended == Laying::Laid)),
            _ => false,
        };
        if self.lay().is_some() && self.lay() != named {
            self.since = t;
        }
        // The engine's end at the bound of the laying named until now, which no task names now.
        let tried = match self.lay() != named {
            true => self
                .tried
                .take()
                .filter(|tried| Some(tried) == named.as_ref()),
            false => None,
        };
        let moved = named.is_some() && self.lay() != named && !earlier && started;
        if moved && !laying(None) {
            self.unnamed = named.clone().map(|(name, version)| (name, version, t));
            // The task reads the bound's deadline ahead of its other events, and a cancel request
            // ends the laying as that deadline does, by its own words.
            let cancel = *event == Event::Cancelled;
            let came = match cancel {
                true => "a cancel request came ahead of its end".to_owned(),
                false => format!("the {} deadline came ahead of its end", bound.1),
            };
            let kept = tried.is_some() || cancel;
            let reason = tried.map_or(came, |_| OUTLASTED.to_owned());
            self.overtaken = (t >= bound.0 || kept).then_some(reason);
        }
        // The laying's own end with no file laid, in the task whose deadline stopped naming it,
        // lists it with the end's reason.
        if let (
            true,
            Event::Laid {
                ended,
                name,
                version,
            },
        ) = (moved, event)
        {
            if laying(Some(false)) && self.stood.len() == entries {
                self.stood.push((name.clone(), *version, reason(ended)));
            }
        }
        // A laying that fails to its end stops being named by its own end, and the record
        // keeps no laying behind it, unless a step of the same task stopped naming another.
        if laying(Some(false)) && !earlier {
            self.unnamed = None;
        }
    }

    /// Reads one event that reached the update in a task at `t`, behind the deadlines `t`
    /// reaches; a laying that stands is listed ahead of them. A cancel request is taken as the
    /// request's deadline, which D2 reads first: it ends the duty ahead of a handoff that is due.
    fn step(&mut self, event: &Event, t: SystemTime) {
        if let Event::Laid {
            name,
            version,
            ended: Laying::Laid,
        } = event
        {
            if self.lay() == Some((name.clone(), *version)) {
                self.laid = true;
                self.stood.push((name.clone(), *version, None));
            }
        }
        if *event == Event::Cancelled {
            let before = self.running();
            self.due = false;
            // No driver started what the messages of this task opened for a stage that runs.
            if before.is_some() {
                self.actions.truncate(self.driven);
            }
            self.cancelled = before.is_some();
            self.fail();
            self.ended_at(before, t);
        }
        self.reckon(t);
        if self.phase.is_none() {
            if let (None, Event::Replied { ok }) = (self.replied, event) {
                self.replied = Some(*ok);
            }
            return;
        }
        let before = self.running();
        let closing = matches!(self.phase, Some(Phase::Closing(_)));
        match event {
            Event::Answer { name, authority } if self.counts(name.as_deref().ok(), *authority) => {
                self.counted = name.clone().ok();
                self.counted_under.push(self.version());
                self.phase = Some(Phase::Application);
                self.due = true;
            }
            Event::Transfer { to, expect } if self.takes(to, *expect) => {
                self.raise(Some(to), "transfer")
            }
            Event::Laid {
                name,
                version,
                ended,
            } if self.phase == Some(Phase::Assignment)
                && self.held()
                && self.holds() == Some(name.as_str())
                && *version == self.version()
                && !self.laid =>
            {
                match ended {
                    Laying::Laid => {
                        self.laid = true;
                        self.stood.push((name.clone(), *version, None));
                    }
                    Laying::Failed(reason) => {
                        self.stood
                            .push((name.clone(), *version, Some(reason.clone())));
                        self.fail();
                    }
                    // The bound's deadline, and not the laying, ends the holder's turn.
                    Laying::Outlasted(_) => self.tried = Some((name.clone(), *version)),
                }
            }
            Event::Installed { number, ended } => {
                if let Some(entry) = self.open("install", *number) {
                    (entry.outcome, entry.evidence, entry.reason) = act(ended);
                    match ended {
                        Acted::Completed(_) if closing => self.opening("verify"),
                        _ if closing => self.closed(Stated::Unread),
                        Acted::Refused(_) => self.fail(),
                        Acted::Failed(_) => self.failed("install", t),
                        _ => {}
                    }
                    self.next(t);
                }
            }
            Event::Applied { number, ended } => {
                if let Some(entry) = self.open("apply", *number) {
                    (entry.outcome, entry.evidence, entry.reason) = act(ended);
                    match ended {
                        Acted::Completed(_) => self.phase = Some(Phase::Verification),
                        Acted::Refused(_) => self.fail(),
                        Acted::Failed(_) => self.failed("apply", t),
                        _ => {}
                    }
                    self.next(t);
                }
            }
            Event::Verified { number, ended } => self.verified(*number, ended, t),
            _ => {}
        }
        self.ended_at(before, t);
    }

    /// Reads the end of the read `number`: what it states stands on it and on the latest
    /// application. A close's read fixes the result; a passed verification, or a read that
    /// states the change present, completes the update; any other read lets the next action
    /// start, at its wait's end behind a failed read.
    fn verified(&mut self, number: usize, ended: &Read, t: SystemTime) {
        let found = states(ended);
        let closing = matches!(self.phase, Some(Phase::Closing(_)));
        let Some(entry) = self.open("verify", number) else {
            return;
        };
        let (outcome, read, reason) = match ended {
            Read::Passed(read) => ("completed", Some(read), None),
            Read::Failed(read) => ("failed", read.as_ref(), None),
            Read::Unknown(reason) => ("unknown", None, Some(reason.clone())),
        };
        entry.outcome = outcome;
        entry.reason = reason;
        entry.found = found;
        entry.evidence = read.map(|read| read.evidence.clone());
        entry.revision = read.and_then(|read| read.revision.clone());
        let entry_evidence = entry.evidence.clone();
        if let Some(applied) = self.applied().filter(|_| found.is_some()) {
            self.actions[applied].found = found;
        }
        match ended {
            _ if closing => {
                let stated = match (found, &entry_evidence) {
                    (Some("present"), Some(evidence)) => Stated::Applied(evidence.clone()),
                    (Some("absent"), Some(evidence)) => Stated::Absent(evidence.clone()),
                    _ => Stated::Unread,
                };
                self.closed(stated)
            }
            Read::Passed(read)
                if self.phase == Some(Phase::Verification) || found == Some("present") =>
            {
                self.fix(Ok(read.evidence.clone()))
            }
            Read::Failed(_) => {
                self.failed("verify", t);
                self.next(t)
            }
            _ => self.next(t),
        }
    }
}

/// The refusal of a cancel request that changes a duty which a message of its task ended.
const KEPT: &str = "a cancel request over a close, or behind a result, changed the record";

/// The refusal of W1, which the walk names at the accepted request and behind every delivery.
const W1: &str = "W1: the work state or may_move is not the one the rules give";

/// What a read states of the change: present where it passed and its evidence says so, absent
/// where it failed and its evidence says so, and nothing otherwise.
fn states(ended: &Read) -> Option<&'static str> {
    match ended {
        Read::Passed(read) if read.found.as_deref() == Some("present") => Some("present"),
        Read::Failed(Some(read)) if read.found.as_deref() == Some("absent") => Some("absent"),
        _ => None,
    }
}

/// The timer of `deadline`; the next attempt's due moment is the rules', not this one.
fn timer(deadline: Deadline) -> Open {
    let seconds = match deadline {
        Deadline::Duty => DUTY_SECONDS,
        Deadline::Request | Deadline::Attempt => DEADLINE_SECONDS,
    };
    Open::Timer {
        deadline,
        due: at(seconds),
    }
}

/// The outcome, the evidence and the reason an action's entry takes from how it ended: by the
/// runner's report, or `unknown` with no evidence and the reason no report came.
fn act(ended: &Acted) -> (&'static str, Option<PathBuf>, Option<String>) {
    match ended {
        Acted::Completed(evidence) => ("completed", Some(evidence.clone()), None),
        Acted::Refused(evidence) => ("refused", evidence.clone(), None),
        Acted::Failed(evidence) => ("failed", evidence.clone(), None),
        Acted::Unknown(reason) => ("unknown", None, Some(reason.clone())),
    }
}

/// A measure that every event that changes a record must raise: the version, the stage or the
/// close, whether the duty is held, the reading of the duty's deadline, the laying, the count of
/// the listed instructions, then the count of the ended actions and of all actions, which an entry
/// that opens at its wait's end, in a task of its own, raises.
fn rank(record: &Record, out: &Value) -> (u64, u8, bool, bool, bool, usize, usize) {
    let open = record::open(record);
    let phase = match (out["state"] == "closing", record.stage(), record.replied()) {
        (true, ..) => 3,
        (_, Some(Stage::Assignment), _) => 0,
        (_, Some(Stage::Application), _) => 1,
        (_, Some(Stage::Verification), _) => 2,
        (_, None, None) => 4,
        (_, None, Some(_)) => 5,
    };
    let held = out["state"] != "moving";
    let read = phase == 0 && !open.contains(&timer(Deadline::Duty));
    let laid = phase == 0 && !open.iter().any(|action| matches!(action, Open::Lay { .. }));
    let listed = out["instructions"].as_array().map_or(0, Vec::len);
    let actions = out["actions"].as_array().cloned().unwrap_or_default();
    let ended = actions.iter().filter(|a| a["outcome"] != "open").count() + actions.len();
    (record.version(), phase, held, read, laid, listed, ended)
}

/// E1 on the read-out's actions alone: behind an application of failed or unknown end, another
/// application comes only behind a read that found the change absent, and none behind a read
/// that found it present.
fn read_before_retry(out: &Value) -> Result<(), &'static str> {
    let mut barred = false;
    for action in out["actions"].as_array().into_iter().flatten() {
        match action["kind"].as_str() {
            Some("apply") if barred => {
                return Err("E1: an application behind an uncertain one with no read of absent")
            }
            Some("apply") => {
                barred = matches!(action["outcome"].as_str(), Some("failed" | "unknown"))
            }
            Some("verify") if action["found"] == "absent" => barred = false,
            Some("verify") if action["found"] == "present" => barred = true,
            _ => {}
        }
    }
    Ok(())
}

/// E2 on the read-out's versions and actions alone, and D6 on the result `ended`: the close's
/// version is the last and has no holder, its install is the first action under it and a read
/// behind that install's return the only other; a result over an install, an application or a
/// read of unknown end with no read behind it that found the change stands behind a close; and
/// an effect of `applied` or `absent` names the evidence of a read behind the latest
/// application that found the change so.
fn close_fences_then_reads(out: &Value, ended: Option<&Ended>) -> Result<(), &'static str> {
    let versions = out["versions"].as_array().map_or(&[][..], Vec::as_slice);
    let actions = out["actions"].as_array().map_or(&[][..], Vec::as_slice);
    let close = versions.iter().position(|v| v["cause"] == "close");
    if let Some(at) = close {
        if at + 1 != versions.len() || !versions[at]["holder"].is_null() {
            return Err("E2: the close's version is not the last, or a name holds it");
        }
        let under: Vec<&Value> = (actions.iter())
            .filter(|a| a["version"] == versions[at]["version"])
            .collect();
        let kinds: Vec<&Value> = under.iter().map(|a| &a["kind"]).collect();
        if !(kinds == ["install"] || kinds == ["install", "verify"])
            || kinds.len() == 2 && under[0]["outcome"] != "completed"
        {
            return Err("E2: the close reads with no install returned, or runs another action");
        }
    }
    let applied = actions.iter().rposition(|a| a["kind"] == "apply");
    let behind = applied.map_or(&[][..], |at| &actions[at + 1..]);
    let found = |found: &str, evidence: &PathBuf| {
        let named = |a: &&Value| a["evidence"].as_str() == evidence.to_str();
        behind
            .iter()
            .filter(|a| a["kind"] == "verify")
            .any(|a| named(&a) && a["found"] == found)
    };
    let unknown = (0..actions.len()).any(|at| {
        let stated = |a: &Value| a["kind"] == "verify" && !a["found"].is_null();
        actions[at]["outcome"] == "unknown" && !actions[at + 1..].iter().any(stated)
    });
    match ended {
        Some(Err((_, Some(_)))) if unknown && close.is_none() => {
            Err("E2: a result over an action of unknown end with no read that stated the change and no close")
        }
        Some(Err((_, Some(Stated::Applied(evidence))))) if !found("present", evidence) => {
            Err("D6: the change reads applied with no read behind the application that found it")
        }
        Some(Err((_, Some(Stated::Absent(evidence))))) if !found("absent", evidence) => {
            Err("D6: the change reads absent with no read behind the application that found it")
        }
        _ => Ok(()),
    }
}

/// What `record` keeps open, an attempt's due moment to the millisecond, the form's own: it
/// counts from an entry's end, which a task may hold finer. A deadline's reads back whole.
fn kept_open(record: &Record) -> Vec<Open> {
    let whole = |open| match open {
        Open::Timer {
            deadline: Deadline::Attempt,
            due,
        } => {
            let finer = due
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.subsec_nanos());
            attempt(due - Duration::from_nanos(u64::from(finer % 1_000_000)))
        }
        open => open,
    };
    record::open(record).into_iter().map(whole).collect()
}

/// The read-in and the safe pause at `record`, whose read-out is `out`. The record read in is
/// compared by its read-out, what it keeps open, its derived fields and its summary; the limits
/// in [`Record::read_in`]'s doc name what crosses no read-in.
fn read_in_holds(record: &Record, out: &Value) -> Result<(), String> {
    let text = record.read_out();
    let read = Record::read_in(&text).map_err(|e| format!("P1: a read-out was refused: {e}"))?;
    if read.read_out() != text || kept_open(&read) != kept_open(record) {
        return Err("P1: the record read in reads out or keeps open otherwise".to_owned());
    }
    let derived = |r: &Record| {
        (
            (r.holder().map(str::to_owned), r.version(), r.handoff_due()),
            r.terms(),
            r.answered_by().map(str::to_owned),
            r.result().cloned(),
            r.replied(),
        )
    };
    if derived(&read) != derived(record) {
        let broken = "P1: the record read in holds another holder, version, handoff, laying's \
            terms, answer, result or reply";
        return Err(broken.to_owned());
    }
    let (told, written) = (read.summary(1), record.summary(1));
    if told != written {
        return Err(format!("P1: summary read in {told:?}, written {written:?}"));
    }
    let kinds = out["open"].as_array().cloned().unwrap_or_default();
    // A deadline's timer or the answer; the timer of a next attempt stands between two
    // attempts on the target, and is none (issue 135).
    let rests = |item: &Value| {
        item["kind"] == "answer" || item["kind"] == "timer" && item["deadline"] != "attempt"
    };
    let waits = kinds.iter().all(rests);
    let actions = out["actions"].as_array().cloned().unwrap_or_default();
    let versions = out["versions"].as_array().cloned().unwrap_or_default();
    // An entry of unknown end owes nothing where a later read found the change present or
    // absent and, for an application, a later version's install returned (D4, E1, E2).
    let owes = |action: &Value| {
        let behind =
            |a: &&Value| a["kind"] == "verify" && a["number"].as_u64() > action["number"].as_u64();
        let stated = actions
            .iter()
            .filter(behind)
            .any(|a| a.get("found").is_some());
        let fence = |v: &Value| {
            v["version"].as_u64() > action["version"].as_u64() && v.get("installed_at").is_some()
        };
        let fenced = action["kind"] != "apply" || versions.iter().any(fence);
        action["outcome"] == "unknown" && !(stated && fenced)
    };
    // A closed duty owes nothing on an earlier attempt, whatever its end reads.
    let closed = out["state"] == "closed";
    let settled = |action: &Value| action["outcome"] != "open" && (closed || !owes(action));
    let paused = out["state"] != "closing" && waits && actions.iter().all(settled);
    if record::safe_pause(record).is_ok() != paused {
        return Err("D4: the safe pause is not the one the read-out's JSON gives".to_owned());
    }
    Ok(())
}

/// Holds the read-out `out` of a record that keeps `open` open to what the rules `rules` give
/// from the events alone: `state`, what is open with the file or directory each writes,
/// `target_revision`, and the result once the reply wrote it, each written here by hand. Rejects
/// a result read out ahead of its file or behind a failed reply, and an open action that names
/// another's files.
fn read_out_holds(out: &Value, open: &[Open], rules: &Rules) -> Result<(), &'static str> {
    let state = match rules.phase {
        None => "closed",
        Some(Phase::Closing(_)) => "closing",
        Some(_) if !rules.held() => "moving",
        Some(_) => "held",
    };
    if out["state"] != state {
        return Err("the state is not held, moving, closing or closed as the rules give it");
    }
    let runs = |kind: &str| format!("/updates/runs/walk-1/{kind}");
    let named: Vec<Value> = (open.iter())
        .map(|action| match action {
            Open::Timer { deadline, due } => {
                let deadline = match deadline {
                    Deadline::Duty => "duty",
                    Deadline::Request => "request",
                    Deadline::Attempt => "attempt",
                };
                json!({ "kind": "timer", "deadline": deadline, "due": rfc3339(*due) })
            }
            Open::Lay { name, version } => {
                let file = format!("/updates/assignments/{name}/walk-1.md");
                let mut lay = json!({ "kind": "lay", "name": name, "evidence": file });
                // The engine's end of its tries ahead of their bound stands as its reason.
                if rules.tried == Some((name.clone(), *version)) {
                    lay["reason"] = OUTLASTED.into();
                }
                lay
            }
            Open::Answer => json!({ "kind": "answer", "name": rules.holds() }),
            Open::Resolve => json!({ "kind": "resolve" }),
            Open::Install { .. } => json!({ "kind": "install", "evidence": runs("install") }),
            Open::Apply { .. } => json!({ "kind": "apply", "evidence": runs("apply") }),
            Open::Verify { .. } => json!({ "kind": "verify", "evidence": runs("verify") }),
            Open::Reply { .. } => json!({ "kind": "reply", "evidence": "/updates/result.json" }),
        })
        .collect();
    if out.get("open").cloned().unwrap_or_else(|| json!([])) != Value::Array(named) {
        return Err("open is not what the second function names, with the file each writes");
    }
    let read = |e: &&Entry| e.kind == "verify" && e.revision.is_some();
    let verified = rules.actions.iter().rev().find(read);
    if out["target_revision"] != json!(verified.and_then(|e| e.revision.as_deref())) {
        return Err("target_revision is not the revision the latest read recorded");
    }
    let result = match (&rules.ended, rules.replied) {
        (Some(ended), Some(true)) => {
            let (outcome, stage, effect, evidence) = match ended.clone() {
                Ok(evidence) => ("completed", None, None, Some(evidence)),
                Err((stage, stated)) => {
                    // D6's pairings, written here by hand.
                    let (effect, evidence) = match stated {
                        None => (None, None),
                        Some(Stated::Applied(evidence)) => (Some("applied"), Some(evidence)),
                        Some(Stated::Absent(evidence)) => (Some("absent"), Some(evidence)),
                        Some(Stated::Unread) => (Some("unread"), None),
                    };
                    ("failed", Some(stage), effect, evidence)
                }
            };
            let mut result = json!({
                "version": 0, "id": "walk-1", "outcome": outcome, "live_adoption": "pending",
            });
            let answered = rules
                .counted
                .clone()
                .filter(|_| stage != Some(Stage::Assignment));
            let fields = [
                ("failed_stage", stage.map(|stage| json!(stage.name()))),
                ("answered_by", answered.map(Value::from)),
                ("effect", effect.map(Value::from)),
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
    if (open.iter().enumerate()).any(|(n, action)| open[..n].contains(action)) {
        return Err("open names a timer, an action or the awaited answer twice");
    }
    // Issue 71: the driver starts nothing for an action whose bound has come, so the record as
    // a task leaves it, with its deadlines read behind a laying that stands, keeps no action
    // open at or behind the moment that ends its tries.
    let left = record::task(after.clone(), Vec::new(), t);
    let come = |action: &Open| left.bound(action).is_some_and(|due| due <= t);
    if record::open(&left).iter().any(come) {
        return Err("an action is open at or behind the bound of its tries, where nothing starts");
    }
    if let Event::Answer { name, authority } = event {
        let name = name.as_deref().ok();
        let counts = due.counts(name, *authority);
        if !counts && acting(out_due) != acting(out_after) {
            return Err("A3: an answer that does not count changed more than the answers");
        }
        let (kept, read) = (answers_of(out_due), answers_of(out_after));
        let last = read
            .last()
            .filter(|_| read.len() == kept.len() + 1 && read.starts_with(kept));
        let verdict = if counts { "counted" } else { "refused" };
        let named = |field: &str, value: Value| last.is_some_and(|last| last[field] == value);
        if !(named("name", name.into())
            && named("version", (*authority).into())
            && named("verdict", verdict.into())
            && named("reason", due.reason(name, *authority).into()))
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
    let under = &rules.counted_under;
    let applied = |e: &Entry| e.kind == "apply" && !under.contains(&e.version);
    if counted != under.len()
        || !under.is_sorted_by(|a, b| a < b)
        || rules.actions.iter().any(applied)
    {
        return Err("A3: an answer counted twice under a version, or an application under none");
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
    if out_after["holder"].as_str() != rules.holds()
        || out_after["authority_version"] != rules.version()
    {
        return Err("the record's holder or version is not the one the rules give");
    }
    let entry = |e: &Value| {
        let fields = ["to", "version", "outcome", "reason"];
        fields.map(|field| e.get(field).cloned().unwrap_or(Value::Null))
    };
    let entries = out_after["instructions"].as_array();
    let stood: Vec<[Value; 4]> = entries.into_iter().flatten().map(entry).collect();
    let laid: Vec<[Value; 4]> = (rules.stood.iter())
        .map(|(to, version, reason)| {
            let outcome = if reason.is_some() { "failed" } else { "laid" };
            let reason = reason.clone().map_or(Value::Null, Value::from);
            [to.clone().into(), (*version).into(), outcome.into(), reason]
        })
        .collect();
    if stood != laid {
        return Err("the instructions are not the ones the rules give");
    }
    let entries = out_after["actions"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    let keys = [
        "kind", "version", "holder", "outcome", "reason", "found", "evidence", "revision",
    ];
    let actions: Vec<[Value; 8]> = (entries.iter())
        .map(|entry| keys.map(|key| entry[key].clone()))
        .collect();
    let opened: Vec<[Value; 8]> = (rules.actions.iter())
        .map(|e| {
            [
                e.kind.into(),
                e.version.into(),
                json!(e.holder),
                e.outcome.into(),
                json!(e.reason),
                e.found.into(),
                json!(e.evidence),
                json!(e.revision),
            ]
        })
        .collect();
    if actions != opened {
        return Err(
            "D5: the actions, their holders, outcomes, reasons, findings, evidence or revisions differ",
        );
    }
    // An entry's start and its end are the moment of the task that opened and that ended it,
    // and an entry has an end exactly where it is no longer open.
    let (moment, stood) = (json!(rfc3339(t)), out_before["actions"].as_array());
    for (at, entry) in entries.iter().enumerate() {
        let earlier = stood.and_then(|stood| stood.get(at));
        let open = entry["outcome"] == "open";
        let ended = !open && earlier.is_none_or(|earlier| earlier["outcome"] == "open");
        if open != entry["ended_at"].is_null()
            || earlier.is_none() && entry["started_at"] != moment
            || ended && entry["ended_at"] != moment
        {
            return Err("D5: an entry's start or end is not the moment of the task that made it");
        }
    }
    let installed = |version: u64| {
        let completed =
            |e: &Entry| (e.kind, e.version, e.outcome) == ("install", version, "completed");
        rules.actions.iter().any(completed)
    };
    let returned: Vec<bool> = (1..=rules.version()).map(installed).collect();
    let stated: Vec<bool> = (list("versions", "installed_at").iter())
        .map(Value::is_string)
        .collect();
    if stated != returned {
        return Err("a version states an install's return other than where its install returned");
    }
    let moving = rules.running().is_some() && !rules.held();
    let closing = matches!(rules.phase, Some(Phase::Closing(_)));
    read_out_holds(out_after, &open, rules)?;
    let acting_open = |action: &Open| {
        matches!(
            action,
            Open::Lay { .. } | Open::Answer | Open::Apply { .. } | Open::Verify { .. }
        )
    };
    if moving && open.iter().any(acting_open) {
        return Err("T2: an instruction or an action is open under a version not installed");
    }
    let on_target: Vec<&Open> = (open.iter())
        .filter(|a| {
            matches!(
                a,
                Open::Install { .. } | Open::Apply { .. } | Open::Verify { .. }
            )
        })
        .collect();
    let entry = rules.actions.iter().position(|e| e.outcome == "open");
    let expected = entry.map(|at| {
        let (number, version) = (at + 1, rules.actions[at].version);
        match rules.actions[at].kind {
            "install" => Open::Install {
                number,
                version,
                closing,
            },
            "apply" => Open::Apply { number, version },
            _ => Open::Verify {
                number,
                version,
                closing,
            },
        }
    });
    if on_target != expected.iter().collect::<Vec<_>>() {
        return Err("D5: the action open on the target is not the one entry the rules open");
    }
    let staged = matches!(rules.phase, Some(Phase::Application | Phase::Verification));
    let wait = rules.waiting();
    if staged && rules.held() && !rules.due && on_target.is_empty() && wait.is_none() {
        return Err("D5: the application or the verification waits with nothing on the target");
    }
    // The issue's rule, sentences 1 to 3: the next attempt's timer is named exactly where the
    // rules wait, at the moment they give, and at a moment the task has not reached where its
    // driver's step came; the check of the action on the target above keeps it beside none.
    let timed =
        |a: &&Open| matches!(a, Open::Timer { deadline, .. } if *deadline == Deadline::Attempt);
    let reached = wait.is_some_and(|due| due <= t && !rules.due);
    let named: Vec<Open> = open.iter().filter(timed).cloned().collect();
    if named != Vec::from_iter(wait.map(attempt)) || reached {
        return Err("the wait's timer is open other than where the rules wait, or at another time");
    }
    read_before_retry(out_after)?;
    close_fences_then_reads(out_after, after.result())?;
    let changed = acting(out_before) != acting(out_after);
    // The engine's end of a laying's tries at their bound leaves it named to that bound's
    // deadline, whose task lists it, and adds its reason to the laying's entry of `open` alone
    // (issue 154).
    let bounded = matches!(
        event,
        Event::Laid {
            ended: Laying::Outlasted(_),
            ..
        }
    );
    if changed && !bounded && rank(after, out_after) <= rank(before, out_before) {
        return Err("an event moved the update backwards");
    }
    let ended = |open: &[Open]| open.iter().any(|action| ends_of(action).contains(event));
    if ended(&record::open(before)) && ended(&open) && !bounded {
        return Err("the end of an action left the action open");
    }
    if after.answered_by() != rules.counted.as_deref() {
        return Err("A3: the answer that counted last is not the one the rules give");
    }
    if after.accepted_at() != at(0) || after.request() != before.request() {
        return Err("A4: an event moved the acceptance or the request");
    }
    for action in &open {
        if let Open::Timer { deadline, .. } = action {
            if *deadline != Deadline::Attempt && *action != timer(*deadline) {
                return Err("A4: an event moved a due moment");
            }
        }
    }
    if before.result().is_some() && after.result() != before.result() {
        return Err("P6: a fixed result changed");
    }
    let started = rules.actions.iter().any(|e| e.kind == "apply");
    let named = match was.stage() {
        Some(Stage::Assignment) if started => Some(Stage::Application),
        Some(Stage::Application) if !started => Some(Stage::Assignment),
        stage => stage,
    };
    match after.result() {
        Some(Ok(_)) if !matches!(rules.ended, Some(Ok(_))) => {
            return Err("P6: completed with no passed read");
        }
        Some(Err((stage, _))) if before.result().is_none() && Some(*stage) != named => {
            return Err("D6: the result names another stage than the open one, or the assignment");
        }
        ended if ended != rules.ended.as_ref() => {
            return Err("P6: the result is not the one the rules fix");
        }
        _ => {}
    }
    if after.ends() != rules.ends || after.replied() != rules.replied {
        return Err("a stage's or the reply's end is not the one of the task that ended it");
    }
    let running = rules.running().is_some();
    if after.stage() != rules.stage()
        || running != opens(&timer(Deadline::Request))
        || running && t >= at(DEADLINE_SECONDS)
    {
        return Err("a stage runs other than exactly while the task is ahead of the deadline");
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
    let lay = rules.holds().and_then(|name| {
        place(&Open::Lay {
            name: name.to_owned(),
            version: rules.version(),
        })
    });
    let lays = open
        .iter()
        .filter(|a| matches!(a, Open::Lay { .. }))
        .count();
    if running && place(&timer(Deadline::Request)) != Some(0)
        || place(&timer(Deadline::Duty))
            .zip(lay)
            .is_some_and(|(duty, lay)| duty > lay)
    {
        return Err("the request's timer is not named first, or the laying ahead of the duty's");
    }
    let assigning = rules.phase == Some(Phase::Assignment) && rules.held();
    if opens(&Open::Answer) != assigning {
        return Err("an answer is awaited outside the assignment of a held duty, or none in it");
    }
    if rules.phase == Some(Phase::Assignment) {
        if lay.is_some() != (assigning && !rules.laid) || lays != usize::from(lay.is_some()) {
            return Err("the holder's laying is open while its instruction stands, or not");
        }
        if opens(&timer(Deadline::Duty)) == rules.duty_read {
            return Err("A2: the duty's timer is open other than until its deadline is read");
        }
    }
    let applying = open.iter().any(|a| matches!(a, Open::Apply { .. }));
    let reading = open.iter().any(|a| matches!(a, Open::Verify { .. }));
    if applying && rules.counted.is_none() || reading && !started {
        return Err("P8: an application with no answer that counted, or a read with none");
    }
    let closing = matches!(rules.phase, Some(Phase::Closing(_)));
    if closing && !rules.actions.iter().any(|e| e.outcome == "open") {
        return Err("W1: a closing record keeps nothing open, and its word waits for the lead");
    }
    if (after.work_state(), after.may_move()) != rules.work() {
        return Err(W1);
    }
    wakes(before, after)
}

/// Holds that a step from `before` to `after` which changes the summary changes what the record
/// names as well: the driver tells a changed summary in the task that such a change wakes (D1 of
/// the specification of scaling).
fn wakes(before: &Record, after: &Record) -> Result<(), &'static str> {
    match after.summary(0) != before.summary(0) && record::open(after) == record::open(before) {
        true => Err("D1: the summary changed and nothing the record names, which wakes no tell"),
        false => Ok(()),
    }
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
        // A wait whose due moment `t` reached opens its entry at once, as no wait does.
        rules.waits.retain(|(_, due)| *due > t);
        rules.fixed = rules.fixed.filter(|at| *at == t);
        // The text of a listed laying's reason, as `kept` leaves it out of the read-out.
        for (.., reason) in &mut rules.stood {
            *reason = reason.as_ref().map(|_| String::new());
        }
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

/// What a walk that held every rule covered: its nodes, its deliveries, the nodes at a safe
/// pause, each result it fixed, the most applications and the most installs one record holds
/// under one version, how a wait the rules held ended: its entry `opened`, the cause of a
/// further version, or `fixed`, W1's count of the open nodes by their work state and whether
/// they may move, the closes that a message began, and the model with what it counted.
struct Report {
    nodes: usize,
    deliveries: usize,
    paused: Vec<(Record, SystemTime)>,
    /// The distinct read-outs that a walk with messages read in, in the order it reached them.
    texts: Vec<Arc<str>>,
    results: Vec<Ended>,
    applications: usize,
    model: model::Model,
    installs: usize,
    waits: Vec<&'static str>,
    worked: HashMap<(WorkState, bool), usize>,
    /// The closes that a message of a task began, each held against a cancel request behind it.
    kept_closes: usize,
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

/// Walks by `walk` every order of deliveries from the accepted request brought through `course`,
/// each event of it in a task of its own, and holds the rules at each one; the model judges
/// each task of the course as it judges each delivery. Two records that
/// differ in their answers and in the reasons of failed layings alone are one node, so the
/// answers of every order end the walk. The
/// task of a message stays open while the rules hold an answer of it counted with what it made
/// due unopened: a message at the same moment joins that task, and every other delivery stands
/// behind the driver's step, which the walk takes as the workflow's driver does.
fn walk(walk: &Walk, course: &[(Event, SystemTime)]) -> Result<Report, String> {
    let (mut first, mut rules) = (accepted(), Rules::new());
    let mut model = model::Model::default();
    for (event, t) in course {
        let (before, fixed) = (read_out(&first), rules.fixed);
        first = record::task(first, vec![event.clone()], *t);
        let open = rules.ended.is_none();
        rules.read(event, *t);
        rules.drive(*t);
        if open && rules.ended.is_some() {
            rules.fixed = Some(*t);
        }
        if let Err(broken) = model.step((&before, fixed), (event, *t), &read_out(&first)) {
            let behind = t.duration_since(at(0)).unwrap_or_default();
            return Err(format!("the course's {event:?} at {behind:?}: {broken}"));
        }
    }
    let now = course.last().map_or(at(0), |(_, t)| *t);
    let mut nodes: Vec<Node> = vec![(first, now, rules, None)];
    // Each node's key: its read-out with no answers and no failed laying's reason, the moment
    // of its last event and its rules,
    // all with no moment of a past event, which no rule reads ahead: two nodes that differ in
    // those moments alone take the same deliveries to the same ends.
    let mut seen = Seen::default();
    seen.insert(&read_out(&nodes[0].0), now, &nodes[0].2);
    // W1 at the accepted request; `hold` holds it at every record a delivery reaches.
    if (nodes[0].0.work_state(), nodes[0].0.may_move()) != nodes[0].2.work() {
        return Err(W1.to_owned());
    }
    let (mut deliveries, mut next, mut kept_closes) = (0, 0, 0);
    let mut waits = Vec::new();
    let (mut texts, mut held) = (Vec::new(), HashSet::new());
    while next < nodes.len() {
        let (record, now, was, _) = nodes[next].clone();
        let out = seen.keys[next].0.clone();
        // The runtime writes a record behind its task's driver's step, so a node whose task
        // stays open is read in as that step leaves it.
        let written = match was.due {
            true => record::task(record.clone(), Vec::new(), now),
            false => record.clone(),
        };
        read_in_holds(&written, &read_out(&written)).map_err(|rule| trace(&nodes, next, rule))?;
        let text: Option<Arc<str>> = walk.messages.then(|| written.read_out().into());
        texts.extend(text.filter(|text| held.insert(text.clone())));
        // One taken transfer a walk; behind it, the transfers that expect a former version.
        let stale = |expect: u64| was.transfers() < 1 || expect < was.version();
        let message =
            |event: &Event| matches!(event, Event::Answer { .. } | Event::Transfer { .. });
        let mut delivered: Vec<(Event, SystemTime, bool)> =
            (deliveries_of(walk, &record, now, &stale, &was).into_iter())
                .filter(|(event, t)| {
                    !was.due || (message(event) || *event == Event::Cancelled) && *t == now
                })
                .map(|(event, t)| (event, t, false))
                .collect();
        let driven = was.due.then(|| {
            let (record, mut rules) = (record::task(record.clone(), Vec::new(), now), was.clone());
            rules.drive(now);
            if rules.ended.is_some() && was.ended.is_none() {
                rules.fixed = Some(now);
            }
            let behind = deliveries_of(walk, &record, now, &stale, &rules);
            delivered.extend(behind.into_iter().map(|(event, t)| (event, t, true)));
            (read_out(&record), record, rules)
        });
        // The driver's step ends the task of the message that made it due, so the model judges
        // it as the rest of that message's step.
        if let (Some(driven), Some((_, event, _))) = (&driven, &nodes[next].3) {
            if let Err(broken) = model.step((&out, was.fixed), (event, now), &driven.0) {
                let behind = now.duration_since(at(0)).unwrap_or_default();
                let last = format!("the driver's step behind {event:?} at {behind:?}: {broken}");
                return Err(trace(&nodes, next, last));
            }
        }
        let mut awaited: Vec<Event> = record::open(&record).iter().flat_map(ends_of).collect();
        awaited.extend(ends_by_cancel(&record).then_some(Event::Cancelled));
        if let Some((name, version, _)) = was.unnamed.as_ref().filter(|(.., t)| *t == now) {
            awaited.extend(layings(name, *version));
        }
        let entries = out["actions"].as_array().map_or(0, Vec::len);
        for event in alphabet(entries) {
            let after = record::transition(record.clone(), &event, now);
            if !message(&event) && !awaited.contains(&event) && after != record {
                // The model judges the step first, so it names the statement the step breaks.
                let judged = (model::Model::default()).step(
                    (&out, was.fixed),
                    (&event, now),
                    &read_out(&after),
                );
                let waits = "an event the record does not wait for changed it";
                let broken = judged
                    .err()
                    .map_or(waits.to_owned(), |b| format!("{waits}: {b}"));
                let behind = now.duration_since(at(0)).unwrap_or_default();
                let last = format!("{event:?} at {behind:?}: {broken}");
                return Err(trace(&nodes, next, last));
            }
        }
        let mut ahead: Vec<((SystemTime, bool), Rules, Value)> = Vec::new();
        for (event, t, behind) in delivered {
            deliveries += 1;
            let (out, record, was) = match (&driven, behind) {
                (Some(driven), true) => (&driven.0, &driven.1, &driven.2),
                _ => (&out, &record, &was),
            };
            let handled = record::transition(record.clone(), &event, t);
            let mut rules = was.clone();
            rules.read(&event, t);
            // The message read the request's deadline, which ended the duty or began its close: a
            // cancel request behind it in its task changes nothing, by the rules and the record.
            let closed = message(&event) && was.running().is_some() && rules.running().is_none();
            let crossed = closed.then(|| {
                rules.read(&Event::Cancelled, t);
                record::task(handled.clone(), vec![Event::Cancelled], t)
            });
            let after = if message(&event) && rules.due {
                handled
            } else {
                rules.drive(t);
                record::task(handled, Vec::new(), t)
            };
            if let Some(crossed) = crossed {
                if crossed != after {
                    let last = format!("{event:?}, then a cancel request in its task: {KEPT}");
                    return Err(trace(&nodes, next, last));
                }
                kept_closes += usize::from(matches!(rules.phase, Some(Phase::Closing(_))));
            }
            if rules.ended.is_some() && was.ended.is_none() {
                rules.fixed = Some(t);
            }
            // The read-out is a function of the record alone.
            let read;
            let out_after = if after == *record {
                out
            } else {
                read = read_out(&after);
                &read
            };
            let key = (t, was.due);
            if !ahead.iter().any(|(at, ..)| *at == key) {
                let mut due = was.clone();
                due.reckon(t);
                // A timer's end reads the deadlines `t` reaches and decides nothing; the task
                // that takes it lists a laying those deadlines overtook, where its driver's step
                // comes in it.
                let timer = Event::Due(Deadline::Request);
                let reckoned = match was.due {
                    true => record::transition(record.clone(), &timer, t),
                    false => record::task(record.clone(), vec![timer], t),
                };
                let out_due = if reckoned == *record {
                    out.clone()
                } else {
                    read_out(&reckoned)
                };
                ahead.push((key, due, out_due));
            }
            let (_, due, out_due) = ahead.iter().find(|(at, ..)| *at == key).expect("kept");
            let delivery = (&event, t);
            if let Err(broken) = model.step((out, was.fixed), delivery, out_after) {
                let behind = t.duration_since(at(0)).unwrap_or_default();
                return Err(trace(
                    &nodes,
                    next,
                    format!("{event:?} at {behind:?}: {broken}"),
                ));
            }
            if let Err(rule) = hold(
                (record, out),
                was,
                delivery,
                (&after, out_after),
                &rules,
                (due, out_due),
            ) {
                let behind = t.duration_since(at(0)).unwrap_or_default();
                let last = format!("{event:?} at {behind:?}: {rule}");
                return Err(trace(&nodes, next, last));
            }
            let cause = match rules.versions.last() {
                _ if was.waiting().is_none() || rules.waiting().is_some() => None,
                Some((_, cause)) if rules.version() > was.version() => Some(*cause),
                _ if rules.ended.is_some() => Some("fixed"),
                _ => Some("opened"),
            };
            waits.extend(cause.filter(|cause| !waits.contains(cause)));
            if seen.insert(out_after, t, &rules) {
                nodes.push((after, t, rules, Some((next, event, t))));
            } else if !walk.messages {
                // The key leaves out the moments of past events, which the read-in reads: a retry
                // behind a read of unknown end at 15 s, itself behind the retry's due moment,
                // merges into the node of that course with the read's end at 10 s. A walk that
                // sends messages merges far more, and holds the read-in at its nodes alone.
                read_in_holds(&after, out_after).map_err(|rule| {
                    let behind = t.duration_since(at(0)).unwrap_or_default();
                    trace(&nodes, next, format!("{event:?} at {behind:?}: {rule}"))
                })?;
            }
        }
        next += 1;
    }
    let mut results: Vec<Ended> = Vec::new();
    let (mut applications, mut installs) = (0, 0);
    let mut worked = HashMap::new();
    for (record, _, rules, _) in &nodes {
        // A result names its read's evidence, which the walk numbers by its entry.
        let ended = record.result().map(|ended| match ended.clone() {
            Ok(read) => Ok(unnumbered(&read)),
            Err((stage, Some(Stated::Applied(read)))) => {
                Err((stage, Some(Stated::Applied(unnumbered(&read)))))
            }
            Err((stage, Some(Stated::Absent(read)))) => {
                Err((stage, Some(Stated::Absent(unnumbered(&read)))))
            }
            other => other,
        });
        if let Some(ended) = ended.filter(|ended| !results.contains(ended)) {
            results.push(ended);
        }
        if let Some(word) = record.work_state() {
            *worked.entry((word, record.may_move())).or_insert(0) += 1;
        }
        for version in 1..=rules.version() {
            let under = |kind: &str| {
                let entries = rules.actions.iter();
                let counted = |e: &&Entry| e.kind == kind && e.version == version;
                entries.filter(counted).count()
            };
            applications = applications.max(under("apply"));
            installs = installs.max(under("install"));
        }
    }
    let paused = (nodes.iter())
        .filter(|(record, ..)| record::safe_pause(record).is_ok())
        .map(|(record, t, ..)| (record.clone(), *t))
        .collect();
    Ok(Report {
        nodes: nodes.len(),
        deliveries,
        paused,
        texts,
        results,
        applications,
        model,
        installs,
        waits,
        worked,
        kept_closes,
    })
}

/// Each result a failed application or verification can name, and those of the two ends a walk
/// reaches: the read that completed the update, with the change present or a passed
/// verification with no finding, and the failed assignment.
fn results() -> Vec<Ended> {
    let mut ends = vec![
        Ok(evidence("present")),
        Ok(evidence("passed")),
        Err((Stage::Assignment, None)),
    ];
    for stage in [Stage::Application, Stage::Verification] {
        for stated in [
            Stated::Applied(evidence("present")),
            Stated::Absent(evidence("absent")),
            Stated::Unread,
        ] {
            ends.push(Err((stage, Some(stated))));
        }
    }
    ends.sort_by_key(|ended| format!("{ended:?}"));
    ends
}

/// Group 1: every order of deliveries holds the rules and the model of the two transitions
/// (`transitions/model.rs`), the model counts every state and kind of step above 0, and the walk
/// reaches each end the rules name, so no rule holds for want of a record that reaches it.
#[test]
fn every_order_of_events_holds_the_rules() {
    let report = every_order();
    eprintln!(
        "the walk: {} nodes, {} deliveries, {} nodes at a safe pause, waits ended by {:?}",
        report.nodes,
        report.deliveries,
        report.paused.len(),
        report.waits
    );
    // A wait behind a read of absent in the verification ends by its entry, by a transfer, and
    // by the result that the request's deadline fixes over it.
    for cause in ["opened", "transfer", "fixed"] {
        assert!(report.waits.contains(&cause), "no wait ended by {cause}");
    }
    let counted = report
        .model
        .counted()
        .unwrap_or_else(|zero| panic!("{zero}"));
    eprintln!("the model counted {counted}");
    // W1: each count fails at 0, so the walk reaches every word that a record at this base
    // reaches, open records that may move and that may not, an assignment whose own deadline
    // a task read, and a moving duty whose install's attempts are spent, which keeps timers
    // alone open, as a duty does that waits for its next attempt.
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
    let mut reached = report.results.clone();
    reached.sort_by_key(|ended| format!("{ended:?}"));
    assert_eq!(reached, results());
    let closes = report.kept_closes;
    eprintln!("closes that a message began, held against a cancel request: {closes}");
    assert!(closes > 0, "no message of the walk began a close");
    assert!(!report.paused.is_empty(), "the walk reaches a safe pause");
}

/// The walk of every order of events, which two tests read and one run of it makes.
fn every_order() -> &'static Report {
    static REPORT: OnceLock<Report> = OnceLock::new();
    REPORT.get_or_init(|| {
        let walk = Walk {
            messages: true,
            moments: moments(),
            retries: false,
        };
        self::walk(&walk, &[]).unwrap_or_else(|broken| panic!("{broken}"))
    })
}

/// The entries of the read-out's list `field`.
fn entries<'a>(out: &'a Value, field: &str) -> &'a [Value] {
    out[field].as_array().map_or(&[], Vec::as_slice)
}

/// The record that a task at `t` leaves of `record` with `events` and a cancel request. Holds it to
/// what the same task leaves at the request's deadline with no such request (issue 185), but for
/// the moments, the answers and the reasons of the layings ([`same`]), and to its read-in.
fn cancelled(record: &Record, mut events: Vec<Event>, t: SystemTime) -> Result<Record, String> {
    let due = record::task(record.clone(), events.clone(), at(DEADLINE_SECONDS));
    events.push(Event::Cancelled);
    let ended = record::task(record.clone(), events, t);
    // The moment of an install's return counts as there or not.
    let unmarked = |record: &Record| {
        let mut out = read_out(record);
        let versions = out["versions"].as_array_mut().into_iter().flatten();
        for returned in versions.filter_map(|v| v.get_mut("installed_at")) {
            *returned = true.into();
        }
        out
    };
    let (out, out_due) = (unmarked(&ended), unmarked(&due));
    let whole = |r: &Record| (r.stage(), r.result().cloned(), r.replied(), record::open(r));
    if !same(&out, &out_due, true) || whole(&ended) != whole(&due) {
        return Err(format!(
            "a cancel request at {t:?} leaves {out:#}\nand the deadline {out_due:#}"
        ));
    }
    read_in_holds(&ended, &read_out(&ended))?;
    Ok(ended)
}

/// `before` behind one task of `events` at `t`, a step of a resumed record, held to [`wakes`].
fn told_step(before: &Record, events: Vec<Event>, t: SystemTime) -> Result<Record, String> {
    let after = record::task(before.clone(), events, t);
    let behind = t.duration_since(at(0)).unwrap_or_default();
    wakes(before, &after).map_err(|rule| format!("at {behind:?}: {rule}"))?;
    Ok(after)
}

/// The checkpoint of a safe pause of the walk as a resume starts from it: its read-out, the
/// moment `now` the walk reached it at, which its workflow starts at, and the moment `first` of
/// that workflow's first task.
struct Resumption<'a> {
    text: &'a str,
    set: &'a Value,
    now: SystemTime,
    first: SystemTime,
}

impl Resumption<'_> {
    /// Whether the first task stands behind the request's deadline, so the duty closes.
    fn late(&self) -> bool {
        self.first >= at(DEADLINE_SECONDS)
    }

    /// The version the resume raises, its holder and its cause, by the first task's time: the
    /// close's behind the request's deadline; the handoff's behind the duty's, where the set's
    /// `open` still holds the duty's timer and another than the successor holds; else the
    /// resume's own, for the holder that stands.
    fn raise(&self) -> (u64, Value, &'static str) {
        let duty = |item: &Value| item["deadline"] == "duty";
        let unread = entries(self.set, "open").iter().any(duty);
        let holder = &self.set["holder"];
        let version = self.set["authority_version"].as_u64().expect("a version") + 1;
        match self.first {
            t if t >= at(DEADLINE_SECONDS) => (version, Value::Null, "close"),
            t if t >= at(DUTY_SECONDS) && unread && *holder != SUCCESSOR => {
                (version, SUCCESSOR.into(), "deadline")
            }
            _ => (version, holder.clone(), "resume"),
        }
    }

    /// The holder and the cause of the further version that a task at `t`, behind the first,
    /// brings once an install behind the resume has returned: the close's, the handoff's where
    /// no task had read the duty's deadline, or none.
    fn further(&self, t: SystemTime) -> Option<(Value, &'static str)> {
        let (_, holder, cause) = self.raise();
        let duty = |item: &Value| item["deadline"] == "duty";
        let unread = entries(self.set, "open").iter().any(duty) && cause == "resume";
        let hands = unread && self.first < at(DUTY_SECONDS) && t >= at(DUTY_SECONDS);
        match (t >= at(DEADLINE_SECONDS), hands && holder != SUCCESSOR) {
            (true, _) => Some((Value::Null, "close")),
            (false, true) => Some((SUCCESSOR.into(), "deadline")),
            _ => None,
        }
    }

    /// The name whose answer counted last in the set.
    fn counted(&self) -> Option<String> {
        let answers = entries(self.set, "answers").iter().rev();
        let mut counted = answers.filter(|answer| answer["verdict"] == "counted");
        counted
            .next()
            .map(|a| a["name"].as_str().expect("a name").to_owned())
    }

    /// Holds of `record`, which the resume reached, what every record of it keeps: the set's
    /// request, acceptance, successor and entries, one version more and the two entries behind
    /// the set's, the timers' due moments, and nothing open beside the two deadlines' timers but
    /// `named`, the wait's timer among them where it waits; and that its read-out reads in as
    /// itself.
    fn keeps(&self, record: &Record, named: &[Open]) -> Result<(), String> {
        let text = record.read_out();
        let out: Value = serde_json::from_str(&text).expect("one JSON object");
        for field in ["request", "accepted_at", "successor"] {
            if out[field] != self.set[field] {
                return Err(format!("{field} is not the set's"));
            }
        }
        let (version, holder, cause) = self.raise();
        let behind = |field: &str| {
            let kept = entries(self.set, field);
            let entries = entries(&out, field);
            let starts = entries.starts_with(kept);
            starts
                .then(|| entries[kept.len()..].to_vec())
                .ok_or(format!("{field} lost an entry"))
        };
        for field in ["instructions", "answers"] {
            behind(field)?;
        }
        let raised = behind("versions")?;
        let taken = json!([version, holder, cause, rfc3339(self.first)]);
        let stated = |v: &Value| json!([v["version"], v["holder"], v["cause"], v["at"]]);
        if raised.iter().map(stated).collect::<Vec<_>>() != [taken] {
            return Err(format!(
                "the raise is not one version {version} by {cause}: {raised:?}"
            ));
        }
        let actions = behind("actions")?;
        let start = Value::from(rfc3339(self.now));
        let (left, install) = (&actions[0], &actions[1]);
        let unknown = json!([
            "apply",
            self.set["holder"],
            version - 1,
            start,
            start,
            "unknown"
        ]);
        let fields = [
            "kind",
            "holder",
            "version",
            "started_at",
            "ended_at",
            "outcome",
        ];
        if json!(fields.map(|field| &left[field])) != unknown || !left["evidence"].is_null() {
            return Err(format!("the entry of unknown end is another: {left}"));
        }
        if (&install["kind"], &install["version"]) != (&"install".into(), &version.into()) {
            return Err(format!(
                "the raised version's install does not come next: {install}"
            ));
        }
        let open = record::open(record);
        let timers = |item: &&Open| matches!(item, Open::Timer { .. });
        let kept = |item: &Open| [timer(Deadline::Duty), timer(Deadline::Request)].contains(item);
        let moved = |item: &Open| !kept(item) && !named.contains(item);
        if open.iter().filter(timers).any(moved) {
            return Err("a deadline is not the acceptance's".to_owned());
        }
        let named_now: Vec<Open> = open.iter().filter(|item| !kept(item)).cloned().collect();
        if named_now != named {
            return Err(format!("it names {named_now:?}, and not {named:?} alone"));
        }
        let read = Record::read_in(&text).map_err(|e| format!("it does not read in: {e}"))?;
        match read.read_out() == text && kept_open(&read) == kept_open(record) {
            true => Ok(()),
            false => Err("it reads in as another".to_owned()),
        }
    }

    /// Holds `record` to the end of the resume with no reply: closed, with no result.
    fn silent(&self, record: &Record) -> Result<(), String> {
        self.keeps(record, &[])?;
        match (record.stage(), record.result(), record.replied()) {
            (None, None, None) => Ok(()),
            ended => Err(format!("it left more than a closed record: {ended:?}")),
        }
    }

    /// Delivers each taker of a further version to `first`, whose install `number` is open: a
    /// transfer to each name, and a task at each later deadline. None takes one while that
    /// install is open; behind them its refusal ends the duty with no reply, its return brings
    /// the version that the task's time asks for, a failure waits a second for its retry, which
    /// the task at that moment opens, and an end of unknown end is tried again at once; at the
    /// request's deadline each end but the return is the end with no reply.
    fn waits(&self, first: &Record, number: usize) -> Result<(), String> {
        let (version, _, _) = self.raise();
        let open = |number, version, closing| {
            vec![Open::Install {
                number,
                version,
                closing,
            }]
        };
        for t in [self.first, at(DUTY_SECONDS), at(DEADLINE_SECONDS)] {
            if t < self.first {
                continue;
            }
            let takers = NAMES.iter().map(|to| transfer(to, version)).collect();
            let held = told_step(first, takers, t)?;
            let kept = |e: String| format!("a taker at {t:?}: {e}");
            self.keeps(&held, &open(number, version, false))
                .map_err(kept)?;
            // A cancel request waits for the end of the install, as the request's deadline does.
            if cancelled(&held, Vec::new(), t).map_err(kept)? != held {
                return Err(kept("a cancel request over the open install".to_owned()));
            }
            for ended in acts() {
                let ended = own_act(ended, number);
                let end = vec![installed(number, ended.clone())];
                let after = told_step(&held, end.clone(), t)?;
                cancelled(&held, end, t).map_err(kept)?;
                let late = t >= at(DEADLINE_SECONDS);
                match (&ended, self.further(t)) {
                    (Acted::Completed(_), Some((holder, cause))) => {
                        let out = read_out(&after);
                        let taken = entries(&out, "versions").last().expect("a version");
                        let stated = json!([taken["version"], taken["holder"], taken["cause"]]);
                        let named: Vec<Open> = record::open(&after)
                            .into_iter()
                            .filter(|item| !matches!(item, Open::Timer { .. }))
                            .collect();
                        if stated != json!([version + 1, holder, cause])
                            || named != open(number + 1, version + 1, late)
                        {
                            return Err(kept(format!("its return brings {stated} and {named:?}")));
                        }
                        read_in_holds(&after, &out).map_err(kept)?;
                    }
                    (Acted::Completed(_), None) => {
                        let read = Open::Verify {
                            number: number + 1,
                            version,
                            closing: false,
                        };
                        self.keeps(&after, &[read]).map_err(kept)?;
                    }
                    (Acted::Refused(_), _) | (_, Some((_, "close"))) => {
                        self.silent(&after).map_err(kept)?;
                    }
                    (Acted::Failed(_), _) => {
                        // A retry opens at its due moment, and none at or behind the request's
                        // deadline, which ends the duty where no install is open.
                        let due = t + Duration::from_secs(1);
                        self.keeps(&after, &[attempt(due)]).map_err(kept)?;
                        self.silent(&cancelled(&after, Vec::new(), t).map_err(kept)?)
                            .map_err(kept)?;
                        let again = told_step(&after, Vec::new(), due)?;
                        match due >= at(DEADLINE_SECONDS) {
                            true => self.silent(&again),
                            false => self.keeps(&again, &open(number + 1, version, false)),
                        }
                        .map_err(kept)?
                    }
                    _ => self
                        .keeps(&after, &open(number + 1, version, false))
                        .map_err(kept)?,
                }
            }
        }
        Ok(())
    }

    /// Drives the resume from its first task by every end of its install and its read, and holds
    /// each record and each result to the note's D8 and to what the maintainers ruled on
    /// `answered_by`.
    fn holds(&self) -> Result<(), String> {
        let set = Record::read_in(self.text).map_err(|e| e.to_string())?;
        let (version, holder, _) = self.raise();
        let (number, closing) = (entries(self.set, "actions").len() + 2, self.late());
        let install = Open::Install {
            number,
            version,
            closing,
        };
        // An answer under the checkpoint's version meets the raise in the first task.
        let old = answer_as(
            self.set["holder"].as_str().unwrap_or(OWNER),
            Some(version - 1),
        );
        let start = set.resume(self.now)?;
        // Ahead of the raise a cancel request takes the close's version, also behind an answer
        // whose reading of the deadlines took another one in the same task.
        for message in [None, Some(old.clone())] {
            cancelled(&start, message.into_iter().collect(), self.first)?;
        }
        let first = told_step(&start, Vec::new(), self.first)?;
        self.keeps(&first, std::slice::from_ref(&install))?;
        let met = told_step(&first, vec![old], self.first)?;
        if met.stage() != first.stage() || met.answered_by() != first.answered_by() {
            return Err("an answer under the checkpoint's version counted".to_owned());
        }
        let end = |record: &Record, event| told_step(record, vec![event], self.first);

        if !closing {
            self.waits(&first, number)?;
        }

        let refused = |end: &Acted| matches!(end, Acted::Refused(_));
        let returned = |end: &Acted| matches!(end, Acted::Completed(_));
        for ended in acts() {
            if refused(&ended) || closing && !returned(&ended) {
                let stale = end(&first, installed(number, own_act(ended, number)))?;
                self.silent(&stale)?;
            }
        }

        let returned = Acted::Completed(numbered(&application(), number));
        let reading = end(&first, installed(number, returned))?;
        let verify = |number| Open::Verify {
            number,
            version,
            closing,
        };
        self.keeps(&reading, &[verify(number + 1)])?;
        cancelled(&reading, Vec::new(), self.first)?;
        // A read that ended `failed` with no finding is made again a second behind its end.
        let due = self.first + Duration::from_secs(1);
        let early = answer_as(holder.as_str().unwrap_or(OWNER), Some(version));
        if end(&reading, early)?.answered_by() != reading.answered_by() {
            return Err("an answer counted ahead of the read".to_owned());
        }
        for (n, read) in reads().into_iter().enumerate() {
            let found = states(&read);
            let failed_read = matches!(read, Read::Failed(_));
            let read = own_read(read, number + 1);
            let evidence = numbered(
                &evidence(["present", "passed", "absent"][n.min(2)]),
                number + 1,
            );
            let after = end(&reading, verified(number + 1, read.clone()))?;
            cancelled(&reading, vec![verified(number + 1, read)], self.first)?;
            // A laying is listed by a task behind the moment that named it alone.
            cancelled(&after, Vec::new(), due)?;
            let failed = |stated: Stated| match self.counted() {
                Some(_) => Err((Stage::Application, Some(stated))),
                None => Err((Stage::Assignment, None)),
            };
            let reply = |ended: Ended| {
                let answered_by = self.counted();
                vec![Open::Reply { answered_by, ended }]
            };
            let awaits = || {
                let name = holder.as_str().expect("a holder").to_owned();
                vec![Open::Lay { name, version }, Open::Answer]
            };
            let named = match (found, closing) {
                (Some("present"), true) => reply(failed(Stated::Applied(evidence.clone()))),
                (Some(_), true) => reply(failed(Stated::Absent(evidence.clone()))),
                (None, true) => reply(failed(Stated::Unread)),
                (Some("present"), false) if self.counted().is_some() => reply(Ok(evidence)),
                (Some(_), false) => awaits(),
                (None, false) if failed_read => vec![attempt(due)],
                (None, false) => vec![verify(number + 2)],
            };
            self.keeps(&after, &named)
                .map_err(|e| format!("behind {found:?}: {e}"))?;
            if named == [attempt(due)] {
                // The task at that moment opens the read, or takes the version that a deadline
                // inside the wait brings, since the install has returned.
                let again = told_step(&after, Vec::new(), due)?;
                let behind = |e| format!("behind the wait for the read: {e}");
                match self.further(due) {
                    None => self.keeps(&again, &[verify(number + 2)]).map_err(behind)?,
                    Some((holder, cause)) => {
                        let out = read_out(&again);
                        let taken = entries(&out, "versions").last().expect("a version");
                        let stated = json!([taken["version"], taken["holder"], taken["cause"]]);
                        if stated != json!([version + 1, holder, cause]) {
                            return Err(behind(format!("it takes {stated}")));
                        }
                        // No laying was named ahead of the read, so the deadline lists none.
                        if entries(&out, "instructions") != entries(self.set, "instructions") {
                            return Err(behind("it lists a laying".to_owned()));
                        }
                        read_in_holds(&again, &out).map_err(behind)?;
                    }
                }
            }
            if after.stage().is_some() && found.is_some() {
                let ended = told_step(&after, Vec::new(), at(DEADLINE_SECONDS))?;
                let silent = failed(Stated::Absent(numbered(
                    &self::evidence("absent"),
                    number + 1,
                )));
                if ended.result() != Some(&silent) {
                    return Err(format!("with no answer it ends {:?}", ended.result()));
                }
            }
        }
        Ok(())
    }
}

/// Group 7, the walk across a resume (P3 and P6): from every safe pause that the walk of every
/// order of events reaches with its duty open, and from two more, a duty behind a transfer whose
/// three installs failed, with an answer counted ahead of it and with none, the record read out,
/// read in and started as a resume, with its first task at the pause's own moment, at the duty's
/// deadline and at the request's. It keeps the set's request, acceptance, successor and entries;
/// raises one version, the resume's own, the handoff's or the close's; names the install alone,
/// then the read alone, and no application or answer ahead of a read that states the change;
/// gives each result the ruling on `answered_by` gives; closes with no result behind a refused
/// install, and behind a close's that did not return; takes no further version for a transfer or
/// a deadline that comes while that install is open (`Resumption::waits`); and reads in as itself
/// at each step, and no step changes the summary alone ([`wakes`]).
/// A cancel request in a task of it leaves what the request's deadline leaves there
/// (`cancelled`): ahead of the raise, over the open install, at each end of it, in the wait behind
/// a failed one, over the read and behind each end of it. A closed pause starts nothing. Each raise is met, over a set with a counted
/// answer and one with none, and over one whose installs are spent and one that awaits an answer.
/// Rejects a resume that arms the deadlines anew, an application with no read, a reply behind a
/// refused install, a raise over spent installs that the read-in does not take, and a cancel
/// request that is lost over an open install or takes a version behind the resume's own.
#[test]
fn a_resume_from_every_safe_pause_installs_then_reads_ahead_of_all_else() {
    // The first install of the version opens at 1 s and each ends as it opens, so the second
    // opens at 2 s, a second behind the first, and the third at 4 s, two behind the second.
    let behind = |history: &[Event], number: usize| {
        let record = (history.iter().cloned()).fold(accepted(), |record, event| {
            record::task(record, vec![event], at(1))
        });
        let spent = (number..number + ATTEMPTS).zip([1, 2, 4]);
        let record = spent.fold(record, |record, (n, seconds)| {
            let opened = record::task(record, Vec::new(), at(seconds));
            record::task(opened, vec![installed(n, Acted::Failed(None))], at(seconds))
        });
        (record, at(4))
    };
    let spent = [
        behind(&[laid(OWNER, 1, true), transfer(STRANGER, 1)], 1),
        behind(
            &[
                laid(OWNER, 1, true),
                answer(OWNER),
                transfer(SUCCESSOR, 1),
                installed(2, Acted::Completed(application())),
                verified(3, reads()[2].clone()),
                transfer(STRANGER, 2),
            ],
            4,
        ),
    ];
    let mut met: HashMap<(&str, bool, bool), usize> = HashMap::new();
    for (record, now) in every_order().paused.iter().chain(&spent) {
        let (text, set) = (record.read_out(), read_out(record));
        if record.stage().is_none() {
            assert!(record.clone().resume(*now).is_err(), "it started: {set}");
            continue;
        }
        // The driver's step of an answer's own task opens its application, so no read-out shows
        // the record between the two, and the read-in refuses its text.
        if record.stage() == Some(Stage::Application) {
            assert!(Record::read_in(&text).is_err(), "it reads in: {set}");
            continue;
        }
        for first in [*now, at(DUTY_SECONDS), at(DEADLINE_SECONDS)] {
            if first < *now {
                continue;
            }
            let resumption = Resumption {
                text: &text,
                set: &set,
                now: *now,
                first,
            };
            let behind = first.duration_since(at(0)).unwrap_or_default();
            let held = resumption.holds();
            held.unwrap_or_else(|e| panic!("the first task at {behind:?}: {e}\n{set:#}"));
            let counted = resumption.counted().is_some();
            let spent = set["state"] == "moving";
            let raise = (resumption.raise().2, counted, spent);
            *met.entry(raise).or_default() += 1;
        }
    }
    eprintln!("the resumes by cause, by a counted answer and by spent installs: {met:?}");
    for cause in ["resume", "deadline", "close"] {
        for (counted, spent) in [(true, true), (true, false), (false, true), (false, false)] {
            let raise = (cause, counted, spent);
            assert!(met.contains_key(&raise), "no {raise:?}");
        }
    }
}

/// Walks every order of the ends behind `course`, with no message, at 10 and 15 seconds, where
/// the next attempt behind a failed one opens, ahead of the request's deadline and at it, and at
/// each wait's due moment, the ends that leave the target uncertain among them, a read's that state
/// no presence by its one with no report, and holds the rules at each delivery.
fn ends_behind(course: &[(Event, SystemTime)]) -> Report {
    let walk = Walk {
        messages: false,
        moments: vec![
            at(10),
            at(15),
            ahead(DEADLINE_SECONDS),
            at(DEADLINE_SECONDS),
        ],
        retries: true,
    };
    self::walk(&walk, course).unwrap_or_else(|broken| panic!("{broken}"))
}

/// Group 1, the attempts: from the owner's counted answer every order of the ends, with no
/// message, ahead of the request's deadline and at it, a read's that state no presence by its
/// one with no report, holds the rules, reaches a record whose attempts of an application under
/// its version are spent, and each result of a failed application or verification. Rejects an
/// application or a read past its count, and a count that the deadline or a read of the change
/// ends early.
#[test]
fn every_order_of_the_ends_behind_the_counted_answer_holds_the_rules() {
    let course = [(laid(OWNER, 1, true), at(0)), (answer(OWNER), at(0))];
    let report = ends_behind(&course);
    eprintln!(
        "the walk of the attempts: {} nodes, {} deliveries, waits ended by {:?}",
        report.nodes, report.deliveries, report.waits
    );
    for cause in ["opened", "fixed"] {
        assert!(report.waits.contains(&cause), "no wait ended by {cause}");
    }
    assert_eq!(report.applications, ATTEMPTS);
    let mut reached = report.results;
    reached.sort_by_key(|ended| format!("{ended:?}"));
    let behind = |ended: &Ended| !matches!(ended, Err((Stage::Assignment, _)));
    assert_eq!(
        reached,
        results().into_iter().filter(behind).collect::<Vec<_>>()
    );
}

/// Group 1, a course that fixes the result: a task at the request's deadline fails the
/// assignment with the owner's laying still out, and the walk from there, in that task and
/// behind it, holds the rules and the model, which admits that laying's end to the closed duty
/// in the task of the fix by the moment the course's task fixed it at. Rejects a walk that
/// keeps no moment of a fix its course made.
#[test]
fn every_order_behind_a_course_that_fixed_the_result_holds_the_rules() {
    let walk = Walk {
        messages: true,
        moments: vec![at(DEADLINE_SECONDS)],
        retries: false,
    };
    let course = [(Event::Due(Deadline::Request), at(DEADLINE_SECONDS))];
    let report = self::walk(&walk, &course).unwrap_or_else(|broken| panic!("{broken}"));
    eprintln!(
        "the walk behind the fix: {} nodes, {} deliveries",
        report.nodes, report.deliveries
    );
    assert_eq!(report.results, [Err((Stage::Assignment, None))]);
}

/// Group 1, the attempts of an install: the owner's answer counts and a transfer to the
/// successor comes over the open application, whose entry ends `unknown`; from there every order
/// of the ends, with no message, holds the rules. The two walks above deliver an install's
/// failure and its end with no report in a close alone; here they reach the install of version
/// 2: it is attempted again to its count and then leaves the duty moving to the request's
/// deadline (D4, D5), under version 2 nothing but its install starts until one returned (T2),
/// and the read behind the application of unknown end comes behind that return (E1). The walk
/// reaches a record whose installs under version 2 are spent, the update completed by the read
/// behind the install, and each result of a failed application. Rejects a read ahead of a due
/// install, an install past its count, and a spent install that ends the duty ahead of the
/// request's deadline.
#[test]
fn every_order_of_the_ends_behind_a_transfer_over_the_application_holds_the_rules() {
    let course = [
        (laid(OWNER, 1, true), at(0)),
        (answer(OWNER), at(0)),
        (transfer(SUCCESSOR, 1), at(1)),
    ];
    let report = ends_behind(&course);
    eprintln!(
        "the walk of the installs: {} nodes, {} deliveries, waits ended by {:?}",
        report.nodes, report.deliveries, report.waits
    );
    // A wait behind a failed install ends by its entry, and by the close that the request's
    // deadline takes over the application of unknown end.
    for cause in ["opened", "close"] {
        assert!(report.waits.contains(&cause), "no wait ended by {cause}");
    }
    assert_eq!(report.installs, ATTEMPTS);
    let mut reached = report.results;
    reached.sort_by_key(|ended| format!("{ended:?}"));
    let behind = |ended: &Ended| match ended {
        Ok(read) => *read == evidence("present"),
        Err((stage, _)) => *stage == Stage::Application,
    };
    assert_eq!(
        reached,
        results().into_iter().filter(behind).collect::<Vec<_>>()
    );
}

/// Group 1, the attempts under a later version: behind the owner's application of unknown end
/// that the install of version 2 fenced and a read found absent, the successor's answer counts
/// under version 2; from there every order of the ends, with no message, holds the rules. The
/// successor's applications have a count of their own (D5: under each version), and behind one
/// of them that ends `unknown`, which the install of its own version does not fence, a read of
/// absent opens no further application: the duty closes (E1, E2). The walk reaches a record of
/// as many applications under version 2 as a version allows, and each result of a failed
/// application or verification. Rejects a count of attempts across versions, and a fence by
/// the install of the application's own version.
#[test]
fn every_order_of_the_ends_behind_the_successors_counted_answer_holds_the_rules() {
    let course = [
        (laid(OWNER, 1, true), at(0)),
        (answer(OWNER), at(0)),
        (transfer(SUCCESSOR, 1), at(1)),
        (installed(2, Acted::Completed(application())), at(2)),
        (verified(3, reads()[2].clone()), at(3)),
        (laid(SUCCESSOR, 2, true), at(3)),
        (answer_as(SUCCESSOR, Some(2)), at(4)),
    ];
    let report = ends_behind(&course);
    eprintln!(
        "the walk of the attempts under version 2: {} nodes, {} deliveries, waits ended by {:?}",
        report.nodes, report.deliveries, report.waits
    );
    assert_eq!(report.applications, ATTEMPTS);
    let mut reached = report.results;
    reached.sort_by_key(|ended| format!("{ended:?}"));
    let behind = |ended: &Ended| !matches!(ended, Err((Stage::Assignment, _)));
    assert_eq!(
        reached,
        results().into_iter().filter(behind).collect::<Vec<_>>()
    );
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
/// the first task too, and that version carries the moment of the task, here the due moment:
/// the owner's answer counts for nothing, and the duty moves, with the
/// install of version 2 open and nothing laid. The successor's answer in that task is refused
/// as well, since the install has not returned; behind its return the successor's instruction is
/// laid and its answer counts. The failed end of the owner's laying in the handoff's task comes
/// last, and counts for nothing, since the record no longer names that laying. Rejects an
/// answer taken ahead of a due handoff, a handoff that raises no version or stamps it with
/// another moment, an end read ahead of the handoff, and a version that takes an instruction or
/// an answer ahead of its install.
#[test]
fn a_task_at_the_duty_deadline_hands_the_duty_on_ahead_of_its_answers_and_ends() {
    let task = |events| record::task(accepted(), events, at(DUTY_SECONDS));
    let install = Open::Install {
        number: 1,
        version: 2,
        closing: false,
    };
    for owner in [
        task(vec![answer(OWNER), Event::Due(Deadline::Duty)]),
        task(vec![answer(OWNER)]),
    ] {
        assert_eq!(owner.answered_by(), None);
        assert_eq!((owner.holder(), owner.version()), (Some(SUCCESSOR), 2));
        // The acceptance, 1,000,000.25 seconds behind 1970, and 20 seconds more, by hand.
        let taken = &read_out(&owner)["versions"][1];
        assert_eq!(taken["at"], "1970-01-12T13:47:00.250Z");
        assert!(record::open(&owner).contains(&install));
        assert!(!record::open(&owner).contains(&lay(SUCCESSOR, 2)));
        assert_eq!(read_out(&owner)["state"], "moving");
    }
    let moving = task(vec![Event::Due(Deadline::Duty), answer(SUCCESSOR)]);
    assert_eq!(moving.answered_by(), None);
    let installed = Event::Installed {
        number: 1,
        ended: Acted::Completed(application()),
    };
    let held = record::transition(moving, &installed, at(21));
    assert!(record::open(&held).contains(&lay(SUCCESSOR, 2)));
    let out = read_out(&held);
    assert_eq!(out["state"], "held");
    assert_eq!(out["versions"][1]["installed_at"], rfc3339(at(21)));
    let successor = record::task(held, vec![answer(SUCCESSOR)], at(21));
    assert_eq!(successor.answered_by(), Some(SUCCESSOR));
    let apply = Open::Apply {
        number: 2,
        version: 2,
    };
    assert!(record::open(&successor).contains(&apply));
    let unlaid = task(vec![laid(OWNER, 1, false), Event::Due(Deadline::Duty)]);
    assert_eq!(unlaid.result(), None);
    assert!(record::open(&unlaid).contains(&install));
}

/// Group 2: an answer in a task while the present version's install has not returned is refused
/// by the first rule that tells its sender the next step. In another name than the holder's it
/// is refused as the holder's duty, since no return of the install lets it count, and so once the
/// install's attempts are spent; in the holder's own name it is refused by the install, behind
/// whose return the same answer counts. Rejects the install's reason given to a former holder,
/// who reads it, waits for the install and answers again for nothing.
#[test]
fn an_answer_while_the_duty_moves_is_refused_by_its_name_ahead_of_the_install() {
    let moving = record::task(accepted(), vec![transfer(STRANGER, 1)], at(1));
    assert_eq!(read_out(&moving)["state"], "moving");
    let spent =
        [(1, 2), (2, 4), (3, 7)]
            .into_iter()
            .fold(moving.clone(), |record, (number, seconds)| {
                let waited = record::task(record, vec![], at(seconds - 1));
                let failed = installed(number, Acted::Failed(None));
                record::task(waited, vec![failed], at(seconds))
            });
    let reason = |record: &Record, event: Event| {
        let judged = record::task(record.clone(), vec![event], at(8));
        assert_eq!(judged.answered_by(), None);
        let out = read_out(&judged);
        answers_of(&out)[0]["reason"].as_str().map(str::to_owned)
    };
    let unreturned = "the duty moves to version 2, whose install has not returned";
    let failed = "the install of version 2 failed; a transfer, the handoff or the request's \
                  deadline moves the duty on";
    for (record, own) in [(&moving, unreturned), (&spent, failed)] {
        for former in [answer_as(OWNER, Some(1)), answer(OWNER)] {
            assert_eq!(
                reason(record, former).as_deref(),
                Some("the duty is noor's")
            );
        }
        assert_eq!(
            reason(record, answer_as(STRANGER, Some(2))).as_deref(),
            Some(own)
        );
    }
    let held = record::task(
        moving,
        vec![installed(1, Acted::Completed(application()))],
        at(8),
    );
    let counted = record::task(held, vec![answer_as(STRANGER, Some(2))], at(9));
    assert_eq!(counted.answered_by(), Some(STRANGER));
}

/// Group 2: an end that names an entry which an earlier event of its own batch opened is passed
/// over, since the driver starts an entry behind the task that opened it: the application's
/// passed end opens the read 2, and that read's passed end in the same batch leaves it open,
/// where the same end in a later batch completes the update. So for each kind of entry: a
/// transfer opens the install 1, whose return in the same batch leaves the duty moving, as that
/// return does in the task whose handoff opened the install, and behind a failed application
/// the read that states the change absent opens the application 3, whose passed end in the same
/// batch leaves it open. Rejects a batch whose own first end
/// makes its second one count, which completes an update whose target nothing read, holds a
/// duty under a version that nothing installed, or verifies an application that nothing started.
#[test]
fn an_end_of_an_entry_that_its_own_batch_opened_is_passed_over() {
    let applying = record::task(accepted(), vec![answer(OWNER)], at(1));
    let applied = Event::Applied {
        number: 1,
        ended: Acted::Completed(application()),
    };
    let read = verified(2, reads()[0].clone());
    let batch = record::task(applying.clone(), vec![applied.clone(), read.clone()], at(2));
    let alone = record::task(applying, vec![applied], at(2));
    assert_eq!(batch, alone);
    let open = Open::Verify {
        number: 2,
        version: 1,
        closing: false,
    };
    assert_eq!(record::open(&batch)[1..], [open]);
    let later = record::task(batch, vec![read], at(3));
    assert_eq!(later.result(), Some(&Ok(evidence("present"))));

    let returned = installed(1, Acted::Completed(application()));
    let moved = vec![transfer(STRANGER, 1), returned.clone()];
    let batch = record::task(accepted(), moved, at(1));
    let alone = record::task(accepted(), vec![transfer(STRANGER, 1)], at(1));
    assert_eq!(batch, alone);
    assert_eq!(read_out(&batch)["state"], "moving");
    let later = record::task(batch, vec![returned.clone()], at(2));
    assert_eq!(read_out(&later)["state"], "held");
    // The handoff of a task at the duty's deadline opens the install 1 as a transfer does.
    let handed = record::task(accepted(), vec![returned], at(DUTY_SECONDS));
    let silent = record::task(accepted(), Vec::new(), at(DUTY_SECONDS));
    assert_eq!(handed, silent);
    assert_eq!(read_out(&handed)["state"], "moving");

    // The application 1 failed at 2 s, so the next one is due a second later, behind the read 2.
    let applying = record::task(accepted(), vec![answer(OWNER)], at(1));
    let failed = Event::Applied {
        number: 1,
        ended: Acted::Failed(None),
    };
    let reading = record::task(applying, vec![failed], at(2));
    let absent = verified(2, reads()[2].clone());
    let applied = Event::Applied {
        number: 3,
        ended: Acted::Completed(application()),
    };
    let both = vec![absent.clone(), applied.clone()];
    let batch = record::task(reading.clone(), both, at(4));
    let alone = record::task(reading, vec![absent], at(4));
    assert_eq!(batch, alone);
    let open = Open::Apply {
        number: 3,
        version: 1,
    };
    assert_eq!(record::open(&batch)[1..], [open]);
    let later = record::task(batch, vec![applied], at(5));
    assert_eq!(later.stage(), Some(Stage::Verification));
}

/// Group 2: an acceptance is refused by `deadline_seconds` where 2 seconds, the longest wait for
/// a next attempt, behind its request's deadline is no moment that the system's time holds. The
/// last one that fits is taken, with both timers named at their due moments, and an install that
/// fails twice inside the last two seconds of its deadline waits for the last moments that stand.
/// An acceptance at the SDK's default start, 1970, finds the deadline spent in its first task
/// and fails the assignment with its reply open. Rejects a record that takes the first
/// acceptance and panics as it names what it keeps open, and a check of the deadline alone, under
/// which the second wait panics.
#[test]
fn an_acceptance_whose_deadline_is_no_moment_is_refused() {
    let last = UNIX_EPOCH + Duration::new(i64::MAX as u64, 999_999_999);
    let before = |seconds| last - Duration::from_secs(seconds);
    assert_eq!(last.checked_add(Duration::from_nanos(1)), None);
    let longest = 2;
    for seconds in [10, DEADLINE_SECONDS + longest - 1] {
        let refused =
            Record::accept(request(), before(seconds)).map(|record| record::open(&record));
        let refused = refused.expect_err("the deadline is no moment");
        assert_eq!(refused.field(), Some("deadline_seconds"), "{refused}");
    }
    let accepted_at = before(DEADLINE_SECONDS + longest);
    let fits = Record::accept(request(), accepted_at).expect("the deadline and a wait fit");
    let timer = |deadline, due| Open::Timer { deadline, due };
    let (deadline, duty) = (
        before(longest),
        accepted_at + Duration::from_secs(DUTY_SECONDS),
    );
    let timers = [
        timer(Deadline::Request, deadline),
        timer(Deadline::Duty, duty),
    ];
    assert_eq!(record::open(&fits)[..2], timers);
    // The handoff at the duty's deadline opens the install that fails.
    let failed = |number| vec![installed(number, Acted::Failed(None))];
    let (once, retried, twice) = (
        deadline - Duration::from_millis(1500),
        deadline - Duration::from_millis(500),
        deadline - Duration::from_nanos(1),
    );
    let moving = record::task(fits, Vec::new(), duty);
    let waiting = record::task(moving, failed(1), once);
    assert_eq!(record::open(&waiting)[1..], [attempt(retried)]);
    let again = record::task(waiting, Vec::new(), retried);
    let waiting = record::task(again, failed(2), twice);
    let end = last - Duration::from_nanos(1);
    assert_eq!(record::open(&waiting)[1..], [attempt(end)]);

    let default = Record::accept(request(), UNIX_EPOCH).expect("the deadline fits");
    let spent = record::task(default, vec![answer(OWNER)], at(0));
    let failed = Err((Stage::Assignment, None));
    assert_eq!(spent.result(), Some(&failed));
    let reply = Open::Reply {
        answered_by: None,
        ended: failed,
    };
    assert_eq!(record::open(&spent), [reply]);
}

/// Group 2: the record tells one task from the next by its time. Were a second task to carry the
/// time of the task that named the holder's laying, the entry of that laying, which an answer
/// of the second task stops naming and which ends in it, is missing from `instructions`, and
/// nothing of the control: the holder, the version, the counted answer and what stays open are
/// those of the same task a second later, whose read-out lists the laying. Rejects a control
/// that turns on two tasks' times being apart, such as an answer passed over at an equal time.
#[test]
fn two_tasks_at_one_time_differ_by_a_layings_entry_and_nothing_of_the_control() {
    let moving = record::task(accepted(), vec![transfer(STRANGER, 1)], at(1));
    let returned = installed(1, Acted::Completed(application()));
    let named = record::task(moving, vec![returned], at(2));
    let second = |seconds| {
        let answered = answer_as(STRANGER, Some(2));
        let judged = record::transition(named.clone(), &answered, at(seconds));
        record::task(judged, vec![laid(STRANGER, 2, true)], at(seconds))
    };
    let (equal, later) = (second(2), second(3));
    assert_eq!(later.answered_by(), Some(STRANGER));
    let (equal_out, mut later_out) = (read_out(&equal), read_out(&later));
    let listed = later_out["instructions"].take();
    assert_eq!(
        (&listed[0]["to"], listed.as_array().map(Vec::len)),
        (&json!(STRANGER), Some(1))
    );
    later_out
        .as_object_mut()
        .expect("an object")
        .remove("instructions");
    assert!(
        same(&equal_out, &later_out, true),
        "{equal_out}\n{later_out}"
    );
    assert_eq!(record::open(&equal), record::open(&later));
    assert_eq!(equal.answered_by(), later.answered_by());
}

/// Group 2: the duty's deadline is read once, by the first task at or behind it. The owner's
/// answer counted ahead of it, so the task at the deadline finds an application open and hands
/// nothing on, and so does every later task, also once a transfer to a third name took the duty
/// back to the assignment: the record names no duty's timer, the holder stays whoever a transfer
/// names, and the request's deadline ends the update. An application ran, so the task there
/// leaves the duty closing at `application`, and behind the close's install and its read the
/// result is failed at that stage. Rejects a record that hands the duty to the successor once
/// the assignment is open again behind the passed deadline.
#[test]
fn a_duty_deadline_read_over_an_application_hands_nothing_on_later() {
    let fourth = "kai";
    let returned = |number| vec![installed(number, Acted::Completed(application()))];
    let applying = record::task(accepted(), vec![answer(OWNER)], at(1));
    let read = record::task(applying, vec![Event::Due(Deadline::Duty)], at(DUTY_SECONDS));
    assert_eq!((read.holder(), read.version()), (Some(OWNER), 1));
    assert_eq!(read.stage(), Some(Stage::Application));
    let moved = record::task(read, vec![transfer(STRANGER, 1)], at(21));
    assert_eq!(moved.stage(), Some(Stage::Assignment));
    let held = record::task(moved, returned(2), at(22));
    let later = record::task(held, Vec::new(), at(60));
    assert_eq!((later.holder(), later.version()), (Some(STRANGER), 2));
    let duty = |action: &Open| {
        matches!(
            action,
            Open::Timer {
                deadline: Deadline::Duty,
                ..
            }
        )
    };
    assert!(!record::open(&later).iter().any(duty), "{later:?}");
    let further = record::task(later, vec![transfer(fourth, 2)], at(61));
    assert_eq!((further.holder(), further.version()), (Some(fourth), 3));

    let closing = record::task(further, Vec::new(), at(DEADLINE_SECONDS));
    let out = read_out(&closing);
    assert_eq!(out["state"], "closing", "{out}");
    assert_eq!(causes(&out), ["accepted", "transfer", "transfer", "close"]);
    assert_eq!(closing.stage(), Some(Stage::Application));
    let install = out["actions"].as_array().expect("the actions").len();
    let fenced = record::task(closing, returned(install), at(121));
    let absent = verified(install + 1, reads()[2].clone());
    let closed = record::task(fenced, vec![absent], at(122));
    let stated = Stated::Absent(evidence("absent"));
    let failed = Err((Stage::Application, Some(stated)));
    assert_eq!(closed.result(), Some(&failed));
}

/// Group 2: a task a second behind the request's due moment, the first that a late worker takes,
/// fails the open stage as one at that moment does, with no timer's end among its events: the
/// assignment at once, and an application or a verification by the close. Rejects a deadline
/// that only the task at its own moment reads.
#[test]
fn a_task_a_second_behind_the_requests_deadline_fails_the_open_stage() {
    let applying = record::task(accepted(), vec![answer(OWNER)], at(1));
    let applied = Event::Applied {
        number: 1,
        ended: Acted::Completed(application()),
    };
    let verifying = record::task(applying.clone(), vec![applied], at(2));
    let late = |record| record::task(record, Vec::new(), at(DEADLINE_SECONDS + 1));
    assert_eq!(
        late(accepted()).result(),
        Some(&Err((Stage::Assignment, None)))
    );
    for (record, stage) in [
        (applying, Stage::Application),
        (verifying, Stage::Verification),
    ] {
        let closing = late(record);
        assert_eq!(closing.stage(), Some(stage));
        assert_eq!(read_out(&closing)["state"], "closing");
    }
}

/// Group 2: three answers of one task each keep their own entry with its verdict, in the order
/// of their arrival: a stranger's ahead of the owner's is refused as the owner's duty, the
/// owner's counts, and the successor's behind it finds an answer that counted. Rejects a log
/// that keeps the counted answer alone, gives the task's answers one verdict, or lists them in
/// another order.
#[test]
fn three_answers_of_one_task_keep_three_verdicts_in_their_order() {
    let sent = [STRANGER, OWNER, SUCCESSOR].map(answer).to_vec();
    let out = read_out(&record::task(accepted(), sent, at(1)));
    let moment = "1970-01-12T13:46:41.250Z";
    let kept = json!([
        { "name": STRANGER, "at": moment, "verdict": "refused", "reason": "the duty is ada's" },
        { "name": OWNER, "at": moment, "verdict": "counted" },
        {
            "name": SUCCESSOR, "at": moment, "verdict": "refused",
            "reason": "an answer counted already",
        },
    ]);
    assert_eq!(out["answers"], kept, "{out}");
}

/// Group 2: the holder's answer in a task at or behind the request's deadline fails the
/// assignment, and an open application or read there closes the duty, whether or not the
/// timer's end stands in that task: the entry ends `unknown`, its end in that task counts for
/// nothing, and the close's install under the next version, which no name holds, is the one
/// action open. An answer comes ahead of the end of its instruction's laying that failed and
/// behind one that stands, which the record then lists also in a task at the request's deadline,
/// and each answer of one task is read. Rejects an end counted in a task behind the deadline, a
/// reply at the deadline with no install, a deadline read from the timer's event alone, a task
/// that reads the first or the last of its answers alone, and a laying that stands dropped from
/// `instructions` behind the answer of its task (panel finding C15 of the record's read-out).
#[test]
fn a_stages_end_in_a_task_at_the_request_deadline_fails_that_stage() {
    let due = Event::Due(Deadline::Request);
    let task = |record, end| record::task(record, vec![end], at(DEADLINE_SECONDS));
    let closing = |record: &Record| {
        let out = read_out(record);
        let close = Open::Install {
            number: 2,
            version: 2,
            closing: true,
        };
        assert_eq!(out["state"], "closing", "{out}");
        assert_eq!(out["actions"][0]["outcome"], "unknown", "{out}");
        assert_eq!((record.result(), record.holder()), (None, None));
        assert_eq!(record::open(record), [close]);
    };

    let assigned = task(accepted(), answer(SUCCESSOR));
    let failed = Some(Err((Stage::Assignment, None)));
    assert_eq!(assigned.result().cloned(), failed);
    assert_eq!(assigned.answered_by(), None);
    let applying = record::task(accepted(), vec![answer(OWNER)], at(0));
    let applied = Event::Applied {
        number: 1,
        ended: Acted::Completed(application()),
    };
    closing(&task(applying.clone(), applied.clone()));
    let verifying = record::transition(applying, &applied, at(0));
    let read = Event::Verified {
        number: 2,
        ended: reads()[0].clone(),
    };
    let verified = record::task(verifying, vec![read, due], at(DEADLINE_SECONDS));
    let out = read_out(&verified);
    assert_eq!(out["state"], "closing", "{out}");
    assert_eq!(out["actions"][1]["outcome"], "unknown", "{out}");
    assert_eq!(verified.stage(), Some(Stage::Verification));

    let answered = record::task(
        accepted(),
        vec![laid(OWNER, 1, false), answer(OWNER)],
        at(0),
    );
    assert_eq!(answered.answered_by(), Some(OWNER));
    assert_eq!(answered.result(), None);
    let unlaid = record::transition(answered.clone(), &laid(OWNER, 1, false), at(1));
    assert_eq!(unlaid, answered, "a later task's failed laying changed it");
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
    // The timer's end and the laying's in one batch: a laying that stands is listed all the same.
    let events = vec![Event::Due(Deadline::Request), laid(OWNER, 1, true)];
    let late = record::task(accepted(), events, at(DEADLINE_SECONDS));
    assert_eq!(late.result().cloned(), failed);
    let listed = &read_out(&late)["instructions"][0];
    assert_eq!(
        (&listed["to"], &listed["outcome"]),
        (&json!(OWNER), &json!("laid"))
    );
}

/// Group 2: the workflow judges a task's messages in their handlers and hands the task's ends
/// to the record behind them, so a laying that stands, in the task of an answer that counts, of
/// a transfer that is taken, or at the duty's deadline, reaches the record behind the step that
/// stopped naming it; the record lists its instruction all the same, as `task` does with the
/// laying read first, and so the successor's under version 2 in the task of its counted answer,
/// whole. Rejects a record whose instructions depend on whether a message shared the
/// laying's task (a finding of a second reviewer, W1), and an entry that names the first
/// version or the first holder's file.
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
    let late = record::task(later, vec![laid(OWNER, 1, true)], ahead(DUTY_SECONDS));
    assert!(
        read_out(&late).get("instructions").is_none(),
        "a later task listed it"
    );

    let handed = record::task(accepted(), Vec::new(), at(DUTY_SECONDS));
    let returned = installed(1, Acted::Completed(application()));
    let held = record::task(handed, vec![returned], at(21));
    let judged = record::transition(held, &answer(SUCCESSOR), at(22));
    let driven = record::task(judged, vec![laid(SUCCESSOR, 2, true)], at(22));
    assert_eq!(driven.answered_by(), Some(SUCCESSOR));
    let entry = json!({
        "to": SUCCESSOR,
        "version": 2,
        "file": format!("/updates/assignments/{SUCCESSOR}/walk-1.md"),
        "at": "1970-01-12T13:47:02.250Z",
        "outcome": "laid",
    });
    let out = read_out(&driven);
    let last = out["instructions"].as_array().and_then(|laid| laid.last());
    assert_eq!(last, Some(&entry), "{out}");
}

/// Group 2, issue 260: a laying that the workflow cancelled, since the record stopped naming it,
/// reaches the record in a task of its own behind that step, and changes nothing there, however it
/// ended: laid by the attempt that was in flight, failed, cancelled ahead of an attempt or ended at
/// its bound. It is so over each state behind the owner's laying: the duty moving to a third name;
/// held by that name, whose own laying waits for this end; moved on at the duty's deadline, which
/// came ahead of this end; with the owner's answer counted; closed; and closed by a cancel request
/// over the owner's laying, which its task lists as failed by that request, with the request handed
/// over again in the task of this end, as the driver hands it. The deadline's task lists
/// the third name's laying as failed, though no attempt of it began. Rejects a record that lists
/// such an end, takes it for the present holder's or fails the update by it.
#[test]
fn the_end_of_a_cancelled_laying_changes_nothing_in_the_record() {
    let returned = |number| vec![installed(number, Acted::Completed(application()))];
    let moving = record::task(accepted(), vec![transfer(STRANGER, 1)], at(2));
    let held = record::task(moving.clone(), returned(1), at(3));
    assert!(record::open(&held).contains(&lay(STRANGER, 2)));
    let handed = record::task(held.clone(), Vec::new(), at(DUTY_SECONDS));
    let out = read_out(&handed);
    assert_eq!(
        (&out["holder"], &out["authority_version"]),
        (&json!(SUCCESSOR), &json!(3))
    );
    assert_eq!(
        out["instructions"],
        json!([{
            "to": STRANGER,
            "version": 2,
            "file": format!("/updates/assignments/{STRANGER}/walk-1.md"),
            "at": "1970-01-12T13:47:00.250Z",
            "outcome": "failed",
            "reason": "the duty's deadline came ahead of its end",
        }])
    );
    let successors = record::task(handed.clone(), returned(2), at(21));
    let answered = record::task(accepted(), vec![answer(OWNER)], at(2));
    let closed = record::task(held.clone(), Vec::new(), at(DEADLINE_SECONDS));
    let cancelled = Event::Laid {
        name: OWNER.to_owned(),
        version: 1,
        ended: Laying::Failed("Activity cancelled".to_owned()),
    };
    for (record, seconds) in [
        (moving, 4),
        (held, 5),
        (handed, 22),
        (successors, 23),
        (answered, 5),
        (closed, DEADLINE_SECONDS + 1),
    ] {
        for end in layings(OWNER, 1).into_iter().chain([cancelled.clone()]) {
            let behind = record::task(record.clone(), vec![end.clone()], at(seconds));
            assert_eq!(behind, record, "{end:?} at {seconds}");
        }
    }
    let asked = record::task(accepted(), vec![Event::Cancelled], at(2));
    let out = read_out(&asked);
    let reason = &out["instructions"][0]["reason"];
    assert_eq!(reason, "a cancel request came ahead of its end");
    for end in layings(OWNER, 1).into_iter().chain([cancelled]) {
        let events = vec![Event::Cancelled, end.clone()];
        assert_eq!(record::task(asked.clone(), events, at(5)), asked, "{end:?}");
    }
}

/// Group 2: the answers of a task come ahead of its transfers, and its transfers ahead of its
/// ends, whatever order they reach it in: the owner's answer counts and the transfer of the same
/// task still raises the version over the application it made due, which the driver never
/// started and so has no entry, and the duty moves to the successor with its install open, the
/// owner's answer the last that counted; an application's end counts for nothing. A transfer
/// hands the duty on ahead of the end of the former holder's laying, which then counts for
/// nothing; of two transfers that expect version 1 the first takes it. Rejects a transfer read
/// ahead of an answer of its task, an end read ahead of a transfer, a second transfer that passes
/// the same compare, and a late completion that is counted.
#[test]
fn a_task_reads_its_answers_then_its_transfers_then_its_ends() {
    let task = |events| record::task(accepted(), events, at(0));
    let install = |number| Open::Install {
        number,
        version: 2,
        closing: false,
    };
    let both = task(vec![transfer(SUCCESSOR, 1), answer(OWNER)]);
    assert_eq!(answers_of(&read_out(&both))[0]["verdict"], "counted");
    assert_eq!(both.answered_by(), Some(OWNER));
    assert_eq!((both.holder(), both.version()), (Some(SUCCESSOR), 2));
    assert!(record::open(&both).contains(&install(1)));
    let late = Event::Applied {
        number: 1,
        ended: Acted::Completed(application()),
    };
    let late = record::transition(both.clone(), &late, at(1));
    assert_eq!(late, both);
    let out = read_out(&late);
    assert_eq!(out["actions"][0]["kind"], "install");
    assert_eq!(out["actions"][0]["outcome"], "open");

    let moved = task(vec![laid(OWNER, 1, false), transfer(STRANGER, 1)]);
    assert!(record::open(&moved).contains(&install(1)));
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
/// to the successor under version 2 with its install open and no result (panel finding C11). The
/// stage stays the verification, so behind the install's return the target is read again under
/// version 2, with no second answer and no second application. Rejects a verification of a
/// former version that closes the duty ahead of the new version's install, and an application
/// behind one that completed.
#[test]
fn a_transfer_in_one_task_with_the_verifications_end_closes_nothing() {
    let applying = record::task(accepted(), vec![answer(OWNER)], at(0));
    let applied = Event::Applied {
        number: 1,
        ended: Acted::Completed(application()),
    };
    let verifying = record::transition(applying, &applied, at(0));
    let events = vec![
        Event::Verified {
            number: 2,
            ended: reads()[0].clone(),
        },
        transfer(SUCCESSOR, 1),
    ];
    let moved = record::task(verifying, events, at(1));
    assert_eq!(moved.result(), None);
    assert_eq!(
        (moved.stage(), moved.version()),
        (Some(Stage::Verification), 2)
    );
    let install = Open::Install {
        number: 3,
        version: 2,
        closing: false,
    };
    assert_eq!(record::open(&moved)[1..], [install]);
    let out = read_out(&moved);
    assert_eq!(out["actions"][1]["kind"], "verify");
    assert_eq!(out["actions"][1]["outcome"], "unknown");
    let installed = Event::Installed {
        number: 3,
        ended: Acted::Completed(application()),
    };
    let held = record::transition(moved, &installed, at(2));
    let read = Open::Verify {
        number: 4,
        version: 2,
        closing: false,
    };
    assert_eq!(record::open(&held)[1..], [read]);
    let reads: Vec<(Value, Value)> = (read_out(&held)["actions"].as_array().expect("the actions"))
        .iter()
        .filter(|entry| entry["kind"] == "verify")
        .map(|entry| (entry["version"].clone(), entry["outcome"].clone()))
        .collect();
    let pair = [(json!(1), json!("unknown")), (json!(2), json!("open"))];
    assert_eq!(
        reads, pair,
        "the former read ends unknown, the new one stands under 2"
    );
}

/// Group 2: a transfer in one task with the end of the open application reads ahead of that end
/// (the parent's D4 and D5): the application's entry ends `unknown`, its end counts for nothing,
/// and the duty moves to the successor under version 2 with its install open; behind the
/// install's return the target is read ahead of any application under version 2, the
/// successor's answer counts, and an application opens only behind the read that finds the
/// change absent. Rejects a late completion that is counted, a second application under the
/// former version, and an application behind the unknown one with no read (E1).
#[test]
fn a_transfer_in_one_task_with_the_applications_end_leaves_that_end_unknown() {
    let applying = record::task(accepted(), vec![answer(OWNER)], at(0));
    let applied = Event::Applied {
        number: 1,
        ended: Acted::Completed(application()),
    };
    let events = vec![applied, transfer(SUCCESSOR, 1)];
    let moved = record::task(applying, events, at(DUTY_SECONDS));
    assert_eq!((moved.holder(), moved.version()), (Some(SUCCESSOR), 2));
    assert_eq!(moved.stage(), Some(Stage::Assignment));
    let install = Open::Install {
        number: 2,
        version: 2,
        closing: false,
    };
    assert_eq!(record::open(&moved)[1..], [install]);
    let out = read_out(&moved);
    let field = |out: &Value, key: &str| -> Vec<Value> {
        let actions = out["actions"].as_array().expect("the actions");
        actions.iter().map(|action| action[key].clone()).collect()
    };
    assert_eq!(field(&out, "kind"), ["apply", "install"]);
    assert_eq!(field(&out, "outcome"), ["unknown", "open"]);
    assert_eq!(field(&out, "holder"), [OWNER, SUCCESSOR]);
    let answered = answer_as(SUCCESSOR, Some(2));
    let early = record::transition(moved.clone(), &answered, at(DUTY_SECONDS));
    assert_eq!(early.answered_by(), Some(OWNER));
    let installed = Event::Installed {
        number: 2,
        ended: Acted::Completed(application()),
    };
    let held = record::transition(early, &installed, at(DUTY_SECONDS));
    let counted = record::task(held, vec![answered], at(DUTY_SECONDS));
    assert_eq!(counted.answered_by(), Some(SUCCESSOR));
    let read = Open::Verify {
        number: 3,
        version: 2,
        closing: false,
    };
    assert_eq!(record::open(&counted)[1..], [read]);
    let absent = Event::Verified {
        number: 3,
        ended: reads()[2].clone(),
    };
    let applying = record::transition(counted, &absent, at(DUTY_SECONDS));
    let apply = Open::Apply {
        number: 4,
        version: 2,
    };
    assert_eq!(record::open(&applying)[1..], [apply]);
}

/// Group 2: the owner's counted answer and a transfer to the successor in one task, the new
/// version's install returned, then the request's deadline with no further answer. An attempt's
/// entry stands for an attempt the driver starts (D5), and the driver starts what a task's
/// handlers made due only behind them, so no application started: no `apply` entry, no read
/// behind the install, and the result fails at `assignment` with no `answered_by` and no
/// `effect` (D6), while the record keeps the answer as `counted`. The driver's stand-in reports
/// each read it would start as finding the change
/// absent. Rejects an entry of an application the driver never started that the transfer ends
/// `unknown` (panel finding C21).
#[test]
fn an_answer_and_a_transfer_in_one_task_start_no_application() {
    let events = vec![answer(OWNER), transfer(SUCCESSOR, 1)];
    let moved = record::task(accepted(), events, at(1));
    let install = record::open(&moved)
        .into_iter()
        .find_map(|action| match action {
            Open::Install { number, .. } => Some(number),
            _ => None,
        });
    let returned = installed(
        install.expect("the install"),
        Acted::Completed(application()),
    );
    let mut record = record::task(moved, vec![returned], at(2));
    for action in record::open(&record.clone()) {
        if let Open::Verify { number, .. } = action {
            record = record::task(record, vec![verified(number, reads()[2].clone())], at(3));
        }
    }
    let failed = record::task(
        record,
        vec![Event::Due(Deadline::Request)],
        at(DEADLINE_SECONDS),
    );
    let replied = record::task(
        failed,
        vec![Event::Replied { ok: true }],
        at(DEADLINE_SECONDS),
    );
    let out = read_out(&replied);
    let actions = out["actions"].as_array().expect("the actions");
    let kinds: Vec<Value> = actions.iter().map(|a| a["kind"].clone()).collect();
    assert_eq!(kinds, ["install"], "{out}");
    assert_eq!(out["answers"][0]["verdict"], "counted", "{out}");
    let result = &out["result"];
    assert_eq!(result["failed_stage"], "assignment", "{out}");
    assert!(result.get("answered_by").is_none(), "{out}");
    assert!(result.get("effect").is_none(), "{out}");
}

/// Group 2: one task that takes two versions, the duty's handoff to the successor and a transfer
/// to a third name that expects it: the driver starts what the record names behind the task, so
/// `open` names the install of version 3 alone, and the entry of version 2's install, which no
/// worker started, reads `unknown`. By hand: installs 1 `unknown` and 2 `open`. Rejects a record
/// that names both installs, or the overtaken one, open (issue 90, pull request 54's later round,
/// C15).
#[test]
fn an_install_overtaken_in_its_own_task_reads_unknown_and_is_named_no_longer() {
    let events = vec![Event::Due(Deadline::Duty), transfer("kai", 2)];
    let moved = record::task(accepted(), events, at(DUTY_SECONDS));
    let installs: Vec<Open> = record::open(&moved)
        .into_iter()
        .filter(|action| matches!(action, Open::Install { .. }))
        .collect();
    let third = Open::Install {
        number: 2,
        version: 3,
        closing: false,
    };
    assert_eq!(installs, [third]);
    let out = read_out(&moved);
    let entry = |n: usize| {
        let entry = &out["actions"][n];
        (entry["version"].as_u64(), entry["outcome"].as_str())
    };
    assert_eq!(out["actions"].as_array().map(Vec::len), Some(2), "{out}");
    assert_eq!(entry(0), (Some(2), Some("unknown")), "{out}");
    assert_eq!(entry(1), (Some(3), Some("open")), "{out}");
}

/// A timer's event that comes ahead of its due moment changes nothing: the record behind the
/// duty's or the request's, a nanosecond ahead of the duty's deadline, equals the accepted one.
/// Rejects a record that takes a timer's event for its due moment, which hands the duty on or
/// fails the update early (issue 41, round 1's C28).
#[test]
fn a_timers_event_ahead_of_its_due_moment_changes_nothing() {
    for deadline in [Deadline::Duty, Deadline::Request] {
        let early = record::transition(accepted(), &Event::Due(deadline), ahead(DUTY_SECONDS));
        assert_eq!(early, accepted(), "{deadline:?}");
    }
}

/// Group 2: two tasks at one moment: in the first the owner's answer counts and the driver
/// starts the application; in the second, at the same moment, a transfer to the successor is
/// taken. The application started, so its entry stands and ends `unknown`, and a read is due
/// behind the new version's install (D5, E1). Rejects a rule that tells an entry the driver
/// never started by its start time being the task's, under which the applier could run twice.
#[test]
fn a_transfer_in_a_later_task_at_the_same_moment_leaves_the_application_unknown() {
    let applying = record::task(accepted(), vec![answer(OWNER)], at(1));
    let apply = Open::Apply {
        number: 1,
        version: 1,
    };
    assert_eq!(record::open(&applying)[1..], [apply]);
    let moved = record::task(applying, vec![transfer(SUCCESSOR, 1)], at(1));
    let out = read_out(&moved);
    assert_eq!(out["actions"][0]["kind"], "apply", "{out}");
    assert_eq!(out["actions"][0]["outcome"], "unknown", "{out}");
    let returned = installed(2, Acted::Completed(application()));
    let held = record::task(moved, vec![returned], at(2));
    let read = Open::Verify {
        number: 3,
        version: 2,
        closing: false,
    };
    assert!(
        record::open(&held).contains(&read),
        "{:?}",
        record::open(&held)
    );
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

/// Group 2: the answer's input in each form: an object with a string `name` of at most 200 bytes
/// and a whole-number
/// `authority`, or no `authority`, answers in that name, an unknown field of any JSON value
/// aside, repeated or not; any other input answers in nobody's name, and so does an object that
/// repeats one of its two fields, the first or the last value the holder's own, which the record
/// keeps `refused` with that reason and no name. Rejects an answer read by a name alone, one
/// whose version does not read as a whole number, one refused for a field it does not know, and
/// a repeated field read by its last value, under which each of the three payloads counts.
#[test]
fn an_answer_is_an_object_with_a_name_and_an_optional_whole_number_version() {
    let read = |text: &str| Event::answer_of(text.as_bytes());
    let nobody = nobody(NO_ANSWER);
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
    for (text, field) in [
        (r#"{"name": "noor", "name": "ada"}"#, "name"),
        (
            r#"{"name": "ada", "authority": 2, "authority": 1}"#,
            "authority",
        ),
        (r#"{"name": 7, "authority": 1, "name": "ada"}"#, "name"),
    ] {
        let judged = record::task(accepted(), vec![read(text)], at(1));
        assert_eq!(judged.answered_by(), None, "{text}");
        let kept = json!([{
            "at": rfc3339(at(1)),
            "verdict": "refused",
            "reason": format!("the answer repeats its {field}"),
        }]);
        assert_eq!(read_out(&judged)["answers"], kept, "{text}");
    }
    let spare = r#"{"name": "ada", "spare": 1, "spare": 2}"#;
    assert_eq!(read(spare), answer(OWNER));
}

/// Group 2: an answer in a name of 201 bytes, one above a holder's bound, is an answer in
/// nobody's name, whether or not it names a version: its entry is `refused` with that reason and
/// no name, and the read-out holds the name nowhere, in letters of one byte or of two; one of
/// 200 bytes keeps its name and is refused as the owner's duty. Of a checkpoint that an earlier
/// build wrote with such a name, the read-in refuses the answer by its list, the second answer
/// of the list as the first. Rejects a name of any length kept in the record, by which sixteen
/// answers held a read-out above its cap, a bound held to an answer that names a version alone,
/// and a read-in that holds the list's first answer alone to it.
#[test]
fn an_answer_in_a_longer_name_than_a_holders_is_in_nobodys_name() {
    let judged = |sent: Value| {
        let sent = sent.to_string();
        record::task(accepted(), vec![Event::answer_of(sent.as_bytes())], at(1))
    };
    let moment = "1970-01-12T13:46:41.250Z";
    for name in ["k".repeat(201), format!("{}k", "é".repeat(100))] {
        for sent in [
            json!({ "name": name, "authority": 1 }),
            json!({ "name": name }),
        ] {
            let record = judged(sent);
            let kept = json!([{
                "at": moment,
                "verdict": "refused",
                "reason": "the answer gives a name of 201 bytes: expected at most 200",
            }]);
            assert_eq!(read_out(&record)["answers"], kept);
            assert!(!record.read_out().contains(&name), "{}", record.read_out());
        }
    }
    let longest = "k".repeat(200);
    let text = judged(json!({ "name": longest, "authority": 1 })).read_out();
    let read = Record::read_in(&text).expect("a name of 200 bytes reads in");
    let kept = json!([{
        "name": longest,
        "version": 1,
        "at": moment,
        "verdict": "refused",
        "reason": "the duty is ada's",
    }]);
    assert_eq!(read_out(&read)["answers"], kept);
    let long = text.replace(&longest, &"k".repeat(201));
    let refused = Record::read_in(&long).expect_err("a name of 201 bytes");
    assert_eq!(refused.field(), Some("answers"), "{refused}");
    let first = judged(json!({ "name": STRANGER }));
    let text = record::task(first, vec![answer(&longest)], at(2)).read_out();
    Record::read_in(&text).expect("a second name of 200 bytes reads in");
    let long = text.replace(&longest, &"k".repeat(201));
    let refused = Record::read_in(&long).expect_err("a second name of 201 bytes");
    assert_eq!(refused.field(), Some("answers"), "{refused}");
}

/// The record behind `events` from the owner's counted answer at 0 s, each in a task of its own
/// at the moment it names.
fn course(events: &[(Event, u64)]) -> Record {
    let applying = record::task(accepted(), vec![answer(OWNER)], at(0));
    let step = |record, (event, seconds): &(Event, u64)| {
        record::task(record, vec![event.clone()], at(*seconds))
    };
    events.iter().fold(applying, step)
}

/// The end `ended` of the install or the read `number`.
fn installed(number: usize, ended: Acted) -> Event {
    Event::Installed { number, ended }
}

fn verified(number: usize, ended: Read) -> Event {
    Event::Verified { number, ended }
}

/// Group 1, the ends of the effect that no stack case forces, each as a course of its own from
/// the owner's counted answer. The request's deadline over the open application closes the
/// duty: where the close's install, or its read, passes its bound, the result reads `unread`;
/// where a write landed ahead of the close's install, the close's read finds it and the result
/// reads `applied`, failed behind the deadline. A refusal of the application under the present
/// version fails the stage at once, with no read. Behind a failed application the next action is
/// a read, and one that finds the change absent alone opens a further application; a read whose
/// status and finding disagree is inconclusive. Behind an application of unknown end that no
/// install fences, a read of absent closes the duty, and the close's read alone states the
/// effect. Rejects a retry with no read, a reply at the deadline with no install, an
/// inconclusive read taken as absent, a refusal that is retried, an application behind one
/// that can still write, and a result taken from a read ahead of the fence.
#[test]
fn the_effect_of_each_end_that_no_stack_case_forces() {
    let deadline = (Event::Due(Deadline::Request), DEADLINE_SECONDS);
    let lost = || Acted::Unknown("it passed its bound".to_owned());
    let unread = Some(Err((Stage::Application, Some(Stated::Unread))));

    let fenced = course(std::slice::from_ref(&deadline));
    let close_read = Open::Verify {
        number: 3,
        version: 2,
        closing: true,
    };
    let install_lost = record::transition(fenced.clone(), &installed(2, lost()), at(121));
    assert_eq!(install_lost.result().cloned(), unread);
    let returned = installed(2, Acted::Completed(application()));
    let fenced = record::transition(fenced, &returned, at(121));
    assert_eq!(record::open(&fenced), [close_read]);
    let read_lost = Read::Unknown("it passed its bound".to_owned());
    let read_lost = record::transition(fenced.clone(), &verified(3, read_lost), at(122));
    assert_eq!(read_lost.result().cloned(), unread);
    let landed = record::transition(fenced, &verified(3, reads()[0].clone()), at(122));
    let applied = Stated::Applied(evidence("present"));
    let applied = Some(Err((Stage::Application, Some(applied))));
    assert_eq!(landed.result().cloned(), applied);
    // The contract promises no cutoff at the close's 5 seconds: an end of its install or its read
    // that the engine hands on 6 seconds behind its schedule counts as one inside them.
    let late = course(std::slice::from_ref(&deadline));
    let returned = installed(2, Acted::Completed(application()));
    let late = record::transition(late, &returned, at(126));
    let late = record::transition(late, &verified(3, reads()[0].clone()), at(132));
    assert_eq!(late.result().cloned(), applied);

    let refused = course(&[(
        Event::Applied {
            number: 1,
            ended: Acted::Refused(Some(application())),
        },
        1,
    )]);
    assert_eq!(refused.result().cloned(), unread);
    assert!(read_out(&refused)["actions"]
        .as_array()
        .is_some_and(|a| a.len() == 1));

    let failed = course(&[(
        Event::Applied {
            number: 1,
            ended: Acted::Failed(None),
        },
        1,
    )]);
    let read = |number| Open::Verify {
        number,
        version: 1,
        closing: false,
    };
    assert_eq!(record::open(&failed)[1..], [read(2)]);
    let mispaired = [
        Read::Failed(Some(reading("failed", None))),
        Read::Failed(Some(reading("failed", Some("present")))),
        Read::Passed(reading("passed", Some("absent"))),
    ];
    let inconclusive = [reads()[1].clone(), Read::Failed(None), reads()[4].clone()];
    // A read that ended `failed` leaves the next one 1 second behind its end; a pass with no
    // finding, or no report, opens it at once (the issue's rule, sentences 1 and 2).
    for read_again in inconclusive.into_iter().chain(mispaired) {
        let next = match read_again {
            Read::Failed(_) => attempt(at(3)),
            _ => read(3),
        };
        let again = record::transition(failed.clone(), &verified(2, read_again), at(2));
        assert_eq!(record::open(&again)[1..], [next]);
    }
    // The read-out keeps the revision a read recorded while a later read is open (W3).
    let again = record::transition(failed.clone(), &verified(2, reads()[1].clone()), at(2));
    assert_eq!(read_out(&again)["target_revision"], "revision-passed");
    let absent = record::transition(failed, &verified(2, reads()[2].clone()), at(2));
    let further = Open::Apply {
        number: 3,
        version: 1,
    };
    assert_eq!(record::open(&absent)[1..], [further]);
    assert_eq!(read_out(&absent)["actions"][0]["found"], "absent");

    // Behind an application of unknown end under the present version, a read of absent opens
    // no further application: the duty closes, and the close's read alone states the effect.
    let lost = course(&[(
        Event::Applied {
            number: 1,
            ended: Acted::Unknown(LOST.to_owned()),
        },
        1,
    )]);
    let stale = record::transition(lost, &verified(2, reads()[2].clone()), at(2));
    let fence = Open::Install {
        number: 3,
        version: 2,
        closing: true,
    };
    assert_eq!(record::open(&stale), [fence]);
    let fenced = record::transition(stale, &installed(3, Acted::Completed(application())), at(3));
    let unread = record::transition(fenced, &verified(4, Read::Failed(None)), at(4));
    let unread_end = Some(Err((Stage::Application, Some(Stated::Unread))));
    assert_eq!(unread.result().cloned(), unread_end);
}

/// The record behind application 1 of the owner's under version 1, whose end a transfer to the
/// successor in its task leaves `unknown`, the install of version 2 returned, a read that found
/// the change absent and the successor's answer: application 4 under version 2 stands open.
fn answered_behind_a_fenced_unknown() -> Record {
    let applied = Event::Applied {
        number: 1,
        ended: Acted::Completed(application()),
    };
    let applying = record::task(accepted(), vec![answer(OWNER)], at(0));
    let moved = record::task(applying, vec![applied, transfer(SUCCESSOR, 1)], at(1));
    let held = record::transition(moved, &installed(2, Acted::Completed(application())), at(2));
    let absent = record::transition(held, &verified(3, reads()[2].clone()), at(3));
    let answered = record::task(absent, vec![answer_as(SUCCESSOR, Some(2))], at(4));
    let apply = Open::Apply {
        number: 4,
        version: 2,
    };
    assert_eq!(record::open(&answered)[1..], [apply]);
    answered
}

/// The versions of `out` as their causes, in order.
fn causes(out: &Value) -> Vec<Value> {
    let versions = out["versions"].as_array().expect("the versions");
    versions.iter().map(|v| v["cause"].clone()).collect()
}

/// Group 1, a place no walk delivers: behind an application of unknown end, three reads that
/// failed with evidence and no finding spend the reads ahead of the request's deadline, and the
/// third closes the duty. Each read behind a failed one opens in the task its wait's timer
/// brings, a second behind the first and two behind the second (issue 135). The record stores
/// each read as its end reports it (D5), the third in
/// the step that takes the close, and the model holds each step, a timer's among them. Rejects
/// a record that stores
/// the read that causes the close as `unknown`, and a model that refuses the report there.
#[test]
fn a_reads_reported_failure_that_closes_the_duty_stands_as_reported() {
    let lost = Event::Applied {
        number: 1,
        ended: Acted::Unknown(LOST.to_owned()),
    };
    let mut record = course(&[(lost, 1)]);
    let mut model = model::Model::default();
    let failed = |number| verified(number, Read::Failed(Some(reading("failed", None))));
    let timer = Event::Due(Deadline::Attempt);
    let steps = [
        (failed(2), 2),
        (timer.clone(), 3),
        (failed(3), 4),
        (timer, 6),
        (failed(4), 7),
    ];
    for (event, seconds) in steps {
        let before = read_out(&record);
        record = record::task(record, vec![event.clone()], at(seconds));
        let step = model.step((&before, None), (&event, at(seconds)), &read_out(&record));
        step.unwrap_or_else(|broken| panic!("{event:?} at {seconds}: {broken}"));
    }
    let out = read_out(&record);
    assert_eq!(out["state"], "closing", "{out}");
    assert_eq!(causes(&out), [json!("accepted"), json!("close")], "{out}");
    let third = &out["actions"][3];
    let brought = json!(evidence("failed"));
    assert_eq!(
        (&third["kind"], &third["outcome"], &third["evidence"]),
        (&json!("verify"), &json!("failed"), &brought),
        "{out}"
    );
}

/// Group 1: behind an application of unknown end that the next version's install fenced and a
/// read found absent, a refusal of the latest application at the target fails the duty at
/// `application` with the effect `unread` and no close: no read behind the latest application
/// stated the change, and no action is open or of unknown end with no read over it (E2, D4,
/// D6). Rejects a close that reads any earlier application of unknown end (a finding of a
/// second reviewer, W2).
#[test]
fn a_refusal_behind_a_fenced_unknown_application_fails_with_no_close() {
    let refused = Event::Applied {
        number: 4,
        ended: Acted::Refused(Some(application())),
    };
    let failed = record::transition(answered_behind_a_fenced_unknown(), &refused, at(5));
    let unread = Some(Err((Stage::Application, Some(Stated::Unread))));
    assert_eq!(failed.result().cloned(), unread);
    let out = read_out(&failed);
    assert_eq!(causes(&out).len(), 2, "{out}");
    assert!(!causes(&out).contains(&json!("close")), "{out}");
    let actions = out["actions"].as_array().expect("the actions");
    assert_eq!(
        actions.last().map(|a| &a["outcome"]),
        Some(&json!("refused"))
    );
}

/// Group 1: behind the same fenced application of unknown end, a failed latest application and
/// reads behind it that each end with no statement until the reads are spent fail the duty at
/// `application` with the effect `unread` and no close (E2, D6); each read behind a failed one
/// opens in the task its timer brings. Rejects a close that reads any earlier application of
/// unknown end (a finding of a second reviewer, W2).
#[test]
fn spent_reads_behind_a_fenced_unknown_application_fail_with_no_close() {
    let failed = Event::Applied {
        number: 4,
        ended: Acted::Failed(None),
    };
    let mut record = record::transition(answered_behind_a_fenced_unknown(), &failed, at(5));
    for (number, opens, ends) in [(5, 5, 6), (6, 7, 8), (7, 10, 11)] {
        record = record::task(record, vec![Event::Due(Deadline::Attempt)], at(opens));
        record = record::transition(record, &verified(number, Read::Failed(None)), at(ends));
    }
    let unread = Some(Err((Stage::Application, Some(Stated::Unread))));
    assert_eq!(record.result().cloned(), unread);
    let out = read_out(&record);
    assert!(!causes(&out).contains(&json!("close")), "{out}");
}

/// Group 1: behind an application that ended `failed`, reads that each miss their heartbeat to
/// the attempts' end leave the duty with no read over actions of unknown end, so it is
/// `closing` (E2): a version with the cause `close` and no holder, and its install open. Rejects
/// a close that reads applications alone and fixes the result `unread` at once (panel finding
/// C3).
#[test]
fn reads_of_unknown_end_behind_a_failed_application_close_the_duty() {
    let failed = Event::Applied {
        number: 1,
        ended: Acted::Failed(None),
    };
    let mut record = course(&[(failed, 1)]);
    for (number, seconds) in [(2, 2), (3, 3), (4, 4)] {
        let missed = Read::Unknown(LOST.to_owned());
        record = record::transition(record, &verified(number, missed), at(seconds));
    }
    let out = read_out(&record);
    assert_eq!(out["state"], "closing", "{out}");
    assert_eq!(causes(&out), [json!("accepted"), json!("close")], "{out}");
    assert!(out["versions"][1].get("holder").is_none(), "{out}");
    let close = Open::Install {
        number: 5,
        version: 2,
        closing: true,
    };
    assert_eq!(record::open(&record), [close]);
}

/// The timer of the next attempt, due at `due`.
fn attempt(due: SystemTime) -> Open {
    Open::Timer {
        deadline: Deadline::Attempt,
        due,
    }
}

/// Group 1, issue 135's sentence 3 (the review's C1): behind a failed application and a read of
/// absent, a transfer inside the application's wait takes version 2. Behind its install the
/// target is read under version 2 ahead of any application, and a read of present there
/// completes the update with no second application. Rejects a read under version 1 that stands
/// for the read behind the new version's install.
#[test]
fn a_transfer_inside_the_application_wait_reads_behind_the_install() {
    let failed = Event::Applied {
        number: 1,
        ended: Acted::Failed(None),
    };
    let absent = course(&[(failed, 1), (verified(2, reads()[2].clone()), 1)]);
    assert_eq!(record::open(&absent)[1..], [attempt(at(2))]);
    let moved = record::task(absent, vec![transfer(SUCCESSOR, 1)], at(1));
    let returned = installed(3, Acted::Completed(application()));
    let held = record::task(moved, vec![returned], at(2));
    let read = Open::Verify {
        number: 4,
        version: 2,
        closing: false,
    };
    assert!(
        record::open(&held).contains(&read),
        "{:?}",
        record::open(&held)
    );
    let done = record::task(held, vec![verified(4, reads()[0].clone())], at(3));
    assert_eq!(done.result(), Some(&Ok(evidence("present"))));
}

/// Group 1, issue 135's sentence 4: behind a transfer to a third name the install of version 2
/// ends `failed` three times. While it waits for its next attempt the read-out states `moving`,
/// the failed entries and the timer of the next attempt, 1 second and then 2 behind the failed
/// end, with no install open, and a refused answer says that the install has not returned; once
/// the three are spent the duty stays `moving` with no such timer, and a refused answer says
/// that the install failed and what moves the duty on. Rejects an install opened at once behind
/// a failed one, a wait read out as an open install, and the former reason behind a spent
/// install.
#[test]
fn a_failed_install_waits_and_a_spent_one_names_what_moves_the_duty() {
    let failed = |number| vec![installed(number, Acted::Failed(None))];
    let reason = |record: &Record| {
        let answered = record::transition(record.clone(), &answer(STRANGER), at(8));
        answers_of(&read_out(&answered))[0]["reason"].clone()
    };
    let outcomes = |out: &Value| -> Vec<Value> {
        let actions = out["actions"].as_array().expect("the actions");
        actions.iter().map(|a| a["outcome"].clone()).collect()
    };
    let moved = record::task(accepted(), vec![transfer(STRANGER, 1)], at(1));
    let mut record = record::task(moved, failed(1), at(2));
    for (number, opens, ends) in [(2, 3, 4), (3, 6, 7)] {
        let out = read_out(&record);
        let wait = json!({ "kind": "timer", "deadline": "attempt", "due": rfc3339(at(opens)) });
        assert_eq!(
            (&out["state"], &out["open"][2]),
            (&json!("moving"), &wait),
            "{out}"
        );
        assert_eq!(outcomes(&out), vec![json!("failed"); number - 1], "{out}");
        assert_eq!(out["open"].as_array().map(Vec::len), Some(3), "{out}");
        let returned = "the duty moves to version 2, whose install has not returned";
        assert_eq!(reason(&record), returned);
        record = record::task(record, vec![Event::Due(Deadline::Attempt)], at(opens));
        assert_eq!(reason(&record), returned, "while install {number} is open");
        record = record::task(record, failed(number), at(ends));
    }
    let out = read_out(&record);
    assert_eq!(out["state"], "moving", "{out}");
    assert_eq!(outcomes(&out), vec![json!("failed"); 3], "{out}");
    let spent = [timer(Deadline::Request), timer(Deadline::Duty)];
    assert_eq!(record::open(&record), spent);
    let moves_on = "the install of version 2 failed; a transfer, the handoff or the request's \
                    deadline moves the duty on";
    assert_eq!(reason(&record), moves_on);
}

/// Group 1, the ruling that a wait between two attempts is no safe pause (issue 135): behind one
/// failed install and behind two, behind a failed application whose read found the change absent,
/// and behind a failed read, [`record::safe_pause`] refuses the record with the wait, the kind it
/// waits for and the due moment named, each due moment counted by hand; behind the third failed
/// install, which waits for nothing, it passes. Rejects a pause between two attempts, a refusal
/// that leaves out what the record waits for, and one that takes a spent install for a wait.
#[test]
fn a_wait_for_the_next_attempt_is_no_safe_pause_and_a_spent_install_is_one() {
    let failed = |number| vec![installed(number, Acted::Failed(None))];
    let timer = || vec![Event::Due(Deadline::Attempt)];
    let applied = |ended| Event::Applied { number: 1, ended };
    let moved = record::task(accepted(), vec![transfer(STRANGER, 1)], at(1));
    let once = record::task(moved, failed(1), at(2));
    let twice = record::task(record::task(once.clone(), timer(), at(3)), failed(2), at(4));
    let spent = record::task(
        record::task(twice.clone(), timer(), at(6)),
        failed(3),
        at(7),
    );
    let absent = (verified(2, reads()[2].clone()), 1);
    let application = course(&[(applied(Acted::Failed(None)), 1), absent]);
    let passed = applied(Acted::Completed(evidence("applied")));
    let read = course(&[(passed, 1), (verified(2, Read::Failed(None)), 5)]);
    for (record, due, kind) in [
        (&once, 3, "install"),
        (&twice, 6, "install"),
        (&application, 2, "apply"),
        (&read, 6, "verify"),
    ] {
        let due = rfc3339(at(due));
        let refusal =
            format!("the record keeps open: timer attempt {due}, the wait for its next {kind}");
        assert_eq!(record::safe_pause(record), Err(refusal));
    }
    assert_eq!(record::safe_pause(&spent), Ok(()));
}

/// Group 1, issue 135's sentence 3: the install of version 2, which a transfer to a third name
/// took, ends `failed` a second ahead of the duty's deadline, so its next attempt is due at that
/// deadline. The task the timer brings reads the deadline ahead of the wait and hands the duty
/// to the successor, whose version's install opens at once. Rejects a wait kept across the
/// handoff, and an attempt opened ahead of the deadline's reading.
#[test]
fn the_handoff_drops_the_wait_of_an_install() {
    let moved = record::task(accepted(), vec![transfer(STRANGER, 1)], at(1));
    let failed = vec![installed(1, Acted::Failed(None))];
    let waiting = record::task(moved, failed, at(DUTY_SECONDS - 1));
    assert_eq!(record::open(&waiting)[2..], [attempt(at(DUTY_SECONDS))]);
    let due = vec![Event::Due(Deadline::Attempt)];
    let handed = record::task(waiting, due, at(DUTY_SECONDS));
    let install = Open::Install {
        number: 2,
        version: 3,
        closing: false,
    };
    assert_eq!(record::open(&handed), [timer(Deadline::Request), install]);
    assert_eq!((handed.holder(), handed.version()), (Some(SUCCESSOR), 3));
}

/// Group 2, a cancel request over each state (issue 185): taken as the request's deadline, it
/// leaves the record that a task at that deadline leaves, but for the moments, with the state,
/// what is open and the result written here by hand, and a duty that closes or is closed as it
/// stood. Rejects a cancel request that passes over an open action, one that closes a duty with
/// no application behind it, one that fixes a result over an application that can still write,
/// and one that starts a second close.
#[test]
fn a_cancel_request_over_each_state_leaves_what_the_requests_deadline_leaves() {
    let evidence = |name: &str| evidence(name);
    let standing = record::transition(accepted(), &laid(OWNER, 1, true), at(1));
    let moving = record::task(accepted(), vec![transfer(STRANGER, 1)], at(1));
    let absent = (verified(2, reads()[2].clone()), 3);
    let failed = Event::Applied {
        number: 1,
        ended: Acted::Failed(None),
    };
    let passed = Event::Applied {
        number: 1,
        ended: Acted::Completed(application()),
    };
    let waiting = course(&[(failed, 3), absent]);
    let verifying = course(&[(passed.clone(), 1)]);
    let moved = course(&[(passed, 1), (transfer(STRANGER, 1), 2)]);
    let assignment = Some(Err((Stage::Assignment, None)));
    let absent = Stated::Absent(evidence("absent"));
    let cases = [
        (
            "unassigned",
            unassigned(),
            "closed",
            "reply",
            assignment.clone(),
        ),
        (
            "accepted",
            accepted(),
            "closed",
            "reply",
            assignment.clone(),
        ),
        ("laid", standing, "closed", "reply", assignment.clone()),
        ("moving", moving, "closed", "reply", assignment),
        ("applying", course(&[]), "closing", "install", None),
        (
            "waiting",
            waiting,
            "closed",
            "reply",
            Some(Err((Stage::Application, Some(absent)))),
        ),
        ("verifying", verifying, "closing", "install", None),
        ("moved", moved, "closing", "install", None),
    ];
    for (name, record, state, opens, result) in cases {
        let cancelled = record::task(record.clone(), vec![Event::Cancelled], at(3));
        let out = read_out(&cancelled);
        let open = out["open"].as_array().map_or(&[][..], Vec::as_slice);
        let kinds: Vec<&Value> = open.iter().map(|item| &item["kind"]).collect();
        assert_eq!(
            (&out["state"], kinds),
            (&json!(state), vec![&json!(opens)]),
            "{name}"
        );
        assert_eq!(cancelled.result().cloned(), result, "{name}");
        let deadline = record::task(record, Vec::new(), at(DEADLINE_SECONDS));
        assert!(same(&out, &read_out(&deadline), true), "{name}: {out}");
        assert_eq!(cancelled.result(), deadline.result(), "{name}");
        let again = record::task(cancelled.clone(), vec![Event::Cancelled], at(3));
        assert_eq!(again, cancelled, "{name}: a second cancel request");
    }
    // A laying that no end reached is listed with the reason that stopped naming it.
    let cancelled = record::task(accepted(), vec![Event::Cancelled], at(3));
    assert_eq!(
        read_out(&cancelled)["instructions"],
        json!([{
            "to": OWNER, "version": 1, "file": "/updates/assignments/ada/walk-1.md",
            "at": "1970-01-12T13:46:43.250Z", "outcome": "failed",
            "reason": "a cancel request came ahead of its end",
        }])
    );
}

/// Group 2, a cancel request in the task of the answer that counted (issue 185): the engine
/// hands the answer over first, and the application it makes due does not start, so the failed
/// stage is the assignment, which D6 names where no application started, with the reply alone
/// open. In the task of the duty's timer the request comes ahead of the handoff, as the
/// request's deadline does, and no version is taken. Rejects a result that names an application
/// that never started, and an entry of an action that no driver starts.
#[test]
fn a_cancel_request_in_a_task_of_an_answer_or_of_a_due_handoff_starts_nothing() {
    let counted = record::transition(accepted(), &answer(OWNER), at(1));
    let handoff = record::transition(accepted(), &laid(OWNER, 1, true), at(1));
    for (record, seconds, answers) in [(counted, 1, 1), (handoff, DUTY_SECONDS, 0)] {
        let ended = record::task(record, vec![Event::Cancelled], at(seconds));
        let failed = Err((Stage::Assignment, None));
        assert_eq!(ended.result(), Some(&failed));
        let reply = Open::Reply {
            answered_by: ended.answered_by().map(str::to_owned),
            ended: failed,
        };
        assert_eq!(record::open(&ended), [reply]);
        let out = read_out(&ended);
        assert_eq!(answers_of(&out).len(), answers);
        assert_eq!(out["authority_version"], 1);
        assert_eq!(out.get("actions"), None, "{out}");
        let replied = record::task(ended, vec![Event::Replied { ok: true }], at(seconds));
        read_in_holds(&replied, &read_out(&replied)).expect("the record reads in");
        let written = read_out(&replied)["result"].clone();
        let result = json!({
            "version": 0, "id": "walk-1", "outcome": "failed", "failed_stage": "assignment",
            "live_adoption": "pending",
        });
        assert_eq!(written, result);
    }
}

/// Group 2, a cancel request in the task that reads the end of a laying that stands, at the
/// duty's deadline (issue 185): the instruction is listed under its holder's version, and the
/// request ends the assignment ahead of the handoff, as it does alone. Rejects a handoff between
/// the two, which takes a version with nobody to ask and opens an install.
#[test]
fn a_cancel_request_beside_a_laying_that_stands_comes_ahead_of_the_due_handoff() {
    let named = record::task(accepted(), Vec::new(), at(0));
    let events = vec![Event::Cancelled, laid(OWNER, 1, true)];
    let ended = record::task(named, events, at(DUTY_SECONDS));
    assert_eq!(ended.result(), Some(&Err((Stage::Assignment, None))));
    let out = read_out(&ended);
    assert_eq!(out["authority_version"], 1);
    assert_eq!(out["instructions"][0]["outcome"], "laid");
    assert_eq!(out.get("actions"), None, "{out}");
    assert_eq!(out["open"].as_array().map(Vec::len), Some(1));
    read_in_holds(&ended, &out).expect("the record reads in");
}

/// Group 2, a transfer and a cancel request in one task (issue 185): the transfer's version and
/// holder stand, and the install that it made due, which no driver started, is no entry of the
/// record. So a duty with no application closes at a safe pause, and one whose application failed
/// with the change read absent states that at once, with no close. An install that an earlier
/// task started stays, at the same moment too. Rejects an install of unknown end that never ran,
/// and one that ran taken out.
#[test]
fn a_cancel_request_in_the_task_of_a_transfer_leaves_no_install_that_never_ran() {
    let failed = Event::Applied {
        number: 1,
        ended: Acted::Failed(None),
    };
    let absent = verified(2, reads()[2].clone());
    let waiting = course(&[(failed, 3), (absent, 3)]);
    let stated = Stated::Absent(evidence("absent"));
    let cases = [
        (accepted(), 0, (Stage::Assignment, None)),
        (waiting, 2, (Stage::Application, Some(stated))),
    ];
    for (record, entries, failed) in cases {
        // The driver's way, whose handler reads the transfer ahead of the task's step, and one
        // step with both.
        let handled = record::transition(record.clone(), &transfer(STRANGER, 1), at(3));
        let handled = record::task(handled, vec![Event::Cancelled], at(3));
        let events = vec![Event::Cancelled, transfer(STRANGER, 1)];
        assert_eq!(record::task(record, events, at(3)), handled);
        assert_eq!(handled.result(), Some(&Err(failed)));
        let replied = record::task(handled, vec![Event::Replied { ok: true }], at(4));
        assert_eq!(record::safe_pause(&replied), Ok(()));
        let out = read_out(&replied);
        assert_eq!(out["authority_version"], 2);
        assert_eq!(out["versions"][1]["holder"], STRANGER);
        assert_eq!(out["actions"].as_array().map_or(0, Vec::len), entries);
        read_in_holds(&replied, &out).expect("the record reads in");
    }
    let started = record::task(accepted(), vec![transfer(STRANGER, 1)], at(1));
    let ended = record::task(started, vec![Event::Cancelled], at(1));
    assert_eq!(read_out(&ended)["actions"][0]["outcome"], "unknown");
}

/// The record that a task at `seconds` leaves of `record` by the driver's way, whose handler reads
/// `message` ahead of the task's step with the cancel request; one step with both leaves the same.
fn cancelled_behind(record: Record, message: Event, seconds: u64) -> Record {
    let handled = record::transition(record.clone(), &message, at(seconds));
    let handled = record::task(handled, vec![Event::Cancelled], at(seconds));
    let events = vec![Event::Cancelled, message];
    assert_eq!(record::task(record, events, at(seconds)), handled);
    handled
}

/// Holds that `closing`, as a task at `seconds` left it, closes at `stage` by the install of
/// `version`, its action `number`, and that behind that install's return and a read of absent the
/// reply alone is open, whose result is failed at that stage with that read's effect (E2, D6).
fn closes(closing: Record, number: usize, version: u64, stage: Stage, seconds: u64) {
    let install = Open::Install {
        number,
        version,
        closing: true,
    };
    assert_eq!(record::open(&closing), [install]);
    read_in_holds(&closing, &read_out(&closing)).expect("the closing record reads in");
    let returned = installed(number, Acted::Completed(application()));
    let fenced = record::task(closing, vec![returned], at(seconds + 1));
    let read = Open::Verify {
        number: number + 1,
        version,
        closing: true,
    };
    assert_eq!(record::open(&fenced), [read]);
    let absent = verified(number + 1, reads()[2].clone());
    let ended = record::task(fenced, vec![absent], at(seconds + 2));
    let reply = Open::Reply {
        answered_by: Some(OWNER.to_owned()),
        ended: Err((stage, Some(Stated::Absent(evidence("absent"))))),
    };
    assert_eq!(record::open(&ended), [reply]);
    let replied = record::task(ended, vec![Event::Replied { ok: true }], at(seconds + 3));
    let result = json!({
        "version": 0, "id": "walk-1", "outcome": "failed", "failed_stage": stage.name(),
        "answered_by": OWNER, "effect": "absent", "evidence": evidence("absent"),
        "live_adoption": "pending",
    });
    assert_eq!(read_out(&replied)["result"], result);
}

/// Group 2, a cancel request behind an answer in a task at or behind the request's deadline, over
/// an open application (issue 185): the answer's reading of that deadline closes the duty, and
/// the request changes nothing of a duty that closes, so the close's install stands and is
/// started. Rejects a request that takes that install away, which leaves nothing open: the update
/// then ends with no fence, no read and no result.
#[test]
fn a_cancel_request_behind_an_answer_at_the_requests_deadline_keeps_the_closes_install() {
    for seconds in [DEADLINE_SECONDS, DEADLINE_SECONDS + 1] {
        let closing = cancelled_behind(course(&[]), answer(OWNER), seconds);
        closes(closing, 2, 2, Stage::Application, seconds);
    }
}

/// Group 2, the same task with a transfer in the answer's place, which the closed duty refuses.
#[test]
fn a_cancel_request_behind_a_transfer_at_the_requests_deadline_keeps_the_closes_install() {
    let closing = cancelled_behind(course(&[]), transfer(STRANGER, 1), DEADLINE_SECONDS);
    closes(closing, 2, 2, Stage::Application, DEADLINE_SECONDS);
}

/// Group 2, the same task over an open read: the verification's, and the one behind a failed
/// application, each with either message.
#[test]
fn a_cancel_request_behind_a_message_over_an_open_read_keeps_the_closes_install() {
    let ends = [
        (Acted::Completed(application()), Stage::Verification),
        (Acted::Failed(None), Stage::Application),
    ];
    for (ended, stage) in ends {
        for message in [answer(OWNER), transfer(STRANGER, 1)] {
            let applied = Event::Applied {
                number: 1,
                ended: ended.clone(),
            };
            let closing = cancelled_behind(course(&[(applied, 1)]), message, DEADLINE_SECONDS);
            closes(closing, 3, 2, stage, DEADLINE_SECONDS);
        }
    }
}

/// Group 2, the same task over an application of unknown end with nothing open: its read stated
/// nothing 1 second ahead of the deadline, so the next one waits up to it.
#[test]
fn a_cancel_request_behind_a_message_over_an_uncertain_application_keeps_the_closes_install() {
    let lost = Event::Applied {
        number: 1,
        ended: Acted::Unknown(LOST.to_owned()),
    };
    let silent = verified(2, Read::Failed(None));
    let waiting = course(&[(lost, 1), (silent, DEADLINE_SECONDS - 1)]);
    let next = attempt(at(DEADLINE_SECONDS));
    assert_eq!(record::open(&waiting)[1..], [next]);
    for message in [answer(OWNER), transfer(STRANGER, 1)] {
        let closing = cancelled_behind(waiting.clone(), message, DEADLINE_SECONDS);
        closes(closing, 3, 2, Stage::Application, DEADLINE_SECONDS);
    }
}

/// Group 2, a cancel request behind a message in the task of a due handoff: the handoff's version
/// stands, and its install, which no driver started, is no entry. So a duty with no application
/// fails at its assignment at once, and one with an application that a transfer left unknown
/// closes by the install that the request itself opens, under the version behind the handoff's.
/// Rejects a request that leaves the handoff's install, which never ran, as an entry of unknown
/// end.
#[test]
fn a_cancel_request_behind_a_message_at_the_duty_deadline_takes_the_handoffs_install_away() {
    let standing = record::task(accepted(), vec![laid(OWNER, 1, true)], at(1));
    let ended = cancelled_behind(standing, answer(OWNER), DUTY_SECONDS);
    let out = read_out(&ended);
    assert_eq!(causes(&out), ["accepted", "deadline"]);
    assert_eq!(out.get("actions"), None, "{out}");
    let reply = Open::Reply {
        answered_by: None,
        ended: Err((Stage::Assignment, None)),
    };
    assert_eq!(record::open(&ended), [reply]);

    let returned = installed(2, Acted::Completed(application()));
    let moved = course(&[(transfer(STRANGER, 1), 1), (returned, 2)]);
    let closing = cancelled_behind(moved, answer(STRANGER), DUTY_SECONDS);
    let out = read_out(&closing);
    assert_eq!(causes(&out), ["accepted", "transfer", "deadline", "close"]);
    let actions = out["actions"].as_array().expect("the actions");
    let entries: Vec<_> = (actions.iter())
        .map(|a| {
            (
                a["kind"].clone(),
                a["version"].clone(),
                a["outcome"].clone(),
            )
        })
        .collect();
    let expected = [
        ("apply", 1, "unknown"),
        ("install", 2, "completed"),
        ("verify", 2, "unknown"),
        ("install", 4, "open"),
    ];
    let expected = expected.map(|(kind, version, end)| (json!(kind), json!(version), json!(end)));
    assert_eq!(entries, expected);
    closes(closing, 4, 4, Stage::Application, DUTY_SECONDS);
}

/// Group 2, a cancel request with no message in its task, at the request's deadline: the request
/// itself closes the duty over the open application, by the one install.
#[test]
fn a_cancel_request_alone_at_the_requests_deadline_closes_the_duty_itself() {
    let events = vec![Event::Cancelled];
    let closing = record::task(course(&[]), events, at(DEADLINE_SECONDS));
    closes(closing, 2, 2, Stage::Application, DEADLINE_SECONDS);
}

/// The record that a resume starts at 2 seconds from the owner's assignment, its instruction laid
/// and no answer counted: action 1 is the application of unknown end that the resume entered.
fn resumed() -> Record {
    let standing = record::task(accepted(), vec![laid(OWNER, 1, true)], at(1));
    let set = Record::read_in(&standing.read_out()).expect("the set reads in");
    set.resume(at(2)).expect("a resume at a safe pause")
}

/// The number and the cause of each version of `record`, and the kind, the version and the outcome
/// of each action.
fn taken(record: &Record) -> Value {
    let out = read_out(record);
    let version = |v: &Value| json!([v["version"], v["cause"]]);
    let action = |a: &Value| json!([a["kind"], a["version"], a["outcome"]]);
    let versions: Vec<Value> = entries(&out, "versions").iter().map(version).collect();
    let actions: Vec<Value> = entries(&out, "actions").iter().map(action).collect();
    json!([versions, actions])
}

/// Holds that `record` ended with no result and no reply: nothing is open and nothing is awaited.
fn ends_silent(record: &Record) {
    assert_eq!(record::open(record), []);
    let ended = (record.stage(), record.result(), record.replied());
    assert_eq!(ended, (None, None, None));
    read_in_holds(record, &read_out(record)).expect("the record reads in");
}

/// Group 2, a cancel request in the first task of a resumed duty (issues 185 and 52), ahead of the
/// version that the resume owes: the duty closes by the close's version in the place of the
/// resume's own, over the application that the resume entered, which stays. An answer of the same
/// task, whose handler reads the deadlines and so takes the resume's version, or the handoff's at
/// the duty's deadline, changes nothing of that: a resumed duty takes one version until an install
/// has returned. With no answer counted the close's read leaves a failed assignment. Rejects a
/// request that takes the resume's entry out, which fails the assignment with no fence over what
/// the installation left can still write, and a close behind a version whose install never ran.
#[test]
fn a_cancel_request_in_a_resumed_dutys_first_task_closes_by_the_version_it_owes() {
    let moves = "the duty moves to version 2, whose install has not returned";
    let messages = [
        (None, 3),
        (Some((answer(OWNER), moves)), 3),
        (Some((answer(OWNER), "the duty is lin's")), DUTY_SECONDS),
    ];
    for (message, seconds) in messages {
        let closing = match message {
            None => record::task(resumed(), vec![Event::Cancelled], at(seconds)),
            Some((message, reason)) => {
                let closing = cancelled_behind(resumed(), message, seconds);
                assert_eq!(answers_of(&read_out(&closing))[0]["reason"], reason);
                closing
            }
        };
        let versions = json!([[1, "accepted"], [2, "close"]]);
        let actions = json!([["apply", 1, "unknown"], ["install", 2, "open"]]);
        assert_eq!(taken(&closing), json!([versions, actions]));
        assert_eq!(closing.holder(), None);
        let install = Open::Install {
            number: 2,
            version: 2,
            closing: true,
        };
        assert_eq!(record::open(&closing), [install]);
        read_in_holds(&closing, &read_out(&closing)).expect("the closing record reads in");
        let end = |ended| vec![Event::Cancelled, installed(2, ended)];
        let lost = end(Acted::Unknown(LOST.to_owned()));
        ends_silent(&record::task(closing.clone(), lost, at(seconds + 1)));
        let returned = end(Acted::Completed(application()));
        let fenced = record::task(closing, returned, at(seconds + 1));
        let present = vec![Event::Cancelled, verified(3, reads()[0].clone())];
        let ended = record::task(fenced, present, at(seconds + 2));
        let reply = Open::Reply {
            answered_by: None,
            ended: Err((Stage::Assignment, None)),
        };
        assert_eq!(record::open(&ended), [reply]);
    }
}

/// Group 2, a cancel request while the install of the resumed version is open (issues 185 and 52):
/// it changes nothing there, as the request's deadline does not, and it ends the duty in the task of
/// that install's end. A return closes the duty by the next version, at the duty's deadline too,
/// where the request comes ahead of the handoff; a refusal, a failure and an end with no report end
/// it with no result and no reply, and with no further install. Rejects a request that closes over
/// the open install, whose version the target has not admitted, one that a retry or the settling
/// read overtakes, and one that meets the handoff.
#[test]
fn a_cancel_request_over_a_resumed_install_waits_for_its_end() {
    let opened = record::task(resumed(), Vec::new(), at(3));
    let resume = json!([[1, "accepted"], [2, "resume"]]);
    let actions = json!([["apply", 1, "unknown"], ["install", 2, "open"]]);
    assert_eq!(taken(&opened), json!([resume, actions]));
    for seconds in [4, DUTY_SECONDS] {
        let asked = record::task(opened.clone(), vec![Event::Cancelled], at(seconds));
        assert_eq!(asked, opened, "at {seconds} s");
        let end = |ended| vec![Event::Cancelled, installed(2, ended)];

        let returned = end(Acted::Completed(application()));
        let closing = record::task(asked.clone(), returned, at(seconds));
        let versions = json!([[1, "accepted"], [2, "resume"], [3, "close"]]);
        let actions = json!([
            ["apply", 1, "unknown"],
            ["install", 2, "completed"],
            ["install", 3, "open"],
        ]);
        assert_eq!(taken(&closing), json!([versions, actions]));
        assert_eq!(closing.result(), None);

        for (ended, outcome) in [
            (Acted::Refused(Some(application())), "refused"),
            (Acted::Failed(None), "failed"),
            (Acted::Unknown(LOST.to_owned()), "unknown"),
        ] {
            let silent = record::task(asked.clone(), end(ended), at(seconds));
            let actions = json!([["apply", 1, "unknown"], ["install", 2, outcome]]);
            assert_eq!(taken(&silent), json!([resume, actions]));
            ends_silent(&silent);
        }
    }
}

/// Group 2, a cancel request while no install of the resumed version has returned and none is open
/// (issues 185 and 52), in the wait behind a failed install, at that wait's due moment and behind
/// three failed ones: the duty ends at once with no result and no reply, by no further version and
/// no further install, as at the request's deadline. Rejects a close whose version the target could
/// admit where it would refuse the resumed one, and an install opened behind the request.
#[test]
fn a_cancel_request_with_no_resumed_install_open_ends_the_duty_with_no_result() {
    let failed = |record, number, seconds| {
        let ended = vec![installed(number, Acted::Failed(None))];
        record::task(record, ended, at(seconds))
    };
    let opened = record::task(resumed(), Vec::new(), at(3));
    let waiting = failed(opened, 2, 4);
    assert_eq!(record::open(&waiting).last(), Some(&attempt(at(5))));
    let again = failed(record::task(waiting.clone(), Vec::new(), at(5)), 3, 5);
    let spent = failed(record::task(again, Vec::new(), at(7)), 4, 7);
    assert!(spent.install_spent());
    for (record, seconds, installs) in [(&waiting, 4, 1), (&waiting, 5, 1), (&spent, 8, 3)] {
        let ended = record::task(record.clone(), vec![Event::Cancelled], at(seconds));
        let mut actions = vec![json!(["apply", 1, "unknown"])];
        actions.extend(vec![json!(["install", 2, "failed"]); installs]);
        let versions = json!([[1, "accepted"], [2, "resume"]]);
        assert_eq!(taken(&ended), json!([versions, actions]), "at {seconds} s");
        ends_silent(&ended);
    }
}

/// Group 2, a cancel request behind the return of the resumed version's install (issues 185 and
/// 52), by the rule of any duty: over the settling read the duty closes, since nothing stated the
/// change yet; behind a read of absent, with no answer counted, the assignment fails at once; and
/// where the owner's answer counts in the request's own task, the stage is the application, since
/// the record holds one, the resume's, with what that read stated, and none is started.
#[test]
fn a_cancel_request_behind_a_resumed_installs_return_follows_any_dutys_rule() {
    let opened = record::task(resumed(), Vec::new(), at(3));
    let returned = installed(2, Acted::Completed(application()));
    let reading = record::task(opened, vec![returned], at(4));
    let closing = record::task(reading.clone(), vec![Event::Cancelled], at(5));
    let versions = json!([[1, "accepted"], [2, "resume"], [3, "close"]]);
    let actions = json!([
        ["apply", 1, "unknown"],
        ["install", 2, "completed"],
        ["verify", 2, "unknown"],
        ["install", 3, "open"],
    ]);
    assert_eq!(taken(&closing), json!([versions, actions]));

    let absent = verified(3, reads()[2].clone());
    let settled = record::task(reading, vec![absent], at(5));
    let unanswered = record::task(settled.clone(), vec![Event::Cancelled], at(6));
    assert_eq!(unanswered.result(), Some(&Err((Stage::Assignment, None))));
    let answered = cancelled_behind(settled, answer_as(OWNER, Some(2)), 6);
    let stated = Stated::Absent(evidence("absent"));
    assert_eq!(
        answered.result(),
        Some(&Err((Stage::Application, Some(stated))))
    );
    assert_eq!(answered.answered_by(), Some(OWNER));
    for ended in [unanswered, answered] {
        assert_eq!(ended.version(), 2);
        assert_eq!(ended.opened_actions(), [1, 1, 1]);
        let replied = record::task(ended, vec![Event::Replied { ok: true }], at(7));
        read_in_holds(&replied, &read_out(&replied)).expect("the record reads in");
    }
}

/// The walk's request with its address alone, accepted at the walk's acceptance.
fn unassigned() -> Record {
    let text = format!(
        r#"{{"version": 0, "id": "walk-1", "scope": "reports", "responsibility": "board",
        "target": "dashboard", "change": "Add a row", "duty_deadline_seconds": {DUTY_SECONDS},
        "deadline_seconds": {DEADLINE_SECONDS}, "result": "result.json"}}"#
    );
    Record::accept(parsed(&text), at(0)).expect("the acceptance reads")
}

fn resolved(owner: &str, successor: &str) -> Event {
    Event::Resolved(Ok(Holding {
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

    let held = record::transition(early.clone(), &resolved(STRANGER, SUCCESSOR), at(2));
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
    let counted = record::transition(held.clone(), &answer(STRANGER), at(3));
    assert_eq!(counted.answered_by(), Some(STRANGER));

    let late = record::task(
        unassigned(),
        vec![resolved(STRANGER, SUCCESSOR)],
        at(DUTY_SECONDS),
    );
    assert_eq!((late.holder(), late.version()), (Some(SUCCESSOR), 2));
    assert_eq!(read_out(&late)["successor"], SUCCESSOR);
    assert!(read_out(&late).get("instructions").is_none());

    let missing = record::transition(
        unassigned(),
        &Event::Resolved(Err(NO_HOLDER.to_owned())),
        at(1),
    );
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
    // The read-in and the safe pause hold at each record of this course as at the walk's, as the
    // driver's step of its task leaves it: unassigned, with a refused answer, resolved, answered,
    // resolved behind the duty's deadline, and closed with no holder.
    let course = [
        (&waiting, at(0)),
        (&early, at(1)),
        (&held, at(2)),
        (&counted, at(3)),
        (&late, at(DUTY_SECONDS)),
        (&missing, at(1)),
        (&spent, at(DEADLINE_SECONDS)),
        (&over, at(DEADLINE_SECONDS)),
    ];
    for (record, t) in course {
        let written = record::task(record.clone(), Vec::new(), t);
        read_in_holds(&written, &read_out(&written)).unwrap_or_else(|rule| panic!("{rule}"));
    }
    // An unassigned duty reads in equal in every field: no task has read the duty's deadline.
    assert_eq!(Record::read_in(&waiting.read_out()).ok(), Some(waiting));
}

/// Group 3: a resolved pair that the holders' own check refuses is a resolution that found no
/// holder, whatever the engine carried it from: an empty owner, one that leaves its directory,
/// one longer than a name may be, and a successor equal to the owner each fail the assignment
/// at once, with one failed entry that names no holder and gives the check's reason, while a
/// pair of the longest names is taken. Rejects a pair taken as it was decoded, whose name becomes
/// a directory of its instruction's path or whose handoff hands the duty to its own holder.
#[test]
fn a_resolved_pair_that_fails_the_holders_check_is_no_holder() {
    let (longest, long) = ("k".repeat(200), "k".repeat(201));
    let rule = "expected ASCII letters, digits, - and _ alone, found";
    let cases = [
        ("", SUCCESSOR, format!("field `owner`: {rule} \"\"")),
        (
            "../up",
            SUCCESSOR,
            format!("field `owner`: {rule} \"../up\""),
        ),
        (
            OWNER,
            OWNER,
            "field `successor`: expected a name other than the owner's".to_owned(),
        ),
        (
            &long,
            SUCCESSOR,
            "field `owner`: expected at most 200 bytes".to_owned(),
        ),
        (
            OWNER,
            &long,
            "field `successor`: expected at most 200 bytes".to_owned(),
        ),
    ];
    for (owner, successor, reason) in cases {
        let failed = record::task(unassigned(), vec![resolved(owner, successor)], at(1));
        assert_eq!(failed.result(), Some(&Err((Stage::Assignment, None))));
        assert_eq!(failed.holder(), None);
        let out = read_out(&failed);
        let entry = json!([{
            "version": 1,
            "at": rfc3339(at(1)),
            "outcome": "failed",
            "reason": format!("the address's pair: {reason}"),
        }]);
        assert_eq!(out["instructions"], entry, "{owner:?}, {successor:?}");
        read_in_holds(&failed, &out).unwrap_or_else(|rule| panic!("{rule}"));
    }
    let held = record::task(unassigned(), vec![resolved(&longest, SUCCESSOR)], at(1));
    assert_eq!(held.holder(), Some(longest.as_str()));
}

/// Group 6, the bounds (issue 71): a laying's tries end at the duty's deadline while that
/// deadline would hand the duty on, as for the owner at the acceptance and for a third name that
/// a transfer names ahead of it, and at the request's deadline otherwise: for the successor, by
/// a transfer or by the handoff, and for every name behind the handoff, the owner's own among
/// them, whose instruction of the new version is still to lay. Each laying of a later version
/// is read behind that version's install, which returns a second behind the transfer or the
/// handoff. The resolution's tries end at the request's deadline; the reply, the actions on the
/// target (each one attempt under bounds of its own), the timers and the awaited answer have no
/// bound. Each due moment is the walk's acceptance and the request's own seconds, 20 and 120.
/// Rejects a laying bound by the first holder's name, under which an owner who takes the duty
/// back behind the handoff has a bound that has come and gets no instruction; a laying of the
/// successor's bound to the duty's deadline, which starts nothing behind the handoff; an action
/// on the target bound by the record; and a reply bound to the request's, which a result's
/// directory closed past that deadline leaves unwritten.
#[test]
fn each_open_action_ends_its_tries_at_the_deadline_that_the_record_names() {
    let (duty, deadline) = (Some(at(DUTY_SECONDS)), Some(at(DEADLINE_SECONDS)));
    let bound = |record: &Record, kind: fn(&Open) -> bool| {
        let open = record::open(record);
        let action = open.iter().find(|action| kind(action));
        let action = action.expect("the record keeps the action open");
        (action.clone(), record.bound(action))
    };
    let laying = |record: &Record| bound(record, |action| matches!(action, Open::Lay { .. }));
    let installed = |moving: Record, expected, seconds| {
        let (install, unbound) = bound(&moving, |a| matches!(a, Open::Install { .. }));
        let Open::Install {
            number, version, ..
        } = install
        else {
            unreachable!("an install")
        };
        assert_eq!((version, unbound), (expected, None), "{install:?}");
        let ended = Acted::Completed(application());
        let returned = Event::Installed { number, ended };
        record::task(moving, vec![returned], at(seconds))
    };
    let moved = |from: Record, to, expect, seconds| {
        let moving = record::task(from, vec![transfer(to, expect)], at(seconds));
        installed(moving, expect + 1, seconds + 1)
    };
    let handing = record::task(accepted(), Vec::new(), at(DUTY_SECONDS));
    let handed = installed(handing, 2, DUTY_SECONDS + 1);
    let layings = [
        (accepted(), lay(OWNER, 1), duty),
        (moved(accepted(), STRANGER, 1, 5), lay(STRANGER, 2), duty),
        (
            moved(accepted(), SUCCESSOR, 1, 5),
            lay(SUCCESSOR, 2),
            deadline,
        ),
        (handed.clone(), lay(SUCCESSOR, 2), deadline),
        (
            moved(handed.clone(), STRANGER, 2, DUTY_SECONDS + 2),
            lay(STRANGER, 3),
            deadline,
        ),
        (
            moved(handed, OWNER, 2, DUTY_SECONDS + 2),
            lay(OWNER, 3),
            deadline,
        ),
    ];
    for (record, action, due) in layings {
        assert_eq!(laying(&record), (action, due));
    }

    let applying = record::task(accepted(), vec![answer(OWNER)], at(1));
    let (apply, unbound) = bound(&applying, |a| matches!(a, Open::Apply { .. }));
    assert_eq!(unbound, None, "{apply:?}");
    let Open::Apply { number, .. } = apply else {
        unreachable!("an application")
    };
    let ended = Acted::Completed(application());
    let verifying = record::task(applying, vec![Event::Applied { number, ended }], at(2));
    let (verify, unbound) = bound(&verifying, |a| matches!(a, Open::Verify { .. }));
    assert_eq!(unbound, None, "{verify:?}");
    let Open::Verify { number, .. } = verify else {
        unreachable!("a read")
    };
    let ended = Read::Passed(reading("attempt-1", Some("present")));
    let replying = record::task(verifying, vec![Event::Verified { number, ended }], at(3));
    let resolving = unassigned();
    assert_eq!(resolving.bound(&Open::Resolve), deadline);
    assert!(record::open(&resolving).contains(&Open::Resolve));
    let (reply, unbound) = bound(&replying, |action| matches!(action, Open::Reply { .. }));
    assert_eq!(unbound, None, "{reply:?}");
    for action in record::open(&accepted()) {
        if !matches!(action, Open::Lay { .. }) {
            assert_eq!(accepted().bound(&action), None, "{action:?}");
        }
    }
}

/// Group 6, what a laying's input takes of the record: the acceptance, the successor of the
/// request's pair or of the resolution's return, whether the duty's deadline binds the holder, and
/// who held the duty one version ahead. Each row is worked by hand from its course: the deadline
/// binds the owner and a stranger ahead of 20 seconds, and nobody once a task read it, nor the
/// successor at any time; a version that a further transfer overtook ahead of its install's return
/// is still the one ahead. A resume's version keeps its holder, so nobody is former there, and its
/// acceptance is the first one's. Rejects the task's moment for the acceptance's, `answer by` told
/// by the clock or by the owner's name, and a former holder taken from the first version or from
/// the last one whose install returned.
#[test]
fn a_layings_terms_are_the_records_at_the_task_that_opens_it() {
    let install = |moving: Record, number, seconds| {
        let returned = installed(number, Acted::Completed(application()));
        record::task(moving, vec![returned], at(seconds))
    };
    let to = |from: Record, name, expect, seconds| {
        record::task(from, vec![transfer(name, expect)], at(seconds))
    };
    let strangers = install(to(accepted(), STRANGER, 1, 5), 1, 6);
    let successors = install(to(accepted(), SUCCESSOR, 1, 5), 1, 6);
    let handed = install(
        record::task(accepted(), Vec::new(), at(DUTY_SECONDS)),
        1,
        21,
    );
    let back = install(to(handed.clone(), OWNER, 2, 22), 2, 23);
    let overtaking = install(to(to(accepted(), STRANGER, 1, 5), "kai", 2, 6), 2, 7);
    let address = record::task(unassigned(), vec![resolved("kai", "mira")], at(2));
    let asked = record::task(accepted(), vec![laid(OWNER, 1, true)], at(1));
    let started = asked.resume(at(5)).expect("a safe pause");
    let raised = install(record::task(started, Vec::new(), at(5)), 2, 6);
    let resumed = record::task(raised, vec![verified(3, reads()[2].clone())], at(7));
    let rows = [
        (accepted(), lay(OWNER, 1), SUCCESSOR, true, None),
        (strangers, lay(STRANGER, 2), SUCCESSOR, true, Some(OWNER)),
        (successors, lay(SUCCESSOR, 2), SUCCESSOR, false, Some(OWNER)),
        (handed, lay(SUCCESSOR, 2), SUCCESSOR, false, Some(OWNER)),
        (back, lay(OWNER, 3), SUCCESSOR, false, Some(SUCCESSOR)),
        (overtaking, lay("kai", 3), SUCCESSOR, true, Some(STRANGER)),
        (address, lay("kai", 1), "mira", true, None),
        (resumed, lay(OWNER, 2), SUCCESSOR, true, None),
    ];
    for (record, laying, successor, answer_by, former) in rows {
        assert!(record::open(&record).contains(&laying), "{laying:?}");
        let terms = Terms {
            accepted_at: at(0),
            successor: successor.to_owned(),
            answer_by,
            former: former.map(str::to_owned),
        };
        assert_eq!(record.terms(), terms, "{laying:?}");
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
/// for a record of each word and each state a record at this base reaches, each event in a task
/// of its own and each field written by hand from the case's request and events: the cause
/// reads `accepted`, `deadline`, `transfer` and `close` in turn. A duty moving to a version whose
/// install has not returned reads `moving`, is `active` while an attempt of that install is open
/// and `blocked` while it waits for its next attempt behind a failed one (issue 135), which keeps
/// timers alone as well, and once its attempts are spent, and may not move. A duty whose own
/// deadline a task
/// read while the successor held it keeps its version and may not move, and nor may one that a
/// transfer moves over an open application, which issue 29 assigns anew: behind its install's
/// return it is held, `active` while the read behind the application of unknown end is open and
/// `queued` behind it, and may move again where no task read its deadline. An application that
/// an answer made due reads `blocked` ahead of the driver's step of its task, which keeps the
/// request's timer alone. A refused install
/// over that application closes the duty: `closing`, held by nobody under version 3, `active`
/// while the close's install and then its read are open, and closed behind the read. A duty
/// whose address resolved has the holder and the successor the resolution returned. Rejects a
/// word taken from the stage alone, a word on a closed record or on one whose reply is open, a
/// `may_move` that holds behind a read deadline, over an open application, while the duty moves
/// or while it closes, or that the answer counted ahead of a transfer holds back, an install or a
/// read read as no action on the target, one failed install read as spent, a wait for the next
/// attempt read as an action on the target, a spent install read
/// as anything but timers alone, a cause of an earlier version, a holder or successor read from
/// the request rather than the record, and a summary that carries a field of the record beyond
/// its table.
#[test]
fn a_summary_states_the_duty_as_its_record_holds_it() {
    let (queued, idle, active, blocked) = (
        Some(WorkState::Queued),
        Some(WorkState::Idle),
        Some(WorkState::Active),
        Some(WorkState::Blocked),
    );
    // Each event in a task of its own, so the driver's step opens what it made due.
    let step = |record, event: Event, seconds| record::task(record, vec![event], at(seconds));
    let returned = |number| installed(number, Acted::Completed(application()));
    let accepted_by_owner = Some((OWNER, 1, "accepted"));
    let waiting = accepted();
    assert_eq!(
        waiting.summary(1),
        told(1, accepted_by_owner, "held", queued, true)
    );
    let laid_for_owner = step(waiting, laid(OWNER, 1, true), 1);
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
    let handed = step(handed, returned(1), DUTY_SECONDS);
    assert_eq!(
        handed.summary(4),
        told(4, by_deadline, "held", queued, false)
    );

    let moving = step(accepted(), transfer(SUCCESSOR, 1), 1);
    let to_successor = Some((SUCCESSOR, 2, "transfer"));
    assert_eq!(
        moving.summary(1),
        told(1, to_successor, "moving", active, false)
    );
    // Behind each failed install the duty waits for its next attempt, timers alone open, 1 second
    // and then 2 (issue 135); the wait's timer opens the attempt until the version's are spent.
    let mut spent = moving.clone();
    let mut tell = 1;
    for (number, fails, opens) in [(1, 1, Some(2)), (2, 2, Some(4)), (ATTEMPTS, 4, None)] {
        spent = step(spent, installed(number, Acted::Failed(None)), fails);
        tell += 1;
        let waits = told(tell, to_successor, "moving", blocked, false);
        assert_eq!(spent.summary(tell), waits, "behind install {number}");
        let Some(opens) = opens else { continue };
        spent = step(spent, Event::Due(Deadline::Attempt), opens);
        tell += 1;
        let runs = told(tell, to_successor, "moving", active, false);
        assert_eq!(
            spent.summary(tell),
            runs,
            "behind the wait of install {number}"
        );
    }
    let moved = step(moving, returned(1), 1);
    assert_eq!(
        moved.summary(2),
        told(2, to_successor, "held", queued, true)
    );
    let read = record::task(moved, Vec::new(), at(DUTY_SECONDS));
    assert_eq!(
        read.summary(3),
        told(3, to_successor, "held", queued, false)
    );

    let applying = step(laid_for_owner.clone(), answer(OWNER), 2);
    assert_eq!(
        applying.summary(3),
        told(3, accepted_by_owner, "held", active, false)
    );
    // Ahead of the driver's step of its task the application is due and keeps the request's
    // timer alone.
    let due = record::transition(laid_for_owner, &answer(OWNER), at(2));
    assert_eq!(
        due.summary(3),
        told(3, accepted_by_owner, "held", blocked, false)
    );
    let over = step(applying, transfer(STRANGER, 1), 3);
    let to_stranger = Some((STRANGER, 2, "transfer"));
    assert_eq!(
        over.summary(4),
        told(4, to_stranger, "moving", active, false)
    );
    // Behind the install's return the read of the application of unknown end opens (E1), an
    // action on the target, over an assignment that the transfer opened anew.
    let anew = step(over.clone(), returned(2), 4);
    assert_eq!(anew.summary(5), told(5, to_stranger, "held", active, true));
    let absent = Read::Failed(Some(reading("absent", Some("absent"))));
    let unread = step(anew, verified(3, absent.clone()), 5);
    assert_eq!(
        unread.summary(6),
        told(6, to_stranger, "held", queued, true)
    );

    // A refused install over the application of unknown end that no install fenced closes the
    // duty (E2): version 3, which no name holds, and its install, then the close's read.
    let refused = step(over, installed(2, Acted::Refused(None)), 4);
    let by_close = Some((STRANGER, 3, "close"));
    let closing = |number, state, work_state| Summary {
        holder: None,
        ..told(number, by_close, state, work_state, false)
    };
    assert_eq!(refused.summary(5), closing(5, "closing", active));
    let reading_close = step(refused, returned(3), 5);
    assert_eq!(reading_close.summary(6), closing(6, "closing", active));
    let failed = step(reading_close, verified(4, absent), 6);
    assert!(matches!(record::open(&failed)[..], [Open::Reply { .. }]));
    assert_eq!(failed.summary(7), closing(7, "closed", None));
    let replied = step(failed, Event::Replied { ok: true }, 7);
    assert_eq!(replied.summary(8), closing(8, "closed", None));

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
    let fine = Record::accept(request(), odd)
        .expect("the acceptance reads")
        .summary(1);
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

/// The lists of a read-out, in its order.
const LISTS: [&str; 4] = ["versions", "instructions", "answers", "actions"];

/// The parts of `body`, lines of a read-out, each opening on a line that stands `indent` spaces
/// in, with no comma behind it. An edit works on the text itself, since a text parsed and written
/// again changes its members' order.
fn parts(body: &str, indent: usize) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    for line in body.lines() {
        let text = line.trim_start();
        let opens = line.len() - text.len() == indent && !text.starts_with(['}', ']']);
        match parts.last_mut() {
            Some(part) if !opens => {
                part.push('\n');
                part.push_str(line);
            }
            _ => parts.push(line.to_owned()),
        }
    }
    for part in &mut parts {
        part.truncate(part.trim_end_matches(',').len());
    }
    parts
}

/// The members of the read-out `text`, and the read-out of `members`.
fn members(text: &str) -> Option<Vec<String>> {
    let body = text.strip_prefix("{\n")?.strip_suffix("\n}\n")?;
    Some(parts(body, 2))
}

fn object(members: &[String]) -> String {
    format!("{{\n{}\n}}\n", members.join(",\n"))
}

/// The place of the list `list` among `members`, with its entries; none where it is left out.
fn listed(members: &[String], list: &str) -> Option<(usize, Vec<String>)> {
    let opening = format!("  \"{list}\": [\n");
    let at = members.iter().position(|m| m.starts_with(&opening))?;
    let body = members[at].strip_prefix(&opening)?.strip_suffix("\n  ]")?;
    Some((at, parts(body, 4)))
}

/// Which of a list's entries, by their count, an edit is made at.
type Place = fn(usize) -> usize;

fn newest(entries: usize) -> usize {
    entries - 1
}

/// The read-out `text` with `edit` made on the entries of `list` at `place`; a list it empties is
/// left out, as a read-out leaves it. None where the edit finds no place.
fn with_list(
    text: &str,
    list: &str,
    place: Place,
    edit: impl FnOnce(&mut Vec<String>, usize) -> Option<()>,
) -> Option<String> {
    let mut members = members(text)?;
    let (at, mut entries) = listed(&members, list)?;
    let n = place(entries.len());
    edit(&mut entries, n)?;
    if entries.is_empty() {
        members.remove(at);
    } else {
        members[at] = format!("  \"{list}\": [\n{}\n  ]", entries.join(",\n"));
    }
    Some(object(&members))
}

/// The value of the field `name` of the list's entry `entry`, a string with no quotes.
fn field<'a>(entry: &'a str, name: &str) -> Option<&'a str> {
    let opening = format!("      \"{name}\": ");
    let value = entry.lines().find_map(|line| line.strip_prefix(&opening))?;
    Some(value.trim_end_matches(',').trim_matches('"'))
}

/// Writes `value` in the place of the field `name` of `entry`, a string where it was one.
fn set(entry: &mut String, name: &str, value: &str) -> Option<()> {
    let old = field(entry, name)?;
    let stands = |quote: &str| format!("\"{name}\": {quote}{old}{quote}");
    let quote = match entry.contains(&stands("\"")) {
        true => "\"",
        false => "",
    };
    let new = format!("\"{name}\": {quote}{value}{quote}");
    *entry = entry.replacen(&stands(quote), &new, 1);
    Some(())
}

/// Changes the field `name` of `entry` to the word behind its own in `words`, in turn.
fn turned(entry: &mut String, name: &str, words: &[&str]) -> Option<()> {
    let at = words.iter().position(|w| Some(*w) == field(entry, name))?;
    set(entry, name, words[(at + 1) % words.len()])
}

/// Raises the version that `entry` states by one, where the form holds a greater number.
fn raised(entry: &mut String) -> Option<()> {
    let version: u64 = field(entry, "version")?.parse().ok()?;
    set(entry, "version", &version.checked_add(1)?.to_string())
}

fn moment(entry: &str, name: &str) -> Option<SystemTime> {
    parse_rfc3339(field(entry, name)?)
}

/// The read-out `text` with the moment of the version at `place` moved: where `list` is
/// `versions` onto the moment of the version ahead of it, else onto the nearest moment of an entry
/// of `list` that is not its own; and where `past` holds, one millisecond past that version's
/// moment or the nearest one, its own among them.
fn stepped(text: &str, place: Place, list: &str, past: bool) -> Option<String> {
    let (_, entries) = listed(&members(text)?, list)?;
    with_list(text, "versions", place, |versions, n| {
        let own = moment(&versions[n], "at")?;
        let apart = |at: SystemTime| at.max(own).duration_since(at.min(own)).ok();
        let onto = match list {
            "versions" => moment(&versions[n.checked_sub(1)?], "at")?,
            _ => (entries.iter())
                .flat_map(|e| ["at", "started_at", "ended_at"].map(|name| moment(e, name)))
                .flatten()
                .filter(|at| past || *at != own)
                .min_by_key(|at| apart(*at))?,
        };
        let further = Duration::from_millis(u64::from(past));
        set(&mut versions[n], "at", &rfc3339(onto + further))
    })
}

/// An edit of a read-out at a place of its list; the turn chooses the member that one takes out.
type Edit = Box<dyn Fn(&str, Place, usize) -> Option<String> + Sync>;

/// The kinds of edit, each by its line's name in the kept file.
fn kinds() -> Vec<(String, Edit)> {
    type Own = fn(&mut Vec<String>, usize) -> Option<()>;
    fn on(list: &'static str, edit: Own) -> Edit {
        Box::new(move |text, place, _| with_list(text, list, place, edit))
    }
    let mut kinds: Vec<(String, Edit)> = Vec::new();
    let whole: [(&str, Own); 3] = [
        ("out", |entries, n| {
            entries.remove(n);
            Some(())
        }),
        ("twice", |entries, n| {
            entries.insert(n, entries[n].clone());
            Some(())
        }),
        ("exchanged", |entries, n| {
            entries.swap(n.checked_sub(1)?, n);
            Some(())
        }),
    ];
    for list in LISTS {
        kinds.extend(whole.map(|(name, edit)| (format!("{list}-{name}"), on(list, edit))));
    }
    let fields: [(&str, &'static str, Own); 6] = [
        ("version-number", "versions", |v, n| raised(&mut v[n])),
        ("version-holder", "versions", |v, n| {
            let other = match field(&v[n], "holder")? {
                OWNER => SUCCESSOR,
                _ => OWNER,
            };
            set(&mut v[n], "holder", other)
        }),
        ("version-cause", "versions", |v, n| {
            let other = match field(&v[n], "cause")? {
                "transfer" => "deadline",
                _ => "transfer",
            };
            set(&mut v[n], "cause", other)
        }),
        ("action-kind", "actions", |a, n| {
            turned(&mut a[n], "kind", &["install", "apply", "verify"])
        }),
        ("action-outcome", "actions", |a, n| {
            let words = ["open", "completed", "failed", "refused", "unknown"];
            turned(&mut a[n], "outcome", &words)
        }),
        ("action-version", "actions", |a, n| raised(&mut a[n])),
    ];
    kinds.extend(fields.map(|(name, list, edit)| (name.to_owned(), on(list, edit))));
    for list in LISTS {
        for (way, past) in [("onto", false), ("past", true)] {
            let edit: Edit = Box::new(move |text, place, _| stepped(text, place, list, past));
            kinds.push((format!("version-{way}-{list}"), edit));
        }
    }
    let out: Edit = Box::new(|text, _, turn| {
        let mut members = members(text)?;
        members.remove(turn % members.len());
        Some(object(&members))
    });
    kinds.push(("member-out".to_owned(), out));
    kinds
}

/// What the read-in makes of `text`: the record's read-out and a line for each thing read of the
/// record, or the line of its refusal. A moment that a line gives by itself is in nanoseconds; the
/// read-out, the summary and the words of a refused safe pause keep their own forms.
fn verdict(text: &str) -> Result<String, String> {
    let read = Record::read_in(text).map_err(|refused| format!("{refused}\n"))?;
    let nanos = |at: SystemTime| {
        let since = at.duration_since(UNIX_EPOCH);
        u64::try_from(since.expect("a moment behind 1970").as_nanos()).expect("ahead of 2554")
    };
    let kept = |item: &Open| match item {
        Open::Timer { deadline, due } => json!(["timer", deadline, nanos(*due)]),
        Open::Lay { name, version } => json!(["lay", name, version]),
        Open::Answer => json!(["answer"]),
        Open::Resolve => json!(["resolve"]),
        Open::Install {
            number,
            version,
            closing,
        } => json!(["install", number, version, closing]),
        Open::Apply { number, version } => json!(["apply", number, version]),
        Open::Verify {
            number,
            version,
            closing,
        } => json!(["verify", number, version, closing]),
        Open::Reply { answered_by, ended } => match ended {
            Ok(evidence) => json!(["reply", answered_by, evidence]),
            Err((stage, stated)) => json!(["reply", answered_by, stage, stated]),
        },
    };
    let mut lines: Vec<Value> = kept_open(&read).iter().map(kept).collect();
    lines.push(json!(["safe_pause", record::safe_pause(&read).err()]));
    let ends = read.ends().iter();
    lines.extend(ends.map(|(stage, at)| json!(["ends", stage, nanos(*at)])));
    let terms = read.terms();
    let (accepted, successor) = (nanos(terms.accepted_at), terms.successor);
    lines.extend([
        json!(["last_moment", nanos(read.last_moment())]),
        json!(["handoff_due", read.handoff_due()]),
        json!(["terms", accepted, successor, terms.answer_by, terms.former]),
        json!(["answered_by", read.answered_by()]),
        json!(["replied", read.replied()]),
        json!(read.summary(1)),
    ]);
    let lines: String = lines.iter().map(|line| format!("{line}\n")).collect();
    Ok(read.read_out() + &lines)
}

/// The verdicts of `texts` in their order, as one run of bytes, with the counts of what was read.
struct Verdicts<'a> {
    texts: Box<dyn Iterator<Item = String> + 'a>,
    left: Cursor<String>,
    count: usize,
    refused: usize,
    copy: Option<File>,
}

impl std::io::Read for Verdicts<'_> {
    fn read(&mut self, piece: &mut [u8]) -> std::io::Result<usize> {
        loop {
            let given = self.left.read(piece)?;
            let Some(text) = (given == 0).then(|| self.texts.next()).flatten() else {
                return Ok(given);
            };
            self.count += 1;
            let verdict = verdict(&text);
            self.refused += usize::from(verdict.is_err());
            if let Some(copy) = &mut self.copy {
                // An accepted text stands in its verdict, as the read-out of its record.
                let refused = verdict.as_ref().err().map_or("", |_| &text);
                let verdict = verdict.as_ref().unwrap_or_else(|line| line);
                write!(copy, "text {}\n{refused}{verdict}", self.count)?;
            }
            self.left = Cursor::new(verdict.unwrap_or_else(|line| line));
        }
    }
}

/// The new directory `$TMPDIR/<name>` where the environment's `READ_IN_VERDICTS` gives a name: one
/// plain name of nothing that stands, so a run writes over no earlier one's verdicts. The cases
/// of the kept file share it, each line a file of its own.
fn verdicts_dir() -> Option<&'static Path> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    let made = || {
        let name = PathBuf::from(std::env::var_os("READ_IN_VERDICTS")?);
        let plain = name.file_name() == Some(name.as_os_str());
        assert!(plain, "READ_IN_VERDICTS gives no plain name: {name:?}");
        let dir = std::env::temp_dir().join(name);
        std::fs::create_dir(&dir).unwrap_or_else(|e| panic!("READ_IN_VERDICTS: {dir:?}: {e}"));
        Some(dir)
    };
    DIR.get_or_init(made).as_deref()
}

/// The kept file's line `line`: its name, the count of `texts`, the count refused, and the SHA-256
/// of their verdicts, which a file of `dir` takes as well where one is given.
fn judged<'a>(line: &str, texts: impl Iterator<Item = String> + 'a, dir: Option<&Path>) -> String {
    let copy = dir.map(|dir| File::create_new(dir.join(line)).expect("a new file of the verdicts"));
    let mut verdicts = Verdicts {
        texts: Box::new(texts),
        left: Cursor::default(),
        count: 0,
        refused: 0,
        copy,
    };
    let (_, digest) = checkpoint::sha256(&mut verdicts).expect("the verdicts read");
    format!("{line} {} {} {digest}", verdicts.count, verdicts.refused)
}

/// The kept file's lines of the walk's texts where `walked`, else those of the seeded courses,
/// whose names begin `seeded-`.
fn kept_lines(walked: bool) -> Vec<&'static str> {
    let kept = include_str!("transitions/read_in_verdicts");
    let seeded = |line: &&str| line.starts_with("seeded-") != walked;
    kept.lines().filter(seeded).collect()
}

/// Whether three or more versions of the read-out `text` stand at one moment: two later ones,
/// each next to the other, state one moment, at which the one ahead of them stands as well.
fn crowded(text: &str) -> bool {
    let versions = members(text).and_then(|members| listed(&members, "versions"));
    let later = |versions: &[String]| {
        let mut pairs = versions.windows(2).skip(1);
        pairs.any(|pair| field(&pair[0], "at") == field(&pair[1], "at"))
    };
    versions.is_some_and(|(_, versions)| later(&versions))
}

/// The walk's request moved 2,000 times between its two names, each move behind the counted
/// answer of the holder it takes the duty from: the answer, the transfer, the return of its
/// install and the laying of the new holder's instruction, each a task a millisecond behind the
/// one before. The last read finds the change absent, so the record stands at a safe pause.
fn moved_often() -> Record {
    let step = |record: Record, event: Event| {
        let last = record.last_moment();
        record::task(record, vec![event], last + Duration::from_millis(1))
    };
    // The number of the one action on the target that the record keeps open.
    let opened = |record: &Record| {
        let number = record::open(record).iter().find_map(|item| match item {
            Open::Install { number, .. } | Open::Verify { number, .. } => Some(*number),
            _ => None,
        });
        number.expect("an install or a read is open")
    };
    let start = step(accepted(), laid(OWNER, 1, true));
    let moved = (1..=2000).fold(start, |record, version| {
        let (from, to) = match version % 2 {
            1 => (OWNER, SUCCESSOR),
            _ => (SUCCESSOR, OWNER),
        };
        let record = step(record, answer_as(from, Some(version)));
        let record = step(record, transfer(to, version));
        let number = opened(&record);
        let returned = own_act(Acted::Completed(application()), number);
        let record = step(record, installed(number, returned));
        step(record, laid(to, version + 1, true))
    });
    let number = opened(&moved);
    step(
        moved,
        verified(number, own_read(reads()[2].clone(), number)),
    )
}

/// Group 8, the read-in keeps every verdict: each distinct read-out of the walk of every order of
/// events as it stands, and once more under one kind of edit, the kinds by turns along the walk's
/// order, where a kind that finds no place in a text, or leaves it as it is, gives way to the
/// next; and one record of 2,000 moves as it stands and under each kind that finds a place at the
/// first, a middle and the newest entry, so a number far from 1 is judged. The read-outs in which
/// three or more versions stand at one moment have a line of their own. Each of these lines of
/// `transitions/read_in_verdicts` is the kind, the count of its texts, the count refused and the
/// SHA-256 of the texts' verdicts ([`verdict`]) in their order. The file was made by the read-in
/// that walked a list for each entry of another, at the commit that added it, from the lines this
/// case prints. A line differs where a verdict of the read-in changed, and also where the walk
/// reaches other texts or what [`verdict`] prints of a record changed; such a change makes the file
/// again in a commit that leaves the read-in as it stands. A change of the read-in rewrites a line
/// only where it means to change a verdict. `READ_IN_VERDICTS=<name>` writes each line's texts and
/// verdicts to a file of the directory `<name>` under `$TMPDIR`, so two builds' directories
/// compared name the text. Rejects a read-in that takes a text the former refused, refuses one it
/// took, or refuses it by another rule; one that finds a single version at a moment where two or
/// three stand; an index past a list's end; an end of a stage filled from another entry; and a
/// walk of the lists merged by their moments.
#[test]
fn every_text_of_the_walk_has_the_verdict_that_the_kept_file_holds() {
    let dir = verdicts_dir();
    let texts = &every_order().texts;
    let started = Instant::now();
    let kinds = kinds();
    let edited = |kind: usize, n: usize, text: &str, place: Place| {
        let edited = kinds[kind].1(text, place, n / kinds.len());
        edited.filter(|edited| edited != text)
    };
    let mut plain = [Vec::new(), Vec::new()];
    let mut turns = vec![Vec::new(); kinds.len()];
    for (n, text) in texts.iter().enumerate() {
        plain[usize::from(crowded(text))].push(n);
        let mut turn = (n..).map(|kind| kind % kinds.len()).take(kinds.len());
        let kind = turn.find(|kind| edited(*kind, n, text, newest).is_some());
        turns[kind.expect("each text has a member to take out")].push(n);
    }
    let made: Vec<String> = thread::scope(|scope| {
        let (edited, kinds) = (&edited, &kinds);
        let names = ["as-it-stands", "three-versions-at-one-moment"];
        let as_they_stand = names.into_iter().zip(&plain).map(|(line, of)| {
            let texts = of.iter().map(|n| texts[*n].to_string());
            scope.spawn(move || judged(line, texts, dir))
        });
        let mut lines: Vec<_> = as_they_stand.collect();
        for (kind, of) in turns.iter().enumerate() {
            let again = move |n: &usize| edited(kind, *n, &texts[*n], newest);
            let line = move || judged(&kinds[kind].0, of.iter().filter_map(again), dir);
            lines.push(scope.spawn(line));
        }
        lines.push(scope.spawn(move || {
            let places: [Place; 3] = [|_| 0, |entries| entries / 2, newest];
            let whole = moved_often().read_out();
            let turns = (0..places.len() * kinds.len())
                .filter_map(|n| edited(n % kinds.len(), n, &whole, places[n / kinds.len()]));
            judged(
                "moved-2000-times",
                std::iter::once(whole.clone()).chain(turns),
                dir,
            )
        }));
        let join = |line: thread::ScopedJoinHandle<String>| line.join().expect("a line");
        lines.into_iter().map(join).collect()
    });
    let took = started.elapsed();
    eprintln!("{} read-outs of the walk, judged in {took:?}", texts.len());
    println!("{}", made.join("\n"));
    let kept = kept_lines(true);
    for (made, kept) in made.iter().zip(&kept) {
        assert_eq!(
            made, kept,
            "a kind, its texts, those refused, their verdicts"
        );
    }
    assert_eq!(made.len(), kept.len(), "the lines");
}

/// The turns of a seeded course and of its edits: a generator whose numbers the seed alone fixes,
/// so a run in a fresh process makes the texts of a line of the kept file again.
struct Turns(u64);

impl Turns {
    fn of(seed: u64) -> Turns {
        Turns(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    /// The next number below `bound`, and 0 below none.
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let high = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40;
        usize::try_from(high).expect("24 bits") % bound.max(1)
    }

    /// One of `all` by the next number; none of none.
    fn pick<'a, T>(&mut self, all: &'a [T]) -> Option<&'a T> {
        all.get(self.below(all.len()))
    }
}

/// The read-outs of the course of the seed `seed`, one behind the acceptance, each task and each
/// resume. The request names the walk's pair or none, under one of four pairs of deadlines. Each
/// of up to 30 tasks stands at the moment of the one before, at an open timer's due moment or the
/// millisecond behind it, or milliseconds or a second later, and holds one to three events: an
/// answer, a transfer, a cancel request, or an end of something open, each end that [`ends_of`]
/// gives, so installs, applications and reads fail, end with no report and are tried again behind
/// their waits. At a safe pause, at times, the course goes on from a resume of the read-out read
/// in, as a successor's does.
fn seeded_course(seed: u64) -> Vec<String> {
    let mut turns = Turns::of(seed);
    let pair = match turns.below(5) {
        0 => String::new(),
        _ => format!(r#""owner": "{OWNER}", "successor": "{SUCCESSOR}", "#),
    };
    let (duty, close) = [(20, 120), (0, 120), (5, 10), (2, 4)][turns.below(4)];
    let request = parsed(&format!(
        r#"{{"version": 0, "id": "walk-1", "scope": "reports", "responsibility": "board",
        "target": "dashboard", "change": "Add a row", {pair}"duty_deadline_seconds": {duty},
        "deadline_seconds": {close}, "result": "result.json"}}"#
    ));
    let mut record = Record::accept(request, at(0)).expect("the acceptance reads");
    let mut now = at(0);
    let mut texts = vec![record.read_out()];
    let later = [0, 1, 2, 3, 500, 3000].map(Duration::from_millis);
    for _ in 0..3 + turns.below(28) {
        let open = record::open(&record);
        if open.is_empty() {
            break;
        }
        let far = turns.below(4) == 0;
        let due = |item: &Open| match item {
            Open::Timer { deadline, due } if far || *deadline == Deadline::Attempt => {
                Some(*due).filter(|due| *due >= now)
            }
            _ => None,
        };
        let dues: Vec<SystemTime> = open.iter().filter_map(due).collect();
        now = match (turns.below(8), turns.pick(&dues)) {
            (0 | 1, _) => now,
            (2..=4, Some(due)) => *due + later[turns.below(2)],
            (5, _) => now + Duration::from_secs(1),
            _ => now + later[1 + turns.below(3)],
        };
        let version = record.version();
        let mut events = Vec::new();
        for _ in 0..1 + turns.below(3) {
            let name = NAMES[turns.below(NAMES.len())];
            let named = [None, Some(version), Some(1), Some(2), Some(3), Some(4)];
            let ends = turns.pick(&open).map(ends_of).unwrap_or_default();
            events.extend(match turns.below(10) {
                0 if turns.below(6) == 0 => Some(nobody(NO_ANSWER)),
                0 | 1 => Some(answer_as(name, named[turns.below(named.len())])),
                2 => Some(transfer(name, version)),
                3 if turns.below(8) == 0 => Some(Event::Cancelled),
                way if way % 2 == 0 => ends.first().cloned(),
                _ => turns.pick(&ends).cloned(),
            });
        }
        record = record::task(record, events, now);
        texts.push(record.read_out());
        let resumes = turns.below(4) == 0 && record::safe_pause(&record).is_ok();
        let start = now + later[turns.below(later.len())];
        let set = resumes.then(|| Record::read_in(&record.read_out()).ok());
        if let Some(resumed) = set.flatten().and_then(|set| set.resume(start).ok()) {
            (record, now) = (resumed, start);
            texts.push(record.read_out());
        }
    }
    texts
}

/// The read-out `text` under one edit that `turns` chooses. One in nine is a kind of `kinds` at
/// the first, a middle or the newest entry of its list, and one the word of `state` changed. Each
/// other is made on one entry of one list: a field taken out; a field's value changed to the one
/// that another entry of the list states; a field that the entry lacks added where another entry
/// states it; a moment moved onto any moment that the text states, or one millisecond to either
/// side of it; or a number changed to the one below it or above it, to 0 or to the greatest that
/// the form holds. None where the edit finds no place.
fn seeded_edit(text: &str, kinds: &[(String, Edit)], turns: &mut Turns) -> Option<String> {
    let way = turns.below(9);
    if way == 0 {
        let places: [Place; 3] = [|_| 0, |entries| entries / 2, newest];
        let (place, turn) = (places[turns.below(3)], turns.below(16));
        return turns.pick(kinds)?.1(text, place, turn);
    }
    if way == 1 {
        let words = ["held", "moving", "closing", "closed", "unassigned"];
        let mut members = members(text)?;
        let state = members.iter_mut().find(|m| m.starts_with("  \"state\""))?;
        *state = format!("  \"state\": \"{}\"", words[turns.below(words.len())]);
        return Some(object(&members));
    }
    let stated = |line: &str| parse_rfc3339(line.split('"').nth(3)?);
    let moments: Vec<SystemTime> = text.lines().filter_map(stated).collect();
    let name = |line: &String| line.split('"').nth(1).map(str::to_owned);
    let fields = |entry: &String| -> Vec<String> {
        let lines = entry.lines().filter(|line| line.starts_with("      "));
        lines
            .map(|line| line.trim_end_matches(',').to_owned())
            .collect()
    };
    let list = LISTS[turns.below(LISTS.len())];
    with_list(text, list, newest, |entries, _| {
        let (n, m) = (turns.below(entries.len()), turns.below(entries.len()));
        let (mut own, other) = (fields(&entries[n]), fields(&entries[m]));
        let k = turns.below(own.len());
        let field = name(own.get(k)?);
        let lacked = |line: &&String| !own.iter().any(|held| name(held) == name(line));
        match way {
            2 => drop(own.remove(k)),
            3 | 4 => own[k] = other.iter().find(|line| name(line) == field)?.clone(),
            5 => {
                let lacking: Vec<&String> = other.iter().filter(lacked).collect();
                let line = *turns.pick(&lacking)?;
                let held = |ahead: &String| own.iter().position(|held| name(held) == name(ahead));
                let ahead = other.iter().take_while(|ahead| *ahead != line);
                let place = ahead.filter_map(held).last().map_or(0, |place| place + 1);
                own.insert(place, line.clone());
            }
            6 | 7 => {
                let timed = (0..own.len()).filter(|k| stated(&own[*k]).is_some());
                let timed: Vec<usize> = timed.collect();
                let (k, onto) = (*turns.pick(&timed)?, *turns.pick(&moments)?);
                let millisecond = Duration::from_millis(1);
                let onto = [onto, onto + millisecond, onto - millisecond][turns.below(3)];
                own[k] = format!("      \"{}\": \"{}\"", name(&own[k])?, rfc3339(onto));
            }
            _ => {
                let number = |k: &usize| own[*k].rsplit(' ').next()?.parse::<u64>().ok();
                let counted: Vec<usize> = (0..own.len()).filter(|k| number(k).is_some()).collect();
                let k = *turns.pick(&counted)?;
                let stands = number(&k)?;
                let other = [
                    stands.saturating_sub(1),
                    stands.saturating_add(1),
                    0,
                    u64::MAX,
                ];
                own[k] = format!("      \"{}\": {}", name(&own[k])?, other[turns.below(4)]);
            }
        }
        entries[n] = format!("    {{\n{}\n    }}", own.join(",\n"));
        Some(())
    })
}

/// The texts of the courses of `seeds`: each read-out of each course as it stands and, behind it,
/// four times more under one seeded edit, or under two, where the edits find a place.
fn seeded_texts(
    seeds: std::ops::Range<u64>,
    kinds: &[(String, Edit)],
) -> impl Iterator<Item = String> + '_ {
    seeds.flat_map(move |seed| {
        let mut turns = Turns::of(!seed);
        let mut texts = Vec::new();
        for text in seeded_course(seed) {
            let mut edits = Vec::new();
            for _ in 0..4 {
                let mut edited = seeded_edit(&text, kinds, &mut turns);
                if turns.below(3) == 0 {
                    let once = edited.as_deref();
                    let twice = once.and_then(|once| seeded_edit(once, kinds, &mut turns));
                    edited = twice.or(edited);
                }
                edits.extend(edited.filter(|edited| *edited != text));
            }
            texts.push(text);
            texts.append(&mut edits);
        }
        texts
    })
}

/// The seeds of one line of the seeded courses, and the count of such lines.
const SEEDS: u64 = 1_250;
const SEEDED_LINES: u64 = 16;

/// Group 8, the read-in keeps every verdict on texts that the walk leaves out: the read-outs of
/// 20,000 seeded courses ([`seeded_course`]), which hold records behind a resume, retries behind
/// failed installs, applications and reads, and requests that name no pair, each as it stands and
/// under seeded edits ([`seeded_edit`]) of any entry's fields, one or two to a text. Each line of
/// `transitions/read_in_verdicts` that begins `seeded-` is the first of its 1,250 seeds, the count
/// of its texts, the count refused and the SHA-256 of their verdicts ([`verdict`]) in their order.
/// The lines were made as the walk's were, by the read-in that walked a list for each entry of
/// another: from what this case prints over `src/update/record.rs` of the commit that added the
/// file. The change of issue 355 wrote ten of them again, since it refuses a transfer's version
/// behind the mark of a resume. A line's seeds make its texts again in any process, and
/// `READ_IN_VERDICTS` writes them with their verdicts as the walk's case does. Rejects a read-in
/// that takes an answer in a name
/// that its version did not hold; one that searches the stated moments out of their order; one
/// that holds a version to wait at the moment of its own step or of its install's return; one
/// that takes an action under a version that did not stand at its start; one that finds the first
/// version by a number below it; one that leaves a close's version under another word than
/// `closing` to the later rules; and a refused safe pause that gives an unfenced application
/// under the fence's own version the words of an unread one.
#[test]
fn every_text_of_the_seeded_courses_has_the_verdict_that_the_kept_file_holds() {
    let (dir, kinds) = (verdicts_dir(), kinds());
    let started = Instant::now();
    let made: Vec<String> = thread::scope(|scope| {
        let kinds = &kinds;
        let line = |first: u64| {
            let texts = seeded_texts(first..first + SEEDS, kinds);
            move || judged(&format!("seeded-{first}"), texts, dir)
        };
        let lines = (0..SEEDED_LINES).map(|n| scope.spawn(line(n * SEEDS)));
        let lines: Vec<_> = lines.collect();
        let join = |line: thread::ScopedJoinHandle<String>| line.join().expect("a line");
        lines.into_iter().map(join).collect()
    });
    eprintln!("the seeded courses, judged in {:?}", started.elapsed());
    println!("{}", made.join("\n"));
    let kept = kept_lines(false);
    for (made, kept) in made.iter().zip(&kept) {
        assert_eq!(
            made, kept,
            "a first seed, its texts, those refused, their verdicts"
        );
    }
    assert_eq!(made.len(), kept.len(), "the lines");
}

/// Group 1, the entry that a refused safe pause names: a transfer's install ends twice with no
/// report and returns at the third attempt, so the first two entries owe a read each and the
/// record keeps open its timers and the answer alone. The refusal names action 1. Rejects a walk
/// of the actions from the last one that names the first it meets.
#[test]
fn a_safe_pause_refused_over_two_entries_that_owe_names_the_first() {
    let lost = |number| vec![installed(number, Acted::Unknown(LOST.to_owned()))];
    let returned = installed(3, Acted::Completed(application()));
    let tasks = [
        vec![transfer(SUCCESSOR, 1)],
        lost(1),
        lost(2),
        vec![returned],
        vec![laid(SUCCESSOR, 2, true)],
    ];
    let step = |record, (events, seconds)| record::task(record, events, at(seconds));
    let record = tasks.into_iter().zip(1..).fold(accepted(), step);
    let rests = [
        timer(Deadline::Request),
        timer(Deadline::Duty),
        Open::Answer,
    ];
    assert_eq!(record::open(&record), rests);
    let refusal =
        "action 1 (install) reads unknown: no read behind it stated the change present or absent";
    assert_eq!(record::safe_pause(&record), Err(refusal.to_owned()));
}

/// Group 1, the rule of `state`: the accepted request's read-out that states `closing`, where no
/// close took a version, is refused by that rule's own words. Rejects a read-in that leaves the
/// word to the comparison with the record it builds, which names the field with other words.
#[test]
fn a_closing_state_with_no_closes_version_is_refused_by_its_own_rule() {
    let text = accepted().read_out();
    let closing = text.replacen("\"state\": \"held\"", "\"state\": \"closing\"", 1);
    let refused = Record::read_in(&closing).expect_err("no close stands");
    let line = "field `state`: expected `closing` exactly where the close's version stands and \
        the duty is not closed";
    assert_eq!(refused.to_string(), line);
}

/// Group 8, three rules that ask of the other entries, each broken in a way that no text of the
/// kept file breaks it, on the read-out of a course edited by hand. A further application under
/// version 2 behind one of unknown end is refused, since the return of version 2's own install
/// fences nothing of version 2. A refusal at the target under version 2 with version 3 behind it is
/// refused, since a refusal ends the duty. An answer read 1 second behind the duty's deadline and
/// ahead of the handoff is refused at `versions` while version 2 waits for its install, since a
/// transfer's version, unlike a resume's, holds no deadline back. Rejects a fence that counts the
/// entry's own version, a refusal that looks at no entry behind it, and a wait that holds of any
/// version's install.
#[test]
fn a_text_that_breaks_one_rule_on_the_other_entries_is_refused_by_it() {
    let run = |tasks: Vec<(Event, u64)>| {
        let step = |record, (event, seconds)| record::task(record, vec![event], at(seconds));
        tasks.into_iter().fold(accepted(), step).read_out()
    };
    let returned = |number| installed(number, Acted::Completed(application()));
    let again = run(vec![
        (transfer(SUCCESSOR, 1), 1),
        (returned(1), 2),
        (answer(SUCCESSOR), 3),
        (
            Event::Applied {
                number: 2,
                ended: Acted::Failed(None),
            },
            4,
        ),
        (verified(3, reads()[2].clone()), 6),
    ]);
    let failed = "\"outcome\": \"failed\"";
    let unknown = format!("\"outcome\": \"unknown\",\n      \"reason\": \"{LOST}\"");
    let moved = run(vec![
        (transfer(STRANGER, 1), 1),
        (installed(1, Acted::Failed(None)), 2),
        (transfer(SUCCESSOR, 2), 2),
        (returned(2), 3),
    ]);
    let refusal = failed.replace("failed", "refused");
    let handed = run(vec![
        (transfer(STRANGER, 1), 17),
        (nobody(NO_ANSWER), 18),
        (returned(1), 19),
        (Event::Due(Deadline::Duty), 20),
    ]);
    let to = |text: &str, from, to| text.replace(&rfc3339(at(from)), &rfc3339(at(to)));
    let late = to(&to(&to(&handed, 19, 23), 20, 23), 18, 21);
    for (text, broken, field) in [
        (&again, again.replacen(failed, &unknown, 1), "actions"),
        (&moved, moved.replacen(failed, &refusal, 1), "actions"),
        (&handed, late, "versions"),
    ] {
        Record::read_in(text).expect("the course's own read-out reads in");
        assert_ne!(*text, broken, "nothing changed");
        let refused = Record::read_in(&broken).expect_err(&broken);
        assert_eq!(refused.field(), Some(field), "{refused}\n{broken}");
    }
}

/// Group 8, the moment that names the present laying comes back through the read-in: a duty that a
/// transfer gave to a third name is held from the return of version 2's install at 2 seconds, and
/// that task names the new holder's laying. A cancel request in a second task of that same moment
/// stops naming a laying that the record, which tells a task by its time, reads as named in that
/// same task, so the duty fails with no entry of it; one a second later lists the laying as failed
/// by the request. The record read in from the read-out gives what the record never read out gives,
/// at both. Rejects a read-in that takes the first version's moment for the one that named the
/// present laying, which lists an entry at the first.
#[test]
fn a_moved_duty_read_in_lists_no_laying_that_its_own_moment_named() {
    let moving = record::task(accepted(), vec![transfer(STRANGER, 1)], at(1));
    let returned = installed(1, Acted::Completed(application()));
    let held = record::task(moving, vec![returned], at(2));
    assert!(record::open(&held).contains(&lay(STRANGER, 2)));
    let read = Record::read_in(&held.read_out()).expect("the moved duty reads in");
    for (seconds, listed) in [(2, 0), (3, 1)] {
        let cancel = |record: &Record| {
            record::task(record.clone(), vec![Event::Cancelled], at(seconds)).read_out()
        };
        let (kept, behind) = (cancel(&held), cancel(&read));
        let out: Value = serde_json::from_str(&behind).expect("a read-out is JSON");
        assert_eq!(
            entries(&out, "instructions").len(),
            listed,
            "at {seconds} s"
        );
        assert_eq!(behind, kept, "at {seconds} s");
    }
}

/// Group 8, the mark that a resume leaves on the application it enters lets a text claim the two
/// exceptions of a resume alone. At 18 seconds a resumed duty takes version 2 by the cause
/// `resume`. In one course an answer in nobody's name is read behind the duty's deadline of 20
/// seconds, while that version waits for its install, whose return at 24 seconds hands the duty to
/// the successor. In the other the install returns behind the request's deadline of 120 seconds,
/// and that task closes the duty. Each read-out reads in. With version 2 a transfer's to a third
/// name by hand, its install in that name, no resume raised it, so it has neither exception: each
/// text is refused at `actions`. Rejects a read-in that takes the version behind the mark as a
/// resume's by the mark alone, and one that asks its cause for one of the two exceptions.
#[test]
fn a_resumes_mark_ahead_of_a_transfers_version_is_refused() {
    let returned = |seconds| (vec![installed(2, Acted::Completed(application()))], seconds);
    let waited = vec![(vec![], 18), (vec![nobody(NO_ANSWER)], 21), returned(24)];
    let outlasted = vec![(vec![], 18), returned(DEADLINE_SECONDS + 1)];
    for (tasks, cause) in [(waited, "deadline"), (outlasted, "close")] {
        let step = |record, (events, seconds)| record::task(record, events, at(seconds));
        let record = tasks.into_iter().fold(resumed(), step);
        let versions = json!([[1, "accepted"], [2, "resume"], [3, cause]]);
        assert_eq!(taken(&record)[0], versions);
        let text = record.read_out();
        Record::read_in(&text).expect("the record's own read-out reads in");

        let second = |_| 1;
        let moved = with_list(&text, "versions", second, |versions, n| {
            set(&mut versions[n], "holder", STRANGER)?;
            set(&mut versions[n], "cause", "transfer")
        });
        let edited = with_list(
            &moved.expect("version 2"),
            "actions",
            second,
            |actions, n| set(&mut actions[n], "holder", STRANGER),
        );
        let edited = edited.expect("the install of version 2");
        let Err(refused) = Record::read_in(&edited) else {
            panic!("the edited text reads in ahead of the {cause}'s version");
        };
        assert_eq!(refused.field(), Some("actions"), "{refused}");
    }
}
