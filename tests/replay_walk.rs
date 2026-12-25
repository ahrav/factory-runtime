//! The replay walk: every course of one update's tasks inside stated bounds, as the commands and
//! the record that this build gives for each task, with no stack.
//!
//! A history that a build wrote replays under another build where, task for task, the other
//! build gives the same commands from the same inputs. The update's control is a pure function
//! of a task's inputs (`record::transition`, `record::task`, `record::open`), so this file plays
//! the engine: it holds what the driver started and waits on, and hands the record one task at
//! a time. One task holds the fire of each timer whose due moment the task's time reaches,
//! and at most one end of an activity and at most two messages: an answer or a transfer
//! alone, one of the two with an end, or an answer with a transfer behind it, each message
//! judged ahead of the task's ends as the workflow's handlers are, a task's answer ahead of
//! its transfer. A message that changes nothing but its own entry or outcome stands in a task
//! alone. A task's time is the time of the
//! task before it or the next due moment of a timer the driver waits on. The walk goes breadth
//! first from the acceptance of two requests, one that names its pair and one that names none,
//! whose address resolves to the same pair or to nobody, and goes on from the first course
//! that reaches each state in
//! outline: what the read-out states but the moments and the paths of its versions, answers and
//! actions (each open item stands whole, with its due moment and its path), with the
//! actions of an earlier version as a set and those of the present one by their counts, their
//! last ends and the entries behind the latest application, and what later tasks read of all of
//! them; what the driver waits on; the
//! task's time; and the count of messages sent. A state that the walk reaches again it drops;
//! `a_dropped_state_goes_on_as_the_kept_one` holds a part of those, one task further, to the
//! states kept for them.
//!
//! Each task is one line of the walk's trace: the node it starts from, the node it reaches, its
//! inputs, the commands the driver gives in their order (a timer with its deadline and
//! duration, an activity with what the record names of it and the time to its bound, the cancel of
//! a laying, the workflow's end), what a transfer's handler returned, and a digest of the record's
//! read-out.
//! The digest of all lines is the build's replay digest.
//!
//! The trace is used three ways, and a fourth mode of the program reads what the replays wrote:
//!
//! - `the_walk_gives_the_kept_digest` holds this build's digest to the one line of
//!   `tests/replay_walk/kept`: the digest and, behind it, the kinds of difference from the build
//!   just ahead that the change declares, or the word `none`. A change of a command, of a
//!   timer's length or of a text that the record keeps changes the digest, so such a change
//!   changes that file in the same commit.
//! - Built as a program, which `tests/replay_walk/two_builds.sh` does for two commits from each
//!   one's own copy of this file under `src/bin`, `write <path>` writes the trace: the corpus of
//!   every
//!   history this build writes inside the bounds, with equal beginnings written once. With a
//!   line's number behind the path it also writes the read-out behind that line's task.
//! - `replay <path>` replays the trace of another build under this build, each task from the
//!   state this build reached by the same inputs, and names each difference by its kind with
//!   the shortest course to it; the script replays each build's trace under the other. It counts
//!   each line that it does not compare ahead of the compare, and each that the trace lacks of the
//!   count its writer states beside it.
//! - `hold` holds the kinds that the later build's kept line declares to those that both replays
//!   found, which the script asks for under `WALK_HOLD`.
//!
//! The model of the driver below follows `start_named`, `begin` and the first task of `run` in
//! `src/workflow/mod.rs` for an update that starts from a request; one case holds it, on one
//! course, to the commands of a history that
//! a worker wrote on a stack, and one its cancel of a laying to a course written by hand. Which
//! transfers reach the handler is the validator's own judgement, `door`. What the walk does not
//! reach: the driver's own code and the
//! client library's matching of a command to an event; the reader of a request, but for the
//! walk's own two; the texts that the driver hands the record for an end with no report, a
//! failed laying and a failed resolution; a laying that the engine ended at its bound; an item
//! that the record names with its bound come, or a timer with its due moment come, for which the
//! driver starts nothing and the model writes so: the record names none such in a task of the
//! walk; a task whose history lacks the marker of issue 220's rule, in which the driver takes the
//! record's other step (`record::task_by`), since the walk's record takes the rule in every task;
//! an update that `resume` started from a record, since the walk plays two requests from
//! their acceptance, and with it a timer that was named at its due moment and never started, which
//! one case holds to stay unfired on a state built by hand; two ends
//! of activities in one task, two answers in one task, a message that changes nothing beside
//! another input; a message in the first task; a cancel request of the update; an answer that
//! names a version that no longer stands, and the reader of an answer's payload, but for its
//! reason of one with no name; a task at a time
//! between two due moments, and one at a later timer's due moment with the next one passed over;
//! a request that holds `tell`: the walk's two hold none, so no task commands the signal by which
//! a duty tells the namespace's allocation of its summary; an acceptance that is refused by its
//! deadline; a resolved pair that the holders' check refuses; an end that names an entry which an
//! earlier event of its own task opened;
//! a second transfer on one course, one that its handler would refuse among them; courses that
//! differ only in what the outline leaves out; a transfer that the validator refuses at the door.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use factory_runtime::update::record::{self, Acted, Event, Laying, Open, Read, Reading, Record};
use factory_runtime::update::{Holding, Request, RequestFile};
use factory_runtime::workflow::door;

#[cfg(test)]
mod common;

const OWNER: &str = "ada";
const SUCCESSOR: &str = "lin";
/// A name that is neither the owner's nor the successor's.
const STRANGER: &str = "noor";
/// The request's deadlines, in seconds from its acceptance: short, so that the waits between
/// two attempts stand on both sides of each.
const DUTY_SECONDS: u64 = 2;
const DEADLINE_SECONDS: u64 = 4;
/// The bounds of a course: its transfers that the record takes and its tasks; and of the
/// walk, its states. A message that changes nothing but its own entry or outcome, an answer
/// that does not count or a transfer its handler refuses, ends its course: the walk writes its
/// task and goes no further from it, but for such an answer in the task that reads a deadline at
/// its due moment, which goes on, since the deadline's own change stands in it.
const TRANSFERS: u8 = 1;
const TASKS: usize = 40;
const STATES: usize = 400_000;
/// Why the engine ended an attempt with no report, as the walk delivers it.
const LOST: &str = "it missed its heartbeat";
/// Why a laying and a resolution failed for good, as the walk delivers them.
const UNLAID: &str = "another file stands at the instruction's name";
const UNRESOLVED: &str = "the holders file names no holder";

/// FNV-1a over 64 bits: the digest tells a changed trace from an equal one and guards nothing
/// against a writer who looks for a collision.
const FNV_START: u64 = 0xcbf2_9ce4_8422_2325;
fn fnv(state: u64, bytes: &[u8]) -> u64 {
    let step = |hash: u64, byte: &u8| (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
    bytes.iter().fold(state, step)
}

fn accepted_at() -> SystemTime {
    UNIX_EPOCH + Duration::new(1_000_000, 250_000_000)
}

/// The moment `ms` milliseconds behind the acceptance, and a moment as that count.
fn moment(ms: u64) -> SystemTime {
    accepted_at() + Duration::from_millis(ms)
}
fn ms_of(at: SystemTime) -> u64 {
    let behind = at.duration_since(accepted_at()).unwrap_or_default();
    u64::try_from(behind.as_millis()).expect("a moment of the walk")
}

/// The walk's request, read by the one reader from a made-up file: with its pair, or with its
/// address alone.
fn request(pair: bool) -> Request {
    let pair = match pair {
        true => format!(r#""owner": "{OWNER}", "successor": "{SUCCESSOR}", "#),
        false => String::new(),
    };
    let text = format!(
        r#"{{"version": 0, "id": "walk-1", "scope": "reports", "responsibility": "board",
        "target": "dashboard", "change": "Add a row",
        {pair}"duty_deadline_seconds": {DUTY_SECONDS},
        "deadline_seconds": {DEADLINE_SECONDS}, "result": "result.json"}}"#
    );
    let carried = serde_json::json!({ "path": "/updates/request.json", "text": text });
    let file: RequestFile = serde_json::from_value(carried).expect("the carried form decodes");
    Request::parse(file).expect("the walk's request reads")
}

/// What the driver waits on: the item, and whether it started it; an item whose bound the task
/// that named it had reached is waited on with nothing started, so no end of it comes. A laying
/// that was started is waited on to its end, also where the record stopped naming it.
type Waited = (Open, bool);

/// One state of the walk: the record between two tasks, with the driver's lists.
#[derive(Clone)]
struct Node {
    record: Record,
    /// What the driver waits on, in the order it started it.
    waiting: Vec<Waited>,
    /// What the driver started and does not start again.
    started: Vec<Open>,
    /// The layings the driver cancelled.
    cancelled: Vec<Open>,
    /// The time of the task that left this state, in milliseconds behind the acceptance; none
    /// ahead of the first task.
    now: Option<u64>,
    transfers: u8,
    /// The count of tasks behind the acceptance on the shortest course to this state.
    tasks: usize,
    /// Whether the workflow ended.
    ended: bool,
}

/// A message of one task.
#[derive(Clone)]
enum Message {
    Answer(Option<String>, Option<u64>),
    Transfer(String, u64),
}

/// The event of an answer; one in nobody's name holds the reason that the reader gives.
fn answered(name: Option<String>, authority: Option<u64>) -> Event {
    let named = |name| Event::Answer {
        name: Ok(name),
        authority,
    };
    name.map_or_else(|| Event::answer_of(b"{}"), named)
}

/// The inputs of one task: its time, its message, a second message behind the first, and the
/// end of one item the driver waits on, by the item's text and the name of the end among
/// those the walk delivers for its kind.
#[derive(Clone)]
struct Input {
    at: u64,
    message: Option<Message>,
    then: Option<Message>,
    end: Option<(String, String)>,
}

/// What one task gave: its commands, its transfer's outcome, the record's read-out behind it
/// with its digest, and the state it leaves; `leaf` tells that its message changed nothing
/// but its own entry or its own outcome, so the walk goes no further from it.
struct Step {
    commands: String,
    outcome: String,
    digest: u64,
    read_out: String,
    leaf: bool,
    child: Node,
}

/// An item the record keeps open, as the trace names it: a timer by its deadline and its due
/// moment behind the acceptance, any other item as the record's type prints it.
fn item(action: &Open) -> String {
    match action {
        Open::Timer { deadline, due } => format!("Timer {deadline:?} +{}ms", ms_of(*due)),
        other => format!("{other:?}"),
    }
}

/// The command that the driver's `begin` gives for `action` in a task at `at`: a timer for the
/// time to its due moment, an activity within the time to the bound the record names, or
/// nothing where that bound, or the timer's due moment, has come.
fn command(record: &Record, action: &Open, at: u64) -> (String, bool) {
    let bound = match action {
        Open::Timer { due, .. } => Some(ms_of(*due)),
        _ => record.bound(action).map(ms_of),
    };
    match (action, bound) {
        (_, Some(due)) if due <= at => {
            (format!("nothing at its bound for {}", item(action)), false)
        }
        (Open::Timer { deadline, due }, _) => {
            let duration = ms_of(*due).saturating_sub(at);
            (format!("timer {deadline:?} for {duration}ms"), true)
        }
        (_, Some(due)) => (format!("{} within {}ms", item(action), due - at), true),
        (_, None) => (item(action), true),
    }
}

fn evidence(stage: &str, number: usize) -> PathBuf {
    PathBuf::from(format!(
        "/updates/runs/walk-1/{stage}/attempt-{number}/evidence.md"
    ))
}

/// The ends of an install or an application that the walk delivers: the runner's three reports
/// and no report.
fn acted(stage: &str, number: usize, end: &str) -> Option<Acted> {
    let evidence = evidence(stage, number);
    match end {
        "completed" => Some(Acted::Completed(evidence)),
        "refused" => Some(Acted::Refused(Some(evidence))),
        "failed" => Some(Acted::Failed(Some(evidence))),
        "unreported" => Some(Acted::Unknown(LOST.to_owned())),
        _ => None,
    }
}

