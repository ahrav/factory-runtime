//! A stop of the worker by SIGTERM over a workflow task the engine has handed it. The first
//! increment's cases stop the worker over an open application and while it holds no task, so they
//! pass a worker that ends at status 0 with a workflow task in its hands. The cases here hold the
//! idle worker by SIGSTOP, so that the engine hands the owner's answer to its standing poll, then
//! stop it, and read what stands: the worker's end, the result and the update's history.

use super::*;

use driver::{history, idle};
use temporalio_common::protos::temporal::api::enums::v1::TimeoutType;

/// How many workflow tasks of `events` timed out in a worker's hands: started and neither
/// completed nor failed by the task's timeout. A task that waited out the bound of a worker's own
/// queue unstarted times out by another type and is not counted.
fn timed_out_in_hand(events: &[HistoryEvent]) -> usize {
    let in_hand = |event: &&HistoryEvent| match &event.attributes {
        Some(Attributes::WorkflowTaskTimedOutEventAttributes(timed_out)) => {
            timed_out.timeout_type() == TimeoutType::StartToClose
        }
        _ => false,
    };
    events.iter().filter(in_hand).count()
}

/// Stops the worker over the owner's answer: holds the worker by SIGSTOP once it holds no task,
/// sends the owner's answer, waits until the history shows the answer's task as started, which
/// the engine handed to the held worker's standing poll, sends SIGTERM and then SIGCONT, waits
/// for the worker's end and starts a second worker. Returns how the first worker ended.
async fn stop_over_the_answers_task(case: &mut Case, id: &str, until: Instant) -> ExitStatus {
    idle(case, id, until).await;
    let mut worker = case.worker.take().expect("the case's worker");
    worker.signal(Signal::STOP);
    assert!(case.answer(id, "ada", until).await.success());
    let started = |events: Vec<HistoryEvent>| {
        // The task timed out in the held worker's hands, at its start-to-close timeout, also
        // shows that the worker had started it.
        events.last().map(HistoryEvent::event_type) == Some(EventType::WorkflowTaskStarted)
            || timed_out_in_hand(&events) > 0
    };
    while !started(history(case, id).await) {
        assert!(Instant::now() < until, "the answer's task did not start");
        tokio::time::sleep(POLL).await;
    }
    worker.signal(Signal::TERM);
    worker.signal(Signal::CONT);
    let ended = worker.wait(until).await;
    drop(worker);
    case.start_worker();
    ended
}

/// SIGTERM reaches the worker while a workflow task is in its hands, held there by
/// [`stop_over_the_answers_task`]. The worker ends at status 0, a second worker starts, and the
/// update completes with no workflow task run to its timeout: the stopped worker completed its
/// task, or gave it back. Rejects a worker that ends at status 0 over a task it took and
/// neither completed nor failed, which leaves the update standing until the engine's timeout
/// of that task, the update's 2 seconds, whatever worker waits.
///
/// The worker does that today: the case stands registered for issue #87, which holds the
/// worker's stop, and expects its failure's message, so the gate, which runs every case marked
/// ignored, passes while it fails, and its output shows the expected panic with the case's logs;
/// the change that gives the task back removes the mark.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts; fails until #87 gives a task in hand back"]
#[should_panic(expected = "the worker ended at status 0 over a workflow task it had taken")]
async fn a_worker_stopped_with_a_workflow_task_in_its_hands_gives_the_task_back() {
    let id = "task-in-hand";
    let mut case = Case::new(Some(&request(id, 20, 120)), None).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    let ended = stop_over_the_answers_task(&mut case, id, until).await;
    let status = request.wait(until).await;

    assert!(ended.success(), "the worker ended with {ended}");
    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.result(id).outcome, Outcome::Completed);
    let timed_out = timed_out_in_hand(&history(&case, id).await);
    assert_eq!(
        timed_out, 0,
        "the worker ended at status 0 over a workflow task it had taken, and the update stood \
         until the engine's timeout of that task"
    );
}

/// The same stop where the duty's deadline falls inside the wait it leaves: the owner answers
/// in the first seconds of a duty of eight, and the answer's task is in the stopped worker's
/// hands. The answer reached the engine inside the duty and a worker stands ready behind the
/// stop, so the update completes in the owner's name. Rejects a stop that leaves the answer
/// unread until a task timeout that outlasts the duty, as the engine's default of ten seconds
/// does; the update's start keeps it inside, by `TASK_TIMEOUT`: the task that reads the answer
/// then stands behind the duty's deadline, the answer counts for nothing, the duty goes to the
/// successor, and the update fails at its assignment.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_answer_inside_the_duty_counts_across_a_stop_of_the_worker() {
    let id = "answer-across-stop";
    let mut case = Case::new(Some(&request(id, 8, 30)), None).await;
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    let ended = stop_over_the_answers_task(&mut case, id, until).await;
    assert!(
        started.elapsed() < duty,
        "the stop came behind the duty's deadline"
    );
    let status = request.wait(until + duty).await;

    assert!(ended.success(), "the worker ended with {ended}");
    let result = case.result(id);
    assert_eq!(
        (result.outcome, result.answered_by.as_deref()),
        (Outcome::Completed, Some("ada")),
        "the owner's answer, sent inside the duty, did not count; request ended with {status}"
    );
}
