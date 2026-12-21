//! Cases of a worker whose host has no process id left at the moment an activity starts. The
//! fault is made for the one worker process of the case, by its soft `RLIMIT_NPROC`, and lifted
//! again; nothing else on the host is touched. Each expectation comes from what the record, the
//! result and the engine's history state of a stage that failed: where they state that it
//! failed with nothing started, no applier of that stage starts later (issue 130).
//!
//! The three cases reject a worker that runs an activity on its runtime's pool for blocking
//! work, which queues the work ahead of the thread's start, so that a start that the host
//! refuses while no thread of the pool is alive fails the activity and leaves its work queued,
//! to run once the pool next gets a thread. Each also holds that the refused stage made no
//! directory of its runs while the fault held, so the start refused was the activity's own, not
//! its command's.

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

impl Case {
    /// Sets the soft limit of processes and threads of the user (`RLIMIT_NPROC`) for the case's
    /// worker process alone: `Some(1)` lets it start no thread and no process while the user
    /// runs more than one, and `None` gives back the limit this process holds.
    fn worker_may_start(&self, soft: Option<u64>) {
        let own = getrlimit(Resource::Nproc);
        let worker = Pid::from_child(&self.worker.as_ref().expect("a worker").child);
        let limit = Rlimit {
            current: soft.or(own.current),
            maximum: own.maximum,
        };
        prlimit(Some(worker), Resource::Nproc, limit).expect("set the worker's limit");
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

/// The owner answers while the worker can start no thread: the application's one attempt ends
/// as failed at once, with nothing started, and the update fails at `application`. The fault is
/// lifted as soon as the history holds that failure, so the reply is written. The result reads
/// `failed` at `application`, so the target holds no line of the request. Rejects a worker whose
/// failed start leaves the application queued: its applier starts with the reply's thread,
/// behind the failure, and changes the target under a result that reads `failed`.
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
    let result = case.result(id);
    match result.outcome {
        // The fault did not bind, as for a user the limit does not hold: the update completes.
        Outcome::Completed if !bound => {
            eprintln!("the worker's limit bound nothing here: case passed over");
            assert!(status.success(), "request ended with {status}");
        }
        outcome => {
            assert_eq!(outcome, Outcome::Failed(Stage::Application));
            assert!(
                !ran,
                "the application made its runs' directory under the fault"
            );
            let failed = first(&case, id, EventType::ActivityTaskFailed).await;
            assert_eq!(
                (case.dashboard().as_str(), case.applier_starts().as_str()),
                (DASHBOARD, ""),
                "the result reads failed at application, the engine holds the application's \
                 failure at {failed}, and an applier started behind it and changed the target"
            );
        }
    }
}

/// The same fault held for longer: the application fails with nothing started, the reply's
/// three attempts fail as well, and the update ends with no reply and no result. The fault is
/// lifted, and a second request of another id starts on the same worker. Its instruction
/// stands; the first update ended with nothing applied, so the target holds no line of the
/// first request and no result of it stands. Rejects a worker that keeps the ended update's
/// application and replies queued: the second update's first activity gives the pool a thread,
/// which starts the first update's applier and writes its result.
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
    let ended = case.closed(id, until).await;
    let ran = !absent(&case, &format!("runs/{id}"));
    case.worker_may_start(None);
    let status = first_request.wait(until).await;
    if ended == WorkflowExecutionStatus::Completed {
        eprintln!("the worker's limit bound nothing here: case passed over");
        return;
    }
    assert_eq!(ended, WorkflowExecutionStatus::Failed);
    assert!(!status.success(), "request ended with {status}");
    assert!(
        !ran,
        "the application made its runs' directory under the fault"
    );
    let failed = first(&case, id, EventType::WorkflowExecutionFailed).await;
    // Nothing of the ended update starts by itself: three seconds on, the target is as it was.
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(
        (case.dashboard().as_str(), case.path("result.json").exists()),
        (DASHBOARD, false),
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
            case.path("result.json").exists()
        ),
        (DASHBOARD, "", false),
        "the engine ended the first update as failed at {failed}, with no reply; behind the \
         second request's start its applier started, the target holds its line, and its result \
         stands"
    );
}

/// The outcome of the record's install of `version`, where it ended.
fn install(out: &Value, version: u64) -> Option<String> {
    let actions = out["actions"].as_array().into_iter().flatten();
    let mut installs = actions.filter(|a| a["kind"] == "install" && a["version"] == version);
    let outcome = installs
        .next()
        .map(|a| a["outcome"].as_str().unwrap_or("-"));
    outcome.filter(|o| *o != "open").map(str::to_owned)
}

/// A transfer to `kai` while the worker can start no thread: the install of version 2 fails at
/// each of its three starts, with nothing started, and the record reads it `failed`. The fault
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
    let out = read_out(&case, id, |out| install(out, 2).is_some(), until).await;
    let ran = !absent(&case, &format!("runs/{id}/install"));
    case.worker_may_start(None);
    if install(&out, 2).as_deref() == Some("completed") {
        eprintln!("the worker's limit bound nothing here: case passed over");
        return;
    }
    assert_eq!(install(&out, 2).as_deref(), Some("failed"), "{out}");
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
