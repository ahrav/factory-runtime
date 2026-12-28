//! The check by two roles: a call that takes it goes through behind two results alone, and `stop`, which takes none, also ends a release that
//! stands.

use super::*;

impl Fleet {
    /// The program itself in the session SESSION, with no helper that gives results.
    fn as_session(&self, session: &str, words: &[&str]) -> Output {
        let mut command = Command::new(PROGRAM);
        command
            .env("HOME", &self.host.dir)
            .env("TMPDIR", &self.host.dir)
            .env("PI_SESSION_ID", session)
            .stdin(Stdio::null());
        command.args(words).output().unwrap()
    }

    /// The words of `ship --urgent WHY` for TREE.
    fn rush<'a>(&self, files: &'a [String; 2], tree: &'a str, why: &'a str) -> Vec<&'a str> {
        let [channel, key] = files;
        let words = ["ship", channel, key, "tool", "v1", tree, "says", "--urgent"];
        [&words[..], &[why]].concat()
    }

    fn files(&self) -> [String; 2] {
        ["channel.json", "key"].map(|name| self.host.path(name))
    }

    /// What SESSION found on ACT as ROLE.
    fn finds(&self, session: &str, act: &str, role: &str, word: &str, output: &str) -> Output {
        let file = self.host.path("found");
        fs::write(&file, output).unwrap();
        let key = self.host.path("key");
        self.as_session(session, &["looked", &key, act, role, word, &file])
    }

    fn both_find(&self, act: &str) {
        for (session, role) in [("one", "proof"), ("two", "break")] {
            let out = self.finds(session, act, role, "passed", &format!("{role} of {act}"));
            assert!(out.status.success(), "{out:?}");
        }
    }

    /// A tree whose tool is TEXT as it reads.
    fn tree(&self, name: &str, text: &str) -> String {
        let tree = self.host.dir.join(name);
        script(&tree.join("bin/tool"), text);
        self.host.mark(&tree);
        open_all(&tree);
        tree.to_str().unwrap().to_owned()
    }

    /// Lets the release that is on trial at `*` stand.
    fn stands(&self) {
        self.round();
        (1..=5).for_each(|n| drop(self.work(n, 5)));
        self.round();
        assert!(self.advance().contains("stands"));
        self.round();
    }
}

fn status(out: &Output) -> Option<i32> {
    out.status.code()
}

/// The check that OUT asks for.
fn act(out: &Output) -> String {
    let said = text(&out.stderr);
    let act = said.split("takes the two-role check ").nth(1);
    let act = act.unwrap_or_else(|| panic!("{said}"));
    act.chars().take(64).collect()
}

fn lacks(out: &Output, why: &str) {
    let said = text(&out.stderr);
    assert!(
        status(out) == Some(1) && said.contains(why),
        "{why}: {said}"
    );
}

/// Rejects a call that goes through on the word of its own session, of one session for both roles, or of one output, and a check that leaves
/// no record of who looked at what.
#[test]
fn an_urgent_release_waits_for_two_other_sessions_and_the_file_beside_the_key_holds_both() {
    let fleet = Fleet::new();
    let files = fleet.files();
    let tree = fleet.tree("rush", "echo release 2 \"$@\"");
    let words = fleet.rush(&files, &tree, "the old one loses rows");
    let channel = lost::files_in(&fleet.host.dir.join("channel"));
    let asked = fleet.as_session("the author", &words);
    let act = act(&asked);
    lacks(
        &asked,
        &format!("kit-store looked {} {act} proof passed", files[1]),
    );
    let find = |session: &str, role: &str, output: &str| {
        fleet.finds(session, &act, role, "passed", output)
    };
    lacks(
        &find("the author", "proof", "all well"),
        "this session asked for the check",
    );
    lacks(&find("", "proof", "all well"), "PI_SESSION_ID is unset");
    lacks(&find("one", "proof", " \n"), "it is empty");
    lacks(
        &find("one", "both", "all well"),
        "a role is `proof` or `break`",
    );
    lacks(
        &find("one", "proof", &"x".repeat(65_537)),
        "a result takes 65536",
    );
    let strange = "0".repeat(64);
    let out = fleet.finds("one", &strange, "proof", "passed", "all well");
    lacks(&out, "no call asked for a check");
    assert!(find("one", "proof", "the cases pass").status.success());
    lacks(
        &find("one", "break", "nothing broke"),
        "this session gave the result of `proof`",
    );
    lacks(
        &find("two", "break", "the cases pass"),
        "the other role handed in this very output",
    );
    lacks(
        &fleet.as_session("the author", &words),
        "it waits for `break`",
    );
    assert!(lost::files_in(&fleet.host.dir.join("channel")) == channel);
    assert!(find("two", "break", "nothing broke").status.success());
    let out = fleet.as_session("the keeper", &words);
    assert!(out.status.success(), "{out:?}");
    fleet.round();
    assert_eq!(fleet.runs(), [2; 5]);

    assert_eq!(fleet.host.urgent()[0]["check"], act);
    let file = fleet.host.dir.join("key.checks.jsonl");
    assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    let lines = fs::read_to_string(&file).unwrap();
    let lines: Vec<Value> = lines
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let sessions: Vec<_> = lines
        .iter()
        .map(|line| line["session"].as_str().unwrap())
        .collect();
    assert_eq!(sessions, ["the author", "one", "two", "the keeper"]);
    assert_eq!(lines[1]["word"]["looked"]["shown"], "the cases pass");
    let text_of = lines[0]["word"]["asked"]["text"].as_str().unwrap();
    let digest = fleet.host.ok(&["digest", &tree]);
    for part in [
        "ship --urgent tool",
        &digest,
        "for: the old one loses rows",
        &fleet.host.path("channel"),
    ] {
        assert!(text_of.contains(part), "{part}: {text_of}");
    }
    let said = fleet.host.ok(&["looked", &files[1]]);
    assert!(
        said.contains(&format!("{act} break by two: passed, output ")),
        "{said}"
    );
}

