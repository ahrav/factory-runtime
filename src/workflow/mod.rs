//! The dashboard update as one Temporal workflow: the assignment with its handoff, the
//! application, the verification and the reply.
//!
//! The workflow is the driver of the update's record ([`crate::update::record`]): between its
//! tasks its state is the record, which the transition function alone changes. Each answer and
//! each transfer is judged in its handler, at its task's time, behind the deadlines that time
//! reaches. The engine runs a task's handlers ahead of the workflow's own code, in the order of
//! the task's jobs, in which a task's signals stand ahead of its updates: the server sequences an
//! update behind the history events of the task that takes it, and a replay rebuilds the updates
//! from the events behind those. The driver hands the ends of timers and activities to the
//! record last, starts what the record keeps open and waits for nothing else. Every wait and
//! timeout is Temporal's, and each further attempt of an action on the target is an entry the
//! record opens: each wait is a timer or an activity that the record names, and only
//! the methods of [`Activities`] touch files and processes. A query, `record`, reads the record
//! out whole and changes nothing.
//!
//! Both deadlines run from the workflow's start as the engine recorded it, so they include the
//! wait for a worker to take the first task. A deadline counts by the task's time: a timer wakes
//! the workflow at its due moment and decides nothing by itself. A timer takes no cancellation,
//! so a cancel request leaves both deadlines standing.
//!
//! A transfer is one update with no wait inside it. Its validator refuses at the door what the
//! record refuses as the earlier messages of its task left it, which leaves no event; its handler
//! compares again behind its own task's deadlines, and raises the version in the same step or
//! refuses it by value.
//!
//! Install, apply and verify are actions on the target, and each runs as one engine attempt under
//! the start-to-close bound and a heartbeat timeout, with no retry of the engine's: the record
//! counts the attempts and opens each one as an entry of its own, which the driver starts by its
//! number. The close's install and read each run inside the close's bound from their schedule, so
//! one that never starts ends there too. Laying an instruction and replying are the workflow's
//! own writes and keep three engine attempts each: a laying that runs twice lays one file, and
//! a reply that runs twice writes one result.
//! The resolution tries to the request's deadline, and a miss takes no second attempt. An
//! action that the record no longer names is left to run, and its end counts for nothing.
//!
//! The worker kills the process group of an applier or a verifier at the command's end and
//! where it runs for 60 seconds, so a command that hangs holds its activity slot no longer than
//! that, also behind a close's step that ended at its bound; an application stopped there ends
//! `unknown`, since it can have changed the target in part. A process of a command's group takes
//! no step of its own behind the report of the command's end, and the worker waits for the
//! command's own process alone.

mod activities;

pub use activities::Activities;

use std::error::Error;
use std::future::{poll_fn, Future};
use std::path::PathBuf;
use std::pin::{pin, Pin};
use std::task::Poll;
use std::time::{Duration, SystemTime};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use temporalio_client::errors::{
    WorkflowGetResultError, WorkflowInteractionError, WorkflowQueryError, WorkflowStartError,
};
use temporalio_client::tonic::Code;
use temporalio_client::{
    Client, WorkflowGetResultOptions, WorkflowHandle, WorkflowIdReusePolicy, WorkflowQueryOptions,
    WorkflowSignalOptions, WorkflowStartOptions,
};
use temporalio_common::data_converters::{
    PayloadConversionError, RawValue, SerializationContext, TemporalDeserializable,
    TemporalSerializable,
};
use temporalio_common::error::IncomingError;
use temporalio_common::protos::temporal::api::common::v1::Payload;
use temporalio_common::{HasWorkflowDefinition, RetryPolicy};
use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::{
    ActivityCloseTimeouts, ActivityExecutionError, ActivityOptions, ApplicationFailure,
    SyncWorkflowContext, TimeoutType, TimerOptions, WaitConditionOptions,
    WorkflowCancellationToken, WorkflowContext, WorkflowContextView, WorkflowResult,
};

