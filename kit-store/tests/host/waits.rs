//! For a waiting release, `fleet --json` reports the wait kind from the host report or infers it from the reported reason.

use super::*;

#[test]
fn a_go_in_a_closed_place_needs_a_hand() {
    let whole = signed();
    whole.next("2");
    whole.waits_for("KIT-STORE-GO");
    let why = "release 2 waits for the campaign's go";
    let camp = |kind: &str| whole.host.waits(("camp", 2), kind, kind, why);
    camp("campaign");
    let report = whole.host.dir.join("channel/hosts/made-host.json");
    let lacks = |text: &str| {
        change(&report, |report| {
            let asks = &mut report["directories"][0]["refusal"]["asks"];
            assert_eq!(asks["release"], 2);
            asks["lacks"] = text.into();
        });
    };
    lacks("KIT-STORE-GO is older than 60 minutes");
    camp("campaign");
    lacks("/x/KIT-STORE-GO is closed to others (mode 600), so nobody reads it");
    camp("hand");
    lacks("/x is closed to others (mode 700), so nobody reads a go in it");
    camp("hand");
    change(&report, |report| {
        report["directories"][0]["refusal"]["asks"]["given"] = true.into();
    });
    camp("campaign");
}

#[test]
fn a_long_rest_is_time_for_as_long_as_the_publisher_asked() {
    let (fleet, _) = owed::five_pages();
    let second = fleet.draft("second", "second");
    fleet.ship_draft(&second, &["--stages", "h1", "--rest", "2880"]);
    fleet.pass(1);
    fleet.age(1, 47 * 60);
    let state = fleet.host.dir.join("store-1/state.json");
    change(&state, |state| state["reported"] = Value::Null);
    fleet.pass(1);
    let why = "2880 minutes without a fault are asked";
    fleet.host.waits(("page", 2), "time", "time", why);
}

/// Writes an empty word with mode 0644, whatever the umask is.
fn empty(path: &Path) {
    fs::write(path, "").unwrap();
    fs::set_permissions(path, Permissions::from_mode(0o644)).unwrap();
}

impl Host {
    /// Makes the directory of CAMPAIGN's words for STORE. `said` and that directory have mode 0755, whatever the umask is.
    fn words_of(&self, store: &str, campaign: &str) -> PathBuf {
        let said = self.dir.join("said");
        let own = said.join(campaign);
        fs::create_dir_all(&own).unwrap();
        for dir in [&said, &own] {
            fs::set_permissions(dir, Permissions::from_mode(0o755)).unwrap();
        }
        std::os::unix::fs::symlink(said, self.dir.join(store).join("words")).unwrap();
        own
    }

    pub fn faults_of_ours(&self) -> Vec<String> {
        let file = self.path("channel.json");
        let fleet = |more: &[&str]| {
            let mut command = self.command();
            let out = command.args(["fleet", &file]).args(more).output();
            text(&out.unwrap().stdout)
        };
        let all: Value = serde_json::from_str(&fleet(&["--json"])).unwrap();
        let rows = |name: &str| all["channels"][0][name].as_array().unwrap().clone();
        let late = rows("late").into_iter().map(|row| {
            let (host, kind) = (&row["host"], &row["kind"]);
            let part = format!(
                "{host}: {}/{}: release {}",
                row["campaign"], row["kit"], row["release"]
            );
            (part.replace('"', "") + " has waited", kind.clone())
        });
        let trials = rows("trials").into_iter().filter(|row| row["late"] == true);
        let trials = trials.map(|row| {
            let release = &row["trial"]["release"]["generation"];
            let part = format!("{} release {release} has not gone on", row["kit"]);
            (part.replace('"', ""), row["kind"].clone())
        });
        let mut data: Vec<_> = trials.chain(late).collect();
        let said = fleet(&[]);
        let lines = said
            .lines()
            .filter_map(|line| line.split_once("FAULT of ours: "));
        let found = lines.map(|(_, line)| {
            let at = data.iter().position(|(part, _)| line.starts_with(part));
            let (_, kind) = data.remove(at.unwrap_or_else(|| panic!("{line}: {all}")));
            kind.as_str().unwrap_or("null").to_owned()
        });
        let found = found.collect();
        assert!(data.is_empty(), "{data:?}: {said}");
        found
    }
}

impl Fleet {
    pub fn at_stage_for(&self, minutes: i64) {
        let head = self.host.dir.join("channel/head.json");
        let mut old = body(&head);
        let row = &mut old["kits"]["page"];
        row["staged"]["since"] = ago(minutes).into();
        let earlier = row.get_mut("earlier").and_then(Value::as_array_mut);
        for earlier in earlier.into_iter().flatten() {
            earlier["since"] = ago(minutes).into();
        }
        sign_head(&self.host, &old);
    }
}

#[test]
fn an_hour_at_a_stage_calls_nobody_while_the_release_moves() {
    let (fleet, _) = owed::five_pages();
    let host = &fleet.host;
    let stages = ["--stages", "h1 / *", "--rest", "60"];
    fleet.ship_draft(&fleet.draft("second", "second"), &stages);
    fleet.pass(1);
    let none: [&str; 0] = [];
    assert_eq!(host.faults_of_ours(), none);
    fleet.at_stage_for(120);
    assert_eq!(host.faults_of_ours(), ["time"]);
    assert_eq!(kinds(&host.row("page", 2)), json!([["h1", "time"]]));
    fleet.ship_draft(&fleet.draft("third", "third"), &stages);
    fleet.pass(1);
    fleet.at_stage_for(120);
    assert_eq!(host.faults_of_ours(), ["release", "time"]);
    assert_eq!(kinds(&host.row("page", 2)), json!([["h1", "release"]]));

    let report = host.dir.join("channel/hosts/h1.json");
    let whole = fs::read(&report).unwrap();
    let third = |name: &str, value: Value| {
        change(&report, |report| {
            let trials = report["trials"].as_array_mut().unwrap();
            let third = trials.iter_mut().find(|trial| trial["release"] == 3);
            third.unwrap()[name] = value.clone();
        });
        let found = host.faults_of_ours();
        fs::write(&report, &whole).unwrap();
        found
    };
    assert_eq!(third("begun", ago(38 * 60).into()), ["unknown", "unknown"]);
    for kind in ["hand", "channel", "campaign"] {
        assert_eq!(third("kind", kind.into()), [kind, kind]);
    }
    assert_eq!(third("verdict", "failed".into()), ["unknown"]);
    fleet.at_stage_for(1);
    assert_eq!(third("verdict", "failed".into()), none);
    change(&report, |report| {
        let trials = report["trials"].as_array_mut().unwrap();
        let third = trials.iter_mut().find(|trial| trial["release"] == 3);
        third.unwrap()["verdict"] = "failed".into();
    });
    assert_eq!(host.row("page", 2)["kind"], "release");
    fs::write(&report, &whole).unwrap();
    fleet.age(1, 90);
    fleet.pass(1);
    assert_eq!(host.row("page", 3)["verdict"], "passed");
    assert_eq!(host.row("page", 2)["kind"], "release");
    fleet.at_stage_for(120);
    assert_eq!(host.faults_of_ours(), ["publisher", "publisher"]);
}

#[test]
fn a_release_waits_for_whoever_ends_the_later_one_on_any_host() {
    let (fleet, _) = owed::five_pages();
    let second = fleet.draft("second", "second");
    fleet.ship_draft(&second, &["--stages", "h1 / *", "--rest", "60"]);
    fleet.pass(1);
    let page = fleet.host.dir.join("text/three/page/PAGE.md");
    fs::write(&page, "mine").unwrap();
    fs::set_permissions(&page, Permissions::from_mode(0o644)).unwrap();
    let third = fleet.draft("third", "third");
    fleet.ship_draft(&third, &["--urgent", "all at once", "--rest", "60"]);
    fleet.round();
    let row = fleet.host.row("page", 2);
    let why = row["why"][0].as_str().unwrap();
    assert!(why.contains("a later release is in use here"), "{row}");
    assert_eq!(kinds(&row), json!([["h1", "hand"]]), "{row}");
}

