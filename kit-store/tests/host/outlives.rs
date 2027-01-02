//! What a campaign changed on a release outlives a `stop` of that release and one of the later release behind it (#591).

use super::*;
use std::time::SystemTime;

const LEAD: (&str, &str) = ("LEAD.md", "read this\n");

/// Ships a release with these texts in `a`, `b` and `c`.
fn ship(whole: &Whole, [a, b, c]: [&str; 3], more: &[&str]) {
    whole.ship_on(
        &[LEAD, ("ops/tick", TICK), ("a", a), ("b", b), ("c", c)],
        more,
    );
}

fn texts(whole: &Whole) -> [String; 3] {
    ["a", "b", "c"].map(|name| whole.read(name))
}

fn edit(whole: &Whole, changes: &[(&str, &str)]) {
    for (path, text) in changes {
        fs::write(whole.at(path), text).unwrap();
    }
}

/// Makes these changes of the campaign its own revision, which passes its checks. The answer is its digest.
fn own(whole: &Whole, changes: &[(&str, &str)]) -> String {
    edit(whole, changes);
    whole.revise();
    whole.host.pass();
    whole.revision()
}

fn stop(whole: &Whole, release: &str) -> String {
    whole.publish(&["stop", "camp", release, "it loses rows"])
}

/// The number of the newest release on trial. Each way back of a `stop` takes one too.
fn newest(whole: &Whole) -> String {
    let head = body(&whole.host.dir.join("channel/head.json"));
    head["kits"]["camp"]["staged"]["release"]["generation"].to_string()
}

/// Release 1 stands with these changes of the campaign, and the campaign runs release 2 on trial, which changed `a`. The cleanup spares no tree
/// for its age.
fn on_trial(ahead: &[(&str, &str)]) -> Whole {
    let whole = Whole::new();
    whole.host.config(0, 0);
    ship(&whole, ["1", "1", "1"], &[]);
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    if !ahead.is_empty() {
        own(&whole, ahead);
    }
    ship(&whole, ["2", "1", "1"], &[]);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    whole
}

/// The first case of #591. Release 3 is joined to the change that the campaign made on release 2, or its publisher took it in. Rejects a
/// way back to release 1 that takes the change away, and one that is refused because it would.
#[test]
fn a_change_made_on_a_trial_outlives_the_stops_of_that_trial_and_of_the_later_one() {
    for acts in [
        &["2", "pass", "3"][..],
        &["2", "3"],
        &["3", "2"],
        &["3", "pass", "2"],
        &["go-back"],
    ] {
        for takes in [false, true] {
            let whole = on_trial(&[]);
            let mine = own(&whole, &[("b", "mine")]);
            match takes {
                true => ship(&whole, ["3", "mine, and better", "1"], &[&mine]),
                false => ship(&whole, ["3", "1", "1"], &[]),
            }
            whole.host.pass();
            assert_eq!(whole.read("a"), "3");
            for act in acts {
                match *act {
                    "pass" => drop(whole.host.pass()),
                    "go-back" => drop(
                        whole
                            .host
                            .top(&["go-back", "whole", "camp", "1", "a doubt"], 0),
                    ),
                    release => drop(stop(&whole, release)),
                }
            }
            let said = whole.host.pass();
            assert_eq!(
                texts(&whole),
                ["1", "mine", "1"],
                "{acts:?}, {takes}: {said}"
            );
            assert!(said.contains("camp holds release 1 in this"), "{said}");
            assert!(!said.contains("were not laid"), "{said}");
        }
    }
}

/// The second case of #591, as an edit, as a revision and in a release that took the revision in. Release 2 had changed the same file, so
/// nothing joins the change to release 1. Rejects a way back that lays the text of release 1 over it, and a stop that leaves the campaign on
/// release 3 without a word.
#[test]
fn a_change_that_the_way_back_cannot_take_along_stays_and_is_named() {
    for case in ["an edit", "a revision", "taken in"] {
        let whole = on_trial(&[]);
        edit(&whole, &[("a", "mine")]);
        let mine = if case == "an edit" {
            String::new()
        } else {
            whole.revise()
        };
        whole.host.pass();
        match case {
            "taken in" => ship(&whole, ["mine", "1", "3"], &[&mine]),
            _ => ship(&whole, ["2", "1", "3"], &[]),
        }
        whole.host.pass();
        assert_eq!(texts(&whole), ["mine", "1", "3"], "{case}");
        stop(&whole, "2");
        whole.host.pass();
        let word = stop(&whole, "3");
        // The report has no change of the campaign where its text is the one of the release.
        assert_eq!(
            word.contains("whole/camp can stay with release 3: it "),
            case != "taken in",
            "{case}: {word}"
        );
        for _ in 0..2 {
            let said = whole.host.pass();
            assert_eq!(texts(&whole), ["mine", "1", "3"], "{case}: {said}");
            assert!(
                said.contains("release 1 ") || said.contains("Release 1 "),
                "{said}"
            );
            assert!(said.contains("both changed a"), "{case}: {said}");
        }
        let place = whole.host.path("channel.json");
        for said in [
            whole.publish(&["advance"]),
            whole.host.ok(&["fleet", &place]),
        ] {
            let line = said
                .lines()
                .find(|line| line.contains("whole/camp keeps release 3. "));
            assert!(
                line.is_some_and(|line| line.contains("both changed a")),
                "{case}: {said}"
            );
        }
    }
}

/// The campaign goes on with its files while it runs release 3. Rejects a way back that brings an earlier text of it, one that brings back what it
/// took out again, and one that waits for a file which reads as release 1 has it.
#[test]
fn a_way_back_over_two_trials_takes_the_last_text_of_the_campaign() {
    for (first, then, stops, left) in [
        (
            ("b", "mine"),
            [("b", "again"), ("c", "mine")],
            &["2", "3"][..],
            ["1", "again", "mine"],
        ),
        (
            ("b", "mine"),
            [("b", "1"), ("c", "mine")],
            &["2", "3"],
            ["1", "1", "mine"],
        ),
        (
            ("a", "mine"),
            [("a", "1"), ("b", "mine")],
            &["2", "3"],
            ["1", "mine", "1"],
        ),
        // Release 2 is still on trial, so what the campaign changed on it is in the tree that comes back.
        (
            ("b", "mine"),
            [("b", "1"), ("c", "mine")],
            &["3"],
            ["2", "1", "mine"],
        ),
    ] {
        let whole = on_trial(&[]);
        own(&whole, &[first]);
        let third = if first.0 == "a" {
            ["2", "1", "3"]
        } else {
            ["3", "1", "1"]
        };
        ship(&whole, third, &[]);
        whole.host.pass();
        own(&whole, &then);
        for release in stops {
            stop(&whole, release);
        }
        let said = whole.host.pass();
        assert_eq!(texts(&whole), left, "{then:?}, {stops:?}: {said}");
    }
}

