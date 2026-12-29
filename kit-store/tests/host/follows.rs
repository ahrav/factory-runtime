//! Files that follow from the others, in a release that comes while the campaign has written one of them itself.

use super::*;

const READS: &str = "test -s \"$TREE/LEAD.md\"";
const SUMS: &str =
    "find . -type f ! -name SUMS ! -path './.kit/*' | LC_ALL=C sort | xargs cksum > SUMS";

/// A campaign without a release, whose join has a program for the list SUMS.
fn joined(minutes: Option<u64>) -> Whole {
    let whole = Whole::new();
    script(&whole.host.dir.join("renew.sh"), SUMS);
    whole.renew(&[("renewed", json!(["SUMS"])), ("renew", "renew.sh".into())]);
    if let Some(minutes) = minutes {
        whole.renew(&[("revise_after_minutes", minutes.into())]);
    }
    whole
}

/// Ships release N, whose check `reads` is CHECK.
fn ship(whole: &Whole, n: u64, check: &str) {
    let (b, list) = (n.to_string(), format!("of release {n}\n"));
    let tree = whole.made(&[
        ("LEAD.md", "read this\n"),
        ("ops/tick", TICK),
        ("a", "1"),
        ("b", &b),
        ("SUMS", &list),
    ]);
    script(&tree.join(".kit/checks/reads"), check);
    whole.ship_tree(&tree, &[]);
}

/// The same campaign with release 1 in its directory.
fn stands(minutes: Option<u64>, check: &str) -> Whole {
    let whole = joined(minutes);
    ship(&whole, 1, check);
    whole.publish(&["sign", "camp"]);
    let said = whole.host.pass();
    assert!(said.contains("camp holds release 1"), "{said}");
    whole
}

/// Release 2 comes to a campaign that changed `a`, B as named, and its list since release 1.
pub fn met(b: &str, minutes: Option<u64>) -> Whole {
    let whole = stands(minutes, READS);
    fs::write(whole.at("a"), "mine").unwrap();
    fs::write(whole.at("b"), b).unwrap();
    fs::write(whole.at("SUMS"), "of the campaign\n").unwrap();
    ship(&whole, 2, READS);
    let said = whole.host.pass();
    assert!(
        said.contains("were not laid") && said.contains("both changed"),
        "{said}"
    );
    whole
}

/// Rejects a store in which such a release waits until a person makes a revision.
#[test]
fn a_list_that_both_sides_wrote_anew_holds_no_release() {
    for minutes in [30, 50] {
        let whole = met("1", Some(minutes));
        let said = whole.look(false);
        assert!(said.contains("It ends by itself"), "{said}");
        // Files that changed a moment ago can be half of a change, so no pass makes a revision of them.
        whole.look(false);
        assert_eq!(whole.desired(), 2000);
        assert_eq!(
            [whole.read("b"), whole.read("SUMS")],
            ["1", "of the campaign\n"]
        );
        whole.look(true);
        whole.host.pass();
        let said = whole.host.pass();
        assert!(
            said.contains("holds release 2 in this campaign's own revision"),
            "{said}"
        );
        assert!(!said.contains("were not laid"), "{said}");
        assert_eq!([whole.read("a"), whole.read("b")], ["mine", "2"]);
        // The sums come from the coreutils program and no code of the store.
        let sum = |path: &str| {
            let out = Command::new("cksum")
                .arg(path)
                .current_dir(whole.at(""))
                .output();
            text(&out.unwrap().stdout)
        };
        let wanted = ["./LEAD.md", "./a", "./b", "./ops/tick"]
            .map(sum)
            .join("\n");
        assert_eq!(whole.read("SUMS").trim(), wanted);
    }
}

/// Rejects a store that takes the end of one conflict for the end of each.
#[test]
fn a_file_that_follows_from_nothing_still_waits_for_its_publisher() {
    let whole = met("mine", Some(30));
    for aged in [false, true, true] {
        let said = whole.look(aged);
        assert!(
            said.contains("were not laid") && said.contains("both changed SUMS, b"),
            "{said}"
        );
        assert!(!said.contains("It ends by itself"), "{said}");
    }
    assert_eq!(
        [whole.read("b"), whole.read("SUMS")],
        ["mine", "of the campaign\n"]
    );
}

