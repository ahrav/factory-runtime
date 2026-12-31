use super::words::spoken;
use super::*;

const SUMS: &str =
    "find . -type f ! -name SUMS ! -path './.kit/*' | LC_ALL=C sort | xargs cksum > SUMS";

fn ship(whole: &Whole, n: u64) {
    let (b, list) = (n.to_string(), format!("of release {n}\n"));
    let tree = whole.made(&[
        ("LEAD.md", "read this\n"),
        ("ops/tick", TICK),
        ("a", "1"),
        ("b", &b),
        ("SUMS", &list),
    ]);
    whole.ship_tree(&tree, &[]);
}

/// Edits to `files` select the conflicts with release 2; `a` carries a campaign-only change.
fn changed(files: &[&str]) -> Whole {
    let whole = Whole::new();
    script(&whole.host.dir.join("renew.sh"), SUMS);
    whole.renew(&[("renewed", json!(["SUMS"])), ("renew", "renew.sh".into())]);
    ship(&whole, 1);
    whole.publish(&["sign", "camp"]);
    whole.host.pass();
    for name in files.iter().chain(&["a"]) {
        fs::write(whole.at(name), "mine\n").unwrap();
    }
    ship(&whole, 2);
    whole
}

/// Releases 2 and 3 took a repair of the campaign in, and it ran release 1 and release 2 with one more edit of `sub/c`. Each of these trees has an open
/// file where OPEN says so, and no `leave` deletes it then.
fn repaired_twice(open: bool) -> (Whole, Vec<fs::File>) {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    whole.test("used", "echo 9");
    whole.host.config(0, 0);
    let releases = whole.host.dir.join("store/store/whole.camp/releases");
    let mut readers = Vec::new();
    for n in ["2", "3"] {
        fs::write(whole.at("b"), "mine").unwrap();
        fs::write(whole.at("sub/c"), n).unwrap();
        let own = whole.revise();
        let file = releases.join(&own).join("b");
        readers.extend(open.then(|| fs::File::open(file).unwrap()));
        let tree = whole.made(&[
            ("LEAD.md", "read this\n"),
            ("ops/tick", TICK),
            ("a", n),
            ("b", "mine"),
            ("sub/c", n),
        ]);
        whole.ship_tree(&tree, &[&own, "--urgent", "a made reason"]);
        whole.host.pass();
        whole.publish(&["advance"]);
        assert_eq!(texts(&whole), [n, "mine", n]);
    }
    (whole, readers)
}

fn texts(whole: &Whole) -> [String; 3] {
    ["a", "b", "sub/c"].map(|name| whole.read(name))
}

fn state_of(whole: &Whole) -> PathBuf {
    whole.host.dir.join("store/state.json")
}

fn joins_again(whole: &Whole) {
    let join = whole.host.path("whole.json");
    whole.host.top(&["join", &join], 0);
}

const LEFT: [&str; 5] = ["before", "before_of", "tried", "ran", "left"];

#[test]
fn a_stop_behind_a_leave_and_a_join_goes_back_to_the_release_as_shipped() {
    for open in [false, true] {
        let (whole, _readers) = repaired_twice(open);
        let state = state_of(&whole);
        change(&state, |state| {
            state["before_of"]["other/camp"] = 7.into();
            state["tried"]["whole/camp"] = json!({"1": [state["before"]["whole/camp"], "of"]});
            state["left"]["whole/camp"] = json!([4, 4000]);
        });
        let has = |name: &str| !json_at(&state)[name]["whole/camp"].is_null();
        assert!(LEFT.into_iter().all(has), "{open}");
        whole.host.top(&["leave", "whole", "camp"], 0);
        let kept = json_at(&state);
        assert!(!LEFT.into_iter().any(has), "{open}: {kept}");
        assert_eq!(kept["before_of"]["other/camp"], 7, "{open}");
        joins_again(&whole);
        whole.publish(&["stop", "camp", "3", "it loses rows"]);
        let said = whole.host.pass();
        assert_eq!(texts(&whole), ["2", "mine", "2"], "{open}: {said}");
        assert!(!said.contains("fault since"), "{open}: {said}");
    }
}

#[test]
fn a_stop_behind_a_leave_and_a_join_leads_to_no_trial_of_the_earlier_join() {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    whole.whole_of("2", &["--urgent", "a made reason"]);
    whole.host.pass();
    fs::write(whole.at("sub/c"), "mine").unwrap();
    let own = whole.revise();
    let releases = whole.host.dir.join("store/store/whole.camp/releases");
    let _reader = fs::File::open(releases.join(&own).join("b")).unwrap();
    let files = [
        ("LEAD.md", "read this\n"),
        ("ops/tick", TICK),
        ("a", "3"),
        ("b", "1"),
        ("sub/c", "3"),
    ];
    whole.ship_on(&files, &[&own, "--urgent", "a made reason"]);
    whole.host.pass();
    assert_eq!(texts(&whole), ["3", "1", "3"]);
    whole.host.top(&["leave", "whole", "camp"], 0);
    joins_again(&whole);
    whole.publish(&["stop", "camp", "3", "it loses rows"]);
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["1", "1", "1"], "{said}");
}

