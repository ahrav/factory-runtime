//! The update of a target as one Temporal workflow: the assignment with its handoff, the
//! application, the verification and the reply. The allocation of a namespace, the second
//! workflow of the worker, stands in its own module.
//!
//! The workflow is the driver of the update's record ([`crate::update::record`]): between its
//! tasks its state is the record, which the transition function alone changes. Each answer and
//! each transfer is judged in its handler, at its task's time, behind the deadlines that time
//! reaches. The engine runs a task's handlers ahead of the workflow's own code, in the order of
//! the task's jobs, in which a task's signals stand ahead of its updates: the server sequences an
//! update behind the history events of the task that takes it, and a replay rebuilds the updates
//! from the events behind those. The driver hands the ends of timers and activities to the
//! record last and starts the timers and activities that the record names, a laying only behind the
//! end of one that it cancelled (`start_named`). It then waits until one of them or that cancelled
//! laying ends, a named timer is due, a cancel request comes, or a message's handler changes what
//! the record names, and, where the first task left the cancel of a laying to the next one, until
//! any later task (`next_task`). Where the record closes with nothing open and the task sent a
//! tell, it waits once more, for that tell's outcome, ahead of its end. Every wait, retry
//! and timeout of the workflow is Temporal's, and each further attempt of an action on the target
//! is an entry the record opens. Only the methods of [`Activities`] touch files and processes;
//! inside one attempt of an action
//! on the target, the activity itself waits a second between two makings of the attempt's files.
//! The read-only query `record` returns the whole record up to [`READ_OUT_CAP`]. When the whole
//! record exceeds the cap, the query omits the oldest list entries and reports each list's omitted
//! count in `left_out`.
//!
//! Both deadlines run from the acceptance that the record keeps: the workflow's start as the
//! engine recorded it or, for a duty that a resume took up, its first workflow's. So they include
//! the wait for a worker to take the first task. A deadline counts by the task's time: a timer
//! wakes the workflow where its duration ends as the server counts it, from the completion of the
//! task that starts it, behind its due moment, and decides nothing by itself. A timer takes no
//! cancellation, so a cancel request ends no timer. While no install of a resume
//! has returned, the duty's deadline is read behind that return, and the request's behind the end
//! of an install that is open; where none is open, as in the wait for a retry or behind spent
//! installs, the request's ends the duty with no result and no reply. An answer counts on a
//! resumed duty only once the read behind that return has stated the change present or absent.
//!
//! A cancel request is taken as the request's deadline: the driver hands it to the record as an
//! event behind the messages of each task from the one it came in, and in a first task that holds
//! one ahead of anything it starts. The record takes it once: a duty that closes or is closed
//! passes it over, and a resumed duty whose install is open takes it, as that deadline, behind the
//! install's end. Every activity, timer and wait takes a cancellation token that is not
//! the run's, so the request reaches nothing but the record, and the close's install, its read and the reply
//! run as behind that deadline.
//!
//! A transfer is one update with no wait inside it. Its validator refuses at the door what the
//! record refuses as the earlier messages of its task left it, and every transfer ahead of the
//! version that a resume owes, and a move behind which the update's history could not hold its
//! reply ([`room`]), which leaves no event; below the count it passes one that expects the version
//! which a due handoff would take. Its handler compares again behind its own
//! task's deadlines, and raises the version in the same step or refuses it by value.
//!
//! Install, apply and verify are actions on the target, and each runs as one engine attempt under
//! the start-to-close bound and a heartbeat timeout, with no retry of the engine's: the record
//! counts the attempts and opens each one as an entry of its own, which the driver starts by its
//! number. The close's install and read each run inside the close's bound from their schedule, so
//! one that never starts ends there too. Inside its attempt, a making of the attempt's directory
//! or files that a system error refuses, where time can cure it, or a start refused for want of a
//! resource, is made again a second apart while the attempt's allowance stands, the time the
//! engine allowed it on the worker's monotonic clock, which the stage's entry checks, and the
//! engine holds the attempt, as the answer to its heartbeat tells, each asked ahead of each
//! further making and behind each wait: no command started, so nothing is repeated, and where the
//! allowance ends first the attempt fails as one whose command did not start. Behind that check,
//! ahead of the first making and of each further one, an install, an application and a read look at
//! the result's path, and an entry there ends the attempt with nothing further made and no command
//! started; a look that the system refuses is a refused making. A name
//! too long for the file system, a link where the runtime expects its directory and a command
//! that cannot start end the attempt at once, and so does another's hold on the result's path,
//! which an application's take meets; that take looks at the path as well, behind the hold.
//!
//! Laying an instruction, resolving an address and replying are the workflow's own writes, which
//! the engine tries with no count of attempts within the deadline that bounds each
//! ([`Record::bound`]): a laying to the duty's deadline while that deadline would hand the duty
//! to the successor, any other laying and the resolution to the request's; the reply, whose equal
//! retry counts as written, has no bound. A failure that every attempt would meet ends such an
//! activity at once: a refusal of the request's rules, a holders file that names no holder of the
//! address, an entry that stands at a publication's name, a link where the runtime expects its
//! directory, and another's hold on the result's path or an entry at that path behind a laying's
//! take, so that at one result path at most one update lays, applies and writes; a system error
//! on the runtime's own files or in a lookup on a request's paths is tried again, but for one on
//! the `target`'s path, which the reply takes for no refusal. A laying and a reply heartbeat under
//! the heartbeat timeout, so a worker's death ends the attempt in its hands. Where the engine ends
//! the tries at their bound, the timer of that bound ends the stage or the holder's turn: the
//! driver holds the resolution's end back, and hands a laying's end on as one at its bound, with
//! its last error, which the record keeps for the task that reads that bound's deadline. An action
//! that the record no longer names is left to run, but for a laying, which the workflow cancels: an
//! attempt of it in flight runs on in its worker, a try that waits is never made, and the laying of
//! a later version begins behind the end that the engine records. The end of either counts for
//! nothing.
//!
//! The worker sends SIGKILL to the process group of an applier or a verifier at the command's
//! end and where the command's limit ends, also behind a close's step that ended at its bound: the
//! limit is what is left of the attempt's 60 seconds when the making that starts the command
//! begins, counted on the runner's own timer from behind the command's start; the time of an
//! application's take of its hold, ahead of its first making, is taken off. An application so
//! stopped ends `unknown`, since it can have changed the target in part. What that signal reaches
//! and what the worker waits for, the doc of [`crate::update::run`] states. An install's and an
//! application's command starts behind the syncs of its instruction, which are part of a making of
//! the attempt's files. Neither those nor the syncs behind a command have a bound of their own.