/// The ends of a read that the walk delivers: passed with the change present, passed with no
/// finding, failed with the change absent, failed with no evidence, and no report.
fn read(number: usize, end: &str) -> Option<Read> {
    let reading = |found: Option<&str>| Reading {
        evidence: evidence("verify", number),
        revision: Some(format!("revision-{number}")),
        found: found.map(str::to_owned),
    };
    match end {
        "present" => Some(Read::Passed(reading(Some("present")))),
        "no-finding" => Some(Read::Passed(reading(None))),
        "absent" => Some(Read::Failed(Some(reading(Some("absent"))))),
        "failed" => Some(Read::Failed(None)),
        "unreported" => Some(Read::Unknown(LOST.to_owned())),
        _ => None,
    }
}

/// The event that the end `end` of the waited item `action` brings, or none past the last end
/// the walk delivers for its kind. A timer and the awaited answer have no end of this kind.
fn end_of(action: &Open, end: &str) -> Option<Event> {
    match action {
        Open::Lay { name, version } => ends(action).contains(&end).then(|| Event::Laid {
            name: name.clone(),
            version: *version,
            ended: match end {
                "done" => Laying::Laid,
                _ => Laying::Failed(UNLAID.to_owned()),
            },
        }),
        Open::Resolve => {
            let holding = Holding {
                owner: OWNER.to_owned(),
                successor: SUCCESSOR.to_owned(),
            };
            ends(action).contains(&end).then(|| {
                Event::Resolved(match end {
                    "found" => Ok(holding),
                    _ => Err(UNRESOLVED.to_owned()),
                })
            })
        }
        Open::Install { number, .. } => acted("install", *number, end).map(|ended| {
            let number = *number;
            Event::Installed { number, ended }
        }),
        Open::Apply { number, .. } => acted("apply", *number, end).map(|ended| {
            let number = *number;
            Event::Applied { number, ended }
        }),
        Open::Verify { number, .. } => read(*number, end).map(|ended| {
            let number = *number;
            Event::Verified { number, ended }
        }),
        Open::Reply { .. } => ends(action)
            .contains(&end)
            .then_some(Event::Replied { ok: end == "done" }),
        Open::Timer { .. } | Open::Answer => None,
    }
}

/// The record in outline, by which the walk tells two states apart. Of a closed record: how
/// it ended, the stage and the kind of what its result states, and what it keeps open. Of any
/// other: its read-out's state, holder, version and open items; why it took its present
/// version and whether that version's install returned; of the present version's actions, the
/// count of each kind, a read's behind the latest application, the count of its failed ends
/// and its last entry as its kind, its outcome and what it found; the outcomes of the
/// earlier versions' applications as a set; and what later tasks read of every version's
/// actions: the latest application's version with the version and the finding of the latest read
/// behind it that stated one, whether an application of unknown end stands with no later
/// version's install returned, and whether an entry of unknown end stands so or with no such
/// read behind it; and whose answer counted.
fn outline(record: &Record, read_out: &str) -> String {
    let out: serde_json::Value = serde_json::from_str(read_out).expect("the read-out is JSON");
    if let Some(ended) = record.result() {
        let stated = |(stage, stated): &(_, Option<record::Stated>)| {
            (*stage, stated.as_ref().map(std::mem::discriminant))
        };
        let ended = ended.as_ref().map(|_| ()).map_err(stated);
        return format!("closed {ended:?} {:?}\n{}", record.replied(), out["open"]);
    }
    let list = |name: &str| out[name].as_array().cloned().unwrap_or_default();
    let entry = |a: &serde_json::Value| format!("{} {} {}", a["kind"], a["outcome"], a["found"]);
    let actions = list("actions");
    let present = |a: &&serde_json::Value| a["version"] == out["authority_version"];
    let (ours, earlier): (Vec<_>, Vec<_>) = actions.iter().partition(present);
    let applied = ours.iter().rposition(|a| a["kind"] == "apply");
    let behind = &ours[applied.unwrap_or(0)..];
    let mut kinds = String::new();
    for kind in ["install", "apply", "verify"] {
        // A read counts behind the latest application.
        let counted = if kind == "verify" { behind } else { &ours[..] };
        let of: Vec<_> = counted.iter().filter(|a| a["kind"] == kind).collect();
        let failed = of.iter().filter(|a| a["outcome"] == "failed").count();
        let last = of.last().map(|a| entry(a)).unwrap_or_default();
        let _ = write!(kinds, "{kind} {} {failed} {last}; ", of.len());
    }
    let earlier = earlier.iter().filter(|a| a["kind"] == "apply");
    let mut before: Vec<String> = earlier.map(|a| a["outcome"].to_string()).collect();
    before.sort();
    before.dedup();
    let versions = list("versions");
    let version = versions.last().map(|v| {
        let installed = v["installed_at"].is_string();
        format!("{} {installed}", v["cause"])
    });
    let latest = actions.iter().rposition(|a| a["kind"] == "apply");
    let stated = |from: usize| {
        let read = |a: &&serde_json::Value| a["kind"] == "verify" && !a["found"].is_null();
        let read = actions[from..].iter().rev().find(read);
        read.map(|a| format!("{} {}", a["version"], a["found"]))
    };
    let applied = latest.map(|at| (actions[at]["version"].to_string(), stated(at)));
    let unknown = |a: &serde_json::Value| a["outcome"] == "unknown";
    let unfenced = |a: &serde_json::Value| {
        let later = |v: &serde_json::Value| v["version"].as_u64() > a["version"].as_u64();
        let fences = |v: &serde_json::Value| later(v) && v["installed_at"].is_string();
        a["kind"] == "apply" && unknown(a) && !versions.iter().any(fences)
    };
    let mut entries = actions.iter().enumerate();
    let owed = entries.any(|(at, a)| unknown(a) && (unfenced(a) || stated(at).is_none()));
    format!(
        "{} {} {} {version:?}\n{}\n{kinds}\n{before:?}\n{applied:?} {} {owed} {:?}",
        out["state"],
        out["holder"],
        out["authority_version"],
        out["open"],
        actions.iter().any(unfenced),
        record.answered_by()
    )
}

impl Node {
    /// The state ahead of the first task: the record as the acceptance leaves it, of the
    /// request with its pair or of the one with none.
    fn accepted(pair: bool) -> Node {
        Node {
            record: Record::accept(request(pair), accepted_at()).expect("the acceptance reads"),
            waiting: Vec::new(),
            started: Vec::new(),
            cancelled: Vec::new(),
            now: None,
            transfers: 0,
            tasks: 0,
            ended: false,
        }
    }

    /// The state as the walk tells states apart, which is not the state whole: the read-out
    /// in outline (`outline`), what the driver waits on, the task's time and the counts of
    /// messages. The walk goes on from the first course that reaches each outline.
    fn key(&self, read_out: &str) -> String {
        // An install, an application and a read are waited on under their entries' numbers,
        // which the outline leaves out.
        let unnumbered = |action: &Open| match action {
            Open::Install {
                version, closing, ..
            } => format!("install {version} {closing}"),
            Open::Apply { version, .. } => format!("apply {version}"),
            Open::Verify {
                version, closing, ..
            } => format!("verify {version} {closing}"),
            Open::Reply { .. } => "reply".to_owned(),
            other => item(other),
        };
        let waiting: Vec<String> = (self.waiting.iter())
            .map(|(action, live)| format!("{} {live}", unnumbered(action)))
            .collect();
        format!(
            "{}\n{waiting:?}\n{:?} {} {}",
            outline(&self.record, read_out),
            self.now,
            self.transfers,
            self.ended
        )
    }

    /// Starts what `record` names and the driver has not started, as `start_named` does, and
    /// writes each command into `commands`; `install` tells whether an install is started,
    /// which the first task's pass over the acceptance's record leaves out. Ahead of it a laying
    /// that `record` no longer names is cancelled, once and behind the first task alone, and no
    /// laying starts while such a one is waited on.
    fn start(&mut self, record: &Record, at: u64, install: bool, commands: &mut Vec<String>) {
        let named = record::open(record);
        let left = |(action, live): &&Waited| {
            *live && matches!(action, Open::Lay { .. }) && !named.contains(action)
        };
        let left: Vec<Open> = (self.waiting.iter().filter(left))
            .map(|(action, _)| action.clone())
            .collect();
        for action in left.iter().filter(|_| self.now.is_some()) {
            if !self.cancelled.contains(action) {
                commands.push(format!("cancel {}", item(action)));
                self.cancelled.push(action.clone());
            }
        }
        for action in named {
            let passed_over = !install && matches!(action, Open::Install { .. })
                || !left.is_empty() && matches!(action, Open::Lay { .. });
            if passed_over || self.started.contains(&action) {
                continue;
            }
            self.started.push(action.clone());
            if action != Open::Answer {
                let (command, live) = command(record, &action, at);
                commands.push(command);
                self.waiting.push((action, live));
            }
        }
    }

    /// One task of `input` from this state.
    fn step(&self, input: &Input) -> Step {
        let (at, time) = (input.at, moment(input.at));
        let mut child = self.clone();
        let mut record = child.record.clone();
        let mut outcomes = Vec::new();
        let mut leaves = Vec::new();
        for message in input.message.iter().chain(&input.then) {
            match message {
                Message::Answer(name, authority) => {
                    let (name, authority) = (name.clone(), *authority);
                    let before = (record::open(&record), record.stage(), record.version());
                    record = record::transition(record, &answered(name, authority), time);
                    // An answer that leaves what the record names, its stage and its version
                    // equal changes nothing but its own entry.
                    let after = (record::open(&record), record.stage(), record.version());
                    leaves.push(before == after);
                }
                Message::Transfer(to, expect) => {
                    let taken = record.transfer(to, *expect, time);
                    let (version, stage) = (record.version(), record.stage());
                    leaves.push(taken.is_err());
                    child.transfers += u8::from(taken.is_ok());
                    outcomes.push(match taken {
                        Ok(()) => format!("accepted at version {version}, stage {stage:?}"),
                        Err(reason) => format!("refused at version {version}: {reason}"),
                    });
                }
            }
        }
        let leaf = !leaves.is_empty() && leaves.iter().all(|leaf| *leaf) && input.end.is_none();
        let outcome = match outcomes.is_empty() {
            true => String::from("-"),
            false => outcomes.join(" & "),
        };
        // The ends in the order the driver polls what it waits on.
        let mut events = Vec::new();
        child.waiting.retain(|(action, live)| {
            let end = match (action, &input.end) {
                (Open::Timer { deadline, due }, _) if *live && ms_of(*due) <= at => {
                    Some(Event::Due(*deadline))
                }
                (action, Some((text, end))) if *live && item(action) == *text => {
                    end_of(action, end)
                }
                _ => None,
            };
            events.extend(end.clone());
            end.is_none()
        });
        let unreplied = events.contains(&Event::Replied { ok: false });
        let mut commands = Vec::new();
        if self.now.is_none() {
            // The first task starts what the acceptance's record names, but an install.
            let named = record::task(record.clone(), Vec::new(), time);
            child.start(&named, at, false, &mut commands);
        }
        let record = record::task(record, events, time);
        if unreplied {
            commands.push("fail the workflow".to_owned());
            child.ended = true;
        } else {
            let waited = |child: &Node, timer: &Open| child.waiting.iter().any(|(a, _)| a == timer);
            let kept: Vec<Open> = (child.started.iter())
                .filter(|a| !matches!(a, Open::Timer { .. }) || waited(&child, a))
                .cloned()
                .collect();
            child.started = kept;
            child.start(&record, at, true, &mut commands);
            let named = record::open(&record);
            child.waiting.retain(|(action, live)| {
                *live && matches!(action, Open::Lay { .. }) || named.contains(action)
            });
            if named.is_empty() {
                commands.push("complete the workflow".to_owned());
                child.ended = true;
            }
        }
        let read_out = record.read_out();
        let digest = fnv(FNV_START, read_out.as_bytes());
        child.record = record;
        child.now = Some(at);
        child.tasks += 1;
        let commands = match commands.is_empty() {
            true => "-".to_owned(),
            false => commands.join("; "),
        };
        Step {
            commands,
            outcome,
            digest,
            read_out,
            leaf,
            child,
        }
    }
}

