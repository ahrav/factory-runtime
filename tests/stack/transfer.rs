//! The authority version and `transfer` on the stack, and the answer by version (the parent
//! specification's D2 and D3): competing owners, duplicate delivery, a restart of the worker,
//! one workflow task taken four ways, and a transfer behind the handoff. Two more cases hold a
//! message that is no answer of the present form, and a failed laying in the task of the duty's
//! timer. Each expectation comes from D2 and D3 and from what a case reads in the record, the
//! instruction files, the target, the command's status and the workflow's history.

use super::record::read_out;
use super::replay::failed_tasks;
use super::*;
use serde_json::Value;
use std::time::UNIX_EPOCH;

/// The bound of each wait behind a killed worker: the 10 seconds that a workflow task waited on a
/// killed worker's sticky queue while the worker kept runs between tasks, with a margin. No
/// worker of the cases keeps runs now (issue #122), so no task waits on such a queue.
const STICKY: Duration = Duration::from_secs(15);

impl Case {
    /// Ends the case's worker by SIGKILL, as a crash ends it.
    fn kill_worker(&mut self) {
        drop(self.worker.take().expect("the case's worker"));
    }

    /// Runs `answer` once in the name `name`, naming `authority`, and holds that it counted: it
    /// ends at 0.
    pub(super) async fn answer_as(&self, id: &str, name: &str, authority: u64, until: Instant) {
        let status = self.answer_under(id, name, authority, until).await;
        assert!(status.success(), "answer --as {name} ended with {status}");
    }

    /// Runs `answer` once in the name `name`, naming `authority`, and returns how it ended, as
    /// [`Case::answer`] does.
    pub(super) async fn answer_under(
        &self,
        id: &str,
        name: &str,
        authority: u64,
        until: Instant,
    ) -> ExitStatus {
        let authority = authority.to_string();
        let args = [
            "answer",
            "--request",
            id,
            "--as",
            name,
            "--authority",
            &authority,
        ];
        self.start(&format!("answer-{name}"), &args)
            .wait(until)
            .await
    }

    /// Starts `transfer` of the request `id` to `to` expecting `expect`; its standard output goes
    /// to `transfer-<to>.out.log` and its standard error to `transfer-<to>.log`.
    pub(super) fn transfer(&self, id: &str, to: &str, expect: u64) -> Process {
        let expect = expect.to_string();
        let args = ["transfer", "--request", id, "--to", to, "--expect", &expect];
        self.start(&format!("transfer-{to}"), &args)
    }

    /// What the `transfer` command to `to` wrote: its standard output, then its standard error.
    pub(super) fn said(&self, to: &str) -> String {
        let name = format!("transfer-{to}");
        self.out(&name) + &self.log(&name)
    }

    pub(super) async fn history(&self, id: &str) -> Vec<HistoryEvent> {
        self.client
            .get_workflow_handle::<TargetUpdate>(id)
            .fetch_history(WorkflowFetchHistoryOptions::default())
            .into_events()
            .await
            .expect("read the workflow's history")
    }

    /// The instruction laid for `name`, which stands at `until`.
    pub(super) async fn instruction(&self, id: &str, name: &str, until: Instant) -> String {
        let file = format!("assignments/{name}/{id}.md");
        self.wait_for(&file, until).await;
        fs::read_to_string(self.path(&file)).expect("read the instruction")
    }
}

