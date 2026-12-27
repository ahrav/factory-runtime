//! A campaign says to the store in a file of its own that nothing is laid now, that a release does harm, or that one may be laid.

use super::*;
use std::time::{Duration, SystemTime};

const LEAD: (&str, &str) = ("LEAD.md", "read this\n");
const TICK_1: (&str, &str) = ("ops/tick", "echo own tick");

/// Release 1 is laid, with `a` and `b`. The host has the link to the campaigns' own directories.
fn spoken() -> Whole {
    let whole = Whole::new();
    let said = whole.host.dir.join("said");
    fs::create_dir_all(said.join("whole")).unwrap();
    std::os::unix::fs::symlink(&said, whole.host.dir.join("store/words")).unwrap();
    whole.ship(&[LEAD, TICK_1, ("a", "1"), ("b", "1"), ("sub/c", "1")]);
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    whole
}

impl Whole {
    /// Writes the campaign's file NAME, as old as AGO seconds.
    fn say(&self, name: &str, body: &str, ago: u64) -> PathBuf {
        let path = self.host.dir.join("said/whole").join(name);
        fs::write(&path, body).unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o644)).unwrap();
        let file = fs::File::options().append(true).open(&path).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(ago))
            .unwrap();
        path
    }

    /// Ships a release with this text in `a` and the others as release 1 has them.
    fn next(&self, a: &str) {
        self.ship(&[LEAD, TICK_1, ("a", a), ("b", "1"), ("sub/c", "1")]);
    }

    fn words(&self) -> Value {
        json_at(&self.host.dir.join("channel/hosts/made-host.json"))["words"].clone()
    }
}

/// Rejects a store that asks a test of its own ahead of the campaign's word, one that calls the wait a fault, one where a line for
/// another release or another kit ends the hold, and one where an older line does.
#[test]
fn a_hold_of_the_campaign_stops_each_lay_until_its_own_later_word() {
    let whole = spoken();
    whole.test("ready", "echo asked >> ../asked");
    whole.renew(&[("ready", "ready".into())]);
    let old = whole.say("KIT-STORE-REST-of-yesterday.md", "rest: camp 2\n", 900);
    for (n, name) in [
        "KIT-STORE-HOLD",
        "KIT-STORE-AT-ONCE-hold-it-now-a-landing-is-at-work.md",
    ]
    .into_iter()
    .enumerate()
    {
        let hold = whole.say(name, "", 600);
        if n == 0 {
            whole.next("2");
        }
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "1");
        assert!(
            said.contains("keeps the campaign's word: KIT-STORE-"),
            "{said}"
        );
        assert!(
            said.contains(&format!("whole: its file {name} of 20")),
            "{said}"
        );
        assert_eq!(whole.words()[0]["file"], name);
        assert_eq!(whole.words()[0]["harm"], false);
        fs::remove_file(hold).unwrap();
        // The next word stands before a pass comes.
        whole.say("KIT-STORE-HOLD-between", "", 600);
        whole.host.pass();
    }
    assert!(!whole.host.dir.join("asked").exists());
    fs::remove_file(old).unwrap();
    // A wait of more than a day by the campaign's own word is no fault.
    change(&whole.host.dir.join("store/lays/whole.camp.json"), |held| {
        held["refusal"]["since"] = ago(26 * 60).into();
    });
    assert!(!whole.host.pass().contains("fault since"));
    for body in [
        "rest: camp 3\n",
        "rest: other 2\n",
        "rest: camp\n",
        "a rest: camp 2\n",
    ] {
        whole.say("KIT-STORE-REST-now.md", body, 60);
        whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{body}");
    }
    let closed = whole.say("KIT-STORE-REST-now.md", "rest: camp 2\n", 60);
    fs::set_permissions(&closed, Permissions::from_mode(0o600)).unwrap();
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    fs::set_permissions(&closed, Permissions::from_mode(0o644)).unwrap();
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    // The line was for release 2 alone.
    whole.next("3");
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    whole.say("KIT-STORE-FREE", "", 700);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    whole.say("KIT-STORE-FREE", "", 50);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    assert!(!said.contains("holds each lay"), "{said}");
    assert_eq!(whole.words()[0]["ended"], true);
}

/// The hold comes while `ready` runs, as it did at 14:06:16 on the day of the harm. Rejects a store that looks once.
#[test]
fn a_hold_that_comes_while_a_test_runs_stops_the_lay_too() {
    let whole = spoken();
    let hold = whole.host.path("said/whole/KIT-STORE-HOLD-late");
    whole.test("ready", &format!(": > {hold}"));
    whole.renew(&[("ready", "ready".into())]);
    whole.next("2");
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    assert!(said.contains("KIT-STORE-HOLD-late of 20"), "{said}");
}

/// The publisher stops release 2, and the campaign has asked for that. Rejects a store that holds this way back up by the campaign's own word
/// or by its pins.
#[test]
fn the_way_back_of_a_stop_passes_a_harm_and_the_pins() {
    for harm in [true, false] {
        let whole = spoken();
        whole.publish(&["sign", "camp"]);
        whole.next("2");
        whole.host.pass();
        assert_eq!(whole.read("a"), "2");
        if harm {
            whole.say("KIT-STORE-HARM", "", 60);
        }
        whole.say("KIT-STORE-PINS", "a\tthe look\tit ends\n", 60);
        whole.publish(&["stop", "camp", "2", "it does harm"]);
        whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{harm}");
    }
}