mod activities;
mod allocation;
mod deployment;
mod judged;
mod room;

pub use activities::{refused_at_target, Activities};
pub use allocation::{
    read_allocation, send_change, Allocation, Change, Standing, Unsent, ALLOCATION_ID,
    ALLOCATION_QUEUE,
};
pub use deployment::{notify, DeploymentActivities, ReconcileDeployment, DEPLOYMENT_QUEUE};
pub use judged::judged;
pub use room::{door, moves, room};

use std::error::Error;
use std::future::{poll_fn, Future};
use std::path::PathBuf;
use std::pin::{pin, Pin};
use std::task::Poll;
use std::time::{Duration, SystemTime};

use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Serialize};
use temporalio_client::errors::{
    WorkflowGetResultError, WorkflowInteractionError, WorkflowQueryError, WorkflowStartError,
};
use temporalio_client::tonic::Code;
use temporalio_client::{
    Client, WorkflowGetResultOptions, WorkflowHandle, WorkflowIdReusePolicy, WorkflowQueryOptions,
    WorkflowSignalOptions, WorkflowStartOptions,
};
use temporalio_common::data_converters::RawValue;
use temporalio_common::error::IncomingError;
use temporalio_common::protos::temporal::api::common::v1::Payload;
use temporalio_common::{HasWorkflowDefinition, RetryPolicy};
use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::{
    ActivityCancellationType, ActivityCloseTimeouts, ActivityExecutionError, ActivityOptions,
    ApplicationFailure, ExternalWorkflowHandle, RetryState, SignalWorkflowOptions,
    SyncWorkflowContext, TimeoutType, TimerOptions, WaitConditionOptions,
    WorkflowCancellationToken, WorkflowContext, WorkflowContextView, WorkflowResult,
    WorkflowSignalError,
};

use crate::update::record::{
    self, encoded, Acted, Event, Laying, Open, Read, Reading, Record, Summary,
};
use crate::update::{Fields, FormatError, Request, RequestFile, Stage, Terms};
use activities::{Act, Assignment, Reply};

/// The task queue on which the worker polls for the update's tasks and the commands start it.
pub const TASK_QUEUE: &str = "factory-runtime-target-update";

/// The handle of an update that [`start`] started.
pub type Started = WorkflowHandle<Client, <TargetUpdate as HasWorkflowDefinition>::Run>;

/// Starts the update of `request` on [`TASK_QUEUE`], under the request's id, refusing an id that
/// ran before. It is the one start of an update: the binary's `request` and the workload of
/// `./bench.sh` both call it, so the workload measures the start the runtime makes. A start by
/// another client of the server in another form of input than a request's file or a record's
/// read-out leaves an update whose first task fails and is tried again until a party, or a timeout
/// that its start set, ends it there; the server authenticates no client.
pub async fn start(client: &Client, request: Request) -> Result<Started, WorkflowStartError> {
    let input = request_input(request.file());
    launch(client, request.id(), input).await
}

/// Starts the update of `record`, a checkpoint's, as [`start`] starts a request's: under its
/// request's id, refusing an id that ran before. It is the one start from a record.
pub async fn resume(client: &Client, record: &Record) -> Result<Started, WorkflowStartError> {
    let input = record_input(&record.read_out());
    launch(client, record.request().id(), input).await
}

