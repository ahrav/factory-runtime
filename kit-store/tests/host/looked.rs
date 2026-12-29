//! The check by two roles, ahead of each act of the publisher that no later call takes back. Each case starts the program itself.

use super::*;
use rustix::fs::OFlags;
use std::os::fd::AsRawFd;

/// The channel's file, the key and what lies in the channel.
fn places(fleet: &Fleet) -> [String; 2] {
    ["channel.json", "key"].map(|name| fleet.host.path(name))
}

impl Fleet {
    /// The program in the session SESSION, with nothing that gives results.
    pub fn as_session(&self, session: &str, words: &[&str]) -> Command {
        let path = format!(
            "{}:{}",
            self.host.path("bin"),
            std::env::var("PATH").unwrap()
        );
        let mut command = Command::new(PROGRAM);
        command
            .env("PATH", path)
            .env("MADE_S3", self.host.dir.join("s3"))
            .env("MADE_HOLD", "none")
            .env("MADE_RACE", "none")
            .env("HOME", &self.host.dir)
            .env("TMPDIR", &self.host.dir)
            .env("PI_SESSION_ID", session)
            .stdin(Stdio::null())
            .args(words);
        command
    }

    pub fn author(&self, words: &[&str]) -> Output {
        self.as_session("the author", words).output().unwrap()
    }

    /// The text of the act WORDS, which changed nothing in the channel in DIR.
    #[track_caller]
    pub fn asks(&self, dir: &str, words: &[&str]) -> String {
        let dir = self.host.dir.join(dir);
        let before = lost::files_in(&dir);
        let out = self.author(words);
        lacks(&out, "This call takes the check by two roles");
        assert!(lost::files_in(&dir) == before, "{words:?} changed {dir:?}");
        text(&out.stdout)
    }

    /// What SESSION found on the act ACT as ROLE, in a file.
    pub fn finds(&self, session: &str, act: &str, role: &str, word: &str, ran: &str) -> Output {
        let [act, ran] = [("act", act), ("ran", ran)].map(|(name, body)| {
            fs::write(self.host.dir.join(name), body).unwrap();
            self.host.path(name)
        });
        let words = ["looked", &act, role, word, &ran];
        self.as_session(session, &words).output().unwrap()
    }

    /// The options that give a call the results of two sessions on ACT.
    pub fn pass_of(&self, act: &str) -> [String; 4] {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let [proof, broke] = [("one", "proof"), ("two", "break")].map(|(session, role)| {
            let out = self.finds(session, act, role, "passed", &format!("{role} {n}"));
            assert!(out.status.success(), "{out:?}");
            let file = self.host.path(&format!("{role}-{n}"));
            fs::write(&file, out.stdout).unwrap();
            file
        });
        ["--looked".into(), proof, "--looked".into(), broke]
    }

    /// The call WORDS once more, with the options PASSED.
    pub fn again(&self, words: &[&str], passed: &[String]) -> Output {
        let passed: Vec<_> = passed.iter().map(String::as_str).collect();
        self.author(&[words, &passed].concat())
    }

    /// The call WORDS behind the check, which goes through.
    #[track_caller]
    pub fn checked(&self, dir: &str, words: &[&str]) -> String {
        let passed = self.pass_of(&self.asks(dir, words));
        let out = self.again(words, &passed);
        assert!(out.status.success(), "{words:?}: {out:?}");
        text(&out.stdout)
    }

    /// A tree whose tool says that it is release NAME.
    pub fn draft_of(&self, name: &str) -> String {
        let tree = self.host.dir.join(format!("draft-{name}"));
        script(&tree.join("bin/tool"), &format!("echo release {name}"));
        self.host.mark(&tree);
        open_all(&tree);
        tree.to_str().unwrap().to_owned()
    }

    /// Lets what is on trial at `*` stand.
    fn stands(&self) {
        self.round();
        (1..=5).for_each(|n| drop(self.work(n, 5)));
        self.round();
        let said = self.advance();
        assert!(said.contains("stands"), "{said}");
        self.round();
    }

    fn kept(&self, kit: &str) -> usize {
        let dir = self.host.dir.join(format!("channel/{kit}/archives"));
        fs::read_dir(dir).unwrap().count()
    }
}

#[track_caller]
pub fn lacks(out: &Output, why: &str) {
    let said = text(&out.stderr);
    assert!(
        out.status.code() == Some(1) && said.contains(why),
        "{why}: {out:?}"
    );
}

#[track_caller]
pub fn passes(out: &Output) {
    assert!(out.status.success(), "{out:?}");
}

