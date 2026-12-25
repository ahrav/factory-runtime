//! A resumed duty whose holder's answer and a cancel request reach one task (the resume of pull
//! request 178 beside the cancel request of 259). The resume's read finds the change that the
//! installation that was left made, no answer had counted, so the duty stands at the assignment;
//! the holder's answer and a cancel request then wait at the server with no worker, and the next
//! worker's first task judges the answer, which counts, and takes the cancel request as the
//! request's deadline, with no application started. By the record's own step the update fails
//! at the application with the change read applied. Each case then exports the closed duty, as
//! every closed duty whose reply has ended is exported
//! (`docs/decisions/119-a-closed-duty-is-always-read.md`).

use super::checkpoint::exported;
use super::export::export;
use super::record::read_out;
use super::*;
use factory_runtime::update::applier_instruction;
use serde_json::{json, Value};
use temporalio_client::WorkflowCancelOptions;

/// Brings the duty `id` to that task and through it: exported at the owner's awaited answer,
/// changed by the shipped applier under the checkpoint's version, resumed in a fresh namespace
/// until the instruction under version 2 stands, and then, with no worker, answered and asked to
/// cancel. `ahead` runs ahead of the worker that takes both. Returns the case, closed, with the
/// moment that bounds it.
async fn ended_in_the_answers_task(id: &'static str, ahead: impl FnOnce(&Case)) -> (Case, Instant) {
    let case = Case::without_worker(Some(&request(id, 60, 120)), None).await;
    let duty = exported(case, id).await;
    let (mut case, until) = (duty.case, duty.until);
    // The installation that was left applies behind the export, under the checkpoint's version.
    let read = Request::read(&case.path("request.json")).expect("the request reads");
    case.dir.write("by-hand.md", &applier_instruction(&read, 1));
    let mut applier = Command::new("sh");
    applier.args(["apply.sh", "by-hand.md", "by-hand-evidence.md"]);
    let applied = applier.current_dir(case.dir.path()).status();
    assert_eq!(applied.expect("run the applier").code(), Some(0));

    case.namespace = support::namespace(&format!("{id}-fresh"));
    case.move_to(&address()).await;
    case.start_worker();
    let mut resume = case.start("resume", &["resume", "--from", "set"]);
    assert_eq!(resume.wait(until).await.code(), Some(0));
    let laid = |out: &Value| out["instructions"].as_array().map_or(0, Vec::len) == 2;
    let out = read_out(&case, id, laid, until).await;
    let found = &out["actions"][2];
    assert_eq!(
        (&found["kind"], &found["found"]),
        (&"verify".into(), &"present".into())
    );
    assert_eq!(out["state"], "held", "{out}");

    // With no worker the answer and the cancel request wait for one task, so `answer` waits out
    // its 15 seconds and ends at 3.
    drop(case.worker.take());
    let sent = case.answer_under(id, "ada", 2, until).await;
    let said = case.log("answer-ada");
    assert_eq!(sent.code(), Some(3), "{said}");
    let unjudged = "no completed workflow task behind it was read in 15s";
    assert!(said.contains(unjudged), "{said}");
    let update = case.client.get_workflow_handle::<TargetUpdate>(id);
    let cancelled = update.cancel(WorkflowCancelOptions::default()).await;
    cancelled.expect("the server takes the cancel request");
    ahead(&case);
    case.start_worker();
    case.closed(id, until).await;
    (case, until)
}

/// The reply writes the result, and the closed duty is exported. Rejects a read-in that takes the
/// resume's read for the read that completed the update: the answer counted behind that read, so
/// the record's own step fixed a failed application with the change read applied, and the record
/// read in must read out that result.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_resumed_duty_ended_by_a_cancel_request_in_its_answers_task_is_exported() {
    let id = "resumed-answer";
    let (case, until) = ended_in_the_answers_task(id, |_| ()).await;
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Completed);
    let evidence = case.path(&format!("runs/{id}/verify/attempt-1/evidence.md"));
    let expected = json!({
        "version": 0, "id": id, "outcome": "failed", "failed_stage": "application",
        "answered_by": "ada", "effect": "applied", "evidence": evidence,
        "live_adoption": "pending",
    });
    let written = fs::read(case.path("result.json")).expect("read the result");
    let written: Value = serde_json::from_slice(&written).expect("the result is JSON");
    assert_eq!(written, expected);
    let out = read_out(&case, id, |out| out["state"] == "closed", until).await;
    assert_eq!(out["result"], expected, "{out}");
    let counted = out["answers"].as_array().expect("answers").last();
    assert_eq!(counted.expect("an answer")["verdict"], "counted", "{out}");
    let actions = out["actions"].as_array().expect("actions");
    assert_eq!(actions.len(), 3, "no application started: {out}");

    let (status, printed) = export(&case, id, "closed-set", until).await;
    assert!(status.success(), "export ended with {status}: {printed}");
}

/// The same task where the reply fails for good, at an entry that the case puts at the result's
/// path ahead of it: the update ends in the engine with no reply, its record states no result,
/// the closed duty is exported, and `next` says of the set how the duty ended, by the record's own
/// step at the application. Rejects a read-in under which `next` prints `none completed` for a
/// duty that completed nothing.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn next_says_how_a_resumed_duty_ended_in_its_answers_task_where_its_reply_failed() {
    let id = "resumed-no-reply";
    let blocked = |case: &Case| {
        fs::create_dir(case.path("result.json")).expect("an entry at the result's path")
    };
    let (case, until) = ended_in_the_answers_task(id, blocked).await;
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Failed);
    let (status, printed) = export(&case, id, "closed-set", until).await;
    assert!(status.success(), "export ended with {status}: {printed}");
    let next = Command::new(env!("CARGO_BIN_EXE_factory-runtime"))
        .args(["next", "--from"])
        .arg(case.path("closed-set"))
        .env_remove("TEMPORAL_ADDRESS")
        .env_remove("TEMPORAL_NAMESPACE")
        .output()
        .expect("run next");
    assert!(next.status.success(), "next: {next:?}");
    let printed = String::from_utf8(next.stdout).expect("UTF-8 text");
    let line = format!(
        "next: none failed at application {}; the record holds no result, since the reply ended \
         without one",
        case.path("result.json").display()
    );
    assert_eq!(printed.lines().nth(1), Some(line.as_str()), "{printed}");
}