use crate::update::record::{self, Acted, Event, Open, Read, Reading, Record};
use crate::update::{Fields, FormatError, Request, RequestFile};
use activities::{Act, Assignment, Reply};

/// The task queue on which the worker polls and the command starts the workflow.
pub const TASK_QUEUE: &str = "factory-runtime-dashboard-update";

/// The handle of an update that [`start`] started.
pub type Started = WorkflowHandle<Client, <DashboardUpdate as HasWorkflowDefinition>::Run>;

/// Starts the update of `request` on [`TASK_QUEUE`], under the request's id, refusing an id that
/// ran before. It is the one start of an update: the binary's `request` and the workload of
/// `./bench.sh` both call it, so the workload measures the start the runtime makes.
pub async fn start(client: &Client, request: Request) -> Result<Started, WorkflowStartError> {
    let input = Input::Request(request.file().clone());
    launch(client, request.id(), input).await
}

/// Starts the update of `record`, a checkpoint's, as [`start`] starts a request's: under its
/// request's id, refusing an id that ran before. It is the one start from a record.
pub async fn resume(client: &Client, record: &Record) -> Result<Started, WorkflowStartError> {
    let input = Input::Record(record.read_out());
    launch(client, record.request().id(), input).await
}

/// Waits for the install of `version`, the version that the resume behind `handle` raised, and
/// returns the resumed workflow's start time once the record shows that install returned, or a
/// refusal in one line: the target refused the install, or the update refused its start. It
/// queries the record every `interval` with no bound of its own, and passes over a query with no
/// answer.
pub async fn raised(
    handle: &Started,
    version: u64,
    interval: Duration,
) -> Result<SystemTime, String> {
    loop {
        let options = WorkflowQueryOptions::default();
        match handle.query(DashboardUpdate::record, (), options).await {
            Ok(text) => {
                let read = Record::read_in(&text).map_err(|e| e.to_string())?;
                let resumed = read.resumed().filter(|resumed| resumed.version == version);
                match resumed.map(|resumed| (resumed.installed, resumed.started_at)) {
                    Some((Some(true), at)) => return Ok(at),
                    Some((Some(false), _)) => return Err(read.ended().unwrap_or_default()),
                    _ => {}
                }
            }
            // The update's own refusal of its start fails the query and ends the update; a query
            // that fails otherwise leaves it open.
            Err(WorkflowQueryError::Rpc(failed)) if failed.code() == Code::InvalidArgument => {
                let ended = handle.get_result(WorkflowGetResultOptions::default());
                if let Err(WorkflowGetResultError::Failed(_)) = ended.await {
                    let why = failed.message().escape_debug();
                    return Err(format!("the update refused its start: {why}"));
                }
            }
            Err(_) => {}
        }
        tokio::time::sleep(interval).await;
    }
}

async fn launch(client: &Client, id: &str, input: Input) -> Result<Started, WorkflowStartError> {
    let options = WorkflowStartOptions::new(TASK_QUEUE, id)
        .id_reuse_policy(WorkflowIdReusePolicy::RejectDuplicate)
        .build();
    client
        .start_workflow(DashboardUpdate::run, input, options)
        .await
}

/// What an update starts from: a request's file, or a record's read-out (the parent's D8). As the
/// engine's one JSON payload the first is the object with the fields `path` and `text`, and the
/// second the object with the one field `record`. The reader takes these two forms alone, and
/// refuses a sequence, a field of another name and a repeated field; it reads the payload's own
/// bytes, since the SDK's converter drops a repeated field ahead of a typed read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    Request(RequestFile),
    Record(String),
}

impl Input {
    /// The input that the JSON text `bytes` holds, else a refusal by the field's name.
    fn read(bytes: &[u8]) -> Result<Input, FormatError> {
        let mut fields = Fields::unversioned(bytes)?;
        let input = match fields.take("record")? {
            Some(text) => Input::Record(text),
            None => {
                let (path, text) = (fields.require("path")?, fields.require("text")?);
                Input::Request(RequestFile::new(path, text))
            }
        };
        fields.finish().map(|()| input)
    }
}

