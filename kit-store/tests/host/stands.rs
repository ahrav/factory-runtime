//! A `stop` of a release that stands: what its number means, where it leads each host, and who stays.

use super::*;

/// The files of two channels, as one word, and the rows of their heads.
struct Two {
    fleet: Fleet,
    files: String,
}

impl Fleet {
    /// A tree whose tool runs TEXT.
    fn tree(&self, name: &str, text: &str) -> String {
        let tree = self.host.dir.join(name);
        script(&tree.join("bin/tool"), text);
        self.host.mark(&tree);
        open_all(&tree);
        tree.to_str().unwrap().to_owned()
    }

    /// Lets the release that is on trial at `*` stand.
    fn settle(&self) {
        self.round();
        (1..=5).for_each(|n| drop(self.work(n, 5)));
        self.round();
        assert!(self.advance().contains("stands"));
        self.round();
    }

    fn row(&self, channel: &str, kit: &str) -> Value {
        body(&self.host.dir.join(channel).join("head.json"))["kits"][kit].take()
    }
}

/// The release that stands in ROW, and those on trial.
fn state(row: &Value) -> (u64, Vec<u64>) {
    let number = |named: &Value| named["generation"].as_u64();
    let earlier = row["earlier"].as_array().into_iter().flatten();
    let trials = earlier.chain([&row["staged"]]);
    let trials = trials.filter_map(|staged| number(&staged["release"]));
    (number(&row["stands"]).unwrap_or(0), trials.collect())
}

fn lacks(out: &Output, why: &str) {
    let said = text(&out.stderr);
    let status = out.status.code();
    assert!(status == Some(1) && said.contains(why), "{why}: {out:?}");
}

impl Two {
    /// H1 reports in one channel and H2 in the other one, whose releases count LATER further.
    fn new(later: u32) -> Two {
        let (fleet, files) = gate::two_channels();
        let two = Two { fleet, files };
        // The first release there passes no check of these hosts.
        let first = two.fleet.tree("first", "echo release first");
        two.ship(&two.files, &first, &["--urgent", "made"]);
        two.settle(&two.files, &[1, 2]);
        for n in 0..later {
            let own = format!("own-{n}");
            let own = two.fleet.tree(&own, &format!("echo release {own}"));
            two.ship(
                &two.fleet.host.path("other.json"),
                &own,
                &["--urgent", "made"],
            );
            two.settle(&two.fleet.host.path("other.json"), &[2]);
        }
        two
    }

    fn ship(&self, files: &str, tree: &str, more: &[&str]) {
        let key = self.fleet.host.path("key");
        let words = ["ship", files, &key, "tool", "v1", tree, "says"];
        self.fleet.host.ok(&[&words[..], more].concat());
    }

    /// Lets what is on trial in FILES stand, whose hosts are HOSTS.
    fn settle(&self, files: &str, hosts: &[u32]) {
        for n in hosts {
            self.fleet.pass(*n);
            self.fleet.work(*n, 5);
            self.fleet.pass(*n);
        }
        let said = self
            .fleet
            .host
            .ok(&["advance", files, &self.fleet.host.path("key")]);
        assert!(said.contains("stands"), "{said}");
        hosts.iter().for_each(|n| drop(self.fleet.pass(*n)));
    }

    fn stop(&self, release: &str) -> Output {
        let key = self.fleet.host.path("key");
        let mut command = self.fleet.host.command();
        command.args(["stop", &self.files, &key, "tool", release, "it loses rows"]);
        command.output().unwrap()
    }

    fn states(&self) -> [(u64, Vec<u64>); 2] {
        ["channel", "other"].map(|name| state(&self.fleet.row(name, "tool")))
    }
}

