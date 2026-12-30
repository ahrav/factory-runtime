//! `owed` gives each expected campaign and kit one state, from the signed head and the hosts' reports alone.

use super::*;
use std::collections::BTreeMap;

pub const DAY: &str = "2026-12-25T00:00Z";

impl Fleet {
    /// The tree of a page with TEXT, which is not shipped yet.
    pub fn draft(&self, name: &str, text: &str) -> String {
        let tree = self.host.dir.join(name);
        directory(&tree).unwrap();
        fs::write(tree.join("PAGE.md"), text).unwrap();
        self.host.mark(&tree);
        open_all(&tree);
        tree.to_str().unwrap().to_owned()
    }

    /// The digest of TREE as a `hand-in` takes it, which `digest` prints too.
    pub fn digest(&self, tree: &str) -> String {
        let aside = self.host.path("aside");
        let words = ["hand-in", &aside, "page", "v1", tree, "reads"];
        let place = self.host.ok(&words);
        let candidate = json_at(&Path::new(place.trim()).join("candidate.json"));
        let digest = candidate["digest"].as_str().unwrap().to_owned();
        assert_eq!(self.host.ok(&["digest", tree]).trim(), digest);
        digest
    }

    pub fn ship_draft(&self, tree: &str, stages: &[&str]) -> String {
        self.publish(
            "ship",
            &[&["page", "v1", tree, "reads"][..], stages].concat(),
        )
    }

    pub fn expect(&self, rows: &[[&str; 6]]) {
        let rows: Vec<_> = rows.iter().map(|row| row.join("\t")).collect();
        fs::write(self.host.dir.join("expected"), rows.join("\n") + "\n").unwrap();
    }

    fn ask_owed(&self, words: &[&str]) -> Output {
        let [file, channel] = ["expected", "channel.json"].map(|name| self.host.path(name));
        let mut command = self.host.command();
        command
            .args(["owed", &file, &channel])
            .args(words)
            .output()
            .unwrap()
    }

    pub fn owed_says(&self, words: &[&str]) -> (Option<i32>, String) {
        let out = self.ask_owed(words);
        (out.status.code(), text(&[out.stdout, out.stderr].concat()))
    }

    /// The rows by their campaigns, where the list is complete as COMPLETE says.
    pub fn owed(&self, complete: bool) -> BTreeMap<String, Value> {
        let out = self.ask_owed(&["--json"]);
        assert_eq!(out.status.success(), complete, "{out:?}");
        let said: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(said["complete"], complete);
        assert_eq!(said["faults"].as_array().unwrap().is_empty(), complete);
        let rows = said["rows"].as_array().unwrap();
        let name = |row: &Value| row["campaign"].as_str().unwrap().to_owned();
        let all: BTreeMap<_, _> = rows.iter().map(|row| (name(row), row.clone())).collect();
        assert_eq!(all.len(), rows.len(), "{said}");
        all
    }
}

#[track_caller]
pub fn is(row: &Value, word: &str, why: &str) {
    assert_eq!(row["state"], word, "{row}");
    assert!(row["why"].as_str().unwrap().contains(why), "{row}");
    assert!(row["since"].is_string(), "{row}");
}

/// Hosts 1 to 5 with a page each, where release 1 stands.
pub fn five_pages() -> (Fleet, String) {
    let fleet = pages(&[&["one"], &["two"], &["three"], &["four"], &["five"]]);
    let first = fleet.draft("first", "first");
    fleet.ship_draft(&first, &["--urgent", "the first", "--rest", "1"]);
    stand(&fleet, 1);
    (fleet, first)
}

/// Lets release N rest at each host and stand.
fn stand(fleet: &Fleet, n: u64) {
    fleet.round();
    (1..=5).for_each(|host| fleet.age(host, 5));
    fleet.round();
    let said = fleet.advance();
    assert!(said.contains(&format!("page release {n} stands")), "{said}");
    fleet.round();
}