/// The campaign changes `b` on release 2 and on release 3, and the next release takes each change in. In the first case the campaign then takes up
/// the text that release 3 had. In the other two it goes on with release 4, and release 5 has one more text. Rejects a way back that brings the
/// change of release 2 back, which the campaign had changed again by then.
#[test]
fn a_way_back_over_changes_that_releases_took_in_brings_the_last_one_alone() {
    for (on_3, fourth, then) in [
        ("again", "again", "better"),
        ("again", "best", ""),
        ("1", "best", ""),
    ] {
        let whole = on_trial(&[]);
        let mine = own(&whole, &[("b", "mine")]);
        ship(&whole, ["3", "better", "1"], &[&mine]);
        whole.host.pass();
        let mine = own(&whole, &[("b", on_3)]);
        ship(&whole, ["4", fourth, "1"], &[&mine]);
        whole.host.pass();
        let (last, releases) = if then.is_empty() {
            ship(&whole, ["5", "other", "1"], &[]);
            whole.host.pass();
            assert_eq!(texts(&whole), ["5", "other", "1"]);
            (on_3, &["2", "3", "4", "5"][..])
        } else {
            own(&whole, &[("b", then)]);
            (then, &["2", "3", "4"][..])
        };
        for release in releases {
            stop(&whole, release);
        }
        let said = whole.host.pass();
        assert_eq!(texts(&whole), ["1", last, "1"], "{fourth}: {said}");
    }
}

/// Release 3 names the revision that the campaign made on release 2. In the first two cases it has the text from ahead of the change, so its files wait
/// until the campaign has taken the change out. In the third one it has the text of release 1. Rejects a way back that brings the change back, and one
/// that waits for it.
#[test]
fn a_change_that_gave_way_to_a_later_release_comes_back_by_no_stop() {
    for (file, third) in [
        ("b", ["3", "1", "1"]),
        ("a", ["2", "3", "1"]),
        ("a", ["1", "3", "1"]),
    ] {
        let whole = on_trial(&[]);
        let mine = own(&whole, &[(file, "mine")]);
        ship(&whole, third, &[&mine]);
        let said = whole.host.pass();
        let waits = third[0] != "1";
        assert_eq!(
            said.contains("takes the campaign's change away"),
            waits,
            "{said}"
        );
        let text = if file == "a" { third[0] } else { third[1] };
        own(&whole, &[(file, text), ("c", "mine")]);
        assert_eq!(texts(&whole), [third[0], third[1], "mine"]);
        stop(&whole, "2");
        stop(&whole, "3");
        let said = whole.host.pass();
        assert_eq!(texts(&whole), ["1", "1", "mine"], "{third:?}: {said}");
    }
}

/// Release 2 has a text of its own in `a`, and the campaign changes it there. Release 4 has the text of release 1 again. In the first case the
/// campaign makes its last change on release 4. In the second one it makes that on release 3, which has the text of release 1 too, and release 4
/// takes the change in with a better text. Rejects a way back that waits for the text of release 2, since the last change was made from the text
/// that release 1 has.
#[test]
fn a_last_change_made_from_the_text_of_the_earlier_release_holds_no_way_back() {
    for taken in [false, true] {
        let whole = on_trial(&[]);
        let mine = own(&whole, &[("a", "mine")]);
        if taken {
            ship(&whole, ["1", "2", "1"], &[&mine]);
            whole.host.pass();
            let last = own(&whole, &[("a", "last")]);
            ship(&whole, ["better", "2", "1"], &[&last]);
        } else {
            ship(&whole, ["2", "1", "3"], &[]);
            whole.host.pass();
            assert_eq!(texts(&whole), ["mine", "1", "3"]);
            own(&whole, &[("a", "2")]);
            ship(&whole, ["1", "1", "4"], &[]);
        }
        whole.host.pass();
        if !taken {
            assert_eq!(texts(&whole), ["1", "1", "4"]);
            own(&whole, &[("a", "last")]);
        }
        for release in ["2", "3", "4"] {
            stop(&whole, release);
        }
        let said = whole.host.pass();
        assert_eq!(texts(&whole), ["last", "1", "1"], "{taken}: {said}");
    }
}

/// The campaign changes `b` on release 2 and again on release 3, and release 3 took the first change in. The text from ahead of the second one is back
/// then: release 5 has it, or the campaign takes it up for release 4. Rejects a way back that puts the second change in the place of the text that
/// the campaign has now, and one that takes this text for one of the release.
#[test]
fn a_file_that_reads_as_ahead_of_its_last_change_keeps_its_text() {
    for by_hand in [false, true] {
        let whole = on_trial(&[]);
        let mine = own(&whole, &[("b", "mine")]);
        ship(&whole, ["3", "mine", "1"], &[&mine]);
        whole.host.pass();
        let again = own(&whole, &[("b", "again")]);
        let fourth = if by_hand { "mine" } else { "again" };
        ship(&whole, ["4", fourth, "1"], &[&again]);
        let said = whole.host.pass();
        let waits = said.contains("takes the campaign's change away");
        assert_eq!(waits, by_hand, "{said}");
        let (c, releases) = match by_hand {
            true => {
                own(&whole, &[("b", "mine"), ("c", "mine")]);
                assert_eq!(texts(&whole), ["4", "mine", "mine"]);
                ("mine", &["2", "3", "4"][..])
            }
            false => {
                ship(&whole, ["5", "mine", "1"], &[]);
                whole.host.pass();
                assert_eq!(texts(&whole), ["5", "mine", "1"]);
                ("1", &["2", "3", "4", "5"][..])
            }
        };
        for release in releases {
            stop(&whole, release);
        }
        let said = whole.host.pass();
        assert_eq!(texts(&whole), ["1", "mine", c], "{by_hand}: {said}");
    }
}

/// The campaign changes `b` on release 2, and release 3 takes that in with a text of its own. The campaign takes a second change out for release 4, and
/// release 5 takes a third one in. Rejects a way back that stops at the second change, and so waits for the text of release 3.
#[test]
fn a_change_that_gave_way_hides_no_earlier_one() {
    let whole = on_trial(&[]);
    let first = own(&whole, &[("b", "first")]);
    ship(&whole, ["3", "2", "1"], &[&first]);
    whole.host.pass();
    let second = own(&whole, &[("b", "second")]);
    ship(&whole, ["4", "2", "1"], &[&second]);
    whole.host.pass();
    own(&whole, &[("b", "2"), ("c", "mine")]);
    assert_eq!(texts(&whole), ["4", "2", "mine"]);
    let third = own(&whole, &[("b", "third")]);
    ship(&whole, ["5", "better", "mine"], &[&third]);
    whole.host.pass();
    assert_eq!(texts(&whole), ["5", "better", "mine"]);
    for release in ["2", "3", "4", "5"] {
        stop(&whole, release);
    }
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["1", "third", "mine"], "{said}");
}