/// The tree of the release that stands goes on trial again under release 3, and that trial is stopped. Rejects a second call with the same
/// number that ends the release which stands, by the caller's own repetition or behind the stop that `advance` made.
#[test]
fn the_number_of_a_stopped_trial_ends_nothing_that_stands() {
    let revision = "0".repeat(64);
    for by_advance in [false, true] {
        let fleet = Fleet::new();
        let tree = fleet.tree("twice", "echo release 2 \"$@\"");
        let words = ["tool", "v1", &tree];
        fleet.publish(
            "ship",
            &[&words[..], &["says", "a cure", "--urgent", "made"]].concat(),
        );
        fleet.settle();
        if by_advance {
            // No join has the second check, so the first host refuses the release.
            fleet.publish(
                "ship",
                &[&words[..], &["says,more", "--stages", "h1 / *"]].concat(),
            );
            fleet.round();
            assert!(fleet.advance().contains("release 3 is stopped"));
        } else {
            let again = ["says", "a cure", &revision, "--stages", "h1 / *"];
            fleet.publish("ship", &[&words[..], &again].concat());
            fleet.round();
            fleet.publish("stop", &["tool", "3", "the revision is wrong"]);
        }
        let head = fs::read(fleet.host.dir.join("channel/head.json")).unwrap();
        let out = fleet.call("stop", &["tool", "3", "the revision is wrong"]);
        assert_eq!(state(&fleet.row("channel", "tool")), (2, vec![]));
        assert!(fs::read(fleet.host.dir.join("channel/head.json")).unwrap() == head);
        lacks(&out, "no release 3 of tool is on trial");
        lacks(&out, "nothing is ended. Release 3 was stopped at ");
        fleet.round();
        fleet.round();
        assert_eq!(fleet.runs(), [2; 5]);
    }
}

/// Each channel counts by itself. Rejects a stop of a trial that ends the release under the same number in another channel, one that takes the
/// release which stands with that tree and leaves the trial, and one that ends nothing since a release that stands has the number.
#[test]
fn a_number_is_that_of_a_trial_first_in_every_channel() {
    // Release 3 is on trial in the first channel and stands in the second one, where the trial has the number 4.
    let two = Two::new(1);
    let tree = two.fleet.tree("new", "echo release new");
    two.ship(&two.files, &tree, &["--stages", "h1 / *"]);
    assert_eq!(two.states(), [(2, vec![3]), (3, vec![4])]);
    let out = two.stop("3");
    assert_eq!(two.states(), [(2, vec![]), (3, vec![])], "{out:?}");
    assert!(out.status.success(), "{out:?}");

    // One tree stands and is on trial again in both, a number or two apart.
    for later in [1, 2] {
        let two = Two::new(later);
        let tree = two.fleet.tree("twice", "echo release twice");
        two.ship(&two.files, &tree, &["--urgent", "made"]);
        two.settle(&two.files, &[1, 2]);
        let revision = "0".repeat(64);
        two.ship(
            &two.files,
            &tree,
            &["again", &revision, "--stages", "h1 / *"],
        );
        let m = 3 + u64::from(later);
        assert_eq!(two.states(), [(3, vec![4]), (m, vec![m + 1])]);
        let out = two.stop("4");
        assert_eq!(two.states(), [(3, vec![]), (m, vec![])], "{out:?}");
        assert!(out.status.success(), "{out:?}");
        let out = two.stop("4");
        assert_eq!(two.states(), [(3, vec![]), (m, vec![])], "{out:?}");
        lacks(&out, "nothing is ended");
    }
}

/// Rejects a stop of what stands that leaves a host with it, that leads a new host to it, or that ends with one step.
#[test]
fn a_stop_of_a_release_that_stands_leads_each_host_to_the_one_ahead_of_it() {
    let fleet = Fleet::new();
    fleet.ship(2, "*");
    fleet.settle();
    fleet.ship(3, "*");
    fleet.settle();
    assert_eq!((fleet.runs(), fleet.latest()), ([3; 5], 3));
    let out = fleet.call("stop", &["tool", "it loses rows"]);
    lacks(&out, "One that stands is stopped by its number");
    let said = fleet.publish("stop", &["tool", "3", "it loses rows"]);
    assert!(
        said.contains("Release 2, which stood ahead of it, is in force again"),
        "{said}"
    );
    // The timer changes nothing of it, and a freeze lets the way back pass.
    let said = fleet.advance();
    assert!(
        said.contains("these hosts had it at their last report ahead of the stop: h1 h2 h3 h4 h5"),
        "{said}"
    );
    fleet.publish("freeze", &["a bad week"]);
    fleet.round();
    fleet.round();
    assert_eq!((fleet.runs(), fleet.latest()), ([2; 5], 2));
    assert_eq!(fleet.work(1, 1), "release 2 x");
    let said = fleet.advance();
    assert!(!said.contains("release 3"), "{said}");
    fleet.publish("lift", &[]);
    fleet.add(6, "channel.json");
    fleet.pass(6);
    assert_eq!(fleet.work(6, 1), "release 2 x");
    let head = fs::read(fleet.host.dir.join("channel/head.json")).unwrap();
    lacks(
        &fleet.call("stop", &["tool", "3", "it loses rows"]),
        "nothing is ended. Release 3 was stopped at ",
    );
    assert!(fs::read(fleet.host.dir.join("channel/head.json")).unwrap() == head);
    // One more step back, and the next release goes its way.
    fleet.publish("stop", &["tool", "2", "this one too"]);
    fleet.round();
    assert_eq!(fleet.runs(), [1; 5]);
    lacks(
        &fleet.call("stop", &["tool", "1", "and this one"]),
        "no word by this key on what stood ahead of it",
    );
    assert_eq!(state(&fleet.row("channel", "tool")), (1, vec![]));
    fleet.ship(9, "*");
    fleet.round();
    assert_eq!(fleet.work(1, 1), "release 9 x");
}

