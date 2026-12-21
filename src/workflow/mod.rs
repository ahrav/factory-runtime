//! The dashboard update as one Temporal workflow: the assignment with its handoff, the
//! application, the verification and the reply.
//!
//! Every wait, retry and timeout is Temporal's: the workflow sets its timers, takes the answers
//! by a signal and polls its branches with the SDK's deterministic `select!`. Only the methods of
//! [`Activities`] touch files and processes.
//!
//! Both deadlines run from the workflow's start. Elapsed time comes from the timestamps of the
//! workflow's history and includes the wait for a worker to take the first task.
//!
//! A completion that reaches the workflow in one task with the deadline's timer counts as behind the deadline.
//! An answer counts by the task that takes it, with a handoff that is due made first.
//!
//! The application has one attempt: an applier that failed, or that the worker stopped at its
//! attempt's timeout, can have changed the target in part, so a timeout or an applier failure
//! makes `assign_and_apply` return `Err(Stage::Application)`. Laying an instruction, verifying
//! and replying have three attempts each.
//!
//! The worker kills the process group of an applier or a verifier that runs to its attempt's
//! timeout, so a command that hangs holds its activity slot no longer than that.

mod activities;

pub use activities::Activities;

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use futures::FutureExt;
use temporalio_client::errors::{WorkflowInteractionError, WorkflowStartError};
use temporalio_client::{
    Client, WorkflowHandle, WorkflowIdReusePolicy, WorkflowSignalOptions, WorkflowStartOptions,
};
use temporalio_common::error::IncomingError;
use temporalio_common::{HasWorkflowDefinition, RetryPolicy};
use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::workflows::select;
use temporalio_sdk::{
    ActivityExecutionError, ActivityOptions, ApplicationFailure, SyncWorkflowContext,
    WorkflowContext, WorkflowContextView, WorkflowResult,
};

use crate::update::{Request, Stage};
use activities::{Assignment, Reply};

/// The task queue on which the worker polls and the command starts the workflow.
pub const TASK_QUEUE: &str = "factory-runtime-dashboard-update";

/// The handle of an update that [`start`] started.
pub type Started = WorkflowHandle<Client, <DashboardUpdate as HasWorkflowDefinition>::Run>;

/// Starts the update of `request` on [`TASK_QUEUE`], under the request's id, refusing an id that
/// ran before. It is the one start of an update: the binary's `request` and the workload of
/// `./bench.sh` both call it, so the workload measures the start the runtime makes.
pub async fn start(client: &Client, request: Request) -> Result<Started, WorkflowStartError> {
    let options = WorkflowStartOptions::new(TASK_QUEUE, request.id())
        .id_reuse_policy(WorkflowIdReusePolicy::RejectDuplicate)
        .build();
    client
        .start_workflow(DashboardUpdate::run, request, options)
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
    request: Request,
    /// The name whose answer counted, once one did.
    answered_by: Option<String>,
    /// If the request deadline expires before verification, the failure result names the active
    /// stage: assignment or application.
    stage: Stage,
}

#[workflow_methods]
impl DashboardUpdate {
    #[init]
    pub fn new(_ctx: &WorkflowContextView, request: Request) -> Self {
        DashboardUpdate {
            request,
            answered_by: None,
            stage: Stage::Assignment,
        }
    }

    /// One request deadline covers all stages. The workflow sends a reply even when the deadline
    /// expires. If `request.check()` fails, the workflow returns an `ApplicationFailure` before
    /// any activity accesses files.
    #[run]
    pub async fn run(ctx: &mut WorkflowContext<Self>) -> WorkflowResult<()> {
        let ctx = &*ctx;
        let request = ctx.state(|s| s.request.clone());
        request
            .check()
            .map_err(|e| ApplicationFailure::new(e.to_string()))?;
        let ended = stages(ctx, &request).await;
        let reply = Reply {
            answered_by: ctx.state(|s| s.answered_by.clone()),
            request,
            ended,
        };
        ctx.execute_activity(Activities::reply, reply, options(ACTIVITY_ATTEMPTS))
            .await?;
        Ok(())
    }

    /// The workflow accepts only the first answer matching the present owner at workflow task
    /// time.
    #[signal]
    pub fn answer(&mut self, ctx: &mut SyncWorkflowContext<Self>, name: String) {
        let since_start = since_start(ctx.workflow_time(), ctx.info().start_time());
        if self.answered_by.is_none() && name == present(&self.request, since_start) {
            self.answered_by = Some(name);
        }
    }
}

