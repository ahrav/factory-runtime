//! A campaign says to the store in a file of its own that nothing is laid now, that a release does harm, or that one may be laid.

use super::*;
use std::time::{Duration, SystemTime};

const LEAD: (&str, &str) = ("LEAD.md", "read this\n");
const TICK_1: (&str, &str) = ("ops/tick", "echo own tick");

/// Release 1 is laid, with `a` and `b`. The host has the link to the campaigns' own directories.
pub fn spoken() -> Whole {
    let whole = Whole::new();
    let said = whole.host.dir.join("said");
    directory(said.join("whole")).unwrap();
    for dir in [&said, &said.join("whole")] {
        fs::set_permissions(dir, Permissions::from_mode(0o755)).unwrap();
    }
    std::os::unix::fs::symlink(&said, whole.host.dir.join("store/words")).unwrap();
    whole.ship(&[LEAD, TICK_1, ("a", "1"), ("b", "1"), ("sub/c", "1")]);
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    whole
}

/// The time of the text at PATH as the store writes it.
fn stamp(path: &Path) -> String {
    let at = Command::new("date")
        .args(["-u", "+%FT%T.%3NZ", "-r"])
        .arg(path)
        .output();
    text(&at.unwrap().stdout)
}

impl Whole {
    /// Writes the campaign's file NAME, as old as AGO seconds. The store has seen one since then that is not new.
    pub fn say(&self, name: &str, body: &str, ago: u64) -> PathBuf {
        let path = self.puts(name, body, ago);
        let state = self.host.dir.join("store/state.json");
        if ago > 0 {
            let at = json!(stamp(&path));
            let node = std::os::unix::fs::MetadataExt::ino(&fs::metadata(&path).unwrap());
            let sight = json!({"wrote": at, "put": at, "node": node, "bytes": body.len()});
            change(&state, |state| {
                state["holds_seen"][format!("whole/{name}")] = sight.clone()
            });
        }
        path
    }

    /// Lays a file whose text is AGO seconds old in this moment, as `mv` and `cp -p` do.
    pub fn puts(&self, name: &str, body: &str, ago: u64) -> PathBuf {
        let path = self.host.dir.join("said/whole").join(name);
        fs::write(&path, body).unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o644)).unwrap();
        let file = fs::File::options().append(true).open(&path).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(ago))
            .unwrap();
        path
    }

    /// Ships a release with this text in `a` and the others as release 1 has them.
    pub fn next(&self, a: &str) {
        self.ship(&[LEAD, TICK_1, ("a", a), ("b", "1"), ("sub/c", "1")]);
    }

    fn words(&self) -> Value {
        json_at(&self.host.dir.join("channel/hosts/made-host.json"))["words"].clone()
    }
}

/// Rejects a store that asks a test of its own ahead of the campaign's word, one that calls the wait a fault, one where a line for
/// another release or another kit ends the hold, and one where an older line does.
#[test]
fn a_hold_of_the_campaign_stops_each_lay_until_its_own_later_word() {
    let whole = spoken();
    whole.test("ready", "echo asked >> ../asked");
    whole.renew(&[("ready", "ready".into())]);
    let old = whole.say("KIT-STORE-REST-of-yesterday.md", "rest: camp 2\n", 900);
    for (n, name) in [
        "KIT-STORE-HOLD",
        "KIT-STORE-AT-ONCE-hold-it-now-a-landing-is-at-work.md",
    ]
    .into_iter()
    .enumerate()
    {
        let hold = whole.say(name, "", 600);
        if n == 0 {
            whole.next("2");
        }
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "1");
        assert!(
            said.contains("keeps the campaign's word: KIT-STORE-"),
            "{said}"
        );
        assert!(
            said.contains(&format!("whole: its file {name} of 20")),
            "{said}"
        );
        assert_eq!(whole.words()[0]["file"], name);
        assert_eq!(whole.words()[0]["harm"], false);
        fs::remove_file(hold).unwrap();
        // The next word stands before a pass comes.
        whole.say("KIT-STORE-HOLD-between", "", 600);
        whole.host.pass();
    }
    assert!(!whole.host.dir.join("asked").exists());
    fs::remove_file(old).unwrap();
    // A wait of more than a day by the campaign's own word is no fault.
    change(&whole.host.dir.join("store/lays/whole.camp.json"), |held| {
        held["refusal"]["since"] = ago(26 * 60).into();
    });
    assert!(!whole.host.pass().contains("fault since"));
    for body in [
        "rest: camp 3\n",
        "rest: other 2\n",
        "rest: camp\n",
        "a rest: camp 2\n",
    ] {
        whole.say("KIT-STORE-REST-now.md", body, 60);
        whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{body}");
    }
    let closed = whole.say("KIT-STORE-REST-now.md", "rest: camp 2\n", 60);
    fs::set_permissions(&closed, Permissions::from_mode(0o600)).unwrap();
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    fs::set_permissions(&closed, Permissions::from_mode(0o644)).unwrap();
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    // The line was for release 2 alone.
    whole.next("3");
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    whole.say("KIT-STORE-FREE", "", 700);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    whole.say("KIT-STORE-FREE", "", 50);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    assert!(!said.contains("holds each lay"), "{said}");
    assert_eq!(whole.words()[0]["ended"], true);
}

/// The hold comes while `ready` runs, as it did at 14:06:16 on the day of the harm. Rejects a store that looks once.
#[test]
fn a_hold_that_comes_while_a_test_runs_stops_the_lay_too() {
    let whole = spoken();
    let hold = whole.host.path("said/whole/KIT-STORE-HOLD-late");
    whole.test("ready", &format!(": > {hold}"));
    whole.renew(&[("ready", "ready".into())]);
    whole.next("2");
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    assert!(said.contains("KIT-STORE-HOLD-late of 20"), "{said}");
}

const HOUR: u64 = 3600;

fn minute_after(file: &Path, seconds: u64) -> String {
    let wrote = file.metadata().unwrap().modified().unwrap();
    let at = wrote + Duration::from_secs(seconds);
    let at = at.duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs();
    let said = Command::new("date")
        .args(["-u", "-d", &format!("@{at}"), "+%FT%H:%MZ"])
        .output();
    text(&said.unwrap().stdout).trim().to_owned()
}

#[test]
fn a_hold_that_nobody_wrote_again_for_a_day_holds_no_lay() {
    let whole = spoken();
    for (n, name) in [
        "KIT-STORE-HOLD",
        "KIT-STORE-AT-ONCE-hold-a-doubt.md",
        "KIT-STORE-PAUSE",
        "KIT-STORE-FREE-not-yet",
        "KIT-STORE-TIMED-UNTIL-noon",
    ]
    .into_iter()
    .enumerate()
    {
        let release = (n + 2).to_string();
        let hold = whole.say(name, "", 25 * HOUR);
        whole.next(&release);
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), release, "{name}: {said}");
        let ended = "holds nothing, since its hour has passed";
        let its = format!("its file {name} of 20");
        let mut lines = said.lines();
        assert!(
            lines.any(|line| line.contains(&its) && line.contains(ended)),
            "{name}: {said}"
        );
        fs::remove_file(hold).unwrap();
    }
}

/// The text was written two days ago, in another place. Rejects a hold that has ended as it comes, one that a later pass or a change of its mode
/// renews, and one that lasts for good.
#[test]
fn a_hold_that_is_moved_to_its_place_counts_from_then() {
    let whole = spoken();
    whole.next("2");
    let hold = whole.puts(
        "KIT-STORE-HOLD-my-run.md",
        "my run reads these files\n",
        48 * HOUR,
    );
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1", "{said}");
    let end = |said: &str| {
        let line = said
            .lines()
            .find(|line| line.contains("holds each lay until "))
            .unwrap_or_else(|| panic!("{said}"));
        line.split("until ").nth(1).unwrap()[..16].to_owned()
    };
    let first = end(&said);
    // The pass that saw it first was ten hours ago.
    let state = whole.host.dir.join("store/state.json");
    let back = |hours: i64| {
        change(&state, |state| {
            state["holds_seen"]["whole/KIT-STORE-HOLD-my-run.md"]["put"] =
                ago(hours * 60).trim().into()
        });
    };
    back(10);
    fs::set_permissions(&hold, Permissions::from_mode(0o644)).unwrap();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1", "{said}");
    assert!(end(&said) < first, "{first}: {said}");
    // The only join of the campaign does not read for one pass. What is known of its files stays.
    let join = whole.host.dir.join("store/joins/whole.camp.json");
    let kept = fs::read(&join).unwrap();
    fs::write(&join, "{").unwrap();
    whole.host.top(&["pass"], 0);
    fs::write(&join, kept).unwrap();
    fs::set_permissions(&hold, Permissions::from_mode(0o644)).unwrap();
    let said = whole.host.pass();
    assert!(end(&said) < first, "{first}: {said}");
    // Neither do its words for one pass.
    let said = whole.host.dir.join("said/whole");
    let opens = |mode| fs::set_permissions(&said, Permissions::from_mode(mode)).unwrap();
    opens(0o000);
    let shut = whole.host.pass();
    opens(0o755);
    assert!(shut.contains("its words do not read"), "{shut}");
    fs::set_permissions(&hold, Permissions::from_mode(0o644)).unwrap();
    let said = whole.host.pass();
    assert!(end(&said) < first, "{first}: {said}");
    // The clock of the host was three days ahead as it saw the file.
    back(-72);
    let said = whole.host.pass();
    assert!(end(&said).as_str() <= &ago(-24 * 60 - 1)[..16], "{said}");
    back(25);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
    assert!(
        said.contains("holds nothing, since its hour has passed"),
        "{said}"
    );
    // Another file with a text of the same time takes the place of the ended one.
    let next = hold.with_file_name("next.md");
    assert!(Command::new("cp")
        .arg("-p")
        .args([&hold, &next])
        .status()
        .unwrap()
        .success());
    fs::rename(&next, &hold).unwrap();
    whole.next("4");
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
    assert_eq!(end(&said)[..13], first[..13]);
    // And so does another text that is copied into the ended file with its time.
    back(25);
    let next = whole.puts("next.md", "my run still reads these files\n", 48 * HOUR);
    let same = fs::File::options().append(true).open(&next).unwrap();
    same.set_modified(fs::metadata(&hold).unwrap().modified().unwrap())
        .unwrap();
    let copy = Command::new("cp").arg("-p").args([&next, &hold]).status();
    assert!(copy.unwrap().success());
    fs::remove_file(&next).unwrap();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
    // It is later than a file that lay there and ended the holds ahead of it, and one that comes behind it ends it.
    let away = whole.host.dir.join("away.md");
    fs::rename(&hold, &away).unwrap();
    let other = whole.puts("KIT-STORE-FREE-yesterday.md", "", 5 * HOUR);
    let rest = whole.puts("KIT-STORE-REST-4.md", "rest: camp 4\n", 5 * HOUR);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "4", "{said}");
    fs::rename(&away, &hold).unwrap();
    whole.next("5");
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "4", "{said}");
    // The build before this one noted no pass, and its moment of arrival tells the two apart.
    change(&state, |state| {
        let all = state["holds_seen"].as_object_mut().unwrap();
        for sight in all.values_mut() {
            drop(sight.as_object_mut().unwrap().remove("seen"));
        }
    });
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "4", "{said}");
    fs::remove_file(rest).unwrap();
    whole.puts("KIT-STORE-FREE-yesterday.md", "", 0);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "5", "{said}");
    fs::remove_file(other).unwrap();
    // The build before this one noted no such moment. A hold that had ended there stays ended.
    whole.puts("KIT-STORE-HOLD-my-run.md", "", 47 * HOUR);
    change(&state, |state| {
        drop(state.as_object_mut().unwrap().remove("holds_seen"))
    });
    whole.next("6");
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "6", "{said}");
}

#[test]
fn a_hold_says_until_when_it_stands_and_a_new_write_renews_it() {
    let whole = spoken();
    whole.next("2");
    for age in [23 * HOUR, 0] {
        let hold = whole.say("KIT-STORE-HOLD", "", age);
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{said}");
        let end = minute_after(&hold, 24 * HOUR);
        let renew =
            format!("until {end}, then it ends by itself; write the file again to renew it");
        let line = |start: &str| {
            let line = said.lines().find(|line| line.contains(start));
            line.unwrap_or_else(|| panic!("{start}: {said}"))
        };
        for line in [
            line("keeps the campaign's word"),
            line("whole: its file KIT-STORE-HOLD"),
        ] {
            assert!(line.contains(&renew), "{line}");
            assert!(line.contains("with a line `until: "), "{line}");
        }
        let until = whole.words()[0]["until"].as_str().unwrap().to_owned();
        assert_eq!(until[..16], end[..16], "{until}");
    }
}

