//! A host's report that does not read holds up the kits of that host alone. The last whole report of each host says which ones it has.

use super::*;
use std::os::unix::fs::MetadataExt;

/// `page` has a campaign at h1 and one at h2, and `tool` one at h1 and one at h3. Release 1 of both stands.
fn two_kits() -> Fleet {
    let fleet = pages(&[&["one"], &["two"], &[]]);
    fleet.add(1, "channel.json");
    fleet.add(3, "channel.json");
    let to = ["--urgent", "the first one"];
    assert!(fleet.ship_page("one", &to).status.success());
    fleet.ship(1, "*");
    fleet.host.ok(&[
        "sign",
        &fleet.host.path("channel.json"),
        &fleet.host.path("key"),
        "page",
        "tool",
    ]);
    all(&fleet, &[1, 2, 3]);
    for _ in 0..2 {
        fleet.advance();
        all(&fleet, &[1, 2, 3]);
    }
    let head = body(&fleet.host.dir.join("channel/head.json"));
    for kit in ["page", "tool"] {
        assert_eq!(head["kits"][kit]["stands"]["generation"], 1, "{head}");
        assert!(head["kits"][kit]["staged"].is_null(), "{head}");
    }
    fleet
}

/// Lets each trial at the HOSTS end well.
fn all(fleet: &Fleet, hosts: &[u32]) {
    for n in hosts {
        fleet.pass(*n);
        if fleet.host.dir.join(format!("work-{n}/tool")).exists() {
            fleet.work(*n, 5);
        }
        fleet.age(*n, 90);
        fleet.pass(*n);
    }
}

fn report(fleet: &Fleet, host: &str) -> PathBuf {
    fleet.host.dir.join(format!("channel/hosts/{host}.json"))
}

fn staged(fleet: &Fleet) {
    let to = ["--stages", "h1 / *", "--rest", "1"];
    let out = fleet.ship_page("two", &to);
    assert!(out.status.success(), "{out:?}");
    fleet.ship(2, "h1 / *");
}

/// Rejects a publisher where one such report holds up every kit, one where it holds up nothing, and one where it holds a stage that its
/// host is not of.
#[test]
fn a_report_that_does_not_read_holds_up_the_kits_of_its_host_alone() {
    let fleet = two_kits();
    let lost = report(&fleet, "h3");
    let whole = fs::read(&lost).unwrap();
    fs::write(&lost, "{").unwrap();
    staged(&fleet);
    all(&fleet, &[1]);
    let said = fleet.advance();
    for kit in ["page", "tool"] {
        let on = format!("{kit} release 2 goes on to *");
        assert!(said.contains(&on), "{said}");
    }
    assert!(
        said.contains("h3: its report does not read: hosts/h3.json"),
        "{said}"
    );
    assert!(said.contains("Its last whole report is of 20"), "{said}");
    all(&fleet, &[1, 2]);
    let said = fleet.advance();
    assert!(said.contains("page release 2 stands"), "{said}");
    let waits = "tool release 2 waits at * h1: h3: its report does not read: hosts/h3.json";
    assert!(said.contains(waits), "{said}");
    // `fleet` has no key and says the same.
    let said = fleet.says();
    assert!(
        said.contains("it waits for h3: its report does not read"),
        "{said}"
    );
    assert!(
        said.contains("\nh3: its report does not read: hosts/h3.json"),
        "{said}"
    );
    assert!(said.contains(". The last whole one is of 20"), "{said}");
    fs::write(&lost, whole).unwrap();
    all(&fleet, &[3]);
    let said = fleet.advance();
    assert!(said.contains("tool release 2 stands"), "{said}");
    assert!(!said.contains("does not read"), "{said}");
}

