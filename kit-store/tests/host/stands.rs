//! A `stop` of a release that stands: what its number means, where it leads each host, and who stays.

use super::*;

/// The files of two channels, as one word, and the rows of their heads.
struct Two {
    fleet: Fleet,
    files: String,
}

impl Fleet {
    /// A tree whose tool runs TEXT.
    pub fn tree(&self, name: &str, text: &str) -> String {
        let tree = self.host.dir.join(name);
        script(&tree.join("bin/tool"), text);
        self.host.mark(&tree);
        open_all(&tree);
        tree.to_str().unwrap().to_owned()
    }

    /// Lets the release that is on trial at `*` stand.
    pub fn settle(&self) {
        self.round();
        (1..=5).for_each(|n| drop(self.work(n, 5)));
        self.round();
        let said = self.advance();
        assert!(said.contains("stands"), "{said}");
        self.round();
    }

    pub fn row(&self, channel: &str, kit: &str) -> Value {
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

pub fn lacks(out: &Output, why: &str) {
    let said = text(&out.stderr);
    let status = out.status.code();
    assert!(status == Some(1) && said.contains(why), "{why}: {out:?}");
}

/// OUT is of a call that finds each `stop` of release N done, and its first sentence says so.
fn already(out: &Output, n: u32) {
    let said = text(&out.stdout);
    let first = said.lines().next().unwrap_or_default();
    let line = format!("tool release {n} is stopped already, so nothing is left to end. Release {n} was stopped at ");
    assert!(out.status.success() && first.contains(&line), "{out:?}");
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
        already(&out, 3);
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
        already(&out, 4);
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
    already(&fleet.call("stop", &["tool", "3", "it loses rows"]), 3);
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
    fleet.publish("lift", &["tool"]);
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
    // Release 3 of the second channel is another one, which stands again, and the caller can mean that.
    let out = two.stop("3");
    lacks(
        &out,
        "each channel has another release under this number, so nothing is ended",
    );
    lacks(&out, "/channel: Release 3 was stopped at ");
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
    already(&out, 3);
    two.ship(
        &two.files,
        &tree,
        &["again", &"0".repeat(64), "--urgent", "made"],
    );
    let now = two.states();
    assert_eq!((now[0].1.len(), now[1].1.len()), (1, 1));
    let out = two.stop("3");
    assert_eq!(two.states(), now, "{out:?}");
    already(&out, 3);
}

/// The trial of release 3 was stopped in the first channel, where a later release stands by now. The second channel has a release under that number which does
/// harm: another one, or the same tree. Rejects a `stop` over both that ends nothing since the first channel once had a trial of that number.
#[test]
fn a_trial_that_a_head_has_forgotten_holds_up_no_stop() {
    for same in [false, true] {
        let two = Two::new(u32::from(!same));
        let [first, second] = ["channel.json", "other.json"].map(|name| two.fleet.host.path(name));
        let tree = two.fleet.tree("tried", "echo release tried");
        if same {
            two.ship(&second, &tree, &["--urgent", "made"]);
            two.settle(&second, &[2]);
        }
        two.ship(&first, &tree, &["--stages", "h1 / *"]);
        assert_eq!(two.states(), [(2, vec![3]), (3, vec![])], "{same}");
        let key = two.fleet.host.path("key");
        let stop = ["stop", &first, &key, "tool", "3", "a wrong revision"];
        let out = two.fleet.author(&stop);
        assert!(out.status.success(), "{out:?}");
        let tree = two.fleet.tree("new", "echo release new");
        two.ship(&first, &tree, &["--urgent", "made"]);
        two.settle(&first, &[1]);
        let [(now, _), _] = two.states();
        assert!(now > 3, "{now}");
        let out = two.stop("3");
        assert!(out.status.success(), "{same}: {out:?}");
        assert_eq!(
            two.states(),
            [(now, vec![]), (2, vec![])],
            "{same}: {out:?}"
        );
    }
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
    // A word in a closed place is of another kind.
    open_all(&fleet.host.dir.join("said"));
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
    let kinds: Vec<_> = rows
        .iter()
        .map(|row| row["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["campaign", "hand", "time", "host"]);
    let stop = &fleet.row("channel", "page")["back"]["at"];
    assert!(rows.iter().all(|row| row["since"] == *stop), "{rows:?}");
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

/// The first release of the store's own kit fails its first pass at a host, which goes back and tries it again behind a wait. Meanwhile a `stop` says
/// that it does harm, and nothing leads back from it. Rejects a host that takes it again once the freeze is lifted for the cure.
#[test]
fn no_host_takes_a_build_of_the_store_that_does_harm() {
    let host = Host::new();
    let publish = |words: &[&str]| {
        let (channel, key) = (host.path("channel.json"), host.path("key"));
        let mut call = host.command();
        let call = call.args([&[words[0], &channel, &key][..], &words[1..]].concat());
        call.output().unwrap()
    };
    let own = |name: &str, word: &str| {
        let mut call = host
            .command()
            .arg0_program(&host.dir.join("store").join(name));
        call.args([word, &host.path("store")]).output().unwrap()
    };
    let first = program(&host);
    ship_self(&host, |p| {
        let real = p.with_file_name("real");
        fs::rename(p, &real).unwrap();
        script(p, &format!("[ \"$1 $2\" != \"pass {}\" ] || exit 5\nexec \"$(dirname \"$(readlink -f \"$0\")\")/real\" \"$@\"", host.path("store")));
    });
    passes(&publish(&["sign", "kit-store"]));
    passes(&own("program", "pass"));
    assert_ne!(program(&host), first);
    assert_eq!(own("program", "pass").status.code(), Some(5));
    passes(&own("previous", "back"));
    assert_eq!(program(&host), first);
    lacks(
        &publish(&["stop", "kit-store", "1", "it stops each second pass"]),
        "No way back from kit-store release 1",
    );
    passes(&publish(&["lift", "kit-store"]));
    change(&host.dir.join("store/state.json"), |state| {
        let failed = state["failed"].as_object_mut().unwrap();
        failed.values_mut().for_each(|row| row[0] = ago(600).into());
    });
    (0..2).for_each(|_| passes(&own("program", "pass")));
    assert_eq!(program(&host), first);
    ship_self(&host, |p| File::append(p, b"cure"));
    (0..2).for_each(|_| passes(&own("program", "pass")));
    assert_ne!(program(&host), first, "the cure comes");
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

/// Stopping release 2 makes release 1 the rollback target. `ran` controls whether the host previously ran release 1.
fn cut_way_back(ran: bool) -> (Host, impl Fn(&Host, &[&str]) -> Output) {
    let host = Host::new();
    let publish = |host: &Host, words: &[&str]| {
        let (channel, key) = (host.path("channel.json"), host.path("key"));
        let words = [&[words[0], &channel, &key][..], &words[1..]].concat();
        host.command().args(words).output().unwrap()
    };
    host.ship("echo release 1 \"$@\"");
    if ran {
        host.pass();
    }
    assert!(publish(&host, &["sign", "tool"]).status.success());
    host.ship("echo release 2 \"$@\"");
    host.pass();
    assert_eq!(host.start(), "release 2 x");
    gated(&host);
    let out = publish(&host, &["stop", "tool", "2", "it loses rows"]);
    assert!(out.status.success(), "{out:?}");
    assert!(cut(&host));
    (host, publish)
}

#[test]
fn a_freeze_holds_a_cut_way_back_to_what_the_host_never_ran() {
    for ran in [false, true] {
        let (host, publish) = cut_way_back(ran);
        assert!(publish(&host, &["freeze", "a doubt"]).status.success());
        let said = host.pass();
        let first = ["release 2 x", "release 1 x"][usize::from(ran)];
        assert_eq!(host.start(), first, "{said}");
        assert!(publish(&host, &["lift"]).status.success());
        let said = host.pass();
        assert_eq!(host.start(), "release 1 x", "{said}");
    }
}

#[test]
fn a_freeze_lets_a_stop_lead_back_to_a_trial_that_ran_here() {
    let fleet = Fleet::new();
    fleet.ship(2, "*");
    fleet.add(6, "channel.json");
    fleet.pass(6);
    assert_eq!(fleet.work(6, 1), "release 2 x");
    fleet.ship(3, "*");
    fleet.pass(6);
    assert_eq!(fleet.work(6, 1), "release 3 x");
    fleet.publish("freeze", &["a doubt"]);
    fleet.publish("stop", &["tool", "3", "it ends every job"]);
    let said = fleet.pass(6);
    assert_eq!(fleet.work(6, 1), "release 2 x", "{said}");
}

#[test]
fn a_cut_way_back_to_a_harm_that_the_host_never_ran_waits_for_the_cure() {
    let (host, publish) = cut_way_back(false);
    let out = publish(&host, &["stop", "tool", "1", "it ends each job"]);
    lacks(&out, "no new host takes it");
    assert!(publish(&host, &["lift", "tool"]).status.success());
    let said = host.pass();
    assert_eq!(host.start(), "release 2 x", "{said}");
    host.ship("echo release 3 \"$@\"");
    let said = host.pass();
    assert_eq!(host.start(), "release 3 x", "{said}");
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

impl Fleet {
    /// Ships TREE to all and lets it stand.
    fn stand(&self, tree: &str) {
        self.publish("ship", &["tool", "v1", tree, "says", "--urgent", "made"]);
        self.settle();
    }

    /// Lets the trial of TREE at one host end by a stop, which gets the number N.
    fn try_and_stop(&self, tree: &str, n: &str) {
        self.publish("ship", &["tool", "v1", tree, "says", "--stages", "h1 / *"]);
        self.pass(1);
        self.publish("stop", &["tool", n, "it loses rows"]);
        self.pass(1);
    }

    /// Ends N, which stands. The hosts go to the release that says NOW, and the call says each of WHY.
    #[track_caller]
    fn ends(&self, n: &str, now: &str, why: &[&str]) {
        let out = self.call("stop", &["tool", n, "a small fault"]);
        assert!(out.status.success(), "{out:?}");
        let said = text(&out.stdout);
        why.iter()
            .for_each(|why| assert!(said.contains(why), "{why}: {said}"));
        self.round();
        self.round();
        for n in 1..=5 {
            assert_eq!(self.work(n, 1), format!("release {now} x"), "h{n}: {said}");
        }
    }
}

/// Rejects a way back to a tree that a stop ended under another number: as a trial, as a release that stood, and as a trial whose stop the head
/// has forgotten since.
#[test]
fn no_way_back_leads_to_a_tree_that_was_stopped() {
    let made = || {
        let fleet = Fleet::new();
        let trees = ["a", "b", "c"].map(|name| {
            let text = format!("echo release {name} \"$@\"");
            fleet.tree(name, &text)
        });
        (fleet, trees)
    };
    // Tree a stood, tree b stands, and tree a loses rows on its next trial.
    let (fleet, [a, b, _]) = made();
    [&a, &b].iter().for_each(|tree| fleet.stand(tree));
    fleet.try_and_stop(&a, "4");
    let over =
        "Release 2 is passed over, since it has the tree of release 4. Release 4 was stopped at ";
    fleet.ends(
        "3",
        "1",
        &[
            "Release 1, which stood ahead of it, is in force again",
            over,
            ": it loses rows",
        ],
    );
    // Two ways back in a row.
    let (fleet, [a, b, _]) = made();
    [&a, &b, &a].iter().for_each(|tree| fleet.stand(tree));
    fleet.ends("4", "b", &[]);
    fleet.ends(
        "3",
        "1",
        &["Release 2 is passed over, since it has the tree of release 4"],
    );
    // The tree that stands fails on a later trial, and the word on the next release alone knows of that.
    let (fleet, [a, b, _]) = made();
    fleet.stand(&a);
    let revision = "0".repeat(64);
    let again = ["tool", "v1", &a, "says", "", &revision];
    fleet.publish("ship", &[&again[..], &["--stages", "h1 / *"]].concat());
    fleet.publish("stop", &["tool", "3", "it loses rows"]);
    fleet.stand(&b);
    fleet.ends(
        "5",
        "1",
        &["Release 2 is passed over, since it has the tree of release 3"],
    );
    // A later release stood since, and with that the head names the stop no more.
    let (fleet, [a, b, c]) = made();
    [&a, &b].iter().for_each(|tree| fleet.stand(tree));
    fleet.try_and_stop(&a, "4");
    fleet.stand(&c);
    let now = fleet.row("channel", "tool");
    assert!(
        now["back"].is_null() && now["stands"]["generation"] == 6,
        "{now}"
    );
    fleet.ends("6", "b", &[]);
    // The words that keep that stop stand behind a change of the key too.
    fleet.rotate("key", "next", &[]);
    fs::rename(fleet.host.dir.join("next"), fleet.host.dir.join("key")).unwrap();
    fleet.round();
    fleet.ends(
        "3",
        "1",
        &["Release 2 is passed over, since it has the tree of release 4"],
    );
}

/// A trial can fail for a reason of one host. Rejects a stop that passes over a tree which was shipped again behind its stop and then stood.
#[test]
fn a_tree_that_stood_behind_its_stop_is_a_way_back() {
    let fleet = Fleet::new();
    let [a, b] = ["a", "b"].map(|name| fleet.tree(name, &format!("echo release {name} \"$@\"")));
    fleet.try_and_stop(&a, "2");
    [&a, &b].iter().for_each(|tree| fleet.stand(tree));
    assert_eq!(state(&fleet.row("channel", "tool")).0, 5);
    fleet.ends(
        "5",
        "a",
        &["Release 4, which stood ahead of it, is in force again"],
    );
}

/// Each release ahead of the one that stands was stopped. Rejects a call that brings one of them back, one that lets a new host take the release
/// which does harm, and one whose freeze cannot be taken back.
#[test]
fn a_stop_with_nothing_sound_ahead_keeps_the_release_from_each_new_host() {
    let fleet = Fleet::new();
    // The tree of the first release of this fleet.
    let files = fs::read_dir(&fleet.host.dir).unwrap().flatten();
    let mut files = files.map(|file| file.path());
    let one = files
        .find(|file| file.to_string_lossy().contains("/tree-"))
        .unwrap();
    let b = fleet.tree("b", "echo release b \"$@\"");
    fleet.stand(&b);
    fleet.try_and_stop(one.to_str().unwrap(), "3");
    let before = fleet.row("channel", "tool");
    let frozen = || body(&fleet.host.dir.join("channel/head.json"))["frozen"].take();
    let stop = || {
        let out = fleet.call("stop", &["tool", "2", "a small fault"]);
        lacks(&out, "release 2 goes on at each host that has it, and no new host takes it, since the kit is frozen since ");
        lacks(&out, " for tool: tool release 2 does harm: a small fault. No way back from tool release 2. Release 1 is passed over, since it has the tree of release 3. Release 3 was stopped at ");
        lacks(&out, "Release 1 stood here, and the channel has no word by this key on what stood ahead of it. `way-back` writes that word, and then this call leads each host back. Its harm ends at one campaign by `go-back`");
        assert_eq!(fleet.row("channel", "tool"), before);
        assert_eq!(frozen()["kits"], json!(["tool", "tool 2"]));
    };
    stop();
    fleet.add(6, "channel.json");
    fleet.pass(6);
    assert_eq!(fleet.work(6, 1), "own x");
    // The same call again leaves the first freeze and its time.
    let first = frozen();
    stop();
    assert_eq!(frozen(), first);
    // A `lift` frees the kit for a cure alone, and the word that the release is right needs its reason and its kit.
    fleet.publish("lift", &["tool"]);
    (0..2).for_each(|_| drop(fleet.pass(6)));
    assert_eq!(fleet.work(6, 1), "own x");
    lacks(
        &fleet.call("lift", &["--right", "it was the disk"]),
        "--right: it needs the kit whose release is right",
    );
    lacks(
        &fleet.call("lift", &["tool", "--right", " "]),
        "--right: it needs the kit",
    );
    assert_eq!(frozen()["kits"], json!(["tool 2"]));
    // The release was right, and one session that says so takes the stop back.
    let said = fleet.publish("lift", &["tool", "--right", "it was the disk"]);
    let right = "tool release 2 is right: it was the disk. Each host takes it again";
    assert!(said.contains(right), "{said}");
    assert_eq!(frozen(), Value::Null);
    (0..2).for_each(|_| drop(fleet.pass(6)));
    assert_eq!(fleet.work(6, 1), "release b x");
    lacks(
        &fleet.call("lift", &["tool", "--right", "it was the disk"]),
        "no release of tool that stands there is on record as harmful",
    );
    // It takes the freeze of the harm and the one of a hand on that kit, and no freeze of another kit.
    let grid = fleet.tree("grid", "echo release grid");
    let revision = "0".repeat(64);
    fleet.publish("ship", &["grid", "v1", &grid, "says", "", &revision]);
    fleet.publish("sign", &["grid"]);
    fleet.call("stop", &["tool", "2", "a small fault"]);
    fleet.publish("freeze", &["a move", "grid", "tool"]);
    assert_eq!(frozen()["kits"], json!(["grid", "tool", "tool 2 +"]));
    fleet.publish("lift", &["tool", "--right", "it was the disk"]);
    assert_eq!(frozen()["kits"], json!(["grid"]));
    assert_eq!(frozen()["why"], "a move");
}

/// Two kits do harm, and a hand froze both of them too. Rejects a `lift` of one kit that ends the part of the hand in the other one.
#[test]
fn a_lift_of_one_kit_leaves_the_freeze_of_a_hand_on_another() {
    let fleet = Fleet { host: Host::bare() };
    for kit in ["grid", "tool"] {
        let tree = fleet.tree(kit, "echo release 1");
        fleet.publish("ship", &[kit, "v1", &tree, "says"]);
    }
    fleet.publish("sign", &["grid", "tool"]);
    for kit in ["grid", "tool"] {
        let out = fleet.call("stop", &[kit, "1", "it loses rows"]);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
    }
    fleet.publish("freeze", &["a move", "grid", "tool"]);
    let all = json!(["grid", "grid 1 +", "tool", "tool 1 +"]);
    assert_eq!(fleet.frozen(), all);
    fleet.publish("lift", &["tool"]);
    assert_eq!(fleet.frozen(), json!(["grid", "grid 1 +", "tool 1"]));
}

/// The cure has passed at its first host when a hand freezes every kit. Rejects an `advance` that sends it on for the harm. Then the cure fails under
/// the freeze for the harm. Rejects one that calls the kit free for it, and a freeze that begins again with the time of an earlier one.
#[test]
fn a_cure_moves_under_no_freeze_of_every_kit_and_a_failed_one_frees_nothing() {
    let fleet = Fleet::new();
    let head = fleet.host.dir.join("channel/head.json");
    let at = || body(&head)["frozen"]["at"].as_str().unwrap().to_owned();
    let cure = fleet.tree("cure", "echo release cure \"$@\"");
    fleet.publish("ship", &["tool", "v1", &cure, "says", "--stages", "h1 / *"]);
    fleet.pass(1);
    fleet.work(1, 5);
    fleet.pass(1);
    fleet.call("stop", &["tool", "1", "it loses rows"]);
    fleet.publish("freeze", &["a bad week"]);
    let said = fleet.advance();
    assert!(
        said.contains("tool release 2 waits: it is frozen since"),
        "{said}"
    );
    assert_eq!(fleet.frozen(), json!(["*", "tool", "tool 1"]));
    fleet.publish("lift", &[]);
    change(&fleet.host.dir.join("channel/hosts/h1.json"), |report| {
        let trials = report["trials"].as_array_mut().unwrap();
        for trial in trials.iter_mut().filter(|trial| trial["release"] == 2) {
            (trial["verdict"], trial["why"]) = ("failed".into(), "it loses more".into());
        }
    });
    let said = fleet.advance();
    assert!(
        said.contains("tool release 2 is stopped: h1: it loses more"),
        "{said}"
    );
    assert!(!said.contains("free for its cure"), "{said}");
    assert_eq!(fleet.frozen(), json!(["tool", "tool 1"]));
    // A hand frees the kit, and the next cure is stopped. The freeze that begins then has its own time.
    let first = at();
    fleet.publish("lift", &["tool"]);
    let cure = fleet.tree("next", "echo release next");
    fleet.publish("ship", &["tool", "v1", &cure, "says", "--stages", "h1 / *"]);
    fleet.publish("stop", &["tool", "it does not start"]);
    assert_eq!(fleet.frozen(), json!(["tool", "tool 1"]));
    assert!(at() > first, "{first}");
}

/// The head has dropped the stop of the tree that stood ahead, and the bucket loses one answer on the record of it. Rejects a `stop` that goes on by
/// what the other reads said, since it leads every host to the stopped tree at status 0.
#[test]
fn a_stop_ends_where_one_answer_on_an_earlier_stop_is_lost() {
    let (fleet, root) = limits::bucket(1000);
    let dir = fleet.host.dir.clone();
    fs::rename(dir.join("bin/aws"), dir.join("bin/real")).unwrap();
    super::cost::hook(&fleet, "");
    let [channel, key, store, join] =
        ["channel.json", "key", "store-1", "c1.json"].map(|name| fleet.host.path(name));
    let ok = |words: &[&str]| {
        let out = fleet.cloud(words);
        assert!(out.status.success(), "{words:?}: {out:?}");
        text(&out.stdout)
    };
    let own = dir.join("work-1/tool");
    script(&own, "echo own");
    let made = json!({"campaign": "c1", "kit": "tool", "contract": "v1", "checks": {"says": "says"}, "programs": {own.to_str().unwrap(): "bin/tool"}});
    fs::write(&join, made.to_string()).unwrap();
    let host =
        |words: &[&str]| ok(&[&["--no-units", "--top", &store, "--host", "h1"], words].concat());
    let ship = |tree: &str| {
        ok(&[
            "ship", &channel, &key, "tool", "v1", tree, "says", "--stages", "h1",
        ])
    };
    let [a, b] = ["a", "b"].map(|name| fleet.draft_of(name));
    ok(&["ship", &channel, &key, "tool", "v1", &a, "says"]);
    host(&["setup", &channel, &join]);
    host(&["pass"]);
    ok(&["sign", &channel, &key, "tool"]);
    ship(&b);
    host(&["pass"]);
    fleet.work(1, 5);
    host(&["pass"]);
    assert!(ok(&["advance", &channel, &key]).contains("tool release 2 stands"));
    ship(&a);
    ok(&["stop", &channel, &key, "tool", "3", "it loses rows"]);
    for n in 0..10 {
        ship(&fleet.draft_of(&format!("try-{n}")));
        ok(&["stop", &channel, &key, "tool", "a try that failed"]);
    }
    let head = root.join("made/channel/head.json");
    let before = fs::read(&head).unwrap();
    let record = "tool/releases/4.json";
    let from = body(&root.join("made/channel").join(record))["from"].take();
    assert_eq!(from, "release 2 again, behind release 3");
    let count = dir.join("reads");
    let lost = |n: usize| {
        fs::write(&count, "").unwrap();
        super::cost::hook(
            &fleet,
            &format!(
                "case \"$*\" in *{record}*) echo >> {0}; [ $(wc -l < {0}) != {n} ] || {{ echo 'Connect timeout on endpoint URL' >&2; exit 255; }} ;; esac",
                count.display()
            ),
        );
        let out = fleet.cloud(&["stop", &channel, &key, "tool", "2", "a small fault"]);
        let reads = fs::read_to_string(&count).unwrap().lines().count();
        (out, reads)
    };
    let mut n = 1;
    loop {
        let (out, reads) = lost(n);
        assert_eq!(out.status.code(), Some(1), "read {n}: {out:?}");
        if reads < n {
            // No answer was lost, and the call passes over the stopped tree.
            lacks(
                &out,
                "since it has the tree of release 3. Release 3 was stopped at ",
            );
            break;
        }
        assert_eq!(fs::read(&head).unwrap(), before, "read {n}: {out:?}");
        n += 1;
    }
    assert!(n > 2, "{n} reads");
}

/// Release 3 does harm, a cure is on trial, and the kit is free for it. Rejects a host that begins with the harm meanwhile: one whose campaign held
/// as that release came, which has its files, and one that joins then. The cure reaches both, and a host that has the harm goes on with it until then.
#[test]
fn no_host_begins_with_a_release_that_does_harm() {
    let fleet = five();
    let hold = fleet.hold("two", 2);
    page_stands(&fleet, "harm", &["--stages", "h1"], 1..=1);
    (2..=5).for_each(|n| drop(fleet.pass(n)));
    fs::remove_dir_all(fleet.host.dir.join("channel/page/stood")).unwrap();
    lacks(
        &fleet.call("stop", &["page", "3", "it loses rows"]),
        "No way back from page release 3",
    );
    fleet.publish("lift", &["page"]);
    // It has passed its checks, its lay has waited for two hours, and the end of that wait brings nothing there. So the publisher ends it.
    fleet.pass(2);
    change(&fleet.host.dir.join("channel/hosts/h2.json"), |report| {
        report["campaigns"][0]["release"] = 3.into();
        let refusal = &mut report["directories"][0]["refusal"];
        (refusal["why"], refusal["since"]) =
            ("exit status: 1: a set is at work".into(), ago(120).into());
    });
    let mut call = fleet.host.command();
    let call = call.args(["fleet", &fleet.host.path("channel.json"), "--json"]);
    let said: Value = serde_json::from_slice(&call.output().unwrap().stdout).unwrap();
    let late = said["channels"][0]["late"].as_array().unwrap();
    let own = late.iter().find(|row| row["campaign"] == "two").unwrap();
    assert_eq!(own["kind"], "publisher", "{own}");
    fs::remove_file(hold).unwrap();
    let goes = |said: &str| {
        (0..2).for_each(|_| fleet.round());
        assert_eq!(fleet.page("two"), "second", "{said}");
        assert_eq!(fleet.page("three"), "harm", "{said}");
    };
    goes("no cure is on trial");
    let head = fleet.host.dir.join("channel/head.json");
    let aside = fleet.host.dir.join("aside");
    fs::rename(&head, &aside).unwrap();
    goes("the head does not read, and the last one that did names the harm");
    fs::rename(&aside, &head).unwrap();
    let said = fleet.pass(2);
    let why = "Release 3 does harm and nothing leads back from it, so this host takes a later one";
    assert!(said.contains(why), "{said}");
    let harm = fleet.host.dir.join("channel/page/releases/3.json");
    let harm = body(&harm)["release"]["digest"]
        .as_str()
        .unwrap()
        .to_owned();
    fleet.expect(&[[
        "h2",
        "two",
        super::owed::DAY,
        "page",
        &harm,
        super::owed::DAY,
    ]]);
    super::owed::is(
        &fleet.owed(true)["two"],
        "waiting",
        "release 3 does harm, and this host takes the next one",
    );
    let cure = fleet.draft("cure", "cure");
    fleet.ship_draft(&cure, &["--stages", "h1 / h4 / *", "--rest", "1"]);
    goes("the cure is at its first stage");
    fleet.age(1, 5);
    fleet.pass(1);
    assert!(fleet.advance().contains("page release 4 goes on to h4"));
    goes("the cure is at its second stage");
    assert_eq!([fleet.page("one"), fleet.page("four")], ["cure", "cure"]);
    fleet.age(4, 5);
    fleet.pass(4);
    assert!(fleet.advance().contains("page release 4 goes on to *"));
    fleet.round();
    assert_eq!([fleet.page("two"), fleet.page("three")], ["cure", "cure"]);
    // The cure is stopped, and each host goes back to what it ran ahead of it.
    fleet.publish("stop", &["page", "4", "it loses more"]);
    goes("the cure is stopped");
    fleet.publish("lift", &["page"]);
    goes("the kit is free for the next cure");
}

/// Another kit is frozen until an hour when the `stop` finds no way back. Rejects a freeze that loses that hour, one that ends the hold on the
/// harmful release with it, and a `lift` that says nothing of the harm.
#[test]
fn the_end_of_a_freeze_lets_no_release_out_that_does_harm_and_has_no_way_back() {
    let fleet = Fleet::new();
    let revision = "0".repeat(64);
    let other = fleet.tree("other", "echo release 1");
    fleet.publish("ship", &["other", "v1", &other, "says", "", &revision]);
    fleet.publish("sign", &["other"]);
    let head = fleet.host.dir.join("channel/head.json");
    let frozen = || body(&head)["frozen"].take();
    let run = "until 2099-01-01T00:00Z: a run of five days";
    fleet.publish("freeze", &[run, "other"]);
    let first = frozen();
    let out = fleet.call("stop", &["tool", "1", "it loses rows. All of them"]);
    lacks(&out, "no new host takes it, since the kit is frozen since ");
    let both = frozen();
    let mark = "tool 1";
    assert_eq!(
        (&both["kits"], &both["at"]),
        (&json!(["other", "tool", mark]), &first["at"])
    );
    let harm = "tool release 1 does harm: it loses rows; All of them";
    assert_eq!(both["why"], format!("{run}. {harm}"));
    let alone = || (frozen()["kits"].take(), frozen()["why"].take());
    // The hour of the other kit has come. Whoever ends that freeze hears what stays, and each later look too.
    for changes in [true, false] {
        let before = fs::read(&head).unwrap();
        let said = fleet.publish("lift", &[]);
        assert_eq!(said.contains("lifted, frozen since"), changes, "{said}");
        let ends =
            "No way back from tool release 1. `way-back` and the same `stop` lead each host back";
        assert!(said.contains(harm) && said.contains(ends), "{said}");
        assert_eq!(alone(), (json!(["tool", mark]), json!(harm)));
        assert_eq!(fs::read(&head).unwrap() == before, !changes);
        assert!(fleet.says().contains("No way back from tool release 1"));
    }
    // The publisher's copy is one step ahead of the channel, as a call that failed at its last write leaves it. The same call lays it.
    let before = fs::read(&head).unwrap();
    fleet.publish("freeze", &["a move", "other"]);
    let both = fs::read(&head).unwrap();
    fleet.publish("lift", &[]);
    assert_eq!(alone().0, json!(["tool", mark]));
    fs::write(&head, both).unwrap();
    assert!(fleet
        .publish("lift", &[])
        .contains("the kit stays frozen since"));
    assert_eq!(alone().0, json!(["tool", mark]));
    assert!(fs::read(&head).unwrap() != before);
    fleet.add(6, "channel.json");
    fleet.pass(6);
    assert_eq!(fleet.work(6, 1), "own x");
    // A freeze of another kit joins it, and its end by name leaves that one.
    let hour = "until 2099-01-01T00:00Z: a move";
    fleet.publish("freeze", &[hour, "other"]);
    assert_eq!(frozen()["why"], format!("{hour}. {harm}"));
    let out = fleet.call(
        "ship",
        &["tool", "v1", &other, "says", "--urgent", "at once"],
    );
    lacks(
        &out,
        "`lift` with the name tool first, and then ship this one",
    );
    // The harm stays known behind it, and the same call again changes nothing.
    for _ in 0..2 {
        let said = fleet.publish("lift", &["tool"]);
        let out =
            "No host whose store is 0.3.42 or later begins with tool release 1 until a cure stands";
        assert!(said.contains(out), "{said}");
        assert_eq!(
            alone(),
            (json!(["other", mark]), format!("{hour}. {harm}").into())
        );
        assert!(fleet.says().contains(out));
    }
    // So does one whose last write failed, and it lays what is left.
    let both = fs::read(&head).unwrap();
    for _ in 0..2 {
        fleet.publish("lift", &["other"]);
        assert_eq!(alone(), (json!([mark]), json!(harm)));
        fs::write(&head, &both).unwrap();
    }
    fleet.publish("lift", &["other"]);
    lacks(
        &fleet.call("lift", &["other"]),
        "other is not frozen by itself",
    );
    let said = fleet.says();
    assert!(!said.contains("FROZEN") && said.contains("not frozen. tool release 1 does harm: "));
    (0..2).for_each(|_| drop(fleet.pass(6)));
    assert_eq!(fleet.work(6, 1), "own x");
    // Behind a freeze of every kit a `lift` without a name leaves the harmful one alone.
    fleet.call("stop", &["tool", "1", "it loses rows"]);
    fleet.publish("freeze", &["a bad week"]);
    let out = fleet.call(
        "ship",
        &["other", "v1", &other, "says", "--urgent", "at once"],
    );
    lacks(
        &out,
        "`lift` that first, `freeze` tool again, and then ship this one",
    );
    lacks(&fleet.call("lift", &["tool"]), "every kit is frozen since ");
    fleet.publish("lift", &[]);
    assert_eq!(frozen()["kits"], json!(["tool", mark]));
}

/// Four kits do harm at once, each with a long reason, so the reasons together are longer than the head keeps. Rejects a `lift` that frees the kit
/// whose reason was cut.
#[test]
fn a_reason_that_was_cut_frees_no_harmful_release() {
    let fleet = Fleet { host: Host::bare() };
    let kits = ["kit-a", "kit-b", "kit-c", "kit-d"];
    for kit in kits {
        let tree = fleet.tree(kit, "echo release 1");
        fleet.publish("ship", &[kit, "v1", &tree, "says"]);
    }
    fleet.publish("sign", &kits);
    for kit in kits {
        let why = format!("{kit} {}", "loses rows ".repeat(18));
        lacks(
            &fleet.call("stop", &[kit, "1", &why]),
            "no new host takes it",
        );
    }
    let mut left: Vec<_> = kits
        .iter()
        .flat_map(|kit| [kit.to_string(), format!("{kit} 1")])
        .collect();
    left.sort();
    for _ in 0..2 {
        let said = fleet.publish("lift", &[]);
        assert!(said.contains("No way back from kit-a release 1, kit-b release 1, kit-c release 1, kit-d release 1"), "{said}");
        let frozen = body(&fleet.host.dir.join("channel/head.json"))["frozen"].take();
        assert_eq!(frozen["kits"], json!(left));
        assert!(frozen["why"].as_str().unwrap().len() <= 500);
    }
    // A hand that frees one of them for its cure leaves the others and each mark.
    fleet.publish("lift", &["kit-b"]);
    left.retain(|kit| kit != "kit-b");
    fleet.publish("lift", &[]);
    let frozen = body(&fleet.host.dir.join("channel/head.json"))["frozen"].take();
    assert_eq!(frozen["kits"], json!(left));
}

/// Once `way-back` wrote the word, the same `stop` goes through. Rejects a freeze that a `lift` cannot end then without the name.
#[test]
fn a_cure_that_ends_leaves_the_harm_frozen_and_one_that_stands_ends_it() {
    let fleet = Fleet::new();
    let head = fleet.host.dir.join("channel/head.json");
    let kits = || body(&head)["frozen"]["kits"].take();
    let cure = |text: &str| {
        let tree = fleet.tree(text, &format!("echo release {text}"));
        fleet.publish("ship", &["tool", "v1", &tree, "says", "--stages", "h1 / *"]);
    };
    let tried = || {
        fleet.pass(1);
        fleet.work(1, 5);
        fleet.pass(1);
        fleet.advance()
    };
    // The cure has passed at its first host as the harm is found. It goes on, and no hand has to end the freeze.
    cure("two");
    fleet.pass(1);
    fleet.work(1, 5);
    fleet.pass(1);
    let out = fleet.call("stop", &["tool", "1", "it loses rows"]);
    lacks(
        &out,
        ". Release 2 is on trial and goes on by itself once it has passed there.",
    );
    assert_eq!(kits(), json!(["tool", "tool 1"]));
    assert!(fleet.says().contains("it has passed there and goes on"));
    let said = fleet.advance();
    let goes = "tool release 2 goes on to *";
    let free = "tool is free for its cure. not frozen. tool release 1 does harm: it loses rows. No host whose store is 0.3.42 or later begins with tool release 1";
    assert!(said.contains(goes) && said.contains(free), "{said}");
    assert_eq!(kits(), json!(["tool 1"]));
    // Nobody has to stop the harmful release once more where the cure is stopped.
    let said = fleet.publish("stop", &["tool", "2", "it loses more"]);
    assert!(said.contains("The kit is frozen since"), "{said}");
    assert_eq!(kits(), json!(["tool", "tool 1"]));
    // A freeze of the kit by a hand holds the cure, on each side of the `stop`, until its hour or its `lift`.
    let said = fleet.publish("lift", &["tool"]);
    assert!(
        said.contains("Where that cure is stopped, the kit is frozen again"),
        "{said}"
    );
    cure("three");
    let n = state(&fleet.row("channel", "tool")).1[0];
    for first in [true, false] {
        if first {
            fleet.publish("freeze", &["a move", "tool"]);
            fleet.call("stop", &["tool", "1", "it loses rows"]);
        } else {
            fleet.call("stop", &["tool", "1", "it loses rows"]);
            fleet.publish("freeze", &["a move", "tool"]);
        }
        assert_eq!(kits(), json!(["tool", "tool 1 +"]));
        let out = fleet.call("stop", &["tool", "1", "it loses rows"]);
        lacks(
            &out,
            &format!(". The freeze holds up release {n}, which is on trial."),
        );
        assert_eq!(kits(), json!(["tool", "tool 1 +"]));
        if first {
            // Under the freeze the host of the trial does not get it, and the line on that names the call.
            fleet.publish("lift", &[]);
            fleet.pass(1);
            let said = fleet.advance();
            assert!(
                said.contains("waits at h1: ") && said.contains(". The kit is frozen since"),
                "{said}"
            );
            fleet.publish("lift", &["tool"]);
            (0..2).for_each(|_| drop(fleet.pass(1)));
            assert_eq!(fleet.work(1, 5), "release three");
            fleet.pass(1);
        }
    }
    let said = fleet.advance();
    let waits = format!("tool release {n} waits: it is frozen since");
    let call = "`lift` with the name tool lets a cure go on";
    assert!(said.contains(&waits) && said.contains(call), "{said}");
    let said = fleet.says();
    assert!(said.contains(call) && !said.contains("goes on\n"), "{said}");
    fleet.publish("lift", &[]);
    assert_eq!(kits(), json!(["tool", "tool 1"]));
    assert!(fleet.advance().contains("goes on to *"));
    fleet.publish("stop", &["tool", &n.to_string(), "it loses more"]);
    // The next one fails by itself.
    fleet.publish("lift", &["tool"]);
    let tree = fleet.tree("bad", "[ \"$1\" != x ]; exit 1");
    fleet.call("ship", &["tool", "v1", &tree, "says", "--stages", "h1 / *"]);
    let said = tried();
    assert!(
        said.contains("is stopped: ") && said.contains("tool is frozen since"),
        "{said}"
    );
    assert_eq!(kits(), json!(["tool", "tool 1"]));
    fleet.add(6, "channel.json");
    fleet.pass(6);
    assert_eq!(fleet.work(6, 1), "own x");
    // One of two cures ends, and the other goes on.
    fleet.publish("lift", &["tool"]);
    cure("four");
    cure("five");
    let trials = state(&fleet.row("channel", "tool")).1;
    let said = fleet.publish("stop", &["tool", &trials[0].to_string(), "a wrong one"]);
    assert!(!said.contains("frozen since"), "{said}");
    assert!(tried().contains("goes on to "));
    fleet.pass(6);
    assert_eq!(fleet.work(6, 5), "release five");
    fleet.pass(6);
    fleet.settle();
    assert_eq!(kits(), json!(null));
    let said = fleet.says();
    assert!(!said.contains("does harm"), "{said}");
}

/// Rejects a call for a kit of one channel that ends at 1 for the other one, and one that says nothing of a kit that is in neither.
#[test]
fn a_freeze_of_a_kit_in_one_channel_is_no_fault_of_the_other() {
    let two = Two::new(0);
    let (host, key) = (&two.fleet.host, two.fleet.host.path("key"));
    let other = host.path("other.json");
    let tree = two.fleet.tree("own", "echo release own");
    host.ok(&[
        "ship",
        &other,
        &key,
        "own",
        "v1",
        &tree,
        "says",
        "",
        &"0".repeat(64),
    ]);
    host.ok(&["sign", &other, &key, "own"]);
    let frozen = |name: &str| body(&host.dir.join(name).join("head.json"))["frozen"].take();
    for (word, words) in [("freeze", vec!["a doubt", "own"]), ("lift", vec!["own"])] {
        let said = host.ok(&[&[word, &two.files, &key][..], &words].concat());
        assert!(said.contains("its head names no kit own"), "{said}");
        assert_eq!(frozen("other")["kits"].is_null(), word == "lift");
        assert_eq!(frozen("channel"), json!(null));
    }
    let mut call = host.command();
    let out = call
        .args(["freeze", &two.files, &key, "a doubt", "owm"])
        .output();
    lacks(&out.unwrap(), "its head names no kit owm");
}

/// Rejects a freeze that outlasts the harm which it stood for, and an end of that harm which takes the freeze of a hand with it.
#[test]
fn a_harm_that_has_ended_holds_no_freeze() {
    for hand in [false, true] {
        let fleet = Fleet::new();
        fleet.stand(&fleet.tree("b", "echo release b"));
        fs::remove_dir_all(fleet.host.dir.join("channel/tool/stood")).unwrap();
        lacks(
            &fleet.call("stop", &["tool", "2", "it loses rows"]),
            "`way-back` writes that word",
        );
        if hand {
            fleet.publish("freeze", &["a move", "tool"]);
        }
        let [channel, key] = ["channel.json", "key"].map(|file| fleet.host.path(file));
        fleet
            .host
            .ok(&["way-back", &channel, &key, "the log of advance", "tool=1"]);
        let said = fleet.publish("stop", &["tool", "2", "it loses rows"]);
        assert_eq!(said.contains("The kit is frozen since"), hand, "{said}");
        let frozen = body(&fleet.host.dir.join("channel/head.json"))["frozen"].take();
        assert_eq!(
            frozen["kits"],
            if hand { json!(["tool"]) } else { json!(null) }
        );
        let said = fleet.publish("lift", &[]);
        assert_eq!(said.contains("lifted, "), hand, "{said}");
        assert!(!said.contains("stays"), "{said}");
        assert!(body(&fleet.host.dir.join("channel/head.json"))["frozen"].is_null());
    }
}

/// Tree a stood and was stopped on a later trial, and ten more trials were stopped behind it. The head keeps the last nine. Rejects a stop that
/// leads to the tree whose stop the head has dropped, also where a later release stood in between.
#[test]
fn a_stop_that_the_head_has_dropped_counts_too() {
    let passed = &[
        "Release 2 is passed over, since it has the tree of release 4. Release 4 was stopped at ",
    ];
    for later in [false, true] {
        let fleet = Fleet::new();
        let [a, b] =
            ["a", "b"].map(|name| fleet.tree(name, &format!("echo release {name} \"$@\"")));
        [&a, &b].iter().for_each(|tree| fleet.stand(tree));
        fleet.try_and_stop(&a, "4");
        for n in 0..10 {
            let tree = fleet.tree(&format!("try-{n}"), &format!("echo release try-{n}"));
            fleet.publish("ship", &["tool", "v1", &tree, "says", "--stages", "h1 / *"]);
            fleet.publish("stop", &["tool", "a try that failed"]);
        }
        let row = fleet.row("channel", "tool");
        assert!(
            row["stops"]
                .as_array()
                .unwrap()
                .iter()
                .all(|stop| stop["of"] != 4),
            "{row}"
        );
        if later {
            fleet.stand(&fleet.tree("c", "echo release c \"$@\""));
            let n = state(&fleet.row("channel", "tool")).0.to_string();
            fleet.ends(&n, "b", &[]);
            fleet.ends("3", "1", passed);
            continue;
        }
        // The record of that stop does not read for a moment. A call that goes on without it leads to the stopped tree.
        let releases = fleet.host.dir.join("channel/tool/releases");
        let own = "release 3 again, behind release 4";
        let all = fs::read_dir(&releases).unwrap().flatten();
        let mut all = all.map(|file| file.path());
        let record = all.find(|file| body(file)["from"] == own).unwrap();
        let (before, mode) = (
            fleet.row("channel", "tool"),
            fs::metadata(&record).unwrap().permissions(),
        );
        fs::set_permissions(&record, Permissions::from_mode(0o000)).unwrap();
        let out = fleet.call("stop", &["tool", "3", "it loses rows"]);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        assert_eq!(fleet.row("channel", "tool"), before);
        fs::set_permissions(&record, mode).unwrap();
        fleet.ends("3", "1", passed);
    }
}

/// Tree a stood and was stopped for a fault that showed late. It went out again and stood. Rejects a stop that leads there and does not say so.
#[test]
fn a_stop_says_that_its_way_back_was_stopped_once_behind_its_last_stage() {
    let fleet = Fleet::new();
    let [a, b] = ["a", "b"].map(|name| fleet.tree(name, &format!("echo release {name} \"$@\"")));
    fleet.stand(&a);
    fleet.publish(
        "stop",
        &["tool", "2", "it loses rows at the end of the month"],
    );
    fleet.round();
    fleet.stand(&a);
    fleet.stand(&b);
    let n = state(&fleet.row("channel", "tool")).0.to_string();
    fleet.ends(&n, "a", &["has the tree of release 2, was shipped behind the stop of that and stood. Release 2 was stopped at ",
        "it loses rows at the end of the month"]);
}

/// The stop reached the first channel alone, for a cause outside of the tree, and the same tree went out there once more ahead of the next
/// `advance`. Rejects an `advance` that carries the stop to the second channel with a time of its own, by which the next one ends that shipment.
#[test]
fn a_tree_that_went_out_again_behind_its_stop_outlives_the_stop_in_the_other_channel() {
    for stood in [false, true] {
        let two = Two::new(0);
        let tree = two.fleet.tree("new", "echo release new");
        two.ship(&two.files, &tree, &["--urgent", "made"]);
        two.settle(&two.files, &[1, 2]);
        let [first, key] = ["channel.json", "key"].map(|name| two.fleet.host.path(name));
        let n = two.states()[0].0.to_string();
        two.fleet
            .host
            .ok(&["stop", &first, &key, "tool", &n, "a full disk"]);
        let at = |name: &str| two.fleet.row(name, "tool")["back"]["at"].take();
        let stopped = at("channel");
        two.fleet.pass(1);
        two.ship(&first, &tree, &["--urgent", "the disk has room again"]);
        two.fleet.pass(1);
        if stood {
            two.fleet.work(1, 5);
            two.fleet.pass(1);
        }
        let advance = || two.fleet.host.ok(&["advance", &two.files, &key]);
        assert!(advance().contains("It ended first in "));
        assert_eq!(at("other"), stopped);
        for _ in 0..3 {
            let said = advance();
            assert!(
                !said.contains("stopped, which stood") && !said.contains("release 5 is stopped"),
                "{said}"
            );
            [1, 2].iter().for_each(|n| drop(two.fleet.pass(*n)));
        }
        assert_eq!(
            [1, 2].map(|n| two.fleet.work(n, 1)),
            ["release new", "release first"]
        );
    }
}

/// Host 5 rests with the stopped release while two later ones stand in turn. Rejects a word that forgets what the word ahead of it kept.
#[test]
fn a_host_that_rests_stays_in_the_list_behind_two_later_releases_that_stand() {
    let fleet = five();
    let round = || (1..=4).for_each(|n| drop(fleet.pass(n)));
    fleet.publish("stop", &["page", "2", "a wrong page"]);
    (0..2).for_each(|_| round());
    for text in ["third", "fourth"] {
        page_stands(&fleet, text, &["--stages", "h1"], 1..=1);
        (0..2).for_each(|_| round());
        let said = fleet.advance();
        assert!(
            said.contains("page release 2 is stopped, and these hosts had it")
                && said.contains("h5"),
            "{said}"
        );
    }
}

/// Rejects a stop that ends nothing where the channel lost the tree ahead, although an earlier one is there.
#[test]
fn a_stop_passes_over_a_release_whose_tree_is_gone() {
    let fleet = Fleet::new();
    let [a, b] = ["a", "b"].map(|name| fleet.tree(name, &format!("echo release {name} \"$@\"")));
    [&a, &b].iter().for_each(|tree| fleet.stand(tree));
    let [channel, key] = ["channel.json", "key"].map(|file| fleet.host.path(file));
    fleet.host.ok(&[
        "withdraw",
        &channel,
        &key,
        "tool",
        "2",
        "it has a private word",
    ]);
    fleet.ends(
        "3",
        "1",
        &["Release 2 is passed over, since the channel has its tree no more"],
    );
}

/// An earlier build shipped one tree to one host and then to all, stopped that one, and left no word. Rejects a list that calls the first number
/// sound, and a word that leads there.
#[test]
fn way_back_refuses_a_tree_that_was_stopped_under_another_number() {
    let fleet = Fleet::new();
    let [harm, good] =
        ["harm", "good"].map(|name| fleet.tree(name, &format!("echo release {name} \"$@\"")));
    fleet.publish("ship", &["tool", "v1", &harm, "says", "--stages", "h1 / *"]);
    fleet.publish(
        "ship",
        &["tool", "v1", &harm, "says", "--urgent", "at once"],
    );
    fleet.round();
    fleet.publish("stop", &["tool", "3", "it loses rows"]);
    fleet.round();
    fleet.stand(&good);
    fs::remove_dir_all(fleet.host.dir.join("channel/tool/stood")).unwrap();
    let list = fleet
        .host
        .ok(&["way-back", &fleet.host.path("channel.json")]);
    let line = |n: u32| {
        let start = format!("  release {n} of ");
        let line = list.lines().find(|line| line.starts_with(&start));
        line.unwrap_or_else(|| panic!("{n}: {list}")).to_owned()
    };
    assert!(
        line(2).ends_with("no `stop` leads there: it has the tree of release 3, which was stopped"),
        "{list}"
    );
    assert!(
        line(3).ends_with("no `stop` leads there: it was stopped"),
        "{list}"
    );
    let out = fleet.call("way-back", &["the log of advance", "tool=2"]);
    lacks(&out, "it has the tree of release 3, which was stopped");
    passes(&fleet.call("way-back", &["the log of advance", "tool=1"]));
    fleet.ends("5", "1", &[]);
}

fn passes(out: &Output) {
    assert!(out.status.success(), "{out:?}");
}

/// The campaign two holds and keeps release 2, which loses rows. Two later releases stand since, and the first of them was stopped. Rejects an
/// `advance` or a `fleet` that names it no more.
#[test]
fn a_campaign_that_keeps_a_stopped_release_stays_in_the_list_behind_each_later_one() {
    let fleet = five();
    let hold = fleet.hold("two", 2);
    fleet.publish("stop", &["page", "2", "it loses rows"]);
    let named = |when: &str| {
        (0..2).for_each(|_| (1..=2).for_each(|n| drop(fleet.pass(n))));
        assert_eq!(fleet.page("two"), "second", "{when}");
        for said in [fleet.advance(), fleet.says()] {
            assert!(
                said.contains("h2: two/page keeps release 2. Release 2 was stopped at "),
                "{when}: {said}"
            );
        }
    };
    named("behind its stop");
    page_stands(&fleet, "fourth", &["--stages", "h1"], 1..=1);
    named("behind release 4");
    fleet.publish("stop", &["page", "4", "it is slow"]);
    named("behind the stop of release 4");
    page_stands(&fleet, "sixth", &["--stages", "h1"], 1..=1);
    named("behind release 6");
    fs::remove_file(hold).unwrap();
    (0..3).for_each(|_| drop(fleet.pass(2)));
    assert_eq!(fleet.page("two"), "sixth");
    let said = fleet.advance();
    assert!(!said.contains("two/page"), "{said}");
}

/// The campaign two took release 5 straight behind release 2, which was stopped meanwhile. Rejects a `stop` of release 5 that says nothing of
/// where that campaign goes first, also under a freeze, where it stays there.
#[test]
fn a_stop_names_a_host_that_goes_back_to_a_release_of_its_own_which_was_stopped() {
    let fleet = five();
    let hold = fleet.hold("two", 2);
    fleet.publish("stop", &["page", "2", "it loses rows"]);
    (0..2).for_each(|_| (1..=2).for_each(|n| drop(fleet.pass(n))));
    for text in ["fourth", "fifth"] {
        page_stands(&fleet, text, &["--stages", "h1"], 1..=1);
    }
    fs::remove_file(hold).unwrap();
    (0..3).for_each(|_| drop(fleet.pass(2)));
    assert_eq!(fleet.page("two"), "fifth");
    fleet.advance();
    let said = fleet.publish("stop", &["page", "5", "a small fault"]);
    let line = "h2: two/page goes back to release 2 first, which it ran ahead of release 5. Release 2 was stopped at ";
    assert!(
        said.contains(line)
            && said.contains("It takes release 4 behind that, and a freeze keeps it there"),
        "{said}"
    );
    assert!(!said.contains("h1: one/page"), "{said}");
    fleet.publish("freeze", &["a bad day"]);
    (0..3).for_each(|_| (1..=2).for_each(|n| drop(fleet.pass(n))));
    assert_eq!(
        ["one", "two"].map(|name| fleet.page(name)),
        ["fourth", "second"]
    );
    let said = fleet.advance();
    assert!(
        said.contains("h2: two/page keeps release 2. Release 2 was stopped at "),
        "{said}"
    );
    fleet.publish("lift", &[]);
    (0..2).for_each(|_| drop(fleet.pass(2)));
    assert_eq!(fleet.page("two"), "fourth");
}

impl Fleet {
    /// The campaign NAME at host N says that nothing is laid. The answer is that file.
    fn hold(&self, name: &str, n: u32) -> PathBuf {
        let words = self.host.dir.join(format!("said/{name}"));
        directory(&words).unwrap();
        let place = self.host.dir.join(format!("store-{n}/words"));
        std::os::unix::fs::symlink(self.host.dir.join("said"), place).unwrap();
        let file = words.join("KIT-STORE-HOLD");
        fs::write(&file, "").unwrap();
        file
    }
}

/// Release 3 stands in the first channel and release 4 in the second one, with one tree. The stop reached the first channel alone, since its caller
/// ended there. Rejects an `advance` that lets it run on in the second channel, or says nothing of it.
#[test]
fn a_stop_that_reached_one_channel_alone_ends_the_release_in_the_other_one_too() {
    let two = Two::new(1);
    let tree = two.fleet.tree("new", "echo release new");
    let all = |act: &str| {
        let key = two.fleet.host.path("key");
        two.fleet.host.ok(&[act, &two.files, &key])
    };
    two.ship(&two.files, &tree, &["--urgent", "made"]);
    two.settle(&two.files, &[1, 2]);
    let [first, second] = two.states().map(|state| state.0);
    assert_ne!(first, second);
    let one = two.fleet.host.path("channel.json");
    let key = two.fleet.host.path("key");
    two.fleet.host.ok(&[
        "stop",
        &one,
        &key,
        "tool",
        &first.to_string(),
        "it loses rows",
    ]);
    assert_eq!(two.states()[1].0, second);
    let said = two.fleet.host.ok(&["fleet", &two.files]);
    let line = format!("tool release {second} stands here, and a `stop` ended its tree in ");
    assert!(
        said.contains(&line) && said.contains("The next `advance` ends it here too"),
        "{said}"
    );
    let said = all("advance");
    let line = format!("other: tool release {second} is stopped, which stood. Release {}, which stood ahead of it, is in force again", second - 1);
    assert!(
        said.contains(&line) && said.contains("It ended first in "),
        "{said}"
    );
    let why = |name: &str| two.fleet.row(name, "tool")["back"]["why"].take();
    assert_eq!(
        [why("channel"), why("other")],
        ["after it stood: it loses rows"; 2]
    );
    [1, 2].iter().for_each(|n| drop(two.fleet.pass(*n)));
    assert_eq!(
        [1, 2].map(|n| two.fleet.work(n, 1)),
        ["release first", "release own-0"]
    );
    let now = two.states();
    assert!(!all("advance").contains("stopped, which stood"));
    // The cure lies outside of the tree, and the same tree goes out once more. That stop says nothing of it.
    let other = two.fleet.host.path("other.json");
    two.ship(&other, &tree, &["--urgent", "made"]);
    two.settle(&other, &[2]);
    all("advance");
    let last = two.states();
    assert!(last[1].0 > now[1].0 && last[0] == now[0], "{last:?}");
    assert!(!two
        .fleet
        .host
        .ok(&["fleet", &two.files])
        .contains("ended its tree"));
}

/// Nothing sound stood ahead of the release in the second channel. Rejects an `advance` that freezes the kit there, since it would take each `lift`
/// back within minutes, and one that says nothing.
#[test]
fn advance_names_a_release_with_no_way_back_and_leaves_the_freeze_to_a_stop() {
    let (fleet, files) = gate::two_channels();
    let two = Two { fleet, files };
    let [channel, other, key] =
        ["channel.json", "other.json", "key"].map(|name| two.fleet.host.path(name));
    let [one, tree] =
        ["one", "new"].map(|name| two.fleet.tree(name, &format!("echo release {name}")));
    two.ship(&channel, &one, &["--urgent", "made"]);
    two.settle(&channel, &[1]);
    two.ship(&two.files, &tree, &["--urgent", "made"]);
    two.settle(&two.files, &[1, 2]);
    fs::remove_dir_all(two.fleet.host.dir.join("other/tool/stood")).unwrap();
    let [first, second] = two.states().map(|state| state.0.to_string());
    two.fleet
        .host
        .ok(&["stop", &channel, &key, "tool", &first, "it loses rows"]);
    let line = format!("tool release {second} stands here, and a `stop` ended its tree in ");
    let next = format!("So `advance` leaves it. `stop` with the file of this channel alone and the number {second} keeps it from each new host");
    for _ in 0..2 {
        let advance = two.fleet.host.ok(&["advance", &two.files, &key]);
        for said in [advance, two.fleet.host.ok(&["fleet", &two.files])] {
            assert!(said.contains(&line) && said.contains(&next), "{said}");
        }
        assert!(body(&two.fleet.host.dir.join("other/head.json"))["frozen"].is_null());
    }
    let out = two
        .fleet
        .host
        .command()
        .args(["stop", &other, &key, "tool", &second, "it loses rows"])
        .output()
        .unwrap();
    lacks(&out, "no new host takes it, since the kit is frozen since ");
}

/// One report is a pipe that nobody writes, as with a channel that hangs. Rejects a `stop` that says nothing until each report is read, and one that
/// lets another call of the publisher wait for that.
#[test]
fn a_stop_says_that_it_is_in_force_ahead_of_the_reports() {
    use std::io::BufRead;
    let fleet = Fleet::new();
    fleet.ship(2, "*");
    fleet.settle();
    let report = fleet.host.dir.join("channel/hosts/h5.json");
    let last = fs::read(&report).unwrap();
    fs::remove_file(&report).unwrap();
    assert!(Command::new("mkfifo")
        .arg(&report)
        .status()
        .unwrap()
        .success());
    let [channel, key] = ["channel.json", "key"].map(|name| fleet.host.path(name));
    let mut call = fleet.host.command();
    call.args(["stop", &channel, &key, "tool", "2", "it loses rows"]);
    let mut call = call.stdout(Stdio::piped()).spawn().unwrap();
    let mut said = std::io::BufReader::new(call.stdout.take().unwrap());
    let (tell, told) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || {
        let mut line = String::new();
        said.read_line(&mut line).unwrap();
        let _ = tell.send(line);
        // The rest has a reader until the call ends.
        let _ = std::io::copy(&mut said, &mut std::io::sink());
    });
    let line = told.recv_timeout(Duration::from_secs(20));
    let mut freeze = fleet.host.command();
    freeze
        .args(["freeze", &channel, &key, "a bad day"])
        .stdout(Stdio::null());
    let mut freeze = freeze.spawn().unwrap();
    let ended = (0..2000).any(|_| {
        std::thread::sleep(Duration::from_millis(10));
        freeze.try_wait().unwrap().is_some()
    });
    let waits = call.try_wait().unwrap().is_none();
    // From here on the call ends, whatever it did: a second read finds a file.
    let mut pipe = fs::File::options().write(true).open(&report).unwrap();
    let file = fleet.host.dir.join("report");
    fs::write(&file, &last).unwrap();
    fs::rename(&file, &report).unwrap();
    pipe.write_all(&last).unwrap();
    drop(pipe);
    assert!(call.wait().unwrap().success() && freeze.wait().unwrap().success());
    reader.join().unwrap();
    let line = line.expect("the call says nothing while a report hangs");
    assert!(
        line.contains("tool release 2 is stopped, which stood"),
        "{line}"
    );
    assert!(waits && ended, "the freeze waits for a report");
}

/// Rejects a release that comes to stand without its word, since a later stop then leads nowhere, and an `advance` that is silent about it.
#[test]
fn a_release_stands_once_its_word_is_written() {
    let fleet = Fleet::new();
    let place = fleet.host.dir.join("channel/tool/stood");
    fleet.ship(2, "*");
    fleet.round();
    (1..=5).for_each(|n| drop(fleet.work(n, 5)));
    fleet.round();
    let _ = fs::remove_dir_all(&place);
    fs::write(&place, "").unwrap();
    let out = fleet.call("advance", &[]);
    assert!(!out.status.success(), "{out:?}");
    assert!(text(&out.stderr).contains("stood"), "{out:?}");
    assert_eq!(state(&fleet.row("channel", "tool")), (1, vec![2]));
    fs::remove_file(&place).unwrap();
    assert!(fleet.advance().contains("stands"));
    fleet.publish("stop", &["tool", "2", "it loses rows"]);
}

/// Rejects a word of this key that lies at another place than it was signed for: from another channel, or one that leads to a later release.
#[test]
fn a_word_counts_for_its_own_channel_and_leads_back_alone() {
    let fleet = Fleet::new();
    for n in [2, 3] {
        fleet.ship(n, "*");
        fleet.settle();
    }
    let file = fleet.host.dir.join("channel/tool/stood/3.json");
    let kept = fs::read(&file).unwrap();
    let head = || fleet.row("channel", "tool");
    let before = head();
    for (field, value) in [
        ("source", json!("another")),
        ("ahead", before["stands"].clone()),
    ] {
        let mut word: Value = body(&file);
        word[field] = value;
        sign_at(&fleet.host, "channel/tool/stood/3.json", &word);
        lacks(
            &fleet.call("stop", &["tool", "3", "a doubt"]),
            "no word by this key on what stood ahead of it",
        );
        assert_eq!(head(), before, "{field}");
        fs::write(&file, &kept).unwrap();
    }
    // The first call froze the kit, and the one that goes through ends that.
    let said = fleet.publish("stop", &["tool", "3", "a doubt"]);
    assert!(!said.contains("frozen"), "{said}");
    assert!(body(&fleet.host.dir.join("channel/head.json"))["frozen"].is_null());
}

/// Rejects a stop of a trial that a reason of the caller turns into one of a release that stood, and a `way-back` that goes beside another call of
/// the publisher.
#[test]
fn a_reason_makes_no_trial_a_release_that_stood_and_a_way_back_waits_for_its_turn() {
    let fleet = Fleet::new();
    fleet.ship(2, "*");
    fleet.settle();
    fleet.ship(3, "*");
    fleet.publish("stop", &["tool", "3", "after it stood: it loses rows"]);
    assert_eq!(fleet.row("channel", "tool")["back"]["why"], "it loses rows");
    fs::remove_dir_all(fleet.host.dir.join("channel/tool/stood")).unwrap();
    let key = fs::File::open(fleet.host.path("key")).unwrap();
    key.lock().unwrap();
    let [channel, file] = ["channel.json", "key"].map(|name| fleet.host.path(name));
    let mut call = fleet.host.command();
    call.args(["way-back", &channel, &file, "the log", "tool=1"])
        .stdout(Stdio::null());
    let mut call = call.spawn().unwrap();
    std::thread::sleep(Duration::from_millis(400));
    assert!(call.try_wait().unwrap().is_none());
    drop(key);
    assert!(call.wait().unwrap().success());
}

impl Fleet {
    /// Release 2 has the tree HARM and stands, and nothing says what stood ahead of it, as at each release of an earlier publisher.
    fn harmful(&self) -> String {
        let harm = self.tree("harm", "echo release harm \"$@\"");
        self.stand(&harm);
        fs::remove_dir_all(self.host.dir.join("channel/tool/stood")).unwrap();
        harm
    }

    fn harm(&self) -> Output {
        let out = self.call("stop", &["tool", "2", "it loses rows"]);
        lacks(&out, "release 2 goes on at each host that has it");
        out
    }

    fn frozen(&self) -> Value {
        body(&self.host.dir.join("channel/head.json"))["frozen"]["kits"].take()
    }
}

/// The cure of a release that did harm stands, and a small fault ends it. Rejects a `stop` that leads every host back to the harm with status 0,
/// by each road on which the cure can have come, and an `advance` that says nothing of a host that keeps the harm.
#[test]
fn a_stop_of_a_cure_leads_to_no_release_that_did_harm() {
    for road in ["stages", "urgent", "ahead of the stop"] {
        let fleet = Fleet::new();
        fleet.harmful();
        let cure = fleet.tree("cure", "echo release cure \"$@\"");
        let ship = |more: &[&str]| {
            fleet.publish("ship", &[&["tool", "v1", &cure, "says"][..], more].concat())
        };
        let tried = || {
            fleet.pass(1);
            fleet.work(1, 5);
            fleet.pass(1);
        };
        if road == "ahead of the stop" {
            ship(&["--stages", "h1 / *"]);
            tried();
            fleet.harm();
        } else {
            fleet.harm();
            fleet.publish("lift", &["tool"]);
            match road {
                "urgent" => ship(&["--urgent", "it loses rows"]),
                _ => ship(&["--stages", "h1 / *"]),
            };
            tried();
        }
        if road != "urgent" {
            assert!(fleet.advance().contains("goes on to *"));
        }
        fleet.settle();
        assert_eq!(fleet.frozen(), json!(null));
        // The harm ran at each host, and the word on the cure keeps it.
        let out = fleet.call("stop", &["tool", "3", "it prints a line twice"]);
        lacks(&out, "Release 2 is passed over. Release 2 was stopped at ");
        lacks(&out, "it loses rows");
        lacks(&out, "no new host takes it, since the kit is frozen since ");
        assert_eq!(fleet.frozen(), json!(["tool", "tool 3"]), "{road}");
        (0..2).for_each(|_| fleet.round());
        (1..=5).for_each(|n| assert_eq!(fleet.work(n, 1), "release cure x", "{road}: h{n}"));
        // The release ahead of the harm is a way back, once a hand has said that it stood there.
        let channel = fleet.host.path("channel.json");
        let said = fleet.host.ok(&["way-back", &channel]);
        let lack = "tool release 3 stands, and the channel has no word on what stood ahead of release 2, which a `stop` passes over";
        assert!(said.contains(lack), "{said}");
        lacks(
            &fleet.call("way-back", &["the log of advance", "tool=2"]),
            "release 2 stood, so an earlier one stood ahead of it",
        );
        passes(&fleet.call("way-back", &["the log of advance", "tool=1"]));
        passes(&fleet.call("stop", &["tool", "3", "it prints a line twice"]));
        assert_eq!(fleet.frozen(), json!(null));
        fleet.round();
        (1..=5).for_each(|n| assert_eq!(fleet.work(n, 1), "release 1 x", "{road}: h{n}"));
    }
}

/// A campaign holds as the cure comes, so it stays with the harm. Rejects an `advance` that does not name it.
#[test]
fn a_host_that_keeps_the_harm_behind_its_cure_is_named() {
    let fleet = five();
    page_stands(&fleet, "harm", &["--urgent", "made"], 1..=5);
    fs::remove_dir_all(fleet.host.dir.join("channel/page/stood")).unwrap();
    let harm = fleet.row("channel", "page")["stands"]["generation"].to_string();
    lacks(
        &fleet.call("stop", &["page", &harm, "it loses rows"]),
        "No way back from page release",
    );
    fleet.hold("two", 2);
    fleet.publish("lift", &["page"]);
    page_stands(&fleet, "cure", &["--stages", "h1"], 1..=1);
    fleet.pass(2);
    let said = fleet.advance();
    let line = format!("two/page keeps release {harm}. Release {harm} was stopped at ");
    assert!(
        said.contains(&line) && said.contains("it loses rows"),
        "{said}"
    );
}

/// The release on trial has the very tree that a hand stopped. Rejects a trial that frees the kit as if it were the cure, and stands.
#[test]
fn the_tree_that_does_harm_is_no_cure_of_itself() {
    let fleet = Fleet::new();
    let harm = fleet.harmful();
    let zero = "0".repeat(64);
    fleet.publish(
        "ship",
        &["tool", "v1", &harm, "says", "", &zero, "--stages", "h1 / *"],
    );
    fleet.round();
    lacks(
        &fleet.harm(),
        "Release 3, which was on trial with the same tree, is stopped too",
    );
    for _ in 0..2 {
        fleet.round();
        (1..=5).for_each(|n| drop(fleet.work(n, 5)));
        fleet.round();
        let said = fleet.advance();
        assert!(
            !said.contains("stands") && !said.contains("free for its cure"),
            "{said}"
        );
    }
    assert_eq!(state(&fleet.row("channel", "tool")), (2, vec![]));
    assert_eq!(fleet.frozen(), json!(["tool", "tool 2"]));
    // A hand gives it to the gate again. That one gives its word at once, also while the kit is frozen.
    let place = fleet.hand_in("tool", &harm, "says", &["--stages", "h1 / *"]);
    fleet.gate();
    super::gate::ended(
        &place,
        "refused",
        "This is the tree of release 2, so it is no cure of that",
    );
    // The hand that frees the kit for a cure sends it again.
    fleet.publish("lift", &["tool"]);
    let one = "1".repeat(64);
    let [channel, key] = ["channel.json", "key"].map(|name| fleet.host.path(name));
    let urgent = [
        "ship", &channel, &key, "tool", "v1", &harm, "says", "", &one, "--urgent", "the cure",
    ];
    // Two sessions look at no text that this call would refuse behind them.
    let out = fleet.author(&urgent);
    assert!(out.stdout.is_empty(), "{out:?}");
    lacks(&out, "so it is no cure of that");
    for way in [["--stages", "h1 / *"], ["--urgent", "the cure"]] {
        let words = ["tool", "v1", &harm, "says", "", &one, way[0], way[1]];
        let out = fleet.call("ship", &words);
        lacks(&out, "tool release 2 does harm: it loses rows. This is the tree of release 2, so it is no cure of that");
    }
    assert_eq!(state(&fleet.row("channel", "tool")), (2, vec![]));
}

/// Two kits, of which each channel has one or both. Rejects a call that leaves out every kit of a channel for one that it does not have, and one
/// that says nothing of a kit which no channel has.
#[test]
fn a_freeze_of_two_kits_takes_in_each_channel_those_that_it_has() {
    let two = Two::new(0);
    let host = &two.fleet.host;
    let [first, second, key] = ["channel.json", "other.json", "key"].map(|name| host.path(name));
    for (file, kit) in [(&first, "landing"), (&second, "grid")] {
        let tree = two.fleet.tree(kit, "echo release own");
        host.ok(&[
            "ship",
            file,
            &key,
            kit,
            "v1",
            &tree,
            "says",
            "",
            &"0".repeat(64),
        ]);
        host.ok(&["sign", file, &key, kit]);
    }
    let frozen = |name: &str| body(&host.dir.join(name).join("head.json"))["frozen"]["kits"].take();
    for (kits, one, other) in [
        (["tool", "grid"], json!(["tool"]), json!(["grid", "tool"])),
        (["grid", "landing"], json!(["landing"]), json!(["grid"])),
    ] {
        let said =
            host.ok(&[&["freeze", &two.files, &key, "it deletes files"][..], &kits].concat());
        assert!(said.contains("its head names no kit grid"), "{said}");
        assert_eq!((frozen("channel"), frozen("other")), (one, other));
        host.ok(&[&["lift", &two.files, &key][..], &kits].concat());
        assert_eq!(
            (frozen("channel"), frozen("other")),
            (json!(null), json!(null))
        );
    }
    let mut call = host.command();
    let out = call
        .args([
            "freeze",
            &two.files,
            &key,
            "it deletes files",
            "tool",
            "grd",
        ])
        .output();
    lacks(&out.unwrap(), "its head names no kit grd");
    assert_eq!(
        (frozen("channel"), frozen("other")),
        (json!(["tool"]), json!(["tool"]))
    );
}

/// The kit is free for its cure, a hand freezes every kit, and the cure is stopped meanwhile. Rejects an end of that freeze that lets the harm out.
#[test]
fn the_end_of_a_freeze_of_every_kit_leaves_a_harm_without_a_cure_frozen() {
    for stopped in [true, false] {
        let fleet = Fleet::new();
        fleet.harmful();
        fleet.harm();
        fleet.publish("lift", &["tool"]);
        let cure = fleet.tree("cure", "echo release cure");
        fleet.publish("ship", &["tool", "v1", &cure, "says", "--stages", "h1 / *"]);
        fleet.publish("freeze", &["until 2099-01-01T00:00Z: a move"]);
        if stopped {
            fleet.publish("stop", &["tool", "3", "it does not start"]);
        }
        let said = fleet.publish("lift", &[]);
        assert_eq!(
            said.contains("the kit stays frozen since"),
            stopped,
            "{said}"
        );
        let left = if stopped {
            json!(["tool", "tool 2"])
        } else {
            json!(["tool 2"])
        };
        assert_eq!(fleet.frozen(), left);
        fleet.add(6, "channel.json");
        (0..2).for_each(|_| drop(fleet.pass(6)));
        assert_eq!(fleet.work(6, 1), "own x");
    }
}
