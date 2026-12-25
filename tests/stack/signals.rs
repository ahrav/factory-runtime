//! Signals at the moments of one update: what a stop of the worker or of a command leaves. The
//! first increment's cases stop the worker by SIGTERM over an open application and while it
//! holds no task. They pass a worker that ends at SIGHUP as at a kill, a runner that leaves the
//! group of a command whose leader a signal ended, a worker that ends at status 0 over an
//! activity task the engine has handed it, one that loses or applies twice an update whose
//! workflow task the engine handed it at its stop, and a worker that keeps an inherited ignore of
//! SIGCHLD. Each case holds the update at its moment by a made applier, or by the owner's
//! directory of instructions closed to names and a hold of the worker, sends its signal, and
//! reads what stands: the
//! worker's end, the processes of the command's group, the result, the target, the update's
//! history, and the server's
//! description of the update and of its namespace.
//!
//! The made delays and bounds of these cases: the gate of case 9's applier, which the case opens
//! once it has read the worker's line at the signal; the gates of the install and of the read of
//! the case of a stop over each, which it opens so as well; the turn of the owner's layings in
//! the case of a stop over an open laying, which it drops two seconds behind the worker's line at
//! the signal; the gates of the ended applier's
//! first child
//! and of the leaving applier's
//! member, which the cases open behind the reply; each gate opens by itself after ten
//! seconds; the two seconds in which a killed process of a group may still end behind the reply;
//! and the engine's retry interval of a second, inside which the case of the activity
//! task holds its worker; and, behind a workflow task lost at a stop, the server's 10 seconds of
//! that task's timeout and 5 more, inside which the update's next task starts.

use super::effect::entries;
use super::record::read_out;
use super::*;

use driver::at_rest;
use temporalio_client::grpc::WorkflowService;
use temporalio_client::tonic;
use temporalio_common::protos::temporal::api::enums::v1::PendingActivityState;
use temporalio_common::protos::temporal::api::enums::v1::TimeoutType;
use temporalio_common::protos::temporal::api::workflowservice::v1::DescribeNamespaceRequest;
use transfer::time_of;

/// Each process that runs, as its id and its process group. One that has ended and waits for
/// its parent to read its status does not. A record that cannot be read for a process that
/// stands, or that names no group, fails the case, so no scan that missed a process reads as an
/// empty group.
pub(super) fn running() -> Vec<(String, String)> {
    let grouped = |entry: std::io::Result<fs::DirEntry>| {
        let name = entry.expect("an entry of /proc").file_name();
        let id = name.into_string().ok()?;
        let stat = stat_of(id.parse::<u32>().is_ok().then_some(&id)?)?;
        // The state, the parent, the group.
        let mut fields = stat.split(' ');
        let runs = fields.next() != Some("Z");
        runs.then(|| (id, fields.nth(1).expect("a process group").to_owned()))
    };
    let processes = fs::read_dir("/proc").expect("list the processes");
    processes.filter_map(grouped).collect()
}

/// The ids of the processes of the process group `group` that run.
fn members(group: Pid) -> Vec<String> {
    let group = group.as_raw_nonzero().to_string();
    let of_group = running().into_iter().filter(|run| run.1 == group);
    of_group.map(|run| run.0).collect()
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
    case.start_held("/^faccessat", Some(&sh.expect("sh on the PATH")), "30s");
    let _request = case.request();
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    let mut recorder = case.worker.take().expect("the worker");
    let (worker, _) = super::power::worker(&recorder);
    let worker = Pid::from_raw(worker).expect("a pid");
    kill_process(worker, Signal::TERM).expect("signal the worker");
    let said = format!("{}{STOPS_IDLE}{HAS_ENDED}", serves(&case));
    while of_worker(case.log("worker")) != said {
        assert!(Instant::now() < until, "{}", case.log("worker"));
        tokio::time::sleep(POLL).await;
    }
    let ended = recorder.wait(until + Duration::from_secs(30)).await;
    assert_eq!(ended.code(), Some(0), "the worker ended with {ended}");
    assert_eq!(of_worker(case.log("worker")), said);
}

/// The lines of a worker in the log of one that ran under `strace`, which writes lines of its own
/// there, as where `sh` is a link.
fn of_worker(log: String) -> String {
    let lines = log.split_inclusive('\n');
    lines.filter(|line| !line.starts_with("strace: ")).collect()
}

/// How long the cases below give a stopped worker to end, a working value: a poll that the server
/// did not end at the stop stands for up to a minute (README, "Operating a worker", item 7), and
/// a minute more.
const STOPPED: Duration = Duration::from_secs(120);

