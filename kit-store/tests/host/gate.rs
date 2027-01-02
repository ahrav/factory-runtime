//! `gate` ships what a helper hands in with no word of a person, and holds back what it cannot vouch for.

use super::lost::files_in;
use super::*;
use std::time::Instant;

#[path = "first.rs"]
mod first;

impl Fleet {
    pub fn gate_with(&self, set: impl FnOnce(&mut Command), more: &[&str]) -> Output {
        let [inbox, channel, key] = ["inbox", "channel.json", "key"].map(|n| self.host.path(n));
        let mut command = self.host.command();
        command.args(["gate", &inbox, &channel, &key]).args(more);
        set(&mut command);
        command.output().unwrap()
    }

    pub fn gate(&self) -> String {
        let out = self.gate_with(|_| {}, &[]);
        assert!(out.status.success(), "{out:?}");
        text(&out.stdout)
    }

    /// Hands TREE in and gives its place in the inbox.
    pub fn hand_in(&self, kit: &str, tree: &str, checks: &str, stages: &[&str]) -> PathBuf {
        let inbox = self.host.path("inbox");
        let words = ["hand-in", &inbox, kit, "v1", tree, checks, "a made cure"];
        PathBuf::from(self.host.ok(&[&words[..], stages].concat()).trim())
    }

    /// Makes H1 the first host of TREE, with a rest of one minute behind it.
    pub fn hand_page(&self, tree: &str) -> PathBuf {
        self.hand_in(
            "page",
            tree,
            "reads",
            &["--stages", "h1 / *", "--rest", "1"],
        )
    }

    pub fn tool(&self, name: &str) -> String {
        script(
            &self.host.dir.join(name).join("bin/tool"),
            &format!("echo {name}"),
        );
        open_all(&self.host.dir.join(name));
        self.host.path(name)
    }

    /// Ships TREE of KIT by hand and does ACT while its archive goes up. Gives the call's error.
    fn ship_slowly(&self, kit: &str, tree: &str, more: &[&str], act: impl FnOnce()) -> String {
        let [channel, key] = ["channel.json", "key"].map(|name| self.host.path(name));
        let words = ["ship", &channel, &key, kit, "v1", tree, "reads"];
        let out = self.slowly(&[&words[..], more].concat(), act);
        assert!(!out.status.success(), "{out:?}");
        text(&out.stderr)
    }

    /// Runs the call WORDS and does ACT while its archive goes up.
    fn slowly(&self, words: &[&str], act: impl FnOnce()) -> Output {
        let up = self.host.dir.join("up");
        let tar = format!(
            "[ \"$1\" != --zstd ] || {{ : > {}; sleep 3; }}\nPATH=${{PATH#*:}} exec tar \"$@\"",
            up.display()
        );
        script(&self.host.dir.join("slow-bin/tar"), &tar);
        let path = format!(
            "{}:{}",
            self.host.path("slow-bin"),
            std::env::var("PATH").unwrap()
        );
        std::thread::scope(|scope| {
            let call = scope.spawn(|| {
                let mut command = self.host.command();
                command.env("PATH", &path).args(words).output().unwrap()
            });
            while !up.exists() {
                assert!(!call.is_finished(), "no archive goes up");
                std::thread::sleep(Duration::from_millis(10));
            }
            act();
            call.join().unwrap()
        })
    }

    fn head(&self) -> Value {
        body(&self.host.dir.join("channel/head.json"))
    }

    /// Each `--check` invocation records the archive count for `page` in `asked` and runs `text` with `n` set to the 1-based
    /// invocation number.
    fn checker(&self, text: &str) -> String {
        let [program, asked, archives] =
            ["may-ship", "asked", "channel/page/archives"].map(|name| self.host.path(name));
        let notes = format!("ls {archives} | wc -l >> {asked}\nn=$(wc -l < {asked})");
        script(Path::new(&program), &format!("{notes}\n{text}"));
        program
    }

    fn asked(&self) -> Vec<usize> {
        let asked = fs::read_to_string(self.host.dir.join("asked")).unwrap_or_default();
        let lines = asked.lines().map(|line| line.trim().parse().unwrap());
        lines.collect()
    }

    fn gate_by(&self, check: &str, more: &[&str]) -> Output {
        self.gate_with(|_| {}, &[&["--check", check], more].concat())
    }
}

/// A time behind each release so far. It has passed when this returns.
fn just_now() -> String {
    std::thread::sleep(Duration::from_millis(1100));
    let now = ago(0);
    std::thread::sleep(Duration::from_millis(1100));
    now
}

pub fn outcome(place: &Path) -> Value {
    json_at(&place.join("outcome.json"))
}

fn heads(fleet: &Fleet) -> Vec<(Vec<u8>, PathBuf)> {
    let files = fs::read_dir(&fleet.host.dir).unwrap();
    let files = files.map(|file| file.unwrap().path());
    let own = files.filter(|file| file.to_string_lossy().contains("/key.head"));
    let all = own.chain([fleet.host.dir.join("channel/head.json")]);
    all.map(|file| (fs::read(&file).unwrap(), file)).collect()
}

#[track_caller]
pub fn ended(place: &Path, word: &str, why: &str) {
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
        first["candidate"]["name"],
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
    let whole = fs::read(&report).unwrap();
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
    fs::write(&report, &whole).unwrap();
    fleet.gate();
    fs::write(&report, "{").unwrap();
    let place = hand("unread", &[("a", "6")]);
    fleet.gate();
    ended(
        &place,
        "waits",
        "which files its campaigns opened is not known: hosts/made-host.json",
    );
    ended(
        &place,
        "waits",
        "and what whole opened at made-host stands in the report of 20",
    );
    fs::write(&report, whole).unwrap();
    fleet.gate();
    ended(&place, "shipped", "");
}

/// Kills the gate at each call of the bucket, ahead of the call and behind it, and starts it again. Rejects a candidate that is
/// lost, one that is shipped twice, and one that the head names and the outcome does not.
#[test]
fn a_gate_that_is_killed_at_any_call_ships_each_candidate_once() {
    let (fleet, root) = limits::bucket(1000);
    let dir = fleet.host.dir.clone();
    let [channel, key] = ["channel.json", "key"].map(|name| fleet.host.path(name));
    script(
        &dir.join("bin/killer"),
        "n=$(($(cat \"$COUNT\" 2>/dev/null || echo 0) + 1)); echo $n > \"$COUNT\"\n\
         [ $n = \"$KILL\" ] && [ $SIDE = ahead ] && kill -9 $PPID && exit\n\"${0%/*}/real\" \"$@\"; end=$?\n\
         [ $n = \"$KILL\" ] && [ $SIDE = behind ] && kill -9 $PPID\nexit $end",
    );
    fs::rename(dir.join("bin/aws"), dir.join("bin/real")).unwrap();
    fs::rename(dir.join("bin/killer"), dir.join("bin/aws")).unwrap();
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
    directory(&kept).unwrap();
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
                assert_eq!(body(&parcel)["candidate"]["name"], **name, "{n} {side}");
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
        awaits(|| up.exists(), || gate.is_finished());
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
    let (old, now) = ("2026-12-25T00:00Z", just_now());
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
    // The file does not tell which of the two is the later one.
    let (good, said) = gate();
    let why = "page: at least one row cannot establish that its tree is next because of another row. See the reasons in `owed`";
    assert!(!good && said.contains(why), "{said}");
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
    let fourth = fleet.draft("fourth", "fourth");
    fleet.expect(&[
        ["h1", "one", old, "page", &third, &just_now()],
        ["h2", "two", old, "page", &fourth, &just_now()],
    ]);
    let (good, said) = gate();
    assert!(!good && said.contains(why), "{said}");
    assert!(said.contains(": shipped as release 3"), "{said}");
    fs::write(&expected, "h1 one\n").unwrap();
    let (good, said) = gate();
    assert!(!good && said.contains("expected the fields"), "{said}");
}

/// Rejects an inbox that shows a tree which a killed `hand-in` copied in part, and one that keeps such a copy.
#[test]
fn a_hand_in_that_was_killed_leaves_no_candidate() {
    let (fleet, _) = owed::five_pages();
    let cut = fleet.host.dir.join("inbox/.hand-in.new-4194305");
    directory(cut.join("tree")).unwrap();
    assert_eq!(fleet.gate(), "");
    assert!(!cut.exists());
}

/// Candidate A was cut before B and lands behind it. Rejects a gate that ships A over B.
#[test]
fn an_earlier_candidate_that_lands_late_is_refused() {
    let (fleet, _) = owed::five_pages();
    let early = fleet.hand_page(&fleet.draft("early", "early"));
    let away = fleet.host.dir.join("away");
    fs::rename(&early, &away).unwrap();
    let late = fleet.hand_page(&fleet.draft("late", "late"));
    fleet.gate();
    ended(&late, "shipped", "");
    fs::rename(&away, &early).unwrap();
    fleet.gate();
    ended(&early, "refused", "which is not earlier than this one");
    assert_eq!(
        fleet.head()["kits"]["page"]["staged"]["release"]["generation"],
        2
    );
}

/// Release 2 is stopped while the kit is frozen, and a stop leaves the head once a later release stands. Rejects a gate that sees
/// the freeze alone.
#[test]
fn a_stop_refuses_a_candidate_that_waits_for_the_end_of_a_freeze() {
    let (fleet, _) = owed::five_pages();
    fleet.ship_draft(&fleet.draft("bad", "bad"), &["--stages", "h1 / *"]);
    let first = fleet.hand_page(&fleet.draft("a", "a"));
    let second = fleet.hand_page(&fleet.draft("b", "b"));
    fleet.publish("freeze", &["a bad week"]);
    fleet.gate();
    ended(&first, "waits", "it is frozen since");
    fleet.publish("stop", &["page", "2", "it loses a word"]);
    fleet.gate();
    ended(&first, "refused", "release 2 was stopped at");
    ended(&second, "refused", "release 2 was stopped at");
}

/// The head is not in the channel until the next `advance`. Rejects a gate that refuses for good what a later pass can ship.
#[test]
fn a_fault_that_can_pass_makes_a_candidate_wait_and_is_told_behind_an_hour() {
    let (fleet, _) = owed::five_pages();
    let place = fleet.hand_page(&fleet.draft("a", "a"));
    fs::remove_file(fleet.host.dir.join("channel/head.json")).unwrap();
    fleet.gate();
    ended(&place, "waits", "shows no head");
    change(&place.join("outcome.json"), |outcome| {
        outcome["since"] = ago(61).into()
    });
    let out = fleet.gate_with(|_| {}, &[]);
    assert!(!out.status.success(), "{out:?}");
    assert!(text(&out.stderr).contains("has waited since"), "{out:?}");
    fleet.advance();
    fleet.gate();
    ended(&place, "shipped", "");
    let channel = fleet.host.dir.join("channel");
    let place = fleet.hand_page(&fleet.draft("b", "b"));
    fs::rename(&channel, fleet.host.dir.join("away")).unwrap();
    assert!(!fleet.gate_with(|_| {}, &[]).status.success());
    ended(&place, "waits", "");
    fs::rename(fleet.host.dir.join("away"), &channel).unwrap();
    fleet.gate();
    ended(&place, "shipped", "");
    // No store takes a description of this length, so the call itself says so.
    let checks: Vec<_> = (0..1200).map(|n| format!("reads-{n:080}")).collect();
    let [inbox, tree] = [fleet.host.path("inbox"), fleet.draft("c", "c")];
    let words = ["hand-in", &inbox, "page", "v1", &tree, &checks.join(",")];
    let out = fleet.host.command().args(words).output().unwrap();
    assert!(
        text(&out.stderr).contains("no store takes this description"),
        "{out:?}"
    );
}

/// Rejects a gate that ends its pass at one candidate, and one that signs a tree which holds its key.
#[test]
fn one_bad_candidate_costs_no_other_one() {
    let (fleet, _) = owed::five_pages();
    let shut = fleet.hand_in("tool", &fleet.draft("shut", "shut"), "reads", &[]);
    fs::set_permissions(&shut, Permissions::from_mode(0o500)).unwrap();
    let tree = fleet.draft("open", "open");
    let notes = Path::new(&tree).join("notes");
    fs::copy(fleet.host.dir.join("key"), &notes).unwrap();
    fs::set_permissions(&notes, Permissions::from_mode(0o644)).unwrap();
    let key = fleet.hand_page(&tree);
    directory(fleet.host.dir.join("inbox/empty")).unwrap();
    let good = fleet.hand_page(&fleet.draft("good", "good"));
    let out = fleet.gate_with(|_| {}, &[]);
    fs::set_permissions(&shut, Permissions::from_mode(0o700)).unwrap();
    assert!(!out.status.success(), "{out:?}");
    let said = text(&out.stderr);
    assert!(
        said.contains("empty: ") && said.contains("outcome.json"),
        "{said}"
    );
    ended(&key, "refused", "a file of its tree is the private key");
    ended(&good, "shipped", "");
}

/// A pass ended between the release and the head, and a hand shipped another tree. Rejects a word that the first one was shipped, and advice
/// to delete what a host can have run.
#[test]
fn a_release_that_no_head_named_is_not_called_shipped() {
    for same in [false, true] {
        let (fleet, _) = owed::five_pages();
        let tree = fleet.draft("a", "a");
        let place = fleet.hand_page(&tree);
        let before = heads(&fleet);
        fleet.gate();
        for (bytes, file) in before {
            fs::write(file, bytes).unwrap();
        }
        fs::remove_file(place.join("outcome.json")).unwrap();
        let rush = fleet.draft("rush", "rush");
        fleet.ship_draft(if same { &tree } else { &rush }, &["--urgent", "a rush"]);
        fleet.gate();
        ended(
            &place,
            "refused",
            "a pass that was cut off made release 2 of it",
        );
        let why = outcome(&place)["why"].clone();
        // A head that was replaced can have named release 2, so its tree is a way back.
        assert!(
            !why.as_str().unwrap().contains("`withdraw`"),
            "{same}: {why}"
        );
    }
}

/// Rejects a gate that takes a missing word of a host for a yes.
#[test]
fn a_host_that_does_not_tell_what_is_open_holds_the_release_back() {
    let (fleet, _) = owed::five_pages();
    let report = fleet.host.dir.join("channel/hosts/h2.json");
    let kept = fs::read(&report).unwrap();
    let place = fleet.hand_page(&fleet.draft("a", "a"));
    change(&report, |report| {
        report["directories"] = json!([]);
        report["lines"] = json!(["two: the record of its files does not read: EOF"]);
    });
    fleet.gate();
    ended(
        &place,
        "waits",
        "the record of the files of two at h2 does not read",
    );
    fs::write(&report, &kept).unwrap();
    change(&report, |report| {
        report["version"] = "0.3.10".into();
        report["directories"][0]
            .as_object_mut()
            .unwrap()
            .remove("opens");
        report["lines"] =
            json!(["two: /made holds release 1, without 2 that `forget-paths` took out"]);
    });
    fleet.gate();
    ended(
        &place,
        "refused",
        "does not report which files two opened. It runs 0.3.10",
    );
}

/// Nine joins of one host have long lists. Rejects a report that grows past what a publisher reads.
#[test]
fn long_lists_of_open_files_leave_the_report_readable() {
    let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i"];
    let fleet = pages(&[&names, &[], &[], &[], &[]]);
    let list: String = (0..3900).map(|n| format!("notes/{n}\n")).collect();
    fs::write(fleet.host.dir.join("list"), list + "PAGE.md\nmark\n").unwrap();
    for name in names {
        let file = fleet.host.path(&format!("{name}.json"));
        change(Path::new(&file), |join| join["open"] = "list".into());
        assert!(fleet.on(1, &["join", &file]).status.success());
    }
    let state = fleet.host.dir.join("store-1/state.json");
    change(&state, |state| state["reported"][0] = ago(11).into());
    fleet.pass(1);
    let report = fleet.host.dir.join("channel/hosts/h1.json");
    assert!(report.metadata().unwrap().len() < 256 * 1024);
    let report = json_at(&report);
    let rows = report["directories"].as_array().unwrap().iter();
    let told: Vec<_> = rows.map(|row| row["opens"].is_object()).collect();
    assert!(told[..5].iter().all(|told| *told) && !told[8], "{told:?}");
    let place = fleet.hand_page(&fleet.draft("first", "first"));
    script(&place.join("tree/.kit/checks/reads"), "exit 0");
    let digest = fleet.gate();
    assert!(digest.contains("refused"), "{digest}");
}

