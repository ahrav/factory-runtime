//! A release waiting for the campaign's go lapses after three days. A matching go still opens the lapsed release.

use super::*;
use std::time::{Duration, SystemTime};
use words::sha256_of;

const HOUR: u64 = 3600;
const THREE_DAYS: i64 = 3 * 24 * 60;
const URGENT: [&str; 2] = ["--urgent", "a made reason"];
const LAPSED: &str = "since no word of the campaign came in three days";
const LEAD: (&str, &str) = ("LEAD.md", "read this\n");
const TICK_1: (&str, &str) = ("ops/tick", "echo own tick");

impl Whole {
    fn record(&self) -> PathBuf {
        self.host.dir.join("store/lays/whole.camp.json")
    }

    fn refusal(&self) -> Value {
        json_at(&self.record())["refusal"].clone()
    }

    fn owes_since(&self, minutes: i64) {
        change(&self.record(), |held| {
            let owes = held.pointer_mut("/refusal/owes").unwrap();
            owes["since"] = ago(minutes).into();
        });
    }

    fn state(&self) -> PathBuf {
        self.host.dir.join("store/state.json")
    }

    fn back_since(&self, hours: i64) {
        change(&self.state(), |state| {
            let harms = state["harms"].as_object_mut().unwrap();
            assert_eq!(harms.len(), 1, "{harms:?}");
            harms.values_mut().next().unwrap()[1] = ago(hours * 60).into();
        });
    }
}

#[test]
fn a_go_that_nobody_gives_lapses_after_three_days_and_still_opens_the_release() {
    let whole = words::spoken();
    let go = whole.waits_for("KIT-STORE-GO").join("KIT-STORE-GO");
    whole.next("2");
    let said = whole.host.pass();
    assert!(said.contains("waits for the campaign's go"), "{said}");
    assert!(said.contains(". It lapses at 20"), "{said}");
    whole.owes_since(THREE_DAYS - 1);
    let said = whole.host.pass();
    assert!(!said.contains(LAPSED), "{said}");
    whole.owes_since(THREE_DAYS);
    whole.host.top(&["pass"], 0);
    let said = whole.host.pass();
    assert!(said.contains("camp holds release 1"), "{said}");
    assert!(
        said.contains("camp release 2 lapsed at 20") && said.contains(LAPSED),
        "{said}"
    );
    let line = format!("A line `camp release 2` in {} still opens it", go.display());
    assert!(said.contains(&line), "{said}");
    let offer = whole.offers();
    assert!(
        offer.contains("It lapsed at 20") && offer.contains("Go: echo 'camp release 2' > "),
        "{offer}"
    );
    assert_eq!(whole.read("a"), "1");
    whole.next("3");
    let said = whole.host.pass();
    assert!(
        said.contains("camp release 3 waits for the campaign's go") && !said.contains(LAPSED),
        "{said}"
    );
    whole.owes_since(THREE_DAYS);
    whole.host.pass();
    says(&go, "camp release 3\n").unwrap();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "3", "{said}");
}

#[test]
fn a_release_that_waits_for_the_line_of_a_pin_lapses_and_lays_nothing() {
    let whole = words::spoken();
    fs::write(
        whole.host.dir.join("pins.tsv"),
        "a\tthe look of the landing\tit ends at 12\n",
    )
    .unwrap();
    whole.renew(&[("pins", "pins.tsv".into())]);
    whole.next("2");
    let said = whole.host.pass();
    assert!(said.contains("keeps the campaign's pins: "), "{said}");
    assert!(said.contains(". It lapses at 20"), "{said}");
    whole.owes_since(THREE_DAYS - 1);
    let hold = whole.say("KIT-STORE-HOLD", "", 5);
    whole.host.pass();
    assert_eq!(whole.refusal()["owes"], Value::Null);
    fs::remove_file(hold).unwrap();
    whole.host.pass();
    let owed = whole.refusal()["owes"]["since"].clone();
    assert!(owed.as_str().unwrap() > ago(5).as_str(), "{owed}");
    whole.owes_since(THREE_DAYS);
    whole.host.top(&["pass"], 0);
    let said = whole.host.pass();
    assert!(
        said.contains("camp release 2 lapsed at 20") && said.contains(LAPSED),
        "{said}"
    );
    assert!(said.contains("a line `rest: camp 2`"), "{said}");
    assert_eq!(whole.read("a"), "1");
    whole.say("KIT-STORE-REST", "rest: camp 2\n", 0);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
}

#[test]
fn a_lapse_behind_a_found_sum_is_no_fault_of_the_host() {
    let whole = words::spoken();
    let run = whole.host.dir.join("run");
    directory(&run).unwrap();
    whole.renew(&[("search", json!({"places": [run]}))]);
    let sum = sha256_of("1");
    script(&run.join("order.sh"), &format!("[ {} = x ]", &sum[..16]));
    whole.next("2");
    let said = whole.host.pass();
    assert!(said.contains("holds the sum of a file"), "{said}");
    change(&whole.record(), |held| {
        held["refusal"]["since"] = ago(THREE_DAYS).into();
    });
    let said = whole.host.pass();
    assert!(
        said.contains("has waited for the campaign's moment"),
        "{said}"
    );
    whole.owes_since(THREE_DAYS);
    whole.host.pass();
    let said = whole.host.pass();
    assert!(said.contains(LAPSED), "{said}");
    assert!(
        !said.contains("has waited for the campaign's moment"),
        "{said}"
    );
    assert_eq!(whole.read("a"), "1");
}

#[test]
fn an_urgent_release_waits_for_the_word_without_an_end() {
    let whole = words::spoken();
    whole.publish(&["sign", "camp"]);
    whole.waits_for("KIT-STORE-GO");
    let files = [LEAD, TICK_1, ("a", "2"), ("b", "1"), ("sub/c", "1")];
    whole.ship_on(&files, &URGENT);
    whole.host.pass();
    whole.owes_since(10 * 24 * 60);
    let said = whole.host.pass();
    assert!(
        said.contains("waits for the campaign's go") && !said.contains("lapse"),
        "{said}"
    );
    let owes = &whole.refusal()["owes"];
    assert!(
        owes["since"].is_string() && owes["lapses"].is_null(),
        "{owes}"
    );
}

fn first_asks_for_a_go() -> (Fleet, PathBuf) {
    let (fleet, _) = owed::five_pages();
    let intake = fleet.host.dir.join("intake");
    directory(&intake).unwrap();
    let go = intake.join("KIT-STORE-GO");
    let join = fleet.host.dir.join("one.json");
    change(&join, |join| join["go"] = go.to_str().unwrap().into());
    let out = fleet.on(1, &["join", join.to_str().unwrap()]);
    assert!(out.status.success(), "{out:?}");
    (fleet, go)
}

fn lapses(fleet: &Fleet) {
    let record = fleet.host.dir.join("store-1/lays/one.page.json");
    change(&record, |held| {
        let owes = held.pointer_mut("/refusal/owes").unwrap();
        owes["since"] = ago(THREE_DAYS).into();
    });
    let said = fleet.pass(1);
    assert!(said.contains(LAPSED), "{said}");
}

#[test]
fn a_lapse_at_the_first_host_sends_the_trial_to_one_more_host_alone() {
    let (fleet, go) = first_asks_for_a_go();
    let second = fleet.draft("second", "second");
    fleet.ship_draft(&second, &["--stages", "h1 / *", "--rest", "60"]);
    fleet.pass(1);
    let said = fleet.advance();
    assert!(said.contains("page release 2 waits at h1: "), "{said}");
    lapses(&fleet);
    let alone = "goes on to h2 alone, without h1: its offer lapsed at 20";
    let said = fleet.says();
    assert!(said.contains(alone), "{said}");
    let said = fleet.advance();
    assert!(said.contains(&format!("page release 2 {alone}")), "{said}");
    let said = fleet.advance();
    assert!(said.contains("page release 2 waits at h1 h2: "), "{said}");
    fleet.round();
    assert_eq!([fleet.page("one"), fleet.page("three")], ["first", "first"]);
    assert_eq!(fleet.page("two"), "second");
    fleet.age(2, 90);
    fleet.pass(2);
    let said = fleet.advance();
    assert!(
        said.contains("page release 2 goes on without h1: its offer lapsed at 20")
            && said.contains("page release 2 goes on to *"),
        "{said}"
    );
    fleet.round();
    (2..=5).for_each(|n| fleet.age(n, 90));
    fleet.round();
    let said = fleet.advance();
    assert!(said.contains("page release 2 stands"), "{said}");
    assert_eq!([fleet.page("one"), fleet.page("five")], ["first", "second"]);
    says(&go, "page release 2\n").unwrap();
    fleet.pass(1);
    assert_eq!(fleet.page("one"), "second");
}