/// Rejects a publisher that goes on where a stage names the host whose report does not read, and one that calls it unknown.
#[test]
fn a_stage_that_names_the_host_of_such_a_report_waits_for_it() {
    let fleet = two_kits();
    let lost = report(&fleet, "h3");
    let whole = fs::read(&lost).unwrap();
    fs::write(&lost, "{").unwrap();
    let said = fleet.ship(2, "h3 / *");
    assert!(said.contains("tool release 2 on trial at h3"), "{said}");
    let waits = "tool release 2 waits at h3: h3: its report does not read";
    assert!(fleet.advance().contains(waits));
    fs::write(&lost, whole).unwrap();
    all(&fleet, &[3]);
    assert!(fleet.advance().contains("tool release 2 goes on to *"));
    // The host counts among those that need a stage, and one that was never read can be named too.
    fs::write(&lost, "{").unwrap();
    let words = ["tool", "v1", &fleet.tool("three"), "says"];
    let out = fleet.call("ship", &words);
    let said = text(&out.stderr);
    assert!(
        said.contains("tool runs on h1, h3. Name its stages"),
        "{said}"
    );
    fs::write(report(&fleet, "new"), "{").unwrap();
    let said = fleet.publish("ship", &[&words[..], &["--stages", "new / *"]].concat());
    assert!(said.contains("tool release 3 on trial at new"), "{said}");
    let said = fleet.advance();
    assert!(
        said.contains("tool release 3 waits at new: new: its report does not read"),
        "{said}"
    );
}

/// Rejects a publisher where a new host whose first report does not read holds up every kit.
#[test]
fn a_host_that_was_never_read_holds_up_no_kit_and_is_named() {
    let fleet = two_kits();
    fs::write(report(&fleet, "new"), "{").unwrap();
    // Without `--rest` the head still gets the hour.
    let out = fleet.ship_page("two", &["--stages", "h1 / *"]);
    assert!(out.status.success(), "{out:?}");
    let head = body(&fleet.host.dir.join("channel/head.json"));
    assert_eq!(head["kits"]["page"]["staged"]["rest"], 60, "{head}");
    all(&fleet, &[1]);
    let said = fleet.advance();
    assert!(said.contains("page release 2 goes on to *"), "{said}");
    assert!(
        said.contains("new: its report does not read: hosts/new.json")
            && said.contains("No whole report of it was read"),
        "{said}"
    );
    all(&fleet, &[1, 2]);
    assert!(fleet.advance().contains("page release 2 stands"));
}

/// The record of a join at h3 does not read. Rejects a publisher where that holds up a kit that h3 never had, and one that lets a kit go
/// where nothing says which ones h3 has.
#[test]
fn a_join_that_does_not_read_holds_up_the_kits_that_its_host_had() {
    let fleet = two_kits();
    let path = report(&fleet, "h3");
    let whole = fs::read(&path).unwrap();
    let kept = fleet.host.dir.join("channel.json.reports");
    let broken = || {
        change(&path, |report| {
            report["faults"]["joins"] = json!([ago(1), "c3.json: EOF"]);
            report["at"] = ago(0).into();
        });
    };
    staged(&fleet);
    all(&fleet, &[1]);
    fleet.advance();
    all(&fleet, &[1, 2]);
    fs::remove_file(kept.join("h3.json")).unwrap();
    broken();
    let said = fleet.advance();
    let waits = |kit: &str| {
        format!("{kit} release 2 waits at * h1: h3: the record of a join does not read: c3.json")
    };
    assert!(said.contains(&waits("page")), "{said}");
    assert!(said.contains(&waits("tool")), "{said}");
    // It holds them at the next call too, and where the whole report does not read then.
    fs::write(&path, "{").unwrap();
    let said = fleet.advance();
    for kit in ["page", "tool"] {
        let waits = format!("{kit} release 2 waits at * h1: h3: its report does not read");
        assert!(said.contains(&waits), "{said}");
    }
    assert!(
        said.contains("No earlier report of it is kept here, so a release of any kit waits"),
        "{said}"
    );
    fs::write(&path, whole).unwrap();
    // This look keeps the whole report of h3. The page then stands by it, so hold it back by h2.
    let other = fs::read(report(&fleet, "h2")).unwrap();
    change(&report(&fleet, "h2"), |report| report["trials"] = json!([]));
    assert!(fleet
        .advance()
        .contains("page release 2 waits at * h1: h2: no word"));
    fs::write(report(&fleet, "h2"), other).unwrap();
    broken();
    let said = fleet.advance();
    assert!(said.contains("page release 2 stands"), "{said}");
    assert!(said.contains(&waits("tool")), "{said}");
}

