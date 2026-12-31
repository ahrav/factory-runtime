//! `ready` refuses a way back for good by its last line `never REASON`.

use super::words::{last_stands, spoken};
use super::*;

const URGENT: [&str; 2] = ["--urgent", "a made reason"];
const NEVER: &str = "never release 1 asks a stopped provider";
const TURN: &str = "This way back comes ahead of each later release until `ready` lets it by or ends with `never REASON`";

/// Release 2 stands over release 1. `ready` refuses release 1 with the text of `reason`.
fn second() -> Whole {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    whole.test("used", "echo 9");
    let ready = "[ $((GENERATION / 1000)) != 1 ] || { cat ../reason; exit 1; }";
    whole.test("ready", ready);
    whole.whole_of("2", &URGENT);
    whole.host.pass();
    whole.publish(&["advance"]);
    assert_eq!(whole.read("a"), "2");
    whole
}

impl Whole {
    fn says(&self, words: &str) {
        fs::write(self.host.dir.join("reason"), words).unwrap();
    }

    fn stop(&self, n: &str) {
        self.publish(&["stop", "camp", n, "it loses rows"]);
    }

    fn runs_now(&self) -> String {
        self.host.pass();
        self.host.pass();
        self.read("a")
    }
}

#[test]
fn a_way_back_that_ready_refuses_for_good_holds_no_later_release() {
    for begun in ["stop", "stop under a freeze", "go-back", "harm"] {
        let whole = second();
        whole.says("release 1 asks a stopped provider");
        match begun {
            "stop" => whole.stop("2"),
            "stop under a freeze" => {
                whole.publish(&["freeze", "a doubt"]);
                whole.stop("2");
                whole.publish(&["lift"]);
            }
            "go-back" => {
                let words = ["go-back", "whole", "camp", "1", "it loses rows"];
                whole.host.top(&words, 0);
            }
            // The end of the file would call the way back off, so another word lets release 4 by.
            _ => {
                whole.say("KIT-STORE-HARM", "back: camp 1\n", 9);
                whole.say("KIT-STORE-REST", "rest: camp 3\n", 5);
            }
        }
        assert_eq!(whole.runs_now(), "2", "{begun}");
        let said = whole.host.top(&["status"], 0);
        assert!(said.contains(TURN), "{begun}: {said}");
        whole.whole_of("4", &[]);
        assert_eq!(
            whole.runs_now(),
            "2",
            "{begun}: the way back waits for its moment"
        );
        whole.says(NEVER);
        assert_eq!(whole.runs_now(), "4", "{begun}");
        let said = whole.host.top(&["status"], 0);
        assert!(!said.contains("The files of release 1"), "{said}");
    }
}

#[test]
fn a_campaign_that_refuses_its_way_back_for_good_waits_for_the_publisher() {
    let whole = second();
    whole.says(NEVER);
    whole.stop("2");
    assert_eq!(whole.runs_now(), "2");
    let record = whole.host.dir.join("store/lays/whole.camp.json");
    change(&record, |held| {
        held["refusal"]["since"] = ago(48 * 60).into()
    });
    let said = whole.host.pass();
    let why = "The files of release 1 are refused by the campaign for good, since ";
    assert!(said.contains(why) && said.contains(NEVER), "{said}");
    assert!(
        !said.contains(TURN) && !said.contains("fault since"),
        "{said}"
    );
    let words = ["fleet", &whole.host.path("channel.json"), "--json"];
    let fleet: Value = serde_json::from_str(&whole.host.ok(&words)).unwrap();
    let stays = &fleet["channels"][0]["stays"][0];
    assert_eq!(
        (&stays["release"], &stays["kind"]),
        (&json!(2), &json!("publisher")),
        "{stays}"
    );
}

/// The host reports `fault since` when the full `ready` output ends with `NEVER` beyond the record boundary.
#[test]
fn a_word_that_the_record_does_not_show_whole_counts_as_any_other_last_line() {
    let line = "a job of the campaign is at work in a long path ".repeat(5);
    let behind = format!("{}{NEVER}", format!("{line}\n").repeat(9));
    let [x, z] = [("x", 1900), ("z", 200)].map(|(c, n)| c.repeat(n));
    let inside = format!("{x}\nnever {z}\nlater 2099-12-26T08:00Z a set");
    let hold = "KIT-STORE-HOLD-x\nnever again here";
    for (words, fault) in [(&*behind, true), (&*inside, false), (hold, false)] {
        let whole = second();
        match words == hold {
            true => drop(whole.say(hold, "", 5)),
            false => whole.says(words),
        }
        whole.stop("2");
        whole.host.pass();
        whole.whole_of("4", &[]);
        last_stands(&whole, 4);
        assert_eq!(whole.runs_now(), "2", "{words}");
        let record = whole.host.dir.join("store/lays/whole.camp.json");
        change(&record, |held| {
            held["refusal"]["since"] = ago(48 * 60).into()
        });
        let said = whole.host.pass();
        let moment = "wait for a moment that cuts nothing";
        assert!(said.contains(moment), "{said}");
        assert_eq!(said.contains("fault since"), fault, "{said}");
    }
}

#[test]
fn a_second_way_back_that_is_refused_for_good_holds_no_later_release_either() {
    let whole = second();
    whole.says(NEVER);
    whole.stop("2");
    whole.whole_of("4", &[]);
    assert_eq!(whole.runs_now(), "4");
    whole.stop("4");
    assert_eq!(whole.runs_now(), "4");
    whole.whole_of("5", &[]);
    assert_eq!(whole.runs_now(), "5");
}

/// When the cure stands, it preserves the local change to `b` from release 2.
#[test]
fn a_cure_that_stands_keeps_the_change_in_the_release_that_lies_here() {
    let whole = second();
    whole.says(NEVER);
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    whole.host.pass();
    whole.stop("2");
    assert_eq!(whole.runs_now(), "2");
    whole.whole_of("4", &[]);
    last_stands(&whole, 4);
    assert_eq!(whole.runs_now(), "4", "{}", whole.host.top(&["status"], 0));
    assert_eq!(whole.read("b"), "mine");
}
