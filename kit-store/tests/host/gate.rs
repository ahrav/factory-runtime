//! `gate` ships what a helper hands in with no word of a person, and holds back what it cannot vouch for.

use super::*;
use std::time::Instant;

impl Fleet {
    fn gate_with(&self, set: impl FnOnce(&mut Command), more: &[&str]) -> Output {
        let [inbox, channel, key] = ["inbox", "channel.json", "key"].map(|n| self.host.path(n));
        let mut command = self.host.command();
        command.args(["gate", &inbox, &channel, &key]).args(more);
        set(&mut command);
        command.output().unwrap()
    }

    fn gate(&self) -> String {
        let out = self.gate_with(|_| {}, &[]);
        assert!(out.status.success(), "{out:?}");
        text(&out.stdout)
    }

    /// Hands TREE in and gives its place in the inbox.
    fn hand_in(&self, kit: &str, tree: &str, checks: &str, stages: &[&str]) -> PathBuf {
        let inbox = self.host.path("inbox");
        let words = ["hand-in", &inbox, kit, "v1", tree, checks, "a made cure"];
        PathBuf::from(self.host.ok(&[&words[..], stages].concat()).trim())
    }

    /// Makes H1 the first host of TREE, with a rest of one minute behind it.
    fn hand_page(&self, tree: &str) -> PathBuf {
        self.hand_in(
            "page",
            tree,
            "reads",
            &["--stages", "h1 / *", "--rest", "1"],
        )
    }

    fn head(&self) -> Value {
        body(&self.host.dir.join("channel/head.json"))
    }
}

fn outcome(place: &Path) -> Value {
    json_at(&place.join("outcome.json"))
}

#[track_caller]
fn ended(place: &Path, word: &str, why: &str) {
    let outcome = outcome(place);
    assert_eq!(outcome["outcome"], word, "{outcome}");
    assert!(outcome["why"].as_str().unwrap().contains(why), "{outcome}");
}

/// Rejects a gate that needs a hand between the candidate and the release that stands, and one that ships a candidate twice.
#[test]
fn a_candidate_goes_through_its_stages_and_stands_with_no_other_call_than_the_timers() {
    let fleet = pages(&[&["one"], &["two"], &["three"], &["four"], &["five"]]);
    let first = fleet.draft("first", "first");
    script(
        &Path::new(&first).join(".kit/checks/reads"),
        "test -s \"$TREE/PAGE.md\"",
    );
    let place = fleet.hand_page(&first);
    let timers = || {
        fleet.gate();
        fleet.advance();
        fleet.round();
    };
    timers();
    ended(&place, "shipped", "");
    assert!(!place.join("tree").exists());
    let shown = || ["one", "two", "three", "four", "five"].map(|campaign| fleet.page(campaign));
    assert_eq!(shown(), ["first", "absent", "absent", "absent", "absent"]);
    fleet.age(1, 5);
    timers();
    timers();
    assert_eq!(shown(), ["first"; 5]);
    (2..=5).for_each(|n| fleet.age(n, 5));
    timers();
    timers();
    let row = &fleet.head()["kits"]["page"];
    assert_eq!(
        (&row["stands"]["generation"], row.get("staged")),
        (&json!(1), None)
    );
    let first = body(&fleet.host.dir.join("channel/page/releases/1.json"));
    assert_eq!(
        first["candidate"],
        place.file_name().unwrap().to_str().unwrap()
    );
    assert_eq!(
        fs::read_dir(fleet.host.dir.join("channel/page/releases"))
            .unwrap()
            .count(),
        1
    );
}

