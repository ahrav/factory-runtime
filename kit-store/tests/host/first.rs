//! The first release of a kit through the gate. No release says yet which channel it goes to and which checks it has.

use super::*;

/// H1 and H3 report in one channel, and H2 in another one. Each head names no kit. The hosts of JOINED have a campaign with `tool`.
fn new(joined: &[u32]) -> (Fleet, String) {
    let fleet = Fleet { host: Host::bare() };
    let dir = &fleet.host.dir;
    let mut other = json_at(&dir.join("channel.json"));
    fs::create_dir(dir.join("other")).unwrap();
    other["source"] = fleet.host.path("other").into();
    fs::write(dir.join("other.json"), other.to_string()).unwrap();
    let files = ["channel.json", "other.json"].map(|name| fleet.host.path(name));
    let files = files.join(",");
    fleet.host.ok(&["sign", &files, &fleet.host.path("key")]);
    for n in 1..=3 {
        let channel = fleet.host.path(channel_of(n));
        assert!(fleet.on(n, &["setup", &channel]).status.success());
    }
    joined.iter().for_each(|n| enroll(&fleet, *n));
    (fleet, files)
}

fn channel_of(n: u32) -> &'static str {
    ["channel.json", "other.json", "channel.json"][n as usize - 1]
}

/// Gives host N its campaign with `tool`. The call ends with a pass, whose report has the join.
fn enroll(fleet: &Fleet, n: u32) {
    fleet.add(n, channel_of(n));
}

/// A tree of `tool` that brings its check.
fn tree(fleet: &Fleet, name: &str) -> String {
    let tree = fleet.tool(name);
    script(
        &Path::new(&tree).join("bin/tool"),
        &format!("echo release {name} \"$@\""),
    );
    let says = "\"$TREE/bin/tool\" probe | grep -q '^release '";
    script(&Path::new(&tree).join(".kit/checks/says"), says);
    open_all(Path::new(&tree));
    tree
}

fn by(fleet: &Fleet, files: &str, more: &[&str]) -> (bool, String) {
    let [inbox, key] = ["inbox", "key"].map(|name| fleet.host.path(name));
    let words = [&["gate", &inbox, files, &key], more].concat();
    let out = fleet.host.command().args(words).output().unwrap();
    let said = text(&[out.stdout, out.stderr].concat());
    (out.status.success(), said)
}

/// The names of the channels where PLACE was shipped, each with the number of its release.
fn went(place: &Path) -> Vec<(String, u64)> {
    let releases = outcome(place)["releases"].clone();
    let releases = releases.as_object().cloned().unwrap_or_default();
    let name = |source: &String| source.rsplit('/').next().unwrap().to_owned();
    let all = releases.iter();
    all.map(|(source, n)| (name(source), n.as_u64().unwrap()))
        .collect()
}

/// What the head of CHANNEL says of `tool`.
fn row(fleet: &Fleet, channel: &str) -> Value {
    body(&fleet.host.dir.join(channel).join("head.json"))["kits"]["tool"].clone()
}

fn report(fleet: &Fleet, n: u32) -> PathBuf {
    let channel = channel_of(n).strip_suffix(".json").unwrap();
    fleet.host.dir.join(format!("{channel}/hosts/h{n}.json"))
}

/// Rejects a gate that sends a kit into a channel where no host has it, and one that leaves out a channel where one has.
#[test]
fn a_first_release_goes_to_each_channel_whose_host_has_the_kit_and_to_no_other() {
    let stages = ["--stages", "h1 / *"];
    for (joined, one, more, all) in [
        (&[1][..], true, &[][..], &["channel"][..]),
        (&[1], false, &[], &["channel"]),
        (&[2], false, &[], &["other"]),
        (&[1, 2], false, &stages, &["channel", "other"]),
    ] {
        let (fleet, files) = new(joined);
        let files = if one {
            fleet.host.path("channel.json")
        } else {
            files
        };
        let place = fleet.hand_in("tool", &tree(&fleet, "one"), "says", more);
        by(&fleet, &files, &[]);
        ended(&place, "shipped", "");
        let want: Vec<_> = all.iter().map(|name| ((*name).to_owned(), 1)).collect();
        assert_eq!(went(&place), want);
        for name in ["channel", "other"] {
            let there = row(&fleet, name);
            assert_eq!(there.is_null(), !all.contains(&name), "{name}: {there}");
        }
    }
    let (fleet, files) = new(&[1, 2]);
    let place = fleet.hand_in("tool", &tree(&fleet, "one"), "says", &[]);
    by(&fleet, &files, &[]);
    ended(&place, "refused", "tool runs on h1, h2. Name its stages");
}