/// The first line of the kit is a campaign that no store has. Rejects a gate that sends an owed tree there first, one that a bad row
/// of another kit stops, one that leaves a tree owed since an old candidate has its name, and one that ships an approval which the
/// file has taken back.
#[test]
fn an_owed_tree_starts_at_a_host_that_has_its_kit_and_follows_the_file() {
    let (fleet, first) = owed::five_pages();
    let [second, third] = ["second", "third"].map(|name| fleet.draft(name, name));
    let day = "2026-12-25T00:00Z";
    let now = just_now();
    let expected = fleet.host.path("expected");
    let rows = |tree: &str| {
        fleet.expect(&[
            ["h5", "nobody", day, "page", tree, &now],
            ["h3", "three", day, "page", tree, &now],
            ["h1", "one", day, "page", tree, &now],
            ["h1", "one", day, "tool", "/absent", &now],
        ]);
        fleet.gate_with(|_| {}, &["--expected", &expected])
    };
    fleet.publish("freeze", &["a bad week"]);
    let out = rows(&second);
    assert!(
        !out.status.success() && text(&out.stderr).contains("does not read"),
        "{out:?}"
    );
    let places = || {
        let all = fs::read_dir(fleet.host.dir.join("inbox"))
            .unwrap()
            .flatten();
        let mut all: Vec<_> = all.map(|e| e.path()).filter(|p| p.is_dir()).collect();
        all.sort();
        all
    };
    let [old] = &places()[..] else { panic!() };
    ended(old, "waits", "it is frozen");
    fleet.expect(&[["h3", "three", day, "page", &third, &now]]);
    fleet.gate_with(|_| {}, &["--expected", &expected]);
    ended(old, "refused", "does not approve this tree any more");
    fleet.publish("lift", &[]);
    fleet.gate_with(|_| {}, &["--expected", &expected]);
    let staged = fleet.head()["kits"]["page"]["staged"].clone();
    assert_eq!(staged["hosts"], json!(["h3"]), "{staged}");
    let new = places().into_iter().find(|place| place != old).unwrap();
    ended(&new, "shipped", "");
    drop(first);
}

/// The archive goes from the channel ahead of the signature, as a `withdraw` of an equal tree can take it. Rejects a release whose
/// archive is not there. Then a second hand ships while the first archive goes up. Rejects a first one that goes over it.
#[test]
fn a_ship_signs_only_what_the_channel_still_has_and_never_over_a_later_one() {
    let (fleet, root) = limits::bucket(1000);
    let bin = fleet.host.dir.join("bin");
    fs::rename(bin.join("aws"), bin.join("real")).unwrap();
    let gone = "\"${0%/*}/real\" \"$@\" || exit\ncase \"$*\" in *archives*) [ -e \"$MADE_S3/once\" ] || { : > \"$MADE_S3/once\"; rm \"$MADE_S3\"/made/channel/tool/archives/*; } ;; esac";
    script(&bin.join("aws"), gone);
    let [channel, key] = ["channel.json", "key"].map(|name| fleet.host.path(name));
    assert!(fleet.cloud(&["sign", &channel, &key]).status.success());
    let tree = fleet.draft("tree", "tree");
    let out = fleet.cloud(&["ship", &channel, &key, "tool", "v1", &tree, "says"]);
    assert!(out.status.success(), "{out:?}");
    assert!(root.join("once").exists());
    let archives = fs::read_dir(root.join("made/channel/tool/archives")).unwrap();
    assert_eq!(archives.count(), 1);

    let (fleet, _) = owed::five_pages();
    let slow = fleet.draft("slow", "slow");
    let said = fleet.ship_slowly("page", &slow, &["--stages", "h1 / *"], || {
        fleet.ship_draft(&fleet.draft("rush", "rush"), &["--urgent", "a rush"]);
    });
    assert!(
        said.contains("release 2 was shipped while this one went up"),
        "{said}"
    );
    assert_eq!(
        fleet.head()["kits"]["page"]["staged"]["release"]["generation"],
        2
    );
}

/// H1 has the kit `tool` from one channel and H2 from another one. The second value names both files.
pub fn two_channels() -> (Fleet, String) {
    two_channels_with("echo one")
}

/// The same with a first release whose tool runs TEXT.
pub fn two_channels_with(text: &str) -> (Fleet, String) {
    let fleet = Fleet { host: Host::bare() };
    let dir = fleet.host.dir.clone();
    let mut other = json_at(&dir.join("channel.json"));
    directory(dir.join("other")).unwrap();
    other["source"] = fleet.host.path("other").into();
    fs::write(dir.join("other.json"), other.to_string()).unwrap();
    fleet.add(1, "channel.json");
    fleet.add(2, "other.json");
    let [first, second, key, tree] = [
        fleet.host.path("channel.json"),
        fleet.host.path("other.json"),
        fleet.host.path("key"),
        fleet.tree("one", text),
    ];
    let files = format!("{first},{second}");
    fleet.host.ok(&[
        "ship",
        &files,
        &key,
        "tool",
        "v1",
        &tree,
        "says",
        "--urgent",
        "the first",
    ]);
    fleet.host.ok(&["sign", &files, &key, "tool"]);
    (1..=2).for_each(|n| drop(fleet.pass(n)));
    (fleet, files)
}

/// One candidate goes to two channels. A pass ends between the two, and the release is stopped in the first. Rejects a gate that
/// ships it in the second one then. A tree that has shipped in one channel is then owed in the other. Rejects a gate that takes the
/// finished candidate for an answer.
#[test]
fn a_candidate_of_two_channels_follows_what_became_of_it_in_the_first() {
    for stopped in [true, false] {
        let (fleet, files) = two_channels();
        let dir = fleet.host.dir.clone();
        let [inbox, key] = ["inbox", "key"].map(|name| fleet.host.path(name));
        let heads = || {
            let all = fs::read_dir(&dir)
                .unwrap()
                .flatten()
                .map(|file| file.path());
            let own = all.filter(|file| file.to_string_lossy().contains("/key.head"));
            let own = own.filter(|file| fs::read_to_string(file).unwrap().contains("/other\""));
            let all = own.chain([dir.join("other/head.json")]);
            all.map(|file| (fs::read(&file).unwrap(), file))
                .collect::<Vec<_>>()
        };
        let before = heads();
        let place = fleet.hand_in("tool", &fleet.tool("two"), "says", &["--stages", "h1 / *"]);
        let kept = dir.join("kept");
        directory(&kept).unwrap();
        let copy = |from: &Path, to: &Path| {
            let done = Command::new("cp")
                .arg("-a")
                .arg(from)
                .arg(to)
                .status()
                .unwrap();
            assert!(done.success());
        };
        copy(&place.join("tree"), &kept);
        fleet.host.ok(&["gate", &inbox, &files, &key]);
        assert_eq!(outcome(&place)["releases"].as_object().unwrap().len(), 2);
        // The second channel shows none of it.
        for (bytes, file) in before {
            fs::write(file, bytes).unwrap();
        }
        fs::remove_file(dir.join("other/tool/releases/2.json")).unwrap();
        let second = || {
            body(&dir.join("other/head.json"))["kits"]["tool"]
                .get("staged")
                .is_some()
        };
        assert!(!second());
        if stopped {
            fs::remove_file(place.join("outcome.json")).unwrap();
            copy(&kept.join("tree"), &place);
            fleet.publish("stop", &["tool", "2", "it loses rows"]);
            fleet.host.ok(&["gate", &inbox, &files, &key]);
            ended(
                &place,
                "refused",
                "it was shipped in one channel, and release 2 was stopped at",
            );
            let why = outcome(&place)["why"].clone();
            assert!(!why.as_str().unwrap().contains("no head named"), "{why}");
            assert!(!second());
            continue;
        }
        let candidate = json_at(&place.join("candidate.json"));
        fs::remove_dir_all(&place).unwrap();
        let first = body(&dir.join("channel/tool/releases/2.json"));
        let at = candidate["at"].as_str().unwrap();
        fleet.expect(&[[
            "h2",
            "c2",
            "2026-12-25T00:00Z",
            "tool",
            &fleet.host.path("two"),
            at,
        ]]);
        copy(&dir.join("inbox"), &dir.join("empty"));
        let expected = fleet.host.path("expected");
        // The name of an owed candidate comes from its kit, time and digest, so the finished one is made by the first pass.
        let words = ["gate", &inbox, &files, &key, "--expected", &expected];
        fleet.host.ok(&words);
        assert!(second(), "{first}");
        let made = dir
            .join("inbox")
            .join(first["candidate"]["name"].as_str().unwrap());
        ended(&made, "shipped", "");
        let releases = fs::read_dir(dir.join("channel/tool/releases"))
            .unwrap()
            .count();
        assert_eq!(releases, 2);
    }
}

/// A home can be a link to another disk. Rejects a gate that then ships nothing.
#[test]
fn the_inbox_and_a_tree_can_lie_behind_a_link() {
    let (fleet, _) = owed::five_pages();
    let home = fleet.host.dir.join("home");
    std::os::unix::fs::symlink(&fleet.host.dir, &home).unwrap();
    let below = |path: &str| {
        let name = Path::new(path).strip_prefix(&fleet.host.dir).unwrap();
        home.join(name).to_str().unwrap().to_owned()
    };
    let inbox = below(&fleet.host.path("inbox"));
    let tree = below(&fleet.draft("a", "a"));
    let place = fleet.host.ok(&[
        "hand-in", &inbox, "page", "v1", &tree, "reads", "a cure", "--stages", "h1 / *",
    ]);
    let [channel, key] = ["channel.json", "key"].map(|name| fleet.host.path(name));
    fleet.host.ok(&["gate", &inbox, &channel, &key]);
    ended(Path::new(place.trim()), "shipped", "");
    let tree = below(&fleet.draft("b", "b"));
    fleet.expect(&[["h1", "one", "2026-12-25T00:00Z", "page", &tree, &just_now()]]);
    let expected = below(&fleet.host.path("expected"));
    fleet
        .host
        .ok(&["gate", &inbox, &channel, &key, "--expected", &expected]);
    let staged = fleet.head()["kits"]["page"]["staged"].clone();
    assert_eq!(staged["release"]["generation"], 3, "{staged}");
}

/// Rejects a gate that ships an approval which the file has taken back while another line does not read, one that hands in a tree
/// ahead of the time of its approval, one that is silent about an owed tree which it refused, and one where a doubled line of one
/// kit holds up another.
#[test]
fn an_owed_tree_goes_by_the_file_and_its_refusal_is_told() {
    let (fleet, _) = owed::five_pages();
    let day = "2026-12-25T00:00Z";
    let expected = fleet.host.path("expected");
    let gate = || fleet.gate_with(|_| {}, &["--expected", &expected]);
    let count = || {
        let all = fs::read_dir(fleet.host.dir.join("inbox"))
            .unwrap()
            .flatten();
        all.filter(|entry| entry.path().is_dir()).count()
    };
    let tree = fleet.draft("a", "a");
    fleet.expect(&[["h1", "one", day, "page", &tree, &ago(-4)]]);
    assert!(gate().status.success());
    assert_eq!(count(), 0);
    fleet.publish("freeze", &["a bad week"]);
    let now = just_now();
    let good = ["h1", "one", day, "page", &tree, &now];
    fleet.expect(&[good]);
    assert!(gate().status.success());
    assert_eq!(count(), 1);
    fleet.publish("lift", &[]);
    let place = fs::read_dir(fleet.host.dir.join("inbox"))
        .unwrap()
        .flatten();
    let place = place
        .map(|entry| entry.path())
        .find(|path| path.is_dir())
        .unwrap();
    let gone = ["h1", "one", day, "page", "-", "-"];
    fleet.expect(&[gone, ["h2", "two", day, "tool", "/absent", day]]);
    assert!(!gate().status.success());
    ended(
        &place,
        "waits",
        "no line approves it, and one does not read",
    );
    // Two words on another kit are no doubt about this one.
    let twice = ["h2", "two", day, "tool", &tree, day];
    let other = ["h2", "two", day, "tool", "-", "-"];
    fleet.expect(&[good, twice, other]);
    let out = gate();
    assert!(
        text(&out.stderr).contains("two has this kit twice at h2"),
        "{out:?}"
    );
    ended(&place, "shipped", "");
    let tree = fleet.draft("b", "b");
    let notes = Path::new(&tree).join("notes");
    fs::copy(fleet.host.dir.join("key"), &notes).unwrap();
    fs::set_permissions(&notes, Permissions::from_mode(0o644)).unwrap();
    fleet.expect(&[["h1", "one", day, "page", &tree, &just_now()]]);
    assert!(text(&gate().stdout).contains("the private key"));
    let out = gate();
    assert!(!out.status.success(), "{out:?}");
    assert!(
        text(&out.stderr).contains("the approved tree was refused at"),
        "{out:?}"
    );
}

/// A pass ended between two channels. Behind it the file takes the approval back, or a person ships another tree in the first
/// channel. Rejects a gate that goes on to the second one, and a `hand-in` whose inbox lies in the tree.
#[test]
fn a_later_word_ends_a_candidate_between_two_channels() {
    for way in ["revoked", "withdrawn", "overtaken"] {
        let (fleet, files) = two_channels();
        let [channel, inbox, key, expected] =
            ["channel.json", "inbox", "key", "expected"].map(|name| fleet.host.path(name));
        let (tree, other) = (fleet.tool("two"), fleet.host.dir.join("other"));
        let day = "2026-12-25T00:00Z";
        let rows = |tree: &str, at: &str| {
            fleet.expect(&[
                ["h1", "c1", day, "tool", tree, at],
                ["h2", "c2", day, "tool", tree, at],
            ]);
        };
        rows(&tree, &just_now());
        // The second channel takes no release for now.
        fs::set_permissions(other.join("tool/releases"), Permissions::from_mode(0o500)).unwrap();
        let gate = || {
            let words = ["gate", &inbox, &files, &key, "--expected", &expected];
            fleet.host.command().args(words).output().unwrap()
        };
        let out = gate();
        assert!(text(&out.stdout).contains(": waits: "), "{out:?}");
        fs::set_permissions(other.join("tool/releases"), Permissions::from_mode(0o700)).unwrap();
        let place = fs::read_dir(&inbox)
            .unwrap()
            .flatten()
            .map(|entry| entry.path());
        let place = place.into_iter().find(|path| path.is_dir()).unwrap();
        let why = match way {
            "revoked" => {
                rows("-", "-");
                "does not approve this tree any more"
            }
            "withdrawn" => {
                drop(fleet.pass(1));
                let first = fleet.host.dir.join("channel/head.json");
                let mut head = body(&first);
                let row = &mut head["kits"]["tool"];
                row["stands"] = row["staged"]["release"].clone();
                row.as_object_mut().unwrap().remove("staged");
                head["serial"] = 9.into();
                sign_head(&fleet.host, &head);
                fleet.publish("withdraw", &["tool", "2", "it held a secret"]);
                "it was shipped in one channel, and release 2 has this tree and was withdrawn at"
            }
            _ => {
                let rush = fleet.tool("rush");
                fleet.host.ok(&[
                    "ship", &channel, &key, "tool", "v1", &rush, "says", "--urgent", "a cure",
                ]);
                "it was shipped in one channel, and release 3 was shipped by hand"
            }
        };
        gate();
        ended(&place, "refused", why);
        assert_eq!(
            fs::read_dir(other.join("tool/releases")).unwrap().count(),
            1
        );
        let within = Path::new(&tree).join("inbox");
        let words = [
            "hand-in",
            within.to_str().unwrap(),
            "tool",
            "v1",
            &tree,
            "says",
        ];
        let out = fleet.host.command().args(words).output().unwrap();
        assert!(
            text(&out.stderr).contains("the inbox lies in the tree"),
            "{out:?}"
        );
    }
}

