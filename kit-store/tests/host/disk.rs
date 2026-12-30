//! A full disk at one host stops no release for the others.

use super::cut::{behind, faulty, met, nth};
use super::*;

/// No space, no quota, a read-only file system and a failed transfer.
const ERRORS: [i32; 4] = [28, 122, 30, 5];
const CHECKS: &str = "store-1/store/c1.tool/subscriptions/c1/tool/checks";
const SELECTION: &str = "store-1/store/c1.tool/subscriptions/c1/tool/selection.json";
const LAID: &str = "store-1/lays/one.page.json";
const OWN: &str = "store-1/checks/c1/tool/own/says";
const UPSTREAM: &str = "echo 'upstream: Input/output error (os error 5)'";

impl Fleet {
    /// `meets` returns h1's status after a pass in which the first `call` matching the host-relative `dir` fails with `error`.
    fn meets(&self, call: &str, dir: &str, error: i32) -> String {
        self.meets_at(call, dir, &nth(error, 1)).0
    }

    fn meets_at(&self, call: &str, dir: &str, errors: &str) -> (String, bool) {
        let dir = self.host.dir.join(dir);
        let faults = [format!("{call}={}", dir.display()), errors.to_owned()];
        let out = behind(&faults, &self.host, &self.at(1, &["pass"]));
        (text(&self.on(1, &["status"]).stdout), met(&out))
    }

    fn trial_of(&self, release: u64) -> Value {
        let report = json_at(&self.host.dir.join("channel/hosts/h1.json"));
        let mut trials = report["trials"].as_array().unwrap().iter();
        trials.find(|t| t["release"] == release).unwrap().clone()
    }

    fn waits_at_h1(&self, error: i32, said: &str) -> Value {
        let trial = self.trial_of(2);
        assert_eq!(trial["verdict"], "waits", "{trial} {said}");
        let why = trial["why"].as_str().unwrap();
        assert!(why.ends_with(&format!("(os error {error})")), "{trial}");
        let said = self.advance();
        assert!(said.contains(" release 2 waits at h1: h1: "), "{said}");
        trial["kind"].clone()
    }

    fn waits_for_its_host(&self, error: i32, said: &str) {
        assert_eq!(self.waits_at_h1(error, said), "host", "{said}");
    }

    fn is_stopped(&self, said: &str) {
        assert_eq!(self.trial_of(2)["verdict"], "failed", "{said}");
        let said = self.advance();
        assert!(said.contains(" release 2 is stopped: h1: "), "{said}");
    }

    /// The state that `owed` gives the campaign `name` of h1 with the kit `kit`.
    fn owed_at_h1(&self, name: &str, kit: &str) -> Value {
        self.expect(&[["h1", name, owed::DAY, kit, "-", "-"]]);
        self.owed(true)[name]["state"].clone()
    }

    /// Makes the next try of h1 due, behind a pass that comes ahead of its time and tries nothing.
    fn due(&self, record: &str, of: &str) {
        let record = self.host.dir.join(record);
        let last = json_at(&record)[of].clone();
        if last.is_null() || last["interrupted"] == true {
            return;
        }
        self.pass(1);
        assert_eq!(json_at(&record)[of]["attempts"], last["attempts"]);
        change(&record, |held| held[of]["at"] = ago(120).into());
        let joins = fs::read_dir(self.host.dir.join("store-1/joins")).unwrap();
        for join in joins.map(|join| join.unwrap().path()) {
            if join.extension().is_some_and(|end| end == "json") {
                change(&join, |laid| laid["join"]["since"] = ago(240).into());
            }
        }
    }

    /// C1 gives its checks one second.
    fn hurried(&self, check: &str) {
        let file = self.host.dir.join("c1.json");
        change(&file, |join| join["check_seconds"] = 1.into());
        looked::passes(&self.on(1, &["join", file.to_str().unwrap()]));
        script(&self.host.dir.join(OWN), check);
        self.ship(2, "h1 / *");
    }
}

