//! What the allocation carries out (issue #111, case 1): moves by the duty contract's `transfer`
//! ahead of an ask, one ask that an adapter answers, a worker killed and started again while the
//! timer of the spare span stands, and one retirement behind its duties' installs. The duties run
//! in one namespace on one worker, each from a request file of its own, and the adapter is
//! scripted: it runs the command that the laid ask states. The expectations come from the
//! duties' own `record` read-outs, the laid files, the target and the allocation's history, each
//! worked by hand from the ticket and the parent's rule. One more case (issue #143) leaves an ask
//! unanswered past its `ask_seconds`.

use super::allocation::within;
use super::driver::count;
use super::list::{rows, Row};
use super::refusal::former_version_is_refused;
use super::replay::{completed_by, EARLIER};
use super::signals::attempt;
use super::stopped_holder::{counted, counts, rests};
use super::transfer::time_of;
use super::turn::{no_entry, payload, summary};
use super::*;
use factory_runtime::allocation::record::{self, Event, Open, Record};
use factory_runtime::allocation::Move;
use factory_runtime::update::record::{Summary, WorkState};
use factory_runtime::update::{parse_rfc3339, rfc3339};
use factory_runtime::workflow::{Allocation, LeadActivities, ALLOCATION_ID, ALLOCATION_QUEUE};
use serde_json::Value;
use temporalio_client::WorkflowSignalOptions;
use temporalio_common::protos::temporal::api::workflowservice::v1::PollWorkflowTaskQueueRequest;

/// The bound of the case, the stack case's bound of the specification of scaling (R9).
const BOUND: Duration = Duration::from_secs(30);

/// The bound of each wait behind the killed worker: the timeout of a task or an activity that it
/// had taken, 10 or 15 seconds.
const BEHIND_KILL: Duration = Duration::from_secs(15);

/// The duty whose install of version 3, off the leaving lead, the made applier holds open.
const HELD: &str = "duty-6";

/// A made applier: the install of version 3 of [`HELD`] waits for the file `go`, 20 seconds at
/// most, and then, as every other instruction at once, runs the shipped applier.
const HOLDING: &str = "#!/bin/sh
i=0
while [ \"$(sed -n 's/^- request: //p' \"$1\")\" = duty-6 ] &&
    [ \"$(sed -n 's/^- authority: //p' \"$1\")\" = 3 ] && [ ! -e go ] && [ $i -lt 400 ]; do
    sleep 0.05
    i=$((i + 1))
done
exec sh \"$(dirname \"$0\")/apply.sh\" \"$@\"
";

/// The limits of the case: at most 3 leads of 2 duties each, a spare span of 2 seconds, and 60 for
/// an ask, past the case's bound.
const LIMITS: &str = r#"{"version": 0, "instructions": "for-leads", "limits": [
  {"scope": "reports", "responsibility": "board", "leads_at_most": 3, "held_at_most": 2, "spare_seconds": 2, "ask_seconds": 60}
]}
"#;

/// The ask of lead 1, by hand.
const ASK: &str = include_str!("../allocation/ask.md");

/// The retirement of lead 1, by hand.
const RETIRE: &str = include_str!("../allocation/retire.md");

/// The leads of a read-out as `(name, state)`, in its order, a lead with no name by its number.
fn leads(out: &Value) -> Vec<(String, String)> {
    let leads = out["leads"].as_array().cloned().unwrap_or_default();
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let who = |lead: &Value| match &lead["name"] {
        Value::Null => lead["number"].to_string(),
        name => text(name),
    };
    leads.iter().map(|l| (who(l), text(&l["state"]))).collect()
}

fn named(leads: &[(&str, &str)]) -> Vec<(String, String)> {
    let owned = |&(who, state): &(&str, &str)| (who.to_owned(), state.to_owned());
    leads.iter().map(owned).collect()
}

/// The items of a read-out's `open` of the kind `kind`.
fn opened(out: &Value, kind: &str) -> Vec<Value> {
    let open = out["open"].as_array().cloned().unwrap_or_default();
    open.into_iter().filter(|o| o["kind"] == kind).collect()
}

/// The moves that the history `events` sent, as `(request, version, holder)` of the version that
/// each is to take, in order.
fn sent(events: &[HistoryEvent]) -> Vec<(String, u64, String)> {
    let name = ActivityDefinition::name(&LeadActivities::transfer);
    let input = |event: &HistoryEvent| match &event.attributes {
        Some(Attributes::ActivityTaskScheduledEventAttributes(scheduled))
            if scheduled
                .activity_type
                .as_ref()
                .is_some_and(|t| t.name == name) =>
        {
            let payload = &scheduled.input.as_ref().expect("an input").payloads[0];
            Some(serde_json::from_slice::<Move>(&payload.data).expect("a move"))
        }
        _ => None,
    };
    let moves = events.iter().filter_map(input);
    let mut sent: Vec<_> = moves.map(|m| (m.request, m.expect + 1, m.to)).collect();
    sent.sort();
    sent
}

/// A made-up duty's summary, `made-<number>`, accepted ahead of every real duty and held by
/// `holder` under `version`, idle and free to
/// move, whose request's deadline lies `lasts` seconds ahead.
fn told(number: u64, holder: &str, version: u64, lasts: u64) -> Summary {
    Summary {
        accepted_at: SystemTime::UNIX_EPOCH,
        closes_by: SystemTime::now() + Duration::from_secs(lasts),
        number: version,
        holder: Some(holder.to_owned()),
        authority_version: version,
        ..summary(format!("made-{number}"), "reports", true)
    }
}

