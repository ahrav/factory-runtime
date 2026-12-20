//! The binary `factory-runtime`: the worker, the request and the answer of one dashboard update.

use std::path::Path;
use std::process::ExitCode;

use factory_runtime::connection::Target;
use factory_runtime::update::{Outcome, Request, UpdateResult};
use factory_runtime::workflow::{Activities, DashboardUpdate, TASK_QUEUE};
use temporalio_client::{
    Client, WorkflowGetResultOptions, WorkflowIdReusePolicy, WorkflowSignalOptions,
    WorkflowStartOptions,
};
use temporalio_sdk::{Runtime, Worker, WorkerOptions};

const USAGE: &str = "usage:
  factory-runtime worker --apply <command> --verify <command>
  factory-runtime request <file>
  factory-runtime answer --request <id> --as <name>
The server is the one TEMPORAL_ADDRESS names, in the namespace TEMPORAL_NAMESPACE names. Each
command of the worker is split into words at blank space and started with no shell.";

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
    let ran = match args.as_slice() {
        ["worker", "--apply", apply, "--verify", verify] => worker(apply, verify).await,
        ["request", file] => request(Path::new(file)).await,
        ["answer", "--request", id, "--as", name] => answer(id, name).await,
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
/// terminated. Where the namespace is missing it ends with the worker's message: the runtime
/// creates no namespace.
async fn worker(apply: &str, verify: &str) -> Result<ExitCode, String> {
    let apply = words("--apply", apply)?;
    let verify = words("--verify", verify)?;
    let client = connect().await?;
    let runtime = Runtime::from_current_tokio(Default::default())
        .map_err(|e| format!("no worker runtime: {e}"))?;
    let options = WorkerOptions::new(TASK_QUEUE)
        .register_workflow::<DashboardUpdate>()
        .map_err(|e| format!("the workflow did not register: {e}"))?
        .register_activities(Activities::new(apply, verify))
        .build();
    let mut worker =
        Worker::new(&runtime, client, options).map_err(|e| format!("no worker: {e}"))?;
    worker
        .run()
        .await
        .map_err(|e| format!("the worker stopped: {e}"))?;
    Ok(ExitCode::SUCCESS)
}

/// Starts the update of the request file `file`, waits for its close, and ends at status 0
/// where the result reads `completed`.
async fn request(file: &Path) -> Result<ExitCode, String> {
    let request = Request::read(file)
        .and_then(|request| request.check_names().map(|()| request))
        .map_err(|e| format!("{}: {e}", file.display()))?;
    let client = connect().await?;
    let options = WorkflowStartOptions::new(TASK_QUEUE, request.id())
        .id_reuse_policy(WorkflowIdReusePolicy::RejectDuplicate)
        .build();
    let handle = client
        .start_workflow(DashboardUpdate::run, request.clone(), options)
        .await
        .map_err(|e| format!("request {} did not start: {e}", request.id()))?;
    handle
        .get_result(WorkflowGetResultOptions::default())
        .await
        .map_err(|e| format!("request {} ended with no reply: {e}", request.id()))?;
    let path = request.result();
    let result = UpdateResult::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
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

/// Sends one answer in the name `name` to the update of the request `id`. The server's taking
/// it completes nothing: the result's `answered_by` names whose answer counted.
async fn answer(id: &str, name: &str) -> Result<ExitCode, String> {
    let client = connect().await?;
    client
        .get_workflow_handle::<DashboardUpdate>(id)
        .signal(
            DashboardUpdate::answer,
            name.to_owned(),
            WorkflowSignalOptions::default(),
        )
        .await
        .map_err(|e| format!("no answer was delivered to request {id}: {e}"))?;
    Ok(ExitCode::SUCCESS)
}

async fn connect() -> Result<Client, String> {
    let target = Target::from_env().map_err(|e| e.to_string())?;
    target.connect().await.map_err(|e| e.to_string())
}

/// Splits the command of `flag` into its words at blank space.
fn words(flag: &str, command: &str) -> Result<Vec<String>, String> {
    let words: Vec<String> = command.split_whitespace().map(str::to_owned).collect();
    if words.is_empty() {
        return Err(format!("the command of {flag} holds no word"));
    }
    Ok(words)
}
