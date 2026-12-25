//! The three two-build cases (docs/VERIFICATION.md, "Replay across two builds", which states their
//! schedules): one schedule each, run side by side, each run in its own namespace and directory.
//! `./check.sh` hands the cases a copy of the earlier build's program in
//! `FACTORY_RUNTIME_REPLAY_PROGRAM`; with it the runs of a case are each build alone and the two
//! crossings, in which the first worker, `request` and each command ahead of the stop are one
//! build's and the second worker and its answer the other's. With none the head runs alone.

use super::*;
use driver::history;
use futures::FutureExt;
use list::{Entry, Row};
use std::panic::AssertUnwindSafe;
use temporalio_client::grpc::WorkflowService;
use temporalio_client::tonic;
use temporalio_common::protos::temporal::api::common::v1::WorkflowExecution;
use temporalio_common::protos::temporal::api::enums::v1::TaskQueueKind;
use temporalio_common::protos::temporal::api::history::v1::WorkflowTaskCompletedEventAttributes;
use temporalio_common::protos::temporal::api::workflowservice::v1::ResetStickyTaskQueueRequest;

/// The variable that names the earlier build's program.
pub(super) const EARLIER: &str = "FACTORY_RUNTIME_REPLAY_PROGRAM";

/// The name of the first answer, neither the owner's nor the successor's.
const STRANGER: &str = "noor";

/// The shipped request's owner.
const OWNER: &str = "ada";

const WORKER: [&str; 5] = [
    "worker",
    "--apply",
    "sh apply.sh",
    "--verify",
    "sh verify.sh",
];

/// What a run ended with: its result's text as [`compared`] reads it, and its history's rows and
/// list.
struct Ran {
    id: &'static str,
    result: String,
    rows: Vec<Row>,
    list: Vec<Entry>,
}

/// The first failed or timed-out workflow task of `events`, by its attributes or by its event's
/// kind: with a failed task's cause and message or a timed-out task's kind of timeout, or, where
/// the event holds no such attributes, its kind alone.
pub(super) fn failed_task(events: &[HistoryEvent]) -> Option<String> {
    events.iter().find_map(|event| {
        let at = event.event_id;
        match &event.attributes {
            Some(Attributes::WorkflowTaskFailedEventAttributes(failed)) => {
                let cause = failed.cause().as_str_name();
                let message = failed.failure.as_ref().map_or("", |f| f.message.as_str());
                Some(format!(
                    "the workflow task of event {at} failed, {cause}: {message}"
                ))
            }
            Some(Attributes::WorkflowTaskTimedOutEventAttributes(timed_out)) => {
                let kind = timed_out.timeout_type().as_str_name();
                Some(format!("the workflow task of event {at} timed out, {kind}"))
            }
            _ => match event.event_type() {
                kind @ (EventType::WorkflowTaskFailed | EventType::WorkflowTaskTimedOut) => {
                    let kind = kind.as_str_name();
                    Some(format!(
                        "the workflow task of event {at} ended as {kind} with no such attributes"
                    ))
                }
                _ => None,
            },
        }
    })
}

/// Rejects a gate that reads a failed or a timed-out workflow task by its attributes alone,
/// under which such an event with none, or with another event's, reads as no failure.
#[test]
fn a_failed_workflow_task_is_counted_by_its_events_kind() {
    for kind in [
        EventType::WorkflowTaskFailed,
        EventType::WorkflowTaskTimedOut,
    ] {
        let other = Attributes::WorkflowTaskCompletedEventAttributes(Default::default());
        for attributes in [None, Some(other)] {
            let started = HistoryEvent {
                event_id: 3,
                event_type: EventType::WorkflowTaskStarted as i32,
                ..Default::default()
            };
            let ended = HistoryEvent {
                event_id: 4,
                event_type: kind as i32,
                attributes,
                ..Default::default()
            };
            let read = failed_task(&[started, ended]).unwrap_or_default();
            assert!(
                read.contains("the workflow task of event 4"),
                "{kind:?}: {read:?}"
            );
        }
    }
}

/// Reads the update's history once, and fails the run at its first failed or timed-out workflow
/// task, with the history's rows.
pub(super) async fn checked(case: &Case, id: &str) -> Vec<HistoryEvent> {
    let events = history(case, id).await;
    if let Some(failed) = failed_task(&events) {
        panic!("{id}: {failed}; the rows:\n{:#?}", list::rows(&events));
    }
    events
}

/// Reads the update's history until `done` holds of it, and returns it; the run fails as
/// [`checked`] says, and where `done` does not hold at `until`, with `what` and the rows named.
async fn watch(
    case: &Case,
    id: &str,
    what: &str,
    until: Instant,
    done: impl Fn(&[HistoryEvent]) -> bool,
) -> Vec<HistoryEvent> {
    loop {
        let events = checked(case, id).await;
        if done(&events) {
            return events;
        }
        assert!(
            Instant::now() < until,
            "{id}: {what} did not come in time; the rows:\n{:#?}",
            list::rows(&events)
        );
        tokio::time::sleep(POLL).await;
    }
}

/// Whether the workflow has completed the task that took the end of the owner's laying, the
/// update's first activity.
fn laid(events: &[HistoryEvent]) -> bool {
    let kind = |at: usize| events[at].event_type();
    let laid = (0..events.len()).find(|&at| kind(at) == EventType::ActivityTaskCompleted);
    laid.is_some_and(|laid| {
        (laid..events.len()).any(|at| kind(at) == EventType::WorkflowTaskCompleted)
    })
}

