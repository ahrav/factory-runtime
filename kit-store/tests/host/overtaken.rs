//! A trial ends by itself once each host of its stage has a later release on trial in use, and stays for as long as a host or a `stop` can need it.

use super::*;

const ENDS: &str = "tool release 2 ends its trial: release ";
const BEHIND: &str = "At each host of its trial it was overtaken by release ";

impl Fleet {
    fn tried(&self) -> Vec<u64> {
        on_trial(&self.row("channel", "tool"))
    }

    /// What the record of release N of the tool says of where its tree is from.
    fn from(&self, n: u64) -> String {
        let record = format!("channel/tool/releases/{n}.json");
        let record = body(&self.host.dir.join(record));
        record["from"].as_str().unwrap().to_owned()
    }

    fn heads(&self) -> Vec<(Vec<u8>, PathBuf)> {
        self.heads_in(&self.host.dir.join("channel"))
    }

    fn lay_heads(&self, heads: &[(Vec<u8>, PathBuf)]) {
        self.lay_heads_in(&self.host.dir.join("channel"), heads);
    }

    /// The head in CHANNEL and each copy of one that the publisher keeps.
    fn heads_in(&self, channel: &Path) -> Vec<(Vec<u8>, PathBuf)> {
        let all = fs::read_dir(&self.host.dir).unwrap().flatten();
        let all = all.map(|file| file.path());
        let all = all.filter(|file| file.to_string_lossy().contains("/key.head"));
        let all = all.chain([channel.join("head.json")]);
        all.map(|file| (fs::read(&file).unwrap(), file)).collect()
    }

    /// Puts HEADS in the place of those that are there.
    fn lay_heads_in(&self, channel: &Path, heads: &[(Vec<u8>, PathBuf)]) {
        let now = self.heads_in(channel);
        now.iter()
            .for_each(|(_, file)| fs::remove_file(file).unwrap());
        let lay = |(text, file): &(Vec<u8>, PathBuf)| fs::write(file, text).unwrap();
        heads.iter().for_each(lay);
    }

    /// Changes the head of the channel, whose publisher then goes on from it.
    fn rewrite(&self, change: impl Fn(&mut Value)) {
        let mut head = body(&self.host.dir.join("channel/head.json"));
        change(&mut head);
        head["serial"] = (head["serial"].as_u64().unwrap() + 1).into();
        sign_head(&self.host, &head);
    }

    fn copy(&self, from: &str, to: &str) {
        let [from, to] = [from, to].map(|name| self.host.path(name));
        let _ = Command::new("chmod").args(["-Rf", "u+rwX", &to]).status();
        let _ = Command::new("rm").args(["-rf", &to]).status();
        let out = Command::new("cp").args(["-a", &from, &to]).status();
        assert!(out.unwrap().success());
    }
}

/// Each later call of HOST has the word in its environment that lets `advance` end overtaken trials.
fn turn_on(host: &Host) {
    fs::write(host.dir.join("overtaken-ends"), "").unwrap();
}

/// Release 1 stands at five hosts. Each release up to LAST came to h1 while the one ahead of it was in use there.
fn one_behind_the_other(last: u32) -> Fleet {
    let fleet = Fleet::new();
    turn_on(&fleet.host);
    for n in 2..=last {
        fleet.ship(n, "h1 / *");
        fleet.pass(1);
        assert_eq!(fleet.work(1, 1), format!("release {n} x"));
    }
    fleet
}

/// The case of issue 574. Rejects an `advance` that leaves an overtaken trial in the head, a `stop` of the later release that leads to one that has ended, and
/// one that no longer says which release ran there ahead of it.
#[test]
fn an_overtaken_trial_ends_and_a_stop_of_the_later_one_leads_to_what_stands() {
    let fleet = one_behind_the_other(4);
    assert_eq!(fleet.tried(), [2, 3, 4]);
    let long = fs::metadata(fleet.host.dir.join("channel/head.json")).unwrap();
    let said = fleet.advance();
    for n in [2, 3] {
        let line = format!("tool release {n} ends its trial: release 4 or a later one is in use at each host of it: h1");
        assert!(said.contains(&line), "{said}");
        assert!(fleet.from(n).ends_with(&format!("{BEHIND}4")), "{n}");
    }
    assert!(said.contains("tool release 4 waits at h1"), "{said}");
    let row = fleet.row("channel", "tool");
    assert_eq!(on_trial(&row), [4]);
    assert_eq!([&row["back"], &row["stops"]], [&Value::Null, &Value::Null]);
    let short = fs::metadata(fleet.host.dir.join("channel/head.json")).unwrap();
    assert!(short.len() < long.len());
    // Nothing changes at the host, and the trial of release 4 keeps its count.
    fleet.round();
    assert_eq!(fleet.runs(), [4, 1, 1, 1, 1]);
    let status = fleet.pass(1);
    assert!(
        status.contains("release 4 is on trial here: 1 of 5 uses since"),
        "{status}"
    );
    assert!(!fleet.advance().contains("ends its trial"));
    let said = fleet.publish("stop", &["tool", "it loses rows"]);
    assert!(said.contains("tool release 4 is stopped"), "{said}");
    let status = fleet.pass(1);
    let words = "it loses rows. It was not tried without release 3, which was on trial too and can be the cause";
    assert!(status.contains(words), "{status}");
    assert_eq!(fleet.runs(), [1; 5]);
    assert_eq!(fleet.work(1, 1), "release 1 x");
    // The next one goes its way, and nothing of the ended ones comes back.
    fleet.ship(6, "h1 / *");
    fleet.round();
    assert_eq!((fleet.runs(), fleet.tried()), ([6, 1, 1, 1, 1], vec![6]));
    // Release 6 was tried without them.
    fleet.publish("stop", &["tool", "6", "a doubt"]);
    assert_eq!(fleet.row("channel", "tool")["back"]["beside"], Value::Null);
}

