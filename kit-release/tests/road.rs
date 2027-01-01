//! These tests run `kit-release` in the made world of `world/mod.rs`, from a green commit to a release that passed each trial.

use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};

mod world;
use world::{World, ALL, BUILDS, NONE};

#[test]
fn a_green_change_of_the_program_is_built_twice_for_each_processor_and_tried() {
    let world = World::new();
    let commit = world.change("two");
    world.well(&["pass"]);
    assert_eq!(world.ran(), ALL);
    let state = world.state();
    assert_eq!(state["passed"]["version"], "0.3.2");
    assert_eq!(state["passed"]["commit"], commit);
    assert_eq!(state["live"]["version"], "0.3.1");
    for processor in ["arm", "intel"] {
        let name = format!("tree/bin/kit-store-{processor}");
        let file = world.at(&world.run_file(2, &commit, &name));
        assert_eq!(fs::read_to_string(&file).unwrap(), format!("{commit} \n"));
        let mode = fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
    }
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    assert!(!world.read("gh/calls").contains("issue"));
}

#[test]
fn a_commit_without_both_jobs_green_is_not_built() {
    let world = World::new();
    let commit = world.commit("kit-store/src/main.rs", "two");
    let good = ("checks", "success");
    for runs in [
        &[][..],
        &[good],
        &[("amd64", ""), good],
        &[("amd64", "failure"), good],
        &[("amd64", "success"), ("checks", "skipped")],
        &[("amd64", "success"), good, ("more", "failure")],
        &[("amd64", "success"), ("amd64", "cancelled"), good],
    ] {
        world.checks(&commit, runs);
        world.well(&["pass"]);
        assert_eq!(world.ran(), NONE, "{runs:?}");
    }
    let again = [("amd64", "failure"), ("amd64", "success"), good];
    world.checks(&commit, &again);
    world.well(&["pass"]);
    assert_eq!(world.ran(), ALL);
}

#[test]
fn a_list_of_checks_that_is_cut_builds_nothing() {
    let world = World::new();
    let commit = world.change("two");
    let name = format!("gh/checks/{commit}");
    let whole = world.read(&name);
    let cut = whole.replace(r#""total_count":2"#, r#""total_count":101"#);
    assert_ne!(cut, whole);
    world.write(&name, &cut);
    assert!(!world.run(&["pass"]).status.success());
    assert_eq!(world.ran(), NONE);
}

#[test]
fn the_newest_green_commit_is_taken_for_all_ahead_of_it() {
    let world = World::new();
    world.change("two");
    let newest = world.change("three");
    let red = world.commit("kit-store/src/main.rs", "four");
    world.checks(&red, &[("amd64", "failure"), ("checks", "success")]);
    world.well(&["pass"]);
    assert_eq!(world.state()["passed"]["commit"], newest);
    assert_eq!(world.ran(), ALL);
}

#[test]
fn a_commit_that_leaves_the_program_as_it_is_builds_nothing() {
    let world = World::new();
    world.green(&world.commit("README.md", "a text"));
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    world.change("two");
    world.well(&["pass"]);
    assert_eq!(world.ran(), ALL);
    world.green(&world.commit("README.md", "another text"));
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
}

#[test]
fn a_change_that_comes_during_a_trial_waits_for_its_end() {
    let world = World::new();
    world.change("two");
    let holds = "touch \"$AT/began\"; while [ ! -e \"$AT/go\" ]; do sleep 0.05; done";
    world.write("tests", holds);
    let mut first = world.command(&["pass"]).spawn().unwrap();
    world.wait_for("began");
    world.change("three");
    let newest = world.change("four");
    let said = world.well(&["pass"]);
    assert!(said.contains("another pass is at work"), "{said}");
    world.write("go", "");
    assert!(first.wait().unwrap().success());
    assert_eq!(world.state()["passed"]["version"], "0.3.2");
    assert_eq!(world.ran(), ALL);
    world.well(&["pass"]);
    assert_eq!(world.state()["passed"]["commit"], newest);
    assert_eq!(world.ran(), ALL);
}

#[test]
fn two_builds_with_two_sums_stop_the_commit_and_open_an_issue() {
    let world = World::new();
    world.change("two");
    world.write("intel-2", "text=other");
    world.well(&["pass"]);
    assert_eq!(world.ran(), BUILDS);
    let issue = world.read("gh/open/7");
    assert!(
        issue.contains("Two builds for intel have two sums"),
        "{issue}"
    );
    assert!(!issue.contains(world.0.path().to_str().unwrap()), "{issue}");
    let title = "kit-store: release 0.3.2 needs a look\n";
    assert_eq!(world.read("gh/titles"), title);
    assert_eq!(world.state()["live"]["version"], "0.3.1");
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
}

#[test]
fn an_open_issue_takes_each_failure_and_a_good_release_closes_it() {
    let world = World::new();
    world.write("intel-2", "text=other");
    for text in ["two", "three"] {
        world.change(text);
        world.well(&["pass"]);
        assert_eq!(world.ran(), BUILDS);
    }
    assert_eq!(world.read("gh/titles").lines().count(), 1);
    assert!(world.read("gh/open/7").contains("This is release 0.3.3"));
    world.write("intel-2", "touch \"$GH/down\"");
    world.change("four");
    assert!(!world.run(&["pass"]).status.success());
    assert_eq!(world.ran(), ALL);
    world.remove("gh/down");
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    assert!(world.at("gh/closed-7").exists());
    assert!(world.state()["issue"].is_null());
}

#[test]
fn a_build_without_a_program_fails() {
    let world = World::new();
    world.change("two");
    world.write("arm-1", "exit 0");
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["arm-1", "arm-1"]);
    assert!(world.read("gh/open/7").contains("made no program"));
}