/// Rejects a check that a later pass overrules, one whose pass has no end, and one that covers another tree, another reason, or the same tree
/// behind a stop of it.
#[test]
fn a_check_covers_one_act_for_a_day_and_a_failed_one_is_the_last_word_on_it() {
    let fleet = Fleet::new();
    let files = fleet.files();
    let call =
        |tree: &str, why: &str| fleet.as_session("the author", &fleet.rush(&files, tree, why));
    let tree = fleet.tree("rush", "echo release 2 \"$@\"");
    let first = act(&call(&tree, "a rush"));
    assert!(fleet
        .finds("three", &first, "break", "failed", "it loses a row")
        .status
        .success());
    fleet.both_find(&first);
    lacks(&call(&tree, "a rush"), "`break` did not pass it at");

    // The corrected call names its correction.
    let second = act(&call(&tree, "a rush, with the row"));
    assert_ne!(first, second);
    fleet.both_find(&second);
    script(&Path::new(&tree).join("bin/tool"), "echo release 9 \"$@\"");
    assert_ne!(act(&call(&tree, "a rush, with the row")), second);
    script(&Path::new(&tree).join("bin/tool"), "echo release 2 \"$@\"");

    let file = fleet.host.dir.join("key.checks.jsonl");
    let kept = fs::read_to_string(&file).unwrap();
    let old = kept.lines().map(|line| {
        let mut entry: Value = serde_json::from_str(line).unwrap();
        entry["at"] = ago(24 * 60 + 1).into();
        entry.to_string() + "\n"
    });
    fs::write(&file, old.collect::<String>()).unwrap();
    lacks(
        &call(&tree, "a rush, with the row"),
        "it waits for `proof` and `break`",
    );
    // A line that a kill cut short is none, and the next one stands on a line of its own.
    fs::write(&file, kept.clone() + "{\"at\":").unwrap();
    let out = call(&tree, "a rush, with the row");
    assert!(out.status.success(), "{out:?}");
    assert!(fs::read_to_string(&file)
        .unwrap()
        .starts_with(&(kept + "{\"at\":\n")));

    fleet.publish("stop", &["tool", "2", "it loses rows"]);
    assert_ne!(act(&call(&tree, "a rush, with the row")), second);
}

/// Rejects a rotation that goes on without a host on nobody's word, and one that leaves no record of which host and why.
#[test]
fn a_rotation_without_a_host_waits_for_the_check_and_names_the_host_and_the_reason() {
    let fleet = Fleet::new();
    let report = fleet.host.dir.join("channel/hosts/h3.json");
    change(&report, |report| report["at"] = ago(45).into());
    let [channel, key] = fleet.files();
    let next = fleet.host.path("next");
    fleet.host.ok(&["key", &next]);
    let before = lost::files_in(&fleet.host.dir.join("channel"));
    let words = ["rotate", &channel, &key, &next, "--gone", "h3"];
    lacks(
        &fleet.as_session("the author", &words),
        "it needs the reason in --why",
    );
    let words = [&words[..], &["--why", "its disk is dead"]].concat();
    let out = fleet.as_session("the author", &words);
    assert!(lost::files_in(&fleet.host.dir.join("channel")) == before);
    fleet.both_find(&act(&out));
    let out = fleet.as_session("the keeper", &words);
    assert!(out.status.success(), "{out:?}");
    let said = fleet.host.ok(&["looked", &key]);
    assert!(
        said.contains("without h3") && said.contains("for: its disk is dead"),
        "{said}"
    );
}

