//! The fence's cases, `docs/contract/v0/fence/cases.sh`, run as an adopter runs them: against the
//! shipped example, which passes all eight, and against one wrong applier and verifiers whose
//! evidence reads another way. The cases' expectations are sentences of part 4 of
//! `docs/contract/v0.md`, which the script names; the lines expected here are written by hand.
//!
//! Each command names its script by a path, which the cases split at white space, so a tree or a
//! temporary directory whose path holds a blank fails these tests.

mod common;

use common::{example, tree, TempDir};
use factory_runtime::update::{
    applier_instruction, install_instruction, verifier_instruction, Request,
};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// How each case's line begins behind its verdict.
const CASES: [&str; 8] = [
    "1. the same application twice makes the change once",
    "2. an application under a former version is refused and leaves the target as it was",
    "3. an install stores its version, and a later lower application is refused",
    "4. a version stored for one request id binds no other id",
    "5. an applier behind a killed one makes the change",
    "6. no change under version 1 lands behind the return of version 2's install",
    "7. appliers of eight request ids at once on one target each make their change",
    "8. installs of versions 9 down to 2 at once leave version 9 stored",
];

/// A fresh target of the shipped example: a dashboard with no request's line.
const FRESH: &str = "set -eu\nmkdir -- \"$1\"\nprintf '# Dashboard\\n' >\"$1/dashboard.md\"\n";

/// The line behind the counts where a case failed, and nowhere else.
const ASKS_MORE: &str = "cases.sh: a failed case can ask more of a pair than part 4 of the \
    contract does: see \"The cases ask more of a pair than part 4 does\" in \
    docs/contract/v0/README.md";

fn sh(script: &Path) -> String {
    format!("sh {}", script.display())
}

/// The script with its commands and its count of moments.
fn script(fresh: &str, apply: &str, verify: &str, trials: &str) -> Command {
    let mut script = Command::new("sh");
    script
        .arg(tree().join("docs/contract/v0/fence/cases.sh"))
        .env("FRESH", fresh)
        .env("APPLY", apply)
        .env("VERIFY", verify)
        .env("TRIALS", trials);
    script
}

/// Runs the cases at `trials` moments and returns their status and what they printed on the
/// standard output. What the commands print is shown where the test fails.
fn cases(dir: &TempDir, fresh: &str, apply: &str, verify: &str, trials: &str) -> (i32, String) {
    let output = script(fresh, apply, verify, trials)
        .env("TMPDIR", dir.path())
        .output()
        .expect("run the cases");
    eprint!("{}", String::from_utf8_lossy(&output.stderr));
    let printed = String::from_utf8(output.stdout).expect("the lines are text");
    (output.status.code().expect("a status"), printed)
}

/// Runs the cases against the dashboard's `apply` and `verify` at 12 moments and holds them to
/// the status, to each case's verdict in turn, to the line of counts, and to the line that a
/// failed case brings, which no other run prints.
fn hold(dir: &TempDir, apply: &Path, verify: &Path, status: i32, verdicts: [&str; 8], last: &str) {
    let fresh = sh(&dir.write("fresh.sh", FRESH));
    let (ended, printed) = cases(dir, &fresh, &sh(apply), &sh(verify), "12");
    let lines: Vec<&str> = printed.lines().collect();
    let failed = verdicts.contains(&"FAILED");
    assert_eq!(lines.len(), 9 + usize::from(failed), "{printed}");
    for ((line, verdict), case) in lines.iter().zip(verdicts).zip(CASES) {
        let named = line.strip_prefix(verdict).map(str::trim_start);
        assert!(
            named.is_some_and(|named| named.starts_with(case)),
            "expected {verdict:?} of {case:?} in\n{printed}"
        );
    }
    assert_eq!(lines[8], last, "{printed}");
    assert_eq!(lines.get(9), failed.then_some(&ASKS_MORE), "{printed}");
    assert_eq!(ended, status, "{printed}");
}

