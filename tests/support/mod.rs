//! Support for the tests that need the stack that `./check.sh` starts.
//!
//! Tests that call [`on_stack`] use `#[ignore]` because they connect to the server that
//! `TEMPORAL_ADDRESS` names, in the namespace that `TEMPORAL_NAMESPACE` names.

use std::future::Future;
use std::time::{Duration, Instant};

use factory_runtime::connection::Target;
use temporalio_client::{grpc::WorkflowService, tonic, Client, RegisterNamespaceOptions};
use temporalio_common::protos::temporal::api::workflowservice::v1::ListWorkflowExecutionsRequest;

/// A working value: how long the namespace may take to be served behind its registration.
const NAMESPACE_WAIT: Duration = Duration::from_secs(120);

/// A working value: how long a stack test may take as a whole, the namespace's wait included.
const TEST_WAIT: Duration = Duration::from_secs(180);

/// [`TEST_WAIT`] is a single deadline for client setup and `body`.
pub async fn on_stack<B, F>(body: B) -> F::Output
where
    B: FnOnce(Client) -> F,
    F: Future,
{
    tokio::time::timeout(TEST_WAIT, async { body(client().await).await })
        .await
        .unwrap_or_else(|_| panic!("the test did not end within {TEST_WAIT:?}"))
}

/// Connects to the named server and returns a client once the server serves the namespace,
/// registering the namespace where the server holds none of that name.
async fn client() -> Client {
    let target = Target::from_env().unwrap_or_else(|e| panic!("{e}"));
    let client = target.connect().await.unwrap_or_else(|e| panic!("{e}"));
    let mut service = client.clone();
    let namespace = target.namespace;

    let options = RegisterNamespaceOptions::builder()
        .namespace(namespace.clone())
        .description("the namespace of a run of ./check.sh")
        .build();
    match service
        .register_namespace(tonic::Request::new(options.into()))
        .await
    {
        Ok(_) => {}
        Err(status) if status.code() == tonic::Code::AlreadyExists => {}
        Err(status) => panic!("registering {namespace}: {status}"),
    }

    // A frontend can answer that a namespace it has just registered is not found until its cache
    // holds the name, so ask for the namespace's workflows until the frontend serves them.
    let start = Instant::now();
    for asks in 1.. {
        let listed = service
            .list_workflow_executions(tonic::Request::new(ListWorkflowExecutionsRequest {
                namespace: namespace.clone(),
                page_size: 1,
                ..Default::default()
            }))
            .await;
        match listed {
            Ok(_) => {
                let waited = start.elapsed().as_millis();
                eprintln!(
                    "namespace {namespace} served at ask {asks}, {waited} ms after the first"
                );
                break;
            }
            Err(status) if status.code() == tonic::Code::NotFound => {
                assert!(
                    start.elapsed() < NAMESPACE_WAIT,
                    "namespace {namespace} not served within {NAMESPACE_WAIT:?}: {status}"
                );
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
            Err(status) => panic!("listing the workflows of {namespace}: {status}"),
        }
    }
    client
}
