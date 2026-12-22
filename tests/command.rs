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
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("field `owner`"), "{stderr}");
}

/// A result named as the runtime's directory `runs` reads, and `check_paths` refuses it behind
/// the reader. Rejects a command that leaves `check_paths` out.
#[test]
fn request_refuses_a_result_named_as_a_directory_of_the_runtime() {
    let (_dir, file) = request(r#""result.json""#, r#""runs""#);
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("field `result`"), "{stderr}");
}

#[test]
fn request_refuses_a_file_that_stands_at_the_result_path() {
    let (dir, file) = request(r#""ada""#, r#""ada""#);
    let standing = dir.write("result.json", "an earlier result\n");
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(3));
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
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("the runs of this id stand beside the result"),
        "{stderr}"
    );
}

/// A lookup of `runs/<id>` can return `PermissionDenied` when `runs` lacks search permission.
/// `request` then reports `runs/<id>: Permission denied` on stderr and exits with status 3, ahead
/// of any connection: a server's address that a listener holds takes none. Rejects a refusal that
/// connects to add how the update stands (the check of round 1's repairs).
#[test]
fn request_refuses_an_id_whose_runs_cannot_be_looked_up() {
    use std::os::unix::fs::PermissionsExt;
    let (dir, file) = request(r#""ada""#, r#""ada""#);
    let runs = dir.path().join("runs");
    let id = runs.join("dashboard-update-1");
    fs::create_dir_all(&id).expect("lay earlier runs");
    fs::set_permissions(&runs, fs::Permissions::from_mode(0o600)).expect("close runs");
    let denied = id
        .symlink_metadata()
        .is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied);
    let server = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    server
        .set_nonblocking(true)
        .expect("a listener that does not wait");
    let address = server.local_addr().expect("its address").to_string();
    let outputs = denied.then(|| {
        let unseen = Command::new(env!("CARGO_BIN_EXE_factory-runtime"))
            .args(["request", &file])
            .env("TEMPORAL_ADDRESS", &address)
            .env("TEMPORAL_NAMESPACE", "default")
            .output()
            .expect("run the binary");
        dir.write("result.json", "an earlier result\n");
        (unseen, run(&["request", &file]))
    });
    fs::set_permissions(&runs, fs::Permissions::from_mode(0o700)).expect("open runs");
    let Some((unseen, standing)) = outputs else {
        eprintln!("runs takes a search under mode 600 here: case passed over");
        return;
    };
    assert!(server.accept().is_err(), "request connected to the server");
    assert_eq!(unseen.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&unseen.stderr);
    let named = format!("{}: Permission denied", id.display());
    assert!(stderr.contains(&named), "{stderr}");
    assert!(
        stderr.contains("so this request starts nothing"),
        "{stderr}"
    );
    assert_eq!(standing.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&standing.stderr);
    assert!(
        stderr.contains("a file stands at the result's path"),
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
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let runs = dir.path().join("runs");
    let named = format!("{}: the runs directory is a link", runs.display());
    assert!(stderr.contains(&named), "{stderr}");
}

/// An instruction of the request's id that stands under `assignments/` beside the result, under
/// another name than the request's owner, with no runs, is refused with the file named and
/// nothing started. Rejects a `request` with no look at the instructions, which goes on to its
/// connection, where an earlier update's instruction would have an owner answer for this change.
#[test]
fn request_refuses_an_id_whose_instruction_stands_beside_the_result() {
    let (dir, file) = request(r#""ada""#, r#""ada""#);
    fs::create_dir_all(dir.path().join("assignments/noor")).expect("lay an owner's directory");
    let laid = dir.write("assignments/noor/dashboard-update-1.md", "# Assignment\n");
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let named = format!(
        "{}: an instruction of this id stands beside the result, so this request starts nothing",
        laid.display()
    );
    assert!(stderr.contains(&named), "{stderr}");
}

/// An entry at the hold's path that reads as no hold is named, with what it is not, ahead of any
/// connection: a file of other bytes, and another request's result under `holds/result.json/`,
/// which stays. Rejects advice to remove the entry whatever it is.
#[test]
fn request_names_a_hold_that_reads_as_no_hold() {
    let (dir, file) = request(r#""ada""#, r#""ada""#);
    fs::create_dir(dir.path().join("holds")).expect("lay the holds directory");
    let hold = dir.write("holds/result.json", "no hold");
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let named = format!(
        "{} stands at the hold's path of {path} and reads as no hold: remove it only where you \
         know it as the hold of an update that ended, once no update writes at {path}",
        hold.display(),
        path = dir.path().join("result.json").display()
    );
    assert!(stderr.contains(&named), "{stderr}");
    fs::remove_file(&hold).expect("remove the file");
    fs::create_dir(&hold).expect("lay another request's result directory");
    let result = dir.write("holds/result.json/deep.json", "another request's result\n");
    let under = run(&["request", &file]);
    assert!(String::from_utf8_lossy(&under.stderr).contains(&named));
    assert!(result.is_file(), "the other request's result went");
    assert!(!dir.path().join("assignments").exists());
}

/// The hold of the request's own id on its result's path refuses it as a later `request` of the
/// file, with the hold named and nothing started. Rejects a `request` that reads its own hold as
/// a free path, which would start an update over a hold it reads.
#[test]
fn request_refuses_a_path_its_own_id_holds() {
    let (dir, file) = request(r#""ada""#, r#""ada""#);
    fs::create_dir(dir.path().join("holds")).expect("lay the holds directory");
    let hold = dir.write("holds/result.json", "dashboard-update-1\n");
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let named = format!(
        "{}: the hold of this id stands on the result's path, so this request starts nothing",
        hold.display()
    );
    assert!(stderr.contains(&named), "{stderr}");
}

/// The hold of another request with no word from the server of its update: with no server
/// named, `request` ends at status 3, names the holder, says that the server gave no word, and
/// names no file to remove. With a result standing at the path as well, it names the result,
/// which it looks at ahead of the hold. Rejects a `request` that reads no answer as an update
/// that ended or as an id the server does not know, under which an operator is told to remove
/// the hold of an update that may be open, and one that reads the hold ahead of the result's
/// path.
#[test]
fn request_names_a_holder_of_whose_update_the_server_gave_no_word() {
    let (dir, file) = request(r#""ada""#, r#""ada""#);
    fs::create_dir(dir.path().join("holds")).expect("lay the holds directory");
    dir.write("holds/result.json", "another-update\n");
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let named = format!(
        "request dashboard-update-1: request another-update holds the result's path {}, and the \
         server gave no word of its update, so this request starts nothing",
        dir.path().join("result.json").display()
    );
    assert!(stderr.contains(&named), "{stderr}");
    assert!(!stderr.contains("remove"), "{stderr}");

    dir.write("result.json", "an earlier result\n");
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("a file stands at the result's path"),
        "{stderr}"
    );
    assert!(!stderr.contains("another-update"), "{stderr}");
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
    assert_eq!(output.status.code(), Some(3));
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
    assert_eq!(output.status.code(), Some(3));
    assert!(!dir.path().join("sub").exists());
}

#[test]
fn a_missing_request_file_is_named_once() {
    let dir = TempDir::new();
    let file = dir.path().join("missing.json");
    let file = file.to_str().expect("a UTF-8 path");
    let output = run(&["request", file]);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(stderr.matches(file).count(), 1, "{stderr}");
}

/// A request file far above the text's bound, a sparse file of 1 TiB, and a source with no end,
/// `/dev/zero`: the command ends at status 3 with the text's refusal ahead of any connection,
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
        assert_eq!(output.status.code(), Some(3), "{file}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        let refusal =
            format!("{file}: field `text`: expected at most 196608 bytes, found {found}\n");
        assert_eq!(stderr, format!("factory-runtime: {refusal}"));
    }
}

#[test]
fn an_unknown_subcommand_prints_the_usage_and_ends_at_status_2() {
    let output = run(&["deliver"]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.starts_with("usage:"), "{stderr}");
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
