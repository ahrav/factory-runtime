//! The refusal at the target on the stack (the parent specification's D4): a former holder's late
//! action behind a transfer, expired authority behind the deadline's handoff, an install
//! refused under the present version, and an install that fails to its attempts' end. Each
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
    pub(super) fn stored(&self, id: &str) -> Option<String> {
        fs::read_to_string(self.path(&format!("dashboard/{id}.authority"))).ok()
    }
}

/// The actions of a read-out as `(kind, version, outcome)`.
pub(super) fn actions(out: &Value) -> Vec<(&str, u64, &str)> {
    fn text<'a>(entry: &'a Value, name: &str) -> &'a str {
        entry[name].as_str().expect("a string")
    }
    let entries = out["actions"].as_array().map_or(&[][..], Vec::as_slice);
    (entries.iter())
        .map(|a| {
            let version = a["version"].as_u64().expect("a version");
            (text(a, "kind"), version, text(a, "outcome"))
        })
        .collect()
}

/// When the file `path` was last written.
fn written_at(path: &Path) -> SystemTime {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .expect("a file's time")
}

/// Group 4, a former holder's late action: the owner's answer under version 1 starts an
/// application that waits 4 seconds ahead of its write, and meanwhile `transfer` moves the duty
/// to `kai`. The record holds the late attempt `unknown` at once; `kai`'s instruction stands
/// only behind the install's return, with the target holding version 2; the late attempt is
/// refused at the target, with its evidence in its own attempt directory, leaves the dashboard
/// as it was, and stays `unknown` behind its end; behind the install's return the target is
/// read ahead of any application under version 2, and finds the change absent; `kai`'s answer
/// completes the update with the change once and one result. Rejects a version the target
/// learns from the successor's first action, which admits the late write, a late completion
/// that is counted, and an application behind the late attempt with no read.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_former_holders_late_action_is_refused_at_the_target() {
    let id = "late-action";
    let case = Case::new(Some(&request(id, 30, 40)), Some(LATE_APPLIER)).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.instruction(id, "ada", until).await;
    case.send_answer(id, "ada", Some(1)).await;
    let late = format!("runs/{id}/apply/attempt-1");
    case.wait_for(&format!("{late}/instruction.md"), until)
        .await;
    let status = case.transfer(id, "kai", 1).wait(until).await;
    assert!(
        status.success(),
        "transfer ended with {status}: {}",
        case.said("kai")
    );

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
    assert!(held["versions"][1]["installed_at"].is_string(), "{held}");
    let taken = [("apply", 1, "unknown"), ("install", 2, "completed")];
    assert!(actions(&held).starts_with(&taken), "{held}");
    let install = held["actions"][1]["evidence"]
        .as_str()
        .expect("the install's evidence");
    let laid = case.path(&format!("assignments/kai/{id}.md"));
    assert!(
        written_at(&laid) >= written_at(Path::new(install)),
        "laid ahead of the install"
    );

    // The late attempt's end stands in the history once its process has ended, its evidence
    // whole: the read behind the install fails first, finding the change absent, and the late
    // attempt's refusal second.
    case.reached(id, EventType::ActivityTaskFailed, 2, until)
        .await;
    let evidence = fs::read_to_string(case.path(&format!("{late}/evidence.md"))).unwrap();
    for item in ["- stated: 1\n", "- stored: 2\n"] {
        assert!(evidence.contains(item), "{evidence}");
    }
    assert_eq!(
        case.dashboard(),
        DASHBOARD,
        "the late action changed the target"
    );
    // The worker's lines, by hand (issue #296): of the read, and of the late attempt, which the
    // install had fenced ahead of its end. The two attempts report by themselves, so either line can
    // stand first. Rejects a finding or a refusal told as a failure.
    let runs = case.path(&format!("runs/{id}"));
    let stood = |attempt: &str| {
        let at = runs.join(attempt);
        let at = at.display();
        format!("its output stands in {at}/output.log and its evidence in {at}/evidence.md")
    };
    let found = format!(
        "factory-runtime: request {id}: verify at attempt 1 found the change absent: the process \
         ended with exit status: 1; {}\n",
        stood("verify/attempt-1")
    );
    let refused = format!(
        "factory-runtime: request {id}: apply at attempt 1 was refused at the target: the process \
         ended with exit status: 3; {}\n",
        stood("apply/attempt-1")
    );
    let said = case.worker_log(3, until).await;
    let either = [[&found, &refused], [&refused, &found]];
    let either = either.map(|[first, second]| format!("{}{first}{second}", serves(&case)));
    assert!(either.contains(&said), "{said}");

    case.answer_as(id, "kai", 2, until).await;
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("kai"));
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let read = ("verify", 2, "failed");
    let completed = [read, ("apply", 2, "completed"), ("verify", 2, "completed")];
    assert_eq!(
        actions(&closed),
        [&taken[..], &completed].concat(),
        "the late end counted, or no read came ahead of the application"
    );
    assert_eq!(closed["actions"][0]["found"], "absent", "{closed}");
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
    let limit = Duration::from_secs(60);
    let stage = case.path("former-holder");
    match run(&command, &instruction, &stage, limit, request.modes()) {
        Err(RunError::Failed(failure)) => assert_eq!(failure.status.code(), Some(3)),
        other => panic!("the former version's application was not refused: {other:?}"),
    }
    assert_eq!(case.dashboard(), DASHBOARD);
}

