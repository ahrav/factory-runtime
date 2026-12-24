//! A made host, publisher and campaign around the program itself. No test touches a unit of the
//! login: the script of the rehearsal in `kit-store/rehearse.sh` holds those.

use serde_json::{json, Value};
use std::ffi::OsStr;
use std::fs::{self, Permissions};
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

const PROGRAM: &str = env!("CARGO_BIN_EXE_kit-store");
static NEXT: AtomicU32 = AtomicU32::new(0);

struct Host {
    dir: PathBuf,
}

fn script(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let new = path.with_extension("new");
    fs::write(&new, format!("#!/bin/sh\n{text}\n")).unwrap();
    fs::set_permissions(&new, Permissions::from_mode(0o755)).unwrap();
    fs::rename(new, path).unwrap();
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_owned()
}

impl Host {
    /// A host with a store, an empty channel and one campaign whose own program prints `own`.
    fn new() -> Host {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let base = std::env::temp_dir().canonicalize().unwrap();
        let dir = base.join(format!("kit-store-test-{}-{n}", std::process::id()));
        fs::create_dir_all(dir.join("channel")).unwrap();
        let host = Host { dir };
        let key = host.ok(&["key", &host.path("key")]);
        let channel = json!({"source": host.path("channel"), "key": key});
        fs::write(host.dir.join("channel.json"), channel.to_string()).unwrap();
        host.own("own");
        host.join_file("made", "v1", &json!({"says": "says"}));
        script(
            &host.dir.join("says"),
            "\"$TREE/bin/tool\" probe >out && grep -q '^release ' out",
        );
        host.top(
            &["setup", &host.path("channel.json"), &host.path("made.json")],
            0,
        );
        host
    }

    fn own(&self, word: &str) {
        script(&self.dir.join("work/tool"), &format!("echo {word} \"$@\""));
    }

    fn join_file(&self, campaign: &str, contract: &str, checks: &Value) {
        let join = json!({"campaign": campaign, "kit": "tool", "contract": contract, "checks": checks,
            "programs": {self.path("work/tool"): "bin/tool"}, "links": [self.path("work/kit")]});
        fs::write(self.dir.join(format!("{campaign}.json")), join.to_string()).unwrap();
    }

    fn path(&self, name: &str) -> String {
        self.dir.join(name).to_str().unwrap().to_owned()
    }

    fn command(&self) -> Command {
        let mut command = Command::new(PROGRAM);
        command
            .env("XDG_STATE_HOME", self.dir.join("state"))
            .env("TMPDIR", &self.dir)
            .stdin(Stdio::null());
        command
    }

    fn ok(&self, words: &[&str]) -> String {
        let out = self.command().args(words).output().unwrap();
        assert!(out.status.success(), "{words:?}: {out:?}");
        text(&out.stdout)
    }

