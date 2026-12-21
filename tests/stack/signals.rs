//! Signals at the moments of one update: what a stop of the worker or of a command leaves. The
//! first increment's cases stop the worker by SIGTERM over an open application and while it
//! holds no task. They pass a worker that ends at SIGHUP as at a kill, a runner that leaves the
//! group of a command whose leader a signal ended, and a worker that ends at status 0 over an
//! activity task the engine has handed it. Each case holds the update at its moment by a made
//! applier, or by a made verifier and a hold of the worker, sends its signal, and reads what
//! stands: the worker's end, the processes of the command's group, the result, the target and
//! the update's history.

use super::*;

use temporalio_client::grpc::WorkflowService;
use temporalio_client::tonic;
use temporalio_common::protos::temporal::api::enums::v1::PendingActivityState;
use temporalio_common::protos::temporal::api::workflowservice::v1::DescribeNamespaceRequest;

/// Sends `signal` to `process`.
fn send(process: &Process, signal: Signal) {
    kill_process(Pid::from_child(&process.child), signal)
        .unwrap_or_else(|e| panic!("signal {}: {e}", process.name));
}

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
/// service manager's reload. The update completes on the one application, as it does behind
/// SIGTERM in case 9: a worker that takes the signal as a stop ends at status 0 behind the
/// application and a second worker carries the update on, and a worker that ignores the signal
/// carries it on itself. Rejects a worker that ends at the signal: the applier, left running
/// with no worker above it, changes the target, the application's one attempt runs to its
/// timeout with nobody to report it, and the update fails at `application` behind the changed
/// target.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_hangup_over_an_open_application_loses_no_outcome() {
    let id = "hangup-worker";
    let mut case = Case::new(Some(&request(id, 20, 120)), Some(SLOW_APPLIER)).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.wait_for("assignments/ada/hangup-worker.md", until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    case.wait_for("applications.log", until).await;
    assert_eq!(
        case.dashboard(),
        DASHBOARD,
        "the application ended ahead of the signal"
    );
    let mut worker = case.worker.take().expect("the case's worker");
    send(&worker, Signal::HUP);
    // The applier takes its second and changes the target, with or without a worker above it.
    while case.dashboard() == DASHBOARD {
        assert!(Instant::now() < until, "the applier did not apply in time");
        tokio::time::sleep(POLL).await;
    }
    // A worker that took the signal as a stop ends once it has reported the application; one
    // that runs five seconds behind the application ignored the signal and carries on.
    let settled = Instant::now() + Duration::from_secs(5);
    let mut ended = None;
    while ended.is_none() && Instant::now() < settled {
        ended = worker.child.try_wait().expect("look at the worker");
        tokio::time::sleep(POLL).await;
    }
    match ended {
        Some(_) => drop(worker),
        None => case.worker = Some(worker),
    }
    if ended.is_some() {
        case.start_worker();
    }
    let status = request.wait(until).await;

    let result = case.result(id);
    let how = ended.map_or("the worker ran on".to_owned(), |ended| {
        format!("the worker ended with {ended}")
    });
    assert!(
        ended.is_none_or(|ended| ended.success()) && result.outcome == Outcome::Completed,
        "{how} at SIGHUP over an open application; request ended with {status}, and the result \
         reads {:?} beside a target that holds the request's line",
        result.outcome
    );
    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let started_runs =
        fs::read_to_string(case.path("applications.log")).expect("read the applier's runs");
    assert_eq!(
        started_runs, "started\n",
        "the applier started more than once"
    );
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Completed);
}

/// A made applier whose leader is a shell that waits for its child, as a script waits for the
/// tool it runs. The child records its start, takes two seconds and applies as the shipped
/// applier does.
const CHILD_APPLIER: &str = "#!/bin/sh
echo $$ > applier.pid
sh -c 'echo started >> applications.log; sleep 2; exec sh apply.sh \"$1\" \"$2\"' child \"$1\" \"$2\"
echo \"the leader went on at status $?\" >> applications.log
";

/// SIGTERM reaches the applier's leader alone while its child works, as an operator's `kill` of
/// the applier or the kernel's choice of one process does. The application fails, the update
/// replies `failed` at `application`, and no process of the applier's group is left behind the
/// reply, so the target stays as it was. Rejects a runner that stops a command's group at its
/// limit alone: the leader's end ends the run and its timer, the child runs on with a worker
/// above it and no limit, and it changes the target behind a reply that reads `failed`.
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
    let pid = Pid::from_raw(leader).expect("an id above 0");
    kill_process(pid, Signal::TERM).expect("signal the applier's leader");
    let status = request.wait(until).await;
    let left = members(leader);
    while !members(leader).is_empty() {
        assert!(Instant::now() < until, "the applier's group did not end");
        tokio::time::sleep(POLL).await;
    }

    assert!(!status.success(), "request ended with {status}");
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Failed(Stage::Application));
    let runs = fs::read_to_string(case.path("applications.log")).expect("read the applier's runs");
    assert_eq!(runs, "started\n", "the leader ran on behind its signal");
    assert!(
        left.is_empty(),
        "behind the reply, the processes {left:?} of the ended applier's group run on"
    );
    assert_eq!(
        case.dashboard(),
        DASHBOARD,
        "the target changed behind a reply that reads failed at application"
    );
}

