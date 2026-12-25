//! What reaches the driver in one workflow task. The first increment's cases send each answer
//! into a task of its own, and none lets an answer meet a timer that fired, so they pass a driver
//! that keeps one answer of a task, one that hands a task's answers to the record ahead of its
//! timers or with the time of an earlier task, and one that starts again what it started or
//! cancels a timer that the record no longer names. Each case here withholds or stops the worker, so that
//! the server holds several events for the next task.

use super::*;

/// The update's history as the server holds it.
pub(super) async fn history(case: &Case, id: &str) -> Vec<HistoryEvent> {
    case.client
        .get_workflow_handle::<TargetUpdate>(id)
        .fetch_history(WorkflowFetchHistoryOptions::default())
        .into_events()
        .await
        .unwrap_or_else(|e| panic!("{id}: read the workflow's history: {e}"))
}

pub(super) fn count(events: &[HistoryEvent], kind: EventType) -> usize {
    let of_kind = |event: &&HistoryEvent| event.event_type() == kind;
    events.iter().filter(of_kind).count()
}

/// The options of each start of `activity` in the history, as the engine recorded them.
#[derive(Debug)]
pub(super) struct Start {
    /// When the task that scheduled it started, the workflow's time at that task.
    pub(super) task_at: Duration,
    /// The seconds one attempt may run, and the whole tries where they are bound.
    pub(super) attempt: Option<Duration>,
    pub(super) bound: Option<Duration>,
    /// The longest silence between two heartbeats, where the attempt has a heartbeat timeout.
    pub(super) heartbeat: Option<Duration>,
    /// The retry policy: its count of attempts (0 for none), the first interval, its growth and
    /// its cap.
    pub(super) attempts: i32,
    pub(super) spacing: (Option<Duration>, f64, Option<Duration>),
}

pub(super) fn starts(events: &[HistoryEvent], activity: &str) -> Vec<Start> {
    macro_rules! seconds {
        ($d:expr) => {
            $d.as_ref()
                .map(|d| Duration::new(d.seconds as u64, d.nanos as u32))
        };
    }
    let at = |event: &HistoryEvent| seconds!(event.event_time).expect("an event's time");
    let mut task_at = Duration::ZERO;
    let mut found = Vec::new();
    for event in events {
        if event.event_type() == EventType::WorkflowTaskStarted {
            task_at = at(event);
        }
        if let Some(Attributes::ActivityTaskScheduledEventAttributes(scheduled)) = &event.attributes
        {
            if !schedules(event, activity) {
                continue;
            }
            let policy = scheduled.retry_policy.clone().unwrap_or_default();
            found.push(Start {
                task_at,
                attempt: seconds!(scheduled.start_to_close_timeout),
                // The engine records a timeout that is not set as 0.
                bound: seconds!(scheduled.schedule_to_close_timeout).filter(|d| !d.is_zero()),
                heartbeat: seconds!(scheduled.heartbeat_timeout).filter(|d| !d.is_zero()),
                attempts: policy.maximum_attempts,
                spacing: (
                    seconds!(policy.initial_interval),
                    policy.backoff_coefficient,
                    seconds!(policy.maximum_interval),
                ),
            });
        }
    }
    found
}

/// Waits until the worker has read the end of a laying and the history ends on a completed task, so
/// that the worker holds no task, and fails the case where that comes behind `until`.
pub(super) async fn at_rest(case: &Case, id: &str, until: Instant) {
    loop {
        let events = history(case, id).await;
        let last = events.last().map(HistoryEvent::event_type);
        let laid = count(&events, EventType::ActivityTaskCompleted) > 0;
        if laid && last == Some(EventType::WorkflowTaskCompleted) {
            return;
        }
        assert!(Instant::now() < until, "the worker read no laying in time");
        tokio::time::sleep(POLL).await;
    }
}

/// Waits until the update is [`at_rest`], then stops the worker by SIGTERM and waits for its end.
/// The case fails where either comes behind `until`.
pub(super) async fn stop_idle_worker(case: &mut Case, id: &str, until: Instant) {
    case.accepted(id, until).await;
    at_rest(case, id, until).await;
    let mut worker = case.worker.take().expect("the case's worker");
    worker.terminate();
    let ended = worker.wait(until).await;
    assert!(ended.success(), "the worker ended with {ended}");
}

