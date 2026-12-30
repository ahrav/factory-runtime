use super::words::spoken;
use super::*;

const SUMS: &str =
    "find . -type f ! -name SUMS ! -path './.kit/*' | LC_ALL=C sort | xargs cksum > SUMS";

fn ship(whole: &Whole, n: u64) {
    let (b, list) = (n.to_string(), format!("of release {n}\n"));
    let tree = whole.made(&[
        ("LEAD.md", "read this\n"),
        ("ops/tick", TICK),
        ("a", "1"),
        ("b", &b),
        ("SUMS", &list),
    ]);
    whole.ship_tree(&tree, &[]);
}

/// Edits to `files` select the conflicts with release 2; `a` carries a campaign-only change.
fn changed(files: &[&str]) -> Whole {
    let whole = Whole::new();
    script(&whole.host.dir.join("renew.sh"), SUMS);
    whole.renew(&[("renewed", json!(["SUMS"])), ("renew", "renew.sh".into())]);
    ship(&whole, 1);
    whole.publish(&["sign", "camp"]);
    whole.host.pass();
    for name in files.iter().chain(&["a"]) {
        fs::write(whole.at(name), "mine\n").unwrap();
    }
    ship(&whole, 2);
    whole
}

impl Whole {
    /// A signed channel with release 1, a count of uses that lets each `advance` approve, and a cleanup that keeps no unneeded tree.
    fn counted_row() -> Whole {
        let whole = spoken();
        whole.publish(&["sign", "camp"]);
        whole.test("used", "echo 9");
        whole.host.config(0, 0);
        whole
    }

    fn read_row(&self) -> [String; 3] {
        ["a", "b", "sub/c"].map(|name| self.read(name))
    }

    /// Ships and lays a release with these texts of `a`, `b` and `sub/c`.
    fn lay_row(&self, [a, b, c]: [&str; 3], holds: &[&str]) {
        let tree = self.made(&[
            ("LEAD.md", "read this\n"),
            ("ops/tick", TICK),
            ("a", a),
            ("b", b),
            ("sub/c", c),
        ]);
        self.ship_tree(&tree, &[holds, &["--urgent", "a made reason"]].concat());
        let said = self.host.pass();
        assert_eq!(self.read("a"), a, "{said}");
    }

    fn stand_row(&self, texts: [&str; 3], holds: &[&str]) {
        self.lay_row(texts, holds);
        self.publish(&["advance"]);
    }

    fn repair(&self, name: &str, text: &str) -> String {
        fs::write(self.at(name), text).unwrap();
        self.revise()
    }

    #[track_caller]
    fn stops_to(&self, release: &str, expected: [&str; 3]) {
        self.publish(&["stop", "camp", release, "it loses rows"]);
        self.host.pass();
        let said = self.host.pass();
        assert_eq!(self.read_row(), expected, "{said}");
    }
}

#[test]
fn each_stop_behind_another_brings_the_campaigns_own_revision_back() {
    let whole = Whole::counted_row();
    let own = whole.repair("b", "mine");
    for n in ["2", "3", "4", "5"] {
        whole.stand_row([n, "mine", "1"], &[&own]);
    }
    whole.stops_to("5", ["4", "mine", "1"]);
    fs::write(whole.at("sub/c"), "2").unwrap();
    whole.stops_to("4", ["3", "mine", "2"]);
    fs::write(whole.at("sub/c"), "3").unwrap();
    whole.stops_to("3", ["2", "mine", "3"]);
    fs::write(whole.at("sub/c"), "4").unwrap();
    whole.stops_to("2", ["1", "mine", "4"]);
}

#[test]
fn a_row_of_stops_joins_a_repair_to_the_tree_that_its_release_began_with() {
    let whole = Whole::counted_row();
    whole.repair("b", "first");
    whole.stand_row(["2", "1", "1"], &[]);
    let own = whole.repair("b", "second");
    whole.stand_row(["3", "second", "1"], &[&own]);
    whole.stops_to("3", ["2", "second", "1"]);
    whole.stops_to("2", ["1", "second", "1"]);
}

#[test]
fn a_row_of_stops_brings_no_repair_back_that_the_campaign_took_out() {
    let whole = Whole::counted_row();
    whole.repair("b", "mine");
    for n in ["2", "3"] {
        whole.stand_row([n, "1", "1"], &[]);
        assert_eq!(whole.read("b"), "mine");
    }
    whole.repair("b", "1");
    whole.stops_to("3", ["2", "1", "1"]);
    whole.stops_to("2", ["1", "1", "1"]);
}

#[test]
fn a_way_back_that_is_revised_replaces_the_earlier_revision_of_its_release() {
    let whole = Whole::counted_row();
    let own = whole.repair("b", "first");
    for n in ["2", "3"] {
        whole.stand_row([n, "first", "1"], &[&own]);
    }
    let harm = whole.say("KIT-STORE-HARM", "back: camp 1\nrest: camp 1\n", 0);
    whole.host.pass();
    assert_eq!(whole.read_row(), ["1", "first", "1"]);
    fs::remove_file(harm).unwrap();
    fs::write(whole.at("b"), "1").unwrap();
    let own = whole.repair("sub/c", "second");
    whole.stand_row(["4", "1", "second"], &[&own]);
    whole.host.pass();
    let back = ["go-back", "whole", "camp", "1", "a made reason"];
    whole.host.top(&back, 0);
    assert_eq!(whole.read_row(), ["1", "1", "second"]);
}