impl Case {
    /// The files that stand under the limits' `instructions`, as `leads/<k>/<file>`.
    fn laid(&self) -> Vec<String> {
        let top = self.path("for-leads");
        let list = |dir: &Path| -> Vec<PathBuf> {
            let entries = match fs::read_dir(dir) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
                entries => entries.map_err(|e| (dir, e)).expect("a listing"),
            };
            entries
                .map(|entry| entry.map_err(|e| (dir, e)).expect("an entry").path())
                .collect()
        };
        let files = list(&top.join("leads"))
            .iter()
            .flat_map(|k| list(k))
            .collect::<Vec<_>>();
        let below = |file: &PathBuf| {
            file.strip_prefix(&top)
                .expect("below")
                .display()
                .to_string()
        };
        let mut laid: Vec<String> = files.iter().map(below).collect();
        laid.sort();
        laid
    }

    /// Sends the summary that [`told`] gives as the duty's tell, by a client of the case.
    async fn tell(&self, number: u64, holder: &str, version: u64, lasts: u64, until: Instant) {
        let duty = told(number, holder, version, lasts);
        let tell = payload(serde_json::to_string(&duty).expect("a summary encodes"));
        let allocation = self.client.get_workflow_handle::<Allocation>(ALLOCATION_ID);
        let sent = allocation.signal(Allocation::tell, tell, WorkflowSignalOptions::default());
        within(until, sent).await.expect("send a tell");
    }

    /// Answers the ask of lead `number` as `name`, once it stands, by the command that it states.
    async fn adapt(&self, number: u64, name: &str, until: Instant) {
        let file = format!("for-leads/leads/{number}/ask.md");
        self.wait_for(&file, until).await;
        let ask = fs::read_to_string(self.path(&file)).expect("read the ask");
        let command = ask
            .lines()
            .find_map(|l| l.strip_prefix("    factory-runtime "));
        let command = command
            .expect("the answer's command")
            .replace("<name>", name);
        let words: Vec<&str> = command.split(' ').collect();
        let answered = self.start("adapter", &words).wait(until).await;
        assert!(answered.success(), "the answer ended with {answered}");
    }

    /// The first read-out of which `done` holds; the case fails where none came at `until`.
    async fn read_until(&self, until: Instant, done: impl Fn(&Value) -> bool) -> (String, Value) {
        loop {
            let text = self.read_out("allocation", until).await;
            let out: Value = serde_json::from_str(&text).expect("one JSON object");
            if done(&out) {
                return (text, out);
            }
            assert!(Instant::now() < until, "not in time: {text}");
            tokio::time::sleep(POLL).await;
        }
    }

    /// Waits until the duty `id` told that `holder` holds it, idle, under `version`.
    async fn idle_at(&self, id: &str, holder: &str, version: u64, until: Instant) {
        let idle = |s: &Summary| {
            let at = (s.holder.as_deref(), s.authority_version);
            at == (Some(holder), version) && s.work_state == Some(WorkState::Idle)
        };
        self.told(id, until, idle).await;
    }

    /// Waits until the allocation holds no open workflow task and no open activity, so each signal
    /// and each end that stands in its history is read, and returns the history.
    async fn quiet(&self, until: Instant) -> Vec<HistoryEvent> {
        loop {
            let events = within(until, self.history(ALLOCATION_ID)).await;
            let of = |kind| count(&events, kind);
            let started = of(EventType::ActivityTaskScheduled);
            let ended = of(EventType::ActivityTaskCompleted)
                + of(EventType::ActivityTaskFailed)
                + of(EventType::ActivityTaskTimedOut)
                + of(EventType::ActivityTaskCanceled);
            if rests(&events) && started == ended {
                return events;
            }
            tokio::time::sleep(POLL).await;
        }
    }

    /// Waits until the allocation is quiet and has settled each of its moves, holds that its
    /// read-out counts each open duty of `ids` once, where the duties' own records place it, and
    /// returns the read-out.
    async fn at_rest(&self, ids: &[&str], until: Instant) -> Value {
        loop {
            self.quiet(until).await;
            let text = self.read_out("allocation", until).await;
            let out: Value = serde_json::from_str(&text).expect("one JSON object");
            if opened(&out, "move").is_empty() {
                assert_eq!(counted(&text), self.tally(ids, until).await, "{text}");
                return out;
            }
        }
    }
}

