//! Each workflow task of an update is replayed at its own time (issue #236). On a replay the
//! library's core can take a completed task that left no command, behind another that left none,
//! as one with the task scheduled at once behind it, at the later one's time. With its feature
//! `disable_workflow_task_chunking`, which `Cargo.toml` names, it keeps the two apart for a run
//! whose first completed task recorded so. Each case here brings two such tasks about, by the
//! runtime's own commands, and [`joined`] holds that the history shows them; without that a pass
//! would say nothing. Each but the named control rejects the build of `main` ahead of the feature,
//! the wrong build below: there the record ruled at two times on one event, so a later task failed
//! with the engine's nondeterminism error, or an answer's entry changed.
//!
//! The cases hold a read of the target open by a made verifier, and those that say so leave a
//! stretch with no worker that takes the workflow's tasks. With the shipped verifier the window is
//! as long as its run.

use super::record::read_out;
use super::replay::EARLIER;
use super::transfer::{answers, Part};
use super::*;
use factory_runtime::update::rfc3339;
use serde_json::Value;
use std::time::UNIX_EPOCH;
use temporalio_common::protos::temporal::api::enums::v1::WorkflowTaskFailedCause;
use temporalio_common::protos::temporal::api::history::v1::WorkflowTaskFailedEventAttributes;
use EventType::{
    ActivityTaskCompleted, ActivityTaskFailed, ActivityTaskScheduled, TimerFired,
    WorkflowExecutionSignaled, WorkflowTaskCompleted, WorkflowTaskScheduled, WorkflowTaskStarted,
    WorkflowTaskTimedOut,
};

/// A made applier: an application, whose instruction states a change, waits for the file
/// `go-apply`, 40 seconds at most, ahead of the shipped applier; an install runs at once.
const HELD_APPLIER: &str = "#!/bin/sh
cd \"$(dirname \"$0\")\"
n=0
while grep -q '^- change: ' \"$1\" && [ ! -e go-apply ] && [ $n -lt 400 ]; do sleep 0.1; n=$((n + 1)); done
exec sh apply.sh \"$@\"
";

/// A made verifier that holds each read open: it waits for the file `go-verify`, 40 seconds at
/// most, ahead of the shipped verifier.
const HELD_VERIFIER: &str = "#!/bin/sh
cd \"$(dirname \"$0\")\"
n=0
while [ ! -e go-verify ] && [ $n -lt 400 ]; do sleep 0.1; n=$((n + 1)); done
exec sh shipped-verify.sh \"$@\"
";

/// Who takes the workflow's tasks: a worker of the program at a path, which runs the scripts as
/// well, or two workers of the case's own that take the workflow's tasks and the activities
/// apart, so that a read stays open while none takes the workflow's tasks.
#[derive(Clone, Copy)]
enum Hands<'a> {
    Program(&'a Path),
    Apart,
}

fn head() -> Hands<'static> {
    Hands::Program(Path::new(env!("CARGO_BIN_EXE_factory-runtime")))
}

/// An update under way, with the workers that carry it.
struct Course {
    case: Case,
    id: &'static str,
    workflows: Option<Part>,
    /// Held for its drop, which stops the worker of the activities.
    _activities: Option<Part>,
    request: Process,
    started: Instant,
    until: Instant,
}

impl Course {
    /// Starts the update `id` with its deadlines in seconds under `hands`, and waits for the owner's
    /// instruction and the task behind it.
    async fn start(id: &'static str, duty: u64, deadline: u64, hands: Hands<'_>) -> Course {
        let text = request(id, duty, deadline);
        let case = Case::without_worker(Some(&text), Some(HELD_APPLIER)).await;
        fs::rename(case.path("verify.sh"), case.path("shipped-verify.sh")).expect("keep it");
        case.dir.write("verify.sh", HELD_VERIFIER);
        let command = |script: &str| format!("sh {}", case.path(script).display());
        let (apply, verify) = (command("made-apply.sh"), command("verify.sh"));
        let apart = matches!(hands, Hands::Apart);
        let activities = apart.then(|| Part::start(&case.namespace, Some((&apply, &verify))));
        let (request, started, _) = case.request();
        let mut course = Course {
            case,
            id,
            workflows: None,
            _activities: activities,
            request,
            started,
            until: started + Duration::from_secs(deadline + 15),
        };
        course.serve(hands);
        course.case.instruction(id, "ada", course.until).await;
        course.rests(ActivityTaskCompleted, 1).await;
        course
    }