#[test]
fn a_line_until_ends_a_hold_at_its_time_and_a_week_after_the_write_at_the_latest() {
    let whole = spoken();
    let day = 24 * HOUR;
    let long = format!("until: TIME\n{}", "-".repeat(70_000));
    for (n, (age, line, named, end)) in [
        (30 * HOUR, "until: TIME\n", 3 * day, 3 * day),
        (
            30 * HOUR,
            "A doubt.\n- **Until:** `TIME`\n",
            3 * day,
            3 * day,
        ),
        (HOUR, "`until: TIME`\n", 2 * HOUR, 2 * HOUR),
        (3 * HOUR, "until: TIME\n", 2 * HOUR, 2 * HOUR),
        (7 * day - HOUR, "until: TIME\n", 30 * day, 7 * day),
        (7 * day + HOUR, "until: TIME\n", 30 * day, 7 * day),
        (23 * HOUR, "until: the grade ends\n", 0, day),
        (25 * HOUR, "until: the grade ends\n", 0, day),
        (25 * HOUR, &long, 3 * day, day),
    ]
    .into_iter()
    .enumerate()
    {
        let hold = whole.say("KIT-STORE-HOLD", "", age);
        let line = line.replace("TIME", &minute_after(&hold, named));
        let hold = whole.say("KIT-STORE-HOLD", &line, age);
        let (before, release) = (whole.read("a"), (n + 2).to_string());
        whole.next(&release);
        let said = whole.host.pass();
        let case = format!("{n}: {}", &line[..line.len().min(60)]);
        let runs = if age < end { &before } else { &release };
        assert_eq!(&whole.read("a"), runs, "{case}: {said}");
        let until = format!("holds each lay until {},", minute_after(&hold, end));
        assert_eq!(said.contains(&until), age < end, "{case}: {said}");
    }
}

#[test]
fn an_owner_stop_and_a_harm_stand_without_an_hour() {
    let whole = spoken();
    whole.next("2");
    let ended = "has no hour, since the owner ended this campaign";
    for (name, mode, says) in [
        ("KIT-STORE-HOLD-owner-stop-20261228.md", 0o644, ended),
        (
            "KIT-STORE-HOLD-the-owner-stopped-this-campaign.md",
            0o600,
            ended,
        ),
        (
            "KIT-STORE-HARM",
            0o644,
            "holds each lay. It ends with a file",
        ),
    ] {
        let line = "until: 2026-12-01T00:00Z\n";
        let word = whole.say(name, line, 30 * 24 * HOUR);
        fs::set_permissions(&word, Permissions::from_mode(mode)).unwrap();
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{name}: {said}");
        assert!(said.contains(says), "{name}: {said}");
        fs::remove_file(word).unwrap();
    }
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
}

#[test]
fn a_closed_hold_ends_a_day_after_its_write_and_nobody_opens_it() {
    let whole = spoken();
    whole.next("2");
    for (age, runs) in [(23 * HOUR, "1"), (25 * HOUR, "2")] {
        let hold = whole.say("KIT-STORE-HOLD", "until: 2099-01-01T00:00Z\n", age);
        fs::set_permissions(&hold, Permissions::from_mode(0o600)).unwrap();
        let mut said = String::new();
        let opened = opened_in(&[&hold], || said = whole.host.pass());
        assert_eq!(whole.read("a"), runs, "{said}");
        assert!(scanned() || !opened, "the store opened it: {said}");
        let until = format!("holds each lay until {},", minute_after(&hold, 24 * HOUR));
        assert_eq!(said.contains(&until), runs == "1", "{said}");
    }
}

#[test]
fn a_hold_from_an_earlier_build_gets_a_day_from_the_first_pass_of_this_one() {
    let whole = spoken();
    let state = whole.host.dir.join("store/state.json");
    change(&state, |state| {
        let state = state.as_object_mut().unwrap();
        state.remove("holds_since").unwrap();
        state.remove("holds_seen").unwrap();
    });
    whole.next("2");
    // An earlier build read no line `until:` in such a file, so one that has passed ends no hold from that time.
    let hold = whole.say("KIT-STORE-HOLD", "", 34 * HOUR);
    let passed = format!("until: {}\n", minute_after(&hold, 2 * HOUR));
    let mut first = Value::Null;
    for body in ["", &passed] {
        whole.say("KIT-STORE-HOLD", body, 34 * HOUR);
        whole.host.pass();
        let since = json_at(&state)["holds_since"].clone();
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{body}: {said}");
        assert_eq!(json_at(&state)["holds_since"], since);
        assert!(first.is_null() || first == since);
        first = since;
    }
    change(&state, |state| {
        state["holds_since"] = ago(24 * 60 + 1).trim().into();
    });
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
}

/// Rejects a `ready` whose question `"$KIT_STORE" holds` is answered from the records of the usual place and not of the store that asks it.
#[test]
fn a_hold_that_ready_asks_for_gets_its_day_from_the_store_that_asks() {
    let whole = spoken();
    let run = whole.host.dir.join("run");
    directory(&run).unwrap();
    fs::set_permissions(&run, Permissions::from_mode(0o755)).unwrap();
    let hold = whole.say("hold-lay", "hold-lay: until I say so\n", 34 * HOUR);
    let place = run.join("hold-lay");
    fs::rename(hold, &place).unwrap();
    let asks = format!(
        "said=$(\"$KIT_STORE\" holds {}) || {{ echo \"$said\"; exit 1; }}",
        place.display()
    );
    whole.test("ready", &asks);
    let state = whole.host.dir.join("store/state.json");
    change(&state, |state| {
        let state = state.as_object_mut().unwrap();
        state.remove("holds_since").unwrap();
    });
    whole.next("2");
    for _ in 0..2 {
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{said}");
    }
    change(&state, |state| {
        state["holds_since"] = ago(24 * 60 + 1).trim().into();
    });
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
}

#[test]
fn a_hold_in_a_place_of_a_run_ends_as_one_of_the_campaign_does() {
    let whole = spoken();
    let run = whole.host.dir.join("run");
    directory(&run).unwrap();
    fs::set_permissions(&run, Permissions::from_mode(0o755)).unwrap();
    let holds = |name: &str, body: &str, mode: u32, age: u64| {
        let file = whole.say(name, body, age);
        fs::set_permissions(&file, Permissions::from_mode(mode)).unwrap();
        let place = run.join(name);
        fs::rename(&file, &place).unwrap();
        let end = minute_after(&place, 24 * HOUR);
        let mut out = None;
        let opened = opened_in(&[&place], || {
            let mut call = whole.host.command();
            out = Some(call.arg("holds").arg(&place).output().unwrap());
        });
        assert!(mode == 0o644 || scanned() || !opened, "{name} was opened");
        fs::remove_file(place).unwrap();
        let out = out.unwrap();
        let said = text(&out.stdout);
        let until = said.contains(&format!("holds each lay until {end}, then it ends"));
        (out.status.code().unwrap(), until, said)
    };
    for (name, body, mode) in [
        ("hold-lay", "hold-lay: until I say so\n", 0o644),
        ("KIT-STORE-HOLD", "", 0o644),
        ("record", "run 7\n", 0o600),
    ] {
        let (status, until, said) = holds(name, body, mode, 23 * HOUR);
        assert_eq!((status, until), (1, true), "{name}: {said}");
        let (status, _, said) = holds(name, body, mode, 25 * HOUR);
        assert_eq!(status, 0, "{name}: {said}");
    }
    for name in ["KIT-STORE-HOLD-owner-stop", "KIT-STORE-HARM"] {
        let (status, until, said) = holds(name, "", 0o600, 30 * 24 * HOUR);
        assert_eq!((status, until), (1, false), "{name}: {said}");
    }
    let units = whole.host.dir.join(".local/share/systemd");
    fs::create_dir_all(&units).unwrap();
    let store = whole.host.dir.join("store");
    std::os::unix::fs::symlink(&store, units.join("kit-store")).unwrap();
    assert_eq!(holds("record", "", 0o600, 25 * HOUR).0, 0);
    change(&store.join("state.json"), |state| {
        let state = state.as_object_mut().unwrap();
        state.remove("holds_since").unwrap();
    });
    assert_eq!(holds("record", "", 0o600, 25 * HOUR).0, 1);
}

/// The publisher stops release 2, and the campaign has asked for that. Rejects a store that holds this way back up by the campaign's own word
/// or by its pins.
#[test]
fn the_way_back_of_a_stop_passes_a_harm_and_the_pins() {
    for harm in [true, false] {
        let whole = spoken();
        whole.publish(&["sign", "camp"]);
        whole.next("2");
        whole.host.pass();
        assert_eq!(whole.read("a"), "2");
        if harm {
            whole.say("KIT-STORE-HARM", "", 60);
        }
        whole.say("KIT-STORE-PINS", "a\tthe look\tit ends\n", 60);
        whole.publish(&["stop", "camp", "2", "it does harm"]);
        whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{harm}");
    }
}

/// Rejects a store that lays a pinned file and sees what comes, one that holds up a release which leaves it alone, and one that lets a
/// release by where nothing says what is pinned.
#[test]
fn a_release_that_changes_a_pinned_file_waits_for_a_rest() {
    let whole = spoken();
    fs::write(
        whole.host.dir.join("pins.tsv"),
        "# path\tprogram\twhat\n./a\tthe look of the landing\tit ends at 12\nsub/\tthe review\n",
    )
    .unwrap();
    whole.renew(&[("pins", "pins.tsv".into())]);
    let ship = |a, b, c| whole.ship(&[LEAD, TICK_1, ("a", a), ("b", b), ("sub/c", c)]);
    ship("1", "2", "1");
    whole.host.pass();
    assert_eq!(whole.read("b"), "2");
    ship("3", "3", "1");
    let said = whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("b")], ["1", "2"]);
    assert!(
        said.contains(
            "a, by the look of the landing: it ends at 12. It waits for a line `rest: camp 3`"
        ),
        "{said}"
    );
    whole.say("KIT-STORE-REST", "**The rest:** none\n`rest: camp 3`\n", 0);
    whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("b")], ["3", "3"]);
    ship("3", "3", "4");
    let said = whole.host.pass();
    assert_eq!(whole.read("sub/c"), "1");
    assert!(
        said.contains("sub/c, by the review: it says nothing on another sum"),
        "{said}"
    );
    // The campaign's own list counts as the publisher's does.
    ship("3", "5", "1");
    let pins = whole.say(
        "KIT-STORE-PINS-camp.tsv",
        "b\tthe bench queue\tit stops\n",
        0,
    );
    let said = whole.host.pass();
    assert_eq!(whole.read("b"), "3");
    assert!(said.contains("b, by the bench queue: it stops"), "{said}");
    fs::set_permissions(&pins, Permissions::from_mode(0o600)).unwrap();
    let said = whole.host.pass();
    assert_eq!(whole.read("b"), "3");
    assert!(
        said.contains("KIT-STORE-PINS-camp.tsv: it is closed"),
        "{said}"
    );
    fs::remove_file(pins).unwrap();
    whole.host.pass();
    assert_eq!(whole.read("b"), "5");
}

/// Rejects a store that calls a list which follows from the other files unchanged since the release does not bring it.
#[test]
fn a_pinned_list_that_follows_from_the_others_holds_up_each_change() {
    let whole = spoken();
    script(&whole.host.dir.join("renew"), "exit 0");
    whole.say("KIT-STORE-PINS", "SUMS\tthe review\tit refuses\n", 0);
    whole.renew(&[("renewed", json!(["SUMS"])), ("renew", "renew".into())]);
    whole.next("2");
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    assert!(said.contains("SUMS, by the review: it refuses"), "{said}");
}

