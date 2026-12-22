//! The binary `factory-runtime`: the worker, the request, the answer, the transfer and the record
//! of one dashboard update, the writer and the reader of a checkpoint, the change and the
//! read-out of a namespace's allocation, and the read of a namespace's open updates.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::future::Future;
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::pin::pin;
use std::process::ExitCode;
use std::time::{Duration, SystemTime};

use factory_runtime::allocation::record::read_back;
use factory_runtime::allocation::Limits;
use factory_runtime::checkpoint::{self, carry};
use factory_runtime::connection::Error::Connect;
use factory_runtime::connection::Target;
use factory_runtime::update::hold::Hold;
use factory_runtime::update::shown;
use factory_runtime::update::{
    check_id, modes, parse_rfc3339, read_text, rfc3339, FormatError, Holders, Outcome, Request,
    Stage, UpdateResult, MOMENT_FORM, RESULT_BYTES,
};
use factory_runtime::workflow::{
    self, Activities, Allocation, Change, DashboardUpdate, Transfer, Transferred, ACTIVITY_TIMEOUT,
    HEARTBEAT_INTERVAL, TASK_QUEUE,
};
use futures::{stream, Stream, StreamExt, TryStreamExt};
use temporalio_client::errors::{
    WorkflowGetResultError, WorkflowInteractionError, WorkflowQueryError, WorkflowStartError,
    WorkflowUpdateError,
};
use temporalio_client::grpc::WorkflowService;
use temporalio_client::tonic::Code;
use temporalio_client::{
    tonic, Client, WorkflowDescribeOptions, WorkflowExecuteUpdateOptions, WorkflowExecutionStatus,
    WorkflowGetResultOptions, WorkflowQueryOptions,
};
use temporalio_common::protos::temporal::api::common::v1::WorkflowExecution;
use temporalio_common::protos::temporal::api::enums::v1::{
    PendingActivityState, PendingWorkflowTaskState, TaskQueueType,
};
use temporalio_common::protos::temporal::api::taskqueue::v1::TaskQueue;
use temporalio_common::protos::temporal::api::workflowservice::v1::{
    DescribeNamespaceRequest, DescribeTaskQueueRequest, DescribeWorkflowExecutionRequest,
    DescribeWorkflowExecutionResponse, ListWorkflowExecutionsRequest,
    ListWorkflowExecutionsResponse,
};
use temporalio_common::worker::WorkerDeploymentOptions;
use temporalio_common::WorkflowDefinition;
use temporalio_sdk::{Runtime, Worker, WorkerOptions};
use tokio::signal::unix::{signal, Signal, SignalKind};

/// A working value: how long `record` and `export` wait for a worker to answer each query.
const RECORD_TIMEOUT: Duration = Duration::from_secs(15);
/// A working value: how long `transfer` waits for its outcome. A workflow task that a killed
/// worker had started waits out its timeout before another worker takes it; a worker of this
/// build keeps no run between tasks, so no task waits on a sticky queue of its own.
const TRANSFER_TIMEOUT: Duration = Duration::from_secs(15);

/// A working value: how long `allocate` waits in all for its change's end, and `allocation` for a
/// worker's read-out.
const ALLOCATION_TIMEOUT: Duration = Duration::from_secs(15);
/// A working value: how long `updates` waits for the answer to each of its calls.
const UPDATES_TIMEOUT: Duration = Duration::from_secs(15);
/// A working value: how many updates `updates` asks the engine about at once.
const UPDATES_AT_ONCE: usize = 4;
/// The line of an allocation that ended: its run closed, and while the engine keeps that run no
/// change starts the allocation again.
const ENDED: &str = "the allocation of this namespace has ended";
/// A working value: how long a command waits, behind its end, for the runtime's threads to end.
/// Threads with no work end within it; one held by a hung host lookup is left to the process's
/// exit.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_millis(500);

const USAGE: &str = "usage:
  factory-runtime worker --apply <command> --verify <command> [--holders <file>]
  factory-runtime request <file>
  factory-runtime answer --request <id> --as <name> [--authority <n>]
  factory-runtime transfer --request <id> --to <name> --expect <n>
  factory-runtime record --request <id> --out <file>
  factory-runtime export --request <id> --to <dir>
  factory-runtime next --from <dir> [--at <time>]
  factory-runtime allocate --file <f> --expect <n>
  factory-runtime allocation --out <file>
  factory-runtime updates [--prefix <text>]
  factory-runtime --help
The server is the one TEMPORAL_ADDRESS names, in the namespace TEMPORAL_NAMESPACE names; the
server holds the namespace already, since no command creates one. The two options of worker
and of answer go in either order, ahead of the optional one.
worker: each command is split into words at blank space and started with no shell, so no word
of it holds a blank: name a script by a path free of blanks. The update counts up to 3 runs of
the applier and up to 3 of the verifier under an authority version, each run one attempt with a
heartbeat each second and a heartbeat timeout, counted from the last heartbeat that the engine
recorded, of 30 seconds for an application and of 3 for an install or a read,
each run for up to 60 seconds; the
worker sends SIGKILL to the process group of a run that reaches its 60 seconds, less what earlier
makings of its attempt took, and of a run whose command ends, and waits with no deadline for its own
process alone, SIGCHLD ignored or not. Behind a run that failed, the next of its kind starts 1 second
later, and 2 seconds behind the second such failure; a read that states no finding counts as failed,
so an update over a target that shows a change up to about 3 seconds late completes on a later read.
Behind an application that failed or whose end the update did
not see, the verifier reads the target once any install that is due has run and ahead of any further
application, which runs only behind a read that found the change absent, and not at all behind an
application of unknown end that no install fenced. Inside a run's attempt, a making of its files that
the file system refuses for a while, or a start refused for want of a resource, is made again 1
second later while the attempt's allowance stands. A laying of an instruction, a resolution of an
address or a reply that fails for a while, as where the file system refuses its write, is tried again
until the deadline that bounds it, the reply's with no bound. SIGTERM, SIGINT and SIGHUP each keep an
inherited disposition until their own handler stands, behind the connection; then each drains the
worker: it polls for no new task, though a standing poll can hand it one, waits for the commands it
runs, however long that wait stays open, and ends at status 0 where the drain completes. The worker
reads the holders file once, at its start, and resolves from it the address of a request that names
no owner and successor. A mode handed to a create call short of an owner bit the worker needs, by the
umask its thread reports, fails the operation ahead of the entry.
request: waits for the update's end up to the request's deadline and 12 seconds more and prints
its outcome with the result's path: it ends at 0 where the result reads completed, at 1 where it
reads failed, and at 3, no outcome of this run, where it started nothing, its start got no
answer, its end was not seen inside its wait or the server gave no word of it to the wait, or
the update ended with no result of its own; the update goes on behind it. A later request of the
same file starts nothing and says how the update stands. A request on a result's path that
another update holds, or under a hold that an ended update left, starts nothing and names the
holder or the hold's file to remove, and one whose id's instruction stands beside the result
starts nothing. Beside the result, the files of a failed application or verification stand
under runs/<id>/, and any instruction that a failed assignment laid under assignments/.
answer: prints that the server took the answer; the result's answered_by names whose answer
counted.
transfer: ends at 0 where the record took the next version and its holder, at 1 where the
update refused it, and at 3 with no connection or no outcome in 15 seconds.
record: writes the update's record as a worker returns it, and waits up to 15 seconds for one.
export: writes the checkpoint directory --to names, which must not stand, at a safe pause of
the update, and refuses outside one, as while the update waits for its next run behind one that
failed.
next: reads the checkpoint directory --from names with no server and prints the next safe
action at --at, a time of the form YYYY-MM-DDTHH:MM:SS.mmmZ, the present moment by default.
allocate: sends the limits' file <f> as a change of the namespace's allocation that expects its
version <n>, and ends at 0 where the allocation stands at n+1 with the file's limits, at 3
where it still stands at n or no value came in 15 seconds, and at 1 where it stands at another
version, at n+1 with other limits, or has ended.
allocation: writes the allocation's read-out, and waits up to 15 seconds for one.
updates: prints one JSON line for each open update of the namespace, or for each whose id begins
with <text>, and then a last line with their count, without which the lines are a part of them. It
asks the engine alone, so it needs no worker. It ends at 3 where a call got no answer in 15 seconds
or was refused for its rate.";

fn main() -> ExitCode {
    let Some(args) = std::env::args_os()
        .skip(1)
        .map(|arg| arg.into_string().ok())
        .collect::<Option<Vec<String>>>()
    else {
        return refuse_usage("an argument is not UTF-8 text");
    };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    // `next` reads a directory alone, so it is dispatched ahead of the runtime's start: no
    // setting of the runtime bears on it, and its usage error keeps status 2.
    let ran = match args.as_slice() {
        ["next", "--from", dir] => next(Path::new(dir), None),
        ["next", "--from", dir, "--at", at] => next(Path::new(dir), Some(at)),
        ["next", ..] => return refuse_usage(&usage_fault(&args)),
        _ => serve(&args),
    };
    match ran {
        Ok(code) => code,
        Err(message) => failed(args[0], &message),
    }
}

/// Runs every command but `next` on a runtime that it ends waiting no longer than
/// `SHUTDOWN_TIMEOUT` for its blocking threads, so a host lookup that hangs keeps no command alive
/// past the end it has printed, and the threads that end at once have ended ahead of the process.
fn serve(args: &[&str]) -> Result<ExitCode, String> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("build the runtime");
    let ran = runtime.block_on(commands(args));
    runtime.shutdown_timeout(SHUTDOWN_TIMEOUT);
    ran
}

