//! Starts a program of the last release that passed. The campaign's own copy starts in its
//! place where the store cannot give one, so no fault of the store or of a release stops a job.

use super::clean::is_digest;
use super::{pin, require, PinnedRelease, Subscription};
use crate::procs::{self, Table};
use crate::text::{parse_rfc3339, rfc3339, shown};
use rustix::fs::{flock, FlockOperation};
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::fs::{self, DirBuilder, File};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

/// The names a start and the cleanup share, below the store and below a subscription.
const LEASES: &str = "leases";
const USES: &str = "uses.jsonl";
const EARLIER_USES: &str = "uses.1.jsonl";
/// The begin of a `fallback` where the caller named no program of its own, so nothing started.
const NOTHING: &str = "nothing started";
/// The size at which the file of the starts becomes the earlier one.
const MAX_USES: u64 = 2 * 1024 * 1024;

/// One start of a program through the store. The process becomes that program, so `pid` names
/// the job itself.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Start {
    pub at: String,
    pub pid: u32,
    pub program: String,
    pub generation: Option<u64>,
    pub digest: Option<String>,
    /// Why the campaign's own copy started. Absent where the release's program started.
    pub fallback: Option<String>,
    /// The start of the process in ticks of the boot BOOT. With PID these name one process, whatever the clock said. An earlier build wrote neither.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_ticks: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boot: Option<String>,
}

/// How far the clock of a start can lie ahead of the begin of its process, for a record of an earlier build.
const SLACK: Duration = Duration::from_secs(2);

impl Start {
    /// The number of its process at this host, with the start of that in ticks. None: it lives no more.
    pub fn lives(&self, table: &mut Table) -> Option<(u32, u64)> {
        if let (Some(ticks), Some(boot)) = (self.start_ticks, &self.boot) {
            if !table.is_boot(boot) {
                return None;
            }
            return Some((table.find(self.pid, ticks)?, ticks));
        }
        let live = procs::live(self.pid)?;
        let same = parse_rfc3339(&self.at).is_some_and(|at| live.began <= at + SLACK);
        same.then_some((self.pid, live.ticks))
    }
}

fn open(path: &Path) -> io::Result<File> {
    let file = File::options()
        .append(true)
        .create(true)
        .mode(0o600)
        .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
        .open(path)?;
    require(file.metadata()?.is_file(), "expected a regular file")?;
    Ok(file)
}

pub(super) fn lease(root: &Path, digest: &str) -> io::Result<File> {
    let dir = root.join(LEASES);
    match DirBuilder::new().mode(0o700).create(&dir) {
        Err(error) if error.kind() != ErrorKind::AlreadyExists => Err(error),
        _ => open(&dir.join(digest)),
    }
}

// A sandbox can show the store read-only, and a lock needs no write. The installer makes the file.
// The lock belongs to the open file, which the program and each of its children inherit. The
// kernel drops it at the end of the last of them, so a killed job leaves no lease behind.
fn hold(root: &Path, digest: &str) -> io::Result<File> {
    let file = File::open(root.join(LEASES).join(digest)).or_else(|_| lease(root, digest))?;
    flock(&file, FlockOperation::NonBlockingLockShared)?;
    rustix::io::fcntl_setfd(&file, rustix::io::FdFlags::empty())?;
    Ok(file)
}

fn note(root: &Path, key: &Subscription, start: &Start) -> io::Result<()> {
    let dir = key.dir(root)?;
    let path = dir.join(USES);
    let long = || fs::symlink_metadata(&path).is_ok_and(|seen| seen.len() > MAX_USES);
    if long() {
        // Of the starts at one moment one moves the file, and it looks again under the lock.
        let turn = open(&dir.join("uses.lock"))?;
        if flock(&turn, FlockOperation::NonBlockingLockExclusive).is_ok() && long() {
            let earlier = dir.join(EARLIER_USES);
            // The line of a process stays for as long as that lives, so a long job keeps its release here.
            let mut table = Table::default();
            let text = fs::read_to_string(&earlier).unwrap_or_default();
            let kept = text.lines().filter(|line| {
                let start = serde_json::from_str::<Start>(line);
                start.is_ok_and(|start| start.lives(&mut table).is_some())
            });
            let kept: String = kept.map(|line| format!("{line}\n")).collect();
            fs::rename(&path, &earlier)?;
            if !kept.is_empty() {
                open(&path)?.write_all(kept.as_bytes())?;
            }
        }
    }
    // One write of one line, so the lines of starts at one moment stay whole.
    open(&path)?.write_all(format!("{}\n", serde_json::to_string(start)?).as_bytes())
}

