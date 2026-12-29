use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::os::unix::fs::{symlink, MetadataExt};
use std::sync::Mutex;
use std::time::Instant;

fn call(host: &Host, words: &[&str]) -> Command {
    let mut call = host.command();
    call.args(["--no-units", "--top", &host.path("store")])
        .args(["--host", "made-host"])
        .args(words);
    call
}

fn under(ahead: &[&str], call: &Command) -> Output {
    let mut all = Command::new(ahead[0]);
    let given = call.get_envs();
    all.args(&ahead[1..])
        .arg(call.get_program())
        .args(call.get_args())
        .envs(given.filter_map(|(name, value)| Some((name, value?))))
        .stdin(Stdio::null());
    all.output().unwrap()
}

fn limited(limits: &str, call: &Command) -> Output {
    // Children inherit an ignored SIGXFSZ disposition, so `limited` restores the default action.
    let ahead = ["env", "--default-signal=XFSZ", "sh", "-c"];
    let run = format!("{limits}; exec \"$@\"");
    under(&[&ahead[..], &[&run, "sh"]].concat(), call)
}

const FEW_OPEN: &str = "ulimit -n 64";
const SMALL_FILES: &str = "ulimit -f 64; ulimit -c 0";

fn too_deep(place: &Path) {
    directory(place.join("d/".repeat(80))).unwrap();
}

fn starts(host: &Host, program: &str) -> String {
    match Command::new(host.dir.join(program)).arg("x").output() {
        Err(why) if why.kind() == ErrorKind::NotFound => "nothing".into(),
        out => text(&out.unwrap().stdout),
    }
}

fn told(host: &Host) -> Value {
    json_at(&host.dir.join("channel/hosts/made-host.json"))
}

fn verdicts(host: &Host) -> Vec<String> {
    let told = told(host);
    let trials = told["trials"].as_array().unwrap().iter();
    let word = |trial: &Value| trial["verdict"].as_str().unwrap().to_owned();
    trials.map(word).collect()
}

fn staged(host: &Host, body: &str) {
    let [channel, key] = ["channel.json", "key"].map(|name| host.path(name));
    host.ok(&["sign", &channel, &key, "tool"]);
    let tree = host.made("staged", body);
    let words = ["ship", &channel, &key, "tool", "v1", &tree, "says"];
    let stages = ["--stages", "made-host / *", "--uses", "1"];
    host.ok(&[&words[..], &stages].concat());
}

const ENDED_PROCESS: u32 = u32::MAX;

fn bare() -> Host {
    let host = Host::bare();
    host.own("own");
    host.join_file("made", "v1", &json!({"says": "says"}));
    let more = host.dir.join("more.json");
    fs::copy(host.dir.join("made.json"), &more).unwrap();
    let link = json!(host.path("work/more"));
    change(&more, |join| {
        join["links"].as_array_mut().unwrap().push(link.clone());
    });
    for link in ["work/kit", "work/more"] {
        symlink("mine", host.dir.join(link)).unwrap();
    }
    host.ship("echo release one \"$@\"");
    host
}

fn went_back(host: Host) -> Host {
    host.pass();
    host.ship("echo release two \"$@\"");
    host.pass();
    let [channel, key] = ["channel.json", "key"].map(|name| host.path(name));
    host.ok(&["sign", &channel, &key, "tool"]);
    host.top(&["go-back", "made", "tool", "1", "two is slow"], 0);
    host.pass();
    host
}

fn there() -> (Host, PathBuf) {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    script(&host.dir.join("there/tool"), "echo there \"$@\"");
    let file = host.dir.join("there.json");
    let join = json!({"campaign": "there", "kit": "tool", "contract": "v1", "checks": {"says": "says"},
        "programs": {host.path("there/tool"): "bin/tool"}, "links": [host.path("there/kit")]});
    fs::write(&file, join.to_string()).unwrap();
    (host, file)
}

fn killed_at_its_program(host: &Host, file: &str, program: &str) {
    let (program, aside) = (host.dir.join(program), host.dir.join("aside"));
    fs::rename(&program, &aside).unwrap();
    let slow_to_sum = fs::File::create(&program).unwrap();
    slow_to_sum.set_len(1 << 40).unwrap();
    let mode = Permissions::from_mode(0o755);
    slow_to_sum.set_permissions(mode).unwrap();
    let names = json_at(Path::new(file));
    let [campaign, kit] = ["campaign", "kit"].map(|name| names[name].as_str().unwrap());
    let record = host.dir.join(format!("store/joins/{campaign}.{kit}.json"));
    let written = || {
        let seen = record.metadata().ok()?;
        Some((seen.ino(), seen.mtime(), seen.mtime_nsec()))
    };
    let before = written();
    let mut join = call(host, &["join", file]).spawn().unwrap();
    let open = format!("/proc/{}/fd", join.id());
    let sums = || {
        let open = fs::read_dir(&open).into_iter().flatten().flatten();
        let mut open = open.filter_map(|fd| fs::read_link(fd.path()).ok());
        written() != before && open.any(|at| at == program)
    };
    let begun = Instant::now();
    while !sums() && begun.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(5));
    }
    let summed = sums();
    join.kill().unwrap();
    assert_eq!(join.wait().unwrap().signal(), Some(9));
    assert!(summed);
    fs::rename(&aside, &program).unwrap();
}

fn killed_among_its_checks(host: &Host, file: &Path) {
    let large = format!("exit 0 # {}", "x".repeat(100_000));
    script(&host.dir.join("large"), &large);
    change(file, |join| join["checks"] = json!({"says": "large"}));
    let join = call(host, &["join", file.to_str().unwrap()]);
    let out = limited(SMALL_FILES, &join);
    let too_large = 25;
    assert_eq!(out.status.signal(), Some(too_large), "{out:?}");
}

#[test]
fn a_join_that_fails_leaves_the_campaign_as_it_was_and_a_corrected_one_stands() {
    for broken in ["a file", "below a file", "its own program", "programs"] {
        let (host, file) = there();
        let join = json_at(&file);
        fs::write(host.dir.join("there/notes"), "mine").unwrap();
        let link = host.dir.join("there/kit");
        symlink(host.dir.join("store/store/there.tool/kit"), &link).unwrap();
        let made = link.symlink_metadata().unwrap().ino();
        let links = |path: &str| {
            let link = json!(host.path(path));
            change(&file, |join| {
                join["links"].as_array_mut().unwrap().push(link.clone())
            });
        };
        match broken {
            "a file" => links("there/notes"),
            "below a file" => links("there/notes/kit"),
            "its own program" => links("there/tool.own"),
            _ => change(&file, |join| {
                join["programs"][host.path("there/tool-2")] = json!("bin/tool");
            }),
        }
        let words = ["join", file.to_str().unwrap()];
        let said = host.top(&words, 1);
        let why = match broken {
            "its own program" => "the join names this path too",
            _ => "nothing of this campaign changed",
        };
        assert!(said.contains(why), "{broken}: {said}");
        assert_eq!(starts(&host, "there/tool"), "there x");
        assert!(!host.dir.join("there/tool.own").exists());
        assert_eq!(link.symlink_metadata().unwrap().ino(), made, "{broken}");
        host.pass();
        fs::write(&file, join.to_string()).unwrap();
        host.top(&words, 0);
        assert_eq!(starts(&host, "there/tool"), "release one x");
    }
}

#[test]
fn a_join_takes_no_path_of_another_join_by_either_name_of_a_program() {
    let host = Host::bare();
    host.top(&["setup", &host.path("channel.json")], 0);
    let [program, other] = ["there/tool", "there/other"].map(|name| host.path(name));
    script(Path::new(&program), "echo there");
    script(Path::new(&other), "echo other \"$@\"");
    let own = |program: &str| format!("{program}.own");
    let rows = [
        ("one", "links", json!([own(&program)]), None),
        ("two", "programs", json!({program: "bin/tool"}), Some("one")),
        ("three", "programs", json!({&other: "bin/tool"}), None),
        (
            "four",
            "programs",
            json!({own(&other): "bin/tool"}),
            Some("three"),
        ),
    ];
    for (campaign, field, value, holder) in rows {
        let file = host.dir.join("join.json");
        let mut join = json!({"campaign": campaign, "kit": "tool", "contract": "v1", "checks": {"says": "says"}});
        join[field] = value;
        fs::write(&file, join.to_string()).unwrap();
        let words = ["join", file.to_str().unwrap()];
        let said = host.top(&words, holder.is_some().into());
        let why = format!("belongs to the join of {}/tool", holder.unwrap_or_default());
        assert_eq!(said.contains(&why), holder.is_some(), "{said}");
    }
    assert_eq!(starts(&host, "there/other"), "other x");
}

const HELD: &str = "it has not ended, so the campaign takes no new release. Run it again";

#[test]
fn a_first_join_that_was_killed_holds_up_no_report_and_each_call_ends_it() {
    for (at, next) in [
        ("its checks", "pass"),
        ("its checks", "join"),
        ("its checks", "leave"),
        ("its checks", "remove"),
        ("its program", "join"),
        ("its program", "leave"),
        ("its program", "remove"),
    ] {
        let (host, file) = there();
        let name = file.to_str().unwrap();
        match at {
            "its checks" => killed_among_its_checks(&host, &file),
            _ => killed_at_its_program(&host, name, "there/tool"),
        }
        assert_eq!(starts(&host, "there/tool"), "there x");
        if next == "pass" || at == "its program" {
            let (said, told) = (host.pass(), told(&host).to_string());
            for said in [said, told] {
                let made = "made tool: runs release 1, the newest";
                assert!(said.contains(made), "{at}: {said}");
                assert_eq!(said.contains(HELD), at == "its program", "{said}");
                assert_eq!(said.contains("there"), at == "its program", "{said}");
            }
            assert_eq!(starts(&host, "there/tool"), "there x");
        }
        let own = host.dir.join("there/tool.own");
        let mine = || fs::read_to_string(&own).is_ok_and(|text| text == "the campaign's");
        if at == "its program" && next != "remove" {
            fs::write(&own, "the campaign's").unwrap();
            let said = host.top(&["join", name], 1);
            let why = "a file of this name stands already";
            assert!(said.contains(why) && mine(), "{said}");
            if next == "join" {
                fs::remove_file(&own).unwrap();
            }
        }
        let (words, says) = match next {
            "leave" => (vec!["leave", "there", "tool"], "there x"),
            "remove" => (vec!["remove"], "there x"),
            _ => (vec!["join", name], "release one x"),
        };
        host.top(&words, 0);
        assert_eq!(starts(&host, "there/tool"), says, "{at}: {next}");
        assert_eq!(mine(), (at, next) == ("its program", "leave"));
        assert_eq!(own.exists() && !mine(), says == "release one x");
    }
}

#[test]
fn a_join_without_a_change_that_was_killed_leaves_a_failed_trial_failed() {
    let host = Host::new();
    let [made, fails] = ["made.json", "fails"].map(|name| host.path(name));
    let used = format!("[ ! -e {fails} ] || exit 3; echo 5");
    script(&host.dir.join("used"), &used);
    change(Path::new(&made), |join| join["used"] = "used".into());
    host.ship("echo release one \"$@\"");
    host.top(&["join", &made], 0);
    staged(&host, "echo release two \"$@\"");
    fs::write(&fails, "").unwrap();
    host.pass();
    fs::remove_file(&fails).unwrap();
    let verdict = || told(&host)["trials"][0]["verdict"].clone();
    assert_eq!(verdict(), "failed");
    killed_at_its_program(&host, &made, "work/tool");
    let said = host.pass();
    assert!(!said.contains(HELD), "{said}");
    host.top(&["join", &made], 0);
    assert_eq!(verdict(), "failed");
}