    fn top(&self, words: &[&str], status: i32) -> String {
        let out = self
            .command()
            .args([
                "--no-units",
                "--top",
                &self.path("store"),
                "--host",
                "made-host",
            ])
            .args(words)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(status), "{words:?}: {out:?}");
        text(&[out.stdout, out.stderr].concat())
    }

    fn pass(&self) -> String {
        self.top(&["pass"], 0);
        let out = self
            .command()
            .args(["status", &self.path("store")])
            .output()
            .unwrap();
        text(&out.stdout)
    }

    fn ship_as(&self, body: &str, contract: &str, checks: &str) -> Output {
        let tree = self
            .dir
            .join(format!("tree-{}", NEXT.fetch_add(1, Ordering::Relaxed)));
        // Equal trees of two tests would share a digest, and the cleanup spares by the digest.
        let mark = self.dir.display();
        script(&tree.join("bin/tool"), &format!("# {mark}\n{body}"));
        let words = [
            "ship",
            &self.path("channel.json"),
            &self.path("key"),
            "tool",
            contract,
            tree.to_str().unwrap(),
            checks,
        ];
        self.command().args(words).output().unwrap()
    }

    fn ship(&self, body: &str) {
        let out = self.ship_as(body, "v1", "says");
        assert!(out.status.success(), "{out:?}");
    }

    fn start(&self) -> String {
        let out = Command::new(self.dir.join("work/tool"))
            .arg("x")
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        text(&out.stdout)
    }

    fn releases(&self) -> usize {
        fs::read_dir(self.dir.join("store/store/made.tool/releases"))
            .unwrap()
            .count()
    }

    fn config(&self, hours: u64, keep: usize) {
        let path = self.dir.join("store/config.json");
        let mut config: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        config["keep_hours"] = hours.into();
        config["keep"] = keep.into();
        fs::write(path, config.to_string()).unwrap();
    }

    fn uses(&self) -> Vec<Value> {
        let path = self
            .dir
            .join("store/store/made.tool/subscriptions/made/tool/uses.jsonl");
        let text = fs::read_to_string(path).unwrap_or_default();
        text.lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = Command::new("chmod")
            .args(["-R", "u+rwX"])
            .arg(&self.dir)
            .status();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_release_reaches_the_campaign_and_each_start_is_recorded() {
    let host = Host::new();
    assert_eq!(host.start(), "own x");
    host.ship("echo release one \"$@\"");
    let said = host.pass();
    assert!(
        said.contains("made tool: runs release 1, the newest"),
        "{said}"
    );
    assert_eq!(host.start(), "release one x");
    let uses = host.uses();
    assert_eq!(uses.len(), 2);
    assert!(
        uses[0]["fallback"].as_str().unwrap().contains("no release"),
        "{uses:?}"
    );
    assert_eq!(uses[1]["generation"], 1000);
    assert_eq!(uses[1]["digest"].as_str().unwrap().len(), 64);
    // The link leads to the tree in use, whole and read-only.
    let tool = host.dir.join("work/kit/bin/tool");
    assert!(fs::read_to_string(&tool).unwrap().contains("release one"));
    assert_eq!(tool.metadata().unwrap().permissions().mode() & 0o777, 0o500);
}

#[test]
fn a_failed_release_says_why_and_the_campaign_stays_on_the_last_good_one() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.pass();
    for (body, contract, checks, why) in [
        (
            "echo cannot open the cost table >&2; exit 4",
            "v1",
            "says",
            "cannot open the cost table",
        ),
        (
            "echo release two",
            "v2",
            "says",
            "it is made for contract v2, and the campaign has v1",
        ),
        (
            "echo release two",
            "v1",
            "says,more",
            "check more: neither the campaign nor the release",
        ),
        ("echo something else", "v1", "says,more", "check"),
    ] {
        let out = host.ship_as(body, contract, checks);
        assert!(out.status.success(), "{out:?}");
        let said = host.pass();
        assert!(
            said.contains("made tool: runs release 1. release"),
            "{said}"
        );
        assert!(said.contains(why), "{why}: {said}");
        assert_eq!(host.start(), "release one x");
        assert!(fs::read_link(host.dir.join("work/kit"))
            .unwrap()
            .join("bin/tool")
            .exists());
    }
    // A later release may not drop a check, and the publisher learns it ahead of every host.
    let out = host.ship_as("echo release three", "v1", "says");
    assert!(!out.status.success());
    assert!(text(&out.stderr).contains("has the check more"), "{out:?}");
}

#[test]
fn a_failing_release_is_tried_again_only_after_a_wait_and_its_successor_at_once() {
    let host = Host::new();
    host.ship("exit 9");
    assert!(host.pass().contains("failed once"));
    assert!(host.pass().contains("failed once"), "the second pass waits");
    host.ship("echo release two \"$@\"");
    assert!(host.pass().contains("runs release 2, the newest"));
    assert_eq!(host.start(), "release two x");
}

#[test]
fn only_a_release_signed_by_the_publisher_enters_a_host() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.pass();
    host.ship("echo release two \"$@\"");
    let latest = host.dir.join("channel/tool/latest.json");
    let good = fs::read(&latest).unwrap();
    let signed: Value = serde_json::from_slice(&good).unwrap();
    // Another key.
    host.ok(&["key", &host.path("other")]);
    fs::copy(host.dir.join("other"), host.dir.join("key.kept")).unwrap();
    let changed = signed["body"]
        .as_str()
        .unwrap()
        .replace("\"generation\":2", "\"generation\":7");
    for bad in [
        json!({"body": changed, "signature": signed["signature"]}),
        json!({"body": signed["body"], "signature": "00"}),
    ] {
        fs::write(&latest, bad.to_string()).unwrap();
        let said = host.top(&["pass"], 0) + &host.pass();
        assert!(said.contains("not signed by the publisher"), "{said}");
        assert_eq!(host.start(), "release one x");
    }
    // The signed description with an archive that someone replaced.
    fs::write(&latest, &good).unwrap();
    let archives = host.dir.join("channel/tool/archives");
    let body: Value = serde_json::from_str(signed["body"].as_str().unwrap()).unwrap();
    let archive = archives.join(format!("{}.tar.zst", body["archive"].as_str().unwrap()));
    let whole = fs::read(&archive).unwrap();
    for (bytes, why) in [
        (
            whole[..whole.len() / 2].to_vec(),
            "the archive differs from the signed release",
        ),
        (
            b"other".to_vec(),
            "the archive differs from the signed release",
        ),
    ] {
        fs::write(&archive, bytes).unwrap();
        let said = host.pass();
        assert!(said.contains(why), "{said}");
        assert_eq!(host.start(), "release one x");
    }
    fs::remove_file(&archive).unwrap();
    assert!(host.pass().contains("the channel lacks the archive"));
    fs::write(&archive, whole).unwrap();
    let said = host.pass();
    assert!(
        said.contains("runs release 2, the newest") && !said.contains("fault"),
        "{said}"
    );
    // An earlier signed release laid again as the newest takes nothing back.
    fs::copy(host.dir.join("channel/tool/releases/1.json"), &latest).unwrap();
    host.pass();
    assert_eq!(host.start(), "release two x");
}

