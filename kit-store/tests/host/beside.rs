//! A pass runs a release's first checks in up to four campaigns concurrently.

use super::*;

/// `waits all N` releases waiting checks once at least N campaigns have marked `begun`.
const WORDS: &str = "waits() { n=0; until \"$@\"; do n=$((n + 1)); [ $n -lt 1500 ] || exit 9; sleep 0.01; done; }\n\
    all() { [ \"$(ls begun | wc -l)\" -ge \"$1\" ]; }";

fn host(names: &[&str], text: &str) -> Host {
    let host = Host::bare();
    directory(host.dir.join("begun")).unwrap();
    let text = format!(
        "cd {}\necho $CAMPAIGN >>tries\n{WORDS}\n{text}",
        host.path("")
    );
    script(&host.dir.join("says"), &text);
    host.top(&["setup", &host.path("channel.json")], 0);
    names
        .iter()
        .for_each(|name| joins(&host, name, "tool", json!({})));
    host
}

fn joins(host: &Host, campaign: &str, kit: &str, more: Value) {
    let program = host.path(&format!("{campaign}/{kit}"));
    script(Path::new(&program), "echo own");
    let mut join = json!({"campaign": campaign, "kit": kit, "contract": "v1", "checks": {"says": "says"},
        "programs": {program: "bin/tool"}});
    let all = join.as_object_mut().unwrap();
    all.extend(more.as_object().unwrap().clone());
    let file = host.path(&format!("{campaign}.{kit}.json"));
    fs::write(&file, join.to_string()).unwrap();
    host.top(&["join", &file], 0);
}

fn publish(host: &Host, words: &[&str]) {
    let (channel, key) = (host.path("channel.json"), host.path("key"));
    host.ok(&[&[words[0], &channel, &key][..], &words[1..]].concat());
}

fn ship(host: &Host, kit: &str, n: u32) {
    let tree = host.path(&format!("tree-{kit}-{n}"));
    script(
        &Path::new(&tree).join("bin/tool"),
        &format!("echo release {n}"),
    );
    publish(host, &["ship", kit, "v1", &tree, "says"]);
}

fn start(host: &Host, program: &str) -> String {
    text(&Command::new(host.path(program)).output().unwrap().stdout)
}

fn starts(host: &Host, names: &[&str]) -> Vec<String> {
    let start = |name: &&str| start(host, &format!("{name}/tool"));
    names.iter().map(start).collect()
}

fn tries(host: &Host) -> String {
    let all = fs::read_to_string(host.dir.join("tries")).unwrap_or_default();
    let mut all: Vec<_> = all.split_whitespace().collect();
    all.sort_unstable();
    all.join(" ")
}

fn selection(host: &Host, campaign: &str) -> PathBuf {
    let place = format!("store/store/{campaign}.tool/subscriptions/{campaign}/tool/selection.json");
    host.dir.join(place)
}

fn attempts_and_interrupted(host: &Host, campaign: &str) -> (u64, bool) {
    let last = &json_at(&selection(host, campaign))["failure"];
    let interrupted = last["interrupted"] == true;
    (last["attempts"].as_u64().unwrap_or_default(), interrupted)
}

#[test]
fn the_first_checks_of_a_release_run_at_four_campaigns_at_once() {
    let names = ["a", "b", "c", "d", "e", "f"];
    let host = host(
        &names,
        "mkdir -p at; : >at/$CAMPAIGN; ls at | wc -l >>counts; : >begun/$CAMPAIGN\n\
         waits all 4; sleep 0.5; rm at/$CAMPAIGN",
    );
    ship(&host, "tool", 1);
    host.top(&["pass"], 0);
    assert_eq!(starts(&host, &names), ["release 1"; 6]);
    assert_eq!(tries(&host), "a b c d e f");
    let counts = fs::read_to_string(host.dir.join("counts")).unwrap();
    let most = counts.split_whitespace().max();
    assert_eq!(most, Some("4"), "{counts}");
}