/// Case 1. Two leads that the requests name, `ada` and `kai`, take six duties in the order of the
/// numbers. With 3 at `ada` and 1 at `kai` the newest of `ada`'s, `duty-4`, moves to `kai`, and
/// nothing stands under `leads/`. With `duty-5` at `ada` no lead has room, so lead 1 is asked for,
/// once: `duty-6`, at `kai`, waits for the same lead. The adapter answers as `noor` by the command
/// that the ask states, and `duty-5` and `duty-6` move to `noor`. `duty-1` and `duty-2` complete
/// by their holders' answers, so `noor`'s two duties fit the room ahead and the spare span starts;
/// the worker is killed while the read-out names the span's timer, and one is started. Behind the
/// span the lead is leaving and its duties move to `ada` and to `kai`, whose install of `duty-6`
/// the made applier holds: at that read the lead reads `leaving`, its move is unsettled and no
/// `retire.md` stands. Once that install has returned the instruction is laid and the lead leaves
/// the record.
///
/// Each transfer in the duties' own records is one move that the allocation sent, at the version
/// its summary named, and the command `transfer` of a move returns that move's outcome. The one
/// timer that fired is the span's, over the restart, and no workflow task of the allocation
/// failed. The applier run under version 2 of `duty-6` is refused at the target, and the target
/// holds the change of each completed duty once.
///
/// Rejects an ask while a holder has room, a holder written with no transfer, a move under another
/// id than the command's or sent twice, a timer lost or started again by a restart, and a
/// retirement on the transfers' acceptance, ahead of an install.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn duties_move_ahead_of_an_ask_and_a_lead_retires_behind_its_duties_installs() {
    let started = Instant::now();
    let until = started + BOUND;
    let own = request("leads-and-moves", 60, 120);
    let mut case = Case::new(Some(&own), Some(HOLDING)).await;
    case.dir.write("limits.json", LIMITS);
    let changed = case.allocated("change", "limits.json", 0, until).await;
    assert_eq!(changed, (0, "allocation: version 1\n".into()));

    let ids = ["duty-1", "duty-2", "duty-3", "duty-4", "duty-5", HELD];
    let owners = ["ada", "kai", "ada", "ada", "ada", "kai"];
    let mut requests = Vec::new();
    for (id, owner) in ids.into_iter().zip(owners).take(4) {
        requests.push(case.duty(id, owner, true));
        case.accepted(id, until).await;
        let (holder, version) = if id == "duty-4" {
            ("kai", 2)
        } else {
            (owner, 1)
        };
        case.idle_at(id, holder, version, until).await;
    }
    let out = case.at_rest(&ids[..4], until).await;
    assert_eq!(
        leads(&out),
        named(&[("ada", "serving"), ("kai", "serving")])
    );
    assert_eq!(
        case.laid(),
        [""; 0],
        "an instruction stands beside a lead with room"
    );

    for ((id, owner), waiting) in ids.into_iter().zip(owners).skip(4).zip(1..) {
        requests.push(case.duty(id, owner, true));
        case.accepted(id, until).await;
        case.idle_at(id, owner, 1, until).await;
        // The fifth duty brings the ask by itself, and the sixth waits for the lead it asked for.
        let waits = |out: &Value| out["actual"][0]["waiting"] == waiting;
        case.read_until(until, waits).await;
        let begun = count(&case.quiet(until).await, EventType::ActivityTaskScheduled);
        assert_eq!(begun, 2, "one move and one ask, behind {id}");
        assert_eq!(case.laid(), ["leads/1/ask.md"], "behind {id}");
    }
    let asked = |out: &Value| out["actual"][0]["waiting"] == 2 && out["instructions"].is_array();
    let (text, out) = case.read_until(until, asked).await;
    let three = |state| named(&[("ada", "serving"), ("kai", "serving"), ("1", state)]);
    assert_eq!(leads(&out), three("asked"));
    let by_hand = counts(&[("ada", "idle", 3), ("kai", "idle", 3)]);
    assert_eq!(counted(&text), by_hand);
    assert_eq!(case.laid(), ["leads/1/ask.md"]);
    let ask = fs::read_to_string(case.path("for-leads/leads/1/ask.md")).expect("read the ask");
    assert_eq!(ask, ASK);
    case.adapt(1, "noor", until).await;
    for id in ["duty-5", HELD] {
        case.idle_at(id, "noor", 2, until).await;
    }
    case.at_rest(&ids, until).await;
    let again = case.transfer("duty-5", "noor", 1).wait(until).await;
    assert!(again.success(), "{}", case.said("noor"));
    assert!(case
        .said("noor")
        .contains(": replayed: version 2 went to noor"));

    for (id, owner) in [("duty-1", "ada"), ("duty-2", "kai")] {
        case.answer_as(id, owner, 1, until).await;
    }
    let span = |timer: &Value| {
        let due = parse_rfc3339(timer["due"].as_str().expect("a moment")).expect("a moment");
        due < SystemTime::now() + Duration::from_secs(10)
    };
    let spare = |out: &Value| opened(out, "timer").iter().any(span);
    let closed = |out: &Value| counted(&out.to_string()).values().sum::<u64>() == 4;
    case.read_until(until, |out| closed(out) && spare(out))
        .await;
    drop(case.worker.take());
    case.start_worker();
    let next = case
        .worker
        .as_ref()
        .expect("a worker")
        .child
        .id()
        .to_string();
    let behind = Instant::now() + BEHIND_KILL;

    let moving = |s: &Summary| (s.authority_version, s.state.as_str()) == (3, "moving");
    case.told(HELD, behind, moving).await;
    case.idle_at("duty-5", "ada", 3, behind).await;
    case.quiet(behind).await;
    let (_, out) = case.read_until(behind, |_| true).await;
    let three = [("ada", "serving"), ("kai", "serving"), ("noor", "leaving")];
    assert_eq!(leads(&out), named(&three));
    assert_eq!(case.laid(), ["leads/1/ask.md"], "laid ahead of an install");
    assert_eq!(opened(&out, "move").len(), 1);
    case.dir.write("go", "");
    let (_, out) = case.read_until(behind, |out| leads(out).len() == 2).await;
    assert_eq!(
        leads(&out),
        named(&[("ada", "serving"), ("kai", "serving")])
    );
    assert_eq!(case.laid(), ["leads/1/ask.md", "leads/1/retire.md"]);
    let retire = fs::read_to_string(case.path("for-leads/leads/1/retire.md"));
    assert_eq!(retire.expect("read the retirement"), RETIRE);

    case.idle_at(HELD, "kai", 3, until).await;
    former_version_is_refused(&case, &format!("{HELD}.json"), 2);
    case.answer_as(HELD, "kai", 3, until).await;
    for id in [0, 1, 5] {
        let ended = requests[id].wait(until).await;
        assert!(ended.success(), "request {} ended with {ended}", ids[id]);
    }
    let completed = [ids[0], ids[1], HELD].map(|id| case.dashboard().matches(&line(id)).count());
    assert_eq!(completed, [1, 1, 1]);
    assert_eq!(
        case.dashboard().lines().count(),
        DASHBOARD.lines().count() + 3
    );

    case.at_rest(&ids, until).await;
    let events = within(until, case.history(ALLOCATION_ID)).await;
    let mut taken = Vec::new();
    for id in ids {
        for v in case.own(id, until).await["versions"]
            .as_array()
            .expect("the versions")
        {
            if v["cause"] == "transfer" {
                let holder = v["holder"].as_str().expect("a holder").to_owned();
                taken.push((
                    id.to_owned(),
                    v["version"].as_u64().expect("a version"),
                    holder,
                ));
            }
        }
    }
    let moves = [
        ("duty-4", 2, "kai"),
        ("duty-5", 2, "noor"),
        ("duty-5", 3, "ada"),
    ];
    let moves = moves
        .into_iter()
        .chain([(HELD, 2, "noor"), (HELD, 3, "kai")]);
    let by_hand: Vec<_> = moves
        .map(|(id, v, to)| (id.to_owned(), v, to.to_owned()))
        .collect();
    assert_eq!((&taken, &sent(&events)), (&by_hand, &by_hand));
    let fired = |e: &HistoryEvent| e.event_type() == EventType::TimerFired;
    assert_eq!(events.iter().filter(|e| fired(e)).count(), 1);
    let behind = events.iter().position(fired).expect("the timer that fired");
    assert_eq!(
        completed_by(&events[behind..])[0],
        next,
        "the kill came late"
    );
    assert_eq!(count(&events, EventType::WorkflowTaskFailed), 0);
    case.names_none();
    println!(
        "the case ended in {:?}; its events: {}",
        started.elapsed(),
        events.len()
    );
}

