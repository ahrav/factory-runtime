//! The binary `factory-runtime`: the worker, the request, the answer, the transfer and the record
//! of one dashboard update.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use factory_runtime::connection::Error::Connect;
use factory_runtime::connection::Target;
use factory_runtime::update::hold::Hold;
use factory_runtime::update::{FormatError, Holders, Outcome, Request, UpdateResult};
use factory_runtime::workflow::{
    Activities, DashboardUpdate, Transfer, Transferred, HEARTBEAT_INTERVAL, TASK_QUEUE,
};
use temporalio_client::errors::{
    WorkflowGetResultError, WorkflowInteractionError, WorkflowQueryError, WorkflowStartError,
    WorkflowUpdateError,
};
use temporalio_client::tonic::Code;
use temporalio_client::{
    Client, WorkflowDescribeOptions, WorkflowExecuteUpdateOptions, WorkflowExecutionStatus,
    WorkflowGetResultOptions, WorkflowIdReusePolicy, WorkflowQueryOptions, WorkflowSignalOptions,
    WorkflowStartOptions,
};
use temporalio_common::data_converters::RawValue;
use temporalio_common::protos::temporal::api::common::v1::Payload;
use temporalio_common::worker::WorkerDeploymentOptions;
use temporalio_sdk::{Runtime, Worker, WorkerOptions};
use tokio::signal::unix::{signal, Signal, SignalKind};

/// A working value: how long `record` waits for a worker to answer its query.
const RECORD_TIMEOUT: Duration = Duration::from_secs(15);
/// A working value: how long `transfer` waits for its outcome. A workflow task can wait 10
/// seconds on the sticky queue of a killed worker before another worker takes it: the SDK's
/// default, and no lower bound on every call.
const TRANSFER_TIMEOUT: Duration = Duration::from_secs(15);

const USAGE: &str = "usage:
  factory-runtime worker --apply <command> --verify <command> [--holders <file>]
  factory-runtime request <file>
  factory-runtime answer --request <id> --as <name> [--authority <n>]
  factory-runtime transfer --request <id> --to <name> --expect <n>
  factory-runtime record --request <id> --out <file>
The server is the one TEMPORAL_ADDRESS names, in the namespace TEMPORAL_NAMESPACE names. Each
command of the worker is split into words at blank space and started with no shell. Each run of
the applier or the verifier is one attempt of up to 60 seconds with a heartbeat each second and
a heartbeat timeout of 3 seconds, and the update counts up to 3 runs of each under an authority
version; the worker kills the process group of a run that reaches its 60 seconds. Behind an
application that failed or whose end the update did not see, the verifier reads the target once
any install that is due has run and ahead of any further application, which runs only behind a
read that found the change absent, and not at all behind an application of unknown end that no
install fenced. Inside a run's attempt, a making of its files that the file system refuses for a
while, or a start refused for want of a resource, is made again 1 second later while the
attempt's bound stands. A laying of an instruction, a resolution of an address or a reply that
fails for a while, as where the file system refuses its write, is tried again until the deadline
that bounds it, the reply's with no bound. On SIGTERM or SIGINT the worker takes no new task,
waits for its running activities and ends at status 0. `request` waits for the update's end up
to the request's deadline and 12 seconds more: it ends at 0 where the result reads completed, at
1 where it reads failed, and at 3 where no outcome of its run stands: it started nothing, its
start got no answer, its end was not seen inside its wait or the server gave no word of it to
the wait, or the update ended with no result of its own; the update goes on behind it. A
later `request` of the same file starts nothing and says how the update stands. A `request` on a
result's path that another update holds, or under a hold that an ended update left, starts
nothing, ends at status 3 and names the holder or the hold's file to remove, and one whose id's
instruction stands beside the result starts nothing. `transfer` ends at 0 where the record took
the next version and its holder, at 1 where the update refused it, and at 3 with no connection
or no outcome in 15 seconds. `record` writes the update's record as a worker returns it, and
waits up to 15 seconds for one. The worker reads the holders file once, at its start, and
resolves from it the address of a request that names no owner and successor.";