#[test]
fn a_trial_that_fails_twice_stops_the_commit_and_names_its_tests() {
    let world = World::new();
    let commit = world.change("two");
    let fails = "for t in host::a_case host::d0 /a/path; do echo \"test $t ... FAILED\"; done; echo 'at host d0'; exit 101";
    world.write("upgrade", fails);
    world.well(&["pass"]);
    assert_eq!(world.ran(), [&ALL[..], &["upgrade"]].concat());
    let issue = world.read("gh/open/7");
    let why = "The step `upgrade` ended with status 101, at its second try. These tests failed: `a_case`. This";
    assert!(issue.contains(why), "{issue}");
    assert!(
        !issue.contains("host::") && !issue.contains("d0`") && !issue.contains("/a/path"),
        "{issue}"
    );
    assert!(world.state()["passed"].is_null());

    // A failed commit is built again once its issue is closed.
    world.remove("upgrade");
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    world.remove("gh/open/7");
    world.well(&["pass"]);
    assert_eq!(world.state()["passed"]["commit"], commit);
}

#[test]
fn a_trial_that_failed_once_is_tried_again_under_another_number() {
    let world = World::new();
    world.change("two");
    world.write(
        "tests",
        "[ -e \"$AT/once\" ] || { touch \"$AT/once\"; exit 1; }",
    );
    world.well(&["pass"]);
    let runs = world.read("runs");
    assert!(runs.contains("tests 5\ntests 6\nupgrade 7\n"), "{runs}");
    assert_eq!(world.state()["passed"]["version"], "0.3.2");
    assert!(!world.read("gh/calls").contains("issue"));
}

#[test]
fn a_step_without_a_machine_is_tried_again_and_told_behind_an_hour() {
    let world = World::new();
    world.change("two");
    world.write("tests", "exit 75");
    world.well(&["pass"]);
    assert_eq!(world.ran(), ALL[..5]);
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["tests"]);
    assert!(!world.at("gh/open/7").exists());
    let mut state = world.state();
    state["now"]["waits"]["tests"]["since"] = 1.into();
    world.write("state/state.json", &state.to_string());
    for _ in 0..2 {
        world.well(&["pass"]);
    }
    let issue = world.read("gh/open/7");
    assert_eq!(
        issue.matches("could not run for an hour").count(),
        1,
        "{issue}"
    );
    world.remove("tests");
    world.ran();
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["tests", "upgrade"]);
}

#[test]
fn a_killed_pass_is_continued_at_the_step_that_it_was_in() {
    let world = World::new();
    world.change("two");
    let once = "[ -e \"$AT/began\" ] || { touch \"$AT/began\"; exec sleep 60; }";
    world.write("tests", once);
    let mut pass = world.command(&["pass"]).spawn().unwrap();
    world.wait_for("began");
    pass.kill().unwrap();
    pass.wait().unwrap();
    assert_eq!(world.ran(), ALL[..5]);
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["tests", "upgrade"]);
    assert_eq!(world.state()["passed"]["version"], "0.3.2");
}

