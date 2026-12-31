//! A head above 65,536 bytes goes out only while the last report of each host shows a build that reads it, and no host leaves such a build under
//! one.

use super::*;

const SHORT: usize = 65536;
const LONG: usize = 1024 * 1024;

fn length(fleet: &Fleet) -> usize {
    let head = fleet.host.dir.join("channel/head.json");
    head.metadata().unwrap().len() as usize
}

fn head(fleet: &Fleet) -> Value {
    body(&fleet.host.dir.join("channel/head.json"))
}

/// Lays ROWS more kits into the head, each on trial at 40 hosts, and the rest of it as it stands.
fn crowd(fleet: &Fleet, rows: usize) {
    let mut own = limits::crowded(fleet, rows, "", true);
    // The rows of an earlier call go.
    let kits = own["kits"].as_object_mut().unwrap();
    kits.retain(|kit, _| !kit.starts_with("kit-") || **kit < *format!("kit-{rows:04}"));
    own.as_object_mut().unwrap().remove("long");
    if rows > 80 {
        own["long"] = true.into();
    }
    sign_head(&fleet.host, &own);
}

fn ship(fleet: &Fleet, n: u32) -> Output {
    let tree = fleet
        .host
        .made(&format!("longer-{n}"), &format!("echo release {n}"));
    let words = ["tool", "v1", &tree, "says", "--stages", "h1 / *"];
    fleet.call("ship", &words)
}

/// What `fleet --json` says on the room of the head. The call ends at 1 where a report does not read.
fn room(fleet: &Fleet) -> Value {
    let words = ["fleet", &fleet.host.path("channel.json"), "--json"];
    let out = fleet.host.command().args(words).output().unwrap();
    let said: Value = serde_json::from_slice(&out.stdout).unwrap();
    said["channels"][0]["room"].clone()
}

/// Fills the head up to 65,536 bytes with its reserve, so that one more trial has no room there.
fn full(fleet: &Fleet) {
    let needs = |rows: usize| {
        crowd(fleet, rows);
        room(fleet)["needs"].as_u64().unwrap() as usize
    };
    let rows = (40..80).find(|rows| needs(*rows) > SHORT).unwrap();
    assert!(
        length(fleet) < SHORT && head(fleet).get("long").is_none(),
        "{rows}"
    );
}

/// The report of host N as a build without `longest` sends it.
fn as_before(fleet: &Fleet, n: u32) {
    let report = fleet.host.dir.join(format!("channel/hosts/h{n}.json"));
    change(&report, |report| {
        report.as_object_mut().unwrap().remove("longest");
        report["version"] = "0.3.49".into();
    });
}

const REFUSED: &str = "nothing is signed. The channel's head would have";

/// The head has no room for one more trial in 65,536 bytes. Rejects a `ship` that is refused while each host reads a longer head, a host that does not
/// take the release from that, and a head that stays long where it has the room again.
#[test]
fn a_head_grows_past_65536_bytes_where_each_host_reads_it() {
    let fleet = Fleet::new();
    full(&fleet);
    assert_eq!(room(&fleet)["limit"], LONG);
    let out = ship(&fleet, 2);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(head(&fleet)["long"], true);
    crowd(&fleet, 84);
    let out = ship(&fleet, 3);
    assert!(out.status.success(), "{out:?}");
    assert!(length(&fleet) > SHORT);
    fleet.pass(1);
    assert_eq!(fleet.runs(), [3, 1, 1, 1, 1]);
    for n in ["3", "2"] {
        fleet.publish("stop", &["tool", n, "it loses rows"]);
    }
    fleet.publish("freeze", &["a bad week"]);
    assert!(length(&fleet) > SHORT);
    let said = fleet.pass(1);
    assert!(said.contains("the channel is frozen since"), "{said}");
    assert_eq!(fleet.runs(), [1, 1, 1, 1, 1]);
    fleet.publish("lift", &[]);

    // The trials end, and a publisher of an earlier build can sign the next head.
    let mut own = head(&fleet);
    own["kits"]
        .as_object_mut()
        .unwrap()
        .retain(|kit, _| kit == "tool");
    own["serial"] = (own["serial"].as_u64().unwrap() + 1).into();
    sign_head(&fleet.host, &own);
    fleet.publish("sign", &[]);
    assert_eq!(head(&fleet).get("long"), None);
}