/// Waits for `process` to end, looking every 10 milliseconds, and returns how it ended with the
/// moment the case saw it end.
async fn ended(process: &mut Process, until: Instant) -> (ExitStatus, SystemTime) {
    loop {
        if let Some(status) = process.child.try_wait().expect("look at the process") {
            return (status, SystemTime::now());
        }
        assert!(
            Instant::now() < until,
            "{} did not end in time",
            process.name
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// The versions of a read-out as `(version, holder, cause)`.
pub(super) fn versions(out: &Value) -> Vec<(u64, String, String)> {
    let entries = out["versions"].as_array().expect("the versions");
    let field = |entry: &Value, name: &str| entry[name].as_str().expect("a string").to_owned();
    (entries.iter())
        .map(|v| {
            (
                v["version"].as_u64().expect("a number"),
                field(v, "holder"),
                field(v, "cause"),
            )
        })
        .collect()
}

/// The answers of a read-out as `(name, verdict)`, with `-` for an answer in nobody's name.
pub(super) fn answers(out: &Value) -> Vec<(String, String)> {
    let entries = out["answers"].as_array().cloned().unwrap_or_default();
    let field = |entry: &Value, name: &str| entry[name].as_str().unwrap_or("-").to_owned();
    (entries.iter())
        .map(|a| (field(a, "name"), field(a, "verdict")))
        .collect()
}

pub(super) fn owned(entries: &[(u64, &str, &str)]) -> Vec<(u64, String, String)> {
    (entries.iter())
        .map(|(v, h, c)| (*v, h.to_string(), c.to_string()))
        .collect()
}

/// Whether the read-out keeps open nothing that can still end, only the deadlines' timers and the
/// awaited answer, and its duty is not moving, which a failed install leaves it (the second review
/// round, C18): two read-outs taken while a laying, a stage, a wait for an attempt or the reply
/// runs can straddle its end.
pub(super) fn at_rest(out: &Value) -> bool {
    let rest =
        |e: &Value| e["kind"] == "answer" || e["kind"] == "timer" && e["deadline"] != "attempt";
    let mut open = out["open"].as_array().into_iter().flatten();
    out["state"] != "moving" && open.all(rest)
}

/// The made delay of group 2, and of a laying's end in one task with a transfer: the transfers
/// reach the server this long ahead of the worker.
pub(super) const AHEAD: Duration = Duration::from_secs(2);

/// Group 2, competing owners: two `transfer` commands that expect version 1, to two names,
/// stand ahead of the worker's first start. One ends at 0 and the other at 1 with the standing
/// version; the record holds version 2 with the winner; the winner's command again ends at 0
/// and the record still stands at version 2; the winner's answer under version 2 completes the
/// update inside the request's deadline counted from the acceptance, with the change once.
/// Rejects a transfer admitted with no compare, the validator's and the handler's both out.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn of_two_transfers_that_expect_one_version_exactly_one_is_taken() {
    let id = "competing-owners";
    let mut case = Case::without_worker(Some(&request(id, 20, 30)), None).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    let accepted = case.accepted(id, until).await;

    let mut kai = case.transfer(id, "kai", 1);
    let mut rue = case.transfer(id, "rue", 1);
    tokio::time::sleep(AHEAD).await;
    case.start_worker();
    let ends = [kai.wait(until).await, rue.wait(until).await];
    let codes: Vec<Option<i32>> = ends.iter().map(ExitStatus::code).collect();
    let (winner, loser) = match codes.as_slice() {
        [Some(0), Some(1)] => ("kai", "rue"),
        [Some(1), Some(0)] => ("rue", "kai"),
        _ => panic!("the two transfers ended with {codes:?}"),
    };
    assert!(case
        .said(winner)
        .contains(&format!("version 2, moving to {winner}")));
    let refused = "expected version 1, the duty stands at version 2";
    assert!(case.said(loser).contains(refused), "{}", case.said(loser));

    let held = |out: &Value| out["holder"] == winner && at_rest(out);
    let out = read_out(&case, id, held, until).await;
    let taken = owned(&[(1, "ada", "accepted"), (2, winner, "transfer")]);
    assert_eq!(versions(&out), taken);
    assert_eq!(out["authority_version"], 2);
    let again = case.transfer(id, winner, 1).wait(until).await;
    assert!(
        again.success(),
        "the winner's command again ended with {again}"
    );
    let out = read_out(&case, id, held, until).await;
    assert_eq!(
        (versions(&out), &out["authority_version"]),
        (taken, &2.into())
    );

    let instruction = case.instruction(id, winner, until).await;
    assert!(instruction.contains("- authority: 2\n"), "{instruction}");
    case.answer_as(id, winner, 2, until).await;
    let status = request.wait(until).await;

    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some(winner));
    assert!(
        case.written() < accepted + deadline,
        "completed behind the deadline"
    );
}

/// A made applier that appends the request's line with no look at the target, once the case wrote the
/// file `second` behind the second answer, which so meets an open update however long its command
/// takes, or 20 seconds behind its start, and writes its evidence.
const BLIND_APPLIER: &str = "#!/bin/sh
n=0
while [ ! -e second ] && [ $n -lt 200 ]; do sleep 0.1; n=$((n + 1)); done
field() { sed -n \"s/^- $1: //p\" \"$2\" | head -n 1; }
printf -- '- %s (request %s)\\n' \"$(field change \"$1\")\" \"$(field request \"$1\")\" \\
    >>\"$(field target \"$1\")/dashboard.md\"
printf '# Application\\n\\nAppended the line.\\n' >\"$2\"
";

/// Group 3, duplicate delivery: the owner's answer twice, the second while the update is open,
/// over an applier that appends with no look. The line stands once, one result is written, the
/// record holds the first answer `counted` and the second `refused`, and the second command ends at
/// 1 with the word `same`. Rejects an application for each answer, and a command that takes the
/// first answer's entry for its own.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn the_same_answer_twice_applies_the_change_once() {
    let id = "duplicate-answer";
    let case = Case::new(Some(&request(id, 20, 30)), Some(BLIND_APPLIER)).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.instruction(id, "ada", until).await;
    case.answer_as(id, "ada", 1, until).await;
    let second = case.answer_under(id, "ada", 1, until).await;
    assert_eq!(second.code(), Some(1));
    let same = format!(
        "factory-runtime: request {id}: same: the answer of ada did not count in the namespace {} \
         of the server at {}: an answer counted already; nothing is owed\n",
        case.namespace,
        address()
    );
    assert_eq!(case.log("answer-ada"), same);
    case.dir.write("second", "");
    let twice = |out: &Value| answers(out).len() == 2 && at_rest(out);
    let out = read_out(&case, id, twice, until).await;
    let read = [("ada", "counted"), ("ada", "refused")].map(|(n, v)| (n.into(), v.into()));
    assert_eq!(answers(&out), read);
    assert_eq!(out["answers"][1]["reason"], "an answer counted already");
    let status = request.wait(until).await;

    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    assert_eq!(case.result(id).outcome, Outcome::Completed);
}

/// Holds that each list of `earlier` stands at the head of the same list of `later`, and that
/// the request, the acceptance's time and the successor are equal in both.
fn kept(earlier: &Value, later: &Value) {
    for field in ["request", "accepted_at", "successor"] {
        assert_eq!(earlier[field], later[field], "{field}");
    }
    for field in ["versions", "instructions", "answers", "actions"] {
        let list = |out: &Value| out[field].as_array().cloned().unwrap_or_default();
        assert!(
            list(later).starts_with(&list(earlier)),
            "{field}: {earlier} {later}"
        );
    }
}

/// Group 4, a restart: the worker is killed with the update open, the owner's answer under
/// version 1 is sent meanwhile, and a worker starts behind the duty's deadline. Every entry that
/// stood ahead of the kill stands unchanged behind the restart; the record holds version 2
/// with the successor and the owner's answer `refused`; two read-outs equal byte for byte
/// across a further restart with no event between them, the second a quarter of the duty's
/// deadline behind the kill, so that the server drops the killed worker's polls ahead of it
/// (issue #252); the successor's answer completes the
/// update inside the request's deadline counted from the acceptance. Rejects state held in the
/// worker, an answer taken ahead of a due handoff, and a host clock in the record.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_restart_behind_the_duty_deadline_keeps_the_record_and_hands_the_duty_on() {
    let id = "worker-restart";
    let mut case = Case::new(Some(&request(id, 6, 40)), None).await;
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    let accepted = case.accepted(id, until).await;

    case.instruction(id, "ada", until).await;
    let laid = |out: &Value| out.get("instructions").is_some();
    let before = read_out(&case, id, laid, until).await;
    case.kill_worker();
    case.send_answer(id, "ada", Some(1)).await;
    assert!(
        started.elapsed() < duty,
        "the owner's answer went out behind the duty's deadline"
    );
    case.sleep_behind_start(id, duty, until).await;
    case.start_worker();

    let to = |out: &Value, name: &str| {
        let laid = out["instructions"].as_array().cloned().unwrap_or_default();
        laid.iter().any(|instruction| instruction["to"] == name)
    };
    let handed = |out: &Value| to(out, "lin") && answers(out).len() == 1;
    let behind = read_out(&case, id, handed, until).await;
    kept(&before, &behind);
    let handoff = owned(&[(1, "ada", "accepted"), (2, "lin", "deadline")]);
    assert_eq!(versions(&behind), handoff);
    assert_eq!(answers(&behind), [("ada".to_owned(), "refused".to_owned())]);
    assert_eq!(behind["answers"][0]["version"], 1);
    let (_, bytes) = case.record(id, "record.json", until).await;
    case.kill_worker();
    case.start_worker();
    tokio::time::sleep(duty / 4).await;
    let (status, again) = case.record(id, "again.json", until).await;
    assert!(
        status.success(),
        "record ended with {status} behind a further restart"
    );
    assert_eq!(
        again, bytes,
        "two read-outs with no event between them differ"
    );

    let instruction = case.instruction(id, "lin", until).await;
    assert!(instruction.contains("- authority: 2\n"), "{instruction}");
    case.answer_as(id, "lin", 2, until).await;
    let status = request.wait(until).await;

    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let result = case.result(id);
    assert_eq!(result.answered_by.as_deref(), Some("lin"));
    assert!(
        case.written() < accepted + deadline,
        "completed behind the deadline"
    );
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    kept(&behind, &closed);
}