/// The campaign takes its change of release 2 out, since release 3 has the text from ahead of it, and release 4 has one more text. Rejects a way back
/// that brings the change back, and one that lays the text of release 4 in release 1 for one of the campaign.
#[test]
fn a_change_that_gave_way_leaves_the_text_of_the_release_alone() {
    let whole = on_trial(&[]);
    let mine = own(&whole, &[("b", "mine")]);
    ship(&whole, ["3", "1", "1"], &[&mine]);
    whole.host.pass();
    own(&whole, &[("b", "1"), ("c", "mine")]);
    assert_eq!(texts(&whole), ["3", "1", "mine"]);
    ship(&whole, ["4", "other", "1"], &[]);
    whole.host.pass();
    assert_eq!(texts(&whole), ["4", "other", "mine"]);
    for release in ["2", "3", "4"] {
        stop(&whole, release);
    }
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["1", "1", "mine"], "{said}");
}

/// A later release writes over what the campaign changed on release 2. In the first case release 3 had taken the change in, and release 2 had
/// another text of the file than release 1. In the second one the change took out what the campaign had changed in release 1. Rejects a way back
/// that waits for a text which stands nowhere any more, and one that brings back what the campaign took out.
#[test]
fn a_change_that_a_later_release_wrote_over_holds_no_way_back() {
    for ahead in [false, true] {
        let whole = on_trial(if ahead { &[("b", "mine")] } else { &[] });
        let (change, third, fourth) = match ahead {
            true => (("b", "1"), ["2", "3", "1"], ["2", "1", "4"]),
            false => (("a", "mine"), ["mine", "1", "3"], ["4", "1", "1"]),
        };
        let mine = own(&whole, &[change]);
        ship(&whole, third, &[&mine]);
        whole.host.pass();
        ship(&whole, fourth, &[]);
        whole.host.pass();
        assert_eq!(texts(&whole), fourth);
        for release in ["2", "3", "4"] {
            stop(&whole, release);
        }
        let said = whole.host.pass();
        assert_eq!(texts(&whole), ["1", "1", "1"], "{ahead}: {said}");
    }
}

/// The campaign changed a file on release 2 and another one on release 3, and release 4 is on trial. Rejects a stop of 3 and 4 that loses the
/// second change, or calls release 2 a failed one because its way back would.
#[test]
fn a_way_back_to_a_trial_takes_along_what_changed_on_the_one_in_between() {
    let whole = on_trial(&[]);
    own(&whole, &[("b", "mine")]);
    ship(&whole, ["3", "1", "1"], &[]);
    whole.host.pass();
    own(&whole, &[("c", "mine")]);
    ship(&whole, ["4", "1", "1"], &[]);
    whole.host.pass();
    assert_eq!(texts(&whole), ["4", "mine", "mine"]);
    stop(&whole, "3");
    stop(&whole, "4");
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["2", "mine", "mine"], "{said}");
    assert!(
        said.contains("whole/camp: release 2 is on trial here"),
        "{said}"
    );
    stop(&whole, "2");
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["1", "mine", "mine"], "{said}");
}

/// The host went back from release 3, and the campaign then took out what it had changed there. Rejects a later way back that counts the trial of
/// release 3 once more, and so brings that change back.
#[test]
fn a_trial_that_the_host_has_left_adds_nothing_to_a_later_way_back() {
    for later in [false, true] {
        let whole = on_trial(&[]);
        own(&whole, &[("a", "mine"), ("b", "mine")]);
        ship(&whole, ["2", "1", "3"], &[]);
        whole.host.pass();
        own(&whole, &[("a", "again")]);
        ship(&whole, ["2", "1", "4"], &[]);
        whole.host.pass();
        stop(&whole, "3");
        stop(&whole, "4");
        whole.host.pass();
        assert_eq!(texts(&whole), ["again", "mine", "1"]);
        own(&whole, &[("a", "2")]);
        if later {
            ship(&whole, ["2", "1", "5"], &[]);
            whole.host.pass();
            assert_eq!(texts(&whole), ["2", "mine", "5"]);
            stop(&whole, &newest(&whole));
        }
        stop(&whole, "2");
        let said = whole.host.pass();
        assert_eq!(texts(&whole), ["1", "mine", "1"], "{later}: {said}");
    }
}

/// The campaign refuses the way back from the stopped release 2 for good, takes its change out there, and a later release comes. Rejects a way back
/// from that one which reads the change in the tree that release 2 had once.
#[test]
fn a_stopped_trial_that_the_campaign_went_on_with_counts_as_it_was_left() {
    let whole = on_trial(&[]);
    own(&whole, &[("b", "mine")]);
    ship(&whole, ["3", "1", "1"], &[]);
    whole.host.pass();
    stop(&whole, "3");
    whole.host.pass();
    assert_eq!(texts(&whole), ["2", "mine", "1"]);
    whole.test(
        "ready",
        "! grep -q 1 \"$TREE/a\" || { echo never again; exit 1; }",
    );
    stop(&whole, "2");
    whole.host.pass();
    edit(&whole, &[("b", "1"), ("c", "mine")]);
    ship(&whole, ["4", "1", "1"], &[]);
    whole.host.pass();
    own(&whole, &[]);
    assert_eq!(texts(&whole), ["4", "1", "mine"]);
    whole.test("ready", "true");
    stop(&whole, &newest(&whole));
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["1", "1", "mine"], "{said}");
}

/// The way back from the stopped release 2 fails its checks, so the campaign goes on there with its change, and a later release takes that change in.
/// Rejects a way back from that one which loses the change, since a stop had ended release 2 by then.
#[test]
fn a_change_made_on_a_stopped_trial_that_stays_in_use_outlives_the_later_release() {
    let whole = on_trial(&[]);
    let mine = own(&whole, &[("b", "mine")]);
    let closed = whole.host.path("closed");
    let text = format!("[ ! -e {closed} ] || ! grep -q 1 \"$TREE/a\"");
    script(&whole.host.dir.join("refuses"), &text);
    whole.renew(&[("checks", json!({"reads": "refuses"}))]);
    fs::write(&closed, "").unwrap();
    stop(&whole, "2");
    whole.host.pass();
    assert_eq!(texts(&whole), ["2", "mine", "1"]);
    ship(&whole, ["4", "mine", "1"], &[&mine]);
    whole.host.pass();
    assert_eq!(texts(&whole), ["4", "mine", "1"]);
    fs::remove_file(&closed).unwrap();
    stop(&whole, &newest(&whole));
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["1", "mine", "1"], "{said}");
}

