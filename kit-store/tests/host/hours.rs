//! The lapse of a wait that somebody has to end at the campaign: a conflict, `keeps`, `never`, a reason that no rule knows, a `ready` that is busy for days.

use super::*;

const DAY: i64 = 24 * 60;
const NOBODY: &str = "since nobody ended its wait in three days";
const KEEPS: &str = "echo keeps the evening; exit 1";
const BUSY: &str = "echo a set is at work; exit 1";
const STAGES: [&str; 4] = ["--stages", "h1 / *", "--rest", "60"];

impl Whole {
    fn lay(&self) -> PathBuf {
        self.host.dir.join("store/lays/whole.camp.json")
    }

    fn own(&self) -> Value {
        json_at(&self.lay())["refusal"].clone()
    }

    fn sets(&self, form: impl Fn(&mut Value)) {
        change(&self.lay(), |held| form(&mut held["refusal"]));
    }

    /// Dates the count of this wait and its last look, and runs a pass that reports.
    fn owed_for(&self, minutes: i64) -> String {
        self.sets(|own| {
            let since = ago(minutes);
            own["owes"] = json!({"since": since.trim(), "lapses": ago(minutes - 3 * DAY).trim()});
            own["at"] = ago(120).trim().into();
        });
        self.passes_anew()
    }

    fn passes_anew(&self) -> String {
        let state = self.host.dir.join("store/state.json");
        change(&state, |state| state["reported"] = Value::Null);
        self.host.pass()
    }

    fn fleet(&self, json: &[&str]) -> String {
        let mut call = self.host.command();
        let call = call.args(["fleet", &self.host.path("channel.json")]);
        text(&call.args(json).output().unwrap().stdout)
    }

    fn late(&self) -> Vec<Value> {
        let fleet: Value = serde_json::from_str(&self.fleet(&["--json"])).unwrap();
        fleet["channels"][0]["late"].as_array().unwrap().clone()
    }
}

fn signed() -> Whole {
    let whole = words::spoken();
    whole.publish(&["sign", "camp"]);
    whole
}

/// Host 1 has a release on trial and the campaign's READY refuses it.
fn on_trial(ready: &str) -> (Fleet, PathBuf) {
    let (fleet, _) = owed::five_pages();
    let test = fleet.host.dir.join("before");
    script(&test, ready);
    let join = fleet.host.dir.join("one.json");
    change(&join, |join| join["ready"] = "before".into());
    let out = fleet.on(1, &["join", join.to_str().unwrap()]);
    assert!(out.status.success(), "{out:?}");
    (fleet, join)
}

impl Fleet {
    fn owed_at_1(&self, minutes: i64) {
        change(&self.host.dir.join("store-1/lays/one.page.json"), |held| {
            let own = &mut held["refusal"];
            assert!(own["owes"]["lapses"].is_string(), "{own}");
            own["owes"]["since"] = ago(minutes).trim().into();
            own["at"] = ago(120).trim().into();
        });
        change(&self.host.dir.join("store-1/state.json"), |state| {
            state["reported"] = Value::Null
        });
        self.pass(1);
    }
}