#[test]
fn a_renewal_that_was_killed_fails_no_trial_and_a_stop_reaches_its_campaign() {
    let host = Host::new();
    let [channel, key, made] = ["channel.json", "key", "made.json"].map(|name| host.path(name));
    let counts = |used: Option<&str>| change(Path::new(&made), |join| join["used"] = json!(used));
    host.ship("echo release one \"$@\"");
    script(&host.dir.join("used"), "exit 3");
    for used in [Some("used"), None] {
        counts(used);
        host.top(&["join", &made], 0);
    }
    staged(&host, "echo release two \"$@\"");
    host.pass();
    assert_eq!(host.start(), "release two x");
    script(&host.dir.join("used"), "echo 5");
    counts(Some("used"));
    for _ in 0..2 {
        killed_at_its_program(&host, &made, "work/tool");
    }
    let said = host.pass();
    assert!(said.contains(HELD), "{said}");
    let trials = &told(&host)["trials"];
    assert_eq!(trials[0]["verdict"], "waits", "{trials}");
    let said = host.ok(&["advance", &channel, &key]);
    assert!(said.contains("its `join` here has not ended"), "{said}");
    host.ok(&["stop", &channel, &key, "tool", "2", "two is slow"]);
    host.pass();
    assert_eq!(host.start(), "release one x");
}

#[test]
fn a_stop_with_nothing_behind_it_is_named_while_a_renewed_join_has_not_ended() {
    let host = Host::new();
    let [channel, key, made] = ["channel.json", "key", "made.json"].map(|name| host.path(name));
    host.ship("echo release one \"$@\"");
    staged(&host, "echo release two \"$@\"");
    let mut head = body(&host.dir.join("channel/head.json"));
    let row = head["kits"]["tool"].as_object_mut().unwrap();
    row["stands"] = Value::Null;
    row.remove("earlier");
    sign_head(&host, &head);
    host.pass();
    assert_eq!(host.start(), "release two x");
    script(&host.dir.join("used"), "echo 5");
    change(Path::new(&made), |join| join["used"] = "used".into());
    killed_at_its_program(&host, &made, "work/tool");
    host.ok(&["stop", &channel, &key, "tool", "2", "two is slow"]);
    let stands = |later: &str| {
        let said = host.pass();
        let held = format!("so this host keeps it until the next release{later}");
        assert!(said.contains(HELD) && said.contains(&held), "{said}");
        assert!(said.contains("Release 2 was stopped at "), "{said}");
        assert_eq!(host.start(), "release two x");
    };
    stands("");
    staged(&host, "echo release three \"$@\"");
    stands(". Release 3 comes in once a `join` has ended");
    host.top(&["join", &made], 0);
    let said = host.pass();
    assert_eq!(host.start(), "release three x", "{said}");
}

#[test]
fn a_way_back_that_a_killed_renewal_kept_out_is_taken_behind_the_join_that_stood() {
    let host = Host::new();
    let [channel, key, made] = ["channel.json", "key", "made.json"].map(|name| host.path(name));
    let first = fs::read(&made).unwrap();
    host.ship("echo release one \"$@\"");
    host.pass();
    staged(&host, "echo release two \"$@\"");
    host.pass();
    change(Path::new(&made), |join| join["contract"] = "v2".into());
    host.top(&["join", &made], 0);
    // A kill after the policy write but before the final join record write leaves `joining` set to `true`.
    let record = host.dir.join("store/joins/made.tool.json");
    change(&record, |laid| laid["joining"] = true.into());
    host.ok(&["stop", &channel, &key, "tool", "2", "two is slow"]);
    let said = host.pass();
    let line = "two is slow. Release 1 comes in once a `join` has ended";
    assert!(said.contains(HELD) && said.contains(line), "{said}");
    assert_eq!(host.start(), "own x");
    fs::write(&made, first).unwrap();
    let said = host.top(&["join", &made], 0);
    assert_eq!(host.start(), "release one x", "{said}");
}

#[test]
fn a_renewal_that_fails_among_its_checks_takes_no_release_until_the_same_join_has_ended() {
    for (blocked, contract, runs) in [("used", "v1", "release two x"), ("own/a", "v2", "own x")] {
        let host = Host::new();
        let join = ["join", &host.path("made.json")];
        script(&host.dir.join("says"), "! grep -q two \"$TREE/bin/tool\"");
        host.top(&join, 0);
        host.ship("echo release one \"$@\"");
        host.pass();
        script(&host.dir.join("used"), "echo 0");
        script(&host.dir.join("speaks"), "test -x \"$TREE/bin/tool\"");
        change(Path::new(join[1]), |join| {
            join["checks"] = json!({"says": "speaks"});
            join["used"] = "used".into();
            join["contract"] = contract.into();
        });
        let place = host.dir.join("store/checks/made/tool").join(blocked);
        too_deep(&place);
        let out = limited(FEW_OPEN, &call(&host, &join));
        let said = text(&out.stderr);
        let why = "takes no new release until a `join` has ended. Run it again";
        assert!(said.contains(why), "{blocked}: {said}");
        host.ship("echo release two \"$@\"");
        let said = host.pass();
        assert!(said.contains(HELD), "{blocked}: {said}");
        assert_eq!(host.start(), "release one x", "{blocked}");
        if blocked == "used" {
            fs::remove_dir_all(&place).unwrap();
        }
        host.top(&join, 0);
        assert!(!place.is_dir());
        assert!(!host.pass().contains(HELD), "{blocked}");
        assert_eq!(host.start(), runs, "{blocked}");
    }
}

#[test]
fn a_release_that_arrives_during_a_renewed_join_is_joined_by_its_new_form() {
    let host = renewing();
    let join = ["join", &host.path("other.json")];
    let out = limited(SMALL_FILES, &call(&host, &join));
    assert!(!out.status.success(), "{out:?}");
    let page = || fs::read_to_string(host.dir.join("camp/LEAD.md")).unwrap();
    let said = host.pass();
    let why = "Release 2 comes in once a `join` has ended";
    assert!(said.contains(HELD) && said.contains(why), "{said}");
    assert_eq!(page(), "read this\n");
    host.top(&join, 0);
    let said = host.pass();
    assert_eq!(page(), "read that\n", "{said}");
}

#[test]
fn a_join_behind_a_lost_record_loses_no_former_text_of_a_file() {
    let whole = Whole::new();
    let host = &whole.host;
    let page = whole.at("page");
    fs::write(&page, "mine\n").unwrap();
    fs::set_permissions(&page, Permissions::from_mode(0o644)).unwrap();
    for text in ["mine\n", "of the kit\n"] {
        whole.ship(&[("LEAD.md", "read this\n"), ("page", text)]);
        host.pass();
    }
    assert_eq!(whole.read("page"), "of the kit\n");
    fs::remove_file(host.dir.join("store/joins/whole.camp.json")).unwrap();
    let file = host.dir.join("whole.json");
    script(
        &host.dir.join("ready"),
        &format!("exit 0 # {}", "x".repeat(100_000)),
    );
    change(&file, |join| join["ready"] = "ready".into());
    let out = limited(SMALL_FILES, &call(host, &["join", file.to_str().unwrap()]));
    assert!(!out.status.success(), "{out:?}");
    assert!(host.pass().contains(HELD));
    let said = host.top(&["leave", "whole", "camp"], 0);
    let (_, former) = said.split_once("Their former text lies in ").expect(&said);
    let former = Path::new(former.lines().next().unwrap()).join("page");
    assert_eq!(fs::read_to_string(former).unwrap(), "mine\n");
}

#[test]
fn a_join_without_a_tree_behind_a_lost_record_of_one_changes_nothing() {
    let whole = Whole::new();
    let host = &whole.host;
    whole.ship(&[("LEAD.md", "read this\n")]);
    host.pass();
    fs::remove_file(host.dir.join("store/joins/whole.camp.json")).unwrap();
    let link = host.dir.join("near");
    symlink("mine", &link).unwrap();
    let file = host.dir.join("whole.json");
    let first = fs::read(&file).unwrap();
    change(&file, |join| {
        let mut links = json!({"links": [link]});
        for name in ["campaign", "kit", "contract", "checks"] {
            links[name] = join[name].take();
        }
        *join = links;
    });
    let join = ["join", file.to_str().unwrap()];
    let said = host.top(&join, 1);
    assert!(said.contains("Join with its `tree` first"), "{said}");
    assert!(!host.dir.join("store/joins/whole.camp.json").exists());
    assert_eq!(fs::read_link(&link).unwrap(), Path::new("mine"));
    fs::write(&file, first).unwrap();
    host.top(&join, 0);
    let said = host.top(&["leave", "whole", "camp"], 0);
    assert!(said.contains("stay in"), "{said}");
    assert!(!host.pass().contains("whole"));
}

#[test]
fn a_join_behind_a_lost_record_keeps_the_starts_and_the_release_of_the_earlier_one() {
    let host = whole();
    host.start();
    let at = |name: &str| host.dir.join(name);
    let tree = fs::canonicalize(at("work/kit")).unwrap();
    fs::remove_file(at("store/joins/made.tool.json")).unwrap();
    fs::rename(at("work/tool.own"), at("work/tool")).unwrap();
    fs::remove_file(at("work/kit")).unwrap();
    killed_among_its_checks(&host, &at("made.json"));
    assert!(host.pass().contains(HELD));
    host.top(&["leave", "made", "tool"], 0);
    let mut kept = fs::read_dir(at("state/store")).unwrap();
    assert!(kept.any(|dir| dir.unwrap().path().join("uses.jsonl").exists()));
    host.pass();
    assert!(tree.join("bin/tool").exists());
}

#[test]
fn a_renewed_join_that_has_not_ended_moves_no_directory() {
    let whole = moving_from(&[("a", "1"), ("b", "1")]);
    let host = &whole.host;
    let file = host.dir.join("whole.json");
    whole.fold("kit.2", &[]);
    whole.points(whole.at("kit.1").to_str().unwrap());
    let later = format!("echo {}", whole.at("kit.2").display());
    script(&host.dir.join("later"), &later);
    script(&host.dir.join("ends"), "exit 1");
    change(&file, |join| {
        join["tree_from"] = "later".into();
        join["ends"] = "ends".into();
    });
    let blocked = host.dir.join("store/checks/whole/camp/ends");
    directory(&blocked).unwrap();
    let join = ["join", file.to_str().unwrap()];
    host.top(&join, 1);
    let record = host.dir.join("store/joins/whole.camp.json");
    let stands = || {
        let tree = json_at(&record)["join"]["tree"].clone();
        PathBuf::from(tree.as_str().unwrap())
            .file_name()
            .unwrap()
            .to_owned()
    };
    for _ in 0..3 {
        let said = host.pass();
        assert!(said.contains("once its `join` has ended"), "{said}");
        assert_eq!(stands(), "kit.1");
    }
    fs::remove_dir(&blocked).unwrap();
    host.top(&join, 0);
    host.pass();
    assert_eq!(stands(), "kit.2");
}

