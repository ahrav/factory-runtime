//! The record read out by the `record` command at three moments of one update, against what
//! stands outside it: the engine's start time, the instruction files, the evidence files, the
//! result file and the dashboard's checksum. At each moment two read-outs are equal byte for
//! byte, and the request, the acceptance's time and the successor are equal at all three; the
//! handoff takes version 2, which the closed record keeps. Each file's fields stand in the
//! table's order. With the worker stopped, `record` writes nothing. Rejects a record kept beside
//! the acting state, a time taken at the read, a file written through another form than the
//! read-out's, and a file written with no worker.
//! Behind the reply, `record` at the result's own path ends at status 1 and leaves its bytes.
//!
//! A case of a result that is the read-out's own destination: ahead of the reply `record` ends
//! at status 1 with nothing laid there, and the owner's answer then brings the reply to it.
//!
//! Another case reads the records behind a verification and an application that failed, with
//! what each failure carried through the engine, and then asks for two records that do not
//! exist: of an id the server does not know, and of an update that refused its request's file.

use super::*;
use factory_runtime::update::rfc3339;
use serde_json::{json, Value};
use temporalio_common::protos::temporal::api::failure::v1::failure::FailureInfo;

/// The record's fields in the order of the contract's table (part 11).
const FIELDS: [&str; 15] = [
    "version",
    "request",
    "accepted_at",
    "state",
    "holder",
    "authority_version",
    "versions",
    "successor",
    "target_revision",
    "open",
    "instructions",
    "answers",
    "refused",
    "actions",
    "result",
];

/// Reads the record of `id` into `record.json` until `ready` holds of it, then once more into
/// `again.json`, and returns the read-out, which the second read gives byte for byte where the
/// history holds as many events behind the two as ahead of them: an event that reached the
/// update between the two sends both again. The file's fields stand each on a line of its own in
/// the table's order. The case fails where `ready` does not hold at `until`.
pub(super) async fn read_out(
    case: &Case,
    id: &str,
    ready: impl Fn(&Value) -> bool,
    until: Instant,
) -> Value {
    loop {
        let events = case.history(id).await.len();
        let (status, bytes) = case.record(id, "record.json", until).await;
        assert!(status.success(), "record ended with {status}");
        let bytes = bytes.expect("the record's file stands");
        let out: Value = serde_json::from_slice(&bytes).expect("the record is one JSON object");
        if ready(&out) {
            let text = String::from_utf8_lossy(&bytes);
            let named = |line: &str| Some(line.strip_prefix("  \"")?.split_once('"')?.0.to_owned());
            let written: Vec<String> = text.lines().filter_map(named).collect();
            let held: Vec<&str> = FIELDS
                .into_iter()
                .filter(|f| out.get(f).is_some())
                .collect();
            assert_eq!(
                written, held,
                "the file's fields are not the table's, in its order"
            );
            let (status, again) = case.record(id, "again.json", until).await;
            assert!(status.success(), "record ended with {status}");
            assert!(
                Instant::now() < until,
                "the second read-out came behind {until:?}"
            );
            let again = again.expect("the second read-out's file stands");
            if case.history(id).await.len() == events {
                assert_eq!(
                    again, bytes,
                    "two read-outs with no event between them differ"
                );
                return out;
            }
        }
        assert!(
            Instant::now() < until,
            "the record is not at its moment in time: {out}"
        );
        tokio::time::sleep(POLL).await;
    }
}

/// Whether the read-out holds an instruction to `name`.
pub(super) fn laid(out: &Value, name: &str) -> bool {
    let instructions = out["instructions"].as_array();
    instructions.is_some_and(|laid| laid.iter().any(|instruction| instruction["to"] == name))
}

/// Holds that the read-out's instruction to `name` is under `version` and names the instruction
/// file of the case's directory, which stands.
fn instruction(case: &Case, out: &Value, (name, version): (&str, u64), id: &str) {
    let laid = out["instructions"].as_array().expect("the instructions");
    let instruction = laid
        .iter()
        .find(|i| i["to"] == name)
        .expect("an instruction");
    let file = case.path(&format!("assignments/{name}/{id}.md"));
    assert_eq!(instruction["file"], file.to_str().expect("a UTF-8 path"));
    assert_eq!(instruction["version"], version);
    assert!(file.is_file(), "the instruction's file does not stand");
}