/// The first call of this build has no copies, and h3 does not read. Rejects a publisher that takes h3 for a new host then or at a later
/// call, so that `tool` stands without its word.
#[test]
fn a_host_that_the_first_look_could_not_read_holds_up_every_kit() {
    let fleet = two_kits();
    let kept = fleet.host.dir.join("channel.json.reports");
    let path = report(&fleet, "h3");
    let whole = fs::read(&path).unwrap();
    staged(&fleet);
    all(&fleet, &[1]);
    fs::remove_dir_all(&kept).unwrap();
    fs::write(&path, "{").unwrap();
    fleet.advance();
    all(&fleet, &[1, 2]);
    for _ in 0..2 {
        let said = fleet.advance();
        for kit in ["page", "tool"] {
            let waits = format!("{kit} release 2 waits at * h1: h3: its report does not read");
            assert!(said.contains(&waits), "{said}");
        }
    }
    // A `ship` with no stages counts it too, and the hour stays out of the head.
    let out = fleet.call("ship", &["tool", "v1", &fleet.tool("three"), "says"]);
    let said = text(&out.stderr);
    assert!(
        said.contains("tool runs on h1 and one whose report does not read"),
        "{said}"
    );
    fs::write(&path, whole).unwrap();
    all(&fleet, &[3]);
    let said = fleet.advance();
    assert!(said.contains("page release 2 stands"), "{said}");
    assert!(said.contains("tool release 2 stands"), "{said}");
    assert_eq!(json_at(&kept.join("h3.json"))["host"], "h3");
    assert_eq!(json_at(&kept.join("h3.json"))["unknown"], Value::Null);
    // The build of such a host can be too old for a rest, so the head names none.
    fs::remove_dir_all(&kept).unwrap();
    fs::write(&path, "{").unwrap();
    let out = fleet.ship_page("three", &["--stages", "h1 / *"]);
    assert!(out.status.success(), "{out:?}");
    let head = body(&fleet.host.dir.join("channel/head.json"));
    assert_eq!(
        head["kits"]["page"]["staged"]["rest"],
        Value::Null,
        "{head}"
    );
}

/// Rejects a publisher that takes a copy which does not read for no copy, and one where the mark of a removal says which kits a store has
/// that reports again.
#[test]
fn a_damaged_copy_and_an_old_removal_hold_up_every_kit() {
    let fleet = two_kits();
    let kept = fleet.host.dir.join("channel.json.reports/h3.json");
    let path = report(&fleet, "h3");
    let whole = fs::read(&path).unwrap();
    staged(&fleet);
    all(&fleet, &[1]);
    fleet.advance();
    all(&fleet, &[1, 2]);
    fs::write(&kept, "{").unwrap();
    fs::write(&path, "{").unwrap();
    let said = fleet.advance();
    for kit in ["page", "tool"] {
        let waits = format!("{kit} release 2 waits at * h1: h3: its report does not read");
        assert!(said.contains(&waits), "{said}");
    }
    fs::write(
        &kept,
        json!({"host": "h3", "removed": ago(5), "at": ago(5)}).to_string(),
    )
    .unwrap();
    fs::write(&path, whole).unwrap();
    change(&path, |report| {
        report["faults"]["joins"] = json!([ago(1), "c3.json: EOF"]);
        report["campaigns"] = json!([]);
        report["kits"] = json!([]);
        report["at"] = ago(0).into();
    });
    let said = fleet.advance();
    for kit in ["page", "tool"] {
        let waits =
            format!("{kit} release 2 waits at * h1: h3: the record of a join does not read");
        assert!(said.contains(&waits), "{said}");
    }
    // The mark is gone then, so a report that does not read at the next look holds them up too.
    fs::write(&path, "{").unwrap();
    let said = fleet.advance();
    for kit in ["page", "tool"] {
        let waits = format!("{kit} release 2 waits at * h1: h3: its report does not read");
        assert!(said.contains(&waits), "{said}");
    }
}