/// Rejects a store that lays where it cannot read whether the campaign holds it, and one where the word of a campaign without a `tree` does
/// not count.
#[test]
fn an_unread_word_and_the_word_of_a_campaign_with_programs_alone_hold_too() {
    let whole = spoken();
    let said = whole.host.dir.join("said/whole");
    fs::set_permissions(&said, Permissions::from_mode(0o000)).unwrap();
    whole.next("2");
    let out = whole.host.pass();
    fs::set_permissions(&said, Permissions::from_mode(0o755)).unwrap();
    assert_eq!(whole.read("a"), "1");
    assert!(
        out.contains("whole: its words do not read, so nothing is laid"),
        "{out}"
    );
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");

    let host = Host::new();
    directory(host.dir.join("said/made")).unwrap();
    std::os::unix::fs::symlink(host.dir.join("said"), host.dir.join("store/words")).unwrap();
    host.ship("echo release one");
    host.pass();
    assert!(host.start().contains("release one"));
    let hold = host.dir.join("said/made/KIT-STORE-HOLD");
    fs::write(&hold, "").unwrap();
    host.ship("echo release two");
    host.pass();
    assert!(host.start().contains("release one"));
    fs::remove_file(hold).unwrap();
    host.pass();
    assert!(host.start().contains("release two"));
}

/// The checks of a campaign that let no release drop a file of the one before it, as those of many campaigns do.
fn keeps(whole: &Whole) {
    let lays = whole.host.path("store/lays/whole.camp.json");
    script(
        &whole.host.dir.join("keeps"),
        &format!(
            "[ ! -f {lays} ] || jq -r '.files | keys[]' {lays} | while read -r f; do [ -f \"$TREE/$f\" ] || echo \"$f\"; done > lost\n\
             [ ! -s lost ] || {{ echo \"it leaves out $(cat lost)\"; exit 1; }}"
        ),
    );
    whole.renew(&[("checks", json!({"reads": "keeps"}))]);
}

const URGENT: [&str; 2] = ["--urgent", "a made reason"];

/// Three releases stand here, and the third one brings `d`.
pub fn three() -> Whole {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    keeps(&whole);
    whole.test("used", "echo 9");
    for a in ["2", "3"] {
        whole.whole_of(a, &URGENT);
        whole.host.pass();
        whole.publish(&["advance"]);
    }
    whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("d")], ["3", "3"]);
    whole
}

impl Whole {
    /// Ships a release with this text in `a`, and with `d` from the third one on.
    pub fn whole_of(&self, a: &str, words: &[&str]) {
        let mut files = vec![LEAD, TICK_1, ("a", a), ("b", "1"), ("sub/c", "1")];
        files.extend((a > "2").then_some(("d", "3")));
        self.ship_on(&files, words);
    }

    fn report(&self) -> Value {
        json_at(&self.host.dir.join("channel/hosts/made-host.json"))
    }
}

/// The day of the harm: release 3 has passed its trial, and the driver writes the name of the release that he wants back. Rejects a host that
/// waits for its publisher, a way back that the campaign's own check of a release refuses, one that takes release 3 again behind the end of
/// the word, and one that asks twice.
#[test]
fn a_harm_that_names_a_release_brings_it_back_in_the_same_pass() {
    let whole = three();
    let harm = whole.say(
        "KIT-STORE-HARM-release-3-stops-the-look.md",
        "Take it back.\n\nback: camp 2\n",
        5,
    );
    let said = whole.host.pass();
    assert_eq!(
        [whole.read("a"), whole.read("d")],
        ["2", "absent"],
        "{said}"
    );
    assert!(
        said.contains("this campaign alone goes back to release 2, by KIT-STORE-HARM-"),
        "{said}"
    );
    assert!(said.contains("camp holds release 2"), "{said}");
    let last = whole.report()["recalls"]["whole/camp"].clone();
    assert_eq!(
        [&last["from"], &last["of"], &last["to"]["generation"]],
        [3, 3, 2]
    );
    // The channel's word is the same for every other campaign.
    let head = body(&whole.host.dir.join("channel/head.json"));
    assert_eq!(head["kits"]["camp"]["stands"]["generation"], 3);
    // The word is done once, so a file with another line in it asks for the same.
    fs::write(&harm, "back: camp\nback: camp 2\n").unwrap();
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    whole.whole_of("4", &URGENT);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    assert!(
        said.contains("keeps the campaign's word: KIT-STORE-HARM-"),
        "{said}"
    );
    fs::remove_file(harm).unwrap();
    whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("d")], ["4", "3"]);
}

/// Rejects a host where the release that did harm comes back as soon as the campaign frees its lays.
#[test]
fn the_release_that_was_left_stays_away_behind_the_word() {
    let whole = three();
    let harm = whole.say("KIT-STORE-HARM", "back: camp\n", 5);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    fs::remove_file(harm).unwrap();
    for _ in 0..2 {
        whole.host.pass();
        assert_eq!(whole.read("a"), "2");
    }
}

/// Rejects a way back that loses the campaign's own revision of the former release or its change since the later one came, one that a
/// freeze stops, and one that goes to what ran last where the campaign names an earlier release.
#[test]
fn a_way_back_keeps_the_campaigns_own_changes() {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    keeps(&whole);
    whole.whole_of("2", &URGENT);
    whole.host.pass();
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    whole.host.pass();
    whole.whole_of("3", &URGENT);
    whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("b")], ["3", "mine"]);
    fs::write(whole.at("sub/c"), "mine too").unwrap();
    whole.revise();
    whole.host.pass();
    whole.publish(&["freeze", "a bad week"]);
    let said = whole
        .host
        .top(&["go-back", "whole", "camp", "it stops the look"], 0);
    assert!(
        said.contains("whole/camp goes back from release 3 to release 2"),
        "{said}"
    );
    let all = ["a", "b", "sub/c", "d"].map(|path| whole.read(path));
    assert_eq!(all, ["2", "mine", "mine too", "absent"], "{said}");
    let said = whole
        .host
        .top(&["go-back", "whole", "camp", "1", "further"], 0);
    let all = ["a", "b", "sub/c", "d"].map(|path| whole.read(path));
    assert_eq!(all, ["1", "mine", "mine too", "absent"], "{said}");
    for (word, why) in [
        (&["3", "x"][..], "release 3 is later than release 1"),
        (&["x"], "nothing ran here ahead of release 1"),
        (&["9", "x"], "release 9 is later"),
    ] {
        let said = whole
            .host
            .top(&[&["go-back", "whole", "camp"], word].concat(), 1);
        assert!(said.contains(why), "{said}");
    }
}

/// Rejects a harm of one campaign that leaves a release on trial for the others.
#[test]
fn a_release_on_trial_that_does_harm_fails_its_trial() {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    keeps(&whole);
    whole.whole_of("2", &[]);
    whole.whole_of("3", &[]);
    whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    whole.say("KIT-STORE-HARM", "back: camp 1\n", 5);
    whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("d")], ["1", "absent"]);
    let said = whole.publish(&["advance"]);
    assert!(said.contains("release 3 is stopped"), "{said}");
    let head = body(&whole.host.dir.join("channel/head.json"));
    let row = &head["kits"]["camp"];
    assert_eq!(
        [
            &row["stands"]["generation"],
            &row["staged"]["release"]["generation"]
        ],
        [1, 2]
    );
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
}

/// A word that nobody can act on is a fault, and the campaign keeps what it has. Rejects a host that is silent then.
#[test]
fn a_harm_that_names_no_release_of_the_kit_says_so() {
    let whole = three();
    for (line, why) in [
        ("back: camp 7\n", "release 7 is later than release 3"),
        ("back: camp 0\n", "the channel has no release 0"),
    ] {
        let harm = whole.say("KIT-STORE-HARM", line, 5);
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "3");
        assert!(
            said.contains(why) && said.contains("way back of whole/camp"),
            "{said}"
        );
        fs::remove_file(harm).unwrap();
        assert!(!whole.host.pass().contains("way back of whole/camp"));
    }
}

/// Rejects a hold that a check of ours comes ahead of, and a hold that lets the way back of the publisher's stop by.
#[test]
fn a_hold_stops_the_checks_and_the_way_back_of_a_stop() {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    script(&whole.host.dir.join("reads"), "echo asked >> ../../asked");
    whole.renew(&[("checks", json!({"reads": "reads"}))]);
    whole.next("2");
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    let asked = || {
        fs::read_to_string(whole.host.dir.join("store/asked"))
            .unwrap_or_default()
            .lines()
            .count()
    };
    let before = asked();
    assert!(before > 0);
    let hold = whole.say("KIT-STORE-HOLD", "", 5);
    whole.next("3");
    let said = whole.host.pass();
    assert_eq!((whole.read("a").as_str(), asked()), ("2", before), "{said}");
    assert!(
        said.contains("keeps the campaign's word: KIT-STORE-HOLD of 20"),
        "{said}"
    );
    for release in ["3", "2"] {
        whole.publish(&["stop", "camp", release, "it does harm"]);
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "2");
        assert!(!said.contains("This way back"), "{said}");
    }
    fs::remove_file(hold).unwrap();
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
}

/// Each of these is seen and then forgotten by a store that takes an error for an absent file, or a like name for the same one.
#[test]
fn no_like_word_frees_a_hold_and_no_unread_place_reads_as_none() {
    let whole = spoken();
    let said = whole.host.dir.join("said/whole");
    whole.say("KIT-STORE-hold.md", "", 60);
    whole.next("2");
    for (name, ago) in [
        ("KIT-STORE-FREEZE-now.md", 0),
        ("KIT-STORE-FREED", 0),
        ("KIT-STORE-RESTS", 0),
    ] {
        let word = whole.say(name, "rest: camp 2\n", ago);
        whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{name}");
        fs::remove_file(word).unwrap();
    }
    // A date to come frees nothing.
    let free = whole.say("KIT-STORE-FREE", "", 0);
    let file = fs::File::options().append(true).open(&free).unwrap();
    file.set_modified(SystemTime::now() + Duration::from_secs(3600))
        .unwrap();
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    fs::remove_file(free).unwrap();
    fs::set_permissions(&said, Permissions::from_mode(0o644)).unwrap();
    let out = whole.host.pass();
    fs::set_permissions(&said, Permissions::from_mode(0o755)).unwrap();
    assert_eq!(whole.read("a"), "1");
    assert!(out.contains("its words do not read"), "{out}");
    let away = whole.host.dir.join("away");
    fs::rename(whole.host.dir.join("said"), &away).unwrap();
    let out = whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    assert!(out.contains("it leads to no directory"), "{out}");
    fs::rename(&away, whole.host.dir.join("said")).unwrap();
    // A hold that came to its name behind the word that ends it, by an earlier date.
    fs::remove_file(said.join("KIT-STORE-hold.md")).unwrap();
    whole.say("KIT-STORE-FREE", "", 100);
    whole.say("KIT-STORE-HOLD", "", 200);
    let out = whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    assert!(
        out.contains("KIT-STORE-HOLD of 20")
            && out.contains("holds nothing, since KIT-STORE-FREE of 20"),
        "{out}"
    );
    fs::remove_dir_all(&said).unwrap();
    whole.host.pass();
    assert_eq!(whole.report()["mute"], json!(["whole"]));
}

/// Rejects a row of pins that pins nothing, and a directory of pins that lets a list by which follows from the others.
#[test]
fn a_row_of_pins_without_a_tab_holds_and_is_refused_at_the_join() {
    let whole = spoken();
    script(&whole.host.dir.join("renew"), "exit 0");
    whole.renew(&[("renewed", json!(["meta/SUMS"])), ("renew", "renew".into())]);
    let pins = whole.say("KIT-STORE-PINS", "a  the look  it ends\n", 0);
    whole.next("2");
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    assert!(
        said.contains("of pins wants a tab behind its path"),
        "{said}"
    );
    fs::write(&pins, "a  the look\tit ends\n").unwrap();
    assert!(whole
        .host
        .pass()
        .contains("of pins wants a tab behind its path"));
    fs::write(
        &pins,
        "in put.csv\tthe look\tit ends\nmeta/\tthe review\tit refuses\n",
    )
    .unwrap();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    assert!(
        said.contains("meta/SUMS, by the review: it refuses"),
        "{said}"
    );
    fs::write(whole.host.dir.join("pins.tsv"), "a the look\n").unwrap();
    change(&whole.host.dir.join("whole.json"), |join| {
        join["pins"] = "pins.tsv".into()
    });
    let said = whole.host.top(&["join", &whole.host.path("whole.json")], 1);
    assert!(
        said.contains("of pins wants a tab behind its path"),
        "{said}"
    );
}

