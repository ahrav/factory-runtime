//! Runs one command with a limit of time. Its output goes to a file of its own.

use crate::Res;
use rustix::process::{kill_process_group, Pid, Signal};
use std::fs::OpenOptions;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

/// By this status a command says that it did not do its work and changed nothing: no machine was free or none answered.
const LATER: i32 = 75;

#[derive(Debug, PartialEq)]
pub enum End {
    Well,
    /// It could not run. A later pass tries it again.
    Later,
    /// How it failed, in words for every reader.
    Badly(String),
    /// `stop` said so ahead of its end.
    Stopped,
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
    let out = OpenOptions::new().create(true).append(true).open(log);
    let out = out.map_err(at)?;
    let mut child = Command::new(&command[0]);
    child.args(&command[1..]).envs(more.iter().cloned());
    child.stdin(Stdio::null()).process_group(0);
    child
        .stdout(out.try_clone().map_err(at)?)
        .stderr(out)
        .current_dir(log.parent().expect("the log has a directory"));
    let mut child = child
        .spawn()
        .map_err(|e| format!("{} does not start: {e}", command[0]))?;
    let begin = Instant::now();
    let end = loop {
        if let Some(status) = child.try_wait().map_err(at)? {
            break judge(status);
        }
        if stop() {
            end(&mut child);
            break End::Stopped;
        }
        if begin.elapsed() >= limit {
            end(&mut child);
            break End::Badly("did not end in its time".into());
        }
        sleep(Duration::from_millis(200));
    };
    // What the command left behind in its group ends with it.
    signal(&child, Signal::KILL);
    Ok(end)
}

fn judge(status: ExitStatus) -> End {
    match status.code() {
        Some(0) => End::Well,
        Some(LATER) => End::Later,
        Some(code) => End::Badly(format!("ended with status {code}")),
        None => End::Badly("was ended by a signal".into()),
    }
}

fn signal(child: &Child, signal: Signal) {
    let group = i32::try_from(child.id()).ok().and_then(Pid::from_raw);
    if let Some(group) = group {
        let _ = kill_process_group(group, signal);
    }
}

fn end(child: &mut Child) {
    signal(child, Signal::TERM);
    for _ in 0..50 {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return;
        }
        sleep(Duration::from_millis(200));
    }
    signal(child, Signal::KILL);
    let _ = child.wait();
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
        assert_eq!(end, End::Badly("did not end in its time".into()));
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
        assert_eq!(end("exit 3"), End::Badly("ended with status 3".into()));
        assert_eq!(
            end("kill -9 $$"),
            End::Badly("was ended by a signal".into())
        );
    }
}