/// A worker whose last line reaches its log late: `strace` holds back for half a second the third
/// write to that log of the thread that writes the lines, the last line's, behind the start's and
/// the stop's, inside the one second for which the worker's end waits for its last line. Stopped
/// by SIGTERM with no update open, the worker ends at status 0, which `strace` gives, and its log
/// holds its three lines. Rejects a worker that ends with no wait for its last line, whose write
/// the end of the process cuts off.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_whose_last_line_is_written_late_ends_behind_it() {
    let mut case = Case::without_worker(Some(&request("late-line", 60, 120)), None).await;
    let until = Instant::now() + STOPPED;
    case.start_held_at("write", Some(&case.path("worker.log")), "500ms", 3);
    while of_worker(case.log("worker")) != serves(&case) {
        assert!(Instant::now() < until, "{}", case.log("worker"));
        tokio::time::sleep(POLL).await;
    }
    let mut recorder = case.worker.take().expect("the worker");
    let (worker, _) = super::power::worker(&recorder);
    let worker = Pid::from_raw(worker).expect("a pid");
    kill_process(worker, Signal::TERM).expect("signal the worker");
    let ended = recorder.wait(until).await;
    assert_eq!(ended.code(), Some(0), "the worker ended with {ended}");
    let said = format!("{}{STOPS_IDLE}{HAS_ENDED}", serves(&case));
    assert_eq!(of_worker(case.log("worker")), said);
}

/// A made applier whose install, an instruction that states no change, records its start and
/// waits for the case's gate `gate-install`, ten seconds at most; an application waits for none.
/// Each then goes on as the shipped applier does.
const GATED_INSTALL: &str = "#!/bin/sh
if ! grep -q '^- change: ' \"$1\"; then
    echo started >> installs.log
    i=0; while [ ! -e gate-install ] && [ $i -lt 200 ]; do sleep 0.05; i=$((i + 1)); done
fi
exec sh apply.sh \"$1\" \"$2\"
";

/// A made verifier: it records its start, waits for the case's gate `gate-read`, ten seconds at
/// most, and then reads as the shipped verifier does, which the case keeps beside it.
const GATED_VERIFIER: &str = "#!/bin/sh
echo started >> reads.log
i=0; while [ ! -e gate-read ] && [ $i -lt 200 ]; do sleep 0.05; i=$((i + 1)); done
exec sh shipped-verify.sh \"$1\" \"$2\"
";

/// Stops the case's worker by SIGTERM once the command that records its start in `begun` runs.
/// While that command waits at `gate`, the worker's log holds `said`, the lines of the workers
/// ahead of it, then the line of its start and the stop's form over a running command, and the
/// worker has not ended; behind the gate's opening it ends at status 0 with its last line. It
/// returns the log.
async fn stopped_over(
    case: &mut Case,
    begun: &str,
    gate: &str,
    said: String,
    until: Instant,
) -> String {
    case.wait_for(begun, until).await;
    let mut worker = case.worker.take().expect("the case's worker");
    worker.terminate();
    let said = format!("{said}{}{STOPS}", serves(case));
    let lines = said.matches('\n').count();
    assert_eq!(case.worker_log(lines, until).await, said, "over {begun}");
    let ended = worker.child.try_wait().expect("look at the worker");
    assert!(ended.is_none(), "the worker ended ahead of its command");
    case.dir.write(gate, "");
    let ended = worker.wait(until).await;
    assert_eq!(ended.code(), Some(0), "the worker ended with {ended}");
    let said = said + HAS_ENDED;
    assert_eq!(case.log("worker"), said);
    said
}

/// A stop of the worker over an open install, and a stop of the next worker over an open read: a
/// transfer's install waits at its gate while SIGTERM reaches the first worker, and the read
/// behind the new holder's application waits at its gate while SIGTERM reaches the second. Each
/// worker says at the signal, ahead of the gate's opening, that it waits for the commands it runs,
/// ends at status 0 behind its command and leaves three lines, by hand from the contract's part 6;
/// a third worker completes the update. Rejects a count that an install or a read holds no part
/// of, under which the worker says over either that it runs no command now.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_stop_over_an_open_install_and_one_over_an_open_read_each_say_that_the_worker_waits() {
    let id = "stopped-over-each";
    let mut case = Case::without_worker(Some(&request(id, 300, 600)), Some(GATED_INSTALL)).await;
    fs::rename(case.path("verify.sh"), case.path("shipped-verify.sh")).expect("keep the verifier");
    case.dir.write("verify.sh", GATED_VERIFIER);
    case.start_worker();
    let (mut request, ..) = case.request();
    let until = Instant::now() + 2 * STOPPED;
    case.instruction(id, "ada", until).await;
    let moved = case.transfer(id, "kai", 1).wait(until).await;
    assert!(moved.success(), "the transfer ended with {moved}");
    let said = stopped_over(
        &mut case,
        "installs.log",
        "gate-install",
        String::new(),
        until,
    )
    .await;

    case.start_worker();
    case.instruction(id, "kai", until).await;
    case.answer_as(id, "kai", 2, until).await;
    stopped_over(&mut case, "reads.log", "gate-read", said, until).await;

    case.start_worker();
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("kai"));
}

