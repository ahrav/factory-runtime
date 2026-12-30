//! What no report sees and what a second channel hides: sessions without a receipt, a `stop` that reached one channel alone, and a party that only another
//! channel counts.

use super::edge::{said, words, One, BOTH, FIRST, LATER};
use super::looked::{lacks, passes};
use super::*;

const NOW: &str = "No report";
const BLIND: &str = "its report does not say which processes live there, since the receipts in running/v1 do not read";
const REMOVE: &str = "Remove each once its process is gone: ";

fn running() -> Value {
    json!({"place": "running/v1", "build": "guard"})
}

/// Lets FILE have been written SECONDS ago.
fn older(file: &Path, seconds: u64) {
    let at = std::time::SystemTime::now() - Duration::from_secs(seconds);
    fs::File::open(file).unwrap().set_modified(at).unwrap();
}

fn child() -> Child {
    Command::new("sleep").arg("300").spawn().unwrap()
}

fn ends(mut job: Child) {
    job.kill().unwrap();
    job.wait().unwrap();
}

impl Fleet {
    /// The text of both roles for the activation of what waits of KIT, which goes through.
    #[track_caller]
    fn activates(&self, kit: &str, more: &[&str]) -> String {
        let act = self.act(kit, more);
        let asked = self.asks("channel", &words(&act));
        passes(&self.again(&words(&act), &self.pass_of(&asked)));
        asked
    }

    fn all_report(&self) {
        (1..=5).for_each(|n| self.reports(n));
    }
}

/// A page has no launcher, and its first releases leave no receipts. A session of release 2 lives, and release 3 is the first one with receipts. Rejects an
/// activation of release 4, which that session does not hear, whose text says nothing of such a session, an `advance` that stops saying it with
/// release 3, and one that calls a hand for it, since no act ends it.
#[test]
fn a_release_without_receipts_is_named_for_as_long_as_one_of_the_last_ones() {
    let fleet = pages(&[&["one"], &["two"]]);
    let both = || (1..=2).for_each(|n| fleet.reports(n));
    let tree = |name: &str| {
        let tree = fleet.host.dir.join(format!("page-of-{name}"));
        directory(&tree).unwrap();
        fs::write(tree.join("PAGE.md"), format!("page {name}")).unwrap();
        fleet.host.mark(&tree);
        open_all(&tree);
        tree.to_str().unwrap().to_owned()
    };
    fleet.publish(
        "ship",
        &["page", "v1", &tree("1"), "reads", "--stages", "h1 / *"],
    );
    fleet.head_with("page", |row| {
        let staged = row.as_object_mut().unwrap().remove("staged").unwrap();
        row["stands"] = staged["release"].clone();
    });
    both();
    let goes = |own: One, way: One, counts: [bool; 2]| {
        let mut said = said(own, way);
        said["targets"]["hosts"] = json!({"h1": ["one"], "h2": ["two"]});
        if counts[0] {
            said["running"] = running();
        }
        if counts[1] {
            said["recovery"]["running"] = running();
        }
        let draft = fleet.host.path(&format!("said-page-{}", own.0));
        fs::write(&draft, said.to_string()).unwrap();
        let mut call = fleet.component("page", own.0, &said).words().join("\n");
        call = call.replace("\nsays\n", "\nreads\n");
        let mut call: Vec<_> = call.split('\n').collect();
        let tree = tree(own.0);
        call[5] = &tree;
        fleet.checked("channel", &call);
        both();
        let asked = fleet.activates("page", &[]);
        both();
        asked
    };
    let why = |all: &str| {
        format!("nothing counts the processes of page release {all}, since these leave no receipts. So one of them can live at each host unseen")
    };
    let asked = goes(BOTH, FIRST, [false, false]);
    assert!(asked.contains(&why("1, 2")), "{asked}");
    // Nobody has an act for it, so it has no hour, also two days later. A find(|line| line.contains(" h2")) with one whose hour has passed is told to a hand each day.
    let calm = |fleet: &Fleet| {
        let since = |row: &mut Value| row["direct"]["since"] = ago(2 * 24 * 60).trim().into();
        fleet.head_with("page", since);
        let said = fleet.advance();
        let line = said.lines().find(|line| line.contains(&why("1, 2")));
        let line = line.unwrap_or_else(|| panic!("{said}"));
        assert!(
            !line.contains("time for that") && !line.contains(" by 2"),
            "{line}"
        );
    };
    calm(&fleet);
    let asked = goes(One("3", 1, [1, 2]), BOTH, [true, false]);
    assert!(asked.contains(&why("1, 2")), "{asked}");
    let asked = goes(One("4", 2, [1, 2]), One("3", 1, [1, 2]), [true, true]);
    assert!(asked.contains(&why("1, 2")), "{asked}");
    calm(&fleet);
    // The host keeps the words on the last 32 releases, and the line goes with the last one of these that leaves no receipt.
    for n in 1..=2 {
        let state = fleet.host.dir.join(format!("store-{n}/state.json"));
        change(&state, |state| {
            for known in state["known"].as_object_mut().unwrap().values_mut() {
                let briefs = known["briefs"].as_object_mut().unwrap();
                briefs.retain(|release, _| ["3", "4"].contains(&release.as_str()));
            }
        });
    }
    both();
    let said = fleet.advance();
    assert!(!said.contains("nothing counts the processes"), "{said}");
}

/// A file among the receipts does not read. Rejects a report that has no process there where nobody knows which one left that file, one that says so of a file
/// that is written right now or that lay there ahead of this boot, an activation that does not name the hosts, an `effective` whose list of processes is
/// empty beside it, a line of `advance` that sends another hand than the one that removes the file, and a look that takes a file for a receipt which a writer
/// has not renamed yet.
#[test]
fn a_receipt_that_does_not_read_makes_its_host_a_party() {
    let fleet = Fleet::new();
    let mut own = said(BOTH, FIRST);
    own["running"] = running();
    fleet.takes("tool", &own);
    let place = fleet.host.dir.join("running/v1");
    directory(&place).unwrap();
    let job = child();
    let mut own = said(LATER, BOTH);
    own["running"] = running();
    own["recovery"]["running"] = running();
    fleet.sends("tool", &own);
    fleet.round();
    let file = place.join("a.json");
    facts::receipt(&file, &job, "build 2");
    let whole = fs::read_to_string(&file).unwrap();
    let without = |name: &str| {
        let mut row: Value = serde_json::from_str(&whole).unwrap();
        row.as_object_mut().unwrap().remove(name);
        row.to_string()
    };
    let unread = || {
        let report = json_at(&fleet.host.dir.join("channel/hosts/h1.json"));
        report["components"][0]["unread"].to_string()
    };
    let act = fleet.act("tool", &[]);
    for (text, why) in [
        (
            whole[..whole.len() / 2].to_owned(),
            "a.json: it is no whole JSON",
        ),
        (without("pid"), "a.json: it has no `pid`"),
        (without("start_ticks"), "a.json: it has no `start_ticks`"),
        (without("guard"), "a.json: it has no `guard`"),
    ] {
        fs::write(&file, &text).unwrap();
        fleet.all_report();
        fleet.asks("channel", &words(&act));
        older(&file, 120);
        fleet.all_report();
        assert!(unread().contains(why), "{}", unread());
        // It can be of any other process, so the job of the component gets its work.
        let (status, said) = fleet.effective(1, &[]);
        assert!(
            status == 0 && said["beside"].to_string().contains(why) && said["loaded"] == "unknown",
            "{said}"
        );
        let out = fleet.author(&words(&act));
        for n in 1..=5 {
            lacks(&out, &format!("h{n}/c{n}: {BLIND}. {REMOVE}{why}"));
        }
        older(&file, 40 * 365 * 24 * 3600);
        assert_eq!(fleet.effective(1, &[]).1["loaded"], json!([]));
        fleet.all_report();
        fleet.asks("channel", &words(&act));
    }
    // A closed one says nothing either.
    fs::write(&file, &whole).unwrap();
    fs::set_permissions(&file, Permissions::from_mode(0o000)).unwrap();
    let at = std::time::SystemTime::now() - Duration::from_secs(120);
    fs::set_permissions(&file, Permissions::from_mode(0o600)).unwrap();
    fs::File::open(&file).unwrap().set_modified(at).unwrap();
    fs::set_permissions(&file, Permissions::from_mode(0o000)).unwrap();
    fleet.all_report();
    lacks(&fleet.author(&words(&act)), BLIND);
    // The text of both roles names the state alone, since such a name can change while they look.
    let asked = fleet.activates(
        "tool",
        &[
            "--behind", "h1 a", "--behind", "h2 a", "--behind", "h3 a", "--behind", "h4 a",
            "--behind", "h5 a",
        ],
    );
    assert!(
        asked.contains(BLIND) && !asked.contains("a.json"),
        "{asked}"
    );
    fleet.round();
    fleet.all_report();
    let line = |said: &str| {
        let line = said.lines().find(|line| line.contains(BLIND));
        line.unwrap_or_else(|| panic!("{said}")).to_owned()
    };
    let hand = line(&fleet.advance());
    assert!(
        hand.contains(&format!("{BLIND}. {REMOVE}a.json: "))
            && hand.contains(". Whoever keeps that host removes these files by ")
            && !hand.contains("takes the release"),
        "{hand}"
    );
    // The text of both roles names the state alone, since a name can change while they look.
    let whole = place.join(".a.json.4711");
    fs::rename(&file, &whole).unwrap();
    fleet.all_report();
    let said = fleet.advance();
    assert!(!said.contains(NOW), "{said}");
    fs::remove_file(&whole).unwrap();
    fleet.all_report();
    let said = fleet.advance();
    assert!(!said.contains(NOW), "{said}");
    ends(job);
}