/// A `withdraw` says that a tree shall not be in the channel. Rejects a release that brings the tree back behind that word, by the
/// gate or by a hand whose archive goes up meanwhile.
#[test]
fn a_withdrawn_tree_does_not_come_back_by_a_call_that_began_before() {
    let (fleet, first) = owed::five_pages();
    fleet.ship_draft(&fleet.draft("second", "second"), &["--urgent", "a cure"]);
    let place = fleet.hand_page(&first);
    let withdraw = || fleet.publish("withdraw", &["page", "1", "it held a secret"]);
    let said = fleet.ship_slowly("page", &first, &["--stages", "h1 / *"], || drop(withdraw()));
    assert!(
        said.contains("release 1 has this tree and was withdrawn at"),
        "{said}"
    );
    fleet.gate();
    ended(
        &place,
        "refused",
        "release 1 has this tree and was withdrawn at",
    );
    let count = |name: &str| {
        let dir = fleet.host.dir.join("channel/page").join(name);
        fs::read_dir(dir).unwrap().count()
    };
    assert_eq!((count("archives"), count("releases")), (1, 2));
}

/// Without a head the newest release is the last one. Rejects a slow `ship` that goes over a later one there.
#[test]
fn a_slow_ship_stops_behind_a_later_one_in_a_channel_without_a_head() {
    let host = Host::bare();
    let fleet = Fleet { host };
    let slow = fleet.draft("slow", "slow");
    let rush = fleet.draft("rush", "rush");
    let said = fleet.ship_slowly("page", &slow, &[], || {
        let [channel, key] = ["channel.json", "key"].map(|name| fleet.host.path(name));
        fleet
            .host
            .ok(&["ship", &channel, &key, "page", "v1", &rush, "reads"]);
    });
    assert!(
        said.contains("release 1 was shipped while this one went up"),
        "{said}"
    );
}

/// A hand ships the approved tree in one of two channels. Rejects a gate that then leaves the other one without it.
#[test]
fn a_release_by_hand_in_one_channel_leaves_the_tree_owed_in_the_other() {
    let (fleet, files) = two_channels();
    let tree = fleet.tool("two");
    let at = just_now();
    let [channel, inbox, key, expected] =
        ["channel.json", "inbox", "key", "expected"].map(|name| fleet.host.path(name));
    fleet.host.ok(&[
        "ship", &channel, &key, "tool", "v1", &tree, "says", "--urgent", "a cure",
    ]);
    fleet.expect(&[["h2", "c2", "2026-12-25T00:00Z", "tool", &tree, &at]]);
    let out = fleet
        .host
        .command()
        .args(["gate", &inbox, &files, &key, "--expected", &expected])
        .output()
        .unwrap();
    let head = body(&fleet.host.dir.join("other/head.json"));
    assert_eq!(
        head["kits"]["tool"]["staged"]["release"]["generation"], 2,
        "{out:?} {head}"
    );
    let releases = fs::read_dir(fleet.host.dir.join("channel/tool/releases")).unwrap();
    assert_eq!(releases.count(), 2);
}

/// The channel has a release of the kit from before its head. Rejects a gate that does not know the checks of that release. A text
/// that no record of a release takes ends the `hand-in`.
#[test]
fn a_kit_that_the_head_does_not_name_yet_keeps_its_checks() {
    let fleet = Fleet { host: Host::bare() };
    fleet.add(1, "channel.json");
    let [channel, key, inbox] = ["channel.json", "key", "inbox"].map(|name| fleet.host.path(name));
    fleet.host.ok(&[
        "ship",
        &channel,
        &key,
        "tool",
        "v1",
        &fleet.tool("one"),
        "says",
    ]);
    fleet.host.ok(&["sign", &channel, &key]);
    fleet.pass(1);
    let place = fleet.hand_in("tool", &fleet.tool("two"), "says", &["--stages", "h1 / *"]);
    fleet.gate();
    ended(&place, "shipped", "");
    let tree = fleet.tool("three");
    let long = "\u{1}".repeat(9000);
    let words = ["hand-in", &inbox, "tool", "v1", &tree, "says", &long];
    let out = fleet.host.command().args(words).output().unwrap();
    assert!(
        text(&out.stderr).contains("too long for the record of a release"),
        "{out:?}"
    );
}

fn count(fleet: &Fleet, name: &str) -> usize {
    let dir = fleet.host.dir.join("channel/page").join(name);
    fs::read_dir(dir).unwrap().count()
}

#[test]
fn no_archive_of_a_withdrawn_tree_stays_behind_an_upload() {
    for freeze in [false, true] {
        let (fleet, first) = owed::five_pages();
        fleet.ship_draft(&fleet.draft("second", "second"), &["--urgent", "a cure"]);
        let place = fleet.hand_page(&first);
        let [inbox, channel, key] =
            ["inbox", "channel.json", "key"].map(|name| fleet.host.path(name));
        let archives = fleet.host.dir.join("channel/page/archives");
        fleet.slowly(&["gate", &inbox, &channel, &key], || {
            if freeze {
                fleet.publish("freeze", &["a bad week"]);
            }
            fleet.publish("withdraw", &["page", "1", "it held a secret"]);
        });
        ended(
            &place,
            "refused",
            "release 1 has this tree and was withdrawn at",
        );
        assert_eq!(
            (count(&fleet, "archives"), count(&fleet, "releases")),
            (1, 2)
        );
        assert!(!place.join("sent").exists());

        // The pass ended with the archive in the channel, and the delete is denied at first.
        let place = fleet.hand_page(&fleet.draft("third", "third"));
        fs::write(place.join("sent"), "0".repeat(64)).unwrap();
        let digest = json_at(&place.join("candidate.json"))["digest"].clone();
        let mut second = body(&fleet.host.dir.join("channel/page/releases/2.json"));
        second["release"]["digest"] = digest;
        second["withdrawn"] = json!({"at": ago(-1), "why": "a secret"});
        sign_at(&fleet.host, "channel/page/releases/2.json", &second);
        fs::set_permissions(&archives, Permissions::from_mode(0o500)).unwrap();
        fleet.gate();
        fs::set_permissions(&archives, Permissions::from_mode(0o755)).unwrap();
        ended(&place, "waits", "its archive can still lie in");
        // A freeze is no reason to be silent about that.
        change(&place.join("outcome.json"), |outcome| {
            outcome["since"] = ago(61).into()
        });
        fs::set_permissions(&archives, Permissions::from_mode(0o500)).unwrap();
        let out = fleet.gate_with(|_| {}, &[]);
        fs::set_permissions(&archives, Permissions::from_mode(0o755)).unwrap();
        assert!(!out.status.success(), "{out:?}");
        fs::remove_file(place.join("sent")).unwrap();
        directory(place.join("sent")).unwrap();
        assert!(!fleet.gate_with(|_| {}, &[]).status.success());
        ended(&place, "waits", "/sent: ");
        fs::remove_dir(place.join("sent")).unwrap();
        fs::write(place.join("sent"), "0".repeat(64)).unwrap();
        fleet.gate();
        ended(
            &place,
            "refused",
            "release 2 has this tree and was withdrawn at",
        );
        assert_eq!(count(&fleet, "archives"), 0);
    }
}

/// Release 1 was withdrawn, and a person shipped its tree again on purpose. Rejects a refusal of an older candidate that takes the
/// archive from the release in use, also behind a gap in the numbers.
#[test]
fn a_refused_candidate_leaves_the_archive_of_a_release_in_use() {
    let (fleet, first) = owed::five_pages();
    fleet.ship_draft(&fleet.draft("second", "second"), &["--urgent", "a cure"]);
    let place = fleet.hand_page(&first);
    change(&place.join("candidate.json"), |own| {
        own["contract"] = "v2".into()
    });
    fs::write(place.join("sent"), "0".repeat(64)).unwrap();
    fleet.publish("withdraw", &["page", "1", "a wrong word"]);
    fleet.ship_draft(&first, &["--urgent", "it was right"]);
    fs::remove_file(fleet.host.dir.join("channel/page/releases/2.json")).unwrap();
    fleet.gate();
    ended(&place, "refused", "was withdrawn at");
    assert_eq!(count(&fleet, "archives"), 2);
    fleet.pass(1);
    assert_eq!(fleet.page("one"), "first");
}

/// A person ships the tree of a waiting candidate under another contract. Rejects a gate that puts the candidate over it.
#[test]
fn a_later_release_by_hand_of_the_same_tree_under_other_words_stands() {
    let (fleet, _) = owed::five_pages();
    let tree = fleet.draft("a", "a");
    let place = fleet.hand_page(&tree);
    let [channel, key] = ["channel.json", "key"].map(|name| fleet.host.path(name));
    fleet.host.ok(&[
        "ship",
        &channel,
        &key,
        "page",
        "v2",
        &tree,
        "reads",
        "--urgent",
        "a new contract",
    ]);
    fleet.gate();
    ended(&place, "refused", "release 2 was shipped by hand");
}

/// Rejects a gate that is silent about a refused tree which the file still approves, one that asks for the path of a tree whose
/// candidate waits already, and one that takes the first of two words of a doubled line.
#[test]
fn the_word_on_an_approved_tree_reaches_the_timer_where_a_person_is_needed() {
    let (fleet, first) = owed::five_pages();
    let day = "2026-12-25T00:00Z";
    let expected = fleet.host.path("expected");
    let gate = || fleet.gate_with(|_| {}, &["--expected", &expected]);
    let tree = fleet.draft("a", "a");
    let place = fleet.hand_page(&tree);
    let digest = json_at(&place.join("candidate.json"))["digest"].clone();
    fleet.publish("freeze", &["a bad week"]);
    let now = just_now();
    fleet.expect(&[["h1", "one", day, "page", digest.as_str().unwrap(), &now]]);
    let out = gate();
    assert!(out.status.success(), "{out:?}");
    ended(&place, "waits", "it is frozen");
    fs::remove_dir_all(&place).unwrap();
    fleet.expect(&[["h1", "one", day, "page", &tree, &now]]);
    assert!(gate().status.success());
    fleet.publish("lift", &[]);
    fleet.ship_draft(&fleet.draft("b", "b"), &["--urgent", "a cure"]);
    fleet.publish("stop", &["page", "2", "it loses a word"]);
    for _ in 0..3 {
        gate();
    }
    let out = gate();
    assert!(!out.status.success(), "{out:?}");
    assert!(
        text(&out.stderr).contains("the approved tree was refused at"),
        "{out:?}"
    );
    // A person ships that tree, so nobody is needed any more.
    fleet.ship_draft(&tree, &["--urgent", "it is right"]);
    let out = gate();
    assert!(out.status.success(), "{out:?}");
    let last = just_now();
    fleet.expect(&[
        ["h1", "one", day, "page", &tree, &last],
        ["h1", "one", day, "page", &first, &last],
    ]);
    let out = gate();
    assert!(
        text(&out.stderr).contains("one has this kit twice at h1"),
        "{out:?}"
    );
    assert!(!text(&out.stdout).contains("shipped"), "{out:?}");
}

/// A planned change of the key ends while an archive goes up. Rejects a call that then finds no release by the old key and deletes
/// the archive of the one that stands.
#[test]
fn a_failed_ship_deletes_nothing_behind_a_change_of_the_key() {
    let (fleet, first) = owed::five_pages();
    let [channel, key, next] = ["channel.json", "key", "next"].map(|name| fleet.host.path(name));
    fleet.host.ok(&["key", &next]);
    let words = [
        "ship", &channel, &key, "page", "v2", &first, "reads", "--stages", "h1 / *",
    ];
    let out = fleet.slowly(&words, || {
        fleet.host.ok(&["rotate", &channel, &key, &next]);
    });
    assert!(!out.status.success(), "{out:?}");
    assert_eq!(count(&fleet, "archives"), 1);
}

/// Behind the hand-in of an owed tree another line approves another tree at the same time. Rejects a gate that ships the one that
/// waits, since `owed` picks none of the two.
#[test]
fn an_owed_tree_that_waits_yields_to_a_second_approval() {
    let (fleet, _) = owed::five_pages();
    let day = "2026-12-25T00:00Z";
    let expected = fleet.host.path("expected");
    let gate = || fleet.gate_with(|_| {}, &["--expected", &expected]);
    let [tree, other] = ["a", "b"].map(|name| fleet.draft(name, name));
    let now = just_now();
    fleet.publish("freeze", &["a bad week"]);
    fleet.expect(&[["h1", "one", day, "page", &tree, &now]]);
    assert!(gate().status.success());
    let places = fs::read_dir(fleet.host.dir.join("inbox"))
        .unwrap()
        .flatten();
    let place = places
        .map(|entry| entry.path())
        .find(|path| path.is_dir())
        .unwrap();
    assert!(fleet.gate_with(|_| {}, &[]).status.success());
    ended(
        &place,
        "waits",
        "this pass has no file of expected campaigns",
    );
    fleet.publish("lift", &[]);
    let rows = |second: &str| {
        fleet.expect(&[
            ["h1", "one", day, "page", &tree, &now],
            ["h2", "two", day, "page", second, &now],
        ]);
    };
    fs::write(
        &expected,
        fs::read_to_string(&expected).unwrap() + "h2 two page\n",
    )
    .unwrap();
    gate();
    ended(
        &place,
        "waits",
        "a line that can approve another tree does not read",
    );
    rows("/absent");
    gate();
    ended(
        &place,
        "waits",
        "another line approves a tree of this kit that does not read",
    );
    rows(&other);
    gate();
    ended(
        &place,
        "refused",
        "another line approves another tree of this kit",
    );
    assert_eq!(count(&fleet, "releases"), 1);
}

#[test]
fn an_owed_tree_beside_an_approval_without_a_date_is_refused_with_that_reason() {
    let (fleet, _) = owed::five_pages();
    let day = "2026-12-25T00:00Z";
    let expected = fleet.host.path("expected");
    let gate = || fleet.gate_with(|_| {}, &["--expected", &expected]);
    let [tree, other] = ["a", "b"].map(|name| fleet.draft(name, name));
    let now = just_now();
    fleet.publish("freeze", &["a bad week"]);
    fleet.expect(&[["h1", "one", day, "page", &tree, &now]]);
    assert!(gate().status.success());
    let mut places = fs::read_dir(fleet.host.dir.join("inbox")).unwrap();
    let place = places.find_map(|entry| Some(entry.unwrap().path()).filter(|path| path.is_dir()));
    fleet.publish("lift", &[]);
    fleet.expect(&[
        ["h1", "one", day, "page", &tree, &now],
        ["h2", "two", day, "page", &other, "-"],
    ]);
    gate();
    let why = "another line approves another tree of this kit, and has no date";
    ended(&place.unwrap(), "refused", why);
    assert_eq!(count(&fleet, "releases"), 1);
}

/// The last release has the check `reads` too, so the tree needs no program of that name. Rejects a gate whose look for one holds a candidate.
#[test]
fn a_look_for_a_check_of_the_last_release_holds_up_no_candidate() {
    let (fleet, _) = owed::five_pages();
    let first = fleet.hand_page(&fleet.draft("a", "a"));
    let second = fleet.hand_page(&fleet.draft("b", "b"));
    let [inbox, channel, key] = ["inbox", "channel.json", "key"].map(|n| fleet.host.path(n));
    let mut gate = fleet.host.command();
    gate.args(["gate", &inbox, &channel, &key]);
    let look = format!("LOOK={}", first.join("tree/.kit/checks/reads").display());
    let out = cut::behind(&[look], &fleet.host, &gate);
    for place in [first, second] {
        ended(&place, "shipped", "");
    }
    assert_eq!(count(&fleet, "releases"), 3, "{out:?}");
}

/// Rejects a gate that refuses the candidate, and one that lets the later candidate of the kit by.
#[test]
fn a_candidate_waits_where_the_look_at_the_program_of_a_check_fails() {
    let (fleet, _) = owed::five_pages();
    let tree = fleet.draft("starts", "starts");
    script(&Path::new(&tree).join(".kit/checks/starts"), "exit 0");
    let place = fleet.hand_in("page", &tree, "reads,starts", &["--stages", "h1 / *"]);
    let tree = fleet.draft("later", "later");
    script(&Path::new(&tree).join(".kit/checks/starts"), "exit 0");
    let later = fleet.hand_in("page", &tree, "reads,starts", &["--stages", "h1 / *"]);
    let [inbox, channel, key] = ["inbox", "channel.json", "key"].map(|n| fleet.host.path(n));
    let mut gate = fleet.host.command();
    gate.args(["gate", &inbox, &channel, &key]);
    let program = place.join("tree/.kit/checks/starts");
    let look = format!("LOOK={}", program.display());
    let mut waited = false;
    for turn in 1.. {
        let faults = [look.clone(), cut::nth(5, turn)];
        let out = cut::behind(&faults, &fleet.host, &gate);
        let last = outcome(&place);
        if last["outcome"] == "shipped" {
            break;
        }
        assert!(cut::met(&out), "{turn}: {out:?}");
        assert_eq!(last["outcome"], "waits", "{turn}: {last}");
        let why = last["why"].as_str().unwrap();
        waited |= why.ends_with("checks/starts: Input/output error (os error 5)");
        ended(&later, "waits", " of the same kit is ahead of it");
    }
    assert!(waited);
    ended(&later, "shipped", "");
}