#[test]
fn two_releases_that_wait_for_each_other_need_a_look() {
    let (fleet, files) = gate::two_channels();
    let host = &fleet.host;
    let [key, first, other] = ["key", "channel.json", "other.json"].map(|name| host.path(name));
    let trees = ["two", "three"].map(|name| {
        let tree = fleet.tool(name);
        script(
            &Path::new(&tree).join("bin/tool"),
            &format!("echo release {name} \"$@\""),
        );
        tree
    });
    for (channel, order) in [(&first, [0, 1]), (&other, [1, 0])] {
        for tree in order.map(|n| &trees[n]) {
            let words = ["tool", "v1", tree, "says", "--urgent", "a rush"];
            host.ok(&[&["ship", channel, &key][..], &words].concat());
            (1..=2).for_each(|n| drop(fleet.pass(n)));
        }
    }
    for release in [2, 3] {
        let row = host.row_in(&files, "tool", release);
        assert_eq!(row["kind"], "unknown", "{row}");
    }
}

#[test]
fn a_late_lay_is_calm_only_while_its_reason_ends_by_itself() {
    let whole = words::spoken();
    whole.test("ready", "echo a run is at work; exit 1");
    let host = &whole.host;
    let late = |text: &str| {
        whole.next(text);
        host.pass();
        let record = host.dir.join("store/lays/whole.camp.json");
        change(&record, |held| {
            held["refusal"]["since"] = ago(61).into();
        });
        let state = host.dir.join("store/state.json");
        change(&state, |state| state["reported"] = Value::Null);
        host.pass();
        assert_eq!(host.faults_of_ours(), ["time"]);
    };
    late("2");
    whole.publish(&["sign", "camp"]);
    late("3");
    assert_eq!(host.row("camp", 3)["kind"], "time");
    let report = host.dir.join("channel/hosts/made-host.json");
    let last = fs::read(&report).unwrap();
    let shut = "/x is closed to others (mode 700), so nobody reads a go in it";
    let closed = json!({"release": 3, "since": ago(61), "given": false, "lacks": shut});
    let given = json!({"release": 3, "since": ago(61), "given": true});
    for (name, value, kind) in [
        ("waits", false.into(), "hand"),
        ("both", true.into(), "hand"),
        ("asks", closed, "hand"),
        ("asks", given, "time"),
        ("since", ago(25 * 60).into(), "unknown"),
        ("why", "a new reason".into(), "unknown"),
    ] {
        change(&report, |report| {
            report["directories"][0]["refusal"][name] = value.clone();
        });
        assert_eq!(host.faults_of_ours(), [kind], "{name}: {value}");
        fs::write(&report, &last).unwrap();
    }
    for (name, value, kind) in [
        (
            "faults",
            json!({"whole/camp": [ago(1), "a reason"]}),
            "hand",
        ),
        ("at", ago(21).into(), "host"),
    ] {
        change(&report, |report| report[name] = value.clone());
        assert_eq!(host.faults_of_ours(), [kind], "{name}: {value}");
        fs::write(&report, &last).unwrap();
    }
    whole.publish(&["freeze", "a doubt"]);
    assert_eq!(host.faults_of_ours(), ["publisher"]);
}

#[test]
fn a_release_that_passed_and_goes_nowhere_waits_for_the_publisher() {
    let (fleet, _) = owed::five_pages();
    let second = fleet.draft("second", "second");
    fleet.ship_draft(&second, &["--stages", "h1", "--rest", "60"]);
    fleet.pass(1);
    fleet.age(1, 90);
    fleet.pass(1);
    let is = |kind: Value| {
        let row = fleet.host.row("page", 2);
        assert_eq!([&row["verdict"], &row["kind"]], [&json!("passed"), &kind]);
    };
    is(Value::Null);
    let head = fleet.host.dir.join("channel/head.json");
    let mut old = body(&head);
    old["kits"]["page"]["staged"]["since"] = ago(120).into();
    sign_head(&fleet.host, &old);
    is(json!("publisher"));
    let none: [&str; 0] = [];
    assert_eq!(fleet.host.faults_of_ours(), none);
}

/// When the host report records a store fault, `kind` identifies the fault class; `why` retains the pass count.
#[test]
fn a_trial_of_the_store_is_calm_only_without_a_fault_of_the_store() {
    let host = Host::new();
    host.ship("echo release one");
    ship_self(&host, |program| File::append(program, b"one"));
    host.pass();
    let [channel, key] = ["channel.json", "key"].map(|name| host.path(name));
    host.ok(&["sign", &channel, &key, "kit-store", "tool"]);
    ship_self(&host, |program| File::append(program, b"two"));
    host.pass();
    let store =
        |kind: &str, sentence: &str, why: &str| host.waits(("kit-store", 2), kind, sentence, why);
    let calm = store("time", "time", "0 of 10 passes since ");
    let report = host.dir.join("channel/hosts/made-host.json");
    let whole = fs::read(&report).unwrap();
    for (part, kind) in [
        ("own program", "hand"),
        ("this-host/kit-store", "hand"),
        ("channel for this-host/kit-store", "channel"),
        ("cleanup", "hand"),
        ("made/tool", "time"),
        ("channel for made/tool", "time"),
    ] {
        change(&report, |report| {
            report["faults"][part] = json!(["2026-12-20T10:00:00.000Z", "a reason"]);
        });
        let wait = store(kind, kind, "0 of 10 passes since ");
        assert_eq!(wait["why"], calm["why"]);
        fs::write(&report, &whole).unwrap();
    }
    host.ship("echo release two");
    fs::remove_file(host.archive("tool", 2)).unwrap();
    host.pass();
    store("channel", "channel", " in channel for made/tool: ");
}

#[test]
fn uses_that_stopped_coming_wait_for_the_publisher() {
    let whole = signed();
    whole.next("2");
    whole.host.pass();
    let count = |used: &str, moved: Value| {
        whole.test("used", &format!("echo {used}"));
        let state = whole.host.dir.join("store/state.json");
        change(&state, |state| {
            let trial = &mut state["trials"]["whole/camp"];
            trial["since"] = ago(30 * 24 * 60).into();
            trial["moved"] = moved.clone();
            state["reported"] = Value::Null;
        });
        whole.host.pass();
    };
    let camp = |kind: &str, why: &str| whole.host.waits(("camp", 2), kind, "unknown", why);
    count("3", json!([3, ago(37 * 60)]));
    camp("publisher", "3 of 5 uses since ");
    count("2", json!([3, ago(37 * 60)]));
    camp("publisher", "2 of 5 uses since ");
    count("3", json!([3, ago(35 * 60)]));
    camp("time", "3 of 5 uses since ");
    count("4", json!([3, ago(37 * 60)]));
    camp("time", "4 of 5 uses since ");
    count("0", Value::Null);
    camp("publisher", "0 of 5 uses since ");
}

/// Release 2 is in use since a day, COUNT of its 5 uses came, and the last new one is 37 hours old.
fn restarted(count: u64) -> Whole {
    let whole = moving();
    whole.fold("kit.2", &[("a", "2"), ("new", "2")]);
    whole.test("used", &format!("echo {count}"));
    whole.stands(json!([count, ago(37 * 60)]));
    whole
}