/// The names of the ends the walk delivers for a waited item, in the order it delivers them.
fn ends(action: &Open) -> &'static [&'static str] {
    match action {
        Open::Lay { .. } | Open::Reply { .. } => &["done", "failed"],
        Open::Resolve => &["found", "none"],
        Open::Install { .. } | Open::Apply { .. } => {
            &["completed", "refused", "failed", "unreported"]
        }
        Open::Verify { .. } => &["present", "no-finding", "absent", "failed", "unreported"],
        Open::Timer { .. } | Open::Answer => &[],
    }
}

/// Whether the workflow's validator lets the transfer reach its handler: the validator's own
/// judgement.
fn admitted(record: &Record, to: &str, expect: u64) -> bool {
    door(record, to, expect).is_ok()
}

impl Input {
    fn timers(at: u64) -> Input {
        Input {
            at,
            message: None,
            then: None,
            end: None,
        }
    }

    /// The three fields of a trace's line that state the inputs.
    fn text(&self) -> String {
        let said = |message: &Message| match message {
            Message::Answer(name, authority) => {
                let name = name.as_deref().unwrap_or("-");
                let authority = authority.map_or("-".to_owned(), |n| n.to_string());
                format!("answer {name} {authority}")
            }
            Message::Transfer(to, expect) => format!("transfer {to} {expect}"),
        };
        let message = match (&self.message, &self.then) {
            (Some(first), Some(then)) => format!("{} & {}", said(first), said(then)),
            (Some(first), None) => said(first),
            _ => "-".to_owned(),
        };
        let end = match &self.end {
            Some((text, end)) => format!("{text} = {end}"),
            None => "-".to_owned(),
        };
        format!("{}\t{message}\t{end}", self.at)
    }

    /// The inputs that the three fields state, or none for words that this walk does not take.
    fn parse(at: &str, message: &str, end: &str) -> Option<Input> {
        let named = |word: &str| (word != "-").then(|| word.to_owned());
        let read = |message: &str| {
            let words: Vec<&str> = message.split(' ').collect();
            match words.as_slice() {
                ["answer", name, "-"] => Some(Message::Answer(named(name), None)),
                ["answer", name, authority] => {
                    Some(Message::Answer(named(name), Some(authority.parse().ok()?)))
                }
                ["transfer", to, expect] => {
                    Some(Message::Transfer((*to).to_owned(), expect.parse().ok()?))
                }
                _ => None,
            }
        };
        let (message, then) = match message.split_once(" & ") {
            _ if message == "-" => (None, None),
            Some((first, then)) => (Some(read(first)?), Some(read(then)?)),
            None => (Some(read(message)?), None),
        };
        let end = match end {
            "-" => None,
            end => {
                let (text, end) = end.rsplit_once(" = ")?;
                Some((text.to_owned(), end.to_owned()))
            }
        };
        Some(Input {
            at: at.parse().ok()?,
            message,
            then,
            end,
        })
    }
}

/// The tasks the walk gives a state: the first task at the acceptance and at each deadline;
/// then, at the time of the task before and at the due moment of each timer the driver waits
/// on, the timers alone, each end of each activity it waits on, and, inside the bounds, each
/// answer and each transfer the validator admits; and behind each message that changes more
/// than its own entry or outcome, that message with each end, and such an answer with each
/// transfer the validator admits behind it.
fn inputs_of(node: &Node) -> Vec<Input> {
    if node.ended || node.tasks >= TASKS {
        return Vec::new();
    }
    let Some(now) = node.now else {
        let firsts = [0, DUTY_SECONDS * 1000, DEADLINE_SECONDS * 1000];
        return firsts.map(Input::timers).to_vec();
    };
    let dues = node.waiting.iter().filter_map(|(action, _)| match action {
        Open::Timer { due, .. } => Some(ms_of(*due)),
        _ => None,
    });
    let next = dues.filter(|due| *due > now).min();
    let mut times: Vec<u64> = next.into_iter().chain([now]).collect();
    times.sort_unstable();
    let version = node.record.version();
    let mut inputs = Vec::new();
    for at in times {
        let with = |message: Option<Message>, end: Option<(String, String)>| Input {
            at,
            message,
            then: None,
            end,
        };
        let before = inputs.len();
        if at > now {
            inputs.push(Input::timers(at));
        }
        for (action, _) in node.waiting.iter().filter(|(_, live)| *live) {
            let named = ends(action).iter();
            inputs.extend(named.map(|end| with(None, Some((item(action), (*end).to_owned())))));
        }
        // Each answer at the time of the task before; at a timer's due moment, the answer in
        // the holder's name alone, which is the one that meets what that moment brings.
        let holder = node.record.holder();
        for name in [OWNER, SUCCESSOR, STRANGER] {
            let authorities = match (at == now, holder == Some(name)) {
                (true, _) => vec![None, Some(version)],
                (false, true) => vec![None],
                (false, false) => Vec::new(),
            };
            for authority in authorities {
                let answer = Message::Answer(Some(name.to_owned()), authority);
                inputs.push(with(Some(answer), None));
            }
        }
        if at == now {
            inputs.push(with(Some(Message::Answer(None, None)), None));
        }
        if node.transfers < TRANSFERS {
            for to in [OWNER, SUCCESSOR, STRANGER] {
                for expect in [version, version + 1] {
                    if admitted(&node.record, to, expect) {
                        let transfer = Message::Transfer(to.to_owned(), expect);
                        inputs.push(with(Some(transfer), None));
                    }
                }
            }
        }
        // Behind each message that changes more than its own entry or outcome: each end
        // in the same task, and behind such an answer each transfer that the validator
        // admits of the record as the answer left it.
        let time = moment(at);
        let settled = record::task(node.record.clone(), Vec::new(), time);
        let stands = |r: &Record| (record::open(r), r.stage(), r.version());
        let singles: Vec<Message> = (inputs[before..].iter())
            .filter_map(|input| input.message.clone())
            .collect();
        for message in singles {
            let judged = match &message {
                Message::Answer(name, authority) => {
                    let (name, authority) = (name.clone(), *authority);
                    let answer = answered(name, authority);
                    let judged = record::transition(settled.clone(), &answer, time);
                    (stands(&judged) != stands(&settled)).then_some(judged)
                }
                Message::Transfer(to, expect) => {
                    let mut judged = settled.clone();
                    judged.transfer(to, *expect, time).is_ok().then_some(judged)
                }
            };
            let Some(judged) = judged else { continue };
            for (action, _) in node.waiting.iter().filter(|(_, live)| *live) {
                for end in ends(action) {
                    let end = Some((item(action), (*end).to_owned()));
                    inputs.push(with(Some(message.clone()), end));
                }
            }
            if matches!(message, Message::Answer(..)) && node.transfers < TRANSFERS {
                for to in [OWNER, SUCCESSOR, STRANGER] {
                    for expect in [judged.version(), judged.version() + 1] {
                        if admitted(&judged, to, expect) {
                            let mut both = with(Some(message.clone()), None);
                            both.then = Some(Message::Transfer(to.to_owned(), expect));
                            inputs.push(both);
                        }
                    }
                }
            }
        }
    }
    inputs
}

/// What a walk gave: its trace with the digest and the count of tasks, the states it kept, each
/// state that it reached again by a line whose number `DROPPED` divides, with the place of the
/// state kept for it, and the read-out behind the task of the line asked for.
struct Walked {
    trace: String,
    digest: u64,
    nodes: Vec<Node>,
    #[cfg_attr(not(test), expect(dead_code, reason = "a case alone reads it"))]
    dropped: Vec<(usize, Node)>,
    tasks: usize,
    shown: Option<String>,
}
const DROPPED: usize = 100;

/// Walks every course breadth first and writes each task as a line: the node it starts
/// from, the node it reaches or `-` where its course ends, the inputs' three fields, the
/// commands, the transfer's outcome and the digest of the record's read-out, with a tab between
/// two fields. `show` names a line, counted from 1, whose task's read-out the walk keeps.
fn walk(show: Option<usize>) -> Walked {
    // Node 0 is the request that names its pair, node 1 the one that names none.
    let mut nodes = vec![Node::accepted(true), Node::accepted(false)];
    let keys = nodes.iter().map(|node| node.key(&node.record.read_out()));
    let mut seen: HashMap<String, usize> = keys.zip(0..).collect();
    let (mut trace, mut tasks, mut at) = (String::new(), 0, 0);
    let mut shown = None;
    let mut dropped = Vec::new();
    while at < nodes.len() {
        let node = nodes[at].clone();
        for input in inputs_of(&node) {
            let step = node.step(&input);
            tasks += 1;
            if show == Some(tasks) {
                shown = Some(step.read_out.clone());
            }
            let child = match step.leaf {
                true => "-".to_owned(),
                false => {
                    let next = nodes.len();
                    let child = *seen.entry(step.child.key(&step.read_out)).or_insert(next);
                    if child == next {
                        assert!(
                            next < STATES,
                            "the walk passed its bound of {STATES} states"
                        );
                        nodes.push(step.child);
                    } else if tasks % DROPPED == 0 {
                        dropped.push((child, step.child));
                    }
                    child.to_string()
                }
            };
            let (inputs, commands, outcome) = (input.text(), step.commands, step.outcome);
            let _ = writeln!(
                trace,
                "{at}\t{child}\t{inputs}\t{commands}\t{outcome}\t{:016x}",
                step.digest
            );
        }
        at += 1;
    }
    Walked {
        digest: fnv(FNV_START, trace.as_bytes()),
        trace,
        nodes,
        dropped,
        tasks,
        shown,
    }
}

/// The kinds of difference between a trace and this build's replay of it: another command; a
/// timer of the same deadline for another time, every other command equal; another outcome of
/// a transfer's handler behind equal commands; another read-out of the record behind equal
/// commands; an end of something this build does not wait on. The last, `walk`, is no difference:
/// two replays give it where either leaves lines not compared, so that a kept line of `none` says
/// that every line was compared.
const KINDS: [&str; 6] = ["command", "timer", "handler", "record", "end", "walk"];

/// Why a line of a trace is not compared, as the words under which a replay writes the counts:
/// the line states inputs that this walk does not take; it ends an item that this build waits on
/// by an end that this build does not know; it stands behind a line that is not compared; it starts
/// from a state that no line ahead of it reaches; and the lines that the trace lacks of the count
/// that its writer states. A line behind a difference is none of these.
const UNCOMPARED: [&str; 5] = ["untaken", "unknown", "behind", "stray", "short"];

/// The kept line's digest and the kinds it declares, as places in `KINDS`; none for a line of
/// another form: the digest as 16 hexadecimal digits in lower case, a blank, and the word `none`
/// or the kinds with a blank between two, each at most once and in the order of `KINDS`.
fn declared(line: &str) -> Option<(&str, Vec<usize>)> {
    let (digest, words) = line.split_once(' ')?;
    let digit = |byte: u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
    if digest.len() != 16 || !digest.bytes().all(digit) {
        return None;
    }
    if words == "none" {
        return Some((digest, Vec::new()));
    }
    let place = |word| KINDS.iter().position(|kind| *kind == word);
    let kinds: Vec<usize> = words.split(' ').map(place).collect::<Option<_>>()?;
    let ordered = kinds.windows(2).all(|pair| pair[0] < pair[1]);
    ordered.then_some((digest, kinds))
}

/// One difference: its kind, the trace's line, the node its task starts from and the task's
/// inputs, what the trace states and what this build gave, and this build's read-out behind
/// the task where the kind is `record`.
struct Difference {
    kind: usize,
    line: usize,
    parent: usize,
    inputs: String,
    wrote: String,
    gave: String,
    read_out: String,
}

