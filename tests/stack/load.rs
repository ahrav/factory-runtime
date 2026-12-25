//! A read-out that meets an open workflow task of an update whose record is large. The query's
//! answer travels in that task's completion, beside the task's commands, and the server takes no
//! message above 4 MiB: with no cap on the answer the engine terminates the update, which leaves
//! no result. Above the cap the read-out leaves out the oldest entries of its lists.
//!
//! The reader holds a request's text to 196,608 bytes, and of the refused answers in one name a
//! record keeps the last three, so neither makes a record that large alone: the names that held the
//! duty do, by the entries of each move and by each name's own refused answers. Each case above the
//! cap starts its update from a record of the case's own that stands under the cap, as a resume
//! starts a checkpoint's, since each move on the stack takes tasks of its own; the answers sent
//! behind that start bring the record above the cap.

use super::transfer::{owned, versions};
use super::*;
use factory_runtime::update::record::{self, Acted, Event, Laying, Record};
use factory_runtime::workflow;

/// How long the read-out's query is given to reach the server ahead of the worker's start.
pub(super) const QUERY_WAIT: Duration = Duration::from_secs(2);

/// The cap on a read-out's answer.
const CAP: usize = 1_048_576;

/// The `n`th name that [`far_moved`] moves the duty to, of 200 bytes, the most a name holds.
pub(super) fn holder(n: u64) -> String {
    format!("{n:03}{}", "a".repeat(197))
}

/// Starts the update of the case's request from a record that a checkpoint can hold, one under the
/// cap: behind the owner's instruction the duty moved `moves` times, the `n`th time to
/// [`holder`]`(n)`, each move with its install returned and its instruction laid. Returns the
/// moment of the acceptance, 2 seconds ahead of the start, from which both deadlines count.
pub(super) async fn far_moved(case: &Case, moves: u64) -> Instant {
    let ahead = Duration::from_secs(2);
    let (started, accepted) = (Instant::now() - ahead, SystemTime::now() - ahead);
    let request = Request::read(&case.path("request.json")).expect("the request reads");
    let runs = case.path(&format!("runs/{}/install", request.id()));
    let laid = |name: String, version| Event::Laid {
        name,
        version,
        ended: Laying::Laid,
    };
    let mut tasks = vec![laid("ada".to_owned(), 1)];
    for n in 1..=moves {
        let evidence = runs.join(format!("attempt-{n}/evidence.md"));
        tasks.push(Event::Transfer {
            to: holder(n),
            expect: n,
        });
        tasks.push(Event::Installed {
            number: n as usize,
            ended: Acted::Completed(evidence),
        });
        tasks.push(laid(holder(n), n + 1));
    }
    let record = Record::accept(request, accepted).expect("the acceptance reads");
    let record = (1..).zip(tasks).fold(record, |record, (n, event)| {
        record::task(record, vec![event], accepted + Duration::from_millis(n))
    });
    let whole = workflow::capped(record.read_out());
    assert!(whole.is_ok(), "no checkpoint holds this record: {whole:?}");
    let resumed = workflow::resume(&case.client, &record).await;
    resumed.expect("the server takes the update");
    started
}

/// Has each of the `moves` - 1 names that [`far_moved`]'s duty left answer four times, by the
/// library's one answer, which the `answer` command calls: a process for each of so many would
/// outlast the duty. The record refuses each, since the last name holds the duty, and keeps three
/// of each name beside their count. By hand a kept one takes [`KEPT_BYTES`] of the read-out's
/// answer, 382 for an entry that names the greatest version, in a name of 200 bytes, and 214 for
/// its reason, which names the holder; and a name's count takes 266.
pub(super) async fn kept_answers(case: &Case, id: &str, moves: u64, until: Instant) {
    for n in 1..moves {
        for _ in 0..4 {
            let sent = workflow::answer(
                &case.client,
                id,
                holder(n),
                Some(u64::MAX),
                workflow::token(),
            )
            .await;
            sent.expect("the server takes the answer");
        }
    }
    assert!(Instant::now() < until, "the answers took too long");
}

/// The bytes of the query's answer that one kept answer of [`kept_answers`] takes.
const KEPT_BYTES: usize = 382 + 214;

/// How many answers a read-out of the case leaves out under the cap: by hand the whole one, with
/// `left_out`, takes `bytes` of the query's answer and `paths` times the length of the case's
/// directory, and each answer that goes is one of [`kept_answers`].
pub(super) fn left_out(case: &Case, bytes: usize, paths: usize) -> usize {
    let directory = case.dir.path().as_os_str().len();
    (bytes + paths * directory - CAP).div_ceil(KEPT_BYTES)
}

