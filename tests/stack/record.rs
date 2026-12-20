//! The record read out by the `record` command at three moments of one update, against what
//! stands outside it: the instruction files, the result file and the dashboard's checksum. At
//! each moment two read-outs are equal byte for byte, and the request, the acceptance's time and
//! the successor are equal at all three. With the worker stopped, `record` writes nothing.
//! Rejects a record kept beside the acting state, a time taken at the read, and a file written
//! with no worker.

use super::*;
use serde_json::Value;

/// Reads the record of `id` into `record.json` until `ready` holds of it, then once more into
/// the same file, and returns the read-out, which the second read gives byte for byte, as no
/// event reaches the update between the two. The case fails where `ready` does not hold at
/// `until`.
async fn read_out(case: &Case, id: &str, ready: impl Fn(&Value) -> bool, until: Instant) -> Value {
    loop {
        let (status, bytes) = case.record(id, "record.json", until).await;
        assert!(status.success(), "record ended with {status}");
        let bytes = bytes.expect("the record's file stands");
        let out: Value = serde_json::from_slice(&bytes).expect("the record is one JSON object");
        if ready(&out) {
            let (status, again) = case.record(id, "record.json", until).await;
            assert!(status.success(), "record ended with {status}");
            assert_eq!(
                again,
                Some(bytes),
                "two read-outs with no event between them differ"
            );
            return out;
        }
        assert!(
            Instant::now() < until,
            "the record is not at its moment in time: {out}"
        );
        tokio::time::sleep(POLL).await;
    }
}

/// Whether the read-out holds an instruction to `name`.
fn laid(out: &Value, name: &str) -> bool {
    let instructions = out["instructions"].as_array();
    instructions.is_some_and(|laid| laid.iter().any(|instruction| instruction["to"] == name))
}

/// The instruction to `name` in the read-out, which holds the first version and names the
/// instruction file of the case's directory, which stands.
fn instruction<'a>(case: &Case, out: &'a Value, name: &str, id: &str) -> &'a Value {
    let laid = out["instructions"].as_array().expect("the instructions");
    let instruction = laid
        .iter()
        .find(|i| i["to"] == name)
        .expect("an instruction");
    let file = case.path(&format!("assignments/{name}/{id}.md"));
    assert_eq!(instruction["file"], file.to_str().expect("a UTF-8 path"));
    assert_eq!(instruction["version"], 1);
    assert!(file.is_file(), "the instruction's file does not stand");
    instruction
}

/// The SHA-256 of the file `path`, as `sha256sum` gives it.
fn sha256(path: &Path) -> String {
    let sum = Command::new("sha256sum")
        .arg(path)
        .output()
        .expect("run sha256sum");
    String::from_utf8(sum.stdout).expect("a checksum in UTF-8")[..64].to_owned()
}

/// The owner stays silent to the duty's deadline, and the successor's answer brings the result.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn the_record_reads_out_the_acting_state_during_the_update_and_behind_its_result() {
    let id = "read-out";
    let mut case = Case::new(Some(&request(id, 4, 30)), None).await;
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    // While the owner's instruction stands, ahead of the duty's deadline.
    case.wait_for("assignments/ada/read-out.md", started + duty)
        .await;
    let owner = read_out(&case, id, |out| laid(out, "ada"), started + duty).await;
    assert_eq!(owner["state"], "held");
    assert_eq!(owner["holder"], "ada");
    assert_eq!(owner["authority_version"], 1);
    let accepted = serde_json::json!([
        { "version": 1, "holder": "ada", "cause": "accepted", "at": owner["accepted_at"] }
    ]);
    assert_eq!(owner["versions"], accepted);
    instruction(&case, &owner, "ada", id);
    let file = case.path("request.json");
    assert_eq!(
        owner["request"]["path"],
        file.to_str().expect("a UTF-8 path")
    );
    assert_eq!(owner["request"]["text"], fs::read_to_string(&file).unwrap());
    assert_eq!(owner["successor"], "lin");
    assert!(owner.get("actions").is_none() && owner.get("result").is_none());

    // Behind the handoff.
    let handed = |out: &Value| out["holder"] == "lin" && laid(out, "lin");
    let successor = read_out(&case, id, handed, until).await;
    assert!(
        started.elapsed() >= duty,
        "the duty moved ahead of its deadline"
    );
    assert_eq!(successor["state"], "held");
    assert_eq!(successor["authority_version"], 1);
    instruction(&case, &successor, "ada", id);
    instruction(&case, &successor, "lin", id);

    assert!(case.answer(id, "lin", until).await.success());
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");

    // Behind the result.
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let written = fs::read_to_string(case.path("result.json")).expect("read the result");
    let written: Value = serde_json::from_str(&written).expect("the result is JSON");
    assert_eq!(closed["result"], written);
    let actions = closed["actions"].as_array().expect("the actions");
    assert_eq!(actions.len(), 2, "{closed}");
    for (action, kind) in actions.iter().zip(["apply", "verify"]) {
        assert_eq!(action["action"], kind);
        assert_eq!(action["holder"], "lin");
        assert_eq!(action["end"], "completed");
        let evidence = action["evidence"].as_str().expect("the evidence");
        assert!(Path::new(evidence).is_file(), "{evidence} does not stand");
    }
    let revision = sha256(&case.path("dashboard/dashboard.md"));
    assert_eq!(actions[1]["revision"], revision);
    assert_eq!(closed["target_revision"], revision);
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    for field in ["request", "accepted_at", "successor"] {
        assert_eq!(owner[field], successor[field], "{field}");
        assert_eq!(owner[field], closed[field], "{field}");
    }

    // With no worker, `record` ends above status 0 and writes nothing.
    case.worker = None;
    let (status, bytes) = case.record(id, "stopped.json", until).await;
    assert!(
        !status.success(),
        "record ended with {status} with no worker"
    );
    assert_eq!(bytes, None, "a record was written with no worker");
}