/// Rejects an end and a note by a publisher that has not turned this on, and one that stays on behind that word.
#[test]
fn no_trial_ends_as_overtaken_where_the_publisher_has_not_turned_that_on() {
    let fleet = one_behind_the_other(3);
    let on = fleet.host.dir.join("overtaken-ends");
    fs::remove_file(&on).unwrap();
    for _ in 0..2 {
        assert!(!fleet.advance().contains(ENDS));
        assert_eq!(fleet.tried(), [2, 3]);
        assert!(!fleet.from(2).contains(BEHIND));
    }
    turn_on(&fleet.host);
    assert!(fleet.advance().contains(ENDS));
    assert_eq!(fleet.tried(), [3]);
    fs::remove_file(&on).unwrap();
    fleet.ship(4, "h1 / *");
    fleet.pass(1);
    fleet.work(1, 1);
    assert!(!fleet.advance().contains(ENDS));
    assert_eq!(fleet.tried(), [3, 4]);
}

/// The later release passes in the place of both and stands. Rejects an end that takes the later trial along, and one that a later release of the plan
/// has to wait for.
#[test]
fn the_later_release_stands_by_its_own_stages_and_the_ended_ones_stay_away() {
    let fleet = one_behind_the_other(3);
    assert!(fleet.advance().contains(ENDS));
    fleet.work(1, 5);
    fleet.pass(1);
    assert!(fleet.advance().contains("tool release 3 goes on to *"));
    fleet.settle();
    assert_eq!((fleet.runs(), fleet.latest()), ([3; 5], 3));
    let said = fleet.publish("stop", &["tool", "3", "it loses rows"]);
    assert!(
        said.contains("Release 1, which stood ahead of it"),
        "{said}"
    );
    // Four hosts ran release 3 and never had release 2.
    assert_eq!(fleet.row("channel", "tool")["back"]["beside"], Value::Null);
    fleet.round();
    assert_eq!(fleet.runs(), [1; 5]);
}

/// What one host says, or the head, lets release 2 stay: a host can need it, or something is known against one of the releases. Behind the same state without
/// that word it ends. Rejects each of these guards left out.
#[test]
fn an_overtaken_trial_stays_while_a_host_or_the_head_has_a_word_against_its_end() {
    let fleet = one_behind_the_other(3);
    let report = fleet.host.dir.join("channel/hosts/h1.json");
    fleet.copy("channel", "kept");
    let before = fleet.heads();
    let stays = |what: &str, left: &[u64], change: &dyn Fn()| {
        change();
        let out = fleet.call("advance", &[]);
        let said = text(&out.stdout) + &text(&out.stderr);
        assert_eq!(fleet.tried(), left, "{what}: {said}");
        assert!(!said.contains(ENDS), "{what}: {said}");
        fleet.copy("kept", "channel");
        fleet.lay_heads(&before);
    };
    let trial = |of: u64, part: &'static str, value: Value| {
        let report = report.clone();
        move || {
            change(&report, |report| {
                let all = report["trials"].as_array_mut().unwrap();
                let own = all.iter_mut().find(|trial| trial["release"] == of);
                own.unwrap()[part] = value.clone();
            })
        }
    };
    let says = |part: &'static str, value: Value| {
        let report = report.clone();
        move || change(&report, |report| report[part] = value.clone())
    };
    let staged = |part: &'static str, value: Value| {
        let fleet = &fleet;
        move || {
            fleet.rewrite(|head| {
                head["kits"]["tool"]["staged"][part] = value.clone();
            })
        }
    };
    let both = |part: &str, value: Value| {
        fleet.rewrite(|head| {
            let row = &mut head["kits"]["tool"];
            row["earlier"][0][part] = value.clone();
            row["staged"][part] = value.clone();
        })
    };
    let two = [2, 3];
    stays("a silent host", &two, &says("at", ago(25).trim().into()));
    stays("no report", &two, &|| fs::remove_file(&report).unwrap());
    stays("a torn report", &two, &|| fs::write(&report, "{").unwrap());
    stays("a part that does not read", &two, &|| {
        change(&report, |report| {
            let all = report["trials"].as_array_mut().unwrap();
            all.push("x".into());
        })
    });
    let lost = json!({"joins": [ago(5).trim(), "a made fault"]});
    stays("a join that does not read", &two, &says("faults", lost));
    stays("not in use", &two, &trial(3, "since", Value::Null));
    stays("a hand", &two, &trial(3, "kind", "hand".into()));
    // The host still runs a release that was stopped meanwhile.
    stays("one on no trial", &two, &trial(3, "release", 4.into()));
    stays("its only host forgotten", &two, &|| {
        change(&report, |report| report["at"] = ago(25).trim().into());
        fleet.publish("forget", &["h1", "a made end"]);
        both("then", json!([]));
    });
    stays("one of two hosts with no report", &two, &|| {
        fs::remove_file(fleet.host.dir.join("channel/hosts/h2.json")).unwrap();
        both("hosts", json!(["h1", "h2"]));
    });
    stays("slow", &[2], &trial(3, "verdict", "slow".into()));
    stays("failed", &[2], &trial(3, "verdict", "failed".into()));
    stays(
        "the earlier failed",
        &[3],
        &trial(2, "verdict", "failed".into()),
    );
    stays("one more campaign", &two, &|| {
        change(&report, |report| {
            let all = report["campaigns"].as_array_mut().unwrap();
            all.push(json!({"subscription": {"campaign": "other", "kit": "tool"}}));
        })
    });
    stays("one that reports elsewhere", &two, &|| {
        // Another host has failed the later one, and its stage names that host too.
        let other = fleet.host.dir.join("channel/hosts/h2.json");
        fs::copy(&report, &other).unwrap();
        change(&other, |report| {
            report["host"] = "h2".into();
            let all = report["trials"].as_array_mut().unwrap();
            let own = all.iter_mut().find(|trial| trial["release"] == 3);
            own.unwrap()["verdict"] = "slow".into();
        });
        fleet.rewrite(|head| {
            head["kits"]["tool"]["staged"]["hosts"] = json!(["h1", "h2"]);
        });
    });
    stays(
        "a host that it does not name",
        &two,
        &staged("hosts", json!(["h2"])),
    );
    stays("a frozen kit", &two, &|| {
        fleet.publish("freeze", &["a made hold", "tool"]);
    });
    stays("a freeze of all", &two, &|| {
        fleet.publish("freeze", &["a made hold"]);
    });
    stays("a harm of what stands", &two, &|| {
        fleet.rewrite(|head| {
            head["frozen"] = json!({"kits": ["tool 1"], "at": ago(5).trim(), "why": "a made harm"});
        });
    });
    stays("nothing stands", &two, &|| {
        fleet.rewrite(|head| {
            head["kits"]["tool"]
                .as_object_mut()
                .unwrap()
                .remove("stands");
        });
    });
    let record = |n: u64, part: &'static str, value: Value| {
        let fleet = &fleet;
        move || {
            let place = format!("channel/tool/releases/{n}.json");
            let mut record = body(&fleet.host.dir.join(&place));
            *record.pointer_mut(part).unwrap() = value.clone();
            sign_at(&fleet.host, &place, &record);
        }
    };
    stays("an urgent one", &two, &|| {
        let place = "channel/tool/releases/2.json";
        let mut record = body(&fleet.host.dir.join(place));
        record["urgent"] = "a made reason".into();
        sign_at(&fleet.host, place, &record);
    });
    stays("a later release that holds a change", &two, &|| {
        let place = "channel/tool/releases/3.json";
        let mut record = body(&fleet.host.dir.join(place));
        record["holds"] = json!(["0".repeat(64)]);
        sign_at(&fleet.host, place, &record);
    });
    for (part, release) in [("exercised", 3001), ("previous", 2001)] {
        stays(&format!("a revision that is {part}"), &two, &|| {
            change(&report, |report| {
                report["campaigns"][0][part] = release.into()
            });
        });
    }
    let other = "/release/contract";
    stays("another contract", &two, &record(1, other, "v0".into()));
    stays("no tree of what stands", &two, &|| {
        fs::remove_file(fleet.host.archive("tool", 1)).unwrap();
    });
    for version in ["0.3.298", "0.3.300", "0.3.0301", "0.3.301-made", "9", ""] {
        let word = says("version", version.into());
        stays(&format!("a store {version}"), &two, &word);
    }
    stays("no version", &two, &says("version", Value::Null));
    for version in ["0.3.301", "0.3.1000", "0.4.0"] {
        says("version", version.into())();
        assert!(fleet.advance().contains(ENDS), "{version}");
        fleet.copy("kept", "channel");
        fleet.lay_heads(&before);
    }
    // With none of these words it ends.
    assert!(fleet.advance().contains(ENDS));
    assert_eq!(fleet.tried(), [3]);
}