#[tokio::main]
async fn main() -> ExitCode {
    let Some(args) = std::env::args_os()
        .skip(1)
        .map(|arg| arg.into_string().ok())
        .collect::<Option<Vec<String>>>()
    else {
        eprintln!("factory-runtime: an argument is not UTF-8 text\n{USAGE}");
        return ExitCode::from(2);
    };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let version = |n: &str| n.parse::<u64>().ok();
    let ran = match (args.as_slice(), args.last().and_then(|n| version(n))) {
        (["worker", "--apply", apply, "--verify", verify], _) => worker(apply, verify, None).await,
        (["worker", "--apply", apply, "--verify", verify, "--holders", holders], _) => {
            worker(apply, verify, Some(Path::new(holders))).await
        }
        (["request", file], _) => request(Path::new(file)).await,
        (["answer", "--request", id, "--as", name], _) => answer(id, name, None).await,
        (["answer", "--request", id, "--as", name, "--authority", _], Some(n)) => {
            answer(id, name, Some(n)).await
        }
        (["transfer", "--request", id, "--to", name, "--expect", _], Some(n)) => {
            transfer(id, name, n).await
        }
        (["record", "--request", id, "--out", out], _) => record(id, Path::new(out)).await,
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match ran {
        Ok(code) => code,
        Err(message) => failed(args[0], &message),
    }
}

/// Prints `message` and ends the failed `command`: `request` at `NO_OUTCOME`, since no outcome of
/// its run stands where it fails, and every other command at 1.
fn failed(command: &str, message: &str) -> ExitCode {
    eprintln!("factory-runtime: {message}");
    ExitCode::from(if command == "request" { NO_OUTCOME } else { 1 })
}

/// Registers the workflow and its activities on the task queue and runs until SIGTERM or SIGINT
/// reaches it. It then polls for no new task, waits for the activities it runs, reports them and
/// ends at status 0, so a stopped worker loses the outcome of no command it started. The limit
/// bounds each command, an attempt has its allowance, and the syncs behind a command have no
/// bound of their own. It reads the holders file at `holders` once,
/// ahead of its connection, and ends above status 0 where the file cannot be read by its rules.
/// Where the namespace is missing it ends with the worker's message: the runtime creates no
/// namespace.
async fn worker(apply: &str, verify: &str, holders: Option<&Path>) -> Result<ExitCode, String> {
    let apply = words("--apply", apply)?;
    let verify = words("--verify", verify)?;
    let holders = match holders {
        Some(file) => Holders::read(file).map_err(|e| located(file, e))?,
        None => Holders::default(),
    };
    let client = connect().await?;
    let mut terminate = stop_signal(SignalKind::terminate())?;
    let mut interrupt = stop_signal(SignalKind::interrupt())?;
    let stop = async move {
        tokio::select! {
            _ = terminate.recv() => {}
            _ = interrupt.recv() => {}
        }
    };
    let runtime = Runtime::from_current_tokio(Default::default())
        .map_err(|e| format!("no worker runtime: {e}"))?;
    let options = WorkerOptions::new(TASK_QUEUE)
        .register_workflow::<DashboardUpdate>()
        .map_err(|e| format!("the workflow did not register: {e}"))?
        .register_activities(Activities::new(apply, verify, holders))
        // An activity heartbeats each interval, and the worker sends each heartbeat in that time.
        .max_heartbeat_throttle_interval(HEARTBEAT_INTERVAL)
        // A named build id: without one the SDK checksums the whole executable at each start.
        .deployment_options(WorkerDeploymentOptions::from_build_id(
            env!("CARGO_PKG_VERSION").to_owned(),
        ))
        .build();
    Worker::new(&runtime, client, options)
        .map_err(|e| format!("no worker: {e}"))?
        .run_until(stop)
        .await
        .map_err(|e| format!("the worker stopped: {e}"))?;
    Ok(ExitCode::SUCCESS)
}

/// Takes the signal `kind` from its default, which ends the process at once.
fn stop_signal(kind: SignalKind) -> Result<Signal, String> {
    signal(kind).map_err(|e| format!("no handler of a stop signal: {e}"))
}

/// `request` reads the file once and holds its paths to the runtime's directories, and then looks
/// in this order: at the result's path, at the hold of that path, at the runs of its id beside the
/// result, and at an instruction of its id under `assignments/` there. Where an entry stands at
/// the result's path, the hold of its own id stands on that path, the runs of its id stand, or an
/// instruction of its id stands, or where the namespace holds an update of its id, it starts
/// nothing, ends at `NO_OUTCOME` and says so, and adds, where the server holds that update with a
/// status this build names, whether it is open or how it ended. Where nothing stands at the
/// result's path and the hold of another
/// id, or an entry that reads as no hold, stands on it, it starts nothing, ends at `NO_OUTCOME` and
/// says why, by [`held_elsewhere`] or [`no_hold`]. Else it starts
/// the update with the file's path and text and waits for its end, no longer than the request's
/// deadline and `REPLY_MARGIN`; the wait holds nothing durable, and the update goes on behind
/// the command's end. [`report`] says how the update stands.
async fn request(file: &Path) -> Result<ExitCode, String> {
    let request = Request::read(file)
        .and_then(|request| request.check_paths().map(|()| request))
        .map_err(|e| located(file, e))?;
    let (id, path) = (request.id(), request.result());
    let runs = request.runs();
    // The runtime's directory `runs` is read without following a link ahead of its first use.
    if let Some(tree) = runs.parent() {
        if tree
            .symlink_metadata()
            .is_ok_and(|m| m.file_type().is_symlink())
        {
            return Err(format!("{}: the runs directory is a link", tree.display()));
        }
    }
    let standing = match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Ok(_) => Some(format!(
            "{}: a file stands at the result's path",
            path.display()
        )),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let hold = request.hold();
    let standing = match standing {
        Some(standing) => Some(standing),
        None => match Hold::read(&hold) {
            Hold::Free => None,
            Hold::Of(holder) if holder == id => Some(format!(
                "{}: the hold of this id stands on the result's path",
                hold.display()
            )),
            Hold::Of(holder) => return Err(held_elsewhere(&request, &holder).await),
            Hold::Unread => return Err(no_hold(&request)),
        },
    };
    let standing = match standing {
        Some(refused) => Some(refused),
        None => match runs.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Ok(_) => Some(format!(
                "{}: the runs of this id stand beside the result",
                runs.display()
            )),
            // A lookup that fails refuses ahead of any connection, as one of the result's path does.
            Err(e) => return Err(later(format!("{}: {e}", runs.display()), None)),
        },
    };
    let standing = standing.or_else(|| {
        let laid = request.standing_instruction()?;
        Some(format!(
            "{}: an instruction of this id stands beside the result",
            laid.display()
        ))
    });
    if let Some(refused) = standing {
        // The connection and the look behind it end inside one wait, so a server that stalls
        // holds no refusal: behind the wait the refusal has no word of the update.
        let look = async { held(&connect().await.ok()?, &request).await };
        let held = tokio::time::timeout(REPLY_MARGIN, look)
            .await
            .ok()
            .flatten();
        return Err(later(refused, held));
    }
    let client = connect().await?;
    let options = WorkflowStartOptions::new(TASK_QUEUE, id)
        .id_reuse_policy(WorkflowIdReusePolicy::RejectDuplicate)
        .build();
    let wait = Duration::from_secs(request.deadline_seconds()) + REPLY_MARGIN;
    // The wait counts from the start of the update, as the request's deadline does.
    let limit = tokio::time::Instant::now() + wait;
    let start = client.start_workflow(DashboardUpdate::run, request.file().clone(), options);
    let handle = match tokio::time::timeout_at(limit, start).await {
        Ok(Ok(handle)) => handle,
        Ok(Err(WorkflowStartError::AlreadyStarted { .. })) => {
            let held = held(&client, &request).await;
            let refused = format!("request {id}: the namespace holds an update of this id");
            return Err(later(refused, held));
        }
        Ok(Err(e)) => return Err(unstarted(id, Some(e))),
        Err(_) => return Err(unstarted(id, None)),
    };
    let end = handle.get_result(WorkflowGetResultOptions::default());
    let end = tokio::time::timeout_at(limit, end).await.ok();
    report(&request, end.map(|end| end.map(|_| ())), wait)
}