#[test]
fn a_lay_that_somebody_holds_lapses_and_the_end_of_its_wait_still_opens_it() {
    for ready in [
        KEEPS,
        "echo never with this; exit 1",
        "kill -9 $$",
        BUSY,
        "conflict",
    ] {
        let whole = signed();
        match ready {
            "conflict" => whole.has("a", "mine"),
            ready => whole.test("ready", ready),
        }
        whole.next("2");
        whole.passes_anew();
        if ready == BUSY {
            whole.sets(|own| own["busy"] = ago(DAY + 5).trim().into());
            whole.passes_anew();
        }
        let said = whole.passes_anew();
        assert!(said.contains(". It lapses at 20"), "{ready}: {said}");
        whole.sets(|own| own["since"] = ago(2 * DAY).trim().into());
        let said = whole.owed_for(3 * DAY - 5);
        assert!(!said.contains(" lapsed at "), "{ready}: {said}");
        let late = whole.late();
        assert_eq!(late.len(), 1, "{ready}: {late:?}");
        let end = whole.own()["owes"]["lapses"].clone();
        assert_eq!(late[0]["until"], end, "{ready}: {late:?}");
        let line = format!(", until {} at the latest: ", end.as_str().unwrap());
        assert!(whole.fleet(&[]).contains(&line), "{ready}");
        assert_eq!(whole.host.row("camp", 2)["verdict"], "waits", "{ready}");

        whole.owed_for(3 * DAY);
        let said = whole.passes_anew();
        assert!(
            said.contains("camp release 2 lapsed at 20") && said.contains(NOBODY),
            "{ready}: {said}"
        );
        assert!(
            !said.contains("has waited for the campaign's moment"),
            "{ready}: {said}"
        );
        assert!(whole.late().is_empty(), "{ready}: {:?}", whole.late());
        let row = whole.host.row("camp", 2);
        let why = row["why"][0].as_str().unwrap();
        assert!(why.contains("its offer lapsed at 20"), "{ready}: {row}");
        let mine = if ready == "conflict" { "mine" } else { "1" };
        assert_eq!(whole.read("a"), mine, "{ready}");

        match ready {
            "conflict" => {
                whole.has("a", "1");
                whole.sets(|own| own["at"] = ago(120).trim().into());
            }
            _ => whole.test("ready", "exit 0"),
        }
        let said = whole.passes_anew();
        assert_eq!(whole.read("a"), "2", "{ready}: {said}");
    }
}

/// Each of these can speak against the release or ends by itself.
#[test]
fn a_word_of_the_campaign_and_a_file_that_nobody_reads_never_lapse() {
    let shut = "echo '/x is closed to others (mode 600), so nobody reads it'; exit 1";
    for (ready, word) in [
        (shut, ""),
        ("exit 0", "KIT-STORE-HOLD"),
        ("exit 0", "KIT-STORE-HOLD-owner-stop"),
        ("exit 0", "KIT-STORE-HARM"),
    ] {
        let whole = signed();
        whole.test("ready", ready);
        if !word.is_empty() {
            whole.say(word, "It stops the look.\n", 60);
        }
        whole.next("2");
        whole.passes_anew();
        whole.sets(|own| own["since"] = ago(9 * DAY).trim().into());
        whole.passes_anew();
        let said = whole.passes_anew();
        assert_eq!(whole.own()["owes"], Value::Null, "{ready} {word}");
        assert!(!said.contains(" lapse"), "{ready} {word}: {said}");
        assert_eq!(whole.read("a"), "1");
    }
}

#[test]
fn a_busy_campaign_has_a_day_ahead_of_the_three() {
    let until = |minutes: i64| format!("{}Z", &ago(-minutes)[..16]);
    let later = format!("echo later {} a set; exit 1", until(60));
    let over = format!("echo later {} a set; exit 1", until(-DAY - 5));
    for (ready, waited, counts) in [
        (BUSY, DAY - 5, false),
        (BUSY, DAY, true),
        (&later, 5 * DAY, false),
        (&over, 5 * DAY, true),
    ] {
        let whole = signed();
        whole.test("ready", ready);
        whole.next("2");
        whole.passes_anew();
        // A store of 0.3.49 notes the start of the wait alone.
        whole.sets(|own| {
            own["since"] = ago(waited).trim().into();
            own.as_object_mut().unwrap().remove("busy");
        });
        whole.passes_anew();
        let owes = whole.own()["owes"].clone();
        assert_eq!(owes.is_object(), counts, "{ready} {waited}: {owes}");
        let new = owes["since"].as_str().is_none_or(|at| at > &*ago(5));
        assert!(new, "{ready} {waited}: {owes}");
    }
}