/// The limits of the unanswered ask's case: at most 3 leads of 1 duty each, a spare span of 2
/// seconds, and 60 for an ask, which a change cuts to 6 once lead 1 has joined: time for the case to
/// answer the ask of lead 3 on a slow host, and working values all.
const LAPSING: &str = r#"{"version": 0, "instructions": "for-leads", "limits": [
  {"scope": "reports", "responsibility": "board", "leads_at_most": 3, "held_at_most": 1, "spare_seconds": 2, "ask_seconds": 60}
]}
"#;

/// A made applier: the application of `duty-3` waits for the file `go` or for the end of the case's
/// directory, and then, as every other instruction at once, runs the shipped applier.
const APPLYING: &str = "#!/bin/sh
while grep -q '^- request: duty-3$' \"$1\" && grep -q '^- change: ' \"$1\" &&
    [ ! -e go ] && [ -e apply.sh ]; do
    sleep 0.05
done
exec sh \"$(dirname \"$0\")/apply.sh\" \"$@\"
";

/// The start of the laying of `file`, and the event that scheduled the task which named it, the last
/// one ahead of that task in the history `events`; the task can have read later ones as well.
fn brought<'a>(events: &'a [HistoryEvent], file: &str) -> [&'a HistoryEvent; 2] {
    let lays = |event: &HistoryEvent| match &event.attributes {
        Some(Attributes::ActivityTaskScheduledEventAttributes(scheduled)) => {
            let payloads = scheduled.input.iter().flat_map(|input| &input.payloads);
            let mut texts = payloads.map(|p| String::from_utf8_lossy(&p.data));
            texts.any(|text| text.contains(file))
        }
        _ => false,
    };
    let laid = events.iter().position(lays).expect("the laying");
    let task = |e: &HistoryEvent| e.event_type() == EventType::WorkflowTaskScheduled;
    let task = events[..laid].iter().rposition(task).expect("its task");
    [&events[laid], &events[task - 1]]
}

