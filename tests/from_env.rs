//! The helper that reads the server's address and namespace from the process's environment. It
//! stands in a test binary of its own, since it changes that environment.

use factory_runtime::connection::{Error, Target};

#[test]
fn the_helper_refuses_by_name_where_the_environment_names_no_server() {
    std::env::remove_var("TEMPORAL_ADDRESS");
    std::env::set_var("TEMPORAL_NAMESPACE", "ns");
    match Target::from_env() {
        Err(e @ Error::Unset("TEMPORAL_ADDRESS")) => {
            assert_eq!(e.to_string(), "TEMPORAL_ADDRESS is unset or empty");
        }
        other => panic!("an unset TEMPORAL_ADDRESS gave {other:?}"),
    }
}