/// A working value: how long `request` waits for the update's end behind the request's deadline.
const REPLY_MARGIN: Duration = Duration::from_secs(12);

/// RPC codes outside `refused` leave the start outcome unknown: a transport or server fault can
/// occur after the server accepts the start request. `None` is a start with no answer by the
/// wait's limit.
fn unstarted(id: &str, error: Option<WorkflowStartError>) -> String {
    let refused = [
        Code::InvalidArgument,
        Code::NotFound,
        Code::PermissionDenied,
        Code::Unauthenticated,
        Code::FailedPrecondition,
        Code::Unimplemented,
    ];
    match error {
        Some(WorkflowStartError::Rpc(status)) if refused.contains(&status.code()) => format!(
            "request {id}: the server refused its start: {}",
            status.code().description()
        ),
        Some(WorkflowStartError::PayloadConversion(_)) => {
            format!("request {id} did not start: it could not be encoded for the server")
        }
        _ => format!(
            "request {id}: no answer from the server to its start, so it may have started: a \
             later request of this file says how it stands"
        ),
    }
}

/// The status of `request` where the update's outcome is not known yet.
const NO_OUTCOME: u8 = 3;

/// What `request` says of the update of `request` at the end of its wait of `wait`, from what
/// stands at the result's path and the server's word, with none of the server's words: `end` is
/// `None` where the wait reached its limit, and an error that is no end of the update is a
/// failure to observe it. Behind an end, the result of the request's own id gives the line and
/// the status, 0 where it reads `completed` and 1 where it reads `failed`; with no such result it
/// says what stands there as its error, which ends it at `NO_OUTCOME`. Where the wait saw no end
/// by its limit, or the server gave no answer to the wait, it ends at `NO_OUTCOME`, says where
/// the result stands or will stand, and starts nothing again.
fn report(
    request: &Request,
    end: Option<Result<(), WorkflowGetResultError>>,
    wait: Duration,
) -> Result<ExitCode, String> {
    let id = request.id();
    match end {
        None => {
            let seconds = wait.as_secs();
            let stands = stands(request).open(request);
            println!(
                "request {id}: started, and it may still be running: its end was not seen inside \
                 its wait of {seconds} seconds; {stands}"
            );
            Ok(ExitCode::from(NO_OUTCOME))
        }
        Some(Err(e)) if !e.is_workflow_outcome() => {
            println!(
                "request {id}: started, and it may still be running: the wait for its end got \
                 no word of it from the server; `factory-runtime record --request {id} --out \
                 <file>` shows how it stands, and {}",
                stands(request).open(request)
            );
            Ok(ExitCode::from(NO_OUTCOME))
        }
        Some(ended) => {
            let standing = stands(request);
            let line = format!("request {id}: {}", standing.ended(request));
            let code = match standing {
                Standing::Own(result) if result.outcome == Outcome::Completed => ExitCode::SUCCESS,
                Standing::Own(_) => ExitCode::FAILURE,
                _ => {
                    // The innermost cause of a failure is the runtime's own word on it.
                    if let Err(WorkflowGetResultError::Failed(failed)) = ended {
                        let cause = std::iter::successors(Some(&*failed), |f| f.cause()).last();
                        return Err(format!("{line}; {}", cause.unwrap_or(&failed)));
                    }
                    return Err(line);
                }
            };
            println!("{line}");
            Ok(code)
        }
    }
}

/// What stands at a request's result path.
enum Standing {
    /// The result of the request's own id.
    Own(UpdateResult),
    /// The result of another request, of that id.
    Other(String),
    /// An entry that reads as no result, or that cannot be read, with why.
    Entry(String),
    /// Nothing, with the id of another request whose hold stands on the path, where one stands.
    Nothing(Option<String>),
}

fn stands(request: &Request) -> Standing {
    let path = request.result();
    match path.symlink_metadata() {
        Ok(entry) if entry.is_file() => {}
        Ok(_) => return Standing::Entry("is not a regular file".to_owned()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Standing::Nothing(match Hold::read(&request.hold()) {
                Hold::Of(holder) if holder != request.id() => Some(holder),
                _ => None,
            })
        }
        Err(e) => return Standing::Entry(format!("cannot be read: {e}")),
    }
    match UpdateResult::read(path) {
        Ok(result) if result.id == request.id() => Standing::Own(result),
        Ok(result) => Standing::Other(result.id),
        Err(FormatError::Io { source, .. }) => Standing::Entry(format!("cannot be read: {source}")),
        Err(_) => Standing::Entry("reads as no result".to_owned()),
    }
}

impl Standing {
    /// How an update that ended stands: its result's line, or that it has none.
    fn ended(&self, request: &Request) -> String {
        let path = request.result().display();
        match self {
            Standing::Own(result) => match result.outcome {
                Outcome::Completed => format!("completed; result {path}"),
                Outcome::Failed(stage) => {
                    let effect = result.effect.map(|e| format!(", effect {}", e.name()));
                    let effect = effect.unwrap_or_default();
                    format!("failed at {}{effect}; result {path}", stage.name())
                }
            },
            Standing::Other(other) => {
                format!("ended with no result of its own: {path} is the result of request {other}")
            }
            Standing::Entry(why) => {
                format!("ended with no result of its own: the entry at {path} {why}")
            }
            Standing::Nothing(Some(holder)) => format!(
                "ended with no result: nothing stands at {path}, and request {holder} holds that \
                 path"
            ),
            Standing::Nothing(None) => format!("ended with no result: nothing stands at {path}"),
        }
    }

    /// Where the result of an update that is open stands or will stand.
    fn open(&self, request: &Request) -> String {
        let path = request.result().display();
        match self {
            Standing::Own(_) => format!("its result stands at {path}"),
            _ => format!("its result will stand at {path}"),
        }
    }
}