/// Each host with the kit is one of the stage at `*`. Rejects an end that goes by some of them, or by a later release that is not for all of them.
#[test]
fn a_trial_at_every_host_ends_once_each_of_them_has_the_later_one_in_use() {
    let fleet = Fleet::new();
    turn_on(&fleet.host);
    fleet.ship(2, "h1 / *");
    fleet.pass(1);
    fleet.work(1, 5);
    fleet.pass(1);
    assert!(fleet.advance().contains("tool release 2 goes on to *"));
    fleet.round();
    assert_eq!(fleet.runs(), [2; 5]);
    fleet.ship(3, "h1 / *");
    fleet.round();
    assert!(!fleet.advance().contains(ENDS));
    fleet.work(1, 5);
    fleet.pass(1);
    assert!(fleet.advance().contains("tool release 3 goes on to *"));
    (1..=4).for_each(|n| drop(fleet.pass(n)));
    assert!(!fleet.advance().contains(ENDS));
    assert_eq!((fleet.runs(), fleet.tried()), ([3, 3, 3, 3, 2], vec![2, 3]));
    fleet.pass(5);
    // A host whose report does not read can have the kit.
    let strange = fleet.host.dir.join("channel/hosts/h6.json");
    fs::write(&strange, json!({"host": "h7"}).to_string()).unwrap();
    assert!(!fleet.advance().contains(ENDS));
    fs::write(&strange, "{").unwrap();
    assert!(!fleet.advance().contains(ENDS));
    // One without the kit is none of them.
    let without = json_at(&fleet.host.dir.join("channel/hosts/h5.json"));
    fs::write(&strange, without.to_string()).unwrap();
    change(&strange, |report| {
        report["host"] = "h6".into();
        (report["kits"], report["campaigns"], report["trials"]) = (json!([]), json!([]), json!([]));
    });
    // A silent host holds the trial, and `forget` takes it out of the count.
    let report = fleet.host.dir.join("channel/hosts/h1.json");
    change(&report, |report| report["at"] = ago(25).trim().into());
    assert!(!fleet.advance().contains(ENDS));
    fleet.publish("forget", &["h1", "a made end"]);
    assert!(fleet.advance().contains(ENDS));
    assert_eq!(fleet.tried(), [3]);
}