#[test]
fn off_ends_the_step_at_work_and_nothing_starts_until_on() {
    let world = World::new();
    world.change("two");
    world.write("tests", "touch \"$AT/began\"; exec sleep 60");
    let mut pass = world.command(&["pass"]).spawn().unwrap();
    world.wait_for("began");
    world.well(&["off", "4", "a reason"]);
    assert!(pass.wait().unwrap().success());
    assert_eq!(world.ran(), ALL[..5]);
    assert!(world.state()["now"].is_null());
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    let said = world.well(&["status"]);
    assert!(
        said.starts_with("off: ") && said.contains(" a reason\n"),
        "{said}"
    );
    assert!(!world.at("gh/open/7").exists());
    world.remove("tests");
    world.well(&["on"]);
    world.well(&["pass"]);
    assert_eq!(world.ran(), ALL);
}

#[test]
fn a_letter_waits_for_the_code_host_and_opens_one_issue() {
    let world = World::new();
    world.change("two");
    world.write("tests", "touch \"$GH/down\"; exit 1");
    assert!(!world.run(&["pass"]).status.success());
    assert_eq!(world.state()["letters"].as_array().unwrap().len(), 1);
    // With `lost` the issue is made and its answer is an error.
    world.remove("gh/down");
    world.write("gh/lost", "");
    assert!(!world.run(&["pass"]).status.success());
    world.remove("gh/lost");
    world.well(&["pass"]);
    assert_eq!(world.read("gh/titles").lines().count(), 1);
    assert_eq!(world.state()["issue"], 7);
    assert_eq!(world.state()["letters"].as_array().unwrap().len(), 0);
}

#[test]
fn a_config_that_cannot_be_right_is_refused() {
    let world = World::new();
    let whole: Value = serde_json::from_str(&world.read("config.json")).unwrap();
    type Change = fn(&mut Value);
    let changes: [(Change, &str); 6] = [
        (
            |c| drop(c["builds"].as_array_mut().unwrap().pop()),
            "each processor needs two builds",
        ),
        (|c| c["trials"] = json!([]), "no trial is named"),
        (
            |c| c["trials"][1]["name"] = "a b".into(),
            "`a b` is no name",
        ),
        (
            |c| c["trials"][1]["name"] = "tests".into(),
            "two trials have one name",
        ),
        (
            |c| c["builds"][0]["minutes"] = 0.into(),
            "are not 1 to 1440",
        ),
        (|c| c["more"] = 1.into(), "unknown field"),
    ];
    for (change, why) in changes {
        let mut text = whole.clone();
        change(&mut text);
        world.write("config.json", &text.to_string());
        let out = world.run(&["pass"]);
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success() && said.contains(why), "{why}: {said}");
    }
}

#[test]
fn a_failed_status_or_a_run_of_another_commit_is_not_green() {
    let world = World::new();
    let commit = world.change("two");
    let status = format!("gh/status/{commit}");
    world.write(
        &status,
        &r#"{"total_count":1,"state":"failure","sha":"SHA"}"#.replace("SHA", &commit),
    );
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    world.write(
        &status,
        &r#"{"total_count":1,"state":"success","sha":"SHA"}"#.replace("SHA", &commit),
    );
    let checks = format!("gh/checks/{commit}");
    let whole = world.read(&checks);
    let other = "0123456789012345678901234567890123456789";
    world.write(&checks, &whole.replace(&commit, other));
    assert!(!world.run(&["pass"]).status.success());
    assert_eq!(world.ran(), NONE);
    world.write(&checks, &whole);
    world.well(&["pass"]);
    assert_eq!(world.ran(), ALL);
}

#[test]
fn a_replaced_main_takes_no_place_of_the_release_that_passed() {
    let world = World::new();
    let first = world.change("two");
    world.well(&["pass"]);
    world.git(&["reset", "-q", "--hard", "HEAD~1"]);
    world.write("tests", "exit 1");
    let second = world.change("three");
    world.well(&["pass"]);
    let state = world.state();
    assert_eq!(state["passed"]["commit"], first);
    let file = |commit: &str| world.run_file(2, commit, "tree/bin/kit-store-arm");
    assert_eq!(world.read(&file(&first)), format!("{first} \n"));
    assert_eq!(world.read(&file(&second)), format!("{second} \n"));

    // A `main` without the live commit is built by nobody.
    world.git(&["checkout", "-q", "--orphan", "other"]);
    world.change("four");
    world.git(&["branch", "-q", "-M", "main"]);
    world.ran();
    let out = world.run(&["pass"]);
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("does not go through"), "{said}");
    assert_eq!(world.ran(), NONE);
}

