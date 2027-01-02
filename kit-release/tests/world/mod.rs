//! A temporary Git repository with a stub for `gh` and with steps that log each call, for the tests of `kit-release`.
#![allow(dead_code, reason = "each test crate uses a part of it")]

use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread::sleep;
use std::time::Duration;

#[path = "../../../kit-store/tests/common/mod.rs"]
mod common;
use common::TempDir;

const GH: &str = r#"#!/bin/sh
[ ! -e "$GH/down" ] || { echo 'no answer' >&2; exit 1; }
echo "$1 $2" >> "$GH/calls"
case "$1 $2" in
"api "*) eval "at=\${$#}"; sha=${at#*commits/}; case $at in
    */status) [ ! -e "$GH/turns" ] || [ "${sha%%/*}" = "$(cat "$GH/../turn")" ] || cp "$GH/red" "$GH/status/$(cat "$GH/../turn")"; cat "$GH/status/${sha%%/*}" 2>/dev/null || echo '{"total_count":0,"state":"pending","sha":"'"${sha%%/*}"'"}' ;;
    *) cat "$GH/checks/${sha%%/*}" 2>/dev/null || echo '[{"total_count":0,"check_runs":[]}]' ;; esac ;;
"label create") ;;
"issue view") f=$GH/open/$3 state=OPEN end=; [ -e "$f" ] || { f=$GH/closed-$3 state=CLOSED end=$(cat "$GH/closed-at" 2>/dev/null || date -u -d "1 hour" +%FT%TZ); [ -e "$f" ] || f=/dev/null; }
    jq -Rs --arg s $state --arg e "$end" --arg a "$(date -u -r "$f" +%FT%TZ)" '{state: $s, closedAt: $e, createdAt: $a, body: ., comments: []}' "$f" ;;
"issue list") n=$(ls "$GH/open" | head -n 1); echo "[${n:+{\"number\":$n\}}]" ;;
"issue create") cat > "$GH/open/7"; echo "$6" >> "$GH/titles"; echo https://github.com/some/where/issues/7; [ ! -e "$GH/lost" ] || exit 1 ;;
"issue comment") if [ -e "$GH/lost" ]; then cat >> "$GH/open/$3"; exit 1; elif [ -e "$GH/closes" ]; then mv "$GH/open/$3" "$GH/closed-$3"; echo 2000-01-01T00:00:00Z > "$GH/closed-at"; cat >> "$GH/closed-$3"; [ ! -s "$GH/closes" ] || touch -d 2000-01-01T00:00:00Z "$GH/closed-$3"; rm "$GH/closes"
    else cat >> "$GH/open/$3"; [ ! -e "$GH/cured" ] || { rm "$GH/cured"; mv "$GH/open/$3" "$GH/closed-$3"; }; fi ;;
"issue close") mv "$GH/open/$3" "$GH/closed-$3" ;;
*) echo "gh $*" >&2; exit 9 ;;
esac
"#;
const STEP: &str = r#"#!/bin/sh
step=$1; echo "$step $KIT_RELEASE_TRY" >> "$AT/runs"
[ ! -e "$AT/$step" ] || . "$AT/$step"
[ -z "${KIT_RELEASE_OUT:-}" ] || echo "$KIT_RELEASE_COMMIT ${text:-}" > "$KIT_RELEASE_OUT"
"#;

pub struct World(pub TempDir);

