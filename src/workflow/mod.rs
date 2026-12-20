//! The dashboard update as one Temporal workflow: the assignment with its handoff, the
//! application, the verification and the reply.
//!
//! Every wait, retry and timeout is Temporal's: the workflow sets its timers, takes the answers
//! by a signal and polls its branches with the SDK's deterministic `select!`. Files and processes
//! are touched by the activities alone, in [`activities`].

mod activities;

pub use activities::Activities;

use std::path::PathBuf;
use std::time::Duration;

use futures::FutureExt;
use temporalio_common::RetryPolicy;
use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::workflows::select;
use temporalio_sdk::{
    ActivityOptions, SyncWorkflowContext, WorkflowContext, WorkflowContextView, WorkflowResult,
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

    /// Runs the update and returns the stage that failed, or none where it completed. The
    /// request's deadline is one timer, set here once, over every stage; the reply is written
    /// behind it either way.
    #[run]
    pub async fn run(ctx: &mut WorkflowContext<Self>) -> WorkflowResult<Option<Stage>> {
        let ctx = &*ctx;
        let request = ctx.state(|s| s.request.clone());
        let ended = select! {
            _ = ctx.timer(seconds(request.deadline_seconds())) => Err(ctx.state(|s| s.stage)),
            ended = stages(ctx, &request).fuse() => ended,
        };
        let answered_by = ctx.state(|s| s.answered_by.clone());
        let failed = ended.as_ref().err().copied();
        let reply = Reply {
            request,
            answered_by,
            ended,
        };
        ctx.execute_activity(Activities::reply, reply, options())
            .await?;
        Ok(failed)
    }

    /// Takes an answer. It counts in the present owner's name alone, while no answer has counted
    /// and the assignment runs; an answer in any other name changes no state.
    #[signal]
    pub fn answer(&mut self, _ctx: &mut SyncWorkflowContext<Self>, name: String) {
        if self.stage == Stage::Assignment && self.answered_by.is_none() && name == self.present {
            self.answered_by = Some(name);
        }
    }
}

/// The three stages in their order. Each returns the stage it fails as its error; the
/// verification returns the path of the verifier's evidence.
async fn stages(
    ctx: &WorkflowContext<DashboardUpdate>,
    request: &Request,
) -> Result<PathBuf, Stage> {
    assignment(ctx, request).await?;
    ctx.state_mut(|s| s.stage = Stage::Application);
    ctx.execute_activity(Activities::apply, request.clone(), options())
        .await
        .map_err(|_| Stage::Application)?;
    ctx.state_mut(|s| s.stage = Stage::Verification);
    ctx.execute_activity(Activities::verify, request.clone(), options())
        .await
        .map_err(|_| Stage::Verification)
}

/// The owner's turn until the duty's deadline, then the successor's. The duty's timer moves the
/// duty and leaves the request's deadline as it was.
async fn assignment(
    ctx: &WorkflowContext<DashboardUpdate>,
    request: &Request,
) -> Result<(), Stage> {
    // The owner's turn comes first, so an answer the owner gave by the duty's deadline counts.
    select! {
        turn = turn(ctx, request, request.owner()).fuse() => return turn,
        _ = ctx.timer(seconds(request.duty_deadline_seconds())) => {}
    }
    ctx.state_mut(|s| s.present = request.successor().to_owned());
    turn(ctx, request, request.successor()).await
}

/// Lays the instruction of `name`, the present owner, and waits for an answer that counts. An
/// answer counts also while the instruction's activity is open. The turn fails where the
/// instruction's attempts are spent ahead of an answer.
async fn turn(
    ctx: &WorkflowContext<DashboardUpdate>,
    request: &Request,
    name: &str,
) -> Result<(), Stage> {
    let assignment = Assignment {
        request: request.clone(),
        name: name.to_owned(),
    };
    let mut answered = std::pin::pin!(ctx.wait_condition(|s| s.answered_by.is_some()));
    let mut laid = std::pin::pin!(ctx.execute_activity(Activities::assign, assignment, options()));
    select! {
        answer = answered => return answer.map_err(|_| Stage::Assignment),
        laid = laid => laid.map_err(|_| Stage::Assignment)?,
    }
    answered.await.map_err(|_| Stage::Assignment)
}

fn seconds(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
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