#[test]
fn a_commit_that_left_main_during_its_trial_does_not_pass() {
    let world = World::new();
    world.change("two");
    world.write("upgrade", "exit 75");
    world.well(&["pass"]);
    world.git(&["reset", "-q", "--hard", "HEAD~1"]);
    world.remove("upgrade");
    world.well(&["pass"]);
    assert!(world.state()["passed"].is_null());
    assert!(world
        .read("gh/open/7")
        .contains("not green on `main` any more"));
}

#[test]
fn a_changed_plan_begins_the_commit_anew() {
    let world = World::new();
    world.change("two");
    world.write("upgrade", "exit 75");
    world.well(&["pass"]);
    world.ran();
    let config = world.read("config.json");
    world.write(
        "config.json",
        &config.replace("\"minutes\":1", "\"minutes\":2"),
    );
    world.remove("upgrade");
    world.well(&["pass"]);
    assert_eq!(world.ran(), ALL);
}

#[test]
fn a_build_whose_program_was_lost_is_made_again() {
    let world = World::new();
    world.change("two");
    world.write("intel-1", "exit 75");
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["arm-1", "arm-2", "intel-1"]);
    let commit = world.git(&["rev-parse", "HEAD"]);
    let builds = world.at(&world.run_file(2, &commit, "build"));
    fs::remove_file(builds.join("arm-2")).unwrap();
    world.remove("intel-1");
    world.well(&["pass"]);
    assert_eq!(
        world.ran(),
        ["arm-2", "intel-1", "intel-2", "tests", "upgrade"]
    );
}

#[test]
fn a_directory_of_builds_that_was_lost_comes_back() {
    let world = World::new();
    let commit = world.change("two");
    world.write("arm-1", "exit 75");
    world.well(&["pass"]);
    fs::remove_dir(world.at(&world.run_file(2, &commit, "build"))).unwrap();
    world.remove("arm-1");
    world.well(&["pass"]);
    assert_eq!(world.state()["passed"]["commit"], commit);
}

#[test]
fn a_failed_commit_is_tried_once_more_behind_six_hours() {
    let world = World::new();
    let commit = world.change("two");
    world.write("tests", "exit 1");
    world.well(&["pass"]);
    world.ran();
    let early = |world: &World| {
        let mut state = world.state();
        state["failed"][&commit]["at"] = 1.into();
        world.write("state/state.json", &state.to_string());
        world.well(&["pass"]);
        world.ran()
    };
    assert_eq!(early(&world), [&BUILDS[..], &["tests", "tests"]].concat());
    assert_eq!(early(&world), NONE);
    assert_eq!(
        world
            .read("gh/open/7")
            .matches("ended with status 1")
            .count(),
        2
    );
}

#[test]
fn a_change_that_is_taken_out_again_ends_the_issue() {
    let world = World::new();
    world.change("two");
    world.write("tests", "exit 1");
    world.well(&["pass"]);
    assert!(world.at("gh/open/7").exists());
    world.change("one");
    world.well(&["pass"]);
    assert!(world.at("gh/closed-7").exists());
    assert_eq!(world.state()["failed"], json!({}));
}

#[test]
fn off_ends_by_its_hour() {
    let world = World::new();
    world.change("two");
    for hours in ["0", "169", "x"] {
        assert!(!world.run(&["off", hours, "a reason"]).status.success());
    }
    world.well(&["off", "1", "a reason"]);
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    assert!(!world.at("state/runs").exists());
    world.write("state/off", "1 a reason\n");
    world.well(&["pass"]);
    assert_eq!(world.ran(), ALL);
}

#[test]
fn a_command_that_does_not_start_is_a_wait() {
    let world = World::new();
    world.change("two");
    let config = world.read("config.json");
    world.write("config.json", &config.replace("bin/step", "bin/gone"));
    world.well(&["pass"]);
    assert!(world.state()["now"]["waits"]["build of arm-1"]["since"].is_u64());
    assert!(!world.at("gh/open/7").exists());
}

