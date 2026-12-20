//! The dashboard update as one Temporal workflow: the assignment with its handoff, the
//! application, the verification and the reply.
//!
//! Every wait, retry and timeout is Temporal's: the workflow sets its timers, takes the answers
//! by a signal and polls its branches with the SDK's deterministic `select!`. Files and processes
//! are touched by the activities alone, in [`activities`].

mod activities;

pub use activities::Activities;

use std::time::Duration;

use futures::FutureExt;
use temporalio_common::RetryPolicy;
use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::workflows::select;
use temporalio_sdk::{
    ActivityOptions, ApplicationFailure, SyncWorkflowContext, WorkflowContext, WorkflowContextView,
    WorkflowResult,
};

use crate::update::{Request, Stage};
use activities::{Assignment, Reply};

/// The task queue on which the worker polls and the command starts the workflow.
pub const TASK_QUEUE: &str = "factory-runtime-dashboard-update";

/// A working value: how long one attempt of an activity may run.
const ACTIVITY_TIMEOUT: Duration = Duration::from_secs(60);
/// A working value: how many attempts an activity has before its stage fails.
const ACTIVITY_ATTEMPTS: u32 = 3;

/// One dashboard update. Its id is the request's.
#[workflow]
pub struct DashboardUpdate {
    request: Request,
    /// The present owner of the duty: the owner, and from the duty's deadline on the successor.
    present: String,
    /// The name whose answer counted, once one did.
    answered_by: Option<String>,
    /// The stage that runs, and that fails where the request's deadline passes over it.
    stage: Stage,
}

#[workflow_methods]
impl DashboardUpdate {
    #[init]
    pub fn new(_ctx: &WorkflowContextView, request: Request) -> Self {
        DashboardUpdate {
            present: request.owner().to_owned(),
            request,
            answered_by: None,
            stage: Stage::Assignment,
        }
    }

    /// Runs the update and writes its one result. The request's deadline is one timer, set here
    /// once over every stage and counted from the workflow's first task; the reply is written
    /// behind it either way. A request whose names would leave their directories fails the
    /// workflow ahead of any file.
    #[run]
    pub async fn run(ctx: &mut WorkflowContext<Self>) -> WorkflowResult<()> {
        let ctx = &*ctx;
        let request = ctx.state(|s| s.request.clone());
        request
            .check_names()
            .map_err(|e| ApplicationFailure::new(e.to_string()))?;
        // The deadline is polled ahead of the assignment and the application, so no stage starts
        // in the task in which it fires, and behind the verification, so a verification that
        // passes in that task counts as passed.
        let mut deadline =
            std::pin::pin!(ctx.timer(Duration::from_secs(request.deadline_seconds())));
        let applied = select! {
            _ = deadline => Err(ctx.state(|s| s.stage)),
            applied = assign_and_apply(ctx, &request).fuse() => applied,
        };
        let ended = match applied {
            Err(stage) => Err(stage),
            Ok(()) => {
                ctx.state_mut(|s| s.stage = Stage::Verification);
                select! {
                    verified = ctx.execute_activity(Activities::verify, request.clone(), options())
                        => verified.map_err(|_| Stage::Verification),
                    _ = deadline => Err(Stage::Verification),
                }
            }
        };
        let reply = Reply {
            answered_by: ctx.state(|s| s.answered_by.clone()),
            request,
            ended,
        };
        ctx.execute_activity(Activities::reply, reply, options())
            .await?;
        Ok(())
    }

    /// Takes an answer. The first answer in the present owner's name counts; an answer in any
    /// other name changes no state.
    #[signal]
    pub fn answer(&mut self, _ctx: &mut SyncWorkflowContext<Self>, name: String) {
        if self.answered_by.is_none() && name == self.present {
            self.answered_by = Some(name);
        }
    }
}

/// The assignment and then the application. Each returns the stage it fails as its error.
async fn assign_and_apply(
    ctx: &WorkflowContext<DashboardUpdate>,
    request: &Request,
) -> Result<(), Stage> {
    assignment(ctx, request).await?;
    ctx.state_mut(|s| s.stage = Stage::Application);
    ctx.execute_activity(Activities::apply, request.clone(), options())
        .await
        .map(|_| ())
        .map_err(|_| Stage::Application)
}

/// The owner's turn until the duty's deadline, then the successor's. The duty's timer moves the
/// duty and leaves the request's deadline as it was.
async fn assignment(
    ctx: &WorkflowContext<DashboardUpdate>,
    request: &Request,
) -> Result<(), Stage> {
    // The owner's turn comes first, so an owner's answer that reaches the workflow in the task in
    // which the duty's timer fires counts.
    select! {
        turn = turn(ctx, request, request.owner()).fuse() => return turn,
        _ = ctx.timer(Duration::from_secs(request.duty_deadline_seconds())) => {}
    }
    turn(ctx, request, request.successor()).await
}

/// Makes `name` the present owner, lays its instruction, and waits for an answer that counts.
/// An answer counts also while the instruction's activity is open. The turn fails where the
/// instruction's attempts are spent ahead of an answer.
async fn turn(
    ctx: &WorkflowContext<DashboardUpdate>,
    request: &Request,
    name: &str,
) -> Result<(), Stage> {
    ctx.state_mut(|s| s.present = name.to_owned());
    let input = Assignment {
        request: request.clone(),
        name: name.to_owned(),
    };
    let mut answered = std::pin::pin!(ctx.wait_condition(|s| s.answered_by.is_some()));
    let mut laid = std::pin::pin!(ctx.execute_activity(Activities::assign, input, options()));
    select! {
        answer = answered => return answer.map_err(|_| Stage::Assignment),
        laid = laid => laid.map_err(|_| Stage::Assignment)?,
    }
    answered.await.map_err(|_| Stage::Assignment)
}

/// The options of every activity: one timeout an attempt and a bound on the attempts, both
/// Temporal's.
fn options() -> ActivityOptions {
    ActivityOptions::with_start_to_close_timeout(ACTIVITY_TIMEOUT)
        .retry_policy(
            RetryPolicy::builder()
                .maximum_attempts(ACTIVITY_ATTEMPTS)
                .build(),
        )
        .build()
}
