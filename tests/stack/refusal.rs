//! The refusal at the target on the stack (the parent specification's D4): a former holder's late
//! action behind a transfer, and expired authority behind the deadline's handoff. Each
//! expectation comes from D4 and from what a case reads at the target, in the version the target
//! stores, in the evidence files and in the record.

use super::record::read_out;
use super::*;
use factory_runtime::update::{applier_instruction, run, RunError};
use serde_json::Value;

/// The case's one made delay: a made applier that waits this long ahead of its write under
/// version 1, then runs the shipped applier; under another version it runs it at once.
const LATE_APPLIER: &str = "#!/bin/sh
[ \"$(sed -n 's/^- authority: //p' \"$1\")\" != 1 ] || sleep 4
exec sh apply.sh \"$@\"
";

impl Case {
    /// The version the target stores for the request `id`, in the example applier's file.
    fn stored(&self, id: &str) -> Option<String> {
        fs::read_to_string(self.path(&format!("dashboard/{id}.authority"))).ok()
    }
}

/// The actions of a read-out as `(kind, version, outcome)`.
fn actions(out: &Value) -> Vec<(String, u64, String)> {
    let entries = out["actions"].as_array().cloned().unwrap_or_default();
    let text = |entry: &Value, name: &str| entry[name].as_str().expect("a string").to_owned();
    (entries.iter())
        .map(|a| {
            (
                text(a, "kind"),
                a["version"].as_u64().expect("a version"),
                text(a, "outcome"),
            )
        })
        .collect()
}

fn owned(entries: &[(&str, u64, &str)]) -> Vec<(String, u64, String)> {
    (entries.iter())
        .map(|(kind, version, outcome)| (kind.to_string(), *version, outcome.to_string()))
        .collect()
}

/// Group 4, a former holder's late action: the owner's answer under version 1 starts an
/// application that waits 4 seconds ahead of its write, and meanwhile `transfer` moves the duty
/// to `kai`. The record holds the late attempt `unknown` at once; `kai`'s instruction stands
/// only behind the install's return, with the target holding version 2; the late attempt is
/// refused at the target, with its evidence in its own attempt directory, leaves the dashboard
/// as it was, and stays `unknown` behind its end; `kai`'s answer completes the update with the
/// change once and one result. Rejects a version the target learns from the successor's first
/// action, which admits the late write, and a late completion that is counted.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_former_holders_late_action_is_refused_at_the_target() {
    let id = "late-action";
    let case = Case::new(Some(&request(id, 30, 40)), Some(LATE_APPLIER)).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.instruction(id, "ada", until).await;
    case.answer_as(id, "ada", 1, until).await;
    let late = format!("runs/{id}/apply/attempt-1");
    case.wait_for(&format!("{late}/instruction.md"), until)
        .await;
    let status = case.transfer(id, "kai", 1).wait(until).await;
    assert!(
        status.success(),
        "transfer ended with {status}: {}",
        case.said("kai")
    );
    let moved = read_out(&case, id, |out| out["authority_version"] == 2, until).await;
    assert_eq!(actions(&moved)[0], owned(&[("apply", 1, "unknown")])[0]);

    let instruction = case.instruction(id, "kai", until).await;
    assert!(instruction.contains("- authority: 2\n"), "{instruction}");
    assert_eq!(
        case.stored(id).as_deref(),
        Some("2\n"),
        "kai's instruction stood first"
    );
    let kai = |out: &Value| {
        let mut laid = out["instructions"].as_array().into_iter().flatten();
        laid.find(|instruction| instruction["to"] == "kai").cloned()
    };
    let held = read_out(&case, id, |out| kai(out).is_some(), until).await;
    assert_eq!(held["state"], "held");
    let returned = held["versions"][1]["installed_at"]
        .as_str()
        .expect("the install's return");
    let instruction = kai(&held).expect("kai's instruction");
    let instructed = instruction["at"].as_str().expect("the instruction's time");
    assert!(
        returned <= instructed,
        "laid at {instructed}, installed at {returned}"
    );
    let taken = owned(&[("apply", 1, "unknown"), ("install", 2, "completed")]);
    assert_eq!(actions(&held), taken);

    case.wait_for(&format!("{late}/evidence.md"), until).await;
    let evidence = fs::read_to_string(case.path(&format!("{late}/evidence.md"))).unwrap();
    for item in ["- stated: 1\n", "- stored: 2\n"] {
        assert!(evidence.contains(item), "{evidence}");
    }
    assert_eq!(
        case.dashboard(),
        DASHBOARD,
        "the late action changed the target"
    );
    let ended = read_out(&case, id, |_| true, until).await;
    assert_eq!(actions(&ended), taken, "the late end counted");

    case.answer_as(id, "kai", 2, until).await;
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("kai"));
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let completed = [("apply", 2, "completed"), ("verify", 2, "completed")];
    assert_eq!(actions(&closed), [taken, owned(&completed)].concat());
    assert!(case
        .path(&format!("runs/{id}/apply/attempt-2/evidence.md"))
        .is_file());
}

/// Group 5, expired authority, a step of the case of the stopped lead behind the deadline's
/// handoff, once the successor's instruction stands: the target stores version 2 for the
/// request `id`, and the shipped applier, run through the process runner under version 1 with no
/// workflow in the path, ends at status 3 and leaves the dashboard as it was. Rejects a handoff
/// that installs nothing.
pub(super) fn expired_authority_is_refused(case: &Case, id: &str) {
    assert_eq!(
        case.stored(id).as_deref(),
        Some("2\n"),
        "the handoff installed nothing"
    );
    let request = Request::read(&case.path("request.json")).expect("the request reads");
    let command = [PathBuf::from("sh"), case.path("apply.sh")];
    let instruction = applier_instruction(&request, 1);
    match run(&command, &instruction, &case.path("former-holder")) {
        Err(RunError::Failed(failure)) => assert_eq!(failure.status.code(), Some(3)),
        other => panic!("the former version's application was not refused: {other:?}"),
    }
    assert_eq!(case.dashboard(), DASHBOARD);
}