/// Release 2 and release 3 are on trial at each host, and each has release 3 in use. The report of h5 goes from the channel, and its store comes back from the time of
/// release 2. Rejects an end that leaves h5 out of the count since the channel lists it no more, one that takes the publisher for somebody who knew each host where
/// its copies are gone or younger than the stage, and a trial that stays for a host that `forget` took out.
#[test]
fn a_host_whose_report_is_gone_from_the_channel_keeps_a_trial_at_every_host() {
    let fleet = Fleet::new();
    turn_on(&fleet.host);
    for n in [2, 3] {
        fleet.ship(n, "h1 / *");
        fleet.pass(1);
        fleet.work(1, 5);
        fleet.pass(1);
        assert!(fleet.advance().contains("goes on to *"));
        if n == 3 {
            fleet.copy("store-5", "away");
        }
        fleet.round();
    }
    assert_eq!((fleet.runs(), fleet.tried()), ([3; 5], vec![2, 3]));
    let report = fleet.host.dir.join("channel/hosts/h5.json");
    let copies = fleet.host.dir.join("channel.json.reports");
    let last = copies.join("h5.json");
    let whole = fs::read(&report).unwrap();
    fs::remove_file(&report).unwrap();
    let heads = fleet.heads();
    fleet.copy("channel", "kept");
    fleet.copy("channel.json.reports", "copies");
    fleet.copy("store-5", "now");
    let stays = |what: &str| {
        let said = fleet.advance();
        assert!(!said.contains(ENDS), "{what}: {said}");
        assert_eq!(fleet.tried(), [2, 3], "{what}: {said}");
    };
    stays("a report that is gone");
    fs::write(&last, "{").unwrap();
    stays("a copy that does not read");
    fs::remove_dir_all(&copies).unwrap();
    stays("no copies");
    stays("copies that are younger than the stage");
    fleet.copy("copies", "channel.json.reports");
    change(&last, |last| {
        (last["kits"], last["campaigns"]) = (json!(["page"]), json!([]));
    });
    stays("a copy that names no such kit");
    fleet.copy("copies", "channel.json.reports");
    // The way back that the trial is there for.
    fleet.publish("stop", &["tool", "3", "a doubt"]);
    fleet.copy("away", "store-5");
    fleet.round();
    assert_eq!(fleet.runs(), [2; 5]);
    let back = || {
        fleet.copy("kept", "channel");
        fleet.copy("copies", "channel.json.reports");
        fleet.copy("now", "store-5");
        fleet.lay_heads(&heads);
    };
    let ends = |what: &str, change: &dyn Fn()| {
        back();
        change();
        let said = fleet.advance();
        assert!(said.contains(ENDS), "{what}: {said}");
    };
    ends("a host that was removed", &|| {
        let mark = json!({"host": "h5", "at": ago(5).trim(), "removed": ago(5).trim()});
        fs::write(&last, mark.to_string()).unwrap();
    });
    ends("a report that is there again", &|| {
        fs::write(&report, &whole).unwrap()
    });
}

/// Rejects an end that takes a host for gone by the kits of its last report. Here `h5` gets a new store with no campaign, its report goes, and its former
/// store comes back with release 2. Where that report stays in the channel the trial ends, and each host comes to the release that stands.
#[test]
fn a_store_that_was_built_anew_under_a_name_keeps_the_way_back_of_the_former_store() {
    let fleet = Fleet::new();
    turn_on(&fleet.host);
    for n in [2, 3] {
        fleet.ship(n, "h1 / *");
        fleet.pass(1);
        fleet.work(1, 5);
        fleet.pass(1);
        assert!(fleet.advance().contains("goes on to *"));
        if n == 3 {
            fleet.copy("store-5", "away");
        }
        fleet.round();
    }
    assert_eq!((fleet.runs(), fleet.tried()), ([3; 5], vec![2, 3]));
    for n in 1..=5 {
        fleet.copy(&format!("store-{n}"), &format!("base-{n}"));
    }
    let heads = fleet.heads();
    fleet.copy("channel", "kept");
    fleet.copy("channel.json.reports", "copies");
    let (report, copy) = (
        fleet.host.dir.join("channel/hosts/h5.json"),
        fleet.host.dir.join("channel.json.reports/h5.json"),
    );
    let back = || {
        fleet.copy("kept", "channel");
        fleet.copy("copies", "channel.json.reports");
        for n in 1..=5 {
            fleet.copy(&format!("base-{n}"), &format!("store-{n}"));
        }
        fleet.lay_heads(&heads);
    };
    // The publisher keeps the report of the rebuilt store.
    let fresh = |fleet: &Fleet| {
        let store = fleet.host.dir.join("store-5");
        let _ = Command::new("chmod")
            .args(["-Rf", "u+rwX"])
            .arg(&store)
            .status();
        let _ = Command::new("rm").args(["-rf"]).arg(&store).status();
        let out = fleet.on(5, &["setup", &fleet.host.path("channel.json")]);
        assert!(out.status.success(), "{out:?}");
        fleet.pass(5);
        let inbox = fleet.host.dir.join("inbox");
        fs::create_dir_all(&inbox).unwrap();
        fleet.host.ok(&[
            "gate",
            &fleet.host.path("inbox"),
            &fleet.host.path("channel.json"),
            &fleet.host.path("key"),
        ]);
        assert_eq!(json_at(&copy)["kits"], json!(["kit-store"]), "{copy:?}");
    };
    fresh(&fleet);
    fs::remove_file(&report).unwrap();
    let said = fleet.advance();
    assert!(!said.contains(ENDS), "{said}");
    assert_eq!(fleet.tried(), [2, 3], "{said}");
    fleet.copy("away", "store-5");
    fleet.publish("stop", &["tool", "3", "a doubt"]);
    fleet.round();
    assert_eq!(fleet.runs(), [2; 5]);
    back();
    fresh(&fleet);
    let said = fleet.advance();
    assert!(said.contains(ENDS), "{said}");
    assert_eq!(fleet.tried(), [3]);
    fleet.copy("away", "store-5");
    fleet.publish("stop", &["tool", "3", "a doubt"]);
    fleet.round();
    assert_eq!(fleet.runs(), [1; 5]);
}

/// The hosts of release 2 have two later ones in use, one each. Rejects an end by a release that one of them may not take.
#[test]
fn a_trial_stays_where_no_later_release_is_for_each_of_its_hosts() {
    let fleet = Fleet::new();
    turn_on(&fleet.host);
    fleet.ship(2, "h1 / h2 / *");
    fleet.pass(1);
    fleet.work(1, 5);
    fleet.pass(1);
    assert!(fleet.advance().contains("tool release 2 goes on to h2"));
    fleet.pass(2);
    fleet.ship(3, "h1 / *");
    fleet.ship(4, "h2 / *");
    fleet.round();
    assert_eq!(fleet.runs(), [3, 4, 1, 1, 1]);
    assert!(!fleet.advance().contains(ENDS));
    assert_eq!(fleet.tried(), [2, 3, 4]);
}

/// The store of h1 is brought back from the time of release 2. Rejects an end that leaves such a host with a release that nobody judges.
#[test]
fn a_host_that_comes_back_with_the_ended_release_takes_the_later_one_or_what_stands() {
    for stopped in [false, true] {
        let fleet = Fleet::new();
        turn_on(&fleet.host);
        fleet.ship(2, "h1 / *");
        fleet.pass(1);
        fleet.copy("store-1", "away");
        fleet.ship(3, "h1 / *");
        fleet.pass(1);
        assert!(fleet.advance().contains(ENDS));
        if stopped {
            fleet.publish("stop", &["tool", "a doubt"]);
        }
        fleet.copy("away", "store-1");
        assert_eq!(fleet.runs()[0], 2);
        fleet.pass(1);
        assert_eq!(fleet.runs()[0], if stopped { 1 } else { 3 });
        if !stopped {
            fleet.publish("stop", &["tool", "a doubt"]);
            fleet.pass(1);
            assert_eq!(fleet.runs()[0], 1);
        }
    }
}

