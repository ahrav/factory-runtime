//! The stopped holder (issue #106, case 1): the allocation's counts are read out while nothing is
//! ever sent in one holder's name, and stand equal to a tally of the duties' own records, also
//! behind a transfer over an open application and behind a turn of the allocation's history. The
//! duties of the case run in one namespace on one worker, in one directory, each from a request
//! file of its own. The expectations come from the duties' own `record` read-outs, by the table
//! [`word`] writes by hand, from the histories, and from the ticket.

use super::allocation::{limits, within};
use super::driver::count;
use super::*;
use factory_runtime::update::record::{Summary, WorkState};
use factory_runtime::workflow::{Allocation, ALLOCATION_ID};
use serde_json::Value;
use std::collections::BTreeMap;
use temporalio_client::{WorkflowCancelOptions, WorkflowExecutionInfo, WorkflowHandle};
use temporalio_common::protos::temporal::api::enums::v1::WorkflowTaskFailedCause;

/// The bound of the case, the ticket's.
const BOUND: Duration = Duration::from_secs(30);

/// The duty whose application, and each install behind it, the made applier holds open.
const HELD: &str = "held-duty";

/// A made applier: an instruction of [`HELD`] waits for the file `go`, 30 seconds at most, and
/// then, as every other one at once, runs the shipped applier.
const HOLDING: &str = "#!/bin/sh
i=0
while [ \"$(sed -n 's/^- request: //p' \"$1\")\" = held-duty ] && [ ! -e go ] && [ $i -lt 600 ]; do
    sleep 0.05
    i=$((i + 1))
done
exec sh \"$(dirname \"$0\")/apply.sh\" \"$@\"
";

/// The word of a duty's own record, read out: the first that holds, by hand from the
/// specification's D7 as its comments correct it. An action on the target open, a close's among
/// them, is active; the runtime's own step toward the holder owed, a laying or the resolution, is
/// queued; the holder's answer awaited is idle; timers alone are blocked; a closed duty has none.
fn word(record: &Value) -> Option<&'static str> {
    if record["state"] == "closed" {
        return None;
    }
    let open = record["open"].as_array().expect("what stands open");
    let any = |kinds: &[&str]| open.iter().any(|o| kinds.iter().any(|k| o["kind"] == *k));
    Some(if any(&["install", "apply", "verify"]) {
        "active"
    } else if any(&["lay", "resolve"]) {
        "queued"
    } else if any(&["answer"]) {
        "idle"
    } else {
        "blocked"
    })
}

