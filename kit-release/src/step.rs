//! Runs one command with a limit of time. Its output goes to a file of its own.

use crate::Res;
use rustix::process::{
    getpid, kill_process, kill_process_group, set_child_subreaper, waitid, waitpid, Pid, Signal,
    WaitId, WaitIdOptions, WaitOptions,
};
use std::fs::{self, OpenOptions};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

/// By this status a command says that it did not do its work and changed nothing: no machine was free or none answered.
const LATER: i32 = 75;
/// So long a command has between the first signal and the one that ends it.
const GRACE: Duration = Duration::from_secs(9);
/// A log that is longer fills the disk of the publisher.
const LOUD: u64 = 64 * 1024 * 1024;

#[derive(Debug, PartialEq)]
pub enum End {
    Well,
    /// It could not run. A later pass tries it again.
    Later,
    /// It ended with another status.
    Status(i32),
    Signal,
    Late,
    /// It printed more than a log holds.
    Loud,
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
            End::Loud => "printed more than 64 MiB".into(),
            End::Empty => "ended well and made no program".into(),
            End::Later => "could not run".into(),
            End::Well | End::Stopped => "ended".into(),
        }
    }
}

/// Runs COMMAND for at most LIMIT and adds its output to LOG. It is ended as soon as STOP says so. Whatever it started and left at work ends with it, so
/// nothing changes its files behind the end.
pub fn run(
    command: &[String],
    more: &[(&str, String)],
    limit: Duration,
    log: &Path,
    stop: &dyn Fn() -> bool,
) -> Res<End> {
    set_child_subreaper(Some(getpid())).map_err(|e| format!("prctl: {e}"))?;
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
    run.stdout(out.try_clone().map_err(at)?);
    run.stderr(out.try_clone().map_err(at)?);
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
        if out.metadata().is_ok_and(|seen| seen.len() > LOUD) {
            break Some(End::Loud);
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
    while let Some(left) = child_of(getpid()) {
        let _ = kill_process(left, Signal::KILL);
        let _ = waitpid(Some(left), WaitOptions::empty());
    }
    Ok(cut.unwrap_or_else(|| judge(status)))
}

/// A process whose parent is PARENT. One that a command left behind gets this program as its parent.
fn child_of(parent: Pid) -> Option<Pid> {
    let all = fs::read_dir("/proc").ok()?.flatten();
    let mut all = all.filter_map(|entry| entry.file_name().to_str()?.parse::<i32>().ok());
    all.find_map(|number| {
        let about = fs::read_to_string(format!("/proc/{number}/stat")).ok()?;
        // The name of the program stands in brackets, and can have brackets itself. The state and the parent follow it.
        let mut words = about.rsplit_once(") ")?.1.split(' ').skip(1);
        let of = words.next()?.parse::<i32>().ok()?;
        (of == parent.as_raw_nonzero().get()).then(|| Pid::from_raw(number))?
    })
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
    use std::sync::Mutex;

    fn sh(text: &str, limit: Duration, stop: &dyn Fn() -> bool) -> (End, String) {
        // A run ends each child of this process that is left, so the tests take turns.
        static TURN: Mutex<()> = Mutex::new(());
        let _turn = TURN.lock().unwrap();
        let log = std::env::temp_dir().join(format!("kit-release-{}", std::process::id()));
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
    fn a_step_that_ended_well_leaves_nothing_at_work() {
        let text = "setsid sleep 300 & echo $!; sleep 0.2";
        let (end, said) = sh(text, Duration::from_secs(60), &|| false);
        assert_eq!(end, End::Well);
        assert!(!Path::new(&format!("/proc/{}", said.trim())).exists());
    }

    #[test]
    fn a_step_that_fills_the_disk_is_ended() {
        let (end, _) = sh("exec yes", Duration::from_secs(60), &|| false);
        assert_eq!(end, End::Loud);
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