#[test]
fn a_launcher_that_does_not_read_is_no_program_of_the_campaign() {
    let host = whole();
    let at = |name: &str| host.dir.join(name);
    fs::remove_file(at("store/joins/made.tool.json")).unwrap();
    fs::remove_file(at("work/tool.own")).unwrap();
    fs::set_permissions(at("work/tool"), Permissions::from_mode(0o111)).unwrap();
    let said = host.top(&["join", &host.path("made.json")], 1);
    let why = "Permission denied (os error 13); nothing of this campaign changed";
    assert!(said.contains(why), "{said}");
    assert!(at("store/store/made.tool/subscriptions/made/tool").exists());
    let said = host.top(&["remove"], 1);
    assert!(said.contains("the record of its join is lost"), "{said}");
}

#[test]
fn a_setup_waits_for_another_one_that_lays_units() {
    let login = Login::new();
    let units = login.unit("").parent().unwrap().to_owned();
    directory(&units).unwrap();
    let turn = fs::File::open(&units).unwrap();
    turn.lock().unwrap();
    std::thread::scope(|scope| {
        let setup = scope.spawn(|| login.setup());
        std::thread::sleep(Duration::from_secs(1));
        let laid = login.unit(".timer").exists();
        let ended = setup.is_finished();
        drop(turn);
        setup.join().unwrap();
        assert!(!laid && !ended);
    });
    assert!(login.unit(".timer").exists());
}

#[test]
fn a_revision_that_no_lay_has_taken_yet_waits_for_the_end_of_a_renewed_join() {
    let whole = driven();
    let host = &whole.host;
    let made = |page: &str| {
        let files = [("LEAD.md", "read this\n"), ("ops/tick", TICK)];
        whole.made(&[&files[..], &[("page", page)]].concat())
    };
    whole.ship_tree(&made("one\n"), &[]);
    whole.go();
    let own = made("mine\n");
    host.top(&["revise", "whole", "camp", own.to_str().unwrap()], 0);
    let file = host.dir.join("ready");
    let ready = fs::read_to_string(&file).unwrap() + &format!("# {}", "x".repeat(100_000));
    script(&file, &ready);
    let join = ["join", &host.path("whole.json")];
    let out = limited(SMALL_FILES, &call(host, &join));
    assert!(!out.status.success(), "{out:?}");
    assert!(whole.go().contains(HELD));
    assert_eq!(whole.read("page"), "one\n");
    host.top(&join, 0);
    whole.go();
    assert_eq!(whole.read("page"), "mine\n");
}

#[test]
fn a_timed_revision_waits_for_the_end_of_a_renewed_join() {
    let whole = Whole::new();
    let host = &whole.host;
    whole.renew(&[("revise_after_minutes", 0.into())]);
    whole.ship(&[
        ("LEAD.md", "read this\n"),
        ("page", "one\n"),
        ("ops/tick", TICK),
    ]);
    host.pass();
    let file = host.dir.join("whole.json");
    script(
        &host.dir.join("ready"),
        &format!("exit 0 # {}", "x".repeat(100_000)),
    );
    change(&file, |join| join["ready"] = "ready".into());
    let join = ["join", file.to_str().unwrap()];
    let out = limited(SMALL_FILES, &call(host, &join));
    assert!(!out.status.success(), "{out:?}");
    fs::write(whole.at("page"), "mine\n").unwrap();
    let revised = || {
        let passes = [(); 3].map(|()| {
            change(&host.dir.join("store/state.json"), |state| {
                state["read_at"] = ago(20).into()
            });
            host.pass()
        });
        passes[2].contains("own revision 1")
    };
    assert!(!revised());
    host.top(&join, 0);
    assert!(revised());
}

#[test]
fn a_kit_beside_the_stores_own_program_is_a_campaign_like_another() {
    let host = Host::new();
    host.top(&["leave", "made", "tool"], 0);
    let file = host.dir.join("made.json");
    change(&file, |join| join["campaign"] = "this-host".into());
    host.top(&["join", file.to_str().unwrap()], 0);
    killed_among_its_checks(&host, &file);
    assert!(host.pass().contains(HELD));
}

#[test]
fn a_program_whose_other_name_is_too_long_joins_nothing() {
    let (host, file) = there();
    let program = host.dir.join("there").join("a".repeat(252));
    fs::rename(host.dir.join("there/tool"), &program).unwrap();
    change(&file, |join| {
        join["programs"] = json!({program.to_str().unwrap(): "bin/tool"})
    });
    let said = host.top(&["join", file.to_str().unwrap()], 1);
    assert!(said.contains("nothing of this campaign changed"), "{said}");
    host.top(&["remove"], 0);
    assert!(!host.dir.join("store").exists());
}

#[test]
fn a_revision_waits_for_the_end_of_a_renewed_join() {
    let host = Host::new();
    let made = host.path("made.json");
    let join = ["join", &*made];
    let revise = |name: &str, status: i32| {
        let tree = host.made(name, "echo unchecked \"$@\"");
        host.top(&["revise", "made", "tool", &tree], status)
    };
    let refuses = "! grep -q unchecked \"$TREE/bin/tool\"";
    let large = format!("{refuses} # {}", "x".repeat(100_000));
    for (name, body) in [("refuses", refuses), ("passes", "true"), ("large", &large)] {
        script(&host.dir.join(name), body);
    }
    let checks = |first: &str, second: &str| {
        let checks = json!({"first": first, "second": second});
        change(Path::new(&made), |join| join["checks"] = checks.clone());
    };
    checks("refuses", "passes");
    host.top(&join, 0);
    let out = host.ship_as("echo release one \"$@\"", "v1", "first,second");
    assert!(out.status.success(), "{out:?}");
    host.pass();
    revise("one", 0);
    assert_eq!(host.start(), "release one x");
    checks("passes", "large");
    let out = limited(SMALL_FILES, &call(&host, &join));
    assert!(!out.status.success(), "{out:?}");
    assert!(host.pass().contains(HELD));
    assert_eq!(host.start(), "release one x");
    let said = revise("another", 1);
    assert!(said.contains("the join did not finish"), "{said}");
    host.top(&join, 0);
    assert!(!host.pass().contains(HELD));
    assert_eq!(host.start(), "release one x");
}

#[test]
fn a_leave_that_cannot_end_gives_nothing_back() {
    for missing in [
        "the archive",
        "the store",
        "the log",
        "the place of a program",
        "the place of a link",
        "a program",
    ] {
        let host = whole();
        let at = |name: &str| host.dir.join(name);
        script(&at("near/tool"), "echo another \"$@\"");
        let [another, far] = ["near/tool", "far/kit"].map(|name| host.path(name));
        directory(at("far")).unwrap();
        change(&at("made.json"), |join| {
            join["programs"][&another] = "bin/tool".into();
            join["links"].as_array_mut().unwrap().push(json!(far));
        });
        host.top(&["join", &host.path("made.json")], 0);
        assert_eq!(starts(&host, "near/tool"), "release one x");
        let log = "store/store/made.tool/subscriptions/made/tool/uses.jsonl";
        let moved: &[&str] = match missing {
            "the archive" | "a program" => &[],
            "the store" => &["store/store/made.tool", "store/checks/made"],
            "the log" => &[log],
            "the place of a link" => &["far"],
            _ => &["near"],
        };
        let away = |n: usize| host.dir.join(format!("away-{n}"));
        for (n, place) in moved.iter().enumerate() {
            fs::rename(at(place), away(n)).unwrap();
        }
        let mut limits = ":";
        match missing {
            "the archive" => fs::write(at("state"), "").unwrap(),
            "the log" => directory(at(log)).unwrap(),
            "the place of a program" => symlink("near", at("near")).unwrap(),
            "the place of a link" => symlink("far", at("far")).unwrap(),
            "a program" => {
                let large = format!("echo own \"$@\" # {}", "x".repeat(100_000));
                script(&at("work/tool.own"), &large);
                host.own("by hand");
                limits = SMALL_FILES;
            }
            _ => {}
        }
        let leave = ["leave", "made", "tool"];
        let out = limited(limits, &call(&host, &leave));
        assert!(!out.status.success(), "{missing}: {out:?}");
        let keeps = at("state").is_dir();
        assert_eq!(keeps, missing == "a program", "{missing}");
        match missing {
            "the archive" => fs::remove_file(at("state")).unwrap(),
            "the log" => fs::remove_dir(at(log)).unwrap(),
            "the place of a program" => fs::remove_file(at("near")).unwrap(),
            "the place of a link" => fs::remove_file(at("far")).unwrap(),
            _ => {}
        }
        for (n, place) in moved.iter().enumerate() {
            fs::rename(away(n), at(place)).unwrap();
        }
        let link = fs::read_to_string(at("work/kit/bin/tool")).unwrap();
        assert!(link.contains("release one"), "{missing}: {link}");
        assert_eq!(starts(&host, "near/tool"), "release one x", "{missing}");
        host.top(&leave, 0);
        assert_eq!(starts(&host, "near/tool"), "another x", "{missing}");
        let by_hand = missing == "a program";
        assert_eq!(host.start(), ["own x", "by hand x"][usize::from(by_hand)]);
        assert_eq!(fs::read_link(at("work/kit")).unwrap(), Path::new("mine"));
        assert!(!at("far/kit").is_symlink(), "{missing}");
    }
}

#[test]
fn a_leave_keeps_a_file_that_the_campaign_put_beside_its_program() {
    let (host, file) = there();
    host.top(&["join", file.to_str().unwrap()], 0);
    let [program, own] = ["there/tool", "there/tool.own"].map(|name| host.dir.join(name));
    fs::rename(&own, &program).unwrap();
    fs::write(&own, "the campaign's").unwrap();
    let said = host.top(&["leave", "there", "tool"], 0);
    let why = "there/tool.own reads otherwise than the program that the store took and stays";
    assert!(said.contains(why), "{said}");
    assert_eq!(fs::read_to_string(&own).unwrap(), "the campaign's");
    assert_eq!(starts(&host, "there/tool"), "there x");
}

#[test]
fn a_leave_ends_where_both_a_launcher_and_its_program_were_changed() {
    let (host, file) = there();
    host.top(&["join", file.to_str().unwrap()], 0);
    script(&host.dir.join("there/tool"), "echo by hand \"$@\"");
    fs::remove_file(host.dir.join("there/tool.own")).unwrap();
    let said = host.top(&["leave", "there", "tool"], 0);
    assert!(said.contains("was changed by hand and stays"), "{said}");
    assert_eq!(starts(&host, "there/tool"), "by hand x");
}

#[test]
fn a_leave_keeps_what_a_start_behind_a_changed_launcher_still_writes() {
    let (host, file) = there();
    host.top(&["join", file.to_str().unwrap()], 0);
    script(&host.dir.join("there/tool"), "echo by hand");
    let own = host.dir.join("there/tool.own");
    let archived = || {
        let dir = fs::read_dir(host.dir.join("state/store")).ok()?.next()?;
        let programs = dir.unwrap().path().join("programs");
        let to = programs.join(own.with_extension("").strip_prefix("/").unwrap());
        fs::read_to_string(to).ok().filter(|text| !text.is_empty())
    };
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let begun = Instant::now();
            while archived().is_none() && begun.elapsed() < Duration::from_secs(60) {
                std::thread::sleep(Duration::from_millis(1));
            }
            let mut own = fs::File::options().append(true).open(&own).unwrap();
            own.write_all(b"# later\n").unwrap();
        });
        host.top(&["leave", "there", "tool"], 0);
    });
    assert!(archived().unwrap().ends_with("# later\n"));
    assert!(!own.exists());
}