/// Rejects a host where a stop of the publisher behind a way back counts for nothing: one of a later release, and one of the release that the
/// campaign went back to.
#[test]
fn a_stop_behind_a_way_back_still_counts() {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    whole.renew(&[("checks", json!({"reads": null}))]);
    for a in ["2", "3"] {
        whole.whole_of(a, &[]);
        whole.host.pass();
    }
    let harm = whole.say("KIT-STORE-HARM", "back: camp 2\n", 5);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    whole.publish(&["advance"]);
    fs::remove_file(harm).unwrap();
    whole.whole_of("4", &[]);
    whole.host.pass();
    assert_eq!(whole.read("a"), "4");
    let shipped = body(&whole.host.dir.join("channel/head.json"))["kits"]["camp"]["staged"]
        ["release"]["generation"]
        .to_string();
    whole.publish(&["stop", "camp", &shipped, "it loses rows"]);
    whole.host.pass();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
    whole.publish(&["stop", "camp", "2", "it loses rows too"]);
    whole.host.pass();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1", "{said}");
}

/// The campaign runs its own revision of release 3 and release 4 waits. Rejects a way back that compares that revision with release 4, so
/// that the text of release 3 counts as the campaign's own.
#[test]
fn a_way_back_from_a_revision_takes_no_text_of_the_release_that_did_harm() {
    let whole = three();
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    whole.host.pass();
    // Release 4 has `a` as release 2 had it. It passes its checks, and its lay waits by a pin.
    whole.say("KIT-STORE-PINS", "a\tthe look\tit ends\n", 9);
    let files = [
        LEAD,
        TICK_1,
        ("a", "2"),
        ("b", "1"),
        ("sub/c", "1"),
        ("d", "4"),
    ];
    whole.ship_on(&files, &URGENT);
    whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("d")], ["3", "3"]);
    whole.say("KIT-STORE-HARM", "back: camp 2\n", 5);
    let mut said = String::new();
    for _ in 0..3 {
        said = whole.host.pass();
    }
    let all = ["a", "b", "d"].map(|path| whole.read(path));
    assert_eq!(all, ["2", "mine", "absent"], "{said}");
}

/// Rejects a file that asks again with each edit, a hand's way back that the standing file turns round, and a store where the next harm under
/// the same name says nothing.
#[test]
fn a_word_is_done_once_for_as_long_as_it_stands() {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    keeps(&whole);
    for a in ["2", "3"] {
        whole.whole_of(a, &[]);
        whole.host.pass();
    }
    let harm = whole.say("KIT-STORE-HARM", "back: camp\n", 5);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    whole.say(
        "KIT-STORE-HARM",
        "It is worse than I wrote.\nback: camp\n",
        1,
    );
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    let said = whole
        .host
        .top(&["go-back", "whole", "camp", "1", "a hand"], 0);
    assert_eq!(whole.read("a"), "1", "{said}");
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    fs::remove_file(harm).unwrap();
    whole.host.pass();
    whole.whole_of("4", &[]);
    whole.host.pass();
    assert_eq!(whole.read("a"), "4");
    whole.say("KIT-STORE-HARM", "back: camp\n", 1);
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
}

/// Rejects a way back by default to a release that was stopped, a named one that was, a number in the place of the reason, and a wrong word
/// that an earlier way back hides.
#[test]
fn no_way_back_leads_to_a_stopped_release_and_a_wrong_word_is_always_a_fault() {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    keeps(&whole);
    for a in ["2", "3"] {
        whole.whole_of(a, &[]);
        whole.host.pass();
    }
    whole.publish(&["stop", "camp", "2", "it loses rows"]);
    whole.host.pass();
    let harm = whole.say("KIT-STORE-HARM", "back: camp 2\n", 5);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    assert!(
        said.contains("release 2 was stopped at ") && said.contains("it loses rows"),
        "{said}"
    );
    fs::write(&harm, "back: camp\n").unwrap();
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    fs::write(&harm, "back: camp 7\n").unwrap();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    assert!(said.contains("release 7 is later than release 1"), "{said}");
    let said = whole.host.top(&["go-back", "whole", "camp", "1"], 1);
    assert!(
        said.contains("give the reason behind the release"),
        "{said}"
    );
}

/// A campaign whose programs start from the store and that has no `tree`. Rejects a harm that brings nothing back there, and a hold that lets
/// the publisher's stop change what it starts.
#[test]
fn a_campaign_with_programs_alone_goes_back_and_holds_too() {
    let host = Host::new();
    directory(host.dir.join("said/made")).unwrap();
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
    assert!(host.start().contains("release two"));
    let hold = host.dir.join("said/made/KIT-STORE-HOLD");
    fs::write(&hold, "").unwrap();
    publish(&["stop", "tool", "a doubt"]);
    host.pass();
    assert!(host.start().contains("release two"));
    fs::remove_file(hold).unwrap();
    host.pass();
    assert!(host.start().contains("release one"));
    host.ship("echo release three");
    host.pass();
    assert!(host.start().contains("release three"));
    let harm = host.dir.join("said/made/KIT-STORE-HARM");
    fs::write(&harm, "back: tool 1\n").unwrap();
    fs::set_permissions(&harm, Permissions::from_mode(0o644)).unwrap();
    let said = host.pass();
    assert!(host.start().contains("release one"), "{said}");
}

/// A person writes these, each in another way. Rejects a store that takes another spelling for no word, one that lets a lay by where it cannot
/// read what was meant, and one that takes a denial for the word itself.
#[test]
fn a_word_in_another_spelling_counts_and_one_that_does_not_read_holds_and_is_named() {
    let whole = spoken();
    whole.next("2");
    let hours = |ahead: i64| {
        let at = Command::new("date")
            .args(["-u", "-d", &format!("{ahead} minutes"), "+%H:%M"])
            .output();
        text(&at.unwrap().stdout).trim().to_owned()
    };
    let held = |name: &str, body: &str, word: &str| {
        let file = whole.say(name, body, 0);
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{name}: {said}");
        let its = format!("its file {name} of 20");
        let mut lines = said.lines();
        assert!(
            lines.any(|line| line.contains(&its) && line.contains(word)),
            "{name}: {said}"
        );
        fs::remove_file(file).unwrap();
        whole.say("KIT-STORE-HOLD", "", 300);
    };
    let holds = "holds each lay of this campaign";
    for name in [
        "kit-store-hold.md",
        " Kit Store Hold",
        "KIT_STORE_HOLD_now",
        "KIT-STORE-HOLDS",
        "KIT - STORE - HOLD",
        "KIT-STORE.HOLD",
        "KIT-STORE: HOLD",
        "KitStore-Hold",
        "KIT-STORE--HOLD.md",
        "kit-store-at-once-hold",
        "Kit-Store-Harm",
    ] {
        held(name, "", holds);
    }
    for name in ["hold-lay", "Hold_Lay.md", "hold-lay-for-the-grade.md"] {
        let body = format!("Hold-Lay : a grade  until {} utc\n", hours(30));
        held(name, &body, "holds each lay of this campaign until 20");
    }
    let unread = "reads as no word of the store and can be meant as one";
    for name in [
        "KIT-STORE-FREEZE",
        "KIT-STORE-STOP-it",
        "KIT-STORE-WAIT",
        "KIT-STORE-PIN",
        "KIT-STORE-RESTORE-1",
        "KIT-STORE-PAUSE",
        "KIT-STORE-AT-ONCE-stop",
        "KIT-STORE-FREE-not-yet",
        "KIT-STORE-FREE-after-14-00.md",
        "KIT-STORE-REST-before-the-grade",
        "KIT-STORE-FREE-at-14-00",
        "KIT-STORE-FREE-don't-lay",
        "KIT-STORE-FREE.bak",
        "KIT-STORE-REST-2.md.orig",
        "kitstore-free-disk-is-low.md",
    ] {
        held(name, "", unread);
    }
    held("hold-lay", "hold-lay: a grade until the evening\n", unread);
    // The last line counts, and the earlier one is no answer for it.
    let two = format!(
        "hold-lay: a grade until {}\nhold-lay: the landing, until I say so\n",
        hours(-10)
    );
    held("hold-lay", &two, unread);
    let lost = "does not read as a kit of this campaign and a release";
    for body in [
        "rest: none\n",
        "rest: camp 2 after 14:00\n",
        "rest: camp 2, after 14:00\n",
        "rest: camp 2 isn't free yet\n",
        "rest: camp 2, isn't free yet\n",
        "rest: camp 2, as it is\n",
        "rest: cmp 2\n",
        "rest: camp 2\nrest: camp 2 not before the grade\n",
        "Rest: camp 2 is not free\n",
        "REST : camp two\n",
        "rest: camp 1 or 2\n",
        "rest: camp\n",
        "rest: camp 2\nrest: camp\n",
        "# rest: camp 2\n",
        "rest camp 2\n",
    ] {
        let lost = match body.contains(':') && !body.starts_with('#') {
            true => lost,
            false => "names no release, so it lets nothing by",
        };
        whole.say("KIT-STORE-HOLD", "", 300);
        held("KIT-STORE-REST", body, lost);
    }
    for name in [
        "KIT-STORE-AT-ONCE-lay-nothing-more.md",
        "KIT-STORE-AT-ONCE-free-disk-is-low.md",
        "KIT-STORE-AT-ONCE",
        "KIT-STORE-NO-LAY",
        "KIT-STORE-GO-BACK-camp-1",
        "kit-store-do-not-lay.md",
        "KIT-STORE-camp-HOLD",
        "KIT-STORE-whole.harm.md",
    ] {
        // The file of an editor beside a word is none.
        let swap = whole.say(".KIT-STORE-FREE.swp", "", 0);
        let copy = whole.say("KIT-STORE-FREE~", "", 0);
        // The hold of 300 seconds ago stands, so a word that frees would let release 2 in.
        let call = whole.say(name, "", 0);
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{name}: {said}");
        assert!(
            said.contains(&format!("{name} of 20")) && said.contains("campaign's driver reads it"),
            "{said}"
        );
        for file in [call, swap, copy] {
            fs::remove_file(file).unwrap();
        }
    }
    for name in [
        "KIT-STORE-LAYS.md",
        "kit-store.json",
        "KIT-STORE-NOTICE.md",
        "KIT-STORE-LINES-roll.ANSWER.md",
    ] {
        let own = whole.say(name, "", 0);
        assert!(!whole.host.pass().contains(name));
        fs::remove_file(own).unwrap();
    }
    whole.say("kit-store-rest.md", "**Rest :**  `Camp`  RELEASE 2.\n", 0);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    fs::remove_file(whole.host.dir.join("said/whole/KIT-STORE-HOLD")).unwrap();
    // An hour that has passed holds nothing, and one that names its files is for `ready` alone.
    whole.say(
        "hold-lay",
        &format!("hold-lay: a grade until {}\n", hours(-10)),
        1800,
    );
    whole.next("3");
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    assert!(
        said.contains("holds nothing, since its hour has passed"),
        "{said}"
    );
    whole.say(
        "hold-lay",
        &format!("hold-lay: a grade until {}\nhold-files: b\n", hours(30)),
        0,
    );
    whole.next("4");
    whole.host.pass();
    assert_eq!(whole.read("a"), "4");
}

/// Rejects a store that reads the name of a harm as a timed hold and so passes over the way back that it asks for, and one that joins a number on
/// the next line to a request that has its own.
#[test]
fn a_harm_that_speaks_of_a_timed_set_stays_a_harm() {
    let whole = three();
    whole.say(
        "KIT-STORE-HARM-timed-set-until-0900.md",
        "back: camp 2\n3\n",
        0,
    );
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
}

/// The clock of the machine that writes the files can go ahead of the host's. Rejects a store that keeps a request which it did by its own clock
/// and so passes over the next one, and one that does a request again behind a `FREE` that came ahead of it.
#[test]
fn a_request_from_a_clock_that_goes_ahead_is_done_once() {
    let whole = three();
    let ahead = |file: PathBuf, seconds: u64| {
        let at = SystemTime::now() + Duration::from_secs(seconds);
        let open = fs::File::options().append(true).open(&file).unwrap();
        open.set_modified(at).unwrap();
        file
    };
    ahead(whole.say("KIT-STORE-FREE", "", 0), 4);
    let harm = ahead(whole.say("KIT-STORE-HARM-1.md", "back: camp\n", 0), 3600);
    for _ in 0..2 {
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "2", "{said}");
        assert!(!said.contains("way back of whole/camp"), "{said}");
    }
    fs::remove_file(harm).unwrap();
    whole.whole_of("4", &URGENT);
    whole.host.pass();
    assert_eq!(whole.read("a"), "4");
    ahead(whole.say("KIT-STORE-HARM-1.md", "back: camp\n", 0), 3601);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
}