/// Rejects a store that lays a list which its program could not write.
#[test]
fn a_program_that_fails_leaves_the_files_as_they_are_and_is_named() {
    let whole = met("1", Some(30));
    script(
        &whole.host.dir.join("renew.sh"),
        "echo no list today; exit 1",
    );
    whole.renew(&[]);
    whole.look(false);
    whole.look(true);
    whole.host.pass();
    let said = whole.host.pass();
    assert!(said.contains("`renew` ended with"), "{said}");
    assert_eq!(
        [whole.read("a"), whole.read("b"), whole.read("SUMS")],
        ["mine", "1", "of the campaign\n"]
    );
}

/// Rejects a store whose own revision takes a pinned list past the campaign's word.
#[test]
fn a_pinned_list_still_waits_for_the_line_of_the_campaign() {
    let whole = met("1", Some(30));
    let words = whole.host.dir.join("said");
    directory(words.join("whole")).unwrap();
    std::os::unix::fs::symlink(&words, whole.host.dir.join("store/words")).unwrap();
    fs::write(
        whole.host.dir.join("pins.tsv"),
        "SUMS\tthe grade\tit refuses\n",
    )
    .unwrap();
    whole.renew(&[("pins", "pins.tsv".into())]);
    whole.look(false);
    let mut said = String::new();
    for _ in 0..4 {
        said = whole.look(true);
        assert_eq!(
            [whole.read("a"), whole.read("b"), whole.read("SUMS")],
            ["mine", "1", "of the campaign\n"]
        );
    }
    assert!(said.contains("SUMS, by the grade: it refuses"), "{said}");
    assert!(said.contains("a line `rest: camp 2`"), "{said}");
    whole.say("KIT-STORE-REST", "rest: camp 2\n", 0);
    whole.look(true);
    whole.host.pass();
    let said = whole.host.pass();
    assert!(!said.contains("were not laid"), "{said}");
    assert_eq!([whole.read("a"), whole.read("b")], ["mine", "2"]);
    assert_ne!(whole.read("SUMS"), "of the campaign\n");
}

/// Rejects a store that sends a campaign's changes to the channel where its join does not let it.
#[test]
fn a_join_that_lets_no_revision_leave_the_host_waits_for_the_publisher() {
    let whole = met("1", None);
    for aged in [false, true, true, true] {
        let said = whole.look(aged);
        assert!(said.contains("both changed SUMS"), "{said}");
        assert!(!said.contains("It ends by itself"), "{said}");
        assert_eq!(whole.desired(), 2000);
    }
    assert_eq!(
        [whole.read("b"), whole.read("SUMS")],
        ["1", "of the campaign\n"]
    );
    let sent = whole
        .host
        .dir
        .join("channel/revisions/made-host.whole.camp");
    assert!(!sent.exists(), "{}", sent.display());
}

const ENDS: &str = "It ends by itself";

impl Whole {
    fn tries_again(&self) -> String {
        let record = self.host.dir.join("store/lays/whole.camp.json");
        change(&record, |held| held["refusal"]["at"] = ago(61).into());
        self.host.pass()
    }

    #[track_caller]
    fn needs_a_hand(&self, generation: u64) {
        let record = self.host.dir.join("store/lays/whole.camp.json");
        let since = || json_at(&record)["refusal"]["since"].clone();
        let first = since();
        let mut all = Vec::new();
        for aged in [false, true, true] {
            self.look(aged);
            all.push(self.host.pass());
            assert_eq!(self.desired(), generation, "{all:?}");
        }
        for said in &all {
            assert!(said.contains("both changed SUMS"), "{said}");
            assert!(!said.contains(ENDS), "{said}");
        }
        assert_eq!(since(), first);
        change(&record, |held| {
            held["refusal"]["since"] = ago(61).into();
        });
        self.again();
        assert_eq!(self.host.faults_of_ours(), ["hand"]);
    }
}