/// Group 4, one judgment of one answer: the successor's answer that names no version is refused
/// as the owner's duty while the owner holds it. The worker is stopped, a transfer to the
/// successor is sent with no worker, and a new worker, whose first task rebuilds the record from
/// the history, takes it. Under version 2, the first that the successor holds, the same answer
/// would count. The read-out behind the transfer holds the entry whole as the read-out ahead of
/// the stop did, its `at` equal, with no second one; the successor's further answer completes
/// the update with the change once, and the entry still stands so behind the result. Rejects a
/// restart that judges a stored answer again, at the later task's time or by the later holder.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_answer_judged_ahead_of_a_stop_keeps_its_moment_behind_a_new_workers_transfer() {
    let id = "answer-across-stop";
    let mut case = Case::new(Some(&request(id, 20, 40)), None).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.instruction(id, "ada", until).await;
    assert_eq!(case.answer(id, "lin", until).await.code(), Some(1));
    let judged = |out: &Value| answers(out).len() == 1 && at_rest(out);
    let ahead = read_out(&case, id, judged, until).await;
    assert_eq!(answers(&ahead), [("lin".to_owned(), "refused".to_owned())]);
    assert_eq!(ahead["answers"][0]["reason"], "the duty is ada's");

    let mut worker = case.worker.take().expect("the case's worker");
    worker.terminate();
    assert!(
        worker.wait(until).await.success(),
        "the worker did not stop"
    );
    let mut transfer = case.transfer(id, "lin", 1);
    tokio::time::sleep(AHEAD).await;
    case.start_worker();
    let status = transfer.wait(until).await;
    assert!(status.success(), "{status}: {}", case.said("lin"));
    let moved = |out: &Value| out["authority_version"] == 2 && at_rest(out);
    let behind = read_out(&case, id, moved, until).await;
    assert_eq!(behind["answers"], ahead["answers"], "{behind}");
    assert_eq!(behind["holder"], "lin");

    case.answer_as(id, "lin", 2, until).await;
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    assert_eq!(closed["answers"][0], ahead["answers"][0], "{closed}");
    let verdicts = ["refused", "counted"].map(|v| ("lin".to_owned(), v.to_owned()));
    assert_eq!(answers(&closed), verdicts);
}

/// The four ways of group 5's one task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// The owner's answer sent first, then the transfer; the duty's timer fired.
    AnswerFirst,
    /// The transfer sent first, then the owner's answer; the duty's timer fired.
    TransferFirst,
    /// The transfer alone; the duty's timer fired.
    Duty,
    /// The transfer alone; both timers fired.
    Both,
    /// The transfer alone, expecting the version the duty's deadline takes; its timer fired.
    Behind,
}

/// Group 5's made delay: the transfer reaches the server this long ahead of the answer sent
/// behind it.
const FIRST: Duration = Duration::from_secs(1);

fn completed(event: &HistoryEvent) -> bool {
    event.event_type() == EventType::WorkflowTaskCompleted
}

/// The moment the server recorded `event`.
pub(super) fn time_of(event: &HistoryEvent) -> SystemTime {
    let at = event.event_time.as_ref().expect("an event's time");
    let nanos = u32::try_from(at.nanos).expect("a time's nanoseconds");
    UNIX_EPOCH + Duration::new(u64::try_from(at.seconds).expect("a time"), nanos)
}

/// Group 5's fixture: a first worker takes the acceptance, which arms the timers, and lays the
/// owner's instruction, and is killed; the messages of `way` are sent, its timers fire, and a
/// second worker starts, whose first task holds a transfer to `kai` that expects version 1
/// (2 for `Way::Behind`). It returns the record at rest behind the task. A run whose history does
/// not show the timer's firing and the messages in that one task fails the case with the history's
/// events named, and ahead of that look, where an answer goes with the transfer, so does one whose
/// history holds an accepted update: the transfer, refused at the door, leaves none (issue 144, C30
/// of the later round). A transfer that ends at any status but its way's behind the duty's
/// deadline, one with no outcome among them, fails the case ahead of the history.
async fn one_task(case: &mut Case, id: &str, way: Way, far: Instant) -> Value {
    case.instruction(id, "ada", far).await;
    case.reached(id, EventType::WorkflowTaskCompleted, 2, far)
        .await;
    case.kill_worker();
    let tasks = case
        .history(id)
        .await
        .iter()
        .filter(|e| completed(e))
        .count();
    let mut transfer = match way {
        Way::AnswerFirst => {
            case.send_answer(id, "ada", Some(1)).await;
            case.transfer(id, "kai", 1)
        }
        Way::TransferFirst => {
            let transfer = case.transfer(id, "kai", 1);
            tokio::time::sleep(FIRST).await;
            case.send_answer(id, "ada", Some(1)).await;
            transfer
        }
        Way::Duty | Way::Both => case.transfer(id, "kai", 1),
        Way::Behind => case.transfer(id, "kai", 2),
    };
    let timers = if way == Way::Both { 2 } else { 1 };
    // The worker starts behind the timers' firing: no task waits on the killed worker's own queue
    // (issue #122), so a worker started at their moment can take the task ahead of the firing.
    case.reached(id, EventType::TimerFired, timers, far).await;
    case.start_worker();
    let (status, answered_at) = ended(&mut transfer, far).await;
    // No outcome in the call timeout is no arrangement: the worker starts behind the timers'
    // firing and takes the task at once, inside that timeout's 15 seconds.
    let refused = i32::from(way != Way::Behind);
    assert_eq!(status.code(), Some(refused), "{}", case.said("kai"));

    let events = case.history(id).await;
    let ends: Vec<usize> = (0..events.len())
        .filter(|&i| completed(&events[i]))
        .collect();
    let (from, to) = (ends[tasks - 1], *ends.get(tasks).unwrap_or(&events.len()));
    let task = &events[from..to];
    let count = |kind| task.iter().filter(|e| e.event_type() == kind).count();
    let signals = usize::from(matches!(way, Way::AnswerFirst | Way::TransferFirst));
    let kinds: Vec<EventType> = events.iter().map(|e| e.event_type()).collect();
    assert!(
        signals == 0 || !kinds.contains(&EventType::WorkflowExecutionUpdateAccepted),
        "{id}: the transfer passed the door: {kinds:?}"
    );
    let taken = |kind| {
        let at = events.iter().position(|e| e.event_type() == kind);
        at.is_some_and(|at| ends.iter().rposition(|&end| end < at) == Some(tasks))
    };
    let shown = count(EventType::WorkflowExecutionSignaled) == signals
        && count(EventType::TimerFired) == timers
        && if signals == 1 {
            // Refused at the door, the transfer leaves no event: no further task completed
            // ahead of the command's answer.
            let before = |&&end: &&usize| time_of(&events[end]) <= answered_at;
            ends.iter().filter(before).count() == tasks + 1
        } else {
            taken(EventType::WorkflowExecutionUpdateAccepted)
        };
    assert!(
        shown,
        "{id}: the history does not show the messages and the timer in one task: {kinds:?}"
    );
    read_out(case, id, at_rest, far).await
}

