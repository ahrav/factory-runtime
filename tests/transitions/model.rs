//! The model of the two transitions (docs/VERIFICATION.md, "The two transitions", which states
//! the map, the five statements, the assumptions and the bounds): the transfer of authority and
//! the boundary between an effect and its acknowledgement, written from the duty contract's
//! table "The two transitions for M5", its D2, D4, D5 and its catalog, whose sentences each
//! statement quotes, and from no function of the runtime: it calls neither of the two functions.
//! It reads a record by its read-out alone and an event by its kind and what it names, and judges
//! one step: the read-outs ahead of a delivery and behind it, with the event and the moment of
//! its task. It counts the four states and the five kinds of step, and [`Model::counted`] fails
//! by name where a count is 0.
//!
//! A read settles an action of open or unknown end where it stands behind it and found the
//! change present, or, for an application, found it absent behind a returned install of a later
//! version (the contract's outcome: "Once the target holds that version, a former holder's
//! action changes nothing there").

use std::time::{Duration, SystemTime};

use factory_runtime::update::record::{Acted, Event, Read};
use factory_runtime::update::rfc3339;
use serde_json::Value;

/// A duty's state from its first holding, in the order of [`COUNTED`].
#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Held,
    Moving,
    Closing,
    Closed,
}

/// What the model counts: the four states, then the five kinds of step.
const COUNTED: [&str; 9] = [
    "held",
    "moving",
    "closing",
    "closed",
    "a move by an explicit transfer",
    "a move by the deadline's handoff",
    "the install's return",
    "a close",
    "a fixed result",
];
const TRANSFER: usize = 4;
const HANDOFF: usize = 5;
const RETURN: usize = 6;
const CLOSE: usize = 7;
const FIXED: usize = 8;

/// The model, with what it counted of the steps it judged.
#[derive(Debug, Default)]
pub struct Model {
    counts: [usize; COUNTED.len()],
}

/// One statement: the step from the first read-out to the last by the event at its moment.
type Statement = fn(&Duty, (&Event, SystemTime), &Duty) -> Result<(), &'static str>;

/// The statements in the order the model reads them: an end and the guards first, so a step
/// that breaks one of them is named by it ahead of what it starts.
const STATEMENTS: [(&str, Statement); 5] = [
    ("statement 3, an entry's end is written once", ends_once),
    ("statement 2, the guards", guards),
    ("statement 4, the close's order", close_order),
    ("statement 5, the record's half of T2", record_half),
    ("statement 1, what may start", may_start),
];

fn list<'a>(out: &'a Value, field: &str) -> &'a [Value] {
    out[field].as_array().map_or(&[], Vec::as_slice)
}

/// The kind and the number of the entry whose end `event` is, where it is one.
fn ending(event: &Event) -> Option<(&'static str, usize)> {
    match event {
        Event::Installed { number, .. } => Some(("install", *number)),
        Event::Applied { number, .. } => Some(("apply", *number)),
        Event::Verified { number, .. } => Some(("verify", *number)),
        _ => None,
    }
}

/// The outcome an end event reports for its entry.
fn report(event: &Event) -> Option<&'static str> {
    let acted = |ended: &Acted| match ended {
        Acted::Completed(_) => "completed",
        Acted::Refused(_) => "refused",
        Acted::Failed(_) => "failed",
        Acted::Unknown(_) => "unknown",
    };
    match event {
        Event::Installed { ended, .. } | Event::Applied { ended, .. } => Some(acted(ended)),
        Event::Verified { ended, .. } => Some(match ended {
            Read::Passed(_) => "completed",
            Read::Failed(_) => "failed",
            Read::Unknown(_) => "unknown",
        }),
        _ => None,
    }
}

impl Model {
    /// Judges the step from the read-out `before`, whose result was fixed at `fixed` where it
    /// stands (a fact the read-out keeps no moment of, which the walk carries beside it), to
    /// `after` by `event` in a task at `t`, and counts it; a statement that does not hold fails
    /// the step with its name.
    pub fn step(
        &mut self,
        (before, fixed): (&Value, Option<SystemTime>),
        (event, t): (&Event, SystemTime),
        after: &Value,
    ) -> Result<(), String> {
        let (mut b, a) = (Duty::read(before)?, Duty::read(after)?);
        b.fixed = fixed;
        for (name, holds) in STATEMENTS {
            holds(&b, (event, t), &a).map_err(|why| format!("the model, {name}: {why}"))?;
        }
        self.counts[a.state as usize] += 1;
        for version in a.added(&b, "versions") {
            let kind = match version["cause"].as_str() {
                Some("transfer") => TRANSFER,
                Some("deadline") => HANDOFF,
                _ => CLOSE,
            };
            self.counts[kind] += 1;
        }
        self.counts[RETURN] += usize::from(b.state == State::Moving && a.state == State::Held);
        self.counts[FIXED] += usize::from(b.state != State::Closed && a.state == State::Closed);
        Ok(())
    }

    /// What the model counted, each count named, or the names of those counted 0 times.
    pub fn counted(&self) -> Result<String, String> {
        let named = COUNTED.iter().zip(self.counts);
        let none: Vec<&str> = (named.clone())
            .filter(|(_, count)| *count == 0)
            .map(|(name, _)| *name)
            .collect();
        match none.is_empty() {
            true => Ok(named
                .map(|(name, count)| format!("{name}: {count}"))
                .collect::<Vec<_>>()
                .join(", ")),
            false => Err(format!("the model counted 0 of: {}", none.join(", "))),
        }
    }
}

/// A read-out as the model reads it: its state, the version that stands, the acceptance and the
/// request's two deadlines in seconds, the duty's and the request's.
struct Duty<'a> {
    out: &'a Value,
    state: State,
    version: u64,
    accepted: &'a str,
    deadlines: (u64, u64),
    /// The moment the result was fixed, where the walk hands it over.
    fixed: Option<SystemTime>,
}