/// Waits for the update's history to hold `timers` fired timers, and fails the case where it
/// does not at `until`. With the worker stopped, no task has read them.
async fn fired(case: &Case, id: &str, timers: usize, until: Instant) {
    while count(&history(case, id).await, EventType::TimerFired) < timers {
        assert!(
            Instant::now() < until,
            "{timers} timers did not fire in time"
        );
        tokio::time::sleep(POLL).await;
    }
}

/// Whether one task holds the answer and the timer that fired last: no task started between the
/// history's last signal and its last fired timer.
fn answer_and_timer_in_one_task(events: &[HistoryEvent]) -> bool {
    let last = |kind| {
        let of_kind = |event: &HistoryEvent| event.event_type() == kind;
        events.iter().rposition(of_kind).expect("the event's kind")
    };
    let fired = last(EventType::TimerFired);
    let answered = last(EventType::WorkflowExecutionSignaled);
    count(
        &events[fired.min(answered)..fired.max(answered)],
        EventType::WorkflowTaskStarted,
    ) == 0
}

/// Three answers wait with the start, the owner's between a stranger's and the successor's, and
/// the worker starts ahead of the duty's deadline. The first is the holder's alone among them, so
/// the update completes in the owner's name, with the owner's instruction laid in that first
/// task; the record names two timers and four activities on the way, and the history starts each
/// once, under deadlines that leave each attempt its time, the duty's of 70 seconds and the
/// request's of 120: 60 seconds an attempt, the laying's and the reply's under the heartbeat
/// timeout of 3 seconds; one engine attempt of the application and of the
/// read, whose attempts the record counts; no count of attempts and one spacing, 1 second
/// doubling to 30, for the laying and the reply, the laying's tries bound to the duty's deadline,
/// counted from the task that starts it, and none for the reply. Rejects a driver that keeps the
/// first or the last answer of a task, one whose signal hands its answer to the record ahead of
/// the record's first actions, which lays no instruction, one that starts a named action again in
/// a later step, one that cancels the duty's timer in the task that started it, which leaves one
/// timer in the history, an activity started under another bound or count of attempts, a bound
/// counted from another moment than the record's, and a laying whose attempt asks for another
/// time than 60 seconds, which a duty's deadline of 20 seconds cut to itself and hid. The applier
/// waits for the instruction to stand ([`super::held_path::laid_first`]), so that the reply comes
/// behind the laying's look at the result's path.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn the_owners_answer_among_three_in_the_first_task_counts_and_each_action_starts_once() {
    let id = "three-answers";
    let applier = super::held_path::laid_first("exec sh apply.sh \"$1\" \"$2\"\n");
    let mut case = Case::without_worker(Some(&request(id, 70, 120)), Some(&applier)).await;
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.accepted(id, until).await;
    for name in ["noor", "ada", "lin"] {
        assert!(case.answer(id, name, until).await.success());
    }
    assert!(
        started.elapsed() < duty,
        "the answers went out behind the duty's deadline"
    );
    case.start_worker();
    let status = request.wait(until).await;

    assert!(status.success(), "request ended with {status}");
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("ada"));
    assert_eq!(case.assignments(), ["ada/three-answers.md"]);
    let events = history(&case, id).await;
    let first_task = events
        .iter()
        .position(|event| event.event_type() == EventType::WorkflowTaskStarted)
        .expect("the history holds a task");
    let waited = count(&events[..first_task], EventType::WorkflowExecutionSignaled);
    assert_eq!(waited, 3, "an answer came behind the first task's start");
    let timers = count(&events, EventType::TimerStarted);
    assert_eq!(
        timers, 2,
        "the two deadlines' timers did not start once each"
    );
    let accepted = case.accepted(id, until).await;
    let since = |at: SystemTime| at.duration_since(SystemTime::UNIX_EPOCH).expect("a time");
    let duty_due = since(accepted + duty);
    let spacing = (
        Some(Duration::from_secs(1)),
        2.0,
        Some(Duration::from_secs(30)),
    );
    let attempt = Some(Duration::from_secs(60));
    let writes = [
        (
            ActivityDefinition::name(&Activities::assign),
            Some(duty_due),
        ),
        (ActivityDefinition::name(&Activities::reply), None),
    ];
    for (activity, due) in writes {
        let started = starts(&events, activity);
        let [start] = started.as_slice() else {
            panic!("{activity} did not start once: {started:?}");
        };
        let options = (
            start.attempt,
            start.heartbeat,
            start.attempts,
            start.spacing,
        );
        // Each bound is longer than its attempt, so the engine cuts no attempt's timeout to it.
        let asked = (attempt, Some(Duration::from_secs(3)), 0, spacing);
        assert_eq!(options, asked, "{activity}: {start:?}");
        let ends = start.bound.map(|bound| start.task_at + bound);
        assert_eq!(ends, due, "{activity}: {start:?}");
    }
    for activity in [
        ActivityDefinition::name(&Activities::apply),
        ActivityDefinition::name(&Activities::verify),
    ] {
        let started = starts(&events, activity);
        let options: Vec<_> = started.iter().map(|s| (s.attempt, s.attempts)).collect();
        assert_eq!(
            options,
            [(attempt, 1)],
            "{activity} did not start once under its options"
        );
    }
}

