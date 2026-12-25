//! The binary `factory-runtime`: the worker, the request, the answer, the transfer and the record
//! of one update of a target, the writer, the reader and the resume of a checkpoint, the change and
//! the read-out of a namespace's allocation, the read of a namespace's open updates and kit
//! adoption.

mod kit_commands;

use std::cell::Cell;
use std::cmp::Ordering;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::future::Future;
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime};

use factory_runtime::allocation::record::read_back;
use factory_runtime::allocation::Limits;
use factory_runtime::checkpoint::{self, carry, cut};
use factory_runtime::connection::Error::Connect;
use factory_runtime::connection::Target;
use factory_runtime::lines;
use factory_runtime::update::hold::Hold;
use factory_runtime::update::record::{
    overlong, verdict_of, LastVersion, Record, Sent, Verdict, KEPT,
};
use factory_runtime::update::{
    check_id, modes, parse_rfc3339, read_text, rfc3339, Effect, FormatError, Holders, Outcome,
    Request, Stage, UpdateResult, MOMENT_FORM, RESULT_BYTES,
};
use factory_runtime::update::{shown, umask};
use factory_runtime::workflow::{
    self, Activities, Allocation, Change, Input, TargetUpdate, Transfer, Transferred,
    ACTIVITY_TIMEOUT, ALLOCATION_QUEUE, CARRIED, HEARTBEAT_INTERVAL, TASK_QUEUE,
};
use futures::{stream, FutureExt, Stream, StreamExt, TryFutureExt, TryStreamExt};
use temporalio_client::errors::{
    WorkflowGetResultError, WorkflowInteractionError, WorkflowQueryError, WorkflowStartError,
    WorkflowUpdateError,
};
use temporalio_client::grpc::WorkflowService;
use temporalio_client::tonic::Code;
use temporalio_client::{
    tonic, Client, RpcOptions, WorkflowDescribeOptions, WorkflowExecuteUpdateOptions,
    WorkflowExecutionDescription, WorkflowExecutionStatus, WorkflowGetResultOptions,
    WorkflowHandle, WorkflowQueryOptions,
};
use temporalio_common::data_converters::RawValue;
use temporalio_common::error::IncomingError;
use temporalio_common::protos::temporal::api::common::v1::WorkflowExecution;
use temporalio_common::protos::temporal::api::enums::v1::{
    PendingActivityState, PendingWorkflowTaskState, TaskQueueType,
};
use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;
use temporalio_common::protos::temporal::api::history::v1::HistoryEvent;
use temporalio_common::protos::temporal::api::taskqueue::v1::TaskQueue;
use temporalio_common::protos::temporal::api::workflowservice::v1::{
    DescribeNamespaceRequest, DescribeTaskQueueRequest, DescribeTaskQueueResponse,
    DescribeWorkflowExecutionRequest, DescribeWorkflowExecutionResponse,
    GetWorkflowExecutionHistoryRequest, ListWorkflowExecutionsRequest,
    ListWorkflowExecutionsResponse,
};
use temporalio_common::worker::WorkerDeploymentOptions;
use temporalio_common::ActivityDefinition;
use temporalio_common::WorkflowDefinition;
use temporalio_sdk::error::WorkerRunError;
use temporalio_sdk::runtime::worker_tuner::{FixedSizeSlotSupplier, TunerHolder};
use temporalio_sdk::runtime::{AutoscalingOptions, PollerBehavior};
use temporalio_sdk::{Runtime, Worker, WorkerOptions};
use tokio::signal::unix::{signal, Signal, SignalKind};

/// A working value: how many runs the worker serves at once on the duties' task queue. Each is a worker
/// of the SDK that takes one workflow task or read at a time, so no task waits in its hands
/// behind further reads of another update; the case of `tests/stack/read_under_way.rs` with more
/// reads than rooms counts on more reads than this.
const ROOMS: usize = 4;
/// How many activities the worker runs at once, all on the one worker of the SDK that takes them
/// beside the rooms, which take none: the number of the SDK's default, set here.
const ACTIVITY_SLOTS: usize = 100;
const _: () = assert!(ROOMS > 0);
/// A working value: how long `record`, `export` and `answer` wait for a worker to answer each query,
/// `answer` for the task that judges its answer, and `record` and `answer` for the engine's word of
/// an update.
const RECORD_TIMEOUT: Duration = Duration::from_secs(15);
/// A working value: how long `transfer` waits for its outcome. A workflow task that a killed
/// worker had started waits out its timeout before another worker takes it; a worker of this
/// build keeps no run between tasks, so no task waits on a sticky queue of its own.
const TRANSFER_TIMEOUT: Duration = Duration::from_secs(15);
/// Working values: how long `resume` waits, from its start's call on, for the install of the
/// version it raises, and how long between two queries of the record.
const RESUME_TIMEOUT: Duration = Duration::from_secs(15);
const RESUME_INTERVAL: Duration = Duration::from_millis(100);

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
/// The line of a change that the engine refused at its limit of signals of one run.
const FULL: &str = "the allocation holds as many signals as the engine takes in one history, and \
                    the change was not taken; the same command can send it again once a worker's \
                    task has turned the history, which a record too large to carry does not do";
/// The line of the allocation's two commands in a namespace that the server does not hold, which
/// names the variable, since no line of theirs names the namespace.
const NO_NAMESPACE: &str = "the server holds no namespace of the name TEMPORAL_NAMESPACE holds, \
                            and the runtime creates none: register it on the server, or name one \
                            the server holds";
/// Behind an effect `applied` or `unread`, which licenses no request of the change by itself.
const READ: &str = "; the result says nothing more of the target than its effect states, and the \
    application's entry in `record` names its outcome and any evidence: read the target, once no \
    applier of that update can write, ahead of any further request, which under a new `id` \
    applies the change again where it stands";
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
  factory-runtime next --from <dir> [--at <time>] [--trees]
  factory-runtime resume --from <dir>
  factory-runtime allocate --file <f> --expect <n>
  factory-runtime allocation --out <file>
  factory-runtime updates [--prefix <text>]
  factory-runtime kit --help
  factory-runtime --help
  factory-runtime --version
The server is the one TEMPORAL_ADDRESS names, in the namespace TEMPORAL_NAMESPACE names; the
server holds the namespace already, since no command creates one. The two options of worker,
of answer and of record go in either order, as --request and --to of transfer do, ahead of
the optional one and of --expect.
worker: each command is split into words at blank space and started with no shell, so no word
of it holds a blank: name a script by a path free of blanks. The update counts up to 3 runs of
the applier and up to 3 of the verifier under an authority version, each run one attempt with a
heartbeat each second, the first one interval behind the hand-over of the attempt's work, or at
once where more has passed, and a heartbeat timeout, counted from the last
heartbeat that the engine recorded or, with none recorded, from the attempt's start,
of 30 seconds for an application and of 3 for an install or a read,
each run for up to 60 seconds; the
worker sends SIGKILL to the process group of a run that reaches its 60 seconds, less what earlier
makings of its attempt and an application's take of its hold took, and of a run whose command ends,
and waits with no deadline for its own process alone, SIGCHLD ignored or not. Behind a run that failed, the next of its kind starts 1 second
later, and 2 seconds behind the second such failure; a read that states no finding counts as failed,
so an update over a target that shows a change up to about 3 seconds late completes on a later read
where the request's deadline leaves time for it.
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
answer, its end was not seen inside its wait or the server gave no word of it to the wait, save
beside its own result once the engine holds its reply as completed, or the update ended with no
result of its own or with no reply; the update goes on behind it. A later request of the
same file starts nothing and says how the update stands. A request on a result's path that
another update holds, or under a hold that an ended update left, starts nothing and names the
holder or the hold's file to remove, and one whose id's instruction stands beside the result
starts nothing. Beside the result, the files of a failed application or verification stand
under runs/<id>/, and any instruction that a failed assignment laid under assignments/. Beside a
completed result whose answered_by is another name than the request's owner, request says on
standard error that the duty moved on, and names record, which shows each version's cause.
answer: ends by what the update's record made of the answer: at 0 where it counted; at 1 where the
record refused it, or where nothing was taken, as with no connection or no open update of the id;
and at 3 where no verdict was read. A line at 1 that opens with one of six words gives the reason
and the next step. Once the server took the answer, the command waits up to 15 seconds for a
worker's task to judge it and then up to 15 for the record. Behind status 3 its line says why, and
what factory-runtime record --request <id> --out - can show; the same command again sends a second
answer.
transfer: ends at 0 where the record took the next version and its holder, at 1 where the
update or the server refused it or no open update of the id stands, and at 3 where no outcome
came in 15 seconds, which the same command again returns.
record: writes the update's record as a worker returns it, to standard output where --out is -,
and waits up to 15 seconds for one and then up to 15 for the engine's word of the update; it
ends at 1 where the engine ended the update with no reply, and at 3 where no connection, no
answer for the namespace, no record or no such word came.
export: writes the checkpoint directory --to names, which must not stand, at a safe pause of
the update, and refuses outside one, as while the update waits for its next run behind one that
failed.
next: reads the checkpoint directory --from names with no server and prints the next safe
action at --at, a time of the form YYYY-MM-DDTHH:MM:SS.mmmZ, the present moment by default. It
speaks of the set alone; with --trees it adds one line for each instruction under assignments/
and runs/<id>/ beside the result that states an authority version above the set's, and for
each attempt's there that is not whole or is gone from its directory.
resume: starts the duty of the checkpoint directory --from names on a server that knows no
update of its id, under the next authority version and the original deadlines, and restores no
file. It ends at 0 once the install of that version returned, also behind the request's
deadline, or with nothing started where the update is closed; at 1 where it refuses, in this
order: a set that is not whole, a record outside a safe pause or at the verification, a path of
the request that its laying would refuse here, a result that stands and that the set lacks, an
instruction beside the result that states a version above the set's or is an attempt's and not
whole or gone from its directory, one line for each, the holder's instruction or the hold of the
result's path where the worker would refuse it behind the start, a clock behind the record's last
moment, an update of the id on the server, a start the update refused, an install the target
refused, or a record it saw closed with no result; and at 3 with no outcome in 15 seconds behind
the connection, which record settles.
allocate: sends the limits' file <f> as a change of the namespace's allocation where it stands at
version <n>, and ends at 0 where the allocation stands at n+1 with the file's limits, at 3
where it still stands at n, no connection came or no value came in 15 seconds, and at 1 where
it stands at another version, at n+1 with other limits, or has ended, and where the server holds
no such namespace or the engine takes no further signal of the allocation.
allocation: writes the allocation's read-out, and waits up to 15 seconds for one.
updates: prints one JSON line for each open update of the namespace, or for each whose id begins
with <text>, and then a last line with their count, without which the lines are a part of them. It
asks the engine alone, so it needs no worker. It ends at 3 where a call got no answer in 15 seconds
or was refused for its rate.";

/// The commit that the build's environment named at compile time, where it named one.
const COMMIT: Option<&str> = option_env!("FACTORY_RUNTIME_COMMIT");

/// What names this build in `--version`, in the worker's line at its start and as its build id:
/// the package's version, and behind a `+` the commit `commit`. An empty one reads as unset.
fn version(commit: Option<&str>) -> String {
    let commit = commit.filter(|commit| !commit.is_empty());
    let commit = commit.map_or(String::new(), |commit| format!("+{commit}"));
    env!("CARGO_PKG_VERSION").to_owned() + &commit
}

fn main() -> ExitCode {
    let Some(args) = std::env::args_os()
        .skip(1)
        .map(|arg| arg.into_string().ok())
        .collect::<Option<Vec<String>>>()
    else {
        return refuse_usage("an argument is not UTF-8 text");
    };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    // Local commands need no Tokio runtime. TOKIO_WORKER_THREADS=0 would panic at startup.
    let ran = match args.as_slice() {
        ["--version"] => {
            say(
                io::stdout(),
                &format!("factory-runtime {}", version(COMMIT)),
            );
            Ok(ExitCode::SUCCESS)
        }
        ["next", rest @ ..] => match rest {
            ["--from", dir] => next(Path::new(dir), None, false),
            ["--from", dir, "--at", at] => next(Path::new(dir), Some(at), false),
            ["--from", dir, "--trees"] => next(Path::new(dir), None, true),
            ["--from", dir, "--at", at, "--trees"] => next(Path::new(dir), Some(at), true),
            _ => return refuse_usage(&usage_fault(&args)),
        },
        ["--version", ..] => return refuse_usage(&usage_fault(&args)),
        ["kit", rest @ ..] => kit_commands::run(rest),
        _ => serve(commands(&args)),
    };
    match ran {
        Ok(code) => code,
        Err(message) => failed(args[0], &message),
    }
}

/// Runs a command on a runtime that it ends waiting no longer than
/// `SHUTDOWN_TIMEOUT` for its blocking threads, so a host lookup that hangs keeps no command alive
/// past the end it has printed, and the threads that end at once have ended ahead of the process.
fn serve(command: impl Future<Output = Result<ExitCode, String>>) -> Result<ExitCode, String> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("build the runtime");
    let ran = runtime.block_on(command);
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
        // A call for help behind `request` is a misuse, as behind each other command: a request
        // file of that name is named by a path, as `./--help`.
        (["request", "--help" | "-h"], _) => Ok(refuse_usage(&usage_fault(args))),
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
        (
            ["transfer", "--request", id, "--to", name, "--expect", _]
            | ["transfer", "--to", name, "--request", id, "--expect", _],
            Some(n),
        ) => transfer(id, name, n).await,
        (
            ["record", "--request", id, "--out", out] | ["record", "--out", out, "--request", id],
            _,
        ) => record(id, Path::new(out)).await,
        (["export", "--request", id, "--to", to], _) => export(id, Path::new(to)).await,
        (["resume", "--from", dir], _) => resume(Path::new(dir)).await,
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
        ["--version", ..] => "the call for the version takes no argument".to_owned(),
        ["worker", ..] => "worker takes --apply <command> --verify <command> [--holders \
                           <file>], with each command quoted as one argument"
            .to_owned(),
        ["request", ..] => "request takes one argument, the request file".to_owned(),
        ["answer", ..] => "answer takes --request <id> --as <name> [--authority <n>]".to_owned(),
        ["transfer", ..] => "transfer takes --request <id> --to <name> --expect <n>".to_owned(),
        ["record", ..] => "record takes --request <id> --out <file>".to_owned(),
        ["export", ..] => "export takes --request <id> --to <dir>".to_owned(),
        ["next", ..] => "next takes --from <dir> [--at <time>] [--trees]".to_owned(),
        ["resume", ..] => "resume takes --from <dir>".to_owned(),
        ["allocate", ..] => "allocate takes --file <f> --expect <n>".to_owned(),
        ["allocation", ..] => "allocation takes --out <file>".to_owned(),
        ["updates", ..] => "updates takes [--prefix <text>]".to_owned(),
        [other, ..] => format!(
            "`{}` is none of the commands worker, request, answer, transfer, record, export, \
             next, resume, allocate, allocation, updates and kit",
            other.escape_debug()
        ),
    }
}

/// Both workers install the signal handlers only after connecting to the namespace.
async fn worker_connection() -> Result<(Target, Client, impl Future<Output = ()>), String> {
    // Under such a umask each laying and reply would meet its refused mode at every attempt.
    if let Some(umask) = umask().filter(|umask| umask & 0o700 != 0) {
        return Err(format!(
            "the worker's umask {umask:04o} takes the owner's bits {:04o} off the files and \
             directories it creates: start it under one that leaves them, as 0022 or 0077",
            umask & 0o700
        ));
    }
    let (target, client) = connect().await?;
    let mut terminate = stop_signal(SignalKind::terminate())?;
    let mut interrupt = stop_signal(SignalKind::interrupt())?;
    let mut hangup = stop_signal(SignalKind::hangup())?;
    // A handler in place of an inherited ignore of SIGCHLD, under which the kernel would reap
    // each command's leader ahead of the runner's wait; it stays for the process's life.
    let _ = signal(SignalKind::child()).map_err(|e| format!("no handler of SIGCHLD: {e}"))?;
    lines::open().map_err(|e| format!("no thread for the worker's lines: {e}"))?;
    let stop = async move {
        tokio::select! {
            _ = terminate.recv() => {}
            _ = interrupt.recv() => {}
            _ = hangup.recv() => {}
        }
    };
    Ok((target, client, stop))
}

/// Registers the workflow and its activities on the task queue, and the allocation on a queue of
/// its own, each on a worker of the engine's, and runs both until SIGTERM, SIGINT or
/// SIGHUP reaches that signal's handler, then polls for no new task, though a standing poll
/// can hand it one, waits for the activities it runs, reports them, which the engine refuses
/// past an attempt's timeout, and ends at status 0 where that drain completes. The three handlers
/// are installed one by one behind the connection, and each signal keeps its inherited disposition
/// until its own stands. The runner sends SIGKILL to a command's group where the command's limit
/// ends, and a command whose wait stays open keeps the drain open; an attempt
/// has its allowance, and the syncs behind a command, and ahead of an install's or an
/// application's, have no bound of their own. It reads the
/// holders file at `holders` once,
/// ahead of its connection, and ends above status 0 where the file cannot be read by its rules.
/// It says on its standard error that it serves, ahead of its first poll, with the build it is,
/// its working directory, its two commands and its holders file, then each command whose program
/// it cannot start, by [`unstartable`], that it stops, at the signal, by [`stops`], and how it
/// ended, by [`worker_exit`]; its activities say there why an attempt failed.
/// The duties' worker registers the update's workflow alone, and the allocation's worker the
/// allocation's. A failed run of the duties' ends the command above status 0,
/// once the allocation's has ended.
async fn worker(apply: &str, verify: &str, holders: Option<&Path>) -> Result<ExitCode, String> {
    let apply = words("--apply", apply)?;
    let verify = words("--verify", verify)?;
    let clause = resolves(holders);
    let holders = match holders {
        Some(file) => {
            let read = Holders::read(file).map_err(|e| located(file, e))?;
            Some((file.to_owned(), read))
        }
        None => None,
    };
    let (target, client, signal) = worker_connection().await?;
    let version = version(COMMIT);
    let line = format!(
        "the worker serves the namespace {} of the server at {}; SIGTERM, SIGINT or SIGHUP stops \
         it; it is version {version}, works in {}, applies by `{} <instruction> <evidence>` and \
         verifies by `{} <instruction> <evidence>`{clause}",
        target.namespace,
        target.address,
        lines::working_directory(),
        apply.join(" "),
        verify.join(" ")
    );
    let programs = [
        ("--apply", apply[0].clone()),
        ("--verify", verify[0].clone()),
    ];
    let activities = Activities::new(apply, verify, holders);
    let begun = activities.begun();
    let stop = async move {
        signal.await;
        // The wait for a running command can last its attempt's limit.
        lines::say(&stops(begun()));
    };
    // The SDK's tuner asks for a supplier of each kind of task: a kind that a worker never takes
    // gets one slot, which stays free.
    let one = FixedSizeSlotSupplier::new(1);
    let runtime = Runtime::from_current_tokio(Default::default())
        .map_err(|e| format!("no worker runtime: {e}"))?;
    // A room takes workflow tasks and no activity, so it polls for none: a room whose run failed
    // has no open command to wait for and no poll that an attempt can reach.
    let options = WorkerOptions::new(TASK_QUEUE)
        .register_workflow::<TargetUpdate>()
        .map_err(|e| format!("the workflow did not register: {e}"))?
        // A named build id: without one the SDK checksums the whole executable at each start.
        .deployment_options(WorkerDeploymentOptions::from_build_id(version))
        // No run is kept between tasks (issue #122). A query's pass over a kept run hands the
        // workflow's code events ahead of their task, at the earlier task's time; with no kept
        // run that pass is thrown away and each task replays its history at the tasks' own times.
        .max_cached_workflows(0_usize)
        // A room polls for its next workflow task once its task is done (issue #155): the slot
        // frees as the room reports, ahead of the run's eviction, so a task taken in that moment
        // waits in the room for the eviction alone, and the others on the server.
        .tuner(
            TunerHolder::builder()
                .workflow_task_slot_supplier(one)
                .activity_task_slot_supplier(one)
                .local_activity_task_slot_supplier(one)
                .nexus_task_slot_supplier(one)
                .build(),
        )
        .build();
    // The activities' worker holds no run of a workflow, and takes each attempt by a poll: the
    // engine hands none to a room with the completion of the task that scheduled it.
    let activities = WorkerOptions::new(TASK_QUEUE)
        .register_activities(activities)
        // An activity heartbeats each interval, and the worker sends each heartbeat in that time.
        .max_heartbeat_throttle_interval(HEARTBEAT_INTERVAL)
        // Under this behavior the library keeps the error of a poll that the server refuses to
        // itself while the worker serves, and polls again behind a pause of up to 12 seconds:
        // the run of this worker does not fail over refused polls, and a poll that the server
        // takes again brings its task to code that runs it (issue #247). A stop is the
        // exception, for a refusal by a status that the library does not mark, such as
        // PERMISSION_DENIED: such a poll that ends behind the stop, or that stands in its pause
        // at it, hands its error over, and the run of this worker ends there. A refusal by
        // RESOURCE_EXHAUSTED, CANCELLED or DEADLINE_EXCEEDED, which the library marks for its
        // scaling of polls, is handed over at no time, and an error that the client retries
        // inside itself, such as UNAVAILABLE, does not reach the poller.
        .activity_task_poller_behavior(PollerBehavior::Autoscaling(
            AutoscalingOptions::builder()
                .minimum(1)
                .maximum(5)
                .initial(5)
                .build(),
        ))
        .deployment_options(options.deployment_options.clone())
        .tuner(
            TunerHolder::builder()
                .workflow_task_slot_supplier(one)
                .activity_task_slot_supplier(FixedSizeSlotSupplier::new(ACTIVITY_SLOTS))
                .local_activity_task_slot_supplier(one)
                .nexus_task_slot_supplier(one)
                .build(),
        )
        .build();
    // The allocation's worker names the same build and keeps no run between tasks either. It serves
    // one run, with the SDK's own slots: with a room's one slot a change's task would wait on the
    // server behind the run's reads, each of which shows that change at the time of the task before.
    let allocation = WorkerOptions::new(ALLOCATION_QUEUE)
        .register_workflow::<Allocation>()
        .map_err(|e| format!("the allocation did not register: {e}"))?
        .deployment_options(options.deployment_options.clone())
        .max_cached_workflows(options.max_cached_workflows)
        .build();
    let mut workers = Vec::new();
    for (n, options) in std::iter::repeat_n(options, ROOMS)
        .chain([activities])
        .enumerate()
    {
        // The SDK takes one room of a task queue on a connection, and the activities' worker has
        // one of its own as well.
        let client = match n {
            0 => client.clone(),
            _ => target.connect().await.map_err(|e| e.to_string())?,
        };
        let worker = Worker::new(&runtime, client, options);
        workers.push(worker.map_err(|e| format!("no worker: {e}"))?);
    }
    let allocation = Worker::new(&runtime, client, allocation);
    let allocation = allocation.map_err(|e| format!("no worker: {e}"))?;
    lines::say(&line);
    let until = Instant::now() + LINE_WAIT;
    let look = move || {
        let path = std::env::var_os("PATH");
        programs.map(|(flag, program)| unstartable(flag, &program, path.as_deref()))
    };
    for line in answered_in(LINE_WAIT, look).into_iter().flatten().flatten() {
        lines::say(&line);
    }
    lines::written(until.saturating_duration_since(Instant::now()));
    let halts: Vec<_> = workers.iter().map(Worker::shutdown_handle).collect();
    let (stop, failed) = (stop.shared(), std::cell::RefCell::new(None));
    let served = futures::future::join_all(workers.into_iter().map(|w| {
        let (stop, halts, failed) = (stop.clone(), &halts, &failed);
        async move {
            // A failed run of a room returns at once and stops the other rooms and the activities'
            // worker, which waits for its commands as at a signal. A failed run of the activities'
            // worker returns behind its own open commands, which hear no word of the engine
            // meanwhile, and the rooms serve until then. The process reports the first error once
            // all of them have ended.
            if let Err(e) = run_to_end(w, stop).await {
                failed.borrow_mut().get_or_insert(e);
                halts.iter().for_each(|halt| halt());
            }
        }
    }));
    let duties = served.map(|_| failed.take().map_or(Ok(()), Err));
    let end = allocation.shutdown_handle();
    let ran = both(duties, run_to_end(allocation, stop), end).await;
    Ok(worker_exit(ran))
}

/// What the worker's line at its start says of the holders file `file` that it was given.
fn resolves(file: Option<&Path>) -> String {
    match file {
        Some(file) => format!(
            ", and resolves an address by the holders file {}",
            file.display()
        ),
        None => ", and was given no holders file, so it resolves no address".to_owned(),
    }
}

/// What `look`, on a thread of its own, answers inside `limit`: none where it has not ended by
/// then, as at a mount that does not answer, or where the host refuses the thread. A look left
/// behind so says nothing later, and neither the worker nor its end waits for it.
fn answered_in<T: Send + 'static>(
    limit: Duration,
    look: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (told, answer) = std::sync::mpsc::sync_channel(1);
    let thread = std::thread::Builder::new().name("look".to_owned());
    let _ = thread.spawn(move || told.send(look()));
    answer.recv_timeout(limit).ok()
}

/// The worker's line at its start for the command of `flag` whose program `program` it finds at
/// no place where a start would look, `path` being the worker's `PATH`: at the program's own path
/// where it holds a `/`, else in each directory of `PATH`. None where a file stands there that the
/// worker may execute, and none for a word with no `/` where `PATH` is unset, since the start then
/// searches directories that the C library alone names. The look changes nothing:
/// each attempt's own start decides.
fn unstartable(flag: &str, program: &str, path: Option<&OsStr>) -> Option<String> {
    let startable = |file: &Path| {
        let executes = rustix::fs::access(file, rustix::fs::Access::EXEC_OK).is_ok();
        executes && fs::metadata(file).is_ok_and(|entry| entry.is_file())
    };
    let (found, place) = if program.contains('/') {
        (startable(Path::new(program)), "at that path")
    } else {
        let found = std::env::split_paths(path?).any(|dir| startable(&dir.join(program)));
        (found, "of that name in a directory of its PATH")
    };
    (!found).then(|| {
        format!(
            "the worker cannot start the program `{program}` of {flag}: it finds no file {place} \
             that it may execute; it serves on, and each run of that command fails until one stands"
        )
    })
}

/// The worker's line at the signal that stops it, by the count `begun` of the installs,
/// applications and reads that it has begun and not ended.
fn stops(begun: usize) -> String {
    if begun == 0 {
        return "the worker stops: it runs no command now, takes no new task but one that a poll \
                standing at the signal still hands it, and ends once the server has ended its \
                polls"
            .to_owned();
    }
    format!(
        "the worker stops: it polls for no new task, runs one that a poll standing at the signal \
         still hands it, and waits for the commands it runs, each of which it stops at its \
         attempt's limit of {} seconds",
        ACTIVITY_TIMEOUT.as_secs()
    )
}

/// Says how the worker ended, by its last line, and returns its status.
fn worker_exit(ran: Result<(), String>) -> ExitCode {
    lines::say(&match &ran {
        Ok(()) => "the worker has ended, at status 0: its polls are ended and each command it \
                   started has ended"
            .to_owned(),
        Err(why) => format!("the worker stopped: {why}"),
    });
    lines::written(LINE_WAIT);
    ExitCode::from(u8::from(ran.is_err()))
}

/// Why a worker's run failed, for its line: the library's message. The library names a run that
/// it holds no workflow for, as where a read reached one of a type that this build has not, in
/// the message's source alone, as its last word; that run stands ahead of the message.
fn why(error: &WorkerRunError) -> String {
    let source = std::error::Error::source(error).map(ToString::to_string);
    let run = source.as_deref().and_then(|source| {
        let (_, run) = source.rsplit_once(" for unknown workflow ")?;
        let id = |c: char| c.is_ascii_hexdigit() || c == '-';
        (run.len() == 36 && run.chars().all(id)).then_some(run)
    });
    let run = run.map_or(String::new(), |run| {
        format!(
            "a read reached run {run}, whose workflow this build cannot create; a worker of the \
             build that started that run serves it, and the engine names the run's workflow and \
             type: "
        )
    });
    format!("{run}{error}")
}

/// Runs `worker` to its own end or, once `stop` comes, through its drain. Not by the library's
/// `run_until`, which awaits an end that never comes behind a failed run: such a worker is asked
/// for its shutdown alone, so that it takes no task that nothing would run. A failed run's error
/// is [`why`].
async fn run_to_end(mut worker: Worker, stop: impl Future) -> Result<(), String> {
    let shut_down = worker.shutdown_handle();
    let drained = async {
        stop.await;
        shut_down();
        std::future::pending().await
    };
    let ended = tokio::select! { ended = worker.run() => ended, never = drained => never };
    ended.map_err(|e| {
        shut_down();
        why(&e)
    })
}

/// Runs the duties' worker and the allocation's to the end of both, and returns the duties' end,
/// behind which `end` stops the allocation's. A failure of the allocation's stops no duty: it is
/// said once its run has returned, among the worker's lines, as the stop is.
async fn both<E: std::fmt::Display>(
    duties: impl Future<Output = Result<(), E>>,
    allocation: impl Future<Output = Result<(), E>>,
    end: impl Fn(),
) -> Result<(), E> {
    let allocation = allocation.inspect_err(|e| {
        lines::say(&format!(
            "the worker serves the allocation no longer, and its duties on: {e}; a worker started \
             anew serves both"
        ));
    });
    tokio::join!(duties.inspect(|_| end()), allocation).0
}

/// How long the worker's first poll waits for the look at its commands' programs and the lines of
/// its start, and its end for its last
/// lines; it leaves a line that its stream has not taken by then.
const LINE_WAIT: Duration = Duration::from_secs(1);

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
/// caller to take a new `id` while the first update may be open: a new `id` is named behind a failed
/// result with the effect `absent` or none, for once that update has ended.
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
    let (standing, next) = standing.unzip();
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
    // A look that fails refuses ahead of any connection, as one of the id's runs does.
    let laid = refusal.is_none().then(|| request.standing_instruction());
    let laid = laid.transpose().map_err(|e| e.to_string())?.flatten();
    let refusal = refusal.or_else(|| {
        let laid = laid?;
        Some(Refusal::Files(format!(
            "{}: an instruction of this id stands beside the result, so this request starts \
             nothing",
            laid.display()
        )))
    });
    if let Some(refusal) = refusal {
        if let Some(moved) = moved_on(&request, &standing_of(&request)) {
            say(io::stderr(), &format!("factory-runtime: {moved}"));
        }
        // The connection and the look behind it end at one moment, so a server that stalls holds
        // no refusal: where no word came by then, the refusal has none of the update.
        let by = tokio::time::Instant::now() + REPLY_MARGIN;
        let connected = tokio::time::timeout_at(by, connect()).await;
        return Err(match (refusal, connected) {
            (Refusal::Files(refused), Ok(Ok((target, client)))) => {
                let held = heard(&client, &target, &request, by).await;
                later(refused, held.or(next.flatten()))
            }
            (Refusal::Files(refused), _) => later(refused, next.flatten()),
            (Refusal::Held(holder), Ok(Ok((_, client)))) => {
                let word = tokio::time::timeout_at(by, of_holder(&client, &holder)).await;
                held_elsewhere(&request, &holder, word.ok().flatten())
            }
            (Refusal::Held(holder), _) => held_elsewhere(&request, &holder, None),
        });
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
    // The request holds both deadlines, so the line says how long the owner has: a caller who
    // sends the answer by hand reads it ahead of the owner's instruction, which states the moment.
    let (laid, owner, successor) = match request.pair() {
        Some(pair) => (
            format!("at {}", request.instruction(&pair.owner).display()),
            pair.owner.as_str(),
            pair.successor.as_str(),
        ),
        None => (
            format!(
                "under {}, in the directory of the owner that a worker resolves for the \
                 request's address",
                request.assignments().display()
            ),
            "the owner",
            "the successor",
        ),
    };
    say(
        io::stderr(),
        &format!(
            "factory-runtime: request {id} started; it waits for its reply from a worker of the \
             namespace {}, and where the owner's instruction is laid, it stands {laid}; {owner} \
             answers inside {} seconds of the start (`duty_deadline_seconds`), behind which the \
             duty and an instruction of its own are {successor}'s, and the update ends at {} \
             seconds (`deadline_seconds`)",
            target.namespace,
            request.duty_deadline_seconds(),
            request.deadline_seconds(),
        ),
    );
    let end = handle.get_result(WorkflowGetResultOptions::default());
    let end = tokio::time::timeout_at(limit, end).await.ok();
    let end = end.map(|end| end.map(|_| ()));
    let history = handle.fetch_history(Default::default());
    // A read that fails, or gives no word in its bound, tells of no completed reply.
    let replied = completed_reply(REPLY_MARGIN, history.into_events());
    let replied = replied.map(|replied| replied == Some(true));
    report(&request, end, wait, replied, io::stderr()).await
}

/// A working value: how long `request` waits for the update's end behind the request's deadline,
/// and at the most for its one read of the update's history behind that wait.
const REPLY_MARGIN: Duration = Duration::from_secs(12);

/// Whether `code` states that the server refused a call, so that nothing of it was taken. Any
/// other leaves the call's outcome unknown: a transport or server fault can occur after the server
/// took the call.
fn states_refusal(code: Code) -> bool {
    let refused = [
        Code::InvalidArgument,
        Code::NotFound,
        Code::PermissionDenied,
        Code::Unauthenticated,
        Code::FailedPrecondition,
        Code::Unimplemented,
    ];
    refused.contains(&code)
}

/// Why the update of the request `id` did not start or may have started, by [`states_refusal`].
/// `None` is a start with no answer by the wait's limit.
fn unstarted(id: &str, error: Option<WorkflowStartError>) -> String {
    match error {
        Some(WorkflowStartError::Rpc(status)) if states_refusal(status.code()) => format!(
            "request {id}: the server refused its start: {}",
            status.code().description()
        ),
        Some(WorkflowStartError::PayloadConversion(_)) => {
            format!("request {id} did not start: it could not be encoded for the server")
        }
        Some(WorkflowStartError::Rpc(s)) if s.code() == Code::ResourceExhausted => format!(
            "request {id}: the server answered its start with ResourceExhausted, that it lacks \
             the resources for the start, and an earlier try may have started the update: a later \
             request of this file says how it stands"
        ),
        _ => format!(
            "request {id}: no answer from the server to its start, so it may have started: a \
             later request of this file says how it stands"
        ),
    }
}