#[test]
fn the_first_release_has_to_be_whole() {
    let world = World::new();
    let live = world.git(&["rev-parse", "HEAD"]);
    let programs = world.at("live").display().to_string();
    let again = |words: [&str; 3]| {
        let _ = fs::remove_file(world.at("state/state.json"));
        let out = world.run(&["init", words[0], words[1], words[2]]);
        assert!(!world.at("state/state.json").exists(), "{out:?}");
        String::from_utf8_lossy(&out.stderr).into_owned()
    };
    let other = "0123456789012345678901234567890123456789";
    assert!(again(["0.3", &live, &programs]).contains("is no version"));
    assert!(again(["0.3.1", &live[..12], &programs]).contains("is no whole commit"));
    assert!(!again(["0.3.1", other, &programs]).is_empty());
    let own = world.at(&world.stored(1, &live, ""));
    assert!(again(["0.3.1", &live, own.to_str().unwrap()]).contains("in the state itself"));
    assert!(own.join("kit-store-arm").exists());
    world.write("live/kit-store-arm", "");
    assert!(again(["0.3.1", &live, &programs]).contains("is empty"));
    world.remove("live/kit-store-arm");
    assert!(again(["0.3.1", &live, &programs]).contains("the builds are for others"));
}
/// The checks of COMMIT, as CHANGE leaves them.
fn change_checks(world: &World, commit: &str, change: fn(&mut Value)) {
    let name = format!("gh/checks/{commit}");
    let mut all = serde_json::from_str(&world.read(&name)).unwrap();
    change(&mut all);
    world.write(&name, &all.to_string());
}

#[test]
fn an_answer_about_the_checks_that_cannot_be_right_builds_nothing() {
    let world = World::new();
    let commit = world.change("two");
    // One run twice in place of two.
    change_checks(&world, &commit, |all| {
        all[0]["check_runs"][1] = all[0]["check_runs"][0].clone();
    });
    assert!(!world.run(&["pass"]).status.success());
    // A run that is at work again has the end of its last time.
    world.green(&commit);
    change_checks(&world, &commit, |all| {
        all[0]["check_runs"][1]["status"] = "in_progress".into();
    });
    world.well(&["pass"]);
    // A page that counts more runs than all pages have.
    world.green(&commit);
    change_checks(&world, &commit, |all| {
        let mut more = all[0].clone();
        more["total_count"] = 3.into();
        more["check_runs"] = json!([]);
        all.as_array_mut().unwrap().push(more);
    });
    assert!(!world.run(&["pass"]).status.success());
    // Each job is good in another suite.
    world.green(&commit);
    change_checks(&world, &commit, |all| {
        all[0]["check_runs"][1]["check_suite"]["id"] = 2.into();
    });
    world.well(&["pass"]);
    // Another suite has a job of the same name.
    let good = ("checks", "success");
    world.checks(&commit, &[("amd64", "failure"), ("amd64", "success"), good]);
    change_checks(&world, &commit, |all| {
        all[0]["check_runs"][1]["check_suite"]["id"] = 2.into();
    });
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
}

#[test]
fn a_line_that_the_live_commit_is_not_on_builds_nothing() {
    let world = World::new();
    world.git(&["checkout", "-q", "--orphan", "other"]);
    world.commit("kit-store/src/main.rs", "other");
    let old = ["merge", "-q", "-s", "ours", "--allow-unrelated-histories"];
    world.git(&[&old[..], &["-m", "merge", "main"]].concat());
    world.git(&["branch", "-q", "-M", "main"]);
    world.change("two");
    let out = world.run(&["pass"]);
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("does not go through"), "{said}");
    assert_eq!(world.ran(), NONE);
}

#[test]
fn a_check_at_work_behind_the_trials_is_waited_for() {
    let world = World::new();
    let commit = world.change("two");
    let again = format!("cp \"$AT/again\" \"$GH/checks/{commit}\"");
    let name = format!("gh/checks/{commit}");
    let green = world.read(&name);
    world.checks(&commit, &[("amd64", ""), ("checks", "success")]);
    fs::rename(world.at(&name), world.at("again")).unwrap();
    world.write(&name, &green);
    world.write("upgrade", &again);
    world.well(&["pass"]);
    assert_eq!(world.ran(), ALL);
    assert!(world.state()["passed"].is_null());
    world.write(&name, &green);
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    assert_eq!(world.state()["passed"]["commit"], commit);
}