/// A fault note of 27 December 2026 has ten made entries for a program that waits for a person's words. These are the same ten for a line
/// `rest: camp 2`. Rejects a reader that misses one which grants, one that takes a denial or the words of another hand for the grant, and one
/// that passes over an unclear entry without a word.
#[test]
fn of_the_ten_made_entries_three_grant_and_each_unclear_one_is_named() {
    let (rest, other) = ("KIT-STORE-REST-1.md", "KIT-STORE-NOTICE-1.md");
    let named = Some("does not read as a kit of this campaign and a release");
    let ten = [
        (1, rest, "rest: camp 2\n", true, None),
        (2, rest, "REST: CAMP 2\n", true, None),
        (
            3,
            rest,
            "The release may lie.\nrest: camp\n  2.\n",
            true,
            None,
        ),
        (4, rest, "rest: camp\n", false, named),
        (5, rest, "rest: not camp 2\n", false, named),
        (6, rest, "rest: camp 3\n", false, None),
        // The store asks for the line in its own page, in the very words.
        (
            7,
            other,
            "It waits for a line of the driver:\nrest: camp 2\n",
            false,
            None,
        ),
        (8, rest, "rest: camp 2 is not given\n", false, named),
        (9, rest, "rest: camp has no release 2 yet\n", false, named),
        (
            10,
            rest,
            "rest: camp, its number comes at noon and is 2\n",
            false,
            named,
        ),
    ];
    for (n, name, body, grants, says) in ten {
        let whole = spoken();
        whole.next("2");
        whole.say("KIT-STORE-HOLD", "", 60);
        whole.say(name, body, 0);
        let said = whole.host.pass();
        assert_eq!(whole.read("a") == "2", grants, "entry {n}: {said}");
        let says = says.unwrap_or("KIT-STORE-HOLD");
        assert!(grants || said.contains(says), "entry {n}: {said}");
    }
}

/// A run holds the lays for a timed set, and the hold ends by itself. Rejects a store that misses the mark in one of its forms, one that reads
/// an hour of another day, one that goes on holding behind the hour, and one that passes over a mark without an hour.
#[test]
fn a_mark_for_a_timed_set_holds_each_lay_until_its_minute() {
    let whole = spoken();
    whole.next("2");
    // One moment for all of them, since the minute can turn between a name and what is said of it.
    let start = Command::new("date").arg("+%s").output().unwrap();
    let start: i64 = text(&start.stdout).trim().parse().unwrap();
    let at = |ahead: i64, form: &str| {
        let date = format!("@{}", start + ahead * 60);
        let at = Command::new("date")
            .args(["-u", "-d", &date, form])
            .output();
        text(&at.unwrap().stdout).trim().to_owned()
    };
    let mark = |time: &str| format!("KIT-STORE-TIMED-UNTIL-{time}");
    for form in [
        "+%FT%H:%MZ",
        "+%Y%m%dT%H%MZ",
        "+%F-%H%M",
        "+%H:%M",
        "+%H%MZ",
        "+%FT%H-%M-%SZ",
        "+%F_%H.%M_UTC-2-sets.md",
    ] {
        let name = mark(&at(30, form));
        let file = whole.say(&name, "", 60);
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{name}: {said}");
        let end = at(30, "+%FT%H:%M:");
        assert!(
            said.contains(&format!("keeps the campaign's word: {name} of ")),
            "{said}"
        );
        assert!(
            said.contains(&format!("holds each lay until {end}")),
            "{name}: {said}"
        );
        assert!(
            said.contains(&format!("holds each lay of this campaign until {end}")),
            "{said}"
        );
        fs::remove_file(file).unwrap();
    }
    for name in [
        "KIT-STORE-TIMED",
        "KIT-STORE-TIMED-UNTIL-noon",
        "KIT-STORE-TIMED-UNTIL-25:00",
        "KIT-STORE-TIMED-UNTIL-2026-02-30T10:00Z",
        "KIT-STORE-TIMED-UNTIL-2026-12-28",
    ] {
        let file = whole.say(name, "", 0);
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{name}: {said}");
        assert!(
            said.contains(&format!("{name} of 20")) && said.contains("reads as no word"),
            "{said}"
        );
        fs::remove_file(file).unwrap();
    }
    // Yesterday's mark holds nothing, though its hour comes again today.
    whole.say(&mark(&at(30 - 24 * 60, "+%FT%H:%MZ")), "", 0);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
    assert!(
        said.contains("holds nothing, since its hour has passed"),
        "{said}"
    );
    // One that names its files lets every other release by.
    let own = whole.say(&mark(&at(30, "+%H:%MZ")), "hold-files: b sub\n", 0);
    whole.next("3");
    whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    whole.ship(&[LEAD, TICK_1, ("a", "3"), ("b", "1"), ("sub/c", "2")]);
    let said = whole.host.pass();
    assert_eq!(whole.read("sub/c"), "1", "{said}");
    assert!(
        said.contains("holds each lay that changes b, sub until 20"),
        "{said}"
    );
    fs::remove_file(own).unwrap();
    whole.say(
        &mark(&at(30, "+%H:%MZ")),
        "hold-files: a-name-that-nothing-has\n",
        0,
    );
    whole.host.pass();
    assert_eq!(whole.read("sub/c"), "1");
}

/// A `ready` asks the store for the words of a run, and keeps no reader of its own. Rejects a store that reads such a file otherwise than its
/// own places, and one that gives the script no road to it.
#[test]
fn the_ready_of_a_join_asks_the_store_for_the_words_of_a_run() {
    let whole = spoken();
    let work = whole.host.dir.join("work-of-run");
    directory(work.join("timed")).unwrap();
    let places = format!("{0}/hold-lay {0}/timed", work.display());
    let ready = "echo \"rest ${REST-none}\" > WORK/asked\nsaid=$(\"$KIT_STORE\" holds PLACES) || { echo \"$said\"; exit 1; }";
    let ready = ready.replace("WORK", &work.display().to_string());
    whole.test("ready", &ready.replace("PLACES", &places));
    let lay = |name: &str, body: &str| {
        let path = work.join(name);
        fs::write(&path, body).unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o644)).unwrap();
        path
    };
    // One moment for all of them, since the minute can turn between a name and what is said of it.
    let start = Command::new("date").arg("+%s").output().unwrap();
    let start: i64 = text(&start.stdout).trim().parse().unwrap();
    let at = |ahead: i64, form: &str| {
        let date = format!("@{}", start + ahead * 60);
        let at = Command::new("date")
            .args(["-u", "-d", &date, form])
            .output();
        text(&at.unwrap().stdout).trim().to_owned()
    };
    let (soon, day, past) = (at(30, "+%H:%M"), at(30, "+%F %H:%M"), at(-30, "+%H:%M"));
    lay("timed/record", "run 7, started\n");
    lay("timed/over", &format!("hold-lay: run 6 until {past}\n"));
    whole.next("2");
    for (name, body, says) in [
        (
            "timed/grade",
            format!("Hold-Lay: a grade until {soon} UTC\n"),
            "a grade until",
        ),
        (
            "timed/guard",
            format!("2026-12-27T18:42:10Z hold-lay: nine hours until {day}\n"),
            "nine hours until",
        ),
        (
            "hold-lay",
            format!("hold-lay: a set\nuntil {soon}\n"),
            "a set until",
        ),
        (
            "hold-lay",
            "hold-lay: until I say so\n".into(),
            "its hour does not read",
        ),
        (
            "timed/KIT-STORE-TIMED-UNTIL-tonight",
            String::new(),
            "its hour does not read",
        ),
        (
            "timed/sets",
            format!("hold-lay: sets until {soon}\nhold-files: a\n"),
            "sets until",
        ),
        // A name that no release can have says nothing on what the release changes.
        (
            "timed/sets",
            format!(
                "hold-lay: whole until {soon}\nhold-files: {}\n",
                whole.at("a").display()
            ),
            "whole until",
        ),
        (
            "timed/sets",
            format!("hold-lay: up until {soon}\nhold-files: ../camp/a\n"),
            "up until",
        ),
        (
            "timed/sets",
            format!("hold-lay: slashes until {soon}\nhold-files: sub//c\n"),
            "slashes until",
        ),
        (
            "timed/sets",
            format!("hold-lay: inner until {soon}\nhold-files: sub/./c\n"),
            "inner until",
        ),
        // A line of its own behind the hold is no end of it.
        (
            "timed/drive",
            format!("hold-lay: the drive, until I say so\nthe first set ran until {past}\n"),
            "its hour does not read",
        ),
        (
            "timed/drive",
            format!("hold-lay: the drive\nthe first set ran until {past}\n"),
            "its hour does not read",
        ),
    ] {
        let file = lay(name, &body);
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{name}: {said}");
        assert!(said.contains(says), "{name}: {said}");
        fs::remove_file(file).unwrap();
    }
    // `mktemp` makes a file that others may not read, and the hold in it is none the less one.
    let shut = lay("timed/shut", &format!("hold-lay: a grade until {soon}\n"));
    fs::set_permissions(&shut, Permissions::from_mode(0o600)).unwrap();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1", "{said}");
    assert!(
        said.contains("work-of-run/timed/shut is closed to others (mode 600), so nobody reads it"),
        "{said}"
    );
    fs::remove_file(shut).unwrap();
    lay(
        "timed/sets",
        &format!("hold-lay: sets until {soon}\nhold-files: b\n"),
    );
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    assert_eq!(
        fs::read_to_string(work.join("asked")).unwrap(),
        "rest none\n"
    );
    let rest = whole.say("KIT-STORE-REST-3.md", "rest: camp 3\n", 0);
    whole.next("3");
    whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    let asked = fs::read_to_string(work.join("asked")).unwrap();
    let asked = asked.trim().strip_prefix("rest ").unwrap();
    assert_eq!(
        fs::canonicalize(asked).unwrap(),
        fs::canonicalize(rest).unwrap()
    );
}

/// Rejects a store that lays over a sum which a program of the campaign holds, one that looks where the campaign has named such files itself,
/// and one that takes a release for held for good.
#[test]
fn a_program_that_holds_an_old_sum_holds_the_lay_and_is_named() {
    let whole = spoken();
    let run = whole.host.dir.join("run");
    directory(&run).unwrap();
    fs::set_permissions(&run, Permissions::from_mode(0o755)).unwrap();
    whole.renew(&[("search", json!({"places": [run]}))]);
    let sum = sha256_of("1");
    let tool = run.join("order.sh");
    script(&tool, &format!("[ {} = \"$now\" ]", &sum[..16]));
    whole.next("2");
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1", "{said}");
    let why = format!(
        "a program of the campaign holds the sum of a file that this release changes: a, by {}:2",
        tool.display()
    );
    assert!(said.contains(&why), "{said}");
    // Its own list takes the place of the look, also an empty one.
    let own = whole.say("KIT-STORE-PINS.tsv", "# none\n", 0);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    fs::remove_file(own).unwrap();
    script(&tool, &format!("[ {} = \"$now\" ]", &sha256_of("2")[..16]));
    whole.next("3");
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    whole.say("KIT-STORE-REST-3.md", "rest: camp 3\n", 0);
    whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    // A join with other places gets a look of its own at once.
    script(&tool, &format!("[ {} = \"$now\" ]", &sha256_of("3")[..16]));
    whole.next("4");
    whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    whole.renew(&[("search", json!({"places": [run], "closed": ["order.sh"]}))]);
    whole.host.pass();
    assert_eq!(whole.read("a"), "4");
    whole.renew(&[("search", json!({"places": [run]}))]);
    whole.next("3");
    script(&tool, "echo nothing");
    whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    // The sum of an empty file stands in many programs and means none of the kit.
    script(&tool, &format!("[ {} = \"$now\" ]", &sha256_of("")[..16]));
    for b in ["", "2"] {
        whole.ship(&[LEAD, TICK_1, ("a", "3"), ("b", b), ("sub/c", "1")]);
        whole.host.pass();
        assert_eq!(whole.read("b"), b);
    }
    // A release that changes no such file needs no word.
    whole.ship(&[LEAD, TICK_1, ("a", "3"), ("b", "3"), ("sub/c", "1")]);
    script(&tool, &format!("[ {} = \"$now\" ]", &sha256_of("3")[..16]));
    whole.host.pass();
    assert_eq!(whole.read("b"), "3");
    // The moment that `ready` found is asked for again behind a look, which can take minutes.
    let calls = whole.host.dir.join("calls");
    whole.test(
        "ready",
        &format!(
            "echo >> {0}; [ $(wc -l < {0}) != 2 ] || {{ echo a set began; exit 1; }}",
            calls.display()
        ),
    );
    whole.ship(&[LEAD, TICK_1, ("a", "3"), ("b", "4"), ("sub/c", "1")]);
    script(&tool, "echo nothing");
    let said = whole.host.pass();
    assert!(said.contains("a set began"), "{said}");
    assert_eq!(whole.read("b"), "3");
    whole.host.pass();
    assert_eq!(whole.read("b"), "4");
}