impl<'a> Duty<'a> {
    /// Maps the read-out `out` to a state of the model. A read-out that names a state outside
    /// the four, whose last version is not its `authority_version` or whose version and holder
    /// fit another state, or that holds no acceptance or deadlines, fails by the map.
    fn read(out: &'a Value) -> Result<Duty<'a>, String> {
        let state = match out["state"].as_str() {
            Some("held") => State::Held,
            Some("moving") => State::Moving,
            Some("closing") => State::Closing,
            Some("closed") => State::Closed,
            other => {
                return Err(format!(
                    "the model's map: the state {other:?} is none of four"
                ))
            }
        };
        let text = out["request"]["text"].as_str().unwrap_or_default();
        let request: Value = serde_json::from_str(text).unwrap_or_default();
        let seconds = |field: &str| request[field].as_u64();
        let (Some(accepted), Some(duty), Some(deadline)) = (
            out["accepted_at"].as_str(),
            seconds("duty_deadline_seconds"),
            seconds("deadline_seconds"),
        ) else {
            return Err("the model's map: no acceptance or no deadlines".to_owned());
        };
        let duty = Duty {
            out,
            state,
            version: out["authority_version"].as_u64().unwrap_or_default(),
            accepted,
            deadlines: (duty, deadline),
            fixed: None,
        };
        let last = list(out, "versions").last().unwrap_or(&Value::Null);
        let (holder, held) = (duty.holder(), last["holder"].as_str());
        let installed = duty.installed(duty.version);
        let mapped = last["version"] == duty.version
            && match state {
                State::Held => holder.is_some() && held == holder && installed,
                State::Moving => holder.is_some() && held == holder && !installed,
                State::Closing => holder.is_none() && last["cause"] == "close",
                State::Closed => true,
            };
        match mapped {
            true => Ok(duty),
            false => Err(format!(
                "the model's map: {state:?} does not fit the version or holder"
            )),
        }
    }

    fn holder(&self) -> Option<&'a str> {
        self.out["holder"].as_str()
    }

    fn actions(&self) -> &'a [Value] {
        list(self.out, "actions")
    }

    /// The action of `number`, where the record holds it.
    fn action(&self, number: usize) -> Option<&'a Value> {
        self.actions()
            .iter()
            .find(|action| action["number"] == number)
    }

    /// The entries of `field` that this read-out holds behind those of `before`.
    fn added(&self, before: &Duty, field: &str) -> &'a [Value] {
        let entries = list(self.out, field);
        &entries[list(before.out, field).len().min(entries.len())..]
    }

    /// The entry of the version `version`.
    fn entry(&self, version: u64) -> &'a Value {
        let mut versions = list(self.out, "versions").iter();
        versions
            .find(|v| v["version"] == version)
            .unwrap_or(&Value::Null)
    }

    /// Whether the install of `version` returned: the first version takes none.
    fn installed(&self, version: u64) -> bool {
        version == 1 || self.entry(version)["installed_at"].is_string()
    }

    /// Whether a task at `t` stands at or behind the deadline `seconds` from the acceptance, to
    /// the millisecond the read-out keeps.
    fn due(&self, t: SystemTime, seconds: u64) -> bool {
        let from = t.checked_sub(Duration::from_secs(seconds)).map(rfc3339);
        from.is_some_and(|from| from.as_str() >= self.accepted)
    }

    /// Whether an answer counted under `version` (D3): it names that version, or it names none
    /// and that version is the first its name holds.
    fn counted_under(&self, version: u64) -> bool {
        let first = |name: &Value| {
            let mut versions = list(self.out, "versions").iter();
            versions
                .find(|v| v["holder"] == *name)
                .map(|v| &v["version"])
        };
        list(self.out, "answers").iter().any(|answer| {
            answer["verdict"] == "counted"
                && match answer["version"].as_u64() {
                    Some(named) => named == version,
                    None => first(&answer["name"]).is_some_and(|v| *v == version),
                }
        })
    }

    /// Whether a read behind the action at `at` settled it: it found the change present, or,
    /// where `writes` holds, found it absent behind a returned install of a later version.
    fn settled(&self, at: usize, writes: bool) -> bool {
        let actions = self.actions();
        let under = actions[at]["version"].as_u64();
        let fence = |e: &Value| {
            e["kind"] == "install" && e["outcome"] == "completed" && e["version"].as_u64() > under
        };
        (at + 1..actions.len()).any(|read| {
            let found = &actions[read]["found"];
            let fenced = actions[at + 1..read].iter().any(fence);
            actions[read]["kind"] == "verify"
                && (found == "present" || writes && found == "absent" && fenced)
        })
    }

    /// Whether an action of open or unknown end under a version below `below` stands with no
    /// read behind it that settled it: where `writes` holds, an application, which a read of the
    /// change present or, behind a fence, absent settles; else an action of any kind, which a read
    /// of the change present alone settles (the close's guard,
    /// docs/decisions/47-two-transitions.md).
    fn unsettled(&self, below: u64, writes: bool) -> bool {
        (self.actions().iter().enumerate()).any(|(at, action)| {
            matches!(action["outcome"].as_str(), Some("open" | "unknown"))
                && action["version"].as_u64() < Some(below)
                && (!writes || action["kind"] == "apply")
                && !self.settled(at, writes)
        })
    }
}