/// Somebody signed a head into the wrong channel. Rejects a call that lays the publisher's own head again on nobody's word.
#[test]
fn a_strange_head_gives_way_to_a_sign_behind_the_check() {
    let fleet = Fleet::new();
    let strange = fleet.host.path("strange");
    let other = fleet.host.ok(&["key", &strange]);
    let head = fleet.host.dir.join("channel/head.json");
    let own = body(&head);
    let mut wrong = own.clone();
    wrong["serial"] = 99.into();
    let mut signed: Value = serde_json::from_str(&sealed(
        &fleet.host,
        &wrong.to_string(),
        &[("signature", "strange")],
    ))
    .unwrap();
    signed["key"] = other.as_str().into();
    fs::write(&head, signed.to_string()).unwrap();
    let [channel, key] = fleet.files();
    let words = ["sign", &channel, &key, "--over-head-of", &other];
    lacks(
        &fleet.as_session("the author", &words),
        "it needs the reason in --why",
    );
    let words = [
        &words[..3],
        &["tool"],
        &words[3..],
        &["--why", "a test head"],
    ]
    .concat();
    let out = fleet.as_session("the author", &words);
    assert_eq!(body(&head)["serial"], 99);
    fleet.both_find(&act(&out));
    let out = fleet.as_session("the author", &words);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(body(&head)["kits"], own["kits"]);
    fleet.advance();
    let said = fleet.host.ok(&["looked", &key]);
    assert!(said.contains("where the head names none: tool"), "{said}");
}

/// Each real job of release 3 fails, and its check passes. Rejects a `stop` that reaches a trial alone, one that leads to anything but what
/// stood ahead, and one that asks for a check.
#[test]
fn a_stop_of_a_release_that_stands_leads_each_host_to_the_one_that_stood_ahead() {
    let fleet = Fleet::new();
    fleet.ship(2, "*");
    fleet.stands();
    let bad = "#!/bin/sh\n[ \"$1\" = probe ] && { echo release 3; exit 0; }\nexit 9\n";
    fleet.ship_text(
        bad,
        &["--urgent", "a made reason", "--uses", "1", "--rest", "1"],
    );
    fleet.round();
    let head = fleet.host.dir.join("channel/head.json");
    // It passed its stages on uses that said nothing of the fault.
    let mut row = body(&head);
    row["kits"]["tool"]["staged"]["since"] = ago(5).into();
    row["serial"] = (row["serial"].as_u64().unwrap() + 1).into();
    sign_head(&fleet.host, &row);
    (1..=5).for_each(|n| {
        let tool = fleet.host.dir.join(format!("work-{n}/tool"));
        assert!(Command::new(tool).arg("probe").status().unwrap().success());
    });
    fleet.round();
    assert!(fleet.advance().contains("stands"), "{}", fleet.says());
    fleet.round();
    assert_eq!((fleet.runs(), fleet.latest()), ([3; 5], 3));
    let [channel, key] = fleet.files();
    let out = fleet.as_session("", &["stop", &channel, &key, "tool", "it loses rows"]);
    lacks(&out, "One that stands is stopped by its number");
    let out = fleet.as_session("", &["stop", &channel, &key, "tool", "3", "it loses rows"]);
    assert!(out.status.success(), "{out:?}");
    assert!(
        text(&out.stdout).contains("goes back to release 2"),
        "{out:?}"
    );
    // The timer of the publisher changes nothing of it, and a freeze lets the way back pass.
    fleet.advance();
    fleet.publish("freeze", &["a bad week"]);
    fleet.round();
    fleet.round();
    assert_eq!(fleet.runs(), [2; 5], "{}", fleet.pass(1));
    assert_eq!(fleet.work(1, 1), "release 2 x");
    assert_eq!(
        body(&fleet.host.dir.join("channel/tool/latest.json"))["release"]["generation"],
        2
    );
    fleet.publish("lift", &[]);
    // A host that comes behind the stop takes the same one.
    fleet.add(6, "channel.json");
    fleet.pass(6);
    assert_eq!(fleet.work(6, 1), "release 2 x");
    // One more step back, and the next release goes its way.
    let out = fleet.publish("stop", &["tool", "2", "this one too"]);
    assert!(out.contains("goes back to release 1"), "{out}");
    fleet.round();
    assert_eq!(fleet.runs(), [1; 5]);
    fleet.ship(9, "*");
    fleet.round();
    assert_eq!(fleet.work(1, 1), "release 9 x");
}