/// The first word of a line at status 1 of `record`, `transfer`, `answer` and `request` that names
/// a request: which end the call met, and so which kind of step is next. The six are working
/// values of the contract (its part 6), and a line at status 3 takes none.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Word {
    /// The call's version is behind the record.
    Stale,
    /// The call's version is ahead of the record, or the duty takes no such call yet.
    Early,
    /// What the call asks stands already.
    Same,
    /// The update has ended, or its duty is closing.
    Ended,
    /// The namespace holds no update of the id.
    Unknown,
    /// The call cannot be taken as it is, and repeating it changes nothing.
    Invalid,
}

impl Word {
    fn name(self) -> &'static str {
        match self {
            Word::Stale => "stale",
            Word::Early => "early",
            Word::Same => "same",
            Word::Ended => "ended",
            Word::Unknown => "unknown",
            Word::Invalid => "invalid",
        }
    }
}

/// What a line at status 1 that names a request says behind `request <id>: `: its word, what
/// stands, and the next step.
#[derive(Debug, PartialEq)]
struct End {
    word: Word,
    stands: String,
    next: String,
}

impl End {
    fn new(word: Word, stands: impl Into<String>, next: impl Into<String>) -> End {
        End {
            word,
            stands: stands.into(),
            next: next.into(),
        }
    }

    /// The line of a call over the request `id` that so ends.
    fn line(&self, id: &str) -> String {
        let End { word, stands, next } = self;
        format!("request {id}: {}: {stands}; {next}", word.name())
    }
}

/// The status of `request` where the update's outcome is not known yet.
const NO_OUTCOME: u8 = 3;

/// What `request` says of the update of `request` at the end of its wait of `wait`, from what
/// stands at the result's path and the server's word, with none of the server's words: `end` is
/// `None` where the wait reached its limit, and an error that is no end of the update is a
/// failure to observe it. Behind the update's reply, the result of the request's own id gives the
/// line and the status, 0 where it reads `completed` and 1 where it reads `failed`, behind which
/// it names on `err`, its standard error, where the failed stage's files stand, and behind a
/// completed one the line of [`moved_on`]; with no such result it
/// says what stands there as its error, which ends it at `NO_OUTCOME`. Behind an end with no reply
/// it takes no result, and says how the update ended, by [`unreplied`]. Where the wait saw no end
/// by its limit, or the server gave no answer to the wait, a result of the id can be that of
/// another namespace's update of the same file, so where one stands it asks `replied` once: a
/// reply completes only where the path holds its own result, which then gives the lines, one more
/// on the unseen end, and the status. Else it ends at `NO_OUTCOME` and starts nothing again.
async fn report(
    request: &Request,
    end: Option<Result<(), WorkflowGetResultError>>,
    wait: Duration,
    replied: impl Future<Output = bool>,
    mut err: impl Write,
) -> Result<ExitCode, String> {
    let (id, path, seconds) = (request.id(), request.result().display(), wait.as_secs());
    let record =
        format!("`factory-runtime record --request {id} --out <file>` shows how it stands");
    let standing = standing_of(request);
    let own = matches!(standing, Standing::Own(_));
    // An end whose payload cannot be read was seen all the same.
    use WorkflowGetResultError::{NotFound, Other, Rpc};
    let unseen = matches!(end, None | Some(Err(NotFound(_) | Rpc(_) | Other(_))));
    let replied = own && unseen && replied.await;
    let stands = match own {
        true => format!(
            "a result of this id stands at {path}, and no completed reply of this update was read \
             at the engine, so it is not taken as this run's"
        ),
        false => standing.open(request),
    };
    // Behind either end that the wait did not see, the one command that asks the engine alone.
    let step = || {
        let shows = "shows, with no worker, what the update waits on and when a worker of the \
                     namespace last polled";
        let line = format!("request {id}: `factory-runtime updates --prefix {id}` {shows}");
        say(io::stderr(), &format!("factory-runtime: {line}"));
        Ok(ExitCode::from(NO_OUTCOME))
    };
    match end {
        None if !replied => {
            let next = format!("; {record}");
            let next = if own { next.as_str() } else { "" };
            say(
                io::stdout(),
                &format!(
                    "request {id}: started, and it may still be running: its end was not seen \
                     inside its wait of {seconds} seconds; {stands}{next}"
                ),
            );
            step()
        }
        Some(Err(_)) if unseen && !replied => {
            say(
                io::stdout(),
                &format!(
                    "request {id}: started, and it may still be running: the wait for its end got \
                     no word of it from the server; {record}, and {stands}"
                ),
            );
            step()
        }
        ended => {
            let taken = replied || matches!(ended, Some(Ok(())));
            let line = match own && !taken {
                true => {
                    format!("ended, and the result of this id at {path} is not taken as this run's")
                }
                false => standing.ended(request),
            };
            let line = format!("request {id}: {line}");
            let moved = taken.then(|| moved_on(request, &standing)).flatten();
            let (code, failed) = match standing {
                Standing::Own(result) if taken => match result.outcome {
                    Outcome::Completed => (ExitCode::SUCCESS, None),
                    Outcome::Failed(stage) => (ExitCode::FAILURE, Some((stage, result.effect))),
                },
                _ => {
                    let end = ended.and_then(Result::err);
                    let unreplied = end.and_then(|end| unreplied(id, &end));
                    return Err(line + &unreplied.unwrap_or_default());
                }
            };
            say(io::stdout(), &line);
            if let Some(moved) = moved {
                say(&mut err, &format!("factory-runtime: {moved}"));
            }
            // Each line behind a failed result opens as that result's does.
            let word = failed.map_or("", |_| "ended: ");
            if let Some((stage, effect)) = failed {
                say(
                    &mut err,
                    &format!(
                        "factory-runtime: request {id}: {word}{}",
                        reasons(request, stage, effect)
                    ),
                );
            }
            if replied {
                let unseen = match ended {
                    None => {
                        format!("had not closed the update inside the wait of {seconds} seconds")
                    }
                    _ => "gave the wait for the update's end no word of it".to_owned(),
                };
                let why = "its reply has completed there, so the status is its result's";
                let line = format!("request {id}: {word}the engine {unseen}; {why}, and {record}");
                say(&mut err, &format!("factory-runtime: {line}"));
            }
            Ok(code)
        }
    }
}

/// The line of a `request` beside its own completed result, `standing`, whose `answered_by` is
/// another name than the request's `owner`: the duty moved on, by its deadline or a transfer. A
/// request that names no owner has no such line, since a worker resolves its owner.
fn moved_on(request: &Request, standing: &Standing) -> Option<String> {
    let (id, owner) = (request.id(), &request.pair()?.owner);
    let by = match standing {
        Standing::Own(result) if result.outcome == Outcome::Completed => &result.answered_by,
        _ => &None,
    };
    let by = by.as_ref().filter(|by| *by != owner)?;
    Some(format!(
        "request {id}: {}'s answer counted, and the request's owner is {owner}, so the duty moved \
         on; `factory-runtime record --request {id} --out -` shows each version with its cause",
        shown(by)
    ))
}

/// Whether the history that `read` gives inside `bound` holds the update's reply as completed, or
/// none where the read fails or gives no word by then.
async fn completed_reply(
    bound: Duration,
    read: impl Future<Output = Result<Vec<HistoryEvent>, WorkflowInteractionError>>,
) -> Option<bool> {
    let read = tokio::time::timeout(bound, read).await.ok()?;
    read.ok().map(|events| reply_completed(&events))
}

/// Whether `events`, a history, hold an end as completed whose schedule names the reply's activity.
fn reply_completed(events: &[HistoryEvent]) -> bool {
    let reply = ActivityDefinition::name(&Activities::reply);
    let named = |event: &&HistoryEvent| {
        matches!(&event.attributes, Some(Attributes::ActivityTaskScheduledEventAttributes(of))
            if of.activity_type.as_ref().is_some_and(|kind| kind.name == reply))
    };
    events.iter().filter(named).any(|scheduled| {
        events.iter().any(|event| {
            matches!(&event.attributes, Some(Attributes::ActivityTaskCompletedEventAttributes(of))
                if of.scheduled_event_id == scheduled.event_id)
        })
    })
}