/// A refusal under the present version fails its stage at once (the parent's D4): the target
/// holds version 9 for the request ahead of its start, as no course of this runtime leaves it,
/// and `transfer` moves the duty to version 2. Its install is refused at the target, its entry
/// reads `refused`, and the update fails at its assignment well ahead of the duty's deadline,
/// with the dashboard as it was. Rejects a refusal taken for another failure, which leaves the
/// duty moving until the request's deadline.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_install_refused_under_the_present_version_fails_its_stage() {
    let id = "refused-install";
    let case = Case::new(Some(&request(id, 20, 30)), None).await;
    case.dir.write(&format!("dashboard/{id}.authority"), "9\n");
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    let accepted = case.accepted(id, until).await;

    case.instruction(id, "ada", until).await;
    let status = case.transfer(id, "kai", 1).wait(until).await;
    assert!(status.success(), "transfer ended with {status}");
    let status = request.wait(until).await;
    assert!(!status.success(), "request ended with {status}");
    assert_eq!(case.result(id).outcome, Outcome::Failed(Stage::Assignment));
    assert!(
        case.written() < accepted + duty,
        "the refusal waited for a deadline"
    );
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    assert_eq!(actions(&closed), [("install", 2, "refused")]);
    let again = case.path(&format!("runs/{id}/install/attempt-2"));
    assert!(!again.exists(), "the refused install was tried again");
    assert_eq!(case.dashboard(), DASHBOARD);
    assert_eq!(case.stored(id).as_deref(), Some("9\n"));
}

/// A made applier that ends at status 1 with no evidence; the case below runs it for an install
/// alone.
const FAILING_APPLIER: &str = "#!/bin/sh
exit 1
";

/// An install that fails to its attempts' end fails the update at the original deadline (the
/// parent's D4): `transfer` moves the duty to the successor, so that the duty's deadline hands
/// nothing on, and the install of version 2 fails at each attempt. Each of its 3 entries, one an
/// attempt (D5), ends `failed` and the version states no return of its install; no instruction
/// is laid for the successor and
/// the target stores nothing; and the update fails at its assignment no earlier than the
/// request's deadline, with the dashboard as it was. Rejects a driver or a record that takes a
/// failed install as returned, which lays the successor's instruction over a target that never
/// took the version, and one that fails the update where the install ends.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_install_that_fails_to_its_attempts_end_fails_the_update_at_the_original_deadline() {
    let id = "failed-install";
    let case = Case::new(Some(&request(id, 6, 12)), Some(FAILING_APPLIER)).await;
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline + duty;
    let accepted = case.accepted(id, until).await;

    case.instruction(id, "ada", until).await;
    let status = case.transfer(id, "lin", 1).wait(until).await;
    assert!(status.success(), "transfer ended with {status}");
    let status = request.wait(until).await;
    assert!(!status.success(), "request ended with {status}");
    assert_eq!(case.result(id).outcome, Outcome::Failed(Stage::Assignment));
    assert!(
        case.replied(id).await >= accepted + deadline,
        "the update failed ahead of the request's deadline"
    );
    assert_eq!(
        case.assignments(),
        [format!("ada/{id}.md")],
        "an instruction was laid under a version the target never took"
    );
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    assert_eq!(actions(&closed), [("install", 2, "failed"); 3]);
    assert!(closed["versions"][1]["installed_at"].is_null(), "{closed}");
    assert_eq!(case.dashboard(), DASHBOARD);
    assert_eq!(case.stored(id), None);
    // The worker says each failed install in one line, as an install and by the number of its
    // attempt's directory (issue #156), written by hand. Rejects an install told as an
    // application, whose directory holds no such attempt, and one numbered by the engine's
    // attempt, which is 1 for all three.
    let runs = case.path(&format!("runs/{id}/install"));
    let lines = (1..=3).map(|n| {
        format!(
            "factory-runtime: request {id}: install failed at attempt {n}: the process ended with \
             exit status: 1 and wrote no evidence; its output stands in {}/attempt-{n}/output.log\n",
            runs.display()
        )
    });
    let said = serves(&case) + &lines.collect::<String>();
    assert_eq!(case.worker_log(4, until).await, said);
}
