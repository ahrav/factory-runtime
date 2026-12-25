//! The cutover and the rollback rehearsed across two builds of the worker (docs/VERIFICATION.md,
//! "The cutover and the rollback rehearsed", which numbers the steps as the messages below do):
//! one update moves from the first build's worker to the second's by a transfer to its successor,
//! the first build's late application is refused at the target, and the application whose
//! acknowledgement was lost is read and not applied again. With the earlier build's program that
//! `./check.sh` hands the tests the case runs forward, the earlier build first, and back, the head
//! first, side by side; with none it runs once on the head. Beside them step 12 reads out
//! under each build a duty that the earlier one closed, and a case of its own does so for two
//! duties that closed at the assignment behind an end that a build ahead of issue 154 lists in no
//! entry. Each run has its own id, namespace and
//! directory, and each wait ends at the latest at the request's deadline from its start.

use super::effect::OWN_WORKER;
use super::record::read_out;
use super::replay::{answer, checked, completed_by, reset, EARLIER};
use super::transfer::{answers, owned, versions};
use super::*;
use futures::FutureExt;
use serde_json::Value;
use std::panic::AssertUnwindSafe;
use temporalio_common::protos::temporal::api::enums::v1::TaskQueueKind;

/// The case's applier. It hands the instruction, its change taken out, to the example's applier,
/// which compares the stated version with the stored one and stores an admitted one, and ends at
/// that applier's status where it is above 0. Behind status 0 an instruction that holds a change
/// appends the request's line with no look at the target; behind its first append, which it marks
/// by the file `appended`, it keeps the instruction as `late.md`, waits for the file `answered`,
/// which the case writes once the owner's `answer` has read its verdict from that worker, and kills
/// the worker that started
/// it, by [`OWN_WORKER`]. So a second admitted application shows as a second line.
const APPLIER: &str = r#"set -eu
here=$(dirname "$0")
field() { sed -n "s/^- $1: //p" "$2" | head -n 1; }
sed '/^- change: /d' "$1" >"$here/install-$$.md"
status=0
sh "$here/apply.sh" "$here/install-$$.md" "$2" || status=$?
[ "$status" -eq 0 ] || exit "$status"
change=$(field change "$1")
[ -n "$change" ] || exit 0
printf -- '- %s (request %s)\n' "$change" "$(field request "$1")" >>"$(field target "$1")/dashboard.md"
[ ! -e "$here/appended" ] || exit 0
cp -- "$1" "$here/late.md"
n=0
until [ -e "$here/answered" ]; do
    [ "$n" -lt 400 ] || exit 1
    n=$((n + 1))
    sleep 0.1
done
own_worker
: >"$here/appended"
kill -KILL "$worker"
"#;

const WORKER: [&str; 5] = [
    "worker",
    "--apply",
    "sh made-apply.sh",
    "--verify",
    "sh verify.sh",
];

/// The made delay: the transfer reaches the server this long ahead of the second build's worker.
const AHEAD: Duration = Duration::from_secs(2);

/// How far ahead of its deadline step 6 gives up on `request`, so that its last read of the history
/// has time to be answered and the failure states the rows.
const LAST_READ: Duration = Duration::from_secs(1);

/// Whether `event` ends the activity that the event `scheduled` scheduled.
fn ends(event: &HistoryEvent, scheduled: i64) -> bool {
    match &event.attributes {
        Some(Attributes::ActivityTaskCompletedEventAttributes(end)) => {
            end.scheduled_event_id == scheduled
        }
        Some(Attributes::ActivityTaskFailedEventAttributes(end)) => {
            end.scheduled_event_id == scheduled
        }
        Some(Attributes::ActivityTaskTimedOutEventAttributes(end)) => {
            end.scheduled_event_id == scheduled
        }
        _ => false,
    }
}