/// Statement 3, from D5 ("each install, application or read is one entry of the record ... with
/// files of its own and an end written once"; "`completed` ... and `refused` ... come from the
/// runner's report alone") and the table ("an apply entry goes from `open` to `completed`,
/// `failed`, `refused` or `unknown`"), with D4 ("A refusal is recorded `refused` and never
/// retried"): each entry keeps its number, kind and version, and an end once written with what
/// it brought; an end other than `unknown` comes by the event of that entry's end, and an entry
/// becomes `unknown` by its own end, by a version the step takes or by the fix ("left open at a
/// transfer or a close"); an install's return stands on its version; behind a refused
/// application no action starts under
/// its version.
fn ends_once(b: &Duty, (event, t): (&Event, SystemTime), a: &Duty) -> Result<(), &'static str> {
    let (was, now) = (b.actions(), a.actions());
    let kept = |(w, n): (&Value, &Value)| {
        let brought: &[&str] = match w["kind"].as_str() {
            Some("verify") => &["outcome", "evidence", "found", "revision"],
            _ => &["outcome", "evidence"],
        };
        let ended = w["outcome"] != "open";
        ["number", "kind", "version"].iter().all(|k| w[*k] == n[*k])
            && (!ended || brought.iter().all(|k| w[*k] == n[*k]))
    };
    if now.len() < was.len() || !was.iter().zip(now).all(kept) {
        return Err("an entry's end changed, or an entry left the record");
    }
    let ends = ["open", "completed", "failed", "refused", "unknown"];
    if !now
        .iter()
        .all(|e| ends.iter().any(|end| e["outcome"] == *end))
    {
        return Err("an entry ends other than completed, failed, refused or unknown");
    }
    let reported = |e: &Value| !matches!(e["outcome"].as_str(), Some("open" | "unknown"));
    let fixed = a.state == State::Closed && b.state != State::Closed;
    let left = !a.added(b, "versions").is_empty() || fixed;
    for (at, e) in now.iter().enumerate() {
        let opened = was.get(at).is_none_or(|w| w["outcome"] == "open");
        let own = ending(event).is_some_and(|(kind, n)| e["kind"] == kind && e["number"] == n);
        if opened && e["outcome"] != "open" && !own && (reported(e) || !left) {
            return Err("an entry ends by another event than its own end, a move or the fix");
        }
        let ended_by_deadline = fixed && b.state != State::Closing && b.due(t, b.deadlines.1);
        let late = !a.added(b, "versions").is_empty() || ended_by_deadline;
        let told = e["outcome"].as_str() == report(event) || late && e["outcome"] == "unknown";
        if opened && e["outcome"] != "open" && own && !told {
            return Err("an entry ends other than its own end reports");
        }
        if e["kind"] == "verify" && e["outcome"] == "unknown" && !e["found"].is_null() {
            return Err("a read of unknown end states a finding");
        }
        if opened && own && e["outcome"] != "open" {
            let path = |p: &std::path::PathBuf| Value::from(p.to_string_lossy().into_owned());
            let brought = match event {
                _ if e["outcome"] == "unknown" => Value::Null,
                Event::Installed { ended, .. } | Event::Applied { ended, .. } => match ended {
                    Acted::Completed(p) | Acted::Refused(p) | Acted::Failed(Some(p)) => path(p),
                    _ => Value::Null,
                },
                Event::Verified {
                    ended: Read::Passed(r) | Read::Failed(Some(r)),
                    ..
                } => path(&r.evidence),
                _ => Value::Null,
            };
            if e["evidence"] != brought {
                return Err("an entry's evidence is not what its own end brought");
            }
        }
        if opened && own && e["kind"] == "verify" && e["outcome"] != "unknown" {
            // D5: a read states the change present where it passed and says so, absent where
            // it failed and says so, and nothing otherwise.
            let stated = match event {
                Event::Verified {
                    ended: Read::Passed(r),
                    ..
                } => r.found.as_deref().filter(|f| *f == "present"),
                Event::Verified {
                    ended: Read::Failed(Some(r)),
                    ..
                } => r.found.as_deref().filter(|f| *f == "absent"),
                _ => None,
            };
            if e["found"].as_str() != stated {
                return Err("a read's finding is not the one its own end reports");
            }
        }
        let version = e["version"].as_u64().unwrap_or_default();
        let returned = e["kind"] != "install" || e["outcome"] != "completed";
        if !returned && !a.installed(version) {
            return Err("an install returned, and its version states no return");
        }
        let refused = e["kind"] == "apply" && e["outcome"] == "refused";
        if refused
            && now[at + 1..]
                .iter()
                .any(|later| later["version"] == e["version"])
        {
            return Err("an action starts under the version of a refused application");
        }
    }
    Ok(())
}

/// Statement 2, from D2 (the handler "raises the version by one and names the holder"; the
/// handoff is made "once, at the first task at or behind the duty's deadline, where no answer
/// has counted under the present version and the holder is another than the successor") and the
/// table (Held is entered by "the install of v returning while v is the record's version",
/// Closing when "the duty ends with no passed read over an action open or of unknown end",
/// Closed when "the result is fixed"): each version a step adds rises by one in the step's task,
/// by a transfer that expected the standing version, by the duty's handoff, once, while the
/// read-out names the duty's timer, or by a close that is owed, once, at the request's deadline
/// or at an end that can leave the duty unsettled; `moving` becomes `held` by its
/// install's return alone, and a returned install's mark stays; `closing` is left for
/// `closed` alone, and `closed` never.
fn guards(b: &Duty, (event, t): (&Event, SystemTime), a: &Duty) -> Result<(), &'static str> {
    let (was, now) = (list(b.out, "versions"), list(a.out, "versions"));
    let kept = |(w, n): (&Value, &Value)| {
        let returned = w["installed_at"].is_null() || w["installed_at"] == n["installed_at"];
        ["version", "holder", "cause", "at"]
            .iter()
            .all(|k| w[*k] == n[*k])
            && returned
    };
    if now.len() < was.len() || !was.iter().zip(now).all(kept) {
        return Err("a version changed or left the record");
    }
    let (mut standing, mut holder) = (b.version, b.holder());
    let successor = b.out["successor"].as_str();
    let added = a.added(b, "versions");
    for (at, version) in added.iter().enumerate() {
        let to = version["holder"].as_str();
        if version["version"] != standing + 1 || version["at"] != rfc3339(t) {
            return Err("a version does not rise by one, in the step's task");
        }
        let before = &now[..was.len() + at];
        let taken = |cause: &str| before.iter().any(|v| v["cause"] == cause);
        let timed = |o: &Value| o["kind"] == "timer" && o["deadline"] == "duty";
        let moved = match (version["cause"].as_str(), event) {
            (Some("transfer"), Event::Transfer { to: named, expect }) => {
                *expect == standing && to == Some(named.as_str())
            }
            (Some("deadline"), _) => {
                let first = list(b.out, "open").iter().any(timed) && !taken("deadline");
                let due = b.due(t, b.deadlines.0) && first;
                due && !b.counted_under(standing) && holder != successor && to == successor
            }
            (Some("close"), _) => {
                let passed = |ended: &Acted| matches!(ended, Acted::Completed(_));
                let ends = match event {
                    Event::Laid { ok, .. } => !ok,
                    Event::Installed { ended, .. } | Event::Applied { ended, .. } => !passed(ended),
                    Event::Verified { .. } => true,
                    _ => false,
                };
                let owed = (b.due(t, b.deadlines.1) || ends) && !taken("close");
                to.is_none() && at + 1 == added.len() && owed && a.unsettled(standing + 1, false)
            }
            _ => false,
        };
        if !moved {
            return Err(
                "a version rises by no transfer of the standing version, due handoff or owed close",
            );
        }
        (standing, holder) = (standing + 1, to);
    }
    let returned = ending(event).is_some_and(|(kind, number)| {
        a.action(number).is_some_and(|install| {
            kind == "install"
                && install["version"] == a.version
                && install["outcome"] == "completed"
                && a.entry(a.version)["installed_at"] == rfc3339(t)
        })
    });
    let illegal = match (b.state, a.state) {
        (State::Moving, State::Held) => !(added.is_empty() && returned),
        (State::Closing, State::Closing | State::Closed) => false,
        (State::Closing, _) => true,
        (State::Closed, later) => later != State::Closed,
        _ => false,
    };
    match illegal {
        true => Err(
            "a duty moves, is held, or leaves closing or closed other than as D2 and the table say",
        ),
        false => Ok(()),
    }
}

