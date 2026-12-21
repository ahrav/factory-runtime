//! These tests exercise the commands with no server: their validation before the connection,
//! their statuses, and the lines they print. Every expected word is written here by hand.

mod common;

use common::{example, TempDir};
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::process::{Command, Output, Stdio};

fn command<S: AsRef<OsStr>>(args: &[S]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_factory-runtime"));
    command
        .args(args)
        .env_remove("TEMPORAL_ADDRESS")
        .env_remove("TEMPORAL_NAMESPACE");
    command
}

fn run<S: AsRef<OsStr>>(args: &[S]) -> Output {
    command(args).output().expect("run the binary")
}

/// The usage as a call for help prints it, each line written here by hand.
const USAGE: &str = "usage:
  factory-runtime worker --apply <command> --verify <command>
  factory-runtime request <file>
  factory-runtime answer --request <id> --as <name>
  factory-runtime record --request <id> --out <file>
  factory-runtime --help
The server is the one TEMPORAL_ADDRESS names, in the namespace TEMPORAL_NAMESPACE names; the
server holds the namespace already, since no command creates one. The two options of worker
and of answer go in either order.
worker: each command is split into words at blank space and started with no shell, so no word
of it holds a blank: name a script by a path free of blanks. The applier runs once for a
request and the verifier up to 3 times, each run for up to 60 seconds; the worker kills the
process group of a run that reaches its 60 seconds. On SIGTERM or SIGINT the worker takes no
new task, waits for the commands it runs and ends at status 0.
request: waits for the update's reply and prints its outcome with the result's path. Beside
the result, the files of a failed application or verification stand under runs/<id>/, and any
instruction that a failed assignment laid under assignments/.
answer: prints that the server took the answer; the result's answered_by names whose answer
counted.
record: writes the update's record as a worker returns it, and waits up to 15 seconds for one.
";

fn request(from: &str, to: &str) -> (TempDir, String) {
    let dir = TempDir::new();
    let text = fs::read_to_string(example("request.json")).expect("read the shipped request");
    assert!(text.contains(from), "{from} stands in the shipped request");
    let file = dir.write("request.json", &text.replacen(from, to, 1));
    (dir, file.to_str().expect("a UTF-8 path").to_owned())
}

#[test]
fn request_refuses_an_owner_that_leaves_its_directory_by_the_field_name() {
    let (_dir, file) = request(r#""ada""#, r#""../ada""#);
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("field `owner`"), "{stderr}");
}

/// A result named as the runtime's directory `runs` reads, and `check_paths` refuses it behind
/// the reader. Rejects a command that leaves `check_paths` out.
#[test]
fn request_refuses_a_result_named_as_a_directory_of_the_runtime() {
    let (_dir, file) = request(r#""result.json""#, r#""runs""#);
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("field `result`"), "{stderr}");
}

