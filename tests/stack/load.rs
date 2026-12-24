//! A read-out that meets an open workflow task of an update whose record is large. The query's
//! answer travels in that task's completion, beside the task's commands, and the server takes no
//! message above 4 MiB: with no cap on the answer the engine terminates the update, which leaves
//! no result. Above the cap the read-out leaves out the oldest entries of its lists.
//!
//! The reader holds a request's text to 196,608 bytes, so no request makes its record that large
//! alone. Each case's request stands inside that bound, and answers in a name that is not the
//! holder's, of 200 bytes, the most an answer's name holds, make the rest: the record refuses each
//! and keeps it with its name, and nothing bounds their count.

use super::transfer::{owned, versions};
use super::*;
use factory_runtime::workflow;

/// How long the read-out's query is given to reach the server ahead of the worker's start.
pub(super) const QUERY_WAIT: Duration = Duration::from_secs(2);

/// Sends `count` answers by the library's one answer, which the `answer` command calls, each in a
/// name of 200 quote characters. A quote of a name stands as two bytes in the record's text and as
/// four in its encoded answer, so an answer takes some 1,000 bytes there. A process for each of so
/// many would outlast the duty. By hand such an answer, refused since the duty is ada's, takes 957
/// bytes: 800 for the quotes, and 157 for the rest of its six lines.
pub(super) async fn kept_answers(case: &Case, id: &str, count: usize, until: Instant) {
    let name = "\"".repeat(200);
    for _ in 0..count {
        let sent = workflow::answer(&case.client, id, name.clone(), None).await;
        sent.expect("the server takes the answer");
    }
    assert!(Instant::now() < until, "the answers took too long");
}

/// With no worker running and the owner's answer sent, one `record` asks for the read-out into
/// `record.json`, where `standing` stands or nothing, and a worker starts on the open task. The
/// update completes in the owner's name, and the reader ends at status 0 with no line and its
/// file in the place of what stood: one JSON object with the request whole, whose `answers`
/// alone leave entries out, their `left` oldest, and hold the `kept` further refused ones and,
/// last, the owner's, counted.
async fn trimmed_read(
    mut case: Case,
    mut request: Process,
    (left, kept): (usize, usize),
    standing: Option<&str>,
    until: Instant,
) {
    let text = fs::read_to_string(case.path("request.json")).expect("read the request");
    let accepted = Request::read(&case.path("request.json")).expect("the request reads");
    let id = accepted.id().to_owned();
    if let Some(text) = standing {
        case.dir.write("record.json", text);
    }
    let args = ["record", "--request", &id, "--out", "record.json"];
    let mut reader = case.start("record", &args);
    tokio::time::sleep(QUERY_WAIT).await;
    case.start_worker();
    let read = reader.wait(until).await;
    let said = fs::read_to_string(case.path("record.log")).expect("read the reader's log");
    assert_eq!((read.code(), said.as_str()), (Some(0), ""));
    let status = request.wait(until).await;
    assert_eq!(case.status(&id).await, WorkflowExecutionStatus::Completed);
    assert!(status.success(), "request ended with {status}");
    let result = case.result(&id);
    let ended = (result.outcome, result.answered_by.as_deref());
    assert_eq!(ended, (Outcome::Completed, Some("ada")));
    let written = fs::read_to_string(case.path("record.json")).expect("the record's file stands");
    let out: serde_json::Value = serde_json::from_str(&written).expect("one JSON object");
    assert_eq!(out["left_out"], serde_json::json!({ "answers": left }));
    assert_eq!(out["request"]["text"], text);
    let answers = out["answers"].as_array().expect("the answers");
    let verdicts: Vec<_> = answers.iter().map(|a| a["verdict"].as_str()).collect();
    let expected = [vec![Some("refused"); kept], vec![Some("counted")]].concat();
    assert_eq!(verdicts, expected);
    assert_eq!(answers[kept]["name"], "ada");
}

/// The read meets the task of the owner's answer, behind a laying that ended, and an earlier
/// record stands at `--out`. The change holds 98,000 quote characters, a text of 196,237 bytes
/// and an input of some 392,000, and 3,300 answers in a name of 200 quote characters stand
/// ahead of the owner's: an answer of some 3.95 MB, since the record's text escapes the request's
/// once more and each name's quotes. By hand the request's text takes 784,353 bytes of the cap's
/// 1,048,576, eight for each quote of the change and 353 for the rest, which leaves 264,223. The
/// read-out's other members, the owner's answer and `left_out` among them, take 1,288 and three
/// times the length of the case's directory, so 274 answers of 957 bytes, 262,218, stand beside
/// them for a directory of up to 239 bytes, and the 3,026 oldest are left out. Rejects an
/// answer with no cap, beside the application's start, and a refusal of the read.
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
    kept_answers(&case, id, 3_300, until).await;
    assert!(case.answer(id, "ada", until).await.success());
    let standing = Some("an earlier record\n");
    trimmed_read(case, request, (3_026, 274), standing, until).await;
}

/// The read meets the first task, where the owner's answer waits with the start, and nothing
/// stands at `--out`. The request is plain, a change of 190,000 letters, and 1,250 answers in a
/// name of 200 quote characters wait ahead of the owner's: an answer of some 1.39 MB, inside
/// the server's 2 MiB a payload. By hand the request's text takes 190,359 bytes of the cap's
/// 1,048,576, which leaves 858,217. The other members take 1,074 and twice the length of the
/// case's directory, so 895 answers of 957 bytes, 856,515, stand beside them for a directory of up
/// to 314 bytes, and the 355 oldest are left out. Rejects a cap sized by one payload, which gives
/// this read whole. That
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
    kept_answers(&case, id, 1_250, until).await;
    assert!(case.answer(id, "ada", until).await.success());
    trimmed_read(case, request, (355, 895), None, until).await;
}

/// The read meets the first task, where the owner's answer and a `transfer` to `kai` wait with
/// the start. The request is plain, a change of 190,000 letters, and 885 answers in a name of
/// 200 quote characters wait ahead of the owner's: that task's completion holds an answer
/// some 10,000 bytes under the cap, two commands of the request's size and the transfer's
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
    kept_answers(&case, id, 885, until).await;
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
