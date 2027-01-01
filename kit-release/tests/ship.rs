//! These tests run the shipment of `kit-release` in the made world of `world/mod.rs`, with a step for each command of the publisher.

use serde_json::{json, Value};
use std::process::Command;

mod world;
use world::{World, ALL, NONE};

/// A publisher's file with a shipment. Each of its commands is a step of its own name.
fn ships() -> World {
    let world = World::new();
    let mut config: Value = serde_json::from_str(&world.read("config.json")).unwrap();
    for name in ["ready", "ship", "look", "back"] {
        let command = json!([world.at("bin/step"), name]);
        config["shipment"][name] = json!({"minutes": 1, "command": command});
    }
    world.write("config.json", &config.to_string());
    world
}

const OUT: [&str; 2] = ["ready", "ship"];

#[test]
fn a_release_that_passed_is_shipped_and_watched_until_it_stands() {
    let world = ships();
    let first = world.state()["live"]["commit"].clone();
    let commit = world.change("two");
    world.write("ship", "echo \"$KIT_RELEASE_LIVE_VERSION $(cat \"$KIT_RELEASE_LIVE/kit-store-arm\") $(cat \"$KIT_RELEASE_TREE/bin/kit-store-arm\")\" > \"$AT/shipped\"");
    world.well(&["pass"]);
    assert_eq!(world.ran(), [&ALL[..], &OUT].concat());
    assert_eq!(world.read("shipped"), format!("0.3.1 live {commit} \n"));
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["look"]);
    assert_eq!(world.state()["live"]["version"], "0.3.1");

    // A merge that comes meanwhile waits for the end of the shipment.
    world.change("three");
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["look"]);
    world.write("look", "exit 10");
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["look"]);
    let state = world.state();
    assert_eq!(state["live"], json!({"version": "0.3.2", "commit": commit}));
    assert_eq!(
        state["before"],
        json!({"version": "0.3.1", "commit": first})
    );
    assert!(!world.read("gh/calls").contains("issue"));
    world.well(&["pass"]);
    assert_eq!(world.ran(), [&ALL[..], &OUT].concat());
    assert_eq!(
        world.read("shipped"),
        format!("0.3.2 {commit}  {} \n", world.git(&["rev-parse", "HEAD"]))
    );
    world.well(&["pass"]);
    assert_eq!(world.state()["live"]["version"], "0.3.3");
    let first = world.stored(1, first.as_str().unwrap(), "");
    assert!(!world.at(&first).exists());
}

#[test]
fn a_bad_look_takes_the_release_back_and_nothing_begins_until_the_issue_is_closed() {
    for (status, why) in [
        (20, "a host reported a failure"),
        (21, "has another program than the one that was laid"),
        (22, "The publisher's own timer failed"),
        (23, "did not take it in its time"),
    ] {
        let world = ships();
        world.change("two");
        world.well(&["pass"]);
        world.ran();
        world.write("look", &format!("echo at host d0; exit {status}"));
        world.well(&["pass"]);
        assert_eq!(world.ran(), ["look", "back"]);
        let issue = world.read("gh/open/7");
        assert!(
            issue.contains(why) && issue.contains("It is taken back"),
            "{issue}"
        );
        assert!(!issue.contains("at host"), "{issue}");
        let state = world.state();
        assert_eq!(state["live"]["version"], "0.3.1");
        assert!(state["now"].is_null());
        world.remove("look");
        world.change("three");
        world.well(&["pass"]);
        assert_eq!(world.ran(), NONE);
        world.remove("gh/open/7");
        world.well(&["pass"]);
        assert_eq!(world.ran(), [&ALL[..], &OUT].concat());
    }
}

#[test]
fn a_release_that_was_taken_back_is_not_tried_again_ahead_of_its_cure() {
    let world = ships();
    let between = world.change("two");
    world.change("three");
    world.well(&["pass"]);
    world.write("look", "exit 20");
    world.well(&["pass"]);
    world.remove("look");
    world.ran();
    // The cure lands, which closes the issue, and its checks run.
    let cure = world.commit("kit-store/src/main.rs", "four");
    world.checks(&cure, &[("checks", "")]);
    world.remove("gh/open/7");
    for _ in 0..2 {
        world.well(&["pass"]);
        assert_eq!(world.ran(), NONE);
    }
    // An earlier commit has the fault too, or a part of it.
    let bad = world.state()["rejected"][0].as_str().unwrap().to_owned();
    world.checks(&bad, &[("amd64", "success"), ("checks", "failure")]);
    world.green(&between);
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    world.green(&cure);
    world.well(&["pass"]);
    assert_eq!(world.ran(), [&ALL[..], &OUT].concat());
    assert_eq!(world.state()["now"]["commit"], cure);
}

/// The issue was closed by hand, and the later commit came while the rejected one waited for its second shipment.
#[test]
fn a_second_try_of_a_rejected_commit_ends_as_a_later_commit_lands() {
    for file in ["kit-store/src/main.rs", "README.md"] {
        let world = ships();
        world.change("two");
        world.well(&["pass"]);
        world.write("look", "exit 20");
        world.well(&["pass"]);
        world.remove("look");
        world.remove("gh/open/7");
        world.write("ready", "exit 1");
        world.well(&["pass"]);
        assert_eq!(world.state()["now"]["stage"], "ready");
        let later = world.commit(file, "four");
        world.checks(&later, &[("checks", "")]);
        world.remove("ready");
        world.ran();
        for _ in 0..2 {
            world.well(&["pass"]);
            assert_eq!(world.ran(), NONE);
        }
        world.green(&later);
        world.well(&["pass"]);
        assert_eq!(world.ran(), [&ALL[..], &OUT].concat());
        assert_eq!(world.state()["now"]["commit"], later);
    }
}