/// The campaign takes its change of release 1 out on release 2, whose tree then reads as it was shipped, and the host comes back there from release 3.
/// Rejects a second way back that sees no change of the campaign in such a tree, and so brings the former one back.
#[test]
fn a_change_that_was_taken_out_stays_out_where_the_tree_reads_as_shipped() {
    let whole = on_trial(&[("b", "mine")]);
    own(&whole, &[("b", "1")]);
    ship(&whole, ["3", "1", "1"], &[]);
    whole.host.pass();
    stop(&whole, "3");
    whole.host.pass();
    assert_eq!(texts(&whole), ["2", "1", "1"]);
    stop(&whole, "2");
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["1", "1", "1"], "{said}");
}

/// The build ahead of this one dropped the record of each trial ahead of a release that came to stand. Rejects a way back from that release which
/// takes the change for a text of the publisher then.
#[test]
fn a_change_outlives_the_stops_where_no_record_tells_when_it_was_made() {
    let whole = on_trial(&[]);
    whole.test("used", "echo 9");
    own(&whole, &[("b", "mine")]);
    ship(&whole, ["3", "1", "1"], &[]);
    whole.host.pass();
    stop(&whole, "2");
    assert!(whole
        .publish(&["advance"])
        .contains("camp release 3 stands"));
    whole.host.pass();
    change(&whole.host.dir.join("store/state.json"), |state| {
        state["tried"] = json!({});
    });
    stop(&whole, "3");
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["1", "mine", "1"], "{said}");
}

/// The campaign takes its change of release 1 out on release 2. Release 3 waits for it when release 4 arrives. Rejects a host that then takes the
/// files as they stand for what its trial of release 2 began with, and so brings the change back.
#[test]
fn a_release_that_waits_leaves_the_beginning_of_the_trial_in_use_as_it_was() {
    let whole = on_trial(&[("b", "mine")]);
    own(&whole, &[("b", "1"), ("c", "mine")]);
    whole.test(
        "ready",
        "! grep -q 3 \"$TREE/a\" || { echo a landing; exit 1; }",
    );
    for a in ["3", "4"] {
        ship(&whole, [a, "1", "1"], &[]);
        whole.host.pass();
        assert_eq!(texts(&whole), ["2", "1", "mine"]);
    }
    for release in ["2", "3", "4"] {
        stop(&whole, release);
    }
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["1", "1", "mine"], "{said}");
}

/// Release 3 came while release 2 was on trial, and stands by now. Release 2 stood ahead of it, or was stopped. Rejects a stop of release 3 that
/// loses what the campaign changed on release 2, a host that takes the way over release 1 and is held there, and a `go-back` without a number that
/// leads to the stopped release, whose stop the head has forgotten.
#[test]
fn a_change_made_on_a_trial_outlives_the_stop_of_a_later_release_that_stands() {
    for (stopped, file, left) in [
        (false, "b", ["2", "mine", "1"]),
        (false, "a", ["mine", "1", "1"]),
        (true, "b", ["1", "mine", "1"]),
    ] {
        for end in ["joined", "taken in", "go-back", "go-back behind the stop"] {
            if end.starts_with("go-back") && !stopped {
                continue;
            }
            let whole = on_trial(&[]);
            whole.test("used", "echo 9");
            let mine = own(&whole, &[(file, "mine")]);
            let holds = [&*mine];
            let (a, b) = if file == "a" { ("2", "1") } else { ("3", "1") };
            match end {
                "taken in" if file == "a" => ship(&whole, ["mine", b, "3"], &holds),
                "taken in" => ship(&whole, [a, "mine", "3"], &holds),
                _ => ship(&whole, [a, b, "3"], &[]),
            }
            whole.host.pass();
            if stopped {
                stop(&whole, "2");
            }
            assert!(whole
                .publish(&["advance"])
                .contains("camp release 3 stands"));
            whole.host.pass();
            if end != "go-back" {
                stop(&whole, "3");
            }
            if end.starts_with("go-back") {
                let said = whole.host.top(&["go-back", "whole", "camp", "a doubt"], 0);
                assert!(
                    said.contains("goes back from release 3 to release 1"),
                    "{said}"
                );
            }
            let said = whole.host.pass();
            assert_eq!(texts(&whole), left, "{stopped}, {end}: {said}");
        }
    }
}

/// Rejects a cleanup that drops the trees with a change of the campaign once release 3 stands, and one that keeps those of each trial.
#[test]
fn a_trial_ahead_of_a_release_that_stands_keeps_its_trees_for_a_change_alone() {
    for changes in [&[][..], &[("b", "mine")]] {
        let whole = on_trial(&[]);
        whole.test("used", "echo 9");
        if !changes.is_empty() {
            own(&whole, changes);
        }
        ship(&whole, ["3", "1", "1"], &[]);
        let kept = "release 2 ran here on trial, and a stop of a later one can lead back to it";
        assert!(whole.host.pass().contains(kept));
        assert!(whole
            .publish(&["advance"])
            .contains("camp release 3 stands"));
        whole.host.pass();
        let said = whole.host.pass();
        assert_eq!(said.contains(kept), !changes.is_empty(), "{said}");
    }
}

/// `SUMS` follows from the other files, and the campaign wrote it beside its change, which it took out again. Rejects a way back that takes the
/// list for a change of its own, and so leaves a third one.
#[test]
fn a_way_back_over_two_trials_brings_the_list_of_the_release_back() {
    let whole = Whole::new();
    script(
        &whole.host.dir.join("renew"),
        "echo \"anew of $(cat a)\" > SUMS",
    );
    whole.renew(&[("renewed", json!(["SUMS"])), ("renew", "renew".into())]);
    let ship = |a: &str| {
        let files = [
            LEAD,
            ("ops/tick", TICK),
            ("a", a),
            ("b", "1"),
            ("SUMS", "raw\n"),
        ];
        whole.ship_on(&files, &[]);
        whole.host.pass();
    };
    ship("1");
    whole.publish(&["sign", "camp"]);
    ship("2");
    own(&whole, &[("b", "mine"), ("SUMS", "of mine\n")]);
    ship("3");
    assert_eq!(whole.read("SUMS"), "anew of 3\n");
    own(&whole, &[("b", "1"), ("SUMS", "of 3\n")]);
    stop(&whole, "2");
    stop(&whole, "3");
    let said = whole.host.pass();
    let all = ["a", "b", "SUMS"].map(|path| whole.read(path));
    assert_eq!(all, ["1", "1", "raw\n"], "{said}");
}