/// Rejects a host that calls a release failed where its own disk took no copy of it, and one that stays on the earlier release behind that.
#[test]
fn a_release_that_the_store_has_no_room_for_waits_for_whoever_keeps_the_host() {
    let fleet = Fleet::new();
    fleet.ship(2, "h1 / *");
    for (tries, error) in (1..).zip(ERRORS) {
        let said = fleet.meets("MAKE", "store-1/store/c1.tool/releases", error);
        assert!(said.contains("runs release 1. release 2 failed "), "{said}");
        fleet.waits_for_its_host(error, &said);
        let held = json_at(&fleet.host.dir.join(SELECTION));
        assert_eq!(held["failure"]["attempts"], tries, "{held}");
        assert_eq!(fleet.owed_at_h1("c1", "tool"), "waiting", "{said}");
        fleet.due(SELECTION, "failure");
    }
    fleet.pass(1);
    assert_eq!(fleet.work(1, 5), "release 2 x");
    fleet.pass(1);
    let said = fleet.advance();
    assert!(said.contains("release 2 goes on to *"), "{said}");
}

#[test]
fn a_copy_or_a_record_that_the_disk_does_not_take_comes_with_a_later_pass() {
    for (place, places) in [("registry/tool", 1), ("subscriptions/c1/tool", 6)] {
        let place = format!("store-1/store/c1.tool/{place}");
        for turn in 1.. {
            let fleet = Fleet::new();
            fleet.ship(2, "h1 / *");
            let (said, met) = fleet.meets_at("MAKE", &place, &nth(28, turn));
            if fleet.work(1, 1) != "release 2 x" {
                assert!(said.contains("(os error 28)"), "{place} {turn}: {said}");
                fleet.waits_at_h1(28, &said);
                let state = fleet.owed_at_h1("c1", "tool");
                assert_eq!(state, "waiting", "{place} {turn}: {said}");
                fleet.due(SELECTION, "failure");
                fleet.pass(1);
                assert_eq!(fleet.work(1, 1), "release 2 x", "{place} {turn}");
            }
            if !met {
                assert!(turn > places, "{place} {turn}");
                break;
            }
        }
    }
}

/// H1 with campaign `one` has the page `first`, and the page `second` is on trial there.
fn a_second_page() -> Fleet {
    let fleet = pages(&[&["one"], &["two"]]);
    let ship = |text: &str, stages: &[&str]| {
        let out = fleet.ship_page(text, stages);
        assert!(out.status.success(), "{out:?}");
    };
    ship("first", &["--urgent", "a made reason"]);
    fleet.pass(1);
    ship("second", &["--stages", "h1 / *"]);
    fleet
}

#[test]
fn a_page_that_the_disk_does_not_take_waits_for_whoever_keeps_the_host() {
    let fleet = a_second_page();
    for error in ERRORS {
        let said = fleet.meets("MAKE", "store-1/lays/one.page.back", error);
        assert!(
            said.contains("The files of release 2 were not laid"),
            "{said}"
        );
        fleet.waits_for_its_host(error, &said);
        assert_eq!(fleet.page("one"), "first");
        assert_eq!(fleet.owed_at_h1("one", "page"), "waiting", "{said}");
        fleet.due(LAID, "refusal");
    }
    let report = fleet.host.dir.join("channel/hosts/h1.json");
    change(&report, |report| {
        report["directories"][0]["refusal"]["since"] = ago(90).into()
    });
    let mut command = fleet.host.command();
    let command = command.args(["fleet", &fleet.host.path("channel.json"), "--json"]);
    let said: Value = serde_json::from_slice(&command.output().unwrap().stdout).unwrap();
    assert_eq!(said["channels"][0]["late"][0]["kind"], "host", "{said}");
    fleet.pass(1);
    assert_eq!(fleet.page("one"), "second");
}