/// A release stands in both channels under two numbers. Rejects a stop that reaches one of them alone, a call that cannot be finished where one
/// channel failed, and an old number that ends the same tree once it was shipped again.
#[test]
fn a_stop_of_what_stands_takes_the_same_tree_in_each_channel() {
    let two = Two::new(1);
    let tree = two.fleet.tree("new", "echo release new");
    two.ship(&two.files, &tree, &["--urgent", "made"]);
    two.settle(&two.files, &[1, 2]);
    assert_eq!(two.states(), [(3, vec![]), (4, vec![])]);
    // The second channel takes no write.
    let other = two.fleet.host.dir.join("other/tool");
    let mode = fs::metadata(&other).unwrap().permissions();
    let releases = other.join("releases");
    let close = |mode: &Permissions| {
        for dir in [&other, &releases] {
            fs::set_permissions(dir, mode.clone()).unwrap();
        }
    };
    close(&Permissions::from_mode(0o555));
    let out = two.stop("3");
    assert_eq!(two.states(), [(2, vec![]), (4, vec![])], "{out:?}");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    close(&mode);
    let out = two.stop("3");
    assert_eq!(two.states(), [(2, vec![]), (3, vec![])], "{out:?}");
    assert!(out.status.success(), "{out:?}");
    lacks(&two.stop("3"), "nothing is ended");
    (1..=2).for_each(|n| drop(two.fleet.pass(n)));
    assert_eq!(
        [1, 2].map(|n| two.fleet.work(n, 1)),
        ["release first", "release own-0"]
    );
    // The cure is in the campaign's own files, and the same tree goes out once more, to one channel or as a trial in both.
    let other = two.fleet.host.path("other.json");
    two.ship(&other, &tree, &["--urgent", "made"]);
    two.settle(&other, &[2]);
    let now = two.states();
    assert_eq!((now[0].0, now[1].1.len()), (2, 0));
    assert!(now[1].0 > 4, "{now:?}");
    let out = two.stop("3");
    assert_eq!(two.states(), now, "{out:?}");
    lacks(&out, "nothing is ended");
    two.ship(
        &two.files,
        &tree,
        &["again", &"0".repeat(64), "--urgent", "made"],
    );
    let now = two.states();
    assert_eq!((now[0].1.len(), now[1].1.len()), (1, 1));
    let out = two.stop("3");
    assert_eq!(two.states(), now, "{out:?}");
    lacks(&out, "nothing is ended");
}

/// The names of the campaigns of `five`, each at a host of its own.
const NAMES: [&str; 5] = ["one", "two", "three", "four", "five"];

/// Five hosts with a page each, where release 1 stood and release 2 stands.
fn five() -> Fleet {
    let fleet = pages(&[&["one"], &["two"], &["three"], &["four"], &["five"]]);
    for text in ["first", "second"] {
        page_stands(&fleet, text, &["--urgent", "made"], 1..=5);
    }
    fleet
}

/// Ships a page that says TEXT, and lets it stand by the word of HOSTS.
fn page_stands(fleet: &Fleet, text: &str, way: &[&str], hosts: std::ops::RangeInclusive<u32>) {
    let out = fleet.ship_page(text, &[way, &["--rest", "1"]].concat());
    assert!(out.status.success(), "{out:?}");
    hosts.clone().for_each(|n| drop(fleet.pass(n)));
    hosts.clone().for_each(|n| fleet.age(n, 5));
    hosts.clone().for_each(|n| drop(fleet.pass(n)));
    let said = fleet.advance();
    assert!(said.contains("stands"), "{said}");
    hosts.for_each(|n| drop(fleet.pass(n)));
}