/// What a replay gave: the first difference of each kind, the count of each kind's first
/// differences on their courses, the tasks replayed, those behind a difference of commands,
/// which no replay reaches, the lines not compared by the reasons of `UNCOMPARED`, and for each
/// node of the trace the first task that reached it.
struct Replayed {
    firsts: Vec<Difference>,
    counts: [usize; 5],
    tasks: usize,
    unreached: usize,
    uncompared: [usize; 5],
    reached_by: HashMap<usize, (usize, String)>,
}

/// Whether two lists of commands differ in the times of timers alone.
fn timers_alone(wrote: &str, gave: &str) -> bool {
    let (wrote, gave): (Vec<&str>, Vec<&str>) =
        (wrote.split("; ").collect(), gave.split("; ").collect());
    // The deadline of a command that starts a timer.
    let timer = |command: &str| {
        let mut words = command.split(' ');
        (words.next() == Some("timer")).then(|| words.next().map(str::to_owned))
    };
    let alike = |(w, g): (&&str, &&str)| w == g || (timer(w).is_some() && timer(w) == timer(g));
    wrote.len() == gave.len() && wrote.iter().zip(&gave).all(alike)
}

/// Replays `trace` under this build: each line's task from the state this build reached by
/// the same inputs. Behind a difference of commands the node is not reached, as a worker fails
/// the task there; nor behind a timer's other length, which is the replay's own choice, since
/// the client library checks no timer's duration and a worker goes on. Behind a difference of a
/// text the replay goes on, as a worker does, and a
/// later difference of the same kind on the same course is not counted again. A line of other
/// inputs than this walk's, or with an end that this build does not know, is counted ahead of any
/// compare and the state it reaches is not reached, so no line of the trace goes uncounted.
fn replay(trace: &str) -> Replayed {
    let mut nodes = HashMap::from([(0, Node::accepted(true)), (1, Node::accepted(false))]);
    // The kinds of text found on the course to each node.
    let mut texts: HashMap<usize, [bool; 5]> = HashMap::new();
    // The nodes not reached, and whether a line that was not compared stands on the course there.
    let mut lost: HashMap<usize, bool> = HashMap::new();
    let mut replayed = Replayed {
        firsts: Vec::new(),
        counts: [0; 5],
        tasks: 0,
        unreached: 0,
        uncompared: [0; 5],
        reached_by: HashMap::new(),
    };
    for (number, line) in trace.lines().enumerate() {
        let fields: Vec<&str> = line.split('\t').collect();
        // A line of another form names its two nodes all the same, so what stands behind it is
        // counted as behind it.
        let node_at = |place: usize| fields.get(place)?.parse::<usize>().ok();
        let (parent, child) = (node_at(0), node_at(1));
        let inputs = match fields[..] {
            [_, _, at, message, end, ..] => format!("at +{at}ms, message {message}, end {end}"),
            _ => String::new(),
        };
        // The first line that names a node is the task by which the walk reached it: the
        // replay takes its own state of that node from that task alone, so that it stands
        // behind the same course as the trace's.
        let reaches = child.filter(|child| !replayed.reached_by.contains_key(child));
        if let Some(child) = reaches {
            let by = (parent.unwrap_or_default(), inputs.clone());
            replayed.reached_by.insert(child, by);
        }
        let Some((parent, node)) = parent.and_then(|at| Some((at, nodes.get(&at)?))) else {
            match parent.map(|parent| lost.get(&parent).copied()) {
                Some(Some(uncompared)) => {
                    replayed.uncompared[2] += usize::from(uncompared);
                    replayed.unreached += usize::from(!uncompared);
                    lost.extend(reaches.map(|child| (child, uncompared)));
                }
                // What stands behind a line of another form or a stray one is behind a line that
                // is not compared.
                unread => {
                    replayed.uncompared[if unread.is_some() { 3 } else { 0 }] += 1;
                    lost.extend(reaches.map(|child| (child, true)));
                }
            }
            continue;
        };
        let waits = |text: &String| {
            let named = |(action, live): &&Waited| *live && item(action) == *text;
            node.waiting.iter().find(named)
        };
        let knows = |(text, end): &(String, String)| {
            waits(text).is_none_or(|(action, _)| ends(action).contains(&end.as_str()))
        };
        // This walk gives no first task with a message, and its model of that task takes none.
        let read = match fields[..] {
            [_, to, at, message, end, commands, outcome, digest]
                if child.is_some() || to == "-" =>
            {
                let input = Input::parse(at, message, end);
                let input = input.filter(|i| node.now.is_some() || i.message.is_none());
                input.map(|input| (input, [end, commands, outcome, digest]))
            }
            _ => None,
        };
        let (input, [end, commands, outcome, digest]) = match read {
            Some((input, read)) if input.end.as_ref().is_none_or(knows) => (input, read),
            other => {
                replayed.uncompared[usize::from(other.is_some())] += 1;
                lost.extend(reaches.map(|child| (child, true)));
                continue;
            }
        };
        replayed.tasks += 1;
        let unwaited = (input.end.as_ref()).is_some_and(|(text, _)| waits(text).is_none());
        let step = node.step(&input);
        let gave_digest = format!("{:016x}", step.digest);
        let mut found = Vec::new();
        if unwaited {
            found.push((4, (*end).to_owned(), "no such wait".to_owned()));
        } else if step.commands != *commands {
            let kind = usize::from(timers_alone(commands, &step.commands));
            found.push((kind, (*commands).to_owned(), step.commands.clone()));
        } else {
            if step.outcome != *outcome {
                found.push((2, (*outcome).to_owned(), step.outcome.clone()));
            }
            if gave_digest != *digest {
                found.push((3, format!("the read-out's digest {digest}"), gave_digest));
            }
        }
        let text = |kind: usize| kind == 2 || kind == 3;
        let goes_on = found.iter().all(|(kind, ..)| text(*kind));
        let mut known = texts.get(&parent).copied().unwrap_or_default();
        for (kind, wrote, gave) in found {
            if std::mem::replace(&mut known[kind], text(kind)) {
                continue;
            }
            replayed.counts[kind] += 1;
            if !replayed.firsts.iter().any(|d| d.kind == kind) {
                let read_out = match kind {
                    3 => step.read_out.clone(),
                    _ => String::new(),
                };
                replayed.firsts.push(Difference {
                    kind,
                    line: number + 1,
                    parent,
                    inputs: inputs.clone(),
                    wrote,
                    gave,
                    read_out,
                });
            }
        }
        match reaches {
            Some(child) if goes_on => {
                texts.insert(child, known);
                nodes.insert(child, step.child);
            }
            _ => lost.extend(reaches.map(|child| (child, false))),
        }
    }
    replayed
}

/// How many lines `trace` lacks of the count that its writer states of it, in the line that
/// `write` prints; none where the trace holds that count and has another digest than the stated
/// one, where it holds more lines, or where `stated` is no such line. Another commit's walk writes
/// that line and the trace, so a change of either form keeps the earlier one readable.
fn short(stated: &str, trace: &str) -> Option<usize> {
    let (_, counts) = stated
        .trim_end()
        .strip_prefix("the walk: ")?
        .split_once(" states, ")?;
    let (tasks, digest) = counts.split_once(" tasks, digest ")?;
    let lacks = tasks
        .parse::<usize>()
        .ok()?
        .checked_sub(trace.lines().count())?;
    let whole = format!("{:016x}", fnv(FNV_START, trace.as_bytes())) == digest;
    (whole || lacks > 0).then_some(lacks)
}

/// The holding of a declaration to two builds, as each refusal and a line of the kinds found.
/// `base` says how the earlier commit was named: `default`, or `hand` for another commit than the
/// default's. `kept` holds the two trees' kept lines, and `replays` what `Replayed::differences`
/// wrote of the earlier build's trace under the later and of the later one's under the earlier. Two
/// equal kept lines with a difference are refused under any base, and so is a stray line or a trace
/// that is short; two that differ are refused unless the kinds found are exactly those that the
/// later line declares, but under a base named by hand, and where the earlier tree holds no kept
/// line, the declaration is not held. A kind counts whether a build's step or the form of its walk
/// gives it, and lines that were not compared are the kind `walk`. A replay that states none of the
/// counts of `UNCOMPARED`, as the walk ahead of them writes none, is named, and `walk` is then not
/// refused; one that states some of them and not all is refused under any base.
fn hold(base: &str, kept: [Option<&str>; 2], replays: [&str; 2]) -> (Vec<String>, String) {
    let mut refused = Vec::new();
    let mut found: [Option<(usize, String)>; 6] = Default::default();
    let (mut passed, mut uncounted) = (0, String::new());
    for (replay, [wrote, played]) in
        (replays.iter()).zip([["earlier", "later"], ["later", "earlier"]])
    {
        let rows = replay
            .lines()
            .map(|line| line.split('\t').collect::<Vec<_>>());
        for row in rows.clone() {
            let Some(kind) = KINDS.iter().position(|kind| *kind == row[0]) else {
                if !UNCOMPARED.contains(&row[0]) {
                    let word = row[0];
                    let line = format!("names `{word}`, which this walk does not know");
                    refused.push(format!("the {played} build's replay {line}"));
                }
                continue;
            };
            // A line with no course, as the walk ahead of the counts writes it, is the longest.
            let tasks = row.iter().filter(|line| line.starts_with("task "));
            let tasks = tasks.count().wrapping_sub(1);
            if found[kind].as_ref().is_none_or(|(least, _)| tasks < *least) {
                let mut words = row.into_iter().skip(1);
                let line = words.next().unwrap_or("of no number");
                let course = words.collect::<Vec<_>>().join("\n    ");
                let at = format!("line {line} of the {wrote} build's trace");
                let course = format!(", first at {at} under the {played} build:\n    {course}");
                found[kind] = Some((tasks, course));
            }
        }
        if !rows.clone().any(|row| UNCOMPARED.contains(&row[0])) {
            let line = "build's replay states no count of lines not compared";
            let _ = write!(uncounted, "; the {played} {line}");
            continue;
        }
        let counts = UNCOMPARED.map(|word| -> Option<usize> {
            let row = rows.clone().find(|row| row[0] == word)?;
            row.get(1)?.parse().ok()
        });
        let lacks: Vec<String> = (UNCOMPARED.iter().zip(counts))
            .filter(|(_, count)| count.is_none())
            .map(|(word, _)| format!("`{word}`"))
            .collect();
        if !lacks.is_empty() {
            let line = format!("states no count of {}", lacks.join(", "));
            refused.push(format!("the {played} build's replay {line}"));
        }
        let counts = counts.map(Option::unwrap_or_default);
        passed += counts[..3].iter().sum::<usize>();
        for (count, what) in counts[3..].iter().zip([
            "from a state that no line ahead of it reaches",
            "missing of the count that its writer states",
        ]) {
            if *count > 0 {
                refused.push(format!("the {wrote} build's trace: {count} lines {what}"));
            }
        }
    }
    let count = format!("{passed} lines were not compared");
    let compared = match passed {
        0 => String::new(),
        _ => format!("; {count}"),
    };
    found[5] = (passed > 0).then(|| (0, format!(": {count}")));
    let kinds: Vec<&str> = (KINDS.iter().zip(&found))
        .filter_map(|(kind, found)| found.is_some().then_some(*kind))
        .collect();
    let kinds = match kinds.is_empty() {
        true => "none".to_owned(),
        false => kinds.join(" "),
    };
    let stands = format!("the kinds found: {kinds}{compared}{uncounted}");
    let declares = match kept {
        [Some(earlier), Some(later)] if earlier == later => {
            Some(("the two kept lines are equal", Vec::new()))
        }
        [Some(_), Some(later)] if base == "default" => {
            let line = later.strip_suffix('\n').and_then(declared);
            line.map(|(_, declares)| ("the later kept line does not declare it", declares))
        }
        [Some(_), None] if base == "default" => None,
        _ => {
            let line = "the declaration was not held against this base";
            return (refused, format!("{stands}; {line}"));
        }
    };
    let Some((undeclared, declares)) = declares else {
        refused.push("the later tree holds no kept line of the one form".to_owned());
        return (refused, stands);
    };
    for (at, (kind, found)) in KINDS.iter().zip(&found).enumerate() {
        match (found, declares.contains(&at)) {
            (Some((_, course)), false) => {
                refused.push(format!("`{kind}` was found and {undeclared}{course}"));
            }
            (None, true) if at == 5 && !uncounted.is_empty() => {}
            (None, true) => refused.push(format!("`{kind}` is declared and was not found")),
            _ => {}
        }
    }
    (refused, stands)
}