/// What the line of `request` says behind an update that the engine ended with no reply, by
/// `end`: how it ended, with a failure's cause; that a result need not stand at the result's
/// path; and the record, which shows what the update did to the target. The innermost cause of a
/// failure is the runtime's own word on it, as the reply's writing names its path and the
/// system's error; each control character of it is escaped.
fn unreplied(id: &str, end: &WorkflowGetResultError) -> Option<String> {
    let how = match end {
        WorkflowGetResultError::Terminated { .. } => "terminated".to_owned(),
        WorkflowGetResultError::Cancelled { .. } => "cancelled".to_owned(),
        WorkflowGetResultError::TimedOut => "timed out".to_owned(),
        WorkflowGetResultError::PayloadConversion(_) => "its details cannot be read".to_owned(),
        WorkflowGetResultError::Failed(failed) => {
            let causes = || std::iter::successors(Some(&**failed), |failure| failure.cause());
            // Only the reply's activity fails an update; one that a reader refuses holds none.
            let replied = causes().any(|cause| matches!(cause, IncomingError::Activity(_)));
            let how = if replied {
                "its reply's attempts failed"
            } else {
                "failed"
            };
            let cause = causes().last().map(ToString::to_string);
            format!("{how}: {}", shown(&cause.unwrap_or_default()))
        }
        _ => return None,
    };
    Some(format!(
        "; the engine ended this update with no reply ({how}); a result need not stand there, and \
         `factory-runtime record --request {id} --out <file>` shows what the update did"
    ))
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
    /// How an update that ended stands: its result's line, a failed one's behind the word that a
    /// line at status 1 opens with, or that it has none.
    fn ended(&self, request: &Request) -> String {
        let path = request.result().display();
        match self {
            Standing::Own(result) => match result.outcome {
                Outcome::Completed => format!("completed; result {path}"),
                Outcome::Failed(stage) => {
                    let failed = failed_at(stage, result.effect);
                    format!("{}: {failed}; read the result {path}", Word::Ended.name())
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

/// The failed stage of a result with the effect it states, where it states one.
fn failed_at(stage: Stage, effect: Option<Effect>) -> String {
    let effect = effect.map(|effect| format!(", effect {}", effect.name()));
    format!("failed at {}{}", stage.name(), effect.unwrap_or_default())
}

/// What the server's word on the update of the request's id adds to a refusal that the files
/// made: that it is open, with where its result stands or will stand, or how it ended where no
/// result of its own stands, which the refusal's line tells already where one does, in the words
/// of [`added`].
/// `heard` returns `None` where the server gives no word of how the update stands by `by`, or one
/// that tells neither.
async fn heard(
    client: &Client,
    target: &Target,
    request: &Request,
    by: tokio::time::Instant,
) -> Option<String> {
    let (described, named) = word(client, target, request.id(), by).await;
    added(open(&described?)?, named.as_deref(), request)
}

/// The words that [`heard`] adds for an update that is `open` or has ended. Where `named`, the
/// path that the update's own request named, is another than this file's as both are written, or
/// the server gave none and no result of the update's own stands at this file's, what stands at
/// this file's path tells nothing of that update, and the words are those of [`refused`].
fn added(open: bool, named: Option<&Path>, request: &Request) -> Option<String> {
    let (standing, own) = (standing_of(request), request.result().as_os_str());
    let elsewhere = match named {
        Some(path) => path.as_os_str() != own,
        None => !matches!(standing, Standing::Own(_)),
    };
    if elsewhere {
        return Some(if open {
            let stands = named.map_or_else(|| stands(request.result()), will_stand);
            format!("the update of this id is open, and {stands}")
        } else {
            format!("the update of this id has ended; {}", stood(named))
        });
    }
    match (open, &standing) {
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
    let handle = client.get_workflow_handle::<TargetUpdate>(holder);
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

/// The refusal `refused` of a later request of a file, with `held` behind it where one stands.
fn later(refused: String, held: Option<String>) -> String {
    match held {
        Some(held) => format!("{refused}; {held}"),
        None => refused,
    }
}

/// `standing` formats the refusal for an occupied result path. The caller sets `readable` for a
/// regular file; when it reads by [`UpdateResult::read`], inside the bound of a result's text,
/// as the result of the request's own id, the refusal says how that update ended. Behind a failed
/// result, `applied` and `unread` add what the target holds or can hold, and [`READ`]. The
/// second value is the step to a further update, which the caller adds where the server says nothing.
fn standing(path: &Path, readable: bool, file: &Path, id: &str) -> (String, Option<String>) {
    let earlier = readable
        .then(|| UpdateResult::read(path).ok())
        .flatten()
        .filter(|result| result.id == id);
    let (ended, next) = match earlier.map(|result| (result.outcome, result.effect)) {
        Some((Outcome::Completed, _)) => ("completed".to_owned(), None),
        Some((Outcome::Failed(stage), effect)) => {
            let failed = failed_at(stage, effect);
            let next = format!(
                "an id serves one update and the runtime replaces no result: once the update of \
                 this id has ended, a further update of the change takes a new `id` in {}, and \
                 another `result` there or this one moved away",
                file.display()
            );
            match effect {
                Some(Effect::Applied) => (failed + ": the target holds the change" + READ, None),
                Some(Effect::Unread) => (
                    format!(
                        "{failed}: the target can hold the change, whole or in part, and can \
                         still change while an applier of that update runs{READ}"
                    ),
                    None,
                ),
                Some(Effect::Absent) | None => (failed, Some(next)),
            }
        }
        None => {
            let refused = format!(
                "{}: a file stands at the result's path, and the runtime replaces no result: move \
                 it away, or name another `result` in {}",
                path.display(),
                file.display()
            );
            return (refused, None);
        }
    };
    let refused = format!(
        "{}: a file stands at the result's path: the result of request {id}, which {ended}",
        path.display()
    );
    (refused, next)
}

/// The refusal of a request whose id the namespace has seen. The server refuses the start alike
/// for an open update and an ended one, so [`word`] asks which, inside `REPLY_MARGIN`;
/// where it gets no answer in that time, the refusal says open or ended.
async fn seen(client: &Client, target: &Target, request: &Request) -> String {
    let id = request.id();
    let by = tokio::time::Instant::now() + REPLY_MARGIN;
    let (reply, named) = word(client, target, id, by).await;
    let named = named.as_deref();
    refused(
        &target.namespace,
        id,
        request.result(),
        reply.as_ref(),
        named,
    )
}

/// The server's word on the update of `id`, by two questions asked at once, each answered by `by`
/// or passed over: how it stands, and the result's path that its own request named.
async fn word(
    client: &Client,
    target: &Target,
    id: &str,
    by: tokio::time::Instant,
) -> (Option<DescribeWorkflowExecutionResponse>, Option<PathBuf>) {
    let handle = client.get_workflow_handle::<TargetUpdate>(id);
    let described = handle.describe(WorkflowDescribeOptions::default());
    let (described, named) = both_by(by, described, named(client, target, id)).await;
    let described = described.and_then(Result::ok);
    (
        described.map(WorkflowExecutionDescription::into_raw),
        named.flatten(),
    )
}

/// The answers to two questions asked at once, each its own by `by` and `None` behind it, so a
/// question that the server leaves open holds back neither the other's answer nor the command.
async fn both_by<A, B>(
    by: tokio::time::Instant,
    first: impl std::future::Future<Output = A>,
    second: impl std::future::Future<Output = B>,
) -> (Option<A>, Option<B>) {
    let (first, second) = tokio::join!(
        tokio::time::timeout_at(by, first),
        tokio::time::timeout_at(by, second),
    );
    (first.ok(), second.ok())
}

/// The result's path that the update of `id` named in its own request: the input of its workflow
/// run holds the request's file or, for a duty that a resume took up, the record that carries it.
/// `None` where the server gives no such input.
async fn named(client: &Client, target: &Target, id: &str) -> Option<PathBuf> {
    let input = input_of(client, target, id).await?;
    started_from(&input.payloads.first()?.data, id)
}

/// Whether the workflow run of the update of `id` started from a carried record, by the server's
/// word ahead of `by`, read as the worker reads a start; with no word of it, it did not.
async fn carried(client: &Client, target: &Target, id: &str, by: tokio::time::Instant) -> bool {
    let input = tokio::time::timeout_at(by, input_of(client, target, id)).await;
    let input = input.ok().flatten().map(|input| Input::of(&input));
    matches!(input, Some(Ok(Input::Carried)))
}

/// What the workflow run of the update of `id` started from, which the first event of its history
/// holds. `None` where the server gives no such event.
async fn input_of(client: &Client, target: &Target, id: &str) -> Option<RawValue> {
    let asked = GetWorkflowExecutionHistoryRequest {
        namespace: target.namespace.clone(),
        execution: Some(WorkflowExecution {
            workflow_id: id.to_owned(),
            run_id: String::new(),
        }),
        maximum_page_size: 1,
        ..Default::default()
    };
    let answered = client
        .clone()
        .get_workflow_execution_history(tonic::Request::new(asked))
        .await
        .ok()?;
    let first = answered.into_inner().history?.events.into_iter().next()?;
    match first.attributes? {
        Attributes::WorkflowExecutionStartedEventAttributes(started) => {
            Some(RawValue::new(started.input?.payloads))
        }
        _ => None,
    }
}

/// The `result` of the request that `input` holds, the JSON of a start's request file or of a
/// resume's record, where the start's one reader takes it as a request of `id`: the bytes come
/// from outside the process.
fn started_from(input: &[u8], id: &str) -> Option<PathBuf> {
    let request = Input::request(input)?;
    (request.id() == id).then(|| request.result().to_owned())
}

/// The line of that refusal for the server's `reply` to the question, and for none: open,
/// ended, or open or ended where the reply tells neither. `result` is the path the file names,
/// and `named` the one that the update's own request named, where the server gave it: the line
/// then names that path alone.
fn refused(
    namespace: &str,
    id: &str,
    result: &Path,
    reply: Option<&DescribeWorkflowExecutionResponse>,
    named: Option<&Path>,
) -> String {
    let refused = format!("request {id} did not start: the namespace {namespace} holds");
    let stands = named.map_or_else(|| stands(result), will_stand);
    match reply.and_then(open) {
        Some(true) => {
            format!("{refused} an open update of this id, and an id serves one update; {stands}")
        }
        Some(false) => format!(
            "{refused} an update of this id that has ended, and an id serves one update; {}",
            stood(named)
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

/// Where the result of an open update will stand, whose own request named `path`. The path comes
/// from the server, so no control character of it reaches the terminal.
fn will_stand(path: &Path) -> String {
    let path = shown(&path.display().to_string());
    format!("its result will stand at {path}, the result's path that its own request named")
}

/// Where the result of an ended update stands, where it wrote one, by the path that its own
/// request named, where the server gave that; escaped as [`will_stand`] escapes it.
fn stood(named: Option<&Path>) -> String {
    let named = named.map(|path| shown(&path.display().to_string()) + ", ");
    format!(
        "where it wrote a result, that result stands at {}the `result` of the file it was started \
         from",
        named.unwrap_or_default()
    )
}

/// Where the result of an open update will stand, where the server gave no request of its own.
/// The command knows the id, and of the path that the update's own request named only what this
/// file reads now: `result`.
fn stands(result: &Path) -> String {
    format!(
        "its result will stand at the result's path that its own request named, which is {} \
         where that update was started from this file and the file has not changed since",
        result.display()
    )
}

/// Where the files of an update that failed at `stage` stand, since the result names the stage
/// alone. A failed assignment can leave no instruction, and its line does not say that no answer
/// counted: a transfer behind a counted answer in one task leaves that answer `counted` in the
/// record with no application started. A failed application or
/// verification no evidence, and no file of a run that a deadline or a transfer left open says
/// so, so the line behind those two names the record, whose actions say how each run ended.
fn reasons(request: &Request, stage: Stage, effect: Option<Effect>) -> String {
    let read = effect.map_or("", |e| if e == Effect::Absent { "" } else { READ });
    let wrote = |stages: &str| {
        format!(
            "the files that the runs of {stages} wrote, their instructions, their output and any \
             evidence, stand under {}; `factory-runtime record --request {} --out <file>` shows \
             how each run ended, one that the request's deadline or a transfer left open among \
             them{read}",
            request.runs().display(),
            request.id()
        )
    };
    match stage {
        Stage::Assignment => {
            let cause = match request.pair() {
                Some(pair) => format!(
                    "no application started under a counted answer in the name of {} or of {} \
                     inside the request's deadlines",
                    pair.owner, pair.successor
                ),
                None => "no application started under a counted answer of a holder that a worker \
                         resolved for the request's address inside the request's deadlines, no \
                         holder was resolved for it"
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
/// the update of the request `id`, and ends by what the duty's record made of it: at 0 where it
/// counted, at 1 where it was refused, with the reason's word and next step by [`step_of`], and at
/// 3 where its verdict was not read. The answer goes under a signal request of this call's own, by
/// which it waits up to `RECORD_TIMEOUT` for the workflow task that judged it, [`judging`]; then it
/// reads the record once, by [`record_query`], and takes the verdict of this answer's own entry,
/// [`verdict_of`]. A name that no holder can have, by its length or its form, and the version 0 are
/// refused ahead of the connection, since the record counts no such answer. Behind a not-found it
/// asks the engine how the update stands, [`ask_end`], and ends as [`undelivered`] says. A call
/// that failed with no word of whether the server took the answer, [`may_have_gone`], is followed by
/// the same look for its signal, and ends by the verdict where the history holds it, else at 3.
async fn answer(id: &str, name: &str, authority: Option<u64>) -> Result<ExitCode, String> {
    check_id("id", id).map_err(|e| format!("--request: {e}"))?;
    if let Some(long) = overlong(name) {
        return Err(format!("--as: {long}"));
    }
    check_id("as", name).map_err(|e| format!("--as: {e}"))?;
    if authority == Some(0) {
        return Err(
            "--authority: field `authority`: expected a version of 1 or above, found 0".into(),
        );
    }
    let (target, client) = connect().await?;
    let call = workflow::token();
    let sent = workflow::answer(&client, id, name.to_owned(), authority, call.clone()).await;
    let lost = match sent {
        Ok(()) => None,
        Err(e) if may_have_gone(&e) => Some(e),
        Err(e) => {
            let standing = match &e {
                WorkflowInteractionError::NotFound(_) => {
                    Some(ask_end(&client, id, RECORD_TIMEOUT).await)
                }
                _ => None,
            };
            return Err(undelivered(id, &target.namespace, &e, standing.as_ref()));
        }
    };
    let answered = Answered {
        id,
        name,
        authority,
        target: &target,
    };
    let seen = Cell::new(false);
    let read = workflow::judged(&client, id, &call, &seen);
    Ok(tell(match judging(RECORD_TIMEOUT, read).await {
        Err(unjudged) => answered.unjudged(unjudged, lost.as_ref().filter(|_| !seen.get())),
        Ok(judged) => {
            let text = came(record_query(&client, id).await);
            answered.judged(&judged, text)
        }
    }))
}

/// What the same command does behind an answer whose verdict was not read.
const SECOND: &str = "the same command again sends a second answer";

/// Why no workflow task that judged an answer was read: the history shows the answer and the update's
/// close with none, or none was seen in the wait, with why.
#[derive(Debug, PartialEq)]
enum Unjudged {
    Closed,
    Unseen(String),
}

/// The task that `read` finds behind an answer, inside `bound`.
async fn judging(
    bound: Duration,
    read: impl Future<Output = Result<Option<Sent>, WorkflowInteractionError>>,
) -> Result<Sent, Unjudged> {
    match tokio::time::timeout(bound, read).await {
        Ok(Ok(judged)) => judged.ok_or(Unjudged::Closed),
        Ok(Err(e)) => Err(Unjudged::Unseen(format!(" ({})", shown(&e.to_string())))),
        Err(_) => Err(Unjudged::Unseen(format!(" in {bound:?}"))),
    }
}

/// An answer that the server of `target` took. Its lines name the server and the namespace, since
/// an id serves one update in each namespace: behind a resume the installation that the duty left
/// takes the same words, and no worker judges them there.
struct Answered<'a> {
    id: &'a str,
    name: &'a str,
    authority: Option<u64>,
    target: &'a Target,
}

impl Answered<'_> {
    /// The installation that took the answer.
    fn place(&self) -> String {
        let Target { address, namespace } = self.target;
        format!("in the namespace {namespace} of the server at {address}")
    }

    /// The command that reads the update's record.
    fn record(&self) -> String {
        format!("`factory-runtime record --request {} --out -`", self.id)
    }

    /// The end at status 3 of an answer whose verdict was not read, with `why`. Its line gives the
    /// same command as no next step: that sends a second answer.
    fn unread(&self, why: String) -> Told {
        let (name, place) = (self.name, self.place());
        let line = format!("the answer of {name} was taken {place}, and {why}; {SECOND}");
        Told::unknown(self.id, line)
    }

    /// The end of an answer behind which no task that judged it was read. `lost` is the error of a call
    /// that left open whether the server took the answer, where the history showed no answer of it.
    fn unjudged(&self, unjudged: Unjudged, lost: Option<&WorkflowInteractionError>) -> Told {
        let (record, name, place) = (self.record(), self.name, self.place());
        if let Some(e) = lost {
            let line = format!(
                "the call of the answer of {name} {place} failed ({}), and no answer of this call was \
                 read in the update's history by then: the server can still have taken it, and \
                 {record} shows an answer under `answers` once a task has read it, while its absence \
                 there does not show that the server did not take it; {SECOND}",
                shown(&e.to_string())
            );
            return Told::unknown(self.id, line);
        }
        self.unread(match unjudged {
            Unjudged::Unseen(why) => format!(
                "no completed workflow task behind it was read{why}: the engine holds the answer, \
                 and {record}, once a worker of the namespace runs, shows its verdict under \
                 `answers`"
            ),
            Unjudged::Closed => format!(
                "the engine ended the update with no workflow task that read it, so it counted for \
                 nothing: {record}, once a worker of the namespace runs, shows the update as its \
                 last task left it"
            ),
        })
    }

    /// The end of the answer in the task `judged`, by the read-out `text` or why none came.
    fn judged(&self, judged: &Sent, text: Result<String, Unread>) -> Told {
        let (id, name, record, place) = (self.id, self.name, self.record(), self.place());
        let at = rfc3339(judged.at);
        let unread = |why: String| self.unread(format!("the task of {at} judged it, and {why}"));
        let read = text.and_then(|text| {
            verdict_of(&text, judged)
                .map_err(|e| Unread::Nothing(format!("the record does not read: {e}")))
        });
        let told = |status, line| Told {
            status,
            out: status == 0,
            line,
        };
        match read {
            Ok(Verdict::Counted) => {
                let first = "the first version that it held";
                let version = self.authority.map_or(first.into(), |n| format!("version {n}"));
                let line = format!("request {id}: the answer of {name} counted at {version} {place}");
                told(0, line)
            }
            Ok(Verdict::Refused(reason, stands)) => {
                let reason = shown(&reason);
                let (word, why, next) = step_of(&reason, stands.as_ref());
                let stands = format!("the answer of {name} did not count {place}: {why}");
                Told::refused(id, &End::new(word, stands, next))
            }
            Ok(Verdict::Dropped(counts)) => {
                let count = |(name, count): &(Option<String>, u64)| match name {
                    Some(name) => format!("{count} in the name of {}", shown(name)),
                    None => format!("{count} in all others"),
                };
                let counts: Vec<_> = counts.iter().map(count).collect();
                let line = format!(
                    "request {id}: the answer of {name} did not count {place}: the task of {at} \
                     refused it, and later refusals pushed its entry, with the reason, out of the \
                     last {KEPT} of its group, where the record counts of refused answers {}; \
                     {record} shows the last of each group",
                    counts.join(" and ")
                );
                told(1, line)
            }
            Ok(Verdict::Shared) => unread(format!(
                "another task of the update started in the same millisecond and read an equal answer, \
                 so the record's entries of that moment cannot be told apart: {record} shows the \
                 entries under `answers`"
            )),
            Ok(Verdict::LeftOut) => unread(format!(
                "the read-out under its cap left entries of `answers` out, and this answer's of that \
                 moment can be among them, so its verdict cannot be read there: {record} shows `open` \
                 and `result`, which a read-out holds whole at any size, and `actions` beside them, \
                 and part 11 of the contract says how each reads"
            )),
            Ok(Verdict::Elsewhere) => unread(format!(
                "the record holds no entry of it at that moment, as in an update that began under a \
                 build which gives a task no time of its own: {record} shows the entries under \
                 `answers`"
            )),
            Ok(Verdict::Crowded) => unread(format!(
                "answers that came behind that task stand at its time in the record and can have \
                 pushed its entry out, so its verdict cannot be told from theirs: {record} shows the \
                 entries under `answers`"
            )),
            Err(Unread::Carried) => unread(format!("no record came: {CARRIED}")),
            Err(Unread::Refused(why)) => unread(format!(
                "no record came: {why}: {record} is refused alike and shows no verdict"
            )),
            Err(Unread::Absent) => unread(
                "no record came: the namespace holds no update of this id any longer".to_owned(),
            ),
            Err(Unread::Nothing(why)) => unread(format!(
                "its verdict was not read ({why}): {record}, once a worker of the namespace runs, \
                 shows it under `answers`"
            )),
        }
    }
}

/// The word, what stands and the next step of an answer that the record refused for `reason`, whose
/// forms are those of the record's own step; an answer of no form gives any other. `former` is the
/// version that stands, given for a name that held an earlier one: such a name's answer to a duty that
/// another holds is stale, and its step says what moved the duty, by [`moved_by`].
fn step_of<'a>(reason: &'a str, former: Option<&LastVersion>) -> (Word, &'a str, String) {
    let versions = reason
        .strip_prefix("the answer names version ")
        .and_then(|rest| rest.split_once(", and the duty stands at version "))
        .and_then(|(named, stands)| {
            Some((named.parse::<u64>().ok()?, stands.parse::<u64>().ok()?))
        });
    if let Some((named, stands)) = versions {
        let word = if named < stands {
            Word::Stale
        } else {
            Word::Early
        };
        let next = format!("answer under version {stands}, the one that stands");
        return (word, reason, next);
    }
    let opens = |with: &str| reason.starts_with(with);
    let (word, next) = match reason {
        "the duty is closed" => (Word::Ended, "read the result or the record"),
        "the duty is unassigned" => (Word::Early, "answer once the duty has a holder"),
        "an answer counted already" => (Word::Same, "nothing is owed"),
        // This reason states its next step itself.
        _ if opens("the install of version ") => {
            let (why, next) = reason
                .split_once("; ")
                .unwrap_or((reason, "read the record"));
            return (Word::Early, why, next.to_owned());
        }
        _ if opens("the duty moves to version ") => (
            Word::Early,
            "answer once the instruction of that version stands",
        ),
        _ if opens("the duty resumes at version ") => (
            Word::Early,
            "answer once a read has stated the target's change",
        ),
        _ if opens("the answer names no version, ") => {
            (Word::Stale, "name the version that is held now")
        }
        _ if opens("the duty is ") => match former {
            Some(stands) => return (Word::Stale, reason, moved_by(stands)),
            None => (
                Word::Invalid,
                "the holder answers, or a transfer gives this name the duty",
            ),
        },
        _ => (Word::Invalid, "the same answer is refused alike"),
    };
    (word, reason, next.to_owned())
}

/// The next step of a former holder's answer: what moved the duty to the version that stands, and when.
/// The record's reason says what the task that judged the answer found; this step is told from the
/// read-out's last version, which can be later than that task, as behind a further transfer or the
/// close.
fn moved_by(stands: &LastVersion) -> String {
    let at = rfc3339(stands.at);
    let by = match stands.cause {
        "deadline" => "the duty's deadline handed it to",
        "resume" => "a resume took it up for",
        _ => "a transfer gave it to",
    };
    match &stands.holder {
        Some(holder) => {
            let holder = shown(holder);
            format!(
                "{by} {holder} at {at}, so {holder} answers, or a transfer gives this name the duty"
            )
        }
        None => format!(
            "the duty closed at {at}, so nobody answers, and the result or the record says how it ended"
        ),
    }
}

/// Whether the call's error `e` leaves open that the server took the answer: it is no not-found and
/// no other code of [`states_refusal`].
fn may_have_gone(e: &WorkflowInteractionError) -> bool {
    match e {
        WorkflowInteractionError::NotFound(_) => false,
        WorkflowInteractionError::Rpc(status) => !states_refusal(status.code()),
        _ => true,
    }
}

/// The line of an answer that the call's error `e`, none of [`may_have_gone`], kept from the update:
/// by [`gone`] where the
/// server found no open update of the id and the engine then gave `standing`, and with the
/// server's message where it refused the call's arguments, as at its bound of an update's
/// signals, or refused the call by another code of [`states_refusal`]. A not-found with no word of
/// the engine leaves open whether the update has ended, so its line takes none of the six words, and
/// that of a call refused by another code takes none either.
fn undelivered(
    id: &str,
    namespace: &str,
    e: &WorkflowInteractionError,
    standing: Option<&UpdateStanding>,
) -> String {
    let done = "no answer was delivered";
    match (e, standing) {
        (WorkflowInteractionError::Rpc(s), _) if s.code() == Code::InvalidArgument => {
            let stands = format!("the server refused the answer ({})", told(s));
            End::new(Word::Invalid, stands, REFUSED_ALIKE).line(id)
        }
        (_, Some(standing)) => match (gone(namespace, standing, done), standing) {
            (Some(end), _) => end.line(id),
            (None, UpdateStanding::Open) => {
                format!("{done} to request {id}: {}", opened(namespace))
            }
            _ => format!(
                "{done} to request {id}: the namespace {namespace} holds no open update of this \
                 id; it has not started there, or it has ended; {ASK_AGAIN}"
            ),
        },
        (e, None) => format!(
            "{done} to request {id}: the server refused it ({}), and nothing was delivered; the \
             same answer again once what the server names is settled",
            match e {
                WorkflowInteractionError::Rpc(s) => told(s),
                e => shown(&e.to_string()),
            }
        ),
    }
}

/// The next step of a call whose not-found the engine gave no word of the update behind.
const ASK_AGAIN: &str =
    "the same command again asks again, and `factory-runtime updates` shows whether the namespace \
     holds the update";

/// What a call says whose not-found stands beside the engine's word of an open update, as where the
/// request started between the two.
fn opened(namespace: &str) -> String {
    format!(
        "the call found no open update of this id in the namespace {namespace}, and the engine \
         reports one open now; the same command again reaches it"
    )
}

/// The end of a call that met no open update of its request, by how the engine holds the update,
/// with `done`, what the call came to: ended by its reply or with none, ended by the engine, or
/// none of the id in `namespace`. It is `None` where the engine gave no word, or that of an open
/// update.
fn gone(namespace: &str, standing: &UpdateStanding, done: &str) -> Option<End> {
    let (word, stands, next) = match standing {
        UpdateStanding::Completed(Some(true)) => (
            Word::Ended,
            "the update has ended by its reply".to_owned(),
            "read its result at the path its request named, or its record",
        ),
        UpdateStanding::Completed(Some(false)) => (
            Word::Ended,
            "the update has ended with no reply and no result".to_owned(),
            "read its record, which a running worker of the namespace returns",
        ),
        UpdateStanding::Completed(None) => (
            Word::Ended,
            "the update has ended".to_owned(),
            "read its record, which a running worker of the namespace returns",
        ),
        UpdateStanding::Ended { how, at } => (
            Word::Ended,
            engine_ended(how, *at),
            "read its record, which a running worker of the namespace returns",
        ),
        UpdateStanding::Absent => (
            Word::Unknown,
            format!("the namespace {namespace} holds no update of this id"),
            "hold the id and TEMPORAL_NAMESPACE against those that its request started with",
        ),
        UpdateStanding::Open | UpdateStanding::NoWord(_) => return None,
    };
    Some(End::new(word, format!("{stands}, and {done}"), next))
}

/// Hands the duty of the request `id` to `to` where it stands at the version `expect`, by one
/// update whose id is made of the two, so the same command again returns the first outcome. Each
/// call sends a token of its own in the update's input, and an outcome that carries another
/// call's token is that call's, replayed: its line reads in the past tense behind the mark
/// `replayed`. It ends at 0 where the record took the next version and its holder, with a line on
/// standard output that names the record's state and whether an instruction is laid for the
/// holder. It ends at 1 with the one-line reason where the update refused it, naming the version
/// it was judged at; where the namespace holds no open update of the id, saying by the engine's
/// word, [`ask_end`], whether the update ended by its reply or with none, the engine ended it, or
/// the namespace holds none of the id; where the server holds no namespace of that name; and where
/// the server
/// refuses the call's arguments, or refuses it as a failed precondition whose message starts with
/// `BOUND_OF_UPDATES`, its bound of updates. It ends at 3 where no outcome came: the
/// address does not answer, the server's rate limit held the call back, another failed
/// precondition, none came in
/// `TRANSFER_TIMEOUT`, another error, or an outcome of another holder or version than this
/// transfer's.
///
/// Behind a replayed refusal judged at a version below `expect`, it reads the record's
/// authority version once, within `RECORD_TIMEOUT`; where that is `expect`, the first refusal
/// was judged ahead of the version that now stands, and the transfer is sent once more under
/// [`further`] id, whose outcome ends the call. If the record's authority version exceeds
/// `expect`, the call polls once, within `TRANSFER_TIMEOUT`, for the outcome under that id, which
/// then ends the call behind the mark `replayed`; with none, the replayed refusal ends it at 1.
/// Behind a refusal since `to` holds the duty already, and behind no other, it reads the record
/// once, by [`record_query`], and ends as [`same`] says.
/// Exit status 0 confirms that the record advanced to `expect` + 1 with `to` as its holder.
async fn transfer(id: &str, to: &str, expect: u64) -> Result<ExitCode, String> {
    check_id("id", id).map_err(|e| format!("--request: {e}"))?;
    let target = Target::from_env().map_err(|e| e.to_string())?;
    let client = match target.connect().await {
        Err(e @ Connect(..)) => {
            return Ok(tell(Told::unknown(
                id,
                format!(
                    "the transfer has no outcome: {e}; the same command again sends it once a \
                     server answers there"
                ),
            )))
        }
        connected => connected.map_err(|e| e.to_string())?,
    };
    let asked = ask_namespace(&target, &client).await;
    if let Some(why) = unconfirmed(&target.address, &asked) {
        return Ok(tell(Told::unknown(id, why)));
    }
    held(&target, asked)?;
    let call = Call {
        id,
        to,
        namespace: &target.namespace,
        expect,
        token: workflow::token(),
    };
    Ok(tell(match moved(&client, &target, &call).await {
        Ok(told) => told,
        Err(end) if end.word == Word::Same => {
            let text = came(record_query(&client, id).await).ok();
            let record = text.and_then(|text| Record::read_in(&text).ok());
            Told::refused(id, &same(&call, end, record.as_ref()))
        }
        Err(end) => Told::refused(id, &end),
    }))
}

/// Sends the transfer of `call`, and once more where [`transfer`] says so: what the call tells,
/// or the end of a refused one.
async fn moved(client: &Client, target: &Target, call: &Call<'_>) -> Result<Told, End> {
    let (id, to, expect) = (call.id, call.to, call.expect);
    let handle = client.get_workflow_handle::<TargetUpdate>(id);
    let first = match send(&handle, call, format!("transfer-{expect}-{to}")).await {
        Ok(outcome) => outcome,
        Err(unsettled) => return unsettle(client, target, call, unsettled).await,
    };
    let (at, end) = match judge(call, &first, false) {
        Judged::Told(told) => return Ok(told),
        Judged::Refused(end) => return Err(end),
        Judged::Below { judged, end } => (judged, end),
    };
    let query = handle.query(TargetUpdate::version, (), WorkflowQueryOptions::default());
    let stands = tokio::time::timeout(RECORD_TIMEOUT, query)
        .await
        .ok()
        .and_then(Result::ok);
    let second = match stands.map(|stands| stands.cmp(&expect)) {
        Some(Ordering::Equal) => {
            say(
                io::stderr(),
                &format!(
                    "factory-runtime: request {id}: the first refusal of this transfer was judged \
                     at version {at}, while the version {expect} it expects stands; it is sent \
                     again, once, under its further id"
                ),
            );
            send(&handle, call, further(expect, to)).await
        }
        // The poll retrieves an existing update's outcome by its `further` id.
        Some(Ordering::Greater) => {
            let update = handle.get_update_handle(TargetUpdate::transfer, further(expect, to));
            let asked = update.get_result(RpcOptions::default());
            match tokio::time::timeout(TRANSFER_TIMEOUT, asked).await {
                Ok(Ok(outcome)) => Ok(outcome),
                _ => return Err(overtaken(end)),
            }
        }
        _ => return Err(end),
    };
    match second {
        Ok(outcome) => settled(call, &outcome),
        Err(unsettled) => unsettle(client, target, call, unsettled).await,
    }
}

/// The end of a transfer that `end` refused as ahead of the record, once the record reads a later
/// version than the call expects: the call's version is behind it.
fn overtaken(end: End) -> End {
    match end.word {
        Word::Early => End::new(Word::Stale, end.stands, READ_AND_SEND),
        _ => end,
    }
}

/// The end of the transfer of `call` that `end` refused since the call's holder holds the duty, by
/// the `record` read behind that refusal, where one came: nothing is to do where the record still
/// names that holder at the refusal's version, the last word of what stands, but for a version
/// whose installs are spent, which no repeat moves: a transfer to another name takes the next
/// version and its install. With no record, with the record of another request by [`of_id`], which
/// shows nothing of this duty, or once the duty moved on, the next step is the record.
fn same(call: &Call<'_>, end: End, record: Option<&Record>) -> End {
    let (id, to, stands) = (call.id, call.to, end.stands);
    let record = record.filter(|record| of_id(id, record.request()).is_ok());
    let judged = stands.rsplit(' ').next().and_then(|n| n.parse().ok());
    let holds = |record: &&Record| record.holder() == Some(to) && Some(record.version()) == judged;
    let unread = match record {
        None => "the record was not read behind that",
        Some(record) if !holds(&record) => "the duty has moved on since",
        Some(record) if record.install_spent() => {
            let version = record.version();
            return End::new(
                Word::Invalid,
                format!("{to} holds the duty at version {version}, whose installs failed"),
                format!(
                    "a transfer to another name takes version {} and its install, and one from \
                     that name gives the duty back to {to}",
                    version + 1
                ),
            );
        }
        Some(_) => return End::new(Word::Same, stands, "nothing is to do"),
    };
    let next = format!("`factory-runtime record --request {id} --out -` shows how it stands");
    End::new(Word::Same, format!("{stands}, and {unread}"), next)
}

/// The end of a call by the `outcome` that stands under its further id, which the call sent or
/// asked for: that outcome's own end by [`judge`], where a refusal says that the further id is
/// spent, and nothing is sent behind it.
fn settled(call: &Call<'_>, outcome: &Transferred) -> Result<Told, End> {
    match judge(call, outcome, true) {
        Judged::Told(told) => Ok(told),
        Judged::Refused(end) | Judged::Below { end, .. } => Err(end),
    }
}

/// The one further id of a transfer that expects `expect` and names `to`, which every caller and
/// every repeat reuses: no first id `transfer-<n>-<name>` takes it, since `again` is no number.
fn further(expect: u64, to: &str) -> String {
    format!("transfer-again-{expect}-{to}")
}

/// One call of `transfer`: the request's id, the name it hands the duty to, the namespace it is
/// sent in, the version it expects and the call's own token.
struct Call<'a> {
    id: &'a str,
    to: &'a str,
    namespace: &'a str,
    expect: u64,
    token: String,
}

/// What `transfer` says and where it ends: its status, whether its line goes to standard output,
/// and the line, which a line on standard error carries behind `factory-runtime: `.
#[derive(Debug, PartialEq)]
struct Told {
    status: u8,
    out: bool,
    line: String,
}

impl Told {
    /// A line at status 3, where no outcome of the transfer came.
    fn unknown(id: &str, why: String) -> Told {
        let line = format!("request {id}: {why}");
        Told {
            status: 3,
            out: false,
            line,
        }
    }

    /// The line of a refused transfer, at status 1.
    fn refused(id: &str, end: &End) -> Told {
        Told {
            status: 1,
            out: false,
            line: end.line(id),
        }
    }
}

/// Says `told`'s line on its stream and ends at its status.
fn tell(told: Told) -> ExitCode {
    if told.out {
        say(io::stdout(), &told.line);
    } else {
        say(io::stderr(), &format!("factory-runtime: {}", told.line));
    }
    ExitCode::from(told.status)
}

/// Why a sent transfer brought no outcome of the update's own: the namespace holds no open update
/// of the id, the call failed with an error that [`failed_transfer`] reads, or none came, with
/// why.
enum Unsettled {
    NotFound,
    Failed(WorkflowUpdateError),
    NoOutcome(String),
}

/// Sends the transfer of `call` under the update id `update_id`, with the call's token, and waits
/// `TRANSFER_TIMEOUT` for its outcome.
async fn send(
    handle: &WorkflowHandle<Client, TargetUpdate>,
    call: &Call<'_>,
    update_id: String,
) -> Result<Transferred, Unsettled> {
    let input = Transfer {
        to: call.to.to_owned(),
        expect: call.expect,
        token: call.token.clone(),
    };
    let options = WorkflowExecuteUpdateOptions::builder()
        .update_id(update_id)
        .build();
    let sent = handle.execute_update(TargetUpdate::transfer, input, options);
    match tokio::time::timeout(TRANSFER_TIMEOUT, sent).await {
        Ok(Ok(outcome)) => Ok(outcome),
        Ok(Err(WorkflowUpdateError::NotFound(_))) => Err(Unsettled::NotFound),
        Ok(Err(e)) => Err(Unsettled::Failed(e)),
        Err(_) => Err(Unsettled::NoOutcome(format!(
            "the transfer is neither taken nor refused yet: no outcome came in \
             {TRANSFER_TIMEOUT:?}; {AGAIN}"
        ))),
    }
}

/// What a transfer that brought no outcome of its own tells, or its end; where the namespace
/// holds no open update of the id, by the engine's word of it, [`ask_end`]. Where the engine gave
/// no word, or that of an open update, the line at status 1 takes none of the six words.
async fn unsettle(
    client: &Client,
    target: &Target,
    call: &Call<'_>,
    unsettled: Unsettled,
) -> Result<Told, End> {
    let id = call.id;
    match unsettled {
        Unsettled::NotFound => {
            let standing = ask_end(client, id, TRANSFER_TIMEOUT).await;
            unmoved(id, &target.namespace, &standing)
        }
        Unsettled::Failed(e) => failed_transfer(&target.address, call, e),
        Unsettled::NoOutcome(why) => Ok(Told::unknown(id, why)),
    }
}

/// How `transfer` reads an outcome: what it tells, a refusal, or a replayed refusal judged at a
/// version below the one the call expects, with that version and the end of the marked refusal.
#[derive(Debug, PartialEq)]
enum Judged {
    Told(Told),
    Refused(End),
    Below { judged: u64, end: End },
}

/// Reads the `outcome` of `call`, of its further id where `again`: an outcome that carries
/// another call's token is replayed; a taken outcome of another holder or version than the
/// call's is none of this transfer's; a replayed refusal of the first id judged below the
/// expected version may be sent again.
fn judge(call: &Call<'_>, outcome: &Transferred, again: bool) -> Judged {
    let id = call.id;
    match outcome {
        Transferred::Accepted {
            version,
            holder,
            token,
            stage,
        } => {
            if holder != call.to || Some(*version) != call.expect.checked_add(1) {
                return Judged::Told(Told::unknown(
                    id,
                    format!(
                        "the server holds under this transfer's id the move of version {version} \
                         to {holder}, which is none of this transfer's; record shows how the duty \
                         stands"
                    ),
                ));
            }
            let line = taken(call, *version, *stage, *token != call.token);
            Judged::Told(Told {
                status: 0,
                out: true,
                line,
            })
        }
        Transferred::Refused {
            reason,
            token,
            version,
        } => {
            let replayed = *token != call.token;
            let stands = match (replayed, again) {
                (false, false) => format!("refused at version {version}: {reason}"),
                (true, false) => format!(
                    "replayed: an earlier call of this transfer was refused at version \
                     {version}, where the record said: {reason}"
                ),
                (false, true) => format!(
                    "the further id of this transfer is spent, refused at version {version}: \
                     {reason}"
                ),
                (true, true) => format!(
                    "replayed: an earlier call spent the further id of this transfer, refused \
                     at version {version}, where the record said: {reason}"
                ),
            };
            let (word, step) = class(call, reason);
            // [`same`] gives its word the next step, by the record read behind it.
            let next = if again && word != Word::Same {
                SPENT.to_owned()
            } else {
                step
            };
            let end = End::new(word, stands, next);
            if replayed && !again && *version < call.expect {
                Judged::Below {
                    judged: *version,
                    end,
                }
            } else {
                Judged::Refused(end)
            }
        }
    }
}

/// The word and the next step of a transfer that the record refused for `reason`. An outcome and
/// a refusal at the door carry the class in the record's own text alone, so the text is matched
/// against the forms of `Record::refusal` and `Record::admission`; any other refusal, as of a name
/// that no holder can have or at the count of the duty's moves, is one that a repeat meets again.
fn class(call: &Call<'_>, reason: &str) -> (Word, String) {
    let expected = format!(
        "expected version {}, the duty stands at version ",
        call.expect
    );
    let version = reason.strip_prefix(&expected);
    if let Some(version) = version.and_then(|version| version.parse::<u64>().ok()) {
        return if version > call.expect {
            (Word::Stale, READ_AND_SEND.to_owned())
        } else {
            let next = format!(
                "the same command again once the record reads version {}",
                call.expect
            );
            (Word::Early, next)
        };
    }
    let holds = format!("{} holds the duty at version ", call.to);
    let (word, next) = match reason {
        "the duty is unassigned" => (
            Word::Early,
            "the same command again once the record reads a holder",
        ),
        "the duty is closed" => (
            Word::Ended,
            "it takes no further move: read the result or the record",
        ),
        _ if reason.starts_with("the duty resumes ") => (
            Word::Early,
            "the same command again once that install has returned",
        ),
        _ if reason.starts_with(&holds) => (Word::Same, "read the record"),
        _ => (Word::Invalid, REFUSED_ALIKE),
    };
    (word, next.to_owned())
}

/// The next step of a call whose version is behind the record's.
const READ_AND_SEND: &str = "read the record and send the transfer at the version it reads";

/// What remains behind a refusal of a transfer's further id.
const SPENT: &str = "what remains is the record, and a move at the version that stands";

/// The next step of a call that the update or the server refused as it stands.
const REFUSED_ALIKE: &str = "the same command again is refused alike";

/// The pinned server uses this message prefix when an execution reaches its distinct-update
/// limit.
const BOUND_OF_UPDATES: &str = "The limit on the total number of distinct updates";

/// The next step of a transfer that has no outcome.
const AGAIN: &str =
    "the same command again returns its outcome, and record shows the version only where it was \
     taken";

/// The taken line of `call`, a transfer that took `version` for its holder with `stage` open behind
/// it, in the past tense behind the mark `replayed` where an earlier call took it: the namespace
/// that took it, since another one can hold an update of the same id, the record's state
/// until the install of that version has returned, and whether an instruction is laid for the
/// holder, where the assignment is open, or the holder is asked nothing.
fn taken(call: &Call<'_>, version: u64, stage: Option<Stage>, replayed: bool) -> String {
    let (id, holder, namespace) = (call.id, call.to, call.namespace);
    let file = format!("assignments/{holder}/{id}.md");
    let going = stage.filter(|stage| *stage != Stage::Assignment);
    let on = going.map_or("update", Stage::name);
    match (replayed, going) {
        (false, None) => format!(
            "request {id}: version {version}, moving to {holder} in the namespace {namespace}; the \
             record reads moving until the install has returned, and then an instruction is laid for \
             {holder} at {file} beside the result"
        ),
        (false, Some(_)) => format!(
            "request {id}: version {version}, moving to {holder} in the namespace {namespace}; the \
             record reads moving until the install has returned, and {holder} is asked nothing: the \
             {on} that is open goes on"
        ),
        (true, None) => format!(
            "request {id}: replayed: version {version} went to {holder} in the namespace {namespace} \
             by an earlier call of this transfer, and an instruction was due for {holder} at {file} \
             beside the result once its install returned"
        ),
        (true, Some(_)) => format!(
            "request {id}: replayed: version {version} went to {holder} in the namespace {namespace} \
             by an earlier call of this transfer, and {holder} was asked nothing: the {on} that was \
             open went on"
        ),
    }
}

/// The end of a transfer that met no open update of the request `id`, by [`gone`]; where the
/// engine gave no word of the update, or reports one open now, the line that says which, which
/// takes none of the six words.
fn unmoved(id: &str, namespace: &str, standing: &UpdateStanding) -> Result<Told, End> {
    gone(namespace, standing, "the transfer moved nothing").map_or_else(
        || {
            let line = match standing {
                UpdateStanding::Open => format!(
                    "request {id}: the transfer moved nothing: {}",
                    opened(namespace)
                ),
                _ => format!(
                    "request {id}: the namespace {namespace} holds no open update of this id that \
                     took the transfer: it has not started there, or it has ended; {ASK_AGAIN}"
                ),
            };
            Ok(Told {
                status: 1,
                out: false,
                line,
            })
        },
        Err,
    )
}

/// The end of the transfer of `call` that failed with `e`, where [`refusal`] reads one, and else
/// the line, at status 3, of a transfer that has no outcome.
fn failed_transfer(address: &str, call: &Call<'_>, e: WorkflowUpdateError) -> Result<Told, End> {
    let why = match refusal(call, e) {
        Ok(end) => return Err(end),
        Err(WorkflowUpdateError::Rpc(status)) => unanswered(address, &status),
        Err(e) => {
            let e = e.to_string();
            format!("the transfer has no outcome: {}; {AGAIN}", e.escape_debug())
        }
    };
    Ok(Told::unknown(call.id, why))
}

/// The end of the transfer of `call` that `e` refuses: the update's refusal at its door, by
/// [`class`], or the server's, with its message formatted by [`told`]: for an invalid argument, and
/// for a failed precondition whose message starts with [`BOUND_OF_UPDATES`]. `refusal` returns
/// `Err(e)` for all other errors.
fn refusal(call: &Call<'_>, e: WorkflowUpdateError) -> Result<End, WorkflowUpdateError> {
    match &e {
        WorkflowUpdateError::Failed(failure) => {
            let (word, next) = class(call, &failure.message);
            Ok(End::new(
                word,
                failure.message.escape_debug().to_string(),
                next,
            ))
        }
        WorkflowUpdateError::Rpc(s) if s.code() == Code::InvalidArgument => Ok(End::new(
            Word::Invalid,
            format!("the server refused the call's arguments ({})", told(s)),
            REFUSED_ALIKE,
        )),
        WorkflowUpdateError::Rpc(s)
            if s.code() == Code::FailedPrecondition
                && s.message().starts_with(BOUND_OF_UPDATES) =>
        {
            Ok(End::new(
                Word::Invalid,
                format!(
                    "the server refused the transfer ahead of the record ({}), as it refuses each \
                     update of one duty behind its bound of updates, 2000 by its default",
                    told(s)
                ),
                "the duty stands as the record shows it, and its holder's answer and its \
                 deadlines still move it",
            ))
        }
        _ => Err(e),
    }
}

/// The line of a `transfer` whose question for the namespace failed with another status than a
/// not-found, by [`unanswered`]: no call was made, so the transfer has no outcome. It is `None`
/// where the server holds the namespace or says that it holds none, which [`held`] reads.
fn unconfirmed(address: &str, asked: &Result<(), tonic::Status>) -> Option<String> {
    match asked {
        Err(status) if status.code() != Code::NotFound => Some(unanswered(address, status)),
        _ => None,
    }
}

/// Why a call that the server answered with `status` has no outcome: its rate limit held the
/// call back, the address does not answer, or another answer.
fn unanswered(address: &str, status: &tonic::Status) -> String {
    let said = told(status);
    match status.code() {
        Code::ResourceExhausted => format!(
            "the transfer has no outcome: the server at {address} held the call back at its rate \
             limit ({said}); the same command again, a moment later, returns its outcome"
        ),
        Code::Unavailable => format!(
            "the transfer has no outcome: the server at {address} does not answer ({said}); the \
             same command again returns its outcome once it answers"
        ),
        _ => format!(
            "the transfer has no outcome: the server at {address} answered: {said}; {AGAIN}"
        ),
    }
}

/// The message of a server's `status`, every control character escaped, or the code's
/// description where the message is empty: a server's message is outside input, and no control
/// character of it reaches the terminal.
fn told(status: &tonic::Status) -> String {
    said(status).escape_debug().to_string()
}

/// The message of a server's `status` as it came, or the code's description where it is empty.
fn said(status: &tonic::Status) -> &str {
    match status.message() {
        "" => status.code().description(),
        message => message,
    }
}

/// How one question to the engine found an update.
#[derive(Debug, PartialEq)]
enum UpdateStanding {
    /// The update is open.
    Open,
    /// The engine holds the update as completed: whether by its own reply, as its history shows,
    /// where that was read.
    Completed(Option<bool>),
    /// The engine ended the update with no reply: how, in the runtime's word, and when.
    Ended {
        how: &'static str,
        at: Option<SystemTime>,
    },
    /// The namespace holds no update of the id.
    Absent,
    /// No word of the update in the question's bound, with why.
    NoWord(String),
}

/// Asks the engine once, inside `bound`, how the update `id` stands. It names the update by its
/// id alone.
async fn ask_standing(client: &Client, id: &str, bound: Duration) -> UpdateStanding {
    let handle = client.get_workflow_handle::<TargetUpdate>(id);
    let described = handle.describe(WorkflowDescribeOptions::default());
    let answer = tokio::time::timeout(bound, described).await.ok();
    let answer = answer.map(|told| told.map(|described| update_standing_of(described.raw())));
    word_of(bound, answer)
}

/// How the update `id` stands behind a call that met no open update of it, by [`ask_standing`] and,
/// for a completed one, one read of its history inside a further `bound`: a resumed duty that no
/// install returned to is completed with no reply and no result.
async fn ask_end(client: &Client, id: &str, bound: Duration) -> UpdateStanding {
    match ask_standing(client, id, bound).await {
        UpdateStanding::Completed(_) => {
            let handle = client.get_workflow_handle::<TargetUpdate>(id);
            let read = handle.fetch_history(Default::default()).into_events();
            UpdateStanding::Completed(completed_reply(bound, read).await)
        }
        standing => standing,
    }
}

/// What the engine's `answer` to the question for an update's standing tells, `None` where none
/// came in `bound`: no answer and a failed question are no word of the update, never an open
/// one, and a not-found is an id that the namespace does not hold.
fn word_of(
    bound: Duration,
    answer: Option<Result<UpdateStanding, WorkflowInteractionError>>,
) -> UpdateStanding {
    match answer {
        None => UpdateStanding::NoWord(format!("no answer in {bound:?}")),
        Some(Err(WorkflowInteractionError::NotFound(_))) => UpdateStanding::Absent,
        Some(Err(e)) => UpdateStanding::NoWord(e.to_string().escape_debug().to_string()),
        Some(Ok(standing)) => standing,
    }
}

/// How the update that the server's `reply` describes stands. An update that failed at a stage
/// ends by its reply, and the engine holds it as completed, as it does a resumed duty that ended with
/// none; one the engine holds as failed spent
/// its reply's attempts, and a result can stand behind an attempt that failed behind its
/// publication. A reply that tells neither open nor ended is no word.
fn update_standing_of(reply: &DescribeWorkflowExecutionResponse) -> UpdateStanding {
    use WorkflowExecutionStatus as Status;
    let (Some(open), Some(info)) = (open(reply), reply.workflow_execution_info.as_ref()) else {
        return UpdateStanding::NoWord(
            "the engine's answer tells neither open nor ended".to_owned(),
        );
    };
    if open {
        return UpdateStanding::Open;
    }
    let how = match Status::from(info.status()) {
        Status::Terminated => "terminated",
        Status::Canceled => "cancelled",
        Status::TimedOut => "timed out",
        Status::Failed => "its reply's attempts failed",
        Status::Completed => return UpdateStanding::Completed(None),
        _ => {
            return UpdateStanding::NoWord(
                "the engine holds the update closed by none of its ends".into(),
            )
        }
    };
    let at = info.close_time.as_ref().and_then(|at| {
        let since = Duration::new(u64::try_from(at.seconds).ok()?, at.nanos.try_into().ok()?);
        SystemTime::UNIX_EPOCH.checked_add(since)
    });
    UpdateStanding::Ended { how, at }
}

/// The runtime's sentence of an update that the engine ended with no reply: how, and when, the
/// engine's close time, where its answer gave one.
fn engine_ended(how: &str, at: Option<SystemTime>) -> String {
    let at = at.map_or_else(String::new, |at| format!(" at {}", rfc3339(at)));
    format!("the engine ended this update with no reply ({how}{at})")
}

/// Why no record came of the query of `record` or `export`: the update's workflow run started from
/// a carried record, the update refused the read or its size did, the namespace holds no update of
/// the id, or nothing came, with why.
#[derive(Debug)]
enum Unread {
    Carried,
    Refused(String),
    Absent,
    Nothing(String),
}

/// Whether the failed query says that the update's workflow run started from a carried record: the
/// update's refusal of it in the words of [`CARRIED`].
fn says_carried(failed: &WorkflowQueryError) -> bool {
    matches!(failed, WorkflowQueryError::Rpc(failed)
        if failed.code() == Code::InvalidArgument && failed.message() == CARRIED)
}

/// What the query's `answer` brought, `None` where none came in `RECORD_TIMEOUT`. A failed query
/// reaches the client as an invalid argument with the handler's message, which the server's own
/// refusal of a query's arguments shares; either is the update's refusal, its control characters
/// alone escaped, but for the one that [`says_carried`] tells. A read-out is held to the workflow's
/// `READ_OUT_CAP` by its size, as a worker of an earlier build does not hold it, so either route's
/// refusal by size has one spelling.
fn came(answer: Option<Result<String, WorkflowQueryError>>) -> Result<String, Unread> {
    match answer {
        None => Err(Unread::Nothing(format!(
            "no worker gave the record in {RECORD_TIMEOUT:?}"
        ))),
        Some(Ok(text)) => workflow::capped(text).map_err(Unread::Refused),
        Some(Err(failed)) if says_carried(&failed) => Err(Unread::Carried),
        Some(Err(WorkflowQueryError::NotFound(_))) => Err(Unread::Absent),
        Some(Err(WorkflowQueryError::Rpc(failed))) if failed.code() == Code::InvalidArgument => {
            Err(Unread::Refused(shown(said(&failed))))
        }
        Some(Err(e)) => Err(Unread::Nothing(format!(
            "no record came: {}",
            e.to_string().escape_debug()
        ))),
    }
}

/// Writes the record of the request `id`, as a query of its workflow returns it, whole at `out`:
/// to a new file beside `out`, which is linked at `out` where nothing stood there, and renamed
/// over the file that stood there otherwise; where `out` is `-`, to standard output, with no file.
/// After the record query finishes, `record` asks the engine for the update's status once, even if
/// the query fails or times out. Each call has its own `RECORD_TIMEOUT` and identifies the update
/// by `id` alone.
///
/// Behind the written record it ends at 0 where the update is open or the engine holds it as
/// completed, by its reply or, as a resumed duty with no install returned, with none; at 1,
/// by [`ended_by_engine`], where the engine ended it with no reply, since the record names as open
/// what nothing waits for any longer; and at 3 where the engine gave no word of the update.
/// Where no record came it writes nothing: at 3, with the line of [`CARRIED`], where the update's
/// workflow run started from a carried record, by the refusal's words or else by the engine's word
/// inside what the two calls left of their bounds; at 1 where the update refused the read, as its
/// reader's refusal of the request's file or its record's answer above the workflow's
/// `READ_OUT_CAP`, and where the namespace holds no update of the id; and at 3 where no connection
/// was made or, but for a not-found, the question for the namespace failed, where no worker
/// gave it in `RECORD_TIMEOUT`, or the call ended with another error, saying that a running worker
/// returns the record and whether the engine ended the update. A read-out above the cap that a
/// worker of an earlier build returned is refused by its size as well. Where the record carries
/// no request that reads, or `Request::is_result` tells `out` as that request's result, which the
/// reply lays once, it ends at status 1 ahead of any staging, and ahead of any connection where
/// `out` ends with `/` or `/.` or otherwise names no file.
/// So it does where `Request::in_trees` places `out` in the runtime's trees, or cannot tell.
/// So it does where the record is of another request, with the word `invalid` and both ids named.
async fn record(id: &str, out: &Path) -> Result<ExitCode, String> {
    check_id("id", id).map_err(|e| format!("--request: {e}"))?;
    let name = if out.as_os_str() == "-" {
        None
    } else {
        let name = out
            .file_name()
            .filter(|_| factory_runtime::update::names_a_file(out));
        name.ok_or_else(|| {
            format!(
                "{}: --out names no file, as a path that ends with `/` or `/.` names a directory; no \
                 record was written; choose a file's path",
                out.display()
            )
        })?;
        Some(out_name(out)?)
    };
    // Ahead of the connection where the path alone tells it: no worker replays a history for it.
    if name.is_some() && Request::stands_nowhere(out) {
        return Err(no_directory(out).line(id));
    }
    let target = Target::from_env().map_err(|e| e.to_string())?;
    let client = match target.connect().await {
        Err(e @ Connect(..)) => return Ok(finish((3, Some(e.to_string())))),
        connected => connected.map_err(|e| e.to_string())?,
    };
    let asked = ask_namespace(&target, &client).await;
    let missing = matches!(&asked, Err(status) if status.code() == Code::NotFound);
    if let Err(why) = held(&target, asked) {
        return Ok(finish((if missing { 1 } else { 3 }, Some(why))));
    }
    let by = tokio::time::Instant::now() + 2 * RECORD_TIMEOUT;
    let (answer, standing) = in_turn(record_query(&client, id), || {
        ask_standing(&client, id, RECORD_TIMEOUT)
    })
    .await;
    let text = match came(answer) {
        Ok(text) => text,
        Err(unread) => {
            let known = matches!(unread, Unread::Carried);
            let carried = known || carried(&client, &target, id, by).await;
            let unread = if carried { Unread::Carried } else { unread };
            return Ok(finish(no_record(id, &target.namespace, unread, &standing)));
        }
    };
    let request = checked(id, &text)?;
    let place = match name {
        None => {
            let mut stdout = io::stdout().lock();
            let written = stdout.write_all(text.as_bytes());
            written.and_then(|()| stdout.flush()).map_err(|e| {
                let stands = format!("the standard output took no record whole: {e}");
                let next = "choose an output that takes it";
                End::new(Word::Invalid, stands, next).line(id)
            })?;
            "on standard output".to_owned()
        }
        Some(name) => {
            apart_from_result(&request, id, out)?;
            let inside = request.in_trees(out).map_err(|e| {
                // Its lookup found no directory of `--out`, where the path has an absolute form.
                if e.kind() == ErrorKind::NotFound && std::path::absolute(out).is_ok() {
                    return no_directory(out).line(id);
                }
                apart(
                    out,
                    &format!(
                        "not compared with the directories the runtime writes beside its result: {e}"
                    ),
                )
                .line(id)
            })?;
            if inside {
                let conflict = "--out lies in a directory the runtime writes beside its result";
                return Err(apart(out, conflict).line(id));
            }
            if factory_runtime::update::staging_name(out) {
                return Err(format!("{}: {RESERVED}", out.display()));
            }
            replace(out, name, request.result(), &text)?;
            format!("at {}", out.display())
        }
    };
    Ok(finish(ended_by_engine(id, &place, &standing)))
}

/// The refusal of `out` as the place of a record of the request `id`, read as `request`, where
/// `Request::is_result` tells `out` as that request's result, which the reply lays once, or does
/// not compare the two, as where the directory's folding rule cannot be read.
fn apart_from_result(request: &Request, id: &str, out: &Path) -> Result<(), String> {
    let named = request.is_result(out);
    if named.map_err(|e| format!("{}: not compared with the result: {e}", out.display()))? {
        return Err(apart(out, "--out names its result").line(id));
    }
    Ok(())
}

/// The end of a `record` whose `out` is refused for `conflict`, with nothing written.
fn apart(out: &Path, conflict: &str) -> End {
    let stands = format!("{}: {conflict}, and no record was written", out.display());
    End::new(Word::Invalid, stands, "choose a separate output file")
}

/// The end of a `record` whose `out` lies in a directory that does not stand: [`apart`]'s, with
/// the step that cures it, ahead of the connection and behind the comparison with the trees.
fn no_directory(out: &Path) -> End {
    let next = "make that directory, or name an --out in a directory that stands".to_owned();
    let end = apart(out, "the directory of --out does not stand");
    End { next, ..end }
}

/// Waits for `query` to end and only then asks `standing`, so that the engine's word of the
/// update is never older than the record that the query brought.
async fn in_turn<Q: Future, S: Future>(
    query: Q,
    standing: impl FnOnce() -> S,
) -> (Q::Output, S::Output) {
    let answer = query.await;
    (answer, standing().await)
}

/// The request of the record `text` that came for the request `id`, checked to be that of `id`, or
/// the line of `record`'s refusal, with nothing written: where the text carries none that reads,
/// and where it carries one of another id, by [`of_id`].
fn checked(id: &str, text: &str) -> Result<Request, String> {
    let request = factory_runtime::update::record::request_of(text).map_err(|e| {
        let stands = format!("its record carries no request that reads: {e}");
        End::new(Word::Invalid, stands, REFUSED_ALIKE).line(id)
    })?;
    of_id(id, &request).map_err(|other| {
        let stands =
            format!("the record that came is that of request {other}, and no record was written");
        End::new(Word::Invalid, stands, REFUSED_ALIKE).line(id)
    })?;
    Ok(request)
}

/// Whether the `request` of a record that came for the request `id` is of that id; else the id it
/// is of, for the line of the command that asked.
fn of_id<'r>(id: &str, request: &'r Request) -> Result<(), &'r str> {
    if request.id() == id {
        return Ok(());
    }
    Err(request.id())
}

/// Says `line`, where there is one, behind `factory-runtime: ` on standard error, and ends at
/// `status`.
fn finish((status, line): (u8, Option<String>)) -> ExitCode {
    if let Some(line) = line {
        say(io::stderr(), &format!("factory-runtime: {line}"));
    }
    ExitCode::from(status)
}

/// The status of `record` behind a record it wrote at `place`, and its line: 0 where the update
/// is open or the engine holds it as completed, 1 where the engine ended it, and 3 where the engine
/// gave no
/// word of it.
fn ended_by_engine(id: &str, place: &str, standing: &UpdateStanding) -> (u8, Option<String>) {
    let no_word = |why: &str| {
        let line = format!(
            "request {id}: the record stands {place}, and the engine gave no word of whether the \
             update is open or ended ({why}); the same command again asks both"
        );
        (3, Some(line))
    };
    match standing {
        UpdateStanding::Open | UpdateStanding::Completed(_) => (0, None),
        UpdateStanding::Ended { how, at } => {
            let next = format!(
                "read the record {place}: it is as its last task left it, and nothing it names \
                 open is waited for"
            );
            let end = End::new(Word::Ended, engine_ended(how, *at), next);
            (1, Some(end.line(id)))
        }
        UpdateStanding::Absent => no_word("the engine's question found no update of this id"),
        UpdateStanding::NoWord(why) => no_word(why),
    }
}

/// The status of `record` where no record came, and its line: 3 for a workflow run from a carried
/// record, 1 where the update refused the read or the namespace holds no update of the id, and 3
/// where no record came otherwise; at 3 with the engine's end where it ended the update.
fn no_record(
    id: &str,
    namespace: &str,
    unread: Unread,
    standing: &UpdateStanding,
) -> (u8, Option<String>) {
    let ended = match standing {
        UpdateStanding::Ended { how, at } => format!("; {}", engine_ended(how, *at)),
        _ => String::new(),
    };
    match (unread, standing) {
        (Unread::Carried, _) => (3, Some(format!("request {id}: {CARRIED}{ended}"))),
        (Unread::Refused(why), _) => {
            let end = End::new(
                Word::Invalid,
                format!("no record came: {why}"),
                REFUSED_ALIKE,
            );
            (1, Some(end.line(id)))
        }
        (Unread::Absent, UpdateStanding::Absent | UpdateStanding::NoWord(_))
        | (_, UpdateStanding::Absent) => {
            let end = gone(namespace, &UpdateStanding::Absent, "no record was written");
            (1, end.map(|end| end.line(id)))
        }
        (Unread::Absent, _) => {
            let line = format!(
                "request {id}: the query found no update of this id, and the engine's question \
                 behind it found one; the same command again reads its record{ended}"
            );
            (3, Some(line))
        }
        (Unread::Nothing(why), _) => (3, Some(unserved(id, namespace, &why) + &ended)),
    }
}

/// The line of `record` and of `export`, at status 3, where no record came, for `why`.
fn unserved(id: &str, namespace: &str, why: &str) -> String {
    format!(
        "request {id}: {why}; a running worker of the namespace {namespace} returns the record, of \
         an ended update as well"
    )
}

/// Reads the namespace's allocation, sends the limits' file `file` as a change where it stands at
/// the version `expect`, and reads it again, all inside `ALLOCATION_TIMEOUT`; each read ends as
/// [`judged`] says, so no repeat, refused change or change with no first read lengthens the history
/// that every task replays. It ends at 1 with the line [`FULL`] where the engine refused the
/// change at its limit of signals. It reads the file by the limits' reader
/// ahead of any call and ends at status 1 with the reader's words where the reader refuses it,
/// and at 1 where the server's variables do not name a server or the server holds no such
/// namespace. With no outcome it names the cause.
async fn allocate(file: &Path, expect: u64) -> Result<ExitCode, String> {
    let (path, text) = read_text(file).map_err(|e| located(file, e))?;
    let limits = Limits::parse(&path, &text).map_err(|e| located(file, e))?;
    let target = Target::from_env().map_err(|e| e.to_string())?;
    let change = Change { path, text, expect };
    let read = async {
        let client = match target.connect().await {
            Err(e @ Connect(..)) => return Ok::<_, String>(Err(e.to_string())),
            connected => connected.map_err(|e| e.to_string())?,
        };
        if let Err(why) = refuse_unheld(&target, &client).await? {
            return Ok(Err(why));
        }
        let stood = workflow::read_allocation(&client).await;
        if stood == workflow::Standing::Unknown {
            let why = "the engine gave no read-out ahead of it, and it was not sent";
            return Ok(Err(why.to_owned()));
        }
        if judged(Some(stood.clone()), &limits, expect) != Err(None) {
            return Ok(Ok(stood));
        }
        match workflow::send_change(&client, &change).await {
            Ok(()) => Ok(Ok(workflow::read_allocation(&client).await)),
            Err(why) => unsent(why),
        }
    };
    let unsettled = |why| {
        format!("the change has no outcome: {why}; the same command again or allocation settles it")
    };
    let (read, no_outcome) = match tokio::time::timeout(ALLOCATION_TIMEOUT, read).await {
        Ok(read) => match read? {
            Ok(read) => {
                let why = "the engine gave no read-out that shows its end";
                (Some(read), unsettled(why.to_owned()))
            }
            Err(why) => (None, unsettled(why)),
        },
        Err(_) => {
            let line = format!(
                "no outcome in {ALLOCATION_TIMEOUT:?}; allocation says whether a worker answers, \
                 and the same command again settles it once one does"
            );
            (None, line)
        }
    };
    match judged(read, &limits, expect) {
        Ok(version) => {
            say(io::stdout(), &format!("allocation: version {version}"));
            Ok(ExitCode::SUCCESS)
        }
        Err(Some(refused)) => Err(refused),
        Err(None) => {
            say(io::stderr(), &format!("factory-runtime: {no_outcome}"));
            Ok(ExitCode::from(3))
        }
    }
}

/// What `allocate`'s read gives where the engine did not take its change: at the engine's limit
/// of signals the line [`FULL`] as the command's error, which is status 1, since no repeat is taken
/// either; and behind a failed call no read, by the call's cause, which is no outcome.
fn unsent(why: workflow::Unsent) -> Result<Result<workflow::Standing, String>, String> {
    match why {
        workflow::Unsent::Full => Err(FULL.to_owned()),
        workflow::Unsent::Failed(why) => Ok(Err(format!("the call that sent it failed: {why}"))),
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
/// line of its own and writes nothing; so it does, inside the same wait, where the server holds no
/// such namespace.
async fn allocation(out: &Path) -> Result<ExitCode, String> {
    let name = out_name(out)?;
    if factory_runtime::update::staging_name(out) {
        return Err(format!("{}: {RESERVED}", out.display()));
    }
    let target = Target::from_env().map_err(|e| e.to_string())?;
    let client = target.connect().await.map_err(|e| e.to_string())?;
    let read = async {
        refuse_unheld(&target, &client).await??;
        Ok::<_, String>(workflow::read_allocation(&client).await)
    };
    let read = tokio::time::timeout(ALLOCATION_TIMEOUT, read).await;
    let unanswered = |_| {
        Err(format!(
            "no worker gave the allocation in {ALLOCATION_TIMEOUT:?}"
        ))
    };
    match read.unwrap_or_else(unanswered)? {
        workflow::Standing::Read(text) => {
            replace(out, name, Path::new(""), &text).map(|()| ExitCode::SUCCESS)
        }
        workflow::Standing::Absent => Err("no allocation stands".to_owned()),
        workflow::Standing::Ended => Err(ENDED.to_owned()),
        workflow::Standing::Unknown => {
            Err("the engine gave no read-out of the allocation".to_owned())
        }
    }
}

/// The record of the request `id` as one query of its workflow returns it, inside
/// `RECORD_TIMEOUT`; `record` and `export` take it by this function alone. It is `None` where no
/// answer came in that time.
async fn record_query(client: &Client, id: &str) -> Option<Result<String, WorkflowQueryError>> {
    let handle = client.get_workflow_handle::<TargetUpdate>(id);
    let query = handle.query(TargetUpdate::record, (), WorkflowQueryOptions::default());
    tokio::time::timeout(RECORD_TIMEOUT, query).await.ok()
}

/// The status and the line of `export` where its query brought no record of the request `id`: 3
/// where none came, as `record` ends, and 1 where the update refused the read or `namespace` holds
/// none of the id, in the words that this command keeps. It is 3 as well, as `record`'s, for a
/// workflow run from a carried record, also where the update refused the query: the same command can
/// bring the record once a worker of the later build serves the namespace.
fn unexported(id: &str, namespace: &str, unread: Unread) -> (u8, String) {
    match unread {
        Unread::Carried => (3, format!("request {id}: {CARRIED}")),
        Unread::Refused(why) => (1, format!("no record of request {id}: {why}")),
        Unread::Absent => {
            let why = format!("the namespace {namespace} holds no update of this id");
            (1, format!("no record of request {id}: {why}"))
        }
        Unread::Nothing(why) => (3, unserved(id, namespace, &why)),
    }
}

/// The read-out `text` that a worker returned for the request `id`, refused where the request it
/// carries is of another id by [`of_id`]. A text that carries none that reads is the export's to
/// refuse.
fn asked(id: &str, text: String) -> Result<String, String> {
    match factory_runtime::update::record::request_of(&text) {
        Ok(request) => of_id(id, &request).map(|()| text).map_err(|other| {
            format!(
                "the record that came for request {id} is that of request {other}; no set was written"
            )
        }),
        Err(_) => Ok(text),
    }
}

/// Writes the checkpoint of the request `id` at `to` by [`checkpoint::export`], which takes the
/// record twice, by [`came`] of [`record_query`] and then [`asked`], on one connection, made at the
/// first read, so that a `to` that stands is refused ahead of any call of the server. It ends at
/// status 0 with one line that names the namespace of the two reads and, last, `to`, and above it
/// with one line, where nothing new stands at `to` unless the line says that the set stands there:
/// at 3 where a read brought no record, by [`unexported`], and else at 1. Every path of the export
/// is derived from `to` resolved once, first. Behind a read that brought no record it takes the
/// update's workflow run for one from a carried record by the refusal's words, or else by the
/// engine's word inside a further `RECORD_TIMEOUT`.
async fn export(id: &str, to: &Path) -> Result<ExitCode, String> {
    let resolved = checkpoint::resolved(to)?;
    let staging = checkpoint::staging(&resolved)?;
    let (mut connected, mut status) = (None, 1);
    let read = async || {
        if connected.is_none() {
            connected = Some(connect().await?);
        }
        let (target, client) = connected.as_ref().expect("a connection");
        let unread = match came(record_query(client, id).await) {
            Ok(text) => return asked(id, text),
            Err(unread) => unread,
        };
        let by = tokio::time::Instant::now() + RECORD_TIMEOUT;
        let known = matches!(unread, Unread::Carried);
        let carried = known || carried(client, target, id, by).await;
        let unread = if carried { Unread::Carried } else { unread };
        let (ends, line) = unexported(id, &target.namespace, unread);
        status = ends;
        Err(line)
    };
    if let Err(line) = checkpoint::export(&resolved, &staging, read, |_| false).await {
        return Ok(finish((status, Some(line))));
    }
    let (target, _) = connected.as_ref().expect("a connection");
    let line = shown(&format!(
        "request {id}: read in the namespace {}; checkpoint {}",
        target.namespace,
        to.display()
    ));
    announce(std::io::stdout().lock(), &line, &resolved)?;
    Ok(ExitCode::SUCCESS)
}

/// Resumes the duty of the checkpoint at `dir` (the parent's D7). It refuses by the caller's
/// files first, by [`checkpoint::resumable`], and starts nothing for a closed update. Ahead of any
/// connection it holds its own clock to the record's last moment, which leaves the id free; the
/// workflow holds the engine's start time to the same moment and spends the id where it refuses.
/// Then it starts the workflow and reads its record until it shows the version that this resume
/// raised, by its number, installed, or the record closed with no result. It ends at status 0 with
/// the start time the
/// engine recorded, at 1 with one line where it refuses, or one for each file that shows the set
/// to be behind, and at 3 where `RESUME_TIMEOUT` passes
/// or the start's call fails with no outcome: the update can have started all the same.
async fn resume(dir: &Path) -> Result<ExitCode, String> {
    // Each line of a set that is behind stands behind the program's name, as every refusal does.
    let named = |lines: String| lines.replace('\n', "\nfactory-runtime: ");
    let record = checkpoint::resumable(dir).map_err(named)?;
    let (id, version) = (record.request().id(), record.version() + 1);
    if record.stage().is_none() {
        let ended = record.ended().unwrap_or_default();
        let line = format!("request {id}: nothing was started: the update is closed, {ended}");
        say(io::stdout(), &line);
        return Ok(ExitCode::SUCCESS);
    }
    let clock = |e| {
        format!(
            "{}: this host's clock is behind the set: {e}",
            dir.display()
        )
    };
    record.reached(SystemTime::now()).map_err(clock)?;
    let (target, client) = connect().await?;
    let unknown = |why: String| {
        let line = format!("factory-runtime: request {id}: {why}; record settles it");
        say(io::stderr(), &format!("{line} once a worker answers"));
        Ok(ExitCode::from(3))
    };
    let settled = async {
        let handle = workflow::resume(&client, &record).await?;
        Ok(workflow::raised(&handle, version, RESUME_INTERVAL).await)
    };
    match tokio::time::timeout(RESUME_TIMEOUT, settled).await {
        Ok(Ok(Ok(started_at))) => {
            let at = rfc3339(started_at);
            let line = format!("request {id}: resumed at {at}; version {version} is installed");
            say(io::stdout(), &line);
            Ok(ExitCode::SUCCESS)
        }
        Ok(Ok(Err(refused))) => Err(format!("request {id}: {refused}")),
        Ok(Err(WorkflowStartError::AlreadyStarted { .. })) => {
            Err(seen(&client, &target, record.request()).await)
        }
        Ok(Err(e)) => unknown(format!("the start has no outcome: {e}")),
        Err(_) => unknown(format!("no outcome in {RESUME_TIMEOUT:?}")),
    }
}

/// Writes `line` and flushes it; where either fails, the error says that the set stands at `to`.
fn announce(mut out: impl Write, line: &str, to: &Path) -> Result<(), String> {
    let failed = "the set stands whole, and its line could not be written";
    let written = writeln!(out, "{line}").and_then(|()| out.flush());
    written.map_err(|e| shown(&format!("{}: {failed}: {e}", to.display())))
}

/// The words of a refused `--out` that a staging file of the runtime can hold.
const RESERVED: &str = "a name the runtime reserves for its staging files; no record was written; \
                        choose a separate output file";

/// The last name of `out`, refused where it ends in `.<digits>-<digits>.tmp` in any ASCII case, the
/// form under which [`publish`] stages a file, so that no command writes over another's.
/// An `out` in an export's staging directory is refused by [`checkpoint::outside_staging`].
fn out_name(out: &Path) -> Result<&OsStr, String> {
    let name = out.file_name().ok_or("the --out path names no file")?;
    checkpoint::outside_staging(out)?;
    let text = name.to_string_lossy().to_ascii_lowercase();
    let stem = text
        .strip_suffix(".tmp")
        .and_then(|stem| stem.rsplit_once('.'));
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    match stem.and_then(|(_, numbers)| numbers.split_once('-')) {
        Some((id, n)) if digits(id) && digits(n) => Err(format!("{}: {RESERVED}", out.display())),
        _ => Ok(name),
    }
}

/// How many lookups [`replace`] makes of `out`, where an entry comes to stand behind each.
const TRIES: usize = 3;

/// Writes `text` to a file it creates beside `out`, under the first free name
/// `<name>.<pid>-<n>.tmp`, with `<name>` cut to its first bytes where the whole would pass 255
/// bytes, and renames that file over `out`, or links it at `out` where nothing
/// stood there at the lookup; where an entry stands there by then, the staged file goes and the
/// lookup runs again, `TRIES` times at most, with nothing replaced. An entry at a staging name
/// stays as it is, and a failed write or rename removes only the file this call created.
/// Where a file stands at `out`, or a link to one, the new file is created owner-only and given
/// that file's access bits ahead of the write, by [`carry`], and a link is itself replaced; where
/// nothing stands there, it is created at the file mode that [`modes`] gives for the request file
/// and the text that the record `text` names, which is 600 less the umask's bits for a text that
/// names none, as an allocation's read-out. An entry that is no regular file, such as a
/// directory or a socket, is refused. No staging name is the final name of `result` by
/// `Request::one_name` under a rule that folds case, and an empty `result`, as an allocation's,
/// names none and takes no request file from `text`.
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
/// The lookup opens that file once, asking no right to read it and waiting on no pipe, and [`carry`]
/// takes its mode, group and access list from the handle, whatever replaces the file meanwhile.
fn publish(out: &Path, name: &OsStr, result: &Path, text: &str) -> Result<bool, String> {
    let look = rustix::fs::OFlags::PATH.bits() as i32;
    let found = File::options().read(true).custom_flags(look).open(out);
    let kept = match found.and_then(|file| Ok((file.metadata()?.is_file(), file))) {
        Ok((true, file)) => Some(file),
        Ok(_) => return Err(format!("{}: no regular file", out.display())),
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(format!("{}: {e}", out.display())),
        Err(_) => None,
    };
    // Where nothing stands at `out`: the request file's path and text as the record carries them.
    let record = serde_json::from_str::<serde_json::Value>(text).unwrap_or_default();
    let duty = !result.as_os_str().is_empty();
    let named = |field| record["request"][field].as_str().filter(|_| duty);
    let (request, said) = (Path::new(named("path").unwrap_or("")), named("text"));
    let (staged, mut file) = (0..)
        .find_map(|n: u64| {
            // The name's first bytes, so that the whole keeps to the 255 bytes of a file name.
            let suffix = format!(".{}-{n}.tmp", std::process::id());
            let mut staged = cut(name, 255 - suffix.len()).to_owned();
            staged.push(suffix);
            (!Request::one_name(Path::new(&staged), result, true)).then_some(())?;
            let staged = out.with_file_name(staged);
            let mut options = File::options();
            options.write(true).create_new(true);
            options.mode(kept.as_ref().map_or_else(
                || modes(request, said, &out.with_file_name(".")).0,
                |_| 0o600,
            ));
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
    tests::staged(out);
    #[cfg(test)]
    tests::rival(out);
    let renamed = kept.is_some();
    let written = kept
        .map_or(Ok(()), |kept| carry(&file, &kept).map(drop))
        .and_then(|()| {
            #[cfg(test)]
            tests::STAGED.set(file.metadata().ok());
            file.write_all(text.as_bytes())
        })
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
/// where none is given, read behind the check of the set, and behind it, where `trees` asks for
/// them, the lines of [`checkpoint::behind`]. It reads the directory and those trees alone: it
/// calls no connection, starts nothing and changes no file.
fn next(dir: &Path, at: Option<&str>, trees: bool) -> Result<ExitCode, String> {
    let parsed = |text: &str| {
        parse_rfc3339(text).ok_or_else(|| {
            format!("--at: expected a time of the form {MOMENT_FORM}, found {text:?}")
        })
    };
    let at = at.map(parsed).transpose()?;
    let mut lines = checkpoint::next(dir, at, SystemTime::now)?;
    if trees {
        for line in checkpoint::behind(&checkpoint::check(dir)?)? {
            lines.push_str(&(line + "\n"));
        }
    }
    let mut out = io::stdout().lock();
    let written = out.write_all(lines.as_bytes()).and_then(|()| out.flush());
    written.map_err(|e| format!("the lines could not be written: {e}"))?;
    Ok(ExitCode::SUCCESS)
}

/// Prints how each open update of the namespace stands, by [`open_updates`], for the ids that
/// begin with `prefix` where one is given, and ends as [`ended`] says; at 1 as well where the
/// connection fails.
async fn updates(prefix: Option<&str>) -> Result<ExitCode, String> {
    let (target, client) = connect().await?;
    let read = open_updates(&client, &target.namespace, prefix).await;
    ended(io::stderr(), read)
}

/// How `updates` ends behind its `read`: at 0 behind the last line; at 1, by the failure's line,
/// where a call of the read failed; and at 3 where a call got no answer inside its bound or the
/// engine refused it for its rate, with one line on `err` that names `--prefix`. Behind either
/// failure the lines written ahead of it are left as they stand, with no last line.
fn ended(err: impl Write, read: Result<(), tonic::Status>) -> Result<ExitCode, String> {
    let Err(status) = read else {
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
        err,
        &format!(
            "factory-runtime: the read of the open updates stopped ahead of its end: {why}; the \
             lines written are a part of them, and --prefix <text> reads fewer"
        ),
    );
    Ok(ExitCode::from(3))
}

/// Reads the open updates of `namespace` to standard output by [`read`], from the engine's own
/// answers, each awaited for `UPDATES_TIMEOUT`: a page of its list, its description of one run,
/// and its description of a task queue.
async fn open_updates(
    client: &Client,
    namespace: &str,
    prefix: Option<&str>,
) -> Result<(), tonic::Status> {
    let page = |asked| {
        let mut client = client.clone();
        answered(UPDATES_TIMEOUT, async move {
            let asked = tonic::Request::new(asked);
            client.list_workflow_executions(asked).await
        })
    };
    let describe = |asked| {
        let mut client = client.clone();
        answered(UPDATES_TIMEOUT, async move {
            let asked = tonic::Request::new(asked);
            client.describe_workflow_execution(asked).await
        })
    };
    let queue = |asked| {
        let mut client = client.clone();
        answered(UPDATES_TIMEOUT, async move {
            let asked = tonic::Request::new(asked);
            client.describe_task_queue(asked).await
        })
    };
    read(io::stdout(), namespace, prefix, page, describe, queue).await
}

/// Writes to `out` one line for each open update of `namespace`, in the order of the engine's
/// list, and behind them the last line, with the count of the lines, the latest poll of a worker
/// for workflow tasks and the moment of the read. It asks the engine three kinds of question and
/// sends no query: `page` for a page of the list of open runs, `describe` for each listed run,
/// `UPDATES_AT_ONCE` at once, and `queue`, once, for the worker's task queue. An update that
/// closed since its page, or is not found, is left out. The read ends at the first line that
/// `out` does not take, with no last line.
async fn read<P, D, Q>(
    mut out: impl Write,
    namespace: &str,
    prefix: Option<&str>,
    page: impl Fn(ListWorkflowExecutionsRequest) -> P,
    describe: impl Fn(DescribeWorkflowExecutionRequest) -> D,
    queue: impl FnOnce(DescribeTaskQueueRequest) -> Q,
) -> Result<(), tonic::Status>
where
    P: Future<Output = Result<ListWorkflowExecutionsResponse, tonic::Status>>,
    D: Future<Output = Result<DescribeWorkflowExecutionResponse, tonic::Status>>,
    Q: Future<Output = Result<DescribeTaskQueueResponse, tonic::Status>>,
{
    let kind = TargetUpdate::run.name();
    let begins = prefix.map_or_else(String::new, |prefix| {
        format!(" AND WorkflowId STARTS_WITH \"{prefix}\"")
    });
    // The two statuses that `open` reads as open.
    let query = format!(
        "WorkflowType = \"{kind}\" AND ExecutionStatus IN (\"Running\", \"Paused\"){begins}"
    );
    let listed = listed(|next_page_token| {
        page(ListWorkflowExecutionsRequest {
            namespace: namespace.to_owned(),
            query: query.clone(),
            next_page_token,
            ..Default::default()
        })
    });
    let lines = listed.map(|run| async {
        let run = DescribeWorkflowExecutionRequest {
            namespace: namespace.to_owned(),
            execution: Some(run?),
        };
        match describe(run).await {
            Err(status) if status.code() == Code::NotFound => Ok(None),
            described => described.map(|reply| update_line(&reply)),
        }
    });
    let lines = lines.buffered(UPDATES_AT_ONCE);
    let Some(count) = written(&mut out, lines).await? else {
        return Ok(());
    };
    let queue = queue(DescribeTaskQueueRequest {
        namespace: namespace.to_owned(),
        task_queue: Some(TaskQueue {
            name: TASK_QUEUE.to_owned(),
            ..Default::default()
        }),
        task_queue_type: TaskQueueType::Workflow.into(),
        ..Default::default()
    });
    let queue = queue.await?;
    let polls = queue.pollers.iter().filter_map(|p| p.last_access_time);
    let last = serde_json::json!({
        "updates": count,
        "polled_at": polls.filter_map(moment).max(),
        "read_at": rfc3339(SystemTime::now()),
    });
    say(out, &last.to_string());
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

/// The answer to one call of `updates`, or a status that says that none came `within` its bound.
/// The call runs on a task of its own, so its bound counts the engine's time
/// alone, also while a reader of the lines, as a pager, holds the writer back.
async fn answered<T: Send + 'static>(
    within: Duration,
    call: impl Future<Output = Result<tonic::Response<T>, tonic::Status>> + Send + 'static,
) -> Result<T, tonic::Status> {
    let bounded = tokio::spawn(tokio::time::timeout(within, call));
    match bounded.await.expect("a call of the read") {
        Ok(answer) => answer.map(tonic::Response::into_inner),
        Err(_) => Err(tonic::Status::deadline_exceeded(format!(
            "a call got no answer in {within:?}"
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
/// of the engine library's own validation of the namespace is not covered: where the server
/// refuses, as for a namespace it does not hold, the validation that the library makes as a run
/// starts on a further connection, that run fails ahead of its first poll and stops the worker
/// as any failed run does, at status 1 once the other runs have ended, with the library's words
/// of the refusal where no other run failed first (`tests/stack/namespace_check.rs`).
async fn hold_namespace(target: &Target, client: &Client) -> Result<(), String> {
    held(target, ask_namespace(target, client).await)
}

/// Asks as [`hold_namespace`] does, and refuses a namespace the server does not hold with a line
/// that names no namespace. Another failure of the question is the inner error, by its code alone,
/// and the command makes no further call: one that found nothing would read as no allocation.
async fn refuse_unheld(target: &Target, client: &Client) -> Result<Result<(), String>, String> {
    match ask_namespace(target, client).await {
        Err(status) if status.code() == Code::NotFound => Err(NO_NAMESPACE.to_owned()),
        asked => Ok(asked.map_err(|status| {
            let why = status.code().description();
            format!("the question for the namespace failed: {why}")
        })),
    }
}

/// The server's answer to the question for the namespace that `target` names, which `transfer`
/// reads as well, since it tells a missing namespace from a call with no outcome.
async fn ask_namespace(target: &Target, client: &Client) -> Result<(), tonic::Status> {
    let asked = DescribeNamespaceRequest {
        namespace: target.namespace.clone(),
        ..Default::default()
    };
    client
        .clone()
        .describe_namespace(tonic::Request::new(asked))
        .await
        .map(|_| ())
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
    let answer = told(&status);
    Err(format!(
        "the server at {} did not confirm the namespace {}: {answer}",
        target.address, target.namespace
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
#[path = "update/child.rs"]
#[allow(dead_code)] // The library's cases call each of its functions.
mod child;

#[cfg(test)]
mod tests {
    use super::*;
    use factory_runtime::checkpoint::access;
    use factory_runtime::update::record;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use std::time::UNIX_EPOCH;
    use temporalio_client::tonic;
    use temporalio_common::protos::temporal::api::common::v1::{ActivityType, WorkflowType};
    use temporalio_common::protos::temporal::api::failure::v1::Failure;
    use temporalio_common::protos::temporal::api::taskqueue::v1::PollerInfo;
    use temporalio_common::protos::temporal::api::workflow::v1::{
        PendingActivityInfo, PendingWorkflowTaskInfo, WorkflowExecutionExtendedInfo,
        WorkflowExecutionInfo,
    };
    use temporalio_sdk::error::WorkerValidationError;

    /// The build's name for each value of the build's variable: a commit stands behind a `+`, and
    /// an unset or an empty value names the package's version alone. Rejects an empty value read
    /// as a commit, which leaves a bare `+`; `tests/command.rs` holds the value of this build.
    #[test]
    fn a_build_is_named_by_its_version_and_the_commit_it_was_given() {
        let package = env!("CARGO_PKG_VERSION");
        assert_eq!(version(None), package);
        assert_eq!(version(Some("")), package);
        assert_eq!(version(Some("0a1b2c")), format!("{package}+0a1b2c"));
    }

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

    /// [`super::report`] where the engine gives no completed reply.
    fn report(
        request: &Request,
        end: Option<Result<(), WorkflowGetResultError>>,
        wait: Duration,
    ) -> Result<ExitCode, String> {
        futures::executor::block_on(super::report(
            request,
            end,
            wait,
            async { false },
            io::stderr(),
        ))
    }

    /// A start that the server answered with `ResourceExhausted` says that it answered, in the
    /// words written here by hand, and that an earlier try may have started the update, and ends
    /// `request` at 3. Rejects a line that says no answer came (issue 144, the repair check's row).
    #[test]
    fn a_start_answered_for_want_of_resources_says_that_the_server_answered() {
        let status = tonic::Status::resource_exhausted("too many requests");
        let line = unstarted("update-7", Some(WorkflowStartError::Rpc(status)));
        let expected = "request update-7: the server answered its start with ResourceExhausted, \
                        that it lacks the resources for the start, and an earlier try may have \
                        started the update: a later request of this file says how it stands";
        assert_eq!(line, expected);
        assert_eq!(failed("request", &line), ExitCode::from(3));
    }

    /// The client library's error of a cancelled end, which it alone can make: its own wait for the
    /// end, over a client whose one call answers with that end as the history's close.
    fn cancelled() -> WorkflowGetResultError {
        use temporalio_common::protos::temporal::api::history::v1::History;
        use temporalio_common::protos::temporal::api::workflowservice::v1::GetWorkflowExecutionHistoryResponse as Page;
        #[derive(Clone)]
        struct Closed;
        impl temporalio_client::NamespacedClient for Closed {
            fn namespace(&self) -> String {
                "default".to_owned()
            }
            fn identity(&self) -> String {
                "test".to_owned()
            }
        }
        impl WorkflowService for Closed {
            fn get_workflow_execution_history(
                &mut self,
                _: tonic::Request<GetWorkflowExecutionHistoryRequest>,
            ) -> futures::future::BoxFuture<'_, Result<tonic::Response<Page>, tonic::Status>>
            {
                let end = Attributes::WorkflowExecutionCanceledEventAttributes(Default::default());
                let close = HistoryEvent {
                    attributes: Some(end),
                    ..Default::default()
                };
                let events = vec![close];
                let page = Page {
                    history: Some(History { events }),
                    ..Default::default()
                };
                async { Ok(tonic::Response::new(page)) }.boxed()
            }
        }
        let update = temporalio_client::WorkflowExecutionInfo::builder();
        let update = update.namespace("default").workflow_id("update-7").build();
        let handle = WorkflowHandle::<_, TargetUpdate>::new(Closed, update);
        let end = handle.get_result(Default::default());
        futures::executor::block_on(end).expect_err("a cancelled end")
    }

    /// `request` tells an end of the update from a failure to observe it. Behind an end it reads
    /// the result's path: no result there, or another request's result with its id, ends it at 3
    /// by `failed`, its own result behind its reply at 0 or 1 by the outcome, and any result
    /// behind a failed, a cancelled or a timed-out end at 3, by a line that names that end.
    /// Behind a transport error of the wait, and at the wait's limit, it
    /// ends at 3, the outcome not known, but for its own result once the engine gives its reply as
    /// completed (issue 219), which it asks for beside a result of its id alone.
    /// Rejects a `request` that reads the server's silence as an end with no reply, which an
    /// outside reader's run showed while the update went on to complete (issue 33's row C31), one
    /// that takes another update's result of its id, and a read where no result stands.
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
        let asked = |end, replied: Option<bool>| {
            let replied = async move { replied.expect("the history is not read here") };
            futures::executor::block_on(super::report(&request, end, wait, replied, io::stderr()))
        };
        let nothing = report(&request, ended(), wait).expect_err("no result");
        let unobserved = asked(silent(), None);
        let limit = asked(None, None);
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
        let completed = asked(Some(Ok(())), None);
        let failed_workflow = asked(ended(), None).expect_err("a failed end");
        let cancelled = asked(Some(Err(cancelled())), None).expect_err("a cancelled end");
        let timed_out = Some(Err(WorkflowGetResultError::TimedOut));
        let timed_out = asked(timed_out, None).expect_err("a timed-out end");
        // As a termination whose details name a storage that this client does not have.
        let details = temporalio_common::data_converters::PayloadConversionError::WrongEncoding;
        let unread = Some(Err(WorkflowGetResultError::PayloadConversion(details)));
        let unread = asked(unread, None).expect_err("an end with unread details");
        assert!(unread.contains("not taken as this run's; "), "{unread}");
        let untaken = [asked(silent(), Some(false)), asked(None, Some(false))];
        let replied = [asked(silent(), Some(true)), asked(None, Some(true))];
        result("update-7", "failed");
        // The line at status 1, by hand: its word, the failed stage, and the result to read.
        let stage = standing_of(&request).ended(&request);
        let told = format!(
            "ended: failed at assignment; read the result {}",
            dir.join("result.json").display()
        );
        assert_eq!(stage, told);
        let failed = asked(Some(Ok(())), None);
        let replied_failed = asked(None, Some(true));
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
        // This failure holds no activity's, so it is told as the update's own and not its reply's.
        let told =
            "; the engine ended this update with no reply (failed: /r: File name too long); a \
             result need not stand there, and `factory-runtime record --request update-7 --out \
             <file>` shows what the update did";
        assert!(nothing.ends_with(told), "{nothing}");
        let ended = format!(
            "request update-7: ended, and the result of this id at {} is not taken as this run's\
             {told}",
            dir.join("result.json").display()
        );
        assert_eq!(failed_workflow, ended);
        for (line, how) in [(cancelled, "cancelled"), (timed_out, "timed out")] {
            let expected = ended.replace("failed: /r: File name too long", how);
            assert_eq!(line, expected);
            assert_eq!(super::failed("request", &line), ExitCode::from(3));
        }
        assert!(
            other.contains("is the result of request update-8"),
            "{other}"
        );
        let codes = [
            unobserved,
            limit,
            other_unobserved,
            completed,
            failed,
            replied_failed,
        ];
        let (zero, one, three) = (ExitCode::SUCCESS, ExitCode::FAILURE, ExitCode::from(3));
        let expected = [three, three, three, zero, one, one];
        assert_eq!(codes.map(Result::unwrap), expected);
        assert_eq!(untaken.map(Result::unwrap), [three, three]);
        assert_eq!(replied.map(Result::unwrap), [zero, zero]);
    }

    /// The one read of the update's history, over events written by hand: the reply's activity
    /// counts as completed by its own name, at the schedule that the end names. Behind a history
    /// whose last completed activity is another, and one with a reply scheduled and not completed, it
    /// does not count, and a read that fails and one with no word inside its bound, a made 50
    /// milliseconds, tell of neither.
    /// Rejects a reply found by its place in the list, a completed activity of any name, a schedule
    /// read as an end, a read that holds a command past its bound or fails it, and a failed read
    /// told as an update that ended with no reply.
    #[tokio::test]
    async fn a_reply_counts_as_completed_by_its_own_end_in_the_history_alone() {
        use temporalio_common::protos::temporal::api::common::v1::ActivityType;
        use temporalio_common::protos::temporal::api::history::v1::{
            ActivityTaskCompletedEventAttributes, ActivityTaskScheduledEventAttributes,
        };
        let event = |event_id, attributes| HistoryEvent {
            event_id,
            attributes: Some(attributes),
            ..Default::default()
        };
        let scheduled = |id, name: &str| {
            let of = ActivityTaskScheduledEventAttributes {
                activity_type: Some(ActivityType { name: name.into() }),
                ..Default::default()
            };
            event(id, Attributes::ActivityTaskScheduledEventAttributes(of))
        };
        let completed = |id, scheduled_event_id| {
            let of = ActivityTaskCompletedEventAttributes {
                scheduled_event_id,
                ..Default::default()
            };
            event(id, Attributes::ActivityTaskCompletedEventAttributes(of))
        };
        let reply = ActivityDefinition::name(&Activities::reply);
        let verify = ActivityDefinition::name(&Activities::verify);
        let both = [scheduled(5, verify), scheduled(6, reply)];
        let read = |end: Option<HistoryEvent>| {
            let events = both.iter().cloned().chain(end).collect::<Vec<_>>();
            completed_reply(Duration::from_secs(5), async { Ok(events) })
        };
        assert_eq!(read(Some(completed(9, 6))).await, Some(true));
        let other = read(Some(completed(9, 5))).await;
        assert_eq!(other, Some(false), "another's end");
        assert_eq!(read(None).await, Some(false), "a reply that is still tried");
        let refused = tonic::Status::unavailable("the connection was reset");
        let fails = async { Err(WorkflowInteractionError::Rpc(refused)) };
        let failed = completed_reply(Duration::from_secs(5), fails).await;
        assert_eq!(failed, None, "no read");
        let silent = completed_reply(Duration::from_millis(50), std::future::pending());
        let silent = tokio::time::timeout(Duration::from_secs(5), silent).await;
        assert_eq!(silent.ok(), Some(None), "no word");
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
        // Each line goes on with how the engine ended the update, as part 6 of the contract has it.
        let unreplied = "; the engine ended this update with no reply (timed out); a result need \
                         not stand there, and `factory-runtime record --request update-7 --out \
                         <file>` shows what the update did";
        assert_eq!(
            held,
            format!("{nothing}, and request update-8 holds that path{unreplied}")
        );
        assert_eq!(
            [free, own],
            [nothing.clone(), nothing].map(|n| n + unreplied)
        );
    }

    /// `request` says at its end that the duty moved on: beside its own completed result whose
    /// `answered_by` is the successor, one line on its standard error, written here by hand, at
    /// the end that its wait saw and at the one that the engine's history alone gave, where it
    /// stands ahead of the line on that end, and the status stays 0. It writes none where the
    /// owner answered, none beside a failed result in the successor's name, none for a request
    /// that names no owner, and none beside a result that it does not take as its run's. Rejects
    /// a line written for every completed result, one written where the two names are equal, and
    /// one written at one of the two ends alone.
    #[test]
    fn request_says_at_its_end_that_the_duty_moved_on() {
        let dir =
            std::env::temp_dir().join(format!("factory-runtime-moved-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let pair = r#" "owner": "ada", "successor": "lin","#;
        let said = |pair: &str, result: &str, end: Option<()>, replied: bool| {
            let text = format!(
                r#"{{"version": 0, "id": "update-7", "scope": "reports", "responsibility": "board",
                "target": "board", "change": "Add a row",{pair} "duty_deadline_seconds": 5,
                "deadline_seconds": 30, "result": "result.json"}}"#
            );
            fs::write(dir.join("request.json"), text).unwrap();
            let result = format!(
                r#"{{"version": 0, "id": "update-7", {result}, "live_adoption": "pending"}}"#
            );
            fs::write(dir.join("result.json"), result).unwrap();
            let request = Request::read(&dir.join("request.json")).unwrap();
            let (mut err, wait) = (Vec::new(), Duration::from_secs(42));
            let ends = super::report(&request, end.map(Ok), wait, async { replied }, &mut err);
            let code = futures::executor::block_on(ends).expect("a status");
            (code, String::from_utf8(err).unwrap())
        };
        let completed = |by: &str| {
            format!(r#""outcome": "completed", "answered_by": "{by}", "evidence": "/evidence.md""#)
        };
        let failed = r#""outcome": "failed", "failed_stage": "application", "answered_by": "lin",
            "effect": "unread""#;
        let moved = "factory-runtime: request update-7: lin's answer counted, and the request's \
                     owner is ada, so the duty moved on; `factory-runtime record --request \
                     update-7 --out -` shows each version with its cause\n";
        let seen = said(pair, &completed("lin"), Some(()), false);
        let (status, unseen) = said(pair, &completed("lin"), None, true);
        let untaken = said(pair, &completed("lin"), None, false);
        let owner = said(pair, &completed("ada"), Some(()), false);
        let unnamed = said("", &completed("lin"), Some(()), false);
        let (failure, failed) = said(pair, failed, Some(()), false);
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(seen, (ExitCode::SUCCESS, moved.to_owned()));
        let engine = unseen.strip_prefix(moved).expect(&unseen);
        assert!(
            engine.contains("the engine had not closed the update"),
            "{engine}"
        );
        assert_eq!(status, ExitCode::SUCCESS);
        assert_eq!(untaken, (ExitCode::from(NO_OUTCOME), String::new()));
        assert_eq!(owner, (ExitCode::SUCCESS, String::new()));
        assert_eq!(unnamed, (ExitCode::SUCCESS, String::new()));
        assert_eq!(failure, ExitCode::FAILURE);
        assert!(!failed.contains("the duty moved on"), "{failed}");
    }

    thread_local!(static RIVAL: Cell<Option<u32>> = const { Cell::new(None) });
    thread_local!(static WATCHED: Cell<Option<std::path::PathBuf>> = const { Cell::new(None) });
    type Act = fn(&Path);
    thread_local!(static MEETS: Cell<Option<Act>> = const { Cell::new(None) });
    thread_local!(pub(super) static STAGED: Cell<Option<fs::Metadata>> = const { Cell::new(None) });
    /// A step of a test's own, which takes the output's path.
    type Step = Box<dyn FnOnce(&Path)>;

    thread_local!(static STEP: Cell<Option<Step>> = const { Cell::new(None) });

    /// The usage names the limit of a run that the worker holds it to. Rejects a usage left at
    /// its old figure where the limit changes.
    #[test]
    fn the_usage_names_the_limit_of_a_run() {
        let secs = ACTIVITY_TIMEOUT.as_secs();
        assert!(USAGE.contains(&format!("each run for up to {secs} seconds")));
        assert!(USAGE.contains(&format!("a run that reaches its {secs} seconds")));
    }

    /// A transfer that the update or the server refuses names the reason with its line break and
    /// escape escaped, on one line: the update's reason, the server's refusal of the arguments
    /// and a `Code::FailedPrecondition` whose message starts with `BOUND_OF_UPDATES`, each with the
    /// runtime's words behind the server's message and no word of a repeat on the bound. A rate
    /// limit and an address that does not answer are no outcome, each with its own words, of the
    /// call and of its question for the namespace alike; a namespace that the server holds, and
    /// one that it says it does not hold, are left to the other commands' line. Rejects
    /// a message printed as it came (the merge's read, finding 4), a refusal at the bound read as
    /// no outcome (issue 127, point 1), a rate limit told as a lost server, and a question for
    /// the namespace that the rate limit held back told as the other commands' refusal.
    /// For a `Code::FailedPrecondition` RPC error, `refusal` recognizes an update-limit refusal
    /// when the server message starts with `BOUND_OF_UPDATES`; otherwise, `refusal` returns `Err`.
    #[test]
    fn a_refused_transfer_names_the_servers_message_with_no_control_character() {
        let forged = r"busy\nfactory-runtime: \u{1b}[2J";
        let status = |code| tonic::Status::new(code, "busy\nfactory-runtime: \x1b[2J");
        let failure = temporalio_common::protos::temporal::api::failure::v1::Failure {
            message: "busy\nfactory-runtime: \x1b[2J".to_owned(),
            ..Default::default()
        };
        let line = |e| refusal(&call(1), e).ok().map(|end| end.line("u-1"));
        let told = line(WorkflowUpdateError::Failed(Box::new(failure)));
        let kept =
            format!("request u-1: invalid: {forged}; the same command again is refused alike");
        assert_eq!(told, Some(kept));
        let told = line(WorkflowUpdateError::Rpc(status(Code::InvalidArgument)));
        let arguments = format!(
            "request u-1: invalid: the server refused the call's arguments ({forged}); the same \
             command again is refused alike"
        );
        assert_eq!(told, Some(arguments));
        let bound = tonic::Status::new(
            Code::FailedPrecondition,
            "The limit on the total number of distinct updates in this workflow has been reached \
             (3).\nfactory-runtime: \x1b[2J",
        );
        let told = line(WorkflowUpdateError::Rpc(bound));
        let bound =
            "request u-1: invalid: the server refused the transfer ahead of the record (The \
                     limit on the total number of distinct updates in this workflow has been \
                     reached (3).\\nfactory-runtime: \\u{1b}[2J), as it refuses each update of one \
                     duty behind its bound of updates, 2000 by its default; the duty stands as \
                     the record shows it, and its holder's answer and its deadlines still move it";
        assert_eq!(told.as_deref(), Some(bound));
        let blocked = |message| tonic::Status::new(Code::FailedPrecondition, message);
        for error in [
            WorkflowUpdateError::Rpc(status(Code::Unavailable)),
            WorkflowUpdateError::Rpc(status(Code::ResourceExhausted)),
            WorkflowUpdateError::NotFound(status(Code::NotFound)),
            WorkflowUpdateError::Rpc(blocked("Workflow is paused. Cannot update the workflow.")),
            WorkflowUpdateError::Rpc(blocked(
                "Unable to perform workflow execution update due to Workflow Task in failed state.",
            )),
        ] {
            assert!(refusal(&call(1), error).is_err());
        }
        let address = "127.0.0.1:7233";
        let limited = "the transfer has no outcome: the server at 127.0.0.1:7233 held the call \
                       back at its rate limit (namespace rate limit exceeded); the same command \
                       again, a moment later, returns its outcome";
        let rate = tonic::Status::new(Code::ResourceExhausted, "namespace rate limit exceeded");
        assert_eq!(unanswered(address, &rate), limited);
        let silent = "the transfer has no outcome: the server at 127.0.0.1:7233 does not answer \
                      (The service is currently unavailable); the same command again returns its \
                      outcome once it answers";
        let gone = tonic::Status::new(Code::Unavailable, "");
        assert_eq!(unanswered(address, &gone), silent);
        assert_eq!(unconfirmed(address, &Err(rate)).as_deref(), Some(limited));
        assert_eq!(unconfirmed(address, &Err(gone)).as_deref(), Some(silent));
        let missing = tonic::Status::new(Code::NotFound, "Namespace ns is not found.");
        assert_eq!(unconfirmed(address, &Err(missing)), None);
        assert_eq!(unconfirmed(address, &Ok(())), None);
    }

    #[test]
    fn a_failed_precondition_ends_a_transfer_at_1_at_the_bound_and_at_3_otherwise() {
        let address = "127.0.0.1:7233";
        // The status and the line of a transfer whose call failed.
        let ended = |e| match failed_transfer(address, &call(1), e) {
            Ok(told) => (told.status, told.line),
            Err(end) => (1, end.line("u-1")),
        };
        let blocked = |message| {
            let status = tonic::Status::new(Code::FailedPrecondition, message);
            ended(WorkflowUpdateError::Rpc(status))
        };
        let bound =
            "request u-1: invalid: the server refused the transfer ahead of the record (The \
                     limit on the total number of distinct updates in this workflow has been \
                     reached (2000).), as it refuses each update of one duty behind its bound of \
                     updates, 2000 by its default; the duty stands as the record shows it, and \
                     its holder's answer and its deadlines still move it";
        let told = blocked(
            "The limit on the total number of distinct updates in this workflow has been reached \
             (2000).",
        );
        assert_eq!(told, (1, bound.to_owned()));
        let paused =
            "request u-1: the transfer has no outcome: the server at 127.0.0.1:7233 answered: \
                      Workflow is paused. Cannot update the workflow.; the same command again \
                      returns its outcome, and record shows the version only where it was taken";
        let told = blocked("Workflow is paused. Cannot update the workflow.");
        assert_eq!(told, (3, paused.to_owned()));
        let failing = "request u-1: the transfer has no outcome: the server at 127.0.0.1:7233 \
                       answered: Unable to perform workflow execution update due to Workflow Task \
                       in failed state.; the same command again returns its outcome, and record \
                       shows the version only where it was taken";
        let told = blocked(
            "Unable to perform workflow execution update due to Workflow Task in failed state.",
        );
        assert_eq!(told, (3, failing.to_owned()));
        // A failed call that is neither a refusal nor a server's status, as an outcome that does
        // not decode, is no outcome, its text escaped: rejects such a failure told at status 1,
        // as a refusal.
        let unread =
            "request u-1: the transfer has no outcome: an outcome of\\nno form; the same command \
                      again returns its outcome, and record shows the version only where it was \
                      taken";
        let other = WorkflowUpdateError::Other("an outcome of\nno form".into());
        assert_eq!(ended(other), (3, unread.to_owned()));
    }

    /// A describe reply of an update with the server's number `status` and the close time
    /// 2026-12-21T10:00:00.123Z, 1797847200 seconds and 123 milliseconds since the epoch, worked
    /// by hand.
    fn closed(status: i32) -> DescribeWorkflowExecutionResponse {
        let mut reply = described(Some(status));
        let info = reply.workflow_execution_info.as_mut().unwrap();
        let mut at = info.close_time.take().unwrap_or_default();
        (at.seconds, at.nanos) = (1_797_847_200, 123_000_000);
        info.close_time = Some(at);
        reply
    }

    /// The engine's word of an update by the server's own numbers: 1 running and 8 paused are
    /// open, 2 completed ended by its reply, and 3 failed, 4 canceled, 5 terminated and 7 timed
    /// out ended by the engine, each with its close time; a reply that tells neither is no word,
    /// and so are an engine that gave no answer in the bound and a question that failed, while a
    /// not-found is an id that the namespace does not hold.
    /// Rejects an ended update read as open, which `record` would end at 0 (the ticket's plausible
    /// failure), an update that failed at a stage, which the engine holds as completed, read
    /// as ended by the engine, and an engine with no answer read as an open update.
    #[test]
    fn the_engines_word_of_an_update_tells_open_ended_by_its_reply_and_ended_by_the_engine() {
        let at = Some(UNIX_EPOCH + Duration::new(1_797_847_200, 123_000_000));
        let ended = |how| UpdateStanding::Ended { how, at };
        let told = [
            (1, UpdateStanding::Open),
            (8, UpdateStanding::Open),
            (2, UpdateStanding::Completed(None)),
            (3, ended("its reply's attempts failed")),
            (4, ended("cancelled")),
            (5, ended("terminated")),
            (7, ended("timed out")),
            (
                6,
                UpdateStanding::NoWord(
                    "the engine holds the update closed by none of its ends".into(),
                ),
            ),
        ];
        for (status, standing) in told {
            assert_eq!(
                update_standing_of(&closed(status)),
                standing,
                "status {status}"
            );
        }
        let neither =
            UpdateStanding::NoWord("the engine's answer tells neither open nor ended".into());
        assert_eq!(update_standing_of(&described(None)), neither);
        assert_eq!(update_standing_of(&described(Some(0))), neither);
        let line = "the engine ended this update with no reply (terminated at \
                    2026-12-21T10:00:00.123Z)";
        assert_eq!(engine_ended("terminated", at), line);
        let line = "the engine ended this update with no reply (cancelled)";
        assert_eq!(engine_ended("cancelled", None), line);
        let bound = Duration::from_secs(15);
        let silent = UpdateStanding::NoWord("no answer in 15s".to_owned());
        assert_eq!(word_of(bound, None), silent);
        let missing = tonic::Status::new(Code::NotFound, "workflow not found for ID: u-1");
        let absent = word_of(
            bound,
            Some(Err(WorkflowInteractionError::NotFound(missing))),
        );
        assert_eq!(absent, UpdateStanding::Absent);
        let busy = tonic::Status::new(Code::Unavailable, "busy\n");
        let failed = word_of(bound, Some(Err(WorkflowInteractionError::Rpc(busy))));
        let escaped = |why: &str| why.contains("busy") && !why.contains('\n');
        assert!(
            matches!(&failed, UpdateStanding::NoWord(why) if escaped(why)),
            "{failed:?}"
        );
        let open = word_of(bound, Some(Ok(UpdateStanding::Open)));
        assert_eq!(open, UpdateStanding::Open);
    }

    /// `record`'s ends behind a record it wrote, each line written here by hand from the ticket's
    /// table: 0 with no line where the update is open or ended by its reply; 1 where the engine
    /// ended it, with how, when and that nothing the record names open is waited for; 3 where the
    /// engine gave no word, or its question found no update of the id whose record came. Rejects
    /// an update the engine ended read as `held` at status 0 (the ticket's plausible failure), a
    /// missing word told as a settled end, and a record that the engine's question found no
    /// update for ended at 0.
    #[test]
    fn a_written_record_ends_by_the_engines_word_of_its_update() {
        let at = Some(UNIX_EPOCH + Duration::new(1_797_847_200, 123_000_000));
        let place = "at /requests/record.json";
        assert_eq!(
            ended_by_engine("u-1", place, &UpdateStanding::Open),
            (0, None)
        );
        assert_eq!(
            ended_by_engine("u-1", place, &UpdateStanding::Completed(None)),
            (0, None)
        );
        let terminated = UpdateStanding::Ended {
            how: "terminated",
            at,
        };
        let line = "request u-1: ended: the engine ended this update with no reply (terminated at \
                    2026-12-21T10:00:00.123Z); read the record at /requests/record.json: it is as \
                    its last task left it, and nothing it names open is waited for";
        assert_eq!(
            ended_by_engine("u-1", place, &terminated),
            (1, Some(line.to_owned()))
        );
        let line = "request u-1: the record stands on standard output, and the engine gave no \
                    word of whether the update is open or ended (no answer in 15s); the same \
                    command again asks both";
        let silent = UpdateStanding::NoWord("no answer in 15s".to_owned());
        let told = ended_by_engine("u-1", "on standard output", &silent);
        assert_eq!(told, (3, Some(line.to_owned())));
        let line = "request u-1: the record stands at /requests/record.json, and the engine gave \
                    no word of whether the update is open or ended (the engine's question found \
                    no update of this id); the same command again asks both";
        let told = ended_by_engine("u-1", place, &UpdateStanding::Absent);
        assert_eq!(told, (3, Some(line.to_owned())));
    }

    /// `record`'s ends where no record came: 1 for the update's refusal, escaped, and for an id
    /// the namespace does not hold, by the query's not-found also where the engine gave no word,
    /// and by the engine's where no record came; 3 where none came in the bound, with the
    /// engine's end where it ended the update, and so for a workflow run from a carried record, by
    /// the ticket's line. Rejects a read of an update the engine ended with
    /// no worker told as a settled refusal, a line at status 1 that ends in the engine's words,
    /// and a not-found of the query read as a record that has not come yet.
    #[test]
    fn a_read_with_no_record_ends_at_1_for_a_refusal_and_at_3_where_none_came() {
        let at = Some(UNIX_EPOCH + Duration::new(1_797_847_200, 123_000_000));
        let ended = UpdateStanding::Ended {
            how: "timed out",
            at,
        };
        let none = came(None).unwrap_err();
        let line = "request u-1: no worker gave the record in 15s; a running worker of the \
                    namespace ns returns the record, of an ended update as well; the engine \
                    ended this update with no reply (timed out at 2026-12-21T10:00:00.123Z)";
        assert_eq!(
            no_record("u-1", "ns", none, &ended),
            (3, Some(line.to_owned()))
        );
        let line = "request u-1: a later build started this update's run from a carried record, \
                    which this build does not read; a worker of that build carries it on";
        let words = line.strip_prefix("request u-1: ").expect("the refusal");
        let failed = tonic::Status::new(Code::InvalidArgument, words);
        let refused = came(Some(Err(WorkflowQueryError::Rpc(failed)))).unwrap_err();
        let told = no_record("u-1", "ns", refused, &UpdateStanding::Open);
        assert_eq!(told, (3, Some(line.to_owned())));
        let line = format!(
            "{line}; the engine ended this update with no reply (timed out at \
             2026-12-21T10:00:00.123Z)"
        );
        let told = no_record("u-1", "ns", Unread::Carried, &ended);
        assert_eq!(told, (3, Some(line)));
        let none = came(None).unwrap_err();
        let line = "request u-1: no worker gave the record in 15s; a running worker of the \
                    namespace ns returns the record, of an ended update as well";
        let told = no_record("u-1", "ns", none, &UpdateStanding::Completed(None));
        assert_eq!(told, (3, Some(line.to_owned())));
        let missing = || tonic::Status::new(Code::NotFound, "workflow not found for ID: u-1");
        let absent = || came(Some(Err(WorkflowQueryError::NotFound(missing())))).unwrap_err();
        let line =
            "request u-1: unknown: the namespace ns holds no update of this id, and no record \
                    was written; hold the id and TEMPORAL_NAMESPACE against those that its \
                    request started with";
        let told = no_record("u-1", "ns", absent(), &UpdateStanding::Absent);
        assert_eq!(told, (1, Some(line.to_owned())));
        let none = came(None).unwrap_err();
        let told = no_record("u-1", "ns", none, &UpdateStanding::Absent);
        assert_eq!(told, (1, Some(line.to_owned())));
        let silent = UpdateStanding::NoWord("no answer in 15s".to_owned());
        let told = no_record("u-1", "ns", absent(), &silent);
        assert_eq!(told, (1, Some(line.to_owned())));
        let line = "request u-1: the query found no update of this id, and the engine's question \
                    behind it found one; the same command again reads its record";
        let told = no_record("u-1", "ns", Unread::Absent, &UpdateStanding::Open);
        assert_eq!(told, (3, Some(line.to_owned())));
        let failed = tonic::Status::new(Code::InvalidArgument, "field `id`:\n\x1b[2J");
        let refused = came(Some(Err(WorkflowQueryError::Rpc(failed)))).unwrap_err();
        let line = r"request u-1: invalid: no record came: field `id`:\n\u{1b}[2J; the same command again is refused alike";
        let told = no_record("u-1", "ns", refused, &UpdateStanding::Open);
        assert_eq!(told, (1, Some(line.to_owned())));
        let busy = tonic::Status::new(Code::Unavailable, "busy");
        let other = came(Some(Err(WorkflowQueryError::Rpc(busy)))).unwrap_err();
        assert_eq!(no_record("u-1", "ns", other, &UpdateStanding::Open).0, 3);
    }

    /// `record` asks the engine how the update stands only once its query has ended: the stand-in
    /// for the engine's question records whether the query had ended when it was asked, and the
    /// query yields once ahead of its end, as a query that waits for a worker does. Rejects the two
    /// questions joined, as the round's head had them, under which the engine's word is older
    /// than the record and an update that the engine ended while the query waited reads as open
    /// (the second reader's Z1).
    #[test]
    fn the_engines_word_is_asked_once_the_query_has_ended() {
        let ended = std::cell::Cell::new(false);
        let query = async {
            tokio::task::yield_now().await;
            ended.set(true);
            "the record"
        };
        let asked = || async { ended.get() };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let told = runtime.block_on(in_turn(query, asked));
        assert_eq!(
            told,
            ("the record", true),
            "the engine was asked ahead of the query's end"
        );
    }

    /// A read-out above the cap is refused by its size, with the cap in its line, in one spelling
    /// on both routes: where a worker of an earlier build returned it, and where the worker
    /// refused it, whose words reach the command as a failed query's message. A string of
    /// 1,048,575 letters is 1,048,577 bytes as a JSON string with its two quotes, two above the
    /// cap. `export` prints the same refusal in its own form. Rejects a read-out of any size
    /// written as it came (item 19's rows C4 and C5), and the worker's refusal with its apostrophe
    /// escaped.
    #[test]
    fn a_read_out_above_the_cap_is_refused_by_its_size() {
        let size =
            "the record's encoded answer holds 1048577 bytes, above the cap of 1048576 bytes";
        let line = format!(
            "request u-1: invalid: no record came: {size}; the same command again is refused alike"
        );
        let returned = || came(Some(Ok("a".repeat(1_048_575)))).unwrap_err();
        let refused = || {
            let failed = tonic::Status::new(Code::InvalidArgument, size);
            came(Some(Err(WorkflowQueryError::Rpc(failed)))).unwrap_err()
        };
        for unread in [returned(), refused()] {
            let told = no_record("u-1", "ns", unread, &UpdateStanding::Open);
            assert_eq!(told, (1, Some(line.clone())));
        }
        for unread in [returned(), refused()] {
            let line = format!("no record of request u-1: {size}");
            assert_eq!(unexported("u-1", "ns", unread), (1, line));
        }
    }

    /// `export`'s ends where its query brought no record, each by hand: 3 with `record`'s line
    /// where no worker answered inside the bound, and 1 in this command's own form for the update's
    /// refusal, its control characters escaped, and for an id that the namespace does not hold.
    /// Rejects a read with no worker told as a settled refusal, and a message of the server printed
    /// as it came.
    #[test]
    fn an_export_with_no_record_ends_as_record_does_where_no_worker_answers() {
        let line = "request u-1: no worker gave the record in 15s; a running worker of the \
                    namespace ns returns the record, of an ended update as well";
        let none = came(None).unwrap_err();
        assert_eq!(unexported("u-1", "ns", none), (3, line.to_owned()));
        let failed = tonic::Status::new(Code::InvalidArgument, "field `id`:\n\x1b[2J");
        let refused = came(Some(Err(WorkflowQueryError::Rpc(failed)))).unwrap_err();
        let line = r"no record of request u-1: field `id`:\n\u{1b}[2J";
        assert_eq!(unexported("u-1", "ns", refused), (1, line.to_owned()));
        let line = "no record of request u-1: the namespace ns holds no update of this id";
        let absent = unexported("u-1", "ns", Unread::Absent);
        assert_eq!(absent, (1, line.to_owned()));
    }

    /// `transfer`'s three sentences where no open update of the id stands, each written here by
    /// hand from the ticket: ended by its reply, ended by the engine, or none of the id in the
    /// namespace; and of a completed update whose history shows no completed reply, that it ended
    /// with none and with no result, and of one whose history was not read, that it ended. Rejects a
    /// line in the engine's words for an update, and a reply told of a resumed duty that ended with
    /// none.
    #[test]
    fn a_transfer_tells_why_it_moved_nothing() {
        let at = Some(UNIX_EPOCH + Duration::new(1_797_847_200, 123_000_000));
        let told = [
            (
                UpdateStanding::Completed(Some(true)),
                "request u-1: ended: the update has ended by its reply, and the transfer moved \
                 nothing; read its result at the path its request named, or its record",
            ),
            (
                UpdateStanding::Completed(Some(false)),
                "request u-1: ended: the update has ended with no reply and no result, and the \
                 transfer moved nothing; read its record, which a running worker of the namespace \
                 returns",
            ),
            (
                UpdateStanding::Completed(None),
                "request u-1: ended: the update has ended, and the transfer moved nothing; read \
                 its record, which a running worker of the namespace returns",
            ),
            (
                UpdateStanding::Ended {
                    how: "cancelled",
                    at,
                },
                "request u-1: ended: the engine ended this update with no reply (cancelled at \
                 2026-12-21T10:00:00.123Z), and the transfer moved nothing; read its record, which \
                 a running worker of the namespace returns",
            ),
            (
                UpdateStanding::Absent,
                "request u-1: unknown: the namespace ns holds no update of this id, and the \
                 transfer moved nothing; hold the id and TEMPORAL_NAMESPACE against those that its \
                 request started with",
            ),
            // With no word of the engine, or its word of an open update behind the call's
            // not-found, the line says none of the three and takes no word: rejects no word of
            // the engine told as an update that ended by its reply.
            (
                UpdateStanding::NoWord("no answer in 15s".to_owned()),
                "request u-1: the namespace ns holds no open update of this id that took the \
                 transfer: it has not started there, or it has ended; the same command again asks \
                 again, and `factory-runtime updates` shows whether the namespace holds the update",
            ),
            (
                UpdateStanding::Open,
                "request u-1: the transfer moved nothing: the call found no open update of this id \
                 in the namespace ns, and the engine reports one open now; the same command again \
                 reaches it",
            ),
        ];
        for (standing, line) in told {
            let said = unmoved("u-1", "ns", &standing);
            let said = said.unwrap_or_else(|end| Told::refused("u-1", &end));
            assert_eq!((said.status, said.out), (1, false));
            assert_eq!(said.line, line);
            assert!(!line.to_lowercase().contains("workflow"), "{line}");
        }
    }

    /// `answer`'s lines where the server found no open update of the id, by the engine's word
    /// behind it, and where the server refused the call's arguments, each by hand from the ticket.
    /// Rejects an ended update told as one that has not started.
    #[test]
    fn an_answer_that_met_no_open_update_says_whether_it_has_ended() {
        let missing = tonic::Status::new(Code::NotFound, "workflow execution already completed");
        let missing = WorkflowInteractionError::NotFound(missing);
        let told = |standing| undelivered("u-1", "ns", &missing, Some(&standing));
        let at = Some(UNIX_EPOCH + Duration::new(1_797_847_200, 123_000_000));
        let line = "request u-1: ended: the update has ended by its reply, and no answer was \
                    delivered; read its result at the path its request named, or its record";
        assert_eq!(told(UpdateStanding::Completed(Some(true))), line);
        let line = "request u-1: ended: the update has ended with no reply and no result, and no \
                    answer was delivered; read its record, which a running worker of the \
                    namespace returns";
        assert_eq!(told(UpdateStanding::Completed(Some(false))), line);
        let line = "request u-1: ended: the engine ended this update with no reply (timed out at \
                    2026-12-21T10:00:00.123Z), and no answer was delivered; read its record, which \
                    a running worker of the namespace returns";
        let how = "timed out";
        assert_eq!(told(UpdateStanding::Ended { how, at }), line);
        let line = "request u-1: unknown: the namespace ns holds no update of this id, and no \
                    answer was delivered; hold the id and TEMPORAL_NAMESPACE against those that \
                    its request started with";
        assert_eq!(told(UpdateStanding::Absent), line);
        let full = "exceeded workflow execution limit for signal events\n";
        let full = tonic::Status::new(Code::InvalidArgument, full);
        let line = "request u-1: invalid: the server refused the answer (exceeded workflow \
                    execution limit for signal events\\n); the same command again is refused alike";
        let full = WorkflowInteractionError::Rpc(full);
        assert_eq!(undelivered("u-1", "ns", &full, None), line);
    }

    /// An answer behind whose not-found the engine gives no word: the line says that it is one of two,
    /// takes no word and names the next step, by hand. Behind one whose update the engine reports
    /// open, as where its request started between the two calls, the line says that and that the same
    /// command reaches it. Rejects `ended` or `unknown` on a line that does not know which of them
    /// holds, and an open update told as one that has not started or has ended.
    #[test]
    fn an_answer_with_no_word_of_the_engine_takes_no_word_itself() {
        let missing = tonic::Status::new(Code::NotFound, "workflow execution already completed");
        let missing = WorkflowInteractionError::NotFound(missing);
        let line = "no answer was delivered to request u-1: the namespace ns holds no open update \
                    of this id; it has not started there, or it has ended; the same command again \
                    asks again, and `factory-runtime updates` shows whether the namespace holds \
                    the update";
        let silent = UpdateStanding::NoWord("no answer in 15s".into());
        let told = |standing| undelivered("u-1", "ns", &missing, Some(&standing));
        assert_eq!(told(silent), line);
        let line = "no answer was delivered to request u-1: the call found no open update of this \
                    id in the namespace ns, and the engine reports one open now; the same command \
                    again reaches it";
        assert_eq!(told(UpdateStanding::Open), line);
    }

    /// An answer that the server refused by a code that states it, by hand: the line says that nothing
    /// was delivered and takes no word. Rejects `invalid` on a call that a later one can get through.
    #[test]
    fn an_answer_that_the_server_refused_was_not_delivered() {
        let refused = tonic::Status::new(Code::PermissionDenied, "no\nright");
        let refused = WorkflowInteractionError::Rpc(refused);
        let line =
            "no answer was delivered to request u-1: the server refused it (no\\nright), and \
                    nothing was delivered; the same answer again once what the server names is \
                    settled";
        assert_eq!(undelivered("u-1", "ns", &refused, None), line);
    }

    /// A call that failed with no word of whether the server took the answer goes on to look for it,
    /// by the codes that sort a start's, and no other failed call does. Where the history showed no
    /// answer of the call it ends at 3 with a line of its own, by hand; where it showed one, as any
    /// answer that no task read. Rejects a second look behind a refusal, status 1, which says that the
    /// record refused the answer, "no answer was delivered" of one that may count (issue 114, C18), and
    /// a line that gives as a step the same command, or a second answer where the record lists none.
    #[test]
    fn a_lost_call_goes_on_to_look_for_its_answer_and_ends_at_3_where_none_is_found() {
        let rpc = |code| WorkflowInteractionError::Rpc(tonic::Status::new(code, "no"));
        for code in [
            Code::Unavailable,
            Code::DeadlineExceeded,
            Code::ResourceExhausted,
        ] {
            assert!(may_have_gone(&rpc(code)), "{code:?}");
        }
        let lost = WorkflowInteractionError::Other("the call got\nno answer".into());
        assert!(may_have_gone(&lost));
        for code in [Code::InvalidArgument, Code::PermissionDenied] {
            assert!(!may_have_gone(&rpc(code)), "{code:?}");
        }
        let missing = tonic::Status::not_found("no");
        assert!(!may_have_gone(&WorkflowInteractionError::NotFound(missing)));

        let unseen = || Unjudged::Unseen(" in 15s".to_owned());
        let told = by_ada(None, |t| t.unjudged(unseen(), Some(&lost)));
        let line = "request u-1: the call of the answer of ada in the namespace ns of the server at \
                    127.0.0.1:7233 failed (the call got\\nno answer), and no answer of this call was \
                    read in the update's history by then: the server can still have taken it, and \
                    `factory-runtime record --request u-1 --out -` shows an answer under `answers` \
                    once a task has read it, while its absence there does not show that the server \
                    did not take it; the same command again sends a second answer";
        assert_eq!((told.status, told.out, &*told.line), (3, false, line));
        let told = by_ada(None, |t| t.unjudged(unseen(), None));
        assert!(told.line.contains("was taken"), "{}", told.line);
    }

    /// An answer of ada's, as the server that serves at 127.0.0.1:7233 took it in the namespace `ns`.
    fn by_ada<T>(authority: Option<u64>, end: impl FnOnce(&Answered<'_>) -> T) -> T {
        by("ada", authority, end)
    }

    /// The same of an answer in `name`.
    fn by<T>(name: &str, authority: Option<u64>, end: impl FnOnce(&Answered<'_>) -> T) -> T {
        let target = Target {
            address: "127.0.0.1:7233".into(),
            namespace: "ns".into(),
        };
        end(&Answered {
            id: "u-1",
            name,
            authority,
            target: &target,
        })
    }

    /// An answer in the name `name` that names `authority`, as the record takes it.
    fn answers(name: &str, authority: Option<u64>) -> record::Event {
        record::Event::Answer {
            name: Ok(name.to_owned()),
            authority,
        }
    }

    /// The one answer of ada's that a task at `at` read, with no version.
    fn sent(at: SystemTime) -> Sent {
        Sent {
            name: "ada".to_owned(),
            version: None,
            at,
            before: None,
            read: 1,
            of: 1,
            ahead: 0,
        }
    }

    /// An answer that counted ends at 0 with one line on the standard output, by hand: the verdict,
    /// the name, the version, or the first that it held where it named none, and the installation. One
    /// that the record refused ends at 1 on the standard error, with the reason's word ahead and its
    /// next step behind. One that counted ends at 0 also where three refused answers of a former holder
    /// came behind its task and stand at its time. An equal answer that a task a millisecond later read
    /// ends at 1 with `same`. Each read-out is the record's own. Rejects a status 0 of an answer that the
    /// server took and the record refused, and a status 3 for another's refusals or for an equal answer
    /// of another moment.
    #[test]
    fn an_answer_ends_at_0_where_it_counted_and_at_1_where_it_was_refused() {
        let start = UNIX_EPOCH + Duration::from_secs(1_797_847_200);
        let at = |seconds| start + Duration::from_secs(seconds);
        let held = accepted(r#""owner": "ada", "successor": "lin","#, start);
        for (authority, version) in [
            (None, "the first version that it held"),
            (Some(1), "version 1"),
        ] {
            let counted = record::task(held.clone(), vec![answers("ada", authority)], at(2));
            let judged = Sent {
                version: authority,
                ..sent(at(2))
            };
            let told = by_ada(authority, |t| t.judged(&judged, Ok(counted.read_out())));
            let line = format!(
                "request u-1: the answer of ada counted at {version} in the namespace ns of the \
                 server at 127.0.0.1:7233"
            );
            let counted = Told {
                status: 0,
                out: true,
                line,
            };
            assert_eq!(told, counted);
        }
        let installed = |number| {
            let ended = record::Acted::Completed(PathBuf::from("/r/evidence.md"));
            vec![record::Event::Installed { number, ended }]
        };
        let mut back = record::task(moved_to_kai(0).1, installed(1), at(3));
        back.transfer("ada", 2, at(4)).unwrap();
        let back = record::task(back, installed(2), at(5));
        let read = record::task(back, vec![answers("ada", Some(3))], at(6));
        let shown = record::task(read, vec![answers("kai", None); 3], at(6));
        let judged = Sent {
            version: Some(3),
            ..sent(at(6))
        };
        let told = by_ada(Some(3), |t| t.judged(&judged, Ok(shown.read_out())));
        assert_eq!((told.status, told.out), (0, true), "{}", told.line);
        let next = at(2) + Duration::from_millis(1);
        let again = record::task(held.clone(), vec![answers("ada", None)], at(2));
        let again = record::task(again, vec![answers("ada", None)], next);
        let judged = Sent {
            before: Some(at(2)),
            ..sent(next)
        };
        let told = by_ada(None, |t| t.judged(&judged, Ok(again.read_out())));
        let line = "request u-1: same: the answer of ada did not count in the namespace ns of the \
                    server at 127.0.0.1:7233: an answer counted already; nothing is owed";
        assert_eq!((told.status, &*told.line), (1, line));
        let closed = record::task(held, vec![], at(121));
        let closed = record::task(closed, vec![answers("ada", None)], at(122));
        let told = by_ada(None, |t| t.judged(&sent(at(122)), Ok(closed.read_out())));
        let line =
            "request u-1: ended: the answer of ada did not count in the namespace ns of the \
                    server at 127.0.0.1:7233: the duty is closed; read the result or the record";
        let refused = Told {
            status: 1,
            out: false,
            line: line.to_owned(),
        };
        assert_eq!(told, refused);
    }

    /// The word and the next step of each reason for which the record itself refuses an answer, over
    /// records made by the record's own steps, each line by hand from the ticket. Rejects a version
    /// compared the wrong way round, a reason of the record that the command no longer reads, and
    /// `invalid` on an answer that a later moment lets count.
    #[test]
    fn each_refusal_of_an_answer_has_its_word_and_its_next_step() {
        let start = UNIX_EPOCH + Duration::from_secs(1_797_847_200);
        let at = |seconds| start + Duration::from_secs(seconds);
        let done = || record::Acted::Completed(PathBuf::from("/r/evidence.md"));
        let returned = |record, number, second| {
            let ended = done();
            let installed = record::Event::Installed { number, ended };
            record::task(record, vec![installed], at(second))
        };
        let held = accepted(r#""owner": "ada", "successor": "lin","#, start);
        let moving = moved_to_kai(0).1;
        let moved = returned(moving.clone(), 1, 3);
        let mut back = moved.clone();
        back.transfer("ada", 2, at(4)).unwrap();
        let back = returned(back, 2, 5);
        let resumed = record::task(held.clone().resume(at(3)).unwrap(), vec![], at(3));
        let resumed = returned(resumed, 2, 4);
        let counted = record::task(held.clone(), vec![answers("ada", None)], at(2));
        let told = [
            (
                record::task(held.clone(), vec![], at(121)),
                answers("ada", None),
                "ended: the duty is closed; read the result or the record",
            ),
            (
                held.clone(),
                record::Event::answer_of(b"{}"),
                "invalid: the answer is no object with a string name and an optional whole-number \
                 authority; the same answer is refused alike",
            ),
            (
                accepted("", start),
                answers("ada", None),
                "early: the duty is unassigned; answer once the duty has a holder",
            ),
            (
                held.clone(),
                answers("rue", None),
                "invalid: the duty is ada's; the holder answers, or a transfer gives this name the \
                 duty",
            ),
            (
                moved_to_kai(3).1,
                answers("kai", None),
                "early: the install of version 2 failed; a transfer, the handoff or the request's \
                 deadline moves the duty on",
            ),
            (
                moving,
                answers("kai", None),
                "early: the duty moves to version 2, whose install has not returned; answer once \
                 the instruction of that version stands",
            ),
            (
                resumed,
                answers("ada", Some(2)),
                "early: the duty resumes at version 2, and no read has stated the target's change; \
                 answer once a read has stated the target's change",
            ),
            (
                moved,
                answers("kai", Some(1)),
                "stale: the answer names version 1, and the duty stands at version 2; answer under \
                 version 2, the one that stands",
            ),
            (
                held,
                answers("ada", Some(10)),
                "early: the answer names version 10, and the duty stands at version 1; answer under \
                 version 1, the one that stands",
            ),
            (
                back,
                answers("ada", None),
                "stale: the answer names no version, and ada held the duty ahead of version 3; name \
                 the version that is held now",
            ),
            (
                counted,
                answers("ada", None),
                "same: an answer counted already; nothing is owed",
            ),
        ];
        for (record, answer, line) in told {
            let second = record.last_moment() + Duration::from_secs(1);
            let out = record::task(record, vec![answer], second).read_out();
            let out: serde_json::Value = serde_json::from_str(&out).unwrap();
            let entry = out["answers"].as_array().and_then(|all| all.last());
            let reason = entry.expect(line)["reason"].as_str().expect(line);
            let (word, stands, next) = step_of(reason, None);
            let said = End::new(word, stands, next).line("u-1");
            assert_eq!(said, format!("request u-1: {line}"));
        }
    }

    /// A former holder's answer is stale, and its line says what moved the duty and when, each line
    /// whole and by hand, over records made by the record's own steps: the duty's deadline, which the
    /// task of ada's answer reads ahead of it, as where a worker comes late, with no version and under
    /// version 1 as her instruction prints the command; a transfer; and a resume behind that transfer.
    /// The head as it stood ahead of this rule gives each `invalid`. The row under version 1 rejects a
    /// rule for answers that name none. The transfer's and the resume's reject the refusing task's
    /// moment told for the version's, and the resume's another version's cause than the last one's.
    /// Rue, who held no version, stays `invalid` in each record, which rejects `stale` for every name
    /// but the holder's.
    #[test]
    fn a_former_holders_answer_is_stale_and_says_what_moved_the_duty() {
        let start = UNIX_EPOCH + Duration::from_secs(1_797_847_200);
        let at = |seconds| start + Duration::from_secs(seconds);
        let held = accepted(r#""owner": "ada", "successor": "lin","#, start);
        let moving = moved_to_kai(0).1;
        let moved = record::task(moving.clone(), vec![returned(1)], at(3));
        let laid = record::Event::Laid {
            name: "kai".to_owned(),
            version: 2,
            ended: record::Laying::Laid,
        };
        let moved = record::task(moved, vec![laid], at(4));
        let rows = [
            (
                held.clone(),
                None,
                61,
                "lin",
                "the duty's deadline handed it to lin at 2026-12-21T10:01:01.000Z",
            ),
            (
                held,
                Some(1),
                61,
                "lin",
                "the duty's deadline handed it to lin at 2026-12-21T10:01:01.000Z",
            ),
            (
                moving,
                None,
                4,
                "kai",
                "a transfer gave it to kai at 2026-12-21T10:00:02.000Z",
            ),
            (
                record::task(moved.resume(at(5)).unwrap(), vec![], at(5)),
                None,
                7,
                "kai",
                "a resume took it up for kai at 2026-12-21T10:00:05.000Z",
            ),
        ];
        for (record, authority, second, holder, moved) in rows {
            let read = vec![answers("ada", authority), answers("rue", None)];
            let text = record::task(record, read, at(second)).read_out();
            let stale = format!(
                "request u-1: stale: the answer of ada did not count in the namespace ns of the \
                 server at 127.0.0.1:7233: the duty is {holder}'s; {moved}, so {holder} answers, or a \
                 transfer gives this name the duty"
            );
            assert_eq!(refused_line("ada", authority, at(second), &text), stale);
            let invalid = format!(
                "request u-1: invalid: the answer of rue did not count in the namespace ns of the \
                 server at 127.0.0.1:7233: the duty is {holder}'s; the holder answers, or a transfer \
                 gives this name the duty"
            );
            assert_eq!(refused_line("rue", None, at(second), &text), invalid);
        }
    }

    /// The edges of a former holder's word. A read-out whose cap left ada's version out, and still holds
    /// her answer's entry, tells her of no version, so the word is `invalid`, where the whole one gives
    /// `stale`: rejects a former holder told by the entry's group or by the count of what was left out.
    /// And where the duty closed between the refusal and the read, nobody holds the version that stands,
    /// and the step says so: rejects a holder made up for it.
    #[test]
    fn a_former_holders_word_reads_the_versions_that_the_read_out_holds() {
        let (start, moving) = moved_to_kai(0);
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut record = record::task(moving.clone(), vec![returned(1)], at(3));
        for (version, to) in (2..8).zip(["lin", "kai"].into_iter().cycle()) {
            record.transfer(to, version, at(2 * version)).unwrap();
            let number = usize::try_from(version).unwrap();
            record = record::task(record, vec![returned(number)], at(2 * version + 1));
        }
        let record = record::task(record, vec![answers("ada", None)], at(20));
        let whole = record.read_out();
        let left = |text: &String| {
            let read: serde_json::Value = serde_json::from_str(text).unwrap();
            let left = &read["left_out"];
            left["versions"].is_u64() && left["answers"].is_null() && read["versions"].is_array()
        };
        let caps = (0..2 * whole.len()).rev();
        let capped = caps.map(|cap| record.read_out_within(cap)).find(left);
        let word = |text: &str| {
            let line = refused_line("ada", None, at(20), text);
            line.split(": ").nth(1).map(str::to_owned)
        };
        assert_eq!(word(&whole).as_deref(), Some("stale"));
        let capped = capped.expect("such a cap");
        assert_eq!(word(&capped).as_deref(), Some("invalid"));

        let read = vec![answers("ada", None), answers("rue", None)];
        let read = record::task(moving, read, at(4));
        let held = record::task(read, vec![returned(1)], at(5));
        let applying = record::task(held, vec![answers("kai", None)], at(6));
        let closed = record::task(applying, vec![], at(120)).read_out();
        let line = "request u-1: stale: the answer of ada did not count in the namespace ns of the \
                    server at 127.0.0.1:7233: the duty is kai's; the duty closed at \
                    2026-12-21T10:02:00.000Z, so nobody answers, and the result or the record says how \
                    it ended";
        assert_eq!(refused_line("ada", None, at(4), &closed), line);
    }

    /// Each cause that the record takes a version by has its own words in the step of a former holder's
    /// answer, by hand. The causes are the record's list, as its reader names it in the refusal of a
    /// word outside it. No answer meets `accepted`, the first version's, behind an earlier version, so
    /// it has none. Rejects a cause that the list gains with no row here, to which [`moved_by`] gives
    /// the words of a transfer.
    #[test]
    fn each_cause_of_a_version_has_its_words_for_a_former_holder() {
        let start = UNIX_EPOCH + Duration::from_secs(1_797_847_200);
        let text = accepted(r#""owner": "ada", "successor": "lin","#, start).read_out();
        let other = text.replacen("\"cause\": \"accepted\"", "\"cause\": \"other\"", 1);
        let refused = Record::read_in(&other).unwrap_err().to_string();
        let list = refused.split_once("expected one of [");
        let list = list.and_then(|(_, list)| list.split_once("], found \"other\""));
        let (list, _) = list.expect(&refused);
        let at = "at 2026-12-21T10:00:00.000Z";
        let words = [
            ("accepted", None),
            ("transfer", Some(format!("a transfer gave it to kai {at}"))),
            (
                "deadline",
                Some(format!("the duty's deadline handed it to kai {at}")),
            ),
            (
                "close",
                Some(format!("the duty closed {at}, so nobody answers")),
            ),
            ("resume", Some(format!("a resume took it up for kai {at}"))),
        ];
        for cause in list.split(", ") {
            let row = words.iter().find(|(word, _)| format!("{word:?}") == cause);
            let (cause, words) = row.expect("a cause of the record's list has no row here");
            let said = moved_by(&LastVersion {
                holder: (*cause != "close").then(|| "kai".to_owned()),
                cause,
                at: start,
            });
            let words = words.as_deref().unwrap_or_default();
            assert!(said.starts_with(words), "{cause}: {said}");
        }
    }

    /// The return of the install of the entry `number`.
    fn returned(number: usize) -> record::Event {
        let ended = record::Acted::Completed(PathBuf::from("/r/evidence.md"));
        record::Event::Installed { number, ended }
    }

    /// The line at status 1 of the one answer in `name`, naming `authority`, of a task at `at` that
    /// read two answers, by the read-out `text`.
    fn refused_line(name: &str, authority: Option<u64>, at: SystemTime, text: &str) -> String {
        let judged = Sent {
            name: name.to_owned(),
            version: authority,
            read: 2,
            ..sent(at)
        };
        let told = by(name, authority, |t| t.judged(&judged, Ok(text.to_owned())));
        assert_eq!((told.status, told.out), (1, false), "{}", told.line);
        told.line
    }

    /// An answer whose entry later refusals pushed out of its group's last three ends at 1 with no
    /// word, since its reason stands no longer, and with the counts that the read-out states, both
    /// groups' by hand: five answers of ada's behind a transfer of the duty to kai, a second apart,
    /// with four of a stranger's. Rejects such an answer read as one that no task judged, and a
    /// line that names a reason of another answer.
    #[test]
    fn an_answer_pushed_out_by_later_refusals_ends_at_1_with_the_counts() {
        let (start, mut record) = moved_to_kai(0);
        let at = |seconds| start + Duration::from_secs(seconds);
        for second in 5..10 {
            let mut read = vec![answers("ada", None)];
            read.extend((second > 5).then(|| answers("rue", None)));
            record = record::task(record, read, at(second));
        }
        let told = by_ada(None, |t| t.judged(&sent(at(5)), Ok(record.read_out())));
        let line =
            "request u-1: the answer of ada did not count in the namespace ns of the server \
                    at 127.0.0.1:7233: the task of 2026-12-21T10:00:05.000Z refused it, and later \
                    refusals pushed its entry, with the reason, out of the last 3 of its group, \
                    where the record counts of refused answers 5 in the name of ada and 4 in all \
                    others; `factory-runtime record --request u-1 --out -` shows the last of each \
                    group";
        let pushed = Told {
            status: 1,
            out: false,
            line: line.to_owned(),
        };
        assert_eq!(told, pushed);
    }

    /// A missing entry is told as pushed out only by a count of a group that can be the answer's own,
    /// its name's or that of all others. In an update whose tasks were taken as one the entry stands
    /// at another moment, beside a count of another holder's four answers: the end is 3. Rejects any
    /// group's count taken for the proof that this answer was refused and pushed out.
    #[test]
    fn a_count_of_another_names_group_pushes_no_answer_out() {
        let (start, record) = moved_to_kai(0);
        let at = |seconds| start + Duration::from_secs(seconds);
        let kai = (0..4).map(|_| answers("kai", Some(1))).collect();
        let record = record::task(record, kai, at(4));
        let record = record::task(record, vec![answers("ada", None)], at(5));
        assert!(record.read_out().contains("\"count\": 4"));
        let told = by_ada(None, |t| t.judged(&sent(at(3)), Ok(record.read_out())));
        assert_eq!(told.status, 3, "{}", told.line);
        let none = "the record holds no entry of it at that moment";
        assert!(told.line.contains(none), "{}", told.line);
    }

    /// A read-out of another version, as a later build's worker can give it, and one of none give no
    /// verdict: the counted answer of version 0 ends at 3 with the field named, by hand, and with
    /// `record` as the step. Rejects a reader that passes the version over, under which both count.
    #[test]
    fn a_read_out_of_another_version_gives_no_verdict() {
        let start = UNIX_EPOCH + Duration::from_secs(1_797_847_200);
        let at = |seconds| start + Duration::from_secs(seconds);
        let held = accepted(r#""owner": "ada", "successor": "lin","#, start);
        let text = record::task(held, vec![answers("ada", None)], at(2)).read_out();
        let told = |text: &str| by_ada(None, |t| t.judged(&sent(at(2)), Ok(text.to_owned())));
        assert_eq!(told(&text).status, 0);
        let version = "\"version\": 0,";
        for (other, why) in [("\"version\": 1,", "expected 0, found 1"), ("", "missing")] {
            let told = told(&text.replacen(version, other, 1));
            assert_eq!((told.status, told.out), (3, false), "{}", told.line);
            let line = format!(
                "its verdict was not read (the record does not read: field `version`: {why}): \
                 `factory-runtime record --request u-1 --out -`"
            );
            assert!(told.line.contains(&line), "{}", told.line);
        }
    }

    /// The ends at 3, each line by hand, one for each way in which no verdict was read: no
    /// completed task inside the bound, a made 50 milliseconds, and none before the engine ended the
    /// update; a read-out under a made cap that keeps no entry; an equal answer that an earlier task
    /// of the judging one's millisecond read, where the head ahead of that rule ends at 0; an entry at
    /// another moment alone, as where two tasks were taken as one; more answers at the task's time than
    /// it read, which can have pushed the own entry out; and a query that gave no value, or that the
    /// update refused, as one whose run a later build started from a carried record. Rejects a wait
    /// that never ends, `refused` for an answer that can have counted, and a line that offers the
    /// same command as the read of the verdict.
    #[tokio::test]
    async fn an_answer_whose_verdict_was_not_read_ends_at_3_and_says_why() {
        let bound = Duration::from_millis(50);
        let unseen = judging(bound, std::future::pending()).await.unwrap_err();
        assert_eq!(unseen, Unjudged::Unseen(" in 50ms".to_owned()));
        let refused = tonic::Status::unavailable("reset\n");
        let refused = async { Err(WorkflowInteractionError::Rpc(refused)) };
        let failed = judging(bound, refused).await.unwrap_err();
        assert!(matches!(&failed, Unjudged::Unseen(why) if why.contains("reset")));
        let closed = judging(bound, async { Ok(None) }).await.unwrap_err();

        let start = UNIX_EPOCH + Duration::from_secs(1_797_847_200);
        let at = |seconds| start + Duration::from_secs(seconds);
        let held = accepted(r#""owner": "ada", "successor": "lin","#, start);
        let counted = record::task(held, vec![answers("ada", None)], at(2));
        let capped = counted.read_out_within(0);
        let behind = at(2) + Duration::from_micros(500);
        let shared = record::task(counted.clone(), vec![answers("ada", None)], behind);
        let second = Sent {
            before: Some(at(2)),
            ..sent(behind)
        };
        let crowded = record::task(counted.clone(), vec![], at(121));
        let further = (0..4).map(|_| answers("ada", None)).collect();
        let crowded = record::task(crowded, further, at(122));
        let read = |judged: Sent, text| by_ada(None, |t| t.judged(&judged, text));
        let judged = "the task of 2026-12-21T10:00:02.000Z judged it, and";
        let record = "`factory-runtime record --request u-1 --out -`";
        let told = [
            (
                by_ada(None, |t| t.unjudged(unseen, None)),
                format!(
                    "no completed workflow task behind it was read in 50ms: the engine holds the \
                     answer, and {record}, once a worker of the namespace runs, shows its verdict \
                     under `answers`"
                ),
            ),
            (
                by_ada(None, |t| t.unjudged(closed, None)),
                format!(
                    "the engine ended the update with no workflow task that read it, so it counted \
                     for nothing: {record}, once a worker of the namespace runs, shows the update \
                     as its last task left it"
                ),
            ),
            (
                read(sent(at(2)), Ok(capped)),
                format!(
                    "{judged} the read-out under its cap left entries of `answers` out, and this \
                     answer's of that moment can be among them, so its verdict cannot be read there: \
                     {record} shows `open` and `result`, which a read-out holds whole at any size, \
                     and `actions` beside them, and part 11 of the contract says how each reads"
                ),
            ),
            (
                read(second, Ok(shared.read_out())),
                format!(
                    "{judged} another task of the update started in the same millisecond and read \
                     an equal answer, so the record's entries of that moment cannot be told apart: \
                     {record} shows the entries under `answers`"
                ),
            ),
            (
                read(sent(at(1)), Ok(counted.read_out())),
                format!(
                    "the task of 2026-12-21T10:00:01.000Z judged it, and the record holds no entry \
                     of it at that moment, as in an update that began under a build which gives a \
                     task no time of its own: {record} shows the entries under `answers`"
                ),
            ),
            (
                read(sent(at(122)), Ok(crowded.read_out())),
                format!(
                    "the task of 2026-12-21T10:02:02.000Z judged it, and answers that came behind \
                     that task stand at its time in the record and can have pushed its entry out, so \
                     its verdict cannot be told from theirs: {record} shows the entries under \
                     `answers`"
                ),
            ),
            (
                read(sent(at(2)), came(None)),
                format!(
                    "{judged} its verdict was not read (no worker gave the record in 15s): \
                     {record}, once a worker of the namespace runs, shows it under `answers`"
                ),
            ),
            (
                read(sent(at(2)), Err(Unread::Refused("no form".to_owned()))),
                format!(
                    "{judged} no record came: no form: {record} is refused alike and shows no \
                     verdict"
                ),
            ),
            (
                read(sent(at(2)), Err(Unread::Carried)),
                format!(
                    "{judged} no record came: a later build started this update's run from a \
                     carried record, which this build does not read; a worker of that build carries \
                     it on"
                ),
            ),
        ];
        for (told, why) in told {
            let line = format!(
                "request u-1: the answer of ada was taken in the namespace ns of the server at \
                 127.0.0.1:7233, and {why}; the same command again sends a second answer"
            );
            assert_eq!((told.status, told.out, told.line), (3, false, line));
        }
    }

    /// A call of `transfer` to kai in the namespace `ns` that expects `expect`, with the token `t-1`.
    fn call(expect: u64) -> Call<'static> {
        Call {
            id: "u-1",
            to: "kai",
            namespace: "ns",
            expect,
            token: "t-1".to_owned(),
        }
    }

    /// A taken outcome as `transfer` reads it, each line written here by hand from the ticket:
    /// its own and an earlier call's, the latter in the past tense behind `replayed`; an
    /// instruction laid over an open assignment and nothing asked over an open verification; and
    /// a move of another holder or version than the call's, which is none of this transfer's, at
    /// status 3. Rejects a replayed outcome told as the call's own (the ticket's item 4) and a
    /// script that trusts status 0 of another transfer's receipt (issue 90, #43's C26).
    #[test]
    fn a_transfer_tells_its_own_move_from_a_replayed_one_and_from_another() {
        let accepted = |version, holder: &str, token: &str, stage| Transferred::Accepted {
            version,
            holder: holder.to_owned(),
            token: token.to_owned(),
            stage,
        };
        let line = |status, out, line: &str| {
            Judged::Told(Told {
                status,
                out,
                line: line.to_owned(),
            })
        };
        let laid = "request u-1: version 2, moving to kai in the namespace ns; the record reads \
                    moving until the install has returned, and then an instruction is laid for kai \
                    at assignments/kai/u-1.md beside the result";
        let own = accepted(2, "kai", "t-1", Some(Stage::Assignment));
        assert_eq!(judge(&call(1), &own, false), line(0, true, laid));
        let asked = "request u-1: version 2, moving to kai in the namespace ns; the record reads \
                     moving until the install has returned, and kai is asked nothing: the \
                     verification that is open goes on";
        let over = accepted(2, "kai", "t-1", Some(Stage::Verification));
        assert_eq!(judge(&call(1), &over, false), line(0, true, asked));
        let replayed = "request u-1: replayed: version 2 went to kai in the namespace ns by an \
                        earlier call of this transfer, and an instruction was due for kai at \
                        assignments/kai/u-1.md beside the result once its install returned";
        let earlier = accepted(2, "kai", "t-0", Some(Stage::Assignment));
        assert_eq!(judge(&call(1), &earlier, false), line(0, true, replayed));
        let replayed = "request u-1: replayed: version 2 went to kai in the namespace ns by an \
                        earlier call of this transfer, and kai was asked nothing: the verification \
                        that was open went on";
        let earlier = accepted(2, "kai", "t-0", Some(Stage::Verification));
        assert_eq!(judge(&call(1), &earlier, false), line(0, true, replayed));
        for (version, holder) in [(3, "kai"), (2, "bob")] {
            let other = accepted(version, holder, "t-0", Some(Stage::Assignment));
            let none = format!(
                "request u-1: the server holds under this transfer's id the move of version \
                 {version} to {holder}, which is none of this transfer's; record shows how the \
                 duty stands"
            );
            assert_eq!(judge(&call(1), &other, false), line(3, false, &none));
        }
    }

    /// A refusal by value as `transfer` reads it: its own names the version it was judged at; an
    /// earlier call's reads in the past tense behind `replayed`, and where it was judged below the
    /// expected version the call may send it again; a refusal of the further id says that it is
    /// spent and what remains, as the call's end by that id's outcome reads it. Rejects a replayed
    /// refusal judged at the expected version or above sent again, a second sending behind a
    /// refusal of the call's own (the ticket's A1: the further id is sent only behind a replayed
    /// refusal), and the further id's outcome read as a first one, whose refusal names no spent
    /// id.
    #[test]
    fn a_refusal_names_the_version_it_was_judged_at_and_a_low_replay_may_be_sent_again() {
        let refused = |reason: &str, token: &str, version| Transferred::Refused {
            reason: reason.to_owned(),
            token: token.to_owned(),
            version,
        };
        // How a call that expects version 2 reads the outcome, and the line of its refusal.
        let read = |judged| match judged {
            Judged::Told(told) => ("told", told.line),
            Judged::Refused(end) => ("refused", end.line("u-1")),
            Judged::Below { judged, end } => {
                assert_eq!(judged, 1);
                ("below", end.line("u-1"))
            }
        };
        let read = |outcome| read(judge(&call(2), outcome, false));
        let behind = "expected version 2, the duty stands at version 1";
        let own = refused(behind, "t-1", 1);
        let line = "request u-1: early: refused at version 1: expected version 2, the duty stands \
                    at version 1; the same command again once the record reads version 2";
        assert_eq!(read(&own), ("refused", line.to_owned()));
        let earlier = refused(behind, "t-0", 1);
        let line = "request u-1: early: replayed: an earlier call of this transfer was refused at \
                    version 1, where the record said: expected version 2, the duty stands at \
                    version 1; the same command again once the record reads version 2";
        assert_eq!(read(&earlier), ("below", line.to_owned()));
        // Once the record reads a version past the one the call expects, and no outcome stands
        // under the further id, the same refusal's call is behind the record.
        let Judged::Below { end, .. } = judge(&call(2), &earlier, false) else {
            panic!("a replayed refusal below the expected version");
        };
        let line = "request u-1: stale: replayed: an earlier call of this transfer was refused at \
                    version 1, where the record said: expected version 2, the duty stands at \
                    version 1; read the record and send the transfer at the version it reads";
        assert_eq!(overtaken(end).line("u-1"), line);
        let ahead = refused("expected version 2, the duty stands at version 3", "t-0", 3);
        assert_eq!(read(&ahead).0, "refused");
        let stood = refused("the duty is closed", "t-0", 2);
        assert_eq!(read(&stood).0, "refused");
        let spent = "request u-1: stale: the further id of this transfer is spent, refused at \
                     version 3: expected version 2, the duty stands at version 3; what remains is \
                     the record, and a move at the version that stands";
        let again = refused("expected version 2, the duty stands at version 3", "t-1", 3);
        let settled = |outcome| settled(&call(2), outcome).unwrap_err().line("u-1");
        assert_eq!(settled(&again), spent);
        let spent = "request u-1: early: replayed: an earlier call spent the further id of this \
                     transfer, refused at version 1, where the record said: expected version 2, \
                     the duty stands at version 1; what remains is the record, and a move at the \
                     version that stands";
        assert_eq!(settled(&earlier), spent);
    }

    /// A record that a request of ada and lin was accepted with at `at`, or, with no pair, one
    /// that waits for its address: the duty's deadline 60 and the request's 120 seconds behind.
    fn accepted(pair: &str, at: SystemTime) -> Record {
        let text = format!(
            r#"{{"version": 0, "id": "u-1", "scope": "reports", "responsibility": "board",
                "target": "board", "change": "Add a row", {pair} "duty_deadline_seconds": 60,
                "deadline_seconds": 120, "result": "result.json"}}"#
        );
        let carried = serde_json::json!({ "path": "/r/request.json", "text": text });
        let request = Request::parse(serde_json::from_value(carried).unwrap()).unwrap();
        let record = Record::accept(request, at).unwrap();
        let laid = record::Event::Laid {
            name: "ada".to_owned(),
            version: 1,
            ended: record::Laying::Laid,
        };
        let laid = if pair.is_empty() { vec![] } else { vec![laid] };
        record::task(record, laid, at + Duration::from_secs(1))
    }

    /// The word and the next step of each refusal that the record itself gives a transfer, over
    /// records made by the record's own steps, each line by hand from the ticket: `stale` behind
    /// the record and `early` ahead of it; `early` until the record reads a holder for a duty that
    /// has none, also where the call expects the version 1 that such a record reads, and until its
    /// install has returned for a duty that a resume took up; `same` for the holder that stands;
    /// `ended` for a closed duty; and `invalid` for a name that no holder has. Rejects a version
    /// compared the wrong way round, an unassigned duty's step told by the version, and a changed
    /// reason of the record that the command no longer reads.
    #[test]
    fn each_refusal_of_the_record_has_its_word_and_its_next_step() {
        let start = UNIX_EPOCH + Duration::from_secs(1_797_847_200);
        let at = |seconds| start + Duration::from_secs(seconds);
        let pair = r#""owner": "ada", "successor": "lin","#;
        let mut moved = accepted(pair, start);
        moved.transfer("kai", 1, at(2)).unwrap();
        let resumes = accepted(pair, start).resume(at(3)).unwrap();
        let resumed = record::task(resumes.clone(), vec![], at(3));
        let closed = record::task(accepted(pair, start), vec![], at(121));
        let long = "k".repeat(201);
        let told = [
            (
                &moved,
                "rue",
                1,
                "stale: expected version 1, the duty stands at version 2; read \
                                the record and send the transfer at the version it reads",
            ),
            (
                &moved,
                "rue",
                4,
                "early: expected version 4, the duty stands at version 2; the same \
                                command again once the record reads version 4",
            ),
            (
                &accepted("", start),
                "kai",
                1,
                "early: the duty is unassigned; the same command again \
                                          once the record reads a holder",
            ),
            (
                &resumes,
                "kai",
                1,
                "early: the duty resumes from version 1 and takes no transfer \
                                  until its install returns; the same command again once that \
                                  install has returned",
            ),
            (
                &resumed,
                "kai",
                2,
                "early: the duty resumes at version 2 and takes no other until \
                                  its install returns: action 2 (install) reads open; the same \
                                  command again once that install has returned",
            ),
            (
                &moved,
                "kai",
                2,
                "same: kai holds the duty at version 2; read the record",
            ),
            (
                &closed,
                "kai",
                1,
                "ended: the duty is closed; it takes no further move: read the \
                                 result or the record",
            ),
            (
                &moved,
                "a b",
                2,
                "invalid: field `to`: expected ASCII letters, digits, - and _ \
                                alone, found \"a b\"; the same command again is refused alike",
            ),
            (
                &moved,
                &long,
                2,
                "invalid: a name of 201 bytes: expected at most 200; the same \
                                command again is refused alike",
            ),
        ];
        for (record, to, expect, line) in told {
            let call = Call {
                id: "u-1",
                to,
                namespace: "ns",
                expect,
                token: "t-1".to_owned(),
            };
            let reason = record.admission(to, expect).expect(line);
            let (word, next) = class(&call, &reason);
            let said = End::new(word, reason, next).line("u-1");
            assert_eq!(said, format!("request u-1: {line}"));
        }
    }

    /// The moment of a record of [`accepted`], and one of ada's and lin's that a transfer moved to
    /// kai at version 2, behind which the first `failed` of its installs failed.
    fn moved_to_kai(failed: usize) -> (SystemTime, Record) {
        let start = UNIX_EPOCH + Duration::from_secs(1_797_847_200);
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut record = accepted(r#""owner": "ada", "successor": "lin","#, start);
        record.transfer("kai", 1, at(2)).unwrap();
        for number in 1..=failed {
            let ended = record::Acted::Failed(None);
            let failed = record::Event::Installed { number, ended };
            record = record::task(record, vec![failed], at(3 * number as u64));
            record = record::task(record, vec![], at(3 * number as u64 + 2));
        }
        (start, record)
    }

    /// The line of a transfer to kai that the record refused at version 2, since kai holds the
    /// duty, by the record read behind it.
    fn to_its_holder(record: Option<&Record>) -> String {
        let holds = "kai holds the duty at version 2";
        let (word, next) = class(&call(2), holds);
        same(&call(2), End::new(word, holds, next), record).line("u-1")
    }

    /// A transfer to the holder that stands, while its version's install can still return or once
    /// it has: nothing is to do. Rejects a word that a failed install alone makes `invalid`.
    #[test]
    fn a_transfer_to_the_holder_leaves_nothing_to_do_while_its_install_can_return() {
        let line = "request u-1: same: kai holds the duty at version 2; nothing is to do";
        for failed in 0..3 {
            let (_, record) = moved_to_kai(failed);
            assert_eq!(to_its_holder(Some(&record)), line, "{failed} failed");
        }
        let (start, record) = moved_to_kai(0);
        let ended = record::Acted::Completed(PathBuf::from("/r/evidence.md"));
        let installed = record::Event::Installed { number: 1, ended };
        let held = record::task(record, vec![installed], start + Duration::from_secs(3));
        assert_eq!(to_its_holder(Some(&held)), line);
    }

    /// A transfer to the holder of a version whose three installs failed is `invalid`, and its line
    /// names the holder, the version, the failed installs and the way on. Rejects a word taken
    /// from the refusal's text alone, which says that nothing is to do over a duty that no repeat of
    /// the call moves.
    #[test]
    fn a_transfer_to_the_holder_is_invalid_once_its_versions_installs_are_spent() {
        let (_, record) = moved_to_kai(3);
        let line =
            "request u-1: invalid: kai holds the duty at version 2, whose installs failed; a \
                    transfer to another name takes version 3 and its install, and one from that \
                    name gives the duty back to kai";
        assert_eq!(to_its_holder(Some(&record)), line);
        let read = Record::read_in(&record.read_out()).expect("the read-out reads in");
        assert_eq!(to_its_holder(Some(&read)), line);
    }

    /// A transfer to the holder behind which no record came, or one whose duty another holds or
    /// that stands at another version by then: the line says which, and the step is the record.
    /// Rejects a record that did not come read as a duty with nothing to do, and one of a later
    /// version read as the refusal's.
    #[test]
    fn a_transfer_to_the_holder_names_the_record_where_none_came_or_the_duty_moved_on() {
        let step = "`factory-runtime record --request u-1 --out -` shows how it stands";
        let unread = "request u-1: same: kai holds the duty at version 2, and the record was not \
                      read behind that; ";
        assert_eq!(to_its_holder(None), format!("{unread}{step}"));
        let gone = "request u-1: same: kai holds the duty at version 2, and the duty has moved on \
                    since; ";
        let (start, mut record) = moved_to_kai(0);
        for (to, expect) in [("rue", 2), ("kai", 3)] {
            let at = start + Duration::from_secs(expect + 1);
            record.transfer(to, expect, at).unwrap();
            assert_eq!(
                to_its_holder(Some(&record)),
                format!("{gone}{step}"),
                "{to}"
            );
        }
    }

    /// A transfer to the holder behind which the record of another request came, with the
    /// refusal's holder at the refusal's version: the line is that of a record not read, whatever
    /// that record's installs, and the step is the record. Rejects a record taken by its holder
    /// and version alone, whose installs then give `invalid` or nothing to do over a duty it does
    /// not show, and an id compared with no regard to case.
    #[test]
    fn a_transfer_to_the_holder_takes_no_record_of_another_request() {
        let holds = "kai holds the duty at version 2";
        let asked = Call {
            id: "U-1",
            ..call(2)
        };
        let line = "request U-1: same: kai holds the duty at version 2, and the record was not \
                    read behind that; `factory-runtime record --request U-1 --out -` shows how it \
                    stands";
        for failed in [0, 3] {
            let (_, record) = moved_to_kai(failed);
            assert_eq!(record.request().id(), "u-1");
            let (word, next) = class(&asked, holds);
            let end = same(&asked, End::new(word, holds, next), Some(&record));
            assert_eq!(end.line("U-1"), line, "{failed} failed");
        }
    }

    /// The further id is one for an expected version and a name, and no first id takes its
    /// form: a first id is `transfer-<n>-<name>` with `<n>` a number, and `again` is none.
    /// Rejects a further id that a first id of another name can take, as `transfer-2-kai-again`
    /// is the first id of the name `kai-again`.
    #[test]
    fn the_further_id_is_one_for_its_version_and_name_and_no_first_id_takes_it() {
        assert_eq!(further(2, "kai"), "transfer-again-2-kai");
        assert_eq!(further(2, "kai"), further(2, "kai"));
        let first = further(2, "kai");
        let number = first
            .strip_prefix("transfer-")
            .and_then(|rest| rest.split('-').next());
        assert!(number.is_some_and(|n| n.parse::<u64>().is_err()), "{first}");
    }

    /// The update's input and outcomes as they travel, written here by hand: the input carries
    /// the call's token, a taken outcome the token and the stage behind it, a refusal the token
    /// and the version it was judged at. An input of the earlier form, with no token, is refused
    /// with no path for it (the ticket's declared break of replay).
    #[test]
    fn the_transfers_input_and_outcomes_carry_the_token_the_version_and_the_stage() {
        let input = Transfer {
            to: "kai".to_owned(),
            expect: 1,
            token: "t-1".to_owned(),
        };
        let text = serde_json::to_string(&input).unwrap();
        assert_eq!(text, r#"{"to":"kai","expect":1,"token":"t-1"}"#);
        assert!(serde_json::from_str::<Transfer>(r#"{"to":"kai","expect":1}"#).is_err());
        // The token is the call's own: behind the process's id, two calls of one process differ in
        // their first 64 bits as well. Rejects a token of the process's id alone, under which a call
        // reads an earlier call's outcome as its own, and one of the clock or a count, which two
        // hosts or two process namespaces can share: the server drops the second answer under it.
        let own = format!("{}-", std::process::id());
        let [first, second] = [(); 2].map(|()| {
            let token = workflow::token();
            let random = token.strip_prefix(&own).expect("the process's id");
            assert_eq!(random.len(), 32, "{token}");
            random[..16].to_owned()
        });
        assert_ne!(first, second);
        let taken =
            r#"{"accepted":{"version":2,"holder":"kai","token":"t-1","stage":"verification"}}"#;
        let read: Transferred = serde_json::from_str(taken).unwrap();
        let held = Transferred::Accepted {
            version: 2,
            holder: "kai".to_owned(),
            token: "t-1".to_owned(),
            stage: Some(Stage::Verification),
        };
        assert_eq!(read, held);
        let refused = r#"{"refused":{"reason":"the duty is closed","token":"t-1","version":3}}"#;
        let read: Transferred = serde_json::from_str(refused).unwrap();
        let held = Transferred::Refused {
            reason: "the duty is closed".to_owned(),
            token: "t-1".to_owned(),
            version: 3,
        };
        assert_eq!(read, held);
        let earlier = r#"{"accepted":{"version":2,"holder":"kai"}}"#;
        assert!(serde_json::from_str::<Transferred>(earlier).is_err());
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
            assert_eq!(refused("ns", "an-id", result, reply, None), told);
        }
    }

    /// Where the server gave the request that the update of the id was started from, a second
    /// request from another file is told the result's path that request named, open, ended or
    /// neither, and no path of its own file; no control character of that path reaches the
    /// terminal. Rejects a line that names the second file's `result`, where no result of that
    /// update ever stands, and one that prints the server's path as it came.
    #[test]
    fn a_second_request_is_told_the_path_that_the_updates_own_request_named() {
        let named = Path::new("/first/a\n\x1b[2J/result.json");
        let told = |status| {
            let reply = described(status);
            refused(
                "ns",
                "an-id",
                Path::new("/copy/r"),
                Some(&reply),
                Some(named),
            )
        };
        let begins = "request an-id did not start: the namespace ns holds";
        let stands =
            "its result will stand at /first/a\\n\\u{1b}[2J/result.json, the result's path \
                      that its own request named";
        assert_eq!(
            told(Some(1)),
            format!("{begins} an open update of this id, and an id serves one update; {stands}")
        );
        assert_eq!(
            told(Some(2)),
            format!(
                "{begins} an update of this id that has ended, and an id serves one update; where \
                 it wrote a result, that result stands at /first/a\\n\\u{{1b}}[2J/result.json, the \
                 `result` of the file it was started from"
            )
        );
        assert_eq!(
            told(None),
            format!(
                "{begins} an update of this id, open or ended, and an id serves one update; where \
                 it is open, {stands}"
            )
        );
    }

    /// Where the server gave no request of the update's own, the words behind a refusal by the
    /// files and those of [`refused`] name this file's path under its condition while the update is
    /// open, and no path once it ended; a result of the update's own at this file's path is told
    /// as it stands. A path that the update's request spelled with `/./` is another path. Rejects a
    /// missing answer read as this file's path, which says of an update that wrote its result
    /// elsewhere that it ended with no result, and paths compared part by part.
    #[test]
    fn an_update_whose_own_path_the_server_did_not_give_is_told_with_none() {
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let dir = base.join(format!("factory-runtime-named-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let text = r#"{"version": 0, "id": "an-id", "scope": "reports", "responsibility": "board",
            "target": "board", "change": "Add a row", "duty_deadline_seconds": 5,
            "deadline_seconds": 30, "result": "result.json"}"#;
        fs::write(dir.join("request.json"), text).unwrap();
        let request = Request::read(&dir.join("request.json")).unwrap();
        let path = dir.join("result.json");
        let (open, ended) = (added(true, None, &request), added(false, None, &request));
        let spelled = added(false, Some(&dir.join("./result.json")), &request);
        let result = r#"{"version": 0, "id": "an-id", "outcome": "failed",
            "failed_stage": "assignment", "live_adoption": "pending"}"#;
        fs::write(&path, result).unwrap();
        let own = [true, false].map(|open| added(open, None, &request));
        fs::remove_dir_all(&dir).unwrap();

        let path = path.display();
        let stands = format!(
            "its result will stand at the result's path that its own request named, which is {path} \
             where that update was started from this file and the file has not changed since"
        );
        let stood =
            "where it wrote a result, that result stands at the `result` of the file it was \
                     started from";
        assert_eq!(
            open,
            Some(format!("the update of this id is open, and {stands}"))
        );
        assert_eq!(
            ended,
            Some(format!("the update of this id has ended; {stood}"))
        );
        let spelled = spelled.expect("the ended update's words");
        assert!(
            spelled.contains(&format!("{}/./result.json, the `result`", dir.display())),
            "{spelled}"
        );
        let stands_now = format!("the update of this id is open, and its result stands at {path}");
        assert_eq!(own, [Some(stands_now), None]);
        let refused = |status| {
            let reply = described(Some(status));
            refused("ns", "an-id", request.result(), Some(&reply), None)
        };
        let begins = "request an-id did not start: the namespace ns holds";
        assert_eq!(
            refused(1),
            format!("{begins} an open update of this id, and an id serves one update; {stands}")
        );
        assert_eq!(
            refused(2),
            format!(
                "{begins} an update of this id that has ended, and an id serves one update; {stood}"
            )
        );
    }

    /// How the line of `request` names an end with no reply, each written by hand: a failure's
    /// innermost cause with its line feed and its escape escaped, as the reply's where an activity
    /// failed in its causes and as the update's own where none did; and an end at the engine's
    /// timeout. `tests/stack/refused_writes.rs` holds a termination and a cancel. Rejects a cause
    /// that reaches the terminal as it came, and a reader's refusal told as a reply that failed.
    #[test]
    fn an_end_with_no_reply_names_its_cause_with_no_control_character() {
        use temporalio_common::data_converters::{
            DefaultFailureConverter, FailureConverter, SerializationContextData as Context,
        };
        use temporalio_common::protos::temporal::api::failure::v1::{
            failure::FailureInfo, ActivityFailureInfo, Failure,
        };
        let cause = Failure::application_failure("/r: no\nfactory-runtime: \x1b[2J".into(), false);
        let around = |info| Failure {
            message: "the engine's words".to_owned(),
            cause: Some(Box::new(cause.clone())),
            failure_info: Some(info),
            ..Default::default()
        };
        let activity = around(FailureInfo::ActivityFailureInfo(
            ActivityFailureInfo::default(),
        ));
        let own = around(
            cause
                .failure_info
                .clone()
                .expect("an application's failure"),
        );
        let said = |failure: Failure| {
            let decoded = DefaultFailureConverter::default().to_error(
                failure,
                &Default::default(),
                &Context::None,
            );
            let failed = WorkflowGetResultError::Failed(decoded.unwrap().into());
            unreplied("an-id", &failed)
        };
        let line = |how: &str| {
            Some(format!(
                "; the engine ended this update with no reply ({how}); a result need not stand \
                 there, and `factory-runtime record --request an-id --out <file>` shows what the \
                 update did"
            ))
        };
        let told = "/r: no\\nfactory-runtime: \\u{1b}[2J";
        assert_eq!(
            said(activity),
            line(&format!("its reply's attempts failed: {told}"))
        );
        assert_eq!(said(own), line(&format!("failed: {told}")));
        let timed_out = unreplied("an-id", &WorkflowGetResultError::TimedOut);
        assert_eq!(timed_out, line("timed out"));
    }

    /// The guard of `record --out` over a request whose result is pending in `/proc`, a
    /// directory whose file system does not support the call that reads the folding rule: a name
    /// that differs from the result's by case alone is refused with the line that the two were
    /// not compared, which names the directory; the result's own name is refused as the result;
    /// and a name that differs by more than case passes. Each line by hand, up to the system's
    /// error. Rejects a guard that takes a comparison that failed for another name, behind which
    /// `record` writes at a name that can be the pending reply's (pull request 86, round C3).
    #[test]
    fn the_guard_refuses_a_name_equal_but_for_case_where_the_folding_rule_is_not_read() {
        let text = r#"{"version": 0, "id": "update-7", "scope": "reports", "responsibility": "board",
            "target": "board", "change": "Add a row", "duty_deadline_seconds": 5,
            "deadline_seconds": 30, "result": "factory-runtime-pending.json"}"#;
        let carried = serde_json::json!({ "path": "/proc/request.json", "text": text });
        let request = Request::parse(serde_json::from_value(carried).unwrap()).unwrap();
        let guarded = |out: &str| apart_from_result(&request, "update-7", Path::new(out));
        let uncompared = guarded("/proc/Factory-Runtime-Pending.json").unwrap_err();
        let line = "/proc/Factory-Runtime-Pending.json: not compared with the result: whether \
                    /proc folds case is not told: ";
        assert!(uncompared.starts_with(line), "{uncompared}");
        let named = "request update-7: invalid: /proc/factory-runtime-pending.json: --out names \
                     its result, and no record was written; choose a separate output file";
        assert_eq!(
            guarded("/proc/factory-runtime-pending.json"),
            Err(named.to_owned())
        );
        assert_eq!(guarded("/proc/factory-runtime-other.json"), Ok(()));
        // Two directories are looked up, and the line names the one whose lookup failed: the
        // output's, which does not stand, and then the result's, below a file. Rejects a line
        // that names `--out` alone (pull request 86, the second run's C5).
        let line = "/proc/none/factory-runtime-pending.json: not compared with the result: \
                    /proc/none: No such file or directory (os error 2)";
        let absent = guarded("/proc/none/factory-runtime-pending.json");
        assert_eq!(absent, Err(line.to_owned()));
        let below = text.replace("factory-runtime-pending", "version/factory-runtime-pending");
        let carried = serde_json::json!({ "path": "/proc/request.json", "text": below });
        let request = Request::parse(serde_json::from_value(carried).unwrap()).unwrap();
        let out = Path::new("/proc/factory-runtime-pending.json");
        let line = "/proc/factory-runtime-pending.json: not compared with the result: \
                    /proc/version: Not a directory (os error 20)";
        let below = apart_from_result(&request, "update-7", out);
        assert_eq!(below, Err(line.to_owned()));
    }

    /// The line behind a failed assignment, by hand, for a request that names its pair and for one
    /// that names none. A task that reads the holder's answer and then a transfer leaves that
    /// answer counted with no application started, so the line speaks of the application. Rejects
    /// the earlier words, that no answer counted, which the record of such an update contradicts.
    #[test]
    fn the_line_behind_a_failed_assignment_says_that_no_application_started() {
        let request = |pair: &str| {
            let text = format!(
                r#"{{"version": 0, "id": "update-7", "scope": "reports", "responsibility": "board",
                "target": "board", "change": "Add a row", {pair}"duty_deadline_seconds": 5,
                "deadline_seconds": 30, "result": "result.json"}}"#
            );
            let carried = serde_json::json!({ "path": "/r/request.json", "text": text });
            Request::parse(serde_json::from_value(carried).unwrap()).unwrap()
        };
        let said = |pair| reasons(&request(pair), Stage::Assignment, None);
        let laid = "or an instruction was not laid; an instruction that was laid stands under \
                    /r/assignments";
        assert_eq!(
            said(r#""owner": "ada", "successor": "lin", "#),
            format!(
                "no application started under a counted answer in the name of ada or of lin inside \
                 the request's deadlines, {laid}"
            )
        );
        assert_eq!(
            said(""),
            format!(
                "no application started under a counted answer of a holder that a worker resolved \
                 for the request's address inside the request's deadlines, no holder was resolved \
                 for it, {laid}"
            )
        );
    }

    /// The line behind a failed application by the effect that its result states, its end by hand:
    /// `applied` and `unread` ask for a read of the target ahead of a further request, and `absent`
    /// adds nothing; `the_lines_behind_an_unread_verification_name_no_new_id` holds the line behind
    /// a verification. Rejects a line behind `applied` that leaves its reader to a new `id`, under
    /// which the change that stands is applied again.
    #[test]
    fn the_line_behind_a_failed_application_asks_for_a_read_of_a_target_that_can_hold_the_change() {
        let text = r#"{"version": 0, "id": "update-7", "scope": "reports", "responsibility": "board",
            "target": "board", "change": "Add a row", "duty_deadline_seconds": 5,
            "deadline_seconds": 30, "result": "result.json"}"#;
        let carried = serde_json::json!({ "path": "/r/request.json", "text": text });
        let request = Request::parse(serde_json::from_value(carried).unwrap()).unwrap();
        let absent =
            "the files that the runs of the applier wrote, their instructions, their output \
                      and any evidence, stand under /r/runs/update-7; `factory-runtime record \
                      --request update-7 --out <file>` shows how each run ended, one that the \
                      request's deadline or a transfer left open among them";
        let read = "; the result says nothing more of the target than its effect states, and the \
                    application's entry in `record` names its outcome and any evidence: read the \
                    target, once no applier of that update can write, ahead of any further \
                    request, which under a new `id` applies the change again where it stands";
        let said = |effect| reasons(&request, Stage::Application, Some(effect));
        assert_eq!(said(Effect::Absent), absent);
        assert_eq!(said(Effect::Applied), format!("{absent}{read}"));
        assert_eq!(said(Effect::Unread), format!("{absent}{read}"));
    }

    /// The input of an update's start, written here by hand as one JSON object of `path` and
    /// `text`, gives the `result` of a request of the id, resolved against the directory of the
    /// file it was started from, and nothing for a request of another id, for bytes that are no
    /// request file and for none. The input of a resumed update's start, the object with the one
    /// field `record`, gives the `result` of the request that the record carries, by the same
    /// rule. Rejects a reader that takes a start from a request file alone, which names no path
    /// for a duty that a resume took up.
    #[test]
    fn the_starts_input_gives_the_result_path_of_a_request_of_the_id() {
        let text = r#"{\"version\": 0, \"id\": \"an-id\", \"scope\": \"reports\", \"responsibility\": \"board\", \"target\": \"board\", \"change\": \"Add a row\", \"owner\": \"ada\", \"successor\": \"lin\", \"duty_deadline_seconds\": 5, \"deadline_seconds\": 30, \"result\": \"out/result.json\"}"#;
        let input = format!(r#"{{"path": "/first/request.json", "text": "{text}"}}"#);
        let read = |id| started_from(input.as_bytes(), id);
        assert_eq!(read("an-id"), Some(PathBuf::from("/first/out/result.json")));
        assert_eq!(read("another-id"), None);
        let no_text = br#"{"path": "/first/request.json"}"#;
        assert_eq!(started_from(no_text, "an-id"), None);
        assert_eq!(started_from(b"", "an-id"), None);
        let request = Request::parse(serde_json::from_str(&input).unwrap()).unwrap();
        let record = Record::accept(request, UNIX_EPOCH + Duration::from_secs(1))
            .expect("the acceptance reads")
            .read_out();
        let resumed = serde_json::json!({ "record": record }).to_string();
        let read = |id| started_from(resumed.as_bytes(), id);
        assert_eq!(read("an-id"), Some(PathBuf::from("/first/out/result.json")));
        assert_eq!(read("another-id"), None);
        let no_record = br#"{"record": "{}"}"#;
        assert_eq!(started_from(no_record, "an-id"), None);
    }

    /// Of two questions asked at once, the one with no answer is passed over at the moment
    /// given, a made 50 milliseconds on, and the other's answer stands, whichever of the two it
    /// is; the case itself waits 5 seconds at most. Rejects a question asked with no bound of its
    /// own, behind which a refused `request` waits for a server that answers the other alone.
    #[tokio::test]
    async fn a_question_with_no_answer_holds_back_neither_the_other_nor_the_command() {
        let by = tokio::time::Instant::now() + Duration::from_millis(50);
        let never = std::future::pending::<u8>;
        let asked = async {
            let first = both_by(by, never(), async { 7 }).await;
            (first, both_by(by, async { 7 }, never()).await)
        };
        let answered = tokio::time::timeout(Duration::from_secs(5), asked).await;
        assert_eq!(answered.ok(), Some(((None, Some(7)), (Some(7), None))));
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
            name: TargetUpdate::run.name().to_owned(),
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

    /// A page of the engine's list with the runs `ids`, each of the run id `run-<id>`, which names
    /// the page `next` behind it, or none by an empty text.
    fn page(ids: &[&str], next: &str) -> ListWorkflowExecutionsResponse {
        ListWorkflowExecutionsResponse {
            executions: ids
                .iter()
                .map(|id| WorkflowExecutionInfo {
                    execution: Some(WorkflowExecution {
                        workflow_id: id.to_string(),
                        run_id: format!("run-{id}"),
                    }),
                    ..Default::default()
                })
                .collect(),
            next_page_token: next.into(),
        }
    }

    /// The list goes on behind each page that names a further one, an empty page among them, and
    /// ends behind the page that names none; a page that fails ends it with the failure, behind the
    /// runs ahead of it. Rejects a list that ends at its first page or at an empty one, which reads
    /// a part of the open updates as the whole, and a failed page read as the list's end.
    #[tokio::test]
    async fn the_list_follows_each_pages_token_to_the_last_page() {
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

    /// An activity reads as taken in each state in which a worker holds it: started, and started
    /// with its cancellation or its pause asked. One that is scheduled or paused, or whose state
    /// the engine does not tell, is held by none. A taken one names its start and any other its
    /// schedule, and a moment that the engine does not give reads `null`, the acceptance and the
    /// id among them. Rejects an activity that a worker still holds read as one that none has
    /// taken, a paused one read as held, and a moment of 1970 where the engine gives none.
    #[test]
    fn an_activity_is_taken_in_each_state_in_which_a_worker_holds_it() {
        use PendingActivityState::{
            CancelRequested, PauseRequested, Paused, Scheduled, Started, Unspecified,
        };
        let (due, begun) = ("2026-01-02T03:04:05.678Z", "2026-01-02T03:04:06.789Z");
        let states = [
            (Scheduled, false, due),
            (Started, true, begun),
            (CancelRequested, true, begun),
            (Paused, false, due),
            (PauseRequested, true, begun),
            (Unspecified, false, due),
        ];
        let mut reply = described(Some(WorkflowExecutionStatus::Running as i32));
        let activities = states.map(|(state, ..)| PendingActivityInfo {
            state: state.into(),
            scheduled_time: parse_rfc3339(due).map(Into::into),
            last_started_time: parse_rfc3339(begun).map(Into::into),
            ..Default::default()
        });
        reply.pending_activities = activities.into();
        reply.pending_activities.push(PendingActivityInfo {
            state: Started.into(),
            ..Default::default()
        });
        let item = |taken: bool, at: Option<&str>| {
            serde_json::json!({
                "kind": "other", "at": at, "taken": taken, "attempt": 0, "last_failed": false
            })
        };
        let mut items = states.map(|(_, taken, at)| item(taken, Some(at))).to_vec();
        items.push(item(true, None));
        assert_eq!(
            update_line(&reply),
            Some(serde_json::json!({ "id": null, "accepted_at": null, "pending": items }))
        );
    }

    /// `updates` ends at 3, with one line that names `--prefix`, behind a call that got no answer
    /// inside its bound, which `answered` ends there, and behind one that the engine refused for
    /// its rate; at 1, with the server's words and no such line, behind any other failed call; and
    /// at 0 with no line behind a whole read. A call answered inside its bound gives its answer.
    /// Rejects a call that waits with no bound; a bound's end or a refusal for the rate ended at
    /// 1, where `--prefix` would help; and a broken call ended at 3, where it would not.
    #[tokio::test]
    async fn updates_ends_at_3_behind_a_call_with_no_answer_or_refused_for_its_rate() {
        let bound = Duration::from_millis(20);
        let silent = std::future::pending::<Result<tonic::Response<()>, tonic::Status>>();
        let unanswered = tokio::time::timeout(Duration::from_secs(10), answered(bound, silent));
        let unanswered = unanswered.await.expect("the call ends at its bound");
        let answer = answered(bound, std::future::ready(Ok(tonic::Response::new(7))));
        assert_eq!(answer.await.ok(), Some(7));
        let ends = |read: Result<(), tonic::Status>| {
            let mut line = Vec::new();
            let ended = ended(&mut line, read);
            (ended, String::from_utf8(line).expect("a text"))
        };
        let part = |why: &str| {
            let line = format!(
                "factory-runtime: the read of the open updates stopped ahead of its end: {why}; \
                 the lines written are a part of them, and --prefix <text> reads fewer\n"
            );
            (Ok(ExitCode::from(3)), line)
        };
        assert_eq!(ends(unanswered), part("a call got no answer in 20ms"));
        let refused = tonic::Status::resource_exhausted("namespace rate limit exceeded");
        assert_eq!(ends(Err(refused)), part("namespace rate limit exceeded"));
        let broken = tonic::Status::unavailable("connection reset");
        let failed = "the read of the open updates failed: connection reset".to_owned();
        assert_eq!(ends(Err(broken)), (Err(failed), String::new()));
        assert_eq!(ends(Ok(())), (Ok(ExitCode::SUCCESS), String::new()));
    }

    /// The lines that a read wrote, each whole and with no line's end. The output refuses the
    /// line `refused`, counted from 0, and takes each later line again.
    #[derive(Default)]
    struct Taken {
        lines: Vec<String>,
        line: Vec<u8>,
        refused: Option<usize>,
    }

    impl Write for Taken {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.line.extend_from_slice(bytes);
            if let Some(line) = self.line.strip_suffix(b"\n") {
                let line = String::from_utf8(line.to_vec()).expect("a text");
                self.line.clear();
                if self.refused.take_if(|at| *at == self.lines.len()).is_some() {
                    return Err(ErrorKind::WouldBlock.into());
                }
                self.lines.push(line);
            }
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// The line of an open update `id` with nothing pending and no acceptance, by hand.
    fn row(id: &str) -> String {
        format!(r#"{{"accepted_at":null,"id":"{id}","pending":[]}}"#)
    }

    /// The engine's description of a task queue whose pollers last polled at each moment of `at`.
    fn polled(at: &[Option<&str>]) -> DescribeTaskQueueResponse {
        let poller = |at: &Option<&str>| PollerInfo {
            last_access_time: at.and_then(parse_rfc3339).map(Into::into),
            ..Default::default()
        };
        DescribeTaskQueueResponse {
            pollers: at.iter().map(poller).collect(),
            ..Default::default()
        }
    }

    /// One read of `updates` into `out`, of the namespace `made-up` and the ids that begin with
    /// `prefix`, over an engine written by hand, with how it ended and how many descriptions it
    /// asked for at once at most. The engine takes each question in the form written here by hand:
    /// a page of the list of the runs of the update's type that run or are paused, the first page
    /// once; the description of a listed run by its run id; and the description of the worker's
    /// task queue for workflow tasks. It lists the runs `a` to `e` on a first page and `f` to `h`
    /// on a second. Each is open, but `c` is gone since its page and `f` has closed, and the
    /// description of the run `refused`, where one is given, is refused for its rate. The earlier
    /// a run stands in the list, the later its description comes. `queue` is the engine's answer
    /// for the task queue.
    async fn read_from(
        out: &mut Taken,
        prefix: Option<&str>,
        refused: Option<&str>,
        queue: Result<DescribeTaskQueueResponse, tonic::Status>,
    ) -> (Result<(), Code>, usize) {
        let open = r#"WorkflowType = "TargetUpdate" AND ExecutionStatus IN ("Running", "Paused")"#;
        let open = match prefix {
            Some(prefix) => format!(r#"{open} AND WorkflowId STARTS_WITH "{prefix}""#),
            None => open.to_owned(),
        };
        let first = Cell::new(true);
        let pages = |asked: ListWorkflowExecutionsRequest| {
            assert_eq!((&*asked.namespace, &asked.query), ("made-up", &open));
            std::future::ready(match asked.next_page_token.as_slice() {
                b"" if first.replace(false) => Ok(page(&["a", "b", "c", "d", "e"], "2")),
                b"2" => Ok(page(&["f", "g", "h"], "")),
                other => panic!("no page names {other:?}, or the first is asked for twice"),
            })
        };
        let asked = Cell::new((0, 0));
        let describe = |run: DescribeWorkflowExecutionRequest| {
            let asked = &asked;
            async move {
                let (now, most) = asked.get();
                asked.set((now + 1, most.max(now + 1)));
                let (namespace, run) = (run.namespace, run.execution.expect("a run"));
                let listed = format!("run-{}", run.workflow_id);
                assert_eq!((&*namespace, &run.run_id), ("made-up", &listed));
                for _ in run.workflow_id.as_bytes()[0]..b'z' {
                    tokio::task::yield_now().await;
                }
                asked.set((asked.get().0 - 1, asked.get().1));
                let status = match &*run.workflow_id {
                    "c" => return Err(tonic::Status::not_found("no such run")),
                    id if Some(id) == refused => {
                        return Err(tonic::Status::resource_exhausted("busy"));
                    }
                    "f" => WorkflowExecutionStatus::Completed,
                    _ => WorkflowExecutionStatus::Running,
                };
                let mut reply = described(Some(status as i32));
                reply.workflow_execution_info.as_mut().unwrap().execution = Some(run);
                Ok(reply)
            }
        };
        let polls = |asked: DescribeTaskQueueRequest| {
            let kind = asked.task_queue_type();
            let named = (&*asked.namespace, asked.task_queue.map(|queue| queue.name));
            let workers = ("made-up", Some(TASK_QUEUE.to_owned()));
            assert_eq!((named, kind), (workers, TaskQueueType::Workflow));
            std::future::ready(queue)
        };
        let ended = read(out, "made-up", prefix, pages, describe, polls).await;
        (ended.map_err(|status| status.code()), asked.get().1)
    }

    /// A read of `updates` over an engine written by hand, of eight runs on two pages, whose
    /// answers come in the reverse of the list's order. The lines stand in the list's order, one
    /// for each open run and none for a run that is gone or has closed since its page, with four
    /// descriptions asked for at once and no more. The last line counts the lines and names the
    /// latest of the pollers' polls, or none where the engine names no poll, and the moment of the
    /// read. The engine refuses a question in another form than the read's own, with a prefix and
    /// with none; the pinned stack refuses a pause, so its case holds no paused update and the
    /// list's question here alone holds the read to one. Rejects lines in the order of the
    /// answers, every listed run asked about at once, a run that is gone failing the read, the
    /// earliest poll in the latest one's place, a last line that counts a run with no line, a list
    /// that leaves a paused update out or takes a run of another type, a page asked for with no
    /// token, which reads the first page for ever, a description of another run of the id than the
    /// listed one, and the poll for activities in the place of the one for workflow tasks.
    #[tokio::test]
    async fn a_read_of_updates_keeps_the_lists_order_and_names_the_latest_poll() {
        let (early, late) = ("2026-01-02T03:04:05.678Z", "2026-01-02T03:04:06.789Z");
        let before = rfc3339(SystemTime::now());
        let mut out = Taken::default();
        let queue = polled(&[Some(early), Some(late), None, Some(early)]);
        assert_eq!(
            read_from(&mut out, Some("north_"), None, Ok(queue)).await,
            (Ok(()), 4)
        );
        let last = out.lines.pop().expect("a last line");
        let last: serde_json::Value = serde_json::from_str(&last).expect("a JSON line");
        assert_eq!(out.lines, ["a", "b", "d", "e", "g", "h"].map(row));
        let read_at = last["read_at"].as_str().expect("a moment");
        let after = rfc3339(SystemTime::now());
        assert!(*before <= *read_at && *read_at <= *after, "{last}");
        let whole = serde_json::json!({ "updates": 6, "polled_at": late, "read_at": read_at });
        assert_eq!(last, whole);
        let mut out = Taken::default();
        let ended = read_from(&mut out, None, None, Ok(polled(&[]))).await;
        assert_eq!(ended.0, Ok(()));
        let last = out.lines.pop().expect("a last line");
        let last: serde_json::Value = serde_json::from_str(&last).expect("a JSON line");
        assert_eq!(last["polled_at"], serde_json::Value::Null);
    }

    /// A read of `updates` that does not reach its end writes no last line. A line that the
    /// output refuses ends it with no failure and with no later line, though the output takes one
    /// again. A description that the engine refuses for its rate, and a failed read of the latest
    /// poll, each end it with that failure, behind the lines ahead of it. Rejects a last line
    /// behind a refused line, a failed description read as a closed update, and a failed read of
    /// the poll told as no poll, each of which tells a part of the open updates as the whole.
    #[tokio::test]
    async fn a_read_of_updates_that_stops_writes_no_last_line() {
        let mut out = Taken {
            refused: Some(1),
            ..Default::default()
        };
        let ended = read_from(&mut out, None, None, Ok(polled(&[]))).await;
        assert_eq!(ended.0, Ok(()));
        assert_eq!(out.lines, ["a"].map(row));
        let mut out = Taken::default();
        let ended = read_from(&mut out, None, Some("e"), Ok(polled(&[])))
            .await
            .0;
        assert_eq!(ended, Err(Code::ResourceExhausted));
        assert_eq!(out.lines, ["a", "b", "d"].map(row));
        let mut out = Taken::default();
        let broken = Err(tonic::Status::unavailable("connection reset"));
        let ended = read_from(&mut out, None, None, broken).await.0;
        assert_eq!(ended, Err(Code::Unavailable));
        assert_eq!(out.lines, ["a", "b", "d", "e", "g", "h"].map(row));
    }

    /// Lays another call's record at `out`, at the mode a test set for it, once.
    /// Holds, once, that no entry stands at the path a test watches.
    pub(super) fn rival(out: &Path) {
        if let Some(watched) = WATCHED.take() {
            assert!(!watched.exists(), "{} stands", watched.display());
        }
        if let Some(act) = MEETS.take() {
            act(out);
        }
        if let Some(mode) = RIVAL.take() {
            fs::write(out, "another record\n").unwrap();
            fs::set_permissions(out, fs::Permissions::from_mode(mode)).unwrap();
        }
    }

    /// Lays a file at `out` whose access list reads `user::rw-, user:<the caller>:rw-, group::---,
    /// mask::rw-, other::---`, so that its mode reads 660.
    fn listed_file(out: &Path) {
        listing(out, [0x6_0002, 0x4, 0x6_0010, 0x20]);
    }

    /// Lays a file at `out` whose access list gives its owner `rw-` and holds the words of the
    /// caller by name, the owning group, the mask and the others.
    fn listing(out: &Path, [named, group, mask, other]: [u32; 4]) {
        fs::write(out, "a listed record\n").unwrap();
        let user = rustix::process::getuid().as_raw();
        // A version of 2, then each entry's tag and bits in one word, and its id.
        let words = [2, 0x6_0001, !0, named, user, group, !0, mask, !0, other, !0];
        let acl: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        let flags = rustix::fs::XattrFlags::empty();
        rustix::fs::setxattr(out, "system.posix_acl_access", &acl, flags).unwrap();
    }

    /// Holds that `replace` gives its staged file, ahead of the first byte, and the file it leaves
    /// at an output that `lay` laid the mode `bits`, where `rival` acts behind its lookup.
    fn meeting(tag: &str, lay: Act, rival: Act, bits: u32) {
        let base = std::env::temp_dir();
        let held = rustix::fs::getxattr_query(&base, "system.posix_acl_access");
        if held == Err(rustix::io::Errno::NOTSUP) {
            // The harness drops what `eprintln` writes in a case that passes.
            let line = format!("{tag}: skipped: no access list at {}", base.display());
            return writeln!(io::stderr(), "{line}").unwrap();
        }
        let dir = base.join(format!("factory-runtime-{tag}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let out = dir.join("record.json");
        lay(&out);
        MEETS.set(Some(rival));
        replace(&out, OsStr::new("record.json"), Path::new(""), "{}\n").unwrap();
        let mode = fs::symlink_metadata(&out).unwrap().mode();
        fs::set_permissions(&out, fs::Permissions::from_mode(0o600)).unwrap();
        let text = fs::read_to_string(&out).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        let found = format!("{:o} {mode:o} {text}", STAGED.take().unwrap().mode());
        let left = format!("100{bits:03o} 100{bits:03o} {{}}\n");
        assert_eq!(found, left, "{tag}");
    }

    /// A listed output that an owner-only file with no list replaces behind the lookup leaves its
    /// group nothing: 600, by hand; so does the copy of a handle opened ahead of the replacement, as
    /// the export's is. Rejects the one's mode, 660, joined to the other's missing list.
    #[test]
    fn a_listed_output_replaced_behind_a_lookup_gives_its_group_nothing() {
        let lone = |out: &Path| {
            let (source, rival) = (File::open(out).unwrap(), out.with_file_name("rival"));
            let copy = File::create(&rival).unwrap();
            fs::set_permissions(&rival, fs::Permissions::from_mode(0o600)).unwrap();
            fs::rename(&rival, out).unwrap();
            assert_eq!(carry(&copy, &source).unwrap(), 0o600);
        };
        meeting("lone", listed_file, lone, 0o600);
    }

    /// The same where the replacement is a whole second `replace` of that output.
    #[test]
    fn a_second_read_out_over_a_listed_output_gives_its_group_nothing() {
        let second = |out: &Path| replace(out, OsStr::new("b"), Path::new(""), "b\n").unwrap();
        meeting("second", listed_file, second, 0o600);
    }

    /// A link gives its listed target's bits, 600, and a listed file of 060, which its owner has no
    /// right to read, is replaced at 000. Rejects the link's own list, and a lookup that reads.
    #[test]
    fn a_listed_output_is_replaced_through_a_link_and_with_no_right_to_read_it() {
        let linked = |out: &Path| {
            listed_file(&out.with_file_name("kept"));
            std::os::unix::fs::symlink("kept", out).unwrap();
        };
        meeting("linked", linked, |_| (), 0o600);
        let shut = |out: &Path| {
            listed_file(out);
            fs::set_permissions(out, fs::Permissions::from_mode(0o060)).unwrap();
        };
        meeting("shut", shut, |_| (), 0o000);
    }

    /// A listed output of 644 whose list denies a user it names, or its own group under a mask that
    /// reads, is replaced at 600, by hand. Rejects a file that keeps the others' bits.
    #[test]
    fn a_listed_output_lends_its_owner_s_bits_alone() {
        let user = |out: &Path| listing(out, [0x2, 0x4_0004, 0x4_0010, 0x4_0020]);
        meeting("user", user, |_| (), 0o600);
        let group = |out: &Path| listing(out, [0x4_0002, 0x4, 0x4_0010, 0x4_0020]);
        meeting("group", group, |_| (), 0o600);
    }

    /// Runs the step a test set, once, behind the staging file's creation and ahead of its bits,
    /// its text and its publication at `out`.
    pub(super) fn staged(out: &Path) {
        if let Some(step) = STEP.take() {
            step(out);
        }
    }

    /// Lays another call's record at `out`, at `mode`.
    fn rival_at(out: &Path, mode: u32) {
        fs::write(out, "another record\n").unwrap();
        fs::set_permissions(out, fs::Permissions::from_mode(mode)).unwrap();
    }

    /// Where another call's record comes to stand at `out` between this call's lookup, which saw
    /// none, and its publication, the output keeps that first record's mode and holds this call's
    /// record whole: for a first record of mode 400, owner-only and narrower than any usual umask
    /// gives, and for one of mode 666, wider than any umask but 000 gives; with no such record, the
    /// mode is that of the request file the record names, set to 640 here by hand and holding the
    /// record's `request.text`, at umask 022 in a child. Rejects a rename over the record that came
    /// to stand, at this call's umask (round 2's panel finding C6), a new file at the umask's mode
    /// or at 600 whatever the request's (issue #83), and a lost link reported as success, which
    /// leaves the rival's record at the output (issue #124, part 4).
    #[test]
    fn replace_keeps_the_mode_of_a_record_that_came_to_stand_after_the_lookup() {
        let name = "replace_keeps_the_mode_of_a_record_that_came_to_stand_after_the_lookup";
        let Some(root) = child::body(module_path!(), name) else {
            return;
        };
        let (dir, request) = (root.join("out"), root.join("request.json"));
        fs::create_dir(&dir).unwrap();
        let out = dir.join("record.json");
        let said = "{\"id\": \"update-7\"}\n";
        fs::write(&request, said).unwrap();
        fs::set_permissions(&request, fs::Permissions::from_mode(0o640)).unwrap();
        let text = format!(
            "{}\n",
            serde_json::json!({ "request": { "path": request, "text": said } })
        );
        let found = [Some(0o400), Some(0o666), None].map(|mode| {
            STEP.set(mode.map(|mode| Box::new(move |out: &Path| rival_at(out, mode)) as Step));
            replace(&out, OsStr::new("record.json"), Path::new("r"), &text).unwrap();
            let (meta, written) = (fs::metadata(&out).unwrap(), fs::read_to_string(&out));
            let count = fs::read_dir(&dir).unwrap().count();
            fs::remove_file(&out).unwrap();
            (meta.mode() & 0o7777, written.unwrap(), count)
        });
        for ((mode, written, count), first) in found.into_iter().zip([0o400, 0o666, 0o640]) {
            assert_eq!(mode, first);
            assert_eq!(written, text);
            assert_eq!(count, 1, "no staging file stays");
        }
    }

    /// A new record whose text names no request file that an absolute path reaches with the
    /// record's `request.text` in it is its owner's alone, 600 by hand at umask 022 in a child, and
    /// holds the text whole: for a relative path to a file of the working directory, `script.sh`
    /// at 755, with its own bytes as the text; a device, `/dev/null`, with an empty text; a
    /// directory;
    /// a path to nothing; an empty regular file at 644 at an absolute path, with no text; a text
    /// with no path; and one that is no JSON. Rejects a mode taken from the working directory's
    /// file or from an entry that is no regular file, 644 for the script (the panel's C5 and C32)
    /// and for `/dev/null`, and a missing text taken for an empty file's, 644 (issue #124,
    /// decision 1).
    #[test]
    fn a_new_record_is_its_owners_alone_where_its_text_names_no_request_file() {
        let name = "a_new_record_is_its_owners_alone_where_its_text_names_no_request_file";
        let Some(dir) = child::body(module_path!(), name) else {
            return;
        };
        let (empty, out) = (dir.join("empty.json"), dir.join("out/record.json"));
        let script = "#!/bin/sh\n";
        fs::create_dir(dir.join("out"))
            .and_then(|()| fs::write(&empty, ""))
            .and_then(|()| fs::set_permissions(&empty, fs::Permissions::from_mode(0o644)))
            .and_then(|()| fs::write(dir.join("script.sh"), script))
            .and_then(|()| {
                fs::set_permissions(dir.join("script.sh"), fs::Permissions::from_mode(0o755))
            })
            .and_then(|()| std::env::set_current_dir(&dir))
            .unwrap();
        let empty = empty.to_str().unwrap();
        let named = [
            ("script.sh", Some(script)),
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
        for text in texts {
            replace(&out, OsStr::new("record.json"), Path::new("r"), text).unwrap();
            let written = fs::read_to_string(&out).unwrap();
            let mode = fs::metadata(&out).unwrap().mode() & 0o7777;
            let count = fs::read_dir(dir.join("out")).unwrap().count();
            fs::remove_file(&out).unwrap();
            assert_eq!((written.as_str(), mode, count), (text, 0o600, 1));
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
        let name = "a_reused_request_path_lends_its_bits_to_no_older_record_or_entry";
        let Some(dir) = child::body(module_path!(), name) else {
            return;
        };
        let mode = |path| fs::metadata(path).unwrap().mode() & 0o7777;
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
            replace(&out, OsStr::new("record.json"), Path::new("r"), &record).unwrap();
            let found = (fs::read_to_string(&out).unwrap(), mode(&out), older.modes());
            fs::remove_file(&out).unwrap();
            assert_eq!(found, (record.clone(), written, modes), "{text:?}");
        }
        // An allocation's read-out names no result: the file that its text names lends it nothing,
        // and no open of it is seen.
        use rustix::fs::inotify::{add_watch, init, CreateFlags, WatchFlags};
        let opens = init(CreateFlags::NONBLOCK).unwrap();
        add_watch(&opens, &path, WatchFlags::OPEN).unwrap();
        replace(&out, OsStr::new("record.json"), Path::new(""), &record).unwrap();
        let seen = io::Read::read(&mut File::from(opens), &mut [0; 512]).map_err(|e| e.kind());
        assert_eq!((mode(&out), seen), (0o600, Err(ErrorKind::WouldBlock)));
    }

    /// Where the result's final name is the first staging name, no file stands at it while the
    /// record is linked at `out`, nor while it is renamed over the record that stands. Rejects a
    /// staging name taken with no regard to the result's (the later review's finding on `publish`),
    /// and one that is the result's but for its case, which a directory can fold.
    #[test]
    fn replace_stages_no_file_at_the_result_s_name() {
        let dir = std::env::temp_dir().join(format!("factory-runtime-skip-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let staged = dir.join(format!("record.json.{}-0.tmp", std::process::id()));
        let folded = staged.with_extension("TMP");
        let out = dir.join("record.json");
        for result in [&staged, &staged, &folded, &folded] {
            let watched = staged.clone();
            STEP.set(Some(Box::new(move |_| {
                assert!(!watched.exists(), "{} stands", watched.display());
            })));
            replace(&out, OsStr::new("record.json"), result, "{}\n").unwrap();
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Where the result's final name is the first staging name in another ASCII letter case, which a
    /// directory that folds case holds as one entry, no file stands at that staging name while the
    /// record is linked at `out`, nor while it is renamed over the record that stands. It watches
    /// the name that `publish` would take, so it holds on a directory that folds no case as well.
    /// Rejects a staging name told from the result's by its exact bytes (issue #186).
    #[test]
    fn replace_stages_no_file_at_the_result_s_name_in_another_letter_case() {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!("factory-runtime-skip-case-{pid}"));
        fs::create_dir(&dir).unwrap();
        let result = dir.join(format!("RECORD.JSON.{pid}-0.TMP"));
        let staged = dir.join(format!("record.json.{pid}-0.tmp"));
        let out = dir.join("record.json");
        for _ in 0..2 {
            let watched = staged.clone();
            STEP.set(Some(Box::new(move |_| {
                assert!(!watched.exists(), "{} stands", watched.display());
            })));
            replace(&out, OsStr::new("record.json"), &result, "{}\n").unwrap();
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Files that stand at the first staging name and beside it, the process's own, stay as they
    /// were, and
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

    /// The record that replaces an owner-only file at `out` stays owner-only, and so is its staging
    /// file from its creation on, 600 by hand while it has no other bits yet. Rejects a new file
    /// left at the caller's umask, which no usual umask makes read-only for its owner alone
    /// (panel finding C3), and a staging file created at the umask's mode and narrowed behind it
    /// (issue 65, round 2's C8).
    #[test]
    fn replace_keeps_the_permission_bits_of_the_file_it_replaces() {
        let name = "replace_keeps_the_permission_bits_of_the_file_it_replaces";
        let Some(dir) = child::body(module_path!(), name) else {
            return;
        };
        let (out, request) = (dir.join("record.json"), dir.join("request.json"));
        let said = "{\"id\": \"update-7\"}\n";
        fs::write(&request, said).unwrap();
        fs::set_permissions(&request, fs::Permissions::from_mode(0o644)).unwrap();
        let text = serde_json::json!({ "request": { "path": request, "text": said } }).to_string();
        fs::write(&out, "an earlier record\n").unwrap();
        fs::set_permissions(&out, fs::Permissions::from_mode(0o400)).unwrap();
        let staging = dir.join(format!("record.json.{}-0.tmp", std::process::id()));
        STEP.set(Some(Box::new(move |_| {
            let mode = fs::metadata(&staging).unwrap().mode() & 0o7777;
            assert_eq!(mode, 0o600, "the staging file's mode at its creation");
        })));
        replace(&out, OsStr::new("record.json"), Path::new("r"), &text).unwrap();
        let mode = fs::metadata(&out).unwrap().permissions().mode() & 0o7777;
        let written = fs::read_to_string(&out).unwrap();
        assert_eq!(written, text);
        assert_eq!(mode, 0o400);
    }

    /// A rename that the file system refuses fails with the output's path, removes this call's
    /// staging file and leaves the entry that stands: here a directory that takes the place of the
    /// file at `out` behind the lookup, as no rename puts a file over one. Rejects a failed
    /// rename reported as success, and one that leaves its staging file (issue 65, round 1's C5
    /// and round 2's C7).
    #[test]
    fn replace_behind_a_refused_rename_leaves_no_staging_file_and_says_so() {
        let root = std::env::temp_dir();
        let dir = root.join(format!("factory-runtime-refused-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let out = dir.join("record.json");
        fs::write(&out, "an earlier record\n").unwrap();
        STEP.set(Some(Box::new(|out: &Path| {
            fs::remove_file(out).unwrap();
            fs::create_dir(out).unwrap();
            fs::write(out.join("kept"), "").unwrap();
        })));
        let refused = replace(&out, OsStr::new("record.json"), Path::new(""), "{}\n");
        let count = fs::read_dir(&dir).unwrap().count();
        let kept = out.join("kept").exists();
        fs::remove_dir_all(&dir).unwrap();
        let refused = refused.unwrap_err();
        assert!(
            refused.starts_with(&format!("{}: ", out.display())),
            "{refused}"
        );
        assert_eq!((count, kept), (1, true));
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

    /// A read-out at a file name of 255 bytes, the most a file system of the README's platform
    /// takes, is written: linked where nothing stands there, and renamed over the file that then
    /// stands, with no staging file left. Rejects a staging name made of the whole name and a
    /// suffix, which the file system refuses for its length, so that `record` writes nothing at
    /// a name that `--out` may hold and the export's `--to` takes.
    #[test]
    fn replace_writes_at_a_name_of_255_bytes() {
        let dir = std::env::temp_dir().join(format!("factory-runtime-long-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let name = "r".repeat(255);
        let out = dir.join(&name);
        let linked = replace(&out, OsStr::new(&name), Path::new(""), "{}\n");
        let renamed = replace(&out, OsStr::new(&name), Path::new(""), "{}\n\n");
        let written = fs::read_to_string(&out).ok();
        let count = fs::read_dir(&dir).unwrap().count();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!((linked, renamed), (Ok(()), Ok(())));
        assert_eq!(written.as_deref(), Some("{}\n\n"));
        assert_eq!(count, 1, "no staging file stays");
    }

    /// The export's staging name, and a read-out's as it stands beside `out`, hold whole characters
    /// alone, whichever byte of a character of four the cut meets, and the first 252 bytes at least;
    /// a name that is not UTF-8 fills its 255. Rejects a cut at a count of bytes alone, whose name
    /// a directory that takes UTF-8 alone refuses.
    #[test]
    fn a_staging_name_is_cut_between_characters() {
        let dir = std::env::temp_dir().join(format!("factory-runtime-cut-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        for lead in ["", "r", "rr", "rrr"] {
            let out = dir.join(format!("{lead}{}", "\u{1f600}".repeat(63)));
            let made = checkpoint::staging(&out).unwrap();
            assert!(made.to_str().is_some() && made.file_name().unwrap().len() > 251);
            MEETS.set(Some(|out| {
                let mut stand = fs::read_dir(out.parent().unwrap()).unwrap();
                assert!(stand.all(|entry| entry.unwrap().file_name().to_str().is_some()));
            }));
            replace(&out, out.file_name().unwrap(), Path::new(""), "{}\n").unwrap();
        }
        fs::remove_dir_all(&dir).unwrap();
        let bytes = checkpoint::staging(Path::new(OsStr::from_bytes(&[0xff; 255]))).unwrap();
        assert_eq!(bytes.as_os_str().len(), 255);
    }

    /// A new read-out and the export's four entries ask the directory they are made in. By hand, for
    /// a request file whose ACL denies its group: 640 and 750 where that directory alone holds a
    /// default ACL, 600 and 700 where the result's alone does. Rejects a question put to the
    /// result's directory. Skipped where no ACL is kept. The umask, 022, is set in a child: the
    /// caller's own, at 077, takes the group's bits off the modes of the first row.
    #[test]
    fn a_read_out_and_an_export_ask_the_directory_they_are_made_in() {
        use factory_runtime::update::record::{transition, Event, Laying, Record};
        const CHILD: &str = "FACTORY_RUNTIME_APART";
        if std::env::var_os(CHILD).is_none() {
            let name = "tests::a_read_out_and_an_export_ask_the_directory_they_are_made_in";
            let child = std::process::Command::new("sh")
                .args(["-c", r#"umask 022 && exec "$@""#, "sh"])
                .arg(std::env::current_exe().unwrap())
                .args(["--exact", name, "--nocapture"])
                .env(CHILD, "")
                .output()
                .unwrap();
            let printed = String::from_utf8_lossy(&child.stdout);
            eprint!("{}", String::from_utf8_lossy(&child.stderr));
            assert!(child.status.success(), "{printed}");
            assert!(printed.contains("1 passed"), "{printed}");
            return;
        }
        let dir = std::path::absolute(std::env::temp_dir()).unwrap();
        let dir = dir.join(format!("factory-runtime-apart-{}", std::process::id()));
        let (path, out) = (dir.join("request.json"), dir.join("out"));
        let user = rustix::process::getuid().as_raw();
        // `user::rwx, user:<the caller>:r-x, group::---, mask::r-x, other::---`, for all three.
        let words = [2, 0x7_0001, !0, 0x5_0002, user, 4, !0, 0x5_0010, !0, 32, !0];
        let acl: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        let none = rustix::fs::XattrFlags::empty();
        for (shared, bits, dirs) in [("out", 0o640, 0o750), ("result", 0o600, 0o700)] {
            fs::create_dir_all(dir.join("result/assignments/ada")).unwrap();
            fs::create_dir(&out).unwrap();
            let text = r#"{"version": 0, "id": "a", "scope": "s", "responsibility": "b", "target": "t",
                "change": "c", "owner": "ada", "successor": "lin", "duty_deadline_seconds": 5,
                "deadline_seconds": 30, "result": "result/r.json"}"#;
            fs::write(&path, text).unwrap();
            if let Err(e) = rustix::fs::setxattr(&path, "system.posix_acl_access", &acl, none) {
                fs::remove_dir_all(&dir).unwrap();
                return eprintln!("acl: skipped: no ACL here: {e}");
            }
            rustix::fs::setxattr(dir.join(shared), "system.posix_acl_default", &acl, none).unwrap();
            let request = Request::read(&path).unwrap();
            fs::write(request.instruction("ada"), "").unwrap();
            let laid = Event::Laid {
                name: "ada".to_owned(),
                version: 1,
                ended: Laying::Laid,
            };
            let record = transition(
                Record::accept(request, UNIX_EPOCH).expect("the acceptance reads"),
                &laid,
                UNIX_EPOCH,
            );
            let text = record.read_out();
            let result = record.request().result();
            replace(&out.join("r"), OsStr::new("r"), result, &text).unwrap();
            let read = async || Ok::<_, String>(text.clone());
            let (to, staging) = (out.join("set"), out.join(".set.export-1-2-3"));
            let export = checkpoint::export(&to, &staging, read, |_| false);
            futures::executor::block_on(export).unwrap();
            let mode = |entry| fs::metadata(out.join(entry)).unwrap().mode() & 0o777;
            assert_eq!(
                ["r", "set/record.json", "set/manifest.json"].map(mode),
                [bits; 3]
            );
            assert_eq!(["set", "set/files"].map(mode), [dirs; 2]);
            fs::remove_dir_all(&dir).unwrap();
        }
    }

    /// The export's read of request `a` that brings the record of request `b`, at a safe pause and
    /// with its file in place, is refused with both ids and stages nothing; asked for `b`, the same
    /// record is exported. Rejects a read that hands on any record that reads in, whose set stands
    /// under a line that names `a`.
    #[test]
    fn an_export_refuses_the_record_of_another_request() {
        use factory_runtime::update::record::{transition, Event, Laying, Record};
        let dir =
            std::env::temp_dir().join(format!("factory-runtime-other-{}", std::process::id()));
        let text = r#"{"version": 0, "id": "b", "scope": "s", "responsibility": "b", "target": "t",
            "change": "c", "owner": "ada", "successor": "lin", "duty_deadline_seconds": 5,
            "deadline_seconds": 30, "result": "r.json"}"#;
        fs::create_dir_all(dir.join("assignments/ada")).unwrap();
        fs::write(dir.join("request.json"), text).unwrap();
        fs::write(dir.join("assignments/ada/b.md"), "").unwrap();
        let laid = Event::Laid {
            name: "ada".to_owned(),
            version: 1,
            ended: Laying::Laid,
        };
        let request = Request::read(&dir.join("request.json")).unwrap();
        let record = Record::accept(request, UNIX_EPOCH).unwrap();
        let text = transition(record, &laid, UNIX_EPOCH).read_out();
        let (to, staging) = (dir.join("set"), dir.join(".set.export-1-2-3"));
        let [refused, exported] = ["a", "b"].map(|id| {
            let read = async || asked(id, text.clone());
            let export = checkpoint::export(&to, &staging, read, |_| false);
            let ended = futures::executor::block_on(export);
            (ended, fs::read_dir(&dir).unwrap().count())
        });
        fs::remove_dir_all(&dir).unwrap();
        let line = "the record that came for request a is that of request b; no set was written";
        assert_eq!(refused, (Err(line.to_owned()), 2));
        assert_eq!(exported, (Ok(()), 3));
    }

    /// The read-out that came for request `a` and carries request `b` is refused by `record`'s look
    /// at it, which stands ahead of each write to `--out` or standard output, as `invalid` with both
    /// ids; asked for `b`, the same text gives its request. Rejects a read that hands on any record
    /// that carries a request, and a file judged by the paths of `b` at status 0.
    #[test]
    fn a_record_refuses_the_record_of_another_request() {
        let text = r#"{"version": 0, "id": "b", "scope": "s", "responsibility": "b", "target": "t",
            "change": "c", "owner": "ada", "successor": "lin", "duty_deadline_seconds": 5,
            "deadline_seconds": 30, "result": "r.json"}"#;
        let request = serde_json::json!({ "path": "/updates/b.json", "text": text });
        let read_out = serde_json::json!({ "request": request }).to_string();
        let [refused, handed] =
            ["a", "b"].map(|id| checked(id, &read_out).map(|request| request.id().to_owned()));
        let line =
            "request a: invalid: the record that came is that of request b, and no record was \
                    written; the same command again is refused alike";
        assert_eq!(refused, Err(line.to_owned()));
        assert_eq!(handed, Ok("b".to_owned()));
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

    /// A change that the engine did not take, by hand: at the engine's limit of signals of one
    /// run `allocate` ends with an error, so at status 1, whose line says that the change was not
    /// taken, and a failed call leaves the change with no outcome, by its cause. Rejects the
    /// limit read as no outcome, at status 3, whose line sends the caller to the same command
    /// again, which the engine refuses again.
    #[test]
    fn a_change_refused_at_the_engines_limit_of_signals_ends_allocate_with_its_own_line() {
        let full = unsent(workflow::Unsent::Full).expect_err("an end at status 1");
        assert!(full.contains("the change was not taken"), "{full}");
        let failed = unsent(workflow::Unsent::Failed("Unavailable"));
        let cause = "the call that sent it failed: Unavailable";
        assert_eq!(failed, Ok(Err(cause.to_owned())));
    }

    /// What the line at the worker's start says of its holders file, by hand from the contract's
    /// part 6: the path as it was given, or that there is none. Rejects a line that names no file.
    #[test]
    fn the_line_of_the_start_names_the_holders_file_or_says_that_there_is_none() {
        assert_eq!(
            resolves(Some(Path::new("../conf/holders.json"))),
            ", and resolves an address by the holders file ../conf/holders.json"
        );
        assert_eq!(
            resolves(None),
            ", and was given no holders file, so it resolves no address"
        );
    }

    /// The stop's two forms by the count of what the worker has begun, each by hand from the
    /// contract's part 6. Rejects the form of a worker that runs no command above a count of 0.
    #[test]
    fn the_line_of_the_stop_says_whether_a_command_runs() {
        let idle = "the worker stops: it runs no command now, takes no new task but one that a \
                    poll standing at the signal still hands it, and ends once the server has \
                    ended its polls";
        let busy = "the worker stops: it polls for no new task, runs one that a poll standing at \
                    the signal still hands it, and waits for the commands it runs, each of which \
                    it stops at its attempt's limit of 60 seconds";
        assert_eq!([0, 1, 100].map(stops), [idle, busy, busy]);
    }

    /// A failed run's line names the run that the library holds no workflow for, from the end of
    /// the error's source, and any other error keeps the library's message alone: a source that
    /// names a run elsewhere, one whose last word is no run's id, by its letters or by its length,
    /// short or long, and an error of the validation, whose own text is the library's line of it
    /// with the server's status, which names a run here.
    /// Each text is by hand. Rejects a run's id read from another error's text, a last word
    /// taken for one by its length alone or by its letters alone, and a line that keeps the
    /// message of a failed activation alone and loses that of a failed validation.
    #[test]
    fn a_failed_runs_line_names_the_run_that_this_build_cannot_create() {
        let run = "0194f0c2-7d1e-7a55-9b1c-3f2e5d6c7b8a";
        let failed = |source: String| {
            why(&WorkerRunError::Fatal {
                message: "workflow activation processing failed".to_owned(),
                source: source.into(),
            })
        };
        assert_eq!(
            failed(format!(
                "Got activation for unknown workflow x for unknown workflow {run}"
            )),
            "a read reached run 0194f0c2-7d1e-7a55-9b1c-3f2e5d6c7b8a, whose workflow this build \
             cannot create; a worker of the build that started that run serves it, and the engine \
             names the run's workflow and type: workflow activation processing failed"
        );
        for other in [
            format!("no word for unknown workflow {run} of this build"),
            "no word for unknown workflow held-by-no-worker".to_owned(),
            "no word for unknown workflow held-by-no-worker-of-this-builds-own".to_owned(),
            "no word for unknown workflow 0194f0c2-7d1e-7a55-9b1c".to_owned(),
            format!("no word for unknown workflow {run}0"),
            format!("the completion of {run} failed"),
        ] {
            assert_eq!(failed(other), "workflow activation processing failed");
        }
        let status = format!("no namespace for unknown workflow {run}");
        let refused = WorkerRunError::Validation(WorkerValidationError::NamespaceDescribeError {
            source: tonic::Status::not_found(status),
            namespace: "absent".to_owned(),
        });
        assert_eq!(
            why(&refused),
            "worker validation failed: namespace absent was not found or otherwise could not be \
             described: code: 'Some requested entity was not found', message: \"no namespace for \
             unknown workflow 0194f0c2-7d1e-7a55-9b1c-3f2e5d6c7b8a\""
        );
    }

    /// The worker's look at its start for a command's program, over a directory of the case's own,
    /// each line by hand from the contract's part 6. It finds none for a name that no directory of
    /// `PATH` holds, for a path that names no file, for one that names a directory and for a file
    /// with no execute bit; it finds a program in a later directory of `PATH` behind an entry of
    /// that name that is none, and one by its path; and with `PATH` unset it says nothing of a name
    /// alone. Rejects a worker with no word of a program
    /// that does not stand, and a look that ends at the first directory or takes a directory.
    #[test]
    fn a_program_that_no_start_would_find_is_told_at_the_workers_start() {
        let dir = std::env::temp_dir().join(format!("factory-runtime-look-{}", std::process::id()));
        fs::create_dir_all(dir.join("first/apply-tool")).unwrap();
        fs::create_dir(dir.join("later")).unwrap();
        let file = |name: &str, bits| {
            fs::write(dir.join(name), "#!/bin/sh\n").unwrap();
            fs::set_permissions(dir.join(name), fs::Permissions::from_mode(bits)).unwrap();
        };
        file("later/apply-tool", 0o755);
        file("later/plain", 0o644);
        let path = std::env::join_paths([dir.join("first"), dir.join("later")]).unwrap();
        let look = |program: &str| unstartable("--apply", program, Some(&path));
        let at = |name: &str| dir.join(name).display().to_string();
        assert_eq!(look("apply-tool"), None);
        assert_eq!(look(&at("later/apply-tool")), None);
        assert_eq!(unstartable("--apply", "aply-tool", None), None);
        for name in ["aply-tool", "plain"] {
            let line = format!(
                "the worker cannot start the program `{name}` of --apply: it finds no file of \
                 that name in a directory of its PATH that it may execute; it serves on, and each \
                 run of that command fails until one stands"
            );
            assert_eq!(look(name), Some(line));
        }
        for name in ["later/aply-tool", "first/apply-tool", "later/plain"].map(at) {
            let line = format!(
                "the worker cannot start the program `{name}` of --apply: it finds no file at \
                 that path that it may execute; it serves on, and each run of that command fails \
                 until one stands"
            );
            assert_eq!(look(&name), Some(line));
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    /// A look that does not end holds the worker's start no longer than its limit and gives no
    /// answer, and one that ends gives its own. Rejects a look made on the thread of the start,
    /// which gives this case's look its answer behind its 10 seconds.
    #[test]
    fn a_look_that_does_not_end_gives_no_answer_and_holds_nothing_back() {
        let (let_go, held) = std::sync::mpsc::channel::<()>();
        let look = move || held.recv_timeout(Duration::from_secs(10)).is_ok();
        assert_eq!(answered_in(Duration::from_millis(50), look), None);
        drop(let_go);
        assert_eq!(answered_in(Duration::from_secs(30), || 7), Some(7));
    }

    /// The duties are served to their own end behind a failure of the allocation's worker, and
    /// their end stops an allocation's worker that still serves and is the one returned. Rejects a
    /// failure of the allocation that ends or stops the duties, or is returned as the worker's own,
    /// and an allocation's worker that outlives the duties'.
    #[tokio::test]
    async fn the_duties_outlive_a_failure_of_the_allocation_and_end_it() {
        let ended = tokio::sync::Semaphore::new(0);
        let end = || ended.add_permits(1);
        let served = async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            assert_eq!(ended.available_permits(), 0, "the duties were stopped");
            Ok(())
        };
        assert_eq!(
            both(served, async { Err("the allocation") }, end).await,
            Ok(())
        );
        assert_eq!(ended.available_permits(), 1);
        ended.forget_permits(1);
        let serving = async { ended.acquire().await.map(|_| ()).map_err(|_| "closed") };
        let ran = both(async { Err("the duties") }, serving, end);
        let ran = tokio::time::timeout(Duration::from_secs(5), ran).await;
        assert_eq!(ran, Ok(Err("the duties")));
    }
}
