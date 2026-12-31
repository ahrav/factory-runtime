//! A way back keeps each file of the campaign with its permissions, the signed head keeps room for a stop and a freeze, and a
//! listing of the channel is read to its end or is an error.

use super::*;

impl Whole {
    fn file_mode(&self, path: &str) -> u32 {
        let seen = self.at(path).symlink_metadata().unwrap();
        seen.permissions().mode() & 0o7777
    }
}

/// Releases 2 to 4 take three files of the campaign in as they stand, change them, and turn one from a program to a text and
/// back. Rejects a way back that gives a file the permissions of the release.
#[test]
fn a_way_back_gives_a_file_its_former_permissions() {
    let modes = [("prog", 0o2744), ("page", 0o664), ("both", 0o604)];
    let now = |whole: &Whole| modes.map(|(path, _)| (path, whole.file_mode(path)));
    let made = |whole: &Whole, body: &str, program: bool| {
        let own = modes.map(|(path, _)| (path, body));
        let both = [("LEAD.md", "read this\n"), ("ops/tick", TICK)];
        let tree = whole.made(&[&both[..], &own].concat());
        let mode = if program { 0o755 } else { 0o644 };
        fs::set_permissions(tree.join("prog"), Permissions::from_mode(mode)).unwrap();
        tree
    };
    let stands = || {
        let whole = Whole::new();
        whole.with(&[]);
        whole.host.pass();
        whole.publish(&["sign", "camp"]);
        for (path, mode) in modes {
            fs::write(whole.at(path), "mine").unwrap();
            whole.close(path, mode);
        }
        whole.ship_tree(&made(&whole, "mine", true), &[]);
        assert!(whole.host.pass().contains("camp holds release 2\n"));
        assert_eq!(now(&whole), modes);
        whole
    };
    let whole = stands();
    let after = "[ \"$GENERATION\" -lt 3000 ] || { echo a bad page; exit 1; }";
    whole.test("after", after);
    whole.ship_tree(&made(&whole, "3", false), &[]);
    let said = whole.host.pass();
    assert!(said.contains("a bad page"), "{said}");
    assert_eq!((now(&whole), whole.read("prog")), (modes, "mine".into()));

    let whole = stands();
    for (body, program) in [("3", false), ("4", true)] {
        whole.ship_tree(&made(&whole, body, program), &[]);
        whole.host.pass();
        assert_eq!(whole.read("prog"), body);
    }
    for n in ["2", "3", "4"] {
        whole.publish(&["stop", "camp", n, "a doubt"]);
    }
    let said = whole.host.pass();
    for (path, _) in modes {
        assert_eq!(whole.read(path), "mine", "{said}");
    }
    assert_eq!(now(&whole), modes, "{said}");

    // Release 5 has the first bytes of a program again, and the way back still owes it its permissions.
    let whole = stands();
    for (body, program) in [("3", false), ("mine", true)] {
        whole.ship_tree(&made(&whole, body, program), &[]);
        whole.host.pass();
    }
    whole.with(&[]);
    let said = whole.host.pass();
    assert_eq!(
        (now(&whole), whole.read("prog")),
        (modes, "mine".into()),
        "{said}"
    );

    // The campaign changed who may write one since, and its word is the later one.
    let whole = stands();
    whole.ship_tree(&made(&whole, "3", false), &[]);
    whole.host.pass();
    whole.close("page", 0o644);
    for n in ["2", "3"] {
        whole.publish(&["stop", "camp", n, "a doubt"]);
    }
    whole.host.pass();
    assert_eq!(
        (whole.read("page").as_str(), whole.file_mode("page")),
        ("mine", 0o644)
    );

    let whole = stands();
    whole.host.top(&["leave", "whole", "camp"], 0);
    assert_eq!((now(&whole), whole.read("prog")), (modes, "mine".into()));
}

/// Rejects a status that counts the files that stay and does not name each one.
#[test]
fn a_status_names_every_file_that_a_way_back_left() {
    let whole = Whole::new();
    whole.with(&[]);
    whole.host.pass();
    let names: Vec<_> = (0..12).map(|n| format!("own/{n:02}")).collect();
    directory(whole.at("own")).unwrap();
    for name in &names {
        whole.has(name, "mine");
    }
    let files: Vec<_> = names.iter().map(|name| (name.as_str(), "mine")).collect();
    whole.with(&files);
    whole.host.pass();
    whole.with(&[]);
    let said = whole.host.pass();
    assert!(said.contains("It has 12 no more"), "{said}");
    for name in &names {
        assert!(
            said.contains(&format!("whole camp: stays with the campaign: {name}\n"))
                || said.ends_with(&format!("whole camp: stays with the campaign: {name}")),
            "{name}: {said}"
        );
        assert_eq!(whole.read(name), "mine");
    }
    let data: Value = serde_json::from_str(&whole.host.top(&["status", "--json"], 0)).unwrap();
    assert_eq!(data["directories"][0]["let_go"], json!(names));
    let sent = json_at(&whole.host.dir.join("channel/hosts/made-host.json"));
    assert!(sent["directories"][0].get("let_go").is_none());
}

/// The report of one more host, which has no kit and an earlier build. While it stands, no head goes past 65,536 bytes.
pub fn earlier(fleet: &Fleet) {
    let report = json!({"host": "earlier", "at": ago(1), "version": "0.3.49", "head": 1, "form": 1, "frozen": null,
        "lines": [], "faults": {}});
    let file = fleet.host.dir.join("channel/hosts/earlier.json");
    fs::write(file, report.to_string()).unwrap();
}