/// A `result` that names no file is refused by the writer's staging prefix in its text, and by
/// what a path that ends with `/` names. Rejects a refusal that names the staging names alone,
/// which leaves the caller to guess the prefix.
#[test]
fn request_refuses_a_result_that_names_no_file_by_the_staging_prefix() {
    for result in ["out/", "out/.", ".result-staging-1"] {
        let (_dir, file) = request(r#""result.json""#, &format!("\"{result}\""));
        let output = run(&["request", &file]);
        assert_eq!(output.status.code(), Some(1), "{result}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("field `result`"), "{result}: {stderr}");
        assert!(
            stderr.contains("does not begin with `.result-staging-`"),
            "{stderr}"
        );
        assert!(
            stderr.contains("a path that ends with `/` or `/.` names a directory"),
            "{stderr}"
        );
    }
}

/// An entry at the result's path that is no result of this id stays, and the refusal names
/// the next step with the request file to take it in.
#[test]
fn request_refuses_a_file_that_stands_at_the_result_path() {
    let (dir, file) = request(r#""ada""#, r#""ada""#);
    let standing = dir.write("result.json", "an earlier result\n");
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let told = format!(
        "factory-runtime: {}: a file stands at the result's path, and the runtime replaces no \
         result: move it away, or name another `result` in {file}\n",
        standing.display()
    );
    assert_eq!(stderr, told);
    assert_eq!(
        fs::read_to_string(&standing).expect("read the standing file"),
        "an earlier result\n"
    );
}

/// The refusal reports the update's outcome when the result matches the request's id, and reads
/// a file of exactly 64 KiB. A different id, a symlink to the matching result, or a file one
/// byte over 64 KiB yields the plain refusal. The runs of the id stand beside each entry, as
/// behind an update that ran from this directory: the entry at the result's path is looked at
/// first. Rejects a bound that leaves a file of exactly 64 KiB unread, and a look at the runs
/// ahead of the result, which tells the caller of a completed update that it may be open.
#[test]
fn request_tells_how_the_update_of_its_id_ended_where_its_result_stands() {
    let completed = r#"{"version": 0, "id": "dashboard-update-1", "outcome": "completed",
        "answered_by": "ada", "evidence": "/runs/evidence.md", "live_adoption": "pending"}"#;
    let failed = r#"{"version": 0, "id": "dashboard-update-1", "outcome": "failed",
        "failed_stage": "application", "answered_by": "ada", "live_adoption": "pending"}"#;
    let other = completed.replace("dashboard-update-1", "another-update");
    // Trailing spaces keep the JSON valid and bring the result to 64 KiB and to one byte more.
    let bound = format!("{completed}{}", " ".repeat(64 * 1024 - completed.len()));
    let past = format!("{bound} ");
    assert_eq!((bound.len(), past.len()), (65536, 65537));
    let cases = [
        (completed, false, Some("completed")),
        (failed, false, Some("failed at application")),
        (other.as_str(), false, None),
        (completed, true, None),
        (bound.as_str(), false, Some("completed")),
        (past.as_str(), false, None),
    ];
    for (standing, linked, ended) in cases {
        let (dir, file) = request(r#""ada""#, r#""ada""#);
        fs::create_dir_all(dir.path().join("runs/dashboard-update-1")).expect("lay earlier runs");
        let result = dir.path().join("result.json");
        if linked {
            let kept = dir.write("kept.json", standing);
            std::os::unix::fs::symlink(kept, &result).expect("lay a link");
        } else {
            dir.write("result.json", standing);
        }
        let output = run(&["request", &file]);
        assert_eq!(output.status.code(), Some(1), "{standing}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        let told = match ended {
            Some(ended) => format!(
                "factory-runtime: {}: a file stands at the result's path: the result of \
                 request dashboard-update-1, which {ended}\n",
                result.display()
            ),
            None => format!(
                "factory-runtime: {}: a file stands at the result's path, and the runtime \
                 replaces no result: move it away, or name another `result` in {file}\n",
                result.display()
            ),
        };
        assert_eq!(stderr, told, "linked: {linked}, {} bytes", standing.len());
    }
}

/// The runs of the id beside the result, with no result, read as an update that ran or runs
/// from this directory: the refusal names where an open update's result will stand, as the path
/// its own request named and this file's only where the file started it and has not changed,
/// and tells the caller to take no new `id`, since that update may be open.
#[test]
fn request_refuses_an_id_whose_runs_stand_beside_the_result() {
    let (dir, file) = request(r#""ada""#, r#""ada""#);
    let runs = dir.path().join("runs/dashboard-update-1");
    fs::create_dir_all(&runs).expect("lay earlier runs");
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let told = format!(
        "factory-runtime: {}: the runs of this id stand beside the result: an update of this id \
         ran or runs from this directory, open or ended, and an id serves one update; where it \
         is open, its result will stand at the result's path that its own request named, which \
         is {} where that update was started from this file and the file has not changed \
         since\n",
        runs.display(),
        dir.path().join("result.json").display()
    );
    assert_eq!(stderr, told);
}

#[test]
fn request_refuses_a_runs_directory_that_is_a_link() {
    let (dir, file) = request(r#""ada""#, r#""ada""#);
    fs::create_dir(dir.path().join("elsewhere")).expect("lay another directory");
    std::os::unix::fs::symlink(dir.path().join("elsewhere"), dir.path().join("runs"))
        .expect("lay runs as a link");
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let runs = dir.path().join("runs");
    let named = format!("{}: the runs directory is a link", runs.display());
    assert!(stderr.contains(&named), "{stderr}");
}

/// A `result` spelled `sub/../result.json`, with no directory `sub` beside the request, reads to
/// nothing until a write makes `sub`, and to `result.json` from then: the command refuses it by
/// its field ahead of any connection, where a result stands at `result.json`, and makes no `sub`.
#[test]
fn request_refuses_a_result_through_a_directory_that_does_not_stand_beside_a_result() {
    let (dir, file) = request(r#""result.json""#, r#""sub/../result.json""#);
    let standing = dir.write("result.json", "an earlier result\n");
    let output = run(&["request", &file]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("field `result`"), "{stderr}");
    assert_eq!(output.status.code(), Some(1));
    assert!(!dir.path().join("sub").exists());
    assert_eq!(
        fs::read_to_string(&standing).expect("read the standing file"),
        "an earlier result\n"
    );
}

/// The same `result`, where `runs` beside the request is a link: the command refuses it by its
/// field ahead of any connection.
#[test]
fn request_refuses_a_result_through_a_directory_that_does_not_stand_beside_a_linked_runs() {
    let (dir, file) = request(r#""result.json""#, r#""sub/../result.json""#);
    fs::create_dir(dir.path().join("elsewhere")).expect("lay another directory");
    std::os::unix::fs::symlink(dir.path().join("elsewhere"), dir.path().join("runs"))
        .expect("lay runs as a link");
    let output = run(&["request", &file]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("field `result`"), "{stderr}");
    assert_eq!(output.status.code(), Some(1));
    assert!(!dir.path().join("sub").exists());
}

#[test]
fn a_missing_request_file_is_named_once() {
    let dir = TempDir::new();
    let file = dir.path().join("missing.json");
    let file = file.to_str().expect("a UTF-8 path");
    let output = run(&["request", file]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(stderr.matches(file).count(), 1, "{stderr}");
}

/// Each misuse prints the usage on the standard error and then, last, the one line that names
/// what was wrong, at status 2, with nothing on the standard output; the standard error is the
/// usage whole and that line. Rejects a command that prints the usage alone, one that prints
/// the fault ahead of it, one whose usage lost a sentence, and one that prints a word with a
/// line break as it stands, which splits the last line.
#[test]
fn a_misuse_is_named_on_the_last_line_behind_the_usage() {
    let not_utf8 = OsStr::from_bytes(b"request\xff");
    let unquoted = [
        "worker",
        "--apply",
        "sh",
        "apply.sh",
        "--verify",
        "sh",
        "verify.sh",
    ];
    let cases: [(Vec<&OsStr>, &str); 9] = [
        (vec![], "no command was given"),
        (
            vec![OsStr::new("deliver")],
            "`deliver` is none of the commands worker, request, answer and record",
        ),
        (
            vec![OsStr::new("de\nliver")],
            r"`de\nliver` is none of the commands worker, request, answer and record",
        ),
        (vec![not_utf8], "an argument is not UTF-8 text"),
        (
            unquoted.map(OsStr::new).to_vec(),
            "worker takes --apply <command> --verify <command>, with each command quoted as \
             one argument",
        ),
        (
            vec![OsStr::new("request")],
            "request takes one argument, the request file",
        ),
        (
            ["answer", "--request", "an-id"].map(OsStr::new).to_vec(),
            "answer takes --request <id> --as <name>",
        ),
        (
            ["record", "--out", "r.json"].map(OsStr::new).to_vec(),
            "record takes --request <id> --out <file>",
        ),
        (
            ["--help", "extra"].map(OsStr::new).to_vec(),
            "the call for help takes no argument",
        ),
    ];
    for (args, named) in cases {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        let told = format!("{USAGE}factory-runtime: {named}\n");
        assert_eq!(stderr, told, "{args:?}");
    }
}

/// A call for help is no misuse: the usage goes to the standard output alone, whole, at status
/// 0. Rejects a usage that lost or changed a line of what the commands take, need and print.
#[test]
fn help_prints_the_usage_to_the_standard_output_at_status_0() {
    for word in ["--help", "-h", "help"] {
        let output = run(&[word]);
        assert_eq!(output.status.code(), Some(0), "{word}");
        assert_eq!(String::from_utf8_lossy(&output.stdout), USAGE, "{word}");
        assert!(output.stderr.is_empty(), "{word}");
    }
}

/// The two options of `worker` and of `answer` are taken in either order: each command goes on
/// to the connection, which the unset address ends at status 1. Rejects a command that takes
/// the options in the usage's order alone, which ends at status 2.
#[test]
fn the_options_of_a_command_are_taken_in_either_order() {
    let cases: [&[&str]; 4] = [
        &["worker", "--apply", "true", "--verify", "true"],
        &["worker", "--verify", "true", "--apply", "true"],
        &["answer", "--request", "an-id", "--as", "ada"],
        &["answer", "--as", "ada", "--request", "an-id"],
    ];
    for args in cases {
        let output = run(args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            stderr, "factory-runtime: TEMPORAL_ADDRESS is unset, empty or not Unicode\n",
            "{args:?}"
        );
    }
    // Each option of `worker` binds its own value in either order: the empty command is named
    // by its option ahead of the connection. Rejects an order that swaps the two values.
    let cases: [(&[&str], &str); 4] = [
        (&["worker", "--apply", "", "--verify", "true"], "--apply"),
        (&["worker", "--verify", "true", "--apply", ""], "--apply"),
        (&["worker", "--apply", "true", "--verify", ""], "--verify"),
        (&["worker", "--verify", "", "--apply", "true"], "--verify"),
    ];
    for (args, flag) in cases {
        let output = run(args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        let told = format!("factory-runtime: the command of {flag} holds no word\n");
        assert_eq!(String::from_utf8_lossy(&output.stderr), told, "{args:?}");
    }
}

/// With nothing that listens at the address, the refusal names the innermost cause in plain
/// words and what the commands need. Rejects the library's error printed as it stands, one
/// type inside another.
#[test]
fn no_connection_names_its_cause_and_the_server_the_commands_need() {
    let address = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .expect("a free port")
        .to_string();
    let output = command(&["answer", "--request", "an-id", "--as", "ada"])
        .env("TEMPORAL_ADDRESS", &address)
        .env("TEMPORAL_NAMESPACE", "default")
        .output()
        .expect("run the binary");
    assert_eq!(output.status.code(), Some(1));
    let told = format!(
        "factory-runtime: no connection to the Temporal server at {address}: Connection refused \
         (os error 111); the commands need a server that listens at the address \
         TEMPORAL_ADDRESS names\n"
    );
    assert_eq!(String::from_utf8_lossy(&output.stderr), told);
}

/// A service at the address that answers in another protocol than the server's gets the same
/// line, with its cause in plain words and no type of the library. The cause's words vary with
/// the moment the service closes the connection, so the case holds the line's two ends, a cause
/// between them, and no word of the library's types. Rejects the library's answer printed in
/// its debug form, which names its types inside braces, and a line with nothing as its cause.
#[test]
fn a_service_of_another_protocol_at_the_address_is_named_in_plain_words() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = listener.local_addr().expect("its address").to_string();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let _ = stream.read(&mut [0; 1024]);
            let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\ncontent-length: 0\r\n\r\n");
        }
    });
    let output = command(&["answer", "--request", "an-id", "--as", "ada"])
        .env("TEMPORAL_ADDRESS", &address)
        .env("TEMPORAL_NAMESPACE", "default")
        .output()
        .expect("run the binary");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let start = format!("factory-runtime: no connection to the Temporal server at {address}: ");
    let end = "; the commands need a server that listens at the address TEMPORAL_ADDRESS names\n";
    let cause = stderr
        .strip_prefix(start.as_str())
        .and_then(|rest| rest.strip_suffix(end));
    assert!(cause.is_some_and(|cause| !cause.is_empty()), "{stderr}");
    for word in ["Status", "tonic", "Error", "{", "get_system_info"] {
        assert!(!stderr.contains(word), "{word}: {stderr}");
    }
}

/// A line that cannot be written changes no status: a refusal whose standard error is a full
/// device ends at the refusal's status 1, a misuse whose standard error is one ends at 2, and a
/// call for help whose standard output is one ends at 0. Rejects a command that prints by a
/// macro that panics there, which ends at 101.
#[test]
fn a_line_that_cannot_be_written_leaves_the_status_as_it_is() {
    let full = || {
        fs::File::options()
            .write(true)
            .open("/dev/full")
            .expect("the full device")
    };
    let refused = command(&["request", "/nonexistent/request.json"])
        .stderr(Stdio::from(full()))
        .status()
        .expect("run the binary");
    assert_eq!(refused.code(), Some(1));
    let misused = command(&["deliver"])
        .stderr(Stdio::from(full()))
        .status()
        .expect("run the binary");
    assert_eq!(misused.code(), Some(2));
    let helped = command(&["--help"])
        .stdout(Stdio::from(full()))
        .status()
        .expect("run the binary");
    assert_eq!(helped.code(), Some(0));
}
