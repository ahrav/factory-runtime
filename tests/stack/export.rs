//! The export on the stack (P4): one duty exported while its answer is awaited and again behind
//! its end, and refused at the path of its result ahead of its reply, while its application runs,
//! and at the end with its worker stopped. Every expected value comes from the
//! request's file, the files on the disk, the engine's start time, the result as its reader reads
//! it and issue 13's table of the read-out; none is the export's output. Rejects an export that
//! leaves an item of the list out, a set written over an open action or at the path the reply
//! needs, and an export that waits
//! for a worker past the call timeout, or that panics where its success line cannot be written.

use super::record::{laid, read_out, sha256};
use super::*;
use factory_runtime::update::rfc3339;
use serde_json::Value;

/// The case writes `go` to release the applier after checking that the export failed. Removing
/// the case's directory removes `applications.log`, so a waiting applier exits with status 1 on
/// its next check; it also exits after 600 checks 0.1 seconds apart.
const WAITING_APPLIER: &str = "#!/bin/sh
echo started >> applications.log
n=0
while [ ! -f go ]; do
    [ -f applications.log ] && [ \"$n\" -lt 600 ] || exit 1
    sleep 0.1
    n=$((n + 1))
done
exec sh apply.sh \"$1\" \"$2\"
";

/// Runs `export` for the request `id` to `to` in the case's directory, and returns how it ended
/// with what it printed: its standard output where it ended at 0, else its standard error, the
/// other stream held empty, as the base's driver keeps each stream in a log of its own.
pub(super) async fn export(
    case: &Case,
    id: &str,
    to: &str,
    until: Instant,
) -> (ExitStatus, String) {
    let name = format!("export-{to}");
    let status = case
        .start(&name, &["export", "--request", id, "--to", to])
        .wait(until)
        .await;
    let read = |log: String| fs::read_to_string(case.path(&log)).expect("read the log");
    let (out, err) = (read(format!("{name}.out.log")), read(format!("{name}.log")));
    let (printed, other) = if status.success() {
        (out, err)
    } else {
        (err, out)
    };
    assert_eq!(other, "", "the export to {to} wrote on its other stream");
    (status, printed)
}

/// The first two lines that `next` prints for the checkpoint `dir` of the case's directory, the
/// request's and the next safe action's, with both connection variables unset.
fn next(case: &Case, dir: &str) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_factory-runtime"))
        .args(["next", "--from"])
        .arg(case.path(dir))
        .env_remove("TEMPORAL_ADDRESS")
        .env_remove("TEMPORAL_NAMESPACE")
        .output()
        .expect("run next");
    assert!(output.status.success(), "next on {dir}: {output:?}");
    let printed = String::from_utf8(output.stdout).expect("UTF-8 text");
    printed.lines().take(2).collect::<Vec<_>>().join("\n")
}

/// The checkpoint `dir` of the case's directory, read from the disk: its `record.json` as bytes
/// and as JSON, after each copy is held equal to the file it copies and the copies' paths to
/// `paths`, in order.
fn exported(case: &Case, dir: &str, paths: &[PathBuf]) -> (Vec<u8>, Value) {
    let dir = case.path(dir);
    let manifest = fs::read(dir.join("manifest.json")).expect("read the manifest");
    let manifest: Value = serde_json::from_slice(&manifest).expect("the manifest is JSON");
    let entries = manifest["files"]
        .as_array()
        .expect("the manifest's entries");
    let named: Vec<&str> = entries
        .iter()
        .map(|e| e["path"].as_str().unwrap())
        .collect();
    let paths: Vec<&str> = paths.iter().map(|p| p.to_str().unwrap()).collect();
    assert_eq!(named, paths);
    for entry in entries {
        let copy = dir
            .join("files")
            .join(entry["copy"].as_str().expect("a copy"));
        let path = entry["path"].as_str().expect("a path");
        let read = |path: &Path| fs::read(path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
        assert_eq!(read(&copy), read(Path::new(path)), "{path}");
    }
    let bytes = fs::read(dir.join("record.json")).expect("read the record");
    let out = serde_json::from_slice(&bytes).expect("the record is JSON");
    (bytes, out)
}

/// The names that stand in the case's directory, in order.
fn names(case: &Case) -> Vec<String> {
    let entries = fs::read_dir(case.dir.path()).expect("list the case's directory");
    let mut names: Vec<String> = entries
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into()
        })
        .collect();
    names.sort();
    names
}