/// Group 5 (a) to (c): the task reads the duty's deadline first, so the duty stands at version 2
/// with the successor by the cause `deadline`, the successor's instruction states version 2,
/// and the transfer that expects 1 ends at 1 with the standing version; where the owner's answer
/// stands in the task, it is `refused`, whichever message was sent first, and the transfer,
/// refused at the door behind it, leaves no event. Where the handler refused the transfer by
/// value, that refusal is its update's outcome, and the same name under the standing version is
/// another update, which is taken.
async fn one_task_hands_the_duty_on(id: &str, way: Way) {
    let mut case = Case::new(Some(&request(id, 4, 40)), None).await;
    let (_, deadline) = case.deadlines();
    let (_request, started, _) = case.request();
    let far = started + deadline;
    let out = one_task(&mut case, id, way, far).await;
    let standing = "expected version 1, the duty stands at version 2";
    assert!(case.said("kai").contains(standing), "{}", case.said("kai"));
    let handoff = owned(&[(1, "ada", "accepted"), (2, "lin", "deadline")]);
    assert_eq!(versions(&out), handoff);
    let instruction = case.instruction(id, "lin", far).await;
    assert!(instruction.contains("- authority: 2\n"), "{instruction}");
    if way != Way::Duty {
        assert_eq!(answers(&out), [("ada".to_owned(), "refused".to_owned())]);
    } else {
        let status = case.transfer(id, "kai", 2).wait(far).await;
        assert!(status.success(), "{}", case.said("kai"));
        assert!(case.said("kai").contains("version 3, moving to kai"));
    }
}

/// Group 5 (a). Rejects an answer taken ahead of a due handoff: the owner's answer then counts
/// and the duty stays at version 1. Rejects a transfer with no validator, which the handler
/// refuses by value: its update then stands accepted in the history.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn one_task_with_the_answer_sent_first_the_transfer_and_the_duty_timer() {
    one_task_hands_the_duty_on("task-answer-first", Way::AnswerFirst).await;
}

/// Group 5 (b), the same with the transfer sent first. Rejects an answer taken ahead of a due
/// handoff.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn one_task_with_the_transfer_sent_first_the_answer_and_the_duty_timer() {
    one_task_hands_the_duty_on("task-transfer-first", Way::TransferFirst).await;
}

/// Group 5 (c). Rejects a handler that compares no version: the duty then moves twice. Rejects
/// an update id made of the name alone: the second command then returns the first one's refusal.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn one_task_with_a_transfer_and_the_duty_timer() {
    one_task_hands_the_duty_on("task-duty-timer", Way::Duty).await;
}

/// Group 5 (d): the task reads the request's deadline first, so the update fails at its
/// assignment under version 1 with no instruction of the successor, and the transfer ends at 1
/// as closed.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn one_task_with_a_transfer_and_both_timers() {
    let id = "task-both-timers";
    let mut case = Case::new(Some(&request(id, 4, 6)), None).await;
    let (mut request, started, _) = case.request();
    let far = started + 2 * STICKY;
    let out = one_task(&mut case, id, Way::Both, far).await;
    assert!(
        case.said("kai").contains("the duty is closed"),
        "{}",
        case.said("kai")
    );
    assert_eq!(versions(&out), owned(&[(1, "ada", "accepted")]));
    let status = request.wait(far).await;
    assert!(!status.success(), "request ended with {status}");
    assert_eq!(case.result(id).outcome, Outcome::Failed(Stage::Assignment));
    assert_eq!(case.assignments(), ["ada/task-both-timers.md"]);
}

/// Group 5 beside (c): the transfer of the one task expects version 2, which the duty's
/// deadline takes ahead of it in D2's order, though the record of the last task stands at 1.
/// The transfer ends at 0 with version 3 held by `kai`. Rejects a validator that refuses at the
/// door, by the record of the last task, a transfer that the task's own order takes (a finding of
/// a second reviewer, W2).
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn one_task_with_a_transfer_that_expects_the_handoffs_version() {
    let id = "task-behind-handoff";
    let mut case = Case::new(Some(&request(id, 4, 40)), None).await;
    let (_, deadline) = case.deadlines();
    let (_request, started, _) = case.request();
    let far = started + deadline;
    let out = one_task(&mut case, id, Way::Behind, far).await;
    assert!(case.said("kai").contains("version 3, moving to kai"));
    let moved = [
        (1, "ada", "accepted"),
        (2, "lin", "deadline"),
        (3, "kai", "transfer"),
    ];
    assert_eq!(versions(&out), owned(&moved));
}