/// Whether the history holds a signal and ends in a completed workflow task. The server writes a
/// signal that reaches a running task behind that task's completion, so such a history holds no
/// signal that a task has not taken, and the worker holds no task.
fn taken(events: &[HistoryEvent]) -> bool {
    let signaled =
        |event: &HistoryEvent| event.event_type() == EventType::WorkflowExecutionSignaled;
    let ends =
        events.last().map(HistoryEvent::event_type) == Some(EventType::WorkflowTaskCompleted);
    ends && events.iter().any(signaled)
}

/// The process id of the worker that completed each workflow task of `events`, in their order. A
/// worker names itself to the engine as its process id, `@` and its host. A completed task with no
/// attributes of its kind, or by a worker of no host, fails the reading.
pub(super) fn completed_by(events: &[HistoryEvent]) -> Vec<&str> {
    let tasks = events.iter().filter_map(|event| match &event.attributes {
        Some(Attributes::WorkflowTaskCompletedEventAttributes(completed)) => {
            let at = event.event_id;
            let identity = &completed.identity;
            match identity.split_once('@') {
                Some((worker, host)) if !host.is_empty() => Some(worker),
                _ => panic!("the completed task of event {at} is by {identity:?}"),
            }
        }
        _ if event.event_type() == EventType::WorkflowTaskCompleted => {
            panic!(
                "the completed task of event {} has no attributes of its kind",
                event.event_id
            )
        }
        _ => None,
    });
    tasks.collect()
}

/// Whether the first of `ids` completed each workflow task of `events` ahead of the event at
/// `stopped` and the second each behind it, one or more on each side.
fn parted(events: &[HistoryEvent], stopped: usize, ids: &[String; 2]) -> bool {
    let (ahead, behind) = events.split_at(stopped);
    [ahead, behind].iter().zip(ids).all(|(side, id)| {
        let workers = completed_by(side);
        !workers.is_empty() && workers.iter().all(|worker| worker == id)
    })
}

/// Rejects a reading that passes over a completed workflow task with no attributes, under which
/// such a task reads as no task, and the tasks behind it as their neighbours'.
#[test]
#[should_panic(expected = "the completed task of event 4 has no attributes")]
fn a_completed_task_with_no_attributes_fails_the_reading() {
    let event = HistoryEvent {
        event_id: 4,
        event_type: EventType::WorkflowTaskCompleted as i32,
        ..Default::default()
    };
    completed_by(&[event]);
}

/// The completed workflow task of event 4 by the worker `identity`.
fn completed(identity: &str) -> HistoryEvent {
    HistoryEvent {
        event_id: 4,
        event_type: EventType::WorkflowTaskCompleted as i32,
        attributes: Some(Attributes::WorkflowTaskCompletedEventAttributes(
            WorkflowTaskCompletedEventAttributes {
                identity: identity.to_owned(),
                ..Default::default()
            },
        )),
        ..Default::default()
    }
}

/// Rejects a reading that passes over a completed workflow task with another event's attributes,
/// and one that takes a bare process id for a worker's name.
#[test]
fn a_completed_task_of_other_attributes_or_of_no_host_fails_the_reading() {
    let mut other = completed("7@host");
    assert_eq!(completed_by(std::slice::from_ref(&other)), ["7"]);
    let started = Attributes::WorkflowTaskStartedEventAttributes(Default::default());
    other.attributes = Some(started);
    for (event, fails) in [
        (other, "event 4 has no attributes of its kind"),
        (completed("7"), "event 4 is by \"7\""),
        (completed("7@"), "event 4 is by \"7@\""),
    ] {
        let read = std::panic::catch_unwind(|| completed_by(&[event]).len());
        let failed = read.expect_err(fails).downcast::<String>();
        assert!(failed.is_ok_and(|failed| failed.contains(fails)), "{fails}");
    }
}

/// Rejects a comparison that holds where one side of the stop completed no task, under which a
/// crossing replays nothing, and one that reads one side alone.
#[test]
fn each_side_of_the_stop_completes_a_task_by_its_own_worker() {
    let ids = ["7", "8"].map(str::to_owned);
    let holds = |workers: [&str; 2], stopped| parted(&workers.map(completed), stopped, &ids);
    let (first, second) = ("7@host", "8@host");
    assert!(holds([first, second], 1));
    for (one, stopped) in [(first, 2), (second, 0), (first, 1), (second, 1)] {
        assert!(!holds([one, one], stopped), "{one} alone, {stopped}");
    }
}

/// Resets the update's sticky task queue through the client, so that the server hands the next
/// task to the workflow's own queue with the whole history, at once and not behind the timeout
/// of a task on the killed worker's queue.
pub(super) async fn reset(case: &Case, id: &str) {
    let request = ResetStickyTaskQueueRequest {
        namespace: case.namespace.clone(),
        execution: Some(WorkflowExecution {
            workflow_id: id.to_owned(),
            ..Default::default()
        }),
    };
    case.client
        .clone()
        .reset_sticky_task_queue(tonic::Request::new(request))
        .await
        .unwrap_or_else(|e| panic!("{id}: reset the sticky task queue: {e}"));
}