/// Rejects a `stop` that says nothing of the hosts which keep the stopped release, and an `advance` that forgets one of them: a hold of the
/// campaign, a changed page, a `ready` that refuses, or a stopped timer. The first host goes back, and nobody names it then.
#[test]
fn a_stop_names_each_host_that_stays_and_advance_goes_on_with_that() {
    let fleet = five();
    let round = |hosts: std::ops::RangeInclusive<u32>| hosts.for_each(|n| drop(fleet.pass(n)));
    let words = fleet.host.dir.join("said/two");
    directory(&words).unwrap();
    fs::write(words.join("KIT-STORE-HOLD"), "").unwrap();
    let place = fleet.host.dir.join("store-2/words");
    std::os::unix::fs::symlink(fleet.host.dir.join("said"), place).unwrap();
    script(
        &fleet.host.dir.join("ready"),
        "echo a set is at work; exit 1",
    );
    let four = fleet.host.dir.join("four.json");
    change(&four, |join| join["ready"] = "ready".into());
    assert!(fleet
        .on(4, &["join", four.to_str().unwrap()])
        .status
        .success());
    round(1..=4);
    let last = fleet.host.dir.join("channel/hosts/h5.json");
    change(&last, |report| report["at"] = ago(30).into());
    // The host reads the page whole at times, so its report has no word on this yet.
    fs::write(fleet.host.dir.join("text/three/page/PAGE.md"), "mine").unwrap();
    let said = fleet.publish("stop", &["page", "2", "a wrong page"]);
    let has = |said: &str, words: &[&str]| {
        for words in words {
            assert!(said.contains(words), "{words}: {said}");
        }
    };
    has(&said, &[
        "each host goes back at its next pass unless something holds it there",
        "h2: two/page can stay with release 2: the campaign's own word holds each lay: KIT-STORE-HOLD",
        "h5: five/page can stay with release 2: no report since ",
    ]);
    let said = fleet.advance();
    has(
        &said,
        &["these hosts had it at their last report ahead of the stop: h1 h2 h3 h4"],
    );
    round(1..=4);
    round(1..=4);
    let pages = || NAMES.map(|name| fleet.page(name));
    assert_eq!(pages(), ["first", "second", "mine", "second", "second"]);
    let all = [
        "h2: two/page keeps release 2. Release 2 was stopped at ",
        "It stays there: keeps the campaign's word: KIT-STORE-HOLD of ",
        "h3: three/page keeps release 2. ",
        "It stays there: the campaign and this release both changed PAGE.md",
        "h4: four/page keeps release 2. ",
        "It stays there: exit status: 1: a set is at work",
        "h5: five/page keeps release 2. ",
        "It stays there: no report since ",
    ];
    for said in [fleet.advance(), fleet.advance(), fleet.says()] {
        has(&said, &all);
        assert!(!said.contains("h1: one/page keeps"), "{said}");
        assert!(!said.contains("ahead of the stop"), "{said}");
    }
    let mut command = fleet.host.command();
    let data = command
        .args(["fleet", &fleet.host.path("channel.json"), "--json"])
        .output()
        .unwrap();
    let data: Value = serde_json::from_slice(&data.stdout).unwrap();
    let rows = data["channels"][0]["stays"].as_array().unwrap();
    let hosts: Vec<_> = rows
        .iter()
        .map(|row| row["host"].as_str().unwrap())
        .collect();
    assert_eq!(hosts, ["h2", "h3", "h4", "h5"]);
    // The cure stands. A host that has not taken it still has the stopped release.
    fs::remove_file(words.join("KIT-STORE-HOLD")).unwrap();
    change(&last, |report| report["at"] = ago(0).into());
    page_stands(&fleet, "third", &["--stages", "h1"], 1..=1);
    round(2..=5);
    round(2..=5);
    assert_eq!(pages(), ["third", "third", "mine", "second", "third"]);
    let said = fleet.advance();
    has(
        &said,
        &[
            "h3: three/page keeps release 2. Release 2 was stopped at ",
            "h4: four/page keeps release 2. Release 2 was stopped at ",
        ],
    );
    assert_eq!(said.matches(" keeps release ").count(), 2, "{said}");
}

