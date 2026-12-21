//! The two-build case (docs/VERIFICATION.md, "Replay across two builds"): one schedule, run
//! side by side in runs of their own, each in its own namespace and directory. `./check.sh`
//! hands the case a copy of the earlier build's program in `FACTORY_RUNTIME_REPLAY_PROGRAM`; with
//! it the runs are each build alone and the two crossings, in which the first worker, `request`
//! and the first answer are one build's and the second worker and answer the other's. With none
//! the head runs alone.
//!
//! The schedule: a worker starts, and `request` starts an update of the shipped example. Once
//! the owner's instruction stands and the workflow has completed the task that took the end of
//! its laying, the first build's `answer` sends one answer in a third name, which changes no
//! state and stands in the history. Once the history ends in a task completed behind it, the
//! worker is killed and the update's sticky task queue is reset, so the next task goes to the
//! workflow's own queue and its worker replays the whole history. A second worker starts, its
//! build's `answer` sends the owner's answer, and `request` ends. At each poll of the history a
//! run fails at its first failed or timed-out workflow task, with the task's cause and message.

use super::*;
use list::{Entry, Row};
use temporalio_client::grpc::WorkflowService;
use temporalio_client::tonic;
use temporalio_common::protos::temporal::api::common::v1::WorkflowExecution;
use temporalio_common::protos::temporal::api::enums::v1::{TaskQueueKind, WorkflowTaskFailedCause};
use temporalio_common::protos::temporal::api::workflowservice::v1::ResetStickyTaskQueueRequest;

/// The variable that names the earlier build's program.
const EARLIER: &str = "FACTORY_RUNTIME_REPLAY_PROGRAM";

/// A working value: how long a run may take from its request's start to its end. It is the
/// shipped request's duty deadline, ahead of which the owner answers.
const RUN_WAIT: Duration = Duration::from_secs(20);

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

/// A build of the runtime: what the case calls it, and its program.
struct Build {
    name: &'static str,
    program: PathBuf,
}

/// What a run ended with: its result's text with the run's directory and id taken out, and its
/// history's rows and list.
struct Ran {
    id: &'static str,
    result: String,
    rows: Vec<Row>,
    list: Vec<Entry>,
}

/// The update's history as the server holds it.
async fn history(case: &Case, id: &str) -> Vec<HistoryEvent> {
    case.client
        .get_workflow_handle::<DashboardUpdate>(id)
        .fetch_history(WorkflowFetchHistoryOptions::default())
        .into_events()
        .await
        .unwrap_or_else(|e| panic!("{id}: read the workflow's history: {e}"))
}

/// The first failed or timed-out workflow task of `events`, with its cause and message.
fn failed_task(events: &[HistoryEvent]) -> Option<String> {
    events.iter().find_map(|event| match &event.attributes {
        Some(Attributes::WorkflowTaskFailedEventAttributes(failed)) => {
            let cause = WorkflowTaskFailedCause::try_from(failed.cause)
                .map_or_else(|_| failed.cause.to_string(), |c| c.as_str_name().to_owned());
            let message = failed.failure.as_ref().map_or("", |f| f.message.as_str());
            let at = event.event_id;
            Some(format!(
                "the workflow task of event {at} failed, {cause}: {message}"
            ))
        }
        Some(Attributes::WorkflowTaskTimedOutEventAttributes(_)) => Some(format!(
            "the workflow task of event {} timed out",
            event.event_id
        )),
        _ => None,
    })
}

