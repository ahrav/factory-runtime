//! The applier and the verifier as two local processes over a temporary dashboard target. Every
//! expectation comes from the target file's content or from text written by hand here.

mod common;

use common::{example, TempDir};
use factory_runtime::update::{
    self, applier_instruction, assignment_instruction, verifier_instruction, Failure, Request,
    RunError,
};
use rustix::process::{kill_process, Pid, Signal};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The dashboard target as the tests lay it down, with a line of another request.
const DASHBOARD: &str = "# Dashboard\n\n- Show the open incidents (request earlier-update)\n";

/// The line the shipped request's change adds.
const LINE: &str = "- Show the count of builds that passed this week (request dashboard-update-1)";

/// A limit that no run of these tests reaches where the run is to end on its own.
const LIMIT: Duration = Duration::from_secs(60);

/// The runner's `run` under [`LIMIT`].
fn run<S: AsRef<OsStr>>(command: &[S], instruction: &str, dir: &Path) -> Result<PathBuf, RunError> {
    update::run(command, instruction, dir, LIMIT)
}

/// Whether the process `pid` runs. One that has ended and waits for its parent to read its
/// status does not.
fn runs(pid: &str) -> bool {
    fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| {
        stat.rsplit_once(") ")
            .is_some_and(|(_, state)| !state.starts_with('Z'))
    })
}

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

fn words(script: &str) -> Vec<OsString> {
    vec!["sh".into(), "-c".into(), script.into()]
}

fn stub(dir: &TempDir, name: &str, text: &str) -> PathBuf {
    let bin = dir.path().join("bin");
    fs::create_dir_all(&bin).expect("create the stub directory");
    let path = bin.join(name);
    fs::write(&path, text).expect("write the stub");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("make the stub run");
    bin
}

fn script_with(bin: &Path, vars: &[(&str, &Path)], path: &Path) -> Vec<OsString> {
    let mut search = OsString::from("PATH=");
    search.push(bin);
    search.push(":");
    search.push(std::env::var_os("PATH").unwrap_or_default());
    let mut words = vec!["env".into(), search];
    for (name, value) in vars {
        let mut word = OsString::from(format!("{name}="));
        word.push(value);
        words.push(word);
    }
    words.extend(["sh".into(), path.into()]);
    words
}

fn wait_for(path: &Path) {
    let start = Instant::now();
    while !path.exists() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "{}",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn on_path(name: &str) -> PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").expect("a search path"))
        .map(|dir| dir.join(name))
        .find(|path| path.is_file())
        .expect("the program stands on the search path")
}

#[test]
fn apply_then_verify_changes_the_target_once_and_quotes_the_line() {
    let (dir, request) = shipped_request();
    let applied = apply(&dir, &request, "apply").expect("the applier passes");
    let applied = fs::read_to_string(applied).expect("read the applier's evidence");
    assert!(applied.contains("Appended this line"), "{applied}");
    assert!(applied.contains(&format!("> {LINE}\n")), "{applied}");
    let evidence = verify(&dir, &request).expect("the verifier passes");
    assert_eq!(dashboard(&dir), format!("{DASHBOARD}{LINE}\n"));
    let evidence = fs::read_to_string(evidence).expect("read the verifier's evidence");
    assert!(evidence.contains(&format!("> {LINE}\n")), "{evidence}");
}

/// Each verification reads the target: behind a passed one, a target that lost the line fails.
/// A verifier that kept the answer of an earlier attempt would pass again.
#[test]
fn a_verification_behind_a_passed_one_reads_the_target_again() {
    let (dir, request) = shipped_request();
    apply(&dir, &request, "apply").expect("the applier passes");
    verify(&dir, &request).expect("the verifier passes");
    dir.write("dashboard/dashboard.md", DASHBOARD);
    let failure = failure(verify(&dir, &request));
    assert_eq!(failure.status.code(), Some(1));
    assert_eq!(dashboard(&dir), DASHBOARD);
}