/// Rejects a gate that refuses a tree which came ahead of its join, one that ships it to every host that joins later, and one where nobody
/// learns that it waits.
#[test]
fn a_tree_ahead_of_its_join_waits_and_ships_by_itself_behind_it() {
    for one in [true, false] {
        let (fleet, files) = new(&[]);
        let files = if one {
            fleet.host.path("channel.json")
        } else {
            files
        };
        let first = fleet.hand_in("tool", &tree(&fleet, "one"), "says", &[]);
        let second = fleet.hand_in("tool", &tree(&fleet, "two"), "says", &[]);
        let (good, said) = by(&fleet, &files, &[]);
        assert!(good, "{said}");
        let why = "who takes this kit is not known: no head names it, and no host has reported a join of it in ";
        ended(&first, "waits", why);
        assert!(!fleet.host.dir.join("channel/tool").exists());
        for place in [&first, &second] {
            change(&place.join("outcome.json"), |outcome| {
                outcome["since"] = ago(61).into();
            });
        }
        let (good, said) = by(&fleet, &files, &[]);
        let name = first.file_name().unwrap().to_str().unwrap();
        assert!(!good, "{said}");
        assert!(said.contains(&format!("{name} has waited since")), "{said}");
        // Each of them waits for the join itself.
        assert_eq!(said.matches(" has waited since ").count(), 2, "{said}");
        enroll(&fleet, 1);
        let (good, said) = by(&fleet, &files, &[]);
        assert!(good, "{said}");
        assert_eq!(went(&first), [("channel".to_owned(), 1)]);
        assert_eq!(went(&second), [("channel".to_owned(), 2)]);
        assert_eq!(row(&fleet, "channel")["staged"]["hosts"], json!(["h1"]));
    }
}

/// The host of the other channel has the kit first. Rejects a gate that ships there alone, since the channel of `h1` would then stay without
/// the release, one that begins at a host which reports no join, and one that holds a later release back by this rule.
#[test]
fn a_first_release_waits_for_the_join_of_the_host_that_it_begins_at() {
    let (fleet, files) = new(&[2]);
    let stages = ["--stages", "h1 / h2 / *"];
    let place = fleet.hand_in("tool", &tree(&fleet, "one"), "says", &stages);
    by(&fleet, &files, &[]);
    let why = "whether h1 takes this kit is not known: --stages begins there";
    ended(&place, "waits", why);
    assert!(row(&fleet, "other").is_null());
    enroll(&fleet, 1);
    by(&fleet, &files, &[]);
    assert_eq!(went(&place).len(), 2, "{}", outcome(&place));
    let to_h3 = ["--stages", "h3 / *"];
    let place = fleet.hand_in("tool", &tree(&fleet, "two"), "says", &to_h3);
    by(&fleet, &files, &[]);
    ended(&place, "shipped", "");
    // The host reports in the channel of `h1`.
    let (fleet, files) = new(&[1]);
    let place = fleet.hand_in("tool", &tree(&fleet, "one"), "says", &to_h3);
    by(&fleet, &files, &[]);
    ended(&place, "waits", "whether h3 takes this kit is not known: ");
    enroll(&fleet, 3);
    by(&fleet, &files, &[]);
    assert_eq!(went(&place), [("channel".to_owned(), 1)]);
}

/// Rejects a gate that holds a first release back for the host of a later stage, an `advance` that passes over that stage, and one that stays
/// there for a store that was removed. A later host of a channel without the kit is not known to the gate.
#[test]
fn a_later_stage_waits_for_the_join_of_its_host() {
    for joins in [true, false] {
        let (fleet, _) = new(&[1]);
        let stages = ["--stages", "h1 / h3 / *"];
        let place = fleet.hand_in("tool", &tree(&fleet, "one"), "says", &stages);
        fleet.gate();
        ended(&place, "shipped", "");
        let use_at = |n: u32| {
            fleet.pass(n);
            assert_eq!(fleet.work(n, 5), "release one x");
            fleet.pass(n);
            fleet.advance()
        };
        let said = use_at(1);
        assert!(said.contains("tool release 1 goes on to h3"), "{said}");
        fleet.pass(3);
        let waits = "tool release 1 waits at h1 h3: h3: no word on this release yet";
        let said = fleet.advance();
        assert!(said.contains(waits), "{said}");
        let said = match joins {
            true => {
                enroll(&fleet, 3);
                use_at(3)
            }
            false => {
                assert!(fleet.on(3, &["remove"]).status.success());
                fleet.advance()
            }
        };
        assert!(said.contains("tool release 1 goes on to *"), "{said}");
    }
    let (fleet, files) = new(&[1]);
    let stages = ["--stages", "h1 / h2 / *"];
    let place = fleet.hand_in("tool", &tree(&fleet, "one"), "says", &stages);
    by(&fleet, &files, &[]);
    ended(&place, "refused", "--stages: no host h2 has reported here");
}

/// The first candidate names a host that nobody has, and the second one the right host. Rejects a gate where the first one holds the second
/// one back, and one that keeps it behind the release.
#[test]
fn a_wrong_host_holds_no_later_candidate_back() {
    let (fleet, files) = new(&[1]);
    let one = tree(&fleet, "one");
    let wrong = fleet.hand_in("tool", &one, "says", &["--stages", "h11 / *"]);
    let right = fleet.hand_in("tool", &one, "says", &["--stages", "h1 / *"]);
    by(&fleet, &files, &[]);
    ended(&wrong, "waits", "whether h11 takes this kit is not known: ");
    assert_eq!(went(&right), [("channel".to_owned(), 1)]);
    by(&fleet, &files, &[]);
    ended(&wrong, "refused", "release 1 is the candidate tool-");
}