impl Whole {
    fn trial(&self) -> Value {
        json_at(&self.host.dir.join("store/state.json"))["trials"]["whole/camp"].clone()
    }

    fn again(&self) {
        let state = self.host.dir.join("store/state.json");
        change(&state, |state| state["reported"] = Value::Null);
        self.host.pass();
    }

    fn stands(&self, moved: Value) {
        let state = self.host.dir.join("store/state.json");
        change(&state, |state| {
            let trial = &mut state["trials"]["whole/camp"];
            trial["since"] = ago(24 * 60).into();
            trial["moved"] = moved.clone();
        });
        self.again();
    }

    #[track_caller]
    fn reads(&self, kind: &str, why: &str) {
        let row = self.host.row("camp", 2);
        let said = row["why"][0].as_str().unwrap();
        assert!(said.contains(why), "{row}");
        assert_eq!(row["kind"], kind, "{row}");
    }
}

#[test]
fn a_new_directory_each_day_starts_no_new_day_for_the_count() {
    for count in [3, 0] {
        let whole = restarted(count);
        let uses = format!("{count} of 5 uses since ");
        whole.reads("publisher", &uses);
        let before = whole.trial();
        whole.fold("kit.3", &[("a", "2"), ("new", "2")]);
        whole.again();
        whole.reads("unknown", "gone on to another directory");
        whole.again();
        whole.reads("publisher", &uses);
        let now = whole.trial();
        assert_ne!(now["since"], before["since"]);
        assert_eq!(now["moved"], before["moved"]);
    }
}

#[test]
fn a_release_that_passed_here_begins_its_count_anew() {
    for to in ["kit.3", ""] {
        let whole = restarted(5);
        assert_eq!(whole.trial()["verdict"], "passed");
        let uses = whole.host.dir.join("uses");
        fs::write(&uses, "5").unwrap();
        whole.test("used", &format!("cat {}", uses.display()));
        whole.again();
        assert_eq!(whole.trial()["verdict"], "passed");
        fs::write(&uses, "0").unwrap();
        let place = whole.at("kit.2");
        match to {
            "" => whole.points(""),
            to => whole.fold(to, &[("a", "2"), ("new", "2")]),
        }
        whole.again();
        match to {
            "" => {
                whole.reads("hand", "a fault since ");
                whole.points(place.to_str().unwrap());
            }
            _ => whole.reads("time", "gone on to another directory"),
        }
        whole.again();
        whole.reads("time", "0 of 5 uses since ");
    }
}

#[test]
fn a_release_begins_anew_behind_the_end_of_a_later_one() {
    let whole = signed();
    whole.next("2");
    whole.host.pass();
    let state = whole.host.dir.join("store/state.json");
    change(&state, |state| {
        let trial = &mut state["trials"]["whole/camp"];
        trial["since"] = ago(30).into();
        trial["moved"] = json!([0, ago(38 * 60)]);
    });
    whole.again();
    whole.reads("unknown", "its files stand since ");
    whole.next("3");
    whole.host.pass();
    whole.reads("release", "a later release is in use here");
    whole.publish(&["stop", "camp", "3", "a doubt"]);
    whole.host.pass();
    whole.again();
    whole.reads("time", "its files stand since ");
}

#[test]
fn a_program_that_names_two_directories_in_turn_starts_no_new_day() {
    let whole = restarted(3);
    let [first, second] = ["kit.2", "kit.1"].map(|dir| whole.at(dir));
    for _ in 0..2 {
        whole.points(second.to_str().unwrap());
        whole.again();
        whole.reads("unknown", "gone on to another directory");
        whole.points(first.to_str().unwrap());
        whole.again();
        whole.reads("publisher", "3 of 5 uses since ");
    }
    // The same without a count: the files stand anew each time, and the first start stays.
    whole.renew(&[("used", Value::Null)]);
    let state = whole.host.dir.join("store/state.json");
    change(&state, |state| {
        let trial = &mut state["trials"]["whole/camp"];
        trial["since"] = ago(30).into();
        trial["moved"] = Value::Null;
    });
    let since = json_at(&state)["trials"]["whole/camp"]["since"].clone();
    whole.points(second.to_str().unwrap());
    whole.again();
    whole.points(first.to_str().unwrap());
    whole.again();
    whole.reads("time", "its files stand since ");
    assert_eq!(whole.trial()["moved"], json!([0, since]));
    for (hours, kind) in [(36, "time"), (38, "unknown")] {
        change(&state, |state| {
            let trial = &mut state["trials"]["whole/camp"];
            trial["moved"] = json!([0, ago(hours * 60)]);
        });
        whole.again();
        whole.reads(kind, "its files stand since ");
    }
}

#[test]
fn a_fault_once_a_day_starts_no_new_day_and_a_repair_behind_a_day_does() {
    let whole = restarted(3);
    let place = whole.at("kit.2");
    let fails = || {
        whole.points("");
        whole.again();
        whole.reads("hand", "a fault since ");
    };
    let ends = || {
        whole.points(place.to_str().unwrap());
        whole.again();
    };
    fails();
    ends();
    whole.reads("publisher", "3 of 5 uses since ");
    fails();
    let state = whole.host.dir.join("store/state.json");
    change(&state, |state| {
        let part = "directory of whole/camp";
        state["faults"][part][0] = ago(25 * 60).into();
    });
    whole.again();
    ends();
    whole.reads("time", "3 of 5 uses since ");
}

#[test]
fn a_chain_of_later_releases_calls_the_publisher_behind_three_days() {
    let (fleet, _) = owed::five_pages();
    let host = &fleet.host;
    for (name, rest) in [("second", "120"), ("third", "60")] {
        let stages = ["--stages", "h1", "--rest", rest];
        fleet.ship_draft(&fleet.draft(name, name), &stages);
        fleet.pass(1);
    }
    let kinds = || [2, 3].map(|n| host.row("page", n)["kind"].clone());
    assert_eq!(kinds(), ["release", "time"]);
    // The later release has the time of its stage in the head, and the host has the start of the wait.
    fleet.at_stage_for(73 * 60 + 50);
    assert_eq!(kinds(), ["release", "time"]);
    fleet.at_stage_for(74 * 60 + 10);
    assert_eq!(kinds(), ["publisher", "time"]);
    fleet.at_stage_for(60);
    assert_eq!(kinds(), ["release", "time"]);
    let report = host.dir.join("channel/hosts/h1.json");
    for (minutes, kind) in [(73 * 60 + 50, "release"), (74 * 60 + 10, "publisher")] {
        change(&report, |report| {
            let trials = report["trials"].as_array_mut().unwrap();
            let second = trials.iter_mut().find(|trial| trial["release"] == 2);
            second.unwrap()["begun"] = ago(minutes).into();
        });
        assert_eq!(kinds(), [kind, "time"]);
    }
    // A later release with a longer `--rest` has that time on top.
    let stages = ["--stages", "h1", "--rest", "7200"];
    fleet.ship_draft(&fleet.draft("fourth", "fourth"), &stages);
    fleet.pass(1);
    let kinds = || [2, 3, 4].map(|n| host.row("page", n)["kind"].clone());
    fleet.at_stage_for(74 * 60);
    assert_eq!(kinds(), ["release", "release", "time"]);
    fleet.at_stage_for(8 * 24 * 60 + 10);
    assert_eq!(kinds(), ["publisher", "publisher", "time"]);
}