/// Waits for the install of `version`, the version that the resume behind `handle` raised, and
/// returns the resumed workflow's start time once the record shows that install returned, or a
/// refusal in one line: the target refused the install, or the update refused its start. It
/// queries the record every `interval` with no bound of its own, and passes over a query with no
/// answer and a read-out that leaves entries out, which does not read in.
pub async fn raised(
    handle: &Started,
    version: u64,
    interval: Duration,
) -> Result<SystemTime, String> {
    loop {
        let options = WorkflowQueryOptions::default();
        match handle.query(TargetUpdate::record, (), options).await {
            Ok(text) => {
                if let Some(outcome) = record::raised(&text, version) {
                    return outcome;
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

async fn launch(client: &Client, id: &str, input: RawValue) -> Result<Started, WorkflowStartError> {
    let options = WorkflowStartOptions::new(TASK_QUEUE, id)
        .id_reuse_policy(WorkflowIdReusePolicy::RejectDuplicate)
        .build();
    client
        .start_workflow(TargetUpdate::run, input, options)
        .await
}

/// Why this build takes up no workflow run whose input is a carried record: the words of its failed
/// task, of its refusal of a message, and of the line of `record` and `export`.
pub const CARRIED: &str = "a later build started this update's run from a carried record, which \
                           this build does not read; a worker of that build carries it on";

/// What a workflow run of an update starts from: a request's file, a record's read-out (the
/// parent's D8), or a carried record. As the engine's one JSON payload the first is the object with
/// the fields `path` and `text`, the second the object with the one field `record`, and the third
/// any object that holds the member `carried`, the form in which a later build hands on the record
/// of a history that it cut: this build writes none and reads no further into one. The reader takes
/// these three forms alone, and refuses a sequence, a field of another name and a repeated field;
/// it reads the payload's own bytes, since the SDK's converter drops a repeated field ahead of a
/// typed read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    Request(RequestFile),
    Record(String),
    Carried,
}

impl Input {
    /// What the start's `input` holds, else why it does not read: one JSON payload, read by
    /// [`Input::read`]. The worker takes a start by it, and the commands tell a carried record by it.
    pub fn of(input: &RawValue) -> Result<Input, String> {
        let data = json_data(input).ok_or("it is not one JSON payload")?;
        Input::read(&data).map_err(|e| e.to_string())
    }

    /// The input that the JSON text `bytes` holds, else a refusal by the field's name.
    pub fn read(bytes: &[u8]) -> Result<Input, FormatError> {
        let mut fields = Fields::unversioned(bytes)?;
        if fields.take::<IgnoredAny>("carried")?.is_some() {
            return Ok(Input::Carried);
        }
        let input = match fields.take("record")? {
            Some(text) => Input::Record(text),
            None => {
                let (path, text) = (fields.require("path")?, fields.require("text")?);
                Input::Request(RequestFile::new(path, text))
            }
        };
        fields.finish().map(|()| input)
    }

    /// The request of the update that started from the JSON text `bytes`, by the one reader of
    /// each form: the request of a request's file, or the one that a record's read-out carries,
    /// where the read-out reads in. `None` for a carried record and for bytes of no form.
    pub fn request(bytes: &[u8]) -> Option<Request> {
        match Input::read(bytes).ok()? {
            Input::Request(file) => Request::parse(file).ok(),
            Input::Record(text) => Some(Record::read_in(&text).ok()?.request().clone()),
            Input::Carried => None,
        }
    }
}

/// The input by which an update starts from the request's file `file`.
pub fn request_input(file: &RequestFile) -> RawValue {
    let data = serde_json::to_vec(file).expect("a request's file encodes");
    RawValue::new(vec![json_payload(data)])
}

/// The input by which an update starts from the record's read-out `text`.
pub fn record_input(text: &str) -> RawValue {
    json(&serde_json::json!({ "record": text }))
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
/// the update of the request `id`, under the signal request `request`, which is one for each
/// answer: the server drops, unseen, a later answer to the update under an id that it took. It is
/// the one answer: the binary's `answer` and the workload's scripted owner both call it. It does
/// not wait for the task that judges the answer, which [`judged`] finds by that request.
pub async fn answer(
    client: &Client,
    id: &str,
    name: String,
    authority: Option<u64>,
    request: String,
) -> Result<(), WorkflowInteractionError> {
    let mut input = serde_json::json!({ "name": name });
    if let Some(n) = authority {
        input["authority"] = n.into();
    }
    client
        .get_workflow_handle::<TargetUpdate>(id)
        .signal(
            TargetUpdate::answer,
            json(&input),
            WorkflowSignalOptions::builder().request_id(request).build(),
        )
        .await
}

/// A token of one call: the process's id, which names the caller in a history, and 128 random bits,
/// which no other call shares, on whatever host or in whatever process namespace it runs. It panics,
/// ahead of any send, where the system gives no random bytes.
pub fn token() -> String {
    let mut random = [0; 16];
    aws_lc_rs::rand::fill(&mut random).expect("the system gives random bytes");
    let random = u128::from_be_bytes(random);
    format!("{}-{random:032x}", std::process::id())
}

/// `value` as one JSON payload, the form in which the commands send a signal and start a resume.
fn json(value: &serde_json::Value) -> RawValue {
    RawValue::new(vec![json_payload(value.to_string().into_bytes())])
}

/// The data of `input` where it is one JSON payload; no handler and no start reads another form.
fn json_data(input: &RawValue) -> Option<Vec<u8>> {
    let [payload] = input.payloads.as_slice() else {
        return None;
    };
    json_of(payload).map(<[u8]>::to_vec)
}

/// A working value: how long one attempt of an activity may run. `Activities::install`,
/// `Activities::apply` and `Activities::verify` have the runner signal their command's group at
/// what is left of it when the making that starts the command begins, the time of an application's
/// take of its hold taken off, counted from behind the command's start; the command line names
/// it to its caller.
pub const ACTIVITY_TIMEOUT: Duration = Duration::from_secs(60);
/// A working value: how long an install, a read, a laying or a reply may go with no heartbeat
/// that the engine records.
const HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(3);
/// A working value: how long an application may go with no heartbeat that the engine records.
/// The engine counts a pause of its own, of its database or of the worker's link to it, as that
/// silence, so a shorter pause leaves a working application open, and the engine ends the
/// application of a worker that died this long behind the last heartbeat it recorded.
const APPLY_HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(30);
/// A working value: how often an activity heartbeats while its process runs, and the longest
/// the worker holds a heartbeat back; the worker takes it as its heartbeats' throttle.
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(1);
/// A working value: how long each step of the close, its install and its read, may take from
/// its schedule.
const CLOSE_STEP: Duration = Duration::from_secs(5);
/// Working values: the engine's wait ahead of the first retry of the workflow's own writes,
/// which grows by `DOUBLING` at each further retry up to `RETRY_CAP`, and by `STEADY`, not at
/// all, for the resolution of an address, whose attempts of `RESOLVE_TIMEOUT` are so tried to
/// within one interval of the request's deadline.
const FIRST_RETRY: Duration = Duration::from_secs(1);
const RETRY_CAP: Duration = Duration::from_secs(30);
const DOUBLING: f64 = 2.0;
const STEADY: f64 = 1.0;
/// A working value: how long one attempt of the resolution of an address may run.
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
    let bytes = encoded(&text);
    if bytes > READ_OUT_CAP {
        return Err(format!(
            "the record's encoded answer holds {bytes} bytes, above the cap of {READ_OUT_CAP} bytes"
        ));
    }
    Ok(text)
}

/// One update of a target. Its id is the request's.
#[workflow]
pub struct TargetUpdate {
    /// The update's record, or the refusal of the workflow's input: the reader's, the id's, the
    /// acceptance's or the resume's.
    record: Result<Record, String>,
    /// Whether that refusal leaves the workflow run open: its input is of no form that this build
    /// starts from, a carried record among them, so another build may take it up.
    unread: bool,
    /// The record as the acceptance left it, until the first task's driver starts what it
    /// names at that task's time: the actions the acceptance opens start in the first task also
    /// where a message of that task moves the record on.
    accepted: Option<Record>,
    /// The summary the duty last told the allocation, whose `number` is the count of its tells;
    /// none ahead of the first.
    told: Option<Summary>,
}

/// The input of `transfer`: the name to hand the duty to, the version the caller expects, and
/// the token of the call that sent it, which the outcome carries back, so a caller tells its own
/// outcome from one that an earlier call under the same update id was given. A field it does not
/// know is passed over.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Transfer {
    pub to: String,
    pub expect: u64,
    pub token: String,
}

/// How the handler of `transfer` ended, with the token of the call it judged: the record took the
/// version and its holder, with the stage open behind it, or it refused the transfer, with the
/// reason and the version it was judged at.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Transferred {
    Accepted {
        version: u64,
        holder: String,
        token: String,
        stage: Option<Stage>,
    },
    Refused {
        reason: String,
        token: String,
        version: u64,
    },
}

/// The end of something the driver started, as the record's event; the reply's failure ends the
/// workflow.
type Pending<'a> = Pin<Box<dyn Future<Output = WorkflowResult<Event>> + 'a>>;

/// What the driver waits for: what the record named and its end.
struct Waiting<'a> {
    action: Open,
    end: Pending<'a>,
    /// The token that cancels this one alone; a laying that was started has one, and nothing else.
    laying: Option<WorkflowCancellationToken>,
}

#[workflow_methods]
impl TargetUpdate {
    /// Reads its input by the one reader in the workflow's first task: a request's file, which it
    /// accepts at the workflow's start time, or a record's read-out, which it resumes at that
    /// time ([`Record::resume`]), so both deadlines stay the first acceptance's. A resumed record
    /// takes its version by the first task's time, ahead of that task's messages, and every action
    /// it names comes from the live record.
    ///
    /// It takes the input raw and keeps the refusal of any other input as its state: where an input
    /// fails this creation, the library ends the worker at a later query of the workflow run. A
    /// payload that the library takes as a reference to its external storage fails ahead of here
    /// and ends the worker so.
    #[init]
    pub fn new(ctx: &WorkflowContextView, input: RawValue) -> Self {
        let at = ctx.start_time();
        let at = at.ok_or_else(|| "the engine recorded no start time for the update".to_owned());
        let own = |request: &Request| match request.id() == ctx.workflow_id() {
            true => Ok(()),
            false => Err("field `id`: expected the id the update was started under".to_owned()),
        };
        let unread = |refused: String| TargetUpdate {
            record: Err(refused),
            unread: true,
            accepted: None,
            told: None,
        };
        match Input::of(&input) {
            Err(e) => unread(format!("the input of the update's run does not read: {e}")),
            Ok(Input::Carried) => unread(CARRIED.to_owned()),
            Ok(Input::Request(file)) => {
                let request = Request::parse(file).map_err(|e| e.to_string());
                let request = request.and_then(|request| own(&request).map(|()| request));
                let record = request
                    .and_then(|request| Record::accept(request, at?).map_err(|e| e.to_string()));
                TargetUpdate {
                    accepted: record.as_ref().ok().cloned(),
                    record,
                    unread: false,
                    told: None,
                }
            }
            Ok(Input::Record(text)) => {
                let read = Record::read_in(&text)
                    .map_err(|e| format!("the record it starts from does not read in: {e}"));
                let record = read.and_then(|record| own(record.request()).map(|()| record));
                TargetUpdate {
                    accepted: None,
                    record: record.and_then(|record| record.resume(at?)),
                    unread: false,
                    told: None,
                }
            }
        }
    }

    /// Drives the record until it keeps nothing open: the reply is sent also where the request's
    /// deadline passed. Where the workflow's input was refused, by the request's reader or the
    /// record's, by the id's check, by the acceptance or by the resume, the workflow fails with
    /// that refusal before any activity starts, marked non-retryable: the refusal is the same at
    /// every start. Where the input is of no form that this build starts from, this function fails
    /// its task with the refusal and leaves the workflow run open with its input whole, for a worker
    /// whose build reads it: the library takes a forced failure ahead of what the function returns.
    /// It does not panic, since each try would then write a report on the standard error, on the
    /// thread of every room, which a full pipe there holds.
    #[run]
    pub async fn run(ctx: &mut WorkflowContext<Self>) -> WorkflowResult<()> {
        let ctx = &*ctx;
        if let Some(refused) = ctx.state(|s| s.record.as_ref().err().cloned()) {
            if ctx.state(|s| s.unread) {
                ctx.force_task_fail(refused);
                return Ok(());
            }
            return Err(ApplicationFailure::non_retryable(refused).into());
        }
        // Every activity takes this token, or, a laying, a child of it (`begin`). This frame alone
        // holds both, and no cancel request reaches either: the record judges the request, the driver
        // cancels an open laying that the record then stops naming, as behind any other step, and the
        // close, its read and the reply go on. Until the workflow reads an activity's end, or the
        // token it took is cancelled or freed, the SDK keeps, at that token, a callback that holds the
        // run's context, which holds the run's token: at the run's token the callback would keep a run
        // that the worker drops, its input with it, for the process's life.
        let token = &WorkflowCancellationToken::new();
        let (mut started, mut waiting, mut events) = (Vec::new(), Vec::new(), Vec::new());
        let cancel = ctx.cancellation_token();
        let at = now(ctx)?;
        let accepted = ctx.state_mut(|s| s.accepted.take());
        if let Some(accepted) = accepted.filter(|_| !cancel.is_cancelled()) {
            let file = accepted.request().file().clone();
            // An install comes from the live record alone: where a message of this task moved
            // the version on, the snapshot's install is one the record no longer names (panel
            // finding C4).
            let named = record::task(accepted, Vec::new(), at);
            // The duty's deadline binds the snapshot's holder only where the live record, which has
            // judged this task's messages, still waits for that holder's answer.
            let mut terms = named.terms();
            terms.answer_by &= ctx.state(|s| {
                let live = s.record.as_ref();
                live.is_ok_and(|live| live.version() == named.version() && live.handoff_due())
            });
            for action in record::open(&named)
                .into_iter()
                .filter(|a| !matches!(a, Open::Install { .. }))
            {
                if action != Open::Answer {
                    let bound = named.bound(&action);
                    let terms = terms.clone();
                    waiting.push(begin(ctx, token, &file, &action, bound, terms, at));
                }
                started.push(action);
            }
        }
        let allocation = ctx.external_workflow(ALLOCATION_ID, None);
        let mut unreplied = None;
        let mut first = true;
        loop {
            // The task's deadlines first, then a cancel request and its ends, behind what its
            // handlers judged.
            let at = now(ctx)?;
            events.extend(cancel.is_cancelled().then_some(Event::Cancelled));
            update(ctx, |record| {
                record::task(record, std::mem::take(&mut events), at)
            });
            if let Some(error) = unreplied {
                return Err(error);
            }
            let told = tell(ctx, &allocation);
            let named = start_named(ctx, token, &mut started, &mut waiting, at, first);
            first = false;
            let Some(named) = named else {
                // An end with no reply: the closing tell goes out only while the run is open.
                if let Some(told) = told {
                    let _ = told.await;
                }
                return Ok(());
            };
            // One that came already, which the record took or holds back, wakes no further task.
            let ahead = (!cancel.is_cancelled()).then_some(&cancel);
            for end in next_task(ctx, &mut waiting, named, ahead).await {
                events.push(end.unwrap_or_else(|error| {
                    unreplied = Some(error);
                    Event::Replied { ok: false }
                }));
            }
        }
    }

    /// Takes an answer in any form of payload and judges it at once: one JSON payload of an
    /// object with a string `name` of at most 200 bytes and, where given, a whole number
    /// `authority`, each given once,
    /// answers in that name, and any other input is an answer in nobody's name, which the record
    /// refuses. A payload the SDK takes as a reference to external storage fails ahead of this
    /// handler.
    #[signal]
    pub fn answer(&mut self, ctx: &mut SyncWorkflowContext<Self>, input: RawValue) {
        let data = json_data(&input);
        if let Some(at) = ctx.workflow_time() {
            // Judges the record itself, moved as `update` moves it; a refusal stays as it stood.
            let judged = |record| {
                let event = Event::answer_of(&data.unwrap_or_default());
                record::transition(record, &event, at)
            };
            self.record = std::mem::replace(&mut self.record, Err(String::new())).map(judged);
        }
    }

    /// Refuses at the door what [`door`] refuses of the record as the earlier messages of its
    /// task left it: every transfer while a resume owes its raise; what the record refuses, except
    /// a transfer that expects the version a due handoff would take; and a move that [`room`]
    /// refuses, that exception's among them.
    #[update_validator(transfer)]
    pub fn admit(
        &self,
        _ctx: &WorkflowContextView,
        input: &Transfer,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        let record = self.record.as_ref().map_err(|refused| refused.clone())?;
        Ok(door(record, &input.to, input.expect)?)
    }

    /// Judges a transfer behind the deadlines of its own task, and in the same step raises the
    /// version for its holder or refuses it, with no wait.
    #[update]
    pub fn transfer(
        &mut self,
        ctx: &mut SyncWorkflowContext<Self>,
        input: Transfer,
    ) -> Transferred {
        let token = input.token;
        let (Ok(record), Some(at)) = (&mut self.record, ctx.workflow_time()) else {
            let reason = "the engine gave the task no time".to_owned();
            let version = self.record.as_ref().map_or(0, Record::version);
            return Transferred::Refused {
                reason,
                token,
                version,
            };
        };
        match record.transfer(&input.to, input.expect, at) {
            Ok(()) => Transferred::Accepted {
                version: record.version(),
                holder: input.to,
                token,
                stage: record.stage(),
            },
            Err(reason) => Transferred::Refused {
                reason,
                token,
                version: record.version(),
            },
        }
    }

    /// The record as it stands, read out whole, or, where the whole passes [`READ_OUT_CAP`],
    /// with the oldest entries of its lists left out and counted, by
    /// [`Record::read_out_within`]; it reads the record alone and changes nothing.
    /// Where the workflow's input was refused, it ends with that refusal, and where
    /// [`capped`] refuses a read-out that keeps no entry, with that refusal: the query's failure,
    /// not the task's, though on an open task its bytes travel in that task's completion, as an
    /// answer's do.
    #[query]
    pub fn record(
        &self,
        _ctx: &WorkflowContextView,
    ) -> Result<String, Box<dyn Error + Send + Sync>> {
        match &self.record {
            Ok(record) => Ok(capped(record.read_out_within(READ_OUT_CAP))?),
            Err(refused) => Err(refused.clone().into()),
        }
    }

    /// The query returns the record's authority version or propagates the refusal stored in
    /// `self.record`.
    #[query]
    pub fn version(&self, _ctx: &WorkflowContextView) -> Result<u64, Box<dyn Error + Send + Sync>> {
        match &self.record {
            Ok(record) => Ok(record.version()),
            Err(refused) => Err(refused.clone().into()),
        }
    }
}

/// The workflow's time at the task in progress.
fn now(ctx: &WorkflowContext<TargetUpdate>) -> WorkflowResult<SystemTime> {
    ctx.workflow_time()
        .ok_or_else(|| ApplicationFailure::new("the engine gave the task no time").into())
}

/// Changes the record itself by `change`, which the transition function makes: the state holds a
/// placeholder only while `change` runs, and a refusal stays as it stood. Where `change` panics,
/// the SDK fails the task and drops the worker's copy of the run, placeholder and all; a query
/// that drove that replay can still be answered from the same copy ahead of its eviction, and
/// would get the placeholder's empty refusal and no replayed answer. What keeps the placeholder
/// from every reader is that no input makes the transition function panic.
fn update(ctx: &WorkflowContext<TargetUpdate>, change: impl FnOnce(Record) -> Record) {
    ctx.state_mut(|s| {
        s.record = std::mem::replace(&mut s.record, Err(String::new())).map(change);
    });
}

/// Tells the allocation of the namespace the duty's summary, where the request says that the duty
/// tells and the summary is another than the one last told. The run loop calls it once a task,
/// behind the task's messages and its own step, so one tell holds what a handler changed and what
/// the step changed. A handler that changes the summary changes what the record names, which
/// wakes the loop in the same task. The last tell is the closed record's, in the task that fixes
/// the result: the reply is still open then, and a signal sent in the task that ends the
/// workflow is lost. Where the record closes with nothing open, the run loop so waits for that
/// tell's outcome ahead of its end.
///
/// The tell is a signal to the allocation's id with no run id, whose outcome nothing reads: with
/// no allocation, or where the engine refuses the signal, the duty's history holds the failed
/// signal and the duty goes on, or ends, as it would. It takes a token of its own, since a cancel
/// request would else drop every later tell.
fn tell<'a>(
    ctx: &WorkflowContext<TargetUpdate>,
    allocation: &'a ExternalWorkflowHandle,
) -> Option<impl Future<Output = Result<(), WorkflowSignalError>> + 'a> {
    let next = ctx.state(|s| {
        let record = s.record.as_ref().ok()?;
        let count = s.told.as_ref().map_or(0, |told| told.number);
        let changed = record.request().tells() && s.told != Some(record.summary(count));
        changed.then(|| record.summary(count + 1))
    });
    let summary = next?;
    let input = json(&serde_json::to_value(&summary).expect("a summary encodes"));
    ctx.state_mut(|s| s.told = Some(summary));
    let options = SignalWorkflowOptions::builder()
        .cancellation_token(WorkflowCancellationToken::new())
        .build();
    Some(allocation.signal(Allocation::tell, input, options))
}