#[test]
fn the_count_goes_on_through_another_reason_of_its_sort_and_no_other() {
    let since = |whole: &Whole| whole.own()["owes"]["since"].clone();
    let whole = signed();
    whole.test("ready", KEEPS);
    whole.next("2");
    whole.passes_anew();
    whole.owed_for(3 * DAY - 5);
    let old = since(&whole);
    whole.has("a", "mine");
    whole.passes_anew();
    assert_eq!([&whole.own()["both"], &since(&whole)], [&json!(true), &old]);
    whole.has("a", "1");
    whole.sets(|own| own["at"] = ago(120).trim().into());
    whole.passes_anew();
    assert_eq!(
        [&whole.own()["both"], &since(&whole)],
        [&json!(false), &old]
    );

    // A job that begins now is the campaign's present work.
    whole.owed_for(4 * DAY);
    whole.sets(|own| own["since"] = ago(4 * DAY).trim().into());
    script(&whole.host.dir.join("ready"), BUSY);
    let join = whole.host.path("whole.json");
    let said = whole.host.top(&["join", &join], 1);
    assert_eq!(whole.own()["owes"]["lapses"], Value::Null, "{said}");
    assert!(!said.contains(" lapsed at "), "{said}");

    // A line for a pin is another question to the campaign.
    whole.test("ready", KEEPS);
    whole.passes_anew();
    whole.owed_for(4 * DAY);
    fs::write(whole.host.dir.join("pins.tsv"), "a\tthe look\tends at 12\n").unwrap();
    whole.renew(&[("pins", "pins.tsv".into())]);
    let said = whole.passes_anew();
    assert!(said.contains("keeps the campaign's pins: "), "{said}");
    assert!(since(&whole).as_str().unwrap() > &*ago(5), "{said}");
}

#[test]
fn a_go_that_is_given_begins_new_days() {
    let whole = signed();
    whole.test("ready", KEEPS);
    let go = whole.waits_for("KIT-STORE-GO").join("KIT-STORE-GO");
    whole.next("2");
    whole.passes_anew();
    whole.owed_for(5 * DAY);
    says(&go, "camp release 2\n").unwrap();
    let said = whole.passes_anew();
    let own = whole.own();
    assert!(own["why"].as_str().unwrap().contains("keeps the evening"));
    assert!(own["owes"]["since"].as_str().unwrap() > &*ago(5), "{own}");
    assert!(!said.contains(" lapsed at "), "{said}");
}

/// A freeze keeps the store from looking. Rejects a wait that lapses under it.
#[test]
fn a_wait_lapses_by_a_look_behind_its_hour() {
    let whole = signed();
    whole.test("ready", KEEPS);
    whole.next("2");
    whole.passes_anew();
    whole.publish(&["freeze", "a doubt"]);
    whole.sets(|own| own["since"] = ago(4 * DAY).trim().into());
    whole.owed_for(3 * DAY + 60);
    let own = whole.own();
    assert!(own["at"].as_str().unwrap() < &*ago(100), "{own}");
    let said = whole.passes_anew();
    assert!(
        !said.contains(" lapsed at ") && said.contains("It lapses with the next look"),
        "{said}"
    );
    assert_eq!(whole.late().len(), 1);
    assert!(!whole.fleet(&[]).contains(" at the latest: "));
    let row = whole.host.row("camp", 2);
    assert!(!row["why"][0].as_str().unwrap().contains("lapsed"), "{row}");
    whole.publish(&["lift"]);
    whole.passes_anew();
    let said = whole.passes_anew();
    assert!(said.contains(NOBODY), "{said}");
}

/// Release 3 is stopped, and release 2 is the way back while it is on trial itself. Rejects a lapse that sends release 2 on or lets it go.
#[test]
fn a_way_back_never_lapses() {
    let (fleet, join) = on_trial("exit 0");
    for name in ["second", "third"] {
        fleet.ship_draft(&fleet.draft(name, name), &STAGES);
        fleet.pass(1);
        assert_eq!(fleet.page("one"), name);
    }
    script(&fleet.host.dir.join("before"), KEEPS);
    let out = fleet.on(1, &["join", join.to_str().unwrap()]);
    assert!(out.status.success(), "{out:?}");
    fleet.publish("stop", &["page", "3", "it loses rows"]);
    fleet.pass(1);
    fleet.pass(1);
    let lay = fleet.host.dir.join("store-1/lays/one.page.json");
    let own = json_at(&lay)["refusal"].clone();
    assert!(own["why"].as_str().unwrap().contains("keeps the evening"));
    assert_eq!(own["owes"], Value::Null);
    let said = fleet.advance();
    assert!(said.contains("page release 2 waits at h1: "), "{said}");
    script(&fleet.host.dir.join("before"), "exit 0");
    let out = fleet.on(1, &["join", join.to_str().unwrap()]);
    assert!(out.status.success(), "{out:?}");
    fleet.pass(1);
    assert_eq!(fleet.page("one"), "second");
}

