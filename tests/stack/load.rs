//! A read-out that meets an open workflow task of a large update. The query's answer travels in
//! that task's completion, beside the task's commands, and the server takes no message above
//! 4 MiB: with no cap on the answer the engine terminates the update, which leaves no result.

use super::transfer::{owned, versions};
use super::*;
use factory_runtime::update::record::{self, Event, Record};

/// How long the read-out's query is given to reach the server ahead of the worker's start.
const QUERY_WAIT: Duration = Duration::from_secs(2);

/// The owner's answer as the cases' `answer` sends it: in the name `ada`, naming no version.
fn owners_answer() -> Event {
    Event::Answer {
        name: Some("ada".to_owned()),
        authority: None,
    }
}

/// With no worker running and the owner's answer sent, one `record` asks for the read-out into
/// `record.json`, where `standing` stands or nothing, and a worker starts on the open task. The
/// update completes in the owner's name; the reader ends at status 1 with the size refusal
/// alone, and its output is as it was. The answer's bytes are counted by hand on the record
/// behind the task's `events`: its read-out in two quotes, a quote, backslash or line end twice.
async fn refused_read(
    mut case: Case,
    mut request: Process,
    events: Vec<Event>,
    standing: Option<&str>,
    until: Instant,
) {
    let accepted = Request::read(&case.path("request.json")).expect("the request reads");
    let (id, at) = (accepted.id().to_owned(), SystemTime::UNIX_EPOCH);
    let read = record::task(Record::accept(accepted, at), events, at).read_out();
    let bytes = 2 + read.len() + read.matches(['"', '\\', '\n']).count();
    if let Some(text) = standing {
        case.dir.write("record.json", text);
    }
    let args = ["record", "--request", &id, "--out", "record.json"];
    let mut reader = case.start("record", &args);
    tokio::time::sleep(QUERY_WAIT).await;
    case.start_worker();
    assert_eq!(reader.wait(until).await.code(), Some(1));
    let status = request.wait(until).await;
    assert_eq!(case.status(&id).await, WorkflowExecutionStatus::Completed);
    assert!(status.success(), "request ended with {status}");
    let result = case.result(&id);
    let ended = (result.outcome, result.answered_by.as_deref());
    assert_eq!(ended, (Outcome::Completed, Some("ada")));
    let said = fs::read_to_string(case.path("record.log")).expect("read the reader's log");
    let refusal = format!(
        "factory-runtime: no record of request {id}: the record's encoded answer holds {bytes} \
         bytes, above the cap of 1048576 bytes\n"
    );
    assert_eq!(said, refusal);
    let written = fs::read_to_string(case.path("record.json")).ok();
    assert_eq!(written.as_deref(), standing, "the read changed its output");
}

/// The read meets the task of the owner's answer, behind a laying that ended, and an earlier
/// record stands at `--out`. The change holds 400,000 quote characters: a file of some 800,000
/// bytes, an input of some 1.6 MB and an answer of some 3.2 MB, since the record's text escapes
/// the request's once more. Rejects an answer with no cap, beside the application's start.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_read_out_on_the_task_of_the_owners_answer_leaves_the_update_to_complete() {
    let id = "read-on-task";
    let text = request(id, 120, 240).replace(CHANGE, &r#"\""#.repeat(400_000));
    let mut case = Case::new(Some(&text), None).await;
    let (_, deadline) = case.deadlines();
    let (request, started, _) = case.request();
    let until = started + deadline;
    driver::stop_idle_worker(&mut case, id, until).await;
    assert!(case.answer(id, "ada", until).await.success());
    let laid = Event::Laid {
        name: "ada".to_owned(),
        version: 1,
        ok: true,
    };
    let events = vec![laid, owners_answer()];
    refused_read(case, request, events, Some("an earlier record\n"), until).await;
}

/// The read meets the first task, where the owner's answer waits with the start, and nothing
/// stands at `--out`. The request is plain, some 1.45 MB, and so is its answer, inside the
/// server's 2 MiB a payload. Rejects a cap sized by one payload: that task lays the instruction
/// and starts the application, two commands of the request's size beside the answer.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_read_out_on_the_first_task_beside_a_waiting_answer_leaves_the_update_to_complete() {
    let id = "read-on-first-task";
    let text = request(id, 120, 240).replace(CHANGE, &"x".repeat(1_450_000));
    let case = Case::without_worker(Some(&text), None).await;
    let (_, deadline) = case.deadlines();
    let (request, started, _) = case.request();
    let until = started + deadline;
    case.accepted(id, until).await;
    assert!(case.answer(id, "ada", until).await.success());
    refused_read(case, request, vec![owners_answer()], None, until).await;
}

/// The read meets the first task, where the owner's answer and a `transfer` to `kai` wait with
/// the start. The request is plain, its carried form some 8,000 bytes under the cap: that task's
/// completion holds an answer near the cap, two commands of the request's size and the
/// transfer's messages. The read is given with the transfer's version 2, the transfer ends at 0,
/// and the update completes in `kai`'s name: the owner's answer made the application due and
/// started nothing, so the transfer takes the duty back to the assignment of its new holder
/// (issue 29's rule), who answers under version 2. Rejects a read refused, or an update ended, by
/// the transfer in its task, and a read answered ahead of that transfer.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_read_out_on_the_first_task_beside_a_waiting_transfer_is_given() {
    let id = "read-beside-transfer";
    let text = request(id, 120, 240).replace(CHANGE, &"x".repeat(1_040_000));
    let mut case = Case::without_worker(Some(&text), None).await;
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
    case.wait_for("assignments/kai/read-beside-transfer.md", until)
        .await;
    assert!(case.answer(id, "kai", until).await.success());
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
    let accepted = Request::read(&case.path("request.json")).expect("the request reads");
    let carried = serde_json::to_string(accepted.file()).map_or(0, |s| s.len());
    let answer = serde_json::to_string(&read).map_or(0, |s| s.len());
    let record = read.len();
    println!("{id}: carried form {carried} bytes, record {record}, answer {answer}");
}
