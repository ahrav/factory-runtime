//! The binary `factory-runtime`: the worker, the request, the answer, the transfer and the record
//! of one dashboard update, and the change and the read-out of a namespace's allocation.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use factory_runtime::allocation::record::read_back;
use factory_runtime::allocation::Limits;
use factory_runtime::connection::Error::Connect;
use factory_runtime::connection::Target;
use factory_runtime::update::{
    check_id, modes, read_text, FormatError, Holders, Outcome, Request, UpdateResult,
};
use factory_runtime::workflow::{
    self, Activities, Allocation, Change, DashboardUpdate, Standing, Transfer, Transferred,
    HEARTBEAT_INTERVAL, TASK_QUEUE,
};
use temporalio_client::errors::{WorkflowQueryError, WorkflowUpdateError};
use temporalio_client::tonic::Code;
use temporalio_client::{
    Client, WorkflowExecuteUpdateOptions, WorkflowGetResultOptions, WorkflowQueryOptions,
};
use temporalio_common::worker::WorkerDeploymentOptions;
use temporalio_sdk::{Runtime, Worker, WorkerOptions};
use tokio::signal::unix::{signal, Signal, SignalKind};

/// A working value: how long `record` waits for a worker to answer its query.
const RECORD_TIMEOUT: Duration = Duration::from_secs(15);
/// A working value: how long `transfer` waits for its outcome. A workflow task can wait 10
/// seconds on the sticky queue of a killed worker before another worker takes it: the SDK's
/// default, and no lower bound on every call.
const TRANSFER_TIMEOUT: Duration = Duration::from_secs(15);

/// A working value: how long `allocate` waits in all for its change's end, and `allocation` for a
/// worker's read-out.
const ALLOCATION_TIMEOUT: Duration = Duration::from_secs(15);
/// The line of an allocation that ended: its run closed, and while the engine keeps that run no
/// change starts the allocation again.
const ENDED: &str = "the allocation of this namespace has ended";

const USAGE: &str = "usage:
  factory-runtime worker --apply <command> --verify <command> [--holders <file>]
  factory-runtime request <file>
  factory-runtime answer --request <id> --as <name> [--authority <n>]
  factory-runtime transfer --request <id> --to <name> --expect <n>
  factory-runtime record --request <id> --out <file>
  factory-runtime allocate --file <f> --expect <n>
  factory-runtime allocation --out <file>
The server is the one TEMPORAL_ADDRESS names, in the namespace TEMPORAL_NAMESPACE names. Each
command of the worker is split into words at blank space and started with no shell. Each run of
the applier or the verifier is one attempt of up to 60 seconds with a heartbeat each second and
a heartbeat timeout of 3 seconds, and the update counts up to 3 runs of each under an authority
version; the worker kills a run's process group where its command ends and where the run
reaches its 60 seconds, and waits for the command's own process alone, SIGCHLD ignored or not.
Behind an application that failed or whose end the update did not see, the verifier reads the
target once any install that is due has run and ahead of any further application, which runs
only behind a read that found the change absent, and not at all behind an application of
unknown end that no install fenced. On SIGTERM, SIGINT or SIGHUP the worker takes no new task,
waits for its running activities and ends at status 0. `transfer` ends at 0 where the record took
the next version and its holder, at 1 where the update refused it, and at 3 with no connection or
no outcome in 15 seconds. `record` writes the update's record as a worker returns it, and waits
up to 15 seconds for one. `allocate` sends the limits' file <f> as a change of the namespace's
allocation that expects its version <n>, and ends at 0 where the allocation stands at n+1 with
the file's limits, at 3 where it still stands at n or no value came in 15 seconds, and at 1
where it stands at another version, at n+1 with other limits, or has ended. `allocation` writes
the allocation's read-out, and waits up to 15 seconds for one. The worker reads the holders file
once, at its start, and resolves from it the address of a request that names no owner and
successor.";

/// Runs the command on a runtime that it ends without waiting for its blocking threads, so a host
/// lookup that hangs keeps no command alive past the end it has printed.
fn main() -> ExitCode {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("build the runtime");
    let code = runtime.block_on(run());
    runtime.shutdown_background();
    code
}

