//! The allocation of one namespace as one Temporal workflow (D2 of the specification of scaling).
//! Its state is the allocation's record ([`crate::allocation::record`]): the record starts empty,
//! and each workflow task applies what it brings, changes, duties' tells, leads' answers and the
//! ends of what the driver started, by `task`, at the task's time; nothing else changes the
//! record. It runs on a
//! task queue of its own, [`ALLOCATION_QUEUE`], which the worker polls beside the duties' queue,
//! so a worker of a build that holds no allocation takes no task of it; and under one id a
//! namespace, [`ALLOCATION_ID`]. The first change starts it, sent as a signal with start, and
//! nothing else does: neither the worker, nor a request, nor a tell starts it.
//!
//! A change, a tell and an answer are signals; the workflow takes no update. A payload of one
//! that does not read changes nothing, so no signal fails a task, but for one that the SDK takes
//! as a reference to external storage, which fails ahead of the handler. A query, `allocation`,
//! reads the record out and changes nothing.
//!
//! The driver starts what the record names open, each once, and hands each end to the record: a
//! move and a laying as an activity ([`LeadActivities`]) on the allocation's own queue, and the
//! one timer, whose wake brings a task with no event. A move of unknown end is named again and so
//! sent again. A run that a build with no driver wrote replays with none of it, and its first task
//! under this build that names something open starts it ([`DRIVER`]).
//!
//! The turn of the allocation's history: at a task at which the
//! engine suggests a new history, the run continues as a new one under the same id, whose one
//! input is the record whole in its carried form ([`Record::carry`]), so the engine's counts of a
//! run's events and signals start again. The new run stands on [`ALLOCATION_QUEUE`], as each run
//! that this build serves does. The engine refuses a turn while a signal that the task
//! did not read waits, and the next task, which reads that signal as well, turns. The new run's
//! first task starts again what the carried record names open; the closed run's activities end for
//! nothing, so a move's first outcome is read by its second send and a laid file is found laid.

use std::error::Error;
use std::future::{poll_fn, Future};
use std::pin::{pin, Pin};
use std::task::Poll;
use std::time::{Duration, SystemTime};

use futures::FutureExt;

use serde::{Deserialize, Serialize};
use temporalio_client::errors::{WorkflowInteractionError, WorkflowQueryError, WorkflowStartError};
use temporalio_client::tonic::{Code, Status};
use temporalio_client::{
    Client, QueryRejectCondition, WorkflowExecutionStatus, WorkflowIdReusePolicy,
    WorkflowQueryOptions, WorkflowSignalOptions, WorkflowStartOptions,
};
use temporalio_common::data_converters::RawValue;
use temporalio_common::RetryPolicy;
use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::{
    ActivityCancellationType, ActivityCloseTimeouts, ActivityOptions, ContinueAsNewOptions,
    SyncWorkflowContext, TimerOptions, WorkflowCancellationToken, WorkflowContext,
    WorkflowContextView, WorkflowResult,
};

use super::activities::{LeadActivities, LeadInstruction};
use super::{
    capped, detached, json, json_data, options, ACTIVITY_TIMEOUT, DOUBLING, HEARTBEAT_TIMEOUT,
    TRANSFER_TIMEOUT,
};
use crate::allocation::lead_instruction;
use crate::allocation::record::{open, task, Ended, Event, Open, Record};

/// The allocation's id in the engine. A request's id is refused by its `.`, so no update of a
/// request takes it.
pub const ALLOCATION_ID: &str = "factory-runtime.allocation";

/// The patch whose marker a turn writes, its name ended by the history's length at the turn's
/// task, so each task asks a patch of its own. A run that a build with no turn drove past the
/// engine's suggestion replays with no turn, since its history holds no marker, and turns at its
/// next task. Under one name for every task such a run would never turn: the library keeps a
/// patch's first answer, a replayed task's, for the rest of the task in progress.
const TURN: &str = "allocation-turn";

/// The patch whose marker the driver's first start of a run writes, its name ended by the
/// history's length at that task, as [`TURN`]'s is and for the same reason. The tasks that a build
/// with no driver completed answer no on a replay, so what the record named in them and has
/// settled since is not commanded late, and the first task behind them starts what it names then.
/// The answer stands for the rest of the run.
const DRIVER: &str = "allocation-driver";

/// A working value: how many items the driver has open at once. The pinned server fails a workflow
/// task that would leave a run with more than 2,000 pending activities, its default of
/// `limit.numPendingActivities.error`, and would fail it at every try.
const AT_ONCE: usize = 1_000;

