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
    let modes = [("prog", 0o744), ("page", 0o664), ("both", 0o604)];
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

    // The campaign closed one to others since, and that word is a later one.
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
    for name in &names {
        whole.hand(name, "mine");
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

/// Release 2 changes `p/q` of the campaign and release 3 lets it go. The campaign then has a file `p`, which release 4 takes in
/// and release 5 changes. Rejects a store whose old copy of `p/q` stands in the way of the one of `p`, and the reverse.
#[test]
fn a_copy_of_former_bytes_holds_up_no_later_one() {
    let whole = Whole::new();
    let is = |path: &str, body: &str| {
        let said = whole.host.pass();
        assert_eq!(whole.read(path), body, "{said}");
    };
    whole.hand("p/q", "mine");
    whole.with(&[("p/q", "mine")]);
    whole.host.pass();
    whole.with(&[("p/q", "2")]);
    is("p/q", "2");
    whole.with(&[]);
    is("p/q", "mine");
    fs::remove_dir_all(whole.at("p")).unwrap();
    whole.hand("p", "a file");
    whole.with(&[("p", "a file")]);
    whole.host.pass();
    whole.with(&[("p", "5")]);
    is("p", "5");
    // A kill between the record and the removal of a copy leaves the copy there.
    whole.with(&[]);
    is("p", "a file");
    let was = whole.host.dir.join("store/lays/whole.camp.was");
    assert!(!was.join("p").exists());
    fs::create_dir_all(&was).unwrap();
    fs::write(was.join("p"), "left").unwrap();
    fs::remove_file(whole.at("p")).unwrap();
    whole.hand("p/q", "again");
    whole.with(&[("p/q", "again")]);
    whole.host.pass();
    whole.with(&[("p/q", "8")]);
    is("p/q", "8");
    whole.with(&[]);
    is("p/q", "again");
}

/// A kit that lays no file has the campaign's change in its trees alone. Rejects a way back that drops the change unseen.
#[test]
fn a_way_back_of_a_kit_without_a_directory_names_the_change_that_it_would_drop() {
    let host = Host::new();
    let made = |name: &str, word: &str, extra: Option<&str>| {
        let tree = host.dir.join(name);
        script(
            &tree.join("bin/tool"),
            &format!("echo release {word} \"$@\""),
        );
        if let Some(extra) = extra {
            fs::write(tree.join("extra"), extra).unwrap();
        }
        host.mark(&tree);
        tree.to_str().unwrap().to_owned()
    };
    let (channel, key) = (host.path("channel.json"), host.path("key"));
    let ship = |tree: &str| host.ok(&["ship", &channel, &key, "tool", "v1", tree, "says"]);
    ship(&made("one", "one", None));
    host.pass();
    host.ok(&["sign", &channel, &key, "tool"]);
    ship(&made("two", "two", Some("2")));
    host.pass();
    host.top(
        &["revise", "made", "tool", &made("own", "two", Some("mine"))],
        0,
    );
    host.ok(&["stop", &channel, &key, "tool", "2", "a doubt"]);
    let said = host.pass();
    assert!(said.contains("both changed extra"), "{said}");
    assert_eq!(host.start(), "release two x");
}

/// Eleven releases ran here one behind the other, and none stood. Each is stopped, the first one first. Rejects a store that
/// goes back to a stopped release because the head names that stop no more.
#[test]
fn a_stop_leads_to_no_release_whose_own_stop_the_head_has_dropped() {
    let whole = Whole::new();
    whole.publish(&["sign"]);
    for n in 1..=11 {
        whole.with(&[("a", &n.to_string())]);
        whole.host.pass();
    }
    assert_eq!(whole.read("a"), "11");
    for n in 1..=11 {
        whole.publish(&["stop", "camp", &n.to_string(), "a doubt"]);
    }
    let head = body(&whole.host.dir.join("channel/head.json"));
    let stops = head["kits"]["camp"]["stops"].as_array().unwrap().iter();
    assert!(stops.clone().all(|stop| stop["of"] != 1 && stop["of"] != 2));
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "11", "{said}");
    assert!(
        said.contains("Nothing that ran here stands behind it"),
        "{said}"
    );
}

/// Rejects a fleet that is silent where a release has passed its stage and no call moves it on, or a freeze holds it there.
#[test]
fn a_release_that_passed_and_stays_is_a_fault_in_the_fleet() {
    let fleet = Fleet::new();
    let head = fleet.host.dir.join("channel/head.json");
    fleet.ship(2, "h1 / *");
    fleet.pass(1);
    fleet.work(1, 5);
    fleet.pass(1);
    let says = |frozen: bool| {
        let mut own = body(&head);
        own["kits"]["tool"]["staged"]["since"] = ago(71).into();
        if frozen {
            own["frozen"] = json!({"kits": ["*"], "at": ago(90), "why": "a bad week"});
        }
        sign_head(&fleet.host, &own);
        late(&fleet.says()).join("\n")
    };
    assert!(says(false).contains("no `advance` has moved it on"));
    assert!(says(true).contains("it is frozen since"));
}