/// Runs `program`'s `answer` once in the name `name`, and fails the run where it does not end at
/// status 0 by `until`.
pub(super) async fn answer(case: &Case, program: &Path, id: &str, name: &str, until: Instant) {
    let args = ["answer", "--request", id, "--as", name];
    let log = format!("answer-{name}");
    let mut answer = Process::start(program, &log, case.dir.path(), &case.namespace, &args);
    let status = answer.wait(until).await;
    assert!(
        status.success(),
        "{id}: the answer as {name} ended with {status}"
    );
}

/// One run of the schedule for the update `id`: `first` carries it to the stranger's answer,
/// `second` to its result. Each wait ends at the latest at the request's duty deadline from its
/// start, ahead of which the owner answers.
async fn run(id: &'static str, first: &Path, second: &Path) -> Ran {
    let shipped = fs::read_to_string(example("request.json")).expect("read the shipped request");
    let text = shipped.replace("\"dashboard-update-1\"", &format!("\"{id}\""));
    assert_ne!(text, shipped, "the shipped request has another id");
    let case = Case::without_worker(Some(&text), None).await;
    let start = |program: &Path, name: &str, args: &[&str]| {
        Process::start(program, name, case.dir.path(), &case.namespace, args)
    };
    let file = case.path("request.json");
    let file = file.to_str().expect("a UTF-8 path");
    let (duty, _) = case.deadlines();

    let first_worker = start(first, "worker-1", &WORKER);
    let first_id = first_worker.child.id().to_string();
    let started = Instant::now();
    let request = start(first, "request", &["request", file]);
    let until = started + duty;
    case.wait_for(&format!("assignments/{OWNER}/{id}.md"), until)
        .await;
    watch(&case, id, "the task behind the laying's end", until, laid).await;
    answer(&case, first, id, STRANGER, until).await;
    let what = "a completed task behind the third name's answer";
    let stopped = watch(&case, id, what, until, taken).await.len();
    // The drop kills the worker by SIGKILL and reaps it.
    drop(first_worker);
    reset(&case, id).await;
    let second_worker = start(second, "worker-2", &WORKER);
    let second_id = second_worker.child.id().to_string();
    answer(&case, second, id, OWNER, until).await;
    let ids = [first_id, second_id];
    ended(&case, id, request, stopped, ids, OWNER, until).await
}

/// Waits for the end of `request`, which started the update `id`, behind the counted answer in
/// the name `name`, and holds what each run of a case shows: the history held `stopped` events at
/// the stop, and the two ids are the process ids of the first worker and of the second.
async fn ended(
    case: &Case,
    id: &'static str,
    mut request: Process,
    stopped: usize,
    ids: [String; 2],
    name: &str,
    until: Instant,
) -> Ran {
    let status = loop {
        let events = checked(case, id).await;
        if let Some(status) = request.child.try_wait().expect("look at request") {
            break status;
        }
        let rows = list::rows(&events);
        assert!(
            Instant::now() < until,
            "{id}: request did not end in time; the rows:\n{rows:#?}"
        );
        tokio::time::sleep(POLL).await;
    };

    let events = checked(case, id).await;
    let rows = list::rows(&events);
    assert!(
        status.success(),
        "{id}: request ended with {status}; the rows:\n{rows:#?}"
    );
    let behind = events[stopped..]
        .iter()
        .find_map(|event| match &event.attributes {
            Some(Attributes::WorkflowTaskScheduledEventAttributes(scheduled)) => {
                scheduled.task_queue.clone()
            }
            _ => None,
        });
    let behind = behind
        .as_ref()
        .map(|queue| (queue.name.as_str(), queue.kind()));
    assert_eq!(
        behind,
        Some((TASK_QUEUE, TaskQueueKind::Normal)),
        "{id}: the first task behind the stop went to another queue; the rows:\n{rows:#?}"
    );
    assert!(
        parted(&events, stopped, &ids),
        "{id}: the process ids {:?} of the workers that completed the workflow tasks, against \
         {ids:?}, the first for each task ahead of the stop at event {stopped} and the second for \
         each behind it, one or more on each side; the rows:\n{rows:#?}",
        completed_by(&events)
    );
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed, "{id}");
    assert_eq!(result.answered_by.as_deref(), Some(name), "{id}");
    let text = fs::read_to_string(case.path("result.json")).expect("read the result");
    let result = compared(&text, case.dir.path(), id).unwrap_or_else(|e| panic!("{id}: {e}"));
    let list = list::list(&rows).unwrap_or_else(|e| panic!("{id}: {e}; the rows:\n{rows:#?}"));
    Ran {
        id,
        result,
        rows,
        list,
    }
}

/// The result `text` of the update `id` in `directory` as two runs' are compared: its id and its
/// run's directory each taken out at the first place alone, so one that stands at a wrong place
/// parts the two, and what follows the directory left as it stands. Fails where the evidence is no
/// file under that directory by a path with no `..`.
fn compared(text: &str, directory: &Path, id: &str) -> Result<String, String> {
    let own = format!("{}/runs/{id}/", directory.display());
    let value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let evidence = value["evidence"].as_str().unwrap_or_default();
    let within = |rest: &str| !rest.split('/').any(|part| part == "..");
    let file = fs::symlink_metadata(evidence).is_ok_and(|evidence| evidence.is_file());
    if !(file && evidence.strip_prefix(&own).is_some_and(within)) {
        return Err(format!("the evidence {evidence:?} is no file of its run"));
    }
    let text = text.replacen(&format!("\"{id}\""), "", 1);
    Ok(text.replacen(&own, "", 1))
}