#[test]
fn a_lost_channel_is_named_with_its_time_and_stops_no_job() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.pass();
    fs::rename(host.dir.join("channel"), host.dir.join("away")).unwrap();
    let said = host.pass();
    assert!(said.contains("in channel for made/tool:"), "{said}");
    let since = said
        .lines()
        .find(|l| l.contains("in channel for made/tool:"))
        .unwrap()
        .to_owned();
    assert!(
        host.pass().contains(&since),
        "the time of the first failure stays"
    );
    assert_eq!(host.start(), "release one x");
    fs::rename(host.dir.join("away"), host.dir.join("channel")).unwrap();
    assert!(!host.pass().contains("fault"));
}

#[test]
fn a_start_falls_back_on_every_damage_of_the_store() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.pass();
    let store = host.dir.join("store");
    let selection = store.join("store/made.tool/subscriptions/made/tool/selection.json");
    let whole = fs::read(&selection).unwrap();
    fs::write(&selection, "{").unwrap();
    assert_eq!(host.start(), "own x");
    fs::write(&selection, &whole).unwrap();
    assert_eq!(host.start(), "release one x");
    // A changed byte in the sealed tree.
    let tool = host.dir.join("work/kit/bin/tool");
    let body = fs::read(&tool).unwrap();
    fs::set_permissions(&tool, Permissions::from_mode(0o700)).unwrap();
    fs::write(&tool, "#!/bin/sh\necho altered\n").unwrap();
    fs::set_permissions(&tool, Permissions::from_mode(0o500)).unwrap();
    assert_eq!(host.start(), "own x");
    assert!(host.uses().last().unwrap()["fallback"]
        .as_str()
        .unwrap()
        .contains("digest mismatch"));
    // The next pass restores the tree from the store's other copy.
    assert!(!host.pass().contains("fault"));
    assert_eq!(fs::read(&tool).unwrap(), body);
    assert_eq!(host.start(), "release one x");
    // A record that cannot be written.
    let uses = store.join("store/made.tool/subscriptions/made/tool/uses.jsonl");
    fs::remove_file(&uses).unwrap();
    fs::create_dir(&uses).unwrap();
    assert_eq!(host.start(), "release one x");
    // The store's own program is damaged, and then the whole store is gone.
    let program = store.join("program");
    let to = fs::read_link(&program).unwrap();
    fs::remove_file(&program).unwrap();
    fs::write(&program, "no program").unwrap();
    fs::set_permissions(&program, Permissions::from_mode(0o700)).unwrap();
    assert_eq!(host.start(), "own x");
    fs::remove_file(&program).unwrap();
    std::os::unix::fs::symlink(to, &program).unwrap();
    assert_eq!(host.start(), "release one x");
    fs::rename(&store, host.dir.join("gone")).unwrap();
    assert_eq!(host.start(), "own x");
}

#[test]
fn a_programs_words_and_its_end_pass_through_as_they_are() {
    let host = Host::new();
    host.ship("[ \"$1\" != probe ] || { echo release one; exit; }\nprintf '%s|' \"$@\"; exit 7");
    host.pass();
    let odd = OsStr::from_bytes(b"\xff two  words $HOME 'q'");
    let out = Command::new(host.dir.join("work/tool"))
        .args([odd, OsStr::new("--else"), OsStr::new("")])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(7));
    assert_eq!(out.stdout, b"\xff two  words $HOME 'q'|--else||");
}