/// Two channels have both releases on trial, and each host has the later one in use. Rejects an end in one of them by the word of its hosts: the other trial
/// would then wait for a word that no host gives.
#[test]
fn no_trial_of_a_kit_ends_by_this_while_two_channels_try_it() {
    let (fleet, files) = gate::two_channels();
    turn_on(&fleet.host);
    let key = fleet.host.path("key");
    for n in [2, 3] {
        let tree = fleet.tree(&format!("{n}"), &format!("echo release {n}"));
        let words = ["ship", &files, &key, "tool", "v1", &tree, "says"];
        let stages = ["--stages", "h1 / *"];
        fleet.host.ok(&[&words[..], &stages].concat());
        fleet.pass(1);
    }
    let tried = || ["channel", "other"].map(|channel| on_trial(&fleet.row(channel, "tool")));
    let advance = |files: &str| fleet.host.ok(&["advance", files, &key]);
    assert_eq!(tried(), [[2, 3], [2, 3]]);
    assert!(!advance(&files).contains(ENDS));
    assert_eq!(tried(), [[2, 3], [2, 3]]);
    let other = fleet.host.path("other.json");
    for n in ["3", "2"] {
        fleet.host.ok(&["stop", &other, &key, "tool", n, "a doubt"]);
    }
    // Behind a stop there the release fails here too, and that is the rule of `stop`.
    assert!(!advance(&files).contains(ENDS));
}

/// Release 2 of the first channel has ended as overtaken, by a call that names both channels or the first one alone. The other channel has a release 2 on trial.
/// Rejects a `stop` of both by the number 2 that takes the live one for what was meant where its tree is another one or the record of the ended one does not read,
/// and one that is refused where the tree is the same or the call names the other channel alone.
#[test]
fn a_stop_of_two_channels_by_the_number_of_an_ended_trial_ends_no_other_tree() {
    for alone in [false, true] {
        let (fleet, files) = gate::two_channels();
        turn_on(&fleet.host);
        let host = &fleet.host;
        let key = host.path("key");
        let [first, other] = ["channel.json", "other.json"].map(|name| host.path(name));
        let ship = |to: &str, name: &str, at: &str| {
            let tree = fleet.tree(name, &format!("echo release {name}"));
            let words = ["ship", to, &key, "tool", "v1", &tree, "says"];
            let stages = ["--stages", &format!("{at} / *"), "--uses", "1"];
            host.ok(&[&words[..], &stages].concat());
        };
        for name in ["2", "3"] {
            ship(&first, name, "h1");
            fleet.pass(1);
        }
        let call = if alone { &first } else { &files };
        let advance = |files: &str| host.ok(&["advance", files, &key]);
        assert!(advance(call).contains(ENDS));
        ship(&other, "another", "h2");
        let tried = || ["channel", "other"].map(|name| on_trial(&fleet.row(name, "tool")));
        let stop = |files: &str| {
            let words = ["stop", files, &key, "tool", "2", "a doubt"];
            host.command().args(words).output().unwrap()
        };
        let refused = || {
            let out = stop(&files);
            assert!(!out.status.success(), "{out:?}");
            let said = text(&out.stderr);
            assert!(said.contains("one channel at a time"), "{said}");
            assert!(said.contains("other.json"), "{said}");
            assert_eq!(tried()[1], [2]);
        };
        refused();
        let record = host.dir.join("channel/tool/releases/2.json");
        let own = fs::read(&record).unwrap();
        fs::write(&record, "{}").unwrap();
        refused();
        fs::write(&record, own).unwrap();
        for _ in 0..2 {
            fleet.work(1, 1);
            fleet.pass(1);
            advance(&first);
        }
        assert_eq!(tried(), [vec![], vec![2]]);
        refused();
        assert!(stop(&other).status.success());
        assert_eq!(tried(), [[0; 0]; 2]);
    }
    let (fleet, files) = gate::two_channels();
    turn_on(&fleet.host);
    let key = fleet.host.path("key");
    for (to, name, at) in [
        ("channel", "2", "h1"),
        ("channel", "3", "h1"),
        ("other", "2", "h2"),
    ] {
        let tree = fleet.tree(name, &format!("echo release {name}"));
        let to = fleet.host.path(&format!("{to}.json"));
        let words = ["ship", &to, &key, "tool", "v1", &tree, "says"];
        let stages = ["--stages", &format!("{at} / *"), "--uses", "5"];
        fleet.host.ok(&[&words[..], &stages].concat());
        fleet.pass(1);
        let first = fleet.host.path("channel.json");
        fleet.host.ok(&["advance", &first, &key]);
    }
    fleet
        .host
        .ok(&["stop", &files, &key, "tool", "2", "a doubt"]);
    let tried = ["channel", "other"].map(|name| on_trial(&fleet.row(name, "tool")));
    assert_eq!(tried, [vec![3], vec![]]);
}

/// The campaign has release 2 in use while release 3 waits for its go. Behind the go release 2 ends, and a stop of release 3 brings back the files that a stop of
/// both would bring back. Rejects an end while the campaign runs release 2.
#[test]
fn a_campaign_that_has_not_let_the_later_release_in_keeps_the_trial_of_the_earlier_one() {
    let mut left = Vec::new();
    for by_hand in [true, false] {
        let (whole, go) = on_trial_by_a_go();
        turn_on(&whole.host);
        whole.turn(3, "read three\n");
        let said = whole.host.pass();
        assert!(said.contains("camp release 3 waits for"), "{said}");
        let said = whole.publish(&["advance"]);
        assert_eq!(whole.staged(), [2, 3], "{said}");
        says(&go, "camp release 3\n").unwrap();
        whole.host.pass();
        assert_eq!(whole.read("a"), "3");
        if by_hand {
            whole.publish(&["stop", "camp", "2", "no fault of the release"]);
        } else {
            let said = whole.publish(&["advance"]);
            assert!(said.contains("camp release 2 ends its trial"), "{said}");
        }
        assert_eq!(whole.staged(), [3]);
        whole.publish(&["stop", "camp", "3", "a doubt"]);
        let said = whole.host.pass();
        whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{said}");
        left.push(whole.tree());
    }
    assert_eq!(left[0], left[1]);
}

