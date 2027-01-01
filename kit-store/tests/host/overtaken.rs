//! A trial ends by itself once each host of its stage has a later release on trial in use, and stays for as long as a host or a `stop` can need it.

use super::*;

const ENDS: &str = "tool release 2 ends its trial: release ";
const BEHIND: &str = "Its trial ended, since each of its hosts ran release ";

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

/// Release 1 stands at five hosts. Each release up to LAST came to h1 while the one ahead of it was in use there.
fn one_behind_the_other(last: u32) -> Fleet {
    let fleet = Fleet::new();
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
    let keys = fleet.host.dir.clone();
    let heads = || {
        let all = fs::read_dir(&keys).unwrap().flatten();
        let all = all.map(|file| file.path());
        let all = all.filter(|file| file.to_string_lossy().contains("/key.head"));
        all.map(|file| (fs::read(&file).unwrap(), file))
            .collect::<Vec<_>>()
    };
    let before = heads();
    let stays = |what: &str, left: &[u64], change: &dyn Fn()| {
        change();
        let out = fleet.call("advance", &[]);
        let said = text(&out.stdout) + &text(&out.stderr);
        assert_eq!(fleet.tried(), left, "{what}: {said}");
        assert!(!said.contains(ENDS), "{what}: {said}");
        fleet.copy("kept", "channel");
        heads()
            .iter()
            .for_each(|(_, file)| fs::remove_file(file).unwrap());
        before
            .iter()
            .for_each(|(text, file)| fs::write(file, text).unwrap());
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
    let other = "/release/contract";
    stays("another contract", &two, &record(1, other, "v0".into()));
    stays("no tree of what stands", &two, &|| {
        fs::remove_file(fleet.host.archive("tool", 1)).unwrap();
    });
    // With none of these words it ends.
    assert!(fleet.advance().contains(ENDS));
    assert_eq!(fleet.tried(), [3]);
}

/// Each host with the kit is one of the stage at `*`. Rejects an end that goes by some of them, or by a later release that is not for all of them.
#[test]
fn a_trial_at_every_host_ends_once_each_of_them_has_the_later_one_in_use() {
    let fleet = Fleet::new();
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

/// The hosts of release 2 have two later ones in use, one each. Rejects an end by a release that one of them may not take.
#[test]
fn a_trial_stays_where_no_later_release_is_for_each_of_its_hosts() {
    let fleet = Fleet::new();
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

/// The campaign has release 2 in use while release 3 waits for its go. Behind the go release 2 ends, and a stop of release 3 brings back the files that a stop of
/// both would bring back. Rejects an end while the campaign runs release 2.
#[test]
fn a_campaign_that_has_not_let_the_later_release_in_keeps_the_trial_of_the_earlier_one() {
    let mut left = Vec::new();
    for by_hand in [true, false] {
        let (whole, go) = on_trial_by_a_go();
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

/// The same in a bucket, by the starts of `aws`. Rejects an end whose note the bucket does not take, and a call that reads more than a few records for it.
#[test]
fn the_end_of_a_trial_in_a_bucket_takes_five_calls_and_a_stop_behind_it_one() {
    let costs = [false, true].map(|ends| {
        let (fleet, file) = cost::grown(1, 1);
        let key = fleet.host.path("key");
        let call = |words: &[&str]| {
            let (out, calls) = cost::counted(&fleet, words);
            assert!(out.status.success(), "{words:?}: {out:?}");
            (text(&out.stdout), calls)
        };
        for name in ["two", "three"] {
            let tree = fleet.tool(name);
            call(&["ship", &file, &key, "tool", "v1", &tree, "says"]);
        }
        let channel = fleet.host.dir.join("s3/made/channel");
        // The three campaigns of the host have release 3 in use, or none has.
        change(&channel.join("hosts/h1.json"), |report| {
            let trial = |n: u64| {
                let since = (n == 3 && ends).then(|| ago(1).trim().to_owned());
                json!({"kit": "tool", "release": n, "verdict": "waits", "why": "a made wait",
                    "kind": "time", "begun": ago(1).trim(), "at": ago(0).trim(), "since": since})
            };
            (report["at"], report["head"]) = (ago(1).trim().into(), 1.into());
            report["faults"] = json!({});
            report["trials"] = [2, 2, 2, 3, 3, 3].map(trial).to_vec().into();
        });
        let (said, advance) = call(&["advance", &file, &key]);
        let row = &body(&channel.join("head.json"))["kits"]["tool"];
        assert_eq!(
            on_trial(row),
            if ends { vec![3] } else { vec![2, 3] },
            "{said}"
        );
        let from = body(&channel.join("tool/releases/2.json"))["from"].clone();
        let noted = from.as_str().unwrap().ends_with(&format!("{BEHIND}3"));
        assert_eq!(noted, ends, "{from}");
        let (_, stop) = call(&["stop", &file, &key, "tool", "3", "a doubt"]);
        let head = body(&channel.join("head.json"));
        assert_eq!(head["kits"]["tool"]["back"]["beside"], 2);
        [advance, stop]
    });
    let [[idle, by_row], [ends, by_record]] = costs;
    assert_eq!([ends - idle, by_record - by_row], [5, 1], "{costs:?}");
}