/// Rejects a store that lays under a hold which the campaign wrote while the store looked for its programs, where the join has no `ready`.
#[test]
fn a_hold_that_is_written_during_a_look_holds_the_lay() {
    let whole = spoken();
    let run = whole.host.dir.join("run");
    directory(&run).unwrap();
    fs::set_permissions(&run, Permissions::from_mode(0o755)).unwrap();
    // Enough to read for a while.
    let line = "0123456789abcdef-".repeat(60_000);
    for n in 0..60 {
        script(&run.join(format!("tool-{n}.sh")), &line);
    }
    whole.renew(&[("search", json!({"places": [run]}))]);
    whole.next("2");
    let mut pass = whole.host.command();
    pass.args(["--no-units", "--top", &whole.host.path("store"), "pass"]);
    let mut pass = pass.stderr(Stdio::null()).spawn().unwrap();
    let open = PathBuf::from(format!("/proc/{}/fd", pass.id()));
    let looks = || {
        let files = fs::read_dir(&open).into_iter().flatten().flatten();
        let mut files = files.filter_map(|file| fs::read_link(file.path()).ok());
        files.any(|file| file.starts_with(&run))
    };
    while !looks() {
        assert!(pass.try_wait().unwrap().is_none(), "no look was seen");
    }
    whole.say("KIT-STORE-HOLD-a-set.md", "", 0);
    pass.wait().unwrap();
    assert_eq!(whole.read("a"), "1");
}

/// Rejects a store whose page on a waiting release does not name what its lay would end, one that asks at each pass, and one whose lay
/// fails with that program.
#[test]
fn a_release_that_waits_names_what_its_lay_would_end() {
    let whole = spoken();
    let asked = whole.host.dir.join("asked-ends");
    let body = |end: &str| {
        format!("echo asked >> {}\necho \"gate 12 at work, 40 minutes, by $(cat \"$TREE/a\")\"\necho \"\"\necho pass 7 waits to land\n{end}", asked.display())
    };
    whole.test("ends", &body(""));
    let hold = whole.say("KIT-STORE-HOLD", "", 0);
    whole.next("2");
    for _ in 0..3 {
        let said = whole.host.pass();
        let ends = "would have ended: gate 12 at work, 40 minutes, by 2; pass 7 waits to land";
        assert!(said.contains(ends), "{said}");
    }
    assert_eq!(fs::read_to_string(&asked).unwrap(), "asked\n");
    let report = json_at(&whole.host.dir.join("channel/hosts/made-host.json"));
    let ends = &report["directories"][0]["refusal"]["ends"][1];
    assert_eq!(ends[1], "pass 7 waits to land", "{report}");
    whole.test("ends", &body("exit 3"));
    let said = whole.host.pass();
    assert!(
        said.contains("what the lay would end is not known: exit status: 3"),
        "{said}"
    );
    fs::remove_file(hold).unwrap();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    assert!(!said.contains("would have ended"), "{said}");
}

/// Rejects a line that is read as nothing in capitals, and one with a denial that brings a release back.
#[test]
fn the_line_of_a_harm_is_read_in_each_spelling() {
    for line in [
        "BACK: CAMP 2",
        "- **Back:** camp release 2, as it stood",
        "back : release 2 of `camp`",
        "\"back: camp 2\"",
        "1. back: camp 2 (it loses rows)",
        "back: camp 2, release 3 loses rows",
        "back: camp 1\n\nback: camp 2",
    ] {
        let whole = three();
        whole.say(
            "kit-store-harm it stops the look.md",
            &format!("Please.\n{line}\n"),
            0,
        );
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "2", "{line}: {said}");
    }
    let whole = three();
    let said = |body: &str| {
        whole.say("KIT-STORE-HARM", body, 0);
        whole.host.pass()
    };
    assert!(said("back to camp 2\n").contains("and asks for no release"));
    let now = said("back: camp 2\nback: camp 1, not yet\n");
    assert_eq!(whole.read("a"), "3", "{now}");
    assert!(now.contains("and asks for no release"), "{now}");
    let now = said("back: camp 3\n");
    assert!(now.contains("release 3 is the one that runs here"), "{now}");
    for line in [
        "back: camp 2 is not wanted",
        "back: 2",
        "back: release 2",
        "back: camp 1 2",
        "back: camp 2 days ago",
        "back: camp 2, but not today",
        "back: camp 2, if the grade fails",
        "back: camp, release 1",
        "back: camp (release 1)",
        "back: camp 2, it doesn't help",
        "back: cmp 2",
    ] {
        whole.say("KIT-STORE-HARM", &format!("{line}\n"), 0);
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "3", "{line}");
        assert!(
            said.contains(&format!("Its line `{line}` does not read")),
            "{said}"
        );
    }
}

/// A hold comes behind the harm, and two releases are shipped ahead of its end. Rejects a store that forgets the way back then, so that the
/// campaign stays on the release that does harm.
#[test]
fn a_way_back_that_a_later_hold_keeps_comes_behind_it() {
    // The later releases are on trial, or the last one stands by then.
    for (own, stands) in [(true, false), (false, false), (true, true), (false, true)] {
        let whole = three();
        if own {
            fs::write(whole.at("b"), "mine").unwrap();
            whole.revise();
            whole.host.pass();
        }
        whole.say("KIT-STORE-HARM", "back: camp 2\n", 9);
        let hold = whole.say("KIT-STORE-HOLD", "", 5);
        whole.host.pass();
        for a in ["4", "5"] {
            whole.whole_of(a, &URGENT);
            whole.host.pass();
            assert_eq!(whole.read("a"), "3");
        }
        if stands {
            last_stands(&whole, 5);
            whole.host.pass();
        }
        fs::remove_file(hold).unwrap();
        let mut said = String::new();
        for _ in 0..3 {
            said = whole.host.pass();
        }
        assert_eq!(whole.read("a"), "2", "{own} {stands}: {said}");
    }
}

/// Release 2 passed its checks and waits for `ready`, and release 3 comes under a hold. Rejects a store that looks at release 3 alone then.
#[test]
fn a_release_that_was_let_by_is_laid_while_a_later_one_is_held() {
    let whole = spoken();
    let busy = whole.host.path("busy");
    fs::write(&busy, "").unwrap();
    whole.test(
        "ready",
        &format!("[ ! -e {busy} ] || {{ echo a landing; exit 1; }}"),
    );
    whole.say("KIT-STORE-HOLD", "", 9);
    whole.say("KIT-STORE-REST", "rest: camp 2\n", 5);
    whole.next("2");
    whole.host.pass();
    whole.next("3");
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    fs::remove_file(&busy).unwrap();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
}

/// Five files of pins, each near the bound of a file. Rejects a report that its publisher does not read.
#[test]
fn long_pins_stay_below_the_bound_of_a_report() {
    let whole = spoken();
    let half = "x".repeat(30_000);
    for n in 0..5 {
        whole.say(
            &format!("KIT-STORE-PINS-{n}"),
            &format!("a\t{half}\t{half}\n"),
            9,
        );
    }
    whole.next("2");
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    let report = fs::read(whole.host.dir.join("channel/hosts/made-host.json")).unwrap();
    assert!(text(&report).contains("keeps the campaign's pins"));
    assert!(report.len() < 64 * 1024, "{}", report.len());
}

/// No release has stood yet. Rejects a way back that drops the one behind it, and one that leads to a release that was stopped before.
fn further_back(later: bool) {
    let whole = spoken();
    keeps(&whole);
    let host = &whole.host;
    let head = host.dir.join("channel/head.json");
    whole.publish(&["sign", "camp"]);
    let mut signed = body(&head);
    let first = signed["kits"]["camp"]["stands"].take();
    signed["kits"]["camp"] = json!({"staged": {"release": first, "hosts": ["*"], "then": [], "since": ago(5).trim(), "uses": 5}});
    sign_at(host, "channel/head.json", &signed);
    host.pass();
    for a in ["2", "3"] {
        whole.whole_of(a, &[]);
        host.pass();
    }
    assert_eq!(whole.read("a"), "3");
    let harm = whole.say("KIT-STORE-HARM", "back: camp 2\n", 5);
    host.pass();
    host.pass();
    assert_eq!(whole.read("a"), "2");
    fs::remove_file(harm).unwrap();
    if later {
        whole.whole_of("4", &[]);
        host.pass();
        assert_eq!(whole.read("a"), "4");
        whole.publish(&["stop", "camp", "4", "it loses rows"]);
        host.pass();
        let said = host.pass();
        assert_eq!(whole.read("a"), "2", "{said}");
    }
    whole.publish(&["stop", "camp", "2", "it loses rows"]);
    host.pass();
    let said = host.pass();
    assert_eq!(whole.read("a"), "1", "{later}: {said}");
}

#[test]
fn a_stop_of_the_release_that_was_gone_back_to_leads_further_back() {
    for later in [false, true] {
        further_back(later);
    }
}

/// Rejects a store that asks a done file again once the later one is gone or its text did not read for a pass, and a way back that lives on
/// in a join that was made anew.
#[test]
fn each_word_that_stands_is_done_once_and_a_leave_ends_it() {
    let whole = three();
    let harm = whole.say("KIT-STORE-HARM-1", "back: camp\n", 9);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    let free = whole.say("KIT-STORE-FREE", "", 7);
    whole.host.pass();
    fs::remove_file(free).unwrap();
    whole.host.pass();
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    let later = whole.say("KIT-STORE-HARM-2", "back: camp 1\n", 5);
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    fs::remove_file(later).unwrap();
    assert!(!whole.host.pass().contains("way back of whole/camp"));
    fs::set_permissions(&harm, Permissions::from_mode(0o600)).unwrap();
    whole.host.pass();
    fs::set_permissions(&harm, Permissions::from_mode(0o644)).unwrap();
    assert!(!whole.host.pass().contains("way back of whole/camp"));
    fs::remove_file(harm).unwrap();
    whole.host.top(&["leave", "whole", "camp"], 0);
    whole.host.top(&["join", &whole.host.path("whole.json")], 0);
    whole.host.pass();
    assert_eq!(whole.read("a"), "3");
}

/// Release 4 was given and never ran here. Rejects a way back that lets it in as soon as the word ends, one that names another release than the
/// one that ran, and one that goes to what ran last where the campaign names a release that never ran here.
#[test]
fn what_was_given_ahead_of_the_word_stays_away_too() {
    let whole = spoken();
    whole.publish(&["sign", "camp"]);
    keeps(&whole);
    whole.whole_of("2", &URGENT);
    whole.whole_of("3", &URGENT);
    whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    let pins = whole.say("KIT-STORE-PINS", "a\tthe look\tit ends\n", 9);
    whole.whole_of("4", &URGENT);
    whole.host.pass();
    // A pin holds for as long as the campaign wants, and that is no fault.
    change(&whole.host.dir.join("store/lays/whole.camp.json"), |held| {
        held["refusal"]["since"] = ago(26 * 60).trim().into();
    });
    change(&whole.host.dir.join("store/state.json"), |state| {
        state["reported"] = Value::Null;
    });
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    assert!(
        said.contains("keeps the campaign's pins") && !said.contains("fault since"),
        "{said}"
    );
    let fleet = whole.host.ok(&["fleet", &whole.host.path("channel.json")]);
    assert_eq!(late(&fleet), [""; 0]);
    let harm = whole.say("KIT-STORE-HARM", "back: camp 2\n", 5);
    let hold = whole.say("KIT-STORE-HOLD", "", 1);
    whole.host.pass();
    let said = whole.host.pass();
    assert!(said.contains("Release 3 was stopped at "), "{said}");
    fs::remove_file(hold).unwrap();
    whole.host.pass();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
    fs::remove_file(harm).unwrap();
    fs::remove_file(pins).unwrap();
    for _ in 0..2 {
        whole.host.pass();
        assert_eq!(whole.read("a"), "2");
    }
    let head = body(&whole.host.dir.join("channel/head.json"));
    let row = head["kits"]["camp"].to_string();
    assert!(row.contains("\"generation\":4"), "{row}");
    // The word on the release that ran stays where the same way back is asked again.
    whole.say("KIT-STORE-HARM", "back: camp 2, again\n", 1);
    whole.host.pass();
    whole
        .host
        .top(&["go-back", "whole", "camp", "2", "by a hand"], 0);
    assert_eq!(whole.report()["recalls"]["whole/camp"]["from"], 3);
}