/// Rejects a store that lays a pinned file and sees what comes, one that holds up a release which leaves it alone, and one that lets a
/// release by where nothing says what is pinned.
#[test]
fn a_release_that_changes_a_pinned_file_waits_for_a_rest() {
    let whole = spoken();
    fs::write(
        whole.host.dir.join("pins.tsv"),
        "# path\tprogram\twhat\n./a\tthe look of the landing\tit ends at 12\nsub/\tthe review\n",
    )
    .unwrap();
    whole.renew(&[("pins", "pins.tsv".into())]);
    let ship = |a, b, c| whole.ship(&[LEAD, TICK_1, ("a", a), ("b", b), ("sub/c", c)]);
    ship("1", "2", "1");
    whole.host.pass();
    assert_eq!(whole.read("b"), "2");
    ship("3", "3", "1");
    let said = whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("b")], ["1", "2"]);
    assert!(
        said.contains(
            "a, by the look of the landing: it ends at 12. It waits for a line `rest: camp 3`"
        ),
        "{said}"
    );
    whole.say("KIT-STORE-REST", "**The rest:** none\n`rest: camp 3`\n", 0);
    whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("b")], ["3", "3"]);
    ship("3", "3", "4");
    let said = whole.host.pass();
    assert_eq!(whole.read("sub/c"), "1");
    assert!(
        said.contains("sub/c, by the review: it says nothing on another sum"),
        "{said}"
    );
    // The campaign's own list counts as the publisher's does.
    ship("3", "5", "1");
    let pins = whole.say(
        "KIT-STORE-PINS-camp.tsv",
        "b\tthe bench queue\tit stops\n",
        0,
    );
    let said = whole.host.pass();
    assert_eq!(whole.read("b"), "3");
    assert!(said.contains("b, by the bench queue: it stops"), "{said}");
    fs::set_permissions(&pins, Permissions::from_mode(0o600)).unwrap();
    let said = whole.host.pass();
    assert_eq!(whole.read("b"), "3");
    assert!(
        said.contains("KIT-STORE-PINS-camp.tsv: it is closed"),
        "{said}"
    );
    fs::remove_file(pins).unwrap();
    whole.host.pass();
    assert_eq!(whole.read("b"), "5");
}

/// Rejects a store that calls a list which follows from the other files unchanged since the release does not bring it.
#[test]
fn a_pinned_list_that_follows_from_the_others_holds_up_each_change() {
    let whole = spoken();
    script(&whole.host.dir.join("renew"), "exit 0");
    whole.say("KIT-STORE-PINS", "SUMS\tthe review\tit refuses\n", 0);
    whole.renew(&[("renewed", json!(["SUMS"])), ("renew", "renew".into())]);
    whole.next("2");
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    assert!(said.contains("SUMS, by the review: it refuses"), "{said}");
}

/// Rejects a store that lays where it cannot read whether the campaign holds it, and one where the word of a campaign without a `tree` does
/// not count.
#[test]
fn an_unread_word_and_the_word_of_a_campaign_with_programs_alone_hold_too() {
    let whole = spoken();
    let said = whole.host.dir.join("said/whole");
    fs::set_permissions(&said, Permissions::from_mode(0o000)).unwrap();
    whole.next("2");
    let out = whole.host.pass();
    fs::set_permissions(&said, Permissions::from_mode(0o755)).unwrap();
    assert_eq!(whole.read("a"), "1");
    assert!(
        out.contains("whole: its words do not read, so nothing is laid"),
        "{out}"
    );
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");

    let host = Host::new();
    fs::create_dir_all(host.dir.join("said/made")).unwrap();
    std::os::unix::fs::symlink(host.dir.join("said"), host.dir.join("store/words")).unwrap();
    host.ship("echo release one");
    host.pass();
    assert!(host.start().contains("release one"));
    let hold = host.dir.join("said/made/KIT-STORE-HOLD");
    fs::write(&hold, "").unwrap();
    host.ship("echo release two");
    host.pass();
    assert!(host.start().contains("release one"));
    fs::remove_file(hold).unwrap();
    host.pass();
    assert!(host.start().contains("release two"));
}

/// The checks of a campaign that let no release drop a file of the one before it, as those of many campaigns do.
fn keeps(whole: &Whole) {
    let lays = whole.host.path("store/lays/whole.camp.json");
    script(
        &whole.host.dir.join("keeps"),
        &format!(
            "[ ! -f {lays} ] || jq -r '.files | keys[]' {lays} | while read -r f; do [ -f \"$TREE/$f\" ] || echo \"$f\"; done > lost\n\
             [ ! -s lost ] || {{ echo \"it leaves out $(cat lost)\"; exit 1; }}"
        ),
    );
    whole.renew(&[("checks", json!({"reads": "keeps"}))]);
}

const URGENT: [&str; 2] = ["--urgent", "a made reason"];

/// Three releases stand here, and the third one brings `d`.
fn three() -> Whole {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    keeps(&whole);
    whole.test("used", "echo 9");
    for a in ["2", "3"] {
        whole.whole_of(a, &URGENT);
        whole.host.pass();
        whole.publish(&["advance"]);
    }
    whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("d")], ["3", "3"]);
    whole
}

impl Whole {
    /// Ships a release with this text in `a`, and with `d` from the third one on.
    fn whole_of(&self, a: &str, words: &[&str]) {
        let mut files = vec![LEAD, TICK_1, ("a", a), ("b", "1"), ("sub/c", "1")];
        files.extend((a > "2").then_some(("d", "3")));
        self.ship_on(&files, words);
    }

    fn report(&self) -> Value {
        json_at(&self.host.dir.join("channel/hosts/made-host.json"))
    }
}

