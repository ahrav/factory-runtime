//! The engine's database stopped while an applier ends: one case, which `./check.sh` runs alone
//! on the stack behind the other cases, since those share the one server and the one cluster and
//! a database that is down fails whichever of them run then. The stage hands the case the
//! cluster's directory and the log its start writes to, and the case stops and starts the
//! cluster by them as the command does; the server and the worker run throughout. Every
//! expectation is read from the result, the record and the target, and none from elapsed time.
//! The case shows one outage of the database at one moment, on one host, and no outage at
//! another moment, of another length or of the server or the worker.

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

/// A working value: how long the stall's case holds the database's processes stopped, one second
/// past the heartbeat timeout of 3 seconds.
const STALL: Duration = Duration::from_secs(4);

/// The stall's case's one made delay: an application works this long ahead of the shipped
/// applier's run, past the stall's end.
const WORKS: Duration = Duration::from_secs(9);

/// A made applier: an install runs the shipped applier at once; an application marks its start,
/// works [`WORKS`] and then runs the shipped applier, which admits by the version under its lock
/// and writes the line once.
fn working_applier() -> String {
    format!(
        "#!/bin/sh
set -eu
grep -q '^- change: ' \"$1\" || exec sh apply.sh \"$@\"
echo started >>applications.log
sleep {works}
exec sh apply.sh \"$@\"
",
        works = WORKS.as_secs()
    )
}

/// The database's processes held by SIGSTOP from [`Stalled::hold`] until the value drops, which
/// lets them go by SIGCONT on every exit of the case, a failed assertion among them.
struct Stalled(Vec<Pid>);

impl Stalled {
    /// Stops the postmaster of the cluster `cluster`, named by the first line of its
    /// `postmaster.pid`, and each process whose parent the kernel's record names it.
    fn hold(cluster: &str) -> Stalled {
        let file = Path::new(cluster).join("postmaster.pid");
        let text = fs::read_to_string(&file).expect("the postmaster's process id");
        let first = text.lines().next().unwrap_or_default().trim();
        let postmaster: i32 = first.parse().expect("a process id");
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

/// A stall of the database over a working applier: once the record shows the application open
/// and the made applier has marked its start, the case stops
/// the database's processes by SIGSTOP, holds them [`STALL`], one second past the heartbeat
/// timeout, and lets them go by SIGCONT. The server, the worker and the applier run throughout,
/// no process ends, and the applier works on for [`WORKS`] from its start and then runs the
/// shipped applier. `request` ends at status 0 and the result reads `completed` in the owner's
/// name; the applier started once and the line stands once. Rejects an update that a stall of
/// the engine's database fails over a healthy worker and applier: on the tree at `2984cc4` the
/// engine ends the attempt by its heartbeat timeout at the stall's end, the read finds the
/// change absent, the update closes, `request` ends at status 1 with `failed` at `application`
/// and the effect `absent`, and the target refuses the applier at status 3. The case runs alone
/// on a stack, where the stage's variable names the cluster; `./check.sh` names it in no step.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_stall_of_the_database_over_a_working_applier_completes_once() {
    let Ok(cluster) = std::env::var(CLUSTER) else {
        eprintln!("the stall's case runs alone on a stack, where {CLUSTER} is set");
        return;
    };
    let id = "database-stall";
    let case = Case::new(Some(&request(id, 60, 90)), Some(&working_applier())).await;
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
    let stalled = Stalled::hold(&cluster);
    tokio::time::sleep(STALL).await;
    drop(stalled);
    assert_eq!(
        case.dashboard(),
        DASHBOARD,
        "the applier ended inside the stall"
    );
    let status = request.wait(until).await;

    let reply = fs::read_to_string(case.path("result.json")).unwrap_or_default();
    assert!(status.success(), "request ended with {status}: {reply}");
    assert_eq!(case.dashboard(), changed);
    let marked = fs::read_to_string(case.path("applications.log")).expect("the applier's starts");
    assert_eq!(marked, "started\n", "the applier started more than once");
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("ada"));
}