/// Rejects a gate whose passes fail for good since a candidate waits for a join that never comes, one that counts or refuses another wait,
/// and one where another wait begins the day anew.
#[test]
fn a_candidate_that_lacks_its_join_for_a_day_is_refused() {
    let day = |hours: i64| ago(hours * 60);
    let lacks = |place: &Path| outcome(place)["unjoined"].clone();
    let (fleet, files) = new(&[1]);
    let one = tree(&fleet, "one");
    // One without a join goes ahead, and its wait says nothing on the next one.
    let other = fleet.hand_in("other", &one, "says", &[]);
    let place = fleet.hand_in("tool", &one, "says", &["--stages", "h3 / *"]);
    fleet.publish("freeze", &["a bad week"]);
    by(&fleet, &files, &[]);
    ended(&place, "waits", "it is frozen");
    assert!(lacks(&place).is_null());
    ended(&other, "waits", "who takes this kit is not known: ");
    fs::remove_dir_all(other).unwrap();
    let file = place.join("outcome.json");
    change(&file, |outcome| outcome["since"] = day(50).into());
    fleet.publish("lift", &[]);
    by(&fleet, &files, &[]);
    ended(&place, "waits", "refuses it after a day without that join");
    assert!(lacks(&place).is_string());
    change(&file, |outcome| outcome["unjoined"] = day(23).into());
    let since = lacks(&place);
    fleet.publish("freeze", &["a bad week"]);
    by(&fleet, &files, &[]);
    ended(&place, "waits", "it is frozen");
    fleet.publish("lift", &[]);
    let (good, said) = by(&fleet, &files, &[]);
    assert!(!good && said.contains(" has waited since "), "{said}");
    assert_eq!(lacks(&place), since);
    // A freeze is no wait for a join, however long that one has lasted.
    fleet.publish("freeze", &["a bad week"]);
    change(&file, |outcome| outcome["unjoined"] = day(25).into());
    by(&fleet, &files, &[]);
    ended(&place, "waits", "it is frozen");
    fleet.publish("lift", &[]);
    let (good, said) = by(&fleet, &files, &[]);
    assert!(good, "{said}");
    ended(
        &place,
        "refused",
        "whether h3 takes this kit is not known: ",
    );
    ended(&place, "refused", "Hand it in again behind the join");
    enroll(&fleet, 3);
    assert_eq!(by(&fleet, &files, &[]), (true, String::new()));
    let place = fleet.hand_in("tool", &one, "says", &["--stages", "h3 / *"]);
    by(&fleet, &files, &[]);
    assert_eq!(went(&place), [("channel".to_owned(), 1)]);

    // No host has the kit at all.
    let (fleet, files) = new(&[]);
    let place = fleet.hand_in("tool", &tree(&fleet, "one"), "says", &[]);
    by(&fleet, &files, &[]);
    let file = place.join("outcome.json");
    change(&file, |outcome| outcome["unjoined"] = day(25).into());
    let (good, said) = by(&fleet, &files, &[]);
    assert!(good, "{said}");
    ended(&place, "refused", "who takes this kit is not known: ");
}

/// A pass ends between two channels, and the first host leaves the kit then. Rejects a gate that waits for its join in the second channel,
/// since the first one has the release already.
#[test]
fn a_first_release_that_reached_one_channel_reaches_the_other_one_too() {
    let (fleet, files) = new(&[1, 2]);
    let dir = fleet.host.dir.clone();
    let own = fs::read_dir(&dir).unwrap().map(|file| file.unwrap().path());
    let own = own.filter(|file| file.to_string_lossy().contains("/key.head"));
    let own = own.filter(|file| fs::read_to_string(file).unwrap().contains("/other\""));
    let heads: Vec<_> = own.chain([dir.join("other/head.json")]).collect();
    let before: Vec<_> = heads.iter().map(|file| fs::read(file).unwrap()).collect();
    let stages = ["--stages", "h1 / *"];
    let one = tree(&fleet, "one");
    let place = fleet.hand_in("tool", &one, "says", &stages);
    by(&fleet, &files, &[]);
    assert_eq!(went(&place).len(), 2);
    for (file, bytes) in heads.iter().zip(before) {
        fs::write(file, bytes).unwrap();
    }
    fs::remove_dir_all(dir.join("other/tool")).unwrap();
    fs::remove_file(place.join("outcome.json")).unwrap();
    let mut copy = Command::new("cp");
    let copied = copy.args(["-a", &one]).arg(place.join("tree")).status();
    assert!(copied.unwrap().success());
    assert!(fleet.on(1, &["leave", "c1", "tool"]).status.success());
    fleet.pass(1);
    by(&fleet, &files, &[]);
    let both = ["channel", "other"].map(|name| (name.to_owned(), 1));
    assert_eq!(went(&place), both, "{}", outcome(&place));
    assert_eq!(row(&fleet, "other")["staged"]["hosts"], json!(["h1"]));
}

