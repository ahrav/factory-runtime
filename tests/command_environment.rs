//! What a command that the worker runs for a request inherits of the worker's environment. This
//! binary holds one test, since it sets variables of its own process.

use factory_runtime::update;
use std::fs;
use std::time::Duration;

/// The engine's address and namespace are the worker's own connection, which an applier and a
/// verifier have no use for, so a command the runner starts receives neither. The values are set
/// by hand here, as `TEMPORAL_ADDRESS` and `TEMPORAL_NAMESPACE` stand in a worker's environment,
/// and the command prints each that it receives into its evidence. Rejects a spawn that hands the
/// command the worker's whole environment, as `main` at 090f5b6 does, and one that clears it: a
/// third variable, set beside the two, passes to the command as every other variable does.
#[test]
fn a_command_receives_not_the_engines_connection() {
    std::env::set_var("TEMPORAL_ADDRESS", "127.0.0.1:7233");
    std::env::set_var("TEMPORAL_NAMESPACE", "the-workers-namespace");
    std::env::set_var("A_THIRD_VARIABLE", "passes");
    let dir = std::env::temp_dir().join(format!("factory-runtime-env-{}", std::process::id()));
    fs::create_dir(&dir).expect("a directory of the test's own");
    let command = [
        "sh",
        "-c",
        r##"{ echo "# Evidence"; printenv TEMPORAL_ADDRESS; printenv TEMPORAL_NAMESPACE; printenv A_THIRD_VARIABLE; } >"$1"; exit 0"##,
    ];
    let ran = update::run(
        &command,
        "# An instruction\n",
        &dir.join("apply"),
        Duration::from_secs(60),
        (0o600, 0o700),
    );
    let received = ran.map(|evidence| fs::read_to_string(evidence).expect("read the evidence"));
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(
        received.expect("the command passes"),
        "# Evidence\npasses\n",
        "the command received the connection, or lost another variable"
    );
}
