//! Hosts out of the publisher's count, installs that end early, and looks that wait for a lock.

use super::edge::{said, words, One, BOTH, FIRST, LATER};
use super::looked::{lacks, passes};
use super::*;

const FORGOT: &str = "The publisher forgot h3: it is on hold. Its next report ends this";

impl Fleet {
    fn others(&self) {
        for n in [1, 2, 4, 5, 1, 2, 4, 5] {
            self.reports(n);
        }
    }

    /// Host 3 is no target, has release 1, and sent its last report two hours ago.
    fn silent_third() -> Fleet {
        let fleet = Fleet::new();
        fleet.reports(3);
        fleet.sends("tool", &elsewhere(BOTH, FIRST));
        fleet.reports(3);
        fleet.reports(3);
        fleet.others();
        fleet.passed(&words(&fleet.act("tool", &[])));
        fleet.others();
        fleet.at_third(|report| report["at"] = ago(120).trim().into());
        fleet
    }

    fn at_third(&self, what: impl Fn(&mut Value)) {
        change(&self.host.dir.join("channel/hosts/h3.json"), what);
    }

    #[track_caller]
    fn passed(&self, call: &[&str]) -> String {
        let asked = self.asks("channel", call);
        passes(&self.again(call, &self.pass_of(&asked)));
        asked
    }

    #[track_caller]
    fn line_on_third(&self) -> Option<String> {
        let said = self.advance();
        let line = said.lines().find(|line| line.contains("h3"));
        line.map(str::to_owned)
    }
}

fn elsewhere(own: One, way: One) -> Value {
    let mut said = said(own, way);
    said["targets"]["hosts"]
        .as_object_mut()
        .unwrap()
        .remove("h3");
    said
}

/// Release 3 sends version 2, and host 3 hears version 1 alone. Rejects an activation that leaves host 3 deaf without a word once `forget` took it out, an
/// `advance` that keeps silent on it, and one that sets a deadline for it.
#[test]
fn an_activation_names_each_host_that_forget_took_out() {
    let fleet = Fleet::silent_third();
    let at = json_at(&fleet.host.dir.join("channel/hosts/h3.json"))["at"].clone();
    fleet.publish("forget", &["h3", "it is on hold"]);
    fleet.advance();
    fleet.sends("tool", &elsewhere(LATER, BOTH));
    fleet.others();
    let why = format!(
        "h3: no report since {}, so nothing says what it has now",
        at.as_str().unwrap()
    );
    lacks(&fleet.author(&words(&fleet.act("tool", &[]))), &why);
    let asked = fleet.passed(&words(
        &fleet.act("tool", &["--behind", "h3 its hold ends tomorrow"]),
    ));
    let line = format!("it leaves behind {why}. Its author says: its hold ends tomorrow");
    assert!(asked.contains(&line), "{asked}");
    fleet.others();
    let since = |row: &mut Value| row["direct"]["since"] = ago(2 * 24 * 60).trim().into();
    fleet.head_with("tool", since);
    let line = fleet.line_on_third().unwrap();
    assert!(
        line.contains(&why) && line.contains(FORGOT) && !line.contains("ended at"),
        "{line}"
    );
    fleet.reports(3);
    fleet.pass(3);
    fleet.reports(3);
    assert_eq!(fleet.line_on_third(), None);
}

/// Rejects results of both roles that end as `forget` takes out a silent host which the text already names.
#[test]
fn a_forget_between_the_looks_and_the_call_voids_no_result() {
    let fleet = Fleet::silent_third();
    fleet.sends("tool", &elsewhere(LATER, BOTH));
    fleet.shipped(61);
    fleet.others();
    let act = fleet.act("tool", &["--behind", "h3 its hold ends tomorrow"]);
    let asked = fleet.asks("channel", &words(&act));
    let passed = fleet.pass_of(&asked);
    fleet.publish("forget", &["h3", "it is on hold"]);
    passes(&fleet.again(&words(&act), &passed));
}