/// The due moment of the timer of `deadline` that the read-out holds open.
fn due<'a>(out: &'a Value, deadline: &str) -> &'a str {
    let open = out["open"].as_array().expect("what is open");
    let timer = open.iter().find(|item| item["deadline"] == deadline);
    let due = &timer.expect("the deadline's timer")["due"];
    due.as_str().expect("a moment")
}

/// The SHA-256 of the file `path`, as `sha256sum` gives it.
pub(super) fn sha256(path: &Path) -> String {
    let sum = Command::new("sha256sum")
        .arg(path)
        .output()
        .expect("run sha256sum");
    String::from_utf8(sum.stdout).expect("a checksum in UTF-8")[..64].to_owned()
}

/// The names of the entries of the case's directory, in order.
fn entries(case: &Case) -> Vec<String> {
    let listed = fs::read_dir(case.dir.path()).expect("list the case's directory");
    let mut names: Vec<String> = listed
        .map(|entry| {
            let name = entry.expect("an entry").file_name();
            name.to_string_lossy().into_owned()
        })
        .collect();
    names.sort();
    names
}

/// What the activities of the update `id` handed the engine, as its history holds it: each
/// completed activity's value and each failed one's details, read as JSON.
async fn carried(case: &Case, id: &str) -> Vec<Value> {
    let events = case
        .client
        .get_workflow_handle::<TargetUpdate>(id)
        .fetch_history(WorkflowFetchHistoryOptions::default())
        .into_events()
        .await
        .expect("read the workflow's history");
    let payloads = events.iter().filter_map(|event| match &event.attributes {
        Some(Attributes::ActivityTaskCompletedEventAttributes(completed)) => {
            completed.result.clone()
        }
        Some(Attributes::ActivityTaskFailedEventAttributes(failed)) => {
            match failed.failure.as_ref()?.failure_info.as_ref()? {
                FailureInfo::ApplicationFailureInfo(application) => application.details.clone(),
                _ => None,
            }
        }
        _ => None,
    });
    payloads
        .flat_map(|payloads| payloads.payloads)
        .filter_map(|payload| serde_json::from_slice(&payload.data).ok())
        .collect()
}

/// Holds that the last line of `record` names its conflict with the result of `id` and the next
/// step, a separate output.
fn names_the_result(case: &Case, id: &str) {
    let log = fs::read_to_string(case.path("record.log")).expect("read the record's log");
    let said = log.lines().last().unwrap_or_default();
    let opens = format!("factory-runtime: request {id}: invalid: ");
    assert!(said.starts_with(&opens), "{log}");
    refused(case, ": --out names its result, and no record was written");
}

/// Holds that the last line of `record` names `conflict` and the next step, a separate output.
fn refused(case: &Case, conflict: &str) {
    let log = fs::read_to_string(case.path("record.log")).expect("read the record's log");
    let said = log.lines().last().unwrap_or_default();
    assert!(
        said.contains(conflict) && said.ends_with("choose a separate output file"),
        "{log}"
    );
}

