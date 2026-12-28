//! A host that gives a check too little of its time holds up no sound release elsewhere.

use super::*;

/// Five hosts, of which h1 and h2 have a check that stands still for as long as the file `stuck-N` is there.
pub fn slow_hosts() -> Fleet {
    let fleet = Fleet::new();
    for n in [1, 2] {
        let dir = fleet.host.dir.display();
        script(
            &fleet.host.dir.join(format!("says-{n}")),
            &format!("[ ! -e {dir}/stuck-{n} ] || sleep 30\nexec {dir}/says"),
        );
        renewed(&fleet, n);
    }
    fleet.round();
    fleet
}

/// Sets the join of host N up again, so its next pass tries at once what failed there.
fn renewed(fleet: &Fleet, n: u32) {
    let file = fleet.host.dir.join(format!("c{n}.json"));
    change(&file, |join| {
        join["checks"] = json!({"says": format!("says-{n}")});
        // Each call gives the join another form.
        join["check_seconds"] = (join["check_seconds"].as_u64().unwrap_or(0) + 1).into();
    });
    let out = fleet.on(n, &["join", file.to_str().unwrap()]);
    assert!(out.status.success(), "{out:?}");
}

pub fn stuck(fleet: &Fleet, n: u32) -> PathBuf {
    let file = fleet.host.dir.join(format!("stuck-{n}"));
    fs::write(&file, "").unwrap();
    file
}

fn trial(fleet: &Fleet, n: u32, channel: &str) -> Value {
    let report = json_at(&fleet.host.dir.join(format!("{channel}/hosts/h{n}.json")));
    let trials = report["trials"].as_array().unwrap();
    let last = trials.iter().max_by_key(|trial| trial["release"].as_u64());
    last.unwrap().clone()
}

/// Release 2 is good at h1 and on trial at every host.
fn everywhere(fleet: &Fleet) {
    fleet.ship(2, "h1 / *");
    fleet.pass(1);
    fleet.work(1, 5);
    fleet.pass(1);
    let said = fleet.advance();
    assert!(said.contains("release 2 goes on to *"), "{said}");
}

/// Rejects a host that stops a release for every host as its checks run out of time once, and one that waits for its next try as behind a
/// true failure.
#[test]
fn checks_that_run_out_of_time_once_are_tried_again_in_the_next_pass() {
    let fleet = slow_hosts();
    everywhere(&fleet);
    let file = stuck(&fleet, 2);
    let said = fleet.pass(2);
    assert!(
        said.contains("its checks ran out of time and are tried once more"),
        "{said}"
    );
    assert_eq!(trial(&fleet, 2, "channel")["verdict"], "waits");
    let said = fleet.advance();
    assert!(!said.contains("is stopped"), "{said}");
    fs::remove_file(file).unwrap();
    fleet.round();
    assert_eq!(fleet.runs(), [2, 2, 2, 2, 2]);
}

/// H2 runs out of time twice, and each other host runs release 2 well.
fn two_times_slow() -> (Fleet, PathBuf) {
    let fleet = slow_hosts();
    everywhere(&fleet);
    let file = stuck(&fleet, 2);
    for _ in 0..2 {
        fleet.pass(2);
    }

    for n in [1, 3, 4, 5] {
        fleet.pass(n);
        fleet.work(n, 5);
        fleet.pass(n);
    }
    assert_eq!(fleet.runs(), [2, 1, 2, 2, 2]);
    (fleet, file)
}

/// Rejects a publisher that takes a release back everywhere since one slow host could not check it, one that waits for that host without
/// end, and one that says nothing on it. Also rejects a host that never takes the release behind such a word.
#[test]
fn a_host_whose_checks_run_out_of_time_twice_holds_up_only_itself() {
    let (fleet, file) = two_times_slow();
    assert_eq!(trial(&fleet, 2, "channel")["verdict"], "slow");
    // One that says nothing yet can still have a true failure.
    let last = fleet.host.dir.join("channel/hosts/h5.json");
    let whole = fs::read(&last).unwrap();
    change(&last, |report| report["trials"] = json!([]));
    let said = fleet.advance();
    assert!(!said.contains("goes on without"), "{said}");
    fs::write(&last, whole).unwrap();
    let said = fleet.advance();
    assert!(
        said.contains("release 2 goes on without h2: its checks ran out of time 2 times in a row"),
        "{said}"
    );
    assert!(said.contains("release 2 stands"), "{said}");
    fs::remove_file(file).unwrap();
    renewed(&fleet, 2);
    fleet.round();
    assert_eq!(fleet.runs(), [2, 2, 2, 2, 2]);
}

