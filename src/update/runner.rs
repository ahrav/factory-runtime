//! The local process runner: one command, a Markdown instruction in and Markdown evidence out.
//! It holds no timer, no retry and no state of its own; the caller bounds and repeats a run.

use std::ffi::OsStr;
use std::fmt;
use std::fs;
use std::io::{self, ErrorKind, PipeReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

/// The name of the instruction's file in the caller's directory.
const INSTRUCTION: &str = "instruction.md";
/// The name of the evidence's file in the caller's directory.
pub(crate) const EVIDENCE: &str = "evidence.md";

/// How many of the process's last lines of output a failure carries.
const OUTPUT_LINES: usize = 20;
/// How many of the process's last bytes of output the runner keeps while it reads.
const OUTPUT_BYTES: usize = 16 * 1024;

/// Why a run did not pass.
#[derive(Debug)]
pub enum RunError {
    /// The command held no word, or making `dir` absolute (an empty `dir` is refused), the
    /// creation of the directory, the writing of the
    /// instruction, the removal of an earlier evidence file, the pipe, the start of the process
    /// or the wait for it failed.
    Io(io::Error),
    /// The process ended without a passed run.
    Failed(Failure),
}

/// A process that ended at a status above 0, or with no text in its evidence file, or both.
#[derive(Debug)]
pub struct Failure {
    /// How the process ended.
    pub status: ExitStatus,
    /// The absolute path where the evidence was to be written. A file may stand there.
    pub evidence: PathBuf,
    /// Whether the evidence file held UTF-8 text other than white space when the process ended.
    pub evidence_written: bool,
    /// The last lines of the process's standard output and standard error, as it wrote them.
    pub output: String,
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Io(error) => write!(f, "the run failed: {error}"),
            RunError::Failed(failure) => {
                write!(f, "the process ended with {}", failure.status)?;
                if !failure.evidence_written {
                    f.write_str(" and wrote no evidence")?;
                }
                if !failure.output.is_empty() {
                    write!(f, "; its last output:\n{}", failure.output)?;
                }
                Ok(())
            }
        }
    }
}

/// `Display` prints the inner error, so `source` gives none: a reporter that walks the chain
/// prints each message once.
impl std::error::Error for RunError {}

/// Runs `command`, a list of words with no shell, on `instruction`. The runner creates `dir`
/// where it is missing, writes the instruction to `instruction.md` there, and removes an
/// `evidence.md` an earlier run left there. It starts the command with two more words: the
/// instruction's path and the path of `evidence.md` in `dir`, where the evidence is to be
/// written. The run passes where the process ends at status 0 and the evidence file holds text;
/// it returns the evidence's path. Delivery alone completes nothing: status 0 with no evidence is
/// a failure. A relative `dir`, which must not be empty, is read against the working directory,
/// and the two paths the
/// command receives, the path returned and [`Failure::evidence`] are absolute.
///
/// The call returns once the process has ended and every process that holds its output has
/// closed it, so a process it left running holds the call. The runner keeps no handle a caller
/// could stop; a caller that bounds a run gives each attempt a directory of its own, so that a
/// late attempt cannot write the evidence of the next.
pub fn run<S: AsRef<OsStr>>(
    command: &[S],
    instruction: &str,
    dir: &Path,
) -> Result<PathBuf, RunError> {
    let (program, words) = command.split_first().ok_or_else(|| {
        RunError::Io(io::Error::new(
            ErrorKind::InvalidInput,
            "the command holds no word",
        ))
    })?;
    let dir = std::path::absolute(dir).map_err(RunError::Io)?;
    fs::create_dir_all(&dir).map_err(RunError::Io)?;
    let instruction_path = dir.join(INSTRUCTION);
    let evidence = dir.join(EVIDENCE);
    fs::write(&instruction_path, instruction).map_err(RunError::Io)?;
    // Evidence of an earlier run in this directory must not pass for this run's.
    match fs::remove_file(&evidence) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(RunError::Io(error)),
        _ => {}
    }
    let (reader, writer) = io::pipe().map_err(RunError::Io)?;
    let mut child = {
        let mut process = Command::new(program);
        process
            .args(words)
            .arg(&instruction_path)
            .arg(&evidence)
            .stdin(Stdio::null());
        process
            .stdout(writer.try_clone().map_err(RunError::Io)?)
            .stderr(writer);
        process.spawn().map_err(RunError::Io)?
        // `process` drops here with its ends of the pipe, so the read below ends with the
        // process's own output.
    };
    let output = tail(reader);
    let status = child.wait().map_err(RunError::Io)?;
    let evidence_written = evidence_written(&evidence);
    if status.success() && evidence_written {
        Ok(evidence)
    } else {
        Err(RunError::Failed(Failure {
            status,
            evidence,
            evidence_written,
            output,
        }))
    }
}

/// Whether the file at `evidence` holds UTF-8 text other than white space: the runner's test of
/// written evidence.
pub(crate) fn evidence_written(evidence: &Path) -> bool {
    fs::read_to_string(evidence).is_ok_and(|text| !text.trim().is_empty())
}

/// Reads the process's output to its end and keeps its last lines. The reader closes on return,
/// so a process still writing after a read error ends rather than blocks.
fn tail(mut reader: PipeReader) -> String {
    let mut kept = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => {
                kept.extend_from_slice(&chunk[..read]);
                // Trim in steps of `OUTPUT_BYTES` rather than on each read, so that the bytes
                // move once per step.
                if kept.len() > 2 * OUTPUT_BYTES {
                    kept.drain(..kept.len() - OUTPUT_BYTES);
                }
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    let text = String::from_utf8_lossy(&kept);
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(OUTPUT_LINES)..].join("\n")
}
