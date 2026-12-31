//! A campaign takes its word on a way back away again, ahead of its lay or behind it.

use super::words::{last_stands, spoken, three};
use super::*;

const URGENT: [&str; 2] = ["--urgent", "a made reason"];
const HARM: &str = "KIT-STORE-HARM-a.md";
const OFF: &str = "is called off, since ";
const DONE: &str = "this way back was done, so a later release is needed";
/// The two ends of a word: its file is taken away, or a later `KIT-STORE-FREE` stands.
const ENDS: [&str; 2] = ["gone", "freed"];

impl Whole {
    /// `ready` refuses each lay until `quiet`.
    fn busy(&self) {
        let busy = self.host.path("busy");
        fs::write(&busy, "").unwrap();
        let ready = format!("[ ! -e {busy} ] || {{ echo a build is at work; exit 1; }}");
        self.test("ready", &ready);
    }

    fn quiet(&self) {
        fs::remove_file(self.host.dir.join("busy")).unwrap();
    }

    /// The campaign asks for release N, and the lay waits for `ready`.
    fn asks_for(&self, n: u64) {
        self.say(HARM, &format!("back: camp {n}\n"), 60);
        let said = self.host.pass();
        assert_eq!(self.read("a"), "3", "{said}");
        assert_eq!(self.recall()["to"]["generation"], n, "{said}");
    }

    fn word_ends(&self, how: &str) {
        match how {
            "gone" => fs::remove_file(self.host.dir.join("said/whole").join(HARM)).unwrap(),
            _ => drop(self.say("KIT-STORE-FREE", "", 30)),
        }
    }

    fn noted(&self) -> Value {
        json_at(&self.host.dir.join("store/state.json"))
    }

    fn recall(&self) -> Value {
        self.noted()["recalls"]["whole/camp"].clone()
    }

    /// Three more passes, and what `a`, `b` and `d` hold behind them.
    fn settles(&self) -> [String; 3] {
        for _ in 0..3 {
            self.host.pass();
        }
        ["a", "b", "d"].map(|path| self.read(path))
    }
}

/// Release 3 runs with the campaign's change in `b`, and the way back to release 2 waits for `ready`.
fn waiting() -> Whole {
    let whole = three();
    fs::write(whole.at("b"), "mine").unwrap();
    whole.busy();
    whole.asks_for(2);
    whole
}

#[test]
fn the_end_of_a_word_calls_off_a_way_back_that_waits() {
    for how in ENDS {
        let whole = waiting();
        whole.word_ends(how);
        let said = whole.host.pass();
        assert!(
            said.contains("the way back to release 2 is called off"),
            "{how}: {said}"
        );
        assert!(!said.contains("The files of release 2"), "{how}: {said}");
        assert!(!said.contains("fault since"), "{how}: {said}");
        whole.quiet();
        assert_eq!(whole.settles(), ["3", "mine", "3"], "{how}");
        let said = whole.host.top(&["status"], 0);
        assert!(
            said.contains("release 3 has passed its checks, the newest"),
            "{how}: {said}"
        );
        assert!(said.contains(OFF) && !said.contains(DONE), "{how}: {said}");
    }
}

#[test]
fn a_way_back_that_was_done_outlives_its_word_and_status_says_so() {
    for how in ENDS {
        let whole = waiting();
        whole.quiet();
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "2", "{how}: {said}");
        assert!(!said.contains(DONE), "{how}: {said}");
        whole.word_ends(how);
        assert_eq!(whole.settles(), ["2", "mine", "absent"], "{how}");
        let said = whole.host.top(&["status"], 0);
        assert!(said.contains(DONE) && !said.contains(OFF), "{how}: {said}");
        whole.whole_of("4", &URGENT);
        assert_eq!(whole.settles(), ["4", "mine", "3"], "{how}");
        whole.publish(&["stop", "camp", "4", "it loses rows"]);
        assert_eq!(whole.settles(), ["2", "mine", "absent"], "{how}");
    }
}

#[test]
fn a_revision_of_the_campaign_goes_on_byte_for_byte_behind_the_call_off() {
    for how in ENDS {
        let whole = three();
        script(&whole.host.dir.join("renew"), "echo anew >> SUMS");
        fs::write(whole.at("b"), "mine").unwrap();
        let own = whole.revise();
        whole.renew(&[("renewed", json!(["SUMS"])), ("renew", "renew".into())]);
        whole.busy();
        let before = whole.tree();
        whole.asks_for(2);
        whole.word_ends(how);
        let said = whole.host.pass();
        whole.quiet();
        assert_eq!(whole.settles(), ["3", "mine", "3"], "{how}: {said}");
        assert_eq!(
            (whole.revision(), whole.tree()),
            (own, before),
            "{how}: {said}"
        );
        let said = whole.host.top(&["status"], 0);
        let own = "whole camp: release 3 in this campaign's own revision ";
        assert!(
            said.contains(own) && said.contains(" has passed its checks, the newest"),
            "{how}: {said}"
        );
        whole.renew(&[("checks", json!({"reads": null}))]);
        whole.publish(&["stop", "camp", "3", "it loses rows"]);
        assert_eq!(whole.settles(), ["2", "mine", "absent"], "{how}");
    }
}

