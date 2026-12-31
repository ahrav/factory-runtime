//! One run of a kit's verifier, bounded in time and in output: the request goes in as a file, and
//! the evidence comes out as one.

use super::attempts;
use crate::files;
use crate::text::named;
use rustix::fs::{statx, AtFlags, StatxFlags};
use rustix::io::Errno;
use rustix::process::{kill_process_group, waitid, Pid, Signal, WaitId, WaitIdOptions};
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::os::unix::ffi::OsStrExt;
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
/// A verifier that has stood still for this long at its limit is stopped. One that works on gets more time.
const STILL: Duration = Duration::from_secs(20);
/// The most time of one that works on: this many limits, and no more than this time where its limit is less.
const LIMITS: u32 = 4;
const MOST: Duration = Duration::from_secs(900);
/// The time between two looks at the work of a verifier.
const WORK: Duration = Duration::from_millis(250);
/// How far back from its end a failure quotes the output. The record of a failure keeps the last 2,048 characters
/// of its text, so the cause ahead of the quotation stays.
const QUOTED_BYTES: u64 = 1536;

/// Why a run gave no evidence.
#[derive(Debug)]
pub struct Failed {
    pub why: String,
    /// It ran out of time, which says more on the host than on the release.
    pub slow: bool,
}

/// Runs `program REQUEST EVIDENCE` and returns the path of the evidence, where the program ended at
/// status 0 inside `limit` and left a regular file there. `limit` counts the work of the program and its children: at that time by the
/// clock it is stopped where it has used as much of the processors, or stands still. Where it does neither, its host gives it little, and
/// it goes on. Each run has a new directory
/// `dir/attempt-<n>`, one past the highest that stands, which holds the request, the evidence and
/// `output.log`.
///
/// An exit status that is the number of an error in `files::OF_DISK` attributes the failure to the host's disk.
///
/// The program leads a process group of its own. The group gets a SIGKILL at the end of its time, at an output
/// past its bound, and at the program's own end, so no child of a verifier outlives it.
pub fn run(program: &Path, request: &str, dir: &Path, limit: Duration) -> Result<PathBuf, Failed> {
    let other = |why: String| Failed { why, slow: false };
    let (attempt, output) = prepare(request, dir).map_err(|error| other(error.to_string()))?;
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
        other(named(program, error).to_string())
    })?;
    let (mut slow, mut own) = (false, None);
    let why = match wait(&mut child, limit, &output) {
        Err(error) => format!("the verifier was lost: {error}"),
        // A kill that came behind the program's own end stopped nothing.
        Ok((status, Some(Stop::Limit))) if killed(status) => {
            slow = true;
            let limit = limit.as_secs_f64();
            format!("the verifier ran past its limit of {limit:.1} seconds and was stopped")
        }
        Ok((status, Some(Stop::Output))) if killed(status) => {
            format!("the verifier's output passed {OUTPUT_BYTES} bytes and it was stopped")
        }
        Ok((status, _)) if !status.success() => {
            let mut errors = files::OF_DISK.into_iter();
            own = errors.find(|error| status.code() == Some(error.raw_os_error()));
            format!("the verifier ended with {status}")
        }
        Ok(_) => match evidence.symlink_metadata() {
            Ok(seen) if seen.is_file() => return Ok(evidence),
            Err(error) if files::of_disk(&error.to_string()) => {
                own = Errno::from_io_error(&error);
                "the evidence of the verifier does not read".to_owned()
            }
            _ => "the verifier wrote no evidence".to_owned(),
        },
    };
    let said = last_of(&output);
    let said = said.trim_end();
    let why = if said.is_empty() {
        why
    } else {
        format!("{why}; its last output:\n{said}")
    };
    let why = match own {
        Some(error) if why.ends_with(&error.to_string()) => why,
        // `output.log` can lack the error, since it can lie on the same disk.
        Some(error) => format!("{why}. {error}"),
        None => files::of_program(why),
    };
    Err(Failed { why, slow })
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

/// The processor time that the group GROUP and its ended children have used, in ticks. `stat` waits for no process, and `cmdline` and
/// `maps` can.
fn used(group: Pid) -> u64 {
    let all = fs::read_dir("/proc").into_iter().flatten().flatten();
    let ticks = all.filter_map(|entry| {
        let name = entry.file_name();
        let first = name.as_bytes().first()?;
        let stat = first
            .is_ascii_digit()
            .then(|| fs::read(entry.path().join("stat")));
        let stat = String::from_utf8_lossy(&stat?.ok()?).into_owned();
        // The name of the program stands in brackets and can hold any sign.
        let rest: Vec<&str> = stat.rsplit_once(") ")?.1.split(' ').collect();
        let number = |at: usize| rest.get(at)?.parse::<u64>().ok();
        (number(2)? == group.as_raw_nonzero().get() as u64)
            .then(|| (11..15).filter_map(number).sum::<u64>())
    });
    ticks.sum()
}

