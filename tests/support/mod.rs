//! Support for the tests that need the stack that `./check.sh` starts.
//!
//! A test that calls [`client`] is marked `#[ignore]`: it reaches the server that
//! `TEMPORAL_ADDRESS` names, in the namespace that `TEMPORAL_NAMESPACE` names, and no other.

use std::time::{Duration, Instant};

use factory_runtime::connection::Target;
use temporalio_client::{tonic, Client, RegisterNamespaceOptions};
use temporalio_common::protos::temporal::api::workflowservice::v1::{
    DescribeNamespaceRequest, ListWorkflowExecutionsRequest,
};

/// How long the namespace may take to be served, the working value of `./check.sh`'s wait.
const NAMESPACE_WAIT: Duration = Duration::from_secs(120);

/// Connects to the named server and returns a client once the server serves the namespace,
/// registering the namespace where the server holds none of that name.
pub async fn client() -> Client {
    let target = Target::from_env().unwrap_or_else(|e| panic!("{e}"));
    let client = target.connect().await.unwrap_or_else(|e| panic!("{e}"));
    let mut service = client.connection().workflow_service();

    let described = service
        .describe_namespace(tonic::Request::new(DescribeNamespaceRequest {
            namespace: target.namespace.clone(),
            ..Default::default()
        }))
        .await;
    match described {
        Ok(_) => {}
        Err(status) if status.code() == tonic::Code::NotFound => {
            let options = RegisterNamespaceOptions::builder()
                .namespace(target.namespace.clone())
                .description("the namespace of a run of ./check.sh")
                .build();
            service
                .register_namespace(tonic::Request::new(options.into()))
                .await
                .unwrap_or_else(|e| panic!("registering {}: {e}", target.namespace));
        }
        Err(status) => panic!("describing {}: {status}", target.namespace),
    }

    // A frontend can answer that a namespace it has just registered is not found until its cache
    // holds the name, so ask for the namespace's workflows until the frontend serves them.
    let start = Instant::now();
    loop {
        let listed = service
            .list_workflow_executions(tonic::Request::new(ListWorkflowExecutionsRequest {
                namespace: target.namespace.clone(),
                page_size: 1,
                ..Default::default()
            }))
            .await;
        match listed {
            Ok(_) => {
                eprintln!(
                    "namespace {} served after {} ms",
                    target.namespace,
                    start.elapsed().as_millis()
                );
                return client;
            }
            Err(status) if status.code() == tonic::Code::NotFound => {
                assert!(
                    start.elapsed() < NAMESPACE_WAIT,
                    "namespace {} not served within {NAMESPACE_WAIT:?}: {status}",
                    target.namespace
                );
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
            Err(status) => panic!("listing the workflows of {}: {status}", target.namespace),
        }
    }
}