/// Group 6 beside the handoff, with no worker until the duty's deadline has passed: the first
/// workflow task holds the handoff to `lin` and a transfer that expects version 2, so the duty
/// stands at version 3 with `kai`, the task schedules the install of version 3 alone, and `kai`'s
/// answer completes the update. Rejects a first task that also schedules the install its
/// acceptance names, of version 2, which the record no longer names (panel finding C4). A run
/// whose history does not show the transfer in the first task, which starts behind the duty's
/// deadline and ahead of the request's, fails with the history's events named: there the install
/// of version 2 is the record's own.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_first_task_behind_the_handoff_installs_the_records_version_alone() {
    let id = "first-task-behind-handoff";
    let mut case = Case::without_worker(Some(&request(id, 2, 40)), None).await;
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    case.sleep_behind_start(id, duty + Duration::from_secs(1), until)
        .await;
    let mut kai = case.transfer(id, "kai", 2);
    tokio::time::sleep(AHEAD).await;
    case.start_worker();
    let status = kai.wait(until).await;
    assert!(
        status.success(),
        "transfer ended with {status}: {}",
        case.said("kai")
    );
    assert!(case.said("kai").contains("version 3, moving to kai"));
    case.instruction(id, "kai", until).await;
    case.answer_as(id, "kai", 3, until).await;
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");

    let events = case.history(id).await;
    let accepted = (events.iter())
        .position(|e| e.event_type() == EventType::WorkflowExecutionUpdateAccepted)
        .expect("the transfer's acceptance");
    let first = (events.iter())
        .find(|e| e.event_type() == EventType::WorkflowTaskStarted)
        .map(time_of)
        .expect("a started task");
    let behind = first >= time_of(&events[0]) + duty && first < time_of(&events[0]) + deadline;
    let kinds: Vec<EventType> = events.iter().map(|e| e.event_type()).collect();
    assert!(
        events[..accepted].iter().filter(|e| completed(e)).count() == 1 && behind,
        "{id}: the history does not show the transfer in the first task: {kinds:?}"
    );
    let installs: Vec<Option<u64>> = (events.iter())
        .filter_map(|e| match &e.attributes {
            Some(Attributes::ActivityTaskScheduledEventAttributes(scheduled))
                if scheduled
                    .activity_type
                    .as_ref()
                    .is_some_and(|kind| kind.name.contains("install")) =>
            {
                let input = scheduled.input.as_ref().and_then(|i| i.payloads.first());
                let input = input.and_then(|i| serde_json::from_slice::<Value>(&i.data).ok());
                Some(input.and_then(|i| i["version"].as_u64()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        installs,
        [Some(3)],
        "the versions of the scheduled installs"
    );
    let out = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let moved = [
        (1, "ada", "accepted"),
        (2, "lin", "deadline"),
        (3, "kai", "transfer"),
    ];
    assert_eq!(versions(&out), owned(&moved));
}

/// Group 6, a transfer behind the handoff, then no answer: the transfer that expects version 2
/// hands the duty to its name under version 3, with its instruction, and the update fails at its
/// assignment at the request's deadline counted from the acceptance. Rejects a transfer that
/// arms a deadline again.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_transfer_behind_the_handoff_keeps_the_requests_deadline() {
    let id = "transfer-behind-handoff";
    let case = Case::new(Some(&request(id, 4, 8)), None).await;
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let accepted = case.accepted(id, started + deadline).await;

    case.instruction(id, "lin", started + deadline).await;
    let status = case.transfer(id, "kai", 2).wait(started + deadline).await;
    assert!(
        status.success(),
        "transfer ended with {status}: {}",
        case.said("kai")
    );
    assert!(case.said("kai").contains("version 3, moving to kai"));
    let instruction = case.instruction(id, "kai", started + deadline).await;
    assert!(instruction.contains("- authority: 3\n"), "{instruction}");
    let status = request.wait(started + deadline + duty).await;

    assert!(!status.success(), "request ended with {status}");
    assert_eq!(case.result(id).outcome, Outcome::Failed(Stage::Assignment));
    let replied = case.replied(id).await;
    assert!(
        replied >= accepted + deadline,
        "replied ahead of the deadline"
    );
    assert!(
        replied < accepted + deadline + duty,
        "replied as late as a deadline armed again"
    );
    let out = read_out(
        &case,
        id,
        |out| out["state"] == "closed",
        started + deadline + duty,
    )
    .await;
    let moved = [
        (1, "ada", "accepted"),
        (2, "lin", "deadline"),
        (3, "kai", "transfer"),
    ];
    assert_eq!(versions(&out), owned(&moved));
}

/// A transfer while no worker runs ends at 3 once its call timeout of 15 seconds passes with no
/// outcome. Behind a worker's start the same command again ends at 0, and the record holds the
/// version it raised, once. A transfer that expects version 0 is then refused with the standing
/// version, as any other, and no workflow task fails. Rejects a transfer that reports an outcome
/// it did not have, an update id that the same command does not repeat, and a compare that fails
/// the task of a well-formed transfer at the least version a caller can state.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_transfer_with_no_outcome_ends_at_3_and_the_same_command_settles_it() {
    let id = "transfer-no-worker";
    let mut case = Case::without_worker(Some(&request(id, 30, 60)), None).await;
    let (_, deadline) = case.deadlines();
    let (_request, started, _) = case.request();
    let until = started + deadline;
    case.accepted(id, until).await;

    let status = case.transfer(id, "kai", 1).wait(until).await;
    assert_eq!(status.code(), Some(3), "{}", case.said("kai"));
    let unsettled = "factory-runtime: request transfer-no-worker: the transfer is neither taken \
                     nor refused yet: no outcome came in 15s; the same command again returns its \
                     outcome, and record shows the version only where it was taken\n";
    assert_eq!(case.log("transfer-kai"), unsettled);
    case.start_worker();
    let again = case.transfer(id, "kai", 1).wait(until).await;
    assert!(again.success(), "{}", case.said("kai"));
    let kai = |out: &Value| out["holder"] == "kai" && at_rest(out);
    let out = read_out(&case, id, kai, until).await;
    let taken = owned(&[(1, "ada", "accepted"), (2, "kai", "transfer")]);
    assert_eq!(versions(&out), taken);
    let least = case.transfer(id, "rue", 0).wait(until).await;
    assert_eq!(least.code(), Some(1), "{}", case.said("rue"));
    let standing = "expected version 0, the duty stands at version 2";
    assert!(case.said("rue").contains(standing), "{}", case.said("rue"));
    let failed = failed_tasks(&case.history(id).await, false, Instant::now());
    assert_eq!(failed.err(), None, "a workflow task failed");
}

impl Case {
    /// Sends the update `id` one signal of the name `answer` whose input holds a payload for each
    /// of `payloads`, its text in its payload encoding, as a client other than the `answer`
    /// command sends it.
    async fn signal_answer_with(&self, id: &str, payloads: &[(&str, &str)]) {
        use temporalio_client::grpc::WorkflowService;
        use temporalio_client::tonic;
        use temporalio_common::protos::temporal::api::common::v1::{
            Payload, Payloads, WorkflowExecution,
        };
        use temporalio_common::protos::temporal::api::workflowservice::v1::SignalWorkflowExecutionRequest;

        let payload = |(encoding, input): &(&str, &str)| Payload {
            metadata: [("encoding".to_owned(), encoding.as_bytes().to_vec())].into(),
            data: input.as_bytes().to_vec(),
            ..Default::default()
        };
        let request = SignalWorkflowExecutionRequest {
            namespace: self.namespace.clone(),
            workflow_execution: Some(WorkflowExecution {
                workflow_id: id.to_owned(),
                run_id: String::new(),
            }),
            signal_name: "answer".to_owned(),
            input: Some(Payloads {
                payloads: payloads.iter().map(payload).collect(),
            }),
            identity: "a client other than the answer command".to_owned(),
            request_id: format!("{id}-{payloads:?}"),
            ..Default::default()
        };
        self.client
            .clone()
            .signal_workflow_execution(tonic::Request::new(request))
            .await
            .expect("the server takes the signal");
    }
}

/// A message of the earlier form, an answer that is a name alone, a payload that is no JSON,
/// an object of the present form in a payload of another encoding, two such objects in one
/// input, and an object that repeats its name, the owner's last, reach the update from a client
/// other than the `answer` command. None is an answer of the present form: the record counts
/// each among the refused answers of nobody's name, with its reason where it lists it, and no
/// workflow task fails; as
/// nobody answers again, the update fails at its assignment at the request's deadline. Rejects
/// an answer's input that fails to decode, which fails the task that takes it and every task
/// behind it, so the update writes no result, and an answer read from a payload of any encoding,
/// from the first of several, or by the last value of a repeated name, which counts in the
/// owner's name.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_message_of_the_earlier_form_is_refused_and_fails_no_task() {
    let id = "earlier-form";
    let case = Case::new(Some(&request(id, 2, 6)), None).await;
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.instruction(id, "ada", until).await;
    let object = r#"{"name": "ada"}"#;
    let twice = r#"{"name": "noor", "name": "ada"}"#;
    let inputs: [&[(&str, &str)]; 5] = [
        &[("json/plain", "\"ada\"")],
        &[("binary/plain", "ada")],
        &[("binary/plain", object)],
        &[("json/plain", object), ("json/plain", object)],
        &[("json/plain", twice)],
    ];
    let reason =
        "the answer is no object with a string name and an optional whole-number authority";
    let twice_named = "the answer repeats its name";
    // The record lists the last three of these, so the first three are read ahead of the others.
    let rounds = [
        (&inputs[..3], Value::Null, [reason; 3]),
        (&inputs[3..], Value::from(5), [reason, reason, twice_named]),
    ];
    for (sent, count, listed) in rounds {
        for payloads in sent {
            case.signal_answer_with(id, payloads).await;
        }
        let read = |out: &Value| {
            answers(out).len() == 3 && out["refused"]["others"] == count && at_rest(out)
        };
        let out = read_out(&case, id, read, until).await;
        let nobody = ("-".to_owned(), "refused".to_owned());
        assert_eq!(answers(&out), vec![nobody; 3]);
        for (answer, reason) in listed.into_iter().enumerate() {
            assert_eq!(out["answers"][answer]["reason"], reason);
        }
    }
    let status = request.wait(until + duty).await;

    assert!(!status.success(), "request ended with {status}");
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Failed(Stage::Assignment));
    assert_eq!(result.answered_by, None);
    let failed = failed_tasks(&case.history(id).await, false, Instant::now());
    assert_eq!(failed.err(), None, "a workflow task failed");
}

