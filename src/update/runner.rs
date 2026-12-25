//! The local process runner: one command, a Markdown instruction in and Markdown evidence out.
//! It holds no retry and no state of its own: the caller names each run's limit and repeats a
//! run.

use std::ffi::OsStr;
use std::fmt;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::fs::{DirBuilderExt, FileExt, OpenOptionsExt};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use rustix::fs::{statx, AtFlags, StatxFlags};
use rustix::io::Errno;
use rustix::process::{kill_process_group, waitid, Pid, Signal, WaitId, WaitIdOptions};

use super::durable::{deepest_standing, sync, sync_upward, Durable, Walked};
use super::format::{named, shown};
use super::record::cut;
use super::usable;
use crate::lines::working_directory;

/// The caller's connection to the engine, which `run` keeps from every command.
pub(crate) const ADDRESS_VAR: &str = "TEMPORAL_ADDRESS";
pub(crate) const NAMESPACE_VAR: &str = "TEMPORAL_NAMESPACE";

const ATTEMPT: &str = "attempt-";
pub(crate) const INSTRUCTION: &str = "instruction.md";
const EVIDENCE: &str = "evidence.md";
const OUTPUT: &str = "output.log";

/// How many of the process's last lines of output a failure carries.
const OUTPUT_LINES: usize = 20;
/// `OUTPUT_BYTES` limits how far back from the end of `output.log` the runner reads to populate
/// [`Failure::output`].
const OUTPUT_BYTES: u64 = 16 * 1024;
/// A working value: the most bytes `output.log` may hold at a look of the runner's while the
/// command runs; above it the runner stops the command.
const LOG_BYTES: u64 = 16_777_216;
/// A working value: how long the runner waits between two looks at the length of `output.log`.
const LOG_LOOK: Duration = Duration::from_millis(100);
/// How many bytes of the evidence file the runner holds at a time while it judges the file.
const EVIDENCE_BYTES: usize = 64 * 1024;

/// Why a run did not pass.
#[derive(Debug)]
pub enum RunError {
    /// The runner returns `Io` if `dir` is empty, or any of these steps fails: making `dir`
    /// absolute, creating `dir`, reading it, creating the attempt directory, writing the
    /// instruction, creating the output file, or a sync that `run_numbered` makes ahead of
    /// the start; and as `PermissionDenied` where a handed mode
    /// lacks an owner bit the runner needs, behind the check of the command's words and the
    /// making of `dir`'s absolute path, ahead of the first directory, file and process. The
    /// error names the path that the step met: the directory of a creation, or the file of a
    /// creation or a write. For a refused creation above `dir` that directory is the first on the
    /// way that a look behind the refusal cannot see standing, which is not always the one that the
    /// system refused: behind a path longer than the system takes, or under a directory that cannot
    /// be searched, it is one that was not tried or one that stands.
    /// Each comes ahead of the start, so no command
    /// started, and the runner removed the files it had made and the attempt's directory where it
    /// had made one and nothing else stands in it: an entry that stood at the instruction's or the
    /// output's name ahead of the runner's creation of it stays, and the directory with it.
    Io(io::Error),
    /// The command did not start for want of a resource of the system (`EAGAIN`, `ENOMEM`,
    /// `EMFILE`, `ENFILE`, or `EPERM` from the C library's start of a process at its start). The
    /// runner removed the attempt's output log, its instruction and its directory, so nothing of
    /// the attempt reads as a start, and a run made again leaves no directory for each refusal; a
    /// log that could not go stays, with one line of the program and the reason behind the runner's
    /// own first lines.
    Unavailable(io::Error),
    /// The command cannot start: it holds no word, or its start failed for another reason, as
    /// a program that does not stand or may not be run. The error of such a start names the program
    /// and the attempt's output log, by [`unstartable`]. Where that log stands, it holds, behind the
    /// runner's own first lines, one line with the program and the reason.
    Unstartable(io::Error),
    /// The command started and the runner lost it: its look at the command's end failed, the
    /// limit's timer did not start, the host refused its signal at the limit or at the output's
    /// bound and the command then ended, or its final wait for the process failed. The group can
    /// run on, so an install, an application and a read whose run the runner lost end `unknown`,
    /// as one it stopped does.
    Lost(io::Error),
    /// The process ended without a passed run.
    Failed(Failure),
    /// The process ran to the run's `limit`, and the host took the runner's SIGKILL to its process
    /// group. The attempt's files stay as the stopped processes left them, and the runner judges
    /// none.
    Stopped { limit: Duration },
    /// The process's `output.log` held more than `bound` bytes at a look of the runner's while
    /// the process ran, and the host took the runner's SIGKILL to its process group. The files
    /// stay and are judged as behind [`RunError::Stopped`].
    Overran { bound: u64 },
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
    /// error in log order, from the last 16 KiB of `output.log` in the attempt's directory, and
    /// no part of the runner's own first lines. The first line can be partial, and the runner
    /// replaces invalid UTF-8 sequences with U+FFFD.
    pub output: String,
    /// The absolute path of `output.log` in the attempt's directory, which keeps the whole output
    /// behind the runner's own first lines.
    pub log: PathBuf,
    /// The error of the runner's signal to the group at the process's own end, where the host
    /// refused it: the group can run on, and an exit at 0 then names no evidence.
    /// The signal is one call for the whole group, read as sent where the host accepted that call
    /// for at least one process of the group, the ended command among them, which is no word on
    /// its delivery to each; so a refusal by a part of the group is not reported.
    pub unkilled: Option<io::Error>,
}

