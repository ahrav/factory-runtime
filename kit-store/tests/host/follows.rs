//! Files that follow from the others, in a release that comes while the campaign has written one of them itself.

use super::*;

const SUMS: &str =
    "find . -type f ! -name SUMS ! -path './.kit/*' | LC_ALL=C sort | xargs cksum > SUMS";

/// Release 2 comes to a campaign that changed `a`, B as named, and its list since release 1.
pub fn met(b: &str, minutes: Option<u64>) -> Whole {
    let whole = Whole::new();
    script(&whole.host.dir.join("renew.sh"), SUMS);
    whole.renew(&[("renewed", json!(["SUMS"])), ("renew", "renew.sh".into())]);
    if let Some(minutes) = minutes {
        whole.renew(&[("revise_after_minutes", minutes.into())]);
    }
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[
        lead,
        tick,
        ("a", "1"),
        ("b", "1"),
        ("SUMS", "of release 1\n"),
    ]);
    whole.publish(&["sign", "camp"]);
    whole.host.pass();
    fs::write(whole.at("a"), "mine").unwrap();
    fs::write(whole.at("b"), b).unwrap();
    fs::write(whole.at("SUMS"), "of the campaign\n").unwrap();
    whole.ship(&[
        lead,
        tick,
        ("a", "1"),
        ("b", "2"),
        ("SUMS", "of release 2\n"),
    ]);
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