/// Rejects a `hand-in` that takes a program which its group alone may run for a changed file.
#[test]
fn a_program_for_the_group_alone_is_handed_in_as_a_program() {
    let (fleet, _) = owed::five_pages();
    let tree = fleet.draft("a", "a");
    let tool = Path::new(&tree).join("tool");
    fs::write(&tool, "echo").unwrap();
    fs::set_permissions(&tool, Permissions::from_mode(0o654)).unwrap();
    let place = fleet.hand_page(&tree);
    fleet.gate();
    ended(&place, "shipped", "");
}

/// The head of the second channel does not name the kit, and the report of its host does not read. Rejects a gate that calls the
/// candidate shipped with the first channel alone.
#[test]
fn a_report_that_does_not_read_can_name_one_more_channel() {
    let (fleet, files) = two_channels();
    let other = fleet.host.dir.join("other");
    let mut head = body(&other.join("head.json"));
    head["kits"] = json!({});
    head["serial"] = 9.into();
    sign_at(&fleet.host, "other/head.json", &head);
    let report = other.join("hosts/h2.json");
    let whole = fs::read(&report).unwrap();
    fs::write(&report, "{").unwrap();
    let [inbox, key] = ["inbox", "key"].map(|name| fleet.host.path(name));
    let place = fleet.hand_in("tool", &fleet.tool("two"), "says", &["--stages", "h1 / *"]);
    fleet.host.ok(&["gate", &inbox, &files, &key]);
    ended(&place, "waits", "has this kit is not known: hosts/h2.json");
    fs::write(&report, &whole).unwrap();
    change(&report, |report| {
        report["faults"]["joins"] = json!([ago(1), "c2.json: EOF"]);
        report["kits"] = json!([]);
        report["campaigns"] = json!([]);
        report["directories"] = json!([]);
    });
    fleet.host.ok(&["gate", &inbox, &files, &key]);
    ended(&place, "waits", "a join at h2 does not read");
    fs::write(&report, whole).unwrap();
    fleet.host.ok(&["gate", &inbox, &files, &key]);
    ended(&place, "shipped", "");
    assert_eq!(outcome(&place)["releases"].as_object().unwrap().len(), 2);
}

/// The campaign takes one path off its list and puts another one on. Rejects a host whose next report still has the former list.
#[test]
fn a_list_of_open_files_with_the_same_length_is_reported_at_once() {
    let fleet = pages(&[&["a"], &[], &[], &[], &[]]);
    let list = fleet.host.dir.join("list");
    let file = fleet.host.path("a.json");
    change(Path::new(&file), |join| join["open"] = "list".into());
    let opens = |second: &str| {
        fs::write(&list, format!("PAGE.md\n{second}\n")).unwrap();
        assert!(fleet.on(1, &["join", &file]).status.success());
        fleet.pass(1);
        json_at(&fleet.host.dir.join("channel/hosts/h1.json"))["directories"][0]["opens"].clone()
    };
    let first = opens("one");
    assert!(first.is_object());
    assert_ne!(opens("two"), first);
}

/// A pass ended between a release and the head, and that release was withdrawn. Rejects a gate that ships the tree again.
#[test]
fn a_withdrawn_release_that_no_head_named_refuses_its_candidate() {
    for changed in [false, true] {
        let (fleet, _) = owed::five_pages();
        let place = fleet.hand_page(&fleet.draft("a", "a"));
        let kept = fleet.host.dir.join("kept");
        let copy = |from: &Path, to: &Path| {
            let done = Command::new("cp")
                .arg("-a")
                .arg(from)
                .arg(to)
                .status()
                .unwrap();
            assert!(done.success());
        };
        copy(&place, &kept);
        let dir = fleet.host.dir.clone();
        let files = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|file| file.path());
        let own = files.filter(|file| file.to_string_lossy().contains("/key.head"));
        let all = own.chain([dir.join("channel/head.json")]);
        let before: Vec<_> = all.map(|file| (fs::read(&file).unwrap(), file)).collect();
        fleet.gate();
        ended(&place, "shipped", "");
        for (bytes, file) in before {
            fs::write(file, bytes).unwrap();
        }
        fs::remove_dir_all(&place).unwrap();
        copy(&kept, &place);
        fleet.publish("withdraw", &["page", "2", "it held a secret"]);
        let [inbox, channel, key, next] =
            ["inbox", "channel.json", "key", "next"].map(|name| fleet.host.path(name));
        if changed {
            fleet.host.ok(&["key", &next]);
            fleet.host.ok(&["rotate", &channel, &key, &next]);
        }
        fleet
            .host
            .ok(&["gate", &inbox, &channel, if changed { &next } else { &key }]);
        ended(
            &place,
            "refused",
            "release 2 has this tree and was withdrawn at",
        );
        let why = outcome(&place)["why"].clone();
        assert!(!why.as_str().unwrap().contains("no head named"), "{why}");
        assert_eq!(
            (count(&fleet, "archives"), count(&fleet, "releases")),
            (1, 2)
        );
    }
}

/// A person shipped the tree already, so that release has no candidate's name. Rejects a gate that removes the tree while it cannot
/// write the outcome.
#[test]
fn a_candidate_keeps_its_tree_until_its_outcome_is_written() {
    let (fleet, _) = owed::five_pages();
    let tree = fleet.draft("a", "a");
    fleet.ship_draft(&tree, &["--stages", "h1 / *"]);
    let place = fleet.hand_page(&tree);
    directory(place.join("outcome.json")).unwrap();
    assert!(!fleet.gate_with(|_| {}, &[]).status.success());
    assert!(place.join("tree").exists());
    fs::remove_dir(place.join("outcome.json")).unwrap();
    fleet.gate();
    ended(&place, "shipped", "");
    // The outcome does not read for a moment. It is still the last word.
    let outcome = place.join("outcome.json");
    fs::set_permissions(&outcome, Permissions::from_mode(0o000)).unwrap();
    assert!(!fleet.gate_with(|_| {}, &[]).status.success());
    fs::set_permissions(&outcome, Permissions::from_mode(0o600)).unwrap();
    ended(&place, "shipped", "");
    assert_eq!(count(&fleet, "releases"), 2);
}

/// The tree was withdrawn in the second of two channels. Rejects a gate that ships it in the first one ahead of that word. Then the
/// second channel has lost its head. Rejects a gate that goes on without it.
#[test]
fn each_channel_is_asked_ahead_of_the_first_release() {
    let (fleet, files) = two_channels();
    let [other, inbox, key] = ["other.json", "inbox", "key"].map(|name| fleet.host.path(name));
    let rush = fleet.tool("rush");
    fleet.host.ok(&[
        "ship", &files, &key, "tool", "v1", &rush, "says", "--urgent", "a cure",
    ]);
    let place = fleet.hand_in("tool", &fleet.tool("one"), "says", &["--stages", "h1 / *"]);
    fleet
        .host
        .ok(&["withdraw", &other, &key, "tool", "1", "it held a secret"]);
    fleet.host.ok(&["gate", &inbox, &files, &key]);
    ended(
        &place,
        "refused",
        "release 1 has this tree and was withdrawn at",
    );
    let count = || {
        fs::read_dir(fleet.host.dir.join("channel/tool/releases"))
            .unwrap()
            .count()
    };
    assert_eq!(count(), 2);
    let place = fleet.hand_in("tool", &fleet.tool("two"), "says", &["--stages", "h1 / *"]);
    fs::remove_file(fleet.host.dir.join("other/head.json")).unwrap();
    change(&fleet.host.dir.join("other/hosts/h2.json"), |report| {
        for part in ["kits", "campaigns", "directories"] {
            report[part] = json!([]);
        }
    });
    fleet.host.ok(&["gate", &inbox, &files, &key]);
    ended(&place, "waits", "shows no head");
    fleet.host.ok(&["advance", &files, &key]);
    fleet.host.ok(&["gate", &inbox, &files, &key]);
    ended(&place, "shipped", "");
    assert_eq!(outcome(&place)["releases"].as_object().unwrap().len(), 2);
}

/// A pass ended with the release in the publisher's copy of the head and not in the channel, and the approval is taken back. Rejects
/// a gate that calls the candidate refused, since the next `advance` lays that head.
#[test]
fn a_release_in_the_publishers_head_counts_as_shipped() {
    let (fleet, _) = owed::five_pages();
    let day = "2026-12-25T00:00Z";
    let expected = fleet.host.path("expected");
    let gate = || fleet.gate_with(|_| {}, &["--expected", &expected]);
    let tree = fleet.draft("a", "a");
    let head = fleet.host.dir.join("channel/head.json");
    let before = fs::read(&head).unwrap();
    fleet.expect(&[["h1", "one", day, "page", &tree, &just_now()]]);
    gate();
    let places = fs::read_dir(fleet.host.dir.join("inbox"))
        .unwrap()
        .flatten();
    let place = places
        .map(|entry| entry.path())
        .find(|path| path.is_dir())
        .unwrap();
    ended(&place, "shipped", "");
    fs::write(&head, before).unwrap();
    fs::remove_file(place.join("outcome.json")).unwrap();
    fleet.expect(&[["h1", "one", day, "page", "-", "-"]]);
    gate();
    ended(&place, "shipped", "");
    assert_eq!(
        fleet.head()["kits"]["page"]["staged"]["release"]["generation"],
        2
    );
    assert_eq!(count(&fleet, "releases"), 2);
}

/// A line of one campaign stands twice, and its later word is behind the candidate that waits. Rejects a gate that keeps the time of
/// the first word alone.
#[test]
fn a_doubled_line_counts_by_its_later_word() {
    let (fleet, _) = owed::five_pages();
    let day = "2026-12-25T00:00Z";
    let expected = fleet.host.path("expected");
    let gate = || fleet.gate_with(|_| {}, &["--expected", &expected]);
    let [tree, second, third] = ["a", "b", "c"].map(|name| fleet.draft(name, name));
    let first = just_now();
    let own = just_now();
    let last = just_now();
    fleet.expect(&[
        ["h1", "one", day, "page", &tree, &own],
        ["h2", "two", day, "page", &second, &first],
        ["h2", "two", day, "page", &third, &last],
    ]);
    let out = gate();
    assert!(
        text(&out.stderr).contains("two has this kit twice at h2"),
        "{out:?}"
    );
    assert_eq!(count(&fleet, "releases"), 1);
}

/// The record of one kit of a campaign does not read. Rejects a gate that holds back another kit of that campaign, whose own files
/// are known.
#[test]
fn a_record_that_does_not_read_holds_its_own_kit_alone() {
    let (fleet, _) = owed::five_pages();
    change(&fleet.host.dir.join("channel/hosts/h2.json"), |report| {
        let line = "two: the record of its files does not read: EOF";
        report["lines"].as_array_mut().unwrap().push(line.into());
    });
    let place = fleet.hand_page(&fleet.draft("a", "a"));
    fleet.gate();
    ended(&place, "shipped", "");
}

/// Two trees of one kit are approved with one time, and the later release has long shipped. Rejects a gate that fails each pass for
/// such old lines.
#[test]
fn two_old_approvals_of_one_time_are_no_fault() {
    let (fleet, first) = owed::five_pages();
    let day = "2026-12-25T00:00Z";
    let old = just_now();
    let second = fleet.draft("second", "second");
    fleet.ship_draft(&second, &["--urgent", "a cure"]);
    fleet.expect(&[
        ["h1", "one", day, "page", &first, &old],
        ["h2", "two", day, "page", &second, &old],
    ]);
    let out = fleet.gate_with(|_| {}, &["--expected", &fleet.host.path("expected")]);
    assert!(out.status.success(), "{out:?}");
}

/// The tree goes to two channels, and a person withdraws it in the second one while the archive for the first goes up. Rejects a gate
/// that signs it in the first.
#[test]
fn a_withdrawal_in_the_second_channel_counts_during_the_upload_to_the_first() {
    let (fleet, files) = two_channels();
    let [other, inbox, key] = ["other.json", "inbox", "key"].map(|name| fleet.host.path(name));
    let rush = fleet.tool("rush");
    fleet.host.ok(&[
        "ship", &files, &key, "tool", "v1", &rush, "says", "--urgent", "a cure",
    ]);
    let place = fleet.hand_in("tool", &fleet.tool("one"), "says", &["--stages", "h1 / *"]);
    fleet.slowly(&["gate", &inbox, &files, &key], || {
        fleet
            .host
            .ok(&["withdraw", &other, &key, "tool", "1", "it held a secret"]);
    });
    ended(
        &place,
        "refused",
        "release 1 has this tree and was withdrawn at",
    );
    let releases = fs::read_dir(fleet.host.dir.join("channel/tool/releases")).unwrap();
    assert_eq!(releases.count(), 2);
}

/// The second channel is frozen while the archive for the first goes up. Rejects a gate that then ships in the first.
#[test]
fn a_freeze_in_the_second_channel_counts_during_the_upload_to_the_first() {
    let (fleet, files) = two_channels();
    let [other, inbox, key] = ["other.json", "inbox", "key"].map(|name| fleet.host.path(name));
    let place = fleet.hand_in("tool", &fleet.tool("two"), "says", &["--stages", "h1 / *"]);
    fleet.slowly(&["gate", &inbox, &files, &key], || {
        fleet.host.ok(&["freeze", &other, &key, "a bad week"]);
    });
    ended(&place, "waits", "frozen since");
    assert_eq!(
        fs::read_dir(fleet.host.dir.join("channel/tool/releases"))
            .unwrap()
            .count(),
        1
    );
}

/// An earlier release is on trial in the second channel, and a person stops it while the archive for the first goes up. Rejects a gate
/// that then ships in the first, and one that takes a missing word on the open files for a yes.
#[test]
fn a_stop_in_the_second_channel_counts_during_the_upload_to_the_first() {
    let (fleet, files) = two_channels();
    let [other, inbox, key] = ["other.json", "inbox", "key"].map(|name| fleet.host.path(name));
    let trial = fleet.tool("trial");
    fleet.host.ok(&[
        "ship", &other, &key, "tool", "v1", &trial, "says", "--stages", "h2",
    ]);
    let place = fleet.hand_in("tool", &fleet.tool("two"), "says", &["--stages", "h1 / *"]);
    fleet.slowly(&["gate", &inbox, &files, &key], || {
        fleet
            .host
            .ok(&["stop", &other, &key, "tool", "2", "it loses a word"]);
    });
    fleet.host.ok(&["gate", &inbox, &files, &key]);
    ended(&place, "refused", "release 2 was stopped at");
    let releases = fs::read_dir(fleet.host.dir.join("channel/tool/releases")).unwrap();
    assert_eq!(releases.count(), 1);

    let (fleet, _) = owed::five_pages();
    let report = fleet.host.dir.join("channel/hosts/h2.json");
    assert_eq!(json_at(&report)["directories"][0]["opens"], "all");
    change(&report, |report| {
        report["directories"][0]["opens"] = Value::Null
    });
    let place = fleet.hand_page(&fleet.draft("a", "a"));
    fleet.gate();
    ended(&place, "refused", "does not report which files two opened");
}

