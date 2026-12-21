//! The dashboard update as one Temporal workflow: the assignment with its handoff, the
//! application, the verification and the reply.
//!
//! The workflow is the driver of the update's record ([`crate::update::record`]): between its
//! tasks its state is the record, which the transition function alone changes. Each answer and
//! each transfer is judged in its handler, at its task's time, behind the deadlines that time
//! reaches; the engine hands a task's signals over ahead of its updates, and both ahead of the
//! ends of its timers and activities, which the driver hands to the record last. The driver
//! starts what the record keeps open and waits for nothing else. Every wait, retry and timeout
//! is Temporal's: each wait is a timer or an activity that the record names, and only the
//! methods of [`Activities`] touch files and processes. A query, `record`, reads the record out
//! whole and changes nothing.
//!
//! Both deadlines run from the workflow's start as the engine recorded it, so they include the
//! wait for a worker to take the first task. A deadline counts by the task's time: a timer wakes
//! the workflow at its due moment and decides nothing by itself.
//!
//! A transfer is one update with no wait inside it. Its validator refuses at the door what the
//! record as of the last task refuses, which leaves no event; its handler compares again behind
//! its own task's deadlines and answers, and raises the version in the same step or refuses it
//! by value.
//!
//! The application has one attempt: an attempt that timed out can still be running, so a timeout
//! or an applier failure fails the application. Laying an instruction, verifying and replying
//! have three attempts each. An action that the record no longer names is left to run, and its
//! end counts for nothing.

mod activities;

pub use activities::Activities;

use std::error::Error;
use std::future::{poll_fn, Future};
use std::pin::{pin, Pin};
use std::task::Poll;
use std::time::{Duration, SystemTime};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use temporalio_common::error::IncomingError;
use temporalio_common::RetryPolicy;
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

/// A working value: how long one attempt of an activity may run.
const ACTIVITY_TIMEOUT: Duration = Duration::from_secs(60);
/// `assign`, `verify`, and `reply` share this attempt limit.
const ACTIVITY_ATTEMPTS: u32 = 3;
const APPLY_ATTEMPTS: u32 = 1;

/// One dashboard update. Its id is the request's.
#[workflow]
pub struct DashboardUpdate {
    /// The update's record, or the reader's refusal of the workflow's input.
    record: Result<Record, String>,
}

/// The input of `transfer`: the name to hand the duty to and the version the caller expects. A
/// field it does not know is passed over.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Transfer {
    pub to: String,
    pub expect: u64,
}