/// A join of programs alone runs what passed its checks last. A later hold keeps those of release 2 from their begin.
#[test]
fn a_join_of_programs_alone_stays_where_the_checks_of_the_way_back_have_not_ended() {
    for done in [false, true] {
        let host = Host::new();
        let words = host.dir.join("said/made");
        directory(&words).unwrap();
        std::os::unix::fs::symlink(host.dir.join("said"), host.dir.join("store/words")).unwrap();
        let publish = |words: &[&str]| {
            let (channel, key) = (host.path("channel.json"), host.path("key"));
            host.ok(&[&[words[0], &channel, &key][..], &words[1..]].concat())
        };
        host.ship("echo release one");
        host.pass();
        publish(&["sign", "tool"]);
        host.ship("echo release two");
        host.pass();
        let say = |name: &str, body: &str, ago: u64| {
            let file = words.join(name);
            fs::write(&file, body).unwrap();
            fs::set_permissions(&file, Permissions::from_mode(0o644)).unwrap();
            let at = std::time::SystemTime::now() - Duration::from_secs(ago);
            fs::File::open(&file).unwrap().set_modified(at).unwrap();
            file
        };
        let hold = (!done).then(|| say("KIT-STORE-HOLD", "", 0));
        let harm = say(HARM, "back: tool 1\n", 60);
        host.pass();
        let runs = ["release two", "release one"][usize::from(done)];
        assert!(host.start().contains(runs), "{done}");
        fs::remove_file(harm).unwrap();
        host.pass();
        if let Some(hold) = hold {
            fs::remove_file(hold).unwrap();
        }
        host.pass();
        let said = host.pass();
        assert!(host.start().contains(runs), "{done}: {said}");
        assert_eq!(
            [said.contains(OFF), said.contains(DONE)],
            [!done, done],
            "{said}"
        );
        // Another stop leads back from there.
        if !done {
            publish(&["stop", "tool", "2", "it loses rows"]);
            host.pass();
            assert!(host.start().contains("release one"));
        }
    }
}

/// One file asks for a kit of programs, whose way back is done, and for a kit of files, whose lay waits.
#[test]
fn the_end_of_a_word_counts_for_each_kit_alone() {
    let whole = three();
    let host = &whole.host;
    let own = host.dir.join("work/starts");
    script(&own, "echo own");
    let join = json!({"campaign": "whole", "kit": "tool", "contract": "v1", "checks": {"says": "says"},
        "programs": {own.to_str().unwrap(): "bin/tool"}});
    fs::write(host.dir.join("starts.json"), join.to_string()).unwrap();
    host.top(&["join", &host.path("starts.json")], 0);
    host.ship("echo release one");
    host.pass();
    whole.publish(&["sign", "tool"]);
    host.ship("echo release two");
    let starts = || text(&Command::new(&own).output().unwrap().stdout);
    let said = host.pass();
    assert_eq!(starts(), "release two", "{said}");
    whole.busy();
    whole.say(HARM, "back: tool 1\nback: camp 2\n", 60);
    let said = host.pass();
    assert_eq!(
        (&*starts(), &*whole.read("a")),
        ("release one", "3"),
        "{said}"
    );
    whole.word_ends("gone");
    let said = host.pass();
    assert!(
        said.contains("whole/camp: the way back to release 2 is called off"),
        "{said}"
    );
    assert!(
        said.contains(DONE) && !said.contains("whole/tool: the way back"),
        "{said}"
    );
    whole.quiet();
    whole.settles();
    assert_eq!((&*starts(), &*whole.read("a")), ("release one", "3"));
}

/// The kill comes as the checks of release 2 begin.
#[test]
fn a_kill_behind_the_publication_leaves_nothing_of_the_way_back() {
    let whole = three();
    let verify = whole.host.dir.join("store/checks/whole/camp/verify");
    let kept = whole.host.dir.join("verify");
    fs::rename(&verify, &kept).unwrap();
    script(&verify, "kill -9 $PPID");
    whole.say(HARM, "back: camp 2\n", 60);
    let pass = whole
        .host
        .command()
        .args(["pass", &whole.host.path("store")])
        .output();
    assert_eq!(pass.unwrap().status.signal(), Some(9));
    fs::rename(&kept, &verify).unwrap();
    assert_eq!(whole.recall()["to"]["generation"], 2);
    whole.word_ends("gone");
    let said = whole.host.pass();
    assert!(
        said.contains(OFF) && !said.contains("fault since"),
        "{said}"
    );
    assert!(
        said.contains("release 3 has passed its checks, the newest"),
        "{said}"
    );
    assert_eq!(whole.settles(), ["3", "1", "3"]);
}