/// The host joined at release 3 and ran nothing ahead of it. Rejects a way back that a freeze stops there.
#[test]
fn a_freeze_lets_a_way_back_by_that_leads_to_a_release_which_never_ran_here() {
    let whole = three();
    whole.host.top(&["leave", "whole", "camp"], 0);
    for path in ["a", "b", "d", "sub/c", "ops/tick"] {
        fs::remove_file(whole.at(path)).unwrap();
    }
    change(&whole.host.dir.join("store/state.json"), |state| {
        for past in ["before", "before_of", "tried", "ran", "left"] {
            state.as_object_mut().unwrap().remove(past);
        }
    });
    whole.host.top(&["join", &whole.host.path("whole.json")], 0);
    whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    whole.publish(&["freeze", "a bad week"]);
    whole.say("KIT-STORE-HARM", "back: camp 2\n", 5);
    whole.host.pass();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
}

/// The way back has passed its checks and waits for the moment that `ready` names, and a later release arrives. Rejects a store that looks at
/// the later one alone then.
#[test]
fn a_way_back_that_waits_for_its_moment_comes_ahead_of_a_later_release() {
    for stands in [false, true] {
        waits_for_its_moment(stands);
    }
}

fn waits_for_its_moment(stands: bool) {
    let whole = three();
    let busy = whole.host.path("busy");
    fs::write(&busy, "").unwrap();
    whole.test(
        "ready",
        &format!("[ ! -e {busy} ] || {{ echo a landing; exit 1; }}"),
    );
    // No word of the campaign holds release 4 back where a hand asked for the way back.
    match stands {
        true => drop(
            whole
                .host
                .top(&["go-back", "whole", "camp", "2", "it loses rows"], 0),
        ),
        false => drop(whole.say("KIT-STORE-HARM", "back: camp 2\n", 5)),
    }
    whole.host.pass();
    whole.whole_of("4", &URGENT);
    if stands {
        last_stands(&whole, 4);
    }
    whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    fs::remove_file(&busy).unwrap();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{stands}: {said}");
}

/// The newest release N has passed its trial everywhere.
pub fn last_stands(whole: &Whole, n: u64) {
    let mut head = body(&whole.host.dir.join("channel/head.json"));
    let last = head["kits"]["camp"]["staged"]["release"].take();
    assert_eq!(last["generation"], n);
    head["kits"]["camp"] = json!({ "stands": last });
    sign_at(&whole.host, "channel/head.json", &head);
}

/// The same file with the same line, written again behind a word that freed it. Rejects a store that takes it for the request that was done.
#[test]
fn a_harm_that_is_written_again_behind_a_free_asks_anew() {
    let whole = three();
    whole.say("KIT-STORE-HARM", "back: camp\n", 60);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    whole.say("KIT-STORE-FREE", "", 0);
    whole.whole_of("4", &URGENT);
    whole.host.pass();
    assert_eq!(whole.read("a"), "4");
    std::thread::sleep(Duration::from_millis(50));
    whole.say("KIT-STORE-HARM", "back: camp\n", 0);
    for _ in 0..2 {
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "2", "{said}");
        assert!(!said.contains("way back of whole/camp"), "{said}");
    }
    assert_eq!(whole.report()["recalls"]["whole/camp"]["from"], 4);
}

/// `SUMS` is a list that `renew` makes of the other files, and programs of the campaign hold its sum. Rejects a way back that calls the
/// former list a loss of the campaign's change, and one that leaves a third list.
#[test]
fn a_way_back_brings_the_former_list_back_byte_for_byte() {
    let whole = spoken();
    let host = &whole.host;
    whole.publish(&["sign", "camp"]);
    script(&host.dir.join("renew"), "echo \"anew of $(cat a)\" > SUMS");
    whole.renew(&[("renewed", json!(["SUMS"])), ("renew", "renew".into())]);
    let ship = |a: &str| {
        let files = [
            LEAD,
            TICK_1,
            ("a", a),
            ("b", "1"),
            ("sub/c", "1"),
            ("SUMS", "raw\n"),
        ];
        whole.ship_on(&files, &URGENT);
        host.pass();
    };
    ship("2");
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    host.pass();
    let former = whole.read("SUMS");
    ship("3");
    assert_eq!(
        [whole.read("a"), whole.read("b"), whole.read("SUMS")],
        ["3", "mine", "anew of 3\n"]
    );
    whole.say("KIT-STORE-HARM", "back: camp\n", 5);
    let said = host.pass();
    assert_eq!(
        [whole.read("a"), whole.read("b"), whole.read("SUMS")],
        ["2", "mine", &former],
        "{said}"
    );
}

pub fn sha256_of(text: &str) -> String {
    let sum = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, text.as_bytes());
    sum.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// The files below PLACES that anyone opens while ACT runs. The kernel tells each open for a read, and none of a name alone.
fn opened_in(places: &[&Path], act: impl FnOnce()) -> bool {
    use rustix::fs::inotify;
    let watch = inotify::init(inotify::CreateFlags::NONBLOCK).unwrap();
    for place in places {
        inotify::add_watch(&watch, *place, inotify::WatchFlags::OPEN).unwrap();
    }
    act();
    rustix::io::read(&watch, &mut [0; 4096][..]).is_ok()
}

/// Whether ACT opens one of the directories DIRS itself, such as to list it. The watch of a directory also tells of what is opened in it.
fn lists(dirs: &[&Path], act: impl FnOnce()) -> bool {
    use rustix::fs::inotify;
    let watch = inotify::init(inotify::CreateFlags::NONBLOCK).unwrap();
    for dir in dirs {
        inotify::add_watch(&watch, *dir, inotify::WatchFlags::OPEN).unwrap();
    }
    act();
    let mut space = [const { std::mem::MaybeUninit::uninit() }; 65536];
    let mut told = inotify::Reader::new(&watch, &mut space);
    while let Ok(event) = told.next() {
        if event.file_name().is_none() {
            return true;
        }
    }
    false
}

/// A word that its own mode or a directory above it closes. Rejects a store that opens it to learn its mode, one that lays under it, and one
/// that does not say which place is closed.
#[test]
fn a_word_that_the_campaign_closed_holds_and_nobody_opens_it() {
    let whole = spoken();
    let run = whole.host.dir.join("run");
    let place = |name: &str| run.join(name);
    directory(place("var/timed")).unwrap();
    let mode = |path: &Path, mode: u32| {
        fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
    };
    for dir in ["", "var", "var/timed"] {
        mode(&place(dir), 0o755);
    }
    let var = place("var");
    let ready = format!("\"$KIT_STORE\" holds {0}/hold-lay {0}/timed", var.display());
    whole.test("ready", &ready);
    whole.renew(&[("ready", "ready".into())]);
    whole.next("2");
    let write = |name: &str, text: &str| {
        fs::write(place(name), text).unwrap();
        mode(&place(name), 0o644);
        place(name)
    };
    let pass = |shut: &str, watched: &[&Path]| {
        let mut said = String::new();
        let opened = opened_in(watched, || said = whole.host.pass());
        assert_eq!(whole.read("a"), "1", "{shut}: {said}");
        assert!(said.contains(shut), "{shut}: {said}");
        assert!(scanned() || !opened, "{shut}: the store opened it: {said}");
    };
    // Each text says that nothing holds, so a store that reads it lays.
    let (record, hold) = (
        write("var/timed/record", "run 7\n"),
        write("var/hold-lay", ""),
    );
    fs::remove_file(&hold).unwrap();
    mode(&place("var/timed"), 0o700);
    pass(
        "run/var/timed is closed to others (mode 700)",
        &[&place("var/timed"), &record],
    );
    mode(&place("var/timed"), 0o755);
    mode(&record, 0o600);
    pass(
        "run/var/timed/record is closed to others (mode 600)",
        &[&record],
    );
    mode(&record, 0o640);
    pass(
        "run/var/timed/record is closed to others (mode 640)",
        &[&record],
    );
    fs::remove_file(&record).unwrap();
    let hold = write("var/hold-lay", "nothing\n");
    mode(&hold, 0o600);
    pass("run/var/hold-lay is closed to others (mode 600)", &[&hold]);
    mode(&hold, 0o644);
    for (dir, shut) in [("var", 0o700), ("var", 0o710), ("", 0o750)] {
        mode(&place(dir), shut);
        let name = place(dir);
        let name = name.strip_prefix(&whole.host.dir).unwrap().display();
        let name = name.to_string();
        let name = name.trim_end_matches('/');
        pass(
            &format!("{name} is closed to others (mode {shut:o})"),
            &[&hold, &var],
        );
        mode(&place(dir), 0o755);
    }
    fs::rename(&hold, place("kept")).unwrap();
    for to in [place("kept"), place("nothing")] {
        std::os::unix::fs::symlink(&to, &hold).unwrap();
        pass("run/var/hold-lay is a link", &[]);
        fs::remove_file(&hold).unwrap();
    }
    fs::remove_dir(place("var/timed")).unwrap();
    directory(place("elsewhere")).unwrap();
    std::os::unix::fs::symlink(place("elsewhere"), place("var/timed")).unwrap();
    pass("run/var/timed is a link", &[]);
    fs::remove_file(place("var/timed")).unwrap();
    // The campaign's own directory for its words, ahead of `ready`.
    let said = whole.host.dir.join("said");
    for (name, body) in [
        ("KIT-STORE-FREE", ""),
        ("KIT-STORE-REST-2", "rest: camp 2\n"),
    ] {
        let word = whole.say(name, body, 0);
        mode(&word, 0o600);
        pass(
            &format!("said/whole/{name} is closed to others (mode 600)"),
            &[&word],
        );
        mode(&word, 0o644);
        for dir in [&said.join("whole"), &said] {
            mode(dir, 0o700);
            let shut = dir.strip_prefix(&whole.host.dir).unwrap().display();
            // It is the campaign's choice and no fault of the host: one would hold up the trial of the store's next build.
            pass(
                &format!("{shut} is closed to others (mode 700)"),
                &[&word, &said.join("whole")],
            );
            let state = json_at(&whole.host.dir.join("store/state.json"));
            let faults = state["faults"].as_object().unwrap();
            assert!(
                !faults.keys().any(|part| part.starts_with("way back")),
                "{faults:?}"
            );
            mode(dir, 0o755);
        }
        fs::remove_file(word).unwrap();
    }
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
}

