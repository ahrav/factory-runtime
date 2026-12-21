//! The allocation of one namespace as one Temporal workflow (D2 of the specification of scaling).
//! Its state is the allocation's record ([`crate::allocation::record`]): the record starts empty,
//! and each workflow task that brings a change applies its changes by `task`, at the task's time,
//! in the order of the task's signals; nothing else changes the record. It runs on the duties'
//! task queue and worker, under one id a namespace, [`ALLOCATION_ID`]. The first change starts it,
//! sent as a signal with start, and nothing else does: neither the worker nor a request starts it.
//!
//! A change is a signal; the workflow takes no update. A change's payload that does not read
//! changes nothing, and no signal fails a task. The driver starts no activity and no timer and
//! never continues as new. A query, `allocation`, reads the record out and changes nothing.

use std::error::Error;

use serde::{Deserialize, Serialize};
use temporalio_client::errors::{WorkflowInteractionError, WorkflowQueryError, WorkflowStartError};
use temporalio_client::tonic::Code;
use temporalio_client::{
    Client, QueryRejectCondition, WorkflowIdReusePolicy, WorkflowQueryOptions,
    WorkflowSignalOptions, WorkflowStartOptions,
};
use temporalio_common::data_converters::RawValue;
use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::{
    ApplicationFailure, SyncWorkflowContext, WaitConditionOptions, WorkflowCancellationToken,
    WorkflowContext, WorkflowContextView, WorkflowResult,
};

use super::{capped, json, json_data, TASK_QUEUE};
use crate::allocation::record::{task, Event, Record};

/// The allocation's id in the engine. A request's id is refused by its `.`, so no update of a
/// request takes it.
pub const ALLOCATION_ID: &str = "factory-runtime.allocation";

/// The allocation of one namespace.
#[workflow]
#[derive(Default)]
pub struct Allocation {
    /// The allocation's record.
    record: Record,
    /// The changes that the signals of the task in progress brought, in their order.
    events: Vec<Event>,
}

/// A change as it travels: the limits' file's absolute path and its text, and the version it
/// expects.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub path: String,
    pub text: String,
    pub expect: u64,
}

#[workflow_methods]
impl Allocation {
    /// Applies each task's changes, once its signals are in, by `task` at the task's time. The
    /// wait takes a token of its own, so a cancel request ends no allocation.
    #[run]
    pub async fn run(ctx: &mut WorkflowContext<Self>) -> WorkflowResult<()> {
        let ctx = &*ctx;
        loop {
            let detached = WorkflowCancellationToken::new();
            let options = WaitConditionOptions::builder()
                .cancellation_token(detached)
                .build();
            let changed = ctx.wait_condition_with_options(|s| !s.events.is_empty(), options);
            let _ = changed.await;
            let Some(at) = ctx.workflow_time() else {
                return Err(ApplicationFailure::new("the engine gave the task no time").into());
            };
            ctx.state_mut(|s| {
                let events = std::mem::take(&mut s.events);
                s.record = task(std::mem::take(&mut s.record), events, at);
            });
        }
    }

    /// Takes a change in any form of payload: one JSON payload of an object with the string
    /// fields `path` and `text` and the whole number `expect`, and no other field, is a change,
    /// and any other input changes nothing.
    #[signal]
    pub fn change(&mut self, _ctx: &mut SyncWorkflowContext<Self>, input: RawValue) {
        let change = json_data(&input).and_then(|data| serde_json::from_slice(&data).ok());
        if let Some(Change { path, text, expect }) = change {
            self.events.push(Event::Change { path, text, expect });
        }
    }

    /// The record read out; it reads the record alone and changes nothing.
    #[query]
    pub fn allocation(
        &self,
        _ctx: &WorkflowContextView,
    ) -> Result<String, Box<dyn Error + Send + Sync>> {
        Ok(capped(self.record.read_out())?)
    }
}

/// How the engine took a change.
#[derive(Debug, PartialEq, Eq)]
pub enum Sent {
    /// The engine holds the change as a signal of the allocation.
    Taken,
    /// The engine refused it: no allocation runs that a signal reaches, or the allocation of this
    /// namespace ended and a signal with start may not start it again.
    NotRunning,
    /// No outcome came.
    Unknown,
}

/// Sends `change` to the allocation of the client's namespace. A change that expects version 0
/// goes as a signal with start, which starts the allocation where none runs, under the policy
/// that refuses an id whose run has closed; any other goes as a signal alone.
pub async fn send_change(client: &Client, change: &Change) -> Sent {
    let input = json(&serde_json::to_value(change).expect("a change encodes"));
    let handle = client.get_workflow_handle::<Allocation>(ALLOCATION_ID);
    if change.expect == 0 {
        let options = WorkflowStartOptions::new(TASK_QUEUE, ALLOCATION_ID)
            .id_reuse_policy(WorkflowIdReusePolicy::RejectDuplicate)
            .build();
        let run = Allocation::run;
        match (client.signal_with_start_workflow(run, (), Allocation::change, input, options)).await
        {
            Ok(_) => Sent::Taken,
            Err(WorkflowStartError::AlreadyStarted { .. }) => Sent::NotRunning,
            Err(WorkflowStartError::Rpc(s)) if s.code() == Code::AlreadyExists => Sent::NotRunning,
            Err(_) => Sent::Unknown,
        }
    } else {
        let options = WorkflowSignalOptions::default();
        match handle.signal(Allocation::change, input, options).await {
            Ok(()) => Sent::Taken,
            Err(WorkflowInteractionError::NotFound(_)) => Sent::NotRunning,
            Err(_) => Sent::Unknown,
        }
    }
}

/// What a read of the allocation found.
#[derive(Debug, PartialEq, Eq)]
pub enum Standing {
    /// The record's read-out, as a worker gave it.
    Read(String),
    /// The engine holds no allocation of the namespace.
    None,
    /// The allocation of the namespace has ended.
    Ended,
    /// No read-out came.
    Unknown,
}

/// Reads the allocation of the client's namespace out by one query of the run that the id alone
/// names, which the engine refuses where that run has closed.
pub async fn read_allocation(client: &Client) -> Standing {
    let handle = client.get_workflow_handle::<Allocation>(ALLOCATION_ID);
    let options = WorkflowQueryOptions::builder()
        .reject_condition(QueryRejectCondition::NotOpen)
        .build();
    match handle.query(Allocation::allocation, (), options).await {
        Ok(text) => Standing::Read(text),
        Err(WorkflowQueryError::NotFound(_)) => Standing::None,
        Err(WorkflowQueryError::Rejected { .. }) => Standing::Ended,
        Err(_) => Standing::Unknown,
    }
}
