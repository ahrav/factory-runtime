//! The local process runner: one command, a Markdown instruction in and Markdown evidence out.
//! It holds no retry and no state of its own: the caller names each run's limit and repeats a
//! run.

use std::ffi::OsStr;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use rustix::io::Errno;
use rustix::process::{kill_process_group, waitid, Pid, Signal, WaitId, WaitIdOptions};

use super::instruction::stated_authority;
use super::{sync, Durable, FormatError};
use crate::connection::{ADDRESS_VAR, NAMESPACE_VAR};

const ATTEMPT: &str = "attempt-";
const INSTRUCTION: &str = "instruction.md";
const EVIDENCE: &str = "evidence.md";
const OUTPUT: &str = "output.log";
/// The mark of a run: created empty ahead of the command's start, and filled behind its wait with
/// its exit code, or `signal`, and whether the runner took its evidence.
const STATUS: &str = "status";

/// How many of the process's last lines of output a failure carries.
const OUTPUT_LINES: usize = 20;
/// `OUTPUT_BYTES` limits how far back from the end of `output.log` the runner reads to populate
/// [`Failure::output`].
const OUTPUT_BYTES: u64 = 16 * 1024;
/// How many bytes of the evidence file the runner holds at a time while it judges the file.
const EVIDENCE_BYTES: usize = 64 * 1024;

/// Why a run did not pass.
#[derive(Debug)]
pub enum RunError {
    /// The runner returns `Io` if `dir` is empty, or any of these steps fails: making `dir`
    /// absolute, creating `dir`, reading it, creating the attempt directory, writing the
    /// instruction, creating the output file, starting the limit's timer, or waiting for the
    /// process. Every step but the last two comes ahead of the start, so no command started.
    Io(io::Error),
    /// The command did not start for want of a resource of the system (`EAGAIN`, `ENOMEM`,
    /// `EMFILE`, `ENFILE`, or `EPERM` from the C library's start of a process at its start). The
    /// runner removed the attempt's output log, so the attempt holds nothing that reads as a
    /// start.
    Unavailable(io::Error),
    /// The command cannot start: it holds no word, or its start failed for another reason, as
    /// a program that does not stand or may not be run, or for want of a resource where the
    /// runner could not remove the log. Where the attempt's output log stands, it holds one line
    /// with the program and the reason.
    Unstartable(io::Error),
    /// The process ended without a passed run.
    Failed(Failure),
    /// The process ran to the run's `limit`, and the runner killed its process group. The
    /// attempt's files stay as the stopped processes left them, and the runner judges none.
    Stopped { limit: Duration },
}

/// The runner reports `Failure` if the process exits unsuccessfully or `evidence_written` is
/// false.
#[derive(Debug)]
pub struct Failure {
    /// `status.code()` returns `None` when a signal terminates the process. In a `Failure`,
    /// status 0 implies `evidence_written` is false.
    pub status: ExitStatus,
    /// The absolute path where the evidence was to be written. A file may stand there.
    pub evidence: PathBuf,
    /// `evidence_written` is true if the runner's check of the evidence path, made after the
    /// process exited, found a regular UTF-8 file (a symbolic link to one counts) that holds at
    /// least one character other than white space, a control character or a default ignorable
    /// code point, such as a zero-width space or a byte order mark.
    pub evidence_written: bool,
    /// `output` contains up to the last 20 lines of combined standard output and standard
    /// error in log order, from the last 16 KiB of `output.log` in the attempt's directory. The
    /// first line can be partial, and the runner replaces invalid UTF-8 sequences with U+FFFD.
    pub output: String,
    /// The absolute path of `output.log` in the attempt's directory, which keeps the whole output.
    pub log: PathBuf,
    /// The failed write or sync of the run's mark, which leaves the mark empty; `None` where both
    /// passed.
    pub unmarked: Option<String>,
}

/// The run's end and no line of its output: the status, evidence that was not written, and a mark
/// that was not filled.
impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the process ended with {}", self.status)?;
        if !self.evidence_written {
            f.write_str(" and wrote no evidence")?;
        }
        if let Some(error) = &self.unmarked {
            write!(f, "; its mark was not filled: {error}")?;
        }
        Ok(())
    }
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Io(error) => write!(f, "the run failed: {error}"),
            RunError::Unavailable(error) => {
                write!(
                    f,
                    "the process did not start for want of a resource: {error}"
                )
            }
            RunError::Unstartable(error) => write!(f, "the process cannot start: {error}"),
            RunError::Failed(failure) => {
                write!(f, "{failure}")?;
                if !failure.output.is_empty() {
                    write!(f, "; its last output:\n{}", failure.output)?;
                }
                Ok(())
            }
            RunError::Stopped { limit } => {
                write!(
                    f,
                    "the process ran past its limit of {limit:?} and was stopped"
                )
            }
        }
    }
}

