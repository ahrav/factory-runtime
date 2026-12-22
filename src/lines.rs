//! The lines that the worker writes for its operator on its standard error, through one thread of
//! their own, so that a stream that takes no byte holds back neither the worker's start, nor an
//! activity's report, nor the stop.

use std::io::{self, Write};
use std::sync::mpsc::{self, SyncSender};
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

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
        let line = format!("factory-runtime: {}\n", one_line(line));
        let _ = said.try_send(Said::Line(line));
    }
}

/// Waits until the lines handed over so far are written, no longer than `limit`.
pub fn written(limit: Duration) {
    let (asked, answer) = mpsc::sync_channel(1);
    if let Some(said) = SAID.get() {
        let _ = said.try_send(Said::Written(asked));
        let _ = answer.recv_timeout(limit);
    }
}

/// `text` with each control character written as its escape, so that it stays one line.
pub fn one_line(text: &str) -> String {
    let mut line = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_control() {
            line.extend(c.escape_debug());
        } else {
            line.push(c);
        }
    }
    line
}

/// The process's working directory as a line names it, or why it has none to name.
pub fn working_directory() -> String {
    std::env::current_dir().map_or_else(|e| format!("(unknown: {e})"), |d| d.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line's end, an escape and a C1 control are written as their escapes, by hand, and a
    /// quote, a backslash and a letter outside ASCII stay as they are, so a path reads as it
    /// stands. Rejects a text whose line end makes a second line, and `escape_debug` of the whole.
    #[test]
    fn one_line_escapes_the_control_characters_alone() {
        let text = "/r/a'b\\c/é: no\nfactory-runtime: \u{1b}[2J\u{9b}";
        let line = "/r/a'b\\c/é: no\\nfactory-runtime: \\u{1b}[2J\\u{9b}";
        assert_eq!(one_line(text), line);
    }
}