#[test]
fn a_list_that_stood_ahead_of_the_first_release_needs_a_hand() {
    let whole = joined(Some(30));
    fs::write(whole.at("SUMS"), "of the campaign\n").unwrap();
    whole.close("SUMS", 0o644);
    ship(&whole, 1, READS);
    whole.publish(&["sign", "camp"]);
    whole.host.pass();
    whole.needs_a_hand(1000);
    ship(&whole, 2, READS);
    let said = whole.host.pass();
    assert!(said.contains("The way out: move them away"), "{said}");
    whole.needs_a_hand(2000);
    fs::rename(whole.at("SUMS"), whole.at("SUMS.own")).unwrap();
    let said = whole.tries_again();
    assert!(said.contains("camp holds release 2"), "{said}");
}

#[test]
fn a_list_that_the_release_brings_for_the_first_time_needs_a_hand() {
    let whole = joined(Some(30));
    whole.ship(&[("LEAD.md", "read this\n"), ("ops/tick", TICK), ("a", "1")]);
    whole.publish(&["sign", "camp"]);
    whole.host.pass();
    fs::write(whole.at("a"), "mine").unwrap();
    fs::write(whole.at("SUMS"), "of the campaign\n").unwrap();
    whole.close("SUMS", 0o644);
    ship(&whole, 2, READS);
    whole.host.pass();
    whole.needs_a_hand(2000);
}

#[test]
fn a_list_that_the_store_may_not_read_needs_a_hand() {
    for closed in [true, false] {
        let whole = stands(Some(30), READS);
        fs::write(whole.at("a"), "mine").unwrap();
        fs::write(whole.at("SUMS"), "of the campaign\n").unwrap();
        if closed {
            whole.close("SUMS", 0o600);
        } else {
            whole.list("LEAD.md\nops/tick\na\nb\n");
            fs::remove_file(whole.at("SUMS")).unwrap();
        }
        ship(&whole, 2, READS);
        whole.host.pass();
        whole.needs_a_hand(2000);
        if closed {
            whole.close("SUMS", 0o644);
            let said = whole.tries_again();
            assert!(said.contains(ENDS), "{said}");
        }
    }
}

#[test]
fn a_link_in_the_place_of_the_list_needs_a_hand() {
    let whole = stands(Some(30), READS);
    fs::remove_file(whole.at("SUMS")).unwrap();
    std::os::unix::fs::symlink("a", whole.at("SUMS")).unwrap();
    ship(&whole, 2, READS);
    whole.host.pass();
    whole.needs_a_hand(2000);
    assert!(whole.at("SUMS").is_symlink());
}

#[test]
fn a_list_that_is_gone_is_written_anew() {
    for empty in [false, true] {
        let whole = stands(Some(30), READS);
        fs::write(whole.at("a"), "mine").unwrap();
        fs::remove_file(whole.at("SUMS")).unwrap();
        if empty {
            directory(whole.at("SUMS")).unwrap();
        }
        ship(&whole, 2, READS);
        let said = whole.host.pass();
        assert!(said.contains(ENDS), "{said}");
        whole.look(false);
        whole.look(true);
        whole.host.pass();
        let said = whole.host.pass();
        assert!(
            said.contains("holds release 2 in this campaign's own revision"),
            "{said}"
        );
        assert_eq!([whole.read("a"), whole.read("b")], ["mine", "2"]);
        assert!(whole.read("SUMS").contains("./ops/tick"), "{said}");
    }
}

#[test]
fn a_way_back_that_meets_the_campaigns_list_waits_for_a_hand() {
    let whole = stands(Some(30), READS);
    ship(&whole, 2, READS);
    let said = whole.host.pass();
    assert!(said.contains("camp holds release 2"), "{said}");
    fs::write(whole.at("SUMS"), "of the campaign\n").unwrap();
    whole.look(false);
    whole.publish(&["stop", "camp", "a doubt"]);
    whole.host.pass();
    whole.needs_a_hand(3000);
    assert_eq!(
        [whole.read("b"), whole.read("SUMS")],
        ["2", "of the campaign\n"]
    );
    fs::write(whole.at("SUMS"), "of release 2\n").unwrap();
    let said = whole.tries_again();
    assert!(said.contains("camp holds release 1"), "{said}");
}