/// A worker that carried an update with a transfer to its end, so that an install, an application
/// and a read of its own have completed, which the record shows, is stopped by SIGTERM: it says
/// that it runs no command now, ends at status 0 and leaves three lines, by hand from the
/// contract's part 6. Rejects a count that a command which has ended still holds a part of, under
/// which the worker says at its stop that it waits for the commands it runs.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_whose_install_application_and_read_have_ended_runs_no_command_at_its_stop() {
    let id = "ended-commands";
    let mut case = Case::new(Some(&request(id, 60, 120)), None).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    case.instruction(id, "ada", until).await;
    let moved = case.transfer(id, "kai", 1).wait(until).await;
    assert!(moved.success(), "the transfer ended with {moved}");
    case.instruction(id, "kai", until).await;
    case.answer_as(id, "kai", 2, until).await;
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let ran = entries(&closed);
    for kind in ["install", "apply", "verify"] {
        let completed = ran.iter().any(|e| e[0] == kind && e[1] == "completed");
        assert!(completed, "no {kind} of the worker completed: {ran:?}");
    }
    let mut worker = case.worker.take().expect("the case's worker");
    worker.terminate();
    let ended = worker.wait(Instant::now() + STOPPED).await;
    assert_eq!(ended.code(), Some(0), "the worker ended with {ended}");
    let said = format!("{}{STOPS_IDLE}{HAS_ENDED}", serves(&case));
    assert_eq!(case.log("worker"), said);
}

/// A stop of the worker over an open laying: the laying of the owner's instruction waits for the
/// turn of the owner's directory, which the case holds, while SIGTERM reaches the worker. No
/// install, application or read is open, so the worker says that it runs no command now, the
/// stop's form at a count of 0, which says nothing of the laying (part 6 of the contract). Two
/// seconds behind that line, a made delay, the worker has not ended; behind the turn's drop it
/// ends at status 0 with its last line, and the instruction stands: it waited for the laying.
/// Rejects a count that a laying holds a part of, under which the worker says that it waits for
/// the commands it runs, and a worker that ends over its open laying, which lays no instruction.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_stop_over_an_open_laying_says_that_no_command_runs_and_waits_for_the_laying() {
    let id = "stopped-over-laying";
    let mut case = Case::new(Some(&request(id, 60, 120)), None).await;
    let turn = super::failed_room::turn(&case, "ada");
    let _request = case.request();
    let until = Instant::now() + STOPPED;
    case.accepted(id, until).await;
    while laying(&case, id).await != Some((1, true)) {
        assert!(Instant::now() < until, "no open laying in time");
        tokio::time::sleep(POLL).await;
    }
    let mut worker = case.worker.take().expect("the case's worker");
    worker.terminate();
    let said = format!("{}{STOPS_IDLE}", serves(&case));
    assert_eq!(case.worker_log(2, until).await, said);
    tokio::time::sleep(Duration::from_secs(2)).await;
    let ended = worker.child.try_wait().expect("look at the worker");
    assert!(ended.is_none(), "the worker ended over its open laying");
    drop(turn);
    let ended = worker.wait(until).await;
    assert_eq!(ended.code(), Some(0), "the worker ended with {ended}");
    let laid = case.path(&format!("assignments/ada/{id}.md")).is_file();
    assert!(laid, "the worker ended over a laying that it did not end");
    assert_eq!(case.log("worker"), said + HAS_ENDED);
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

/// The server's default timeout of a workflow task from its start, which the runtime does not
/// set, and how long behind that timeout the update's next task may start: the engine's timer
/// and a poll of the worker that waits, a working value.
const TASK_TIMEOUT: Duration = Duration::from_secs(10);
const TASK_LATE: Duration = Duration::from_secs(5);