#[test]
fn a_lapse_with_no_other_host_left_keeps_the_trial_open_and_calls_nobody() {
    let (fleet, go) = first_asks_for_a_go();
    let second = fleet.draft("second", "second");
    fleet.ship_draft(&second, &["--stages", "h1", "--rest", "60"]);
    fleet.pass(1);
    lapses(&fleet);
    let said = fleet.advance();
    assert!(
        said.contains("page release 2 waits at h1: h1: its offer lapsed at 20"),
        "{said}"
    );
    let row = fleet.host.row("page", 2);
    assert_eq!([&row["verdict"], &row["kind"]], ["waits", "campaign"]);
    fleet.at_stage_for(26 * 60);
    let none: [&str; 0] = [];
    assert_eq!(fleet.host.faults_of_ours(), none);
    says(&go, "page release 2\n").unwrap();
    fleet.pass(1);
    fleet.age(1, 90);
    fleet.pass(1);
    let said = fleet.advance();
    assert!(said.contains("page release 2 stands"), "{said}");
    fleet.round();

    let third = fleet.draft("third", "third");
    fleet.ship_draft(&third, &["--stages", "h1 / *", "--rest", "60"]);
    fleet.pass(1);
    lapses(&fleet);
    fleet.publish("freeze", &["a doubt"]);
    let said = fleet.advance();
    assert!(
        said.contains("page release 3 waits: it is frozen"),
        "{said}"
    );
}

#[test]
fn fleet_names_what_a_campaign_owes_from_its_second_day_until_it_lapses() {
    let whole = words::spoken();
    whole.publish(&["sign", "camp"]);
    let host = &whole.host;
    let waited = |minutes: i64, why: Option<&str>| {
        change(&whole.record(), |held| {
            let refusal = &mut held["refusal"];
            refusal["since"] = ago(minutes).into();
            if refusal["asks"].is_object() {
                refusal["asks"]["since"] = ago(minutes).into();
            }
            refusal["owes"]["since"] = ago(minutes).into();
        });
        change(&whole.state(), |state| state["reported"] = Value::Null);
        host.pass();
        let mut fleet = host.command();
        let out = fleet.args(["fleet", &host.path("channel.json")]).output();
        let said = text(&out.unwrap().stdout);
        let said = said
            .lines()
            .filter(|line| line.contains(" has waited since "));
        let said: Vec<_> = said.collect();
        let start = "WAITS for the campaign's word: made-host: whole/camp: release ";
        match why {
            None => assert!(said.is_empty(), "{minutes}: {said:?}"),
            Some(why) => {
                assert_eq!(said.len(), 1, "{minutes}: {said:?}");
                for part in [start, why, ", until 20"] {
                    assert!(said[0].contains(part), "{minutes}: {said:?}");
                }
            }
        }
    };
    let day = 24 * 60;
    fs::write(host.dir.join("pins.tsv"), "a\tthe look\tit ends at 12\n").unwrap();
    whole.renew(&[("pins", "pins.tsv".into())]);
    whole.next("2");
    host.pass();
    let pins = Some("keeps the campaign's pins: ");
    for (minutes, why) in [(61, None), (day + 1, pins), (THREE_DAYS + 1, None)] {
        waited(minutes, why);
    }
    whole.waits_for("KIT-STORE-GO");
    whole.next("3");
    host.pass();
    let go = Some("release 3 waits for the campaign's go");
    for (minutes, why) in [(61, None), (day + 1, go), (THREE_DAYS + 1, None)] {
        waited(minutes, why);
    }
}

fn back_at_2(body: &str) -> Whole {
    let whole = words::three();
    whole.say("KIT-STORE-HARM-a-look-stops.md", body, 5);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
    whole
}

#[test]
fn a_harm_ends_a_day_after_the_way_back_that_it_asked_for() {
    let whole = back_at_2("Take it back.\n\nback: camp 2\n");
    whole.whole_of("4", &URGENT);
    whole.host.pass();
    let said = whole.host.pass();
    assert!(
        said.contains("holds each lay until 20")
            && said.contains("a day after the way back that it asked for"),
        "{said}"
    );
    whole.back_since(23);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    whole.back_since(24);
    let said = whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("d")], ["4", "3"], "{said}");
    let ended = "holds nothing, since the campaign went back a day ago as it asked";
    let said = whole.host.pass();
    assert!(said.contains(ended), "{said}");
    for a in ["4", "5", "6"] {
        whole.whole_of(a, &URGENT);
        whole.host.pass();
        whole.host.pass();
        assert_eq!(whole.read("a"), a);
    }
    whole.say("KIT-STORE-HARM-a-look-stops.md", "back: camp 2\n", 0);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
}

#[test]
fn the_release_of_a_harm_stays_away_behind_the_end_of_the_harm() {
    let whole = back_at_2("back: camp 2\n");
    whole.host.pass();
    whole.back_since(24);
    for _ in 0..3 {
        whole.host.pass();
        assert_eq!(whole.read("a"), "2");
    }
    let said = whole.host.pass();
    assert!(said.contains("holds nothing, since"), "{said}");
}

#[test]
fn a_harm_that_is_written_again_and_another_harm_stand() {
    let whole = back_at_2("back: camp 2\n");
    whole.whole_of("4", &URGENT);
    whole.back_since(25);
    whole.say("KIT-STORE-HARM-a-look-stops.md", "back: camp 2\nstill\n", 1);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    whole.back_since(25);
    let other = whole.say("KIT-STORE-HARM-another.md", "It stops the look.\n", 0);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    fs::remove_file(other).unwrap();
    whole.host.pass();
    assert_eq!(whole.read("a"), "4");
}

#[test]
fn a_harm_stands_without_an_end_until_all_that_it_asks_for_is_done() {
    for body in [
        "It stops the look.\n",
        "back: camp 2\nback: camp two or three\n",
        "back: camp two or three\nback: camp 2\n",
        "back: camp 2\nback: another 1\n",
    ] {
        let whole = words::three();
        whole.say("KIT-STORE-HARM", body, 30 * 24 * HOUR);
        whole.whole_of("4", &URGENT);
        whole.host.pass();
        let said = whole.host.pass();
        assert_eq!(json_at(&whole.state())["harms"], Value::Null, "{body}");
        assert!(
            said.contains("until a day after each way back that it asks for is done"),
            "{body}: {said}"
        );
    }
    let whole = words::three();
    whole.test("ready", "echo a job is at work; exit 1");
    whole.say("KIT-STORE-HARM", "back: camp 2\n", 5);
    whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    assert_eq!(json_at(&whole.state())["harms"], Value::Null);
    whole.test("ready", "exit 0");
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    let harms = &json_at(&whole.state())["harms"];
    let since = harms["whole/KIT-STORE-HARM"][1].as_str().unwrap();
    let said = Command::new("date").args(["-d", since, "+%s"]).output();
    let since: u64 = text(&said.unwrap().stdout).parse().unwrap();
    let since = SystemTime::UNIX_EPOCH + Duration::from_secs(since);
    assert!(since.elapsed().is_ok_and(|ago| ago.as_secs() < 60));
}