/// A worker in the test's own process that takes workflow tasks alone, or activity tasks alone,
/// on the library's own workflow and activities. With the two apart, a case holds the
/// workflow's tasks back while an activity ends, so the activity's end stands in the history
/// with what reaches the workflow behind it, and one task takes them together.
pub(super) struct Part {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Part {
    /// A worker of the namespace that takes workflow tasks alone, those of an allocation on the
    /// duties' queue among them, or, with `commands`, one that
    /// takes activity tasks alone and runs the two commands.
    pub(super) fn start(namespace: &str, commands: Option<(&str, &str)>) -> Part {
        Part::held(namespace, commands, None)
    }

    /// The same worker, which with `hold` waits at that hold wherever the workflow's function
    /// returns, with the task of that return in its hands and its completion unsent.
    pub(super) fn held(
        namespace: &str,
        commands: Option<(&str, &str)>,
        hold: Option<std::sync::Arc<Hold>>,
    ) -> Part {
        use factory_runtime::connection::Target;
        use std::sync::atomic::Ordering;
        use temporalio_common::worker::WorkerDeploymentOptions;
        use temporalio_sdk::workflow_interceptors::WorkflowInterceptorConstructor;
        use temporalio_sdk::{Runtime, Worker, WorkerOptions};

        let words = |command: &str| command.split_whitespace().map(str::to_owned).collect();
        let commands: Option<(Vec<String>, Vec<String>)> =
            commands.map(|(apply, verify)| (words(apply), words(verify)));
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stopped = stop.clone();
        let address = Target::from_env().unwrap_or_else(|e| panic!("{e}")).address;
        let namespace = namespace.to_owned();
        let thread = std::thread::spawn(move || {
            let tokio = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("a runtime of the worker's own");
            tokio.block_on(async move {
                let target = Target { address, namespace };
                let client = target.connect().await.unwrap_or_else(|e| panic!("{e}"));
                let runtime = Runtime::from_current_tokio(Default::default()).expect("a runtime");
                let options = WorkerOptions::new(TASK_QUEUE);
                let options = match commands {
                    None => options
                        .register_workflow::<TargetUpdate>()
                        .expect("the workflow registers"),
                    Some((apply, verify)) => options.register_activities(Activities::new(
                        apply,
                        verify,
                        Default::default(),
                    )),
                };
                let build = WorkerDeploymentOptions::from_build_id("stack-part".to_owned());
                // As the shipped worker, it keeps no run between tasks (issue #122).
                let options = options
                    .deployment_options(build)
                    // As the shipped worker's; the library's own hold is 2.4 seconds of a timeout of 3.
                    .max_heartbeat_throttle_interval(factory_runtime::workflow::HEARTBEAT_INTERVAL)
                    .max_cached_workflows(0_usize);
                let options = match hold {
                    None => options,
                    Some(hold) => {
                        let at_the_end =
                            WorkflowInterceptorConstructor::new(move |_| AtTheEnd(hold.clone()));
                        options.register_workflow_interceptors(vec![at_the_end])
                    }
                };
                let options = options.build();
                let until = async move {
                    while !stopped.load(Ordering::Relaxed) {
                        tokio::time::sleep(POLL).await;
                    }
                };
                Worker::new(&runtime, client, options)
                    .expect("a worker")
                    .run_until(until)
                    .await
                    .expect("the worker ran to its stop");
            });
        });
        Part {
            stop,
            thread: Some(thread),
        }
    }
}

/// A hold at the return of the workflow's function, in a worker of a case's own: once armed, the
/// worker's thread waits there, behind the function's last step and ahead of the completion of
/// its task, until the case lets it pass or opens the hold, or 8 seconds have passed, short of
/// the 10 seconds that the server gives a workflow task. It changes no command: the completion
/// that the worker then sends is the one the function made.
#[derive(Default)]
pub(super) struct Hold {
    state: std::sync::Mutex<Held>,
    moved: std::sync::Condvar,
}

/// A hold's state: whether it is armed, how many returns have come to it while it was, and how
/// many of them the case let pass.
#[derive(Default)]
struct Held {
    armed: bool,
    came: usize,
    passed: usize,
}

impl Hold {
    /// Arms the hold: each return of the workflow's function from now on waits at it.
    pub(super) fn arm(&self) {
        self.state.lock().expect("the hold").armed = true;
    }