#[test]
fn a_leave_that_cannot_change_the_state_of_the_store_has_not_ended() {
    let host = whole();
    let [state, aside] = ["store/state.json", "aside"].map(|name| host.dir.join(name));
    let leave = |status| host.top(&["leave", "made", "tool"], status);
    change(&state, |state| {
        state["held"]["made/tool"] = "a stop".into();
        state["installed"]["made/tool"] = json!({"release": 2, "digest": "", "manifest": "", "at": "", "ready": true, "tries": 1});
        state["known"]["made/tool"] = json!({"serial": 1, "read": "", "ends": "", "active": null, "waits": null, "briefs": {}});
    });
    fs::rename(&state, &aside).unwrap();
    directory(&state).unwrap();
    leave(1);
    fs::remove_dir(&state).unwrap();
    fs::rename(&aside, &state).unwrap();
    leave(0);
    let state = json_at(&state);
    for name in ["held", "installed", "known"] {
        assert!(state[name]["made/tool"].is_null(), "{name}");
    }
}

#[test]
fn a_leave_behind_an_activation_that_was_cut_off_brings_no_program_of_the_campaign_back() {
    for cut in ["the leave", "the close"] {
        let host = closed();
        let [tool, own] = ["work/tool", "work/tool.own"].map(|name| host.dir.join(name));
        if cut == "the leave" {
            fs::remove_file(&tool).unwrap();
        } else {
            let open = fs::read_to_string(&tool).unwrap();
            change(&host.dir.join("store/joins/made.tool.json"), |laid| {
                let held = &mut laid["programs"][tool.to_str().unwrap()];
                held["closed"]["before"] = open.clone().into();
                held["text"] = "the closed form".into();
            });
        }
        let said = host.top(&["leave", "made", "tool"], 0);
        assert!(
            said.contains("starts nothing of tool from now on"),
            "{said}"
        );
        assert!(!said.contains("changed by hand"), "{cut}: {said}");
        let line = "work/tool is gone, since the campaign's own program speaks other messages than its peers. That one is ";
        let (_, kept) = said.split_once(line).unwrap();
        let mut kept = Command::new(kept.lines().next().unwrap());
        assert_eq!(text(&kept.arg("x").output().unwrap().stdout), "own x");
        assert!(!tool.exists() && !own.exists(), "{cut}");
    }
}

#[test]
fn a_join_behind_an_activation_puts_back_the_launcher_that_a_cut_leave_took() {
    for archived in [false, true] {
        let host = closed();
        let [tool, own] = ["work/tool", "work/tool.own"].map(|name| host.dir.join(name));
        fs::remove_file(&tool).unwrap();
        if archived {
            fs::remove_file(&own).unwrap();
        }
        host.top(&["join", &host.path("made.json")], 0);
        assert_eq!(host.start(), "release one x", "{archived}");
        assert_eq!(own.exists(), !archived);
        host.top(&["leave", "made", "tool"], 0);
        assert!(!tool.exists() && !own.exists(), "{archived}");
    }
}

#[test]
fn a_leave_that_shut_a_unit_ahead_of_its_end_says_the_same_again() {
    let login = with_a_unit();
    let host = &login.host;
    let record = host.dir.join("store/joins/made.tool.json");
    change(&record, |laid| {
        laid["units"]["made.service"]["closed"] = json!({})
    });
    let kept = fs::read(&record).unwrap();
    let file = PathBuf::from(
        json_at(&record)["units"]["made.service"]["file"]
            .as_str()
            .unwrap(),
    );
    let mut texts = Vec::new();
    for _ in 0..2 {
        fs::write(&record, &kept).unwrap();
        let store = host.path("store");
        let words = ["--top", &store, "leave", "made", "tool"];
        let out = login.call(Path::new(PROGRAM), &["bin"], &words);
        let said = text(&out.stdout);
        assert!(out.status.success(), "{out:?}");
        let line = "50-store.conf stays and starts nothing, since the unit's own command";
        assert!(
            said.contains(line) && !said.contains("changed by hand"),
            "{said}"
        );
        texts.push(fs::read_to_string(&file).unwrap());
    }
    assert_eq!(texts[0], texts[1]);
    assert!(texts[0].contains("keeps this unit from its own command"));
}

fn on_store(login: &Login, words: &[&str]) -> bool {
    let store = login.host.path("store");
    let words = [&["--top", &store], words].concat();
    let out = login.call(Path::new(PROGRAM), &["bin"], &words);
    out.status.success()
}

/// The `systemctl` stub moves the script `now` aside at the next `daemon-reload` and runs it.
fn with_a_unit() -> Login {
    let login = Login::new();
    let host = &login.host;
    let [own, near, now, command] =
        ["work/tool", "near/tool", "now", "command"].map(|name| host.path(name));
    fs::write(&command, &own).unwrap();
    script(
        &host.dir.join("bin/systemctl"),
        &format!(
            "case $* in *'cat made.service') echo \"ExecStart=$(cat {command})\" ;;\n\
             *'show -p ExecStart'*) echo ' made tool --else ' ;;\n\
             *daemon-reload) [ ! -e {now} ] || {{ mv {now} {now}-aside; sh {now}-aside; }} ;; esac"
        ),
    );
    host.own("own");
    script(Path::new(&near), "echo another \"$@\"");
    host.join_file("made", "v1", &json!({"says": "says"}));
    change(&host.dir.join("made.json"), |join| {
        join["units"] = json!({"made.service": "bin/tool"});
        join["programs"][&near] = "bin/tool".into();
    });
    login.setup();
    assert!(on_store(&login, &["join", &host.path("made.json")]));
    host.ship("echo release one \"$@\"");
    login.pass();
    assert_eq!(host.start(), "release one x");
    login
}

#[test]
fn a_leave_that_cannot_read_a_program_behind_its_first_look_leaves_the_join_standing() {
    let login = with_a_unit();
    let host = &login.host;
    let [near, aside] = ["near/tool", "aside"].map(|name| host.dir.join(name));
    let [at, to] = [&near, &aside].map(|path| path.display());
    let now = format!("mv {at} {to}; ln -s tool {at}");
    fs::write(host.dir.join("now"), now).unwrap();
    assert!(!on_store(&login, &["leave", "made", "tool"]));
    fs::remove_file(&near).unwrap();
    fs::rename(&aside, &near).unwrap();
    assert_eq!(starts(host, "near/tool"), "release one x");
    assert!(on_store(&login, &["leave", "made", "tool"]));
    assert_eq!(starts(host, "near/tool"), "another x");
    assert!(!host.dir.join("near/tool.own").exists());
}

#[test]
fn a_leave_keeps_the_last_form_of_a_program_whose_launcher_was_changed() {
    for (changed, mode) in [
        ("ahead", 0o755),
        ("ahead", 0o555),
        ("meanwhile", 0o755),
        ("meanwhile", 0o555),
    ] {
        let login = with_a_unit();
        let host = &login.host;
        let [near, own, hand] = ["near/tool", "near/tool.own", "hand"].map(|name| host.path(name));
        script(Path::new(&hand), "echo by hand \"$@\"");
        fs::set_permissions(&own, Permissions::from_mode(mode)).unwrap();
        let mut now = format!("chmod u+w {own}; echo '# later' >>{own}; chmod {mode:o} {own}");
        match changed {
            "ahead" => fs::rename(&hand, &near).unwrap(),
            _ => now += &format!("; mv {hand} {near}"),
        }
        fs::write(host.dir.join("now"), now).unwrap();
        assert!(on_store(&login, &["leave", "made", "tool"]), "{changed}");
        let mut kept = fs::read_dir(host.dir.join("state/store")).unwrap();
        let kept = kept.find_map(|dir| {
            let at = dir.unwrap().path().join("programs");
            fs::read_to_string(at.join(near.trim_start_matches('/'))).ok()
        });
        assert!(kept.unwrap().ends_with("# later\n"), "{changed}");
        assert!(!Path::new(&own).exists(), "{changed}");
        assert_eq!(starts(host, "near/tool"), "by hand x", "{changed}");
        assert!(on_store(&login, &["join", &host.path("made.json")]));
    }
}

#[test]
fn a_leave_takes_the_drop_in_that_a_failed_renewal_wrote_and_none_of_another_hand() {
    for case in ["written", "unwritten", "unread", "a text", "a directory"] {
        let login = with_a_unit();
        let host = &login.host;
        let dir = host.dir.join("config/systemd/user/made.service.d");
        let drop_in = dir.join("50-store.conf");
        let command = format!("{} --more", host.path("work/tool"));
        fs::write(host.dir.join("command"), command).unwrap();
        let mode = |mode| fs::set_permissions(&dir, Permissions::from_mode(mode)).unwrap();
        let now = match case {
            "unread" => format!("chmod 000 {}; exit 1", dir.display()),
            "unwritten" => ":".into(),
            _ => "exit 1".into(),
        };
        fs::write(host.dir.join("now"), now).unwrap();
        if case == "unwritten" {
            mode(0o500);
        }
        assert!(!on_store(&login, &["join", &host.path("made.json")]));
        mode(0o700);
        let text = fs::read_to_string(&drop_in).unwrap();
        assert_eq!(text.contains("--more"), case != "unwritten", "{text}");
        let hand = [b'#', 0xff];
        let mine = match case {
            "a directory" => drop_in.join("mine"),
            _ => drop_in.clone(),
        };
        if case.starts_with("a ") {
            fs::remove_file(&drop_in).unwrap();
            directory(mine.parent().unwrap()).unwrap();
            fs::write(&mine, hand).unwrap();
        }
        assert!(on_store(&login, &["leave", "made", "tool"]), "{case}");
        let stays = fs::read(&mine).ok();
        let stood = case.starts_with("a ").then_some(hand.to_vec());
        assert_eq!(stays, stood, "{case}");
    }
}

#[test]
fn a_leave_that_cannot_read_the_drop_in_of_a_unit_changes_nothing() {
    let login = with_a_unit();
    let host = &login.host;
    let dir = host.dir.join("config/systemd/user/made.service.d");
    let drop_in = dir.join("50-store.conf");
    fs::remove_file(&drop_in).unwrap();
    symlink(&drop_in, &drop_in).unwrap();
    assert!(!on_store(&login, &["leave", "made", "tool"]));
    assert!(!host.dir.join("state").exists());
    assert_eq!(starts(host, "near/tool"), "release one x");
    fs::remove_file(&drop_in).unwrap();
    assert!(on_store(&login, &["leave", "made", "tool"]));
    assert_eq!(starts(host, "near/tool"), "another x");
}

#[test]
fn a_start_during_a_leave_is_among_the_records_that_it_keeps() {
    let login = with_a_unit();
    let host = &login.host;
    let before = host.uses().len();
    let start = format!("{} x", host.path("work/tool"));
    fs::write(host.dir.join("now"), start).unwrap();
    assert!(on_store(&login, &["leave", "made", "tool"]));
    assert_eq!(host.start(), "own x");
    let kept = fs::read_dir(host.dir.join("state/store")).unwrap();
    let kept = kept.map(|dir| fs::read_to_string(dir.unwrap().path().join("uses.jsonl")));
    let kept: usize = kept.map(|uses| uses.unwrap().lines().count()).sum();
    assert_eq!(kept, before + 1);
}