/// One fleet with five states at once. Rejects a list that lacks a row, one that takes the silence of a host for a good word, and
/// one that writes in the channel.
#[test]
fn each_expected_campaign_has_one_state_with_its_reason_and_its_time() {
    let (fleet, first) = five_pages();
    let [second, third] = ["second", "third"].map(|name| fleet.draft(name, name));
    fleet.ship_draft(&second, &["--stages", "h1 / *", "--rest", "60"]);
    fleet.pass(1);
    let hosts = fleet.host.dir.join("channel/hosts");
    change(&hosts.join("h3.json"), |report| {
        report["at"] = ago(60).into()
    });
    fs::remove_file(hosts.join("h4.json")).unwrap();
    let now = ago(-1);
    fleet.expect(&[
        ["h1", "one", DAY, "page", &second, DAY],
        ["h2", "two", DAY, "page", &second, DAY],
        ["h3", "three", DAY, "page", &second, DAY],
        ["h4", "four", DAY, "page", &second, DAY],
        ["h5", "five", DAY, "page", &third, &now],
        ["h5", "outside", DAY, "page", &second, DAY],
        ["h5", "nameless", DAY, "-", "-", "-"],
        ["h2", "away", DAY, "page", &first, DAY],
    ]);
    let stamps = || {
        let mut find = Command::new("find");
        let find = find
            .arg(fleet.host.dir.join("channel"))
            .args(["-printf", "%p %T@\n"]);
        text(&find.output().unwrap().stdout)
    };
    let before = stamps();
    let rows = fleet.owed(true);
    assert_eq!(rows.len(), 8);
    is(&rows["one"], "current", "release 2 is on trial");
    is(
        &rows["two"],
        "on-its-way",
        "release 2 is on trial at h1 since",
    );
    is(&rows["three"], "unknown", "its last report is of");
    is(
        &rows["four"],
        "unknown",
        "no report of this host stands in the channel",
    );
    is(
        &rows["five"],
        "owed",
        "the approved tree is not shipped. Release 2 of",
    );
    is(
        &rows["outside"],
        "not-enrolled",
        "the host's store has no join of it",
    );
    is(
        &rows["away"],
        "not-enrolled",
        "the host's store has no join of it",
    );
    is(
        &rows["nameless"],
        "not-enrolled",
        "the file names no kit of it yet",
    );
    assert_eq!(rows["five"]["tree"], third);
    assert_eq!(
        rows["three"]["since"],
        json_at(&hosts.join("h3.json"))["at"]
    );
    let (status, said) = fleet.owed_says(&[]);
    assert_eq!(status, Some(0), "{said}");
    let line = "not enrolled: outside page at h5 since 2026-12-25T00:00:00.000Z, ";
    assert!(said.contains(line), "{said}");
    let counts = "8 rows: 0 failed, 1 owed, 3 not enrolled, 2 unknown, 0 waiting, 1 on its way, 1 current. 0 have ended";
    assert!(said.ends_with(counts), "{said}");
    assert_eq!(stamps(), before);
    // The campaign's own revision of the release that it runs did not pass.
    change(&hosts.join("h1.json"), |report| {
        let line = "one page: release 2 has passed its checks. release 2 in this campaign's own revision 1 failed once";
        report["lines"] = json!([line]);
        let row = &mut report["campaigns"][0];
        row["desired"] = 2001.into();
        row["failure"] =
            json!({"generation": 2001, "since": ago(30), "why": "it holds a path off its list"});
    });
    let why = "release 2 is in use, and the campaign's own revision of it failed: it holds a path";
    is(&fleet.owed(true)["one"], "failed", why);
    fleet.publish("freeze", &["a bad week"]);
    is(&fleet.owed(true)["two"], "waiting", "it is frozen since");
}

/// Rejects a list that calls a tree owed which was shipped before, or which was approved ahead of the last release. A gate
/// would ship such a tree over a later one.
#[test]
fn an_old_word_of_approval_owes_nothing() {
    let (fleet, first) = five_pages();
    let [second, never] = ["second", "never"].map(|name| fleet.draft(name, name));
    fleet.ship_draft(&second, &["--urgent", "all at once", "--rest", "1"]);
    stand(&fleet, 2);
    let now = ago(0);
    fleet.expect(&[
        ["h1", "one", DAY, "page", &first, &now],
        ["h2", "two", DAY, "page", &never, DAY],
        ["h3", "three", DAY, "page", &never, "-"],
        ["h4", "four", DAY, "page", "-", "-"],
    ]);
    let rows = fleet.owed(true);
    let why = "the file approves the tree of release 1, and release 2 was shipped later";
    is(&rows["one"], "unknown", why);
    is(
        &rows["two"],
        "unknown",
        "no release has the approved tree. The file dates it",
    );
    is(&rows["three"], "unknown", "the file does not date it");
    is(&rows["four"], "current", "release 2 stands");
}

/// Release 2 meets a campaign that has something in hand and a file that the campaign changed, and release 3 fails. Rejects a
/// list that calls one of these under way.
#[test]
fn a_release_that_a_campaign_holds_back_or_refuses_is_named_so() {
    let (fleet, _) = five_pages();
    fs::write(fleet.host.dir.join("text/three/page/PAGE.md"), "mine").unwrap();
    let file = fleet.host.dir.join("two.json");
    script(
        &fleet.host.dir.join("busy"),
        "echo a run is at work; exit 1",
    );
    change(&file, |join| join["ready"] = "busy".into());
    let out = fleet.on(2, &["join", file.to_str().unwrap()]);
    assert!(out.status.success(), "{out:?}");
    let second = fleet.draft("second", "second");
    fleet.ship_draft(&second, &["--urgent", "all at once", "--rest", "1"]);
    fleet.round();
    fleet.expect(&[
        ["h1", "one", DAY, "page", &second, DAY],
        ["h2", "two", DAY, "page", &second, DAY],
        ["h3", "three", DAY, "page", &second, DAY],
    ]);
    let rows = fleet.owed(true);
    is(&rows["one"], "current", "release 2 is on trial");
    is(&rows["two"], "waiting", "a run is at work");
    is(
        &rows["three"],
        "failed",
        "conflict: the campaign and this release both changed PAGE.md",
    );
    let bad = fleet.draft("bad", "a wrong page");
    fleet.ship_draft(&bad, &["--urgent", "all at once", "--rest", "1"]);
    fleet.pass(1);
    fleet.expect(&[["h1", "one", DAY, "page", &bad, DAY]]);
    is(&fleet.owed(true)["one"], "failed", "a wrong page");
    fleet.advance();
    fleet.pass(1);
    is(
        &fleet.owed(true)["one"],
        "failed",
        "Release 3 was stopped at",
    );
}