/// The campaign changed a file while release 2 was in use. Release 3 holds that change, or the store joined the two, or the change is no revision yet and
/// release 2 had changed the same file. The way back from release 3 to release 1 loses the change or stays out. Rejects an end in each of these states.
#[test]
fn a_change_of_the_campaign_on_the_earlier_release_keeps_its_trial() {
    for way in ["held", "joined", "open"] {
        let whole = counted();
        let tree = |n: &str, b: &str| {
            let tree = whole.host.dir.join(format!("camp-{n}"));
            script(&tree.join(".kit/checks/reads"), "test -s \"$TREE/LEAD.md\"");
            script(&tree.join("ops/tick"), TICK);
            for (path, body) in [("LEAD.md", "read this\n"), ("a", n), ("b", b)] {
                fs::write(tree.join(path), body).unwrap();
            }
            tree.to_str().unwrap().to_owned()
        };
        let ship = |tree: &str, more: &[&str]| {
            whole.publish(&[&["ship", "camp", "v1", tree, "reads"], more].concat());
            whole.host.pass();
        };
        ship(&tree("1", "1"), &[]);
        whole.publish(&["sign", "camp"]);
        ship(&tree("2", "2"), &[]);
        fs::write(whole.at("b"), "mine").unwrap();
        match way {
            "held" => ship(&tree("3", "mine"), &["made", &whole.revise()]),
            _ => {
                if way == "joined" {
                    whole.revise();
                }
                ship(&tree("3", "2"), &[]);
            }
        }
        assert_eq!([whole.read("a"), whole.read("b")], ["3", "mine"], "{way}");
        let said = whole.publish(&["advance"]);
        assert_eq!(whole.staged(), [2, 3], "{way}: {said}");
        whole.publish(&["stop", "camp", "3", "a doubt"]);
        let said = whole.host.pass();
        let has = [whole.read("a"), whole.read("b")];
        assert_eq!(has, ["2", "mine"], "{way}: {said}");
    }
}

/// Rejects an end that `gate` takes for a `stop`: that refuses each candidate which was handed in ahead of it.
#[test]
fn a_candidate_that_waits_ships_behind_the_end_of_an_overtaken_trial() {
    let fleet = one_behind_the_other(3);
    let [inbox, channel, key] = ["inbox", "channel.json", "key"].map(|name| fleet.host.path(name));
    let tree = fleet.tree("next", "echo release 4 \"$@\"");
    let words = ["hand-in", &inbox, "tool", "v1", &tree, "says", "a made one"];
    fleet
        .host
        .ok(&[&words[..], &["--stages", "h1 / *"]].concat());
    assert!(fleet.advance().contains(ENDS));
    let said = fleet.host.ok(&["gate", &inbox, &channel, &key]);
    assert!(said.contains("shipped as release 4"), "{said}");
    assert_eq!(fleet.tried(), [3, 4]);
}

/// The store's own release goes the same way in one channel. Rejects a stop of the later program that leads to the ended one.
#[test]
fn an_overtaken_program_of_the_store_ends_its_trial() {
    let host = Host::new();
    turn_on(&host);
    ship_self(&host, |p| File::append(p, b"one"));
    let pass = || {
        let mut command = host.command().arg0_program(&host.dir.join("store/program"));
        let out = command.args(["pass", &host.path("store")]).output();
        let out = out.unwrap();
        assert!(out.status.success(), "{out:?}");
    };
    pass();
    let [channel, key] = ["channel.json", "key"].map(|name| host.path(name));
    host.ok(&["sign", &channel, &key, "kit-store"]);
    pass();
    let first = program(&host);
    for body in [b"two", b"333"] {
        ship_self(&host, |p| File::append(p, body));
        (0..2).for_each(|_| pass());
    }
    // A report with nothing new goes out each ten minutes.
    change(&host.dir.join("store/state.json"), |state| {
        state["reported"] = Value::Null;
    });
    pass();
    let said = host.ok(&["advance", &channel, &key]);
    assert!(
        said.contains("kit-store release 2 ends its trial"),
        "{said}"
    );
    host.ok(&["stop", &channel, &key, "kit-store", "a doubt"]);
    (0..2).for_each(|_| pass());
    assert_eq!(program(&host), first);
}

/// A made bucket in which release 2 of the tool is on trial beside the later one. BETWEEN records that no head names lie between the two. The three campaigns of the
/// host have the later one in use, or none has. The second value is the file of the channel.
fn in_a_bucket(used: bool, between: u64) -> (Fleet, String) {
    let (fleet, file) = cost::grown(1, 1);
    turn_on(&fleet.host);
    let key = fleet.host.path("key");
    let channel = fleet.host.dir.join("s3/made/channel");
    let ship = |name: &str| {
        let tree = fleet.tool(name);
        calls(&fleet, &["ship", &file, &key, "tool", "v1", &tree, "says"]);
    };
    ship("two");
    let mut left = body(&channel.join("tool/releases/2.json"));
    for n in 3..3 + between {
        left["release"]["generation"] = n.into();
        let place = format!("s3/made/channel/tool/releases/{n}.json");
        sign_at(&fleet.host, &place, &left);
    }
    ship("three");
    change(&channel.join("hosts/h1.json"), |report| {
        let trial = |n: u64| {
            let since = (n > 2 && used).then(|| ago(1).trim().to_owned());
            json!({"kit": "tool", "release": n, "verdict": "waits", "why": "a made wait",
                "kind": "time", "begun": ago(1).trim(), "at": ago(0).trim(), "since": since})
        };
        let last = 3 + between;
        (report["at"], report["head"]) = (ago(1).trim().into(), 1.into());
        report["version"] = "0.3.301".into();
        report["faults"] = json!({});
        report["trials"] = [2, 2, 2, last, last, last].map(trial).to_vec().into();
    });
    (fleet, file)
}