impl World {
    /// `main` has one commit, and it is live as 0.3.1.
    pub fn new() -> Self {
        let world = World(TempDir::new());
        for dir in [
            "bin",
            "gh/checks",
            "gh/status",
            "gh/open",
            "live",
            "work/kit-store/src",
        ] {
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
        let test = "#[test]\nfn a_case() {}\n";
        fs::write(world.at("work/kit-store/src/host.rs"), test).unwrap();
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

    pub fn at(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    pub fn git(&self, words: &[&str]) -> String {
        let mut git = Command::new("git");
        git.current_dir(self.at("work")).env_clear();
        git.env("PATH", std::env::var_os("PATH").unwrap());
        git.args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"]);
        let out = git.args(words).output().unwrap();
        assert!(out.status.success(), "git {words:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }

    pub fn commit(&self, file: &str, text: &str) -> String {
        fs::write(self.at("work").join(file), text).unwrap();
        self.git(&["add", "."]);
        self.git(&["commit", "-q", "-m", text]);
        self.git(&["rev-parse", "HEAD"])
    }

    /// Commits a change of the program and reports both jobs as green.
    pub fn change(&self, text: &str) -> String {
        let commit = self.commit("kit-store/src/main.rs", text);
        self.green(&commit);
        commit
    }

    pub fn green(&self, commit: &str) {
        self.checks(commit, &[("amd64", "success"), ("checks", "success")]);
    }

    /// RUNS go from the first to the last one. An empty conclusion stands for a run at work.
    pub fn checks(&self, commit: &str, runs: &[(&str, &str)]) {
        let run = |(id, (name, end)): (usize, &(&str, &str))| {
            let end = Some(end).filter(|end| !end.is_empty());
            let status = end.map_or("in_progress", |_| "completed");
            json!({"id": id, "name": name, "status": status, "conclusion": end, "head_sha": commit, "app": {"slug": "github-actions"}, "check_suite": {"id": 1}})
        };
        let all: Vec<_> = runs.iter().enumerate().map(run).collect();
        let text = json!([{"total_count": all.len(), "check_runs": all}]);
        self.write(&format!("gh/checks/{commit}"), &text.to_string());
    }

    pub fn command(&self, words: &[&str]) -> Command {
        let path = std::env::var("PATH").unwrap();
        let mut run = Command::new(env!("CARGO_BIN_EXE_kit-release"));
        run.arg(self.at("config.json")).args(words);
        run.env("PATH", format!("{}:{path}", self.at("bin").display()));
        run.env("GH", self.at("gh")).env("AT", self.0.path());
        run
    }

    pub fn run(&self, words: &[&str]) -> Output {
        self.command(words).output().unwrap()
    }

    pub fn well(&self, words: &[&str]) -> String {
        let out = self.run(words);
        assert!(out.status.success(), "{words:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap()
    }

    pub fn write(&self, name: &str, text: &str) {
        fs::write(self.at(name), text).unwrap();
    }

    pub fn remove(&self, name: &str) {
        fs::remove_file(self.at(name)).unwrap();
    }

    pub fn state(&self) -> Value {
        serde_json::from_str(&self.read("state/state.json")).unwrap()
    }

    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.at(name)).unwrap_or_default()
    }

    /// The file NAME in the directory of the release 0.3.NUMBER of COMMIT.
    pub fn run_file(&self, number: u8, commit: &str, name: &str) -> String {
        format!("state/runs/0.3.{number}-{commit}/{name}")
    }

    /// The file NAME of the stored programs of the release 0.3.NUMBER of COMMIT.
    pub fn stored(&self, number: u8, commit: &str, name: &str) -> String {
        format!("state/programs/0.3.{number}-{commit}/{name}")
    }

    /// Returns the names in the log of steps and empties it.
    pub fn ran(&self) -> Vec<String> {
        let all = self.read("runs");
        let _ = fs::remove_file(self.at("runs"));
        let name = |line: &str| line.split(' ').next().unwrap().to_owned();
        all.lines().map(name).collect()
    }

    pub fn wait_for(&self, name: &str) {
        for _ in 0..600 {
            if self.at(name).exists() {
                return;
            }
            sleep(Duration::from_millis(50));
        }
        panic!("{name} does not come");
    }
}

pub const BUILDS: [&str; 4] = ["arm-1", "arm-2", "intel-1", "intel-2"];
pub const ALL: [&str; 6] = ["arm-1", "arm-2", "intel-1", "intel-2", "tests", "upgrade"];
pub const NONE: [&str; 0] = [];