/// A report has thousands of long names. Rejects a host whose report is then longer than a publisher reads, and an `owed` that counts
/// the names which the report has left.
#[test]
fn a_report_with_thousands_of_names_stays_readable() {
    let fleet = pages(&[&["a"], &[], &[], &[], &[]]);
    fleet.ship_draft(&fleet.draft("first", "first"), &["--urgent", "the first"]);
    fleet.pass(1);
    let record = fleet.host.dir.join("store-1/lays/a.page.json");
    change(&record, |record| {
        let entry = record["files"]["PAGE.md"].clone();
        let left = &mut record["left_out"];
        *left = json!({});
        for n in 0..4000 {
            left[format!("notes/{n:0>80}")] = entry.clone();
        }
    });
    let state = fleet.host.dir.join("store-1/state.json");
    change(&state, |state| state["reported"][0] = ago(11).into());
    // The store holds the lay, so its record stays as it is.
    fleet.publish("freeze", &["a bad week"]);
    fleet.pass(1);
    let report = fleet.host.dir.join("channel/hosts/h1.json");
    assert!(report.metadata().unwrap().len() < 256 * 1024);
    let row = json_at(&report)["directories"][0].clone();
    assert_eq!(
        (
            row["left_out"].as_array().unwrap().len(),
            &row["cut"]["left_out"]
        ),
        (100, &json!(4000))
    );
    fleet.expect(&[["h1", "a", "2026-12-25T00:00Z", "page", "-", "-"]]);
    let (_, said) = fleet.owed_says(&[]);
    assert!(said.contains("lacks 4000 of its files"), "{said}");
}

/// The approval is taken back while the archive goes up. Rejects a gate that goes by the file as it was at the start of the pass.
#[test]
fn an_approval_that_is_taken_back_during_the_upload_counts() {
    let (fleet, _) = owed::five_pages();
    let day = "2026-12-25T00:00Z";
    let [inbox, channel, key, expected] =
        ["inbox", "channel.json", "key", "expected"].map(|name| fleet.host.path(name));
    let tree = fleet.draft("a", "a");
    fleet.expect(&[["h1", "one", day, "page", &tree, &just_now()]]);
    let words = ["gate", &inbox, &channel, &key, "--expected", &expected];
    fleet.slowly(&words, || {
        fleet.expect(&[["h1", "one", day, "page", "-", "-"]])
    });
    assert_eq!(count(&fleet, "releases"), 1);
    fleet.host.ok(&words);
    let places = fs::read_dir(&inbox).unwrap().flatten();
    let place = places
        .map(|entry| entry.path())
        .find(|path| path.is_dir())
        .unwrap();
    ended(&place, "refused", "does not approve this tree any more");
}

/// The outcome of a candidate that waits does not read for a moment. Rejects a gate that lets a later one of its kit go ahead.
#[test]
fn a_candidate_whose_outcome_does_not_read_keeps_its_place() {
    let (fleet, _) = owed::five_pages();
    fleet.publish("freeze", &["a bad week"]);
    let [first, second] = ["a", "b"].map(|name| fleet.hand_page(&fleet.draft(name, name)));
    fleet.gate();
    fleet.publish("lift", &[]);
    let outcome = first.join("outcome.json");
    fs::set_permissions(&outcome, Permissions::from_mode(0o000)).unwrap();
    assert!(!fleet.gate_with(|_| {}, &[]).status.success());
    assert_eq!(count(&fleet, "releases"), 1);
    fs::set_permissions(&outcome, Permissions::from_mode(0o600)).unwrap();
    fleet.gate();
    ended(&first, "shipped", "");
    ended(&second, "shipped", "");
}

/// A person ships the tree while the gate sends its own copy, whose archive differs by the mode of a directory. Rejects a gate that
/// leaves an archive in the channel which no release has.
#[test]
fn an_upload_that_another_release_overtook_leaves_no_archive() {
    let (fleet, _) = owed::five_pages();
    let tree = fleet.draft("a", "a");
    let place = fleet.hand_page(&tree);
    fs::set_permissions(&tree, Permissions::from_mode(0o711)).unwrap();
    let [inbox, channel, key] = ["inbox", "channel.json", "key"].map(|name| fleet.host.path(name));
    let out = fleet.slowly(&["gate", &inbox, &channel, &key], || {
        fleet.ship_draft(&tree, &["--stages", "h1 / *"]);
    });
    assert!(out.status.success(), "{out:?}");
    ended(&place, "shipped", "");
    assert_eq!(
        (count(&fleet, "archives"), count(&fleet, "releases")),
        (2, 2)
    );
}

/// The approval names a path, and the tree there changes, goes, or gives way to another behind a link while the archive goes up.
/// Rejects a gate that looks at the file of expected campaigns alone.
#[test]
fn an_approved_path_with_another_tree_after_the_upload_does_not_ship() {
    let day = "2026-12-25T00:00Z";
    for change in ["edit", "remove", "link"] {
        let (fleet, _) = owed::five_pages();
        let [inbox, channel, key, expected, named] =
            ["inbox", "channel.json", "key", "expected", "named"].map(|name| fleet.host.path(name));
        let (tree, other) = (fleet.draft("a", "a"), fleet.draft("b", "b"));
        std::os::unix::fs::symlink(&tree, &named).unwrap();
        fleet.expect(&[["h1", "one", day, "page", &named, &just_now()]]);
        let words = ["gate", &inbox, &channel, &key, "--expected", &expected];
        fleet.slowly(&words, || match change {
            "edit" => fs::write(Path::new(&tree).join("more"), "more").unwrap(),
            "remove" => fs::remove_file(&named).unwrap(),
            _ => {
                fs::remove_file(&named).unwrap();
                std::os::unix::fs::symlink(&other, &named).unwrap();
            }
        });
        assert_eq!(count(&fleet, "releases"), 1, "{change}");
    }
}

/// Lays an archive that no release has into the channel, as a pass of the gate that ended ahead of the signature leaves it.
fn left_behind(fleet: &Fleet, kit: &str, place: &Path) -> PathBuf {
    let sum = "ab".repeat(32);
    let archive = format!("channel/{kit}/archives/{sum}.tar.zst");
    let archive = fleet.host.dir.join(archive);
    fs::write(&archive, "an archive").unwrap();
    fs::write(place.join("sent"), sum).unwrap();
    archive
}

/// The gate was ended between the upload and the signature, and a person shipped the tree by hand then. Rejects a gate that calls the
/// candidate shipped and leaves its archive, which no `withdraw` finds.
#[test]
fn a_candidate_that_a_person_shipped_leaves_no_archive_of_its_own() {
    let (fleet, _) = owed::five_pages();
    let tree = fleet.draft("a", "a");
    let place = fleet.hand_page(&tree);
    let archive = left_behind(&fleet, "page", &place);
    // A write in a directory ends by a rename, and a kill ahead of that leaves this name. No process has the number.
    let name = archive.file_name().unwrap().to_str().unwrap();
    let cut = archive.with_file_name(format!(".{name}.new-4194999"));
    fs::write(&cut, "an archive").unwrap();
    fleet.ship_draft(&tree, &["--stages", "h1 / *"]);
    fleet.gate();
    ended(&place, "shipped", "");
    assert!(!archive.exists());
    assert!(!cut.exists());
    assert_eq!(count(&fleet, "archives"), 2);
}

/// The tree is withdrawn in the second channel, and the first does not delete for a while. Rejects a gate that is done with the
/// candidate while an archive of the tree is still there.
#[test]
fn an_archive_of_a_tree_that_another_channel_withdrew_goes_before_the_candidate_ends() {
    let (fleet, files) = two_channels();
    let [other, inbox, key] = ["other.json", "inbox", "key"].map(|name| fleet.host.path(name));
    let rush = fleet.tool("rush");
    fleet.host.ok(&[
        "ship", &files, &key, "tool", "v1", &rush, "says", "--urgent", "a cure",
    ]);
    let place = fleet.hand_in("tool", &fleet.tool("one"), "says", &["--stages", "h1 / *"]);
    let archive = left_behind(&fleet, "tool", &place);
    let secret = ["withdraw", &other, &key, "tool", "1", "it held a secret"];
    fleet.host.ok(&secret);
    let archives = archive.parent().unwrap();
    fs::set_permissions(archives, Permissions::from_mode(0o500)).unwrap();
    let gate = || {
        fleet
            .host
            .command()
            .args(["gate", &inbox, &files, &key])
            .output()
            .unwrap()
    };
    drop(gate());
    ended(&place, "waits", "its archive can still lie in");
    fs::set_permissions(archives, Permissions::from_mode(0o700)).unwrap();
    drop(gate());
    ended(
        &place,
        "refused",
        "release 1 has this tree and was withdrawn at",
    );
    assert!(!archive.exists());
}

/// An earlier line approves another tree of the kit, and that one changes during the upload. Rejects a gate that holds the later tree
/// back for it.
#[test]
fn a_tree_of_an_earlier_approval_holds_the_later_one_back_by_no_change() {
    let (fleet, _) = owed::five_pages();
    let day = "2026-12-25T00:00Z";
    let [inbox, channel, key, expected] =
        ["inbox", "channel.json", "key", "expected"].map(|name| fleet.host.path(name));
    let (first, second) = (fleet.draft("a", "a"), fleet.draft("b", "b"));
    fleet.expect(&[
        ["h1", "one", day, "page", &first, "2026-12-26T00:00Z"],
        ["h2", "two", day, "page", &second, &just_now()],
    ]);
    let words = ["gate", &inbox, &channel, &key, "--expected", &expected];
    fleet.slowly(&words, || {
        fs::write(Path::new(&first).join("more"), "more").unwrap()
    });
    assert_eq!(count(&fleet, "releases"), 2);
}

/// `page` runs at h1 to h3, h2 has a list of open files, and `tool` runs at h1. Rejects a gate where a report that does not read holds
/// back a candidate of another kit, and one that ships a tree by a list which can have changed since.
#[test]
fn a_report_that_does_not_read_holds_back_the_kits_with_a_list_there() {
    let fleet = pages(&[&["one"], &["two"], &["three"]]);
    let file = fleet.host.path("two.json");
    fs::write(fleet.host.dir.join("list"), "PAGE.md\n").unwrap();
    change(Path::new(&file), |join| join["open"] = "list".into());
    assert!(fleet.on(2, &["join", &file]).status.success());
    fleet.add(1, "channel.json");
    fleet.ship_page("one", &["--urgent", "the first one"]);
    fleet.ship(1, "*");
    let report = |n: u32| fleet.host.dir.join(format!("channel/hosts/h{n}.json"));
    let pass = || (1..=3).for_each(|n| drop(fleet.pass(n)));
    pass();
    // The first pass keeps the whole reports.
    let first = fleet.hand_page(&fleet.draft("a", "a"));
    fleet.gate();
    ended(&first, "shipped", "");
    let whole = [2, 3].map(|n| fs::read(report(n)).unwrap());
    // `three` has no list.
    fs::write(report(3), "{").unwrap();
    let place = fleet.hand_page(&fleet.draft("b", "b"));
    let said = fleet.gate();
    ended(&place, "shipped", "");
    assert!(
        said.contains("h3: its report does not read: hosts/h3.json"),
        "{said}"
    );
    fs::write(report(3), &whole[1]).unwrap();
    fs::write(report(2), "{").unwrap();
    let page = fleet.hand_page(&fleet.draft("c", "c"));
    let tool = fleet.hand_in("tool", &fleet.tool("two"), "says", &[]);
    fleet.gate();
    ended(
        &page,
        "waits",
        "what two opened at h2 stands in the report of 20",
    );
    ended(&tool, "shipped", "");
    fs::write(report(2), &whole[0]).unwrap();
    fleet.gate();
    ended(&page, "shipped", "");
    // The record of a join does not read at h2, and the report has the row of `two` with its present list, which is shorter than the kept
    // one. The present one counts.
    let fault = |rows: Option<Value>| {
        fs::write(report(2), &whole[0]).unwrap();
        change(&report(2), |report| {
            report["faults"]["joins"] = json!([ago(1), "other.json: EOF"]);
            if let Some(rows) = &rows {
                report["directories"] = rows.clone();
            }
        });
    };
    let kept = fleet.host.dir.join("channel.json.reports/h2.json");
    change(&kept, |last| last["directories"][0]["opens"] = "all".into());
    fault(None);
    let more = fleet.draft("d", "d");
    fs::write(Path::new(&more).join("MORE.md"), "more").unwrap();
    let place = fleet.hand_page(&more);
    fleet.gate();
    ended(&place, "refused", "two at h2 has not opened MORE.md");
    let place = fleet.hand_page(&fleet.draft("e", "e"));
    fleet.gate();
    ended(&place, "shipped", "");
    // Without a row there the kept one says whether the campaign has a list.
    fault(Some(json!([])));
    let place = fleet.hand_page(&fleet.draft("f", "f"));
    fleet.gate();
    ended(&place, "shipped", "");
    fs::write(report(2), &whole[0]).unwrap();
    change(&kept, |last| last["at"] = ago(62).into());
    fleet.gate();
    fault(None);
    let place = fleet.hand_page(&fleet.draft("h", "h"));
    fleet.gate();
    ended(&place, "shipped", "");
    fault(Some(json!([])));
    let place = fleet.hand_page(&fleet.draft("g", "g"));
    fleet.gate();
    ended(
        &place,
        "waits",
        "the record of a join at h2 does not read: other.json",
    );
    // Nothing kept: the host can have every kit, and any list.
    fs::write(report(2), &whole[0]).unwrap();
    fleet.gate();
    fs::remove_dir_all(kept.parent().unwrap()).unwrap();
    fs::write(report(2), "{").unwrap();
    let tool = fleet.hand_in(
        "tool",
        &fleet.tool("three"),
        "says",
        &["--stages", "h1 / *"],
    );
    for _ in 0..2 {
        fleet.gate();
        ended(&tool, "waits", "opened is not known: hosts/h2.json");
    }
    fs::write(report(2), &whole[0]).unwrap();
    fleet.gate();
    ended(&tool, "shipped", "");
}

/// The head of the second channel does not name the kit, and the report of its host does not read. Rejects a gate that leaves that channel
/// out where the last whole report has the kit there, and one that waits where it has not.
#[test]
fn the_last_whole_report_says_whether_another_channel_has_the_kit() {
    for has in [true, false] {
        let (fleet, files) = two_channels();
        let [inbox, key] = ["inbox", "key"].map(|name| fleet.host.path(name));
        let gate = || fleet.host.ok(&["gate", &inbox, &files, &key]);
        gate();
        let other = fleet.host.dir.join("other");
        let mut head = body(&other.join("head.json"));
        head["kits"] = json!({});
        head["serial"] = 9.into();
        sign_at(&fleet.host, "other/head.json", &head);
        if !has {
            change(&fleet.host.dir.join("other.json.reports/h2.json"), |last| {
                last["kits"] = json!([]);
                last["campaigns"] = json!([]);
            });
        }
        fs::write(other.join("hosts/h2.json"), "{").unwrap();
        let place = fleet.hand_in("tool", &fleet.tool("two"), "says", &["--stages", "h1 / *"]);
        gate();
        ended(&place, "shipped", "");
        let all = outcome(&place)["releases"].as_object().unwrap().len();
        assert_eq!(all, 1 + usize::from(has));
    }
}

/// Rejects a gate that ships a tree which the check refuses, one that asks only after the upload, and one that asks only before it.
#[test]
fn the_publishers_own_check_says_what_ships() {
    let (fleet, _) = owed::five_pages();
    let check = fleet.checker(
        "grep -q '\"kit\": \"page\"' \"$1/candidate.json\" || exit 3\n\
         [ \"$(ls \"${1%/*}\" | wc -l)\" = 1 ] || exit 4\n\
         [ ! -e \"$1/tree/SECRET\" ] || { echo SECRET may not ship; exit 1; }",
    );
    let tree = fleet.draft("a", "a");
    fs::write(Path::new(&tree).join("SECRET"), "secret").unwrap();
    let bad = fleet.hand_page(&tree);
    let good = fleet.hand_page(&fleet.draft("b", "b"));
    let out = fleet.gate_by(&check, &[]);
    assert!(out.status.success(), "{out:?}");
    ended(&bad, "refused", "may-ship refuses it: SECRET may not ship");
    ended(&good, "shipped", "");
    assert_eq!(fleet.asked(), [1, 1, 2]);
    assert_eq!(count(&fleet, "releases"), 2);
}