/// Rejects a stop over a change of the contract that says nothing of the hosts, none of which can go back. A release whose contract differs
/// fits no join of theirs.
#[test]
fn a_stop_over_a_change_of_the_contract_names_every_host() {
    let fleet = Fleet::new();
    let two = fleet.tree("two", "echo release 2 \"$@\"");
    for n in 1..=5 {
        let file = fleet.host.dir.join(format!("c{n}.json"));
        change(&file, |join| join["contract"] = "v2".into());
        fleet.on(n, &["join", file.to_str().unwrap()]);
    }
    fleet.publish("ship", &["tool", "v2", &two, "says", "--urgent", "made"]);
    fleet.settle();
    let said = fleet.publish("stop", &["tool", "2", "it loses rows"]);
    for n in 1..=5 {
        let line = format!("h{n}: c{n}/tool can stay with release 2: release 1 has the contract v1, and its join has v2");
        assert!(said.contains(&line), "{line}: {said}");
    }
    fleet.round();
    fleet.round();
    assert_eq!(fleet.runs(), [2; 5]);
    let said = fleet.advance();
    for n in 1..=5 {
        let line = format!("h{n}: c{n}/tool keeps release 2. Release 2 was stopped at ");
        assert!(said.contains(&line), "{line}: {said}");
    }
    assert_eq!(said.matches("does not fit").count(), 5, "{said}");
}

/// Rejects a stop that takes a campaign's own change away with the release, and one that calls a revision of the stopped release another one.
#[test]
fn a_revision_of_the_campaign_goes_back_with_its_change_or_is_named() {
    let fleet = pages(&[&["one"]]);
    for n in 1..=2 {
        let tree = fleet.host.dir.join(format!("page-tree-{n}"));
        directory(&tree).unwrap();
        fs::write(tree.join("PAGE.md"), format!("page {n}")).unwrap();
        fs::write(tree.join("OTHER.md"), "as it came").unwrap();
        if n == 2 {
            fs::write(tree.join("NEW.md"), "new in 2").unwrap();
        }
        fleet.host.mark(&tree);
        open_all(&tree);
        let words = ["page", "v1", tree.to_str().unwrap(), "reads"];
        fleet.publish(
            "ship",
            &[&words[..], &["--urgent", "made", "--rest", "1"]].concat(),
        );
        fleet.pass(1);
        fleet.age(1, 5);
        fleet.pass(1);
        assert!(fleet.advance().contains("stands"));
        fleet.pass(1);
    }
    let at = |name: &str| fleet.host.dir.join("text/one/page").join(name);
    let read = || {
        ["PAGE.md", "OTHER.md", "NEW.md"]
            .map(|name| fs::read_to_string(at(name)).unwrap_or_default())
    };
    fs::write(at("OTHER.md"), "mine").unwrap();
    fs::write(at("NEW.md"), "new in 2, and mine").unwrap();
    assert!(fleet.on(1, &["revise", "one", "page"]).status.success());
    fleet.pass(1);
    let said = fleet.publish("stop", &["page", "2", "a wrong page"]);
    let line = "h1: one/page can stay with release 2: it has a revision of its own";
    assert!(said.contains(line), "{said}");
    fleet.pass(1);
    fleet.pass(1);
    assert_eq!(read(), ["page 2", "mine", "new in 2, and mine"]);
    let said = fleet.advance();
    assert!(said.contains("h1: one/page keeps release 2. "), "{said}");
    assert!(said.contains("both changed NEW.md"), "{said}");
    // Without a change of the new file the campaign goes back and keeps the other one.
    fs::write(at("NEW.md"), "new in 2").unwrap();
    assert!(fleet.on(1, &["revise", "one", "page"]).status.success());
    fleet.pass(1);
    fleet.pass(1);
    assert_eq!(read(), ["page 1", "mine", ""]);
    assert!(!fleet.advance().contains("keeps release"));
}

