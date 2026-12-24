//! One workflow per store, campaign and kit. A notice asks for another inspection. The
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
use crate::update::check_id;

/// The original queue for a namespace with a single store.
pub const DEPLOYMENT_QUEUE: &str = "factory-runtime-deployment";
const SCAN: Duration = Duration::from_secs(30);
// The worker replays the history on every task. Continue between attempts.
const HISTORY_LIMIT: u32 = 512;

/// A stable name for one physical store in a namespace. The default preserves
/// the original queue, workflow IDs and worker build ID.
#[derive(Debug, Default, Eq, PartialEq)]
pub struct DeploymentStore(Option<String>);

impl DeploymentStore {
    pub fn named(id: &str) -> Result<Self, &'static str> {
        if id.len() > 96 || check_id("store", id).is_err() {
            return Err(
                "expected a store ID of 1 to 96 ASCII letters, digits, underscores or hyphens",
            );
        }
        Ok(Self(Some(id.to_owned())))
    }

    pub fn task_queue(&self) -> String {
        match &self.0 {
            Some(id) => format!("{DEPLOYMENT_QUEUE}-{id}"),
            None => DEPLOYMENT_QUEUE.to_owned(),
        }
    }

    pub fn build_id(&self, version: String) -> String {
        match &self.0 {
            Some(_) => format!("{}.{version}", self.task_queue()),
            None => version,
        }
    }

    fn workflow_id(&self, key: &Subscription) -> String {
        // Dots are forbidden in all three names.
        let prefix = self
            .0
            .as_ref()
            .map_or_else(String::new, |id| format!("{id}."));
        format!(
            "factory-runtime.deployment.{prefix}{}.{}",
            key.campaign, key.kit
        )
    }

    // Validate every run, including a continuation, against its inherited queue.
    fn for_task(queue: &str, workflow_id: &str, key: &Subscription) -> Option<Self> {
        let store = match queue.strip_prefix(DEPLOYMENT_QUEUE)? {
            "" => Self::default(),
            suffix => Self::named(suffix.strip_prefix('-')?).ok()?,
        };
        (key.validate().is_ok() && workflow_id == store.workflow_id(key)).then_some(store)
    }

    /// Start this store's subscription or wake its current run.
    pub async fn notify(&self, client: &Client, key: Subscription) -> Result<(), &'static str> {
        key.validate()
            .map_err(|_| "invalid deployment subscription")?;
        let options = WorkflowStartOptions::new(self.task_queue(), self.workflow_id(&key)).build();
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
}

/// Start the default subscription or wake its current run. Success means Temporal took the notice.
pub async fn notify(client: &Client, key: Subscription) -> Result<(), &'static str> {
    DeploymentStore::default().notify(client, key).await
}

// An interrupted exercise that passed on this pass can leave a newer release waiting.
fn follow_up(seen: &Observation) -> bool {
    seen.active.is_some_and(|active| active < seen.desired)
        && seen.active == seen.exercised
        && seen.failed.is_none()
        && seen.incompatible.is_none()
}

// A notice starts the count anew, also one that came during the attempt that failed: the
// next attempt may be of another release.
fn failed_since(failures: u32, passed: bool, noticed: bool) -> u32 {
    if passed || noticed {
        0
    } else {
        failures + 1
    }
}