#[test]
fn a_second_way_back_keeps_the_first_rejected_commit_away_too() {
    let world = stands();
    world.change("three");
    world.well(&["pass"]);
    world.write("look", "exit 20");
    world.well(&["pass"]);
    world.remove("look");
    world.well(&["back", "it does harm"]);
    world.well(&["pass"]);
    assert_eq!(world.state()["live"]["version"], "0.3.1");
    world.ran();
    let cure = world.commit("kit-store/src/main.rs", "four");
    world.checks(&cure, &[("checks", "")]);
    world.remove("gh/open/7");
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    world.green(&cure);
    world.well(&["pass"]);
    assert_eq!(world.state()["now"]["commit"], cure);
}

/// `main` was set back to a commit ahead of the rejected one and went on from there.
#[test]
fn a_rejected_commit_that_left_main_keeps_the_ones_ahead_of_it_away() {
    let world = ships();
    world.change("two");
    world.change("three");
    world.well(&["pass"]);
    world.write("look", "exit 20");
    world.well(&["pass"]);
    world.remove("look");
    world.ran();
    world.git(&["reset", "-q", "--hard", "HEAD~1"]);
    let cure = world.commit("kit-store/src/main.rs", "four");
    world.checks(&cure, &[("checks", "")]);
    world.remove("gh/open/7");
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    world.green(&cure);
    world.well(&["pass"]);
    assert_eq!(world.state()["now"]["commit"], cure);
}

#[test]
fn a_release_that_was_taken_back_is_tried_again_where_nothing_came_behind_it() {
    let world = ships();
    world.change("two");
    world.well(&["pass"]);
    world.write("look", "exit 20");
    world.well(&["pass"]);
    world.remove("look");
    world.ran();
    world.remove("gh/open/7");
    world.well(&["pass"]);
    assert_eq!(world.ran(), [&ALL[..], &OUT].concat());
}

#[test]
fn a_look_that_says_nothing_takes_nothing_back() {
    let world = ships();
    world.change("two");
    world.well(&["pass"]);
    world.ran();
    for status in ["1", "2", "75", "127", "0; kill -9 $$"] {
        let text = match status.split_once("; ") {
            Some((_, kill)) => kill.to_owned(),
            None => format!("exit {status}"),
        };
        world.write("look", &text);
        world.well(&["pass"]);
        assert_eq!(world.ran(), ["look"], "{status}");
    }
    assert!(!world.at("gh/open/7").exists());
    let mut state = world.state();
    state["now"]["waits"]["look"]["since"] = 1.into();
    world.write("state/state.json", &state.to_string());
    for _ in 0..2 {
        world.well(&["pass"]);
    }
    let issue = world.read("gh/open/7");
    assert_eq!(
        issue.matches("nothing says how it does").count(),
        1,
        "{issue}"
    );
    world.remove("look");
    world.well(&["pass"]);
    assert!(world.state()["now"]["waits"]["look"].is_null());
    world.write("look", "exit 10");
    world.well(&["pass"]);
    assert_eq!(world.state()["live"]["version"], "0.3.2");
    assert!(world.at("gh/closed-7").exists());
}

#[test]
fn a_release_that_is_not_at_every_host_behind_a_day_is_told_once() {
    let world = ships();
    world.change("two");
    world.well(&["pass"]);
    let mut state = world.state();
    state["now"]["waits"]["stages"]["since"] = 1.into();
    world.write("state/state.json", &state.to_string());
    for _ in 0..2 {
        world.well(&["pass"]);
    }
    let issue = world.read("gh/open/7");
    assert_eq!(
        issue.matches("not at every host a day").count(),
        1,
        "{issue}"
    );
}

#[test]
fn a_shipment_that_fails_goes_back() {
    let world = ships();
    world.change("two");
    world.write("ship", "exit 1");
    world.write("back", "exit 1");
    world.well(&["pass"]);
    assert_eq!(world.ran(), [&ALL[..], &OUT, &["back"]].concat());
    let issue = world.read("gh/open/7");
    assert!(
        issue.contains(
            "The call that ships it ended with status 1. **The way back ended with status 1.**"
        ),
        "{issue}"
    );

    // A way back that fails is made again by each pass, whether or not the program is off.
    world.well(&["off", "4", "a reason"]);
    world.remove("gh/open/7");
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["back"]);
    // Somebody closed the issue, so the next failure is told in another one.
    assert!(world
        .read("gh/open/7")
        .contains("The way back ended with status 1"));
    world.remove("back");
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["back"]);
    assert!(world.read("gh/open/7").contains("It is taken back"));
    world.well(&["on"]);
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
}

#[test]
fn a_publisher_that_is_not_free_ships_later() {
    let world = ships();
    world.change("two");
    world.write("ready", "exit 1");
    world.well(&["pass"]);
    assert_eq!(world.ran(), [&ALL[..], &["ready"]].concat());
    world.write("ready", "exit 0");
    world.write("ship", "exit 75");
    world.well(&["pass"]);
    assert_eq!(world.ran(), OUT);
    world.remove("ship");
    world.well(&["pass"]);
    assert_eq!(world.ran(), OUT);
    assert!(!world.at("gh/open/7").exists());
}