    /// Starts the worker of `hands` that takes the workflow's tasks.
    fn serve(&mut self, hands: Hands<'_>) {
        let case = &mut self.case;
        match hands {
            Hands::Apart => self.workflows = Some(Part::start(&case.namespace, None)),
            Hands::Program(program) => {
                let (dir, namespace) = (case.dir.path(), &case.namespace);
                let apply = format!("sh {}", case.applier);
                let args = ["worker", "--apply", &apply, "--verify", "sh verify.sh"];
                case.worker = Some(Process::start(program, "worker", dir, namespace, &args));
            }
        }
    }

    /// Stops the worker that takes the workflow's tasks: a program by SIGKILL, with the scripts'
    /// outcomes lost, and a case's own behind the task it holds.
    fn leave(&mut self) {
        drop((self.workflows.take(), self.case.worker.take()));
    }

    /// The history as the server holds it. A failed task of it fails the case, with the cause and
    /// the engine's message. One that timed out does not: with no worker the server drops a
    /// transfer's task behind 5 seconds and writes the next into the history.
    async fn history(&self) -> Vec<HistoryEvent> {
        let events = self.case.history(self.id).await;
        if let Some(failed) = failed(&events) {
            panic!("{}: {failed}\n{:#?}", self.id, list::rows(&events));
        }
        events
    }

    /// Waits until the history holds `count` events of `kind` and ends on a completed task, which
    /// so left no command, and returns its length.
    async fn rests(&self, kind: EventType, count: usize) -> usize {
        loop {
            let events = self.history().await;
            let last = events.last().map(HistoryEvent::event_type);
            let held = driver::count(&events, kind);
            if held >= count && last == Some(WorkflowTaskCompleted) {
                return events.len();
            }
            let late = format!("{held} of {count} events {kind:?} and no rest behind them in time");
            assert!(Instant::now() < self.until, "{}: {late}", self.id);
            tokio::time::sleep(POLL).await;
        }
    }

    /// Opens a gate of the made scripts.
    fn go(&self, gate: &str) {
        self.case.dir.write(gate, "");
    }

    /// The record's read-out as it stands.
    async fn told(&self) -> Value {
        read_out(&self.case, self.id, |_| true, self.until).await
    }

    /// Sends the transfer to `to` at `expect` and returns its status and what it said.
    async fn transfer(&self, to: &str, expect: u64) -> (Option<i32>, String) {
        let mut transfer = self.case.transfer(self.id, to, expect);
        let status = transfer.wait(self.until).await;
        (status.code(), self.case.said(to))
    }

    /// Sends the transfer to `to` at `expect` with no worker that takes the workflow's tasks, and
    /// starts `hands` once the history holds `count` events of `kind`, by which the server has
    /// written the transfer's task. Returns the transfer's status and what it said.
    async fn transfer_ahead_of(
        &mut self,
        (to, expect): (&str, u64),
        (kind, count): (EventType, usize),
        hands: Hands<'_>,
    ) -> (Option<i32>, String) {
        self.leave();
        let mut transfer = self.case.transfer(self.id, to, expect);
        self.case.reached(self.id, kind, count, self.until).await;
        self.serve(hands);
        let status = transfer.wait(self.until).await;
        if status.success() {
            // The wrong build takes it: the case ends here, at the task behind its install.
            self.rests(ActivityTaskCompleted, 4).await;
        }
        (status.code(), self.case.said(to))
    }

