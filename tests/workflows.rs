//! The rules that docs/TRUST.md states for `.github/`: each job runs on a runner of the code host,
//! each action is held to a commit, and no job holds a secret or a right to write. The merge
//! command `.github/merge.sh` runs here on a stand-in of `gh`.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
mod common;
use common::TempDir;

const RUNNERS: [&str; 2] = ["ubuntu-24.04", "ubuntu-24.04-arm"];

fn workflows() -> Vec<(PathBuf, String)> {
    let dir = common::tree().join(".github/workflows");
    let mut found: Vec<_> = fs::read_dir(dir)
        .expect("the workflows")
        .map(|entry| entry.expect("an entry").path())
        .map(|path| (path.clone(), fs::read_to_string(path).expect("a workflow")))
        .collect();
    found.sort();
    assert!(!found.is_empty(), "the tree has a workflow");
    found
}

/// What breaks the rules in one workflow's text, a line each.
fn faults(text: &str) -> Vec<String> {
    let mut faults = Vec::new();
    let mut above = "";
    for line in text.lines() {
        // YAML takes a word in quotes, in another spacing and, for a secret, in another case.
        let plain = line.to_lowercase().replace(['"', '\''], "");
        let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
        let word = line.trim_start().trim_start_matches("- ");
        let bad = if plain.starts_with('#') {
            false
        } else if plain.contains("runs-on") {
            !word
                .strip_prefix("runs-on: ")
                .is_some_and(|runner| RUNNERS.contains(&runner))
        } else if plain.contains("uses:") || plain.contains("uses :") {
            let commit = word
                .strip_prefix("uses: ")
                .and_then(|action| action.split_once('@'))
                .and_then(|(_, rest)| rest.split_once(" # v"))
                .map(|(commit, _)| commit);
            // A cache that a pull request saved would reach no other run, and one that main saved
            // reaches all, so a job restores where it likes and saves for a push to main alone.
            let kept = plain.contains("actions/cache");
            let read = plain.contains("actions/cache/restore@");
            let push = above.starts_with("- if: github.event_name == 'push' && ");
            (kept && !read && !push)
                || !commit
                    .is_some_and(|c| c.len() == 40 && c.bytes().all(|b| b.is_ascii_hexdigit()))
        } else {
            [
                "self-hosted",
                "pull_request_target",
                "workflow_run",
                "secrets",
                "github.token",
                "github_token",
                "container:",
                "services:",
                "docker://",
                "write",
            ]
            .iter()
            .any(|word| plain.contains(word))
        };
        if bad {
            faults.push(line.to_owned());
        }
        above = line.trim_start();
    }
    if !text.contains("\npermissions:\n  contents: read\n\n") {
        faults.push("no top-level permissions of contents: read alone".into());
    }
    faults
}

#[test]
fn each_workflow_keeps_the_rules_of_the_trust_boundary() {
    for (path, text) in workflows() {
        assert_eq!(faults(&text), [""; 0], "{}", path.display());
    }
}

#[test]
fn each_broken_rule_is_seen() {
    let path = common::tree().join(".github/workflows/checks.yml");
    let whole = fs::read_to_string(path).expect("the workflow");
    let first = |start: &str| {
        let line = whole
            .lines()
            .find(|line| line.trim_start().starts_with(start));
        line.unwrap_or_else(|| panic!("a line {start}")).to_owned()
    };
    let (runner, action) = (first("runs-on: "), first("- uses: "));
    for (from, to) in [
        (runner.as_str(), "    runs-on: self-hosted"),
        (&runner, "    runs-on: [self-hosted, linux]"),
        (&runner, "    runs-on: ${{ inputs.runner }}"),
        (&runner, "    \"runs-on\": self-hosted"),
        (&action, "      - uses: actions/checkout@v7 # v7"),
        (&action, "      - uses: actions/checkout@main # v7"),
        (&action, "      - { uses: actions/checkout@v7 }"),
        (&action, "      - { uses: docker://alpine:latest }"),
        (&action, "      - \"uses\": actions/checkout@v7"),
        ("env:\n", "env:\n  T: ${{ SECRETS.TOKEN }}\n"),
        ("env:\n", "env:\n  T: ${{ github.token }}\n"),
        (&runner, "    container: someone/image:latest"),
        (
            "  contents: read\n",
            "  contents: read\n  packages:  \"write\"\n",
        ),
        ("  pull_request:", "  pull_request_target:"),
        ("  contents: read\n", "  contents: write\n"),
        (
            "  contents: read\n",
            "  contents: read\n  packages: write\n",
        ),
        ("permissions:\n  contents: read\n", ""),
        (
            "- if: github.event_name == 'push' && steps.built.outputs.cache-hit != 'true'\n        uses",
            "- uses",
        ),
        ("actions/cache/restore@", "actions/cache@"),
    ] {
        assert!(whole.contains(from), "the workflow holds {from}");
        assert_ne!(faults(&whole.replacen(from, to, 1)), [""; 0], "{to}");
    }
}