/// The events that schedule an application: the id of each, and the most attempts that the
/// engine may make of it by the retry policy of its schedule, 0 where that sets no bound.
fn applications(events: &[HistoryEvent]) -> Vec<(i64, i32)> {
    let apply = ActivityDefinition::name(&Activities::apply);
    let most = |event: &HistoryEvent| match &event.attributes {
        Some(Attributes::ActivityTaskScheduledEventAttributes(scheduled)) => {
            let policy = scheduled.retry_policy.as_ref();
            policy.map_or(0, |policy| policy.maximum_attempts)
        }
        _ => 0,
    };
    let scheduled = events.iter().filter(|event| schedules(event, apply));
    scheduled
        .map(|event| (event.event_id, most(event)))
        .collect()
}

/// Awaits `call`, a call of a sibling module's helper to the server, which sets no deadline of its
/// own, and fails the run at `step` where the server has not answered by `until`.
async fn bounded<T>(
    id: &str,
    step: u8,
    until: Instant,
    call: impl std::future::Future<Output = T>,
) -> T {
    tokio::time::timeout_at(until.into(), call)
        .await
        .unwrap_or_else(|_| panic!("{id}, step {step}: the server did not answer in time"))
}

/// One run: `first` carries the update `id` to the owner's answer and dies in its application,
/// `second` to its result behind a transfer to the successor.
async fn run(id: &str, first: &Path, second: &Path) {
    let applier = format!("#!/bin/sh\n{OWN_WORKER}{APPLIER}");
    let case = Case::without_worker(Some(&request(id, 20, 30)), Some(&applier)).await;
    let start = |program: &Path, name: &str, args: &[&str]| {
        Process::start(program, name, case.dir.path(), &case.namespace, args)
    };
    let (_, deadline) = case.deadlines();
    let file = case.path("request.json");
    let file = file.to_str().expect("a UTF-8 path");

    // 1. The first build's worker, on the case's applier, and its `request`.
    let mut worker = start(first, "worker-1", &WORKER);
    let first_id = worker.child.id().to_string();
    case.dir.write("worker.pid", &worker.recorded());
    let started = Instant::now();
    let mut request = start(first, "request", &["request", file]);
    let until = started + deadline;

    // 2. Its `answer` to the owner's instruction, under version 1, behind the task that took the
    // end of its laying: an answer over an open laying commands a cancel that a build ahead of
    // issue 260 does not give.
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    bounded(id, 2, until, driver::at_rest(&case, id, until)).await;
    let args = ["answer", "--request", id, "--as", "ada", "--authority", "1"];
    let status = start(first, "answer-ada", &args).wait(until).await;
    assert!(
        status.success(),
        "{id}, step 2: the answer ended with {status}"
    );
    case.dir.write("answered", "");

    // 3. The applier changes the target and kills its worker.
    case.signalled("appended", until).await;
    let status = worker.wait(until).await;
    assert!(
        !status.success(),
        "{id}, step 3: the worker ended with {status}"
    );
    let once = format!("{DASHBOARD}{}\n", line(id));
    assert_eq!(case.dashboard(), once, "{id}, step 3: the target");
    let events = bounded(id, 3, until, checked(&case, id, until)).await;
    let stopped = events.len();
    let applied = applications(&events);
    let ended = |(at, _): &(i64, i32)| events.iter().any(|event| ends(event, *at));
    assert!(
        applied.len() == 1 && !applied.iter().any(ended),
        "{id}, step 3: the applications {applied:?} of the history, one with no end; the rows:\n{:#?}",
        list::rows(&events)
    );

    // 4. The sticky queue reset, the second build's transfer is sent with no worker running.
    bounded(id, 4, until, reset(&case, id)).await;
    let to = ["transfer", "--request", id, "--to", "lin", "--expect", "1"];
    let mut transfer = start(second, "transfer-lin", &to);

    // 5. Behind the made delay the second build's worker starts and the transfer is taken.
    tokio::time::sleep(AHEAD).await;
    let second_worker = start(second, "worker-2", &WORKER);
    let second_id = second_worker.child.id().to_string();
    let status = transfer.wait(until).await;
    let said = case.said("lin");
    assert!(
        status.success(),
        "{id}, step 5: transfer ended with {status}: {said}"
    );
    // The head prints the first form alone; an earlier build may print the form that stood before it.
    let head = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));
    let earlier = second != head && said.contains("version 2, held by lin");
    assert!(
        said.contains("version 2, moving to lin") || earlier,
        "{id}, step 5: {said}"
    );

    // 6. `request` ends at 0, with no failed or timed-out workflow task; the transfer's acceptance
    // stands in the first task the second worker completed.
    let status = loop {
        let events = bounded(id, 6, until, checked(&case, id, until)).await;
        if let Some(status) = request.child.try_wait().expect("look at request") {
            break status;
        }
        let rows = list::rows(&events);
        assert!(
            Instant::now() + LAST_READ < until,
            "{id}, step 6: request did not end in time; the rows:\n{rows:#?}"
        );
        tokio::time::sleep(POLL).await;
    };
    // The run has ended, so no try of its last task is under way at this read.
    bounded(id, 6, until, case.closed(id, until)).await;
    let events = bounded(id, 6, until, checked(&case, id, until)).await;
    let rows = list::rows(&events);
    assert!(
        status.success(),
        "{id}, step 6: request ended with {status}; the rows:\n{rows:#?}"
    );
    let completed = |at: &usize| events[*at].event_type() == EventType::WorkflowTaskCompleted;
    let first_task = (stopped..events.len())
        .find(completed)
        .expect("a task behind the stop");
    let accepted = events[first_task..]
        .iter()
        .take_while(|event| event.event_type() != EventType::WorkflowTaskScheduled)
        .any(|event| event.event_type() == EventType::WorkflowExecutionUpdateAccepted);
    assert!(
        accepted,
        "{id}, step 6: the transfer was not accepted in the second worker's first task; the \
         rows:\n{rows:#?}"
    );

    // 7. The target stores version 2.
    let store = case.path(&format!("dashboard/{id}.authority"));
    let stored = || fs::read_to_string(&store).unwrap_or_default();
    assert_eq!(stored(), "2\n", "{id}, step 7: the stored version");

    // 9's line once, read ahead of the late application, so that a second application by the
    // second build's worker does not read as the late one's of step 8.
    assert_eq!(case.dashboard(), once, "{id}, step 9: the target");

    // 8. The first build's application instruction once more through the case's applier.
    let late =
        fs::read_to_string(case.path("late.md")).expect("the first application's instruction");
    assert!(late.contains("- authority: 1\n"), "{id}, step 8: {late}");
    let sh = Path::new("sh");
    let args = ["made-apply.sh", "late.md", "late-evidence.md"];
    let status = Process::start(sh, "late", case.dir.path(), &case.namespace, &args)
        .wait(until)
        .await;
    assert_eq!(
        status.code(),
        Some(3),
        "{id}, step 8: the late application ended with {status}"
    );
    let evidence = fs::read_to_string(case.path("late-evidence.md")).unwrap_or_default();
    assert!(
        evidence.contains("- stated: 1\n- stored: 2\n"),
        "{id}, step 8: the evidence {evidence:?}"
    );
    assert_eq!(case.dashboard(), once, "{id}, step 8: the target");
    assert_eq!(stored(), "2\n", "{id}, step 8: the stored version");

    // 9. The result in the owner's name, one application, which the engine may attempt once.
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed, "{id}, step 9");
    assert_eq!(result.answered_by.as_deref(), Some("ada"), "{id}, step 9");
    let most: Vec<i32> = (applications(&events).iter())
        .map(|(_, most)| *most)
        .collect();
    assert_eq!(
        most,
        [1],
        "{id}, step 9: the attempts that the engine may make of each application; the \
         rows:\n{rows:#?}"
    );

    // 10. The closed record.
    let closed = read_out(&case, id, |out| out["state"] == "closed", until);
    let out = bounded(id, 10, until, closed).await;
    let moved = owned(&[(1, "ada", "accepted"), (2, "lin", "transfer")]);
    assert_eq!(versions(&out), moved, "{id}, step 10: {out}");
    assert!(
        out["versions"][1]["installed_at"].is_string(),
        "{id}, step 10: {out}"
    );
    let counted = [("ada".to_owned(), "counted".to_owned())];
    assert_eq!(answers(&out), counted, "{id}, step 10: {out}");
    assert_eq!(
        out["answers"][0]["version"], 1,
        "{id}, step 10: the version of the answer: {out}"
    );
    let keys = ["kind", "version", "holder", "outcome", "found"];
    let entries = out["actions"].as_array().expect("the actions");
    let actions: Vec<Value> = (entries.iter())
        .map(|action| keys.map(|key| action[key].clone()).to_vec().into())
        .collect();
    let due = serde_json::json!([
        ["apply", 1, "ada", "unknown", "present"],
        ["install", 2, "lin", "completed", null],
        ["verify", 2, "lin", "completed", "present"],
    ]);
    assert_eq!(Value::from(actions), due, "{id}, step 10: {out}");

    // 11. Each workflow task completed by the worker of its side of the stop, the first behind it
    // on the workflow's own queue.
    let behind = events[stopped..]
        .iter()
        .find_map(|event| match &event.attributes {
            Some(Attributes::WorkflowTaskScheduledEventAttributes(scheduled)) => {
                scheduled.task_queue.clone()
            }
            _ => None,
        });
    let behind = behind
        .as_ref()
        .map(|queue| (queue.name.as_str(), queue.kind()));
    assert_eq!(
        behind,
        Some((TASK_QUEUE, TaskQueueKind::Normal)),
        "{id}, step 11: the first task behind the stop; the rows:\n{rows:#?}"
    );
    let ahead = completed_by(&events[..stopped]).len();
    let workers = completed_by(&events);
    let side = |task| if task < ahead { &first_id } else { &second_id };
    let sides: Vec<&str> = (0..workers.len()).map(|task| side(task).as_str()).collect();
    assert_eq!(
        workers, sides,
        "{id}, step 11: the workers of the workflow tasks; the rows:\n{rows:#?}"
    );
}

