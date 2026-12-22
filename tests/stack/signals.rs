//! Signals at the moments of one update: what a stop of the worker or of a command leaves. The
//! first increment's cases stop the worker by SIGTERM over an open application and while it
//! holds no task. They pass a worker that ends at SIGHUP as at a kill, a runner that leaves the
//! group of a command whose leader a signal ended, a worker that ends at status 0 over an
//! activity task or a workflow task the engine has handed it, and a worker that keeps an
//! inherited ignore of SIGCHLD. Each case holds the update at its moment by a made applier, by a
//! directory at the instruction's name and a hold of the worker, or by a hold of the idle worker
//! by SIGSTOP, so that the engine hands the owner's answer to its standing poll, sends its
//! signal, and reads what stands: the worker's end, the processes of the command's group, the
//! result, the target, the update's history, and the server's description of the update and of
//! its namespace.
//!
//! The made delays and bounds of these cases: the second of case 9's applier, in which SIGHUP
//! reaches the worker; the gates of the ended applier's first child and of the leaving applier's
//! member, which the cases open behind the reply and which open by themselves after ten
//! seconds; and the engine's retry interval of a second, inside which the case of the activity
//! task holds its worker.

use super::*;

use driver::{history, idle};
use temporalio_client::grpc::WorkflowService;
use temporalio_client::tonic;
use temporalio_common::protos::temporal::api::enums::v1::PendingActivityState;
use temporalio_common::protos::temporal::api::enums::v1::TimeoutType;
use temporalio_common::protos::temporal::api::workflowservice::v1::DescribeNamespaceRequest;

