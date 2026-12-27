//! A host's report that does not read holds up the kits of that host alone. The last whole report of each host says which ones it has.

use super::*;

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
    fs::remove_dir_all(&kept).unwrap();
    broken();
    let said = fleet.advance();
    let waits = |kit: &str| {
        format!("{kit} release 2 waits at * h1: h3: the record of a join does not read: c3.json")
    };
    assert!(said.contains(&waits("page")), "{said}");
    assert!(said.contains(&waits("tool")), "{said}");
    assert!(!kept.join("h3.json").exists());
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