/// Rejects a script that fails a pair which holds the contract.
#[test]
fn the_shipped_example_passes_the_eight_cases() {
    hold(
        &TempDir::new(),
        &example("apply.sh"),
        &example("verify.sh"),
        0,
        ["ok"; 8],
        "cases.sh: 8 ok, 0 failed, 0 not judged",
    );
}

/// The shipped applier less the one line that takes its lock lets another applier's comparison,
/// store and change fall between its own. Rejects a script that passes an applier with no
/// exclusion.
#[test]
fn an_applier_with_no_lock_fails_the_three_cases_of_the_exclusion() {
    let dir = TempDir::new();
    let shipped = fs::read_to_string(example("apply.sh")).expect("read the applier");
    let unlocked: Vec<&str> = shipped.lines().filter(|line| *line != "flock 9").collect();
    assert_eq!(unlocked.len() + 1, shipped.lines().count());
    let apply = dir.write("apply.sh", &(unlocked.join("\n") + "\n"));
    let (ok, failed) = ("ok", "FAILED");
    hold(
        &dir,
        &apply,
        &example("verify.sh"),
        1,
        [ok, ok, ok, ok, ok, failed, failed, failed],
        "cases.sh: 5 ok, 3 failed, 0 not judged",
    );
}

/// A verifier that runs the shipped one, hands its evidence through the shell's words `filter`
/// and ends at its status.
fn behind(dir: &TempDir, filter: &str) -> PathBuf {
    let verify = sh(&example("verify.sh"));
    let wrapped = format!(
        "status=0\n{verify} \"$1\" \"$2.whole\" || status=$?\n\
         LC_ALL=C {filter} \"$2.whole\" >\"$2\"\nexit \"$status\"\n"
    );
    dir.write("verify.sh", &wrapped)
}

/// A verifier may state no finding (part 4), and behind one that never states the change absent
/// nothing shows that the refused application left it out. Rejects a script that reads `ok` there.
#[test]
fn a_case_whose_finding_the_verifier_leaves_out_is_not_judged() {
    let dir = TempDir::new();
    let verify = behind(&dir, "grep -vx -e '- found: absent'");
    let mut verdicts = ["ok"; 8];
    verdicts[1] = "not judged";
    let last = "cases.sh: 7 ok, 0 failed, 1 not judged";
    hold(&dir, &example("apply.sh"), &verify, 3, verdicts, last);
}

/// The worker states nothing by a revision that is no UTF-8, so the three cases that compare two
/// revisions have none. Rejects a script that compares the bytes as they stand.
#[test]
fn a_revision_that_is_no_utf_8_counts_as_none() {
    let dir = TempDir::new();
    let verify = behind(&dir, r"sed 's/^- revision: .*/- revision: r1\xff/'");
    let (ok, not_judged) = ("ok", "not judged");
    hold(
        &dir,
        &example("apply.sh"),
        &verify,
        3,
        [not_judged, not_judged, ok, ok, ok, not_judged, ok, ok],
        "cases.sh: 5 ok, 0 failed, 3 not judged",
    );
}

/// The worker takes a carriage return ahead of a line's end as part of that end. Rejects a script
/// that reads it into the item's value, and so finds no finding stated.
#[test]
fn evidence_whose_lines_end_in_a_carriage_return_reads_as_the_shipped_one() {
    let dir = TempDir::new();
    let verify = behind(&dir, r"sed 's/$/\r/'");
    let last = "cases.sh: 8 ok, 0 failed, 0 not judged";
    hold(&dir, &example("apply.sh"), &verify, 0, ["ok"; 8], last);
}