    /// Opens both gates and holds that the update completes with the change once, by the answer
    /// of `name`, and that no task of it failed.
    async fn completes_by(&mut self, name: &str) {
        self.go("go-apply");
        self.go("go-verify");
        let status = self.request.wait(self.until).await;
        self.history().await;
        assert!(status.success(), "request ended with {status}");
        let once = format!("{DASHBOARD}{}\n", line(self.id));
        assert_eq!(self.case.dashboard(), once);
        let result = self.case.result(self.id);
        assert_eq!(result.answered_by.as_deref(), Some(name));
    }
}

/// The first failed workflow task of a history, with its cause and the engine's message. A task during which
/// another event came in is none: where its commands would end the run, the server refuses them and hands the
/// next task out with that event.
fn failed(events: &[HistoryEvent]) -> Option<String> {
    let overtaken = WorkflowTaskFailedCause::UnhandledCommand;
    events.iter().find_map(|event| match &event.attributes {
        Some(Attributes::WorkflowTaskFailedEventAttributes(failed))
            if failed.cause() != overtaken =>
        {
            let (at, cause) = (event.event_id, failed.cause().as_str_name());
            let message = failed.failure.as_ref().map_or("", |f| f.message.as_str());
            Some(format!("the task of event {at} failed, {cause}: {message}"))
        }
        _ => None,
    })
}

/// An activity can end while the engine works on the task that ends the run. Rejects a reading that calls that
/// refusal a defect, and one that passes the engine's own failure behind it.
#[test]
fn a_task_that_an_event_overtook_is_no_failed_one() {
    let of = |event_id, cause: WorkflowTaskFailedCause| HistoryEvent {
        event_id,
        attributes: Some(Attributes::WorkflowTaskFailedEventAttributes(
            WorkflowTaskFailedEventAttributes {
                cause: cause.into(),
                ..Default::default()
            },
        )),
        ..Default::default()
    };
    let overtaken = of(70, WorkflowTaskFailedCause::UnhandledCommand);
    assert_eq!(failed(std::slice::from_ref(&overtaken)), None);
    let defect = of(74, WorkflowTaskFailedCause::NonDeterministicError);
    let said = failed(&[overtaken, defect]).expect("the engine's failure");
    assert!(said.starts_with("the task of event 74 failed"), "{said}");
}

/// Holds that the case brought its two tasks about: the last task of the first `ahead` events
/// left no command and stands behind one that left none, and the next task was scheduled at once
/// behind it.
fn joined(events: &[HistoryEvent], ahead: usize) {
    let started = |&at: &usize| events[at].event_type() == WorkflowTaskStarted;
    let mut starts = (0..ahead).rev().filter(started);
    let behind = starts.nth(1).expect("two tasks");
    let left = |event: &HistoryEvent| {
        use EventType::*;
        let kind = event.event_type();
        matches!(
            kind,
            TimerStarted | ActivityTaskScheduled | WorkflowExecutionUpdateAccepted
        )
    };
    let rows = list::rows(&events[behind..=ahead]);
    let commands = events[behind..ahead].iter().any(left);
    assert!(!commands, "a command: {rows:#?}");
    let next = (events[ahead - 1].event_type(), events[ahead].event_type());
    let at_once = (WorkflowTaskCompleted, WorkflowTaskScheduled);
    assert_eq!(next, at_once, "{rows:#?}");
}

/// Brings the course to an open read of the target under version 2 of `to`, who took the duty over
/// the owner's open application and whose instruction is laid. The laying's end is a task of its
/// own, which left no command.
async fn reading_under(course: &Course, to: &str) {
    let (case, id, until) = (&course.case, course.id, course.until);
    case.answer_as(id, "ada", 1, until).await;
    case.reached(id, ActivityTaskScheduled, 2, until).await;
    let (status, said) = course.transfer(to, 1).await;
    assert_eq!(status, Some(0), "{said}");
    case.instruction(id, to, until).await;
    // The owner's laying, the install and the second laying.
    course.rests(ActivityTaskCompleted, 3).await;
}