/// An earlier build of the publisher let release 3 stand, and left no word on what stood ahead of it. Rejects a stop that guesses, an act that
/// names a stopped release, the tree that stands or one that is gone, a hand that replaces the word of `advance`, and a write of some pairs
/// where another one cannot be.
#[test]
fn way_back_notes_what_stood_ahead_of_a_release_that_an_earlier_build_let_stand() {
    let fleet = Fleet::new();
    let file = |name: &str| fleet.host.dir.join("channel/tool").join(name);
    let list = || {
        fleet
            .host
            .ok(&["way-back", &fleet.host.path("channel.json")])
    };
    assert!(list().contains("tool release 1 stands, and it is the first one of the kit"));
    fleet.ship(2, "h1 / *");
    fleet.publish("stop", &["tool", "2", "a slip"]);
    fleet.ship(4, "*");
    fleet.settle();
    let word = fs::read(file("stood/4.json")).unwrap();
    assert!(!list().contains("tool"));
    fs::remove_file(file("stood/4.json")).unwrap();
    lacks(
        &fleet.call("stop", &["tool", "4", "it loses rows"]),
        "`way-back` writes that word",
    );
    assert_eq!(state(&fleet.row("channel", "tool")), (4, vec![]));
    let said = list();
    for line in [
        "tool release 4 stands, and the channel has no word on what stood ahead of it",
        ": it stood, since it was signed again behind release 2",
        ": no `stop` leads there: it was stopped",
    ] {
        assert!(said.contains(line), "{line}: {said}");
    }
    assert!(!said.contains("  release 3 of "), "{said}");
    let call = |why: &str, pairs: &[&str]| fleet.call("way-back", &[&[why], pairs].concat());
    let none = || !file("stood/4.json").exists();
    let refused = [
        (" ", "tool=1", "it needs the reason"),
        (
            "the log",
            "tool=2",
            "no `stop` leads to release 2: it was stopped",
        ),
        (
            "the log",
            "tool=3",
            "release 3 is no release of its own here",
        ),
        (
            "the log",
            "tool=4",
            "release 4 stands, so an earlier one stood ahead of it",
        ),
        ("the log", "other=1", "other: no release of it stands"),
        ("the log", "tool", "expected KIT=RELEASE"),
    ];
    for (why, pair, says) in refused {
        lacks(&call(why, &[pair]), says);
        assert!(none(), "{pair}");
    }
    lacks(
        &call("the log", &["tool=1", "other=1"]),
        "nothing is changed. other: ",
    );
    assert!(none());
    let first = body(&file("releases/1.json"));
    let archive = file(&format!(
        "archives/{}.tar.zst",
        first["archive"].as_str().unwrap()
    ));
    let bytes = fs::read(&archive).unwrap();
    fs::remove_file(&archive).unwrap();
    lacks(
        &call("the log", &["tool=1"]),
        "the channel has its tree no more",
    );
    fs::write(&archive, &bytes).unwrap();
    let out = call("the log of `advance`", &["tool=1"]);
    assert!(out.status.success(), "{out:?}");
    assert!(
        text(&out.stdout).contains("tool: a `stop` of release 4 leads to release 1, which stood"),
        "{out:?}"
    );
    assert!(!list().contains("tool"));
    // A hand can correct the word of a hand.
    assert!(call("the log of `advance`", &["tool=1"]).status.success());
    // The tree goes while the word stands.
    fs::remove_file(&archive).unwrap();
    lacks(
        &fleet.call("stop", &["tool", "4", "it loses rows"]),
        "the channel has its tree no more",
    );
    fs::write(&archive, &bytes).unwrap();
    fleet.publish("stop", &["tool", "4", "it loses rows"]);
    fleet.round();
    assert_eq!(fleet.runs(), [1; 5]);
    // The word of `advance` stays, and a word on another release under this name is none.
    let fleet = Fleet::new();
    let file = |name: &str| fleet.host.dir.join("channel/tool").join(name);
    fleet.ship(2, "*");
    fleet.settle();
    lacks(
        &fleet.call("way-back", &["the log", "tool=1"]),
        "the channel says already that release 1 stood ahead of release 2",
    );
    let mut other: Value = body(&file("stood/2.json"));
    other["release"] = 4.into();
    sign_at(&fleet.host, "channel/tool/stood/2.json", &other);
    lacks(
        &fleet.call("stop", &["tool", "2", "a doubt"]),
        "no word by this key on what stood ahead of it",
    );
    fs::write(file("stood/2.json"), word).unwrap();
    lacks(
        &fleet.call("stop", &["tool", "2", "a doubt"]),
        "no word by this key on what stood ahead of it",
    );
    assert!(fleet
        .call("way-back", &["the log", "tool=1"])
        .status
        .success());
    fleet.publish("stop", &["tool", "2", "a doubt"]);
}

/// Rejects a change of the key that takes the second step back away, and one of a stolen key that signs the words of its holder.
#[test]
fn each_step_back_stands_behind_a_change_of_the_key() {
    for stolen in [false, true] {
        let fleet = Fleet::new();
        for n in [2, 3] {
            fleet.ship(n, "*");
            fleet.settle();
        }
        let more: &[&str] = if stolen { &["--stolen"] } else { &[] };
        fleet.rotate("key", "next", more);
        let stop = |n: &str| {
            let [channel, key] = ["channel.json", "next"].map(|name| fleet.host.path(name));
            let mut command = fleet.host.command();
            command
                .args(["stop", &channel, &key, "tool", n, "a doubt"])
                .output()
                .unwrap()
        };
        if stolen {
            lacks(&stop("3"), "no word by this key on what stood ahead of it");
            continue;
        }
        fleet.round();
        for n in ["3", "2"] {
            let out = stop(n);
            assert!(out.status.success(), "{out:?}");
        }
        fleet.round();
        assert_eq!(fleet.runs(), [1; 5]);
    }
}