/// Rejects a publisher that forgets such a host once its last whole report is older than the life of a head, and one where the mark of a
/// store that was removed holds up a release.
#[test]
fn such_a_host_counts_until_it_reads_again_or_is_forgotten() {
    let fleet = two_kits();
    let kept = fleet.host.dir.join("channel.json.reports/h3.json");
    let path = report(&fleet, "h3");
    fs::write(&path, "{").unwrap();
    change(&kept, |last| last["at"] = ago(9 * 24 * 60).into());
    staged(&fleet);
    all(&fleet, &[1]);
    fleet.advance();
    all(&fleet, &[1, 2]);
    let said = fleet.advance();
    assert!(
        said.contains("tool release 2 waits at * h1: h3: its report does not read"),
        "{said}"
    );
    change(&kept, |last| {
        last["removed"] = ago(5).into();
        for name in ["campaigns", "kits", "head", "frozen"] {
            last.as_object_mut().unwrap().remove(name);
        }
        last["at"] = ago(5).into();
    });
    let said = fleet.advance();
    assert!(said.contains("tool release 2 stands"), "{said}");
    let words = [
        "tool",
        "v1",
        &fleet.tool("three"),
        "says",
        "--stages",
        "h1 / *",
        "--rest",
        "1",
    ];
    fleet.publish("ship", &words);
}

/// Rejects a publisher where a report under the name of another host, an earlier look, or a copy that cannot be laid costs a good copy.
#[test]
fn a_copy_gives_way_to_a_later_report_of_its_own_host_alone() {
    let fleet = two_kits();
    let dir = fleet.host.dir.join("channel.json.reports");
    let kept = dir.join("h2.json");
    let path = report(&fleet, "h2");
    let mark = || change(&kept, |report| report["mark"] = true.into());
    let marked = || json_at(&kept)["mark"] == true;
    // h2 has more kits by the copy than by the older report that this look has.
    change(&path, |report| report["at"] = ago(3).into());
    change(&kept, |last| {
        last["at"] = ago(2).into();
        last["kits"] = json!(["more"]);
    });
    mark();
    fleet.advance();
    assert!(marked());
    // Neither does a copy from before the clock of its host ran back.
    change(&kept, |last| last["at"] = ago(2).into());
    change(&path, |report| report["at"] = ago(60).into());
    fleet.advance();
    assert!(!marked());
    change(&path, |report| report["at"] = ago(3).into());
    mark();
    // A time that is still to come says nothing.
    change(&kept, |last| last["at"] = ago(-60).into());
    fleet.advance();
    assert!(!marked());
    // What the build of the host knows is a part of it.
    for name in ["head", "frozen", "version"] {
        change(&kept, |last| {
            last.as_object_mut().unwrap().remove(name);
        });
        mark();
        fleet.advance();
        assert!(!marked(), "{name}");
    }
    mark();
    let mut other = json_at(&path);
    other["campaigns"] = json!([]);
    fs::write(report(&fleet, "h2_old"), other.to_string()).unwrap();
    fleet.advance();
    assert!(marked());
    assert!(!dir.join("h2_old.json").exists());
    fs::remove_file(report(&fleet, "h2_old")).unwrap();
    // A copy of another host says nothing.
    fs::copy(dir.join("h1.json"), &kept).unwrap();
    fleet.advance();
    assert_eq!(json_at(&kept)["host"], "h2");
    // h1 comes first, and its copy cannot be laid.
    fs::remove_file(dir.join("h1.json")).unwrap();
    directory(dir.join("h1.json/in-the-way")).unwrap();
    fs::remove_file(&kept).unwrap();
    let out = fleet.call("advance", &[]);
    assert!(!out.status.success(), "{out:?}");
    assert_eq!(json_at(&kept)["host"], "h2");
}