#[test]
fn a_hold_of_three_days_is_time_until_a_day_behind_its_end() {
    let until = |minutes: i64| format!("{}Z", &ago(-minutes)[..16]);
    let host = Host::new();
    let made = host.words_of("store", "made");
    host.ship("echo release one");
    host.pass();
    let [channel, key] = ["channel.json", "key"].map(|name| host.path(name));
    host.ok(&["sign", &channel, &key, "tool"]);
    let days = 24 * 60;
    let hold = |minutes: i64| made.join(format!("KIT-STORE-TIMED-UNTIL-{}", until(minutes)));
    empty(&hold(2 * days));
    host.ship("echo release two");
    host.pass();
    let begun = |minutes: i64| {
        let state = host.dir.join("store/state.json");
        change(&state, |state| {
            state["trials"]["made/tool"]["begun"] = ago(minutes).into();
            state["reported"] = Value::Null;
        });
        host.pass();
        let row = host.row("tool", 2);
        let why = "made-host: its checks have not ended";
        assert_eq!(row["why"], json!([why]), "{row}");
        row["kind"].clone()
    };
    assert_eq!(begun(30 * 60), "time");
    // The end lies more than a week behind the start.
    assert_eq!(begun(6 * days), "unknown");

    let whole = signed();
    whole.next("2");
    let record = whole.host.dir.join("store/lays/whole.camp.json");
    for (end, kind) in [(2 * days, "time"), (9 * days, "unknown")] {
        whole.test(
            "ready",
            &format!("echo 'later {} a set'; exit 1", until(end)),
        );
        whole.host.pass();
        change(&record, |held| {
            held["refusal"]["since"] = ago(30 * 60).into();
        });
        whole.again();
        whole.reads(kind, " a set");
        assert_eq!(whole.host.faults_of_ours(), [kind]);
    }
}

#[test]
fn a_hold_without_an_end_outlasts_a_later_one_with_an_hour() {
    let whole = signed();
    let timed = format!("KIT-STORE-TIMED-UNTIL-{}Z", &ago(-30)[..16]);
    whole.say("KIT-STORE-HOLD", "", 60);
    whole.say(&timed, "", 30);
    whole.next("2");
    whole.host.pass();
    let why = format!("keeps the campaign's word: {timed} of ");
    let camp = |kind: &str, sentence: &str| {
        whole.host.waits(("camp", 2), kind, sentence, &why);
    };
    camp("campaign", "time");
    whole.say("KIT-STORE-REST", "rest: camp 2\n", 45);
    let state = whole.host.dir.join("store/state.json");
    change(&state, |state| state["reported"] = Value::Null);
    whole.host.pass();
    camp("time", "time");
    let head = whole.host.dir.join("channel/head.json");
    let mut old = body(&head);
    old["kits"]["camp"]["staged"]["since"] = ago(8 * 24 * 60).into();
    sign_head(&whole.host, &old);
    camp("time", "unknown");
}

/// `outcome.json` gives a frozen candidate the kind `publisher`, one behind another of its kit `release`, one that waits for an unreadable
/// report `host`, and one whose check exits with status 2 `unknown`. For a shipped candidate, looking up `kind` yields `Value::Null`.
#[test]
fn a_candidate_that_waits_in_the_inbox_says_for_whom() {
    let (fleet, _) = owed::five_pages();
    fleet.publish("freeze", &["a bad week"]);
    let first = fleet.hand_page(&fleet.draft("a", "a"));
    let second = fleet.hand_page(&fleet.draft("b", "b"));
    let kinds = |more: &[&str]| {
        fleet.gate_with(|_| {}, more);
        [&first, &second].map(|place| gate::outcome(place)["kind"].clone())
    };
    assert_eq!(kinds(&[]), ["publisher", "release"]);
    change(&first.join("outcome.json"), |outcome| {
        outcome.as_object_mut().unwrap().remove("kind");
    });
    assert_eq!(kinds(&[]), ["publisher", "release"]);
    fleet.publish("lift", &[]);
    let report = fleet.host.dir.join("channel/hosts/h3.json");
    let whole = fs::read(&report).unwrap();
    fs::remove_dir_all(fleet.host.dir.join("channel.json.reports")).unwrap();
    fs::write(&report, "{").unwrap();
    assert_eq!(kinds(&[]), ["host", "release"]);
    fs::write(&report, whole).unwrap();
    script(&fleet.host.dir.join("asks"), "exit 2");
    let asks = ["--check", &fleet.host.path("asks")];
    assert_eq!(kinds(&asks), ["unknown", "release"]);
    kinds(&[]);
    assert_eq!(gate::outcome(&first)["outcome"], "shipped");
    assert_eq!(gate::outcome(&first)["kind"], Value::Null);
}

/// On `h1`, `one` waits for time and `two` needs a hand. The host row reports `kind: hand` and `waits[0].why` describes the conflict in `two`.
/// `fleet.advance()` and `fleet.says()` report both reasons in the order of `row["why"]`.
#[test]
fn a_host_has_the_kind_of_its_worst_campaign() {
    let fleet = pages(&[&["one", "two"], &[], &[], &[], &[]]);
    let first = fleet.draft("first", "first");
    fleet.ship_draft(&first, &["--urgent", "the first", "--rest", "1"]);
    fleet.pass(1);
    let page = fleet.host.dir.join("text/two/page/PAGE.md");
    fs::write(&page, "mine").unwrap();
    fs::set_permissions(&page, Permissions::from_mode(0o644)).unwrap();
    let second = fleet.draft("second", "second");
    fleet.ship_draft(&second, &["--stages", "h1", "--rest", "60"]);
    fleet.pass(1);
    let row = fleet.host.row("page", 2);
    let waits = row["waits"].as_array().unwrap();
    assert_eq!((waits.len(), &row["kind"]), (1, &json!("hand")), "{row}");
    let why = waits[0]["why"].as_str().unwrap();
    let both = "h1: its files wait: the campaign and this release both changed";
    assert!(why.starts_with(both), "{row}");
    let both = row["why"][0].as_str().unwrap();
    let last = why.strip_prefix("h1").unwrap().replacen(": ", "; ", 1);
    assert!(both.starts_with("h1: its files stand since "), "{row}");
    assert!(both.ends_with(&last), "{row}");
    assert_eq!(row["why"].as_array().unwrap().len(), 1, "{row}");
    let said = fleet.advance();
    let line = format!("page release 2 waits at h1: {both}");
    assert!(said.lines().any(|told| told == line), "{said}");
    let said = fleet.says();
    let line = format!("then at none: it waits for {both}");
    assert!(said.lines().any(|told| told.ends_with(&line)), "{said}");
}

#[test]
fn a_timed_run_excuses_its_own_campaign_alone() {
    let campaigns = ["a", "b", "c"];
    let fleet = pages(&[&campaigns, &["d"]]);
    let dir = &fleet.host.dir;
    let answer = |campaign: &str| dir.join(format!("{campaign}.txt"));
    let run = "hold-lay: a run of an hour until 23:00";
    let copy = "hold-lay: a copy until 22:00";
    let (gate, build) = ("a gate runs", "a build runs");
    for campaign in campaigns {
        let cat = format!("cat '{}'; exit 1", answer(campaign).display());
        script(&dir.join(campaign), &cat);
        let file = dir.join(format!("{campaign}.json"));
        change(&file, |join| join["ready"] = campaign.into());
        let out = fleet.on(1, &["join", file.to_str().unwrap()]);
        assert!(out.status.success(), "{out:?}");
    }
    let stages = ["--stages", "h1 / *", "--rest", "1"];
    assert!(fleet.ship_page("first", &stages).status.success());
    for (whys, named, faults) in [
        ([run, run, run], vec![run], 0),
        ([run, copy, run], vec![run, copy], 0),
        ([run, copy, gate], vec![run, copy, gate], 1),
        ([run, gate, run], vec![run, gate], 1),
        ([gate, run, gate], vec![gate, run], 1),
        ([gate, build, gate], vec![gate, build], 1),
        ([build, gate, gate], vec![build, gate], 1),
    ] {
        for (campaign, why) in campaigns.iter().zip(whys) {
            fs::write(answer(campaign), why).unwrap();
        }
        fleet.reports(1);
        fleet.at_stage_for(120);
        let named: Vec<_> = named
            .iter()
            .map(|why| format!("its files wait: exit status: 1: {why}"))
            .collect();
        let row = fleet.host.row("page", 1);
        let all = format!("h1: {}", named.join("; "));
        assert_eq!(row["why"], json!([all]));
        assert_eq!(row["waits"][0]["why"], format!("h1: {}", named[0]));
        let line = format!("page release 1 waits at h1: {all}");
        let said = fleet.advance();
        assert!(said.lines().any(|told| told == line), "{said}");
        assert_eq!(fleet.host.faults_of_ours().len(), faults, "{whys:?}");
    }
}