/// Rejects a comparison that takes the evidence for the run's by the start of its path, and one
/// that takes the directory and the id out wherever they stand.
#[test]
fn a_results_evidence_is_a_file_of_its_run_compared_as_it_stands() {
    let dir = TempDir::new();
    let at = dir.path().display();
    let read = |id: &str, name: &str, evidence: &str| {
        let text = format!(
            "{{\"id\": \"{id}\", \"answered_by\": \"{name}\", \
             \"evidence\": \"{at}/runs/{id}/{evidence}\"}}"
        );
        compared(&text, dir.path(), id)
    };
    for file in ["one/read.md", "one/one.md", "two/read.md", "two/two.md"] {
        fs::create_dir_all(dir.path().join("runs").join(&file[..3])).expect("create a run");
        dir.write(&format!("runs/{file}"), "");
    }
    let one = read("one", "ada", "read.md").expect("the first result reads");
    assert_eq!(read("two", "ada", "read.md").as_ref(), Ok(&one));
    for outside in ["../two/read.md", "../one/read.md", "none.md", ""] {
        read("one", "ada", outside).expect_err(outside);
    }
    let own = read("one", "ada", "one.md").expect("a file named by the id reads");
    assert_ne!(read("two", "ada", "two.md").expect("it reads"), own);
    // Each result holds its id, or its run's directory, at a second place as well.
    let twice = |id: &str| {
        let names = [id.to_owned(), format!("{at}/runs/{id}/")];
        names.map(|name| read(id, &name, "read.md").expect("it reads"))
    };
    for (one, two) in twice("one").iter().zip(twice("two")) {
        assert_ne!(*one, two);
    }
}

/// The runs of a two-build case, each as its id, the program of its first worker, of `request`
/// and of each command ahead of the stop, and the program of its second worker and answer: the
/// head alone and, with an earlier build's program, that build alone and the two crossings, under
/// `ids` in this order, by which [`settled`] reads the two builds' own runs.
fn pairs<'a>(
    ids: [&'static str; 4],
    head: &'a Path,
    earlier: Option<&'a Path>,
) -> Vec<(&'static str, &'a Path, &'a Path)> {
    let [alone, other, forward, back] = ids;
    let mut pairs = vec![(alone, head, head)];
    if let Some(earlier) = earlier {
        pairs.extend([
            (other, earlier, earlier),
            (forward, earlier, head),
            (back, head, earlier),
        ]);
    }
    pairs
}

/// Rejects a case whose crossing runs one build on both sides of the stop, under which no
/// history crosses, and one that lays the two builds' own runs in another order than the
/// pass-over reads them in.
#[test]
fn the_runs_are_each_build_alone_and_the_two_crossings() {
    let (head, earlier) = (Path::new("head"), Path::new("earlier"));
    let ids = ["alone", "other", "forward", "back"];
    assert_eq!(pairs(ids, head, None), [("alone", head, head)]);
    assert_eq!(
        pairs(ids, head, Some(earlier)),
        [
            ("alone", head, head),
            ("other", earlier, earlier),
            ("forward", earlier, head),
            ("back", head, earlier),
        ]
    );
}

/// V1 and V2: each run carries its update to a completed result in the owner's name, with the
/// request's line once in the target, 0 failed and 0 timed-out workflow tasks, its first task
/// behind the stop on the workflow's own queue, and each workflow task completed by the worker of
/// its side of the stop; the results are equal but for id and directory, and the lists are equal.
/// Rejects an earlier build whose commands differ in kind at one position, whose first task
/// behind the stop fails; one whose timers start in the other order, whose list reads them apart;
/// and a run whose first worker outlives the stop and takes a task behind it, under which a
/// crossing replays nothing.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_update_ends_under_the_other_build_with_its_history_replayed() {
    let head = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));
    let earlier = std::env::var_os(EARLIER).map(PathBuf::from);
    let ids = [
        "head-alone",
        "earlier-alone",
        "earlier-to-head",
        "head-to-earlier",
    ];
    let pairs = pairs(ids, head, earlier.as_deref());
    for (id, first, second) in &pairs {
        let (first, second) = (first.display(), second.display());
        println!(
            "{id}: the first worker, request and first answer of {first}; the second worker and \
             answer of {second}"
        );
    }
    let runs = pairs
        .iter()
        .map(|(id, first, second)| run(id, first, second));
    equal(&futures::future::join_all(runs).await);
}

/// Holds the results of `ran` equal but for id and directory, and their lists equal.
fn equal(ran: &[Ran]) {
    let (one, others) = ran.split_first().expect("a run");
    for other in others {
        assert_eq!(
            other.result, one.result,
            "the results of {} and {}",
            one.id, other.id
        );
        assert_eq!(
            other.list, one.list,
            "the lists of {} and {}; the rows of {}:\n{:#?}\nthe rows of {}:\n{:#?}",
            one.id, other.id, one.id, one.rows, other.id, other.rows
        );
    }
}

/// Rejects a command that hands the earlier build's program on under another name than the one
/// the case reads, or under none: the case would run the head alone and pass.
#[test]
fn the_command_hands_the_program_on_in_the_variable_the_case_reads() {
    let command = common::tree().join("check.sh");
    let command = fs::read_to_string(command).expect("read check.sh");
    let handed = format!("export {EARLIER}=$scratch/earlier-factory-runtime\n");
    assert!(
        command.contains(&handed),
        "check.sh holds no line {handed:?}"
    );
}