/// Rejects a publisher that writes every report at every call, one that keeps the kits of a host from before a new join, and one that
/// lets the time of the kept report grow old.
#[test]
fn the_kept_report_is_renewed_each_hour_and_with_each_new_kit() {
    let fleet = two_kits();
    let kept = fleet.host.dir.join("channel.json.reports/h2.json");
    let mark = || change(&kept, |report| report["mark"] = true.into());
    let marked = || json_at(&kept)["mark"] == true;
    mark();
    fleet.advance();
    assert!(marked());
    let path = report(&fleet, "h2");
    change(&path, |report| {
        let more = json!({"subscription": {"campaign": "two", "kit": "more"}});
        report["campaigns"].as_array_mut().unwrap().push(more);
    });
    fleet.advance();
    assert!(!marked());
    mark();
    change(&kept, |report| report["at"] = ago(59).into());
    fleet.advance();
    assert!(marked());
    change(&kept, |report| report["at"] = ago(62).into());
    fleet.advance();
    assert!(!marked());
    // A copy that does not read says no more than none, and the next call lays it again.
    fs::write(&kept, "{").unwrap();
    fleet.advance();
    assert_eq!(json_at(&kept)["host"], "h2");
}

#[test]
fn a_report_that_arrives_has_no_word_on_the_one_that_did_not() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.pass();
    let hosts = host.dir.join("channel/hosts");
    fs::set_permissions(&hosts, Permissions::from_mode(0o500)).unwrap();
    host.ship("echo release two \"$@\"");
    host.pass();
    let since = ago(60);
    change(&host.dir.join("store/state.json"), |state| {
        state["faults"]["report"][0] = since.clone().into()
    });
    let said = host.pass();
    fs::set_permissions(&hosts, Permissions::from_mode(0o700)).unwrap();
    let fault = format!("fault since {since} in report: ");
    assert!(said.contains(&fault), "{said}");
    let said = host.pass();
    assert!(!said.contains(" in report: "), "{said}");
    let report = json_at(&hosts.join("made-host.json"));
    assert_eq!(report["campaigns"][0]["release"], 2, "{report}");
    assert!(report["faults"]["report"].is_null(), "{report}");
    let lines = report["lines"].to_string();
    assert!(!lines.contains(" in report: "), "{report}");
}

#[test]
fn a_failed_report_is_sent_again_where_the_host_is_as_it_last_said() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.pass();
    let hosts = host.dir.join("channel/hosts");
    let [channel, key] = ["channel.json", "key"].map(|name| host.path(name));
    host.ok(&["sign", &channel, &key, "tool"]);
    host.pass();
    host.ok(&["freeze", &channel, &key, "a doubt"]);
    fs::set_permissions(&hosts, Permissions::from_mode(0o500)).unwrap();
    let frozen = host.pass();
    host.ok(&["lift", &channel, &key]);
    let lifted = host.pass();
    fs::set_permissions(&hosts, Permissions::from_mode(0o700)).unwrap();
    for said in [frozen, lifted] {
        assert!(said.contains(" in report: "), "{said}");
    }
    assert!(!host.pass().contains(" in report: "));
}

