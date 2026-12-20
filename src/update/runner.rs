//! The local process runner: one command, a Markdown instruction in and Markdown evidence out.
//! It holds no timer, no retry and no state of its own; the caller bounds and repeats a run.

use std::ffi::OsStr;
use std::fmt;
use std::fs;
use std::io::{self, ErrorKind, PipeReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

/// The file names the runner uses in the caller's directory.
const INSTRUCTION: &str = "instruction.md";
const EVIDENCE: &str = "evidence.md";

/// How much of the process's output a failure carries.
const OUTPUT_LINES: usize = 20;
const OUTPUT_BYTES: usize = 16 * 1024;

/// Why a run did not pass.
#[derive(Debug)]
pub enum RunError {
    /// The command held no word, the instruction could not be written, or the process could not
    /// be started or waited for.
    Io(io::Error),
    /// The process ended without a passed run.
    Failed(Failure),
}

/// A process that ended at a status above 0, or with no text in its evidence file, or both.
#[derive(Debug)]
pub struct Failure {
    /// How the process ended.
    pub status: ExitStatus,
    /// Whether the evidence file held text when the process ended.
    pub evidence_written: bool,
    /// The last lines of the process's standard output and standard error, as it wrote them.
    pub output: String,
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Io(error) => write!(f, "the run did not start: {error}"),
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

impl std::error::Error for RunError {}

/// Runs `command`, a list of words with no shell, on `instruction`. The instruction is written to
/// `instruction.md` in `dir`, and the command is started with two more words: that file's path
/// and the path of `evidence.md` in `dir`, where its evidence is to be written. The run passes
/// where the process ends at status 0 and the evidence file holds text; it returns the
/// evidence's path. Delivery alone completes nothing: status 0 with no evidence is a failure.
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
    fs::create_dir_all(dir).map_err(RunError::Io)?;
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
    let evidence_written = fs::read_to_string(&evidence).is_ok_and(|text| !text.trim().is_empty());
    if status.success() && evidence_written {
        Ok(evidence)
    } else {
        Err(RunError::Failed(Failure {
            status,
            evidence_written,
            output,
        }))
    }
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