impl TemporalSerializable for Input {
    fn to_payload(&self, _: &SerializationContext<'_>) -> Result<Payload, PayloadConversionError> {
        let json = match self {
            Input::Request(file) => serde_json::to_vec(file),
            Input::Record(text) => serde_json::to_vec(&serde_json::json!({ "record": text })),
        };
        json.map(json_payload)
            .map_err(|e| PayloadConversionError::EncodingError(e.into()))
    }
}

impl TemporalDeserializable for Input {
    fn from_payload(
        _: &SerializationContext<'_>,
        payload: Payload,
    ) -> Result<Self, PayloadConversionError> {
        match json_of(&payload) {
            Some(bytes) => Input::read(bytes)
                .map_err(|refused| PayloadConversionError::EncodingError(refused.into())),
            None => Err(PayloadConversionError::WrongEncoding),
        }
    }
}

/// `data`, a JSON text, as a payload of the engine.
fn json_payload(data: Vec<u8>) -> Payload {
    Payload {
        metadata: [("encoding".to_owned(), b"json/plain".to_vec())].into(),
        data,
        ..Default::default()
    }
}

/// The JSON text that `payload` holds, where it holds one.
fn json_of(payload: &Payload) -> Option<&[u8]> {
    let encoding = payload.metadata.get("encoding").map(Vec::as_slice);
    (encoding == Some(b"json/plain".as_slice())).then_some(&payload.data)
}

/// Sends one answer in the name `name`, naming the authority version `authority` where given, to
/// the update of the request `id`. It is the one answer: the binary's `answer` and the workload's
/// scripted owner both call it.
pub async fn answer(
    client: &Client,
    id: &str,
    name: String,
    authority: Option<u64>,
) -> Result<(), WorkflowInteractionError> {
    let mut input = serde_json::json!({ "name": name });
    if let Some(n) = authority {
        input["authority"] = n.into();
    }
    let payload = json_payload(input.to_string().into_bytes());
    client
        .get_workflow_handle::<DashboardUpdate>(id)
        .signal(
            DashboardUpdate::answer,
            RawValue::new(vec![payload]),
            WorkflowSignalOptions::default(),
        )
        .await
}

/// A working value: how long one attempt of an activity may run. `Activities::install`,
/// `Activities::apply` and `Activities::verify` stop their command at it, counted from the
/// command's start; the command line names it to its caller.
pub const ACTIVITY_TIMEOUT: Duration = Duration::from_secs(60);
/// A working value: how long an install, an application or a read may go with no heartbeat.
const HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(3);
/// A working value: how often an activity heartbeats while its process runs, and the longest
/// the worker holds a heartbeat back; the worker takes it as its heartbeats' throttle.
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(1);
/// A working value: how long each step of the close, its install and its read, may take from
/// its schedule.
const CLOSE_STEP: Duration = Duration::from_secs(5);
/// The engine's attempts of the workflow's own writes, `assign` and `reply`.
const WRITE_ATTEMPTS: u32 = 3;
const RESOLVE_TIMEOUT: Duration = Duration::from_secs(5);

/// The most bytes of a read-out as the query's answer carries it, one JSON string. The pinned
/// server takes no message above 4 MiB, and an answer to a query that met an open task travels
/// in that task's completion beside at most two commands with the request's file, each smaller
/// than the read-out, which holds that file: three parts of 1 MiB leave 1 MiB to the framing
/// and to the messages of the transfers that task takes.
pub const READ_OUT_CAP: usize = 1024 * 1024;

/// The read-out `text` as the query's answer, or the query's refusal where `text` as a JSON
/// string, the answer as it travels, holds more bytes than [`READ_OUT_CAP`].
pub fn capped(text: String) -> Result<String, String> {
    let bytes = serde_json::to_string(&text).map_or(usize::MAX, |encoded| encoded.len());
    if bytes > READ_OUT_CAP {
        return Err(format!(
            "the record's encoded answer holds {bytes} bytes, above the cap of {READ_OUT_CAP} bytes"
        ));
    }
    Ok(text)
}