#[test]
fn the_cleanup_spares_what_a_record_a_job_or_a_process_needs() {
    let host = Host::new();
    host.config(0, 0);
    let job = "[ \"$1\" != x ] || { echo release job; exit; }\n\
               [ \"$1\" != wait ] || { sleep 60 & echo $! > \"$2\"; wait; exit; }\necho release job";
    host.ship(job);
    host.pass();
    // A job that ended its first process and left a child, and a reader that only names the path.
    let mut held = Command::new(host.dir.join("work/tool"))
        .args(["wait", &host.path("child")])
        .spawn()
        .unwrap();
    let child = || fs::read_to_string(host.dir.join("child")).unwrap_or_default();
    while !child().ends_with('\n') {
        std::thread::yield_now();
    }
    for n in 2..5 {
        host.ship(&format!("echo release {n} \"$@\""));
        host.pass();
    }
    let said = host.pass();
    assert_eq!(
        host.releases(),
        3,
        "in use, previous and held, and none of the store's own: {said}"
    );
    assert!(said.contains("a job that started from it runs"), "{said}");
    held.kill().unwrap();
    held.wait().unwrap();
    // The child still holds the release.
    host.pass();
    assert_eq!(host.releases(), 3);
    let ended = Command::new("kill").arg(child().trim()).status().unwrap();
    assert!(ended.success());
    while Path::new("/proc").join(child().trim()).exists() {
        std::thread::yield_now();
    }
    host.pass();
    assert_eq!(host.releases(), 2);
}

#[test]
fn a_process_that_only_refers_to_a_release_keeps_it_and_one_unread_record_keeps_all() {
    let host = Host::new();
    host.config(0, 0);
    host.ship("echo release 1 \"$@\"");
    host.pass();
    let tree = fs::read_link(host.dir.join("work/kit")).unwrap();
    let mut reader = Command::new("sleep")
        .arg("60")
        .env("KIT", &tree)
        .spawn()
        .unwrap();
    for n in 2..4 {
        host.ship(&format!("echo release {n} \"$@\""));
        host.pass();
    }
    let said = host.pass();
    assert!(tree.join("bin/tool").exists(), "{said}");
    assert!(said.contains("a process refers to it"), "{said}");
    reader.kill().unwrap();
    reader.wait().unwrap();
    let desired = host
        .dir
        .join("store/store/made.tool/subscriptions/made/tool/desired.json");
    let whole = fs::read(&desired).unwrap();
    fs::write(&desired, "{").unwrap();
    let said = host.pass();
    assert!(
        said.contains("in cleanup: it removed nothing: made/tool"),
        "{said}"
    );
    assert!(tree.exists());
    fs::write(&desired, whole).unwrap();
    host.pass();
    assert!(!tree.exists());
    assert_eq!(host.start(), "release 3 x");
}

#[test]
fn an_unneeded_release_stays_for_its_time_and_the_newest_stay_beyond_it() {
    let host = Host::new();
    host.config(1, 0);
    for n in 1..5 {
        host.ship(&format!("echo release {n} \"$@\""));
        host.pass();
    }
    assert_eq!(host.releases(), 4);
    let leases = host.dir.join("store/store/made.tool/leases");
    for entry in fs::read_dir(&leases).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "left") {
            let status = Command::new("touch")
                .args(["-d", "2 hours ago"])
                .arg(&path)
                .status();
            assert!(status.unwrap().success());
        }
    }
    host.config(1, 1);
    host.pass();
    assert_eq!(host.releases(), 3);
    host.config(1, 0);
    host.pass();
    assert_eq!(host.releases(), 2);
    assert_eq!(host.start(), "release 4 x");
}