/// The same under `kai`, whose answer then counted over the open read in a task that left no
/// command. Returns the history's length there and the answers that the record reads out. Where the
/// answer reads refused by a host too slow for the duty's deadline, the case ends by that first.
async fn counted_over_a_read(course: &Course) -> (usize, Value) {
    reading_under(course, "kai").await;
    let (case, id) = (&course.case, course.id);
    case.answer_as(id, "kai", 2, course.until).await;
    let ahead = course.rests(WorkflowExecutionSignaled, 2).await;
    let out = course.told().await;
    let counted = ["ada", "kai"].map(|name| (name.to_owned(), "counted".to_owned()));
    let read = answers(&out);
    if read.last() == Some(&("kai".to_owned(), "refused".to_owned())) {
        read_in_time(&course.history().await, course.case.deadlines().0);
    }
    assert_eq!(read, counted);
    (ahead, out["answers"].clone())
}

/// Holds that the task which read the second answer of `events` started ahead of the duty's
/// deadline, `duty` behind the acceptance, both by the server's clock. An answer that a task reads
/// at or behind that deadline is refused by the README's own rule, so there a refused answer tells
/// of a slow host and not of the defect of issue #236.
fn read_in_time(events: &[HistoryEvent], duty: Duration) {
    let rows = list::rows(events);
    let mut answers = (0..rows.len()).filter(|&at| rows[at].kind == WorkflowExecutionSignaled);
    let answer = answers.nth(1).expect("the second answer");
    let mut behind = rows[answer..].iter();
    let task = behind.find(|row| row.kind == WorkflowTaskCompleted);
    let started = task.expect("the task that read the answer").behind;
    let start = rows.iter().find(|row| row.id == started);
    let start = UNIX_EPOCH + start.expect("the task's start").time;
    let deadline = UNIX_EPOCH + rows[0].time + duty;
    assert!(
        start < deadline,
        "the answer came too late: the task that read it started at {}, and the duty's deadline \
         was {}",
        rfc3339(start),
        rfc3339(deadline)
    );
}

/// `kai`'s answer counted ahead of the duty's deadline. No worker takes the workflow's tasks from
/// there over that deadline, while a transfer that expects `expect` waits. Behind it the answer
/// still counts, so the duty stays with `kai` under version 2, the transfer is refused by that
/// version, and the update completes by `kai`'s answer.
async fn a_transfer_over_the_duty_deadline(id: &'static str, expect: u64, hands: Hands<'_>) {
    let mut course = Course::start(id, 12, 45, hands).await;
    let (ahead, answers) = counted_over_a_read(&course).await;
    let (duty, _) = course.case.deadlines();
    assert!(course.started.elapsed() < duty, "the answer came too late");
    let to = ("noor", expect);
    let (status, said) = course.transfer_ahead_of(to, (TimerFired, 1), hands).await;
    joined(&course.history().await, ahead);
    let out = course.told().await;
    assert_eq!((&out["holder"], &out["answers"]), (&"kai".into(), &answers));
    let refused = format!("expected version {expect}, the duty stands at version 2");
    assert!(
        status == Some(1) && said.contains(&refused),
        "{status:?}: {said}"
    );
    course.completes_by("kai").await;
}

/// The transfer expects the version of the handoff that would be due had the answer not counted.
/// On the wrong build the transfer's first pass refuses `kai`'s answer behind the deadline and
/// takes the transfer, and each later task fails. A stretch with no worker of the workflow.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_transfer_over_the_duty_deadline_behind_a_counted_answer_is_refused() {
    a_transfer_over_the_duty_deadline("joined-duty", 3, Hands::Apart).await;
}

/// The same with the shipped worker alone, killed behind the answer and started again behind the
/// duty's deadline: a stretch with no worker.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_transfer_over_a_restart_behind_a_counted_answer_is_refused() {
    a_transfer_over_the_duty_deadline("joined-restart", 3, head()).await;
}

/// The same with a transfer that is refused at the door, so nothing of it stands in the history.
/// On the wrong build no task fails: the counted answer turns to refused, and the duty goes to the
/// successor. A stretch with no worker of the workflow.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_counted_answer_stays_counted_behind_a_transfer_refused_at_the_door() {
    a_transfer_over_the_duty_deadline("joined-door", 9, Hands::Apart).await;
}