/// Puts the failure WHY into the report of h2, as a store of VERSION writes it: the trial has its last 400 signs in one line.
fn failure_of(fleet: &Fleet, version: &str, why: &str) {
    change(&fleet.host.dir.join("channel/hosts/h2.json"), |report| {
        report["version"] = version.into();
        report["campaigns"][0]["failure"]["why"] = why.into();
        let long = why.chars().count().saturating_sub(400);
        let last = why.chars().skip(long).collect::<String>();
        let trials = report["trials"].as_array_mut().unwrap();
        let trial = trials.iter_mut().max_by_key(|t| t["release"].as_u64());
        let trial = trial.unwrap();
        trial["verdict"] = "failed".into();
        trial["why"] = last.replace('\n', " | ").into();
    });
}

/// The first release with this rule is itself checked by stores that call the first such end a failure. Rejects a publisher that takes
/// their word for one on the release, also where a long output leaves only its end in the trial.
#[test]
fn the_word_of_an_earlier_store_on_a_check_out_of_time_holds_up_only_its_host() {
    let past =
        "kit exercise failed: the verifier ran past its limit of 45.0 seconds and was stopped";
    let long = format!("{past}; its last output:\n{}", "one more case\n".repeat(60));
    for why in [past, &long] {
        let (fleet, _) = two_times_slow();
        failure_of(&fleet, "0.3.19", why);
        let said = fleet.advance();
        assert!(said.contains("release 2 goes on without h2: "), "{said}");
        assert!(!said.contains("is stopped"), "{said}");
    }
    // The host went on to a later store, which passed the checks since and keeps the trial.
    let (fleet, _) = two_times_slow();
    failure_of(&fleet, "0.3.20", past);
    change(&fleet.host.dir.join("channel/hosts/h2.json"), |report| {
        report["campaigns"][0]["failure"] = Value::Null;
    });
    let said = fleet.advance();
    assert!(said.contains("release 2 goes on without h2: "), "{said}");
    assert!(!said.contains("is stopped"), "{said}");
}

/// Rejects a publisher that takes a failed check for a slow one since its output speaks of a limit.
#[test]
fn a_failed_check_that_prints_the_words_of_a_limit_stops_the_release() {
    let past = "the verifier ran past its limit of 45.0 seconds and was stopped";
    let quoted = format!(
        "kit exercise failed: the verifier ended with exit status: 1; its last output:\n{past}"
    );
    let long = format!("{quoted}\n{}", "one more case\n".repeat(60));
    for (version, why) in [
        ("0.3.19", &quoted),
        ("0.3.19", &long),
        ("0.3.20", &quoted),
        ("0.3.20", &long),
    ] {
        let (fleet, _) = two_times_slow();
        failure_of(&fleet, version, why);
        let said = fleet.advance();
        assert!(
            said.contains("release 2 is stopped: h2: "),
            "{version}: {said}"
        );
    }
}

