//! A read-out that meets an open workflow task of a large update. The query's answer travels in
//! that task's completion, beside the task's commands, and the server takes no message above
//! 4 MiB: with no cap on the answer the engine terminates the update, which leaves no result.

use super::*;
use factory_runtime::update::record::{self, Event, Record};

/// How long the read-out's query is given to reach the server ahead of the worker's start.
const QUERY_WAIT: Duration = Duration::from_secs(2);

/// Waits until the owner's laying has ended and the update's history ends on a completed task,
/// so that the worker holds no task of the update.
async fn idle(case: &Case, id: &str, until: Instant) {
    let handle = case.client.get_workflow_handle::<DashboardUpdate>(id);
    loop {
        let history = handle.fetch_history(WorkflowFetchHistoryOptions::default());
        let events = history.into_events().await.expect("read the history");
        let kinds: Vec<EventType> = events.iter().map(HistoryEvent::event_type).collect();
        let laid = kinds.contains(&EventType::ActivityTaskCompleted);
        if laid && kinds.last() == Some(&EventType::WorkflowTaskCompleted) {
            return;
        }
        assert!(Instant::now() < until, "the worker read no laying in time");
        tokio::time::sleep(POLL).await;
    }
}

/// With no worker running and the owner's answer sent, one `record` asks for the read-out into
/// `record.json`, where `standing` stands or nothing, and a worker starts on the open task. The
/// update completes in the owner's name; the reader ends at status 1 with the size refusal
/// alone, and its output is as it was. The answer's bytes are counted by hand on the record
/// behind that task: its read-out between two quotes, each quote, backslash and line end twice.
async fn refused_read(
    mut case: Case,
    mut request: Process,
    laid: bool,
    standing: Option<&str>,
    until: Instant,
) {
    let accepted = Request::read(&case.path("request.json")).expect("the request reads");
    let (id, at) = (accepted.id().to_owned(), SystemTime::UNIX_EPOCH);
    let (name, mut events) = ("ada".to_owned(), vec![Event::Answer("ada".to_owned())]);
    if laid {
        events.push(Event::Laid { name, ok: true });
    }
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
    case.accepted(id, until).await;
    idle(&case, id, until).await;
    let mut worker = case.worker.take().expect("the case's worker");
    worker.terminate();
    assert!(worker.wait(until).await.success(), "the worker's end");
    assert!(case.answer(id, "ada", until).await.success());
    refused_read(case, request, true, Some("an earlier record\n"), until).await;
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
    refused_read(case, request, false, None, until).await;
}
