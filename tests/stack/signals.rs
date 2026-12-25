//! Signals at the moments of one update: what a stop of the worker or of a command leaves. The
//! first increment's cases stop the worker by SIGTERM over an open application and while it
//! holds no task. They pass a worker that ends at SIGHUP as at a kill, a runner that leaves the
//! group of a command whose leader a signal ended, a worker that ends at status 0 over an
//! activity task the engine has handed it, and a worker that keeps an inherited ignore of
//! SIGCHLD. Each case holds the update at its moment by a made applier, or by the owner's
//! directory of instructions closed to names and a hold of the worker, sends its signal, and
//! reads what stands: the
//! worker's end, the processes of the command's group, the result, the target, and the server's
//! description of the update and of its namespace.
//!
//! The made delays and bounds of these cases: the gate of case 9's applier, which the case opens
//! once it has read the worker's line at the signal; the gates of the ended applier's first child
//! and of the leaving applier's
//! member, which the cases open behind the reply; each gate opens by itself after ten
//! seconds; the two seconds in which a killed process of a group may still end behind the reply;
//! and the engine's retry interval of a second, inside which the case of the activity
//! task holds its worker.

use super::*;

use temporalio_client::grpc::WorkflowService;
use temporalio_client::tonic;
use temporalio_common::protos::temporal::api::enums::v1::PendingActivityState;
use temporalio_common::protos::temporal::api::workflowservice::v1::DescribeNamespaceRequest;

/// The ids of the processes of the process group `group` that run. One that has ended and
/// waits for its parent to read its status does not. A record that cannot be read for a process
/// that stands fails the case, so no scan that missed a process reads as an empty group.
fn members(group: Pid) -> Vec<String> {
    let group = group.as_raw_nonzero().to_string();
    let runs_in = |id: &String| {
        let Some(stat) = stat_of(id) else {
            return false;
        };
        // The state, the parent, the group.
        let mut fields = stat.split(' ');
        fields.next() != Some("Z") && fields.nth(1) == Some(&group)
    };
    let processes = fs::read_dir("/proc").expect("list the processes");
    let ids = processes.filter_map(|entry| {
        let name = entry.expect("an entry of /proc").file_name();
        let name = name.into_string().ok()?;
        name.parse::<u32>().is_ok().then_some(name)
    });
    ids.filter(runs_in).collect()
}

/// The processes of the group `group` that run on, two seconds behind the call at the most: a
/// process that took the runner's SIGKILL ends when it next runs, which can be behind the reply.
/// The gates of the cases' appliers stay shut for ten seconds.
async fn left_of(group: Pid) -> Vec<String> {
    let until = Instant::now() + Duration::from_secs(2);
    loop {
        let left = members(group);
        if left.is_empty() || Instant::now() > until {
            return left;
        }
        tokio::time::sleep(POLL).await;
    }
}

/// SIGHUP reaches the worker while its applier runs: the signal of a closed terminal and of a
/// service manager's reload. The worker takes it as it takes SIGTERM in case 9, whose body this
/// case shares: it ends at status 0 behind the application, with the target changed, and a
/// second worker carries the update to `completed` on the one application. Rejects a worker
/// that ends at the signal: the applier, left running with no worker above it, changes the
/// target, the application's one attempt runs to its timeout with nobody to report it, and the
/// update fails at `application` behind the changed target. Rejects a worker that ignores the
/// signal as well: it does not end.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_hangup_over_an_open_application_loses_no_outcome() {
    a_stop_over_an_open_application("hangup-worker", Signal::HUP).await;
}