/// `Display` prints the inner error, so `source` gives none: a reporter that walks the chain
/// prints each message once.
impl std::error::Error for RunError {}

/// Runs `command`, a list of words with no shell, on `instruction`. The runner creates `dir`
/// where it is missing and, under it, the attempt directory `attempt-<n>`, with `n` one past
/// the highest that stands in `dir` (1 where none stands), so each run's files stand apart from
/// those of every earlier or overlapping run in `dir`, also where an attempt below the highest
/// was removed ahead of the run. Where the highest attempt's directory was removed, or one is
/// removed while the runner reads `dir` or between that read and its creation of the attempt
/// directory, the next run can take its number again. A caller that removes attempt
/// directories does so while no run in `dir` picks its number, and keeps the highest and each
/// whose paths a running command or a saved result still names. The runner
/// reads `dir` for the numbers, so `dir` must be readable. It writes `instruction.md` in the
/// attempt directory and appends two words to the command: the paths of `instruction.md` and
/// `evidence.md`, both in the attempt directory. Standard output and standard error go to
/// `output.log` in the attempt directory; it keeps the whole output, and the attempt
/// directories stay after the run: bounding and removing them are the caller's. The runner
/// creates `output.log` last ahead of the start: where the start fails for want of a resource
/// it removes the log, and for any other cause it writes there the program's name and why, so
/// a log that stands names an attempt whose command started or cannot start. Ahead of the log it
/// creates the run's mark `status`, empty, and fails where an entry stands at that name; it
/// removes the mark where the start fails. Behind the wait for a command that ended by itself, it
/// fills the mark through the handle that created it with the exit code, or `signal`, and
/// `evidence` where the evidence is a regular file, its last link not followed, that holds text,
/// else `none`, and syncs it. A fill that fails leaves the run's end as it was: a failure carries
/// it in [`Failure::unmarked`], and a pass returns its evidence. A stopped run's mark stays empty.
/// The runner
/// syncs none of the attempt's other files or directories; making the evidence durable is the
/// caller's as well, ahead of the return of the activity that reports it. The run
/// passes where the process ends at status 0 and the evidence file holds text. The runner reads
/// the evidence file to its end to judge that, 64 KiB at a time, so the file's size bounds
/// the time of the check and not the runner's memory. On success,
/// `run` returns the evidence path. `run` resolves a relative `dir` against the working
/// directory. Both paths appended to `command`, the path `run` returns, and
/// [`Failure::evidence`] are absolute.
///
/// The command starts with the caller's environment but for `TEMPORAL_ADDRESS` and
/// `TEMPORAL_NAMESPACE`, the caller's connection to the engine, which no command receives.
///
/// `run` blocks until the command exits or has run for `limit`, whichever comes first. The
/// command starts as the leader of a process group of its own. Where it runs to `limit`, the
/// runner sends SIGKILL to that group, waits for the command's end and returns
/// [`RunError::Stopped`]: the command and each descendant that stayed in its group end there,
/// with no step of their own, so a stopped run can leave its work in part. A descendant that
/// left the group runs on. A command that ends in the moment of `limit` can read as stopped.
/// A signal that the caller's own process group receives does not reach the command.
///
/// The runner waits for the command process alone. Where the command exits inside `limit`, the
/// runner signals nothing: descendants that inherit its output handles can write to
/// `output.log` after `run` returns, and stopping them is the caller's. A descendant that is
/// still running when the command exits can also change `evidence.md` or `output.log` between
/// that exit and the runner's read of them.
///
/// The runner and the command name every file of the attempt by its path, so the run holds
/// while `dir` and the attempt directory stay where they are from the start of the run to its
/// end. The runner checks that `evidence.md` is a regular file, following a symbolic link,
/// ahead of opening it, and opens `output.log` for reading only on a failure. A party that
/// writes in the attempt directory can put a FIFO at either name between the check and the
/// open, or ahead of the read of `output.log`, and the open then blocks until a writer opens
/// the FIFO. The attempt directory is the caller's, and the runner does not defend it against
/// such a party.
pub fn run<S: AsRef<OsStr>>(
    command: &[S],
    instruction: &str,
    dir: &Path,
    limit: Duration,
) -> Result<PathBuf, RunError> {
    let (program, words) = command.split_first().ok_or_else(|| {
        RunError::Unstartable(io::Error::new(
            ErrorKind::InvalidInput,
            "the command holds no word",
        ))
    })?;
    let dir = std::path::absolute(dir).map_err(RunError::Io)?;
    fs::create_dir_all(&dir).map_err(RunError::Io)?;
    let attempt = create_attempt(&dir).map_err(RunError::Io)?;
    let instruction_path = attempt.join(INSTRUCTION);
    let evidence = attempt.join(EVIDENCE);
    let output_path = attempt.join(OUTPUT);
    File::create_new(&instruction_path)
        .and_then(|mut file| file.write_all(instruction.as_bytes()))
        .map_err(RunError::Io)?;
    let mark_path = attempt.join(STATUS);
    let mut mark = File::create_new(&mark_path).map_err(RunError::Io)?;
    let output = OpenOptions::new()
        .append(true)
        .create_new(true)
        .open(&output_path)
        .map_err(RunError::Io)?;
    let spawned = output.try_clone().and_then(|stdout| {
        Command::new(program)
            .args(words)
            .arg(&instruction_path)
            .arg(&evidence)
            .env_remove(ADDRESS_VAR)
            .env_remove(NAMESPACE_VAR)
            .stdin(Stdio::null())
            .stdout(stdout)
            .stderr(output.try_clone()?)
            .process_group(0)
            .spawn()
    });
    let mut child = match spawned {
        Ok(child) => child,
        Err(error) => {
            let _ = fs::remove_file(&mark_path);
            return Err(unstarted(output, &output_path, program.as_ref(), error));
        }
    };
    let (status, stopped) = wait_within(&mut child, limit).map_err(RunError::Io)?;
    if stopped {
        return Err(RunError::Stopped { limit });
    }
    let code = status
        .code()
        .map_or("signal".to_owned(), |code| code.to_string());
    let taken = taken(&evidence).unwrap_or(false);
    let evidence_written = taken || holds_text(&evidence);
    let taken = if taken { "evidence" } else { "none" };
    let unmarked = writeln!(mark, "{code} {taken}")
        .map_err(|e| FormatError::io(&mark_path, e))
        .and_then(|()| {
            sync(Durable::File {
                path: &mark_path,
                handle: Some(&mark),
            })
        });
    if status.success() && evidence_written {
        Ok(evidence)
    } else {
        Err(RunError::Failed(Failure {
            status,
            evidence,
            evidence_written,
            output: tail(&output_path),
            log: output_path,
            unmarked: unmarked.err().map(|e| e.to_string()),
        }))
    }
}

