//! Cases of a worker whose host has no process id left at the moment an activity starts, made
//! for the case's worker process alone by its soft `RLIMIT_NPROC` and lifted again. Where the
//! record and the engine's history state that an attempt failed with nothing started, no applier
//! of that attempt starts later, and the attempt made no directory of its runs under the fault,
//! so the start refused was the activity's own, not its command's (issue 130). The update counts
//! such an attempt as it counts any that failed: behind a failed application it reads the target
//! ahead of a further one, and it tries an install three times. The cases
//! reject a worker that runs an activity on its runtime's pool for blocking work, which queues
//! the work ahead of the thread's start: a start that the host refuses while no thread of the
//! pool is alive fails the activity, and the work runs once the pool next gets a thread.

use super::record::read_out;
use super::*;
use rustix::process::{getrlimit, prlimit, Resource, Rlimit};
use serde_json::Value;

/// The made delay that the three cases share: the runtime's pool for blocking work ends a thread
/// that stood idle for 10 seconds (tokio's default), so behind 11 seconds a worker that runs its
/// activities there holds no idle thread, and its next activity needs a new one.
const IDLE: Duration = Duration::from_secs(11);

/// A made applier that notes each of its starts with the authority version its instruction
/// states, and runs the shipped applier.
const NOTING_APPLIER: &str = "#!/bin/sh
echo \"$(date +%s.%N) $(sed -n 's/^- authority: //p' \"$1\")\" >>applier.started
exec sh apply.sh \"$@\"
";

/// Sets the soft limit of processes and threads of the user (`RLIMIT_NPROC`) for `process` alone:
/// `Some(1)` lets it start no thread and no process while the user runs more than one, and `None`
/// gives back the limit this process holds.
pub(super) fn may_start(process: &Process, soft: Option<u64>) {
    let own = getrlimit(Resource::Nproc);
    let limit = Rlimit {
        current: soft.or(own.current),
        maximum: own.maximum,
    };
    let process = Pid::from_child(&process.child);
    prlimit(Some(process), Resource::Nproc, limit).expect("set the process's limit");
}

/// Holds `said`, the lines of a worker stopped under [`may_start`]'s limit of 1, to one line of
/// the thread refused and no panic's text. Where that limit binds nothing, as for root, which a
/// program of its own finds that starts one more, it holds them to neither and says so.
pub(super) fn one_line_of_the_refusal(said: &str) {
    let probe = ["--nproc=1", "timeout", "5", "true"];
    let probed = Command::new("prlimit").args(probe).output();
    let binds = !probed.expect("run prlimit").status.success();
    if !binds {
        eprintln!("the worker's limit bound nothing here: status 0 alone was held");
    }
    let refused = said.matches("the host refused the worker a thread").count();
    let panicked = said.contains("panicked at");
    assert_eq!((refused, panicked), (binds.into(), false), "{said}");
}

impl Case {
    /// [`may_start`] for the case's worker.
    fn worker_may_start(&self, soft: Option<u64>) {
        may_start(self.worker.as_ref().expect("a worker"), soft);
    }

    /// The made applier's notes, one line a start: the moment and the version.
    fn applier_starts(&self) -> String {
        fs::read_to_string(self.path("applier.started")).unwrap_or_default()
    }
}

/// The engine's time of the first event of `kind` in the update's history, as text.
async fn first(case: &Case, id: &str, kind: EventType) -> String {
    let events = case.history(id).await;
    let event = events.iter().find(|e| e.event_type() == kind);
    let at = event.and_then(|e| e.event_time).expect("the event's time");
    format!("{}.{:09}", at.seconds, at.nanos)
}

/// Waits until the history of `id` holds a failed activity, as where the fault binds, or the
/// update's completion, as where it binds nothing, and says whether an activity failed.
async fn failed_or_completed(case: &Case, id: &str, until: Instant) -> bool {
    loop {
        let events = case.history(id).await;
        let held = |kind| events.iter().any(|e| e.event_type() == kind);
        let failed = held(EventType::ActivityTaskFailed);
        if failed || held(EventType::WorkflowExecutionCompleted) {
            return failed;
        }
        assert!(
            Instant::now() < until,
            "no failed activity and no completion in time"
        );
        tokio::time::sleep(POLL).await;
    }
}

/// Whether nothing stands at `name` in the case's directory, read with no link followed; a
/// failed read fails the case.
fn absent(case: &Case, name: &str) -> bool {
    match fs::symlink_metadata(case.path(name)) {
        Ok(_) => false,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
        Err(e) => panic!("read {name}: {e}"),
    }
}

/// The outcomes of the record's entries of `kind` under `version`, in their order.
fn outcomes(out: &Value, kind: &str, version: u64) -> Vec<String> {
    let actions = out["actions"].as_array().into_iter().flatten();
    let entries = actions.filter(|a| a["kind"] == kind && a["version"] == version);
    let outcome = |a: &Value| a["outcome"].as_str().unwrap_or("-").to_owned();
    entries.map(outcome).collect()
}

