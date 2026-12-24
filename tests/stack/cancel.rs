//! A cancel request on the stack (issue 185): a client of the server asks the engine to cancel an
//! update, which the runtime takes as the request's deadline. Each case ends with one result
//! file, a completed workflow and no activity cancelled; the results come from the request's
//! deadline as D5, D6 and E2 have it, and the activities from the workflow's history.

use super::checkpoint::SLOW_INSTALL;
use super::*;
use factory_runtime::update::rfc3339;
use serde_json::{json, Value};
use temporalio_client::WorkflowCancelOptions;

/// A made applier: at an application it says that it runs and waits for the case's word, at most
/// 60 seconds, ahead of the shipped applier; an install runs the shipped one at once.
const HELD_APPLIER: &str = "#!/bin/sh
if grep -q '^- change: ' \"$1\"; then
    : >applying
    n=0
    while [ ! -e released ] && [ $n -lt 60 ]; do sleep 1; n=$((n + 1)); done
fi
exec sh apply.sh \"$@\"
";

impl Case {
    async fn cancel(&self, id: &str) {
        self.client
            .get_workflow_handle::<TargetUpdate>(id)
            .cancel(WorkflowCancelOptions::default())
            .await
            .expect("the server takes the cancel request");
    }

    /// Waits for the end of `request` of the update `id`, which a cancel request ended, and holds
    /// what each such end has: status 1, a completed workflow whose history holds one cancel
    /// request, and of the activities the ones of `run` in their order, each ended with none
    /// cancelled. Returns the result file's text and its object.
    async fn ended_by_cancel(
        &self,
        id: &str,
        mut request: Process,
        run: &[&str],
        until: Instant,
    ) -> (String, Value) {
        assert_eq!(request.wait(until).await.code(), Some(1));
        assert_eq!(self.status(id).await, WorkflowExecutionStatus::Completed);
        let history = self.history(id).await;
        let count = |kind| history.iter().filter(|e| e.event_type() == kind).count();
        assert_eq!(count(EventType::WorkflowExecutionCancelRequested), 1);
        assert_eq!(count(EventType::ActivityTaskCancelRequested), 0);
        assert_eq!(count(EventType::ActivityTaskCanceled), 0);
        let scheduled: Vec<&str> = (history.iter())
            .filter_map(|event| match &event.attributes {
                Some(Attributes::ActivityTaskScheduledEventAttributes(scheduled)) => scheduled
                    .activity_type
                    .as_ref()
                    .map(|kind| kind.name.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(scheduled, run);
        let text = fs::read_to_string(self.path("result.json")).expect("read the result");
        let result = serde_json::from_str(&text).expect("the result is JSON");
        (text, result)
    }
}

/// The names of the activities, as the worker registers them.
fn named(names: &[&str]) -> Vec<&'static str> {
    (names.iter())
        .map(|name| match *name {
            "resolve" => ActivityDefinition::name(&Activities::resolve),
            "assign" => ActivityDefinition::name(&Activities::assign),
            "install" => ActivityDefinition::name(&Activities::install),
            "apply" => ActivityDefinition::name(&Activities::apply),
            "verify" => ActivityDefinition::name(&Activities::verify),
            _ => ActivityDefinition::name(&Activities::reply),
        })
        .collect()
}

/// The result of the update `id` that failed at its assignment.
fn failed_assignment(id: &str) -> Value {
    json!({
        "version": 0, "id": id, "outcome": "failed", "failed_stage": "assignment",
        "live_adoption": "pending",
    })
}

/// A cancel request over an open assignment, its instruction laid: the reply alone follows, and
/// the result reads `failed` at `assignment`; the target stands. Rejects a reply that takes the
/// workflow's cancellation, which leaves no result file (issue 90, #49's C27), and a cancel
/// request that waits for the next event of the update.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_cancel_request_over_an_open_assignment_ends_with_a_failed_result() {
    let id = "cancel-assigned";
    let case = Case::new(Some(&request(id, 60, 120)), None).await;
    let (_, deadline) = case.deadlines();
    let (request, started, _) = case.request();
    let until = started + deadline;
    case.instruction(id, "ada", until).await;
    case.cancel(id).await;
    let run = named(&["assign", "reply"]);
    let (_, result) = case.ended_by_cancel(id, request, &run, until).await;
    assert_eq!(result, failed_assignment(id));
    assert!(started.elapsed() < deadline / 2, "it waited for a deadline");
    assert_eq!(case.dashboard(), DASHBOARD);
}

/// A cancel request over a running application: the close installs the next version, reads the
/// target and replies, and the result names `application` with the change absent and the close's
/// evidence. The application, held until the reply has ended, is then refused at the target.
/// Rejects a close whose install, read or reply takes the workflow's cancellation (issue 90,
/// #67's C70), and a reply with no fence ahead of it.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_cancel_request_over_an_open_application_closes_and_states_the_effect() {
    let id = "cancel-applying";
    let case = Case::new(Some(&request(id, 60, 120)), Some(HELD_APPLIER)).await;
    let (_, deadline) = case.deadlines();
    let (request, started, _) = case.request();
    let until = started + deadline;
    case.instruction(id, "ada", until).await;
    assert!(case.answer(id, "ada", until).await.success());
    case.wait_for("applying", until).await;
    case.cancel(id).await;
    let run = named(&["assign", "apply", "install", "verify", "reply"]);
    let (text, result) = case.ended_by_cancel(id, request, &run, until).await;
    let evidence = case.path(&format!("runs/{id}/verify/attempt-1/evidence.md"));
    let expected = json!({
        "version": 0, "id": id, "outcome": "failed", "failed_stage": "application",
        "answered_by": "ada", "effect": "absent", "evidence": evidence,
        "live_adoption": "pending",
    });
    assert_eq!(result, expected);
    case.dir.write("released", "");
    let late = format!("runs/{id}/apply/attempt-1/evidence.md");
    case.wait_for(&late, until).await;
    let late = fs::read_to_string(case.path(&late)).expect("read the late evidence");
    assert!(late.contains("- stored: 2\n"), "{late}");
    assert_eq!(case.dashboard(), DASHBOARD);
    let behind = fs::read_to_string(case.path("result.json")).expect("read the result");
    assert_eq!(behind, text);
}