/// The store as a kill leaves it between the note of the word and the publication.
#[test]
fn a_way_back_that_was_noted_alone_ends_with_no_new_number() {
    let whole = three();
    whole.busy();
    let host = &whole.host;
    let (store, before) = (host.dir.join("store"), host.dir.join("before"));
    let copy = Command::new("cp")
        .arg("-a")
        .args([&store, &before])
        .status();
    assert!(copy.unwrap().success());
    whole.asks_for(2);
    let noted = whole.noted();
    fs::rename(&store, host.dir.join("behind")).unwrap();
    fs::rename(&before, &store).unwrap();
    change(&store.join("state.json"), |state| {
        for name in ["recalls", "asked", "led", "by"] {
            state[name] = noted[name].clone();
        }
    });
    whole.word_ends("gone");
    let said = host.pass();
    assert!(
        said.contains(OFF) && !said.contains("fault since"),
        "{said}"
    );
    whole.quiet();
    assert_eq!(whole.settles(), ["3", "1", "3"]);
    let record = json_at(&store.join("lays/whole.camp.json"));
    assert_eq!(record["generation"], 3000);
}

#[test]
fn a_freeze_behind_the_call_off_lays_nothing_of_the_way_back() {
    for early in [false, true] {
        let whole = waiting();
        whole.word_ends("gone");
        if !early {
            whole.host.pass();
        }
        whole.publish(&["freeze", "a doubt"]);
        let said = whole.host.pass();
        assert!(!said.contains("The files of release 2"), "{early}: {said}");
        whole.quiet();
        assert_eq!(whole.settles(), ["3", "mine", "3"], "{early}");
        whole.publish(&["lift"]);
        assert_eq!(whole.settles(), ["3", "mine", "3"], "{early}");
    }
}

/// Guards what main does. The stop stands ahead of the pass that calls the way back off, or behind it.
#[test]
fn a_stop_still_leads_back_behind_the_call_off() {
    for early in [false, true] {
        for frozen in [false, true] {
            let whole = waiting();
            // The check of `three` lets no stop leave out `d`.
            whole.renew(&[("checks", json!({"reads": null}))]);
            whole.word_ends("gone");
            if !early {
                whole.host.pass();
            }
            if frozen {
                whole.publish(&["freeze", "a doubt"]);
            }
            whole.publish(&["stop", "camp", "3", "it loses rows"]);
            whole.host.pass();
            assert_eq!(whole.read("a"), "3", "{early} {frozen}");
            whole.quiet();
            assert_eq!(
                whole.settles(),
                ["2", "mine", "absent"],
                "{early} {frozen}: {}",
                whole.host.top(&["status"], 0)
            );
            let said = whole.host.top(&["status"], 0);
            assert!(!said.contains(OFF), "{early} {frozen}: {said}");
        }
    }
}

/// Release 4 waits behind the way back, or it comes later. Rejects a store that notes release 3 as what ran ahead of itself.
#[test]
fn a_later_release_comes_behind_the_call_off_and_its_stop_leads_to_the_one_that_ran() {
    for (early, stands) in [(true, false), (true, true), (false, false)] {
        let whole = waiting();
        let ships = || {
            whole.whole_of("4", &URGENT);
            if stands {
                last_stands(&whole, 4);
            }
        };
        if early {
            ships();
            whole.host.pass();
            assert_eq!(whole.read("a"), "3");
        }
        whole.word_ends("gone");
        whole.host.pass();
        whole.quiet();
        if !early {
            assert_eq!(whole.settles(), ["3", "mine", "3"]);
            assert_eq!(whole.noted()["before_of"]["whole/camp"], 2);
            ships();
        }
        assert_eq!(whole.settles(), ["4", "mine", "3"], "{early} {stands}");
        assert_eq!(
            whole.noted()["before_of"]["whole/camp"],
            3,
            "{early} {stands}"
        );
        assert!(!whole.host.top(&["status"], 0).contains(OFF));
        if !stands {
            whole.publish(&["stop", "camp", "4", "it loses rows"]);
            assert_eq!(whole.settles(), ["3", "mine", "3"], "{early}");
        }
    }
}

/// The same line in a file of the same name: behind the end of the former file, and again where the `KIT-STORE-FREE` over it is gone.
#[test]
fn a_word_that_stands_again_behind_the_call_off_asks_anew() {
    for how in ["gone", "freed", "free is gone"] {
        let whole = waiting();
        whole.word_ends(how);
        let said = whole.host.pass();
        assert!(said.contains(OFF), "{how}: {said}");
        match how {
            "free is gone" => {
                fs::remove_file(whole.host.dir.join("said/whole/KIT-STORE-FREE")).unwrap()
            }
            _ => drop(whole.say(HARM, "back: camp 2\n", 5)),
        }
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "3", "{how}: {said}");
        assert!(!said.contains(OFF), "{how}: {said}");
        whole.quiet();
        assert_eq!(whole.settles(), ["2", "mine", "absent"], "{how}");
    }
}

/// Guards what main does: no file asked for these.
#[test]
fn a_way_back_by_hand_is_still_ended_by_no_file() {
    for over in [false, true] {
        let whole = three();
        whole.busy();
        if over {
            whole.asks_for(1);
        } else {
            whole.say(HARM, "It loses rows.\n", 60);
        }
        whole
            .host
            .top(&["go-back", "whole", "camp", "2", "it loses rows"], 0);
        assert_eq!(whole.read("a"), "3", "{over}");
        whole.word_ends("gone");
        whole.host.pass();
        whole.quiet();
        assert_eq!(whole.settles(), ["2", "1", "absent"], "{over}");
        assert!(!whole.host.top(&["status"], 0).contains(OFF), "{over}");
    }
}

