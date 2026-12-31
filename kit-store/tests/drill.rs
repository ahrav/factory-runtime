use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::PathBuf;
use std::process::{Command, Stdio};
mod common;
use common::TempDir;

/// `systemctl --user start kit-drill.service` passes the `ExecStart` outcome to `ExecStopPost` as `SERVICE_RESULT`: `success` for
/// status 0, `exit-code` for 1–127, and `signal` for 128 or greater.
const SYSTEMCTL: &str = r#"#!/bin/bash
[ "$XDG_RUNTIME_DIR" = "$LOGIN/run" ] || exit 0
echo "$*" >> "$LOGIN/calls"
[ "$*" = "--user start kit-drill.service" ] || exit 0
unit=$HOME/.config/systemd/user/kit-drill.service result=success
$(sed -n 's/^ExecStart=//p' "$unit"); status=$?
[ $status = 0 ] || result=exit-code
[ $status -lt 128 ] || result=signal
[ ! -e "$LOGIN/full" ] || { ulimit -f 0; trap '' XFSZ; }
[ ! -e "$LOGIN/cut" ] || PATH=$LOGIN/cut:$PATH
SERVICE_RESULT=$result $(sed -n 's/^ExecStopPost=//p' "$unit") && [ $result = success ]
"#;

const SYSTEMD: &str = r#"#!/bin/bash
while [ -e "$HOME" ]; do sleep 0.1; done
"#;