/// The worker of the case below: a script in front of the example's applier and of its verifier,
/// which ends the first run of each at status 1 with no evidence.
const WORKER_ONCE: [&str; 5] = [
    "worker",
    "--apply",
    "sh failed-once.sh apply.sh",
    "--verify",
    "sh failed-once.sh verify.sh",
];

/// The script in front of the example's script that its first word names: its first run for that
/// script in the case's directory leaves a mark and ends at status 1 with no evidence, and each
/// later run is the example's script.
const FAILED_ONCE: &str = "#!/bin/sh\n\
    if mkdir \"failed-once-$1\" 2>/dev/null; then\n    exit 1\nfi\n\
    exec sh \"$@\"\n";

/// Whether the history holds a failed activity and three completed ones, the owner's laying, the
/// install that passed and the third name's laying, and ends in a completed workflow task, so
/// the worker holds no task.
fn moved(events: &[HistoryEvent]) -> bool {
    let count = |kind| events.iter().filter(|e| e.event_type() == kind).count();
    let ends =
        events.last().map(HistoryEvent::event_type) == Some(EventType::WorkflowTaskCompleted);
    ends && count(EventType::ActivityTaskFailed) == 1
        && count(EventType::ActivityTaskCompleted) == 3
}

/// One run of the schedule with a failed attempt ahead of the stop, for the update `id`: under
/// `first` the duty moves to the third name by one transfer, whose install ends `failed` once
/// and passes on its next attempt, and the third name's instruction is laid; `second` carries
/// the update to its result behind that name's answer, over a read that ends `failed` once with
/// no finding and passes on its next attempt.
async fn run_behind_a_failed_install(id: &'static str, first: &Path, second: &Path) -> Ran {
    let shipped = fs::read_to_string(example("request.json")).expect("read the shipped request");
    let text = shipped.replace("\"dashboard-update-1\"", &format!("\"{id}\""));
    assert_ne!(text, shipped, "the shipped request has another id");
    let case = Case::without_worker(Some(&text), None).await;
    case.dir.write("failed-once.sh", FAILED_ONCE);
    let start = |program: &Path, name: &str, args: &[&str]| {
        Process::start(program, name, case.dir.path(), &case.namespace, args)
    };
    let file = case.path("request.json");
    let file = file.to_str().expect("a UTF-8 path");
    let (duty, _) = case.deadlines();

    let first_worker = start(first, "worker-1", &WORKER_ONCE);
    let first_id = first_worker.child.id().to_string();
    let started = Instant::now();
    let request = start(first, "request", &["request", file]);
    let until = started + duty;
    case.wait_for(&format!("assignments/{OWNER}/{id}.md"), until)
        .await;
    watch(&case, id, "the task behind the laying's end", until, laid).await;
    let args = [
        "transfer",
        "--request",
        id,
        "--to",
        STRANGER,
        "--expect",
        "1",
    ];
    let mut transfer = start(first, "transfer", &args);
    let status = transfer.wait(until).await;
    assert!(status.success(), "{id}: the transfer ended with {status}");
    case.wait_for(&format!("assignments/{STRANGER}/{id}.md"), until)
        .await;
    let what = "a completed task behind the third name's laying, with one failed install";
    let stopped = watch(&case, id, what, until, moved).await.len();
    // The drop kills the worker by SIGKILL and reaps it.
    drop(first_worker);
    reset(&case, id).await;
    let second_worker = start(second, "worker-2", &WORKER_ONCE);
    let second_id = second_worker.child.id().to_string();
    answer(&case, second, id, STRANGER, until).await;
    let ids = [first_id, second_id];
    let ran = ended(&case, id, request, stopped, ids, STRANGER, until).await;
    let parts: Vec<&str> = attempts(&ran.list).iter().map(|part| part.0).collect();
    let rows = &ran.rows;
    assert_eq!(
        parts,
        ["Activities::assign", "Activities::install", "Activities::verify"],
        "{id}: the update's first activity and the next behind each failed end, an install's ahead \
         of the stop and a read's behind it; the rows:\n{rows:#?}"
    );
    ran
}

/// The parts of `list` that its failed ends divide, each as the type of its first activity, which
/// behind a failed end is the next attempt, and the count of its timers of an attempt.
fn attempts(list: &[Entry]) -> Vec<(&str, usize)> {
    let parts = list.split(|entry| *entry == Entry::Event(EventType::ActivityTaskFailed));
    let part = parts.map(|part| {
        let activity = part.iter().find_map(|entry| match entry {
            Entry::Activity(name) => Some(name.as_str()),
            _ => None,
        });
        let timers = part.iter().filter(|e| matches!(e, Entry::Attempt(_)));
        (activity.unwrap_or_default(), timers.count())
    });
    part.collect()
}

/// Whether the lists of two builds' own runs of the schedule above tell that the earlier build
/// stands ahead of the wait between two attempts (issue 135) and the head behind it: the earlier
/// build's holds no timer of an attempt, and the head's one behind the failed install and one
/// behind the failed read.
fn parted_by_the_wait(earlier: &[Entry], head: &[Entry]) -> bool {
    let timers = |list| -> Vec<usize> { attempts(list).iter().map(|part| part.1).collect() };
    timers(earlier) == [0, 0, 0] && timers(head) == [0, 1, 1]
}