#[test]
fn a_setup_with_an_emptied_channel_or_another_name_reports_there_at_once() {
    let host = Host::new();
    let [channel, made] = ["channel.json", "made.json"].map(|name| host.path(name));
    host.ship("echo release one \"$@\"");
    host.pass();
    let own = host.made("own", "echo release one repaired \"$@\"");
    host.top(&["revise", "made", "tool", &own], 0);
    assert_eq!(host.start(), "release one repaired x");
    let revision = host.uses().last().unwrap()["digest"].clone();
    let revision = revision.as_str().unwrap();
    let here = host.dir.join("channel");
    let report = |name: &str| {
        let sent = format!("revisions/{name}.made.tool/{revision}.tar.zst");
        let report = here.join(format!("hosts/{name}.json"));
        assert_eq!(json_at(&report)["host"], name);
        // Each write replaces the file.
        [here.join(sent), report].map(|file| fs::metadata(file).unwrap().ino())
    };
    for place in ["hosts", "revisions"] {
        fs::remove_dir_all(here.join(place)).unwrap();
    }
    host.top(&["setup", &channel, &made], 0);
    let first = report("made-host");
    host.top(&["pass"], 0);
    assert_eq!(report("made-host"), first);
    host.top(&["setup", &channel, &made], 0);
    let again = report("made-host");
    assert!(first[0] != again[0] && first[1] != again[1]);
    host.top(&["--host", "new-name", "setup", &channel], 0);
    report("new-name");
}

#[test]
fn a_store_takes_another_channel_only_once_it_is_removed() {
    let host = Host::new();
    let [first, second, key, made] =
        ["channel.json", "second.json", "key", "made.json"].map(|name| host.path(name));
    let mut channel = json_at(Path::new(&first));
    channel["source"] = host.path("second").into();
    fs::write(&second, channel.to_string()).unwrap();
    directory(host.dir.join("second")).unwrap();
    for word in ["three", "four"] {
        let tree = host.made("next", &format!("echo release {word} \"$@\""));
        host.mark(Path::new(&tree));
        host.ok(&["ship", &second, &key, "tool", "v1", &tree, "says"]);
    }
    host.ship("echo release one \"$@\"");
    host.pass();
    host.ship("echo broken \"$@\"");
    let said = host.pass();
    assert!(said.contains("release 2 failed once"), "{said}");
    let settings = host.dir.join("store/config.json");
    let stands = fs::read(&settings).unwrap();
    let said = host.top(&["setup", &second, &made], 1);
    let [now, next] = ["channel", "second"].map(|name| host.path(name));
    for word in [&*now, &*next, "remove it first"] {
        assert!(said.contains(word), "{said}");
    }
    assert_eq!(fs::read(&settings).unwrap(), stands);
    host.pass();
    assert_eq!(host.start(), "release one x");
    let report = host.dir.join("second/hosts/made-host.json");
    assert!(!report.exists());
    host.top(&["remove"], 0);
    let left = json_at(&host.dir.join("channel/hosts/made-host.json"));
    assert!(left["removed"].is_string(), "{left}");
    host.top(&["setup", &second, &made], 0);
    assert_eq!(host.start(), "release four x");
    let line = json_at(&report)["lines"][0].clone();
    assert_eq!(line, "made tool: runs release 2, the newest");
}

#[test]
fn a_setup_that_waited_for_its_turn_keeps_the_name_that_stands_by_then() {
    let host = Host::new();
    let [lock, settings] =
        ["pass.lock", "config.json"].map(|name| host.dir.join("store").join(name));
    let turn = fs::File::open(&lock).unwrap();
    turn.lock().unwrap();
    let mut call = host.command();
    call.args(["--no-units", "--top", &host.path("store")])
        .args(["setup", &host.path("channel.json")])
        .stdout(Stdio::null());
    let mut setup = call.spawn().unwrap();
    assert!(opens(&setup, &lock));
    change(&settings, |config| config["host"] = "new-name".into());
    drop(turn);
    assert!(setup.wait().unwrap().success());
    assert_eq!(json_at(&settings)["host"], "new-name");
}