/// A made applier whose leader is a shell that waits for its child, as a script waits for the
/// tool it runs. It records its number and its start. The child records its start; on the first run alone it waits for the case's gate,
/// ten seconds at most, and records that it went past it; and it applies as the shipped applier
/// does.
const CHILD_APPLIER: &str = "#!/bin/sh
echo \"$$ $(cut -d' ' -f22 /proc/$$/stat)\" > applier.pid
sh -c 'echo started >> applications.log
i=0 first=yes; [ \"$(wc -l < applications.log)\" -gt 1 ] && i=200 first=
while [ ! -e gate ] && [ $i -lt 200 ]; do sleep 0.05; i=$((i + 1)); done
[ -z \"$first\" ] || echo \"the first child went past its gate\" >> applications.log
exec sh apply.sh \"$1\" \"$2\"' child \"$1\" \"$2\"
echo \"the leader went on at status $?\" >> applications.log
";

/// SIGTERM reaches the applier's leader alone while its child works, as an operator's `kill` of
/// the applier or the kernel's choice of one process does. The application fails, the read
/// behind it finds the change absent, a second application applies it, and the update completes
/// with the change once; no process of the first applier's group is left behind the reply.
/// Rejects a runner that stops a command's group at its limit alone: the leader's end ends the
/// run and its timer, and the first child runs on with a worker above it and no limit, at its
/// gate behind the reply, and records that it went past the gate to the applier, which the case
/// reads whatever the target holds by then, so a first child that goes on by itself, ahead of the
/// case's gate on a slow host, fails it as well. The leader waits for its gated child, and the
/// case sees the leader and its child in the group just ahead of its signal to the leader, which
/// goes to the process that started when the leader recorded: a
/// scan that sees no process fails the case.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_applier_ended_by_a_signal_leaves_no_process_to_change_the_target_behind_the_reply() {
    let id = "ended-applier";
    let case = Case::new(Some(&request(id, 20, 120)), Some(CHILD_APPLIER)).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.wait_for("assignments/ada/ended-applier.md", until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    case.wait_for("applications.log", until).await;
    let applier = fs::read_to_string(case.path("applier.pid")).expect("read the applier's record");
    let (leader, start) = recorded(&applier);
    let held = members(leader);
    assert!(
        held.len() > 1 && held.contains(&leader.as_raw_nonzero().to_string()),
        "ahead of the signal the applier's group holds {held:?}, not its leader and the child"
    );
    signal_started(leader, start, Signal::TERM).expect("signal the applier's leader");
    let status = request.wait(until).await;
    let left = left_of(leader).await;
    // A child that runs on applies here, behind the reply.
    case.dir.write("gate", "");
    while !members(leader).is_empty() {
        assert!(Instant::now() < until, "the applier's group did not end");
        tokio::time::sleep(POLL).await;
    }

    assert!(status.success(), "request ended with {status}");
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    let runs = fs::read_to_string(case.path("applications.log")).expect("read the applier's runs");
    assert!(
        !runs.contains("the first child went past its gate"),
        "the first applier's child went past its gate to the applier: {runs:?}"
    );
    assert_eq!(
        runs, "started\nstarted\nthe leader went on at status 0\n",
        "the first leader ran on behind its signal"
    );
    assert!(
        left.is_empty(),
        "behind the reply, the processes {left:?} of the ended applier's group run on"
    );
    assert_eq!(
        case.dashboard(),
        format!("{DASHBOARD}{}\n", line(id)),
        "the target does not hold the change once"
    );
}

/// The update's open laying of an instruction, by [`attempt`].
async fn laying(case: &Case, id: &str) -> Option<(i32, bool)> {
    attempt(case, id, ActivityDefinition::name(&Activities::assign)).await
}

/// The update's open `activity` as the server describes it: its attempt, and whether the engine
/// has handed that attempt to a worker. `None` where no such activity is open.
pub(super) async fn attempt(case: &Case, id: &str, activity: &str) -> Option<(i32, bool)> {
    let described = case
        .client
        .get_workflow_handle::<TargetUpdate>(id)
        .describe(WorkflowDescribeOptions::default())
        .await
        .expect("describe the workflow");
    let open = described.raw().pending_activities.iter().find(|open| {
        let kind = open.activity_type.as_ref();
        kind.is_some_and(|kind| kind.name == activity)
    })?;
    Some((open.attempt, open.state() == PendingActivityState::Started))
}

/// The attempt of the update's laying whose report the engine took, as the history holds it: the
/// attempt of the start that the laying's completion names, or `None` where no laying completed.
fn reported_laying(events: &[HistoryEvent]) -> Option<i32> {
    let assign = ActivityDefinition::name(&Activities::assign);
    let scheduled: Vec<i64> = (events.iter())
        .filter(|event| schedules(event, assign))
        .map(|event| event.event_id)
        .collect();
    let attempt = |id: i64| match &events.iter().find(|event| event.event_id == id)?.attributes {
        Some(Attributes::ActivityTaskStartedEventAttributes(started)) => Some(started.attempt),
        _ => None,
    };
    events.iter().find_map(|event| match &event.attributes {
        Some(Attributes::ActivityTaskCompletedEventAttributes(done))
            if scheduled.contains(&done.scheduled_event_id) =>
        {
            attempt(done.started_event_id)
        }
        _ => None,
    })
}

/// Whether the case's namespace reports `worker_poll_complete_on_shutdown`: the server's
/// dynamic configuration key `frontend.enableCancelWorkerPollsOnShutdown`, under which the
/// server ends a stopped worker's polls itself and the worker does not end them at its signal.
pub(super) async fn completes_polls(case: &Case) -> bool {
    let request = DescribeNamespaceRequest {
        namespace: case.namespace.clone(),
        ..Default::default()
    };
    let described = case
        .client
        .clone()
        .describe_namespace(tonic::Request::new(request))
        .await
        .expect("describe the namespace")
        .into_inner();
    let capabilities = described.namespace_info.and_then(|info| info.capabilities);
    capabilities.is_some_and(|capabilities| capabilities.worker_poll_complete_on_shutdown)
}

/// SIGTERM reaches the worker while an activity task is in its hands and not begun. The laying
/// of the owner's instruction fails its first attempt on the owner's directory of instructions,
/// which takes no name (mode 555), and the engine holds the second for its retry interval, a
/// second; the case holds the worker by SIGSTOP inside that second, waits until the engine has
/// handed the second attempt to the held worker's standing poll, opens the directory, and sends
/// SIGTERM and then SIGCONT. The case is passed over where the mode binds nothing, as for root.
/// The attempt reaches the worker ahead of the end of its polls, so
/// the worker runs it, lays the instruction, reports it and ends at status 0, and the owner's
/// answer completes the update on a second worker. Ahead of that worker's start the history
/// holds the engine's completion of the laying's second attempt, the one it handed the stopped
/// worker: the record counts an answer while the laying is open, so the update completes also
/// where the report is lost. Rejects a worker that ends at the signal ahead of its report, and a
/// stack whose namespaces do not
/// report `worker_poll_complete_on_shutdown`: there the worker ends its polls at the signal, and
/// where the handed attempt has not reached it by then, it ends at status 0 over an attempt that
/// it neither ran nor gave back, which the engine holds as started to its heartbeat timeout,
/// whatever worker waits.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_stopped_with_an_activity_task_in_its_hands_runs_and_reports_it() {
    use std::os::unix::fs::PermissionsExt;
    let id = "activity-in-hand";
    let mut case = Case::new(Some(&request(id, 20, 40)), None).await;
    let instruction = case.path("assignments/ada/activity-in-hand.md");
    let owners = case.path("assignments/ada");
    fs::create_dir_all(&owners).expect("lay the owner's directory of instructions");
    let mode = |bits| fs::set_permissions(&owners, fs::Permissions::from_mode(bits));
    mode(0o555).expect("close the owner's directory");
    let probe = owners.join("probe");
    if fs::File::create_new(&probe).is_ok() {
        eprintln!("the directory takes a name under mode 555 here: case passed over");
        return;
    }
    let completes_polls = completes_polls(&case).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.accepted(id, until).await;
    while !matches!(laying(&case, id).await, Some((2, _))) {
        assert!(Instant::now() < until, "no second attempt in time");
        tokio::time::sleep(POLL).await;
    }
    let mut worker = case.worker.take().expect("the case's worker");
    worker.signal(Signal::STOP);
    while laying(&case, id).await == Some((2, false)) {
        assert!(
            Instant::now() < until,
            "the second attempt was not handed out"
        );
        tokio::time::sleep(POLL).await;
    }
    let held = laying(&case, id).await;
    mode(0o755).expect("open the owner's directory");
    worker.terminate();
    worker.signal(Signal::CONT);
    let ended = worker.wait(until).await;
    let reported = reported_laying(&case.history(id).await);
    let laid = instruction.is_file();

    assert_eq!(
        held,
        Some((2, true)),
        "the second attempt began ahead of the hold"
    );
    assert!(ended.success(), "the worker ended with {ended}");
    assert_eq!(
        reported,
        Some(2),
        "behind the stopped worker's end the engine had taken no report of the laying's handed \
         attempt; its namespace reports worker_poll_complete_on_shutdown: {completes_polls}"
    );
    assert!(
        laid,
        "the worker ended at status 0 over a laying's attempt that the engine had handed it, and \
         ran none of it; its namespace reports worker_poll_complete_on_shutdown: \
         {completes_polls}"
    );
    drop(worker);
    case.start_worker();
    assert!(case.answer(id, "ada", until).await.success());
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.result(id).outcome, Outcome::Completed);
    assert!(
        completes_polls,
        "the namespace does not report worker_poll_complete_on_shutdown: the stack's server \
         does not set frontend.enableCancelWorkerPollsOnShutdown"
    );
}

