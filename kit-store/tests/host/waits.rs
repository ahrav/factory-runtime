//! For a waiting release, `fleet --json` reports the wait kind from the host report or infers it from the reported reason.

use super::*;

/// `outcome.json` gives a frozen candidate the kind `publisher`, one behind another of its kit `release`, one that waits for an unreadable
/// report `host`, and one whose check exits with status 2 `unknown`. For a shipped candidate, looking up `kind` yields `Value::Null`.
#[test]
fn a_candidate_that_waits_in_the_inbox_says_for_whom() {
    let (fleet, _) = owed::five_pages();
    fleet.publish("freeze", &["a bad week"]);
    let first = fleet.hand_page(&fleet.draft("a", "a"));
    let second = fleet.hand_page(&fleet.draft("b", "b"));
    let kinds = |more: &[&str]| {
        fleet.gate_with(|_| {}, more);
        [&first, &second].map(|place| gate::outcome(place)["kind"].clone())
    };
    assert_eq!(kinds(&[]), ["publisher", "release"]);
    change(&first.join("outcome.json"), |outcome| {
        outcome.as_object_mut().unwrap().remove("kind");
    });
    assert_eq!(kinds(&[]), ["publisher", "release"]);
    fleet.publish("lift", &[]);
    let report = fleet.host.dir.join("channel/hosts/h3.json");
    let whole = fs::read(&report).unwrap();
    fs::remove_dir_all(fleet.host.dir.join("channel.json.reports")).unwrap();
    fs::write(&report, "{").unwrap();
    assert_eq!(kinds(&[]), ["host", "release"]);
    fs::write(&report, whole).unwrap();
    script(&fleet.host.dir.join("asks"), "exit 2");
    let asks = ["--check", &fleet.host.path("asks")];
    assert_eq!(kinds(&asks), ["unknown", "release"]);
    kinds(&[]);
    assert_eq!(gate::outcome(&first)["outcome"], "shipped");
    assert_eq!(gate::outcome(&first)["kind"], Value::Null);
}

/// On `h1`, `one` waits for time and `two` needs a hand. The host row reports `kind: hand` and `waits[0].why` describes the conflict in `two`,
/// while `advance` prints the sentence of `one`.
#[test]
fn a_host_has_the_kind_of_its_worst_campaign() {
    let fleet = pages(&[&["one", "two"], &[], &[], &[], &[]]);
    let first = fleet.draft("first", "first");
    fleet.ship_draft(&first, &["--urgent", "the first", "--rest", "1"]);
    fleet.pass(1);
    let page = fleet.host.dir.join("text/two/page/PAGE.md");
    fs::write(&page, "mine").unwrap();
    fs::set_permissions(&page, Permissions::from_mode(0o644)).unwrap();
    let second = fleet.draft("second", "second");
    fleet.ship_draft(&second, &["--stages", "h1", "--rest", "60"]);
    fleet.pass(1);
    let row = fleet.host.row("page", 2);
    let waits = row["waits"].as_array().unwrap();
    assert_eq!((waits.len(), &row["kind"]), (1, &json!("hand")), "{row}");
    let why = waits[0]["why"].as_str().unwrap();
    let both = "h1: its files wait: the campaign and this release both changed";
    assert!(why.starts_with(both), "{row}");
    let first = row["why"][0].as_str().unwrap();
    assert!(first.starts_with("h1: its files stand since "), "{row}");
    let said = fleet.advance();
    let line = format!("page release 2 waits at h1: {first}");
    assert!(said.contains(&line), "{said}");
    assert!(!said.contains("both changed"), "{said}");
}