async fn run() -> ExitCode {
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
        (["allocate", "--file", file, "--expect", _], Some(n)) => {
            allocate(Path::new(file), n).await
        }
        (["allocation", "--out", out], _) => allocation(Path::new(out)).await,
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match ran {
        Ok(code) => code,
        Err(message) => {
            eprintln!("factory-runtime: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Registers the workflow and its activities on the task queue and runs until SIGTERM, SIGINT or
/// SIGHUP reaches it. It then polls for no new task, waits for the activities it runs, each of
/// which ends inside its attempt's timeout, reports them and ends at status 0, so a stopped worker
/// loses the outcome of no command it started. It reads the holders file at `holders` once,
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
    let mut hangup = stop_signal(SignalKind::hangup())?;
    // A handler in place of an inherited ignore of SIGCHLD, under which the kernel would reap
    // each command's leader ahead of the runner's wait; it stays for the process's life.
    let _ = signal(SignalKind::child()).map_err(|e| format!("no handler of SIGCHLD: {e}"))?;
    let stop = async move {
        tokio::select! {
            _ = terminate.recv() => {}
            _ = interrupt.recv() => {}
            _ = hangup.recv() => {}
        }
    };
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
        .build();
    Worker::new(&runtime, client, options)
        .map_err(|e| format!("no worker: {e}"))?
        .run_until(stop)
        .await
        .map_err(|e| format!("the worker stopped: {e}"))?;
    Ok(ExitCode::SUCCESS)
}

/// Takes the signal `kind` from the disposition the worker was started with: the default, which
/// ends the process at once, or an ignore, as `nohup` leaves it for SIGHUP.
fn stop_signal(kind: SignalKind) -> Result<Signal, String> {
    signal(kind).map_err(|e| format!("no handler of a stop signal: {e}"))
}

/// `request` reads the file once, holds its paths to the runtime's directories and rejects an
/// occupied result path before it starts the workflow with the file's path and text. After the
/// workflow closes, `request` returns status 0 if the result id matches the request id and the
/// outcome is `completed`.
async fn request(file: &Path) -> Result<ExitCode, String> {
    let request = Request::read(file)
        .and_then(|request| request.check_paths().map(|()| request))
        .map_err(|e| located(file, e))?;
    let path = request.result();
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Ok(_) => {
            return Err(format!(
                "{}: a file stands at the result's path",
                path.display()
            ))
        }
        Err(e) => return Err(format!("{}: {e}", path.display())),
    }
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
    if runs.symlink_metadata().is_ok() {
        return Err(format!(
            "{}: the runs of this id stand beside the result",
            runs.display()
        ));
    }
    let client = connect().await?;
    let handle = workflow::start(&client, request.clone())
        .await
        .map_err(|e| format!("request {} did not start: {e}", request.id()))?;
    handle
        .get_result(WorkflowGetResultOptions::default())
        .await
        .map_err(|e| format!("request {} ended with no reply: {e}", request.id()))?;
    let result = UpdateResult::read(path).map_err(|e| located(path, e))?;
    if result.id != request.id() {
        return Err(format!(
            "{}: the result names request {}",
            path.display(),
            result.id
        ));
    }
    match result.outcome {
        Outcome::Completed => {
            println!(
                "request {}: completed; result {}",
                result.id,
                path.display()
            );
            Ok(ExitCode::SUCCESS)
        }
        Outcome::Failed(stage) => {
            let effect = result.effect.map(|e| format!(", effect {}", e.name()));
            println!(
                "request {}: failed at {}{}; result {}",
                result.id,
                stage.name(),
                effect.unwrap_or_default(),
                path.display()
            );
            Ok(ExitCode::FAILURE)
        }
    }
}

/// Sends one answer in the name `name`, naming the authority version `authority` where given, to
/// the update of the request `id`. The server's taking it completes nothing: the record judges
/// it, and the result's `answered_by` names whose answer counted.
async fn answer(id: &str, name: &str, authority: Option<u64>) -> Result<ExitCode, String> {
    check_id("id", id).map_err(|e| format!("--request: {e}"))?;
    let client = connect().await?;
    workflow::answer(&client, id, name.to_owned(), authority)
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
    check_id("id", id).map_err(|e| format!("--request: {e}"))?;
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
            println!("allocation: version {version}");
            Ok(ExitCode::SUCCESS)
        }
        Err(Some(refused)) => Err(refused),
        Err(None) => {
            eprintln!(
                "factory-runtime: no outcome in {ALLOCATION_TIMEOUT:?}; \
                 the same command again or allocation settles it"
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
fn judged(read: Option<Standing>, limits: &Limits, expect: u64) -> Result<u64, Option<String>> {
    let version = match read {
        Some(Standing::Read(text)) => match read_back(&text, limits) {
            Some((version, true)) if Some(version) == expect.checked_add(1) => return Ok(version),
            stood => stood.map(|(version, _)| version),
        },
        Some(Standing::Absent) => Some(0),
        Some(Standing::Ended) => return Err(Some(ENDED.to_owned())),
        Some(Standing::Unknown) | None => None,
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
/// line of its own and writes nothing.
async fn allocation(out: &Path) -> Result<ExitCode, String> {
    let name = out.file_name().ok_or("the --out path names no file")?;
    let client = connect().await?;
    let read = tokio::time::timeout(ALLOCATION_TIMEOUT, workflow::read_allocation(&client));
    match read.await {
        Ok(Standing::Read(text)) => {
            replace(out, name, Path::new(""), &text).map(|()| ExitCode::SUCCESS)
        }
        Ok(Standing::Absent) => Err("no allocation stands".to_owned()),
        Ok(Standing::Ended) => Err(ENDED.to_owned()),
        Ok(Standing::Unknown) => Err("the engine gave no read-out of the allocation".to_owned()),
        Err(_) => Err(format!(
            "no worker gave the allocation in {ALLOCATION_TIMEOUT:?}"
        )),
    }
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
        assert_eq!([access(0o640, false), access(0o674, false)], [0o600, 0o644]);
        assert_eq!(access(0o2664, true), 0o664);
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
            Some(Standing::Read(text))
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
            (Some(Standing::Absent), 0, Err(None)),
            (Some(Standing::Absent), 3, refused(3, 0)),
            (Some(Standing::Ended), 0, Err(Some(ENDED.to_owned()))),
            (None, 1, Err(None)),
            (Some(Standing::Unknown), 1, Err(None)),
            (Some(Standing::Read("no read-out".to_owned())), 1, Err(None)),
        ];
        for (read, expect, ended) in rows {
            let row = format!("{read:?} expecting {expect}");
            assert_eq!(judged(read, &limits, expect), ended, "{row}");
        }
    }
}