/// Rejects a gate that ships a tree other than the one that was handed in, one with a check that no host can run, one for a host
/// that is not there, and one that a stop or another release has overtaken.
#[test]
fn a_candidate_that_cannot_go_is_refused_with_its_reason() {
    let (fleet, _) = owed::five_pages();
    let refused = |place: &Path, why: &str| {
        let said = fleet.gate();
        assert!(said.contains(": refused: "), "{said}");
        ended(place, "refused", why);
        assert!(place.join("tree").exists());
        // The outcome is the last word on this candidate.
        assert_eq!(fleet.gate(), "");
    };
    let place = fleet.hand_page(&fleet.draft("changed", "changed"));
    fs::write(place.join("tree/PAGE.md"), "another").unwrap();
    refused(&place, "its tree has the digest");
    let place = fleet.hand_in(
        "page",
        &fleet.draft("bare", "bare"),
        "reads,starts",
        &["--stages", "h1 / *"],
    );
    refused(
        &place,
        "it has no program .kit/checks/starts, and no earlier release has this check",
    );
    let place = fleet.hand_in(
        "page",
        &fleet.draft("less", "less"),
        "starts",
        &["--stages", "h1 / *"],
    );
    refused(&place, "it leaves out the check reads");
    let place = fleet.hand_in(
        "page",
        &fleet.draft("far", "far"),
        "reads",
        &["--stages", "h9 / *"],
    );
    refused(&place, "no host h9 has reported here");
    let place = fleet.hand_in(
        "page",
        &fleet.draft("wide", "wide"),
        "reads",
        &["--stages", "*"],
    );
    refused(&place, "Begin at one host");
    // Release 2 is stopped behind the candidate, and release 3 comes by hand behind the next one.
    let bad = fleet.draft("bad", "bad");
    fleet.ship_draft(&bad, &["--stages", "h1 / *"]);
    let place = fleet.hand_page(&fleet.draft("late", "late"));
    fleet.publish("stop", &["page", "2", "it loses a word"]);
    refused(&place, "release 2 was stopped at");
    let place = fleet.hand_page(&fleet.draft("behind", "behind"));
    fleet.ship_draft(&fleet.draft("rush", "rush"), &["--urgent", "a rush"]);
    refused(&place, "release 4 was shipped by hand at");
    assert_eq!(
        fleet.head()["kits"]["page"]["staged"]["release"]["generation"],
        4
    );
}

/// Rejects a gate where one kit that waits holds up another, and one that sends a later candidate of a kit ahead of an earlier one.
#[test]
fn a_kit_that_waits_holds_up_no_other_kit_and_goes_on_by_itself() {
    let (fleet, _) = owed::five_pages();
    let other = json!({"campaign": "side", "kit": "tool", "contract": "v1", "checks": {"says": "says"},
        "programs": {fleet.host.path("work-1/tool"): "bin/tool"}});
    script(&fleet.host.dir.join("work-1/tool"), "echo own");
    let file = fleet.host.path("side.json");
    fs::write(&file, other.to_string()).unwrap();
    assert!(fleet.on(1, &["join", &file]).status.success());
    fleet.pass(1);
    fleet.publish("freeze", &["a bad week", "page"]);
    let first = fleet.hand_page(&fleet.draft("a", "a"));
    let second = fleet.hand_page(&fleet.draft("b", "b"));
    let tree = fleet.host.dir.join("side-tool");
    script(&tree.join("bin/tool"), "echo release 1");
    script(&tree.join(".kit/checks/says"), "exit 0");
    fleet.host.mark(&tree);
    let side = fleet.hand_in("tool", tree.to_str().unwrap(), "says", &[]);
    let said = fleet.gate();
    ended(&first, "waits", "it is frozen since");
    ended(&second, "waits", "of the same kit is ahead of it");
    ended(&side, "shipped", "");
    assert_eq!(
        outcome(&side)["releases"]
            .as_object()
            .unwrap()
            .values()
            .next(),
        Some(&json!(1)),
        "{said}"
    );
    let since = outcome(&first)["since"].clone();
    fleet.gate();
    assert_eq!(outcome(&first)["since"], since);
    fleet.publish("lift", &[]);
    fleet.gate();
    let number = |place: &Path| {
        outcome(place)["releases"]
            .as_object()
            .unwrap()
            .values()
            .next()
            .cloned()
    };
    assert_eq!(
        [number(&first), number(&second)],
        [Some(json!(2)), Some(json!(3))]
    );
}

/// The head has room for no more trial. Rejects a gate that drops the candidate, or uploads it ahead of its refusal.
#[test]
fn a_candidate_waits_for_room_in_the_head() {
    let fleet = Fleet::new();
    let mut spare = fleet.head();
    let crowd = |rows| limits::crowded(&fleet, rows, &"w".repeat(200), false);
    // The longest stop and freeze with the spare bytes take more than what is left.
    (100..).find(|rows| limits::sealed(&fleet, &crowd(*rows)) > 65_000);
    let tree = fleet.host.dir.join("crowd");
    script(&tree.join("bin/tool"), "echo release 2");
    let place = fleet.hand_in(
        "tool",
        tree.to_str().unwrap(),
        "says",
        &["--stages", "h1 / *"],
    );
    let archives = fleet.host.dir.join("channel/tool/archives");
    let count = || fs::read_dir(&archives).unwrap().count();
    let before = count();
    fleet.gate();
    ended(
        &place,
        "waits",
        "nothing is signed. The channel's head would have",
    );
    assert_eq!(count(), before);
    spare["serial"] = (fleet.head()["serial"].as_u64().unwrap() + 1).into();
    sign_head(&fleet.host, &spare);
    fleet.gate();
    ended(&place, "shipped", "");
}