/// The day of the harm: release 3 has passed its trial, and the driver writes the name of the release that he wants back. Rejects a host that
/// waits for its publisher, a way back that the campaign's own check of a release refuses, one that takes release 3 again behind the end of
/// the word, and one that asks twice.
#[test]
fn a_harm_that_names_a_release_brings_it_back_in_the_same_pass() {
    let whole = three();
    let harm = whole.say(
        "KIT-STORE-HARM-release-3-stops-the-look.md",
        "Take it back.\n\nback: camp 2\n",
        5,
    );
    let said = whole.host.pass();
    assert_eq!(
        [whole.read("a"), whole.read("d")],
        ["2", "absent"],
        "{said}"
    );
    assert!(
        said.contains("this campaign alone goes back to release 2, by KIT-STORE-HARM-"),
        "{said}"
    );
    assert!(said.contains("camp holds release 2"), "{said}");
    let last = whole.report()["recalls"]["whole/camp"].clone();
    assert_eq!(
        [&last["from"], &last["of"], &last["to"]["generation"]],
        [3, 3, 2]
    );
    // The channel's word is the same for every other campaign.
    let head = body(&whole.host.dir.join("channel/head.json"));
    assert_eq!(head["kits"]["camp"]["stands"]["generation"], 3);
    // The word is done once, so a file with another line in it asks for the same.
    fs::write(&harm, "back: camp\nback: camp 2\n").unwrap();
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    whole.whole_of("4", &URGENT);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    assert!(
        said.contains("keeps the campaign's word: KIT-STORE-HARM-"),
        "{said}"
    );
    fs::remove_file(harm).unwrap();
    whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("d")], ["4", "3"]);
}

/// Rejects a host where the release that did harm comes back as soon as the campaign frees its lays.
#[test]
fn the_release_that_was_left_stays_away_behind_the_word() {
    let whole = three();
    let harm = whole.say("KIT-STORE-HARM", "back: camp\n", 5);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    fs::remove_file(harm).unwrap();
    for _ in 0..2 {
        whole.host.pass();
        assert_eq!(whole.read("a"), "2");
    }
}

/// Rejects a way back that loses the campaign's own revision of the former release or its change since the later one came, one that a
/// freeze stops, and one that goes to what ran last where the campaign names an earlier release.
#[test]
fn a_way_back_keeps_the_campaigns_own_changes() {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    keeps(&whole);
    whole.whole_of("2", &URGENT);
    whole.host.pass();
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    whole.host.pass();
    whole.whole_of("3", &URGENT);
    whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("b")], ["3", "mine"]);
    fs::write(whole.at("sub/c"), "mine too").unwrap();
    whole.revise();
    whole.host.pass();
    whole.publish(&["freeze", "a bad week"]);
    let said = whole
        .host
        .top(&["go-back", "whole", "camp", "it stops the look"], 0);
    assert!(
        said.contains("whole/camp goes back from release 3 to release 2"),
        "{said}"
    );
    let all = ["a", "b", "sub/c", "d"].map(|path| whole.read(path));
    assert_eq!(all, ["2", "mine", "mine too", "absent"], "{said}");
    let said = whole
        .host
        .top(&["go-back", "whole", "camp", "1", "further"], 0);
    let all = ["a", "b", "sub/c", "d"].map(|path| whole.read(path));
    assert_eq!(all, ["1", "mine", "mine too", "absent"], "{said}");
    for (word, why) in [
        (&["3", "x"][..], "release 3 is later than release 1"),
        (&["x"], "nothing ran here ahead of release 1"),
        (&["9", "x"], "release 9 is later"),
    ] {
        let said = whole
            .host
            .top(&[&["go-back", "whole", "camp"], word].concat(), 1);
        assert!(said.contains(why), "{said}");
    }
}

/// Rejects a harm of one campaign that leaves a release on trial for the others.
#[test]
fn a_release_on_trial_that_does_harm_fails_its_trial() {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    keeps(&whole);
    whole.whole_of("2", &[]);
    whole.whole_of("3", &[]);
    whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    whole.say("KIT-STORE-HARM", "back: camp 1\n", 5);
    whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("d")], ["1", "absent"]);
    let said = whole.publish(&["advance"]);
    assert!(said.contains("release 3 is stopped"), "{said}");
    let head = body(&whole.host.dir.join("channel/head.json"));
    let row = &head["kits"]["camp"];
    assert_eq!(
        [
            &row["stands"]["generation"],
            &row["staged"]["release"]["generation"]
        ],
        [1, 2]
    );
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
}

/// A word that nobody can act on is a fault, and the campaign keeps what it has. Rejects a host that is silent then.
#[test]
fn a_harm_that_names_no_release_of_the_kit_says_so() {
    let whole = three();
    for (line, why) in [
        ("back: camp 7\n", "release 7 is later than release 3"),
        ("back: camp 0\n", "the channel has no release 0"),
    ] {
        let harm = whole.say("KIT-STORE-HARM", line, 5);
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "3");
        assert!(
            said.contains(why) && said.contains("way back of whole/camp"),
            "{said}"
        );
        fs::remove_file(harm).unwrap();
        assert!(!whole.host.pass().contains("way back of whole/camp"));
    }
}

/// Rejects a hold that a check of ours comes ahead of, and a hold that lets the way back of the publisher's stop by.
#[test]
fn a_hold_stops_the_checks_and_the_way_back_of_a_stop() {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    script(&whole.host.dir.join("reads"), "echo asked >> ../../asked");
    whole.renew(&[("checks", json!({"reads": "reads"}))]);
    whole.next("2");
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    let asked = || {
        fs::read_to_string(whole.host.dir.join("store/asked"))
            .unwrap_or_default()
            .lines()
            .count()
    };
    let before = asked();
    assert!(before > 0);
    let hold = whole.say("KIT-STORE-HOLD", "", 5);
    whole.next("3");
    let said = whole.host.pass();
    assert_eq!((whole.read("a").as_str(), asked()), ("2", before), "{said}");
    assert!(
        said.contains("keeps the campaign's word: KIT-STORE-HOLD of 20"),
        "{said}"
    );
    for release in ["3", "2"] {
        whole.publish(&["stop", "camp", release, "it does harm"]);
        whole.host.pass();
        assert_eq!(whole.read("a"), "2");
    }
    fs::remove_file(hold).unwrap();
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
}

