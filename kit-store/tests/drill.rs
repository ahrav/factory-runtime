//! These tests run `kit-store/drill.sh` with test doubles for `systemctl`, `rehearse-loss.sh`, and `rehearse-rotation.sh`.

use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::PathBuf;
use std::process::Command;
mod common;
use common::TempDir;

/// `systemctl --user start kit-drill.service` passes the `ExecStart` outcome to `ExecStopPost` as `SERVICE_RESULT`: `success` for
/// status 0, `exit-code` for 1–127, and `signal` for 128 or greater.
const SYSTEMCTL: &str = r#"#!/bin/bash
echo "$*" >> "$HOME/calls"
[ "$*" = "--user start kit-drill.service" ] || exit 0
unit=$HOME/.config/systemd/user/kit-drill.service result=success
$(sed -n 's/^ExecStart=//p' "$unit"); status=$?
[ $status = 0 ] || result=exit-code
[ $status -lt 128 ] || result=signal
[ ! -e "$HOME/full" ] || { ulimit -f 0; trap '' XFSZ; }
SERVICE_RESULT=$result $(sed -n 's/^ExecStopPost=//p' "$unit") && [ $result = success ]
"#;

const LOSS: &str = r#"#!/bin/bash
units=$HOME/.config/systemd/user stores=$HOME/.local/share/systemd
mkdir -p "$units/timers.target.wants" "$stores/$2-1/closed" "$HOME/.local/state/$2-1" "$TMPDIR/$2.made"
touch "$units/$2-1.service" "$stores/$2-1/closed/file"; chmod 500 "$stores/$2-1/closed"
ln -s "$units/$2-1.timer" "$units/timers.target.wants/$2-1.timer"
echo "01:02:03 the machine is lost"
case $(cat "$HOME/loss") in
kill) kill -9 $PPID; sleep 1 ;;
fail) echo "rotate: a made fault"; echo "01:02:04 FAILED"; echo "a line of fleet"; exit 1 ;;
esac
echo "01:02:26 the first new release stands on five hosts, 23 s behind the loss"
"#;

struct Login(TempDir);