/// A target's path of two lines would hand the applier the first line as its target. Rejects a
/// script that runs a command there.
#[test]
fn a_temporary_directory_of_two_lines_ends_the_cases_ahead_of_the_first() {
    let dir = TempDir::new();
    let two_lines = dir.path().join("a\nb");
    fs::create_dir(&two_lines).expect("make the directory");
    let touch = format!("touch {}", dir.path().join("ran").display());
    let mut script = script(&touch, &touch, &touch, "1");
    let output = script.env("TMPDIR", &two_lines).output().expect("run");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(!dir.path().join("ran").exists(), "{output:?}");
    let left = fs::read_dir(&two_lines).expect("list it").count();
    assert_eq!(left, 0);
}

/// Where the list of mounts names the cases' directory, as where FRESH mounted a file system at
/// its target, the cases leave it and name it. A stand-in of `grep` gives that word. Rejects a
/// cleanup that removes the directory across the mount, with the files of that file system.
#[test]
fn a_directory_that_holds_a_mount_is_left_and_named() {
    let dir = TempDir::new();
    let bin = dir.programs("bin");
    let grep = "#!/bin/sh\n[ \"$3\" = /proc/self/mountinfo ]\n";
    fs::write(bin.join("grep"), grep).expect("write the stand-in");
    fs::set_permissions(bin.join("grep"), fs::Permissions::from_mode(0o755)).expect("its mode");
    let path = std::env::var("PATH").expect("a PATH");
    let fresh = dir.write("fresh.sh", "mkdir \"$1\"\n: >\"$1/kept\"\nexit 1\n");
    let output = script(&sh(&fresh), "true", "true", "1")
        .env("PATH", format!("{}:{path}", bin.display()))
        .env("TMPDIR", dir.path())
        .output()
        .expect("run the cases");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let said = String::from_utf8_lossy(&output.stderr);
    let left = said.lines().find_map(|line| {
        let named = line.strip_prefix("cases.sh: ")?;
        named.split_once(" is left, since a file system is mounted there")
    });
    let (left, _) = left.unwrap_or_else(|| panic!("no directory is named: {said}"));
    assert!(Path::new(left).join("1-target/kept").exists(), "{said}");
}

/// Each instruction that the cases hand a command is, byte for byte, the one that the worker
/// renders for the same request, whose values are read from the instruction's own list. Rejects a
/// script whose text stayed behind a change of the worker's.
#[test]
fn the_cases_hand_over_the_workers_instructions() {
    let dir = TempDir::new();
    let kept = dir.path().join("kept");
    fs::create_dir(&kept).expect("make the directory of copies");
    let copy = format!(
        "cp -- \"$1\" \"{}/$(basename \"${{1%/*}}\")\"\n",
        kept.display()
    );
    let copy = sh(&dir.write("copy.sh", &copy));
    cases(&dir, "mkdir", &copy, &copy, "1");

    let shipped = fs::read_to_string(example("request.json")).expect("read the request");
    let mut request: Value = serde_json::from_str(&shipped).expect("the request is JSON");
    let mut kinds = [0; 3];
    for entry in fs::read_dir(&kept).expect("list the copies") {
        let handed = fs::read_to_string(entry.expect("a copy").path()).expect("read a copy");
        let item = |name: &str| {
            let prefix = format!("- {name}: ");
            handed.lines().find_map(|line| line.strip_prefix(&prefix))
        };
        request["id"] = json!(item("request").expect("a request"));
        request["target"] = json!(item("target").expect("a target"));
        if let Some(change) = item("change") {
            request["change"] = json!(change);
        }
        let read = Request::read(&dir.write("request.json", &request.to_string()));
        let read = read.expect("the request reads");
        let version = item("authority").map(|version| version.parse().expect("a whole number"));
        let (kind, rendered) = match (item("change"), version) {
            (Some(_), Some(version)) => (0, applier_instruction(&read, version)),
            (None, Some(version)) => (1, install_instruction(&read, version)),
            (_, None) => (2, verifier_instruction(&read)),
        };
        assert_eq!(handed, rendered);
        kinds[kind] += 1;
    }
    assert!(kinds.iter().all(|&count| count > 0), "{kinds:?}");
}
