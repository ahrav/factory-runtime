//! The publisher's machine is gone with its key and its own copy of the head. The channel then says what is in force.

use super::*;

/// Takes the key, and each file that lies beside it, away.
fn lose(fleet: &Fleet) {
    let files = fs::read_dir(&fleet.host.dir).unwrap().flatten();
    let own = files.filter(|file| {
        let name = file.file_name().into_string().unwrap();
        name == "key" || name.starts_with("key.")
    });
    for file in own {
        fs::remove_file(file.path()).unwrap();
    }
}

fn lost(fleet: &Fleet, next: &str, more: &[&str]) -> Output {
    let [channel, next] = ["channel.json", next].map(|name| fleet.host.path(name));
    let mut command = fleet.host.command();
    command
        .args(["rotate", &channel, &next, "--lost"])
        .args(more)
        .output()
        .unwrap()
}

fn make(fleet: &Fleet, next: &str) -> String {
    fleet
        .host
        .ok(&["key", &fleet.host.path(next)])
        .trim()
        .to_owned()
}

/// Release 2 is stopped, release 3 is on trial at one host, and another kit is frozen. Rejects a recovery that ends one of these,
/// and one after which a host takes a word of the lost key.
#[test]
fn a_lost_key_ends_no_stop_no_trial_and_no_freeze() {
    let fleet = Fleet::new();
    fleet.ship(2, "h1 / *");
    fleet.pass(1);
    fleet.publish("stop", &["tool", "2", "it loses rows"]);
    fleet.round();
    fleet.ship(3, "h1 / *");
    let side = fleet.host.dir.join("side");
    script(&side.join("bin/tool"), "echo side");
    fleet.publish("ship", &["side", "v1", side.to_str().unwrap(), "says"]);
    fleet.publish("freeze", &["a bad week", "side"]);
    fleet.round();
    fleet.round();
    assert_eq!(fleet.runs(), [4, 1, 1, 1, 1]);
    let head = fleet.host.dir.join("channel/head.json");
    let (before, old) = (body(&head), fs::read(&head).unwrap());
    lose(&fleet);
    let next = make(&fleet, "next");
    let out = lost(&fleet, "next", &[]);
    assert!(out.status.success(), "{out:?}");
    let after = body(&head);
    assert_eq!(
        (&after["kits"], &after["frozen"]),
        (&before["kits"], &before["frozen"])
    );
    assert!(after["serial"].as_u64() > before["serial"].as_u64());
    assert!(!fleet.host.dir.join("channel/keys").exists());
    // No host follows until `setup` brings it the key.
    fleet.pass(1);
    assert_ne!(fleet.key_of(1), next);
    for n in 1..=5 {
        let out = fleet.on(n, &["setup", &fleet.host.path("channel.json")]);
        assert!(out.status.success(), "{out:?}");
        assert_eq!(fleet.key_of(n), next);
    }
    fleet.round();
    assert_eq!(fleet.runs(), [4, 1, 1, 1, 1]);
    assert!(fleet.pass(2).contains("the channel is frozen since"));
    fs::write(&head, old).unwrap();
    fleet.pass(2);
    assert_eq!(fleet.runs(), [4, 1, 1, 1, 1]);
    fleet.by("next", "advance", &[]);
    // The same call again changes nothing.
    let again = lost(&fleet, "next", &[]);
    assert!(
        text(&again.stdout).contains("names the new key already"),
        "{again:?}"
    );
    fleet.ship_by("next", 5, "h2 / *");
    fleet.round();
    assert_eq!(fleet.runs(), [4, 5, 1, 1, 1]);
}

/// The channel shows a head from before a freeze that a host has seen. Rejects a recovery that ends the freeze without a word,
/// and one that no option takes further.
#[test]
fn a_head_older_than_one_that_a_host_has_seen_holds_the_recovery() {
    let fleet = Fleet::new();
    let head = fleet.host.dir.join("channel/head.json");
    let old = fs::read(&head).unwrap();
    fleet.publish("freeze", &["a bad week"]);
    fleet.pass(3);
    let state = fleet.host.dir.join("store-3/state.json");
    change(&state, |state| state["reported"][0] = ago(11).into());
    fleet.pass(3);
    let kept = fs::read(&head).unwrap();
    lose(&fleet);
    make(&fleet, "next");
    let named = fs::read(fleet.host.dir.join("channel.json")).unwrap();
    for (shown, what) in [
        (Some(&old), "it shows the head"),
        (None, "it shows no head"),
    ] {
        match shown {
            Some(shown) => fs::write(&head, shown).unwrap(),
            None => fs::remove_file(&head).unwrap(),
        }
        let out = lost(&fleet, "next", &[]);
        let said = text(&out.stderr);
        assert!(
            !out.status.success() && said.contains("nothing is changed. "),
            "{said}"
        );
        assert!(
            said.contains(what) && said.contains("h3 has seen"),
            "{said}"
        );
        assert!(said.contains("A stop or a freeze can be missing"), "{said}");
        assert_eq!(
            fs::read(fleet.host.dir.join("channel.json")).unwrap(),
            named
        );
    }
    fs::write(&head, kept).unwrap();
    let out = lost(&fleet, "next", &[]);
    assert!(
        out.status.success() && text(&out.stdout).contains("it stays frozen"),
        "{out:?}"
    );
}

/// A call ended ahead of its last write. Rejects a recovery that the same call does not finish.
#[test]
fn a_recovery_that_was_cut_off_is_finished_by_the_same_call() {
    let fleet = Fleet::new();
    fleet.publish("freeze", &["a bad week"]);
    let channel = fleet.host.dir.join("channel.json");
    let named = fs::read(&channel).unwrap();
    lose(&fleet);
    let next = make(&fleet, "next");
    assert!(lost(&fleet, "next", &[]).status.success());
    // The file goes last, so a cut call leaves it at the old key.
    fs::write(&channel, named).unwrap();
    let out = lost(&fleet, "next", &[]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(fleet.old_key(), next);
    assert!(body(&fleet.host.dir.join("channel/head.json"))["frozen"].is_object());
}
