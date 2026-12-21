//! Signals at the moments of one update: what a stop of the worker or of a command leaves. The
//! first increment's cases stop the worker by SIGTERM over an open application and while it
//! holds no task. They pass a worker that ends at SIGHUP as at a kill, a runner that leaves the
//! group of a command whose leader a signal ended, and a worker that ends at status 0 over an
//! activity task the engine has handed it. Each case holds the update at its moment by a made
//! applier, or by a made verifier and a hold of the worker, sends its signal, and reads what
//! stands: the worker's end, the processes of the command's group, the result, the target and
//! the update's history.

use super::*;

/// Sends `signal` to `process`.
fn send(process: &Process, signal: Signal) {
    kill_process(Pid::from_child(&process.child), signal)
        .unwrap_or_else(|e| panic!("signal {}: {e}", process.name));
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