/// A working value: how many of those items are layings at most. A laying is tried with no count of
/// attempts, so where every one is tried again and again, the other half stays for moves.
const LAYINGS_AT_ONCE: usize = 500;

/// A working value: the most bytes of names and paths in the inputs of what one task begins, each
/// counted as JSON writes it, a control character in up to six bytes and a quote in two. The task's
/// first item begins whatever its size. The pinned server takes no message above 4 MiB, the default
/// of its gRPC library, and ends a run whose completion it refuses for its size. The fixed words of
/// [`AT_ONCE`] items add under 1 MiB, and a read-out that travels beside them 1 MiB more.
const BYTES_AT_ONCE: usize = 1024 * 1024;

/// A working value: the most bytes of a carried record that a turn hands on. The pinned server
/// ends a run whose turn carries more than 2 MiB (2,097,152 bytes), so a run whose record is
/// larger than this goes on in its own history.
const CARRY_CAP: usize = 2_000_000;
/// The task queue of the allocation alone: a worker that meets a read of a workflow it does not
/// hold serves nothing more, so a new allocation's tasks stay off the duties' queue, which a
/// worker of every build polls. The duties' worker does not register the workflow: a run that an
/// unreleased build left on the duties' queue of the earlier name is served by no worker of this
/// build.
pub const ALLOCATION_QUEUE: &str = "factory-runtime-allocation";

/// The allocation of one namespace.
#[workflow]
#[derive(Default)]
pub struct Allocation {
    /// The allocation's record.
    record: Record,
    /// What the signals of the task in progress brought, in their order.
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

/// An asked lead's answer as it travels: the lead's number and the name it serves under.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    lead: u64,
    name: String,
}

#[workflow_methods]
impl Allocation {
    /// Starts from the record that [`begun`] gives for the run's input. Where it gives none, as for
    /// a form that a later build writes, the run panics, which fails the task and leaves the run
    /// open with its input whole, for a worker whose build reads it; it is read here and in no
    /// `init`, a panic of which the library leaves uncaught, so that it ends the worker.
    ///
    /// Then reads the record at the first task's time with the events that task brought, so that
    /// nothing is started that they or a deadline have ended since the turn. From there it starts
    /// what the record names open, waits for the next task, applies what it brought by
    /// `task` at the task's time, and turns the history where the engine suggests it and
    /// [`carried`] gives the record, ahead of any further start. A task with no
    /// time panics, which fails the task and leaves the run open; core stamps each task's time from
    /// its history.
    #[run]
    pub async fn run(ctx: &mut WorkflowContext<Self>, input: RawValue) -> WorkflowResult<()> {
        let ctx = &*ctx;
        let begun = begun(&input, ctx.info().continued_from_run_id().is_some());
        let record = begun.unwrap_or_else(|e| panic!("the carried record does not read: {e}"));
        let now = || {
            ctx.workflow_time()
                .expect("the engine stamps each task's time")
        };
        ctx.state_mut(|s| s.record = task(record, std::mem::take(&mut s.events), now()));
        let (mut started, mut drives) = (Vec::new(), false);
        loop {
            let named = ctx.state(|s| open(&s.record));
            let asked = || ctx.patched(&format!("{DRIVER}-{}", ctx.history_length()));
            drives = drives || (!named.is_empty() && asked());
            if drives {
                start(ctx, &mut started, named, now());
            }
            let ends = next_task(ctx, &mut started).await;
            let at = now();
            ctx.state_mut(|s| {
                let mut events = std::mem::take(&mut s.events);
                events.extend(ends);
                s.record = task(std::mem::take(&mut s.record), events, at);
            });
            if !ctx.continue_as_new_suggested() {
                continue;
            }
            if let Some(input) = ctx.state(|s| carried(&s.record)) {
                if ctx.patched(&format!("{TURN}-{}", ctx.history_length())) {
                    let options =
                        ContinueAsNewOptions::builder().task_queue(ALLOCATION_QUEUE.into());
                    ctx.continue_as_new(input, options.build())?;
                }
            }
        }
    }

    /// Takes a change in any form of payload: one JSON payload of an object with the string
    /// fields `path` and `text` and the whole number `expect`, and no other field, is a change,
    /// and any other input changes nothing. A payload the SDK takes as a reference to external
    /// storage fails ahead of this handler.
    #[signal]
    pub fn change(&mut self, _ctx: &mut SyncWorkflowContext<Self>, input: RawValue) {
        let change = json_data(&input).and_then(|data| serde_json::from_slice(&data).ok());
        if let Some(Change { path, text, expect }) = change {
            self.events.push(Event::Change { path, text, expect });
        }
    }