/// Each of these is seen and then forgotten by a store that takes an error for an absent file, or a like name for the same one.
#[test]
fn no_like_word_frees_a_hold_and_no_unread_place_reads_as_none() {
    let whole = spoken();
    let said = whole.host.dir.join("said/whole");
    whole.say("KIT-STORE-hold.md", "", 60);
    whole.next("2");
    for (name, ago) in [
        ("KIT-STORE-FREEZE-now.md", 0),
        ("KIT-STORE-FREED", 0),
        ("KIT-STORE-RESTS", 0),
    ] {
        let word = whole.say(name, "rest: camp 2\n", ago);
        whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{name}");
        fs::remove_file(word).unwrap();
    }
    // A date to come frees nothing.
    let free = whole.say("KIT-STORE-FREE", "", 0);
    let file = fs::File::options().append(true).open(&free).unwrap();
    file.set_modified(SystemTime::now() + Duration::from_secs(3600))
        .unwrap();
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    fs::remove_file(free).unwrap();
    fs::set_permissions(&said, Permissions::from_mode(0o644)).unwrap();
    let out = whole.host.pass();
    fs::set_permissions(&said, Permissions::from_mode(0o755)).unwrap();
    assert_eq!(whole.read("a"), "1");
    assert!(out.contains("its words do not read"), "{out}");
    let away = whole.host.dir.join("away");
    fs::rename(whole.host.dir.join("said"), &away).unwrap();
    let out = whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    assert!(out.contains("it leads to no directory"), "{out}");
    fs::rename(&away, whole.host.dir.join("said")).unwrap();
    // A hold that came to its name behind the word that ends it, by an earlier date.
    fs::remove_file(said.join("KIT-STORE-hold.md")).unwrap();
    whole.say("KIT-STORE-FREE", "", 100);
    whole.say("KIT-STORE-HOLD", "", 200);
    let out = whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    assert!(
        out.contains("KIT-STORE-HOLD of 20")
            && out.contains("holds nothing, since KIT-STORE-FREE of 20"),
        "{out}"
    );
    fs::remove_dir_all(&said).unwrap();
    whole.host.pass();
    assert_eq!(whole.report()["mute"], json!(["whole"]));
}

/// Rejects a row of pins that pins nothing, and a directory of pins that lets a list by which follows from the others.
#[test]
fn a_row_of_pins_without_a_tab_holds_and_is_refused_at_the_join() {
    let whole = spoken();
    script(&whole.host.dir.join("renew"), "exit 0");
    whole.renew(&[("renewed", json!(["meta/SUMS"])), ("renew", "renew".into())]);
    let pins = whole.say("KIT-STORE-PINS", "a  the look  it ends\n", 0);
    whole.next("2");
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    assert!(
        said.contains("of pins has no tab behind its path"),
        "{said}"
    );
    fs::write(&pins, "a  the look\tit ends\n").unwrap();
    assert!(whole
        .host
        .pass()
        .contains("of pins has no tab behind its path"));
    fs::write(
        &pins,
        "in put.csv\tthe look\tit ends\nmeta/\tthe review\tit refuses\n",
    )
    .unwrap();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    assert!(
        said.contains("meta/SUMS, by the review: it refuses"),
        "{said}"
    );
    fs::write(whole.host.dir.join("pins.tsv"), "a the look\n").unwrap();
    change(&whole.host.dir.join("whole.json"), |join| {
        join["pins"] = "pins.tsv".into()
    });
    let said = whole.host.top(&["join", &whole.host.path("whole.json")], 1);
    assert!(
        said.contains("of pins has no tab behind its path"),
        "{said}"
    );
}

/// Rejects a host where a stop of the publisher behind a way back counts for nothing: one of a later release, and one of the release that the
/// campaign went back to.
#[test]
fn a_stop_behind_a_way_back_still_counts() {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    whole.renew(&[("checks", json!({"reads": null}))]);
    for a in ["2", "3"] {
        whole.whole_of(a, &[]);
        whole.host.pass();
    }
    let harm = whole.say("KIT-STORE-HARM", "back: camp 2\n", 5);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    whole.publish(&["advance"]);
    fs::remove_file(harm).unwrap();
    whole.whole_of("4", &[]);
    whole.host.pass();
    assert_eq!(whole.read("a"), "4");
    let shipped = body(&whole.host.dir.join("channel/head.json"))["kits"]["camp"]["staged"]
        ["release"]["generation"]
        .to_string();
    whole.publish(&["stop", "camp", &shipped, "it loses rows"]);
    whole.host.pass();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
    whole.publish(&["stop", "camp", "2", "it loses rows too"]);
    whole.host.pass();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1", "{said}");
}

/// The campaign runs its own revision of release 3 and release 4 waits. Rejects a way back that compares that revision with release 4, so
/// that the text of release 3 counts as the campaign's own.
#[test]
fn a_way_back_from_a_revision_takes_no_text_of_the_release_that_did_harm() {
    let whole = three();
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    whole.host.pass();
    // Release 4 has `a` as release 2 had it. It passes its checks, and its lay waits by a pin.
    whole.say("KIT-STORE-PINS", "a\tthe look\tit ends\n", 9);
    let files = [
        LEAD,
        TICK_1,
        ("a", "2"),
        ("b", "1"),
        ("sub/c", "1"),
        ("d", "4"),
    ];
    whole.ship_on(&files, &URGENT);
    whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("d")], ["3", "3"]);
    whole.say("KIT-STORE-HARM", "back: camp 2\n", 5);
    let mut said = String::new();
    for _ in 0..3 {
        said = whole.host.pass();
    }
    let all = ["a", "b", "d"].map(|path| whole.read(path));
    assert_eq!(all, ["2", "mine", "absent"], "{said}");
}