/// Starts what the record names and the driver has not started, in the order the record names
/// it, at the task's time `at`, stops waiting for what the record no longer names, and returns
/// what the record names, or none where it keeps nothing open. Every timer it names is due
/// behind `at`, since the task read the deadlines `at` reaches, but for one that waits for the
/// return of a resume's install, which starts nothing.
///
/// A laying that the record no longer names is cancelled and waited for to its end as the engine
/// records it, and no other starts ahead of that end, for which neither the reply nor the
/// workflow's end waits: a later try of it would lay its instruction behind the look by which
/// the next version's laying leaves its holder a notice. One that the first task starts, `first`,
/// and a message of that task stops naming is cancelled by the next task, since a cancel in the
/// task that starts it would take the start back.
fn start_named<'a>(
    ctx: &'a WorkflowContext<TargetUpdate>,
    token: &WorkflowCancellationToken,
    started: &mut Vec<Open>,
    waiting: &mut Vec<Waiting<'a>>,
    at: SystemTime,
    first: bool,
) -> Option<Vec<Open>> {
    let (named, bounds, terms) = ctx.state(|s| {
        let record = s.record.as_ref().ok()?;
        let named = record::open(record);
        let bounds: Vec<_> = named.iter().map(|action| record.bound(action)).collect();
        Some((named, bounds, record.terms()))
    })?;
    // A timer that ended while the record still names it is started again for its due moment.
    started.retain(|action| {
        !matches!(action, Open::Timer { .. }) || waiting.iter().any(|w| w.action == *action)
    });
    let mut leaving = false;
    for left in waiting.iter().filter(|w| !named.contains(&w.action)) {
        if let Some(laying) = &left.laying {
            leaving = true;
            if !first {
                laying.cancel();
            }
        }
    }
    for (action, bound) in named.iter().zip(bounds) {
        let held = leaving && matches!(action, Open::Lay { .. });
        if !held && !started.contains(action) {
            started.push(action.clone());
            if *action != Open::Answer {
                let terms = terms.clone();
                // The start borrows the file from the record: a turn that starts none copies none.
                let start =
                    |r: &Record| begin(ctx, token, r.request().file(), action, bound, terms, at);
                waiting.extend(ctx.state(|s| s.record.as_ref().ok().map(start)));
            }
        }
    }
    waiting.retain(|w| w.laying.is_some() || named.contains(&w.action));
    (!named.is_empty()).then_some(named)
}