/// Issue #143. An ask that no one answers, on the local stack. The one lead that the requests name,
/// `ada`, takes three duties under a bound of one a lead. `duty-2` waits, lead 1 is asked for, and the
/// adapter answers as `noor` and takes it. `duty-3` waits, lead 2 is asked for, a file in the place of
/// its directory has the first try refused and is then taken away, and nobody answers. The one timer is
/// due 6 seconds behind that laying's end, itself no earlier than the clearing cut to milliseconds, by the
/// history and by a read-out that still shows the ask; it brings `leads/2/retire.md`, whose end brings the ask
/// of lead 3, which the adapter answers as `pim`; the waiting duty moves to it. `pim` answers `duty-3`,
/// whose application the made applier holds open, and `duty-2` completes at `noor`: behind the span
/// `leads/1/retire.md` stands and `leads/3/retire.md` does not, though lead 3 was asked last. Once
/// `duty-3` completes, that one stands too, and the read-out shows `ada` alone.
///
/// Rejects an ask that holds its place for as long as its duty waits, a lapse that no timer brings, a
/// record that counts an ask's time from the task of the asking, also where the read-out states the
/// asking's moment as the laying's, a
/// further ask ahead of the retirement's laying where the bound was full, a number used twice, a lead
/// that answered retired by its ask's age, and an empty lead kept behind the last asked one.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_unanswered_ask_is_retired_by_the_timer_and_the_next_lead_takes_its_duty() {
    let started = Instant::now();
    let until = started + BOUND;
    let own = request("unanswered-ask", 60, 120);
    let case = Case::new(Some(&own), Some(APPLYING)).await;
    case.dir.write("limits.json", LAPSING);
    let changed = case.allocated("change", "limits.json", 0, until).await;
    assert_eq!(changed, (0, "allocation: version 1\n".into()));

    let _first = case.duty("duty-1", "ada", true);
    case.accepted("duty-1", until).await;
    case.idle_at("duty-1", "ada", 1, until).await;
    let mut second = case.duty("duty-2", "ada", true);
    case.accepted("duty-2", until).await;
    case.adapt(1, "noor", until).await;
    case.idle_at("duty-2", "noor", 2, until).await;
    let cut = LAPSING.replace("ask_seconds\": 60", "ask_seconds\": 6");
    case.dir.write("cut.json", &cut);
    let changed = case.allocated("cut", "cut.json", 1, until).await;
    assert_eq!(changed, (0, "allocation: version 2\n".into()));
    case.dir
        .write("for-leads/leads/2", "in the directory's place\n");
    let mut third = case.duty("duty-3", "ada", true);
    case.accepted("duty-3", until).await;
    while !(case.log("worker")).contains("a lead's instruction was not laid at attempt 1: ") {
        assert!(Instant::now() < until, "no refused try in time");
        tokio::time::sleep(POLL).await;
    }
    let cleared = parse_rfc3339(&rfc3339(SystemTime::now())).expect("a moment");
    fs::remove_file(case.path("for-leads/leads/2")).expect("clear the directory's place");
    let stands = |o: &Value| o["leads"][2]["state"] != "asked" || o["instructions"][1].is_object();
    let (_, out) = case.read_until(until, stands).await;
    let moment = |at: &Value| at.as_str().and_then(parse_rfc3339).expect("a moment");
    // The file could not stand ahead of `cleared`, and the task that asked came ahead of the refused try.
    if out["leads"][2]["state"] == "asked" && out["instructions"][1]["number"] == 2 {
        let laid = moment(&out["instructions"][1]["at"]);
        assert!(laid >= cleared, "the ask's moment is no end of its laying");
        let lapse = laid + Duration::from_secs(6);
        assert_eq!(moment(&opened(&out, "timer")[0]["due"]), lapse);
    }
    case.wait_for("for-leads/leads/2/retire.md", until).await;
    case.adapt(3, "pim", until).await;
    case.idle_at("duty-3", "pim", 2, until).await;
    let four = [
        "leads/1/ask.md",
        "leads/2/ask.md",
        "leads/2/retire.md",
        "leads/3/ask.md",
    ];
    assert_eq!(case.laid(), four);

    case.answer_as("duty-3", "pim", 2, until).await;
    case.told("duty-3", until, |s| !s.may_move).await;
    case.answer_as("duty-2", "noor", 2, until).await;
    case.wait_for("for-leads/leads/1/retire.md", until).await;
    assert!(second.wait(until).await.success(), "the request of duty-2");
    let gone = |out: &Value| leads(out) == named(&[("ada", "serving"), ("pim", "serving")]);
    case.read_until(until, gone).await;
    assert!(!case.path("for-leads/leads/3/retire.md").exists());
    case.dir.write("go", "");
    case.wait_for("for-leads/leads/3/retire.md", until).await;
    assert!(third.wait(until).await.success(), "the request of duty-3");
    let alone = |out: &Value| leads(out) == named(&[("ada", "serving")]);
    case.read_until(until, alone).await;

    let events = within(until, case.history(ALLOCATION_ID)).await;
    for lead in 1..=3 {
        let by = brought(&events, &format!("leads/{lead}/retire.md"))[1].event_type();
        assert_eq!(
            by,
            EventType::TimerFired,
            "what scheduled the task that retires lead {lead}"
        );
    }
    let by = brought(&events, "leads/3/ask.md")[1].event_type();
    assert_eq!(by, EventType::ActivityTaskCompleted, "the ask of lead 3");
    let of = |e: &HistoryEvent| match &e.attributes {
        Some(Attributes::ActivityTaskCompletedEventAttributes(end)) => end.scheduled_event_id,
        Some(Attributes::TimerFiredEventAttributes(fired)) => fired.started_event_id,
        _ => 0,
    };
    let ask = brought(&events, "leads/2/ask.md")[0].event_id;
    let end = events.iter().position(|e| of(e) == ask).expect("its end");
    assert!(time_of(&events[end]) >= cleared, "laid too early");
    let rows = rows(&events);
    let read = |row: &&Row| row.kind == EventType::WorkflowTaskCompleted;
    let read = rows[end..].iter().find(read).expect("its task");
    let fired = of(brought(&events, "leads/2/retire.md")[1]);
    let timer = rows.iter().find(|r| r.id == fired).expect("its start");
    assert_eq!((timer.behind, timer.fire.as_millis()), (read.id, 6_000));
    assert_eq!(count(&events, EventType::WorkflowTaskFailed), 0);
    println!("the unanswered ask's case ended in {:?}", started.elapsed());
}