/// Rejects a file that asks again with each edit, a hand's way back that the standing file turns round, and a store where the next harm under
/// the same name says nothing.
#[test]
fn a_word_is_done_once_for_as_long_as_it_stands() {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    keeps(&whole);
    for a in ["2", "3"] {
        whole.whole_of(a, &[]);
        whole.host.pass();
    }
    let harm = whole.say("KIT-STORE-HARM", "back: camp\n", 5);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    whole.say(
        "KIT-STORE-HARM",
        "It is worse than I wrote.\nback: camp\n",
        1,
    );
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    let said = whole
        .host
        .top(&["go-back", "whole", "camp", "1", "a hand"], 0);
    assert_eq!(whole.read("a"), "1", "{said}");
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    fs::remove_file(harm).unwrap();
    whole.host.pass();
    whole.whole_of("4", &[]);
    whole.host.pass();
    assert_eq!(whole.read("a"), "4");
    whole.say("KIT-STORE-HARM", "back: camp\n", 1);
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
}

/// Rejects a way back by default to a release that was stopped, a named one that was, a number in the place of the reason, and a wrong word
/// that an earlier way back hides.
#[test]
fn no_way_back_leads_to_a_stopped_release_and_a_wrong_word_is_always_a_fault() {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    keeps(&whole);
    for a in ["2", "3"] {
        whole.whole_of(a, &[]);
        whole.host.pass();
    }
    whole.publish(&["stop", "camp", "2", "it loses rows"]);
    whole.host.pass();
    let harm = whole.say("KIT-STORE-HARM", "back: camp 2\n", 5);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    assert!(
        said.contains("release 2 was stopped at ") && said.contains("it loses rows"),
        "{said}"
    );
    fs::write(&harm, "back: camp\n").unwrap();
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    fs::write(&harm, "back: camp 7\n").unwrap();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    assert!(said.contains("release 7 is later than release 1"), "{said}");
    let said = whole.host.top(&["go-back", "whole", "camp", "1"], 1);
    assert!(
        said.contains("give the reason behind the release"),
        "{said}"
    );
}

/// A campaign whose programs start from the store and that has no `tree`. Rejects a harm that brings nothing back there, and a hold that lets
/// the publisher's stop change what it starts.
#[test]
fn a_campaign_with_programs_alone_goes_back_and_holds_too() {
    let host = Host::new();
    fs::create_dir_all(host.dir.join("said/made")).unwrap();
    std::os::unix::fs::symlink(host.dir.join("said"), host.dir.join("store/words")).unwrap();
    let publish = |words: &[&str]| {
        let (channel, key) = (host.path("channel.json"), host.path("key"));
        host.ok(&[&[words[0], &channel, &key][..], &words[1..]].concat())
    };
    host.ship("echo release one");
    host.pass();
    publish(&["sign", "tool"]);
    host.ship("echo release two");
    host.pass();
    assert!(host.start().contains("release two"));
    let hold = host.dir.join("said/made/KIT-STORE-HOLD");
    fs::write(&hold, "").unwrap();
    publish(&["stop", "tool", "a doubt"]);
    host.pass();
    assert!(host.start().contains("release two"));
    fs::remove_file(hold).unwrap();
    host.pass();
    assert!(host.start().contains("release one"));
    host.ship("echo release three");
    host.pass();
    assert!(host.start().contains("release three"));
    let harm = host.dir.join("said/made/KIT-STORE-HARM");
    fs::write(&harm, "back: tool 1\n").unwrap();
    fs::set_permissions(&harm, Permissions::from_mode(0o644)).unwrap();
    let said = host.pass();
    assert!(host.start().contains("release one"), "{said}");
}

