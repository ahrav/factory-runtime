//! A read-out that meets an open workflow task of an update whose record is large. The query's
//! answer travels in that task's completion, beside the task's commands, and the server takes no
//! message above 4 MiB: with no cap on the answer the engine terminates the update, which leaves
//! no result.
//!
//! The reader holds a request's text to 196,608 bytes, so no request makes its record that large
//! alone. Each case's request stands inside that bound, and answers in a long name that is not the
//! holder's make the rest: the record refuses each and keeps it with its name, whose length and
//! count nothing bounds.

use super::transfer::{owned, versions};
use super::*;
use factory_runtime::update::record::{self, Event, Record};

/// How long the read-out's query is given to reach the server ahead of the worker's start.
pub(super) const QUERY_WAIT: Duration = Duration::from_secs(2);

/// Sends `count` answers by the `answer` command, each in a name of `quotes` quote characters,
/// and returns them as the record reads them. A quote of a name stands as two bytes in the
/// record's text and as four in its encoded answer. A name of 131,072 bytes is above what Linux
/// takes as one argument where a page holds 4 KiB.
pub(super) async fn kept_answers(
    case: &Case,
    id: &str,
    count: usize,
    quotes: usize,
    until: Instant,
) -> Vec<Event> {
    let name = "\"".repeat(quotes);
    let args = ["answer", "--request", id, "--as", &name];
    for _ in 0..count {
        let status = case.start("answer-kept", &args).wait(until).await;
        assert!(status.success(), "answer ended with {status}");
    }
    let answer = Event::Answer {
        name: Some(name),
        authority: None,
    };
    vec![answer; count]
}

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
    // The worker's refusal reaches the command as the server's message, which the command
    // escapes as `str::escape_debug` does, its apostrophe among it.
    let refusal = format!(
        "factory-runtime: no record of request {id}: the record\\'s encoded answer holds {bytes} \
         bytes, above the cap of 1048576 bytes; the same command again is refused alike\n"
    );
    assert_eq!(said, refusal);
    let written = fs::read_to_string(case.path("record.json")).ok();
    assert_eq!(written.as_deref(), standing, "the read changed its output");
}

/// The read meets the task of the owner's answer, behind a laying that ended, and an earlier
/// record stands at `--out`. The change holds 98,000 quote characters, a text of 196,237 bytes
/// and an input of some 392,000, and eight answers in a name of 100,000 quote characters stand
/// ahead of the owner's: an answer of some 3.98 MB, since the record's text escapes the request's
/// once more and each name's quotes. Rejects an answer with no cap, beside the application's
/// start.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_read_out_on_the_task_of_the_owners_answer_leaves_the_update_to_complete() {
    let id = "read-on-task";
    let text = request(id, 120, 240).replace(CHANGE, &r#"\""#.repeat(98_000));
    let mut case = Case::new(Some(&text), None).await;
    let (_, deadline) = case.deadlines();
    let (request, started, _) = case.request();
    let until = started + deadline;
    driver::stop_idle_worker(&mut case, id, until).await;
    let kept = kept_answers(&case, id, 8, 100_000, until).await;
    assert!(case.answer(id, "ada", until).await.success());
    let laid = Event::Laid {
        name: "ada".to_owned(),
        version: 1,
        ended: record::Laying::Laid,
    };
    let events = [vec![laid], kept, vec![owners_answer()]].concat();
    refused_read(case, request, events, Some("an earlier record\n"), until).await;
}

/// The read meets the first task, where the owner's answer waits with the start, and nothing
/// stands at `--out`. The request is plain, a change of 190,000 letters, and three answers in a
/// name of 100,000 quote characters wait ahead of the owner's: an answer of some 1.39 MB, inside
/// the server's 2 MiB a payload. Rejects a cap sized by one payload, which gives this read. That
/// task lays the instruction and starts the application, two commands of the request's size,
/// some 190,000 bytes each, beside the answer.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_read_out_on_the_first_task_beside_a_waiting_answer_leaves_the_update_to_complete() {
    let id = "read-on-first-task";
    let text = request(id, 120, 240).replace(CHANGE, &"x".repeat(190_000));
    let case = Case::without_worker(Some(&text), None).await;
    let (_, deadline) = case.deadlines();
    let (request, started, _) = case.request();
    let until = started + deadline;
    case.accepted(id, until).await;
    let kept = kept_answers(&case, id, 3, 100_000, until).await;
    assert!(case.answer(id, "ada", until).await.success());
    let events = [kept, vec![owners_answer()]].concat();
    refused_read(case, request, events, None, until).await;
}

/// The read meets the first task, where the owner's answer and a `transfer` to `kai` wait with
/// the start. The request is plain, a change of 190,000 letters, and two answers in a name of
/// 106,000 quote characters wait ahead of the owner's: that task's completion holds an answer
/// some 9,000 bytes under the cap, two commands of the request's size and the transfer's
/// messages. The read is given with the transfer's version 2, the transfer ends at 0,
/// and the update completes behind `kai`'s answer under version 2: the owner's answer and the
/// transfer stand in one task, so no application starts under version 1, the transfer's version
/// is installed, and the new holder is assigned anew (the parent's D4). The first task still lays
/// the owner's instruction, with no `answer by`, since the duty left the owner in that task, and
/// `kai`'s has one (issue 156). Rejects
/// a read refused, or an update ended, by the transfer in its task, a read answered ahead of
/// that transfer, and an owner told to answer by a deadline that hands nothing of its on.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_read_out_on_the_first_task_beside_a_waiting_transfer_is_given() {
    let id = "read-beside-transfer";
    let text = request(id, 120, 240).replace(CHANGE, &"x".repeat(190_000));
    let mut case = Case::without_worker(Some(&text), None).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    case.accepted(id, until).await;
    kept_answers(&case, id, 2, 106_000, until).await;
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
    let layings = history.iter().filter_map(|event| match &event.attributes {
        Some(Attributes::ActivityTaskScheduledEventAttributes(scheduled)) => {
            let input = scheduled.input.as_ref()?.payloads.first()?;
            let input: serde_json::Value = serde_json::from_slice(&input.data).ok()?;
            let binds = input["terms"]["answer_by"].as_bool()?;
            Some((input["name"].as_str()?.to_owned(), binds))
        }
        _ => None,
    });
    let expected = [("ada".to_owned(), false), ("kai".to_owned(), true)];
    assert_eq!(layings.collect::<Vec<_>>(), expected);
    let accepted = Request::read(&case.path("request.json")).expect("the request reads");
    let carried = serde_json::to_string(accepted.file()).map_or(0, |s| s.len());
    let answer = serde_json::to_string(&read).map_or(0, |s| s.len());
    let record = read.len();
    println!("{id}: carried form {carried} bytes, record {record}, answer {answer}");
}