/// What became of the start WHO that got no release, by its `fallback` WHY.
pub fn fell(who: &str, why: &str) -> String {
    match why.strip_prefix(NOTHING) {
        Some(why) => format!("{who} started nothing{why}"),
        None => format!("{who} took the campaign's own program: {why}"),
    }
}

/// Every start on record, the oldest first.
pub fn starts(root: &Path, key: &Subscription) -> io::Result<Vec<Start>> {
    let dir = key.dir(root)?;
    let mut all = Vec::new();
    for name in [EARLIER_USES, USES] {
        let text = match fs::read_to_string(dir.join(name)) {
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            text => text?,
        };
        for line in text.lines() {
            all.push(serde_json::from_str::<Start>(line)?);
        }
    }
    // The line of a long job comes along each time that the file is turned.
    all.sort_by(|a, b| a.at.cmp(&b.at));
    Ok(all)
}

/// The last start of this subscription, for a reader that joins it to the job's own record.
pub fn last_start(root: &Path, key: &Subscription) -> io::Result<Option<Start>> {
    let dir = key.dir(root)?;
    for name in [USES, EARLIER_USES] {
        let text = match fs::read_to_string(dir.join(name)) {
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            text => text?,
        };
        if let Some(line) = text.lines().next_back() {
            return Ok(Some(serde_json::from_str(line)?));
        }
    }
    Ok(None)
}

// A closed standard error loses the line and stops no job.
fn say(line: &str) {
    let _ = writeln!(io::stderr(), "{}", shown(line));
}

/// What a write to a closed pipe does to the started program. The caller had this setting ahead of
/// this process, whose own start changed it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BrokenPipe {
    Ends,
    IsAnError,
}

/// Ignores SIGPIPE from now on, and returns whether this process already ignored it.
fn ignore_broken_pipes() -> bool {
    extern "C" {
        // The declaration of the C library, where an action is an address or one of two numbers.
        fn signal(number: i32, action: usize) -> usize;
    }
    const IGNORE: usize = 1;
    // SAFETY: the call is async-signal-safe, takes two numbers and touches no memory of this process.
    unsafe { signal(rustix::process::Signal::PIPE.as_raw(), IGNORE) == IGNORE }
}

/// Whether this process started with SIGPIPE ignored.
static STARTED_IGNORING: AtomicBool = AtomicBool::new(false);

/// Startup code runs the functions of `.init_array` before the Rust runtime sets SIGPIPE to ignored, so `look` sees the setting
/// of the caller.
#[used]
#[link_section = ".init_array"]
static LOOK: extern "C" fn() = {
    extern "C" fn look() {
        STARTED_IGNORING.store(ignore_broken_pipes(), Ordering::Relaxed);
    }
    look
};

impl BrokenPipe {
    /// The setting with which the caller started this process.
    pub fn of_the_caller() -> Self {
        match STARTED_IGNORING.load(Ordering::Relaxed) {
            true => BrokenPipe::IsAnError,
            false => BrokenPipe::Ends,
        }
    }

    /// Becomes COMMAND with this setting. The return is the reason why it did not start.
    fn exec(self, command: &mut Command) -> io::Error {
        if self == BrokenPipe::IsAnError {
            // SAFETY: the closure runs in this process ahead of `exec` and makes one
            // async-signal-safe call.
            unsafe {
                command.pre_exec(|| {
                    ignore_broken_pipes();
                    Ok(())
                });
            }
        }
        let error = command.exec();
        // `exec` leaves the default behind, by which a line to a closed standard error would end this
        // process ahead of the campaign's own program.
        ignore_broken_pipes();
        error
    }
}

