//! The time between two attempts of one kind on the target (issue 135): a fault that lasts a
//! second or two stands over the first attempt of an install or of a read. The worker's
//! `runs/<id>` takes no new directory, by its mode bits, or the verifier reports the target
//! away or the change absent. The fault is the case's own, in the case's directory, and is
//! lifted again. At `5e57bd6f36d3ed6c35292e7c4327caae192e5beb`, ahead of the read before a retry,
//! the engine tried an install and a read three times, a second and then two apart, and the
//! first three cases pass there. Each case's id ends with the test's process id.

use super::*;
use serde_json::Value;

/// How long the fault behind an application lasts: longer than the base's first interval of 1
/// second, shorter than its first two of 3.
const FAULT: Duration = Duration::from_millis(1500);

/// A made applier: under the target's lock it compares the version as the example's applier
/// does, appends the line with no look and writes its evidence; behind an application's
/// evidence it runs `fault`, a shell text that sees the request's id as `$id`.
fn applier(fault: &str) -> String {
    format!(
        "#!/bin/sh
set -eu
field() {{ sed -n \"s/^- $1: //p\" \"$2\"; }}
id=$(field request \"$1\") target=$(field target \"$1\")
change=$(field change \"$1\") authority=$(field authority \"$1\")
exec 9>>\"$target/dashboard.lock\"
flock 9
stored=$(cat \"$target/$id.authority\" 2>/dev/null || echo 0)
if [ \"$authority\" -lt \"$stored\" ]; then
    printf '# Refused\\n\\n- stated: %s\\n- stored: %s\\n' \"$authority\" \"$stored\" >\"$2\"
    exit 3
fi
printf '%s\\n' \"$authority\" >\"$target/$id.authority\"
[ -z \"$change\" ] || printf -- '- %s (request %s)\\n' \"$change\" \"$id\" >>\"$target/dashboard.md\"
printf '# Done\\n\\nUnder version %s.\\n' \"$authority\" >\"$2\"
if [ -n \"$change\" ]; then
    {fault}
fi
"
    )
}

/// The fault of the worker's own files: from the applier's end `runs/<id>` takes no new entry,
/// and the file `closed` tells the case so, which lifts the fault [`FAULT`] on. The case lifts
/// it, and no process of the applier's: a runner may end a command's group with its leader.
const CLOSED_RUNS: &str = "chmod a-w \"runs/$id\"
    : >closed";

/// The fault of the target as its verifier meets it: the file `away` stands from the applier's
/// end until the case removes it.
const AWAY: &str = ": >away";

/// A verifier in front of the example's: while `away` stands it writes `evidence` and ends at
/// status 1; else it is the example's verifier.
fn wrapped(evidence: &str) -> String {
    format!(
        "#!/bin/sh
if [ -e away ]; then
    printf '{evidence}' >\"$2\"
    exit 1
fi
exec sh verify-real.sh \"$@\"
"
    )
}

/// The result file of the case as JSON, null where none stands.
fn result_of(case: &Case) -> Value {
    fs::read_to_string(case.path("result.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Each entry of `kind` in the record of `id`, as `(outcome, started_at, ended_at)`.
async fn entries_of(case: &Case, id: &str, kind: &str, until: Instant) -> Vec<[String; 3]> {
    let (_, record) = case.record(id, "record.json", until).await;
    let record: Value = record
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let text = |entry: &Value, name: &str| entry[name].as_str().unwrap_or_default().to_owned();
    let actions = record["actions"].as_array().map_or(&[][..], Vec::as_slice);
    (actions.iter())
        .filter(|action| action["kind"] == kind)
        .map(|action| ["outcome", "started_at", "ended_at"].map(|name| text(action, name)))
        .collect()
}

/// Runs one update on the made applier with `fault` behind the owner's one answer, lifted
/// `lift` behind the applier's end, and a `verifier` in front of the example's where given, and
/// holds that it completed on the one application: the line once, a `completed` result, status
/// 0.
async fn completes_behind(name: &str, fault: &str, lift: Duration, verifier: Option<&str>) {
    let id = format!("spaced-{name}-{}", std::process::id());
    let id = id.as_str();
    let case = Case::new(Some(&request(id, 20, 30)), Some(&applier(fault))).await;
    if let Some(verifier) = verifier {
        fs::rename(case.path("verify.sh"), case.path("verify-real.sh")).expect("move the verifier");
        fs::write(case.path("verify.sh"), verifier).expect("write the verifier");
    }
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline + Duration::from_secs(15);
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    // The fault stands from the applier's end, which its mark tells, and the case lifts it.
    let mark = if verifier.is_some() { "away" } else { "closed" };
    case.wait_for(mark, until).await;
    tokio::time::sleep(lift).await;
    if verifier.is_some() {
        fs::remove_file(case.path(mark)).expect("lift the fault");
    } else {
        let runs = case.path(&format!("runs/{id}"));
        let lifted = Command::new("chmod").arg("u+w").arg(runs).status();
        assert!(lifted.expect("run chmod").success(), "lift the fault");
    }
    let status = request.wait(until).await;
    let result = result_of(&case);
    let marker = format!("(request {id})");
    let lines = (case.dashboard().lines())
        .filter(|line| line.ends_with(&marker))
        .count();
    let reads = entries_of(&case, id, "verify", until).await;
    // The case's directory goes with its write bits back.
    let _ = Command::new("chmod")
        .args(["-R", "u+w"])
        .arg(case.dir.path())
        .status();
    eprintln!("{name}: request {status}; result {result}; the line {lines} times; reads {reads:?}");
    assert_eq!(lines, 1, "the line stands other than once");
    assert_eq!(
        result["outcome"], "completed",
        "the case {name} failed the update: {result}"
    );
    assert!(status.success(), "request ended with {status}");
}

/// The worker's `runs/<id>` takes no new directory for a second and a half behind an
/// application that changed the target and reported it, so a read's attempt can make no
/// directory of its own. Its one attempt makes its directory again a second later (issue 71),
/// and the update completes; at `5e57bd6` the verification's third attempt, 3 seconds on, found
/// the tree open. Rejects a read that ends at the fault with no riding-out and no wait: the reads
/// are spent inside it, and the update fails at `verification`, `unread`, behind a target that
/// holds the change.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_runs_tree_closed_for_a_moment_behind_the_application_is_ridden_out() {
    completes_behind("closed", CLOSED_RUNS, FAULT, None).await;
}

/// The verifier reports the target away, with evidence and no finding, for a second and a half
/// behind an application that changed the target and reported it. Rejects reads that follow
/// one another with no time between them, for a command that ran.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_target_away_for_a_moment_behind_the_application_is_ridden_out() {
    let evidence = "# Verification\\n\\nFailed: the target is away.\\n";
    completes_behind("away", AWAY, FAULT, Some(&wrapped(evidence))).await;
}

/// Behind an application that completed, the verifier reads `- found: absent` once and the
/// change present a second later (issue 135). The read behind it waits 1 second behind the
/// failed one, and the update completes. Rejects reads that follow one another with no time
/// between them: three state the change absent inside a stale view, and the update fails at
/// `verification`, `absent`, behind a target that holds the change.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_verifier_that_reads_absent_once_and_present_a_second_later_completes() {
    let evidence = "# Verification\\n\\n- found: absent\\n";
    let lift = Duration::from_millis(900);
    completes_behind("stale", AWAY, lift, Some(&wrapped(evidence))).await;
}

/// The duty's deadline of 4 seconds hands the duty to the successor, whose version is installed
/// at the target first. The worker's `runs/<id>` takes no new directory from 3.4 to 5.6 seconds
/// behind the update's start, around that install's first attempt. Its one attempt makes its
/// directory again a second later (issue 71), the successor's instruction is laid and its answer
/// completes the update; at `5e57bd6` the install's third attempt returned. Rejects an install
/// that ends at the fault with no riding-out and no wait: no instruction is laid for the
/// successor, and the duty stays `moving` to
/// the request's deadline, 11 seconds on in this case.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_runs_tree_closed_for_a_moment_at_the_handoff_is_ridden_out() {
    let id = format!("spaced-handoff-{}", std::process::id());
    let id = id.as_str();
    let case = Case::new(Some(&request(id, 4, 15)), None).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline + Duration::from_secs(15);
    let accepted = case.accepted(id, until).await;
    let at = |seconds: f64| {
        let moment = accepted + Duration::from_secs_f64(seconds);
        tokio::time::sleep(moment.duration_since(SystemTime::now()).unwrap_or_default())
    };
    let runs = case.path(&format!("runs/{id}"));
    let chmod = |bits: &str| {
        let changed = Command::new("chmod").arg(bits).arg(&runs).status();
        assert!(changed.expect("run chmod").success(), "chmod {bits}");
    };
    at(3.4).await;
    fs::create_dir_all(&runs).expect("make the runs of the id");
    chmod("a-w");
    at(5.6).await;
    chmod("u+w");
    // The successor answers once its instruction stands; where none is laid, nobody answers.
    let laid = case.path(&format!("assignments/lin/{id}.md"));
    let mut answered = false;
    let status = loop {
        if let Some(status) = request.child.try_wait().expect("look at the request") {
            break status;
        }
        if !answered && laid.is_file() {
            assert!(case.answer(id, "lin", until).await.success());
            answered = true;
        }
        assert!(Instant::now() < until, "request did not end in time");
        tokio::time::sleep(POLL).await;
    };
    let took = started.elapsed();
    let result = result_of(&case);
    let installs = entries_of(&case, id, "install", until).await;
    eprintln!("handoff: request {status} after {took:?}; result {result}; installs {installs:?}");
    assert!(
        answered,
        "no instruction was laid for the successor: {result}"
    );
    assert_eq!(result["outcome"], "completed", "{result}");
    assert!(status.success(), "request ended with {status}");
}