/// `kai`'s answer counted, and a transfer that expects the standing version follows it ahead of
/// both deadlines and is taken.
async fn a_plain_transfer(course: &Course) {
    let (ahead, _) = counted_over_a_read(course).await;
    let (status, said) = course.transfer("noor", 2).await;
    assert_eq!(status, Some(0), "{said}");
    joined(&course.case.history(course.id).await, ahead);
}

/// Holds that the update of [`a_plain_transfer`] goes on: `noor` is asked, answers under version
/// 3, and completes it.
async fn goes_on(mut course: Course) {
    let (id, until) = (course.id, course.until);
    // Three layings and two installs.
    course.rests(ActivityTaskCompleted, 5).await;
    course.case.answer_as(id, "noor", 3, until).await;
    course.completes_by("noor").await;
}

/// On the wrong build the two tasks taken as one leave the duty's timer running, and taken apart
/// they start it again, so each later task fails, with no deadline passed. A worker takes the
/// workflow's tasks throughout.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_plain_transfer_behind_a_counted_answer_goes_on() {
    let course = Course::start("joined-plain", 40, 60, Hands::Apart).await;
    a_plain_transfer(&course).await;
    goes_on(course).await;
}

/// The same with one shipped worker, which runs from the start to the end.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_plain_transfer_under_one_shipped_worker_goes_on() {
    let course = Course::start("joined-shipped", 40, 60, head()).await;
    a_plain_transfer(&course).await;
    goes_on(course).await;
}

/// The successor took the duty, no answer of its own came, and a read states the change absent.
/// No worker takes the workflow's tasks from there over the request's deadline, while a transfer
/// that expects the standing version waits. The result is fixed from that read, so the transfer
/// is refused and the update fails at its application with the change absent. On the wrong build
/// the transfer's first pass closes the duty behind the deadline by an install, and each later
/// task fails.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_transfer_over_the_requests_deadline_behind_a_read_of_absent_is_refused() {
    let id = "joined-absent";
    let mut course = Course::start(id, 8, 18, Hands::Apart).await;
    reading_under(&course, "lin").await;
    // The duty's two timers, the second one of the transfer's: `lin` holds the duty already.
    course.rests(TimerFired, 2).await;
    course.go("go-verify");
    let ahead = course.rests(ActivityTaskFailed, 1).await;
    let actions = course.told().await["actions"].clone();
    let (_, deadline) = course.case.deadlines();
    assert!(
        course.started.elapsed() < deadline,
        "the read came too late"
    );
    let to = ("noor", 2);
    let (status, said) = course
        .transfer_ahead_of(to, (TimerFired, 3), Hands::Apart)
        .await;
    joined(&course.history().await, ahead);
    let ended = course.request.wait(course.until).await;
    course.history().await;
    let closed = said.contains("refused at version 2: the duty is closed");
    assert!(status == Some(1) && closed, "{status:?}: {said}");
    assert_eq!(ended.code(), Some(1));
    assert_eq!(course.told().await["actions"], actions);
    let result = course.case.result(id);
    assert_eq!(result.outcome, Outcome::Failed(Stage::Application));
}

/// An answer of the successor's, refused while the duty is the owner's, keeps its entry, moment
/// and reason. No worker takes the workflow's tasks from there, over the duty's deadline where
/// `over`, while a transfer that is refused at the door waits where `transfer`. With no deadline
/// passed the two reads of the record have no event of the duty between them and are equal whole.
async fn a_refused_answer_stays(id: &'static str, over: bool, transfer: bool) {
    // Short of the 15 seconds that `transfer` waits for its outcome, with room for the restart.
    let duty = if over { 10 } else { 60 };
    let mut course = Course::start(id, duty, 90, head()).await;
    let answered = course.case.answer(id, "lin", course.until).await;
    assert!(answered.success(), "answer ended with {answered}");
    let ahead = course.rests(WorkflowExecutionSignaled, 1).await;
    let between = course.told().await;
    assert_eq!(between["answers"][0]["reason"], "the duty is ada's");
    if transfer {
        let kind = if over {
            TimerFired
        } else {
            WorkflowTaskTimedOut
        };
        let (status, said) = course
            .transfer_ahead_of(("kai", 9), (kind, 1), head())
            .await;
        assert_eq!(status, Some(1), "{said}");
        joined(&course.history().await, ahead);
    } else {
        course.leave();
        course.case.reached(id, TimerFired, 1, course.until).await;
        course.serve(head());
    }
    if over {
        course.case.instruction(id, "lin", course.until).await;
    }
    let behind = course.told().await;
    assert_eq!(behind["answers"], between["answers"]);
    assert!(over || behind == between, "{between}\n{behind}");
    course.history().await;
}

