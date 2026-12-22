//! The engine's database stopped while an applier ends: one case, which `./check.sh` runs alone
//! on the stack behind the other cases, since those share the one server and the one cluster and
//! a database that is down fails whichever of them run then. The stage hands the case the
//! cluster's directory and the log its start writes to, and the case stops and starts the
//! cluster by them as the command does; the server and the worker run throughout. Every
//! expectation is read from the result, the record and the target, and none from elapsed time.
//! The case shows one outage of the database at one moment, on one host, and no outage at
//! another moment, of another length or of the server or the worker. Three cases more pause
//! the database's processes for 4 seconds over a working application, install or read, each
//! alone on a stack where the stage's variable names the cluster; `./check.sh` names them in no
//! step.

use super::effect::{entries, entry};
use super::record::read_out;
use super::*;
use serde_json::Value;

/// The stage's variable of the cluster's directory; the case runs where it is set.
const CLUSTER: &str = "STACK_CLUSTER";

/// The stage's variable of the log that the cluster's start writes to.
const CLUSTER_LOG: &str = "STACK_CLUSTER_LOG";

/// A working value: how long the case holds the database stopped.
const OUTAGE: Duration = Duration::from_secs(18);

/// The case's one made delay: its applier ends this long behind its start, inside the outage.
const ENDS: Duration = Duration::from_secs(4);

/// The reasons the workflow gives an attempt that ended with no report of its activity.
const UNREPORTED: [&str; 4] = [
    "it missed its heartbeat",
    "it never started",
    "it passed its bound",
    "the engine ended it with no report",
];

/// A made applier: it marks its start, waits [`ENDS`], appends the line with no look and writes
/// its evidence.
fn ending_applier() -> String {
    format!(
        "#!/bin/sh
set -eu
field() {{ sed -n \"s/^- $1: //p\" \"$2\"; }}
echo started >>applications.log
sleep {ends}
printf -- '- %s (request %s)\\n' \"$(field change \"$1\")\" \"$(field request \"$1\")\" \\
    >>\"$(field target \"$1\")/dashboard.md\"
printf '# Application\\n\\nAppended the line.\\n' >\"$2\"
",
        ends = ENDS.as_secs()
    )
}

/// Runs `pg_ctl` on the cluster `cluster` with `args`, the words of `check.sh`, and holds that
/// it passed.
fn pg_ctl(cluster: &str, args: &[&str]) {
    let mut command = Command::new("pg_ctl");
    command
        .args(["-D", cluster])
        .args(args)
        .stdout(Stdio::null());
    let status = command.status().expect("run pg_ctl");
    assert!(status.success(), "pg_ctl {args:?} ended with {status}");
}

/// The database's outage over an ending applier: once the record shows the application open and
/// the made applier has marked its start, the case stops the cluster, holds it down [`OUTAGE`],
/// in which the applier changes the target and ends, and starts it again. `request` ends at
/// status 0 and the result reads `completed` in the owner's name; the applier started once and
/// the line stands once; the record holds one application and, last, a read that found the
/// change present; and an application that ended `unknown` states one of the workflow's reasons
/// for an attempt with no report. The case prints how the application ended: a run whose
/// worker's report reached the engine behind the outage passes by a completed application, and
/// shows the recovery and not the read. Rejects a reply of `failed` at `application` with no
/// read over a changed target, and a second application.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_outage_of_the_database_over_an_ending_applier_is_read_and_completes_once() {
    let Ok(cluster) = std::env::var(CLUSTER) else {
        eprintln!("the outage's case runs alone behind the other cases, where {CLUSTER} is set");
        return;
    };
    let log = std::env::var(CLUSTER_LOG).expect("the log of the cluster's start");
    let id = "database-outage";
    let case = Case::new(Some(&request(id, 60, 90)), Some(&ending_applier())).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    let changed = format!("{DASHBOARD}{}\n", line(id));

    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    case.wait_for("applications.log", until).await;
    let open = |out: &Value| entries(out) == [entry("apply", "open", "")];
    read_out(&case, id, open, until).await;
    pg_ctl(&cluster, &["-m", "fast", "-w", "stop"]);
    assert_eq!(
        case.dashboard(),
        DASHBOARD,
        "the applier ended ahead of the outage"
    );
    tokio::time::sleep(OUTAGE).await;
    assert_eq!(
        case.dashboard(),
        changed,
        "the applier did not end inside the outage"
    );
    pg_ctl(&cluster, &["-l", &log, "-w", "-t", "60", "start"]);
    let status = request.wait(until).await;

    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.dashboard(), changed);
    let marked = fs::read_to_string(case.path("applications.log")).expect("the applier's starts");
    assert_eq!(marked, "started\n", "the applier started more than once");
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("ada"));
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let steps = entries(&closed);
    let applications = steps.iter().filter(|step| step[0] == "apply").count();
    assert_eq!(applications, 1, "{closed}");
    let read = entry("verify", "completed", "present");
    assert_eq!(steps.last(), Some(&read), "{closed}");
    let reason = closed["actions"][0]["reason"].as_str().unwrap_or_default();
    if steps[0][..2] == ["apply", "unknown"] {
        assert!(UNREPORTED.contains(&reason), "{closed}");
    } else {
        assert_eq!(steps[0][..2], ["apply", "completed"], "{closed}");
    }
    eprintln!("the outage of {id}: {steps:?}, the application's reason {reason:?}");
}