/// Rejects a list that ends well with an input unread, and one that drops the rows of that input.
#[test]
fn an_input_that_does_not_read_makes_the_list_incomplete_and_keeps_each_row() {
    let (fleet, first) = five_pages();
    let good = ["h1", "one", DAY, "page", &first, DAY];
    let other = ["h2", "two", DAY, "page", &first, DAY];
    let file = fleet.host.dir.join("expected");
    let says = |words: &str| {
        let (status, said) = fleet.owed_says(&[]);
        assert_eq!(status, Some(1), "{said}");
        assert!(
            said.contains("this list is INCOMPLETE: ") && said.contains(words),
            "{said}"
        );
    };
    fleet.expect(&[good]);
    fs::write(&file, fs::read_to_string(&file).unwrap() + "h2 two page\n").unwrap();
    assert_eq!(fleet.owed(false).len(), 1);
    says("expected line 2: expected the fields HOST, CAMPAIGN");
    fleet.expect(&[good, good]);
    assert_eq!(fleet.owed(false).len(), 1);
    says("one has this kit twice at h1");
    fleet.expect(&[good, ["h2", "two", DAY, "page", "/absent", DAY]]);
    is(
        &fleet.owed(false)["two"],
        "unknown",
        "what the file approves does not read",
    );
    fleet.expect(&[good, ["h2", "two", "yesterday", "page", &first, DAY]]);
    says("\"yesterday\" is no time such as");
    fs::write(&file, "# nothing\n").unwrap();
    says("it names no campaign");
    fleet.expect(&[good, other]);
    let report = fleet.host.dir.join("channel/hosts/h2.json");
    let kept = fs::read(&report).unwrap();
    fs::write(&report, "{").unwrap();
    let rows = fleet.owed(false);
    is(&rows["one"], "current", "release 1 stands");
    is(&rows["two"], "unknown", "one does not read: hosts/h2.json");
    fs::write(&report, kept).unwrap();
    let head = fleet.host.dir.join("channel/head.json");
    fs::write(&head, "{").unwrap();
    let rows = fleet.owed(false);
    assert!(rows.len() == 2 && rows.values().all(|row| row["state"] == "unknown"));
    fs::rename(fleet.host.dir.join("channel"), fleet.host.dir.join("away")).unwrap();
    assert_eq!(fleet.owed(false).len(), 2);
    fs::remove_file(&file).unwrap();
    says("No such file");
}

/// Rejects a list from which a campaign goes because someone dropped its line.
#[test]
fn a_campaign_leaves_the_list_by_its_end_alone() {
    let (fleet, first) = five_pages();
    let line = |n: usize, end: &str| {
        let name = ["one", "two", "three"][n - 1];
        format!("h{n}\t{name}\t{DAY}\tpage\t{first}\t{DAY}{end}\n")
    };
    let earlier = fleet.host.path("earlier");
    fs::write(&earlier, line(1, "") + &line(2, "") + &line(3, "")).unwrap();
    let now = line(1, "") + &line(2, "\t2026-12-26T17:27Z the run is closed");
    fs::write(fleet.host.dir.join("expected"), now).unwrap();
    let (status, said) = fleet.owed_says(&[]);
    assert_eq!(status, Some(0), "{said}");
    assert!(
        said.ends_with("1 current. 1 have ended") && !said.contains("two page"),
        "{said}"
    );
    let (status, said) = fleet.owed_says(&["--before", &earlier]);
    assert_eq!(status, Some(1), "{said}");
    assert!(
        said.contains("unknown: three page at h3 since 2026-12-25"),
        "{said}"
    );
    assert!(
        said.contains("INCOMPLETE: three page: the file has lost this row"),
        "{said}"
    );
    assert!(!said.contains("two page"), "{said}");
    // The third one has moved to a host that the earlier file lacks.
    let moved = line(3, "").replace("h3", "h4");
    fs::write(
        fleet.host.dir.join("expected"),
        line(1, "") + &line(2, "\tended") + &moved,
    )
    .unwrap();
    let (status, said) = fleet.owed_says(&["--before", &earlier]);
    assert_eq!(status, Some(0), "{said}");
    assert!(said.contains("not enrolled: three page at h4"), "{said}");
}