/// Becomes PROGRAM of the last release that passed its exercise, with ARGS. Where the store
/// cannot give that release, or its program cannot start, the process becomes OWN, the
/// campaign's own copy, says why and records it. It returns the reason where neither starts.
/// No job runs twice: a program that has started is never replaced.
pub fn start(
    root: &Path,
    key: &Subscription,
    own: Option<&Path>,
    program: &str,
    args: &[OsString],
    broken_pipe: BrokenPipe,
) -> String {
    // A full disk or a damaged record must not stop the campaign's job.
    let record = |release: Option<&PinnedRelease>, why: Option<&str>| {
        let born = procs::own();
        let line = Start {
            at: rfc3339(SystemTime::now()),
            pid: std::process::id(),
            program: program.to_owned(),
            generation: release.map(|r| r.generation),
            digest: release.map(|r| r.digest.clone()),
            fallback: why.map(str::to_owned),
            start_ticks: born.as_ref().map(|born| born.0),
            boot: born.map(|born| born.1),
        };
        if let Err(error) = note(root, key, &line) {
            say(&format!("kit: start not recorded: {error}"));
        }
    };
    let release = || -> io::Result<(PinnedRelease, PathBuf, Option<File>)> {
        require(
            Path::new(program)
                .components()
                .all(|part| matches!(part, Component::Normal(_))),
            "PROGRAM must name a file inside the release",
        )?;
        let release = pin(root, key)?;
        // Without the lock the cleanup still sees the process by its program's path.
        let held = hold(root, &release.digest)
            .map_err(|error| say(&format!("kit: no lease: {error}")))
            .ok();
        let path = release.tree.join(program);
        Ok((release, path, held))
    };
    let why = match release() {
        Ok((release, path, _held)) => {
            record(Some(&release), None);
            let pinned = serde_json::to_string(&release).unwrap_or_default();
            let mut command = Command::new(&path);
            let error = broken_pipe.exec(command.args(args).env("KIT_PIN", pinned));
            format!("{program} of release {}: {error}", release.generation)
        }
        Err(error) => error.to_string(),
    };
    let Some(own) = own else {
        record(None, Some(&format!("{NOTHING}: {why}")));
        return why;
    };
    say(&format!("kit: {why}; starting {}", own.display()));
    record(None, Some(&why));
    let mut command = Command::new(own);
    let error = broken_pipe.exec(command.args(args).env_remove("KIT_PIN"));
    format!("{why}; {}: {error}", own.display())
}

/// How long a look waits for another one. That one has the lock for a few opens of a file, so a longer wait is for a holder that is stopped.
const TURN: Duration = Duration::from_secs(5);

/// The lock PATH, once no other look has it. A sandbox can show the store read-only, and a lock needs no write.
fn turn(path: &Path) -> io::Result<File> {
    let file = File::open(path).or_else(|_| open(path))?;
    let end = Instant::now() + TURN;
    loop {
        match flock(&file, FlockOperation::NonBlockingLockExclusive) {
            Ok(()) => return Ok(file),
            Err(rustix::io::Errno::WOULDBLOCK) if Instant::now() < end => {
                thread::sleep(Duration::from_millis(20));
            }
            Err(rustix::io::Errno::WOULDBLOCK) => {
                let why = format!(
                    "another look has held looks.lock for {} seconds",
                    TURN.as_secs()
                );
                return Err(io::Error::new(ErrorKind::TimedOut, why));
            }
            Err(error) => return Err(error.into()),
        }
    }
}

/// The releases of ROOT that a program which started through the store, or a child of one, still holds. SPARED is what the next start takes, and no look
/// here comes in its way.
pub fn leased(root: &Path, spared: Option<&str>) -> io::Result<Vec<String>> {
    let names = match fs::read_dir(root.join(LEASES)) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        names => names?,
    };
    // Two looks at one moment would each take the other one for a job.
    let _turn = turn(&root.join(LEASES).join("looks.lock"))?;
    let mut all = Vec::new();
    for name in names {
        let Ok(digest) = name?.file_name().into_string() else {
            continue;
        };
        let here = is_digest(&digest) && root.join("releases").join(&digest).is_dir();
        if here && spared != Some(&*digest) && free(root, &digest)?.is_none() {
            all.push(digest);
        }
    }
    Ok(all)
}

/// Whether a program that started through the store, or a child of one, still holds DIGEST.
/// The caller keeps the answer's file for as long as no new job may take the release.
pub(super) fn free(root: &Path, digest: &str) -> io::Result<Option<File>> {
    let file = File::open(root.join(LEASES).join(digest)).or_else(|_| lease(root, digest))?;
    match flock(&file, FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => Ok(Some(file)),
        Err(rustix::io::Errno::WOULDBLOCK) => Ok(None),
        Err(error) => Err(error.into()),
    }
}