#[test]
fn a_tried_release_gives_way_to_a_newer_green_one_twice_at_the_most() {
    let world = ships();
    world.write("ready", "exit 1");
    let mut newest = world.change("two");
    world.well(&["pass"]);
    let at_hand = || world.state()["now"]["commit"].clone();
    for text in ["three", "four"] {
        newest = world.change(text);
        world.well(&["pass"]);
        assert!(at_hand().is_null());
        world.well(&["pass"]);
        assert_eq!(at_hand(), newest);
    }
    // `four` is the third in a row, so it ships ahead of `five`.
    world.change("five");
    world.write("ready", "exit 0");
    for _ in 0..2 {
        world.well(&["pass"]);
        assert_eq!(at_hand(), newest);
    }
    assert_eq!(world.state()["now"]["stage"], "watch");
    assert_eq!(world.state()["gave_way"], 0);
}

#[test]
fn a_commit_that_is_red_by_its_shipment_stays_here() {
    let world = ships();
    let commit = world.change("two");
    world.write("ready", "exit 1");
    world.well(&["pass"]);
    world.ran();
    world.remove("ready");
    world.checks(&commit, &[("amd64", "failure"), ("checks", "success")]);
    world.green(&world.commit("README.md", "a text"));
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    assert!(world
        .read("gh/open/7")
        .contains("not green on `main` any more"));
}

#[test]
fn a_program_that_a_trial_changed_is_not_shipped() {
    let world = ships();
    world.change("two");
    world.write(
        "tests",
        "echo more >> \"$KIT_RELEASE_TREE/bin/kit-store-arm\"",
    );
    world.well(&["pass"]);
    assert_eq!(world.ran(), ALL);
    assert!(world
        .read("gh/open/7")
        .contains("A trial changed the program"));
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
}

#[test]
fn a_call_that_was_cut_is_made_again_and_goes_back_behind_the_third() {
    let world = ships();
    world.change("two");
    world.write("ship", "touch \"$AT/began\"; exec sleep 60");
    for call in 1..=3 {
        cut(&world);
        assert_eq!(world.ran().last().unwrap(), "ship", "call {call}");
    }
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["back"]);
    assert!(world.read("gh/open/7").contains("cut off again and again"));
}

#[test]
fn off_keeps_a_tried_release_here_and_watches_one_that_is_out() {
    let world = ships();
    world.change("two");
    world.write("ready", "exit 1");
    world.well(&["pass"]);
    world.well(&["off", "4", "a reason"]);
    world.remove("ready");
    world.ran();
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    // The release that passed needs no second trial.
    world.well(&["on"]);
    world.well(&["pass"]);
    assert_eq!(world.ran(), OUT);
    world.well(&["off", "4", "a reason"]);
    world.write("look", "exit 20");
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["look", "back"]);
}

#[test]
fn the_keeper_takes_a_release_back_on_its_way_and_behind_its_end() {
    let world = ships();
    world.change("two");
    world.well(&["back", "nothing is out"]);
    world.well(&["pass"]);
    world.well(&["back", "it does harm"]);
    world.ran();
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["back"]);
    let issue = world.read("gh/open/7");
    assert!(
        issue.contains("Its keeper asked for the way back") && !issue.contains("harm"),
        "{issue}"
    );
    assert!(!world.at("state/back").exists());

    world.remove("gh/open/7");
    world.write("look", "exit 10");
    for _ in 0..2 {
        world.well(&["pass"]);
    }
    assert_eq!(world.state()["live"]["version"], "0.3.2");
    world.write("back", "echo \"$KIT_RELEASE_VERSION to $KIT_RELEASE_LIVE_VERSION $(cat \"$KIT_RELEASE_LIVE/kit-store-arm\")\" > \"$AT/went\"");
    world.well(&["back", "it does harm"]);
    world.well(&["pass"]);
    assert_eq!(world.read("went"), "0.3.2 to 0.3.1 live\n");
    assert_eq!(world.state()["live"]["version"], "0.3.1");
    world.ran();
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
}

#[test]
fn off_in_the_moment_of_the_last_question_keeps_the_release_here() {
    let world = ships();
    world.change("two");
    world.write("ready", "echo '9999999999 a reason' > \"$AT/state/off\"");
    world.well(&["pass"]);
    assert_eq!(world.ran(), [&ALL[..], &["ready"]].concat());
    assert!(world.state()["now"].is_null());
}

#[test]
fn the_kit_of_the_live_release_outlives_many_failed_ones() {
    let world = ships();
    world.write("look", "exit 10");
    let live = world.change("two");
    for _ in 0..2 {
        world.well(&["pass"]);
    }
    assert_eq!(world.state()["live"]["version"], "0.3.2");
    world.write("arm-1", "exit 1");
    for n in 0..10 {
        world.change(&format!("change {n}"));
        world.well(&["pass"]);
    }
    assert!(world
        .at(&world.run_file(2, &live, "tree/bin/kit-store-arm"))
        .exists());
    assert!(world.at("state/runs").read_dir().unwrap().count() < 12);
}

/// The issue about an earlier commit was closed while nobody could be told of the release that went back.
#[test]
fn a_release_taken_back_in_silence_still_holds_the_next_one() {
    let world = ships();
    world.change("two");
    world.write("arm-1", "exit 1");
    world.well(&["pass"]);
    world.remove("arm-1");
    world.change("three");
    world.write("look", "touch \"$GH/down\"; exit 20");
    world.well(&["pass"]);
    assert!(!world.run(&["pass"]).status.success());
    assert_eq!(world.state()["held"], true);
    world.remove("gh/down");
    world.remove("gh/open/7");
    world.change("four");
    world.ran();
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    assert!(world.read("gh/open/7").contains("It is taken back"));
}

/// Runs a pass and kills it once a step made the file `began`.
fn cut(world: &World) {
    let mut pass = world.command(&["pass"]).spawn().unwrap();
    world.wait_for("began");
    pass.kill().unwrap();
    pass.wait().unwrap();
    world.remove("began");
}

