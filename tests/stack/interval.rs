//! The time between two attempts of one kind on the target (issue 135): a fault that lasts a
//! second or two stands over the first attempt of an install or of a read. The worker's
//! `runs/<id>` takes no new directory, by its mode bits, or the verifier reports the target
//! away or the change absent. The fault is the case's own, in the case's directory, and is
//! lifted again. At `5e57bd6f36d3ed6c35292e7c4327caae192e5beb`, ahead of the read before a retry,
//! the engine tried an install and a read three times, a second and then two apart, and the
//! first three cases pass there. The last four stand over a made target that shows a change
//! behind the applier's handing of it, with no fault at all (issue 139). Each case's id ends with
//! the test's process id.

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

/// Behind an application that completed, the verifier's read of a stale view does not show the
/// line once and shows it a second later (issue 135). Its side can lag behind the applier's
/// write, so the first read states no finding, as its instruction asks (issue 139); the read
/// behind it waits 1 second behind the failed one, and the update completes. Rejects reads that
/// follow one another with no time between them: the three end inside the stale view, and the
/// update fails at `verification`, `unread`, behind a target that holds the change.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_verifier_that_does_not_see_the_line_once_and_sees_it_a_second_later_completes() {
    let evidence = "# Verification\\n\\nFailed: the view read does not show the line yet.\\n";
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

/// How long the late target takes to show a change that it took, in seconds, as `sleep` reads
/// it: inside the 3 seconds that the waits between reads cover.
const LATE: &str = "1";

/// A lateness past the request's deadline of 12 seconds.
const PAST_THE_DEADLINE: &str = "14";

