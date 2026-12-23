//! One workflow per campaign and kit. A notice asks for another inspection. The
//! adapter reads the latest desired generation and the actual selection on each pass.

use std::path::PathBuf;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use temporalio_client::errors::WorkflowStartError;
use temporalio_client::{Client, WorkflowStartOptions};
use temporalio_common::RetryPolicy;
use temporalio_macros::{activities, workflow, workflow_methods};
use temporalio_sdk::activities::{ActivityContext, ActivityError};
use temporalio_sdk::{
    ActivityCloseTimeouts, ActivityOptions, ApplicationFailure, CancellableFuture,
    ContinueAsNewOptions, SyncWorkflowContext, TimerOptions, WorkflowContext, WorkflowResult,
    WorkflowTermination,
};

use super::{activities::tokio, ACTIVITY_TIMEOUT};
use crate::deployment::{reconcile, Observation, Subscription};

/// Only workers configured with a deployment adapter poll this queue.
pub const DEPLOYMENT_QUEUE: &str = "factory-runtime-deployment";
const SCAN: Duration = Duration::from_secs(30);
// The worker replays the history on every task. Continue between attempts.
const HISTORY_LIMIT: u32 = 512;

fn workflow_id(key: &Subscription) -> String {
    // Subscription::validate excludes dots from both names.
    format!("factory-runtime.deployment.{}.{}", key.campaign, key.kit)
}

/// Start the subscription or wake its current run. Success means Temporal took the notice.
pub async fn notify(client: &Client, key: Subscription) -> Result<(), &'static str> {
    key.validate()
        .map_err(|_| "invalid deployment subscription")?;
    let options = WorkflowStartOptions::new(DEPLOYMENT_QUEUE, workflow_id(&key)).build();
    client
        .signal_with_start_workflow(
            ReconcileDeployment::run,
            key,
            ReconcileDeployment::wake,
            (),
            options,
        )
        .await
        .map(|_| ())
        .map_err(|error| match error {
            WorkflowStartError::Rpc(status) => status.code().description(),
            _ => "could not notify the deployment workflow",
        })
}

// The adapter pauses an unconfirmed selection, a failure or a policy refusal.
fn pending_selection(seen: &Observation) -> bool {
    !seen.paused && seen.exercised.is_some_and(|n| n < seen.desired)
}

/// Notices received during an attempt coalesce into one immediate follow-up.
#[workflow]
#[derive(Default)]
pub struct ReconcileDeployment {
    dirty: bool,
}

#[workflow_methods]
impl ReconcileDeployment {
    #[signal]
    pub fn wake(&mut self, _ctx: &mut SyncWorkflowContext<Self>) {
        self.dirty = true;
    }

    #[run]
    pub async fn run(ctx: &mut WorkflowContext<Self>, key: Subscription) -> WorkflowResult<()> {
        if key.validate().is_err() || ctx.workflow_id() != workflow_id(&key) {
            return Err(
                ApplicationFailure::non_retryable("invalid deployment subscription").into(),
            );
        }
        let token = ctx.cancellation_token().child_token();
        loop {
            if token.is_cancelled() {
                return Err(WorkflowTermination::cancelled());
            }
            // Clear before dispatch. Neither a success nor a lost reply may erase a
            // notice received while the adapter was inspecting or changing the selection.
            ctx.state_mut(|state| state.dirty = false);
            let close = ActivityCloseTimeouts::ScheduleToClose(ACTIVITY_TIMEOUT);
            let options = ActivityOptions::with_close_timeouts(close)
                .retry_policy(RetryPolicy::builder().maximum_attempts(1).build())
                .cancellation_token(token.clone())
                .build();
            // The wake for a newer release may have started this very inspection.
            // Reconfirming an interrupted selection can leave that release waiting.
            let pending = ctx
                .execute_activity(DeploymentActivities::inspect, key.clone(), options)
                .await
                .as_ref()
                .is_ok_and(pending_selection);
            // A history written before this change may already have a scan timer here.
            let again = ctx.state(|state| state.dirty)
                || (pending && ctx.patched("deployment-follow-pending-selection"));
            if !again {
                let timer = TimerOptions::builder(SCAN)
                    .cancellation_token(token.clone())
                    .build();
                let mut scan = pin!(ctx.timer(timer));
                temporalio_sdk::workflows::select! {
                    _ = scan => {}
                    wake = ctx.wait_condition(|state| state.dirty) => {
                        scan.cancel();
                        wake?;
                    }
                }
            }
            // A fresh run always inspects immediately, so it also consumes the pending wake.
            if !token.is_cancelled()
                && ctx.all_handlers_finished()
                && (ctx.history_length() >= HISTORY_LIMIT || ctx.continue_as_new_suggested())
            {
                ctx.continue_as_new(key.clone(), ContinueAsNewOptions::default())?;
            }
        }
    }
}

/// The worker supplies both paths locally. Only the subscription enters the activity input.
pub struct DeploymentActivities {
    root: PathBuf,
    verify: PathBuf,
}

impl DeploymentActivities {
    pub fn new(root: PathBuf, verify: PathBuf) -> Self {
        Self { root, verify }
    }
}

#[activities]
impl DeploymentActivities {
    #[activity]
    pub fn inspect(
        self: Arc<Self>,
        _ctx: ActivityContext,
        key: Subscription,
    ) -> Result<Observation, ActivityError> {
        reconcile(&self.root, &self.verify, &key).map_err(|error| {
            let message = format!("deployment inspection failed ({})", error.kind());
            ActivityError::application(ApplicationFailure::new(message))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_confirmed_selection_with_a_newer_target_skips_the_scan() {
        let mut seen: Observation = serde_json::from_value(serde_json::json!({
            "subscription": {"campaign": "sample", "kit": "editor"},
            "desired": 3, "installed": 2, "active": 2, "exercised": 2,
            "exercised_checks": ["read"], "paused": false,
            "oldest": "2026-01-01T00:00:00.000Z"
        }))
        .unwrap();
        assert!(pending_selection(&seen));
        seen.paused = true;
        assert!(!pending_selection(&seen));
        seen.paused = false;
        seen.desired = 2;
        assert!(!pending_selection(&seen));
    }

    #[test]
    fn a_hyphen_in_either_name_cannot_join_two_subscriptions() {
        let id = |campaign: &str, kit: &str| {
            let key = Subscription {
                campaign: campaign.into(),
                kit: kit.into(),
            };
            key.validate().unwrap();
            workflow_id(&key)
        };
        assert_eq!(id("a-b", "c"), "factory-runtime.deployment.a-b.c");
        assert_ne!(id("a-b", "c"), id("a", "b-c"));
    }
}