/// The word of a file takes the place of a way back by hand, and its end gives that back.
#[test]
fn the_end_of_a_later_word_gives_the_way_back_by_hand_its_turn() {
    let whole = three();
    whole.busy();
    whole
        .host
        .top(&["go-back", "whole", "camp", "2", "it loses rows"], 0);
    whole.asks_for(1);
    whole.word_ends("gone");
    whole.host.pass();
    assert_eq!(whole.recall()["to"]["generation"], 2);
    whole.quiet();
    assert_eq!(whole.settles(), ["2", "1", "absent"]);
}

/// Guards what main does: the store does not know that the word is gone.
#[test]
fn a_place_that_is_closed_or_does_not_read_still_calls_nothing_off() {
    let whole = waiting();
    let (said, own) = (
        whole.host.dir.join("said"),
        whole.host.dir.join("said/whole"),
    );
    let away = whole.host.dir.join("away");
    let stays = |what: &str| {
        let said = whole.host.pass();
        assert!(!said.contains(OFF), "{what}: {said}");
        assert_eq!(whole.recall()["to"]["generation"], 2, "{what}: {said}");
    };
    for mode in [0o000, 0o700, 0o711, 0o644] {
        fs::set_permissions(&own, Permissions::from_mode(mode)).unwrap();
        stays(&format!("{mode:o}"));
        fs::set_permissions(&own, Permissions::from_mode(0o755)).unwrap();
    }
    fs::set_permissions(own.join(HARM), Permissions::from_mode(0o600)).unwrap();
    stays("a closed file");
    fs::set_permissions(own.join(HARM), Permissions::from_mode(0o644)).unwrap();
    fs::rename(&said, &away).unwrap();
    stays("a link that leads nowhere");
    fs::rename(&away, &said).unwrap();
    let free = whole.say("KIT-STORE-FREE", "", 30);
    fs::set_permissions(&free, Permissions::from_mode(0o600)).unwrap();
    stays("a closed word that frees");
    fs::remove_file(free).unwrap();
    whole.quiet();
    assert_eq!(whole.settles(), ["2", "mine", "absent"]);
}

/// Guards what main does: the state names no word that asked, so nothing can say that it is gone.
#[test]
fn a_way_back_that_an_earlier_build_noted_is_still_carried_out() {
    let whole = waiting();
    change(&whole.host.dir.join("store/state.json"), |state| {
        state.as_object_mut().unwrap().remove("by");
    });
    whole.word_ends("gone");
    whole.quiet();
    assert_eq!(whole.settles(), ["2", "mine", "absent"]);
}

/// A second file asks for release 1. Rejects a store where its end brings release 3 back, which did harm by the first one.
#[test]
fn the_end_of_a_second_word_leaves_the_way_back_of_the_first_one() {
    for first in ["done", "waits", "gone too"] {
        let whole = waiting();
        if first == "done" {
            whole.quiet();
            whole.host.pass();
            assert_eq!(whole.read("a"), "2");
            whole.busy();
        }
        let runs = whole.read("a");
        let second = whole.say("KIT-STORE-HARM-b.md", "back: camp 1\n", 20);
        whole.host.pass();
        assert_eq!(whole.recall()["to"]["generation"], 1, "{first}");
        assert_eq!(whole.read("a"), runs, "{first}");
        fs::remove_file(second).unwrap();
        if first == "gone too" {
            whole.word_ends("gone");
        }
        whole.host.pass();
        whole.quiet();
        let last = match first {
            "gone too" => ["3", "mine", "3"],
            _ => ["2", "mine", "absent"],
        };
        assert_eq!(whole.settles(), last, "{first}");
        let said = whole.host.top(&["status"], 0);
        assert!(!said.contains("way back of whole/camp"), "{first}: {said}");
        if first == "done" {
            whole.word_ends("gone");
            assert_eq!(whole.settles(), last);
            let said = whole.host.top(&["status"], 0);
            assert!(said.contains(DONE), "{said}");
        }
    }
}

/// The file is written again while its way back waits, with another release in it or behind a `KIT-STORE-FREE`, and then it goes.
#[test]
fn a_word_that_was_written_again_ends_as_a_whole() {
    for to in [1, 2] {
        let whole = waiting();
        if to == 2 {
            whole.word_ends("freed");
        }
        whole.say(HARM, &format!("back: camp {to}\n"), 20);
        let said = whole.host.pass();
        assert_eq!(whole.recall()["to"]["generation"], to, "{said}");
        whole.word_ends("gone");
        let said = whole.host.pass();
        assert!(said.contains(OFF), "{to}: {said}");
        let state = whole.noted();
        let left = [&state["recalls"], &state["left"]].map(|all| all["whole/camp"].is_null());
        assert_eq!(left, [true, true], "{to}: {state}");
        whole.quiet();
        assert_eq!(whole.settles(), ["3", "mine", "3"], "{to}");
    }
}

