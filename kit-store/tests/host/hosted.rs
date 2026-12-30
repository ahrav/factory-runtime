//! The cases that the hosted review of the class named, each behind its cure.

use super::edge::{said, words, One, BOTH, FIRST};
use super::looked::{lacks, passes};
use super::*;

fn running() -> Value {
    json!({"place": "running/v1", "build": "guard"})
}

fn with_receipts(own: One, way: One) -> Value {
    let mut all = said(own, way);
    all["running"] = running();
    all
}

impl Fleet {
    fn receipts(&self) -> PathBuf {
        let place = self.host.dir.join("running/v1");
        directory(&place).unwrap();
        place
    }

    fn two_stands(&self) {
        self.takes("tool", &said(BOTH, FIRST));
    }
}

/// The join no longer takes the release that has passed, or a byte of its tree changed, so the launcher starts nothing. Rejects a yes there.
#[test]
fn effective_says_no_where_the_launcher_gets_no_release() {
    for damaged in [false, true] {
        let fleet = Fleet::new();
        fleet.two_stands();
        let store = fleet.host.dir.join("store-1/store/c1.tool");
        assert_eq!(fleet.effective(1, &[]).0, 0);
        if damaged {
            let digest = fleet.row_of("tool")["stands"]["digest"].clone();
            let tree = store.join("releases").join(digest.as_str().unwrap());
            let file = tree.join("bin/tool");
            fs::set_permissions(&file, Permissions::from_mode(0o755)).unwrap();
        } else {
            let policy = store.join("subscriptions/c1/tool/policy.json");
            change(&policy, |policy| policy["contract"] = "v2".into());
        }
        assert_eq!(fleet.starts(1).status.code(), Some(127), "{damaged}");
        let (status, own) = fleet.effective(1, &[]);
        let why = own["why"].to_string();
        assert!(
            status == 1 && why.contains("no launcher starts a release, and release 2 is active: "),
            "{damaged}: {status} {own}"
        );
        assert!(
            own["selected"].is_null() && own["installed"][0]["ready"] == false,
            "{own}"
        );
        (1..=5).for_each(|n| fleet.reports(n));
        // Its pass laid the damaged tree anew, so the line on the next start names h1 too.
        let code = if damaged { 0 } else { 127 };
        assert_eq!(fleet.starts(1).status.code(), Some(code), "{damaged}");
        let said = fleet.says();
        assert!(
            said.contains("The next start gets it at h2, h3, h4, h5.") != damaged,
            "{damaged}: {said}"
        );
    }
}

/// The program that counts the work of the join prints no number, and the place of the receipts does not open. Rejects an answer that keeps work away for these,
/// since neither says what the next start gets, and one that takes them for nothing where a process is asked for.
#[test]
fn a_count_that_does_not_read_keeps_no_work_away() {
    let fleet = Fleet::new();
    fleet.takes("tool", &with_receipts(BOTH, FIRST));
    let laid = fleet.host.dir.join("store-1/joins/c1.tool.json");
    let own = fleet.host.path("store-1/checks/c1/tool/own/counts");
    script(Path::new(&own), "echo no number");
    change(&laid, |laid| laid["join"]["used"] = own.clone().into());
    let (status, seen) = fleet.effective(1, &[]);
    assert!(status == 0 && seen["used"] == "unknown", "{status} {seen}");
    assert!(!seen["beside"].as_array().unwrap().is_empty(), "{seen}");
    let place = fleet.receipts();
    fs::remove_dir(&place).unwrap();
    fs::write(&place, "x").unwrap();
    let (status, seen) = fleet.effective(1, &[]);
    let line = "the receipts in running/v1 do not read";
    assert!(
        status == 0 && seen["beside"].to_string().contains(line),
        "{status} {seen}"
    );
    assert_eq!(seen["loaded"], "unknown", "{seen}");
    let (status, seen) = fleet.effective(1, &["--pid", "1"]);
    assert!(
        status == 2 && seen["why"].to_string().contains(line),
        "{status} {seen}"
    );
}

