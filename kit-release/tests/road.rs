//! These tests run `kit-release` on a temporary Git repository, with a stub for `gh` and with steps that log each call.

use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread::sleep;
use std::time::Duration;

#[path = "../../kit-store/tests/common/mod.rs"]
mod common;
use common::TempDir;

const GH: &str = r#"#!/bin/sh
[ ! -e "$GH/down" ] || { echo 'no answer' >&2; exit 1; }
echo "$1 $2" >> "$GH/calls"
case "$1 $2" in
"api "*) sha=${2#*commits/}; cat "$GH/checks/${sha%%/*}" 2>/dev/null || echo '{"total_count":0,"check_runs":[]}' ;;
"label create") ;;
"issue view") [ -e "$GH/open/$3" ] && echo OPEN || echo CLOSED ;;
"issue list") ls "$GH/open" | head -n 1 ;;
"issue create") cat > "$GH/open/7"; echo "$6" >> "$GH/titles"; echo https://example.invalid/issues/7; [ ! -e "$GH/lost" ] || exit 1 ;;
"issue comment") cat >> "$GH/open/$3" ;;
"issue close") mv "$GH/open/$3" "$GH/closed-$3" ;;
*) echo "gh $*" >&2; exit 9 ;;
esac
"#;
const STEP: &str = r#"#!/bin/sh
step=$1; echo "$step $KIT_RELEASE_TRY" >> "$AT/runs"
[ ! -e "$AT/$step" ] || . "$AT/$step"
[ -z "${KIT_RELEASE_OUT:-}" ] || echo "$KIT_RELEASE_COMMIT ${text:-}" > "$KIT_RELEASE_OUT"
"#;

struct World(TempDir);

impl World {
    /// `main` has one commit, and it is live as 0.3.1.
    fn new() -> Self {
        let world = World(TempDir::new());
        for dir in ["bin", "gh/checks", "gh/open", "live", "work/kit-store/src"] {
            fs::create_dir_all(world.at(dir)).unwrap();
        }
        for (name, text) in [("bin/gh", GH), ("bin/step", STEP)] {
            // A child of a parallel test inherits a handle that this process writes with, and Linux starts no program that is open for a write.
            let mut write = Command::new("install");
            write.args(["-m", "755", "/dev/stdin"]).arg(world.at(name));
            let mut write = write.stdin(Stdio::piped()).spawn().unwrap();
            let mut pipe = write.stdin.take().unwrap();
            pipe.write_all(text.as_bytes()).unwrap();
            drop(pipe);
            assert!(write.wait().unwrap().success());
        }
        world.git(&["init", "-q", "-b", "main"]);
        let live = world.commit("kit-store/src/main.rs", "one");
        let step = |name: &str| json!([world.at("bin/step"), name]);
        let build = |processor: &str, n: u8| {
            let command = step(&format!("{processor}-{n}"));
            json!({"processor": processor, "minutes": 1, "command": command})
        };
        let trial = |name: &str| json!({"name": name, "minutes": 1, "command": step(name)});
        let config = json!({
            "repository": "some/where",
            "source": world.at("work"),
            "state": world.at("state"),
            "builds": [build("arm", 1), build("arm", 2), build("intel", 1), build("intel", 2)],
            "trials": [trial("tests"), trial("upgrade")],
        });
        world.write("config.json", &config.to_string());
        for processor in ["arm", "intel"] {
            world.write(&format!("live/kit-store-{processor}"), "live");
        }
        let programs = world.at("live").display().to_string();
        world.well(&["init", "0.3.1", &live, &programs]);
        world
    }