#[test]
fn one_advance_over_two_releases_leaves_the_revision_of_the_first() {
    let whole = Whole::counted_row();
    whole.lay_row(["2", "1", "1"], &[]);
    let own = whole.repair("b", "mine");
    whole.stand_row(["3", "mine", "1"], &[&own]);
    whole.host.pass();
    whole.publish(&["advance"]);
    whole.stand_row(["4", "mine", "1"], &[&own]);
    whole.stops_to("4", ["3", "mine", "1"]);
    whole.stops_to("3", ["2", "mine", "1"]);
}

#[test]
fn a_new_repair_of_an_early_release_outlasts_those_of_stopped_ones() {
    let whole = Whole::counted_row();
    whole.stand_row(["2", "1", "1"], &[]);
    whole.repair("b", "mine");
    for n in ["3", "4", "5"] {
        whole.stand_row([n, "1", "1"], &[]);
    }
    for (n, a) in [("5", "4"), ("4", "3"), ("3", "2"), ("2", "1")] {
        whole.stops_to(n, [a, "mine", "1"]);
    }
    let own = whole.repair("b", "later");
    let stands = || {
        let head = body(&whole.host.dir.join("channel/head.json"));
        head["kits"]["camp"]["stands"]["generation"].to_string()
    };
    whole.stand_row(["6", "later", "1"], &[&own]);
    let first = stands();
    whole.stand_row(["7", "later", "1"], &[]);
    whole.stops_to(&stands(), ["6", "later", "1"]);
    whole.stops_to(&first, ["1", "later", "1"]);
}

#[test]
fn a_stop_behind_others_has_the_revisions_of_the_last_three_releases() {
    // The campaign repairs one file per release for releases 1-4; each following release ships all preceding repairs.
    const REPAIRS: [&str; 4] = ["b", "sub/c", "d", "e"];
    let whole = Whole::new();
    let made = |n: usize| {
        let a = n.to_string();
        let mut files = vec![("LEAD.md", "read this\n"), ("ops/tick", TICK), ("a", &*a)];
        let repairs = REPAIRS.iter().enumerate();
        files.extend(repairs.map(|(at, name)| (*name, if at + 1 < n { "mine" } else { "1" })));
        whole.made(&files)
    };
    whole.ship_tree(&made(1), &[]);
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    whole.test("used", "echo 9");
    whole.host.config(0, 0);
    for (n, name) in (1..).zip(REPAIRS) {
        let own = whole.repair(name, "mine");
        whole.ship_tree(&made(n + 1), &[&own, "--urgent", "a made reason"]);
        whole.host.pass();
        whole.publish(&["advance"]);
        assert_eq!(whole.read("a"), (n + 1).to_string());
    }
    for (n, repair) in [(4, "mine"), (3, "mine"), (2, "mine"), (1, "1")] {
        whole.publish(&["stop", "camp", &(n + 1).to_string(), "it loses rows"]);
        whole.host.pass();
        let said = whole.host.pass();
        let read = [whole.read("a"), whole.read(REPAIRS[n - 1])];
        assert_eq!(read, [n.to_string(), repair.to_owned()], "{said}");
    }
}

/// An open file in each revision keeps its tree behind the `leave`.
#[test]
fn a_stop_behind_a_leave_and_a_join_goes_back_to_the_releases_as_shipped() {
    for open in [false, true] {
        let whole = Whole::counted_row();
        let releases = whole.host.dir.join("store/store/whole.camp/releases");
        let mut readers = Vec::new();
        for n in ["2", "3"] {
            fs::write(whole.at("b"), "mine").unwrap();
            let own = whole.repair("sub/c", n);
            let file = releases.join(&own).join("b");
            readers.extend(open.then(|| fs::File::open(file).unwrap()));
            whole.stand_row([n, "mine", n], &[&own]);
        }
        whole.host.top(&["leave", "whole", "camp"], 0);
        let join = whole.host.path("whole.json");
        whole.host.top(&["join", &join], 0);
        whole.stops_to("3", ["2", "mine", "2"]);
        whole.stops_to("2", ["1", "1", "1"]);
    }
}

const CALL: &str = "`kit-store revise whole camp` ends this wait, by the campaign and once its files are at rest: this release then comes with the campaign's own ";

/// `status` recommends `kit-store revise whole camp` for the `SUMS` conflict. The command lets release 2 proceed with the campaign's `a` and `SUMS`.
#[test]
fn a_wait_for_a_file_that_follows_from_the_others_names_the_call_that_ends_it() {
    let whole = changed(&["SUMS"]);
    let said = whole.host.pass();
    assert!(
        said.contains("both changed SUMS, which is written from the other files")
            && said.contains(CALL),
        "{said}"
    );
    whole.host.top(&["revise", "whole", "camp"], 0);
    whole.host.pass();
    let said = whole.host.pass();
    assert!(!said.contains("were not laid"), "{said}");
    let read = ["a", "b", "SUMS"].map(|name| whole.read(name));
    assert_eq!(read, ["mine\n", "2", "mine\n"]);
}

/// `status` lists both `SUMS` and `b` and reserves the `revise` recommendation for conflicts confined to `renewed` files.
#[test]
fn a_wait_for_a_file_of_the_campaigns_hand_names_no_such_call() {
    let whole = changed(&["SUMS", "b"]);
    let said = whole.host.pass();
    assert!(
        said.contains("both changed SUMS, b") && !said.contains(CALL),
        "{said}"
    );
}