/// A run that a build with no driver wrote (`docs/UPGRADING.md`), under limits with no entry, which
/// every build of the allocation reads. The earlier build that `./check.sh` hands takes the change
/// and, in two tasks, two tells of one made-up duty: by the first its request ends 60 seconds on, by
/// the second an hour on, so the record names one timer and then another. That build starts neither.
/// The head's worker takes the run over, and its first task, brought by the tell of a second duty
/// that ends an hour on, starts one timer, longer than 60 seconds, with no failed task. An earlier
/// build with the driver, or none handed, has started the first, which the case says in one line;
/// that one stands, and the head starts none beside it.
///
/// No case holds the takeover of a move or a laying left open: a build with no driver reads no
/// entry with `ask_seconds`, and names neither without one.
///
/// Rejects a driver under no patch, whose replay names the first timer in the earlier build's own
/// task and starts it, one under a patch of one name, which never drives such a run, and one that
/// starts again the timer that the engine holds.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_run_that_an_earlier_build_wrote_has_its_open_item_carried_out_at_its_next_task() {
    let case = Case::allocating("timer-left-open").await;
    let until = Instant::now() + BOUND;
    let head = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));
    let earlier = std::env::var_os(EARLIER).map(PathBuf::from);
    let first = earlier.as_deref().unwrap_or(head);
    let (worker, _) = case.begun(first, &no_entry("first"), until).await;
    case.tell(1, "ada", 1, 60, until).await;
    case.quiet(until).await;
    case.tell(1, "ada", 2, 3600, until).await;
    let left = count(&case.quiet(until).await, EventType::TimerStarted) == 0;
    if !left {
        println!("the first build started the timer: the head finds no item left open");
    }
    drop(worker);
    let _worker = case.serve(head);
    case.tell(2, "ada", 1, 3600, until).await;
    let events = case.quiet(until).await;
    let lasts = events.iter().filter_map(|event| match &event.attributes {
        Some(Attributes::TimerStartedEventAttributes(timer)) => timer.start_to_fire_timeout,
        _ => None,
    });
    let longer: Vec<bool> = lasts.map(|lasts| lasts.seconds > 60).collect();
    assert_eq!(longer, [left], "the one timer, and whether it is the later");
    assert_eq!(count(&events, EventType::WorkflowTaskFailed), 0);
    let read = case.read_out("allocation", until).await;
    assert_eq!(counted(&read), counts(&[("ada", "idle", 2)]));
}

/// A run that the earlier build begins under limits with an entry. Where that build refuses
/// `ask_seconds`, [`Case::begun`] holds the declared break by the two read-outs, and the head serves
/// the run on. Tells of five made-up duties have the record name a move, which the duty's next tell
/// settles, and then one ask, which is laid; a worker of the head then takes the run over. The tell
/// of a sixth duty brings its next task: `ask.md` stands with its text by hand, no activity is
/// scheduled behind the takeover and no task failed. The sixth duty tells no more, and once its
/// request's deadline has passed the one timer has woken a task, with no signal, that counts it no
/// longer.
///
/// Rejects a head that starts again what the engine holds, and an overdue duty counted until the
/// next signal.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_run_begun_with_an_entry_has_nothing_carried_out_a_second_time() {
    let case = Case::allocating("item-carried-once").await;
    let until = Instant::now() + BOUND;
    let head = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));
    let earlier = std::env::var_os(EARLIER).map(PathBuf::from);
    let first = earlier.as_deref().unwrap_or(head);
    let (worker, _) = case.begun(first, LIMITS, until).await;

    for (number, holder) in [(1, "ada"), (2, "ada"), (3, "kai"), (4, "ada")] {
        case.tell(number, holder, 1, 3600, until).await;
    }
    case.read_until(until, |out| opened(out, "move").len() == 1)
        .await;
    case.tell(4, "kai", 2, 3600, until).await;
    case.tell(5, "ada", 1, 3600, until).await;
    let asked = [("ada", "serving"), ("kai", "serving"), ("1", "asked")];
    let asked = |out: &Value| leads(out) == named(&asked);
    case.read_until(until, asked).await;
    let ahead = case.quiet(until).await;
    let driven = count(&ahead, EventType::ActivityTaskScheduled);
    drop(worker);
    let _worker = case.serve(head);
    case.tell(6, "kai", 1, 6, until).await;
    case.wait_for("for-leads/leads/1/ask.md", until).await;
    let stands = |out: &Value| out["instructions"].is_array();
    case.read_until(until, stands).await;
    let events = loop {
        let events = case.quiet(until).await;
        if count(&events, EventType::TimerFired) > 0 {
            break events;
        }
        tokio::time::sleep(POLL).await;
    };
    let read = case.read_out("allocation", until).await;
    let by_hand = counts(&[("ada", "idle", 3), ("kai", "idle", 2)]);
    assert_eq!(counted(&read), by_hand);
    assert_eq!(count(&events, EventType::ActivityTaskScheduled), driven);
    assert_eq!(count(&events, EventType::WorkflowTaskFailed), 0);
    let ask = fs::read_to_string(case.path("for-leads/leads/1/ask.md")).expect("read the ask");
    assert_eq!(ask, ASK);
}