/// Release 4 has passed its checks and waits for `ready` as the campaign asks for release 2.
#[test]
fn a_release_that_waited_ahead_of_the_word_comes_behind_the_call_off() {
    let whole = three();
    fs::write(whole.at("b"), "mine").unwrap();
    whole.busy();
    whole.whole_of("4", &URGENT);
    whole.host.pass();
    whole.asks_for(2);
    whole.word_ends("gone");
    whole.host.pass();
    whole.quiet();
    assert_eq!(whole.settles(), ["4", "mine", "3"]);
    whole.publish(&["stop", "camp", "4", "it loses rows"]);
    assert_eq!(whole.settles(), ["3", "mine", "3"]);
}

/// Counts the good jobs since `SINCE`, and one that failed since then fails the release.
const USED: &str =
    "since() { awk -v s=\"$SINCE\" -v how=$1 '$1 >= s && $2 == how' jobs | wc -l; }\n\
    [ $(since bad) = 0 ] || { echo a job failed by the release; exit 1; }\nsince ok";

impl Whole {
    fn job(&self, how: &str) {
        let now = Command::new("date").args(["-u", "+%FT%T.%3NZ"]).output();
        let line = format!("{} {how}\n", text(&now.unwrap().stdout));
        let jobs = fs::read_to_string(self.at("jobs")).unwrap_or_default();
        fs::write(self.at("jobs"), jobs + &line).unwrap();
    }

    /// The next publication of the store fails while ACT runs.
    fn fails(&self, act: impl FnOnce()) {
        let store = self.host.dir.join("store/store/whole.camp");
        let mode = |mode| fs::set_permissions(&store, Permissions::from_mode(mode)).unwrap();
        mode(0o500);
        act();
        mode(0o700);
    }

    /// The number that the last way back noted, and the last one that the store was given.
    fn numbers(&self) -> [Value; 2] {
        let given = self
            .host
            .dir
            .join("store/store/whole.camp/publication-camp.json");
        let back = json_at(&self.host.dir.join("store/checks/whole/camp/back"));
        [back, json_at(&given)["distributed"]["generation"].clone()]
    }
}

/// Each new file takes the place of the one before it while the lay waits.
#[test]
fn the_state_holds_one_word_however_many_took_its_place() {
    let whole = waiting();
    let size = |whole: &Whole| whole.noted()["by"].to_string().len();
    let mut sizes = Vec::new();
    let mut last = whole.host.dir.join("said/whole").join(HARM);
    for n in 10..22 {
        let next = whole.say(&format!("KIT-STORE-HARM-{n}.md"), "back: camp 2\n", 40 - n);
        whole.host.pass();
        fs::remove_file(std::mem::replace(&mut last, next)).unwrap();
        sizes.push(size(&whole));
    }
    sizes.dedup();
    assert_eq!(sizes.len(), 1, "{sizes:?}");
    fs::remove_file(last).unwrap();
    whole.host.pass();
    assert!(whole.recall().is_null());
    whole.quiet();
    assert_eq!(whole.settles(), ["3", "mine", "3"]);
}

/// Guards what main does. The name of the file has as many letters as a directory takes.
#[test]
fn the_channel_still_reads_no_more_of_a_way_back() {
    let whole = three();
    whole.busy();
    let name = format!("KIT-STORE-HARM-{}", "x".repeat(240));
    let file = whole.say(&name, "back: camp 2\n", 60);
    for ended in [false, true] {
        whole.host.pass();
        let report = json_at(&whole.host.dir.join("channel/hosts/made-host.json"));
        assert!(!report.to_string().contains(&name), "{report}");
        let last = report["recalls"]["whole/camp"].as_object();
        assert!(ended || last.is_some(), "{report}");
        if let Some(last) = last {
            let names: Vec<_> = last.keys().collect();
            assert_eq!(names, ["at", "from", "of", "to", "why"]);
        }
        if !ended {
            fs::remove_file(&file).unwrap();
        }
    }
}

/// The trial of release 3 began with the change in `b`, and the campaign took that back since, so its revision has the tree of the release. The cleanup
/// keeps no tree that nothing needs. Rejects a store that brings the change back with release 2.
#[test]
fn the_tree_that_a_trial_began_with_stays_while_the_way_back_waits() {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    whole.test("used", "echo 0");
    whole.host.config(0, 0);
    whole.whole_of("2", &[]);
    whole.host.pass();
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    whole.host.pass();
    whole.whole_of("3", &[]);
    whole.host.pass();
    fs::write(whole.at("b"), "1").unwrap();
    whole.revise();
    whole.host.pass();
    whole.busy();
    whole.asks_for(2);
    whole.host.pass();
    whole.word_ends("gone");
    whole.host.pass();
    whole.quiet();
    assert_eq!(whole.settles(), ["3", "1", "3"]);
    whole.publish(&["stop", "camp", "3", "it loses rows"]);
    assert_eq!(whole.settles(), ["2", "1", "absent"]);
}