/// A campaign hold gives unstarted checks the kind `campaign`, and a failed write of a `stop` gives them `hand`.
#[test]
fn checks_that_nobody_starts_name_who_holds_them() {
    let host = Host::new();
    let made = host.words_of("store", "made");
    host.ship("echo release one");
    host.pass();
    let [channel, key] = ["channel.json", "key"].map(|name| host.path(name));
    host.ok(&["sign", &channel, &key, "tool"]);
    let hold = made.join("KIT-STORE-HOLD");
    empty(&hold);
    host.ship("echo release two");
    host.pass();
    let why = "its checks have not ended";
    let first = host.waits(("tool", 2), "campaign", "unknown", why);
    std::thread::sleep(Duration::from_millis(5));
    fs::set_permissions(&made, Permissions::from_mode(0o000)).unwrap();
    host.pass();
    fs::set_permissions(&made, Permissions::from_mode(0o755)).unwrap();
    let second = host.waits(("tool", 2), "hand", "unknown", why);
    host.says_without_faults("tool", 2, "hand");
    assert_ne!(second["since"], first["since"]);
    fs::remove_file(hold).unwrap();
    host.pass();
    host.waits(("tool", 2), "time", "time", "0 of 5 uses since ");

    let whole = signed();
    whole.test("ready", "exit 1");
    whole.next("2");
    whole.host.pass();
    whole.publish(&["stop", "camp", "2", "a doubt"]);
    whole.next("4");
    let checks = whole.host.dir.join("store/checks/whole/camp");
    fs::set_permissions(&checks, Permissions::from_mode(0o500)).unwrap();
    let said = whole.host.pass();
    fs::set_permissions(&checks, Permissions::from_mode(0o700)).unwrap();
    assert!(said.contains("until the stop is kept"), "{said}");
    whole.host.waits(("camp", 4), "hand", "unknown", why);
}

impl Host {
    fn row_in(&self, files: &str, kit: &str, release: u64) -> Value {
        let mut command = self.command();
        let out = command.args(["fleet", files, "--json"]).output().unwrap();
        let said: Value = serde_json::from_slice(&out.stdout).unwrap();
        let mut rows = said["channels"][0]["trials"].as_array().unwrap().iter();
        let row =
            rows.find(|row| row["kit"] == kit && row["trial"]["release"]["generation"] == release);
        row.unwrap().clone()
    }

    pub fn row(&self, kit: &str, release: u64) -> Value {
        self.row_in(&self.path("channel.json"), kit, release)
    }

    /// `row_by_sentence` exercises wait-kind inference from the host's reported reason.
    #[track_caller]
    fn row_by_sentence(&self, host: &str, kit: &str, release: u64) -> Value {
        let report = self.dir.join(format!("channel/hosts/{host}.json"));
        let whole = fs::read(&report).unwrap();
        change(&report, |report| {
            for trial in report["trials"].as_array_mut().unwrap() {
                let trial = trial.as_object_mut().unwrap();
                for name in ["kind", "begun", "moved", "until"] {
                    trial.remove(name);
                }
            }
        });
        let row = self.row(kit, release);
        fs::write(&report, whole).unwrap();
        row
    }

    #[track_caller]
    fn says_without_faults(&self, kit: &str, release: u64, kind: &str) {
        let report = self.dir.join("channel/hosts/made-host.json");
        let whole = fs::read(&report).unwrap();
        change(&report, |report| report["faults"] = json!({}));
        let row = self.row(kit, release);
        fs::write(&report, whole).unwrap();
        assert_eq!(row["kind"], kind, "{row}");
    }

    #[track_caller]
    fn waits(&self, (kit, release): (&str, u64), kind: &str, sentence: &str, why: &str) -> Value {
        let row = self.row(kit, release);
        let all = row["waits"].as_array().unwrap();
        assert_eq!(all.len(), 1, "{row}");
        assert_eq!([&row["verdict"], &row["kind"]], ["waits", kind], "{row}");
        assert_eq!(all[0]["kind"], kind, "{row}");
        assert_eq!(row["why"], json!([all[0]["why"]]), "{row}");
        assert!(all[0]["why"].as_str().unwrap().contains(why), "{row}");
        let host = all[0]["host"].as_str().unwrap();
        assert!(all[0]["since"].is_string(), "{row}");
        let earlier = self.row_by_sentence(host, kit, release);
        assert_eq!(earlier["kind"], sentence, "{earlier}");
        assert_eq!(earlier["why"], row["why"]);
        all[0].clone()
    }
}

/// A missing, stale, or unreadable host report yields wait kind `host`. An unrecognized sentence or kind yields `unknown`.
#[test]
fn a_host_that_says_nothing_of_the_release_is_named_so() {
    let (fleet, _) = owed::five_pages();
    let second = fleet.draft("second", "second");
    fleet.ship_draft(&second, &["--stages", "h1 / *", "--rest", "60"]);
    fleet.pass(1);
    let report = fleet.host.dir.join("channel/hosts/h1.json");
    let whole = fs::read(&report).unwrap();
    type Change = fn(&mut Value);
    let old = "2026-12-20T10:00:00.000Z";
    let none: Change = |report| report["trials"] = json!([]);
    let cases: [(&str, &str, Option<&str>, Change); 8] = [
        ("host", "no report since ", Some(old), |report| {
            report["at"] = "2026-12-20T10:00:00.000Z".into();
        }),
        ("host", "the record of a join", Some(old), |report| {
            report["faults"]["joins"] = json!(["2026-12-20T10:00:00.000Z", "cut"]);
        }),
        ("host", "its store reads no head", None, |report| {
            report.as_object_mut().unwrap().remove("head");
        }),
        ("time", "no word on this release yet", None, none),
        ("hand", "no word on this release yet", None, |report| {
            for name in ["trials", "campaigns", "kits"] {
                report[name] = json!([]);
            }
        }),
        ("unknown", "a new reason", None, |report| {
            let trial = report["trials"][0].as_object_mut().unwrap();
            trial.insert("why".into(), "a new reason".into());
            trial.remove("kind");
        }),
        ("unknown", "its files stand", None, |report| {
            report["trials"][0]["kind"] = "a later kind".into();
        }),
        ("unknown", "its checks have not ended", None, |report| {
            let trial = report["trials"][0].as_object_mut().unwrap();
            trial.insert("why".into(), "its checks have not ended".into());
            trial.remove("kind");
        }),
    ];
    let one = |kind: &str, why: &str, since: Option<&str>| {
        let row = fleet.host.row("page", 2);
        assert_eq!(row["kind"], kind, "{why}: {row}");
        assert_eq!(row["waits"].as_array().unwrap().len(), 1, "{row}");
        let wait = &row["waits"][0];
        assert_eq!([&wait["host"], &wait["kind"]], ["h1", kind], "{row}");
        assert!(wait["why"].as_str().unwrap().contains(why), "{row}");
        assert!(since.is_none_or(|since| wait["since"] == since), "{row}");
    };
    for (kind, why, since, form) in cases {
        change(&report, form);
        one(kind, why, since);
        fs::write(&report, &whole).unwrap();
    }
    let head = fleet.host.dir.join("channel/head.json");
    let mut staged = body(&head);
    staged["kits"]["page"]["staged"]["since"] = ago(30).into();
    sign_head(&fleet.host, &staged);
    change(&report, none);
    one("unknown", "no word on this release yet", None);
    fs::write(&report, "{").unwrap();
    one("host", "", None);
    fs::remove_file(&report).unwrap();
    fs::remove_dir_all(fleet.host.dir.join("channel.json.reports")).unwrap();
    one("host", "no report", None);
}