/// Where `head` does not hold `earlier`, as the path of member names and places from the top, or
/// none where it holds it: every member of an object of `earlier` stands in `head`'s with an equal
/// value at every depth, an object of `head` may hold further members, and two lists are of equal
/// length and compared entry by entry.
fn unheld(earlier: &Value, head: &Value) -> Option<String> {
    match (earlier, head) {
        (Value::Object(earlier), Value::Object(head)) => {
            earlier.iter().find_map(|(name, value)| {
                let at = match head.get(name) {
                    Some(held) => unheld(value, held)?,
                    None => String::new(),
                };
                Some(format!(".{name}{at}"))
            })
        }
        (Value::Array(earlier), Value::Array(head)) if earlier.len() == head.len() => {
            let mut pairs = earlier.iter().zip(head).enumerate();
            pairs.find_map(|(n, (earlier, head))| Some(format!("[{n}]{}", unheld(earlier, head)?)))
        }
        _ => (earlier != head).then(String::new),
    }
}

/// Step 12's comparison on four made pairs: equal; an object of the head, inside a list, with a
/// member more, held one way and not the other, where the member is one that the head dropped; one
/// value changed; and a list of the head one entry longer. Rejects a comparison of the text, one
/// of the top members alone, one that passes a dropped member, and one that compares two lists as
/// far as the shorter goes.
#[test]
fn a_read_out_holds_an_earlier_one_with_further_members_and_no_other_difference() {
    let pair = |laid: Value| serde_json::json!({ "state": "closed", "instructions": laid });
    let earlier = pair(serde_json::json!([{ "to": "ada", "version": 1 }]));
    let more = pair(serde_json::json!([{ "to": "ada", "version": 1, "outcome": "laid" }]));
    let changed = pair(serde_json::json!([{ "to": "ada", "version": 2 }]));
    let longer = pair(serde_json::json!([{ "to": "ada", "version": 1 }, { "version": 1 }]));
    let at = |place: &str| Some(place.to_owned());
    assert_eq!(unheld(&earlier, &earlier.clone()), None);
    assert_eq!(unheld(&earlier, &more), None);
    assert_eq!(unheld(&more, &earlier), at(".instructions[0].outcome"));
    assert_eq!(unheld(&earlier, &changed), at(".instructions[0].version"));
    assert_eq!(unheld(&earlier, &longer), at(".instructions"));
}