fn present(request: &Request, since_start: Duration) -> &str {
    if since_start < Duration::from_secs(request.duty_deadline_seconds()) {
        request.owner()
    } else {
        request.successor()
    }
}

/// Elapsed workflow time from `start` to `now`; zero if either timestamp is missing or `now`
/// precedes `start`.
fn since_start(now: Option<SystemTime>, start: Option<SystemTime>) -> Duration {
    now.zip(start)
        .and_then(|(now, start)| now.duration_since(start).ok())
        .unwrap_or_default()
}

/// `stages` returns the verifier's evidence path on success. On failure, it returns the stage
/// and an optional evidence path reported by the verifier. Assignment, application, and
/// verification share one request deadline. A deadline that passed before the first workflow
/// task fails the assignment with no activity.
async fn stages(
    ctx: &WorkflowContext<DashboardUpdate>,
    request: &Request,
) -> Result<PathBuf, (Stage, Option<PathBuf>)> {
    let since_start = since_start(ctx.workflow_time(), ctx.info().start_time());
    let left = |seconds| Duration::from_secs(seconds).saturating_sub(since_start);
    let deadline = left(request.deadline_seconds());
    if deadline.is_zero() {
        return Err((Stage::Assignment, None));
    }
    let mut deadline = std::pin::pin!(ctx.timer(deadline));
    let duty = left(request.duty_deadline_seconds());
    select! {
        _ = deadline => return Err((ctx.state(|s| s.stage), None)),
        applied = assign_and_apply(ctx, request, duty).fuse()
            => applied.map_err(|stage| (stage, None))?,
    }
    select! {
        _ = deadline => Err((Stage::Verification, None)),
        verified = ctx.execute_activity(Activities::verify, request.clone(), options(ACTIVITY_ATTEMPTS))
            => verified.map_err(|e| (Stage::Verification, reported_evidence(&e))),
    }
}

/// `reported_evidence` reads the evidence path from the final attempt's application failure
/// details.
fn reported_evidence(error: &ActivityExecutionError) -> Option<PathBuf> {
    match error.cause()? {
        IncomingError::Application(failure) => failure.details::<PathBuf>().ok().flatten(),
        _ => None,
    }
}

/// `duty` is the time left until the owner's turn expires. The error names the failed stage.
async fn assign_and_apply(
    ctx: &WorkflowContext<DashboardUpdate>,
    request: &Request,
    duty: Duration,
) -> Result<(), Stage> {
    assignment(ctx, request, duty).await?;
    ctx.state_mut(|s| s.stage = Stage::Application);
    ctx.execute_activity(Activities::apply, request.clone(), options(APPLY_ATTEMPTS))
        .await
        .map(|_| ())
        .map_err(|_| Stage::Application)
}

/// If the duty's timer wins the race with the owner's turn, `assignment` starts the successor's
/// turn; a zero `duty` starts it at once. The duty's timer leaves the request's deadline
/// unchanged.
async fn assignment(
    ctx: &WorkflowContext<DashboardUpdate>,
    request: &Request,
    duty: Duration,
) -> Result<(), Stage> {
    if !duty.is_zero() {
        select! {
            turn = turn(ctx, request, request.owner()).fuse() => return turn,
            _ = ctx.timer(duty) => {}
        }
    }
    turn(ctx, request, request.successor()).await
}

/// An answer can complete the turn while `Activities::assign` is pending. The turn fails if the
/// final `Activities::assign` attempt fails before an answer arrives.
async fn turn(
    ctx: &WorkflowContext<DashboardUpdate>,
    request: &Request,
    name: &str,
) -> Result<(), Stage> {
    let input = Assignment {
        request: request.clone(),
        name: name.to_owned(),
    };
    let mut answered = std::pin::pin!(ctx.wait_condition(|s| s.answered_by.is_some()));
    let laid = ctx.execute_activity(Activities::assign, input, options(ACTIVITY_ATTEMPTS));
    let mut laid = std::pin::pin!(laid);
    select! {
        answer = answered => return answer.map_err(|_| Stage::Assignment),
        laid = laid => laid.map_err(|_| Stage::Assignment)?,
    }
    answered.await.map_err(|_| Stage::Assignment)
}

fn options(attempts: u32) -> ActivityOptions {
    ActivityOptions::with_start_to_close_timeout(ACTIVITY_TIMEOUT)
        .retry_policy(RetryPolicy::builder().maximum_attempts(attempts).build())
        .build()
}