/// A cancel request that waits with the start: the worker's first task finds it ahead of anything
/// it starts, so the reply alone is scheduled and no instruction is laid. Rejects a first task
/// that starts what the acceptance names and then reads the request (issue 41, C35).
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_cancel_request_ahead_of_the_first_task_leaves_the_reply_alone() {
    let id = "cancel-first";
    let mut case = Case::without_worker(Some(&request(id, 60, 120)), None).await;
    let (_, deadline) = case.deadlines();
    let (request, started, _) = case.request();
    let until = started + deadline;
    case.accepted(id, until).await;
    case.cancel(id).await;
    case.start_worker();
    let run = named(&["reply"]);
    let (_, result) = case.ended_by_cancel(id, request, &run, until).await;
    assert_eq!(result, failed_assignment(id));
    assert!(
        !case.path("assignments").exists(),
        "an instruction was laid"
    );
    assert_eq!(case.dashboard(), DASHBOARD);
}

/// A cancel request that waits at the server while no worker runs, over the duty's deadline, with
/// a message behind it, and then a worker starts: the owner's answer in one course, in the other
/// a transfer to `kai` that expects the version of the due handoff. The first task judges the
/// message behind the handoff, and the cancel request then fails the assignment. So the reply is
/// the one activity it schedules, no install of the versions it took runs or is an entry, and
/// each later task and each read-out replays with no failed task. The owner's answer is refused by
/// its name, since the handoff gave the duty to `lin`: an answer in another name than the holder's
/// is refused by the name, ahead of the install's reasons. The transfer reaches the
/// server in the made delay of 2 seconds ahead of the worker's start. Rejects a first task that
/// ends the update with no reply or leaves no command (the build ahead of issue 185), one
/// that names an install that no driver started, one that drops the answer or judges it behind
/// the cancel request, whose closed duty would refuse it, and one that records a version under
/// another cause than its own.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_cancel_request_ahead_of_a_message_over_the_duty_deadline_leaves_the_reply_alone() {
    let course = |id: &'static str, transfer: bool| async move {
        let mut case = Case::new(Some(&request(id, 5, 60)), None).await;
        let (_, deadline) = case.deadlines();
        let (request, started, _) = case.request();
        let until = started + deadline;
        driver::stop_idle_worker(&mut case, id, until).await;
        case.cancel(id).await;
        case.reached(id, EventType::TimerFired, 1, until).await;
        if transfer {
            let mut moved = case.transfer(id, "kai", 2);
            tokio::time::sleep(Duration::from_secs(2)).await;
            case.start_worker();
            assert!(moved.wait(until).await.success(), "{}", case.said("kai"));
        } else {
            assert!(case.answer(id, "ada", until).await.success());
            case.start_worker();
        }
        let run = named(&["assign", "reply"]);
        let (_, result) = case.ended_by_cancel(id, request, &run, until).await;
        assert_eq!(result, failed_assignment(id));
        assert_eq!(case.dashboard(), DASHBOARD);
        let failed = EventType::WorkflowTaskFailed;
        assert_eq!(driver::count(&case.history(id).await, failed), 0);
        let out = record::read_out(&case, id, |_| true, until).await;
        assert_eq!(out.get("actions"), None, "{out}");
        out
    };
    let (answered, moved) = futures::join!(
        course("cancel-ahead-of-answer", false),
        course("cancel-ahead-of-transfer", true)
    );
    let taken = [
        (1, "ada", "accepted"),
        (2, "lin", "deadline"),
        (3, "kai", "transfer"),
    ];
    assert_eq!(transfer::versions(&answered), transfer::owned(&taken[..2]));
    assert_eq!(transfer::versions(&moved), transfer::owned(&taken));
    let refused = ("ada".to_owned(), "refused".to_owned());
    assert_eq!(transfer::answers(&answered), [refused]);
    let reason = "the duty is lin's";
    assert_eq!(answered["answers"][0]["reason"], reason);
}