/// Rejects a mark of an earlier build, which has no joins, that counts for nothing, and a mark that counts against a kit which the host never had.
#[test]
fn a_mark_counts_for_the_kits_that_its_host_had() {
    let fleet = Fleet::silent_third();
    let without = |mark: &mut Value| {
        for name in ["last", "joins"] {
            mark.as_object_mut().unwrap().remove(name);
        }
    };
    fleet.publish("forget", &["h3", "it is on hold"]);
    let mark = json_at(&fleet.host.dir.join("channel/hosts/h3.json"));
    assert_eq!(
        mark["joins"],
        json!({"kit-store": [], "tool": ["c3"]}),
        "{mark}"
    );
    fleet.sends("tool", &elsewhere(LATER, BOTH));
    fleet.others();
    let act = fleet.act("tool", &[]);
    fleet.at_third(without);
    lacks(
        &fleet.author(&words(&act)),
        "h3: the publisher forgot it at ",
    );
    fleet.at_third(|mark| mark["joins"] = json!({"desk": ["c3"]}));
    let asked = fleet.passed(&words(&act));
    assert!(!asked.contains("h3"), "{asked}");
}

/// Rejects a host that is gone for good and still holds up each activation, a text for both roles that says nothing of it, and a target that such a word takes out.
#[test]
fn a_host_that_is_gone_for_good_holds_up_no_activation() {
    let fleet = Fleet::silent_third();
    fleet.publish("forget", &["h3", "it is on hold"]);
    let said = fleet.publish("forget", &["h3", "the machine was given back", "--gone"]);
    assert!(said.contains("h3 counts as gone for good"), "{said}");
    let again = fleet.publish("forget", &["h3", "x", "--gone"]);
    assert!(again.contains("h3 is gone since "), "{again}");
    fleet.sends("tool", &elsewhere(LATER, BOTH));
    fleet.others();
    let asked = fleet.passed(&words(&fleet.act("tool", &[])));
    let line = "it counts as gone for good, so nobody asks what it hears: h3: the machine was given back\n";
    assert!(asked.contains(line), "{asked}");
    let status = fleet.says();
    assert!(status.contains("h3: gone for good since "), "{status}");
    assert_eq!(fleet.line_on_third(), None);
    fleet.others();
    let named = fleet.component("tool", "4", &said_of_all());
    fleet.passed(&named.with(&["--fence", "h3 it is gone"]).words());
    fleet.others();
    lacks(
        &fleet.author(&words(&fleet.act("tool", &[]))),
        "h3: it is a target and has no report",
    );
}

fn said_of_all() -> Value {
    said(One("4", 2, [1, 2]), LATER)
}

/// Rejects a look that waits without an end for one that is stopped, and one that gives up at once.
#[test]
fn a_look_waits_some_seconds_for_another_one() {
    let fleet = Fleet::new();
    fleet.takes("tool", &said(BOTH, FIRST));
    fleet.reports(1);
    let leases = fleet.host.dir.join("store-1/store/c1.tool/leases");
    let file = fs::File::open(leases.join("looks.lock")).unwrap();
    file.lock().unwrap();
    let begun = std::time::Instant::now();
    let (code, own) = fleet.effective(1, &[]);
    let took = begun.elapsed();
    let why = own.to_string();
    assert!(
        code == 2
            && own["loaded"] == "unknown"
            && why
                .contains("the leases do not read: another look has held looks.lock for 5 seconds"),
        "{code}: {own}"
    );
    assert!((5..60).contains(&took.as_secs()), "{took:?}");
    std::thread::scope(|scope| {
        let look = scope.spawn(|| fleet.effective(1, &[]));
        std::thread::sleep(Duration::from_millis(700));
        file.unlock().unwrap();
        let (code, own) = look.join().unwrap();
        assert!(code == 0 && own["loaded"] == json!([]), "{code}: {own}");
    });
}

