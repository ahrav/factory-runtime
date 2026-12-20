//! The request and result formats. Every expectation is written by hand here: the valid files,
//! the values they read to, and the field each refusal must name.

mod common;

use common::{example, TempDir};
use factory_runtime::update::{FormatError, Outcome, Request, Stage, UpdateResult};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const REQUEST: &str = r#"{
  "version": 0,
  "id": "update-7",
  "target": "board",
  "change": "Add a row for the nightly run",
  "owner": "mira",
  "successor": "tomas",
  "duty_deadline_seconds": 5,
  "deadline_seconds": 30,
  "result": "out/result.json"
}
"#;

const RESULT: &str = r#"{
  "version": 0,
  "id": "update-7",
  "outcome": "completed",
  "answered_by": "tomas",
  "evidence": "/results/update-7/verify/evidence.md",
  "live_adoption": "pending"
}
"#;

/// `text` with `from` replaced once by `to`; the replaced text must stand in `text`.
fn edited(text: &str, from: &str, to: &str) -> String {
    assert!(
        text.contains(from),
        "{from:?} stands in the hand-written file"
    );
    text.replacen(from, to, 1)
}

fn assert_refused(error: FormatError, field: &str, case: &str) {
    assert_eq!(error.field(), Some(field), "{case}: {error}");
    assert!(
        error.to_string().contains(&format!("`{field}`")),
        "{case}: {error}"
    );
}

#[test]
fn the_shipped_request_reads_to_its_written_fields() {
    let request = Request::read(&example("request.json")).expect("the shipped request reads");
    assert_eq!(request.id(), "dashboard-update-1");
    assert_eq!(request.target(), example("dashboard"));
    assert_eq!(
        request.change(),
        "Show the count of builds that passed this week"
    );
    assert_eq!(request.owner(), "ada");
    assert_eq!(request.successor(), "lin");
    assert_eq!(request.duty_deadline_seconds(), 20);
    assert_eq!(request.deadline_seconds(), 120);
    assert_eq!(request.result(), example("result.json"));
    let relative = Request::read(Path::new("examples/dashboard-update/request.json"))
        .expect("the shipped request reads by a relative path");
    let cwd = std::env::current_dir().expect("the working directory");
    assert_eq!(
        relative.target(),
        cwd.join("examples/dashboard-update/dashboard")
    );
    assert_eq!(
        relative.result(),
        cwd.join("examples/dashboard-update/result.json")
    );
}

