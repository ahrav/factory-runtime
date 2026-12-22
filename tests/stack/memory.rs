//! What a run that the worker drops behind each task leaves in the worker, and what a cancel
//! request still reaches. The worker keeps no run between tasks, so each task builds the run anew
//! from its input, the request's file, and drops it. Most other cases handle few tasks and none
//! reads the worker's memory, so they pass a worker that keeps each dropped run's input for the
//! process's life, and none sends an update a cancel request, so they pass a driver whose
//! activities it does not reach.

use super::*;
use temporalio_client::errors::WorkflowUpdateError;
use temporalio_client::{WorkflowCancelOptions, WorkflowExecuteUpdateOptions};

use driver::{count, history};
use factory_runtime::workflow::Transfer;

/// How many tasks the case counts, behind `WARM` that bring the worker to its working size.
const TASKS: usize = 300;
const WARM: usize = 50;

/// The bytes of the change, one line of the request's text, and so the least a run's input holds.
const INPUT: usize = 150_000;

/// A made applier that waits for the case's gate, 55 seconds at most, inside the runner's 60, and
/// applies as the shipped applier does.
const GATED_APPLIER: &str = "#!/bin/sh
echo $$ > applier.started
i=0
while [ ! -e gate ]; do [ $i -lt 550 ] || exit 1; sleep 0.1; i=$((i + 1)); done
exec sh apply.sh \"$@\"
";

/// The worker's resident memory in bytes, as the kernel states it in KiB.
fn resident(case: &Case) -> usize {
    let worker = case.worker.as_ref().expect("a worker").child.id();
    let status = fs::read_to_string(format!("/proc/{worker}/status")).expect("the worker's status");
    let line = status.lines().find_map(|l| l.strip_prefix("VmRSS:"));
    let kib = line.and_then(|l| l.trim().strip_suffix(" kB"));
    let kib: usize = kib.expect("a resident size").parse().expect("a number");
    kib * 1024
}

/// Has the worker handle `tasks` tasks of the update `id`, one behind another: each is a transfer
/// to the name that holds the duty, which the update refuses at the door, so the history grows by
/// nothing and every task replays the same events.
async fn refused_transfers(case: &Case, id: &str, tasks: usize, until: Instant) {
    let handle = case.client.get_workflow_handle::<DashboardUpdate>(id);
    for _ in 0..tasks {
        let input = Transfer {
            to: "ada".to_owned(),
            expect: 1,
            token: "t-1".to_owned(),
        };
        let options = WorkflowExecuteUpdateOptions::default();
        let sent = handle.execute_update(DashboardUpdate::transfer, input, options);
        let ended = tokio::time::timeout_at(until.into(), sent).await;
        let ended = ended.expect("a transfer's outcome in time");
        assert!(
            matches!(ended, Err(WorkflowUpdateError::Failed(_))),
            "the update did not refuse the transfer: {ended:?}"
        );
    }
}

/// Starts the update of `text` on the gated applier, and returns the case with its `request` and
/// its limit once the owner's answer counted and the applier runs.
async fn applying(id: &str, text: &str) -> (Case, Process, Instant) {
    let case = Case::new(Some(text), Some(GATED_APPLIER)).await;
    let (_, deadline) = case.deadlines();
    let (request, started, _) = case.request();
    let until = started + deadline;
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    case.wait_for("applier.started", until).await;
    (case, request, until)
}

/// While the application of an update of a large request is open, the worker handles 300 tasks of
/// it, each of which builds the run from its input and drops it with the application's activity
/// open, and its memory grows by less than a quarter of one input a task, a bound worked from the
/// input's size; the update then completes. Rejects a worker that keeps one copy of the input for
/// each such task, 45,000,000 bytes here, as where an activity's cancellation holds the run's
/// context by the run's own token.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn the_worker_keeps_no_input_of_the_runs_it_drops_with_an_activity_open() {
    let id = "dropped-runs";
    let text = request(id, 120, 240).replace(CHANGE, &"x".repeat(INPUT));
    let (case, mut request, until) = applying(id, &text).await;
    refused_transfers(&case, id, WARM, until).await;
    let before = resident(&case);
    refused_transfers(&case, id, TASKS, until).await;
    let grown = resident(&case).saturating_sub(before);
    println!("{id}: {TASKS} tasks, {grown} bytes grown");
    case.dir.write("gate", "");
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    assert!(
        grown < TASKS * INPUT / 4,
        "the worker grew by {grown} bytes over {TASKS} tasks of an input of {INPUT} bytes"
    );
}

/// A cancel request that arrives while the application is open reaches the application's activity:
/// the history holds the workflow's request of its cancellation, once. Rejects an activity under a
/// token that no cancel request reaches, or under one that is dropped ahead of the request.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_cancel_request_reaches_the_open_application() {
    let id = "cancelled-application";
    let (case, _request, until) = applying(id, &request(id, 60, 120)).await;
    let handle = case.client.get_workflow_handle::<DashboardUpdate>(id);
    let sent = handle.cancel(WorkflowCancelOptions::default()).await;
    sent.expect("the server takes the cancel request");
    loop {
        let events = history(&case, id).await;
        let asked = events
            .iter()
            .position(|e| e.event_type() == EventType::WorkflowExecutionCancelRequested);
        let read = asked.map_or(0, |at| {
            count(&events[at..], EventType::WorkflowTaskCompleted)
        });
        if read > 0 {
            let reached = count(&events, EventType::ActivityTaskCancelRequested);
            assert_eq!(reached, 1, "the open application was not asked to cancel");
            return;
        }
        assert!(Instant::now() < until, "no task read the cancel request");
        tokio::time::sleep(POLL).await;
    }
}