/// A list written by hand, as far as the pass-over and the comparison read one: the two
/// deadlines' timers that the update's first task starts, and `timers` timers of an attempt
/// ahead of the first failed end and behind each.
fn parts(timers: [usize; 3]) -> Vec<Entry> {
    let mut parts = timers.map(|count| vec![Entry::Attempt(1); count]);
    parts[0].splice(0..0, [Entry::Timer(120), Entry::Timer(20)]);
    parts.join(&Entry::Event(EventType::ActivityTaskFailed))
}

/// Rejects a pass-over of an earlier build that holds the wait, in whole or at either of the two
/// attempts, one for a head that has taken the wait out at either or that starts a further timer
/// of a wait, ahead of the first failed end or behind one, and one that counts the timers
/// wherever they stand or a deadline's timer among them: a new break between such two builds
/// would land unseen.
#[test]
fn the_wait_parts_two_builds_where_the_head_alone_holds_it() {
    let (none, both) = (parts([0, 0, 0]), parts([0, 1, 1]));
    assert!(parted_by_the_wait(&none, &both));
    for (earlier, head) in [
        (&both, &both),
        (&parts([0, 1, 0]), &both),
        (&parts([0, 0, 1]), &both),
        (&none, &none),
        (&none, &parts([0, 1, 0])),
        (&none, &parts([0, 0, 1])),
        (&none, &parts([0, 2, 0])),
        (&none, &parts([0, 0, 2])),
        (&none, &parts([0, 2, 1])),
        (&none, &parts([0, 1, 2])),
        (&none, &parts([2, 0, 0])),
        (&none, &parts([1, 1, 1])),
        (&both, &none),
    ] {
        assert!(!parted_by_the_wait(earlier, head), "{earlier:?} {head:?}");
    }
}

/// How the second case ends over its runs, each its id and the run where it ended well, in the
/// order of [`pairs`]. Where [`parted_by_the_wait`] holds of the two builds' own runs, which both
/// ended well, it passes over the crossings, whose ends it drops, and the comparison, and returns
/// true. Else it fails where a run did not end well, and holds the runs equal as [`equal`] does.
fn settled(ended: Vec<(&'static str, Option<Ran>)>) -> bool {
    if let [(_, Some(head)), (_, Some(earlier)), ..] = &ended[..] {
        if parted_by_the_wait(&earlier.list, &head.list) {
            return true;
        }
    }
    let failed: Vec<&str> = (ended.iter())
        .filter(|(_, ran)| ran.is_none())
        .map(|(id, _)| *id)
        .collect();
    assert!(
        failed.is_empty(),
        "the runs that did not end with a completed result and 0 failed workflow tasks: \
         {failed:?}"
    );
    let ran: Vec<Ran> = ended.into_iter().filter_map(|(_, ran)| ran).collect();
    equal(&ran);
    false
}

/// The second case's end over four runs written by hand, each none where it did not end well,
/// else its result and its timers as [`parts`] takes them. Rejects a pass-over where the earlier
/// build's own run did not end well, one wherever the two builds' lists differ, and one that
/// reads the two builds in the other order; a case that drops a run that did not end well and
/// compares the rest; and a comparison of the results alone, of the lists alone, or of every run
/// but the last.
#[test]
fn the_second_case_ends_by_its_four_runs() {
    let ids = ["head-alone", "earlier-alone", "forward", "back"];
    let ends = |runs: [Option<(&str, [usize; 3])>; 4]| {
        let ran = |id, (result, timers): (&str, _)| Ran {
            id,
            result: result.to_owned(),
            rows: Vec::new(),
            list: parts(timers),
        };
        let ended = ids.into_iter().zip(runs);
        let ended = ended.map(|(id, run)| (id, run.map(|run| ran(id, run))));
        let ended: Vec<_> = ended.collect();
        std::panic::catch_unwind(|| settled(ended))
            .map_err(|panic| panic.downcast_ref::<String>().cloned().unwrap_or_default())
    };
    let (none, both, install) = ([0, 0, 0], [0, 1, 1], [0, 1, 0]);
    let well = |timers| Some(("completed", timers));
    assert_eq!(ends([well(both), well(none), None, None]), Ok(true));
    assert_eq!(ends([well(both); 4]), Ok(false));
    for (runs, fails) in [
        (
            [well(both), None, None, None],
            r#"0 failed workflow tasks: ["earlier-alone", "forward", "back"]"#,
        ),
        (
            [well(both), well(both), None, well(both)],
            r#"0 failed workflow tasks: ["forward"]"#,
        ),
        (
            [well(install), well(both), well(install), well(both)],
            "the lists of head-alone and earlier-alone",
        ),
        (
            [well(none), well(both), well(both), well(none)],
            "the lists of head-alone and earlier-alone",
        ),
        (
            [well(both), well(both), well(both), well(install)],
            "the lists of head-alone and back",
        ),
        (
            [well(both), well(both), well(both), Some(("failed", both))],
            "the results of head-alone and back",
        ),
    ] {
        let failed = ends(runs).expect_err(fails);
        assert!(failed.contains(fails), "{failed}");
    }
}

/// V1 and V2 over a history that holds a failed attempt and the one behind it (issue 135): each
/// build's worker carries to a completed result an update that the other build's worker moved
/// to a third name, whose install ended `failed` once ahead of the stop, and whose read ends
/// `failed` once behind it; each run shows what a run of the first case does, with that name's
/// answer the counted one, and the results and the lists are equal. Rejects a pair of builds that
/// give other commands behind a failed end, an activity's schedule in the one and a timer's start
/// in the other: behind the install the second worker fails its first task behind the stop, and
/// the update then stands with no task completed, also none of its deadlines', while that worker
/// serves it; behind the read the lists part. Where [`parted_by_the_wait`] holds of the two
/// builds' own runs, the case says so in one line and passes over the crossings and the
/// comparison.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_update_behind_a_failed_install_ends_under_the_other_build() {
    let head = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));
    let earlier = std::env::var_os(EARLIER).map(PathBuf::from);
    let ids = [
        "failed-head-alone",
        "failed-earlier-alone",
        "failed-earlier-to-head",
        "failed-head-to-earlier",
    ];
    let pairs = pairs(ids, head, earlier.as_deref());
    for (id, first, second) in &pairs {
        let (first, second) = (first.display(), second.display());
        println!(
            "{id}: the first worker, request and transfer of {first}; the second worker and \
             answer of {second}"
        );
    }
    // Each run ends by itself, so a crossing that fails names itself beside the other's end.
    let runs = pairs.iter().map(|(id, first, second)| {
        AssertUnwindSafe(run_behind_a_failed_install(id, first, second)).catch_unwind()
    });
    let ended = futures::future::join_all(runs).await;
    let ended = (pairs.iter().zip(ended)).map(|((id, ..), ended)| (*id, ended.ok()));
    if settled(ended.collect()) {
        println!(
            "passed over: the two crossings and the comparison of the two builds, since \
             the earlier build stands ahead of the wait between two attempts, a break of \
             replay that docs/VERIFICATION.md states under \"The wait between two attempts\""
        );
    }
}