/// A cancel request and the owner's second answer that wait at the server over the request's
/// deadline, with no worker, while an application stands open: its worker was killed behind its
/// start. The next worker's first task judges the answer, whose reading of that deadline closes
/// the duty, and the cancel request behind it changes nothing of the close. So its install, the
/// read and the reply follow, `request` ends at status 1, and the result names `application`
/// with the change absent and the close's evidence. The application, held until the reply has
/// ended, is then refused at the target. Rejects a cancel request that takes the close's
/// install away, which ends the update in that first task with no fence, no read and no result.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_cancel_request_ahead_of_an_answer_over_the_requests_deadline_leaves_the_close() {
    let id = "cancel-over-close";
    let mut case = Case::new(Some(&request(id, 8, 20)), Some(HELD_APPLIER)).await;
    let (_, deadline) = case.deadlines();
    let (request, started, _) = case.request();
    // `request` waits 12 seconds behind the deadline.
    let until = started + deadline + Duration::from_secs(12);
    case.instruction(id, "ada", until).await;
    assert!(case.answer(id, "ada", until).await.success());
    case.wait_for("applying", until).await;
    drop(case.worker.take());
    case.reached(id, EventType::TimerFired, 2, until).await;
    case.cancel(id).await;
    assert!(case.answer(id, "ada", until).await.success());
    case.start_worker();
    let run = named(&["assign", "apply", "install", "verify", "reply"]);
    let (_, result) = case.ended_by_cancel(id, request, &run, until).await;
    let evidence = case.path(&format!("runs/{id}/verify/attempt-1/evidence.md"));
    let expected = json!({
        "version": 0, "id": id, "outcome": "failed", "failed_stage": "application",
        "answered_by": "ada", "effect": "absent", "evidence": evidence,
        "live_adoption": "pending",
    });
    assert_eq!(result, expected);
    let failed = EventType::WorkflowTaskFailed;
    assert_eq!(driver::count(&case.history(id).await, failed), 0);
    let out = record::read_out(&case, id, |_| true, until).await;
    // The answer's own reading closed the duty: both stand at the moment of one task.
    let refused = &out["answers"][1];
    assert_eq!(refused["reason"], "the duty is closed", "{out}");
    assert_eq!(out["versions"][1]["cause"], "close", "{out}");
    assert_eq!(refused["at"], out["versions"][1]["at"], "{out}");
    case.dir.write("released", "");
    let late = format!("runs/{id}/apply/attempt-1/evidence.md");
    case.wait_for(&late, until).await;
    assert_eq!(case.dashboard(), DASHBOARD);
}