/// Two releases went out and stand, so 0.3.2 is live and 0.3.1 is the one ahead of it.
fn stands() -> World {
    let world = ships();
    world.write("look", "exit 10");
    world.change("two");
    for _ in 0..2 {
        world.well(&["pass"]);
    }
    assert_eq!(world.state()["live"]["version"], "0.3.2");
    world.remove("look");
    world.ran();
    world
}

#[test]
fn a_second_call_ships_the_programs_that_were_tried() {
    let world = ships();
    let commit = world.change("two");
    world.write("ship", "touch \"$AT/began\"; exec sleep 60");
    cut(&world);
    let program = world.run_file(2, &commit, "tree/bin/kit-store-arm");
    world.write(&program, "o");
    let shows = "cat \"$KIT_RELEASE_TREE/bin/kit-store-arm\" > \"$AT/shipped\"";
    world.write("ship", shows);
    world.well(&["pass"]);
    assert_eq!(world.read("shipped"), format!("{commit} \n"));
    assert_eq!(world.state()["now"]["stage"], "watch");
}

#[test]
fn what_comes_while_the_publisher_is_asked_still_counts() {
    let world = ships();
    let commit = world.change("two");
    let red = json!([{"total_count": 1, "check_runs": [{"id": 1, "name": "checks", "status": "completed", "conclusion": "failure",
        "head_sha": commit, "app": {"slug": "github-actions"}, "check_suite": {"id": 1}}]}]);
    world.write("red", &red.to_string());
    world.write("ready", &format!("cp \"$AT/red\" \"$GH/checks/{commit}\""));
    world.well(&["pass"]);
    assert_eq!(world.ran(), [&ALL[..], &["ready"]].concat());
    assert!(world
        .read("gh/open/7")
        .contains("not green on `main` any more"));

    let world = ships();
    world.change("two");
    let newer = "cd \"$AT/work\" && git reset -q --hard newer";
    world.write("ready", newer);
    let three = world.change("three");
    world.git(&["branch", "newer"]);
    world.git(&["reset", "-q", "--hard", "HEAD~1"]);
    world.well(&["pass"]);
    assert_eq!(world.ran(), [&ALL[..], &["ready"]].concat());
    world.well(&["pass"]);
    assert_eq!(world.state()["now"]["commit"], three);
    assert_eq!(world.state()["now"]["stage"], "watch");
}

#[test]
fn a_call_that_was_cut_and_cannot_go_on_keeps_the_release_in_sight() {
    let world = ships();
    world.change("two");
    world.write("ship", "touch \"$AT/began\"; exec sleep 60");
    cut(&world);
    world.write("ship", "exit 75");
    for _ in 0..4 {
        world.well(&["pass"]);
    }
    world.well(&["off", "4", "a reason"]);
    world.well(&["pass"]);
    assert_eq!(world.state()["now"]["stage"], "ship");
    world.remove("ship");
    world.well(&["pass"]);
    assert_eq!(world.state()["now"]["stage"], "watch");
}

#[test]
fn a_call_that_never_began_is_none() {
    let world = ships();
    let commit = world.change("two");
    let log = world.at(&world.run_file(2, &commit, "logs/ship.log"));
    world.write("ready", &format!("mkdir -p '{}'", log.display()));
    for _ in 0..4 {
        assert!(!world.run(&["pass"]).status.success());
    }
    assert!(!world.ran().contains(&"ship".to_owned()));
    std::fs::remove_dir(&log).unwrap();
    world.remove("ready");
    world.well(&["pass"]);
    assert_eq!(world.state()["now"]["stage"], "watch");
}

#[test]
fn a_way_back_that_is_asked_for_takes_the_release_that_was_meant() {
    // Asked for while that release goes back already.
    let world = stands();
    world.change("three");
    world.well(&["pass"]);
    world.write("look", "exit 20");
    world.write("back", "exit 1");
    world.well(&["pass"]);
    world.well(&["back", "it does harm"]);
    world.remove("back");
    for _ in 0..2 {
        world.well(&["pass"]);
    }
    assert_eq!(world.state()["live"]["version"], "0.3.2");
    assert!(!world.at("state/back").exists());

    // The live one, while a later commit is under trial.
    let world = stands();
    world.change("three");
    world.write("tests", "exit 75");
    world.well(&["pass"]);
    world.well(&["back", "it does harm"]);
    world.ran();
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["back"]);
    assert_eq!(world.state()["live"]["version"], "0.3.1");
    let two = world.git(&["rev-parse", "HEAD~1"]);
    assert!(!world.at(&world.stored(2, &two, "")).exists());

    // The live one, while a later release is on its way.
    let world = stands();
    world.change("three");
    world.well(&["pass"]);
    let two = world.git(&["rev-parse", "HEAD~1"]);
    world.write("state/back", &format!("0.3.2-{two} it does harm\n"));
    world.ran();
    for _ in 0..2 {
        world.well(&["pass"]);
        assert_eq!(world.ran(), ["back"]);
    }
    assert_eq!(world.state()["live"]["version"], "0.3.1");
}

#[test]
fn a_release_that_waits_is_tried_by_each_trial_of_the_plan() {
    let world = ships();
    world.change("two");
    world.write("ready", "exit 1");
    world.well(&["pass"]);
    world.ran();
    let mut config: Value = serde_json::from_str(&world.read("config.json")).unwrap();
    config["trials"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name": "more", "minutes": 1, "command": [world.at("bin/step"), "more"]}));
    world.write("config.json", &config.to_string());
    world.write("more", "exit 1");
    world.well(&["pass"]);
    assert_eq!(world.ran(), [&ALL[..], &["more", "more"]].concat());
}

#[test]
fn what_earlier_looks_printed_is_no_part_of_this_one() {
    let world = ships();
    world.change("two");
    world.well(&["pass"]);
    world.write("look", "head -c 40000000 /dev/zero");
    for _ in 0..2 {
        world.well(&["pass"]);
    }
    world.write("look", "exit 20");
    world.ran();
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["look", "back"]);
}