/// A run of the merge command where the code host answers with these files, and with `behind` on the
/// runs once it has merged. It returns the status, what it said, and the words of the merge and of
/// the comment where each was asked for.
fn merge_with(
    pull: &str,
    runs: &str,
    statuses: &str,
    behind: Option<&str>,
) -> (bool, String, Option<String>, Option<String>) {
    let dir = TempDir::new();
    let bin = dir.programs("bin");
    dir.write("pull", pull);
    dir.write("runs", runs);
    dir.write("statuses", statuses);
    if let Some(runs) = behind {
        dir.write("behind", runs);
    }
    // A child writes the program, so no process of this test holds it open where it starts.
    let gh = r#"case "$*" in
*check-runs*) cat "$ANSWERS/runs" ;;
*/statuses*)
    cat "$ANSWERS/statuses"
    ! grep -q unread "$ANSWERS/statuses" || exit 1
    ;;
"pr view"*) cat "$ANSWERS/pull" ;;
"pr merge"*)
    echo "$*" >"$ANSWERS/merged"
    [ ! -e "$ANSWERS/behind" ] || mv "$ANSWERS/behind" "$ANSWERS/runs"
    ;;
"pr comment"*) echo "$*" >"$ANSWERS/told" ;;
*) echo "unexpected: $*" >&2; exit 1 ;;
esac
"#;
    let laid = Command::new("sh")
        .args([
            "-c",
            "printf '#!/bin/sh\\n%s\\n' \"$1\" >\"$0\" && chmod +x \"$0\"",
        ])
        .arg(bin.join("gh"))
        .arg(gh)
        .status();
    assert!(laid.expect("sh runs").success(), "the stand-in of gh");
    let path = std::env::var("PATH").expect("a PATH");
    let run = Command::new("bash")
        .arg(common::tree().join(".github/merge.sh"))
        .arg("7")
        .env("PATH", format!("{}:{path}", bin.display()))
        .env("ANSWERS", dir.path())
        .output()
        .expect("bash runs");
    let said = [run.stdout, run.stderr].concat();
    (
        run.status.success(),
        String::from_utf8_lossy(&said).into(),
        fs::read_to_string(dir.path().join("merged")).ok(),
        fs::read_to_string(dir.path().join("told")).ok(),
    )
}

fn merge(pull: &str, runs: &str, statuses: &str) -> (bool, String, Option<String>) {
    let (passed, said, merged, _) = merge_with(pull, runs, statuses, None);
    (passed, said, merged)
}

const HEAD: &str = "1234567890123456789012345678901234567890";

fn pull(state: &str, draft: bool, base: &str) -> String {
    format!(
        r#"{{"headRefOid":"{HEAD}","state":"{state}","isDraft":{draft},"baseRefName":"{base}"}}"#
    )
}

/// The host's answer on the runs `(name, conclusion)`, oldest first, where a run with no conclusion
/// is under way.
fn runs(runs: &[(&str, &str)]) -> String {
    let each: Vec<_> = runs
        .iter()
        .enumerate()
        .map(|(id, (name, end))| {
            let (status, end) = match *end {
                "" => ("in_progress", "null".to_owned()),
                end => ("completed", format!("\"{end}\"")),
            };
            format!(
                r#"{{"id":{id},"name":"{name}","app":{{"id":1,"slug":"github-actions"}},"status":"{status}","conclusion":{end}}}"#
            )
        })
        .collect();
    format!(
        r#"[{{"total_count":{},"check_runs":[{}]}}]"#,
        each.len(),
        each.join(",")
    )
}