/// The run's end and no line of its output: the status, and evidence that was not written.
impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the process ended with {}", self.status)?;
        if !self.evidence_written && !(self.status.success() && self.unkilled.is_some()) {
            f.write_str(" and wrote no evidence")?;
        }
        if let Some(error) = &self.unkilled {
            write!(f, ", and its group took no signal: {error}")?;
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
            RunError::Unstartable(error) => write!(f, "{error}"),
            RunError::Lost(error) => write!(f, "the runner lost the started process: {error}"),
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
                    "the process ran past its limit of {:.1} seconds and was stopped",
                    limit.as_secs_f64()
                )
            }
            RunError::Overran { bound } => {
                write!(
                    f,
                    "the process's output passed its bound of {bound} bytes and it was stopped"
                )
            }
        }
    }
}

/// `Display` prints the inner error, so `source` gives none: a reporter that walks the chain
/// prints each message once.
impl std::error::Error for RunError {}

/// The clause that says a start of `program` failed with `error`, `log` being its attempt's
/// output log. It holds the first [`REASON_BYTES`](super::record::REASON_BYTES) of the program's name
/// at most, as the record holds a reason: the caller's word has no bound, and the engine's history
/// keeps the clause of each attempt. The log holds the name whole where that write succeeds.
pub fn unstartable(program: &OsStr, log: &Path, error: &io::Error) -> String {
    let (program, log) = (cut(&program.to_string_lossy()), log.display());
    format!("the program {program} cannot start: {error}; its output stands in {log}")
}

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
/// `output.log` in the attempt directory; it keeps the whole output, up to the stop at its bound
/// (below), behind one line of the runner's, which names the process that runs the command and its
/// working directory, and the attempt directories stay after the run, but for one whose making or
/// start failed as [`RunError::Io`] and [`RunError::Unavailable`] say: removing them is the
/// caller's. The runner creates `output.log` last ahead of the start: where the start fails for
/// want of a resource it removes the log, and where a command of at least one word does not
/// start for any other cause, it writes there, as it can, one line of the program and the cause,
/// with no argument, and returns [`RunError::Unstartable`], so a log that stands names an attempt
/// whose command started or cannot start, one whose log could not go, or one whose worker ended
/// ahead of the start. The runner
/// syncs none of the attempt's files or directories for a caller of this function, its
/// `output.log` never; the crate's activities have an install's and an application's instruction
/// synced ahead of the start, by `run_numbered`. Making the evidence durable is the
/// caller's as well, ahead of the return of the activity that reports it. The run
/// passes where the process ends at status 0 and the evidence file holds text. The runner reads
/// the evidence file to its end to judge that, 64 KiB at a time, so the file's size bounds
/// the time of the check and not the runner's memory. On success,
/// `run` returns the evidence path. `run` resolves a relative `dir` against the working
/// directory. Both paths appended to `command`, the path `run` returns,
/// [`Failure::evidence`] and [`Failure::log`] are absolute.
///
/// Each directory the runner creates takes the mode `dirs`, and `instruction.md` and
/// `output.log` the mode `files`, in the create call and as the caller hands them: the kernel
/// masks them by the umask, but not under a default ACL of the parent, so a caller hands modes
/// with no bit it masks, as [`modes`](super::modes) gives a request's. The runner creates in
/// its directories and reads its files back, so `dirs` keeps owner `rwx` and `files` owner read:
/// a mode that lacks one is refused ahead of the first directory.
///
/// The command starts with the caller's environment but for `TEMPORAL_ADDRESS` and
/// `TEMPORAL_NAMESPACE`, the caller's connection to the engine, which no command receives.
///
/// `run` blocks until the command exits, by itself or behind the signal it is sent at `limit`. The
/// command starts as the leader of a process group of its own. Where it runs to `limit`, the
/// runner sends SIGKILL to that group, waits for the command's end and returns
/// [`RunError::Stopped`]: the command and each descendant that stayed in its group end there,
/// once the signal reaches them, so a stopped run can leave its work in part. A descendant that
/// left the group runs on. A command that ends in the moment of `limit` can read as stopped.
/// While the command runs, the runner looks at the length of `output.log` every 100 ms; above
/// 16,777,216 bytes it stops the command in the same way and returns [`RunError::Overran`]. The
/// command can write past that bound until the next look, and one that ends by itself ahead of
/// that look ends as its status says.
/// A signal that the caller's own process group receives does not reach the command.
///
/// The runner waits for the command process alone, and a command's work ends with it. Where the
/// command ends inside `limit`, by an exit at any status or by a signal, the runner sends
/// SIGKILL to its group ahead of reading its status, so each descendant that stayed in the
/// group is killed there as at `limit` and takes no further step of its own once it takes that
/// signal: a process that must outlive its command leaves the group. The runner waits for no
/// descendant's end, at the leader's end as at `limit`: a system call that a killed process was
/// inside at the signal can still finish, so a write it had begun can reach `evidence.md`,
/// `output.log` or the command's target behind the runner's read of them and behind the run's
/// return. A descendant that left the group runs on: where it inherited the command's output
/// handles it can write to `output.log` after `run` returns, and it can change `evidence.md`
/// or `output.log` between the command's end and the runner's read of them.
///
/// The caller leaves the command waitable by this call alone: no other waiter of the process
/// reaps the command, and SIGCHLD is not ignored in the process, where the kernel reaps it. Where
/// that does not hold, the runner's look at the command's end finds no child, the run sends no
/// signal for that look and returns [`RunError::Lost`], and the command's group runs on, but for a
/// signal that the timer of `limit` sent earlier.
///
/// The runner and the command name every file of the attempt by its path, so the run holds
/// while `dir` and the attempt directory stay where they are from the start of the run to its
/// end. The runner checks that `evidence.md` is a regular file, following a symbolic link,
/// ahead of opening it, and reads `output.log` only on a failure, from its own handle of the
/// file it created and not by the name. A party that writes in the attempt directory can put a
/// FIFO at that name between the check and the open, and the open then blocks until a writer
/// opens the FIFO. The attempt directory is the caller's, and the runner does not defend it against
/// such a party.
pub fn run<S: AsRef<OsStr>>(
    command: &[S],
    instruction: &str,
    dir: &Path,
    limit: Duration,
    modes: (u32, u32),
) -> Result<PathBuf, RunError> {
    run_numbered(command, instruction, dir, limit, modes, false, &mut None)
}