/// Statement 4, from E2 ("A close with no passed read, over an action that is open or of unknown
/// end, runs in this order: the next version with no holder, its install returned, the read, the
/// reply") and D6 (`effect` is "`applied` or `absent`, with the evidence of the read that stated
/// it, or `unread`, with none"): the step that takes the close's version leaves the duty closing;
/// the close's version holds its install first and a read only behind that install's return; a
/// closing duty is closed at its read's end or its install's end other than a return; once the
/// reply has written the result, it reads `unread` with no evidence where the install did not
/// return or the read stated nothing, else what the read stated with its evidence; a result
/// fixed with no close leaves no application that may still write (E2: "nothing changes the
/// target behind a result other than `unread`").
fn close_order(b: &Duty, (event, _): (&Event, SystemTime), a: &Duty) -> Result<(), &'static str> {
    let close = |v: &Value| v["cause"] == "close";
    if a.added(b, "versions").iter().any(close) && a.state != State::Closing {
        return Err("a close fixes its result in the step that takes its version");
    }
    let closing = list(a.out, "versions").last().is_some_and(close);
    let under: Vec<&Value> = (a.actions().iter())
        .filter(|e| closing && e["version"] == a.version)
        .collect();
    let kinds: Vec<&Value> = under.iter().map(|e| &e["kind"]).collect();
    let ordered = kinds == ["install"]
        || kinds == ["install", "verify"] && under[0]["outcome"] == "completed";
    if closing && !ordered {
        return Err(
            "the close starts no install, a read with no install returned, or another action",
        );
    }
    let own = |at: usize| {
        let end = ending(event);
        let by = |e: &Value| end.is_some_and(|(kind, n)| e["kind"] == kind && e["number"] == n);
        under
            .get(at)
            .is_some_and(|e| by(e) && e["outcome"] != "open")
    };
    let ended = own(0) && under[0]["outcome"] != "completed" || own(1);
    if b.state == State::Closing && a.state == State::Closed && !ended {
        return Err("the close fixes its result other than behind its read's end or its install's");
    }
    let fixed = a.state == State::Closed && !matches!(b.state, State::Closing | State::Closed);
    if fixed && a.unsettled(u64::MAX, true) {
        return Err("a result is fixed over an application that may still write, with no close");
    }
    let result = &a.out["result"];
    if closing && !result.is_null() && b.out["result"].is_null() {
        let read = under.get(1).copied().unwrap_or(&Value::Null);
        let lost = under[0]["outcome"] != "completed" || read["outcome"] == "unknown";
        let (effect, evidence) = match read["found"].as_str() {
            Some("present") if !lost => ("applied", &read["evidence"]),
            Some("absent") if !lost => ("absent", &read["evidence"]),
            _ => ("unread", &Value::Null),
        };
        if result["effect"] != effect || result["evidence"] != *evidence {
            return Err("the close's result states another effect than its install and read give");
        }
    }
    Ok(())
}

/// Statement 5, from T2 ("under v+1 nothing but that install starts and no instruction is laid
/// until it has returned"): while the record's version waits for its install, a step adds no
/// instruction under it and no action but that install, or the install of a version the step
/// took behind it. The first version takes no install (D2, D4), so this holds from a move or a
/// close on.
fn record_half(b: &Duty, _: (&Event, SystemTime), a: &Duty) -> Result<(), &'static str> {
    if a.installed(a.version) {
        return Ok(());
    }
    let install = |e: &Value| {
        let v = e["version"].as_u64().unwrap_or_default();
        e["kind"] == "install" && (v == a.version || v > b.version && v <= a.version)
    };
    if !a.added(b, "actions").iter().all(install) {
        return Err("an action other than the install starts while the version waits for it");
    }
    if (a.added(b, "instructions").iter()).any(|i| i["version"] == a.version) {
        return Err("an instruction is laid under a version that waits for its install");
    }
    Ok(())
}

