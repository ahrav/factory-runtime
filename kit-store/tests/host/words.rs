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

    fn back(&self, a: &str, of: &str) {
        let files = [LEAD, TICK_1, ("a", a), ("b", "1"), ("sub/c", "1")];
        let tree = self.made(&files);
        fs::write(tree.join(".kit/back"), of).unwrap();
        self.ship_tree(&tree, &[]);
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
    assert_eq!(whole.words(), json!([]));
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
    assert_eq!(whole.host.dir.join("camp/a").metadata().unwrap().len(), 1);
}

/// Rejects a store where a harm stops the way back that it asks for, one where the way back of another campaign passes, and one that lays a
/// way back under a later hold.
#[test]
fn a_harm_stops_each_lay_but_the_way_back() {
    let whole = spoken();
    whole.next("2");
    whole.host.pass();
    whole.say(
        "KIT-STORE-HARM-release-2-stops-the-look.md",
        "Take it back.\n\n- back: camp 1\nback: camp\n",
        600,
    );
    whole.next("3");
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    let word = &whole.words()[0];
    assert_eq!(word["harm"], true);
    assert_eq!(
        word["back"],
        json!([{"kit": "camp", "release": 1}, {"kit": "camp", "release": null}])
    );
    whole.back("1", "another 1");
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    let hold = whole.say("KIT-STORE-HOLD-a-landing", "", 60);
    whole.back("1", "whole 1");
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    assert!(said.contains("KIT-STORE-HOLD-a-landing of 20"), "{said}");
    // A hold from ahead of the harm stands under it.
    fs::remove_file(hold).unwrap();
    whole.say("KIT-STORE-HOLD-a-landing", "", 900);
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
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