/// The read-out of the duty `id` that `program`'s `record` writes at `out` in the case's
/// directory, by the worker that runs.
async fn recorded(case: &Case, program: &Path, id: &str, out: &str, until: Instant) -> String {
    let args = ["record", "--request", id, "--out", out];
    let mut record = Process::start(program, out, case.dir.path(), &case.namespace, &args);
    let status = record.wait(until).await;
    assert!(
        status.success(),
        "{id}, read out as in step 12: {out}: {status}"
    );
    fs::read_to_string(case.path(out)).expect("the read-out")
}

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).expect("the read-out is JSON")
}

/// Step 12: one duty that `earlier` closes at a failed application, read out by `earlier`'s worker
/// and `record` and then, with that worker gone, by `head`'s. The head's read-out holds every
/// member of the earlier build's with an equal value ([`unheld`]), so a build whose record gained a
/// member passes; where the two are one build, the read-outs are equal bytes. Rejects a build that
/// does not replay such a duty, one that drops or renames a member, one that changes a value, and
/// one whose list holds an entry more or fewer.
async fn closed(id: &str, earlier: &Path, head: &Path) {
    let case = Case::without_worker(Some(&request(id, 20, 30)), Some("exit 1\n")).await;
    let start = |program: &Path, name: &str, args: &[&str]| {
        Process::start(program, name, case.dir.path(), &case.namespace, args)
    };
    let until = Instant::now() + case.deadlines().1;
    let worker = start(earlier, "worker-1", &WORKER);
    let mut request = start(earlier, "request", &["request", "request.json"]);
    let laid = format!("assignments/ada/{id}.md");
    case.wait_for(&laid, until).await;
    bounded(id, 12, until, driver::at_rest(&case, id, until)).await;
    answer(&case, earlier, id, "ada", &[0], until).await;
    request.wait(until).await;
    let first = recorded(&case, earlier, id, "earlier.json", until).await;
    let failed = first.contains("\"failed_stage\": \"application\"");
    assert!(failed, "{id}, step 12: {first}");
    drop(worker);
    let _worker = start(head, "worker-2", &WORKER);
    let second = recorded(&case, head, id, "head.json", until).await;
    if earlier == head {
        assert_eq!(second, first, "{id}, step 12: the read-outs of one build");
    }
    let at = unheld(&parsed(&first), &parsed(&second));
    assert!(
        at.is_none(),
        "{id}, step 12: the head's read-out does not hold the earlier build's at {}:\n{first}\n{second}",
        at.unwrap_or_default()
    );
}