/// H3 and H2 join while the archive goes up. Rejects a first release that H3 takes ahead of its end at H1, and a second `hand-in` of the
/// tree that gives the first channel one more release or the other channel none.
#[test]
fn a_host_that_joins_during_the_upload_takes_the_first_release_once_it_stands() {
    let (fleet, files) = new(&[1]);
    let one = tree(&fleet, "one");
    let place = fleet.hand_in("tool", &one, "says", &[]);
    let [inbox, key] = ["inbox", "key"].map(|name| fleet.host.path(name));
    let out = fleet.slowly(&["gate", &inbox, &files, &key], || {
        [3, 2].iter().for_each(|n| enroll(&fleet, *n));
    });
    assert!(out.status.success(), "{out:?}");
    assert_eq!(went(&place), [("channel".to_owned(), 1)]);
    [1, 3].iter().for_each(|n| drop(fleet.pass(*n)));
    assert_eq!(fleet.work(3, 1), "own x");
    assert_eq!(fleet.work(1, 5), "release one x");
    fleet.pass(1);
    let said = fleet.advance();
    assert!(said.contains("tool release 1 stands"), "{said}");
    fleet.pass(3);
    assert_eq!(fleet.work(3, 1), "release one x");
    let place = fleet.hand_in("tool", &one, "says", &["--stages", "h2 / *"]);
    by(&fleet, &files, &[]);
    assert_eq!(
        went(&place),
        [("channel".to_owned(), 1), ("other".to_owned(), 1)]
    );
    let releases = fs::read_dir(fleet.host.dir.join("channel/tool/releases")).unwrap();
    assert_eq!(releases.count(), 1);
    fleet.pass(2);
    assert_eq!(fleet.work(2, 1), "release one x");
}

/// Rejects a gate that takes a host which was never read for one without the kit.
#[test]
fn a_report_that_does_not_read_keeps_a_first_release_back() {
    for (lost, one, why) in [
        (1, true, "/channel has this kit is not known: hosts/h1.json"),
        (2, false, "/other has this kit is not known: hosts/h2.json"),
        (3, true, "opened is not known: hosts/h3.json"),
    ] {
        let (fleet, files) = new(&[1]);
        let files = if one {
            fleet.host.path("channel.json")
        } else {
            files
        };
        let whole = fs::read(report(&fleet, lost)).unwrap();
        fs::write(report(&fleet, lost), "{").unwrap();
        let place = fleet.hand_in("tool", &tree(&fleet, "one"), "says", &[]);
        by(&fleet, &files, &[]);
        ended(&place, "waits", why);
        assert!(!fleet.host.dir.join("channel/tool").exists());
        fs::write(report(&fleet, lost), whole).unwrap();
        by(&fleet, &files, &[]);
        assert_eq!(went(&place), [("channel".to_owned(), 1)]);
    }
    // The last whole report says that the host has the kit.
    let (fleet, files) = new(&[1]);
    by(&fleet, &files, &[]);
    fs::write(report(&fleet, 1), "{").unwrap();
    let stages = ["--stages", "h1 / *"];
    let place = fleet.hand_in("tool", &tree(&fleet, "one"), "says", &stages);
    by(&fleet, &files, &[]);
    assert_eq!(went(&place), [("channel".to_owned(), 1)]);
}

/// Release 1 fails its check at H1. Rejects a stop that H3 sees, a gate that ships a tree from ahead of the stop, and a host that leaves
/// its own program for a release which never passed. Release 2 is stopped while it is in use, and nothing stands behind it.
#[test]
fn a_stop_of_the_first_release_leaves_each_host_what_it_ran() {
    let (fleet, _) = new(&[1, 3]);
    let stages = ["--stages", "h1 / *"];
    let bad = tree(&fleet, "bad");
    script(&Path::new(&bad).join("bin/tool"), "echo a wrong word");
    let place = fleet.hand_in("tool", &bad, "says", &stages);
    fleet.gate();
    ended(&place, "shipped", "");
    fleet.pass(1);
    let early = fleet.hand_in("tool", &tree(&fleet, "early"), "says", &stages);
    let said = fleet.advance();
    assert!(said.contains("tool release 1 is stopped: h1: "), "{said}");
    fleet.gate();
    ended(&early, "refused", "release 1 was stopped at");
    [1, 3].iter().for_each(|n| drop(fleet.pass(*n)));
    assert_eq!([1, 3].map(|n| fleet.work(n, 1)), ["own x", "own x"]);
    let place = fleet.hand_in("tool", &tree(&fleet, "two"), "says", &stages);
    fleet.gate();
    assert_eq!(went(&place), [("channel".to_owned(), 2)]);
    [1, 3].iter().for_each(|n| drop(fleet.pass(*n)));
    assert_eq!([1, 3].map(|n| fleet.work(n, 1)), ["release two x", "own x"]);
    let said = fleet.publish("stop", &["tool", "2", "a doubt"]);
    assert!(
        said.contains("No release of this kit has stood yet"),
        "{said}"
    );
    let said = fleet.pass(1);
    assert!(
        said.contains("so this host keeps it until the next release"),
        "{said}"
    );
    assert_eq!(fleet.work(1, 1), "release two x");
    // The campaign's own program comes back by a `leave`, and a new join takes no stopped release.
    assert!(fleet.on(1, &["leave", "c1", "tool"]).status.success());
    assert_eq!(fleet.work(1, 1), "own x");
    enroll(&fleet, 1);
    assert_eq!(fleet.work(1, 1), "own x");
}