#[test]
fn the_instructions_give_the_request_the_target_and_the_change() {
    let (dir, request) = shipped_request();
    let target = dir.path().join("dashboard");
    for (instruction, heading) in [
        (applier_instruction(&request), "# Apply the change"),
        (verifier_instruction(&request), "# Verify the change"),
    ] {
        assert_eq!(instruction.lines().next(), Some(heading));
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
fn the_assignment_gives_the_request_the_change_the_version_and_the_answer_in_its_own_name() {
    let request = Request::read(&example("request.json")).expect("the shipped request reads");
    for (name, version) in [("ada", 1), ("lin", 2), ("kai", 3)] {
        let instruction = assignment_instruction(&request, name, version);
        let items: Vec<&str> = instruction
            .lines()
            .filter(|line| line.starts_with("- "))
            .collect();
        let authority = format!("- authority: {version}");
        assert_eq!(
            items,
            [
                "- request: dashboard-update-1",
                "- change: Show the count of builds that passed this week",
                &authority,
            ]
        );
        let answer = format!(
            "    factory-runtime answer --request dashboard-update-1 --as {name} --authority \
             {version}"
        );
        assert!(
            instruction.lines().any(|line| line == answer),
            "{instruction}"
        );
    }
}

/// Group 5: the verifier syncs the dashboard's content ahead of its one read of it, with a
/// stand-in `sync` first on the `PATH`. One that fails ends the verifier above status 0 with no
/// evidence; one that takes the request's line out of the dashboard and ends at status 0 leaves
/// the change stated absent. Rejects a read ahead of the sync, which states the line present,
/// and an ignored status, which writes evidence. What this claims: that the verifier asked for
/// the sync and read behind it; nothing of the disk behind a loss of power.
#[test]
fn the_verifier_reads_the_dashboard_behind_its_sync() {
    let (dir, request) = shipped_request();
    dir.write("dashboard/dashboard.md", &format!("{DASHBOARD}{LINE}\n"));
    let bin = stub(&dir, "sync", "#!/bin/sh\nexit 1\n");
    let failed = failure(run(
        &script_with(&bin, &[], &example("verify.sh")),
        &verifier_instruction(&request),
        &dir.path().join("verify"),
    ));
    assert!(failed.status.code().is_some_and(|code| code > 0));
    assert!(
        !failed.evidence.exists(),
        "no evidence behind a failed sync"
    );

    let removes =
        "#!/bin/sh\nfor last; do :; done\nsed -i '/(request dashboard-update-1)$/d' \"$last\"\n";
    let bin = stub(&dir, "sync", removes);
    let read = failure(run(
        &script_with(&bin, &[], &example("verify.sh")),
        &verifier_instruction(&request),
        &dir.path().join("verify"),
    ));
    assert_eq!(read.status.code(), Some(1));
    assert_eq!(dashboard(&dir), DASHBOARD, "the stand-in took the line out");
    let text = fs::read_to_string(&read.evidence).expect("read the verifier's evidence");
    // The SHA-256 of `DASHBOARD`, as `sha256sum` gave it for those bytes when this was written:
    // the revision and the finding both come from the read behind the sync.
    let revision = "8428633962ea5c6949e1ac166fed1d862aa8a35d0896ebc70cf999d7b2956509";
    let items = format!("\n- revision: {revision}\n- found: absent\n");
    assert!(text.ends_with(&items), "{text}");
}

#[test]
fn verify_with_no_apply_fails() {
    let (dir, request) = shipped_request();
    let failure = failure(verify(&dir, &request));
    assert_eq!(failure.status.code(), Some(1));
    assert!(failure.evidence_written);
    assert_eq!(
        failure.evidence,
        dir.path().join("verify/attempt-1/evidence.md")
    );
    assert_eq!(dashboard(&dir), DASHBOARD);
}

#[test]
fn verify_behind_an_applier_that_reports_success_and_leaves_the_target_fails() {
    let (dir, request) = shipped_request();
    let target = dir.path().join("dashboard/dashboard.md");
    let made = dir.write(
        "made-apply.sh",
        &format!(
            "printf '# Application\\n\\nAppended this line to the dashboard at `%s`:\\n\\n> %s\\n' \
             '{}' '{LINE}' >\"$2\"\n",
            target.display()
        ),
    );
    let report = run(
        &script(&made),
        &applier_instruction(&request),
        &dir.path().join("apply"),
    )
    .expect("the made applier reports success");
    let report = fs::read_to_string(report).expect("read the made report");
    assert!(report.contains(&format!("> {LINE}\n")), "{report}");
    assert_eq!(dashboard(&dir), DASHBOARD);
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

/// The request's line is found wherever it stands. An applier that looked at the last line
/// alone would append a second line behind another request's.
#[test]
fn a_second_application_behind_another_requests_line_leaves_the_line_once() {
    let (dir, request) = shipped_request();
    apply(&dir, &request, "apply").expect("the first application passes");
    assert_eq!(dashboard(&dir), format!("{DASHBOARD}{LINE}\n"));
    let later = format!("{DASHBOARD}{LINE}\n- Show the queue length (request later-update)\n");
    dir.write("dashboard/dashboard.md", &later);
    let second = apply(&dir, &request, "apply-again").expect("the second application passes");
    let second = fs::read_to_string(second).expect("read the second evidence");
    assert!(second.contains("left as it was"), "{second}");
    assert_eq!(dashboard(&dir), later);
    verify(&dir, &request).expect("the verifier passes");
}

#[test]
fn verify_fails_over_a_target_that_holds_the_line_twice_or_without_the_change() {
    let targets = [
        ("the line twice", format!("{DASHBOARD}{LINE}\n{LINE}\n")),
        (
            "the line once with each line ending",
            format!("{DASHBOARD}{LINE}\r\n{LINE}\n"),
        ),
        (
            "another change",
            format!("{DASHBOARD}- Hide the builds (request dashboard-update-1)\n"),
        ),
        (
            "the line beside another change of the request",
            format!("{DASHBOARD}{LINE}\n- Hide the builds (request dashboard-update-1)\n"),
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
        (
            "the change behind other text",
            format!("{DASHBOARD}{}\n", LINE.replacen("- ", "- Never ", 1)),
        ),
        ("the line indented", format!("{DASHBOARD}  {LINE}\n")),
        (
            "the line beside a line that is the marker alone",
            format!("{DASHBOARD}(request dashboard-update-1)\n{LINE}\n"),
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

/// The verifier's two items, run through the runner: over a dashboard with the request's line,
/// `- found: present` and the revision that `sha256sum` gives for the file; with no such line,
/// also where the marker stands inside a line or the dashboard holds no byte, `- found: absent`
/// and status 1; with the line twice, a line of the request that is not the change, or a NUL
/// byte in the request's line, status 1 and no finding. Rejects a revision that is not the
/// file's checksum, a finding stated for an unclear target, and no finding where no line ends
/// with the marker.
#[test]
fn the_verifier_states_the_dashboards_revision_and_what_it_found() {
    let other = "- Hide the builds (request dashboard-update-1)";
    let targets = [
        (format!("{DASHBOARD}{LINE}\n"), None, Some("present")),
        (DASHBOARD.to_owned(), Some(1), Some("absent")),
        (format!("{DASHBOARD}{MID_LINE}\n"), Some(1), Some("absent")),
        (String::new(), Some(1), Some("absent")),
        (format!("{DASHBOARD}{LINE}\n{LINE}\n"), Some(1), None),
        (format!("{DASHBOARD}{other}\n"), Some(1), None),
        // A NUL byte in the line of the request: a dashboard the verifier cannot read as text.
        (
            format!("{DASHBOARD}{}\0{}\n", &LINE[..10], &LINE[10..]),
            Some(1),
            None,
        ),
    ];
    for (target, status, found) in targets {
        let (dir, request) = shipped_request();
        let path = dir.write("dashboard/dashboard.md", &target);
        let evidence = match verify(&dir, &request) {
            Ok(evidence) if status.is_none() => evidence,
            Err(RunError::Failed(failure)) if failure.status.code() == status => failure.evidence,
            other => panic!("{target:?}: expected status {status:?}, found {other:?}"),
        };
        let sum = std::process::Command::new("sha256sum")
            .arg(&path)
            .output()
            .expect("run sha256sum");
        let sum = String::from_utf8(sum.stdout).expect("a checksum in UTF-8");
        let mut expected = vec![format!("- revision: {}", &sum[..64])];
        expected.extend(found.map(|found| format!("- found: {found}")));
        let text = fs::read_to_string(evidence).expect("read the verifier's evidence");
        let items: Vec<&str> = text
            .lines()
            .filter(|line| line.starts_with("- revision: ") || line.starts_with("- found: "))
            .collect();
        assert_eq!(items, expected, "{target:?}");
    }
}

/// A relative `TMPDIR` that awk reads as an assignment, `x=y`, or that awk, cmp and rm read as
/// an option, `-scratch`, leaves the verifier's scan and checksum on its copy of the dashboard,
/// which holds the request's line, and the copy is removed. Rejects a copy handed to awk as an
/// operand, which awk takes as `x=y/...` and reads nothing, so the verifier states `absent`, and a
/// relative copy that rm takes as an option and leaves behind.
#[test]
fn a_relative_tmpdir_that_reads_as_an_assignment_leaves_the_scan_on_the_copy() {
    for tmp in ["x=y", "-scratch"] {
        let (dir, request) = shipped_request();
        let path = dir.write("dashboard/dashboard.md", &format!("{DASHBOARD}{LINE}\n"));
        fs::create_dir(dir.path().join(tmp)).unwrap();
        let mut words: Vec<OsString> = vec!["env".into(), "-C".into(), dir.path().into()];
        words.push(format!("TMPDIR={tmp}").into());
        words.extend(script(&example("verify.sh")));
        let evidence = run(
            &words,
            &verifier_instruction(&request),
            &dir.path().join("verify"),
        )
        .expect("the verifier passes");
        let text = fs::read_to_string(evidence).expect("read the verifier's evidence");
        let sum = std::process::Command::new("sha256sum")
            .arg(&path)
            .output()
            .expect("run sha256sum");
        let sum = String::from_utf8(sum.stdout).expect("a checksum in UTF-8");
        let items = format!("\n- revision: {}\n- found: present\n", &sum[..64]);
        assert!(text.ends_with(&items), "{tmp}: {text}");
        let left = fs::read_dir(dir.path().join(tmp)).unwrap().count();
        assert_eq!(left, 0, "{tmp}: the copy stays");
    }
}

#[test]
fn apply_puts_the_line_on_a_line_of_its_own() {
    let (dir, request) = shipped_request();
    dir.write("dashboard/dashboard.md", "# Dashboard");
    apply(&dir, &request, "apply").expect("the applier passes");
    assert_eq!(dashboard(&dir), format!("# Dashboard\n{LINE}\n"));
    verify(&dir, &request).expect("the verifier passes");
    // An empty dashboard has no last line to end: the line is its first.
    dir.write("dashboard/dashboard.md", "");
    apply(&dir, &request, "apply-to-empty").expect("the applier passes");
    assert_eq!(dashboard(&dir), format!("{LINE}\n"));
    verify(&dir, &request).expect("the verifier passes");
}

/// A line above the system's bound on one argument of a program, 32 pages, reaches a dashboard
/// whose last byte is no newline. An applier that handed the line to a program as an argument
/// would end at status 126 with the dashboard as it was and no evidence.
#[test]
fn a_line_above_the_bound_of_one_argument_reaches_a_dashboard_with_no_last_newline() {
    let (dir, _) = shipped_request();
    dir.write("dashboard/dashboard.md", "# Dashboard");
    let shipped = fs::read_to_string(dir.path().join("request.json")).expect("read the request");
    let named = r#""change": "Show the count of builds that passed this week""#;
    assert!(shipped.contains(named), "{shipped}");
    let change = "x".repeat(163_840);
    let long = shipped.replace(named, &format!(r#""change": "{change}""#));
    let request = Request::read(&dir.write("request.json", &long)).expect("the request reads");
    let evidence = apply(&dir, &request, "apply").expect("the applier passes");
    let line = format!("- {change} (request dashboard-update-1)");
    let held = dashboard(&dir);
    assert!(
        held == format!("# Dashboard\n{line}\n"),
        "{} bytes",
        held.len()
    );
    let evidence = fs::read_to_string(evidence).expect("read the applier's evidence");
    assert!(
        evidence.contains(&format!("> {line}\n")),
        "the evidence lacks the line"
    );
}

/// An id is told apart to its last character and by its case.
#[test]
fn apply_and_verify_tell_a_lookalike_id_apart() {
    let (dir, request) = shipped_request();
    let lookalike = format!(
        "{DASHBOARD}- Show the open builds (request dashboard-update-10)\n\
         - Show the closed builds (request Dashboard-Update-1)\n"
    );
    dir.write("dashboard/dashboard.md", &lookalike);
    apply(&dir, &request, "apply").expect("the applier passes");
    assert_eq!(dashboard(&dir), format!("{lookalike}{LINE}\n"));
    verify(&dir, &request).expect("the verifier passes");
}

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

#[test]
fn apply_leaves_a_line_of_the_request_that_holds_another_change() {
    let (dir, request) = shipped_request();
    let other = format!("{DASHBOARD}- Hide the builds (request dashboard-update-1)\n");
    dir.write("dashboard/dashboard.md", &other);
    let evidence = apply(&dir, &request, "apply").expect("the applier passes");
    let evidence = fs::read_to_string(evidence).expect("read the evidence");
    assert!(evidence.contains("left as it was"), "{evidence}");
    assert_eq!(dashboard(&dir), other);
    // A line that is the marker alone ends with it as well.
    let bare = format!("{DASHBOARD}(request dashboard-update-1)\n");
    dir.write("dashboard/dashboard.md", &bare);
    let evidence = apply(&dir, &request, "apply-to-bare").expect("the applier passes");
    let evidence = fs::read_to_string(evidence).expect("read the evidence");
    assert!(evidence.contains("left as it was"), "{evidence}");
    assert_eq!(dashboard(&dir), bare);
}

#[test]
fn a_line_of_the_request_that_ends_in_a_carriage_return_counts() {
    let (dir, request) = shipped_request();
    let crlf = format!("{DASHBOARD}{LINE}\r\n");
    dir.write("dashboard/dashboard.md", &crlf);
    let evidence = apply(&dir, &request, "apply").expect("the applier passes");
    let evidence = fs::read_to_string(evidence).expect("read the evidence");
    assert!(evidence.contains("left as it was"), "{evidence}");
    assert_eq!(dashboard(&dir), crlf);
    let evidence = verify(&dir, &request).expect("the verifier passes");
    let evidence = fs::read_to_string(evidence).expect("read the evidence");
    assert!(evidence.contains(&format!("> {LINE}\n")), "{evidence}");
}

/// A writer that appends while the applier stands behind its scan keeps its line: an applier
/// that wrote a copy taken ahead of the scan back over the dashboard would remove it.
#[test]
fn a_line_another_writer_appends_during_an_application_stands() {
    let (dir, request) = shipped_request();
    let gate = dir.path().join("gate");
    let paused = dir.path().join("paused");
    let bin = stub(
        &dir,
        "tail",
        "#!/bin/sh\n: >\"$PAUSED\"\ni=0\nwhile [ ! -e \"$GATE\" ] && [ $i -lt 200 ]; do\n    \
         sleep 0.05\n    i=$((i + 1))\ndone\n[ -e \"$GATE\" ] || exit 9\nexec \"$REAL_TAIL\" \"$@\"\n",
    );
    let real_tail = on_path("tail");
    let command = script_with(
        &bin,
        &[
            ("GATE", &gate),
            ("PAUSED", &paused),
            ("REAL_TAIL", &real_tail),
        ],
        &example("apply.sh"),
    );
    let instruction = applier_instruction(&request);
    let stage = dir.path().join("apply");
    let first = std::thread::spawn(move || run(&command, &instruction, &stage));
    wait_for(&paused);
    let other = "- Show the failed deploys (request other-writer)\n";
    let mut target = fs::OpenOptions::new()
        .append(true)
        .open(dir.path().join("dashboard/dashboard.md"))
        .expect("open the dashboard");
    std::io::Write::write_all(&mut target, other.as_bytes()).expect("append another line");
    fs::write(&gate, "").expect("open the gate");
    first
        .join()
        .expect("the first application returns")
        .expect("the first application passes");
    assert_eq!(dashboard(&dir), format!("{DASHBOARD}{other}{LINE}\n"));
    verify(&dir, &request).expect("the verifier passes");
}

#[test]
fn a_failed_read_of_the_last_byte_leaves_the_dashboard_as_it_was() {
    let (dir, request) = shipped_request();
    dir.write("dashboard/dashboard.md", "# Dashboard");
    let bin = stub(&dir, "tail", "#!/bin/sh\nexit 1\n");
    let failure = failure(run(
        &script_with(&bin, &[], &example("apply.sh")),
        &applier_instruction(&request),
        &dir.path().join("apply"),
    ));
    assert_eq!(failure.status.code(), Some(1));
    assert!(!failure.evidence.exists());
    assert_eq!(dashboard(&dir), "# Dashboard");
}

/// An instruction with no list, and one that lacks any one of the three items, is refused. A
/// script that refused only where all three are missing would go on with an empty value.
#[test]
fn the_scripts_refuse_an_instruction_that_names_no_request() {
    let (dir, _) = shipped_request();
    let items = [
        "- request: dashboard-update-1".to_owned(),
        format!("- target: {}", dir.path().join("dashboard").display()),
        "- change: Show the count of builds that passed this week".to_owned(),
    ];
    let mut instructions = vec!["# Apply the change\n\nThe list is missing.\n".to_owned()];
    for missing in &items {
        let kept: Vec<&str> = items
            .iter()
            .filter(|item| *item != missing)
            .map(String::as_str)
            .collect();
        instructions.push(format!("# Apply the change\n\n{}\n", kept.join("\n")));
    }
    for instruction in &instructions {
        for (name, stage) in [("apply.sh", "apply"), ("verify.sh", "verify")] {
            let failure = failure(run(
                &script(&example(name)),
                instruction,
                &dir.path().join(stage),
            ));
            assert_eq!(failure.status.code(), Some(2), "{name}: {instruction}");
            assert!(!failure.evidence.exists(), "{name}: {instruction}");
        }
    }
    assert_eq!(dashboard(&dir), DASHBOARD);
}

#[test]
fn a_target_with_no_dashboard_fails_each_script() {
    let (dir, request) = shipped_request();
    let target = dir.path().join("dashboard/dashboard.md");
    fs::remove_file(&target).unwrap();
    let applied = failure(apply(&dir, &request, "apply"));
    assert_eq!(applied.status.code(), Some(2));
    assert!(!applied.evidence.exists());
    assert!(!target.exists(), "the applier creates no dashboard");
    let verified = failure(verify(&dir, &request));
    assert_eq!(verified.status.code(), Some(1));
    assert!(verified.evidence_written);
    let evidence = fs::read_to_string(&verified.evidence).unwrap();
    assert!(
        !evidence.contains("- found: "),
        "a finding with no dashboard: {evidence}"
    );
}

/// The shell drops a NUL byte from the text of a command substitution, so a script that read
/// the dashboard so would see the request's line in a line that holds a NUL inside it, and a
/// last byte of NUL would read as no byte.
#[test]
fn a_dashboard_that_holds_a_nul_byte_fails_each_script() {
    let (dir, request) = shipped_request();
    let (before, after) = LINE.split_at(10);
    let target = dir.path().join("dashboard/dashboard.md");
    let text = format!("{DASHBOARD}{before}\0{after}\n");
    fs::write(&target, &text).unwrap();
    let verified = failure(verify(&dir, &request));
    assert_eq!(verified.status.code(), Some(1));
    assert!(verified.evidence_written);
    let ended = format!("{DASHBOARD}\0");
    fs::write(&target, &ended).unwrap();
    let applied = failure(apply(&dir, &request, "apply"));
    assert_eq!(applied.status.code(), Some(2));
    assert!(!applied.evidence.exists());
    assert_eq!(
        fs::read(&target).unwrap(),
        ended.as_bytes(),
        "the dashboard stays"
    );
    // A check that cannot read refuses as well: a `tr` that fails leaves no clean scan behind.
    fs::write(&target, format!("{DASHBOARD}{LINE}\n")).unwrap();
    let bin = stub(&dir, "tr", "#!/bin/sh\nexit 1\n");
    let verified = failure(run(
        &script_with(&bin, &[], &example("verify.sh")),
        &verifier_instruction(&request),
        &dir.path().join("verify"),
    ));
    assert_eq!(verified.status.code(), Some(1));
    fs::write(&target, DASHBOARD).unwrap();
    let applied = failure(run(
        &script_with(&bin, &[], &example("apply.sh")),
        &applier_instruction(&request),
        &dir.path().join("apply"),
    ));
    assert_eq!(applied.status.code(), Some(2));
    assert_eq!(dashboard(&dir), DASHBOARD, "the dashboard stays");
}

#[test]
fn a_change_with_shell_and_printf_characters_reaches_the_target_as_written() {
    let dir = TempDir::new();
    fs::create_dir(dir.path().join("dashboard")).unwrap();
    dir.write("dashboard/dashboard.md", DASHBOARD);
    let path = dir.write(
        "request.json",
        r#"{
  "version": 0,
  "id": "special-1",
  "scope": "reports",
  "responsibility": "board",
  "target": "dashboard",
  "change": "  Count 100%s of \"builds\" & a \\n $HOME *  twice ",
  "owner": "ada",
  "successor": "lin",
  "duty_deadline_seconds": 20,
  "deadline_seconds": 120,
  "result": "result.json"
}
"#,
    );
    let request = Request::read(&path).expect("the request reads");
    apply(&dir, &request, "apply").expect("the first application passes");
    apply(&dir, &request, "apply-again").expect("the second application passes");
    verify(&dir, &request).expect("the verifier passes");
    assert_eq!(
        dashboard(&dir),
        format!(
            "{DASHBOARD}-   Count 100%s of \"builds\" & a \\n $HOME *  twice  (request special-1)\n"
        )
    );
}

/// The paths of the target, the instruction and the evidence reach each script as one word,
/// whatever they hold. A script that named one of them unquoted would split it at its spaces,
/// and one that looked for an item anywhere in a line would take its change from this target.
#[test]
fn paths_with_spaces_and_shell_characters_reach_each_script_as_one_word() {
    let dir = TempDir::new();
    let odd = "the board; $HOME * - change: Drop every row";
    let board = dir.path().join(odd).join("dashboard.md");
    fs::create_dir(board.parent().unwrap()).unwrap();
    fs::write(&board, DASHBOARD).unwrap();
    let shipped = fs::read_to_string(example("request.json")).expect("read the shipped request");
    let named = r#""target": "dashboard""#;
    assert!(shipped.contains(named), "{shipped}");
    let path = dir.write(
        "request.json",
        &shipped.replace(named, &format!(r#""target": "{odd}""#)),
    );
    let request = Request::read(&path).expect("the request reads");
    apply(&dir, &request, "the first; $HOME *").expect("the first application passes");
    apply(&dir, &request, "the second; $HOME *").expect("the second application passes");
    run(
        &script(&example("verify.sh")),
        &verifier_instruction(&request),
        &dir.path().join("the check; $HOME *"),
    )
    .expect("the verifier passes");
    assert_eq!(
        fs::read_to_string(&board).unwrap(),
        format!("{DASHBOARD}{LINE}\n")
    );
}

// When the command ends with the `sh -c` script, the shell binds the runner's instruction path
// to `$0` and its evidence path to `$1`.

#[test]
fn the_runner_passes_the_instruction_and_returns_the_evidence() {
    let dir = TempDir::new();
    let evidence =
        run(&["cp"], "# Hand-written\n\n- request: r-1\n", dir.path()).expect("the run passes");
    assert_eq!(evidence, dir.path().join("attempt-1/evidence.md"));
    assert_eq!(
        fs::read_to_string(evidence).unwrap(),
        "# Hand-written\n\n- request: r-1\n"
    );
}

/// A writer that still holds the path of a removed attempt directory must not find a later
/// run's files there: the numbers go on past the highest that stands, not into a gap. Two gaps
/// below the highest tell this apart from the lowest free number and from a count of entries.
#[test]
fn an_attempt_after_a_removed_one_takes_a_number_past_the_highest() {
    let dir = TempDir::new();
    for _ in 0..4 {
        run(&["cp"], "# Copy\n", dir.path()).expect("the run passes");
    }
    fs::remove_dir_all(dir.path().join("attempt-1")).unwrap();
    fs::remove_dir_all(dir.path().join("attempt-3")).unwrap();
    let evidence = run(&["cp"], "# Copy\n", dir.path()).expect("the run passes");
    assert_eq!(evidence, dir.path().join("attempt-5/evidence.md"));
    assert!(!dir.path().join("attempt-1").exists());
    assert!(!dir.path().join("attempt-3").exists());
}

#[test]
fn a_command_ended_by_a_signal_is_a_failure_also_with_evidence() {
    let dir = TempDir::new();
    let failure = failure(run(
        &words(r#"printf 'Done.\n' >"$1"; kill -KILL $$"#),
        "# Die\n",
        dir.path(),
    ));
    assert_eq!(failure.status.code(), None, "{:?}", failure.status);
    assert!(failure.evidence_written);
}

#[test]
fn a_relative_directory_gives_absolute_paths() {
    let dir = TempDir::new();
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
    let absolute_words = r#"case "$0" in /*) ;; *) exit 7 ;; esac; case "$1" in /*) ;; *) exit 8 ;; esac; cat "$0" >"$1""#;
    let evidence = run(&words(absolute_words), "# Relative\n", &relative).expect("the run passes");
    assert!(evidence.is_absolute(), "{}", evidence.display());
    assert_eq!(fs::read_to_string(&evidence).unwrap(), "# Relative\n");
    assert_eq!(
        fs::canonicalize(&evidence).unwrap(),
        fs::canonicalize(dir.path().join("attempt-1/evidence.md")).unwrap()
    );
    let failure = failure(run(&words("exit 1"), "# Fail\n", &relative));
    assert!(failure.evidence.is_absolute());
    assert_eq!(
        fs::canonicalize(failure.evidence.parent().unwrap()).unwrap(),
        fs::canonicalize(dir.path().join("attempt-2")).unwrap()
    );
}

#[test]
fn status_0_with_no_evidence_is_a_failure() {
    let dir = TempDir::new();
    let nothing = failure(run(
        &words("printf 'Done.\\n'"),
        "# Do nothing\n",
        dir.path(),
    ));
    assert!(nothing.status.success());
    assert!(!nothing.evidence_written);
    let shown = RunError::Failed(nothing).to_string();
    assert!(shown.contains("wrote no evidence"), "{shown}");
    let blanks = [
        ("empty", r#": >"$1""#),
        ("white space", r#"printf ' \n\t\n' >"$1""#),
        ("NUL bytes", r#"printf '\000\000' >"$1""#),
        ("a byte order mark alone", r#"printf '\357\273\277' >"$1""#),
        ("bytes outside UTF-8", r#"printf '\377\376Done.\n' >"$1""#),
        ("ESC and DEL", r#"printf '\033\177' >"$1""#),
        (
            "a zero-width space and a word joiner",
            r#"printf '\342\200\213\342\201\240' >"$1""#,
        ),
        (
            "a soft hyphen and a variation selector",
            r#"printf '\302\255\357\270\217' >"$1""#,
        ),
    ];
    for (case, script) in blanks {
        let script = format!("{script}; printf 'Done.\\n'");
        let blank = failure(run(&words(&script), "# Write nothing\n", dir.path()));
        assert!(blank.status.success(), "{case}");
        assert!(!blank.evidence_written, "{case} holds no text");
    }
    let seen = r#"printf '\342\200\213\303\251\n' >"$1""#;
    let evidence = run(&words(seen), "# Write a letter\n", dir.path())
        .expect("a letter beside a zero-width space is text");
    assert_eq!(fs::read_to_string(evidence).unwrap(), "\u{200b}\u{e9}\n");
}

/// Writes `count` times the bytes of `piece`, an awk string, behind `lead` spaces.
fn repeated(lead: usize, count: usize, piece: &str) -> String {
    format!(
        "awk -v lead={lead} -v count={count} -v piece='{piece}' \
         'BEGIN {{ while (lead-- > 0) printf \" \"; while (count-- > 0) printf piece }}'"
    )
}

/// Evidence is judged to its end, however long. Text counts where its first visible character
/// stands far into the file, and where characters of 2, 3 and 4 bytes fall across the ends of
/// whatever parts a runner reads the file in: the leading spaces move the characters over each
/// place a part can end at. Bytes outside UTF-8 and a character cut short, far behind the
/// first visible character or about 64 KiB into the file, leave the file no evidence, as do
/// wide spaces alone.
#[test]
fn long_evidence_is_judged_to_its_end() {
    let dir = TempDir::new();
    let mut texts = vec![
        (
            format!(
                r#"{{ {}; printf 'Done.\n'; }} >"$1""#,
                repeated(100_000, 0, "")
            ),
            format!("{}Done.\n", " ".repeat(100_000)),
        ),
        (
            format!(
                r#"{{ {}; printf '\303\251\n'; }} >"$1""#,
                repeated(0, 70_000, r"\343\200\200")
            ),
            format!("{}\u{e9}\n", "\u{3000}".repeat(70_000)),
        ),
    ];
    let characters = [
        (r"\303\251", "\u{e9}"),
        (r"\343\200\201", "\u{3001}"),
        (r"\360\237\230\200", "\u{1f600}"),
    ];
    for (piece, character) in characters {
        for lead in 0..4 {
            texts.push((
                format!(r#"{} >"$1""#, repeated(lead, 40_000, piece)),
                format!("{}{}", " ".repeat(lead), character.repeat(40_000)),
            ));
        }
    }
    for (script, text) in texts {
        let evidence = run(&words(&script), "# Write at length\n", dir.path()).expect(&script);
        assert!(
            fs::read_to_string(evidence).unwrap() == text,
            "the evidence is the text of {script}"
        );
    }
    let letters = "a".repeat(100_000).into_bytes();
    let mut none = vec![
        (
            format!(
                r#"{{ {}; printf '\377\n'; }} >"$1""#,
                repeated(0, 100_000, "a")
            ),
            [letters.as_slice(), b"\xff\n"].concat(),
        ),
        (
            format!(
                r#"{{ {}; printf '\342\202'; }} >"$1""#,
                repeated(0, 100_000, "a")
            ),
            [letters.as_slice(), b"\xe2\x82"].concat(),
        ),
        (
            format!(r#"{} >"$1""#, repeated(0, 70_000, r"\343\200\200")),
            "\u{3000}".repeat(70_000).into_bytes(),
        ),
    ];
    for ahead in 65_533..65_537 {
        none.push((
            format!(
                r#"{{ {}; printf '\342\202'; {}; }} >"$1""#,
                repeated(0, ahead, "a"),
                repeated(0, 100_000, "a")
            ),
            [&letters[..ahead], b"\xe2\x82", letters.as_slice()].concat(),
        ));
    }
    for (script, bytes) in none {
        let failure = failure(run(&words(&script), "# Write at length\n", dir.path()));
        assert!(failure.status.success(), "{script}");
        assert!(!failure.evidence_written, "{script} writes no text");
        assert!(
            fs::read(&failure.evidence).unwrap() == bytes,
            "the file holds the bytes of {script}"
        );
    }
}

/// Tells this test binary, run again as a child under a limit on its memory, where to run.
#[cfg(target_os = "linux")]
const LIMITED_MEMORY: &str = "FACTORY_RUNTIME_TEST_LIMITED_MEMORY";

/// The size of the long evidence, twice the memory the child may map.
#[cfg(target_os = "linux")]
const LONG_EVIDENCE: u64 = 1 << 30;

/// The evidence's size is no bound on the runner's memory. The test runs itself again as a
/// child that may map 512 MiB in all (`ulimit -v`), and the child's command writes evidence of
/// 1 GiB: a line of text with a hole behind it, which reads as NUL bytes. A runner that read
/// the file whole could not hold it and would find no evidence; this one reads it in parts.
#[cfg(target_os = "linux")]
#[test]
fn evidence_longer_than_the_memory_at_hand_is_evidence() {
    if let Some(dir) = std::env::var_os(LIMITED_MEMORY) {
        let script = r#"printf 'Passed.\n' >"$1" && dd if=/dev/null of="$1" bs=1048576 seek=1024"#;
        let code = match run(&words(script), "# Write at length\n", Path::new(&dir)) {
            Ok(_) => 3,
            Err(error) => {
                eprintln!("{error}");
                4
            }
        };
        std::process::exit(code);
    }
    let dir = TempDir::new();
    let child = std::process::Command::new("sh")
        .args(["-c", r#"ulimit -v 524288 && exec "$@""#, "sh"])
        .arg(std::env::current_exe().expect("the path of this test binary"))
        .args([
            "--exact",
            "evidence_longer_than_the_memory_at_hand_is_evidence",
            "--nocapture",
        ])
        .env(LIMITED_MEMORY, dir.path())
        .output()
        .expect("run this test again as a child");
    assert_eq!(
        fs::metadata(dir.path().join("attempt-1/evidence.md"))
            .expect("the child's command wrote its evidence")
            .len(),
        LONG_EVIDENCE,
        "{child:?}"
    );
    assert_eq!(
        child.status.code(),
        Some(3),
        "the child's run passed: {child:?}"
    );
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
    let shown = RunError::Failed(failure).to_string();
    assert!(shown.contains("status: 3"), "{shown}");
    assert!(!shown.contains("wrote no evidence"), "{shown}");
}

/// The runner holds no retry: a command that fails was started once, whichever way it failed.
#[test]
fn a_command_that_fails_is_started_once() {
    let dir = TempDir::new();
    let starts = dir.path().join("starts");
    let cases = [
        (
            "a status above 0",
            r#"echo started >>"$1"; printf 'Done.\n' >"$3"; exit 3"#,
        ),
        ("no evidence", r#"echo started >>"$1""#),
    ];
    for (case, script) in cases {
        let command: [OsString; 5] = [
            "sh".into(),
            "-c".into(),
            script.into(),
            "sh".into(),
            starts.clone().into(),
        ];
        failure(run(&command, "# Fail\n", &dir.path().join("stage")));
        assert_eq!(fs::read_to_string(&starts).unwrap(), "started\n", "{case}");
        fs::remove_file(&starts).unwrap();
    }
}

/// Nothing of an earlier run in the directory stands in for this run's: not its evidence, not
/// its output, not its instruction. A runner with one log or one instruction for the directory
/// would carry the earlier run's lines.
#[test]
fn evidence_of_an_earlier_run_does_not_pass_for_this_one() {
    let dir = TempDir::new();
    let earlier = run(
        &words(r#"echo earlier; printf 'Passed.\n' >"$1""#),
        "# An earlier run\n",
        dir.path(),
    )
    .expect("the earlier run passes");
    let failure = failure(run(&words(r#"cat "$0""#), "# Do nothing\n", dir.path()));
    assert!(!failure.evidence_written);
    assert_ne!(failure.evidence, earlier);
    assert_eq!(failure.output, "# Do nothing");
    assert_eq!(fs::read_to_string(earlier).unwrap(), "Passed.\n");
}

#[test]
fn a_late_process_of_an_earlier_run_cannot_supply_this_runs_evidence() {
    let dir = TempDir::new();
    let gate = dir.path().join("gate");
    let written = dir.path().join("written");
    let late = format!(
        "i=0; while [ ! -e '{gate}' ] && [ $i -lt 200 ]; do sleep 0.05; i=$((i + 1)); done; \
         printf 'Late.\\n' >\"$1\"; : >'{written}'",
        gate = gate.display(),
        written = written.display(),
    );
    let stage = dir.path().join("apply");
    let earlier = {
        let stage = stage.clone();
        std::thread::spawn(move || run(&words(&late), "# Late\n", &stage))
    };
    wait_for(&stage.join("attempt-1/instruction.md"));
    let silent = format!(
        ": >'{gate}'; i=0; while [ ! -e '{written}' ] && [ $i -lt 200 ]; do sleep 0.05; \
         i=$((i + 1)); done",
        gate = gate.display(),
        written = written.display(),
    );
    let failure = failure(run(&words(&silent), "# Write nothing\n", &stage));
    assert!(written.exists(), "the earlier run wrote its evidence first");
    assert!(failure.status.success());
    assert!(!failure.evidence_written);
    let earlier = earlier
        .join()
        .expect("the earlier run returns")
        .expect("the earlier run passes");
    assert_eq!(earlier, stage.join("attempt-1/evidence.md"));
    assert_eq!(failure.evidence, stage.join("attempt-2/evidence.md"));
}

#[test]
fn the_run_returns_when_the_command_ends_while_a_descendant_holds_its_output() {
    let dir = TempDir::new();
    let gate = dir.path().join("gate");
    let script = format!(
        "(i=0; while [ ! -e '{gate}' ] && [ $i -lt 200 ]; do sleep 0.05; i=$((i + 1)); done) & \
         printf 'Done.\\n' >\"$1\"",
        gate = gate.display(),
    );
    let (sender, receiver) = mpsc::channel();
    let path = dir.path().to_path_buf();
    std::thread::spawn(move || sender.send(run(&words(&script), "# Leave\n", &path)));
    let returned = receiver.recv_timeout(Duration::from_secs(5));
    fs::write(&gate, "").expect("release the descendant");
    returned
        .expect("the run returns while the descendant runs")
        .expect("the run passes");
}

#[test]
fn a_pipe_left_at_the_evidence_path_is_no_evidence() {
    let dir = TempDir::new();
    let (sender, receiver) = mpsc::channel();
    let path = dir.path().to_path_buf();
    std::thread::spawn(move || sender.send(run(&words(r#"mkfifo "$1""#), "# Pipe\n", &path)));
    let failure = failure(
        receiver
            .recv_timeout(Duration::from_secs(10))
            .expect("the run returns over a pipe with no writer"),
    );
    assert!(failure.status.success());
    assert!(!failure.evidence_written);
}

#[test]
fn a_failure_carries_the_last_lines_of_the_output_in_the_order_written() {
    let dir = TempDir::new();
    let script = "i=1; while [ $i -le 15 ]; do echo out $i; echo err $i >&2; i=$((i + 1)); done; \
                  exit 4";
    let failure = failure(run(&words(script), "# Talk\n", dir.path()));
    let expected: Vec<String> = (6..=15)
        .flat_map(|i| [format!("out {i}"), format!("err {i}")])
        .collect();
    assert_eq!(failure.output, expected.join("\n"));
    let shown = RunError::Failed(failure).to_string();
    assert!(shown.ends_with(&expected.join("\n")), "{shown}");
}

/// Output that is not UTF-8 is carried with its bytes replaced, not dropped.
#[test]
fn a_failure_carries_output_outside_utf_8_with_its_bytes_replaced() {
    let dir = TempDir::new();
    let script = r"printf 'caf\351\n'; echo closed >&2; exit 4";
    let failure = failure(run(&words(script), "# Talk\n", dir.path()));
    assert_eq!(failure.output, "caf\u{fffd}\nclosed");
}

#[test]
fn a_failure_carries_the_last_lines_of_output_far_past_its_window() {
    let dir = TempDir::new();
    let script = "awk 'BEGIN { for (i = 1; i <= 20000; i++) print \"line \" i }'; exit 3";
    let failure = failure(run(&words(script), "# Talk a lot\n", dir.path()));
    let lines: Vec<&str> = failure.output.lines().collect();
    assert_eq!(lines.len(), 20);
    assert_eq!(lines.first(), Some(&"line 19981"));
    assert_eq!(lines.last(), Some(&"line 20000"));
}

/// The window the runner reads holds 20 lines of 700 characters whole. A window near 1 KiB
/// would cut them to one.
#[test]
fn a_failure_carries_20_long_lines_whole() {
    let dir = TempDir::new();
    let script =
        r#"awk 'BEGIN { for (i = 1; i <= 40; i++) printf "line %d %0700d\n", i, 0 }'; exit 3"#;
    let failure = failure(run(&words(script), "# Talk in long lines\n", dir.path()));
    let lines: Vec<&str> = failure.output.lines().collect();
    let zeros = "0".repeat(700);
    assert_eq!(lines.len(), 20);
    assert_eq!(lines.first(), Some(&format!("line 21 {zeros}").as_str()));
    assert_eq!(lines.last(), Some(&format!("line 40 {zeros}").as_str()));
}

#[test]
fn a_run_that_cannot_start_is_an_io_error() {
    let dir = TempDir::new();
    let empty: [&str; 0] = [];
    assert!(matches!(
        run(&empty, "# Nothing\n", dir.path()),
        Err(RunError::Io(_))
    ));
    let missing = dir.path().join("no-such-program");
    match run(&[&missing], "# Nothing\n", &dir.path().join("stage")) {
        Err(RunError::Io(error)) => assert_eq!(error.kind(), std::io::ErrorKind::NotFound),
        other => panic!("expected an I/O error, found {other:?}"),
    }
    assert!(matches!(
        run(&["true"], "# Nothing\n", Path::new("")),
        Err(RunError::Io(_))
    ));
}

/// A dashboard that is a symbolic link to a regular file, the file behind it holding `DASHBOARD`.
fn linked_dashboard() -> (TempDir, Request, PathBuf) {
    let (dir, request) = shipped_request();
    let behind = dir.path().join("behind.md");
    fs::write(&behind, DASHBOARD).unwrap();
    let target = dir.path().join("dashboard/dashboard.md");
    fs::remove_file(&target).unwrap();
    std::os::unix::fs::symlink(&behind, &target).unwrap();
    (dir, request, behind)
}

#[test]
fn apply_refuses_a_dashboard_that_is_a_symbolic_link() {
    let (dir, request, behind) = linked_dashboard();
    let applied = failure(apply(&dir, &request, "apply"));
    assert_eq!(applied.status.code(), Some(2));
    assert!(!applied.evidence.exists());
    assert_eq!(fs::read_to_string(&behind).unwrap(), DASHBOARD);
}

#[test]
fn verify_fails_over_a_dashboard_that_is_a_symbolic_link() {
    let (dir, request, _) = linked_dashboard();
    let verified = failure(verify(&dir, &request));
    assert_eq!(verified.status.code(), Some(1));
    let evidence = fs::read_to_string(&verified.evidence).unwrap();
    assert!(evidence.contains("is a symbolic link"), "{evidence}");
}

/// A command that runs past the run's limit is stopped with the descendants of its process
/// group, and the run returns at the limit. Rejects a runner that waits for the command with no
/// bound, and one that stops the command alone and leaves a descendant running.
#[test]
fn a_command_that_outlives_its_limit_is_stopped_with_its_descendants() {
    let dir = TempDir::new();
    let script = format!(
        "echo $$ >'{marks}/command'; sleep 3 & echo $! >'{marks}/descendant'; wait; \
         : >'{marks}/late'; printf 'Late.\\n' >\"$1\"",
        marks = dir.path().display(),
    );
    let limit = Duration::from_millis(300);
    let began = Instant::now();
    let stopped = update::run(
        &words(&script),
        "# Hang\n",
        &dir.path().join("stage"),
        limit,
    );
    let took = began.elapsed();

    assert!(
        matches!(stopped, Err(RunError::Stopped { limit: at }) if at == limit),
        "{stopped:?} behind {took:?}"
    );
    assert!(
        took >= limit,
        "the run returned ahead of its limit: {took:?}"
    );
    assert!(
        took < Duration::from_secs(2),
        "the run returned {took:?} behind its start"
    );
    for name in ["command", "descendant"] {
        let pid = fs::read_to_string(dir.path().join(name)).expect("the process's id");
        let ended = Instant::now();
        while runs(pid.trim()) {
            assert!(
                ended.elapsed() < Duration::from_secs(2),
                "the {name} runs behind the stopped run"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    assert!(!dir.path().join("late").exists(), "the command ran on");
    assert!(!dir.path().join("stage/attempt-1/evidence.md").exists());
}

/// A stopped run reads as one in the error's text, with its limit.
#[test]
fn a_stopped_run_names_its_limit() {
    let dir = TempDir::new();
    let limit = Duration::from_millis(100);
    let stopped = update::run(&words("sleep 3"), "# Hang\n", dir.path(), limit)
        .expect_err("the run is stopped");
    assert_eq!(
        stopped.to_string(),
        "the process ran past its limit of 100ms and was stopped"
    );
}

/// A command whose leader a signal ends inside the limit, while a process of its group is at
/// work: the run fails with the signal, and the rest of the group ends with it, as it does at the
/// limit. The leader is a shell that waits for its child, the shape of a script that runs a
/// tool, and SIGTERM reaches the shell alone, as an operator's `kill` or the kernel's choice of
/// one process does. Rejects a runner that stops the group at the limit alone: behind the
/// leader's end it returns and its timer is gone, so the member runs on with no limit above it
/// and takes its next step behind a run that reported its failure.
#[test]
fn a_command_ended_by_a_signal_takes_the_rest_of_its_group_with_it() {
    let dir = TempDir::new();
    // The member waits for the gate, ten seconds at most, and then takes its step.
    let member = "echo $$ >\"$0/member\"; i=0; \
                  while [ ! -e \"$0/gate\" ] && [ $i -lt 200 ]; do sleep 0.05; i=$((i + 1)); done; \
                  : >\"$0/late\"";
    let script = format!(
        "echo $$ >'{marks}/command'; sh -c '{member}' '{marks}'; : >'{marks}/behind'",
        marks = dir.path().display(),
    );
    let stage = dir.path().join("stage");
    let run = std::thread::spawn(move || run(&words(&script), "# Work\n", &stage));
    let pid_of = |name: &str| {
        let began = Instant::now();
        loop {
            let read = fs::read_to_string(dir.path().join(name)).unwrap_or_default();
            if read.ends_with('\n') {
                return read.trim().to_owned();
            }
            assert!(began.elapsed() < Duration::from_secs(10), "no id of {name}");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    let (command, member) = (pid_of("command"), pid_of("member"));
    assert!(
        runs(&command) && runs(&member),
        "the command or its member does not run ahead of the signal"
    );
    let leader = Pid::from_raw(command.parse().expect("an id")).expect("an id above 0");
    kill_process(leader, Signal::TERM).expect("signal the command's leader");
    let failed = failure(run.join().expect("the run returns"));
    let returned = Instant::now();
    while runs(&member) && returned.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(10));
    }
    let ran_on = runs(&member);
    fs::write(dir.path().join("gate"), "").expect("open the gate");
    while runs(&member) {
        assert!(returned.elapsed() < Duration::from_secs(20), "the member");
        std::thread::sleep(Duration::from_millis(10));
    }

    assert_eq!(failed.status.signal(), Some(15), "{:?}", failed.status);
    assert!(!dir.path().join("behind").exists(), "the leader ran on");
    assert!(
        !ran_on,
        "a process of the command's group runs 2 seconds behind the run that reported its end"
    );
    assert!(
        !dir.path().join("late").exists(),
        "a process of the ended command's group took its next step"
    );
}

/// A command whose leader exits by itself inside the limit, at status 0 with its evidence and
/// at status 3, while a process of its group is at work: the run gives the leader's result,
/// and the rest of the group ends with it, as it does behind a signal and at the limit. The
/// member ignores SIGTERM and waits for the gate, ten seconds at most, so nothing but a kill
/// ends it inside the case. Rejects a runner that stops the group only where a signal ended the
/// leader, one that stops it only behind a failed status, and one that sends the group a signal
/// that a process can ignore.
#[test]
fn a_command_that_exits_takes_the_rest_of_its_group_with_it() {
    for code in [0, 3] {
        let dir = TempDir::new();
        let member = "trap \"\" TERM; echo $$ >\"$0/member\"; i=0; \
                      while [ ! -e \"$0/gate\" ] && [ $i -lt 200 ]; do sleep 0.05; i=$((i + 1)); done; \
                      : >\"$0/late\"";
        // The leader waits for the member's id, ten seconds at most, writes its evidence and
        // exits.
        let script = format!(
            "sh -c '{member}' '{marks}' & i=0; \
             while [ ! -s '{marks}/member' ] && [ $i -lt 1000 ]; do sleep 0.01; i=$((i + 1)); done; \
             printf 'Done.\\n' >\"$1\"; exit {code}",
            marks = dir.path().display(),
        );
        let ran = run(&words(&script), "# Work\n", &dir.path().join("stage"));
        let returned = Instant::now();
        let member = fs::read_to_string(dir.path().join("member")).expect("the member's id");
        let member = member.trim();
        while runs(member) && returned.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(10));
        }
        let ran_on = runs(member);
        fs::write(dir.path().join("gate"), "").expect("open the gate");
        while runs(member) {
            assert!(returned.elapsed() < Duration::from_secs(20), "the member");
            std::thread::sleep(Duration::from_millis(10));
        }

        let evidence = dir.path().join("stage/attempt-1/evidence.md");
        if code == 0 {
            assert_eq!(ran.expect("the run passes"), evidence);
        } else {
            let failed = failure(ran);
            assert_eq!(failed.status.code(), Some(code), "{:?}", failed.status);
            assert!(failed.evidence_written);
        }
        assert!(!member.is_empty(), "the member did not start");
        assert!(
            !ran_on,
            "a process of the group runs 2 seconds behind a command that exited at status {code}"
        );
        assert!(
            !dir.path().join("late").exists(),
            "a process of the group took its next step behind a command that exited at {code}"
        );
    }
}