/// Rejects a `stop` that puts an earlier release at each host where nothing says that it stood, or whose tree is gone.
#[test]
fn a_stop_without_a_sound_way_back_changes_nothing_and_names_the_way_on() {
    let fleet = Fleet::new();
    let out = fleet.call("stop", &["tool", "1", "a doubt"]);
    lacks(&out, "no word on what stood ahead of it");
    fleet.ship(2, "*");
    fleet.stands();
    let head = fs::read(fleet.host.dir.join("channel/head.json")).unwrap();
    let unchanged = || assert!(fs::read(fleet.host.dir.join("channel/head.json")).unwrap() == head);
    let word = fleet.host.dir.join("channel/tool/stood/2.json");
    let kept = fs::read(&word).unwrap();
    // The word on another release, laid under this name.
    let mut other = body(&word);
    other["release"] = 3.into();
    sign_at(&fleet.host, "channel/tool/stood/2.json", &other);
    lacks(
        &fleet.call("stop", &["tool", "2", "a doubt"]),
        "no word on what stood ahead of it",
    );
    fs::write(&word, &kept).unwrap();
    let first = body(&fleet.host.dir.join("channel/tool/releases/1.json"));
    let archive = first["archive"].as_str().unwrap();
    let archive = fleet
        .host
        .dir
        .join(format!("channel/tool/archives/{archive}.tar.zst"));
    let bytes = fs::read(&archive).unwrap();
    fs::remove_file(&archive).unwrap();
    lacks(
        &fleet.call("stop", &["tool", "2", "a doubt"]),
        "the channel has its tree no more",
    );
    unchanged();
    fs::write(&archive, bytes).unwrap();
    // The word stands behind a change of the key.
    fleet.rotate("key", "next", &[]);
    let out = fleet.by("next", "stop", &["tool", "2", "a doubt"]);
    assert!(out.contains("goes back to release 1"), "{out}");
    fleet.round();
    assert_eq!(fleet.runs(), [1; 5]);
}

/// Rejects a way back that takes the campaign's own change away, and one that lays what a host never had under a freeze.
#[test]
fn the_way_back_from_a_release_that_stood_keeps_the_campaigns_change_and_a_freeze_holds_it_at_a_new_host(
) {
    let fleet = pages(&[&["one"]]);
    let ship = |n: u32| {
        let tree = fleet.host.dir.join(format!("page-tree-{n}"));
        directory(&tree).unwrap();
        fs::write(tree.join("PAGE.md"), format!("page {n}")).unwrap();
        fs::write(tree.join("OTHER.md"), "as it came").unwrap();
        fleet.host.mark(&tree);
        open_all(&tree);
        let words = ["page", "v1", tree.to_str().unwrap(), "reads"];
        fleet.publish(
            "ship",
            &[&words[..], &["--urgent", "made", "--rest", "1"]].concat(),
        );
    };
    let stands = || {
        fleet.pass(1);
        fleet.age(1, 5);
        fleet.pass(1);
        let said = fleet.advance();
        assert!(said.contains("stands"), "{said}");
    };
    ship(1);
    stands();
    ship(2);
    stands();
    // The second host comes now, so it never had release 1.
    let join = fs::read_to_string(fleet.host.dir.join("one.json")).unwrap();
    let second = fleet.host.path("two.json");
    fs::write(&second, join.replace("one", "two")).unwrap();
    directory(fleet.host.dir.join("text/two")).unwrap();
    let words = ["setup", &fleet.host.path("channel.json"), &second];
    assert!(fleet.on(2, &words).status.success());
    fleet.pass(2);
    let read = |campaign: &str, name: &str| {
        let file = format!("text/{campaign}/page/{name}");
        fs::read_to_string(fleet.host.dir.join(file)).unwrap()
    };
    assert_eq!(
        (read("one", "PAGE.md"), read("two", "PAGE.md")),
        ("page 2".into(), "page 2".into())
    );
    fs::write(fleet.host.dir.join("text/one/page/OTHER.md"), "mine").unwrap();
    fleet.publish("stop", &["page", "2", "a wrong page"]);
    fleet.publish("freeze", &["a bad week"]);
    for _ in 0..2 {
        fleet.pass(1);
        fleet.pass(2);
    }
    assert_eq!(
        (read("one", "PAGE.md"), read("one", "OTHER.md")),
        ("page 1".into(), "mine".into())
    );
    assert_eq!(read("two", "PAGE.md"), "page 2");
    fleet.publish("lift", &[]);
    fleet.pass(2);
    assert_eq!(read("two", "PAGE.md"), "page 1");
}

