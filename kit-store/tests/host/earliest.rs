//! `earliest` in a join names the first release that its campaign goes back to.

use super::words::{spoken, three};
use super::*;

const URGENT: [&str; 2] = ["--urgent", "a made reason"];
const NEVER: &str =
    "[ $((GENERATION / 1000)) != 1 ] || { echo release 1 asks a stopped provider; exit 1; }";

/// Release 2 stands over release 1; `ready` refuses a return to release 1.
fn second() -> Whole {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    whole.test("used", "echo 9");
    whole.test("ready", NEVER);
    whole.whole_of("2", &URGENT);
    whole.host.pass();
    whole.publish(&["advance"]);
    assert_eq!(whole.read("a"), "2");
    whole
}

impl Whole {
    fn earliest(&self, n: u64) {
        self.renew(&[("earliest", n.into())]);
    }

    fn stop(&self, n: &str) -> String {
        self.publish(&["stop", "camp", n, "it loses rows"])
    }

    fn holds(&self) -> String {
        self.host.pass();
        self.host.pass();
        self.read("a")
    }

    fn fleet(&self) -> Value {
        let words = ["fleet", &self.host.path("channel.json"), "--json"];
        let said: Value = serde_json::from_str(&self.host.ok(&words)).unwrap();
        said["channels"][0].clone()
    }

    fn goes_back(&self, words: &[&str], status: i32) -> String {
        let all = [&["go-back", "whole", "camp"], words].concat();
        self.host.top(&all, status)
    }
}

#[test]
fn a_stop_leads_no_campaign_ahead_of_its_earliest_release_and_the_cure_goes_in() {
    let whole = second();
    whole.test("ready", "exit 0");
    whole.earliest(2);
    let said = whole.stop("2");
    let why = "made-host: whole/camp can stay with release 2: the way back leads to release 1, and it goes back to none ahead of release 2";
    assert!(said.contains(why), "{said}");
    assert_eq!(whole.holds(), "2");
    let target = "store/store/whole.camp/subscriptions/whole/camp/desired.json";
    let target = json_at(&whole.host.dir.join(target));
    assert_eq!(target["release"]["generation"], 2000, "{target}");
    let said = whole.host.top(&["status"], 0);
    let own = "this campaign goes back to none ahead of release 2, by `earliest` in its join";
    assert!(
        said.contains(own) && !said.contains("fault since"),
        "{said}"
    );
    let stays = &whole.fleet()["stays"][0];
    assert_eq!(stays["kind"], "publisher", "{stays}");
    assert!(stays["why"].as_str().unwrap().contains(own), "{stays}");
    whole.whole_of("4", &[]);
    assert_eq!(whole.holds(), "4");
}

#[test]
fn a_way_back_that_ready_refuses_gives_way_once_the_join_names_its_earliest_release() {
    for (begun, cure) in [
        ("stop", Some(4)),
        ("go-back", Some(3)),
        ("harm", Some(3)),
        ("stop", None),
    ] {
        let whole = second();
        match begun {
            "stop" => drop(whole.stop("2")),
            "go-back" => drop(whole.goes_back(&["1", "it loses rows"], 0)),
            _ => {
                let harm = whole.say("KIT-STORE-HARM", "back: camp 1\n", 5);
                whole.host.pass();
                fs::remove_file(harm).unwrap();
            }
        }
        assert_eq!(whole.holds(), "2", "{begun}");
        if let Some(cure) = cure {
            whole.whole_of("4", &[]);
            assert_eq!(whole.holds(), "2");
            let said = whole.host.top(&["status"], 0);
            let why = format!("Release {cure} comes behind the way back to release 1, which the campaign's `ready` has refused since ");
            assert!(said.contains(&why), "{said}");
            let trial = &whole.fleet()["trials"][0];
            assert_eq!(trial["kind"], "campaign", "{trial}");
        }
        whole.earliest(2);
        whole.test("ready", "exit 0");
        let now = if cure.is_some() { "4" } else { "2" };
        assert_eq!(whole.holds(), now, "{begun}");
        let said = whole.host.top(&["status"], 0);
        assert!(!said.contains("The files of release 1"), "{said}");
        if cure.is_none() {
            whole.whole_of("4", &[]);
            assert_eq!(whole.holds(), "4");
        }
    }
}

