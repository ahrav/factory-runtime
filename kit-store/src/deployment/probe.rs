//! One run of a kit's verifier, bounded in time and in output: the request goes in as a file, and
//! the evidence comes out as one.

use super::attempts;
use crate::text::named;
use rustix::fs::{statx, AtFlags, StatxFlags};
use rustix::io::Errno;
use rustix::process::{kill_process_group, waitid, Pid, Signal, WaitId, WaitIdOptions};
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::{DirBuilderExt, FileExt, OpenOptionsExt};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

/// The most bytes that a verifier's output may hold at a look, and the time between two looks.
const OUTPUT_BYTES: u64 = 16 * 1024 * 1024;
const LOOK: Duration = Duration::from_millis(100);
/// How far back from its end a failure quotes the output. The record of a failure keeps the last 2,048 characters
/// of its text, so the cause ahead of the quotation stays.
const QUOTED_BYTES: u64 = 1536;

/// Runs `program REQUEST EVIDENCE` and returns the path of the evidence, where the program ended at
/// status 0 inside `limit` and left a regular file there. Each run has a new directory
/// `dir/attempt-<n>`, one past the highest that stands, which holds the request, the evidence and
/// `output.log`. The error of a failed run ends with the last of that output.
///
/// The program leads a process group of its own. The group gets a SIGKILL at `limit`, at an output
/// past its bound, and at the program's own end, so no child of a verifier outlives it.
pub fn run(program: &Path, request: &str, dir: &Path, limit: Duration) -> Result<PathBuf, String> {
    let (attempt, output) = prepare(request, dir).map_err(|error| error.to_string())?;
    let evidence = attempt.join("evidence.md");
    let started = output.try_clone().and_then(|stdout| {
        Command::new(program)
            .arg(attempt.join("instruction.md"))
            .arg(&evidence)
            .stdin(Stdio::null())
            .stdout(stdout)
            .stderr(output.try_clone()?)
            .process_group(0)
            .spawn()
    });
    let mut child = started.map_err(|error| {
        unmake(&attempt);
        named(program, error).to_string()
    })?;
    let why = match wait(&mut child, limit, &output) {
        Err(error) => format!("the verifier was lost: {error}"),
        // A kill that came behind the program's own end stopped nothing.
        Ok((status, Some(Stop::Limit))) if killed(status) => {
            let limit = limit.as_secs_f64();
            format!("the verifier ran past its limit of {limit:.1} seconds and was stopped")
        }
        Ok((status, Some(Stop::Output))) if killed(status) => {
            format!("the verifier's output passed {OUTPUT_BYTES} bytes and it was stopped")
        }
        Ok((status, _)) if !status.success() => format!("the verifier ended with {status}"),
        Ok(_) if evidence.symlink_metadata().is_ok_and(|e| e.is_file()) => return Ok(evidence),
        Ok(_) => "the verifier wrote no evidence".to_owned(),
    };
    let said = last_of(&output);
    let said = said.trim_end();
    Err(if said.is_empty() {
        why
    } else {
        format!("{why}; its last output:\n{said}")
    })
}

/// Makes the directory of the next attempt with the request and an empty output.
fn prepare(request: &str, dir: &Path) -> io::Result<(PathBuf, File)> {
    let make = |recursive| {
        let mut new = DirBuilder::new();
        new.mode(0o700).recursive(recursive);
        new
    };
    make(true).create(dir).map_err(|error| named(dir, error))?;
    let mut n = attempts(dir)?.last().map_or(0, |(n, _)| *n);
    let attempt = loop {
        n += 1;
        let attempt = dir.join(format!("attempt-{n}"));
        match make(false).create(&attempt) {
            Ok(()) => break attempt,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(named(&attempt, error)),
        }
    };
    let new = |name: &str| {
        let path = attempt.join(name);
        let mut new = OpenOptions::new();
        new.read(true).append(true).create_new(true).mode(0o600);
        new.open(&path).map_err(|error| named(&path, error))
    };
    let output = new("instruction.md")
        .and_then(|mut file| file.write_all(request.as_bytes()))
        .and_then(|()| new("output.log"));
    match output {
        Ok(output) => Ok((attempt, output)),
        Err(error) => {
            unmake(&attempt);
            Err(error)
        }
    }
}

/// Takes away the directory of an attempt that ran nothing, by names alone, so it also works in a process that can
/// open no further file.
fn unmake(attempt: &Path) {
    for name in ["instruction.md", "output.log"] {
        let _ = fs::remove_file(attempt.join(name));
    }
    let _ = fs::remove_dir(attempt);
}

fn killed(status: ExitStatus) -> bool {
    status.signal() == Some(Signal::KILL.as_raw())
}

enum Stop {
    Limit,
    Output,
}