/// Rejects a form for programs that lacks the head, a trial or a report, and one that hides an unread report behind a good
/// status.
#[test]
fn the_fleet_as_data_has_the_head_the_trials_and_the_reports() {
    let (fleet, _) = five_pages();
    let second = fleet.draft("second", "second");
    fleet.ship_draft(&second, &["--stages", "h1 / *", "--rest", "60"]);
    fleet.pass(1);
    let ask = |status: i32| {
        let mut command = fleet.host.command();
        let out = command.args(["fleet", &fleet.host.path("channel.json"), "--json"]);
        let out = out.output().unwrap();
        assert_eq!(out.status.code(), Some(status), "{out:?}");
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    let said = ask(0);
    assert_eq!(said["complete"], true);
    let one = &said["channels"][0];
    assert_eq!(one["head"]["kits"]["page"]["stands"]["generation"], 1);
    let trial = &one["trials"][0];
    assert_eq!(
        (&trial["trial"]["release"]["generation"], &trial["verdict"]),
        (&json!(2), &json!("waits"))
    );
    assert!(
        trial["why"][0].as_str().unwrap().starts_with("h1: "),
        "{trial}"
    );
    assert_eq!(one["reports"].as_array().unwrap().len(), 5);
    fs::write(fleet.host.dir.join("channel/hosts/h2.json"), "{").unwrap();
    let said = ask(1);
    assert_eq!(said["complete"], false);
    let one = &said["channels"][0];
    assert!(one["unread"][0].as_str().unwrap().contains("hosts/h2.json"));
    assert_eq!(one["reports"].as_array().unwrap().len(), 4);
}

/// A program ships what this list calls owed. Rejects each way in which a tree that is not the next one reads as owed.
#[test]
fn a_tree_is_owed_only_where_nothing_speaks_for_a_later_one() {
    let (fleet, first) = five_pages();
    let [second, third] = ["second", "third"].map(|name| fleet.draft(name, name));
    let channel = fleet.host.dir.join("channel");
    let head = channel.join("head.json");
    let (now, older) = (ago(-1), ago(0));
    std::thread::sleep(Duration::from_millis(1100));
    let row = |tree: &str, at: &str| {
        fleet.expect(&[["h1", "one", DAY, "page", tree, at]]);
        fleet.ask_owed(&["--json"])
    };
    let one = |out: &Output| {
        let said: Value = serde_json::from_slice(&out.stdout).unwrap();
        (said["rows"][0].clone(), out.status.success())
    };
    let unknown = |tree: &str, at: &str, why: &str, good: bool| {
        let (row, complete) = one(&row(tree, at));
        is(&row, "unknown", why);
        assert_eq!(complete, good, "{row}");
    };
    is(
        &one(&row(&second, &now)).0,
        "owed",
        "the approved tree is not shipped",
    );
    // Two rows approve two trees. The later one alone is owed, and none where both have one time.
    for (at, states) in [
        (&older, ["owed", "unknown"]),
        (&now, ["unknown", "unknown"]),
    ] {
        fleet.ship_draft(
            &fleet.draft(&format!("by-{at}"), at),
            &["--stages", "h1 / *"],
        );
        let later = ago(-2);
        let first_at = if at == &older { &later } else { &now };
        fleet.expect(&[
            ["h1", "one", DAY, "page", &second, first_at],
            ["h2", "two", DAY, "page", &third, &now],
        ]);
        let rows = fleet.owed(true);
        assert_eq!(
            [&rows["one"]["state"], &rows["two"]["state"]],
            states,
            "{rows:?}"
        );
    }
    let now = ago(-2);
    unknown(
        &second,
        "2099-12-25T00:00Z",
        "what the file approves does not read",
        false,
    );
    // The record of an earlier release is gone, and it can have this very tree.
    let mut own = body(&head);
    let page = &mut own["kits"]["page"];
    page["stands"] = page["earlier"][0]["release"].clone();
    let good = body(&head);
    sign_head(&fleet.host, &own);
    let record = channel.join("page/releases/1.json");
    let kept = fs::read(&record).unwrap();
    fs::remove_file(&record).unwrap();
    unknown(&first, &now, "the channel does not show release 1", true);
    fs::write(&record, "{").unwrap();
    unknown(&first, &now, "the channel does not show release 1", false);
    fs::write(&record, kept).unwrap();
    let next = channel.join("page/releases/4.json");
    fs::write(&next, "{").unwrap();
    unknown(&second, &now, "page.releases.4", false);
    fs::remove_file(next).unwrap();
    // A release was laid under a number that the head does not name yet.
    let mut own = good.clone();
    let page = own["kits"]["page"].as_object_mut().unwrap();
    page.remove("staged");
    page.remove("earlier");
    sign_head(&fleet.host, &own);
    unknown(
        &second,
        &now,
        "release 2 lies in the channel, and the head does not name it",
        true,
    );
    let mut own = good.clone();
    own["expires"] = ago(5).into();
    sign_head(&fleet.host, &own);
    unknown(&second, &now, "ended at", false);
    let report = channel.join("hosts/h2.json");
    let kept = fs::read(&report).unwrap();
    sign_head(&fleet.host, &good);
    change(&report, |report| report["head"] = 900.into());
    unknown(&second, &now, "h2 has seen 900", false);
    fs::write(&report, kept).unwrap();
    let mut own = good.clone();
    own["needs"] = 2.into();
    sign_head(&fleet.host, &own);
    unknown(
        &second,
        &now,
        "a later build of this program signed the channel's head",
        false,
    );
    let mut own = good.clone();
    own["kits"].as_object_mut().unwrap().remove("page");
    sign_head(&fleet.host, &own);
    fs::copy(&record, channel.join("page/latest.json")).unwrap();
    unknown(
        &second,
        &now,
        "the head does not name this kit, and release 1 of it lies in the channel",
        true,
    );
    fs::remove_file(channel.join("page/latest.json")).unwrap();
    // A first ship was cut off between its release and the head.
    unknown(
        &second,
        &now,
        "release 1 lies in the channel, and the head does not name it",
        true,
    );
    fs::remove_dir_all(channel.join("page/releases")).unwrap();
    is(
        &one(&row(&second, &now)).0,
        "owed",
        "no release of this kit was shipped",
    );
    unknown("-", "-", "the file approves no tree", true);
}

/// Two campaigns of one host have the same kit. Rejects a list that gives the failure of one to the other, or hides it.
#[test]
fn a_failed_trial_belongs_to_its_own_campaign() {
    let fleet = pages(&[&["one", "six"], &["two"], &[], &[], &[]]);
    fleet.ship_draft(
        &fleet.draft("first", "first"),
        &["--urgent", "the first", "--rest", "1"],
    );
    fleet.pass(1);
    let report = fleet.host.dir.join("channel/hosts/h1.json");
    change(&report, |report| {
        report["lines"] =
            json!(["one/page: release 1 failed its trial here: its unit ended badly"]);
        report["trials"] = json!([{"kit": "page", "release": 1, "verdict": "failed", "at": ago(3), "why": "its unit ended badly"}]);
    });
    fleet.expect(&[
        ["h1", "one", DAY, "page", "-", "-"],
        ["h1", "six", DAY, "page", "-", "-"],
    ]);
    let rows = fleet.owed(true);
    is(
        &rows["one"],
        "failed",
        "release 1 failed its trial there: its unit ended badly",
    );
    assert_eq!(rows["six"]["state"], "current", "{rows:?}");
}

/// Rejects `current` for a campaign that starts its own program, or whose files nobody can tell, and `failed` for one that runs
/// the approved release while a later one fails.
#[test]
fn a_campaign_is_current_only_where_it_runs_the_approved_files() {
    let fleet = Fleet::new();
    let report = fleet.host.dir.join("channel/hosts/h1.json");
    let kept = fs::read(&report).unwrap();
    let seen = |edit: &dyn Fn(&mut Value)| {
        fs::write(&report, &kept).unwrap();
        change(&report, edit);
        fleet.expect(&[["h1", "c1", DAY, "tool", "-", "-"]]);
        fleet.owed(true)["c1"].clone()
    };
    let line = |line: &str| json!([format!("c1 tool: {line}")]);
    is(&seen(&|_| {}), "current", "release 1 stands");
    let row = seen(&|report| {
        report["campaigns"][0]["paused"] = true.into();
        report["lines"] =
            line("starts its own programs: release 1 does not fit its policy. It lacks a check");
    });
    is(&row, "failed", "starts its own programs");
    let fell = "runs release 1, the newest. But the last start took the campaign's own program: no such file";
    is(
        &seen(&|report| report["lines"] = line(fell)),
        "failed",
        "no such file",
    );
    let row = seen(&|report| report["lines"] = line("release 1 has passed its checks, the newest"));
    is(
        &row,
        "unknown",
        "the record of its files does not read there",
    );
    // The campaign went to a new directory, where one file reads otherwise.
    let row = seen(&|report| {
        let digest = report["campaigns"][0]["exercised_digest"].clone();
        report["directories"] = json!([{"campaign": "c1", "kit": "tool", "release": 1, "digest": digest, "left_out": ["a"]}]);
    });
    is(&row, "waiting", "release 1 lacks 1 of its files");
    let own = |release: u64, text: &str| {
        let text = text.to_owned();
        move |report: &mut Value| {
            let row = &mut report["campaigns"][0];
            row["desired"] = (release * 1000 + 1).into();
            row["failure"] =
                json!({"generation": release * 1000 + 1, "since": ago(30), "why": "it is red"});
            report["lines"] = json!([format!("c1 tool: runs release 1. {text}")]);
        }
    };
    let later = "release 2 failed once since then: it is red";
    is(&seen(&own(2, later)), "current", "release 1 stands");
    let stays = |refuses: u64, misfit: Option<&str>, said: &str| {
        seen(&|report: &mut Value| {
            let row = &mut report["campaigns"][0];
            row["release"] = 2.into();
            row["exercised_digest"] = "0".repeat(64).into();
            row["refuses"] = Some(refuses).filter(|n| *n > 0).into();
            row["misfit"] = misfit.into();
            row["failure"] = json!({"since": ago(30), "why": "it is red\nat line 2"});
            report["lines"] = line(said);
        })
    };
    let other = Some("it is made for contract v1, and the campaign has v2");
    let misfit = "runs release 2. release 1 does not fit: it is made for contract v1";
    let failed = "runs release 2. release 1 failed: it is red | at line 2";
    is(&stays(1, other, "runs release 2"), "failed", misfit);
    is(&stays(1, None, "runs release 2"), "failed", failed);
    let output = "runs release 2. release 1 failed once since then: it is red | at line 2. It has passed its checks";
    let row = stays(1, None, output);
    is(&row, "failed", output);
    assert_eq!(row["why"], output);
    for refuses in [0, 3] {
        let row = stays(refuses, other, output);
        is(&row, "unknown", "the campaign runs release 2");
    }
    let note = "runs release 1, the newest. Release 1 came by the urgent road: it has passed its checks at h4";
    let row = seen(&|report| report["lines"] = line(note));
    is(&row, "current", "release 1 stands");
    let row = seen(&|report| {
        let row = &mut report["campaigns"][0];
        (row["release"], row["refuses"], row["misfit"]) = (0.into(), 1.into(), other.into());
        report["lines"] = line("release 1 in this campaign's own revision 1 does not fit");
    });
    is(&row, "failed", "own revision 1 does not fit");
    let mine = "release 1 in this campaign's own revision 1 failed once since then: it is red";
    is(
        &seen(&own(1, mine)),
        "failed",
        "the campaign's own revision of it failed",
    );
}

#[test]
fn a_campaign_on_a_stopped_release_names_what_keeps_the_approved_one_out() {
    let fleet = Fleet::new();
    let first = body(&fleet.host.dir.join("channel/tool/releases/1.json"));
    let first = first["release"]["digest"].as_str().unwrap();
    let file = fleet.host.dir.join("c1.json");
    change(&file, |join| join["contract"] = "v2".into());
    let tree = fleet.host.made("two", "echo release 2 \"$@\"");
    let note = "release 1 failed at h4; restore its worker";
    let words = ["tool", "v2", &tree, "says", "--urgent", note];
    fleet.publish("ship", &words);
    let joined = fleet.on(1, &["join", file.to_str().unwrap()]);
    assert!(joined.status.success(), "{joined:?}");
    assert_eq!(fleet.work(1, 5), "release 2 x");
    fleet.reports(1);
    fleet.expect(&[["h1", "c1", DAY, "tool", first, DAY]]);
    let row = fleet.owed(true)["c1"].clone();
    is(&row, "unknown", "the campaign runs release 2");
    fleet.publish("stop", &["tool", "2", "it loses rows"]);
    fleet.reports(1);
    let row = fleet.owed(true)["c1"].clone();
    is(&row, "failed", "release 1 does not fit: ");
    assert_eq!(fleet.work(1, 1), "release 2 x");
}

#[test]
fn a_failure_ahead_of_the_present_join_refuses_nothing() {
    let fleet = Fleet::new();
    let host = &fleet.host;
    let first = body(&host.dir.join("channel/tool/releases/1.json"));
    let first = first["release"]["digest"].as_str().unwrap();
    fleet.ship(2, "*");
    fleet.pass(1);
    assert_eq!(fleet.work(1, 5), "release 2 x");
    let later = "\"$TREE/bin/tool\" probe | grep '^release 2'";
    script(&host.dir.join("later"), later);
    let file = host.dir.join("c1.json");
    let joins = |check: &str| {
        change(&file, |join| join["checks"]["says"] = check.into());
        let out = fleet.on(1, &["join", file.to_str().unwrap()]);
        assert!(out.status.success(), "{out:?}");
    };
    joins("later");
    fleet.publish("stop", &["tool", "2", "it loses rows"]);
    fleet.reports(1);
    fleet.expect(&[["h1", "c1", DAY, "tool", first, DAY]]);
    is(&fleet.owed(true)["c1"], "failed", "release 1 failed once");
    let words = host.dir.join("said/c1");
    directory(&words).unwrap();
    std::os::unix::fs::symlink(host.dir.join("said"), host.dir.join("store-1/words")).unwrap();
    let hold = words.join("KIT-STORE-HOLD");
    fs::write(&hold, "").unwrap();
    joins("says");
    fleet.reports(1);
    let row = fleet.owed(true)["c1"].clone();
    is(&row, "unknown", "the campaign runs release 2");
    fs::remove_file(&hold).unwrap();
    fleet.reports(1);
    is(&fleet.owed(true)["c1"], "current", "release 1 stands");
}

#[test]
fn a_host_gives_the_number_of_the_release_that_it_refuses() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.pass();
    host.ship("echo broken");
    host.pass();
    let refuses = || {
        let data = host.ok(&["status", "--json", &host.path("store")]);
        let data: Value = serde_json::from_str(&data).unwrap();
        data["campaigns"][0]["refuses"].as_u64()
    };
    assert_eq!(refuses(), Some(2));
    let selection = "store/store/made.tool/subscriptions/made/tool/selection.json";
    let selection = host.dir.join(selection);
    let whole = json_at(&selection);
    for (name, value, seen) in [
        ("slow", json!(1), None),
        ("slow", json!(2), Some(2)),
        ("interrupted", json!(true), None),
        ("generation", json!(1000), None),
        ("at", json!("2026-01-01T00:00:00.000Z"), None),
    ] {
        let mut own = whole.clone();
        own["failure"][name] = value;
        fs::write(&selection, own.to_string()).unwrap();
        assert_eq!(refuses(), seen, "{name}");
    }
    let file = host.dir.join("made.json");
    change(&file, |join| join["contract"] = "v2".into());
    host.top(&["join", file.to_str().unwrap()], 0);
    assert_eq!(refuses(), Some(2));
}