#[test]
fn a_leave_ends_a_join_of_an_earlier_build_that_got_no_store() {
    for places in [
        &["store/made.tool"][..],
        &["store/made.tool", "checks/made"],
    ] {
        let host = Host::bare();
        host.own("own");
        host.join_file("made", "v1", &json!({"says": "says"}));
        let (link, earlier) = (
            host.dir.join("work/kit"),
            host.dir.join("store/store/made.tool/kit"),
        );
        symlink(&earlier, &link).unwrap();
        let [channel, made] = ["channel.json", "made.json"].map(|name| host.path(name));
        host.top(&["setup", &channel, &made], 0);
        for place in places {
            fs::remove_dir_all(host.dir.join("store").join(place)).unwrap();
        }
        let made = link.symlink_metadata().unwrap().ino();
        host.top(&["leave", "made", "tool"], 0);
        assert_eq!(host.start(), "own x");
        assert_eq!(link.symlink_metadata().unwrap().ino(), made);
        assert_eq!(fs::read_link(link).unwrap(), earlier);
        assert!(!host.dir.join("work/tool.own").exists());
    }
}

#[test]
fn a_leave_restores_the_link_of_a_renewal_that_was_killed() {
    let host = bare();
    let [channel, made, more] = ["channel", "made", "more"].map(|name| host.path(name) + ".json");
    host.top(&["setup", &channel, &made], 0);
    killed_at_its_program(&host, &more, "work/tool");
    host.pass();
    let link = host.dir.join("work/more");
    assert_ne!(fs::read_link(&link).unwrap(), Path::new("mine"));
    host.top(&["leave", "made", "tool"], 0);
    assert_eq!(fs::read_link(&link).unwrap(), Path::new("mine"));
}

#[test]
fn a_leave_that_ended_early_is_ended_by_a_pass_a_leave_and_a_join() {
    let made = ["store/made.tool/subscriptions/made/tool", "store/made.tool"];
    for (place, next) in made
        .iter()
        .flat_map(|at| ["pass", "leave", "join"].map(|next| (*at, next)))
    {
        let host = went_back(whole());
        assert_eq!(host.start(), "release one x");
        let dir = host.dir.join("store").join(place);
        let mode = |mode| fs::set_permissions(&dir, Permissions::from_mode(mode)).unwrap();
        let leave = call(&host, &["leave", "made", "tool"]);
        let (out, why) = match place {
            "store/made.tool" => {
                mode(0o777);
                (limited(":", &leave), "expected a trusted owner and mode")
            }
            _ => {
                too_deep(&dir);
                (limited(FEW_OPEN, &leave), "Too many open files")
            }
        };
        assert_eq!(out.status.code(), Some(1), "{place}: {out:?}");
        assert!(text(&out.stderr).contains(why), "{place}: {out:?}");
        mode(0o700);
        assert_eq!(host.start(), "own x");
        let own = host.dir.join("work/tool.own");
        fs::write(&own, "the campaign's").unwrap();
        change(&host.dir.join("store/state.json"), |state| {
            state["before"]["made/tool"] = "0".repeat(64).into();
        });
        match next {
            "pass" => drop(host.pass()),
            "leave" => {
                let said = host.top(&["leave", "made", "tool"], 0);
                assert!(said.contains("made has left tool"), "{said}");
            }
            _ => {}
        }
        let noted = || {
            let state = json_at(&host.dir.join("store/state.json"));
            state["before"]["made/tool"].is_string()
        };
        assert_eq!(noted(), next == "join", "{place}: {next}");
        assert_eq!(fs::read_to_string(&own).unwrap(), "the campaign's");
        assert_eq!(host.start(), "own x");
        let link = host.dir.join("work/kit");
        assert_eq!(fs::read_link(&link).unwrap(), Path::new("mine"));
        let record = host.dir.join("store/joins/made.tool.json");
        assert_eq!(record.exists(), next == "join", "{place}: {next}");
        fs::remove_file(own).unwrap();
        host.top(&["join", &host.path("made.json")], 0);
        assert_eq!(host.start(), "release two x", "{place}: {next}");
        let link = fs::read_to_string(link.join("bin/tool"));
        assert!(link.unwrap().contains("release two"), "{place}: {next}");
        assert!(!noted(), "{place}: {next}");
    }
}

#[test]
fn a_campaign_whose_leave_ended_early_has_no_word_on_a_release() {
    for again in [false, true] {
        let (host, file) = there();
        let [channel, key, made] = ["channel.json", "key", "made.json"].map(|name| host.path(name));
        script(&host.dir.join("hears"), "! grep -q two \"$TREE/bin/tool\"");
        change(Path::new(&made), |join| {
            join["checks"] = json!({"says": "hears"})
        });
        for file in [&*made, file.to_str().unwrap()] {
            host.top(&["join", file], 0);
        }
        staged(&host, "echo release two \"$@\"");
        host.pass();
        assert_eq!(starts(&host, "there/tool"), "release two x");
        let subscription = "store/store/made.tool/subscriptions/made/tool";
        too_deep(&host.dir.join(subscription));
        let state = host.dir.join("store/state.json");
        let ahead_of_the_leave = fs::read(&state).unwrap();
        let leave = ["leave", "made", "tool"];
        let out = limited(FEW_OPEN, &call(&host, &leave));
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        fs::write(&state, ahead_of_the_leave).unwrap();
        if again {
            host.top(&leave, 0);
        }
        let head = fs::read(host.dir.join("channel/head.json")).unwrap();
        let heads = |text: &[u8]| fs::write(host.dir.join("channel/head.json"), text).unwrap();
        heads(b"{");
        host.pass();
        heads(&head);
        let advance = || host.ok(&["advance", &channel, &key]);
        let said = advance();
        assert!(!said.contains("is stopped"), "{said}");
        host.pass();
        let said = advance();
        assert!(said.contains("release 2 goes on to *"), "{said}");
    }
}

#[test]
fn a_campaign_whose_renewed_join_has_not_ended_has_no_word_on_a_release() {
    let hears_no_two = "! grep -q two \"$TREE/bin/tool\"";
    for (word, hears) in [("failed", hears_no_two), ("passed", "true")] {
        for first_reads in [false, true] {
            let (host, there) = there();
            let [channel, key, made] =
                ["channel.json", "key", "made.json"].map(|name| host.path(name));
            script(&host.dir.join("hears"), hears);
            change(Path::new(&made), |join| {
                join["checks"] = json!({"says": "hears"})
            });
            for file in [&*made, there.to_str().unwrap()] {
                host.top(&["join", file], 0);
            }
            staged(&host, "echo release two \"$@\"");
            host.pass();
            host.start();
            assert_eq!(starts(&host, "there/tool"), "release two x");
            host.pass();
            assert_eq!(verdicts(&host), [word, "passed"]);
            script(&host.dir.join("used"), "echo 0");
            change(Path::new(&made), |join| join["used"] = "used".into());
            too_deep(&host.dir.join("store/checks/made/tool/used"));
            let out = limited(FEW_OPEN, &call(&host, &["join", &made]));
            assert_eq!(out.status.code(), Some(1), "{out:?}");
            let head = fs::read(host.dir.join("channel/head.json")).unwrap();
            let since = [first_reads, !first_reads].map(|reads| {
                let text = if reads { &*head } else { b"{" };
                fs::write(host.dir.join("channel/head.json"), text).unwrap();
                assert!(host.pass().contains(HELD));
                assert_eq!(verdicts(&host), ["waits", "passed"], "{word}, {reads}");
                told(&host)["trials"][0]["begun"].clone()
            });
            assert_eq!(since[0], since[1]);
            fs::write(host.dir.join("channel/head.json"), &head).unwrap();
            let said = host.ok(&["advance", &channel, &key]);
            let moves = ["is stopped", "goes on"].iter().any(|to| said.contains(to));
            assert!(!moves, "{word}: {said}");
        }
    }
}

#[test]
fn a_campaign_that_lost_its_record_holds_a_release_up_and_keeps_its_failure() {
    for (word, hears) in [
        ("failed", "! grep -q two \"$TREE/bin/tool\""),
        ("passed", "true"),
    ] {
        for head in ["whole", "torn", "of a later build"] {
            let (host, file) = there();
            let [channel, key, made] =
                ["channel.json", "key", "made.json"].map(|name| host.path(name));
            script(&host.dir.join("hears"), hears);
            change(Path::new(&made), |join| {
                join["checks"] = json!({"says": "hears"})
            });
            for file in [&*made, file.to_str().unwrap()] {
                host.top(&["join", file], 0);
            }
            staged(&host, "echo release two \"$@\"");
            host.pass();
            host.start();
            assert_eq!(starts(&host, "there/tool"), "release two x");
            host.pass();
            assert_eq!(verdicts(&host), [word, "passed"]);
            fs::remove_file(host.dir.join("store/joins/made.tool.json")).unwrap();
            let file = host.dir.join("channel/head.json");
            let whole = fs::read(&file).unwrap();
            match head {
                "torn" => fs::write(&file, b"{").unwrap(),
                "of a later build" => {
                    let mut now = body(&file);
                    now["needs"] = 2.into();
                    now["kits"]["tool"] = json!({"form": "of tomorrow"});
                    sign_head(&host, &now);
                }
                _ => {}
            }
            host.pass();
            fs::write(&file, whole).unwrap();
            let said = host.ok(&["advance", &channel, &key]);
            let why = match word {
                "failed" => "is stopped",
                _ => "the record of its `join` here is lost",
            };
            assert!(said.contains(why), "{word}, {head}: {said}");
            assert!(!said.contains("goes on"), "{word}, {head}: {said}");
        }
    }
}

#[test]
fn a_pass_lays_no_file_of_a_campaign_whose_leave_ended_early() {
    let host = edited();
    let page = || fs::read_to_string(host.dir.join("camp/page")).unwrap();
    let lays = host.dir.join("store/lays");
    too_deep(&lays.join("whole.camp.was"));
    let leave = call(&host, &["leave", "whole", "camp"]);
    let out = limited(FEW_OPEN, &leave);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    fs::remove_file(lays.join("whole.camp.json")).unwrap();
    host.pass();
    assert_eq!(page(), "one\n");
    assert_eq!(fs::read_dir(lays).unwrap().count(), 0);
    assert!(!host.dir.join("store/joins/whole.camp.json").exists());
}

#[test]
fn a_setup_that_ends_early_on_a_new_host_is_finished_or_removed_by_the_next_call() {
    for (ends_at, next) in [
        ("settings", "setup"),
        ("program", "setup"),
        ("program", "remove"),
        ("its own join", "setup"),
        ("its own join", "remove"),
    ] {
        let host = bare();
        let [channel, made] = ["channel.json", "made.json"].map(|name| host.path(name));
        let setup = ["setup", &channel, &made];
        let store = host.dir.join("store");
        let mode = || store.metadata().unwrap().permissions().mode() & 0o777;
        directory(&store).unwrap();
        fs::set_permissions(&store, Permissions::from_mode(0o777)).unwrap();
        let (limits, why) = match ends_at {
            "settings" => ("ulimit -f 0; ulimit -c 0", "config.json: No such file"),
            _ => (SMALL_FILES, "has not ended"),
        };
        let out = limited(limits, &call(&host, &setup));
        assert!(!out.status.success(), "{out:?}");
        assert_eq!(mode(), 0o700, "{ends_at}");
        if ends_at == "its own join" {
            let checks = store.join("checks/this-host/kit-store");
            directory(&checks).unwrap();
            fs::write(checks.join("own"), "").unwrap();
            let said = host.top(&setup, 1);
            assert!(said.contains("this-host/kit-store"), "{said}");
        }
        let said = host.top(&["join", &made], 1);
        assert!(said.contains(why), "{ends_at}: {said}");
        assert_eq!(host.start(), "own x");
        match next {
            "setup" => host.top(&setup, 0),
            next => host.top(&[next], 0),
        };
        let stands = next == "setup";
        assert_eq!(store.exists(), stands);
        let own = store.join("joins/this-host.kit-store.json");
        assert!(!stands || json_at(&own)["join"].is_object());
        let says = ["own x", "release one x"][usize::from(stands)];
        assert_eq!(host.start(), says);
    }
}

