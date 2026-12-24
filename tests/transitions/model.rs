//! The model of the two transitions (docs/VERIFICATION.md, "The two transitions", which states
//! the map, the five statements, the assumptions and the bounds): the transfer of authority and
//! the boundary between an effect and its acknowledgement, written from the duty contract's
//! table "The two transitions for M5", its D1, D2, D4, D5, D6 and D7 and its catalog, whose
//! sentences each
//! statement quotes, and from no function of the runtime: it calls neither of the two functions.
//! It reads a record by its read-out alone and an event by its kind and what it names (a
//! transfer's name and expected version, whether a laying stood, and how an install, an
//! application or a read ended, with what that end brought), and judges
//! one step: the read-outs ahead of a delivery and behind it, with the event and the moment of
//! its task. It counts the four states and the five kinds of step, and [`Model::counted`] fails
//! by name where a count is 0.
//!
//! The model holds a duty that a request started. A duty that a resume took up from a record is
//! outside it: its statements are not written for the resume's own version, for a cancel request in
//! the task that returns the install a resume took, or for an end with no result while the resume
//! is not admitted.
//!
//! A read settles an action of open or unknown end where it stands behind it and found the
//! change present, or, for an application, found it absent behind a returned install of a later
//! version (the contract's outcome: "Once the target holds that version, a former holder's
//! action changes nothing there").

use std::time::{Duration, SystemTime};