/// The present head with ROWS more kits, as an earlier build left them: each stands, or has a stop with the reason WHY behind
/// it, or has one on trial at forty hosts as well.
pub fn crowded(fleet: &Fleet, rows: usize, why: &str, trials: bool) -> Value {
    let mut own = body(&fleet.host.dir.join("channel/head.json"));
    let digest = "d".repeat(64);
    let hosts: Vec<_> = (0..40).map(|n| format!("host-{n:03}")).collect();
    for n in 0..rows {
        let mut row =
            json!({"stands": {"generation": 1, "digest": digest}, "staged": null, "back": null});
        if !why.is_empty() {
            row["back"] = json!({"generation": 3, "of": 2, "at": ago(5), "why": why});
        }
        if trials {
            row["staged"] = json!({"release": {"generation": 4, "digest": digest}, "hosts": hosts, "then": [["*"]],
                "since": ago(5), "uses": 5, "rest": 60});
        }
        own["kits"][format!("kit-{n:04}")] = row;
    }
    own["serial"] = (own["serial"].as_u64().unwrap() + 1).into();
    own
}

/// Lays OWN as the head and gives its length in the channel.
pub fn sealed(fleet: &Fleet, own: &Value) -> usize {
    sign_head(&fleet.host, own);
    length(fleet) as usize
}

fn length(fleet: &Fleet) -> u64 {
    let head = fleet.host.dir.join("channel/head.json");
    head.metadata().unwrap().len()
}

/// Rejects a `ship` that leaves no room for the stops and a freeze, one that uploads ahead of its refusal, a head that a host cannot read
/// behind the longest reasons, and a reason of more than 500 bytes.
#[test]
fn a_ship_keeps_room_for_the_longest_stop_of_each_trial_and_a_freeze() {
    let fleet = Fleet::new();
    earlier(&fleet);
    // Each quotation mark takes four bytes in the head, so 125 of them are the longest reason.
    let (long, whole) = ("\"".repeat(9000), "\"".repeat(125));
    fleet.ship(2, "h1 / *");
    fleet.publish("stop", &["tool", "2", &long]);
    fleet.publish("freeze", &[&long]);
    let head = body(&fleet.host.dir.join("channel/head.json"));
    assert_eq!(
        [&head["frozen"]["why"], &head["kits"]["tool"]["back"]["why"]],
        [&whole, &whole]
    );
    fleet.publish("lift", &[]);
    sign_head(&fleet.host, &crowded(&fleet, 330, "", false));
    let ship = |n: u32| {
        let tree = fleet.host.dir.join(format!("crowd-{n}"));
        script(&tree.join("bin/tool"), &format!("echo release {n}"));
        let words = [
            "tool",
            "v1",
            tree.to_str().unwrap(),
            "says",
            "--stages",
            "h1 / *",
        ];
        fleet.call("ship", &words)
    };
    let archives = || {
        fs::read_dir(fleet.host.dir.join("channel/tool/archives"))
            .unwrap()
            .count()
    };
    let mut shipped = 0;
    let said = loop {
        let before = archives();
        let out = ship(shipped + 4);
        if !out.status.success() {
            assert_eq!(archives(), before);
            break text(&out.stderr);
        }
        shipped += 1;
        assert!(shipped < 60, "no ship is refused");
    };
    assert!(shipped > 1, "{said}");
    assert!(
        said.contains("nothing is signed. The channel's head would have"),
        "{said}"
    );
    for n in 0..shipped {
        fleet.publish("stop", &["tool", &(n + 4).to_string(), &long]);
        assert!(length(&fleet) <= 65536);
    }
    fleet.publish("freeze", &[&long]);
    assert!(length(&fleet) <= 65536);
    let head = body(&fleet.host.dir.join("channel/head.json"));
    let row = &head["kits"]["tool"];
    let stops = row["stops"].as_array().unwrap().iter();
    let mut all = stops.chain([&row["back"], &head["frozen"]]);
    assert!(
        all.all(|stop| stop["why"].as_str().unwrap().len() >= 20),
        "{head}"
    );
    let said = fleet.pass(1);
    assert!(said.contains("the channel is frozen since"), "{said}");
}

/// A made channel with the length and the number of trials at which each release was refused on 31 December 2026: 100 kits, and 33 of them on
/// trial at 20 hosts each. Rejects a `ship` that keeps room for more of a reason than a full head has.
#[test]
fn a_head_with_33_trials_takes_the_next_release() {
    let fleet = Fleet::new();
    earlier(&fleet);
    let hosts: Vec<_> = (0..20).map(|n| format!("a-made-host-{n:03}")).collect();
    let mut own = body(&fleet.host.dir.join("channel/head.json"));
    for n in 0..100 {
        let named = |n: u32| json!({"generation": n, "digest": "d".repeat(64)});
        let mut row = json!({"stands": named(100)});
        if n < 33 {
            row["staged"] = json!({"release": named(104), "hosts": hosts, "then": [["*"]], "since": ago(5), "uses": 5, "rest": 60});
        }
        own["kits"][format!("made-kit-name-{n:03}")] = row;
    }
    own["serial"] = (own["serial"].as_u64().unwrap() + 1).into();
    let left = 34538 - sealed(&fleet, &own);
    own["kits"]["made-kit-name-000"]["staged"]["hosts"][0] =
        format!("a-made-host-000{}", "a".repeat(left)).into();
    assert_eq!(sealed(&fleet, &own), 34538);
    let before = room(&fleet);
    assert_eq!(
        [&before["bytes"], &before["limit"], &before["trials"]],
        [34538, 65536, 33]
    );
    let said = fleet.ship(2, "h1 / *");
    assert!(said.contains("release 2 on trial at h1"), "{said}");
    let now = room(&fleet);
    let takes = now["needs"].as_u64().unwrap() - before["needs"].as_u64().unwrap();
    assert!((200..400).contains(&takes), "{before} {now}");
    assert_eq!(now["trials"], 34);
}