/// How the server holds the update of the request's id: open, with where its result stands or
/// will stand, or how it ended; `None` where the server holds none, gives no answer within
/// `REPLY_MARGIN`, or gives a status this build does not name.
async fn held(client: &Client, request: &Request) -> Option<String> {
    let handle = client.get_workflow_handle::<DashboardUpdate>(request.id());
    let described = handle.describe(WorkflowDescribeOptions::default());
    let described = tokio::time::timeout(REPLY_MARGIN, described)
        .await
        .ok()?
        .ok()?;
    let standing = stands(request);
    Some(match open(described.status())? {
        true => format!(
            "the update of this id is open, and {}",
            standing.open(request)
        ),
        false => format!("the update of this id {}", standing.ended(request)),
    })
}

/// Whether an update of `status` is open: `true` while it runs or is paused, `false` once it
/// closed, and `None` for a status this build does not name.
fn open(status: WorkflowExecutionStatus) -> Option<bool> {
    use WorkflowExecutionStatus::{
        Canceled, Completed, ContinuedAsNew, Failed, Paused, Running, Terminated, TimedOut,
    };
    match status {
        Running | Paused => Some(true),
        Completed | Failed | Canceled | Terminated | TimedOut | ContinuedAsNew => Some(false),
        _ => None,
    }
}

/// The refusal of a request whose result's path holds at its hold's path an entry that reads as
/// no hold, which can be another request's result: the entry, what it is not, and that it is the
/// operator's to remove only where they know it as the hold of an update that ended.
fn no_hold(request: &Request) -> String {
    let (id, file, path) = (request.id(), request.hold(), request.result());
    let (file, path) = (file.display(), path.display());
    format!(
        "request {id}: {file} stands at the hold's path of {path} and reads as no hold: remove it \
         only where you know it as the hold of an update that ended, once no update writes at \
         {path}, so this request starts nothing"
    )
}

/// The refusal of a request whose result's path holds the hold of another request, `holder`: it
/// asks the server, in this namespace, whether the holder's update is open, and says that the
/// holder holds the path while its update is open, or paused; that its update ended, with the file
/// to remove once no update writes at the path; that the server does not know the id, with the
/// same step; or, where no connection or no answer came within `REPLY_MARGIN`, or a status this
/// build does not name, that the server gave no word of the holder's update.
async fn held_elsewhere(request: &Request, holder: &str) -> String {
    let (id, file, path) = (request.id(), request.hold(), request.result());
    let (file, path) = (file.display(), path.display());
    let free = format!("remove {file} once no update writes at {path}");
    let status = match connect().await {
        Ok(client) => {
            let handle = client.get_workflow_handle::<DashboardUpdate>(holder);
            let described = handle.describe(WorkflowDescribeOptions::default());
            tokio::time::timeout(REPLY_MARGIN, described).await.ok()
        }
        Err(_) => None,
    };
    let said = match status.map(|described| described.map(|d| open(d.status()))) {
        Some(Ok(Some(true))) => {
            format!("request {holder} holds the result's path {path}, and its update is open")
        }
        Some(Ok(Some(false))) => {
            format!("request {holder} holds the result's path {path}, and its update ended: {free}")
        }
        Some(Err(WorkflowInteractionError::NotFound(_))) => format!(
            "{file} holds the path for request {holder}, which the server does not know: {free}"
        ),
        _ => format!(
            "request {holder} holds the result's path {path}, and the server gave no word of its \
             update"
        ),
    };
    format!("request {id}: {said}, so this request starts nothing")
}

/// The refusal of a later request of a file, `refused`, with how the server holds the update
/// of its id where it holds one.
fn later(refused: String, held: Option<String>) -> String {
    match held {
        Some(held) => format!("{refused}, so this request starts nothing; {held}"),
        None => format!("{refused}, so this request starts nothing"),
    }
}

/// Sends one answer in the name `name`, naming the authority version `authority` where given, to
/// the update of the request `id`. The server's taking it completes nothing: the record judges
/// it, and the result's `answered_by` names whose answer counted.
async fn answer(id: &str, name: &str, authority: Option<u64>) -> Result<ExitCode, String> {
    let mut input = serde_json::json!({ "name": name });
    if let Some(n) = authority {
        input["authority"] = n.into();
    }
    let payload = Payload {
        metadata: [("encoding".to_owned(), b"json/plain".to_vec())].into(),
        data: input.to_string().into_bytes(),
        ..Default::default()
    };
    let client = connect().await?;
    client
        .get_workflow_handle::<DashboardUpdate>(id)
        .signal(
            DashboardUpdate::answer,
            RawValue::new(vec![payload]),
            WorkflowSignalOptions::default(),
        )
        .await
        .map_err(|e| format!("no answer was delivered to request {id}: {e}"))?;
    Ok(ExitCode::SUCCESS)
}

/// Hands the duty of the request `id` to `to` where it stands at the version `expect`, by one
/// update whose id is made of the two, so the same command again returns the first outcome. It
/// ends at 0 where the record took the next version and its holder; at 1 with the one-line
/// reason where the update refused it, or where the server holds no open update of that id or
/// refuses the call's arguments;
/// and at 3 where no outcome came: no connection, none in `TRANSFER_TIMEOUT`, or another error.
/// Status 0 says nothing of the target.
async fn transfer(id: &str, to: &str, expect: u64) -> Result<ExitCode, String> {
    let target = Target::from_env().map_err(|e| e.to_string())?;
    let input = Transfer {
        to: to.to_owned(),
        expect,
    };
    let options = WorkflowExecuteUpdateOptions::builder()
        .update_id(format!("transfer-{expect}-{to}"))
        .build();
    let unknown = |why: String| {
        eprintln!(
            "factory-runtime: request {id}: {why}; the same command again or record settles it"
        );
        Ok(ExitCode::from(3))
    };
    let client = match target.connect().await {
        Err(e @ Connect(..)) => return unknown(format!("the transfer has no outcome: {e}")),
        connected => connected.map_err(|e| e.to_string())?,
    };
    let handle = client.get_workflow_handle::<DashboardUpdate>(id);
    let sent = handle.execute_update(DashboardUpdate::transfer, input, options);
    let reason = match tokio::time::timeout(TRANSFER_TIMEOUT, sent).await {
        Ok(Ok(Transferred::Accepted { version, holder })) => {
            println!("request {id}: version {version}, held by {holder}");
            return Ok(ExitCode::SUCCESS);
        }
        Ok(Ok(Transferred::Refused { reason })) => reason,
        Ok(Err(WorkflowUpdateError::Failed(failure))) => failure.message,
        Ok(Err(WorkflowUpdateError::NotFound(status))) => status.message().to_owned(),
        Ok(Err(WorkflowUpdateError::Rpc(status))) if status.code() == Code::InvalidArgument => {
            status.message().to_owned()
        }
        Ok(Err(e)) => return unknown(format!("the transfer has no outcome: {e}")),
        Err(_) => return unknown(format!("no outcome in {TRANSFER_TIMEOUT:?}")),
    };
    eprintln!("factory-runtime: request {id}: {reason}");
    Ok(ExitCode::FAILURE)
}