/// The case's directory holds the names of `before` and the two logs of the export to `to`, and so
/// nothing at `to` and nothing of that export beside it.
#[track_caller]
fn nothing_new(case: &Case, before: &[String], to: &str) {
    let mut after = names(case);
    after.retain(|name| {
        ![format!("export-{to}.log"), format!("export-{to}.out.log")].contains(name)
    });
    assert_eq!(after, before, "the export to {to} left an entry");
}

/// The owner answers once, and the applier waits for the case's word. The case ends with its
/// worker stopped and one export that the call timeout ends, beside the resume that
/// `stack/checkpoint.rs` holds to its call timeout.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_export_at_each_safe_pause_holds_the_list_and_none_is_written_over_an_application() {
    let id = "exported";
    let mut case = Case::new(Some(&request(id, 20, 60)), Some(WAITING_APPLIER)).await;
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    let file = case.path(&format!("assignments/ada/{id}.md"));

    // With the instruction laid and the answer awaited.
    case.wait_for(&format!("assignments/ada/{id}.md"), started + duty)
        .await;
    read_out(&case, id, |out| laid(out, "ada"), started + duty).await;
    let (status, printed) = export(&case, id, "awaited", started + duty).await;
    assert!(status.success(), "export ended with {status}: {printed}");
    assert_eq!(
        printed,
        format!(
            "request {id}: read in the namespace {}; checkpoint awaited\n",
            case.namespace
        )
    );
    // A destination whose name holds a line feed: the line shows it escaped (issue 165).
    let (status, printed) = export(&case, id, "line\nfeed", started + duty).await;
    assert!(status.success(), "export ended with {status}: {printed}");
    assert_eq!(
        printed,
        format!(
            "request {id}: read in the namespace {}; checkpoint line\\nfeed\n",
            case.namespace
        )
    );
    // At the path of the result, which does not stand yet: refused, with nothing laid there, and
    // the duty's reply writes its result there below. The logs' name leaves out the result's.
    let before = names(&case);
    let args = ["export", "--request", id, "--to", "result.json"];
    let mut refused = case.start("export-needed", &args);
    let status = refused.wait(started + duty).await;
    assert_eq!(status.code(), Some(1));
    let printed = fs::read_to_string(case.path("export-needed.log")).expect("read the log");
    assert_eq!(case.out("export-needed"), "");
    let line = format!(
        "/result.json: it is the result of request {id}; no set was written; choose another \
         directory\n"
    );
    assert!(printed.ends_with(&line), "{printed}");
    assert_eq!(printed.lines().count(), 1, "{printed}");
    nothing_new(&case, &before, "needed");
    let (_, bytes) = case.record(id, "at-awaited.json", started + duty).await;
    let (written, awaited) = exported(&case, "awaited", std::slice::from_ref(&file));
    assert_eq!(
        Some(written),
        bytes,
        "the set's record is not record's read-out"
    );
    assert_eq!(
        next(&case, "awaited"),
        format!("request: {id}\nnext: answer ada version 1")
    );
    let request_file = case.path("request.json");
    let text = fs::read_to_string(&request_file).expect("read the request");
    assert_eq!(awaited["request"]["text"], text);
    assert_eq!(awaited["request"]["path"], request_file.to_str().unwrap());
    assert!(text.contains(&format!("\"id\": \"{id}\"")), "{text}");
    assert_eq!(awaited["holder"], "ada");
    assert_eq!(awaited["authority_version"], 1);
    let accepted = case.accepted(id, until).await;
    let at = rfc3339(accepted);
    assert_eq!(awaited["accepted_at"], at);
    let versions = serde_json::json!([
        { "version": 1, "holder": "ada", "cause": "accepted", "at": at }
    ]);
    assert_eq!(awaited["versions"], versions);
    assert_eq!(awaited["successor"], "lin");
    let open = serde_json::json!([
        { "kind": "timer", "deadline": "request", "due": rfc3339(accepted + deadline) },
        { "kind": "timer", "deadline": "duty", "due": rfc3339(accepted + duty) },
        { "kind": "answer", "name": "ada" }
    ]);
    assert_eq!(awaited["open"], open);
    let instructions = awaited["instructions"]
        .as_array()
        .expect("the instructions");
    assert_eq!(instructions.len(), 1);
    assert_eq!(instructions[0]["to"], "ada");
    assert_eq!(instructions[0]["file"], file.to_str().unwrap());
    assert!(awaited.get("target_revision").is_none() && awaited.get("actions").is_none());

    // Behind the answer, while the application runs.
    assert!(case.answer(id, "ada", until).await.success());
    case.wait_for("applications.log", until).await;
    let before = names(&case);
    let (status, printed) = export(&case, id, "applying", until).await;
    assert_eq!(
        status.code(),
        Some(1),
        "export ended with {status}: {printed}"
    );
    assert!(
        printed.starts_with("factory-runtime: no safe pause: the record keeps open: apply "),
        "{printed}"
    );
    assert_eq!(printed.lines().count(), 1, "{printed}");
    nothing_new(&case, &before, "applying");

    // Behind the duty's end.
    fs::write(case.path("go"), "").expect("let the applier go");
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    let (status, printed) = export(&case, id, "closed", until).await;
    assert!(status.success(), "export ended with {status}: {printed}");
    let evidence = |kind: &str| case.path(&format!("runs/{id}/{kind}/attempt-1/evidence.md"));
    let paths = [file, evidence("apply"), evidence("verify")];
    let (written, closed) = exported(&case, "closed", &paths);
    let (_, bytes) = case.record(id, "at-closed.json", until).await;
    assert_eq!(
        Some(written),
        bytes,
        "the set's record is not record's read-out"
    );
    let result = case.path("result.json");
    assert_eq!(
        next(&case, "closed"),
        format!("request: {id}\nnext: none completed {}", result.display())
    );
    let revision = sha256(&case.path("dashboard/dashboard.md"));
    assert_eq!(closed["target_revision"], revision);
    let actions = closed["actions"].as_array().expect("the actions");
    assert_eq!(actions.len(), 2, "{closed}");
    for (action, kind) in actions.iter().zip(["apply", "verify"]) {
        assert_eq!(action["kind"], kind);
        assert_eq!(action["outcome"], "completed");
        assert!(action["ended_at"].is_string(), "{action}");
        assert_eq!(action["evidence"], evidence(kind).to_str().unwrap());
    }
    assert_eq!(actions[1]["revision"], revision);
    let text = fs::read_to_string(&result).expect("read the result");
    let read: Value = serde_json::from_str(&text).expect("the result is JSON");
    assert_eq!(closed["result"], read);
    let reader = case.result(id);
    assert_eq!(closed["result"]["id"], reader.id);
    assert_eq!(reader.outcome, Outcome::Completed);
    assert_eq!(
        closed["result"]["evidence"],
        reader.evidence.as_deref().and_then(Path::to_str).unwrap()
    );
    for field in ["request", "accepted_at", "versions", "successor"] {
        assert_eq!(awaited[field], closed[field], "{field}");
    }

    // Behind the duty's end, with the output a pipe whose reader has closed.
    let (reader, writer) = std::io::pipe().expect("a pipe");
    drop(reader);
    let output = Command::new(env!("CARGO_BIN_EXE_factory-runtime"))
        .args(["export", "--request", id, "--to", "piped"])
        .current_dir(case.dir.path())
        .env("TEMPORAL_NAMESPACE", &case.namespace)
        .stdout(writer)
        .output()
        .expect("run export");
    let printed = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{printed}");
    let failed = "/piped: the set stands whole, and its line could not be written: Broken pipe";
    assert!(
        printed.ends_with(&format!("{failed} (os error 32)\n")),
        "{printed}"
    );
    assert!(printed.starts_with("factory-runtime: /") && printed.lines().count() == 1);
    factory_runtime::checkpoint::check(&case.path("piped")).expect("the set at piped is whole");

    // An update the server does not know.
    let before = names(&case);
    let (status, printed) = export(&case, "no-such-update", "unknown", until).await;
    assert_eq!(
        status.code(),
        Some(1),
        "export ended with {status}: {printed}"
    );
    assert_eq!(printed.lines().count(), 1, "{printed}");
    nothing_new(&case, &before, "unknown");

    // With no worker, at the call timeout of `record`, which the README states as 15 seconds, and
    // beside it a resume of another duty that waits out its own.
    case.worker = None;
    let before = names(&case);
    let ((status, printed), ()) = tokio::join!(
        export(&case, id, "unanswered", until),
        super::checkpoint::a_resume_with_no_worker_ends_at_3_and_record_settles_a_late_duty()
    );
    assert_eq!(
        status.code(),
        Some(3),
        "export ended with {status}: {printed}"
    );
    let line = format!(
        "factory-runtime: request {id}: no worker gave the record in 15s; a running worker of the \
         namespace {} returns the record, of an ended update as well\n",
        case.namespace
    );
    assert_eq!(printed, line);
    nothing_new(&case, &before, "unanswered");
}