/// [`run`], which leaves in `stands` the number of its attempt where the attempt's directory
/// stands behind it, and what `stands` held where the run left none: so over the makings of one
/// caller's attempt it names the last whose directory stands.
///
/// Where `synced`, the command starts behind the syncs of its instruction: of `instruction.md`,
/// through the handle that wrote it, then, by [`sync_upward`], of each directory from the attempt's
/// up for as long as the worker can make a name there. Behind them the runner writes one line more
/// of its own into `output.log`, which says where that walk ended. So a loss of power leaves no
/// effect of the command whose instruction no file states, under the model of `super::durable` and
/// where the names above the walk's end are durable, which another party made. A sync that fails, a
/// directory that cannot be opened for its own among them, ends the run
/// as [`RunError::Io`]: no command started, and the runner removed the attempt's files and its
/// directory where the system lets it. The syncs count in no limit of the command.
pub(crate) fn run_numbered<S: AsRef<OsStr>>(
    command: &[S],
    instruction: &str,
    dir: &Path,
    limit: Duration,
    (files, dirs): (u32, u32),
    synced: bool,
    stands: &mut Option<u64>,
) -> Result<PathBuf, RunError> {
    let (program, words) = command.split_first().ok_or_else(|| {
        RunError::Unstartable(io::Error::new(
            ErrorKind::InvalidInput,
            "the process cannot start: the command holds no word",
        ))
    })?;
    let dir = std::path::absolute(dir).map_err(|error| RunError::Io(named(dir, error)))?;
    let checked = usable(&dir, dirs, 0o700).and_then(|()| usable(&dir, files, 0o400));
    checked.map_err(|e| RunError::Io(io::Error::new(ErrorKind::PermissionDenied, e)))?;
    let made = DirBuilder::new().mode(dirs).recursive(true).create(&dir);
    made.map_err(|error| RunError::Io(unmade_directory(&dir, error)))?;
    let (n, attempt) = create_attempt(&dir, dirs).map_err(RunError::Io)?;
    let stood = stands.replace(n);
    let instruction_path = attempt.join(INSTRUCTION);
    let evidence = attempt.join(EVIDENCE);
    let output_path = attempt.join(OUTPUT);
    // A making refused here leaves no attempt's directory, as a start refused for want of a
    // resource does below: no command started in it, and a caller may make the run again. The
    // runner removes the names it made alone, so an entry that stood at a name ahead of its
    // creation stays, and the directory with it.
    let mut unmade = |made: &[&str]| {
        if unmake(&attempt, made) {
            *stands = stood;
        }
    };
    let mut refused = |made: &[&str], error| {
        unmade(made);
        RunError::Io(error)
    };
    let (at_instruction, at_output) = (
        |error| named(&instruction_path, error),
        |error| named(&output_path, error),
    );
    let mut new = File::options();
    new.write(true).create_new(true).mode(files);
    let mut written = new
        .open(&instruction_path)
        .map_err(|error| refused(&[], at_instruction(error)))?;
    written
        .write_all(instruction.as_bytes())
        .map_err(|error| refused(&[INSTRUCTION], at_instruction(error)))?;
    if synced {
        let content = Durable::File {
            path: &instruction_path,
            handle: Some(&written),
        };
        sync(content).map_err(|error| refused(&[INSTRUCTION], io::Error::other(error)))?;
    }
    drop(written);
    let mut output = OpenOptions::new()
        .read(true)
        .append(true)
        .create_new(true)
        .mode(files)
        .open(&output_path)
        .map_err(|error| refused(&[INSTRUCTION], at_output(error)))?;
    let mut own = own_line();
    output
        .write_all(own.as_bytes())
        .map_err(|error| refused(&[INSTRUCTION, OUTPUT], at_output(error)))?;
    if synced {
        let walked = sync_upward(&attempt)
            .map_err(|error| refused(&[INSTRUCTION, OUTPUT], io::Error::other(error)))?;
        let line = walk_line(&walked);
        output
            .write_all(line.as_bytes())
            .map_err(|error| refused(&[INSTRUCTION, OUTPUT], at_output(error)))?;
        own += &line;
    }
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
        Err(error) => match unstarted(output, &output_path, program.as_ref(), error) {
            RunError::Unavailable(error) => {
                // `unstarted` removed the output log.
                unmade(&[INSTRUCTION]);
                return Err(RunError::Unavailable(error));
            }
            error => return Err(error),
        },
    };
    let (status, stopped) = wait_within(&mut child, limit, &output).map_err(RunError::Lost)?;
    match stopped {
        Ok(Some(Stop::Limit)) => return Err(RunError::Stopped { limit }),
        // A log-limit check can observe the limit after the leader has exited.
        Ok(Some(Stop::Log)) if status.signal() == Some(Signal::KILL.as_raw()) => {
            return Err(RunError::Overran { bound: LOG_BYTES })
        }
        Ok(_) | Err(_) => {}
    }
    let evidence_written = (stopped.is_ok() || !status.success()) && holds_text(&evidence);
    if status.success() && evidence_written {
        Ok(evidence)
    } else {
        Err(RunError::Failed(Failure {
            status,
            evidence,
            evidence_written,
            output: tail(&output, &own),
            log: output_path,
            unkilled: stopped.err().map(io::Error::from),
        }))
    }
}