/// Rejects a list that takes `-` for an end, one where a single new row stands for two lost ones, and one that lets a word of an
/// end win over a word that the campaign runs.
#[test]
fn a_row_ends_by_a_plain_word_and_a_moved_row_stands_for_one() {
    let (fleet, _) = five_pages();
    let file = fleet.host.dir.join("expected");
    let line = |host: &str, end: &str| format!("{host}\tone\t{DAY}\tpage\t-\t-{end}\n");
    fs::write(&file, line("h1", "\t-")).unwrap();
    assert_eq!(fleet.owed(true)["one"]["state"], "current");
    fs::write(&file, line("h1", "\tended") + &line("h1", "")).unwrap();
    assert_eq!(fleet.owed(false)["one"]["state"], "current");
    let earlier = fleet.host.path("earlier");
    fs::write(&earlier, line("h1", "") + &line("h2", "")).unwrap();
    fs::write(&file, line("h3", "")).unwrap();
    let (status, said) = fleet.owed_says(&["--before", &earlier]);
    assert_eq!(status, Some(1), "{said}");
    assert!(
        said.contains("2 rows: ") && said.contains("one page at h2"),
        "{said}"
    );
    // The page goes to a host that had another kit of the campaign.
    let tool = format!("h2\tone\t{DAY}\ttool\t-\t-\n");
    fs::write(&earlier, line("h1", "") + &tool).unwrap();
    fs::write(&file, line("h2", "") + &tool).unwrap();
    let (status, said) = fleet.owed_says(&["--before", &earlier]);
    assert_eq!(status, Some(0), "{said}");
    assert!(
        said.contains("2 rows: ") && !said.contains("at h1"),
        "{said}"
    );
    // That host had the campaign ahead of the name of its kit, so nothing has moved.
    fs::write(&earlier, line("h1", "") + &tool.replace("tool", "-")).unwrap();
    fs::write(&file, line("h2", "")).unwrap();
    let (status, said) = fleet.owed_says(&["--before", &earlier]);
    assert_eq!(status, Some(1), "{said}");
    assert!(said.contains("one page at h1"), "{said}");
}