/// Rejects a list that ends for want of a head, and one that says a room there.
#[test]
fn a_channel_without_a_head_has_no_room_in_the_list() {
    let host = Host::new();
    host.ship("echo release 1 \"$@\"");
    let said = host.ok(&["fleet", &host.path("channel.json"), "--json"]);
    let said: Value = serde_json::from_str(&said).unwrap();
    let channel = &said["channels"][0];
    assert!(
        channel["head"].is_null() && channel.get("room").is_some_and(Value::is_null),
        "{channel}"
    );
}

/// Gives each of KITS the release 1 of `tool` in the channel, so that a `stop` can sign it again.
fn stood(fleet: &Fleet, kits: &[String]) {
    let mut own = body(&fleet.host.dir.join("channel/tool/releases/1.json"));
    for kit in kits {
        directory(fleet.host.dir.join(format!("channel/{kit}/releases"))).unwrap();
        own["release"]["kit"] = kit.as_str().into();
        for name in ["releases/1", "latest"] {
            sign_at(&fleet.host, &format!("channel/{kit}/{name}.json"), &own);
        }
    }
}

/// What `fleet --json` says on the room of the head.
fn room(fleet: &Fleet) -> Value {
    let words = ["fleet", &fleet.host.path("channel.json"), "--json"];
    let said: Value = serde_json::from_str(&fleet.host.ok(&words)).unwrap();
    said["channels"][0]["room"].clone()
}

/// The bytes that are taken, which `advance` and `fleet` both say.
fn taken(fleet: &Fleet) -> usize {
    let needs = room(fleet)["needs"].as_u64().unwrap();
    let said = fleet.advance();
    assert!(
        said.contains(&format!("head room: {needs} of the 65536 bytes")),
        "{said}"
    );
    needs as usize
}

/// Each kit has a release that stands and one on trial at one host alone, which is the shortest trial, and no byte is left in the reserve. Rejects a head
/// in which a stop of one of them, the harm of what stands or the freeze of each kit has no room, and one that keeps fewer than 80 bytes of a reason.
#[test]
fn each_trial_of_a_full_head_can_be_stopped_and_each_kit_frozen() {
    let fleet = Fleet::new();
    earlier(&fleet);
    let digest =
        &body(&fleet.host.dir.join("channel/head.json"))["kits"]["tool"]["stands"]["digest"];
    let lay = |rows: usize, more: usize| {
        let mut own = body(&fleet.host.dir.join("channel/head.json"));
        let kits = own["kits"].as_object_mut().unwrap();
        kits.retain(|kit, _| kit == "tool");
        for n in 0..rows {
            let host = "h".repeat(if n == 0 { 1 + more } else { 1 });
            let trial = json!({"release": {"generation": 2, "digest": "d".repeat(64)}, "hosts": [host], "then": [],
                "since": ago(5), "uses": 5, "rest": 60});
            let row = json!({"stands": {"generation": 1, "digest": digest}, "staged": trial});
            kits.insert(format!("kit-{n:03}-{}", "a".repeat(80)), row);
        }
        own["serial"] = (own["serial"].as_u64().unwrap() + 1).into();
        sign_head(&fleet.host, &own);
        taken(&fleet)
    };
    let (some, more) = (lay(90, 0), lay(91, 0));
    let rows = 90 + (65536 - some) / (more - some);
    let left = 65536 - lay(rows, 0);
    assert_eq!(lay(rows, left), 65536);
    let ship = || {
        let tree = fleet.host.made("next", "echo release 2");
        fleet.call("ship", &["tool", "v1", &tree, "says", "--stages", "h1 / *"])
    };
    let out = ship();
    assert!(
        text(&out.stderr).contains("nothing is signed. The channel's head would have"),
        "{out:?}"
    );
    // The refusal has the numbers of the head with the new trial in it.
    assert_eq!(room(&fleet)["trials"], rows);
    let kits: Vec<_> = (0..rows)
        .map(|n| format!("kit-{n:03}-{}", "a".repeat(80)))
        .collect();
    stood(&fleet, &kits);
    let long = "it loses rows ".repeat(40);
    let stop = |kits: &[String]| {
        for kit in kits {
            fleet.publish("stop", &[kit, "2", &long]);
            assert!(length(&fleet) <= 65536, "{kit}");
        }
    };
    let (first, last) = kits.split_at(rows / 2);
    stop(first);
    let named: Vec<_> = [&long]
        .into_iter()
        .chain(&kits)
        .map(String::as_str)
        .collect();
    fleet.publish("freeze", &named);
    assert!(length(&fleet) <= 65536);
    stop(last);
    for kit in &kits {
        let out = fleet.call("stop", &[kit, "1", &long]);
        assert!(
            text(&out.stderr).contains("no new host takes it"),
            "{out:?}"
        );
        assert!(length(&fleet) <= 65536, "{kit}");
    }
    let head = body(&fleet.host.dir.join("channel/head.json"));
    assert_eq!(head["frozen"]["kits"].as_array().unwrap().len(), 2 * rows);
    let keeps = |stop: &Value| stop["why"].as_str().unwrap().len() >= 80;
    assert!(keeps(&head["frozen"]));
    for kit in &kits {
        let row = &head["kits"][kit];
        assert!(
            row["staged"].is_null() && row["back"]["of"] == 2 && keeps(&row["back"]),
            "{row}"
        );
    }
    assert!(fleet.pass(1).contains("the channel is frozen since"));
}

