//! `after` builds a program at the campaign from the release that was laid. The store takes it in as the campaign's own revision in the
//! same pass, so the next release is joined with it.

use super::words::spoken;
use super::*;

const URGENT: [&str; 2] = ["--urgent", "a made reason"];
const AFTER: &str = "n=$((GENERATION / 1000)); [ $n -lt 2 ] || echo \"prog of $n from $(cat src/prog)\" > bin/prog; [ $n != 3 ] || echo worker of 3 > bin/worker; [ $n != 3 ] || [ ! -e bin/new ] || echo new of 3 > bin/new";

fn ship(whole: &Whole, n: &str, words: &[&str]) {
    ship_with(whole, n, words, &[]);
}

/// The release N, with MORE files. One of them can take the place of a file that each release has.
fn ship_with(whole: &Whole, n: &str, words: &[&str], more: &[(&str, &str)]) {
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
    let kept = |(path, _): &&(&str, &str)| more.iter().all(|(other, _)| other != path);
    let files: Vec<_> = files.iter().filter(kept).chain(more).copied().collect();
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

    fn check(&self, body: &str) {
        script(&self.host.dir.join("built"), body);
        self.renew(&[]);
    }

    /// The pass ended behind a lay whose `after` made the files BUILT.
    fn cut_behind(&self, built: &[&str]) {
        change(&self.host.dir.join("store/lays/whole.camp.json"), |held| {
            held["built"] = json!(built);
            held["built_at"] = ago(0).into();
        });
    }

    /// The next pass tries a lay again that was refused.
    fn retries(&self) {
        change(&self.host.dir.join("store/lays/whole.camp.json"), |held| {
            held["refusal"]["at"] = ago(7200).into();
        });
    }

    /// One pass that has to end within a minute.
    fn ends(&self) {
        let mut pass = self.host.command();
        let mut pass = pass
            .args(["pass", &self.host.path("store")])
            .spawn()
            .unwrap();
        let since = std::time::Instant::now();
        while pass.try_wait().unwrap().is_none() {
            if since.elapsed().as_secs() > 60 {
                pass.kill().unwrap();
                panic!("the pass goes on without an end");
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
}

/// Holds the checks of a revision alone, for `cut`.
fn gate(whole: &Whole) -> String {
    let [gate, held] = ["gate", "held"].map(|name| whole.host.path(name));
    format!(
        "[ $((GENERATION % 1000)) -gt 1 ] && [ -e {gate} ] || exit 0\n\
         while [ -e {gate} ]; do : > {held}; sleep 0.01; done; rm {held}; exit 1"
    )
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

/// Rejects a way back that keeps a program of the release that did harm, also where the revision with these programs never passed.
#[test]
fn a_way_back_takes_no_program_along_that_after_built() {
    for passes in [true, false] {
        let whole = builds(Some(30));
        fs::write(whole.at("b"), "mine").unwrap();
        whole.revise();
        whole.host.pass();
        // The way back has the programs that ran with release 2, so no check compares them here.
        whole.check(if passes {
            "exit 0"
        } else {
            "[ $GENERATION != 3002 ]"
        });
        ship_with(&whole, "3", &[], &[("bin/new", "new of the publisher\n")]);
        whole.host.pass();
        assert_eq!(
            whole.programs(),
            ["3", "prog of 3 from 3\n", "worker of 3\n"]
        );
        assert_eq!(whole.read("bin/new"), "new of 3\n");
        assert_eq!(whole.laid()["changed"] == json!({}), passes);
        whole.publish(&["stop", "camp", "3", "it does harm"]);
        whole.host.pass();
        let said = whole.host.pass();
        assert_eq!(
            whole.programs(),
            ["2", "prog of 2 from 2\n", "worker of the publisher\n"],
            "{passes}: {said}"
        );
        assert!(!whole.at("bin/new").exists(), "{passes}: {said}");
        assert_eq!(whole.read("b"), "mine");
    }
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
    whole.cut_behind(&["bin/worker"]);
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
    whole.cut_behind(&["bin/worker"]);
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

/// Rejects a pass that goes on without an end, and a revision that holds each later release because no pass gets through its checks.
#[test]
fn a_revision_that_was_cut_three_times_ends_the_pass_and_holds_no_later_release() {
    let whole = builds(Some(30));
    whole.check(&gate(&whole));
    ship(&whole, "3", &URGENT);
    assert!(cut(&whole.host));
    assert_eq!(
        whole.programs(),
        ["3", "prog of 3 from 3\n", "worker of 3\n"]
    );
    assert!(whole.laid().get("built").is_some());
    assert!(cut(&whole.host) && cut(&whole.host));
    whole.ends();
    assert!(whole.laid().get("built").is_none(), "{}", whole.laid());
    ship(&whole, "4", &URGENT);
    let said = whole.host.pass();
    assert_eq!(
        whole.programs(),
        ["4", "prog of 4 from 4\n", "worker of 3\n"],
        "{said}"
    );
}

/// Rejects a store in which a way back that the campaign's own change refuses holds each later release.
#[test]
fn a_refused_way_back_holds_no_later_release() {
    let whole = builds(Some(30));
    ship_with(&whole, "3", &[], &[("sub/c", "3")]);
    whole.host.pass();
    fs::write(whole.at("sub/c"), "mine").unwrap();
    whole.check("exit 0");
    whole.cut_behind(&["bin/worker"]);
    whole.publish(&["stop", "camp", "3", "it does harm"]);
    let said = whole.host.pass();
    assert!(said.contains("both changed sub/c"), "{said}");
    ship_with(&whole, "4", &URGENT, &[("sub/c", "3")]);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "4", "{said}");
    assert_eq!(whole.read("sub/c"), "mine");
}

/// Rejects a store that takes what a failed `after` left for a change of the campaign.
#[test]
fn an_after_that_failed_once_leaves_no_change_of_the_campaign() {
    let whole = builds(Some(30));
    let fails = whole.host.path("fails");
    fs::write(&fails, "").unwrap();
    // This one stood there ahead of the kit, and release 3 brings the same bytes.
    fs::write(whole.at("bin/own"), "own\n").unwrap();
    whole.test(
        "after",
        &format!(
            "{AFTER}\necho own of $n > bin/own; [ ! -e {fails} ] || {{ rm {fails}; exit 1; }}"
        ),
    );
    let more = [("bin/new", "new of the publisher\n"), ("bin/own", "own\n")];
    ship_with(&whole, "3", &[], &more);
    let said = whole.host.pass();
    assert_eq!(
        whole.programs(),
        ["2", "prog of 3 from 3\n", "worker of 3\n"],
        "{said}"
    );
    whole.retries();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "3", "{said}");
    assert_eq!(whole.read("bin/new"), "new of 3\n");
    let laid = whole.laid();
    assert_eq!(laid["generation"], 3002, "{said}");
    assert_eq!(laid["changed"], json!({}), "{said}");
    whole.check("exit 0");
    whole.publish(&["stop", "camp", "3", "it does harm"]);
    whole.host.pass();
    let said = whole.host.pass();
    assert_eq!(
        whole.read("bin/worker"),
        "worker of the publisher\n",
        "{said}"
    );
    assert!(!whole.at("bin/new").exists(), "{said}");
    assert!(whole.at("bin/own").exists(), "{said}");
}

/// Rejects a store that counts an edit of the campaign from the time ahead of `after` as made by it.
#[test]
fn an_edit_ahead_of_after_goes_on_resting() {
    let whole = builds(Some(30));
    let edit = format!("echo half an edit > {}; exit 0", whole.at("b").display());
    whole.test("ready", &edit);
    ship(&whole, "3", &URGENT);
    let said = whole.host.pass();
    let laid = whole.laid();
    assert_eq!(laid["generation"], 3002, "{said}");
    let changed: Vec<_> = laid["changed"].as_object().unwrap().keys().collect();
    assert_eq!(changed, ["b"], "{said}");
    assert!(laid["derived"].get("b").is_none(), "{laid}");
}

/// The campaign holds the revision and frees the later release alone. The store says which word it needs.
#[test]
fn a_later_release_names_the_word_that_holds_the_revision() {
    let whole = builds(Some(30));
    fs::write(whole.at("bin/worker"), "worker of a cut pass\n").unwrap();
    whole.cut_behind(&["bin/worker"]);
    whole.say("KIT-STORE-HOLD.md", "timed work\n", 0);
    whole.host.pass();
    ship(&whole, "3", &[]);
    let said = whole.host.pass();
    assert!(
        said.contains("with what its `after` built, and that one waits: "),
        "{said}"
    );
}