#[test]
fn leaving_gives_the_campaign_its_program_back_and_removal_leaves_nothing() {
    let host = Host::new();
    let before = fs::read(host.dir.join("work/tool.own")).unwrap();
    host.ship("echo release one \"$@\"");
    host.pass();
    assert_eq!(host.start(), "release one x");
    host.top(&["leave", "made", "tool"], 0);
    assert_eq!(fs::read(host.dir.join("work/tool")).unwrap(), before);
    assert!(!host.dir.join("work/tool.own").exists() && !host.dir.join("work/kit").exists());
    assert_eq!(host.start(), "own x");
    // The record of its starts outlives the join.
    let kept = fs::read_dir(host.dir.join("state/store"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    assert!(kept.path().join("uses.jsonl").exists());
    // A program that the campaign replaced by hand is its own: it is reported and stays.
    host.top(&["join", &host.path("made.json")], 0);
    assert_eq!(host.start(), "release one x");
    host.own("repaired");
    let said = host.pass();
    assert!(said.contains("work/tool was changed by hand"), "{said}");
    let said = host.top(&["remove"], 0);
    assert!(said.contains("was changed by hand and stays"), "{said}");
    assert_eq!(host.start(), "repaired x");
    assert!(!host.dir.join("store").exists());
}

#[test]
fn a_removal_waits_for_the_jobs_that_run_and_the_campaign_starts_its_own_from_then_on() {
    let host = Host::new();
    host.ship("[ \"$1\" != wait ] || exec sleep 60\necho release one \"$@\"");
    host.pass();
    let mut job = Command::new(host.dir.join("work/tool"))
        .arg("wait")
        .spawn()
        .unwrap();
    while host.uses().is_empty() {
        std::thread::yield_now();
    }
    let said = host.top(&["remove"], 1);
    assert!(said.contains("a job that started from it runs"), "{said}");
    assert_eq!(host.start(), "own x");
    assert!(job.try_wait().unwrap().is_none(), "the job goes on");
    job.kill().unwrap();
    job.wait().unwrap();
    host.top(&["remove"], 0);
    assert!(!host.dir.join("store").exists());
}

#[test]
fn a_join_that_fails_changes_nothing_of_the_campaign() {
    let host = Host::new();
    host.top(&["leave", "made", "tool"], 0);
    let before = fs::read(host.dir.join("work/tool")).unwrap();
    let base =
        json!({"campaign": "made", "kit": "tool", "contract": "v1", "checks": {"says": "says"}});
    for (field, value, why) in [
        ("checks", json!({"says": "absent"}), "absent"),
        (
            "programs",
            json!({host.path("work/tool"): "bin/tool", host.path("work/zz"): "bin/z"}),
            "work/zz",
        ),
        ("campaign", json!("../made"), "campaign"),
        (
            "units",
            json!({"made.service": "bin/tool"}),
            "changes no unit",
        ),
        ("other", json!(1), "unknown field"),
    ] {
        let mut join = base.clone();
        join[field] = value;
        fs::write(host.dir.join("bad.json"), join.to_string()).unwrap();
        let said = host.top(&["join", &host.path("bad.json")], 1);
        assert!(said.contains(why), "{field}: {said}");
        assert_eq!(
            fs::read(host.dir.join("work/tool")).unwrap(),
            before,
            "{field}"
        );
        assert!(!host.dir.join("work/tool.own").exists(), "{field}");
        assert!(
            !host
                .dir
                .join("store/store/made.tool/subscriptions/made")
                .exists(),
            "{field}"
        );
    }
    host.top(&["join", &host.path("made.json")], 0);
    // The same join again is harmless.
    host.top(&["join", &host.path("made.json")], 0);
    assert_eq!(host.start(), "own x");
}

/// Ships this build, or one with a fault added, as a release of the store itself.
fn ship_self(host: &Host, change: impl Fn(&Path)) {
    let tree = host
        .dir
        .join(format!("self-{}", NEXT.fetch_add(1, Ordering::Relaxed)));
    let program = tree.join(format!("bin/kit-store-{}", std::env::consts::ARCH));
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    fs::copy(PROGRAM, &program).unwrap();
    change(&program);
    let words = [
        "ship",
        &host.path("channel.json"),
        &host.path("key"),
        "kit-store",
        "v1",
        tree.to_str().unwrap(),
        "self-test",
    ];
    host.ok(&words);
}

fn program(host: &Host) -> PathBuf {
    fs::read_link(host.dir.join("store/program")).unwrap()
}

#[test]
fn the_store_renews_its_own_program_and_returns_from_a_bad_one() {
    let host = Host::new();
    let first = program(&host);
    let pass = |status: i32| {
        // The unit runs the store's own program, and another unit follows a failure.
        let out = host
            .command()
            .arg0_program(&host.dir.join("store/program"))
            .args(["pass", &host.path("store")])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(status), "{out:?}");
    };
    let status = || {
        host.command()
            .args(["status", &host.path("store")])
            .output()
            .unwrap()
    };
    // A build that cannot run fails its exercise.
    ship_self(&host, |p| {
        fs::write(p, "#!/bin/sh\necho wrong build >&2; exit 2\n").unwrap()
    });
    pass(0);
    assert_eq!(program(&host), first);
    assert!(text(&status().stdout).contains("wrong build"));
    // A sound build takes over, and its first pass proves it.
    ship_self(&host, |p| {
        File::append(p, b"one");
    });
    pass(0);
    let second = program(&host);
    assert_ne!(second, first);
    pass(0);
    // A build that passes its exercise and fails in use.
    ship_self(&host, |p| {
        let real = p.with_file_name("real");
        fs::rename(p, &real).unwrap();
        fs::write(
            p,
            "#!/bin/sh\n[ \"$1\" != pass ] || { echo fails in use >&2; exit 5; }\nexec \"$(dirname \"$(readlink -f \"$0\")\")/real\" \"$@\"\n",
        )
        .unwrap();
        fs::set_permissions(p, Permissions::from_mode(0o755)).unwrap();
    });
    pass(0);
    assert_ne!(program(&host), second, "{}", text(&status().stdout));
    pass(5);
    let back = Command::new(host.dir.join("store/previous"))
        .args(["back", &host.path("store")])
        .output()
        .unwrap();
    assert!(back.status.success(), "{back:?}");
    assert_eq!(program(&host), second);
    pass(0);
    pass(0);
    assert_eq!(
        program(&host),
        second,
        "a refused program is not taken again"
    );
    let said = text(&status().stdout);
    assert!(
        said.contains("in own program: release 3 of the store failed its first pass"),
        "{said}"
    );
    // A sound program that fails for another reason stays.
    let out = Command::new(host.dir.join("store/previous"))
        .args(["back", &host.path("store")])
        .output()
        .unwrap();
    assert!(text(&out.stdout).contains("it stays"), "{out:?}");
    ship_self(&host, |p| {
        File::append(p, b"two");
    });
    pass(0);
    pass(0);
    assert_ne!(program(&host), second, "{}", text(&status().stdout));
    assert!(!text(&status().stdout).contains("fault"));
}

struct File;
impl File {
    /// Another build of the same behavior: bytes behind the end of the program change nothing.
    fn append(path: &Path, bytes: &[u8]) {
        let mut file = fs::File::options().append(true).open(path).unwrap();
        file.write_all(bytes).unwrap();
    }
}

trait Arg0 {
    fn arg0_program(&mut self, program: &Path) -> Command;
}
impl Arg0 for Command {
    /// The same environment around another program.
    fn arg0_program(&mut self, program: &Path) -> Command {
        let mut other = Command::new(program);
        for (name, value) in self.get_envs() {
            if let Some(value) = value {
                other.env(name, value);
            }
        }
        other.stdin(Stdio::null());
        other
    }
}

#[test]
fn a_pass_killed_at_any_moment_leaves_a_store_that_starts_and_goes_on() {
    let host = Host::new();
    host.config(0, 0);
    host.ship("echo release 0 \"$@\"");
    host.pass();
    let mut newest = 0;
    // A pass takes some 10 ms here. The kills spread over all of it.
    for n in 1..60u32 {
        if n % 3 == 0 {
            newest = n;
            host.ship(&format!("echo release {n} \"$@\""));
        }
        let mut pass = host
            .command()
            .args(["pass", &host.path("store")])
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_micros(u64::from(n) * 400));
        let _ = pass.kill();
        pass.wait().unwrap();
        let said = host.start();
        assert!(said.starts_with("release "), "behind kill {n}: {said}");
        let _ = Command::new("pkill")
            .args(["-f", &host.path("store/store/made.tool/releases")])
            .status();
    }
    let said = host.pass();
    assert_eq!(host.start(), format!("release {newest} x"), "{said}");
    assert!(
        !said.contains("fault") && !said.contains("does not read"),
        "{said}"
    );
    assert!(host.releases() <= 3, "{said}");
}