/// A working value: how long the pause's cases hold the database's processes stopped, one second
/// past the heartbeat timeout of 3 seconds of an install and a read.
const STALL: Duration = Duration::from_secs(4);

/// The pause's cases' one made delay: a made script works this long ahead of the shipped one's
/// run, past the pause's end.
const WORKS: Duration = Duration::from_secs(9);

/// A made script: where its instruction holds `- change: ` as `change` says, it marks its start
/// in `mark`, works [`WORKS`] and then runs the shipped script `shipped`; else it runs that one at
/// once. The shipped applier admits by the version under its lock and writes the line once.
fn working(change: bool, mark: &str, shipped: &str) -> String {
    let test = if change { "||" } else { "&&" };
    format!(
        "#!/bin/sh
set -eu
grep -q '^- change: ' \"$1\" {test} exec sh {shipped} \"$@\"
echo started >>{mark}
sleep {works}
exec sh {shipped} \"$@\"
",
        works = WORKS.as_secs()
    )
}

/// The database's processes held by SIGSTOP from [`Stalled::hold`] until the value drops, which
/// lets them go by SIGCONT on every exit of the case, a failed assertion among them.
struct Stalled(Vec<Pid>);

impl Stalled {
    /// Stops the postmaster of the cluster `cluster`, named by the first line of its
    /// `postmaster.pid`, and each process whose parent the kernel's record names it. Ahead of any
    /// signal the number must name a process that works in the cluster's directory, as a
    /// postmaster does and as `check.sh` holds it, so a stale or wrong file stops nothing.
    fn hold(cluster: &str) -> Stalled {
        let file = Path::new(cluster).join("postmaster.pid");
        let text = fs::read_to_string(&file).expect("the postmaster's process id");
        let first = text.lines().next().unwrap_or_default().trim();
        let postmaster: i32 = first.parse().expect("a process id");
        assert!(postmaster > 0, "postmaster.pid names no process: {first}");
        let at = fs::read_link(format!("/proc/{postmaster}/cwd")).ok();
        let own = fs::canonicalize(cluster).expect("the cluster's directory");
        assert_eq!(
            at,
            Some(own),
            "process {postmaster} is no postmaster of {cluster}"
        );
        let mut ids = vec![postmaster];
        for entry in fs::read_dir("/proc").expect("list /proc").flatten() {
            let name = entry.file_name();
            let Some(id) = name.to_str().and_then(|name| name.parse::<i32>().ok()) else {
                continue;
            };
            let Ok(stat) = fs::read_to_string(entry.path().join("stat")) else {
                continue;
            };
            // Behind the command's name, which can hold a blank: the state, then the parent.
            let parent = stat
                .rsplit_once(") ")
                .and_then(|(_, fields)| fields.split(' ').nth(1)?.parse::<i32>().ok());
            if parent == Some(postmaster) {
                ids.push(id);
            }
        }
        let held = Stalled(ids.into_iter().filter_map(Pid::from_raw).collect());
        held.signal(Signal::STOP);
        held
    }