use factory_runtime::update::record::{Acted, Event, Laying, Read};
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

    /// Whether an action of open or unknown end under a version up to `last` stands with no
    /// read behind it that settled it: where `writes` holds, an application, which a read of the
    /// change present or, behind a fence, absent settles; else an action of any kind, which a read
    /// of the change present alone settles (the close's guard,
    /// docs/decisions/47-two-transitions.md).
    fn unsettled(&self, last: u64, writes: bool) -> bool {
        (self.actions().iter().enumerate()).any(|(at, action)| {
            matches!(action["outcome"].as_str(), Some("open" | "unknown"))
                && action["version"].as_u64() <= Some(last)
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
/// it brought; an end other than `unknown` comes by the event of that entry's end, with the
/// evidence and, on a read, the finding and the revision (D1, D7) that end reports, and an entry
/// becomes `unknown` by its own end, by a version the step takes or by the fix ("left open at a
/// transfer or a close"); an install's return stands on its version; behind a refused
/// application no action starts under
/// its version. A cancel request in the task of a move takes out the installs that the
/// move opened, which no driver started (issue 185).
fn ends_once(b: &Duty, (event, t): (&Event, SystemTime), a: &Duty) -> Result<(), &'static str> {
    let (mut was, now) = (b.actions(), a.actions());
    let opened = |e: &Value| e["kind"] == "install" && e["started_at"] == rfc3339(t);
    while *event == Event::Cancelled && now.len() < was.len() && was.last().is_some_and(opened) {
        was = &was[..was.len() - 1];
    }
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
        // An end of an entry that its own task opened is passed over, and that entry stays open.
        if own && at < was.len() && e["outcome"] == "open" {
            return Err("an entry stays open behind its own end");
        }
        // D2 reads a task's deadlines and its moves ahead of its ends: an own end is left
        // `unknown` behind a move the step takes, or in a task at or behind the request's
        // deadline that takes the close or fixes the result of a duty that was not closing.
        // A close that the end itself causes ahead of that deadline comes behind its report.
        let moved = (a.added(b, "versions").iter()).any(|v| v["cause"] != "close");
        let closed = fixed || !a.added(b, "versions").is_empty();
        let by_deadline = closed && b.state != State::Closing && b.due(t, b.deadlines.1);
        let late = moved || by_deadline;
        let told = e["outcome"].as_str() == report(event) || late && e["outcome"] == "unknown";
        if opened && e["outcome"] != "open" && own && !told {
            return Err("an entry ends other than its own end reports");
        }
        if e["kind"] == "verify" && e["outcome"] == "unknown" && !e["found"].is_null() {
            return Err("a read of unknown end states a finding");
        }
        // An end no report came for brought nothing, whichever step left it so.
        let brought = !e["evidence"].is_null() || !e["revision"].is_null();
        if e["outcome"] == "unknown" && brought {
            return Err("an entry of unknown end holds evidence or a revision");
        }
        if opened && own && e["outcome"] != "open" {
            let path = |p: &std::path::PathBuf| Value::from(p.to_string_lossy().into_owned());
            let brought = match event {
                _ if e["outcome"] == "unknown" => Value::Null,
                Event::Installed { ended, .. } | Event::Applied { ended, .. } => match ended {
                    Acted::Completed(p) | Acted::Refused(Some(p)) | Acted::Failed(Some(p)) => {
                        path(p)
                    }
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
            // D1 and D7: "on a verify entry the revision", which "comes from the verifier":
            // the one its end's evidence states, and none where it states none, the end is
            // `unknown`, or the entry is no read.
            let revision = match event {
                _ if e["outcome"] == "unknown" => None,
                Event::Verified {
                    ended: Read::Passed(r) | Read::Failed(Some(r)),
                    ..
                } => r.revision.as_deref(),
                _ => None,
            };
            if e["revision"] != Value::from(revision) {
                return Err("an entry's revision is not the one its own end reports");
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
/// read-out names the duty's timer, or by a close that is owed, once, at the request's deadline,
/// at a cancel request, which is taken as that deadline, or at an end that can leave the duty
/// unsettled; `moving` becomes `held` by its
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
        let rises = |to: &u64| version["version"] == *to && version["at"] == rfc3339(t);
        let Some(next) = standing.checked_add(1).filter(rises) else {
            return Err("a version does not rise by one, in the step's task");
        };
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
                    Event::Laid { ended, .. } => matches!(ended, Laying::Failed(_)),
                    Event::Installed { ended, .. } | Event::Applied { ended, .. } => !passed(ended),
                    Event::Verified { .. } | Event::Cancelled => true,
                    _ => false,
                };
                let owed = (b.due(t, b.deadlines.1) || ends) && !taken("close");
                to.is_none() && at + 1 == added.len() && owed && a.unsettled(standing, false)
            }
            _ => false,
        };
        if !moved {
            return Err(
                "a version rises by no transfer of the standing version, due handoff or owed close",
            );
        }
        (standing, holder) = (next, to);
    }
    let returned = ending(event).is_some_and(|(kind, number)| {
        a.action(number).is_some_and(|install| {
            kind == "install"
                && install["version"] == b.version
                && install["outcome"] == "completed"
                && a.entry(b.version)["installed_at"] == rfc3339(t)
        })
    });
    let illegal = match (b.state, a.state) {
        (State::Moving, State::Held) => !(added.is_empty() && returned),
        (State::Closing, State::Closing | State::Closed) => false,
        (State::Closing, _) => true,
        (State::Closed, later) => later != State::Closed,
        _ => false,
    };
    // A mark that the step sets is the return of the install of the version that stood ahead of it,
    // on that version.
    let marked = |(at, n): (usize, &Value)| {
        let own = returned && n["version"] == b.version;
        let set = |w: &Value| w["installed_at"].is_null() && !own;
        !n["installed_at"].is_null() && was.get(at).is_none_or(set)
    };
    if !illegal && now.iter().enumerate().any(marked) {
        return Err("a version is marked by another step than its own install's return");
    }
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
/// the step is that laying's end, which `open` named ahead of the step, as where the step
/// itself fixes the result, or which a step of its
/// task stopped naming by taking the next version or counting its holder's answer; to a duty
/// closed ahead of the step, in the task that fixed its result alone, by the
/// moment of that fix, whatever else is stamped in its millisecond.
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
        // A laying ends once, and so does the resolution: no entry repeats one that stands.
        let same = |e: &Value| e["to"] == *to && e["version"] == instruction["version"];
        if list(b.out, "instructions").iter().any(same) {
            return Err("an instruction the step adds repeats a laying's end that stands");
        }
        // A resolution that found no holder leaves an entry of version 1 with no holder and no
        // file, by its own end, where no name holds the duty (issue 154).
        if to.is_null() {
            let resolved = matches!(event, Event::Resolved(Err(_))) && b.out["holder"].is_null();
            if !(resolved && version == 1 && instruction["outcome"] == "failed") {
                return Err("an entry with no holder is no resolution's end that found none");
            }
            continue;
        }
        let ended = |laid: bool| {
            matches!(event, Event::Laid { name, version: v, ended }
                if to == name.as_str() && *v == version && (*ended == Laying::Laid) == laid)
        };
        let named = |open: &Value| open["kind"] == "lay" && open["name"] == *to;
        // A failed entry is the laying's own end with no file laid, or the end of a laying that
        // a task stopped naming: by the deadline bounding its tries, or behind the engine's end
        // of its tries ahead of that deadline, also in that task's driver's step; the task it
        // stands in is held below (issue 154).
        let failed = instruction["outcome"] == "failed";
        let stopped = !list(a.out, "open").iter().any(named) && b.version <= version;
        let own = match failed {
            true => ended(false) || stopped,
            false => ended(true),
        };
        let in_its_task = match b.state {
            State::Closed => b.fixed == Some(t),
            _ => {
                b.version == version && list(b.out, "open").iter().any(named)
                    || (version.checked_add(1)).is_some_and(|next| a.entry(next)["at"] == now)
                    || list(a.out, "answers")
                        .iter()
                        .any(|answer| counted(answer, to))
            }
        };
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
    // A laying's entry of `open` carries a reason once the engine ended its tries, which the
    // step's own end brings or the record already shows, and the reason leaves with the laying
    // (issue 154).
    for lay in list(a.out, "open").iter().filter(|o| o["kind"] == "lay") {
        let Some(reason) = lay["reason"].as_str() else {
            continue;
        };
        let kept =
            |o: &Value| o["kind"] == "lay" && o["name"] == lay["name"] && o["reason"] == reason;
        let ended = matches!(event, Event::Laid { name, ended: Laying::Outlasted(_), .. }
            if lay["name"] == name.as_str());
        if !(ended || list(b.out, "open").iter().any(kept)) {
            return Err("a laying's reason in open stands with no end of its tries");
        }
    }
    Ok(())
}
/// Group 5, the model's own steps, on read-outs written by hand from the parent's table: an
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
            ended: Laying::Laid,
        };
        let installed = |number| Event::Installed {
            number,
            ended: passed(),
        };
        let read = Reading {
            evidence: PathBuf::from("read.md"),
            revision: Some("revision-1".to_owned()),
            found: Some("present".to_owned()),
        };
        let read = Event::Verified {
            number: 3,
            ended: Read::Passed(read),
        };
        let found = closing("completed", Some(121), Some(("completed", Some("present"))));
        let found = put(found, "/actions/2/revision", json!("revision-1"));
        let applied = || Event::Applied {
            number: 1,
            ended: passed(),
        };
        let verifying = out(
            "held",
            &[(ADA, "accepted", 0, None)],
            &[("apply", 1, "completed", None), ("verify", 1, "open", None)],
            &[("timer", None), ("verify", None)],
        );
        let left = put(verifying.clone(), "/actions/1/outcome", json!("unknown"));
        let left = put(left, "/state", json!("closed"));
        let to_ada = |expect| Event::Transfer {
            to: "ada".to_owned(),
            expect,
        };
        let superseded = |then: &[Version]| {
            out(
                "moving",
                &[&[(ADA, "accepted", 0, None)], then].concat(),
                &[
                    ("install", 2, "unknown", None),
                    ("install", 3, "open", None),
                ],
                &[("install", None)],
            )
        };
        let answers = json!([
            { "name": "ada", "verdict": "counted", "version": 1, "at": when(3) },
            { "name": "ada", "verdict": "counted", "at": when(4) },
            { "name": "kai", "verdict": "refused", "at": when(7) },
        ]);
        let timer = json!({ "kind": "timer", "deadline": "duty" });
        let resumed = put(moving(KAI, "resume", 5), "/open/1", timer.clone());
        let marked = put(resumed["versions"][1].clone(), "/installed_at", when(20));
        let answered = put(put(returned(), "/open/1", timer), "/answers", answers);
        let handed_on = out(
            "moving",
            &[
                (ADA, "accepted", 0, None),
                (KAI, "transfer", 5, Some(6)),
                (LIN, "deadline", 20, None),
            ],
            &[
                ("install", 2, "completed", None),
                ("install", 3, "open", None),
            ],
            &[("install", None)],
        );
        let mut model = Model::default();
        // Each step with the counts it raises, its state behind it first.
        let steps = [
            (held(), (lay, 3), laid, &["held"][..]),
            (
                held(),
                (transfer(), 5),
                moving(KAI, "transfer", 5),
                &["moving", "a move by an explicit transfer"],
            ),
            (
                moving(KAI, "transfer", 5),
                (installed(1), 6),
                returned(),
                &["held", "the install's return"],
            ),
            (
                held(),
                (Event::Due(Deadline::Duty), 20),
                moving(LIN, "deadline", 20),
                &["moving", "a move by the deadline's handoff"],
            ),
            (
                applying(),
                (Event::Due(Deadline::Request), 120),
                closing("open", None, None),
                &["closing", "a close"],
            ),
            (
                closing("open", None, None),
                (installed(2), 121),
                closing("completed", Some(121), Some(("open", None))),
                &["closing"],
            ),
            (
                closing("completed", Some(121), Some(("open", None))),
                (read, 122),
                found,
                &["closed", "a fixed result"],
            ),
            // An entry's own end that its task read behind a move or the request's deadline
            // is left `unknown`, whatever it reports: behind the handoff, behind the close
            // taken at the request's deadline, and behind a fix there.
            (
                applying(),
                (applied(), 20),
                handed(),
                &["moving", "a move by the deadline's handoff"],
            ),
            (
                applying(),
                (applied(), 120),
                closing("open", None, None),
                &["closing", "a close"],
            ),
            (
                verifying.clone(),
                (passed_read(2), 120),
                put(left, "/open", json!([{ "kind": "reply" }])),
                &["closed", "a fixed result"],
            ),
            // Statement 5's second half: a further transfer supersedes a version that waits
            // for its install, and the next version's install starts; and a task at the duty's
            // deadline that hands the duty on and then takes a transfer of that version adds
            // the superseded version's install, ended, beside the next one's.
            (
                moving(KAI, "transfer", 5),
                (to_ada(2), 6),
                superseded(&[(KAI, "transfer", 5, None), (ADA, "transfer", 6, None)]),
                &["moving", "a move by an explicit transfer"],
            ),
            (
                held(),
                (to_ada(2), 20),
                superseded(&[(LIN, "deadline", 20, None), (ADA, "transfer", 20, None)]),
                &[
                    "moving",
                    "a move by the deadline's handoff",
                    "a move by an explicit transfer",
                ],
            ),
            // The handoff over answers that did not count under the standing version (D3): one
            // counted under a former version it names, one counted with no version in a name
            // that first held a former one, and one refused under the standing version.
            (
                answered.clone(),
                (Event::Due(Deadline::Duty), 20),
                put(handed_on.clone(), "/answers", answered["answers"].clone()),
                &["moving", "a move by the deadline's handoff"],
            ),
            // The handoff that opens the entry 1 passes over an end of that number.
            (
                held(),
                (installed(1), 20),
                moving(LIN, "deadline", 20),
                &["moving", "a move by the deadline's handoff"],
            ),
            // The duty's deadline waits for the install that a resume took, whose return marks its
            // version ahead of the handoff in one task.
            (
                resumed,
                (installed(1), 20),
                put(handed_on, "/versions/1", marked),
                &["moving", "a move by the deadline's handoff"],
            ),
        ];
        for (before, step, after, raises) in steps {
            let mut expected = model.counts;
            for name in raises {
                let at = COUNTED.iter().position(|counted| counted == name);
                expected[at.expect("a count's name")] += 1;
            }
            judge(&mut model, &before, step, &after).unwrap_or_else(|broken| panic!("{broken}"));
            assert_eq!(model.counts, expected, "the step raises {raises:?} alone");
        }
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
            ended: Laying::Laid,
        };
        let fixed = Some(at(120));
        let step = model.step((&failed, fixed), (&lay, at(120)), &listed);
        step.unwrap_or_else(|broken| panic!("{broken}"));
        // The fifteen steps and this one: each state and each kind of step, counted by hand.
        let counted = "held: 2, moving: 8, closing: 3, closed: 3, \
            a move by an explicit transfer: 3, a move by the deadline's handoff: 6, \
            the install's return: 1, a close: 2, a fixed result: 2";
        assert_eq!(model.counted(), Ok(counted.to_owned()));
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
    const TWICE: &str = "an instruction the step adds repeats a laying's end that stands";
    const NO_RESOLUTION: &str = "an entry with no holder is no resolution's end that found none";
    const NO_TRIES: &str = "a laying's reason in open stands with no end of its tries";
    const NOT_REPORTED: &str = "an entry ends other than its own end reports";
    const NOT_KEPT: &str = "an entry's end changed, or an entry left the record";
    const STAYS_OPEN: &str = "an entry stays open behind its own end";
    const NOT_MOVED: &str =
        "a version rises by no transfer of the standing version, due handoff or owed close";

    fn laid_by(name: &str) -> Event {
        Event::Laid {
            name: name.to_owned(),
            version: 1,
            ended: Laying::Laid,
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

    /// The read-out `out` with `value` at `pointer`, a path of field names and indices.
    fn put(mut out: Value, pointer: &str, value: Value) -> Value {
        let mut at = &mut out;
        for part in pointer.split('/').skip(1) {
            at = match part.parse::<usize>() {
                Ok(index) => {
                    let entries = at.as_array_mut().expect("a list");
                    if index == entries.len() {
                        entries.push(Value::Null);
                    }
                    &mut entries[index]
                }
                Err(_) => &mut at[part],
            };
        }
        *at = value;
        out
    }

    /// The read-out `out` of a duty under its first version, with the last number in its place.
    fn at_the_last_number(out: Value) -> Value {
        let out = put(out, "/versions/0/version", json!(u64::MAX));
        let out = put(out, "/versions/0/installed_at", when(0));
        put(out, "/authority_version", json!(u64::MAX))
    }

    /// Read-outs that fit no state of the model, each refused by the map.
    fn against_the_map() -> Vec<Refused> {
        let fits = |label, after, why| {
            refused(
                label,
                held(),
                (transfer(), 5),
                after,
                ("the model's map", why),
            )
        };
        let no_fit = "does not fit the version or holder";
        let lacks = "no acceptance or no deadlines";
        let text = |text: &str| put(held(), "/request/text", json!(text));
        let closes = |holder| {
            let versions = [(ADA, "accepted", 0, None), (holder, "close", 5, None)];
            out("closing", &versions, &[], &[])
        };
        vec![
            fits(
                "a state outside the four",
                put(held(), "/state", json!("unassigned")),
                "is none of four",
            ),
            fits(
                "no acceptance",
                put(held(), "/accepted_at", Value::Null),
                lacks,
            ),
            fits(
                "no deadline of the duty",
                text(r#"{"deadline_seconds": 120}"#),
                lacks,
            ),
            fits(
                "no deadline of the request",
                text(r#"{"duty_deadline_seconds": 20}"#),
                lacks,
            ),
            fits(
                "a version behind the one that stands",
                put(held(), "/authority_version", json!(2)),
                no_fit,
            ),
            fits(
                "a version that stands other than the last one",
                put(returned(), "/authority_version", json!(1)),
                no_fit,
            ),
            fits(
                "held with its version's install not returned",
                put(moving(KAI, "transfer", 5), "/state", json!("held")),
                no_fit,
            ),
            fits(
                "held by another name than its version's",
                put(held(), "/holder", json!("kai")),
                no_fit,
            ),
            fits(
                "held by nobody",
                out("held", &[(None, "accepted", 0, None)], &[], &[]),
                no_fit,
            ),
            fits(
                "moving with its version's install returned",
                put(returned(), "/state", json!("moving")),
                no_fit,
            ),
            fits("closing with a holder", closes(KAI), no_fit),
            fits(
                "closing under a version of another cause",
                put(closes(None), "/versions/1/cause", json!("transfer")),
                no_fit,
            ),
        ]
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
        let mut rows = vec![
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
                late_laid.clone(),
                (S1, NO_LAYING),
            ),
            (
                "a laying listed to a closed duty in a later task than the one that fixed it",
                (replied(), Some(at(120))),
                (laid_by("ada"), at(130)),
                late_laid,
                (S1, NO_LAYING),
            ),
        ];
        // A closed duty whose result a task fixed one nanosecond behind 50 seconds, and a
        // laying's end one nanosecond behind that task, in the same written millisecond.
        let nanos = |nanos| at(50) + Duration::from_nanos(nanos);
        let moved = out(
            "closed",
            &[(ADA, "accepted", 0, None), (KAI, "transfer", 50, None)],
            &[("install", 2, "unknown", None)],
            &[("reply", None)],
        );
        let counted = json!([{ "name": "ada", "verdict": "counted", "at": when(50) }]);
        let answered = put(replied(), "/answers", counted);
        let listed = json!([{ "to": "ada", "version": 1, "at": when(50) }]);
        let shares = |label, closed: Value| {
            let after = put(closed.clone(), "/instructions", listed.clone());
            let step = (laid_by("ada"), nanos(2));
            (
                label,
                (closed, Some(nanos(1))),
                step,
                after,
                (S1, NO_LAYING),
            )
        };
        rows.extend([
            shares(
                "a laying listed to a closed duty in another task of a version's millisecond",
                moved,
            ),
            shares(
                "a laying listed to a closed duty in another task of an answer's millisecond",
                answered,
            ),
        ]);
        // What `open` names: each row a read-out that no step changes, judged at the timer.
        let opens = |label, out: Value| refused(label, out.clone(), (due(), 7), out, (S1, names));
        let both = json!([{ "kind": "install" }, { "kind": "apply" }]);
        let waits = moving(KAI, "transfer", 5);
        let applies = json!({ "number": 2, "kind": "apply", "version": 2, "outcome": "open" });
        let former = json!({ "number": 2, "kind": "apply", "version": 1, "outcome": "open" });
        let kai_applies = json!([{ "kind": "lay", "name": "kai" }, { "kind": "apply" }]);
        let installs = json!([{ "kind": "lay", "name": "kai" }, { "kind": "install" }]);
        let replies = json!([{ "kind": "reply" }, { "kind": "lay", "name": "ada" }]);
        rows.extend([
            opens(
                "open names an application whose entry stands open under the moving version",
                put(put(waits, "/actions/1", applies), "/open", both),
            ),
            opens(
                "open names a laying to another name than the holder",
                put(held(), "/open/1/name", json!("kai")),
            ),
            opens(
                "open names the reply ahead of the result",
                put(held(), "/open/1", json!({ "kind": "reply" })),
            ),
            opens(
                "open names an application with no open entry",
                put(returned(), "/open", kai_applies.clone()),
            ),
            opens(
                "open names an application whose entry stands under a former version",
                put(put(returned(), "/actions/1", former), "/open", kai_applies),
            ),
            opens(
                "open names an install while the duty is held",
                put(
                    put(returned(), "/actions/0/outcome", json!("open")),
                    "/open",
                    installs,
                ),
            ),
            opens(
                "open names a laying behind the result",
                put(replied(), "/open", replies),
            ),
        ]);
        rows.extend(actions_against_statement_1());
        rows.extend(layings_against_statement_1());
        rows.extend(failed_entries_against_statement_1());
        rows
    }

    /// Actions a step adds against statement 1: of a kind its state does not let start, or
    /// under another version than the record's.
    fn actions_against_statement_1() -> Vec<Refused> {
        let adds = |label, action: Value| {
            let after = put(returned(), "/actions/1", action);
            let no_kind = "an action the step adds is of a kind its state does not let start";
            refused(label, returned(), (due(), 7), after, (S1, no_kind))
        };
        vec![
            adds(
                "an install started while its version is held",
                json!({ "number": 2, "kind": "install", "version": 2, "outcome": "open" }),
            ),
            adds(
                "an application started under a former version",
                json!({ "number": 2, "kind": "apply", "version": 1, "outcome": "open" }),
            ),
        ]
    }

    /// Instructions a step adds against statement 1: each no end of a laying that started
    /// while its version was held, in its task.
    fn layings_against_statement_1() -> Vec<Refused> {
        let listed = |to: &str, version: u64, seconds: u64| json!([{ "to": to, "version": version, "at": when(seconds) }]);
        let lists = |label, before: Value, step: (Event, u64), mut after: Value, to: Value| {
            after["instructions"] = to;
            refused(label, before, step, after, (S1, NO_LAYING))
        };
        let lay = |name: &str, version, ok: bool| Event::Laid {
            name: name.to_owned(),
            version,
            ended: match ok {
                true => Laying::Laid,
                false => Laying::Failed("refused".to_owned()),
            },
        };
        let answered = put(
            held(),
            "/open/1",
            json!({ "kind": "answer", "name": "ada" }),
        );
        let answer = |name: &str, verdict: &str, seconds| {
            let answers = json!([{ "name": name, "verdict": verdict, "at": when(seconds) }]);
            put(applying(), "/answers", answers)
        };
        let own = out(
            "held",
            &[(ADA, "accepted", 0, None), (ADA, "transfer", 5, Some(6))],
            &[("install", 2, "completed", None)],
            &[("lay", ADA)],
        );
        let timed = put(
            moving(KAI, "transfer", 5),
            "/open/1",
            json!({ "kind": "timer", "deadline": "duty" }),
        );
        let handed = out(
            "moving",
            &[
                (ADA, "accepted", 0, None),
                (KAI, "transfer", 5, None),
                (LIN, "deadline", 20, None),
            ],
            &[
                ("install", 2, "unknown", None),
                ("install", 3, "open", None),
            ],
            &[("install", None)],
        );
        let named_kai = put(held(), "/open/1/name", json!("kai"));
        let lost = put(
            moving(KAI, "transfer", 5),
            "/actions/0/outcome",
            json!("unknown"),
        );
        let lost = put(lost, "/state", json!("closed"));
        vec![
            lists(
                "a former holder's laying listed by a later step that fixes the result",
                moving(KAI, "transfer", 5),
                (lay("ada", 1, true), 120),
                put(lost, "/open", json!([{ "kind": "reply" }])),
                listed("ada", 1, 120),
            ),
            lists(
                "a laying listed to a name that never held its version",
                named_kai,
                (lay("kai", 1, true), 3),
                answered.clone(),
                listed("kai", 1, 3),
            ),
            lists(
                "the owner's instruction listed by a transfer's own step",
                held(),
                (transfer(), 5),
                moving(KAI, "transfer", 5),
                listed("ada", 1, 5),
            ),
            lists(
                "a laying that failed, listed",
                held(),
                (lay("ada", 1, false), 3),
                answered.clone(),
                listed("ada", 1, 3),
            ),
            lists(
                "a laying under the last number that open does not name",
                at_the_last_number(answered.clone()),
                (lay("ada", u64::MAX, true), 3),
                at_the_last_number(answered.clone()),
                listed("ada", u64::MAX, 3),
            ),
            lists(
                "another name's laying listed to the owner",
                held(),
                (lay("kai", 1, true), 3),
                answered.clone(),
                listed("ada", 1, 3),
            ),
            lists(
                "a laying under another version than the one listed",
                held(),
                (lay("ada", 2, true), 3),
                answered.clone(),
                listed("ada", 1, 3),
            ),
            lists(
                "a laying listed at another moment than its task's",
                held(),
                (lay("ada", 1, true), 3),
                answered.clone(),
                listed("ada", 1, 4),
            ),
            lists(
                "a laying under a superseded version whose install never returned",
                timed,
                (lay("kai", 2, true), 20),
                handed,
                listed("kai", 2, 20),
            ),
            lists(
                "a laying's end with no laying open",
                answered.clone(),
                (lay("ada", 1, true), 4),
                answered,
                listed("ada", 1, 4),
            ),
            lists(
                "a former version's laying where open names its name under the next",
                own.clone(),
                (lay("ada", 1, true), 9),
                own,
                listed("ada", 1, 9),
            ),
            lists(
                "a laying listed in a later task than its holder's counted answer",
                answer("ada", "counted", 3),
                (lay("ada", 1, true), 4),
                answer("ada", "counted", 3),
                listed("ada", 1, 4),
            ),
            lists(
                "a laying listed in the task of another name's counted answer",
                answer("lin", "counted", 4),
                (lay("ada", 1, true), 4),
                answer("lin", "counted", 4),
                listed("ada", 1, 4),
            ),
            lists(
                "a laying listed in the task of its holder's refused answer",
                answer("ada", "refused", 4),
                (lay("ada", 1, true), 4),
                answer("ada", "refused", 4),
                listed("ada", 1, 4),
            ),
        ]
    }

    /// Steps against statement 1 for the entries of issue 154: a failed entry for a laying the
    /// record never named under a version its name held, a second entry for one laying's end,
    /// a resolution's entry beside a holder, and a laying's reason in `open` with no end of its
    /// tries.
    fn failed_entries_against_statement_1() -> Vec<Refused> {
        let failed = |to: Value, seconds: u64| {
            json!([{ "to": to, "version": 1, "at": when(seconds), "outcome": "failed",
                "reason": "refused" }])
        };
        let unlaid = |name: &str| Event::Laid {
            name: name.to_owned(),
            version: 1,
            ended: Laying::Failed("refused".to_owned()),
        };
        let listed = put(held(), "/instructions", failed("ada".into(), 3));
        let twice = put(
            listed.clone(),
            "/instructions/1",
            failed("ada".into(), 3)[0].clone(),
        );
        let unheld = put(held(), "/instructions", failed(Value::Null, 3));
        let reason = put(held(), "/open/1/reason", "refused".into());
        vec![
            refused(
                "a failed entry for a laying the record never named",
                applying(),
                (unlaid("kai"), 3),
                put(applying(), "/instructions", failed("kai".into(), 3)),
                (S1, NO_LAYING),
            ),
            refused(
                "a second entry for one laying's end",
                listed,
                (unlaid("ada"), 3),
                twice,
                (S1, TWICE),
            ),
            refused(
                "a resolution's entry beside a holder",
                held(),
                (Event::Resolved(Err("none".to_owned())), 3),
                unheld,
                (S1, NO_RESOLUTION),
            ),
            refused(
                "a laying's reason with no end of its tries",
                held(),
                (Event::Due(Deadline::Duty), 3),
                reason,
                (S1, NO_TRIES),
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
        let held_thrice = out("held", &thrice, &installs, &[("timer", None), ("lay", KAI)]);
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
        let mut rows = vec![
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
                early.clone(),
                (S2, NOT_MOVED),
            ),
        ];
        rows.extend(versions_against_statement_2());
        rows.extend(moves_against_statement_2(early));
        rows.extend(states_against_statement_2());
        rows
    }

    /// Versions against statement 2: one that changed or left the record, and one that rises
    /// by another number or at another moment than its task's.
    fn versions_against_statement_2() -> Vec<Refused> {
        let changed = "a version changed or left the record";
        let changes = |label, pointer: &str, value: Value| {
            let after = put(returned(), pointer, value);
            refused(label, returned(), (due(), 7), after, (S2, changed))
        };
        let left = out(
            "held",
            &[(ADA, "accepted", 0, None)],
            &[("install", 2, "open", None)],
            &[("timer", None)],
        );
        let third = put(moving(KAI, "transfer", 5), "/versions/1/version", json!(3));
        let third = put(third, "/authority_version", json!(3));
        let rises = "a version does not rise by one, in the step's task";
        let marks = "a version is marked by another step than its own install's return";
        let kai = put(returned(), "/actions", json!([]));
        let returns = Event::Installed {
            number: 1,
            ended: passed(),
        };
        let last = put(kai.clone(), "/versions/1/version", json!(u64::MAX));
        let last = put(last, "/authority_version", json!(u64::MAX));
        let added = json!({ "version": 0, "holder": "kai", "cause": "transfer", "at": when(7) });
        let past = put(last.clone(), "/versions/2", added);
        let past = put(past, "/authority_version", json!(0));
        vec![
            refused(
                "a transfer that marks the version it adds and opens no install",
                held(),
                (transfer(), 5),
                put(kai, "/versions/1/installed_at", when(5)),
                (S2, marks),
            ),
            refused(
                "a standing version marked by the duty's timer",
                held(),
                (due(), 5),
                put(held(), "/versions/0/installed_at", when(5)),
                (S2, marks),
            ),
            refused(
                "a former version marked at the return of the standing one's install",
                moving(KAI, "transfer", 5),
                (returns, 6),
                put(returned(), "/versions/0/installed_at", when(6)),
                (S2, marks),
            ),
            refused(
                "a version behind the last number",
                last,
                (transfer(), 7),
                put(past, "/state", json!("moving")),
                (S2, rises),
            ),
            changes(
                "a version's number changed",
                "/versions/0/version",
                json!(0),
            ),
            changes(
                "a version's holder changed",
                "/versions/0/holder",
                json!("kai"),
            ),
            changes(
                "a version's cause changed",
                "/versions/1/cause",
                json!("deadline"),
            ),
            changes("a version's moment changed", "/versions/1/at", when(4)),
            changes(
                "a returned install's mark moved",
                "/versions/1/installed_at",
                when(7),
            ),
            refused(
                "a version left the record",
                moving(KAI, "transfer", 5),
                (due(), 6),
                left,
                (S2, changed),
            ),
            refused(
                "a version that rises by two",
                held(),
                (transfer(), 5),
                put(third, "/actions/0/version", json!(3)),
                (S2, rises),
            ),
            refused(
                "a version taken at another moment than its task's",
                held(),
                (transfer(), 6),
                moving(KAI, "transfer", 5),
                (S2, rises),
            ),
        ]
    }

    /// Moves against statement 2: a transfer, a handoff or a close whose guard does not hold.
    fn moves_against_statement_2(early: Value) -> Vec<Refused> {
        let moves =
            |label, before, step, after| refused(label, before, step, after, (S2, NOT_MOVED));
        let to = |to: &str, expect| Event::Transfer {
            to: to.to_owned(),
            expect,
        };
        let request = json!({ "kind": "timer", "deadline": "request" });
        let successor = |versions: &[Version]| out("held", versions, &[], &[("timer", None)]);
        let lin = [(LIN, "accepted", 0, None), (LIN, "deadline", 20, None)];
        let closes = |holder, then: &[Version], state| {
            let close = [(ADA, "accepted", 0, None), (holder, "close", 120, None)];
            let mut actions = vec![("apply", 1, "unknown", None)];
            actions.extend((0..=then.len()).map(|at| ("install", at as u64 + 2, "unknown", None)));
            let last = actions.len() - 1;
            actions[last].2 = "open";
            out(
                state,
                &[&close[..], then].concat(),
                &actions,
                &[("install", None)],
            )
        };
        let settled = out(
            "closing",
            &[(ADA, "accepted", 0, None), (None, "close", 120, None)],
            &[("install", 2, "open", None)],
            &[("install", None)],
        );
        let again = closes(None, &[(None, "close", 121, None)], "closing");
        let again = put(again, "/actions/1/outcome", json!("failed"));
        let failed = Event::Installed {
            number: 2,
            ended: Acted::Failed(None),
        };
        let retried = out(
            "held",
            &[(ADA, "accepted", 0, None)],
            &[
                ("apply", 1, "unknown", None),
                ("verify", 1, "failed", None),
                ("apply", 1, "open", None),
            ],
            &[("timer", None), ("apply", None)],
        );
        let at_return = out(
            "closing",
            &[(ADA, "accepted", 0, None), (None, "close", 5, None)],
            &[
                ("apply", 1, "unknown", None),
                ("verify", 1, "failed", None),
                ("apply", 1, "completed", None),
                ("install", 2, "open", None),
            ],
            &[("install", None)],
        );
        let applied = Event::Applied {
            number: 3,
            ended: passed(),
        };
        let deadline = || Event::Due(Deadline::Request);
        vec![
            moves(
                "a transfer that expects another version than the standing one",
                held(),
                (to("kai", 2), 5),
                moving(KAI, "transfer", 5),
            ),
            moves(
                "a transfer to another name than it names",
                held(),
                (to("lin", 1), 5),
                moving(KAI, "transfer", 5),
            ),
            moves(
                "a transfer's version taken with no transfer",
                held(),
                (due(), 5),
                moving(KAI, "transfer", 5),
            ),
            moves(
                "a handoff ahead of the duty's deadline",
                held(),
                (due(), 19),
                moving(LIN, "deadline", 19),
            ),
            moves(
                "a handoff where open names no timer",
                put(held(), "/open", json!([{ "kind": "lay", "name": "ada" }])),
                (due(), 20),
                moving(LIN, "deadline", 20),
            ),
            moves(
                "a handoff where open names the request's timer alone",
                put(held(), "/open/0", request),
                (due(), 20),
                moving(LIN, "deadline", 20),
            ),
            moves(
                "a handoff from the successor",
                successor(&lin[..1]),
                (due(), 20),
                put(successor(&lin), "/state", json!("moving")),
            ),
            moves(
                "a handoff to another name than the successor",
                held(),
                (due(), 20),
                moving(KAI, "deadline", 20),
            ),
            moves(
                "a close that names a holder",
                applying(),
                (deadline(), 120),
                closes(KAI, &[], "moving"),
            ),
            moves(
                "a close with a handoff behind it in one step",
                applying(),
                (deadline(), 120),
                closes(None, &[(LIN, "deadline", 120, None)], "moving"),
            ),
            moves(
                "a second close",
                closing("open", None, None),
                (failed, 121),
                again,
            ),
            moves(
                "a close over no action open or of unknown end",
                held(),
                (deadline(), 120),
                settled,
            ),
            moves(
                "a close at a laying that stood, ahead of the request's deadline",
                applying(),
                (laid_by("ada"), 5),
                early,
            ),
            moves(
                "a close at an application's return, ahead of the request's deadline",
                retried,
                (applied, 5),
                at_return,
            ),
        ]
    }

    /// Changes of state against statement 2: `moving` made `held` other than by its install's
    /// return at the task's moment, `closing` left for another state than `closed`, and
    /// `closed` left.
    fn states_against_statement_2() -> Vec<Refused> {
        let leaves =
            "a duty moves, is held, or leaves closing or closed other than as D2 and the table say";
        let states = |label, before, step, after| refused(label, before, step, after, (S2, leaves));
        let returns = |number| Event::Installed {
            number,
            ended: passed(),
        };
        let timed = put(
            moving(KAI, "transfer", 5),
            "/open/1",
            json!({ "kind": "timer", "deadline": "duty" }),
        );
        let handed = out(
            "held",
            &[
                (ADA, "accepted", 0, None),
                (KAI, "transfer", 5, None),
                (LIN, "deadline", 20, Some(20)),
            ],
            &[
                ("install", 2, "unknown", None),
                ("install", 3, "completed", None),
            ],
            &[("lay", LIN)],
        );
        let moved_on = out(
            "moving",
            &[
                (ADA, "accepted", 0, None),
                (None, "close", 120, None),
                (KAI, "transfer", 121, None),
            ],
            &[
                ("apply", 1, "unknown", None),
                ("install", 2, "unknown", None),
                ("install", 3, "open", None),
            ],
            &[("install", None)],
        );
        let to_kai = Event::Transfer {
            to: "kai".to_owned(),
            expect: 2,
        };
        let reopened = put(replied(), "/state", json!("held"));
        let wrong = put(moving(KAI, "transfer", 5), "/actions/0/version", json!(1));
        let wrong_held = put(returned(), "/actions/0/version", json!(1));
        let ended = put(
            moving(KAI, "transfer", 5),
            "/actions/0/outcome",
            json!("completed"),
        );
        let ended = put(ended, "/actions/0/evidence", json!("evidence.md"));
        let applied = Event::Applied {
            number: 1,
            ended: passed(),
        };
        let failed = Event::Installed {
            number: 1,
            ended: Acted::Failed(None),
        };
        let unreturned = put(returned(), "/actions/0/outcome", json!("failed"));
        vec![
            states(
                "a moving duty held by the return of another version's install",
                wrong,
                (returns(1), 6),
                wrong_held,
            ),
            states(
                "a moving duty held at an application's end, its install's return marked then",
                ended,
                (applied, 6),
                returned(),
            ),
            states(
                "a moving duty held at its install's failure",
                moving(KAI, "transfer", 5),
                (failed, 6),
                put(unreturned, "/actions/0/evidence", Value::Null),
            ),
            states(
                "an install's return marked at another moment than its task's",
                moving(KAI, "transfer", 5),
                (returns(1), 7),
                returned(),
            ),
            states(
                "a duty held in the step that takes its version",
                timed,
                (returns(2), 20),
                handed,
            ),
            states(
                "a closing duty moved on by a transfer",
                closing("open", None, None),
                (to_kai, 121),
                moved_on,
            ),
            states(
                "a closed duty held again",
                replied(),
                (due(), 121),
                put(reopened, "/open", json!([{ "kind": "timer" }])),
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
                put(returned(), "/actions/0/evidence", Value::Null),
                (S3, NOT_REPORTED),
            ),
            refused(
                "a read of no report recorded completed",
                reading(),
                (lost_read, 122),
                put(
                    put(found(), "/actions/2/evidence", Value::Null),
                    "/actions/2/found",
                    Value::Null,
                ),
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

    /// More steps against statement 3: an entry that changed or left, an end outside the five,
    /// an end by another event, an end other than the report, and a start behind a refusal.
    fn ends_against_statement_3() -> Vec<Refused> {
        let kept = |label, before: Value, step, pointer: &str, value: Value| {
            let after = put(before.clone(), pointer, value);
            refused(label, before, step, after, (S3, NOT_KEPT))
        };
        let replied = || Event::Replied { ok: true };
        let applied = |ended| Event::Applied { number: 1, ended };
        let timer = json!([{ "kind": "timer", "deadline": "duty" }]);
        let read = put(applying(), "/actions/0/kind", json!("verify"));
        let left = put(applying(), "/actions/0/outcome", json!("unknown"));
        let by_transfer = out(
            "moving",
            &[(ADA, "accepted", 0, None), (KAI, "transfer", 5, None)],
            &[
                ("apply", 1, "completed", None),
                ("install", 2, "open", None),
            ],
            &[("install", None)],
        );
        let verifying = out(
            "held",
            &[(ADA, "accepted", 0, None)],
            &[("apply", 1, "completed", None), ("verify", 1, "open", None)],
            &[("timer", None), ("verify", None)],
        );
        let unfixed = put(verifying.clone(), "/actions/1/outcome", json!("unknown"));
        let lost_read = Event::Verified {
            number: 3,
            ended: Read::Unknown(String::new()),
        };
        let states = |found: &str| Reading {
            evidence: PathBuf::from("read.md"),
            revision: None,
            found: Some(found.to_owned()),
        };
        let ended = |ended| Event::Verified { number: 3, ended };
        let finding = "a read's finding is not the one its own end reports";
        let after_refusal = out(
            "held",
            &[(ADA, "accepted", 0, None)],
            &[("apply", 1, "refused", None), ("verify", 1, "open", None)],
            &[("timer", None), ("verify", None)],
        );
        let by_another = "an entry ends by another event than its own end, a move or the fix";
        let reading_twice = out(
            "held",
            &[(ADA, "accepted", 0, None)],
            &[("apply", 1, "unknown", None), ("verify", 1, "open", None)],
            &[("timer", None), ("verify", None)],
        );
        let closes = out(
            "closing",
            &[(ADA, "accepted", 0, None), (None, "close", 50, None)],
            &[
                ("apply", 1, "unknown", None),
                ("verify", 1, "unknown", None),
                ("install", 2, "open", None),
            ],
            &[("install", None)],
        );
        let no_finding = Event::Verified {
            number: 2,
            ended: Read::Failed(Some(Reading {
                evidence: PathBuf::from("read.md"),
                revision: None,
                found: None,
            })),
        };
        let brings = "an entry of unknown end holds evidence or a revision";
        let fixed = put(verifying.clone(), "/actions/1/outcome", json!("unknown"));
        let fixed = put(fixed, "/state", json!("closed"));
        let fixed = put(fixed, "/open", json!([{ "kind": "reply" }]));
        vec![
            refused(
                "an application left unknown by the handoff, with evidence hung on it",
                applying(),
                (due(), 20),
                put(handed(), "/actions/0/evidence", json!("evidence.md")),
                (S3, brings),
            ),
            refused(
                "a read left unknown by the fix, with a revision hung on it",
                verifying.clone(),
                (Event::Due(Deadline::Request), 120),
                put(fixed, "/actions/1/revision", json!("revision-1")),
                (S3, brings),
            ),
            refused(
                "a read's failure ahead of the deadline recorded unknown as the close it causes",
                reading_twice,
                (no_finding, 50),
                closes,
                (S3, NOT_REPORTED),
            ),
            refused(
                "an entry left the record",
                applying(),
                (due(), 5),
                held(),
                (S3, NOT_KEPT),
            ),
            refused(
                "an entry's kind changed",
                applying(),
                (due(), 5),
                put(read, "/open/1/kind", json!("verify")),
                (S3, NOT_KEPT),
            ),
            kept(
                "an ended install's evidence changed",
                returned(),
                (due(), 7),
                "/actions/0/evidence",
                json!("other.md"),
            ),
            kept(
                "an ended read's evidence changed",
                found(),
                (replied(), 123),
                "/actions/2/evidence",
                json!("other.md"),
            ),
            kept(
                "an ended read's outcome changed",
                found(),
                (replied(), 123),
                "/actions/2/outcome",
                json!("failed"),
            ),
            refused(
                "an end outside the five",
                applying(),
                (applied(passed()), 5),
                put(applying(), "/actions/0/outcome", json!("done")),
                (
                    S3,
                    "an entry ends other than completed, failed, refused or unknown",
                ),
            ),
            refused(
                "an application's own end that leaves it open",
                applying(),
                (applied(passed()), 5),
                applying(),
                (S3, STAYS_OPEN),
            ),
            refused(
                "an application left unknown by a timer, with no move and no fix",
                applying(),
                (due(), 5),
                put(left, "/open", timer.clone()),
                (S3, by_another),
            ),
            refused(
                "an application completed by a transfer",
                applying(),
                (transfer(), 5),
                by_transfer,
                (S3, by_another),
            ),
            refused(
                "a read reported passed at the deadline, recorded unknown with no result fixed",
                verifying,
                (passed_read(2), 120),
                put(unfixed, "/open", timer),
                (S3, NOT_REPORTED),
            ),
            refused(
                "a read of no report recorded unknown with a finding",
                reading(),
                (lost_read, 122),
                closing("completed", Some(121), Some(("unknown", Some("present")))),
                (S3, "a read of unknown end states a finding"),
            ),
            refused(
                "a passed read that states the change absent, recorded absent",
                reading(),
                (ended(Read::Passed(states("absent"))), 122),
                put(found(), "/actions/2/found", json!("absent")),
                (S3, finding),
            ),
            refused(
                "a failed read that states the change present, recorded present",
                reading(),
                (ended(Read::Failed(Some(states("present")))), 122),
                closing("completed", Some(121), Some(("failed", Some("present")))),
                (S3, finding),
            ),
            refused(
                "a read started behind a refused application",
                applying(),
                (
                    applied(Acted::Refused(Some(PathBuf::from("evidence.md")))),
                    5,
                ),
                after_refusal,
                (
                    S3,
                    "an action starts under the version of a refused application",
                ),
            ),
        ]
    }

    /// Steps against statement 3 on a read's revision: the entry holds the one its own end
    /// reports, none where that end reports none, is of no report or is no read's, and keeps it.
    fn revisions_against_statement_3() -> Vec<Refused> {
        let revised = |revision: Option<&str>| Event::Verified {
            number: 3,
            ended: Read::Passed(Reading {
                evidence: PathBuf::from("read.md"),
                revision: revision.map(str::to_owned),
                found: Some("present".to_owned()),
            }),
        };
        let holds = |revision: &str| put(found(), "/actions/2/revision", json!(revision));
        let reports = "an entry's revision is not the one its own end reports";
        let lost_read = Event::Verified {
            number: 3,
            ended: Read::Unknown(String::new()),
        };
        let lost = closing("completed", Some(121), Some(("unknown", None)));
        let returns = Event::Installed {
            number: 1,
            ended: passed(),
        };
        vec![
            refused(
                "a read's revision rewritten at its end",
                reading(),
                (revised(Some("revision-1")), 122),
                holds("revision-2"),
                (S3, reports),
            ),
            refused(
                "a revision recorded where the read's end reports none",
                reading(),
                (revised(None), 122),
                holds("revision-1"),
                (S3, reports),
            ),
            refused(
                "no revision recorded where the read's end reports one",
                reading(),
                (revised(Some("revision-1")), 122),
                found(),
                (S3, reports),
            ),
            refused(
                "a revision recorded on a read of no report",
                reading(),
                (lost_read, 122),
                put(lost, "/actions/2/revision", json!("revision-1")),
                (S3, "an entry of unknown end holds evidence or a revision"),
            ),
            refused(
                "a revision recorded on an install",
                moving(KAI, "transfer", 5),
                (returns, 6),
                put(returned(), "/actions/0/revision", json!("revision-1")),
                (S3, reports),
            ),
            refused(
                "an ended read's revision changed in a later step",
                holds("revision-1"),
                (Event::Replied { ok: true }, 123),
                holds("revision-2"),
                (S3, NOT_KEPT),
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

    /// More steps against statement 4: a close out of its order, a close fixed other than
    /// behind its own entry's end, a result fixed with no close over an application that may
    /// still write, and a close's result that states another effect or evidence.
    fn fixes_against_statement_4() -> Vec<Refused> {
        let order =
            "the close starts no install, a read with no install returned, or another action";
        let behind = "the close fixes its result other than behind its read's end or its install's";
        let may_write = "a result is fixed over an application that may still write, with no close";
        let applies_last = |out| {
            put(
                at_the_last_number(out),
                "/actions/0/version",
                json!(u64::MAX),
            )
        };
        let states = "the close's result states another effect than its install and read give";
        let reply = json!([{ "kind": "reply" }]);
        let closed = |out: Value| put(put(out, "/state", json!("closed")), "/open", reply.clone());
        let deadline = || Event::Due(Deadline::Request);
        let starts = closing("open", None, None);
        let no_install = put(starts.clone(), "/actions", json!([starts["actions"][0]]));
        let applies = json!({ "number": 3, "kind": "apply", "version": 2, "outcome": "open" });
        let returns = Event::Installed {
            number: 2,
            ended: passed(),
        };
        let no_report = Event::Verified {
            number: 3,
            ended: Read::Failed(None),
        };
        // A read of the change absent that fixes the result of a held duty with no close,
        // behind `actions`, the last of them that read.
        let absent = |label, versions: &[Version], actions: &[(&str, u64, &str, Option<&str>)]| {
            let last = actions.len() - 1;
            let mut read = actions.to_vec();
            read[last] = ("verify", actions[last].1, "failed", Some("absent"));
            let event = Event::Verified {
                number: actions.len(),
                ended: Read::Failed(Some(Reading {
                    evidence: PathBuf::from("read.md"),
                    revision: None,
                    found: Some("absent".to_owned()),
                })),
            };
            refused(
                label,
                out("held", versions, actions, &[("verify", None)]),
                (event, 50),
                out("closed", versions, &read, &[("reply", None)]),
                (S4, may_write),
            )
        };
        let ada = [(ADA, "accepted", 0, None)];
        let kai = [ada[0], (KAI, "transfer", 5, Some(6))];
        let unread = out(
            "held",
            &ada,
            &[
                ("apply", 1, "unknown", None),
                ("apply", 1, "failed", Some("present")),
                ("verify", 1, "open", None),
            ],
            &[("timer", None), ("verify", None)],
        );
        let moved = out(
            "closed",
            &[ada[0], (LIN, "deadline", 20, None)],
            &[
                ("apply", 1, "unknown", None),
                ("install", 2, "unknown", None),
            ],
            &[("reply", None)],
        );
        let result = |effect: &str, evidence: &str| {
            let result = json!({ "outcome": "failed", "effect": effect, "evidence": evidence });
            put(found(), "/result", result)
        };
        let mut rows = vec![
            refused(
                "a close that starts no install",
                applying(),
                (deadline(), 120),
                put(no_install, "/open", json!([])),
                (S4, order),
            ),
            refused(
                "a close's read beside its open install",
                starts.clone(),
                (due(), 121),
                closing("open", None, Some(("open", None))),
                (S4, order),
            ),
            refused(
                "a close that starts an application",
                starts.clone(),
                (due(), 121),
                put(starts.clone(), "/actions/2", applies),
                (S4, order),
            ),
            refused(
                "a close fixed at its install's return",
                starts,
                (returns, 121),
                closed(closing("completed", Some(121), None)),
                (S4, behind),
            ),
            refused(
                "a close fixed by the timer over its open read",
                reading(),
                (deadline(), 122),
                closing("completed", Some(121), Some(("unknown", None))),
                (S4, behind),
            ),
            refused(
                "a close fixed at an end of its read that states nothing, with that read still open",
                reading(),
                (no_report, 122),
                closed(reading()),
                (S3, STAYS_OPEN),
            ),
        ];
        rows.extend([
            absent(
                "a result fixed behind a read of absent with no install between",
                &ada,
                &[("apply", 1, "unknown", None), ("verify", 1, "open", None)],
            ),
            absent(
                "a result fixed behind a read of absent whose fence did not return",
                &kai,
                &[
                    ("apply", 1, "unknown", None),
                    ("install", 2, "unknown", None),
                    ("verify", 2, "open", None),
                ],
            ),
            absent(
                "a result fixed behind a read of absent whose fence is of no later version",
                &kai,
                &[
                    ("install", 2, "completed", None),
                    ("apply", 2, "unknown", None),
                    ("install", 2, "completed", None),
                    ("verify", 2, "open", None),
                ],
            ),
            absent(
                "a result fixed behind a read of absent with a returned application between",
                &kai,
                &[
                    ("apply", 1, "unknown", None),
                    ("apply", 2, "completed", None),
                    ("verify", 2, "open", None),
                ],
            ),
            refused(
                "a result fixed over an application whose finding no read holds",
                unread.clone(),
                (deadline(), 120),
                closed(put(unread, "/actions/2/outcome", json!("unknown"))),
                (S4, may_write),
            ),
            refused(
                "a result fixed over an application of unknown end under the last number",
                applies_last(applying()),
                (deadline(), 120),
                applies_last(replied()),
                (S4, may_write),
            ),
            refused(
                "a result fixed over an open application",
                applying(),
                (deadline(), 120),
                put(replied(), "/actions/0/outcome", json!("open")),
                (S4, may_write),
            ),
            refused(
                "a moving duty's result fixed with no close over an application of unknown end",
                handed(),
                (deadline(), 120),
                moved,
                (S4, may_write),
            ),
            refused(
                "a close's result that states the change absent where its read found it",
                reading(),
                (passed_read(3), 122),
                result("absent", "read.md"),
                (S4, states),
            ),
            refused(
                "a close's result with another evidence than its read's",
                reading(),
                (passed_read(3), 122),
                result("applied", "other.md"),
                (S4, states),
            ),
        ]);
        rows
    }

    /// Steps against statement 5, the record's half of T2.
    fn against_statement_5() -> Vec<Refused> {
        let former = json!({ "number": 2, "kind": "install", "version": 1, "outcome": "open" });
        let mut reads = moving(KAI, "transfer", 5);
        reads["actions"] = json!([{ "number": 1, "kind": "install", "version": 2, "outcome": "open" },
            { "number": 2, "kind": "verify", "version": 2, "outcome": "open" }]);
        let mut laid = moving(KAI, "transfer", 5);
        laid["instructions"] = json!([{ "to": "kai", "version": 2, "at": when(5) }]);
        vec![
            refused(
                "a transfer that starts an install of the former version beside the next",
                held(),
                (transfer(), 5),
                put(moving(KAI, "transfer", 5), "/actions/1", former),
                (
                    S5,
                    "an action other than the install starts while the version waits for it",
                ),
            ),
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
            ends_against_statement_3(),
            revisions_against_statement_3(),
            against_statement_4(),
            fixes_against_statement_4(),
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
    /// though the handoff reaches `moving`: the failure names each count of 0 and no other.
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
        let zero = "the model counted 0 of: held, closing, closed, \
            a move by an explicit transfer, the install's return, a close, a fixed result";
        assert_eq!(model.counted(), Err(zero.to_owned()));
    }
}