impl Replayed {
    /// The course to `node` of the trace: whether it starts from the request that names no
    /// pair, and each task's inputs from the acceptance on.
    fn course(&self, mut node: usize) -> (bool, Vec<&str>) {
        let mut tasks = Vec::new();
        while let Some((parent, inputs)) = self.reached_by.get(&node).filter(|_| node > 1) {
            tasks.push(inputs.as_str());
            node = *parent;
        }
        tasks.reverse();
        (node == 1, tasks)
    }

    /// The course to `first` in lines, the task of the difference last.
    fn lines_to(&self, first: &Difference) -> Vec<String> {
        let (pairless, course) = self.course(first.parent);
        let course = course.into_iter().chain([first.inputs.as_str()]);
        let tasks = (1..)
            .zip(course)
            .map(|(n, inputs)| format!("task {n}: {inputs}"));
        let pairless = pairless.then(|| "the request names no pair".to_owned());
        pairless.into_iter().chain(tasks).collect()
    }

    /// What the holding reads, a line each with a tab between two fields: the first difference of
    /// each kind as its kind, the trace's line and its course; and each count of `UNCOMPARED`.
    fn differences(&self) -> String {
        let mut lines = String::new();
        for first in &self.firsts {
            let (kind, course) = (KINDS[first.kind], self.lines_to(first).join("\t"));
            let _ = writeln!(lines, "{kind}\t{}\t{course}", first.line);
        }
        for (word, count) in UNCOMPARED.iter().zip(self.uncompared) {
            let _ = writeln!(lines, "{word}\t{count}");
        }
        lines
    }

    /// The differences in words: the counts, and the first of each kind with its course.
    fn report(&self) -> String {
        let mut report = format!(
            "{} tasks replayed, {} behind a difference of commands not reached;",
            self.tasks, self.unreached
        );
        for (kind, count) in KINDS.iter().zip(self.counts) {
            let _ = write!(report, " {kind}: {count}");
        }
        let [untaken, unknown, behind, stray, short] = self.uncompared;
        let _ = write!(
            report,
            "\nnot compared: {untaken} lines whose inputs this walk does not take, {unknown} whose \
             end this build does not know, {behind} behind one of these, {stray} from a state that \
             no line ahead reaches, {short} missing of the count that the trace's writer states"
        );
        for first in &self.firsts {
            let (kind, line) = (KINDS[first.kind], first.line);
            let _ = write!(
                report,
                "\n\nthe first difference of the kind `{kind}`, at the trace's line {line}, in \
                 the last task of this course:"
            );
            for line in self.lines_to(first) {
                let _ = write!(report, "\n    {line}");
            }
            let (wrote, gave) = (&first.wrote, &first.gave);
            let _ = write!(
                report,
                "\n  the trace states: {wrote}\n  this build gives: {gave}"
            );
        }
        report
    }
}

/// The walk as a program, for the copy of this file that the script lays under `src/bin`:
/// `write <path> [line]` writes this build's trace to the path and, where a line is named, the
/// read-out behind that line's task to `<path>.read-out`; `replay <path>` replays the trace at
/// the path under this build, writes beside it what `Replayed::differences` gives and this
/// build's read-out behind the first of the kind `record`, and ends at 0 where it compared every
/// line and found no difference, else at 1, and at 2 where `<path>.stated`, the line that the
/// writer printed, is not of this trace; `hold <default or hand> <earlier kept line> <later kept
/// line> <differences> <differences>` prints what `hold` gives of those files and ends at 1 on a
/// refusal. Any other end is a failure.
#[cfg(not(test))]
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let words: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    match words.as_slice() {
        ["write", path, show @ ..] => {
            let show = show.first().and_then(|line| line.parse().ok());
            let walked = walk(show);
            std::fs::write(path, walked.trace).expect("write the trace");
            if let Some(shown) = walked.shown {
                std::fs::write(format!("{path}.read-out"), shown).expect("write the read-out");
            }
            println!(
                "the walk: {} states, {} tasks, digest {:016x}",
                walked.nodes.len(),
                walked.tasks,
                walked.digest
            );
        }
        ["replay", path] => {
            let trace = std::fs::read_to_string(path).expect("read the trace");
            let stated = std::fs::read_to_string(format!("{path}.stated"));
            let stated = stated.expect("read the line that the trace's writer printed");
            let Some(short) = short(&stated, &trace) else {
                eprintln!("the trace is not the one that its writer states");
                std::process::exit(2);
            };
            let mut replayed = replay(&trace);
            replayed.uncompared[4] = short;
            for first in replayed.firsts.iter().filter(|d| !d.read_out.is_empty()) {
                let beside = format!("{path}.{}.read-out", KINDS[first.kind]);
                std::fs::write(beside, &first.read_out).expect("write the read-out");
            }
            std::fs::write(format!("{path}.differences"), replayed.differences())
                .expect("write the differences");
            println!("{}", replayed.report());
            let equal = replayed.counts == [0; 5] && replayed.uncompared == [0; 5];
            std::process::exit(i32::from(!equal));
        }
        ["hold", base @ ("default" | "hand"), earlier, later, first, second] => {
            let kept = [earlier, later].map(|path| match std::fs::read_to_string(path) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                line => Some(line.expect("read a kept line")),
            });
            let replays = [first, second]
                .map(|path| std::fs::read_to_string(path).expect("read the differences"));
            let (refused, stands) = hold(
                base,
                kept.each_ref().map(Option::as_deref),
                replays.each_ref().map(String::as_str),
            );
            println!("{stands}");
            for refusal in &refused {
                println!("refused: {refusal}");
            }
            std::process::exit(i32::from(!refused.is_empty()));
        }
        _ => {
            eprintln!(
                "usage: replay_walk write <path> [line] | replay_walk replay <path> | replay_walk \
                 hold <default or hand> <kept> <kept> <differences> <differences>"
            );
            std::process::exit(2);
        }
    }
}

/// The line of the trace whose read-out the tests' walk keeps, and how many lines of the trace
/// the test of the replay replays.
#[cfg(test)]
const SHOWN: usize = 100;
#[cfg(test)]
const REPLAYED: usize = 2000;

/// What the walk gave, made once for the tests that read it.
#[cfg(test)]
fn walked() -> &'static Walked {
    static WALKED: std::sync::OnceLock<Walked> = std::sync::OnceLock::new();
    WALKED.get_or_init(|| walk(Some(SHOWN)))
}

/// This build's walk meets the kept digest, and the kept line has its one form. Rejects a build
/// that gives, for some course of the walk, another command, a timer of another length or
/// another text in the record than the build whose digest the file holds, and a line that
/// declares in another form.
#[test]
fn the_walk_gives_the_kept_digest() {
    let walked = walked();
    let digest = format!("{:016x}", walked.digest);
    println!(
        "the walk: {} states, {} tasks, digest {digest}",
        walked.nodes.len(),
        walked.tasks
    );
    let path = common::tree().join("tests/replay_walk/kept");
    let kept = std::fs::read_to_string(&path).expect("read tests/replay_walk/kept");
    let line = kept.strip_suffix('\n').expect("the kept line's end");
    let (held, _) = declared(line).unwrap_or_else(|| {
        panic!("another form than the digest and `none` or kinds of {KINDS:?}: {line:?}")
    });
    assert_eq!(
        digest, held,
        "this build's walk gives another digest than tests/replay_walk/kept holds: for some \
         course of the walk a command, a timer's length or a text that the record keeps \
         changed, or the walk itself did. `tests/replay_walk/two_builds.sh <base> <head>` names \
         the shortest such course; a change that is meant writes the new digest and the kinds \
         it declares into the file"
    );
}

/// The command of a timer, by rows by hand: the duty's, due 2 seconds behind the acceptance, ahead
/// of that moment, at it and behind it; and the next task of a state built by hand, whose driver
/// named that timer ahead of its moment or at it: the task takes the end of the timer that was
/// started, which is then started no more, and none of the other. Rejects a model that starts a
/// timer whose due moment has come, for which the driver's `begin` starts nothing, and one that
/// writes so and still fires it; no task of the walk names one.
#[test]
fn a_timer_whose_due_moment_has_come_starts_nothing() {
    let timer = Open::Timer {
        deadline: record::Deadline::Duty,
        due: moment(2000),
    };
    let record = Node::accepted(true).record;
    let given = |at| command(&record, &timer, at);
    assert_eq!(given(1999), ("timer Duty for 1ms".to_owned(), true));
    for at in [2000, 2001] {
        let nothing = "nothing at its bound for Timer Duty +2000ms".to_owned();
        assert_eq!(given(at), (nothing, false));
    }
    for (named_at, fires) in [(1999, true), (2000, false)] {
        let mut node = Node::accepted(true);
        node.start(&record, named_at, false, &mut Vec::new());
        node.now = Some(named_at);
        let next = node.step(&Input::timers(2001)).child;
        let fired = !next.started.contains(&timer);
        assert_eq!(fired, fires, "the timer named at {named_at}ms");
    }
}

/// The form of a kept line, by rows by hand. Rejects a reader that takes a kind it does not
/// know, a kind twice, two kinds in the other order, `none` beside a kind, no word at all, a
/// second line or a digest of another length or in upper case.
#[test]
fn a_kept_line_has_one_form() {
    let read = |words: &str| declared(&format!("00c50101caf3847e {words}")).map(|(_, k)| k);
    assert_eq!(read("none"), Some(vec![]));
    assert_eq!(read("record"), Some(vec![3]));
    let all = "command timer handler record end walk";
    assert_eq!(read(all), Some(vec![0, 1, 2, 3, 4, 5]));
    let refused =
        "|none |none record|record none|record command|walk end|record record|text|none\n";
    for words in refused.split('|') {
        assert_eq!(read(words), None, "{words:?}");
    }
    for digest in ["00C50101CAF3847E", "0c50101caf3847e", "00c50101caf3847e0"] {
        assert_eq!(declared(&format!("{digest} none")), None, "{digest}");
    }
    assert_eq!(declared("00c50101caf3847e"), None);
}

/// A scratch repository that holds the script of two builds, for the cases that run it.
#[cfg(test)]
struct Repository(common::TempDir);
#[cfg(test)]
const SCRIPT: &str = "tests/replay_walk/two_builds.sh";

#[cfg(test)]
impl Repository {
    fn new() -> Repository {
        let made = Repository(common::TempDir::new());
        for directory in ["src", "tests/replay_walk"] {
            std::fs::create_dir_all(made.path().join(directory)).expect("make a directory");
        }
        let script = common::tree().join(SCRIPT);
        std::fs::copy(script, made.path().join(SCRIPT)).expect("copy the script");
        made.git("init --quiet");
        made
    }

    fn path(&self) -> PathBuf {
        self.0.path().join("repository")
    }

    /// Runs `program` in the repository with no variable of the caller's but those by which a
    /// program and cargo's toolchain are found, and `vars`. Its `TMPDIR`, under which the script
    /// lays and runs the programs it builds, is a directory where files run.
    fn run(
        &self,
        program: &str,
        arguments: &[&str],
        vars: &[(&str, &str)],
    ) -> std::process::Output {
        let kept = [
            "PATH",
            "HOME",
            "CARGO_HOME",
            "RUSTUP_HOME",
            "RUSTUP_TOOLCHAIN",
        ];
        let kept = kept.map(|name| (name, std::env::var_os(name)));
        std::process::Command::new(program)
            .args(arguments)
            .current_dir(self.path())
            .env_clear()
            .envs(
                kept.iter()
                    .filter_map(|(name, value)| Some((name, value.as_ref()?))),
            )
            .env("TMPDIR", self.0.programs("tmp"))
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .envs(vars.iter().copied())
            .output()
            .expect("the program starts")
    }