/// The program of release 2 could not start, and the same process says that nothing did. Rejects a start of release 2 that has ended by that.
#[test]
fn a_start_whose_program_did_not_start_is_no_start_of_the_release() {
    let fleet = Fleet::new();
    fleet.two_stands();
    let digest = fleet.row_of("tool")["stands"]["digest"].clone();
    let uses = "store-1/store/c1.tool/subscriptions/c1/tool/uses.jsonl";
    let uses = fleet.host.dir.join(uses);
    let boot = fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap();
    let now = std::time::Instant::now();
    fleet.work(1, 1);
    assert_eq!(fleet.effective(1, &[]).1["ended"], 2, "{:?}", now.elapsed());
    let text = fs::read_to_string(&uses).unwrap();
    let last: Value = serde_json::from_str(text.lines().next_back().unwrap()).unwrap();
    let line = |fell: Value| {
        let mut own = last.clone();
        own["digest"] = digest.clone();
        own["start_ticks"] = 5.into();
        own["boot"] = boot.trim().into();
        if !fell.is_null() {
            (own["digest"], own["generation"]) = (Value::Null, Value::Null);
        }
        own["fallback"] = fell;
        own.to_string()
    };
    let both = [
        line(Value::Null),
        line("nothing started: bin/tool: no such file".into()),
    ];
    fs::write(&uses, both.join("\n") + "\n").unwrap();
    assert!(fleet.effective(1, &[]).1["ended"].is_null());
}

/// The program of release 2 could not start under its unit, and the unit ended with an error. Rejects a report that has this as failed work on release 2.
#[test]
fn a_unit_whose_program_did_not_start_did_no_work_on_the_release() {
    let fleet = Fleet::new();
    fleet.with_unit();
    fleet.desk_stands();
    let pass = || {
        change(&fleet.host.dir.join("store-1/state.json"), |state| {
            state["reported"] = Value::Null
        });
        fleet.under_units(&["pass"]);
    };
    pass();
    let mut own = said(BOTH, FIRST);
    own["targets"]["hosts"] = json!({"h1": ["c1"]});
    fleet.checked("channel", &fleet.component("desk", "2", &own).words());
    pass();
    fleet.checked("channel", &words(&fleet.act("desk", &[])));
    pass();
    let mut job = fleet.unit_starts().stdout(Stdio::null()).spawn().unwrap();
    job.wait().unwrap();
    let ended = format!("ExecMainPID={}\nResult=exit-code\n", job.id());
    fs::write(fleet.host.dir.join("ended"), ended).unwrap();
    let noted = || {
        let state = json_at(&fleet.host.dir.join("store-1/state.json"));
        state["known"]["c1/desk"]["jobs"]["made.service"].clone()
    };
    pass();
    assert_eq!(noted()["result"], "exit-code");
    let uses = "store-1/store/c1.desk/subscriptions/c1/desk/uses.jsonl";
    let uses = fleet.host.dir.join(uses);
    let mut text = fs::read_to_string(&uses).unwrap();
    let mut fell: Value = serde_json::from_str(text.lines().next_back().unwrap()).unwrap();
    assert!(fell["digest"].is_string(), "{fell}");
    (fell["digest"], fell["generation"]) = (Value::Null, Value::Null);
    fell["fallback"] = "nothing started: bin/tool: no such file".into();
    text += &format!("{fell}\n");
    fs::write(&uses, text).unwrap();
    change(&fleet.host.dir.join("store-1/state.json"), |state| {
        state["known"]["c1/desk"]["jobs"] = json!({});
    });
    pass();
    assert!(noted().is_null(), "{}", noted());
}

/// Ten thousand files are newer than the receipt of a process that lives. Rejects a report that has no process there and says nothing of it.
#[test]
fn a_look_that_ends_ahead_of_the_last_receipt_says_so() {
    let fleet = Fleet::new();
    fleet.takes("tool", &with_receipts(BOTH, FIRST));
    let place = fleet.receipts();
    let job = Command::new("sleep").arg("60").spawn().unwrap();
    let own = place.join("own.json");
    facts::receipt(&own, &job, "build 2");
    let at = std::time::SystemTime::now() - Duration::from_secs(300);
    fs::File::open(&own).unwrap().set_modified(at).unwrap();
    for n in 0..10_000 {
        fs::write(
            place.join(format!("{n}.json")),
            "{\"pid\": 1, \"start_ticks\": 1, \"guard\": \"x\"}",
        )
        .unwrap();
    }
    let (_, seen) = fleet.effective(1, &[]);
    assert!(
        seen["loaded"] == "unknown"
            && seen["beside"]
                .to_string()
                .contains("1 files are older than the 10000 newest ones"),
        "{seen}"
    );
    let mut job = job;
    job.kill().unwrap();
    job.wait().unwrap();
}