#[test]
fn a_kit_that_is_not_whole_is_made_and_tried_again() {
    let world = World::new();
    let commit = world.change("two");
    world.write("upgrade", "exit 75");
    let program = world.run_file(2, &commit, "tree/bin/kit-store-arm");
    let more = world.run_file(2, &commit, "tree/bin/more");
    let (bin, away) = (world.run_file(2, &commit, "tree/bin"), world.at("away"));
    let spoils: [&dyn Fn(); 5] = [
        &|| {
            fs::rename(world.at(&bin), &away).unwrap();
            symlink(&away, world.at(&bin)).unwrap();
        },
        &|| {
            let special = fs::Permissions::from_mode(0o4755);
            fs::set_permissions(world.at(&program), special).unwrap();
        },
        &|| world.remove(&program),
        &|| world.write(&program, "other"),
        &|| world.write(&more, ""),
    ];
    world.well(&["pass"]);
    for spoil in spoils {
        world.ran();
        spoil();
        world.well(&["pass"]);
        assert_eq!(world.ran(), ["tests", "upgrade"]);
        assert_eq!(world.read(&program), format!("{commit} \n"));
        assert!(!world.at(&more).exists());
    }
    // Behind the last trial the same finding fails the commit, since a trial did it.
    let mode = format!("chmod 600 '{}'", world.at(&program).display());
    world.write("upgrade", &mode);
    world.well(&["pass"]);
    assert!(world
        .read("gh/open/7")
        .contains("A trial changed the program"));
}

#[test]
fn the_failures_of_one_build_are_not_those_of_another() {
    let world = World::new();
    let commit = world.change("two");
    let once = "[ -e \"$AT/once\" ] && exit 75; touch \"$AT/once\"; exit 1";
    world.write("arm-2", once);
    world.well(&["pass"]);
    assert_eq!(world.ran(), ["arm-1", "arm-2", "arm-2"]);
    world.write(&world.run_file(2, &commit, "build/arm-1"), "");
    world.write(
        "arm-1",
        "[ -e \"$AT/first\" ] || { touch \"$AT/first\"; exit 1; }",
    );
    world.remove("arm-2");
    world.well(&["pass"]);
    assert_eq!(world.ran(), [&["arm-1"], &ALL[..]].concat());
    assert_eq!(world.state()["passed"]["commit"], commit);
}

#[test]
fn a_pass_that_was_killed_behind_the_second_failure_runs_nothing_again() {
    let world = World::new();
    let commit = world.change("two");
    world.write("tests", "exit 1");
    world.write("upgrade", "exit 75");
    world.well(&["pass"]);
    let sums = world.state()["sums"].clone();
    world.remove("state/state.json");
    world.remove("gh/open/7");
    let state = json!({"repository": "some/where", "sums": sums, "live": {"version": "0.3.1", "commit": world.git(&["rev-parse", "HEAD~1"])},
        "now": {"version": "0.3.2", "commit": commit, "stage": "build", "failures": {"build of arm-1": 2}}});
    world.write("state/state.json", &state.to_string());
    world.ran();
    let config: Value = serde_json::from_str(&world.read("config.json")).unwrap();
    let mut state = state;
    state["now"]["plan"] = json!([config["builds"], config["trials"]])
        .to_string()
        .into();
    world.write("state/state.json", &state.to_string());
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    assert!(world
        .read("gh/open/7")
        .contains("The step `build of arm-1` failed twice"));
}

#[test]
fn a_plan_for_other_processors_than_those_of_the_hosts_is_refused() {
    let world = World::new();
    world.change("two");
    let mut config: Value = serde_json::from_str(&world.read("config.json")).unwrap();
    config["builds"].as_array_mut().unwrap().truncate(2);
    // Also for the commit that is at hand already.
    world.write("upgrade", "exit 75");
    world.well(&["pass"]);
    assert_eq!(world.ran(), ALL);
    world.write("config.json", &config.to_string());
    let out = world.run(&["pass"]);
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("the builds are for others"), "{said}");
    assert_eq!(world.ran(), NONE);
}

#[test]
fn a_release_that_passed_by_another_plan_is_tried_anew() {
    let world = World::new();
    world.change("two");
    world.well(&["pass"]);
    world.ran();
    let config = world.read("config.json");
    let other = config.replace("\"minutes\":1", "\"minutes\":2");
    world.write("config.json", &other);
    world.well(&["pass"]);
    assert_eq!(world.ran(), ALL);
}