#[test]
fn a_join_that_is_renewed_goes_back_to_the_tree_that_ran_here() {
    let (whole, _) = repaired_twice(false);
    joins_again(&whole);
    whole.publish(&["stop", "camp", "3", "it loses rows"]);
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["2", "mine", "3"], "{said}");
}

#[test]
fn a_lost_record_of_a_join_keeps_the_way_back_that_the_campaign_asked_for() {
    for words in [
        &["join", "whole.json"][..],
        &["enroll", "whole.json"],
        &["setup", "channel.json", "whole.json"],
    ] {
        let (whole, _) = repaired_twice(false);
        let back = ["go-back", "whole", "camp", "1", "it loses rows"];
        whole.host.top(&back, 0);
        whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{words:?}");
        let record = whole.host.dir.join("store/joins/whole.camp.json");
        fs::rename(record, whole.host.dir.join("away.json")).unwrap();
        let files: Vec<_> = words[1..]
            .iter()
            .map(|file| whole.host.path(file))
            .collect();
        let files = files.iter().map(String::as_str);
        let call: Vec<_> = [words[0]].into_iter().chain(files).collect();
        whole.host.top(&call, 0);
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{words:?}: {said}");
        let last = &json_at(&state_of(&whole))["recalls"]["whole/camp"];
        assert!(last.is_object(), "{words:?}: {said}");
    }
}

#[test]
fn a_leave_whose_last_write_fails_ends_well_unless_the_campaign_asked_for_a_way_back() {
    for asked in [false, true] {
        let (whole, _) = repaired_twice(false);
        if asked {
            whole
                .host
                .top(&["go-back", "whole", "camp", "1", "it loses rows"], 0);
        }
        let top = whole.host.path("store");
        let mut ended = false;
        for turn in 1.. {
            let faults = [format!("MAKE={top}"), cut::nth(28, turn)];
            let out = cut::faulty(&faults, &whole.host, &["leave", "whole", "camp"]);
            let said = text(&out.stderr);
            assert!(cut::met(&out), "{asked}, {turn}: {out:?}");
            if said.contains("state.json") || out.status.success() {
                assert_eq!(out.status.code(), Some(i32::from(asked)), "{turn}: {out:?}");
                ended = true;
                break;
            }
        }
        assert!(ended);
        whole.host.pass();
        let state = json_at(&state_of(&whole));
        for name in LEFT {
            assert!(
                state[name]["whole/camp"].is_null(),
                "{asked}, {name}: {state}"
            );
        }
    }
}

#[test]
fn a_leave_writes_the_state_only_where_it_names_the_join() {
    let whole = spoken();
    let state = state_of(&whole);
    change(&state, |state| {
        for name in LEFT.iter().chain(&["recalls", "asked"]) {
            let all = state.get_mut(*name).and_then(Value::as_object_mut);
            all.map(|all| all.remove("whole/camp"));
        }
    });
    assert!(!whole.host.top(&["status"], 0).contains("last state"));
    let number = || std::os::unix::fs::MetadataExt::ino(&state.metadata().unwrap());
    let before = number();
    whole.host.top(&["leave", "whole", "camp"], 0);
    assert_eq!(number(), before);
}

#[test]
fn a_freeze_holds_a_stop_behind_a_leave_and_a_join() {
    let (whole, _) = repaired_twice(false);
    whole.host.top(&["leave", "whole", "camp"], 0);
    joins_again(&whole);
    whole.publish(&["freeze", "a doubt"]);
    whole.publish(&["stop", "camp", "3", "it loses rows"]);
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["3", "mine", "3"], "{said}");
    assert!(!said.contains("fault since"), "{said}");
    whole.publish(&["lift"]);
    let said = whole.host.pass();
    assert_eq!(texts(&whole), ["2", "mine", "2"], "{said}");
}

const CALL: &str = "`kit-store revise whole camp` ends this wait, by the campaign and once its files are at rest: this release then comes with the campaign's own ";

/// `status` recommends `kit-store revise whole camp` for the `SUMS` conflict. The command lets release 2 proceed with the campaign's `a` and `SUMS`.
#[test]
fn a_wait_for_a_file_that_follows_from_the_others_names_the_call_that_ends_it() {
    let whole = changed(&["SUMS"]);
    let said = whole.host.pass();
    assert!(
        said.contains("both changed SUMS, which is written from the other files")
            && said.contains(CALL),
        "{said}"
    );
    whole.host.top(&["revise", "whole", "camp"], 0);
    whole.host.pass();
    let said = whole.host.pass();
    assert!(!said.contains("were not laid"), "{said}");
    let read = ["a", "b", "SUMS"].map(|name| whole.read(name));
    assert_eq!(read, ["mine\n", "2", "mine\n"]);
}

/// `status` lists both `SUMS` and `b` and reserves the `revise` recommendation for conflicts confined to `renewed` files.
#[test]
fn a_wait_for_a_file_of_the_campaigns_hand_names_no_such_call() {
    let whole = changed(&["SUMS", "b"]);
    let said = whole.host.pass();
    assert!(
        said.contains("both changed SUMS, b") && !said.contains(CALL),
        "{said}"
    );
}