    /// Takes a duty's tell in any form of payload: one JSON payload that reads as a duty's
    /// summary is a tell, which the task hands to the record, and any other input changes
    /// nothing. A payload the SDK takes as a reference to external storage fails ahead of this
    /// handler. The pinned server takes no signal whose input holds more than 2 MiB.
    #[signal]
    pub fn tell(&mut self, _ctx: &mut SyncWorkflowContext<Self>, input: RawValue) {
        let summary = json_data(&input).and_then(|data| serde_json::from_slice(&data).ok());
        self.events.extend(summary.map(Event::Tell));
    }

    /// Takes an asked lead's answer in any form of payload: one JSON payload of an object with the
    /// whole number `lead` and the string `name`, and no other field, is an answer, which the task
    /// hands to the record to judge, and any other input changes nothing.
    #[signal]
    pub fn answer(&mut self, _ctx: &mut SyncWorkflowContext<Self>, input: RawValue) {
        let answer = json_data(&input).and_then(|data| serde_json::from_slice(&data).ok());
        if let Some(Answer { lead, name }) = answer {
            self.events.push(Event::Answer { lead, name });
        }
    }

    /// The record read out; it reads the record alone and changes nothing. Where [`capped`]
    /// refuses the read-out, it ends with that refusal.
    #[query]
    pub fn allocation(
        &self,
        _ctx: &WorkflowContextView,
    ) -> Result<String, Box<dyn Error + Send + Sync>> {
        Ok(capped(self.record.read_out())?)
    }
}

/// How the driver reads an end: as the record's event, or none for the timer's.
type End<'a> = Pin<Box<dyn Future<Output = Option<Event>> + 'a>>;

/// What the driver started for the open item `item`, with the token that cancels it.
struct Started<'a> {
    item: Open,
    token: WorkflowCancellationToken,
    end: End<'a>,
}

/// Does for `named` what [`plan`] says, at the task's time `at`. An activity takes a token that
/// `started` alone holds, so a cancel request ends none; one that is cancelled stays in `started`
/// until its end is read, and a cancelled timer has none.
fn start<'a>(
    ctx: &'a WorkflowContext<Allocation>,
    started: &mut Vec<Started<'a>>,
    named: Vec<Open>,
    at: SystemTime,
) {
    let standing: Vec<&Open> = started.iter().map(|s| &s.item).collect();
    let (begins, cancels) = plan(&standing, named);
    for s in started.iter().filter(|s| cancels.contains(&s.item)) {
        s.token.cancel();
    }
    started.retain(|s| !matches!(s.item, Open::Timer { .. }) || !s.token.is_cancelled());
    for item in begins {
        let token = WorkflowCancellationToken::new();
        let end = begin(ctx, &token, item.clone(), at);
        started.push(Started { item, token, end });
    }
}

/// What a task begins of `named` and what it cancels, where the items `standing` run. An item that
/// runs is not begun again. One timer stands: one that is due no later than the named one goes on,
/// since its wake decides nothing and the task behind it starts the one then named, and a later one
/// is cancelled for it. The ask of a retired lead that is still tried is cancelled, and the
/// retirement begins once that ask has ended, so no ask is laid behind a retirement. An activity past
/// [`AT_ONCE`] waits for an end, whose task names it again. So does one past [`BYTES_AT_ONCE`],
/// which counts what this task begins alone: the next task, by an end of those begun, a signal or
/// the timer, begins more, also where those are tried again. Moves go ahead of layings, and a laying
/// past [`LAYINGS_AT_ONCE`] waits, so layings that stand hold no more than those places from moves.
fn plan(standing: &[&Open], mut named: Vec<Open>) -> (Vec<Open>, Vec<Open>) {
    named.sort_by_key(|item| matches!(item, Open::Lay { .. }));
    let written = |text: &str| serde_json::to_string(text).expect("a text encodes").len();
    let size = |item: &Open| match item {
        Open::Lay {
            scope,
            responsibility,
            file,
            ..
        } => written(scope) + written(responsibility) + written(&file.to_string_lossy()),
        Open::Move(change) => {
            written(&change.request) + written(&change.from) + written(&change.to)
        }
        Open::Timer { .. } => 0,
    };
    let mut bytes = 0;
    let (mut begins, mut cancels) = (Vec::new(), Vec::new());
    let activity = |item: &&Open| !matches!(item, Open::Timer { .. });
    let running = standing.iter().copied().filter(activity).count();
    let laying = |item: &&Open| matches!(item, Open::Lay { .. });
    let lays = standing.iter().copied().filter(laying).count();
    for item in named {
        let stands = |s: &&Open| match (s, &item) {
            (Open::Timer { due: stood }, Open::Timer { due }) => stood <= due,
            (stood, item) => *stood == item,
        };
        if standing.iter().any(stands) {
            continue;
        }
        let yields = |s: &&&Open| match (s, &item) {
            (Open::Timer { .. }, Open::Timer { .. }) => true,
            (Open::Lay { number: ask, .. }, Open::Lay { number, .. }) => ask == number,
            _ => false,
        };
        let ahead = standing.iter().find(yields).map(|s| (*s).clone());
        let full = running + begins.iter().filter(activity).count() >= AT_ONCE
            || (laying(&&item) && lays + begins.iter().filter(laying).count() >= LAYINGS_AT_ONCE)
            || (bytes > 0 && bytes + size(&item) > BYTES_AT_ONCE);
        if matches!(item, Open::Timer { .. }) || (ahead.is_none() && !full) {
            bytes += size(&item);
            begins.push(item);
        }
        cancels.extend(ahead);
    }
    (begins, cancels)
}