    /// Waits until `count` returns of the workflow's function have come to the hold.
    pub(super) async fn reached(&self, count: usize, until: Instant) {
        while self.state.lock().expect("the hold").came < count {
            assert!(Instant::now() < until, "no return reached the hold in time");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    /// Lets the return that waits go on; the next one waits.
    pub(super) fn pass(&self) {
        self.state.lock().expect("the hold").passed += 1;
        self.moved.notify_all();
    }

    /// Opens the hold for good: a return that waits goes on, and no later one waits.
    pub(super) fn open(&self) {
        self.state.lock().expect("the hold").armed = false;
        self.moved.notify_all();
    }

    /// The worker's side: waits here while the hold is armed and this return has not passed.
    fn wait(&self) {
        let mut state = self.state.lock().expect("the hold");
        if !state.armed {
            return;
        }
        state.came += 1;
        let mine = state.came;
        let waits = |state: &mut Held| state.armed && state.passed < mine;
        let bound = Duration::from_secs(8);
        let (mut state, bounded) = (self.moved)
            .wait_timeout_while(state, bound, waits)
            .expect("the hold");
        // A hold that nobody moved in its bound opens itself, so no later return waits.
        if bounded.timed_out() {
            state.armed = false;
        }
    }
}

/// The workflow's interceptor of [`Hold`]: it passes every call on as it came, and waits at the
/// hold behind the return of the workflow's function.
struct AtTheEnd(std::sync::Arc<Hold>);

impl temporalio_sdk::workflow_interceptors::WorkflowInterceptor for AtTheEnd {
    fn execute<'a>(
        &'a self,
        _ctx: temporalio_sdk::workflow_interceptors::WorkflowInterceptorContext,
        input: temporalio_sdk::workflow_interceptors::ExecuteWorkflowInput,
        next: temporalio_sdk::workflow_interceptors::WorkflowNext<
            'a,
            temporalio_sdk::workflow_interceptors::ExecuteWorkflowInput,
            temporalio_sdk::workflow_interceptors::WorkflowInterceptorFuture<
                'a,
                temporalio_sdk::workflow_interceptors::ExecuteWorkflowResult,
            >,
        >,
    ) -> temporalio_sdk::workflow_interceptors::WorkflowInterceptorFuture<
        'a,
        temporalio_sdk::workflow_interceptors::ExecuteWorkflowResult,
    > {
        temporalio_sdk::workflow_interceptors::WorkflowInterceptorFuture::new(async move {
            let ended = next.run(input).await;
            self.0.wait();
            ended
        })
    }
}

impl Drop for Part {
    /// Stops the worker: it takes no new task and ends behind those it holds, which the drop
    /// waits for unless the case fails.
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(thread) = self.thread.take().filter(|_| !std::thread::panicking()) {
            thread.join().expect("the worker's thread");
        }
    }
}

impl Case {
    /// The moment at which the workflow of `id` asked for its one reply, the activity that writes
    /// the result, by the clock of the server, which counts the deadlines. The result file's own
    /// time is no measure of a deadline: the kernel stamps a file from a clock that it moves on
    /// at its ticks, so a file written behind a moment can carry a time ahead of it (issue #252).
    pub(super) async fn replied(&self, id: &str) -> SystemTime {
        let reply = ActivityDefinition::name(&Activities::reply);
        let events = self.history(id).await;
        let asked = events.iter().filter(|event| schedules(event, reply));
        let asked: Vec<SystemTime> = asked.map(time_of).collect();
        assert_eq!(asked.len(), 1, "the replies that the workflow asked for");
        asked[0]
    }

    /// Waits until the history of `id` holds `count` events of the kind `kind`.
    pub(super) async fn reached(&self, id: &str, kind: EventType, count: usize, until: Instant) {
        loop {
            let events = self.history(id).await;
            let held = events.iter().filter(|e| e.event_type() == kind).count();
            if held >= count {
                return;
            }
            assert!(
                Instant::now() < until,
                "{held} of {count} events {kind:?} in time"
            );
            tokio::time::sleep(POLL).await;
        }
    }
}

/// The duty's timer fires and the laying of the owner's instruction fails for good,
/// a directory standing at its name, while no worker takes workflow tasks, and the next one takes
/// both in one task, and the duty is handed on: the duty goes to the
/// successor under version 2, the failed laying is the end of an action the record no longer
/// names and counts for nothing, and the successor's answer completes the update. The order of a failed laying against a deadline that a task reaches with no timer fired, which this case does not tell apart, is held by the plain walk of `tests/transitions.rs`.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_failed_laying_in_one_task_with_the_duty_timer_hands_the_duty_on() {
    let id = "failed-laying";
    let case = Case::without_worker(Some(&request(id, 2, 40)), None).await;
    let (_, deadline) = case.deadlines();
    let script = |name: &str| format!("sh {}", case.path(name).display());
    let (apply, verify) = (script(case.applier), script("verify.sh"));
    let workflows = Part::start(&case.namespace, None);
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.accepted(id, until).await;
    fs::create_dir_all(case.path(&format!("assignments/ada/{id}.md")))
        .expect("lay a directory at the instruction's name");
    case.reached(id, EventType::WorkflowTaskCompleted, 1, until)
        .await;
    drop(workflows);
    let _activities = Part::start(&case.namespace, Some((&apply, &verify)));
    case.reached(id, EventType::ActivityTaskFailed, 1, until)
        .await;
    case.reached(id, EventType::TimerFired, 1, until).await;
    let _workflows = Part::start(&case.namespace, None);
    case.reached(id, EventType::WorkflowTaskCompleted, 2, until)
        .await;
    let events = case.history(id).await;
    let ends: Vec<usize> = (0..events.len())
        .filter(|&i| completed(&events[i]))
        .collect();
    let task = &events[ends[0]..ends[1]];
    let kinds = [EventType::TimerFired, EventType::ActivityTaskFailed];
    let together = kinds.map(|kind| task.iter().any(|e| e.event_type() == kind));
    assert_eq!(
        together,
        [true, true],
        "the timer and the failed laying took two tasks"
    );

    case.instruction(id, "lin", until).await;
    case.answer_as(id, "lin", 2, until).await;
    let status = request.wait(until).await;

    assert!(status.success(), "request ended with {status}");
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("lin"));
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
}

/// A made applier: two seconds behind its start, the made delay that lets a transfer reach the
/// update ahead of the application's end, it applies as the shipped applier does.
const SLOW_APPLIER: &str = "#!/bin/sh
sleep 2
exec sh \"$(dirname \"$0\")/apply.sh\" \"$@\"
";

/// A transfer in one task with the end of the open application: the owner's answer opened the
/// application, no worker takes workflow tasks while it runs, and a transfer to `kai` that
/// expects version 1 reaches the update ahead of its end. The next workflow worker takes both in
/// one task: the transfer ends at 0 with version 2 and reads ahead of the end (the parent's D4
/// and D5), so the application's entry stays `unknown` and its end counts for nothing; the
/// transfer took the update back to the assignment, so its line says that an instruction is laid
/// for `kai`; behind the install's return the target is read ahead of any application under
/// version 2 (E1), the read finds the change, and the update completes in the owner's name with
/// the change once and no second application. Rejects a late completion that is counted, a
/// second application behind one of unknown end with no read, and a taken outcome that carries
/// the stage that was open ahead of the transfer, under which the line says that `kai` is asked
/// nothing.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_transfer_in_one_task_with_the_applications_end_applies_once() {
    beside_the_applications_end("transfer-over-application", First::Transfer).await;
}

/// The same with the end first: the history holds the application's passed end when the transfer
/// is sent, and one task takes the two. A task reads its transfers ahead of its ends, so the
/// application still ends `unknown`, and the read behind the install finds the change: one
/// effective change and one result. Rejects a task that takes the two in the order of the
/// history, under which the application reads `completed`, its verification is left open and the
/// transfer asks nothing of `kai`.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_applications_end_ahead_of_a_transfer_of_its_task_ends_unknown() {
    beside_the_applications_end("end-ahead-of-transfer", First::End).await;
}

/// Which of the two reaches the server first: the transfer, or the application's end.
#[derive(Clone, Copy, PartialEq, Eq)]
enum First {
    Transfer,
    End,
}