#[test]
fn programs_that_the_disk_lost_come_from_a_whole_copy() {
    let world = stands();
    let commit = world.change("three");
    world.well(&["pass"]);
    std::fs::remove_dir_all(world.at(&world.run_file(3, &commit, "tree"))).unwrap();
    let live = world.git(&["rev-parse", "HEAD~1"]);
    std::fs::remove_dir_all(world.at(&world.stored(2, &live, ""))).unwrap();
    std::fs::remove_dir_all(world.at(&world.run_file(2, &live, "tree"))).unwrap();
    world.write(&world.run_file(2, &live, "build/arm-1"), "spoiled");
    world.write("look", "exit 20");
    world.write("back", "cat \"$KIT_RELEASE_TREE/bin/kit-store-arm\" \"$KIT_RELEASE_LIVE/kit-store-arm\" > \"$AT/went\"");
    world.well(&["pass"]);
    assert_eq!(world.read("went"), format!("{commit} \n{live} \n"));

    // Of the first release there is one copy alone, so the way back to it is told and not made.
    let world = stands();
    let first = world.git(&["rev-parse", "HEAD~1"]);
    world.write(&world.stored(1, &first, "kit-store-arm"), "");
    world.well(&["back", "it does harm"]);
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    assert_eq!(world.state()["live"]["version"], "0.3.2");
    assert!(world
        .read("gh/open/7")
        .contains("no whole program to lead to"));
}

#[test]
fn a_release_whose_programs_are_all_lost_is_built_again() {
    let world = ships();
    let commit = world.change("two");
    world.write("ready", "exit 1");
    world.well(&["pass"]);
    for part in ["tree", "build"] {
        std::fs::remove_dir_all(world.at(&world.run_file(2, &commit, part))).unwrap();
    }
    std::fs::remove_dir_all(world.at(&world.stored(2, &commit, ""))).unwrap();
    world.remove("ready");
    world.ran();
    for _ in 0..2 {
        world.well(&["pass"]);
    }
    assert_eq!(world.ran(), [&ALL[..], &OUT].concat());
}

#[test]
fn a_letter_to_an_issue_that_closes_in_that_moment_gets_another_one() {
    let world = ships();
    world.write("arm-1", "exit 1");
    world.change("two");
    world.well(&["pass"]);
    world.remove("arm-1");
    world.change("three");
    world.well(&["pass"]);
    world.write("look", "touch \"$GH/closes\"; exit 20");
    world.well(&["pass"]);
    assert!(world.read("gh/open/7").contains("It is taken back"));
    assert_eq!(world.state()["held"], true);
    assert_eq!(world.read("gh/titles").lines().count(), 2);
}

#[test]
fn a_file_without_a_shipment_keeps_a_release_here_and_loses_none_that_is_out() {
    let world = ships();
    world.change("two");
    world.write("ready", "exit 1");
    world.well(&["pass"]);
    let whole = world.read("config.json");
    let mut config: Value = serde_json::from_str(&whole).unwrap();
    config.as_object_mut().unwrap().remove("shipment");
    world.write("config.json", &config.to_string());
    for _ in 0..2 {
        world.well(&["pass"]);
    }
    assert!(world.state()["now"].is_null());
    world.write("config.json", &whole);
    world.remove("ready");
    world.well(&["pass"]);
    world.write("config.json", &config.to_string());
    world.ran();
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["look"]);
    // Other commands are for the next release. This one is looked at and taken back by those that shipped it.
    let other = whole
        .replace("\"look\"]", "\"other\"]")
        .replace("\"back\"]", "\"other\"]");
    assert_ne!(other, whole);
    world.write("config.json", &other);
    world.write("look", "exit 20");
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["look", "back"]);
}

#[test]
fn each_thing_that_is_waited_for_has_its_own_hour() {
    let world = ships();
    let commit = world.change("two");
    world.write("ready", "exit 1");
    world.well(&["pass"]);
    let mut state = world.state();
    state["now"]["waits"]["ready"]["since"] = 1.into();
    world.write("state/state.json", &state.to_string());
    world.checks(&commit, &[("amd64", ""), ("checks", "success")]);
    world.well(&["pass"]);
    assert!(!world.at("gh/open/7").exists());
    world.green(&commit);
    world.well(&["pass"]);
    let issue = world.read("gh/open/7");
    assert!(
        issue.contains("was not free to ship it for six hours"),
        "{issue}"
    );
}

#[test]
fn a_commit_that_turns_red_while_a_newer_one_is_looked_at_stays_here() {
    let world = ships();
    let commit = world.change("two");
    world.write("ready", "exit 1");
    world.well(&["pass"]);
    world.write("ready", "touch \"$GH/turns\"");
    // A later commit that changes nothing is looked at behind `ready`, and that look makes this one red.
    world.green(&world.commit("README.md", "a text"));
    let red = "{\"total_count\":1,\"state\":\"failure\",\"sha\":\"SHA\"}".replace("SHA", &commit);
    world.write("gh/red", &red);
    world.write("turn", &commit);
    world.ran();
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["ready"]);
    assert!(world
        .read("gh/open/7")
        .contains("not green on `main` any more"));
}