/// The tree of release 2 stands, and goes out once more as release 3 with a revision named in it. Rejects a stop of the one that ends the
/// other, and a way back that leads to the very tree which was stopped.
#[test]
fn a_stop_leads_past_the_same_tree_under_an_earlier_number() {
    let fleet = Fleet::new();
    let tree = fleet.tree("twice", "echo release 2 \"$@\"");
    let revision = "0".repeat(64);
    let words = ["tool", "v1", &tree, "says", "a cure"];
    fleet.publish("ship", &[&words[..], &["--urgent", "made"]].concat());
    fleet.settle();
    let again = [&words[..], &[&revision, "--urgent", "made"]].concat();
    fleet.publish("ship", &again);
    let said = fleet.publish("stop", &["tool", "2", "it loses rows"]);
    assert!(
        said.contains("Still on trial, until it stands or a `stop` with its number: release 3"),
        "{said}"
    );
    assert_eq!(state(&fleet.row("channel", "tool")), (1, vec![3]));
    fleet.publish("stop", &["tool", "3", "it loses rows"]);

    let fleet = Fleet::new();
    let tree = fleet.tree("twice", "echo release 2 \"$@\"");
    let words = ["tool", "v1", &tree, "says", "a cure"];
    for more in [&["--urgent", "made"][..], &[&revision, "--urgent", "made"]] {
        fleet.publish("ship", &[&words[..], more].concat());
        fleet.settle();
    }
    fleet.publish("stop", &["tool", "3", "it loses rows"]);
    assert_eq!(state(&fleet.row("channel", "tool")), (1, vec![]));
    fleet.round();
    assert_eq!(fleet.work(1, 1), "release 1 x");
}

/// Rejects a way back that leaves the store's own program at a build which stood and does harm.
#[test]
fn a_stop_of_a_build_of_the_store_that_stands_brings_the_build_ahead_of_it() {
    let host = Host::new();
    let publish = |words: &[&str]| {
        let (channel, key) = (host.path("channel.json"), host.path("key"));
        host.ok(&[&[words[0], &channel, &key][..], &words[1..]].concat())
    };
    let pass = || {
        let mut command = host.command().arg0_program(&host.dir.join("store/program"));
        let out = command
            .args(["pass", &host.path("store")])
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
    };
    ship_self(&host, |p| File::append(p, b"one"));
    pass();
    publish(&["sign", "kit-store"]);
    pass();
    let first = program(&host);
    ship_self(&host, |p| File::append(p, b"two"));
    pass();
    pass();
    assert_ne!(program(&host), first);
    // The publisher signs what the last stage leaves, which takes two hours of passes for this kit.
    let mut head = body(&host.dir.join("channel/head.json"));
    let row = &mut head["kits"]["kit-store"];
    row["stands"] = row["staged"]["release"].take();
    row.as_object_mut().unwrap().remove("staged");
    head["serial"] = (head["serial"].as_u64().unwrap() + 1).into();
    sign_head(&host, &head);
    publish(&["way-back", "it ran here", "kit-store=1"]);
    pass();
    publish(&["stop", "kit-store", "2", "it stops each second pass"]);
    pass();
    assert_eq!(program(&host), first);
    pass();
    assert_eq!(program(&host), first);
}

