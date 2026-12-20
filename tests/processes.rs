//! The applier and the verifier as two local processes over a temporary dashboard target. Every
//! expectation comes from the target file's content or from text written by hand here.

mod common;

use common::{example, TempDir};
use factory_runtime::update::{
    applier_instruction, assignment_instruction, run, verifier_instruction, Failure, Request,
    RunError,
};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

/// The dashboard target as the tests lay it down, with a line of another request.
const DASHBOARD: &str = "# Dashboard\n\n- Show the open incidents (request earlier-update)\n";

/// The line the shipped request's change adds.
const LINE: &str = "- Show the count of builds that passed this week (request dashboard-update-1)";

/// A temporary copy of the shipped request, beside a dashboard target written by hand.
fn shipped_request() -> (TempDir, Request) {
    let dir = TempDir::new();
    fs::copy(example("request.json"), dir.path().join("request.json")).expect("copy the request");
    fs::create_dir(dir.path().join("dashboard")).expect("create the target");
    dir.write("dashboard/dashboard.md", DASHBOARD);
    let request =
        Request::read(&dir.path().join("request.json")).expect("the shipped request reads");
    (dir, request)
}

fn script(path: &Path) -> Vec<OsString> {
    vec!["sh".into(), path.into()]
}

fn dashboard(dir: &TempDir) -> String {
    fs::read_to_string(dir.path().join("dashboard/dashboard.md")).expect("read the target")
}

fn failure(run: Result<PathBuf, RunError>) -> Failure {
    match run {
        Err(RunError::Failed(failure)) => failure,
        other => panic!("expected a failed run, found {other:?}"),
    }
}

fn apply(dir: &TempDir, request: &Request, stage: &str) -> Result<PathBuf, RunError> {
    run(
        &script(&example("apply.sh")),
        &applier_instruction(request),
        &dir.path().join(stage),
    )
}

fn verify(dir: &TempDir, request: &Request) -> Result<PathBuf, RunError> {
    run(
        &script(&example("verify.sh")),
        &verifier_instruction(request),
        &dir.path().join("verify"),
    )
}

#[test]
fn apply_then_verify_changes_the_target_once_and_quotes_the_line() {
    let (dir, request) = shipped_request();
    apply(&dir, &request, "apply").expect("the applier passes");
    let evidence = verify(&dir, &request).expect("the verifier passes");
    assert_eq!(dashboard(&dir), format!("{DASHBOARD}{LINE}\n"));
    let evidence = fs::read_to_string(evidence).expect("read the verifier's evidence");
    assert!(evidence.contains(&format!("> {LINE}\n")), "{evidence}");
}

#[test]
fn the_instructions_give_the_request_the_target_and_the_change() {
    let (dir, request) = shipped_request();
    let target = dir.path().join("dashboard");
    for instruction in [
        applier_instruction(&request),
        verifier_instruction(&request),
    ] {
        let items: Vec<&str> = instruction
            .lines()
            .filter(|line| line.starts_with("- "))
            .collect();
        assert_eq!(
            items,
            [
                "- request: dashboard-update-1".to_owned(),
                format!("- target: {}", target.display()),
                "- change: Show the count of builds that passed this week".to_owned(),
            ]
        );
    }
}

#[test]
fn the_assignment_gives_the_request_the_change_and_the_answer_in_its_own_name() {
    let request = Request::read(&example("request.json")).expect("the shipped request reads");
    for name in ["ada", "lin"] {
        let instruction = assignment_instruction(&request, name);
        let items: Vec<&str> = instruction
            .lines()
            .filter(|line| line.starts_with("- "))
            .collect();
        assert_eq!(
            items,
            [
                "- request: dashboard-update-1",
                "- change: Show the count of builds that passed this week",
            ]
        );
        let answer = format!("    factory-runtime answer --request dashboard-update-1 --as {name}");
        assert!(
            instruction.lines().any(|line| line == answer),
            "{instruction}"
        );
    }
}

#[test]
fn verify_with_no_apply_fails() {
    let (dir, request) = shipped_request();
    let failure = failure(verify(&dir, &request));
    assert_eq!(failure.status.code(), Some(1));
    assert!(failure.evidence_written);
    assert_eq!(failure.evidence, dir.path().join("verify/evidence.md"));
    assert_eq!(dashboard(&dir), DASHBOARD);
}