/// A worker whose look at its commands' program does not end, as at a mount that does not answer:
/// `strace` holds the look's call on `sh`, the program of both commands, for 30 seconds. The worker
/// writes the line of its start and none of the look, takes the laying of an update, and at a
/// SIGTERM writes its two last lines, all inside 20 seconds, a working value; its status, which
/// `strace` gives once it lets the held thread go, is 0.
/// Rejects a worker that waits for the look ahead of its line, its first poll or its stop.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_look_at_a_program_that_does_not_end_holds_neither_the_worker_nor_its_stop() {
    let id = "held-look";
    let mut case = Case::without_worker(Some(&request(id, 60, 120)), None).await;
    let path = std::env::var_os("PATH").expect("the case's PATH");
    let mut dirs = std::env::split_paths(&path);
    let sh = dirs.find_map(|dir| Some(dir.join("sh")).filter(|sh| sh.is_file()));
    let until = Instant::now() + Duration::from_secs(20);
    case.start_held("/^faccessat", &sh.expect("sh on the PATH"), "30s");
    let _request = case.request();
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    let mut recorder = case.worker.take().expect("the worker");
    let (worker, _) = super::power::worker(&recorder);
    let worker = Pid::from_raw(worker).expect("a pid");
    kill_process(worker, Signal::TERM).expect("signal the worker");
    // `strace` writes lines of its own there, as where `sh` is a link.
    let of_worker = |log: String| -> String {
        let lines = log.split_inclusive('\n');
        lines.filter(|line| !line.starts_with("strace: ")).collect()
    };
    let said = format!("{}{STOPS_IDLE}{HAS_ENDED}", serves(&case));
    while of_worker(case.log("worker")) != said {
        assert!(Instant::now() < until, "{}", case.log("worker"));
        tokio::time::sleep(POLL).await;
    }
    let ended = recorder.wait(until + Duration::from_secs(30)).await;
    assert_eq!(ended.code(), Some(0), "the worker ended with {ended}");
    assert_eq!(of_worker(case.log("worker")), said);
}