/// Rejects a gate that asks a first release for less than a later one: a program for each check, also where the campaign has a test of that
/// name, the lists of open files, and the publisher's own check.
#[test]
fn a_first_release_is_asked_for_all_that_a_later_one_is() {
    let (fleet, _) = new(&[1]);
    let bare = fleet.tool("bare");
    let place = fleet.hand_in("tool", &bare, "says", &[]);
    let more = fleet.hand_in("tool", &tree(&fleet, "more"), "says,starts", &[]);
    fleet.gate();
    let why =
        |check: &str| format!("it has no program .kit/checks/{check}, and no earlier release has");
    ended(&place, "refused", &why("says"));
    ended(&more, "refused", &why("starts"));
    let place = fleet.hand_in("tool", &tree(&fleet, "whole"), "says", &[]);
    let check = fleet.host.path("may-ship");
    script(Path::new(&check), "echo it may not ship; exit 1");
    fleet.gate_by(&check, &[]);
    ended(&place, "refused", "may-ship refuses it: it may not ship");
    assert!(!fleet.host.dir.join("channel/tool/releases").exists());

    let fleet = pages(&[&["one"]]);
    fs::write(fleet.host.dir.join("list"), "PAGE.md\nmark\n").unwrap();
    let file = fleet.host.path("one.json");
    change(Path::new(&file), |join| join["open"] = "list".into());
    assert!(fleet.on(1, &["join", &file]).status.success());
    let draft = |name: &str| {
        let tree = fleet.draft(name, name);
        script(&Path::new(&tree).join(".kit/checks/reads"), "exit 0");
        open_all(Path::new(&tree));
        tree
    };
    let more = draft("more");
    fs::write(Path::new(&more).join("MORE.md"), "more").unwrap();
    let place = fleet.hand_in("page", &more, "reads", &[]);
    fleet.gate();
    ended(
        &place,
        "refused",
        "one at h1 has not opened MORE.md to the store",
    );
}

/// Rejects a gate that passes over an approved tree without a release, one that makes up its checks, and a row that does not say what to do.
#[test]
fn an_approved_tree_without_a_release_is_handed_in_by_its_helper() {
    let (fleet, _) = new(&[1, 3]);
    let (one, day) = (tree(&fleet, "one"), "2026-12-25T00:00Z");
    let (approved, now) = (format!("{}:{one}", fleet.digest(&one)), just_now());
    let [channel, expected] = ["channel.json", "expected"].map(|name| fleet.host.path(name));
    fleet.expect(&[
        ["h1", "c1", day, "tool", &approved, &now],
        ["h3", "c3", day, "tool", &approved, &now],
    ]);
    let gate = || by(&fleet, &channel, &["--expected", &expected]);
    let words =
        "Its helper knows them and hands this first tree in with `hand-in`, which needs no key, within a day of its approval. Behind that day the \
         keeper of the channel starts an agent that does it, or the second keeper where that one is absent";
    let (good, said) = gate();
    assert!(!good && said.contains(words), "{said}");
    assert!(!fleet.host.dir.join("channel/tool").exists());
    let owed = || fleet.owed_says(&[]).1;
    let said = owed();
    assert!(
        said.contains("owed: c1 tool at h1 since") && said.contains(words),
        "{said}"
    );
    fleet.publish("freeze", &["a bad week"]);
    let place = fleet.hand_in("tool", &one, "says", &["--stages", "h1 / *"]);
    let (good, said) = gate();
    ended(&place, "waits", "it is frozen");
    assert!(good, "{said}");
    fleet.publish("lift", &[]);
    let (good, said) = gate();
    ended(&place, "shipped", "");
    assert!(good, "{said}");
    // Its first trial, as a person reads it.
    let said = owed();
    assert!(said.contains("on its way: c1 tool at h1 since"), "{said}");
    [1, 3].iter().for_each(|n| drop(fleet.pass(*n)));
    let said = owed();
    let mine = said
        .lines()
        .find(|line| line.starts_with("current: c1 tool"));
    assert!(
        mine.is_some_and(|line| line.ends_with("release 1 is on trial")),
        "{said}"
    );
    let later = said
        .lines()
        .find(|line| line.starts_with("on its way: c3 tool"));
    assert!(
        later.is_some_and(|line| line.ends_with("this host comes at a later stage")),
        "{said}"
    );
    let said = fleet.says();
    assert!(
        said.contains("tool release 1 is on trial at h1 since"),
        "{said}"
    );
    assert!(
        said.contains("then at *: it waits for h1: 0 of 5 uses since"),
        "{said}"
    );
    fleet.publish("stop", &["tool", "a doubt"]);
    let said = owed();
    assert_eq!(
        said.matches("Release 1 was stopped at").count(),
        2,
        "{said}"
    );
    assert!(said.contains("2 rows: 2 failed"), "{said}");
}