/// One dashboard update. Its id is the request's.
#[workflow]
pub struct DashboardUpdate {
    /// The update's record, or the reader's refusal of the workflow's input.
    record: Result<Record, String>,
    /// The record as the acceptance left it, until the first task's driver starts what it
    /// names at that task's time: the actions the acceptance opens start in the first task also
    /// where a message of that task moves the record on.
    accepted: Option<Record>,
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
    /// Reads its input by the one reader in the workflow's first task: a request's file, which it
    /// accepts at the workflow's start time, or a record's read-out, which it resumes at that
    /// time ([`Record::resume`]), so both deadlines stay the first acceptance's. A resumed record
    /// takes its version by the first task's time, ahead of that task's messages, and every action
    /// it names comes from the live record.
    #[init]
    pub fn new(ctx: &WorkflowContextView, input: Input) -> Self {
        let at = ctx.start_time();
        let at = at.ok_or_else(|| "the engine recorded no start time for the update".to_owned());
        let own = |request: &Request| match request.id() == ctx.workflow_id() {
            true => Ok(()),
            false => Err("field `id`: expected the id the update was started under".to_owned()),
        };
        match input {
            Input::Request(file) => {
                let request = Request::parse(file).map_err(|e| e.to_string());
                let request = request.and_then(|request| own(&request).map(|()| request));
                let record = request.and_then(|request| Ok(Record::accept(request, at?)));
                DashboardUpdate {
                    accepted: record.as_ref().ok().cloned(),
                    record,
                }
            }
            Input::Record(text) => {
                let read = Record::read_in(&text)
                    .map_err(|e| format!("the record it starts from does not read in: {e}"));
                let record = read.and_then(|record| own(record.request()).map(|()| record));
                DashboardUpdate {
                    accepted: None,
                    record: record.and_then(|record| record.resume(at?)),
                }
            }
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
        let at = now(ctx)?;
        if let Some(accepted) = ctx.state_mut(|s| s.accepted.take()) {
            let file = accepted.request().file().clone();
            // An install comes from the live record alone: where a message of this task moved
            // the version on, the snapshot's install is one the record no longer names (panel
            // finding C4).
            let named = record::open(&record::task(accepted, Vec::new(), at));
            for action in named
                .into_iter()
                .filter(|a| !matches!(a, Open::Install { .. }))
            {
                if action != Open::Answer {
                    waiting.push((action.clone(), begin(ctx, &file, &action, at)));
                }
                started.push(action);
            }
        }
        let mut events = Vec::new();
        let mut unreplied = None;
        loop {
            // The task's deadlines first, then its ends, behind what its handlers judged.
            let at = now(ctx)?;
            update(ctx, |record| {
                record::task(record, std::mem::take(&mut events), at)
            });
            if let Some(error) = unreplied {
                return Err(error);
            }
            let Some(named) = start_named(ctx, &mut started, &mut waiting, at) else {
                return Ok(());
            };
            for end in next_task(ctx, &mut waiting, named).await {
                events.push(end.unwrap_or_else(|error| {
                    unreplied = Some(error);
                    Event::Replied { ok: false }
                }));
            }
        }
    }

    /// Takes an answer in any form of payload and judges it at once: one JSON payload of an
    /// object with a string `name` and, where given, a whole number `authority` answers in that
    /// name, and any other input is an answer in nobody's name, which the record refuses. A
    /// payload the SDK takes as a reference to external storage fails ahead of this handler.
    #[signal]
    pub fn answer(&mut self, ctx: &mut SyncWorkflowContext<Self>, input: RawValue) {
        let data = match input.payloads.as_slice() {
            [payload] => json_of(payload).map(<[u8]>::to_vec),
            _ => None,
        };
        if let Some(at) = ctx.workflow_time() {
            // Judges the record itself, moved as `update` moves it; a refusal stays as it stood.
            let judged = |record| {
                let event = Event::answer_of(&data.unwrap_or_default());
                record::transition(record, &event, at)
            };
            self.record = std::mem::replace(&mut self.record, Err(String::new())).map(judged);
        }
    }

    /// Refuses at the door a transfer that the record refuses as the earlier messages of its
    /// task left it, except one that expects the version a due handoff would take.
    #[update_validator(transfer)]
    pub fn admit(
        &self,
        _ctx: &WorkflowContextView,
        input: &Transfer,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        let record = self.record.as_ref().map_err(|refused| refused.clone())?;
        // A handoff that may be due at this task's time, which the validator cannot read, can
        // still make the expected version stand; the handler judges such a transfer.
        let behind_handoff = record.handoff_due() && input.expect == record.version() + 1;
        match record.refusal(&input.to, input.expect) {
            Some(refused) if !behind_handoff => Err(refused.into()),
            _ => Ok(()),
        }
    }

    /// Judges a transfer behind the deadlines of its own task, and in the same step raises the
    /// version for its holder or refuses it, with no wait.
    #[update]
    pub fn transfer(
        &mut self,
        ctx: &mut SyncWorkflowContext<Self>,
        input: Transfer,
    ) -> Transferred {
        let (Ok(record), Some(at)) = (&mut self.record, ctx.workflow_time()) else {
            let reason = "the engine gave the task no time".to_owned();
            return Transferred::Refused { reason };
        };
        match record.transfer(&input.to, input.expect, at) {
            Ok(()) => Transferred::Accepted {
                version: record.version(),
                holder: input.to,
            },
            Err(reason) => Transferred::Refused { reason },
        }
    }

    /// The record as it stands, read out whole; it reads the record alone and changes nothing.
    /// Where the reader refused the request's file, it ends with the reader's message, and where
    /// [`capped`] refuses the read-out, with that refusal: the query's failure, not the task's,
    /// though on an open task its bytes travel in that task's completion, as an answer's do.
    #[query]
    pub fn record(
        &self,
        _ctx: &WorkflowContextView,
    ) -> Result<String, Box<dyn Error + Send + Sync>> {
        match &self.record {
            Ok(record) => Ok(capped(record.read_out())?),
            Err(refused) => Err(refused.clone().into()),
        }
    }
}

/// The workflow's time at the task in progress.
fn now(ctx: &WorkflowContext<DashboardUpdate>) -> WorkflowResult<SystemTime> {
    ctx.workflow_time()
        .ok_or_else(|| ApplicationFailure::new("the engine gave the task no time").into())
}

/// Changes the record itself by `change`, which the transition function makes: the state holds a
/// placeholder only while `change` runs, and a refusal stays as it stood. Where `change` panics,
/// the SDK fails the task and drops the worker's copy of the run, placeholder and all; a query
/// that drove that replay can still be answered from the same copy ahead of its eviction, and
/// would get the placeholder's empty refusal and no replayed answer. What keeps the placeholder
/// from every reader is that no input makes the transition function panic.
fn update(ctx: &WorkflowContext<DashboardUpdate>, change: impl FnOnce(Record) -> Record) {
    ctx.state_mut(|s| {
        s.record = std::mem::replace(&mut s.record, Err(String::new())).map(change);
    });
}

/// Starts what the record names and the driver has not started, in the order the record names
/// it, at the task's time `at`, stops waiting for what the record no longer names, and returns
/// what the record names, or none where it keeps nothing open. Every timer it names is due
/// behind `at`, since the task read the deadlines `at` reaches.
fn start_named<'a>(
    ctx: &'a WorkflowContext<DashboardUpdate>,
    started: &mut Vec<Open>,
    waiting: &mut Vec<(Open, Pending<'a>)>,
    at: SystemTime,
) -> Option<Vec<Open>> {
    let (named, file) = ctx.state(|s| {
        let record = s.record.as_ref().ok()?;
        Some((record::open(record), record.request().file().clone()))
    })?;
    // A timer that ended while the record still names it is started again for its due moment.
    started.retain(|action| {
        !matches!(action, Open::Timer { .. }) || waiting.iter().any(|(timer, _)| timer == action)
    });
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
/// the record names from `named`, or where the task's time reached a timer's due moment that
/// `named` holds, so a task that holds only an end the record no longer names still reads its
/// deadlines. The wait on the record takes a token of its own, so a cancel request reaches the
/// record as the cancelled activities' ends alone.
async fn next_task(
    ctx: &WorkflowContext<DashboardUpdate>,
    waiting: &mut Vec<(Open, Pending<'_>)>,
    named: Vec<Open>,
) -> Vec<WorkflowResult<Event>> {
    let due = (named.iter())
        .filter_map(|action| match action {
            Open::Timer { due, .. } => Some(*due),
            _ => None,
        })
        .min();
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
        let reached = due
            .zip(ctx.workflow_time())
            .is_some_and(|(due, at)| at >= due);
        if ends.is_empty() && !reached && renamed.as_mut().poll(cx).is_pending() {
            Poll::Pending
        } else {
            Poll::Ready(ends)
        }
    })
    .await
}

/// Starts `action` at the task's time `at` on the request's `file`, and returns its end as the
/// record's event. An action on the target that ends with no report of its run, or that the
/// runner stopped at its bound, ends `unknown`, a laying whose attempts are spent ends as failed,
/// and the reply's failure stays an error, which ends the workflow.
fn begin<'a>(
    ctx: &'a WorkflowContext<DashboardUpdate>,
    file: &RequestFile,
    action: &Open,
    at: SystemTime,
) -> Pending<'a> {
    let file = file.clone();
    match action.clone() {
        Open::Timer { deadline, due } => {
            // A token of its own: a cancel request ends no deadline.
            let duration = due.duration_since(at).unwrap_or_default();
            let token = WorkflowCancellationToken::new();
            let timer = TimerOptions::builder(duration).cancellation_token(token);
            let fired = ctx.timer(timer.build());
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
            let laid = ctx.execute_activity(Activities::assign, input, writes());
            Box::pin(async move {
                let ok = laid.await.is_ok();
                Ok(Event::Laid { name, version, ok })
            })
        }
        Open::Resolve => {
            // The tries end with the request's deadline, with no maximum of attempts. The
            // request's timer counts to the same moment from this task, so the history can hold
            // its firing and the resolution's timeout in either order; the task that takes either
            // reads the request's deadline ahead of its ends, and the request's timer ends it.
            let left = ctx.state(|s| {
                let r = s.record.as_ref().ok()?;
                let due = r.accepted_at() + Duration::from_secs(r.request().deadline_seconds());
                due.duration_since(at).ok()
            });
            let timeouts = temporalio_sdk::ActivityCloseTimeouts::ScheduleAndStartToClose {
                schedule_to_close: left.unwrap_or_default(),
                start_to_close: RESOLVE_TIMEOUT,
            };
            let options = ActivityOptions::with_close_timeouts(timeouts).build();
            let resolved = ctx.execute_activity(Activities::resolve, file, options);
            Box::pin(async move {
                Ok(match resolved.await {
                    // Out of time: the request's deadline closes the assignment, not a miss.
                    Err(e) if e.as_timeout().is_some() => Event::Due(record::Deadline::Request),
                    ended => Event::Resolved(ended.ok()),
                })
            })
        }
        Open::Install {
            number,
            version,
            closing,
        } => {
            let input = Act { file, version };
            let installed = ctx.execute_activity(Activities::install, input, acts(closing));
            Box::pin(async move {
                let ended = acted(installed.await);
                Ok(Event::Installed { number, ended })
            })
        }
        Open::Apply { number, version } => {
            let input = Act { file, version };
            let applied = ctx.execute_activity(Activities::apply, input, acts(false));
            Box::pin(async move {
                let ended = acted(applied.await);
                Ok(Event::Applied { number, ended })
            })
        }
        Open::Verify {
            number, closing, ..
        } => {
            let verified = ctx.execute_activity(Activities::verify, file, acts(closing));
            Box::pin(async move {
                let ended = read(verified.await);
                Ok(Event::Verified { number, ended })
            })
        }
        Open::Reply { answered_by, ended } => {
            let reply = Reply {
                file,
                answered_by,
                ended,
            };
            let replied = ctx.execute_activity(Activities::reply, reply, writes());
            Box::pin(async move {
                replied.await?;
                Ok(Event::Replied { ok: true })
            })
        }
        Open::Answer => Box::pin(std::future::pending()),
    }
}