/// The first line of an attempt's `output.log`, the runner's own: the process that runs the
/// command, which the worker is, and the working directory that the command starts in.
fn own_line() -> String {
    let line = format!(
        "the runner: the worker's process {}, in the working directory {}",
        std::process::id(),
        working_directory()
    );
    shown(&line) + "\n"
}

/// The second line of an install's and an application's `output.log`, the runner's own: where the
/// walk of syncs ahead of the command's start ended.
fn walk_line(walked: &Walked) -> String {
    let line = format!("the runner: synced the instruction and each directory up to {walked}");
    shown(&line) + "\n"
}

/// The error of a start of `program` that failed with `error`, `output` being the attempt's
/// output log at `path`. For want of a resource the log goes, so that nothing of the attempt
/// reads as a start; for any other cause, and where the log cannot go, the log keeps one line
/// more, with the program and the reason, and no argument.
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
    let wants = Errno::from_io_error(&error).is_some_and(|errno| wanting.contains(&errno));
    if wants && fs::remove_file(path).is_ok() {
        return RunError::Unavailable(error);
    }
    let shown = Path::new(program).display();
    let _ = writeln!(&output, "the runner did not start {shown}: {error}");
    if wants {
        return RunError::Unavailable(error);
    }
    let told = unstartable(program, path, &error);
    RunError::Unstartable(io::Error::new(error.kind(), told))
}