/// A made verifier: it records each run, fails its first run with no evidence, and verifies as
/// the shipped verifier does from its second run on.
const RETRIED_VERIFIER: &str = "#!/bin/sh
echo started >> verifications.log
[ \"$(wc -l < verifications.log)\" -gt 1 ] || exit 1
exec sh shipped-verify.sh \"$1\" \"$2\"
";

/// The update's open verification as the server describes it: its attempt, and whether the
/// engine has handed that attempt to a worker. `None` where no verification is open.
async fn verification(case: &Case, id: &str) -> Option<(i32, bool)> {
    let described = case
        .client
        .get_workflow_handle::<DashboardUpdate>(id)
        .describe(WorkflowDescribeOptions::default())
        .await
        .expect("describe the workflow");
    let verify = ActivityDefinition::name(&Activities::verify);
    let open = described.raw().pending_activities.iter().find(|open| {
        let kind = open.activity_type.as_ref();
        kind.is_some_and(|kind| kind.name == verify)
    })?;
    Some((open.attempt, open.state() == PendingActivityState::Started))
}

/// Whether the case's namespace reports `worker_poll_complete_on_shutdown`: the server's
/// dynamic configuration key `frontend.enableCancelWorkerPollsOnShutdown`, by which the server
/// ends a stopped worker's polls itself and the worker waits for each of them.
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

/// SIGTERM reaches the worker while an activity task is in its hands and not begun. The
/// verification's first attempt fails, and the engine holds the second for its retry interval,
/// a second; the case holds the worker by SIGSTOP inside that second, waits until the engine
/// has handed the second attempt to the held worker's standing poll, and sends SIGTERM and then
/// SIGCONT. The worker runs the attempt, reports it and ends at status 0, and the update
/// completes on a second worker with the verifier run twice in all. Rejects a stack whose
/// namespaces do not report `worker_poll_complete_on_shutdown`: there the worker ends its polls
/// at the signal, and where the handed attempt has not reached it by then, it ends at status 0
/// over an attempt that it neither ran nor gave back, which the engine holds as started for its
/// 60 seconds, whatever worker waits.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_stopped_with_an_activity_task_in_its_hands_runs_and_reports_it() {
    let id = "activity-in-hand";
    let mut case = Case::new(Some(&request(id, 20, 40)), None).await;
    fs::rename(case.path("verify.sh"), case.path("shipped-verify.sh")).expect("keep the verifier");
    case.dir.write("verify.sh", RETRIED_VERIFIER);
    let runs = |case: &Case| {
        let log = fs::read_to_string(case.path("verifications.log")).unwrap_or_default();
        log.lines().count()
    };
    let completes_polls = completes_polls(&case).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.wait_for("assignments/ada/activity-in-hand.md", until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    while !matches!(verification(&case, id).await, Some((2, _))) {
        assert!(
            runs(&case) < 2,
            "the second attempt began ahead of the hold"
        );
        assert!(Instant::now() < until, "no second attempt in time");
        tokio::time::sleep(POLL).await;
    }
    let mut worker = case.worker.take().expect("the case's worker");
    send(&worker, Signal::STOP);
    while verification(&case, id).await == Some((2, false)) {
        assert!(
            Instant::now() < until,
            "the second attempt was not handed out"
        );
        tokio::time::sleep(POLL).await;
    }
    let begun = runs(&case);
    send(&worker, Signal::TERM);
    send(&worker, Signal::CONT);
    let ended = worker.wait(until).await;
    let ran = runs(&case);

    assert_eq!(begun, 1, "the second attempt began ahead of the hold");
    assert!(ended.success(), "the worker ended with {ended}");
    assert_eq!(
        ran, 2,
        "the worker ended at status 0 over a verification's attempt that the engine had handed \
         it, and ran none of it; its namespace reports worker_poll_complete_on_shutdown: \
         {completes_polls}"
    );
    drop(worker);
    case.start_worker();
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.result(id).outcome, Outcome::Completed);
    assert_eq!(runs(&case), 2, "the verification ran again");
    assert!(
        completes_polls,
        "the namespace does not report worker_poll_complete_on_shutdown: the stack's server \
         does not set frontend.enableCancelWorkerPollsOnShutdown"
    );
}