/// A kit that starts by its links has no directory of the campaign. Its revision is a tree given by hand, and release 3 took it in.
#[test]
fn a_given_tree_of_a_kit_without_a_directory_outlives_two_stops() {
    let host = Host::new();
    host.config(0, 0);
    let (channel, key) = (host.path("channel.json"), host.path("key"));
    let made = |n: &str, b: &str| {
        let tree = host.dir.join(format!("made-{n}-{b}"));
        script(&tree.join("bin/tool"), &format!("echo release {n} \"$@\""));
        fs::write(tree.join("b"), b).unwrap();
        host.mark(&tree);
        tree.to_str().unwrap().to_owned()
    };
    let ship = |n: &str, b: &str, holds: &[&str]| {
        let tree = made(n, b);
        let words = ["ship", &channel, &key, "tool", "v1", &tree, "says", "made"];
        host.ok(&[&words[..], holds].concat());
        host.pass();
    };
    ship("1", "1", &[]);
    host.ok(&["sign", &channel, &key, "tool"]);
    ship("2", "1", &[]);
    host.top(&["revise", "made", "tool", &made("2", "mine")], 0);
    host.pass();
    let now = host.dir.join("work/kit");
    let own = fs::read_link(&now).unwrap();
    ship("3", "mine", &[own.file_name().unwrap().to_str().unwrap()]);
    assert_eq!(host.start(), "release 3 x");
    for release in ["2", "3"] {
        host.ok(&["stop", &channel, &key, "tool", release, "it loses rows"]);
    }
    let said = host.pass();
    assert_eq!(host.start(), "release 1 x", "{said}");
    assert_eq!(fs::read_to_string(now.join("b")).unwrap(), "mine", "{said}");
}

/// The copies of the tree DIGEST in the store of the host.
fn copies(whole: &Whole, digest: &str) -> Vec<PathBuf> {
    let store = whole.host.dir.join("store/store/whole.camp");
    let places = [store.join("releases"), store.join("registry/camp")];
    let trees = places.map(|place| place.join(digest));
    let trees: Vec<_> = trees.into_iter().filter(|tree| tree.exists()).collect();
    assert!(!trees.is_empty(), "{digest}");
    trees
}

fn mode(trees: &[PathBuf], mode: u32) {
    for tree in trees {
        fs::set_permissions(tree, Permissions::from_mode(mode)).unwrap();
    }
}

/// The way back from release 3 passes over the trial of release 2, and release 3 took in what the campaign changed there. Rejects a way back that goes
/// on without the change where a later pass can read the tree, and one that leaves the campaign on the stopped release, or says nothing, where no
/// copy is as it was any more.
#[test]
fn a_way_back_waits_for_a_tree_that_does_not_read_and_goes_on_without_one_that_is_gone() {
    for gone in ["closed", "removed", "changed"] {
        let whole = on_trial(&[]);
        let mine = own(&whole, &[("b", "mine")]);
        ship(&whole, ["3", "mine", "1"], &[&mine]);
        whole.host.pass();
        stop(&whole, "2");
        stop(&whole, "3");
        let trees = copies(&whole, &mine);
        match gone {
            "closed" => mode(&trees, 0),
            "removed" => {
                mode(&trees, 0o700);
                for (n, tree) in trees.iter().enumerate() {
                    fs::rename(tree, whole.host.dir.join(format!("former-{n}"))).unwrap();
                }
            }
            _ => {
                for tree in &trees {
                    mode(&[tree.join("b")], 0o600);
                    fs::write(tree.join("b"), "another").unwrap();
                }
            }
        }
        let said = whole.host.pass();
        if gone == "closed" {
            assert_eq!(texts(&whole), ["3", "mine", "1"], "{said}");
            let named = trees
                .iter()
                .any(|tree| said.contains(tree.to_str().unwrap()));
            assert!(
                named && said.contains("tree of the trial of release 2"),
                "{said}"
            );
            mode(&trees, 0o500);
            let said = whole.host.pass();
            assert_eq!(texts(&whole), ["1", "mine", "1"], "{said}");
            assert!(!said.contains("tree of the trial of release 2"), "{said}");
            continue;
        }
        for said in [said, whole.host.pass()] {
            assert_eq!(texts(&whole), ["1", "1", "1"], "{gone}: {said}");
            let word = "No copy of a tree of the trial of release 2 is as it was";
            assert!(said.contains(word), "{said}");
        }
    }
}

/// The trial of release 2 began with a change of the campaign that it took out there. Rejects a way back that takes the text of the release for that
/// beginning where a later pass can read it, and so brings the change back.
#[test]
fn a_way_back_waits_for_the_tree_that_the_trial_began_with() {
    let whole = on_trial(&[("b", "mine")]);
    let began = whole.revision();
    own(&whole, &[("b", "1"), ("c", "mine")]);
    stop(&whole, "2");
    let trees = copies(&whole, &began);
    mode(&trees, 0);
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["2", "1", "mine"], "{said}");
    assert!(said.contains("tree of the trial of release 2"), "{said}");
    mode(&trees, 0o500);
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["1", "1", "mine"], "{said}");
}

/// Rejects a way back that waits for the tree of a trial in which the campaign changed nothing.
#[test]
fn a_tree_that_does_not_read_holds_no_way_back_of_a_campaign_without_a_change() {
    let whole = on_trial(&[]);
    let second = whole.revision();
    ship(&whole, ["3", "1", "1"], &[]);
    whole.host.pass();
    stop(&whole, "2");
    stop(&whole, "3");
    mode(&copies(&whole, &second), 0);
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["1", "1", "1"], "{said}");
}

/// Ten minutes go by: the next pass reads the campaign's files, and a refused way back has the number of an earlier ten minutes behind its key.
fn ten_minutes_on(whole: &Whole) {
    change(&whole.host.dir.join("store/state.json"), |state| {
        state["read_at"] = json!("");
        let key = state.pointer_mut("/judged/whole~1camp/0");
        let (by, span) = match key.as_ref().and_then(|key| key.as_str()?.rsplit_once(' ')) {
            Some((by, span)) => (by.to_owned(), span.parse::<u64>()),
            None => return,
        };
        if let (Some(key), Ok(span)) = (key, span) {
            *key = json!(format!("{by} {}", span - 1));
        }
    });
}

/// Release 2 has another text in `a` than release 1, and the campaign changed it there. Release 3 takes that in, or is joined with it.
fn held_by_a(taken: bool) -> Whole {
    let whole = on_trial(&[]);
    let mine = own(&whole, &[("a", "mine")]);
    match taken {
        true => ship(&whole, ["mine", "1", "3"], &[&mine]),
        false => ship(&whole, ["2", "1", "3"], &[]),
    }
    whole.host.pass();
    assert_eq!(texts(&whole), ["mine", "1", "3"]);
    whole
}