/// Two campaigns of one host check the release, and both outputs end alike. Rejects a publisher that finds the slow one first and takes the
/// true failure of the other for its word.
#[test]
fn a_failure_whose_words_also_fit_a_slow_campaign_stops_the_release() {
    let end = "one more case\n".repeat(60);
    let slow = format!("kit exercise failed: the verifier ran past its limit of 45.0 seconds and was stopped; its last output:\n{end}");
    let failed = format!(
        "kit exercise failed: the verifier ended with exit status: 1; its last output:\n{end}"
    );
    let (fleet, _) = two_times_slow();
    failure_of(&fleet, "0.3.19", &slow);
    change(&fleet.host.dir.join("channel/hosts/h2.json"), |report| {
        let rows = report["campaigns"].as_array_mut().unwrap();
        let mut other = rows[0].clone();
        other["subscription"]["campaign"] = "other".into();
        other["failure"]["why"] = failed.as_str().into();
        rows.push(other);
    });
    let said = fleet.advance();
    assert!(said.contains("release 2 is stopped: h2: "), "{said}");
    // A short reason of one that leaves no row is whole, and the output of the slow one can have the same words.
    let (fleet, _) = two_times_slow();
    failure_of(&fleet, "0.3.19", "exit status: 1: ");
    let quotes = format!("{slow}exit status: 1: \n");
    change(&fleet.host.dir.join("channel/hosts/h2.json"), |report| {
        report["campaigns"][0]["failure"]["why"] = quotes.as_str().into();
        report["campaigns"].as_array_mut().unwrap().truncate(1);
    });
    let said = fleet.advance();
    assert!(said.contains("release 2 is stopped: h2: "), "{said}");
}

/// Rejects a publisher that passes over a host with a slow campaign while another campaign there is unknown or has yet to say its word, and
/// one that takes the word of a slow host from an old report.
#[test]
fn a_slow_host_counts_as_one_only_where_its_report_is_fresh_and_whole() {
    let (fleet, _) = two_times_slow();
    let file = fleet.host.dir.join("channel/hosts/h2.json");
    let whole = fs::read(&file).unwrap();
    type Change = fn(&mut Value);
    let cases: [(&str, Change); 3] = [
        ("the record of a join does not read", |report| {
            report["faults"]["joins"] = json!(["2026-12-27T10:00:00.000Z", "cut"]);
        }),
        ("no report since", |report| {
            report["at"] = "2026-12-27T10:00:00.000Z".into();
        }),
        ("its files wait", |report| {
            let trials = report["trials"].as_array_mut().unwrap();
            let last = trials.iter().max_by_key(|trial| trial["release"].as_u64());
            let mut other = last.unwrap().clone();
            other["verdict"] = "waits".into();
            other["why"] = "its files wait: a set is at work".into();
            trials.push(other);
        }),
    ];
    for (why, form) in cases {
        change(&file, form);
        let said = fleet.advance();
        assert!(!said.contains("goes on without"), "{why}: {said}");
        assert!(!said.contains("is stopped"), "{why}: {said}");
        assert!(said.contains(why), "{why}: {said}");
        fs::write(&file, &whole).unwrap();
    }
    let said = fleet.advance();
    assert!(said.contains("release 2 goes on without h2: "), "{said}");
}

/// Two campaigns of one host have the kit. Rejects a publisher that hears the slow one and passes over the failure of the other.
#[test]
fn a_true_failure_beside_a_slow_campaign_of_the_same_host_stops_the_release() {
    let (fleet, _) = two_times_slow();
    change(&fleet.host.dir.join("channel/hosts/h2.json"), |report| {
        let trials = report["trials"].as_array_mut().unwrap();
        let mut other = trials
            .iter()
            .max_by_key(|trial| trial["release"].as_u64())
            .unwrap()
            .clone();
        other["campaign"] = "other".into();
        other["verdict"] = "failed".into();
        other["why"] = "a job ended with a wrong answer".into();
        trials.push(other);
    });
    let said = fleet.advance();
    assert!(
        said.contains("release 2 is stopped: h2: a job ended with a wrong answer"),
        "{said}"
    );
}