/// Guards what main does: the cleanup takes the tree that the trial of release 3 began with, once the way back from it is done.
#[test]
fn a_way_back_that_was_done_still_keeps_no_tree_of_the_release_that_it_left() {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    whole.test("used", "echo 0");
    whole.host.config(0, 0);
    for a in ["2", "3"] {
        whole.whole_of(a, &[]);
        whole.host.pass();
    }
    let began = whole.noted()["ran"]["whole/camp"][1].clone();
    let tree = whole.host.dir.join("store/store/whole.camp/releases");
    let tree = tree.join(began.as_str().unwrap());
    assert!(tree.exists());
    whole.say(HARM, "back: camp 2\n", 60);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    whole.word_ends("gone");
    for (a, n) in [("4", 4), ("5", 5), ("6", 6)] {
        whole.whole_of(a, &URGENT);
        last_stands(&whole, n);
        whole.host.pass();
        assert_eq!(whole.read("a"), a);
    }
    whole.settles();
    assert!(!tree.exists(), "{}", whole.noted()["kept"]);
}

/// The word stands again and goes again under a freeze, while the store of the lays takes no write. The number that was called off first counts on.
#[test]
fn a_word_that_was_never_published_keeps_the_number_that_was_called_off() {
    let whole = waiting();
    whole.publish(&["freeze", "a doubt"]);
    whole.word_ends("gone");
    whole.host.pass();
    let lays = whole.host.dir.join("store/lays");
    fs::set_permissions(&lays, Permissions::from_mode(0o500)).unwrap();
    whole.asks_for(2);
    assert_eq!(whole.numbers(), [4000, 4000]);
    fs::set_permissions(&lays, Permissions::from_mode(0o700)).unwrap();
    whole.word_ends("gone");
    whole.host.pass();
    whole.quiet();
    assert_eq!(whole.settles(), ["3", "mine", "3"]);
    whole.publish(&["lift"]);
    assert_eq!(whole.settles(), ["3", "mine", "3"]);
}

/// Releases 2 and 3 are on trial, and the campaign made its change behind the begin of the trial of release 3. The word failed that trial, so `advance`
/// stops release 3 as on main, and the campaign leaves it by that stop.
#[test]
fn the_trial_that_the_word_failed_stays_failed_and_its_stop_leads_back() {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    whole.test("used", "echo 0");
    for a in ["2", "3"] {
        whole.whole_of(a, &[]);
        whole.host.pass();
    }
    let began = whole.noted()["ran"]["whole/camp"].clone();
    assert_eq!(began[0], 3);
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    whole.host.pass();
    whole.busy();
    whole.asks_for(2);
    whole.word_ends("gone");
    whole.host.pass();
    assert_eq!(whole.noted()["ran"]["whole/camp"], began);
    whole.quiet();
    assert_eq!(whole.settles(), ["3", "mine", "3"]);
    let said = whole.publish(&["advance"]);
    assert!(said.contains("release 3 is stopped"), "{said}");
    assert_eq!(whole.settles(), ["2", "mine", "absent"]);
}

/// Guards what main does. A job fails by release 3 while the way back waits, and release 4 is laid as soon as the word is gone. Release 3 had its uses
/// by then or not. Rejects a store where the stop of release 4 lets release 3 stand.
#[test]
fn a_release_that_failed_a_job_behind_the_word_still_never_stands() {
    for passed in [false, true] {
        let whole = spoken();
        whole.publish(&["sign", "camp"]);
        fs::write(whole.at("jobs"), "").unwrap();
        whole.test("used", USED);
        for a in ["2", "3"] {
            whole.whole_of(a, &[]);
            whole.host.pass();
        }
        (0..if passed { 5 } else { 1 }).for_each(|_| whole.job("ok"));
        whole.host.pass();
        whole.busy();
        whole.asks_for(2);
        whole.job("bad");
        whole.whole_of("4", &[]);
        whole.host.pass();
        whole.word_ends("gone");
        whole.quiet();
        whole.settles();
        whole.publish(&["stop", "camp", "4", "it loses rows"]);
        whole.settles();
        (0..6).for_each(|_| whole.job("ok"));
        whole.host.pass();
        let said = whole.publish(&["advance"]);
        assert!(!said.contains("release 3 stands"), "{passed}: {said}");
        let head = body(&whole.host.dir.join("channel/head.json"));
        assert_ne!(head["kits"]["camp"]["stands"]["generation"], 3, "{passed}");
    }
}

/// The store notes the number of a way back and is never given it: its write fails, or a kill comes ahead of all but that note. Release 4 has a wait of
/// its own by then, or it comes later under a harm that holds it. Rejects a store that lays release 4 as a way back, and one that never lays it.
#[test]
fn a_way_back_that_was_never_published_keeps_its_number() {
    for (killed, early) in [(false, false), (true, false), (false, true)] {
        let whole = three();
        fs::write(whole.at("b"), "mine").unwrap();
        whole.busy();
        if early {
            whole.whole_of("4", &URGENT);
            whole.host.pass();
        }
        let left = whole.noted()["left"].clone();
        whole.say(HARM, "back: camp 2\n", 60);
        whole.fails(|| assert!(whole.host.pass().contains("fault since")));
        let given = if early { 4000 } else { 3000 };
        assert_eq!(whole.numbers(), [given + 1000, given]);
        if killed {
            change(&whole.host.dir.join("store/state.json"), |state| {
                state["left"] = left.clone()
            });
        }
        whole.word_ends("gone");
        whole.host.pass();
        if !early {
            assert_eq!(whole.settles(), ["3", "mine", "3"], "{killed}");
            let hold = whole.say("KIT-STORE-HARM-b.md", "It loses rows.\n", 5);
            whole.whole_of("4", &URGENT);
            whole.host.pass();
            assert_eq!(whole.numbers(), [4000, 5000], "{killed}");
            whole.quiet();
            assert_eq!(whole.settles(), ["3", "mine", "3"], "{killed}");
            assert_eq!(whole.numbers(), [4000, 5000], "{killed}");
            fs::remove_file(hold).unwrap();
        } else {
            whole.quiet();
        }
        assert_eq!(whole.settles(), ["4", "mine", "3"], "{killed} {early}");
    }
}