/// `advance` reports head usage in `49152..65536` and identifies hosts the trials are waiting for while `ship` can still put another release on trial.
#[test]
fn advance_says_that_the_room_of_the_head_ends_ahead_of_that() {
    let fleet = Fleet::new();
    earlier(&fleet);
    let quiet = fleet.advance();
    assert!(!quiet.contains("head room"), "{quiet}");
    let mut seen = None;
    for rows in (4..100).step_by(4) {
        sign_head(&fleet.host, &crowded(&fleet, rows, "", true));
        let said = fleet.advance();
        let line = said.lines().find(|line| line.contains(": head room: "));
        if let Some(line) = line {
            seen = Some((rows, line.to_owned()));
            break;
        }
    }
    let (rows, line) = seen.expect("no head is called full");
    let taken = line.split("head room: ").nth(1).unwrap().split(' ').next();
    let taken: u64 = taken.unwrap().parse().unwrap();
    assert!((49152..65536).contains(&taken), "{line}");
    let hosts =
        format!("The trials wait for host-000 ({rows} of them), host-001 ({rows} of them), ");
    assert!(
        line.contains(&format!("each of the {rows} releases on trial"))
            && line.contains(&hosts)
            && line.contains(" and 35 more hosts. The keeper of the channel makes room: "),
        "{line}"
    );
    let out = fleet.ship_text("#!/bin/sh\necho release 2\n", &["--stages", "h1 / *"]);
    assert!(out.contains("on trial at h1"), "{out}");
}

/// Each kit of a channel stands with no way back and a long name, and a `ship` has filled the head up to its bound. Rejects a head in which the
/// `stop` of one more of them has no room for its mark.
#[test]
fn a_head_that_a_ship_filled_has_room_for_a_harm_in_every_kit() {
    let fleet = Fleet::new();
    earlier(&fleet);
    let name = |n: usize| format!("kit-{n:03}-{}", "a".repeat(80));
    let ship = |n: usize| {
        let tree = fleet.host.dir.join("candidate");
        script(&tree.join("bin/tool"), "echo release 2");
        let out = fleet.call(
            "ship",
            &[
                "tool",
                "v1",
                tree.to_str().unwrap(),
                "says",
                "--stages",
                "h1",
            ],
        );
        (n, out.status.success())
    };
    let mut lay = None;
    for rows in (100..200).step_by(4) {
        let mut own = crowded(&fleet, rows, "", false);
        let kits = own["kits"].as_object_mut().unwrap();
        for n in 0..rows {
            let row = kits.remove(&format!("kit-{n:04}")).unwrap();
            kits.insert(name(n), row);
        }
        kits.retain(|kit, _| kit == "tool" || kit.len() > 40);
        kits["tool"] = json!({"stands": kits["tool"]["stands"]});
        sign_head(&fleet.host, &own);
        match ship(rows) {
            (_, true) => lay = Some(rows),
            _ => break,
        }
    }
    let rows = lay.expect("some head has room");
    assert!(rows < 196, "no ship is refused");
    let mut own = crowded(&fleet, 0, "", false);
    let kits = own["kits"].as_object_mut().unwrap();
    kits.retain(|kit, _| kit == "tool");
    kits["tool"] = json!({"stands": kits["tool"]["stands"]});
    for n in 0..rows {
        kits.insert(
            name(n),
            json!({"stands": {"generation": 1, "digest": "d".repeat(64)}}),
        );
    }
    sign_head(&fleet.host, &own);
    assert!(ship(rows).1);
    let long = "it loses rows ".repeat(30);
    for n in 0..rows {
        let out = fleet.call("stop", &[&name(n), "1", &long]);
        let said = text(&out.stderr);
        assert!(
            said.contains("no new host takes it, since the kit is frozen since"),
            "{n}: {said}"
        );
    }
    assert!(length(&fleet) <= 65536);
    let frozen = body(&fleet.host.dir.join("channel/head.json"))["frozen"].take();
    assert_eq!(frozen["kits"].as_array().unwrap().len(), 2 * rows);
    assert!(fleet.pass(1).contains("the channel is frozen since"));
}

/// Lays as many kits of WHOLE as the head has room for, one of them under a longer name, so that no byte is left.
fn fill(fleet: &Fleet, whole: &Value) {
    let mut own = whole.clone();
    let kits = own["kits"].as_object_mut().unwrap();
    kits.retain(|kit, _| kit == "tool");
    let mut left = 65536 - sealed(fleet, &own);
    for (kit, row) in whole["kits"].as_object().unwrap() {
        let mut next = own.clone();
        next["kits"][kit] = row.clone();
        let now = sealed(fleet, &next);
        if now > 65536 {
            break;
        }
        (own, left) = (next, 65536 - now);
    }
    let row = own["kits"].as_object_mut().unwrap().remove("kit-0000");
    own["kits"][format!("kit-0000{}", "a".repeat(left))] = row.unwrap();
    assert_eq!(sealed(fleet, &own), 65536);
}

/// The name of the key takes 73 bytes beside the signed text. Rejects an hourly signing that fails for want of that room, and a head
/// with room that does not name its key.
#[test]
fn the_name_of_the_key_gives_way_where_the_head_is_full() {
    let fleet = Fleet::new();
    earlier(&fleet);
    let head = fleet.host.dir.join("channel/head.json");
    assert_eq!(json_at(&head)["key"], fleet.old_key());
    let mut whole = crowded(&fleet, 600, "", false);
    // The publisher writes no empty field, so the next head has the length of this one.
    for row in whole["kits"].as_object_mut().unwrap().values_mut() {
        row.as_object_mut()
            .unwrap()
            .retain(|_, value| !value.is_null());
    }
    fill(&fleet, &whole);
    fleet.publish("sign", &[]);
    assert_eq!(length(&fleet), 65536);
    assert_eq!(json_at(&head).get("key"), None);
    assert!(!fleet.pass(1).contains("fault"));
}