#[test]
fn a_check_that_hangs_at_one_campaign_lets_the_others_go_on() {
    let host = host(
        &[],
        "[ $CAMPAIGN != a ] || while [ -e gate ]; do sleep 0.01; done",
    );
    let open = format!("test -e {}", host.path("open"));
    script(&host.dir.join("ready"), &open);
    let trees = ["a", "b", "c"].map(|name| host.dir.join(name).join("tree"));
    for (name, tree) in ["a", "b"].iter().zip(&trees) {
        directory(tree).unwrap();
        let more = json!({"programs": {}, "tree": tree, "ready": "ready"});
        joins(&host, name, "tool", more);
    }
    let laid = || trees.each_ref().map(|tree| tree.join("bin/tool").exists());
    ship(&host, "tool", 1);
    host.top(&["pass"], 0);
    assert_eq!(tries(&host), "a b");
    assert_eq!(laid(), [false; 3]);
    joins(&host, "a", "other", json!({}));
    let more = json!({"programs": {}, "tree": trees[2]});
    joins(&host, "c", "other", more);
    ship(&host, "other", 1);
    fs::write(host.dir.join("gate"), "").unwrap();
    fs::write(host.dir.join("open"), "").unwrap();
    let mut pass = host.command();
    let mut pass = pass.args(["pass", &host.path("store")]).spawn().unwrap();
    let begun = std::time::Instant::now();
    while laid()[1..] != [true; 2] {
        assert!(begun.elapsed() < Duration::from_secs(120));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(start(&host, "a/other"), "own");
    assert!(!laid()[0]);
    fs::remove_file(host.dir.join("gate")).unwrap();
    assert!(pass.wait().unwrap().success());
    assert_eq!(start(&host, "a/other"), "release 1");
    assert!(laid()[0]);
}

#[test]
fn a_check_that_fails_beside_another_one_counts_by_its_run_alone() {
    let names = ["a", "b"];
    let host = host(
        &names,
        "mkdir port || { : >met; exit 1; }; waits test -e met; sleep 0.5; rmdir port",
    );
    ship(&host, "tool", 1);
    host.top(&["pass"], 0);
    assert_eq!(starts(&host, &names), ["release 1"; 2]);
    assert_eq!(tries(&host).split(' ').count(), 3);
    for name in names {
        assert_eq!(attempts_and_interrupted(&host, name), (0, false));
    }
}

#[test]
fn a_failure_counts_once_and_its_next_try_runs_alone() {
    let single = host(&["a"], "exit 1");
    ship(&single, "tool", 1);
    single.top(&["pass"], 0);
    assert_eq!(tries(&single), "a");
    let names = ["a", "b", "c", "d"];
    let host = host(&names, "test $CAMPAIGN = c");
    // Mode `0o500` forces release preparation to fail at `d`.
    let shut = host.dir.join("store/store/d.tool/releases");
    directory(&shut).unwrap();
    fs::set_permissions(&shut, Permissions::from_mode(0o500)).unwrap();
    ship(&host, "tool", 1);
    host.top(&["pass"], 0);
    assert_eq!(starts(&host, &names), ["own", "own", "release 1", "own"]);
    assert_eq!(tries(&host), "a a b b c");
    assert_eq!(attempts_and_interrupted(&host, "d"), (1, false));
    for name in ["a", "b"] {
        assert_eq!(attempts_and_interrupted(&host, name), (1, false));
        let laid = host.dir.join(format!("store/joins/{name}.tool.json"));
        change(&laid, |laid| laid["join"]["since"] = ago(180).into());
        change(&selection(&host, name), |held| {
            held["failure"]["at"] = ago(120).into()
        });
    }
    host.top(&["pass"], 0);
    assert_eq!(tries(&host), "a a a b b b c");
    for name in ["a", "b"] {
        assert_eq!(attempts_and_interrupted(&host, name), (2, false));
    }
}

#[test]
fn checks_that_kill_their_pass_cost_the_others_one_try() {
    let names = ["a", "b", "c"];
    for newer in [false, true] {
        let host = host(
            &names,
            ": >begun/$CAMPAIGN\n\
             if [ $CAMPAIGN$GENERATION = a1000 ]; then waits all 3; kill -9 $(ps -o ppid= -p $PPID); sleep 60; fi\n\
             while [ ! -e later ]; do sleep 0.01; done",
        );
        ship(&host, "tool", 1);
        for n in 1..=3 {
            let mut pass = host.command();
            let ended = pass.args(["pass", &host.path("store")]).status().unwrap();
            assert_eq!(ended.signal(), Some(9), "{newer} {n}");
            assert_eq!(attempts_and_interrupted(&host, "a"), (n, true), "{newer}");
            for name in ["b", "c"] {
                let last = attempts_and_interrupted(&host, name);
                assert_eq!(last, (1, true), "{newer} {n}");
            }
            fs::write(host.dir.join("later"), "").unwrap();
            if newer && n == 1 {
                ship(&host, "tool", 2);
            }
        }
        host.top(&["pass"], 0);
        if newer {
            host.top(&["pass"], 0);
            assert_eq!(starts(&host, &names), ["release 2"; 3]);
        } else {
            assert_eq!(starts(&host, &names), ["own", "release 1", "release 1"]);
            assert_eq!(tries(&host), "a a a b b c c");
        }
    }
}

#[test]
fn two_kits_of_one_campaign_have_their_checks_one_at_a_time() {
    let host = host(
        &["a", "b"],
        "mkdir at-$CAMPAIGN || exit 1; sleep 0.5; rmdir at-$CAMPAIGN",
    );
    joins(&host, "a", "other", json!({}));
    ship(&host, "tool", 1);
    ship(&host, "other", 1);
    host.top(&["pass"], 0);
    assert_eq!(starts(&host, &["a", "b"]), ["release 1"; 2]);
    assert_eq!(start(&host, "a/other"), "release 1");
    assert_eq!(tries(&host), "a a b");
}

#[test]
fn a_freeze_and_a_way_back_hold_for_checks_side_by_side() {
    let names = ["a", "b", "c"];
    let host = host(&names, ": >begun/$CAMPAIGN; waits all 3");
    let anew = || {
        fs::remove_dir_all(host.dir.join("begun")).unwrap();
        directory(host.dir.join("begun")).unwrap();
        host.top(&["pass"], 0);
        starts(&host, &names)
    };
    ship(&host, "tool", 1);
    assert_eq!(anew(), ["release 1"; 3]);
    publish(&host, &["sign", "tool"]);
    let words = host.dir.join("said");
    std::os::unix::fs::symlink(&words, host.dir.join("store/words")).unwrap();
    for name in names {
        directory(words.join(name)).unwrap();
        fs::write(words.join(name).join("KIT-STORE-HOLD"), "a long run\n").unwrap();
    }
    ship(&host, "tool", 2);
    assert_eq!(anew(), ["release 1"; 3]);
    publish(&host, &["freeze", "a doubt"]);
    for name in names {
        fs::remove_file(words.join(name).join("KIT-STORE-HOLD")).unwrap();
    }
    assert_eq!(anew(), ["release 1"; 3]);
    assert_eq!(tries(&host), "a b c");
    publish(&host, &["lift"]);
    assert_eq!(anew(), ["release 2"; 3]);
    assert_eq!(tries(&host), "a a b b c c");
    publish(&host, &["freeze", "a doubt"]);
    publish(&host, &["stop", "tool", "2", "a doubt"]);
    assert_eq!(anew(), ["release 1"; 3]);
    assert_eq!(tries(&host), "a a a b b b c c c");
}
