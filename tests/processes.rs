//! The applier and the verifier as two local processes over a temporary dashboard target. Every
//! expectation comes from the target file's content or from text written by hand here.

mod common;

use common::{example, recorded, signal_started, stat_of, TempDir};
use factory_runtime::update::{
    self, applier_instruction, assignment_instruction, install_instruction, verifier_instruction,
    Failure, Request, RunError, Terms, UpdateResult,
};
use rustix::process::{
    kill_process, set_parent_process_death_signal, waitid, Pid, Signal, WaitId, WaitIdOptions,
};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

/// The dashboard target as the tests lay it down, with a line of another request.
const DASHBOARD: &str = "# Dashboard\n\n- Show the open incidents (request earlier-update)\n";

/// The line the shipped request's change adds.
const LINE: &str = "- Show the count of builds that passed this week (request dashboard-update-1)";

/// A limit that no run of these tests reaches where the run is to end on its own.
const LIMIT: Duration = Duration::from_secs(60);

/// The runner's `run` under [`LIMIT`].
fn run<S: AsRef<OsStr>>(command: &[S], instruction: &str, dir: &Path) -> Result<PathBuf, RunError> {
    update::run(command, instruction, dir, LIMIT, (0o600, 0o700))
}

/// Whether the process `pid` runs. One that has ended and waits for its parent to read its
/// status does not.
fn runs(pid: &str) -> bool {
    stat_of(pid).is_some_and(|state| !state.starts_with('Z'))
}