/// Starts `item` at the task's time `at` under `token`, and returns its end. A move is one engine
/// attempt of [`TRANSFER_TIMEOUT`], and an end that reports neither taken nor refused is unknown.
/// A laying is tried with no count of attempts, so one that fails for good is one no try cures,
/// and one that is cancelled ends once no try of it runs.
fn begin<'a>(
    ctx: &'a WorkflowContext<Allocation>,
    token: &WorkflowCancellationToken,
    item: Open,
    at: SystemTime,
) -> End<'a> {
    match item {
        Open::Timer { due } => {
            // The due moment that a turn carried can have passed, and the server takes no timer
            // of 0.
            let wait = due.duration_since(at).unwrap_or_default();
            let timer = TimerOptions::builder(wait.max(Duration::from_millis(1)));
            let fired = ctx.timer(timer.cancellation_token(token.clone()).build());
            Box::pin(fired.map(|_| None))
        }
        Open::Lay {
            scope,
            responsibility,
            number: lead,
            retire,
            file,
        } => {
            let text = lead_instruction(&scope, &responsibility, lead, retire);
            let mut options = options(ACTIVITY_TIMEOUT, DOUBLING, None, at, token);
            options.heartbeat_timeout = Some(HEARTBEAT_TIMEOUT);
            options.cancellation_type = ActivityCancellationType::WaitCancellationCompleted;
            let input = LeadInstruction { file, text };
            let laid = ctx.execute_activity(LeadActivities::lay, input, options);
            Box::pin(laid.map(move |laid| {
                let ok = laid.is_ok();
                Some(Event::Laid { lead, retire, ok })
            }))
        }
        Open::Move(change) => {
            let (request, expect) = (change.request.clone(), change.expect);
            let bound = ActivityCloseTimeouts::StartToClose(TRANSFER_TIMEOUT);
            let options = ActivityOptions::with_close_timeouts(bound)
                .retry_policy(RetryPolicy::builder().maximum_attempts(1).build())
                .cancellation_token(token.clone())
                .build();
            let sent = ctx.execute_activity(LeadActivities::transfer, change, options);
            Box::pin(sent.map(move |sent| {
                let ended = sent.unwrap_or(Ended::Unknown);
                Some(Event::Moved {
                    request,
                    expect,
                    ended,
                })
            }))
        }
    }
}

/// Waits for a task that brings a signal's event or an end of something `started`, and returns
/// the ends, none for the timer's. The wait takes a token of its own, so a cancel request ends no
/// allocation.
async fn next_task(
    ctx: &WorkflowContext<Allocation>,
    started: &mut Vec<Started<'_>>,
) -> Vec<Event> {
    let signalled = |s: &Allocation| !s.events.is_empty();
    let mut signalled = pin!(ctx.wait_condition_with_options(signalled, detached()));
    poll_fn(|cx| {
        let stood = started.len();
        let mut ends = Vec::new();
        started.retain_mut(|s| match s.end.as_mut().poll(cx) {
            Poll::Ready(end) => {
                ends.extend(end);
                false
            }
            Poll::Pending => true,
        });
        if started.len() == stood && signalled.as_mut().poll(cx).is_pending() {
            return Poll::Pending;
        }
        Poll::Ready(ends)
    })
    .await
}