/// The error of a start of `program` that failed with `error`, `output` being the attempt's
/// output log at `path`. For want of a resource the log goes, so that nothing of the attempt
/// reads as a start; for any other cause, and where the log cannot go, the log keeps one line
/// with the program and the reason, and no argument.
fn unstarted(output: File, path: &Path, program: &OsStr, error: io::Error) -> RunError {
    // `EPERM` among them: glibc 2.34's `posix_spawn`, which the standard library starts the
    // command by, returns it where the kernel refused its `clone` with `EAGAIN` or `ENOMEM`, as
    // a run on Linux arm64 under a limit of 0 processes showed. A program that may not be run
    // ends with `EACCES` or `ENOEXEC`.
    let wanting = [
        Errno::AGAIN,
        Errno::NOMEM,
        Errno::MFILE,
        Errno::NFILE,
        Errno::PERM,
    ];
    if Errno::from_io_error(&error).is_some_and(|errno| wanting.contains(&errno))
        && fs::remove_file(path).is_ok()
    {
        return RunError::Unavailable(error);
    }
    let named = Path::new(program).display();
    let _ = writeln!(&output, "the runner did not start {named}: {error}");
    RunError::Unstartable(error)
}

/// Waits for `child`, the leader of a process group of its own, to end, and reads its status.
/// Where it runs to `limit`, the process group is killed first, and the second value is true.
///
/// The main thread waits for the end with the child left unread, so the child's id names the
/// child, and no later process, for as long as the timer can signal the group: the status is
/// read behind the timer's end. The wait wakes at the child's end, and at no interval.
fn wait_within(child: &mut Child, limit: Duration) -> io::Result<(ExitStatus, bool)> {
    let group = Pid::from_child(child);
    let (ended, timer_wait) = mpsc::channel::<()>();
    let waited = thread::scope(|scope| {
        let timer = thread::Builder::new().spawn_scoped(scope, move || {
            let outlived = timer_wait.recv_timeout(limit) == Err(RecvTimeoutError::Timeout);
            if outlived {
                // The group is gone where its last process ended in this moment.
                let _ = kill_process_group(group, Signal::KILL);
            }
            outlived
        });
        let timer = match timer {
            Ok(timer) => timer,
            Err(error) => {
                // With no timer the run has no bound, so the command does not run on.
                let _ = kill_process_group(group, Signal::KILL);
                return Err(error);
            }
        };
        let exited = exited_unread(group);
        drop(ended);
        let stopped = timer.join().expect("the timer does not panic");
        exited.map(|()| stopped)
    });
    let status = child.wait()?;
    Ok((status, waited?))
}