/// The ids of the processes of the process group `group` that run. One that has ended and
/// waits for its parent to read its status does not.
fn members(group: i32) -> Vec<String> {
    let of_group = |entry: fs::DirEntry| {
        let id = entry.file_name().into_string().ok()?;
        let stat = fs::read_to_string(entry.path().join("stat")).ok()?;
        // Behind the command's name in brackets: the state, the parent, the group.
        let mut fields = stat.rsplit_once(") ")?.1.split(' ');
        let (state, _parent, of) = (fields.next()?, fields.next()?, fields.next()?);
        (state != "Z" && of == group.to_string()).then_some(id)
    };
    let processes = fs::read_dir("/proc").expect("list the processes");
    processes
        .filter_map(|entry| of_group(entry.ok()?))
        .collect()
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
/// tool it runs. The child records its start; on the first run alone it waits for the case's gate,
/// ten seconds at most; and it applies as the shipped applier does.
const CHILD_APPLIER: &str = "#!/bin/sh
echo $$ > applier.pid
sh -c 'echo started >> applications.log
i=0; [ \"$(wc -l < applications.log)\" -gt 1 ] && i=200
while [ ! -e gate ] && [ $i -lt 200 ]; do sleep 0.05; i=$((i + 1)); done
exec sh apply.sh \"$1\" \"$2\"' child \"$1\" \"$2\"
echo \"the leader went on at status $?\" >> applications.log
";

/// SIGTERM reaches the applier's leader alone while its child works, as an operator's `kill` of
/// the applier or the kernel's choice of one process does. The application fails, the read
/// behind it finds the change absent, a second application applies it, and the update completes
/// with the change once; no process of the first applier's group is left behind the reply.
/// Rejects a runner that stops a command's group at its limit alone: the leader's end ends the
/// run and its timer, and the first child runs on with a worker above it and no limit, at its
/// gate behind the reply. The leader waits for its gated child, and the case sees the leader and
/// its child in the group just ahead of its signal to the leader's id: a scan that sees no
/// process fails the case.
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
    let leader: i32 = fs::read_to_string(case.path("applier.pid"))
        .expect("read the applier's id")
        .trim()
        .parse()
        .expect("an id");
    let held = members(leader);
    assert!(
        held.len() > 1 && held.contains(&leader.to_string()),
        "ahead of the signal the applier's group holds {held:?}, not its leader and the child"
    );
    let pid = Pid::from_raw(leader).expect("an id above 0");
    kill_process(pid, Signal::TERM).expect("signal the applier's leader");
    let status = request.wait(until).await;
    let left = members(leader);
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

/// The update's open laying of an instruction as the server describes it: its attempt, and
/// whether the engine has handed that attempt to a worker. `None` where no laying is open.
async fn laying(case: &Case, id: &str) -> Option<(i32, bool)> {
    let described = case
        .client
        .get_workflow_handle::<DashboardUpdate>(id)
        .describe(WorkflowDescribeOptions::default())
        .await
        .expect("describe the workflow");
    let assign = ActivityDefinition::name(&Activities::assign);
    let open = described.raw().pending_activities.iter().find(|open| {
        let kind = open.activity_type.as_ref();
        kind.is_some_and(|kind| kind.name == assign)
    })?;
    Some((open.attempt, open.state() == PendingActivityState::Started))
}

/// Whether the case's namespace reports `worker_poll_complete_on_shutdown`: the server's
/// dynamic configuration key `frontend.enableCancelWorkerPollsOnShutdown`, under which the
/// server ends a stopped worker's polls itself and the worker does not end them at its signal.
async fn completes_polls(case: &Case) -> bool {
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
/// of the owner's instruction fails its first attempt on a directory that stands at the
/// instruction's name, and the engine holds the second for its retry interval, a second; the
/// case holds the worker by SIGSTOP inside that second, waits until the engine has handed the
/// second attempt to the held worker's standing poll, takes the directory away, and sends
/// SIGTERM and then SIGCONT. The attempt reaches the worker ahead of the end of its polls, so
/// the worker runs it, lays the instruction, reports it and ends at status 0, and the owner's
/// answer completes the update on a second worker. Rejects a stack whose namespaces do not
/// report `worker_poll_complete_on_shutdown`: there the worker ends its polls at the signal, and
/// where the handed attempt has not reached it by then, it ends at status 0 over an attempt that
/// it neither ran nor gave back, which the engine holds as started for its 60 seconds, whatever
/// worker waits.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_stopped_with_an_activity_task_in_its_hands_runs_and_reports_it() {
    let id = "activity-in-hand";
    let mut case = Case::new(Some(&request(id, 20, 40)), None).await;
    let instruction = case.path("assignments/ada/activity-in-hand.md");
    fs::create_dir_all(&instruction).expect("lay a directory at the instruction's name");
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
    fs::remove_dir(&instruction).expect("take the directory from the instruction's name");
    worker.terminate();
    worker.signal(Signal::CONT);
    let ended = worker.wait(until).await;
    let laid = instruction.is_file();

    assert_eq!(
        held,
        Some((2, true)),
        "the second attempt began ahead of the hold"
    );
    assert!(ended.success(), "the worker ended with {ended}");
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

/// A made applier whose leader leaves a member in its group: the member records its start,
/// waits for the case's gate, ten seconds at most, and records that it went on; the leader
/// waits for the member's start, applies as the shipped applier does and exits at status 0.
const LEAVING_APPLIER: &str = "#!/bin/sh
echo $$ > applier.pid
sh -c 'echo started >> member.log
i=0; while [ ! -e gate ] && [ $i -lt 200 ]; do sleep 0.05; i=$((i + 1)); done
echo went on >> member.log' &
until [ -e member.log ]; do sleep 0.05; done
exec sh apply.sh \"$1\" \"$2\"
";

/// A shell's program that ignores SIGCHLD and then runs its words, as a parent that ignores
/// SIGCHLD leaves it ignored to each command it starts.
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
    let shown = Command::new("sh")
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
    let child = Command::new("sh")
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
    let leader: i32 = fs::read_to_string(case.path("applier.pid"))
        .expect("read the applier's id")
        .trim()
        .parse()
        .expect("an id");
    let left = members(leader);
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

/// How many workflow tasks of `events` timed out in a worker's hands: started and neither
/// completed nor failed by the task's timeout. A task that waited out the bound of a worker's own
/// queue unstarted times out by another type and is not counted.
fn timed_out_in_hand(events: &[HistoryEvent]) -> usize {
    let in_hand = |event: &&HistoryEvent| match &event.attributes {
        Some(Attributes::WorkflowTaskTimedOutEventAttributes(timed_out)) => {
            timed_out.timeout_type() == TimeoutType::StartToClose
        }
        _ => false,
    };
    events.iter().filter(in_hand).count()
}

/// Stops the worker over the owner's answer: holds the worker by SIGSTOP once it holds no task,
/// sends the owner's answer, waits until the history shows the answer's task as started, which
/// the engine handed to the held worker's standing poll, sends SIGTERM and then SIGCONT, waits
/// for the worker's end and starts a second worker. Returns how the first worker ended, and how
/// many tasks the history showed timed out in a worker's hands ahead of the hold and at its
/// SIGTERM: the two differ where the answer's task timed out in the held worker's hands ahead of
/// the stop.
async fn stop_over_the_answers_task(
    case: &mut Case,
    id: &str,
    until: Instant,
) -> (ExitStatus, usize, usize) {
    idle(case, id, until).await;
    let before = timed_out_in_hand(&history(case, id).await);
    let mut worker = case.worker.take().expect("the case's worker");
    worker.signal(Signal::STOP);
    assert!(case.answer(id, "ada", until).await.success());
    let at_stop = loop {
        let events = history(case, id).await;
        // The task timed out in the held worker's hands, at its start-to-close timeout, also
        // shows that the worker had started it.
        let timed_out = timed_out_in_hand(&events);
        let last = events.last().map(HistoryEvent::event_type);
        if last == Some(EventType::WorkflowTaskStarted) || timed_out > before {
            break timed_out;
        }
        assert!(Instant::now() < until, "the answer's task did not start");
        tokio::time::sleep(POLL).await;
    };
    worker.signal(Signal::TERM);
    worker.signal(Signal::CONT);
    let ended = worker.wait(until).await;
    drop(worker);
    case.start_worker();
    (ended, before, at_stop)
}

/// SIGTERM reaches the worker while a workflow task is in its hands, held there by
/// [`stop_over_the_answers_task`]. The worker ends at status 0, a second worker starts, and the
/// update completes with no workflow task run to its timeout: the stopped worker completed its
/// task, or gave it back. Rejects a worker that ends at status 0 over a task it took and
/// neither completed nor failed, which leaves the update standing until the engine's timeout
/// of that task, the update's 2 seconds, whatever worker waits.
///
/// The worker does that today. Issue #87, which held the worker's stop, closed with the task in
/// hand left to its timeout, and issue #145 holds giving it back: the case stands registered
/// as that known failure and expects its message, so the gate, which runs every case marked
/// ignored, passes while it fails, and its output shows the expected panic with the case's logs;
/// the change that makes a stopped worker give a task in hand back removes the mark.
///
/// The case rests on a race inside the SDK's shutdown, between the held poll's response and the
/// stop, which no wait of the case can order, since it runs inside the worker behind SIGCONT: the
/// worker drops the task as the usual outcome of that race, and a run that does not panic can be
/// the worker winning it, which is read against the worker and the SDK before the mark goes.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts; fails until issue 145 gives a task in hand back"]
#[should_panic(expected = "the worker ended at status 0 over a workflow task it had taken")]
async fn a_worker_stopped_with_a_workflow_task_in_its_hands_gives_the_task_back() {
    let id = "task-in-hand";
    let mut case = Case::new(Some(&request(id, 20, 120)), None).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    let (ended, before, at_stop) = stop_over_the_answers_task(&mut case, id, until).await;
    let status = request.wait(until).await;

    assert_eq!(
        at_stop, before,
        "the answer's task timed out in the held worker's hands ahead of the stop"
    );
    assert!(ended.success(), "the worker ended with {ended}");
    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.result(id).outcome, Outcome::Completed);
    let timed_out = timed_out_in_hand(&history(&case, id).await) - at_stop;
    assert_eq!(
        timed_out, 0,
        "the worker ended at status 0 over a workflow task it had taken, and the update stood \
         until the engine's timeout of that task"
    );
}

/// The same stop where the duty's deadline falls inside the wait it leaves: the owner answers
/// in the first seconds of a duty of eight, and the answer's task is in the stopped worker's
/// hands. The answer reached the engine inside the duty and a worker stands ready behind the
/// stop, so the update completes in the owner's name. Rejects a stop that leaves the answer
/// unread until a task timeout that outlasts the duty, as the engine's default of ten seconds
/// does; the update's start keeps it inside, by `TASK_TIMEOUT`: the task that reads the answer
/// then stands behind the duty's deadline, the answer counts for nothing, the duty goes to the
/// successor, and the update fails at its assignment.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_answer_inside_the_duty_counts_across_a_stop_of_the_worker() {
    let id = "answer-across-stop";
    let mut case = Case::new(Some(&request(id, 8, 30)), None).await;
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    let (ended, ..) = stop_over_the_answers_task(&mut case, id, until).await;
    // The task dropped at the stop is given out again 2 seconds behind its start, and the second
    // worker takes it up a poll behind that, ahead of the duty's deadline.
    assert!(
        started.elapsed() + Duration::from_secs(3) < duty,
        "the stop came too late in the duty for the task given out again to be read inside it"
    );
    let status = request.wait(until + duty).await;

    assert!(ended.success(), "the worker ended with {ended}");
    let result = case.result(id);
    assert_eq!(
        (result.outcome, result.answered_by.as_deref()),
        (Outcome::Completed, Some("ada")),
        "the owner's answer, sent inside the duty, did not count; request ended with {status}"
    );
    assert!(status.success(), "request ended with {status}");
}

/// The worker is killed while it holds no task, and the owner answers in the first seconds of a
/// duty of eight: the engine puts the answer's task on the killed worker's own queue, gives it to
/// the task queue the worker's own wait behind its scheduling, and a second worker takes it up
/// inside the duty, so the update completes in the owner's name. Rejects a worker that leaves the
/// SDK's wait of 10 seconds on its own queue: the task then stands behind the duty's deadline, the
/// answer counts for nothing, the duty goes to the successor, and the update fails at its
/// assignment.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_answer_inside_the_duty_counts_across_a_kill_of_the_idle_worker() {
    let id = "answer-across-kill";
    let mut case = Case::new(Some(&request(id, 8, 30)), None).await;
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    idle(&case, id, until).await;
    drop(case.worker.take().expect("the case's worker"));
    assert!(case.answer(id, "ada", until).await.success());
    case.start_worker();
    // The task waits 1 second on the killed worker's own queue, and the second worker takes it up
    // a poll behind that, ahead of the duty's deadline.
    assert!(
        started.elapsed() + Duration::from_secs(3) < duty,
        "the kill came too late in the duty for the task to be read inside it"
    );
    let status = request.wait(until + duty).await;

    let result = case.result(id);
    assert_eq!(
        (result.outcome, result.answered_by.as_deref()),
        (Outcome::Completed, Some("ada")),
        "the owner's answer, sent inside the duty, did not count; request ended with {status}"
    );
    assert!(status.success(), "request ended with {status}");
    let unstarted = |event: &HistoryEvent| match &event.attributes {
        Some(Attributes::WorkflowTaskTimedOutEventAttributes(timed_out)) => {
            timed_out.timeout_type() == TimeoutType::ScheduleToStart
        }
        _ => false,
    };
    let events = history(&case, id).await;
    assert!(
        events.iter().any(unstarted),
        "the answer's task did not wait on the killed worker's own queue"
    );
}
