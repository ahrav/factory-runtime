//! Runs one command with a limit of time. Its output goes to a file of its own.

use crate::Res;
use rustix::process::{kill_process_group, waitid, Pid, Signal, WaitId, WaitIdOptions};
use std::fs::OpenOptions;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

/// By this status a command says that it did not do its work and changed nothing: no machine was free or none answered.
const LATER: i32 = 75;
/// So long a command has between the first signal and the one that ends it.
const GRACE: Duration = Duration::from_secs(10);

#[derive(Debug, PartialEq)]
pub enum End {
    Well,
    /// It could not run. A later pass tries it again.
    Later,
    /// It ended with another status.
    Status(i32),
    Signal,
    Late,
    /// It ended well and left no program.
    Empty,
    /// `stop` said so ahead of its end.
    Stopped,
}

impl End {
    /// How it failed, in words for every reader.
    pub fn why(&self) -> String {
        match self {
            End::Status(code) => format!("ended with status {code}"),
            End::Signal => "was ended by a signal".into(),
            End::Late => "did not end in its time".into(),
            End::Empty => "ended well and made no program".into(),
            End::Later => "could not run".into(),
            End::Well | End::Stopped => "ended".into(),
        }
    }
}

/// Runs COMMAND for at most LIMIT and adds its output to LOG. Its process group is ended with it, and as soon as STOP says so.
pub fn run(
    command: &[String],
    more: &[(&str, String)],
    limit: Duration,
    log: &Path,
    stop: &dyn Fn() -> bool,
) -> Res<End> {
    let at = |e: std::io::Error| format!("{}: {e}", log.display());
    let mut open = OpenOptions::new();
    let out = open.create(true).append(true).mode(0o600).open(log);
    let out = out.map_err(at)?;
    let mut run = Command::new(&command[0]);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("KIT_RELEASE_") {
            run.env_remove(name);
        }
    }
    run.args(&command[1..]).envs(more.iter().cloned());
    run.stdin(Stdio::null()).process_group(0);
    run.stdout(out.try_clone().map_err(at)?).stderr(out);
    run.current_dir(log.parent().expect("the log has a directory"));
    let mut child = match run.spawn() {
        Ok(child) => child,
        Err(why) => {
            eprintln!("{} does not start: {why}", command[0]);
            return Ok(End::Later);
        }
    };
    // The unread end of the command keeps the number of the group its own until the last signal.
    let group = Pid::from_child(&child);
    let look = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
    let ended = || waitid(WaitId::Pid(group), look).map(|end| end.is_some());
    let begin = Instant::now();
    let cut = loop {
        if ended().map_err(|e| at(e.into()))? {
            break None;
        }
        if stop() {
            break Some(End::Stopped);
        }
        if begin.elapsed() >= limit {
            break Some(End::Late);
        }
        sleep(Duration::from_millis(200));
    };
    if cut.is_some() {
        let _ = kill_process_group(group, Signal::TERM);
        let begin = Instant::now();
        while begin.elapsed() < GRACE && !ended().unwrap_or(true) {
            sleep(Duration::from_millis(100));
        }
    }
    let _ = kill_process_group(group, Signal::KILL);
    let status = child.wait().map_err(at)?;
    Ok(cut.unwrap_or_else(|| judge(status)))
}

fn judge(status: ExitStatus) -> End {
    match status.code() {
        Some(0) => End::Well,
        Some(LATER) => End::Later,
        Some(code) => End::Status(code),
        None => End::Signal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn sh(text: &str, limit: Duration, stop: &dyn Fn() -> bool) -> (End, String) {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        let log = std::env::temp_dir().join(format!("kit-release-{}-{next}", std::process::id()));
        let command = ["sh", "-c", text].map(str::to_owned);
        let end = run(&command, &[], limit, &log, stop).unwrap();
        let said = fs::read_to_string(&log).unwrap();
        fs::remove_file(&log).unwrap();
        (end, said)
    }

    #[test]
    fn a_step_past_its_limit_ends_with_all_that_it_started() {
        let text = "sleep 300 & echo $!; wait";
        let (end, said) = sh(text, Duration::from_millis(500), &|| false);
        assert_eq!(end, End::Late);
        let state = fs::read_to_string(format!("/proc/{}/stat", said.trim()));
        assert!(state.map_or(true, |s| s.contains(") Z ")));
    }

    #[test]
    fn a_step_that_passes_over_the_first_signal_ends_too() {
        let begin = Instant::now();
        let text = "trap '' TERM; while :; do sleep 0.1; done";
        let (end, _) = sh(text, Duration::from_secs(300), &|| {
            begin.elapsed() > Duration::from_millis(300)
        });
        assert_eq!(end, End::Stopped);
    }

    #[test]
    fn each_status_has_its_end() {
        let end = |text: &str| sh(text, Duration::from_secs(60), &|| false).0;
        assert_eq!(end("exit 0"), End::Well);
        assert_eq!(end("exit 75"), End::Later);
        assert_eq!(end("exit 3"), End::Status(3));
        assert_eq!(end("kill -9 $$"), End::Signal);
    }
}