/// With no worker running and answers sent behind [`far_moved`], one `record` asks for the
/// read-out into `record.json`, where `standing` stands or nothing, and a worker starts on the
/// open task. The reader ends at status 0 with no line and its file in the place of what stood: one
/// JSON object with the request whole, whose `answers` alone leave entries out, their `left`
/// oldest, and hold the rest of the three refused ones of each name that the duty left and, last,
/// the holder's, `last`. The counts stand whole beside them: four for each name that the duty
/// left, those with no entry listed among them.
async fn trimmed_read(
    case: &mut Case,
    (id, moves): (&str, u64),
    left: usize,
    last: &str,
    standing: Option<&str>,
    until: Instant,
) {
    if let Some(text) = standing {
        case.dir.write("record.json", text);
    }
    let args = ["record", "--request", id, "--out", "record.json"];
    let mut reader = case.start("record", &args);
    tokio::time::sleep(QUERY_WAIT).await;
    case.start_worker();
    let read = reader.wait(until).await;
    let said = fs::read_to_string(case.path("record.log")).expect("read the reader's log");
    assert_eq!((read.code(), said.as_str()), (Some(0), ""));
    let written = fs::read_to_string(case.path("record.json")).expect("the record's file stands");
    let out: serde_json::Value = serde_json::from_str(&written).expect("one JSON object");
    assert_eq!(out["left_out"], serde_json::json!({ "answers": left }));
    let text = fs::read_to_string(case.path("request.json")).expect("read the request");
    assert_eq!(out["request"]["text"], text);
    let answers = out["answers"].as_array().expect("the answers");
    let verdicts: Vec<_> = answers.iter().map(|a| a["verdict"].as_str()).collect();
    let kept = 3 * (moves as usize - 1) - left;
    let expected = [vec![Some("refused"); kept], vec![Some(last)]].concat();
    assert_eq!(verdicts, expected);
    assert_eq!(answers[kept]["name"], holder(moves));
    let four = |n| serde_json::json!({ "name": holder(n), "count": 4 });
    let counts: Vec<_> = (1..moves).map(four).collect();
    assert_eq!(out["refused"], serde_json::json!({ "held": counts }));
}

/// Waits for the update `id` to complete, and holds its result to the answer of `name`.
async fn completes_by(case: &Case, id: &str, name: &str, until: Instant) {
    let status = case.closed(id, until).await;
    assert_eq!(status, WorkflowExecutionStatus::Completed);
    let result = case.result(id);
    let ended = (result.outcome, result.answered_by.as_deref());
    assert_eq!(ended, (Outcome::Completed, Some(name)));
}

/// The read meets the task of the holder's answer, behind a laying that ended, and an earlier
/// record stands at `--out`. The change holds 98,000 quote characters, a text of 196,237 bytes
/// and an input of some 392,000, the duty moved 80 times, and 79 names answer four times each
/// ahead of the holder. By hand the whole read-out takes 1,072,294 bytes and 166 times the length
/// of the case's directory: 785,185 for the request and the members beside the lists, 32,151 for
/// the versions, 47,677 for the instructions, 141,614 for the answers, 21,061 for their counts and
/// 44,606 for the actions. So some 50 of the 237 refused answers go, and up to a directory of 280
/// bytes the answers stay the longest list. Rejects an answer with no cap, beside the
/// application's start, and a refusal of the read.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_read_out_on_the_task_of_the_owners_answer_leaves_the_update_to_complete() {
    let (id, moves) = ("read-on-task", 80);
    let text = request(id, 120, 240).replace(CHANGE, &r#"\""#.repeat(98_000));
    let mut case = Case::new(Some(&text), None).await;
    let (_, deadline) = case.deadlines();
    let until = far_moved(&case, moves).await + deadline;
    case.instruction(id, &holder(moves), until).await;
    driver::stop_idle_worker(&mut case, id, until).await;
    kept_answers(&case, id, moves, until).await;
    case.send_answer(id, &holder(moves), Some(moves + 2)).await;
    let left = left_out(&case, 1_072_294, 166);
    let standing = Some("an earlier record\n");
    let of = (id, moves);
    trimmed_read(&mut case, of, left, "counted", standing, until).await;
    completes_by(&case, id, &holder(moves), until).await;
}

/// The read meets the first task, where the holder's answer waits with the start, and nothing
/// stands at `--out`. The request is plain, a change of 190,000 letters, the duty moved 250 times,
/// and 249 names answer four times each ahead of the holder. By hand the whole read-out takes
/// 1,086,570 bytes and 503 times the length of the case's directory, inside the server's 2 MiB a
/// payload: 191,230 for the request and the members beside the lists, 99,399 for the versions,
/// 148,369 for the instructions, 445,661 for the answers, 66,281 for their counts and 135,630 for
/// the actions. So some 100 of the 747 refused answers of those names go, and up to a directory of
/// 340 bytes the answers stay the longest list. Rejects a cap sized by one payload, which gives
/// this read whole. That task takes the version that the start owes and starts its install, a
/// command of the request's size, some 190,000 bytes, beside the answer; so it refuses the
/// holder's answer, which the record lists last, and the holder's next one, behind its
/// instruction, completes the update.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_read_out_on_the_first_task_beside_a_waiting_answer_leaves_the_update_to_complete() {
    let (id, moves) = ("read-on-first-task", 250);
    let text = request(id, 120, 240).replace(CHANGE, &"x".repeat(190_000));
    let mut case = Case::without_worker(Some(&text), None).await;
    let (_, deadline) = case.deadlines();
    let until = far_moved(&case, moves).await + deadline;
    kept_answers(&case, id, moves, until).await;
    case.send_answer(id, &holder(moves), Some(moves + 1)).await;
    let left = left_out(&case, 1_086_570, 503);
    trimmed_read(&mut case, (id, moves), left, "refused", None, until).await;
    case.instruction(id, &holder(moves), until).await;
    case.answer_as(id, &holder(moves), moves + 2, until).await;
    completes_by(&case, id, &holder(moves), until).await;
}

/// The read meets the first task, where the owner's answer and a `transfer` to `kai` wait with
/// the start. The read is given with the transfer's version 2, the transfer ends at 0,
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
    let mut case = Case::without_worker(Some(&request(id, 120, 240)), None).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    case.accepted(id, until).await;
    case.send_answer(id, "ada", None).await;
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
}