/// A head at the end of its room in 65,536 bytes. Rejects a `ship` that goes past that while one host is not known to read a longer head: a present host of an
/// earlier build, one that has been away for a month, one whose report does not read, or none at all. And one that waits for a host that `forget` took out.
#[test]
fn a_head_stays_below_65537_bytes_while_one_host_reads_no_longer_one() {
    let fleet = Fleet::new();
    let report = fleet.host.dir.join("channel/hosts/h4.json");
    let whole = fs::read(&report).unwrap();
    let refused = |who: &str| {
        full(&fleet);
        let before = fs::read(fleet.host.dir.join("channel/head.json")).unwrap();
        assert_eq!(room(&fleet)["limit"], SHORT, "{who}");
        let out = ship(&fleet, 2);
        let said = text(&out.stderr);
        assert!(
            !out.status.success() && said.contains(REFUSED),
            "{who}: {out:?}"
        );
        assert!(
            said.contains(&format!(
                "or once the report of {who} shows a build that reads {LONG}"
            )),
            "{said}"
        );
        let now = fs::read(fleet.host.dir.join("channel/head.json")).unwrap();
        assert!(now == before, "{who}");
    };
    as_before(&fleet, 4);
    refused("h4 (its store is the build 0.3.49)");
    let said = fleet.advance();
    assert!(
        said.contains("It has more room once the report of h4 (its store is the build 0.3.49)"),
        "{said}"
    );
    change(&report, |report| report["at"] = ago(30 * 24 * 60).into());
    refused("h4 (its store is the build 0.3.49)");
    fs::write(&report, "{").unwrap();
    refused("h4 (its report does not read)");
    // The last whole report was kept beside the channel's file, and it speaks for the host.
    fs::write(&report, &whole).unwrap();
    fleet.advance();
    fs::write(&report, "{").unwrap();
    full(&fleet);
    assert_eq!(room(&fleet)["limit"], LONG);

    as_before_again(&fleet, &report, &whole);
    fleet.publish("forget", &["h4", "it is gone"]);
    full(&fleet);
    let out = ship(&fleet, 2);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(head(&fleet)["long"], true);
}

fn as_before_again(fleet: &Fleet, report: &Path, whole: &[u8]) {
    fs::write(report, whole).unwrap();
    as_before(fleet, 4);
    change(report, |report| report["at"] = ago(60).into());
}

/// A host of an earlier build comes to a channel whose head is long. Rejects a publisher that says nothing of it, a `stop` and a `freeze` that wait for that host,
/// and a `ship` that makes the head longer still.
#[test]
fn a_host_that_cannot_read_a_long_head_is_named_and_holds_up_no_stop() {
    let fleet = Fleet::new();
    crowd(&fleet, 84);
    let out = ship(&fleet, 2);
    assert!(out.status.success(), "{out:?}");
    let line = "h5 is not known to read the channel's head, which has ";
    assert!(!fleet.advance().contains("is not known to read"));
    as_before(&fleet, 5);
    let said = fleet.advance();
    assert!(said.contains(line), "{said}");
    let said = fleet.says();
    assert!(said.contains(line), "{said}");
    let out = ship(&fleet, 3);
    assert!(text(&out.stderr).contains(REFUSED), "{out:?}");
    fleet.publish("stop", &["tool", "2", "it loses rows"]);
    fleet.publish("freeze", &["a bad week"]);
    assert!(length(&fleet) > SHORT);
    let now = head(&fleet);
    assert_eq!(
        [&now["kits"]["tool"]["back"]["of"], &now["long"]],
        [&json!(2), &json!(true)]
    );
    assert!(fleet.pass(1).contains("the channel is frozen since"));
}

/// The store's own release leads to a program that reads 65,536 bytes of a head alone. Rejects a host that takes it under a long head, or where no head reads, and one that
/// stays without need. And a report that still speaks for the program which the host has left.
#[test]
fn a_host_under_a_long_head_takes_no_program_that_cannot_read_it() {
    let host = headed();
    let lay = |long: bool| {
        let mut own = body(&host.dir.join("channel/head.json"));
        own["serial"] = (own["serial"].as_u64().unwrap() + 1).into();
        own.as_object_mut().unwrap().remove("long");
        if long {
            own["long"] = true.into();
        }
        sign_head(&host, &own);
    };
    ship_self(&host, |program| File::append(program, b"next"));
    lay(true);
    host.pass();
    let next = program(&host);
    assert_ne!(next, host.dir.join("store/bin/kit-store-first"));
    // A build ahead of this one ends at 2 for a call that it does not know.
    let blind = "[ \"$1\" != longest ] || exit 2";
    ship_self(&host, |program| wrapped(program, blind));
    lay(true);
    for _ in 0..2 {
        let said = host.pass();
        let line = "in own program: release 3 of the store reads no head above 65536 bytes, and the channel's can be longer. The program in use stays";
        assert!(said.contains(line), "{said}");
        assert_eq!(program(&host), next);
    }
    let away = host.dir.join("channel/away");
    fs::rename(host.dir.join("channel/head.json"), &away).unwrap();
    host.pass();
    assert_eq!(program(&host), next);
    fs::rename(&away, host.dir.join("channel/head.json")).unwrap();
    lay(false);
    let report = || json_at(&host.dir.join("channel/hosts/made-host.json"))["longest"].take();
    assert_eq!(report(), LONG);
    let said = host.pass();
    assert_ne!(program(&host), next, "{said}");
    // The very pass that changes the program speaks for the one that reads the next head.
    assert_eq!(report(), SHORT);
    assert!(!host.pass().contains("fault"));
}

/// The report of a host says how long a head it reads, and the program answers the same to the build that it would replace.
#[test]
fn a_host_reports_the_longest_head_that_it_reads() {
    let host = headed();
    let report = json_at(&host.dir.join("channel/hosts/made-host.json"));
    assert_eq!(report["longest"], LONG);
    assert_eq!(host.ok(&["longest"]).trim(), LONG.to_string());
}

