//! Only the worker and the optional notification need a connection to Temporal.

use super::{
    connect, run_to_end, say, serve, version, worker_connection, worker_exit, COMMIT, LINE_WAIT,
};
use factory_runtime::deployment::{self, Observation, Subscription};
use factory_runtime::lines;
use factory_runtime::update::shown;
use factory_runtime::workflow::{DeploymentActivities, DeploymentStore, ReconcileDeployment};
use futures::{stream, StreamExt};
use std::io;
use std::path::Path;
use std::process::ExitCode;
use temporalio_common::worker::WorkerDeploymentOptions;
use temporalio_sdk::{Runtime, Worker, WorkerOptions};

const USAGE: &str = "usage:
  factory-runtime kit worker ROOT VERIFY [STORE]
  factory-runtime kit notify CAMPAIGN KIT [STORE]
  factory-runtime kit digest TREE
  factory-runtime kit deliver ROOT TREE FILE [STORE]
  factory-runtime kit publish ROOT CAMPAIGN KIT FILE
  factory-runtime kit reconcile ROOT VERIFY CAMPAIGN KIT
  factory-runtime kit inspect ROOT CAMPAIGN KIT
  factory-runtime kit status ROOT
  factory-runtime kit observe ROOT READER CAMPAIGN KIT
  factory-runtime kit pin ROOT CAMPAIGN KIT
  factory-runtime kit resolve ROOT CAMPAIGN KIT
Use absolute paths for the trusted directory ROOT and verifier VERIFY.
For multiple stores in one namespace use a distinct, stable STORE for each.
Use the same STORE on worker, notify and deliver. Omit it for the original shared queue.
Deliver seals TREE, publishes FILE to every local subscriber and notifies their workers.
Publish records the approved description in FILE for one subscriber. Notify wakes its worker.
Reconcile and inspect print a JSON observation. Reconcile exits nonzero until the observation is ready.
Status prints one JSON line for each subscription of ROOT from its records and hashes no tree.
Pin prints the verified path, generation and digest of the last release that passed, as JSON.
Resolve prints only the path.
Digest prints the tree digest.";

fn fault(error: io::Error) -> String {
    shown(&format!("kit: {error}"))
}

fn subscription(campaign: &str, kit: &str) -> Subscription {
    Subscription {
        campaign: campaign.to_owned(),
        kit: kit.to_owned(),
    }
}

fn observation(result: io::Result<Observation>, require_ready: bool) -> Result<ExitCode, String> {
    let observed = result.map_err(fault)?;
    let json = serde_json::to_string(&observed).map_err(|e| format!("kit observation: {e}"))?;
    say(io::stdout(), &json);
    Ok(ExitCode::from(u8::from(require_ready && !observed.ready())))
}