/// Runs one command on the runtime, with the call for help and the usage's refusal.
async fn commands(args: &[&str]) -> Result<ExitCode, String> {
    let version = |n: &str| n.parse::<u64>().ok();
    match (args, args.last().and_then(|n| version(n))) {
        (["--help" | "-h" | "help"], _) => {
            say(io::stdout(), USAGE);
            Ok(ExitCode::SUCCESS)
        }
        (
            ["worker", "--apply", apply, "--verify", verify]
            | ["worker", "--verify", verify, "--apply", apply],
            _,
        ) => worker(apply, verify, None).await,
        (
            ["worker", "--apply", apply, "--verify", verify, "--holders", holders]
            | ["worker", "--verify", verify, "--apply", apply, "--holders", holders],
            _,
        ) => worker(apply, verify, Some(Path::new(holders))).await,
        (["request", file], _) => request(Path::new(file)).await,
        (
            ["answer", "--request", id, "--as", name] | ["answer", "--as", name, "--request", id],
            _,
        ) => answer(id, name, None).await,
        (
            ["answer", "--request", id, "--as", name, "--authority", _]
            | ["answer", "--as", name, "--request", id, "--authority", _],
            Some(n),
        ) => answer(id, name, Some(n)).await,
        (["transfer", "--request", id, "--to", name, "--expect", _], Some(n)) => {
            transfer(id, name, n).await
        }
        (["record", "--request", id, "--out", out], _) => record(id, Path::new(out)).await,
        (["export", "--request", id, "--to", to], _) => export(id, Path::new(to)).await,
        (["allocate", "--file", file, "--expect", _], Some(n)) => {
            allocate(Path::new(file), n).await
        }
        (["allocation", "--out", out], _) => allocation(Path::new(out)).await,
        (["updates"], _) => updates(None).await,
        (["updates", "--prefix", prefix], _) => match check_id("prefix", prefix) {
            Ok(()) => updates(Some(prefix)).await,
            Err(e) => Ok(refuse_usage(&format!("--prefix: {e}"))),
        },
        (other, _) => Ok(refuse_usage(&usage_fault(other))),
    }
}

/// Prints `message` and ends the failed `command`: `request` at `NO_OUTCOME`, since no outcome of
/// its run stands where it fails, and every other command at 1.
fn failed(command: &str, message: &str) -> ExitCode {
    say(io::stderr(), &format!("factory-runtime: {message}"));
    ExitCode::from(if command == "request" { NO_OUTCOME } else { 1 })
}

/// Writes `line` and a newline to `out`. A line that cannot be written, as to a full device, is
/// lost and changes no status: the command ends at the status its work gave.
fn say(mut out: impl Write, line: &str) {
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

/// Prints the usage and then, last, where the caller's eye lands, the line that names `fault`.
fn refuse_usage(fault: &str) -> ExitCode {
    say(io::stderr(), &format!("{USAGE}\nfactory-runtime: {fault}"));
    ExitCode::from(2)
}

/// What was wrong with arguments that are none of the usage's forms.
fn usage_fault(args: &[&str]) -> String {
    match args {
        [] => "no command was given".to_owned(),
        ["--help" | "-h" | "help", ..] => "the call for help takes no argument".to_owned(),
        ["worker", ..] => "worker takes --apply <command> --verify <command> [--holders \
                           <file>], with each command quoted as one argument"
            .to_owned(),
        ["request", ..] => "request takes one argument, the request file".to_owned(),
        ["answer", ..] => "answer takes --request <id> --as <name> [--authority <n>]".to_owned(),
        ["transfer", ..] => "transfer takes --request <id> --to <name> --expect <n>".to_owned(),
        ["record", ..] => "record takes --request <id> --out <file>".to_owned(),
        ["export", ..] => "export takes --request <id> --to <dir>".to_owned(),
        ["next", ..] => "next takes --from <dir> [--at <time>]".to_owned(),
        ["allocate", ..] => "allocate takes --file <f> --expect <n>".to_owned(),
        ["allocation", ..] => "allocation takes --out <file>".to_owned(),
        ["updates", ..] => "updates takes [--prefix <text>]".to_owned(),
        [other, ..] => format!(
            "`{}` is none of the commands worker, request, answer, transfer, record, export, \
             next, allocate, allocation and updates",
            other.escape_debug()
        ),
    }
}

/// Registers the workflow and its activities on the task queue and runs until SIGTERM, SIGINT or
/// SIGHUP reaches that signal's handler, then polls for no new task, though a standing poll
/// can hand it one, waits for the activities it runs, reports them, which the engine refuses
/// past an attempt's timeout, and ends at status 0 where that drain completes. The three handlers
/// are installed one by one behind the connection, and each signal keeps its inherited disposition
/// until its own stands. The runner sends SIGKILL to a command's group where the command's limit
/// ends, and a command whose wait stays open keeps the drain open; an attempt
/// has its allowance, and the syncs behind a command have no bound of their own. It reads the
/// holders file at `holders` once,
/// ahead of its connection, and ends above status 0 where the file cannot be read by its rules.
/// It says on its standard error that it serves, ahead of its first poll, and that it stops, at
/// the signal.
async fn worker(apply: &str, verify: &str, holders: Option<&Path>) -> Result<ExitCode, String> {
    let apply = words("--apply", apply)?;
    let verify = words("--verify", verify)?;
    let holders = match holders {
        Some(file) => Holders::read(file).map_err(|e| located(file, e))?,
        None => Holders::default(),
    };
    let (target, client) = connect().await?;
    let mut terminate = stop_signal(SignalKind::terminate())?;
    let mut interrupt = stop_signal(SignalKind::interrupt())?;
    let mut hangup = stop_signal(SignalKind::hangup())?;
    // A handler in place of an inherited ignore of SIGCHLD, under which the kernel would reap
    // each command's leader ahead of the runner's wait; it stays for the process's life.
    let _ = signal(SignalKind::child()).map_err(|e| format!("no handler of SIGCHLD: {e}"))?;
    let (stopping, stopped) = std::sync::mpsc::channel();
    let stop = async move {
        tokio::select! {
            _ = terminate.recv() => {}
            _ = interrupt.recv() => {}
            _ = hangup.recv() => {}
        }
        let _ = stopping.send(());
    };
    // The stop's line is written apart, so that a stream that takes no byte holds back no stop.
    let (said, written) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let Ok(()) = stopped.recv() else { return };
        // The wait for a running command can last its attempt's limit.
        say(
            io::stderr(),
            &format!(
                "factory-runtime: the worker stops: it takes no new task and waits for the \
                 commands it runs, each of which it stops at its {} seconds",
                ACTIVITY_TIMEOUT.as_secs()
            ),
        );
        let _ = said.send(());
    });
    let runtime = Runtime::from_current_tokio(Default::default())
        .map_err(|e| format!("no worker runtime: {e}"))?;
    let options = WorkerOptions::new(TASK_QUEUE)
        .register_workflow::<DashboardUpdate>()
        .map_err(|e| format!("the workflow did not register: {e}"))?
        .register_workflow::<Allocation>()
        .map_err(|e| format!("the allocation did not register: {e}"))?
        .register_activities(Activities::new(apply, verify, holders))
        // An activity heartbeats each interval, and the worker sends each heartbeat in that time.
        .max_heartbeat_throttle_interval(HEARTBEAT_INTERVAL)
        // A named build id: without one the SDK checksums the whole executable at each start.
        .deployment_options(WorkerDeploymentOptions::from_build_id(
            env!("CARGO_PKG_VERSION").to_owned(),
        ))
        // No run is kept between tasks (issue #122). A query's pass over a kept run hands the
        // workflow's code events ahead of their task, at the earlier task's time; with no kept
        // run that pass is thrown away and each task replays its history at the tasks' own times.
        .max_cached_workflows(0_usize)
        .build();
    let worker = Worker::new(&runtime, client, options).map_err(|e| format!("no worker: {e}"))?;
    // The start's line, like the stop's, is written apart; the first poll waits up to a second.
    let line = format!(
        "factory-runtime: the worker serves the namespace {} of the server at {}; SIGTERM, \
         SIGINT or SIGHUP stops it",
        target.namespace, target.address
    );
    let (served, serving) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || (say(io::stderr(), &line), drop(served)));
    let _ = serving.recv_timeout(Duration::from_secs(1));
    worker
        .run_until(stop)
        .await
        .map_err(|e| format!("the worker stopped: {e}"))?;
    // The end waits a second at most for the stop's line, and leaves a line it cannot write.
    let _ = written.recv_timeout(Duration::from_secs(1));
    Ok(ExitCode::SUCCESS)
}

/// Takes the signal `kind` from the disposition the worker was started with: the default, which
/// ends the process at once, or an ignore, as `nohup` leaves it for SIGHUP.
fn stop_signal(kind: SignalKind) -> Result<Signal, String> {
    signal(kind).map_err(|e| format!("no handler of a stop signal: {e}"))
}