/// Rejects a call that goes through on the word of its own session, of one session for both roles, of one output or of a role that found a
/// fault, and a channel that does not say who looked at what.
#[test]
fn an_urgent_release_takes_two_other_sessions_and_the_channel_keeps_what_they_found() {
    let fleet = Fleet::new();
    let [channel, key] = places(&fleet);
    let tree = fleet.draft_of("2");
    let words = [
        "ship",
        &channel,
        &key,
        "tool",
        "v1",
        &tree,
        "says",
        "--urgent",
        "the old one loses rows",
    ];
    let act = fleet.asks("channel", &words);
    let digest = fleet.host.ok(&["digest", &tree]);
    for own in [
        "asked by the session the author\n",
        &format!("the tree {}\n", digest.trim()),
        "for: the old one loses rows\n",
        &format!(
            "in {}: release 1 stands, no release is on trial, no release is stopped",
            fleet.host.path("channel")
        ),
    ] {
        assert!(act.contains(own), "{own}: {act}");
    }
    let out = fleet.as_session("", &words).output().unwrap();
    lacks(&out, "PI_SESSION_ID does not say which session asks");

    let find = |session, role, word, ran: &str| fleet.finds(session, &act, role, word, ran);
    lacks(
        &find("the author", "proof", "passed", "well"),
        "this session asked for the check",
    );
    lacks(
        &find("", "proof", "passed", "well"),
        "PI_SESSION_ID is unset",
    );
    lacks(&find("one", "proof", "passed", " \n"), "it is empty");
    lacks(
        &find("one", "both", "passed", "well"),
        "a role is `proof` or `break`",
    );
    lacks(
        &find("one", "proof", "passed", &"x".repeat(25_000)),
        "is the most",
    );
    lacks(
        &fleet.finds("one", "well", "proof", "passed", "well"),
        "it is no text that a call printed",
    );

    let file = |name: &str, out: Output| {
        passes(&out);
        fs::write(fleet.host.dir.join(name), out.stdout).unwrap();
        fleet.host.path(name)
    };
    let proof = file(
        "proof",
        find("one", "proof", "passed", &"the cases pass\n".repeat(1380)),
    );
    // A wrapper of the program prints lines of its own ahead of the text. The longest output that a result takes still goes into the channel.
    let long = "nothing \"broke\"\n".repeat(980);
    let broke = fleet.finds(
        "two",
        &format!("a wrapper\n{act}"),
        "break",
        "passed",
        &long,
    );
    let broke = file("break", broke);
    let same = file("same", find("one", "break", "passed", &long));
    let copy = file(
        "copy",
        find("two", "break", "passed", &"the cases pass\n".repeat(1380)),
    );
    let twice = file("twice", find("two", "proof", "passed", "all well"));
    let failed = file(
        "failed",
        find("two", "break", "failed", "release 2 loses rows too"),
    );
    let elsewhere = fleet.finds(
        "two",
        &act.replace("loses rows", "loses  rows"),
        "break",
        "passed",
        "well",
    );
    let elsewhere = file("elsewhere", elsewhere);
    let torn = fleet.host.path("torn");
    let whole = fs::read_to_string(&broke).unwrap();
    fs::write(&torn, &whole[..whole.len() / 2]).unwrap();
    let again = |session, results: &[&String]| {
        let mut all = words.to_vec();
        results
            .iter()
            .for_each(|file| all.extend(["--looked", file]));
        fleet.as_session(session, &all).output().unwrap()
    };
    let author = "the author";
    lacks(&again(author, &[&proof]), "takes the results of both");
    lacks(
        &again(author, &[&proof, &proof]),
        "both results are of `proof`",
    );
    lacks(
        &again(author, &[&proof, &twice]),
        "both results are of `proof`",
    );
    lacks(
        &again(author, &[&proof, &same]),
        "one session gave both results",
    );
    lacks(
        &again(author, &[&proof, &copy]),
        "both roles handed in one output",
    );
    lacks(
        &again(author, &[&proof, &elsewhere]),
        "the two results are on two acts",
    );
    lacks(
        &again(author, &[&proof, &torn]),
        "it is no result of `looked`",
    );
    lacks(&again("two", &[&proof, &broke]), "and it gave a result too");
    let out = again(author, &[&proof, &failed]);
    lacks(&out, "`break` did not pass it, in the session two at ");
    lacks(&out, "name this result in the reason of the next call");
    assert!(fleet.host.urgent().is_empty());
    assert_eq!(fleet.latest(), 1);

    passes(&again("the keeper", &[&broke, &proof]));
    fleet.round();
    assert_eq!(fleet.runs(), [2; 5]);
    let check = fleet.host.urgent()[0]["check"].clone();
    let check = check.as_str().unwrap();
    let kept = fleet.host.dir.join("channel").join(check);
    let entry = body(&kept);
    let looks = entry["looks"].as_array().unwrap();
    let of = |name: &str| {
        looks
            .iter()
            .map(|look| look[name].as_str().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(of("session"), ["two", "one"]);
    assert_eq!(of("output"), [long, "the cases pass\n".repeat(1380)]);
    assert!(act.contains(of("act")[0]), "{entry}");
    // `fleet` shows the check beside the release, and an object that somebody copied to another name counts for nothing.
    fs::copy(
        &kept,
        kept.with_file_name("2099-01-01T000000.000Z-0123456789ab.json"),
    )
    .unwrap();
    let said = fleet.host.ok(&["fleet", &channel]);
    assert!(
        said.contains(&format!("behind {check}: the old one loses rows")),
        "{said}"
    );
    assert!(
        said.contains("`break` by two at ") && said.contains("`proof` by one at "),
        "{said}"
    );
    assert!(
        said.contains("0123456789ab.json: it is the copy of another entry"),
        "{said}"
    );
}

/// The results are on the channel as it read then. Rejects an old pass that sends a stopped tree, or an earlier one, to every host.
#[test]
fn a_stop_or_a_later_release_since_the_look_makes_the_results_void() {
    let fleet = Fleet::new();
    let [channel, key] = places(&fleet);
    let ship = |tree: &str| {
        [
            "ship", &channel, &key, "tool", "v1", tree, "says", "--urgent", "a cure",
        ]
        .map(str::to_owned)
    };
    let tree = fleet.draft_of("2");
    let cure = ship(&tree);
    let cure: Vec<_> = cure.iter().map(String::as_str).collect();
    let passed = fleet.pass_of(&fleet.asks("channel", &cure));
    // A trial that began meanwhile, and then its stop.
    fleet.ship(2, "h1 / *");
    lacks(
        &fleet.again(&cure, &passed),
        "the two results are on an earlier state of the channel",
    );
    fleet.publish("stop", &["tool", "2", "a doubt"]);
    let out = fleet.again(&cure, &passed);
    lacks(
        &out,
        "release 1 stands, no release is on trial, release 2 is stopped",
    );
    assert!(fleet.host.urgent().is_empty());
    // The same call behind a new look goes through, and its release is stopped later. The former pass sends it to no host again.
    let passed = fleet.pass_of(&fleet.asks("channel", &cure));
    passes(&fleet.again(&cure, &passed));
    fleet.round();
    assert_eq!(fleet.runs(), [4; 5]);
    // Each stop took the number behind the stopped release for the way back.
    fleet.publish("stop", &["tool", "4", "it loses rows"]);
    fleet.round();
    assert_eq!(fleet.runs(), [1; 5]);
    lacks(
        &fleet.again(&cure, &passed),
        "on an earlier state of the channel",
    );
    fleet.round();
    assert_eq!(fleet.runs(), [1; 5]);
    // A later release stands now, and the head forgets each stop with that.
    let other = fleet.draft_of("6");
    let other = ship(&other);
    let other: Vec<_> = other.iter().map(String::as_str).collect();
    fleet.checked("channel", &other);
    fleet.stands();
    assert_eq!(fleet.runs(), [6; 5]);
    lacks(
        &fleet.again(&cure, &passed),
        "on an earlier state of the channel",
    );
    assert_eq!(fleet.host.urgent().len(), 2);
}

/// Rejects a look at the channel ahead of the upload alone. A second channel's upload has another tree under the same path.
#[test]
fn a_stop_and_a_changed_tree_count_during_the_upload_too() {
    let (fleet, files) = cost::grown(20, 1);
    let key = fleet.host.path("key");
    let live = fleet.host.dir.join("s3/made/channel");
    let tree = fleet.tool("cure");
    let words = [
        "ship", &files, &key, "tool", "v1", &tree, "says", "--urgent", "a cure",
    ];
    let trial = fleet.tool("twenty-one");
    let ship = [
        "ship", &files, &key, "tool", "v1", &trial, "says", "--stages", "h1 / *",
    ];
    passes(&fleet.author(&ship));
    let passed = fleet.pass_of(&fleet.asks("s3/made/channel", &words));
    let act = format!(
        "case \"$*\" in *\"s3 cp\"*archives*) [ -e \"$MADE_S3/went\" ] || {{ echo went > \"$MADE_S3/went\"; \
         {PROGRAM} stop {files} {key} tool 21 'it loses rows' >&2 || exit 1; }} ;; esac"
    );
    cost::hook(&fleet, &act);
    lacks(&fleet.again(&words, &passed), "release 21 is stopped");
    assert!(fleet.host.dir.join("s3/went").exists());
    assert!(fleet.host.urgent().is_empty());
    let row = &body(&live.join("head.json"))["kits"]["tool"];
    assert!(row["staged"].is_null() && row["back"]["of"] == 21, "{row}");

    let (fleet, files) = cost::grown(3, 2);
    let key = fleet.host.path("key");
    let tree = fleet.tool("cure");
    let words = [
        "ship", &files, &key, "tool", "v1", &tree, "says", "--urgent", "a cure",
    ];
    let passed = fleet.pass_of(&fleet.asks("s3/made/other", &words));
    let act = format!(
        "case \"$*\" in *\"s3 cp\"*archives*) echo 'echo another' >> {tree}/bin/tool ;; esac"
    );
    cost::hook(&fleet, &act);
    lacks(&fleet.again(&words, &passed), "its tree changed");
    let given = fleet.host.dir.join("s3/made/other/tool/releases/4.json");
    assert!(!given.exists());
}

/// Rejects results that are read while the call holds the turn of the key, and a text that is printed meanwhile. A pipe would hold up a stop.
#[test]
fn a_stop_waits_for_no_result() {
    let fleet = Fleet::new();
    let [channel, key] = places(&fleet);
    fleet.ship(2, "h1 / *");
    // Nobody reads what this withdrawal prints, and the pipe is full. The end of the reader lets each call go on that waits for one of the two.
    let pipe = fleet.host.path("pipe");
    let made = Command::new("mkfifo").arg(&pipe).status().unwrap();
    assert!(made.success());
    let mut reader = Command::new("sh")
        .args(["-c", "sleep 120; exec <&-; : > \"$0\"", &pipe])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let full = reader.stdin.take().unwrap();
    let inlet = format!("/proc/self/fd/{}", full.as_raw_fd());
    let mut more = fs::File::options();
    let more = more
        .write(true)
        .custom_flags(OFlags::NONBLOCK.bits() as i32);
    let mut more = more.open(inlet).unwrap();
    let full_at = loop {
        match more.write_all(&[b'x'; 4096]) {
            Ok(()) => {}
            Err(why) => break why.kind(),
        }
    };
    assert_eq!(full_at, std::io::ErrorKind::WouldBlock);
    let words = ["withdraw", &channel, &key, "tool", "1", "a secret"];
    let mut asks = fleet.as_session("the author", &words);
    let mut asks = asks
        .stdout(Stdio::from(full))
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let tree = fleet.draft_of("3");
    let words = [
        "ship", &channel, &key, "tool", "v1", &tree, "says", "--urgent", "a cure", "--looked",
        &pipe, "--looked", &pipe,
    ];
    let mut waits = fleet
        .as_session("the author", &words)
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let stop = fleet
        .as_session(
            "anybody",
            &["stop", &channel, &key, "tool", "2", "it loses rows"],
        )
        .output()
        .unwrap();
    // Both wait still as it has ended, so it waited for neither.
    let still = [&mut waits, &mut asks].map(|call| call.try_wait().unwrap());
    for mut call in [waits, asks, reader] {
        call.kill().unwrap();
        call.wait().unwrap();
    }
    passes(&stop);
    assert_eq!(still, [None, None]);
}

/// Host 3 has sent nothing for half an hour. Rejects a change of the key that leaves it behind on one session's word: by --gone, by a
/// `forget` ahead of the change, or with a key that is lost.
#[test]
fn a_change_of_the_key_without_a_host_takes_the_check() {
    for (road, lost) in [("--gone", false), ("forget", false), ("--gone", true)] {
        let fleet = Fleet::new();
        let [channel, key] = places(&fleet);
        lost::make(&fleet, "next");
        let next = fleet.host.path("next");
        let report = fleet.host.dir.join("channel/hosts/h3.json");
        let kept = fs::read(&report).unwrap();
        change(&report, |report| {
            report["at"] = ago(30).into();
            if lost {
                report["head"] = 9.into();
            }
        });
        let mut words = vec!["rotate", &channel];
        match lost {
            true => words.extend([&next, "--lost"]),
            false => words.extend([&key[..], &next]),
        }
        let seen = if lost {
            "h3 has seen 9"
        } else {
            "h3: no report since"
        };
        lacks(&fleet.author(&words), seen);
        if road == "forget" {
            let out = fleet.author(&["forget", &channel, &key, "h3", "its cloud is gone"]);
            passes(&out);
        } else {
            words.extend(["--gone", "h3"]);
        }
        lacks(&fleet.author(&words), "so it needs the reason in --why");
        words.extend(["--why", "h3 does not come back"]);
        let act = fleet.asks("channel", &words);
        let left = match (road, lost) {
            ("forget", _) => "without h3 (`forget`: its cloud is gone)",
            (_, true) => "without h3 (it has seen the head 9)",
            _ => "without h3 (no report since ",
        };
        assert!(
            act.contains(left) && act.contains("these releases stand: tool 1."),
            "{act}"
        );
        let passed = fleet.pass_of(&act);
        if (road, lost) == ("--gone", false) {
            // It is back since the look, and the change would leave it behind.
            let quiet = fs::read(&report).unwrap();
            fs::write(&report, &kept).unwrap();
            lacks(
                &fleet.again(&words, &passed),
                "without h3 (it would follow the change)",
            );
            fs::write(&report, &quiet).unwrap();
            // A release that was stopped since is another state too.
            fleet.ship(2, "h1 / *");
            fleet.publish("stop", &["tool", "2", "it loses rows"]);
            lacks(&fleet.again(&words, &passed), "tool 1 (stopped: 2)");
            fleet.checked("channel", &words);
        } else {
            passes(&fleet.again(&words, &passed));
        }
        // The new key signed both results, so `fleet` reads them.
        let said = text(&fleet.author(&["fleet", &channel]).stdout);
        assert!(
            said.contains("rotate to the key ") && said.contains("; `proof` by one at "),
            "{said}"
        );
    }
}

/// Rejects a check that holds up a change which leaves no host behind, one behind the theft of the key, a `stop`, a `freeze`, and a `lift`
/// behind an ordinary freeze.
#[test]
fn what_leaves_no_host_behind_or_ends_harm_waits_for_no_check() {
    let fleet = Fleet::new();
    let [channel, key] = places(&fleet);
    let [next, third] = ["next", "third"].map(|name| {
        lost::make(&fleet, name);
        fleet.host.path(name)
    });
    let author = |words: &[&str]| passes(&fleet.author(words));
    fleet.ship(2, "h1 / *");
    author(&["stop", &channel, &key, "tool", "2", "it loses rows"]);
    author(&["freeze", &channel, &key, "a bad week"]);
    author(&["lift", &channel, &key]);
    author(&["rotate", &channel, &key, &next]);
    fleet.round();
    let report = fleet.host.dir.join("channel/hosts/h3.json");
    change(&report, |report| report["at"] = ago(30).into());
    author(&["rotate", &channel, &next, &third, "--stolen"]);
    assert!(!fleet.host.dir.join("channel/checks").exists());
}

/// Another key signed the head of the channel. Rejects each road on which one session puts this publisher's head in force in its place, and
/// a check that holds up the `stop` or the `freeze` itself.
#[test]
fn a_head_over_the_one_of_another_key_gives_nothing_new_ahead_of_the_check() {
    let fleet = Fleet::new();
    let [channel, key] = places(&fleet);
    let wrong = lost::make(&fleet, "wrong");
    let head = fleet.host.dir.join("channel/head.json");
    let mut test = body(&head);
    let lay = |test: &Value| {
        let by = lost::signed_as(&fleet, &test.to_string(), "wrong", json!(wrong));
        fs::write(&head, by).unwrap();
    };
    (test["serial"], test["kits"]) = (99.into(), json!({}));
    fleet.ship(2, "h1 / *");
    fleet.pass(1);
    let over = ["--over-head-of", &wrong];
    let lift = ["lift", &channel, &key];

    lay(&test);
    let sign = ["sign", &channel, &key, "--over-head-of", &wrong];
    lacks(&fleet.author(&sign), "it needs the reason in --why");
    let sign = [&sign[..], &["--why", "a test wrote it"]].concat();
    let act = fleet.asks("channel", &sign);
    assert!(
        act.contains(&format!("by the key {wrong}, in "))
            && act.contains("these releases stand: tool 1"),
        "{act}"
    );
    let passed = fleet.pass_of(&act);
    // The strange publisher went on since.
    test["serial"] = 100.into();
    lay(&test);
    lacks(
        &fleet.again(&sign, &passed),
        "on an earlier state of the channel",
    );
    fleet.checked("channel", &sign);
    assert!(body(&head)["frozen"].is_null());

    for word in ["freeze", "stop"] {
        test["serial"] = 200.into();
        lay(&test);
        let words = match word {
            "freeze" => vec!["freeze", &channel, &key, "a doubt", "tool"],
            _ => vec!["stop", &channel, &key, "tool", "2", "it loses rows"],
        };
        let out = fleet.author(&[&words[..], &over].concat());
        passes(&out);
        let frozen = body(&head)["frozen"].clone();
        assert!(frozen["kits"] == json!(["*"]), "{word}: {frozen}");
        // A later freeze of one kit takes nothing out of that one.
        passes(&fleet.author(&["freeze", &channel, &key, "a second doubt", "tool"]));
        fleet.advance();
        let act = fleet.asks("channel", &lift);
        assert!(
            act.contains(&format!("over the head by the key {}", &wrong[..12])),
            "{word}: {act}"
        );
        fleet.checked("channel", &lift);
        assert!(body(&head)["frozen"].is_null(), "{word}");
    }
    // The stop itself went out with the first call.
    fleet.pass(1);
    assert_eq!(fleet.runs(), [1; 5]);
}

/// Release 1 stood until release 2 did, and no head names it now. It is the way back, and every host has run it. Rejects a withdrawal of it
/// on one session's word, one of a stopped release, and a check for a release that no host was ever given.
#[test]
fn a_withdrawal_of_what_a_head_has_named_takes_the_check() {
    let fleet = Fleet::new();
    let [channel, key] = places(&fleet);
    let withdraw = |n: &'static str| ["withdraw", &channel, &key, "tool", n, "a secret"];
    fleet.ship(2, "h1 / *");
    fleet.publish("stop", &["tool", "2", "it loses rows"]);
    fleet.ship(4, "*");
    fleet.stands();
    assert_eq!(fleet.runs(), [4; 5]);
    assert!(
        !body(&fleet.host.dir.join("channel/head.json"))["kits"]["tool"]
            .to_string()
            .contains("\"of\":2")
    );
    let archives = fleet.kept("tool");
    // Release 3 is release 1 again, behind the stop.
    for (n, named) in [("1", "1, release 3"), ("2", "2"), ("4", "4")] {
        let words = withdraw(n);
        let act = fleet.asks("channel", &words);
        let own = format!("A head can have named release {named}, and its tree is gone for good");
        assert!(act.contains(&own), "{act}");
    }
    let words = withdraw("1");
    let passed = fleet.pass_of(&fleet.asks("channel", &words));
    // A release that went on trial since can be the reason to keep the way back.
    fleet.ship(5, "h1 / *");
    lacks(
        &fleet.again(&words, &passed),
        "on an earlier state of the channel",
    );
    assert_eq!(fleet.kept("tool"), archives + 1);
    fleet.checked("channel", &words);
    assert_eq!(fleet.kept("tool"), archives);
    // The record is signed, and the same call finds that done.
    passes(&fleet.author(&words));

    // A call ended between the release and the head, so no host ever saw release 6.
    let files = fs::read_dir(&fleet.host.dir).unwrap();
    let own = files.map(|file| file.unwrap().path());
    let own = own.filter(|file| file.to_string_lossy().contains("/key.head"));
    let heads: Vec<_> = own
        .chain([fleet.host.dir.join("channel/head.json")])
        .map(|file| (fs::read(&file).unwrap(), file))
        .collect();
    fleet.ship(6, "h2 / *");
    heads
        .iter()
        .for_each(|(bytes, file)| fs::write(file, bytes).unwrap());
    let words = withdraw("6");
    passes(&fleet.author(&words));
    assert_eq!(fleet.kept("tool"), archives);
}

/// The second channel refuses the write. Rejects a call that asks for a new check to finish what both roles passed, and one that does the
/// first channel's part again.
#[test]
fn a_call_that_ended_between_two_channels_is_finished_with_the_same_results() {
    let (fleet, files) = gate::two_channels();
    let key = fleet.host.path("key");
    let shut = |place: &str, act: &dyn Fn()| {
        let dir = fleet.host.dir.join(place);
        directory(&dir).unwrap();
        fs::set_permissions(&dir, Permissions::from_mode(0o500)).unwrap();
        act();
        fs::set_permissions(&dir, Permissions::from_mode(0o755)).unwrap();
    };
    let twice = |words: &[&str], place: &str| {
        let passed = fleet.pass_of(&fleet.asks("channel", words));
        shut(place, &|| {
            assert_eq!(
                fleet.again(words, &passed).status.code(),
                Some(1),
                "{words:?}"
            )
        });
        let first = fleet.host.dir.join("channel/checks");
        let count = fs::read_dir(&first).unwrap().count();
        passes(&fleet.again(words, &passed));
        (count, fs::read_dir(&first).unwrap().count())
    };
    let tree = fleet.draft_of("2");
    let words = [
        "ship", &files, &key, "tool", "v1", &tree, "says", "--urgent", "a cure",
    ];
    let (before, behind) = twice(&words, "other/tool/archives");
    assert_eq!(before, behind);
    for channel in ["channel", "other"] {
        let row = &body(&fleet.host.dir.join(channel).join("head.json"))["kits"]["tool"];
        assert_eq!(
            row["staged"]["release"]["generation"], 2,
            "{channel}: {row}"
        );
        assert_eq!(fleet.host.entries(channel).len(), 2, "{channel}");
    }
    let wrong = lost::make(&fleet, "wrong");
    for channel in ["channel", "other"] {
        let head = fleet.host.dir.join(channel).join("head.json");
        let test = lost::signed_as(&fleet, &body(&head).to_string(), "wrong", json!(wrong));
        fs::write(&head, test).unwrap();
    }
    twice(
        &[
            "sign",
            &files,
            &key,
            "--over-head-of",
            &wrong,
            "--why",
            "a test",
        ],
        "other",
    );
    let public = lost::make(&fleet, "next");
    let next = fleet.host.path("next");
    change(&fleet.host.dir.join("other/hosts/h2.json"), |report| {
        report["at"] = ago(30).into()
    });
    twice(
        &[
            "rotate",
            &files,
            &key,
            &next,
            "--gone",
            "h2",
            "--why",
            "it is gone",
        ],
        "other/keys",
    );
    let names = |public: &str| {
        for file in ["channel.json", "other.json"] {
            let named = json_at(&fleet.host.dir.join(file))["key"].clone();
            assert_eq!(named, public, "{file}");
        }
    };
    names(&public);
    // Behind a lost key the file of the finished channel names the new one, and the second call passes that channel by.
    for file in fs::read_dir(&fleet.host.dir).unwrap().flatten() {
        if file.file_name().to_string_lossy().starts_with("next") {
            fs::remove_file(file.path()).unwrap();
        }
    }
    let public = lost::make(&fleet, "third");
    change(&fleet.host.dir.join("other/hosts/h2.json"), |report| {
        report["head"] = 99.into()
    });
    let third = fleet.host.path("third");
    let gone = ["--gone", "h2", "--why", "a test"];
    twice(
        &[&["rotate", &files, &third, "--lost"], &gone[..]].concat(),
        "other/tool/releases",
    );
    names(&public);
}

/// The head has no room for a reason. Rejects a build that cuts off the word which says that the head went over another one.
#[test]
fn a_full_head_still_says_that_it_went_over_another_one() {
    let fleet = Fleet::new();
    let [channel, key] = places(&fleet);
    let wrong = lost::make(&fleet, "wrong");
    let head = fleet.host.dir.join("channel/head.json");
    let test = lost::signed_as(&fleet, &body(&head).to_string(), "wrong", json!(wrong));
    let mut own = body(&head);
    let row = own["kits"]["tool"].clone();
    let long = |own: &Value| sealed(&fleet.host, &own.to_string(), &[("signature", "key")]).len();
    let with = |own: &Value, kit: String| {
        let mut own = own.clone();
        own["kits"][kit] = row.clone();
        own
    };
    // The word itself fits, and nothing of the reason does beside it.
    let full = 65_536 - 125;
    let mut n = 0;
    while long(&with(&own, format!("kit-{n:03}"))) < full - 200 {
        own = with(&own, format!("kit-{n:03}"));
        n += 1;
    }
    let left = full - long(&with(&own, "last".into()));
    own = with(&own, format!("last{}", "x".repeat(left)));
    assert_eq!(long(&own), full);
    for file in fs::read_dir(&fleet.host.dir).unwrap().flatten() {
        if file.file_name().to_string_lossy().starts_with("key.head") {
            fs::write(file.path(), own.to_string()).unwrap();
        }
    }
    fs::write(&head, test).unwrap();
    let long = "a doubt ".repeat(60);
    passes(&fleet.author(&["freeze", &channel, &key, &long, "--over-head-of", &wrong]));
    let why = body(&head)["frozen"]["why"].as_str().unwrap().to_owned();
    assert_eq!(why, "over the head by the key ");
    passes(&fleet.author(&["freeze", &channel, &key, &long]));
    fleet.asks("channel", &["lift", &channel, &key]);
}

/// A call ended behind its first record, and then behind both and ahead of the archive. Rejects a new check for the rest of a withdrawal that
/// both roles passed, and an archive that stays readable meanwhile.
#[test]
fn a_withdrawal_that_was_cut_off_goes_on_with_the_same_results() {
    for cut in [&["3"][..], &["3", "1"]] {
        let fleet = Fleet::new();
        let [channel, key] = places(&fleet);
        fleet.ship(2, "h1 / *");
        // Release 3 is release 1 again, with the same archive.
        fleet.publish("stop", &["tool", "2", "it loses rows"]);
        fleet.ship(4, "*");
        fleet.stands();
        let words = ["withdraw", &channel, &key, "tool", "1", "a secret"];
        let passed = fleet.pass_of(&fleet.asks("channel", &words));
        let archives = fleet.kept("tool");
        for n in cut {
            let place = format!("channel/tool/releases/{n}.json");
            let mut record = body(&fleet.host.dir.join(&place));
            record["withdrawn"] = json!({"at": ago(0), "why": "a secret"});
            let own = lost::signed_as(&fleet, &record.to_string(), "key", Value::Null);
            fs::write(fleet.host.dir.join(&place), own).unwrap();
        }
        passes(&fleet.again(&words, &passed));
        assert_eq!(fleet.kept("tool"), archives - 1, "{cut:?}");
        passes(&fleet.author(&words));
    }
}

/// Rejects an act that goes through with both results where nothing says which session makes the call.
#[test]
fn a_call_with_both_results_names_its_session() {
    let fleet = Fleet::new();
    let [channel, key] = places(&fleet);
    let tree = fleet.draft_of("2");
    let words = [
        "ship", &channel, &key, "tool", "v1", &tree, "says", "--urgent", "a cure",
    ];
    let passed = fleet.pass_of(&fleet.asks("channel", &words));
    let passed: Vec<_> = passed.iter().map(String::as_str).collect();
    let all = [&words[..], &passed].concat();
    let out = fleet.as_session("", &all).output().unwrap();
    lacks(&out, "PI_SESSION_ID does not say which session makes it");
    assert!(!fleet.host.dir.join("channel/checks").exists());
    let out = fleet.as_session("two", &all).output().unwrap();
    lacks(&out, "asked for the check or makes this call");
    passes(&fleet.as_session("the author", &all).output().unwrap());
}

/// The helper of the tests plays both roles. Rejects one that does it for a channel which lies elsewhere than below TMPDIR: by a copy of its
/// file, as the second file of one word, in a bucket, or by a link.
#[test]
fn the_helper_of_the_tests_passes_nothing_on_a_channel_that_lies_elsewhere() {
    let (fleet, _) = gate::two_channels();
    let base = fleet.host.dir.join("tmp");
    directory(base.join("made/kits")).unwrap();
    let key = fleet.host.path("key");
    let real = json_at(&fleet.host.dir.join("channel.json"));
    let file = |name: &str, source: &str| {
        let mut channel = real.clone();
        channel["source"] = source.into();
        let file = base.join(name);
        fs::write(&file, serde_json::to_string_pretty(&channel).unwrap()).unwrap();
        file.to_str().unwrap().to_owned()
    };
    let elsewhere = file("copy.json", &fleet.host.path("channel"));
    let bucket = file("bucket.json", "s3://a-real-bucket/kits");
    let helper = concat!(env!("CARGO_MANIFEST_DIR"), "/two-roles.sh");
    let tree = fleet.draft_of("2");
    let heads = ["channel", "other"].map(|name| fleet.host.dir.join(name).join("head.json"));
    let before = heads.each_ref().map(|head| fs::read(head).unwrap());
    let made = fleet.host.path("channel.json");
    let call = |files: &str, at: &Path| {
        let mut call = Command::new(helper);
        call.env("HOME", &fleet.host.dir)
            .env("TMPDIR", at)
            .env("PI_SESSION_ID", "the author");
        call.args([
            PROGRAM, "ship", files, &key, "tool", "v1", &tree, "says", "--urgent", "a cure",
        ]);
        call.output().unwrap()
    };
    for files in [elsewhere.clone(), format!("{made},{elsewhere}")] {
        let out = call(&files, &base);
        assert_eq!(out.status.code(), Some(2), "{files}: {out:?}");
        assert!(
            text(&out.stderr).contains("is no made channel below"),
            "{files}: {out:?}"
        );
    }
    // A bucket counts by the place of the `aws` that would reach it.
    let asks = fleet.host.dir.join("asks");
    script(
        &asks,
        "echo 'This call takes the check by two roles' >&2; exit 1",
    );
    script(&fleet.host.dir.join("far/aws"), "exit 1");
    let path = format!(
        "{}:{}",
        fleet.host.path("far"),
        std::env::var("PATH").unwrap()
    );
    let mut away = Command::new(helper);
    away.env("TMPDIR", &base).env("PATH", path);
    away.args([asks.to_str().unwrap(), "ship", &bucket]);
    assert_eq!(away.output().unwrap().status.code(), Some(2));
    assert_eq!(heads.each_ref().map(|head| fs::read(head).unwrap()), before);
    // The name lies below TMPDIR, and it leads out of it.
    let (own, away) = (
        fleet.host.dir.join("channel"),
        fleet.host.dir.with_extension("away"),
    );
    fs::rename(&own, &away).unwrap();
    std::os::unix::fs::symlink(&away, &own).unwrap();
    let out = call(&made, &fleet.host.dir);
    fs::remove_file(&own).unwrap();
    fs::rename(&away, &own).unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    passes(&call(&made, &fleet.host.dir));
}

/// Host 6 joined while release 3 was on trial everywhere, so it ran only that one. Rejects a stop over the head of another key that leaves it on
/// that release and does not say so, and a way back named there that does not work under the freeze.
#[test]
fn a_stop_over_the_head_of_another_key_names_a_host_that_ran_that_release_alone() {
    let fleet = Fleet::new();
    let [channel, key] = places(&fleet);
    let wrong = lost::make(&fleet, "wrong");
    let head = fleet.host.dir.join("channel/head.json");
    let settle = || {
        fleet.round();
        (1..=5).for_each(|n| drop(fleet.work(n, 5)));
        fleet.round();
        fleet.advance();
    };
    fleet.ship(2, "*");
    settle();
    fleet.ship(3, "*");
    fleet.add(6, "channel.json");
    fleet.round();
    fleet.pass(6);
    assert_eq!(fleet.work(6, 1), "release 3 x");
    let strange = |serial: u64| {
        let mut test = body(&head);
        (test["serial"], test["kits"]) = (serial.into(), json!({}));
        fs::write(
            &head,
            lost::signed_as(&fleet, &test.to_string(), "wrong", json!(wrong)),
        )
        .unwrap();
    };
    strange(99);
    let stop = |n: &str| {
        fleet.author(&[
            "stop",
            &channel,
            &key,
            "tool",
            n,
            "it loses rows",
            "--over-head-of",
            &wrong,
        ])
    };
    let out = stop("3");
    passes(&out);
    let said = text(&out.stdout);
    assert!(
        said.contains("tool release 3 is stopped. The channel is frozen"),
        "{said}"
    );
    let line = "h6: c6/tool can stay with release 3: it ran no earlier release, and the kit is frozen. At that host `kit-store go-back c6 tool 2 WHY`";
    assert!(said.contains(line), "{said}");
    fleet.round();
    fleet.pass(6);
    assert_eq!(
        (fleet.runs(), fleet.work(6, 1)),
        ([2; 5], "release 3 x".into())
    );
    let out = fleet.on(6, &["go-back", "c6", "tool", "2", "it loses rows"]);
    assert!(out.status.success(), "{out:?}");
    fleet.pass(6);
    assert_eq!(fleet.work(6, 1), "release 2 x");
    // The same over a strange head for the release that stands.
    strange(300);
    let out = stop("2");
    passes(&out);
    let said = text(&out.stdout);
    assert!(
        said.contains("release 2 is stopped, which stood. Release 1")
            && said.contains("The channel is frozen"),
        "{said}"
    );
    fleet.round();
    assert_eq!(fleet.runs(), [1; 5]);
    let act = fleet.asks("channel", &["lift", &channel, &key]);
    assert!(act.contains("over the head by the key"), "{act}");
}