#[test]
fn verify_behind_an_applier_that_reports_success_and_leaves_the_target_fails() {
    let (dir, request) = shipped_request();
    let made = dir.write(
        "made-apply.sh",
        "printf '# Application\\n\\nApplied the change.\\n' >\"$2\"\n",
    );
    run(
        &script(&made),
        &applier_instruction(&request),
        &dir.path().join("apply"),
    )
    .expect("the made applier reports success");
    let failure = failure(verify(&dir, &request));
    assert_eq!(failure.status.code(), Some(1));
    assert_eq!(dashboard(&dir), DASHBOARD);
}

#[test]
fn apply_twice_then_verify_leaves_the_line_once() {
    let (dir, request) = shipped_request();
    apply(&dir, &request, "apply").expect("the first application passes");
    let second = apply(&dir, &request, "apply-again").expect("the second application passes");
    let second = fs::read_to_string(second).expect("read the second evidence");
    assert!(second.contains("left as it was"), "{second}");
    verify(&dir, &request).expect("the verifier passes");
    assert_eq!(dashboard(&dir), format!("{DASHBOARD}{LINE}\n"));
}
#[test]
fn verify_fails_over_a_target_that_holds_the_line_twice_or_without_the_change() {
    let targets = [
        ("the line twice", format!("{DASHBOARD}{LINE}\n{LINE}\n")),
        (
            "another change",
            format!("{DASHBOARD}- Hide the builds (request dashboard-update-1)\n"),
        ),
        (
            "a line that runs past the marker",
            format!("{DASHBOARD}{LINE}0\n"),
        ),
        (
            "the change inside a longer one",
            format!(
                "{DASHBOARD}{}\n",
                LINE.replace("this week", "this week and last")
            ),
        ),
    ];
    for (case, target) in targets {
        let (dir, request) = shipped_request();
        dir.write("dashboard/dashboard.md", &target);
        let failure = failure(verify(&dir, &request));
        assert_eq!(failure.status.code(), Some(1), "{case}");
        assert_eq!(dashboard(&dir), target, "{case}");
    }
}

#[test]
fn apply_puts_the_line_on_a_line_of_its_own() {
    let (dir, request) = shipped_request();
    dir.write("dashboard/dashboard.md", "# Dashboard");
    apply(&dir, &request, "apply").expect("the applier passes");
    assert_eq!(dashboard(&dir), format!("# Dashboard\n{LINE}\n"));
    verify(&dir, &request).expect("the verifier passes");
}

#[test]
fn apply_and_verify_tell_a_lookalike_id_apart() {
    let (dir, request) = shipped_request();
    let lookalike = format!("{DASHBOARD}- Show the open builds (request dashboard-update-10)\n");
    dir.write("dashboard/dashboard.md", &lookalike);
    apply(&dir, &request, "apply").expect("the applier passes");
    assert_eq!(dashboard(&dir), format!("{lookalike}{LINE}\n"));
    verify(&dir, &request).expect("the verifier passes");
}

/// A line that names the request's marker in its middle, not at its end.
const MID_LINE: &str = "- See the notes of (request dashboard-update-1) for the history";

#[test]
fn a_marker_in_the_middle_of_a_line_is_no_line_of_the_request() {
    let (dir, request) = shipped_request();
    let noted = format!("{DASHBOARD}{MID_LINE}\n");
    dir.write("dashboard/dashboard.md", &noted);
    apply(&dir, &request, "apply").expect("the applier passes");
    assert_eq!(dashboard(&dir), format!("{noted}{LINE}\n"));
    verify(&dir, &request).expect("the verifier passes");
}

fn words(script: &str) -> Vec<OsString> {
    vec!["sh".into(), "-c".into(), script.into()]
}

// Under `sh -c`, the runner's two words arrive as `$0`, the instruction, and `$1`, the evidence.