/// The host's answer on the statuses of one context, given oldest first and listed newest first.
fn statuses(states: &[&str]) -> String {
    let each = states.iter().enumerate().rev();
    let each: Vec<_> = each
        .map(|(id, state)| format!(r#"{{"id":{id},"context":"hold","state":"{state}"}}"#))
        .collect();
    format!("[[{}]]", each.join(","))
}

#[test]
fn a_head_with_every_check_green_is_merged_at_that_head() {
    let open = pull("OPEN", false, "main");
    for green in [
        &[
            ("checks", "success"),
            ("scan", "success"),
            ("other", "skipped"),
        ][..],
        &[("checks", "cancelled"), ("checks", "success")],
    ] {
        let (passed, said, merged) = merge(&open, &runs(green), &statuses(&["pending", "success"]));
        assert!(passed, "{said}");
        let merged = merged.expect("a merge");
        assert!(
            merged.contains(&format!("--merge --match-head-commit {HEAD}")),
            "{merged}"
        );
    }
}

/// A failure that arrives between the last read and the merge is told on the pull request.
#[test]
fn the_read_behind_the_merge_is_told_on_the_pull_request() {
    let (open, green) = (pull("OPEN", false, "main"), runs(&[("checks", "success")]));
    let (passed, said, _, told) = merge_with(&open, &green, &statuses(&[]), None);
    let told = told.expect("a comment");
    assert!(passed && told.contains("and is green"), "{said}: {told}");

    let late = runs(&[("checks", "success"), ("late", "failure")]);
    let (passed, said, merged, told) = merge_with(&open, &green, &statuses(&[]), Some(&late));
    let told = told.expect("a comment");
    assert!(!passed && merged.is_some(), "{said}");
    assert!(told.contains("late ended with failure"), "{told}");
}

#[test]
fn no_other_head_is_merged() {
    let open = pull("OPEN", false, "main");
    let green = runs(&[("checks", "success")]);
    let none = statuses(&[]);
    let with = |name, end| runs(&[("checks", "success"), (name, end)]);
    for (pull, runs, statuses, why) in [
        (&open, runs(&[]), &none, "no run of checks has passed"),
        (
            &open,
            runs(&[("scan", "success")]),
            &none,
            "no run of checks has passed",
        ),
        (
            &open,
            runs(&[("checks", "skipped")]),
            &none,
            "no run of checks has passed",
        ),
        (
            &open,
            green.replace("github-actions", "other"),
            &none,
            "no run of checks has passed",
        ),
        (&open, with("a", ""), &none, "a is in_progress"),
        (&open, with("a", "failure"), &none, "a ended with failure"),
        (
            &open,
            with("a", "timed_out"),
            &none,
            "a ended with timed_out",
        ),
        (
            &open,
            with("a", "cancelled"),
            &none,
            "a ended with cancelled",
        ),
        (&open, with("a", "stale"), &none, "a ended with stale"),
        (
            &open,
            runs(&[("checks", "failure"), ("checks", "success")]),
            &none,
            "checks ended with failure",
        ),
        (&open, with("checks", ""), &none, "checks is in_progress"),
        (
            &open,
            runs(&[("a", ""), ("a", "success"), ("checks", "success")]),
            &none,
            "a is in_progress",
        ),
        (&open, String::new(), &none, "does not read"),
        (
            &open,
            green.clone(),
            &statuses(&["success", "pending"]),
            "the status hold is pending",
        ),
        (
            &open,
            green.clone(),
            &String::from("unread"),
            "the list of checks was not read",
        ),
        (
            &open,
            green.clone(),
            &statuses(&["failure", "success"]),
            "the status hold was failure",
        ),
        (
            &open,
            green.replace("count\":1", "count\":2"),
            &none,
            "not read whole",
        ),
        (&open, "[]".into(), &none, "not read whole"),
        (&open, "{".into(), &none, "does not read"),
        (
            &pull("OPEN", true, "main"),
            green.clone(),
            &none,
            "no open pull request on main",
        ),
        (
            &pull("MERGED", false, "main"),
            green.clone(),
            &none,
            "no open pull request on main",
        ),
        (
            &pull("OPEN", false, "side"),
            green.clone(),
            &none,
            "no open pull request on main",
        ),
    ] {
        let (passed, said, merged) = merge(pull, &runs, statuses);
        assert!(!passed && merged.is_none(), "{why}: {said}");
        assert!(
            said.contains("merge.sh: ") && said.contains(why),
            "{why}: {said}"
        );
    }
}

/// Each job of the checks with its text.
fn jobs() -> Vec<(String, String)> {
    let path = common::tree().join(".github/workflows/checks.yml");
    let text = fs::read_to_string(path).expect("the workflow");
    let (_, text) = text.split_once("\njobs:\n").expect("its jobs");
    let mut jobs: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        let name = line.strip_prefix("  ").and_then(|l| l.strip_suffix(':'));
        match name.filter(|name| !name.starts_with([' ', '#'])) {
            Some(name) => jobs.push((name.to_owned(), String::new())),
            None => {
                // A comment can stand ahead of the first job.
                if let Some((_, text)) = jobs.last_mut() {
                    text.extend([line, "\n"]);
                }
            }
        }
    }
    jobs
}

/// A pull request's head gets the job `checks` alone, so nothing can fail beside it and `checks` read
/// green. It runs each of the README's checks, starts always, and passes over no step's failure.
#[test]
fn the_job_checks_is_the_whole_run_of_a_pull_request() {
    let jobs = jobs();
    let (name, checks) = &jobs[0];
    assert_eq!(name, "checks", "the first job");
    for (name, job) in &jobs[1..] {
        let beside = "    if: ${{ github.event_name != 'pull_request' }}\n";
        assert!(job.starts_with(beside), "{name} runs beside checks");
        assert!(job.contains("\n    steps: *steps\n"), "{name}: {job}");
    }
    let (head, steps) = checks.split_once("    steps: &steps\n").expect("steps");
    for word in ["if:", "needs:", "continue-on-error"] {
        assert!(!head.contains(word), "checks holds {word}");
    }
    for word in ["continue-on-error", "|| true"] {
        assert!(!steps.contains(word), "a step holds {word}");
    }
    let steps = steps.replace("\\\n", " ");
    let words = steps.split_whitespace().collect::<Vec<_>>().join(" ");
    for check in [
        "cargo fmt --all --check",
        "cargo clippy --workspace --all-targets --all-features --locked",
        "--no-fail-fast --lib --bins --examples \"${rest[@]/#/--test=}\"",
        "sort -u | grep -vxE 'transitions|.*_walk|host')",
        "cargo test --workspace --all-features --locked --doc",
        "cargo test --workspace --all-features --locked --test host",
        "--target-dir target/walks --test transitions --test '*_walk'",
        "run: ./check.sh cases",
        ".github/crate-age.sh \"$BASE\"",
        ".github/advisories.sh",
    ] {
        assert!(words.contains(check), "checks runs {check}");
    }
}

fn git(dir: &std::path::Path, args: &[&str]) {
    let run = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(["-c", "core.hooksPath=/dev/null"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(run.status.success(), "git {args:?}: {run:?}");
}

/// What `.github/reach.sh` says where a commit changes `files` and, with `based`, is given the
/// commit ahead of it: the parts reached, apart by a blank.
fn reached(files: &[&str], based: bool) -> String {
    let dir = TempDir::new();
    let root = dir.path();
    git(root, &["init", "-q"]);
    fs::create_dir(root.join(".github")).expect(".github");
    let script = ".github/reach.sh";
    fs::copy(common::tree().join(script), root.join(script)).expect("the script");
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "base"]);
    for file in files {
        let path = root.join(file);
        fs::create_dir_all(path.parent().expect("a directory")).expect("a directory");
        fs::write(path, "changed\n").expect("a file");
    }
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "--allow-empty", "-m", "change"]);
    let run = Command::new("bash")
        .arg(root.join(script))
        .args(based.then_some("HEAD^1"))
        .output()
        .expect("bash runs");
    assert!(run.status.success(), "{run:?}");
    let said = String::from_utf8(run.stdout).expect("text");
    let parts = said.lines().map(|line| line.split_once('=').expect(line));
    let parts: Vec<_> = parts.collect();
    let names: Vec<_> = parts.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["stack", "walks", "kit"]);
    assert!(parts.iter().all(|(_, on)| ["true", "false"].contains(on)));
    let on = parts.iter().filter(|(_, on)| *on == "true");
    on.map(|(name, _)| *name).collect::<Vec<_>>().join(" ")
}