/// The owner stays silent to the duty's deadline, and the successor's answer brings the result.
/// The owner's instruction states the due moments of both timers as the record reads them out, and
/// the successor's the request's alone. Once the successor's instruction is laid, the owner's file
/// is the notice of version 2 and holds no command that answers. Rejects a moment counted from the
/// task and not from the acceptance, and a handoff that leaves the owner its command (issue 156).
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn the_record_reads_out_the_acting_state_during_the_update_and_behind_its_result() {
    let id = "read-out";
    let mut case = Case::new(Some(&request(id, 4, 60)), None).await;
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
    let accepted = rfc3339(case.accepted(id, until).await);
    assert_eq!(owner["accepted_at"], accepted);
    let versions = serde_json::json!([
        { "version": 1, "holder": "ada", "cause": "accepted", "at": accepted }
    ]);
    assert_eq!(owner["versions"], versions);
    instruction(&case, &owner, ("ada", 1), id);
    let text = |name: &str| {
        let file = case.path(&format!("assignments/{name}/{id}.md"));
        fs::read_to_string(file).expect("the holder's file")
    };
    let moments = format!(
        "\n- answer by: {}, behind which the duty goes to lin\n- the update ends: {}\n",
        due(&owner, "duty"),
        due(&owner, "request")
    );
    let owners = text("ada");
    assert!(owners.contains(&moments), "{moments} is not in {owners}");
    let file = case.path("request.json");
    assert_eq!(
        owner["request"]["path"],
        file.to_str().expect("a UTF-8 path")
    );
    assert_eq!(owner["request"]["text"], fs::read_to_string(&file).unwrap());
    assert_eq!(owner["successor"], "lin");
    assert!(owner.get("actions").is_none() && owner.get("result").is_none());

    // Behind the handoff, whose version carries a moment at or behind the due one, both by the
    // record's own clock.
    let handed = |out: &Value| laid(out, "lin");
    let successor = read_out(&case, id, handed, until).await;
    let handoff_due = rfc3339(case.accepted(id, until).await + duty);
    let moment = successor["versions"][1]["at"].as_str().expect("a moment");
    assert!(
        moment >= handoff_due.as_str(),
        "handed on at {moment}, due at {handoff_due}"
    );
    assert_eq!(successor["holder"], "lin");
    assert_eq!(successor["state"], "held");
    assert_eq!(successor["authority_version"], 2);
    let handoff = serde_json::json!({ "version": 2, "holder": "lin", "cause": "deadline" });
    let taken = successor["versions"].as_array().expect("the versions");
    let mut fields = taken[1].clone();
    let fields_of = fields.as_object_mut().expect("an object");
    fields_of.remove("at");
    let installed = fields_of
        .remove("installed_at")
        .expect("the install's return");
    assert_eq!((taken[0].clone(), fields), (versions[0].clone(), handoff));
    let install = &successor["actions"][0];
    assert_eq!(
        (&install["kind"], &install["outcome"]),
        (&"install".into(), &"completed".into())
    );
    assert_eq!(install["ended_at"], installed);
    assert_eq!(
        (&install["holder"], &install["version"]),
        (&"lin".into(), &2.into())
    );
    let evidence = PathBuf::from(
        install["evidence"]
            .as_str()
            .expect("the install's evidence"),
    );
    assert!(evidence.starts_with(case.path(&format!("runs/{id}/install"))));
    assert!(evidence.is_file(), "{} does not stand", evidence.display());
    instruction(&case, &successor, ("ada", 1), id);
    instruction(&case, &successor, ("lin", 2), id);
    let given = text("ada");
    let moved = given.contains("\n- moved to version: 2\n");
    assert!(
        moved && !given.contains("factory-runtime answer"),
        "{given}"
    );
    let ends = format!("\n- the update ends: {}\n", due(&successor, "request"));
    let successors = text("lin");
    let binds = successors.contains("- answer by: ");
    assert!(successors.contains(&ends) && !binds, "{successors}");
    let awaited = serde_json::json!({ "kind": "answer", "name": "lin" });
    let open = successor["open"].as_array().expect("what is open");
    assert!(open.contains(&awaited), "{successor}");

    assert!(case.answer(id, "lin", until).await.success());
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");

    // Behind the result.
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let result_text = fs::read_to_string(case.path("result.json")).expect("read the result");
    let written: Value = serde_json::from_str(&result_text).expect("the result is JSON");
    assert_eq!(closed["result"], written);
    let actions = closed["actions"].as_array().expect("the actions");
    assert_eq!(actions.len(), 3, "{closed}");
    assert_eq!(actions[0], successor["actions"][0]);
    for (action, kind) in actions[1..].iter().zip(["apply", "verify"]) {
        assert_eq!(action["kind"], kind);
        assert_eq!(action["holder"], "lin");
        assert_eq!(action["outcome"], "completed");
        let evidence = case.path(&format!("runs/{id}/{kind}/attempt-1/evidence.md"));
        assert_eq!(action["evidence"], evidence.to_str().expect("a UTF-8 path"));
        assert!(evidence.is_file(), "{} does not stand", evidence.display());
    }
    let revision = sha256(&case.path("dashboard/dashboard.md"));
    assert_eq!(actions[2]["revision"], revision);
    assert_eq!(closed["target_revision"], revision);
    // The verification's activity returned its evidence with both of the verifier's items.
    let read = json!({
        "evidence": actions[2]["evidence"], "revision": revision, "found": "present",
    });
    let carried = carried(&case, id).await;
    assert!(
        carried.contains(&read),
        "no activity returned {read}: {carried:?}"
    );
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    for field in ["request", "accepted_at", "successor"] {
        assert_eq!(owner[field], successor[field], "{field}");
        assert_eq!(owner[field], closed[field], "{field}");
    }
    assert_eq!(successor["versions"], closed["versions"]);

    let (read, after) = case.record(id, "result.json", until).await;
    assert!(
        after.as_deref() == Some(result_text.as_bytes()),
        "record: {read}; the published result changed"
    );
    assert_eq!(read.code(), Some(1), "a read-out at the result");
    names_the_result(&case, id);

    // With no worker, `record` ends at status 3 at its call timeout, which its message names
    // as the README states it, and writes nothing: the directory stands as it stood.
    case.worker = None;
    let standing = entries(&case);
    let (status, bytes) = case.record(id, "stopped.json", until).await;
    assert_eq!(status.code(), Some(3), "record with no worker");
    assert_eq!(bytes, None, "a record was written with no worker");
    assert_eq!(entries(&case), standing, "a file was laid with no worker");
    let log = fs::read_to_string(case.path("record.log")).expect("read the record's log");
    let line = format!(
        "factory-runtime: request read-out: no worker gave the record in 15s; a running worker \
         of the namespace {} returns the record, of an ended update as well\n",
        case.namespace
    );
    assert!(log.ends_with(&line), "{log}");
}