/// The options of a wait on the workflow's state with a token of its own, which no cancel
/// request reaches.
fn detached() -> WaitConditionOptions {
    let token = WorkflowCancellationToken::new();
    WaitConditionOptions::builder()
        .cancellation_token(token)
        .build()
}

/// Waits for the next task's ends: every end that is ready, or none where a handler changed what
/// the record names from `named`, or where the task's time reached a timer's due moment that
/// `named` holds and that this task had not reached, so a task that holds only an end the record
/// no longer names still reads its
/// deadlines, or where a cancel request came by `cancel`, which is none where one came already.
/// Where the first task left the cancel of a laying to the next one, any later task ends the wait.
/// The wait on the record takes a token of its own.
async fn next_task(
    ctx: &WorkflowContext<TargetUpdate>,
    waiting: &mut Vec<Waiting<'_>>,
    named: Vec<Open>,
    cancel: Option<&WorkflowCancellationToken>,
) -> Vec<WorkflowResult<Event>> {
    let ahead = |due: &SystemTime| ctx.workflow_time().is_none_or(|at| at < *due);
    let due = (named.iter())
        .filter_map(|action| match action {
            Open::Timer { due, .. } => Some(*due),
            _ => None,
        })
        .filter(ahead)
        .min();
    let uncancelled = |w: &Waiting<'_>| w.laying.as_ref().is_some_and(|own| !own.is_cancelled());
    let owed = (waiting.iter()).any(|w| uncancelled(w) && !named.contains(&w.action));
    let task = ctx.history_length();
    let renamed = move |s: &TargetUpdate| {
        let record = s.record.as_ref().ok();
        record.is_none_or(|record| record::open(record) != named)
    };
    let mut renamed = pin!(ctx.wait_condition_with_options(renamed, detached()));
    let mut cancelled = pin!(cancel.map(|token| token.cancelled()));
    poll_fn(|cx| {
        let mut ends = Vec::new();
        waiting.retain_mut(|w| match w.end.as_mut().poll(cx) {
            Poll::Ready(end) => {
                ends.push(end);
                false
            }
            Poll::Pending => true,
        });
        let reached = due
            .zip(ctx.workflow_time())
            .is_some_and(|(due, at)| at >= due);
        let reached = reached || owed && ctx.history_length() > task;
        let cancelled = (cancelled.as_mut().as_pin_mut()).is_some_and(|c| c.poll(cx).is_ready());
        let idle = ends.is_empty() && !reached && !cancelled;
        if idle && renamed.as_mut().poll(cx).is_pending() {
            Poll::Pending
        } else {
            Poll::Ready(ends)
        }
    })
    .await
}