/// Rejects a gate that ships after a failed check, one that refuses the candidate for it, and one that stays silent about a wait of
/// an hour because the check prints the words of a freeze.
#[test]
fn a_check_that_gives_no_answer_makes_the_candidate_wait() {
    let (fleet, _) = owed::five_pages();
    let place = fleet.hand_page(&fleet.draft("a", "a"));
    let gate = |text: &str| fleet.gate_by(&fleet.checker(text), &[]);
    let frozen = "echo it is frozen since today; exit 2";
    for (text, why) in [
        ("kill -9 $$", "may-ship ended with signal: 9"),
        (
            frozen,
            "ended with exit status: 2: it is frozen since today",
        ),
    ] {
        let out = gate(text);
        assert!(out.status.success(), "{out:?}");
        ended(&place, "waits", why);
        assert_eq!(count(&fleet, "releases"), 1);
    }
    change(&place.join("outcome.json"), |outcome| {
        outcome["since"] = ago(61).into()
    });
    let out = gate(frozen);
    assert!(!out.status.success(), "{out:?}");
    assert!(text(&out.stderr).contains("has waited since"), "{out:?}");
    gate("exit 0");
    ended(&place, "shipped", "");
}

/// The first `tar` outlives `gate` and writes `late` to the saved archive path after the second `tar` creates its archive or the loop
/// reaches 300000 iterations.
/// Nobody reads its standard error by then, so a message there would end it ahead of `written`.
#[test]
fn a_killed_pass_and_its_last_command_leave_nothing_to_the_next_one() {
    let (fleet, _) = owed::five_pages();
    let place = fleet.hand_page(&fleet.draft("a", "a"));
    let [first, second, written, mode, inbox] =
        ["tar-1", "tar-2", "written", "mode", "inbox"].map(|name| fleet.host.path(name));
    let tar = format!(
        "PATH=${{PATH#*:}}\n\
         [ \"$1\" = --zstd ] || exec tar \"$@\"\n\
         for archive in \"$@\"; do case $archive in */.pass/*.sent) break ;; esac; done\n\
         if [ -e {first} ]; then\n\
         tar \"$@\" || exit; : > {second}\n\
         n=0; until [ -e {written} ] || [ $n = 100 ]; do sleep 0.1; n=$((n + 1)); done; exit 0; fi\n\
         : > {first}; stat -c %a {inbox}/.pass > {mode}; kill -9 $PPID; n=0\n\
         until [ -e {second} ] || [ $n = 300000 ]; do n=$((n + 1)); echo > \"${{archive%/*}}/late-$n\"; done 2>/dev/null\n\
         {{ echo late > \"$archive\"; }} 2>/dev/null; : > {written}"
    );
    script(&fleet.host.dir.join("slow-bin/tar"), &tar);
    let path = std::env::var("PATH").unwrap();
    let path = format!("{}:{path}", fleet.host.path("slow-bin"));
    let set = |command: &mut Command| {
        command.env("PATH", &path);
    };
    assert_eq!(fleet.gate_with(set, &[]).status.signal(), Some(9));
    assert_eq!(fs::read_to_string(mode).unwrap().trim(), "700");
    assert!(Path::new(&inbox).join(".pass").exists());
    let out = fleet.gate_with(set, &[]);
    assert!(out.status.success(), "{out:?}");
    assert!(Path::new(&written).exists());
    ended(&place, "shipped", "");
    let names = |dir: &str| {
        let all = fs::read_dir(dir).unwrap();
        let names = all.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<_> = names.collect();
        names.sort();
        names
    };
    let own = place.file_name().unwrap().to_str().unwrap();
    assert_eq!(names(&inbox), [".lock", own]);
    let shared = names(fleet.host.dir.to_str().unwrap());
    assert!(!shared.iter().any(|name| name.starts_with("kit-store-")));
    fleet.pass(1);
    assert_eq!(fleet.page("one"), "a");
}

#[test]
fn a_link_in_the_place_of_the_pass_is_not_followed() {
    let (fleet, _) = owed::five_pages();
    let place = fleet.hand_page(&fleet.draft("a", "a"));
    let away = fleet.host.dir.join("away");
    fs::create_dir(&away).unwrap();
    fs::write(away.join("mine"), "mine").unwrap();
    fs::set_permissions(&away, Permissions::from_mode(0o755)).unwrap();
    let link = fleet.host.dir.join("inbox/.pass");
    std::os::unix::fs::symlink(&away, &link).unwrap();
    fleet.gate();
    ended(&place, "shipped", "");
    assert!(link.symlink_metadata().is_err());
    let names = fs::read_dir(&away).unwrap();
    let names: Vec<_> = names.map(|entry| entry.unwrap().file_name()).collect();
    assert_eq!(names, ["mine"]);
    let mode = away.metadata().unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o755);
    std::os::unix::fs::symlink(&away, &link).unwrap();
    let inbox = link.parent().unwrap();
    fs::set_permissions(inbox, Permissions::from_mode(0o500)).unwrap();
    let out = fleet.gate_with(|_| {}, &[]);
    fs::set_permissions(inbox, Permissions::from_mode(0o700)).unwrap();
    assert!(!out.status.success(), "{out:?}");
    assert_eq!(fs::read_dir(&away).unwrap().count(), 1);
}

/// `gate` requires `--check` with `--within`.
#[test]
fn a_time_without_a_check_is_an_error() {
    let fleet = Fleet { host: Host::bare() };
    let out = fleet.gate_with(|_| {}, &["--within", "5"]);
    assert!(!out.status.success(), "{out:?}");
    let said = text(&out.stderr);
    assert!(said.contains("--within is the time of a --check"), "{said}");
}

/// `page` has a release, and the first one of `tool` is at hand.
fn two_kits() -> (Fleet, [PathBuf; 2]) {
    let (fleet, _) = owed::five_pages();
    fleet.add(1, "channel.json");
    fleet.pass(1);
    let page = fleet.hand_page(&fleet.draft("a", "a"));
    let tool = fleet.tool("b");
    script(&Path::new(&tool).join(".kit/checks/says"), "exit 0");
    let tool = fleet.hand_in("tool", &tool, "says", &[]);
    (fleet, [page, tool])
}

/// Rejects a gate that ships when its check is missing, and one whose pass succeeds then.
#[test]
fn a_check_that_is_missing_ships_nothing_and_fails_the_pass() {
    let (fleet, places) = two_kits();
    let out = fleet.gate_by(&fleet.host.path("absent"), &[]);
    assert!(!out.status.success(), "{out:?}");
    let said = text(&out.stderr);
    assert_eq!(said.matches("absent: No such file").count(), 1, "{said}");
    for place in &places {
        ended(place, "waits", "absent: No such file");
    }
    assert_eq!(count(&fleet, "releases"), 1);
}