#[test]
fn a_setup_takes_the_file_of_a_killed_write_and_none_of_another_hand() {
    let live = format!(".unfinished.json.new-{}", std::process::id());
    let (strange, unread) = ("it is no store and holds", "EOF while parsing");
    let rows = [
        ("", vec![]),
        ("", vec!["pass.lock"]),
        ("", vec!["pass.lock", &live]),
        (strange, vec![&live]),
        (strange, vec!["pass.lock="]),
        (strange, vec!["words@"]),
        (strange, vec!["pass.lock", "words@"]),
        (strange, vec![".unfinished.json.new-1/", "pass.lock"]),
        (strange, vec![".unfinished.json.new-+1", "pass.lock"]),
        (strange, vec![".unfinished.json.new-01", "pass.lock"]),
        (strange, vec![".program.new-0", "pass.lock"]),
        (strange, vec!["pass.lock", "words/"]),
        (strange, vec!["pass.lock", "store/"]),
        (strange, vec!["notes", "pass.lock"]),
        (unread, vec!["config.json"]),
        (unread, vec!["unfinished.json"]),
    ];
    for (why, entries) in rows {
        for removes in [false, true] {
            let host = Host::bare();
            let store = host.dir.join("store");
            directory(&store).unwrap();
            for entry in &entries {
                let at = store.join(entry.trim_end_matches(['/', '@', '=']));
                match entry.chars().last() {
                    Some('/') => directory(at).unwrap(),
                    Some('@') => symlink(host.path("said"), at).unwrap(),
                    Some('=') => fs::write(at, "mine").unwrap(),
                    _ => fs::write(at, "").unwrap(),
                }
            }
            let channel = host.path("channel.json");
            let setup = ["setup", &channel];
            let call = if removes { &["remove"][..] } else { &setup };
            let said = host.top(call, i32::from(!why.is_empty()));
            let why = match removes && why == strange {
                true => "config.json: No such file",
                false => why,
            };
            assert!(said.contains(why), "{call:?} {entries:?}: {said}");
            let left = fs::read_dir(&store).into_iter().flatten().flatten();
            let mut left: Vec<_> = left.map(|e| e.file_name().into_string().unwrap()).collect();
            left.sort();
            match (why, removes) {
                ("", true) => assert!(!store.exists(), "{entries:?}"),
                ("", false) => {
                    assert_eq!(json_at(&store.join("config.json"))["host"], "made-host");
                }
                _ => {
                    let entries = entries.join(" ").replace(['/', '@', '='], "");
                    assert_eq!(left.join(" "), entries);
                }
            }
        }
    }
}

#[test]
fn a_setup_that_cannot_lay_its_program_keeps_the_settings_that_stand() {
    let host = Host::new();
    let store = host.dir.join("store");
    let stood = fs::read(store.join("config.json")).unwrap();
    let mut other = json_at(&host.dir.join("channel.json"));
    other["source"] = json!(host.path("other"));
    fs::write(host.dir.join("other.json"), other.to_string()).unwrap();
    let first = store.join("bin/kit-store-first");
    fs::remove_file(&first).unwrap();
    directory(first.join("d")).unwrap();
    let said = host.top(&["setup", &host.path("other.json")], 1);
    assert!(said.contains("kit-store-first: Is a directory"), "{said}");
    assert_eq!(fs::read(store.join("config.json")).unwrap(), stood);
}

#[test]
fn a_removal_that_ends_in_any_directory_is_finished_by_the_next_call() {
    let written = format!(".state.json.new-{}", std::process::id());
    for place in ["store", "joins", "lays", "tmp", "checks", "bin"] {
        for next in ["remove", "setup"] {
            let host = Host::bare();
            let setup = ["setup", &host.path("channel.json")];
            host.top(&setup, 0);
            let store = host.dir.join("store");
            symlink(host.path("said"), store.join("words")).unwrap();
            fs::write(store.join(&written), "{").unwrap();
            too_deep(&store.join(place));
            let out = limited(FEW_OPEN, &call(&host, &["remove"]));
            assert_eq!(out.status.code(), Some(1), "{place}: {out:?}");
            let said = text(&out.stderr);
            assert!(said.contains("Too many open files"), "{place}: {said}");
            assert!(store.join("words").is_symlink(), "{place}");
            match next {
                "setup" => host.top(&setup, 0),
                _ => host.top(&["remove"], 0),
            };
            assert_eq!(store.exists(), next == "setup", "{place}");
            assert_eq!(store.join("words").is_symlink(), next == "setup");
            let removed = told(&host)["removed"].is_string();
            assert_eq!(removed, next == "remove", "{place}");
        }
    }
}

#[test]
fn a_store_with_its_settings_alone_can_be_set_up_and_removed() {
    let host = Host::bare();
    let (setup, store) = (host.path("channel.json"), host.dir.join("store"));
    host.top(&["setup", &setup], 0);
    let settings = store.join("config.json");
    let config = fs::read(&settings).unwrap();
    let top = host.path("store");
    for next in [&["setup", &setup][..], &["remove"]] {
        fs::remove_dir_all(&store).unwrap();
        directory(&store).unwrap();
        fs::write(store.join("pass.lock"), "").unwrap();
        fs::write(store.join("unfinished.json"), &config).unwrap();
        host.top(&["pass"], 1);
        host.ok(&[&["--no-units", "--top", &top], next].concat());
        assert_eq!(store.exists(), next[0] == "setup");
        if store.exists() {
            assert_eq!(json_at(&settings)["host"], "made-host");
        }
    }
}

#[test]
fn a_removal_that_waits_for_a_job_takes_no_pass_and_no_join() {
    for next in ["remove", "setup"] {
        let host = Host::new();
        let [channel, made] = ["channel.json", "made.json"].map(|name| host.path(name));
        host.ship("[ \"$1\" != wait ] || exec sleep 60\necho release one \"$@\"");
        ship_self(&host, |program| File::append(program, b"one"));
        host.pass();
        let mut job = Command::new(host.dir.join("work/tool"))
            .arg("wait")
            .spawn()
            .unwrap();
        let begun = Instant::now();
        while host.uses().is_empty() {
            assert!(begun.elapsed() < Duration::from_secs(60));
            std::thread::sleep(Duration::from_millis(5));
        }
        host.top(&["remove"], 1);
        let mut again = host.command().arg0_program(&host.dir.join("store/program"));
        let out = again
            .args(["--top", &host.path("store"), "remove"])
            .output();
        let said = text(&out.unwrap().stderr);
        assert!(said.contains("stays for now"), "{said}");
        for words in [&["pass"][..], &["join", &made]] {
            let said = host.top(words, 1);
            assert!(said.contains("has not ended"), "{words:?}: {said}");
        }
        assert!(told(&host)["removed"].is_string());
        assert_eq!(host.start(), "own x");
        let [joins, aside] = ["store/joins", "aside"].map(|name| host.dir.join(name));
        fs::rename(&joins, &aside).unwrap();
        let said = host.top(&["remove"], 1);
        assert!(said.contains("joins: No such file"), "{said}");
        assert!(host.dir.join("store/store/made.tool/releases").exists());
        fs::rename(&aside, &joins).unwrap();
        if next == "setup" {
            host.top(&["setup", &channel, &made], 0);
            assert!(!told(&host)["removed"].is_string());
            assert_eq!(host.start(), "release one x");
        }
        assert!(job.try_wait().unwrap().is_none());
        job.kill().unwrap();
        job.wait().unwrap();
        host.top(&["remove"], 0);
        assert!(!host.dir.join("store").exists());
        assert_eq!(host.start(), "own x");
    }
}

#[test]
fn a_removal_keeps_each_file_that_is_not_the_stores() {
    let host = Host::new();
    let store = host.dir.join("store");
    directory(store.join("words")).unwrap();
    let others = [".words.new-1", "ledger", "unfinished.json", "words/list"];
    for name in others {
        fs::write(store.join(name), "mine").unwrap();
    }
    directory(host.dir.join("state")).unwrap();
    symlink("gone", host.dir.join("state/store")).unwrap();
    let said = host.top(&["remove"], 1);
    assert!(said.contains("unfinished.json: the removal"), "{said}");
    assert!(host.dir.join("work/tool.own").exists());
    fs::remove_file(store.join("unfinished.json")).unwrap();
    let said = host.top(&["remove"], 0);
    let stays = "holds other files, which stay: .words.new-1, ledger, words";
    assert!(said.contains(stays), "{said}");
    assert_eq!(fs::read_dir(&store).unwrap().count(), 3);
    assert!(store.join("words/list").exists());
    assert_eq!(host.start(), "own x");
}

#[test]
fn a_removal_goes_by_the_settings_that_stand_at_its_turn() {
    let login = Login::new();
    login.setup();
    let at = |name: &str| login.host.dir.join(name);
    let mut settings = json_at(&at("store/config.json"));
    settings["channel"]["source"] = login.host.path("channel-2").into();
    directory(at("channel-2")).unwrap();
    fs::write(at("next.json"), settings.to_string()).unwrap();
    let [next, now] = ["next.json", "store/config.json"].map(|name| login.host.path(name));
    let changes = format!("case \"$*\" in *' stop '*) mv {next} {now};; esac");
    script(&at("bin/systemctl"), &changes);
    let words = ["--top", &login.host.path("store"), "remove"];
    let out = login.call(Path::new(PROGRAM), &["bin"], &words);
    assert!(out.status.success(), "{out:?}");
    let told = ["channel", "channel-2"].map(|channel| {
        let report = json_at(&at(channel).join("hosts/made-host.json"));
        report["removed"].is_string()
    });
    assert_eq!(told, [false, true]);
}

#[test]
fn a_removal_takes_the_units_of_its_store_alone_and_stops_no_pass_under_its_turn() {
    for (settings, timer_of) in [
        ("config.json", "the store"),
        ("config.json", "another"),
        ("unfinished.json", "another"),
        ("config.json", "nobody"),
    ] {
        let login = Login::new();
        login.setup();
        let (timer, calls) = (login.unit(".timer"), login.host.dir.join("calls"));
        let store = login.host.dir.join("store");
        fs::rename(store.join("config.json"), store.join(settings)).unwrap();
        let [lock, to] = ["store/pass.lock", "calls"].map(|name| login.host.path(name));
        let turn = format!("flock -n {lock} echo free \"$*\" >>{to} || echo held \"$*\" >>{to}");
        script(&login.host.dir.join("bin/systemctl"), &turn);
        match timer_of {
            "another" => fs::write(&timer, [0xff]).unwrap(),
            "nobody" => {
                fs::remove_file(&timer).unwrap();
                directory(&timer).unwrap();
            }
            _ => {}
        }
        fs::remove_file(&calls).unwrap();
        let words = ["--top", &login.host.path("store"), "remove"];
        let remove = || login.call(Path::new(PROGRAM), &["bin"], &words);
        if timer_of == "nobody" {
            let out = remove();
            let why = "store.timer: Is a directory";
            assert!(text(&out.stderr).contains(why), "{out:?}");
            assert!(store.join("config.json").exists());
            fs::remove_dir(&timer).unwrap();
        }
        let out = remove();
        assert!(out.status.success(), "{out:?}");
        assert!(!store.exists());
        let calls = fs::read_to_string(&calls).unwrap();
        let ends = [
            "free --user stop store.service",
            "held --user disable --now store.timer",
        ];
        let ends = &ends[..1 + usize::from(timer_of == "the store")];
        let is_end = |line: &&str| line.contains(" stop ") || line.contains(" disable ");
        assert_eq!(calls.lines().filter(is_end).collect::<Vec<_>>(), ends);
        assert_eq!(timer.exists(), timer_of == "another");
        assert!(!login.unit(".service").exists());
    }
}

