//! The helper that reads the server's address and namespace from the process's environment. It
//! stands in a test binary of its own, since it changes that environment.

use std::env;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;

use factory_runtime::connection::{Error, Target};

/// Each refusal's line is written here by hand, with what the variable holds.
fn refused(var: &str) {
    let holds = match var {
        "TEMPORAL_ADDRESS" => "the address of the Temporal server, as host:port",
        _ => "the name of a namespace that the server holds",
    };
    match Target::from_env() {
        Err(e @ Error::Unset(named)) if named == var => {
            assert_eq!(
                e.to_string(),
                format!("{var} is unset, empty or not Unicode; set it to {holds}")
            );
        }
        other => panic!("{var} gave {other:?}"),
    }
}

#[test]
fn the_helper_reads_the_server_from_the_environment_alone() {
    // Distinct profile values make any fallback to the client's configuration file visible: the
    // file is the one that TEMPORAL_CONFIG_FILE names, and it holds the profile TEMPORAL_PROFILE
    // names and the default one. The file's name holds the process id, so two runs side by side
    // write two files.
    let profile = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("from_env-{}-profile.toml", std::process::id()));
    let values = "address = \"127.0.0.1:1\"\nnamespace = \"from-file\"\n";
    std::fs::write(
        &profile,
        format!("[profile.from-env]\n{values}[profile.default]\n{values}"),
    )
    .expect("the profile is written");
    env::set_var("TEMPORAL_CONFIG_FILE", &profile);
    env::set_var("TEMPORAL_PROFILE", "from-env");

    env::remove_var("TEMPORAL_ADDRESS");
    env::set_var("TEMPORAL_NAMESPACE", "ns");
    refused("TEMPORAL_ADDRESS");

    env::set_var("TEMPORAL_ADDRESS", "127.0.0.1:7233");
    env::remove_var("TEMPORAL_NAMESPACE");
    refused("TEMPORAL_NAMESPACE");
    env::set_var("TEMPORAL_NAMESPACE", "");
    refused("TEMPORAL_NAMESPACE");
    env::set_var("TEMPORAL_NAMESPACE", OsStr::from_bytes(b"ns\xff"));
    refused("TEMPORAL_NAMESPACE");

    env::set_var("TEMPORAL_NAMESPACE", "the-caller-s");
    let target = Target::from_env();
    std::fs::remove_file(&profile).expect("the profile is removed");
    assert_eq!(
        target.expect("both are set"),
        Target {
            address: "127.0.0.1:7233".into(),
            namespace: "the-caller-s".into(),
        }
    );
}