/// A cancel request over the open install of a resume, which runs for 7 seconds: the task that
/// takes the request changes nothing, and the task that reads the install's return closes the duty,
/// so version 3 with no holder is taken at that return's moment, its install, its read and the
/// reply follow, and the result, with no answer counted, fails at the assignment. The resume's
/// own command ends at status 0, since the version it raised was installed. Seven tasks are the
/// most: the first, one for the request, one for each end of the two installs, the read and the
/// reply, and one left to the engine. Rejects a request that a resumed duty loses, which leaves
/// the duty with its holder to its deadlines, one that closes over the open install, and a
/// driver that wakes again and again on a request that waits.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_cancel_request_over_a_resumes_open_install_closes_the_duty_at_its_return() {
    let id = "cancel-resumed";
    let case = Case::without_worker(Some(&request(id, 60, 120)), Some(SLOW_INSTALL)).await;
    let duty = checkpoint::exported(case, id).await;
    let (mut case, until) = (duty.case, duty.until);
    case.namespace = support::namespace("cancel-resumed-fresh");
    case.move_to(&address()).await;
    case.start_worker();
    let mut resume = case.start("resume", &["resume", "--from", "set"]);
    case.accepted(id, until).await;
    let raised = [("apply", 1, "unknown"), ("install", 2, "open")];
    let installs = |out: &Value| refusal::actions(out) == raised;
    let ahead = record::read_out(&case, id, installs, until).await;
    case.cancel(id).await;
    case.reached(id, EventType::WorkflowTaskCompleted, 2, until)
        .await;
    assert_eq!(record::read_out(&case, id, |_| true, until).await, ahead);
    assert_eq!(resume.wait(until).await.code(), Some(0));

    let replied = |out: &Value| out["result"].is_object();
    let out = record::read_out(&case, id, replied, until).await;
    let course = [
        ("apply", 1, "unknown"),
        ("install", 2, "completed"),
        ("install", 3, "completed"),
        ("verify", 3, "failed"),
    ];
    assert_eq!(refusal::actions(&out), course);
    let (resumed, close) = (&out["versions"][1], &out["versions"][2]);
    assert_eq!([&resumed["cause"], &close["cause"]], ["resume", "close"]);
    assert_eq!(close.get("holder"), None, "{out}");
    assert_eq!(close["at"], resumed["installed_at"], "{out}");
    let due = rfc3339(duty.accepted + Duration::from_secs(60));
    assert!(close["at"].as_str() < Some(due.as_str()), "{out}");
    assert_eq!(out["result"], failed_assignment(id));
    let status = case.closed(id, until).await;
    assert_eq!(status, WorkflowExecutionStatus::Completed);
    let history = case.history(id).await;
    let count = |kind| driver::count(&history, kind);
    assert_eq!(count(EventType::WorkflowExecutionCancelRequested), 1);
    assert_eq!(count(EventType::ActivityTaskCancelRequested), 0);
    assert_eq!(count(EventType::WorkflowTaskFailed), 0);
    let tasks = count(EventType::WorkflowTaskCompleted);
    assert!(tasks <= 7, "{tasks} workflow tasks");
    assert_eq!(case.dashboard(), DASHBOARD);
}