/// Why the timer of a run stopped its command.
#[derive(Clone, Copy)]
enum Stop {
    Limit,
    Log,
}

/// Waits for `child`, the leader of a process group of its own, to end, sends SIGKILL to what is
/// left of its group and reads its status. Where it runs to `limit`, or `log`, its output, holds
/// more than `LOG_BYTES` at a look, the timer sends SIGKILL to the group, and the second value
/// names that stop where the host took the signal; it is the error of a refused signal at the end.
///
/// The main thread waits for the end with the child left unread, so where `run`'s caller leaves
/// the child to this wait alone, the child's id names the child's group, and no later one, for
/// as long as the timer or the main thread can signal the group: the status is read behind the
/// timer's end and the signal at the child's end. Behind a look that found no child, neither
/// signals; a signal that the timer sent earlier stands. The main thread wakes at the child's end,
/// and the timer every `LOG_LOOK`.
fn wait_within(
    child: &mut Child,
    limit: Duration,
    log: &File,
) -> io::Result<(ExitStatus, Result<Option<Stop>, Errno>)> {
    let group = Pid::from_child(child);
    let begun = Instant::now();
    let (ended, timer_wait) = mpsc::channel::<()>();
    let unwaitable = &Mutex::new(false);
    let waited = thread::scope(|scope| {
        let timer = thread::Builder::new().spawn_scoped(scope, move || {
            let stop = loop {
                let look = LOG_LOOK.min(limit.saturating_sub(begun.elapsed()));
                if timer_wait.recv_timeout(look) != Err(RecvTimeoutError::Timeout) {
                    return Ok(None);
                }
                if begun.elapsed() >= limit {
                    break Stop::Limit;
                }
                // The limit's kill waits behind this look, so it takes the length that the host
                // holds and asks no server of a network file system for a newer one.
                let unsynced = AtFlags::EMPTY_PATH | AtFlags::STATX_DONT_SYNC;
                let entry = statx(log, "", unsynced, StatxFlags::SIZE);
                if entry.is_ok_and(|entry| entry.stx_size > LOG_BYTES) {
                    break Stop::Log;
                }
            };
            let unwaitable = unwaitable.lock().unwrap_or_else(PoisonError::into_inner);
            if !*unwaitable {
                kill_process_group(group, Signal::KILL)?;
            }
            Ok(Some(stop))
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
        *unwaitable.lock().unwrap_or_else(PoisonError::into_inner) = exited.is_err();
        // The timer is told first, so the signal below takes none of the command's limit.
        drop(ended);
        let killed = match &exited {
            Err(error) if error.raw_os_error() == Some(Errno::CHILD.raw_os_error()) => Ok(()),
            // A command's work ends with its leader, at any status: what is left of its group
            // is killed here as at the limit. The leader, ended and unread, keeps the group's id,
            // so where nothing else is left the signal reaches that leader alone.
            _ => kill_process_group(group, Signal::KILL),
        };
        let stopped: Result<_, Errno> = timer.join().expect("the timer does not panic");
        exited?;
        Ok(match stopped? {
            Some(stop) => Ok(Some(stop)),
            None => killed.map(|()| None),
        })
    });
    let status = child.wait();
    waited.and_then(|stopped| Ok((status?, stopped)))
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

/// Removes `made`, the files of `attempt` that this run created and whose command did not start,
/// and the directory where nothing else stands in it, by their names and with no handle, so that
/// a want of handles leaves no more than it found where it can. Tells whether the directory went.
fn unmake(attempt: &Path, made: &[&str]) -> bool {
    for name in made {
        let _ = fs::remove_file(attempt.join(name));
    }
    fs::remove_dir(attempt).is_ok()
}

/// The error of a refused creation of `dir` and the directories above it, with the path of the
/// first on the way to `dir` that a look behind the refusal cannot see standing as a directory.
/// That is the one that could not be made, except behind a path longer than the system takes or
/// under a directory that cannot be searched, where it is one that was not tried or one that
/// stands.
fn unmade_directory(dir: &Path, error: io::Error) -> io::Error {
    let stood = deepest_standing(dir);
    let unmade = dir.ancestors().take_while(|at| *at != stood).last();
    named(unmade.unwrap_or(dir), error)
}

/// Makes the next attempt's directory in `dir`, and returns its number with its path. An error
/// names the directory that it met.
fn create_attempt(dir: &Path, mode: u32) -> io::Result<(u64, PathBuf)> {
    let mut n = highest_attempt(dir).map_err(|error| named(dir, error))?;
    loop {
        n = n.checked_add(1).ok_or_else(|| {
            let full = "no attempt number stands past the highest in the directory";
            named(dir, io::Error::other(full))
        })?;
        let attempt = dir.join(format!("{ATTEMPT}{n}"));
        match DirBuilder::new().mode(mode).create(&attempt) {
            Ok(()) => return Ok((n, attempt)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(named(&attempt, error)),
        }
    }
}

/// The highest `n` of an `attempt-<n>` entry in `dir`, or 0 where there is none.
fn highest_attempt(dir: &Path) -> io::Result<u64> {
    let mut highest = 0;
    for entry in fs::read_dir(dir)? {
        let name = entry?.file_name();
        let n = name
            .to_str()
            .and_then(|name| name.strip_prefix(ATTEMPT))
            .and_then(|n| n.parse::<u64>().ok());
        highest = highest.max(n.unwrap_or(0));
    }
    Ok(highest)
}

/// Whether `path` names a regular file of UTF-8 text with a character other than white space,
/// a control character or a default ignorable code point. The regular-file check precedes the
/// open, so evidence validation skips pipes and devices before opening them.
fn holds_text(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|entry| {
        entry.is_file() && File::open(path).is_ok_and(|file| reads_as_text(file, entry.len()))
    })
}

/// Whether `file`, of `length` bytes when the runner looked, is UTF-8 text to its end and
/// holds a visible character. The file is read through one buffer of at most `EVIDENCE_BYTES`,
/// so its size is no bound on the runner's memory, and each part is judged once: the bytes of
/// a character that the end of a part cuts wait for the next part.
fn reads_as_text(mut file: File, length: u64) -> bool {
    let size = usize::try_from(length).unwrap_or(EVIDENCE_BYTES);
    let mut buffer = vec![0; size.clamp(EVIDENCE_BYTES / 16, EVIDENCE_BYTES)];
    // How many bytes at the buffer's start wait for the rest of their character.
    let mut held = 0;
    let mut seen = false;
    loop {
        let filled = match file.read(&mut buffer[held..]) {
            Ok(0) => return seen && held == 0,
            Ok(read) => held + read,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(_) => return false,
        };
        let whole = whole_characters(&buffer[..filled]);
        let Ok(text) = std::str::from_utf8(&buffer[..whole]) else {
            return false;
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

/// The last lines of the command's output in the log `file`, which `own`, the runner's own lines,
/// begins unless the command truncated the log, as a shell's `>/dev/stderr` does.
fn tail(file: &File, own: &str) -> String {
    let mut bytes = Vec::new();
    let read = file.metadata().and_then(|entry| {
        let mut first = vec![0; own.len()];
        let stands = file.read_exact_at(&mut first, 0).is_ok() && first == own.as_bytes();
        let own = if stands { own.len() as u64 } else { 0 };
        let start = entry.len().saturating_sub(OUTPUT_BYTES).max(own);
        bytes.resize(entry.len().saturating_sub(start) as usize, 0);
        file.read_exact_at(&mut bytes, start)
    });
    if read.is_err() {
        return String::new();
    }
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(OUTPUT_LINES)..].join("\n")
}