/// A tree was stopped as release 2 and is active as release 3. Rejects a process of it that counts as one of the stopped release.
#[test]
fn a_receipt_names_the_active_one_of_two_releases_with_one_tree() {
    let fleet = Fleet::new();
    let first = fleet.component("tool", "2", &with_receipts(BOTH, FIRST));
    fleet.checked("channel", &first.words());
    fleet.round();
    fleet.checked("channel", &words(&fleet.act("tool", &[])));
    fleet.round();
    passes(&fleet.stop("tool", "2"));
    fleet.round();
    let again = fleet.component("tool", "2", &with_receipts(BOTH, FIRST));
    let mut call = again.words();
    call[5] = first.words()[5];
    fleet.checked("channel", &call);
    fleet.round();
    fleet.checked("channel", &words(&fleet.act("tool", &[])));
    fleet.round();
    let n = fleet.row_of("tool")["stands"]["generation"].clone();
    assert!(n.as_u64() > Some(2), "{n}");
    let mut job = Command::new("sleep").arg("60").spawn().unwrap();
    facts::receipt(&fleet.receipts().join("a.json"), &job, "build 2");
    let (status, seen) = fleet.effective(1, &["--pid", &job.id().to_string()]);
    assert_eq!((status, &seen["loaded"][0]["release"]), (0, &n), "{seen}");
    job.kill().unwrap();
    job.wait().unwrap();
}

/// This host met forty later releases, which a `stop` ended each, and release 2 is active. Rejects a host that forgets the words of release 2.
#[test]
fn the_words_of_the_active_release_outlive_forty_later_ones() {
    let fleet = Fleet::new();
    fleet.two_stands();
    let state = fleet.host.dir.join("store-1/state.json");
    change(&state, |state| {
        let briefs = state["known"]["c1/tool"]["briefs"].as_object_mut().unwrap();
        for n in 3..43 {
            let mut one = briefs["2"].clone();
            (one["build"], one["manifest"]) = (format!("build {n}").into(), Value::Null);
            briefs.insert(n.to_string(), one);
        }
    });
    fleet.pass(1);
    fleet.pass(1);
    let own = fleet.effective(1, &[]).1["published"]["active"].clone();
    assert_eq!(
        (&own["release"], &own["build"]),
        (&json!(2), &json!("build 2")),
        "{own}"
    );
    let kept = json_at(&state)["known"]["c1/tool"]["briefs"].take();
    assert_eq!(kept.as_object().unwrap().len(), 32, "{kept}");
}

/// The publisher stands in the directory of its key and names it by the bare word. Rejects an activation that leaves out a channel with the kit then.
#[test]
fn a_key_by_a_bare_name_has_its_copies_beside_it() {
    let (fleet, _) = edge::both_channels_have_it();
    let file = fleet.host.path("other.json");
    let mut call = fleet.as_session(
        "the author",
        &["activate", &file, "key", "tool", "2", "a cure"],
    );
    let out = call.current_dir(&fleet.host.dir).output().unwrap();
    lacks(&out, "has tool too, and this call leaves it out");
}

