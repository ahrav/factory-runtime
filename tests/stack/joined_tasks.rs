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
//!
//! The cases at the file's end meet an update's last task, the one whose completion ends the run,
//! by a known point in place of a race: a worker of the case's own waits at the return of the
//! workflow's function, with that task in its hands, while the end of an application left to run,
//! an answer, a transfer, a cancel request or the duty's timers reach the server. They hold the
//! first holder's application for 60 seconds at most and that task for 8; the case of the timers
//! lets the update go on to that task 3 seconds ahead of the duty's deadline and holds it until 2
//! seconds behind it.

use super::record::read_out;
use super::replay::{failed_tasks, EARLIER};
use super::signals::attempt;
use super::transfer::{answers, owned, versions, Hold, Part};
use super::*;
use factory_runtime::update::rfc3339;
use serde_json::Value;
use std::sync::Arc;
use std::time::UNIX_EPOCH;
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
/// apart, so that a read stays open while none takes the workflow's tasks; the last also with a
/// hold at the return of the workflow's function.
#[derive(Clone, Copy)]
enum Hands<'a> {
    Program(&'a Path),
    Apart,
    Held(&'a Arc<Hold>),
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
        let apart = !matches!(hands, Hands::Program(_));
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
            Hands::Held(hold) => {
                let hold = Some(hold.clone());
                self.workflows = Some(Part::held(&case.namespace, None, hold));
            }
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

    /// The history as the server holds it. A failed task of it fails the case as the one reader
    /// of failed tasks rules, with the cause and the engine's message: every one but the tries of
    /// the last task that the server refused, where the task behind them ended the run or can
    /// still end it ahead of the case's bound. One that timed out does not: with no worker the
    /// server drops a transfer's task behind 5 seconds and writes the next into the history.
    async fn history(&self) -> Vec<HistoryEvent> {
        let events = self.case.history(self.id).await;
        if let Err(failed) = failed_tasks(&events, false, self.until) {
            panic!("{}: {failed}\n{:#?}", self.id, list::rows(&events));
        }
        events
    }

    /// The history behind the run's end, which the course waits for: no try of the last task is
    /// under way there, so the reader's wait for one does not pass a run that stays open.
    async fn ended(&self) -> Vec<HistoryEvent> {
        let closed = self.case.closed(self.id, self.until).await;
        assert_eq!(closed, WorkflowExecutionStatus::Completed, "{}", self.id);
        self.history().await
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
        self.ended().await;
        assert!(status.success(), "request ended with {status}");
        let once = format!("{DASHBOARD}{}\n", line(self.id));
        assert_eq!(self.case.dashboard(), once);
        let result = self.case.result(self.id);
        assert_eq!(result.answered_by.as_deref(), Some(name));
    }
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
    course.ended().await;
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
    assert_eq!(answered.code(), Some(1), "answer ended with {answered}");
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
        let failed = failed_tasks(&course.case.history(id).await, false, course.until);
        let failed = failed.expect_err("a failed task");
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

/// A made applier: the application under version 1 waits for the file `go-first`, 60 seconds at
/// most, ahead of the shipped applier; an install and every other application run at once.
const FIRST_HELD: &str = "#!/bin/sh
cd \"$(dirname \"$0\")\"
n=0
while grep -q '^- change: ' \"$1\" && grep -q '^- authority: 1$' \"$1\" && [ ! -e go-first ] \\
    && [ $n -lt 600 ]; do sleep 0.1; n=$((n + 1)); done
exec sh apply.sh \"$@\"
";

/// What reaches the server for the update while its last task is in a worker's hands.
#[derive(Clone, Copy, Debug)]
enum Meets {
    /// The end of the first holder's application, which the record stopped naming at the
    /// transfer and left to run: the made applier ends it at the case's word.
    End,
    /// An answer in the second holder's name.
    Answer,
    /// A transfer that expects the standing version.
    Transfer,
    /// A cancel request of the run.
    Cancel,
    /// The duty's deadline, 12 seconds behind the acceptance, at which the owner's timer and the
    /// one that the transfer started are due: nothing ends a timer that the record stopped naming.
    Timers,
}

/// The kinds of `events`, in their order.
fn kinds(events: &[HistoryEvent]) -> Vec<EventType> {
    events.iter().map(HistoryEvent::event_type).collect()
}

/// Brings the update `id` to its last task by a known point in place of a race, and `meets` to
/// the server there. `kai` took the duty over the owner's open application, which stays open
/// under the made applier, answered over the open read, and the update went on to its reply. The
/// workflow's function then returns in the task behind the reply's end, and the hold keeps that
/// task in the worker's hands, its completion unsent. The server takes `meets` while it waits for
/// that completion, and the case opens the hold, or with `again` lets that task alone pass and
/// waits for its next try at the hold. Returns the course, the history's length at
/// the hold, what the read-out's answers were ahead of the read's end, and the transfer that waits.
async fn the_last_task_meets(id: &'static str, meets: Meets, again: bool) -> Met {
    let hold = Arc::new(Hold::default());
    let timers = matches!(meets, Meets::Timers);
    let duty = if timers { 12 } else { 40 };
    let course = Course::start(id, duty, 60, Hands::Held(&hold)).await;
    course.case.dir.write("made-apply.sh", FIRST_HELD);
    let (_, answers) = counted_over_a_read(&course).await;
    let apply = ActivityDefinition::name(&Activities::apply);
    let open = async || attempt(&course.case, id, apply).await.is_some();
    assert!(open().await, "the first holder's application is not open");
    let (duty, until) = (course.case.deadlines().0, course.until);
    if timers {
        // The update goes on to its last task 3 seconds ahead of the duty's deadline, as the
        // server counts it, so that the hold spans that deadline inside its own bound.
        let ahead = duty - Duration::from_secs(3);
        course.case.sleep_behind_start(id, ahead, until).await;
    }
    hold.arm();
    course.go("go-verify");
    hold.reached(1, course.until).await;
    let ahead = course.case.history(id).await;
    let reply = ActivityDefinition::name(&Activities::reply);
    let replies = ahead.iter().filter(|event| schedules(event, reply));
    assert_eq!(replies.count(), 1, "the replies asked for at the hold");
    let last = kinds(&ahead[ahead.len() - 3..]);
    let by_hand = [
        ActivityTaskCompleted,
        WorkflowTaskScheduled,
        WorkflowTaskStarted,
    ];
    assert_eq!(last, by_hand, "{:#?}", list::rows(&ahead));
    assert!(open().await, "the first holder's application ended early");
    let mut transfer = None;
    match meets {
        Meets::End => {
            course.go("go-first");
            while open().await {
                assert!(Instant::now() < course.until, "the application did not end");
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        }
        // No task judges the answer while the hold is shut, and the closed duty then refuses
        // it, where the command would wait for that verdict and end at 1: it is sent alone.
        Meets::Answer => course.case.send_answer(id, "kai", Some(2)).await,
        Meets::Transfer => transfer = Some(admitted(&course, "noor", 2).await),
        Meets::Cancel => {
            let handle = course.case.client.get_workflow_handle::<TargetUpdate>(id);
            let asked = handle.cancel(temporalio_client::WorkflowCancelOptions::default());
            asked.await.expect("the server takes the cancel request");
        }
        Meets::Timers => {
            // The task came ahead of the deadline, and 2 seconds behind it both timers have fired.
            let accepted = course.case.accepted(id, until).await;
            let early = SystemTime::now() < accepted + duty;
            assert!(early, "the last task came behind the duty's deadline");
            let fired = duty + Duration::from_secs(2);
            course.case.sleep_behind_start(id, fired, until).await;
        }
    }
    // The server holds back what came: the history stands as it stood.
    let held = course.case.history(id).await;
    assert_eq!(held.len(), ahead.len(), "{:#?}", list::rows(&held));
    if again {
        hold.pass();
        hold.reached(2, course.until).await;
    } else {
        hold.open();
    }
    Met {
        hold,
        course,
        ahead: ahead.len(),
        answers,
        transfer,
    }
}

/// An update whose last task met something, as [`the_last_task_meets`] left it.
struct Met {
    /// The hold of the workflow's worker, open unless the case asked for the next try.
    hold: Arc<Hold>,
    course: Course,
    /// The history's length at the hold.
    ahead: usize,
    /// The read-out's answers ahead of the read's end.
    answers: Value,
    /// The `transfer` that waits for its outcome, where the case sent one.
    transfer: Option<Process>,
}

/// Starts the transfer to `to` at `expect` and returns it once the server holds its update, by
/// the update's id as `transfer` names it.
async fn admitted(course: &Course, to: &str, expect: u64) -> Process {
    use temporalio_common::protos::temporal::api::common::v1::WorkflowExecution;
    use temporalio_common::protos::temporal::api::update::v1::UpdateRef;
    use temporalio_common::protos::temporal::api::workflowservice::v1::PollWorkflowExecutionUpdateRequest;

    let transfer = course.case.transfer(course.id, to, expect);
    let asked = PollWorkflowExecutionUpdateRequest {
        namespace: course.case.namespace.clone(),
        update_ref: Some(UpdateRef {
            workflow_execution: Some(WorkflowExecution {
                workflow_id: course.id.to_owned(),
                run_id: String::new(),
            }),
            update_id: format!("transfer-{expect}-{to}"),
        }),
        identity: "the case".to_owned(),
        wait_policy: None,
    };
    loop {
        let asked = tonic::Request::new(asked.clone());
        let mut client = course.case.client.clone();
        match client.poll_workflow_execution_update(asked).await {
            Ok(_) => return transfer,
            Err(status) if status.code() == tonic::Code::NotFound => {}
            Err(status) => panic!("asking for the transfer's update: {status}"),
        }
        assert!(Instant::now() < course.until, "the server took no transfer");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// Holds what stands behind the last task of `met` once the hold is open: the request ends at 0
/// with the lines of any update that completes behind a move, and the update is completed with
/// the change once, by `kai`'s answer and one reply. The failed tasks of its history are the
/// tries of the last task that `refused` lists, in their order, each refused by the server since
/// what the entry names had come for a run that the try's completion would have ended; the
/// worker's library drops its copy of the run at each, and the try behind the last of them, which
/// has read them all, ends the run by its one command. With none listed the last task ends the
/// run. The closed record holds the versions and the actions of the course, the owner's
/// application `unknown`. Returns that record's read-out, taken ahead of the end of an
/// application that the made applier still holds.
async fn completes_behind_the_hold(met: &mut Met, refused: &[&[EventType]]) -> Value {
    let course = &mut met.course;
    let status = course.request.wait(course.until).await;
    assert!(status.success(), "request ended with {status}");
    let events = course.case.history(course.id).await;
    let rows = list::rows(&events[met.ahead - 3..]);
    println!("{}: from the reply's end on: {rows:#?}", course.id);
    // The one reader of failed tasks passes over those tries alone, and names what stands
    // behind each.
    let passed = failed_tasks(&events, true, Instant::now());
    let tries: Vec<_> = refused.iter().map(|behind| behind.to_vec()).collect();
    assert_eq!(passed, Ok(tries), "{rows:#?}");
    let mut by_hand = Vec::new();
    for behind in refused {
        by_hand.push(EventType::WorkflowTaskFailed);
        by_hand.extend(*behind);
        by_hand.extend([WorkflowTaskScheduled, WorkflowTaskStarted]);
    }
    by_hand.extend([WorkflowTaskCompleted, EventType::WorkflowExecutionCompleted]);
    assert_eq!(kinds(&events[met.ahead..]), by_hand, "{rows:#?}");
    let reply = ActivityDefinition::name(&Activities::reply);
    let replies = events.iter().filter(|event| schedules(event, reply));
    assert_eq!(
        replies.count(),
        1,
        "the replies that the workflow asked for"
    );
    let once = format!("{DASHBOARD}{}\n", line(course.id));
    assert_eq!(course.case.dashboard(), once);
    let result = course.case.result(course.id);
    let by_hand = (Outcome::Completed, Some("kai"));
    assert_eq!((result.outcome, result.answered_by.as_deref()), by_hand);
    // The waiting `request` says what it says of any update that completes behind a move.
    let at = course.case.path("result.json");
    let said = format!(
        "request {}: completed; result {}\n",
        course.id,
        at.display()
    );
    assert_eq!(course.case.out("request"), said);
    let lines = course.case.log("request");
    assert_eq!(lines.lines().count(), 2, "{lines}");
    let out = course.told().await;
    // The closed record, by hand from the course: the owner's application, left to run at the
    // transfer, stays `unknown` whatever its end was and wherever it came.
    let moved = owned(&[(1, "ada", "accepted"), (2, "kai", "transfer")]);
    assert_eq!((&out["state"], versions(&out)), (&"closed".into(), moved));
    let actions = out["actions"].as_array().expect("the actions").iter();
    let actions: Vec<_> = actions
        .map(|action| (action["kind"].as_str(), action["outcome"].as_str()))
        .collect();
    let by_hand = [
        ("apply", "unknown"),
        ("install", "completed"),
        ("verify", "failed"),
        ("apply", "completed"),
        ("verify", "completed"),
    ];
    let by_hand = by_hand.map(|(kind, outcome)| (Some(kind), Some(outcome)));
    assert_eq!(actions, by_hand, "{out}");
    course.go("go-first");
    out
}

/// The moment of the hosted failure of `a_counted_answer_stays_counted_behind_a_transfer_refused_
/// at_the_door`, by construction: the end of the first holder's application, which the record
/// left to run, reaches the server while the last task is in a worker's hands. The server refuses
/// that task, and its next try waits at the hold: the run is open behind a refused task, which
/// fails a case whose bound has come and none ahead of it. Once that try has ended the run, the
/// file's own rule for an update that completes, `completes_by`, holds as in each case that
/// closes by it: no task of the update failed. Rejects a reader of failed tasks that fails on
/// every one, which the hosted run met, and one that passes over a refused try while the task
/// behind it has ended no run.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_end_left_to_run_that_meets_the_last_task_fails_no_task() {
    let mut met = the_last_task_meets("joined-end", Meets::End, true).await;
    let open = met.course.case.history("joined-end").await;
    let at_the_bound = failed_tasks(&open, false, Instant::now());
    let refused = |failed: &String| failed.contains("WORKFLOW_TASK_FAILED_CAUSE_UNHANDLED_COMMAND");
    let named = at_the_bound.as_ref().is_err_and(refused);
    assert!(named, "an open run behind a refused task: {at_the_bound:?}");
    assert_eq!(failed_tasks(&open, false, met.course.until), Ok(vec![]));
    met.hold.open();
    met.course.completes_by("kai").await;
}

/// The same moment, with what stands behind it: the server refuses the last task once, with the
/// start and the end of the first application, the one that the owner's answer opened, behind
/// the refusal, and the update completes at the next try with nothing lost and nothing twice.
/// The holder and the answers read as they read ahead of the read's end.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_update_completes_behind_a_last_task_refused_over_an_end_left_to_run() {
    let mut met = the_last_task_meets("joined-refused", Meets::End, false).await;
    let behind = [EventType::ActivityTaskStarted, ActivityTaskFailed];
    let out = completes_behind_the_hold(&mut met, &[&behind]).await;
    assert_eq!(
        (&out["holder"], &out["answers"]),
        (&"kai".into(), &met.answers)
    );
    let events = met.course.case.history(met.course.id).await;
    let apply = ActivityDefinition::name(&Activities::apply);
    let first = events.iter().find(|event| schedules(event, apply));
    let first = first.expect("the owner's application").event_id;
    let ended = match &events[met.ahead + 2].attributes {
        Some(Attributes::ActivityTaskFailedEventAttributes(failed)) => failed.scheduled_event_id,
        other => panic!("no failed activity behind the refusal: {other:?}"),
    };
    assert_eq!(ended, first, "the activity that ended behind the refusal");
}

/// Holds that the closed record keeps `kai`'s late answer: behind the answers that stood ahead
/// of the read's end, whole, stands one more, which the closed duty refused under version 2.
fn kept_refused(out: &Value, ahead: &Value) {
    let by_hand = [("ada", "counted"), ("kai", "counted"), ("kai", "refused")];
    let by_hand = by_hand.map(|(name, state)| (name.to_owned(), state.to_owned()));
    assert_eq!(answers(out), by_hand, "{out}");
    let (first, second, late) = (&out["answers"][0], &out["answers"][1], &out["answers"][2]);
    assert_eq!((first, second), (&ahead[0], &ahead[1]), "{out}");
    let read = (&late["version"], &late["reason"]);
    assert_eq!(read, (&2.into(), &"the duty is closed".into()), "{out}");
}

/// An answer that reaches the server while the last task is in a worker's hands has that task
/// refused once; the next try reads it, and the closed duty refuses it and keeps it, behind the
/// reply and ahead of the run's end.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_answer_that_meets_the_last_task_is_kept_refused_by_the_closed_duty() {
    let mut met = the_last_task_meets("joined-answer", Meets::Answer, false).await;
    let out = completes_behind_the_hold(&mut met, &[&[WorkflowExecutionSignaled]]).await;
    kept_refused(&out, &met.answers);
    println!("joined-answer: the answers read out: {}", out["answers"]);
}

/// A transfer that reaches the server while the last task is in a worker's hands fails no task:
/// the pinned server ends the run under it, and its command says at status 1 that the update has
/// ended and that it moved nothing.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_transfer_that_meets_the_last_task_is_told_the_updates_end() {
    let mut met = the_last_task_meets("joined-moved", Meets::Transfer, false).await;
    let mut transfer = met.transfer.take().expect("the transfer");
    let status = transfer.wait(met.course.until).await;
    let said = met.course.case.said("noor");
    let out = completes_behind_the_hold(&mut met, &[]).await;
    assert_eq!(
        (&out["holder"], &out["answers"]),
        (&"kai".into(), &met.answers)
    );
    let ended = said.contains("the update has ended by its reply, and the transfer moved nothing");
    assert!(status.code() == Some(1) && ended, "{status:?}: {said}");
}

/// Answers refuse the last task once. The first answer has the last task refused, and a second
/// one reaches the server while the next try is in a worker's hands: the pinned server refuses
/// that call itself, as one to a run that is closing, and keeps nothing of it, so the try ends the
/// run and the record holds the first answer alone. The words are the server's own, as its HTTP
/// API gave them to a call with no client library between.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_answer_at_the_next_try_of_a_refused_last_task_is_refused_by_the_server() {
    use temporalio_client::{RetryOptions, RpcOptions, WorkflowSignalOptions};
    use temporalio_common::data_converters::RawValue;
    use temporalio_common::protos::temporal::api::common::v1::Payload;

    let id = "joined-again";
    let mut met = the_last_task_meets(id, Meets::Answer, true).await;
    let once = RpcOptions::builder()
        .retry_options(RetryOptions::no_retries())
        .build();
    let options = WorkflowSignalOptions::builder().rpc_options(once).build();
    let answer = RawValue::new(vec![Payload {
        metadata: [("encoding".to_owned(), b"json/plain".to_vec())].into(),
        data: br#"{"name":"kai","authority":2}"#.to_vec(),
        ..Default::default()
    }]);
    let handle = met
        .course
        .case
        .client
        .get_workflow_handle::<TargetUpdate>(id);
    let sent = handle.signal(TargetUpdate::answer, answer, options);
    let refused = match sent.await {
        Err(WorkflowInteractionError::Rpc(status)) => status,
        other => panic!("the server took the second answer: {other:?}"),
    };
    let closing = "workflow operation can not be applied because workflow is closing";
    let told = (refused.code(), refused.message());
    assert_eq!(told, (tonic::Code::ResourceExhausted, closing));
    met.hold.open();
    let out = completes_behind_the_hold(&mut met, &[&[WorkflowExecutionSignaled]]).await;
    kept_refused(&out, &met.answers);
}