/// A made applier for the late target: under the target's lock it compares the version as the
/// example's applier does, looks in the dashboard for a line of the request, leaving the target
/// as it is where one stands, and else hands the line to the target's own queue, the directory
/// `spool` beside the dashboard, which [`LateTarget`] takes up. With `fails_once` its first
/// application ends at status 1 behind the handing, with no evidence, as an applier does whose
/// call to its target ended in an error behind the target's taking of it.
fn queueing_applier(fails_once: bool) -> String {
    let failing = if fails_once {
        "[ -e queued-once ] || { : >queued-once; exit 1; }"
    } else {
        ":"
    };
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
if [ -n \"$change\" ]; then
    if grep -q \"(request $id)\\$\" \"$target/dashboard.md\"; then
        printf '# Done\\n\\nThe target held the change already.\\n' >\"$2\"
        exit 0
    fi
    queued=$(mktemp \"$target/spool/XXXXXX\")
    printf -- '- %s (request %s)\\n' \"$change\" \"$id\" >\"$queued.line\"
    rm -f \"$queued\"
    {failing}
fi
printf '# Done\\n\\nUnder version %s.\\n' \"$authority\" >\"$2\"
"
    )
}

/// A verifier made for the late target, which keeps its instruction: the dashboard is a side
/// that can lag behind an applier's write, so a read that shows no line of the request states
/// no finding and ends at status 1, and one that shows the line once passes with
/// `- found: present`.
const LAGGING_SIDE_VERIFIER: &str = "#!/bin/sh
set -eu
field() { sed -n \"s/^- $1: //p\" \"$2\"; }
id=$(field request \"$1\") target=$(field target \"$1\")
count=$(grep -c \"(request $id)\\$\" \"$target/dashboard.md\" || :)
if [ \"$count\" = 1 ]; then
    printf '# Verification\\n\\nThe dashboard shows the line once.\\n\\n- found: present\\n' >\"$2\"
    exit 0
fi
printf '# Verification\\n\\nThe dashboard shows the line %s times; it can show it later.\\n' \\
    \"$count\" >\"$2\"
exit 1
";

/// The late target's own process: it takes each line that an applier queued and appends it to
/// the dashboard `late` seconds on, one line after another. It runs in a process group of its
/// own, which ends with the case.
struct LateTarget(Child);

impl LateTarget {
    fn start(case: &Case, late: &str) -> LateTarget {
        fs::create_dir(case.path("dashboard/spool")).expect("make the target's queue");
        let script = format!(
            "while :; do
    for line in dashboard/spool/*.line; do
        [ -f \"$line\" ] || continue
        sleep {late}
        cat \"$line\" >>dashboard/dashboard.md
        rm -f \"$line\"
    done
    sleep 0.05
done"
        );
        let mut command = Command::new("sh");
        command.args(["-c", &script]).current_dir(case.dir.path());
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        LateTarget(command.spawn().expect("start the late target"))
    }
}

impl Drop for LateTarget {
    fn drop(&mut self) {
        let _ = kill_process_group(Pid::from_child(&self.0), Signal::KILL);
        let _ = self.0.wait();
    }
}

/// How an update over the late target ended: `request`'s status, the result, how often the line
/// stands once the target showed every line it took, and the record's applications and reads.
struct OverLate {
    status: ExitStatus,
    result: Value,
    lines: usize,
    applications: Vec<[String; 3]>,
    reads: Vec<[String; 3]>,
}

/// Runs one update over a target that shows each change `late` seconds behind its handing, on
/// the made applier, behind the owner's one answer, with `verifier` in the example's place where
/// given, and waits until the target has shown every line it took.
async fn over_a_late_target(
    name: &str,
    (duty, deadline): (u64, u64),
    late: &str,
    fails_once: bool,
    verifier: Option<&str>,
) -> OverLate {
    let id = format!("late-{name}-{}", std::process::id());
    let id = id.as_str();
    let applier = queueing_applier(fails_once);
    let case = Case::new(Some(&request(id, duty, deadline)), Some(&applier)).await;
    if let Some(verifier) = verifier {
        fs::write(case.path("verify.sh"), verifier).expect("write the verifier");
    }
    let _target = LateTarget::start(&case, late);
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline + Duration::from_secs(15);
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    let status = request.wait(until).await;
    let result = result_of(&case);
    // Every line the target took is shown once its queue is empty and the last one has landed.
    let queued = || fs::read_dir(case.path("dashboard/spool")).map_or(0, Iterator::count);
    while queued() > 0 {
        assert!(Instant::now() < until, "the target did not show its lines");
        tokio::time::sleep(POLL).await;
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    let marker = format!("(request {id})");
    let lines = (case.dashboard().lines())
        .filter(|line| line.ends_with(&marker))
        .count();
    let (applications, reads) = (
        entries_of(&case, id, "apply", until).await,
        entries_of(&case, id, "verify", until).await,
    );
    eprintln!(
        "{name}: request {status}; result {result}; the line {lines} times; applications \
         {applications:?}; reads {reads:?}"
    );
    OverLate {
        status,
        result,
        lines,
        applications,
        reads,
    }
}

/// The target shows a change a second behind the applier's handing of it, as a service does
/// that takes a write at once and serves reads from a copy, and its verifier keeps its
/// instruction: behind the completed application its first read states no finding, and the
/// read a second behind it finds the line and completes the update. Rejects reads that follow
/// one another with no time between them: the three are spent inside the second, and the update
/// fails at `verification`, `unread`, behind a target that holds the change.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_change_the_target_shows_a_second_late_completes_on_a_later_read() {
    let late = over_a_late_target(
        "later-read",
        (20, 30),
        LATE,
        false,
        Some(LAGGING_SIDE_VERIFIER),
    )
    .await;
    assert_eq!(late.lines, 1, "the line stands other than once");
    assert_eq!(late.result["outcome"], "completed", "{}", late.result);
    assert!(late.reads.len() > 1, "no later read: {:?}", late.reads);
    assert!(late.status.success(), "request ended with {}", late.status);
}

/// The same target and verifier, with a lateness of 14 seconds, past the request's deadline of
/// 12: the reads go on, 1, 3 and 7 seconds behind the first one's end, none finds
/// the line or states the change absent, and the update fails at that deadline, ahead of a fifth
/// read's due moment, at `verification` with `effect`
/// `unread`, which says nothing of the target; the target holds the line once a moment later.
/// Rejects a read with no finding taken as one that states the change absent, a result that
/// says `absent` of a target that holds the change, and reads that end by their count.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_change_the_target_shows_past_the_reads_fails_unread_and_stands_once() {
    let late = over_a_late_target(
        "past",
        (10, 12),
        PAST_THE_DEADLINE,
        false,
        Some(LAGGING_SIDE_VERIFIER),
    )
    .await;
    let result = &late.result;
    assert_eq!(late.lines, 1, "the line stands other than once");
    assert_eq!(late.reads.len(), 4, "the reads: {:?}", late.reads);
    assert_eq!(result["outcome"], "failed", "{result}");
    assert_eq!(result["failed_stage"], "verification", "{result}");
    assert_eq!(result["effect"], "unread", "{result}");
    assert_eq!(
        late.status.code(),
        Some(1),
        "request ended with {}",
        late.status
    );
}

/// The same target and verifier, and an applier whose first application hands the change over
/// and then ends at status 1. The read behind it states no finding, the next read a second on
/// finds the line, and the update ends with the line once on that one application. Rejects a
/// further application behind a read that stated no finding: the record holds two, and over a
/// later target the second hands the line over again.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_change_handed_over_by_a_failed_application_stands_once_on_one_application() {
    let late = over_a_late_target(
        "one-application",
        (20, 30),
        LATE,
        true,
        Some(LAGGING_SIDE_VERIFIER),
    )
    .await;
    assert_eq!(
        late.lines, 1,
        "the target holds the line {} times: {}",
        late.lines, late.result
    );
    assert_eq!(
        late.applications.len(),
        1,
        "the applications: {:?}",
        late.applications
    );
}

/// The course that the verifier's instruction forbids a verifier to bring about: the example's
/// verifier reads `dashboard.md`, the side its own applier writes to, and states the change
/// absent where no line stands, which over this target's lagging side is no read of what the
/// applier handed over. Behind the failed application the runtime takes that `absent` as true,
/// as the contract gives it, and a second application starts. The line count is left out: it
/// depends on whether the target shows the first line ahead of the second application's look.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_verifier_that_states_absent_on_a_lagging_side_lets_a_second_application_start() {
    let late = over_a_late_target("absent-stated", (20, 30), LATE, true, None).await;
    assert_eq!(
        late.applications.len(),
        2,
        "the applications: {:?}",
        late.applications
    );
}