/// A head of 80,000 bytes in a bucket. Rejects a reader that asks S3 for the first 65,537 bytes of it alone, and one that takes more than 1,048,576.
#[test]
fn a_long_head_is_read_whole_from_a_bucket() {
    let (fleet, root) = limits::bucket(100);
    let (channel, key) = (fleet.host.path("channel.json"), fleet.host.path("key"));
    let one = fleet.host.made("one", "echo release one");
    let run = |words: &[&str]| {
        let out = fleet.cloud(words);
        assert!(out.status.success(), "{words:?}: {out:?}");
        text(&out.stdout)
    };
    run(&["ship", &channel, &key, "tool", "v1", &one, "says"]);
    run(&["sign", &channel, &key, "tool"]);
    let place = root.join("made/channel/head.json");
    let since = ago(5);
    for (rows, reads) in [(100, true), (1500, false)] {
        let mut own = body(&place);
        for n in 0..rows {
            let hosts: Vec<_> = (0..40).map(|n| format!("host-{n:03}")).collect();
            own["kits"][format!("kit-{n:04}")] = json!({"staged": {"release": {"generation": 1, "digest": "d".repeat(64)},
                "hosts": hosts, "then": [], "since": since, "uses": 5}});
        }
        own["long"] = true.into();
        own["serial"] = 70.into();
        sign_at(&fleet.host, "s3/made/channel/head.json", &own);
        let bytes = place.metadata().unwrap().len() as usize;
        assert!(bytes > SHORT && (bytes <= LONG) == reads, "{bytes}");
        let out = fleet.cloud(&["serial", &channel]);
        match reads {
            true => assert_eq!(text(&out.stdout), "70", "{out:?}"),
            false => assert!(
                text(&out.stderr).contains("the channel's head is no signed release"),
                "{out:?}"
            ),
        }
    }
}

/// `sign` with a new kit, `ship --direct` and `activate` each put more into a head that is full at 65,536 bytes. Rejects one of them that is refused while each host reads
/// a longer head, and one that goes past the limit while a host does not.
#[test]
fn each_call_that_adds_to_the_head_goes_by_what_the_hosts_read() {
    let fleet = Fleet::new();
    let channel = fleet.host.dir.join("channel");
    directory(channel.join("late/releases")).unwrap();
    let mut late = body(&channel.join("tool/releases/1.json"));
    late["release"]["kit"] = "late".into();
    for file in ["channel/late/latest.json", "channel/late/releases/1.json"] {
        sign_at(&fleet.host, file, &late);
    }
    let long = || head(&fleet)["long"] == true;
    let report = channel.join("hosts/h3.json");
    let refused = |call: &dyn Fn() -> Output| {
        full(&fleet);
        let whole = fs::read(&report).unwrap();
        as_before(&fleet, 3);
        let out = call();
        let said = text(&out.stderr);
        assert!(!out.status.success() && said.contains(REFUSED), "{out:?}");
        assert!(
            said.contains("h3 (its store is the build 0.3.49)"),
            "{said}"
        );
        fs::write(&report, whole).unwrap();
        assert!(!long());
    };
    refused(&|| fleet.call("sign", &["late"]));
    fleet.publish("sign", &["late"]);
    assert!(long());

    let made = fleet.component("tool", "2", &direct::said(2));
    full(&fleet);
    fleet.checked("channel", &made.words());
    assert!(long());
    fleet.round();
    full(&fleet);
    fleet.activate("2");
    assert!(long());
    fleet.round();
    assert_eq!(fleet.runs(), [2; 5]);
}

/// One trial at 6,000 hosts makes a long head, and the key changes. Rejects a rotation that cannot read that head, one that signs a shorter one, and a copy beside the key that does
/// not hold it.
#[test]
fn a_long_head_goes_over_to_the_next_key() {
    let fleet = Fleet::new();
    fleet.ship(2, "h1 / *");
    fleet.round();
    let mut own = head(&fleet);
    let hosts = own["kits"]["tool"]["staged"]["hosts"]
        .as_array_mut()
        .unwrap();
    hosts.extend((0..6000).map(|n| json!(format!("made-{n:04}"))));
    own["long"] = true.into();
    own["serial"] = (own["serial"].as_u64().unwrap() + 1).into();
    sign_head(&fleet.host, &own);
    let public = fleet.rotate("key", "next", &[]);
    assert!(length(&fleet) > SHORT);
    let now = head(&fleet);
    assert_eq!([&now["kits"], &now["long"]], [&own["kits"], &json!(true)]);
    let signed = json_at(&fleet.host.dir.join("channel/head.json"));
    assert_eq!(signed["key"], public);
    let copy = format!(
        "next.head.{}",
        direct::sum(fleet.host.path("channel").as_bytes())
    );
    assert_eq!(json_at(&fleet.host.dir.join(copy))["kits"], own["kits"]);
    assert!(!fleet.pass(1).contains("fault"));
    assert_eq!(fleet.runs(), [2, 1, 1, 1, 1]);
}
