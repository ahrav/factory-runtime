//! A read of the record under way while an answer or the duty's timer reaches the update, and a
//! worker that takes the read ahead of the task that reads them (issue #122). The first case
//! stands against the sentence of `docs/contract/v0.md`, part 2, on the task that reads an
//! answer and the README's that reading a record changes nothing in the record; the second, with
//! no answer at all, against the README's first outcome: the update finishes also where nobody
//! responds. The third holds the first's condition with more reads under way than the worker has
//! rooms for a run (issue #155).

use super::driver::at_rest;
use super::transfer::{answers, owned, versions};
use super::*;
use serde_json::Value;

/// The owner's answer in a task behind the duty's deadline, with a read of the record under way.
/// The worker is killed behind the owner's instruction; a quarter of the duty's deadline later, by
/// the next case's reason, `record` is started and waits for a
/// worker; the owner answers, 2 seconds later and ahead of the duty's deadline; the duty's timer
/// fires; and a second worker starts. By the contract's part 2 "an answer in the owner's name
/// that the server took ahead of the duty's deadline counts for nothing where the task that
/// reads it comes at or behind that deadline", and the README's record changes by no read
/// ("reading a record changes nothing in the record"): the duty stands at version 2 with the
/// successor by the cause `deadline`, the owner's answer is `refused`, and the record reads so
/// behind the task. Rejects a worker that reads the answer and the timer's end for the waiting
/// read ahead of their task, at the time of the task before: it counts the owner's answer,
/// starts the application under the owner, and leaves a history that no worker replays.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_read_under_way_leaves_the_owners_answer_behind_the_duty_deadline_refused() {
    let id = "read-under-way";
    let mut case = Case::new(Some(&request(id, 8, 60)), None).await;
    let (duty, deadline) = case.deadlines();
    let (_request, started, _) = case.request();
    let far = started + deadline;
    case.instruction(id, "ada", far).await;
    case.reached(id, EventType::WorkflowTaskCompleted, 2, far)
        .await;
    drop(case.worker.take().expect("the case's worker"));
    tokio::time::sleep(duty / 4).await;

    let mut read = case.start("read", &["record", "--request", id, "--out", "read.json"]);
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(case.answer(id, "ada", far).await.success());
    assert!(
        started.elapsed() < duty,
        "the owner's answer went out behind the duty's deadline"
    );
    case.reached(id, EventType::TimerFired, 1, far).await;
    let waits = read.child.try_wait().expect("look at the read").is_none();
    assert!(waits, "the read ended ahead of the second worker's start");
    case.start_worker();
    let read = read.wait(far).await;
    let under_way = fs::read_to_string(case.path("read.json")).unwrap_or_default();
    assert!(read.success(), "the read under way ended with {read}");
    case.reached(id, EventType::WorkflowTaskCompleted, 3, far)
        .await;

    let (status, bytes) = case.record(id, "record.json", far).await;
    let said = fs::read_to_string(case.path("record.log")).unwrap_or_default();
    assert!(
        status.success(),
        "record ended with {status} behind the task that read the answer, and said:\n{said}the \
         read under way ended with {read} and showed:\n{under_way}"
    );
    let out: Value = serde_json::from_slice(&bytes.expect("the record's file stands"))
        .expect("the record is one JSON object");
    let handoff = owned(&[(1, "ada", "accepted"), (2, "lin", "deadline")]);
    assert_eq!(
        versions(&out),
        handoff,
        "the read under way ended with {read} and showed:\n{under_way}"
    );
    assert_eq!(answers(&out), [("ada".to_owned(), "refused".to_owned())]);
}