/// Writes the record of the request `id`, as a query of its workflow returns it, whole at `out`:
/// to a new file beside `out`, which is linked at `out` where nothing stood there, and renamed
/// over the file that stood there otherwise.
/// Where the server knows no such id, where no worker answers within `RECORD_TIMEOUT`, or where
/// the update refused its request or its record's answer is above the workflow's `READ_OUT_CAP`,
/// it ends above status 0 and writes nothing. The server's message of an invalid argument, the
/// handler's refusal where the query failed, is printed as it stands.
/// Where the record carries no request that reads, or `Request::is_result` tells `out` as that
/// request's result, which the reply lays once, it ends at status 1 ahead of any staging.
async fn record(id: &str, out: &Path) -> Result<ExitCode, String> {
    let name = out.file_name().ok_or("the --out path names no file")?;
    let client = connect().await?;
    let handle = client.get_workflow_handle::<DashboardUpdate>(id);
    let query = handle.query(DashboardUpdate::record, (), WorkflowQueryOptions::default());
    let text = tokio::time::timeout(RECORD_TIMEOUT, query)
        .await
        .map_err(|_| format!("no worker gave the record of request {id} in {RECORD_TIMEOUT:?}"))?
        .map_err(|e| match &e {
            // A failed query reaches the client as an invalid argument with the handler's
            // message; the server's own refusal of a query's arguments is printed bare as well.
            WorkflowQueryError::Rpc(failed) if failed.code() == Code::InvalidArgument => {
                format!("no record of request {id}: {}", failed.message())
            }
            _ => format!("no record of request {id}: {e}"),
        })?;
    let request = factory_runtime::update::record::request_of(&text)
        .map_err(|e| format!("the record of request {id} carries no request that reads: {e}"))?;
    let named = request.is_result(out);
    if named.map_err(|e| format!("{}: not compared with the result: {e}", out.display()))? {
        return Err(format!(
            "{}: --out names the result of request {id}; no record was written; \
             choose a separate output file",
            out.display()
        ));
    }
    replace(out, name, request.result(), &text).map(|()| ExitCode::SUCCESS)
}

/// How many lookups [`replace`] makes of `out`, where an entry comes to stand behind each.
const TRIES: usize = 3;

/// Writes `text` to a file it creates beside `out`, under the first free name
/// `<name>.<pid>-<n>.tmp`, and renames that file over `out`, or links it at `out` where nothing
/// stood there at the lookup; where an entry stands there by then, the staged file goes and the
/// lookup runs again, `TRIES` times at most, with nothing replaced. An entry at a staging name
/// stays as it is, and a failed write or rename removes only the file this call created.
/// Where a file stands at `out`, or a link to one, the new file is created owner-only and given
/// that file's access bits ahead of the write, by [`carry`], and a link is itself replaced; where
/// nothing stands there, the caller's umask decides. An entry that is no regular file, such as a
/// directory or a socket, is refused. No staging name is the final name of `result`.
fn replace(out: &Path, name: &OsStr, result: &Path, text: &str) -> Result<(), String> {
    for _ in 0..TRIES {
        if publish(out, name, result, text)? {
            return Ok(());
        }
    }
    Err(format!(
        "{}: an entry came to stand there behind each of {TRIES} lookups; nothing was replaced",
        out.display()
    ))
}

/// One try of [`replace`]: `false` where an entry came to stand at `out` behind its lookup.
fn publish(out: &Path, name: &OsStr, result: &Path, text: &str) -> Result<bool, String> {
    let kept = match fs::metadata(out) {
        Ok(meta) if meta.is_file() => Some(meta),
        Ok(_) => return Err(format!("{}: no regular file", out.display())),
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(format!("{}: {e}", out.display())),
        Err(_) => None,
    };
    let (staged, mut file) = (0..)
        .find_map(|n: u64| {
            let mut staged = name.to_owned();
            staged.push(format!(".{}-{n}.tmp", std::process::id()));
            (Some(staged.as_os_str()) != result.file_name()).then_some(())?;
            let staged = out.with_file_name(staged);
            let mut options = File::options();
            options.write(true).create_new(true);
            if kept.is_some() {
                options.mode(0o600);
            }
            match options.open(&staged) {
                Err(e) if e.kind() == ErrorKind::AlreadyExists => None,
                created => Some(
                    created
                        .map(|file| (staged.clone(), file))
                        .map_err(|e| (staged, e)),
                ),
            }
        })
        .expect("some staging name is free")
        .map_err(|(staged, e)| format!("{}: {e}", staged.display()))?;
    #[cfg(test)]
    tests::rival(out);
    let renamed = kept.is_some();
    let written = kept
        .map_or(Ok(()), |kept| carry(&file, &kept))
        .and_then(|()| file.write_all(text.as_bytes()))
        .map_err(|e| format!("{}: {e}", staged.display()))
        .and_then(|()| {
            let published = if renamed {
                fs::rename(&staged, out)
            } else {
                fs::hard_link(&staged, out)
            };
            match published {
                Err(e) if !renamed && e.kind() == ErrorKind::AlreadyExists => Ok(false),
                published => published.map(|()| true),
            }
            .map_err(|e| format!("{}: {e}", out.display()))
        });
    if !renamed || written.is_err() {
        let _ = fs::remove_file(&staged);
    }
    written
}

