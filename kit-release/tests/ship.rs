//! These tests run the shipment of `kit-release` in the made world of `world/mod.rs`, with a step for each command of the publisher.

use serde_json::{json, Value};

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
    assert!(!world.at("state/programs/0.3.1").exists());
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
    state["now"]["waits"] = 1.into();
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
    state["now"]["shipped"] = 1.into();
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
        let mut pass = world.command(&["pass"]).spawn().unwrap();
        world.wait_for("began");
        pass.kill().unwrap();
        pass.wait().unwrap();
        world.remove("began");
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
fn a_program_that_changed_while_it_waited_is_not_shipped() {
    let world = ships();
    let commit = world.change("two");
    world.write("ready", "exit 1");
    world.well(&["pass"]);
    world.write(
        &world.run_file(2, &commit, "tree/bin/kit-store-arm"),
        "other",
    );
    world.remove("ready");
    world.ran();
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    assert!(world
        .read("gh/open/7")
        .contains("A program changed behind its build"));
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