/// The campaign gives a tree of its own under a harm, behind a way back whose publication failed. Rejects a store that takes it for that way back and so
/// lays it past the harm.
#[test]
fn a_revision_takes_no_number_of_a_way_back() {
    let whole = three();
    fs::write(whole.at("b"), "mine").unwrap();
    let own = whole.revise();
    whole.host.pass();
    let tree = whole.host.dir.join("revision");
    let releases = whole.host.dir.join("store/store/whole.camp/releases");
    let copy = Command::new("cp")
        .arg("-a")
        .arg(releases.join(own))
        .arg(&tree)
        .status();
    assert!(copy.unwrap().success());
    fs::set_permissions(tree.join("b"), Permissions::from_mode(0o644)).unwrap();
    fs::write(tree.join("b"), "another").unwrap();
    whole.busy();
    whole.say(HARM, "back: camp 2\n", 60);
    whole.fails(|| drop(whole.host.pass()));
    whole.word_ends("gone");
    whole.host.pass();
    let hold = whole.say("KIT-STORE-HARM-b.md", "It loses rows.\n", 5);
    whole.quiet();
    let revise = ["revise", "whole", "camp", tree.to_str().unwrap()];
    whole.host.top(&revise, 0);
    assert_eq!(whole.settles(), ["3", "mine", "3"]);
    fs::remove_file(hold).unwrap();
    whole.host.pass();
    assert_eq!(whole.settles(), ["3", "another", "3"]);
}

/// Guards what main does: a harm ends a day behind the way back that it asked for. The first file names no release and means release 1, the second one
/// names release 2. The way back to release 1 is laid, or its publication failed and release 2 is.
#[test]
fn a_harm_that_gave_way_to_a_later_word_still_ends_by_the_release_that_it_meant() {
    for (fails, runs, ended) in [(false, "1", 2), (true, "2", 1)] {
        let whole = spoken();
        whole.publish(&["sign", "camp"]);
        whole.test("used", "echo 0");
        whole.whole_of("2", &[]);
        whole.whole_of("3", &[]);
        whole.host.pass();
        whole.busy();
        whole.say(HARM, "back: camp\n", 60);
        match fails {
            true => whole.fails(|| drop(whole.host.pass())),
            false => drop(whole.host.pass()),
        }
        assert_eq!(whole.recall()["to"]["generation"], 1);
        whole.say("KIT-STORE-HARM-b.md", "back: camp 2\n", 20);
        whole.host.pass();
        whole.quiet();
        assert_eq!(whole.settles(), [runs, "1", "absent"], "{fails}");
        let harms = whole.noted()["harms"].clone();
        assert_eq!(harms.as_object().unwrap().len(), ended, "{fails}: {harms}");
    }
}

/// Release 4 came in with the change in `b`, and the campaign took that back since. The publication of the way back to release 3 fails, and a second
/// word asks for release 2. Rejects a store that forgets then what the trial of release 4 began with.
#[test]
fn a_repair_outlives_two_words_that_are_called_off() {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    whole.test("used", "echo 0");
    whole.host.config(0, 0);
    whole.whole_of("2", &[]);
    whole.host.pass();
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    whole.host.pass();
    whole.whole_of("3", &[]);
    whole.whole_of("4", &[]);
    whole.host.pass();
    fs::write(whole.at("b"), "1").unwrap();
    whole.revise();
    whole.host.pass();
    let began = whole.noted()["ran"].clone();
    whole.busy();
    whole.say(HARM, "back: camp 3\n", 60);
    whole.fails(|| drop(whole.host.pass()));
    let second = whole.say("KIT-STORE-HARM-b.md", "back: camp 2\n", 30);
    whole.host.pass();
    assert_ne!(whole.noted()["ran"], began);
    fs::remove_file(second).unwrap();
    whole.word_ends("gone");
    whole.host.pass();
    assert_eq!(whole.noted()["ran"], began);
    whole.quiet();
    assert_eq!(whole.settles(), ["4", "1", "3"]);
    whole
        .host
        .top(&["go-back", "whole", "camp", "2", "it loses rows"], 0);
    assert_eq!(whole.settles(), ["2", "1", "absent"]);
}

/// The state of an earlier build says nothing of the tree that the trial of release 3 began with. Rejects a store that takes the campaign's change for
/// a part of release 3, as that comes in again.
#[test]
fn the_release_that_comes_in_again_begins_no_trial() {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    whole.test("used", "echo 0");
    for a in ["2", "3"] {
        whole.whole_of(a, &[]);
        whole.host.pass();
    }
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    whole.busy();
    change(&whole.host.dir.join("store/state.json"), |state| {
        state["ran"].as_object_mut().unwrap().remove("whole/camp");
    });
    whole.asks_for(2);
    whole.word_ends("gone");
    whole.host.pass();
    assert!(whole.noted()["ran"]["whole/camp"].is_null());
    whole.quiet();
    whole.publish(&["stop", "camp", "3", "it loses rows"]);
    assert_eq!(whole.settles(), ["2", "mine", "absent"]);
}