#[test]
fn the_fleet_shows_what_every_host_last_said() {
    let host = Host::new();
    host.ship("exit 3");
    host.pass();
    let said = host.ok(&["fleet", &host.path("channel.json")]);
    assert!(said.contains("made-host: last pass "), "{said}");
    assert!(
        said.contains(
            "made tool: starts its own programs: no release has passed yet. release 1 failed once"
        ),
        "{said}"
    );
}

/// A campaign whose directory holds the kit's files between its own state.
struct Whole {
    host: Host,
}

impl Whole {
    fn new() -> Whole {
        let host = Host::new();
        host.top(&["leave", "made", "tool"], 0);
        let work = host.dir.join("camp");
        fs::create_dir_all(work.join("ops/state")).unwrap();
        fs::write(work.join("ops/state/rows"), "1\n2\n").unwrap();
        fs::write(work.join("LEAD.md"), "read this\n").unwrap();
        script(&work.join("ops/tick"), "echo own tick");
        script(&host.dir.join("after"), "ops/tick >/dev/null && ! grep -q poison LEAD.md || { echo the lead text is poisoned; exit 3; }");
        let join = json!({"campaign": "whole", "kit": "camp", "contract": "v1",
            "checks": {"reads": null}, "tree": host.path("camp"), "after": "after"});
        fs::write(host.dir.join("whole.json"), join.to_string()).unwrap();
        host.top(&["join", &host.path("whole.json")], 0);
        Whole { host }
    }

