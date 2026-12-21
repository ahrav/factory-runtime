//! The dashboard update as one Temporal workflow: the assignment with its handoff, the
//! application, the verification and the reply.
//!
//! The workflow is the driver of the update's record ([`crate::update::record`]): between its
//! tasks its state is the record, which the transition function alone changes. It starts what
//! the record keeps open, hands each answer and each end to the record with the task's time,
//! and waits for nothing else. Every wait, retry and timeout is Temporal's: each wait is a timer
//! or an activity that the record names, and only the methods of [`Activities`] touch files and
//! processes. A query, `record`, reads the record out whole and changes nothing.
//!
//! Both deadlines run from the workflow's start as the engine recorded it, so they include the
//! wait for a worker to take the first task.
//!
//! A completion that reaches the workflow in one task with the deadline's timer counts as behind the deadline.
//! An answer counts by the task that takes it, with a handoff that is due made first.
//!
//! Every activity is tried by the engine with no count of attempts, within the deadline that
//! bounds it ([`Record::bound`]): the owner's laying to the duty's deadline, the successor's,
//! the application and the verification to the request's; the reply, whose equal retry counts
//! as written, has no bound. A failure that every attempt would meet ends an activity at once:
//! a refusal of the request's rules, an entry that stands at a publication's name, a link where
//! the runtime expects its directory, a command that cannot start, and an applier that started,
//! so that one update starts its applier at most once; and another's hold on the result's path,
//! or an entry at that path behind the take of a laying or an application, so that at one result
//! path at most one update lays, applies and writes. A system error on the runtime's own
//! files, a start refused for want of a resource, and a verifier that did not judge no (it wrote
//! no evidence, was stopped at its limit, or passed and its end did not reach the engine) are
//! tried again; a verifier whose run's mark reads an exit above 0 beside its evidence judged no,
//! and is run up to three times. Where the
//! engine ends an activity's tries at its bound, the driver hands the record no end: the timer
//! of that bound ends the stage or the owner's turn. An action that the record no longer names
//! is left to run to its bound, and its end counts for nothing.
//!
//! An applier's or a verifier's command runs up to its limit of 60 seconds, at which the worker
//! kills its process group; its attempt has 70 seconds, as the engine counts from the attempt's
//! dispatch and the runner from the command's start. The syncs behind a command have no bound of
//! their own.

mod activities;

pub use activities::Activities;

use std::error::Error;
use std::future::{poll_fn, Future};
use std::pin::{pin, Pin};
use std::task::Poll;
use std::time::{Duration, SystemTime};

use serde::de::DeserializeOwned;
use temporalio_common::error::IncomingError;
use temporalio_common::RetryPolicy;
use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::{
    ActivityCloseTimeouts, ActivityExecutionError, ActivityOptions, ApplicationFailure, RetryState,
    SyncWorkflowContext, WaitConditionOptions, WorkflowCancellationToken, WorkflowContext,
    WorkflowContextView, WorkflowResult,
};

use crate::update::record::{self, Event, Open, Record};
use crate::update::{Request, RequestFile};
use activities::{Assignment, Reply};

/// The task queue on which the worker polls and the command starts the workflow.
pub const TASK_QUEUE: &str = "factory-runtime-dashboard-update";

/// A working value: how long the applier's or the verifier's command may run, counted from its
/// start; the runner stops it there.
const COMMAND_LIMIT: Duration = Duration::from_secs(60);
/// A working value: how long one attempt of an activity may run, counted by the engine from the
/// attempt's dispatch.
const ATTEMPT: Duration = Duration::from_secs(60);
/// A working value: an attempt of the application or the verification, its command's limit and
/// 10 seconds for the steps ahead of the start and behind the end.
const COMMAND_ATTEMPT: Duration = COMMAND_LIMIT.saturating_add(Duration::from_secs(10));
/// Working values: the engine's wait ahead of the first retry of an activity, which doubles at
/// each further retry up to `RETRY_CAP`.
const FIRST_RETRY: Duration = Duration::from_secs(1);
const RETRY_CAP: Duration = Duration::from_secs(30);

/// One dashboard update. Its id is the request's.
#[workflow]
pub struct DashboardUpdate {
    /// The update's record, or the reader's refusal of the workflow's input.
    record: Result<Record, String>,
    /// The answers that reached the task in progress, in the order of their arrival. The task's
    /// poll hands them to the record behind the task's other events, so the list is empty at
    /// every wait and holds nothing across one.
    answers: Vec<String>,
}

/// The end of something the driver started, as the record's event; the reply's failure ends the
/// workflow.
type Pending<'a> = Pin<Box<dyn Future<Output = WorkflowResult<Event>> + 'a>>;

#[workflow_methods]
impl DashboardUpdate {
    /// Reads its input, the request's file, by the one reader in the workflow's first task, and
    /// accepts the request at the workflow's start time.
    #[init]
    pub fn new(ctx: &WorkflowContextView, file: RequestFile) -> Self {
        let accepted = |request| match ctx.start_time() {
            Some(at) => Ok(Record::accept(request, at)),
            None => Err("the engine recorded no start time for the update".to_owned()),
        };
        DashboardUpdate {
            record: Request::parse(file)
                .map_err(|e| e.to_string())
                .and_then(accepted),
            answers: Vec::new(),
        }
    }