pub(super) fn run(args: &[&str]) -> Result<ExitCode, String> {
    // Validate before deliver seals a tree or writes any desired records.
    let (args, store) = match args {
        ["worker" | "notify", _, _, id] | ["deliver", _, _, _, id] => {
            (&args[..args.len() - 1], DeploymentStore::named(id)?)
        }
        _ => (args, DeploymentStore::default()),
    };
    match args {
        ["--help" | "-h" | "help"] => say(io::stdout(), USAGE),
        ["worker", root, verify] => {
            let (root, verify) = (Path::new(root), Path::new(verify));
            deployment::validate_worker(root, verify).map_err(fault)?;
            return serve(worker(root, verify, store));
        }
        ["notify", campaign, kit] => {
            let key = subscription(campaign, kit);
            key.validate().map_err(fault)?;
            return serve(async {
                let (_, client) = connect().await?;
                store
                    .notify(&client, key)
                    .await
                    .map_err(|e| format!("kit notify: {e}"))?;
                Ok(ExitCode::SUCCESS)
            });
        }
        ["digest", tree] => {
            let digest = deployment::bundle::digest(Path::new(tree)).map_err(fault)?;
            say(io::stdout(), &digest);
        }
        ["deliver", root, tree, file] => {
            let results = deployment::distribute(Path::new(root), Path::new(tree), Path::new(file))
                .map_err(fault)?;
            return serve(wake_subscribers(results, store));
        }
        ["publish", root, campaign, kit, file] => {
            deployment::publish(
                Path::new(root),
                &subscription(campaign, kit),
                Path::new(file),
            )
            .map_err(fault)?;
        }
        ["reconcile", root, verify, campaign, kit] => {
            let key = subscription(campaign, kit);
            return observation(
                deployment::reconcile(Path::new(root), Path::new(verify), &key),
                true,
            );
        }
        ["observe", root, reader, campaign, kit] => {
            let key = subscription(campaign, kit);
            return observation(
                deployment::observe(Path::new(root), Path::new(reader), &key),
                false,
            );
        }
        ["inspect", root, campaign, kit] => {
            let key = subscription(campaign, kit);
            return observation(deployment::inspect(Path::new(root), &key), false);
        }
        ["status", root] => return status(Path::new(root)),
        ["pin", root, campaign, kit] => {
            let pin =
                deployment::pin(Path::new(root), &subscription(campaign, kit)).map_err(fault)?;
            let json = serde_json::to_string(&pin).map_err(|e| format!("kit pin: {e}"))?;
            say(io::stdout(), &json);
        }
        ["resolve", root, campaign, kit] => {
            let path = deployment::resolve(Path::new(root), &subscription(campaign, kit))
                .map_err(fault)?;
            say(io::stdout(), path.to_str().ok_or("kit path is not UTF-8")?);
        }
        _ => {
            say(io::stderr(), USAGE);
            return Ok(ExitCode::from(2));
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// A subscription that waits for its first release is no fault of the store.
fn status(root: &Path) -> Result<ExitCode, String> {
    let mut unread = false;
    for (key, seen) in deployment::status(root).map_err(fault)? {
        let line = match seen {
            Ok(seen) => serde_json::json!(seen),
            Err(error) => {
                unread |= error.kind() != io::ErrorKind::NotFound;
                serde_json::json!({"subscription": key, "error": error.to_string()})
            }
        };
        say(io::stdout(), &line.to_string());
    }
    Ok(ExitCode::from(u8::from(unread)))
}

async fn wake_subscribers(
    results: Vec<(Subscription, io::Result<()>)>,
    store: DeploymentStore,
) -> Result<ExitCode, String> {
    // The desired files are durable before any signal. Retrying the same
    // publication also repairs a lost first signal to a new subscription.
    let mut failed = false;
    let mut published = Vec::new();
    for (key, result) in results {
        match result {
            Ok(()) => published.push(key),
            Err(error) => {
                failed = true;
                say(io::stderr(), &shown(&format!("{}: {error}", key.campaign)));
            }
        }
    }
    if published.is_empty() {
        return Ok(ExitCode::FAILURE);
    }
    let (_, client) = connect().await?;
    let mut notices = stream::iter(published)
        .map(|key| async {
            let result = store.notify(&client, key.clone()).await;
            (key, result)
        })
        .buffer_unordered(24);
    while let Some((key, result)) = notices.next().await {
        failed |= result.is_err();
        let report = serde_json::json!({"subscription":key,"published":true,"notified": result.is_ok(),"error":result.err()});
        say(io::stdout(), &report.to_string());
    }
    Ok(ExitCode::from(u8::from(failed)))
}

async fn worker(root: &Path, verify: &Path, store: DeploymentStore) -> Result<ExitCode, String> {
    let (target, client, stop) = worker_connection().await?;
    let runtime = Runtime::from_current_tokio(Default::default())
        .map_err(|e| format!("no worker runtime: {e}"))?;
    let queue = store.task_queue();
    let build_id = store.build_id(version(COMMIT));
    let options = WorkerOptions::new(queue.clone())
        .register_workflow::<ReconcileDeployment>()
        .map_err(|e| format!("the deployment workflow did not register: {e}"))?
        .register_activities(DeploymentActivities::for_store(
            root.to_owned(),
            verify.to_owned(),
            store,
        ))
        .deployment_options(WorkerDeploymentOptions::from_build_id(build_id))
        .max_cached_workflows(0_usize)
        .build();
    let worker =
        Worker::new(&runtime, client, options).map_err(|e| format!("no kit worker: {e}"))?;
    lines::say(&format!(
        "the kit worker serves {queue} in namespace {} at {}",
        target.namespace, target.address
    ));
    lines::written(LINE_WAIT);
    Ok(worker_exit(run_to_end(worker, stop).await))
}