    fn at(&self, path: &str) -> PathBuf {
        self.host.dir.join("camp").join(path)
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.at(path)).unwrap_or_else(|_| "absent".into())
    }

    fn tree(&self) -> Vec<(String, String)> {
        let out = Command::new("find")
            .args([".", "-type", "f", "-printf", "%P %m\n"])
            .current_dir(self.host.dir.join("camp"))
            .output()
            .unwrap();
        let mut all: Vec<_> = text(&out.stdout)
            .lines()
            .map(|line| (line.to_owned(), self.read(line.split(' ').next().unwrap())))
            .collect();
        all.sort();
        all
    }

    fn ship(&self, files: &[(&str, &str)]) {
        let tree = self
            .host
            .dir
            .join(format!("tree-{}", NEXT.fetch_add(1, Ordering::Relaxed)));
        script(&tree.join(".kit/checks/reads"), "test -s \"$TREE/LEAD.md\"");
        for (path, body) in files {
            if path.ends_with("tick") {
                script(&tree.join(path), body);
            } else {
                fs::create_dir_all(tree.join(path).parent().unwrap()).unwrap();
                fs::write(tree.join(path), body).unwrap();
            }
        }
        let words = [
            "ship",
            &self.host.path("channel.json"),
            &self.host.path("key"),
            "camp",
            "v1",
            tree.to_str().unwrap(),
            "reads",
        ];
        self.host.ok(&words);
    }
}

const TICK: &str = "echo own tick";

#[test]
fn a_whole_campaign_takes_each_release_and_its_state_stays() {
    let whole = Whole::new();
    // The first release equals what stands, so nothing moves and the store knows the files.
    whole.ship(&[("LEAD.md", "read this\n"), ("ops/tick", TICK)]);
    let before = whole.tree();
    let said = whole.host.pass();
    assert!(said.contains("camp holds release 1"), "{said}");
    assert_eq!(whole.tree(), before);
    whole.ship(&[
        ("LEAD.md", "read that\n"),
        ("ops/tick", "echo tick two"),
        ("new/deep/note", "n"),
    ]);
    let said = whole.host.pass();
    assert!(
        said.contains("camp holds release 2") && !said.contains("changed by"),
        "{said}"
    );
    assert_eq!(whole.read("LEAD.md"), "read that\n");
    assert_eq!(whole.read("new/deep/note"), "n");
    assert_eq!(whole.read("ops/state/rows"), "1\n2\n");
    assert_eq!(
        whole
            .at("ops/tick")
            .metadata()
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o755
    );
    assert!(!whole.at(".kit").exists());
    // A file that a later release leaves out goes, and no staged copy stays.
    whole.ship(&[("LEAD.md", "read that\n"), ("ops/tick", "echo tick two")]);
    whole.host.pass();
    assert!(!whole.at("new/deep/note").exists());
    assert!(!whole
        .tree()
        .iter()
        .any(|(path, _)| path.contains("kit-store")));
    whole.host.top(&["leave", "whole", "camp"], 0);
    assert_eq!(whole.read("LEAD.md"), "read that\n");
}

#[test]
fn a_campaigns_own_change_stays_and_a_release_that_changes_the_same_file_waits_whole() {
    let whole = Whole::new();
    whole.ship(&[("LEAD.md", "read this\n"), ("ops/tick", TICK), ("a", "1")]);
    whole.host.pass();
    fs::write(whole.at("LEAD.md"), "repaired here\n").unwrap();
    whole.ship(&[("LEAD.md", "read this\n"), ("ops/tick", TICK), ("a", "2")]);
    let said = whole.host.pass();
    assert!(
        said.contains("holds release 2, with 1 changed by the campaign: LEAD.md"),
        "{said}"
    );
    assert_eq!(whole.read("a"), "2");
    assert_eq!(whole.read("LEAD.md"), "repaired here\n");
    let out = whole
        .host
        .top(&["changed", "whole", "camp", &whole.host.path("back")], 0);
    assert_eq!(out, "LEAD.md");
    let back = whole.host.dir.join("back/LEAD.md");
    assert_eq!(fs::read_to_string(back).unwrap(), "repaired here\n");
    let before = whole.tree();
    whole.ship(&[("LEAD.md", "read more\n"), ("ops/tick", TICK), ("a", "3")]);
    let said = whole.host.pass();
    assert!(
        said.contains("The files of release 3 were not laid"),
        "{said}"
    );
    assert!(said.contains("both changed LEAD.md"), "{said}");
    assert_eq!(whole.tree(), before, "no file of the release moved");
    // The change has reached the kit, so the next release fits.
    whole.ship(&[
        ("LEAD.md", "repaired here\n"),
        ("ops/tick", TICK),
        ("a", "4"),
    ]);
    let said = whole.host.pass();
    assert!(
        said.contains("holds release 4") && !said.contains("changed by"),
        "{said}"
    );
}

#[test]
fn a_lay_that_fails_the_campaigns_own_test_goes_back_whole() {
    let whole = Whole::new();
    whole.ship(&[("LEAD.md", "read this\n"), ("ops/tick", TICK)]);
    whole.host.pass();
    let before = whole.tree();
    whole.ship(&[
        ("LEAD.md", "poison\n"),
        ("ops/tick", "echo tick two"),
        ("new/file", "n"),
    ]);
    let said = whole.host.pass();
    assert!(said.contains("the lead text is poisoned"), "{said}");
    assert_eq!(whole.tree(), before);
}

