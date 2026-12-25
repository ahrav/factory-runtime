//! A planned job for the tests of `examples/planned-job`: the shipped request over a job's
//! directory whose driver and whose state are made programs.

use super::{start_of, stat_of, tree, TempDir};
use factory_runtime::update::{self, applier_instruction, verifier_instruction, Request, RunError};
use rustix::process::Pid;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(60);

/// A made driver: it writes its process id, adds a line to `starts`, and runs until `finish`
/// stands. Then it writes `ended`, which the made state reads as a closed plan. The runtime's
/// signal reaches a process of the applier's group, and this one ends in its own time alone.
const DRIVER: &str = "#!/bin/sh
echo $$ >driver.pid
echo start >>starts
while [ ! -e finish ]; do sleep 0.05 9>&-; done
: >ended
";

/// A made state, in the form in which a planner prints its next step.
const STATE: &str = r#"#!/bin/sh
if [ -e ended ]; then action=done; else action=$(cat action); fi
printf '{"action": "%s", "node": "parser", "revision": 3, "why": "made"}\n' "$action"
"#;

pub struct Job {
    pub dir: TempDir,
    /// Where the job's programs stand, since a temporary directory can be on a mount that runs none.
    pub job: PathBuf,
    pub request: Request,
}

impl Job {
    pub fn new() -> Job {
        let dir = TempDir::new();
        let job = dir.programs("job");
        let text = fs::read_to_string(tree().join("examples/planned-job/request.json"))
            .expect("read the shipped request");
        let named = text.replace("\"job\"", &format!("\"{}\"", job.display()));
        assert_ne!(text, named, "the shipped request names the target `job`");
        let request = Request::read(&dir.write("request.json", &named)).expect("the request reads");
        let made = Job { dir, job, request };
        made.program("driver", DRIVER);
        made.program("state", STATE);
        made.write("action", "build");
        made
    }

    pub fn program(&self, name: &str, text: &str) {
        self.write(name, text);
        fs::set_permissions(self.job.join(name), fs::Permissions::from_mode(0o755))
            .expect("its mode");
    }

    pub fn write(&self, name: &str, text: &str) {
        fs::write(self.job.join(name), text).expect("write a file of the job");
    }

    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.job.join(name)).unwrap_or_default()
    }

    pub fn run(&self, script: &str, instruction: &str) -> Result<String, RunError> {
        let words: [OsString; 2] = [
            "sh".into(),
            tree().join("examples/planned-job").join(script).into(),
        ];
        let stage = self.dir.path().join(script);
        let evidence = update::run(&words, instruction, &stage, LIMIT, (0o600, 0o700))?;
        Ok(fs::read_to_string(evidence).expect("read the evidence"))
    }

    pub fn apply(&self, version: u64) -> Result<String, RunError> {
        self.run("apply.sh", &applier_instruction(&self.request, version))
    }

    pub fn verify(&self) -> Result<String, RunError> {
        self.run("verify.sh", &verifier_instruction(&self.request))
    }

    pub fn starts(&self) -> usize {
        self.read("starts").lines().count()
    }

    /// The driver's process and when it started.
    pub fn driver(&self) -> (Pid, String) {
        let pid = self
            .read("driver.pid")
            .trim()
            .parse()
            .expect("the driver's process id");
        let pid = Pid::from_raw(pid).expect("a process id");
        (pid, start_of(pid).expect("the driver runs"))
    }

    /// Whether the process `pid` that started at `start` has ended. One that its parent has not reaped
    /// has, and so has one whose number a later process holds.
    pub fn over(pid: Pid, start: &str) -> bool {
        let ended = |record: String| record.starts_with('Z');
        stat_of(&pid.as_raw_nonzero().to_string()).is_none_or(ended)
            || start_of(pid).as_deref() != Some(start)
    }

    pub fn wait(&self, what: &str, holds: impl Fn() -> bool) {
        let began = Instant::now();
        while !holds() {
            assert!(began.elapsed() < Duration::from_secs(10), "{what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Job {
    /// Ends the driver that a case left running.
    fn drop(&mut self) {
        let _ = fs::write(self.job.join("finish"), "");
        let began = Instant::now();
        while self.starts() > 0 && !self.job.join("ended").exists() {
            if began.elapsed() > Duration::from_secs(2) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
