//! Support for the tests that need the stack that `./check.sh` starts.
//!
//! A test that calls [`client`] is marked `#[ignore]`: it reaches the server that
//! `TEMPORAL_ADDRESS` names, in a namespace of its own whose name begins with the one that
//! `TEMPORAL_NAMESPACE` names.

use factory_runtime::connection::Target;
use temporalio_client::{grpc::WorkflowService, tonic, Client, RegisterNamespaceOptions};

/// The namespace of the case `case`: the one `TEMPORAL_NAMESPACE` names, with the case's name.
pub fn namespace(case: &str) -> String {
    let target = Target::from_env().unwrap_or_else(|e| panic!("{e}"));
    format!("{}-{case}", target.namespace)
}

/// Registers `namespace` on the named server and returns a client bound to it. A namespace the
/// server holds already counts as registered. The frontend is asked nothing about the namespace
/// ahead of the registration: a frontend asked for a name it does not hold answers that the name
/// is not found for a second more, also behind the registration.
pub async fn client(namespace: &str) -> Client {
    let address = Target::from_env().unwrap_or_else(|e| panic!("{e}")).address;
    client_at(address, namespace).await
}

/// The same client of the server at `address`.
pub async fn client_at(address: String, namespace: &str) -> Client {
    let target = Target {
        address,
        namespace: namespace.to_owned(),
    };
    let client = target.connect().await.unwrap_or_else(|e| panic!("{e}"));
    let options = RegisterNamespaceOptions::builder()
        .namespace(namespace.to_owned())
        .description("the namespace of a case of ./check.sh")
        .build();
    match client
        .clone()
        .register_namespace(tonic::Request::new(options.into()))
        .await
    {
        Ok(_) => {}
        Err(status) if status.code() == tonic::Code::AlreadyExists => {}
        Err(status) => panic!("registering {namespace}: {status}"),
    }
    client
}