/// A result may itself be named `record.json`, the example destination for a read-out.
/// Reading during assignment must not occupy the name the reply will need: the read ends at
/// status 1 with nothing laid, and the owner's answer then brings the reply to that name.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn reading_a_duty_does_not_displace_its_pending_result() {
    let id = "pending-result";
    let text = request(id, 30, 120).replace("result.json", "record.json");
    let case = Case::new(Some(&text), None).await;
    let (_, deadline) = case.deadlines();
    let (mut requester, started, _) = case.request();
    let until = started + deadline;
    case.wait_for("assignments/ada/pending-result.md", until)
        .await;
    let (read, laid) = case.record(id, "record.json", until).await;
    let at_result = (read.code(), laid.is_some());
    assert_eq!(at_result, (Some(1), false), "status; a file at the result");
    names_the_result(&case, id);
    assert!(case.answer(id, "ada", until).await.success());
    let reply = requester.wait(until).await;
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    assert!(reply.success(), "record: {read}; request: {reply}");
    assert_eq!(
        UpdateResult::read(&case.path("record.json"))
            .unwrap()
            .outcome,
        Outcome::Completed
    );
}

/// `record` writes in none of the three trees that the runtime lays beside the result. With the
/// owner's instruction standing for the open duty, `record` at its path, at that path through a
/// link to `assignments`, at a new name in `runs/<id>/` through a `..` while `runs` does not
/// stand, and
/// at that name given bare from beside the result while `runs` does not stand, ends at status 1
/// with the line that names the directory, and the instruction stands byte for byte with its
/// mode; behind the reply, `record` at a new name in the standing `runs/<id>/`, and at one in the
/// standing `holds/`, ends so as well and creates nothing there, and three kinds of call that
/// need only a record that reads follow them: `record` at a
/// name in a directory that stands nowhere, outside the trees, ends at status 1 with the line that
/// its directory does not stand, and creates nothing, `record` at a name below a file ends with
/// the line that it compared nothing, as before, and `record` at `.result-staging-1-0` beside the
/// result, a name the writer reserves for its staging files, ends at status 1 with the line that
/// names it so, and creates nothing. Rejects a `record` that replaces the instruction or lays a
/// file in `runs` or in `holds`, where it would stand as the hold of a result of its name, a
/// refusal that compares the names alone, which the link passes, one that
/// compares a relative path unanchored, which the bare name passes, one that takes a directory
/// that does not resolve for one outside, and a `record` that writes at a staging name, which the
/// worker would link at its result.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn record_writes_nothing_in_the_trees_beside_the_result() {
    use std::os::unix::fs::PermissionsExt;
    let id = "record-in-trees";
    let case = Case::new(Some(&request(id, 30, 120)), None).await;
    let (_, deadline) = case.deadlines();
    let (mut requester, started, _) = case.request();
    let until = started + deadline;
    let laid = format!("assignments/ada/{id}.md");
    case.wait_for(&laid, until).await;
    let file = case.path(&laid);
    let held = |file: &Path| {
        (
            fs::read(file).unwrap(),
            fs::metadata(file).unwrap().permissions().mode(),
        )
    };
    let standing = held(&file);
    std::os::unix::fs::symlink("assignments", case.path("trees")).expect("link the trees");
    std::os::unix::fs::symlink("runs/end.json", case.path("end")).expect("link into runs");
    let conflict = |out: &str| {
        format!(
            "factory-runtime: request {id}: invalid: {out}: --out lies in a directory the runtime \
             writes beside its result, and no record was written"
        )
    };
    let run = format!("runs/{id}/record.json");
    assert!(
        !case.path("runs").exists(),
        "runs stands ahead of the answer"
    );
    for out in [
        &laid,
        &format!("trees/ada/{id}.md"),
        &format!("dashboard/../{run}"),
        &run,
        // A link to a name in `runs`, which does not stand yet (issue #286).
        "end",
    ] {
        let (read, _) = case.record(id, out, until).await;
        assert_eq!(read.code(), Some(1), "record at {out}");
        refused(&case, &conflict(out));
        assert_eq!(
            held(&file),
            standing,
            "the instruction changed behind record at {out}"
        );
        assert!(
            !case.path("runs").exists(),
            "runs came to stand behind record at {out}"
        );
    }
    assert!(case.answer(id, "ada", until).await.success());
    let reply = requester.wait(until).await;
    assert!(reply.success(), "request ended with {reply}");
    let names = |dir: &str| {
        let listed = fs::read_dir(case.path(dir)).expect("list the directory");
        let mut names: Vec<_> = listed.map(|entry| entry.unwrap().file_name()).collect();
        names.sort();
        names
    };
    let before = names(&format!("runs/{id}"));
    let (read, laid) = case.record(id, &run, until).await;
    assert_eq!(
        (read.code(), laid),
        (Some(1), None),
        "status; a record in runs"
    );
    refused(&case, &conflict(&run));
    assert_eq!(
        names(&format!("runs/{id}")),
        before,
        "an entry came to stand in runs/{id}"
    );
    let hold = format!("holds/{id}.json");
    let before = names("holds");
    let (read, laid) = case.record(id, &hold, until).await;
    assert_eq!(
        (read.code(), laid),
        (Some(1), None),
        "status; a record in holds"
    );
    refused(&case, &conflict(&hold));
    assert_eq!(names("holds"), before, "an entry came to stand in holds");
    // A first directory that stands nowhere, outside the trees: the line says so, with its step,
    // ahead of the connection and, under a tree's name, which the path alone does not settle,
    // behind the comparison.
    for gone in [format!("gone/{id}.json"), format!("gone/runs/{id}.json")] {
        let (read, _) = case.record(id, &gone, until).await;
        let log = fs::read_to_string(case.path("record.log")).expect("read the record's log");
        let said = log.lines().last().unwrap_or_default();
        let absent = format!(
            "factory-runtime: request {id}: invalid: {gone}: the directory of --out does not \
             stand, and no record was written; make that directory, or name an --out in a \
             directory that stands"
        );
        assert_eq!((read.code(), said), (Some(1), &*absent), "{log}");
    }
    assert!(
        !case.path("gone").exists(),
        "gone came to stand behind record"
    );
    // Another fault of that comparison keeps its line: a directory of `--out` below a file.
    let below = "request.json/sub/record.json";
    let (read, _) = case.record(id, below, until).await;
    let log = fs::read_to_string(case.path("record.log")).expect("read the record's log");
    let kept = format!(
        "factory-runtime: request {id}: invalid: {below}: not compared with the directories the \
         runtime writes beside its result: Not a directory (os error 20), and no record was \
         written; choose a separate output file"
    );
    assert_eq!((read.code(), log.lines().last()), (Some(1), Some(&*kept)));
    // A name the writer reserves for the result's staging files, beside the result.
    let staged = ".result-staging-1-0";
    let standing_entries = entries(&case);
    let (read, written) = case.record(id, staged, until).await;
    assert_eq!(
        (read.code(), written),
        (Some(1), None),
        "status; a record at {staged}"
    );
    refused(
        &case,
        &format!(
            "{staged}: a name the runtime reserves for its staging files; no record was written"
        ),
    );
    assert_eq!(
        entries(&case),
        standing_entries,
        "an entry came to stand behind record at {staged}"
    );
}

