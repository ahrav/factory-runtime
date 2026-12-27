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

/// Whether KEY signed the object in FILE.
fn signed_by(fleet: &Fleet, key: &str, file: &Path) -> bool {
    let words = json_at(file);
    let pair = fs::read(fleet.host.dir.join(key)).unwrap();
    let pair = Ed25519KeyPair::from_pkcs8(&pair).unwrap();
    let own = pair.sign(words["body"].as_str().unwrap().as_bytes());
    let own: String = own.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    words["signature"] == own
}

fn make(fleet: &Fleet, next: &str) -> String {
    fleet
        .host
        .ok(&["key", &fleet.host.path(next)])
        .trim()
        .to_owned()
}

/// Release 2 stands everywhere, and the head names no release 1.
fn stands_alone(fleet: &Fleet) {
    fleet.ship(2, "*");
    let mut head = body(&fleet.host.dir.join("channel/head.json"));
    let row = &mut head["kits"]["tool"];
    let release = row["staged"]["release"].clone();
    *row = json!({"stands": release});
    head["serial"] = 9.into();
    sign_head(&fleet.host, &head);
    fleet.publish("freeze", &["a day"]);
    fleet.publish("lift", &[]);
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
    // The report of that host does not read, so nobody knows what it has seen.
    let report = fleet.host.dir.join("channel/hosts/h3.json");
    let whole = fs::read(&report).unwrap();
    fs::write(&head, &old).unwrap();
    fs::write(&report, "{").unwrap();
    let out = lost(&fleet, "next", &[]);
    assert!(
        text(&out.stderr).contains("a report does not read: hosts/h3.json"),
        "{out:?}"
    );
    fs::write(&report, whole).unwrap();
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

/// A person goes on without the host that has seen a later head, and once the channel has none at all. Rejects a head that this
/// host refuses, and a `--gone` that changes nothing.
#[test]
fn a_recovery_without_the_last_head_counts_on_from_what_the_hosts_have_seen() {
    for shows in [true, false] {
        let fleet = Fleet::new();
        let head = fleet.host.dir.join("channel/head.json");
        let old = fs::read(&head).unwrap();
        for _ in 0..4 {
            fleet.publish("freeze", &["a bad week"]);
            fleet.publish("lift", &[]);
        }
        let state = fleet.host.dir.join("store-3/state.json");
        change(&state, |state| state["reported"][0] = ago(11).into());
        fleet.pass(3);
        let seen = json_at(&fleet.host.dir.join("channel/hosts/h3.json"))["head"]
            .as_u64()
            .unwrap();
        assert!(seen > 8);
        match shows {
            true => fs::write(&head, old).unwrap(),
            false => fs::remove_file(&head).unwrap(),
        }
        lose(&fleet);
        make(&fleet, "next");
        let out = lost(&fleet, "next", &["--gone", "h3"]);
        assert!(out.status.success(), "{out:?}");
        assert!(body(&head)["serial"].as_u64().unwrap() > seen);
        if !shows {
            assert!(text(&out.stdout).contains("it showed no head"), "{out:?}");
            fleet.by("next", "sign", &["tool"]);
        }
        let out = fleet.on(3, &["setup", &fleet.host.path("channel.json")]);
        assert!(out.status.success(), "{out:?}");
        fleet.ship_by("next", 9, "h3 / *");
        fleet.pass(3);
        assert_eq!(fleet.runs()[2], 2);
    }
}

/// One release cannot be read for a moment. Rejects a recovery that says it is whole then, one that the same call does not finish,
/// and one that writes the key into the file ahead of the last release.
#[test]
fn a_release_that_was_not_signed_anew_is_told_and_comes_with_the_same_call() {
    let fleet = Fleet::new();
    stands_alone(&fleet);
    fleet.ship(4, "h1 / *");
    let channel = fleet.host.dir.join("channel.json");
    let named = fs::read(&channel).unwrap();
    lose(&fleet);
    let next = make(&fleet, "next");
    let first = fleet.host.dir.join("channel/tool/releases/1.json");
    // The channel takes no head for now.
    let place = fleet.host.dir.join("channel");
    fs::set_permissions(&place, Permissions::from_mode(0o500)).unwrap();
    assert!(!lost(&fleet, "next", &[]).status.success());
    fs::set_permissions(&place, Permissions::from_mode(0o700)).unwrap();
    assert_eq!(fs::read(&channel).unwrap(), named);
    let ways = [Permissions::from_mode(0o000), Permissions::from_mode(0o600)];
    for (way, whole) in ways.into_iter().zip([false, true]) {
        fs::set_permissions(&first, way).unwrap();
        let out = lost(&fleet, "next", &[]);
        assert_eq!(fs::read(&channel).unwrap() == named, !whole);
        assert_eq!(out.status.success(), whole, "{out:?}");
        assert_eq!(
            text(&out.stderr).contains("the change is not whole"),
            !whole,
            "{out:?}"
        );
    }
    for object in ["tool/releases/1.json", "tool/releases/3.json", "head.json"] {
        let place = fleet.host.dir.join("channel").join(object);
        assert!(signed_by(&fleet, "next", &place), "{object}");
    }
    assert_eq!(fleet.old_key(), next);
    fleet.by("next", "stop", &["tool", "3", "it loses rows"]);
}

/// A person goes on from an older head and stops a release with the new key, then finds the later head and brings it back. Each of the
/// two heads has a word that the other lacks. Rejects a recovery that chooses one without a word, and one that says all is well while
/// the channel shows a head by the old key.
#[test]
fn a_later_head_that_comes_back_ends_no_stop_and_no_freeze_without_a_word() {
    let fleet = Fleet::new();
    fleet.ship(2, "h1 / *");
    let [head, channel] =
        ["channel/head.json", "channel.json"].map(|name| fleet.host.dir.join(name));
    let (old, named) = (fs::read(&head).unwrap(), fs::read(&channel).unwrap());
    fleet.publish("freeze", &["a bad week"]);
    let state = fleet.host.dir.join("store-3/state.json");
    change(&state, |state| state["reported"][0] = ago(11).into());
    fleet.pass(3);
    let later = fs::read(&head).unwrap();
    lose(&fleet);
    make(&fleet, "next");
    fs::write(&head, old).unwrap();
    let out = lost(&fleet, "next", &["--gone", "h3"]);
    assert!(out.status.success(), "{out:?}");
    fleet.by("next", "stop", &["tool", "2", "it loses rows"]);
    fs::write(&head, &later).unwrap();
    let out = lost(&fleet, "next", &[]);
    let said = text(&out.stderr);
    assert!(
        !out.status.success() && said.contains("put the old public key into"),
        "{said}"
    );
    fs::write(&channel, &named).unwrap();
    let out = lost(&fleet, "next", &[]);
    let said = text(&out.stderr);
    assert!(
        !out.status.success() && said.contains("alone says: tool release 2 is stopped"),
        "{said}"
    );
    assert_eq!(
        (fs::read(&head).unwrap(), fs::read(&channel).unwrap()),
        (later, named)
    );
    // As the text says.
    let files = fs::read_dir(&fleet.host.dir).unwrap().flatten();
    let copy = files.map(|file| file.path()).find(|path| {
        path.file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("next.head.")
    });
    let copy = copy.unwrap();
    assert!(said.contains(copy.to_str().unwrap()), "{said}");
    fs::remove_file(copy).unwrap();
    let out = lost(&fleet, "next", &[]);
    assert!(
        out.status.success() && text(&out.stdout).contains("it stays frozen"),
        "{out:?}"
    );
    fleet.by("next", "stop", &["tool", "2", "it loses rows"]);
    let seen = body(&head);
    assert!(
        seen["frozen"].is_object() && seen["kits"]["tool"]["back"]["of"] == 2,
        "{seen}"
    );
}

/// Release 1 has the signature of neither key, as after an earlier `--stolen`. Rejects a recovery that never ends well then, and one
/// that is silent on it.
#[test]
fn a_release_that_neither_key_signed_is_named_and_holds_nothing() {
    let fleet = Fleet::new();
    stands_alone(&fleet);
    let first = fleet.host.dir.join("channel/tool/releases/1.json");
    let mut words = json_at(&first);
    words["signature"] = "00".repeat(64).into();
    fs::write(&first, words.to_string()).unwrap();
    lose(&fleet);
    let next = make(&fleet, "next");
    let out = lost(&fleet, "next", &[]);
    assert!(out.status.success(), "{out:?}");
    assert!(text(&out.stdout).contains("and 1 not: "), "{out:?}");
    assert_eq!(fleet.old_key(), next);
}

/// The channel's file comes from a host that missed a planned change of the key. Rejects an error that does not say where the present
/// key is.
#[test]
fn a_channel_file_from_before_a_change_of_the_key_is_told_apart() {
    let fleet = Fleet::new();
    let channel = fleet.host.dir.join("channel.json");
    let named = fs::read(&channel).unwrap();
    fleet.round();
    let second = make(&fleet, "second");
    let words = ["channel.json", "key", "second"].map(|name| fleet.host.path(name));
    fleet.host.ok(&["rotate", &words[0], &words[1], &words[2]]);
    fs::write(&channel, &named).unwrap();
    make(&fleet, "next");
    let out = lost(&fleet, "next", &[]);
    let said = text(&out.stderr);
    assert!(
        !out.status.success()
            && said.contains(&format!("leads from this key to {}", &second[..12])),
        "{said}"
    );
    assert_eq!(fs::read(&channel).unwrap(), named);
}

/// A release on trial is missing in the channel for a while. Rejects a recovery that calls itself whole then, since no later call
/// signs that release.
#[test]
fn a_release_that_the_head_names_and_the_channel_lacks_holds_the_recovery_open() {
    let fleet = Fleet::new();
    fleet.ship(2, "h1 / *");
    let trial = fleet.host.dir.join("channel/tool/releases/2.json");
    let kept = fs::read(&trial).unwrap();
    fs::remove_file(&trial).unwrap();
    lose(&fleet);
    let next = make(&fleet, "next");
    let out = lost(&fleet, "next", &[]);
    let said = text(&out.stderr);
    assert!(
        !out.status.success() && said.contains("the channel lacks releases/2.json"),
        "{said}"
    );
    assert_ne!(fleet.old_key(), next);
    fs::write(&trial, kept).unwrap();
    let out = lost(&fleet, "next", &[]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(fleet.old_key(), next);
    fleet.by("next", "stop", &["tool", "2", "it loses rows"]);
}

/// Lays the file `old` of the made bucket as the head, ahead of the read of the head with the number AT.
fn swap_ahead_of_read(fleet: &Fleet, at: u32) {
    let real = fleet.host.dir.join("bin/aws");
    fs::rename(&real, fleet.host.dir.join("bin/aws-made")).unwrap();
    let swap = format!(
        "case \"$*\" in *get-object*head.json*) echo >> \"$MADE_S3/reads\"\n\
         [ \"$(wc -l < \"$MADE_S3/reads\")\" != {at} ] || cp \"$MADE_S3/old\" \"$MADE_S3/made/channel/head.json\" ;; esac\n\
         exec aws-made \"$@\""
    );
    script(&real, &swap);
}

/// A writer of the channel brings the head from before a freeze back while the call runs, ahead of each of its reads in turn. Rejects
/// a recovery that checks one head and signs another.
#[test]
fn a_head_that_changes_during_the_recovery_ends_no_freeze() {
    let mut held = 0;
    for at in 1..=9 {
        let (fleet, root) = limits::bucket(1000);
        let [channel, key, next] =
            ["channel.json", "key", "next"].map(|name| fleet.host.path(name));
        let tree = fleet.tool("one");
        let ok = |words: &[&str]| {
            let out = fleet.cloud(words);
            assert!(out.status.success(), "{out:?}");
        };
        ok(&["ship", &channel, &key, "tool", "v1", &tree, "says"]);
        ok(&["sign", &channel, &key, "tool"]);
        let head = root.join("made/channel/head.json");
        fs::copy(&head, root.join("old")).unwrap();
        ok(&["freeze", &channel, &key, "a bad week"]);
        let seen = body(&head)["serial"].clone();
        let report = json!({"host": "h1", "head": seen, "at": ago(0)});
        fs::write(root.join("made/channel/hosts/h1.json"), report.to_string()).unwrap();
        ok(&["key", &next]);
        lose(&fleet);
        swap_ahead_of_read(&fleet, at);
        let out = fleet.cloud(&["rotate", &channel, &next, "--lost"]);
        let frozen = body(&head)["frozen"].is_object();
        assert!(frozen || !out.status.success(), "{at}: {out:?}");
        held += u32::from(!out.status.success());
    }
    assert!((1..9).contains(&held), "{held}");
}

/// The channel shows no head, and its file comes from before a planned change of the key. Rejects a recovery that calls itself whole
/// while each release stays under a key that nobody named.
#[test]
fn a_channel_without_a_head_that_leads_to_another_key_holds_the_recovery() {
    let fleet = Fleet { host: Host::bare() };
    fleet.host.ship("echo release 1");
    let channel = fleet.host.dir.join("channel.json");
    let named = fs::read(&channel).unwrap();
    let second = make(&fleet, "second");
    let words = ["channel.json", "key", "second"].map(|name| fleet.host.path(name));
    fleet.host.ok(&["rotate", &words[0], &words[1], &words[2]]);
    lose(&fleet);
    fs::write(&channel, &named).unwrap();
    make(&fleet, "next");
    // A host has seen a head in the second case, and a person goes on without it.
    let hosts = fleet.host.dir.join("channel/hosts");
    fs::create_dir_all(&hosts).unwrap();
    for more in [&[][..], &["--gone", "h1"]] {
        if !more.is_empty() {
            let report = json!({"host": "h1", "head": 4, "at": ago(0)});
            fs::write(hosts.join("h1.json"), report.to_string()).unwrap();
        }
        let out = lost(&fleet, "next", more);
        let said = text(&out.stderr);
        assert!(
            said.contains("nothing is changed")
                && said.contains(&format!("leads from this key to {}", &second[..12])),
            "{out:?}"
        );
        assert_eq!(fs::read(&channel).unwrap(), named);
    }
    // As the text says for a change that was never finished.
    let keys = fs::read_dir(fleet.host.dir.join("channel/keys"))
        .unwrap()
        .flatten();
    keys.for_each(|key| fs::remove_file(key.path()).unwrap());
    assert!(lost(&fleet, "next", &["--gone", "h1"]).status.success());
}

/// The channel has no head, and another call lays its first one ahead of each read of it in turn. Rejects a recovery that calls itself
/// whole while that head is under the lost key.
#[test]
fn a_head_that_comes_during_the_recovery_is_not_left_under_the_lost_key() {
    let mut held = 0;
    for at in 1..=6 {
        let (fleet, root) = limits::bucket(1000);
        let [channel, key, next] =
            ["channel.json", "key", "next"].map(|name| fleet.host.path(name));
        let tree = fleet.tool("one");
        let ok = |words: &[&str]| {
            let out = fleet.cloud(words);
            assert!(out.status.success(), "{out:?}");
        };
        ok(&["ship", &channel, &key, "tool", "v1", &tree, "says"]);
        ok(&["sign", &channel, &key, "tool"]);
        let head = root.join("made/channel/head.json");
        fs::rename(&head, root.join("old")).unwrap();
        ok(&["key", &next]);
        lose(&fleet);
        swap_ahead_of_read(&fleet, at);
        let out = fleet.cloud(&["rotate", &channel, &next, "--lost"]);
        let ours = !head.exists() || signed_by(&fleet, "next", &head);
        assert!(ours || !out.status.success(), "{at}: {out:?}");
        held += u32::from(!out.status.success());
    }
    assert!(held > 0);
}

/// Two files name one channel. Rejects a planned change of the key that no call finishes then.
#[test]
fn two_files_of_one_channel_get_the_new_key_in_one_call() {
    let (fleet, _) = limits::bucket(1000);
    let [channel, twin, key, next] =
        ["channel.json", "twin.json", "key", "next"].map(|name| fleet.host.path(name));
    fs::copy(&channel, &twin).unwrap();
    let tree = fleet.tool("one");
    let files = format!("{channel},{twin}");
    for words in [
        &["ship", &channel, &key, "tool", "v1", &tree, "says"][..],
        &["sign", &channel, &key, "tool"],
        &["key", &next],
        &["rotate", &files, &key, &next],
    ] {
        let out = fleet.cloud(words);
        assert!(out.status.success(), "{out:?}");
    }
    assert_eq!(
        json_at(Path::new(&channel))["key"],
        json_at(Path::new(&twin))["key"]
    );
}