/// Starts `action` at the task's time `at` on the request's `file`, and returns the wait for its
/// end as the record's event. An activity takes `token`, which no cancel request reaches, and a
/// laying a child of it, by which [`start_named`] cancels that laying alone. An action on
/// the target runs as one attempt under bounds of its own, and ends `unknown` where it ended with
/// no report of its run or the runner stopped it at its bound. A write of the workflow's own runs
/// within `bound`, the due moment that the record which names it gives it: one that ended for good
/// ends as failed, and the reply's failure stays an error, which ends the workflow, marked as
/// one that no retry runs again where the reply's was, with the
/// reply's failure as its cause. A resolution whose tries the engine ended at its bound hands the
/// record no end, and a laying hands it its last error; neither starts where its bound has come
/// at `at`, as a timeout of 0 would read as none: the timer of that bound, which the record names
/// beside it, ends the stage or the holder's turn. A timer whose due moment has come at `at` starts
/// nothing as well. A laying's input takes `terms`, the record's as it named the action.
fn begin<'a>(
    ctx: &'a WorkflowContext<TargetUpdate>,
    token: &WorkflowCancellationToken,
    file: &RequestFile,
    action: &Open,
    bound: Option<SystemTime>,
    terms: Terms,
    at: SystemTime,
) -> Waiting<'a> {
    let mut waits = Waiting {
        action: action.clone(),
        end: Box::pin(std::future::pending()),
        laying: None,
    };
    let file = file.clone();
    let bound = match action {
        Open::Timer { due, .. } => Some(*due),
        _ => bound,
    };
    if bound.is_some_and(|due| due <= at) {
        return waits;
    }
    // The options of a laying and of a reply: a write whose worker died ends its attempt at the
    // heartbeat timeout, and the engine's next goes to a worker that runs.
    let options_at = |attempt| {
        let mut options = options(attempt, DOUBLING, bound, at, token);
        options.heartbeat_timeout = Some(HEARTBEAT_TIMEOUT);
        options
    };
    let acts = |closing, heartbeat| acts(closing, heartbeat, token);
    waits.end = match action.clone() {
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
                terms,
            };
            // Cancelled, it ends once no attempt of it runs: an attempt in flight runs to its end.
            let own = token.child_token();
            let mut options = options_at(ACTIVITY_TIMEOUT);
            options.cancellation_type = ActivityCancellationType::WaitCancellationCompleted;
            options.cancellation_token = Some(own.clone());
            let laid = ctx.execute_activity(Activities::assign, input, options);
            waits.laying = Some(own);
            Box::pin(async move {
                // An end at the bound reaches the record as well: the bound's deadline ends the
                // holder's turn, and the task that reads it lists the laying with that error.
                let ended = match laid.await {
                    Ok(_) => Laying::Laid,
                    Err(ActivityExecutionError::Failed(failed))
                        if failed.retry_state() == RetryState::Timeout =>
                    {
                        let error = ActivityExecutionError::Failed(failed);
                        Laying::Outlasted(why(&error))
                    }
                    Err(error) => Laying::Failed(why(&error)),
                };
                Ok(Event::Laid {
                    name,
                    version,
                    ended,
                })
            })
        }
        Open::Resolve => {
            let options = options(RESOLVE_TIMEOUT, STEADY, bound, at, token);
            let resolved = ctx.execute_activity(Activities::resolve, file, options);
            Box::pin(async move {
                let ended = handed(resolved.await).await;
                Ok(Event::Resolved(ended.map_err(|error| why(&error))))
            })
        }
        Open::Install {
            number,
            version,
            closing,
        } => {
            let input = Act { file, version };
            let installed =
                ctx.execute_activity(Activities::install, input, acts(closing, HEARTBEAT_TIMEOUT));
            Box::pin(async move {
                let ended = acted(installed.await);
                Ok(Event::Installed { number, ended })
            })
        }
        Open::Apply { number, version } => {
            let input = Act { file, version };
            let applied = ctx.execute_activity(
                Activities::apply,
                input,
                acts(false, APPLY_HEARTBEAT_TIMEOUT),
            );
            Box::pin(async move {
                let ended = acted(applied.await);
                Ok(Event::Applied { number, ended })
            })
        }
        Open::Verify {
            number, closing, ..
        } => {
            let verified =
                ctx.execute_activity(Activities::verify, file, acts(closing, HEARTBEAT_TIMEOUT));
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
            let replied =
                ctx.execute_activity(Activities::reply, reply, options_at(ACTIVITY_TIMEOUT));
            Box::pin(async move {
                match replied.await {
                    // An end that no retry runs again fails the update so, its cause kept.
                    Err(ActivityExecutionError::Failed(failed))
                        if failed.retry_state() == RetryState::NonRetryableFailure =>
                    {
                        let message = failed.failure().message.clone();
                        let cause = Box::new(IncomingError::Activity(failed));
                        let failure = ApplicationFailure::builder(message).non_retryable(true);
                        Err(failure.cause(cause).build().into())
                    }
                    replied => replied
                        .map(|_| Event::Replied { ok: true })
                        .map_err(Into::into),
                }
            })
        }
        Open::Answer => Box::pin(std::future::pending()),
    };
    waits
}

