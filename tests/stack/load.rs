//! A read-out that meets an open workflow task of its update: the query's answer travels in that
//! task's completion, beside the task's commands and the messages of the transfers it takes.

use super::transfer::{owned, versions};
use super::*;

/// How long the read-out's query is given to reach the server ahead of the worker's start.
pub(super) const QUERY_WAIT: Duration = Duration::from_secs(2);

/// The read meets the first task, where the owner's answer and a `transfer` to `kai` wait with
/// the start. The read is given with the transfer's version 2, the transfer ends at 0,
/// and the update completes behind `kai`'s answer under version 2: the owner's answer and the
/// transfer stand in one task, so no application starts under version 1, the transfer's version
/// is installed, and the new holder is assigned anew (the parent's D4). Rejects
/// a read refused, or an update ended, by the transfer in its task, and a read answered ahead of
/// that transfer.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_read_out_on_the_first_task_beside_a_waiting_transfer_is_given() {
    let id = "read-beside-transfer";
    let mut case = Case::without_worker(Some(&request(id, 120, 240)), None).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    case.accepted(id, until).await;
    assert!(case.answer(id, "ada", until).await.success());
    let mut transfer = case.transfer(id, "kai", 1);
    let args = ["record", "--request", id, "--out", "record.json"];
    let mut reader = case.start("record", &args);
    tokio::time::sleep(QUERY_WAIT).await;
    case.start_worker();
    assert_eq!(reader.wait(until).await.code(), Some(0));
    let status = transfer.wait(until).await;
    assert!(status.success(), "transfer ended with {status}");
    let read = fs::read_to_string(case.path("record.json")).expect("the record's file stands");
    let out = serde_json::from_str(&read).expect("the record is one JSON object");
    let taken = owned(&[(1, "ada", "accepted"), (2, "kai", "transfer")]);
    assert_eq!(versions(&out), taken);
    case.instruction(id, "kai", until).await;
    case.answer_as(id, "kai", 2, until).await;
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Completed);
    let result = case.result(id);
    let ended = (result.outcome, result.answered_by.as_deref());
    assert_eq!(ended, (Outcome::Completed, Some("kai")));
    let history = case.history(id).await;
    let at = |kind| history.iter().position(|e| e.event_type() == kind);
    let first = at(EventType::WorkflowTaskCompleted).expect("a task completed");
    let signal = at(EventType::WorkflowExecutionSignaled);
    assert!(signal.is_some_and(|at| at < first));
    let transfer = at(EventType::WorkflowExecutionUpdateAccepted);
    assert_eq!(transfer, Some(first + 1));
}