/// The duty's deadline comes while the last task is in a worker's hands, and its two timers
/// fire: the server refuses the task once over them, and the next try, at a time behind that
/// deadline, ends the run as the first would have.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn timers_that_fire_in_the_last_task_have_it_refused_once() {
    let mut met = the_last_task_meets("joined-timers", Meets::Timers, false).await;
    let out = completes_behind_the_hold(&mut met, &[&[TimerFired, TimerFired]]).await;
    assert_eq!(
        (&out["holder"], &out["answers"]),
        (&"kai".into(), &met.answers)
    );
}

/// A cancel request reaches the server while the last task is in a worker's hands: the task is
/// refused once, the next try reads the request over a closed duty, which passes it over, and the
/// run ends completed with the result that stood.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_cancel_request_that_meets_the_last_task_changes_nothing() {
    let mut met = the_last_task_meets("joined-cancel", Meets::Cancel, false).await;
    let asked = [EventType::WorkflowExecutionCancelRequested];
    let out = completes_behind_the_hold(&mut met, &[&asked]).await;
    assert_eq!(
        (&out["holder"], &out["answers"]),
        (&"kai".into(), &met.answers)
    );
    let status = met.course.case.status(met.course.id).await;
    assert_eq!(status, WorkflowExecutionStatus::Completed);
}

/// Two tries of the last task are refused in a row: the first over an answer, and the second
/// over the end of the first holder's application, which reaches the server while that second
/// try is in a worker's hands, where the server still takes an activity's end. The third try
/// ends the run with nothing lost. Rejects a reader of a history's failed tasks that passes over
/// one refused try of the last task and fails on the next.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_update_completes_behind_two_refused_tries_of_its_last_task() {
    let id = "joined-twice";
    let mut met = the_last_task_meets(id, Meets::Answer, true).await;
    let apply = ActivityDefinition::name(&Activities::apply);
    met.course.go("go-first");
    while attempt(&met.course.case, id, apply).await.is_some() {
        let late = "the application did not end";
        assert!(Instant::now() < met.course.until, "{late}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    met.hold.open();
    let ended = [EventType::ActivityTaskStarted, ActivityTaskFailed];
    let tries: [&[EventType]; 2] = [&[WorkflowExecutionSignaled], &ended];
    let out = completes_behind_the_hold(&mut met, &tries).await;
    kept_refused(&out, &met.answers);
}