    /// Drives the record until it keeps nothing open: the reply is sent also where the request's
    /// deadline passed. Where the reader refused the request's file, the workflow fails with the
    /// reader's message before any activity starts.
    #[run]
    pub async fn run(ctx: &mut WorkflowContext<Self>) -> WorkflowResult<()> {
        let ctx = &*ctx;
        if let Some(refused) = ctx.state(|s| s.record.as_ref().err().cloned()) {
            return Err(ApplicationFailure::new(refused).into());
        }
        let mut started = Vec::new();
        let mut waiting = Vec::new();
        loop {
            if !start(ctx, &mut started, &mut waiting)? {
                return Ok(());
            }
            let ends = next_task(ctx, &mut waiting).await;
            let mut events = Vec::with_capacity(ends.len());
            let mut unreplied = None;
            for end in ends {
                events.push(end.unwrap_or_else(|error| {
                    unreplied = Some(error);
                    Event::Replied { ok: false }
                }));
            }
            let at = now(ctx)?;
            update(ctx, |record| record::task(record, events, at));
            if let Some(error) = unreplied {
                return Err(error);
            }
        }
    }

    /// Takes an answer; the task's poll hands it to the record, which judges it.
    #[signal]
    pub fn answer(&mut self, _ctx: &mut SyncWorkflowContext<Self>, name: String) {
        self.answers.push(name);
    }

    /// The record as it stands, read out whole; it reads the record alone and changes nothing.
    /// Where the reader refused the request's file, it ends with the reader's message.
    #[query]
    pub fn record(
        &self,
        _ctx: &WorkflowContextView,
    ) -> Result<String, Box<dyn Error + Send + Sync>> {
        match &self.record {
            Ok(record) => Ok(record.read_out()),
            Err(refused) => Err(refused.clone().into()),
        }
    }
}

/// The workflow's time at the task in progress.
fn now(ctx: &WorkflowContext<DashboardUpdate>) -> WorkflowResult<SystemTime> {
    ctx.workflow_time()
        .ok_or_else(|| ApplicationFailure::new("the engine gave the task no time").into())
}

/// Changes the record by `change`, which the transition function makes.
fn update(ctx: &WorkflowContext<DashboardUpdate>, change: impl FnOnce(Record) -> Record) {
    ctx.state_mut(|s| {
        if let Ok(record) = &s.record {
            s.record = Ok(change(record.clone()));
        }
    });
}

/// Starts what the record names and the driver has not started, in the order the record names
/// it, stops waiting for what the record no longer names, and returns whether the record keeps
/// anything open. A timer whose due moment the task's time has reached starts nothing: its end
/// goes to the record at once, ahead of anything named behind it, so a deadline spent at the
/// first task arms no timer and a stage it ends starts no activity.
fn start<'a>(
    ctx: &'a WorkflowContext<DashboardUpdate>,
    started: &mut Vec<Open>,
    waiting: &mut Vec<(Open, Pending<'a>)>,
) -> WorkflowResult<bool> {
    let at = now(ctx)?;
    'named: loop {
        let Some((named, file)) = ctx.state(|s| {
            let record = s.record.as_ref().ok()?;
            Some((record::open(record), record.request().file().clone()))
        }) else {
            return Ok(false);
        };
        for action in &named {
            if started.contains(action) {
                continue;
            }
            started.push(action.clone());
            match action {
                Open::Timer { deadline, due } if *due <= at => {
                    let event = Event::Due(*deadline);
                    update(ctx, |record| record::transition(record, &event, at));
                    continue 'named;
                }
                Open::Answer => {}
                _ => waiting.push((action.clone(), begin(ctx, &file, action, at))),
            }
        }
        waiting.retain(|(action, _)| named.contains(action));
        return Ok(!named.is_empty());
    }
}