/// The only release of the kit is stopped and withdrawn. Rejects a gate that ships its tree by a word from ahead of the withdrawal, one that
/// forgets which channel has the kit, and one that takes an approved tree behind it for a first one.
#[test]
fn a_kit_whose_only_release_was_withdrawn_goes_on_in_its_channel() {
    let (fleet, files) = new(&[1]);
    let one = tree(&fleet, "one");
    let place = fleet.hand_in("tool", &one, "says", &[]);
    by(&fleet, &files, &[]);
    ended(&place, "shipped", "");
    fleet.publish("stop", &["tool", "it holds a private file"]);
    let early = fleet.hand_in("tool", &one, "says", &[]);
    fleet.publish("withdraw", &["tool", "1", "it holds a private file"]);
    by(&fleet, &files, &[]);
    ended(
        &early,
        "refused",
        "release 1 has this tree and was withdrawn at",
    );
    assert_eq!(count_tools(&fleet, "archives"), 0);
    // The campaign has left, and the head still says where the kit is.
    assert!(fleet.on(1, &["leave", "c1", "tool"]).status.success());
    fleet.pass(1);
    let place = fleet.hand_in(
        "tool",
        &tree(&fleet, "two"),
        "says",
        &["--stages", "h1 / *"],
    );
    by(&fleet, &files, &[]);
    assert_eq!(went(&place), [("channel".to_owned(), 2)]);
    fleet.publish("stop", &["tool", "2", "a doubt"]);
    fleet.publish("withdraw", &["tool", "2", "a doubt"]);
    enroll(&fleet, 1);
    let (three, day) = (tree(&fleet, "three"), "2026-12-25T00:00Z");
    fleet.expect(&[["h1", "c1", day, "tool", &three, &just_now()]]);
    let (good, said) = by(
        &fleet,
        &files,
        &["--expected", &fleet.host.path("expected")],
    );
    assert!(good && said.contains(": shipped as release 3"), "{said}");
    fleet.pass(1);
    assert_eq!(fleet.work(1, 1), "release three x");
}

fn count_tools(fleet: &Fleet, name: &str) -> usize {
    let dir = fleet.host.dir.join("channel/tool").join(name);
    fs::read_dir(dir).unwrap().count()
}

/// `h2` joins the kit in a second channel behind its release in the first one, and the file approves that tree there too. Rejects a row that
/// asks for a `hand-in`, and a gate that leaves the second channel without the release or gives the first one another.
#[test]
fn an_approval_brings_a_kit_into_the_channel_of_a_later_join() {
    let (fleet, files) = new(&[1]);
    let one = tree(&fleet, "one");
    fleet.hand_in("tool", &one, "says", &[]);
    by(&fleet, &files, &[]);
    enroll(&fleet, 2);
    let now = just_now();
    fleet.expect(&[["h2", "c2", "2026-12-25T00:00Z", "tool", &one, &now]]);
    let expected = fleet.host.path("expected");
    let said = fleet.host.ok(&["owed", &expected, &files]);
    let why = "no release of this kit was shipped in the channel of this host";
    assert!(said.contains(why) && !said.contains("hand-in"), "{said}");
    let (good, said) = by(&fleet, &files, &["--expected", &expected]);
    assert!(
        good && said.contains(": shipped as release 1, release 1"),
        "{said}"
    );
    assert_eq!(row(&fleet, "other")["staged"]["hosts"], json!(["h2"]));
    assert_eq!(count_tools(&fleet, "releases"), 1);
}

/// A made bucket with two channels, whose heads name no kit. H1 has `tool` in the first one and H2 in the other one, and H3 reports in the first
/// one without it. Where a file `kill` holds the name of a channel, the call that lays a release there is killed behind that. Where a file
/// `deny` stands, no channel takes a head. `calls` has a line for each start of `aws`.
fn cut() -> (Fleet, String) {
    let (fleet, root) = limits::bucket(1000);
    let mut other = json_at(&fleet.host.dir.join("channel.json"));
    other["source"] = "s3://made/other".into();
    fs::write(fleet.host.dir.join("other.json"), other.to_string()).unwrap();
    fs::create_dir_all(root.join("made/other/hosts")).unwrap();
    reports(&fleet, "channel", "h1", true);
    reports(&fleet, "channel", "h3", false);
    reports(&fleet, "other", "h2", true);
    let files = ["channel.json", "other.json"].map(|name| fleet.host.path(name));
    let files = files.join(",");
    let out = fleet.cloud(&["sign", &files, &fleet.host.path("key")]);
    assert!(out.status.success(), "{out:?}");
    let bin = fleet.host.dir.join("bin");
    fs::rename(bin.join("aws"), bin.join("real")).unwrap();
    let act = "echo \"$*\" >> \"$MADE_S3/calls\"\n\
               case \"$*\" in *put-object*/head.json*) [ ! -e \"$MADE_S3/deny\" ] || exit 1 ;; esac\n\
               \"${0%/*}/real\" \"$@\"; end=$?\n[ $end = 0 ] && of=$(cat \"$MADE_S3/kill\" 2>/dev/null) || exit $end\n\
               case \"$*\" in *put-object*\"$of/tool/releases/\"*) rm \"$MADE_S3/kill\"; kill -9 $PPID ;; esac\nexit $end";
    script(&bin.join("aws"), act);
    (fleet, files)
}