/// A made verifier: its first read says that it runs and waits for the case's word, at most 60
/// seconds, ahead of the shipped verifier; each later read runs the shipped one at once.
const HELD_VERIFIER: &str = "#!/bin/sh
if [ ! -e reading ]; then
    : >reading
    n=0
    while [ ! -e released ] && [ $n -lt 60 ]; do sleep 1; n=$((n + 1)); done
fi
exec sh verify.sh \"$@\"
";

/// The two close timeouts of each kind of attempt as the engine records them, on one update that
/// has them all: a resolution, the owner's laying, a transfer's install and laying, an application,
/// a read, and, by a cancel request over that read, the close's install, its read and the reply.
/// Each scheduled event carries both, also the one that the command left out: a schedule-to-close
/// timeout as 0, and the start-to-close timeout of a close's attempt as the 5 seconds of the other.
/// An attempt's latest start rests on that: the engine's task takes both from the event, and the
/// client library gives an attempt a deadline only where the task carries both. The case reads the
/// events, and no deadline. Rejects a server that leaves out what the command did, under which such
/// an attempt has no deadline and so no latest start.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn each_kind_of_attempt_is_scheduled_with_both_close_timeouts() {
    let id = "both-timeouts";
    let address_alone = request(id, 90, 120).replace(address::PAIR, "");
    let mut case = Case::without_worker(Some(&address_alone), None).await;
    let holding = json!({
        "scope": "reports", "responsibility": "board", "owner": "ada", "successor": "lin",
    });
    let holders = json!({ "version": 0, "holders": [holding] });
    case.dir.write("holders.json", &holders.to_string());
    case.dir.write("held-verify.sh", HELD_VERIFIER);
    let (apply, verify) = ("sh apply.sh", "sh held-verify.sh");
    let commands = ["worker", "--apply", apply, "--verify", verify];
    let args = [&commands[..], &["--holders", "holders.json"]].concat();
    case.worker = Some(case.start("worker", &args));
    let (_, deadline) = case.deadlines();
    let (request, started, _) = case.request();
    let until = started + deadline;
    case.instruction(id, "ada", until).await;
    let moved = case.transfer(id, "kai", 1).wait(until).await;
    assert!(moved.success(), "{}", case.said("kai"));
    case.instruction(id, "kai", until).await;
    case.answer_as(id, "kai", 2, until).await;
    case.wait_for("reading", until).await;
    case.cancel(id).await;

    // Each attempt's kind, whether its schedule-to-close timeout bounds it, and the seconds of its
    // start-to-close timeout.
    let expected = [
        ("resolve", Some(true), Some(5)),
        ("assign", Some(true), Some(60)),
        ("install", Some(false), Some(60)),
        ("assign", Some(true), Some(60)),
        ("apply", Some(false), Some(60)),
        ("verify", Some(false), Some(60)),
        ("install", Some(true), Some(5)),
        ("verify", Some(true), Some(5)),
        ("reply", Some(false), Some(60)),
    ];
    let kinds = expected.map(|(kind, _, _)| kind);
    case.ended_by_cancel(id, request, &named(&kinds), until)
        .await;
    let history = case.history(id).await;
    let scheduled = history.iter().filter_map(|event| match &event.attributes {
        Some(Attributes::ActivityTaskScheduledEventAttributes(scheduled)) => Some(scheduled),
        _ => None,
    });
    let carried: Vec<_> = (kinds.into_iter().zip(scheduled))
        .map(|(kind, scheduled)| {
            let whole = scheduled.schedule_to_close_timeout.as_ref();
            let attempt = scheduled.start_to_close_timeout.as_ref();
            let bounds = whole.map(|t| (t.seconds, t.nanos) != (0, 0));
            (kind, bounds, attempt.map(|t| t.seconds))
        })
        .collect();
    assert_eq!(carried, expected);
    case.dir.write("released", "");
    let held = format!("runs/{id}/verify/attempt-1/evidence.md");
    case.wait_for(&held, until).await;
}