/// The machine that stopped release 2 has a clock ahead of the one that ships its tree again. Rejects a shipment that the same `stop` would end later, and a cure with
/// another tree that waits for that clock.
#[test]
fn a_tree_goes_out_again_behind_the_time_of_its_stop() {
    let fleet = Fleet::new();
    let first = fleet.component("tool", "2", &said(BOTH, FIRST));
    fleet.checked("channel", &first.words());
    fleet.round();
    let mut own = said(BOTH, FIRST);
    own["build"] = "build 2 again".into();
    let again = fleet.component("tool", "2", &own);
    let mut again = again.words();
    again[5] = first.words()[5];
    fleet.publish("stop", &["tool", "2", "its manifest is wrong"]);
    let clock = |minutes: i64| {
        fleet.head_with("tool", |row| {
            let row = row.as_object_mut().unwrap();
            let stops = row.get_mut("stops").and_then(Value::as_array_mut);
            for stop in stops.into_iter().flatten() {
                stop["at"] = ago(minutes).into();
            }
            if let Some(back) = row.get_mut("back").filter(|back| back.is_object()) {
                back["at"] = ago(minutes).into();
            }
        });
    };
    clock(-10);
    let out = fleet.author(&again);
    lacks(&out, "the `stop` of this very tree in ");
    lacks(&out, "So that `stop` would end this release too");
    fleet.asks(
        "channel",
        &fleet
            .component("tool", "3", &said(One("3", 1, [1, 2]), FIRST))
            .words(),
    );
    clock(1);
    fleet.checked("channel", &again);
}

/// Release 2 is in force again behind a `stop` of release 3, and a hand stops release 4, which has the tree of release 2 and waited. Rejects a refusal of each later
/// release that names no act which ends this state.
#[test]
fn the_refusal_behind_the_stop_of_a_waiting_release_names_what_opens_the_way() {
    let fleet = Fleet::new();
    let first = fleet.component("tool", "2", &said(BOTH, FIRST));
    let lets = |call: &direct::Made| {
        fleet.checked("channel", &call.words());
        fleet.round();
    };
    let stands = || {
        fleet.passed(&words(&fleet.act("tool", &[])));
        fleet.round();
    };
    lets(&first);
    stands();
    let third = One("3", 1, [1, 2]);
    lets(&fleet.component("tool", "3", &said(third, BOTH)));
    stands();
    let twin = fleet.component("tool", "4", &said(BOTH, third));
    let mut twin = twin.words();
    let tree = first.words()[5].to_owned();
    twin[5] = &tree;
    fleet.checked("channel", &twin);
    fleet.round();
    for n in ["3", "4"] {
        passes(&fleet.stop("tool", n));
        fleet.round();
    }
    let cure = fleet.component("tool", "5", &said(One("5", 1, [1, 2]), BOTH));
    let out = fleet.author(&cure.words());
    lacks(
        &out,
        "What opens the way is a `stop` with the number 2. It leads to release 1, and a `ship --direct` goes through behind it",
    );
    passes(&fleet.stop("tool", "2"));
    fleet.round();
    let cure = fleet.component("tool", "5", &said(One("5", 1, [1, 2]), FIRST));
    lets(&cure);
    stands();
}

/// Host 3 is gone for good and had desk, which release 3 of tool exchanges messages with. Rejects a text that names a gone host of tool alone.
#[test]
fn a_gone_host_of_a_component_that_the_call_meets_stands_in_the_text() {
    let fleet = Fleet::silent_third();
    fleet.desks();
    fleet.sends("desk", &elsewhere(BOTH, FIRST));
    fleet.round();
    fleet.passed(&words(&fleet.act("desk", &[])));
    fleet.round();
    fleet.at_third(|report| report["at"] = ago(120).trim().into());
    fleet.publish("forget", &["h3", "the machine was given back", "--gone"]);
    fleet.at_third(|mark| mark["joins"] = json!({"desk": ["c3"]}));
    let mut own = elsewhere(One("3", 1, [1, 2]), BOTH);
    own["with"] = json!(["desk"]);
    fleet.sends("tool", &own);
    fleet.others();
    let asked = fleet.passed(&words(&fleet.act("tool", &[])));
    let line = "it counts as gone for good, so nobody asks what it hears: h3: the machine was given back\n";
    assert!(asked.contains(line), "{asked}");
}