/// `request` reads the file once and holds its paths to the runtime's directories, and then looks
/// in this order: at the result's path, at the hold of that path, at the runs of its id beside the
/// result, and at an instruction of its id under `assignments/` there. Where an entry stands at
/// the result's path, the hold of its own id stands on that path, the runs of its id stand, or an
/// instruction of its id stands, it starts nothing, ends at `NO_OUTCOME` and says so, ahead of any
/// connection, and adds, where the server holds the update of its id, what the files do not tell:
/// that it is open, or how it ended where no result of its own stands. Where nothing stands at the
/// result's path and an entry that reads as no hold stands on it, it starts nothing, ends at
/// `NO_OUTCOME` and says why by [`no_hold`], with no connection; where the hold of another id
/// stands on it, it does the same by [`held_elsewhere`], with the server's word on the holder's
/// update. The connection and its look behind a refusal end inside one wait of `REPLY_MARGIN`.
/// Where the namespace holds an update of its id, it starts nothing and says whether that update
/// is open or has ended. Else it starts the update by [`workflow::start`] with the file's path and
/// text, says so on its standard error once the server took the start, and waits for its end, no
/// longer than the request's deadline and `REPLY_MARGIN`; the wait holds nothing durable, and the
/// update goes on behind the command's end. [`report`] says how the update stands. An update goes
/// on where its `request` ends ahead of the reply, so no refusal of a second `request` tells the
/// caller to take a new `id` while the first update may be open.
async fn request(file: &Path) -> Result<ExitCode, String> {
    let request = Request::read(file)
        .and_then(|request| request.check_paths().map(|()| request))
        .map_err(|e| located(file, e))?;
    let (id, path) = (request.id(), request.result());
    let standing = match path.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Ok(entry) => Some(standing(path, entry.is_file(), file, id)),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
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
    let hold = request.hold();
    let refusal = match standing {
        Some(refused) => Some(Refusal::Files(refused)),
        None => match Hold::read(&hold) {
            Hold::Free => None,
            Hold::Of(holder) if holder == id => Some(Refusal::Files(format!(
                "{}: the hold of this id stands on the result's path, so this request starts \
                 nothing",
                hold.display()
            ))),
            Hold::Of(holder) => Some(Refusal::Held(holder)),
            Hold::Unread => return Err(no_hold(&request)),
        },
    };
    let refusal = match refusal {
        Some(refusal) => Some(refusal),
        // Absence alone lets the start go on, as at the result's path.
        None => match runs.symlink_metadata() {
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            // Made from the files ahead of the connection, so it states no more than they show.
            Ok(_) => Some(Refusal::Files(format!(
                "{}: the runs of this id stand beside the result: an update of this id ran or \
                 runs from this directory, open or ended, and an id serves one update; where it \
                 is open, {}",
                runs.display(),
                stands(path)
            ))),
            // A lookup that fails refuses ahead of any connection, as one of the result's path does.
            Err(e) => return Err(format!("{}: {e}", runs.display())),
        },
    };
    let refusal = refusal.or_else(|| {
        let laid = request.standing_instruction()?;
        Some(Refusal::Files(format!(
            "{}: an instruction of this id stands beside the result, so this request starts \
             nothing",
            laid.display()
        )))
    });
    if let Some(refusal) = refusal {
        // The connection and the look behind it end inside one wait, so a server that stalls
        // holds no refusal: behind the wait the refusal has no word of the update.
        let look = async {
            let client = connect().await.ok()?.1;
            Some(match &refusal {
                Refusal::Files(refused) => later(refused.clone(), heard(&client, &request).await),
                Refusal::Held(holder) => {
                    held_elsewhere(&request, holder, of_holder(&client, holder).await)
                }
            })
        };
        let said = tokio::time::timeout(REPLY_MARGIN, look)
            .await
            .ok()
            .flatten();
        return Err(said.unwrap_or_else(|| match refusal {
            Refusal::Files(refused) => later(refused, None),
            Refusal::Held(holder) => held_elsewhere(&request, &holder, None),
        }));
    }
    let (target, client) = connect().await?;
    let wait = Duration::from_secs(request.deadline_seconds()) + REPLY_MARGIN;
    // The wait counts from the start of the update, as the request's deadline does.
    let limit = tokio::time::Instant::now() + wait;
    let start = workflow::start(&client, request.clone());
    let handle = match tokio::time::timeout_at(limit, start).await {
        Ok(Ok(handle)) => handle,
        Ok(Err(WorkflowStartError::AlreadyStarted { .. })) => {
            return Err(seen(&client, &target, &request).await)
        }
        Ok(Err(e)) => return Err(unstarted(id, Some(e))),
        Err(_) => return Err(unstarted(id, None)),
    };
    let laid = match request.pair() {
        Some(pair) => format!(
            "it stands at {}",
            request.instruction(&pair.owner).display()
        ),
        None => format!(
            "it stands under {}, in the directory of the owner that a worker resolves for the \
             request's address",
            request.assignments().display()
        ),
    };
    say(
        io::stderr(),
        &format!(
            "factory-runtime: request {id} started; it waits for its reply from a worker of the \
             namespace {}, and where the owner's instruction is laid, {laid}",
            target.namespace,
        ),
    );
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
/// the status, 0 where it reads `completed` and 1 where it reads `failed`, behind which it names
/// on its standard error where the failed stage's files stand; with no such result it says what
/// stands there as its error, which ends it at `NO_OUTCOME`. Where the wait saw no end by its
/// limit, or the server gave no answer to the wait, it ends at `NO_OUTCOME`, says where the
/// result stands or will stand, and starts nothing again.
fn report(
    request: &Request,
    end: Option<Result<(), WorkflowGetResultError>>,
    wait: Duration,
) -> Result<ExitCode, String> {
    let id = request.id();
    match end {
        None => {
            let seconds = wait.as_secs();
            let stands = standing_of(request).open(request);
            say(
                io::stdout(),
                &format!(
                    "request {id}: started, and it may still be running: its end was not seen \
                     inside its wait of {seconds} seconds; {stands}"
                ),
            );
            Ok(ExitCode::from(NO_OUTCOME))
        }
        Some(Err(e)) if !e.is_workflow_outcome() => {
            say(
                io::stdout(),
                &format!(
                    "request {id}: started, and it may still be running: the wait for its end got \
                     no word of it from the server; `factory-runtime record --request {id} --out \
                     <file>` shows how it stands, and {}",
                    standing_of(request).open(request)
                ),
            );
            Ok(ExitCode::from(NO_OUTCOME))
        }
        Some(ended) => {
            let standing = standing_of(request);
            let line = format!("request {id}: {}", standing.ended(request));
            let (code, failed) = match standing {
                Standing::Own(result) => match result.outcome {
                    Outcome::Completed => (ExitCode::SUCCESS, None),
                    Outcome::Failed(stage) => (ExitCode::FAILURE, Some(stage)),
                },
                _ => {
                    // The innermost cause of a failure is the runtime's own word on it.
                    if let Err(WorkflowGetResultError::Failed(failed)) = ended {
                        let cause = std::iter::successors(Some(&*failed), |f| f.cause()).last();
                        return Err(format!("{line}; {}", cause.unwrap_or(&failed)));
                    }
                    return Err(line);
                }
            };
            say(io::stdout(), &line);
            if let Some(stage) = failed {
                say(
                    io::stderr(),
                    &format!("factory-runtime: {}", reasons(request, stage)),
                );
            }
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

/// What stands at the result's path of `request`, read by [`UpdateResult::read`], whose bound is
/// [`RESULT_BYTES`]: a regular file past it reads as no result.
fn standing_of(request: &Request) -> Standing {
    let path = request.result();
    let length = match path.symlink_metadata() {
        Ok(entry) if entry.is_file() => entry.len(),
        Ok(_) => return Standing::Entry("is not a regular file".to_owned()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Standing::Nothing(match Hold::read(&request.hold()) {
                Hold::Of(holder) if holder != request.id() => Some(holder),
                _ => None,
            })
        }
        Err(e) => return Standing::Entry(format!("cannot be read: {e}")),
    };
    match UpdateResult::read(path) {
        Ok(result) if result.id == request.id() => Standing::Own(result),
        Ok(result) => Standing::Other(result.id),
        Err(FormatError::Io { source, .. }) => Standing::Entry(format!("cannot be read: {source}")),
        Err(_) if length > RESULT_BYTES as u64 => Standing::Entry(format!(
            "reads as no result: it holds more than {RESULT_BYTES} bytes"
        )),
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

/// What the server's word on the update of the request's id adds to a refusal that the files
/// made: that it is open, with where its result stands or will stand, or how it ended where no
/// result of its own stands, which the refusal's line tells already where one does.
/// `heard` returns `None` where `describe` fails, times out after `REPLY_MARGIN` or tells neither.
async fn heard(client: &Client, request: &Request) -> Option<String> {
    let handle = client.get_workflow_handle::<DashboardUpdate>(request.id());
    let described = handle.describe(WorkflowDescribeOptions::default());
    let described = tokio::time::timeout(REPLY_MARGIN, described)
        .await
        .ok()?
        .ok()?;
    let standing = standing_of(request);
    match (open(described.raw())?, &standing) {
        (true, _) => Some(format!(
            "the update of this id is open, and {}",
            standing.open(request)
        )),
        (false, Standing::Own(_)) => None,
        (false, _) => Some(format!("the update of this id {}", standing.ended(request))),
    }
}

/// Why `request` starts nothing ahead of its start, by the files: a refusal's line, to which the
/// server's word on the update of its id adds, or the hold of another request, of that id, on its
/// result's path.
enum Refusal {
    Files(String),
    Held(String),
}

/// The server's word on the update of a hold's holder.
enum Holder {
    /// It runs or is paused.
    Open,
    /// It closed.
    Ended,
    /// The server does not know the id.
    Unknown,
}

/// What the server, in this namespace, says of the update of `holder`; `None` where the question
/// fails other than on an id the server does not know, or the status is one this build does not
/// name. The caller's one wait bounds it.
async fn of_holder(client: &Client, holder: &str) -> Option<Holder> {
    let handle = client.get_workflow_handle::<DashboardUpdate>(holder);
    match handle.describe(WorkflowDescribeOptions::default()).await {
        Ok(described) => match open(described.raw())? {
            true => Some(Holder::Open),
            false => Some(Holder::Ended),
        },
        Err(WorkflowInteractionError::NotFound(_)) => Some(Holder::Unknown),
        Err(_) => None,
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

/// The refusal of a request whose result's path holds the hold of another request, `holder`, by
/// the server's `word` on the holder's update: that the holder holds the path while its update is
/// open, or paused; that its update ended, with the file to remove once no update writes at the
/// path; that the server does not know the id, with the same step; or, with no word (no
/// connection or no answer inside the one wait, or a status this build does not name), that the
/// server gave no word of the holder's update.
fn held_elsewhere(request: &Request, holder: &str, word: Option<Holder>) -> String {
    let (id, file, path) = (request.id(), request.hold(), request.result());
    let (file, path) = (file.display(), path.display());
    let free = format!("remove {file} once no update writes at {path}");
    let said = match word {
        Some(Holder::Open) => {
            format!("request {holder} holds the result's path {path}, and its update is open")
        }
        Some(Holder::Ended) => {
            format!("request {holder} holds the result's path {path}, and its update ended: {free}")
        }
        Some(Holder::Unknown) => format!(
            "{file} holds the path for request {holder}, which the server does not know: {free}"
        ),
        None => format!(
            "request {holder} holds the result's path {path}, and the server gave no word of its \
             update"
        ),
    };
    format!("request {id}: {said}, so this request starts nothing")
}

/// The refusal of a later request of a file, `refused`, with what the server's word on the
/// update of its id adds, where it adds anything.
fn later(refused: String, held: Option<String>) -> String {
    match held {
        Some(held) => format!("{refused}; {held}"),
        None => refused,
    }
}

/// `standing` formats the refusal for an occupied result path. The caller sets `readable` for a
/// regular file; when it reads by [`UpdateResult::read`], inside the bound of a result's text,
/// as the result of the request's own id, the refusal says how that update ended.
fn standing(path: &Path, readable: bool, file: &Path, id: &str) -> String {
    let earlier = readable
        .then(|| UpdateResult::read(path).ok())
        .flatten()
        .filter(|result| result.id == id);
    match earlier {
        Some(result) => {
            let ended = match result.outcome {
                Outcome::Completed => "completed".to_owned(),
                Outcome::Failed(stage) => format!("failed at {}", stage.name()),
            };
            format!(
                "{}: a file stands at the result's path: the result of request {id}, which \
                 {ended}",
                path.display()
            )
        }
        None => format!(
            "{}: a file stands at the result's path, and the runtime replaces no result: move \
             it away, or name another `result` in {}",
            path.display(),
            file.display()
        ),
    }
}

/// The refusal of a request whose id the namespace has seen. The server refuses the start alike
/// for an open update and an ended one, so one question asks which, inside `REPLY_MARGIN`;
/// where it gets no answer in that time, the refusal says open or ended.
async fn seen(client: &Client, target: &Target, request: &Request) -> String {
    let id = request.id();
    let handle = client.get_workflow_handle::<DashboardUpdate>(id);
    let described = handle.describe(WorkflowDescribeOptions::default());
    let described = tokio::time::timeout(REPLY_MARGIN, described).await;
    let described = described.ok().and_then(Result::ok);
    let reply = described.as_ref().map(|described| described.raw());
    refused(&target.namespace, id, request.result(), reply)
}

/// The line of that refusal for the server's `reply` to the question, and for none: open,
/// ended, or open or ended where the reply tells neither. `result` is the path the file names.
fn refused(
    namespace: &str,
    id: &str,
    result: &Path,
    reply: Option<&DescribeWorkflowExecutionResponse>,
) -> String {
    let refused = format!("request {id} did not start: the namespace {namespace} holds");
    let stands = stands(result);
    match reply.and_then(open) {
        Some(true) => {
            format!("{refused} an open update of this id, and an id serves one update; {stands}")
        }
        Some(false) => format!(
            "{refused} an update of this id that has ended, and an id serves one update; where \
             it wrote a result, that result stands at the `result` of the file it was started \
             from"
        ),
        None => format!(
            "{refused} an update of this id, open or ended, and an id serves one update; where \
             it is open, {stands}"
        ),
    }
}

/// Whether the update that the server's `reply` describes is open. A reply is input from outside
/// the process: one that holds no execution info, or a status that tells neither, reads as
/// `None`, and the library's own reading of the status panics on the first.
fn open(reply: &DescribeWorkflowExecutionResponse) -> Option<bool> {
    use WorkflowExecutionStatus as Status;
    match Status::from(reply.workflow_execution_info.as_ref()?.status()) {
        Status::Running | Status::Paused => Some(true),
        Status::Completed
        | Status::Failed
        | Status::Canceled
        | Status::Terminated
        | Status::TimedOut
        | Status::ContinuedAsNew => Some(false),
        _ => None,
    }
}

/// Where the result of an open update will stand. The command knows the id, and of the path
/// that the update's own request named only what this file reads now: `result`.
fn stands(result: &Path) -> String {
    format!(
        "its result will stand at the result's path that its own request named, which is {} \
         where that update was started from this file and the file has not changed since",
        result.display()
    )
}

/// Where the files of an update that failed at `stage` stand, since the result names the stage
/// alone. A failed assignment can leave no instruction, and a failed application or
/// verification no evidence.
fn reasons(request: &Request, stage: Stage) -> String {
    let wrote = |stages: &str| {
        format!(
            "the files that the runs of {stages} wrote, their instructions, their output and any \
             evidence, stand under {}",
            request.runs().display()
        )
    };
    match stage {
        Stage::Assignment => {
            let cause = match request.pair() {
                Some(pair) => format!(
                    "no answer in the name of {} or of {} counted inside the request's deadlines",
                    pair.owner, pair.successor
                ),
                None => "no answer of a holder that a worker resolved for the request's address \
                          counted inside the request's deadlines, no holder was resolved for it"
                    .to_owned(),
            };
            format!(
                "{cause}, or an instruction was not laid; an instruction that was laid stands \
                 under {}",
                request.assignments().display()
            )
        }
        Stage::Application => wrote("the applier"),
        Stage::Verification => wrote("the applier and of the verifier"),
    }
}

/// Sends one answer in the name `name`, naming the authority version `authority` where given, to
/// the update of the request `id`. The server's taking it completes nothing: the record judges
/// it, the result's `answered_by` names whose answer counted, and the line this prints on its
/// standard output says so.
async fn answer(id: &str, name: &str, authority: Option<u64>) -> Result<ExitCode, String> {
    check_id("id", id).map_err(|e| format!("--request: {e}"))?;
    let (target, client) = connect().await?;
    workflow::answer(&client, id, name.to_owned(), authority)
        .await
        .map_err(|e| match e {
            WorkflowInteractionError::NotFound(_) => format!(
                "no answer was delivered to request {id}: the namespace {} holds no open update \
                 of this id; it has not started there, or it has ended",
                target.namespace
            ),
            e => format!("no answer was delivered to request {id}: {e}"),
        })?;
    let first = "the first version that it held";
    let at = authority.map_or(first.into(), |n| format!("version {n}"));
    say(
        io::stdout(),
        &format!(
            "request {id}: the server took the answer of {name}; it counts where {name} is the \
             duty's present holder at {at} and its assignment is open when a worker's task \
             reads it, and the result's answered_by names whose answer counted"
        ),
    );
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
    check_id("id", id).map_err(|e| format!("--request: {e}"))?;
    let target = Target::from_env().map_err(|e| e.to_string())?;
    let input = Transfer {
        to: to.to_owned(),
        expect,
    };
    let options = WorkflowExecuteUpdateOptions::builder()
        .update_id(format!("transfer-{expect}-{to}"))
        .build();
    let unknown = |why: String| {
        say(
            io::stderr(),
            &format!(
                "factory-runtime: request {id}: {why}; the same command again or record settles it"
            ),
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
            say(
                io::stdout(),
                &format!("request {id}: version {version}, held by {holder}"),
            );
            return Ok(ExitCode::SUCCESS);
        }
        Ok(Ok(Transferred::Refused { reason })) => reason,
        Ok(Err(e)) => match refusal(e) {
            Ok(reason) => reason,
            Err(e) => return unknown(format!("the transfer has no outcome: {e}")),
        },
        Err(_) => return unknown(format!("no outcome in {TRANSFER_TIMEOUT:?}")),
    };
    say(
        io::stderr(),
        &format!("factory-runtime: request {id}: {reason}"),
    );
    Ok(ExitCode::FAILURE)
}

/// The server's refusal of a transfer, its control characters escaped; another error stays.
fn refusal(e: WorkflowUpdateError) -> Result<String, WorkflowUpdateError> {
    let message = match &e {
        WorkflowUpdateError::Failed(failure) => &failure.message,
        WorkflowUpdateError::NotFound(s) => s.message(),
        WorkflowUpdateError::Rpc(s) if s.code() == Code::InvalidArgument => s.message(),
        _ => return Err(e),
    };
    Ok(message.escape_debug().to_string())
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
/// So it does where `Request::in_trees` places `out` in the runtime's trees, or cannot tell.
async fn record(id: &str, out: &Path) -> Result<ExitCode, String> {
    check_id("id", id).map_err(|e| format!("--request: {e}"))?;
    let name = out.file_name().ok_or("the --out path names no file")?;
    let (_, client) = connect().await?;
    let text = record_text(&client, id).await?;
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
    let inside = request.in_trees(out).map_err(|e| {
        format!(
            "{}: not compared with the directories the runtime writes beside the result of \
             request {id}: {e}; no record was written",
            out.display()
        )
    })?;
    if inside {
        return Err(format!(
            "{}: --out lies in a directory the runtime writes beside the result of request \
             {id}; no record was written; choose a separate output file",
            out.display()
        ));
    }
    if factory_runtime::update::staging_name(out) {
        let reserved = "a name the runtime reserves for its staging files; no record was written; \
                        choose a separate output file";
        return Err(format!("{}: {reserved}", out.display()));
    }
    replace(out, name, request.result(), &text).map(|()| ExitCode::SUCCESS)
}

/// Sends the limits' file `file` as a change of the namespace's allocation that expects the
/// version `expect`, then reads the record once by the read-out's query, all inside
/// `ALLOCATION_TIMEOUT`, and ends as [`judged`] says. It reads the file by the limits' reader
/// ahead of any call and ends at status 1 with the reader's words where the reader refuses it,
/// and at 1 where the server's variables do not name a server; a failed connection is no outcome.
async fn allocate(file: &Path, expect: u64) -> Result<ExitCode, String> {
    let (path, text) = read_text(file).map_err(|e| located(file, e))?;
    let limits = Limits::parse(&path, &text).map_err(|e| located(file, e))?;
    let target = Target::from_env().map_err(|e| e.to_string())?;
    let change = Change { path, text, expect };
    let read = async {
        let client = match target.connect().await {
            Err(Connect(..)) => return Ok::<_, String>(None),
            connected => connected.map_err(|e| e.to_string())?,
        };
        let Some(()) = workflow::send_change(&client, &change).await else {
            return Ok(None);
        };
        Ok(Some(workflow::read_allocation(&client).await))
    };
    let read = tokio::time::timeout(ALLOCATION_TIMEOUT, read).await;
    match judged(read.unwrap_or(Ok(None))?, &limits, expect) {
        Ok(version) => {
            say(io::stdout(), &format!("allocation: version {version}"));
            Ok(ExitCode::SUCCESS)
        }
        Err(Some(refused)) => Err(refused),
        Err(None) => {
            say(
                io::stderr(),
                &format!(
                    "factory-runtime: no outcome in {ALLOCATION_TIMEOUT:?}; \
                     the same command again or allocation settles it"
                ),
            );
            Ok(ExitCode::from(3))
        }
    }
}

/// How a change that expects the version `expect` of the limits `limits` ends, by what the read
/// behind it found, none where no value came: with the version it set where the record stands at
/// `expect` + 1 with those limits, whichever caller set them, so the same command again returns
/// it; with no outcome, `Err(None)`, where it still stands at `expect` or no value was read; and
/// else refused, with the line that says where the allocation stands, no allocation read as
/// version 0, or that it has ended.
fn judged(
    read: Option<workflow::Standing>,
    limits: &Limits,
    expect: u64,
) -> Result<u64, Option<String>> {
    let version = match read {
        Some(workflow::Standing::Read(text)) => match read_back(&text, limits) {
            Some((version, true)) if Some(version) == expect.checked_add(1) => return Ok(version),
            stood => stood.map(|(version, _)| version),
        },
        Some(workflow::Standing::Absent) => Some(0),
        Some(workflow::Standing::Ended) => return Err(Some(ENDED.to_owned())),
        Some(workflow::Standing::Unknown) | None => None,
    };
    match version {
        Some(version) if version != expect => Err(Some(format!(
            "expected version {expect}, the allocation stands at version {version}"
        ))),
        _ => Err(None),
    }
}

/// Writes the read-out of the namespace's allocation at `out`, as `record` writes a duty's, and
/// ends at 0 once the file stands; the read-out names no request file, so a new file is its
/// owner's alone. Where no allocation stands, where it has ended, where the engine gives no
/// read-out and where no worker answers within `ALLOCATION_TIMEOUT`, it ends at status 1 with one
/// line of its own and writes nothing. It connects without [`hold_namespace`], as `allocate` does,
/// so no line names the namespace: one that the server does not hold has no allocation.
async fn allocation(out: &Path) -> Result<ExitCode, String> {
    let name = out.file_name().ok_or("the --out path names no file")?;
    let target = Target::from_env().map_err(|e| e.to_string())?;
    let client = target.connect().await.map_err(|e| e.to_string())?;
    let read = tokio::time::timeout(ALLOCATION_TIMEOUT, workflow::read_allocation(&client));
    match read.await {
        Ok(workflow::Standing::Read(text)) => {
            replace(out, name, Path::new(""), &text).map(|()| ExitCode::SUCCESS)
        }
        Ok(workflow::Standing::Absent) => Err("no allocation stands".to_owned()),
        Ok(workflow::Standing::Ended) => Err(ENDED.to_owned()),
        Ok(workflow::Standing::Unknown) => {
            Err("the engine gave no read-out of the allocation".to_owned())
        }
        Err(_) => Err(format!(
            "no worker gave the allocation in {ALLOCATION_TIMEOUT:?}"
        )),
    }
}

/// The record of the request `id` as one query of its workflow returns it, inside
/// `RECORD_TIMEOUT`; `record` and `export` take it by this function alone.
async fn record_text(client: &Client, id: &str) -> Result<String, String> {
    let handle = client.get_workflow_handle::<DashboardUpdate>(id);
    let query = handle.query(DashboardUpdate::record, (), WorkflowQueryOptions::default());
    tokio::time::timeout(RECORD_TIMEOUT, query)
        .await
        .map_err(|_| format!("no worker gave the record of request {id} in {RECORD_TIMEOUT:?}"))?
        .map_err(|e| match &e {
            // A failed query reaches the client as an invalid argument with the handler's
            // message; the server's own refusal of a query's arguments is printed bare as well.
            WorkflowQueryError::Rpc(failed) if failed.code() == Code::InvalidArgument => {
                format!("no record of request {id}: {}", failed.message())
            }
            _ => format!("no record of request {id}: {e}"),
        })
}

/// Writes the checkpoint of the request `id` at `to` by [`checkpoint::export`], which takes the
/// record twice by [`record_text`] on one connection, made at the first read, so that a `to`
/// that stands is refused ahead of any call of the server. It ends at status 0 with one line that
/// names `to`, and above it with one line, where nothing new stands at `to` unless the line says
/// that the set stands there. Every path of the export is derived from `to` resolved once, first.
async fn export(id: &str, to: &Path) -> Result<ExitCode, String> {
    let resolved = checkpoint::resolved(to)?;
    let staging = checkpoint::staging(&resolved)?;
    let mut client = None;
    let read = async || {
        if client.is_none() {
            client = Some(connect().await?.1);
        }
        record_text(client.as_ref().expect("a connection"), id).await
    };
    checkpoint::export(&resolved, &staging, read, |_| false).await?;
    let line = shown(&format!("request {id}: checkpoint {}", to.display()));
    announce(std::io::stdout().lock(), &line, &resolved)?;
    Ok(ExitCode::SUCCESS)
}

/// Writes `line` and flushes it; where either fails, the error says that the set stands at `to`.
fn announce(mut out: impl Write, line: &str, to: &Path) -> Result<(), String> {
    let failed = "the set stands whole, and its line could not be written";
    let written = writeln!(out, "{line}").and_then(|()| out.flush());
    written.map_err(|e| shown(&format!("{}: {failed}: {e}", to.display())))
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
/// nothing stands there, it is created at the file mode that [`modes`] gives for the request file
/// and the text that the record `text` names, which is 600 less the umask's bits for a text that
/// names none, as an allocation's read-out. An entry that is no regular file, such as a
/// directory or a socket, is refused. No staging name is the final name of `result`, and an
/// empty `result` names none.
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
    // Where nothing stands at `out`: the request file's path and text as the record carries them.
    let record = serde_json::from_str::<serde_json::Value>(text).unwrap_or_default();
    let request = Path::new(record["request"]["path"].as_str().unwrap_or_default());
    let said = record["request"]["text"].as_str();
    let (staged, mut file) = (0..)
        .find_map(|n: u64| {
            let mut staged = name.to_owned();
            staged.push(format!(".{}-{n}.tmp", std::process::id()));
            (Some(staged.as_os_str()) != result.file_name()).then_some(())?;
            let staged = out.with_file_name(staged);
            let mut options = File::options();
            options.write(true).create_new(true);
            options.mode(
                kept.as_ref()
                    .map_or_else(|| modes(request, said).0, |_| 0o600),
            );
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
        .map_or(Ok(()), |kept| carry(&file, &kept, out).map(drop))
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

/// Prints the next safe action of the checkpoint at `dir` at the moment `at`, the present moment
/// where none is given, read behind the check of the set. It reads the directory alone: it calls
/// no connection, starts nothing and changes no file.
fn next(dir: &Path, at: Option<&str>) -> Result<ExitCode, String> {
    let parsed = |text: &str| {
        parse_rfc3339(text).ok_or_else(|| {
            format!("--at: expected a time of the form {MOMENT_FORM}, found {text:?}")
        })
    };
    let at = at.map(parsed).transpose()?;
    let lines = checkpoint::next(dir, at, SystemTime::now)?;
    let mut out = io::stdout().lock();
    let written = out.write_all(lines.as_bytes()).and_then(|()| out.flush());
    written.map_err(|e| format!("the lines could not be written: {e}"))?;
    Ok(ExitCode::SUCCESS)
}

/// Prints how each open update of the namespace stands, by [`open_updates`], for the ids that
/// begin with `prefix` where one is given. It ends at 0 behind the last line; at 1 where the
/// connection or a call of the read fails; and at 3 where a call got no answer inside its bound or
/// the engine refused it for its rate, with the lines written ahead of it left as they stand and
/// no last line.
async fn updates(prefix: Option<&str>) -> Result<ExitCode, String> {
    let (target, client) = connect().await?;
    let Err(status) = open_updates(&client, &target.namespace, prefix).await else {
        return Ok(ExitCode::SUCCESS);
    };
    let why = told(&status);
    if !matches!(
        status.code(),
        Code::DeadlineExceeded | Code::ResourceExhausted
    ) {
        return Err(format!("the read of the open updates failed: {why}"));
    }
    say(
        io::stderr(),
        &format!(
            "factory-runtime: the read of the open updates stopped ahead of its end: {why}; the \
             lines written are a part of them, and --prefix <text> reads fewer"
        ),
    );
    Ok(ExitCode::from(3))
}

/// Writes one line for each open update of `namespace`, in the order of the engine's list, and
/// behind them the last line, with the count of the lines, the latest poll of a worker for
/// workflow tasks and the moment of the read. It makes three kinds of call and no query: a page of
/// the list of open runs, one description of each listed run, `UPDATES_AT_ONCE` at once, and
/// one description of the task queue. An update that closed since its page is left out. The read
/// ends at the first line that standard output does not take, with no last line.
async fn open_updates(
    client: &Client,
    namespace: &str,
    prefix: Option<&str>,
) -> Result<(), tonic::Status> {
    let kind = DashboardUpdate::run.name();
    let begins = prefix.map_or_else(String::new, |prefix| {
        format!(" AND WorkflowId STARTS_WITH \"{prefix}\"")
    });
    // The statuses that `open` reads as open.
    let query = format!(
        "WorkflowType = \"{kind}\" AND ExecutionStatus IN (\"Running\", \"Paused\"){begins}"
    );
    let listed = listed(|next_page_token| {
        let page = ListWorkflowExecutionsRequest {
            namespace: namespace.to_owned(),
            query: query.clone(),
            next_page_token,
            ..Default::default()
        };
        let mut client = client.clone();
        answered(async move {
            let asked = tonic::Request::new(page);
            client.list_workflow_executions(asked).await
        })
    });
    let lines = listed.map(|run| async {
        let run = DescribeWorkflowExecutionRequest {
            namespace: namespace.to_owned(),
            execution: Some(run?),
        };
        let mut client = client.clone();
        let described = answered(async move {
            let asked = tonic::Request::new(run);
            client.describe_workflow_execution(asked).await
        });
        match described.await {
            Err(status) if status.code() == Code::NotFound => Ok(None),
            described => described.map(|reply| update_line(&reply)),
        }
    });
    let lines = lines.buffered(UPDATES_AT_ONCE);
    let Some(count) = written(io::stdout(), lines).await? else {
        return Ok(());
    };
    let queue = DescribeTaskQueueRequest {
        namespace: namespace.to_owned(),
        task_queue: Some(TaskQueue {
            name: TASK_QUEUE.to_owned(),
            ..Default::default()
        }),
        task_queue_type: TaskQueueType::Workflow.into(),
        ..Default::default()
    };
    let mut client = client.clone();
    let queue = answered(async move {
        let asked = tonic::Request::new(queue);
        client.describe_task_queue(asked).await
    });
    let queue = queue.await?;
    let polls = queue.pollers.iter().filter_map(|p| p.last_access_time);
    let last = serde_json::json!({
        "updates": count,
        "polled_at": polls.filter_map(moment).max(),
        "read_at": rfc3339(SystemTime::now()),
    });
    say(io::stdout(), &last.to_string());
    Ok(())
}

/// Writes each line of `lines` to `out` and counts them, or gives none at the first line that `out`
/// does not take, behind which it asks for no further line: a later line that `out` takes again
/// would tell a part of the lines as the whole.
async fn written(
    mut out: impl Write,
    lines: impl Stream<Item = Result<Option<serde_json::Value>, tonic::Status>>,
) -> Result<Option<u64>, tonic::Status> {
    let mut lines = pin!(lines);
    let mut count = 0;
    while let Some(line) = lines.next().await {
        let Some(line) = line? else { continue };
        if writeln!(out, "{line}").and_then(|()| out.flush()).is_err() {
            return Ok(None);
        }
        count += 1;
    }
    Ok(Some(count))
}

/// The runs of the engine's list in its order: those of the page that `page` gives for an empty
/// token, and then for the token that each page names, until one names none or fails.
fn listed<F>(
    page: impl Fn(Vec<u8>) -> F,
) -> impl Stream<Item = Result<WorkflowExecution, tonic::Status>>
where
    F: Future<Output = Result<ListWorkflowExecutionsResponse, tonic::Status>>,
{
    stream::try_unfold(Some(Vec::new()), move |token| {
        let asked = token.map(&page);
        async {
            let Some(asked) = asked else {
                return Ok::<_, tonic::Status>(None);
            };
            let page = asked.await?;
            let next = Some(page.next_page_token).filter(|token| !token.is_empty());
            let runs = page.executions.into_iter().filter_map(|run| run.execution);
            Ok(Some((stream::iter(runs.map(Ok::<_, tonic::Status>)), next)))
        }
    })
    .try_flatten()
}

/// The answer to one call of `updates`, or a status that says that none came inside
/// `UPDATES_TIMEOUT`. The call runs on a task of its own, so its bound counts the engine's time
/// alone, also while a reader of the lines, as a pager, holds the writer back.
async fn answered<T: Send + 'static>(
    call: impl Future<Output = Result<tonic::Response<T>, tonic::Status>> + Send + 'static,
) -> Result<T, tonic::Status> {
    let bounded = tokio::spawn(tokio::time::timeout(UPDATES_TIMEOUT, call));
    match bounded.await.expect("a call of the read") {
        Ok(answer) => answer.map(tonic::Response::into_inner),
        Err(_) => Err(tonic::Status::deadline_exceeded(format!(
            "a call got no answer in {UPDATES_TIMEOUT:?}"
        ))),
    }
}

/// The line of the update that the engine's `reply` describes, or none where it has closed: its
/// id, its acceptance, and what the engine holds for it that is not done, each by the runtime's
/// word and with none of the engine's names. The moment `at` of a task is its schedule; that of an
/// activity is the start of the attempt that a worker holds, or else the schedule of the next
/// attempt, which lies ahead while the engine waits between two.
fn update_line(reply: &DescribeWorkflowExecutionResponse) -> Option<serde_json::Value> {
    if open(reply) == Some(false) {
        return None;
    }
    let words = [
        (Activities::assign.name(), "lay"),
        (Activities::resolve.name(), "resolve"),
        (Activities::install.name(), "install"),
        (Activities::apply.name(), "apply"),
        (Activities::verify.name(), "verify"),
        (Activities::reply.name(), "reply"),
    ];
    let task = reply.pending_workflow_task.as_ref().map(|task| {
        serde_json::json!({
            "kind": "task",
            "at": task.scheduled_time.and_then(moment),
            "taken": task.state() == PendingWorkflowTaskState::Started,
        })
    });
    let activities = reply.pending_activities.iter().map(|activity| {
        use PendingActivityState::{CancelRequested, PauseRequested, Started};
        let kind = activity.activity_type.as_ref().map(|kind| &*kind.name);
        let word = words.iter().find(|(name, _)| Some(*name) == kind);
        let taken = matches!(activity.state(), Started | CancelRequested | PauseRequested);
        let at = if taken {
            activity.last_started_time
        } else {
            activity.scheduled_time
        };
        serde_json::json!({
            // Another build of the worker can run an activity that this one does not name.
            "kind": word.map_or("other", |(_, word)| word),
            "at": at.and_then(moment),
            "taken": taken,
            "attempt": activity.attempt,
            "last_failed": activity.last_failure.is_some(),
        })
    });
    let info = reply.workflow_execution_info.as_ref();
    let execution = info.and_then(|info| info.execution.as_ref());
    // A reset through the engine starts a new run, whose record keeps the first run's start.
    let first = reply.workflow_extended_info.as_ref();
    let first = first.and_then(|extended| extended.original_start_time);
    let accepted = first.or_else(|| info.and_then(|info| info.start_time));
    Some(serde_json::json!({
        "id": execution.map(|execution| &execution.workflow_id),
        "accepted_at": accepted.and_then(moment),
        "pending": task.into_iter().chain(activities).collect::<Vec<_>>(),
    }))
}

/// The engine's moment `at` as the record writes one.
fn moment(at: impl TryInto<SystemTime>) -> Option<String> {
    at.try_into().ok().map(rfc3339)
}

/// The message of a server's `status` with each control character escaped, since a server's
/// message is outside input, or the code's description where the message is empty.
fn told(status: &tonic::Status) -> String {
    match status.message() {
        "" => status.code().description().to_owned(),
        message => message.escape_debug().to_string(),
    }
}

/// Connects to the server that the environment names and asks it for the namespace, and
/// returns the target with the client, so that a message names the address and the namespace.
async fn connect() -> Result<(Target, Client), String> {
    let target = Target::from_env().map_err(|e| e.to_string())?;
    let client = target.connect().await.map_err(|e| e.to_string())?;
    hold_namespace(&target, &client).await?;
    Ok((target, client))
}

/// Asks the server once for the namespace, ahead of the command's own call, and refuses by its
/// name one the server does not hold: the runtime creates no namespace, the engine's worker
/// started in such a namespace was silent for 60 seconds and outlasted a SIGTERM by 20, and the
/// server's refusals of the other calls there name it in the engine's words. Its limits: a
/// frontend asked for a name ahead of its registration answers that it is not found for about a
/// second behind it, so a command started in that second is refused once; and a later failure
/// of the engine library's own validation of the namespace is not covered.
async fn hold_namespace(target: &Target, client: &Client) -> Result<(), String> {
    let asked = DescribeNamespaceRequest {
        namespace: target.namespace.clone(),
        ..Default::default()
    };
    let answered = client
        .clone()
        .describe_namespace(tonic::Request::new(asked))
        .await;
    held(target, answered.map(|_| ()))
}

/// What the server's answer to that question makes of the command: it goes on where the server
/// holds the namespace, and is refused by the namespace's name where the server holds none, and
/// with the server's answer behind any other failure.
fn held(target: &Target, answered: Result<(), tonic::Status>) -> Result<(), String> {
    let Err(status) = answered else {
        return Ok(());
    };
    if status.code() == tonic::Code::NotFound {
        return Err(format!(
            "the server at {} holds no namespace {}, and the runtime creates none: register the \
             namespace on the server, or name one it holds in TEMPORAL_NAMESPACE",
            target.address, target.namespace
        ));
    }
    Err(format!(
        "the server at {} did not confirm the namespace {}: {}",
        target.address,
        target.namespace,
        told(&status)
    ))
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
    use factory_runtime::checkpoint::access;
    use std::cell::Cell;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use temporalio_client::tonic;
    use temporalio_common::protos::temporal::api::common::v1::{ActivityType, WorkflowType};
    use temporalio_common::protos::temporal::api::failure::v1::Failure;
    use temporalio_common::protos::temporal::api::workflow::v1::{
        PendingActivityInfo, PendingWorkflowTaskInfo, WorkflowExecutionExtendedInfo,
        WorkflowExecutionInfo,
    };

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
        let open = |status: WorkflowExecutionStatus| open(&described(Some(status as i32)));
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

    /// The usage names the limit of a run that the worker holds it to. Rejects a usage left at
    /// its old figure where the limit changes.
    #[test]
    fn the_usage_names_the_limit_of_a_run() {
        let secs = ACTIVITY_TIMEOUT.as_secs();
        assert!(USAGE.contains(&format!("each run for up to {secs} seconds")));
        assert!(USAGE.contains(&format!("a run that reaches its {secs} seconds")));
    }

    /// A transfer that the server refuses names the server's message with its line break and
    /// escape escaped, on one line; another error is no outcome. Rejects the message printed as
    /// it came (the merge's read, finding 4).
    #[test]
    fn a_refused_transfer_names_the_servers_message_with_no_control_character() {
        let status = |code| tonic::Status::new(code, "busy\nfactory-runtime: \x1b[2J");
        for error in [
            WorkflowUpdateError::NotFound(status(Code::NotFound)),
            WorkflowUpdateError::Rpc(status(Code::InvalidArgument)),
        ] {
            let told = refusal(error).ok();
            assert_eq!(told.as_deref(), Some(r"busy\nfactory-runtime: \u{1b}[2J"));
        }
        assert!(refusal(WorkflowUpdateError::Rpc(status(Code::Unavailable))).is_err());
    }

    /// A describe reply with the server's own number `status` for its update, or with no
    /// execution info.
    fn described(status: Option<i32>) -> DescribeWorkflowExecutionResponse {
        DescribeWorkflowExecutionResponse {
            workflow_execution_info: status.map(|status| WorkflowExecutionInfo {
                status,
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    /// A describe reply that holds no execution info tells neither open nor ended, and one that
    /// holds a status tells it by the server's own numbers, each written here from the server's
    /// API: 1 running and 8 paused are open; 2 completed, 3 failed, 4 canceled, 5 terminated,
    /// 6 continued as new and 7 timed out are ended; 0, unspecified, and a number the API does
    /// not hold tell neither. Rejects the library's reading of the status, which panics on a
    /// reply with no execution info (panel finding C17), and a status read as the other state.
    #[test]
    fn a_describe_reply_with_no_execution_info_tells_neither_open_nor_ended() {
        assert_eq!(open(&described(None)), None);
        let told = [
            (0, None),
            (1, Some(true)),
            (2, Some(false)),
            (3, Some(false)),
            (4, Some(false)),
            (5, Some(false)),
            (6, Some(false)),
            (7, Some(false)),
            (8, Some(true)),
            (99, None),
        ];
        for (status, state) in told {
            assert_eq!(open(&described(Some(status))), state, "status {status}");
        }
    }

    /// A second request whose question for the update's state got no reply, or a reply that
    /// tells neither, is told that the update is open or ended and where an open one's result
    /// will stand; it is told to take no new `id`. Rejects an unanswered question read as an
    /// ended update, and a line that sends the caller to start the same change twice.
    #[test]
    fn a_second_request_with_no_answer_on_the_update_is_told_open_or_ended() {
        let result = Path::new("/requests/result.json");
        let told = "request an-id did not start: the namespace ns holds an update of this id, \
                    open or ended, and an id serves one update; where it is open, its result \
                    will stand at the result's path that its own request named, which is \
                    /requests/result.json where that update was started from this file and the \
                    file has not changed since";
        for reply in [None, Some(&described(None)), Some(&described(Some(0)))] {
            assert_eq!(refused("ns", "an-id", result, reply), told);
        }
    }

    /// The question for the namespace lets the command go on where the server holds the
    /// namespace. A failure other than a missing namespace refuses the command with the
    /// server's answer, and with the code's description where the answer's message is empty;
    /// the description is the client library's, written here by hand. Rejects a command that
    /// goes on behind such a failure, one that reads it as a missing namespace, a line with
    /// nothing behind its colon, and a server's line break or escape that reaches the terminal.
    #[test]
    fn the_question_for_the_namespace_refuses_each_failure_by_its_own_line() {
        let target = Target {
            address: "127.0.0.1:7233".to_owned(),
            namespace: "ns".to_owned(),
        };
        assert_eq!(held(&target, Ok(())), Ok(()));
        let missing = tonic::Status::new(tonic::Code::NotFound, "Namespace ns is not found.");
        let told = "the server at 127.0.0.1:7233 holds no namespace ns, and the runtime creates \
                    none: register the namespace on the server, or name one it holds in \
                    TEMPORAL_NAMESPACE";
        assert_eq!(held(&target, Err(missing)), Err(told.to_owned()));
        let busy = tonic::Status::new(tonic::Code::Unavailable, "the frontend is busy");
        let told = "the server at 127.0.0.1:7233 did not confirm the namespace ns: the frontend \
                    is busy";
        assert_eq!(held(&target, Err(busy)), Err(told.to_owned()));
        let wordless = tonic::Status::new(tonic::Code::Unavailable, "");
        let told = "the server at 127.0.0.1:7233 did not confirm the namespace ns: The service \
                    is currently unavailable";
        assert_eq!(held(&target, Err(wordless)), Err(told.to_owned()));
        let forged = tonic::Status::new(tonic::Code::Unavailable, "busy\nfactory-runtime: \x1b[2J");
        let told = "the server at 127.0.0.1:7233 did not confirm the namespace ns: \
                    busy\\nfactory-runtime: \\u{1b}[2J";
        assert_eq!(held(&target, Err(forged)), Err(told.to_owned()));
    }

    /// A line of `updates` from a description written by hand: an update accepted on 2 January
    /// 2026 at 03:04:05.678 UTC, with a task that no worker has taken, scheduled 7 seconds later,
    /// and an application at its second attempt, held by a worker since a second behind that, whose
    /// first attempt failed. The line is written here by hand, and holds the engine's run id, task
    /// queue, workflow type and activity types, the failure's message and the worker's identity
    /// nowhere. A closed update has no line. Rejects a line that carries the engine's names or a
    /// failure's words, one that counts an activity from its first schedule while a worker holds
    /// it, a reset's moment read as the acceptance, and a closed update listed as open.
    #[test]
    fn a_line_of_updates_names_what_is_pending_and_none_of_the_engines_names() {
        let at = |millis| {
            let accepted = parse_rfc3339("2026-01-02T03:04:05.678Z").unwrap();
            Some((accepted + Duration::from_millis(millis)).into())
        };
        let mut reply = described(Some(WorkflowExecutionStatus::Running as i32));
        let info = reply.workflow_execution_info.as_mut().unwrap();
        info.execution = Some(WorkflowExecution {
            workflow_id: "update-7".to_owned(),
            run_id: "019b-run".to_owned(),
        });
        info.r#type = Some(WorkflowType {
            name: DashboardUpdate::run.name().to_owned(),
        });
        info.start_time = at(0);
        info.task_queue = TASK_QUEUE.to_owned();
        reply.pending_workflow_task = Some(PendingWorkflowTaskInfo {
            state: PendingWorkflowTaskState::Scheduled.into(),
            scheduled_time: at(7_000),
            ..Default::default()
        });
        let apply = Activities::apply.name().to_owned();
        reply.pending_activities = vec![PendingActivityInfo {
            activity_type: Some(ActivityType { name: apply }),
            state: PendingActivityState::Started.into(),
            scheduled_time: at(1_000),
            last_started_time: at(8_000),
            attempt: 2,
            last_failure: Some(Failure::application_failure("no space".into(), false)),
            last_worker_identity: "77@a-host".to_owned(),
            ..Default::default()
        }];
        let line = update_line(&reply).expect("an open update");
        assert_eq!(
            line,
            serde_json::json!({
                "id": "update-7",
                "accepted_at": "2026-01-02T03:04:05.678Z",
                "pending": [
                    { "kind": "task", "at": "2026-01-02T03:04:12.678Z", "taken": false },
                    {
                        "kind": "apply", "at": "2026-01-02T03:04:13.678Z", "taken": true,
                        "attempt": 2, "last_failed": true
                    },
                ],
            })
        );
        // Behind a reset, 4 seconds later, the engine gives the first run's start beside the new
        // run's; the acceptance stays the first, as the record has it.
        let info = reply.workflow_execution_info.as_mut().unwrap();
        info.start_time = at(4_000);
        reply.workflow_extended_info = Some(WorkflowExecutionExtendedInfo {
            original_start_time: at(0),
            ..Default::default()
        });
        assert_eq!(update_line(&reply), Some(line));
        let info = reply.workflow_execution_info.as_mut().unwrap();
        info.status = WorkflowExecutionStatus::Completed as i32;
        assert_eq!(update_line(&reply), None);
    }

    /// Each activity of the update stands in a line by the runtime's word for it, the laying's
    /// among them, whose name in the engine is another, and one that this build does not name as
    /// `other`. An activity that waits for its next attempt is not taken and names that attempt's
    /// moment. Rejects two words exchanged, and an activity type of the engine's in a line.
    #[test]
    fn a_line_of_updates_names_each_activity_by_the_runtimes_word() {
        let next = "2026-01-02T03:04:05.678Z";
        let types = [
            Activities::assign.name(),
            Activities::resolve.name(),
            Activities::install.name(),
            Activities::apply.name(),
            Activities::verify.name(),
            Activities::reply.name(),
            "Activities::added_later",
        ];
        let mut reply = described(Some(WorkflowExecutionStatus::Running as i32));
        reply.pending_activities = types
            .map(|name| PendingActivityInfo {
                activity_type: Some(ActivityType {
                    name: name.to_owned(),
                }),
                state: PendingActivityState::Scheduled.into(),
                scheduled_time: parse_rfc3339(next).map(Into::into),
                attempt: 1,
                ..Default::default()
            })
            .into();
        let line = update_line(&reply).expect("an open update");
        let words = [
            "lay", "resolve", "install", "apply", "verify", "reply", "other",
        ];
        let items = words.map(|kind| {
            serde_json::json!({
                "kind": kind, "at": next, "taken": false, "attempt": 1, "last_failed": false
            })
        });
        assert_eq!(line["pending"], serde_json::json!(items));
    }

    /// The list goes on behind each page that names a further one, an empty page among them, and
    /// ends behind the page that names none; a page that fails ends it with the failure, behind the
    /// runs ahead of it. Rejects a list that ends at its first page or at an empty one, which reads
    /// a part of the open updates as the whole, and a failed page read as the list's end.
    #[tokio::test]
    async fn the_list_follows_each_pages_token_to_the_last_page() {
        let page = |ids: &[&str], next: &str| ListWorkflowExecutionsResponse {
            executions: ids
                .iter()
                .map(|id| WorkflowExecutionInfo {
                    execution: Some(WorkflowExecution {
                        workflow_id: id.to_string(),
                        ..Default::default()
                    }),
                    ..Default::default()
                })
                .collect(),
            next_page_token: next.into(),
        };
        let read = async |last: Result<ListWorkflowExecutionsResponse, tonic::Status>| {
            let runs = listed(|token| {
                std::future::ready(match token.as_slice() {
                    b"" => Ok(page(&["a", "b"], "2")),
                    b"2" => Ok(page(&[], "3")),
                    b"3" => last.clone(),
                    other => panic!("no page names {other:?}"),
                })
            });
            let ids = runs.map(|run| run.map(|run| run.workflow_id).map_err(|e| e.code()));
            ids.collect::<Vec<_>>().await
        };
        let id = |id: &str| Ok(id.to_owned());
        assert_eq!(read(Ok(page(&["c"], ""))).await, ["a", "b", "c"].map(id));
        let refused = Err(tonic::Status::resource_exhausted("busy"));
        let ended = [id("a"), id("b"), Err(Code::ResourceExhausted)];
        assert_eq!(read(refused).await, ended);
    }

    /// A line that the output refuses ends the lines, also where the output takes one again behind
    /// it, and gives no count, so no last line follows; an update with no line is no refusal.
    /// Rejects a refused line passed over and counted, behind which a last line tells a part of
    /// the open updates as the whole.
    #[tokio::test]
    async fn a_line_the_output_refuses_ends_the_lines_with_no_count() {
        struct Refusing<'a>(&'a mut Vec<u8>, &'a str);
        impl Write for Refusing<'_> {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                if bytes == self.1.as_bytes() {
                    return Err(ErrorKind::WouldBlock.into());
                }
                self.0.write(bytes)
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let lines =
            || stream::iter([Some(1), None, Some(2), Some(3)].map(|n| Ok(n.map(Into::into))));
        let mut taken = Vec::new();
        let count = written(Refusing(&mut taken, "2"), lines()).await;
        assert_eq!((count.unwrap(), taken.as_slice()), (None, &b"1\n"[..]));
        taken.clear();
        let count = written(Refusing(&mut taken, ""), lines()).await;
        assert_eq!(
            (count.unwrap(), taken.as_slice()),
            (Some(3), &b"1\n2\n3\n"[..])
        );
    }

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
    /// none, and its publication, the output keeps that first record's mode and holds this call's
    /// record whole: for a first record of mode 400, owner-only and narrower than any usual umask
    /// gives, and for one of mode 666, wider than any umask but 000 gives; with no such record, the
    /// mode is that of the request file the record names, set to 640 here by hand and holding the
    /// record's `request.text`, less the umask's bits. Rejects a rename over the record that came
    /// to stand, at this call's umask (round 2's panel finding C6), a new file at the umask's mode
    /// or at 600 whatever the request's (issue #83), and a lost link reported as success, which
    /// leaves the rival's record at the output (issue #124, part 4).
    #[test]
    fn replace_keeps_the_mode_of_a_record_that_came_to_stand_after_the_lookup() {
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let root = base.join(format!("factory-runtime-race-{}", std::process::id()));
        let (dir, request) = (root.join("out"), root.join("request.json"));
        fs::create_dir(&root)
            .and_then(|()| fs::create_dir(&dir))
            .unwrap();
        let out = dir.join("record.json");
        fs::write(&out, "").unwrap();
        let umask = fs::metadata(&out).unwrap().mode() & 0o7777;
        fs::remove_file(&out).unwrap();
        let said = "{\"id\": \"update-7\"}\n";
        fs::write(&request, said).unwrap();
        fs::set_permissions(&request, fs::Permissions::from_mode(0o640)).unwrap();
        let text = format!(
            "{}\n",
            serde_json::json!({ "request": { "path": request, "text": said } })
        );
        let found = [Some(0o400), Some(0o666), None].map(|mode| {
            RIVAL.set(mode);
            replace(&out, OsStr::new("record.json"), Path::new(""), &text).unwrap();
            let (meta, written) = (fs::metadata(&out).unwrap(), fs::read_to_string(&out));
            let count = fs::read_dir(&dir).unwrap().count();
            fs::remove_file(&out).unwrap();
            (meta.mode() & 0o7777, written.unwrap(), count)
        });
        fs::remove_dir_all(&root).unwrap();
        for ((mode, written, count), first) in found.into_iter().zip([0o400, 0o666, umask & 0o640])
        {
            assert_eq!(mode, first);
            assert_eq!(written, text);
            assert_eq!(count, 1, "no staging file stays");
        }
    }

    /// A new record whose text names no request file that an absolute path reaches with the
    /// record's `request.text` in it is its owner's alone, 600 less the umask's bits, and holds the
    /// text whole: for a relative path to a file of the working directory, the check's script at
    /// 755, with its own bytes as the text; a device, `/dev/null`, with an empty text; a directory;
    /// a path to nothing; an empty regular file at 644 at an absolute path, with no text; a text
    /// with no path; and one that is no JSON. Rejects a mode taken from the working directory's
    /// file or from an entry that is no regular file: the script and the directory give an owner's
    /// execute bit at umask 022 and at 077 (the panel's C5 and C32), `/dev/null` 644 at 022; and a
    /// missing text taken for an empty file's, 644 at 022 (issue #124, decision 1).
    #[test]
    fn a_new_record_is_its_owners_alone_where_its_text_names_no_request_file() {
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let dir = base.join(format!("factory-runtime-none-{}", std::process::id()));
        let (empty, out) = (dir.join("empty.json"), dir.join("out/record.json"));
        fs::create_dir(&dir)
            .and_then(|()| fs::create_dir(dir.join("out")))
            .and_then(|()| fs::write(&empty, ""))
            .and_then(|()| fs::set_permissions(&empty, fs::Permissions::from_mode(0o644)))
            .unwrap();
        let script = fs::read_to_string("check.sh").unwrap();
        let empty = empty.to_str().unwrap();
        let named = [
            ("check.sh", Some(script.as_str())),
            ("/dev/null", Some("")),
            ("/", Some("")),
            ("/no/such/request.json", Some("")),
            (empty, None),
        ]
        .map(|(path, text)| {
            let mut record = serde_json::json!({ "request": { "path": path } });
            if let Some(text) = text {
                record["request"]["text"] = text.into();
            }
            format!("{record}\n")
        });
        let texts = named
            .iter()
            .map(String::as_str)
            .chain(["{}\n", "no JSON\n"]);
        fs::write(&out, "").unwrap();
        let umask = fs::metadata(&out).unwrap().mode() & 0o600;
        let found: Vec<_> = texts
            .map(|text| {
                fs::remove_file(&out).unwrap();
                replace(&out, OsStr::new("record.json"), Path::new(""), text).unwrap();
                let written = fs::read_to_string(&out).unwrap();
                let mode = fs::metadata(&out).unwrap().mode() & 0o7777;
                (
                    text,
                    written,
                    mode,
                    fs::read_dir(dir.join("out")).unwrap().count(),
                )
            })
            .collect();
        fs::remove_dir_all(&dir).unwrap();
        for (text, written, mode, count) in found {
            assert_eq!((written.as_str(), mode, count), (text, umask, 1));
        }
    }

    /// A request file whose path comes to hold another text lends its bits to neither the older
    /// request's new record nor its entries: with a request accepted at 600 and its path then
    /// holding, at 644, another request of the same byte length or the accepted text with one
    /// newline more, the older record written to a new output holds that record's bytes whole at
    /// 600, and the older request's `Request::modes` gives 600 and 700. With the accepted text
    /// back at the path at 644 they are 644 and 755, by hand. Rejects the bits of whatever file
    /// stands at the path, 644 where 600 (issue #124, part 1), and a change of the record's writer
    /// alone, which leaves `Request::modes` at 644 and 755. The umask, 022, is set in a child.
    #[test]
    fn a_reused_request_path_lends_its_bits_to_no_older_record_or_entry() {
        const CHILD: &str = "FACTORY_RUNTIME_REUSED_PATH";
        let Some(dir) = std::env::var_os(CHILD) else {
            let base = std::path::absolute(std::env::temp_dir()).unwrap();
            let dir = base.join(format!("factory-runtime-reused-{}", std::process::id()));
            fs::create_dir(&dir).unwrap();
            let name = "tests::a_reused_request_path_lends_its_bits_to_no_older_record_or_entry";
            let child = std::process::Command::new("sh")
                .args(["-c", r#"umask 022 && exec "$@""#, "sh"])
                .arg(std::env::current_exe().unwrap())
                .args(["--exact", name])
                .env(CHILD, &dir)
                .output()
                .unwrap();
            fs::remove_dir_all(&dir).unwrap();
            let printed = String::from_utf8_lossy(&child.stdout);
            assert!(child.status.success(), "{printed}");
            assert!(printed.contains("1 passed"), "{printed}");
            return;
        };
        let (dir, mode) = (Path::new(&dir), |path| {
            fs::metadata(path).unwrap().mode() & 0o7777
        });
        let (path, out) = (dir.join("request.json"), dir.join("out/record.json"));
        fs::create_dir(dir.join("out")).unwrap();
        let accepted = r#"{"version": 0, "id": "update-7", "scope": "reports",
            "responsibility": "board", "target": "board", "change": "Add a row",
            "duty_deadline_seconds": 5, "deadline_seconds": 30, "result": "result.json"}"#;
        fs::write(&path, accepted).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        let older = Request::read(&path).unwrap();
        let record = serde_json::json!({ "version": 0, "request": older.file() });
        let record = format!("{record}\n");
        let other = accepted.replace("update-7", "update-8");
        let rows = [
            (other.clone(), 0o600, (0o600, 0o700)),
            (format!("{accepted}\n"), 0o600, (0o600, 0o700)),
            (accepted.to_owned(), 0o644, (0o644, 0o755)),
        ];
        assert_eq!(other.len(), accepted.len());
        for (text, written, modes) in rows {
            fs::write(&path, &text).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
            replace(&out, OsStr::new("record.json"), Path::new(""), &record).unwrap();
            let found = (fs::read_to_string(&out).unwrap(), mode(&out), older.modes());
            fs::remove_file(&out).unwrap();
            assert_eq!(found, (record.clone(), written, modes), "{text:?}");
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
        assert_eq!(access(0o640, false, false), 0o600);
        assert_eq!(access(0o674, false, false), 0o644);
        assert_eq!(access(0o2664, true, false), 0o664);
    }

    /// A writer that refuses its writes, or its flush alone, as a pipe whose reader has closed.
    struct Closed(bool);

    impl Write for Closed {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            let refused = Err(ErrorKind::BrokenPipe.into());
            (!self.0).then_some(bytes.len()).map_or(refused, Ok)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Err(ErrorKind::BrokenPipe.into())
        }
    }

    /// The success line is written whole; where its write or its flush fails, the error names the
    /// directory and says the set stands. Rejects `println!`, which panics, and a line not flushed.
    #[test]
    fn a_success_line_that_cannot_be_written_says_the_set_stands() {
        let mut written = Vec::new();
        announce(&mut written, "request a: checkpoint d", Path::new("/x/d")).unwrap();
        assert_eq!(written, b"request a: checkpoint d\n");
        let line = "/x/d: the set stands whole, and its line could not be written: broken pipe";
        for writes in [false, true] {
            let failed = announce(Closed(writes), "request a: checkpoint d", Path::new("/x/d"));
            assert_eq!(failed, Err(line.to_owned()));
        }
        // A destination whose name holds a line feed shows it escaped (issue 165).
        let failed = announce(
            Closed(false),
            "request a: checkpoint d",
            Path::new("/x/d\ne"),
        );
        let line = "/x/d\\ne: the set stands whole, and its line could not be written: broken pipe";
        assert_eq!(failed, Err(line.to_owned()));
    }

    /// How `allocate` ends on each read, for a file of an empty list of limits under
    /// `/factory/leads`, against read-outs written by hand: at version 2 with those limits, a
    /// change that expects 1 set it, one that expects 2 has no outcome and one that expects 0 is
    /// refused; at version 2 with another directory, the change that expects 1 is refused; no
    /// allocation reads as version 0, so a change that expects 0 has no outcome and one that
    /// expects 3 is refused; an ended allocation refuses with its line; no value, an unknown read
    /// and a text that is no read-out have no outcome. Rejects an end at 0 that leaves out the
    /// limits or the version, no allocation read as no outcome, and an ended one read as version 0.
    #[test]
    fn allocate_ends_by_the_version_and_the_limits_it_reads() {
        let text = r#"{"version": 0, "instructions": "leads", "limits": []}"#;
        let limits = Limits::parse("/factory/limits.json", text).unwrap();
        let at = |instructions: &str| {
            let text = format!(
                "{{\"version\": 0, \"allocation_version\": 2, \"requested\": \
                 {{\"instructions\": \"{instructions}\"}}}}\n"
            );
            Some(workflow::Standing::Read(text))
        };
        let refused = |expect, version| {
            let line =
                format!("expected version {expect}, the allocation stands at version {version}");
            Err(Some(line))
        };
        let rows = [
            (at("/factory/leads"), 1, Ok(2)),
            (at("/factory/leads"), 2, Err(None)),
            (at("/factory/leads"), 0, refused(0, 2)),
            (at("/factory/other"), 1, refused(1, 2)),
            (Some(workflow::Standing::Absent), 0, Err(None)),
            (Some(workflow::Standing::Absent), 3, refused(3, 0)),
            (
                Some(workflow::Standing::Ended),
                0,
                Err(Some(ENDED.to_owned())),
            ),
            (None, 1, Err(None)),
            (Some(workflow::Standing::Unknown), 1, Err(None)),
            (
                Some(workflow::Standing::Read("no read-out".to_owned())),
                1,
                Err(None),
            ),
        ];
        for (read, expect, ended) in rows {
            let row = format!("{read:?} expecting {expect}");
            assert_eq!(judged(read, &limits, expect), ended, "{row}");
        }
    }
}