/// Release 2 is stopped, and release 3 is the way back from it. Rejects a list that calls a tree owed which was approved between
/// the two.
#[test]
fn an_approval_from_before_the_way_back_owes_nothing() {
    let (fleet, _) = five_pages();
    let [second, third] = ["second", "third"].map(|name| fleet.draft(name, name));
    fleet.ship_draft(&second, &["--stages", "h1 / *"]);
    let wait = || std::thread::sleep(Duration::from_millis(1100));
    wait();
    let between = ago(0);
    wait();
    fleet.publish("stop", &["page", "2", "it loses a word"]);
    let owed = |at: &str| {
        fleet.expect(&[["h2", "two", DAY, "page", &third, at]]);
        fleet.owed(true)["two"].clone()
    };
    is(&owed(&between), "unknown", "release 3 was shipped later");
    is(&owed(&ago(-1)), "owed", "Release 3 of");
    fleet.expect(&[["h1", "one", DAY, "page", "-", "-"]]);
    let why = "release 1 stands. Release 2 was stopped at";
    is(&fleet.owed(true)["one"], "current", why);
}

/// One of two channel files does not read. Rejects a call that lists nothing then, and one that takes a host of the unread channel
/// for one with no store.
#[test]
fn a_channel_file_that_does_not_read_costs_no_row() {
    let (fleet, first) = five_pages();
    fleet.expect(&[
        ["h1", "one", DAY, "page", &first, DAY],
        ["far", "nine", DAY, "page", &first, DAY],
    ]);
    let files = format!(
        "{},{}",
        fleet.host.path("absent.json"),
        fleet.host.path("channel.json")
    );
    let mut command = fleet.host.command();
    let out = command
        .args(["owed", &fleet.host.path("expected"), &files, "--json"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let said: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(said["complete"], false);
    let rows = said["rows"].as_array().unwrap();
    is(&rows[0], "unknown", "absent.json");
    assert_eq!(rows[0]["campaign"], "nine");
    is(&rows[1], "current", "release 1 stands");
}

/// Rejects `current` for a host whose store runs a later program than the approved release.
#[test]
fn a_store_that_runs_the_program_of_its_setup_runs_no_release() {
    let fleet = Fleet::new();
    let report = fleet.host.dir.join("channel/hosts/h1.json");
    let mut row = json_at(&report)["campaigns"][0].clone();
    row["subscription"] = json!({"campaign": "this-host", "kit": "kit-store"});
    let line = "this-host kit-store: runs the program that setup laid, version 0.3.11. release 1 is an earlier build, so a later one takes its place";
    change(&report, |report| {
        report["campaigns"] = json!([row]);
        report["lines"] = json!([line]);
    });
    let mut head = body(&fleet.host.dir.join("channel/head.json"));
    head["kits"]["kit-store"] = head["kits"]["tool"].clone();
    sign_head(&fleet.host, &head);
    fleet.expect(&[["h1", "this-host", DAY, "kit-store", "-", "-"]]);
    is(
        &fleet.owed(true)["this-host"],
        "unknown",
        "runs the program that setup laid",
    );
    change(&report, |report| {
        let row = &mut report["campaigns"][0];
        (row["release"], row["exercised_digest"]) = (3.into(), "0".repeat(64).into());
        (row["refuses"], row["misfit"]) = (1.into(), "it lacks the checks more".into());
    });
    is(
        &fleet.owed(true)["this-host"],
        "failed",
        "a later one takes its place. release 1 does not fit: it lacks the checks more",
    );
    // The join is there from setup on, and its line names the store alone.
    change(&report, |report| {
        report["campaigns"] = json!([]);
        report["lines"] =
            json!(["the store runs the program that setup laid: no release of it has arrived yet"]);
    });
    is(
        &fleet.owed(true)["this-host"],
        "on-its-way",
        "is this host's to take",
    );
}

/// A build passes its checks and fails its first pass, so the one before it runs. Rejects `current` for the build that failed.
#[test]
fn a_store_whose_new_program_failed_in_use_does_not_run_it() {
    let fleet = Fleet::new();
    let report = fleet.host.dir.join("channel/hosts/h1.json");
    let row = json_at(&report)["campaigns"][0].clone();
    let mut head = body(&fleet.host.dir.join("channel/head.json"));
    head["kits"]["kit-store"] = head["kits"]["tool"].clone();
    sign_head(&fleet.host, &head);
    fleet.expect(&[["h1", "this-host", DAY, "kit-store", "-", "-"]]);
    let seen = |program: &Value, faults: Value| {
        change(&report, |report| {
            let mut row = row.clone();
            row["subscription"] = json!({"campaign": "this-host", "kit": "kit-store"});
            report["campaigns"] = json!([row]);
            report["lines"] = json!(["this-host kit-store: runs release 1, the newest"]);
            report["program"] = program.clone();
            report["faults"] = faults.clone();
        });
        fleet.owed(true)["this-host"].clone()
    };
    is(
        &seen(&row["exercised_digest"], json!({})),
        "current",
        "release 1 stands",
    );
    let other = json!("0".repeat(64));
    let why = "release 1 of the store failed its first pass";
    is(
        &seen(&other, json!({"own program": [DAY, why]})),
        "failed",
        why,
    );
    is(
        &seen(&other, json!({})),
        "unknown",
        "the store runs another program",
    );
    // A campaign can have the same kit, and the store's own program says nothing about it.
    change(&report, |report| {
        report["campaigns"][0]["subscription"]["campaign"] = "one".into();
        report["lines"] = json!(["one kit-store: runs release 1, the newest"]);
    });
    fleet.expect(&[["h1", "one", DAY, "kit-store", "-", "-"]]);
    is(&fleet.owed(true)["one"], "current", "release 1 stands");
}

/// Rejects a list that cannot read an approved tree below a home that is a link.
#[test]
fn an_approved_tree_is_read_through_a_link() {
    let (fleet, first) = five_pages();
    let link = fleet.host.dir.join("home");
    std::os::unix::fs::symlink(Path::new(&first).parent().unwrap(), &link).unwrap();
    let place = link.join(Path::new(&first).file_name().unwrap());
    fleet.expect(&[["h1", "one", DAY, "page", place.to_str().unwrap(), DAY]]);
    is(&fleet.owed(true)["one"], "current", "release 1 stands");
}

/// Rejects `owed` for a first release that the file does not date.
#[test]
fn an_undated_tree_of_a_kit_without_a_release_is_not_owed() {
    let (fleet, _) = five_pages();
    let mut head = body(&fleet.host.dir.join("channel/head.json"));
    head["kits"].as_object_mut().unwrap().remove("page");
    sign_head(&fleet.host, &head);
    fs::remove_dir_all(fleet.host.dir.join("channel/page")).unwrap();
    let tree = fleet.draft("next", "next");
    let owed = |at: &str| {
        fleet.expect(&[["h1", "one", DAY, "page", &tree, at]]);
        fleet.owed(true)["one"].clone()
    };
    is(&owed("-"), "unknown", "does not date the approved tree");
    is(&owed(&ago(1)), "owed", "no release of this kit was shipped");
}

/// Rejects a list that reads the tree at the path of an approved digest, one that cuts a path at its colon, and one that takes an
/// upper-case digest for another tree.
#[test]
fn a_digest_with_a_path_is_judged_by_the_digest_alone() {
    let (fleet, first) = five_pages();
    let [second, other] = ["a tree: the second", "other"].map(|name| fleet.draft(name, name));
    let [old, new] = [&first, &second].map(|tree| fleet.digest(tree));
    let gone = fleet.host.path("gone");
    let now = ago(-1);
    fleet.expect(&[
        ["h1", "one", DAY, "page", &format!("{old}:{gone}"), DAY],
        [
            "h2",
            "two",
            DAY,
            "page",
            &format!("{}:{other}", old.to_uppercase()),
            DAY,
        ],
        ["h3", "three", DAY, "page", &format!("{new}:{second}"), &now],
        ["h4", "four", DAY, "page", &format!("{new}:{gone}"), &now],
        ["h5", "five", DAY, "page", &format!("{new}:{other}"), &now],
    ]);
    let rows = fleet.owed(true);
    for name in ["one", "two"] {
        is(&rows[name], "current", "release 1 stands");
    }
    for name in ["three", "four", "five"] {
        is(&rows[name], "owed", "the approved tree is not shipped");
    }
    assert_eq!(
        (&rows["three"]["approved"], &rows["three"]["tree"]),
        (&json!(new), &json!(second))
    );
}

/// Rejects a list that takes a relative path or a part of a digest for an approval, and an answer that leaves open which of the two is
/// wrong.
#[test]
fn a_half_written_approval_is_a_fault_that_names_the_wrong_half() {
    let (fleet, first) = five_pages();
    let digest = fleet.digest(&first);
    let short = &digest[1..];
    for (approved, why) in [
        (
            format!("{digest}:trees/first"),
            "has no absolute path behind its digest",
        ),
        (
            format!("{digest}:"),
            "has no absolute path behind its digest",
        ),
        (
            format!("{short}:{first}"),
            "has no digest of 64 hexadecimal characters ahead of its colon",
        ),
        (
            short.to_owned(),
            "is no digest of a tree and no absolute path",
        ),
    ] {
        fleet.expect(&[["h1", "one", DAY, "page", &approved, DAY]]);
        let (status, said) = fleet.owed_says(&[]);
        assert_eq!(status, Some(1), "{said}");
        let fault = format!("line 1: {approved:?} {why}");
        assert!(said.contains(&fault), "{said}");
        assert!(said.contains("unknown: one page at h1"), "{said}");
    }
}

/// Rejects a list that takes two forms of one approved tree for rivals, one that makes a doubled line of them unknown, and one that
/// drops the path of the second line.
#[test]
fn one_tree_in_three_forms_has_no_rival() {
    let (fleet, _) = five_pages();
    let tree = fleet.draft("second", "second");
    let digest = fleet.digest(&tree);
    let both = format!("{digest}:{tree}");
    let now = ago(-1);
    fleet.expect(&[
        ["h1", "one", DAY, "page", &digest, &now],
        ["h2", "two", DAY, "page", &tree, &now],
        ["h3", "three", DAY, "page", &both, &now],
    ]);
    for row in fleet.owed(true).values() {
        is(row, "owed", "the approved tree is not shipped");
    }
    for (first, second) in [(&digest, &both), (&both, &digest)] {
        fleet.expect(&[
            ["h1", "one", DAY, "page", first, &now],
            ["h1", "one", DAY, "page", second, &now],
        ]);
        let row = &fleet.owed(false)["one"];
        is(row, "owed", "the approved tree is not shipped");
        assert_eq!(row["tree"], tree);
    }
}

/// One campaign has two lines that approve two trees at one time, or one tree at two paths. Rejects a list that takes the first line
/// for the word.
#[test]
fn a_doubled_line_that_approves_two_things_approves_none() {
    let (fleet, _) = five_pages();
    let [one, two] = ["one", "two"].map(|name| fleet.draft(name, name));
    let twin = fleet.draft("twin", "one");
    let with = |tree: &str| format!("{}:{tree}", fleet.digest(tree));
    let (now, gone) = (ago(-1), format!("{}:/gone", fleet.digest(&one)));
    assert_eq!(fleet.digest(&one), fleet.digest(&twin));
    for (first, second) in [
        (with(&one), with(&two)),
        (fleet.digest(&one), fleet.digest(&two)),
        (fleet.digest(&one), with(&two)),
        (gone, with(&one)),
        (with(&one), twin.clone()),
        (with(&one), one.clone()),
        (one.clone(), with(&one)),
    ] {
        fleet.expect(&[
            ["h1", "one", DAY, "page", &first, &now],
            ["h1", "one", DAY, "page", &second, &now],
        ]);
        let row = &fleet.owed(false)["one"];
        assert_eq!(
            (&row["state"], &row["tree"]),
            (&json!("unknown"), &Value::Null),
            "{first} {second}"
        );
    }
}