/// Statement 1, from the table's column "What may start" (Held: "the holder's answer under v;
/// actions under v"; Moving: "the install of v+1 alone"; Closing: "the install of v+1, then the
/// read"; Closed: "the reply alone"): what the read-out's `open` names, other than timers and the
/// awaited answer, and each action the step adds, is of a kind the state lets start and under the
/// record's version, but the install of a version the same step superseded. An instruction the
/// step adds is the end of a laying that started while its version was held
/// (docs/decisions/47-two-transitions.md):
/// the step is that laying's end, which `open` named ahead of the step, or which a step of its
/// task stopped naming by taking the next version, counting its holder's answer or fixing the
/// result.
fn may_start(b: &Duty, (event, t): (&Event, SystemTime), a: &Duty) -> Result<(), &'static str> {
    let kinds: &[&str] = match a.state {
        State::Held => &["lay", "apply", "verify"],
        State::Moving => &["install"],
        State::Closing => &["install", "verify"],
        State::Closed => &["reply"],
    };
    let lets = |kind: &Value| kinds.iter().any(|k| kind.as_str() == Some(k));
    let under = |kind: &Value| {
        let is_open = |e: &&Value| e["kind"] == *kind && e["outcome"] == "open";
        a.actions()
            .iter()
            .filter(is_open)
            .any(|e| e["version"] == a.version)
    };
    for named in list(a.out, "open") {
        let kind = &named["kind"];
        let held = match kind.as_str() {
            Some("timer" | "answer") => continue,
            Some("lay") => named["name"].as_str() == a.holder(),
            Some("reply") => true,
            _ => under(kind),
        };
        if !lets(kind) || !held {
            return Err(
                "open names an activity its state does not let start, or under another version",
            );
        }
    }
    for action in a.added(b, "actions") {
        let v = action["version"].as_u64().unwrap_or_default();
        let superseded = action["kind"] == "install" && v > b.version && v < a.version;
        if !(v == a.version && lets(&action["kind"]) || superseded) {
            return Err("an action the step adds is of a kind its state does not let start");
        }
    }
    let now = rfc3339(t);
    let counted = |answer: &Value, to: &Value| {
        answer["verdict"] == "counted" && answer["at"] == now && answer["name"] == *to
    };
    for instruction in a.added(b, "instructions") {
        let version = instruction["version"].as_u64().unwrap_or_default();
        let to = &instruction["to"];
        let own = matches!(event, Event::Laid { name, version: v, ok: true }
            if to == name.as_str() && *v == version);
        let named = |open: &Value| open["kind"] == "lay" && open["name"] == *to;
        let in_its_task = b.version == version && list(b.out, "open").iter().any(named)
            || a.entry(version + 1)["at"] == now
            || list(a.out, "answers")
                .iter()
                .any(|answer| counted(answer, to))
            || a.state == State::Closed && (b.state != State::Closed || b.fixed == Some(t));
        let laid = own
            && a.entry(version)["holder"] == *to
            && a.installed(version)
            && instruction["at"] == now;
        if !(laid && in_its_task) {
            return Err(
                "an instruction the step adds is no laying's end under a version its name held",
            );
        }
    }
    Ok(())
}
/// Group 3, the model's own steps, on read-outs written by hand from the parent's table: an
/// allowed step of each kind is accepted and counted, and a step against each statement is
/// refused by that statement's name, as is a state outside the four and a count of 0. Rejects a
/// model that allows everything, and one that counts what it never judged.
mod steps {
    use super::*;
    use factory_runtime::update::record::{Acted, Deadline, Read, Reading};
    use serde_json::json;
    use std::path::PathBuf;
    use std::time::UNIX_EPOCH;