/// OS error 28 on `hold-lay/10:15.txt` produces a late row of kind `host` even though the path resembles a timed hold.
#[test]
fn a_late_lay_that_the_disk_ended_has_its_row_whatever_its_file_is_called() {
    let fleet = pages(&[&["one"], &["two"]]);
    for (text, stages) in [
        ("first", ["--urgent", "a made reason"]),
        ("second", ["--stages", "h1 / *"]),
    ] {
        let tree = fleet.draft(text, text);
        let note = Path::new(&tree).join("hold-lay/10:15.txt");
        directory(note.parent().unwrap()).unwrap();
        fs::write(note, text).unwrap();
        fleet.ship_draft(&tree, &stages);
        if text == "first" {
            fleet.pass(1);
        }
    }
    let said = fleet.meets("MAKE", "store-1/lays/one.page.back/hold-lay", 28);
    assert!(said.contains("hold-lay/10:15.txt"), "{said}");
    fleet.waits_for_its_host(28, &said);
    let report = fleet.host.dir.join("channel/hosts/h1.json");
    change(&report, |report| {
        report["directories"][0]["refusal"]["since"] = ago(191).into()
    });
    let words = ["fleet", &fleet.host.path("channel.json"), "--json"];
    let said: Value = serde_json::from_str(&fleet.host.ok(&words)).unwrap();
    assert_eq!(said["channels"][0]["late"][0]["kind"], "host", "{said}");
}

#[test]
fn a_passed_check_whose_record_the_disk_does_not_take_waits_for_whoever_keeps_the_host() {
    let fleet = Fleet::new();
    fleet.ship(2, "h1 / *");
    let said = fleet.meets("MAKE", CHECKS, 28);
    fleet.waits_for_its_host(28, &said);
    fleet.due(SELECTION, "failure");
    for (attempt, error) in (2..).zip(ERRORS) {
        let evidence = format!("{CHECKS}/attempt-{attempt}/evidence.md");
        let said = fleet.meets("WRITE", &evidence, error);
        assert!(said.contains(&format!("exit status: {error}")), "{said}");
        fleet.waits_for_its_host(error, &said);
        fleet.due(SELECTION, "failure");
    }
    fleet.meets("WRITE", &format!("{CHECKS}/attempt-6/output.log"), 28);
    assert_eq!(fleet.work(1, 1), "release 2 x");
    let [request, evidence] = ["instruction.md", "evidence.md"]
        .map(|name| fleet.host.path(&format!("{CHECKS}/attempt-6/{name}")));
    let faults = [format!("WRITE={evidence}"), nth(28, 1)];
    let store = fleet.host.path("store-1");
    let words = ["check", &*store, &request, &evidence];
    let out = behind(&faults, &fleet.host, &fleet.at(1, &words));
    assert_eq!(out.status.code(), Some(28), "{out:?}");
    // `pass` reports disk error 28 as exit status 1.
    let faults = [format!("MAKE={}", fleet.host.path("store-1")), nth(28, 1)];
    let out = behind(&faults, &fleet.host, &fleet.at(1, &["pass"]));
    assert_eq!(out.status.code(), Some(1), "{out:?}");
}

#[test]
fn a_look_of_the_checks_that_fails_waits_for_whoever_keeps_the_host() {
    let fleet = Fleet::new();
    fleet.ship(2, "h1 / *");
    let releases = fleet.host.dir.join("store-1/store/c1.tool/releases");
    let trees = || -> Vec<_> {
        let all = fs::read_dir(&releases).unwrap();
        all.map(|tree| tree.unwrap().path()).collect()
    };
    let first = trees();
    fleet.meets("MAKE", CHECKS, 28);
    fleet.due(SELECTION, "failure");
    let tree = trees().into_iter().find(|tree| !first.contains(tree));
    let program = tree.unwrap().join("bin/tool");
    for (attempt, path) in (2..).zip([Path::new(OWN), &program, Path::new("evidence.md")]) {
        let path = match path.ends_with("evidence.md") {
            true => format!("{CHECKS}/attempt-{attempt}/evidence.md"),
            false => path.to_str().unwrap().to_owned(),
        };
        let said = fleet.meets("LOOK", &path, 5);
        fleet.waits_for_its_host(5, &said);
        fleet.due(SELECTION, "failure");
    }
    let said = fleet.pass(1);
    assert_eq!(fleet.work(1, 1), "release 2 x", "{said}");
}