/// A campaign hold gives unstarted checks the kind `campaign`, and a failed write of a `stop` gives them `hand`.
#[test]
fn checks_that_nobody_starts_name_who_holds_them() {
    let host = Host::new();
    fs::create_dir_all(host.dir.join("said/made")).unwrap();
    std::os::unix::fs::symlink(host.dir.join("said"), host.dir.join("store/words")).unwrap();
    host.ship("echo release one");
    host.pass();
    let [channel, key] = ["channel.json", "key"].map(|name| host.path(name));
    host.ok(&["sign", &channel, &key, "tool"]);
    let hold = host.dir.join("said/made/KIT-STORE-HOLD");
    fs::write(&hold, "").unwrap();
    host.ship("echo release two");
    host.pass();
    let why = "its checks have not ended";
    host.waits(("tool", 2), "campaign", "unknown", why);
    fs::remove_file(hold).unwrap();
    host.pass();
    host.waits(("tool", 2), "time", "time", "0 of 5 uses since ");

    let whole = signed();
    whole.test("ready", "exit 1");
    whole.next("2");
    whole.host.pass();
    whole.publish(&["stop", "camp", "2", "a doubt"]);
    whole.next("4");
    let checks = whole.host.dir.join("store/checks/whole/camp");
    fs::set_permissions(&checks, Permissions::from_mode(0o500)).unwrap();
    let said = whole.host.pass();
    fs::set_permissions(&checks, Permissions::from_mode(0o700)).unwrap();
    assert!(said.contains("until the stop is kept"), "{said}");
    whole.host.waits(("camp", 4), "hand", "unknown", why);
}

impl Host {
    fn row_in(&self, files: &str, kit: &str, release: u64) -> Value {
        let mut command = self.command();
        let out = command.args(["fleet", files, "--json"]).output().unwrap();
        let said: Value = serde_json::from_slice(&out.stdout).unwrap();
        let mut rows = said["channels"][0]["trials"].as_array().unwrap().iter();
        let row =
            rows.find(|row| row["kit"] == kit && row["trial"]["release"]["generation"] == release);
        row.unwrap().clone()
    }

    fn row(&self, kit: &str, release: u64) -> Value {
        self.row_in(&self.path("channel.json"), kit, release)
    }

    /// `row_by_sentence` exercises wait-kind inference from the host's reported reason.
    #[track_caller]
    fn row_by_sentence(&self, host: &str, kit: &str, release: u64) -> Value {
        let report = self.dir.join(format!("channel/hosts/{host}.json"));
        let whole = fs::read(&report).unwrap();
        change(&report, |report| {
            for trial in report["trials"].as_array_mut().unwrap() {
                let trial = trial.as_object_mut().unwrap();
                for name in ["kind", "begun"] {
                    trial.remove(name);
                }
            }
        });
        let row = self.row(kit, release);
        fs::write(&report, whole).unwrap();
        row
    }

    #[track_caller]
    fn waits(&self, (kit, release): (&str, u64), kind: &str, sentence: &str, why: &str) -> Value {
        let row = self.row(kit, release);
        let all = row["waits"].as_array().unwrap();
        assert_eq!(all.len(), 1, "{row}");
        assert_eq!([&row["verdict"], &row["kind"]], ["waits", kind], "{row}");
        assert_eq!(all[0]["kind"], kind, "{row}");
        assert_eq!(row["why"], json!([all[0]["why"]]), "{row}");
        assert!(all[0]["why"].as_str().unwrap().contains(why), "{row}");
        let host = all[0]["host"].as_str().unwrap();
        assert!(all[0]["since"].is_string(), "{row}");
        let earlier = self.row_by_sentence(host, kit, release);
        assert_eq!(earlier["kind"], sentence, "{earlier}");
        assert_eq!(earlier["why"], row["why"]);
        all[0].clone()
    }
}

