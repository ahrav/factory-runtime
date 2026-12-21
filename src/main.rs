//! The binary `factory-runtime`: the worker, the request, the answer, the transfer and the record
//! of one dashboard update, and the writer and the reader of a checkpoint.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, SystemTime};

use factory_runtime::checkpoint::{self, carry};
use factory_runtime::connection::Error::Connect;
use factory_runtime::connection::Target;
use factory_runtime::update::{
    parse_rfc3339, FormatError, Holders, Outcome, Request, UpdateResult, MOMENT_FORM,
};
use factory_runtime::workflow::{
    self, Activities, DashboardUpdate, Transfer, Transferred, HEARTBEAT_INTERVAL, TASK_QUEUE,
};
use temporalio_client::errors::{WorkflowQueryError, WorkflowUpdateError};
use temporalio_client::tonic::Code;
use temporalio_client::{
    Client, WorkflowExecuteUpdateOptions, WorkflowGetResultOptions, WorkflowQueryOptions,
};
use temporalio_common::worker::WorkerDeploymentOptions;
use temporalio_sdk::{Runtime, Worker, WorkerOptions};
use tokio::signal::unix::{signal, Signal, SignalKind};

/// A working value: how long `record` and `export` wait for a worker to answer each query.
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
  factory-runtime export --request <id> --to <dir>
  factory-runtime next --from <dir> [--at <time>]
The server is the one TEMPORAL_ADDRESS names, in the namespace TEMPORAL_NAMESPACE names. Each
command of the worker is split into words at blank space and started with no shell. Each run of
the applier or the verifier is one attempt of up to 60 seconds with a heartbeat each second and
a heartbeat timeout of 3 seconds, and the update counts up to 3 runs of each under an authority
version; the worker kills the process group of a run that reaches its 60 seconds. Behind an
application that failed or whose end the update did not see, the verifier reads the target once
any install that is due has run and ahead of any further application, which runs only behind a
read that found the change absent, and not at all behind an application of unknown end that no
install fenced. On
SIGTERM or SIGINT the worker takes no new task, waits for its running activities and ends at
status 0. `transfer` ends at 0 where the record took the next version and its holder, at 1
where the update refused it, and at 3 with no connection or no outcome in 15 seconds. `record`
writes the update's record as a worker returns it, and waits up to 15 seconds for one. The worker
reads the holders file once, at its start, and resolves from it the address of a request that
names no owner and successor.
`export` writes the checkpoint directory --to names, which must not stand, at a safe pause of
the update, and refuses outside one. `next` reads the checkpoint directory --from names with no
server and prints the next safe action at --at, a time of the form YYYY-MM-DDTHH:MM:SS.mmmZ,
the present moment by default.";

fn main() -> ExitCode {
    let Some(args) = std::env::args_os()
        .skip(1)
        .map(|arg| arg.into_string().ok())
        .collect::<Option<Vec<String>>>()
    else {
        eprintln!("factory-runtime: an argument is not UTF-8 text\n{USAGE}");
        return ExitCode::from(2);
    };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    // `next` reads a directory alone, so it is dispatched ahead of the runtime's start: no
    // setting of the runtime bears on it, and its usage error keeps status 2.
    let ran = match args.as_slice() {
        ["next", "--from", dir] => next(Path::new(dir), None).map_err(Some),
        ["next", "--from", dir, "--at", at] => next(Path::new(dir), Some(at)).map_err(Some),
        ["next", ..] => Err(None),
        _ => serve(&args),
    };
    match ran {
        Ok(code) => code,
        Err(Some(message)) => {
            eprintln!("factory-runtime: {message}");
            ExitCode::FAILURE
        }
        Err(None) => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// Runs every command but `next` on the runtime: its error is a message, or none with the usage.
#[tokio::main]
async fn serve(args: &[&str]) -> Result<ExitCode, Option<String>> {
    let version = |n: &str| n.parse::<u64>().ok();
    let ran = match (args, args.last().and_then(|n| version(n))) {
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
        (["export", "--request", id, "--to", to], _) => export(id, Path::new(to)).await,
        _ => return Err(None),
    };
    ran.map_err(Some)
}

/// Registers the workflow and its activities on the task queue and runs until SIGTERM or SIGINT
/// reaches it. It then polls for no new task, waits for the activities it runs, each of which
/// ends inside its attempt's timeout, reports them and ends at status 0, so a stopped worker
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
    replace(out, name, request.result(), &text).map(|()| ExitCode::SUCCESS)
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
            client = Some(connect().await?);
        }
        record_text(client.as_ref().expect("a connection"), id).await
    };
    checkpoint::export(&resolved, &staging, read, |_| false).await?;
    let line = format!("request {id}: checkpoint {}", to.display());
    announce(std::io::stdout().lock(), &line, &resolved)?;
    Ok(ExitCode::SUCCESS)
}

/// Writes `line` and flushes it; where either fails, the error says that the set stands at `to`.
fn announce(mut out: impl Write, line: &str, to: &Path) -> Result<(), String> {
    let failed = "the set stands whole, and its line could not be written";
    let written = writeln!(out, "{line}").and_then(|()| out.flush());
    written.map_err(|e| format!("{}: {failed}: {e}", to.display()))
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
        .map_or(Ok(()), |kept| carry(&file, &kept, out))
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
    print!(
        "{}",
        checkpoint::next(dir, || at.unwrap_or_else(SystemTime::now))?
    );
    Ok(ExitCode::SUCCESS)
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
    use factory_runtime::checkpoint::access;
    use std::cell::Cell;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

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
    }
}