/// A made applier: it writes evidence and leaves the target, and it ends at status 1 for the
/// request `failed-apply` alone.
const LEAVING_APPLIER: &str = "#!/bin/sh
printf '# Application\\n\\nLeft the target.\\n' >\"$2\"
! grep -q '^- request: failed-apply$' \"$1\"
";

/// Two failed ends and two reads with no record, on one worker. A verification that fails to its
/// attempts' end: the record behind the result holds the result as the file holds it, and on the
/// last of the verification's entries that attempt's evidence, which stands and which the result
/// names with `effect` `absent`, and the revision that evidence states, the dashboard's SHA-256,
/// which is `target_revision`; the failure carries that revision with `absent`. An application
/// that fails behind its evidence: its first entry holds that evidence, a read follows it, and
/// the result names the evidence of the last read, which found the change absent; `record` at
/// that result ends at status 1 with its bytes left, where the request's file on disk names
/// another result. Then `record` for an id the server does not know, and for an update that
/// refused its request's file, ends above status 0 and leaves the directory as it stood. Rejects
/// a failure that travels with no evidence, no revision or no finding, a record's result that is
/// not the file's, a guard that reads the request's file again, and a read with no record that
/// ends at status 0 or lays a file.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn failed_ends_read_out_with_what_they_brought_and_no_record_writes_nothing() {
    let id = "failed-read-out";
    let case = Case::new(Some(&request(id, 20, 120)), Some(LEAVING_APPLIER)).await;
    let (_, deadline) = case.deadlines();
    let (mut first, started, _) = case.request();
    let until = started + deadline;
    case.wait_for("assignments/ada/failed-read-out.md", until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    let status = first.wait(until).await;
    assert!(!status.success(), "request ended with {status}");

    let result = |name: &str| -> Value {
        let written = fs::read_to_string(case.path(name)).expect("read the result");
        serde_json::from_str(&written).expect("the result is JSON")
    };
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let written = result("result.json");
    assert_eq!(written["failed_stage"], "verification");
    assert_eq!(closed["result"], written);
    let verification = closed["actions"].as_array().and_then(|a| a.last());
    let verification = verification.expect("the actions");
    assert_eq!(verification["kind"], "verify");
    assert_eq!(verification["outcome"], "failed");
    let path = verification["evidence"]
        .as_str()
        .expect("the read's evidence");
    assert_eq!(written["evidence"], path);
    assert_eq!(written["effect"], "absent");
    let evidence = PathBuf::from(path);
    assert!(evidence.starts_with(case.path("runs/failed-read-out/verify")));
    let revision = sha256(&case.path("dashboard/dashboard.md"));
    assert_eq!(verification["revision"], revision);
    assert_eq!(closed["target_revision"], revision);
    let stated = fs::read_to_string(&evidence).expect("read the verifier's evidence");
    let items = format!("\n- revision: {revision}\n- found: absent\n");
    assert!(stated.ends_with(&items), "{stated}");
    let read = json!({ "evidence": path, "revision": revision, "found": "absent" });
    let carried = carried(&case, id).await;
    assert!(
        carried.contains(&read),
        "no failure carries {read}: {carried:?}"
    );

    let id = "failed-apply";
    let text = request(id, 20, 120).replace("result.json", "failed-apply.json");
    case.start_carried(id, &text).await;
    case.wait_for("assignments/ada/failed-apply.md", until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    assert_eq!(
        case.closed(id, until).await,
        WorkflowExecutionStatus::Completed
    );
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let written = result("failed-apply.json");
    assert_eq!(written["failed_stage"], "application");
    assert_eq!(closed["result"], written);
    let evidence = case.path("runs/failed-apply/apply/attempt-1/evidence.md");
    let actions = closed["actions"].as_array().expect("the actions");
    assert_eq!(
        (&actions[0]["kind"], &actions[1]["kind"]),
        (&json!("apply"), &json!("verify"))
    );
    assert_eq!(actions[0]["outcome"], "failed");
    assert_eq!(
        actions[0]["evidence"],
        evidence.to_str().expect("a UTF-8 path")
    );
    assert!(evidence.is_file(), "{} does not stand", evidence.display());
    let last = actions.last().expect("an entry");
    assert_eq!(
        (&last["kind"], &last["found"]),
        (&json!("verify"), &json!("absent"))
    );
    assert_eq!(
        (&written["effect"], &written["evidence"]),
        (&json!("absent"), &last["evidence"])
    );
    // The request's file on disk names `result.json`; the read-out's request names this result.
    let before = fs::read(case.path("failed-apply.json")).expect("read the result");
    let (read, after) = case.record(id, "failed-apply.json", until).await;
    let at_result = (read.code(), after == Some(before));
    assert_eq!(at_result, (Some(1), true), "status; the result kept");
    names_the_result(&case, id);

    let standing = entries(&case);
    let (status, _) = case.record("no-such-update", "unknown.json", until).await;
    assert!(
        !status.success(),
        "record ended with {status} for an unknown id"
    );
    let id = "refused-read-out";
    case.start_carried(id, "{}").await;
    assert_eq!(
        case.closed(id, until).await,
        WorkflowExecutionStatus::Failed
    );
    let (status, _) = case.record(id, "refused.json", until).await;
    assert!(
        !status.success(),
        "record ended with {status} for a refused request"
    );
    let laid = entries(&case);
    assert_eq!(laid, standing, "a read with no record laid a file");
}