/// The starts of `aws` of the call WORDS, which ends well.
fn calls(fleet: &Fleet, words: &[&str]) -> usize {
    let (out, calls) = cost::counted(fleet, words);
    assert!(out.status.success(), "{words:?}: {out:?}");
    calls
}

/// The same in a bucket, by the starts of `aws`. Rejects an end whose note the bucket does not take, and a call that reads more than a few records for it.
#[test]
fn the_end_of_a_trial_in_a_bucket_takes_five_calls_and_a_stop_behind_it_one() {
    let costs = [false, true].map(|ends| {
        let (fleet, file) = in_a_bucket(ends, 0);
        let key = fleet.host.path("key");
        let channel = fleet.host.dir.join("s3/made/channel");
        let advance = calls(&fleet, &["advance", &file, &key]);
        let row = &body(&channel.join("head.json"))["kits"]["tool"];
        assert_eq!(on_trial(row), if ends { vec![3] } else { vec![2, 3] });
        let from = body(&channel.join("tool/releases/2.json"))["from"].clone();
        let noted = from.as_str().unwrap().ends_with(&format!("{BEHIND}3"));
        assert_eq!(noted, ends, "{from}");
        let stop = calls(&fleet, &["stop", &file, &key, "tool", "3", "a doubt"]);
        let head = body(&channel.join("head.json"));
        assert_eq!(head["kits"]["tool"]["back"]["beside"], 2);
        [advance, stop]
    });
    let [[idle, by_row], [ends, by_record]] = costs;
    assert_eq!([ends - idle, by_record - by_row], [5, 1], "{costs:?}");
}

/// The bucket gives no answer on one of the two records between the releases. Rejects a `stop` that fails for that, and one that goes on to the next record: each
/// read of a channel that does not answer takes its whole time.
#[test]
fn a_stop_asks_no_further_where_the_channel_gives_no_answer() {
    let (fleet, file) = in_a_bucket(true, 2);
    let key = fleet.host.path("key");
    calls(&fleet, &["advance", &file, &key]);
    let lost = "case \"$*\" in *releases/4.json*) echo 'Read timeout on endpoint URL' >&2; exit 255 ;; esac";
    for (act, beside) in [(lost, Value::Null), ("", 2.into())] {
        let live = fleet.host.dir.join("s3/made/channel");
        let heads = fleet.heads_in(&live);
        cost::hook(&fleet, act);
        calls(&fleet, &["stop", &file, &key, "tool", "5", "a doubt"]);
        let asked = fs::read_to_string(fleet.host.dir.join("s3/calls")).unwrap();
        assert!(asked.contains("releases/4.json"), "{asked}");
        assert_eq!(asked.contains("releases/3.json"), act.is_empty(), "{asked}");
        let head = body(&live.join("head.json"));
        assert_eq!(head["kits"]["tool"]["back"]["beside"], beside);
        fleet.lay_heads_in(&live, &heads);
    }
}

/// The stops in the row of the tool, each with its way back, its reason and the release beside it.
fn stops(fleet: &Fleet) -> Vec<Value> {
    let row = fleet.row("channel", "tool");
    let all = row["stops"].as_array().into_iter().flatten();
    let all = all.chain([&row["back"]]).filter(|stop| !stop.is_null());
    all.map(|stop| ["of", "generation", "why", "beside"].map(|part| stop[part].clone()))
        .map(Value::from_iter)
        .collect()
}

/// A call is cut off behind the note and ahead of the head. Rejects an `advance` that leaves the trial open behind that, one that writes the note once more, one
/// that leaves an earlier number in it, and a `stop` with another word or another end than without the note.
#[test]
fn a_note_without_its_head_is_made_good_by_the_next_call_and_changes_no_stop() {
    let fleet = one_behind_the_other(4);
    let place = |n: u64| format!("channel/tool/releases/{n}.json");
    let mut record = body(&fleet.host.dir.join(place(2)));
    record["from"] = "commit 1a2b3c.".into();
    sign_at(&fleet.host, &place(2), &record);
    let heads = fleet.heads();
    fleet.copy("channel", "kept");
    assert!(fleet.advance().contains(ENDS));
    let note = |later: u64| format!("commit 1a2b3c. {BEHIND}{later}");
    assert_eq!(
        [fleet.from(2), fleet.from(3)],
        [note(4), format!("{BEHIND}4")]
    );
    fleet.lay_heads(&heads);
    fleet.copy("channel", "noted");
    let from = |state: &str| {
        fleet.copy(state, "channel");
        fleet.lay_heads(&heads);
        assert_eq!(fleet.tried(), [2, 3, 4]);
    };
    for acts in [
        &["4"][..],
        &["4", "3", "2"],
        &["3", "4"],
        &["2", "4", "3"],
        &["2", "3", "4"],
    ] {
        let ends = ["kept", "noted"].map(|state| {
            from(state);
            for n in acts {
                fleet.publish("stop", &["tool", n, "it loses rows"]);
            }
            (fleet.tried(), stops(&fleet))
        });
        assert_eq!(ends[0], ends[1], "{acts:?}");
        assert_eq!(ends[0].1.len(), acts.len());
    }
    from("noted");
    let node = |n: u64| {
        let record = fs::metadata(fleet.host.dir.join(place(n))).unwrap();
        std::os::unix::fs::MetadataExt::ino(&record)
    };
    let nodes = [2, 3].map(node);
    let said = fleet.advance();
    assert!(said.contains("tool release 3 ends its trial"), "{said}");
    assert!(said.contains(ENDS), "{said}");
    assert_eq!((fleet.tried(), [2, 3].map(node)), (vec![4], nodes));
    // One more release came between the two calls.
    from("noted");
    fleet.ship(5, "h1 / *");
    fleet.pass(1);
    fleet.advance();
    assert_eq!((fleet.tried(), fleet.from(2)), (vec![5], note(5)));
    fleet.publish("stop", &["tool", "5", "it loses rows"]);
    assert_eq!(stops(&fleet)[0][3], 4);
}

