//! The request and result formats. Every expectation is written by hand here: the valid files,
//! the values they read to, and the field each refusal must name.

mod common;

use common::{example, TempDir};
use factory_runtime::update::{FormatError, Outcome, Request, Stage, UpdateResult};
use std::fs;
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
    ];
    let dir = TempDir::new();
    for (case, text, field) in cases {
        let error = Request::read(&dir.write("request.json", &text)).expect_err(case);
        assert_refused(error, field, case);
    }
}
#[test]
fn a_repeated_version_is_refused_and_not_read_as_the_later_one() {
    let text = edited(
        REQUEST,
        r#""version": 0,"#,
        "\"version\": 1,\n  \"version\": 0,",
    );
    let dir = TempDir::new();
    let error = Request::read(&dir.write("request.json", &text)).expect_err("a repeated field");
    assert!(
        error.to_string().contains("duplicate field `version`"),
        "{error}"
    );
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
        (r#""out/result.json""#, r#""out/""#, "result"),
        (r#""out/result.json""#, r#""out/.""#, "result"),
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

fn completed() -> UpdateResult {
    UpdateResult {
        id: "update-7".into(),
        outcome: Outcome::Completed,
        answered_by: Some("tomas".into()),
        evidence: Some("/results/update-7/verify/evidence.md".into()),
    }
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
    assert_eq!(written, expected);
    assert_eq!(written["live_adoption"], "pending");
    let names: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(
        names,
        ["result.json"],
        "no temporary file stays beside the result"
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
    let other = UpdateResult {
        outcome: Outcome::Failed(Stage::Verification),
        ..completed()
    };
    let error = other
        .write(&path)
        .expect_err("a different result is refused");
    assert!(matches!(error, FormatError::Stands { .. }), "{error}");
    assert_eq!(fs::read(&path).unwrap(), first);
    completed()
        .write(&path)
        .expect("an equal result counts as written");
    assert_eq!(fs::read(&path).unwrap(), first);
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
    fs::write(&path, [0xff, 0xfe, b'{']).unwrap();
    let error = completed()
        .write(&path)
        .expect_err("bytes that are not UTF-8 are not replaced");
    assert!(matches!(error, FormatError::Stands { .. }), "{error}");
    assert_eq!(fs::read(&path).unwrap(), [0xff, 0xfe, b'{']);
}

#[test]
fn a_stale_temporary_file_beside_the_path_is_passed_over() {
    // The planted names copy the writer's scheme for its temporary files; the test reaches the
    // clash only while that scheme stands.
    let dir = TempDir::new();
    let pid = std::process::id();
    for n in 0..100 {
        dir.write(
            &format!(".result.json.{pid}-{n}.tmp"),
            "left by a crashed writer",
        );
    }
    let path = dir.path().join("result.json");
    completed().write(&path).expect("the result is written");
    assert_eq!(
        UpdateResult::read(&path).expect("the result reads"),
        completed()
    );
    assert_eq!(
        fs::read_dir(dir.path()).unwrap().count(),
        101,
        "the stale files stay"
    );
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
    ];
    let dir = TempDir::new();
    for (case, text, field) in cases {
        let error = UpdateResult::read(&dir.write("result.json", &text)).expect_err(case);
        assert_refused(error, field, case);
    }
}