/// The script in front of the example's verifier that its first word names: its first three runs in
/// the case's directory end at status 1 with no evidence, so that they state no finding, and each
/// later run is the example's.
const UNSEEN: &str = "#!/bin/sh\n\
    for run in 1 2 3; do\n    mkdir \"unseen-$run\" 2>/dev/null && exit 1\ndone\n\
    exec sh \"$@\"\n";

const WORKER_UNSEEN: [&str; 5] = [
    "worker",
    "--apply",
    "sh apply.sh",
    "--verify",
    "sh unseen.sh verify.sh",
];

/// How a run of the schedule over three reads with no finding ended: with the read behind them, or
/// at the third one's end, with the closed update's record equal under both workers.
enum Past {
    Read(Ran),
    Ended,
}

/// Whether a workflow task completed behind the third failed activity, the third read.
fn read_thrice(events: &[HistoryEvent]) -> bool {
    let kind = |at: usize| events[at].event_type();
    let mut failed = (0..events.len()).filter(|&at| kind(at) == EventType::ActivityTaskFailed);
    let completed = |at: usize| kind(at) == EventType::WorkflowTaskCompleted;
    failed
        .nth(2)
        .is_some_and(|third| (third..events.len()).any(completed))
}

/// One run of the schedule for the update `id`, over a verifier whose first three runs state no
/// finding. Under `first` the owner's answer counts and the change is applied. Where the task that
/// took the third read's end started the timer of a fourth, `first` is stopped inside those 4
/// seconds, and `second` replays that task and carries the update to its result. Where that task
/// ended the update, `first` writes its result, and `second` is handed the closed update alone, whose
/// record each of the two reads out.
async fn run_past_the_third_read(id: &'static str, first: &Path, second: &Path) -> Past {
    let shipped = fs::read_to_string(example("request.json")).expect("read the shipped request");
    let text = shipped.replace("\"dashboard-update-1\"", &format!("\"{id}\""));
    assert_ne!(text, shipped, "the shipped request has another id");
    let case = Case::without_worker(Some(&text), None).await;
    case.dir.write("unseen.sh", UNSEEN);
    let start = |program: &Path, name: &str, args: &[&str]| {
        Process::start(program, name, case.dir.path(), &case.namespace, args)
    };
    let file = case.path("request.json");
    let file = file.to_str().expect("a UTF-8 path");
    let (_, deadline) = case.deadlines();

    let first_worker = start(first, "worker-1", &WORKER_UNSEEN);
    let first_id = first_worker.child.id().to_string();
    let until = Instant::now() + deadline;
    let mut request = start(first, "request", &["request", file]);
    case.wait_for(&format!("assignments/{OWNER}/{id}.md"), until)
        .await;
    answer(&case, first, id, OWNER, until).await;
    let what = "a completed task behind the third read's end";
    let stopped = watch(&case, id, what, until, read_thrice).await;
    let last = list::rows(&stopped).pop().expect("an event");
    if last.kind == EventType::TimerStarted {
        // The drop kills the worker by SIGKILL and reaps it.
        drop(first_worker);
        assert_eq!(
            last.fire,
            Duration::from_secs(4),
            "{id}: the fourth read's wait"
        );
        reset(&case, id).await;
        let second_worker = start(second, "worker-2", &WORKER_UNSEEN);
        let ids = [first_id, second_worker.child.id().to_string()];
        let ran = ended(&case, id, request, stopped.len(), ids, OWNER, until).await;
        let fourth = attempts(&ran.list).pop();
        let rows = &ran.rows;
        assert_eq!(
            fourth,
            Some(("Activities::verify", 1)),
            "{id}: the part behind the third failed read; the rows:\n{rows:#?}"
        );
        return Past::Read(ran);
    }
    let status = request.wait(until).await;
    assert_eq!(status.code(), Some(1), "{id}: request ended with {status}");
    let read_out = async |program: &Path, name: &str| {
        let out = format!("{name}.json");
        let args = ["record", "--request", id, "--out", &out];
        let status = start(program, name, &args).wait(until).await;
        assert!(status.success(), "{id}: {name} ended with {status}");
        fs::read_to_string(case.path(&out)).expect("read the record")
    };
    let own = read_out(first, "record-1").await;
    drop(first_worker);
    reset(&case, id).await;
    let _second_worker = start(second, "worker-2", &WORKER_UNSEEN);
    let other = read_out(second, "record-2").await;
    assert_eq!(
        own, other,
        "{id}: the closed update's record under each worker"
    );
    assert_eq!(
        own.matches("\"kind\": \"verify\"").count(),
        3,
        "{id}: {own}"
    );
    Past::Ended
}