/// Waits for the next task's events: the answers that reached it and every end that is ready.
/// The wait for answers takes a token of its own, so a cancel request reaches the record as the
/// cancelled timers' and activities' ends, as it reached the first increment's workflow.
async fn next_task(
    ctx: &WorkflowContext<DashboardUpdate>,
    waiting: &mut Vec<(Open, Pending<'_>)>,
) -> Vec<WorkflowResult<Event>> {
    let detached = WorkflowCancellationToken::new();
    let options = WaitConditionOptions::builder()
        .cancellation_token(detached)
        .build();
    let mut answered = pin!(ctx.wait_condition_with_options(|s| !s.answers.is_empty(), options));
    poll_fn(|cx| {
        let mut ends = Vec::new();
        if answered.as_mut().poll(cx).is_ready() {
            let names = ctx.state_mut(|s| std::mem::take(&mut s.answers));
            ends.extend(names.into_iter().map(|name| Ok(Event::Answer(name))));
        }
        waiting.retain_mut(|(_, end)| match end.as_mut().poll(cx) {
            Poll::Ready(end) => {
                ends.push(end);
                false
            }
            Poll::Pending => true,
        });
        if ends.is_empty() {
            // The task's poll emptied the answers it brought, so the workflow waits with the
            // record alone.
            debug_assert!(
                ctx.state(|s| s.answers.is_empty()),
                "answers wait across a wait"
            );
            Poll::Pending
        } else {
            Poll::Ready(ends)
        }
    })
    .await
}

/// Starts `action` at the task's time `at` on the request's `file`, and returns its end as the
/// record's event. An activity that ended for good ends as failed; the reply's failure stays an
/// error, which ends the workflow. An activity whose tries the engine ended at its bound hands
/// the record no end, and neither does one whose bound has come at `at`, which starts nothing, as
/// a timeout of 0 would read as none: the timer of that bound, which the record names beside it,
/// ends the stage or the owner's turn.
fn begin<'a>(
    ctx: &'a WorkflowContext<DashboardUpdate>,
    file: &RequestFile,
    action: &Open,
    at: SystemTime,
) -> Pending<'a> {
    let file = file.clone();
    let bound = ctx.state(|s| s.record.as_ref().ok()?.bound(action));
    if bound.is_some_and(|due| due <= at) {
        return Box::pin(std::future::pending());
    }
    let options_at = |attempt| options(attempt, bound, at);
    match action.clone() {
        Open::Timer { deadline, due } => {
            let fired = ctx.timer(due.duration_since(at).unwrap_or_default());
            Box::pin(async move {
                fired.await;
                Ok(Event::Due(deadline))
            })
        }
        Open::Lay(name) => {
            let input = Assignment {
                file,
                name: name.clone(),
            };
            let laid = ctx.execute_activity(Activities::assign, input, options_at(ATTEMPT));
            Box::pin(async move {
                let ok = handed(laid.await).await.is_ok();
                Ok(Event::Laid { name, ok })
            })
        }
        Open::Apply => {
            let options = options_at(COMMAND_ATTEMPT);
            let applied = ctx.execute_activity(Activities::apply, file, options);
            Box::pin(async move {
                let ended = handed(applied.await).await.map_err(|e| reported(&e));
                Ok(Event::Applied(ended))
            })
        }
        Open::Verify => {
            let options = options_at(COMMAND_ATTEMPT);
            let verified = ctx.execute_activity(Activities::verify, file, options);
            Box::pin(async move {
                let ended = handed(verified.await).await.map_err(|e| reported(&e));
                Ok(Event::Verified(ended))
            })
        }
        Open::Reply { answered_by, ended } => {
            let reply = Reply {
                file,
                answered_by,
                ended,
            };
            let replied = ctx.execute_activity(Activities::reply, reply, options_at(ATTEMPT));
            Box::pin(async move {
                replied.await?;
                Ok(Event::Replied { ok: true })
            })
        }
        Open::Answer => Box::pin(std::future::pending()),
    }
}

/// The end of an activity as the driver hands it to the record: none where the engine ended its
/// tries at the activity's bound, whose timer the record names beside it. The server reports that
/// end with the retry state `Timeout`, as the pinned server 1.32 does also for an attempt still
/// queued or running at the bound. An end at a count of attempts, which only a history of an
/// earlier build holds, stays the failure it was.
async fn handed<T>(
    end: Result<T, ActivityExecutionError>,
) -> Result<T, Box<ActivityExecutionError>> {
    match end {
        Err(ActivityExecutionError::Failed(failed))
            if failed.retry_state() == RetryState::Timeout =>
        {
            std::future::pending().await
        }
        end => end.map_err(Box::new),
    }
}

/// `reported` reads what the final attempt's application failure details carry: the evidence
/// path, or what the verifier's evidence states.
fn reported<T: DeserializeOwned + 'static>(error: &ActivityExecutionError) -> Option<T> {
    match error.cause()? {
        IncomingError::Application(failure) => failure.details::<T>().ok().flatten(),
        _ => None,
    }
}

/// The options of every activity, the one place of its retries: an attempt asks for `attempt`;
/// the engine tries again with no count of attempts, 1 second behind the first and twice as long
/// behind each later one, up to 30 seconds; and where the record names a `bound`, the
/// schedule-to-close timeout is the time from the task's time `at` to it, which ends the tries
/// and cuts an attempt's timeout to what is left, so that the engine schedules no attempt behind
/// that timeout. The server starts the activity timeout when the worker completes the workflow task
/// that schedules the activity. The activity timeout can therefore expire after `bound`; the
/// record's timer ends the stage at `bound`.
fn options(attempt: Duration, bound: Option<SystemTime>, at: SystemTime) -> ActivityOptions {
    let close = match bound {
        Some(due) => ActivityCloseTimeouts::ScheduleAndStartToClose {
            schedule_to_close: due.duration_since(at).unwrap_or_default(),
            start_to_close: attempt,
        },
        None => ActivityCloseTimeouts::StartToClose(attempt),
    };
    let retries = RetryPolicy::builder()
        .initial_interval(FIRST_RETRY)
        .backoff_coefficient(2.0)
        .maximum_interval(RETRY_CAP)
        .build();
    ActivityOptions::with_close_timeouts(close)
        .retry_policy(retries)
        .build()
}