#[test]
fn a_release_has_the_kind_of_its_worst_host() {
    let (fleet, _) = owed::five_pages();
    let page = fleet.host.dir.join("text/three/page/PAGE.md");
    fs::write(&page, "mine").unwrap();
    fs::set_permissions(&page, Permissions::from_mode(0o644)).unwrap();
    let second = fleet.draft("second", "second");
    fleet.ship_draft(&second, &["--urgent", "all at once", "--rest", "60"]);
    fleet.round();
    let row = fleet.host.row("page", 2);
    assert_eq!(row["kind"], "hand", "{row}");
    let waits = row["waits"].as_array().unwrap();
    let kinds: Vec<_> = waits.iter().map(|wait| &wait["kind"]).collect();
    assert_eq!(kinds, ["time", "time", "hand", "time", "time"], "{row}");
    let whys: Vec<_> = waits.iter().map(|wait| wait["why"].clone()).collect();
    assert_eq!(row["why"], json!(whys));
    let said = fleet.advance();
    let whys: Vec<_> = whys.iter().map(|why| why.as_str().unwrap()).collect();
    let line = format!("page release 2 waits at *: {}", whys.join("; "));
    assert!(said.contains(&line), "{said}");
}

#[test]
fn a_release_that_has_not_arrived_waits_for_who_repairs_the_join() {
    let whole = moving();
    whole.points("");
    whole.with(&[("a", "3"), ("b", "1"), ("c", "1"), ("new", "3")]);
    whole.host.pass();
    let why = "it has not arrived";
    whole.host.waits(("camp", 3), "hand", "unknown", why);
}

