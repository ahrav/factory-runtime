//! The request and result formats. Every expectation is written by hand here: the valid files,
//! the values they read to, and the field each refusal must name.

mod common;

use common::{example, TempDir};
use factory_runtime::allocation::{Limit, Limits};
use factory_runtime::update::{
    Effect, FormatError, Holders, Holding, Outcome, Request, RequestFile, Stage, UpdateResult,
};
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const REQUEST: &str = r#"{
  "version": 0,
  "id": "update-7",
  "scope": "reports",
  "responsibility": "nightly-board",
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
    assert_eq!(request.scope(), "dashboards");
    assert_eq!(request.responsibility(), "build-report");
    let pair = request.pair().expect("the shipped request names its pair");
    assert_eq!(
        (pair.owner.as_str(), pair.successor.as_str()),
        ("ada", "lin")
    );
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
        fs::write(inner.join("absolute.json"), &absolute).expect("write the request");
        let error = Request::read(&inner.join("absolute.json")).expect_err(name);
        assert_refused(error, "result", name);
        // With an absolute result as well, the directory stays out of the instructions.
        let out = dir.path().join("result.json");
        let both = edited(
            &absolute,
            r#""out/result.json""#,
            &format!("{:?}", out.to_str().unwrap()),
        );
        fs::write(inner.join("both.json"), both).expect("write the request");
        let request = Request::read(&inner.join("both.json")).expect(name);
        assert_eq!(request.target(), elsewhere);
    }
}

/// Group 1: the carried form holds the file's path as text, so a request file whose absolute
/// path is not UTF-8 is refused ahead of the reader, with that path named. A reader that took the
/// path lossily would carry a path that names another file.
#[cfg(target_os = "linux")]
#[test]
fn a_request_in_a_directory_whose_path_is_not_utf_8_is_refused_with_its_path_named() {
    use std::os::unix::ffi::OsStrExt;
    let dir = TempDir::new();
    let inner = dir.path().join(std::ffi::OsStr::from_bytes(b"a\xff"));
    fs::create_dir(&inner).expect("create the directory");
    let path = inner.join("request.json");
    fs::write(&path, REQUEST).expect("write the request");
    let error = Request::read(&path).expect_err("not UTF-8");
    assert!(
        matches!(&error, FormatError::Io { path: named, source }
            if *named == path && source.kind() == ErrorKind::InvalidData),
        "{error:?}"
    );
    // Not a lookup that failed at a lossy path, which would name no such cause.
    let said = error.to_string();
    assert!(said.contains(&path.display().to_string()), "{said}");
    assert!(said.ends_with(": the path is not UTF-8 text"), "{said}");
}

