//! The binary `factory-runtime`: the worker, the request, the answer, the transfer and the record
//! of one dashboard update.

use std::fs;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use factory_runtime::connection::Target;
use factory_runtime::update::{FormatError, Holders, Outcome, Request, UpdateResult};
use factory_runtime::workflow::{Activities, DashboardUpdate, Transfer, Transferred, TASK_QUEUE};
use temporalio_client::errors::WorkflowUpdateError;
use temporalio_client::tonic::Code;
use temporalio_client::{
    Client, WorkflowExecuteUpdateOptions, WorkflowGetResultOptions, WorkflowIdReusePolicy,
    WorkflowQueryOptions, WorkflowSignalOptions, WorkflowStartOptions,
};
use temporalio_common::data_converters::RawValue;
use temporalio_common::protos::temporal::api::common::v1::Payload;
use temporalio_common::worker::WorkerDeploymentOptions;
use temporalio_sdk::{Runtime, Worker, WorkerOptions};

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
command of the worker is split into words at blank space and started with no shell. The applier
runs once for a request and the verifier up to 3 times, each run for up to 60 seconds; a run
that outlives its 60 seconds keeps running, and the runtime stops no process. `transfer` ends at
0 where the record took the next version and its holder, at 1 where the update refused it, and
at 3 where no outcome came in 15 seconds. `record` writes the update's record as a worker
returns it, and waits up to 15 seconds for one. The worker reads the holders file once, at its
start, and resolves from it the address of a request that names no owner and successor.";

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
        Err(message) => {
            eprintln!("factory-runtime: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Registers the workflow and its activities on the task queue and runs until it is
/// terminated. It reads the holders file at `holders` once, ahead of its connection, and ends
/// above status 0 where the file cannot be read by its rules. Where the namespace is missing it
/// ends with the worker's message: the runtime creates no namespace.
async fn worker(apply: &str, verify: &str, holders: Option<&Path>) -> Result<ExitCode, String> {
    let apply = words("--apply", apply)?;
    let verify = words("--verify", verify)?;
    let holders = match holders {
        Some(file) => Holders::read(file).map_err(|e| located(file, e))?,
        None => Holders::default(),
    };
    let client = connect().await?;
    let runtime = Runtime::from_current_tokio(Default::default())
        .map_err(|e| format!("no worker runtime: {e}"))?;
    let options = WorkerOptions::new(TASK_QUEUE)
        .register_workflow::<DashboardUpdate>()
        .map_err(|e| format!("the workflow did not register: {e}"))?
        .register_activities(Activities::new(apply, verify, holders))
        // A named build id: without one the SDK checksums the whole executable at each start.
        .deployment_options(WorkerDeploymentOptions::from_build_id(
            env!("CARGO_PKG_VERSION").to_owned(),
        ))
        .build();
    let mut worker =
        Worker::new(&runtime, client, options).map_err(|e| format!("no worker: {e}"))?;
    worker
        .run()
        .await
        .map_err(|e| format!("the worker stopped: {e}"))?;
    Ok(ExitCode::SUCCESS)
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
    let options = WorkflowStartOptions::new(TASK_QUEUE, request.id())
        .id_reuse_policy(WorkflowIdReusePolicy::RejectDuplicate)
        .build();
    let handle = client
        .start_workflow(DashboardUpdate::run, request.file().clone(), options)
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
            println!(
                "request {}: failed at {}; result {}",
                result.id,
                stage.name(),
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
/// and at 3 where no outcome came, in `TRANSFER_TIMEOUT` or by any other error of the call.
/// Status 0 says nothing of the target.
async fn transfer(id: &str, to: &str, expect: u64) -> Result<ExitCode, String> {
    let client = connect().await?;
    let handle = client.get_workflow_handle::<DashboardUpdate>(id);
    let input = Transfer {
        to: to.to_owned(),
        expect,
    };
    let options = WorkflowExecuteUpdateOptions::builder()
        .update_id(format!("transfer-{expect}-{to}"))
        .build();
    let sent = handle.execute_update(DashboardUpdate::transfer, input, options);
    let unknown = |why: String| {
        eprintln!(
            "factory-runtime: request {id}: {why}; the same command again or record settles it"
        );
        Ok(ExitCode::from(3))
    };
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
/// to a new file beside `out`, which a rename puts in the place of any file standing there.
/// Where the server knows no such id, where no worker answers within `RECORD_TIMEOUT`, or where
/// the update refused its request, it ends above status 0 and writes nothing.
async fn record(id: &str, out: &Path) -> Result<ExitCode, String> {
    let mut staged = out
        .file_name()
        .ok_or("the --out path names no file")?
        .to_owned();
    staged.push(format!(".{}.tmp", std::process::id()));
    let staged = out.with_file_name(staged);
    let client = connect().await?;
    let handle = client.get_workflow_handle::<DashboardUpdate>(id);
    let query = handle.query(DashboardUpdate::record, (), WorkflowQueryOptions::default());
    let text = tokio::time::timeout(RECORD_TIMEOUT, query)
        .await
        .map_err(|_| format!("no worker gave the record of request {id} in {RECORD_TIMEOUT:?}"))?
        .map_err(|e| format!("no record of request {id}: {e}"))?;
    let written = fs::write(&staged, text)
        .map_err(|e| format!("{}: {e}", staged.display()))
        .and_then(|()| fs::rename(&staged, out).map_err(|e| format!("{}: {e}", out.display())));
    if written.is_err() {
        let _ = fs::remove_file(&staged);
    }
    written.map(|()| ExitCode::SUCCESS)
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