/// `ERRORS=0,28,28` lets the verifier write the first log line, then injects error 28 when the verifier writes its record and again when it logs
/// the write failure. The last line of the log is the one of the check then, and it names another error.
#[test]
fn a_verifier_whose_error_the_disk_does_not_take_waits_for_whoever_keeps_the_host() {
    let fleet = Fleet::new();
    script(&fleet.host.dir.join(OWN), UPSTREAM);
    fleet.ship(2, "h1 / *");
    let attempt = fleet.host.dir.join(CHECKS).join("attempt-2");
    let below = format!("BELOW={}", attempt.display());
    let faults = [below, "ERRORS=0,28,28".into(), "QUIET=1".into()];
    behind(&faults, &fleet.host, &fleet.at(1, &["pass"]));
    let log = fs::read_to_string(attempt.join("output.log")).unwrap();
    assert!(log.ends_with("upstream: Input/output error (os error 5)\n"));
    let said = text(&fleet.on(1, &["status"]).stdout);
    assert!(said.contains("exit status: 28"), "{said}");
    fleet.waits_for_its_host(28, &said);
}

/// A failed check names its output. Rejects a fleet that takes a line of it for a timed hold, and so names no fault behind more than an hour.
#[test]
fn a_wait_for_the_disk_calls_somebody_whatever_the_check_printed() {
    let fleet = Fleet::new();
    let line = "No hold-lay is active. Verification ended at 10:15.";
    script(&fleet.host.dir.join(OWN), &format!("echo '{line}'"));
    fleet.ship(2, "h1 / *");
    let attempt = format!("{CHECKS}/attempt-2");
    let (said, _) = fleet.meets_at("BELOW", &attempt, "ERRORS=0,28,28");
    fleet.waits_for_its_host(28, &said);
    let trial = fleet.trial_of(2);
    assert!(trial["why"].as_str().unwrap().contains(line), "{trial}");
    fleet.head_with("tool", |row| row["staged"]["since"] = ago(191).into());
    let said = fleet.says();
    let fault = "FAULT of ours: tool release 2 has not gone on";
    assert!(said.contains(fault), "{said}");
}

/// Only the SIGKILL on attempt 3 counts as an interruption; the earlier attempts ended with OS error 28 or a timeout.
#[test]
fn a_try_that_the_disk_ended_is_no_cut_one() {
    for full in [2, 1] {
        let fleet = Fleet::new();
        let [once, sleeps] = ["once", "sleeps"].map(|name| fleet.host.path(name));
        let kill = "read -r _ _ _ pass _ </proc/$PPID/stat; kill -9 $pass; exit 1";
        fleet.hurried(&format!(
            "[ ! -e {sleeps} ] || sleep 60\n[ -e {once} ] || {{ : > {once}; {kill}; }}"
        ));
        for _ in 0..full {
            let said = fleet.meets("MAKE", "store-1/store/c1.tool/releases", 28);
            fleet.waits_for_its_host(28, &said);
            fleet.due(SELECTION, "failure");
        }
        if full == 1 {
            fs::write(&sleeps, "").unwrap();
            let said = fleet.pass(1);
            assert_eq!(fleet.trial_of(2)["kind"], "time", "{said}");
            fs::remove_file(&sleeps).unwrap();
        }
        let out = fleet.on(1, &["pass"]);
        assert_eq!(out.status.signal(), Some(9), "{full}: {out:?}");
        let held = json_at(&fleet.host.dir.join(SELECTION));
        assert_eq!(held["failure"]["interrupted"], true, "{held}");
        assert_eq!(held["failure"]["attempts"], 3, "{held}");
        fleet.publish("freeze", &["a doubt"]);
        fleet.pass(1);
        let trial = fleet.trial_of(2);
        assert_eq!(trial["verdict"], "waits", "{full}: {trial}");
        fleet.publish("lift", &[]);
        let said = fleet.pass(1);
        assert_eq!(fleet.work(1, 1), "release 2 x", "{full}: {said}");
    }
}