/// A directory that others may enter and not list, above the words of a run. Rejects a store that wants to list it, so that it holds a run
/// without a word of anybody, one that then passes over the hold below it, one that lists it, and one that reads a closed file there.
#[test]
fn a_directory_that_can_only_be_entered_hides_no_word_and_holds_nothing() {
    let whole = spoken();
    let run = whole.host.dir.join("run");
    let var = run.join("var");
    directory(var.join("timed")).unwrap();
    let mode = |path: &Path, mode: u32| {
        fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
    };
    let (hold, timed) = (var.join("hold-lay"), var.join("timed"));
    let record = timed.join("record");
    let write = |path: &Path| {
        fs::write(path, "hold-lay: a set until I say so\n").unwrap();
        mode(path, 0o644);
    };
    let holds = |case: &str, says: Option<&str>| {
        let mut out = None;
        let listed = lists(&[&run, &var], || {
            let mut call = whole.host.command();
            out = Some(call.arg("holds").args([&hold, &timed]).output().unwrap());
        });
        let out = out.unwrap();
        let said = text(&out.stdout);
        let status = Some(i32::from(says.is_some()));
        assert_eq!(
            out.status.code(),
            status,
            "{case}: {said}{}",
            text(&out.stderr)
        );
        assert!(said.contains(says.unwrap_or_default()), "{case}: {said}");
        assert!(scanned() || !listed, "{case}: the store listed it: {said}");
    };
    let unread = |case: &str, file: &Path| {
        let opened = opened_in(&[file], || {
            let mut call = whole.host.command();
            call.arg("holds").args([&hold, &timed]).output().unwrap();
        });
        assert!(scanned() || !opened, "{case}: the store opened it");
    };
    for (above, below) in [(0o711, 0o755), (0o755, 0o711), (0o711, 0o711)] {
        let case = |what: &str| format!("{above:o}/{below:o}, {what}");
        mode(&run, above);
        mode(&var, below);
        mode(&timed, 0o755);
        holds(&case("nothing"), None);
        write(&hold);
        holds(&case("a hold"), Some("hold-lay: its hour does not read"));
        mode(&hold, 0o600);
        holds(
            &case("a closed hold"),
            Some("var/hold-lay is closed to others (mode 600)"),
        );
        unread(&case("a closed hold"), &hold);
        fs::remove_file(&hold).unwrap();
        write(&record);
        holds(&case("a mark"), Some("record: its hour does not read"));
        fs::remove_file(&record).unwrap();
        // The words in it cannot be listed, so nobody knows them.
        mode(&timed, 0o711);
        holds(
            &case("a closed list"),
            Some("var/timed is closed to others (mode 711)"),
        );
        mode(&timed, 0o755);
        fs::rename(&timed, run.join("aside")).unwrap();
        holds(&case("neither place"), None);
        fs::rename(run.join("aside"), &timed).unwrap();
    }
    mode(&timed, 0o155);
    holds(
        "a list that bars its owner",
        Some("var/timed does not read"),
    );
    mode(&timed, 0o755);
    for shut in [0o700, 0o744] {
        mode(&run, 0o755);
        mode(&var, shut);
        holds(
            "no way in",
            Some(&format!("run/var is closed to others (mode {shut:o})")),
        );
    }
    // The same above the campaign's directory in the store's own place for words, whose names it lists.
    let said = whole.host.dir.join("said");
    mode(&said, 0o711);
    whole.next("2");
    let word = whole.say("KIT-STORE-HOLD", "", 0);
    let told = whole.host.pass();
    assert_eq!(whole.read("a"), "1", "{told}");
    assert!(told.contains("KIT-STORE-HOLD"), "{told}");
    fs::remove_file(word).unwrap();
    mode(&said.join("whole"), 0o711);
    let told = whole.host.pass();
    assert_eq!(whole.read("a"), "1", "{told}");
    assert!(
        told.contains("said/whole is closed to others (mode 711)"),
        "{told}"
    );
    // One that bars this login holds too, and so does a file in its place. Neither is a fault of the host.
    let faultless = |told: &str, says: &str| {
        assert_eq!(whole.read("a"), "1", "{told}");
        assert!(told.contains(says), "{told}");
        let state = json_at(&whole.host.dir.join("store/state.json"));
        let faults = state["faults"].as_object().unwrap();
        assert!(
            !faults.keys().any(|part| part.starts_with("way back")),
            "{faults:?}"
        );
    };
    mode(&said.join("whole"), 0o155);
    faultless(&whole.host.pass(), "said/whole does not read");
    mode(&said.join("whole"), 0o711);
    fs::rename(said.join("whole"), said.join("kept")).unwrap();
    says(said.join("whole"), "").unwrap();
    faultless(&whole.host.pass(), "said/whole is no directory");
    fs::remove_file(said.join("whole")).unwrap();
    fs::rename(said.join("kept"), said.join("whole")).unwrap();
    mode(&said.join("whole"), 0o755);
    let told = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{told}");
}

/// Rejects a store that takes a `FREE` whose text it does not get for one that says nothing more, one that ends a closed mark by its name, and one
/// that goes another way than the name of a place says.
#[test]
fn a_word_whose_text_nobody_gets_neither_frees_nor_ends() {
    let whole = spoken();
    whole.next("2");
    let hold = whole.say("KIT-STORE-HOLD", "", 60);
    let long = whole.say("KIT-STORE-FREE", &"-".repeat(70_000), 0);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1", "{said}");
    fs::remove_file(hold).unwrap();
    fs::remove_file(long).unwrap();
    let past = "KIT-STORE-TIMED-UNTIL-2026-01-01T00:00Z";
    let mark = whole.say(past, "", 0);
    fs::set_permissions(&mark, Permissions::from_mode(0o600)).unwrap();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1", "{said}");
    assert!(
        said.contains(&format!("{past} is closed to others (mode 600)")),
        "{said}"
    );
    fs::remove_file(mark).unwrap();
    // The way to the place of the words leads through a closed directory.
    let words = whole.host.dir.join("store/words");
    fs::remove_file(&words).unwrap();
    let up = whole.host.dir.join("up");
    directory(&up).unwrap();
    std::os::unix::fs::symlink(whole.host.dir.join("said"), up.join("said")).unwrap();
    std::os::unix::fs::symlink(up.join("said"), &words).unwrap();
    fs::set_permissions(&up, Permissions::from_mode(0o700)).unwrap();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1", "{said}");
    assert!(said.contains("up is closed to others (mode 700)"), "{said}");
    fs::set_permissions(&up, Permissions::from_mode(0o755)).unwrap();
    // `kit-store holds` by a name with a link and `..` in it, and by one with `..` alone.
    let run = whole.host.dir.join("run");
    directory(run.join("kit")).unwrap();
    directory(whole.host.dir.join("far/away")).unwrap();
    for dir in ["run", "run/kit", "far", "far/away"] {
        let mode = Permissions::from_mode(0o755);
        fs::set_permissions(whole.host.dir.join(dir), mode).unwrap();
    }
    std::os::unix::fs::symlink("../far/away", run.join("link")).unwrap();
    let hold = whole.host.dir.join("far/hold-lay");
    // A fixed hour is one of the day before, for a file of the first hour of a day.
    let set = format!("hold-lay: a set until {}\n", &ago(-120)[11..16]);
    fs::write(&hold, &set).unwrap();
    fs::set_permissions(&hold, Permissions::from_mode(0o644)).unwrap();
    let holds = |place: &str| {
        let mut call = whole.host.command();
        let out = call
            .current_dir(run.join("kit"))
            .args(["holds", place])
            .output();
        let out = out.unwrap();
        (out.status.code(), text(&out.stdout))
    };
    let (status, said) = holds("../../far/hold-lay");
    assert_eq!(status, Some(1), "{said}");
    assert!(said.contains("a set"), "{said}");
    assert_eq!(holds("../hold-lay").0, Some(0));
    // The way up from the directory of the call is no place of a campaign, so its modes say nothing.
    let mode = |name: &str, mode: u32| {
        fs::set_permissions(run.join(name), Permissions::from_mode(mode)).unwrap();
    };
    mode("kit", 0o700);
    assert_eq!(holds("../hold-lay").0, Some(0));
    assert_eq!(holds("./../hold-lay").0, Some(0));
    // The directory of the call lets this login through no more. Then nobody knows what the way up leads to.
    let store = whole.host.command();
    let mut call = Command::new("sh");
    call.args(["-c", "chmod 000 . && exec \"$0\" holds ../hold-lay"])
        .arg(store.get_program())
        .envs(
            store
                .get_envs()
                .filter_map(|(name, value)| Some((name, value?))),
        )
        .current_dir(run.join("kit"));
    let out = call.output().unwrap();
    let said = text(&out.stdout) + &text(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(
        text(&out.stdout).contains("run/kit does not read"),
        "{said}"
    );
    mode("kit", 0o755);
    // A `..` behind a name can lead past a link or a closed directory, so it holds whatever stands there.
    directory(run.join("side")).unwrap();
    mode("side", 0o755);
    let by_root = run.join("kit/../hold-lay");
    for past in [
        "../link/../hold-lay",
        "../side/../hold-lay",
        "side/../../hold-lay",
        "missing/../hold-lay",
        by_root.to_str().unwrap(),
        "/../hold-lay",
    ] {
        let (status, said) = holds(past);
        assert_eq!(status, Some(1), "{past}: {said}");
        assert!(
            said.contains("not at the head of a relative name"),
            "{past}: {said}"
        );
    }
    // No name leads nowhere, whatever stands in the directory of the call.
    let own = run.join("kit/hold-lay");
    fs::write(&own, &set).unwrap();
    fs::set_permissions(&own, Permissions::from_mode(0o644)).unwrap();
    assert_eq!(holds("hold-lay").0, Some(1));
    assert_eq!(holds("").0, Some(0));
    // A file where the name wants a directory, and a directory that nobody can go through. The kernel says no to each, and so no lay goes by.
    let record = run.join("kit/record");
    fs::write(&record, "run 7\n").unwrap();
    fs::set_permissions(&record, Permissions::from_mode(0o644)).unwrap();
    directory(run.join("kit/shut")).unwrap();
    fs::set_permissions(run.join("kit/shut"), Permissions::from_mode(0o000)).unwrap();
    assert_eq!(holds("record").0, Some(0));
    for barred in ["record/", "record/.", "record/../record", "shut/../record"] {
        let (status, said) = holds(barred);
        assert_eq!(status, Some(1), "{barred}: {said}");
        assert!(said.contains("it holds each lay"), "{barred}: {said}");
    }
    // The campaign's link goes through a file.
    let own = whole.host.dir.join("said/whole");
    let kept = whole.host.dir.join("said/kept");
    fs::rename(&own, &kept).unwrap();
    says(whole.host.dir.join("said/entry"), "").unwrap();
    std::os::unix::fs::symlink("entry/../kept", &own).unwrap();
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1", "{said}");
    fs::remove_file(whole.host.dir.join("said/entry")).unwrap();
    directory(whole.host.dir.join("said/entry")).unwrap();
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
}

/// A hold, and the later word that ends it, come to their place in one go: a driver on another host whose files arrive together, and an intake that
/// is copied with its times. Rejects a hold that counts from its arrival against a word that came with it, and one that an earlier word ends.
#[test]
fn a_hold_and_its_later_word_that_arrive_in_one_go_end_as_they_were_written() {
    for (name, body) in [
        ("KIT-STORE-FREE-my-run-is-over.md", ""),
        ("KIT-STORE-REST-2.md", "rest: camp 2\n"),
    ] {
        let whole = spoken();
        whole.next("2");
        whole.puts(
            "KIT-STORE-HOLD-my-run.md",
            "my run reads these files\n",
            600,
        );
        whole.puts(name, body, 120);
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "2", "{name}: {said}");
        // The same files under other entries, all in one go, as `cp -a` or a list that is laid anew brings them.
        let place = whole.host.dir.join("said/whole");
        let next = whole.host.dir.join("said/next");
        let copy = Command::new("cp").arg("-a").args([&place, &next]).status();
        assert!(copy.unwrap().success());
        fs::remove_dir_all(&place).unwrap();
        fs::rename(&next, &place).unwrap();
        if name.contains("REST") {
            whole.puts(name, "rest: camp 3\n", 120);
        }
        whole.next("3");
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "3", "{name}: {said}");
        // A hold with a later text holds, though it came in the same go.
        fs::remove_file(place.join("KIT-STORE-HOLD-my-run.md")).unwrap();
        whole.puts("KIT-STORE-HOLD-next.md", "the next run\n", 60);
        whole.puts(name, "rest: camp 4\n", 120);
        whole.next("4");
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "3", "{name}: {said}");
    }
}

/// A word on an earlier hold was seen first, and a later one arrives with its old time behind a new hold. Rejects a store that asks the one with the latest text alone.
#[test]
fn each_rest_that_names_the_release_can_end_a_hold() {
    let whole = spoken();
    whole.next("2");
    whole.puts("KIT-STORE-REST-first.md", "rest: camp 3\n", HOUR);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    std::thread::sleep(Duration::from_millis(1100));
    whole.puts(
        "KIT-STORE-HOLD-my-run.md",
        "my run reads these files\n",
        3 * HOUR,
    );
    whole.next("3");
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
    std::thread::sleep(Duration::from_millis(1100));
    whole.puts("KIT-STORE-REST-second.md", "rest: camp 3\n", 2 * HOUR);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "3", "{said}");
}