/// A missing, stale, or unreadable host report yields wait kind `host`. An unrecognized sentence or kind yields `unknown`.
#[test]
fn a_host_that_says_nothing_of_the_release_is_named_so() {
    let (fleet, _) = owed::five_pages();
    let second = fleet.draft("second", "second");
    fleet.ship_draft(&second, &["--stages", "h1 / *", "--rest", "60"]);
    fleet.pass(1);
    let report = fleet.host.dir.join("channel/hosts/h1.json");
    let whole = fs::read(&report).unwrap();
    type Change = fn(&mut Value);
    let old = "2026-12-20T10:00:00.000Z";
    let none: Change = |report| report["trials"] = json!([]);
    let cases: [(&str, &str, Option<&str>, Change); 8] = [
        ("host", "no report since ", Some(old), |report| {
            report["at"] = "2026-12-20T10:00:00.000Z".into();
        }),
        ("host", "the record of a join", Some(old), |report| {
            report["faults"]["joins"] = json!(["2026-12-20T10:00:00.000Z", "cut"]);
        }),
        ("host", "its store reads no head", None, |report| {
            report.as_object_mut().unwrap().remove("head");
        }),
        ("time", "no word on this release yet", None, none),
        ("hand", "no word on this release yet", None, |report| {
            for name in ["trials", "campaigns", "kits"] {
                report[name] = json!([]);
            }
        }),
        ("unknown", "a new reason", None, |report| {
            let trial = report["trials"][0].as_object_mut().unwrap();
            trial.insert("why".into(), "a new reason".into());
            trial.remove("kind");
        }),
        ("unknown", "its files stand", None, |report| {
            report["trials"][0]["kind"] = "a later kind".into();
        }),
        ("unknown", "its checks have not ended", None, |report| {
            let trial = report["trials"][0].as_object_mut().unwrap();
            trial.insert("why".into(), "its checks have not ended".into());
            trial.remove("kind");
        }),
    ];
    let one = |kind: &str, why: &str, since: Option<&str>| {
        let row = fleet.host.row("page", 2);
        assert_eq!(row["kind"], kind, "{why}: {row}");
        assert_eq!(row["waits"].as_array().unwrap().len(), 1, "{row}");
        let wait = &row["waits"][0];
        assert_eq!([&wait["host"], &wait["kind"]], ["h1", kind], "{row}");
        assert!(wait["why"].as_str().unwrap().contains(why), "{row}");
        assert!(since.is_none_or(|since| wait["since"] == since), "{row}");
    };
    for (kind, why, since, form) in cases {
        change(&report, form);
        one(kind, why, since);
        fs::write(&report, &whole).unwrap();
    }
    let head = fleet.host.dir.join("channel/head.json");
    let mut staged = body(&head);
    staged["kits"]["page"]["staged"]["since"] = ago(30).into();
    sign_head(&fleet.host, &staged);
    change(&report, none);
    one("unknown", "no word on this release yet", None);
    fs::write(&report, "{").unwrap();
    one("host", "", None);
    fs::remove_file(&report).unwrap();
    fs::remove_dir_all(fleet.host.dir.join("channel.json.reports")).unwrap();
    one("host", "no report", None);
}

#[test]
fn a_release_has_the_kind_of_its_worst_host() {
    let (fleet, _) = owed::five_pages();
    let page = fleet.host.dir.join("text/three/page/PAGE.md");
    fs::write(&page, "mine").unwrap();
    fs::set_permissions(&page, Permissions::from_mode(0o644)).unwrap();
    let second = fleet.draft("second", "second");
    fleet.ship_draft(&second, &["--urgent", "all at once", "--rest", "60"]);
    fleet.round();
    let row = fleet.host.row("page", 2);
    assert_eq!(row["kind"], "hand", "{row}");
    let waits = row["waits"].as_array().unwrap();
    let kinds: Vec<_> = waits.iter().map(|wait| &wait["kind"]).collect();
    assert_eq!(kinds, ["time", "time", "hand", "time", "time"], "{row}");
    let whys: Vec<_> = waits.iter().map(|wait| wait["why"].clone()).collect();
    assert_eq!(row["why"], json!(whys));
    let said = fleet.advance();
    let whys: Vec<_> = whys.iter().map(|why| why.as_str().unwrap()).collect();
    let line = format!("page release 2 waits at *: {}", whys.join("; "));
    assert!(said.contains(&line), "{said}");
}