/// A `stop` of release 2 comes while the same `activate` runs again and waits for the turn of the key. Rejects a call that lays the stopped release as the newest one.
#[test]
fn an_activation_made_again_reads_the_head_behind_its_turn() {
    let fleet = Fleet::new();
    fleet.sends("tool", &said(BOTH, FIRST));
    fleet.round();
    let act = fleet.act("tool", &[]);
    let passed = fleet.pass_of(&fleet.asks("channel", &words(&act)));
    passes(&fleet.again(&words(&act), &passed));
    let head = fleet.host.dir.join("channel/head.json");
    let active = fs::read(&head).unwrap();
    passes(&fleet.stop("tool", "2"));
    let stopped = fs::read(&head).unwrap();
    fs::write(&head, active).unwrap();
    fleet.never_read("channel");
    let newest = fleet.latest();
    let key = fs::File::open(fleet.host.dir.join("key")).unwrap();
    key.lock().unwrap();
    let out = std::thread::scope(|scope| {
        let again = scope.spawn(|| fleet.again(&words(&act), &passed));
        std::thread::sleep(Duration::from_millis(1500));
        fs::write(&head, &stopped).unwrap();
        key.unlock().unwrap();
        again.join().unwrap()
    });
    lacks(&out, "another call ended release 2 meanwhile");
    assert_eq!(fleet.latest(), newest);
}

/// The first channel has the kit and no head, so its hosts take the newest release there. Rejects an activation that meets nobody in it.
#[test]
fn a_channel_with_the_kit_and_without_a_head_is_no_empty_one() {
    let (fleet, _) = edge::both_channels_have_it();
    fs::remove_file(fleet.host.dir.join("channel/head.json")).unwrap();
    fleet.never_read("channel");
    let [file, other, key] =
        ["channel.json", "other.json", "key"].map(|name| fleet.host.path(name));
    let files = [&*other, &*file].join(",");
    let out = fleet.author(&["activate", &files, &key, "tool", "2", "a cure"]);
    lacks(
        &out,
        "has tool and no head, so nothing says which messages it hears there",
    );
}

/// A launcher does not open while the pass closes the others. Rejects a store that takes it for one that somebody changed and leaves it open for good.
#[test]
fn a_launcher_that_did_not_open_is_closed_by_a_later_pass() {
    let fleet = Fleet::new();
    let open = fs::read(fleet.launcher(1)).unwrap();
    fleet.sends("tool", &said(BOTH, FIRST));
    fleet.round();
    fs::set_permissions(fleet.launcher(1), Permissions::from_mode(0o000)).unwrap();
    fleet.checked("channel", &words(&fleet.act("tool", &[])));
    fleet.pass(1);
    fs::set_permissions(fleet.launcher(1), Permissions::from_mode(0o755)).unwrap();
    assert_eq!(fs::read(fleet.launcher(1)).unwrap(), open);
    fleet.pass(1);
    assert_ne!(fs::read(fleet.launcher(1)).unwrap(), open);
    assert_eq!(fleet.effective(1, &[]).0, 0);
}

/// A `withdraw` takes the tree out while the call packs it. Rejects a release that brings it back.
#[test]
fn a_tree_that_was_withdrawn_in_the_middle_of_a_ship_stays_out() {
    let fleet = Fleet::new();
    let made = fleet.component("tool", "2", &said(BOTH, FIRST));
    let call = made.words();
    let own = |words: &[&str]| {
        words
            .iter()
            .map(|word| (*word).to_owned())
            .collect::<Vec<_>>()
    };
    let first = own(&[&call[..8], &["--stages", "h1 / *"]].concat());
    let [stop, gone] = [
        ["stop", call[1], call[2], "tool", "2", "a slip"],
        ["withdraw", call[1], call[2], "tool", "2", "a private word"],
    ];
    passes(&fleet.author(&call_of(&first)));
    passes(&fleet.author(&stop));
    let act = fleet.asks("channel", &call);
    let passed = fleet.pass_of(&act);
    let withdrawal = own(&gone);
    let asked = fleet.asks("channel", &gone);
    let withdrawal: Vec<_> = withdrawal
        .into_iter()
        .chain(fleet.pass_of(&asked))
        .collect();
    let between = fleet.in_between(&[withdrawal]);
    let out = fleet.again(&call, &passed);
    let done = fs::read_to_string(&between).unwrap();
    assert!(done.contains("release 2 is withdrawn"), "{done}");
    lacks(&out, "was withdrawn at ");
    assert!(fleet.row_of("tool")["direct"].is_null());
}

fn call_of(all: &[String]) -> Vec<&str> {
    all.iter().map(String::as_str).collect()
}