#[test]
fn the_runner_passes_the_instruction_and_returns_the_evidence() {
    let dir = TempDir::new();
    let evidence = run(
        &words(r#"cat "$0" >"$1""#),
        "# Hand-written\n\n- request: r-1\n",
        dir.path(),
    )
    .expect("the run passes");
    assert_eq!(evidence, dir.path().join("evidence.md"));
    assert_eq!(
        fs::read_to_string(evidence).unwrap(),
        "# Hand-written\n\n- request: r-1\n"
    );
}

#[test]
fn a_relative_directory_gives_absolute_paths() {
    let dir = TempDir::new();
    // The same temporary directory, named relative to the working directory.
    let cwd = std::env::current_dir().expect("the working directory");
    let mut relative = PathBuf::new();
    for _ in cwd.components().skip(1) {
        relative.push("..");
    }
    relative.push(
        dir.path()
            .strip_prefix("/")
            .expect("an absolute temporary directory"),
    );
    assert!(relative.is_relative());
    // From `/`, a relative word would name another file.
    let evidence = run(
        &words(r#"cd / && cat "$0" >"$1""#),
        "# Relative\n",
        &relative,
    )
    .expect("the run passes");
    assert!(evidence.is_absolute(), "{}", evidence.display());
    assert_eq!(fs::read_to_string(&evidence).unwrap(), "# Relative\n");
    assert_eq!(
        fs::canonicalize(&evidence).unwrap(),
        fs::canonicalize(dir.path().join("evidence.md")).unwrap()
    );
    let failure = failure(run(&words("exit 1"), "# Fail\n", &relative));
    assert_eq!(failure.evidence, evidence);
}

#[test]
fn status_0_with_no_evidence_is_a_failure() {
    let dir = TempDir::new();
    let nothing = failure(run(&words("exit 0"), "# Do nothing\n", dir.path()));
    assert!(nothing.status.success());
    assert!(!nothing.evidence_written);
    let shown = RunError::Failed(nothing).to_string();
    assert!(shown.contains("wrote no evidence"), "{shown}");
    for script in [r#": >"$1""#, r#"printf ' \n\t\n' >"$1""#] {
        let blank = failure(run(&words(script), "# Write nothing\n", dir.path()));
        assert!(blank.status.success(), "{script}");
        assert!(
            !blank.evidence_written,
            "an empty or blank file holds no text: {script}"
        );
    }
}

#[test]
fn the_runner_passes_each_word_as_it_is_with_no_shell() {
    let dir = TempDir::new();
    let command = ["sh", "-c", r#"printf '%s' "$1" >"$3""#, "sh", "a b;c $HOME"];
    let evidence = run(&command, "# Echo a word\n", dir.path()).expect("the run passes");
    assert_eq!(fs::read_to_string(evidence).unwrap(), "a b;c $HOME");
}

#[test]
fn evidence_with_a_status_above_0_is_a_failure() {
    let dir = TempDir::new();
    let failure = failure(run(
        &words(r#"printf 'Done.\n' >"$1"; exit 3"#),
        "# Fail\n",
        dir.path(),
    ));
    assert_eq!(failure.status.code(), Some(3));
    assert!(failure.evidence_written);
    assert!(RunError::Failed(failure).to_string().contains("status: 3"));
}

#[test]
fn evidence_of_an_earlier_run_does_not_pass_for_this_one() {
    let dir = TempDir::new();
    dir.write("evidence.md", "# An earlier run\n\nPassed.\n");
    let failure = failure(run(&words("exit 0"), "# Do nothing\n", dir.path()));
    assert!(!failure.evidence_written);
}

#[test]
fn a_failure_carries_the_last_lines_of_the_output() {
    let dir = TempDir::new();
    let script =
        "i=1; while [ $i -le 30 ]; do echo out $i; i=$((i + 1)); done; echo last >&2; exit 4";
    let failure = failure(run(&words(script), "# Talk\n", dir.path()));
    let lines: Vec<&str> = failure.output.lines().collect();
    assert_eq!(lines.len(), 20);
    assert_eq!(lines.first(), Some(&"out 12"));
    assert_eq!(lines.last(), Some(&"last"));
}

#[test]
fn a_command_of_no_words_does_not_start() {
    let dir = TempDir::new();
    let empty: [&str; 0] = [];
    assert!(matches!(
        run(&empty, "# Nothing\n", dir.path()),
        Err(RunError::Io(_))
    ));
}