fn signed() -> Whole {
    let whole = words::spoken();
    whole.publish(&["sign", "camp"]);
    whole
}

/// When a trial omits `kind`, an unreadable campaign word implies `hand` even if `why` reports an expiry.
#[test]
fn a_word_that_nobody_can_read_needs_a_hand() {
    let whole = signed();
    let shut = "/x/said is closed to others (mode 600), so nobody reads it";
    let line = format!("{shut} and it holds each lay. A word of the campaign needs mode 644");
    whole.test("ready", &format!("echo '{line}'; exit 1"));
    whole.next("2");
    whole.host.pass();
    let camp = |sentence: &str, why: &str| whole.host.waits(("camp", 2), "hand", sentence, why);
    camp("unknown", shut);
    let report = whole.host.dir.join("channel/hosts/made-host.json");
    let word = "keeps the campaign's word: KIT-STORE-HOLD of TIME";
    let end = "until TIME. It ends by itself then, or sooner with a file KIT-STORE-FREE-...";
    for why in [
        format!("{word} ({shut}) holds each lay. It ends with a file KIT-STORE-FREE-..."),
        format!("{word} ({shut}) holds each lay {end}"),
        format!("the campaign's words do not read: {line}"),
    ] {
        change(&report, |report| {
            let trials = report["trials"].as_array_mut().unwrap();
            let trial = trials.iter_mut().find(|trial| trial["release"] == 2);
            let trial = trial.unwrap().as_object_mut().unwrap();
            trial.insert("why".into(), format!("its files wait: {why}").into());
            trial.remove("kind");
        });
        camp("hand", &why);
    }
}

/// After the campaign changes directories, the first host pass reports `time`. The next pass reports `publisher` because the directory lacks
/// two release files.
#[test]
fn a_campaign_that_changes_its_directory_waits_for_the_next_release() {
    let whole = moving();
    whole.fold("kit.2", &[]);
    let camp = |kind: &str, why: &str| whole.host.waits(("camp", 2), kind, kind, why);
    whole.host.pass();
    camp("time", "the campaign has gone on to another directory");
    whole.host.pass();
    camp("publisher", "2 of its files are left out of the directory");
    let whole = moving();
    whole.points("");
    whole.host.pass();
    let camp = |kind: &str, why: &str| whole.host.waits(("camp", 2), kind, kind, why);
    let wait = camp("hand", "a fault since ");
    let since = wait["since"].as_str().unwrap();
    assert!(wait["why"].as_str().unwrap().contains(since), "{wait}");
}

/// Release 2 has kind `release` while release 3 is on trial at the same host. Once `stop` ends release 3, the old report yields `unknown`.
#[test]
fn an_earlier_release_waits_for_a_later_one_only_while_that_is_on_trial() {
    let both = || {
        let whole = signed();
        for text in ["2", "3"] {
            whole.next(text);
            whole.host.pass();
        }
        whole
    };
    let whole = both();
    let camp =
        |kind: &str, sentence: &str, why: &str| whole.host.waits(("camp", 2), kind, sentence, why);
    camp("release", "release", "a later release is in use here");
    assert_eq!(whole.host.row("camp", 3)["kind"], "time");
    whole.say("KIT-STORE-HOLD", "", 60);
    whole.publish(&["stop", "camp", "3", "a doubt"]);
    camp("unknown", "unknown", "a later release is in use here");
    whole.host.pass();
    assert_eq!(whole.host.row("camp", 2)["kind"], "campaign");

    let whole = both();
    whole.say("KIT-STORE-HARM", "back: camp 1\n", 5);
    whole.host.pass();
    let why = "this campaign alone goes back to release 1, by ";
    let host = &whole.host;
    host.waits(("camp", 2), "publisher", "publisher", why);
    let row = host.row("camp", 3);
    assert_eq!(row["verdict"], "failed", "{row}");
    assert_eq!([&row["kind"], &row["waits"]], [&Value::Null, &json!([])]);
}