/// Rejects a way back that leaves the store's own program at a build which stood and does harm.
#[test]
fn a_stop_of_a_build_of_the_store_that_stands_brings_the_build_ahead_of_it() {
    let host = Host::new();
    let publish = |words: &[&str]| {
        let (channel, key) = (host.path("channel.json"), host.path("key"));
        host.ok(&[&[words[0], &channel, &key][..], &words[1..]].concat())
    };
    let pass = || {
        let mut command = host.command().arg0_program(&host.dir.join("store/program"));
        let out = command
            .args(["pass", &host.path("store")])
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
    };
    ship_self(&host, |p| File::append(p, b"one"));
    pass();
    publish(&["sign", "kit-store"]);
    pass();
    let first = program(&host);
    ship_self(&host, |p| File::append(p, b"two"));
    pass();
    pass();
    assert_ne!(program(&host), first);
    // The publisher signs both behind the last stage, which takes two hours of passes for this kit.
    let mut head = body(&host.dir.join("channel/head.json"));
    let row = &mut head["kits"]["kit-store"];
    let ahead = row["stands"].take();
    row["stands"] = row["staged"]["release"].take();
    row.as_object_mut().unwrap().remove("staged");
    head["serial"] = (head["serial"].as_u64().unwrap() + 1).into();
    let word =
        json!({"source": host.path("channel"), "kit": "kit-store", "release": 2, "ahead": ahead});
    directory(host.dir.join("channel/kit-store/stood")).unwrap();
    sign_at(&host, "channel/kit-store/stood/2.json", &word);
    sign_head(&host, &head);
    pass();
    let said = publish(&["stop", "kit-store", "2", "it stops each second pass"]);
    assert!(said.contains("goes back to release 1"), "{said}");
    pass();
    assert_eq!(program(&host), first);
    pass();
    assert_eq!(program(&host), first);
}

/// The tree of release 2 stands, and goes out once more as release 3 with a revision named in it. Rejects a stop of the one that ends the
/// other, and a way back that leads to the very tree which was stopped.
#[test]
fn a_stop_finds_the_release_of_its_number_where_the_same_tree_has_two() {
    let fleet = Fleet::new();
    let tree = fleet.tree("twice", "echo release 2 \"$@\"");
    let revision = "0".repeat(64);
    let words = ["tool", "v1", &tree, "says", "a cure"];
    fleet.publish("ship", &[&words[..], &["--urgent", "made"]].concat());
    fleet.stands();
    let again = [&words[..], &[&revision, "--urgent", "made"]].concat();
    fleet.publish("ship", &again);
    let head = fleet.host.dir.join("channel/head.json");
    let row = || body(&head)["kits"]["tool"].take();
    assert_eq!(row()["staged"]["release"]["generation"], 3);
    let stood = row()["stands"].clone();
    let said = fleet.publish("stop", &["tool", "2", "it loses rows"]);
    assert!(
        said.contains("release 2 is stopped") && said.contains("Still on trial"),
        "{said}"
    );
    assert_eq!(row()["staged"]["release"]["generation"], 3);
    assert_ne!(row()["stands"], stood);

    // The other order: release 3 stands behind release 2 with the same tree.
    let fleet = Fleet::new();
    let tree = fleet.tree("twice", "echo release 2 \"$@\"");
    let words = ["tool", "v1", &tree, "says", "a cure"];
    fleet.publish("ship", &[&words[..], &["--urgent", "made"]].concat());
    fleet.stands();
    fleet.publish(
        "ship",
        &[&words[..], &[&revision, "--urgent", "made"]].concat(),
    );
    fleet.stands();
    let said = fleet.publish("stop", &["tool", "3", "it loses rows"]);
    assert!(said.contains("goes back to release 1"), "{said}");
    fleet.round();
    assert_eq!(fleet.work(1, 1), "release 1 x");
}