#[test]
fn a_release_that_was_asked_back_ahead_of_its_second_call_goes_nowhere() {
    let world = ships();
    let commit = world.change("two");
    let asks = format!("echo '0.3.2-{commit} it does harm' > \"$AT/state/back\"; exit 75");
    world.write("ship", &asks);
    world.well(&["pass"]);
    world.remove("ship");
    world.ran();
    for _ in 0..2 {
        world.well(&["pass"]);
    }
    assert_eq!(world.ran(), NONE);
    assert_eq!(world.state()["held"], true);
    assert!(world.read("gh/open/7").contains("no host has it"));
}

#[test]
fn a_second_request_waits_for_the_first() {
    let world = stands();
    world.well(&["back", "it does harm"]);
    let out = world.run(&["back", "it does harm"]);
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("is asked for already"), "{said}");
    // A request names the commit too, so it takes no other release of that number.
    let other = "0123456789012345678901234567890123456789";
    world.write("state/back", &format!("0.3.2-{other} it does harm\n"));
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    assert_eq!(world.state()["live"]["version"], "0.3.2");
}

/// The same commit goes back twice, so the issue has the same words twice.
#[test]
fn a_second_rollback_of_one_commit_is_told_and_held_by_itself() {
    let world = ships();
    world.change("two");
    world.write("look", "exit 20");
    for _ in 0..2 {
        world.well(&["pass"]);
    }
    world.remove("gh/open/7");
    world.well(&["pass"]);
    let first = "It is taken back";
    world.write(
        "gh/open/7",
        &format!("The channel stopped it, since a host reported a failure. {first}"),
    );
    world.write("gh/closes", "");
    world.well(&["pass"]);
    assert_eq!(world.state()["held"], true);
    assert_eq!(world.state()["letters"], json!([]));
    world.ran();
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
}

#[test]
fn a_cure_that_closes_the_issue_behind_the_letter_ends_the_hold() {
    let world = ships();
    world.write("arm-1", "exit 1");
    world.change("two");
    world.well(&["pass"]);
    world.remove("arm-1");
    world.change("three");
    world.well(&["pass"]);
    world.write("look", "touch \"$GH/cured\"; exit 20");
    world.well(&["pass"]);
    world.remove("look");
    world.change("four");
    for _ in 0..2 {
        world.well(&["pass"]);
    }
    assert_eq!(world.state()["now"]["stage"], "watch");
    assert_eq!(world.read("gh/titles").lines().count(), 1);
}

#[test]
fn the_trials_go_from_the_very_programs_that_the_hosts_have() {
    let world = stands();
    let live = world.git(&["rev-parse", "HEAD"]);
    world.change("three");
    let program = world.stored(2, &live, "kit-store-arm");
    world.write(
        "arm-1",
        &format!("echo seed > '{}'", world.at(&program).display()),
    );
    world.write(
        "tests",
        "cat \"$KIT_RELEASE_LIVE/kit-store-arm\" > \"$AT/from\"",
    );
    world.well(&["pass"]);
    assert_eq!(world.read("from"), format!("{live} \n"));
}

#[test]
fn a_copy_with_a_wrong_mode_or_a_file_more_is_made_anew() {
    let world = stands();
    let live = world.git(&["rev-parse", "HEAD"]);
    let commit = world.change("three");
    world.well(&["pass"]);
    world.write(&world.run_file(3, &commit, "tree/more"), "more");
    let dir = world.at(&world.stored(2, &live, ""));
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o644);
    std::fs::set_permissions(dir.join("kit-store-arm"), mode).unwrap();
    std::fs::write(dir.join("kit-store-spare"), "more").unwrap();
    world.write("look", "exit 20");
    world.write("back", "ls \"$KIT_RELEASE_TREE\" \"$KIT_RELEASE_LIVE\" | grep -v : > \"$AT/went\"; test -x \"$KIT_RELEASE_LIVE/kit-store-arm\" && echo runs >> \"$AT/went\"");
    world.well(&["pass"]);
    let want = "kit-store-arm\nkit-store-intel\n\nbin\nruns\n";
    assert_eq!(world.read("went"), want);
}

#[test]
fn a_release_on_its_way_outlives_the_loss_of_its_directory() {
    let world = stands();
    let commit = world.change("three");
    world.well(&["pass"]);
    std::fs::remove_dir_all(world.at(&world.run_file(3, &commit, ""))).unwrap();
    std::fs::remove_dir_all(world.at("state/repository.git")).unwrap();
    world.write("look", "exit 20");
    let shows = "cat \"$KIT_RELEASE_TREE/bin/kit-store-arm\" > \"$AT/went\"; git --git-dir \"$KIT_RELEASE_REPOSITORY\" cat-file -t \"$KIT_RELEASE_COMMIT\" >> \"$AT/went\"";
    world.write("back", shows);
    world.well(&["pass"]);
    assert_eq!(world.read("went"), format!("{commit} \ncommit\n"));
    assert_eq!(world.state()["live"]["version"], "0.3.2");
}

/// A pass was killed while it made the directory anew.
#[test]
fn a_repair_that_was_cut_off_begins_anew() {
    let world = stands();
    let live = world.git(&["rev-parse", "HEAD"]);
    world.change("three");
    world.well(&["pass"]);
    let part = world
        .stored(2, &live, "")
        .replace(&format!("{live}/"), &format!("{live}.part"));
    std::fs::create_dir(world.at(&part)).unwrap();
    world.write(&format!("{part}/kit-store-spare"), "a part");
    world.write(&world.stored(2, &live, "kit-store-arm"), "spoiled");
    world.write("look", "exit 20");
    world.write("back", "cat \"$KIT_RELEASE_LIVE/kit-store-arm\" > \"$AT/went\"; ls \"$KIT_RELEASE_LIVE\" >> \"$AT/went\"");
    world.well(&["pass"]);
    assert_eq!(
        world.read("went"),
        format!("{live} \nkit-store-arm\nkit-store-intel\n")
    );
    assert!(!world.at(&part).exists());
}