/// The campaign sets `a` by hand to the text of release 1 ahead of the stops, and makes no revision of that. Rejects a campaign that stays on the
/// stopped release for a file which reads as the way back would lay it.
#[test]
fn a_file_set_by_hand_to_the_text_of_the_earlier_release_holds_no_way_back() {
    for taken in [true, false] {
        let whole = held_by_a(taken);
        edit(&whole, &[("a", "1")]);
        stop(&whole, "2");
        stop(&whole, "3");
        let said = whole.host.pass();
        assert_eq!(texts(&whole), ["1", "1", "1"], "{taken}: {said}");
        assert!(said.contains("camp holds release 1"), "{said}");
        assert!(!said.contains("changed by the campaign"), "{said}");
    }
}

/// The campaign changed `b` on release 2, in the text that release 1 has too, and takes the change out by hand on release 3, which had taken it in with a
/// better text or is joined with it. Rejects a way back that brings the change back into the file, or waits for it, and a lay that takes an edit
/// away which the campaign makes until then.
#[test]
fn a_change_taken_out_by_hand_stays_out_with_no_revision() {
    for third in ["better", "1"] {
        for later in [false, true] {
            let whole = on_trial(&[]);
            let mine = own(&whole, &[("b", "mine")]);
            let holds = [&*mine];
            ship(
                &whole,
                ["3", third, "1"],
                if third == "1" { &[] } else { &holds },
            );
            whole.host.pass();
            let text = whole.read("b");
            assert_eq!(text, if third == "1" { "mine" } else { third });
            edit(&whole, &[("b", "1")]);
            if later {
                let ready = "! grep -q 1 \"$TREE/a\" || { echo a landing; exit 1; }";
                whole.test("ready", ready);
            }
            stop(&whole, "2");
            stop(&whole, "3");
            let mut said = whole.host.pass();
            if later {
                assert!(said.contains("a landing"), "{said}");
                edit(&whole, &[("b", &text)]);
                whole.test("ready", "true");
                said = whole.host.pass();
                assert!(said.contains("both changed b"), "{said}");
            }
            let left = if later {
                ["3", &text, "1"]
            } else {
                ["1", "1", "1"]
            };
            assert_eq!(texts(&whole), left, "{third}: {said}");
            assert!(later || !said.contains("changed by the campaign"), "{said}");
        }
    }
}

/// The same while the way back waits for that file. Rejects a refusal that outlives its cause, since the last judgement stands.
#[test]
fn a_file_set_by_hand_ends_the_wait_of_a_way_back() {
    for taken in [true, false] {
        let whole = held_by_a(taken);
        stop(&whole, "2");
        stop(&whole, "3");
        let said = whole.host.pass();
        assert!(said.contains("both changed a"), "{said}");
        edit(&whole, &[("a", "1")]);
        ten_minutes_on(&whole);
        whole.host.pass();
        let said = whole.host.pass();
        assert_eq!(texts(&whole), ["1", "1", "1"], "{taken}: {said}");
        assert!(!said.contains("changed by the campaign"), "{said}");
    }
}

/// The campaign's `ready` holds the lay of the way back, and the campaign edits the file once more in that time. Rejects a lay that takes this edit away.
#[test]
fn an_edit_behind_the_one_that_let_a_way_back_go_stays() {
    for (text, taken) in [
        ("third", false),
        ("mine", false),
        ("third", true),
        ("mine", true),
    ] {
        let whole = held_by_a(taken);
        edit(&whole, &[("a", "1")]);
        whole.test(
            "ready",
            "! grep -q 1 \"$TREE/a\" || { echo a landing; exit 1; }",
        );
        stop(&whole, "2");
        stop(&whole, "3");
        let said = whole.host.pass();
        assert!(said.contains("a landing"), "{said}");
        assert_eq!(texts(&whole), ["1", "1", "3"], "{said}");
        edit(&whole, &[("a", text)]);
        whole.test("ready", "true");
        for _ in 0..2 {
            let said = whole.host.pass();
            assert_eq!(texts(&whole), [text, "1", "3"], "{taken}: {said}");
            assert!(said.contains("both changed a"), "{said}");
        }
    }
}

/// Rejects a way back that lays the text of release 1 over what the campaign set by hand, and one that no longer names the file. The campaign has a
/// third text, the text of release 1 in a program, or that text in a file which is closed to the store.
#[test]
fn a_file_set_by_hand_to_anything_else_holds_the_way_back_with_its_name() {
    for (text, mode) in [("third", 0o644), ("1", 0o755), ("1", 0o600)] {
        for (taken, waits) in [(true, false), (false, false), (true, true), (false, true)] {
            let whole = held_by_a(taken);
            let set = || {
                edit(&whole, &[("a", text)]);
                whole.close("a", mode);
            };
            if !waits {
                set();
            }
            stop(&whole, "2");
            stop(&whole, "3");
            whole.host.pass();
            set();
            ten_minutes_on(&whole);
            for _ in 0..3 {
                let said = whole.host.pass();
                assert_eq!(
                    texts(&whole),
                    [text, "1", "3"],
                    "{mode:o}, {taken}, {waits}: {said}"
                );
                assert!(said.contains("both changed a"), "{said}");
                assert!(said.contains("Release 1 waits"), "{said}");
            }
        }
    }
}

/// The campaign sets `a` by hand to the text of a later release that does not name its revision. Rejects a later release that is laid where the
/// campaign's revision has another text, since the campaign has not said which of the two it means.
#[test]
fn a_file_set_by_hand_to_the_text_of_a_later_release_waits_for_a_revision() {
    let whole = on_trial(&[]);
    own(&whole, &[("a", "mine")]);
    edit(&whole, &[("a", "3")]);
    ten_minutes_on(&whole);
    whole.host.pass();
    ship(&whole, ["3", "1", "3"], &[]);
    let said = whole.host.pass();
    assert!(said.contains("Release 3 waits"), "{said}");
    assert!(said.contains("both changed a"), "{said}");
    assert_eq!(texts(&whole), ["3", "1", "1"], "{said}");
}

/// Release 2 brings a file that release 1 lacks, and the campaign changes it and then removes it by hand. Or it puts a link there. Rejects a campaign
/// that stays on the stopped release for a file that is gone, and a way back that goes past the link.
#[test]
fn a_file_that_the_campaign_removed_by_hand_holds_no_way_back() {
    for link in [false, true] {
        let whole = on_trial(&[]);
        let ship = |a: &str, d: &str, holds: &[&str]| {
            let files = [LEAD, ("ops/tick", TICK), ("a", a), ("b", "1"), ("c", "1")];
            whole.ship_on(&[&files[..], &[("d", d)]].concat(), holds);
            whole.host.pass();
        };
        ship("3", "2", &[]);
        let mine = own(&whole, &[("d", "mine")]);
        ship("4", "mine", &[&mine]);
        assert_eq!(whole.read("d"), "mine");
        fs::remove_file(whole.at("d")).unwrap();
        if link {
            std::os::unix::fs::symlink("b", whole.at("d")).unwrap();
        }
        for release in ["2", "3", "4"] {
            stop(&whole, release);
        }
        let said = whole.host.pass();
        assert_eq!(said.contains("both changed d"), link, "{said}");
        assert_eq!(said.contains("Release 1 waits"), link, "{said}");
        assert_eq!(whole.read("a"), if link { "4" } else { "1" }, "{said}");
        assert_eq!(whole.at("d").is_symlink(), link, "{said}");
    }
}