/// `acted` reads how an install or an application ended: its evidence where the activity
/// returned, else what its attempt's failure details carry, a refusal, a failure or an end with
/// no report; a failure whose details carry nothing, or carry a completion, is a failure, with
/// the evidence it names; an attempt that the engine ended with no report of the activity's ends
/// `unknown`.
fn acted(ended: Result<PathBuf, ActivityExecutionError>) -> Acted {
    match ended {
        Ok(evidence) => Acted::Completed(evidence),
        Err(error) => match unreported(&error) {
            Some(reason) => Acted::Unknown(reason),
            None => match reported(&error) {
                Some(Acted::Completed(evidence)) => Acted::Failed(Some(evidence)),
                reported => reported.unwrap_or(Acted::Failed(None)),
            },
        },
    }
}

/// `read` reads how a read of the verifier ended: what its evidence states where the activity
/// returned; `unknown` where the engine ended the attempt with no report of the activity's, or
/// where its failure details carry the runner's stop at its bound; else a failure, with what
/// its evidence states where the details carry that.
fn read(ended: Result<Reading, ActivityExecutionError>) -> Read {
    match ended {
        Ok(reading) => Read::Passed(reading),
        Err(error) => match (unreported(&error), reported(&error)) {
            (Some(reason), _) | (None, Some(Acted::Unknown(reason))) => Read::Unknown(reason),
            _ => Read::Failed(reported(&error)),
        },
    }
}