    fn at(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn git(&self, words: &[&str]) -> String {
        let mut git = Command::new("git");
        git.current_dir(self.at("work")).env_clear();
        git.env("PATH", std::env::var_os("PATH").unwrap());
        git.args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"]);
        let out = git.args(words).output().unwrap();
        assert!(out.status.success(), "git {words:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }

    fn commit(&self, file: &str, text: &str) -> String {
        fs::write(self.at("work").join(file), text).unwrap();
        self.git(&["add", "."]);
        self.git(&["commit", "-q", "-m", text]);
        self.git(&["rev-parse", "HEAD"])
    }

    /// Commits a change of the program and reports both jobs as green.
    fn change(&self, text: &str) -> String {
        let commit = self.commit("kit-store/src/main.rs", text);
        self.green(&commit);
        commit
    }

    fn green(&self, commit: &str) {
        self.checks(commit, &[("amd64", "success"), ("checks", "success")]);
    }

    /// RUNS go from the first to the last one. An empty conclusion stands for a run at work.
    fn checks(&self, commit: &str, runs: &[(&str, &str)]) {
        let run = |(id, (name, end)): (usize, &(&str, &str))| {
            let end = Some(end).filter(|end| !end.is_empty());
            json!({"id": id, "name": name, "conclusion": end, "app": {"slug": "github-actions"}})
        };
        let all: Vec<_> = runs.iter().enumerate().map(run).collect();
        let text = json!({"total_count": all.len(), "check_runs": all});
        self.write(&format!("gh/checks/{commit}"), &text.to_string());
    }

    fn command(&self, words: &[&str]) -> Command {
        let path = std::env::var("PATH").unwrap();
        let mut run = Command::new(env!("CARGO_BIN_EXE_kit-release"));
        run.arg(self.at("config.json")).args(words);
        run.env("PATH", format!("{}:{path}", self.at("bin").display()));
        run.env("GH", self.at("gh")).env("AT", self.0.path());
        run
    }

    fn run(&self, words: &[&str]) -> Output {
        self.command(words).output().unwrap()
    }

    fn well(&self, words: &[&str]) -> String {
        let out = self.run(words);
        assert!(out.status.success(), "{words:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap()
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.at(name), text).unwrap();
    }

    fn remove(&self, name: &str) {
        fs::remove_file(self.at(name)).unwrap();
    }

    fn state(&self) -> Value {
        serde_json::from_str(&self.read("state/state.json")).unwrap()
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.at(name)).unwrap_or_default()
    }

    /// Returns the names in the log of steps and empties it.
    fn ran(&self) -> Vec<String> {
        let all = self.read("runs");
        let _ = fs::remove_file(self.at("runs"));
        let name = |line: &str| line.split(' ').next().unwrap().to_owned();
        all.lines().map(name).collect()
    }

    fn wait_for(&self, name: &str) {
        for _ in 0..600 {
            if self.at(name).exists() {
                return;
            }
            sleep(Duration::from_millis(50));
        }
        panic!("{name} does not come");
    }
}

const BUILDS: [&str; 4] = ["arm-1", "arm-2", "intel-1", "intel-2"];
const ALL: [&str; 6] = ["arm-1", "arm-2", "intel-1", "intel-2", "tests", "upgrade"];
const NONE: [&str; 0] = [];

#[test]
fn a_green_change_of_the_program_is_built_twice_for_each_processor_and_tried() {
    let world = World::new();
    let commit = world.change("two");
    world.well(&["pass"]);
    assert_eq!(world.ran(), ALL);
    let state = world.state();
    assert_eq!(state["passed"]["version"], "0.3.2");
    assert_eq!(state["passed"]["commit"], commit);
    assert_eq!(state["live"]["version"], "0.3.1");
    for processor in ["arm", "intel"] {
        let file = world.at(&format!("state/runs/0.3.2/tree/bin/kit-store-{processor}"));
        assert_eq!(fs::read_to_string(&file).unwrap(), format!("{commit} \n"));
        let mode = fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
    }
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    assert!(!world.read("gh/calls").contains("issue"));
}

#[test]
fn a_commit_without_both_jobs_green_is_not_built() {
    let world = World::new();
    let commit = world.commit("kit-store/src/main.rs", "two");
    let good = ("checks", "success");
    for runs in [
        &[][..],
        &[good],
        &[("amd64", ""), good],
        &[("amd64", "failure"), good],
        &[("amd64", "success"), ("checks", "skipped")],
        &[("amd64", "success"), good, ("more", "failure")],
        &[("amd64", "success"), ("amd64", "cancelled"), good],
    ] {
        world.checks(&commit, runs);
        world.well(&["pass"]);
        assert_eq!(world.ran(), NONE, "{runs:?}");
    }
    let again = [("amd64", "failure"), ("amd64", "success"), good];
    world.checks(&commit, &again);
    world.well(&["pass"]);
    assert_eq!(world.ran(), ALL);
}

#[test]
fn a_list_of_checks_that_is_cut_builds_nothing() {
    let world = World::new();
    let commit = world.change("two");
    let name = format!("gh/checks/{commit}");
    let whole = world.read(&name);
    let cut = whole.replace(r#""total_count":2"#, r#""total_count":101"#);
    assert_ne!(cut, whole);
    world.write(&name, &cut);
    assert!(!world.run(&["pass"]).status.success());
    assert_eq!(world.ran(), NONE);
}

#[test]
fn the_newest_green_commit_is_taken_for_all_ahead_of_it() {
    let world = World::new();
    world.change("two");
    let newest = world.change("three");
    let red = world.commit("kit-store/src/main.rs", "four");
    world.checks(&red, &[("amd64", "failure"), ("checks", "success")]);
    world.well(&["pass"]);
    assert_eq!(world.state()["passed"]["commit"], newest);
    assert_eq!(world.ran(), ALL);
}

#[test]
fn a_commit_that_leaves_the_program_as_it_is_builds_nothing() {
    let world = World::new();
    world.green(&world.commit("README.md", "a text"));
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    world.change("two");
    world.well(&["pass"]);
    assert_eq!(world.ran(), ALL);
    world.green(&world.commit("README.md", "another text"));
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
}

#[test]
fn a_change_that_comes_during_a_trial_waits_for_its_end() {
    let world = World::new();
    world.change("two");
    let holds = "touch \"$AT/began\"; while [ ! -e \"$AT/go\" ]; do sleep 0.05; done";
    world.write("tests", holds);
    let mut first = world.command(&["pass"]).spawn().unwrap();
    world.wait_for("began");
    world.change("three");
    let newest = world.change("four");
    let said = world.well(&["pass"]);
    assert!(said.contains("another pass is at work"), "{said}");
    world.write("go", "");
    assert!(first.wait().unwrap().success());
    assert_eq!(world.state()["passed"]["version"], "0.3.2");
    assert_eq!(world.ran(), ALL);
    world.well(&["pass"]);
    assert_eq!(world.state()["passed"]["commit"], newest);
    assert_eq!(world.ran(), ALL);
}

#[test]
fn two_builds_with_two_sums_stop_the_commit_and_open_an_issue() {
    let world = World::new();
    world.change("two");
    world.write("intel-2", "text=other");
    world.well(&["pass"]);
    assert_eq!(world.ran(), BUILDS);
    let issue = world.read("gh/open/7");
    assert!(
        issue.contains("Two builds for intel have two sums"),
        "{issue}"
    );
    assert!(!issue.contains(world.0.path().to_str().unwrap()), "{issue}");
    let title = "kit-store: release 0.3.2 does not go out\n";
    assert_eq!(world.read("gh/titles"), title);
    assert_eq!(world.state()["live"]["version"], "0.3.1");
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
}

#[test]
fn an_open_issue_takes_each_failure_and_a_good_release_closes_it() {
    let world = World::new();
    world.write("intel-2", "text=other");
    for text in ["two", "three"] {
        world.change(text);
        world.well(&["pass"]);
        assert_eq!(world.ran(), BUILDS);
    }
    assert_eq!(world.read("gh/titles").lines().count(), 1);
    assert!(world.read("gh/open/7").contains("This is release 0.3.3"));
    world.write("intel-2", "touch \"$GH/down\"");
    world.change("four");
    assert!(!world.run(&["pass"]).status.success());
    assert_eq!(world.ran(), ALL);
    world.remove("gh/down");
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    assert!(world.at("gh/closed-7").exists());
    assert!(world.state()["issue"].is_null());
}

#[test]
fn a_build_without_a_program_fails() {
    let world = World::new();
    world.change("two");
    world.write("arm-1", "exit 0");
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["arm-1", "arm-1"]);
    assert!(world.read("gh/open/7").contains("made no program"));
}

#[test]
fn a_trial_that_fails_twice_stops_the_commit_and_names_its_tests() {
    let world = World::new();
    let commit = world.change("two");
    let fails = "for t in host::a_case /a/path; do echo \"test $t ... FAILED\"; done; echo 'at host d0'; exit 101";
    world.write("upgrade", fails);
    world.well(&["pass"]);
    assert_eq!(world.ran(), [&ALL[..], &["upgrade"]].concat());
    let issue = world.read("gh/open/7");
    let why = "The step `upgrade` ended with status 101, at its second try. These tests failed: `host::a_case`. This";
    assert!(issue.contains(why), "{issue}");
    assert!(
        !issue.contains("at host") && !issue.contains("/a/path"),
        "{issue}"
    );
    assert!(world.state()["passed"].is_null());

    // A failed commit is built again once its issue is closed.
    world.remove("upgrade");
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    world.remove("gh/open/7");
    world.well(&["pass"]);
    assert_eq!(world.state()["passed"]["commit"], commit);
}

#[test]
fn a_trial_that_failed_once_is_tried_again_under_another_number() {
    let world = World::new();
    world.change("two");
    world.write(
        "tests",
        "[ -e \"$AT/once\" ] || { touch \"$AT/once\"; exit 1; }",
    );
    world.well(&["pass"]);
    let runs = world.read("runs");
    assert!(runs.contains("tests 5\ntests 6\nupgrade 7\n"), "{runs}");
    assert_eq!(world.state()["passed"]["version"], "0.3.2");
    assert!(!world.read("gh/calls").contains("issue"));
}

#[test]
fn a_step_without_a_machine_is_tried_again_and_told_behind_an_hour() {
    let world = World::new();
    world.change("two");
    world.write("tests", "exit 75");
    world.well(&["pass"]);
    assert_eq!(world.ran(), ALL[..5]);
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["tests"]);
    assert!(!world.at("gh/open/7").exists());
    let mut state = world.state();
    state["now"]["waits"] = 1.into();
    world.write("state/state.json", &state.to_string());
    for _ in 0..2 {
        world.well(&["pass"]);
    }
    let issue = world.read("gh/open/7");
    assert_eq!(issue.matches("found no machine").count(), 1, "{issue}");
    world.remove("tests");
    world.ran();
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["tests", "upgrade"]);
}