    fn signal(&self, signal: Signal) {
        for &process in &self.0 {
            // A backend can have ended since the listing.
            let _ = kill_process(process, signal);
        }
    }
}

impl Drop for Stalled {
    fn drop(&mut self) {
        self.signal(Signal::CONT);
    }
}

/// Once the made script has marked its start in `mark` and the record shows the action `kind`
/// open as its last, stops the database's processes of the cluster `cluster` by SIGSTOP, holds
/// them [`STALL`] and lets them go by SIGCONT; the server, the worker and the script run
/// throughout, and the script works on past the pause's end.
async fn pause_over(
    case: &Case,
    cluster: &str,
    (id, kind, mark): (&str, &str, &str),
    until: Instant,
) {
    case.wait_for(mark, until).await;
    let open = |out: &Value| {
        entries(out)
            .last()
            .is_some_and(|e| e[..2] == [kind, "open"])
    };
    read_out(case, id, open, until).await;
    let stalled = Stalled::hold(cluster);
    tokio::time::sleep(STALL).await;
    drop(stalled);
}

/// Holds that `request` ended at status 0 by `until` with the line once and a result that reads
/// `completed` in the name `name`, and returns the closed record.
async fn completed_in(
    case: &Case,
    id: &str,
    name: &str,
    request: &mut Process,
    until: Instant,
) -> Value {
    let status = request.wait(until).await;
    let reply = fs::read_to_string(case.path("result.json")).unwrap_or_default();
    assert!(status.success(), "request ended with {status}: {reply}");
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some(name));
    read_out(case, id, |out| out["state"] == "closed", until).await
}

/// Holds that `ran`, the attempts of one kind that the closed record holds from its action
/// `first` on, took one of two courses, and prints which: the first attempt ended `unknown` by
/// its missed heartbeat and the next one completed as `completed` says; or the first attempt
/// outlasted the pause and completed so, with no second one. The second course comes where a
/// heartbeat that the pause held back is recorded ahead of the overdue timeout; it shows that the
/// pause did no harm and not that a next attempt rides it out.
fn one_of_two_courses(closed: &Value, first: usize, ran: &[[String; 3]], completed: [String; 3]) {
    let unknown = entry(&completed[0], "unknown", "");
    if *ran == [unknown, completed.clone()] {
        let reason = &closed["actions"][first]["reason"];
        assert_eq!(reason, "it missed its heartbeat", "{closed}");
        eprintln!(
            "the first {} ended by the pause, the next completed",
            completed[0]
        );
    } else {
        assert_eq!(*ran, [completed], "{closed}");
        eprintln!("the first {} outlasted the pause", ran[0][0]);
    }
}