#[test]
fn a_store_that_lost_its_records_is_not_removed() {
    for lost in [&["joins"][..], &["joins", "store"]] {
        for emptied in [false, true] {
            let host = Host::new();
            host.ship("echo release one \"$@\"");
            host.pass();
            let (store, aside) = (host.dir.join("store"), host.dir.join("aside"));
            directory(&aside).unwrap();
            for name in lost {
                fs::rename(store.join(name), aside.join(name)).unwrap();
            }
            if emptied {
                directory(store.join("joins")).unwrap();
            }
            let said = host.top(&["remove"], 1);
            let why = match emptied && lost.len() == 1 {
                true => "made/tool: the record of its join is lost",
                false => "No such file",
            };
            assert!(said.contains(why), "{said}");
            assert!(host.dir.join("work/tool.own").exists());
            assert!(!told(&host)["removed"].is_string());
            if emptied {
                fs::remove_dir(store.join("joins")).unwrap();
            }
            for name in lost {
                fs::rename(aside.join(name), store.join(name)).unwrap();
            }
            host.pass();
            assert_eq!(host.start(), "release one x");
        }
    }
}

#[test]
fn a_store_that_lost_the_record_of_its_own_join_is_whole_behind_a_setup() {
    let host = Host::new();
    fs::remove_file(host.dir.join("store/joins/this-host.kit-store.json")).unwrap();
    let said = host.pass();
    assert!(said.contains("is lost. Run `setup` again"), "{said}");
    let said = host.top(&["remove"], 1);
    assert!(said.contains("is lost. Run `setup` again"), "{said}");
    host.top(&["setup", &host.path("channel.json")], 0);
    host.top(&["remove"], 0);
    assert_eq!(host.start(), "own x");
}

#[test]
fn a_setup_that_fails_at_the_stores_own_join_keeps_its_program_and_holds_up_no_release() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    ship_self(&host, |_| {});
    let passes = || {
        let mut pass = host.command().arg0_program(&host.dir.join("store/program"));
        let out = pass.args(["pass", &host.path("store")]).output().unwrap();
        assert!(out.status.success(), "{out:?}");
        host.pass()
    };
    passes();
    let first = host.dir.join("store/bin/kit-store-first");
    assert_ne!(program(&host), first);
    let record = host.dir.join("store/joins/this-host.kit-store.json");
    let deep = host.dir.join("store/checks/this-host/kit-store/own/a");
    let setup = ["setup", &host.path("channel.json")];
    for lost in [false, true] {
        match lost {
            true => fs::remove_file(&record).unwrap(),
            false => change(&record, |laid| {
                laid["join"]["form"] = "of another build".into()
            }),
        }
        too_deep(&deep);
        let out = limited(FEW_OPEN, &call(&host, &setup));
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        let holds = "so the store takes no new release of its own";
        assert_eq!(host.pass().contains(holds), lost);
        let moved = Command::new("rm").arg("-r").arg(&deep).status().unwrap();
        assert!(moved.success());
        let said = passes();
        assert!(!said.contains("Run `setup` again"), "{lost}: {said}");
        host.top(&setup, 0);
        assert_eq!(host.start(), "release one x", "{lost}");
    }
}

#[test]
fn a_store_that_lost_one_record_says_so_and_its_campaign_can_join_and_leave_again() {
    let (host, file) = there();
    host.pass();
    let at = |name: &str| host.dir.join(name);
    fs::remove_file(at("store/joins/made.tool.json")).unwrap();
    let why = "made/tool: the record of its join is lost";
    let said = host.top(&["join", file.to_str().unwrap()], 0);
    assert!(said.contains(why), "{said}");
    let since = || {
        let state = json_at(&at("store/state.json"));
        state["faults"]["cleanup of made/tool"][0].clone()
    };
    let begun = since();
    host.pass();
    assert_eq!((since(), begun.is_string()), (begun, true));
    assert_eq!(host.start(), "release one x");
    let join = ["join", &host.path("made.json")];
    let refused = |by: &str| {
        let said = host.top(&join, 1);
        assert!(
            said.contains(by) && said.contains("nothing of this campaign changed"),
            "{said}"
        );
        let said = host.top(&["remove"], 1);
        assert!(said.contains(why), "{said}");
    };
    refused("work/tool.own: a file of this name stands already");
    fs::rename(at("work/tool.own"), at("aside")).unwrap();
    refused("work/tool.own is lost");
    fs::rename(at("aside"), at("work/tool.own")).unwrap();
    assert_eq!(host.start(), "release one x");
    assert_eq!(starts(&host, "there/tool"), "there x");
    fs::rename(at("work/tool.own"), at("work/tool")).unwrap();
    refused("work/kit: it leads into this store");
    fs::remove_file(at("work/kit")).unwrap();
    host.top(&join, 0);
    assert_eq!(host.start(), "release one x");
    host.top(&["leave", "made", "tool"], 0);
    assert!(!host.pass().contains(why));
    host.top(&["remove"], 0);
    assert_eq!(host.start(), "own x");
    assert!(!at("store").exists() && !at("work/kit").is_symlink());
}

#[test]
fn a_join_behind_a_lost_record_starts_at_the_newest_release() {
    let host = went_back(whole());
    assert_eq!(host.start(), "release one x");
    let at = |name: &str| host.dir.join(name);
    fs::remove_file(at("store/joins/made.tool.json")).unwrap();
    fs::rename(at("work/tool.own"), at("work/tool")).unwrap();
    fs::remove_file(at("work/kit")).unwrap();
    host.top(&["join", &host.path("made.json")], 0);
    assert_eq!(host.start(), "release two x");
}

#[test]
fn a_link_to_no_file_in_the_place_of_a_unit_is_not_the_stores() {
    let login = Login::new();
    let timer = login.unit(".timer");
    directory(timer.parent().unwrap()).unwrap();
    symlink("gone", &timer).unwrap();
    let [store, channel] = ["store", "channel.json"].map(|name| login.host.path(name));
    let words = ["--top", &store, "setup", &channel];
    let out = login.call(Path::new(PROGRAM), &["bin", "tools"], &words);
    let why = "store.timer: a unit of this name stands and is not the store's";
    assert!(text(&out.stderr).contains(why), "{out:?}");
    assert_eq!(fs::read_link(&timer).unwrap(), Path::new("gone"));
}

const CHANGES: &str = "/^(openat|rename|link|symlink|unlink|rmdir|mkdir|fsync|fchmod|chmod|utimensat|ftruncate|write|copy_file|sendfile)";

fn empty() -> Host {
    let host = bare();
    host.top(&["setup", &host.path("channel.json")], 0);
    host
}

fn whole() -> Host {
    let host = empty();
    host.top(&["join", &host.path("made.json")], 0);
    directory(host.dir.join("said/made")).unwrap();
    symlink(host.path("said"), host.dir.join("store/words")).unwrap();
    fs::write(host.dir.join("store/.config.json"), "{}").unwrap();
    let written = format!("store/.state.json.new-{ENDED_PROCESS}");
    fs::write(host.dir.join(written), "{").unwrap();
    host
}

fn closed() -> Host {
    let host = whole();
    let tool = host.path("work/tool");
    change(&host.dir.join("store/joins/made.tool.json"), |laid| {
        laid["programs"][&tool]["closed"] = json!({})
    });
    host
}

fn speaks(host: &Host) {
    let other = host.dir.join("other.json");
    fs::copy(host.dir.join("made.json"), &other).unwrap();
    script(&host.dir.join("speaks"), "test -x \"$TREE/bin/tool\"");
    change(&other, |join| join["checks"] = json!({"says": "speaks"}));
}

fn refused() -> Host {
    let host = whole();
    script(&host.dir.join("says"), "! grep -q two \"$TREE/bin/tool\"");
    host.top(&["join", &host.path("made.json")], 0);
    speaks(&host);
    host.ship("echo release two \"$@\"");
    host
}

fn tried() -> Host {
    let host = whole();
    speaks(&host);
    staged(&host, "echo release two \"$@\"");
    host.pass();
    assert_eq!(host.start(), "release two x");
    host.pass();
    assert_eq!(verdicts(&host), ["passed"]);
    host
}

fn without(host: Host, record: &str) -> Host {
    let record = host.dir.join(format!("store/joins/{record}.json"));
    fs::remove_file(record).unwrap();
    host
}

/// `other.json` matches release two's `v2` contract; the host remains joined through `made.json`.
fn moving() -> Host {
    let host = whole();
    let other = host.dir.join("other.json");
    fs::copy(host.dir.join("made.json"), &other).unwrap();
    change(&other, |join| join["contract"] = "v2".into());
    let out = host.ship_as("echo release two \"$@\"", "v2", "says");
    assert!(out.status.success(), "{out:?}");
    host
}

/// Each join form's `reads` check requires `SUMS` to contain the word its `renew` script writes.
fn renewing() -> Host {
    let whole = Whole::new();
    let host = &whole.host;
    let file = host.dir.join("whole.json");
    for n in ["one", "two"] {
        script(
            &host.dir.join(format!("renew-{n}")),
            &format!("echo {n} >SUMS"),
        );
        let reads = format!("grep -q {n} \"$TREE/SUMS\" # {}", "x".repeat(100_000));
        script(&host.dir.join(format!("reads-{n}")), &reads);
    }
    let form = |join: &mut Value, n: &str| {
        join["renew"] = format!("renew-{n}").into();
        join["checks"] = json!({"reads": format!("reads-{n}")});
    };
    change(&file, |join| {
        join["renewed"] = json!(["SUMS"]);
        form(join, "one");
    });
    host.top(&["join", file.to_str().unwrap()], 0);
    let ship = |lead| {
        let sums = ("SUMS", "one two\n");
        whole.ship(&[("LEAD.md", lead), ("a", "1\n"), ("page", "two\n"), sums]);
    };
    ship("read this\n");
    host.pass();
    fs::write(whole.at("a"), "mine\n").unwrap();
    fs::write(whole.at("SUMS"), "one two mine\n").unwrap();
    whole.revise();
    let other = host.dir.join("other.json");
    fs::copy(&file, &other).unwrap();
    change(&other, |join| form(join, "two"));
    ship("read that\n");
    whole.host
}

fn edited() -> Host {
    let whole = Whole::new();
    for text in ["one\n", "two\n"] {
        whole.ship(&[("LEAD.md", "read this\n"), ("page", text)]);
        whole.host.pass();
    }
    fs::write(whole.at("page"), "one\n").unwrap();
    whole.host
}

fn left() -> Host {
    let host = edited();
    host.top(&["leave", "whole", "camp"], 0);
    host
}

fn names(host: &Host) -> (&'static str, &'static str) {
    match host.dir.join("whole.json").exists() {
        true => ("whole", "camp"),
        false => ("made", "tool"),
    }
}

