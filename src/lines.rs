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

    /// Tells this test binary, run again as a child, to say its lines.
    const SAYS: &str = "FACTORY_RUNTIME_TEST_SAYS_LINES";

    /// At a stream that takes no byte a line past the 256 that wait is lost, and saying it waits
    /// for nothing: a child whose standard error is a full pipe with no reader says 300 lines and
    /// ends at its status 3, inside the case's own wait of 30 seconds. Rejects a line that waits
    /// for room among the waiting ones, on the thread of the activity whose report it holds back.
    #[test]
    fn a_line_past_the_waiting_ones_is_lost_and_waits_for_nothing() {
        if std::env::var_os(SAYS).is_some() {
            open().expect("the thread of the lines");
            (0..300).for_each(|n| say(&format!("line {n}")));
            std::process::exit(3);
        }
        let (reader, mut writer) = io::pipe().expect("a pipe");
        let stderr = writer.try_clone().expect("a copy of its end");
        let size = rustix::pipe::fcntl_getpipe_size(&reader).expect("the pipe's size");
        writer.write_all(&vec![0; size]).expect("fill the pipe");
        let name = "lines::tests::a_line_past_the_waiting_ones_is_lost_and_waits_for_nothing";
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name])
            .env(SAYS, "1")
            .stdout(std::process::Stdio::null())
            .stderr(stderr)
            .spawn()
            .expect("run this test again as a child");
        let until = std::time::Instant::now() + Duration::from_secs(30);
        let ended = loop {
            match child.try_wait().expect("look at the child") {
                None if std::time::Instant::now() < until => {
                    thread::sleep(Duration::from_millis(50))
                }
                ended => break ended,
            }
        };
        let _ = child.kill();
        let _ = child.wait();
        assert_eq!(ended.and_then(|status| status.code()), Some(3));
        drop(reader);
    }
}