/// An ask that the file system refuses, behind which its lead retires. A file stands where the
/// limits name the directory of the instructions, so the ask of lead 1 is tried again; a change
/// that lowers `leads_at_most` to 2 then retires the lead, which never answered. The ask is
/// cancelled, and once the directory can be made `retire.md` stands alone. The retirement's laying
/// is begun by a task that started behind the ask's end in the allocation's history. No line that
/// the worker says of a refused try holds the allocation's id, the namespace or a task queue's
/// name. Rejects a driver that leaves such an ask to its tries, which lays it beside or behind the
/// retirement, one that begins the retirement in the task that cancels the ask, ahead of the ask's
/// end, and a line of a refused try that names the queue its laying ran on.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_ask_that_could_not_be_laid_does_not_follow_its_retirement() {
    let mut case = Case::allocating("ask-retired").await;
    let until = Instant::now() + BOUND;
    case.dir.write("limits.json", LIMITS);
    case.dir
        .write("lowered.json", &LIMITS.replace("most\": 3", "most\": 2"));
    case.dir
        .write("for-leads", "a file in the directory's place\n");
    case.start_worker();
    let changed = case.allocated("change", "limits.json", 0, until).await;
    assert_eq!(changed, (0, "allocation: version 1\n".into()));
    for (number, holder) in [(1, "ada"), (2, "ada"), (3, "kai"), (4, "kai"), (5, "ada")] {
        case.tell(number, holder, 1, 3600, until).await;
    }
    let state = |state| named(&[("ada", "serving"), ("kai", "serving"), ("1", state)]);
    case.read_until(until, |out| leads(out) == state("asked"))
        .await;
    while !case
        .log("worker")
        .contains("a lead's instruction was not laid at attempt 2: ")
    {
        assert!(Instant::now() < until, "no second try in time");
        tokio::time::sleep(POLL).await;
    }
    let changed = case.allocated("lowered", "lowered.json", 1, until).await;
    assert_eq!(changed, (0, "allocation: version 2\n".into()));
    case.read_until(until, |out| leads(out) == state("retired"))
        .await;
    fs::remove_file(case.path("for-leads")).expect("clear the directory's place");
    case.read_until(until, |out| leads(out).len() == 2).await;
    assert_eq!(case.laid(), ["leads/1/retire.md"]);
    let events = within(until, case.history(ALLOCATION_ID)).await;
    assert_eq!(count(&events, EventType::ActivityTaskCanceled), 1);
    let first = |kind| move |e: &HistoryEvent| e.event_type() == kind;
    let ended = events
        .iter()
        .position(first(EventType::ActivityTaskCanceled));
    let ended = ended.expect("the ask's end");
    let read = events[ended..]
        .iter()
        .position(first(EventType::WorkflowTaskStarted));
    let read = ended + read.expect("a task behind the ask's end");
    let retirement = events
        .iter()
        .rposition(first(EventType::ActivityTaskScheduled));
    assert!(
        read < retirement.expect("the retirement's laying"),
        "the retirement was begun ahead of the ask's end"
    );
    let said = case.log("worker");
    let refused = |line: &&str| line.contains("a lead's instruction was not laid");
    for line in said.lines().filter(refused) {
        for name in [ALLOCATION_ID, &case.namespace, TASK_QUEUE, ALLOCATION_QUEUE] {
            assert!(!line.contains(name), "a line holds {name}: {line}");
        }
    }
}

/// An ask whose name another file holds. `leads/1/ask.md` stands with other bytes ahead of the
/// fifth duty's tell, so the ask's laying ends for good at its first try and is tried no more: the
/// worker says why, the lead stays `asked`, the read-out names no laying open and no instruction
/// as laid, and the file is as it stood. Rejects a driver that hands each ended laying to the
/// record as laid, whose read-out shows an ask that no adapter can read, and a laying that
/// replaces the file.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_ask_whose_name_another_file_holds_is_not_read_as_laid() {
    let mut case = Case::allocating("ask-held").await;
    let until = Instant::now() + BOUND;
    case.dir.write("limits.json", LIMITS);
    fs::create_dir_all(case.path("for-leads/leads/1")).expect("make the lead's directory");
    case.dir.write("for-leads/leads/1/ask.md", "another text\n");
    case.start_worker();
    let changed = case.allocated("change", "limits.json", 0, until).await;
    assert_eq!(changed, (0, "allocation: version 1\n".into()));
    for (number, holder) in [(1, "ada"), (2, "ada"), (3, "kai"), (4, "kai"), (5, "ada")] {
        case.tell(number, holder, 1, 3600, until).await;
    }
    let ended = EventType::ActivityTaskFailed;
    case.reached(ALLOCATION_ID, ended, 1, until).await;
    let asked = named(&[("ada", "serving"), ("kai", "serving"), ("1", "asked")]);
    let given_up = |out: &Value| leads(out) == asked && opened(out, "lay").is_empty();
    let (text, out) = case.read_until(until, given_up).await;
    assert_eq!(out.get("instructions"), None, "{text}");
    let stood = fs::read_to_string(case.path("for-leads/leads/1/ask.md")).expect("read the file");
    assert_eq!(stood, "another text\n");
    let events = within(until, case.history(ALLOCATION_ID)).await;
    assert_eq!(count(&events, EventType::ActivityTaskScheduled), 1);
    while !case
        .log("worker")
        .contains("a lead's instruction was not laid at attempt 1: ")
    {
        assert!(Instant::now() < until, "the worker said nothing in time");
        tokio::time::sleep(POLL).await;
    }
}