/// The workflow tasks of `events` that timed out in a worker's hands, started and neither
/// completed nor failed by the task's timeout: the start of each, and the start of the next
/// task behind its timeout where one started.
fn lost_in_hand(events: &[HistoryEvent]) -> Vec<(SystemTime, Option<SystemTime>)> {
    let started = |event: &&HistoryEvent| event.event_type() == EventType::WorkflowTaskStarted;
    let lost = |(at, event): (usize, &HistoryEvent)| match &event.attributes {
        Some(Attributes::WorkflowTaskTimedOutEventAttributes(timed_out))
            if timed_out.timeout_type() == TimeoutType::StartToClose =>
        {
            let start = |of: &&HistoryEvent| of.event_id == timed_out.started_event_id;
            let taken = events.iter().find(start).expect("the lost task's start");
            let next = events[at..].iter().find(started);
            Some((time_of(taken), next.map(time_of)))
        }
        _ => None,
    };
    events.iter().enumerate().filter_map(lost).collect()
}

/// Stops the worker in the moment in which the engine hands it the task of the owner's answer:
/// holds the worker by SIGSTOP once it holds no task, sends the owner's answer by the library's
/// one answer, which waits for no task, waits until the
/// history ends on that task's start, which the engine handed to a standing poll of the held
/// worker, sends SIGTERM and then SIGCONT, waits for the worker's end and starts a second
/// worker. Returns how the first worker ended.
async fn stop_as_the_answers_task_is_handed_out(
    case: &mut Case,
    id: &str,
    until: Instant,
) -> ExitStatus {
    case.accepted(id, until).await;
    at_rest(case, id, until).await;
    let mut worker = case.worker.take().expect("the case's worker");
    worker.signal(Signal::STOP);
    case.send_answer(id, "ada", None).await;
    while case.history(id).await.last().map(HistoryEvent::event_type)
        != Some(EventType::WorkflowTaskStarted)
    {
        assert!(Instant::now() < until, "the answer's task did not start");
        tokio::time::sleep(POLL).await;
    }
    worker.terminate();
    worker.signal(Signal::CONT);
    let ended = worker.wait(until).await;
    drop(worker);
    case.start_worker();
    ended
}

/// SIGTERM reaches the worker in the moment in which the engine hands it a workflow task, the
/// task of the owner's answer, by [`stop_as_the_answers_task_is_handed_out`]. The worker ends at
/// status 0, and a second worker waits. The case holds two courses and prints which it took,
/// since the moment rests on a race inside the SDK's shutdown, between the held poll's response
/// and the stop, which no wait of the case can order: it is met in most runs and not in each.
/// Where the stopped worker neither ran the task nor gave it back, the limit that the README's
/// "The worker and its stop" states (issue 145), the history holds that one task timed out in
/// its hands, and the update stands from that task's start for the engine's timeout of it, the
/// server's default of 10 seconds, and goes on inside 5 seconds more: its next task starts on
/// the second worker. Where the worker took the task in and ran it ahead of its end, no task
/// times out. In both courses the owner's answer, sent inside a duty of 60 seconds, counts:
/// `request` ends at status 0 with the one result, `completed` in the owner's name, and the
/// target holds the change's line once, under an applier that appends with no look. Rejects a
/// worker that loses the update at such a stop, one whose lost task's work runs twice, which
/// appends the line twice, one that ends at another status than 0, and an update that stands
/// another time than the server's timeout behind a lost task, as under a timeout of the
/// runtime's own, which the case's bound would then name.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_workflow_task_lost_at_a_stop_holds_the_update_for_its_timeout_and_no_longer() {
    let id = "task-lost-at-stop";
    let applier = super::transfer::BLIND_APPLIER;
    let mut case = Case::new(Some(&request(id, 60, 120)), Some(applier)).await;
    // The applier's gate stands open from the start, so it appends at once.
    case.dir.write("second", "");
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    let ended = stop_as_the_answers_task_is_handed_out(&mut case, id, until).await;
    let status = request.wait(until).await;

    assert!(ended.success(), "the worker ended with {ended}");
    assert!(status.success(), "request ended with {status}");
    let result = case.result(id);
    let ended = (result.outcome, result.answered_by.as_deref());
    assert_eq!(ended, (Outcome::Completed, Some("ada")));
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    match lost_in_hand(&case.history(id).await).as_slice() {
        [] => println!("{id}: the stopped worker ran the answer's task ahead of its end"),
        [(taken, next)] => {
            let next = next.expect("a task behind the lost one");
            let stood = next.duration_since(*taken).expect("the next task's start");
            assert!(
                TASK_TIMEOUT <= stood && stood < TASK_TIMEOUT + TASK_LATE,
                "the update stood {stood:?} from the start of the task lost at the stop"
            );
            println!("{id}: the stopped worker lost the answer's task; the update stood {stood:?}");
        }
        lost => panic!("more than one task timed out in a worker's hands: {lost:?}"),
    }
}
