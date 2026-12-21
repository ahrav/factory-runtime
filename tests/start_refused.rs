//! A start refused for want of a resource, alone in a test binary of its own, since it lowers a
//! limit of the process: with the soft limit of the user's processes at 0 the kernel refuses the
//! command's start. The runner reports the run as one that did not start for want of a resource
//! and removes the attempt's output log, so nothing of the attempt reads as a start, and a later
//! run starts. Rejects a runner that leaves the log, behind which the application starts no
//! applier for the rest of the update, and one that reads the refusal as a command that cannot
//! start, which ends the stage at once. Passed over where the limit binds nothing, as for root.

use factory_runtime::update::{self, RunError};
use rustix::process::{getrlimit, setrlimit, Resource, Rlimit};
use std::fs;
use std::time::Duration;

#[test]
fn a_start_refused_for_want_of_a_resource_leaves_no_log() {
    let dir = std::env::temp_dir().join(format!("factory-runtime-nproc-{}", std::process::id()));
    fs::create_dir(&dir).expect("make the case's directory, which stands nowhere yet");
    let stage = dir.join("stage");
    let command = ["sh", "-c", "printf '# Ran\\n' >\"$2\"", "stage"];
    let held = getrlimit(Resource::Nproc);
    let lowered = Rlimit {
        current: Some(0),
        maximum: held.maximum,
    };
    setrlimit(Resource::Nproc, lowered).expect("lower the soft limit of processes");
    let refused = update::run(&command, "# Nothing\n", &stage, Duration::from_secs(60));
    setrlimit(Resource::Nproc, held).expect("give the soft limit back");
    let attempt = stage.join("attempt-1");
    let (instruction, log) = (attempt.join("instruction.md"), attempt.join("output.log"));
    let laid = (instruction.is_file(), log.exists());
    let later = update::run(&command, "# Nothing\n", &stage, Duration::from_secs(60));
    let ran = later.as_ref().ok().map(fs::read_to_string);
    fs::remove_dir_all(&dir).expect("remove the case's directory");
    if refused.is_ok() {
        eprintln!("a start passes under a limit of 0 processes here: case passed over");
        return;
    }
    assert!(
        matches!(refused, Err(RunError::Unavailable(_))),
        "expected a start refused for want of a resource, found {refused:?}"
    );
    assert_eq!(
        laid,
        (true, false),
        "the log of a command that never started stands"
    );
    assert_eq!(later.unwrap(), stage.join("attempt-2/evidence.md"));
    assert_eq!(ran.unwrap().unwrap(), "# Ran\n");
}