fn reports(fleet: &Fleet, channel: &str, host: &str, has: bool) {
    let join = json!({"subscription": {"campaign": "one", "kit": "tool"}});
    let joins: Vec<_> = has.then_some(join).into_iter().collect();
    let report = json!({"host": host, "at": ago(1), "lines": [], "key": "none", "frozen": null, "campaigns": joins});
    let place = format!("s3/made/{channel}/hosts/{host}.json");
    fs::write(fleet.host.dir.join(place), report.to_string()).unwrap();
}

/// Runs WORDS and kills it behind the release that it lays in CHANNEL.
fn cut_off(fleet: &Fleet, channel: &str, words: &[&str]) {
    fs::write(fleet.host.dir.join("s3/kill"), channel).unwrap();
    let out = fleet.cloud(words);
    assert_eq!(out.status.signal(), Some(9), "{out:?}");
    let laid = format!("s3/made/{channel}/tool/releases/1.json");
    assert!(fleet.host.dir.join(laid).exists());
}

/// The pass of the later candidate is killed between its release and the head, and the earlier one gets its join then. Rejects a gate that
/// ships the earlier tree over the later one, and one that calls the later one shipped although no head names it.
#[test]
fn an_earlier_candidate_does_not_pass_a_later_one_that_was_cut_off() {
    for (one, at, want) in [
        (true, "channel", &[("channel", 2)][..]),
        (false, "channel", &[("channel", 2), ("other", 1)]),
        (false, "other", &[("channel", 1), ("other", 2)]),
    ] {
        let (fleet, files) = cut();
        let files = if one {
            fleet.host.path("channel.json")
        } else {
            files
        };
        let [inbox, key] = ["inbox", "key"].map(|name| fleet.host.path(name));
        let early = fleet.hand_in(
            "tool",
            &tree(&fleet, "early"),
            "says",
            &["--stages", "h3 / *"],
        );
        let late = fleet.hand_in(
            "tool",
            &tree(&fleet, "late"),
            "says",
            &["--stages", "h1 / *"],
        );
        cut_off(&fleet, at, &["gate", &inbox, &files, &key]);
        reports(&fleet, "channel", "h3", true);
        let out = fleet.cloud(&["gate", &inbox, &files, &key]);
        assert!(out.status.success(), "{out:?}");
        ended(&early, "refused", "release 1 is the candidate tool-");
        let want: Vec<_> = want
            .iter()
            .map(|(name, n)| ((*name).to_owned(), *n))
            .collect();
        assert_eq!(went(&late), want, "{}", outcome(&late));
        let digest = &json_at(&late.join("candidate.json"))["digest"];
        for (name, n) in &want {
            let staged = &row(&fleet, &format!("s3/made/{name}"))["staged"]["release"];
            assert_eq!(*staged, json!({"generation": n, "digest": digest}));
        }
    }
}

/// A `ship` by hand is killed at the same place. Rejects a gate that sends an earlier candidate over it, one that holds back a later one or one
/// with the same tree, and one that waits for good at a record which does not read.
#[test]
fn a_first_ship_by_hand_that_was_cut_off_counts_for_the_order() {
    for same in [false, true] {
        let (fleet, _) = cut();
        let [inbox, channel, key] = ["inbox", "channel.json", "key"].map(|n| fleet.host.path(n));
        let stages = ["--stages", "h1 / *"];
        let [early, own, later] = ["early", "own", "later"].map(|name| tree(&fleet, name));
        let first = fleet.hand_in("tool", if same { &own } else { &early }, "says", &stages);
        let ship = [
            "ship", &channel, &key, "tool", "v1", &own, "says", "", stages[0], stages[1],
        ];
        cut_off(&fleet, "channel", &ship);
        let gate = || {
            assert!(fleet
                .cloud(&["gate", &inbox, &channel, &key])
                .status
                .success())
        };
        gate();
        if same {
            assert_eq!(went(&first), [("channel".to_owned(), 2)]);
            continue;
        }
        ended(&first, "refused", "release 1 was shipped by hand at");
        // The same call again puts the tree on trial.
        let out = fleet.cloud(&ship);
        let said = text(&out.stdout);
        assert!(said.contains("tool release 2 on trial at h1"), "{out:?}");
        let place = fleet.hand_in("tool", &later, "says", &stages);
        gate();
        assert_eq!(went(&place), [("channel".to_owned(), 3)]);
        // A later release goes by the head alone, as ever.
        let place = fleet.hand_in("tool", &tree(&fleet, "fourth"), "says", &stages);
        let mut ship = ship;
        ship[5] = &early;
        cut_off(&fleet, "channel", &ship);
        gate();
        assert_eq!(went(&place), [("channel".to_owned(), 5)]);
    }
    // Two such calls, one from ahead of the candidate and one from behind it. The last one counts.
    let (fleet, _) = cut();
    let [inbox, channel, key] = ["inbox", "channel.json", "key"].map(|n| fleet.host.path(n));
    let [old, own, new_one] = ["old", "own", "new"].map(|name| tree(&fleet, name));
    let ship = |tree: &str| {
        let words = ["ship", &channel, &key, "tool", "v1", tree, "says"];
        cut_off(&fleet, "channel", &words);
    };
    ship(&old);
    let place = fleet.hand_in("tool", &own, "says", &[]);
    ship(&new_one);
    fleet.cloud(&["gate", &inbox, &channel, &key]);
    ended(&place, "refused", "release 2 was shipped by hand at");
    let (fleet, files) = new(&[1]);
    let releases = fleet.host.dir.join("channel/tool/releases");
    fs::create_dir_all(&releases).unwrap();
    fs::write(releases.join("1.json"), "{").unwrap();
    let place = fleet.hand_in("tool", &tree(&fleet, "one"), "says", &[]);
    by(&fleet, &files, &[]);
    assert_eq!(went(&place), [("channel".to_owned(), 2)]);
}