/// A pause of the database over a working application: the made applier works [`WORKS`] and the
/// case pauses the database over it. `request` ends at status 0 and the result reads `completed`
/// in the owner's name; the applier started once and the line stands once. Rejects an
/// application whose heartbeat timeout the pause outlasts over a healthy worker and applier: at
/// 3 seconds the engine ends the attempt at the pause's end, the read finds the change absent,
/// the update closes, `request` ends at status 1 with `failed` at `application` and the effect
/// `absent`, and the target refuses the applier at status 3. Each case of a pause runs alone on a
/// stack, where the stage's variable names the cluster; `./check.sh` names it in no step.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_stall_of_the_database_over_a_working_applier_completes_once() {
    let Ok(cluster) = std::env::var(CLUSTER) else {
        eprintln!("the pause's case runs alone on a stack, where {CLUSTER} is set");
        return;
    };
    let id = "database-stall";
    let applier = working(true, "applications.log", "apply.sh");
    let case = Case::new(Some(&request(id, 60, 90)), Some(&applier)).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    pause_over(&case, &cluster, (id, "apply", "applications.log"), until).await;
    assert_eq!(
        case.dashboard(),
        DASHBOARD,
        "the applier ended inside the stall"
    );
    let closed = completed_in(&case, id, "ada", &mut request, until).await;
    let ran = [
        entry("apply", "completed", "present"),
        entry("verify", "completed", "present"),
    ];
    assert_eq!(entries(&closed), ran, "{closed}");
    let marked = fs::read_to_string(case.path("applications.log")).expect("the applier's starts");
    assert_eq!(marked, "started\n", "the applier started more than once");
}

/// A pause of the database over a working install: no answer comes, the duty's deadline hands
/// the duty to `lin` under version 2, and the made applier's install of it works [`WORKS`] while
/// the case pauses the database over it. Either the install's first attempt ends `unknown` by its
/// missed heartbeat at the pause's end and its next attempt installs the version, or the first
/// attempt outlasts the pause and installs it, with no second one; `lin`'s instruction is laid,
/// and `lin`'s answer completes the update with the line once.
/// Rejects an install whose attempt the pause ended as its last, which lays no instruction.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_stall_of_the_database_over_a_working_install_completes_once() {
    let Ok(cluster) = std::env::var(CLUSTER) else {
        eprintln!("the pause's case runs alone on a stack, where {CLUSTER} is set");
        return;
    };
    let id = "install-stall";
    let applier = working(false, "installs.log", "apply.sh");
    let case = Case::new(Some(&request(id, 2, 60)), Some(&applier)).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    pause_over(&case, &cluster, (id, "install", "installs.log"), until).await;
    case.instruction(id, "lin", until).await;
    case.answer_as(id, "lin", 2, until).await;
    let closed = completed_in(&case, id, "lin", &mut request, until).await;
    let steps = entries(&closed);
    let installs = steps.iter().filter(|step| step[0] == "install").count();
    let completed = entry("install", "completed", "");
    one_of_two_courses(&closed, 0, &steps[..installs], completed);
}

/// A pause of the database over a working read: behind the owner's completed application the
/// made verifier works [`WORKS`] ahead of the shipped one's run while the case pauses the
/// database over it. Either the read's first attempt ends `unknown` by its missed heartbeat at the
/// pause's end and its next attempt passes, or the first attempt outlasts the pause and passes,
/// with no second one; the update completes in the owner's name with the line once. Rejects a read
/// whose attempt the pause ended as its last.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_stall_of_the_database_over_a_working_read_completes_once() {
    let Ok(cluster) = std::env::var(CLUSTER) else {
        eprintln!("the pause's case runs alone on a stack, where {CLUSTER} is set");
        return;
    };
    let id = "read-stall";
    let mut case = Case::without_worker(Some(&request(id, 60, 90)), None).await;
    fs::rename(case.path("verify.sh"), case.path("shipped-verify.sh")).expect("keep the verifier");
    case.dir.write(
        "verify.sh",
        &working(true, "reads.log", "shipped-verify.sh"),
    );
    case.start_worker();
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    pause_over(&case, &cluster, (id, "verify", "reads.log"), until).await;
    let closed = completed_in(&case, id, "ada", &mut request, until).await;
    let completed = entry("verify", "completed", "present");
    one_of_two_courses(&closed, 1, &entries(&closed)[1..], completed);
}