#[test]
fn a_revision_that_failed_its_checks_is_not_made_again_of_the_same_files() {
    let check = "! grep -q mine \"$TREE/a\" || { echo no kit has this a; exit 3; }";
    for revised_first in [false, true] {
        let whole = stands(Some(30), check);
        fs::write(whole.at("a"), "mine").unwrap();
        fs::write(whole.at("SUMS"), "of the campaign\n").unwrap();
        if !revised_first {
            ship(&whole, 2, check);
            let said = whole.host.pass();
            assert!(said.contains(ENDS), "{said}");
        }
        whole.look(false);
        whole.look(true);
        assert_eq!(whole.desired() % 1000, 1);
        let said = whole.host.pass();
        assert!(said.contains("own revision 1 failed once"), "{said}");
        if revised_first {
            ship(&whole, 2, check);
        }
        let said = whole.host.pass();
        whole.needs_a_hand(if revised_first { 2000 } else { 3000 });
        let why = said.split_once("both changed SUMS").map(|(_, why)| why);
        let why = why.unwrap_or_else(|| panic!("{said}"));
        assert!(why.contains("no kit has this a"), "{said}");
        assert!(why.contains("check reads ended with exit"), "{said}");
        whole.renew(&[("check_seconds", 100.into())]);
        let said = whole.host.pass();
        assert!(said.contains(ENDS), "{said}");
        whole.look(true);
        whole.host.pass();
        let said = whole.host.pass();
        assert!(!said.contains(ENDS), "{said}");
        fs::write(whole.at("a"), "repaired").unwrap();
        whole.look(false);
        let said = whole.tries_again();
        assert!(said.contains(ENDS), "{said}");
        whole.look(true);
        whole.host.pass();
        let said = whole.host.pass();
        assert!(
            said.contains("holds release 2 in this campaign's own revision"),
            "{said}"
        );
        assert_eq!([whole.read("a"), whole.read("b")], ["repaired", "2"]);
    }
}

#[test]
fn a_joined_release_that_waits_keeps_the_note_of_the_campaigns_changes() {
    let check = "! grep -q campaign \"$TREE/SUMS\"";
    let whole = stands(Some(30), check);
    fs::write(whole.at("a"), "mine").unwrap();
    whole.look(false);
    whole.look(true);
    let said = whole.host.pass();
    assert!(said.contains("holds release 1 in this"), "{said}");
    fs::write(whole.at("SUMS"), "of the campaign\n").unwrap();
    ship(&whole, 2, check);
    let said = whole.host.pass();
    assert!(said.contains(ENDS), "{said}");
    whole.look(false);
    whole.look(true);
    fs::write(whole.at("SUMS"), "of release 1\n").unwrap();
    let said = whole.tries_again();
    assert!(said.contains("holds release 2 in this"), "{said}");
    ship(&whole, 3, check);
    let said = whole.host.pass();
    assert!(said.contains("holds release 3 in this"), "{said}");
    assert_eq!([whole.read("a"), whole.read("b")], ["mine", "3"]);
}

#[test]
fn a_failed_revision_of_another_release_leaves_this_wait_as_it_was() {
    let whole = stands(Some(30), READS);
    fs::write(whole.at("b"), "mine").unwrap();
    fs::write(whole.at("SUMS"), "of the campaign\n").unwrap();
    ship(&whole, 2, "! grep -q mine \"$TREE/b\"");
    let said = whole.host.pass();
    assert!(said.contains("both changed SUMS, b"), "{said}");
    whole.revise();
    let said = whole.host.pass();
    assert!(
        said.contains("release 2 in this campaign's own revision 1 failed"),
        "{said}"
    );
    let list = ("SUMS", "of release 3\n");
    whole.ship(&[
        ("LEAD.md", "read this\n"),
        ("ops/tick", TICK),
        ("a", "3"),
        ("b", "1"),
        list,
    ]);
    let said = whole.host.pass();
    assert!(said.contains(ENDS), "{said}");
    whole.look(true);
    whole.host.pass();
    let said = whole.host.pass();
    assert!(said.contains("holds release 3 in this"), "{said}");
    assert_eq!([whole.read("a"), whole.read("b")], ["3", "mine"]);
}