/// An earlier build left a head of 65,536 bytes. Rejects a stop, a freeze and an hourly signing that fail for want of room,
/// with long reasons in the head, with none, and with short ones between long lists of hosts.
#[test]
fn a_stop_and_a_freeze_go_through_where_the_standing_head_has_no_room() {
    for (why, trials) in [
        ("", false),
        ("the first host lost its rows", false),
        ("x", true),
    ] {
        let fleet = Fleet::new();
        earlier(&fleet);
        fleet.ship(2, "h1 / *");
        fill(&fleet, &crowded(&fleet, 600, why, trials));
        fleet.publish("freeze", &["a bad week"]);
        fleet.publish("stop", &["tool", "2", "it loses rows"]);
        assert!(length(&fleet) <= 65536);
        let head = body(&fleet.host.dir.join("channel/head.json"));
        assert_eq!(head["frozen"]["kits"], json!(["*"]));
        assert_eq!(head["kits"]["tool"]["back"]["of"], 2);
        // Another channel compares these with the start of a trial, so each keeps its second.
        let backs = head["kits"].as_object().unwrap().values();
        let mut backs = backs.filter_map(|row| row["back"]["at"].as_str());
        assert!(backs.all(|at| at.len() >= "2026-12-26T12:00:05Z".len()));
        assert!(fleet.pass(1).contains("the channel is frozen since"));
        fleet.publish("lift", &[]);
        fleet.advance();
    }
}

/// A channel in a made bucket whose pages hold PAGE objects.
pub fn bucket(page: u32) -> (Fleet, PathBuf) {
    let fleet = Fleet { host: Host::bare() };
    let root = fleet.host.dir.join("s3");
    directory(root.join("made/channel/hosts")).unwrap();
    fs::write(root.join("page"), page.to_string()).unwrap();
    script(&fleet.host.dir.join("bin/aws"), AWS);
    change(&fleet.host.dir.join("channel.json"), |channel| {
        channel["source"] = "s3://made/channel".into()
    });
    (fleet, root)
}

impl Fleet {
    pub fn cloud(&self, words: &[&str]) -> Output {
        let path = format!(
            "{}:{}",
            self.host.path("bin"),
            std::env::var("PATH").unwrap()
        );
        let mut command = self.host.command();
        command
            .env("PATH", path)
            .env("MADE_S3", self.host.dir.join("s3"));
        command.env("MADE_HOLD", "none").env("MADE_RACE", "none");
        command.args(words).output().unwrap()
    }
}

/// Rejects a publisher that stops at 200 reports, one that reads the first page alone, and one that takes a listing which broke
/// off for the whole of it.
#[test]
fn every_report_is_read_over_all_pages_and_a_listing_that_breaks_off_is_an_error() {
    let (fleet, root) = bucket(100);
    let (channel, key) = (fleet.host.path("channel.json"), fleet.host.path("key"));
    let report =
        |n: u32| json!({"host": format!("made-{n:03}"), "at": ago(1), "lines": [], "key": "none"});
    let mut stands = 0;
    for count in [199, 200, 201, 350] {
        for n in stands..count {
            let file = root.join(format!("made/channel/hosts/made-{n:03}.json"));
            fs::write(file, report(n).to_string()).unwrap();
        }
        stands = count;
        let out = fleet.cloud(&["fleet", &channel]);
        assert!(out.status.success(), "{count}: {out:?}");
        let said = text(&out.stdout);
        let named = |n: u32| {
            said.lines()
                .filter(|l| l.starts_with(&format!("made-{n:03}: ")))
                .count()
        };
        assert!((0..count).all(|n| named(n) == 1), "{count}: {said}");
    }
    assert!(fleet.cloud(&["sign", &channel, &key]).status.success());
    let next = fleet.host.path("next");
    fleet.host.ok(&["key", &next]);
    for how in ["token", "count", "word", "page"] {
        fs::write(root.join("breaks"), how).unwrap();
        let out = fleet.cloud(&["fleet", &channel]);
        let said = text(&[out.stdout, out.stderr].concat());
        assert_eq!(out.status.code(), Some(1), "{how}: {said}");
        assert!(!said.contains("made-000: "), "{how}: {said}");
        let words = if how == "page" {
            "Timeout"
        } else {
            "broke off"
        };
        assert!(said.contains(words), "{how}: {said}");
        let out = fleet.cloud(&["forget", &channel, &key, "made-349", "gone"]);
        assert!(!out.status.success(), "{how}: {out:?}");
        let out = fleet.cloud(&["rotate", &channel, &key, &next]);
        assert!(!out.status.success(), "{how}: {out:?}");
    }
    fs::remove_file(root.join("breaks")).unwrap();
    let last = root.join("made/channel/hosts/made-349.json");
    change(&last, |last| last["at"] = ago(60).into());
    let out = fleet.cloud(&["forget", &channel, &key, "made-349", "gone"]);
    assert!(
        text(&out.stdout).contains("made-349 is forgotten"),
        "{out:?}"
    );
}