    fn git(&self, arguments: &str) -> String {
        let output = self.run("git", &arguments.split(' ').collect::<Vec<_>>(), &[]);
        assert!(output.status.success(), "git {arguments}: {output:?}");
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    }

    /// Commits a package with an empty library and no walk. The package is a workspace of its own,
    /// as the tree's is, so a tree of it that is laid under another package's directory builds.
    fn package(&self) -> String {
        let package =
            "[package]\nname = \"p\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n[workspace]\n";
        self.0.write("repository/Cargo.toml", package);
        let lock = "version = 4\n\n[[package]]\nname = \"p\"\nversion = \"0.0.0\"\n";
        self.0.write("repository/Cargo.lock", lock);
        self.0.write("repository/src/lib.rs", "");
        self.commit()
    }

    fn commit(&self) -> String {
        self.git("add --all");
        self.git("-c user.name=t -c user.email=t commit --quiet -m.");
        self.git("rev-parse HEAD")
    }
}

/// The script of two builds, run in a scratch repository on a commit that tracks `src/bin` as a
/// symbolic link to a directory outside it, once as the earlier and once as the later commit; and
/// on a commit without it, where the clone's own `info/attributes` rewrites a file of the laid
/// tree or leaves it out. The first run is made once more under a `CDPATH` of the caller's, whose
/// directory holds the script's own path.
/// Rejects a script whose `cd` that variable leads there, one that lays such a commit, whose copy
/// of the walk's file then lands in that
/// directory, one that reads the later commit's tree only behind the earlier one's build,
/// which fails here: the repository holds no package, and one that compares the laid tree's
/// paths alone or nothing of it.
#[test]
fn a_commit_that_the_script_cannot_lay_as_it_stands_is_refused_ahead_of_its_build() {
    let made = Repository::new();
    let (repository, outside) = (made.path(), made.0.path().join("outside"));
    std::fs::create_dir(&outside).expect("make a directory");
    made.0
        .write("repository/tests/replay_walk.rs", "fn main() {}\n");
    made.0.write("repository/noted", "$Format:%H$\n");
    let plain = made.commit();
    std::os::unix::fs::symlink(&outside, repository.join("src/bin")).expect("lay the link");
    let linked = made.commit();
    let elsewhere = made.0.path().join("elsewhere");
    std::fs::create_dir_all(elsewhere.join("tests/replay_walk")).expect("make the directories");
    let elsewhere = elsewhere.to_str().expect("a path in UTF-8");
    for (build, earlier, later, cdpath) in [
        ("earlier", &linked, &plain, ""),
        ("later", &plain, &linked, ""),
        ("earlier", &linked, &plain, elsewhere),
    ] {
        let output = made.run("bash", &[SCRIPT, earlier, later], &[("CDPATH", cdpath)]);
        let printed = String::from_utf8_lossy(&output.stderr).into_owned();
        let entries = std::fs::read_dir(&outside).expect("read the link's target");
        let landed: Vec<_> = entries
            .map(|entry| entry.expect("an entry").file_name())
            .collect();
        let refusal = format!("the {build} commit {linked} tracks the symbolic link src/bin\n");
        assert_eq!(
            (output.status.code(), printed, landed),
            (Some(2), refusal, Vec::new()),
            "the status, the standard error and the files in the link's target"
        );
    }
    for (attribute, refusal) in [
        ("export-subst", "holds other bytes than the commit's"),
        ("export-ignore", "is not the commit's at the path noted"),
    ] {
        let attributes = format!("noted {attribute}\n");
        std::fs::write(repository.join(".git/info/attributes"), attributes).expect("the file");
        let output = made.run("bash", &[SCRIPT, &plain, &plain], &[]);
        let printed = String::from_utf8_lossy(&output.stderr).into_owned();
        let refusal = format!("the earlier tree {refusal}\n");
        assert_eq!((output.status.code(), printed), (Some(2), refusal));
    }
}

/// The script plays each commit by the walk that the commit holds. The repository is a package
/// whose walk is a stand-in: its model of the driver's step is one word, which it writes as its
/// trace, and its replay finds the kind `command` where a trace holds another. The later commit
/// changes the step and brings the model along, and the package's own code is one in both. Found
/// both ways; equal where the caller's one walk plays both, or where the earlier commit holds no
/// walk and the later one's plays it, which a line says. Every commit of the case tracks a file
/// whose name begins with a double quote, which the lay holds to its commit as any other.
/// Rejects a script that builds both trees
/// from one file of the walk, which finds no kind for such a change, one that takes the walk
/// of the work tree, which holds a third model, and one that hands the commit's names to git as
/// raw lines, which git reads as a quoted name and refuses.
#[test]
fn each_commit_is_played_by_its_own_walk() {
    let made = Repository::new();
    let walk = |step: &str| {
        let stand_in = r#"const STEP: &str = "<step>";
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args[1] == "write" {
        std::fs::write(&args[2], STEP).unwrap();
        return println!("the walk");
    }
    let read = std::fs::read_to_string(&args[2]).unwrap();
    let kind = if read == STEP { "none" } else { "command" };
    println!("{read} under {STEP}: {kind}");
    std::fs::write(format!("{}.differences", args[2]), "").unwrap();
    std::process::exit(i32::from(read != STEP));
}
"#;
        made.0.write(
            "repository/tests/replay_walk.rs",
            &stand_in.replace("<step>", step),
        )
    };
    made.0.write("repository/\"quoted", "kept\n");
    let bare = made.package();
    walk("first");
    let earlier = made.commit();
    walk("second");
    let later = made.commit();
    let third = walk("third");
    let third = third.to_str().expect("a path in UTF-8");
    let holds_none =
        format!("== the earlier commit {bare} holds no walk: the later commit's plays both");
    for (from, source, status, found) in [
        (
            &earlier,
            "",
            1,
            vec!["first under second: command", "second under first: command"],
        ),
        (&earlier, third, 0, vec!["third under third: none"; 2]),
        (
            &bare,
            "",
            0,
            vec![
                holds_none.as_str(),
                "second under second: none",
                "second under second: none",
            ],
        ),
    ] {
        let output = made.run("bash", &[SCRIPT, from, &later], &[("WALK_SOURCE", source)]);
        let printed = String::from_utf8_lossy(&output.stdout).into_owned();
        let lines = printed.lines().filter(|l| {
            l.contains(" under ") && !l.starts_with("==") || l.contains("holds no walk")
        });
        let gave = (output.status.code(), lines.collect::<Vec<_>>());
        assert_eq!(gave, (Some(status), found), "{output:?}");
    }
    let output = made.run("bash", &[SCRIPT, &later, &bare], &[]);
    let printed = String::from_utf8_lossy(&output.stderr).into_owned();
    let refusal = format!("the later commit {bare} holds no walk; WALK_SOURCE can name one\n");
    assert_eq!((output.status.code(), printed), (Some(2), refusal));
}

/// Against an earlier commit that holds no walk, the script ends at 3 where the compiler refuses
/// the later commit's, and at 2 where its link fails, for which cargo's last words are the same.
/// It ends at 2 as well where cargo keeps what a run ahead of it built, whose files here stand a
/// day ahead of the laid ones. Rejects a script that passes over a failed link as a walk that
/// does not fit, and one that plays another run's build for a commit.
#[test]
fn a_walk_that_was_not_built_from_its_commit_ends_the_script() {
    let made = Repository::new();
    let bare = made.package();
    let target = made.0.path().join("target");
    let target = target.to_str().expect("a path in UTF-8");
    let vars = [("WALK_HOLD", "default"), ("WALK_TARGET", target)];
    let ends = |walk: &str| {
        made.0.write("repository/tests/replay_walk.rs", walk);
        let output = made.run("bash", &[SCRIPT, &bare, &made.commit()], &vars);
        let printed = String::from_utf8_lossy(&output.stderr).into_owned();
        let last = printed.lines().last().unwrap_or_default().to_owned();
        (output.status.code(), last)
    };
    let (status, last) = ends("use p::absent;\nfn main() {}\n");
    assert_eq!(status, Some(3), "{last}");
    assert!(last.contains("which holds none: error[E"), "{last}");
    let failed = (Some(2), "the earlier build failed".to_owned());
    let unlinked = "extern \"C\" { fn absent(); }\nfn main() { unsafe { absent() } }\n";
    assert_eq!(ends(unlinked), failed);
    // A program that writes no trace is built, and ends the script behind its build.
    let plays = "fn main() {}\n";
    assert_ne!(ends(plays), failed);
    let ahead = [target, "-exec", "touch", "-d", "+1 day", "{}", "+"];
    assert!(made.run("find", &ahead, &[]).status.success());
    assert_eq!(ends(&format!("{plays}\n")), failed);
}

/// A command as a history's events name it: a timer by its deadline, an activity by its name,
/// the workflow's end.
#[cfg(test)]
fn kind(command: &str) -> String {
    let mut words = command.split(' ');
    match (words.next(), words.next()) {
        (Some("timer"), Some(deadline)) => format!("timer {deadline}"),
        (Some("Lay"), _) => "assign".to_owned(),
        (Some("complete"), _) => "complete".to_owned(),
        (Some(activity), _) => activity.to_lowercase(),
        (None, _) => String::new(),
    }
}

/// A state that the walk reached again and dropped goes on as the state it kept for it: each
/// next task of the one gives the commands of the other's by their kinds and the same outcome,
/// and leaves a state of the same outline or ends its course alike. Held one task further, for
/// the state behind each line whose number `DROPPED` divides and that reaches a state named
/// before, and for no others. Rejects an outline that leaves out a fact which a later task
/// reads: the one that held no earlier version's entries fails here.
#[test]
fn a_dropped_state_goes_on_as_the_kept_one() {
    let walked = walked();
    let mut named = std::collections::HashSet::new();
    let again = |(number, line): &(usize, &str)| {
        let reached = line.split('\t').nth(1).expect("the node a line reaches");
        !named.insert(reached.to_owned()) && reached != "-" && (number + 1) % DROPPED == 0
    };
    let again = walked.trace.lines().enumerate().filter(again).count();
    assert!(again > 0, "no state was reached again");
    assert_eq!(walked.dropped.len(), again);
    for (kept, dropped) in &walked.dropped {
        let kept = &walked.nodes[*kept];
        // The bound of a course's tasks counts the shortest course, which is the kept state's.
        let dropped = Node {
            tasks: kept.tasks,
            ..dropped.clone()
        };
        let goes_on = |node: &Node| -> Vec<_> {
            let task = |input: &Input| {
                let step = node.step(input);
                let commands: Vec<String> = step.commands.split("; ").map(kind).collect();
                let reached = (!step.leaf).then(|| step.child.key(&step.read_out));
                (input.at, commands, step.outcome, reached)
            };
            inputs_of(node).iter().map(task).collect()
        };
        let (ours, theirs) = (goes_on(kept), goes_on(&dropped));
        assert_eq!(ours.len(), theirs.len());
        for (ours, theirs) in ours.iter().zip(&theirs) {
            assert_eq!(ours, theirs);
        }
    }
}