/// Two duties that the earlier build, or the head where none is given, closed at the assignment,
/// each read out by that build and then, with its worker gone, by the head: one whose owner's
/// laying met other bytes at its instruction's name, and one whose address the worker resolved to no
/// holder. The head lists that end in `instructions` as `failed` with a reason (issue 154), where a
/// build ahead of it lists none, so the two lists can differ in length and step 12's comparison
/// would fail; every other member of the earlier read-out stands in the head's by that comparison.
/// Rejects a head that does not replay such a duty, one that lists the end in no entry or under
/// another holder, version or file, and one that changes a member beside the list.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_duty_closed_behind_a_failed_laying_or_resolution_reads_out_with_that_end_under_the_head()
{
    let head = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));
    let earlier = std::env::var_os(EARLIER).map(PathBuf::from);
    let earlier = earlier.as_deref().unwrap_or(head);
    for (id, held) in [("closed-unlaid", true), ("closed-unresolved", false)] {
        let mut text = request(id, 20, 30);
        if !held {
            text = text.replace("\"owner\": \"ada\", \"successor\": \"lin\", ", "");
        }
        let case = Case::without_worker(Some(&text), Some("exit 1\n")).await;
        let start = |program: &Path, name: &str, args: &[&str]| {
            Process::start(program, name, case.dir.path(), &case.namespace, args)
        };
        let until = Instant::now() + case.deadlines().1;
        let mut request = start(earlier, "request", &["request", "request.json"]);
        case.accepted(id, until).await;
        let instruction = case.path(&format!("assignments/ada/{id}.md"));
        if held {
            fs::create_dir_all(case.path("assignments/ada")).expect("make the owner's directory");
            fs::write(&instruction, "# Another instruction\n").expect("lay other bytes");
        }
        let worker = start(earlier, "worker-1", &WORKER);
        request.wait(until).await;
        let mut first = parsed(&recorded(&case, earlier, id, "earlier.json", until).await);
        assert_eq!(
            first["result"]["failed_stage"], "assignment",
            "{id}: {first}"
        );
        drop(worker);
        let _worker = start(head, "worker-2", &WORKER);
        let mut second = parsed(&recorded(&case, head, id, "head.json", until).await);

        let listed = second["instructions"].take();
        let (at, reason) = (&listed[0]["at"], &listed[0]["reason"]);
        let mut entry = serde_json::json!({
            "version": 1, "at": at, "outcome": "failed", "reason": reason,
        });
        if held {
            entry["to"] = "ada".into();
            entry["file"] = instruction.to_str().expect("a UTF-8 path").into();
        }
        assert_eq!(listed, serde_json::json!([entry]), "{id}: {second}");
        let said = |value: &Value| value.as_str().is_some_and(|said| !said.is_empty());
        assert!(said(at) && said(reason), "{id}: {listed}");
        if let Some(first) = first.as_object_mut() {
            first.remove("instructions");
        }
        assert_eq!(unheld(&first, &second), None, "{id}:\n{first}\n{second}");
    }
}