/// A head with ROWS kits, each with a release on trial.
fn crowded(fleet: &Fleet, rows: usize, why: &str) -> Value {
    let mut own = body(&fleet.host.dir.join("channel/head.json"));
    let digest = "d".repeat(64);
    for n in 0..rows {
        let mut row = json!({"stands": {"generation": 1, "digest": digest}});
        if !why.is_empty() {
            row["back"] = json!({"generation": 3, "of": 2, "at": ago(5), "why": why});
        } else {
            // A build ahead of 0.3.10 writes these two.
            (row["staged"], row["back"]) = (Value::Null, Value::Null);
        }
        own["kits"][format!("kit-{n:04}")] = row;
    }
    own["serial"] = (own["serial"].as_u64().unwrap() + 1).into();
    own
}

fn length(fleet: &Fleet) -> u64 {
    let head = fleet.host.dir.join("channel/head.json");
    head.metadata().unwrap().len()
}

/// Rejects a `ship` that leaves no room for the stops and a freeze, one that uploads ahead of its refusal, and a head that a
/// host cannot read behind the longest reasons.
#[test]
fn a_ship_keeps_room_for_the_longest_stop_of_each_trial_and_a_freeze() {
    let fleet = Fleet::new();
    sign_head(&fleet.host, &crowded(&fleet, 255, ""));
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
        let out = ship(shipped + 2);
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
    // Each quotation mark takes four bytes in the head, so 125 of them are the longest reason.
    let long = "\"".repeat(9000);
    for n in 0..shipped {
        fleet.publish("stop", &["tool", &(n + 2).to_string(), &long]);
        assert!(length(&fleet) <= 65536);
    }
    fleet.publish("freeze", &[&long]);
    assert!(length(&fleet) <= 65536);
    let head = body(&fleet.host.dir.join("channel/head.json"));
    let whole = "\"".repeat(125);
    assert_eq!(head["frozen"]["why"], whole);
    assert_eq!(head["kits"]["tool"]["back"]["why"], whole);
    let stops = head["kits"]["tool"]["stops"].as_array().unwrap().iter();
    assert!(stops.clone().all(|stop| stop["why"] == whole));
    let said = fleet.pass(1);
    assert!(said.contains("the channel is frozen since"), "{said}");
}

/// An earlier build left a head of 65,536 bytes, with reasons in it and without. Rejects a stop, a freeze and an hourly
/// signing that fail for want of room.
#[test]
fn a_stop_and_a_freeze_go_through_where_the_standing_head_has_no_room() {
    for why in ["", "the first host lost its rows"] {
        let fleet = Fleet::new();
        fleet.ship(2, "h1 / *");
        let sealed = |own: &Value| {
            sign_head(&fleet.host, own);
            length(&fleet)
        };
        let mut rows = 100;
        while sealed(&crowded(&fleet, rows, why)) < 65536 {
            sign_head(&fleet.host, &crowded(&fleet, 0, ""));
            rows += 1;
        }
        let mut own = crowded(&fleet, rows - 1, why);
        own["kits"]
            .as_object_mut()
            .unwrap()
            .remove(&format!("kit-{:04}", rows - 1));
        // A longer name fills what is left.
        let row = own["kits"]
            .as_object_mut()
            .unwrap()
            .remove("kit-0000")
            .unwrap();
        let left = 65536 - (sealed(&own) + 100);
        let mut pad = own.clone();
        pad["kits"][format!("kit-{}", "a".repeat(left as usize % 90))] = row;
        assert!(
            (65300..=65536).contains(&sealed(&pad)),
            "{}",
            length(&fleet)
        );
        fleet.publish("freeze", &["a bad week"]);
        assert!(length(&fleet) <= 65536);
        fleet.publish("stop", &["tool", "2", "it loses rows"]);
        assert!(length(&fleet) <= 65536);
        let head = body(&fleet.host.dir.join("channel/head.json"));
        assert_eq!(head["frozen"]["kits"], json!(["*"]));
        assert_eq!(head["kits"]["tool"]["back"]["of"], 2);
        assert!(fleet.pass(1).contains("the channel is frozen since"));
        fleet.publish("lift", &[]);
        fleet.advance();
    }
}

/// A channel in a made bucket whose pages hold PAGE objects.
fn bucket(page: u32) -> (Fleet, PathBuf) {
    let fleet = Fleet { host: Host::bare() };
    let root = fleet.host.dir.join("s3");
    fs::create_dir_all(root.join("made/channel/hosts")).unwrap();
    fs::write(root.join("page"), page.to_string()).unwrap();
    script(&fleet.host.dir.join("bin/aws"), AWS);
    change(&fleet.host.dir.join("channel.json"), |channel| {
        channel["source"] = "s3://made/channel".into()
    });
    (fleet, root)
}

impl Fleet {
    fn cloud(&self, words: &[&str]) -> Output {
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
    let mut full = crowded(&fleet, 480, "");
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
    let (some, kits) = (full.clone(), full["kits"].as_object_mut().unwrap());
    kits.retain(|kit, _| kit.as_str() < "kit-0300");
    assert!(some["kits"].as_object().unwrap().len() > kits.len());
    kits.insert("tool".into(), some["kits"]["tool"].clone());
    sign_head(&fleet.host, &full);
    fleet.publish("sign", &["late"]);
}