/// A release on trial at every host in a bucket with 201 reports. Rejects an `advance` that takes the hosts of a broken listing for
/// all hosts.
#[test]
fn a_release_moves_on_with_more_than_200_reports_and_stays_behind_a_broken_listing() {
    let (fleet, root) = bucket(100);
    let (channel, key) = (fleet.host.path("channel.json"), fleet.host.path("key"));
    let run = |words: &[&str]| {
        let out = fleet.cloud(words);
        assert!(out.status.success(), "{words:?}: {out:?}");
        text(&out.stdout)
    };
    let [one, two] =
        ["one", "two"].map(|name| fleet.host.made(name, &format!("echo release {name}")));
    run(&["ship", &channel, &key, "tool", "v1", &one, "says"]);
    run(&["sign", &channel, &key, "tool"]);
    let report = |n: u32, verdict: &str| {
        let trial = json!({"kit": "tool", "release": 2, "verdict": verdict, "why": "made"});
        let report = json!({"host": format!("made-{n:03}"), "at": ago(0), "head": 1, "form": 1, "frozen": null,
            "kits": ["tool"], "trials": [trial], "lines": [], "faults": {}});
        let file = root.join(format!("made/channel/hosts/made-{n:03}.json"));
        fs::write(file, report.to_string()).unwrap();
    };
    (0..201).for_each(|n| report(n, "passed"));
    // The last host alone still waits, and it stands on the last page.
    report(200, "waits");
    run(&[
        "ship",
        &channel,
        &key,
        "tool",
        "v1",
        &two,
        "says",
        "--stages",
        "made-000 / *",
    ]);
    assert!(run(&["advance", &channel, &key]).contains("goes on to *"));
    let said = run(&["advance", &channel, &key]);
    assert!(
        said.contains("waits at * made-000: made-200: made"),
        "{said}"
    );
    report(200, "passed");
    for how in ["token", "count", "word", "page"] {
        fs::write(root.join("breaks"), how).unwrap();
        let said = run(&["advance", &channel, &key]);
        assert!(
            said.contains("waits at") && !said.contains("stands"),
            "{how}: {said}"
        );
    }
    fs::remove_file(root.join("breaks")).unwrap();
    assert!(run(&["advance", &channel, &key]).contains("tool release 2 stands"));
}

/// Rejects a `sign` that names so many kits that no stop fits behind it.
#[test]
fn a_new_kit_enters_no_head_that_has_no_room_for_it() {
    let fleet = Fleet::new();
    earlier(&fleet);
    let mut full = crowded(&fleet, 480, "", false);
    for row in full["kits"].as_object_mut().unwrap().values_mut() {
        row.as_object_mut()
            .unwrap()
            .retain(|_, value| !value.is_null());
    }
    sign_head(&fleet.host, &full);
    let from = fleet.host.dir.join("channel/tool");
    let words = [
        "-r",
        from.to_str().unwrap(),
        &fleet.host.path("channel/late"),
    ];
    assert!(Command::new("cp").args(words).status().unwrap().success());
    for file in ["channel/late/latest.json", "channel/late/releases/1.json"] {
        let mut own = body(&fleet.host.dir.join(file));
        own["release"]["kit"] = "late".into();
        sign_at(&fleet.host, file, &own);
    }
    let out = fleet.call("sign", &["late"]);
    let said = text(&out.stderr);
    assert!(
        said.contains("late: nothing is signed. The channel's head would have"),
        "{said}"
    );
    // A ship of the tree that the channel has already adds the kit as well.
    let tree = fleet.host.dir.join("late");
    script(&tree.join("bin/tool"), "echo release 1 \"$@\"");
    fleet.host.mark(&tree);
    let words = [
        "late",
        "v1",
        tree.to_str().unwrap(),
        "says",
        "--stages",
        "h1",
    ];
    let said = text(&fleet.call("ship", &words).stderr);
    assert!(said.contains("late: nothing is signed"), "{said}");
    let (some, kits) = (full.clone(), full["kits"].as_object_mut().unwrap());
    kits.retain(|kit, _| kit.as_str() < "kit-0300");
    assert!(some["kits"].as_object().unwrap().len() > kits.len());
    kits.insert("tool".into(), some["kits"]["tool"].clone());
    sign_head(&fleet.host, &full);
    fleet.publish("sign", &["late"]);
}

/// Release 2 takes `kept` in as it stands and release 3 changes it.
fn changed_by_three() -> Whole {
    let whole = adopted();
    whole.host.pass();
    whole.with(&[("a", "3"), ("kept", "3")]);
    whole.host.pass();
    assert_eq!(whole.read("kept"), "3");
    whole
}

/// The campaign writes in `kept` and makes that its own revision. Rejects a store that gives the file an earlier text of the
/// campaign, with a stop, with a release that lacks the file, and with one that took the revision in first.
#[test]
fn a_revision_of_the_campaign_is_its_latest_text_of_a_file_that_stood_there() {
    for way in ["stop", "drop", "hold", "hold and change"] {
        let whole = changed_by_three();
        fs::write(whole.at("kept"), "edited").unwrap();
        let held = whole.revise();
        whole.host.pass();
        let both = [("LEAD.md", "read this\n"), ("ops/tick", TICK)];
        let mut said = String::new();
        match way {
            "stop" => {
                whole.publish(&["stop", "camp", "2", "a doubt"]);
                whole.publish(&["stop", "camp", "3", "a doubt"]);
            }
            "drop" => whole.with(&[("a", "4")]),
            _ => {
                whole.ship_on(
                    &[&both[..], &[("a", "4"), ("kept", "edited")]].concat(),
                    &[&held],
                );
                said += &whole.host.pass();
                assert_eq!(whole.read("kept"), "edited", "{said}");
                if way != "hold" {
                    whole.with(&[("a", "5"), ("kept", "5")]);
                    said += &whole.host.pass();
                    assert_eq!(whole.read("kept"), "5", "{said}");
                }
                whole.with(&[("a", "6")]);
            }
        }
        said += &whole.host.pass();
        assert_eq!(whole.read("kept"), "edited", "{way}: {said}");
        assert!(!said.contains("both changed"), "{way}: {said}");
    }
}