/// A `ship` by hand of a later tree is cut off while the publisher's own check looks at the candidate. Rejects a gate that signs the candidate
/// behind it, in the channel of that `ship` or in the other one.
#[test]
fn a_first_ship_that_is_cut_off_during_the_pass_counts_too() {
    for (one, at, host) in [(true, "channel", "h1"), (false, "other", "h2")] {
        let (fleet, files) = cut();
        let files = if one {
            fleet.host.path("channel.json")
        } else {
            files
        };
        let [inbox, key, of, cut, s3] =
            ["inbox", "key", &format!("{at}.json"), "cut", "s3"].map(|n| fleet.host.path(n));
        let own = tree(&fleet, "own");
        let ship = format!("{PROGRAM} ship {of} {key} tool v1 {own} says '' --stages '{host} / *'");
        let check = fleet.host.path("may-ship");
        let act = format!(
            "[ ! -e {cut} ] || exit 0\n: > {cut}\nexport MADE_S3={s3} MADE_HOLD=none MADE_RACE=none\n\
             echo {at} > {s3}/kill\n{ship}\n[ $? = 137 ] || exit 1"
        );
        script(Path::new(&check), &act);
        let stages = ["--stages", "h1 / *"];
        let place = fleet.hand_in("tool", &tree(&fleet, "early"), "says", &stages);
        let gate = || fleet.cloud(&["gate", &inbox, &files, &key, "--check", &check]);
        gate();
        ended(&place, "waits", "release 1 was shipped by hand at");
        for name in ["channel", "other"] {
            assert!(row(&fleet, &format!("s3/made/{name}")).is_null());
        }
        gate();
        ended(&place, "refused", "release 1 was shipped by hand at");
    }
}

/// The channel does not take the head of the first release, and the campaign leaves then. Rejects a gate that waits for a join, although its own
/// copy of the head names the kit, and one that asks for that copy where the channel shows as much.
#[test]
fn a_first_release_in_the_publishers_head_alone_has_shipped() {
    for one in [true, false] {
        let (fleet, files) = cut();
        let files = if one {
            fleet.host.path("channel.json")
        } else {
            files
        };
        reports(&fleet, "other", "h2", false);
        let [inbox, key] = ["inbox", "key"].map(|name| fleet.host.path(name));
        let s3 = fleet.host.dir.join("s3");
        let gate = || {
            fs::write(s3.join("calls"), "").unwrap();
            assert!(fleet
                .cloud(&["gate", &inbox, &files, &key])
                .status
                .success());
            fs::read_to_string(s3.join("calls"))
                .unwrap()
                .lines()
                .count()
        };
        gate();
        let idle = gate();
        let place = fleet.hand_in(
            "tool",
            &tree(&fleet, "one"),
            "says",
            &["--stages", "h1 / *"],
        );
        fs::write(s3.join("deny"), "").unwrap();
        gate();
        assert_eq!(outcome(&place)["outcome"], "waits", "{}", outcome(&place));
        assert!(row(&fleet, "s3/made/channel").is_null());
        fs::remove_file(s3.join("deny")).unwrap();
        reports(&fleet, "channel", "h1", false);
        gate();
        assert_eq!(went(&place), [("channel".to_owned(), 1)]);
        let staged = row(&fleet, "s3/made/channel")["staged"]["release"].clone();
        assert_eq!(staged["generation"], 1);
        assert_eq!(gate(), idle);
        // Where the head names the kit, the look and the judgement read it once each.
        assert!(fleet
            .cloud(&["freeze", &files, &key, "a bad week"])
            .status
            .success());
        let place = fleet.hand_in(
            "tool",
            &tree(&fleet, "next"),
            "says",
            &["--stages", "h1 / *"],
        );
        gate();
        ended(&place, "waits", "it is frozen");
        let calls = fs::read_to_string(s3.join("calls")).unwrap();
        assert_eq!(
            calls.matches("--key channel/head.json").count(),
            2,
            "{calls}"
        );
        fs::remove_dir_all(place).unwrap();
        // A kit that nobody has costs a look at the copy for each channel.
        let place = fleet.hand_in("absent", &tree(&fleet, "two"), "says", &[]);
        let channels = files.split(',').count();
        assert_eq!(gate(), idle + 2 * channels);
        ended(&place, "waits", "who takes this kit is not known: ");
    }
}