#[test]
fn a_killed_pass_is_continued_at_the_step_that_it_was_in() {
    let world = World::new();
    world.change("two");
    let once = "[ -e \"$AT/began\" ] || { touch \"$AT/began\"; exec sleep 60; }";
    world.write("tests", once);
    let mut pass = world.command(&["pass"]).spawn().unwrap();
    world.wait_for("began");
    pass.kill().unwrap();
    pass.wait().unwrap();
    assert_eq!(world.ran(), ALL[..5]);
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["tests", "upgrade"]);
    assert_eq!(world.state()["passed"]["version"], "0.3.2");
}

#[test]
fn off_ends_the_step_at_work_and_nothing_starts_until_on() {
    let world = World::new();
    world.change("two");
    world.write("tests", "touch \"$AT/began\"; exec sleep 60");
    let mut pass = world.command(&["pass"]).spawn().unwrap();
    world.wait_for("began");
    world.well(&["off", "a reason"]);
    assert!(pass.wait().unwrap().success());
    assert_eq!(world.ran(), ALL[..5]);
    assert!(world.state()["now"].is_null());
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    assert!(world.well(&["status"]).starts_with("off: a reason\n"));
    assert!(!world.at("gh/open/7").exists());
    world.remove("tests");
    world.well(&["on"]);
    world.well(&["pass"]);
    assert_eq!(world.ran(), ALL);
}