fn run(host: &Host, word: &str, ahead: &[&str]) -> Output {
    let (campaign, kit) = names(host);
    let files = ["channel", campaign, "more", "other"];
    let [channel, join, more, other] = files.map(|name| host.path(name) + ".json");
    let words = match word {
        "setup" => vec!["setup", &channel, &join],
        "join" => vec!["join", &join],
        "renew" => vec!["join", &more],
        "recheck" => vec!["join", &other],
        "leave" => vec!["leave", campaign, kit],
        word => vec![word],
    };
    under(&[&["env"], ahead].concat(), &call(host, &words))
}

fn places(host: &Host, word: &str) -> Vec<(String, u32)> {
    let (log, trace) = (host.path("trace"), format!("trace={CHANGES}"));
    let out = run(host, word, &["strace", "-qq", "-o", &log, "-e", &trace]);
    assert!(out.status.success(), "{word}: {out:?}");
    // `strace` identifies a call by its system call name and its occurrence number within calls of that name.
    let mut seen = BTreeMap::<String, u32>::new();
    let mut places = Vec::new();
    for line in fs::read_to_string(log).unwrap().lines() {
        let Some((name, _)) = line.split_once('(') else {
            continue;
        };
        let n = seen.entry(name.to_owned()).or_default();
        *n += 1;
        if name != "openat" || line.contains("O_CREAT") {
            places.push((name.to_owned(), *n));
        }
    }
    places
}

fn kill(host: &Host, word: &str, (name, n): &(String, u32)) -> bool {
    let trace = format!("trace={CHANGES}");
    let kill = format!("inject={name}:signal=KILL:when={n}");
    let ahead = ["strace", "-qq", "-o/dev/null", "-e", &trace, "-e", &kill];
    let out = run(host, word, &ahead);
    let killed = out.status.signal() == Some(9);
    assert!(
        killed || out.status.success(),
        "{word}: {name} {n}: {out:?}"
    );
    killed
}

#[derive(Debug, PartialEq)]
struct End {
    starts: String,
    failed: String,
    passes: Option<i32>,
    status: (Option<i32>, Vec<String>),
    told: (Vec<String>, Value, bool, Vec<String>),
    links: [Option<String>; 2],
    edit: Option<String>,
}

fn plain(host: &Host, said: &str) -> String {
    let said = said.replace(&host.path(""), "");
    let dated = |word: &&str| word.starts_with("20") && word.contains('T');
    let hex = |part: &str| part.len() >= 12 && part.chars().all(|c| c.is_ascii_hexdigit());
    let word = |word: &str| {
        let parts = word.trim_end_matches(':').split('/');
        let parts = parts.map(|part| if hex(part) { "TREE" } else { part });
        parts.collect::<Vec<_>>().join("/")
    };
    let words = said.split(' ').filter(|word| !dated(word)).map(word);
    words.collect::<Vec<_>>().join(" ")
}

fn found(host: &Host) -> (BTreeSet<String>, bool) {
    let (campaign, kit) = names(host);
    let checks = format!("store/checks/{campaign}");
    let own = format!("{checks}/{kit}");
    let dirs = [
        "store",
        "store/joins",
        "store/lays",
        "store/bin",
        "store/store",
        "store/checks",
        &checks,
        &own,
        "work",
    ];
    let (mut names, mut hidden) = (BTreeSet::new(), false);
    for dir in dirs {
        for entry in fs::read_dir(host.dir.join(dir)).into_iter().flatten() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            match dir == "work" && name.starts_with('.') {
                true => hidden = true,
                false => drop(names.insert(format!("{dir}/{name}"))),
            }
        }
    }
    (names, hidden)
}

fn finish(host: &Host, words: &str) -> (End, BTreeSet<String>) {
    let mut failed = String::new();
    let gone = [
        ("leave", "has no join with"),
        ("remove", "config.json: No such file"),
    ];
    for word in words.split(' ') {
        if word == "stop" {
            let [channel, key] = ["channel.json", "key"].map(|name| host.path(name));
            host.ok(&["stop", &channel, &key, "tool", "2", "two is slow"]);
            continue;
        }
        let out = run(host, word, &[]);
        let said = text(&out.stderr);
        let gone = gone
            .iter()
            .any(|(of, why)| *of == word && said.contains(why));
        if !out.status.success() && !gone {
            failed += &format!("{word}: {said}; ");
        }
    }
    let starts = starts(host, "work/tool");
    let state = host.dir.join("store/state.json");
    if state.exists() {
        change(&state, |state| {
            state["read_at"] = "2020-01-01T00:00:00.000Z".into()
        });
    }
    let passes = run(host, "pass", &[]).status.code();
    let status = run(host, "status", &[]);
    let said = text(&status.stdout);
    let said = said.lines().skip(1).map(|line| plain(host, line));
    let told = fs::read(host.dir.join("channel/hosts/made-host.json")).unwrap_or_default();
    let told: Value = serde_json::from_slice(&told).unwrap_or_default();
    let lines = told["lines"].as_array().into_iter().flatten();
    let lines = lines.map(|line| plain(host, line.as_str().unwrap()));
    let trials = told["trials"].as_array().into_iter().flatten();
    let trials = trials.map(|trial| format!("{} {}", trial["release"], trial["verdict"]));
    let link = |path: &str| {
        let to = fs::read_link(host.dir.join(path)).ok()?;
        let program = fs::read_to_string(host.dir.join(path).join("bin/tool"));
        let to = plain(host, to.to_str().unwrap());
        Some(format!("{to} {}", program.unwrap_or_default()))
    };
    let end = End {
        starts,
        failed,
        passes,
        status: (status.status.code(), said.collect()),
        told: (
            lines.collect(),
            told["kits"].clone(),
            told["removed"].is_string(),
            trials.collect(),
        ),
        links: ["work/kit", "work/more"].map(link),
        edit: fs::read_to_string(host.dir.join("camp/page")).ok(),
    };
    (end, found(host).0)
}

type Made<'a> = &'a (dyn Fn() -> Host + Sync);

fn row(name: &str, made: Made, first: &str, then: &str) -> Vec<String> {
    let host = made();
    let places = places(&host, first);
    // `right` accepts outcomes for both zero and one completed `first` calls.
    let mut right = vec![finish(&made(), then), finish(&host, then)];
    if first == "remove" {
        let host = made();
        run(&host, "leave", &[]);
        right.push(finish(&host, then));
    }
    if then == "pass" {
        let host = made();
        let ran = host.start();
        change(&host.dir.join("store/joins/made.tool.json"), |laid| {
            laid["joining"] = true.into()
        });
        let (end, names) = finish(&host, then);
        let held = |lines: &[String]| lines.iter().any(|line| line.contains(HELD));
        if held(&end.status.1) {
            assert!(held(&end.told.0), "{end:?}");
            assert_eq!(end.starts, ran);
            let [kit, _] = &end.links;
            let ran = ran.trim_end_matches(" x");
            assert!(kit.as_ref().is_some_and(|kit| kit.contains(ran)), "{end:?}");
            assert_eq!(end.told.3.len(), right[0].0.told.3.len());
            assert!(end.told.3.iter().all(|trial| trial.contains("waits")));
            right.push((end, names));
        }
    }
    let (right, names): (Vec<_>, Vec<_>) = right.into_iter().unzip();
    let shared = names
        .iter()
        .fold(names[0].clone(), |all, names| &all & names);
    let union = names
        .iter()
        .fold(BTreeSet::new(), |all, names| &all | names);
    for end in &right {
        assert_eq!(end.failed, "", "{name}: {first} | {then}");
    }
    let [next, kills, hidden] = [(); 3].map(|()| AtomicU32::new(0));
    let ends = Mutex::new(Vec::new());
    let work = || {
        while let Some(place) = places.get(next.fetch_add(1, Ordering::Relaxed) as usize) {
            let host = made();
            let killed = kill(&host, first, place);
            kills.fetch_add(u32::from(killed), Ordering::Relaxed);
            let between = starts(&host, "work/tool");
            let own = if name == "a component" {
                "nothing"
            } else {
                "own x"
            };
            let runs = [own, "release one x", "release two x"].contains(&&*between);
            let (end, names) = finish(&host, then);
            hidden.fetch_add(u32::from(found(&host).1), Ordering::Relaxed);
            // `names` must contain every name of `shared` and stay within `union`.
            let odd: Vec<_> = shared
                .difference(&names)
                .chain(names.difference(&union))
                .collect();
            if !runs || !right.contains(&end) || !odd.is_empty() {
                let end = format!("{first} | {then} | {place:?} | {between} | {odd:?} | {end:?}");
                ends.lock().unwrap().push(end);
            }
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().unwrap().get() {
            scope.spawn(work);
        }
    });
    let (ends, kills) = (ends.into_inner().unwrap(), kills.into_inner() as usize);
    let (all, wrong) = (places.len(), ends.len());
    println!("{name} | {first} | {then} | {kills} kills at {all} places | {wrong} wrong");
    println!("{} of them leave a hidden file", hidden.into_inner());
    if let Some(end) = ends.first() {
        println!("right: {right:#?}\nthe first of the others: {end}");
    }
    assert!(all - kills <= 1 + all / 50, "{kills} kills at {all} places");
    ends
}

#[test]
#[ignore = "it needs strace and takes minutes"]
fn count() {
    let back = || went_back(whole());
    let unknown = || without(whole(), "this-host.kit-store");
    let forgotten = || without(edited(), "whole.camp");
    let rows: [(&str, Made, &str, &[&str]); 19] = [
        ("a new host", &bare, "setup", &["setup", "remove"]),
        ("a store", &whole, "setup", &["setup"]),
        (
            "a store without its record",
            &unknown,
            "setup",
            &["setup", "pass setup"],
        ),
        (
            "a tree without its record",
            &forgotten,
            "join",
            &["join", "pass join leave"],
        ),
        (
            "a trial",
            &tried,
            "recheck",
            &["recheck", "pass recheck", "pass", "stop pass recheck"],
        ),
        (
            "a store",
            &empty,
            "join",
            &["join", "pass join", "leave", "pass leave", "remove"],
        ),
        ("a tree", &left, "join", &["join", "pass leave"]),
        (
            "a join",
            &whole,
            "renew",
            &["renew", "pass renew", "pass leave"],
        ),
        (
            "a refusal",
            &refused,
            "recheck",
            &["recheck", "pass recheck", "pass"],
        ),
        (
            "a contract",
            &moving,
            "recheck",
            &["recheck", "pass recheck"],
        ),
        (
            "a renewed file",
            &renewing,
            "recheck",
            &["recheck", "pass recheck"],
        ),
        ("no release", &Host::new, "leave", &["leave", "join"]),
        (
            "a join",
            &whole,
            "leave",
            &["leave", "pass leave", "join", "pass join"],
        ),
        (
            "a way back",
            &back,
            "leave",
            &["leave join", "join", "pass join"],
        ),
        (
            "a tree",
            &edited,
            "leave",
            &["leave", "pass leave", "join", "pass join"],
        ),
        (
            "a component",
            &closed,
            "leave",
            &["leave", "pass leave", "remove"],
        ),
        ("a component", &closed, "remove", &["remove"]),
        ("a join", &whole, "remove", &["remove", "setup"]),
        ("a way back", &back, "remove", &["setup"]),
    ];
    let mut ends = Vec::new();
    let only = std::env::var("ROWS").unwrap_or_default();
    for (name, made, first, thens) in rows {
        if !name.contains(&only) {
            continue;
        }
        for then in thens {
            ends.extend(row(name, made, first, then));
        }
    }
    assert!(ends.is_empty(), "{ends:#?}");
}