/// The owner answers while the worker can start no thread: the first application ends as failed
/// at once, with nothing started. The fault is lifted as soon as the history holds that
/// failure, and the update goes on as it does behind any failed application: it reads the
/// target, a read that no thread started either states nothing, one that finds the change
/// absent lets a further application start, and reads that are spent fail the update at
/// `application` with the target unread. Whichever of these ends the update, the record's first
/// application reads `failed`, each start of the applier is one application that the record
/// reads `completed`, and the target holds the request's line where one completed and no line
/// of it elsewhere. Rejects a worker whose failed start leaves the application queued: its
/// applier starts with the next activity's thread, a read's or the reply's, behind the failure,
/// and changes the target under no application that the record reads `completed`.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_application_that_no_thread_started_starts_no_applier_behind_its_failure() {
    let id = "no-thread-application";
    let case = Case::new(Some(&request(id, 60, 90)), Some(NOTING_APPLIER)).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.instruction(id, "ada", until).await;
    tokio::time::sleep(IDLE).await;
    case.worker_may_start(Some(1));
    let answered = case.answer(id, "ada", until).await;
    assert!(answered.success(), "answer ended with {answered}");
    let bound = failed_or_completed(&case, id, until).await;
    let ran = !absent(&case, &format!("runs/{id}"));
    case.worker_may_start(None);

    let status = request.wait(until + Duration::from_secs(10)).await;
    if !bound {
        // The fault did not bind, as for a user the limit does not hold: the update completes.
        eprintln!("the worker's limit bound nothing here: case passed over");
        assert!(status.success(), "request ended with {status}");
        return;
    }
    assert!(
        !ran,
        "the application made its runs' directory under the fault"
    );
    let failed = first(&case, id, EventType::ActivityTaskFailed).await;
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let applications = outcomes(&closed, "apply", 1);
    assert_eq!(applications[0], "failed", "{closed}");
    let completed = applications.iter().filter(|o| *o == "completed").count();
    let target = match completed {
        0 => DASHBOARD.to_owned(),
        _ => format!("{DASHBOARD}{}\n", line(id)),
    };
    assert_eq!(
        (case.dashboard(), case.applier_starts().lines().count()),
        (target, completed),
        "the record reads its first application failed, which the engine holds at {failed}, and \
         {completed} completed; an applier started behind that failure under no application \
         that completed: {closed}"
    );
    // The request's status follows the update's end: 0 where an application completed.
    assert_eq!(status.success(), completed > 0, "request: {status}");
}

/// The same fault held for longer: the application fails with nothing started, each read behind
/// it as well, and the update comes to its reply, which this build tries with no count while
/// the fault holds. The fault is lifted once the reply is the one action the record keeps open,
/// the reply writes the result, which reads `failed` at `application`, and a second request of
/// another id starts on the same worker. Its instruction stands; the first update ended with
/// nothing applied, so the target holds no line of the first request. Rejects a worker that
/// keeps the ended update's application queued: the reply's or the second update's first
/// activity gives the pool a thread, which starts the first update's applier.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_ended_updates_application_does_not_start_with_the_next_updates_first_activity() {
    let id = "no-thread-ended";
    let case = Case::new(Some(&request(id, 60, 90)), Some(NOTING_APPLIER)).await;
    let (_, deadline) = case.deadlines();
    let (mut first_request, started, _) = case.request();
    let until = started + deadline;

    case.instruction(id, "ada", until).await;
    tokio::time::sleep(IDLE).await;
    case.worker_may_start(Some(1));
    let answered = case.answer(id, "ada", until).await;
    assert!(answered.success(), "answer ended with {answered}");
    // The reply is the one action open, or the application completed where the fault bound
    // nothing.
    let kinds = |out: &Value| -> Vec<String> {
        let open = out["open"].as_array().into_iter().flatten();
        let kind = |open: &Value| open["kind"].as_str().unwrap_or("-").to_owned();
        open.map(kind).filter(|kind| kind != "timer").collect()
    };
    let applied = |out: &Value| outcomes(out, "apply", 1).iter().any(|o| o == "completed");
    let replying = |out: &Value| kinds(out) == ["reply"] || applied(out);
    let out = read_out(&case, id, replying, until).await;
    let ran = !absent(&case, &format!("runs/{id}"));
    case.worker_may_start(None);
    let ended = case.closed(id, until).await;
    let status = first_request.wait(until).await;
    if applied(&out) {
        eprintln!("the worker's limit bound nothing here: case passed over");
        return;
    }
    assert_eq!(ended, WorkflowExecutionStatus::Completed);
    assert!(!status.success(), "request ended with {status}");
    assert!(
        !ran,
        "the application made its runs' directory under the fault"
    );
    let failed = first(&case, id, EventType::WorkflowExecutionCompleted).await;
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Failed(Stage::Application));
    // Nothing of the ended update starts by itself: three seconds on, the target is as it was.
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(
        case.dashboard().as_str(),
        DASHBOARD,
        "ahead of the second request"
    );

    let second = "no-thread-ended-second";
    let text = request(second, 20, 30).replace("\"result.json\"", "\"second/result.json\"");
    case.dir.write("second.json", &text);
    let file = case.path("second.json");
    let _second = case.start("second", &["request", file.to_str().expect("a UTF-8 path")]);
    let laid = format!("second/assignments/ada/{second}.md");
    case.wait_for(&laid, Instant::now() + Duration::from_secs(20))
        .await;
    // The pool's one thread takes its queue in order; a second covers the first update's work.
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(
        (
            case.dashboard().as_str(),
            case.applier_starts().as_str(),
            case.result(id).outcome
        ),
        (DASHBOARD, "", Outcome::Failed(Stage::Application)),
        "the engine ended the first update at {failed}, its reply over a failed application; \
         behind the second request's start its applier started, or the target holds its line"
    );
}