/// The guards are those of an offer that nobody answered: one more host alone, and the campaign keeps its files.
#[test]
fn a_release_goes_past_a_campaign_that_somebody_holds_to_one_more_host_alone() {
    for conflict in [false, true] {
        let (fleet, _) = on_trial(if conflict { "exit 0" } else { KEEPS });
        if conflict {
            says(fleet.host.dir.join("text/one/page/PAGE.md"), "mine").unwrap();
        }
        let kept = fleet.page("one");
        fleet.ship_draft(&fleet.draft("second", "second"), &STAGES);
        fleet.pass(1);
        fleet.owed_at_1(3 * DAY - 5);
        let said = fleet.advance();
        assert!(said.contains("page release 2 waits at h1: "), "{said}");
        fleet.owed_at_1(3 * DAY);
        let said = fleet.advance();
        let alone = "page release 2 goes on to h2 alone, without h1: its offer lapsed at 20";
        assert!(said.contains(alone), "{said}");
        fleet.round();
        let pages = ["one", "two", "three"].map(|name| fleet.page(name));
        assert_eq!(pages, [&*kept, "second", "first"]);
        let said = fleet.advance();
        assert!(said.contains("page release 2 waits at h1 h2: "), "{said}");
    }
}

/// The campaign runs this very release. Rejects a lapse of its own revision, which would take the word of the release that is in use.
#[test]
fn a_revision_of_the_release_that_is_laid_never_lapses() {
    let whole = signed();
    whole.test("ready", KEEPS);
    let files = [("LEAD.md", "read this\n"), ("ops/tick", "echo own tick")];
    let tree = whole.made(&[&files[..], &[("a", "own"), ("b", "1"), ("sub/c", "1")]].concat());
    whole
        .host
        .top(&["revise", "whole", "camp", tree.to_str().unwrap()], 0);
    whole.passes_anew();
    let own = whole.own();
    assert_eq!(own["generation"], 1001, "{own}");
    assert!(own["why"].as_str().unwrap().contains("keeps the evening"));
    assert_eq!(own["owes"], Value::Null, "{own}");
}

/// The campaign's READY gives way to another one between two passes. A job behind a wait of some days is a fault of the host in `status`.
fn turns(whole: &Whole, ready: &str) -> Value {
    script(&whole.host.dir.join("ready"), ready);
    let mut join = whole.host.command();
    join.args(["--no-units", "--host", "made-host"]);
    join.args(["--top", &whole.host.path("store"), "join"]);
    let out = join.arg(whole.host.path("whole.json")).output().unwrap();
    assert!(matches!(out.status.code(), Some(0 | 1)), "{out:?}");
    whole.passes_anew();
    let own = whole.own();
    let last = ready.split([' ', ';']).nth(1).unwrap();
    assert!(own["why"].as_str().unwrap().contains(last), "{own}");
    own
}

/// Rejects a job that takes the age of the `keeps` ahead of it for its own, at its first look or at a later one.
#[test]
fn a_job_behind_another_wait_has_a_day_and_the_three_of_its_own() {
    for (first, age) in [(KEEPS, 4), (KEEPS, 2), ("kill -9 $$", 4)] {
        let whole = signed();
        whole.test("ready", first);
        whole.next("2");
        whole.passes_anew();
        whole.owed_for(age * DAY);
        whole.sets(|own| own["since"] = ago(age * DAY).trim().into());
        for _ in 0..3 {
            let own = turns(&whole, BUSY);
            assert_eq!(own["owes"]["lapses"], Value::Null, "{own}");
            assert!(own["busy"].as_str().unwrap() > &*ago(5), "{own}");
        }
        let busy = |minutes: i64| whole.sets(|own| own["busy"] = ago(minutes).trim().into());
        busy(DAY - 5);
        assert_eq!(turns(&whole, BUSY)["owes"]["lapses"], Value::Null);
        busy(DAY);
        let end = turns(&whole, BUSY)["owes"]["lapses"].clone();
        let end = end.as_str().unwrap();
        assert!(
            end > &*ago(5 - 3 * DAY) && end < &*ago(-5 - 3 * DAY),
            "{end}"
        );
        let own = turns(&whole, "echo another set; exit 1");
        assert_eq!(own["owes"]["lapses"], end, "{own}");
        whole.sets(|own| own["owes"]["lapses"] = ago(1).trim().into());
        turns(&whole, BUSY);
        let said = whole.passes_anew();
        assert!(said.contains(NOBODY), "{said}");
    }
}