/// The case of a transfer in one task with the application's end, whichever came `first`.
async fn beside_the_applications_end(id: &str, first: First) {
    let case = Case::without_worker(Some(&request(id, 20, 40)), Some(SLOW_APPLIER)).await;
    let (_, deadline) = case.deadlines();
    let script = |name: &str| format!("sh {}", case.path(name).display());
    let (apply, verify) = (script(case.applier), script("verify.sh"));
    let workflows = Part::start(&case.namespace, None);
    let _activities = Part::start(&case.namespace, Some((&apply, &verify)));
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.instruction(id, "ada", until).await;
    case.send_answer(id, "ada", Some(1)).await;
    case.reached(id, EventType::ActivityTaskScheduled, 2, until)
        .await;
    drop(workflows);
    let sent = (first == First::Transfer).then(|| case.transfer(id, "kai", 1));
    case.reached(id, EventType::ActivityTaskCompleted, 2, until)
        .await;
    let mut transfer = match sent {
        Some(transfer) => transfer,
        None => {
            let transfer = case.transfer(id, "kai", 1);
            tokio::time::sleep(AHEAD).await;
            transfer
        }
    };
    let _workflows = Part::start(&case.namespace, None);
    let status = transfer.wait(until).await;
    assert!(
        status.success(),
        "transfer ended with {status}: {}",
        case.said("kai")
    );
    let laid = format!(
        "request {id}: version 2, moving to kai in the namespace {}; the record reads moving until \
         the install has returned, and then an instruction is laid for kai at \
         assignments/kai/{id}.md beside the result\n",
        case.namespace
    );
    assert_eq!(case.out("transfer-kai"), laid);
    let status = request.wait(until).await;

    assert!(status.success(), "request ended with {status}");
    let events = case.history(id).await;
    let nth = |kind, n: usize| {
        let mut of = (0..events.len()).filter(|&i| events[i].event_type() == kind);
        of.nth(n).expect("the event stands in the history")
    };
    let (apply_end, accepted) = (
        nth(EventType::ActivityTaskCompleted, 1),
        nth(EventType::WorkflowExecutionUpdateAccepted, 0),
    );
    // The task that took the application's end is the one whose completion the transfer's
    // acceptance follows.
    let took = (apply_end..events.len()).find(|&i| completed(&events[i]));
    let behind = (0..accepted).rev().find(|&i| completed(&events[i]));
    assert_eq!(
        took, behind,
        "the transfer and the application's end took two tasks"
    );
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let result = case.result(id);
    assert_eq!(result.answered_by.as_deref(), Some("ada"));
    let out = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let taken = owned(&[(1, "ada", "accepted"), (2, "kai", "transfer")]);
    assert_eq!(versions(&out), taken);
    let field = |key: &str| -> Vec<Value> {
        let actions = out["actions"].as_array().expect("the actions");
        actions.iter().map(|action| action[key].clone()).collect()
    };
    assert_eq!(field("kind"), ["apply", "install", "verify"], "{out}");
    assert_eq!(field("outcome"), ["unknown", "completed", "completed"]);
    assert_eq!(field("reason")[0], "the duty moved while it was open");
    assert_eq!(field("found")[2], "present", "{out}");
}

/// The message a case sends in the task of the owner's laying's end.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Beside {
    Answer,
    Transfer,
}

/// The owner's laying ends while no worker takes workflow tasks, and `beside` reaches the update
/// behind it: the owner's answer under version 1, or a transfer to `kai` that expects 1. The next
/// workflow worker takes both in one task, and its handler moves the record on ahead of the
/// laying's end. Returns the case with its read-out at rest, and the transfer where one ran.
async fn laying_in_one_task_with(id: &str, beside: Beside) -> (Case, Value, Option<Process>) {
    let case = Case::without_worker(Some(&request(id, 20, 40)), None).await;
    let (_, deadline) = case.deadlines();
    let script = |name: &str| format!("sh {}", case.path(name).display());
    let (apply, verify) = (script(case.applier), script("verify.sh"));
    let workflows = Part::start(&case.namespace, None);
    let (request, started, _) = case.request();
    let until = started + deadline;

    case.accepted(id, until).await;
    case.reached(id, EventType::WorkflowTaskCompleted, 1, until)
        .await;
    drop(workflows);
    let activities = Part::start(&case.namespace, Some((&apply, &verify)));
    case.reached(id, EventType::ActivityTaskCompleted, 1, until)
        .await;
    let transfer = match beside {
        Beside::Answer => {
            case.send_answer(id, "ada", Some(1)).await;
            None
        }
        Beside::Transfer => {
            let transfer = case.transfer(id, "kai", 1);
            // The transfer reaches the server ahead of the worker that takes the laying's end.
            tokio::time::sleep(AHEAD).await;
            Some(transfer)
        }
    };
    let workflows = Part::start(&case.namespace, None);
    case.reached(id, EventType::WorkflowTaskCompleted, 2, until)
        .await;
    let events = case.history(id).await;
    let ends: Vec<usize> = (0..events.len())
        .filter(|&i| completed(&events[i]))
        .collect();
    let task = &events[ends[0]..ends[1]];
    let laid = task
        .iter()
        .any(|e| e.event_type() == EventType::ActivityTaskCompleted);
    let signalled = task
        .iter()
        .any(|e| e.event_type() == EventType::WorkflowExecutionSignaled);
    let accepted = events[ends[1]..]
        .iter()
        .take_while(|e| e.event_type() != EventType::WorkflowTaskScheduled)
        .any(|e| e.event_type() == EventType::WorkflowExecutionUpdateAccepted);
    let message = match beside {
        Beside::Answer => signalled,
        Beside::Transfer => accepted,
    };
    assert!(
        laid && message,
        "the laying's end and the message took two tasks"
    );
    let out = read_out(&case, id, at_rest, until).await;
    drop((request, workflows, activities));
    (case, out, transfer)
}

/// The owner's laying ends in one task with the owner's answer, which counts in its handler
/// ahead of the laying's end, and with a transfer that is taken in its handler: the record lists
/// the owner's instruction under version 1 in both, as `record::task` lists a laying that stands
/// read first. Rejects a driver whose record drops a laying that stands where a message of its
/// task moved the record on (the second reviewer's W1, the panel's C56).
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_laying_that_stands_is_listed_behind_an_answer_or_a_transfer_of_its_task() {
    for (id, beside) in [
        ("laying-beside-answer", Beside::Answer),
        ("laying-beside-transfer", Beside::Transfer),
    ] {
        let (case, out, transfer) = laying_in_one_task_with(id, beside).await;
        if let Some(mut transfer) = transfer {
            let status = transfer.wait(Instant::now() + STICKY).await;
            assert!(status.success(), "{}", case.said("kai"));
        }
        let laid = &out["instructions"][0];
        assert_eq!(
            (&laid["to"], &laid["version"]),
            (&"ada".into(), &1.into()),
            "{out}"
        );
    }
}