/// The owner's answer in the task of the duty's timer: the worker is stopped behind the owner's
/// instruction, the owner answers ahead of the duty's deadline with no worker, the duty's timer
/// fires, and a second worker's first task holds the answer and the fired timer. The answer
/// counts for nothing: no application starts behind it, the successor's instruction is laid, and
/// the successor's answer completes the update, with the request's timer left to run behind the
/// result. Rejects a driver that hands a task's events to the record with the time of the task
/// that began the wait, which takes the owner's answer, one that reads the worker's clock, whose
/// second worker completes no task, and one that cancels a timer once the record names it no
/// longer.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn the_owners_answer_in_the_task_of_the_fired_duty_timer_counts_for_nothing() {
    let id = "answer-at-handoff";
    let mut case = Case::new(Some(&request(id, 4, 30)), None).await;
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    stop_idle_worker(&mut case, id, started + duty).await;
    assert!(case.answer(id, "ada", until).await.success());
    assert!(
        started.elapsed() < duty,
        "the owner's answer went out behind the duty's deadline"
    );
    fired(&case, id, 1, until).await;
    case.start_worker();
    assert!(
        !case.applied_by_signal(id, 1, until).await,
        "the owner's answer in the task of the duty's timer started a stage"
    );
    assert!(
        answer_and_timer_in_one_task(&history(&case, id).await),
        "the owner's answer and the duty's timer reached two tasks"
    );
    case.wait_for("assignments/lin/answer-at-handoff.md", until)
        .await;
    assert!(case.answer(id, "lin", until).await.success());
    let status = request.wait(until).await;

    assert!(status.success(), "request ended with {status}");
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("lin"));
    let cancelled = count(&history(&case, id).await, EventType::TimerCanceled);
    assert_eq!(cancelled, 0, "the driver cancelled a timer it had started");
}

/// The holder's answer in the task of the request's timer: the worker is stopped behind the
/// owner's instruction, both timers fire with no worker, the successor answers, and a second
/// worker's first task holds the fired timers and the answer. The answer counts for nothing: the
/// update fails at its assignment in no name, and no application starts. Rejects a driver that
/// hands a task's answers to the record in a step of their own, ahead of the timers of that
/// task, which fails the update at `application` in the successor's name behind a started
/// applier.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_answer_in_the_task_of_the_fired_request_timer_fails_the_assignment() {
    let id = "answer-at-deadline";
    let mut case = Case::new(Some(&request(id, 2, 4)), None).await;
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline + duty;

    stop_idle_worker(&mut case, id, until).await;
    fired(&case, id, 2, until).await;
    assert!(case.answer(id, "lin", until).await.success());
    case.start_worker();
    let status = request.wait(until).await;

    assert!(!status.success(), "request ended with {status}");
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Failed(Stage::Assignment));
    assert_eq!(result.answered_by, None);
    assert!(
        !case.path("runs").exists(),
        "the answer in the deadline's task started a stage"
    );
    assert_eq!(case.dashboard(), DASHBOARD);
    assert!(
        answer_and_timer_in_one_task(&history(&case, id).await),
        "the answer and the request's timer reached two tasks"
    );
}