/// Rejects a gate that ships a file which stands in no list of the campaign, one that takes an earlier build's silence for a yes,
/// and one that names a campaign's file to the readers of the channel.
#[test]
fn a_file_that_the_campaign_has_not_opened_holds_the_release_back() {
    let whole = Whole::new();
    whole.with(&[("a", "1")]);
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    let fleet = Fleet { host: whole.host };
    let report = fleet.host.dir.join("channel/hosts/made-host.json");
    let hand = |name: &str, files: &[(&str, &str)]| {
        let tree = fleet.host.dir.join(name);
        script(&tree.join(".kit/checks/reads"), "test -s \"$TREE/LEAD.md\"");
        fleet.host.mark(&tree.join(".kit"));
        script(&tree.join("ops/tick"), TICK);
        for (path, body) in [&[("LEAD.md", "read this\n")], files].concat() {
            fs::write(tree.join(path), body).unwrap();
        }
        fleet.hand_in("camp", tree.to_str().unwrap(), "reads", &[])
    };
    let opens = || {
        let state = fleet.host.dir.join("store/state.json");
        change(&state, |state| state["reported"][0] = ago(11).into());
        fleet.host.pass();
        json_at(&report)["directories"][0]["opens"].clone()
    };
    assert_eq!(opens(), "all");
    let place = hand("free", &[("a", "2"), ("new", "2")]);
    fleet.gate();
    ended(&place, "shipped", "");
    let list = |open: &str| {
        fs::write(fleet.host.dir.join("open"), open).unwrap();
        change(&fleet.host.dir.join("whole.json"), |join| {
            join["open"] = "open".into()
        });
        fleet.host.top(&["join", &fleet.host.path("whole.json")], 0);
        opens()
    };
    let said = list("LEAD.md\nops/tick\na\n");
    assert!(
        said["only"].is_string() && !said.to_string().contains("LEAD"),
        "{said}"
    );
    let place = hand("shut", &[("a", "3"), ("private", "3")]);
    fleet.gate();
    ended(
        &place,
        "refused",
        "whole at made-host has not opened private to the store",
    );
    list("LEAD.md\nops/tick\na\nprivate\n");
    let place = hand("open-now", &[("a", "4"), ("private", "4")]);
    fleet.gate();
    ended(&place, "shipped", "");
    change(&report, |report| {
        report["version"] = "0.3.9".into();
        let row = report["directories"][0].as_object_mut().unwrap();
        row.remove("opens");
    });
    let place = hand("old", &[("a", "5")]);
    fleet.gate();
    ended(
        &place,
        "refused",
        "does not report which files whole opened. It runs 0.3.9",
    );
    fs::write(&report, "{").unwrap();
    let place = hand("unread", &[("a", "6")]);
    fleet.gate();
    ended(
        &place,
        "waits",
        "which files its campaigns opened is not known",
    );
}