/// Takes each copy of the tree DIGEST out of the store.
fn take_out(whole: &Whole, digest: &str) {
    let trees = copies(whole, digest);
    mode(&trees, 0o700);
    for (n, tree) in trees.iter().enumerate() {
        let to = whole.host.dir.join(format!("former-{}-{n}", &digest[..12]));
        fs::rename(tree, to).unwrap();
    }
}

/// The way back from release 3 waits for what the campaign changed on release 2, and every copy of the tree that the trial of release 2 began with is
/// removed then. Rejects a refusal that stands for good, since nothing of the campaign's has changed.
#[test]
fn a_tree_that_is_removed_ends_a_refusal_that_stands() {
    let whole = on_trial(&[]);
    let began = whole.revision();
    let mine = own(&whole, &[("a", "mine")]);
    ship(&whole, ["mine", "1", "3"], &[&mine]);
    whole.host.pass();
    stop(&whole, "2");
    stop(&whole, "3");
    for _ in 0..2 {
        let said = whole.host.pass();
        assert!(said.contains("both changed a"), "{said}");
    }
    take_out(&whole, &began);
    ten_minutes_on(&whole);
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["1", "1", "1"], "{said}");
    assert!(
        said.contains("No copy of a tree of the trial of release 2"),
        "{said}"
    );
}

/// The same for the tree that the trial of release 3 began with. No tree of release 2 is there, so this one names a conflict that is none.
#[test]
fn a_removed_tree_of_the_trial_in_use_ends_a_refusal_that_stands() {
    let whole = on_trial(&[]);
    let second = whole.revision();
    own(&whole, &[("b", "mine")]);
    ship(&whole, ["3", "1", "1"], &[]);
    whole.host.pass();
    let third = whole.revision();
    own(&whole, &[("b", "again")]);
    stop(&whole, "2");
    stop(&whole, "3");
    take_out(&whole, &second);
    for _ in 0..2 {
        let said = whole.host.pass();
        assert!(said.contains("both changed b"), "{said}");
    }
    take_out(&whole, &third);
    ten_minutes_on(&whole);
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["1", "again", "1"], "{said}");
}

/// Releases 1 and 3 have one tree. The way back to release 3 waits for a file that the campaign changed on releases 3 and 4, and release 3 is stopped
/// then. Rejects a way back to release 1 that repeats the refusal of the other one.
#[test]
fn a_refusal_counts_for_its_own_way_back_alone() {
    let whole = Whole::new();
    whole.host.config(0, 0);
    let files = [LEAD, ("ops/tick", TICK), ("a", "1"), ("b", "1"), ("c", "1")];
    let tree = whole.made(&files);
    whole.ship_tree(&tree, &[]);
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    ship(&whole, ["2", "1", "1"], &[]);
    whole.host.pass();
    whole.ship_tree(&tree, &[]);
    whole.host.pass();
    let mine = own(&whole, &[("b", "mine")]);
    ship(&whole, ["4", "better", "1"], &[&mine]);
    whole.host.pass();
    own(&whole, &[("b", "last")]);
    assert_eq!(texts(&whole), ["4", "last", "1"]);
    stop(&whole, "2");
    stop(&whole, "4");
    let said = whole.host.pass();
    assert!(said.contains("Release 3 waits"), "{said}");
    stop(&whole, "3");
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["1", "last", "1"], "{said}");
}

/// Release 2 ran with no change of the campaign, which changed `c` on release 3 alone. Rejects a way back that waits for a tree of release 2, whose two
/// digests are one.
#[test]
fn a_tree_of_a_trial_without_a_change_holds_no_way_back() {
    let whole = on_trial(&[]);
    let second = whole.revision();
    ship(&whole, ["3", "1", "1"], &[]);
    whole.host.pass();
    own(&whole, &[("c", "mine")]);
    stop(&whole, "2");
    stop(&whole, "3");
    mode(&copies(&whole, &second), 0);
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["1", "1", "mine"], "{said}");
}

/// Release 3 took a change of release 2 in and ran with no change, and release 4 wrote over that text. The tree of release 3 does not read. Rejects a
/// way back that waits for it where the channel has the very tree. Where release 3 was joined with another change the channel lacks it, and nobody knows
/// that the text was written over. Rejects a refusal there that says nothing of the file, and one that stands once the tree reads.
#[test]
fn a_trial_without_a_change_still_tells_what_its_release_had() {
    for joined in [false, true] {
        let whole = on_trial(&[]);
        let b = if joined { "mine" } else { "1" };
        let mine = own(&whole, &[("a", "mine"), ("b", b)]);
        let holds = [&*mine];
        ship(
            &whole,
            ["mine", "1", "3"],
            if joined { &[] } else { &holds },
        );
        whole.host.pass();
        let third = whole.revision();
        ship(&whole, ["4", "1", "1"], &[]);
        whole.host.pass();
        assert_eq!(texts(&whole), ["4", b, "1"]);
        for release in ["2", "3", "4"] {
            stop(&whole, release);
        }
        let trees = copies(&whole, &third);
        mode(&trees, 0);
        let said = whole.host.pass();
        if joined {
            assert_eq!(texts(&whole), ["4", b, "1"], "{said}");
            assert!(said.contains("both changed a"), "{said}");
            mode(&trees, 0o500);
            ten_minutes_on(&whole);
            whole.host.pass();
        }
        assert_eq!(texts(&whole), ["1", b, "1"], "{said}");
    }
}

/// The host came back to release 2, which reads as shipped since the campaign took a change of release 1 out there. Release 4 then waits for the
/// campaign, and both are stopped. Rejects a way back that brings the change back, since the stopped release is not the one that runs.
#[test]
fn a_change_that_was_taken_out_stays_out_where_a_later_release_waited() {
    let whole = on_trial(&[("b", "mine")]);
    own(&whole, &[("b", "1")]);
    ship(&whole, ["3", "1", "1"], &[]);
    whole.host.pass();
    stop(&whole, "3");
    whole.host.pass();
    assert_eq!(texts(&whole), ["2", "1", "1"]);
    whole.test(
        "ready",
        "! grep -q 4 \"$TREE/a\" || { echo a landing; exit 1; }",
    );
    ship(&whole, ["4", "1", "1"], &[]);
    let said = whole.host.pass();
    assert!(said.contains("a landing"), "{said}");
    stop(&whole, &newest(&whole));
    stop(&whole, "2");
    whole.host.pass();
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["1", "1", "1"], "{said}");
}