/// Release 4 lets go what release 3 has, with and without an edit of the campaign behind it. Rejects a stop that waits because
/// of a file which the stopped release lacks.
#[test]
fn a_stop_of_a_release_that_let_a_file_go_waits_for_no_hand() {
    for edited in [false, true] {
        let whole = changed_by_three();
        whole.with(&[("a", "4")]);
        whole.host.pass();
        assert_eq!(whole.read("kept"), "mine");
        if edited {
            fs::write(whole.at("kept"), "edited").unwrap();
        }
        whole.publish(&["stop", "camp", "4", "a doubt"]);
        let said = whole.host.pass();
        let kept = if edited { "edited" } else { "mine" };
        let now = [whole.read("a"), whole.read("kept")];
        assert_eq!(now, ["3", kept], "{said}");
        assert!(said.contains("changed by the campaign: kept"), "{said}");
    }
}

/// The campaign puts a file in the place of a directory that release 3 has and release 4 lacks. Rejects a stop of 4 that waits for it.
#[test]
fn a_stop_keeps_a_file_in_the_place_of_a_directory_that_the_stopped_release_lacks() {
    let whole = adopted();
    whole.host.pass();
    whole.with(&[("a", "3"), ("sub/file", "3")]);
    whole.host.pass();
    whole.with(&[("a", "4")]);
    whole.host.pass();
    assert_eq!(whole.read("a"), "4");
    fs::remove_dir(whole.at("sub")).unwrap();
    whole.has("sub", "mine");
    whole.publish(&["stop", "camp", "4", "a doubt"]);
    let said = whole.host.pass();
    assert_eq!(
        [whole.read("a"), whole.read("sub")],
        ["3", "mine"],
        "{said}"
    );
}

impl Whole {
    fn ship_prog(&self, body: &str, mode: u32) {
        let both = [("LEAD.md", "read this\n"), ("ops/tick", TICK)];
        let tree = self.made(&[&both[..], &[("prog", body)]].concat());
        fs::set_permissions(tree.join("prog"), Permissions::from_mode(mode)).unwrap();
        self.ship_tree(&tree, &[]);
        self.host.pass();
    }
}

/// Release 2 takes `prog` in at mode 744 and release 3 makes a text of it.
fn changed_program() -> Whole {
    let whole = Whole::new();
    whole.with(&[]);
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    whole.has("prog", "mine");
    whole.close("prog", 0o744);
    whole.ship_prog("mine", 0o755);
    whole.ship_prog("3", 0o644);
    whole
}

/// Release 3 makes a text of the program that release 2 took in at mode 744. Rejects a stop of 3 that gives the file another
/// mode than it had under release 2.
#[test]
fn a_stop_gives_a_file_the_permissions_that_it_had_under_the_release_before() {
    let whole = changed_program();
    assert_eq!(
        (whole.read("prog").as_str(), whole.file_mode("prog")),
        ("3", 0o644)
    );
    // Release 4 is the bytes of release 2 as a program again, whose mode a lay made.
    whole.ship_prog("mine", 0o755);
    assert_eq!(
        (whole.read("prog").as_str(), whole.file_mode("prog")),
        ("mine", 0o744)
    );
    for n in ["4", "3"] {
        whole.publish(&["stop", "camp", n, "a doubt"]);
        let said = whole.host.pass();
        let body = if n == "4" { "3" } else { "mine" };
        assert_eq!(whole.read("prog"), body, "{said}");
    }
    assert_eq!(whole.file_mode("prog"), 0o744);
}

/// Copies of former bytes by 0.3.9 stand under the sum of the path alone, at mode 600. Rejects a store that finds them no more, and
/// one that gives its own copies no such name for a way back to 0.3.9.
#[test]
fn a_former_file_that_the_build_before_kept_comes_back() {
    let whole = changed_by_three();
    let was = whole.host.dir.join("store/lays/whole.camp.was");
    let old = was.join(sum_of("kept"));
    assert_eq!(fs::read_to_string(&old).unwrap(), "mine");
    fs::remove_dir_all(&was).unwrap();
    directory(&was).unwrap();
    fs::write(&old, "mine").unwrap();
    fs::set_permissions(&old, Permissions::from_mode(0o600)).unwrap();
    whole.with(&[("a", "4")]);
    let said = whole.host.pass();
    assert_eq!(
        (whole.read("kept").as_str(), whole.file_mode("kept")),
        ("mine", 0o644),
        "{said}"
    );
    assert!(!old.exists());
}

/// Rejects a `leave` that drops the only copy of what the campaign had.
#[test]
fn a_leave_names_the_former_text_of_the_campaigns_files() {
    // Release 4 has the first text again, and the campaign edits it behind that.
    for edited in [false, true] {
        let whole = changed_by_three();
        if edited {
            whole.with(&[("a", "4"), ("kept", "mine")]);
            whole.host.pass();
            fs::write(whole.at("kept"), "edited").unwrap();
        }
        let said = whole.host.top(&["leave", "whole", "camp"], 0);
        assert_eq!(whole.read("kept"), if edited { "edited" } else { "3" });
        let place = said.split("Their former text lies in ").nth(1).unwrap();
        let place = Path::new(place.lines().next().unwrap());
        assert_eq!(
            fs::read_to_string(place.join("kept")).unwrap(),
            "mine",
            "{said}"
        );
    }
}