#[test]
fn a_look_without_the_programs_to_compare_with_is_not_made() {
    let world = ships();
    world.change("two");
    world.well(&["pass"]);
    let first = world.git(&["rev-parse", "HEAD~1"]);
    std::fs::remove_dir_all(world.at(&world.stored(1, &first, ""))).unwrap();
    world.write("look", "exit 21");
    world.ran();
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    assert_eq!(world.state()["now"]["stage"], "watch");
}

#[test]
fn a_request_that_comes_while_the_publisher_is_asked_keeps_the_release_here() {
    let world = ships();
    let commit = world.change("two");
    let asks = format!("echo '0.3.2-{commit} it does harm' > \"$AT/state/back\"");
    world.write("ready", &asks);
    for _ in 0..2 {
        world.well(&["pass"]);
    }
    assert_eq!(world.ran(), [&ALL[..], &["ready"]].concat());
    assert_eq!(world.state()["held"], true);
    assert_eq!(world.state()["rejected"][0], commit);
}

#[test]
fn a_request_for_another_commit_of_that_number_leaves_a_release_on_its_way() {
    let world = ships();
    world.change("two");
    world.well(&["pass"]);
    let other = "0123456789012345678901234567890123456789";
    world.write("state/back", &format!("0.3.2-{other} it does harm\n"));
    world.well(&["pass"]);
    assert_eq!(world.state()["now"]["stage"], "watch");
}

/// The issue got the letter, and the answer to that was lost. Somebody closed the issue ahead of the next pass.
#[test]
fn a_letter_that_came_without_an_answer_is_not_told_twice() {
    let world = ships();
    world.write("arm-1", "exit 1");
    world.change("two");
    world.well(&["pass"]);
    world.remove("arm-1");
    world.change("three");
    world.well(&["pass"]);
    world.write("look", "touch \"$GH/lost\"; exit 20");
    world.run(&["pass"]);
    assert!(world.read("gh/open/7").contains("It is taken back"));
    for name in ["gh/lost", "look"] {
        world.remove(name);
    }
    std::fs::rename(world.at("gh/open/7"), world.at("gh/closed-7")).unwrap();
    world.well(&["pass"]);
    assert_eq!(world.state()["held"], false);
    assert_eq!(world.read("gh/titles").lines().count(), 1);
}

#[test]
fn the_third_cut_goes_back_whatever_its_log_does() {
    let world = ships();
    let commit = world.change("two");
    world.write("ship", "touch \"$AT/began\"; exec sleep 60");
    for _ in 0..3 {
        cut(&world);
    }
    let log = world.at(&world.run_file(2, &commit, "logs/ship.log"));
    std::fs::remove_file(&log).unwrap();
    std::fs::create_dir(&log).unwrap();
    world.ran();
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["back"]);
}

#[test]
fn the_bound_of_a_log_is_that_of_one_call() {
    let world = ships();
    world.change("two");
    world.well(&["pass"]);
    world.write("look", "head -c 3000000 /dev/zero");
    world.well(&["pass"]);
    world.write("look", "head -c 65000000 /dev/zero; exit 20");
    world.ran();
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["look", "back"]);
}

/// The issue closed in the second in which the letter came, and the code host does not say which was first.
#[test]
fn a_letter_in_the_second_of_the_closure_keeps_the_hold() {
    let world = ships();
    world.write("arm-1", "exit 1");
    world.change("two");
    world.well(&["pass"]);
    world.remove("arm-1");
    world.change("three");
    world.well(&["pass"]);
    world.write("look", "echo tie > \"$GH/closes\"; exit 20");
    world.well(&["pass"]);
    assert_eq!(world.state()["held"], true);
    assert_eq!(world.read("gh/titles").lines().count(), 2);
}

#[test]
fn a_copy_that_cannot_be_written_builds_nothing_again() {
    let world = ships();
    let commit = world.change("two");
    world.write("ready", "exit 1");
    world.well(&["pass"]);
    std::fs::remove_dir_all(world.at(&world.stored(2, &commit, ""))).unwrap();
    let above = world.at("state/programs");
    let mode = |mode| {
        let mode = std::os::unix::fs::PermissionsExt::from_mode(mode);
        std::fs::set_permissions(&above, mode).unwrap();
    };
    mode(0o500);
    world.ran();
    let out = world.run(&["pass"]);
    mode(0o700);
    assert!(!out.status.success());
    assert_eq!(world.ran(), NONE);
    assert_eq!(world.state()["now"]["stage"], "ready");
}

/// The first fetch behind the loss of the repository failed, so an empty one stands there.
#[test]
fn an_empty_repository_is_filled_ahead_of_a_way_back() {
    let world = stands();
    world.change("three");
    world.well(&["pass"]);
    let repository = world.at("state/repository.git");
    std::fs::remove_dir_all(&repository).unwrap();
    world.git(&["init", "-q", "--bare", &repository.display().to_string()]);
    world.write("look", "exit 20");
    world.write("back", "git --git-dir \"$KIT_RELEASE_REPOSITORY\" cat-file -t \"$KIT_RELEASE_COMMIT\" > \"$AT/went\"");
    world.well(&["pass"]);
    assert_eq!(world.read("went"), "commit\n");
}

#[test]
fn a_log_that_cannot_be_opened_stops_a_release_ahead_of_its_first_call() {
    let world = ships();
    let commit = world.change("two");
    world.write("ready", "exit 1");
    world.well(&["pass"]);
    let log = world.at(&world.run_file(2, &commit, "logs/ship.log"));
    std::fs::create_dir(&log).unwrap();
    world.remove("ready");
    assert!(!world.run(&["pass"]).status.success());
    assert_eq!(world.state()["now"]["stage"], "ready");
}