/// A file that the table of `.github/reach.sh` does not name reaches every part, and so does a run
/// with no base and a change of no file. The rest is what each part reads.
#[test]
fn a_change_starts_each_part_that_it_can_reach() {
    let every = "stack walks kit";
    for (files, parts) in [
        (
            &["docs/DECISIONS.md", "docs/decisions/1-a.md", "REVIEW.md"][..],
            "",
        ),
        (&["release/status.tsv", "release/notes/v1.0.0.md"], ""),
        (&["docs/TRUST.md", "README.md"], "stack"),
        (&["docs/VERSIONS.md"], "stack"),
        (&["adapter/example/board/dashboard.md"], "stack"),
        (&["tests/stack/turn.rs"], "stack"),
        (&["check.sh"], "stack"),
        (&["kit-store/src/lay.rs", "kit-store/README.md"], "kit"),
        (&["tests/transitions/model.rs"], "walks"),
        (&["tests/replay_walk/kept"], "stack walks"),
        (&["tests/common/mod.rs"], "stack walks"),
        (
            &["tests/transitions.rs", "kit-store/tests/host.rs"],
            "walks kit",
        ),
        (&["src/update/record.rs"], every),
        (&["Cargo.lock"], every),
        (&["kit-store/Cargo.toml"], every),
        (&["docs/contract/v0/record/a.json"], every),
        (&[".github/workflows/checks.yml"], every),
        (&["docs/DECISIONS.md", "new/file.md"], every),
        (&["a \"name\"\nof two lines.md"], every),
        (&[], every),
    ] {
        assert_eq!(reached(files, true), parts, "{files:?}");
    }
    assert_eq!(reached(&["docs/DECISIONS.md"], false), every);
}