/// A request's path that, as spelled, ends with `/` or `/.` names a directory: beside a valid
/// file at `request.json`, each spelling is refused with the path named as spelled, ahead of
/// any read, where the spelling is absolute and, in a child run of this test whose working
/// directory holds the file, where it is relative; the file's own name reads in both, also
/// behind a `./`. Rejects a reader that makes the path absolute first, which drops a final `.`
/// and reads the file, and a refusal that names a relative spelling by another path, such as
/// the one made absolute (issue #17, round 2's C33).
#[test]
fn a_request_path_spelled_as_a_directory_is_refused_as_spelled() {
    const CHILD: &str = "FACTORY_RUNTIME_TEST_SPELLED_REQUEST";
    let spelled = |beside: &str| {
        for name in ["request.json", "./request.json"] {
            Request::read(Path::new(&format!("{beside}{name}"))).expect(name);
        }
        for spelling in ["request.json/", "request.json/.", "request.json/./."] {
            let path = PathBuf::from(format!("{beside}{spelling}"));
            let error = Request::read(&path).expect_err(spelling);
            assert!(
                matches!(&error, FormatError::Io { path: named, source }
                    if named.as_os_str() == path.as_os_str()
                        && source.kind() == ErrorKind::InvalidInput),
                "{spelling}: {error:?}"
            );
            let shown = error.to_string();
            assert!(
                shown.starts_with(&format!("{}:", path.display())),
                "{shown}"
            );
        }
    };
    if std::env::var_os(CHILD).is_some() {
        return spelled("");
    }
    let dir = TempDir::new();
    dir.write("request.json", REQUEST);
    spelled(&format!("{}/", dir.path().display()));
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "a_request_path_spelled_as_a_directory_is_refused_as_spelled",
        ])
        .current_dir(dir.path())
        .env(CHILD, "1")
        .output()
        .expect("run this test again as a child");
    assert!(child.status.success(), "the relative spellings: {child:?}");
    let ran = String::from_utf8_lossy(&child.stdout).contains("1 passed");
    assert!(ran, "the child ran this one test: {child:?}");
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
    // The runtime's own directories stand beside the result, which here is not beside the
    // request file. Rejects a directory of instructions taken beside the request file.
    assert_eq!(request.assignments(), dir.path().join("out/assignments"));
    let instruction = dir.path().join("out/assignments/mira/update-7.md");
    assert_eq!(request.instruction("mira"), instruction);
    assert_eq!(request.runs(), dir.path().join("out/runs/update-7"));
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
                "\"version\": 1,\n  \"region\": \"ops\",",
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
            "an empty change",
            edited(REQUEST, "Add a row for the nightly run", ""),
            "change",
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
                "\"version\": 1,\n  \"region\": 1e400,",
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
            "a result named as the writer's staging file in another letter case",
            edited(REQUEST, "out/result.json", "out/.Result-STAGING-1-0"),
            "result",
        ),
        (
            "a result named as the writer's staging prefix with nothing behind it",
            edited(REQUEST, "out/result.json", "out/.RESULT-staging-"),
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
    // The refusal of a staging name states the prefix, and that it holds in any letter case.
    let staging = "does not begin with `.result-staging-` in any letter case";
    for (case, text, field) in cases {
        let error = Request::read(&dir.write("request.json", &text)).expect_err(case);
        let told = !case.contains("staging") || error.to_string().contains(staging);
        assert!(told, "{case}: {error}");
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
        (
            "a repeated version behind a repeated id",
            edited(
                &edited(
                    REQUEST,
                    r#""id": "update-7","#,
                    "\"id\": \"update-7\",\n  \"id\": \"update-7\",",
                ),
                r#""scope": "reports","#,
                "\"scope\": \"reports\",\n  \"version\": 0,",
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

/// A refusal shows a refused value by its first 64 characters, its control characters escaped:
/// a long value that holds line feeds and a control character, whether a string the reader
/// decoded or a value's raw text over several lines, gives a refusal of one line under 200
/// bytes, at each place where a reader of the request, the result, the holders file or the
/// limits' file shows a value: a version, a string, a count of seconds, an id, a result's
/// outcome, stage, effect and adoption, a list of entries and a limit's count. Rejects a refusal
/// that prints the value's raw text, which breaks the line, and one that prints it whole, at any
/// one of those places (issue #17, the second read by a reviewer of another model family).
#[test]
fn a_refused_values_text_is_shown_on_one_line_by_its_first_64_characters() {
    let dir = TempDir::new();
    let id = format!("\"up\\ndate\\u0007-7\\n{}\"", "line\\n".repeat(200));
    let raw = format!("[\n{}  1\n  ]", "  1,\n\t".repeat(200));
    let failed = failed_at("application", true, Some("absent"), true);
    let holders = format!("{{\n  \"version\": 0,\n  \"holders\": {{\n    \"a\": {raw}\n  }}\n}}\n");
    let limits_file = fixtures("limits", "accepted").join("two-keys.json");
    let limits_text = fs::read_to_string(limits_file).expect("the fixture of two keys");
    let cases = [
        ("request.json", edited(REQUEST, r#""update-7""#, &id), "id"),
        (
            "request.json",
            edited(REQUEST, "30", &raw),
            "deadline_seconds",
        ),
        ("request.json", edited(REQUEST, r#""mira""#, &raw), "owner"),
        (
            "request.json",
            edited(REQUEST, r#""version": 0"#, &format!("\"version\": {raw}")),
            "version",
        ),
        (
            "result.json",
            edited(RESULT, r#""completed""#, &id),
            "outcome",
        ),
        (
            "result.json",
            edited(RESULT, r#""pending""#, &id),
            "live_adoption",
        ),
        (
            "result.json",
            edited(&failed, r#""application""#, &id),
            "failed_stage",
        ),
        ("result.json", edited(&failed, r#""absent""#, &id), "effect"),
        ("holders.json", holders, "holders"),
        (
            "limits.json",
            edited(
                &limits_text,
                "\"leads_at_most\": 3",
                &format!("\"leads_at_most\": {raw}"),
            ),
            "limits[0].leads_at_most",
        ),
    ];
    for (name, text, field) in cases {
        let path = dir.write(name, &text);
        let error = match name {
            "request.json" => Request::read(&path).map(drop),
            "result.json" => UpdateResult::read(&path).map(drop),
            "holders.json" => Holders::read(&path).map(drop),
            _ => limits(&path).map(drop),
        }
        .expect_err(field);
        assert_eq!(error.field(), Some(field), "{error}");
        let shown = error.to_string();
        assert!(
            !shown.contains(['\n', '\r', '\t', '\u{7}']),
            "{field}: {shown}"
        );
        assert!(shown.len() < 200, "{field}: {} bytes: {shown}", shown.len());
    }
}

/// The text a refusal shows of a refused value, worked by hand from the ticket's rule (issue
/// #149): its first 64 characters, counted as characters and not as bytes, escaped as a field's
/// name is, which writes a line feed as `\n` and leaves a letter outside ASCII as it is, with
/// `...` behind them where the value runs on. A value of 64 characters is shown whole, with no
/// `...`. Rejects a cut at 65 characters, a cut at 64 bytes, a cut value with no mark behind it,
/// and an escape that writes a letter outside ASCII as its code, which a field's name is not.
#[test]
fn a_refused_value_is_shown_by_its_first_64_characters_with_a_mark_where_it_runs_on() {
    let dir = TempDir::new();
    let refusal = |id: &str| {
        let value = serde_json::to_string(id).expect("a string");
        let text = edited(REQUEST, r#""update-7""#, &value);
        let error = Request::read(&dir.write("request.json", &text)).expect_err(id);
        error.to_string()
    };
    let rule = "field `id`: expected ASCII letters, digits, - and _ alone, found";
    // 68 characters: `é`, a line feed, 62 of `a`, and `tail`; the first 64 end with the last `a`.
    let long = format!("é\n{}tail", "a".repeat(62));
    let shown = format!("{rule} \"é\\n{}...\"", "a".repeat(62));
    assert_eq!(refusal(&long), shown);
    // 64 characters, 65 bytes.
    let whole = format!("é{}", "a".repeat(63));
    assert_eq!(refusal(&whole), format!("{rule} \"{whole}\""));
}

/// A refused value that is shown as the file's JSON text stands as the file spells it: a string
/// with its own two quotes, an empty one too, and an escape that the file wrote with its one
/// backslash. Rejects a text escaped again, as `\"30\"` and `a\\u0007b`, which the file does not
/// hold (issue #149, the review of its pull request).
#[test]
fn a_refused_values_json_text_is_shown_as_the_file_spells_it() {
    let dir = TempDir::new();
    let seconds = "field `deadline_seconds`: expected whole seconds, found";
    let string = "field `change`: expected a non-empty string free of NUL, found";
    let cases = [
        ("30", r#""30""#, format!(r#"{seconds} "30""#)),
        (
            r#""Add a row for the nightly run""#,
            r#""""#,
            format!(r#"{string} """#),
        ),
        ("30", r#""a\u0007b""#, format!(r#"{seconds} "a\u0007b""#)),
    ];
    for (held, value, refusal) in cases {
        let text = edited(REQUEST, held, value);
        let error = Request::read(&dir.write("request.json", &text)).expect_err(value);
        assert_eq!(error.to_string(), refusal);
    }
}

/// A field under the JSON library's reserved key for a raw value is a field like any other, also
/// as the object's first field: the request and the result refuse it as unknown, by its name.
/// Rejects a reader that reads the file as one value tree of the library, which takes an object
/// whose first key is that one for a raw value and refuses the file as no JSON object (issue #17,
/// round 2's C16).
#[test]
fn a_field_under_the_json_librarys_reserved_key_is_refused_as_unknown() {
    let dir = TempDir::new();
    let key = "$serde_json::private::RawValue";
    let field = format!("{{\n  \"{key}\": 1,\n  \"version\": 0,");
    let request = edited(REQUEST, "{\n  \"version\": 0,", &field);
    let error = Request::read(&dir.write("request.json", &request)).expect_err("the request");
    assert_eq!(error.to_string(), format!("field `{key}`: unknown field"));
    let result = edited(RESULT, "{\n  \"version\": 0,", &field);
    let error = UpdateResult::read(&dir.write("result.json", &result)).expect_err("the result");
    assert_eq!(error.to_string(), format!("field `{key}`: unknown field"));
}

/// A value nested 50,000 lists deep is refused by its field, as a value of another type, and
/// the reader keeps its stack. Rejects a reader that builds the value's tree under the JSON
/// library's nesting limit, which refuses the file as no JSON object with no field named (issue
/// #17, round 2's C19).
#[test]
fn a_value_nested_50000_deep_is_refused_by_its_field() {
    let dir = TempDir::new();
    let deep = format!("{}1{}", "[".repeat(50_000), "]".repeat(50_000));
    let text = edited(REQUEST, "30", &deep);
    let error = Request::read(&dir.write("request.json", &text)).expect_err("a deep value");
    assert_refused(error, "deadline_seconds", "a value nested 50,000 deep");
}

/// A request file is read as UTF-8 text ahead of the reader, so its bytes outside UTF-8 are a
/// failed read that names the file; a result file's are refused as JSON.
#[test]
fn bytes_outside_utf_8_in_a_file_are_refused() {
    let dir = TempDir::new();
    for (name, text, field) in [
        ("request.json", REQUEST, "mira"),
        ("result.json", RESULT, "tomas"),
    ] {
        let mut bytes = text.as_bytes().to_vec();
        bytes[text.find(field).expect("the name stands in the file")] = 0xff;
        let path = dir.path().join(name);
        fs::write(&path, &bytes).unwrap();
        if name == "request.json" {
            let error = Request::read(&path).expect_err(name);
            assert!(
                matches!(&error, FormatError::Io { path: at, source }
                    if *at == path && source.kind() == ErrorKind::InvalidData),
                "{name}: {error:?}"
            );
        } else {
            let error = UpdateResult::read(&path).map(|_| ()).expect_err(name);
            assert!(matches!(error, FormatError::Json(_)), "{name}: {error}");
        }
    }
}

#[test]
fn an_id_of_every_allowed_class_reads_unchanged() {
    let dir = TempDir::new();
    let text = edited(REQUEST, r#""update-7""#, r#""Up_date-7""#);
    let request = Request::read(&dir.write("request.json", &text)).expect("the request reads");
    assert_eq!(request.id(), "Up_date-7");
}

/// The wide end of the rules, by the contract's part 2: an id that starts with a digit, and a
/// change and a target in text outside ASCII, read unchanged, in a request and, for the id, in
/// a result. Rejects an id rule that asks for a letter first, and a reader that folds or drops
/// text outside ASCII (issue #17, the first read by a reviewer of another model family).
#[test]
fn an_id_that_starts_with_a_digit_and_text_outside_ascii_read_unchanged() {
    let dir = TempDir::new();
    let (change, target) = ("Zeile für den nächtlichen Lauf — ✓ 夜間", "tableau-été");
    let text = edited(REQUEST, r#""update-7""#, r#""7-update""#);
    let text = edited(&text, "Add a row for the nightly run", change);
    let text = edited(&text, r#""board""#, &format!("{target:?}"));
    let path = dir.write("request.json", &text);
    let request = Request::read(&path).expect("the request reads");
    assert_eq!(request.id(), "7-update");
    assert_eq!(request.change(), change);
    assert_eq!(request.target(), dir.path().join(target));
    let text = edited(RESULT, r#""update-7""#, r#""7-update""#);
    let result = UpdateResult::read(&dir.write("result.json", &text)).expect("it reads");
    assert_eq!(result.id, "7-update");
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

/// Group 3: each refusal that the second door alone held at the start stands in the reader,
/// through `Request::read`, by the field's name: the owner and the successor as ids, the id, the
/// owner, the successor and the result's file name at most 200 bytes, the bound of a transfer's
/// name (panel finding C22), and `deadline_seconds` at most 100 years. The value at each bound
/// reads. Rejects a door removed with a refusal lost, and an owner or a successor of any length,
/// which names a directory the file system refuses (issue 36's row C37).
#[test]
fn the_second_doors_refusals_stand_in_the_reader() {
    let dir = TempDir::new();
    let read = |text: &str| Request::read(&dir.write("request.json", text));
    let id = |bytes| format!("\"{}\"", "u".repeat(bytes));
    let result = |bytes| format!("\"out/{}\"", "u".repeat(bytes));
    let (long_id, long_result) = (id(201), result(201));
    // 101 characters of 2 bytes each: a rule that counted characters would read it.
    let wide_result = format!("\"out/{}\"", "é".repeat(101));
    let cases = [
        (r#""mira""#, r#""../mira""#, "owner"),
        (r#""mira""#, r#""..""#, "owner"),
        (r#""mira""#, r#""mira ""#, "owner"),
        (r#""tomas""#, r#""to/mas""#, "successor"),
        (r#""tomas""#, r#""tomas ""#, "successor"),
        (r#""update-7""#, &long_id, "id"),
        (r#""mira""#, &long_id, "owner"),
        (r#""tomas""#, &long_id, "successor"),
        (r#""out/result.json""#, &long_result, "result"),
        (r#""out/result.json""#, &wide_result, "result"),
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
        let error = read(&edited(REQUEST, from, to)).expect_err(to);
        assert_refused(error, field, to);
    }
    // The bounds: 200 bytes, and 100 years of 365 days, 3,153,600,000 seconds.
    read(&edited(REQUEST, r#""update-7""#, &id(200))).expect("an id of 200 bytes");
    read(&edited(REQUEST, r#""mira""#, &id(200))).expect("an owner of 200 bytes");
    read(&edited(REQUEST, r#""tomas""#, &id(200))).expect("a successor of 200 bytes");
    read(&edited(REQUEST, r#""out/result.json""#, &result(200))).expect("a name of 200 bytes");
    let largest = r#""deadline_seconds": 3153600000"#;
    read(&edited(REQUEST, r#""deadline_seconds": 30"#, largest)).expect("100 years");
}

/// `Request::check_paths` holds a read request's paths to the runtime's three directories beside
/// the result, a rule outside the reader.
#[test]
fn a_request_that_meets_the_runtimes_directories_is_refused_by_check_paths() {
    let dir = TempDir::new();
    let read = |text: &str| Request::read(&dir.write("request.json", text)).expect("it reads");
    assert!(read(REQUEST).check_paths().is_ok());
    let cases = [
        (r#""out/result.json""#, r#""out/runs""#, "result"),
        (r#""out/result.json""#, r#""out/assignments""#, "result"),
        (r#""out/result.json""#, r#""out/holds""#, "result"),
        (
            r#""out/result.json""#,
            r#""out/holds/result.json""#,
            "result",
        ),
        (r#""board""#, r#""out/assignments/mira""#, "target"),
        (r#""board""#, r#""out/runs/update-7/apply""#, "target"),
        (r#""board""#, r#""out/holds/board""#, "target"),
    ];
    for (from, to, field) in cases {
        let error = read(&edited(REQUEST, from, to))
            .check_paths()
            .expect_err(to);
        assert_refused(error, field, to);
    }
}

/// The names of the runtime's three directories are the runtime's in any ASCII letter case, since a
/// directory that folds case gives one entry for each spelling: a `result` so named, a `target`
/// at or below one so named, and a `result` in a directory so named as `holds` are each refused
/// by the field, in words that say so. A name that only begins as one of the three stays the
/// caller's. Rejects a comparison byte by byte on either side or for one of the names, and one of
/// the names' beginnings alone (pull request 163, round 1's C27).
#[test]
fn the_runtimes_directories_are_told_in_any_letter_case() {
    let dir = TempDir::new();
    let check = |from: &str, to: &str| {
        let text = edited(REQUEST, from, &format!(r#""{to}""#));
        let read = Request::read(&dir.write("request.json", &text)).expect("it reads");
        read.check_paths()
    };
    let (result, target) = (r#""out/result.json""#, r#""board""#);
    let cases = [
        (result, "out/Assignments", "result"),
        (result, "out/RUNS", "result"),
        (result, "out/holdS", "result"),
        (result, "out/Holds/result.json", "result"),
        (target, "out/assignmentS/mira", "target"),
        (target, "out/Runs", "target"),
        (target, "out/HOLDS/board", "target"),
    ];
    for (from, to, field) in cases {
        let error = check(from, to).expect_err(to);
        let told = error.to_string().contains("in any letter case");
        assert!(told, "{to}: {error}");
        assert_refused(error, field, to);
    }
    for (from, to) in [(result, "out/Runs-notes"), (target, "out/HOLDS-of/board")] {
        assert!(check(from, to).is_ok(), "{to}");
    }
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
    // `again` names `out`, and is followed behind a `..` through a name that does not stand as well.
    std::os::unix::fs::symlink("out", dir.path().join("again")).expect("link out");
    let again = |to: &str| {
        read(&edited(
            REQUEST,
            r#""board""#,
            &format!("\"gone/../again/{to}\""),
        ))
    };
    let inside = again("runs/x")
        .check_paths()
        .expect_err("runs through again");
    // The line names the tree as the result's directory spells it, `out/runs`, and not as the
    // target does, `again/runs`.
    let above = dir.path().canonicalize().expect("resolve the directory");
    let line = format!(
        "field `target`: expected a path outside {} in any letter case",
        above.join("out/runs").display()
    );
    assert_eq!(inside.to_string(), line);
    assert_refused(inside, "target", "again/runs");
    assert!(
        again("board").check_paths().is_ok(),
        "out/board through again"
    );
    let out = dir.path().join("gone/../again/runs/record.json");
    assert!(again("board").in_trees(&out).expect("told"), "an output");
    // `self` and `runs/back` name `out` from inside it, so `again/self/runs/back/x` is `out/x`,
    // which lies in no tree. Rejects a judgment by the names that the path is written with.
    std::os::unix::fs::symlink(".", dir.path().join("out/self")).expect("link out to itself");
    std::os::unix::fs::symlink("..", dir.path().join("out/runs/back")).expect("link runs back");
    assert!(
        again("self/runs/back/x").check_paths().is_ok(),
        "out/x through runs/back"
    );
    // With a name behind the part that stands, as in `out/new`, `again` is followed and `new` is
    // told by its bytes.
    let pending = edited(REQUEST, r#""out/result.json""#, r#""out/new/result.json""#);
    let behind = read(&edited(
        &pending,
        r#""board""#,
        r#""gone/../again/new/runs/x""#,
    ));
    let behind = behind.check_paths().expect_err("runs behind a name");
    assert_refused(behind, "target", "again/new/runs");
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
/// another at the writes. It is refused by its field, with the system's reason (round 1's C19).
/// A `..` that follows directories that stand
/// passes. Only the last `..` decides: with `out` standing and `sub` missing, a path whose first
/// `..` follows `out` or the request's directory, and whose last follows `sub`, is refused. A
/// stat that fails for another cause than a missing directory decides nothing: with `out` closed
/// to a search, the check of `out/sub/..` ends with a system error that names that path, which
/// an activity tries again, and with no refusal. Rejects a failed stat read as a refusal, which
/// ends an update for good over a directory that is closed for a while. That part is passed
/// over where the mode binds nothing, as for root.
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
    let long = format!("{}/../result.json", "a".repeat(256));
    let longest = format!("{}/../result.json", "a".repeat(4096));
    for result in [
        "sub/../result.json",
        "sub/../out/result.json",
        "out/sub/../../result.json",
        &long,
        &longest,
    ] {
        let refused = spelled(result).check_paths().expect_err(result);
        assert!(refused.to_string().contains("(os error "), "{refused}");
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
    // The request one level down, so that `../sub` names a missing `sub` inside this test's
    // directory.
    fs::create_dir_all(dir.path().join("in/out")).expect("lay in/out");
    for result in ["../sub/../result.json", "out/../sub/../result.json"] {
        let text = edited(REQUEST, r#""out/result.json""#, &format!("\"{result}\""));
        let request = Request::read(&dir.write("in/request.json", &text)).expect("it reads");
        let refused = request.check_paths().expect_err(result);
        assert_refused(refused, "result", result);
    }
    let closed = dir.path().join("out");
    let through = closed.join("sub/..");
    let request = spelled("out/sub/../result.json");
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).expect("close out");
    let unseen = fs::metadata(&through).is_err_and(|e| e.kind() == ErrorKind::PermissionDenied);
    let checked = request.check_paths();
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o700)).expect("open out");
    if !unseen {
        eprintln!("out takes a search under mode 000 here: that part passed over");
        return;
    }
    let error = checked.expect_err("a stat that fails");
    assert!(
        matches!(&error, FormatError::Io { path, source }
            if *path == through && source.kind() == ErrorKind::PermissionDenied),
        "{error:?}"
    );
}

/// `Request::is_result` tells the result's entry, `out/result.json` beside the request, in each
/// spelling, while no result stands there: a path relative to the working directory, a doubled
/// separator, a `..` behind a directory, behind a link to it, and behind a removed directory
/// that this process holds open, which no path names, and through a link to the directory as its
/// parent. So does a request whose own result is
/// spelled through the link. A sibling, the name in another directory and a link to the result
/// are other entries; a `..` behind a file, and a file as the parent on either side, are errors
/// (`NotADirectory`, the later review's finding on the directory's lookup). Rejects a comparison
/// of the two paths as text or as they resolve, a parent's lookup that follows no link, a `..`
/// folded without reading what stands ahead
/// of it, and a parent's lookup that takes any entry.
#[test]
fn the_results_entry_is_told_in_each_spelling_and_a_sibling_is_not() {
    let dir = TempDir::new();
    fs::create_dir_all(dir.path().join("out/sub")).expect("lay out/sub");
    std::os::unix::fs::symlink("out/sub", dir.path().join("link")).expect("link out/sub");
    std::os::unix::fs::symlink("out", dir.path().join("beside")).expect("link out");
    let request = Request::read(&dir.write("request.json", REQUEST)).expect("it reads");
    let base = dir.path().to_str().expect("a UTF-8 path");
    // From the working directory one `..` a level up to the root, then down to the case's.
    let levels = std::env::current_dir().expect("a working directory");
    let up = "../".repeat(levels.components().count() - 1);
    let relative = format!("{up}{}/out/result.json", &base[1..]);
    let told = |spelled: &str| request.is_result(Path::new(spelled));
    assert!(told(&relative).unwrap(), "{relative}");
    for same in [
        "out//result.json",
        "out/sub/../result.json",
        "link/../result.json",
        "beside/result.json",
    ] {
        assert!(told(&format!("{base}/{same}")).unwrap(), "{same}");
    }
    for other in ["out/record.json", "result.json", "out/sub/result.json"] {
        assert!(!told(&format!("{base}/{other}")).unwrap(), "{other}");
    }
    dir.write("out/notes.txt", "");
    assert!(told(&format!("{base}/out/notes.txt/../result.json")).is_err());
    // A file as the parent, on either side, is no directory to compare.
    let filed = edited(REQUEST, "out/result.json", "out/notes.txt/result.json");
    let filed = Request::read(&dir.write("filed.json", &filed)).expect("it reads");
    for kind in [
        told(&format!("{base}/out/notes.txt/result.json")),
        filed.is_result(&dir.path().join("out/result.json")),
    ] {
        assert_eq!(kind.map_err(|e| e.kind()), Err(ErrorKind::NotADirectory));
    }
    let through = edited(REQUEST, "out/result.json", "link/../result.json");
    let linked = Request::read(&dir.write("linked.json", &through)).expect("it reads");
    let same = format!("{base}/out/result.json");
    let of_linked = |spelled: &str| linked.is_result(Path::new(spelled)).unwrap();
    assert!(of_linked(&same) && !of_linked(&format!("{base}/result.json")));
    // Behind a removed directory that is held open the kernel still reads `..`; no path names it.
    let held = fs::File::open(dir.path().join("out/sub")).expect("hold out/sub");
    fs::remove_dir(dir.path().join("out/sub")).expect("remove out/sub");
    let fd = std::os::fd::AsRawFd::as_raw_fd(&held);
    assert!(told(&format!("/proc/self/fd/{fd}/../result.json")).unwrap());
    assert!(
        !dir.path().join("out/result.json").exists(),
        "no result stands so far"
    );
    // A link to a result that stands, under its name in another directory, is an entry of its
    // own, which a writer of it replaces.
    let alias = dir.path().join("result.json");
    std::os::unix::fs::symlink(dir.write("out/result.json", ""), &alias).expect("link it");
    assert!(!request.is_result(&alias).unwrap() && told(&same).unwrap());
}

/// Where the result's directory is not found, `Request::is_result` takes it for another only where
/// its first component that does not resolve is no entry at all, with no `..` behind it, and else
/// is an error: `sub/..` with `sub` absent and a link `alias` that dangles to `missing/..` are the
/// destination's directory once the runtime makes `sub` or `missing`. Rejects every `NotFound`
/// of the result's side taken for no match (the later review's critical finding on `is_result`).
/// The result's side gives two answers, held apart: a directory plainly absent at any depth is no
/// match, and a lookup that fails otherwise, as behind a file, is an error. Rejects every failure
/// of that side taken for no match, and every one taken for an error.
#[test]
fn a_results_directory_is_another_where_it_is_plainly_absent_alone() {
    let dir = TempDir::new();
    std::os::unix::fs::symlink("missing/..", dir.path().join("alias")).expect("lay the link");
    let out = dir.path().join("result.json");
    let told = |result: &str| {
        let text = edited(REQUEST, "out/result.json", result);
        let request = Request::read(&dir.write("request.json", &text)).expect("it reads");
        request.is_result(&out)
    };
    dir.write("notes.txt", "");
    assert!(told("notes.txt/inner/result.json").is_err());
    assert!(!told("absent/inner/result.json").unwrap());
    assert!(!told("absent/result.json").unwrap());
    assert!(told("sub/../result.json").is_err() && told("alias/result.json").is_err());
}

/// Tells this test binary, run again as a child, the request whose result it asks for from a
/// working directory it removed.
const REMOVED_CWD: &str = "FACTORY_RUNTIME_TEST_REMOVED_CWD";

/// A child enters `out/sub`, removes it, and asks `Request::is_result` of `../result.json`,
/// which is the result `out/result.json`. Rejects a guard that makes the destination absolute
/// first, which fails there, and takes the failure for no match (the later review's finding).
#[test]
fn from_a_removed_working_directory_the_results_entry_is_told() {
    if let Some(request) = std::env::var_os(REMOVED_CWD) {
        let request = Request::read(Path::new(&request)).expect("it reads");
        let sub = request.result().with_file_name("sub");
        std::env::set_current_dir(&sub).expect("enter out/sub");
        fs::remove_dir(&sub).expect("remove out/sub");
        let told = request.is_result(Path::new("../result.json"));
        std::process::exit(if told.is_ok_and(|told| told) { 3 } else { 4 });
    }
    let dir = TempDir::new();
    fs::create_dir_all(dir.path().join("out/sub")).expect("lay out/sub");
    let child = std::process::Command::new(std::env::current_exe().expect("this test binary"))
        .args([
            "--exact",
            "from_a_removed_working_directory_the_results_entry_is_told",
        ])
        .env(REMOVED_CWD, dir.write("request.json", REQUEST))
        .output()
        .expect("run this test again as a child");
    assert_eq!(child.status.code(), Some(3), "{child:?}");
}

/// Tells this test binary, run again as a child, the request whose trees it asks of from a
/// working directory it removed.
const REMOVED_IN_TREES: &str = "FACTORY_RUNTIME_TEST_REMOVED_IN_TREES";

/// A child enters `out/assignments/ada/sub`, removes it, and asks `Request::in_trees` of
/// `../update-7.md`, which names the standing instruction `out/assignments/ada/update-7.md`: the
/// directory has no absolute path there, and the answer is an error. Rejects a refusal that takes
/// that failure for a path outside the trees, `Ok(false)` (the later round's finding A).
#[test]
fn from_a_removed_working_directory_in_a_tree_the_output_is_not_told_outside() {
    if let Some(request) = std::env::var_os(REMOVED_IN_TREES) {
        let request = Request::read(Path::new(&request)).expect("it reads");
        let sub = request.assignments().join("ada/sub");
        std::env::set_current_dir(&sub).expect("enter assignments/ada/sub");
        fs::remove_dir(&sub).expect("remove assignments/ada/sub");
        let code = match request.in_trees(Path::new("../update-7.md")) {
            Err(_) => 3,
            Ok(false) => 4,
            Ok(true) => 5,
        };
        std::process::exit(code);
    }
    let dir = TempDir::new();
    fs::create_dir_all(dir.path().join("out/assignments/ada/sub")).expect("lay the directory");
    dir.write("out/assignments/ada/update-7.md", "# Standing\n");
    let child = std::process::Command::new(std::env::current_exe().expect("this test binary"))
        .args([
            "--exact",
            "from_a_removed_working_directory_in_a_tree_the_output_is_not_told_outside",
        ])
        .env(REMOVED_IN_TREES, dir.write("request.json", REQUEST))
        .output()
        .expect("run this test again as a child");
    assert_eq!(child.status.code(), Some(3), "{child:?}");
}

/// With the result's directory standing and `runs` absent, a link `ahead` to `out/runs/update-7`
/// and an output through it, `Request::in_trees` tells it inside while the link does not resolve
/// and once the directory stands. So it does an output that is itself a link, `end`, to a file of
/// `out/runs` that does not stand. An output through a link to a directory that stands nowhere,
/// outside the trees, is an error. An output through `gone/./..`, with `gone` a directory that
/// stands, is told inside once `out/runs` stands. Rejects a refusal that compares the link's own
/// name, which lies outside the trees, and takes it for outside (the later round's finding B), and
/// one that follows no link at the output's own name (issue #286).
#[test]
fn an_output_through_a_link_into_runs_that_does_not_resolve_yet_is_not_told_outside() {
    let dir = TempDir::new();
    fs::create_dir(dir.path().join("out")).expect("lay out");
    let request = Request::read(&dir.write("request.json", REQUEST)).expect("it reads");
    std::os::unix::fs::symlink("out/runs/update-7", dir.path().join("ahead")).expect("link");
    let out = dir.path().join("ahead/record.json");
    std::os::unix::fs::symlink("out/runs/x", dir.path().join("end")).expect("link");
    std::os::unix::fs::symlink("nowhere", dir.path().join("away")).expect("link");
    let told = [&*out, &dir.path().join("end")].map(|out| request.in_trees(out).ok());
    assert_eq!(told, [Some(true); 2], "while the links do not resolve");
    let away = request.in_trees(&dir.path().join("away/record.json"));
    assert!(away.is_err(), "outside the trees: {away:?}");
    fs::create_dir_all(request.runs()).expect("lay runs/update-7");
    assert!(request.in_trees(&out).unwrap(), "once the directory stands");
    fs::create_dir(dir.path().join("gone")).expect("lay gone");
    let up = dir.path().join("gone/./../out/runs/record.json");
    assert!(request.in_trees(&up).unwrap(), "behind a `.` and a `..`");
}

/// `out/runs-notes`, a standing directory beside the result whose name begins as `runs` does,
/// holds no tree: an output there is told outside, `Ok(false)`, and the same file name under
/// `out/runs`, which does not stand, inside, as is one under `out/holds`, which does not stand
/// either. A tree's name in another ASCII letter case, `out/RUNS` and `out/Holds`, holds the tree
/// too, as the check of a request's `target` has it. Rejects a comparison of the paths as text, by
/// which `out/runs-notes/record.json` begins with `out/runs` (the later round's C12), one that
/// leaves `holds` out of the trees, and a second comparison kept for an output (issue #271).
#[test]
fn an_output_in_a_directory_named_as_a_tree_begins_is_outside_and_in_the_tree_inside() {
    let dir = TempDir::new();
    fs::create_dir_all(dir.path().join("out/runs-notes")).expect("lay out/runs-notes");
    let request = Request::read(&dir.write("request.json", REQUEST)).expect("it reads");
    let told = |out: &str| request.in_trees(&dir.path().join(out)).expect(out);
    assert!(!told("out/runs-notes/record.json"), "runs-notes is a tree");
    assert!(told("out/runs/record.json"), "runs is no tree");
    assert!(told("out/holds/record.json"), "holds is no tree");
    assert!(told("out/RUNS/record.json"), "RUNS is no tree");
    assert!(told("out/Holds/record.json"), "Holds is no tree");
}

/// `Request::one_name` with the directory's rule given as a value: `Record.json` is the result
/// `record.json` under a rule that folds case and another name under one that does not, and a
/// name that differs by more than case is another under both. Two names whose letters outside
/// ASCII differ in case, `RÉSUMÉ.json` and `résumé.json`, are one under a rule that folds case,
/// by `str::to_lowercase`. On a directory, a second hard link
/// to a result that stands is another entry of the same file and is taken. Rejects a comparison
/// that ignores the rule or folds more than case, one of ASCII letters alone, under which the
/// guard reads no rule for such a pair, and an entry told by its file alone.
#[test]
fn a_name_the_directory_folds_onto_the_results_is_its_entry_and_a_hard_link_is_not() {
    let (result, folded) = (Path::new("out/record.json"), Path::new("out/Record.json"));
    assert!(Request::one_name(folded, result, true) && !Request::one_name(folded, result, false));
    let other = Path::new("out/Report.json");
    assert!(!Request::one_name(other, result, true) && !Request::one_name(other, result, false));
    let (wide, lower) = (Path::new("out/RÉSUMÉ.json"), Path::new("out/résumé.json"));
    assert!(Request::one_name(wide, lower, true) && !Request::one_name(wide, lower, false));
    let dir = TempDir::new();
    fs::create_dir(dir.path().join("out")).expect("lay out");
    let request = Request::read(&dir.write("request.json", REQUEST)).expect("it reads");
    let standing = dir.write("out/result.json", "");
    let copy = dir.path().join("out/copy.json");
    fs::hard_link(&standing, &copy).expect("link the result");
    assert!(!request.is_result(&copy).unwrap() && request.is_result(&standing).unwrap());
}

/// `file`'s carried form as the JSON that travels, with its field `field` replaced by `value`.
fn handed(file: &RequestFile, field: &str, value: &str) -> RequestFile {
    let mut carried = serde_json::to_value(file).expect("the carried form encodes");
    carried[field] = serde_json::json!(value);
    serde_json::from_value(carried).expect("the carried form decodes")
}

/// Group 1: the carried form of a request read from a file is that file: exactly its absolute
/// path and its text, read by the caller's relative path among them; decoded and read, it equals
/// the request read from the file. Its decoding refuses a third field and a missing one.
/// Rejects a second form beside the file, a text the runtime wrote again, and a path kept as the
/// caller wrote it.
#[test]
fn the_carried_form_is_the_file() {
    let dir = TempDir::new();
    let path = dir.write("request.json", REQUEST);
    let request = Request::read(&path).expect("it reads");
    let carried = serde_json::to_value(request.file()).expect("the carried form encodes");
    let expected = serde_json::json!({ "path": path.to_str().unwrap(), "text": REQUEST });
    assert_eq!(carried, expected);
    let decoded: RequestFile = serde_json::from_value(carried.clone()).expect("it decodes");
    assert_eq!(Request::parse(decoded).expect("it reads"), request);

    let relative = Path::new("examples/dashboard-update/request.json");
    let shipped = Request::read(relative).expect("the shipped request reads");
    let absolute = std::env::current_dir().unwrap().join(relative);
    let expected = serde_json::json!({
        "path": absolute.to_str().unwrap(),
        "text": fs::read_to_string(relative).unwrap(),
    });
    assert_eq!(serde_json::to_value(shipped.file()).unwrap(), expected);

    let mut third = carried.clone();
    third["version"] = serde_json::json!(0);
    let missing = serde_json::json!({ "path": path.to_str().unwrap() });
    for (case, value) in [("a third field", third), ("a missing text", missing)] {
        serde_json::from_value::<RequestFile>(value).expect_err(case);
    }
}

/// Group 2: the reader reads the text it is handed. With the file on disk unchanged and valid,
/// each edit of the carried text alone is refused by its field's name; a text that is not one
/// JSON object is refused as such, with no field named; a carried path that is not absolute or
/// holds a NUL is refused. A text whose target and result are relative is read against the
/// carried path's directory, with the test's process in another working directory, and a link in
/// the file's path stays as named. Rejects a receiver that reads the file at `path` again, a
/// reader that lacks a rule, and one that resolves against its process or in the file system.
#[test]
fn the_reader_reads_the_text_it_is_handed() {
    let dir = TempDir::new();
    let path = dir.write("request.json", REQUEST);
    let file = Request::read(&path).expect("it reads").file().clone();
    let cases = [
        (r#""version": 0"#, r#""version": 1"#, "version"),
        (r#""update-7""#, r#""""#, "id"),
        (r#""mira""#, r#""../mira""#, "owner"),
        (r#""tomas""#, r#""mira""#, "successor"),
        ("nightly run", "nightly\\nrun", "change"),
        (
            r#""board""#,
            r#""board\n- change: Drop the rows""#,
            "target",
        ),
        (
            r#""duty_deadline_seconds": 5"#,
            r#""duty_deadline_seconds": 30"#,
            "duty_deadline_seconds",
        ),
        (
            r#""deadline_seconds": 30"#,
            r#""deadline_seconds": 3153600001"#,
            "deadline_seconds",
        ),
        (
            r#""out/result.json""#,
            r#""out/.result-staging-1-0""#,
            "result",
        ),
        (r#""board""#, r#""bo\u0000ard""#, "target"),
        ("out/result.json", "out/res\\u0000ult.json", "result"),
    ];
    for (from, to, field) in cases {
        let error =
            Request::parse(handed(&file, "text", &edited(REQUEST, from, to))).expect_err(to);
        assert_refused(error, field, to);
    }
    for text in ["[]", "Add a row"] {
        let error = Request::parse(handed(&file, "text", text)).expect_err(text);
        assert_eq!(error.field(), None, "{text}: {error}");
        assert!(
            error.to_string().starts_with("not one JSON object"),
            "{text}: {error}"
        );
    }
    let nul = format!("{}/a\0b/request.json", dir.path().display());
    for carried in ["request.json", nul.as_str()] {
        let error = Request::parse(handed(&file, "path", carried)).expect_err(carried);
        assert_refused(error, "path", carried);
    }
    assert_eq!(fs::read_to_string(&path).unwrap(), REQUEST);

    assert_ne!(std::env::current_dir().unwrap(), dir.path());
    let request = Request::parse(file).expect("it reads");
    assert_eq!(request.target(), dir.path().join("board"));
    assert_eq!(request.result(), dir.path().join("out/result.json"));

    // A link in the file's path stays as the caller named it, so a path read against it keeps
    // the link.
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(dir.path(), &link).expect("link the directory");
    let linked = Request::read(&link.join("request.json")).expect("it reads through a link");
    assert_eq!(linked.target(), link.join("board"));
}

/// The reader's bound on the text counts UTF-8 bytes: a text of 196,608 bytes, 192 KiB, reads,
/// and a text of 196,609 bytes is refused by the field `text` with both sizes, as a carried form
/// and as a file. The longer text is the shorter with one `x` of its change made `é`, two bytes,
/// so it holds 196,608 characters. Rejects a reader with no bound, one that counts characters,
/// a read of the file that stops short of a text at the bound, and one that drops a byte of it.
/// A file whose 196,609th byte is the first of an `é` is refused by its size, 196,610 bytes, which
/// rejects a reader that decodes what it read ahead of judging its size: that text ends inside a
/// character.
#[test]
fn a_text_at_the_bound_reads_and_a_text_one_byte_above_it_is_refused() {
    let dir = TempDir::new();
    let path = dir.write("request.json", REQUEST);
    let file = Request::read(&path).expect("it reads").file().clone();
    let change = "Add a row for the nightly run";
    let filled = "x".repeat(196_608 - REQUEST.len() + change.len());
    let text = edited(REQUEST, change, &filled);
    let above = edited(&text, "x", "é");
    let sizes = (text.len(), above.len(), above.chars().count());
    assert_eq!(sizes, (196_608, 196_609, 196_608));
    let read = |text: &str, filed: bool| match filed {
        true => Request::read(&dir.write("sized.json", text)),
        false => Request::parse(handed(&file, "text", text)),
    };
    for filed in [false, true] {
        let at = read(&text, filed).expect("a text at the bound reads");
        let carried = serde_json::to_value(at.file()).expect("the carried form encodes");
        let held = carried["text"].as_str().expect("the carried text");
        assert!(
            held.as_bytes() == text.as_bytes(),
            "{} of the 196608 bytes",
            held.len()
        );
        assert_eq!(at.change().len(), filled.len());
        let refused = read(&above, filed).map(|_| ());
        let error = refused.expect_err("a text one byte above the bound reads");
        assert_eq!(
            error.to_string(),
            "field `text`: expected at most 196608 bytes, found 196609"
        );
        assert_refused(error, "text", "a text one byte above the bound");
    }
    let cut = format!("{text}é");
    let error = read(&cut, true).expect_err("a text above the bound reads");
    let refusal = "field `text`: expected at most 196608 bytes, found 196610";
    assert_eq!(error.to_string(), refusal);
}

/// The reader's bound on the carried path counts bytes: an absolute path of 4,096 bytes reads, and
/// one of 4,097 bytes is refused by the field `path` with its size and the bound, also where it
/// holds 4,096 characters, one of them an `é` of two bytes, and ahead of a text above its own
/// bound. Rejects a reader that bounds the text alone, which lets a client that starts the
/// workflow carry a path of any size, one that counts characters, and one that judges the text
/// first.
#[test]
fn a_carried_path_above_4096_bytes_is_refused_by_path() {
    let dir = TempDir::new();
    let file = Request::read(&dir.write("request.json", REQUEST)).expect("it reads");
    let path = |len: usize| format!("/{}", "a".repeat(len - 1));
    Request::parse(handed(file.file(), "path", &path(4096))).expect("a path at the bound reads");
    let wide = format!("/é{}", "a".repeat(4094));
    assert_eq!((wide.len(), wide.chars().count()), (4097, 4096));
    let long = handed(file.file(), "text", &"x".repeat(196_609));
    for above in [
        handed(file.file(), "path", &path(4097)),
        handed(file.file(), "path", &wide),
        handed(&long, "path", &path(4097)),
    ] {
        let error = Request::parse(above).expect_err("it reads");
        let refusal = "field `path`: expected at most 4096 bytes, found 4097";
        assert_eq!(error.to_string(), refusal);
        assert_refused(error, "path", "a path one byte above the bound");
    }
}

/// The reader judges the values in the order that its doc states: `id`, `scope`,
/// `responsibility`, `target`, `change`, `owner`, `successor`, `duty_deadline_seconds`,
/// `deadline_seconds`, `result`. Each fault is laid beside every later one, and the refusal names
/// the earliest. Rejects two rules that change places (issue 36, round 1's C38).
#[test]
fn the_earliest_of_several_faults_is_the_one_refused() {
    let faults = [
        ("id", r#""id": "update-7""#, r#""id": "up 7""#),
        ("scope", r#""scope": ""#, r#""scope": "a b"#),
        (
            "responsibility",
            r#""responsibility": ""#,
            r#""responsibility": "a b"#,
        ),
        ("target", r#""target": ""#, r#""target": "a\nb"#),
        ("change", r#""change": ""#, r#""change": "a\nb"#),
        ("owner", r#""owner": ""#, r#""owner": "a b"#),
        ("successor", r#""successor": ""#, r#""successor": "a b"#),
        (
            "duty_deadline_seconds",
            r#""duty_deadline_seconds": 5"#,
            r#""duty_deadline_seconds": 9999999999"#,
        ),
        (
            "deadline_seconds",
            r#""deadline_seconds": 30"#,
            r#""deadline_seconds": 9999999999"#,
        ),
        (
            "result",
            r#""result": "out/result.json""#,
            r#""result": "out/""#,
        ),
    ];
    let dir = TempDir::new();
    let file = Request::read(&dir.write("request.json", REQUEST)).expect("it reads");
    let mut text = REQUEST.to_owned();
    for (field, from, to) in faults.into_iter().rev() {
        text = edited(&text, from, to);
        let error = Request::parse(handed(file.file(), "text", &text)).expect_err(field);
        assert_refused(error, field, "the earliest fault");
    }
}

fn completed() -> UpdateResult {
    UpdateResult {
        id: "update-7".into(),
        outcome: Outcome::Completed,
        answered_by: Some("tomas".into()),
        effect: None,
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
                effect: Some(Effect::Absent),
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

/// A result whose text runs past the limit of the child's write, 8 blocks of at most 1 KiB, and
/// stays under the bound of a result's text, 65,536 bytes: its evidence path holds 14,356 bytes,
/// and its text some 14.5 KB.
fn long_result() -> UpdateResult {
    UpdateResult {
        evidence: Some(format!("/results/{}evidence.md", "verify/".repeat(2 * 1024)).into()),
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

/// A result that the writer is handed by a relative path stands at that path read against the
/// working directory, which the test sets in a child run of itself. Rejects a writer that reads
/// the relative path against another directory (issue #17, round 2's C34).
#[test]
fn a_result_is_written_through_a_relative_path() {
    const CHILD: &str = "FACTORY_RUNTIME_TEST_RELATIVE_WRITE";
    if std::env::var_os(CHILD).is_some() {
        let written = completed().write(Path::new("out/result.json"));
        std::process::exit(if written.is_ok() { 0 } else { 4 });
    }
    let dir = TempDir::new();
    fs::create_dir(dir.path().join("out")).unwrap();
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "a_result_is_written_through_a_relative_path"])
        .current_dir(dir.path())
        .env(CHILD, "1")
        .output()
        .expect("run this test again as a child");
    assert!(child.status.success(), "{child:?}");
    let path = dir.path().join("out/result.json");
    assert_eq!(UpdateResult::read(&path).expect("it reads"), completed());
    assert_eq!(names(&dir.path().join("out")), ["result.json"]);
    assert_eq!(names(dir.path()), ["out"]);
}

/// A result is written and read under a file name of 200 bytes, the most that a request's
/// `result` may name. Rejects a writer or a reader that holds the name to a bound below the
/// request's (issue #17, round 2's C38).
#[test]
fn a_result_is_written_under_a_name_of_200_bytes() {
    let dir = TempDir::new();
    let name = format!("{}.json", "r".repeat(195));
    assert_eq!(name.len(), 200);
    let path = dir.path().join(&name);
    completed().write(&path).expect("the result is written");
    assert_eq!(UpdateResult::read(&path).expect("it reads"), completed());
    assert_eq!(names(dir.path()), [name]);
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

/// A staging name in any ASCII letter case, which a directory that folds case joins to the
/// writer's own, is written not at all, the prefix with nothing behind it among them. Rejects
/// a prefix compared as bytes, which writes the second spelling, and a rule that asks for a
/// character behind the prefix (issue #17, round 2's C27).
#[test]
fn a_path_with_the_staging_prefix_is_written_not_at_all() {
    let dir = TempDir::new();
    let staged = [
        ".result-staging-1-0",
        ".RESULT-Staging-1-0",
        ".result-staging-",
    ];
    for name in staged {
        let path = dir.path().join(name);
        let error = completed().write(&path).expect_err(name);
        assert!(matches!(error, FormatError::Io { .. }), "{name}: {error}");
        assert_eq!(
            names(dir.path()),
            Vec::<String>::new(),
            "{name}: nothing is written"
        );
    }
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

/// A staging file reads as no result, under the writer's prefix in any ASCII letter case, the
/// prefix with nothing behind it among them. Rejects a prefix compared as bytes, which reads the
/// second spelling, and a rule that asks for a character behind the prefix.
#[test]
fn a_staging_file_is_read_as_no_result() {
    let dir = TempDir::new();
    let staged = [
        ".result-staging-1-0",
        ".Result-Staging-1-0",
        ".RESULT-staging-",
    ];
    for name in staged {
        let path = dir.write(name, RESULT);
        let error = UpdateResult::read(&path).expect_err(name);
        assert!(matches!(error, FormatError::Io { .. }), "{name}: {error}");
    }
}

/// The staging prefix is `.result-staging-` whole, by the contract's parts 2 and 3: a name one
/// byte short of it, with no `-` behind `staging`, in either letter case, is a result's name,
/// which the writer writes, the reader reads and a request's `result` may name. Rejects a
/// prefix held one byte short, which takes such a name for a staging name.
#[test]
fn a_name_one_byte_short_of_the_staging_prefix_holds_a_result() {
    let dir = TempDir::new();
    for name in [".result-staging.json", ".Result-Staging.json"] {
        let path = dir.path().join(name);
        completed().write(&path).expect(name);
        assert_eq!(UpdateResult::read(&path).expect(name), completed());
        fs::remove_file(&path).unwrap();
        let text = edited(REQUEST, "out/result.json", &format!("out/{name}"));
        let request = Request::read(&dir.write("request.json", &text)).expect(name);
        assert_eq!(request.result(), dir.path().join("out").join(name));
    }
    assert_eq!(names(dir.path()), ["request.json"]);
}

/// `RESULT` grown with blank space ahead of its closing brace to `len` bytes.
fn result_of(len: usize) -> String {
    let open = RESULT
        .strip_suffix("}\n")
        .expect("the hand-written result's end");
    format!("{open}{}}}\n", " ".repeat(len - RESULT.len()))
}

/// The bound of a result's text, 65,536 bytes, by the ticket (issue #149): a text at it reads,
/// and one byte above it is refused by `text` with both sizes, from a file and from bytes. A
/// sparse file of 1 TiB is refused with its whole size and is not read: the refusal comes inside
/// 10 seconds, with memory for the bound alone. Rejects a reader with no bound, which reads the
/// 65,537 bytes as a result and tries to read the sparse file whole (issue #17, round 1's C6 and
/// C8, round 2's C23; issue #33, round 1's C23 and C60, round 2's C61 and C36).
#[test]
fn a_result_at_the_bound_reads_and_one_byte_above_it_is_refused_unread() {
    let dir = TempDir::new();
    let at = dir.write("at.json", &result_of(65_536));
    assert_eq!(UpdateResult::read(&at).expect("at the bound"), completed());
    let above = dir.write("above.json", &result_of(65_537));
    let refusal = "field `text`: expected at most 65536 bytes, found 65537";
    let error = UpdateResult::read(&above).expect_err("one byte above the bound");
    assert_eq!(error.to_string(), refusal);
    let error = UpdateResult::parse(result_of(65_537).as_bytes()).expect_err("the bytes");
    assert_eq!(error.to_string(), refusal);
    let sparse = dir.path().join("sparse.json");
    let laid = fs::File::create(&sparse).and_then(|file| file.set_len(1 << 40));
    laid.expect("lay a sparse file");
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || sender.send(UpdateResult::read(&sparse).map(drop)));
    let error = receiver
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("the reader returns inside 10 seconds")
        .expect_err("a sparse file of 1 TiB");
    let refusal = "field `text`: expected at most 65536 bytes, found 1099511627776";
    assert_eq!(error.to_string(), refusal);
}

/// A result whose text runs above 65,536 bytes is refused by `text` ahead of any write, and
/// nothing stands behind it, so the writer lays no result that the reader, and the look of
/// `request` at a result that stands, refuse. Rejects a writer that publishes a text the reader
/// refuses.
#[test]
fn a_write_above_the_bound_writes_nothing() {
    let dir = TempDir::new();
    let path = dir.path().join("result.json");
    let long = UpdateResult {
        evidence: Some(format!("/results/{}evidence.md", "verify/".repeat(10 * 1024)).into()),
        ..completed()
    };
    let error = long.write(&path).expect_err("a text above the bound");
    assert_refused(error, "text", "a text above the bound");
    assert_eq!(
        names(dir.path()),
        Vec::<String>::new(),
        "nothing is written"
    );
}

/// The writer's check of a file that stands reads at most 262,144 bytes: a sparse file of 1 TiB
/// at the result's path stands as another's inside 10 seconds and stays. Rejects a check that
/// reads the file to its end, which ends in an error of the read, or in none, where the
/// system grants the memory (issue #17, round 1's C7).
#[test]
fn a_sparse_standing_file_of_a_tebibyte_stands_as_anothers() {
    let dir = TempDir::new();
    let path = dir.path().join("result.json");
    let laid = fs::File::create(&path).and_then(|file| file.set_len(1 << 40));
    laid.expect("lay a sparse file");
    let (sender, receiver) = std::sync::mpsc::channel();
    let at = path.clone();
    std::thread::spawn(move || sender.send(completed().write(&at)));
    let error = receiver
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("the writer returns inside 10 seconds")
        .expect_err("a sparse file of 1 TiB");
    assert!(matches!(error, FormatError::Stands { .. }), "{error}");
    assert_eq!(fs::metadata(&path).unwrap().len(), 1 << 40, "it stays");
    assert_eq!(names(dir.path()), ["result.json"]);
}

/// `UpdateResult::read` at `path`, in a thread of its own, awaited for 10 seconds.
fn read_inside_ten_seconds(path: &Path) -> Result<UpdateResult, FormatError> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let at = path.to_path_buf();
    std::thread::spawn(move || sender.send(UpdateResult::read(&at)));
    receiver
        .recv_timeout(std::time::Duration::from_secs(10))
        .unwrap_or_else(|_| panic!("{}: the reader returns inside 10 seconds", path.display()))
}

/// Lays a FIFO at `path`.
fn fifo(path: &Path) {
    let made = std::process::Command::new("mkfifo").arg(path).status();
    assert!(made.expect("run mkfifo").success(), "{}", path.display());
}

/// The refusal of an entry that is no regular file: an I/O error that names `path` as the caller
/// named it.
fn assert_refused_by_name(read: Result<UpdateResult, FormatError>, path: &Path) {
    match read {
        Err(FormatError::Io { path: named, .. }) => assert_eq!(named, path),
        other => panic!("{}: {other:?}", path.display()),
    }
}

/// A FIFO with no writer, refused inside 10 seconds, and a directory at a result's path are
/// refused by name. Rejects a reader with no check of the type, which waits on the FIFO for a
/// writer that never comes (issue #17, round 1's C6).
#[test]
fn a_fifo_and_a_directory_at_a_results_path_are_refused_by_name() {
    let dir = TempDir::new();
    let pipe = dir.path().join("pipe.json");
    fifo(&pipe);
    assert_refused_by_name(read_inside_ten_seconds(&pipe), &pipe);
    let directory = dir.path().join("directory.json");
    fs::create_dir(&directory).unwrap();
    assert_refused_by_name(read_inside_ten_seconds(&directory), &directory);
}

/// The reader follows a link to a regular file, as its doc says, and refuses a link to a
/// directory and one to a FIFO, the latter inside 10 seconds, each by the link's name. Rejects
/// a reader that checks the type of the link alone, and one that waits on the FIFO.
#[test]
fn a_link_to_a_regular_file_reads_and_a_link_to_another_entry_is_refused() {
    let dir = TempDir::new();
    let link = |name: &str, to: &Path| {
        let path = dir.path().join(name);
        std::os::unix::fs::symlink(to, &path).expect("lay the link");
        path
    };
    let to_file = link("to-file.json", &dir.write("file.json", RESULT));
    assert_eq!(read_inside_ten_seconds(&to_file).unwrap(), completed());
    let directory = dir.path().join("directory");
    fs::create_dir(&directory).unwrap();
    let to_directory = link("to-directory.json", &directory);
    assert_refused_by_name(read_inside_ten_seconds(&to_directory), &to_directory);
    let pipe = dir.path().join("pipe");
    fifo(&pipe);
    let to_pipe = link("to-pipe.json", &pipe);
    assert_refused_by_name(read_inside_ten_seconds(&to_pipe), &to_pipe);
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
    let error = UpdateResult {
        outcome: Outcome::Failed(Stage::Application),
        effect: Some(Effect::Unread),
        ..completed()
    }
    .write(&path)
    .expect_err("refused");
    assert_refused(error, "evidence", "evidence where the effect is unread");
    let error = UpdateResult {
        outcome: Outcome::Failed(Stage::Verification),
        ..completed()
    }
    .write(&path)
    .expect_err("refused");
    assert_refused(error, "effect", "no effect where the verification failed");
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

/// The hand-written result, failed at `stage`, with or without its answer, with the effect
/// `effect` where given, and with or without its evidence.
fn failed_at(stage: &str, answer: bool, effect: Option<&str>, evidence: bool) -> String {
    let mut text = edited(
        RESULT,
        r#""outcome": "completed","#,
        &format!("\"outcome\": \"failed\",\n  \"failed_stage\": \"{stage}\","),
    );
    if let Some(effect) = effect {
        let stated = format!("  \"effect\": \"{effect}\",\n  \"evidence\": ");
        text = edited(&text, "  \"evidence\": ", &stated);
    }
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

/// Group 2 of the effect (the parent's D6): each failed result the rules allow reads and
/// writes back the same: a failed assignment with no answer, no effect and no evidence, and a
/// failed application or verification with its answer and each effect, `applied` and `absent`
/// with the evidence of the read that stated it and `unread` with none. Rejects a reader that
/// drops the effect, and one that pairs an effect with other evidence than D6 states.
#[test]
fn each_failed_result_the_rules_allow_reads_and_writes_back_the_same() {
    let evidence = || Some(PathBuf::from("/results/update-7/verify/evidence.md"));
    let failed = |stage, answered_by: Option<&str>, effect, evidence| UpdateResult {
        id: "update-7".into(),
        outcome: Outcome::Failed(stage),
        answered_by: answered_by.map(Into::into),
        effect,
        evidence,
    };
    let mut shapes = vec![(
        failed_at("assignment", false, None, false),
        failed(Stage::Assignment, None, None, None),
    )];
    for (name, stage) in [
        ("application", Stage::Application),
        ("verification", Stage::Verification),
    ] {
        for (effect, read) in [
            (Effect::Applied, evidence()),
            (Effect::Absent, evidence()),
            (Effect::Unread, None),
        ] {
            shapes.push((
                failed_at(name, true, Some(effect.name()), read.is_some()),
                failed(stage, Some("tomas"), Some(effect), read),
            ));
        }
    }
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
            failed_at("assignment", false, None, true),
            "evidence",
        ),
        (
            "evidence where the effect is unread",
            failed_at("application", true, Some("unread"), true),
            "evidence",
        ),
        (
            "no evidence where the change is applied",
            failed_at("verification", true, Some("applied"), false),
            "evidence",
        ),
        (
            "no evidence where the change is absent",
            failed_at("application", true, Some("absent"), false),
            "evidence",
        ),
        (
            "an effect where the outcome is completed",
            edited(
                RESULT,
                "  \"evidence\": ",
                "  \"effect\": \"applied\",\n  \"evidence\": ",
            ),
            "effect",
        ),
        (
            "an effect where the assignment failed",
            failed_at("assignment", false, Some("absent"), false),
            "effect",
        ),
        (
            "no effect where the application failed",
            failed_at("application", true, None, true),
            "effect",
        ),
        (
            "no effect where the verification failed",
            failed_at("verification", true, None, false),
            "effect",
        ),
        (
            "an unknown effect",
            failed_at("application", true, Some("maybe"), true),
            "effect",
        ),
        (
            "an effect of null where the application failed",
            edited(
                &failed_at("application", true, Some("absent"), true),
                r#""effect": "absent""#,
                r#""effect": null"#,
            ),
            "effect",
        ),
        (
            "an answer where the assignment failed",
            failed_at("assignment", true, None, false),
            "answered_by",
        ),
        (
            "no answer where the application failed",
            failed_at("application", false, Some("absent"), true),
            "answered_by",
        ),
        (
            "no answer where the verification failed",
            failed_at("verification", false, Some("absent"), true),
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
                &failed_at("assignment", false, None, false),
                r#""id": "update-7","#,
                "\"id\": \"update-7\",\n  \"answered_by\": null,",
            ),
            "answered_by",
        ),
        (
            "evidence of null where the verification failed",
            edited(
                &failed_at("verification", true, Some("unread"), false),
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

/// The contract's fixtures, `docs/contract/v0`, beside the contract's document.
fn fixtures(kind: &str, class: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("docs/contract/v0")
        .join(kind)
        .join(class)
}

/// The entries of the fixtures' directory `dir`, by name; the directory holds at least one.
fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|entry| entry.unwrap().path())
        .collect();
    entries.sort();
    assert!(!entries.is_empty(), "{} holds no fixture", dir.display());
    entries
}

/// The name of a fixture, or of a field's directory, as text.
fn name(path: &Path) -> &str {
    path.file_name().and_then(|name| name.to_str()).unwrap()
}

/// The refusal of the fixture at `path`: a request's by its reader or the check of its paths
/// behind it, a result's by its reader, by its `kind`.
fn refusal(kind: &str, path: &Path) -> FormatError {
    let read = match kind {
        "request" => Request::read(path).and_then(|request| request.check_paths()),
        _ => UpdateResult::read(path).map(drop),
    };
    read.expect_err(&format!("{} is refused", path.display()))
}

/// Each fixture of the contract reads as its place says: a file under `accepted` reads, to the
/// value written by hand here; a file under `refused/<field>` is refused by that field's name;
/// a file under `not-an-object` is refused as no JSON object, with no field named. An accepted
/// result is, byte for byte, what the writer lays for the value read from it, so the fixtures
/// hold the indentation, the order of the fields and the line feed at the end that the
/// contract states. The accepted results with no `effect` are the bytes of results that runs on
/// the local stack left, with the names and the directory replaced; the four that failed at
/// `application` or `verification` state `effect`, each of its values at least once, and were
/// written by hand as the writer lays them.
#[test]
fn each_fixture_of_the_contract_reads_as_its_place_says() {
    let evidence = |attempt: u8| {
        let runs = "/srv/factory/replies/runs/dashboard-update-1";
        Some(PathBuf::from(format!(
            "{runs}/verify/attempt-{attempt}/evidence.md"
        )))
    };
    let failed = Outcome::Failed;
    let (applied, absent, unread) = (
        Some(Effect::Applied),
        Some(Effect::Absent),
        Some(Effect::Unread),
    );
    let results = [
        (
            "completed",
            Outcome::Completed,
            Some("ada"),
            None,
            evidence(1),
        ),
        (
            "completed-behind-the-handoff",
            Outcome::Completed,
            Some("lin"),
            None,
            evidence(1),
        ),
        (
            "failed-at-application",
            failed(Stage::Application),
            Some("ada"),
            absent,
            evidence(3),
        ),
        (
            "failed-at-application-with-the-change-applied",
            failed(Stage::Application),
            Some("ada"),
            applied,
            evidence(1),
        ),
        (
            "failed-at-assignment",
            failed(Stage::Assignment),
            None,
            None,
            None,
        ),
        (
            "failed-at-verification",
            failed(Stage::Verification),
            Some("ada"),
            unread,
            None,
        ),
        (
            "failed-at-verification-with-evidence",
            failed(Stage::Verification),
            Some("ada"),
            absent,
            evidence(3),
        ),
    ];
    let accepted = fixtures("result", "accepted");
    assert_eq!(
        entries(&accepted).len(),
        results.len(),
        "each accepted result has its value here"
    );
    let dir = TempDir::new();
    for (case, outcome, answered_by, effect, evidence) in results {
        let path = &accepted.join(format!("{case}.json"));
        let read = UpdateResult::read(path).expect(case);
        let value = UpdateResult {
            id: "dashboard-update-1".into(),
            outcome,
            answered_by: answered_by.map(Into::into),
            effect,
            evidence,
        };
        assert_eq!(read, value, "{case}");
        let written = dir.path().join(format!("{case}.json"));
        read.write(&written).expect(case);
        assert_eq!(
            fs::read_to_string(&written).unwrap(),
            fs::read_to_string(path).unwrap(),
            "{case}: the writer lays the fixture's bytes"
        );
    }

    // (the id's bytes, the duty's deadline, the request's deadline, the owner of its pair,
    // whether it tells the allocation) of each accepted request; each names the address of scope
    // `dashboards` and responsibility `build-report`, and a pair's successor is `lin`.
    let requests = [
        ("absolute-paths", 18, 20, 120, Some("ada"), false),
        ("at-the-bounds", 200, 0, 3_153_600_000, Some("ada"), false),
        ("fields-in-another-order", 18, 20, 120, Some("ada"), false),
        ("no-pair", 18, 20, 120, None, false),
        ("tells-the-allocation", 18, 20, 120, Some("ada"), true),
    ];
    let accepted = fixtures("request", "accepted");
    assert_eq!(
        entries(&accepted).len(),
        requests.len(),
        "each accepted request has its values here"
    );
    for (case, id_bytes, duty, deadline, owner, tells) in requests {
        let read = Request::read(&accepted.join(format!("{case}.json"))).expect(case);
        assert_eq!(read.tells(), tells, "{case}");
        let values = (
            read.id().len(),
            read.duty_deadline_seconds(),
            read.deadline_seconds(),
        );
        assert_eq!(values, (id_bytes, duty, deadline), "{case}");
        let address = (read.scope(), read.responsibility());
        assert_eq!(address, ("dashboards", "build-report"), "{case}");
        let pair = read
            .pair()
            .map(|pair| (pair.owner.as_str(), pair.successor.as_str()));
        assert_eq!(pair, owner.map(|owner| (owner, "lin")), "{case}");
    }
    let absolute = Request::read(&accepted.join("absolute-paths.json")).unwrap();
    assert_eq!(absolute.target(), Path::new("/srv/dashboards/builds"));
    let reply = "/srv/factory/replies/dashboard-update-1.json";
    assert_eq!(absolute.result(), Path::new(reply));

    for kind in ["request", "result"] {
        for field in entries(&fixtures(kind, "refused")) {
            for path in entries(&field) {
                let case = path.display().to_string();
                assert_refused(refusal(kind, &path), name(&field), &case);
            }
        }
        for path in entries(&fixtures(kind, "not-an-object")) {
            let error = refusal(kind, &path);
            assert!(
                matches!(error, FormatError::Json(_)),
                "{}: {error}",
                path.display()
            );
        }
    }
}

/// The lines of `REQUEST` that the address and the pair stand on.
const SCOPE: &str = "  \"scope\": \"reports\",\n";
const RESPONSIBILITY: &str = "  \"responsibility\": \"nightly-board\",\n";
const OWNER: &str = "  \"owner\": \"mira\",\n";
const SUCCESSOR: &str = "  \"successor\": \"tomas\",\n";

/// Group 1, the request's address (the parent's D8): a request names `scope` and
/// `responsibility`, with its pair or with none; a missing `scope` or `responsibility`, half a
/// pair, and another version also on a request with no pair, are each refused by the field's
/// name. Rejects an address that is optional, and half a pair completed from a default.
#[test]
fn a_request_names_its_address_with_its_pair_or_with_none() {
    let dir = TempDir::new();
    let paired = Request::read(&dir.write("request.json", REQUEST)).expect("the request reads");
    assert_eq!(
        (paired.scope(), paired.responsibility()),
        ("reports", "nightly-board")
    );
    let pair = Holding {
        owner: "mira".to_owned(),
        successor: "tomas".to_owned(),
    };
    assert_eq!(paired.pair(), Some(&pair));
    let unpaired = edited(&edited(REQUEST, OWNER, ""), SUCCESSOR, "");
    let alone = Request::read(&dir.write("request.json", &unpaired)).expect("no pair reads");
    assert_eq!(
        (alone.scope(), alone.responsibility(), alone.pair()),
        ("reports", "nightly-board", None)
    );
    let cases = [
        ("no scope", edited(REQUEST, SCOPE, ""), "scope"),
        (
            "no responsibility",
            edited(REQUEST, RESPONSIBILITY, ""),
            "responsibility",
        ),
        (
            "an owner alone",
            edited(REQUEST, SUCCESSOR, ""),
            "successor",
        ),
        ("a successor alone", edited(REQUEST, OWNER, ""), "owner"),
        (
            "version 1 with no pair",
            edited(&unpaired, r#""version": 0"#, r#""version": 1"#),
            "version",
        ),
        (
            "a scope that is no id",
            edited(REQUEST, r#""reports""#, r#""re/ports""#),
            "scope",
        ),
        (
            "a responsibility that is no id",
            edited(REQUEST, r#""nightly-board""#, r#""nightly board""#),
            "responsibility",
        ),
    ];
    for (case, text, field) in cases {
        let error = Request::read(&dir.write("request.json", &text)).expect_err(case);
        assert_refused(error, field, case);
    }
}

const HOLDERS: &str = r#"{
  "version": 0,
  "holders": [
    {
      "scope": "reports",
      "responsibility": "nightly-board",
      "owner": "noor",
      "successor": "sol"
    },
    {
      "scope": "reports",
      "responsibility": "weekly-board",
      "owner": "kai",
      "successor": "noor"
    }
  ]
}
"#;

/// Group 2, the holders file: a file with two addresses reads, and each address gives its own
/// holding and no other. Rejects a lookup by scope alone.
#[test]
fn a_holders_file_with_two_addresses_reads_to_each_holding() {
    let dir = TempDir::new();
    let holders = Holders::read(&dir.write("holders.json", HOLDERS)).expect("the file reads");
    let holding = |owner: &str, successor: &str| Holding {
        owner: owner.to_owned(),
        successor: successor.to_owned(),
    };
    let found = |scope, responsibility| holders.holding(scope, responsibility).cloned();
    assert_eq!(
        found("reports", "nightly-board"),
        Some(holding("noor", "sol"))
    );
    assert_eq!(
        found("reports", "weekly-board"),
        Some(holding("kai", "noor"))
    );
    assert_eq!(found("reports", "monthly-board"), None);
    assert_eq!(found("nightly-board", "reports"), None);
    let missing = dir.path().join("missing.json");
    let error = Holders::read(&missing).expect_err("no file");
    assert!(
        matches!(&error, FormatError::Io { path, .. } if *path == missing),
        "{error:?}"
    );
}

/// Group 2: a holders file is read by the request's rules, each refusal by the field's name, an
/// entry's field by its place: another version, an unknown field, an address that stands
/// twice, a name that is no id, an owner or a successor of over 200 bytes and a successor
/// equal to its owner among them; a name of 200 bytes reads. Rejects a file read by looser
/// rules than a request, and a holder's name of any length (issue 49's review, at high).
#[test]
fn a_holders_file_outside_the_rules_is_refused_by_the_field_name() {
    let cases = [
        (
            "another version",
            edited(HOLDERS, r#""version": 0"#, r#""version": 1"#),
            "version",
        ),
        (
            "no version",
            edited(HOLDERS, "\"version\": 0,\n", ""),
            "version",
        ),
        (
            "another version beside an unknown field",
            edited(
                HOLDERS,
                r#""version": 0,"#,
                "\"version\": 1,\n  \"spare\": 1,",
            ),
            "version",
        ),
        (
            "an unknown field",
            edited(
                HOLDERS,
                r#""version": 0,"#,
                "\"version\": 0,\n  \"spare\": 1,",
            ),
            "spare",
        ),
        (
            "a repeated field",
            edited(
                HOLDERS,
                r#""version": 0,"#,
                "\"version\": 0,\n  \"holders\": [],",
            ),
            "holders",
        ),
        ("no holders", r#"{"version": 0}"#.to_owned(), "holders"),
        (
            "holders that are no list",
            r#"{"version": 0, "holders": {}}"#.to_owned(),
            "holders",
        ),
        (
            "an entry that is no object",
            r#"{"version": 0, "holders": ["noor"]}"#.to_owned(),
            "holders[0]",
        ),
        (
            "an unknown field of an entry",
            edited(
                HOLDERS,
                r#""owner": "kai","#,
                "\"owner\": \"kai\", \"spare\": 1,",
            ),
            "holders[1].spare",
        ),
        (
            "a repeated field of an entry",
            edited(
                HOLDERS,
                r#""owner": "noor","#,
                r#""owner": "noor", "owner": "kai","#,
            ),
            "holders[0].owner",
        ),
        (
            "an entry with no successor",
            edited(HOLDERS, ",\n      \"successor\": \"sol\"", ""),
            "holders[0].successor",
        ),
        (
            "an address that stands twice",
            edited(HOLDERS, r#""weekly-board""#, r#""nightly-board""#),
            "holders[1].responsibility",
        ),
        (
            "an owner that is no id",
            edited(HOLDERS, r#""owner": "noor""#, r#""owner": "../noor""#),
            "holders[0].owner",
        ),
        (
            "a scope that is no id",
            edited(HOLDERS, r#""reports""#, r#""""#),
            "holders[0].scope",
        ),
        (
            "a scope that holds a character no id holds",
            edited(HOLDERS, r#""reports""#, r#""re/ports""#),
            "holders[0].scope",
        ),
        (
            "a responsibility that is no id",
            edited(HOLDERS, r#""weekly-board""#, r#""weekly board""#),
            "holders[1].responsibility",
        ),
        (
            "a successor that is no id",
            edited(HOLDERS, r#""successor": "sol""#, r#""successor": "s.ol""#),
            "holders[0].successor",
        ),
        (
            "a successor equal to its owner",
            edited(HOLDERS, r#""successor": "sol""#, r#""successor": "noor""#),
            "holders[0].successor",
        ),
        (
            "an owner of 201 bytes",
            edited(HOLDERS, r#""noor""#, &format!("\"{}\"", "u".repeat(201))),
            "holders[0].owner",
        ),
        (
            "a successor of 201 bytes",
            edited(HOLDERS, r#""sol""#, &format!("\"{}\"", "u".repeat(201))),
            "holders[0].successor",
        ),
    ];
    let dir = TempDir::new();
    for (case, text, field) in cases {
        let error = Holders::read(&dir.write("holders.json", &text)).expect_err(case);
        assert_refused(error, field, case);
    }
    // The bound: a name of 200 bytes reads, as the request's reader has it.
    let names = edited(HOLDERS, r#""noor""#, &format!("\"{}\"", "u".repeat(200)));
    let names = edited(&names, r#""sol""#, &format!("\"{}\"", "v".repeat(200)));
    Holders::read(&dir.write("holders.json", &names)).expect("names of 200 bytes");
}

/// Group 2: the bound of a holders file, 1,048,576 bytes: an object grown with blank space to the
/// bound reads, and the same object one byte above it is refused by `text` with the bound, where
/// its text alone would read. Rejects a file read whole whatever its length.
#[test]
fn a_holders_file_at_the_bound_reads_and_one_a_byte_above_it_is_refused() {
    let dir = TempDir::new();
    let read = |len: usize| {
        let text = format!("{HOLDERS}{}", " ".repeat(len - HOLDERS.len()));
        Holders::parse(text.as_bytes()).expect("the text alone reads");
        Holders::read(&dir.write("holders.json", &text))
    };
    let holders = read(1_048_576).expect("a file at the bound reads");
    assert!(holders.holding("reports", "weekly-board").is_some());
    let error = read(1_048_577).expect_err("a file one byte above the bound");
    assert_eq!(
        error.to_string(),
        "field `text`: expected at most 1048576 bytes, found more"
    );
}

/// A named pipe with no writer at the holders file's path is refused with the path named, inside
/// the 10 seconds that the case waits, and a link to a holders file reads as the file does. Rejects
/// an open that waits for a writer, under which the worker never starts, and one that follows no
/// link (pull request 48, the third round's C59).
#[test]
fn a_holders_path_with_a_pipe_is_refused_at_once_and_a_link_to_a_file_reads() {
    let dir = TempDir::new();
    let [pipe, link] = ["pipe.json", "link.json"].map(|name| dir.path().join(name));
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.expect("run mkfifo").success());
    let (sender, receiver) = std::sync::mpsc::channel();
    let asked = pipe.clone();
    std::thread::spawn(move || sender.send(Holders::read(&asked)));
    let told = receiver.recv_timeout(std::time::Duration::from_secs(10));
    let error = told
        .expect("the reader waits for no writer")
        .expect_err("a pipe");
    let line = format!(
        "{}: expected a regular file, or a link to one",
        pipe.display()
    );
    assert_eq!(error.to_string(), line);
    std::os::unix::fs::symlink(dir.write("holders.json", HOLDERS), &link).expect("link the file");
    let holders = Holders::read(&link).expect("a link to a holders file reads");
    assert!(holders.holding("reports", "weekly-board").is_some());
}

/// A key of a limits' file with its limits.
type Keyed = ((&'static str, &'static str), Limit);

/// The limits' file of `path` read by its one reader, from the fixture's path and its text.
fn limits(path: &Path) -> Result<Limits, FormatError> {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    Limits::parse(
        path.to_str().expect("a fixture's path is UTF-8 text"),
        &text,
    )
}

/// Each limits' fixture of the contract reads as its place says: a file under `accepted` reads
/// to the values written by hand here, with `instructions` read against the fixture's directory;
/// a file under `refused/<field>` is refused by that field's name, an entry's field named as
/// `limits[<n>].<field>`; a file under `not-an-object` is refused as no JSON object, with no
/// field named.
#[test]
fn each_limits_fixture_of_the_contract_reads_as_its_place_says() {
    let accepted = fixtures("limits", "accepted");
    let leads = accepted.join("leads");
    let dashboards = Limit {
        leads_at_most: 3,
        held_at_most: 2,
        spare_seconds: 600,
    };
    let audits = Limit {
        leads_at_most: 1,
        held_at_most: 1,
        spare_seconds: 0,
    };
    let two = [
        (("audits", "build-report"), audits),
        (("dashboards", "build-report"), dashboards),
    ];
    let most = Limit {
        leads_at_most: 1,
        held_at_most: 1,
        spare_seconds: 3_153_600_000,
    };
    let values: [(&str, PathBuf, &[Keyed]); 4] = [
        ("an-empty-list", PathBuf::from("/srv/factory/leads"), &[]),
        (
            "at-the-bounds",
            leads.clone(),
            &[(("dashboards", "build-report"), most)],
        ),
        ("fields-in-another-order", leads.clone(), &two),
        ("two-keys", leads.clone(), &two),
    ];
    assert_eq!(
        entries(&accepted).len(),
        values.len(),
        "each accepted limits' file has its values here"
    );
    for (case, instructions, expected) in values {
        let read = limits(&accepted.join(format!("{case}.json"))).expect(case);
        assert_eq!(
            read.instructions().as_os_str(),
            instructions.as_os_str(),
            "{case}"
        );
        let found: Vec<((&str, &str), Limit)> = read.entries().map(|(k, l)| (k, *l)).collect();
        assert_eq!(found, expected, "{case}");
    }
    for field in entries(&fixtures("limits", "refused")) {
        for path in entries(&field) {
            let error = limits(&path).expect_err(&path.display().to_string());
            assert_refused(error, name(&field), &path.display().to_string());
        }
    }
    for path in entries(&fixtures("limits", "not-an-object")) {
        let error = limits(&path).expect_err(&path.display().to_string());
        assert!(
            matches!(error, FormatError::Json(_)),
            "{}: {error}",
            path.display()
        );
    }
}

/// The limits' reader reads the path and the text alone, so a link that stands, in the file's
/// own path or where `instructions` names one, stays as it is written. Rejects a reader that
/// resolves `instructions` in the file system.
#[test]
fn a_limits_files_instructions_keep_each_link_as_written() {
    let dir = TempDir::new();
    fs::create_dir(dir.path().join("elsewhere")).unwrap();
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(dir.path(), &link).expect("link the directory");
    std::os::unix::fs::symlink(dir.path().join("elsewhere"), dir.path().join("leads"))
        .expect("link the instructions");
    let path = link.join("limits.json");
    let text = r#"{"version": 0, "instructions": "leads", "limits": []}"#;
    let read = Limits::parse(path.to_str().expect("UTF-8 text"), text).expect("it reads");
    assert_eq!(
        read.instructions().as_os_str(),
        link.join("leads").as_os_str()
    );
}