/// Kills the gate at each call of the bucket, ahead of the call and behind it, and starts it again. Rejects a candidate that is
/// lost, one that is shipped twice, and one that the head names and the outcome does not.
#[test]
fn a_gate_that_is_killed_at_any_call_ships_each_candidate_once() {
    let (fleet, root) = limits::bucket(1000);
    let dir = fleet.host.dir.clone();
    let [channel, key] = ["channel.json", "key"].map(|name| fleet.host.path(name));
    fs::write(
        dir.join("bin/killer"),
        "#!/bin/sh\nn=$(($(cat \"$COUNT\" 2>/dev/null || echo 0) + 1)); echo $n > \"$COUNT\"\n\
         [ $n = \"$KILL\" ] && [ $SIDE = ahead ] && kill -9 $PPID\n\"${0%/*}/real\" \"$@\"; end=$?\n\
         [ $n = \"$KILL\" ] && [ $SIDE = behind ] && kill -9 $PPID\nexit $end\n",
    )
    .unwrap();
    fs::rename(dir.join("bin/aws"), dir.join("bin/real")).unwrap();
    fs::rename(dir.join("bin/killer"), dir.join("bin/aws")).unwrap();
    fs::set_permissions(dir.join("bin/aws"), Permissions::from_mode(0o755)).unwrap();
    let report = json!({"host": "h1", "at": ago(1), "lines": [], "key": "none", "frozen": null,
        "campaigns": [{"subscription": {"campaign": "one", "kit": "tool"}}]});
    fs::write(root.join("made/channel/hosts/h1.json"), report.to_string()).unwrap();
    let cloud = |words: &[&str]| {
        let mut command = fleet.host.command();
        let path = format!(
            "{}:{}",
            fleet.host.path("bin"),
            std::env::var("PATH").unwrap()
        );
        command
            .env("PATH", path)
            .env("MADE_S3", &root)
            .env("MADE_HOLD", "none")
            .env("MADE_RACE", "none");
        command.env("COUNT", dir.join("count")).args(words);
        command
    };
    let ok = |command: &mut Command| {
        let out = command.output().unwrap();
        assert!(out.status.success(), "{out:?}");
    };
    ok(&mut cloud(&["sign", &channel, &key]));
    let mut names = Vec::new();
    for n in 1..=2 {
        let tree = dir.join(format!("tool-{n}"));
        script(&tree.join("bin/tool"), &format!("echo release {n}"));
        script(&tree.join(".kit/checks/says"), "exit 0");
        let place = fleet.hand_in("tool", tree.to_str().unwrap(), "says", &[]);
        names.push(place.file_name().unwrap().to_str().unwrap().to_owned());
    }
    // The gate knows its own copy of the head by the key, so each round starts from a copy of all of it.
    let state = ["s3", "inbox", "key", "key.pub"];
    let kept = dir.join("kept");
    fs::create_dir(&kept).unwrap();
    let copy = |from: &Path, to: &Path| {
        let all = fs::read_dir(from).unwrap().flatten();
        for entry in all.filter(|entry| {
            let name = entry.file_name().into_string().unwrap();
            state.contains(&name.as_str()) || name.starts_with("key.") || name == "state"
        }) {
            let target = to.join(entry.file_name());
            let _ = Command::new("rm").arg("-rf").arg(&target).status().unwrap();
            let done = Command::new("cp")
                .arg("-a")
                .arg(entry.path())
                .arg(&target)
                .status();
            assert!(done.unwrap().success());
        }
    };
    copy(&dir, &kept);
    let mut kills = 0;
    'calls: for n in 1.. {
        for side in ["ahead", "behind"] {
            copy(&kept, &dir);
            let _ = fs::remove_file(dir.join("count"));
            let words = ["gate", &fleet.host.path("inbox"), &channel, &key];
            let out = cloud(&words)
                .env("KILL", n.to_string())
                .env("SIDE", side)
                .output()
                .unwrap();
            if out.status.success() {
                break 'calls;
            }
            assert_eq!(
                std::os::unix::process::ExitStatusExt::signal(&out.status),
                Some(9),
                "{out:?}"
            );
            kills += 1;
            ok(cloud(&words).env("KILL", "0").env("SIDE", side));
            let head = body(&root.join("made/channel/head.json"));
            let row = &head["kits"]["tool"];
            let mut on_trial: Vec<_> = row["earlier"].as_array().into_iter().flatten().collect();
            on_trial.push(&row["staged"]);
            let release = |place: &str| {
                let outcome = outcome(&dir.join("inbox").join(place));
                assert_eq!(outcome["outcome"], "shipped", "{n} {side}: {outcome}");
                outcome["releases"]["s3://made/channel"].as_u64().unwrap()
            };
            let shipped: Vec<_> = names.iter().map(|name| release(name)).collect();
            let named: Vec<_> = on_trial
                .iter()
                .map(|s| s["release"]["generation"].as_u64().unwrap())
                .collect();
            assert_eq!(named, shipped, "{n} {side}: {row}");
            for (number, name) in shipped.iter().zip(&names) {
                let parcel = root.join(format!("made/channel/tool/releases/{number}.json"));
                assert_eq!(body(&parcel)["candidate"], **name, "{n} {side}");
            }
        }
    }
    assert!(kills > 20, "{kills}");
}