/// Rejects a `ready` that runs for good by a job between two looks that find the same `keeps`.
#[test]
fn a_ready_that_changes_between_a_job_and_another_reason_lapses() {
    let whole = signed();
    whole.test("ready", KEEPS);
    whole.next("2");
    whole.passes_anew();
    whole.owed_for(DAY);
    let first = whole.own()["owes"]["since"].clone();
    for (ready, lapses) in [(BUSY, false), (KEEPS, true), (BUSY, false), (KEEPS, true)] {
        let own = turns(&whole, ready);
        assert_eq!(own["owes"]["since"], first, "{own}");
        assert_eq!(own["owes"]["lapses"].is_string(), lapses, "{own}");
        assert_eq!(own["busy"].is_string(), ready == BUSY, "{own}");
    }
    // Each job of this campaign takes longer than its day.
    turns(&whole, BUSY);
    whole.sets(|own| {
        own["busy"] = ago(DAY + 60).trim().into();
        own["owes"]["since"] = ago(3 * DAY).trim().into();
    });
    let own = turns(&whole, BUSY);
    assert!(own["owes"]["lapses"].as_str().unwrap() > &*ago(0), "{own}");
    turns(&whole, KEEPS);
    let said = whole.passes_anew();
    assert!(said.contains(NOBODY), "{said}");
    let row = whole.host.row("camp", 2);
    assert!(row["why"][0].as_str().unwrap().contains("lapsed"), "{row}");
}

/// The other direction: the count of a job that is a day old goes on through a `keeps`, and a younger job has none to give.
#[test]
fn a_wait_behind_a_job_takes_over_its_count_alone() {
    for (age, old) in [(DAY - 60, false), (DAY, true)] {
        let whole = signed();
        whole.test("ready", BUSY);
        whole.next("2");
        whole.passes_anew();
        whole.sets(|own| own["busy"] = ago(age).trim().into());
        let own = turns(&whole, BUSY);
        assert_eq!(own["owes"].is_object(), old, "{own}");
        if old {
            whole.sets(|own| own["owes"]["since"] = ago(60).trim().into());
        }
        for _ in 0..2 {
            let own = turns(&whole, KEEPS);
            let since = own["owes"]["since"].as_str().unwrap();
            assert_eq!(since < &*ago(30), old, "{own}");
            assert_eq!(own["busy"], Value::Null, "{own}");
        }
    }
}

/// A hold with an end is no work of the campaign. Rejects a job that takes the age of the hold ahead of it for its own.
#[test]
fn a_job_behind_a_hold_has_its_own_day() {
    let whole = signed();
    whole.test("ready", BUSY);
    let end = format!("KIT-STORE-TIMED-UNTIL-{}Z", &ago(-60)[..16]);
    let hold = whole.say(&end, "", 60);
    whole.next("2");
    whole.passes_anew();
    let own = whole.own();
    assert!(own["why"]
        .as_str()
        .unwrap()
        .contains(". It ends by itself then"));
    assert_eq!(own["busy"], Value::Null, "{own}");
    whole.sets(|own| own["since"] = ago(2 * DAY).trim().into());
    fs::remove_file(hold).unwrap();
    for _ in 0..2 {
        let own = turns(&whole, BUSY);
        assert!(own["busy"].as_str().unwrap() > &*ago(5), "{own}");
        assert_eq!(own["owes"], Value::Null, "{own}");
    }
}