#[test]
fn a_way_back_that_a_word_holds_names_no_refusal_of_ready() {
    let whole = second();
    whole.stop("2");
    assert_eq!(whole.holds(), "2");
    let hold = whole.say("KIT-STORE-HOLD", "", 5);
    whole.whole_of("4", &[]);
    assert_eq!(whole.holds(), "2");
    let said = whole.host.top(&["status"], 0);
    let word = said.contains("KIT-STORE-HOLD") && !said.contains("`ready` has refused");
    assert!(word, "{said}");
    fs::remove_file(hold).unwrap();
    whole.test("ready", "exit 0");
    assert_eq!(whole.holds(), "4");
}

/// Raising c1's `earliest` to 2 while release 1 is on hold keeps c1 on release 2 after the hold is removed.
#[test]
fn a_program_stays_where_its_way_back_waited_for_the_checks() {
    let fleet = Fleet::new();
    fleet.ship(2, "*");
    fleet.settle();
    let hold = fleet.hold("c1", 1);
    fleet.publish("stop", &["tool", "2", "it loses rows"]);
    let runs = || {
        fleet.round();
        fleet.round();
        fleet.runs()
    };
    assert_eq!(runs(), [2, 1, 1, 1, 1]);
    let file = fleet.host.dir.join("c1.json");
    change(&file, |join| join["earliest"] = 2.into());
    looked::passes(&fleet.on(1, &["join", file.to_str().unwrap()]));
    fs::remove_file(hold).unwrap();
    assert_eq!(runs(), [2, 1, 1, 1, 1]);
    let said = fleet.pass(1);
    assert!(said.contains("release 1 stays out"), "{said}");
    fleet.ship(4, "*");
    assert_eq!(runs(), [4; 5]);
}

/// With a way back to release 2, c1 stays on release 4 when release 3 advances to `*` and `earliest` is 4. With `earliest` 3 it takes release 3.
#[test]
fn a_release_behind_the_way_back_comes_unless_it_is_ahead_of_the_earliest_one() {
    for (earliest, runs) in [(4, 4), (3, 3)] {
        let fleet = Fleet::new();
        fleet.ship(2, "*");
        fleet.settle();
        fleet.ship(3, "h2 / *");
        fleet.round();
        fleet.ship(4, "h1 / *");
        fleet.round();
        assert_eq!(fleet.runs(), [4, 3, 2, 2, 2]);
        let hold = fleet.hold("c1", 1);
        fleet.publish("stop", &["tool", "4", "it loses rows"]);
        fleet.round();
        let file = fleet.host.dir.join("c1.json");
        change(&file, |join| join["earliest"] = earliest.into());
        looked::passes(&fleet.on(1, &["join", file.to_str().unwrap()]));
        fs::remove_file(hold).unwrap();
        fleet.work(2, 5);
        fleet.round();
        let said = fleet.advance();
        assert!(said.contains("release 3 goes on to *"), "{said}");
        fleet.round();
        fleet.round();
        assert_eq!(fleet.runs(), [runs, 3, 3, 3, 3], "{earliest}");
    }
}

#[test]
fn a_word_and_a_hand_lead_to_no_release_ahead_of_the_earliest_one() {
    let whole = three();
    let file = whole.host.dir.join("whole.json");
    change(&file, |join| join["earliest"] = 0.into());
    let said = whole.host.top(&["join", file.to_str().unwrap()], 1);
    let why = "`earliest`: expected the number of a release";
    assert!(said.contains(why), "{said}");
    for (least, words) in [(3, &["it loses rows"][..]), (2, &["1", "it loses rows"])] {
        whole.earliest(least);
        let said = whole.goes_back(words, 1);
        let to = least - 1;
        let why = format!("release {to} is no way back here. This campaign goes back to none ahead of release {least}, by `earliest` in its join");
        assert!(said.contains(&why), "{said}");
    }
    let harm = whole.say("KIT-STORE-HARM", "back: camp 1\n", 5);
    let said = whole.host.pass();
    let why = "way back of whole/camp: release 1 is no way back here. This campaign goes back to none ahead of release 2";
    assert!(said.contains(why), "{said}");
    assert_eq!(whole.read("a"), "3");
    fs::remove_file(harm).unwrap();
    assert!(!whole.host.pass().contains("way back of whole/camp"));
    whole.goes_back(&["it loses rows"], 0);
    assert_eq!(whole.read("a"), "2");
    let said = whole.goes_back(&["it loses more"], 1);
    let why = "nothing ran here ahead of release 2, so name the release to go back to";
    assert!(said.contains(why), "{said}");
    assert_eq!(whole.read("a"), "2");
}