/// The duty's timer fires with a read of the record under way, and nobody answers. The worker
/// is killed behind the owner's instruction; a quarter of the duty's deadline later `record` is
/// started and waits for a worker; the duty's timer fires; a second worker starts, answers the
/// read and takes the task that waited for a worker; it is killed in turn once it has read the
/// end of the successor's laying, and a third starts. The quarter lets the server drop the killed
/// worker's polls, which nothing it reports shows: a read that it hands to such a poll, as it can
/// for some milliseconds behind a kill, ends with no record (issue #252). A stop by SIGTERM leaves
/// no poll, but behind one a worker that keeps its runs passed the case more often than not. By the
/// README's first outcome the update finishes also where nobody responds: it fails at its assignment
/// at the request's deadline, counted from the acceptance, with the successor's instruction laid
/// behind the duty's deadline, and `record` behind its end reads the closed record with the result at
/// status 0. Rejects a driver that starts the duty's timer again in the read's pass, at the time of
/// the task before: the task that follows sends that timer and lays no successor's instruction, a
/// replay of the history starts none there, and the update never ends.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_read_under_way_at_the_duty_timer_leaves_the_update_to_end_at_its_deadline() {
    let id = "read-at-timer";
    let mut case = Case::new(Some(&request(id, 4, 24)), None).await;
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let far = started + deadline + Duration::from_secs(15);
    let accepted = case.accepted(id, far).await;
    case.instruction(id, "ada", far).await;
    case.reached(id, EventType::WorkflowTaskCompleted, 2, far)
        .await;
    drop(case.worker.take().expect("the case's worker"));
    tokio::time::sleep(duty / 4).await;

    let mut read = case.start("read", &["record", "--request", id, "--out", "read.json"]);
    case.reached(id, EventType::TimerFired, 1, far).await;
    let waits = read.child.try_wait().expect("look at the read").is_none();
    assert!(waits, "the read ended ahead of the second worker's start");
    case.start_worker();
    let read = read.wait(far).await;
    assert!(read.success(), "the read under way ended with {read}");
    case.instruction(id, "lin", far).await;
    at_rest(&case, id, far).await;
    drop(case.worker.take().expect("the second worker"));
    case.start_worker();

    while case.status(id).await == WorkflowExecutionStatus::Running {
        if Instant::now() >= far {
            let events = case.history(id).await;
            let count = |kind| events.iter().filter(|e| e.event_type() == kind).count();
            panic!(
                "the update still runs 15 seconds behind its deadline of {deadline:?}: {} \
                 workflow tasks failed, {} timers were started, the instructions laid are {:?}, \
                 and the read under way ended with {read}",
                count(EventType::WorkflowTaskFailed),
                count(EventType::TimerStarted),
                case.assignments()
            );
        }
        tokio::time::sleep(POLL).await;
    }
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Completed);
    let status = request.wait(far + Duration::from_secs(5)).await;
    assert!(!status.success(), "request ended with {status}");
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Failed(Stage::Assignment));
    assert_eq!(result.answered_by, None);
    let replied = case.replied(id).await;
    assert!(
        replied >= accepted + deadline,
        "replied ahead of the deadline"
    );
    assert!(
        replied < accepted + deadline + duty,
        "replied as late as a deadline set again"
    );
    let laid = ["ada", "lin"].map(|name| format!("{name}/{id}.md"));
    assert_eq!(case.assignments(), laid);
    let (ended, bytes) = case
        .record(id, "record.json", far + Duration::from_secs(5))
        .await;
    let said = fs::read_to_string(case.path("record.log")).unwrap_or_default();
    assert!(
        ended.success(),
        "record ended with {ended} behind the end, and said:\n{said}"
    );
    let out: Value = serde_json::from_slice(&bytes.expect("the record's file stands"))
        .expect("the record is one JSON object");
    let written = fs::read_to_string(case.path("result.json")).expect("read the result");
    let written: Value = serde_json::from_str(&written).expect("the result is JSON");
    assert_eq!(out["state"], "closed", "{out}");
    assert_eq!(out["result"], written);
    let handoff = owned(&[(1, "ada", "accepted"), (2, "lin", "deadline")]);
    assert_eq!(versions(&out), handoff);
}

/// How many reads the third case leaves under way: more than the worker's rooms for a run.
const READS: usize = 8;

/// The first case with eight reads of the record under way in place of one. The worker is
/// killed behind the owner's instruction; a quarter of the duty's deadline later eight `record`
/// commands are started and wait for a worker; the owner answers, 2 seconds later and ahead of the
/// duty's deadline; the duty's timer
/// fires; and a second worker starts, whose rooms for a run take the reads and the task by turns.
/// By the contract's part 2 the owner's answer counts for nothing, since the task that reads it
/// comes behind the duty's deadline, and by the README no read changes the record: the duty
/// stands at version 2 with the successor by the cause `deadline`, and the owner's answer is
/// `refused`. Rejects a worker that keeps a run between tasks in its rooms, where a room that
/// served a read takes the task behind it: the read's pass hands that room's run the answer and
/// the timer's end at the time of the task before, and the task counts the owner's answer. With
/// several rooms the first case rejects such a worker only where its one read and the task reach
/// one room.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn reads_under_way_in_every_room_leave_the_owners_answer_behind_the_duty_deadline_refused() {
    let id = "reads-under-way";
    let mut case = Case::new(Some(&request(id, 8, 60)), None).await;
    let (duty, deadline) = case.deadlines();
    let (_request, started, _) = case.request();
    let far = started + deadline;
    case.instruction(id, "ada", far).await;
    case.reached(id, EventType::WorkflowTaskCompleted, 2, far)
        .await;
    drop(case.worker.take().expect("the case's worker"));
    tokio::time::sleep(duty / 4).await;

    let read = |k: usize| {
        let out = format!("read-{k}.json");
        case.start(
            &format!("read-{k}"),
            &["record", "--request", id, "--out", &out],
        )
    };
    let mut reads: Vec<Process> = (0..READS).map(read).collect();
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(case.answer(id, "ada", far).await.success());
    assert!(
        started.elapsed() < duty,
        "the answer went out behind the deadline"
    );
    case.reached(id, EventType::TimerFired, 1, far).await;
    for read in &mut reads {
        let waits = read.child.try_wait().expect("look at a read").is_none();
        assert!(waits, "a read ended ahead of the second worker's start");
    }
    case.start_worker();
    for read in &mut reads {
        let status = read.wait(far).await;
        assert!(status.success(), "a read under way ended with {status}");
    }
    case.reached(id, EventType::WorkflowTaskCompleted, 3, far)
        .await;

    let (status, bytes) = case.record(id, "record.json", far).await;
    assert!(
        status.success(),
        "record ended with {status} behind the task"
    );
    let out: Value = serde_json::from_slice(&bytes.expect("the record's file stands"))
        .expect("the record is one JSON object");
    let handoff = owned(&[(1, "ada", "accepted"), (2, "lin", "deadline")]);
    assert_eq!(versions(&out), handoff);
    assert_eq!(answers(&out), [("ada".to_owned(), "refused".to_owned())]);
}
