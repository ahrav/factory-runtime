//! A start refused for want of a resource, alone in a test binary of its own, since it lowers a
//! limit of the process, one after the other in its one test. With the soft limit of the user's
//! processes at 0 the kernel refuses the command's start. With the soft limit of open files at
//! two handles more than the process holds, the runner makes the attempt's directory, writes the
//! instruction, creates the run's mark, whose handle it keeps, and creates the output log, and is
//! refused the third handle, on the log, that the command's output takes. Under each the runner
//! reports the
//! run as one that did not start for want of a resource and removes the attempt's output log,
//! so nothing of the attempt reads as a start, and a later run starts. Rejects a runner that
//! leaves the log, behind which the application starts no applier for the rest of the update;
//! one that reads the refusal as a command that cannot start, which ends the stage at once; and
//! one that creates the log ahead of the instruction, whose refused write of the instruction
//! then leaves a log behind no start. A limit that binds nothing, as that of processes for
//! root, is passed over.

use factory_runtime::update::{self, RunError};
use rustix::process::{getrlimit, setrlimit, Resource, Rlimit};
use std::fs;
use std::os::fd::AsRawFd;
use std::time::Duration;

#[test]
fn a_start_refused_for_want_of_a_resource_leaves_no_log() {
    let dir = std::env::temp_dir().join(format!("factory-runtime-nproc-{}", std::process::id()));
    fs::create_dir(&dir).expect("make the case's directory, which stands nowhere yet");
    let command = ["sh", "-c", "printf '# Ran\\n' >\"$2\"", "stage"];
    // The lowest handle that is free, which a file opened now takes: a limit two above it leaves
    // the process that handle and one more.
    let free = {
        let probe = fs::File::open("/dev/null").expect("open a file");
        u64::try_from(probe.as_raw_fd()).expect("a handle's number")
    };
    let limits = [
        ("processes", Resource::Nproc, 0),
        ("files", Resource::Nofile, free + 2),
    ];
    let mut ends = Vec::new();
    for (name, resource, limit) in limits {
        let stage = dir.join(name);
        let held = getrlimit(resource);
        let lowered = Rlimit {
            current: Some(limit),
            maximum: held.maximum,
        };
        setrlimit(resource, lowered).expect("lower the soft limit");
        let refused = update::run(&command, "# Nothing\n", &stage, Duration::from_secs(60));
        setrlimit(resource, held).expect("give the soft limit back");
        let attempt = stage.join("attempt-1");
        let (instruction, log) = (attempt.join("instruction.md"), attempt.join("output.log"));
        let laid = (instruction.is_file(), log.exists());
        let later = update::run(&command, "# Nothing\n", &stage, Duration::from_secs(60));
        let ran = later.as_ref().ok().map(fs::read_to_string);
        ends.push((name, stage, refused, laid, later, ran));
    }
    fs::remove_dir_all(&dir).expect("remove the case's directory");
    for (name, stage, refused, laid, later, ran) in ends {
        if refused.is_ok() {
            eprintln!("a start passes under the lowered limit of {name} here: passed over");
            continue;
        }
        assert!(
            matches!(refused, Err(RunError::Unavailable(_))),
            "{name}: expected a start refused for want of a resource, found {refused:?}"
        );
        assert_eq!(
            laid,
            (true, false),
            "{name}: the log of a command that never started stands"
        );
        assert_eq!(later.unwrap(), stage.join("attempt-2/evidence.md"));
        assert_eq!(ran.unwrap().unwrap(), "# Ran\n");
    }
}