/// The host reports campaign holds as `campaign`, timed holds as `time`, conflicts as `hand`, and a `ready` process killed by SIGKILL as
/// `unknown`.
#[test]
fn each_reason_of_a_lay_names_who_ends_it() {
    let whole = signed();
    let camp =
        |kind: &str, sentence: &str, why: &str| whole.host.waits(("camp", 2), kind, sentence, why);
    let hold = whole.say("KIT-STORE-HOLD", "", 60);
    whole.next("2");
    whole.host.pass();
    camp(
        "campaign",
        "campaign",
        "keeps the campaign's word: KIT-STORE-HOLD of",
    );
    let timed = format!("KIT-STORE-TIMED-UNTIL-{}Z", &ago(-30)[..16]);
    let timed = whole.say(&timed, "", 60);
    fs::remove_file(hold).unwrap();
    whole.host.pass();
    camp("time", "time", "It ends by itself then");
    let said = whole.host.dir.join("said/whole");
    fs::set_permissions(&said, Permissions::from_mode(0o000)).unwrap();
    whole.host.pass();
    fs::set_permissions(&said, Permissions::from_mode(0o755)).unwrap();
    camp("hand", "hand", "the campaign's words do not read");
    let pins = whole.say("KIT-STORE-PINS", "a\tthe look\tit ends\n", 60);
    fs::remove_file(timed).unwrap();
    whole.host.pass();
    camp("campaign", "campaign", "keeps the campaign's pins");
    let shut = whole.host.dir.join("shut");
    fs::write(&shut, "").unwrap();
    fs::set_permissions(&shut, Permissions::from_mode(0o600)).unwrap();
    let asks = format!("\"$KIT_STORE\" holds {}", shut.display());
    let cases = [
        ("time", "echo keeps; echo a run is at work; exit 1"),
        ("time", "echo later 2099-12-26T08:00Z a set; exit 1"),
        ("time", "exit 1"),
        ("campaign", "echo a line; echo keeps the evening; exit 1"),
        ("hand", &asks),
        (
            "unknown",
            "printf '%02000d\\n' 0; echo keeps the evening; exit 1",
        ),
        ("unknown", "kill -9 $$"),
        ("time", "echo a run is at work; exit 1"),
    ];
    for (n, (kind, ready)) in cases.into_iter().enumerate() {
        whole.test("ready", ready);
        if n == 0 {
            fs::remove_file(&pins).unwrap();
        }
        whole.host.pass();
        camp(kind, "unknown", "its files wait: ");
    }
    let since = ago(26 * 60);
    let record = whole.host.dir.join("store/lays/whole.camp.json");
    change(&record, |held| {
        held["refusal"]["since"] = since.clone().into();
    });
    assert!(whole.host.pass().contains("fault since"));
    let wait = camp("hand", "unknown", "a run is at work");
    assert_eq!(wait["since"], since);
    change(&record, |held| {
        held["refusal"]["since"] = ago(1).into();
    });

    let run = whole.host.dir.join("run");
    let order = format!("[ {} = \"$now\" ]", &words::sha256_of("1")[..16]);
    script(&run.join("order.sh"), &order);
    fs::set_permissions(&run, Permissions::from_mode(0o755)).unwrap();
    let look = json!({"places": [run]});
    whole.renew(&[("ready", Value::Null), ("search", look)]);
    let why = "a program of the campaign holds the sum";
    camp("campaign", "campaign", why);
    whole.waits_for("KIT-STORE-GO");
    camp("campaign", "campaign", "waits for the campaign's go");
    whole.has("a", "mine");
    whole.host.pass();
    let why = "the campaign and this release both changed a";
    camp("hand", "hand", why);
}