    const ADA: Option<&str> = Some("ada");
    const KAI: Option<&str> = Some("kai");
    const LIN: Option<&str> = Some("lin");

    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(1_000_000 + seconds)
    }

    fn when(seconds: u64) -> Value {
        json!(rfc3339(at(seconds)))
    }

    /// A version as (holder, cause, taken at, its install's return), in seconds.
    type Version = (Option<&'static str>, &'static str, u64, Option<u64>);

    /// A read-out with the duty's deadline at 20 seconds and the successor `lin`: its state, its
    /// versions, its actions as (kind, version, outcome, found) numbered from 1, and what is open
    /// as (kind, name).
    fn out(
        state: &str,
        versions: &[Version],
        actions: &[(&str, u64, &str, Option<&str>)],
        open: &[(&str, Option<&str>)],
    ) -> Value {
        let versions: Vec<Value> = (versions.iter().enumerate())
            .map(|(at, (holder, cause, taken, installed))| {
                let installed = installed.map(when).unwrap_or_default();
                json!({ "version": at + 1, "holder": holder, "cause": cause, "at": when(*taken),
                    "installed_at": installed })
            })
            .collect();
        let actions: Vec<Value> = (actions.iter().enumerate())
            .map(|(at, (kind, version, outcome, found))| {
                let brought = match (*kind, *outcome) {
                    (_, "open" | "unknown") => None,
                    ("verify", _) => Some("read.md"),
                    _ => Some("evidence.md"),
                };
                json!({ "number": at + 1, "kind": kind, "version": version, "outcome": outcome,
                    "found": found, "evidence": brought })
            })
            .collect();
        let open: Vec<Value> = (open.iter())
            .map(|(kind, name)| match *kind {
                "timer" => json!({ "kind": "timer", "deadline": "duty" }),
                _ => json!({ "kind": kind, "name": name }),
            })
            .collect();
        let text = r#"{"duty_deadline_seconds": 20, "deadline_seconds": 120}"#;
        json!({ "request": { "text": text }, "accepted_at": when(0), "state": state,
            "holder": versions.last().map(|v| v["holder"].clone()),
            "authority_version": versions.len(), "versions": versions, "successor": "lin",
            "open": open, "actions": actions })
    }

    fn passed() -> Acted {
        Acted::Completed(PathBuf::from("evidence.md"))
    }

    fn transfer() -> Event {
        Event::Transfer {
            to: "kai".to_owned(),
            expect: 1,
        }
    }

    fn held() -> Value {
        let open = [("timer", None), ("lay", ADA)];
        out("held", &[(ADA, "accepted", 0, None)], &[], &open)
    }

    fn applying() -> Value {
        let open = [("timer", None), ("apply", None)];
        out(
            "held",
            &[(ADA, "accepted", 0, None)],
            &[("apply", 1, "open", None)],
            &open,
        )
    }

    fn moving(holder: Option<&'static str>, cause: &'static str, taken: u64) -> Value {
        let versions = [(ADA, "accepted", 0, None), (holder, cause, taken, None)];
        out(
            "moving",
            &versions,
            &[("install", 2, "open", None)],
            &[("install", None)],
        )
    }

    /// The close of the application of `applying` at the request's deadline, 120 seconds: its
    /// install ended as `install` and its return stands at `returned` where given, and `then`
    /// is the close's read behind it, as (outcome, found), where given.
    fn closing(install: &str, returned: Option<u64>, then: Option<(&str, Option<&str>)>) -> Value {
        let versions = [(ADA, "accepted", 0, None), (None, "close", 120, returned)];
        let mut actions = vec![("apply", 1, "unknown", None), ("install", 2, install, None)];
        let mut open = vec![("install", None)];
        if let Some((outcome, found)) = then {
            actions.push(("verify", 2, outcome, found));
            open = vec![("verify", None)];
        }
        let state = if then.is_some_and(|(outcome, _)| outcome != "open") {
            "closed"
        } else {
            "closing"
        };
        if state == "closed" {
            open = vec![("reply", None)];
        }
        out(state, &versions, &actions, &open)
    }

    fn judge(
        model: &mut Model,
        before: &Value,
        (event, t): (Event, u64),
        after: &Value,
    ) -> Result<(), String> {
        model.step((before, None), (&event, at(t)), after)
    }

    /// The duty that `transfer` moved to `kai` at 5 seconds, held behind its install's return
    /// at 6.
    fn returned() -> Value {
        out(
            "held",
            &[(ADA, "accepted", 0, None), (KAI, "transfer", 5, Some(6))],
            &[("install", 2, "completed", None)],
            &[("lay", KAI)],
        )
    }

    #[test]
    fn an_allowed_step_of_each_kind_is_taken_and_counted() {
        let mut laid = held();
        laid["instructions"] = json!([{ "to": "ada", "version": 1, "at": when(3) }]);
        laid["open"] = json!([{ "kind": "timer" }, { "kind": "answer", "name": "ada" }]);
        let lay = Event::Laid {
            name: "ada".to_owned(),
            version: 1,
            ok: true,
        };
        let installed = |number| Event::Installed {
            number,
            ended: passed(),
        };
        let read = Reading {
            evidence: PathBuf::from("read.md"),
            revision: None,
            found: Some("present".to_owned()),
        };
        let read = Event::Verified {
            number: 3,
            ended: Read::Passed(read),
        };
        let mut model = Model::default();
        let steps = [
            (held(), (lay, 3), laid),
            (held(), (transfer(), 5), moving(KAI, "transfer", 5)),
            (moving(KAI, "transfer", 5), (installed(1), 6), returned()),
            (
                held(),
                (Event::Due(Deadline::Duty), 20),
                moving(LIN, "deadline", 20),
            ),
            (
                applying(),
                (Event::Due(Deadline::Request), 120),
                closing("open", None, None),
            ),
            (
                closing("open", None, None),
                (installed(2), 121),
                closing("completed", Some(121), Some(("open", None))),
            ),
            (
                closing("completed", Some(121), Some(("open", None))),
                (read, 122),
                closing("completed", Some(121), Some(("completed", Some("present")))),
            ),
        ];
        for (before, step, after) in steps {
            judge(&mut model, &before, step, &after).unwrap_or_else(|broken| panic!("{broken}"));
        }
        model.counted().unwrap_or_else(|zero| panic!("{zero}"));
        // A laying that stands, in the task that fixed the result at the request's deadline,
        // is listed: the walk hands the model the moment of the fix beside the read-out.
        let failed = out(
            "closed",
            &[(ADA, "accepted", 0, None)],
            &[],
            &[("reply", None)],
        );
        let mut listed = failed.clone();
        listed["instructions"] = json!([{ "to": "ada", "version": 1, "at": when(120) }]);
        let lay = Event::Laid {
            name: "ada".to_owned(),
            version: 1,
            ok: true,
        };
        let fixed = Some(at(120));
        let step = model.step((&failed, fixed), (&lay, at(120)), &listed);
        step.unwrap_or_else(|broken| panic!("{broken}"));
    }

    /// A step the model refuses: its label, the read-out ahead of it with the moment its result
    /// was fixed where the walk would hand one, the event with the moment of its task, the
    /// read-out behind it, and the statement and the reason that refuse it.
    type Refused = (
        &'static str,
        (Value, Option<SystemTime>),
        (Event, SystemTime),
        Value,
        (&'static str, &'static str),
    );

    /// The refused step `label`, of `event` in a task `seconds` behind the acceptance, with no
    /// moment of a fix.
    fn refused(
        label: &'static str,
        before: Value,
        (event, seconds): (Event, u64),
        after: Value,
        by: (&'static str, &'static str),
    ) -> Refused {
        (label, (before, None), (event, at(seconds)), after, by)
    }

    const S1: &str = "statement 1";
    const S2: &str = "statement 2";
    const S3: &str = "statement 3";
    const S4: &str = "statement 4";
    const S5: &str = "statement 5";
    const NO_LAYING: &str =
        "an instruction the step adds is no laying's end under a version its name held";
    const NOT_REPORTED: &str = "an entry ends other than its own end reports";
    const NOT_KEPT: &str = "an entry's end changed, or an entry left the record";
    const NOT_MOVED: &str =
        "a version rises by no transfer of the standing version, due handoff or owed close";

    fn laid_by(name: &str) -> Event {
        Event::Laid {
            name: name.to_owned(),
            version: 1,
            ok: true,
        }
    }

    fn due() -> Event {
        Event::Due(Deadline::Duty)
    }

    /// A read's end that passed and found the change present, of the entry `number`.
    fn passed_read(number: usize) -> Event {
        Event::Verified {
            number,
            ended: Read::Passed(Reading {
                evidence: PathBuf::from("read.md"),
                revision: None,
                found: Some("present".to_owned()),
            }),
        }
    }

    /// The close of `closing` with its install returned and its read open, and with that read
    /// passed and the change found.
    fn reading() -> Value {
        closing("completed", Some(121), Some(("open", None)))
    }

    fn found() -> Value {
        closing("completed", Some(121), Some(("completed", Some("present"))))
    }

    /// The duty of `applying` handed on at its deadline, its application left `unknown`.
    fn handed() -> Value {
        out(
            "moving",
            &[(ADA, "accepted", 0, None), (LIN, "deadline", 20, None)],
            &[("apply", 1, "unknown", None), ("install", 2, "open", None)],
            &[("install", None)],
        )
    }

    /// The result of `applying` fixed with no close, its application left `unknown`.
    fn replied() -> Value {
        out(
            "closed",
            &[(ADA, "accepted", 0, None)],
            &[("apply", 1, "unknown", None)],
            &[("reply", None)],
        )
    }

    /// Read-outs that fit no state of the model, each refused by the map.
    fn against_the_map() -> Vec<Refused> {
        let mut unassigned = held();
        unassigned["state"] = json!("unassigned");
        vec![refused(
            "a state outside the four",
            held(),
            (transfer(), 5),
            unassigned,
            ("the model's map", "is none of four"),
        )]
    }

    /// Steps against statement 1, what may start.
    fn against_statement_1() -> Vec<Refused> {
        let mut opens_apply = moving(KAI, "transfer", 5);
        opens_apply["open"] = json!([{ "kind": "install" }, { "kind": "apply" }]);
        let mut stranger = held();
        stranger["instructions"] = json!([{ "to": "kai", "version": 1, "at": when(3) }]);
        stranger["open"] = json!([]);
        let mut again = returned();
        again["instructions"] = json!([{ "to": "ada", "version": 1, "at": when(9) }]);
        let mut late_laid = replied();
        late_laid["instructions"] = json!([{ "to": "ada", "version": 1, "at": when(130) }]);
        let names = "open names an activity its state does not let start, or under another version";
        vec![
            refused(
                "open names an application while a duty moves",
                held(),
                (transfer(), 5),
                opens_apply,
                (S1, names),
            ),
            refused(
                "the owner's laying listed to another name",
                held(),
                (laid_by("kai"), 3),
                stranger,
                (S1, NO_LAYING),
            ),
            refused(
                "a former holder's laying listed in a later task than the transfer's",
                returned(),
                (laid_by("ada"), 9),
                again,
                (S1, NO_LAYING),
            ),
            refused(
                "a laying listed to a closed duty with no moment of its fix",
                replied(),
                (laid_by("ada"), 130),
                late_laid,
                (S1, NO_LAYING),
            ),
        ]
    }

    /// Steps against statement 2, the guards.
    fn against_statement_2() -> Vec<Refused> {
        let mut unreturned = moving(KAI, "transfer", 5);
        unreturned["state"] = json!("held");
        unreturned["versions"][1]["installed_at"] = when(6);
        let mut answered = applying();
        answered["answers"] = json!([{ "name": "ada", "verdict": "counted" }]);
        let thrice = [
            (ADA, "accepted", 0, None),
            (LIN, "deadline", 20, Some(21)),
            (KAI, "transfer", 22, Some(23)),
        ];
        let installs = [
            ("install", 2, "completed", None),
            ("install", 3, "completed", None),
        ];
        let held_thrice = out("held", &thrice, &installs, &[("lay", KAI)]);
        let handed_twice = out(
            "moving",
            &[&thrice[..], &[(LIN, "deadline", 30, None)]].concat(),
            &[&installs[..], &[("install", 4, "open", None)]].concat(),
            &[("install", None)],
        );
        let early = out(
            "closing",
            &[(ADA, "accepted", 0, None), (None, "close", 5, None)],
            &[("apply", 1, "unknown", None), ("install", 2, "open", None)],
            &[("install", None)],
        );
        let leaves =
            "a duty moves, is held, or leaves closing or closed other than as D2 and the table say";
        vec![
            refused(
                "a moving duty held by another event than its install's return",
                moving(KAI, "transfer", 5),
                (due(), 6),
                unreturned,
                (S2, leaves),
            ),
            refused(
                "a handoff over a counted answer",
                answered,
                (due(), 20),
                handed(),
                (S2, NOT_MOVED),
            ),
            refused(
                "a second handoff",
                held_thrice,
                (due(), 30),
                handed_twice,
                (S2, NOT_MOVED),
            ),
            refused(
                "a close at a transfer, ahead of the request's deadline",
                applying(),
                (transfer(), 5),
                early,
                (S2, NOT_MOVED),
            ),
        ]
    }

    /// Steps against statement 3, an entry's end written once.
    fn against_statement_3() -> Vec<Refused> {
        let timed_out = Event::Installed {
            number: 1,
            ended: Acted::Unknown("it missed its heartbeat".to_owned()),
        };
        let lost_read = Event::Verified {
            number: 3,
            ended: Read::Unknown(String::new()),
        };
        let mut misfound = found();
        misfound["actions"][2]["found"] = json!("absent");
        let mut elsewhere = found();
        elsewhere["actions"][2]["evidence"] = json!("elsewhere.md");
        let install_returned = Event::Installed {
            number: 2,
            ended: passed(),
        };
        let mut install_lost = closing("unknown", None, None);
        install_lost["state"] = json!("closed");
        install_lost["open"] = json!([{ "kind": "reply" }]);
        let verifying = out(
            "held",
            &[(ADA, "accepted", 0, None)],
            &[("apply", 1, "completed", None), ("verify", 1, "open", None)],
            &[("timer", None), ("verify", None)],
        );
        let mut dropped_end = verifying.clone();
        dropped_end["state"] = json!("closed");
        dropped_end["actions"][1]["outcome"] = json!("unknown");
        dropped_end["open"] = json!([{ "kind": "reply" }]);
        let mut rewritten = found();
        rewritten["actions"][2]["found"] = json!("absent");
        let mut dropped = returned();
        dropped["state"] = json!("moving");
        dropped["versions"][1]["installed_at"] = Value::Null;
        dropped["open"] = json!([]);
        let mut late = handed();
        late["actions"][0]["outcome"] = json!("completed");
        let applied = Event::Applied {
            number: 1,
            ended: passed(),
        };
        vec![
            refused(
                "a timed-out install recorded completed",
                moving(KAI, "transfer", 5),
                (timed_out, 6),
                returned(),
                (S3, NOT_REPORTED),
            ),
            refused(
                "a read of no report recorded completed and present",
                reading(),
                (lost_read, 122),
                found(),
                (S3, NOT_REPORTED),
            ),
            refused(
                "a read's finding rewritten at its end",
                reading(),
                (passed_read(3), 122),
                misfound,
                (S3, "a read's finding is not the one its own end reports"),
            ),
            refused(
                "a read's evidence rewritten at its end",
                reading(),
                (passed_read(3), 122),
                elsewhere,
                (S3, "an entry's evidence is not what its own end brought"),
            ),
            refused(
                "a close's install reported returned and recorded unknown",
                closing("open", None, None),
                (install_returned, 121),
                install_lost,
                (S3, NOT_REPORTED),
            ),
            refused(
                "a read reported passed and recorded unknown at a fix ahead of the deadline",
                verifying,
                (passed_read(2), 50),
                dropped_end,
                (S3, NOT_REPORTED),
            ),
            refused(
                "an ended read's finding changed in a later step",
                found(),
                (Event::Replied { ok: true }, 123),
                rewritten,
                (S3, NOT_KEPT),
            ),
            refused(
                "a duty moved by dropping a returned install's mark",
                returned(),
                (due(), 7),
                dropped,
                (S3, "an install returned, and its version states no return"),
            ),
            refused(
                "a late completion over an unknown end",
                handed(),
                (applied, 21),
                late,
                (S3, NOT_KEPT),
            ),
            refused(
                "an install ended by the duty's timer",
                moving(KAI, "transfer", 5),
                (due(), 6),
                returned(),
                (
                    S3,
                    "an entry ends by another event than its own end, a move or the fix",
                ),
            ),
        ]
    }

    /// Steps against statement 4, the close's order.
    fn against_statement_4() -> Vec<Refused> {
        let mut misread = found();
        misread["result"] = json!({ "outcome": "failed", "effect": "unread" });
        let fixed_at_once = out(
            "closed",
            &[(ADA, "accepted", 0, None), (None, "close", 120, None)],
            &[
                ("apply", 1, "unknown", None),
                ("install", 2, "unknown", None),
            ],
            &[("reply", None)],
        );
        vec![
            refused(
                "a close's result that states another effect than its read found",
                reading(),
                (passed_read(3), 122),
                misread,
                (
                    S4,
                    "the close's result states another effect than its install and read give",
                ),
            ),
            refused(
                "a result fixed with no close over an application of unknown end",
                applying(),
                (Event::Due(Deadline::Request), 120),
                replied(),
                (
                    S4,
                    "a result is fixed over an application that may still write, with no close",
                ),
            ),
            refused(
                "a close that fixes its result with no install returned or ended",
                applying(),
                (Event::Due(Deadline::Request), 120),
                fixed_at_once,
                (
                    S4,
                    "a close fixes its result in the step that takes its version",
                ),
            ),
        ]
    }

    /// Steps against statement 5, the record's half of T2.
    fn against_statement_5() -> Vec<Refused> {
        let mut reads = moving(KAI, "transfer", 5);
        reads["actions"] = json!([{ "number": 1, "kind": "install", "version": 2, "outcome": "open" },
            { "number": 2, "kind": "verify", "version": 2, "outcome": "open" }]);
        let mut laid = moving(KAI, "transfer", 5);
        laid["instructions"] = json!([{ "to": "kai", "version": 2, "at": when(5) }]);
        vec![
            refused(
                "a transfer that starts a read beside the install",
                held(),
                (transfer(), 5),
                reads,
                (
                    S5,
                    "an action other than the install starts while the version waits for it",
                ),
            ),
            refused(
                "a transfer that lays the successor's instruction in its own step",
                held(),
                (transfer(), 5),
                laid,
                (
                    S5,
                    "an instruction is laid under a version that waits for its install",
                ),
            ),
        ]
    }

    /// A step against each statement, each as the broken function of its statement leaves it,
    /// is refused by that statement and for the reason its row names; a read-out that fits no
    /// state is refused by the map. A row that passes, or that another check refuses, fails
    /// with its label.
    #[test]
    fn a_step_against_each_statement_is_refused_by_its_name() {
        let rows = [
            against_the_map(),
            against_statement_1(),
            against_statement_2(),
            against_statement_3(),
            against_statement_4(),
            against_statement_5(),
        ]
        .concat();
        for (label, (before, fixed), (event, t), after, (name, why)) in rows {
            let judged = Model::default().step((&before, fixed), (&event, t), &after);
            let broken = judged.expect_err(label);
            assert!(
                broken.contains(name) && broken.ends_with(why),
                "{label}: refused as \"{broken}\", not by {name}: {why}"
            );
        }
    }

    /// A walk with no explicit transfer, here its one handoff, fails by its count of transfers,
    /// though the handoff reaches `moving`.
    #[test]
    fn a_count_of_0_fails_by_its_name() {
        let mut model = Model::default();
        judge(
            &mut model,
            &held(),
            (Event::Due(Deadline::Duty), 20),
            &moving(LIN, "deadline", 20),
        )
        .expect("the handoff");
        let zero = model.counted().expect_err("a count of 0");
        assert!(zero.contains("a move by an explicit transfer"), "{zero}");
        assert!(!zero.contains("moving"), "{zero}");
    }
}