/// A store of release 18 reports while the call packs its tree. Rejects a head that this store refuses as a whole.
#[test]
fn a_store_that_reports_in_the_middle_of_a_ship_is_heard() {
    let fleet = Fleet::new();
    let made = fleet.component("tool", "2", &said(BOTH, FIRST));
    let call = made.words();
    fleet.round();
    let passed = fleet.pass_of(&fleet.asks("channel", &call));
    let report = fleet.host.dir.join("channel/hosts/h4.json");
    let kept = fs::read(&report).unwrap();
    change(&report, |report| {
        for name in ["form", "communication"] {
            report.as_object_mut().unwrap().remove(name);
        }
    });
    let old = fleet.host.path("old.json");
    fs::copy(&report, &old).unwrap();
    fs::write(&report, kept).unwrap();
    let tar = fleet.host.dir.join("bin/tar");
    directory(tar.parent().unwrap()).unwrap();
    let text = format!(
        "PATH=${{PATH#*:}}; rm \"$0\"; cp '{old}' '{}'; exec tar \"$@\"",
        report.display()
    );
    script(&tar, &text);
    let out = fleet.again(&call, &passed);
    lacks(
        &out,
        "h4 would refuse the whole head with a direct release in it",
    );
    assert!(fleet.row_of("tool")["direct"].is_null());
}

/// Two spellings of one place would hide that two components have one file. Rejects each one but the plain form.
#[test]
fn a_manifest_names_each_path_in_its_plain_form() {
    let fleet = Fleet::new();
    for place in [
        "./client",
        "client/./bin",
        "client//bin",
        "client/../client",
        "//client",
    ] {
        let mut own = said(BOTH, FIRST);
        own["place"] = place.into();
        let out = fleet.author(&fleet.component("tool", "2", &own).words());
        lacks(
            &out,
            &format!("it names the path {place}. Write it without empty parts"),
        );
        let mut own = said(BOTH, FIRST);
        own["launchers"] = json!([place]);
        let out = fleet.author(&fleet.component("tool", "2", &own).words());
        lacks(
            &out,
            &format!("it names the path {place}. Write it without empty parts"),
        );
    }
    let mut own = said(BOTH, FIRST);
    own["launchers"] = json!(["bin/start/"]);
    let out = fleet.author(&fleet.component("tool", "2", &own).words());
    lacks(&out, "it names the path bin/start/. Write it");
    let mut own = said(BOTH, FIRST);
    own["place"] = "client/bin/".into();
    fleet.asks("channel", &fleet.component("tool", "2", &own).words());
}

/// A hand froze desk for a week, and another one freezes tool. Rejects a freeze that forgets why and since when desk stands under it.
#[test]
fn a_freeze_of_one_kit_keeps_the_words_on_another_one() {
    let fleet = Fleet::new();
    fleet.desks();
    fleet.publish("freeze", &["the exam week", "desk"]);
    let at = body(&fleet.host.dir.join("channel/head.json"))["frozen"]["at"].clone();
    fleet.publish("freeze", &["it loses rows", "tool"]);
    let frozen = body(&fleet.host.dir.join("channel/head.json"))["frozen"].take();
    let why = frozen["why"].as_str().unwrap();
    let line = format!("desk since {}: the exam week", at.as_str().unwrap());
    assert!(
        why.contains(&line) && why.contains("it loses rows"),
        "{frozen}"
    );
}

/// Host 3 keeps a stopped release, and the record of its join does not read any more. Rejects an `advance` that names nobody there.
#[test]
fn a_campaign_whose_join_does_not_read_still_keeps_a_stopped_release() {
    let fleet = Fleet::new();
    fleet.ship(2, "*");
    fleet.settle();
    fleet.held(3);
    fleet.reports(3);
    fleet.publish("stop", &["tool", "2", "it loses rows"]);
    std::thread::sleep(Duration::from_millis(1100));
    for n in 1..=5 {
        fleet.reports(n);
    }
    assert!(fleet.advance().contains("h3: c3/tool keeps release 2"));
    let report = fleet.host.dir.join("channel/hosts/h3.json");
    change(&report, |report| {
        report["faults"]["joins"] = json!([ago(1), "c3.tool.json: EOF"]);
        for name in ["campaigns", "directories", "components"] {
            report[name] = json!([]);
        }
        report["at"] = ago(0).trim().into();
    });
    let said = fleet.advance();
    assert!(
        said.contains("h3: c3/tool keeps release 2")
            && said.contains("It stays there: a record of a join there does not read"),
        "{said}"
    );
}