/// The unit of a pass ends it after twenty minutes, and a host with many campaigns can need more. Rejects a host whose passes were cut three
/// times and that calls this a failure of the release.
#[test]
fn a_host_whose_passes_are_cut_in_the_checks_holds_up_only_itself() {
    let fleet = slow_hosts();
    everywhere(&fleet);
    let file = stuck(&fleet, 2);
    for n in 1..=3 {
        let mut pass = fleet.host.command();
        pass.args([
            "--no-units",
            "--top",
            &fleet.host.path("store-2"),
            "--host",
            "h2",
            "pass",
        ]);
        let mut pass = pass.stderr(Stdio::null()).spawn().unwrap();
        let begun = || {
            let status = fleet.on(2, &["status", "--json"]);
            let status: Value = serde_json::from_slice(&status.stdout).unwrap_or_default();
            status["campaigns"][0]["failure"]["attempts"].as_u64() >= Some(n)
        };
        for _ in 0..400 {
            if begun() {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        assert!(begun(), "pass {n}");
        pass.kill().unwrap();
        pass.wait().unwrap();
    }
    fs::remove_file(file).unwrap();
    fleet.pass(2);
    let last = trial(&fleet, 2, "channel");
    assert_eq!(last["verdict"], "slow", "{last}");
    for n in [1, 3, 4, 5] {
        fleet.pass(n);
        fleet.work(n, 5);
        fleet.pass(n);
    }
    let said = fleet.advance();
    assert!(
        said.contains("release 2 goes on without h2: its checks were cut 3 times"),
        "{said}"
    );
    assert!(!said.contains("is stopped"), "{said}");
}

/// Two channels have the release on trial, and an advance ends it in one of them alone. Rejects a publisher that then counts the hosts of the
/// other channel by themselves and stops there what the hosts of both had passed.
#[test]
fn a_release_that_stands_in_one_channel_is_not_stopped_in_the_other_by_its_slow_hosts() {
    let fleet = Fleet { host: Host::bare() };
    let host = &fleet.host;
    let mut other = json_at(&host.dir.join("channel.json"));
    fs::create_dir(host.dir.join("other")).unwrap();
    other["source"] = host.path("other").into();
    fs::write(host.dir.join("other.json"), other.to_string()).unwrap();
    let both = format!("{},{}", host.path("channel.json"), host.path("other.json"));
    let publish = |word: &str, more: &[&str]| {
        host.ok(&[&[word, &both, &host.path("key")][..], more].concat())
    };
    let tree = |n: u32| {
        script(
            &host.dir.join(format!("both-{n}/bin/tool")),
            &format!("echo release {n}"),
        );
        host.path(&format!("both-{n}"))
    };
    for n in 1..=5 {
        fleet.add(n, if n < 3 { "channel.json" } else { "other.json" });
    }
    let dir = host.dir.display();
    for n in [4, 5] {
        script(
            &host.dir.join(format!("says-{n}")),
            &format!("[ ! -e {dir}/stuck-{n} ] || sleep 30\nexec {dir}/says"),
        );
        renewed(&fleet, n);
    }
    publish(
        "ship",
        &["tool", "v1", &tree(1), "says", "--urgent", "a rush"],
    );
    fleet.round();
    publish("sign", &["tool"]);
    publish(
        "ship",
        &[
            "tool",
            "v1",
            &tree(2),
            "says",
            "--urgent",
            "a rush",
            "--uses",
            "1",
        ],
    );
    for n in [4, 5] {
        stuck(&fleet, n);
        fleet.pass(n);
        fleet.pass(n);
        assert_eq!(trial(&fleet, n, "other")["verdict"], "slow");
    }
    for n in 1..=3 {
        fleet.pass(n);
        fleet.work(n, 1);
        fleet.pass(n);
    }
    let one = |word: &str, more: &[&str]| {
        host.ok(&[
            &[word, &host.path("other.json"), &host.path("key")][..],
            more,
        ]
        .concat())
    };
    one("freeze", &["a bad hour"]);
    let said = publish("advance", &[]);
    assert_eq!(said.matches("release 2 stands").count(), 1, "{said}");
    fleet.pass(1);
    fleet.pass(2);
    one("lift", &[]);
    let said = publish("advance", &[]);
    assert!(!said.contains("is stopped"), "{said}");
    assert!(said.contains("release 2 stands"), "{said}");
}

/// Rejects a publisher that sends a release on which no host could check in time.
#[test]
fn a_release_that_runs_out_of_time_at_the_first_host_is_stopped() {
    let fleet = slow_hosts();
    fleet.ship(2, "h1 / *");
    stuck(&fleet, 1);
    fleet.pass(1);
    let said = fleet.advance();
    assert!(!said.contains("is stopped"), "{said}");
    fleet.pass(1);
    let said = fleet.advance();
    assert!(
        said.contains("release 2 is stopped: h1: its checks ran out of time 2 times"),
        "{said}"
    );
    fleet.round();
    assert_eq!(fleet.runs(), [1, 1, 1, 1, 1]);
}