/// The first host never takes the cure of a harm, and the offer lapses there. Rejects an `advance` that frees the kit for the next host and does not
/// say that no host has shown the cure yet.
#[test]
fn a_cure_that_lapses_frees_its_kit_and_advance_says_that_no_host_has_shown_it() {
    let (fleet, _) = first_asks_for_a_go();
    let cure = fleet.draft("cure", "cure");
    fleet.ship_draft(&cure, &["--stages", "h1 / *", "--rest", "60"]);
    fleet.pass(1);
    lapses(&fleet);
    let out = fleet.call("stop", &["page", "1", "it loses rows"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let said = fleet.advance();
    assert!(
        said.contains("goes on to h2 alone, without h1")
            && said.contains("page is free for its cure, which goes to its next host before any has shown that it is good")
            && said.contains("No host whose store is 0.3.42 or later begins with page release 1"),
        "{said}"
    );
    fleet.round();
    assert_eq!(fleet.page("two"), "cure");
}

/// The next host has said nothing for an hour as the offer lapses. Rejects a trial that goes on to that host, where nobody would answer it either.
#[test]
fn a_lapsed_offer_passes_over_a_host_that_is_silent() {
    let (fleet, _) = first_asks_for_a_go();
    let second = fleet.draft("second", "second");
    fleet.ship_draft(&second, &["--stages", "h1 / *", "--rest", "60"]);
    fleet.pass(1);
    lapses(&fleet);
    change(&fleet.host.dir.join("channel/hosts/h2.json"), |report| {
        report["at"] = ago(60).into()
    });
    let said = fleet.advance();
    assert!(
        said.contains("page release 2 goes on to h3 alone, without h1"),
        "{said}"
    );
}

/// The release stands in one channel, and the one host of the other channel never took the offer. Rejects a trial that waits there for one more
/// host, since the hosts of both channels have shown the release.
#[test]
fn a_lapse_holds_no_release_that_stands_in_another_channel() {
    let (fleet, both) = gate::two_channels();
    let host = &fleet.host;
    let [other, key] = ["other.json", "key"].map(|name| host.path(name));
    host.ok(&[
        "ship",
        &both,
        &key,
        "tool",
        "v1",
        &fleet.draft_of("two"),
        "says",
        "--urgent",
        "a rush",
        "--uses",
        "1",
    ]);
    (1..=2).for_each(|n| drop(fleet.pass(n)));
    fleet.work(1, 1);
    fleet.pass(1);
    change(&host.dir.join("other/hosts/h2.json"), |report| {
        let trials = report["trials"].as_array_mut().unwrap();
        for trial in trials.iter_mut().filter(|trial| trial["release"] == 2) {
            (trial["verdict"], trial["why"]) = ("lapsed".into(), "its offer lapsed".into());
        }
    });
    host.ok(&["freeze", &other, &key, "a bad hour"]);
    let said = host.ok(&["advance", &both, &key]);
    assert_eq!(said.matches("release 2 stands").count(), 1, "{said}");
    fleet.pass(1);
    host.ok(&["lift", &other, &key]);
    let said = host.ok(&["advance", &both, &key]);
    assert!(
        said.contains("release 2 goes on without h2: its offer lapsed")
            && said.contains("release 2 stands"),
        "{said}"
    );
}

/// The campaign wrote its go, and the store cannot read the file. Rejects a store that lets the offer lapse over the campaign's own word, and one
/// that names no reason.
#[test]
fn an_offer_does_not_lapse_over_a_go_file_that_nobody_reads() {
    let whole = words::spoken();
    let go = whole.waits_for("KIT-STORE-GO").join("KIT-STORE-GO");
    whole.next("2");
    whole.host.pass();
    assert!(whole.refusal()["owes"]["lapses"].is_string());
    says(&go, "camp release 2\n").unwrap();
    fs::set_permissions(&go, Permissions::from_mode(0o000)).unwrap();
    let said = whole.host.pass();
    assert!(
        said.contains("KIT-STORE-GO: Permission denied") && said.contains(", so nobody reads"),
        "{said}"
    );
    assert_eq!(whole.refusal()["owes"], Value::Null);
    let link = go.with_file_name("led");
    fs::set_permissions(&go, Permissions::from_mode(0o644)).unwrap();
    fs::rename(&go, &link).unwrap();
    std::os::unix::fs::symlink(&link, &go).unwrap();
    whole.host.pass();
    assert_eq!(whole.refusal()["owes"], Value::Null);
    fs::rename(&link, &go).unwrap();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
}

/// The state that names the urgent releases is lost while such a one waits. Rejects a store that gives the wait an end then.
#[test]
fn an_urgent_release_waits_without_an_end_behind_a_lost_state() {
    let whole = words::spoken();
    whole.publish(&["sign", "camp"]);
    whole.waits_for("KIT-STORE-GO");
    let files = [LEAD, TICK_1, ("a", "2"), ("b", "1"), ("sub/c", "1")];
    whole.ship_on(&files, &URGENT);
    whole.host.pass();
    fs::remove_file(whole.state()).unwrap();
    whole.host.pass();
    assert_eq!(json_at(&whole.state())["urgent"], json!({}));
    whole.owes_since(10 * 24 * 60);
    let said = whole.host.pass();
    assert!(!said.contains("lapse"), "{said}");
    assert!(whole.refusal()["owes"]["lapses"].is_null());
}

/// Two harms ask for two ways back while a job holds up the first one, and the campaign ends at the earlier release. Rejects a store that holds
/// each lay for good then, since no word leads up again to the later release that one of them named.
#[test]
fn two_harms_with_two_ways_back_both_end() {
    for (first, second) in [("1", "2"), ("2", "1")] {
        let whole = words::three();
        whole.test("ready", "echo a job is at work; exit 1");
        let back = |to: &str| format!("back: camp {to}\n");
        whole.say("KIT-STORE-HARM-first", &back(first), 50);
        whole.host.pass();
        whole.say("KIT-STORE-HARM-second", &back(second), 5);
        whole.host.pass();
        assert_eq!(whole.read("a"), "3");
        whole.test("ready", "exit 0");
        (0..3).for_each(|_| drop(whole.host.pass()));
        assert_eq!(whole.read("a"), "1");
        let state = json_at(&whole.state());
        let harms = state["harms"].as_object().map_or(0, |harms| harms.len());
        assert_eq!(harms, 2, "{first} {second}: {state}");
    }
}

/// The way back of one harm was taken up and never laid, as where the archive of its release gave no tree, and that of a later one was done.
/// Rejects a store that ends both of them.
#[test]
fn a_harm_ends_only_where_its_own_way_back_led() {
    let whole = back_at_2("back: camp 2\n");
    whole.say("KIT-STORE-HARM-first", "back: camp 1\n", 500);
    let words = ["whole/camp", "KIT-STORE-HARM-first", "camp 1"];
    change(&whole.state(), |state| {
        let asked = state["asked"][words[0]].as_array_mut().unwrap();
        asked.push(json!([words[1], words[2], ago(8)]));
        state["led"][words.join("\t")] = 1.into();
    });
    whole.host.pass();
    let state = json_at(&whole.state());
    assert_eq!(state["led"][words.join("\t")], 1, "{state}");
    let harms = state["harms"].as_object().unwrap();
    let harms: Vec<_> = harms.keys().collect();
    assert_eq!(harms, ["whole/KIT-STORE-HARM-a-look-stops.md"], "{state}");
}

/// One shipment is on trial in two channels at one host, and its offer lapses. Rejects an `advance` that sends it to one more host in each
/// channel, since nobody has shown the release, and one that leaves the second channel behind once that host has.
#[test]
fn a_lapse_in_two_channels_sends_the_trial_to_one_host_for_both() {
    let (fleet, both) = gate::two_channels();
    let host = &fleet.host;
    fleet.add(3, "channel.json");
    fleet.pass(3);
    let key = host.path("key");
    let tree = fleet.draft_of("two");
    let stages = ["--stages", "h1 / *", "--uses", "1"];
    let words = ["ship", &both, &key, "tool", "v1", &tree, "says"];
    host.ok(&[&words[..], &stages].concat());
    fleet.pass(1);
    change(&host.dir.join("channel/hosts/h1.json"), |report| {
        let trials = report["trials"].as_array_mut().unwrap();
        for trial in trials.iter_mut().filter(|trial| trial["release"] == 2) {
            (trial["verdict"], trial["why"]) = ("lapsed".into(), "its offer lapsed".into());
        }
    });
    let advance = || host.ok(&["advance", &both, &key]);
    let runs = |n: u32| {
        let data = fleet.on(n, &["status", "--json"]);
        let data: Value = serde_json::from_slice(&data.stdout).unwrap();
        let rows = data["campaigns"].as_array().unwrap();
        let row = rows.iter().find(|row| row["subscription"]["kit"] == "tool");
        let row = row.unwrap();
        let own = || Some(row["exercised"].as_u64()? / 1000);
        row["release"].as_u64().or_else(own).unwrap()
    };
    let said = advance();
    assert_eq!(said.matches(" alone, without ").count(), 1, "{said}");
    assert!(said.contains("release 2 goes on to h3 alone"), "{said}");
    let said = advance();
    assert!(!said.contains(" alone, without "), "{said}");
    (2..=3).for_each(|n| drop(fleet.pass(n)));
    assert_ne!(runs(2), 2);
    assert_eq!(runs(3), 2);
    fleet.work(3, 1);
    fleet.pass(3);
    // Its good word counts in neither channel once it is silent.
    let on = "release 2 goes on to *";
    let third = host.dir.join("channel/hosts/h3.json");
    let fresh = fs::read(&third).unwrap();
    change(&third, |report| report["at"] = ago(120).trim().into());
    let said = advance();
    assert!(!said.contains(on), "{said}");
    fs::write(&third, fresh).unwrap();
    let said = advance();
    assert_eq!(said.matches(on).count(), 2, "{said}");
    (0..2).for_each(|_| drop(fleet.pass(2)));
    assert_eq!(runs(2), 2);
}

/// The other channel has this trial at each host, and each one there let its offer lapse. Rejects a wait for one of these that never ends, while a host here can go on.
#[test]
fn a_lapse_goes_on_where_the_other_channel_has_no_host_left_that_tries() {
    let (fleet, both) = gate::two_channels();
    let host = &fleet.host;
    fleet.add(3, "channel.json");
    fleet.pass(3);
    let key = host.path("key");
    let tree = fleet.draft_of("two");
    let words = ["ship", &both, &key, "tool", "v1", &tree, "says"];
    host.ok(&[&words[..], &["--stages", "h1 / *", "--uses", "1"]].concat());
    let place = host.dir.join("other/head.json");
    let mut head = body(&place);
    let staged = &mut head["kits"]["tool"]["staged"];
    (staged["hosts"], staged["then"]) = (json!(["*"]), json!([]));
    head["serial"] = (head["serial"].as_u64().unwrap() + 1).into();
    sign_at(host, "other/head.json", &head);
    for (n, channel) in [(1, "channel"), (2, "other")] {
        fleet.pass(n);
        change(
            &host.dir.join(format!("{channel}/hosts/h{n}.json")),
            |report| {
                let trials = report["trials"].as_array_mut().unwrap();
                let mut own = trials.iter_mut().filter(|trial| trial["release"] == 2);
                let own = own.next().unwrap();
                (own["verdict"], own["why"]) = ("lapsed".into(), "its offer lapsed".into());
            },
        );
    }
    let said = host.ok(&["advance", &both, &key]);
    assert!(said.contains("release 2 goes on to h3 alone"), "{said}");
}

/// The offer lapses after three days even when the host removes the go-file directory.
#[test]
fn an_offer_lapses_where_the_directory_of_the_go_is_gone() {
    let (fleet, go) = first_asks_for_a_go();
    let second = fleet.draft("second", "second");
    fleet.ship_draft(&second, &["--stages", "h1 / *", "--rest", "60"]);
    fleet.pass(1);
    fs::remove_dir_all(go.parent().unwrap()).unwrap();
    fleet.pass(1);
    lapses(&fleet);
}

/// One shipment is on trial at h1 of the first channel, where the offer has lapsed, and at h2 of the other one. h3 is the next host of the first channel. The answer
/// has the files of both channels too.
fn lapsed_beside_another_channel() -> (Fleet, String) {
    let (fleet, both) = gate::two_channels();
    let host = &fleet.host;
    fleet.add(3, "channel.json");
    fleet.pass(3);
    let [first, other, key] = ["channel.json", "other.json", "key"].map(|name| host.path(name));
    let tree = fleet.draft_of("two");
    for (file, stages) in [(&first, "h1 / *"), (&other, "h2 / *")] {
        let words = ["ship", file, &key, "tool", "v1", &tree, "says"];
        host.ok(&[&words[..], &["--stages", stages, "--uses", "1"]].concat());
    }
    (1..=2).for_each(|n| drop(fleet.pass(n)));
    change(&host.dir.join("channel/hosts/h1.json"), |report| {
        let trials = report["trials"].as_array_mut().unwrap();
        for trial in trials.iter_mut().filter(|trial| trial["release"] == 2) {
            (trial["verdict"], trial["why"]) = ("lapsed".into(), "its offer lapsed".into());
        }
    });
    (fleet, both)
}

/// The trial at h2 failed or ran out of time, and its last new use was four days ago. The first channel sends the release to no other host, and both take it back.
#[test]
fn a_lapse_goes_past_no_host_of_the_other_channel_where_the_trial_failed() {
    for (verdict, days) in [("failed", 0), ("failed", 4), ("slow", 0)] {
        let (fleet, both) = lapsed_beside_another_channel();
        let host = &fleet.host;
        change(&host.dir.join("other/hosts/h2.json"), |report| {
            let trials = report["trials"].as_array_mut().unwrap();
            let own = trials.iter_mut().find(|trial| trial["release"] == 2);
            let own = own.unwrap();
            (own["verdict"], own["why"]) = (verdict.into(), "a made fault".into());
            own["moved"] = json!([0, ago(4 * 24 * 60).trim()]);
            report["at"] = ago(days * 24 * 60).trim().into();
        });
        let advance = || host.ok(&["advance", &both, &host.path("key")]);
        let said = [advance(), advance()].concat();
        assert!(!said.contains("goes on to h3"), "{verdict}: {said}");
        for channel in ["channel", "other"] {
            let row = &body(&host.dir.join(channel).join("head.json"))["kits"]["tool"];
            assert_eq!(row["back"]["of"], 2, "{verdict}, {channel}: {said}");
        }
    }
}

/// One tree is on trial at h1 of the first channel and at h2 of the other one, by a call for each. It failed at the host BAD and is good at the other one.
fn one_tree_that_failed_at(bad: &str) -> (Fleet, String) {
    let (fleet, both) = gate::two_channels();
    let host = &fleet.host;
    let [first, other, key] = ["channel.json", "other.json", "key"].map(|name| host.path(name));
    let tree = fleet.draft_of("two");
    for (file, stages) in [(&first, "h1 / *"), (&other, "h2 / *")] {
        let words = ["ship", file, &key, "tool", "v1", &tree, "says"];
        host.ok(&[&words[..], &["--stages", stages, "--uses", "1"]].concat());
    }
    (1..=2).for_each(|n| drop(fleet.pass(n)));
    for (channel, name) in [("channel", "h1"), ("other", "h2")] {
        change(
            &host.dir.join(format!("{channel}/hosts/{name}.json")),
            |report| {
                let trials = report["trials"].as_array_mut().unwrap();
                let own = trials
                    .iter_mut()
                    .find(|trial| trial["release"] == 2)
                    .unwrap();
                let word = if name == bad { "failed" } else { "passed" };
                (own["verdict"], own["why"]) = (word.into(), "a made word".into());
            },
        );
    }
    (fleet, both)
}

/// Whether release 2 was stopped in CHANNEL and is on trial nowhere there.
fn ended_in(fleet: &Fleet, channel: &str) -> bool {
    let row = &body(&fleet.host.dir.join(channel).join("head.json"))["kits"]["tool"];
    row["staged"].is_null() && row["back"]["of"] == 2
}

/// No host behind the first stage gets the tree in either channel, whichever file comes first in the call.
#[test]
fn a_tree_that_failed_in_one_channel_goes_on_in_no_other_one() {
    for (bad, turned) in [("h1", false), ("h1", true), ("h2", false), ("h2", true)] {
        let (fleet, both) = one_tree_that_failed_at(bad);
        let host = &fleet.host;
        let files = match turned {
            true => [host.path("other.json"), host.path("channel.json")].join(","),
            false => both,
        };
        let said = host.ok(&["advance", &files, &host.path("key")]);
        assert!(
            ["channel", "other"]
                .iter()
                .all(|channel| ended_in(&fleet, channel)),
            "{bad}, turned: {turned}: {said}"
        );
    }
}

/// The offer lapses at h1 while h2 has the same shipment on trial in the other channel. `advance` names h2 and its channel, or sends the release to h3. The first column
/// changes the report of h2, and the ages are minutes.
#[test]
fn a_lapse_names_the_host_of_the_other_channel_that_it_waits_for() {
    const DAY: i64 = 24 * 60;
    let at = |age: i64| json!(ago(age).trim());
    let cases = [
        (
            "the last report is two days old",
            at(2 * DAY),
            at(0),
            false,
            false,
        ),
        (
            "the last report is three days old",
            at(3 * DAY + 5),
            at(0),
            false,
            true,
        ),
        (
            "the last use is two days old",
            at(0),
            at(2 * DAY),
            false,
            false,
        ),
        (
            "the last use is three days old",
            at(0),
            at(3 * DAY + 5),
            false,
            true,
        ),
        (
            "the clock of h2 is a day ahead",
            at(0),
            at(-DAY),
            false,
            false,
        ),
        (
            "the record of a join does not read",
            at(0),
            at(3 * DAY + 5),
            true,
            false,
        ),
    ];
    for (case, report_at, used, torn, goes_on) in cases {
        let (fleet, both) = lapsed_beside_another_channel();
        let host = &fleet.host;
        change(&host.dir.join("other/hosts/h2.json"), |report| {
            report["at"] = report_at.clone();
            if torn {
                report["faults"]["joins"] = json!([ago(5).trim(), "c2.tool.json: a half line"]);
            }
            let trials = report["trials"].as_array_mut().unwrap();
            let own = trials.iter_mut().find(|trial| trial["release"] == 2);
            own.unwrap()["moved"] = json!([0, used]);
        });
        let said = host.ok(&["advance", &both, &host.path("key")]);
        let on = "release 2 goes on to h3 alone";
        let waits = format!("until h2 of {} ", host.path("other"));
        let end = [
            " has said whether release 2 there is good, or until ",
            " reads the record of each join again, or until ",
        ][usize::from(torn)];
        assert_eq!(
            (
                said.contains(on),
                said.contains(&waits) && said.contains(end)
            ),
            (goes_on, !goes_on),
            "{case}: {said}"
        );
    }
}

/// Something lies in the place of the report of h2 that is no report of it. The last whole one is two and then four days old, and the shipment is four days old. The
/// release goes on to no host, and the line has the acts that end the wait.
#[test]
fn a_lapse_waits_for_a_report_that_does_not_read_at_any_age() {
    let another = json!({"host": "h9", "at": ago(1).trim(), "head": 1}).to_string();
    let alone: &[&str] = &["h2"];
    let torn = ["{", "", "{}", "null", "[]", "{\"host\": \"h2\"}", &another];
    let each = torn.map(|torn| (torn, alone, 4));
    // The trial there can list each host with the kit, or a host ahead of it that has not reported yet.
    let more: [(_, &[&str], _); 2] = [("{}", &["*"], 4), ("{}", &["a1", "h2"], 2)];
    for (torn, hosts, since) in each.into_iter().chain(more) {
        let (fleet, both) = lapsed_beside_another_channel();
        let host = &fleet.host;
        let advance = || host.ok(&["advance", &both, &host.path("key")]);
        for (name, since) in [("channel/head.json", 4), ("other/head.json", since)] {
            let mut head = body(&host.dir.join(name));
            head["kits"]["tool"]["staged"]["since"] = ago(since * 24 * 60).trim().into();
            if name == "other/head.json" {
                head["kits"]["tool"]["staged"]["hosts"] = json!(hosts);
            }
            head["serial"] = (head["serial"].as_u64().unwrap() + 1).into();
            sign_at(host, name, &head);
        }
        advance();
        fs::write(host.dir.join("other/hosts/h2.json"), torn).unwrap();
        for days in [2, 4] {
            change(&host.dir.join("other.json.reports/h2.json"), |last| {
                last["at"] = ago(days * 24 * 60).trim().into();
            });
            let said = advance();
            let line_of = format!(
                "until the report of h2 of {} reads again: ",
                host.path("other")
            );
            let ends = "The keeper of the channel repairs what writes it there, or ends the wait by `stop`, by `advance` over this channel alone, or by `forget` where the host reports no more";
            assert!(
                said.contains(&line_of) && said.contains(ends),
                "{torn}, {days}: {said}"
            );
            assert!(!said.contains("goes on to h3"), "{torn}, {days}: {said}");
            let fleet = host.command().args(["fleet", &both]).output().unwrap();
            let fleet = text(&fleet.stdout);
            let mut faults = fleet
                .lines()
                .filter(|line| line.contains("FAULT of ours: "));
            assert!(
                faults.any(|line| line.contains(&line_of)),
                "{torn}, {days}: {fleet}"
            );
        }
    }
}

/// The report of h2 is its own and fresh, and its last use of release 2 was four days ago. The whole of it lets the release go on to h3. Each field that this decision uses is
/// gone, has another kind or has an entry that is no word: the release goes on to no host, and the line names the file. The same where the report says that the release is good at
/// h2, or that its offer lapsed there.
#[test]
fn a_lapse_waits_for_a_fresh_report_with_a_part_that_does_not_read() {
    let four = ago(4 * 24 * 60).trim().to_owned();
    let entry = |verdict: &str| {
        json!({"kit": "tool", "release": 2, "verdict": verdict, "why": format!("3 of 5 uses since {four}"), "kind": "time",
        "begun": four, "moved": [3, four], "at": ago(1).trim(), "since": four, "ended": [], "entered": false})
    };
    let list = |all: Value| all.as_array().unwrap().clone();
    let word = || list(json!([null, true, {}, [], 3]));
    let time = || {
        [
            word(),
            list(json!(["", "a minute ago", "2026-12-30T00:00:00Z"])),
        ]
        .concat()
    };
    let fault = list(json!([
        "",
        "a half line",
        [four],
        [four, 3],
        [3, "a half line"]
    ]));
    let fields = [
        ("/host", [word(), list(json!(["", "h9"]))].concat()),
        ("/at", time()),
        ("/kits", list(json!([null, true, {}, 3, "", ["tool", 7]]))),
        ("/trials", list(json!([null, true, {}, 3, ""]))),
        ("/trials/0", [word(), list(json!([""]))].concat()),
        ("/trials/0/kit", word()),
        (
            "/trials/0/release",
            list(json!([null, true, {}, [], "2", -2])),
        ),
        (
            "/trials/0/verdict",
            [word(), list(json!(["", "harmful"]))].concat(),
        ),
        ("/trials/0/why", word()),
        ("/trials/0/begun", time().split_off(1)),
        ("/trials/0/moved", list(json!([true, {}, [], 3, "", [3]]))),
        ("/trials/0/moved/0", list(json!([null, true, {}, [], "3"]))),
        ("/trials/0/moved/1", time()),
        // An entry beside the one of release 2, which says that the release failed.
        (
            "/trials/1",
            [word(), list(json!([{"kit": "another"}]))].concat(),
        ),
        ("/faults", list(json!([null, true, [], 3, ""]))),
        ("/faults/joins", [word(), fault].concat()),
    ];
    // Without them the report still reads: an early build has no list, no trial here is no use, and one that counts no uses has no last one.
    let optional = [
        "/kits",
        "/trials",
        "/trials/0",
        "/trials/0/begun",
        "/trials/0/moved",
        "/trials/1",
        "/faults/joins",
    ];
    let verdicts = [
        ("waits", ["h1", "h3"]),
        ("lapsed", ["h1", "h3"]),
        ("passed", ["*", "h1"]),
    ];
    let each = ["h2", "*"].into_iter();
    for (hosts, (verdict, next)) in each.flat_map(|hosts| verdicts.map(|own| (hosts, own))) {
        let (fleet, both) = lapsed_beside_another_channel();
        let host = &fleet.host;
        for (name, hosts) in [("channel/head.json", "h1"), ("other/head.json", hosts)] {
            let mut head = body(&host.dir.join(name));
            let staged = &mut head["kits"]["tool"]["staged"];
            (staged["since"], staged["hosts"]) = (four.clone().into(), json!([hosts]));
            head["serial"] = (head["serial"].as_u64().unwrap() + 1).into();
            sign_at(host, name, &head);
        }
        let place = host.dir.join("other/hosts/h2.json");
        let mut whole = json_at(&place);
        (whole["trials"], whole["faults"]) = (json!([entry(verdict)]), json!({}));
        // The second channel goes by the words of its own h2, so each call finds its head as it was.
        let far = body(&host.dir.join("other/head.json"));
        let said = |report: &Value| {
            let serial = body(&host.dir.join("other/head.json"))["serial"].as_u64();
            let mut far = far.clone();
            far["serial"] = (serial.unwrap() + 1).into();
            sign_at(host, "other/head.json", &far);
            fs::write(&place, report.to_string()).unwrap();
            let said = host.ok(&["advance", &both, &host.path("key")]);
            let head = body(&host.dir.join("channel/head.json"));
            (said, head["kits"]["tool"]["staged"]["hosts"].clone())
        };
        let line = format!(
            "until the report of h2 of {} reads again: hosts/h2.json is no whole report of h2. The keeper of the channel ",
            host.path("other")
        );
        let holds = |case: &str, line: &str, report: &Value| {
            let (said, at) = said(report);
            assert!(
                said.contains(line) && at == json!(["h1"]),
                "{hosts}, {verdict}, {case}: {said}"
            );
        };
        for (field, others) in &fields {
            let (above, name) = field.rsplit_once('/').unwrap();
            let changed = |other: Option<&Value>| {
                let mut report = whole.clone();
                match (report.pointer_mut(above).unwrap(), other) {
                    (Value::Array(all), Some(other)) if name == "1" && above == "/trials" => {
                        all[0]["verdict"] = "failed".into();
                        all.push(other.clone());
                    }
                    (Value::Array(all), Some(other)) => {
                        all[name.parse::<usize>().unwrap()] = other.clone();
                    }
                    (Value::Array(all), None) => drop(all.remove(name.parse().unwrap())),
                    (above, Some(other)) => above[name] = other.clone(),
                    (above, None) => drop(above.as_object_mut().unwrap().remove(name)),
                }
                report
            };
            for other in others {
                holds(&format!("{field} is {other}"), &line, &changed(Some(other)));
            }
            if !optional.contains(field) {
                holds(&format!("{field} is gone"), &line, &changed(None));
            }
        }
        // A store whose report is at its limit leaves these out of each trial. Its last word on the release counts, and a wait there holds until it says more.
        let mut bare = whole.clone();
        let own = bare["trials"][0].as_object_mut().unwrap();
        for name in ["kind", "begun", "moved", "until"] {
            own.remove(name);
        }
        if verdict == "waits" {
            let line = format!(
                "until h2 of {} has said since when it tries release 2, or until ",
                host.path("other")
            );
            holds("a report at its limit", &line, &bare);
            bare["trials"][0]["begun"] = Value::Null;
            holds("a start that is null", &line, &bare);
            bare = whole.clone();
        }
        let (said, at) = said(&bare);
        assert_eq!(at, json!(next), "{hosts}, {verdict}: {said}");
    }
}

/// h2 says that the release is good there, and its store was removed or reads no head. That word counts for nobody: a removed store holds no lapse, and the other one holds it.
#[test]
fn a_lapse_takes_no_word_of_a_store_that_was_removed_or_reads_no_head() {
    for (removed, hosts) in [(true, json!(["h1", "h3"])), (false, json!(["h1"]))] {
        let (fleet, both) = lapsed_beside_another_channel();
        let host = &fleet.host;
        change(&host.dir.join("other/hosts/h2.json"), |report| {
            let trials = report["trials"].as_array_mut().unwrap();
            let own = trials.iter_mut().find(|trial| trial["release"] == 2);
            own.unwrap()["verdict"] = "passed".into();
            match removed {
                true => report["removed"] = ago(1).trim().into(),
                false => drop(report.as_object_mut().unwrap().remove("head")),
            }
        });
        let said = host.ok(&["advance", &both, &host.path("key")]);
        let head = body(&host.dir.join("channel/head.json"));
        assert_eq!(
            head["kits"]["tool"]["staged"]["hosts"], hosts,
            "removed: {removed}: {said}"
        );
    }
}

/// The trial of the other channel is at each host with the kit, and h5 there reports that it has another kit alone. One of its trials does not read. It holds the lapse unless its
/// list of kits reads whole and no part of its report names this kit. Rejects a release that goes to h3 while h5 can use it.
#[test]
fn a_lapse_goes_past_a_host_without_the_kit_whose_report_has_a_damaged_part() {
    let page = json!({"kit": "page", "release": 7, "verdict": "waits", "why": "", "begun": "a minute ago"});
    let tool = json!({"kit": "tool", "release": 2, "verdict": "waits", "why": "0 of 1 uses", "begun": ago(5).trim()});
    let none = json!({});
    let one = |kits: Value| (kits, json!([page]), none.clone());
    for ((kits, trials, faults), goes_on) in [
        (one(json!(["page"])), true),
        (one(json!([])), true),
        (one(json!(["page", "tool"])), false),
        (one(Value::Null), false),
        (one(json!("page")), false),
        (one(json!(["page", 7])), false),
        (one(json!(["page", null])), false),
        ((json!(["page"]), json!([page, tool]), none.clone()), false),
        (
            (json!(["page", {"x": 1}]), json!([tool]), none.clone()),
            false,
        ),
        ((json!(["page"]), json!("a half line"), none.clone()), true),
        (
            (
                json!(["page"]),
                json!([page]),
                json!({"joins": "a half line"}),
            ),
            false,
        ),
        (
            (json!(["page"]), json!([page]), json!("a half line")),
            false,
        ),
        (
            (
                json!(["page"]),
                json!([page]),
                json!({"tool": [ago(5).trim(), "a fault"]}),
            ),
            false,
        ),
    ] {
        let (fleet, both) = lapsed_beside_another_channel();
        let host = &fleet.host;
        let mut head = body(&host.dir.join("other/head.json"));
        head["kits"]["tool"]["staged"]["hosts"] = json!(["*"]);
        head["serial"] = (head["serial"].as_u64().unwrap() + 1).into();
        sign_at(host, "other/head.json", &head);
        let place = host.dir.join("other/hosts/h2.json");
        change(&place, |report| {
            let trials = report["trials"].as_array_mut().unwrap();
            let own = trials.iter_mut().find(|trial| trial["release"] == 2);
            own.unwrap()["verdict"] = "lapsed".into();
        });
        let mut report = json_at(&place);
        for (name, value) in [
            ("host", json!("h5")),
            ("kits", kits.clone()),
            ("campaigns", json!([])),
            ("directories", json!([])),
            ("trials", trials.clone()),
            ("faults", faults.clone()),
        ] {
            report[name] = value;
        }
        fs::write(host.dir.join("other/hosts/h5.json"), report.to_string()).unwrap();
        let said = host.ok(&["advance", &both, &host.path("key")]);
        assert_eq!(
            said.contains("release 2 goes on to h3 alone"),
            goes_on,
            "{kits} {trials} {faults}: {said}"
        );
        assert_eq!(
            said.contains("until the report of h5 of "),
            !goes_on,
            "{kits} {trials} {faults}: {said}"
        );
    }
}

/// Release 2 of each channel is another tree, and the record of the second one is shut or gone. The first one goes on by the words of its own hosts, and the second one waits
/// for its record.
#[test]
fn a_trial_waits_for_no_record_of_another_tree_in_the_other_channel() {
    for gone in [false, true] {
        let (fleet, both) = gate::two_channels();
        let host = &fleet.host;
        let [first, other, key] = ["channel.json", "other.json", "key"].map(|name| host.path(name));
        for (file, stages, tree) in [(&first, "h1 / *", "two"), (&other, "h2 / *", "far")] {
            let tree = fleet.draft_of(tree);
            let words = ["ship", file, &key, "tool", "v1", &tree, "says"];
            host.ok(&[&words[..], &["--stages", stages, "--uses", "1"]].concat());
        }
        (1..=2).for_each(|n| drop(fleet.pass(n)));
        for place in ["channel/hosts/h1.json", "other/hosts/h2.json"] {
            change(&host.dir.join(place), |report| {
                let trials = report["trials"].as_array_mut().unwrap();
                for trial in trials.iter_mut().filter(|trial| trial["release"] == 2) {
                    trial["verdict"] = "passed".into();
                }
            });
        }
        let record = host.dir.join("other/tool/releases/2.json");
        match gone {
            true => fs::remove_file(&record).unwrap(),
            false => fs::set_permissions(&record, Permissions::from_mode(0o000)).unwrap(),
        }
        let said = host.ok(&["advance", &both, &key]);
        let hosts = |channel: &str| {
            let head = body(&host.dir.join(channel).join("head.json"));
            head["kits"]["tool"]["staged"]["hosts"].clone()
        };
        let waits = format!(
            "tool release 2 waits at h2: the record of release 2 in {} does not read: ",
            host.path("other")
        );
        assert_eq!(
            (hosts("channel"), hosts("other"), said.contains(&waits)),
            (json!(["*", "h1"]), json!(["h2"]), true),
            "gone: {gone}: {said}"
        );
    }
}

/// The checks at h2 ran out of time, and it has been silent for four days since. Its channel ends nothing by the word of a silent host, so the lapse goes on past it.
#[test]
fn a_lapse_goes_past_a_slow_host_of_the_other_channel_that_went_silent() {
    let (fleet, both) = lapsed_beside_another_channel();
    let host = &fleet.host;
    change(&host.dir.join("other/hosts/h2.json"), |report| {
        let trials = report["trials"].as_array_mut().unwrap();
        let own = trials.iter_mut().find(|trial| trial["release"] == 2);
        own.unwrap()["verdict"] = "slow".into();
        report["at"] = ago(4 * 24 * 60).trim().into();
    });
    let said = host.ok(&["advance", &both, &host.path("key")]);
    assert!(said.contains("release 2 goes on to h3 alone"), "{said}");
}

/// The record of the other channel's trial is shut, and h2 says there that the release failed. No channel goes on, and the line names the record.
#[test]
fn a_lapse_waits_for_the_record_of_a_trial_of_the_other_channel() {
    let (fleet, both) = lapsed_beside_another_channel();
    let host = &fleet.host;
    let record = host.dir.join("other/tool/releases/2.json");
    fs::set_permissions(&record, Permissions::from_mode(0o000)).unwrap();
    let said = host.ok(&["advance", &both, &host.path("key")]);
    fs::set_permissions(&record, Permissions::from_mode(0o644)).unwrap();
    let line = format!(
        "the record of release 2 in {} does not read: ",
        host.path("other")
    );
    assert!(
        said.contains(&line) && !said.contains("goes on to"),
        "{said}"
    );
}

/// One tree is on trial in two channels, and the first one meets each state of its own reports. Rejects a call that ends the tree in one of them and lets it go on in the
/// other one, or ends it there by a word that the first channel itself does not take. The order of the two in the call says nothing.
#[test]
fn a_channel_ends_a_shipment_exactly_where_the_other_one_does_by_its_own_judgement() {
    let word = |report: &mut Value, verdict: &str, days: i64| {
        let trials = report["trials"].as_array_mut().unwrap();
        let own = trials.iter_mut().find(|trial| trial["release"] == 2);
        let own = own.unwrap();
        (own["verdict"], own["why"]) = (verdict.into(), "a made word".into());
        report["at"] = ago(days * 24 * 60).trim().into();
    };
    // The state, what lies in the first channel, and whether that one ends the tree.
    type State = (
        &'static str,
        fn(&Fleet, &dyn Fn(&mut Value, &str, i64)),
        bool,
    );
    let hosts = |fleet: &Fleet| fleet.host.dir.join("channel/hosts");
    let states: [State; 9] = [
        ("all are good", |_, _| {}, false),
        (
            "h1 failed",
            |f, word| {
                change(&f.host.dir.join("channel/hosts/h1.json"), |r| {
                    word(r, "failed", 0)
                })
            },
            true,
        ),
        (
            "h1 failed four days ago and is silent since",
            |f, word| {
                change(&f.host.dir.join("channel/hosts/h1.json"), |r| {
                    word(r, "failed", 4)
                })
            },
            true,
        ),
        (
            "a former report of h1 that failed lies behind its good one",
            |f, word| {
                let dir = f.host.dir.join("channel/hosts");
                fs::copy(dir.join("h1.json"), dir.join("z-previous.json")).unwrap();
                change(&dir.join("z-previous.json"), |r| word(r, "failed", 0));
            },
            false,
        ),
        (
            "h3 failed, which is in no stage yet",
            |f, word| {
                change(&f.host.dir.join("channel/hosts/h3.json"), |r| {
                    word(r, "failed", 0)
                })
            },
            false,
        ),
        (
            "at `*`, h3 failed",
            |f, word| {
                everywhere(f);
                change(&f.host.dir.join("channel/hosts/h3.json"), |r| {
                    word(r, "failed", 0)
                });
            },
            true,
        ),
        (
            "at `*`, h3 failed four days ago and is silent since",
            |f, word| {
                everywhere(f);
                change(&f.host.dir.join("channel/hosts/h3.json"), |r| {
                    word(r, "failed", 4)
                });
            },
            false,
        ),
        (
            "at `*`, h3 failed and its store was removed",
            |f, word| {
                everywhere(f);
                change(&f.host.dir.join("channel/hosts/h3.json"), |r| {
                    word(r, "failed", 0);
                    r["removed"] = r["at"].clone();
                });
            },
            false,
        ),
        (
            "h1 failed in a report of which another part does not read",
            |f, word| {
                change(&f.host.dir.join("channel/hosts/h1.json"), |r| {
                    word(r, "failed", 0);
                    r["faults"] = json!({"joins": "a half line"});
                });
            },
            true,
        ),
    ];
    for turned in [false, true] {
        for (state, lay, ends) in &states {
            let (fleet, both) = one_tree_that_failed_at("no host");
            fleet.add(3, "channel.json");
            fleet.pass(3);
            change(&hosts(&fleet).join("h3.json"), |report| {
                let mut trial = json_at(&hosts(&fleet).join("h1.json"))["trials"][0].clone();
                (trial["kit"], trial["release"]) = ("tool".into(), 2.into());
                (trial["verdict"], trial["why"]) = ("passed".into(), "a made word".into());
                report["trials"] = json!([trial]);
            });
            lay(&fleet, &word);
            let (one, two) = both.split_once(',').unwrap();
            let call = if turned {
                format!("{two},{one}")
            } else {
                both.clone()
            };
            let said = fleet.host.ok(&["advance", &call, &fleet.host.path("key")]);
            let got = ["channel", "other"].map(|channel| ended_in(&fleet, channel));
            assert_eq!(got, [*ends; 2], "{state}, turned {turned}: {said}");
        }
    }
}

/// The trial in the first channel stands at `*`.
fn everywhere(fleet: &Fleet) {
    fleet.head_with("tool", |row| {
        (row["staged"]["hosts"], row["staged"]["then"]) = (json!(["*"]), json!([]));
    });
}

/// Lays the word VERDICT of host NAME on RELEASE in CHANNEL.
fn word_of(fleet: &Fleet, channel: &str, name: &str, release: u64, verdict: &str) {
    let file = fleet.host.dir.join(format!("{channel}/hosts/{name}.json"));
    change(&file, |report| {
        let trials = report["trials"].as_array_mut().unwrap();
        let own = trials.iter_mut().find(|trial| trial["release"] == release);
        let own = own.unwrap();
        (own["verdict"], own["why"]) = (verdict.into(), "a made word".into());
    });
}

/// The tree of a stopped release goes out again in one channel, behind that stop. It is another shipment than the first one, of which a part still lives in the other
/// channel. Rejects a call that ends the new one by a failure or by a stop of the first.
#[test]
fn a_tree_that_goes_out_again_behind_a_stop_is_ended_by_nothing_of_its_first_shipment() {
    let trials = |fleet: &Fleet, channel: &str| {
        let row = &body(&fleet.host.dir.join(channel).join("head.json"))["kits"]["tool"];
        let all = row["earlier"].as_array().into_iter().flatten();
        let all = all.chain([&row["staged"]]).filter(|one| !one.is_null());
        let all = all.map(|one| one["release"]["generation"].as_u64().unwrap());
        all.collect::<Vec<_>>()
    };
    for turned in [false, true] {
        for stopped_again in [false, true] {
            let (fleet, both) = one_tree_that_failed_at("no host");
            let host = &fleet.host;
            let [first, other, key] =
                ["channel.json", "other.json", "key"].map(|name| host.path(name));
            let tree = body(&host.dir.join("channel/tool/releases/2.json"))["release"]["digest"]
                .as_str()
                .unwrap()
                .to_owned();
            // The tree is stopped in ONE and goes out there again, while the first shipment lives in the other channel.
            let (one, at, name, rest) = match stopped_again {
                false => (&other, "other", "h2", &first),
                true => (&first, "channel", "h1", &other),
            };
            let nap = || std::thread::sleep(Duration::from_millis(20));
            host.ok(&["stop", one, &key, "tool", "2", "a slip"]);
            nap();
            let again = fleet.draft_of("two");
            let words = ["ship", one, &key, "tool", "v1", &again, "says"];
            let stages = format!("{name} / *");
            host.ok(&[&words[..], &["--stages", &stages, "--uses", "1"]].concat());
            let new = trials(&fleet, at)[0];
            assert_eq!(
                body(&host.dir.join(format!("{at}/tool/releases/{new}.json")))["release"]["digest"],
                tree
            );
            fleet.pass(if name == "h1" { 1 } else { 2 });
            word_of(&fleet, at, name, new, "passed");
            nap();
            if stopped_again {
                // The first shipment is stopped in the other channel too, and the new one goes on to its next stage behind that.
                host.ok(&["stop", rest, &key, "tool", "2", "a slip"]);
                nap();
                host.ok(&["advance", one, &key]);
            } else {
                word_of(&fleet, "channel", "h1", 2, "failed");
            }
            let call = if turned {
                format!("{other},{first}")
            } else {
                both.clone()
            };
            let said = host.ok(&["advance", &call, &key]);
            assert_eq!(
                trials(&fleet, at),
                [new],
                "{turned} {stopped_again}: {said}"
            );
        }
    }
}

/// Release 2 of the one channel is another tree than release 2 of the other one. Rejects a failure that ends the trial of a tree which it says nothing of.
#[test]
fn a_failure_ends_no_trial_of_another_tree_under_the_same_number() {
    for turned in [false, true] {
        let (fleet, both) = gate::two_channels();
        let host = &fleet.host;
        let [first, other, key] = ["channel.json", "other.json", "key"].map(|name| host.path(name));
        for (file, stages, text) in [(&first, "h1 / *", "two"), (&other, "h2 / *", "another two")] {
            let words = [
                "ship",
                file,
                &key,
                "tool",
                "v1",
                &fleet.draft_of(text),
                "says",
            ];
            host.ok(&[&words[..], &["--stages", stages, "--uses", "1"]].concat());
        }
        (1..=2).for_each(|n| drop(fleet.pass(n)));
        word_of(&fleet, "channel", "h1", 2, "failed");
        word_of(&fleet, "other", "h2", 2, "passed");
        let call = if turned {
            format!("{other},{first}")
        } else {
            both
        };
        let said = host.ok(&["advance", &call, &key]);
        let got = ["channel", "other"].map(|channel| ended_in(&fleet, channel));
        assert_eq!(got, [true, false], "{turned}: {said}");
    }
}

/// The tree was stopped in both channels, and goes out again in each by a call of its own. Rejects a former stop that parts these two, so that a failure in one of them
/// lets the tree go on in the other one.
#[test]
fn a_stop_ahead_of_two_shipments_parts_them_not() {
    let (fleet, both) = one_tree_that_failed_at("no host");
    let host = &fleet.host;
    let key = host.path("key");
    let files = [("channel", "channel.json", 1), ("other", "other.json", 2)];
    for (_, file, _) in files {
        host.ok(&["stop", &host.path(file), &key, "tool", "2", "a slip"]);
    }
    std::thread::sleep(Duration::from_millis(20));
    let tree = fleet.draft_of("two");
    for (at, file, n) in files {
        let (file, stages) = (host.path(file), format!("h{n} / *"));
        let words = ["ship", &file, &key, "tool", "v1", &tree, "says"];
        host.ok(&[&words[..], &["--stages", &stages, "--uses", "1"]].concat());
        fleet.pass(n);
        let row = &body(&host.dir.join(at).join("head.json"))["kits"]["tool"];
        let new = row["staged"]["release"]["generation"].as_u64().unwrap();
        let word = if n == 1 { "failed" } else { "passed" };
        word_of(&fleet, at, &format!("h{n}"), new, word);
    }
    let said = host.ok(&["advance", &both, &key]);
    for (at, ..) in files {
        let row = &body(&host.dir.join(at).join("head.json"))["kits"]["tool"];
        assert!(row["staged"].is_null(), "{at}: {said}");
    }
}

/// The record of the stopped release that parts two shipments is gone. Rejects a call that takes them for one then, and ends the good one.
#[test]
fn a_stop_whose_record_is_gone_parts_two_shipments_too() {
    let (fleet, both) = one_tree_that_failed_at("h1");
    let host = &fleet.host;
    let (other, key) = (host.path("other.json"), host.path("key"));
    host.ok(&["stop", &other, &key, "tool", "2", "a slip"]);
    std::thread::sleep(Duration::from_millis(20));
    let tree = fleet.draft_of("two");
    let words = ["ship", &other, &key, "tool", "v1", &tree, "says"];
    host.ok(&[&words[..], &["--stages", "h2 / *", "--uses", "1"]].concat());
    fleet.pass(2);
    let row = || body(&host.dir.join("other/head.json"))["kits"]["tool"].take();
    let new = row()["staged"]["release"]["generation"].as_u64().unwrap();
    word_of(&fleet, "other", "h2", new, "passed");
    fs::remove_file(host.dir.join("other/tool/releases/2.json")).unwrap();
    let said = host.ok(&["advance", &both, &key]);
    assert_eq!(row()["staged"]["release"]["generation"], new, "{said}");
}

/// Another tree of the kit was stopped between the two calls that shipped this one. Rejects a `stop` of another tree that parts the two.
#[test]
fn a_stop_of_another_tree_parts_no_shipment() {
    let (fleet, both) = gate::two_channels();
    let host = &fleet.host;
    let [first, other, key] = ["channel.json", "other.json", "key"].map(|name| host.path(name));
    let tree = fleet.draft_of("two");
    let ship = |file: &String, tree: &String, stages: &str| {
        let words = ["ship", file, &key, "tool", "v1", tree, "says"];
        host.ok(&[&words[..], &["--stages", stages, "--uses", "1"]].concat());
        std::thread::sleep(Duration::from_millis(20));
    };
    ship(&first, &tree, "h1 / *");
    ship(&other, &fleet.draft_of("another two"), "h2 / *");
    host.ok(&["stop", &other, &key, "tool", "2", "a slip"]);
    std::thread::sleep(Duration::from_millis(20));
    ship(&other, &tree, "h2 / *");
    (1..=2).for_each(|n| drop(fleet.pass(n)));
    let row = |at: &str| body(&host.dir.join(at).join("head.json"))["kits"]["tool"].take();
    let new = row("other")["staged"]["release"]["generation"].as_u64();
    word_of(&fleet, "channel", "h1", 2, "failed");
    word_of(&fleet, "other", "h2", new.unwrap(), "passed");
    let said = host.ok(&["advance", &both, &key]);
    assert!(
        row("channel")["staged"].is_null() && row("other")["staged"].is_null(),
        "{said}"
    );
}
