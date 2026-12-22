//! The lines that the worker writes for its operator on its standard error, through one thread of
//! their own, so that a stream that takes no byte holds back neither the worker's start, nor an
//! activity's report, nor the stop.

use std::io::{self, Write};
use std::sync::mpsc::{self, SyncSender};
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

use crate::update::shown;

/// A working value: how many lines wait for the stream, behind which a further line is lost.
const WAITING: usize = 256;

/// What the thread takes: a line, or the question whether each line ahead of it was written.
enum Said {
    Line(String),
    Written(SyncSender<()>),
}

/// The way to the thread, once [`open`] started it.
static SAID: OnceLock<SyncSender<Said>> = OnceLock::new();

/// Starts the thread that writes the process's lines on its standard error. The worker calls it
/// once, ahead of its first line; in a process that does not, [`say`] writes nothing.
pub fn open() -> io::Result<()> {
    let (said, lines) = mpsc::sync_channel(WAITING);
    let write = move || {
        for said in lines {
            match said {
                // A line that cannot be written, as to a full device, is lost.
                Said::Line(line) => drop(io::stderr().write_all(line.as_bytes())),
                Said::Written(asked) => drop(asked.send(())),
            }
        }
    };
    let writer = thread::Builder::new().name("lines".to_owned()).spawn(write);
    writer.map(|_| drop(SAID.set(said)))
}

/// Hands `line` to the thread behind the prefix `factory-runtime: `, as one physical line, and
/// waits for nothing: a line that comes while [`WAITING`] others wait is lost.
pub fn say(line: &str) {
    if let Some(said) = SAID.get() {
        let _ = said.try_send(Said::Line(physical(line)));
    }
}

/// `line` as the stream gets it, with each control character escaped.
fn physical(line: &str) -> String {
    format!("factory-runtime: {}\n", shown(line))
}

/// Waits until the lines handed over so far are written, no longer than `limit`.
pub fn written(limit: Duration) {
    let (asked, answer) = mpsc::sync_channel(1);
    if let Some(said) = SAID.get() {
        let _ = said.try_send(Said::Written(asked));
        let _ = answer.recv_timeout(limit);
    }
}

/// The process's working directory as a line names it, or why it has none to name.
pub fn working_directory() -> String {
    std::env::current_dir().map_or_else(|e| format!("(unknown: {e})"), |d| d.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A failure's line end and escape are written as their escapes, by hand, and a quote, a
    /// backslash and a letter outside ASCII stay, so a path reads as it stands. Rejects a line
    /// handed on as it came, whose text can open a second line in the worker's name.
    #[test]
    fn a_line_of_the_worker_is_one_physical_line() {
        let text = "/r/a'b\\c/é: no\nfactory-runtime: \u{1b}[2J";
        let line = "factory-runtime: /r/a'b\\c/é: no\\nfactory-runtime: \\u{1b}[2J\n";
        assert_eq!(physical(text), line);
    }
}