/// Blocks until the child `pid` has ended, and leaves its status unread.
fn exited_unread(pid: Pid) -> io::Result<()> {
    loop {
        match waitid(
            WaitId::Pid(pid),
            WaitIdOptions::EXITED | WaitIdOptions::NOWAIT,
        ) {
            Ok(_) => return Ok(()),
            Err(Errno::INTR) => {}
            Err(errno) => return Err(errno.into()),
        }
    }
}

fn create_attempt(dir: &Path) -> io::Result<PathBuf> {
    let mut n = highest_attempt(dir)?;
    loop {
        n = n.checked_add(1).ok_or_else(|| {
            io::Error::other("no attempt number stands past the highest in the directory")
        })?;
        let attempt = dir.join(format!("{ATTEMPT}{n}"));
        match fs::create_dir(&attempt) {
            Ok(()) => return Ok(attempt),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
}

/// The highest `n` of an `attempt-<n>` entry in `dir`, or 0 where there is none.
fn highest_attempt(dir: &Path) -> io::Result<u64> {
    let mut highest = 0;
    for entry in fs::read_dir(dir)? {
        highest = highest.max(number(&entry?.file_name()).unwrap_or(0));
    }
    Ok(highest)
}

/// The `n` of an entry named `attempt-<n>`.
fn number(name: &OsStr) -> Option<u64> {
    name.to_str()?.strip_prefix(ATTEMPT)?.parse().ok()
}

/// The output log marks an attempted start; [`Attempt::judged`] reads the run's judgement on
/// demand.
pub(crate) struct Attempt {
    pub log: Option<PathBuf>,
    dir: PathBuf,
}

impl Attempt {
    /// `judged` returns the evidence path where the run judged no: its mark, a regular file,
    /// reads an exit code above 0 and `evidence`, and the evidence, read again, is taken by the
    /// stage's rule. An empty mark, or one that reads otherwise, is a run whose end is not known.
    pub(crate) fn judged(&self) -> io::Result<Option<PathBuf>> {
        let mark = self.dir.join(STATUS);
        let filled = match fs::symlink_metadata(&mark) {
            Ok(entry) if entry.is_file() => fs::read(&mark)?,
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
            _ => return Ok(None),
        };
        let code = filled.strip_suffix(b" evidence\n");
        let code = code.and_then(|code| std::str::from_utf8(code).ok()?.parse::<i32>().ok());
        let evidence = self.dir.join(EVIDENCE);
        Ok((code > Some(0) && taken(&evidence)?).then_some(evidence))
    }

    /// The authority version that the attempt's instruction states in its list item
    /// `- authority: <n>`; none where it states none there, or no instruction stands.
    pub(crate) fn authority(&self) -> io::Result<Option<u64>> {
        match fs::read_to_string(self.dir.join(INSTRUCTION)) {
            Ok(text) => Ok(stated_authority(&text)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }
}

/// The attempts of the runs in `dir`, in the order of their numbers: each directory named as
/// `create_attempt` names one; none where `dir` does not stand.
pub(crate) fn attempts(dir: &Path) -> io::Result<Vec<Attempt>> {
    let entries = match fs::read_dir(dir) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut numbered = Vec::new();
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let made = number(&name).filter(|n| name.to_str() == Some(&format!("{ATTEMPT}{n}")));
        if let (Some(n), true) = (made, entry.file_type()?.is_dir()) {
            numbered.push((n, dir.join(name)));
        }
    }
    numbered.sort();
    let mut found = Vec::with_capacity(numbered.len());
    for (_, attempt) in numbered {
        let log = attempt.join(OUTPUT);
        // A log that cannot be looked at is no proof that nothing started.
        let log = match log.symlink_metadata() {
            Ok(_) => Some(log),
            Err(error) if error.kind() == ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        found.push(Attempt { log, dir: attempt });
    }
    Ok(found)
}

/// Whether `path` names a regular file of UTF-8 text with a character other than white space,
/// a control character or a default ignorable code point. The regular-file check precedes the
/// open, so evidence validation skips pipes and devices before opening them.
fn holds_text(path: &Path) -> bool {
    text(path).unwrap_or(false)
}

/// Whether `path` is evidence by the stage's rule: a regular file, its last link not followed,
/// that holds text by [`text`]'s predicate.
fn taken(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(entry) if !entry.is_file() => Ok(false),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        looked => looked.and_then(|_| text(path)),
    }
}

/// `text` applies the [`holds_text`] predicate and propagates I/O errors with one exception: a
/// missing entry reads as no text.
fn text(path: &Path) -> io::Result<bool> {
    let entry = match fs::metadata(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        entry => entry?,
    };
    if !entry.is_file() {
        return Ok(false);
    }
    reads_as_text(File::open(path)?, entry.len())
}

/// Whether `file`, of `length` bytes when the runner looked, is UTF-8 text to its end and
/// holds a visible character. The file is read through one buffer of at most `EVIDENCE_BYTES`,
/// so its size is no bound on the runner's memory, and each part is judged once: the bytes of
/// a character that the end of a part cuts wait for the next part.
fn reads_as_text(mut file: File, length: u64) -> io::Result<bool> {
    let size = usize::try_from(length).unwrap_or(EVIDENCE_BYTES);
    let mut buffer = vec![0; size.clamp(EVIDENCE_BYTES / 16, EVIDENCE_BYTES)];
    // How many bytes at the buffer's start wait for the rest of their character.
    let mut held = 0;
    let mut seen = false;
    loop {
        let filled = match file.read(&mut buffer[held..]) {
            Ok(0) => return Ok(seen && held == 0),
            Ok(read) => held + read,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        let whole = whole_characters(&buffer[..filled]);
        let Ok(text) = std::str::from_utf8(&buffer[..whole]) else {
            return Ok(false);
        };
        seen = seen || text.chars().any(visible);
        buffer.copy_within(whole..filled, 0);
        held = filled - whole;
    }
}

/// The length of `bytes` without the bytes at its end that open a character of UTF-8 and stop
/// short of its end, at most 3, so that text cut at any byte splits behind a whole character.
/// The check of the text is `from_utf8`'s: bytes that are no text fail there, or wait for a
/// next part and fail with it or at the end of the file.
fn whole_characters(bytes: &[u8]) -> usize {
    for (back, byte) in bytes.iter().rev().take(3).enumerate() {
        let width = match byte {
            0x80..=0xBF => continue,
            0xC0..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF7 => 4,
            _ => 1,
        };
        return if width > back + 1 {
            bytes.len() - back - 1
        } else {
            bytes.len()
        };
    }
    bytes.len()
}

/// Whether a reader of the evidence sees `c`.
fn visible(c: char) -> bool {
    !c.is_whitespace() && !c.is_control() && !default_ignorable(c)
}

/// Unicode's default ignorable code points (`Default_Ignorable_Code_Point` of Unicode 16), which
/// a reader of the evidence does not see: zero-width characters, joiners, variation selectors,
/// the byte order mark and the like.
fn default_ignorable(c: char) -> bool {
    const RANGES: [(u32, u32); 17] = [
        (0x00AD, 0x00AD),
        (0x034F, 0x034F),
        (0x061C, 0x061C),
        (0x115F, 0x1160),
        (0x17B4, 0x17B5),
        (0x180B, 0x180F),
        (0x200B, 0x200F),
        (0x202A, 0x202E),
        (0x2060, 0x206F),
        (0x3164, 0x3164),
        (0xFE00, 0xFE0F),
        (0xFEFF, 0xFEFF),
        (0xFFA0, 0xFFA0),
        (0xFFF0, 0xFFF8),
        (0x1BCA0, 0x1BCA3),
        (0x1D173, 0x1D17A),
        (0xE0000, 0xE0FFF),
    ];
    RANGES
        .iter()
        .any(|&(low, high)| (low..=high).contains(&u32::from(c)))
}

fn tail(path: &Path) -> String {
    let mut bytes = Vec::new();
    let read = File::open(path).and_then(|mut file| {
        let length = file.metadata()?.len();
        file.seek(SeekFrom::Start(length.saturating_sub(OUTPUT_BYTES)))?;
        file.take(OUTPUT_BYTES).read_to_end(&mut bytes)
    });
    if read.is_err() {
        return String::new();
    }
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(OUTPUT_LINES)..].join("\n")
}