/// A person writes these, each in another way. Rejects a store that takes another spelling for no word, one that lets a lay by where it cannot
/// read what was meant, and one that takes a denial for the word itself.
#[test]
fn a_word_in_another_spelling_counts_and_one_that_does_not_read_holds_and_is_named() {
    let whole = spoken();
    whole.next("2");
    let hours = |ahead: i64| {
        let at = Command::new("date")
            .args(["-u", "-d", &format!("{ahead} minutes"), "+%H:%M"])
            .output();
        text(&at.unwrap().stdout).trim().to_owned()
    };
    let held = |name: &str, body: &str, word: &str| {
        let file = whole.say(name, body, 0);
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{name}: {said}");
        let its = format!("its file {name} of 20");
        let mut lines = said.lines();
        assert!(
            lines.any(|line| line.contains(&its) && line.contains(word)),
            "{name}: {said}"
        );
        fs::remove_file(file).unwrap();
        whole.say("KIT-STORE-HOLD", "", 300);
    };
    let holds = "holds each lay of this campaign";
    for name in [
        "kit-store-hold.md",
        " Kit Store Hold",
        "KIT_STORE_HOLD_now",
        "KIT-STORE-HOLDS",
        "KIT - STORE - HOLD",
        "KIT-STORE.HOLD",
        "KIT-STORE: HOLD",
        "KitStore-Hold",
        "KIT-STORE--HOLD.md",
        "kit-store-at-once-hold",
        "Kit-Store-Harm",
    ] {
        held(name, "", holds);
    }
    for name in ["hold-lay", "Hold_Lay.md", "hold-lay-for-the-grade.md"] {
        let body = format!("Hold-Lay : a grade  until {} utc\n", hours(30));
        held(name, &body, "holds each lay of this campaign until 20");
    }
    let unread = "reads as no word of the store and can be meant as one";
    for name in [
        "KIT-STORE-FREEZE",
        "KIT-STORE-STOP-it",
        "KIT-STORE-WAIT",
        "KIT-STORE-PIN",
        "KIT-STORE-RESTORE-1",
        "KIT-STORE-PAUSE",
        "KIT-STORE-AT-ONCE-stop",
        "KIT-STORE-FREE-not-yet",
        "KIT-STORE-FREE-after-14-00.md",
        "KIT-STORE-REST-before-the-grade",
        "KIT-STORE-FREE-at-14-00",
        "KIT-STORE-FREE-don't-lay",
        "kitstore-free-disk-is-low.md",
    ] {
        held(name, "", unread);
    }
    held("hold-lay", "hold-lay: a grade until the evening\n", unread);
    // The last line counts, and the earlier one is no answer for it.
    let two = format!(
        "hold-lay: a grade until {}\nhold-lay: the landing, until I say so\n",
        hours(-10)
    );
    held("hold-lay", &two, unread);
    let lost = "does not read as a kit of this campaign and a release";
    for body in [
        "rest: none\n",
        "rest: camp 2 after 14:00\n",
        "rest: camp 2, after 14:00\n",
        "rest: camp 2 isn't free yet\n",
        "rest: camp 2, isn't free yet\n",
        "rest: camp 2, as it is\n",
        "rest: cmp 2\n",
        "rest: camp 2\nrest: camp 2 not before the grade\n",
        "Rest: camp 2 is not free\n",
        "REST : camp two\n",
        "rest: camp 1 or 2\n",
        "rest: camp\n",
        "rest: camp 2\nrest: camp\n",
        "# rest: camp 2\n",
        "rest camp 2\n",
    ] {
        let lost = match body.contains(':') && !body.starts_with('#') {
            true => lost,
            false => "names no release, so it lets nothing by",
        };
        whole.say("KIT-STORE-HOLD", "", 300);
        held("KIT-STORE-REST", body, lost);
    }
    for name in [
        "KIT-STORE-AT-ONCE-lay-nothing-more.md",
        "KIT-STORE-AT-ONCE-free-disk-is-low.md",
        "KIT-STORE-AT-ONCE",
        "KIT-STORE-NO-LAY",
        "KIT-STORE-GO-BACK-camp-1",
        "kit-store-do-not-lay.md",
    ] {
        // The file of an editor beside a word is none.
        let swap = whole.say(".KIT-STORE-FREE.swp", "", 0);
        let copy = whole.say("KIT-STORE-FREE~", "", 0);
        // The hold of 300 seconds ago stands, so a word that frees would let release 2 in.
        let call = whole.say(name, "", 0);
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{name}: {said}");
        assert!(
            said.contains(&format!("{name} of 20")) && said.contains("a person has to read it"),
            "{said}"
        );
        for file in [call, swap, copy] {
            fs::remove_file(file).unwrap();
        }
    }
    for name in [
        "KIT-STORE-LAYS.md",
        "kit-store.json",
        "KIT-STORE-NOTICE.md",
        "KIT-STORE-LINES-roll.ANSWER.md",
    ] {
        let own = whole.say(name, "", 0);
        assert!(!whole.host.pass().contains(name));
        fs::remove_file(own).unwrap();
    }
    whole.say("kit-store-rest.md", "**Rest :**  `Camp`  RELEASE 2.\n", 0);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    fs::remove_file(whole.host.dir.join("said/whole/KIT-STORE-HOLD")).unwrap();
    // An hour that has passed holds nothing, and one that names its files is for `ready` alone.
    whole.say(
        "hold-lay",
        &format!("hold-lay: a grade until {}\n", hours(-10)),
        1800,
    );
    whole.next("3");
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    assert!(
        said.contains("holds nothing, since its hour has passed"),
        "{said}"
    );
    whole.say(
        "hold-lay",
        &format!("hold-lay: a grade until {}\nhold-files: b\n", hours(30)),
        0,
    );
    whole.next("4");
    whole.host.pass();
    assert_eq!(whole.read("a"), "4");
}

/// Rejects a line that is read as nothing in capitals, and one with a denial that brings a release back.
#[test]
fn the_line_of_a_harm_is_read_in_each_spelling() {
    for line in [
        "BACK: CAMP 2",
        "- **Back:** camp release 2, as it stood",
        "back : release 2 of `camp`",
        "\"back: camp 2\"",
        "1. back: camp 2 (it loses rows)",
        "back: camp 2, release 3 loses rows",
        "back: camp 1\n\nback: camp 2",
    ] {
        let whole = three();
        whole.say(
            "kit-store-harm it stops the look.md",
            &format!("Please.\n{line}\n"),
            0,
        );
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "2", "{line}: {said}");
    }
    let whole = three();
    let said = |body: &str| {
        whole.say("KIT-STORE-HARM", body, 0);
        whole.host.pass()
    };
    assert!(said("back to camp 2\n").contains("and asks for no release"));
    let now = said("back: camp 2\nback: camp 1, not yet\n");
    assert_eq!(whole.read("a"), "3", "{now}");
    assert!(now.contains("and asks for no release"), "{now}");
    let now = said("back: camp 3\n");
    assert!(now.contains("release 3 is the one that runs here"), "{now}");
    for line in [
        "back: camp 2 is not wanted",
        "back: 2",
        "back: release 2",
        "back: camp 1 2",
        "back: camp 2 days ago",
        "back: camp 2, but not today",
        "back: camp 2, if the grade fails",
        "back: camp, release 1",
        "back: camp (release 1)",
        "back: camp 2, it doesn't help",
        "back: cmp 2",
    ] {
        whole.say("KIT-STORE-HARM", &format!("{line}\n"), 0);
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "3", "{line}");
        assert!(
            said.contains(&format!("Its line `{line}` does not read")),
            "{said}"
        );
    }
}

/// A hold comes behind the harm, and two releases are shipped ahead of its end. Rejects a store that forgets the way back then, so that the
/// campaign stays on the release that does harm.
#[test]
fn a_way_back_that_a_later_hold_keeps_comes_behind_it() {
    // The later releases are on trial, or the last one stands by then.
    for (own, stands) in [(true, false), (false, false), (true, true), (false, true)] {
        let whole = three();
        if own {
            fs::write(whole.at("b"), "mine").unwrap();
            whole.revise();
            whole.host.pass();
        }
        whole.say("KIT-STORE-HARM", "back: camp 2\n", 9);
        let hold = whole.say("KIT-STORE-HOLD", "", 5);
        whole.host.pass();
        for a in ["4", "5"] {
            whole.whole_of(a, &URGENT);
            whole.host.pass();
            assert_eq!(whole.read("a"), "3");
        }
        if stands {
            last_stands(&whole, 5);
            whole.host.pass();
        }
        fs::remove_file(hold).unwrap();
        let mut said = String::new();
        for _ in 0..3 {
            said = whole.host.pass();
        }
        assert_eq!(whole.read("a"), "2", "{own} {stands}: {said}");
    }
}