/// Reads the update's history until `done` holds of it, and returns it. The run fails at the
/// history's first failed or timed-out workflow task, and where `done` does not hold at `until`,
/// with `what` named; either way it prints the history's rows.
async fn watch(
    case: &Case,
    id: &str,
    what: &str,
    until: Instant,
    done: impl Fn(&[HistoryEvent]) -> bool,
) -> Vec<HistoryEvent> {
    loop {
        let events = history(case, id).await;
        if let Some(failed) = failed_task(&events) {
            panic!("{id}: {failed}; the rows:\n{:#?}", list::rows(&events));
        }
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

fn kind(event: &HistoryEvent) -> EventType {
    event.event_type()
}

/// Whether the workflow has completed the task that took the end of the owner's laying, the
/// update's first activity.
fn laid(events: &[HistoryEvent]) -> bool {
    let laid = events
        .iter()
        .position(|event| kind(event) == EventType::ActivityTaskCompleted);
    laid.is_some_and(|at| {
        let behind = &events[at..];
        behind
            .iter()
            .any(|event| kind(event) == EventType::WorkflowTaskCompleted)
    })
}

/// Whether the history ends in a workflow task completed behind its last signal.
fn taken(events: &[HistoryEvent]) -> bool {
    let signaled = events
        .iter()
        .rposition(|event| kind(event) == EventType::WorkflowExecutionSignaled);
    let ends = events.last().map(kind) == Some(EventType::WorkflowTaskCompleted);
    ends && signaled.is_some_and(|at| at + 1 < events.len())
}

/// Resets the update's sticky task queue through the client, so that the server hands the next
/// task to the workflow's own queue with the whole history, at once and not behind the timeout
/// of a task on the killed worker's queue.
async fn reset(case: &Case, id: &str) {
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

/// Runs `build`'s `answer` once in the name `name`, and fails the run where it does not end at
/// status 0 by `until`.
async fn answer(case: &Case, build: &Build, id: &str, name: &str, until: Instant) {
    let args = ["answer", "--request", id, "--as", name];
    let log = format!("answer-{name}");
    let mut answer = Process::start(
        &build.program,
        &log,
        case.dir.path(),
        &case.namespace,
        &args,
    );
    let status = answer.wait(until).await;
    assert!(
        status.success(),
        "{id}: the answer as {name} ended with {status}"
    );
}

/// One run of the schedule for the update `id`: `first` carries it to the stranger's answer,
/// `second` to its result. Each wait ends at the latest at the run's bound from the request's
/// start.
async fn run(id: &'static str, first: &Build, second: &Build) -> Ran {
    let shipped = fs::read_to_string(example("request.json")).expect("read the shipped request");
    let text = shipped.replace("\"dashboard-update-1\"", &format!("\"{id}\""));
    assert_ne!(text, shipped, "the shipped request has another id");
    let case = Case::without_worker(Some(&text), None).await;
    let start = |build: &Build, name: &str, args: &[&str]| {
        Process::start(&build.program, name, case.dir.path(), &case.namespace, args)
    };
    let file = case.path("request.json");
    let file = file.to_str().expect("a UTF-8 path");

    let first_worker = start(first, "worker-1", &WORKER);
    let started = Instant::now();
    let mut request = start(first, "request", &["request", file]);
    let until = started + RUN_WAIT;
    case.wait_for(&format!("assignments/{OWNER}/{id}.md"), until)
        .await;
    watch(&case, id, "the task behind the laying's end", until, laid).await;
    answer(&case, first, id, STRANGER, until).await;
    let what = "a completed task behind the third name's answer";
    let stopped = watch(&case, id, what, until, taken).await.len();
    // The drop kills the worker by SIGKILL and reaps it.
    drop(first_worker);
    reset(&case, id).await;
    let _second_worker = start(second, "worker-2", &WORKER);
    answer(&case, second, id, OWNER, until).await;
    let status = loop {
        if let Some(status) = request.child.try_wait().expect("look at request") {
            break status;
        }
        watch(&case, id, "the end of request", until, |_| true).await;
        assert!(Instant::now() < until, "{id}: request did not end in time");
        tokio::time::sleep(POLL).await;
    };

    assert!(status.success(), "{id}: request ended with {status}");
    let events = watch(&case, id, "the history", until, |_| true).await;
    let behind = events[stopped..]
        .iter()
        .find_map(|event| match &event.attributes {
            Some(Attributes::WorkflowTaskScheduledEventAttributes(scheduled)) => {
                scheduled.task_queue.clone()
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("{id}: no workflow task stands behind the stop"));
    assert_eq!(
        (behind.name.as_str(), behind.kind()),
        (TASK_QUEUE, TaskQueueKind::Normal),
        "{id}: the first task behind the stop went to another queue"
    );
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed, "{id}");
    assert_eq!(result.answered_by.as_deref(), Some(OWNER), "{id}");
    let text = fs::read_to_string(case.path("result.json")).expect("read the result");
    let directory = case.dir.path().to_str().expect("a UTF-8 path");
    let result = text.replace(directory, "<directory>").replace(id, "<id>");
    let rows = list::rows(&events);
    let list = list::list(&rows).unwrap_or_else(|e| panic!("{id}: {e}; the rows:\n{rows:#?}"));
    Ran {
        id,
        result,
        rows,
        list,
    }
}

/// V1 and V2: each run carries its update to a completed result in the owner's name, with the
/// request's line once in the target, 0 failed and 0 timed-out workflow tasks and its first task
/// behind the stop on the workflow's own queue; the results are equal but for id and directory,
/// and the lists are equal. Rejects an earlier build whose commands differ in kind at one
/// position, whose first task behind the stop fails, and one whose timers start in the other
/// order, whose list reads them apart.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_update_ends_under_the_other_build_with_its_history_replayed() {
    let head = Build {
        name: "the head",
        program: PathBuf::from(env!("CARGO_BIN_EXE_factory-runtime")),
    };
    let earlier = std::env::var_os(EARLIER).map(|program| Build {
        name: "the earlier build",
        program: program.into(),
    });
    let mut pairs = vec![("head-alone", &head, &head)];
    if let Some(earlier) = &earlier {
        let program = earlier.program.display();
        assert!(
            earlier.program.is_file(),
            "{EARLIER} names no file: {program}"
        );
        pairs.extend([
            ("earlier-alone", earlier, earlier),
            ("earlier-to-head", earlier, &head),
            ("head-to-earlier", &head, earlier),
        ]);
    }
    for (id, first, second) in &pairs {
        println!(
            "{id}: the first worker, request and first answer of {} ({}); the second worker and \
             answer of {} ({})",
            first.name,
            first.program.display(),
            second.name,
            second.program.display()
        );
    }
    let runs = pairs
        .iter()
        .map(|(id, first, second)| run(id, first, second));
    let ran = futures::future::join_all(runs).await;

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