/// Nonnumeric `used` output puts the release in a `hand` wait. Its `since` timestamp stays fixed across passes while the wait persists.
#[test]
fn a_release_in_use_waits_for_time_until_its_count_fails() {
    let whole = signed();
    whole.next("2");
    whole.host.pass();
    let camp = |kind: &str, why: &str| whole.host.waits(("camp", 2), kind, kind, why);
    let wait = camp("time", "its files stand since ");
    let since = wait["since"].as_str().unwrap();
    assert!(wait["why"].as_str().unwrap().contains(since), "{wait}");
    whole.test("used", "echo 3");
    camp("time", "3 of 5 uses since ");
    whole.test("used", "echo many");
    let begun = || {
        let state = json_at(&whole.host.dir.join("store/state.json"));
        let trials = state["trials"].as_object().unwrap().values();
        let mut trials = trials.filter(|trial| trial["release"] == 2);
        let trial = trials.next().unwrap();
        ["at", "begun"].map(|name| trial[name].clone())
    };
    let [at, first] = begun();
    assert_eq!(
        camp("hand", "`used` printed no count: many")["since"],
        first
    );
    std::thread::sleep(Duration::from_millis(5));
    whole.host.pass();
    let [later, second] = begun();
    assert_eq!(second, first);
    assert_ne!(later, at);
}

/// A missing release archive yields a `channel` wait. After `store/joins/head` is set to `900`, the wait kind changes from `time` to
/// `channel`.
#[test]
fn a_host_that_the_channel_fails_waits_for_the_channel() {
    let whole = signed();
    whole.next("2");
    let archive = whole.host.archive("camp", 2);
    let away = whole.host.dir.join("away");
    fs::rename(&archive, &away).unwrap();
    whole.host.pass();
    let camp = |kind: &str, why: &str| whole.host.waits(("camp", 2), kind, kind, why);
    camp("channel", "release 2 did not arrive: ");
    fs::rename(&away, &archive).unwrap();
    whole.host.pass();
    camp("time", "its files stand since ");
    fs::write(whole.host.dir.join("store/joins/head"), "900").unwrap();
    std::thread::sleep(Duration::from_millis(5));
    whole.host.pass();
    camp("channel", "its files stand since ");
}

/// While the campaign runs its own revision of release 1, the freeze gives release 2 the wait kind `publisher`. On the host pass after `lift`,
/// release 2 has wait kind `hand`.
#[test]
fn a_conflict_behind_the_campaigns_own_revision_needs_a_hand() {
    let whole = signed();
    let strict = whole.host.dir.join("strict");
    script(&strict, "! grep -q 2 \"$TREE/a\"");
    whole.renew(&[("checks", json!({"reads": "strict"}))]);
    whole.next("2");
    whole.host.pass();
    whole.publish(&["freeze", "a doubt"]);
    whole.has("a", "mine");
    whole.revise();
    whole.host.pass();
    script(&strict, "exit 0");
    whole.renew(&[]);
    let row = whole.host.row("camp", 2);
    let why = "made-host: the campaign runs its own revision of release 1";
    assert_eq!(row["why"], json!([why]), "{row}");
    assert_eq!(row["kind"], "publisher", "{row}");
    whole.publish(&["lift"]);
    whole.host.pass();
    whole.host.waits(("camp", 2), "hand", "unknown", why);
}

