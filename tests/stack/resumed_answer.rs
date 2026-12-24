//! A resumed duty whose holder's answer and a cancel request reach one task (the resume of pull
//! request 178 beside the cancel request of 259). The resume's read finds the change that the
//! installation that was left made, no answer had counted, so the duty stands at the assignment;
//! the holder's answer and a cancel request then wait at the server with no worker, and the next
//! worker's first task judges the answer, which counts, and takes the cancel request as the
//! request's deadline, with no application started. The update ends with its reply, and the
//! closed duty is then exported, as every closed duty whose reply has ended is
//! (`docs/decisions/119-a-closed-duty-is-always-read.md`).

use super::checkpoint::exported;
use super::export::export;
use super::record::read_out;
use super::*;
use factory_runtime::update::applier_instruction;
use serde_json::{json, Value};
use temporalio_client::WorkflowCancelOptions;

/// Rejects a read-in that takes the resume's read for the read that completed the update: the
/// answer counted behind that read, so the record's own step fixed a failed application with the
/// change read applied, and the record read in must read out that result.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_resumed_duty_ended_by_a_cancel_request_in_its_answers_task_is_exported() {
    let id = "resumed-answer";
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

    case.namespace = support::namespace("resumed-answer-fresh");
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

    // With no worker the answer and the cancel request wait for one task.
    drop(case.worker.take());
    case.answer_as(id, "ada", 2, until).await;
    let update = case.client.get_workflow_handle::<TargetUpdate>(id);
    let cancelled = update.cancel(WorkflowCancelOptions::default()).await;
    cancelled.expect("the server takes the cancel request");
    case.start_worker();
    let status = case.closed(id, until).await;
    assert_eq!(status, WorkflowExecutionStatus::Completed);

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
