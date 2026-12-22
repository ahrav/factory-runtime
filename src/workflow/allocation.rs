//! The allocation of one namespace as one Temporal workflow (D2 of the specification of scaling).
//! Its state is the allocation's record ([`crate::allocation::record`]): the record starts empty,
//! and each workflow task that brings a change or a duty's tell applies them by `task`, at the
//! task's time, in the order of the task's signals; nothing else changes the record. It runs on a
//! task queue of its own, [`ALLOCATION_QUEUE`], which the worker polls beside the duties' queue,
//! so a worker of a build that holds no allocation takes no task of it; and under one id a
//! namespace, [`ALLOCATION_ID`]. The first change starts it, sent as a signal with start, and
//! nothing else does: neither the worker, nor a request, nor a tell starts it.
//!
//! A change is a signal and a tell is a signal; the workflow takes no update. A payload of either
//! that does not read changes nothing, so no signal fails a task, but for one that the SDK takes
//! as a reference to external storage, which fails ahead of the handler. The driver starts no
//! activity and no timer, whatever the record names open. A query, `allocation`, reads the record
//! out and changes nothing.
//!
//! The turn of the allocation's history: at a task that brings a change or a tell and at which the
//! engine suggests a new history, the run continues as a new one under the same id, whose one
//! input is the record whole in its carried form ([`Record::carry`]), so the engine's counts of a
//! run's events and signals start again. The new run stands on [`ALLOCATION_QUEUE`], also behind a
//! run that an earlier build started on the duties' queue, which moves at its next turn and not at
//! once. The engine refuses a turn while a signal that the task
//! did not read waits, and the next task, which reads that signal as well, turns.

use std::error::Error;

use serde::{Deserialize, Serialize};
use temporalio_client::errors::{WorkflowInteractionError, WorkflowQueryError, WorkflowStartError};
use temporalio_client::tonic::{Code, Status};
use temporalio_client::{
    Client, QueryRejectCondition, WorkflowExecutionStatus, WorkflowIdReusePolicy,
    WorkflowQueryOptions, WorkflowSignalOptions, WorkflowStartOptions,
};
use temporalio_common::data_converters::RawValue;
use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::{
    ContinueAsNewOptions, SyncWorkflowContext, WorkflowContext, WorkflowContextView, WorkflowResult,
};

use super::{capped, detached, json, json_data};
use crate::allocation::record::{task, Event, Record};

/// The allocation's id in the engine. A request's id is refused by its `.`, so no update of a
/// request takes it.
pub const ALLOCATION_ID: &str = "factory-runtime.allocation";

/// The patch whose marker a turn writes, its name ended by the history's length at the turn's
/// task, so each task asks a patch of its own. A run that a build with no turn drove past the
/// engine's suggestion replays with no turn, since its history holds no marker, and turns at its
/// next task. Under one name for every task such a run would never turn: the library keeps a
/// patch's first answer, a replayed task's, for the rest of the task in progress.
const TURN: &str = "allocation-turn";

/// A working value: the most bytes of a carried record that a turn hands on. The pinned server
/// ends a run whose turn carries more than 2 MiB (2,097,152 bytes), so a run whose record is
/// larger than this goes on in its own history.
const CARRY_CAP: usize = 2_000_000;
/// The task queue of the allocation alone: a worker that meets a read of a workflow it does not
/// hold serves nothing more, so a new allocation's tasks stay off the duties' queue, which a
/// worker of every build polls. The duties' worker holds one registration of the workflow, for a
/// run that an earlier build of `main` left on that queue, until its next turn.
pub const ALLOCATION_QUEUE: &str = "factory-runtime-allocation";

/// The allocation of one namespace.
#[workflow]
#[derive(Default)]
pub struct Allocation {
    /// The allocation's record.
    record: Record,
    /// The changes and tells that the signals of the task in progress brought, in their order.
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
    /// Starts from the record that [`begun`] gives for the run's input. Where it gives none, as for
    /// a form that a later build writes, the run panics, which fails the task and leaves the run
    /// open with its input whole, for a worker whose build reads it; it is read here and in no
    /// `init`, a panic of which the library leaves uncaught, so that it ends the worker.
    ///
    /// Then applies each task's changes and tells, once its signals are in, by `task` at the task's
    /// time, and turns the history where the engine suggests it and [`carried`] gives the record.
    /// The wait takes a token of its own, so a cancel request ends no allocation. A task with no
    /// time panics, which fails the task and leaves the run open; core stamps each task's time from
    /// its history.
    #[run]
    pub async fn run(ctx: &mut WorkflowContext<Self>, input: RawValue) -> WorkflowResult<()> {
        let ctx = &*ctx;
        let begun = begun(&input, ctx.info().continued_from_run_id().is_some());
        let record = begun.unwrap_or_else(|e| panic!("the carried record does not read: {e}"));
        ctx.state_mut(|s| s.record = record);
        loop {
            let changed = |s: &Self| !s.events.is_empty();
            let _ = ctx.wait_condition_with_options(changed, detached()).await;
            let at = ctx
                .workflow_time()
                .expect("the engine stamps each task's time");
            ctx.state_mut(|s| {
                let events = std::mem::take(&mut s.events);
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