/// How the handler of `transfer` ended: the record took the version and its holder, or it
/// refused the transfer, with the reason.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Transferred {
    Accepted { version: u64, holder: String },
    Refused { reason: String },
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
        let mut events = Vec::new();
        loop {
            // The task's deadlines first, then its ends, behind what its handlers judged.
            let at = now(ctx)?;
            update(ctx, |record| {
                record::task(record, std::mem::take(&mut events), at)
            });
            let Some(named) = start(ctx, &mut started, &mut waiting, at) else {
                return Ok(());
            };
            let mut unreplied = None;
            for end in next_task(ctx, &mut waiting, named).await {
                events.push(end.unwrap_or_else(|error| {
                    unreplied = Some(error);
                    Event::Replied { ok: false }
                }));
            }
            if let Some(error) = unreplied {
                let at = now(ctx)?;
                update(ctx, |record| record::task(record, events, at));
                return Err(error);
            }
        }
    }

    /// Takes an answer in any JSON form and judges it at once: an object with a string `name` and,
    /// where given, a whole number `authority` answers in that name, and any other input is an
    /// answer in nobody's name, which the record refuses.
    #[signal]
    pub fn answer(&mut self, ctx: &mut SyncWorkflowContext<Self>, input: serde_json::Value) {
        let name = input.get("name").and_then(|name| name.as_str());
        let authority = input.get("authority").map(serde_json::Value::as_u64);
        let event = match (name, authority) {
            (Some(name), None | Some(Some(_))) => Event::Answer {
                name: Some(name.to_owned()),
                authority: authority.flatten(),
            },
            _ => Event::Answer {
                name: None,
                authority: None,
            },
        };
        if let (Ok(record), Some(at)) = (&self.record, ctx.workflow_time()) {
            self.record = Ok(record::transition(record.clone(), &event, at));
        }
    }

    /// Refuses at the door a transfer that the record as of the last task refuses.
    #[update_validator(transfer)]
    pub fn admit(
        &self,
        _ctx: &WorkflowContextView,
        input: &Transfer,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        let record = self.record.as_ref().map_err(|refused| refused.clone())?;
        match record.refusal(&input.to, input.expect) {
            Some(refused) => Err(refused.into()),
            None => Ok(()),
        }
    }

    /// Judges a transfer behind the deadlines and the answers of its own task, and in the same
    /// step raises the version for its holder or refuses it, with no wait.
    #[update]
    pub fn transfer(
        &mut self,
        ctx: &mut SyncWorkflowContext<Self>,
        input: Transfer,
    ) -> Transferred {
        let (Ok(record), Some(at)) = (&self.record, ctx.workflow_time()) else {
            let reason = "the update holds no record at a task's time".to_owned();
            return Transferred::Refused { reason };
        };
        let reckoned = record::task(record.clone(), Vec::new(), at);
        let refused = reckoned.refusal(&input.to, input.expect);
        let event = Event::Transfer {
            to: input.to,
            expect: input.expect,
        };
        let record = record::transition(reckoned, &event, at);
        let outcome = match refused {
            Some(reason) => Transferred::Refused { reason },
            None => Transferred::Accepted {
                version: record.version(),
                holder: record.holder().to_owned(),
            },
        };
        self.record = Ok(record);
        outcome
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
/// it, at the task's time `at`, stops waiting for what the record no longer names, and returns
/// what the record names, or none where it keeps nothing open. Every timer it names is due
/// behind `at`, since the task read the deadlines `at` reaches.
fn start<'a>(
    ctx: &'a WorkflowContext<DashboardUpdate>,
    started: &mut Vec<Open>,
    waiting: &mut Vec<(Open, Pending<'a>)>,
    at: SystemTime,
) -> Option<Vec<Open>> {
    let (named, file) = ctx.state(|s| {
        let record = s.record.as_ref().ok()?;
        Some((record::open(record), record.request().file().clone()))
    })?;
    for action in &named {
        if !started.contains(action) {
            started.push(action.clone());
            if *action != Open::Answer {
                waiting.push((action.clone(), begin(ctx, &file, action, at)));
            }
        }
    }
    waiting.retain(|(action, _)| named.contains(action));
    (!named.is_empty()).then_some(named)
}

/// Waits for the next task's ends: every end that is ready, or none where a handler changed what
/// the record names from `named`. The wait on the record takes a token of its own, so a cancel
/// request reaches the record as the cancelled timers' and activities' ends, as it reached the
/// first increment's workflow.
async fn next_task(
    ctx: &WorkflowContext<DashboardUpdate>,
    waiting: &mut Vec<(Open, Pending<'_>)>,
    named: Vec<Open>,
) -> Vec<WorkflowResult<Event>> {
    let detached = WorkflowCancellationToken::new();
    let options = WaitConditionOptions::builder()
        .cancellation_token(detached)
        .build();
    let renamed = move |s: &DashboardUpdate| {
        let record = s.record.as_ref().ok();
        record.is_none_or(|record| record::open(record) != named)
    };
    let mut renamed = pin!(ctx.wait_condition_with_options(renamed, options));
    poll_fn(|cx| {
        let mut ends = Vec::new();
        waiting.retain_mut(|(_, end)| match end.as_mut().poll(cx) {
            Poll::Ready(end) => {
                ends.push(end);
                false
            }
            Poll::Pending => true,
        });
        if ends.is_empty() && renamed.as_mut().poll(cx).is_pending() {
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
        Open::Lay { name, version } => {
            let input = Assignment {
                file,
                name: name.clone(),
                version,
            };
            let laid = ctx.execute_activity(Activities::assign, input, options(ACTIVITY_ATTEMPTS));
            Box::pin(async move {
                let ok = laid.await.is_ok();
                Ok(Event::Laid { name, version, ok })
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
