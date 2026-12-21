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
//! The application has one attempt: an applier that failed, or that the worker stopped at its
//! attempt's timeout, can have changed the target in part, so a timeout or an applier failure
//! fails the application. Laying an instruction, verifying and replying have three attempts
//! each. An action that the record no longer names is left to run, and its end counts for
//! nothing.
//!
//! The worker kills the process group of an applier or a verifier that runs to its attempt's
//! timeout, so a command that hangs holds its activity slot no longer than that.

mod activities;

pub use activities::Activities;

use std::error::Error;
use std::future::{poll_fn, Future};
use std::pin::{pin, Pin};
use std::task::Poll;
use std::time::{Duration, SystemTime};

use serde::de::DeserializeOwned;
use temporalio_client::errors::{WorkflowInteractionError, WorkflowStartError};
use temporalio_client::{
    Client, WorkflowHandle, WorkflowIdReusePolicy, WorkflowSignalOptions, WorkflowStartOptions,
};
use temporalio_common::error::IncomingError;
use temporalio_common::{HasWorkflowDefinition, RetryPolicy};
use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::{
    ActivityExecutionError, ActivityOptions, ApplicationFailure, SyncWorkflowContext,
    WaitConditionOptions, WorkflowCancellationToken, WorkflowContext, WorkflowContextView,
    WorkflowResult,
};

use crate::update::record::{self, Event, Open, Record};
use crate::update::{Request, RequestFile};
use activities::{Assignment, Reply};

/// The task queue on which the worker polls and the command starts the workflow.
pub const TASK_QUEUE: &str = "factory-runtime-dashboard-update";

/// The handle of an update that [`start`] started.
pub type Started = WorkflowHandle<Client, <DashboardUpdate as HasWorkflowDefinition>::Run>;

/// A working value: how long a worker may hold one of the update's workflow tasks before the
/// engine times the task out and hands it out again. Behind a worker stopped or killed over a
/// task it took, the update waits this long; the engine's default is 10 seconds. A task that a
/// worker takes longer over, as the replay of a long history can, times out as well and is
/// tried again.
const TASK_TIMEOUT: Duration = Duration::from_secs(2);

/// Starts the update of `request` on [`TASK_QUEUE`], under the request's id, refusing an id that
/// ran before. It is the one start of an update: the binary's `request` and the workload of
/// `./bench.sh` both call it, so the workload measures the start the runtime makes.
pub async fn start(client: &Client, request: Request) -> Result<Started, WorkflowStartError> {
    let options = WorkflowStartOptions::new(TASK_QUEUE, request.id())
        .id_reuse_policy(WorkflowIdReusePolicy::RejectDuplicate)
        .task_timeout(TASK_TIMEOUT)
        .build();
    client
        .start_workflow(DashboardUpdate::run, request.file().clone(), options)
        .await
}

/// Sends one answer in the name `name` to the update of the request `id`. It is the one answer:
/// the binary's `answer` and the workload's scripted owner both call it.
pub async fn answer(
    client: &Client,
    id: &str,
    name: String,
) -> Result<(), WorkflowInteractionError> {
    client
        .get_workflow_handle::<DashboardUpdate>(id)
        .signal(
            DashboardUpdate::answer,
            name,
            WorkflowSignalOptions::default(),
        )
        .await
}

/// A working value: how long one attempt of an activity may run. `Activities::apply` and
/// `Activities::verify` stop their command at it, counted from the command's start.
const ACTIVITY_TIMEOUT: Duration = Duration::from_secs(60);
/// `assign`, `verify`, and `reply` share this attempt limit.
const ACTIVITY_ATTEMPTS: u32 = 3;
const APPLY_ATTEMPTS: u32 = 1;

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
            if !start_named(ctx, &mut started, &mut waiting)? {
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
fn start_named<'a>(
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
/// record's event. An activity whose attempts are spent ends as failed; the reply's failure
/// stays an error, which ends the workflow.
fn begin<'a>(
    ctx: &'a WorkflowContext<DashboardUpdate>,
    file: &RequestFile,
    action: &Open,
    at: SystemTime,
) -> Pending<'a> {
    let file = file.clone();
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
            let laid = ctx.execute_activity(Activities::assign, input, options(ACTIVITY_ATTEMPTS));
            Box::pin(async move {
                let ok = laid.await.is_ok();
                Ok(Event::Laid { name, ok })
            })
        }
        Open::Apply => {
            let applied = ctx.execute_activity(Activities::apply, file, options(APPLY_ATTEMPTS));
            Box::pin(async move {
                let ended = applied.await.map_err(|e| reported(&e));
                Ok(Event::Applied(ended))
            })
        }
        Open::Verify => {
            let verified =
                ctx.execute_activity(Activities::verify, file, options(ACTIVITY_ATTEMPTS));
            Box::pin(async move {
                let ended = verified.await.map_err(|e| reported(&e));
                Ok(Event::Verified(ended))
            })
        }
        Open::Reply { answered_by, ended } => {
            let reply = Reply {
                file,
                answered_by,
                ended,
            };
            let replied =
                ctx.execute_activity(Activities::reply, reply, options(ACTIVITY_ATTEMPTS));
            Box::pin(async move {
                replied.await?;
                Ok(Event::Replied { ok: true })
            })
        }
        Open::Answer => Box::pin(std::future::pending()),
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

fn options(attempts: u32) -> ActivityOptions {
    ActivityOptions::with_start_to_close_timeout(ACTIVITY_TIMEOUT)
        .retry_policy(RetryPolicy::builder().maximum_attempts(attempts).build())
        .build()
}