/// The replay of this build's own trace finds nothing, and a line changed by hand is named by
/// its kind at its line, once: another command, a timer for another time, another outcome of a
/// transfer, another digest of the read-out, and an end of something this build does not wait
/// on. The report names the course to each, written here by hand: one from the request with no
/// pair, the others from the one with its pair. The replay reaches no task behind a difference
/// that is no text's, and every task behind another read-out. All of it over the trace's first
/// `REPLAYED` lines. Rejects a replay that passes over one of the five, one that reads a timer's
/// other length as another command, one that goes on behind another command, a timer's other
/// length or such an end or stops behind another read-out, and a report that names another
/// course or no course.
#[test]
fn a_replay_names_each_planted_difference_by_its_kind() {
    let walked = walked();
    let lines: Vec<&str> = walked.trace.lines().take(REPLAYED).collect();
    let shown = walked
        .shown
        .as_deref()
        .expect("the read-out behind the shown line");
    let digest = format!("{:016x}", fnv(FNV_START, shown.as_bytes()));
    assert!(lines[SHOWN - 1].ends_with(&digest), "{}", lines[SHOWN - 1]);
    let equal = replay(&lines.join("\n"));
    assert_eq!(equal.counts, [0; 5], "{}", equal.report());
    assert_eq!((equal.tasks, equal.unreached), (lines.len(), 0));
    // The course to the state behind the first task of the request with no pair, which the
    // trace's fourth line reaches: that request is found a task further back.
    assert_eq!(equal.course(5), (true, vec!["at +0ms, message -, end -"]));

    // Each plant: the fields of the first line it fits, changed, and the course that the report
    // names, whose last words, for a read-out, are the digest of the line as the walk wrote it;
    // the end is the fifth field, the commands the sixth, the outcome the seventh, the digest
    // the eighth. The first task that commands a laying alone stands behind the install's end at
    // the duty's deadline; the first that starts a timer is the first task at the acceptance;
    // the first transfer that its handler judges is to the owner, behind that task, and expects
    // the version that a handoff would take; the first read-out of the request with no pair is
    // the one behind its first task, at the acceptance; the first task with an end ends the
    // owner's laying behind the first task of the other request.
    type Plant = (
        usize,
        fn(&[&str]) -> bool,
        fn(&mut Vec<String>),
        &'static str,
    );
    let plants: [Plant; 5] = [
        (
            0,
            |fields| fields[5].starts_with("Lay "),
            |fields| fields[5] = "Resolve".to_owned(),
            "this course:\n    task 1: at +2000ms, message -, end -\n    task 2: at +2000ms, \
             message -, end Install { number: 1, version: 2, closing: false } = completed\n  \
             the trace states: Resolve\n  this build gives: Lay { name: \"lin\", version: 2 } \
             within 2000ms",
        ),
        (
            1,
            |fields| fields[5].starts_with("timer "),
            |fields| fields[5] = fields[5].replacen("ms", "9ms", 1),
            "this course:\n    task 1: at +0ms, message -, end -\n  the trace states: timer Request \
             for 40009ms; timer Duty for 2000ms; Lay { name: \"ada\", version: 1 } within \
             2000ms\n  this build gives: timer Request for 4000ms; timer Duty for 2000ms; \
             Lay { name: \"ada\", version: 1 } within 2000ms",
        ),
        (
            2,
            |fields| fields[6] != "-",
            |fields| fields[6].push('.'),
            "this course:\n    task 1: at +0ms, message -, end -\n    task 2: at +0ms, message \
             transfer ada 2, end -\n  the trace states: refused at version 1: expected version 2, \
             the duty stands at version 1.\n  this build gives: refused at version 1: expected \
             version 2, the duty stands at version 1",
        ),
        (
            3,
            |fields| fields[0] == "1",
            |fields| fields[7] = "0".repeat(16),
            "this course:\n    the request names no pair\n    task 1: at +0ms, message -, end -\n  \
             the trace states: the read-out's digest 0000000000000000\n  this build gives: ",
        ),
        (
            4,
            |fields| fields[4] != "-",
            |fields| fields[4] = "Install = completed".to_owned(),
            "this course:\n    task 1: at +0ms, message -, end -\n    task 2: at +0ms, message -, \
             end Install = completed\n  the trace states: Install = completed\n  this build \
             gives: no such wait",
        ),
    ];
    // Whether a line is the first that names the state it reaches, and a field of a line.
    let node = |line: &str, place: usize| line.split('\t').nth(place).map(str::to_owned);
    let mut named = std::collections::HashSet::new();
    let reaches: Vec<bool> = lines.iter().map(|l| named.insert(node(l, 1))).collect();
    for (kind, fits, change, course) in plants {
        let fits = |line: &&str| fits(&line.split('\t').collect::<Vec<_>>());
        let at = lines.iter().position(fits).expect("a line the plant fits");
        let mut fields: Vec<String> = lines[at].split('\t').map(str::to_owned).collect();
        change(&mut fields);
        let mut planted: Vec<String> = lines.iter().map(|line| (*line).to_owned()).collect();
        planted[at] = fields.join("\t");
        let replayed = replay(&planted.join("\n"));
        let first = replayed.firsts.first().expect("a difference");
        assert_eq!(
            (KINDS[first.kind], first.line),
            (KINDS[kind], at + 1),
            "{}",
            replayed.report()
        );
        let mut once = [0; 5];
        once[kind] = 1;
        assert_eq!(replayed.counts, once, "{}", replayed.report());
        let gave = node(lines[at], 7).filter(|_| kind == 3).unwrap_or_default();
        let course = &format!("{course}{gave}");
        assert!(replayed.report().ends_with(course), "{}", replayed.report());
        // The tasks that the replay does not reach, counted from the lines alone: those of a
        // state that the planted task, where its difference is no text's, or such a task
        // reached first. The plants of a command, of a timer and of an end stand ahead of such
        // tasks.
        let text = kind == 2 || kind == 3;
        let (mut lost, mut behind) = (Vec::new(), 0);
        for (number, line) in lines.iter().enumerate().skip(at) {
            let unreached = lost.contains(&node(line, 0));
            behind += usize::from(unreached);
            if reaches[number] && (unreached || number == at && !text) {
                lost.push(node(line, 1));
            }
        }
        assert_eq!((replayed.unreached, behind > 0), (behind, !text));
        // Behind a difference of a text the replay keeps this build's read-out, whose digest
        // is the one it gave.
        if kind == 3 {
            let kept = format!("{:016x}", fnv(FNV_START, first.read_out.as_bytes()));
            assert_eq!(kept, first.gave);
        }
        // The holding reads the kind and its course from what the replay writes.
        let written = [replayed.differences(), equal.differences()];
        let same = [Some("0"); 2];
        let (refused, _) = hold("hand", same, written.each_ref().map(String::as_str));
        let lines = replayed.lines_to(first).join("\n    ");
        let named = refused[0].starts_with(&format!("`{}` was found", KINDS[kind]));
        let whole = refused.len() == 1 && named && refused[0].ends_with(&lines);
        assert!(whole, "{refused:?}");
    }
}

/// A line that the replay does not compare is counted once by its reason, ahead of any compare,
/// and is no difference: an end that this build does not know of an item it waits on; a message
/// that this walk does not take, or takes in no first task, a line of another count of fields and
/// one whose node is no number; and a line from a state that no line reaches. The lines behind one
/// of these are counted as such, by the lines alone.
/// Rejects a replay that steps an unknown end as no event, which reads as a difference or as
/// equal, one that steps a message in the first task, one that skips a stray line in silence, one
/// that stops at another walk's line, and one that counts what stands behind such a line as stray.
#[test]
fn a_line_that_is_not_compared_is_counted_by_its_reason() {
    let lines: Vec<&str> = walked().trace.lines().take(REPLAYED).collect();
    let field = |at: usize, place: usize| lines[at].split('\t').nth(place).expect("a field");
    let first = |fits: &dyn Fn(usize) -> bool| (0..lines.len()).find(|at| fits(*at)).unwrap();
    let ended = first(&|at| field(at, 4).ends_with(" = done"));
    // A task whose course ends there, so that no line stands behind it.
    let leaf = first(&|at| field(at, 1) == "-");
    let unknown = field(ended, 4).replace(" = done", " = dropped");
    for (at, place, words, reason) in [
        (ended, 4, unknown.as_str(), 1),
        (ended, 7, "0\t0", 0),
        (ended, 0, "first", 0),
        (0, 3, "transfer lin 1", 0),
        (leaf, 1, "last", 0),
        (leaf, 3, "ask ada 1", 0),
        (leaf, 7, "0\t0", 0),
        (leaf, 0, "999999", 3),
    ] {
        let mut fields: Vec<&str> = lines[at].split('\t').collect();
        fields[place] = words;
        let planted = fields.join("\t");
        let mut trace = lines.clone();
        trace[at] = &planted;
        let replayed = replay(&trace.join("\n"));
        // The states that the planted line, or one behind it, reached first.
        let (mut lost, mut behind) = (Vec::new(), 0);
        for number in at..lines.len() {
            let is_behind = lost.contains(&field(number, 0));
            behind += usize::from(is_behind);
            let reaches = (0..number).all(|ahead| field(ahead, 1) != field(number, 1));
            if reaches && (is_behind || number == at) {
                lost.push(field(number, 1));
            }
        }
        assert_eq!(behind > 0, at != leaf);
        let mut uncompared = [0, 0, behind, 0, 0];
        uncompared[reason] = 1;
        let gave = (replayed.counts, replayed.unreached, replayed.uncompared);
        assert_eq!(gave, ([0; 5], 0, uncompared), "{}", replayed.report());
        assert_eq!(replayed.tasks + 1 + behind, lines.len());
    }
    // The walk's first line, moved to a state that no line reaches, and one line behind the state
    // that it reaches.
    let stray = lines[0].replacen('0', "999999", 1);
    let behind = first(&|at| field(at, 0) == field(0, 1));
    let replayed = replay(&[&stray, lines[behind]].join("\n"));
    let gave = (replayed.counts, replayed.unreached, replayed.uncompared);
    assert_eq!(gave, ([0; 5], 0, [0, 0, 1, 1, 0]), "{}", replayed.report());
}

/// A trace is held to the line that its writer printed: `foobar` and its FNV-1a digest, a vector
/// of the hash's authors. Rejects a reader that passes a trace cut at a line's end, one of the
/// stated count with another text, and one with no such line beside it.
#[test]
fn a_trace_is_held_to_the_count_and_the_digest_that_its_writer_states() {
    let of = |tasks: usize, digest: &str| {
        let stated = format!("the walk: 7 states, {tasks} tasks, digest {digest}\n");
        short(&stated, "foobar")
    };
    let other = "af63dc4c8601ec8c";
    assert_eq!(of(1, "85944171f73967e8"), Some(0));
    assert_eq!(of(4, other), Some(3));
    assert_eq!((of(1, other), of(0, other)), (None, None));
    assert_eq!(short("", "foobar"), None);
}