/// P4 to P7 of the parent specification, each way across the two builds: the line once and one
/// attempt of the application; the raised version stored at the target and the former holder's
/// late application refused there, with both versions in its evidence and the target unchanged;
/// the application of lost acknowledgement read and not applied again; one holder for each
/// version, and each workflow task completed by the worker of its side of the stop, with 0 failed
/// and 0 timed-out tasks. Rejects an applier that stores no admitted version (step 7), one whose
/// comparison with the stored version is never true (step 8), and a record that opens no read
/// where one is due (step 6, where the second worker is the head's); a workflow that lets the
/// engine attempt the application again, which the run's history holds as one schedule all the
/// same (step 9); an `answer` that sends no version, which the record counts for the first
/// holder as it counts one under version 1, and a record that takes the raised version and
/// leaves its install with the former holder (step 10).
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_update_moves_between_the_two_builds_each_way_and_applies_once() {
    let head = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));
    let earlier = std::env::var_os(EARLIER).map(PathBuf::from);
    let runs = match earlier.as_deref() {
        Some(earlier) => vec![
            ("rehearsal-forward", earlier, head),
            ("rehearsal-back", head, earlier),
        ],
        None => vec![("rehearsal-head", head, head)],
    };
    for (id, first, second) in &runs {
        let (first, second) = (first.display(), second.display());
        println!("{id}: the first worker, request and answer of {first}; the transfer and the second worker of {second}");
    }
    let runs = (runs.iter())
        .map(|(id, first, second)| AssertUnwindSafe(run(id, first, second)).catch_unwind());
    let closed = closed("rehearsal-closed", earlier.as_deref().unwrap_or(head), head);
    let closed = AssertUnwindSafe(closed).catch_unwind();
    // Each goes on to its own end, so a pair that fails in two of them names both steps.
    let (runs, closed) = tokio::join!(futures::future::join_all(runs), closed);
    let passed = closed.is_ok() && runs.iter().all(Result::is_ok);
    assert!(passed, "a run failed, at the step its message names");
}
