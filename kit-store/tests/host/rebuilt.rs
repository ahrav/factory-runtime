//! `after` builds a program at the campaign from the release that was laid. The store takes it in as the campaign's own revision in the
//! same pass, so the next release is joined with it.

use super::words::spoken;
use super::*;

const URGENT: [&str; 2] = ["--urgent", "a made reason"];
const AFTER: &str = "n=$((GENERATION / 1000)); [ $n -lt 2 ] || echo \"prog of $n from $(cat src/prog)\" > bin/prog; [ $n != 3 ] || echo worker of 3 > bin/worker";

fn ship(whole: &Whole, n: &str, words: &[&str]) {
    let files = [
        ("LEAD.md", "read this\n"),
        ("ops/tick", "echo own tick"),
        ("a", n),
        ("b", "1"),
        ("sub/c", "1"),
        ("bin/prog", "prog of the publisher\n"),
        ("bin/worker", "worker of the publisher\n"),
        ("src/prog", n),
    ];
    let made = whole.made(&files);
    let (channel, key) = (whole.host.path("channel.json"), whole.host.path("key"));
    let tree = made.to_str().unwrap();
    let first = [
        "ship",
        &channel,
        &key,
        "camp",
        "v1",
        tree,
        "reads,built",
        "made",
    ];
    whole.host.ok(&[&first[..], words].concat());
}

/// Release 2 is laid. The check `built` asks that each program of a tree reads as the campaign's one, as that of a live campaign does.
fn builds(minutes: Option<u64>) -> Whole {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    whole.test("used", "echo 9");
    let bin = whole.at("bin");
    script(
        &whole.host.dir.join("built"),
        &format!(
            "[ -e {0} ] || exit 0\nfor p in prog worker; do cmp \"$TREE/bin/$p\" {0}/$p || exit 1; done; ! grep -q bad {0}/prog",
            bin.display()
        ),
    );
    whole.renew(&[
        ("checks", json!({"reads": null, "built": "built"})),
        ("revise_after_minutes", json!(minutes)),
    ]);
    whole.test("after", AFTER);
    ship(&whole, "2", &URGENT);
    whole.host.pass();
    whole.publish(&["advance"]);
    assert_eq!(
        whole.programs(),
        ["2", "prog of 2 from 2\n", "worker of the publisher\n"]
    );
    whole
}

impl Whole {
    fn programs(&self) -> [String; 3] {
        ["a", "bin/prog", "bin/worker"].map(|path| self.read(path))
    }

    fn laid(&self) -> Value {
        json_at(&self.host.dir.join("store/lays/whole.camp.json"))
    }
}

/// Rejects a store that joins the next release with the programs of before, and one that takes a change of the campaign along that has not rested.
#[test]
fn the_next_release_is_joined_with_what_after_built() {
    let whole = builds(Some(30));
    assert_eq!(whole.laid()["changed"], json!({}));
    fs::write(whole.at("b"), "half an edit").unwrap();
    ship(&whole, "3", &URGENT);
    let said = whole.host.pass();
    let laid = whole.laid();
    assert_eq!(
        whole.programs(),
        ["3", "prog of 3 from 3\n", "worker of 3\n"],
        "{said}"
    );
    assert_eq!(laid["generation"], 3002, "{said}");
    let changed: Vec<_> = laid["changed"].as_object().unwrap().keys().collect();
    assert_eq!(changed, ["b"]);
    assert!(laid.get("built").is_none(), "{laid}");
    ship(&whole, "4", &URGENT);
    let said = whole.host.pass();
    assert_eq!(
        whole.programs(),
        ["4", "prog of 4 from 4\n", "worker of 3\n"],
        "{said}"
    );
    assert_eq!(whole.read("b"), "half an edit");
}

/// Rejects a way back that keeps a program of the release that did harm.
#[test]
fn a_way_back_takes_no_program_along_that_after_built() {
    let whole = builds(Some(30));
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    whole.host.pass();
    ship(&whole, "3", &[]);
    whole.host.pass();
    assert_eq!(
        whole.programs(),
        ["3", "prog of 3 from 3\n", "worker of 3\n"]
    );
    // The way back has the programs that ran with release 2, so its check asks nothing here.
    script(&whole.host.dir.join("built"), "exit 0");
    whole.renew(&[]);
    whole.publish(&["stop", "camp", "3", "it does harm"]);
    whole.host.pass();
    let said = whole.host.pass();
    assert_eq!(
        whole.programs(),
        ["2", "prog of 2 from 2\n", "worker of the publisher\n"],
        "{said}"
    );
    assert_eq!(whole.read("b"), "mine");
}

/// Rejects a way back that drops a program which the campaign built by itself behind the lay.
#[test]
fn a_way_back_keeps_a_program_of_the_campaigns_own() {
    let whole = builds(Some(30));
    ship(&whole, "3", &[]);
    whole.host.pass();
    script(&whole.at("bin/worker"), "echo my own worker");
    let own = whole.read("bin/worker");
    whole.revise();
    script(&whole.host.dir.join("built"), "exit 0");
    whole.renew(&[]);
    whole.publish(&["stop", "camp", "3", "it does harm"]);
    whole.host.pass();
    let said = whole.host.pass();
    assert_eq!(
        whole.programs(),
        ["2".into(), "prog of 2 from 2\n".into(), own],
        "{said}"
    );
}

/// The pass ended between the lay and the revision, and a later release is on its way.
#[test]
fn a_pass_that_was_cut_behind_the_lay_takes_the_programs_in_first() {
    let whole = builds(Some(30));
    fs::write(whole.at("bin/worker"), "worker of a cut pass\n").unwrap();
    change(&whole.host.dir.join("store/lays/whole.camp.json"), |held| {
        held["built"] = json!(["bin/worker"]);
    });
    ship(&whole, "4", &URGENT);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
    assert!(
        said.contains("Release 3 comes behind this campaign's own revision"),
        "{said}"
    );
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "4", "{said}");
}

/// Rejects a store in which a built program that no check passes holds each later release.
#[test]
fn a_built_program_that_fails_its_check_holds_no_later_release() {
    let whole = builds(Some(30));
    whole.test("after", "echo bad > bin/prog");
    ship(&whole, "3", &URGENT);
    let said = whole.host.pass();
    assert!(said.contains("revision 2 failed once"), "{said}");
    assert!(whole.laid().get("built").is_none());
    whole.test("after", "exit 0");
    script(&whole.host.dir.join("built"), "exit 0");
    whole.renew(&[]);
    ship(&whole, "4", &URGENT);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "4", "{said}");
}

/// The join lost the rule while a built program waited. Rejects a store that then holds each later release for good.
#[test]
fn a_join_that_loses_the_rule_holds_no_later_release() {
    let whole = builds(Some(30));
    whole.renew(&[("revise_after_minutes", Value::Null)]);
    change(&whole.host.dir.join("store/lays/whole.camp.json"), |held| {
        held["built"] = json!(["bin/worker"]);
    });
    ship(&whole, "3", &URGENT);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "3", "{said}");
}

/// A join without the rule makes no revision by itself.
#[test]
fn a_join_without_the_rule_names_what_after_built_as_changed() {
    let whole = builds(None);
    let laid = whole.laid();
    assert_eq!(laid["generation"], 2000);
    assert!(laid.get("built").is_none(), "{laid}");
}