/// Waits for `child`, the leader of a process group, kills what is left of its group and reads its
/// status. A timer kills the group at `limit` and at an output past its bound.
///
/// The child stays unread until the timer has ended and the group was killed, so its id names its
/// own group for as long as a signal can go there.
fn wait(
    child: &mut Child,
    limit: Duration,
    output: &File,
) -> io::Result<(ExitStatus, Option<Stop>)> {
    let group = Pid::from_child(child);
    let begun = Instant::now();
    let (ended, told) = mpsc::channel::<()>();
    let waited = thread::scope(|scope| {
        let timer = thread::Builder::new().spawn_scoped(scope, move || loop {
            let look = LOOK.min(limit.saturating_sub(begun.elapsed()));
            if told.recv_timeout(look) != Err(RecvTimeoutError::Timeout) {
                return None;
            }
            let stop = if begun.elapsed() >= limit {
                Stop::Limit
            } else if length(output) > OUTPUT_BYTES {
                Stop::Output
            } else {
                continue;
            };
            let _ = kill_process_group(group, Signal::KILL);
            return Some(stop);
        });
        // With no timer the run has no bound, so it ends here.
        let timer = timer.inspect_err(|_| {
            let _ = kill_process_group(group, Signal::KILL);
        })?;
        let exited = loop {
            let unread = WaitIdOptions::EXITED | WaitIdOptions::NOWAIT;
            match waitid(WaitId::Pid(group), unread) {
                Err(Errno::INTR) => {}
                exited => break exited,
            }
        };
        drop(ended);
        let stopped = timer.join().expect("the timer does not panic");
        exited?;
        let _ = kill_process_group(group, Signal::KILL);
        Ok(stopped)
    });
    let status = child.wait();
    waited.and_then(|stopped| Ok((status?, stopped)))
}

/// The length as this host knows it. A server that does not answer then holds no kill back.
fn length(file: &File) -> u64 {
    let known = AtFlags::EMPTY_PATH | AtFlags::STATX_DONT_SYNC;
    statx(file, "", known, StatxFlags::SIZE).map_or(0, |entry| entry.stx_size)
}

fn last_of(output: &File) -> String {
    let end = length(output);
    let start = end.saturating_sub(QUOTED_BYTES);
    let mut bytes = vec![0; (end - start) as usize];
    match output.read_exact_at(&mut bytes, start) {
        Ok(()) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(_) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::durable::staging;
    use std::os::unix::fs::PermissionsExt;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            let dir = staging(&std::env::temp_dir().canonicalize().unwrap().join("probe")).unwrap();
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }

        fn run(&self, script: &str, limit: Duration) -> Result<PathBuf, String> {
            let program = self.0.join("verify");
            fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
            fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
            run(&program, "asked", &self.0.join("checks"), limit)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const LONG: Duration = Duration::from_secs(60);

    #[test]
    fn a_verifier_answers_its_request_and_each_run_has_its_own_directory() {
        let scratch = Scratch::new();
        for n in 1..=2 {
            let evidence = scratch.run(r#"cp "$1" "$2""#, LONG).unwrap();
            assert_eq!(fs::read_to_string(&evidence).unwrap(), "asked");
            assert!(evidence.ends_with(format!("attempt-{n}/evidence.md")));
        }
    }

    /// Evidence counts behind status 0 alone, and each failure quotes the end of the output.
    #[test]
    fn a_failed_verifier_says_why() {
        let scratch = Scratch::new();
        for (script, why) in [
            (
                r#"cp "$1" "$2"; echo no reads; exit 3"#,
                "exit status: 3; its last output:\nno reads",
            ),
            ("echo done", "wrote no evidence; its last output:\ndone"),
            (r#"ln -s /etc/hostname "$2""#, "wrote no evidence"),
            ("kill -9 $$", "signal: 9"),
            ("yes | head -c 9000; kill -9 $$", "signal: 9"),
        ] {
            let said = scratch.run(script, LONG).unwrap_err();
            let kept = crate::deployment::end_of(&said);
            assert!(kept.contains(why), "{script}: {kept}");
        }
        let absent = run(&scratch.0.join("none"), "", &scratch.0.join("checks"), LONG).unwrap_err();
        assert!(absent.contains("none: No such file"), "{absent}");
        assert_eq!(attempts(&scratch.0.join("checks")).unwrap().len(), 5);
    }

    /// The child that a verifier leaves holds its output open, and dies with the verifier's group.
    #[test]
    fn a_verifier_is_stopped_at_its_limit_with_its_children_and_leaves_none() {
        let scratch = Scratch::new();
        let begun = Instant::now();
        let child = scratch.0.join("child");
        let leaves = format!("sleep 60 & echo $! > {}; echo begun", child.display());
        let ends = |script: String, limit, why: &str| {
            let said = scratch.run(&script, limit).unwrap_err();
            assert!(said.contains(why) && said.contains("begun"), "{said}");
            let pid = fs::read_to_string(&child).unwrap();
            let stat = Path::new("/proc").join(pid.trim()).join("stat");
            while fs::read_to_string(&stat).is_ok_and(|stat| !stat.contains(") Z ")) {
                assert!(begun.elapsed() < LONG, "the child runs on");
                thread::sleep(LOOK);
            }
        };
        ends(
            format!("{leaves}; wait"),
            Duration::from_secs(1),
            "past its limit of 1.0 seconds",
        );
        ends(leaves, LONG, "wrote no evidence");
        assert!(begun.elapsed() < LONG);
    }

    #[test]
    fn a_verifier_that_writes_without_end_is_stopped() {
        let said = Scratch::new().run("exec yes", LONG).unwrap_err();
        assert!(
            said.contains("output passed 16777216 bytes"),
            "{:.200}",
            said
        );
    }
}