/// `kind` and `begun` together add less than 100 bytes per trial on average across the 48 trials.
#[test]
fn a_report_with_many_waits_stays_short() {
    let names: Vec<_> = (0..12).map(|n| format!("campaign-{n}")).collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let fleet = pages(&[&names, &[], &[], &[], &[]]);
    for n in 0..4 {
        let page = fleet.draft(&format!("page-{n}"), &format!("page {n}"));
        fleet.ship_draft(&page, &["--stages", "h1", "--rest", "60"]);
        fleet.pass(1);
    }
    let state = fleet.host.dir.join("store-1/state.json");
    change(&state, |state| state["reported"] = Value::Null);
    fleet.pass(1);
    let report = fleet.host.dir.join("channel/hosts/h1.json");
    let length = fs::read(&report).unwrap().len();
    let mut bare = json_at(&report);
    let trials = bare["trials"].as_array_mut().unwrap();
    assert_eq!(trials.len(), 48);
    let of = |kind: &str| trials.iter().filter(|trial| trial["kind"] == kind).count();
    assert_eq!([of("time"), of("release")], [12, 36]);
    for trial in trials {
        let trial = trial.as_object_mut().unwrap();
        for name in ["kind", "begun"] {
            trial.remove(name).unwrap();
        }
    }
    let more = length - serde_json::to_vec_pretty(&bare).unwrap().len();
    assert!(more < 100 * 48, "{more}");
    assert!(length < 256 * 1024, "{length}");
}

fn kinds(row: &Value) -> Value {
    let waits = row["waits"].as_array().unwrap().iter();
    waits
        .map(|wait| json!([wait["host"], wait["kind"]]))
        .collect()
}

/// Before a release enters use at `h1`, a freeze sets its `h1` wait kind to `publisher`.
#[test]
fn a_frozen_release_waits_for_its_publisher() {
    let (fleet, _) = owed::five_pages();
    let second = fleet.draft("second", "second");
    fleet.ship_draft(&second, &["--stages", "h1 / *", "--rest", "60"]);
    fleet.publish("freeze", &["a bad week"]);
    fleet.pass(1);
    let is = |verdict: &str, kind: Value, all: Value| {
        let row = fleet.host.row("page", 2);
        assert_eq!([&row["verdict"], &row["kind"]], [&json!(verdict), &kind]);
        assert_eq!(kinds(&row), all, "{row}");
        row
    };
    let publisher = || json!("publisher");
    let frozen = json!([null, "publisher"]);
    let all = json!([["h1", "publisher"], frozen]);
    is("waits", publisher(), all);
    fleet.publish("lift", &[]);
    fleet.pass(1);
    is("waits", json!("time"), json!([["h1", "time"]]));
    fleet.publish("freeze", &["a bad week"]);
    fleet.pass(1);
    let row = is("waits", publisher(), json!([["h1", "time"], frozen]));
    let at = &body(&fleet.host.dir.join("channel/head.json"))["frozen"]["at"];
    assert_eq!(&row["waits"][1]["since"], at);
    assert_eq!(row["why"].as_array().unwrap().len(), 1, "{row}");
    fleet.age(1, 90);
    fleet.pass(1);
    let row = is("passed", publisher(), json!([frozen]));
    let why = row["waits"][0]["why"].as_str().unwrap();
    assert!(why.starts_with("it is frozen since "), "{row}");
    fleet.publish("lift", &[]);
    is("passed", Value::Null, json!([]));
}

#[test]
fn a_host_of_another_channel_waits_for_what_holds_that_channel() {
    let (fleet, files) = gate::two_channels();
    let host = &fleet.host;
    let [key, second] = [host.path("key"), fleet.tool("two")];
    script(
        &Path::new(&second).join("bin/tool"),
        "echo release two \"$@\"",
    );
    let words = ["tool", "v1", &second, "says", "--urgent", "a rush"];
    host.ok(&[&["ship", &files, &key][..], &words].concat());
    host.ok(&["freeze", &host.path("other.json"), &key, "a bad week"]);
    (1..=2).for_each(|n| drop(fleet.pass(n)));
    let row = host.row_in(&files, "tool", 2);
    let both = json!([["h1", "time"], ["h2", "publisher"]]);
    assert_eq!(kinds(&row), both, "{row}");
    fs::write(host.dir.join("other/head.json"), "{").unwrap();
    let row = host.row_in(&files, "tool", 2);
    let both = json!([[null, "channel"], ["h1", "time"]]);
    assert_eq!(kinds(&row), both, "{row}");
    assert_eq!(row["kind"], "channel", "{row}");
}