#[test]
fn a_link_in_the_campaigns_directory_leads_no_file_out_of_it() {
    let whole = Whole::new();
    let outside = whole.host.dir.join("outside");
    fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, whole.at("away")).unwrap();
    whole.ship(&[
        ("LEAD.md", "read this\n"),
        ("ops/tick", TICK),
        ("away/file", "n"),
    ]);
    let said = whole.host.pass();
    assert!(said.contains("away: expected a directory"), "{said}");
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
}

#[test]
fn a_lay_killed_at_any_moment_ends_at_one_whole_release() {
    let whole = Whole::new();
    let names: Vec<_> = (0..40).map(|n| format!("part/{n}")).collect();
    let ship = |word: &str| {
        let mut files = vec![("LEAD.md", word), ("ops/tick", TICK)];
        files.extend(names.iter().map(|name| (name.as_str(), word)));
        whole.ship(&files);
    };
    // The first release holds what stands.
    fs::write(whole.at("LEAD.md"), "0").unwrap();
    ship("0");
    whole.host.pass();
    for n in 1..40u32 {
        let word = n.to_string();
        ship(&word);
        let mut pass = whole
            .host
            .command()
            .args(["pass", &whole.host.path("store")])
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_micros(u64::from(n) * 700));
        let _ = pass.kill();
        pass.wait().unwrap();
        let said = whole.host.pass();
        let said = said + &whole.host.pass();
        assert!(
            !said.contains("not laid") && !said.contains("changed by"),
            "kill {n}: {said}"
        );
        for name in &names {
            assert_eq!(whole.read(name), word, "kill {n}, {name}");
        }
    }
}

#[test]
fn a_campaigns_own_revision_passes_the_checks_and_no_release_takes_it_away() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.pass();
    let tree = |body: &str| {
        let tree = host
            .dir
            .join(format!("own-{}", NEXT.fetch_add(1, Ordering::Relaxed)));
        script(&tree.join("bin/tool"), body);
        tree.to_str().unwrap().to_owned()
    };
    // A revision that fails the campaign's test changes no start.
    let said = host.top(&["revise", "made", "tool", &tree("exit 6")], 0);
    assert!(said.contains("own revision 1 failed once"), "{said}");
    assert_eq!(host.start(), "release one x");
    let said = host.top(
        &[
            "revise",
            "made",
            "tool",
            &tree("echo release one repaired \"$@\""),
        ],
        0,
    );
    assert!(
        said.contains("runs release 1 in this campaign's own revision 2, the newest"),
        "{said}"
    );
    assert_eq!(host.start(), "release one repaired x");
    // The publisher finds it, and a release that does not name it waits.
    let sent = fs::read_dir(host.dir.join("channel/revisions/made-host.made.tool")).unwrap();
    let digest = host.uses().last().unwrap()["digest"]
        .as_str()
        .unwrap()
        .to_owned();
    let names: Vec<_> = sent
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, [format!("{digest}.tar.zst")]);
    host.ship("echo release two \"$@\"");
    let said = host.pass();
    assert!(
        said.contains("Release 2 waits: it does not state that it holds"),
        "{said}"
    );
    assert_eq!(host.start(), "release one repaired x");
    let words = [
        "ship",
        &host.path("channel.json"),
        &host.path("key"),
        "tool",
        "v1",
        &tree("echo release three with the repair \"$@\""),
        "says",
        "a joined build",
        &digest,
    ];
    host.ok(&words);
    let said = host.pass();
    assert!(
        said.contains("runs release 3, the newest") && !said.contains("waits"),
        "{said}"
    );
    assert_eq!(host.start(), "release three with the repair x");
}

#[test]
fn a_campaign_turns_its_edits_into_a_revision_and_holds_a_release_again() {
    let whole = Whole::new();
    whole.ship(&[
        ("LEAD.md", "read this\n"),
        ("ops/tick", TICK),
        ("a", "1"),
        ("b", "1"),
    ]);
    whole.host.pass();
    fs::write(whole.at("LEAD.md"), "repaired here\n").unwrap();
    fs::remove_file(whole.at("b")).unwrap();
    let said = whole.host.top(&["revise", "whole", "camp"], 0);
    assert!(
        said.contains("camp holds release 1 in this campaign's own revision 1"),
        "{said}"
    );
    assert!(!said.contains("changed by the campaign"), "{said}");
    assert_eq!(whole.read("LEAD.md"), "repaired here\n");
    assert_eq!(whole.read("b"), "absent");
    let said = whole.host.top(&["revise", "whole", "camp"], 1);
    assert!(said.contains("has changed no file"), "{said}");
}