/// The record that a run starts from: the empty one for a first run, which has no input, and for
/// any other input the record that the turn ahead of the run carried. A run that `continues`
/// another with no input has lost its record, and gets none: an empty one would stand at version 0
/// in its place.
fn begun(input: &RawValue, continues: bool) -> Result<Record, String> {
    if input.payloads.is_empty() {
        return match continues {
            true => Err("the run continues another and its input is empty".to_owned()),
            false => Ok(Record::default()),
        };
    }
    let data = json_data(input).ok_or("it is not one JSON payload")?;
    Record::carried(&data)
}

/// The input of the run that a turn starts, `record` in its carried form as one JSON payload, or
/// none where the form holds more than [`CARRY_CAP`] bytes.
fn carried(record: &Record) -> Option<RawValue> {
    let input = json(&record.carry());
    let bytes: usize = input.payloads.iter().map(|p| p.data.len()).sum();
    (bytes <= CARRY_CAP).then_some(input)
}

/// Why a change's signal was not taken, or has no outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsent {
    /// The engine refused the signal at its limit of signals of one run, so the change is not
    /// taken. A turn of the history starts that count again.
    Full,
    /// The call that sent it failed with no outcome: the description of the server's code alone,
    /// since the server's message can name the run.
    Failed(&'static str),
}

/// The pinned server's words for a signal above its limit of signals of one run, which it gives
/// with the code of an invalid argument to a signal and to a signal with start alike.
const SIGNALS_FULL: &str = "exceeded workflow execution limit for signal events";

/// What a status that the server answered a change's signal with says.
fn refused(status: &Status) -> Result<(), Unsent> {
    match status.code() {
        // The SDK hands the server's refusal of a start over a closed run on as a status.
        Code::AlreadyExists => Ok(()),
        Code::InvalidArgument if status.message() == SIGNALS_FULL => Err(Unsent::Full),
        code => Err(Unsent::Failed(code.description())),
    }
}

/// Sends `change` to the allocation of the client's namespace, and returns why where the engine
/// did not take it or no outcome came. A change that expects version 0 goes as a signal with
/// start, which starts the allocation where none runs, under the policy that refuses an id whose
/// run has closed; any other goes as a signal alone. A refusal of either, as reaching no run that
/// may take it, is an outcome: the read behind it says whether no allocation stands or it has
/// ended.
pub async fn send_change(client: &Client, change: &Change) -> Result<(), Unsent> {
    let input = json(&serde_json::to_value(change).expect("a change encodes"));
    let failed = Err(Unsent::Failed(Code::Unknown.description()));
    if change.expect == 0 {
        let options = WorkflowStartOptions::new(ALLOCATION_QUEUE, ALLOCATION_ID)
            .id_reuse_policy(WorkflowIdReusePolicy::RejectDuplicate)
            .build();
        let sent = client.signal_with_start_workflow(
            Allocation::run,
            RawValue::new(Vec::new()),
            Allocation::change,
            input,
            options,
        );
        match sent.await {
            Ok(_) => Ok(()),
            Err(WorkflowStartError::Rpc(status)) => refused(&status),
            Err(_) => failed,
        }
    } else {
        let handle = client.get_workflow_handle::<Allocation>(ALLOCATION_ID);
        let sent = handle.signal(Allocation::change, input, WorkflowSignalOptions::default());
        match sent.await {
            Ok(()) | Err(WorkflowInteractionError::NotFound(_)) => Ok(()),
            Err(WorkflowInteractionError::Rpc(status)) => refused(&status),
            Err(_) => failed,
        }
    }
}

/// Sends the answer of the asked lead `lead` in the name `name` to the allocation of the client's
/// namespace: `true` once the engine took the signal, and `false` where it holds no open
/// allocation. The record judges the answer at its next task.
pub async fn answer_lead(client: &Client, lead: u64, name: String) -> Result<bool, Unsent> {
    let input = json(&serde_json::to_value(Answer { lead, name }).expect("an answer encodes"));
    let handle = client.get_workflow_handle::<Allocation>(ALLOCATION_ID);
    let sent = handle.signal(Allocation::answer, input, WorkflowSignalOptions::default());
    match sent.await {
        Ok(()) => Ok(true),
        Err(WorkflowInteractionError::NotFound(_)) => Ok(false),
        Err(WorkflowInteractionError::Rpc(status)) => refused(&status).map(|()| false),
        Err(_) => Err(Unsent::Failed(Code::Unknown.description())),
    }
}