#[test]
fn a_file_with_an_error_can_still_be_turned_off() {
    let world = World::new();
    let config = world.read("config.json");
    world.write(
        "config.json",
        &config.replace("\"minutes\":1", "\"minutes\":0"),
    );
    world.well(&["off", "1", "a reason"]);
    assert!(world.well(&["status"]).starts_with("off: "));
    world.well(&["on"]);
    assert!(world.well(&["status"]).starts_with("on\n"));
    let relative = config.replace(world.at("state").to_str().unwrap(), "state");
    world.write("config.json", &relative);
    let out = world.run(&["off", "1", "a reason"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("no absolute path"));
    world.write("config.json", &config.replace("some/where", "some/other"));
    let out = world.run(&["pass"]);
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("the state is that of some/where"), "{said}");
}

#[test]
fn a_failure_that_was_never_told_is_told_and_ended() {
    let world = World::new();
    world.change("two");
    world.write("tests", "touch \"$GH/down\"; exit 1");
    assert!(!world.run(&["pass"]).status.success());
    world.git(&["reset", "-q", "--hard", "HEAD~1"]);
    assert!(!world.run(&["pass"]).status.success());
    assert_eq!(world.state()["letters"].as_array().unwrap().len(), 2);
    world.remove("gh/down");
    world.well(&["pass"]);
    assert!(world.at("gh/closed-7").exists());
    assert_eq!(world.state()["letters"], json!([]));
    assert_eq!(world.state()["failed"], json!({}));
}

#[test]
fn the_state_is_closed_to_others() {
    let world = World::new();
    let open = fs::Permissions::from_mode(0o755);
    fs::set_permissions(world.at("state"), open).unwrap();
    world.well(&["pass"]);
    let mode = fs::metadata(world.at("state"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o700);
}

/// Somebody closed the issue about an earlier commit while the failure of a later one still waited to be told.
#[test]
fn a_closed_issue_frees_the_commits_that_it_was_about() {
    let world = World::new();
    let first = world.change("two");
    world.write("arm-1", "exit 1");
    world.well(&["pass"]);
    let second = world.change("three");
    world.write("arm-1", "touch \"$GH/down\"; exit 1");
    assert!(!world.run(&["pass"]).status.success());
    world.remove("gh/down");
    world.remove("gh/open/7");
    world.ran();
    world.well(&["pass"]);
    assert_eq!(world.ran(), NONE);
    let failed = &world.state()["failed"];
    assert!(failed[&first].is_null() && failed[&second].is_object());
    assert_eq!(world.read("gh/titles").lines().count(), 2);
}

#[test]
fn a_release_that_passed_and_left_main_gives_its_place_to_the_same_program() {
    let world = World::new();
    world.change("two");
    world.well(&["pass"]);
    world.ran();
    world.git(&["reset", "-q", "--hard", "HEAD~1"]);
    world.commit("README.md", "a text");
    let other = world.change("two");
    world.well(&["pass"]);
    assert_eq!(world.ran(), ALL);
    assert_eq!(world.state()["passed"]["commit"], other);
}

#[test]
fn a_look_without_news_writes_nothing() {
    let world = World::new();
    world.well(&["pass"]);
    let number = || fs::metadata(world.at("state/state.json")).unwrap().ino();
    let before = number();
    world.well(&["pass"]);
    assert_eq!(number(), before);
}

#[test]
fn the_modes_of_the_kit_are_the_same_under_each_mask_of_the_caller() {
    for mask in ["0002", "0077"] {
        let world = World::new();
        let commit = world.change("two");
        let program = world.command(&["pass"]);
        let mut shell = std::process::Command::new("sh");
        shell.args(["-c", &format!("umask {mask}; exec \"$0\" \"$@\"")]);
        shell.arg(program.get_program()).args(program.get_args());
        let envs = program.get_envs();
        shell.envs(envs.filter_map(|(name, value)| Some((name, value?))));
        assert!(shell.status().unwrap().success());
        for (name, want) in [("tree/bin", 0o755), ("tree/bin/kit-store-arm", 0o755)] {
            let file = world.at(&world.run_file(2, &commit, name));
            let mode = std::fs::metadata(file).unwrap().permissions();
            let mode = std::os::unix::fs::PermissionsExt::mode(&mode) & 0o7777;
            assert_eq!(mode, want, "{name} under {mask}");
        }
    }
}