/// The holding of a declaration, by rows by hand: the base, the two kept lines, what the two
/// replays found, the start of each refusal, and what stands. Rejects a holding that passes two
/// equal lines over a difference, also under a base named by hand; one that takes a declared
/// kind as leave for others or passes one declared and not found; one that reads one replay of the
/// two; one that names a longer course; one that refuses under a base named by hand or an earlier
/// tree with no line, or is silent there; one that passes a stray line or a short trace; one that
/// passes lines not compared under `none`, or `walk` where every line was compared; one that
/// passes over a kind that another commit's walk names and this one does not know; one that asks
/// `walk` of a replay which states no such count, or is silent on it; and one that takes any file
/// short of a count for that walk's.
#[test]
fn the_declared_kinds_are_held_to_what_two_replays_found() {
    let kept = |digest: &str, kinds: &str| Some(format!("{digest} {kinds}\n"));
    let old = || kept("00c50101caf3847e", "none");
    let new = |kinds| kept("10c50101caf3847e", kinds);
    let far = "command\t7\ttask 1: a\ttask 2: b\n";
    let near = "command\t9\tthe request names no pair\ttask 1: c\n";
    let record = "record\t5\ttask 1: d\n";
    let both = &[far, record].concat();
    let near_course = "`command` was found and the later kept line does not declare it, first at \
        line 9 of the later build's trace under the earlier build:\n    the request names no \
        pair\n    task 1: c";
    let equal = "`record` was found and the two kept lines are equal, ";
    let no_line = "the later tree holds no kept line of the one form";
    let stray = "the earlier build's trace: 2 lines from a state ";
    let short = "the later build's trace: 3 lines missing ";
    let unfound = "`record` is declared and was not found";
    let uncompared = "`walk` was found and the later kept line does not declare it: 14 lines were \
        not compared";
    let not_held = "; the declaration was not held against this base";
    type Row<'a> = (
        &'a str,
        [Option<String>; 2],
        [&'a str; 2],
        &'a [&'a str],
        &'a str,
    );
    #[rustfmt::skip]
    let rows: [Row; 20] = [
        ("default", [old(), old()], ["", ""], &[], "none"),
        ("default", [old(), old()], ["", record], &[equal], "record"),
        ("hand", [old(), old()], [record, ""], &[equal], "record"),
        ("default", [old(), new("none")], ["", ""], &[], "none"),
        ("default", [old(), new("command record")], [far, record], &[], "command record"),
        ("default", [old(), new("record")], [both, near], &[near_course], "command record"),
        ("default", [old(), new("command record")], [far, ""], &[unfound], "command"),
        ("default", [old(), new("record command")], [both, ""], &[no_line], "command record"),
        ("default", [old(), None], ["", ""], &[no_line], "none"),
        ("default", [old(), old()], ["stray\t2\n", ""], &[stray], "none"),
        ("default", [old(), new("none")], ["untaken\t4\n", "unknown\t1\nbehind\t9\n"], &[uncompared], "walk, 14 lines were not compared"),
        ("default", [old(), new("walk")], ["untaken\t4\n", "unknown\t1\nbehind\t9\n"], &[], "walk, 14 lines were not compared"),
        ("default", [old(), new("walk")], ["", ""], &["`walk` is declared and was not found"], "none"),
        ("default", [None, new("none")], [both, ""], &[], "command record;"),
        ("hand", [old(), new("none")], [both, ""], &[], "command record;"),
        ("hand", [None, None], ["", record], &[], "record;"),
        ("hand", [None, None], ["", "short\t3\n"], &[short], "none;"),
        ("hand", [None, None], ["short\t1\n", "stray\t1\n"], &["the earlier build's trace: 1 lines missing ", "the later build's trace: 1 lines from "], "none;"),
        ("default", [old(), old()], ["", "signal\t4\ttask 1: a\n"], &["the earlier build's replay names `signal`, which this walk does not know"], "none"),
        ("hand", [old(), new("none")], ["stray\t2\n", ""], &[stray], "none;"),
    ];
    let counts = "untaken\t0\nunknown\t0\nbehind\t0\nstray\t0\nshort\t0\n";
    for (number, (base, kept, replays, refusals, kinds)) in rows.iter().enumerate() {
        // The counts that a row leaves out are 0.
        let replays = replays.map(|found| format!("{found}{counts}"));
        let kept = kept.each_ref().map(Option::as_deref);
        let (refused, stands) = hold(base, kept, replays.each_ref().map(String::as_str));
        let named = refused.len() == refusals.len()
            && (refused.iter().zip(*refusals)).all(|(gave, start)| gave.starts_with(start));
        assert!(named, "row {number}: {refused:?}");
        let kinds = kinds.replace(';', not_held).replace(',', ";");
        assert_eq!(stands, format!("the kinds found: {kinds}"), "row {number}");
    }
    // The walk ahead of these counts writes a kind with its line alone, and no count, so its replay
    // neither asks for `walk` nor refuses it.
    let replays = [&[far, counts].concat(), "command\t1\nrecord\t5\n"];
    let (refused, stands) = hold(
        "default",
        [old(), new("walk")].each_ref().map(Option::as_deref),
        replays,
    );
    let [command, record] = &refused[..] else {
        panic!("{refused:?}")
    };
    assert!(
        command.ends_with("    task 1: a\n    task 2: b"),
        "{command}"
    );
    assert!(
        record.contains("at line 5 of the later build's trace"),
        "{record}"
    );
    let uncounted = "; the earlier build's replay states no count of lines not compared";
    assert_eq!(
        stands,
        format!("the kinds found: command record{uncounted}")
    );
    // A file of some of the five words is no such walk's: it is refused under any base by the words
    // that it lacks, and the counts that it states are held.
    let four = "untaken\t0\nunknown\t0\nbehind\t0\nstray\t0\n";
    let lacks_one = "the later build's replay states no count of `short`";
    let lacks_four = "the later build's replay states no count of `untaken`, `unknown`, `behind`, \
        `short`";
    let two_stray =
        "the earlier build's trace: 2 lines from a state that no line ahead of it reaches";
    for (base, end) in [("default", ""), ("hand", not_held)] {
        for (replay, refusals) in [
            (four, &[lacks_one][..]),
            ("stray\t2\n", &[lacks_four, two_stray]),
        ] {
            let kept = [old(), new("none")];
            let kept = kept.each_ref().map(Option::as_deref);
            let (refused, stands) = hold(base, kept, [replay, counts]);
            assert_eq!(refused, refusals, "{base}: {replay:?}");
            assert_eq!(stands, format!("the kinds found: none{end}"));
        }
    }
}

/// A difference of one kind of text hides none of the other on its course, whichever stands
/// first and also in one task, and the same kind behind it is counted once. Rejects a replay
/// that keeps one mark for both kinds, one that reads the read-out behind an equal outcome alone,
/// and one that counts a kind again on the same course.
#[test]
fn a_replay_names_both_kinds_of_text_on_one_course() {
    let lines: Vec<&str> = walked().trace.lines().take(REPLAYED).collect();
    let field = |at: usize, place: usize| lines[at].split('\t').nth(place).expect("a field");
    let reaching = |node| (0..lines.len()).find(|at| field(*at, 1) == node);
    // A task that takes a transfer, the task that reached its state, and one behind it.
    let taken =
        |at: &usize| field(*at, 6).starts_with("accepted") && reaching(field(*at, 1)) == Some(*at);
    let taken = (0..lines.len()).find(taken).expect("a taken transfer");
    let ahead = reaching(field(taken, 0)).expect("the task ahead");
    let behind = (0..lines.len()).find(|at| field(*at, 0) == field(taken, 1));
    let behind = behind.expect("a task behind");
    // Each row: the lines whose read-out's digest is changed, and the line that names `record`;
    // the transfer's outcome is changed in each.
    for (digests, record) in [
        (vec![ahead, behind], ahead),
        (vec![behind], behind),
        (vec![taken, behind], taken),
    ] {
        let mut planted: Vec<String> = lines.iter().map(|line| (*line).to_owned()).collect();
        planted[taken] = planted[taken].replacen("accepted", "taken", 1);
        for at in &digests {
            let kept = planted[*at].len() - 16;
            planted[*at].replace_range(kept.., &"0".repeat(16));
        }
        let replayed = replay(&planted.join("\n"));
        assert_eq!(replayed.counts, [0, 0, 1, 1, 0], "{}", replayed.report());
        let line = |kind| {
            replayed
                .firsts
                .iter()
                .find(|d| d.kind == kind)
                .map(|d| d.line)
        };
        assert_eq!((line(2), line(3)), (Some(taken + 1), Some(record + 1)));
    }
}

/// The model of the driver gives, task for task, what a worker of this workflow commanded on
/// a stack: the course of one recorded history, written here by hand from its events, in
/// which a transfer moves the duty to a third name, the install of version 2 ends `failed`
/// once and passes on its next attempt, and that name's answer carries the update to its
/// result. What each task commanded is read from the events behind its completion:
/// `TimerStarted` with the deadline its duration tells, the request's 120 seconds ahead of
/// the duty's 20 and 1 second for the wait; `ActivityTaskScheduled` with its activity's name;
/// `WorkflowExecutionCompleted`. The wait's length is that timer's start-to-fire time, and the
/// tasks' moments, chosen by hand, stand off the whole second, so that a length counted from
/// the task and one counted from the acceptance differ. An activity whose end a task took is
/// over: event 9, `ActivityTaskCompleted`, ends the owner's laying of event 7 ahead of task 2,
/// and event 37 the third name's of event 35 ahead of task 7, and no later task schedules or
/// awaits either again. Rejects a model that starts what the record names in another order than
/// the driver does, one that starts the next install in the task of the failed end, one that
/// leaves out the laying's end, a task which commands nothing, and one that counts the wait's
/// length from the acceptance.
#[test]
fn the_model_gives_the_commands_of_a_recorded_history() {
    type Waited = fn(&Open) -> bool;
    type Task = (
        u64,
        Option<Message>,
        Option<(Waited, &'static str)>,
        &'static [&'static str],
    );
    let lay: Waited = |action| matches!(action, Open::Lay { .. });
    let install: Waited = |action| matches!(action, Open::Install { .. });
    let apply: Waited = |action| matches!(action, Open::Apply { .. });
    let verify: Waited = |action| matches!(action, Open::Verify { .. });
    let reply: Waited = |action| matches!(action, Open::Reply { .. });
    let transfer = Message::Transfer(STRANGER.to_owned(), 1);
    let answer = Message::Answer(Some(STRANGER.to_owned()), None);
    let course: [Task; 11] = [
        (0, None, None, &["timer Request", "timer Duty", "assign"]),
        (0, None, Some((lay, "done")), &[]),
        (500, Some(transfer), None, &["install"]),
        (500, None, Some((install, "failed")), &["timer Attempt"]),
        (1500, None, None, &["install"]),
        (1500, None, Some((install, "completed")), &["assign"]),
        (1500, None, Some((lay, "done")), &[]),
        (1500, Some(answer), None, &["apply"]),
        (1500, None, Some((apply, "completed")), &["verify"]),
        (1500, None, Some((verify, "present")), &["reply"]),
        (1500, None, Some((reply, "done")), &["complete"]),
    ];
    let mut node = Node::accepted(true);
    for (number, (at, message, end, recorded)) in course.into_iter().enumerate() {
        let end = end.map(|(waited, end)| {
            let ended = node.waiting.iter().find(|(action, _)| waited(action));
            let (action, _) = ended.expect("the driver waits on what the history ends");
            (item(action), end.to_owned())
        });
        let step = node.step(&Input {
            at,
            message,
            then: None,
            end: end.clone(),
        });
        // By the history the item that ended is over, so the record names it no more.
        let named = record::open(&step.child.record);
        let ended = |(text, _): (String, String)| named.iter().any(|action| item(action) == text);
        assert!(!end.is_some_and(ended), "task {} left out", number + 1);
        let commands = step.commands.split("; ").filter(|command| *command != "-");
        let commanded: Vec<String> = commands.map(kind).collect();
        assert_eq!(
            commanded,
            recorded,
            "task {}: {}",
            number + 1,
            step.commands
        );
        if recorded == ["timer Attempt"] {
            assert_eq!(step.commands, "timer Attempt for 1000ms");
        }
        node = step.child;
    }
    assert!(node.ended, "the course ends the workflow");
}

/// The model holds the next holder's laying back behind a cancelled one, by a course written by
/// hand from part 4 of the contract, which `tests/cancelled_laying.rs` holds the driver to: a
/// transfer over the owner's open laying cancels it ahead of the install, the install's return
/// lays nothing, the cancelled laying's end lays for the new holder, and no later task cancels
/// again. Rejects a model that starts that laying at the install's return, one that lets the
/// cancelled one go, so that nothing lays, and one that writes the cancel in each task.
#[test]
fn the_model_lays_for_the_next_holder_behind_the_end_of_a_cancelled_laying() {
    let owners = "Lay { name: \"ada\", version: 1 }";
    let install = "Install { number: 1, version: 2, closing: false }";
    let transfer = Message::Transfer(STRANGER.to_owned(), 1);
    let end = |item: &str, end: &str| Some((item.to_owned(), end.to_owned()));
    let course: [(Option<Message>, _, &str); 4] = [
        (None, None, "timer Request; timer Duty; assign"),
        (Some(transfer), None, "cancel; install"),
        (None, end(install, "completed"), "-"),
        (None, end(owners, "done"), "assign"),
    ];
    let mut node = Node::accepted(true);
    for (message, end, commanded) in course {
        let step = node.step(&Input {
            at: 0,
            message,
            then: None,
            end,
        });
        let kinds: Vec<String> = step.commands.split("; ").map(kind).collect();
        assert_eq!(kinds.join("; "), commanded, "{}", step.commands);
        node = step.child;
    }
}