/// The campaign withholds two files behind a lay that changed them, in each way that it has. Rejects a `leave` whose archive has
/// the former text, and a `forget-paths` that leaves the store's own copy of it.
#[test]
fn a_leave_keeps_no_former_text_of_a_file_that_the_campaign_withholds() {
    let copies = |dir: &Path| {
        let found = Command::new("grep")
            .args(["-rl", "^mine"])
            .arg(dir)
            .output();
        text(&found.unwrap().stdout).lines().count()
    };
    for way in ["none", "taken out", "off its list", "closed"] {
        let whole = adopted();
        whole.close("deep", 0o755);
        whole.host.pass();
        whole.with(&[("a", "3"), ("kept", "3"), ("deep/also", "3")]);
        whole.host.pass();
        assert_eq!(whole.four(), ["3", "3", "3", "absent"]);
        let list = whole.host.dir.join("list");
        let was = whole.host.dir.join("store/lays/whole.camp.was");
        assert!(copies(&was) > 0);
        match way {
            "taken out" => {
                fs::write(&list, "kept\ndeep/also\n").unwrap();
                let words = ["forget-paths", "whole", "camp", list.to_str().unwrap()];
                let record = whole.host.dir.join("store/lays/whole.camp.json");
                let before = json_at(&record);
                let kept = whole.host.dir.join("kept.was");
                directory(&kept).unwrap();
                for copy in fs::read_dir(&was).unwrap().map(Result::unwrap) {
                    fs::copy(copy.path(), kept.join(copy.file_name())).unwrap();
                }
                whole.host.top(&words, 0);
                assert_eq!(copies(&was), 0);
                // A build before this one, or a kill, left the copies. The next look ends it.
                fs::remove_dir_all(&was).unwrap();
                fs::rename(&kept, &was).unwrap();
                change(&record, |held| held["was"] = before["was"].clone());
                change(&whole.host.dir.join("store/state.json"), |state| {
                    state["read_at"] = "2020-01-01T00:00:00.000Z".into()
                });
                whole.host.pass();
                assert_eq!(copies(&was), 0);
                assert_eq!(json_at(&record)["was"].get("kept"), None);
            }
            "off its list" => {
                fs::write(&list, "LEAD.md\nops/tick\na\n").unwrap();
                whole.renew(&[("open", "list".into())]);
            }
            "closed" => {
                whole.close("kept", 0o600);
                whole.close("deep", 0o700);
            }
            _ => {}
        }
        let said = whole.host.top(&["leave", "whole", "camp"], 0);
        let place = said.split("Their former text lies in ").nth(1);
        let place = place.map(|place| Path::new(place.lines().next().unwrap()));
        let kept = place.map_or(0, copies);
        assert_eq!(kept, if way == "none" { 2 } else { 0 }, "{way}: {said}");
        // `forget-paths` has deleted the text by its own word. The others go here, and the call names them.
        let named =
            said.contains("the store keeps no former text of these") && said.contains("kept");
        assert_eq!(
            named,
            ["off its list", "closed"].contains(&way),
            "{way}: {said}"
        );
        assert!(!was.exists());
    }
}

/// Releases 2 to 11 of eleven on trial are stopped. Rejects a host that stays with the last one while release 1 is on trial.
#[test]
fn a_stop_leads_to_the_release_that_is_still_on_trial_behind_ten_stops() {
    let whole = Whole::new();
    whole.publish(&["sign"]);
    for n in 1..=11 {
        whole.with(&[("a", &n.to_string())]);
        whole.host.pass();
    }
    for n in 2..=11 {
        whole.publish(&["stop", "camp", &n.to_string(), "a doubt"]);
    }
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1", "{said}");
}

/// The campaign gives a revision that lacks `kept` and lays no file. Rejects a store that drops the former text of a file which
/// still has the text of the kit.
#[test]
fn a_revision_that_lays_nothing_keeps_the_former_text_of_a_file_that_it_lacks() {
    let whole = changed_by_three();
    whole.renew(&[("revise_after_minutes", 30.into())]);
    fs::write(whole.at("a"), "mine").unwrap();
    let tree = whole.made(&[("LEAD.md", "read this\n"), ("ops/tick", TICK), ("a", "own")]);
    let words = ["revise", "whole", "camp", tree.to_str().unwrap()];
    whole.host.top(&words, 0);
    whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("kept")], ["mine", "3"]);
    let said = whole.host.top(&["leave", "whole", "camp"], 0);
    let place = said
        .split("Their former text lies in ")
        .nth(1)
        .expect(&said);
    let place = Path::new(place.lines().next().unwrap()).join("kept");
    assert_eq!(fs::read_to_string(place).unwrap(), "mine", "{said}");
}

/// Release 3 leaves `prog` out, so its lay changes the permissions of `prog` alone. Rejects a failed `after` that leaves those.
#[test]
fn a_failed_lay_takes_back_a_change_of_permissions_alone() {
    let whole = changed_program();
    whole.ship_prog("mine", 0o755);
    whole.close("prog", 0o755);
    whole.test(
        "after",
        "[ \"$GENERATION\" -lt 5000 ] || { echo a bad page; exit 1; }",
    );
    whole.with(&[("a", "5")]);
    let said = whole.host.pass();
    assert!(said.contains("a bad page"), "{said}");
    assert_eq!(
        (whole.read("prog"), whole.file_mode("prog")),
        ("mine".into(), 0o755)
    );
    whole.test("after", "exit 0");
    whole.with(&[("a", "6")]);
    let said = whole.host.pass();
    assert_eq!(
        (whole.read("prog"), whole.file_mode("prog")),
        ("mine".into(), 0o744),
        "{said}"
    );
}

/// The campaign gives `kept` its first text again, as a program. Rejects a store that drops the copy of the program with the
/// copy of the text, since both have one name.
#[test]
fn a_former_text_that_comes_back_as_a_program_keeps_its_copy() {
    let whole = changed_by_three();
    whole.has("kept", "mine");
    whole.close("kept", 0o755);
    let held = whole.revise();
    whole.host.pass();
    let files = [
        ("LEAD.md", "read this\n"),
        ("ops/tick", TICK),
        ("a", "4"),
        ("kept", "4"),
    ];
    whole.ship_on(&files, &[&held]);
    let said = whole.host.pass();
    assert_eq!(whole.read("kept"), "4", "{said}");
    whole.with(&[("a", "5")]);
    let said = whole.host.pass();
    assert_eq!(
        (whole.read("kept"), whole.file_mode("kept")),
        ("mine".into(), 0o755),
        "{said}"
    );
}