#[test]
fn a_long_log_gives_its_place_to_a_new_one() {
    let world = ships();
    let commit = world.change("two");
    world.well(&["pass"]);
    world.write("look", "head -c 5000000 /dev/zero");
    for _ in 0..3 {
        world.well(&["pass"]);
    }
    let long = |name: &str| {
        let log = world.at(&world.run_file(2, &commit, name));
        std::fs::metadata(log).unwrap().len() / 1_000_000
    };
    assert_eq!(
        (long("logs/look.log"), long("logs/look-before.log")),
        (5, 5)
    );
}

#[test]
fn a_release_that_went_back_passes_each_trial_anew_once_its_issue_is_closed() {
    let world = ships();
    world.change("two");
    world.write("look", "exit 20");
    for _ in 0..2 {
        world.well(&["pass"]);
    }
    world.remove("look");
    std::fs::rename(world.at("gh/open/7"), world.at("gh/closed-7")).unwrap();
    world.ran();
    world.well(&["pass"]);
    assert_eq!(world.ran(), [&ALL[..], &OUT].concat());
}

#[test]
fn a_live_release_goes_back_by_its_own_commands_behind_a_later_one_that_never_went_out() {
    let world = stands();
    let file = world.read("config.json");
    let other = file.replace("\"back\"]", "\"other\"]");
    assert_ne!(other, file);
    world.write("config.json", &other);
    world.change("three");
    world.write("ship", "exit 75");
    world.well(&["pass"]);
    world.well(&["back", "it does harm"]);
    world.ran();
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["back"]);
    assert_eq!(world.state()["live"]["version"], "0.3.1");
}

#[test]
fn a_link_that_leads_nowhere_gives_its_place_to_the_programs() {
    let world = stands();
    let live = world.git(&["rev-parse", "HEAD"]);
    world.change("three");
    world.well(&["pass"]);
    let dir = world
        .at(&world.stored(2, &live, ""))
        .components()
        .as_path()
        .to_owned();
    std::fs::remove_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink("nowhere", &dir).unwrap();
    world.write("look", "exit 20");
    world.well(&["pass"]);
    assert_eq!(world.state()["held"], true);
}

/// The gate of the publisher takes a kit with the mode 755 alone, and its programs are for everybody to run.
#[test]
fn a_kit_has_its_modes_under_each_mask_of_the_caller_and_behind_a_change_of_them() {
    use std::os::unix::fs::PermissionsExt;
    for mask in ["0002", "0077"] {
        let world = ships();
        let commit = world.change("two");
        world.write("ready", "exit 1");
        let pass = world.command(&["pass"]);
        let mut shell = Command::new("sh");
        shell.args(["-c", &format!("umask {mask}; exec \"$0\" \"$@\"")]);
        shell.arg(pass.get_program()).args(pass.get_args());
        let words = pass.get_envs();
        shell.envs(words.filter_map(|(name, value)| Some((name, value?))));
        assert!(shell.status().unwrap().success());
        let kit =
            ["tree", "tree/bin", "tree/bin/kit-store-arm"].map(|n| world.run_file(2, &commit, n));
        let all = [&kit[..], &[world.stored(2, &commit, "")]].concat();
        let modes = || {
            let mode = |name: &String| {
                std::fs::metadata(world.at(name))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o7777
            };
            all.iter().map(mode).collect::<Vec<_>>()
        };
        assert_eq!(modes(), [0o755; 4], "under {mask}");
        // A release that waits can come from a program that did not see to this. Each mode is that of one directory alone.
        for name in [&kit[0], &kit[1], &all[3]] {
            for mode in [0o775, 0o555, 0o300] {
                let other = std::fs::Permissions::from_mode(mode);
                std::fs::set_permissions(world.at(name), other).unwrap();
                world.well(&["pass"]);
                assert_eq!(modes(), [0o755; 4], "behind {mode:o} at {name}");
            }
        }
        world.write("ready", "");
        world.write(
            "ship",
            "stat -c %a \"$KIT_RELEASE_TREE\" \"$KIT_RELEASE_TREE/bin\" > \"$AT/seen\"",
        );
        world.well(&["pass"]);
        assert_eq!(world.read("seen"), "755\n755\n");
        assert_eq!(world.state()["now"]["stage"], "watch");
    }
}

#[test]
fn a_link_in_the_place_of_the_kit_goes_and_what_it_leads_to_stays_as_it_is() {
    use std::os::unix::fs::PermissionsExt;
    for there in [true, false] {
        let world = ships();
        let commit = world.change("two");
        world.write("ready", "exit 1");
        world.well(&["pass"]);
        let (tree, other) = (
            world.at(&world.run_file(2, &commit, "tree")),
            world.at("other"),
        );
        if there {
            std::fs::create_dir(&other).unwrap();
            std::fs::write(other.join("more"), "").unwrap();
            let own = std::fs::Permissions::from_mode(0o700);
            std::fs::set_permissions(&other, own).unwrap();
        }
        std::fs::remove_dir_all(&tree).unwrap();
        std::os::unix::fs::symlink(&other, &tree).unwrap();
        world.write("ready", "");
        world.well(&["pass"]);
        assert_eq!(world.state()["now"]["stage"], "watch");
        assert!(std::fs::symlink_metadata(&tree).unwrap().is_dir());
        if there {
            let mode = std::fs::metadata(&other).unwrap().permissions().mode();
            assert_eq!((mode & 0o7777, other.join("more").exists()), (0o700, true));
        }
    }
}