#[test]
fn a_letter_waits_for_the_code_host_and_opens_one_issue() {
    let world = World::new();
    world.change("two");
    world.write("tests", "touch \"$GH/down\"; exit 1");
    assert!(!world.run(&["pass"]).status.success());
    assert_eq!(world.state()["letters"].as_array().unwrap().len(), 1);
    // With `lost` the issue is made and its answer is an error.
    world.remove("gh/down");
    world.write("gh/lost", "");
    assert!(!world.run(&["pass"]).status.success());
    world.remove("gh/lost");
    world.well(&["pass"]);
    assert_eq!(world.read("gh/titles").lines().count(), 1);
    assert_eq!(world.state()["issue"], 7);
    assert_eq!(world.state()["letters"].as_array().unwrap().len(), 0);
}

#[test]
fn a_config_that_cannot_be_right_is_refused() {
    let world = World::new();
    let whole: Value = serde_json::from_str(&world.read("config.json")).unwrap();
    type Change = fn(&mut Value);
    let changes: [(Change, &str); 6] = [
        (
            |c| drop(c["builds"].as_array_mut().unwrap().pop()),
            "each processor needs two builds",
        ),
        (|c| c["trials"] = json!([]), "no trial is named"),
        (
            |c| c["trials"][1]["name"] = "a b".into(),
            "`a b` is no name",
        ),
        (
            |c| c["trials"][1]["name"] = "tests".into(),
            "two trials have one name",
        ),
        (|c| c["builds"][0]["minutes"] = 0.into(), "no minutes"),
        (|c| c["more"] = 1.into(), "unknown field"),
    ];
    for (change, why) in changes {
        let mut text = whole.clone();
        change(&mut text);
        world.write("config.json", &text.to_string());
        let out = world.run(&["pass"]);
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success() && said.contains(why), "{why}: {said}");
    }
}