/// A transfer to `kai` while the worker can start no thread: each of the three installs of
/// version 2 that the update counts fails at its start, with nothing started, and the record
/// reads each `failed`. The fault
/// is lifted and a transfer to `mira` takes version 3, whose install starts the applier and
/// lays `mira`'s instruction. Every start of the applier states version 3. Rejects a worker
/// whose three failed starts leave the installs of version 2 queued: they run with the next
/// install's thread, behind the record's `failed`, ahead of the install of version 3.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_install_that_no_thread_started_runs_no_applier_behind_its_failure() {
    let id = "no-thread-install";
    let case = Case::new(Some(&request(id, 60, 90)), Some(NOTING_APPLIER)).await;
    let (_, deadline) = case.deadlines();
    let (_request, started, _) = case.request();
    let until = started + deadline;

    case.instruction(id, "ada", until).await;
    tokio::time::sleep(IDLE).await;
    case.worker_may_start(Some(1));
    let status = case.transfer(id, "kai", 1).wait(until).await;
    assert!(status.success(), "transfer to kai ended with {status}");
    // The installs of version 2 ended: one returned, or the three that the update counts failed.
    let ended = |out: &Value| {
        let installs = outcomes(out, "install", 2);
        let spent = installs.len() == 3 && installs.iter().all(|o| o != "open");
        spent || installs.iter().any(|o| o == "completed")
    };
    let out = read_out(&case, id, ended, until).await;
    let ran = !absent(&case, &format!("runs/{id}/install"));
    case.worker_may_start(None);
    let installs = outcomes(&out, "install", 2);
    if installs.iter().any(|o| o == "completed") {
        eprintln!("the worker's limit bound nothing here: case passed over");
        return;
    }
    assert_eq!(installs, ["failed"; 3], "{out}");
    assert!(!ran, "the install made its runs' directory under the fault");
    // Nothing of the failed install starts by itself: three seconds on, no applier started.
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(case.applier_starts(), "", "ahead of the second transfer");

    let status = case.transfer(id, "mira", 2).wait(until).await;
    assert!(status.success(), "transfer to mira ended with {status}");
    case.instruction(id, "mira", until).await;
    let notes = case.applier_starts();
    let versions: Vec<&str> = notes.lines().filter_map(|l| l.split(' ').nth(1)).collect();
    assert_eq!(
        versions,
        ["3"],
        "the record reads the install of version 2 failed, and the applier started behind it: \
         {notes}"
    );
}

/// A worker told to stop while its host has no process id left, with no update open, ends at
/// status 0, as part 6 of the contract states its stop: "The worker then takes no new task,
/// waits for the activities it runs and ends at status 0." The case lowers the worker's own soft
/// `RLIMIT_NPROC` once the worker has said that it serves, and sends SIGTERM. The expected
/// status is the contract's. Rejects a worker whose stop needs a new thread and panics where the
/// host refuses one, which ends at 101 behind its line of the stop, and one that catches the panic
/// and says nothing, prints its text or prints a line for each of its rooms. Where the limit binds
/// nothing, as for root, the worker ends at 0 and the case says that it shows nothing.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_stopped_while_its_host_has_no_process_id_left_ends_at_status_0() {
    let request = request("stopped-with-no-thread", 20, 120);
    let mut case = Case::new(Some(&request), None).await;
    let until = Instant::now() + Duration::from_secs(30);
    while case.log("worker") != serves(&case) {
        assert!(Instant::now() < until, "{}", case.log("worker"));
        tokio::time::sleep(POLL).await;
    }
    case.worker_may_start(Some(1));
    let mut worker = case.worker.take().expect("the case's worker");
    worker.terminate();
    let ended = worker.wait(until).await;

    let said = case.log("worker");
    assert_eq!(
        ended.code(),
        Some(0),
        "the worker ended with {ended}: {said}"
    );
    one_line_of_the_refusal(&said);
}