/// Why an attempt ended with no report of its activity, where it did: its bound passed, it
/// missed its heartbeat or it never started, or the engine ended it otherwise. An application
/// failure is the activity's own report.
fn unreported(error: &ActivityExecutionError) -> Option<String> {
    let reason = match error.cause() {
        Some(IncomingError::Application(_)) => return None,
        Some(IncomingError::Timeout(timeout)) => match timeout.timeout_type() {
            TimeoutType::Heartbeat => "it missed its heartbeat",
            TimeoutType::ScheduleToStart => "it never started",
            _ => "it passed its bound",
        },
        _ => "the engine ended it with no report",
    };
    Some(reason.to_owned())
}

/// `reported` reads what the attempt's application failure details carry: how an install or an
/// application ended, or what the verifier's evidence states.
fn reported<T: DeserializeOwned + 'static>(error: &ActivityExecutionError) -> Option<T> {
    match error.cause()? {
        IncomingError::Application(failure) => failure.details::<T>().ok().flatten(),
        _ => None,
    }
}

/// The options of the workflow's own writes: the engine retries them.
fn writes() -> ActivityOptions {
    ActivityOptions::with_start_to_close_timeout(ACTIVITY_TIMEOUT)
        .retry_policy(
            RetryPolicy::builder()
                .maximum_attempts(WRITE_ATTEMPTS)
                .build(),
        )
        .build()
}

/// The options of an action on the target: one engine attempt under the heartbeat timeout,
/// inside the close's bound from its schedule in a close, else inside the start-to-close bound.
fn acts(closing: bool) -> ActivityOptions {
    let bound = if closing {
        ActivityCloseTimeouts::ScheduleToClose(CLOSE_STEP)
    } else {
        ActivityCloseTimeouts::StartToClose(ACTIVITY_TIMEOUT)
    };
    ActivityOptions::with_close_timeouts(bound)
        .heartbeat_timeout(HEARTBEAT_TIMEOUT)
        .retry_policy(RetryPolicy::builder().maximum_attempts(1).build())
        .build()
}