/// A program can print the error of another machine. Rejects a host that takes the words of a check, an `after` or a `used` for an error of its
/// own disk, and so waits for ever with a release that is at fault.
#[test]
fn an_error_of_a_disk_in_the_words_of_a_program_excuses_no_release() {
    let fleet = Fleet::new();
    fleet.hurried(&format!("{UPSTREAM}; sleep 60"));
    let said = fleet.pass(1);
    let trial = fleet.trial_of(2);
    let word = (&trial["verdict"], &trial["kind"]);
    assert_eq!(word, (&json!("waits"), &json!("time")), "{trial} {said}");
    let said = fleet.pass(1);
    assert_eq!(fleet.trial_of(2)["verdict"], "slow", "{said}");

    let fleet = a_second_page();
    let after = fleet.host.dir.join("store-1/checks/one/page/after");
    script(&after, &format!("{UPSTREAM}; exit 1"));
    let said = fleet.pass(1);
    assert!(said.contains("upstream: "), "{said}");
    fleet.is_stopped(&said);

    let fleet = a_second_page();
    let broken = fleet.host.dir.join("broken");
    let ends = format!("[ ! -e {} ] || {{ {UPSTREAM}; exit 1; }}", broken.display());
    script(&fleet.host.dir.join("used"), &format!("{ends}; echo 0"));
    let file = fleet.host.dir.join("one.json");
    change(&file, |join| join["used"] = "used".into());
    looked::passes(&fleet.on(1, &["join", file.to_str().unwrap()]));
    fleet.pass(1);
    assert_eq!(fleet.page("one"), "second");
    fs::write(&broken, "").unwrap();
    let said = fleet.pass(1);
    fleet.is_stopped(&said);
}