// A release that keeps failing takes the worker from the other subscriptions, so its
// tries move apart: 30 seconds, then up to 8 minutes.
fn pause(failures: u32) -> Duration {
    SCAN * 2u32.pow(failures.saturating_sub(1).min(4))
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
        if DeploymentStore::for_task(ctx.task_queue(), ctx.workflow_id(), &key).is_none() {
            return Err(
                ApplicationFailure::non_retryable("invalid deployment subscription").into(),
            );
        }
        let token = ctx.cancellation_token().child_token();
        let mut failures: u32 = 0;
        loop {
            if token.is_cancelled() {
                return Err(WorkflowTermination::cancelled());
            }
            // Clear before dispatch. Neither a success nor a lost reply may erase a
            // notice received while the adapter was inspecting or changing the selection.
            ctx.state_mut(|state| state.dirty = false);
            let close = ActivityCloseTimeouts::ScheduleToClose(ACTIVITY_TIMEOUT);
            // Both the activity and continue-as-new inherit this run's task queue.
            let options = ActivityOptions::with_close_timeouts(close)
                .retry_policy(RetryPolicy::builder().maximum_attempts(1).build())
                .cancellation_token(token.clone())
                .build();
            let seen = ctx
                .execute_activity(DeploymentActivities::inspect, key.clone(), options)
                .await;
            let noticed = ctx.state(|state| state.dirty);
            failures = failed_since(failures, seen.is_ok(), noticed);
            let again = noticed || seen.as_ref().is_ok_and(follow_up);
            if !again {
                let timer = TimerOptions::builder(pause(failures))
                    .cancellation_token(token.clone())
                    .build();
                let mut scan = pin!(ctx.timer(timer));
                temporalio_sdk::workflows::select! {
                    _ = scan => {}
                    wake = ctx.wait_condition(|state| state.dirty) => {
                        scan.cancel();
                        wake?;
                        failures = 0;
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
    store: DeploymentStore,
}

impl DeploymentActivities {
    pub fn new(root: PathBuf, verify: PathBuf) -> Self {
        Self::for_store(root, verify, DeploymentStore::default())
    }

    pub fn for_store(root: PathBuf, verify: PathBuf, store: DeploymentStore) -> Self {
        Self {
            root,
            verify,
            store,
        }
    }
}

#[activities]
impl DeploymentActivities {
    #[activity]
    pub fn inspect(
        self: Arc<Self>,
        ctx: ActivityContext,
        key: Subscription,
    ) -> Result<Observation, ActivityError> {
        let task = ctx.info();
        let id = task.workflow_id.as_deref().unwrap_or_default();
        if DeploymentStore::for_task(&task.task_queue, id, &key).as_ref() != Some(&self.store) {
            return Err(ActivityError::application(
                ApplicationFailure::non_retryable("invalid deployment route"),
            ));
        }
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
        let seen = |change: &serde_json::Value| -> Observation {
            let mut seen = serde_json::json!({
                "subscription": {"campaign": "sample", "kit": "editor"},
                "desired": 3, "installed": 2, "active": 2, "exercised": 2,
                "exercised_at": "2026-01-01T00:00:01.000Z",
                "exercised_checks": ["read"], "paused": false, "overdue": false,
                "oldest": "2026-01-01T00:00:00.000Z"
            });
            let fields = change.as_object().unwrap().clone();
            seen.as_object_mut().unwrap().extend(fields);
            serde_json::from_value(seen).unwrap()
        };
        for (change, follows) in [
            (serde_json::json!({}), true),
            (serde_json::json!({"overdue": true}), true),
            (serde_json::json!({"failed": 3}), false),
            (serde_json::json!({"incompatible": 3}), false),
            (serde_json::json!({"active": 1}), false),
            (serde_json::json!({"desired": 2}), false),
        ] {
            assert_eq!(follow_up(&seen(&change)), follows, "{change}");
        }
    }

    #[test]
    fn repeated_failures_move_the_scans_apart_up_to_a_bound() {
        let seconds = [0, 1, 2, 3, 4, 5, 6, u32::MAX].map(|n| pause(n).as_secs());
        assert_eq!(seconds, [30, 30, 60, 120, 240, 480, 480, 480]);
        assert_eq!(failed_since(4, false, false), 5);
        for (passed, noticed) in [(true, false), (false, true), (true, true)] {
            assert_eq!(failed_since(4, passed, noticed), 0);
        }
    }

    #[test]
    fn a_hyphen_in_either_name_cannot_join_two_subscriptions() {
        let id = |campaign: &str, kit: &str| {
            let key = Subscription {
                campaign: campaign.into(),
                kit: kit.into(),
            };
            key.validate().unwrap();
            DeploymentStore::default().workflow_id(&key)
        };
        assert_eq!(id("a-b", "c"), "factory-runtime.deployment.a-b.c");
        assert_ne!(id("a-b", "c"), id("a", "b-c"));
    }

    #[test]
    fn only_the_matching_store_accepts_a_subscription() {
        let default = DeploymentStore::default();
        let east = DeploymentStore::named("a-b").unwrap();
        let west = DeploymentStore::named("a").unwrap();
        let key = Subscription {
            campaign: "sample".into(),
            kit: "editor".into(),
        };
        assert_eq!(default.task_queue(), "factory-runtime-deployment");
        assert_eq!(default.build_id("v1".into()), "v1");
        assert_eq!(east.task_queue(), "factory-runtime-deployment-a-b");
        assert_eq!(
            east.workflow_id(&key),
            "factory-runtime.deployment.a-b.sample.editor"
        );
        let stores = [&default, &east, &west];
        for worker in stores {
            for target in stores {
                let route = DeploymentStore::for_task(
                    &worker.task_queue(),
                    &target.workflow_id(&key),
                    &key,
                );
                assert_eq!(route.as_ref(), (worker == target).then_some(worker));
                if worker != target {
                    assert_ne!(worker.build_id("v1".into()), target.build_id("v1".into()));
                }
            }
        }
        for id in ["", "a.b", "a/b", "ä", &"x".repeat(97)] {
            assert!(DeploymentStore::named(id).is_err());
        }
        assert!(DeploymentStore::named(&"x".repeat(96)).is_ok());
    }
}