/// Release 3 took the change of release 2 in, and no copy of its tree is as it was, or none reads. Rejects a way back that waits for it for good where
/// the channel has the very tree.
#[test]
fn a_damaged_tree_of_the_release_in_use_holds_no_way_back() {
    for closed in [false, true] {
        let whole = on_trial(&[]);
        let mine = own(&whole, &[("b", "mine")]);
        ship(&whole, ["3", "mine", "1"], &[&mine]);
        whole.host.pass();
        stop(&whole, "2");
        stop(&whole, "3");
        let trees = copies(&whole, &whole.revision());
        if closed {
            mode(&trees, 0);
        } else {
            for tree in &trees {
                mode(&[tree.join("c")], 0o600);
                fs::write(tree.join("c"), "another").unwrap();
            }
        }
        let said = whole.host.pass();
        assert_eq!(texts(&whole), ["1", "mine", "1"], "{closed}: {said}");
    }
}

/// One tree of the trial of release 2 is gone and the other one does not read. Rejects a way back that waits for the second, which tells nothing without
/// the first.
#[test]
fn a_trial_with_one_tree_gone_waits_for_none() {
    for first in [false, true] {
        let whole = on_trial(&[]);
        let began = whole.revision();
        let mine = own(&whole, &[("b", "mine")]);
        ship(&whole, ["3", "mine", "1"], &[&mine]);
        whole.host.pass();
        stop(&whole, "2");
        stop(&whole, "3");
        let (gone, closed) = if first {
            (&began, &mine)
        } else {
            (&mine, &began)
        };
        take_out(&whole, gone);
        mode(&copies(&whole, closed), 0);
        let said = whole.host.pass();
        assert_eq!(texts(&whole), ["1", "1", "1"], "{first}: {said}");
        assert!(
            said.contains("No copy of a tree of the trial of release 2"),
            "{said}"
        );
    }
}

/// Release 2 ran with no change of the campaign, and its tree does not read. Rejects a refusal for a file of release 3 that each pass judges anew, since no
/// trial ahead of release 2 needs that tree.
#[test]
fn a_refusal_stands_where_a_tree_that_tells_nothing_does_not_read() {
    let whole = on_trial(&[]);
    let second = whole.revision();
    ship(&whole, ["2", "1", "3"], &[]);
    whole.host.pass();
    own(&whole, &[("a", "mine")]);
    stop(&whole, "2");
    stop(&whole, "3");
    mode(&copies(&whole, &second), 0);
    let said = whole.host.pass();
    assert!(said.contains("both changed a"), "{said}");
    let state = json_at(&whole.host.dir.join("store/state.json"));
    assert!(state["judged"]["whole/camp"].is_array(), "{state}");
}

/// The same as for a removed tree where the tree that the trial of release 3 began with has other bytes in each copy. Rejects a refusal that stands for
/// good, since the directory of the tree is there.
#[test]
fn a_changed_tree_of_the_trial_in_use_ends_a_refusal_that_stands() {
    let whole = on_trial(&[]);
    let second = whole.revision();
    own(&whole, &[("b", "mine")]);
    ship(&whole, ["3", "1", "1"], &[]);
    whole.host.pass();
    let third = whole.revision();
    own(&whole, &[("b", "again")]);
    stop(&whole, "2");
    stop(&whole, "3");
    take_out(&whole, &second);
    let said = whole.host.pass();
    assert!(said.contains("both changed b"), "{said}");
    for tree in copies(&whole, &third) {
        mode(&[tree.join("c")], 0o600);
        fs::write(tree.join("c"), "another").unwrap();
    }
    ten_minutes_on(&whole);
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["1", "again", "1"], "{said}");
}

/// Nothing changes while a way back waits for a file. Rejects a judgement in each pass, one that is never made again, one that gives the refusal other words, and one
/// that leaves a second line of it in the status or in the report.
#[test]
fn a_refused_way_back_is_judged_each_ten_minutes_and_keeps_its_words() {
    let whole = held_by_a(true);
    whole.renew(&[("diff", whole.host.path("notes").into())]);
    stop(&whole, "2");
    stop(&whole, "3");
    let lines = |said: &str| -> Vec<String> {
        let report = json_at(&whole.host.dir.join("channel/hosts/made-host.json"));
        let report = serde_json::to_string_pretty(&report).unwrap();
        let all = said.lines().chain(report.lines());
        all.filter(|line| line.contains("Release 1 waits"))
            .map(|line| line.trim().to_owned())
            .collect()
    };
    let span = || {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs()
            / 600
    };
    let from = span();
    let first = lines(&whole.host.pass());
    assert!(!first.is_empty() && first.iter().all(|line| line.contains("both changed a")));
    let patch = || fs::read_dir(whole.host.dir.join("notes")).unwrap().next();
    let patch = patch().unwrap().unwrap().path();
    fs::write(&patch, "of these ten minutes").unwrap();
    std::thread::sleep(Duration::from_millis(1100));
    let said = whole.host.pass();
    assert_eq!(lines(&said), first, "{said}");
    // The clock can go on to the next ten minutes in between.
    if from == span() {
        let text = fs::read_to_string(&patch).unwrap();
        assert_eq!(text, "of these ten minutes");
    }
    for _ in 0..2 {
        fs::write(&patch, "of the last ten minutes").unwrap();
        ten_minutes_on(&whole);
        let said = whole.host.pass();
        assert_eq!(lines(&said), first, "{said}");
        assert_eq!(texts(&whole), ["mine", "1", "3"], "{said}");
        let text = fs::read_to_string(&patch).unwrap();
        assert!(text.contains("+++"), "{text}");
    }
}

/// Rejects a later release that is judged anew for the time alone. It waits for a next release or for the campaign, and both change the key.
#[test]
fn a_refused_later_release_is_judged_once() {
    let whole = on_trial(&[]);
    whole.renew(&[("diff", whole.host.path("notes").into())]);
    own(&whole, &[("a", "mine")]);
    ship(&whole, ["3", "1", "1"], &[]);
    let said = whole.host.pass();
    assert!(said.contains("Release 3 waits"), "{said}");
    let patch = || fs::read_dir(whole.host.dir.join("notes")).unwrap().next();
    let patch = patch().unwrap().unwrap().path();
    fs::write(&patch, "of the one judgement").unwrap();
    ten_minutes_on(&whole);
    let said = whole.host.pass();
    assert!(said.contains("Release 3 waits"), "{said}");
    assert_eq!(fs::read_to_string(&patch).unwrap(), "of the one judgement");
}