/// A hand wrote that release 1 stood ahead of release 3, and release 1 lost its tree. Rejects a publisher that takes no other word on release 3, although release 2 is
/// sound.
#[test]
fn a_word_by_a_hand_gives_way_to_another_one() {
    let fleet = Fleet::new();
    for n in [2, 3] {
        fleet.ship(n, "*");
        fleet.settle();
    }
    fs::remove_dir_all(fleet.host.dir.join("channel/tool/stood")).unwrap();
    passes(&fleet.call("way-back", &["the log of advance", "tool=1"]));
    let [channel, key] = ["channel.json", "key"].map(|name| fleet.host.path(name));
    fleet.checked(
        "channel",
        &["withdraw", &channel, &key, "tool", "1", "a private word"],
    );
    passes(&fleet.call("way-back", &["the log of advance", "tool=2"]));
    passes(&fleet.call("stop", &["tool", "3", "it loses rows"]));
    assert_eq!(fleet.row("channel", "tool")["stands"]["generation"], 2);
}

/// Another call takes the number for the same tree with a further check while this one packs, and is cut off ahead of the head. Rejects a manifest whose checks are not
/// those of the release under its number.
#[test]
fn a_number_that_another_call_took_with_other_checks_is_not_this_release() {
    let fleet = Fleet::new();
    let made = fleet.component("tool", "2", &said(BOTH, FIRST));
    let call = made.words();
    let act = fleet.asks("channel", &call);
    let passed = fleet.pass_of(&act);
    let one = body(&fleet.host.dir.join("channel/tool/releases/1.json"));
    let digest = act
        .lines()
        .find_map(|line| line.strip_prefix("the tree "))
        .unwrap();
    let mut two = one.clone();
    two["release"]["generation"] = 2.into();
    two["release"]["digest"] = digest.into();
    two["release"]["checks"] = json!(["says", "reads"]);
    two["from"] = "a cure".into();
    sign_at(&fleet.host, "two.json", &two);
    let tar = fleet.host.dir.join("bin/tar");
    directory(tar.parent().unwrap()).unwrap();
    let place = fleet.host.path("channel/tool/releases/2.json");
    let text = format!(
        "PATH=${{PATH#*:}}; rm \"$0\"; cp '{}' '{place}'; exec tar \"$@\"",
        fleet.host.path("two.json")
    );
    script(&tar, &text);
    let out = fleet.again(&call, &passed);
    lacks(
        &out,
        "another call took the number 2 meanwhile. Run this one again",
    );
    assert!(fleet.row_of("tool")["direct"].is_null());
    fleet.checked("channel", &call);
}

/// A call was cut off behind its record, and the next one packs the same tree with another mode of a file. Rejects a refusal for the other archive, which comes at each try.
#[test]
fn a_ship_that_was_cut_off_goes_on_with_the_archive_of_its_record() {
    let fleet = Fleet::new();
    let made = fleet.component("tool", "2", &said(BOTH, FIRST));
    let call = made.words();
    let head = fleet.host.dir.join("channel/head.json");
    let before = fs::read(&head).unwrap();
    fleet.checked("channel", &call);
    fs::write(&head, before).unwrap();
    fleet.never_read("channel");
    let record = fleet.host.dir.join("channel/tool/releases/2.json");
    let first = fs::read(&record).unwrap();
    let file = Path::new(call[5]).join("bin/tool");
    fs::set_permissions(&file, Permissions::from_mode(0o775)).unwrap();
    fleet.checked("channel", &call);
    assert_eq!(fs::read(&record).unwrap(), first);
    let archives = fs::read_dir(fleet.host.dir.join("channel/tool/archives"));
    assert_eq!(archives.unwrap().count(), 2);
    fleet.round();
    let own = &json_at(&fleet.host.dir.join("store-1/state.json"))["installed"]["c1/tool"];
    assert_eq!(own["ready"], json!(true), "{own}");
}