/// What a read of the allocation found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// The record's read-out, as a worker gave it.
    Read(String),
    /// The engine holds no allocation of the namespace.
    Absent,
    /// The allocation of the namespace has ended: its run closed, and no turn continued it.
    Ended,
    /// No read-out came, also where the run is paused and where a turn closed the run between the
    /// engine's lookup of the id and its read.
    Unknown,
}

/// Reads the allocation of the client's namespace out by one query of the run that the id alone
/// names, which the engine refuses where that run is not open.
pub async fn read_allocation(client: &Client) -> Standing {
    let handle = client.get_workflow_handle::<Allocation>(ALLOCATION_ID);
    let options = WorkflowQueryOptions::builder()
        .reject_condition(QueryRejectCondition::NotOpen)
        .build();
    standing(handle.query(Allocation::allocation, (), options).await)
}

/// What the query's end says: a refusal for a closed run is an ended allocation, and one for a
/// run that continued as new, for a paused run, or that names no status, is no read-out, as every
/// other error is but the engine's word that it holds no such run. The pinned server resolves the
/// id to its current run ahead of its look at that run's status, so a turn between the two has it
/// refuse the query for the run that turned, while the allocation stands in the next one.
fn standing(queried: Result<String, WorkflowQueryError>) -> Standing {
    use WorkflowExecutionStatus::{Canceled, Completed, Failed, Terminated, TimedOut};
    match queried {
        Ok(text) => Standing::Read(text),
        Err(WorkflowQueryError::NotFound(_)) => Standing::Absent,
        Err(WorkflowQueryError::Rejected {
            status: Some(Completed | Failed | Canceled | Terminated | TimedOut),
        }) => Standing::Ended,
        Err(_) => Standing::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a task begins and cancels, by hand. A timer due no later than the named one goes on,
    /// and a later one gives way to it. A move that runs is not begun again. A retirement waits
    /// while its own lead's ask still runs, which is cancelled, and another lead's ask runs on.
    /// Of 1,500 moves the first 1,000 begin, and with those running and 10 of them ended, 10
    /// more; the timer begins past the bound. Of 25 asks of a 180,000-letter scope, some 4.5 MB,
    /// 5 begin behind the move named after them, and 5 more where those are tried again; an ask
    /// past the bound of bytes begins alone. Rejects an ask laid behind its retirement, a second timer,
    /// an activity started twice, and a task whose activities pass the server's 2,000 or its 4 MiB
    /// a message, which fails at every try or ends the run.
    #[test]
    fn a_task_begins_what_is_named_inside_its_bounds() {
        let timer = |seconds| Open::Timer {
            due: std::time::UNIX_EPOCH + Duration::from_secs(seconds),
        };
        let ask = |scope: String, number, retire| Open::Lay {
            scope,
            responsibility: "board".to_owned(),
            number,
            retire,
            file: format!("/leads/{number}/{retire}").into(),
        };
        let lay = |number, retire| ask("reports".to_owned(), number, retire);
        let moved = |number: usize| {
            Open::Move(crate::allocation::Move {
                request: format!("d-{number}"),
                from: "ada".to_owned(),
                to: "kai".to_owned(),
                expect: 1,
            })
        };
        let none = Vec::new;
        let rows = [
            (vec![timer(5)], vec![timer(9)], (none(), none())),
            (
                vec![timer(9)],
                vec![timer(5)],
                (vec![timer(5)], vec![timer(9)]),
            ),
            (
                vec![moved(1)],
                vec![moved(1), moved(2)],
                (vec![moved(2)], none()),
            ),
            (
                vec![lay(1, false), lay(2, false)],
                vec![lay(1, true), lay(2, false)],
                (none(), vec![lay(1, false)]),
            ),
            (
                vec![lay(2, false)],
                vec![lay(1, true)],
                (vec![lay(1, true)], none()),
            ),
        ];
        for (standing, named, by_hand) in rows {
            let standing: Vec<&Open> = standing.iter().collect();
            assert_eq!(plan(&standing, named), by_hand, "{standing:?}");
        }
        let all: Vec<Open> = (0..1_500).map(moved).collect();
        assert_eq!(plan(&[], all.clone()), (all[..1_000].to_vec(), none()));
        let runs: Vec<&Open> = all[10..1_000].iter().collect();
        let named = [vec![timer(5)], all[10..].to_vec()].concat();
        let more = [vec![timer(5)], all[1_000..1_010].to_vec()].concat();
        assert_eq!(plan(&runs, named), (more, none()));

        // Held with no print of the two sides, since each ask's scope is 180,000 letters.
        let asks: Vec<Open> = (1..=25)
            .map(|n| ask("s".repeat(180_000), n, false))
            .collect();
        let named = [&asks[..], &[moved(1)]].concat();
        assert!(plan(&[], named).0 == [&[moved(1)], &asks[..5]].concat());
        let refused: Vec<&Open> = asks[..5].iter().collect();
        assert!(plan(&refused, asks.clone()).0 == asks[5..10]);
        let wide = [ask("s".repeat(1_200_000), 1, false), lay(2, false)];
        assert!(plan(&[], wide.to_vec()).0 == wide[..1]);
    }

    /// Layings that stand leave half of the 1,000 places to moves, by hand: what a task begins
    /// where 500 layings, 499 layings, 1,000 moves or no item stand. Rejects one bound over moves
    /// and layings together, by which 1,000 layings that are tried again and again hold every move
    /// back; a bound of 500 on moves as well; and a bound of each kind with none over both.
    #[test]
    fn layings_that_stand_leave_half_of_the_places_to_moves() {
        let lay = |number| Open::Lay {
            scope: "reports".to_owned(),
            responsibility: "board".to_owned(),
            number,
            retire: false,
            file: format!("/leads/{number}/ask.md").into(),
        };
        let moved = |number| {
            Open::Move(crate::allocation::Move {
                request: format!("d-{number}"),
                from: "ada".to_owned(),
                to: "kai".to_owned(),
                expect: 1,
            })
        };
        let lays: Vec<Open> = (0..600).map(lay).collect();
        let moves: Vec<Open> = (0..1_000).map(moved).collect();
        let begin = |standing: &[Open], lays: &[Open], moves: &[Open], by_hand: &[Open]| {
            let runs: Vec<&Open> = standing.iter().collect();
            let (begins, cancels) = plan(&runs, [lays, moves].concat());
            let (stand, begun) = (standing.len(), begins.len());
            let holds = begins == by_hand && cancels.is_empty();
            assert!(holds, "where {stand} stand, {begun} begin");
        };
        begin(&lays[..500], &lays[500..510], &moves[..600], &moves[..500]);
        begin(&lays[..499], &lays[499..501], &[], &lays[499..500]);
        begin(&moves, &lays[..1], &[], &[]);
        begin(&[], &lays, &[], &lays[..500]);
        begin(&[], &[], &moves[..600], &moves[..600]);
    }

    /// Two layings whose names and paths hold 200,000 and 600,000 bytes, each under the bound of one
    /// task, and 1.2 MB once JSON writes a control character in six bytes and a quote in two: the
    /// first begins alone and the next task begins the other. Rejects a count of the raw bytes, by
    /// which one task's completion can pass the server's 4 MiB, which ends the allocation.
    #[test]
    fn a_task_counts_the_bytes_of_a_name_or_a_path_as_json_writes_them() {
        let two = |text: String, by_path: bool| {
            [1, 2].map(|number| Open::Lay {
                scope: if by_path { "reports" } else { &text }.to_owned(),
                responsibility: "board".to_owned(),
                number,
                retire: false,
                file: if by_path { &text } else { "/leads/ask.md" }.into(),
            })
        };
        let path = two("\u{1}".repeat(100_000), true);
        for named in [path, two("\"".repeat(300_000), false)] {
            assert!(plan(&[], named.to_vec()).0 == named[..1]);
            assert!(plan(&[&named[0]], named.to_vec()).0 == named[1..]);
        }
    }

    /// How a run starts, by hand: a first run with no input from the empty record; one that
    /// continues another from the record it carried, here at version 1; and one that continues
    /// another with no input, or with a payload of another encoding, from none. Rejects a
    /// continued run that lost its input and starts at version 0, whose limits, duties and leads
    /// are gone with no failed task.
    #[test]
    fn a_continued_run_with_no_input_does_not_start_empty() {
        let none = RawValue::new(Vec::new());
        assert_eq!(begun(&none, false), Ok(Record::default()));
        let lost = "the run continues another and its input is empty";
        assert_eq!(begun(&none, true), Err(lost.to_owned()));

        let text = r#"{"version": 0, "instructions": "leads", "limits": []}"#.to_owned();
        let path = "/factory/limits.json".to_owned();
        let change = Event::Change {
            path,
            text,
            expect: 0,
        };
        let held = task(Record::default(), vec![change], std::time::UNIX_EPOCH);
        let mut input = carried(&held).expect("the record is carried");
        let read = begun(&input, true).expect("the carried record reads");
        assert_eq!((read.allocation_version(), &read), (1, &held));
        input.payloads[0].metadata.clear();
        assert!(begun(&input, true).is_err());
    }

    /// The input of a turn, by the bytes of its one payload: the empty record's stands, with the
    /// record the next run's reader takes; a record whose carried form holds 2,000,000 bytes, by
    /// the length of its summary's scope, is carried, and one of a byte more is not. Rejects a turn
    /// that carries whatever its size, or up to a bound of its own above the 2 MiB at which the
    /// pinned server ends the run, and a bound one byte off the stated one.
    #[test]
    fn a_turn_carries_no_record_above_its_bound() {
        let input = carried(&Record::default()).expect("the empty record is carried");
        let data = json_data(&input).expect("one JSON payload");
        assert_eq!(Record::carried(&data), Ok(Record::default()));

        let at = std::time::UNIX_EPOCH;
        let record = |scope: usize| {
            let summary = serde_json::json!({
                "request": "d-1", "number": 1, "scope": "s".repeat(scope), "responsibility": "board",
                "accepted_at": at, "closes_by": at + std::time::Duration::from_secs(60),
                "authority_version": 1, "state": "held", "work_state": "idle", "may_move": true
            });
            let tell = Event::Tell(serde_json::from_value(summary).expect("a summary"));
            task(Record::default(), vec![tell], at)
        };
        let bytes = |record: &Record| record.carry().to_string().len();
        let rest = bytes(&record(1)) - 1;
        for (form, turns) in [(2_000_000, true), (2_000_001, false)] {
            let held = record(form - rest);
            assert_eq!((held.duties().count(), bytes(&held)), (1, form));
            assert_eq!(carried(&held).is_some(), turns, "{form}");
        }
    }

    /// Each refusal of a change's signal by hand, the first with the code and the words that the
    /// pinned server gave a run's 10,001st signal: that one is the engine's limit; a start
    /// refused over a closed run is an answer, which the read behind it settles; and another
    /// invalid argument, as of a payload above the server's limit, a busy server and no server
    /// are failed calls, by their code. Rejects the limit read as a failed call, whose line says
    /// that a repeat settles it.
    #[test]
    fn a_signal_refused_at_the_engine_s_limit_is_told_from_a_failed_call() {
        let full = Status::invalid_argument("exceeded workflow execution limit for signal events");
        assert_eq!(refused(&full), Err(Unsent::Full));
        assert_eq!(refused(&Status::already_exists("a closed run")), Ok(()));
        for status in [
            Status::invalid_argument("Blob data size exceeds limit."),
            Status::resource_exhausted("busy"),
            Status::unavailable("no server"),
        ] {
            let failed = Err(Unsent::Failed(status.code().description()));
            assert_eq!(refused(&status), failed, "{status}");
        }
    }

    /// Each end of the query by hand: a read-out is read; the engine's word that it holds no run
    /// is no allocation; a refusal for each status that ends an allocation is an ended one; a
    /// refusal for a run that continued as new, for a paused run, one with no status, a busy or
    /// not-ready status and a failed query are no read-out.
    /// Rejects a run that turned read as an ended allocation, where the allocation stands in the
    /// next run, a paused run read as ended, where its change still stands and applies behind the
    /// pause, and a refused or failed read taken for no allocation, which a change that expects
    /// 1 or more would end at 1 as version 0.
    #[test]
    fn the_query_s_end_says_whether_an_allocation_stands() {
        use WorkflowExecutionStatus::*;
        let rejected = |status| Err(WorkflowQueryError::Rejected { status });
        let closed = [Completed, Failed, Canceled, Terminated, TimedOut];
        for status in closed {
            assert_eq!(
                standing(rejected(Some(status))),
                Standing::Ended,
                "{status:?}"
            );
        }
        let unknown = [
            rejected(Some(ContinuedAsNew)),
            rejected(Some(Paused)),
            rejected(None),
            Err(WorkflowQueryError::Rpc(Status::resource_exhausted("busy"))),
            Err(WorkflowQueryError::Rpc(Status::failed_precondition(
                "not ready",
            ))),
            Err(WorkflowQueryError::Rpc(Status::invalid_argument(
                "query failed",
            ))),
        ];
        for queried in unknown {
            let row = format!("{queried:?}");
            assert_eq!(standing(queried), Standing::Unknown, "{row}");
        }
        let absent = Err(WorkflowQueryError::NotFound(Status::not_found("no run")));
        assert_eq!(standing(absent), Standing::Absent);
        assert_eq!(standing(Ok("{}".into())), Standing::Read("{}".into()));
    }
}