/// The word of a file was done long ago. It is written again over the word of another file and freed, and then the `KIT-STORE-FREE` goes. Rejects a
/// store that takes the word for the one that was done then.
#[test]
fn a_word_that_was_done_before_asks_anew_too() {
    let whole = three();
    whole.say(HARM, "back: camp 2\n", 60);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    whole.word_ends("freed");
    whole.whole_of("4", &URGENT);
    assert_eq!(whole.settles(), ["4", "1", "3"]);
    whole.busy();
    whole.say("KIT-STORE-HARM-b.md", "back: camp 3\n", 20);
    whole.host.pass();
    assert_eq!(whole.recall()["to"]["generation"], 3);
    whole.say(HARM, "back: camp 2\n", 10);
    whole.host.pass();
    assert_eq!(whole.recall()["to"]["generation"], 2);
    let free = whole.say("KIT-STORE-FREE", "", 5);
    let said = whole.host.pass();
    assert!(said.contains(OFF), "{said}");
    fs::remove_file(free).unwrap();
    whole.host.pass();
    whole.quiet();
    assert_eq!(whole.settles(), ["2", "1", "absent"]);
}

/// `ready` refuses release 2 for good, so release 4 comes in by a line `rest:` and waits for its lay as the word goes. The campaign takes its change in
/// `b` back on release 4. Rejects a store that forgets what the trial of release 4 began with.
#[test]
fn a_later_release_that_waits_keeps_the_begin_of_its_trial() {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    whole.test("used", "echo 0");
    whole.whole_of("2", &[]);
    whole.host.pass();
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    whole.host.pass();
    whole.whole_of("3", &[]);
    whole.host.pass();
    whole.busy();
    let never = "[ \"$(cat \"$TREE/a\")\" != 2 ] || { echo never release 2 loses rows; exit 1; }";
    let busy = whole.host.path("busy");
    whole.test(
        "ready",
        &format!("{never}\n[ ! -e {busy} ] || {{ echo a build is at work; exit 1; }}"),
    );
    whole.asks_for(2);
    whole.whole_of("4", &[]);
    whole.say("KIT-STORE-REST", "rest: camp 4\n", 5);
    whole.host.pass();
    whole.host.pass();
    let began = whole.noted()["ran"].clone();
    assert_eq!(began["whole/camp"][0], 4);
    whole.word_ends("gone");
    let said = whole.host.pass();
    assert!(said.contains(OFF), "{said}");
    assert_eq!(whole.noted()["ran"], began);
    whole.quiet();
    assert_eq!(whole.settles(), ["4", "mine", "3"]);
    fs::write(whole.at("b"), "1").unwrap();
    whole.revise();
    whole.host.pass();
    whole.publish(&["stop", "camp", "4", "it loses rows"]);
    assert_eq!(whole.settles(), ["3", "1", "3"]);
}

/// Release 6 has the very tree of release 5 and goes to another host first, so the head names release 5 no more. Rejects a store that takes release 4
/// in the place of the one that runs.
#[test]
fn no_earlier_release_comes_in_behind_the_call_off() {
    let whole = three();
    whole.whole_of("4", &URGENT);
    last_stands(&whole, 4);
    whole.whole_of("5", &URGENT);
    assert_eq!(whole.settles(), ["5", "1", "3"]);
    whole.busy();
    whole.say(HARM, "back: camp 2\n", 60);
    whole.host.pass();
    assert_eq!(whole.read("a"), "5");
    let mut head = body(&whole.host.dir.join("channel/head.json"));
    head["kits"]["camp"]["staged"]["hosts"] = json!(["another"]);
    head["kits"]["camp"]["staged"]["release"]["generation"] = 6.into();
    sign_head(&whole.host, &head);
    whole.word_ends("gone");
    whole.host.pass();
    whole.quiet();
    assert_eq!(whole.settles(), ["5", "1", "3"]);
}

/// Guards what main does. The campaign leaves with a way back that waits and joins again ahead of the next pass, or with one that it called off and joins
/// behind a pass.
#[test]
fn a_leave_still_takes_all_of_a_way_back_along() {
    for ended in [false, true] {
        let whole = waiting();
        whole.word_ends("gone");
        if ended {
            whole.host.pass();
        }
        whole.host.top(&["leave", "whole", "camp"], 0);
        if ended {
            let said = whole.host.pass();
            assert!(!said.contains(OFF), "{said}");
        }
        whole.host.top(&["join", &whole.host.path("whole.json")], 0);
        let said = whole.host.pass();
        assert!(!said.contains(OFF), "{ended}: {said}");
        let state = whole.noted();
        let left = ["by", "off", "recalls"].map(|name| state[name]["whole/camp"].is_null());
        assert_eq!(left, [true; 3], "{ended}: {state}");
    }
}