/// The check of `page` hangs with a child process. Rejects a gate that waits past the limit, one that gives the first of two calls
/// all of the time, one that keeps `tool` back, and one that leaves the child.
#[test]
fn a_check_that_hangs_is_stopped_with_its_child_and_the_next_kit_ships() {
    let (fleet, [page, tool]) = two_kits();
    let child = fleet.host.dir.join("child");
    let hangs = format!(
        "grep -q '\"kit\": \"tool\"' \"$1/candidate.json\" && exit 0\nsleep 60 & echo $! > {}; echo asking; wait",
        child.display()
    );
    let start = Instant::now();
    let out = fleet.gate_by(&fleet.checker(&hangs), &["--within", "6"]);
    assert!(start.elapsed() < Duration::from_secs(40), "{out:?}");
    ended(&page, "waits", "may-ship has no end within 3 s: asking");
    ended(&tool, "shipped", "");
    let pid = fs::read_to_string(child).unwrap();
    let stat = Path::new("/proc").join(pid.trim()).join("stat");
    while fs::read_to_string(&stat).is_ok_and(|stat| !stat.contains(") Z ")) {
        assert!(
            start.elapsed() < Duration::from_secs(40),
            "the child runs on"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The checker kills the gate to simulate a pass interrupted during a check. The gate must give `tool` a turn in a later pass, and
/// it must ship the two candidates of `page` in the order of their `hand-in`.
#[test]
fn a_check_that_hangs_until_the_pass_is_killed_starves_no_other_kit() {
    let (fleet, [page, tool]) = two_kits();
    let second = fleet.hand_page(&fleet.draft("c", "c"));
    let gate = |page: &str, tool: &str| {
        let of = "grep -q '\"kit\": \"page\"' \"$1/candidate.json\"";
        let check = fleet.checker(&format!("if {of}; then {page}; else {tool}; fi"));
        fleet.gate_by(&check, &[]).status.success()
    };
    let (waits, killed) = ("exit 2", "kill -9 $PPID");
    assert!(gate(waits, waits));
    assert!(!gate(waits, killed));
    assert!(!gate(killed, "exit 0"));
    ended(&tool, "shipped", "");
    ended(&page, "waits", "");
    assert!(gate("exit 0", "exit 0"));
    let source = fleet.host.path("channel");
    let number = |place: &Path| outcome(place)["releases"][&source].clone();
    assert_eq!([number(&page), number(&second)], [2, 3]);
}

/// Rejects a gate that starts the check for a candidate that is held or refused already, and one that fails a pass without any
/// candidate because the check is missing.
#[test]
fn a_pass_with_nothing_to_ship_starts_no_check() {
    let (fleet, _) = owed::five_pages();
    let check = fleet.checker("exit 0");
    let gate = |check: &str| {
        let out = fleet.gate_by(check, &[]);
        assert!(out.status.success(), "{out:?}");
    };
    gate(&check);
    let [first, second] = ["a", "b"].map(|name| fleet.hand_page(&fleet.draft(name, name)));
    fleet.publish("freeze", &["a bad week"]);
    gate(&check);
    ended(&first, "waits", "it is frozen");
    ended(&second, "waits", "is ahead of it");
    fleet.publish("lift", &[]);
    for place in [&first, &second] {
        fs::write(place.join("tree/PAGE.md"), "another").unwrap();
    }
    gate(&check);
    ended(&second, "refused", "its tree has the digest");
    gate(&fleet.host.path("absent"));
    assert!(fleet.asked().is_empty());
}

/// Rejects a check that starts in a directory with files, one that finds a file of its earlier call, and one that gets the path of
/// the key. The words of this call are relative paths.
#[test]
fn the_check_starts_in_an_empty_directory_and_gets_no_path_of_the_key() {
    let (fleet, _) = owed::five_pages();
    let seen = fleet.host.path("seen");
    fleet.checker(&format!(
        "[ $# = 1 ] && [ -z \"$(ls -A)\" ] && [ \"$PWD\" = \"$TMPDIR\" ] || exit 3\n: > left\n{{ echo \"$1\"; env; }} >> {seen}"
    ));
    let place = fleet.hand_page(&fleet.draft("a", "a"));
    let key = fleet.host.path("key");
    let set = |command: &mut Command| {
        let command = command.env("PUBLISHER_KEY", &key).env("TMPDIR", ".");
        command.current_dir(&fleet.host.dir);
    };
    let out = fleet.gate_with(set, &["--check", "may-ship"]);
    assert!(out.status.success(), "{out:?}");
    ended(&place, "shipped", "");
    let seen = fs::read_to_string(seen).unwrap();
    let name = place.file_name().unwrap().to_str().unwrap();
    assert!(seen.contains(name) && !seen.contains(&key), "{seen}");
}

/// If the inbox tree changes during the upload, the shipped archive must still unpack to a tree with the candidate's digest, with
/// `--check` and without it.
#[test]
fn a_change_in_the_inbox_during_the_upload_does_not_ship() {
    for checked in [false, true] {
        let (fleet, _) = owed::five_pages();
        let check = fleet.checker("exit 0");
        let place = fleet.hand_page(&fleet.draft("a", "a"));
        let [inbox, channel, key, other, unpacked] =
            ["inbox", "channel.json", "key", "other", "unpacked"].map(|n| fleet.host.path(n));
        let words = ["gate", &inbox, &channel, &key, "--check", &check];
        fleet.slowly(&words[..if checked { 6 } else { 4 }], || {
            fs::write(place.join("tree/PAGE.md"), "another").unwrap()
        });
        ended(&place, "shipped", "");
        let dir = fleet.host.dir.join("channel/page");
        let release = body(&dir.join("releases/2.json"));
        let sum = release["archive"].as_str().unwrap();
        let archive = dir.join(format!("archives/{sum}.tar.zst"));
        fs::create_dir(&unpacked).unwrap();
        let mut tar = Command::new("tar");
        tar.args(["--zstd", "-C", &unpacked, "-xf"]).arg(archive);
        assert!(tar.status().unwrap().success());
        // `hand-in` writes the digest of the unpacked tree.
        let words = ["hand-in", &other, "page", "v1", &unpacked, "reads"];
        let digest = |place: &Path| json_at(&place.join("candidate.json"))["digest"].clone();
        let held = digest(Path::new(fleet.host.ok(&words).trim()));
        assert_eq!(held, digest(&place), "{checked}");
    }
}

/// The first call of the check writes in the tree. Rejects a gate that ships the tree with that change.
#[test]
fn a_tree_that_its_check_changed_does_not_ship() {
    let (fleet, _) = owed::five_pages();
    let check = fleet.checker("[ $n -gt 1 ] || echo more > \"$1/tree/more\"");
    let place = fleet.hand_page(&fleet.draft("a", "a"));
    fleet.gate_by(&check, &[]);
    ended(&place, "waits", "its tree changed while it was checked");
    assert_eq!(
        (count(&fleet, "archives"), count(&fleet, "releases")),
        (1, 1)
    );
    fleet.gate_by(&check, &[]);
    ended(&place, "shipped", "");
}

/// `gate` leaves both channels unchanged even though the check that modifies the tree exits with status 0.
#[test]
fn a_tree_that_its_check_changed_later_ships_in_no_channel() {
    let (fleet, files) = two_channels();
    let check = fleet.checker("[ $n != 2 ] || echo more > \"$1/tree/more\"");
    let [inbox, key] = ["inbox", "key"].map(|name| fleet.host.path(name));
    let place = fleet.hand_in("tool", &fleet.tool("two"), "says", &["--stages", "h1 / *"]);
    let gate = || {
        fleet
            .host
            .ok(&["gate", &inbox, &files, &key, "--check", &check])
    };
    let counts = || {
        ["channel", "other"].map(|channel| {
            let kit = fleet.host.dir.join(channel).join("tool");
            ["releases", "archives"].map(|dir| fs::read_dir(kit.join(dir)).unwrap().count())
        })
    };
    gate();
    ended(&place, "waits", "its tree changed while it was checked");
    assert_eq!(counts(), [[1, 1]; 2]);
    gate();
    ended(&place, "shipped", "");
    assert_eq!(counts(), [[2, 2]; 2]);
}

fn tool_in_a_bucket(call: &str) -> (Fleet, PathBuf, PathBuf) {
    let (fleet, root) = limits::bucket(1000);
    let report = json!({"host": "h1", "at": ago(1), "lines": [], "key": "none", "frozen": null,
        "campaigns": [{"subscription": {"campaign": "one", "kit": "tool"}}]});
    fs::write(root.join("made/channel/hosts/h1.json"), report.to_string()).unwrap();
    let [channel, key] = ["channel.json", "key"].map(|name| fleet.host.path(name));
    assert!(fleet.cloud(&["sign", &channel, &key]).status.success());
    let tree = fleet.tool("a");
    script(&Path::new(&tree).join(".kit/checks/says"), "exit 0");
    let place = fleet.hand_in("tool", &tree, "says", &[]);
    let bin = fleet.host.dir.join("bin");
    fs::rename(bin.join("aws"), bin.join("real")).unwrap();
    let real = "real() { \"${0%/*}/real\" \"$@\"; }";
    script(&bin.join("aws"), &format!("{real}\n{call}"));
    (fleet, root, place)
}

/// The `aws` call matching `releases/1.json` triggers the change to the inbox tree between the digest and the copy.
#[test]
fn a_change_between_the_digest_and_the_copy_does_not_ship() {
    let (fleet, root, place) = tool_in_a_bucket(
        "case \"$*\" in *releases/1.json*) echo more > \"$(ls -d \"$MADE_S3\"/../inbox/tool-*)/tree/more\" ;; esac\n\
         real \"$@\"",
    );
    let [inbox, channel, key] = ["inbox", "channel.json", "key"].map(|name| fleet.host.path(name));
    fleet.cloud(&["gate", &inbox, &channel, &key]);
    ended(&place, "waits", "its tree changed while it was checked");
    assert!(!root.join("made/channel/tool/archives").exists());
}

/// The publisher forbids the tree while its archive goes up. Rejects a gate that signs it, and one that makes it wait.
#[test]
fn a_word_of_the_publisher_during_the_upload_counts() {
    let (fleet, _) = owed::five_pages();
    let rule = fleet.host.dir.join("rule");
    let check = fleet.checker(&format!(
        "[ ! -e {} ] || {{ echo it may not ship; exit 1; }}",
        rule.display()
    ));
    let place = fleet.hand_page(&fleet.draft("a", "a"));
    let [inbox, channel, key] = ["inbox", "channel.json", "key"].map(|name| fleet.host.path(name));
    fleet.slowly(&["gate", &inbox, &channel, &key, "--check", &check], || {
        fs::write(&rule, "").unwrap()
    });
    ended(&place, "refused", "it may not ship");
    assert_eq!(
        (count(&fleet, "archives"), count(&fleet, "releases")),
        (1, 1)
    );
}

/// The check refuses the tree after its upload, and the channel denies the delete once. Rejects a gate that ends the candidate while
/// its archive is still in the channel.
#[test]
fn the_archive_of_a_tree_that_the_check_refused_leaves_the_channel() {
    let (fleet, _) = owed::five_pages();
    let archives = fleet.host.dir.join("channel/page/archives");
    let check = fleet.checker(&format!(
        "[ $n -gt 1 ] || exit 0\n[ $n -gt 2 ] || chmod 500 {}\necho it may not ship; exit 1",
        archives.display()
    ));
    let place = fleet.hand_page(&fleet.draft("a", "a"));
    fleet.gate_by(&check, &[]);
    fs::set_permissions(&archives, Permissions::from_mode(0o700)).unwrap();
    ended(&place, "waits", "its archive can still lie in");
    assert_eq!(count(&fleet, "archives"), 2);
    fleet.gate_by(&check, &[]);
    ended(&place, "refused", "it may not ship");
    assert_eq!(count(&fleet, "archives"), 1);
}

/// If `gate` dies after writing a release but before updating the head, subsequent frozen passes retain their baseline AWS call
/// count. The refusal identifies the archived release; `withdraw` removes its archive.
#[test]
fn a_refusal_names_the_release_that_a_killed_pass_left() {
    let (fleet, root, place) = tool_in_a_bucket(
        "echo \"$*\" >> \"$MADE_S3/calls\"\nreal \"$@\"; end=$?\n\
         case \"$*\" in *put-object*releases/*)\n\
         [ ! -e \"$MADE_S3/kill\" ] || { rm \"$MADE_S3/kill\"; kill -9 $PPID; } ;; esac\nexit $end",
    );
    let [inbox, channel, key] = ["inbox", "channel.json", "key"].map(|name| fleet.host.path(name));
    let publish = |words: &[&str]| {
        let out = fleet.cloud(&[&[words[0], &channel, &key], &words[1..]].concat());
        assert!(out.status.success(), "{out:?}");
    };
    let check = fleet.checker("[ $n -gt 2 ] || exit 0\necho it may not ship; exit 1");
    let gate = || fleet.cloud(&["gate", &inbox, &channel, &key, "--check", &check]);
    let calls = || {
        fs::write(root.join("calls"), "").unwrap();
        gate();
        ended(&place, "waits", "it is frozen");
        let calls = fs::read_to_string(root.join("calls")).unwrap();
        calls.lines().count()
    };
    publish(&["freeze", "a bad week"]);
    calls();
    let before = calls();
    publish(&["lift"]);
    fs::write(root.join("kill"), "").unwrap();
    assert_eq!(gate().status.signal(), Some(9));
    publish(&["freeze", "a bad week"]);
    calls();
    assert_eq!(calls(), before);
    publish(&["lift"]);
    let archives = || {
        let dir = root.join("made/channel/tool/archives");
        fs::read_dir(dir).unwrap().count()
    };
    gate();
    ended(&place, "refused", "it may not ship");
    let left = "It is release 1 in s3://made/channel, and no head has named that";
    ended(&place, "refused", left);
    assert_eq!(archives(), 1);
    publish(&["withdraw", "tool", "1", "it may not ship"]);
    assert_eq!(archives(), 0);
}

/// Withdrawal advice applies only to an archived release that names the candidate.
#[test]
fn a_release_that_is_not_of_the_candidate_gets_no_advice() {
    let (fleet, first) = owed::five_pages();
    fleet.ship_draft(&fleet.draft("later", "later"), &["--urgent", "a cure"]);
    let before = heads(&fleet);
    let tree = fleet.draft("a", "a");
    fleet.ship_draft(&tree, &["--stages", "h1 / *"]);
    for (bytes, file) in before {
        fs::write(file, bytes).unwrap();
    }
    for tree in [&first, &tree] {
        let place = fleet.hand_page(tree);
        let _ = fs::remove_file(fleet.host.dir.join("asked"));
        let check = fleet.checker("[ $n != 1 ] || exit 0\n[ $n != 2 ] || exit 2\nexit 1");
        fleet.gate_by(&check, &[]);
        ended(&place, "waits", "ended with exit status: 2");
        assert!(!place.join("sent").exists());
        fleet.gate_by(&check, &[]);
        ended(&place, "refused", "may-ship refuses it");
        let why = outcome(&place)["why"].clone();
        assert!(!why.as_str().unwrap().contains("no head named"), "{why}");
    }
}

/// Each call of the check takes five seconds. Rejects an `advance` or a `freeze` that waits for one, and a release after the freeze.
#[test]
fn a_freeze_and_an_advance_do_not_wait_for_a_check() {
    let (fleet, _) = owed::five_pages();
    let busy = fleet.host.path("busy");
    let check = fleet.checker(&format!(": > {busy}-$n; sleep 5"));
    let place = fleet.hand_page(&fleet.draft("a", "a"));
    let during = |n: u32, over: &dyn Fn() -> bool, act: &dyn Fn()| {
        let runs = format!("{busy}-{n}");
        awaits(|| Path::new(&runs).exists(), over);
        let start = Instant::now();
        act();
        assert!(start.elapsed() < Duration::from_secs(4), "{n}");
    };
    std::thread::scope(|scope| {
        let gate = scope.spawn(|| fleet.gate_by(&check, &[]));
        let over = || gate.is_finished();
        during(1, &over, &|| drop(fleet.advance()));
        during(2, &over, &|| {
            fleet.advance();
            fleet.publish("freeze", &["a bad week"]);
        });
        assert!(!gate.is_finished());
        assert!(gate.join().unwrap().status.success());
    });
    ended(&place, "waits", "frozen since");
    assert_eq!(count(&fleet, "releases"), 1);
}

/// The restored heads simulate a `gate` pass interrupted after writing release 2.
#[test]
fn an_approved_tree_that_a_killed_pass_left_ships_by_a_call() {
    let (fleet, _) = owed::five_pages();
    let [rule, expected] = ["rule", "expected"].map(|name| fleet.host.path(name));
    let check = fleet.checker(&format!(
        "[ ! -e {rule} ] || {{ echo it may not ship; exit 1; }}"
    ));
    let (tree, day) = (fleet.draft("a", "a"), "2026-12-25T00:00Z");
    fleet.expect(&[["h1", "one", day, "page", &tree, &just_now()]]);
    let gate = || fleet.gate_by(&check, &["--expected", &expected]);
    let before = heads(&fleet);
    gate();
    let places = fs::read_dir(fleet.host.dir.join("inbox")).unwrap();
    let mut places = places.map(|entry| entry.unwrap().path());
    let place = places.find(|path| path.is_dir()).unwrap();
    ended(&place, "shipped", "");
    for (bytes, file) in before {
        fs::write(file, bytes).unwrap();
    }
    fs::remove_file(place.join("outcome.json")).unwrap();
    let mut copy = Command::new("cp");
    let copied = copy.args(["-a", &tree]).arg(place.join("tree")).status();
    assert!(copied.unwrap().success());
    fs::write(&rule, "").unwrap();
    gate();
    ended(&place, "refused", "It is release 2 in /");
    fs::remove_file(rule).unwrap();
    let second = fleet.hand_page(&tree);
    gate();
    ended(&second, "shipped", "");
    assert_eq!(count(&fleet, "releases"), 3);
    let out = gate();
    assert!(out.status.success(), "{out:?}");
}

#[test]
fn a_refusal_stands_where_the_channel_does_not_answer() {
    let (fleet, _) = owed::five_pages();
    let [channel, away] = ["channel", "away"].map(|name| fleet.host.path(name));
    let check = fleet.checker(&format!(
        "mv {channel} {away}; echo it may not ship; exit 1"
    ));
    let place = fleet.hand_page(&fleet.draft("a", "a"));
    fleet.gate_by(&check, &[]);
    ended(
        &place,
        "refused",
        "it may not ship. It is not known whether",
    );
}

/// Rejects a gate that ships an approved tree without the check, one whose next pass succeeds although that tree was refused, and
/// one that asks about it again within an hour or never again.
#[test]
fn an_approved_tree_goes_through_the_check() {
    let (fleet, _) = owed::five_pages();
    let [rule, expected] = ["rule", "expected"].map(|name| fleet.host.path(name));
    fs::write(&rule, "").unwrap();
    let check = fleet.checker(&format!(
        "[ ! -e {rule} ] || {{ echo it may not ship; exit 1; }}"
    ));
    let (tree, day) = (fleet.draft("a", "a"), "2026-12-25T00:00Z");
    fleet.expect(&[["h1", "one", day, "page", &tree, &just_now()]]);
    let gate = || fleet.gate_by(&check, &["--expected", &expected]);
    gate();
    let places = fs::read_dir(fleet.host.dir.join("inbox")).unwrap();
    let mut places = places.map(|entry| entry.unwrap().path());
    let place = places.find(|path| path.is_dir()).unwrap();
    ended(&place, "refused", "it may not ship");
    let out = gate();
    assert!(!out.status.success(), "{out:?}");
    let said = text(&out.stderr);
    assert!(said.contains("the approved tree was refused at"), "{said}");
    assert_eq!(fleet.asked(), [1]);
    fs::remove_file(rule).unwrap();
    change(&place.join("outcome.json"), |outcome| {
        outcome["since"] = ago(61).into()
    });
    let out = gate();
    assert!(out.status.success(), "{out:?}");
    ended(&place, "shipped", "");
}

/// After the second channel's upload, check exit status 2 leaves the candidate waiting. On the next pass, exit status 1 marks the
/// candidate as refused.
#[test]
fn the_check_is_asked_for_each_channel_of_a_candidate() {
    let (fleet, files) = two_channels();
    let check = fleet
        .checker("[ $n -gt 2 ] || exit 0\n[ $n -gt 3 ] || exit 2\necho it may not ship; exit 1");
    let [inbox, key] = ["inbox", "key"].map(|name| fleet.host.path(name));
    let place = fleet.hand_in("tool", &fleet.tool("two"), "says", &["--stages", "h1 / *"]);
    let words = ["gate", &inbox, &files, &key, "--check", &check];
    for word in ["waits", "refused"] {
        fleet.host.ok(&words);
        ended(&place, word, "it was shipped in one channel, and /");
    }
    ended(&place, "refused", "it may not ship");
    let why = outcome(&place)["why"].clone();
    assert!(!why.as_str().unwrap().contains("no head named"), "{why}");
    let releases = |channel: &str| {
        let dir = fleet.host.dir.join(channel).join("tool/releases");
        fs::read_dir(dir).unwrap().count()
    };
    assert_eq!((releases("channel"), releases("other")), (2, 1));
}

impl Host {
    /// A call that finds each tree as it is, at any umask of this run.
    fn plain(&self, words: &[&str]) -> Output {
        let mut command = Command::new(PROGRAM);
        command.env("TMPDIR", &self.dir).args(words);
        command.output().unwrap()
    }
}

fn mode(path: &Path, mode: u32) {
    fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
}

/// The words of a `hand-in` and of a `ship` of the page in TREE.
fn both_roads(fleet: &Fleet, tree: &str, more: &[&str]) -> [Output; 2] {
    let [inbox, channel, key] = ["inbox", "channel.json", "key"].map(|name| fleet.host.path(name));
    let tail = ["page", "v1", tree, "reads", "--stages", "h1 / *"];
    [&["hand-in", &inbox][..], &["ship", &channel, &key]]
        .map(|head| fleet.host.plain(&[head, &tail, more].concat()))
}

fn candidates(fleet: &Fleet) -> Vec<PathBuf> {
    let all = fs::read_dir(fleet.host.dir.join("inbox"));
    let all = all.into_iter().flatten().flatten();
    all.map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect()
}

/// One entry of the tree is closed to other logins. Rejects a `hand-in` or a `ship` that lets it by, one that looks at files alone,
/// one that misses an entry below the first directory, and an option that opens nothing.
#[test]
fn a_tree_with_a_closed_entry_goes_in_by_the_option_alone() {
    let (fleet, _) = owed::five_pages();
    let shipped = count(&fleet, "archives");
    let tree = fleet.draft("a", "a");
    let root = Path::new(&tree);
    fs::create_dir_all(root.join("notes/deep")).unwrap();
    fs::write(root.join("notes/deep/list"), "list").unwrap();
    for (entry, shut, open) in [
        ("PAGE.md", 0o600, 0o644),
        ("notes/deep/list", 0o640, 0o644),
        ("notes/deep/", 0o711, 0o755),
        ("notes/", 0o754, 0o755),
    ] {
        open_all(root);
        mode(&root.join(entry), shut);
        for out in both_roads(&fleet, &tree, &[]) {
            let said = text(&out.stderr);
            assert!(!out.status.success(), "{entry}: {out:?}");
            assert!(
                said.contains(&format!("closed to other logins: {entry}. ")),
                "{said}"
            );
        }
        mode(&root.join(entry), open);
    }
    assert!(candidates(&fleet).is_empty());
    assert_eq!(
        (count(&fleet, "archives"), count(&fleet, "releases")),
        (shipped, 1)
    );
    mode(&root.join("PAGE.md"), 0o600);
    for out in both_roads(&fleet, &tree, &["--open-closed-files"]) {
        assert!(out.status.success(), "{out:?}");
    }
    assert_eq!(
        (candidates(&fleet).len(), count(&fleet, "releases")),
        (1, 2)
    );
}

/// A tree is made at umask 077. Rejects a refusal that names every file, one that does not say how many there are, and one whose cure
/// does not work or makes another tree of it.
#[test]
fn the_refusal_of_a_tree_made_at_umask_077_names_a_cure_that_works() {
    let (fleet, _) = owed::five_pages();
    let made = "umask 077; mkdir -p new/bin; cd new; for n in 1 2 3 4 5 6; do echo $n > $n; done; echo x > bin/x; chmod u+x bin/x";
    let mut shell = Command::new("sh");
    shell.args(["-c", made]).current_dir(&fleet.host.dir);
    assert!(shell.status().unwrap().success());
    let tree = fleet.host.path("new");
    let [out, _] = both_roads(&fleet, &tree, &[]);
    let said = text(&out.stderr);
    let named = "8 of its entries are closed to other logins: 1, 2, 3, 4, 5 and 3 more. ";
    assert!(said.contains(named), "{said}");
    assert!(candidates(&fleet).is_empty());
    let by_option = both_roads(&fleet, &tree, &["--open-closed-files"]);
    assert!(by_option[0].status.success(), "{by_option:?}");
    let cure = said.split('`').find(|word| word.starts_with("chmod "));
    let cure = Command::new("sh").args(["-c", cure.unwrap()]).status();
    assert!(cure.unwrap().success());
    let [out, _] = both_roads(&fleet, &tree, &[]);
    assert!(out.status.success(), "{out:?}");
    let digests = candidates(&fleet);
    let digests = digests
        .iter()
        .map(|at| json_at(&at.join("candidate.json"))["digest"].clone());
    let digests: Vec<_> = digests.collect();
    assert_eq!((digests.len(), &digests[0]), (2, &digests[1]));
}

/// `mktemp -d` closes the directory that it makes, and so are most homes. Rejects a rule that looks at TREE itself or above it.
#[test]
fn the_mode_of_the_tree_itself_and_above_it_says_nothing() {
    let (fleet, _) = owed::five_pages();
    let above = fleet.host.dir.join("above");
    fs::create_dir(&above).unwrap();
    let tree = fleet.draft("above/a", "a");
    mode(Path::new(&tree), 0o700);
    mode(&above, 0o700);
    for out in both_roads(&fleet, &tree, &[]) {
        assert!(out.status.success(), "{out:?}");
    }
}

/// The gate preserves the permissions of PAGE.md and names the file on every pass. The refusal fails passes for one day from the first refusal for that
/// approval.
#[test]
fn an_approved_tree_with_a_closed_file_fails_the_passes_for_a_day() {
    let (fleet, _) = owed::five_pages();
    let tree = fleet.draft("a", "a");
    let page = Path::new(&tree).join("PAGE.md");
    let approved = format!("{}:{tree}", fleet.digest(&tree));
    let (day, now) = ("2026-12-25T00:00Z", just_now());
    let approves = |now: &str| fleet.expect(&[["h1", "one", day, "page", &approved, now]]);
    approves(&now);
    let expected = fleet.host.path("expected");
    let gate = || fleet.gate_with(|_| {}, &["--expected", &expected]);
    let named = "closed to other logins: PAGE.md. ";
    let fails = || {
        let out = gate();
        let said = text(&out.stderr);
        assert!(!out.status.success() && said.contains(named), "{out:?}");
        assert!(said.contains("the approved tree was refused at"), "{said}");
        assert!(
            said.contains("The agent that made the tree opens it within a day"),
            "{said}"
        );
    };
    for shut in [0o600, 0o000] {
        mode(&page, shut);
        fails();
        fails();
        assert_eq!(page.metadata().unwrap().permissions().mode() & 0o777, shut);
    }
    let place = candidates(&fleet).remove(0);
    assert_eq!(candidates(&fleet).len(), 1);
    ended(&place, "refused", named);
    assert!(!place.join("tree").exists());
    let since = |minutes: i64| {
        let at = ago(minutes);
        change(&place.join("outcome.json"), |own| {
            own["since"] = at.trim().into()
        });
        at.trim().to_owned()
    };
    since(24 * 60 - 5);
    fails();
    let first = since(24 * 60 + 5);
    for _ in 0..2 {
        let out = gate();
        let said = text(&out.stdout);
        assert!(out.status.success(), "{out:?}");
        let line = format!("the approved tree was refused at {first}: ");
        assert!(said.contains(&line) && said.contains(named), "{said}");
        assert!(
            said.contains("the keeper of the channel hands this line to"),
            "{said}"
        );
        assert_eq!(outcome(&place)["since"], *first);
    }
    // An absent path fails the pass at any age of the refusal.
    let moved = fleet.host.dir.join("moved");
    fs::rename(&tree, &moved).unwrap();
    let out = gate();
    assert!(!out.status.success(), "{out:?}");
    assert!(text(&out.stderr).contains("No such file"), "{out:?}");
    fs::rename(&moved, &tree).unwrap();
    assert!(gate().status.success());
    // A later approval of the same tree begins its own day.
    let later = just_now();
    approves(&later);
    fails();
    approves(&now);
    assert!(gate().status.success());
    assert_eq!(count(&fleet, "releases"), 1);
    approves(&later);
    mode(&page, 0o604);
    let out = gate();
    assert!(
        text(&out.stdout).contains("shipped as release 2"),
        "{out:?}"
    );
    assert!(out.status.success() && count(&fleet, "releases") == 2);
}

#[test]
fn an_approved_tree_with_a_directory_that_nobody_enters_has_the_same_day() {
    let (fleet, _) = owed::five_pages();
    let tree = fleet.draft("a", "a");
    let notes = Path::new(&tree).join("notes");
    fs::create_dir(&notes).unwrap();
    fs::write(notes.join("list"), "list").unwrap();
    open_all(Path::new(&tree));
    let (approved, now) = (format!("{}:{tree}", fleet.digest(&tree)), just_now());
    fleet.expect(&[["h1", "one", "2026-12-25T00:00Z", "page", &approved, &now]]);
    let gate = || fleet.gate_with(|_| {}, &["--expected", &fleet.host.path("expected")]);
    for shut in [0o000, 0o600] {
        mode(&notes, shut);
        let out = gate();
        assert!(!out.status.success(), "{out:?}");
        let named = "closed to other logins: notes/. ";
        assert!(text(&out.stderr).contains(named), "{out:?}");
    }
    let place = candidates(&fleet).remove(0);
    change(&place.join("outcome.json"), |own| {
        own["since"] = ago(25 * 60).trim().into()
    });
    let out = gate();
    assert!(out.status.success(), "{out:?}");
    mode(&notes, 0o755);
    mode(Path::new(&tree), 0o000);
    let out = gate();
    assert!(out.status.success(), "{out:?}");
    let named = format!("{tree}: Permission denied");
    assert!(text(&out.stdout).contains(&named), "{out:?}");
    mode(Path::new(&tree), 0o755);
    gate();
    ended(&place, "shipped", "");
}

/// An approved tree was refused, and a file of it is closed by the time of its next try. Rejects a gate that opens the file then, and one
/// that drops the last try ahead of the new one. Another path with the same tree is open, and one is enough.
#[test]
fn a_retried_approval_with_a_closed_file_keeps_its_last_try() {
    let (fleet, _) = owed::five_pages();
    let [rule, expected] = ["rule", "expected"].map(|name| fleet.host.path(name));
    let (tree, twin, day) = (
        fleet.draft("a", "a"),
        fleet.draft("b", "a"),
        "2026-12-25T00:00Z",
    );
    let (digest, now) = (fleet.digest(&tree), just_now());
    assert_eq!(fleet.digest(&twin), digest);
    let [own, other] = [&tree, &twin].map(|tree| format!("{digest}:{tree}"));
    let first = ["h1", "one", day, "page", &own, &now];
    fleet.expect(&[first]);
    let check = fleet.checker(&format!(
        "[ ! -e {rule} ] || {{ echo it may not ship; exit 1; }}"
    ));
    let gate = || fleet.gate_by(&check, &["--expected", &expected]);
    fs::write(&rule, "").unwrap();
    gate();
    let place = candidates(&fleet).remove(0);
    ended(&place, "refused", "it may not ship");
    fs::remove_file(&rule).unwrap();
    change(&place.join("outcome.json"), |outcome| {
        outcome["since"] = ago(61).into()
    });
    mode(&Path::new(&tree).join("PAGE.md"), 0o600);
    let before = files_in(&place);
    let said = text(&gate().stderr);
    let why = format!("page: its approved tree {digest} is not shipped: {tree}: 1 of its entries");
    assert!(said.contains(&why), "{said}");
    assert!(files_in(&place) == before && candidates(&fleet).len() == 1);
    let files = [
        fleet.host.dir.join("channel/hosts/h1.json"),
        place.join("outcome.json"),
    ];
    let kept = files.clone().map(|file| fs::read(file).unwrap());
    change(&files[0], |report| report["at"] = ago(60).into());
    change(&files[1], |outcome| outcome["since"] = ago(25 * 60).into());
    let out = gate();
    let said = text(&out.stderr);
    assert!(!out.status.success(), "{out:?}");
    assert!(said.contains("the approved tree was refused at"), "{said}");
    assert!(!said.contains("is not shipped"), "{said}");
    (files.iter().zip(kept)).for_each(|(file, bytes)| fs::write(file, bytes).unwrap());
    fleet.expect(&[first, ["h2", "two", day, "page", &other, &now]]);
    let out = gate();
    assert!(out.status.success(), "{out:?}");
    ended(&place, "shipped", "");
}

/// The path of an approved digest is gone, and then another tree stands there. Rejects a gate that hands that tree in, one whose pass
/// succeeds, and a fault that leaves out the path or a digest.
#[test]
fn a_path_with_another_tree_than_its_digest_hands_nothing_in() {
    let (fleet, _) = owed::five_pages();
    let [tree, other] = ["a", "b"].map(|name| fleet.draft(name, name));
    let [own, wrong] = [&tree, &other].map(|tree| fleet.digest(tree));
    let [expected, path] = ["expected", "named"].map(|name| fleet.host.path(name));
    let (approved, day) = (format!("{own}:{path}"), "2026-12-25T00:00Z");
    fleet.expect(&[["h1", "one", day, "page", &approved, &just_now()]]);
    let gate = || fleet.gate_with(|_| {}, &["--expected", &expected]);
    let fails = |why: &str| {
        let out = gate();
        assert!(!out.status.success(), "{out:?}");
        let fault = format!("page: its approved tree {own} is not shipped: {path}: {why}");
        assert!(text(&out.stderr).contains(&fault), "{out:?}");
        assert!(candidates(&fleet).is_empty());
    };
    fails("No such file");
    fs::rename(&other, &path).unwrap();
    fails(&format!("it holds the tree {wrong}"));
    assert_eq!(count(&fleet, "releases"), 1);
    fs::rename(&path, &other).unwrap();
    fs::rename(&tree, &path).unwrap();
    let out = gate();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(count(&fleet, "releases"), 2);
}

/// Five rows approve one tree: by its digest alone, by a path that is gone, by one with another tree, by both forms of the good path,
/// whose hosts are silent. Rejects a gate that stops at the first path, and one that reads the paths of owed rows alone.
#[test]
fn one_good_path_of_an_approved_tree_is_enough() {
    let (fleet, _) = owed::five_pages();
    let [other, tree] = ["b", "c"].map(|name| fleet.draft(name, name));
    let digest = fleet.digest(&tree);
    let now = just_now();
    let [gone, other, good] =
        [&fleet.host.path("a"), &other, &tree].map(|path| format!("{digest}:{path}"));
    let day = "2026-12-25T00:00Z";
    fleet.expect(&[
        ["h1", "one", day, "page", &digest, &now],
        ["h2", "two", day, "page", &gone, &now],
        ["h3", "three", day, "page", &other, &now],
        ["h4", "four", day, "page", &good, &now],
        ["h5", "five", day, "page", &tree, &now],
    ]);
    for host in ["h4", "h5"] {
        let report = format!("channel/hosts/{host}.json");
        change(&fleet.host.dir.join(report), |report| {
            report["at"] = ago(60).into()
        });
    }
    let out = fleet.gate_with(|_| {}, &["--expected", &fleet.host.path("expected")]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(count(&fleet, "releases"), 2);
}

/// The path of an approved digest gets another tree during the upload, or its row approves another digest. Rejects a gate that reads the
/// path again, and one that ships after the approval has changed.
#[test]
fn a_digest_stays_approved_whatever_comes_to_its_path_during_the_upload() {
    let day = "2026-12-25T00:00Z";
    for replaced in [false, true] {
        let (fleet, _) = owed::five_pages();
        let [inbox, channel, key, expected] =
            ["inbox", "channel.json", "key", "expected"].map(|name| fleet.host.path(name));
        let [tree, other] = ["a", "b"].map(|name| fleet.draft(name, name));
        let [own, next] = [&tree, &other].map(|tree| format!("{}:{tree}", fleet.digest(tree)));
        let now = just_now();
        let approve = |approved: &str| fleet.expect(&[["h1", "one", day, "page", approved, &now]]);
        approve(&own);
        let words = ["gate", &inbox, &channel, &key, "--expected", &expected];
        fleet.slowly(&words, || match replaced {
            true => approve(&next),
            false => fs::write(Path::new(&tree).join("more"), "more").unwrap(),
        });
        let releases = if replaced { 1 } else { 2 };
        assert_eq!(count(&fleet, "releases"), releases);
    }
}

/// The path of an approval is gone after the hand-in. Rejects a gate that reads it for a candidate that waits or was refused within
/// the hour, and one that drops the refused candidate before it has the tree again.
#[test]
fn the_path_of_an_approved_digest_is_read_at_the_hand_in_alone() {
    let (fleet, _) = owed::five_pages();
    let [rule, expected, away] = ["rule", "expected", "away"].map(|name| fleet.host.path(name));
    let (tree, day) = (fleet.draft("a", "a"), "2026-12-25T00:00Z");
    let approved = format!("{}:{tree}", fleet.digest(&tree));
    fleet.expect(&[["h1", "one", day, "page", &approved, &just_now()]]);
    let check = fleet.checker(&format!(
        "[ ! -e {rule} ] || {{ echo it may not ship; exit 1; }}"
    ));
    let gate = || {
        let out = fleet.gate_by(&check, &["--expected", &expected]);
        (out.status.success(), text(&out.stderr))
    };
    fleet.publish("freeze", &["a bad week"]);
    assert_eq!(gate(), (true, String::new()));
    let [place] = &candidates(&fleet)[..] else {
        panic!("one candidate");
    };
    fs::rename(&tree, &away).unwrap();
    assert_eq!(gate(), (true, String::new()));
    ended(place, "waits", "it is frozen");
    fs::write(&rule, "").unwrap();
    fleet.publish("lift", &[]);
    gate();
    ended(place, "refused", "it may not ship");
    let (good, said) = gate();
    assert!(!good && !said.contains("is not shipped"), "{said}");
    change(&place.join("outcome.json"), |outcome| {
        outcome["since"] = ago(61).into()
    });
    let (good, said) = gate();
    assert!(!good && said.contains("is not shipped"), "{said}");
    ended(place, "refused", "it may not ship");
    assert!(place.join("tree").exists());
    fs::remove_file(&rule).unwrap();
    fs::rename(&away, &tree).unwrap();
    assert_eq!(gate(), (true, String::new()));
    ended(place, "shipped", "");
}

/// An earlier build was killed while it took the refused try of an approved tree away, and the directory has no words any more. Rejects
/// a gate that leaves it there and ships nothing until a hand deletes it.
#[test]
fn a_candidate_that_lost_its_words_gives_way_to_the_approved_tree() {
    let (fleet, _) = owed::five_pages();
    let expected = fleet.host.path("expected");
    let (tree, day) = (fleet.draft("a", "a"), "2026-12-25T00:00Z");
    let approved = format!("{}:{tree}", fleet.digest(&tree));
    fleet.expect(&[["h1", "one", day, "page", &approved, &just_now()]]);
    fleet.publish("freeze", &["a bad week"]);
    fleet.gate_with(|_| {}, &["--expected", &expected]);
    let place = candidates(&fleet).remove(0);
    for name in ["candidate.json", "outcome.json"] {
        fs::remove_file(place.join(name)).unwrap();
    }
    fleet.publish("lift", &[]);
    let out = fleet.gate_with(|_| {}, &["--expected", &expected]);
    assert!(out.status.success(), "{out:?}");
    ended(&place, "shipped", "");
    assert!(fs::read_dir(fleet.host.dir.join("inbox"))
        .unwrap()
        .flatten()
        .all(|entry| !entry.file_name().to_str().unwrap().starts_with(".hand-in")));
}

#[test]
fn a_look_at_the_modes_that_ends_for_another_reason_is_no_refusal() {
    let (fleet, _) = owed::five_pages();
    let tree = fleet.draft("a", "a");
    let deep = Path::new(&tree).join("d/".repeat(150));
    fs::create_dir_all(&deep).unwrap();
    fs::write(deep.join("list"), "list").unwrap();
    open_all(Path::new(&tree));
    let (approved, now) = (format!("{}:{tree}", fleet.digest(&tree)), just_now());
    fleet.expect(&[["h1", "one", "2026-12-25T00:00Z", "page", &approved, &now]]);
    let [inbox, channel, key, expected] =
        ["inbox", "channel.json", "key", "expected"].map(|name| fleet.host.path(name));
    let words = ["gate", &inbox, &channel, &key, "--expected", &expected];
    let gate = |files: u32| {
        let command = fleet.host.command();
        let limit = format!("ulimit -n {files}; exec \"$0\" \"$@\"");
        let mut limited = fleet.host.command().arg0_program(Path::new("sh"));
        limited.args(["-c", &limit]).arg(command.get_program());
        limited.args(words).output().unwrap()
    };
    let out = gate(64);
    let said = text(&out.stderr);
    assert!(!out.status.success(), "{out:?}");
    assert!(
        said.contains("is not shipped: ") && said.contains("Too many open files"),
        "{said}"
    );
    assert!(candidates(&fleet).is_empty(), "{said}");
    let out = gate(1024);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(count(&fleet, "releases"), 2);
}