/// The end of the resolution as the driver hands it to the record: none where the engine ended
/// its tries at its bound, whose timer the record names beside it. The server reports that
/// end with the retry state `Timeout`, as the pinned server 1.32 does also for an attempt still
/// queued or running at the bound. An end at a count of attempts, which only a history of an
/// earlier build holds, stays the failure it was.
async fn handed<T>(
    end: Result<T, ActivityExecutionError>,
) -> Result<T, Box<ActivityExecutionError>> {
    match end {
        Err(ActivityExecutionError::Failed(failed))
            if failed.retry_state() == RetryState::Timeout =>
        {
            std::future::pending().await
        }
        end => end.map_err(Box::new),
    }
}

/// The activity's reason: the deepest nonempty message in the failure chain.
fn why(error: &ActivityExecutionError) -> String {
    let mut message = error.failure().map(|failure| failure.message.as_str());
    let mut cause = error.cause();
    while let Some(inner) = cause {
        let said = Some(inner.failure().message.as_str()).filter(|m| !m.is_empty());
        message = said.or(message);
        cause = inner.cause();
    }
    let said = message.filter(|m| !m.is_empty());
    said.map_or_else(|| error.to_string(), str::to_owned)
}

/// `acted` reads how an install or an application ended: its evidence where the activity
/// returned, else what its attempt's failure details carry, a refusal, a failure or an end with
/// no report; a failure whose details carry nothing, or carry a completion, is a failure, with
/// the evidence it names; an attempt that the engine ended with no report of the activity's, or
/// whose details do not decode, ends `unknown`.
fn acted(ended: Result<PathBuf, ActivityExecutionError>) -> Acted {
    match ended {
        Ok(evidence) => Acted::Completed(evidence),
        Err(error) => match unreported::<Acted>(&error) {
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
/// where its failure details carry the runner's stop at its bound or do not decode; else a
/// failure, with what its evidence states where the details carry that.
fn read(ended: Result<Reading, ActivityExecutionError>) -> Read {
    match ended {
        Ok(reading) => Read::Passed(reading),
        Err(error) => match (unreported::<Reading>(&error), reported(&error)) {
            (_, Some(Acted::Unknown(reason))) | (Some(reason), _) => Read::Unknown(reason),
            _ => Read::Failed(reported(&error)),
        },
    }
}

/// Why an attempt ended with no report of its activity, where it did: its bound passed, it
/// missed its heartbeat or it never started, or the engine ended it otherwise. An application
/// failure is the activity's own report, but for one whose details are there and are no `T`.
fn unreported<T: DeserializeOwned + 'static>(error: &ActivityExecutionError) -> Option<String> {
    let reason = match error.cause() {
        Some(IncomingError::Application(failure)) if failure.details::<T>().is_ok() => return None,
        Some(IncomingError::Application(_)) => "its report could not be read",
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

/// The options of every write of the workflow's own, the one place of its retries: an attempt
/// asks for `attempt`;
/// the engine tries again with no count of attempts, 1 second behind the first and `growth` times
/// as long behind each later one, up to 30 seconds; and where the record names a `bound`, the
/// schedule-to-close timeout is the time from the task's time `at` to it, which ends the tries
/// and cuts an attempt's timeout to what is left, so that the engine schedules no attempt behind
/// that timeout. The server counts that timeout from its own record of the activity's
/// scheduling, the worker's completion of the workflow task that schedules it, which a late task
/// puts behind the record's `bound` by up to that task's timeout; the record's timer ends the
/// stage, at the bound or behind it by the lag of the task that started the timer, since the
/// server counts a timer, too, from the completion of that task. No cancel request reaches
/// `token`, which the activity takes.
fn options(
    attempt: Duration,
    growth: f64,
    bound: Option<SystemTime>,
    at: SystemTime,
    token: &WorkflowCancellationToken,
) -> ActivityOptions {
    let close = match bound {
        Some(due) => ActivityCloseTimeouts::ScheduleAndStartToClose {
            schedule_to_close: due.duration_since(at).unwrap_or_default(),
            start_to_close: attempt,
        },
        None => ActivityCloseTimeouts::StartToClose(attempt),
    };
    let retries = RetryPolicy::builder()
        .initial_interval(FIRST_RETRY)
        .backoff_coefficient(growth)
        .maximum_interval(RETRY_CAP)
        .build();
    ActivityOptions::with_close_timeouts(close)
        .retry_policy(retries)
        .cancellation_token(token.clone())
        .build()
}

/// The options of an action on the target: one engine attempt under the heartbeat timeout
/// `heartbeat`, inside the close's bound from its schedule in a close, else inside the
/// start-to-close bound.
fn acts(closing: bool, heartbeat: Duration, token: &WorkflowCancellationToken) -> ActivityOptions {
    let bound = if closing {
        ActivityCloseTimeouts::ScheduleToClose(CLOSE_STEP)
    } else {
        ActivityCloseTimeouts::StartToClose(ACTIVITY_TIMEOUT)
    };
    ActivityOptions::with_close_timeouts(bound)
        .heartbeat_timeout(heartbeat)
        .retry_policy(RetryPolicy::builder().maximum_attempts(1).build())
        .cancellation_token(token.clone())
        .build()
}