/// How the case below ends over its runs, each its id and how it ended, or none where a step of it
/// failed, in the order of [`pairs`]. Where the head alone read a fourth time and the earlier build
/// ended its own update and the one it handed to the head at the third read, it passes over the
/// crossing back and returns true. Else it fails where a run made no fourth read, and holds the runs
/// equal as [`equal`] does.
fn settled_past_the_third(ended: Vec<(&'static str, Option<Past>)>) -> bool {
    if let [(_, Some(Past::Read(_))), (_, Some(Past::Ended)), (_, Some(Past::Ended)), _] =
        &ended[..]
    {
        return true;
    }
    let (mut ran, mut failed) = (Vec::new(), Vec::new());
    for (id, past) in ended {
        match past {
            Some(Past::Read(run)) => ran.push(run),
            Some(Past::Ended) => failed.push(format!("{id}, which ended at its third read")),
            None => failed.push(id.to_owned()),
        }
    }
    assert!(
        failed.is_empty(),
        "the runs with no fourth read and a completed result behind it: {failed:?}"
    );
    equal(&ran);
    false
}

/// That end over runs written by hand. Rejects a pass-over where the head's own run ended at its
/// third read, or where the head did not read out the update that the earlier build closed, one for
/// two builds that both read on, and a case that leaves the crossing back out there.
#[test]
fn the_case_past_the_third_read_ends_by_its_four_runs() {
    let ids = ["head-alone", "earlier-alone", "forward", "back"];
    let ends = |runs: [Option<bool>; 4]| {
        let ran = |id| Ran {
            id,
            result: String::new(),
            rows: Vec::new(),
            list: Vec::new(),
        };
        let past = |(id, run): (_, Option<bool>)| {
            let past = run.map(|on| if on { Past::Read(ran(id)) } else { Past::Ended });
            (id, past)
        };
        let ended: Vec<_> = ids.into_iter().zip(runs).map(past).collect();
        std::panic::catch_unwind(|| settled_past_the_third(ended))
            .map_err(|panic| panic.downcast_ref::<String>().cloned().unwrap_or_default())
    };
    let (on, ended) = (Some(true), Some(false));
    assert_eq!(ends([on, ended, ended, None]), Ok(true));
    assert_eq!(ends([on; 4]), Ok(false));
    for (runs, fails) in [
        ([ended, ended, ended, None], "head-alone, which ended"),
        ([on, ended, None, None], "\"forward\", \"back\""),
        ([on, on, on, None], "[\"back\"]"),
    ] {
        let failed = ends(runs).expect_err(fails);
        assert!(failed.contains(fails), "{failed}");
    }
}

/// V1 and V2 over a history that holds the marker of the read past the third (issue 220). The head
/// alone: its second worker replays the task that took the third read's end, with that marker, and
/// the fourth read, 4 seconds behind, completes the update. Where the earlier build ends an update
/// at its third read, the head's worker reads that closed update out byte for byte as the earlier
/// one did, and the case says in one line that it passes over the crossing back; else each run is
/// carried to a completed result by the other build's worker, with equal results and lists. Rejects a
/// marker whose name is another at the replay than at the live task, and a rule taken with no
/// marker, under which the head fails the closed history that the earlier build wrote.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_update_past_its_third_read_ends_under_the_build_that_reads_on() {
    let head = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));
    let earlier = std::env::var_os(EARLIER).map(PathBuf::from);
    let ids = [
        "unseen-head-alone",
        "unseen-earlier-alone",
        "unseen-earlier-to-head",
        "unseen-head-to-earlier",
    ];
    let pairs = pairs(ids, head, earlier.as_deref());
    // Each run ends by itself, so a crossing that fails names itself beside the other's end.
    let runs = pairs.iter().map(|(id, first, second)| {
        AssertUnwindSafe(run_past_the_third_read(id, first, second)).catch_unwind()
    });
    let ended = futures::future::join_all(runs).await;
    let ended = (pairs.iter().zip(ended)).map(|((id, ..), ended)| (*id, ended.ok()));
    if settled_past_the_third(ended.collect()) {
        println!(
            "passed over: the crossing from the head to the earlier build, since the earlier build \
             ends an update at its third read with no finding, a break of replay that the row of \
             issue 220, unit a, of docs/REPLAY-BREAKS.md declares"
        );
    }
}