/// What a verifier has done by the last looks at it.
struct Work {
    group: Pid,
    limit: Duration,
    looked: Instant,
    ticks: u64,
    /// The last look at which it had done more than ahead of it.
    moved: Instant,
}

impl Work {
    fn of(group: Pid, limit: Duration, begun: Instant) -> Work {
        Work {
            group,
            limit,
            looked: begun,
            ticks: 0,
            moved: begun,
        }
    }

    /// Whether the time of the verifier has ended, PAST the time since its start.
    fn ended(&mut self, past: Duration) -> bool {
        let still = STILL.min(self.limit);
        // The looks begin so far ahead of the limit that a verifier which stands still is known as such there.
        if past + still + WORK < self.limit {
            return false;
        }
        if self.looked.elapsed() >= WORK || past >= self.limit {
            let ticks = used(self.group);
            // An ended child that nobody waits for takes its ticks along, so less is a change too.
            if ticks != self.ticks {
                (self.ticks, self.moved) = (ticks, Instant::now());
            }
            self.looked = Instant::now();
        }
        let most = (self.limit * LIMITS).min(MOST.max(self.limit));
        let second = rustix::param::clock_ticks_per_second().max(1);
        let done = Duration::from_millis(self.ticks.saturating_mul(1000) / second);
        past >= self.limit && (past >= most || done >= self.limit || self.moved.elapsed() >= still)
    }
}

/// Waits for `child`, the leader of a process group, kills what is left of its group and reads its
/// status. A timer kills the group at the end of its time and at an output past its bound.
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
        let timer = thread::Builder::new().spawn_scoped(scope, move || {
            let mut work = Work::of(group, limit, begun);
            loop {
                if told.recv_timeout(LOOK) != Err(RecvTimeoutError::Timeout) {
                    return None;
                }
                let stop = if work.ended(begun.elapsed()) {
                    Stop::Limit
                } else if length(output) > OUTPUT_BYTES {
                    Stop::Output
                } else {
                    continue;
                };
                let _ = kill_process_group(group, Signal::KILL);
                return Some(stop);
            }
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
    use crate::deployment::tests::executable;
    use crate::durable::staging;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            let dir = staging(&std::env::temp_dir().canonicalize().unwrap().join("probe")).unwrap();
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }

        fn run(&self, script: &str, limit: Duration) -> Result<PathBuf, String> {
            self.tried(script, limit).map_err(|failed| failed.why)
        }

        fn tried(&self, script: &str, limit: Duration) -> Result<PathBuf, Failed> {
            let program = self.0.join("verify");
            executable(&program, &format!("#!/bin/sh\n{script}\n"));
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
        assert!(absent.why.contains("none: No such file"), "{absent:?}");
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

    /// Rejects a limit by the clock alone: a host that gives little of its processors makes a sound verifier last longer. Also rejects one
    /// that lets a verifier go on which has had its work, or which stands still.
    #[test]
    fn a_verifier_that_a_busy_host_slows_down_goes_on_and_no_other_does() {
        let scratch = Scratch::new();
        let second = Duration::from_secs(1);
        let begun = Instant::now();
        // About a tenth of a processor on each machine. A count of steps would cost a fast one less than a tick in a second.
        let little = "timeout --foreground 0.01 sh -c 'while :; do :; done'; sleep 0.1";
        let slowly =
            format!("n=0; while [ $n -lt 35 ]; do n=$((n + 1)); {little}; done; cp \"$1\" \"$2\"");
        scratch.tried(&slowly, 3 * second).unwrap();
        assert!(begun.elapsed() > 3 * second);
        // One that has had its seconds of work, and one that stands still, end well ahead of four times the limit. Eight loops have had them
        // by then on a loaded machine too.
        let works = "for n in 1 2 3 4 5 6 7 8; do while :; do :; done & done; wait";
        for script in [works, "echo begun; sleep 30"] {
            let begun = Instant::now();
            let failed = scratch.tried(script, 2 * second).unwrap_err();
            assert!(failed.slow, "{failed:?}");
            let past = begun.elapsed();
            assert!(past < 6 * second, "{script}: {past:?}");
        }
        assert!(!scratch.tried("exit 3", second).unwrap_err().slow);
        // One that always does a little ends at four times its limit.
        let begun = Instant::now();
        let on = format!("while :; do {little}; done");
        assert!(scratch.tried(&on, 2 * second).unwrap_err().slow);
        let past = begun.elapsed();
        assert!(past >= 6 * second && past < 16 * second, "{past:?}");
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