/// A made applier whose leader leaves a member in its group: the member records its start,
/// waits for the case's gate, ten seconds at most, and records that it went on; the leader
/// waits for the member's start, applies as the shipped applier does and exits at status 0.
const LEAVING_APPLIER: &str = "#!/bin/sh
echo \"$$ $(cut -d' ' -f22 /proc/$$/stat)\" > applier.pid
sh -c 'echo started >> member.log
i=0; while [ ! -e gate ] && [ $i -lt 200 ]; do sleep 0.05; i=$((i + 1)); done
echo went on >> member.log' &
until [ -s member.log ]; do sleep 0.05; done
exec sh apply.sh \"$1\" \"$2\"
";

/// A program of bash that ignores SIGCHLD and then runs its words, as a parent that ignores
/// SIGCHLD leaves it ignored to each command it starts. dash, the `sh` of Debian and Ubuntu, takes
/// the trap and leaves the signal as it was.
const IGNORING_CHILD: &str = "trap '' CHLD; exec \"$0\" \"$@\"";

/// The worker starts with SIGCHLD ignored, where the kernel reaps each child at its end with no
/// parent's wait, and its applier's leader exits at status 0 with a member of its group left.
/// The update completes on the leader's own end, and no process of the applier's group is left
/// behind the reply, so the member does not go on when the case opens its gate. Rejects a
/// worker that keeps the ignore: the runner's look at the leader then finds no child, every run
/// ends as an I/O error whatever its command did, and the member runs on with no limit. The
/// case first sees its shell leave SIGCHLD ignored to the command it runs.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_started_with_sigchld_ignored_reports_the_leaders_end_and_stops_its_group() {
    let shown = Command::new("bash")
        .args([
            "-c",
            IGNORING_CHILD,
            "grep",
            "^SigIgn:",
            "/proc/self/status",
        ])
        .output()
        .expect("read an ignoring shell's command's signals");
    let ignored = String::from_utf8_lossy(&shown.stdout);
    let ignored = u64::from_str_radix(ignored.trim_start_matches("SigIgn:").trim(), 16);
    // SIGCHLD is signal 17, the 17th bit of the mask.
    assert_eq!(
        ignored.map(|mask| mask >> 16 & 1),
        Ok(1),
        "the shell kept SIGCHLD"
    );
    let id = "ignored-child";
    let mut case = Case::without_worker(Some(&request(id, 20, 120)), Some(LEAVING_APPLIER)).await;
    let log = fs::File::create(case.path("worker.log")).expect("open the worker's log");
    let binary = env!("CARGO_BIN_EXE_factory-runtime");
    let apply = format!("sh {}", case.applier);
    let child = Command::new("bash")
        .args(["-c", IGNORING_CHILD, binary, "worker", "--apply", &apply])
        .args(["--verify", "sh verify.sh"])
        .current_dir(case.dir.path())
        .env("TEMPORAL_NAMESPACE", &case.namespace)
        .stdin(Stdio::null())
        .stdout(log.try_clone().expect("share the log"))
        .stderr(log)
        .spawn()
        .expect("start the worker");
    let name = "worker".to_owned();
    case.worker = Some(Process { name, child });
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.wait_for("assignments/ada/ignored-child.md", until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    let status = request.wait(until).await;
    let applier = fs::read_to_string(case.path("applier.pid")).expect("read the applier's record");
    let (leader, _) = recorded(&applier);
    let left = left_of(leader).await;
    // A member that runs on records here, behind the reply.
    case.dir.write("gate", "");
    while !members(leader).is_empty() {
        assert!(Instant::now() < until, "the applier's group did not end");
        tokio::time::sleep(POLL).await;
    }

    let result = case.result(id);
    assert!(
        status.success(),
        "request ended with {status}, and the result reads {:?}",
        result.outcome
    );
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    assert!(
        left.is_empty(),
        "behind the reply, the processes {left:?} of the applier's group run on"
    );
    let member = fs::read_to_string(case.path("member.log")).expect("read the member's runs");
    assert_eq!(member, "started\n", "the member went on behind the reply");
}