#[test]
fn a_release_that_fills_the_disk_leaves_room_for_the_count_and_the_report() {
    let fleet = a_second_page();
    let used = fleet.host.dir.join("jobs");
    let count = "[ ! -e JOBS ] || exec dd if=JOBS 2>/dev/null; echo 0";
    let count = count.replace("JOBS", used.to_str().unwrap());
    script(&fleet.host.dir.join("used"), &count);
    let one = fleet.host.dir.join("one.json");
    change(&one, |join| join["used"] = "used".into());
    fleet.host.own("own");
    fleet.host.join_file("zz", "v1", &json!({"says": "says"}));
    for join in ["one.json", "zz.json"] {
        looked::passes(&fleet.on(1, &["join", &fleet.host.path(join)]));
    }
    fleet.host.ship("echo release 1 \"$@\"");
    fleet.publish("sign", &["tool"]);
    fleet.pass(1);
    assert_eq!(fleet.page("one"), "second");
    let tree = fleet.host.dir.join("large");
    script(&tree.join("bin/tool"), "echo release 2 \"$@\"");
    let fill = format!("head -c 2000000 /dev/urandom > '{}/blob'", tree.display());
    let fill = Command::new("sh").args(["-c", &fill]).status();
    assert!(fill.unwrap().success());
    let tree = tree.to_str().unwrap();
    fleet.publish("ship", &["tool", "v1", tree, "says", "--stages", "h1 / *"]);
    fs::write(used, "9\n").unwrap();
    let faults = [format!("CROWDED={}", fleet.host.path("store-1/tmp"))];
    let out = behind(&faults, &fleet.host, &fleet.at(1, &["pass"]));
    assert!(out.status.success(), "{out:?}");
    let said = text(&fleet.on(1, &["status"]).stdout);
    assert!(said.contains("release 2 did not arrive"), "{said}");
    let report = json_at(&fleet.host.dir.join("channel/hosts/h1.json"));
    let trials = report["trials"].as_array().unwrap();
    let trial = |kit| trials.iter().find(|t| t["kit"] == kit && t["release"] == 2);
    assert_eq!(trial("page").unwrap()["verdict"], "passed", "{report}");
    let why = &trial("tool").unwrap()["why"];
    assert!(why.as_str().unwrap().contains("No space left"), "{why}");

    let open = fleet.host.dir.join("open");
    let report = fleet.host.dir.join("channel/hosts/h1.json");
    change(&one, |join| {
        join["ready"] = "ready".into();
        join["used"] = Value::Null;
    });
    for (text, ends, why) in [
        ("third", "chmod 500", "Permission denied"),
        ("fourth", "rm -r", "it is gone"),
    ] {
        let ends = format!(
            "[ -e {} ] || {{ {ends} \"${{TMPDIR%/*}}\"; exit 1; }}",
            open.display()
        );
        script(&fleet.host.dir.join("ready"), &ends);
        looked::passes(&fleet.on(1, &["join", &fleet.host.path("one.json")]));
        let out = fleet.ship_page(text, &["--stages", "h1 / *"]);
        assert!(out.status.success(), "{out:?}");
        let said = fleet.pass(1);
        let fault = said
            .lines()
            .find(|line| line.contains(" in working directory: "));
        assert!(fault.is_some_and(|fault| fault.contains(why)), "{said}");
        fs::write(&open, "").unwrap();
        if text == "third" {
            fleet.due(LAID, "refusal");
        }
        let before = json_at(&report)["at"].clone();
        let said = fleet.pass(1);
        assert_eq!(fleet.page("one"), text, "{said}");
        assert_ne!(json_at(&report)["at"], before, "{said}");
        fs::remove_file(&open).unwrap();
    }
}

/// Each creation in `store/lays` meets `ENOSPC` once. The next pass lays release 2 by the same go.
#[test]
fn a_go_outlives_a_lay_that_the_disk_did_not_take() {
    for turn in 1.. {
        let whole = Whole::new();
        let tick = ("ops/tick", TICK);
        let intake = whole.waits_for("KIT-STORE-GO");
        whole.ship(&[("LEAD.md", "read this\n"), tick]);
        whole.host.pass();
        whole.ship(&[("LEAD.md", "read that\n"), tick]);
        whole.host.pass();
        says(intake.join("KIT-STORE-GO"), "release 2\n").unwrap();
        let faults = [
            format!("MAKE={}", whole.host.path("store/lays")),
            nth(28, turn),
        ];
        let out = faulty(&faults, &whole.host, &["pass"]);
        let said = whole.host.pass();
        assert_eq!(whole.read("LEAD.md"), "read that\n", "{turn}: {said}");
        if !met(&out) {
            assert!(turn > 3);
            break;
        }
    }
}

#[test]
fn a_direct_release_whose_check_the_disk_does_not_take_did_not_fail_there() {
    let fleet = Fleet::new();
    fleet.direct();
    fleet.meets("MAKE", CHECKS, 28);
    let one = fleet.installed(1);
    let why = one["why"].as_str().unwrap();
    assert!(
        why.ends_with("(os error 28)") && one["failed"].is_null(),
        "{one}"
    );
    change(&fleet.host.dir.join("store-1/state.json"), |state| {
        state["installed"]["c1/tool"]["at"] = ago(2).into()
    });
    fleet.pass(1);
    assert_eq!(fleet.installed(1)["ready"], true);
}