/// The archive goes up for five seconds. Rejects a `freeze`, a `stop` or an `advance` that waits for it, and a release that goes on
/// trial behind the freeze.
#[test]
fn a_stop_a_freeze_and_an_advance_do_not_wait_for_a_candidate_that_goes_up() {
    let (fleet, _) = owed::five_pages();
    fleet.ship_draft(&fleet.draft("bad", "bad"), &["--stages", "h1 / *"]);
    let place = fleet.hand_page(&fleet.draft("slow", "slow"));
    let up = fleet.host.dir.join("up");
    let tar = format!(
        "[ \"$1\" != --zstd ] || {{ : > {}; sleep 5; }}\nPATH=${{PATH#*:}} exec tar \"$@\"",
        up.display()
    );
    script(&fleet.host.dir.join("slow-bin/tar"), &tar);
    let path = format!(
        "{}:{}",
        fleet.host.path("slow-bin"),
        std::env::var("PATH").unwrap()
    );
    std::thread::scope(|scope| {
        let gate = scope.spawn(|| {
            fleet.gate_with(
                |command| {
                    command.env("PATH", path);
                },
                &[],
            )
        });
        while !up.exists() {
            std::thread::sleep(Duration::from_millis(10));
        }
        let start = Instant::now();
        fleet.advance();
        fleet.publish("freeze", &["a bad week"]);
        fleet.publish("stop", &["page", "2", "it loses a word"]);
        assert!(
            start.elapsed() < Duration::from_secs(4),
            "{:?}",
            start.elapsed()
        );
        assert!(!gate.is_finished());
        let second = fleet.gate();
        assert!(second.contains("another pass is at work"), "{second}");
        assert!(gate.join().unwrap().status.success());
    });
    ended(&place, "waits", "frozen since");
    assert_eq!(fleet.head()["kits"]["page"].get("staged"), None);
    fleet.publish("lift", &[]);
    fleet.gate();
    ended(&place, "refused", "release 2 was stopped at");
}

/// Rejects a gate that leaves an owed tree for a hand, one that hands it in twice, and one that picks one of two approved trees.
#[test]
fn an_owed_tree_is_handed_in_by_the_timer() {
    let (fleet, first) = owed::five_pages();
    let [second, third] = ["second", "third"].map(|name| fleet.draft(name, name));
    let (old, now) = ("2026-12-25T00:00Z", ago(-1));
    let expected = fleet.host.path("expected");
    let gate = || {
        let out = fleet.gate_with(|_| {}, &["--expected", &expected]);
        (
            out.status.success(),
            text(&[out.stdout, out.stderr].concat()),
        )
    };
    let rows = |trees: [&str; 5]| {
        let hosts = ["h1", "h2", "h3", "h4", "h5"]
            .iter()
            .zip(["one", "two", "three", "four", "five"]);
        let hosts = hosts.zip(trees).rev();
        let rows: Vec<_> = hosts
            .map(|((host, name), tree)| [host, name, old, "page", tree, &now])
            .collect();
        fleet.expect(&rows);
    };
    rows([&first; 5]);
    assert_eq!(gate(), (true, String::new()));
    rows([&second, &second, &second, &second, &third]);
    let (_, said) = gate();
    assert!(
        said.contains("page: its approved tree is not handed in: the file approves 2 trees of it"),
        "{said}"
    );
    rows([&second; 5]);
    let (_, said) = gate();
    assert!(said.contains(": shipped as release 2"), "{said}");
    // The first line of the kit names the host that takes it first.
    let staged = fleet.head()["kits"]["page"]["staged"].clone();
    assert_eq!(
        (&staged["hosts"], &staged["then"]),
        (&json!(["h5"]), &json!([["*"]]))
    );
    assert_eq!(gate(), (true, String::new()));
    fs::write(&expected, "h1 one\n").unwrap();
    let (good, said) = gate();
    assert!(!good && said.contains("expected the fields"), "{said}");
}

/// Rejects an inbox that shows a tree which a killed `hand-in` copied in part, and one that keeps such a copy.
#[test]
fn a_hand_in_that_was_killed_leaves_no_candidate() {
    let (fleet, _) = owed::five_pages();
    let cut = fleet.host.dir.join("inbox/.hand-in.new-4194305");
    fs::create_dir_all(cut.join("tree")).unwrap();
    assert_eq!(fleet.gate(), "");
    assert!(!cut.exists());
}