/// Open duties counted by their holder and their word.
pub(super) type Counts = BTreeMap<(String, &'static str), u64>;

/// The counts that an allocation's read-out states of the key `reports`, `board`, its zeros left
/// out; the read-out names no other key.
pub(super) fn counted(read_out: &str) -> Counts {
    let out: Value = serde_json::from_str(read_out).expect("the read-out is one JSON object");
    let actual = out["actual"].as_array().expect("the actual counts");
    let [key] = actual.as_slice() else {
        panic!("the read-out counts another key: {out}");
    };
    assert_eq!(
        (&key["scope"], &key["responsibility"]),
        (&"reports".into(), &"board".into())
    );
    let mut counts = Counts::new();
    for held in key["holders"].as_array().expect("the holders") {
        let holder = held["holder"].as_str().expect("a holder").to_owned();
        for word in ["active", "queued", "idle", "blocked"] {
            let count = held[word].as_u64().expect("a count");
            let twice = counts.insert((holder.clone(), word), count);
            assert_eq!(twice, None, "{holder} stands twice: {out}");
        }
    }
    counts.retain(|_, count| *count > 0);
    counts
}

pub(super) fn counts(entries: &[(&str, &'static str, u64)]) -> Counts {
    let entry = |&(holder, word, count): &(&str, _, _)| ((holder.to_owned(), word), count);
    entries.iter().map(entry).collect()
}

/// The summaries that the duty of the history `events` sent to the allocation, in their order.
fn tells(events: &[HistoryEvent]) -> Vec<Summary> {
    let sent = events.iter().filter_map(|event| match &event.attributes {
        Some(Attributes::SignalExternalWorkflowExecutionInitiatedEventAttributes(sent)) => {
            Some(sent)
        }
        _ => None,
    });
    sent.map(|sent| {
        let target = sent.workflow_execution.as_ref().expect("a target");
        assert_eq!(
            (target.workflow_id.as_str(), target.run_id.as_str()),
            (ALLOCATION_ID, "")
        );
        let payload = &sent.input.as_ref().expect("an input").payloads[0];
        serde_json::from_slice(&payload.data).expect("a summary")
    })
    .collect()
}

/// The activities that the task of each tell of the history `events` scheduled, by name, in the
/// tells' order: a command's event names the task that gave it.
fn beside(events: &[HistoryEvent]) -> Vec<Vec<&str>> {
    fn scheduled(event: &HistoryEvent) -> Option<(i64, &str)> {
        let Some(Attributes::ActivityTaskScheduledEventAttributes(scheduled)) = &event.attributes
        else {
            return None;
        };
        let kind = scheduled
            .activity_type
            .as_ref()
            .expect("an activity's name");
        Some((scheduled.workflow_task_completed_event_id, &kind.name))
    }
    let tasks = events.iter().filter_map(|event| match &event.attributes {
        Some(Attributes::SignalExternalWorkflowExecutionInitiatedEventAttributes(sent)) => {
            Some(sent.workflow_task_completed_event_id)
        }
        _ => None,
    });
    let started = |task| {
        let of_task = events.iter().filter_map(scheduled);
        let of_task = of_task.filter(|&(by, _)| by == task);
        of_task.map(|(_, name)| name).collect()
    };
    tasks.map(started).collect()
}

/// Whether each workflow task that the history `events` holds scheduled has ended.
pub(super) fn rests(events: &[HistoryEvent]) -> bool {
    use EventType::{WorkflowTaskCompleted, WorkflowTaskFailed, WorkflowTaskTimedOut};
    let ends = [
        WorkflowTaskCompleted,
        WorkflowTaskFailed,
        WorkflowTaskTimedOut,
    ];
    let ended: usize = ends.into_iter().map(|end| count(events, end)).sum();
    count(events, EventType::WorkflowTaskScheduled) == ended
}

impl Case {
    /// Starts `request` of the duty `id`, owned by `owner` with the successor `lin`, whose request
    /// says that it tells the allocation where `tells`, from a file of its own.
    pub(super) fn duty(&self, id: &str, owner: &str, tells: bool) -> Process {
        let mut text: Value = serde_json::from_str(&request(id, 60, 120)).expect("a request");
        text["owner"] = owner.into();
        text["result"] = format!("{id}-result.json").into();
        if tells {
            text["tell"] = "allocation".into();
        }
        let file = self.dir.write(&format!("{id}.json"), &text.to_string());
        let file = file.to_str().expect("a UTF-8 path");
        self.start("request", &["request", file])
    }

    /// The duty's own record, as `record` reads it out.
    pub(super) async fn own(&self, id: &str, until: Instant) -> Value {
        let (status, bytes) = self.record(id, &format!("{id}-record.json"), until).await;
        assert!(status.success(), "{id}: record ended with {status}");
        serde_json::from_slice(&bytes.expect("the record's file")).expect("one JSON object")
    }

    /// The tally of the duties' own records, each open one under its holder and its word.
    pub(super) async fn tally(&self, ids: &[&str], until: Instant) -> Counts {
        let mut counts = Counts::new();
        for id in ids {
            let own = self.own(id, until).await;
            let holder = own["holder"].as_str().expect("a holder").to_owned();
            if let Some(word) = word(&own) {
                *counts.entry((holder, word)).or_default() += 1;
            }
        }
        counts
    }

    /// Waits until the duty's own record awaits the holder's answer: the instruction's file stands
    /// ahead of the task that reads the end of its laying.
    pub(super) async fn idle(&self, id: &str, until: Instant) {
        while word(&self.own(id, until).await) != Some("idle") {
            assert!(Instant::now() < until, "{id} is not idle in time");
            tokio::time::sleep(POLL).await;
        }
    }

    /// Waits until the last tell of the duty `id` is one of which `done` holds and the engine has
    /// delivered each of its tells: a read-out waits for no tell on its way.
    pub(super) async fn told(&self, id: &str, until: Instant, done: impl Fn(&Summary) -> bool) {
        loop {
            let events = within(until, self.history(id)).await;
            let sent = tells(&events);
            assert!(sent.iter().all(|told| told.request == id), "{id}: {sent:?}");
            let delivered = count(&events, EventType::ExternalWorkflowExecutionSignaled);
            if delivered == sent.len() && sent.last().is_some_and(&done) {
                return;
            }
            assert!(
                Instant::now() < until,
                "{id}: {delivered} delivered in time of {sent:?}"
            );
            tokio::time::sleep(POLL).await;
        }
    }

    /// Hands the duty `id` from version `expect` to `to` by `transfer`, and waits until each tell
    /// that stands sent by the command's end is delivered: the task that took the transfer has
    /// completed by then, and what it told stands in its duty's history.
    async fn hand(&self, id: &str, to: &str, expect: u64, until: Instant) {
        let status = self.transfer(id, to, expect).wait(until).await;
        assert!(status.success(), "{}", self.said(to));
        self.told(id, until, |_| true).await;
    }

    /// The histories of the allocation's runs in the order of its turns, from the run `first` on.
    pub(super) async fn runs(&self, first: &str, until: Instant) -> Vec<Vec<HistoryEvent>> {
        let mut runs = Vec::new();
        let mut next = Some(first.to_owned());
        while let Some(run) = next {
            let info = WorkflowExecutionInfo::builder()
                .namespace(&self.namespace)
                .workflow_id(ALLOCATION_ID)
                .run_id(run)
                .build();
            let handle = WorkflowHandle::<_, Allocation>::new(self.client.clone(), info);
            let history = handle.fetch_history(WorkflowFetchHistoryOptions::default());
            let events = within(until, history.into_events()).await;
            let events = events.expect("read a run of the allocation");
            next = events.last().and_then(|event| match &event.attributes {
                Some(Attributes::WorkflowExecutionContinuedAsNewEventAttributes(turned)) => {
                    Some(turned.new_execution_run_id.clone())
                }
                _ => None,
            });
            runs.push(events);
        }
        runs
    }

    /// The id of the allocation's run that stands.
    pub(super) async fn current(&self, until: Instant) -> String {
        let handle = self.client.get_workflow_handle::<Allocation>(ALLOCATION_ID);
        let described = within(until, handle.describe(WorkflowDescribeOptions::default())).await;
        let described = described.expect("describe the allocation");
        described.run_id().to_owned()
    }
}

/// What the course of an ended duty gives, its id left out: the versions, the answers, each action
/// with its end, and the result.
fn course(own: &Value) -> Value {
    let of = |list: &str, names: &[&str]| -> Vec<Value> {
        let entries = own[list].as_array().cloned().unwrap_or_default();
        let named = |entry: Value| names.iter().map(|name| entry[*name].clone()).collect();
        entries.into_iter().map(named).collect()
    };
    serde_json::json!({
        "state": own["state"],
        "versions": of("versions", &["version", "holder", "cause"]),
        "answers": of("answers", &["name", "verdict"]),
        "actions": of("actions", &["kind", "version", "outcome", "found"]),
        "outcome": own["result"]["outcome"],
        "answered_by": own["result"]["answered_by"],
    })
}

/// The stopped holder. No allocation stands: a duty that tells and one whose request lacks the
/// field complete by one answer each, and their own records give one course; the first sent its
/// four summaries, by hand `queued`, `idle`, `active` and closed, each in the task that started
/// what the record named behind that change, the closed one beside the reply, to no target and
/// with no failed task but one that the engine runs again, where a tell's outcome arrives inside
/// the task that ends the duty; and the second sent nothing. The first change then starts the
/// allocation, and three duties follow that tell: two of `ada`, in whose name nothing is ever
/// sent, and one of `kai`, whose answer opens an application that the made applier holds.
///
/// Two read-outs then end at 0 with equal texts, and no history gained an event by them; they
/// count `ada` two idle and `kai` one active, as the tally of the duties' own records does. A
/// `transfer` by hand over the open application hands that duty to `ada`, and the read-out counts
/// it there, as the tally does. Further transfers, each told, to `kai` and back pass the engine's
/// suggestion, and once the first run has ended continued as new, a read-out of the next run
/// equals the one ahead of the turn, with the three duties open. A duty of `ada` is then handed to
/// `kai`: its tell reaches the next run, and the counts of the holders follow. A cancel request,
/// which is taken as the request's deadline, then ends that duty, and its last tell, sent in the
/// task that took the request, reaches the run as well.
///
/// Rejects a duty that waits on its tell, which starts the application and the reply a task
/// behind the tell, or fails by it, a closed summary told behind the reply, in the task that
/// ends the duty, where the engine drops the signal, a tell sent by a duty whose request lacks
/// the field, a tell sent from the run loop for its own step alone, which leaves the transfer
/// that the handler took untold and counts the duty at `kai`, a tell lost to a cancel request, a
/// read-out that needs the stopped holder or writes an event, a history that never turns, and a
/// turn that drops a duty, a lead or the limits. The case prints the engine's count of the
/// allocation's events at each of its read-outs.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn the_counts_are_read_out_while_a_holder_is_stopped() {
    let until = Instant::now() + BOUND;
    let own = request("stopped-holder", 60, 120);
    let case = Case::new(Some(&own), Some(HOLDING)).await;

    let ids = ["telling-duty", "silent-duty"];
    let mut alone =
        [(ids[0], true), (ids[1], false)].map(|(id, tells)| case.duty(id, "noor", tells));
    for id in ids {
        case.instruction(id, "noor", until).await;
        case.idle(id, until).await;
        case.answer_as(id, "noor", 1, until).await;
    }
    for request in &mut alone {
        let status = request.wait(until).await;
        assert!(status.success(), "request ended with {status}");
    }
    let [telling, silent] = [case.own(ids[0], until).await, case.own(ids[1], until).await];
    assert_eq!(telling["result"]["outcome"], "completed", "{telling}");
    assert_eq!(course(&telling), course(&silent));
    let events = within(until, case.history(ids[0])).await;
    let told: Vec<_> = (tells(&events).into_iter())
        .map(|s| (s.number, s.authority_version, s.work_state))
        .collect();
    let (queued, idle) = (Some(WorkState::Queued), Some(WorkState::Idle));
    let active = Some(WorkState::Active);
    let by_hand = [(1, 1, queued), (2, 1, idle), (3, 1, active), (4, 1, None)];
    assert_eq!(told, by_hand);
    // Each tell stands in the task that started what the record named behind the change, by hand:
    // the laying, nothing while the answer is awaited, the application, and the reply.
    let [laying, application, reply] = [
        ActivityDefinition::name(&Activities::assign),
        ActivityDefinition::name(&Activities::apply),
        ActivityDefinition::name(&Activities::reply),
    ];
    let by_hand = [vec![laying], vec![], vec![application], vec![reply]];
    assert_eq!(beside(&events), by_hand);
    let delivered = EventType::ExternalWorkflowExecutionSignaled;
    assert_eq!(count(&events, delivered), 0);
    let mut failed = events.iter().filter_map(|event| match &event.attributes {
        Some(Attributes::WorkflowTaskFailedEventAttributes(failed)) => Some(failed.cause()),
        _ => None,
    });
    let again = WorkflowTaskFailedCause::UnhandledCommand;
    assert!(failed.all(|cause| cause == again), "{events:?}");
    let sent = EventType::SignalExternalWorkflowExecutionInitiated;
    let events = within(until, case.history(ids[1])).await;
    assert_eq!(count(&events, sent), 0);
    let none = "factory-runtime: no allocation stands\n";
    let ahead = case.allocation("allocation-ahead", until).await;
    assert_eq!(ahead, (1, none.into()));

    case.dir.write("limits.json", &limits("first", (2, 4, 60)));
    let changed = case.allocated("change", "limits.json", 0, until).await;
    assert_eq!(changed, (0, "allocation: version 1\n".into()));
    let first = case.current(until).await;
    let ids = ["idle-1", "idle-2", HELD];
    let _open = [(ids[0], "ada"), (ids[1], "ada"), (HELD, "kai")]
        .map(|(id, owner)| case.duty(id, owner, true));
    case.instruction(HELD, "kai", until).await;
    case.idle(HELD, until).await;
    case.answer_as(HELD, "kai", 1, until).await;
    for (id, state) in [(ids[0], idle), (ids[1], idle), (HELD, active)] {
        case.told(id, until, |s| s.work_state == state).await;
    }

    // Each history's count of events once no workflow task of the case stands open.
    let lengths = async || loop {
        let mut histories = Vec::new();
        for id in ids {
            histories.push(within(until, case.history(id)).await);
        }
        histories.extend(case.runs(&first, until).await);
        if histories.iter().all(|events| rests(events)) {
            break histories.iter().map(Vec::len).collect::<Vec<usize>>();
        }
        tokio::time::sleep(POLL).await;
    };
    let stood = lengths().await;
    let read = case.read_out("allocation", until).await;
    let again = case.read_out("allocation", until).await;
    assert_eq!(read, again, "two read-outs with no event between them");
    assert_eq!(lengths().await, stood, "a read-out wrote an event");
    let by_hand = counts(&[("ada", "idle", 2), ("kai", "active", 1)]);
    assert_eq!(counted(&read), by_hand);
    assert_eq!(case.tally(&ids, until).await, by_hand);
    println!(
        "the allocation's events at the first read-outs: {}",
        stood[ids.len()]
    );

    case.hand(HELD, "ada", 1, until).await;
    let ahead = case.read_out("allocation", until).await;
    let by_hand = counts(&[("ada", "idle", 2), ("ada", "active", 1)]);
    assert_eq!(counted(&ahead), by_hand);
    assert_eq!(case.tally(&ids, until).await, by_hand);
    let stood = case.runs(&first, until).await;
    assert_eq!(stood.len(), 1, "the history turned ahead of the read-out");
    println!(
        "the allocation's events ahead of the turn: {}",
        stood[0].len()
    );

    let mut version = 2;
    let runs = loop {
        case.hand(HELD, "kai", version, until).await;
        case.hand(HELD, "ada", version + 1, until).await;
        version += 2;
        let runs = case.runs(&first, until).await;
        if runs.len() > 1 {
            break runs;
        }
    };
    let behind = case.read_out("allocation", until).await;
    assert_eq!(behind, ahead, "the read-outs on the two sides of the turn");
    assert_eq!(case.tally(&ids, until).await, by_hand);
    let events: Vec<usize> = runs.iter().map(Vec::len).collect();
    let turns = runs.len() - 1;
    println!("turns: {turns}; the events of the runs behind them: {events:?}");

    case.hand(ids[1], "kai", 1, until).await;
    let holders = async || {
        let read = case.read_out("allocation", until).await;
        let mut holders: BTreeMap<String, u64> = BTreeMap::new();
        for ((holder, _), count) in counted(&read) {
            *holders.entry(holder).or_default() += count;
        }
        holders
    };
    assert_eq!(
        holders().await,
        [("ada".to_owned(), 2), ("kai".to_owned(), 1)].into()
    );
    let duty = case.client.get_workflow_handle::<TargetUpdate>(ids[1]);
    let cancel = duty.cancel(WorkflowCancelOptions::builder().build());
    within(until, cancel)
        .await
        .expect("send the cancel request");
    case.told(ids[1], until, |s| s.work_state.is_none()).await;
    assert_eq!(holders().await, [("ada".to_owned(), 2)].into());
    case.dir.write("go", "");
    case.names_none();
}