/// Gives the staged `file` the access bits of `kept`, the file it replaces, and its group where
/// the caller may give it; where the group stays another, that group has no more access than
/// others have. Set-ID and sticky bits are left off, and an ACL is not carried.
fn carry(file: &File, kept: &fs::Metadata) -> std::io::Result<()> {
    if file.metadata()?.gid() != kept.gid() {
        let _ = std::os::unix::fs::fchown(file, None, Some(kept.gid()));
    }
    let carried = file.metadata()?.gid() == kept.gid();
    file.set_permissions(fs::Permissions::from_mode(access(kept.mode(), carried)))
}

/// The access bits of `mode`, its group's held to its others' where its group is not `carried`.
fn access(mode: u32, carried: bool) -> u32 {
    let bits = mode & 0o777;
    if carried {
        bits
    } else {
        bits & (!0o070 | bits << 3)
    }
}

async fn connect() -> Result<Client, String> {
    let target = Target::from_env().map_err(|e| e.to_string())?;
    target.connect().await.map_err(|e| e.to_string())
}

/// `located` relies on `FormatError::Io`'s `Display` implementation for path context.
fn located(path: &Path, error: FormatError) -> String {
    match error {
        FormatError::Io { .. } => error.to_string(),
        error => format!("{}: {error}", path.display()),
    }
}