/// Waits 2 seconds at most for the process `pid`, the case's `name`, to end behind a stopped run.
fn ends(pid: &str, name: &str) {
    let began = Instant::now();
    while runs(pid) {
        assert!(
            began.elapsed() < Duration::from_secs(2),
            "the {name} runs behind the stopped run"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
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
    act(dir, &applier_instruction(request, 1), stage)
}

/// Runs the shipped applier through the runner on `instruction`, in the stage directory `stage`.
fn act(dir: &TempDir, instruction: &str, stage: &str) -> Result<PathBuf, RunError> {
    run(
        &script(&example("apply.sh")),
        instruction,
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

/// Writes the stand-in `path` through a child, so this program never holds it open for writing: a
/// process that another case starts at that moment would inherit the descriptor, and Linux runs no
/// file that a process holds open for writing (`ETXTBSY`).
fn write_through_a_child(path: &Path, text: &str) {
    let mut child = std::process::Command::new("sh")
        .args(["-c", "cat >\"$1\"", "sh"])
        .arg(path)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap_or_else(|error| panic!("start the child that writes {path:?}: {error}"));
    let input = child.stdin.as_mut().expect("the child's standard input");
    let handed = std::io::Write::write_all(input, text.as_bytes());
    // The wait closes the child's standard input first, so `cat` ends.
    let ended = child.wait();
    assert!(
        handed.is_ok() && ended.as_ref().is_ok_and(|status| status.success()),
        "the child did not write {path:?}: {handed:?}, {ended:?}"
    );
}

fn stub(dir: &TempDir, name: &str, text: &str) -> PathBuf {
    let bin = dir.programs("bin");
    let path = bin.join(name);
    write_through_a_child(&path, text);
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

/// A request whose file its owner keeps at mode 600 leaves its text in no file or directory that
/// another user of the host reads: the application's attempt directory, its instruction and its
/// output, and the result, each of which holds the request's id and the first two its change.
/// The expected bits are the request file's own, set by hand here. Rejects files and directories
/// made at the caller's umask, which the usual umask 022 makes 644 and 755, as `main` at 090f5b6
/// makes them; under a umask of 077 that implementation passes as well.
/// The runner and the writer take the request's modes here, as the activities hand them.
#[test]
fn an_owner_only_request_leaves_its_text_in_no_file_another_user_reads() {
    let (dir, _) = shipped_request();
    let file = dir.path().join("request.json");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).expect("keep the request");
    let request = Request::read(&file).expect("the request reads");
    let stage = request.runs().join("apply");
    let evidence = update::run(
        &script(&example("apply.sh")),
        &applier_instruction(&request, 1),
        &stage,
        LIMIT,
        request.modes(),
    )
    .expect("the applier passes");
    UpdateResult::of(request.id(), Some("ada".into()), Ok(evidence.clone()))
        .write_as(request.result(), request.modes().0)
        .expect("the result is written");
    let attempt = evidence.parent().expect("the attempt's directory");
    let others = 0o077;
    let wider: Vec<String> = [
        dir.path().join("runs"),
        request.runs(),
        stage.clone(),
        attempt.to_path_buf(),
        attempt.join("instruction.md"),
        attempt.join("output.log"),
        request.result().to_path_buf(),
    ]
    .iter()
    .map(|path| (path, fs::metadata(path).expect("the runtime made it")))
    .filter(|(_, meta)| meta.permissions().mode() & others != 0)
    .map(|(path, meta)| format!("{:o} {}", meta.permissions().mode() & 0o777, path.display()))
    .collect();
    assert!(
        wider.is_empty(),
        "the request is 600, and these are wider:\n{}",
        wider.join("\n")
    );
}

/// The runner refuses a handed directory mode short of owner `rwx`, 500 here, and a handed file
/// mode short of owner read, 200 beside a usable 700, ahead of its first directory: each ends
/// as `RunError::Io` of kind `PermissionDenied` whose text names the stage's directory, the mode
/// and the owner bits it lacks, written by hand, and the stage's directory does not stand. The
/// check judges the mode handed, so it holds at the test's own umask (issue #124, decision 8).
/// Rejects a runner that creates the stage's directory or the attempt's ahead of the check, one
/// that checks the directory mode alone, and an error of another kind.
#[test]
fn the_runner_refuses_a_mode_short_of_an_owner_bit_ahead_of_its_first_directory() {
    let dir = TempDir::new();
    let stage = dir.path().join("runs").join("apply");
    for (modes, mode, lacks) in [
        ((0o600, 0o500), "0500", "0200"),
        ((0o200, 0o700), "0200", "0400"),
    ] {
        let ran = update::run(&["true"], "# Stage\n", &stage, LIMIT, modes);
        let Err(RunError::Io(refused)) = ran else {
            panic!("{modes:?}: expected a refusal, found {ran:?}");
        };
        assert_eq!(
            refused.kind(),
            std::io::ErrorKind::PermissionDenied,
            "{modes:?}"
        );
        let text = format!(
            "{}: refused ahead of its creation: the mode {mode} lacks the owner bits {lacks} under ",
            stage.display()
        );
        assert!(refused.to_string().starts_with(&text), "{refused}");
        assert!(
            !dir.path().join("runs").exists(),
            "{modes:?}: a directory was made"
        );
    }
}

#[test]
fn the_instructions_give_the_request_the_target_and_the_change() {
    let (dir, request) = shipped_request();
    let target = dir.path().join("dashboard");
    let listed = [
        "- request: dashboard-update-1".to_owned(),
        format!("- target: {}", target.display()),
        "- change: Show the count of builds that passed this week".to_owned(),
    ];
    let versioned = [&listed[..], &["- authority: 2".to_owned()]].concat();
    let installed = [&listed[..2], &["- authority: 2".to_owned()]].concat();
    for (instruction, heading, items) in [
        (
            applier_instruction(&request, 2),
            "# Apply the change",
            versioned,
        ),
        (
            verifier_instruction(&request),
            "# Verify the change",
            listed.to_vec(),
        ),
        (
            install_instruction(&request, 2),
            "# Install the version",
            installed,
        ),
    ] {
        assert_eq!(instruction.lines().next(), Some(heading));
        let listed: Vec<&str> = instruction
            .lines()
            .filter(|line| line.starts_with("- "))
            .collect();
        assert_eq!(listed, items);
    }
    let verify = verifier_instruction(&request);
    for item in [
        "`- revision: `",
        "`- found: present`",
        "passes with `present`",
        "fails with `absent`",
        "a side of the target that can lag behind an applier's write",
        "for every other reading state no finding",
        "no later line takes its place",
        "behind `> `",
    ] {
        assert!(verify.contains(item), "{item} is not stated: {verify}");
    }
}

/// The terms of a made duty accepted at 2026-12-31T23:59:45.007Z and 900 microseconds, whose
/// successor is `lin`.
fn terms(answer_by: bool) -> Terms {
    Terms {
        accepted_at: std::time::UNIX_EPOCH + Duration::new(1_798_761_585, 7_900_000),
        successor: "lin".into(),
        answer_by,
        former: None,
    }
}

/// The verifier's instruction asks for no kind of target and no mark that every target leaves
/// (issue 133): it holds the two ruled sentences whole and ends with its list. No instruction
/// says "dashboard", and the other three are, byte for byte, as written here by hand (issue 156).
/// The assignment's two moments are worked by hand from the acceptance above: 5 seconds behind it
/// is 23:59:50.007 of that day, and 30 seconds behind it 00:00:15.007 of the next year's first.
/// Rejects the text at `c50101ca`, under which
/// a complete read of a target that marks no line states the change absent, an item added to the
/// verifier's list, one deadline's seconds in the other's item, a moment rounded up, one counted
/// from another moment than the acceptance, an `answer by` in the form that has none, and an
/// assignment that names no target, leaves out what an answer is, or puts its command ahead of
/// the record's, and an instruction that names one kind of target.
#[test]
fn the_verifiers_instruction_fits_a_target_that_marks_no_line_and_the_other_three_stand() {
    let dir = TempDir::new();
    dir.write(
        "request.json",
        r#"{"version": 0, "id": "board-7", "scope": "reports", "responsibility": "board",
            "target": "/srv/board", "change": "Show the count of builds", "owner": "ada",
            "successor": "lin", "duty_deadline_seconds": 5, "deadline_seconds": 30,
            "result": "/srv/out/result.json"}"#,
    );
    let request = Request::read(&dir.path().join("request.json")).expect("the request reads");
    let verify = verifier_instruction(&request);
    for ruled in [
        "# Verify the change\n\nRead the target yourself and check that it holds the change once. ",
        " or `- found: absent` only on a read that would show a change which an applier of this \
         request handed to the target, where a complete read of the target finds the change of \
         this request nowhere: in a target that marks a change's line as the example's does, no \
         line that ends with `(request <id>)`, the request's id in it; where the target's applier \
         marks nothing that your read can find, state no finding and end above status 0; over a \
         side of the target that can lag behind ",
    ] {
        assert!(verify.contains(ruled), "{ruled} is not stated: {verify}");
    }
    assert!(!verify.contains("dashboard"), "{verify}");
    let list = "no later line takes its place.\n\n- request: board-7\n- target: /srv/board\n\
                - change: Show the count of builds\n";
    assert!(verify.ends_with(list), "{verify}");
    let assignment = |answer_by: &str| {
        format!(
            "# Assignment\n\nYou own the update of request board-7. With your answer you take the \
             duty; the application of the change and its verification follow your answer.\n\n\
             - request: board-7\n- target: /srv/board\n- change: Show the count of builds\n\
             - authority: 1\n- result: /srv/out/result.json\n{answer_by}\
             - the update ends: 2027-01-01T00:00:15.007Z\n\n\
             Where you come to this file late, read the update's record first, ahead of the \
             answer:\n\n    factory-runtime record --request board-7 --out -\n\n\
             It says who holds the duty (`holder`), under which version (`authority_version`), \
             and what the update waits for (`open`). Where it names another holder, nothing is \
             asked of you.\n\n\
             The answer:\n\n    \
             factory-runtime answer --request board-7 --as ada --authority 1\n\n\
             Both commands need `TEMPORAL_ADDRESS` and `TEMPORAL_NAMESPACE` of the installation \
             whose worker laid this file. The record's `answers` hold each answer that counted and, \
             of those refused in your name since the duty first went to you, the last few, each \
             with its verdict, `counted` or `refused`, and the reason of a refusal; only a counted \
             answer starts the application. Where no answer counts by the moment the update ends, \
             the update fails, at `assignment` where no application started.\n\n\
             This file is the runtime's: leave its bytes as laid and keep notes elsewhere. An \
             instruction of this request under a higher version, here or at another holder's \
             path, takes this one's place. Where the duty comes back to you with an answer due, \
             its instruction \
             stands at this path under another `- authority: `; answer with the command of the \
             file as it then stands.\n"
        )
    };
    assert_eq!(
        assignment_instruction(&request, "ada", 1, &terms(true)),
        assignment("- answer by: 2026-12-31T23:59:50.007Z, behind which the duty goes to lin\n")
    );
    assert_eq!(
        assignment_instruction(&request, "ada", 1, &terms(false)),
        assignment("")
    );
    assert_eq!(
        applier_instruction(&request, 1),
        "# Apply the change\n\nApply the change to the target once. Your own look for \
         the change's line, where you make one, is a look at the side of the target you write to. \
         Write as evidence what you changed, or that the target held the change already.\n\n\
         - request: board-7\n- target: /srv/board\n- change: Show the count of builds\n\
         - authority: 1\n"
    );
    assert_eq!(
        install_instruction(&request, 2),
        "# Install the version\n\nStore the authority version for the request at the target, and \
         change nothing else. Write as evidence the version stored.\n\n- request: board-7\n\
         - target: /srv/board\n- authority: 2\n"
    );
}

#[test]
fn the_assignment_gives_the_request_the_change_the_version_and_the_answer_in_its_own_name() {
    let request = Request::read(&example("request.json")).expect("the shipped request reads");
    for (name, version) in [("ada", 1), ("lin", 2), ("kai", 3)] {
        let instruction = assignment_instruction(&request, name, version, &terms(true));
        let items: Vec<&str> = instruction
            .lines()
            .filter(|line| line.starts_with("- "))
            .collect();
        let authority = format!("- authority: {version}");
        let result = format!("- result: {}", request.result().display());
        let target = format!("- target: {}", request.target().display());
        assert_eq!(
            items,
            [
                "- request: dashboard-update-1",
                &target,
                "- change: Show the count of builds that passed this week",
                &authority,
                &result,
                "- answer by: 2027-01-01T00:00:05.007Z, behind which the duty goes to lin",
                "- the update ends: 2027-01-01T00:01:45.007Z",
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

/// Group 5: the verifier syncs the dashboard's content, and the directory that holds its name,
/// ahead of its one read of it, with a stand-in `sync` first on the `PATH` that acts where it is
/// handed the one or the other. One that fails there ends the verifier above status 0 with no
/// evidence; one that takes the request's line out of the dashboard and ends at status 0 leaves
/// the change stated absent. Rejects a verifier that syncs the content alone, which passes over an
/// applier's rename that a loss of power can undo (pull request 216's C25), a read ahead of either
/// sync, which states the line present, and an ignored status, which writes evidence. What this
/// claims: that the verifier asked for both syncs and read behind them; nothing of the disk behind
/// a loss of power.
///
/// The stand-in lists the verifier's temporary directory, one of the case's own, and finds it
/// empty: a verifier killed in a sync leaves no file behind (issue #70's C34). Rejects a
/// verifier that makes its copy's file ahead of a sync.
///
/// A stand-in `cat` takes the request's line out of the dashboard behind its one read, and the
/// verdict and the revision stay those of the bytes it read (issue #70's C24). Rejects a verifier
/// that reads the dashboard again behind its copy.
#[test]
fn the_verifier_reads_the_dashboard_behind_its_sync() {
    let (dir, request) = shipped_request();
    let with_line = format!("{DASHBOARD}{LINE}\n");
    let verifier = |bin: &Path, vars: &[(&str, &Path)]| {
        run(
            &script_with(bin, vars, &example("verify.sh")),
            &verifier_instruction(&request),
            &dir.path().join("verify"),
        )
    };
    let temporary = dir.path().join("temporary");
    fs::create_dir(&temporary).expect("create the verifier's temporary directory");
    let listing = dir.path().join("listing");
    let takes = "for last; do :; done\nsed -i '/(request dashboard-update-1)$/d' \"$last\"\n";
    let content = dir.path().join("dashboard/dashboard.md");
    for at in [&content, &dir.path().join("dashboard")] {
        dir.write("dashboard/dashboard.md", &with_line);
        let vars = [
            ("AT", at.as_path()),
            ("DASHBOARD", &content),
            ("TMPDIR", &temporary),
            ("LISTING", &listing),
        ];
        let acts = |act: &str| {
            let handed = "for path; do [ ! \"$path\" -ef \"$AT\" ] || handed=1; done";
            format!("#!/bin/sh\n{handed}\n[ -n \"$handed\" ] || exit 0\n{act}")
        };
        let bin = stub(&dir, "sync", &acts("exit 1\n"));
        let failed = failure(verifier(&bin, &vars));
        assert!(failed.status.code().is_some_and(|code| code > 0));
        assert!(!failed.evidence.exists(), "evidence behind a failed sync");

        let lists = "ls -A \"$TMPDIR\" >\"$LISTING\"\nset -- \"$DASHBOARD\"\n";
        let bin = stub(&dir, "sync", &acts(&format!("{lists}{takes}")));
        let read = failure(verifier(&bin, &vars));
        assert_eq!(read.status.code(), Some(1));
        assert_eq!(dashboard(&dir), DASHBOARD, "the stand-in took the line out");
        let listed = fs::read_to_string(&listing).expect("read the stand-in's listing");
        assert_eq!(listed, "", "a temporary file stood at the sync");
        let text = fs::read_to_string(&read.evidence).expect("read the verifier's evidence");
        // The SHA-256 of `DASHBOARD`, as `sha256sum` gave it for those bytes when this was
        // written: the revision and the finding both come from the read behind the sync.
        let revision = "8428633962ea5c6949e1ac166fed1d862aa8a35d0896ebc70cf999d7b2956509";
        let items = format!("\n- revision: {revision}\n- found: absent\n");
        assert!(text.ends_with(&items), "{text}");
    }

    dir.write("dashboard/dashboard.md", &with_line);
    stub(&dir, "sync", "#!/bin/sh\nexit 0\n");
    let bin = stub(
        &dir,
        "cat",
        &format!("#!/bin/sh\n\"$REAL_CAT\" \"$@\" || exit 1\n{takes}"),
    );
    let evidence = verifier(&bin, &[("REAL_CAT", &on_path("cat"))]).expect("the one read passes");
    assert_eq!(dashboard(&dir), DASHBOARD, "the stand-in took the line out");
    let text = fs::read_to_string(&evidence).expect("read the verifier's evidence");
    // The SHA-256 of `DASHBOARD` and the line, by `sha256sum` as above.
    let revision = "f75f6fdeb26578a8a960a59c5ab1405e3880aec268f42613ee92399c00b57aed";
    let items = format!("\n- revision: {revision}\n- found: present\n");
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
        &applier_instruction(&request, 1),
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
        let mut expected = vec![format!("- revision: {}", sum(&path))];
        expected.extend(found.map(|found| format!("- found: {found}")));
        let text = fs::read_to_string(evidence).expect("read the verifier's evidence");
        let items: Vec<&str> = text
            .lines()
            .filter(|line| line.starts_with("- revision: ") || line.starts_with("- found: "))
            .collect();
        assert_eq!(items, expected, "{target:?}");
    }
}

/// The SHA-256 of the bytes at `path`, handed to `sha256sum` on its standard input: it begins the
/// line of a file it is given by a name that holds a backslash or a line break with a backslash.
fn sum(path: &Path) -> String {
    let sum = std::process::Command::new("sha256sum")
        .stdin(fs::File::open(path).expect("open the summed file"))
        .output()
        .expect("run sha256sum");
    String::from_utf8(sum.stdout).expect("a checksum in UTF-8")[..64].to_owned()
}

/// The verifier's revision and finding are of the one copy it takes: a stand-in for `cat`, by
/// which the verifier takes that copy, takes the request's line out of the dashboard behind it
/// and puts a NUL byte in, and the verifier passes with the sum of the bytes that held the line.
/// Rejects a verifier that sums or scans the dashboard again, or looks there again for a NUL
/// byte, whose items speak of two readings.
#[test]
fn a_dashboard_changed_behind_the_verifiers_copy_leaves_both_items_on_the_copy() {
    let (dir, request) = shipped_request();
    let path = dir.write("dashboard/dashboard.md", &format!("{DASHBOARD}{LINE}\n"));
    let copied = sum(&path);
    let changes = "#!/bin/sh\n\"$REAL_CAT\" \"$@\" || exit 1\n\
                   sed -i '/(request dashboard-update-1)$/d' \"$TARGET\" || exit 1\n\
                   printf '\\000\\n' >>\"$TARGET\"\n";
    let bin = stub(&dir, "cat", changes);
    let real_cat = on_path("cat");
    let vars = [("TARGET", path.as_path()), ("REAL_CAT", &real_cat)];
    let evidence = run(
        &script_with(&bin, &vars, &example("verify.sh")),
        &verifier_instruction(&request),
        &dir.path().join("verify"),
    )
    .expect("the verifier passes");
    let changed = format!("{DASHBOARD}\0\n");
    assert_eq!(dashboard(&dir), changed, "the stand-in changed the target");
    let text = fs::read_to_string(evidence).expect("read the verifier's evidence");
    let items = format!("\n- revision: {copied}\n- found: present\n");
    assert!(text.ends_with(&items), "{text}");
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
        let items = format!("\n- revision: {}\n- found: present\n", sum(&path));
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

/// The applier replaces the dashboard by one rename (the second review round, C3): killed ahead
/// of a rename, of the stored version's or of the dashboard's, it leaves the dashboard's bytes as
/// they were and one stage file; the install behind it leaves the target's three names alone, and
/// the next application writes the line once. Rejects an append in place, which a kill can cut,
/// and an applier that leaves a stopped one's stage file, or removes those of one prefix alone.
#[test]
fn an_applier_killed_ahead_of_its_rename_leaves_the_dashboard_as_it_was() {
    let version = "dashboard-update-1.authority";
    for renamed in [version, "dashboard.md"] {
        let (dir, request) = shipped_request();
        let kill = "#!/bin/sh\ncase $* in *\"$RENAMED\") kill -KILL $PPID; exit 9 ;; esac\n\
                    exec \"$REAL_MV\" \"$@\"\n";
        let real_mv = on_path("mv");
        let vars = [
            ("REAL_MV", real_mv.as_path()),
            ("RENAMED", Path::new(renamed)),
        ];
        let command = standing_in(&dir, "kill-bin", &[("mv", kill)], &vars);
        let instruction = applier_instruction(&request, 1);
        let killed = failure(run(&command, &instruction, &dir.path().join("killed")));
        assert_eq!(
            killed.status.code(),
            None,
            "{renamed}: the applier ended by its signal"
        );
        assert_eq!(dashboard(&dir), DASHBOARD, "{renamed}");
        let staged = target_names(&dir).into_iter();
        let staged = staged.filter(|name| name.to_string_lossy().contains("-stage."));
        assert_eq!(staged.count(), 1, "{renamed}: the killed run's stage file");
        act(&dir, &install_instruction(&request, 1), "install").expect("the install passes");
        let names = [version, "dashboard.lock", "dashboard.md"];
        assert_eq!(target_names(&dir), names, "{renamed}");
        apply(&dir, &request, "apply").expect("the applier passes");
        assert_eq!(dashboard(&dir), format!("{DASHBOARD}{LINE}\n"));
    }
}

/// The applier's removal of stage files goes by their names alone, whatever the shell that runs the
/// script does with a pattern: under bash's `nocaseglob`, under its `failglob` and with patterns
/// off (`-f`), an install removes a file of each stage prefix and leaves a caller's file whose name
/// is a prefix in another letter case, and a second install, over a target with no stage file,
/// passes. Rejects a removal by the shell's own patterns, which takes the caller's file under the
/// first, ends the applier under the second and removes nothing under the third.
#[test]
fn the_removal_of_stage_files_takes_no_option_of_the_shell() {
    for options in [&["-O", "nocaseglob"][..], &["-O", "failglob"], &["-f"]] {
        let (dir, request) = shipped_request();
        let caller = ".Dashboard-Stage.notes";
        for name in [caller, ".dashboard-stage.left", ".authority-stage.left"] {
            dir.write(&format!("dashboard/{name}"), "a file\n");
        }
        let mut command: Vec<OsString> = vec!["bash".into()];
        command.extend(options.iter().map(OsString::from));
        command.push(example("apply.sh").into());
        for stage in ["install", "install-again"] {
            let instruction = install_instruction(&request, 1);
            run(&command, &instruction, &dir.path().join(stage))
                .unwrap_or_else(|error| panic!("{options:?}, {stage}: {error}"));
            let version = "dashboard-update-1.authority";
            let names = [caller, version, "dashboard.lock", "dashboard.md"];
            assert_eq!(target_names(&dir), names, "{options:?}, {stage}");
        }
    }
}

/// The removal takes the files under the applier's two prefixes in the target directory and no
/// other entry, on an application as on an install: a caller's hidden file whose name holds
/// `-stage.` behind another prefix, and a file under a stage prefix in a directory of the target,
/// stand behind the run with their bytes. A directory under a stage prefix, which the removal
/// cannot take, stands as well with the file it holds: the run passes and makes its change, and
/// its log names the directory. Rejects a removal by a wider pattern, one that descends below
/// the target, one that takes a directory with what it holds, one whose failure ends the run or
/// reaches no log, and an application that removes nothing.
#[test]
fn the_removal_takes_the_files_of_its_two_prefixes_in_the_target_and_no_other_entry() {
    let (dir, request) = shipped_request();
    let unremoved = ".authority-stage.kept";
    for made in ["archive", unremoved] {
        fs::create_dir(dir.path().join("dashboard").join(made)).expect("create a directory");
    }
    let kept = [
        ".review-stage.notes",
        "archive/.dashboard-stage.notes",
        ".authority-stage.kept/notes",
    ];
    let left = [".authority-stage.left", ".dashboard-stage.left"];
    for name in kept.iter().chain(&left) {
        dir.write(&format!("dashboard/{name}"), "a file\n");
    }
    let evidence = apply(&dir, &request, "apply").expect("the applier passes");
    let version = "dashboard-update-1.authority";
    let lock = "dashboard.lock";
    let names = [unremoved, kept[0], "archive", version, lock, "dashboard.md"];
    assert_eq!(target_names(&dir), names);
    for name in kept {
        let text = fs::read_to_string(dir.path().join("dashboard").join(name));
        assert_eq!(text.ok().as_deref(), Some("a file\n"), "{name}");
    }
    assert_eq!(dashboard(&dir), format!("{DASHBOARD}{LINE}\n"));
    let log = fs::read_to_string(evidence.with_file_name("output.log")).expect("read the log");
    assert!(log.contains(unremoved), "{log}");
}

/// A target whose path crosses a symbolic link and then goes up, `link/../dashboard`, is the
/// directory that holds the applier's lock: the removal takes the stage file there, and leaves the
/// one in the directory that the same path names with `link/..` struck from its text, whose lock
/// the applier does not hold. Rejects a removal behind a `cd` that reads `..` in the path's text.
#[test]
fn the_removal_takes_a_stage_file_where_the_lock_stands_behind_a_link_and_a_parent() {
    let (dir, _) = shipped_request();
    fs::create_dir_all(dir.path().join("behind/board")).expect("create the link's directory");
    std::os::unix::fs::symlink("behind/board", dir.path().join("link")).expect("make the link");
    fs::create_dir(dir.path().join("behind/dashboard")).expect("create the target");
    dir.write("behind/dashboard/dashboard.md", DASHBOARD);
    let left = "dashboard/.authority-stage.left";
    let behind = dir.write(&format!("behind/{left}"), "a file\n");
    let other = dir.write(left, "a file\n");
    let shipped = fs::read_to_string(example("request.json")).expect("read the shipped request");
    let text = shipped.replace("\"dashboard\"", "\"link/../dashboard\"");
    let request = Request::read(&dir.write("request.json", &text)).expect("the request reads");
    act(&dir, &install_instruction(&request, 1), "install").expect("the install passes");
    let lock = dir.path().join("behind/dashboard/dashboard.lock");
    assert!(lock.exists(), "the lock stands in the target");
    assert!(!behind.exists(), "the target's stage file stays");
    assert!(other.exists(), "another directory's stage file is gone");
}

/// A last line with no newline is another writer's whole line, whatever it holds: one that ends
/// with another request's marker and is a prefix of this request's line stays whole, and both
/// verifiers pass (the second review round, C3, and the hosted reviewer's run). Rejects an
/// applier that completes a last line in place as a cut append.
#[test]
fn a_last_line_with_no_newline_that_is_a_prefix_of_the_line_stays_whole() {
    let (dir, _) = shipped_request();
    let seeds = [
        (
            "beta",
            "Show the queue",
            "alpha",
            "Show the queue (request beta) in the sidebar",
        ),
        ("old", "foo", "new", "foo (request old) bar"),
    ];
    for (other, earlier, id, change) in seeds {
        let tail = format!("- {earlier} (request {other})");
        dir.write("dashboard/dashboard.md", &format!("{DASHBOARD}{tail}"));
        let (other, request) = (
            request_with(&dir, other, earlier),
            request_with(&dir, id, change),
        );
        act(&dir, &applier_instruction(&request, 1), id).expect("the applier passes");
        let line = format!("- {change} (request {id})");
        assert_eq!(dashboard(&dir), format!("{DASHBOARD}{tail}\n{line}\n"));
        verify(&dir, &other).expect("the other request's verifier passes");
        verify(&dir, &request).expect("the verifier passes");
    }
}

/// A change of 190,000 bytes, inside the request's bound and above the bound of one argument, on
/// a dashboard whose last line has no newline is written whole, on a line of its own, and the
/// dashboard keeps its mode (the second review round, C3). Rejects a line passed as one argument
/// of a program, which the bound of an argument stops, and a staged file left with `mktemp`'s
/// mode.
#[test]
fn a_change_longer_than_an_argument_is_written_whole() {
    let (dir, _) = shipped_request();
    let change = "x".repeat(190_000);
    let request = request_with(&dir, "long", &change);
    let path = dir.write("dashboard/dashboard.md", "# Dashboard");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).expect("set the mode");
    act(&dir, &applier_instruction(&request, 1), "apply").expect("the applier passes");
    let line = format!("- {change} (request long)");
    assert_eq!(dashboard(&dir), format!("# Dashboard\n{line}\n"));
    let mode = fs::metadata(&path)
        .expect("the dashboard stands")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o640);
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
    let instruction = applier_instruction(&request, 1);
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

/// Appliers of many requests at once on one dashboard each add their line: none fails and every
/// line stands. Rejects an applier that takes no lock, whose rename drops a line that another
/// applier wrote between its read of the dashboard and its rename: with the example's applier
/// and its `flock` taken out, the case failed in each of 10 runs.
#[test]
fn appliers_at_once_on_one_dashboard_each_add_their_line() {
    let (dir, _) = shipped_request();
    let text = fs::read_to_string(example("request.json")).expect("read the shipped request");
    let appliers: Vec<_> = (0..32)
        .map(|n| {
            let id = format!("at-once-{n}");
            let file = dir.path().join(format!("{id}.json"));
            fs::write(&file, text.replace("dashboard-update-1", &id)).expect("write a request");
            let request = Request::read(&file).expect("the request reads");
            let stage = dir.path().join(format!("apply-{n}"));
            std::thread::spawn(move || {
                run(
                    &script(&example("apply.sh")),
                    &applier_instruction(&request, 1),
                    &stage,
                )
            })
        })
        .collect();
    for (n, applier) in appliers.into_iter().enumerate() {
        applier
            .join()
            .expect("the applier returns")
            .expect("the applier passes");
        let line =
            format!("- Show the count of builds that passed this week (request at-once-{n})\n");
        assert_eq!(dashboard(&dir).matches(&line).count(), 1, "{n}");
    }
    assert!(dashboard(&dir).starts_with(DASHBOARD));
}

#[test]
fn a_failed_read_of_the_last_byte_leaves_the_dashboard_as_it_was() {
    let (dir, request) = shipped_request();
    dir.write("dashboard/dashboard.md", "# Dashboard");
    let bin = stub(&dir, "tail", "#!/bin/sh\nexit 1\n");
    let failure = failure(run(
        &script_with(&bin, &[], &example("apply.sh")),
        &applier_instruction(&request, 1),
        &dir.path().join("apply"),
    ));
    assert_eq!(failure.status.code(), Some(1));
    assert!(!failure.evidence.exists());
    assert_eq!(dashboard(&dir), "# Dashboard");
}

/// A failed look at the stored version fails the applier with nothing written: behind an install
/// of 2, an application under 1 whose read of the stored file fails ends at status 1, not 3, with
/// no evidence, and the dashboard and `2` stand (panel round 2, C34); so does an application under
/// 3 whose look at the stored file's length fails. Rejects a failed look read as version 0, which
/// admits the application, stores 1 and appends its line, and a length that was not found taken
/// for one inside the bound, which reads the file, stores 3 and appends its line.
#[test]
fn a_failed_look_at_the_stored_version_fails_with_nothing_written() {
    for (program, version) in [("cat", 1), ("stat", 3)] {
        let (dir, request) = shipped_request();
        act(&dir, &install_instruction(&request, 2), "install").expect("the install passes");
        let bin = stub(&dir, program, "#!/bin/sh\nexit 1\n");
        let failed = failure(run(
            &script_with(&bin, &[], &example("apply.sh")),
            &applier_instruction(&request, version),
            &dir.path().join("apply"),
        ));
        assert_eq!(failed.status.code(), Some(1), "{program}");
        assert!(!failed.evidence.exists(), "{program}");
        assert_eq!(dashboard(&dir), DASHBOARD, "{program}");
        assert_eq!(
            stored(&dir, request.id()).as_deref(),
            Some("2\n"),
            "{program}"
        );
    }
}

/// An entry at the stored version's name that no applier lays, a directory, a named pipe with no
/// writer, a link to a file that holds `2` and a file of 20 bytes, `2` with 19 line ends, ends an
/// application under 3 at status 1 inside the 10 seconds that `timeout` gives it, with no evidence
/// and the target as it was but for the lock. Rejects a read that waits for the pipe's writer, one
/// through a link and one with no bound (pull request 178, round C43).
#[test]
fn a_stored_version_in_no_plain_file_of_its_length_fails_with_nothing_written() {
    let lays = [
        "mkdir \"$0\"",
        "mkfifo \"$0\"",
        "echo 2 >../kept; ln -s ../kept \"$0\"",
        "printf '2%019d' 0 | tr 0 '\\n' >\"$0\"",
    ];
    for lay in lays {
        let (dir, request) = shipped_request();
        let name = format!("{}.authority", request.id());
        let laid = std::process::Command::new("sh")
            .args(["-c", lay, &name])
            .current_dir(dir.path().join("dashboard"))
            .status();
        assert!(laid.expect("run sh").success(), "{lay}");
        let mut command = vec!["timeout".into(), "10".into()];
        command.extend(script(&example("apply.sh")));
        let instruction = applier_instruction(&request, 3);
        let failed = failure(run(&command, &instruction, &dir.path().join("apply")));
        assert_eq!(failed.status.code(), Some(1), "{lay}");
        assert!(!failed.evidence.exists(), "{lay}");
        assert_eq!(dashboard(&dir), DASHBOARD, "{lay}");
        assert_eq!(
            target_names(&dir),
            [name.as_str(), "dashboard.lock", "dashboard.md"],
            "{lay}"
        );
    }
}

/// A verifier that cannot make its copy of the dashboard whole judges nothing: over a dashboard
/// that holds the request's line, with a `cat` that writes none of it and fails, as over a full
/// file system, it ends at that status with no evidence and leaves no copy. Rejects a verifier
/// that goes on with a short copy, which states the change absent over a target that holds it
/// (pull request 35, round 1 C51).
#[test]
fn a_copy_that_cannot_be_made_whole_fails_the_verifier_with_no_evidence() {
    let (dir, request) = shipped_request();
    apply(&dir, &request, "apply").expect("the applier passes");
    let bin = stub(&dir, "cat", "#!/bin/sh\nexit 1\n");
    let copies = dir.path().join("copies");
    fs::create_dir(&copies).expect("create the copies' directory");
    let failed = failure(run(
        &script_with(&bin, &[("TMPDIR", &copies)], &example("verify.sh")),
        &verifier_instruction(&request),
        &dir.path().join("verify"),
    ));
    assert_eq!(failed.status.code(), Some(1));
    assert!(!failed.evidence.exists());
    assert_eq!(fs::read_dir(&copies).expect("list the copies").count(), 0);
}

/// A version that is no whole number admits nothing, as the applier's header states: an
/// instruction whose version holds a letter, a sign or 19 digits ends at status 2 with no
/// evidence, and over a stored version that is no whole number, as no run of the applier leaves
/// it, an application and an install end at status 1 with no evidence; the dashboard's bytes and
/// what is stored stand as they were. A version of 18 digits, the most one has, is admitted and
/// stored, and the one below it is then refused at status 3. Rejects a compare that fails open on
/// a value it cannot read, which makes the change under no version, a stored value read as 0, and
/// a bound one digit short, which refuses a version the contract admits.
#[test]
fn a_version_that_is_no_whole_number_admits_nothing() {
    let (dir, request) = shipped_request();
    let id = request.id();
    let stated = applier_instruction(&request, 1);
    for version in ["1x", "-1", "1000000000000000000"] {
        let item = format!("- authority: {version}\n");
        let instruction = stated.replace("- authority: 1\n", &item);
        assert!(instruction.contains(&item), "{instruction}");
        let refused = failure(act(&dir, &instruction, "stated"));
        assert_eq!(refused.status.code(), Some(2), "{version}");
        assert!(!refused.evidence.exists(), "{version}");
        assert_eq!(dashboard(&dir), DASHBOARD, "{version}");
        assert_eq!(stored(&dir, id), None, "{version}");
    }
    let (most, below) = (999_999_999_999_999_999, 999_999_999_999_999_998);
    let other = other_request(&dir, "dashboard-update-2");
    act(&dir, &install_instruction(&other, most), "most").expect("the install passes");
    assert_eq!(stored(&dir, other.id()), Some(format!("{most}\n")));
    let refused = failure(act(&dir, &install_instruction(&other, below), "below"));
    assert_eq!(refused.status.code(), Some(3), "{below}");
    assert_eq!(stored(&dir, other.id()), Some(format!("{most}\n")));
    dir.write(&format!("dashboard/{id}.authority"), "two\n");
    for instruction in [stated, install_instruction(&request, 1)] {
        let failed = failure(act(&dir, &instruction, "stored"));
        assert_eq!(failed.status.code(), Some(1), "{instruction}");
        assert!(!failed.evidence.exists(), "{instruction}");
        assert_eq!(dashboard(&dir), DASHBOARD);
        assert_eq!(stored(&dir, id).as_deref(), Some("two\n"));
    }
}

/// A stored version that is not one to eighteen digits and one line feed, byte for byte, admits
/// nothing (issue 413). The store `1234` and its line feed is cut at each of its five proper
/// prefixes, the one that lacks only the line feed and the empty one among them; beside them
/// stand that line with a second line behind it, and `12` with a NUL byte ahead of its line feed.
/// Over each, an application and an install under 1233, which is above `1`, `12` and `123` and
/// below the whole number, end at status 1 with no evidence and one line that names the store,
/// and the store's bytes, the dashboard and the target's names stand as they were but for the
/// lock. The control is the whole line: 1233 is refused at status 3, and 1234 and 1235 are
/// admitted. Rejects a read that drops the store's last byte, as a command substitution does,
/// which takes the cut `1`, `12` and `123` for versions below 1233, makes the change and stores
/// 1233 over a target that admitted 1234, and a read that drops a NUL byte, which reads 12.
#[test]
fn a_stored_version_that_was_cut_short_admits_nothing() {
    let whole = "1234\n";
    let name = "dashboard-update-1.authority";
    let cut = [1, 2, 3, 4, 0].map(|end| (&whole[..end], "is not one line with its line feed"));
    let odd = [
        ("1234\n5\n", "is not one line with its line feed"),
        ("12\0\n", "is no whole number: 12^@"),
    ];
    for (held, line) in cut.into_iter().chain(odd) {
        let (dir, request) = shipped_request();
        let store = dir.write(&format!("dashboard/{name}"), held);
        let said = format!("apply.sh: the stored version at {} {line}", store.display());
        for instruction in [
            applier_instruction(&request, 1233),
            install_instruction(&request, 1233),
        ] {
            let refused = failure(act(&dir, &instruction, "cut"));
            assert_eq!(refused.status.code(), Some(1), "{held:?}");
            assert!(!refused.evidence.exists(), "{held:?}");
            assert_eq!(refused.output, said, "{held:?}");
            assert_eq!(stored(&dir, request.id()).as_deref(), Some(held));
            assert_eq!(dashboard(&dir), DASHBOARD, "{held:?}");
            assert_eq!(target_names(&dir), [name, "dashboard.lock", "dashboard.md"]);
        }
    }
    let (dir, request) = shipped_request();
    dir.write(&format!("dashboard/{name}"), whole);
    let lower = failure(act(&dir, &install_instruction(&request, 1233), "lower"));
    assert_eq!(lower.status.code(), Some(3));
    assert_eq!(stored(&dir, request.id()).as_deref(), Some(whole));
    for (version, stage) in [(1234, "equal"), (1235, "higher")] {
        act(&dir, &install_instruction(&request, version), stage).expect("the install passes");
        assert_eq!(stored(&dir, request.id()), Some(format!("{version}\n")));
    }
}

/// The stored version is read by its file's own path, and a listing of the target only holds that
/// none stands (the second review round, C1 and C2). A stored file that the path finds while the
/// listing leaves its spelling out, as a target that folds case lists another spelling, is read,
/// and a lower version is refused with nothing written; a listing that prints a name and ends at 2
/// ends the applier at 1 with nothing written; a name in the target that holds a line break and
/// the stored file's name reads as no stored version under a caller's `QUOTING_STYLE=literal`.
/// Rejects the look by a listing alone, which reads 0 and stores 1 over 2, a listing's status left
/// unread, and a listing of one raw name a line.
#[test]
fn the_stored_version_is_read_by_its_path_and_a_listing_only_holds_that_none_stands() {
    let (dir, a) = shipped_request();
    act(&dir, &install_instruction(&a, 2), "install").expect("the install passes");
    let spelled = "#!/bin/sh\nprintf 'DASHBOARD-UPDATE-1.authority\\ndashboard.md\\n'\n";
    let command = standing_in(&dir, "spelled-bin", &[("ls", spelled)], &[]);
    let refused = failure(run(
        &command,
        &applier_instruction(&a, 1),
        &dir.path().join("a"),
    ));
    assert_eq!(refused.status.code(), Some(3));
    assert_eq!(dashboard(&dir), DASHBOARD);
    assert_eq!(stored(&dir, a.id()).as_deref(), Some("2\n"));

    let b = other_request(&dir, "dashboard-update-2");
    let partial = "#!/bin/sh\necho dashboard.md\nexit 2\n";
    let command = standing_in(&dir, "partial-bin", &[("ls", partial)], &[]);
    let failed = failure(run(
        &command,
        &applier_instruction(&b, 1),
        &dir.path().join("b"),
    ));
    assert_eq!(failed.status.code(), Some(1));
    assert!(!failed.evidence.exists());
    assert_eq!(
        (dashboard(&dir), stored(&dir, b.id())),
        (DASHBOARD.to_owned(), None)
    );

    dir.write("dashboard/notes\ndashboard-update-2.authority", "a note\n");
    let literal = [("QUOTING_STYLE", Path::new("literal"))];
    let command = script_with(&dir.path().join("none"), &literal, &example("apply.sh"));
    let install = install_instruction(&b, 2);
    run(&command, &install, &dir.path().join("b-install")).expect("the install passes");
    assert_eq!(stored(&dir, b.id()).as_deref(), Some("2\n"));
    let refused = failure(act(&dir, &applier_instruction(&b, 1), "b-former"));
    assert_eq!(refused.status.code(), Some(3));
}

/// An instruction with no list, and one that lacks any one of its script's items, is refused:
/// the applier's request, target and version, the verifier's request, target and change. A
/// script that refused only where all of them are missing would go on with an empty value.
#[test]
fn the_scripts_refuse_an_instruction_that_names_no_request() {
    let (dir, _) = shipped_request();
    let request = "- request: dashboard-update-1".to_owned();
    let target = format!("- target: {}", dir.path().join("dashboard").display());
    let change = "- change: Show the count of builds that passed this week".to_owned();
    let scripts = [
        (
            "apply.sh",
            [request.clone(), target.clone(), "- authority: 1".to_owned()],
        ),
        ("verify.sh", [request, target, change]),
    ];
    for (name, items) in &scripts {
        let mut instructions = vec!["# Apply the change\n\nThe list is missing.\n".to_owned()];
        for missing in items {
            let kept: Vec<&str> = items
                .iter()
                .filter(|item| *item != missing)
                .map(String::as_str)
                .collect();
            instructions.push(format!("# Apply the change\n\n{}\n", kept.join("\n")));
        }
        for instruction in &instructions {
            let failure = failure(run(
                &script(&example(name)),
                instruction,
                &dir.path().join(name),
            ));
            assert_eq!(failure.status.code(), Some(2), "{name}: {instruction}");
            assert!(!failure.evidence.exists(), "{name}: {instruction}");
        }
    }
    assert_eq!(dashboard(&dir), DASHBOARD);
}

/// Each script takes the first item of each name, on a last line with no line break as well, and
/// takes no value from its environment. Rejects a script that takes a name's last item, which
/// would act on the second target; one that passes over a last line with no line break, which
/// would find no version or no change; and one that takes a value its environment holds for an
/// item of the instruction, which would act on that value.
#[test]
fn the_scripts_read_the_first_item_of_each_name_from_the_instruction_alone() {
    let (dir, _) = shipped_request();
    let target = dir.path().join("dashboard");
    let elsewhere = dir.path().join("elsewhere");
    let other = Path::new("other");
    let held = [
        ("id", other),
        ("target", elsewhere.as_path()),
        ("change", other),
        ("authority", other),
    ];
    let first = format!("- request: first-1\n- target: {}", target.display());
    let second = format!("- request: second-2\n- target: {}", elsewhere.display());
    let scripts = [
        (
            "apply.sh",
            format!(
                "{first}\n- change: The first change\n{second}\n- change: Another\n- authority: 0"
            ),
        ),
        (
            "verify.sh",
            format!("{first}\n{second}\n- change: The first change"),
        ),
    ];
    for (name, instruction) in &scripts {
        let command = script_with(&dir.path().join("none"), &held, &example(name));
        run(&command, instruction, &dir.path().join(name))
            .unwrap_or_else(|error| panic!("{name}: {error}"));
    }
    assert_eq!(
        dashboard(&dir),
        format!("{DASHBOARD}- The first change (request first-1)\n")
    );
}

/// An item's value is the text behind its name to the line's end, as the line holds it. Rejects a
/// script that finds an item inside another item's value, which would act on that request or
/// target; one that trims a value's trailing blanks, which would write or expect another line;
/// and one that drops a carriage return, which would act on an instruction with CRLF line ends.
#[test]
fn the_scripts_take_an_items_value_as_its_line_holds_it() {
    let (dir, _) = shipped_request();
    let change = "- request: other-2, then - target: elsewhere \t ";
    let instruction = format!(
        "- change: {change}\n- request: first-1\n- target: {}\n- authority: 0\n",
        dir.path().join("dashboard").display()
    );
    let line = format!("{DASHBOARD}- {change} (request first-1)\n");
    for name in ["apply.sh", "verify.sh"] {
        run(
            &script(&example(name)),
            &instruction,
            &dir.path().join(name),
        )
        .unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(dashboard(&dir), line, "{name}");
    }
    // With the carriage return in each value, the applier refuses the id and the verifier finds
    // no dashboard; an empty instruction names nothing.
    let crlf = instruction.replace('\n', "\r\n");
    for (name, instruction, status) in [
        ("apply.sh", crlf.as_str(), 2),
        ("verify.sh", crlf.as_str(), 1),
        ("apply.sh", "", 2),
        ("verify.sh", "", 2),
    ] {
        let failed = failure(run(
            &script(&example(name)),
            instruction,
            &dir.path().join(name),
        ));
        assert_eq!(
            failed.status.code(),
            Some(status),
            "{name}: {instruction:?}"
        );
        assert_eq!(dashboard(&dir), line, "{name}: {instruction:?}");
    }
}

/// Each script reads an item's bytes alike under a UTF-8 locale and under C: a backslash stays,
/// and a line ends at its newline whatever byte stands ahead of it. Rejects a script whose `read`
/// takes no `-r`, which would write another change for the backslash inside one and join the next
/// line to a change that ends on one; and one that reads under its caller's locale, where bash
/// under UTF-8 joins the next line to one that ends on an unfinished character, here the first
/// byte of two.
#[test]
fn the_scripts_read_an_items_bytes_alike_in_each_locale() {
    let changes: [&[u8]; 3] = [br"Show C:\builds", br"Show the path \", b"Show the caf\xc3"];
    for (locale, change) in ["C.UTF-8", "C"]
        .into_iter()
        .flat_map(|locale| changes.map(|change| (locale, change)))
    {
        let (dir, _) = shipped_request();
        let behind = format!(
            "\n- request: first-1\n- target: {}\n- authority: 0\n",
            dir.path().join("dashboard").display()
        );
        let instruction = dir.path().join("instruction.md");
        fs::write(
            &instruction,
            [b"- change: ", change, behind.as_bytes()].concat(),
        )
        .expect("write the instruction");
        let expected = [DASHBOARD.as_bytes(), b"- ", change, b" (request first-1)\n"].concat();
        for name in ["apply.sh", "verify.sh"] {
            let held = [("LC_ALL", Path::new(locale))];
            let words = script_with(&dir.path().join("none"), &held, &example(name));
            // The runner takes an instruction of text alone, so the script starts directly.
            let ended = std::process::Command::new(&words[0])
                .args(&words[1..])
                .args([&instruction, &dir.path().join(name)])
                .output()
                .expect("start the script");
            let case = format!("{name}, {locale}, {}", change.escape_ascii());
            assert!(ended.status.success(), "{case}: {ended:?}");
            let read = fs::read(dir.path().join("dashboard/dashboard.md")).expect("read it");
            assert_eq!(
                read.escape_ascii().to_string(),
                expected.escape_ascii().to_string(),
                "{case}"
            );
        }
    }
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
        &applier_instruction(&request, 1),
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
/// Three directories laid by hand, the highest of them neither the first nor the last made, tell
/// it apart from the number of the listing's first or last entry, which leaves a free number
/// below the highest.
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
    for made in [7, 12, 9] {
        fs::create_dir(dir.path().join(format!("attempt-{made}"))).unwrap();
    }
    let evidence = run(&["cp"], "# Copy\n", dir.path()).expect("the run passes");
    assert_eq!(evidence, dir.path().join("attempt-13/evidence.md"));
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
    assert!(failure.log.is_absolute(), "{}", failure.log.display());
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

/// The run returns at its command's end while a process that the command left holds its output:
/// one of its group, and one that left the group by `setsid`, which the runner's signal does not
/// reach. The second runs on behind the run's return and writes to the attempt's log there. Rejects
/// a runner that waits for the end of the command's output.
#[test]
fn the_run_returns_when_the_command_ends_while_a_descendant_holds_its_output() {
    for leaves in ["", "setsid"] {
        let dir = TempDir::new();
        let gate = dir.path().join("gate");
        // The descendant's words: it says that it stands, waits for its gate and writes. The
        // leader waits until it stands, so one that leaves has left ahead of the leader's end.
        let waits = ": >\"$0.stands\"; i=0; \
                     while [ ! -e \"$0\" ] && [ $i -lt 200 ]; do sleep 0.05; i=$((i + 1)); done; \
                     echo behind";
        let script = format!(
            "{leaves} sh -c '{waits}' \"$0\" & \
             i=0; until [ -e \"$0.stands\" ]; do [ $i -lt 300 ] || exit 1; sleep 0.01; i=$((i + 1)); done; \
             printf 'Done.\\n' >\"$2\""
        );
        let command: [OsString; 4] = ["sh".into(), "-c".into(), script.into(), gate.clone().into()];
        let (sender, receiver) = mpsc::channel();
        let path = dir.path().to_path_buf();
        std::thread::spawn(move || sender.send(run(&command, "# Leave\n", &path)));
        let returned = receiver.recv_timeout(Duration::from_secs(5));
        fs::write(&gate, "").expect("release the descendant");
        let evidence = returned
            .expect("the run returns while the descendant runs")
            .expect("the run passes");
        if !leaves.is_empty() {
            let log = evidence.with_file_name("output.log");
            let began = Instant::now();
            while !fs::read_to_string(&log)
                .expect("read the log")
                .ends_with("\nbehind\n")
            {
                assert!(
                    began.elapsed() < Duration::from_secs(5),
                    "it did not run on"
                );
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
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

/// The window the runner reads for a failure is 16 KiB of the log's end: of 40 lines of 2,000
/// bytes with their ends, a failure carries at most that, the last 8 whole behind the part of
/// one. Rejects a runner that reads the log whole for its last 20 lines, 40,000 bytes.
#[test]
fn a_failure_carries_no_more_than_its_window_of_long_lines() {
    let dir = TempDir::new();
    let script =
        r#"awk 'BEGIN { for (i = 1; i <= 40; i++) printf "%02d%01997d\n", i, 0 }'; exit 3"#;
    let failure = failure(run(&words(script), "# Talk in long lines\n", dir.path()));
    assert!(failure.output.len() <= 16_384, "{}", failure.output.len());
    let lines: Vec<&str> = failure.output.lines().collect();
    assert_eq!(lines.len(), 9);
    let zeros = "0".repeat(1997);
    assert_eq!(lines[1], format!("33{zeros}"));
    assert_eq!(lines[8], format!("40{zeros}"));
}

/// The first line of an attempt's `output.log` is the runner's, with this process's id, which
/// starts the command, and its working directory, by hand; the command's output follows it whole.
/// A failure's last output is the command's alone: nothing for a silent command, both lines of
/// one that talks, and what is left behind a shell that truncates the log as it opens
/// `/dev/stderr`, which takes the runner's line with the rest. Rejects a runner that leaves its
/// line out, one whose failure carries it, and one that cuts the command's output by that
/// line's length.
#[test]
fn an_attempts_log_begins_with_the_runners_line_and_a_failure_carries_the_commands_alone() {
    let dir = TempDir::new();
    let first = format!(
        "the runner: the worker's process {}, in the working directory {}\n",
        std::process::id(),
        std::env::current_dir().unwrap().display()
    );
    let said = |failure: Failure| (fs::read_to_string(&failure.log).unwrap(), failure.output);
    let silent = said(failure(run(&words("exit 3"), "# Fail\n", dir.path())));
    assert_eq!(silent, (first.clone(), String::new()));
    let truncating = words("echo one; echo two >/dev/stderr; exit 3");
    let left = said(failure(run(&truncating, "# Fail\n", dir.path())));
    assert_eq!(left, ("two\n".to_owned(), "two".to_owned()));
    let talking = words("echo one; echo two >&2; exit 3");
    let talked = said(failure(run(&talking, "# Fail\n", dir.path())));
    assert_eq!(
        talked,
        (format!("{first}one\ntwo\n"), "one\ntwo".to_owned())
    );
}

/// Tells this test binary, run again as a child, the stage's directory of a run that it makes
/// from the working directory it was started in.
const MADE_CWD: &str = "FACTORY_RUNTIME_TEST_MADE_CWD";

/// The runner's line names its working directory with each control character escaped, so it
/// stays the log's first line: a child that works in a directory whose name holds a line feed
/// and an escape runs a silent command, and its log is that one line, written here by hand with
/// the child's process id. Rejects a line that names the directory as it stands, whose line
/// feed ends the runner's line early and opens a second one in the log.
#[test]
fn the_runners_line_names_a_working_directory_with_its_control_characters_escaped() {
    if let Some(stage) = std::env::var_os(MADE_CWD) {
        let _ = run(&words("exit 3"), "# Fail\n", Path::new(&stage));
        std::process::exit(3);
    }
    let dir = TempDir::new();
    // The kernel names a working directory by its resolved path.
    let root = fs::canonicalize(dir.path()).expect("resolve the case's directory");
    let cwd = root.join("a\nb\u{1b}c");
    fs::create_dir(&cwd).expect("make the working directory");
    let stage = root.join("stage");
    let mut child = std::process::Command::new(std::env::current_exe().expect("this test binary"))
        .args([
            "--exact",
            "the_runners_line_names_a_working_directory_with_its_control_characters_escaped",
        ])
        .env(MADE_CWD, &stage)
        .current_dir(&cwd)
        .stdout(std::process::Stdio::null())
        .spawn()
        .expect("run this test again as a child");
    let pid = child.id();
    let status = child.wait().expect("wait for the child");
    assert_eq!(status.code(), Some(3), "the child ended with {status}");
    let log = fs::read_to_string(stage.join("attempt-1/output.log")).expect("read the log");
    let first = format!(
        "the runner: the worker's process {pid}, in the working directory {}/a\\nb\\u{{1b}}c\n",
        root.display()
    );
    assert_eq!(log, first);
}

/// A command that cannot start ends with its reason: one with no word reaches no start and lays
/// nothing, and reads `the process cannot start: the command holds no word`, as ahead of issue
/// 296, which moved those words from the error's display into the error; a program that does not
/// stand leaves in the attempt's output log, behind the
/// runner's first line, one with the program and the cause, and no argument; its error's text
/// names the program and that log (issue 296). A directory that
/// cannot be made is a system error
/// ahead of the start. Rejects a run that cannot start read as a refused write, which the
/// application tries again, a log that holds no reason (issue 58's line on a command that did
/// not start), and a command with no word that reads as no run that cannot start.
#[test]
fn a_run_that_cannot_start_keeps_its_reason_in_its_log() {
    let dir = TempDir::new();
    let empty: [&str; 0] = [];
    let wordless = run(&empty, "# Nothing\n", dir.path()).expect_err("a command with no word");
    assert!(matches!(wordless, RunError::Unstartable(_)), "{wordless:?}");
    let told = "the process cannot start: the command holds no word";
    assert_eq!(wordless.to_string(), told);
    // A command with no word reaches no start, and leaves no attempt.
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    let missing = dir.path().join("no-such-program");
    let command = [missing.as_os_str(), OsStr::new("--an-argument")];
    let ended = run(&command, "# Nothing\n", &dir.path().join("stage"));
    let ended = ended.expect_err("a run that cannot start");
    let named = format!(
        "the program {} cannot start: No such file or directory (os error 2); its output stands in \
         {}/stage/attempt-1/output.log",
        missing.display(),
        dir.path().display()
    );
    assert_eq!(ended.to_string(), named);
    match ended {
        RunError::Unstartable(error) => assert_eq!(error.kind(), std::io::ErrorKind::NotFound),
        other => panic!("expected a run that cannot start, found {other:?}"),
    }
    // No process wrote the attempt's output, so the runner wrote there the program and the
    // cause, and no argument. Rejects a runner that leaves the output empty.
    let said = fs::read_to_string(dir.path().join("stage/attempt-1/output.log")).unwrap();
    let told = format!(
        "the runner did not start {}: No such file or directory (os error 2)\n",
        missing.display()
    );
    let behind_the_first = said.split_once('\n').map(|(_, rest)| rest);
    assert_eq!(behind_the_first, Some(told.as_str()));
    assert!(matches!(
        run(&["true"], "# Nothing\n", Path::new("")),
        Err(RunError::Io(_))
    ));
}

/// The error of a program whose name no file system takes, 60,001 bytes here, holds the name's
/// first 1,024 bytes at most, whole characters alone: the `/` and 511 of its two-byte letters,
/// 1,023 bytes, by hand, and of a name of one-byte letters, 30,001 bytes, the `/` and 1,023 of
/// them, the 1,024 bytes whole. The attempt's log holds the name whole. Rejects a message that
/// carries the whole word, which each failed attempt adds to the update's history (issue 296's
/// review, the two findings at high), a cut inside a character, and a bound one byte short.
#[test]
fn a_program_with_a_name_past_the_bound_is_named_by_its_first_bytes() {
    for (letter, kept) in [("é", 511), ("a", 1_023)] {
        let dir = TempDir::new();
        let program = format!("/{}", letter.repeat(30_000));
        let ended = run(&[&program], "# Nothing\n", dir.path());
        let told = format!(
            "the program /{} cannot start: File name too long (os error 36); its output stands in \
             {}/attempt-1/output.log",
            letter.repeat(kept),
            dir.path().display()
        );
        assert_eq!(ended.expect_err("no such program").to_string(), told);
        let log = fs::read_to_string(dir.path().join("attempt-1/output.log")).unwrap();
        let line =
            format!("the runner did not start {program}: File name too long (os error 36)\n");
        assert!(log.ends_with(&line), "{} bytes of log", log.len());
    }
}

/// The bytes of an entry that a party other than the runner lays in an attempt's directory.
const LAID: &str = "laid by another party\n";

/// Tells this test binary, run again as a child, the directory of the one run that it makes.
const MADE_STOPPED: &str = "FACTORY_RUNTIME_TEST_MADE_STOPPED";

/// Tells that child the name of the entry that the case lays in its run's attempt.
const LAID_AT: &str = "FACTORY_RUNTIME_TEST_LAID_AT";

/// The directory `named` to a child of the case below, where its name holds the process id
/// `parent` between dashes, as the `TempDir` of the case that started the child does. So a
/// variable that a caller's environment left names no directory to this binary.
fn handed(named: Option<OsString>, parent: u32) -> Option<PathBuf> {
    let (dir, parent) = (PathBuf::from(named?), parent.to_string());
    let name = dir.file_name()?.to_str()?;
    name.split('-').any(|part| part == parent).then_some(dir)
}

/// Has the kernel stop this process behind the next entry that any party makes in `dir`, with
/// SIGSTOP to this thread: a directory's notification (`F_NOTIFY`) is a signal that the kernel
/// sends within the call that makes the entry, here SIGSTOP (`F_SETSIG`) to the thread that
/// asks (`F_SETOWN_EX`). Where this thread makes that entry and no other party writes in `dir`,
/// as in the run of the case below, it takes the signal at its call's return, ahead of its next
/// step. It holds for one entry, and for as long as the handle it returns stays open.
fn stopped_behind_a_making(dir: &Path) -> fs::File {
    extern "C" {
        // The declaration of the C library.
        fn fcntl(fd: i32, command: i32, ...) -> i32;
    }
    // The numbers of Linux's `fcntl.h`, on arm64 and amd64 alike.
    const F_SETSIG: i32 = 10;
    const F_SETOWN_EX: i32 = 15;
    const F_NOTIFY: i32 = 1026;
    const DN_CREATE: i32 = 4;
    let watched = fs::File::open(dir).expect("open the run's directory");
    let fd = std::os::fd::AsRawFd::as_raw_fd(&watched);
    // An owner (`f_owner_ex`): its kind, 0 for a thread, and that thread's id.
    let thread = [0, Pid::as_raw(Some(rustix::thread::gettid()))];
    // SAFETY: on Linux arm64 and amd64 the first and the third command take a C `int`, as
    // handed, and the second a pointer to an `f_owner_ex`, two C `int`s that `thread` lays out
    // in its order, which the kernel copies within the call. `fd` is open for all three.
    let set = unsafe {
        fcntl(fd, F_SETSIG, Signal::STOP.as_raw()) == 0
            && fcntl(fd, F_SETOWN_EX, thread.as_ptr()) == 0
            && fcntl(fd, F_NOTIFY, DN_CREATE) == 0
    };
    let error = std::io::Error::last_os_error();
    assert!(set, "the directory's notification: {error}");
    watched
}

/// An entry that the runner did not make, laid at `output.log` or at `instruction.md` of an
/// attempt's directory between the runner's making of that directory and its own creation of
/// that name, stands behind the refused run with its bytes, and the directory with it: the
/// runner removes the names it made alone. The run is a child's, which the kernel stops behind
/// its making of the directory, and the entry is laid while it is stopped. The error names the
/// entry's path (issue 296). Rejects a runner that removes both names and the directory behind
/// each refused creation, as `unmake` did ahead of this case, and one that tells the refusal by
/// the system's words alone.
#[test]
fn an_entry_the_runner_did_not_make_stands_behind_its_refused_making() {
    let parent = std::os::unix::process::parent_id();
    if let Some(dir) = handed(std::env::var_os(MADE_STOPPED), parent) {
        // The child ends with the case that started it, also while it stands stopped. A parent
        // that ended ahead of this setting sends no signal, so it is looked for again behind it.
        set_parent_process_death_signal(Some(Signal::KILL)).expect("tie the child to the case");
        assert_eq!(
            std::os::unix::process::parent_id(),
            parent,
            "the case ended"
        );
        let name = std::env::var(LAID_AT).expect("the name of the entry that the case lays");
        let entry = dir.join("attempt-1").join(&name);
        let _watched = stopped_behind_a_making(&dir);
        match run(&[dir.join("no-such-program")], "# Nothing\n", &dir) {
            Err(RunError::Io(error)) => {
                assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists, "{name}");
                let told = format!("{}: File exists (os error 17)", entry.display());
                assert_eq!(error.to_string(), told);
            }
            other => panic!("expected a refused making, found {other:?}"),
        }
        return;
    }
    // A directory of another process is none of a child's, also where its id begins with the
    // parent's: process 42 takes no directory of process 420.
    let own = |name: &str| handed(Some(name.into()), 42).is_some();
    assert!(own("/a/factory-runtime-test-42-0") && !own("/a/factory-runtime-test-420-0"));
    for name in ["output.log", "instruction.md"] {
        use std::io::Write;
        let dir = TempDir::new();
        let own = handed(Some(dir.path().into()), std::process::id());
        assert!(own.is_some(), "{}: no process id", dir.path().display());
        let child = std::process::Command::new(std::env::current_exe().expect("this binary"))
            .args([
                "--exact",
                "an_entry_the_runner_did_not_make_stands_behind_its_refused_making",
            ])
            .env(MADE_STOPPED, dir.path())
            .env(LAID_AT, name)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("run this test again as a child");
        let pid = Pid::from_child(&child);
        // The child's stop by the notification's signal, or its end where it made no directory:
        // neither reads its status.
        let halts = WaitIdOptions::STOPPED | WaitIdOptions::EXITED | WaitIdOptions::NOWAIT;
        let halted = loop {
            match waitid(WaitId::Pid(pid), halts) {
                Err(rustix::io::Errno::INTR) => {}
                halted => break halted,
            }
        };
        let by = Some(Signal::STOP.as_raw());
        let stopped = matches!(&halted, Ok(Some(halt)) if halt.stopping_signal() == by);
        // No name of the runner's stands yet, so each creation here comes ahead of its own.
        let laid = fs::File::create_new(dir.path().join("attempt-1").join(name))
            .and_then(|mut entry| entry.write_all(LAID.as_bytes()));
        // The child goes on from that stop alone, and with the entry laid. Any other child that
        // still stands is ended, so that the wait below returns: also one that a failed look left
        // unread, but for a look that found no child, whose id may by now be another process's.
        let signal = if stopped && laid.is_ok() {
            Signal::CONT
        } else {
            Signal::KILL
        };
        let gone = matches!(halted, Err(rustix::io::Errno::CHILD));
        let _ = (!gone).then(|| kill_process(pid, signal));
        let child = child.wait_with_output().expect("wait for the child");
        assert!(stopped, "{name}: no making stopped the child: {child:?}");
        laid.unwrap_or_else(|error| panic!("{name}: lay the entry: {error}"));
        assert!(child.status.success(), "{name}: the child's run: {child:?}");
        let attempt = dir.path().join("attempt-1");
        let left: Vec<_> = fs::read_dir(&attempt)
            .unwrap_or_else(|error| panic!("{name}: the attempt's directory: {error}"))
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(
            left,
            [name],
            "{name}: what stands in the attempt's directory"
        );
        assert_eq!(
            fs::read_to_string(attempt.join(name)).unwrap(),
            LAID,
            "{name}"
        );
    }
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

/// A dashboard that stands and cannot be read: the verifier writes its evidence, which states no
/// finding, and ends at status 1; ahead of ticket 71 it ended with no evidence. Passed over where
/// the mode binds nothing, as for root.
#[test]
fn verify_fails_with_evidence_over_a_dashboard_it_cannot_read() {
    let (dir, request) = shipped_request();
    let target = dir.path().join("dashboard/dashboard.md");
    fs::set_permissions(&target, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read(&target).is_ok() {
        eprintln!("the dashboard reads under mode 000 here: case passed over");
        return;
    }
    let verified = failure(verify(&dir, &request));
    fs::set_permissions(&target, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(verified.status.code(), Some(1));
    assert!(
        verified.evidence_written,
        "no evidence: {}",
        verified.output
    );
    let evidence = fs::read_to_string(&verified.evidence).unwrap();
    assert!(evidence.contains("cannot be read"), "{evidence}");
    assert_eq!(dashboard(&dir), DASHBOARD);
}

/// The file in which the example's applier keeps the version it admitted for request `id`,
/// beside the dashboard, as the README states it.
fn stored(dir: &TempDir, id: &str) -> Option<String> {
    fs::read_to_string(dir.path().join(format!("dashboard/{id}.authority"))).ok()
}

/// The names that stand in the target directory of `dir`, in order.
fn target_names(dir: &TempDir) -> Vec<OsString> {
    let entries = fs::read_dir(dir.path().join("dashboard")).expect("list the target");
    let mut names: Vec<_> = entries
        .map(|entry| entry.expect("an entry").file_name())
        .collect();
    names.sort();
    names
}

/// Group 1, the refusal with no workflow in the path (the parent's D4), under versions 1 and 2
/// and under 9 and 10, which compare by their value: behind an install of the higher version,
/// which stores it and leaves the dashboard, an application under the lower one and an install of
/// the lower one each end at status 3 with evidence of both versions, and the dashboard's bytes,
/// the stored version and the names in the target stand as they were; an instruction with no
/// version ends at status 2 with no evidence; an application under the higher version makes the
/// change; and an application under the version above it, which finds the request's line, stores
/// its version and leaves the line once, and behind it one under the lower version is refused
/// over that line. Rejects an applier that only looks for the request's line, an install that
/// stores ahead of the compare, a check in the workflow alone, versions compared as text, which
/// admits 9 behind a stored 10, a refusal that leaves a file of its own in the target, and a
/// compare or a store that stands behind the look, which only a missing line reaches.
#[test]
fn an_application_under_a_former_version_is_refused_at_the_target() {
    for (former, installed) in [(1, 2), (9, 10)] {
        let (dir, request) = shipped_request();
        let id = request.id();
        let path = dir.path().join("dashboard/dashboard.md");
        let held = Some(format!("{installed}\n"));
        assert_eq!(stored(&dir, id), None);
        act(&dir, &install_instruction(&request, installed), "install")
            .expect("the install passes");
        assert_eq!(stored(&dir, id), held);
        assert_eq!(
            dashboard(&dir),
            DASHBOARD,
            "the install changed the dashboard"
        );
        let names = target_names(&dir);

        for instruction in [
            applier_instruction(&request, former),
            install_instruction(&request, former),
        ] {
            let refused = failure(act(&dir, &instruction, "former"));
            assert_eq!(refused.status.code(), Some(3), "{instruction}");
            let evidence = fs::read_to_string(&refused.evidence).expect("the refusal's evidence");
            for item in [
                format!("- stated: {former}\n"),
                format!("- stored: {installed}\n"),
            ] {
                assert!(evidence.contains(&item), "{evidence}");
            }
            assert_eq!(fs::read(&path).unwrap(), DASHBOARD.as_bytes());
            assert_eq!(stored(&dir, id), held);
            assert_eq!(target_names(&dir), names, "the refusal left a name");
        }

        let versioned = applier_instruction(&request, installed);
        let unversioned = versioned.replace(&format!("- authority: {installed}\n"), "");
        assert_ne!(unversioned, versioned);
        let none = failure(act(&dir, &unversioned, "apply"));
        assert_eq!(none.status.code(), Some(2));
        assert!(!none.evidence.exists());
        assert_eq!(fs::read(&path).unwrap(), DASHBOARD.as_bytes());

        act(&dir, &versioned, "apply").expect("the applier passes");
        assert_eq!(dashboard(&dir), format!("{DASHBOARD}{LINE}\n"));
        assert_eq!(stored(&dir, id), held);

        let next = applier_instruction(&request, installed + 1);
        act(&dir, &next, "apply").expect("the applier passes");
        let late = failure(act(&dir, &applier_instruction(&request, former), "late"));
        assert_eq!(late.status.code(), Some(3));
        assert_eq!(dashboard(&dir), format!("{DASHBOARD}{LINE}\n"));
        assert_eq!(stored(&dir, id), Some(format!("{}\n", installed + 1)));
    }
}

/// A second request of the shipped form on the same target, with the id `id`.
fn other_request(dir: &TempDir, id: &str) -> Request {
    request_with(dir, id, "Show the count of builds that passed this week")
}

/// A request of the shipped form on the same target, with the id `id` and the change `change`.
fn request_with(dir: &TempDir, id: &str, change: &str) -> Request {
    let shipped = fs::read_to_string(example("request.json")).expect("read the shipped request");
    let text = shipped.replace("\"dashboard-update-1\"", &format!("\"{id}\""));
    let text = text.replace("Show the count of builds that passed this week", change);
    Request::read(&dir.write(&format!("{id}.json"), &text)).expect("the request reads")
}

/// The line the shipped change adds for the request `id`.
fn line_of(id: &str) -> String {
    LINE.replace("dashboard-update-1", id)
}

/// Group 2, two requests on one target: request B under version 1 is admitted beside request A
/// at 2, and both lines stand, each request with its own stored version. Rejects one stored
/// version a target, which refuses B.
#[test]
fn a_request_under_version_1_is_admitted_beside_another_at_2() {
    let (dir, a) = shipped_request();
    let b = other_request(&dir, "dashboard-update-2");
    act(&dir, &install_instruction(&a, 2), "install").expect("the install passes");
    act(&dir, &applier_instruction(&a, 2), "apply").expect("the applier passes");
    act(&dir, &applier_instruction(&b, 1), "apply").expect("the applier passes");
    let both = format!("{DASHBOARD}{LINE}\n{}\n", line_of(b.id()));
    assert_eq!(dashboard(&dir), both);
    assert_eq!(stored(&dir, a.id()).as_deref(), Some("2\n"));
    assert_eq!(stored(&dir, b.id()).as_deref(), Some("1\n"));
}

/// The store writes no file it did not make: a caller's file at the name a fixed staging file
/// would take, `<id>.authority.new`, keeps its bytes through an install and a second one under
/// the same version (panel finding C1), and a directory at `<id>.authority` fails the install
/// with no evidence and holds nothing of it (C61). Rejects a fixed staging name that is
/// truncated and renamed, and a rename into a directory that stands at the stored name.
#[test]
fn the_store_writes_no_file_it_did_not_make() {
    let (dir, request) = shipped_request();
    let caller = dir.write("dashboard/dashboard-update-1.authority.new", "a result\n");
    for stage in ["install", "install-again"] {
        act(&dir, &install_instruction(&request, 2), stage).expect("the install passes");
    }
    assert_eq!(fs::read_to_string(&caller).unwrap(), "a result\n");
    assert_eq!(stored(&dir, request.id()).as_deref(), Some("2\n"));

    let b = other_request(&dir, "dashboard-update-2");
    let held = dir.path().join("dashboard/dashboard-update-2.authority");
    let real_mv = on_path("mv");
    let vars = [("HELD", held.as_path()), ("REAL_MV", real_mv.as_path())];
    let make_dir = "#!/bin/sh\nmkdir \"$HELD\"\nexec \"$REAL_MV\" \"$@\"\n";
    let command = standing_in(&dir, "dir-bin", &[("mv", make_dir)], &vars);
    let instruction = install_instruction(&b, 1);
    let failed = failure(run(&command, &instruction, &dir.path().join("install-b")));
    assert_ne!(failed.status.code(), Some(0));
    assert!(!failed.evidence.exists());
    assert_eq!(
        fs::read_dir(&held).unwrap().count(),
        0,
        "the version went into the directory"
    );
}

/// Each admitted run writes the version anew (panel finding C6): behind an install whose sync of
/// the stored version fails, an install under the same version publishes a file of its own at
/// the stored name, syncs that file and the target directory, and ends at status 0. Rejects an
/// equal-version run that skips its write and takes a later bare sync for the failed one, and
/// one that skips the sync of the file or of its name.
#[test]
fn an_install_behind_a_failed_sync_writes_the_version_anew() {
    use std::os::unix::fs::MetadataExt;
    let (dir, request) = shipped_request();
    let (failed_once, real_sync) = (dir.path().join("failed-once"), on_path("sync"));
    let synced = dir.path().join("synced");
    let vars = [
        ("FAILED", failed_once.as_path()),
        ("SYNCED", synced.as_path()),
        ("REAL_SYNC", real_sync.as_path()),
    ];
    let fail_once = "#!/bin/sh\n[ -e \"$FAILED\" ] || { : >\"$FAILED\"; exit 1; }\n\
                     echo \"$@\" >>\"$SYNCED\"\nexec \"$REAL_SYNC\" \"$@\"\n";
    let command = standing_in(&dir, "sync-bin", &[("sync", fail_once)], &vars);
    let instruction = install_instruction(&request, 2);
    let failed = failure(run(&command, &instruction, &dir.path().join("install")));
    assert_ne!(failed.status.code(), Some(0));
    let store = dir.path().join("dashboard/dashboard-update-1.authority");
    let first = fs::metadata(&store).expect("the first rename stands").ino();
    run(&command, &instruction, &dir.path().join("install-again")).expect("the second passes");
    let target = dir.path().join("dashboard");
    let named = format!("{} {}\n", store.display(), target.display());
    assert_eq!(
        fs::read_to_string(&synced).unwrap(),
        named,
        "the second install synced less"
    );
    assert_ne!(
        fs::metadata(&store).unwrap().ino(),
        first,
        "the second install wrote nothing"
    );
    assert_eq!(stored(&dir, request.id()).as_deref(), Some("2\n"));
}

/// The whole second `secs` seconds from now, a stand-in's bound.
fn bound(secs: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    (now.expect("a time behind 1970").as_secs() + secs).to_string()
}

/// The shipped applier with each stand-in of `stand_ins`, a name and a script, in a directory of
/// its own, `bin`, ahead of the search path, and with `vars` in its environment.
fn standing_in(
    dir: &TempDir,
    bin: &str,
    stand_ins: &[(&str, &str)],
    vars: &[(&str, &Path)],
) -> Vec<OsString> {
    let bin = dir.programs(bin);
    for (name, text) in stand_ins {
        let path = bin.join(name);
        write_through_a_child(&path, text);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("make it run");
    }
    script_with(&bin, vars, &example("apply.sh"))
}

/// A stand-in for `awk`, the applier's look at the dashboard: it runs the real `awk` and keeps its
/// answer, marks its look in `$LOOKS`, writes its parent's process id and its own to `$HOLDER`,
/// each with its start time behind it, the 22nd field of its record in `/proc`, and holds the applier between its look and its write until `$LOOKERS` looks stand or the
/// clock reaches the whole second `$BOUND`, the test's bound; then it gives the answer.
const LOOK: &str = "#!/bin/sh
held=$(\"$REAL_AWK\" \"$@\") || exit $?
: >\"$LOOKS/$$\"
echo \"$PPID $(cut -d' ' -f22 /proc/$PPID/stat) $$ $(cut -d' ' -f22 /proc/$$/stat)\" >\"$HOLDER\"
while [ \"$(ls \"$LOOKS\" | wc -l)\" -lt \"$LOOKERS\" ] && [ \"$(date +%s)\" -lt \"$BOUND\" ]; do
    sleep 0.05
done
printf '%s\\n' \"$held\"
";

/// The shipped applier with [`LOOK`], which waits for `lookers` looks or `secs` seconds, its
/// holder's ids written to `holder`.
fn looking(dir: &TempDir, lookers: usize, secs: u64, holder: &Path) -> Vec<OsString> {
    let looks = dir.path().join("looks");
    fs::create_dir_all(&looks).expect("create the looks' directory");
    let (lookers, bound) = (lookers.to_string(), bound(secs));
    let vars = [
        ("LOOKS", looks.as_path()),
        ("HOLDER", holder),
        ("LOOKERS", Path::new(&lookers)),
        ("BOUND", Path::new(&bound)),
        ("REAL_AWK", &on_path("awk")),
    ];
    standing_in(dir, "look-bin", &[("awk", LOOK)], &vars)
}

/// Group 3, appliers at once: eight appliers of each of two requests, one under version 1 and
/// one under 2, each held between its look and its write until all sixteen have looked, or to
/// the test's bound where the lock lets no other look. Each ends at status 0, each request's
/// line stands once, and each request holds its version. Rejects a check and an append in two
/// steps, and a rename with no lock: each appends its line. The sixteen runs start at one
/// moment, so a request's eight read their stage's directory side by side: rejects a runner that
/// takes an attempt's directory which another run just made.
#[test]
fn appliers_at_once_leave_each_requests_line_once() {
    let (dir, a) = shipped_request();
    let b = other_request(&dir, "dashboard-update-2");
    let command = looking(&dir, 16, 3, &dir.path().join("holder"));
    let start = Arc::new(Barrier::new(16));
    let appliers: Vec<_> = [(&a, 1), (&b, 2)]
        .into_iter()
        .flat_map(|(request, version)| [(request, version); 8])
        .map(|(request, version)| {
            let (command, stage) = (command.clone(), dir.path().join(request.id()));
            let instruction = applier_instruction(request, version);
            let start = start.clone();
            std::thread::spawn(move || {
                start.wait();
                run(&command, &instruction, &stage)
            })
        })
        .collect();
    for applier in appliers {
        let ended = applier.join().expect("an applier returns");
        ended.expect("each applier passes");
    }
    let text = dashboard(&dir);
    let mut added: Vec<&str> = text
        .strip_prefix(DASHBOARD)
        .expect("kept")
        .lines()
        .collect();
    added.sort_unstable();
    assert_eq!(added, [LINE.to_owned(), line_of(b.id())], "{text}");
    assert_eq!(stored(&dir, a.id()).as_deref(), Some("1\n"));
    assert_eq!(stored(&dir, b.id()).as_deref(), Some("2\n"));
}

/// Runs `command` on `instruction` in a thread, and returns how it ended where it ends inside
/// `secs` seconds.
fn ended_within(
    secs: u64,
    command: Vec<OsString>,
    instruction: String,
    stage: PathBuf,
) -> Result<Result<PathBuf, RunError>, mpsc::RecvTimeoutError> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(run(&command, &instruction, &stage));
    });
    receiver.recv_timeout(Duration::from_secs(secs))
}

/// Group 3, a killed holder: an applier under version 1 is killed, with the stand-in that holds
/// it at its look, while it holds the lock; an applier under version 2 started behind the kill
/// ends at status 0 inside 2 seconds, stores its version and makes its change. Rejects a lock
/// that a killed holder leaves, such as a directory made by `mkdir`, also one that a waiter
/// breaks behind a timeout of its own.
#[test]
fn an_applier_behind_the_kill_of_the_locks_holder_makes_its_change() {
    let (dir, request) = shipped_request();
    let holder = dir.path().join("holder");
    let command = looking(&dir, 2, 60, &holder);
    let instruction = applier_instruction(&request, 1);
    let stage = dir.path().join("held");
    let held = std::thread::spawn(move || run(&command, &instruction, &stage));
    wait_for(&holder);
    let ids = loop {
        let ids = fs::read_to_string(&holder).expect("read the holder's ids");
        if ids.ends_with('\n') {
            break ids;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let ids: Vec<&str> = ids.split_whitespace().collect();
    // The runner kills the group at the leader's end, so the second can be gone ahead of its
    // signal; the holder's own end below says that it was killed.
    for [pid, start] in ids.as_chunks().0 {
        let pid = pid.parse().ok().and_then(Pid::from_raw);
        let _ = signal_started(pid.expect("a process id"), start, Signal::KILL);
    }
    let killed = failure(held.join().expect("the killed run returns"));
    assert_eq!(killed.status.code(), None, "the holder ended by its signal");

    let (instruction, stage) = (applier_instruction(&request, 2), dir.path().join("apply"));
    let ended = ended_within(2, script(&example("apply.sh")), instruction, stage);
    ended
        .expect("the applier took the lock in time")
        .expect("the applier passes");
    assert_eq!(dashboard(&dir), format!("{DASHBOARD}{LINE}\n"));
    assert_eq!(stored(&dir, request.id()).as_deref(), Some("2\n"));
}

/// Stand-ins for a compare and a store at once: `mv` marks `$HELD` and holds the install between
/// its write of the new version and its rename until `$ARRIVED` stands or the clock reaches
/// `$BOUND`, and ends at status 7 with no rename where `$ARRIVED` never stood, so a run with no
/// contention fails (panel round 2, C60); then it holds the install until `$ENDED` stands or 1
/// second has passed; `flock` marks `$ARRIVED` ahead of the real `flock`.
const HOLD_STORE: &str = "#!/bin/sh
: >\"$HELD\"
while [ ! -e \"$ARRIVED\" ] && [ \"$(date +%s)\" -lt \"$BOUND\" ]; do
    sleep 0.05
done
[ -e \"$ARRIVED\" ] || exit 7
i=0
while [ ! -e \"$ENDED\" ] && [ $i -lt 20 ]; do
    sleep 0.05
    i=$((i + 1))
done
exec \"$REAL_MV\" \"$@\"
";
const ARRIVE: &str = "#!/bin/sh
: >\"$ARRIVED\"
exec \"$REAL_FLOCK\" \"$@\"
";

/// Group 3, a compare and a store at once: the install of version 2 is held between its write
/// and its rename of the stored version until an application under version 1 has reached the
/// lock, which is the mark its stand-in waits for twice. The install ends at status 0, and the
/// application at status 3 with the dashboard's bytes as they were and version 2 stored.
/// Rejects a compare or a store outside the lock: the application reads no version, stores 1
/// and appends its line.
#[test]
fn an_application_that_meets_an_install_at_the_lock_is_refused() {
    let (dir, request) = shipped_request();
    let (held, arrived) = (dir.path().join("held"), dir.path().join("arrived"));
    let bound = bound(5);
    let (real_mv, real_flock) = (on_path("mv"), on_path("flock"));
    let marks = [
        ("HELD", held.as_path()),
        ("ARRIVED", &arrived),
        ("ENDED", &arrived),
        ("BOUND", Path::new(&bound)),
    ];
    let vars = [&marks[..], &[("REAL_MV", real_mv.as_path())]].concat();
    let install = standing_in(&dir, "install-bin", &[("mv", HOLD_STORE)], &vars);
    let vars = [&marks[..], &[("REAL_FLOCK", real_flock.as_path())]].concat();
    let apply = standing_in(&dir, "apply-bin", &[("flock", ARRIVE)], &vars);

    let (instruction, stage) = (install_instruction(&request, 2), dir.path().join("install"));
    let installing = std::thread::spawn(move || run(&install, &instruction, &stage));
    wait_for(&held);
    let (instruction, stage) = (applier_instruction(&request, 1), dir.path().join("apply"));
    let ended = ended_within(10, apply, instruction, stage).expect("the application ended");
    installing
        .join()
        .expect("the install returns")
        .expect("the install passes");
    assert_eq!(failure(ended).status.code(), Some(3));
    assert_eq!(dashboard(&dir), DASHBOARD);
    assert_eq!(stored(&dir, request.id()).as_deref(), Some("2\n"));
}

/// Group 3, two installs at once: the install of version 3 is held between its write and its
/// rename of the stored version until the install of version 2 has reached the lock, and from
/// there until that install has ended, or for the case's one made delay of 1 second where the
/// lock keeps it out. The install of version 3 ends at status 0, and the install of version 2
/// at status 3 with version 3 stored. Rejects an install that takes the lock shared, which
/// reads no version, stores 2 and ends at status 0 beside the other, and an install that
/// compares with a version it read ahead of the lock, which stores 2 over 3.
#[test]
fn an_install_of_a_former_version_that_meets_an_install_at_the_lock_is_refused() {
    let (dir, request) = shipped_request();
    let (held, arrived) = (dir.path().join("held"), dir.path().join("arrived"));
    let ended = dir.path().join("ended");
    let bound = bound(5);
    let (real_mv, real_flock) = (on_path("mv"), on_path("flock"));
    let marks = [
        ("HELD", held.as_path()),
        ("ARRIVED", &arrived),
        ("ENDED", &ended),
        ("BOUND", Path::new(&bound)),
    ];
    let vars = [&marks[..], &[("REAL_MV", real_mv.as_path())]].concat();
    let install = standing_in(&dir, "install-bin", &[("mv", HOLD_STORE)], &vars);
    let vars = [&marks[..], &[("REAL_FLOCK", real_flock.as_path())]].concat();
    let former = standing_in(&dir, "former-bin", &[("flock", ARRIVE)], &vars);

    let (instruction, stage) = (install_instruction(&request, 3), dir.path().join("install"));
    let installing = std::thread::spawn(move || run(&install, &instruction, &stage));
    wait_for(&held);
    let (instruction, stage) = (install_instruction(&request, 2), dir.path().join("former"));
    let arriving = std::thread::spawn(move || {
        let ran = run(&former, &instruction, &stage);
        fs::write(ended, "").expect("mark the former install's end");
        ran
    });
    let installed = installing.join().expect("the install returns");
    installed.expect("the install passes");
    let refused = failure(arriving.join().expect("the former install returns"));
    assert_eq!(refused.status.code(), Some(3));
    assert_eq!(dashboard(&dir), DASHBOARD);
    assert_eq!(stored(&dir, request.id()).as_deref(), Some("3\n"));
}

/// A stand-in for an applier that another request's overlaps: `mv` marks `$HELD` and holds the
/// applier at its rename of the dashboard, behind its copy of it, until `$ARRIVED` stands, and
/// ends at status 7 with no rename where the clock reaches `$BOUND` first, so a run that nothing
/// overlapped fails; then it holds the applier until `$ENDED` stands or 1 second has passed.
const HOLD_RENAME: &str = "#!/bin/sh
case $* in *dashboard.md)
    : >\"$HELD\"
    while [ ! -e \"$ARRIVED\" ] && [ \"$(date +%s)\" -lt \"$BOUND\" ]; do
        sleep 0.05
    done
    [ -e \"$ARRIVED\" ] || exit 7
    i=0
    while [ ! -e \"$ENDED\" ] && [ $i -lt 20 ]; do
        sleep 0.05
        i=$((i + 1))
    done
    ;;
esac
exec \"$REAL_MV\" \"$@\"
";

/// Group 3, two requests at once (the parent's T1): an application of request A is held at its
/// rename of the dashboard, behind its copy of it, until an application of request B has reached
/// the lock, and from there until B has ended, or for the case's one made delay of 1 second
/// where the lock keeps B out. Both end at status 0, both lines stand, A's first, and each
/// request holds its version. Rejects a lock a request, and a copy or a rename outside the lock:
/// B writes its line and ends, and A's rename puts back the dashboard without it.
#[test]
fn overlapping_appliers_of_two_requests_leave_both_lines() {
    let (dir, a) = shipped_request();
    let b = other_request(&dir, "dashboard-update-2");
    let (held, arrived) = (dir.path().join("held"), dir.path().join("arrived"));
    let ended = dir.path().join("ended");
    let bound = bound(5);
    let (real_mv, real_flock) = (on_path("mv"), on_path("flock"));
    let marks = [
        ("HELD", held.as_path()),
        ("ARRIVED", &arrived),
        ("ENDED", &ended),
        ("BOUND", Path::new(&bound)),
    ];
    let vars = [&marks[..], &[("REAL_MV", real_mv.as_path())]].concat();
    let first = standing_in(&dir, "first-bin", &[("mv", HOLD_RENAME)], &vars);
    let vars = [&marks[..], &[("REAL_FLOCK", real_flock.as_path())]].concat();
    let second = standing_in(&dir, "second-bin", &[("flock", ARRIVE)], &vars);

    let (instruction, stage) = (applier_instruction(&a, 1), dir.path().join("a"));
    let holding = std::thread::spawn(move || run(&first, &instruction, &stage));
    wait_for(&held);
    let (instruction, stage) = (applier_instruction(&b, 1), dir.path().join("b"));
    let mark = ended.clone();
    let other = std::thread::spawn(move || {
        let ran = run(&second, &instruction, &stage);
        fs::write(mark, "").expect("mark the second application's end");
        ran
    });
    for applier in [holding, other] {
        let ran = applier.join().expect("an applier returns");
        ran.expect("each applier passes");
    }
    let both = format!("{DASHBOARD}{LINE}\n{}\n", line_of(b.id()));
    assert_eq!(dashboard(&dir), both);
    assert_eq!(stored(&dir, a.id()).as_deref(), Some("1\n"));
    assert_eq!(stored(&dir, b.id()).as_deref(), Some("1\n"));
}

/// A stand-in for the last step of a store: `sync` of the stored version marks `$HELD` and holds
/// the applier behind its check and its store, with the version renamed into place, until
/// `$ARRIVED` stands or the clock reaches `$BOUND`, and then for 0.2 seconds, in which the one
/// that arrived reaches its wait for the lock.
const HOLD_SYNC: &str = "#!/bin/sh
case $* in *.authority*)
    : >\"$HELD\"
    while [ ! -e \"$ARRIVED\" ] && [ \"$(date +%s)\" -lt \"$BOUND\" ]; do
        sleep 0.05
    done
    sleep 0.2
    ;;
esac
exec \"$REAL_SYNC\" \"$@\"
";

/// A stand-in for an application that comes late to a second taking of a lock: `flock` marks
/// `$TAKEN` at the first taking, lets a release through, and holds each later taking until
/// `$ENDED` stands or 1 second has passed. An applier that takes its lock once meets no hold.
const RETAKE: &str = "#!/bin/sh
case $* in *-u*) exec \"$REAL_FLOCK\" \"$@\" ;; esac
i=0
while [ -e \"$TAKEN\" ] && [ ! -e \"$ENDED\" ] && [ $i -lt 20 ]; do
    sleep 0.05
    i=$((i + 1))
done
: >\"$TAKEN\"
exec \"$REAL_FLOCK\" \"$@\"
";

/// Group 3, a check and a write at once: an application under version 1 is held at the sync of
/// its store, behind its check, until the install of version 2 has reached the lock and for the
/// case's first made delay of 0.2 seconds, and again at its rename of the dashboard until that
/// install has ended, or for the second made delay of 1 second where the lock keeps the
/// install out. Both end at status 0, and the dashboard as the install's end finds it holds
/// the line: the install returned behind the former holder's write. Rejects a store under one
/// lock and a write under another, such as a lock a request for the version beside the
/// target's for the dashboard, and a lock released behind the store and taken again for the
/// write: the install returns between the two, and the line is written behind it. An application
/// that takes a lock a second time is held there until the install has ended, or for 1 second,
/// so an applier whose install releases the lock and takes it again as well is rejected too,
/// where the application's quick second taking would keep that install waiting.
#[test]
fn an_install_that_meets_an_application_behind_its_check_returns_behind_its_write() {
    let (dir, request) = shipped_request();
    let (held, arrived) = (dir.path().join("held"), dir.path().join("arrived"));
    let ended = dir.path().join("ended");
    let bound = bound(5);
    let (real_mv, real_flock) = (on_path("mv"), on_path("flock"));
    let real_sync = on_path("sync");
    let marks = [
        ("HELD", held.as_path()),
        ("ARRIVED", &arrived),
        ("ENDED", &ended),
        ("BOUND", Path::new(&bound)),
    ];
    let taken = dir.path().join("taken");
    let reals = [
        ("REAL_MV", real_mv.as_path()),
        ("REAL_SYNC", &real_sync),
        ("REAL_FLOCK", &real_flock),
        ("TAKEN", &taken),
    ];
    let vars = [&marks[..], &reals[..]].concat();
    let stand_ins = [("sync", HOLD_SYNC), ("mv", HOLD_RENAME), ("flock", RETAKE)];
    let apply = standing_in(&dir, "apply-bin", &stand_ins, &vars);
    let vars = [&marks[..], &[("REAL_FLOCK", real_flock.as_path())]].concat();
    let install = standing_in(&dir, "install-bin", &[("flock", ARRIVE)], &vars);

    let (instruction, stage) = (applier_instruction(&request, 1), dir.path().join("apply"));
    let applying = std::thread::spawn(move || run(&apply, &instruction, &stage));
    wait_for(&held);
    let (instruction, stage) = (install_instruction(&request, 2), dir.path().join("install"));
    let target = dir.path().join("dashboard/dashboard.md");
    let installing = std::thread::spawn(move || {
        let ran = run(&install, &instruction, &stage);
        let found = fs::read_to_string(target).expect("read the target");
        fs::write(ended, "").expect("mark the install's end");
        (ran, found)
    });
    let applied = applying.join().expect("the application returns");
    applied.expect("the application passes");
    let (ran, found) = installing.join().expect("the install returns");
    ran.expect("the install passes");
    assert_eq!(found, format!("{DASHBOARD}{LINE}\n"));
    assert_eq!(stored(&dir, request.id()).as_deref(), Some("2\n"));
}

/// A stand-in for an applier that reaches the lock ahead of a hold of its own: `flock` marks
/// `$CAME` ahead of the real `flock`.
const COME: &str = "#!/bin/sh
: >\"$CAME\"
exec \"$REAL_FLOCK\" \"$@\"
";

/// Group 3, a lock that outlasts a replacement: an application of request A is held at its
/// rename of the dashboard until an application of request B under version 1 has reached the
/// lock; A replaces the dashboard and ends, and B, behind its check and its store, is held at
/// its own rename until the install of B's version 2 has reached the lock, and from there
/// until that install has ended, or for the case's one made delay of 1 second where the lock
/// keeps the install out. All three end at status 0, and the dashboard as the install's end
/// finds it holds both lines: the install returned behind B's write. Rejects a lock of a file
/// that an application replaces, such as the dashboard itself: B holds the lock of the file
/// that was, the install takes the lock of the file that is and returns while B is held, and
/// B's line is written behind it.
#[test]
fn an_install_that_meets_an_application_behind_a_replaced_dashboard_returns_behind_its_write() {
    let (dir, a) = shipped_request();
    let b = other_request(&dir, "dashboard-update-2");
    let mark = |name: &str| dir.path().join(name);
    let (held_a, came_b, held_b) = (mark("held-a"), mark("came-b"), mark("held-b"));
    let (arrived, ended) = (mark("arrived"), mark("ended"));
    let bound = bound(5);
    let (real_mv, real_flock) = (on_path("mv"), on_path("flock"));
    let reals = [
        ("REAL_MV", real_mv.as_path()),
        ("REAL_FLOCK", &real_flock),
        ("BOUND", Path::new(&bound)),
    ];
    // A goes on once B has come: its hold's two marks are B's one.
    let marks = [
        ("HELD", held_a.as_path()),
        ("ARRIVED", &came_b),
        ("ENDED", &came_b),
    ];
    let vars = [&marks[..], &reals[..]].concat();
    let first = standing_in(&dir, "a-bin", &[("mv", HOLD_RENAME)], &vars);
    let marks = [
        ("CAME", came_b.as_path()),
        ("HELD", &held_b),
        ("ARRIVED", &arrived),
        ("ENDED", &ended),
    ];
    let vars = [&marks[..], &reals[..]].concat();
    let stand_ins = [("flock", COME), ("mv", HOLD_RENAME)];
    let former = standing_in(&dir, "b-bin", &stand_ins, &vars);
    let vars = [&[("ARRIVED", arrived.as_path())], &reals[..]].concat();
    let install = standing_in(&dir, "install-bin", &[("flock", ARRIVE)], &vars);

    let (instruction, stage) = (applier_instruction(&a, 1), dir.path().join("a"));
    let replacing = std::thread::spawn(move || run(&first, &instruction, &stage));
    wait_for(&held_a);
    let (instruction, stage) = (applier_instruction(&b, 1), dir.path().join("b"));
    let applying = std::thread::spawn(move || run(&former, &instruction, &stage));
    wait_for(&held_b);
    let (instruction, stage) = (install_instruction(&b, 2), dir.path().join("install"));
    let target = dir.path().join("dashboard/dashboard.md");
    let installing = std::thread::spawn(move || {
        let ran = run(&install, &instruction, &stage);
        let found = fs::read_to_string(target).expect("read the target");
        fs::write(ended, "").expect("mark the install's end");
        (ran, found)
    });
    for applier in [replacing, applying] {
        let ran = applier.join().expect("an applier returns");
        ran.expect("each application passes");
    }
    let (ran, found) = installing.join().expect("the install returns");
    ran.expect("the install passes");
    let both = format!("{DASHBOARD}{LINE}\n{}\n", line_of(b.id()));
    assert_eq!(found, both);
    assert_eq!(stored(&dir, b.id()).as_deref(), Some("2\n"));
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
        (0o600, 0o700),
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
        ends(pid.trim(), name);
    }
    assert!(!dir.path().join("late").exists(), "the command ran on");
    assert!(!dir.path().join("stage/attempt-1/evidence.md").exists());
}

/// A stopped run reads as one in the error's text, with its limit in seconds to one decimal
/// place. Rejects the duration's own form, which for what is left of a limit runs to nanoseconds.
#[test]
fn a_stopped_run_names_its_limit() {
    let dir = TempDir::new();
    let limit = Duration::from_millis(100);
    let modes = (0o600, 0o700);
    let stopped = update::run(&words("sleep 3"), "# Hang\n", dir.path(), limit, modes)
        .expect_err("the run is stopped");
    assert_eq!(
        stopped.to_string(),
        "the process ran past its limit of 0.1 seconds and was stopped"
    );
}

/// The words of a member of a command's group in the cases of the leader's end, with the case's
/// directory as `$0`: it ignores the seven signals named, as which a stop could be sent, records its number and its start, waits for the case's gate, ten seconds at most,
/// and takes its next step. So none of the seven ends it inside the case.
const MEMBER: &str = "trap \"\" HUP INT QUIT USR1 USR2 ALRM TERM; \
    echo \"$$ $(cut -d\" \" -f22 /proc/$$/stat)\" >\"$0/member\"; i=0; \
    while [ ! -e \"$0/gate\" ] && [ $i -lt 200 ]; do sleep 0.05; i=$((i + 1)); done; \
    : >\"$0/late\"";

/// The words that run `script` by `sh` with the directory `dir` as its `$0`, whatever bytes it
/// holds, ahead of the runner's two words.
fn words_in(script: String, dir: &TempDir) -> [OsString; 4] {
    let dir = dir.path().into();
    ["sh".into(), "-c".into(), script.into(), dir]
}

/// A command that prints without end is stopped with its group once its output log passes
/// 16,777,216 bytes, the bound that the contract's part 5 states, well ahead of its limit of 5
/// seconds; the log stays as it was written, past the bound by what the command printed until the
/// runner's look. It prints 1 MiB at a time with a pause, so it fills no disk under a runner that
/// stops it at its limit alone, which this case rejects.
#[test]
fn a_command_that_prints_past_the_logs_bound_is_stopped_there() {
    let dir = TempDir::new();
    let script = format!(
        "echo $$ >'{marks}/command'; sleep 20 & echo $! >'{marks}/descendant'; \
         while :; do head -c 1048576 /dev/zero; sleep 0.01; done",
        marks = dir.path().display(),
    );
    let (stage, limit) = (dir.path().join("stage"), Duration::from_secs(5));
    let began = Instant::now();
    let stopped = update::run(&words(&script), "# Print\n", &stage, limit, (0o600, 0o700));
    let took = began.elapsed();

    let error = stopped.expect_err("the run is stopped");
    assert!(
        matches!(error, RunError::Overran { bound: 16_777_216 }),
        "{error:?} behind {took:?}"
    );
    assert_eq!(
        error.to_string(),
        "the process's output passed its bound of 16777216 bytes and it was stopped"
    );
    assert!(
        took < Duration::from_secs(2),
        "the run returned {took:?} behind its start"
    );
    let log = fs::metadata(stage.join("attempt-1/output.log")).expect("the log stands");
    assert!(log.len() > 16_777_216, "{}", log.len());
    for name in ["command", "descendant"] {
        let pid = fs::read_to_string(dir.path().join(name)).expect("the process's id");
        ends(pid.trim(), name);
    }
}

/// A log of exactly 16,777,216 bytes is inside the bound, which the contract's part 5 states as
/// "more than": the command fills its log to that length, the runner's line counted, rests for
/// five looks of the runner's and passes. Rejects a runner that stops a command whose log holds
/// the bound and no byte more.
#[test]
fn a_command_whose_log_holds_the_bound_and_no_more_runs_on() {
    let dir = TempDir::new();
    let script = r#"log=${1%/*}/output.log; head -c $((16777216 - $(wc -c <"$log"))) /dev/zero
        sleep 0.5; echo Filled. >"$1""#;
    let (stage, limit) = (dir.path().join("stage"), Duration::from_secs(5));
    let ended = update::run(&words(script), "# Fill\n", &stage, limit, (0o600, 0o700));
    let log = fs::metadata(stage.join("attempt-1/output.log")).expect("the log stands");
    assert_eq!(log.len(), 16_777_216);
    let evidence = ended.expect("a log of the bound's length stops no command");
    assert_eq!(evidence, stage.join("attempt-1/evidence.md"));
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
    let script = format!(
        "echo \"$$ $(cut -d' ' -f22 /proc/$$/stat)\" >\"$0/command\"; \
         sh -c '{MEMBER}' \"$0\"; : >\"$0/behind\""
    );
    let (command, stage) = (words_in(script, &dir), dir.path().join("stage"));
    let run = std::thread::spawn(move || run(&command, "# Work\n", &stage));
    let named = |name: &str| {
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
    let (command, member) = (named("command"), named("member"));
    let ((leader, start), (member, _)) = (recorded(&command), recorded(&member));
    let [command, member] = [leader, member].map(|pid| pid.as_raw_nonzero().to_string());
    assert!(
        runs(&command) && runs(&member),
        "the command or its member does not run ahead of the signal"
    );
    signal_started(leader, start, Signal::TERM).expect("signal the command's leader");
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
/// member is [`MEMBER`], as in the case of the signal. Rejects a runner that stops the group only
/// where a signal ended the
/// leader, one that stops it only behind a failed status, and one that sends the group a signal
/// that the member ignores.
#[test]
fn a_command_that_exits_takes_the_rest_of_its_group_with_it() {
    for code in [0, 3] {
        let dir = TempDir::new();
        // The leader waits for the member's record, ten seconds at most, writes its evidence and
        // exits.
        let script = format!(
            "sh -c '{MEMBER}' \"$0\" & i=0; \
             while [ ! -s \"$0/member\" ] && [ $i -lt 1000 ]; do sleep 0.01; i=$((i + 1)); done; \
             printf 'Done.\\n' >\"$2\"; exit {code}"
        );
        let ran = run(
            &words_in(script, &dir),
            "# Work\n",
            &dir.path().join("stage"),
        );
        let returned = Instant::now();
        let member = fs::read_to_string(dir.path().join("member")).expect("the member's id");
        let member = recorded(&member).0.as_raw_nonzero().to_string();
        let member = member.as_str();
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

/// A command that starts a process which is to outlive it, in a session of its own by `setsid`,
/// and waits ahead of its exit for that process's own word that it runs there: the process has
/// left the command's group by the command's end, the signal to the group passes it by, and it
/// takes its next step behind the run's return, at a gate that the case opens there and that the
/// process waits for ten seconds at most. It holds the runner's sentence that a process which must
/// outlive its command leaves the group, with the wait that makes the sentence true of a script.
/// Rejects a runner that ends a process outside its command's group.
#[test]
fn a_process_that_left_the_group_ahead_of_its_commands_end_runs_on() {
    let dir = TempDir::new();
    let script = format!(
        "setsid sh -c ': >\"$0/left\"; i=0; \
         while [ ! -e \"$0/gate\" ] && [ $i -lt 200 ]; do sleep 0.05; i=$((i + 1)); done; \
         [ ! -e \"$0/gate\" ] || : >\"$0/ran\"' '{marks}' >/dev/null 2>&1 </dev/null & \
         i=0; while [ ! -e '{marks}/left' ] && [ $i -lt 1000 ]; do sleep 0.01; i=$((i + 1)); done; \
         [ -e '{marks}/left' ] || {{ echo 'no word of a session of its own'; exit 1; }}; \
         printf 'Done.\\n' >\"$1\"; exit 0",
        marks = dir.path().display(),
    );
    let ran = run(&words(&script), "# Work\n", &dir.path().join("stage"));
    assert_eq!(
        ran.expect("the run passes"),
        dir.path().join("stage/attempt-1/evidence.md")
    );
    fs::write(dir.path().join("gate"), "").expect("open the gate");
    // Where the runner ended the process, this mark does not come to stand.
    wait_for(&dir.path().join("ran"));
}