/// The program of release 2 ends and leaves a child at work, which hears version 1 alone. Rejects a report without that process: release 4 sends version 2.
#[test]
fn a_child_that_a_start_left_at_work_counts_as_a_process_of_its_release() {
    let fleet = Fleet::new();
    let old = One("2", 1, [1, 1]);
    let made = fleet.component("tool", "2", &said(old, FIRST));
    let tool = Path::new(made.words()[5]).join("bin/tool");
    let text = "#!/bin/sh\nif [ \"$1\" = child ]; then sleep 300 </dev/null >/dev/null 2>&1 & echo $! > \"$2\"; exit 0; fi\necho release 2 \"$@\"\n";
    write_program(&tool, ">", text.as_bytes());
    fleet.checked("channel", &made.words());
    fleet.round();
    fleet.activates("tool", &[]);
    fleet.round();
    let note = fleet.host.path("child");
    let mut start = Command::new(fleet.host.dir.join("work-1/tool"));
    assert!(start.args(["child", &note]).status().unwrap().success());
    fleet.takes("tool", &said(One("3", 1, [1, 2]), old));
    fleet.sends("tool", &said(One("4", 2, [1, 2]), One("3", 1, [1, 2])));
    fleet.round();
    fleet.all_report();
    let act = fleet.act("tool", &[]);
    let out = fleet.author(&words(&act));
    lacks(
        &out,
        "h1/c1: a process of release 2 lives there: tool release 2 hears 1 to 1, and tool release 4 speaks version 2",
    );
    assert!(!text_of(&out).contains("h2/c2: a process"), "{out:?}");
    let pid = fs::read_to_string(&note).unwrap();
    assert!(Command::new("kill")
        .arg(pid.trim())
        .status()
        .unwrap()
        .success());
    for _ in 0..200 {
        fleet.reports(1);
        if !text_of(&fleet.author(&words(&act))).contains("a process of release 2") {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    fleet.activates("tool", &[]);
}

fn text_of(out: &Output) -> String {
    edge::joined(out)
}

/// Rejects a text for both roles that says nothing of what no report counts, one that hides that no process ever left a receipt, and results that end as one more
/// host has its first receipt.
#[test]
fn the_text_says_what_is_counted_and_at_how_many_hosts_a_receipt_was_ever_read() {
    let fleet = Fleet::new();
    fleet.takes("tool", &said(BOTH, FIRST));
    let mut own = said(LATER, BOTH);
    own["running"] = running();
    fleet.sends("tool", &own);
    fleet.round();
    fleet.all_report();
    let act = fleet.act("tool", &[]);
    let asked = fleet.asks("channel", &words(&act));
    let line = "and each receipt in running/v1 with `guard`. A process that leaves none there, as a session from ahead of its join, is in no report. A receipt was ever read at ";
    assert!(asked.contains(&format!("{line}0 of 5 hosts")), "{asked}");
    let place = fleet.host.dir.join("running/v1");
    directory(&place).unwrap();
    let job = child();
    let file = place.join("a.json");
    facts::receipt(&file, &job, "build 2");
    fleet.reports(1);
    fs::remove_file(&file).unwrap();
    fleet.reports(1);
    let asked = fleet.asks("channel", &words(&act));
    assert!(asked.contains(&format!("{line}1 of 5 hosts")), "{asked}");
    let passed = fleet.pass_of(&asked);
    facts::receipt(&file, &job, "build 2");
    fleet.reports(2);
    let report = fleet.host.dir.join("channel/hosts/h1.json");
    let kept = fs::read(&report).unwrap();
    for n in 1..=2 {
        change(
            &fleet.host.dir.join(format!("channel/hosts/h{n}.json")),
            |report| {
                report["components"][0]["receipt"] = false.into();
            },
        );
    }
    lacks(
        &fleet.again(&words(&act), &passed),
        "the two results are on another act",
    );
    fs::write(&report, kept).unwrap();
    fleet.reports(2);
    passes(&fleet.again(&words(&act), &passed));
    ends(job);
}

/// Two channels with one host each, h1 with c1 and h2 with c2, where release 1 stands. One tree goes to both.
struct Pair {
    fleet: Fleet,
    files: String,
    own: [String; 2],
    key: String,
}

const NAMES: [&str; 2] = ["channel", "other"];

impl Pair {
    fn new() -> Pair {
        let (fleet, files) =
            gate::two_channels_with("[ \"$1\" != wait ] || exec sleep 300; echo release 1 \"$@\"");
        let own = ["channel.json", "other.json"].map(|name| fleet.host.path(name));
        let key = fleet.host.path("key");
        let pair = Pair {
            fleet,
            files,
            own,
            key,
        };
        pair.round();
        pair
    }

    fn round(&self) {
        for n in [1, 2, 1, 2] {
            self.fleet.reports(n);
        }
    }

    fn row(&self, at: usize) -> Value {
        let head = self.fleet.host.dir.join(NAMES[at]).join("head.json");
        body(&head)["kits"]["tool"].take()
    }

    /// What stands, what is active and what waits in the channel AT.
    fn now(&self, at: usize) -> [Value; 3] {
        let row = self.row(at);
        let direct = &row["direct"];
        [
            row["stands"]["generation"].clone(),
            direct["active"]["release"]["generation"].clone(),
            direct["installs"]["release"]["generation"].clone(),
        ]
    }

    /// Ships OWN to the channel AT, with the tree TREE where one is named. The answer is its tree.
    fn ship(&self, at: usize, (own, way): (One, One), tree: Option<&str>, reads: u64) -> String {
        let mut said = said(own, way);
        said["state"]["reads"] = json!([1, reads]);
        said["targets"]["hosts"] = [json!({"h1": ["c1"]}), json!({"h2": ["c2"]})][at].clone();
        let made = self.fleet.component("tool", own.0, &said);
        let mut words = made.words();
        words[1] = &self.own[at];
        words[5] = tree.unwrap_or(words[5]);
        self.fleet.checked(NAMES[at], &words);
        self.round();
        words[5].to_owned()
    }

    /// The call that activates what waits in the channel AT, with the file of the other one behind it.
    fn act(&self, at: usize, more: &[&str]) -> Vec<String> {
        let files = [&*self.own[at], &*self.own[1 - at]].join(",");
        self.act_by(at, &files, more)
    }

    fn act_by(&self, at: usize, files: &str, more: &[&str]) -> Vec<String> {
        let n = self.now(at)[2].to_string();
        let act = ["activate", files, &self.key, "tool", &n, "a cure"];
        let all = act.iter().chain(more);
        all.map(|word| (*word).to_owned()).collect()
    }

    #[track_caller]
    fn activate(&self, at: usize) {
        self.fleet.checked(NAMES[at], &words(&self.act(at, &[])));
        self.round();
    }

    /// The same at a machine of this publisher that never read the head of the other channel.
    #[track_caller]
    fn activate_blind(&self, at: usize) {
        self.fleet.never_read(NAMES[1 - at]);
        let act = self.act_by(at, &self.own[at], &[]);
        self.fleet.checked(NAMES[at], &words(&act));
        self.round();
    }

    /// The second channel does not answer while WHAT runs.
    fn away<T>(&self, what: impl Fn() -> T) -> T {
        let head = self.fleet.host.dir.join("other/head.json");
        let kept = self.fleet.host.dir.join("other-head");
        fs::rename(&head, &kept).unwrap();
        directory(&head).unwrap();
        let out = what();
        fs::remove_dir(&head).unwrap();
        fs::rename(&kept, &head).unwrap();
        // The next shipment has a later time.
        std::thread::sleep(Duration::from_millis(20));
        out
    }

    fn stop(&self) -> Output {
        self.fleet
            .author(&["stop", &self.files, &self.key, "tool", "2", "it loses rows"])
    }

    fn advance(&self) -> String {
        let out = self.fleet.author(&["advance", &self.files, &self.key]);
        text(&out.stdout)
    }
}

/// A `stop` over two channels reached the first one, where the same tree goes out once more with another manifest. The second channel answers again. Rejects the same
/// `stop` and an `advance` that end this new shipment, which nobody stopped, with the release 2 of the second channel: whether that one waits or is active, and
/// whether the new one waits or is active. Rejects a `stop` that does not say that it goes on.
#[test]
fn a_release_that_came_behind_a_stop_stays_in_force_as_that_stop_goes_on() {
    let all = [false, true];
    let cases = all
        .iter()
        .flat_map(|there| all.iter().map(move |here| (*there, *here)));
    let cases = cases.flat_map(|(there, here)| all.iter().map(move |by| (there, here, *by)));
    for (there, here, by_advance) in cases {
        let case = format!("active there: {there}, active here: {here}, by advance: {by_advance}");
        let pair = Pair::new();
        let tree = pair.ship(0, (BOTH, FIRST), None, 9);
        pair.ship(1, (BOTH, FIRST), Some(&tree), 9);
        if there {
            pair.activate(1);
        }
        let first = std::time::SystemTime::now() - Duration::from_millis(1);
        assert_eq!(pair.away(|| pair.stop()).status.code(), Some(1), "{case}");
        let first = first..std::time::SystemTime::now();
        pair.ship(0, (BOTH, FIRST), Some(&tree), 8);
        if here {
            pair.activate_blind(0);
        }
        let now = pair.now(0);
        let n = now[if here { 1 } else { 2 }].clone();
        assert!(n.as_u64() > Some(2), "{case}: {n}");
        if !by_advance {
            let out = pair.stop();
            assert!(out.status.success(), "{case}: {out:?}");
            let line = format!("release {n} has the tree of release 2 and came behind that one, so it is another shipment and goes on");
            assert!(text(&out.stdout).contains(&line), "{case}: {out:?}");
        }
        for _ in 0..3 {
            let said = pair.advance();
            assert_eq!(pair.now(0), now, "{case}: {said}");
        }
        if here && by_advance {
            // Only a machine that never read the second channel gets here, and the first one has forgotten the `stop` by then.
            continue;
        }
        assert_eq!(pair.now(1), [json!(1), Value::Null, Value::Null], "{case}");
        // The time in the second channel is that of the first call.
        let at = pair.row(1)["back"]["at"].as_str().unwrap().to_owned();
        assert!(first.contains(&time_of(&at)), "{case}: {at}");
        if !here {
            // It goes out to the second channel too, behind that `stop`.
            pair.ship(1, (BOTH, FIRST), Some(&tree), 8);
            let far = pair.now(1);
            pair.activate(0);
            for _ in 0..2 {
                let said = pair.advance();
                assert_eq!(pair.now(0)[1], n, "{case}: {said}");
                assert_eq!(pair.now(1), far, "{case}: {said}");
            }
        }
    }
}

/// The time AT, as the store writes it.
fn time_of(at: &str) -> std::time::SystemTime {
    let out = Command::new("date")
        .args(["-u", "-d", at, "+%s.%N"])
        .output()
        .unwrap();
    let seconds: f64 = text(&out.stdout).trim().parse().unwrap();
    std::time::UNIX_EPOCH + Duration::from_secs_f64(seconds)
}

/// Release 2 does harm in both channels, and the `stop` reached the first one alone. Rejects the activation of a cure there: behind it nothing names the release that
/// goes on in the second channel. Rejects a call that leaves that channel out with no word, and a second `stop` that ends with a fault where nothing is left to end,
/// also once a cure stands.
#[test]
fn a_cure_waits_for_the_other_half_of_the_stop() {
    let pair = Pair::new();
    let author = |words: &[&str]| pair.fleet.author(words);
    let tree = pair.ship(0, (BOTH, FIRST), None, 9);
    pair.ship(1, (BOTH, FIRST), Some(&tree), 9);
    pair.activate(0);
    pair.activate(1);
    assert_eq!(pair.away(|| pair.stop()).status.code(), Some(1));
    pair.round();
    pair.ship(0, (One("3", 1, [1, 2]), FIRST), None, 9);
    let far = pair.fleet.host.path("other");
    lacks(
        &author(&words(&pair.act_by(0, &pair.own[0], &[]))),
        &format!("{far} has tool too, and this call leaves it out. Name the file of each channel with it, this one first: {far}"),
    );
    let act = pair.act(0, &[]);
    let out = author(&words(&act));
    lacks(
        &out,
        &format!("{far}: tool release 2 stands here, and a `stop` ended its tree in "),
    );
    lacks(
        &out,
        "That comes ahead of this activation, by the same `stop` with each file or by `advance`",
    );
    let out = pair.stop();
    passes(&out);
    let said = text(&out.stdout);
    assert!(
        said.contains("An `advance` over another channel with this tree ends it there too"),
        "{said}"
    );
    assert_eq!(pair.now(1), [json!(1), Value::Null, Value::Null]);
    let already =
        "tool release 2 is stopped already, so nothing is left to end. Release 2 was stopped at ";
    let out = pair.stop();
    let said = text(&out.stdout);
    let first = said.lines().next().unwrap_or_default();
    assert!(out.status.success() && first.contains(already), "{out:?}");
    pair.fleet.checked("channel", &words(&act));
    pair.round();
    // The head of the first channel has forgotten the `stop` now, and the word on its way back has it.
    assert!(pair.row(0)["back"].is_null());
    let stop = |n: &str| author(&["stop", &pair.own[0], &pair.key, "tool", n, "it loses rows"]);
    let out = stop("2");
    assert!(out.status.success(), "{out:?}");
    assert!(text(&out.stdout).contains(already), "{out:?}");
    lacks(
        &stop("9"),
        "no release 9 of tool is on trial, and none stands under this number, so nothing is ended",
    );
}

/// A channel whose head has ended gives nobody a release. Rejects an activation that waits for it for good, and a text that does not name it.
#[test]
fn a_channel_whose_head_has_ended_holds_up_no_activation() {
    let pair = Pair::new();
    pair.ship(0, (BOTH, FIRST), None, 9);
    let act = pair.act_by(0, &pair.own[0], &[]);
    lacks(
        &pair.fleet.author(&words(&act)),
        "has tool too, and this call leaves it out",
    );
    let far = pair.fleet.host.path("other");
    let copy = format!("key.head.{}", direct::sum(far.as_bytes()));
    change(&pair.fleet.host.dir.join(copy), |head| {
        let own = head
            .get("body")
            .and_then(Value::as_str)
            .map(|own| serde_json::from_str(own).unwrap());
        let mut own: Value = own.unwrap_or_else(|| head.clone());
        own["expires"] = ago(60).trim().into();
        match head.get("body") {
            Some(_) => head["body"] = own.to_string().into(),
            None => *head = own,
        }
    });
    let asked = pair.fleet.asks("channel", &words(&act));
    let line =
        format!("it is not compared with {far}, which has tool too and whose head ended at ");
    assert!(asked.contains(&line), "{asked}");
}

/// The tree of a stopped release goes out in the first channel by the second publishing machine. Rejects a text there that says nothing of the `stop`, which the first
/// machine signed for the second channel: the copies at the second machine are older until its next `advance`.
#[test]
fn the_other_publishing_machine_knows_the_stops_of_the_first() {
    let pair = Pair::new();
    let dir = &pair.fleet.host.dir;
    let there = dir.join("machine-b");
    directory(&there).unwrap();
    for name in ["key", "channel.json", "other.json"] {
        fs::copy(dir.join(name), there.join(name)).unwrap();
    }
    let path = |name: &str| there.join(name).to_str().unwrap().to_owned();
    let (key, files) = (
        path("key"),
        [path("channel.json"), path("other.json")].join(","),
    );
    let advance = || passes(&pair.fleet.author(&["advance", &files, &key]));
    advance();
    let tree = pair.ship(1, (BOTH, FIRST), None, 9);
    let far = &pair.own[1];
    passes(
        &pair
            .fleet
            .author(&["stop", far, &pair.key, "tool", "2", "it loses rows"]),
    );
    let mut said = said(BOTH, FIRST);
    said["targets"]["hosts"] = json!({"h1": ["c1"]});
    let made = pair.fleet.component("tool", "2", &said);
    let file = path("channel.json");
    let mut ship = made.words();
    (ship[1], ship[2], ship[5]) = (&file, &key, &tree);
    advance();
    let asked = pair.fleet.asks("channel", &ship);
    let line = format!(
        "a `stop` ended this very tree in {}: Release 2 was stopped at ",
        pair.fleet.host.path("other")
    );
    assert!(asked.contains(&line), "{asked}");
}

/// A process at host 2 of the second channel hears version 1 alone, and release 4 of the first channel sends version 2. Both roles read that. Rejects an `advance` that says
/// nothing of it from then on, since the release of the second channel understands it.
#[test]
fn advance_names_a_party_that_the_other_channel_counts() {
    let pair = Pair::new();
    let mut old = pair.fleet.job(2);
    let third = One("3", 1, [1, 2]);
    for step in [(BOTH, FIRST), (third, BOTH)] {
        (0..2).for_each(|at| drop(pair.ship(at, step, None, 9)));
        (0..2).for_each(|at| pair.activate(at));
    }
    pair.ship(0, (One("4", 2, [1, 2]), third), None, 9);
    let act = pair.act(0, &[]);
    let deaf = "a process of release 1 lives there: tool release 1 hears 1 to 1, and tool release 4 speaks version 2";
    lacks(&pair.fleet.author(&words(&act)), &format!("h2/c2: {deaf}"));
    let act = pair.act(0, &["--behind", "h2/c2 it ends today"]);
    pair.fleet.checked("channel", &words(&act));
    pair.round();
    let line = "tool release 4 is active, and no report proves that it and tool at h2/c2 in ";
    for said in [
        pair.advance(),
        text(&pair.fleet.author(&["fleet", &pair.files]).stdout),
    ] {
        let line = said.lines().find(|all| all.contains(line));
        let line = line.unwrap_or_else(|| panic!("{said}"));
        assert!(line.contains(deaf), "{line}");
        assert!(
            line.contains(" by 20") && line.contains("the keeper of the channel names its hand"),
            "{line}"
        );
    }
    old.kill().unwrap();
    old.wait().unwrap();
    pair.round();
    let said = pair.advance();
    assert!(!said.contains("no report proves"), "{said}");
    // Two stops lead the other channel to release 1, which does not hear that version, and the pair has a line of its own.
    for n in ["3", "2"] {
        let out = pair.stops(&pair.own[1], n);
        assert!(out.status.success(), "{out:?}");
        pair.round();
    }
    let [here, there] = NAMES.map(|name| pair.fleet.host.path(name));
    let line = format!("tool release 1 hears 1 to 1, and tool release 4 speaks version 2, in {here} and {there}. Both stand, so messages between the two are lost");
    let said = pair.advance();
    assert!(said.contains(&line), "{said}");
}

/// Rejects two reasons for one name of which the first is gone without a word, and a reason for a host that is gone where its campaign has one too.
#[test]
fn each_reason_for_whom_an_activation_leaves_behind_stands_in_the_text() {
    let fleet = Fleet::new();
    fleet.held(3);
    fleet.sends("tool", &said(BOTH, FIRST));
    fleet.round();
    fleet.shipped(61);
    fleet.activates("tool", &[]);
    fleet.round();
    fleet.sends("tool", &said(LATER, BOTH));
    fleet.round();
    fleet.all_report();
    fleet.shipped(61);
    let twice = fleet.act(
        "tool",
        &["--behind", "h3 a long run", "--behind", "h3 a full disk"],
    );
    lacks(
        &fleet.author(&words(&twice)),
        "--behind h3: it has two reasons. Put both into one",
    );
    let both = ["--behind", "h3/c3 a long run", "--behind", "h3 a full disk"];
    let asked = fleet.asks("channel", &words(&fleet.act("tool", &both)));
    assert!(
        asked.contains("Its author says: a long run. Of its host: a full disk"),
        "{asked}"
    );
}

/// Host 3 holds through each activation, and host 4 is off at the last one. Rejects a text in which nothing marks the line that is new, and one that marks each line
/// since the number of the release is another one.
#[test]
fn the_text_marks_each_line_that_the_last_activation_did_not_have() {
    let fleet = Fleet::new();
    fleet.held(3);
    let goes = |own: One, way: One, more: &[&str]| {
        fleet.sends("tool", &said(own, way));
        fleet.round();
        fleet.all_report();
        fleet.shipped(61);
        if own.0 == "4" {
            let report = fleet.host.dir.join("channel/hosts/h4.json");
            change(&report, |report| report["at"] = ago(180).trim().into());
        }
        let asked = fleet.activates("tool", more);
        fleet.round();
        asked
    };
    let new = "new since the last activation: ";
    let asked = goes(BOTH, FIRST, &[]);
    assert!(!asked.contains(new), "{asked}");
    let third = One("3", 2, [1, 2]);
    let asked = goes(third, BOTH, &["--behind", "h3 a long run"]);
    let line = "it leaves behind h3/c3: it has tool release 1: ";
    assert!(asked.contains(&format!("\n{new}{line}")), "{asked}");
    let more = ["--behind", "h3 a longer run", "--behind", "h4 it is off"];
    let asked = goes(One("4", 2, [1, 2]), third, &more);
    assert!(asked.contains(&format!("\n{line}")), "{asked}");
    assert!(
        asked.contains(&format!("\n{new}it leaves behind h4: no report since ")),
        "{asked}"
    );
}

/// Reports that prove nothing on host 3, each ahead of the activation of a release that sends version 2. Rejects one that takes a process of a release that no manifest
/// knows for one that hears, a time ahead of the clock for a fresh one, the row of another component for that of this one, and one of two texts of a release for its own.
#[test]
fn a_report_that_proves_nothing_names_its_host() {
    let fleet = Fleet::new();
    fleet.takes("tool", &said(BOTH, FIRST));
    fleet.sends("tool", &said(LATER, BOTH));
    fleet.round();
    fleet.all_report();
    let report = fleet.host.dir.join("channel/hosts/h3.json");
    let good = fs::read(&report).unwrap();
    let act = fleet.act("tool", &[]);
    fleet.asks("channel", &words(&act));
    type Edit<'a> = &'a dyn Fn(&mut Value);
    let edits: [(Edit, &str); 3] = [
        (
            &|report| report["components"][0]["loaded"] = json!({"77": 1}),
            "h3/c3: a process of release 77 lives there: no manifest says which messages it sends and hears",
        ),
        (
            &|report| report["at"] = ago(-24 * 60).trim().into(),
            "h3: no report since ",
        ),
        (
            &|report| report["components"][0]["kit"] = "desk".into(),
            "h3/c3: its report does not say which processes live there",
        ),
    ];
    for (edit, line) in edits {
        change(&report, edit);
        lacks(&fleet.author(&words(&act)), line);
        fs::write(&report, &good).unwrap();
    }
}

/// The desk stands at host 5 alone, whose report does not read. Rejects an activation that takes the desk for a component that nobody has any more.
#[test]
fn a_component_whose_one_host_does_not_read_is_not_gone() {
    let fleet = Fleet::new();
    fleet.desks();
    fleet.takes("tool", &said(BOTH, FIRST));
    for (own, way) in [(BOTH, FIRST), (One("3", 1, [1, 2]), BOTH)] {
        let mut own = said(own, way);
        own["with"] = json!(["tool"]);
        fleet.takes("desk", &own);
    }
    fleet.sends("tool", &said(LATER, BOTH));
    fleet.round();
    for n in 1..=4 {
        passes(&fleet.on(n, &["leave", &format!("c{n}"), "desk"]));
        fleet.reports(n);
    }
    fleet.reports(5);
    fleet.advance();
    fleet.shipped(61);
    fs::write(fleet.host.dir.join("channel/hosts/h5.json"), "{").unwrap();
    let act = fleet.act("tool", &["--behind", "h5 a full disk"]);
    let asked = fleet.author(&words(&act));
    let asked = edge::joined(&asked);
    assert!(!asked.contains("no host has desk any more"), "{asked}");
    assert!(asked.contains("desk release 3"), "{asked}");
}

/// Rejects a place of receipts that a shell alone would read as the home of the login.
#[test]
fn the_place_of_the_receipts_is_a_path_below_the_home() {
    let fleet = Fleet::new();
    for place in ["~/running", "~", "../running", "/running", ""] {
        let mut own = said(BOTH, FIRST);
        own["running"] = json!({"place": place, "build": "guard"});
        lacks(
            &fleet.author(&fleet.component("tool", "2", &own).words()),
            "the place of its receipts is no path below the login's home",
        );
    }
}

/// The first channel went on from the tree of release 2 to release 3, and back to that tree as release 4. Nobody stopped any, and the second channel still has the tree
/// as release 2. Rejects a `stop` with the number 2 that leaves release 4 in force: it was there ahead of the call, so it is no shipment from behind it.
#[test]
fn a_stop_ends_the_tree_under_a_later_number_that_stood_ahead_of_it() {
    let pair = Pair::new();
    let tree = pair.ship(1, (BOTH, FIRST), None, 9);
    pair.ship(0, (BOTH, FIRST), Some(&tree), 9);
    (0..2).for_each(|at| pair.activate(at));
    let third = One("3", 1, [1, 2]);
    pair.ship(0, (third, BOTH), None, 9);
    pair.activate(0);
    pair.ship(0, (One("4", 1, [1, 2]), third), Some(&tree), 9);
    pair.activate(0);
    assert_eq!(pair.now(0)[1], 4);
    let out = pair.stop();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(pair.now(0)[..2], [json!(3), json!(3)], "{out:?}");
    assert_eq!(pair.now(1)[..2], [json!(1), Value::Null], "{out:?}");
}

impl Pair {
    /// `stop` of release N with FILES.
    fn stops(&self, files: &str, n: &str) -> Output {
        self.fleet
            .author(&["stop", files, &self.key, "tool", n, "it loses rows"])
    }

    /// A tree waits in the channel FIRST as release 2, and a hand stops it there, since its manifest is wrong. It goes out again in that channel as a later number
    /// and for the first time in the other one, as release 2. Both are active.
    fn twice(first: usize) -> Pair {
        let pair = Pair::new();
        let tree = pair.ship(first, (BOTH, FIRST), None, 9);
        assert!(pair.stops(&pair.own[first], "2").status.success());
        std::thread::sleep(Duration::from_millis(20));
        for at in [first, 1 - first] {
            pair.ship(at, (BOTH, FIRST), Some(&tree), 8);
        }
        pair.activate(first);
        pair.activate(1 - first);
        assert_eq!([first, 1 - first].map(|at| pair.now(at)[1].clone()), [4, 2]);
        std::thread::sleep(Duration::from_millis(20));
        pair
    }

    #[track_caller]
    fn both_went_back(&self, case: &str) {
        for at in 0..2 {
            assert_eq!(self.now(at), [json!(1), Value::Null, Value::Null], "{case}");
        }
    }
}

/// The tree of `twice` does harm, and the `stop` names the number of one channel. Rejects one that leaves the tree in force under the number of the other one.
#[test]
fn a_stop_ends_one_harm_under_two_numbers() {
    for number in ["2", "4"] {
        let pair = Pair::twice(0);
        let out = pair.stops(&pair.files, number);
        assert!(out.status.success(), "{number}: {out:?}");
        pair.both_went_back(number);
        let out = pair.stops(&pair.files, number);
        assert!(out.status.success(), "{number}: {out:?}");
    }
}

/// The same, and the `stop` reaches the channel of release 2 alone: the other one does not answer, or the call does not name it. The call says that `advance` ends the
/// tree there too. Rejects an `advance` that takes the earlier `stop` of the wrong manifest for this one and leaves the harm, with no word on it.
#[test]
fn advance_ends_the_tree_that_went_out_again_ahead_of_the_stop() {
    for by_outage in [true, false] {
        let case = format!("by outage: {by_outage}");
        let pair = Pair::twice(1);
        let said = pair.advance();
        assert_eq!([0, 1].map(|at| pair.now(at)[1].clone()), [2, 4], "{said}");
        let status = match by_outage {
            true => pair.away(|| pair.stop()).status,
            false => pair.stops(&pair.own[0], "2").status,
        };
        assert_eq!(status.success(), !by_outage, "{case}");
        assert_eq!(pair.now(1)[1], 4, "{case}");
        let said = pair.advance();
        assert!(said.contains("release 4 is stopped"), "{case}: {said}");
        pair.both_went_back(&case);
    }
}

/// Number 2 is another tree in each channel. The one in the first channel was stopped, and its cure is active there. Rejects the same `stop` with both files that then
/// ends the sound release of the second channel.
#[test]
fn a_stop_made_again_ends_no_other_tree_under_its_number() {
    let pair = Pair::new();
    for (at, name) in [(0, "2"), (1, "sound")] {
        pair.ship(at, (One(name, 1, [1, 2]), FIRST), None, 9);
    }
    (0..2).for_each(|at| pair.activate(at));
    let refuses = |ahead: &str| {
        let far = pair.now(1);
        let out = pair.stop();
        lacks(&out, ahead);
        lacks(&out, "one channel at a time");
        assert_eq!((pair.now(1), &far[1]), (far.clone(), &json!(2)), "{out:?}");
    };
    refuses("each channel has another release under this number");
    assert!(pair.stops(&pair.own[0], "2").status.success());
    pair.round();
    refuses("each channel has another release under this number");
    pair.ship(0, (One("3", 1, [1, 2]), FIRST), None, 9);
    pair.activate(0);
    refuses(
        "release 2 was stopped in one channel, and another tree has that number in the other one",
    );
}

/// A `stop` reached the first channel alone, and the head of the second one ended while it was away. So the cure went active in the first one, whose head names the
/// `stop` no more. Then the second one answers again. Rejects an `advance` that leaves the stopped release in force there.
#[test]
fn advance_finishes_a_stop_that_the_head_has_forgotten() {
    let pair = Pair::new();
    let tree = pair.ship(0, (BOTH, FIRST), None, 9);
    pair.ship(1, (BOTH, FIRST), Some(&tree), 9);
    (0..2).for_each(|at| pair.activate(at));
    assert_eq!(pair.away(|| pair.stop()).status.code(), Some(1));
    pair.round();
    pair.ship(0, (One("3", 1, [1, 2]), FIRST), None, 9);
    let far = pair.fleet.host.path("other");
    let copies = fs::read_dir(&pair.fleet.host.dir).unwrap().flatten();
    let copies = copies.map(|entry| entry.path()).filter(|path| {
        let name = path.file_name().unwrap().to_string_lossy();
        name.starts_with("key.head.") && json_at(path)["source"] == *far
    });
    for copy in copies.collect::<Vec<_>>() {
        change(&copy, |head| head["expires"] = ago(60).trim().into());
    }
    let alone = pair.act_by(0, &pair.own[0], &[]);
    pair.away(|| pair.fleet.checked("channel", &words(&alone)));
    pair.round();
    let cure = pair.now(0);
    assert_eq!((&cure[0], &pair.now(1)[1]), (&cure[1], &json!(2)));
    assert!(pair.row(0)["back"].is_null());
    for _ in 0..2 {
        let said = pair.advance();
        assert_eq!(pair.now(1)[..2], [json!(1), Value::Null], "{said}");
        assert_eq!(pair.now(0), cure, "{said}");
        pair.round();
    }
}

/// The first activation of a kit leaves one host behind, and that one is back and sound ahead of the call with both results. Rejects a call that takes the results for
/// those of another act: the sentence that no earlier text is there goes away with the last party, and a party that goes voids nothing.
#[test]
fn a_host_that_is_back_voids_no_first_activation() {
    let fleet = Fleet::new();
    fleet.sends("tool", &said(BOTH, FIRST));
    fleet.round();
    fleet.all_report();
    let report = fleet.host.dir.join("channel/hosts/h5.json");
    let kept = fs::read(&report).unwrap();
    change(&report, |report| report["at"] = ago(60).trim().into());
    let act = fleet.act("tool", &["--behind", "h5 it is off"]);
    let asked = fleet.asks("channel", &words(&act));
    assert!(
        asked.contains("no text of an earlier `activate` of tool"),
        "{asked}"
    );
    let passed = fleet.pass_of(&asked);
    fs::write(&report, kept).unwrap();
    passes(&fleet.again(&words(&act), &passed));
}

/// No process of the store lives, and several look at the leases at once. Rejects a look that takes the lock of another look for a job which holds the release.
#[test]
fn looks_at_one_moment_name_no_process_that_is_not_there() {
    let fleet = Fleet::new();
    fleet.work(1, 1);
    fleet.takes("tool", &said(BOTH, FIRST));
    fleet.work(1, 1);
    fleet.reports(1);
    let look = || fleet.effective(1, &[]).1["loaded"].clone();
    assert_eq!(look(), json!([]));
    let many = std::thread::scope(|scope| {
        let looks: Vec<_> = (0..6)
            .map(|_| {
                scope.spawn(|| {
                    (0..60)
                        .map(|_| look())
                        .filter(|own| *own != json!([]))
                        .count()
                })
            })
            .collect();
        looks
            .into_iter()
            .map(|look| look.join().unwrap())
            .sum::<usize>()
    });
    assert_eq!(many, 0, "of 360 looks");
    // The lock of the looks is no lease of a release.
    let leases = fleet.host.dir.join("store-1/store/c1.tool/leases");
    assert!(leases.join("looks.lock").is_file());
    fleet.reports(1);
    let report = json_at(&fleet.host.dir.join("channel/hosts/h1.json"));
    assert_eq!(report["components"][0]["loaded"], json!({}), "{report}");
}

/// Release 2 does harm in both channels, and in the second one nothing leads back: the word on that is gone, or a later release wrote what release 1 does not read. The
/// `stop` takes the first channel back and freezes the kit in the second. Then a cure waits in the first one. Rejects a refusal that names the `stop` and `advance`,
/// which change nothing there, and acts by its own words that lead nowhere.
#[test]
fn a_cure_goes_first_to_the_channel_where_nothing_leads_back() {
    for by_form in [false, true] {
        let case = format!("by the form of the state: {by_form}");
        let pair = Pair::new();
        let author = |words: &[&str]| pair.fleet.author(words);
        let tree = pair.ship(0, (BOTH, FIRST), None, 9);
        pair.ship(1, (BOTH, FIRST), Some(&tree), 9);
        (0..2).for_each(|at| pair.activate(at));
        if by_form {
            let head = pair.fleet.host.dir.join("other/head.json");
            let mut now = body(&head);
            now["serial"] = (now["serial"].as_u64().unwrap() + 1).into();
            now["kits"]["tool"]["direct"]["left"] = json!({"wrote": [77]});
            sign_at(&pair.fleet.host, "other/head.json", &now);
        } else {
            fs::remove_dir_all(pair.fleet.host.dir.join("other/tool/stood")).unwrap();
        }
        let out = pair.stop();
        assert_eq!(out.status.code(), Some(1), "{case}: {out:?}");
        assert_eq!(
            [0, 1].map(|at| pair.now(at)[0].clone()),
            [1, 2],
            "{case}: {out:?}"
        );
        pair.round();
        let cure = pair.ship(0, (One("3", 1, [1, 2]), FIRST), None, 77);
        let near = pair.act(0, &[]);
        let far = pair.fleet.host.path("other");
        let refuses = || {
            let out = author(&words(&near));
            lacks(
                &out,
                &format!("{far}: tool release 2 stands here, and a `stop` ended its tree in "),
            );
            lacks(&out, "So that channel gets the cure first: `lift` with its file and the name tool, `ship --direct` there, and `activate` with its file ahead of the others");
            assert!(
                !text(&out.stderr).contains("by the same `stop` with each file"),
                "{case}: {out:?}"
            );
        };
        refuses();
        assert_eq!(pair.stop().status.code(), Some(1), "{case}");
        pair.advance();
        refuses();
        passes(&author(&["lift", &pair.own[1], &pair.key, "tool"]));
        pair.ship(1, (One("3", 1, [1, 2]), BOTH), Some(&cure), 77);
        refuses();
        let waits = [0, 1].map(|at| pair.now(at)[2].clone());
        pair.activate(1);
        pair.fleet.checked("channel", &words(&near));
        let now = [0, 1].map(|at| pair.now(at)[1].clone());
        assert_eq!(now, waits, "{case}");
    }
}

/// A `stop` reached the second channel alone, and the stopped release still stands in the first one, where its cure waits. Rejects an activation of the cure there: a later
/// `stop` of that would bring the stopped release back, and nothing would name it.
#[test]
fn a_cure_waits_where_the_stopped_release_still_stands() {
    let pair = Pair::new();
    let tree = pair.ship(0, (BOTH, FIRST), None, 9);
    pair.ship(1, (BOTH, FIRST), Some(&tree), 9);
    (0..2).for_each(|at| pair.activate(at));
    assert!(pair.stops(&pair.own[1], "2").status.success());
    pair.round();
    pair.ship(0, (One("3", 1, [1, 2]), BOTH), None, 9);
    let near = pair.fleet.host.path("channel");
    let act = pair.act(0, &[]);
    let out = pair.fleet.author(&words(&act));
    lacks(
        &out,
        &format!("{near}: tool release 2 stands here, and a `stop` ended its tree in "),
    );
    lacks(
        &out,
        "That comes ahead of this activation, by the same `stop` with each file or by `advance`",
    );
    assert_eq!(pair.now(0)[1], 2, "{out:?}");
    let said = pair.advance();
    assert_eq!(pair.now(0)[0], 1, "{said}");
    pair.round();
    // The way back of that cure is gone with it, so the cure goes out again.
    lacks(
        &pair.fleet.author(&words(&act)),
        "release 2 stands no more, and it is the way back of release 3. Ship it again",
    );
    pair.ship(0, (One("3b", 1, [1, 2]), FIRST), None, 9);
    pair.activate(0);
    let out = pair.stops(&pair.own[0], &pair.now(0)[1].to_string());
    assert!(out.status.success(), "{out:?}");
    assert_eq!(pair.now(0)[..2], [json!(1), Value::Null], "{out:?}");
}

/// Release 2 stands in both channels, and the first one goes on to release 3. A `stop` ends release 2 in the second channel, whose head forgets that once the tree of
/// release 3 stands there too. Then that tree is stopped in both. Rejects an `advance` that leaves release 2 in force in the first channel, where it came back.
#[test]
fn advance_ends_a_stopped_tree_that_the_stop_of_a_later_one_brought_back() {
    for both in [true, false] {
        let pair = Pair::new();
        let tree = pair.ship(0, (BOTH, FIRST), None, 9);
        pair.ship(1, (BOTH, FIRST), Some(&tree), 9);
        (0..2).for_each(|at| pair.activate(at));
        let third = One("3", 1, [1, 2]);
        let later = pair.ship(0, (third, BOTH), None, 9);
        pair.activate(0);
        assert!(pair.stops(&pair.own[1], "2").status.success());
        std::thread::sleep(Duration::from_millis(20));
        let said = pair.advance();
        assert_eq!([0, 1].map(|at| pair.now(at)[0].clone()), [3, 1], "{said}");
        pair.round();
        pair.ship(1, (One("cure", 1, [1, 2]), FIRST), Some(&later), 9);
        pair.activate(1);
        std::thread::sleep(Duration::from_millis(20));
        if both {
            let out = pair.stops(&pair.files, "3");
            assert!(out.status.success(), "{out:?}");
        } else {
            assert!(pair.stops(&pair.own[1], "4").status.success());
            pair.advance();
        }
        let said = pair.advance();
        pair.round();
        let left = pair.now(0);
        assert_eq!(left[..2], [json!(1), Value::Null], "{both}: {said}");
    }
}

/// Number 2 is another tree in each channel. The one in the first channel was stopped, and so was its cure. Rejects the same `stop` with both files that then ends the
/// sound release of the second channel: the head of the first one names its release 2 by the number alone.
#[test]
fn a_stop_made_again_ends_no_other_tree_behind_a_cure_that_was_stopped_too() {
    let pair = Pair::new();
    for (at, name) in [(0, "2"), (1, "sound")] {
        pair.ship(at, (One(name, 1, [1, 2]), FIRST), None, 9);
    }
    (0..2).for_each(|at| pair.activate(at));
    assert!(pair.stops(&pair.own[0], "2").status.success());
    pair.round();
    pair.ship(0, (One("3", 1, [1, 2]), FIRST), None, 9);
    pair.activate(0);
    let cure = pair.now(0)[1].to_string();
    assert!(pair.stops(&pair.own[0], &cure).status.success());
    pair.round();
    let far = pair.now(1);
    let out = pair.stop();
    assert_eq!((pair.now(1), &far[1]), (far.clone(), &json!(2)), "{out:?}");
    lacks(&out, "one channel at a time");
}

/// After `forget` removes `h2` from the second channel, `--behind` in the first channel still names `h2` as a host the activation leaves behind.
#[test]
fn a_host_that_forget_took_out_of_the_second_channel_is_a_party_of_the_first() {
    let pair = Pair::new();
    let tree = pair.ship(0, (BOTH, FIRST), None, 9);
    pair.ship(1, (BOTH, FIRST), Some(&tree), 9);
    (0..2).for_each(|at| pair.activate(at));
    let report = pair.fleet.host.dir.join("other/hosts/h2.json");
    change(&report, |report| report["at"] = ago(120).trim().into());
    let forget = ["forget", &pair.own[1], &pair.key, "h2", "it is on hold"];
    passes(&pair.fleet.author(&forget));
    let first = || (0..2).for_each(|_| pair.fleet.reports(1));
    let line = |said: &str| {
        let line = said.lines().find(|line| line.contains("h2"));
        line.map(str::to_owned).unwrap_or_else(|| panic!("{said}"))
    };
    let third = One("3", 1, [1, 2]);
    let mut own = said(third, BOTH);
    own["targets"]["hosts"] = json!({"h1": ["c1"]});
    pair.fleet
        .checked("channel", &pair.fleet.component("tool", "3", &own).words());
    first();
    let act = pair.act(0, &[]);
    lacks(&pair.fleet.author(&words(&act)), "h2: no report since ");
    // The mark of an earlier build does not say what the host had, and it is the one host of that channel.
    let mark = fs::read(&report).unwrap();
    change(&report, |mark| {
        for name in ["last", "joins"] {
            mark.as_object_mut().unwrap().remove(name);
        }
    });
    let without = pair.act(0, &[]);
    let who = "h2: the publisher forgot it at ";
    lacks(&pair.fleet.author(&words(&without)), who);
    fs::write(&report, mark).unwrap();
    let act = pair.act(0, &["--behind", "h2 its hold ends tomorrow"]);
    let asked = pair.fleet.asks("channel", &words(&act));
    assert!(
        line(&asked).contains("it leaves behind h2: no report since "),
        "{asked}"
    );
    passes(&pair.fleet.again(&words(&act), &pair.fleet.pass_of(&asked)));
    first();
    let line = line(&pair.advance());
    assert!(
        line.contains("The publisher forgot h2: it is on hold. Its next report ends this")
            && !line.contains(" by 2"),
        "{line}"
    );
}

/// A sandbox shows the store read-only. Rejects an `effective` that knows no process there: a lock needs no write.
#[test]
fn a_look_in_a_sandbox_that_shows_the_store_read_only_reads_the_leases() {
    let fleet = Fleet::new();
    fleet.takes("tool", &said(BOTH, FIRST));
    fleet.reports(1);
    let store = fleet.host.dir.join("store-1");
    let own = |who: &str| {
        let mut call = Command::new("chmod");
        let done = call.args(["-R", who]).arg(&store).status();
        assert!(done.unwrap().success());
    };
    let (code, before) = fleet.effective(1, &[]);
    own("a-w");
    let (there, said) = fleet.effective(1, &[]);
    own("u+w");
    assert_eq!(
        (there, &said["loaded"]),
        (code, &before["loaded"]),
        "{said}"
    );
}

/// The one host of the second channel is gone for good, so nobody there hears this release. Rejects a text for both roles that leaves that word of the keeper out
/// with the channel.
#[test]
fn a_host_that_is_gone_for_good_stands_in_the_text_also_as_the_last_one_of_a_channel() {
    let pair = Pair::new();
    let report = pair.fleet.host.dir.join("other/hosts/h2.json");
    change(&report, |report| report["at"] = ago(120).trim().into());
    let why = "the machine was given back";
    let forget = ["forget", &pair.own[1], &pair.key, "h2", why, "--gone"];
    passes(&pair.fleet.author(&forget));
    let mut own = said(BOTH, FIRST);
    own["targets"]["hosts"] = json!({"h1": ["c1"]});
    let made = pair.fleet.component("tool", "2", &own);
    pair.fleet.checked("channel", &made.words());
    (0..2).for_each(|_| pair.fleet.reports(1));
    let asked = pair.fleet.asks("channel", &words(&pair.act(0, &[])));
    assert!(asked.contains(&format!("h2: {why}\n")), "{asked}");
}

/// The other channel stopped a tree by a clock that is ahead, and its head forgot that once a cure stood. Rejects a `ship` of this tree here, since the next
/// `advance` ends it by that `stop`, and a text for both roles without that `stop`. In the second round another machine let the cure stand, and this one reads
/// that head first in a `freeze`.
#[test]
fn a_tree_that_another_channel_stopped_by_a_later_clock_waits_for_that_time() {
    [false, true].into_iter().for_each(stopped_by_a_later_clock);
}

fn stopped_by_a_later_clock(elsewhere: bool) {
    let pair = Pair::new();
    let copies = |word: &'static str| {
        let files = fs::read_dir(&pair.fleet.host.dir).unwrap().flatten();
        files.map(|file| file.path()).filter(move |file| {
            let name = file.file_name().unwrap().to_string_lossy();
            name.starts_with(word)
        })
    };
    let dropped = || {
        let files =
            copies("key.manifests.").flat_map(|place| fs::read_dir(place).unwrap().flatten());
        let files = files.map(|file| file.path());
        files.filter(|file| {
            file.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("stop.")
        })
    };
    let tree = pair.ship(1, (BOTH, FIRST), None, 9);
    passes(&pair.stops(&pair.own[1], "2"));
    let place = pair.fleet.host.dir.join("other/head.json");
    let mut head = body(&place);
    let row = &mut head["kits"]["tool"];
    let mut stops: Vec<_> = row["stops"].take().as_array().cloned().unwrap_or_default();
    stops.extend(Some(row["back"].take()).filter(Value::is_object));
    assert_eq!(stops.len(), 1, "{stops:?}");
    stops[0]["at"] = ago(-10).trim().into();
    row["stops"] = json!(stops);
    row.as_object_mut().unwrap().remove("back");
    head["serial"] = (head["serial"].as_u64().unwrap() + 1).into();
    sign_at(&pair.fleet.host, "other/head.json", &head);
    pair.advance();
    let theirs = |file: &PathBuf| {
        file.is_file()
            && json_at(file)["source"]
                .as_str()
                .is_some_and(|source| source.ends_with("/other"))
    };
    let before: Vec<_> = copies("key.head")
        .filter(theirs)
        .map(|file| (fs::read(&file).unwrap(), file))
        .collect();
    assert!(!before.is_empty());
    let cure = One("3", 1, [1, 2]);
    let own = pair.ship(1, (cure, FIRST), None, 9);
    pair.ship(0, (cure, FIRST), Some(&own), 9);
    (0..2).for_each(|at| pair.activate(at));
    let row = pair.row(1);
    assert!(row["stops"].is_null() && row["back"].is_null(), "{row}");
    if elsewhere {
        dropped().for_each(|file| fs::remove_file(file).unwrap());
        before
            .iter()
            .for_each(|(text, file)| fs::write(file, text).unwrap());
        let freeze = ["freeze", &pair.own[1], &pair.key, "a hand looks", "tool"];
        passes(&pair.fleet.author(&freeze));
    }
    let mut own = said(One("2 again", 1, [1, 2]), cure);
    own["targets"]["hosts"] = json!({"h1": ["c1"]});
    let made = pair.fleet.component("tool", "2 again", &own);
    let mut again = made.words();
    again[5] = &tree;
    let out = pair.fleet.author(&again);
    lacks(&out, "the `stop` of this very tree in ");
    lacks(&out, "So that `stop` would end this release too");
    for file in dropped() {
        change(&file, |own| own["stop"]["at"] = ago(1).trim().into());
    }
    let asked = pair.fleet.asks("channel", &again);
    passes(&pair.fleet.again(&again, &pair.fleet.pass_of(&asked)));
    let word = "a `stop` ended this very tree in ";
    assert!(
        asked.contains(word) && asked.contains("Release 2 was stopped at "),
        "{asked}"
    );
}

/// A ship was cut off behind its record, and the other channel stopped this very tree since. Rejects a next try that goes on under that record, since the next
/// `advance` ends it by the time in there.
#[test]
fn a_ship_that_was_cut_off_ahead_of_a_stop_of_its_tree_takes_the_next_number() {
    let pair = Pair::new();
    let head = pair.fleet.host.dir.join("channel/head.json");
    let before = fs::read(&head).unwrap();
    let tree = pair.ship(0, (BOTH, FIRST), None, 9);
    fs::write(&head, before).unwrap();
    pair.fleet.never_read("channel");
    pair.ship(1, (BOTH, FIRST), Some(&tree), 9);
    std::thread::sleep(Duration::from_millis(20));
    passes(&pair.stops(&pair.own[1], "2"));
    std::thread::sleep(Duration::from_millis(20));
    pair.ship(0, (BOTH, FIRST), Some(&tree), 9);
    pair.advance();
    assert_eq!(pair.now(0)[2], 3, "{}", pair.row(0));
}

/// Release 2 identifies a different tree in each channel. The first channel has already stopped its release 2, and its record of that tree is unreadable or
/// gone. A `stop` over both channels leaves release 2 active in the second channel.
#[test]
fn a_stop_made_again_ends_no_release_beside_one_whose_tree_nobody_can_name() {
    let later = ["a", "b", "c", "d", "e", "f", "g", "h", "i"];
    for (shut, gone, cures) in [
        (Some("releases/2.json"), false, &later[..0]),
        (Some("releases/2.json"), true, &later[..0]),
        (Some("stood/4.json"), false, &later[..1]),
        (None, false, &later[..]),
    ] {
        let pair = Pair::new();
        for (at, name) in [(0, "2"), (1, "sound")] {
            pair.ship(at, (One(name, 1, [1, 2]), FIRST), None, 9);
        }
        (0..2).for_each(|at| pair.activate(at));
        assert!(pair.stops(&pair.own[0], "2").status.success());
        pair.round();
        for name in cures {
            pair.ship(0, (One(name, 1, [1, 2]), FIRST), None, 9);
            if shut.is_some() {
                pair.activate(0);
            }
            let [_, active, waits] = pair.now(0);
            let n = if active.is_null() { waits } else { active };
            assert!(pair.stops(&pair.own[0], &n.to_string()).status.success());
            pair.round();
        }
        let shut = shut.map(|name| pair.fleet.host.dir.join("channel/tool").join(name));
        let mode = |mode| match &shut {
            Some(file) if gone && mode == 0 => fs::remove_file(file).unwrap(),
            Some(file) if !gone => fs::set_permissions(file, Permissions::from_mode(mode)).unwrap(),
            _ => {}
        };
        let far = pair.now(1);
        mode(0o000);
        let out = pair.stop();
        mode(0o644);
        assert_eq!((pair.now(1), &far[1]), (far.clone(), &json!(2)), "{out:?}");
        lacks(&out, "one channel at a time");
        lacks(
            &out,
            &format!("the channel alone where it goes on, {},", pair.own[1]),
        );
    }
}

/// Release 2 is a harm in the first channel, and its cure is active there. The second channel has a sound release under that number. One record of the first
/// channel is shut, or the word on the cure is gone, half written or by another key, as the `stop` of release 2 comes again with the files of both.
#[test]
fn a_stop_made_again_behind_a_cure_ends_no_release_of_the_other_channel() {
    let cases = [
        ("releases/2.json", "shut"),
        ("stood/3.json", "shut"),
        ("stood/3.json", "gone"),
        ("stood/3.json", "half"),
        ("stood/3.json", "another key"),
    ];
    for (shut, how) in cases {
        let pair = Pair::new();
        for (at, name) in [(0, "2"), (1, "sound")] {
            pair.ship(at, (One(name, 1, [1, 2]), FIRST), None, 9);
        }
        (0..2).for_each(|at| pair.activate(at));
        assert!(pair.stops(&pair.own[0], "2").status.success());
        pair.round();
        pair.ship(0, (One("cure", 1, [1, 2]), FIRST), None, 9);
        pair.activate(0);
        let far = pair.now(1);
        let stood = pair.row(0)["stands"]["generation"].to_string();
        let shut = shut.replace("3", &stood);
        let file = pair.fleet.host.dir.join("channel/tool").join(shut);
        let text = fs::read_to_string(&file).unwrap();
        match how {
            "shut" => fs::set_permissions(&file, Permissions::from_mode(0o000)).unwrap(),
            "gone" => fs::remove_file(&file).unwrap(),
            "half" => fs::write(&file, &text[..text.len() / 2]).unwrap(),
            _ => {
                let word = text.replace("signature\":\"", "signature\":\"00");
                assert_ne!(word, text);
                fs::write(&file, word).unwrap();
            }
        }
        let out = pair.stop();
        assert_eq!(
            (pair.now(1), &far[1]),
            (far.clone(), &json!(2)),
            "{how}: {out:?}"
        );
        lacks(&out, "one channel at a time");
    }
}

/// Release 2 of the first channel waited for its `activate` until a `stop`, and a cure can be active there behind that. Its manifest is shut as that `stop` comes again with the files of
/// both. A sound release 2 of the other channel goes on, and 0 is no answer while the same harm is active there.
#[test]
fn a_stop_that_cannot_read_a_manifest_says_so_and_ends_no_sound_release() {
    for (same, cured) in [(false, false), (false, true), (true, false)] {
        let pair = Pair::new();
        let harm = pair.ship(0, (One("2", 1, [1, 2]), FIRST), None, 9);
        let name = if same { "2" } else { "sound" };
        let tree = same.then_some(&*harm);
        pair.ship(1, (One(name, 1, [1, 2]), FIRST), tree, 9);
        pair.activate(1);
        assert!(pair.stops(&pair.own[0], "2").status.success());
        pair.round();
        if cured {
            pair.ship(0, (One("cure", 1, [1, 2]), FIRST), None, 9);
            pair.activate(0);
        }
        let far = pair.now(1);
        let file = pair
            .fleet
            .host
            .dir
            .join("channel/communication/tool/2.json");
        fs::set_permissions(&file, Permissions::from_mode(0o000)).unwrap();
        let out = pair.stop();
        fs::set_permissions(&file, Permissions::from_mode(0o644)).unwrap();
        let case = format!("same: {same}, cured: {cured}: {out:?}");
        assert_eq!(far[1], 2, "{case}");
        assert!(same || pair.now(1) == far, "{case}");
        assert!(!out.status.success() || pair.now(1)[1] != 2, "{case}");
    }
}

/// One tree is release 2 in both channels. In the first one it waited until release 3 took its place, and a `stop` ended that one. Release 2 does harm in the second
/// channel, and the `stop` with the files of both ends it at the first try.
#[test]
fn a_stop_ends_a_harm_whose_number_gave_way_in_the_other_channel() {
    let pair = Pair::new();
    let tree = pair.ship(0, (BOTH, FIRST), None, 9);
    pair.ship(1, (BOTH, FIRST), Some(&tree), 9);
    pair.activate(1);
    pair.ship(0, (One("next", 1, [1, 2]), FIRST), None, 9);
    pair.activate(0);
    let third = pair.now(0)[1].to_string();
    assert!(pair.stops(&pair.own[0], &third).status.success());
    pair.round();
    assert_eq!(pair.now(1)[1], 2);
    let out = pair.stop();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(pair.now(1), [json!(1), Value::Null, Value::Null], "{out:?}");
}

#[test]
fn a_stop_of_the_tree_while_its_archive_goes_up_ends_the_record_of_a_cut_off_call() {
    let pair = Pair::new();
    let head = pair.fleet.host.dir.join("channel/head.json");
    let before = fs::read(&head).unwrap();
    let tree = pair.ship(0, (BOTH, FIRST), None, 9);
    fs::write(&head, before).unwrap();
    pair.fleet.never_read("channel");
    pair.ship(1, (BOTH, FIRST), Some(&tree), 9);
    std::thread::sleep(Duration::from_millis(20));
    let mut own = said(BOTH, FIRST);
    own["targets"]["hosts"] = json!({"h1": ["c1"]});
    let made = pair.fleet.component("tool", "2", &own);
    let mut call = made.words();
    call[5] = &tree;
    let passed = pair.fleet.pass_of(&pair.fleet.asks("channel", &call));
    let stop = [
        "stop",
        &pair.own[1],
        &pair.key,
        "tool",
        "2",
        "it loses rows",
    ];
    let between = pair.fleet.in_between(&[stop.map(str::to_owned).to_vec()]);
    let out = pair.fleet.again(&call, &passed);
    assert!(
        fs::read_to_string(between).unwrap().contains("is stopped"),
        "{out:?}"
    );
    lacks(&out, "another call took the number 2 meanwhile");
    assert_eq!(pair.now(0)[2], Value::Null);
    std::thread::sleep(Duration::from_millis(20));
    pair.ship(0, (BOTH, FIRST), Some(&tree), 9);
    assert_eq!(pair.now(0)[2], 3, "{}", pair.row(0));
}