#[test]
fn checks_that_ran_out_of_time_once_wait_for_the_word_that_stops_their_retry() {
    let fleet = slow::slow_hosts();
    let said = fleet.host.words_of("store-1", "c1");
    fleet.ship(2, "h1 / *");
    slow::stuck(&fleet, 1);
    fleet.pass(1);
    let is = |kind: &str| {
        let row = fleet.host.row("tool", 2);
        let why = row["why"][0].as_str().unwrap();
        let once = "h1: its checks ran out of time and are tried once more";
        assert!(why.starts_with(once), "{row}");
        assert_eq!(row["kind"], kind, "{row}");
        let earlier = fleet.host.row_by_sentence("h1", "tool", 2);
        assert_eq!(earlier["kind"], "unknown", "{earlier}");
    };
    is("time");
    let now = |kind: &str| {
        let state = fleet.host.dir.join("store-1/state.json");
        change(&state, |state| state["reported"] = Value::Null);
        fleet.pass(1);
        is(kind);
    };
    empty(&said.join("KIT-STORE-HOLD"));
    now("campaign");
    fs::set_permissions(&said, Permissions::from_mode(0o000)).unwrap();
    now("hand");
    fs::set_permissions(&said, Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn a_stop_that_the_host_cannot_keep_needs_a_hand_whatever_ready_says() {
    let whole = signed();
    whole.test("ready", "exit 1");
    for text in ["2", "3"] {
        whole.next(text);
        whole.host.pass();
    }
    let camp = |kind: &str| {
        let why = "its files wait: exit status: 1";
        whole.host.waits(("camp", 3), kind, "unknown", why)
    };
    camp("time");
    whole.publish(&["stop", "camp", "2", "a doubt"]);
    let checks = whole.host.dir.join("store/checks/whole/camp");
    fs::set_permissions(&checks, Permissions::from_mode(0o500)).unwrap();
    let said = whole.host.pass();
    fs::set_permissions(&checks, Permissions::from_mode(0o700)).unwrap();
    assert!(said.contains("until the stop is kept"), "{said}");
    camp("hand");
}

const LATER: &str = "later 2099-12-26T08:00Z";

fn signed() -> Whole {
    let whole = words::spoken();
    whole.publish(&["sign", "camp"]);
    whole
}

/// When a trial omits `kind`, an unreadable campaign word implies `hand` even if `why` reports an expiry.
#[test]
fn a_word_that_nobody_can_read_needs_a_hand() {
    let whole = signed();
    let shut = "/x/said is closed to others (mode 600), so nobody reads it";
    let line = format!("{shut} and it holds each lay. A word of the campaign needs mode 644");
    whole.test("ready", &format!("echo '{line}'; exit 1"));
    whole.next("2");
    whole.host.pass();
    let camp = |sentence: &str, why: &str| whole.host.waits(("camp", 2), "hand", sentence, why);
    camp("unknown", shut);
    let report = whole.host.dir.join("channel/hosts/made-host.json");
    let word = "keeps the campaign's word: KIT-STORE-HOLD of TIME";
    let end = "until TIME. It ends by itself then, or sooner with a file KIT-STORE-FREE-...";
    for why in [
        format!("{word} ({shut}) holds each lay. It ends with a file KIT-STORE-FREE-..."),
        format!("{word} ({shut}) holds each lay {end}"),
        format!("the campaign's words do not read: {line}"),
    ] {
        change(&report, |report| {
            let trials = report["trials"].as_array_mut().unwrap();
            let trial = trials.iter_mut().find(|trial| trial["release"] == 2);
            let trial = trial.unwrap().as_object_mut().unwrap();
            trial.insert("why".into(), format!("its files wait: {why}").into());
            trial.remove("kind");
        });
        camp("hand", &why);
    }
}

/// After the campaign changes directories, the first host pass reports `time`. The next pass reports `publisher` because the directory lacks
/// two release files.
#[test]
fn a_campaign_that_changes_its_directory_waits_for_the_next_release() {
    let whole = moving();
    whole.fold("kit.2", &[]);
    let camp = |kind: &str, why: &str| whole.host.waits(("camp", 2), kind, kind, why);
    whole.host.pass();
    camp("time", "the campaign has gone on to another directory");
    whole.host.pass();
    camp("publisher", "2 of its files are left out of the directory");
    let whole = moving();
    whole.points("");
    whole.host.pass();
    let camp = |kind: &str, why: &str| whole.host.waits(("camp", 2), kind, kind, why);
    let wait = camp("hand", "a fault since ");
    whole.host.says_without_faults("camp", 2, "hand");
    let since = wait["since"].as_str().unwrap();
    assert!(wait["why"].as_str().unwrap().contains(since), "{wait}");
}

#[test]
fn an_earlier_release_waits_for_a_later_one_only_while_that_is_on_trial() {
    let both = || {
        let whole = signed();
        for text in ["2", "3"] {
            whole.next(text);
            whole.host.pass();
        }
        whole
    };
    let whole = both();
    let camp =
        |kind: &str, sentence: &str, why: &str| whole.host.waits(("camp", 2), kind, sentence, why);
    camp("release", "release", "a later release is in use here");
    assert_eq!(whole.host.row("camp", 3)["kind"], "time");
    whole.say("KIT-STORE-HOLD", "", 60);
    whole.publish(&["stop", "camp", "3", "a doubt"]);
    let why = "a later release is in use here";
    camp("time", "time", why);
    let report = whole.host.dir.join("channel/hosts/made-host.json");
    let last = fs::read(&report).unwrap();
    let serial = &body(&whole.host.dir.join("channel/head.json"))["serial"];
    for read in [serial, &Value::Null] {
        change(&report, |report| report["head"] = read.clone());
        camp("unknown", "unknown", why);
    }
    fs::write(&report, last).unwrap();
    whole.host.pass();
    assert_eq!(whole.host.row("camp", 2)["kind"], "campaign");

    let whole = both();
    whole.say("KIT-STORE-HARM", "back: camp 1\n", 5);
    whole.host.pass();
    let why = "this campaign alone goes back to release 1, by ";
    let host = &whole.host;
    host.waits(("camp", 2), "publisher", "publisher", why);
    let row = host.row("camp", 3);
    assert_eq!(row["verdict"], "failed", "{row}");
    assert_eq!([&row["kind"], &row["waits"]], [&Value::Null, &json!([])]);
}

/// The host reports campaign holds as `campaign`, timed holds as `time`, conflicts as `hand`, and a `ready` process killed by SIGKILL as
/// `unknown`.
#[test]
fn each_reason_of_a_lay_names_who_ends_it() {
    let whole = signed();
    let camp =
        |kind: &str, sentence: &str, why: &str| whole.host.waits(("camp", 2), kind, sentence, why);
    let hold = whole.say("KIT-STORE-HOLD", "", 60);
    whole.next("2");
    whole.host.pass();
    camp(
        "campaign",
        "campaign",
        "keeps the campaign's word: KIT-STORE-HOLD of",
    );
    let timed = format!("KIT-STORE-TIMED-UNTIL-{}Z", &ago(-30)[..16]);
    let timed = whole.say(&timed, "", 60);
    fs::remove_file(hold).unwrap();
    whole.host.pass();
    camp("time", "time", "It ends by itself then");
    let said = whole.host.dir.join("said/whole");
    fs::set_permissions(&said, Permissions::from_mode(0o000)).unwrap();
    whole.host.pass();
    fs::set_permissions(&said, Permissions::from_mode(0o755)).unwrap();
    camp("hand", "hand", "the campaign's words do not read");
    let pins = whole.say("KIT-STORE-PINS", "a\tthe look\tit ends\n", 60);
    fs::remove_file(timed).unwrap();
    whole.host.pass();
    camp("campaign", "campaign", "keeps the campaign's pins");
    let shut = whole.host.dir.join("shut");
    fs::write(&shut, "").unwrap();
    fs::set_permissions(&shut, Permissions::from_mode(0o600)).unwrap();
    let asks = format!("\"$KIT_STORE\" holds {}", shut.display());
    let cases = [
        ("time", "echo keeps; echo a run is at work; exit 1"),
        ("time", "echo later 2099-12-26T08:00Z a set; exit 1"),
        ("time", "exit 1"),
        ("campaign", "echo a line; echo keeps the evening; exit 1"),
        ("publisher", "echo a line; echo never with this; exit 1"),
        ("time", "echo never; exit 1"),
        ("time", "echo nevermore with this; exit 1"),
        (
            "time",
            "echo never with this; echo a run is at work; exit 1",
        ),
        ("hand", &asks),
        (
            "unknown",
            "printf '%02000d\\n' 0; echo keeps the evening; exit 1",
        ),
        ("unknown", "kill -9 $$"),
        ("time", "echo a run is at work; exit 1"),
    ];
    for (n, (kind, ready)) in cases.into_iter().enumerate() {
        whole.test("ready", ready);
        if n == 0 {
            fs::remove_file(&pins).unwrap();
        }
        whole.host.pass();
        camp(kind, "unknown", "its files wait: ");
    }
    let since = ago(26 * 60);
    let record = whole.host.dir.join("store/lays/whole.camp.json");
    change(&record, |held| {
        held["refusal"]["since"] = since.clone().into();
    });
    assert!(whole.host.pass().contains("fault since"));
    let wait = camp("hand", "unknown", "a run is at work");
    assert_eq!(wait["since"], since);
    let hold = "hold-lay: a set until 2099-12-26T08:00Z";
    for (hours, said, kind) in [
        (23, "a set", "time"),
        (25, "a set", "unknown"),
        (23, hold, "time"),
        (25, hold, "unknown"),
    ] {
        let ready = format!("echo '{LATER} {said}'; exit 1");
        whole.test("ready", &ready);
        change(&record, |held| {
            held["refusal"]["since"] = ago(hours * 60).into();
        });
        whole.host.pass();
        camp(kind, "unknown", said);
    }
    change(&record, |held| {
        held["refusal"]["since"] = ago(1).into();
    });

    let run = whole.host.dir.join("run");
    let order = format!("[ {} = \"$now\" ]", &words::sha256_of("1")[..16]);
    script(&run.join("order.sh"), &order);
    fs::set_permissions(&run, Permissions::from_mode(0o755)).unwrap();
    let look = json!({"places": [run]});
    whole.renew(&[("ready", Value::Null), ("search", look)]);
    let why = "a program of the campaign holds the sum";
    camp("campaign", "campaign", why);
    whole.waits_for("KIT-STORE-GO");
    camp("campaign", "campaign", "waits for the campaign's go");
    whole.has("a", "mine");
    whole.host.pass();
    let why = "the campaign and this release both changed a";
    camp("hand", "hand", why);
}

/// Nonnumeric `used` output puts the release in a `hand` wait. Its `since` timestamp stays fixed across passes while the wait persists.
#[test]
fn a_release_in_use_waits_for_time_until_its_count_fails() {
    let whole = signed();
    whole.next("2");
    whole.host.pass();
    let camp = |kind: &str, why: &str| whole.host.waits(("camp", 2), kind, kind, why);
    let wait = camp("time", "its files stand since ");
    let since = wait["since"].as_str().unwrap();
    assert!(wait["why"].as_str().unwrap().contains(since), "{wait}");
    whole.test("used", "echo 3");
    camp("time", "3 of 5 uses since ");
    whole.test("used", "echo many");
    let begun = || {
        let state = json_at(&whole.host.dir.join("store/state.json"));
        let trials = state["trials"].as_object().unwrap().values();
        let mut trials = trials.filter(|trial| trial["release"] == 2);
        let trial = trials.next().unwrap();
        ["at", "begun"].map(|name| trial[name].clone())
    };
    let [at, first] = begun();
    assert_eq!(
        camp("hand", "`used` printed no count: many")["since"],
        first
    );
    std::thread::sleep(Duration::from_millis(5));
    whole.host.pass();
    let [later, second] = begun();
    assert_eq!(second, first);
    assert_ne!(later, at);
}

/// A missing release archive yields a `channel` wait. After `store/joins/head` is set to `900`, the wait kind changes from `time` to
/// `channel`.
#[test]
fn a_host_that_the_channel_fails_waits_for_the_channel() {
    let whole = signed();
    whole.next("2");
    let archive = whole.host.archive("camp", 2);
    let away = whole.host.dir.join("away");
    fs::rename(&archive, &away).unwrap();
    whole.host.pass();
    let camp = |kind: &str, why: &str| whole.host.waits(("camp", 2), kind, kind, why);
    camp("channel", "release 2 did not arrive: ");
    whole.host.says_without_faults("camp", 2, "channel");
    fs::rename(&away, &archive).unwrap();
    whole.host.pass();
    camp("time", "its files stand since ");
    fs::write(whole.host.dir.join("store/joins/head"), "900").unwrap();
    std::thread::sleep(Duration::from_millis(5));
    whole.host.pass();
    camp("channel", "its files stand since ");
    whole.host.says_without_faults("camp", 2, "channel");
}

/// While the campaign runs its own revision of release 1, the freeze gives release 2 the wait kind `publisher`. On the host pass after `lift`,
/// release 2 has wait kind `hand`.
#[test]
fn a_conflict_behind_the_campaigns_own_revision_needs_a_hand() {
    let whole = signed();
    let strict = whole.host.dir.join("strict");
    script(&strict, "! grep -q 2 \"$TREE/a\"");
    whole.renew(&[("checks", json!({"reads": "strict"}))]);
    whole.next("2");
    whole.host.pass();
    whole.publish(&["freeze", "a doubt"]);
    whole.has("a", "mine");
    whole.revise();
    whole.host.pass();
    script(&strict, "exit 0");
    whole.renew(&[]);
    let row = whole.host.row("camp", 2);
    let why = "made-host: the campaign runs its own revision of release 1";
    assert_eq!(row["why"], json!([why]), "{row}");
    assert_eq!(row["kind"], "publisher", "{row}");
    whole.publish(&["lift"]);
    whole.host.pass();
    whole.host.waits(("camp", 2), "hand", "unknown", why);
}

/// `kind` and `begun` together add less than 100 bytes per trial on average across the 48 trials.
#[test]
fn a_report_with_many_waits_stays_short() {
    let names: Vec<_> = (0..12).map(|n| format!("campaign-{n}")).collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let fleet = pages(&[&names, &[], &[], &[], &[]]);
    for n in 0..4 {
        let page = fleet.draft(&format!("page-{n}"), &format!("page {n}"));
        fleet.ship_draft(&page, &["--stages", "h1", "--rest", "60"]);
        fleet.pass(1);
    }
    let state = fleet.host.dir.join("store-1/state.json");
    change(&state, |state| state["reported"] = Value::Null);
    fleet.pass(1);
    let report = fleet.host.dir.join("channel/hosts/h1.json");
    let length = fs::read(&report).unwrap().len();
    let mut bare = json_at(&report);
    let trials = bare["trials"].as_array_mut().unwrap();
    assert_eq!(trials.len(), 48);
    let of = |kind: &str| trials.iter().filter(|trial| trial["kind"] == kind).count();
    assert_eq!([of("time"), of("release")], [12, 36]);
    for trial in trials {
        let trial = trial.as_object_mut().unwrap();
        for name in ["kind", "begun"] {
            trial.remove(name).unwrap();
        }
    }
    let more = length - serde_json::to_vec_pretty(&bare).unwrap().len();
    assert!(more < 100 * 48, "{more}");
    assert!(length < 256 * 1024, "{length}");
}

fn kinds(row: &Value) -> Value {
    let waits = row["waits"].as_array().unwrap().iter();
    waits
        .map(|wait| json!([wait["host"], wait["kind"]]))
        .collect()
}

/// Before a release enters use at `h1`, a freeze sets its `h1` wait kind to `publisher`.
#[test]
fn a_frozen_release_waits_for_its_publisher() {
    let (fleet, _) = owed::five_pages();
    let second = fleet.draft("second", "second");
    fleet.ship_draft(&second, &["--stages", "h1 / *", "--rest", "60"]);
    fleet.publish("freeze", &["a bad week"]);
    fleet.pass(1);
    let is = |verdict: &str, kind: Value, all: Value| {
        let row = fleet.host.row("page", 2);
        assert_eq!([&row["verdict"], &row["kind"]], [&json!(verdict), &kind]);
        assert_eq!(kinds(&row), all, "{row}");
        row
    };
    let publisher = || json!("publisher");
    let frozen = json!([null, "publisher"]);
    let all = json!([["h1", "publisher"], frozen]);
    is("waits", publisher(), all);
    fleet.publish("lift", &[]);
    fleet.pass(1);
    is("waits", json!("time"), json!([["h1", "time"]]));
    fleet.publish("freeze", &["a bad week"]);
    fleet.pass(1);
    let row = is("waits", publisher(), json!([["h1", "time"], frozen]));
    let at = &body(&fleet.host.dir.join("channel/head.json"))["frozen"]["at"];
    assert_eq!(&row["waits"][1]["since"], at);
    assert_eq!(row["why"].as_array().unwrap().len(), 1, "{row}");
    fleet.age(1, 90);
    fleet.pass(1);
    let row = is("passed", publisher(), json!([frozen]));
    let why = row["waits"][0]["why"].as_str().unwrap();
    assert!(why.starts_with("it is frozen since "), "{row}");
    fleet.publish("lift", &[]);
    is("passed", Value::Null, json!([]));
}

#[test]
fn a_host_of_another_channel_waits_for_what_holds_that_channel() {
    let (fleet, files) = gate::two_channels();
    let host = &fleet.host;
    let [key, second] = [host.path("key"), fleet.tool("two")];
    script(
        &Path::new(&second).join("bin/tool"),
        "echo release two \"$@\"",
    );
    let words = ["tool", "v1", &second, "says", "--urgent", "a rush"];
    host.ok(&[&["ship", &files, &key][..], &words].concat());
    host.ok(&["freeze", &host.path("other.json"), &key, "a bad week"]);
    (1..=2).for_each(|n| drop(fleet.pass(n)));
    let row = host.row_in(&files, "tool", 2);
    let both = json!([["h1", "time"], ["h2", "publisher"]]);
    assert_eq!(kinds(&row), both, "{row}");
    fs::write(host.dir.join("other/head.json"), "{").unwrap();
    let row = host.row_in(&files, "tool", 2);
    let both = json!([[null, "channel"], ["h1", "time"]]);
    assert_eq!(kinds(&row), both, "{row}");
    assert_eq!(row["kind"], "channel", "{row}");
}

fn closed(path: &Path, mode: u32) {
    fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
}

/// Each way in which a campaign closes a word of its own.
#[test]
fn a_real_word_that_the_campaign_closed_needs_a_hand() {
    let timed = format!("KIT-STORE-TIMED-UNTIL-{}Z", &ago(-600)[..16]);
    let names = [
        "KIT-STORE-HOLD",
        "KIT-STORE-FREE-a",
        "KIT-STORE-REST-a",
        &timed,
    ];
    for name in names {
        let whole = signed();
        closed(&whole.say(name, "rest: camp 2\n", 60), 0o600);
        whole.next("2");
        whole.host.pass();
        let row = whole.host.row("camp", 2);
        assert_eq!(row["kind"], "hand", "{name}: {row}");
        let row = whole.host.row_by_sentence("made-host", "camp", 2);
        assert_eq!(row["kind"], "hand", "{name} by its sentence: {row}");
    }
    let whole = signed();
    let words = whole.host.dir.join("said/whole");
    closed(&words, 0o700);
    whole.next("2");
    whole.host.pass();
    let row = whole.host.row("camp", 2);
    assert_eq!(row["kind"], "hand", "{row}");
    closed(&words, 0o755);
    whole.host.pass();
    assert_eq!(whole.host.row("camp", 2)["kind"], "time");

    let whole = signed();
    let run = whole.host.dir.join("run");
    fs::create_dir_all(&run).unwrap();
    closed(&run, 0o755);
    let record = run.join("hold-lay");
    fs::write(&record, "run 7\n").unwrap();
    closed(&record, 0o600);
    whole.test(
        "ready",
        &format!("\"$KIT_STORE\" holds {}", record.display()),
    );
    whole.next("2");
    whole.host.pass();
    let row = whole.host.row("camp", 2);
    assert_eq!(row["kind"], "hand", "{row}");
}