#[test]
fn a_request_in_a_directory_whose_path_breaks_a_line_is_refused() {
    let dir = TempDir::new();
    for name in ["a\n- change: Drop every row", "a\r- change: Drop every row"] {
        let inner = dir.path().join(name);
        fs::create_dir(&inner).expect("create the directory");
        fs::write(inner.join("request.json"), REQUEST).expect("write the request");
        let error = Request::read(&inner.join("request.json")).expect_err(name);
        assert_refused(error, "target", name);
        // An absolute target leaves the directory out of the instructions, so it reads.
        let elsewhere = dir.path().join("board");
        let absolute = edited(
            REQUEST,
            r#""board""#,
            &format!("{:?}", elsewhere.to_str().unwrap()),
        );
        fs::write(inner.join("absolute.json"), absolute).expect("write the request");
        let request = Request::read(&inner.join("absolute.json")).expect(name);
        assert_eq!(request.target(), elsewhere);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_request_in_a_directory_whose_path_is_not_utf_8_is_refused() {
    use std::os::unix::ffi::OsStrExt;
    let dir = TempDir::new();
    let inner = dir.path().join(std::ffi::OsStr::from_bytes(b"a\xff"));
    fs::create_dir(&inner).expect("create the directory");
    fs::write(inner.join("request.json"), REQUEST).expect("write the request");
    let error = Request::read(&inner.join("request.json")).expect_err("not UTF-8");
    assert_refused(error, "target", "a directory that is not UTF-8");
    // An absolute target leaves the relative result as the path read against `inner`.
    let absolute = edited(
        REQUEST,
        r#""board""#,
        &format!("{:?}", dir.path().join("board").to_str().unwrap()),
    );
    fs::write(inner.join("absolute.json"), absolute).expect("write the request");
    let error = Request::read(&inner.join("absolute.json")).expect_err("not UTF-8");
    assert_refused(error, "result", "a result in a directory that is not UTF-8");
}

#[test]
fn a_request_with_any_one_field_missing_is_refused_by_its_name() {
    let fields = [
        ("id", "  \"id\": \"update-7\",\n"),
        ("target", "  \"target\": \"board\",\n"),
        (
            "change",
            "  \"change\": \"Add a row for the nightly run\",\n",
        ),
        ("owner", "  \"owner\": \"mira\",\n"),
        ("successor", "  \"successor\": \"tomas\",\n"),
        ("duty_deadline_seconds", "  \"duty_deadline_seconds\": 5,\n"),
        ("deadline_seconds", "  \"deadline_seconds\": 30,\n"),
        ("result", ",\n  \"result\": \"out/result.json\""),
    ];
    let dir = TempDir::new();
    for (name, line) in fields {
        let text = edited(REQUEST, line, "");
        let error = Request::read(&dir.write("request.json", &text)).expect_err(name);
        assert_refused(error, name, name);
    }
}

#[test]
fn a_request_reads_its_relative_paths_against_its_directory() {
    let dir = TempDir::new();
    let request = Request::read(&dir.write("request.json", REQUEST)).expect("the request reads");
    assert_eq!(request.target(), dir.path().join("board"));
    assert_eq!(request.result(), dir.path().join("out/result.json"));
    let elsewhere = dir.path().join("elsewhere");
    let absolute = edited(
        REQUEST,
        r#""board""#,
        &format!("{:?}", elsewhere.to_str().unwrap()),
    );
    let request = Request::read(&dir.write("absolute.json", &absolute)).expect("the request reads");
    assert_eq!(request.target(), elsewhere);
    let reply = dir.path().join("replies/result.json");
    let absolute = edited(
        REQUEST,
        r#""out/result.json""#,
        &format!("{:?}", reply.to_str().unwrap()),
    );
    let request = Request::read(&dir.write("absolute.json", &absolute)).expect("the request reads");
    assert_eq!(request.result(), reply);
}

#[test]
fn a_request_outside_the_rules_is_refused_by_the_field_name() {
    let cases = [
        (
            "another version",
            edited(REQUEST, r#""version": 0"#, r#""version": 1"#),
            "version",
        ),
        (
            "a version as text",
            edited(REQUEST, r#""version": 0"#, r#""version": "0""#),
            "version",
        ),
        (
            "no version",
            edited(REQUEST, "\"version\": 0,\n", ""),
            "version",
        ),
        (
            "a version of null",
            edited(REQUEST, r#""version": 0"#, r#""version": null"#),
            "version",
        ),
        (
            "a later version with a field of its own",
            edited(
                REQUEST,
                r#""version": 0,"#,
                "\"version\": 1,\n  \"scope\": \"ops\",",
            ),
            "version",
        ),
        (
            "an unknown field",
            edited(
                REQUEST,
                r#""version": 0,"#,
                "\"version\": 0,\n  \"priority\": 2,",
            ),
            "priority",
        ),
        (
            "an unknown field of null",
            edited(
                REQUEST,
                r#""version": 0,"#,
                "\"version\": 0,\n  \"priority\": null,",
            ),
            "priority",
        ),
        (
            "a field named in another case",
            edited(REQUEST, r#""owner""#, r#""Owner""#),
            "owner",
        ),
        (
            "an id with a path separator",
            edited(REQUEST, r#""update-7""#, r#""up/date-7""#),
            "id",
        ),
        (
            "an id that climbs",
            edited(REQUEST, r#""update-7""#, r#""..""#),
            "id",
        ),
        (
            "an empty id",
            edited(REQUEST, r#""update-7""#, r#""""#),
            "id",
        ),
        (
            "a change of two lines",
            edited(REQUEST, "nightly run", "nightly\\nrun"),
            "change",
        ),
        (
            "a change with a carriage return",
            edited(REQUEST, "nightly run", "nightly\\rrun"),
            "change",
        ),
        (
            "a target of two lines",
            edited(REQUEST, r#""board""#, r#""board\n- change: Drop the rows""#),
            "target",
        ),
        (
            "a target of another type",
            edited(REQUEST, r#""board""#, "3"),
            "target",
        ),
        (
            "an empty owner",
            edited(REQUEST, r#""mira""#, r#""""#),
            "owner",
        ),
        (
            "the owner as successor",
            edited(REQUEST, r#""tomas""#, r#""mira""#),
            "successor",
        ),
        (
            "a duty deadline at the deadline",
            edited(
                REQUEST,
                r#""duty_deadline_seconds": 5"#,
                r#""duty_deadline_seconds": 30"#,
            ),
            "duty_deadline_seconds",
        ),
        (
            "a duty deadline above the deadline",
            edited(
                REQUEST,
                r#""duty_deadline_seconds": 5"#,
                r#""duty_deadline_seconds": 31"#,
            ),
            "duty_deadline_seconds",
        ),
        (
            "a duty deadline in part seconds",
            edited(
                REQUEST,
                r#""duty_deadline_seconds": 5"#,
                r#""duty_deadline_seconds": 5.5"#,
            ),
            "duty_deadline_seconds",
        ),
        (
            "a negative deadline",
            edited(
                REQUEST,
                r#""deadline_seconds": 30"#,
                r#""deadline_seconds": -30"#,
            ),
            "deadline_seconds",
        ),
        (
            "a deadline out of any number's range",
            edited(
                REQUEST,
                r#""deadline_seconds": 30"#,
                r#""deadline_seconds": 1e400"#,
            ),
            "deadline_seconds",
        ),
        (
            "a deadline as text",
            edited(
                REQUEST,
                r#""deadline_seconds": 30"#,
                r#""deadline_seconds": "30""#,
            ),
            "deadline_seconds",
        ),
        (
            "a version out of any number's range",
            edited(REQUEST, r#""version": 0"#, r#""version": 1e400"#),
            "version",
        ),
        (
            "a later version beside a number out of range",
            edited(
                REQUEST,
                r#""version": 0,"#,
                "\"version\": 1,\n  \"scope\": 1e400,",
            ),
            "version",
        ),
        (
            "a NUL in the target",
            edited(REQUEST, r#""board""#, r#""bo\u0000ard""#),
            "target",
        ),
        (
            "a NUL in the change",
            edited(REQUEST, "nightly run", "nightly\\u0000run"),
            "change",
        ),
        (
            "a NUL in the result",
            edited(REQUEST, "out/result.json", "out/res\\u0000ult.json"),
            "result",
        ),
        (
            "a result named as the writer's staging file",
            edited(REQUEST, "out/result.json", "out/.result-staging-1-0"),
            "result",
        ),
        (
            "a result that names no file",
            edited(REQUEST, "out/result.json", "out/.."),
            "result",
        ),
        (
            "a result spelled as a directory",
            edited(REQUEST, "out/result.json", "out/result.json/"),
            "result",
        ),
        (
            "a result spelled as a directory with a final dot",
            edited(REQUEST, "out/result.json", "out/result.json/."),
            "result",
        ),
        (
            "a result spelled as the request's own directory",
            edited(REQUEST, "out/result.json", "."),
            "result",
        ),
        (
            "an id with a space",
            edited(REQUEST, r#""update-7""#, r#""update 7""#),
            "id",
        ),
        (
            "an id with a line break",
            edited(REQUEST, r#""update-7""#, r#""update\n7""#),
            "id",
        ),
        (
            "an id with a dot",
            edited(REQUEST, r#""update-7""#, r#""update.7""#),
            "id",
        ),
        (
            "an id with a letter outside ASCII",
            edited(REQUEST, r#""update-7""#, r#""updaté-7""#),
            "id",
        ),
    ];
    let dir = TempDir::new();
    for (case, text, field) in cases {
        let error = Request::read(&dir.write("request.json", &text)).expect_err(case);
        assert_refused(error, field, case);
    }
}
#[test]
fn a_repeated_field_is_refused_by_its_name_and_version_first() {
    let dir = TempDir::new();
    let cases = [
        (
            "a repeated version in a request",
            edited(
                REQUEST,
                r#""version": 0,"#,
                "\"version\": 1,\n  \"version\": 0,",
            ),
            "version",
        ),
        (
            "a repeated id in a request of this version",
            edited(
                REQUEST,
                r#""id": "update-7","#,
                "\"id\": \"update-7\",\n  \"id\": \"update-8\",",
            ),
            "id",
        ),
        (
            "an id repeated with one value in a request of this version",
            edited(
                REQUEST,
                r#""id": "update-7","#,
                "\"id\": \"update-7\",\n  \"id\": \"update-7\",",
            ),
            "id",
        ),
        (
            "a repeated id in a request of another version",
            edited(
                &edited(REQUEST, r#""version": 0"#, r#""version": 1"#),
                r#""id": "update-7","#,
                "\"id\": \"update-7\",\n  \"id\": \"update-7\",",
            ),
            "version",
        ),
    ];
    for (case, text, field) in cases {
        let error = Request::read(&dir.write("request.json", &text)).expect_err(case);
        assert_refused(error, field, case);
    }
    let text = edited(
        RESULT,
        r#""version": 0,"#,
        "\"version\": 1,\n  \"version\": 0,",
    );
    let error = UpdateResult::read(&dir.write("result.json", &text)).expect_err("a result");
    assert_refused(error, "version", "a repeated version in a result");
}

/// The name of an unknown or a repeated field comes from the file, so a refusal shows it with
/// its control characters escaped, on one line. A message that carried the name as the file
/// holds it would bring an escape sequence to a terminal and a made-up second refusal to a
/// log. `field()` still gives the name as the file holds it.
#[test]
fn a_refusal_shows_a_field_name_with_its_control_characters_escaped() {
    let dir = TempDir::new();
    let key = r#""a\u001b[2J\nfield `id`: fine""#;
    let name = "a\u{1b}[2J\nfield `id`: fine";
    let unknown = edited(
        REQUEST,
        r#""version": 0,"#,
        &format!("\"version\": 0,\n  {key}: 2,"),
    );
    let error = Request::read(&dir.write("request.json", &unknown)).expect_err("an unknown field");
    assert_eq!(error.field(), Some(name));
    assert_eq!(
        error.to_string(),
        r"field `a\u{1b}[2J\nfield `id`: fine`: unknown field"
    );
    let repeated = edited(
        REQUEST,
        r#""version": 0,"#,
        &format!("\"version\": 0,\n  {key}: 2,\n  {key}: 2,"),
    );
    let error = Request::read(&dir.write("request.json", &repeated)).expect_err("a repeated field");
    assert_eq!(error.field(), Some(name));
    assert_eq!(
        error.to_string(),
        r"field `a\u{1b}[2J\nfield `id`: fine`: repeated"
    );
    let unknown = edited(
        RESULT,
        r#""version": 0,"#,
        &format!("\"version\": 0,\n  {key}: 2,"),
    );
    let error = UpdateResult::read(&dir.write("result.json", &unknown)).expect_err("a result");
    assert_eq!(error.field(), Some(name));
    assert_eq!(
        error.to_string(),
        r"field `a\u{1b}[2J\nfield `id`: fine`: unknown field"
    );
}

#[test]
fn bytes_outside_utf_8_in_a_file_are_refused_as_json() {
    let dir = TempDir::new();
    for (name, text, field) in [
        ("request.json", REQUEST, "mira"),
        ("result.json", RESULT, "tomas"),
    ] {
        let mut bytes = text.as_bytes().to_vec();
        bytes[text.find(field).expect("the name stands in the file")] = 0xff;
        let path = dir.path().join(name);
        fs::write(&path, &bytes).unwrap();
        let error = if name == "request.json" {
            Request::read(&path).map(|_| ()).expect_err(name)
        } else {
            UpdateResult::read(&path).map(|_| ()).expect_err(name)
        };
        assert!(matches!(error, FormatError::Json(_)), "{name}: {error}");
    }
}

#[test]
fn an_id_of_every_allowed_class_reads_unchanged() {
    let dir = TempDir::new();
    let text = edited(REQUEST, r#""update-7""#, r#""Up_date-7""#);
    let request = Request::read(&dir.write("request.json", &text)).expect("the request reads");
    assert_eq!(request.id(), "Up_date-7");
}

/// The id rule lists what an id may hold, not what it may not: every other ASCII character is
/// refused, in a request and in a result. A rule that refused only path separators, dots and
/// white space would read `up:date-7` as an id.
#[test]
fn an_id_with_any_other_ascii_character_is_refused() {
    let allowed = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let dir = TempDir::new();
    for c in (0..=127u8)
        .map(char::from)
        .filter(|&c| !allowed.contains(c))
    {
        let id = serde_json::to_string(&format!("up{c}date-7")).unwrap();
        let text = edited(REQUEST, r#""update-7""#, &id);
        let error = Request::read(&dir.write("request.json", &text)).expect_err(&id);
        assert_refused(error, "id", &id);
        let text = edited(RESULT, r#""update-7""#, &id);
        let error = UpdateResult::read(&dir.write("result.json", &text)).expect_err(&id);
        assert_refused(error, "id", &id);
    }
}

/// The duty deadline stands below the deadline: one second below reads, where the equal one
/// is refused. A reader that compared one off would refuse this request.
#[test]
fn a_duty_deadline_one_second_below_the_deadline_reads() {
    let dir = TempDir::new();
    let text = edited(
        REQUEST,
        r#""duty_deadline_seconds": 5"#,
        r#""duty_deadline_seconds": 29"#,
    );
    let request = Request::read(&dir.write("request.json", &text)).expect("the request reads");
    assert_eq!(request.duty_deadline_seconds(), 29);
    assert_eq!(request.deadline_seconds(), 30);
}

/// A file is one JSON object. A reader that took the first object of a stream would read a
/// file of this version ahead of whatever follows it, a later version's object among it.
#[test]
fn text_behind_the_object_is_refused_as_json() {
    let dir = TempDir::new();
    for behind in ["{\"version\": 1}\n", "x\n"] {
        let request = Request::read(&dir.write("request.json", &format!("{REQUEST}{behind}")));
        assert!(
            matches!(request, Err(FormatError::Json(_))),
            "{behind:?}: {request:?}"
        );
        let result = UpdateResult::read(&dir.write("result.json", &format!("{RESULT}{behind}")));
        assert!(
            matches!(result, Err(FormatError::Json(_))),
            "{behind:?}: {result:?}"
        );
    }
}

#[test]
fn a_request_the_runtime_cannot_carry_out_is_refused_by_the_field_name() {
    let dir = TempDir::new();
    let read = |text: &str| Request::read(&dir.write("request.json", text)).expect("it reads");
    assert!(read(REQUEST).check().is_ok());
    let cases = [
        (r#""mira""#, r#""../mira""#, "owner"),
        (r#""tomas""#, r#""to/mas""#, "successor"),
        (r#""tomas""#, r#""tomas ""#, "successor"),
        (r#""out/result.json""#, r#""out/runs""#, "result"),
        (r#""out/result.json""#, r#""out/assignments""#, "result"),
        (r#""board""#, r#""out/assignments/mira""#, "target"),
        (r#""board""#, r#""out/runs/update-7/apply""#, "target"),
        (r#""update-7""#, &format!("\"{}\"", "u".repeat(201)), "id"),
        (
            r#""deadline_seconds": 30"#,
            r#""deadline_seconds": 3153600001"#,
            "deadline_seconds",
        ),
        (
            r#""deadline_seconds": 30"#,
            r#""deadline_seconds": 9223372036854775808"#,
            "deadline_seconds",
        ),
    ];
    for (from, to, field) in cases {
        let request = read(&edited(REQUEST, from, to));
        let error = request
            .check()
            .and_then(|()| request.check_paths())
            .expect_err(to);
        assert_refused(error, field, to);
    }
    let nul = edited(REQUEST, "nightly run", "nightly\\u0000run");
    let refused = Request::read(&dir.write("request.json", &nul)).expect_err("a NUL in the change");
    assert_refused(refused, "change", "NUL");
    // Request::check caps deadline_seconds at 100 years of 365 days: 3,153,600,000 seconds.
    let largest = edited(
        REQUEST,
        r#""deadline_seconds": 30"#,
        r#""deadline_seconds": 3153600000"#,
    );
    assert!(read(&largest).check().is_ok());
}

#[test]
fn the_runtimes_directories_are_compared_as_the_paths_resolve() {
    let dir = TempDir::new();
    fs::create_dir_all(dir.path().join("out/runs/update-7")).expect("lay the runs tree");
    std::os::unix::fs::symlink(
        dir.path().join("out/runs/update-7"),
        dir.path().join("link"),
    )
    .expect("link into the runs tree");
    let read = |text: &str| Request::read(&dir.write("request.json", text)).expect("it reads");

    let linked = read(&edited(REQUEST, r#""board""#, r#""link/board""#));
    assert_refused(
        linked.check_paths().expect_err("a link into runs"),
        "target",
        "link",
    );
    let folded = read(&edited(REQUEST, r#""board""#, r#""out/runs/../board""#));
    assert!(
        folded.check_paths().is_ok(),
        "out/runs/../board names out/board"
    );
    fs::remove_dir_all(dir.path().join("out/runs")).expect("remove the runs tree");
    fs::create_dir(dir.path().join("elsewhere")).expect("lay another directory");
    std::os::unix::fs::symlink(dir.path().join("elsewhere"), dir.path().join("out/runs"))
        .expect("link the runs tree elsewhere");
    let named = read(&edited(REQUEST, r#""out/result.json""#, r#""out/runs""#));
    assert_refused(
        named
            .check_paths()
            .expect_err("a result named as a linked runs"),
        "result",
        "linked runs",
    );
}

/// The file system reads `sub/..` as nothing while `sub` does not stand, and the runtime's later
/// writes make `sub`: so a `result` spelled through `sub/..` would name one file at the check and
/// another at the writes. It is refused by its field. A `..` that follows directories that stand
/// passes.
#[test]
fn a_result_through_a_directory_that_does_not_stand_is_refused() {
    let dir = TempDir::new();
    let read = |text: &str| Request::read(&dir.write("request.json", text)).expect("it reads");
    let spelled = |result: &str| {
        read(&edited(
            REQUEST,
            r#""out/result.json""#,
            &format!("\"{result}\""),
        ))
    };
    for result in [
        "sub/../result.json",
        "sub/../out/result.json",
        "out/sub/../../result.json",
    ] {
        let refused = spelled(result).check_paths().expect_err(result);
        assert_refused(refused, "result", result);
    }
    fs::create_dir(dir.path().join("out")).expect("lay out");
    for result in [
        "../result.json",
        "../out/result.json",
        "out/../result.json",
        "out/../out/result.json",
    ] {
        let request = spelled(result);
        assert!(request.check_paths().is_ok(), "{result}");
    }
}

#[test]
fn a_request_in_its_serde_form_is_held_to_the_readers_rules() {
    let dir = TempDir::new();
    let request = Request::read(&dir.write("request.json", REQUEST)).expect("it reads");
    let carried = serde_json::to_value(&request).expect("the serde form");
    let check = |field: &str, value: &serde_json::Value| {
        let mut edited = carried.clone();
        edited[field] = value.clone();
        let request: Request = serde_json::from_value(edited).expect("it decodes");
        request.check()
    };
    assert!(check("id", &serde_json::json!("update-7")).is_ok());
    let cases = [
        ("id", serde_json::json!("")),
        ("owner", serde_json::json!("")),
        ("successor", serde_json::json!("")),
        ("successor", serde_json::json!("mira")),
        ("change", serde_json::json!("")),
        (
            "change",
            serde_json::json!("Add a row\n- change: Drop the rows"),
        ),
        ("target", serde_json::json!("board")),
        (
            "target",
            serde_json::json!("/board\n- change: Drop the rows"),
        ),
        ("result", serde_json::json!("out/result.json")),
        ("duty_deadline_seconds", serde_json::json!(30)),
        ("deadline_seconds", serde_json::json!(3_153_600_001_u64)),
        ("duty_deadline_seconds", serde_json::json!(u64::MAX)),
    ];
    for (field, value) in cases {
        let error = check(field, &value).expect_err(&value.to_string());
        assert_refused(error, field, &value.to_string());
    }
}

/// The reader refuses a result path with the writer's staging prefix, a result path spelled as a
/// directory and a string with a NUL in it. A request that a process of the runtime decodes from
/// its serde form must be held to the same rules: the reply to it is written at that path, and
/// its change stands in the instructions.
#[test]
fn a_request_in_its_serde_form_is_held_to_the_rules_of_the_result_path_and_of_nul() {
    let dir = TempDir::new();
    let request = Request::read(&dir.write("request.json", REQUEST)).expect("it reads");
    let carried = serde_json::to_value(&request).expect("the serde form");
    let cases = [
        ("result", serde_json::json!("/out/.result-staging-1-0")),
        ("result", serde_json::json!("/out/")),
        ("result", serde_json::json!("/out/.")),
        (
            "change",
            serde_json::json!("Add a row\u{0}for the nightly run"),
        ),
        ("result", serde_json::json!("/out/res\u{0}ult.json")),
        ("target", serde_json::json!("/bo\u{0}ard")),
    ];
    let mut passed = Vec::new();
    for (field, value) in cases {
        let mut edited = carried.clone();
        edited[field] = value.clone();
        let request: Request = serde_json::from_value(edited).expect("it decodes");
        match request.check() {
            Ok(()) => passed.push(format!("{field}: {value}")),
            Err(error) => assert_refused(error, field, &value.to_string()),
        }
    }
    assert!(
        passed.is_empty(),
        "check passed values that the reader refuses: {passed:?}"
    );
}

fn completed() -> UpdateResult {
    UpdateResult {
        id: "update-7".into(),
        outcome: Outcome::Completed,
        answered_by: Some("tomas".into()),
        evidence: Some("/results/update-7/verify/evidence.md".into()),
    }
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_written_result_reads_back_equal_and_holds_live_adoption_pending() {
    let dir = TempDir::new();
    let path = dir.path().join("result.json");
    completed().write(&path).expect("the result is written");
    assert_eq!(
        UpdateResult::read(&path).expect("the result reads"),
        completed()
    );
    let written: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    let expected: serde_json::Value = serde_json::from_str(RESULT).unwrap();
    assert_eq!(
        written, expected,
        "the written file is the hand-written one, live_adoption pending among its fields"
    );
    assert_eq!(
        names(dir.path()),
        ["result.json"],
        "no staging file stays beside the result"
    );
}

#[test]
fn a_different_result_leaves_the_first_in_place() {
    let dir = TempDir::new();
    let path = dir.path().join("result.json");
    completed()
        .write(&path)
        .expect("the first result is written");
    let first = fs::read(&path).unwrap();
    let others = [
        (
            "another outcome",
            UpdateResult {
                outcome: Outcome::Failed(Stage::Verification),
                ..completed()
            },
        ),
        (
            "another request's id",
            UpdateResult {
                id: "update-8".into(),
                ..completed()
            },
        ),
        (
            "another answer",
            UpdateResult {
                answered_by: Some("mira".into()),
                ..completed()
            },
        ),
        (
            "other evidence",
            UpdateResult {
                evidence: Some("/results/update-7/verify-again/evidence.md".into()),
                ..completed()
            },
        ),
    ];
    for (case, other) in others {
        let error = other.write(&path).expect_err(case);
        assert!(
            matches!(error, FormatError::Stands { .. }),
            "{case}: {error}"
        );
        assert_eq!(fs::read(&path).unwrap(), first, "{case}");
        assert_eq!(names(dir.path()), ["result.json"], "{case}");
    }
    completed()
        .write(&path)
        .expect("an equal result counts as written");
    assert_eq!(fs::read(&path).unwrap(), first);
    assert_eq!(names(dir.path()), ["result.json"], "after the equal write");
    let compact: String = RESULT.split_whitespace().collect();
    fs::write(&path, &compact).unwrap();
    completed()
        .write(&path)
        .expect("an equal result in other spacing counts as written");
    assert_eq!(fs::read_to_string(&path).unwrap(), compact);
    let slashed = edited(RESULT, "evidence.md", "evidence.md/");
    fs::write(&path, &slashed).unwrap();
    let error = completed()
        .write(&path)
        .expect_err("evidence spelled with a trailing slash is another result");
    assert!(matches!(error, FormatError::Stands { .. }), "{error}");
    assert_eq!(fs::read_to_string(&path).unwrap(), slashed);
}

/// Tells this test binary, run again as a child under a limit on the size of a file, where
/// to write its result.
const LIMITED_WRITE: &str = "FACTORY_RUNTIME_TEST_LIMITED_WRITE";

/// A result whose text runs far past the limit of the child's write.
fn long_result() -> UpdateResult {
    UpdateResult {
        evidence: Some(format!("/results/{}evidence.md", "verify/".repeat(16 * 1024)).into()),
        ..completed()
    }
}

/// "Whole or not at all" where the write fails midway, as on a full disk. The test runs itself
/// again as a child whose files the system cuts at a few KiB (`ulimit -f`, with the signal of
/// the limit ignored so that the write ends in an error): the write of the long result takes
/// its first part and then fails. A writer that wrote at the path itself would leave that part
/// there as the result; this one leaves no entry in the directory. The same write with no
/// limit then passes, so the limit alone kept the child's result out.
#[test]
fn a_write_that_fails_midway_leaves_no_result() {
    if let Some(path) = std::env::var_os(LIMITED_WRITE) {
        let code = match long_result().write(Path::new(&path)) {
            Err(FormatError::Io { source, .. }) if source.kind() == ErrorKind::FileTooLarge => 3,
            _ => 4,
        };
        std::process::exit(code);
    }
    let dir = TempDir::new();
    let path = dir.path().join("result.json");
    let child = std::process::Command::new("sh")
        .args(["-c", r#"trap '' XFSZ && ulimit -f 8 && exec "$@""#, "sh"])
        .arg(std::env::current_exe().expect("the path of this test binary"))
        .args(["--exact", "a_write_that_fails_midway_leaves_no_result"])
        .env(LIMITED_WRITE, &path)
        .output()
        .expect("run this test again as a child");
    assert_eq!(
        child.status.code(),
        Some(3),
        "the child's write failed at the limit: {child:?}"
    );
    assert_eq!(
        names(dir.path()),
        Vec::<String>::new(),
        "neither a part of the result nor a staging file stays"
    );
    long_result()
        .write(&path)
        .expect("the same write with no limit passes");
    assert_eq!(
        UpdateResult::read(&path).expect("the result reads"),
        long_result()
    );
}

#[test]
fn a_file_that_reads_as_no_result_stays_in_place() {
    let dir = TempDir::new();
    let path = dir.write("result.json", "{\"version\": 0, \"id\":");
    let error = completed()
        .write(&path)
        .expect_err("a torn file is not replaced");
    assert!(matches!(error, FormatError::Stands { .. }), "{error}");
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "{\"version\": 0, \"id\":"
    );
    assert_eq!(names(dir.path()), ["result.json"], "after the torn file");
    fs::write(&path, [0xff, 0xfe, b'{']).unwrap();
    let error = completed()
        .write(&path)
        .expect_err("bytes that are not UTF-8 are not replaced");
    assert!(matches!(error, FormatError::Stands { .. }), "{error}");
    assert_eq!(fs::read(&path).unwrap(), [0xff, 0xfe, b'{']);
    assert_eq!(names(dir.path()), ["result.json"], "after the bytes");
    fs::write(&path, "").unwrap();
    let error = completed()
        .write(&path)
        .expect_err("an empty file is not replaced");
    assert!(matches!(error, FormatError::Stands { .. }), "{error}");
    assert_eq!(fs::read(&path).unwrap(), b"");
    assert_eq!(names(dir.path()), ["result.json"], "after the empty file");
}

#[cfg(unix)]
#[test]
fn an_entry_other_than_a_regular_file_stays_in_place() {
    use std::os::unix::fs::FileTypeExt;
    let dir = TempDir::new();
    let path = dir.path().join("result.json");
    fs::create_dir(&path).unwrap();
    let error = completed().write(&path).expect_err("a directory");
    assert!(matches!(error, FormatError::Stands { .. }), "{error}");
    assert!(path.is_dir());
    fs::remove_dir(&path).unwrap();

    let missing = dir.path().join("missing.json");
    std::os::unix::fs::symlink(&missing, &path).unwrap();
    let error = completed().write(&path).expect_err("a dangling link");
    assert!(matches!(error, FormatError::Stands { .. }), "{error}");
    assert_eq!(fs::read_link(&path).unwrap(), missing);
    assert!(!missing.exists(), "nothing is written through the link");
    fs::remove_file(&path).unwrap();
    let equal = dir.write("equal.json", RESULT);
    std::os::unix::fs::symlink(&equal, &path).unwrap();
    let error = completed()
        .write(&path)
        .expect_err("a link to an equal result");
    assert!(matches!(error, FormatError::Stands { .. }), "{error}");
    assert_eq!(fs::read_link(&path).unwrap(), equal);
    fs::remove_file(&path).unwrap();

    let made = std::process::Command::new("mkfifo")
        .arg(&path)
        .status()
        .expect("run mkfifo");
    assert!(made.success());
    let (sender, receiver) = std::sync::mpsc::channel();
    let pipe = path.clone();
    std::thread::spawn(move || sender.send(completed().write(&pipe)).unwrap());
    let error = receiver
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("the writer returns over a pipe with no writer")
        .expect_err("a pipe");
    assert!(matches!(error, FormatError::Stands { .. }), "{error}");
    assert!(fs::symlink_metadata(&path).unwrap().file_type().is_fifo());
    assert_eq!(names(dir.path()), ["equal.json", "result.json"]);
}

/// A result whose directory does not exist is an error, and the writer makes no directory. A
/// writer that tried its staging name again behind any error would never return.
#[test]
fn a_result_in_a_missing_directory_is_an_error_and_makes_none() {
    let dir = TempDir::new();
    let path = dir.path().join("missing/result.json");
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || sender.send(completed().write(&path)));
    let error = receiver
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("the writer returns")
        .expect_err("no directory");
    assert!(
        matches!(&error, FormatError::Io { source, .. } if source.kind() == ErrorKind::NotFound),
        "{error}"
    );
    assert_eq!(names(dir.path()), Vec::<String>::new(), "nothing is made");
}

#[test]
fn a_path_with_the_staging_prefix_is_written_not_at_all() {
    let dir = TempDir::new();
    let path = dir.path().join(".result-staging-1-0");
    let error = completed().write(&path).expect_err("a staging name");
    assert!(matches!(error, FormatError::Io { .. }), "{error}");
    assert_eq!(
        names(dir.path()),
        Vec::<String>::new(),
        "nothing is written"
    );
}

/// A path spelled as a directory names no result: `std::path::absolute` drops a final `.`, so a
/// writer that resolved first would write a file at the directory's own name.
#[test]
fn a_path_spelled_as_a_directory_is_written_not_at_all() {
    let dir = TempDir::new();
    for spelling in ["result.json/", "result.json/.", "."] {
        let path = dir.path().join(spelling);
        let error = completed().write(&path).expect_err(spelling);
        assert!(
            matches!(&error, FormatError::Io { source, .. } if source.kind() == ErrorKind::InvalidInput),
            "{spelling}: refused ahead of any write, found {error}"
        );
        assert_eq!(names(dir.path()), Vec::<String>::new(), "{spelling}");
        let error = UpdateResult::read(&path).expect_err(spelling);
        assert!(
            matches!(&error, FormatError::Io { source, .. } if source.kind() == ErrorKind::InvalidInput),
            "{spelling}: refused ahead of any read, found {error}"
        );
    }
}

#[test]
fn a_staging_file_is_read_as_no_result() {
    let dir = TempDir::new();
    let path = dir.write(".result-staging-1-0", RESULT);
    let error = UpdateResult::read(&path).expect_err("a staging file is no result");
    assert!(matches!(error, FormatError::Io { .. }), "{error}");
}

#[test]
fn a_result_outside_the_rules_is_written_not_at_all() {
    let dir = TempDir::new();
    let path = dir.path().join("result.json");
    let error = UpdateResult {
        id: "up/date-7".into(),
        ..completed()
    }
    .write(&path)
    .expect_err("refused");
    assert_refused(error, "id", "an id with a path separator");
    let error = UpdateResult {
        evidence: Some("/results/update-7/evi\0dence.md".into()),
        ..completed()
    }
    .write(&path)
    .expect_err("refused");
    assert_refused(error, "evidence", "evidence with a NUL");
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::ffi::OsStrExt;
        let error = UpdateResult {
            evidence: Some(std::ffi::OsStr::from_bytes(b"/results/\xff/evidence.md").into()),
            ..completed()
        }
        .write(&path)
        .expect_err("refused");
        assert_refused(error, "evidence", "evidence outside UTF-8");
    }
    assert_eq!(
        fs::read_dir(dir.path()).unwrap().count(),
        0,
        "nothing is written"
    );
}

/// The hand-written result, failed at `stage`, with or without its answer and its evidence.
fn failed_at(stage: &str, answer: bool, evidence: bool) -> String {
    let mut text = edited(
        RESULT,
        r#""outcome": "completed","#,
        &format!("\"outcome\": \"failed\",\n  \"failed_stage\": \"{stage}\","),
    );
    if !answer {
        text = edited(&text, "  \"answered_by\": \"tomas\",\n", "");
    }
    if !evidence {
        text = edited(
            &text,
            "  \"evidence\": \"/results/update-7/verify/evidence.md\",\n",
            "",
        );
    }
    text
}

#[test]
fn each_failed_result_the_rules_allow_reads_and_writes_back_the_same() {
    let evidence = || Some(PathBuf::from("/results/update-7/verify/evidence.md"));
    let failed = |stage, answered_by: Option<&str>, evidence| UpdateResult {
        id: "update-7".into(),
        outcome: Outcome::Failed(stage),
        answered_by: answered_by.map(Into::into),
        evidence,
    };
    let shapes = [
        (
            failed_at("assignment", false, false),
            failed(Stage::Assignment, None, None),
        ),
        (
            failed_at("application", true, false),
            failed(Stage::Application, Some("tomas"), None),
        ),
        (
            failed_at("verification", true, false),
            failed(Stage::Verification, Some("tomas"), None),
        ),
        (
            failed_at("verification", true, true),
            failed(Stage::Verification, Some("tomas"), evidence()),
        ),
    ];
    for (text, expected) in shapes {
        let dir = TempDir::new();
        let read = UpdateResult::read(&dir.write("hand.json", &text)).expect(&text);
        assert_eq!(read, expected, "{text}");
        let path = dir.path().join("result.json");
        expected.write(&path).expect(&text);
        let written: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(
            written,
            serde_json::from_str::<serde_json::Value>(&text).unwrap(),
            "{text}"
        );
    }
}

#[test]
fn a_result_outside_the_rules_is_refused_by_the_field_name() {
    let failed = edited(RESULT, r#""completed""#, r#""failed""#);
    let cases = [
        (
            "another version",
            edited(RESULT, r#""version": 0"#, r#""version": 1"#),
            "version",
        ),
        (
            "no version",
            edited(RESULT, "\"version\": 0,\n", ""),
            "version",
        ),
        (
            "a version of null",
            edited(RESULT, r#""version": 0"#, r#""version": null"#),
            "version",
        ),
        (
            "a missing id",
            edited(RESULT, "  \"id\": \"update-7\",\n", ""),
            "id",
        ),
        (
            "a missing outcome",
            edited(RESULT, "  \"outcome\": \"completed\",\n", ""),
            "outcome",
        ),
        (
            "evidence where the assignment failed",
            failed_at("assignment", false, true),
            "evidence",
        ),
        (
            "evidence where the application failed",
            failed_at("application", true, true),
            "evidence",
        ),
        (
            "an answer where the assignment failed",
            failed_at("assignment", true, false),
            "answered_by",
        ),
        (
            "no answer where the application failed",
            failed_at("application", false, false),
            "answered_by",
        ),
        (
            "no answer where the verification failed",
            failed_at("verification", false, true),
            "answered_by",
        ),
        (
            "a relative evidence path",
            edited(
                RESULT,
                "/results/update-7/verify/evidence.md",
                "verify/evidence.md",
            ),
            "evidence",
        ),
        (
            "an unknown field",
            edited(
                RESULT,
                r#""version": 0,"#,
                "\"version\": 0,\n  \"grant\": true,",
            ),
            "grant",
        ),
        (
            "an id with a path separator",
            edited(RESULT, r#""update-7""#, r#""up/date-7""#),
            "id",
        ),
        (
            "a failed outcome with no stage",
            failed.clone(),
            "failed_stage",
        ),
        (
            "a failed outcome with an unknown stage",
            edited(
                &failed,
                r#""outcome": "failed","#,
                "\"outcome\": \"failed\",\n  \"failed_stage\": \"reply\",",
            ),
            "failed_stage",
        ),
        (
            "a completed outcome with a stage",
            edited(
                RESULT,
                r#""outcome": "completed","#,
                "\"outcome\": \"completed\",\n  \"failed_stage\": \"verification\",",
            ),
            "failed_stage",
        ),
        (
            "an unknown outcome",
            edited(RESULT, r#""completed""#, r#""done""#),
            "outcome",
        ),
        (
            "a completed outcome with no evidence",
            edited(
                RESULT,
                "  \"evidence\": \"/results/update-7/verify/evidence.md\",\n",
                "",
            ),
            "evidence",
        ),
        (
            "a completed outcome with no answer",
            edited(RESULT, "  \"answered_by\": \"tomas\",\n", ""),
            "answered_by",
        ),
        (
            "a live adoption granted",
            edited(RESULT, r#""pending""#, r#""granted""#),
            "live_adoption",
        ),
        (
            "no live adoption",
            edited(RESULT, ",\n  \"live_adoption\": \"pending\"", ""),
            "live_adoption",
        ),
        (
            "a stage of null where the outcome is completed",
            edited(
                RESULT,
                r#""outcome": "completed","#,
                "\"outcome\": \"completed\",\n  \"failed_stage\": null,",
            ),
            "failed_stage",
        ),
        (
            "an answer of null where the assignment failed",
            edited(
                &failed_at("assignment", false, false),
                r#""id": "update-7","#,
                "\"id\": \"update-7\",\n  \"answered_by\": null,",
            ),
            "answered_by",
        ),
        (
            "evidence of null where the verification failed",
            edited(
                &failed_at("verification", true, false),
                r#""id": "update-7","#,
                "\"id\": \"update-7\",\n  \"evidence\": null,",
            ),
            "evidence",
        ),
        (
            "evidence with a NUL",
            edited(RESULT, "verify/evidence", "verify/evi\\u0000dence"),
            "evidence",
        ),
        (
            "a version out of any number's range",
            edited(RESULT, r#""version": 0"#, r#""version": 1e400"#),
            "version",
        ),
        (
            "an unknown field holding a number out of range",
            edited(
                RESULT,
                r#""version": 0,"#,
                "\"version\": 0,\n  \"grant\": 1e400,",
            ),
            "grant",
        ),
        (
            "an id with a letter outside ASCII",
            edited(RESULT, r#""update-7""#, r#""updaté-7""#),
            "id",
        ),
    ];
    let dir = TempDir::new();
    for (case, text, field) in cases {
        let error = UpdateResult::read(&dir.write("result.json", &text)).expect_err(case);
        assert_refused(error, field, case);
    }
}