/// Release 2 passed its checks and waits for `ready`, and release 3 comes under a hold. Rejects a store that looks at release 3 alone then.
#[test]
fn a_release_that_was_let_by_is_laid_while_a_later_one_is_held() {
    let whole = spoken();
    let busy = whole.host.path("busy");
    fs::write(&busy, "").unwrap();
    whole.test(
        "ready",
        &format!("[ ! -e {busy} ] || {{ echo a landing; exit 1; }}"),
    );
    whole.say("KIT-STORE-HOLD", "", 9);
    whole.say("KIT-STORE-REST", "rest: camp 2\n", 5);
    whole.next("2");
    whole.host.pass();
    whole.next("3");
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    fs::remove_file(&busy).unwrap();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
}

/// Five files of pins, each near the bound of a file. Rejects a report that its publisher does not read.
#[test]
fn long_pins_stay_below_the_bound_of_a_report() {
    let whole = spoken();
    let half = "x".repeat(30_000);
    for n in 0..5 {
        whole.say(
            &format!("KIT-STORE-PINS-{n}"),
            &format!("a\t{half}\t{half}\n"),
            9,
        );
    }
    whole.next("2");
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    let report = fs::read(whole.host.dir.join("channel/hosts/made-host.json")).unwrap();
    assert!(text(&report).contains("keeps the campaign's pins"));
    assert!(report.len() < 64 * 1024, "{}", report.len());
}

/// No release has stood yet. Rejects a way back that drops the one behind it, and one that leads to a release that was stopped before.
fn further_back(later: bool) {
    let whole = spoken();
    keeps(&whole);
    let host = &whole.host;
    let head = host.dir.join("channel/head.json");
    whole.publish(&["sign", "camp"]);
    let mut signed = body(&head);
    let first = signed["kits"]["camp"]["stands"].take();
    signed["kits"]["camp"] = json!({"staged": {"release": first, "hosts": ["*"], "then": [], "since": ago(5).trim(), "uses": 5}});
    sign_at(host, "channel/head.json", &signed);
    host.pass();
    for a in ["2", "3"] {
        whole.whole_of(a, &[]);
        host.pass();
    }
    assert_eq!(whole.read("a"), "3");
    let harm = whole.say("KIT-STORE-HARM", "back: camp 2\n", 5);
    host.pass();
    host.pass();
    assert_eq!(whole.read("a"), "2");
    fs::remove_file(harm).unwrap();
    if later {
        whole.whole_of("4", &[]);
        host.pass();
        assert_eq!(whole.read("a"), "4");
        whole.publish(&["stop", "camp", "4", "it loses rows"]);
        host.pass();
        let said = host.pass();
        assert_eq!(whole.read("a"), "2", "{said}");
    }
    whole.publish(&["stop", "camp", "2", "it loses rows"]);
    host.pass();
    let said = host.pass();
    assert_eq!(whole.read("a"), "1", "{later}: {said}");
}

#[test]
fn a_stop_of_the_release_that_was_gone_back_to_leads_further_back() {
    for later in [false, true] {
        further_back(later);
    }
}

/// Rejects a store that asks a done file again once the later one is gone or its text did not read for a pass, and a way back that lives on
/// in a join that was made anew.
#[test]
fn each_word_that_stands_is_done_once_and_a_leave_ends_it() {
    let whole = three();
    let harm = whole.say("KIT-STORE-HARM-1", "back: camp\n", 9);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    let free = whole.say("KIT-STORE-FREE", "", 7);
    whole.host.pass();
    fs::remove_file(free).unwrap();
    whole.host.pass();
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    let later = whole.say("KIT-STORE-HARM-2", "back: camp 1\n", 5);
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    fs::remove_file(later).unwrap();
    assert!(!whole.host.pass().contains("way back of whole/camp"));
    fs::set_permissions(&harm, Permissions::from_mode(0o600)).unwrap();
    whole.host.pass();
    fs::set_permissions(&harm, Permissions::from_mode(0o644)).unwrap();
    assert!(!whole.host.pass().contains("way back of whole/camp"));
    fs::remove_file(harm).unwrap();
    whole.host.top(&["leave", "whole", "camp"], 0);
    whole.host.top(&["join", &whole.host.path("whole.json")], 0);
    whole.host.pass();
    assert_eq!(whole.read("a"), "3");
}

