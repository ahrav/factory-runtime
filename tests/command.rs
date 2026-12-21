//! These tests exercise CLI validation before the command connects to Temporal, and a transfer
//! that makes no connection.

mod common;

use common::{example, TempDir};
use std::fs;
use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_factory-runtime"))
        .args(args)
        .env_remove("TEMPORAL_ADDRESS")
        .env_remove("TEMPORAL_NAMESPACE")
        .output()
        .expect("run the binary")
}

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

#[test]
fn request_refuses_a_file_that_stands_at_the_result_path() {
    let (dir, file) = request(r#""ada""#, r#""ada""#);
    let standing = dir.write("result.json", "an earlier result\n");
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("a file stands at the result's path"),
        "{stderr}"
    );
    assert_eq!(
        fs::read_to_string(&standing).expect("read the standing file"),
        "an earlier result\n"
    );
}

#[test]
fn request_refuses_an_id_whose_runs_stand_beside_the_result() {
    let (dir, file) = request(r#""ada""#, r#""ada""#);
    fs::create_dir_all(dir.path().join("runs/dashboard-update-1")).expect("lay earlier runs");
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("the runs of this id stand beside the result"),
        "{stderr}"
    );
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

/// A request file far above the text's bound, a sparse file of 1 TiB, and a source with no end,
/// `/dev/zero`: the command ends at status 1 with the text's refusal ahead of any connection,
/// which states the file's whole size, and `more` where the source states none. Rejects a read of
/// the whole file ahead of the bound, which takes the file's size in memory or does not end.
#[test]
fn request_refuses_a_file_far_above_the_texts_bound_with_no_read_of_it_whole() {
    let dir = TempDir::new();
    let sparse = dir.path().join("request.json");
    let laid = fs::File::create(&sparse).and_then(|file| file.set_len(1 << 40));
    laid.expect("lay a sparse file");
    let sparse = sparse.to_str().expect("a UTF-8 path");
    for (file, found) in [(sparse, "1099511627776"), ("/dev/zero", "more")] {
        let output = run(&["request", file]);
        assert_eq!(output.status.code(), Some(1), "{file}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        let refusal =
            format!("{file}: field `text`: expected at most 196608 bytes, found {found}\n");
        assert_eq!(stderr, format!("factory-runtime: {refusal}"));
    }
}

/// An unknown word prints the usage at status 2, and the usage names every command the binary
/// takes, once each, in this order: the commands of issue 22, the transfer of issue 28, the export
/// of issue 51 and the reader of issue 40. Rejects a usage that leaves out a command a merge
/// brought.
#[test]
fn an_unknown_subcommand_prints_the_usage_and_ends_at_status_2() {
    let output = run(&["deliver"]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.starts_with("usage:"), "{stderr}");
    let commands: Vec<&str> = stderr
        .lines()
        .filter_map(|line| line.strip_prefix("  factory-runtime "))
        .filter_map(|line| line.split(' ').next())
        .collect();
    let all = [
        "worker", "request", "answer", "transfer", "record", "export", "next",
    ];
    assert_eq!(commands, all, "{stderr}");
    // An export with no `--to` is no command, and the usage names the export.
    let output = run(&["export", "--request", "dashboard-update-1"]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("\n  factory-runtime export --request <id> --to <dir>\n"),
        "{stderr}"
    );
}

/// An export to a directory that stands ends at status 1 with one line on the error stream, with
/// no server named, and leaves the directory as it was. Rejects an export that connects ahead of
/// its first step, which names the missing server instead.
#[test]
fn an_export_to_a_directory_that_stands_is_refused_ahead_of_any_connection() {
    let dir = TempDir::new();
    dir.write("kept.md", "An earlier set.\n");
    let to = dir.path().to_str().expect("a UTF-8 path");
    let output = run(&["export", "--request", "dashboard-update-1", "--to", to]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let line = format!(
        "factory-runtime: {to}: an entry stands there, and the export writes none over it\n"
    );
    assert_eq!(stderr, line);
    let names: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["kept.md"]);
}

/// The worker reads its holders file at its start, ahead of its connection: a file of another
/// version, and a file that is not there, each end it at status 1 with the refusal named, ahead
/// of the missing server variables. Rejects a worker that reads the file at a resolution, or
/// takes no account of it.
#[test]
fn worker_refuses_a_holders_file_it_cannot_read_at_its_start() {
    let dir = TempDir::new();
    let later = dir.write("holders.json", r#"{"version": 1, "holders": []}"#);
    let missing = dir.path().join("missing.json");
    for (file, named) in [(&later, "field `version`"), (&missing, "missing.json")] {
        let file = file.to_str().expect("a UTF-8 path");
        let args = [
            "worker",
            "--apply",
            "sh a",
            "--verify",
            "sh v",
            "--holders",
            file,
        ];
        let output = run(&args);
        assert_eq!(output.status.code(), Some(1), "{file}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(named) && stderr.contains(file), "{stderr}");
        assert!(!stderr.contains("TEMPORAL_"), "{stderr}");
    }
}

/// `transfer` at a local port where nothing listens ends at 3 and says that the transfer has no
/// outcome. Rejects a failed connection reported at 1, which reads as the update's refusal (the
/// inline review's second finding).
#[test]
fn a_transfer_with_no_connection_ends_at_3_with_no_outcome() {
    let address = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .expect("a free port");
    let output = Command::new(env!("CARGO_BIN_EXE_factory-runtime"))
        .args(["transfer", "--request", "dashboard-update-1", "--to", "kai"])
        .args(["--expect", "1"])
        .env("TEMPORAL_ADDRESS", address.to_string())
        .env("TEMPORAL_NAMESPACE", "default")
        .output()
        .expect("run the binary");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("the transfer has no outcome"), "{stderr}");
}