/// The channel does not take the note. Rejects an end without it, since no later call would write it.
#[test]
fn a_trial_whose_note_is_not_taken_stays_until_it_is() {
    let fleet = one_behind_the_other(3);
    let records = fleet.host.dir.join("channel/tool/releases");
    let mode = |mode: u32| fs::set_permissions(&records, Permissions::from_mode(mode)).unwrap();
    mode(0o555);
    let out = fleet.call("advance", &[]);
    mode(0o755);
    let said = text(&out.stderr);
    let word = "tool release 2: its trial does not end now, and the next `advance` looks again: ";
    assert!(
        out.status.code() == Some(1) && said.contains(word),
        "{out:?}"
    );
    assert!(!text(&out.stdout).contains(ENDS), "{out:?}");
    assert_eq!((fleet.tried(), fleet.from(2)), (vec![2, 3], String::new()));
    assert!(fleet.advance().contains(ENDS));
    assert_eq!(
        (fleet.tried(), fleet.from(2)),
        (vec![3], format!("{BEHIND}3"))
    );
}

/// Calls of `ship` that were cut off ahead of the head left records between the two releases, and one of these does not read. Rejects a `stop` that asks the last
/// one alone, one that ends at a broken one, and one that asks each of them: a `stop` is not to wait for many reads.
#[test]
fn a_stop_looks_for_the_ended_release_behind_numbers_that_no_head_names() {
    for (between, beside) in [(7, json!(2)), (8, Value::Null)] {
        let fleet = one_behind_the_other(2);
        let record = |n: u64| format!("channel/tool/releases/{n}.json");
        let mut left = body(&fleet.host.dir.join(record(2)));
        for n in 3..3 + between {
            left["release"]["generation"] = n.into();
            sign_at(&fleet.host, &record(n), &left);
        }
        let last = 3 + between;
        fleet.ship(last as u32, "h1 / *");
        fleet.pass(1);
        assert!(fleet.advance().contains(ENDS));
        assert_eq!(fleet.tried(), [last]);
        fs::write(fleet.host.dir.join(record(5)), "{").unwrap();
        fleet.publish("stop", &["tool", "it loses rows"]);
        assert_eq!(fleet.row("channel", "tool")["back"]["beside"], beside);
    }
}

/// The campaign changed `b` while it ran release 2, and no report shows that by the time when the trial of release 2 ends: the last one is from ahead of the look
/// that found it, or the change came with release 3, which names no revision, and release 4 is in use now. The host keeps both trees of the ended trial by its
/// own record, and the `stop` of the last release takes the change along to release 1. Where release 2 had another text in `b` than release 1, the campaign stays
/// and the file is named. Rejects an end that takes one of these trees from the host, a way back that loses the change, and an end while the report has the
/// revision of release 2 as the one ahead of release 3, or while the store of the host is one that loses the change.
#[test]
fn a_change_that_no_report_shows_outlives_the_end_of_its_trial_and_a_stop_of_the_later_one() {
    for (way, second) in ["open", "joined", "taken in", "one more"]
        .into_iter()
        .flat_map(|way| [(way, "1"), (way, "2")])
    {
        let whole = Whole::new();
        turn_on(&whole.host);
        whole.host.config(0, 0);
        let ship = |a: &str, b: &str| {
            let files = [("LEAD.md", "read this\n"), ("ops/tick", TICK)];
            whole.ship_on(&[&files[..], &[("a", a), ("b", b)]].concat(), &[]);
            whole.host.pass();
        };
        ship("1", "1");
        whole.publish(&["sign", "camp"]);
        ship("2", second);
        fs::write(whole.at("b"), "mine").unwrap();
        if way != "open" {
            whole.revise();
            whole.host.pass();
        }
        let taken = ["taken in", "one more"].contains(&way);
        ship("3", if taken { "mine" } else { second });
        let report = whole.host.dir.join("channel/hosts/made-host.json");
        if !taken {
            assert!(!whole.publish(&["advance"]).contains("ends its"));
        }
        change(&report, |report| {
            report["directories"][0]["changed"] = json!([]);
            report["directories"][0]["generation"] = 3000.into();
        });
        let keeps = |all: &[u64]| {
            let said = whole.publish(&["advance"]);
            assert_eq!(whole.staged(), all, "{way}: {said}");
        };
        let mut all = vec![2, 3];
        if way != "open" {
            // The revision that it had ahead of release 3 is in the report. Behind one more release it is there no more.
            assert_eq!(json_at(&report)["campaigns"][0]["previous"], 2001);
            keeps(&all);
            if way == "one more" {
                ship("4", "mine");
                all.push(4);
                assert_eq!(json_at(&report)["campaigns"][0]["previous"], 3000);
            } else {
                change(&report, |report| {
                    report["campaigns"][0]["previous"] = 2000.into();
                });
            }
        }
        let last = all.last().unwrap().to_string();
        // An earlier store would lose the change, or stay with release 3 for it.
        let now = json_at(&report)["version"].clone();
        change(&report, |report| report["version"] = "0.3.298".into());
        keeps(&all);
        change(&report, |report| report["version"] = now.clone());
        let said = whole.publish(&["advance"]);
        assert!(
            said.contains("camp release 2 ends its trial"),
            "{way}: {said}"
        );
        (0..2).for_each(|_| drop(whole.host.pass()));
        let tried = json_at(&whole.host.dir.join("store/state.json"))["tried"]["whole/camp"].take();
        let trees = tried["2"].as_array().unwrap();
        for tree in trees {
            let tree = tree.as_str().unwrap();
            let place = whole.host.dir.join("store/store/whole.camp/registry/camp");
            assert!(place.join(tree).exists(), "{way}: {tree}");
        }
        assert_eq!(trees[0] != trees[1], way != "open");
        whole.publish(&["stop", "camp", &last, "it loses rows"]);
        whole.host.pass();
        let said = whole.host.pass();
        let first = if second == "1" { "1" } else { &last };
        let has = [whole.read("a"), whole.read("b")];
        assert_eq!(has, [first, "mine"], "{way}, {second}: {said}");
        assert_eq!(said.contains("both changed b"), second == "2", "{said}");
    }
}