impl Login {
    fn new() -> Login {
        let login = Login(TempDir::new());
        login.program("checkout/drill.sh", &text("drill.sh"));
        login.program("checkout/rehearse-loss.sh", LOSS);
        login.program("checkout/rehearse-rotation.sh", "#!/bin/sh\n");
        login.program("checkout/on-host.sh", "#!/bin/sh\n");
        login.program("bin/systemctl", SYSTEMCTL);
        login.build("one");
        login.loss("pass");
        login
    }
    fn at(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }
    fn program(&self, name: &str, text: &str) {
        let path = self.at(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    fn build(&self, version: &str) {
        let store = ".local/share/systemd/kit-store";
        self.program(
            &format!("{store}/{version}"),
            &format!("#!/bin/sh\necho {version}\n"),
        );
        let store = self.at(store);
        let _ = fs::remove_file(store.join("program"));
        symlink(store.join(version), store.join("program")).unwrap();
    }
    fn loss(&self, ends_with: &str) {
        fs::write(self.at("loss"), ends_with).unwrap();
    }
    fn drill(&self, words: &[&str]) -> (bool, String) {
        let path = std::env::var("PATH").unwrap();
        let out = Command::new(self.at("checkout/drill.sh"))
            .args(words)
            .env("HOME", self.0.path())
            .env("PATH", format!("{}:{path}", self.at("bin").display()))
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("XDG_STATE_HOME")
            .output()
            .unwrap();
        let said = [out.stdout, out.stderr].concat();
        (out.status.success(), String::from_utf8(said).unwrap())
    }
    fn outcome(&self) -> Value {
        let text = fs::read_to_string(self.at(".local/share/kit-drill/outcome.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    }
    fn entries(&self) -> BTreeSet<PathBuf> {
        let mut found = BTreeSet::new();
        let mut open = vec![self.at(".config"), self.at(".local")];
        while let Some(dir) = open.pop() {
            for entry in fs::read_dir(dir).into_iter().flatten() {
                let path = entry.unwrap().path();
                if path.is_dir() && !path.is_symlink() {
                    open.push(path.clone());
                }
                found.insert(path);
            }
        }
        found
    }
    fn made(&self) -> Vec<PathBuf> {
        let scratch = self.at(".local/share/kit-drill/tmp");
        let of_a_drill = |path: &PathBuf| {
            let name = path.file_name().unwrap().to_str().unwrap();
            name.starts_with("kit-drill-") || *path == scratch
        };
        self.entries().into_iter().filter(of_a_drill).collect()
    }
}

fn text(name: &str) -> String {
    fs::read_to_string(common::tree().join("kit-store").join(name)).unwrap()
}

fn seconds(time: &Value) -> i64 {
    let mut date = Command::new("date");
    let out = date.args(["-u", "+%s", "-d", time.as_str().unwrap()]);
    let out = String::from_utf8(out.output().unwrap().stdout).unwrap();
    out.trim().parse().unwrap()
}

const FORTNIGHT: i64 = 14 * 86_400;

#[test]
fn a_drill_follows_the_store_and_its_removal_leaves_the_login_as_it_was() {
    let login = Login::new();
    for name in [
        ".config/systemd/user/kit-store.timer",
        ".config/systemd/user/kit-loss-rehearsal-7-1.timer",
        ".config/systemd/user/timers.target.wants/kit-loss-rehearsal-7-1.timer",
        ".local/share/systemd/kit-loss-rehearsal-7-1/config.json",
        ".local/state/kit-loss-rehearsal-7-1/record",
    ] {
        login.program(name, "");
    }
    let before = login.entries();
    let (passed, said) = login.drill(&["setup"]);
    assert!(passed && said.contains("\"passed\""), "{said}");
    let first = login.outcome();
    assert_eq!(first["build"], "one");
    assert_eq!(first["seconds"], 23);
    assert_eq!(first["why"], Value::Array(Vec::new()));
    let holds = seconds(&first["good_until"]) - seconds(&first["at"]);
    assert_eq!(holds, FORTNIGHT);
    assert_eq!(login.made(), Vec::<PathBuf>::new());

    login.build("two");
    assert!(login.drill(&["run"]).0);
    assert_eq!(login.outcome()["build"], "two");
    assert_ne!(login.outcome()["sum"], first["sum"]);
    fs::remove_file(login.at(".local/share/systemd/kit-store/two")).unwrap();

    let (removed, said) = login.drill(&["remove"]);
    assert!(removed, "{said}");
    assert_eq!(login.entries(), before);
    let calls = fs::read_to_string(login.at("calls")).unwrap();
    assert!(calls.contains("--user disable --now kit-drill.timer\n"));
    let other = ["kit-store", "rehearsal"].map(|word| calls.contains(word));
    assert_eq!(other, [false, false], "{calls}");
    assert!(!login.drill(&["run"]).0);
}

#[test]
fn a_drill_that_fails_or_is_killed_replaces_the_outcome_before_it() {
    let login = Login::new();
    assert!(login.drill(&["setup"]).0);
    for (word, result, fault) in [
        ("fail", "exit-code", "rotate: a made fault"),
        ("kill", "signal", "the machine is lost"),
    ] {
        login.loss(word);
        assert!(!login.drill(&["run"]).0);
        let outcome = login.outcome();
        assert_eq!(outcome["outcome"], "failed");
        assert_eq!(outcome["good_until"], outcome["at"]);
        assert_eq!(outcome["seconds"], Value::Null);
        assert_eq!(outcome["build"], "one");
        let why = outcome["why"].to_string();
        let result = format!("the unit ended with: {result}");
        assert!(why.contains(&result) && why.contains(fault), "{why}");
        assert!(!why.contains("a line of fleet"), "{why}");
        assert_eq!(login.made(), Vec::<PathBuf>::new());
        login.loss("pass");
        assert!(login.drill(&["run"]).0);
        assert_eq!(login.outcome()["outcome"], "passed");
    }
}

#[test]
fn a_drill_with_no_outcome_no_time_or_no_program_does_not_pass() {
    let login = Login::new();
    assert!(login.drill(&["setup"]).0);
    fs::write(login.at("full"), "").unwrap();
    assert!(!login.drill(&["run"]).0);
    assert!(!login.at(".local/share/kit-drill/outcome.json").exists());
    assert_eq!(login.made(), Vec::<PathBuf>::new());
    fs::remove_file(login.at("full")).unwrap();

    login.program(".local/share/kit-drill/rehearse-loss.sh", "#!/bin/sh\n");
    assert!(!login.drill(&["run"]).0);
    let why = login.outcome()["why"].to_string();
    assert!(why.contains("no first new release"), "{why}");

    fs::remove_file(login.at(".local/share/systemd/kit-store/program")).unwrap();
    assert!(!login.drill(&["run"]).0);
    let why = login.outcome()["why"].to_string();
    assert!(why.contains("is no program"), "{why}");
    let (set, said) = login.drill(&["setup"]);
    assert!(!set && said.contains("is no program"), "{said}");
}

#[test]
fn the_rehearsal_of_a_loss_runs_the_commands_of_the_readme() {
    let readme = text("README.md");
    let part = readme.split_once("### A lost key, with the machine that held it\n");
    let steps = part.unwrap().1.split_once("\n[The decision]").unwrap().0;
    let commands = ["kit-store ", "kit-store/", "jq "];
    let steps: BTreeSet<_> = steps
        .split('`')
        .skip(1)
        .step_by(2)
        .map(|span| span.replace('\n', " "))
        .filter(|span| commands.iter().any(|start| span.starts_with(start)))
        .collect();
    let script = text("rehearse-loss.sh");
    let runs = script.split("by_hand '").skip(1);
    let runs = runs.map(|rest| rest.split('\'').next().unwrap().to_owned());
    assert_eq!(steps, runs.collect());
    assert_eq!(steps.len(), 6, "{steps:?}");
}