const LOSS: &str = r#"#!/bin/bash
cp "$LOGIN/.local/share/kit-drill/outcome.json" "$LOGIN/seen"
[ "$HOME" != "$LOGIN" ] && [ "$XDG_RUNTIME_DIR" = "$HOME/run" ] || { echo "it calls the login's manager"; exit 1; }
[ -z "$DBUS_SESSION_BUS_ADDRESS$XDG_CONFIG_HOME$XDG_STATE_HOME" ] || { echo "it has the login's places"; exit 1; }
mkdir -p "$HOME/.local/share/systemd/made/closed" "$TMPDIR/made"
touch "$HOME/.local/share/systemd/made/closed/file"; chmod 500 "$HOME/.local/share/systemd/made/closed"
echo "01:02:03 the machine is lost"
case $(cat "$LOGIN/loss") in
kill) kill -9 $PPID; exit ;;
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
        login.program("checkout/two-roles.sh", "#!/bin/sh\n");
        login.program("bin/systemctl", SYSTEMCTL);
        login.program("bin/systemd", SYSTEMD);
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
        let mut writer = Command::new("sh");
        writer.args(["-c", "exec cat >\"$0\""]).arg(&path);
        let mut writer = writer.stdin(Stdio::piped()).spawn().unwrap();
        let mut input = writer.stdin.take().unwrap();
        input.write_all(text.as_bytes()).unwrap();
        drop(input);
        assert!(writer.wait().unwrap().success());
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
    fn call(&self, program: PathBuf, words: &[&str]) -> (bool, String) {
        let path = std::env::var("PATH").unwrap();
        let out = Command::new(program)
            .args(words)
            .env("LOGIN", self.0.path())
            .env("HOME", self.0.path())
            .env("PATH", format!("{}:{path}", self.at("bin").display()))
            .env("XDG_RUNTIME_DIR", self.at("run"))
            .env("XDG_CONFIG_HOME", self.at(".config"))
            .env("XDG_STATE_HOME", self.at(".local/state"))
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/dev/null")
            .env("TMPDIR", self.0.path())
            .output()
            .unwrap();
        let said = [out.stdout, out.stderr].concat();
        (out.status.success(), String::from_utf8(said).unwrap())
    }
    fn drill(&self, words: &[&str]) -> (bool, String) {
        self.call(self.at("checkout/drill.sh"), words)
    }
    fn outcome(&self) -> Value {
        let text = fs::read_to_string(self.at(".local/share/kit-drill/outcome.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    }
    fn outcome_during_the_drill(&self) -> Value {
        serde_json::from_str(&fs::read_to_string(self.at("seen")).unwrap()).unwrap()
    }
    fn is_good(&self) -> bool {
        let text = fs::read(self.at(".local/share/kit-drill/outcome.json"));
        reader(&text.unwrap_or_default()).0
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
    fn has_made_files(&self) -> bool {
        self.at(".local/share/kit-drill/home").exists()
    }
}

fn text(name: &str) -> String {
    fs::read_to_string(common::tree().join("kit-store").join(name)).unwrap()
}

fn reader(outcome: &[u8]) -> (bool, String) {
    let readme = text("README.md");
    let cat = "ssh HOST cat .local/share/kit-drill/outcome.json | ";
    let behind_the_pipe = readme.lines().find_map(|line| line.strip_prefix(cat));
    let mut shell = Command::new("sh")
        .args(["-c", behind_the_pipe.unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut input = shell.stdin.take().unwrap();
    input.write_all(outcome).unwrap();
    drop(input);
    let out = shell.wait_with_output().unwrap();
    (out.status.success(), String::from_utf8(out.stdout).unwrap())
}

fn seconds(time: &Value) -> i64 {
    let mut date = Command::new("date");
    let out = date.args(["-u", "+%s", "-d", time.as_str().unwrap()]);
    let out = String::from_utf8(out.output().unwrap().stdout).unwrap();
    out.trim().parse().unwrap()
}

fn holds_for(outcome: &Value) -> i64 {
    seconds(&outcome["good_until"]) - seconds(&outcome["at"])
}

const FORTNIGHT: i64 = 14 * 86_400;

#[test]
fn a_drill_follows_the_store_and_its_removal_leaves_the_login_as_it_was() {
    let login = Login::new();
    for name in [
        ".config/systemd/user/kit-store.timer",
        ".config/systemd/user/kit-drill-mine.timer",
        ".config/systemd/user/timers.target.wants/kit-drill-mine.timer",
        ".local/share/systemd/kit-drill-mine/config.json",
        ".local/state/kit-drill-mine/record",
    ] {
        login.program(name, "");
    }
    let before = login.entries();
    let (passed, said) = login.drill(&["setup"]);
    assert!(passed && said.contains("\"passed\""), "{said}");
    let first = login.outcome();
    assert_eq!(first["build"], "one");
    assert_eq!(first["seconds"], 23);
    assert_eq!(first["why"], json!([]));
    assert_eq!(holds_for(&first), FORTNIGHT);
    assert!(login.is_good() && !login.has_made_files());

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
    let units = calls.split_whitespace().filter(|word| word.contains('.'));
    let units: BTreeSet<_> = units.collect();
    let own = BTreeSet::from(["kit-drill.service", "kit-drill.timer"]);
    assert_eq!(units, own, "{calls}");
    assert_eq!(calls.matches("daemon-reload").count(), 2, "{calls}");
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
        assert_eq!(holds_for(&outcome), 0);
        assert_eq!(outcome["seconds"], Value::Null);
        assert_eq!(outcome["build"], "one");
        let why = outcome["why"].to_string();
        let result = format!("the unit ended with: {result}");
        assert!(why.contains(&result) && why.contains(fault), "{why}");
        assert!(!why.contains("a line of fleet"), "{why}");
        assert!(!login.is_good() && !login.has_made_files());
        login.loss("pass");
        assert!(login.drill(&["run"]).0);
        assert_eq!(login.outcome()["outcome"], "passed");
    }
}

#[test]
fn a_drill_at_work_cuts_the_outcome_before_it_to_an_hour_and_extends_none() {
    let login = Login::new();
    assert!(login.drill(&["setup"]).0);
    let first = login.outcome_during_the_drill();
    assert_eq!(first["outcome"], "running");
    assert_eq!(holds_for(&first), 0);

    login.loss("fail");
    assert!(!login.drill(&["run"]).0);
    assert_eq!(holds_for(&login.outcome_during_the_drill()), 3_600);

    let failed = login.outcome();
    assert!(!login.drill(&["run"]).0);
    let again = login.outcome_during_the_drill();
    assert_eq!(again["good_until"], failed["good_until"]);
}

#[test]
fn a_drill_with_no_outcome_no_time_or_no_program_does_not_pass() {
    let login = Login::new();
    assert!(login.drill(&["setup"]).0);
    fs::write(login.at("full"), "").unwrap();
    assert!(!login.drill(&["run"]).0);
    assert!(!login.at(".local/share/kit-drill/outcome.json").exists());
    assert!(!login.is_good() && !login.has_made_files());
    fs::remove_file(login.at("full")).unwrap();

    assert!(login.drill(&["run"]).0 && login.is_good());
    login.program("cut/date", "#!/bin/sh\nexit 1\n");
    login.loss("fail");
    assert!(!login.drill(&["run"]).0);
    assert!(!login.is_good(), "`end` was cut off behind a failed drill");
    fs::remove_dir_all(login.at("cut")).unwrap();
    login.loss("pass");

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
fn the_line_of_the_readme_reads_no_file_a_cut_one_and_a_past_date_as_bad() {
    let file = |until: &str| {
        let file = json!({"outcome": "passed", "good_until": until, "why": []});
        file.to_string().into_bytes()
    };
    let ahead = file("2999-01-01T00:00:00Z");
    assert_eq!(reader(&ahead), (true, "true\n".to_owned()));
    let past = file("2026-12-28T00:00:00Z");
    assert_eq!(reader(&past), (false, "false\n".to_owned()));
    let answers = "jq 1.6 ends -e with 0 where it prints nothing";
    assert_eq!(reader(b""), (false, "false\n".to_owned()), "{answers}");
    for end in 1..ahead.len() {
        let cut = &ahead[..end];
        assert!(!reader(cut).0, "{}", String::from_utf8_lossy(cut));
    }
}

#[test]
fn a_rehearsal_that_fails_removes_no_unit_of_the_store() {
    for script in ["rehearse-loss.sh", "rehearse-rotation.sh"] {
        let login = Login::new();
        for name in ["kit-store.service", "kit-store.timer"] {
            login.program(&format!(".config/systemd/user/{name}"), "");
        }
        let before = login.entries();
        let script = common::tree().join("kit-store").join(script);
        let (passed, said) = login.call(script, &["/bin/false", "kit"]);
        assert!(!passed, "{said}");
        assert_eq!(login.entries(), before);
        let calls = fs::read_to_string(login.at("calls")).unwrap();
        assert!(!calls.contains("kit-store"), "{calls}");
    }
}

#[test]
fn the_rehearsal_of_a_loss_runs_the_commands_of_the_readme() {
    let readme = text("README.md");
    let part = readme.split_once("### A lost key, with the machine that held it\n");
    let steps = part.unwrap().1.split_once("\n[The decision]").unwrap().0;
    let commands = ["kit-store ", "kit-store/", "jq "];
    // `rehearse-loss.sh` takes the program that `build.sh` makes as its argument.
    let given = "kit-store/build.sh ";
    let steps: BTreeSet<_> = steps
        .split('`')
        .skip(1)
        .step_by(2)
        .map(|span| span.replace('\n', " "))
        .filter(|span| commands.iter().any(|start| span.starts_with(start)))
        .filter(|span| !span.starts_with(given))
        .collect();
    let runs: BTreeSet<_> = text("rehearse-loss.sh")
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .filter_map(|line| line.split(" #").next())
        .flat_map(|code| code.split("by_hand '").skip(1))
        .map(|rest| rest.split('\'').next().unwrap().to_owned())
        .collect();
    assert_eq!(steps, runs);
    assert_eq!(steps.len(), 6, "{steps:?}");
}
