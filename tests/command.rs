//! These tests exercise CLI validation before the command connects to Temporal, and a transfer,
//! an allocation's change and its read-out that make no connection.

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

/// Runs the binary with `args` on the server at `address`, in the namespace `default`.
fn run_at(address: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_factory-runtime"))
        .args(args)
        .env("TEMPORAL_ADDRESS", address)
        .env("TEMPORAL_NAMESPACE", "default")
        .output()
        .expect("run the binary")
}

/// A local address where nothing listens.
fn nothing_listens() -> std::net::SocketAddr {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .expect("a free port")
}

/// `transfer` at a local port where nothing listens ends at 3 and says that the transfer has no
/// outcome. Rejects a failed connection reported at 1, which reads as the update's refusal (the
/// inline review's second finding).
#[test]
fn a_transfer_with_no_connection_ends_at_3_with_no_outcome() {
    let args = ["transfer", "--request", "dashboard-update-1", "--to", "kai"];
    let output = run_at(
        &nothing_listens().to_string(),
        &[&args[..], &["--expect", "1"]].concat(),
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("the transfer has no outcome"), "{stderr}");
}

/// A limits' file that the reader refuses, for a bound of 0, ends `allocate` at 1 with the file and
/// the field's name, and a text that is no JSON object with the file and no field named, each
/// ahead of any connection: the server's address is a listener of the test's, which no connection
/// reaches. Rejects an `allocate` that sends the change and leaves the refusal to the record,
/// which ends at 3 or 0.
#[test]
fn allocate_refuses_a_limits_file_by_the_field_name_with_no_connection() {
    let dir = TempDir::new();
    let zero = r#"{"version": 0, "instructions": "leads", "limits": [{"scope": "reports",
        "responsibility": "board", "leads_at_most": 2, "held_at_most": 0, "spare_seconds": 60}]}"#;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    listener
        .set_nonblocking(true)
        .expect("a listener that does not block");
    let address = listener.local_addr().expect("the listener's address");
    let held = Some("field `limits[0].held_at_most`");
    for (text, named) in [(zero, held), ("[1]", None)] {
        let file = dir.write("limits.json", text);
        let args = [
            "allocate",
            "--file",
            file.to_str().expect("a UTF-8 path"),
            "--expect",
            "0",
        ];
        let output = run_at(&address.to_string(), &args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{stderr}");
        assert!(
            stderr.contains(&format!("{}: ", file.display())),
            "{stderr}"
        );
        match named {
            Some(named) => assert!(stderr.contains(named), "{stderr}"),
            None => assert!(!stderr.contains("field `"), "{stderr}"),
        }
        assert!(listener.accept().is_err(), "allocate opened a connection");
    }
}

/// `allocate` at a local port where nothing listens ends at 3 with the line of no outcome, for a
/// change that expects version 0 and one that expects version 1, and `allocation` there ends at 1
/// with the connection's line and nothing written; at an address that is no `host:port`,
/// `allocate` ends at 1 with the address's refusal. Rejects a failed connection read as the
/// allocation's refusal of a change, at 1, also one read as no allocation, which a change that
/// expects 1 would take for version 0, and a malformed address read as no outcome, which the same
/// command again never settles.
#[test]
fn allocate_with_no_connection_ends_at_3_with_no_outcome() {
    let dir = TempDir::new();
    let file = dir.write(
        "limits.json",
        r#"{"version": 0, "instructions": "leads", "limits": []}"#,
    );
    let (file, out) = (
        file.to_str().expect("a UTF-8 path"),
        dir.path().join("out.json"),
    );
    let address = nothing_listens().to_string();
    let line =
        "factory-runtime: no outcome in 15s; the same command again or allocation settles it\n";
    for expect in ["0", "1"] {
        let output = run_at(&address, &["allocate", "--file", file, "--expect", expect]);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!((output.status.code(), stderr.as_ref()), (Some(3), line));
    }
    let output = run_at(
        &address,
        &["allocation", "--out", out.to_str().expect("a UTF-8 path")],
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    let named = format!("factory-runtime: no connection to the Temporal server at {address}: ");
    assert!(stderr.starts_with(&named), "{stderr}");
    assert!(!out.exists());
    let output = run_at("127.0.0.1", &["allocate", "--file", file, "--expect", "1"]);
    let refused = "factory-runtime: TEMPORAL_ADDRESS is not an address of the form host:port\n";
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!((output.status.code(), stderr.as_ref()), (Some(1), refused));
}

/// The usage names the allocation's two commands in their forms. Rejects a usage that leaves
/// either out.
#[test]
fn the_usage_names_the_allocation_s_two_commands() {
    let output = run(&["allocate"]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    for form in [
        "\n  factory-runtime allocate --file <f> --expect <n>\n",
        "\n  factory-runtime allocation --out <file>\n",
    ] {
        assert!(stderr.contains(form), "{stderr}");
    }
}

/// A request whose `id` is the allocation's id in the engine is refused by `id` ahead of any
/// connection, so no update of a request takes that id. Rejects an allocation's id that the rule
/// of an `id` takes.
#[test]
fn a_request_of_the_allocation_s_id_is_refused_by_id() {
    let id = factory_runtime::workflow::ALLOCATION_ID;
    let (_dir, file) = request(r#""dashboard-update-1""#, &format!("{id:?}"));
    let output = run(&["request", &file]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("field `id`"), "{stderr}");
}

/// `answer --request` with the allocation's id ends at 1 in the request reader's words on the rule
/// of an `id`, ahead of any connection. Rejects an `answer` that hands the id to the engine, which
/// writes its signal to the allocation's history and ends at 0, and one that ends above 0 for want
/// of a server alone.
#[test]
fn an_answer_to_the_allocation_s_id_is_refused_by_id() {
    let id = factory_runtime::workflow::ALLOCATION_ID;
    let output = run(&["answer", "--request", id, "--as", "ada"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    let words = r#"field `id`: expected ASCII letters, digits, - and _ alone, found "factory-runtime.allocation""#;
    assert!(stderr.contains(words), "{stderr}");
}