/// Under a freeze each host goes back to what it ran. Rejects a stop that lays what a host never had there.
#[test]
fn a_freeze_holds_the_way_back_at_a_host_that_never_ran_the_earlier_release() {
    let fleet = pages(&[&["one"]]);
    for text in ["first", "second"] {
        page_stands(&fleet, text, &["--urgent", "made"], 1..=1);
    }
    let join = fs::read_to_string(fleet.host.dir.join("one.json")).unwrap();
    let second = fleet.host.path("two.json");
    fs::write(&second, join.replace("one", "two")).unwrap();
    directory(fleet.host.dir.join("text/two")).unwrap();
    let words = ["setup", &fleet.host.path("channel.json"), &second];
    assert!(fleet.on(2, &words).status.success());
    fleet.pass(2);
    fleet.publish("freeze", &["a bad week"]);
    let said = fleet.publish("stop", &["page", "2", "a wrong page"]);
    let line = "h2: two/page can stay with release 2: it ran no earlier release, and the kit is frozen. At that host `kit-store go-back two page 1 WHY`";
    assert!(said.contains(line) && !said.contains("h1: "), "{said}");
    for n in [1, 2, 1, 2] {
        fleet.pass(n);
    }
    assert_eq!(
        ["one", "two"].map(|name| fleet.page(name)),
        ["first", "second"]
    );
    assert!(fleet.advance().contains("h2: two/page keeps release 2. "));
    // The named call ends it under the freeze.
    assert!(fleet
        .on(2, &["go-back", "two", "page", "1", "a wrong page"])
        .status
        .success());
    fleet.pass(2);
    assert_eq!(fleet.page("two"), "first");
}

/// Rejects a stop that leaves the same tree in another channel with no word, or one that ends a release which stands while a channel that can have
/// a trial under the number does not answer.
#[test]
fn a_stop_names_what_it_leaves_and_waits_for_no_guess() {
    let two = Two::new(0);
    let fleet = &two.fleet;
    let [first, second] = ["channel.json", "other.json"].map(|name| fleet.host.path(name));
    let tree = fleet.tree("new", "echo release new");
    // The tree stands as release 3 in the second channel alone, and is on trial in the first one under the same number.
    two.ship(&second, &tree, &["--urgent", "made"]);
    two.settle(&second, &[2]);
    two.ship(&first, &tree, &["--stages", "h1 / *"]);
    assert_eq!(two.states(), [(2, vec![3]), (3, vec![])]);
    let out = two.stop("3");
    assert_eq!(two.states(), [(2, vec![]), (3, vec![])]);
    lacks(&out, "release 3 stands here, and the number 3 is that of a trial in another channel, so it goes on");
    assert!(
        text(&out.stdout).contains("tool release 3 is stopped"),
        "{out:?}"
    );
    // The other way round, the tree stands in the first channel and is on trial in the second one.
    let two = Two::new(0);
    let fleet = &two.fleet;
    let [first, second] = ["channel.json", "other.json"].map(|name| fleet.host.path(name));
    let tree = fleet.tree("new", "echo release new");
    let other = fleet.tree("other-tree", "echo release other");
    two.ship(&first, &tree, &["--urgent", "made"]);
    two.settle(&first, &[1]);
    two.ship(&second, &other, &["--urgent", "made"]);
    two.settle(&second, &[2]);
    two.ship(&second, &tree, &["--stages", "h2"]);
    assert_eq!(two.states(), [(3, vec![]), (3, vec![4])]);
    lacks(
        &two.stop("3"),
        "each channel has another release under this number, so nothing is ended",
    );
    // A new number apart: the second channel does not answer, and this machine has no copy of its head.
    let away = fleet.host.dir.join("away");
    let copies = || {
        let all = fs::read_dir(&fleet.host.dir)
            .unwrap()
            .flatten()
            .map(|file| file.path());
        let own = all.filter(|file| file.to_string_lossy().contains("/key.head"));
        own.filter(|file| fs::read_to_string(file).unwrap().contains("/other\""))
            .collect::<Vec<_>>()
    };
    let kept: Vec<_> = copies()
        .into_iter()
        .map(|file| (fs::read(&file).unwrap(), file))
        .collect();
    fs::rename(fleet.host.dir.join("other"), &away).unwrap();
    kept.iter()
        .for_each(|(_, file)| fs::remove_file(file).unwrap());
    let out = two.stop("3");
    lacks(
        &out,
        "can be on trial there, so this call ends nothing that stands",
    );
    assert_eq!(state(&fleet.row("channel", "tool")), (3, vec![]));
    // With the copy the publisher knows that no trial has the number 3, and that another tree stands there under it.
    kept.iter()
        .for_each(|(bytes, file)| fs::write(file, bytes).unwrap());
    lacks(
        &two.stop("3"),
        "each channel has another release under this number",
    );
    let key = fleet.host.path("key");
    fleet
        .host
        .ok(&["stop", &first, &key, "tool", "3", "it loses rows"]);
    assert_eq!(state(&fleet.row("channel", "tool")), (2, vec![]));
    fs::rename(&away, fleet.host.dir.join("other")).unwrap();
}
