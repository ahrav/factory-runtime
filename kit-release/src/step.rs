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

/// So long a process that got the last signal has to go.
const GONE: Duration = Duration::from_secs(10);

/// The file LOG, for its owner alone. What stands in it stays.
pub fn open(log: &Path) -> Res<fs::File> {
    let mut open = OpenOptions::new();
    let file = open.create(true).append(true).mode(0o600).open(log);
    file.map_err(|e| format!("{}: {e}", log.display()))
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
    let out = open(log)?;
    // What an earlier call printed is no part of this one.
    let before = out.metadata().map_err(at)?.len();
    let loud = || {
        out.metadata()
            .is_ok_and(|seen| seen.len().saturating_sub(before) > LOUD)
    };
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
    let others = children()?;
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
        if loud() {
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
    let begin = Instant::now();
    loop {
        let mut left = children()?;
        left.retain(|one| !others.contains(one));
        if left.is_empty() {
            break;
        }
        if begin.elapsed() > GONE {
            return Err(format!("{} left a process that does not end", command[0]));
        }
        for one in left {
            let _ = kill_process(one, Signal::KILL);
            let _ = waitpid(Some(one), WaitOptions::NOHANG);
        }
        sleep(Duration::from_millis(5));
    }
    if cut.is_none() && loud() {
        return Ok(End::Loud);
    }
    Ok(cut.unwrap_or_else(|| judge(status)))
}

/// The children of this process. What a command left behind is one of them from the end of the command on.
fn children() -> Res<Vec<Pid>> {
    let all = fs::read_dir("/proc").map_err(|e| format!("/proc: {e}"))?;
    let all = all.flatten();
    let all = all.filter_map(|entry| Pid::from_raw(entry.file_name().to_str()?.parse().ok()?));
    let mine = |one: &Pid| {
        let about = fs::read(format!("/proc/{}/stat", one.as_raw_nonzero())).unwrap_or_default();
        let about = String::from_utf8_lossy(&about).into_owned();
        // The name of the program stands in brackets, and can have brackets itself. The state and the parent follow it.
        let words = about.rsplit_once(") ").map(|(_, words)| words);
        let parent = words.and_then(|words| words.split(' ').nth(1)?.parse().ok());
        parent == Some(getpid().as_raw_nonzero().get())
    };
    Ok(all.filter(mine).collect())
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
    use std::sync::{Mutex, MutexGuard};

    /// A run ends each child of this process that came behind its begin, so the tests take turns.
    static TURN: Mutex<()> = Mutex::new(());

    fn sh(text: &str, limit: Duration, stop: &dyn Fn() -> bool) -> (End, String) {
        sh_in(&TURN.lock().unwrap(), text, limit, stop)
    }

    fn sh_in(
        _: &MutexGuard<()>,
        text: &str,
        limit: Duration,
        stop: &dyn Fn() -> bool,
    ) -> (End, String) {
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
    fn a_child_that_no_step_started_stays() {
        let turn = TURN.lock().unwrap();
        let mut other = Command::new("sleep").arg("300").spawn().unwrap();
        let (end, _) = sh_in(&turn, "true", Duration::from_secs(60), &|| false);
        assert_eq!(end, End::Well);
        assert!(other.try_wait().unwrap().is_none());
        other.kill().unwrap();
        other.wait().unwrap();
    }

    #[test]
    fn a_step_that_fills_the_disk_is_ended() {
        for text in ["exec yes", "yes | head -c 70000000"] {
            let (end, _) = sh(text, Duration::from_secs(60), &|| false);
            assert_eq!(end, End::Loud);
        }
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