/// Splits the command of `flag` into its words at blank space.
fn words(flag: &str, command: &str) -> Result<Vec<String>, String> {
    let words: Vec<String> = command.split_whitespace().map(str::to_owned).collect();
    if words.is_empty() {
        return Err(format!("the command of {flag} holds no word"));
    }
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use temporalio_client::tonic;

    /// Which update is open, by the status a client reads: one that runs or is paused is open,
    /// since a paused update can go on; each closed status is ended; a status that names none
    /// gives no word. Rejects a reading of a paused update as ended, under which `request` names
    /// the hold of an update that can go on as a file to remove.
    #[test]
    fn a_paused_update_is_open_and_a_closed_one_ended() {
        use WorkflowExecutionStatus::{
            Canceled, Completed, ContinuedAsNew, Failed, Paused, Running, Terminated, TimedOut,
            Unspecified,
        };
        assert_eq!([Running, Paused].map(open), [Some(true); 2]);
        let closed = [
            Completed,
            Failed,
            Canceled,
            Terminated,
            TimedOut,
            ContinuedAsNew,
        ];
        assert_eq!(closed.map(open), [Some(false); 6]);
        assert_eq!(open(Unspecified), None);
    }

    /// A transport or server fault can occur after the server accepts the start request: a start
    /// with no answer, or refused, ends `request` at 3, a failure of another command at 1. Rejects
    /// a `request` that ends it at 1, read as failed by a caller who starts the change again.
    #[test]
    fn a_start_whose_code_judges_no_request_may_have_started() {
        let said = |status| unstarted("update-7", Some(WorkflowStartError::Rpc(status)));
        let unknown = [
            tonic::Status::unknown("the response ended with no status"),
            tonic::Status::internal("the stream was reset"),
            tonic::Status::aborted("aborted"),
            tonic::Status::unavailable("the connection was reset"),
        ];
        for status in unknown {
            let line = said(status);
            assert!(line.contains("so it may have started"), "{line}");
        }
        let unanswered = unstarted("update-7", None);
        assert!(
            unanswered.contains("so it may have started"),
            "{unanswered}"
        );
        assert_eq!(failed("request", &unanswered), ExitCode::from(3));
        assert_eq!(failed("answer", "not delivered"), ExitCode::FAILURE);
        let refusals = [
            tonic::Status::invalid_argument("bad"),
            tonic::Status::not_found("no namespace"),
            tonic::Status::permission_denied("denied"),
        ];
        for status in refusals {
            let line = said(status);
            assert!(line.contains("the server refused its start"), "{line}");
            assert_eq!(failed("request", &line), ExitCode::from(3));
        }
    }

    /// `request` tells an end of the update from a failure to observe it. Behind an end it reads
    /// the result's path: no result there, or another request's result with its id, ends it at 3
    /// by `failed`, its own result at 0 or 1 by the outcome. Behind a transport error of the wait,
    /// and at the wait's limit, it ends at 3, the outcome not known, whatever stands at the path.
    /// Rejects a `request` that reads the server's silence as an end with no reply, which an
    /// outside reader's run showed while the update went on to complete (issue 33's row C31).
    #[test]
    fn request_tells_an_end_of_the_update_from_no_answer_to_its_wait() {
        let dir =
            std::env::temp_dir().join(format!("factory-runtime-report-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let text = r#"{"version": 0, "id": "update-7", "scope": "reports", "responsibility": "board",
            "target": "board", "change": "Add a row",
            "owner": "ada", "successor": "lin", "duty_deadline_seconds": 5,
            "deadline_seconds": 30, "result": "result.json"}"#;
        fs::write(dir.join("request.json"), text).unwrap();
        let request = Request::read(&dir.join("request.json")).unwrap();
        let wait = Duration::from_secs(42);
        use temporalio_common::data_converters::{
            FailureConverter, SerializationContextData as Context,
        };
        use temporalio_common::protos::temporal::api::failure::v1::Failure;
        let mut failed = Failure::application_failure("Workflow failed".into(), false);
        let cause = Failure::application_failure("/r: File name too long".into(), false);
        failed.cause = Some(Box::new(cause));
        let decode = temporalio_common::data_converters::DefaultFailureConverter::default();
        let ended = move || {
            let decoded = decode.to_error(failed.clone(), &Default::default(), &Context::None);
            Some(Err(WorkflowGetResultError::Failed(decoded.unwrap().into())))
        };
        let silent = || {
            let reset = tonic::Status::unavailable("the connection was reset");
            Some(Err(WorkflowGetResultError::Rpc(reset)))
        };
        let nothing = report(&request, ended(), wait).expect_err("no result");
        let unobserved = report(&request, silent(), wait);
        let limit = report(&request, None, wait);
        let result = |id: &str, outcome: &str| {
            let failed = match outcome {
                "failed" => r#", "failed_stage": "assignment""#,
                _ => r#", "answered_by": "ada", "evidence": "/evidence.md""#,
            };
            let text = format!(
                r#"{{"version": 0, "id": "{id}", "outcome": "{outcome}"{failed}, "live_adoption": "pending"}}"#
            );
            fs::write(dir.join("result.json"), text).unwrap();
        };
        result("update-8", "completed");
        let other = report(&request, ended(), wait).expect_err("another's result");
        let other_unobserved = report(&request, silent(), wait);
        result("update-7", "completed");
        let completed = report(&request, Some(Ok(())), wait);
        // An update whose workflow failed behind a completed result of its own id, as where the
        // reply ended at once at such a result that stood there, ends at 0 by the result.
        let failed_workflow = report(&request, ended(), wait);
        result("update-7", "failed");
        let failed = report(&request, ended(), wait);
        // `report` classifies `result.json` by its directory entry type even when the symlink
        // points to the request's own completed result.
        result("update-7", "completed");
        fs::rename(dir.join("result.json"), dir.join("elsewhere.json")).unwrap();
        std::os::unix::fs::symlink(dir.join("elsewhere.json"), dir.join("result.json")).unwrap();
        let linked = report(&request, ended(), wait).expect_err("a link");
        assert!(linked.contains("is not a regular file"), "{linked}");
        // `report` rejects the FIFO at `result.json` even when no writer connects and leaves the
        // FIFO in place.
        fs::remove_file(dir.join("result.json")).unwrap();
        let made = std::process::Command::new("mkfifo")
            .arg(dir.join("result.json"))
            .status()
            .unwrap();
        assert!(made.success(), "mkfifo ended with {made}");
        let (sent, got) = std::sync::mpsc::channel();
        let reading = request.clone();
        std::thread::spawn(move || sent.send(report(&reading, ended(), wait)));
        let fifo = got.recv_timeout(Duration::from_secs(10));
        let fifo = fifo.expect("report ends over a FIFO").expect_err("a FIFO");
        let stays = fs::symlink_metadata(dir.join("result.json")).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        let entry = format!(
            "the entry at {} is not a regular file",
            dir.join("result.json").display()
        );
        assert!(fifo.contains(&entry), "{fifo}");
        assert!(std::os::unix::fs::FileTypeExt::is_fifo(&stays.file_type()));
        assert!(
            nothing.contains("ended with no result: nothing stands at"),
            "{nothing}"
        );
        assert!(nothing.ends_with("; /r: File name too long"), "{nothing}");
        assert!(
            other.contains("is the result of request update-8"),
            "{other}"
        );
        let codes = [
            unobserved,
            limit,
            other_unobserved,
            completed,
            failed_workflow,
            failed,
        ];
        let three = ExitCode::from(3);
        let expected = [
            three,
            three,
            three,
            ExitCode::SUCCESS,
            ExitCode::SUCCESS,
            ExitCode::FAILURE,
        ];
        assert_eq!(codes.map(Result::unwrap), expected);
    }

    /// Behind an update that ended with no result, `request` names the request whose hold stands
    /// on the result's path, read from the hold's file, and names none where the hold is its own
    /// or none stands. Rejects a line that names no holder, under which the loser of two
    /// requests at one moment is not told who holds the path while the winner's result is still
    /// to come.
    #[test]
    fn an_end_with_no_result_names_the_holder_of_the_path() {
        let dir =
            std::env::temp_dir().join(format!("factory-runtime-loser-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let text = r#"{"version": 0, "id": "update-7", "scope": "reports", "responsibility": "board",
            "target": "board", "change": "Add a row",
            "owner": "ada", "successor": "lin", "duty_deadline_seconds": 5,
            "deadline_seconds": 30, "result": "result.json"}"#;
        fs::write(dir.join("request.json"), text).unwrap();
        let request = Request::read(&dir.join("request.json")).unwrap();
        let said = || {
            let ended = Some(Err(WorkflowGetResultError::TimedOut));
            report(&request, ended, Duration::from_secs(42)).expect_err("no result")
        };
        let free = said();
        fs::create_dir(dir.join("holds")).unwrap();
        fs::write(request.hold(), "update-8\n").unwrap();
        let held = said();
        fs::write(request.hold(), "update-7\n").unwrap();
        let own = said();
        fs::remove_dir_all(&dir).unwrap();
        let nothing = format!(
            "request update-7: ended with no result: nothing stands at {}",
            dir.join("result.json").display()
        );
        assert_eq!(
            held,
            format!("{nothing}, and request update-8 holds that path")
        );
        assert_eq!([free, own], [nothing.clone(), nothing]);
    }

    thread_local!(static RIVAL: Cell<Option<u32>> = const { Cell::new(None) });
    thread_local!(static WATCHED: Cell<Option<std::path::PathBuf>> = const { Cell::new(None) });

    /// Lays another call's record at `out`, at the mode a test set for it, once.
    /// Holds, once, that no entry stands at the path a test watches.
    pub(super) fn rival(out: &Path) {
        if let Some(watched) = WATCHED.take() {
            assert!(!watched.exists(), "{} stands", watched.display());
        }
        if let Some(mode) = RIVAL.take() {
            fs::write(out, "another record\n").unwrap();
            fs::set_permissions(out, fs::Permissions::from_mode(mode)).unwrap();
        }
    }

    /// Where another call's record comes to stand at `out` between this call's lookup, which saw
    /// none, and its publication, the output keeps that first record's mode and holds one whole
    /// record: for a first record of mode 400, owner-only and narrower than any usual umask gives,
    /// and for one of mode 666, wider than any umask but 000 gives; with no such record, the mode
    /// is a new file's at the umask. Rejects a rename over the record that came to stand, at this
    /// call's umask (round 2's panel finding C6).
    #[test]
    fn replace_keeps_the_mode_of_a_record_that_came_to_stand_after_the_lookup() {
        let dir = std::env::temp_dir().join(format!("factory-runtime-race-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let out = dir.join("record.json");
        fs::write(&out, "").unwrap();
        let umask = fs::metadata(&out).unwrap().mode() & 0o7777;
        fs::remove_file(&out).unwrap();
        let found = [Some(0o400), Some(0o666), None].map(|mode| {
            RIVAL.set(mode);
            replace(&out, OsStr::new("record.json"), Path::new(""), "{}\n").unwrap();
            let (meta, written) = (fs::metadata(&out).unwrap(), fs::read_to_string(&out));
            let count = fs::read_dir(&dir).unwrap().count();
            fs::remove_file(&out).unwrap();
            (meta.mode() & 0o7777, written.unwrap(), count)
        });
        fs::remove_dir_all(&dir).unwrap();
        for ((mode, written, count), first) in found.into_iter().zip([0o400, 0o666, umask]) {
            assert_eq!(mode, first);
            assert!(["{}\n", "another record\n"].contains(&written.as_str()));
            assert_eq!(count, 1, "no staging file stays");
        }
    }

    /// Where the result's final name is the first staging name, no file stands at it while the
    /// record is linked at `out`, nor while it is renamed over the record that stands. Rejects a
    /// staging name taken with no regard to the result's (the later review's finding on `publish`).
    #[test]
    fn replace_stages_no_file_at_the_result_s_name() {
        let dir = std::env::temp_dir().join(format!("factory-runtime-skip-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let result = dir.join(format!("record.json.{}-0.tmp", std::process::id()));
        let out = dir.join("record.json");
        for _ in 0..2 {
            WATCHED.set(Some(result.clone()));
            replace(&out, OsStr::new("record.json"), &result, "{}\n").unwrap();
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Files that stand at the first two staging names, the process's own, stay as they were, and
    /// the record replaces the file at `out`. Rejects a staging write that truncates or renames
    /// a file it did not create (panel finding C1).
    #[test]
    fn replace_leaves_an_entry_at_a_staging_name_alone() {
        let dir =
            std::env::temp_dir().join(format!("factory-runtime-replace-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let out = dir.join("record.json");
        fs::write(&out, "an earlier record\n").unwrap();
        let pid = std::process::id();
        let standing = [
            format!("record.json.{pid}.tmp"),
            format!("record.json.{pid}-0.tmp"),
        ];
        for name in &standing {
            fs::write(dir.join(name), "a file of another writer\n").unwrap();
        }
        replace(&out, OsStr::new("record.json"), Path::new(""), "{}\n").unwrap();
        let kept: Vec<String> = standing
            .iter()
            .map(|name| fs::read_to_string(dir.join(name)).unwrap())
            .collect();
        let written = fs::read_to_string(&out).unwrap();
        let count = fs::read_dir(&dir).unwrap().count();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(written, "{}\n");
        assert_eq!(kept, ["a file of another writer\n"; 2]);
        assert_eq!(count, 3, "the staging file of this call is gone");
    }

    /// The record that replaces an owner-only file at `out` stays owner-only. Rejects a new file
    /// left at the caller's umask, which no usual umask makes read-only for its owner alone
    /// (panel finding C3).
    #[test]
    fn replace_keeps_the_permission_bits_of_the_file_it_replaces() {
        let dir = std::env::temp_dir().join(format!("factory-runtime-mode-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let out = dir.join("record.json");
        fs::write(&out, "an earlier record\n").unwrap();
        fs::set_permissions(&out, fs::Permissions::from_mode(0o400)).unwrap();
        replace(&out, OsStr::new("record.json"), Path::new(""), "{}\n").unwrap();
        let mode = fs::metadata(&out).unwrap().permissions().mode() & 0o7777;
        let written = fs::read_to_string(&out).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(written, "{}\n");
        assert_eq!(mode, 0o400);
    }

    /// A link at `out` to an owner-only record is replaced by a file of its target's bits, and
    /// a socket at `out` is refused and stays. Rejects a link or a special file taken for no file
    /// and replaced at the caller's umask (round 2's panel finding C5).
    #[test]
    fn replace_takes_a_link_s_target_bits_and_refuses_a_special_file() {
        let dir = std::env::temp_dir().join(format!("factory-runtime-link-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let (target, out) = (dir.join("kept.json"), dir.join("record.json"));
        fs::write(&target, "an earlier record\n").unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o400)).unwrap();
        std::os::unix::fs::symlink(&target, &out).unwrap();
        replace(&out, OsStr::new("record.json"), Path::new(""), "{}\n").unwrap();
        let meta = fs::symlink_metadata(&out).unwrap();
        let kept = fs::read_to_string(&target).unwrap();
        let socket = dir.join("socket");
        let _listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        let refused = replace(&socket, OsStr::new("socket"), Path::new(""), "{}\n");
        let stays = fs::symlink_metadata(&socket).unwrap().file_type();
        let count = fs::read_dir(&dir).unwrap().count();
        fs::remove_dir_all(&dir).unwrap();
        assert!(meta.is_file());
        assert_eq!(meta.permissions().mode() & 0o7777, 0o400);
        assert_eq!(kept, "an earlier record\n");
        assert!(refused.is_err());
        assert!(std::os::unix::fs::FileTypeExt::is_socket(&stays));
        assert_eq!(count, 3, "no staging file stays");
    }

    /// A replaced file of mode 1640 comes back 0640 in its group, and a group that cannot be
    /// carried gets no more than others, by hand: 640 to 600, 674 to 644. Rejects a mode copied
    /// whole, its sticky bit with it, or group bits kept for another group (round 2's C3).
    #[test]
    fn replace_carries_access_bits_alone_and_a_group_no_wider() {
        let dir = std::env::temp_dir().join(format!("factory-runtime-bits-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let out = dir.join("record.json");
        fs::write(&out, "an earlier record\n").unwrap();
        fs::set_permissions(&out, fs::Permissions::from_mode(0o1640)).unwrap();
        let group = fs::metadata(&out).unwrap().gid();
        replace(&out, OsStr::new("record.json"), Path::new(""), "{}\n").unwrap();
        let meta = fs::metadata(&out).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!((meta.mode() & 0o7777, meta.gid()), (0o640, group));
        assert_eq!([access(0o640, false), access(0o674, false)], [0o600, 0o644]);
        assert_eq!(access(0o2664, true), 0o664);
    }
}