/// Release 4 was given and never ran here. Rejects a way back that lets it in as soon as the word ends, one that names another release than the
/// one that ran, and one that goes to what ran last where the campaign names a release that never ran here.
#[test]
fn what_was_given_ahead_of_the_word_stays_away_too() {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    keeps(&whole);
    whole.whole_of("2", &URGENT);
    whole.whole_of("3", &URGENT);
    whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    let pins = whole.say("KIT-STORE-PINS", "a\tthe look\tit ends\n", 9);
    whole.whole_of("4", &URGENT);
    whole.host.pass();
    // A pin holds for as long as the campaign wants, and that is no fault.
    change(&whole.host.dir.join("store/lays/whole.camp.json"), |held| {
        held["refusal"]["since"] = ago(26 * 60).trim().into();
    });
    change(&whole.host.dir.join("store/state.json"), |state| {
        state["reported"] = Value::Null;
    });
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    assert!(
        said.contains("keeps the campaign's pins") && !said.contains("fault since"),
        "{said}"
    );
    let fleet = whole.host.ok(&["fleet", &whole.host.path("channel.json")]);
    assert_eq!(late(&fleet), [""; 0]);
    let harm = whole.say("KIT-STORE-HARM", "back: camp 2\n", 5);
    let hold = whole.say("KIT-STORE-HOLD", "", 1);
    whole.host.pass();
    let said = whole.host.pass();
    assert!(said.contains("Release 3 was stopped at "), "{said}");
    fs::remove_file(hold).unwrap();
    whole.host.pass();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
    fs::remove_file(harm).unwrap();
    fs::remove_file(pins).unwrap();
    for _ in 0..2 {
        whole.host.pass();
        assert_eq!(whole.read("a"), "2");
    }
    let head = body(&whole.host.dir.join("channel/head.json"));
    let row = head["kits"]["camp"].to_string();
    assert!(row.contains("\"generation\":4"), "{row}");
    // The word on the release that ran stays where the same way back is asked again.
    whole.say("KIT-STORE-HARM", "back: camp 2, again\n", 1);
    whole.host.pass();
    whole
        .host
        .top(&["go-back", "whole", "camp", "2", "by a hand"], 0);
    assert_eq!(whole.report()["recalls"]["whole/camp"]["from"], 3);
}

/// The host joined at release 3 and ran nothing ahead of it. Rejects a way back that a freeze stops there.
#[test]
fn a_freeze_lets_a_way_back_by_that_leads_to_a_release_which_never_ran_here() {
    let whole = three();
    whole.host.top(&["leave", "whole", "camp"], 0);
    for path in ["a", "b", "d", "sub/c", "ops/tick"] {
        fs::remove_file(whole.at(path)).unwrap();
    }
    change(&whole.host.dir.join("store/state.json"), |state| {
        for past in ["before", "before_of", "tried", "ran", "left"] {
            state.as_object_mut().unwrap().remove(past);
        }
    });
    whole.host.top(&["join", &whole.host.path("whole.json")], 0);
    whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    whole.publish(&["freeze", "a bad week"]);
    whole.say("KIT-STORE-HARM", "back: camp 2\n", 5);
    whole.host.pass();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
}

/// The way back has passed its checks and waits for the moment that `ready` names, and a later release arrives. Rejects a store that looks at
/// the later one alone then.
#[test]
fn a_way_back_that_waits_for_its_moment_comes_ahead_of_a_later_release() {
    for stands in [false, true] {
        waits_for_its_moment(stands);
    }
}

fn waits_for_its_moment(stands: bool) {
    let whole = three();
    let busy = whole.host.path("busy");
    fs::write(&busy, "").unwrap();
    whole.test(
        "ready",
        &format!("[ ! -e {busy} ] || {{ echo a landing; exit 1; }}"),
    );
    // No word of the campaign holds release 4 back where a hand asked for the way back.
    match stands {
        true => drop(
            whole
                .host
                .top(&["go-back", "whole", "camp", "2", "it loses rows"], 0),
        ),
        false => drop(whole.say("KIT-STORE-HARM", "back: camp 2\n", 5)),
    }
    whole.host.pass();
    whole.whole_of("4", &URGENT);
    if stands {
        last_stands(&whole, 4);
    }
    whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    fs::remove_file(&busy).unwrap();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{stands}: {said}");
}

/// The newest release N has passed its trial everywhere.
fn last_stands(whole: &Whole, n: u64) {
    let mut head = body(&whole.host.dir.join("channel/head.json"));
    let last = head["kits"]["camp"]["staged"]["release"].take();
    assert_eq!(last["generation"], n);
    head["kits"]["camp"] = json!({ "stands": last });
    sign_at(&whole.host, "channel/head.json", &head);
}

/// The same file with the same line, written again behind a word that freed it. Rejects a store that takes it for the request that was done.
#[test]
fn a_harm_that_is_written_again_behind_a_free_asks_anew() {
    let whole = three();
    whole.say("KIT-STORE-HARM", "back: camp\n", 60);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    whole.say("KIT-STORE-FREE", "", 0);
    whole.whole_of("4", &URGENT);
    whole.host.pass();
    assert_eq!(whole.read("a"), "4");
    std::thread::sleep(Duration::from_millis(50));
    whole.say("KIT-STORE-HARM", "back: camp\n", 0);
    for _ in 0..2 {
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "2", "{said}");
        assert!(!said.contains("way back of whole/camp"), "{said}");
    }
    assert_eq!(whole.report()["recalls"]["whole/camp"]["from"], 4);
}

/// `SUMS` is a list that `renew` makes of the other files, and programs of the campaign hold its sum. Rejects a way back that calls the
/// former list a loss of the campaign's change, and one that leaves a third list.
#[test]
fn a_way_back_brings_the_former_list_back_byte_for_byte() {
    let whole = spoken();
    let host = &whole.host;
    whole.publish(&["sign", "camp"]);
    script(&host.dir.join("renew"), "echo \"anew of $(cat a)\" > SUMS");
    whole.renew(&[("renewed", json!(["SUMS"])), ("renew", "renew".into())]);
    let ship = |a: &str| {
        let files = [
            LEAD,
            TICK_1,
            ("a", a),
            ("b", "1"),
            ("sub/c", "1"),
            ("SUMS", "raw\n"),
        ];
        whole.ship_on(&files, &URGENT);
        host.pass();
    };
    ship("2");
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    host.pass();
    let former = whole.read("SUMS");
    ship("3");
    assert_eq!(
        [whole.read("a"), whole.read("b"), whole.read("SUMS")],
        ["3", "mine", "anew of 3\n"]
    );
    whole.say("KIT-STORE-HARM", "back: camp\n", 5);
    let said = host.pass();
    assert_eq!(
        [whole.read("a"), whole.read("b"), whole.read("SUMS")],
        ["2", "mine", &former],
        "{said}"
    );
}