/// On the wrong build the entry takes the later task's moment. A stretch with no worker.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn two_reads_with_no_event_of_the_duty_between_them_are_equal() {
    a_refused_answer_stays("joined-reads", false, true).await;
}

/// On the wrong build the entry takes the later task's moment and another reason, that the duty
/// moves to version 2. A stretch with no worker.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_early_refused_answer_stays_behind_a_refused_transfer_over_the_duty_deadline() {
    a_refused_answer_stays("joined-early", true, true).await;
}

/// The control of the case above, which the wrong build passes as well: with no transfer the
/// deadline's own event stands ahead of the next task, and the two are never taken as one. A
/// stretch with no worker.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_early_refused_answer_stays_over_the_duty_deadline_with_no_transfer() {
    a_refused_answer_stays("joined-control", true, false).await;
}

/// Whether the history's first completed task recorded that each task keeps its own time, the flag
/// `DisableWorkflowTaskChunking` of the core's `CoreInternalFlags`.
fn keeps_own_times(events: &[HistoryEvent]) -> bool {
    let first = events.iter().find_map(|event| match &event.attributes {
        Some(Attributes::WorkflowTaskCompletedEventAttributes(task)) => Some(task),
        _ => None,
    });
    let recorded = first.and_then(|task| task.sdk_metadata.as_ref());
    recorded.is_some_and(|recorded| recorded.core_used_flags.contains(&5))
}

/// The plain course with its first tasks completed by `first` and those behind the owner's laying
/// by `second`. Where the first task recorded the rule the update goes on to its end, and where it
/// did not, its tasks fail and it stays open. Returns whether it did.
async fn crossing(id: &'static str, first: Hands<'_>, second: Hands<'_>) -> bool {
    let mut course = Course::start(id, 40, 60, first).await;
    course.leave();
    course.serve(second);
    a_plain_transfer(&course).await;
    let kept = keeps_own_times(&course.case.history(id).await);
    println!("{id}: its first task recorded the rule: {kept}");
    if kept {
        goes_on(course).await;
    } else {
        let task_failed = EventType::WorkflowTaskFailed;
        course.case.reached(id, task_failed, 1, course.until).await;
        let failed = failed(&course.case.history(id).await).expect("a failed task");
        assert!(failed.contains("NON_DETERMINISTIC_ERROR"), "{failed}");
        let status = course.case.status(id).await;
        assert_eq!(status, WorkflowExecutionStatus::Running);
    }
    kept
}

/// A LIMIT, not a promise (docs/UPGRADING.md): a run keeps the replay rule that its first
/// completed task recorded. An update that began under an earlier build with no such record still
/// stops under the head, and one that began under the head goes on under the base's build. What
/// is expected of each is read from its own history, so the case holds as well for a pair whose
/// earlier build records the rule, where both go on. Rejects a head that records no rule. With no
/// earlier program the case passes over itself.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn limit_an_update_keeps_the_replay_rule_of_the_build_that_began_it() {
    let Some(earlier) = std::env::var_os(EARLIER) else {
        return println!("no earlier build: nothing is crossed");
    };
    let earlier = Hands::Program(Path::new(&earlier));
    let (_, back) = futures::join!(
        crossing("limit-forward", earlier, head()),
        crossing("limit-back", head(), earlier)
    );
    assert!(back, "the head's first task recorded no rule");
}