/// Two runs that start from a carried record with a move open, as one behind a turn does. The first
/// task of one brings a change that takes the key's limits away: the move stays unsettled in the
/// read-out and is not sent. The other's brings nothing, and stands behind the deadline of each
/// duty that the record counts: the move goes with its duty, and is not sent either. Rejects a
/// driver that starts what the carried record names ahead of its first task's events and
/// deadlines, which sends a move under limits that the factory has withdrawn.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_carried_move_is_not_sent_where_its_first_task_ends_its_ground() {
    for overdue in [false, true] {
        let name = if overdue {
            "carried-overdue"
        } else {
            "carried-ungranted"
        };
        let mut case = Case::allocating(name).await;
        let until = Instant::now() + BOUND;
        let path = case.path("limits.json").display().to_string();
        let lasts = if overdue { 1 } else { 3600 };
        let tells = [("ada", 1), ("ada", 2), ("ada", 3), ("kai", 4)];
        let mut events = vec![Event::Change {
            path: path.clone(),
            text: LIMITS.to_owned(),
            expect: 0,
        }];
        events.extend(tells.map(|(holder, n)| Event::Tell(told(n, holder, 1, lasts))));
        let record = record::task(Record::default(), events, SystemTime::now());
        let moves = record::open(&record).into_iter();
        assert_eq!(moves.filter(|o| matches!(o, Open::Move(_))).count(), 1);
        let input = payload(record.carry().to_string());
        let options = WorkflowStartOptions::new(ALLOCATION_QUEUE, ALLOCATION_ID).build();
        if overdue {
            let started = case.client.start_workflow(Allocation::run, input, options);
            within(until, started).await.expect("start the carried run");
            tokio::time::sleep(Duration::from_secs(2)).await;
        } else {
            let none = r#"{"version": 0, "instructions": "for-leads", "limits": []}"#;
            let change = serde_json::json!({ "path": path, "text": none, "expect": 1 });
            let change = payload(change.to_string());
            let started = case.client.signal_with_start_workflow(
                Allocation::run,
                input,
                Allocation::change,
                change,
                options,
            );
            within(until, started).await.expect("start the carried run");
        }
        case.start_worker();
        let (_, out) = case.read_until(until, |_| true).await;
        let version = if overdue { 1 } else { 2 };
        let stood = (&out["allocation_version"], opened(&out, "move").len());
        assert_eq!(
            stood,
            (&Value::from(version), usize::from(!overdue)),
            "{name}"
        );
        assert_eq!(sent(&case.quiet(until).await), [], "{name}");
    }
}

/// A move sent again behind an unknown end, read at the target. The tell of a third duty at `ada`
/// has the allocation move the real one there, whose workflow task the case holds by a poll that
/// it never answers: the move's activity runs on with no outcome, and there the worker is killed.
/// The engine ends that attempt at its 15 seconds, and the next worker sends the move again, which
/// the allocation's history holds no sooner than 15 seconds behind the first sending. Its
/// duty takes one version by it and the target one change. Rejects a driver that drops a move of
/// unknown end or reads it as refused, a second sending that is a second transfer, and an attempt
/// that is given less than the 15 seconds of issue #111, behind which the move is sent again
/// sooner.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_move_of_unknown_end_is_sent_again_and_moves_its_duty_once() {
    let own = request("move-sent-again", 60, 120);
    let holding = HOLDING.replace("= 3 ]", "= 2 ]");
    let mut case = Case::new(Some(&own), Some(&holding)).await;
    let until = Instant::now() + BOUND;
    case.dir.write("limits.json", LIMITS);
    case.allocated("change", "limits.json", 0, until).await;
    case.tell(1, "ada", 1, 3600, until).await;
    case.tell(2, "kai", 1, 3600, until).await;
    let mut request = case.duty(HELD, "ada", true);
    case.accepted(HELD, until).await;
    case.idle_at(HELD, "ada", 1, until).await;
    while !rests(&within(until, case.history(HELD)).await) {}
    drop(case.worker.take());
    case.answer_as(HELD, "lin", 1, until).await;
    let mut poll = PollWorkflowTaskQueueRequest::default();
    poll.namespace.clone_from(&case.namespace);
    poll.task_queue.get_or_insert_default().name = TASK_QUEUE.to_owned();
    let mut client = case.client.clone();
    let task = client.poll_workflow_task_queue(tonic::Request::new(poll));
    let task = within(until, task).await.expect("a task").into_inner();
    assert_eq!(task.workflow_execution.expect("its run").workflow_id, HELD);
    case.tell(3, "ada", 1, 3600, until).await;
    case.start_worker();
    let transfer = ActivityDefinition::name(&LeadActivities::transfer);
    let sending = || within(until, attempt(&case, ALLOCATION_ID, transfer));
    while sending().await != Some((1, true)) {}
    drop(case.worker.take());
    case.start_worker();
    let scheduled = EventType::ActivityTaskScheduled;
    case.reached(ALLOCATION_ID, scheduled, 2, until).await;
    case.dir.write("go", "");
    case.idle_at(HELD, "kai", 2, until).await;
    case.answer_as(HELD, "kai", 2, until).await;
    assert!(request.wait(until).await.success());
    let own = case.own(HELD, until).await;
    let versions = own["versions"].as_array().expect("the versions").iter();
    assert_eq!(versions.filter(|v| v["cause"] == "transfer").count(), 1);
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(HELD)));
    let events = within(until, case.history(ALLOCATION_ID)).await;
    let taken = (HELD.to_owned(), 2, "kai".to_owned());
    assert_eq!(sent(&events), [taken.clone(), taken]);
    assert_eq!(count(&events, EventType::ActivityTaskTimedOut), 1);
    assert_eq!(count(&events, EventType::ActivityTaskCompleted), 1);
    let sendings = events
        .iter()
        .filter(|e| e.event_type() == EventType::ActivityTaskScheduled);
    let at: Vec<SystemTime> = sendings.map(time_of).collect();
    let apart = at[1].duration_since(at[0]).expect("the history's order");
    assert!(apart >= Duration::from_secs(15), "sent again {apart:?} on");
}
