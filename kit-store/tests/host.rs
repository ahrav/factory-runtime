//! A made host, publisher and campaign around the program itself. No test touches a unit of the
//! login: the script of the rehearsal in `kit-store/rehearse.sh` holds those.

use aws_lc_rs::signature::Ed25519KeyPair;
use serde_json::{json, Value};
use std::ffi::OsStr;
use std::fs::{self, Permissions};
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

#[path = "host/activate.rs"]
mod activate;
#[path = "host/answers.rs"]
mod answers;
#[path = "host/closed.rs"]
mod closed;
#[path = "host/cost.rs"]
mod cost;
#[path = "host/cut.rs"]
mod cut;
#[path = "host/direct.rs"]
mod direct;
#[path = "host/disk.rs"]
mod disk;
#[path = "host/edge.rs"]
mod edge;
#[path = "host/enroll.rs"]
mod enroll;
#[path = "host/facts.rs"]
mod facts;
#[path = "host/former.rs"]
mod former;
#[path = "host/gate.rs"]
mod gate;
#[path = "host/hosted.rs"]
mod hosted;
#[path = "host/hours.rs"]
mod hours;
#[path = "host/installs.rs"]
mod installs;
#[path = "host/keepers.rs"]
mod keepers;
#[path = "host/lapse.rs"]
mod lapse;
#[path = "host/limits.rs"]
mod limits;
#[path = "host/looked.rs"]
mod looked;
#[path = "host/lost.rs"]
mod lost;
#[path = "host/never.rs"]
mod never;
#[path = "host/once.rs"]
mod once;
#[path = "host/outlives.rs"]
mod outlives;
#[path = "host/overtaken.rs"]
mod overtaken;
#[path = "host/owed.rs"]
mod owed;
#[path = "host/party.rs"]
mod party;
#[path = "host/patches.rs"]
mod patches;
#[path = "host/proof.rs"]
mod proof;
#[path = "host/rebuilt.rs"]
mod rebuilt;
#[path = "host/reports.rs"]
mod reports;
#[path = "host/revised.rs"]
mod revised;
#[path = "host/slow.rs"]
mod slow;
#[path = "host/stands.rs"]
mod stands;
#[path = "host/uncounted.rs"]
mod uncounted;
#[path = "host/unseen.rs"]
mod unseen;
#[path = "host/waits.rs"]
mod waits;
#[path = "host/words.rs"]
mod words;

const PROGRAM: &str = env!("CARGO_BIN_EXE_kit-store");
static NEXT: AtomicU32 = AtomicU32::new(0);

struct Host {
    dir: PathBuf,
}

/// A child writes each program of these tests: its new bytes with `>`, more bytes behind the others with `>>`. A program
/// cannot start while a process holds it open for writing, and a process that another test forks at that moment holds each
/// file that this one has open.
fn write_program(path: &Path, how: &str, bytes: &[u8]) {
    let mut child = Command::new("sh")
        .args(["-c", &format!("exec cat {how}\"$0\"")])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    input.write_all(bytes).unwrap();
    drop(input);
    assert!(child.wait().unwrap().success());
}

/// The same for a copy, which every login may start. A build at umask 077 closes its own program.
fn copy_program(from: &str, to: &Path) {
    let mut copy = Command::new("install");
    let done = copy.args(["-m", "755", from]).arg(to).status();
    assert!(done.unwrap().success());
}

/// Opens TREE to every login, as its publisher has to where his umask closed it.
fn open_all(tree: &Path) {
    let mut open = Command::new("chmod");
    let done = open.args(["-R", "o+rX"]).arg(tree).status();
    assert!(done.unwrap().success());
}

/// `awaits` returns when `seen()` is true. On a false result, it panics if `over()` returned true or 600 seconds had elapsed at the start of the same poll.
#[track_caller]
fn awaits(seen: impl Fn() -> bool, mut over: impl FnMut() -> bool) {
    let begun = std::time::Instant::now();
    loop {
        let late = begun.elapsed() >= Duration::from_secs(600);
        let ended = over();
        if seen() {
            return;
        }
        assert!(!ended, "it ended, and what the case waits for never came");
        assert!(!late, "it never came");
        std::thread::sleep(Duration::from_micros(200));
    }
}

fn is_over(child: &mut Child) -> bool {
    child.try_wait().unwrap().is_some()
}

/// Dropping `Sets` stores true in its flag, also when an assertion unwinds the stack.
struct Sets<'a>(&'a AtomicBool);

impl Drop for Sets<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// `opens` allows CHILD one minute to open PATH.
fn opens(child: &std::process::Child, path: &Path) -> bool {
    let open = format!("/proc/{}/fd", child.id());
    let opened = || {
        let open = fs::read_dir(&open).into_iter().flatten().flatten();
        let mut open = open.filter_map(|fd| fs::read_link(fd.path()).ok());
        open.any(|at| at == path)
    };
    let begun = std::time::Instant::now();
    while !opened() && begun.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(5));
    }
    opened()
}

/// Makes the directory PATH and each one above it that lacks, for every login to list and enter, at any umask. A closed one is closed on purpose.
fn directory(path: impl AsRef<Path>) -> std::io::Result<()> {
    let path = path.as_ref();
    let lacks = path.ancestors().take_while(|at| !at.exists());
    let lacks: Vec<_> = lacks.collect();
    fs::create_dir_all(path)?;
    let open = || Permissions::from_mode(0o755);
    lacks
        .iter()
        .try_for_each(|at| fs::set_permissions(at, open()))
}

fn script(path: &Path, text: &str) {
    directory(path.parent().unwrap()).unwrap();
    let new = path.with_extension("new");
    write_program(&new, ">", format!("#!/bin/sh\n{text}\n").as_bytes());
    fs::set_permissions(&new, Permissions::from_mode(0o755)).unwrap();
    fs::rename(new, path).unwrap();
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_owned()
}

impl Host {
    /// A publisher with its key and an empty channel.
    fn bare() -> Host {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let base = std::env::temp_dir().canonicalize().unwrap();
        let dir = base.join(format!("kit-store-test-{}-{n}", std::process::id()));
        directory(dir.join("channel")).unwrap();
        let host = Host { dir };
        // At umask 077 each made tree is closed. Its publisher opens it, as the refusal of a closed one says.
        let opens =
            "case $1 in ship) chmod -R o+rX \"$6\" ;; hand-in) chmod -R o+rX \"$5\" ;; esac";
        script(
            &host.dir.join("opens"),
            &format!("{opens}\nexec {} \"$@\"", host.path("looks")),
        );
        // A call that takes the check by two roles gets both results here, and is made again. The cases of the check start the program itself.
        let roles = concat!(env!("CARGO_MANIFEST_DIR"), "/two-roles.sh");
        script(
            &host.dir.join("looks"),
            &format!(
                "case \" $* \" in *\" --urgent \"* | *\" --gone \"* | *\" --over-head-of \"* | \" withdraw \"* | \" lift \"*) exec {roles} {PROGRAM} \"$@\" ;; esac\nexec {PROGRAM} \"$@\""
            ),
        );
        let key = host.ok(&["key", &host.path("key")]);
        let channel = json!({"source": host.path("channel"), "key": key});
        fs::write(host.dir.join("channel.json"), channel.to_string()).unwrap();
        script(
            &host.dir.join("says"),
            "\"$TREE/bin/tool\" probe >out && grep -q '^release ' out",
        );
        host
    }

    /// A host with a store, an empty channel and one campaign whose own program prints `own`.
    fn new() -> Host {
        let host = Host::bare();
        host.own("own");
        host.join_file("made", "v1", &json!({"says": "says"}));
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
        // This file has the mode that the umask of the run gives.
        let made = self.dir.join("channel.json").metadata();
        let closed = made.is_ok_and(|made| made.permissions().mode() & 0o004 == 0);
        let mut command = match closed {
            true => Command::new(self.dir.join("opens")),
            false => Command::new(self.dir.join("looks")),
        };
        command
            .env("PI_SESSION_ID", "the author")
            .env("XDG_STATE_HOME", self.dir.join("state"))
            // The look at the modes begins here, and a caller can keep its own places closed.
            .env("HOME", &self.dir)
            .env("TMPDIR", &self.dir)
            // The store can start with a DIFF of its caller, which is no patch of this store.
            .env("DIFF", "a patch of the caller")
            .stdin(Stdio::null());
        if self.dir.join("overtaken-ends").exists() {
            command.env("KIT_STORE_OVERTAKEN", "ends");
        }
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
        script(&tree.join("bin/tool"), body);
        self.mark(&tree);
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

    /// Gives TREE a digest of this case alone. The cleanup spares a digest that any process of the login names, so
    /// a job of another case would hold an equal tree.
    fn mark(&self, tree: &Path) {
        fs::write(tree.join("mark"), self.path("")).unwrap();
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

    /// The number of unneeded trees beyond which the oldest goes ahead of its time.
    fn most(&self, most: usize) {
        let path = self.dir.join("store/config.json");
        let mut config: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        config["most"] = most.into();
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
    let out = host.ship_as("echo release three", "v1", "says,more,");
    assert!(
        !out.status.success(),
        "an empty name of a check never reaches the channel"
    );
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
    // A description that no host would read never becomes the newest.
    let many: Vec<_> = (0..1200).map(|n| format!("{n:064}")).collect();
    let tree = host.dir.join("long");
    script(&tree.join("bin/tool"), "echo release long");
    let words = [
        "ship",
        &host.path("channel.json"),
        &host.path("key"),
        "tool",
        "v1",
    ];
    let tail = [tree.to_str().unwrap(), "says", "from"];
    let out = host
        .command()
        .args(words)
        .args(tail)
        .args(&many)
        .output()
        .unwrap();
    assert!(text(&out.stderr).contains("too long to ship"), "{out:?}");
    assert_eq!(fs::read(&latest).unwrap(), good);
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
    write_program(&tool, ">", b"#!/bin/sh\necho altered\n");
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
    directory(&uses).unwrap();
    assert_eq!(host.start(), "release one x");
    // The store's own program is damaged, and then the whole store is gone.
    let program = store.join("program");
    let to = fs::read_link(&program).unwrap();
    fs::remove_file(&program).unwrap();
    write_program(&program, ">", b"no program");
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
               [ \"$1\" != wait ] || { sleep 600 & echo $! > \"$2\"; wait; exit; }\necho release job";
    host.ship(job);
    host.pass();
    // A job that ended its first process and left a child, and a reader that only names the path.
    let mut held = Command::new(host.dir.join("work/tool"))
        .args(["wait", &host.path("child")])
        .spawn()
        .unwrap();
    let child = || fs::read_to_string(host.dir.join("child")).unwrap_or_default();
    awaits(|| child().ends_with('\n'), || is_over(&mut held));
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
        .arg("600")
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
        said.contains("in cleanup: it stopped ahead of the next removal: made/tool"),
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
    host.ship("[ \"$1\" != wait ] || exec sleep 600\necho release one \"$@\"");
    host.pass();
    let mut job = Command::new(host.dir.join("work/tool"))
        .arg("wait")
        .spawn()
        .unwrap();
    awaits(|| !host.uses().is_empty(), || is_over(&mut job));
    let said = host.top(&["remove"], 1);
    assert!(said.contains("a job that started from it runs"), "{said}");
    let why = "A job reads its programs from there until it ends, and `remove` ends no job. Run remove again";
    assert!(said.contains(why), "{said}");
    assert!(host.dir.join("state/store").exists());
    assert_eq!(host.start(), "own x");
    assert!(job.try_wait().unwrap().is_none(), "the job goes on");
    job.kill().unwrap();
    job.wait().unwrap();
    host.top(&["remove"], 0);
    assert!(!host.dir.join("state/store").exists());
    assert!(!host.dir.join("store").exists());
}

#[test]
fn a_new_link_leads_to_the_release_in_use_also_where_it_does_not_fit_the_join() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.pass();
    script(&host.dir.join("mine/bin/tool"), "echo mine \"$@\"");
    let links = ["kit", "later", "mine"].map(|name| host.dir.join("work").join(name));
    std::os::unix::fs::symlink(host.dir.join("mine"), &links[2]).unwrap();
    let file = host.dir.join("made.json");
    change(&file, |join| {
        join["contract"] = "v2".into();
        join["links"] = json!(links);
    });
    let said = host.top(&["join", file.to_str().unwrap()], 0);
    assert!(said.contains("release 1 does not fit its policy"), "{said}");
    assert_eq!(host.start(), "own x");
    for link in links {
        let mut tool = Command::new(link.join("bin/tool"));
        let out = tool.arg("x").output().unwrap();
        assert_eq!(text(&out.stdout), "release one x", "{}", link.display());
    }
}

#[test]
fn a_release_that_waited_is_laid_also_behind_a_change_of_contract() {
    let whole = Whole::new();
    whole.test("ready", "test -e open");
    let page = ("page", "one\n");
    whole.ship(&[("LEAD.md", "read this\n"), page, ("ops/tick", TICK)]);
    whole.host.pass();
    assert!(whole.at("page").symlink_metadata().is_err());
    whole.renew(&[("contract", json!("v2"))]);
    assert!(whole.at("page").symlink_metadata().is_err());
    fs::write(whole.at("open"), "").unwrap();
    let said = whole.host.pass();
    assert!(said.contains("release 1 does not fit"), "{said}");
    assert_eq!(whole.read("page"), "one\n");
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
    directory(program.parent().unwrap()).unwrap();
    copy_program(PROGRAM, &program);
    change(&program);
    host.mark(&tree);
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
        write_program(p, ">", b"#!/bin/sh\necho wrong build >&2; exit 2\n");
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
        script(p, &format!("[ \"$1 $2\" != \"pass {}\" ] || {{ echo fails in use >&2; exit 5; }}\nexec \"$(dirname \"$(readlink -f \"$0\")\")/real\" \"$@\"", host.path("store")));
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
        write_program(path, ">>", bytes);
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
    // Each ship is the store's next release, and its program says that number.
    let mut newest = 1;
    host.ship("echo release 1 \"$@\"");
    host.pass();
    // The kills spread over the whole of a pass.
    for n in 1..60u32 {
        if n % 3 == 0 {
            newest += 1;
            host.ship(&format!("echo release {newest} \"$@\""));
        }
        let mut pass = host
            .command()
            .args(["pass", &host.path("store")])
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_micros(u64::from(n) * 400));
        let _ = pass.kill();
        pass.wait().unwrap();
        let said = host.start();
        assert!(said.starts_with("release "), "behind kill {n}: {said}");
        let _ = Command::new("pkill")
            .args(["-f", &host.path("store/store/made.tool/releases")])
            .status();
    }
    // The newest release of the loop can wait like a failed one once its tries were cut. One more
    // ships behind the last kill: no try of it is on record, so no wait holds it back.
    newest += 1;
    host.ship(&format!("echo release {newest} \"$@\""));
    // Where the record names a release as active and not yet exercised, a pass takes that release
    // ahead of newer work, and the newest takes one pass more. A release that three kills cut gives
    // way to the newest at once. No pass behind the kills names a fault.
    let status = || {
        let data = host.ok(&["status", "--json", &host.path("store")]);
        serde_json::from_str::<Value>(&data).unwrap()["campaigns"][0].take()
    };
    let seen = status();
    let (cut, failure) = (&seen["active"], &seen["failure"]);
    let spent = failure["interrupted"] == true
        && failure["generation"] == *cut
        && failure["attempts"].as_u64() >= Some(3);
    let provisional = *cut != seen["exercised"] && !spent;
    let whole = || {
        let said = host.pass();
        assert!(
            !said.contains("fault") && !said.contains("does not read"),
            "{said}"
        );
        said
    };
    let mut said = whole();
    if provisional {
        // The pass repeated the cut exercise, and a start is on that release and not on the newest.
        assert_eq!(status()["exercised"], *cut, "{said}");
        let number = cut.as_u64().unwrap() / 1000;
        assert_eq!(host.start(), format!("release {number} x"), "{said}");
        said = whole();
    }
    assert_eq!(host.start(), format!("release {newest} x"), "{said}");
    // A kill inside the copy of a release leaves that copy unfinished beside the releases or beside the
    // registry's copies, and a cleanup removes it once it is more than a day old. Each one gets that day
    // here, and one more stands in each place, so that every run has such a copy.
    let store = host.dir.join("store/store/made.tool");
    let places = ["releases", "registry/tool"].map(|place| store.join(place));
    for place in &places {
        directory(place.join(format!(".{}.export-7-8-9", "5".repeat(64)))).unwrap();
    }
    let unfinished = || {
        let entries = places.iter().flat_map(|place| fs::read_dir(place).unwrap());
        let paths = entries.map(|entry| entry.unwrap().path());
        paths
            .filter(|path| path.file_name().unwrap().len() != 64)
            .collect::<Vec<_>>()
    };
    for copy in unfinished() {
        let day = std::time::SystemTime::now() - Duration::from_secs(25 * 3600);
        fs::File::open(copy).unwrap().set_modified(day).unwrap();
    }
    let said = whole();
    assert!(unfinished().is_empty(), "{said}");
    assert!(host.releases() <= 3, "{said}");
}

/// Makes the campaign's check write down each release it judges. While the gate stands the check says
/// so and waits, and it fails once the gate is gone.
fn gated(host: &Host) {
    let [gate, held, judged] = ["gate", "held", "judged"].map(|name| host.path(name));
    script(
        &host.dir.join("store/checks/made/tool/own/says"),
        &format!(
            "echo $GENERATION >>{judged}\n\
             [ ! -e {gate} ] || {{ while [ -e {gate} ]; do : >{held}; sleep 0.01; done; rm {held}; exit 1; }}\n\
             \"$TREE/bin/tool\" probe >out && grep -q '^release ' out"
        ),
    );
}

/// One pass with the gate standing: true where it was killed inside the checks, and false where it
/// ended by itself.
fn cut(host: &Host) -> bool {
    let (gate, held) = (host.dir.join("gate"), host.dir.join("held"));
    fs::write(&gate, "").unwrap();
    let mut pass = host
        .command()
        .args(["pass", &host.path("store")])
        .spawn()
        .unwrap();
    let mut reached = true;
    while reached && !held.exists() {
        reached = pass.try_wait().unwrap().is_none();
        std::thread::yield_now();
    }
    if reached {
        pass.kill().unwrap();
    }
    // A pass that the check held ends by the kill, and any other by itself.
    assert_eq!(pass.wait().unwrap().signal(), reached.then_some(9));
    // The check that a killed pass left behind ends once the gate is gone.
    fs::remove_file(&gate).unwrap();
    awaits(|| !held.exists(), || false);
    reached
}

#[test]
fn an_exercise_that_a_kill_cut_is_repeated_by_the_next_pass() {
    let host = Host::new();
    gated(&host);
    host.ship("echo release 1 \"$@\"");
    host.pass();
    let active = || {
        let data = host.ok(&["status", "--json", &host.path("store")]);
        let data: Value = serde_json::from_str(&data).unwrap();
        data["campaigns"][0]["active"].clone()
    };
    host.ship("echo release 2 \"$@\"");
    assert!(cut(&host));
    assert_eq!(active(), 2000);
    // No job takes a release that has not passed.
    assert_eq!(host.start(), "release 1 x");
    // A newer release that does not fit is never taken, and the cut exercise is repeated under it.
    let out = host.ship_as("echo release 3 \"$@\"", "v2", "says");
    assert!(out.status.success(), "{out:?}");
    let said = host.pass();
    assert!(
        said.contains("made tool: runs release 2. release 3 does not fit"),
        "{said}"
    );
    assert_eq!(host.start(), "release 2 x");
    // A cut release that is the newest is repeated with no ship between.
    host.ship("echo release 4 \"$@\"");
    assert!(cut(&host));
    assert_eq!(active(), 4000);
    assert_eq!(host.start(), "release 2 x");
    let said = host.pass();
    assert!(
        said.contains("made tool: runs release 4, the newest"),
        "{said}"
    );
    assert_eq!(host.start(), "release 4 x");
    // The checks of each cut release ran twice, and those of the release that does not fit never.
    let judged = fs::read_to_string(host.dir.join("judged")).unwrap();
    assert_eq!(judged, "1000\n2000\n2000\n4000\n4000\n");
}

#[test]
fn a_release_that_came_ahead_of_a_change_of_contract_is_taken_behind_it() {
    let host = Host::new();
    let joins = |contract: &str, checks: Value| {
        change(&host.dir.join("made.json"), |join| {
            join["contract"] = contract.into();
            join["checks"] = checks.clone();
        });
        host.top(&["join", &host.path("made.json")], 0)
    };
    host.ship("echo release one \"$@\"");
    host.pass();
    let out = host.ship_as("echo release two \"$@\"", "v2", "says");
    assert!(out.status.success(), "{out:?}");
    let said = host.pass();
    assert!(said.contains("release 2 does not fit"), "{said}");
    let said = joins("v2", json!({"says": "says", "more": "says"}));
    assert!(said.contains("release 2 does not fit"), "{said}");
    assert_eq!(host.start(), "own x");
    for _ in 0..2 {
        let said = joins("v2", json!({"says": "says"}));
        assert!(said.contains("runs release 2, the newest"), "{said}");
        assert_eq!(host.start(), "release two x");
    }
    host.ship("echo release three \"$@\"");
    let said = host.pass();
    assert!(said.contains("release 3 does not fit"), "{said}");
    assert_eq!(host.start(), "release two x");
}

#[test]
fn a_refused_release_waits_where_the_channel_went_back_to_an_earlier_one() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.pass();
    let latest = host.dir.join("channel/tool/latest.json");
    let mut earlier = Vec::new();
    for (body, contract, why) in [
        ("exit 3", "v1", "release 2 failed once"),
        ("echo release three \"$@\"", "v2", "release 3 does not fit"),
    ] {
        earlier.push(fs::read(&latest).unwrap());
        let out = host.ship_as(body, contract, "says");
        assert!(out.status.success(), "{out:?}");
        let said = host.pass();
        assert!(said.contains(why), "{said}");
    }
    let newest = fs::read(&latest).unwrap();
    fs::write(&latest, &earlier[1]).unwrap();
    change(&host.dir.join("made.json"), |join| {
        join["contract"] = "v2".into()
    });
    let said = host.top(&["join", &host.path("made.json")], 1);
    for why in [
        "newest is release 2, behind release 3 here",
        ". release 2 failed once since ",
        ". This delivery of release 3 did not fit the join when it arrived",
    ] {
        assert!(said.contains(why), "{said}");
    }
    assert_eq!(host.start(), "own x");
    fs::write(&latest, newest).unwrap();
    host.pass();
    assert_eq!(host.start(), "release three x");
}

#[test]
fn a_refused_release_waits_where_the_channel_began_anew_and_has_another_one_with_its_number() {
    let host = Host::new();
    let ships = |name: &str, contract: &str| {
        let out = host.ship_as(&format!("echo release {name} \"$@\""), contract, "says");
        assert!(out.status.success(), "{out:?}");
    };
    ships("one", "v1");
    host.pass();
    ships("two", "v2");
    host.pass();
    fs::remove_dir_all(host.dir.join("channel/tool")).unwrap();
    ships("other one", "v1");
    ships("other two", "v2");
    fs::remove_dir_all(host.dir.join("channel/tool/archives")).unwrap();
    change(&host.dir.join("made.json"), |join| {
        join["contract"] = "v2".into()
    });
    let said = host.top(&["join", &host.path("made.json")], 0);
    let why = "This delivery of release 2 did not fit the join when it arrived";
    assert!(said.contains(why), "{said}");
    assert_eq!(host.start(), "own x");
}

#[test]
fn a_refused_release_waits_where_the_channel_names_other_checks_for_it() {
    let host = Host::new();
    for (name, contract, checks) in [("one", "v1", "says"), ("two", "v2", "more,says")] {
        let out = host.ship_as(&format!("echo release {name} \"$@\""), contract, checks);
        assert!(out.status.success(), "{out:?}");
        host.pass();
    }
    let names = |checks: &[&str]| {
        for place in ["channel/tool/latest.json", "channel/tool/releases/2.json"] {
            let mut record = body(&host.dir.join(place));
            record["release"]["checks"] = json!(checks);
            sign_at(&host, place, &record);
        }
    };
    change(&host.dir.join("made.json"), |join| {
        join["contract"] = "v2".into();
        join["checks"] = json!({"says": "says", "more": "says"});
    });
    for other in [
        &["more", "other", "says"][..],
        &["says"],
        &["other", "says"],
    ] {
        names(other);
        let said = host.top(&["join", &host.path("made.json")], 0);
        let why = "This delivery of release 2 did not fit the join when it arrived";
        assert!(said.contains(why), "{other:?}: {said}");
        assert_eq!(host.start(), "own x");
    }
    names(&["more", "says"]);
    host.pass();
    assert_eq!(host.start(), "release two x");
}

#[test]
fn a_pass_asks_for_no_release_that_the_join_still_refuses() {
    let fleet = Fleet::new();
    let tree = fleet.host.made("next", "echo release 2 \"$@\"");
    fleet.publish("ship", &["tool", "v2", &tree, "says", "--stages", "h1 / *"]);
    fleet.pass(1);
    let record = fleet.host.dir.join("channel/tool/releases/2.json");
    fs::remove_file(record).unwrap();
    let said = fleet.pass(1);
    assert!(said.contains("release 2 does not fit"), "{said}");
    assert!(fleet.on(1, &["status"]).status.success(), "{said}");
}

#[test]
fn a_stop_of_a_release_that_came_again_brings_back_what_ran_ahead_of_it() {
    let fleet = Fleet::new();
    let file = fleet.host.dir.join("c1.json");
    let joins = |contract: &str| {
        change(&file, |join| join["contract"] = contract.into());
        fleet.on(1, &["join", file.to_str().unwrap()]);
        fleet.work(1, 1)
    };
    let own = fleet.host.made("own", "echo release 1, repaired \"$@\"");
    let out = fleet.on(1, &["revise", "c1", "tool", &own]);
    assert!(out.status.success(), "{out:?}");
    let selection = "store-1/store/c1.tool/subscriptions/c1/tool/selection.json";
    let chosen = json_at(&fleet.host.dir.join(selection))["exercised"].take();
    let holds = chosen["digest"].as_str().unwrap();
    let tree = fleet.host.made("next", "echo release 2 \"$@\"");
    let words = ["tool", "v2", &tree, "says", "made", holds];
    fleet.publish("ship", &[&words[..], &["--stages", "h1 / *"]].concat());
    assert!(fleet.pass(1).contains("release 2 does not fit"));
    assert_eq!(joins("v2"), "release 2 x");
    fleet.publish("stop", &["tool", "2", "a doubt"]);
    assert_eq!(joins("v1"), "release 1, repaired x");
}

#[test]
fn a_stop_leads_to_the_same_releases_with_and_without_the_retry() {
    let after = [false, true].map(|retried| {
        let host = Host::new();
        gated(&host);
        host.ship("echo release 1 \"$@\"");
        host.pass();
        let publish = |word: &str, words: &[&str]| {
            let [channel, key] = ["channel.json", "key"].map(|name| host.path(name));
            host.ok(&[&[word, &channel, &key], words].concat())
        };
        let ship = |n: u32, contract: &str| {
            let tree = host.made(&format!("next-{n}"), &format!("echo release {n} \"$@\""));
            let stages = ["--stages", "made-host / *"];
            let words = ["tool", contract, &tree, "says"];
            publish("ship", &[&words[..], &stages].concat())
        };
        let joins = |contract: &str| {
            let file = host.dir.join("made.json");
            change(&file, |join| join["contract"] = contract.into());
            host.top(&["join", file.to_str().unwrap()], 0);
            host.start()
        };
        publish("sign", &["tool"]);
        ship(2, "v1");
        assert!(cut(&host));
        ship(3, "v2");
        let said = host.pass();
        let why = "runs release 2. release 3 does not fit";
        assert!(said.contains(why), "{said}");
        if retried {
            assert_eq!(joins("v2"), "release 3 x");
        }
        publish("stop", &["tool", "3", "a doubt"]);
        let first = joins("v1");
        host.pass();
        [first, host.start()]
    });
    assert_eq!(after[0], after[1]);
    assert_eq!(after[0][1], "release 2 x");
}

#[test]
fn a_first_join_with_a_wrong_contract_gets_what_the_channel_has_once_it_is_put_right() {
    let host = Host::bare();
    host.own("own");
    host.join_file("made", "v2", &json!({"says": "says"}));
    host.ship("echo release one \"$@\"");
    let [channel, file] = ["channel.json", "made.json"].map(|name| host.path(name));
    let said = host.top(&["setup", &channel, &file], 0);
    assert!(said.contains("release 1 does not fit"), "{said}");
    assert_eq!(host.start(), "own x");
    change(Path::new(&file), |join| join["contract"] = "v1".into());
    host.top(&["join", &file], 0);
    assert_eq!(host.start(), "release one x");
}

#[test]
fn a_refused_release_is_taken_only_where_the_channel_offers_it_at_that_time() {
    for now in [
        "on offer",
        "stands",
        "stopped",
        "no head",
        "stopped, no head",
        "another trial",
        "another name",
    ] {
        for holds in ["nothing", "the campaign", "a freeze"] {
            let fleet = Fleet::new();
            let host = &fleet.host;
            let ships = |contract: &str, stages: &str| {
                let tree = host.made(&format!("next-{contract}"), "echo release two \"$@\"");
                let words = ["tool", contract, &tree, "says", "--stages", stages];
                fleet.publish("ship", &words)
            };
            ships("v2", "h1 / *");
            assert!(fleet.pass(1).contains("release 2 does not fit"));
            let changes = || {
                if now.starts_with("stopped") {
                    fleet.publish("stop", &["tool", "2", "a doubt"]);
                }
                if now.ends_with("no head") {
                    fs::write(host.dir.join("channel/head.json"), "{").unwrap();
                }
                if now == "stands" {
                    let mut head = body(&host.dir.join("channel/head.json"));
                    let row = &mut head["kits"]["tool"];
                    row["stands"] = row["staged"]["release"].take();
                    row.as_object_mut().unwrap().remove("staged");
                    sign_head(host, &head);
                }
                if now == "another trial" {
                    ships("v3", "h2 / *");
                }
                if now == "another name" {
                    let channel = host.path("channel.json");
                    fleet.on(1, &["--host", "h3", "setup", &channel]);
                }
            };
            let words = host.dir.join("store-1/words");
            let hold = words.join("c1/KIT-STORE-HOLD");
            match holds {
                "the campaign" => {
                    directory(host.dir.join("said/c1")).unwrap();
                    std::os::unix::fs::symlink(host.dir.join("said"), &words).unwrap();
                    fs::write(&hold, "").unwrap();
                }
                "a freeze" => drop(fleet.publish("freeze", &["a doubt"])),
                _ => changes(),
            }
            let file = host.dir.join("c1.json");
            change(&file, |join| join["contract"] = "v2".into());
            fleet.on(1, &["join", file.to_str().unwrap()]);
            if holds != "nothing" {
                assert_eq!(fleet.work(1, 1), "own x");
                match holds {
                    "a freeze" => drop(fleet.publish("lift", &[])),
                    _ => fs::remove_file(&hold).unwrap(),
                }
                changes();
            }
            let said = fleet.pass(1);
            let runs = match now {
                "on offer" | "stands" => "release two x",
                _ => "own x",
            };
            assert_eq!(fleet.work(1, 1), runs, "{now}, {holds}: {said}");
            let waits = said.contains("This delivery of release 2 did not fit the join");
            let goes = ["on offer", "stands", "stopped"].contains(&now);
            assert_eq!(waits, !goes, "{now}, {holds}: {said}");
        }
    }
}

/// Host 1's v3 join refuses release 1 when `stop` selects it as the rollback target for release 2.
fn refuses_its_way_back() -> Fleet {
    let fleet = Fleet::new();
    let tree = fleet.host.made("next", "echo release 2 \"$@\"");
    let words = ["tool", "v1", &tree, "says,more", "--stages", "h1 / *"];
    fleet.publish("ship", &words);
    fleet.joins("v1");
    assert_eq!(fleet.work(1, 1), "release 2 x");
    fleet.joins("v3");
    assert_eq!(fleet.work(1, 1), "own x");
    fleet.publish("stop", &["tool", "2", "a doubt"]);
    let said = fleet.pass(1);
    assert!(said.contains("release 1 does not fit"), "{said}");
    fleet
}

impl Fleet {
    fn joins(&self, contract: &str) -> String {
        let file = self.host.dir.join("c1.json");
        change(&file, |join| {
            join["contract"] = contract.into();
            join["checks"] = json!({"says": "says", "more": "says"});
        });
        let out = self.on(1, &["join", file.to_str().unwrap()]);
        text(&out.stdout) + &text(&out.stderr)
    }

    fn renews(&self, contract: &str) -> String {
        let file = self.host.dir.join("c1.json");
        change(&file, |join| join["contract"] = contract.into());
        self.on(1, &["join", file.to_str().unwrap()]);
        self.pass(1)
    }
}

#[test]
fn a_way_back_that_did_not_fit_stays_out_until_the_next_release() {
    let fleet = refuses_its_way_back();
    let said = fleet.joins("v1");
    let why = "This delivery of release 1 did not fit the join when it arrived";
    assert!(said.contains(why), "{said}");
    fleet.pass(1);
    assert_eq!(fleet.work(1, 1), "release 2 x");
    let tree = fleet.host.made("later", "echo release 3 \"$@\"");
    let words = ["tool", "v1", &tree, "says,more", "--stages", "h1 / *"];
    fleet.publish("ship", &words);
    fleet.pass(1);
    assert_eq!(fleet.work(1, 1), "release 3 x");
}

/// Stopping release 2 makes release 1 the fallback for host 1. The incompatibility mark from its v0 join still applies after the host renews with v1.
#[test]
fn no_host_begins_with_a_way_back_that_its_join_refused() {
    for harm in [false, true] {
        let fleet = Fleet::new();
        fleet.on(1, &["leave", "c1", "tool"]);
        assert!(fleet.renews("v0").contains("release 1 does not fit"));
        let tree = fleet.host.made("next", "echo release 2 \"$@\"");
        let words = ["tool", "v2", &tree, "says", "--stages", "h1 / *"];
        fleet.publish("ship", &words);
        assert!(fleet.pass(1).contains("release 2 does not fit"));
        fleet.publish("stop", &["tool", "2", "a doubt"]);
        assert!(fleet.pass(1).contains("release 1 does not fit"));
        if harm {
            fleet.call("stop", &["tool", "1", "it loses rows"]);
            fleet.publish("lift", &["tool"]);
        }
        let said = fleet.renews("v1");
        assert!(said.contains("is still marked incompatible"), "{said}");
        assert_eq!(fleet.work(1, 1), "own x", "{harm}");
    }
}

/// Release 1 stands and lies at host 1 as a release that its v2 join refused.
#[test]
fn a_refused_release_that_does_harm_starts_at_no_host() {
    for harm in [false, true] {
        let fleet = Fleet::new();
        fleet.on(1, &["leave", "c1", "tool"]);
        assert!(fleet.renews("v2").contains("release 1 does not fit"));
        if harm {
            let out = fleet.call("stop", &["tool", "1", "it loses rows"]);
            let said = text(&out.stderr);
            assert!(said.contains("no new host takes it"), "{out:?}");
            fleet.publish("lift", &["tool"]);
        }
        fleet.renews("v1");
        let runs = ["release 1 x", "own x"][usize::from(harm)];
        assert_eq!(fleet.work(1, 1), runs, "{harm}");
    }
}

#[test]
fn a_refused_release_waits_where_the_campaign_has_a_revision_that_it_lacks() {
    let host = Host::new();
    gated(&host);
    host.ship("echo release 1 \"$@\"");
    host.pass();
    let [gate, held] = ["gate", "held"].map(|name| host.dir.join(name));
    fs::write(&gate, "").unwrap();
    let own = host.made("own", "echo release 1, repaired \"$@\"");
    let mut revise = host.command();
    revise.args(["--top", &host.path("store"), "revise", "made", "tool", &own]);
    let mut revise = revise.spawn().unwrap();
    while !held.exists() {
        assert!(revise.try_wait().unwrap().is_none());
        std::thread::yield_now();
    }
    revise.kill().unwrap();
    revise.wait().unwrap();
    fs::remove_file(gate).unwrap();
    awaits(|| !held.exists(), || false);
    let out = host.ship_as("echo release 2 \"$@\"", "v2", "says");
    assert!(out.status.success(), "{out:?}");
    let said = host.pass();
    assert!(said.contains("release 2 does not fit"), "{said}");
    assert_eq!(host.start(), "release 1, repaired x");
    change(&host.dir.join("made.json"), |join| {
        join["contract"] = "v2".into()
    });
    let said = host.top(&["join", &host.path("made.json")], 0);
    let why = "This delivery of release 2 did not fit the join when it arrived";
    assert!(said.contains(why), "{said}");
    host.pass();
    assert_eq!(host.start(), "own x");
}

impl Whole {
    fn page(&self, text: &str) -> PathBuf {
        self.made(&[
            ("LEAD.md", "read this\n"),
            ("page", text),
            ("ops/tick", TICK),
        ])
    }

    fn ship_as(&self, contract: &str, tree: &Path) {
        let [channel, key] = ["channel.json", "key"].map(|name| self.host.path(name));
        let tree = tree.to_str().unwrap();
        self.host
            .ok(&["ship", &channel, &key, "camp", contract, tree, "reads"]);
    }

    fn texts(&self) -> [String; 2] {
        ["LEAD.md", "page"].map(|name| self.read(name))
    }
}

/// `whole` runs its own revision of release 1 and refuses release 2, whose contract is `v2`.
fn refuses_a_release_with_its_own_changes() -> Whole {
    let whole = Whole::new();
    whole.ship_as("v1", &whole.page("one\n"));
    whole.host.pass();
    fs::write(whole.at("LEAD.md"), "read this, and mine\n").unwrap();
    whole.revise();
    whole.ship_as("v2", &whole.page("two\n"));
    let said = whole.host.pass();
    let why = "release 2 in this campaign's own revision 1 does not fit";
    assert!(said.contains(why), "{said}");
    whole
}

#[test]
fn a_refused_release_that_holds_a_revision_stays_out_until_the_next_one() {
    let whole = refuses_a_release_with_its_own_changes();
    whole.renew(&[("contract", json!("v2"))]);
    let said = whole.host.pass();
    assert!(said.contains("is still marked incompatible"), "{said}");
    assert_eq!(whole.texts(), ["read this, and mine\n", "one\n"]);
    whole.ship_as("v2", &whole.page("three\n"));
    whole.host.pass();
    assert_eq!(whole.texts(), ["read this, and mine\n", "three\n"]);
}

#[test]
fn a_release_whose_checks_end_three_passes_gives_way_to_its_successor() {
    let host = Host::new();
    gated(&host);
    host.ship("echo release 1 \"$@\"");
    host.pass();
    host.ship("echo release 2 \"$@\"");
    assert!(cut(&host) && cut(&host));
    // A release whose checks ended two passes is still taken up again ahead of its successor.
    host.ship("echo release 3 \"$@\"");
    assert!(cut(&host));
    let judged = || fs::read_to_string(host.dir.join("judged")).unwrap();
    assert_eq!(judged(), "1000\n2000\n2000\n2000\n");
    assert_eq!(host.start(), "release 1 x");
    // Behind the third such pass the successor is judged at once, and the older release no more.
    let said = host.pass();
    assert!(
        said.contains("made tool: runs release 3, the newest"),
        "{said}"
    );
    assert_eq!(host.start(), "release 3 x");
    assert_eq!(judged(), "1000\n2000\n2000\n2000\n3000\n");
}

#[test]
fn the_cleanup_takes_an_unfinished_copy_by_its_whole_name_alone() {
    let host = Host::new();
    host.ship("echo release 1 \"$@\"");
    host.pass();
    let store = host.dir.join("store/store/made.tool");
    let digest = "5".repeat(64);
    // An unfinished copy of an install in each place, and one more that is not yet a day old.
    let copies = ["releases", "registry/tool"]
        .map(|place| store.join(place).join(format!(".{digest}.export-7-8-9")));
    let young = store.join(format!("releases/.{digest}.export-7-8-10"));
    // Directories whose names only hold the mark, and a file under the whole name.
    let others = [
        "notes.export-backup".to_owned(),
        format!(".{digest}.export-7-8"),
        format!(".{digest}.export-7-8-x"),
        format!("{digest}.export-7-8-9"),
    ]
    .map(|name| store.join("releases").join(name));
    let file = store.join(format!("releases/.{digest}.export-1-2-3"));
    for dir in copies.iter().chain(&others).chain([&young]) {
        directory(dir).unwrap();
    }
    fs::write(&file, "").unwrap();
    let day = std::time::SystemTime::now() - Duration::from_secs(25 * 3600);
    for path in copies.iter().chain(&others).chain([&file]) {
        fs::File::open(path).unwrap().set_modified(day).unwrap();
    }
    let said = host.pass();
    assert!(!said.contains("fault"), "{said}");
    for copy in &copies {
        assert!(!copy.exists(), "{}", copy.display());
    }
    for kept in others.iter().chain([&file, &young]) {
        assert!(kept.exists(), "{}", kept.display());
    }
}

#[test]
fn the_fleet_shows_what_every_host_last_said() {
    let host = Host::new();
    host.ship("exit 3");
    host.pass();
    let said = host.ok(&["fleet", &host.path("channel.json")]);
    assert!(said.contains("made-host: last pass "), "{said}");
    // Eleven minutes are the ordinary age of a report from a host with nothing new.
    let path = host.dir.join("channel/hosts/made-host.json");
    let report: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    for (minutes, silent) in [(11, false), (25, true)] {
        let ago = format!("{minutes} minutes ago");
        let at = Command::new("date")
            .args(["-u", "-d", &ago, "+%FT%T.000Z"])
            .output()
            .unwrap();
        let mut old = report.clone();
        old["at"] = text(&at.stdout).into();
        fs::write(&path, old.to_string()).unwrap();
        let said = host.ok(&["fleet", &host.path("channel.json")]);
        assert_eq!(said.contains("SILENT"), silent, "{said}");
    }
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
        directory(work.join("ops/state")).unwrap();
        fs::write(work.join("ops/state/rows"), "1\n2\n").unwrap();
        fs::write(work.join("LEAD.md"), "read this\n").unwrap();
        fs::set_permissions(work.join("LEAD.md"), Permissions::from_mode(0o644)).unwrap();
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
        self.ship_on(files, &[]);
    }

    /// Ships a release that states that it holds the revisions HOLDS.
    fn ship_on(&self, files: &[(&str, &str)], holds: &[&str]) {
        self.ship_tree(&self.made(files), holds);
    }

    /// The tree of a release with these files.
    fn made(&self, files: &[(&str, &str)]) -> PathBuf {
        let tree = self
            .host
            .dir
            .join(format!("tree-{}", NEXT.fetch_add(1, Ordering::Relaxed)));
        script(&tree.join(".kit/checks/reads"), "test -s \"$TREE/LEAD.md\"");
        self.host.mark(&tree.join(".kit"));
        for (path, body) in files {
            if path.ends_with("tick") {
                script(&tree.join(path), body);
            } else {
                directory(tree.join(path).parent().unwrap()).unwrap();
                fs::write(tree.join(path), body).unwrap();
            }
        }
        tree
    }

    fn ship_tree(&self, tree: &Path, holds: &[&str]) {
        let words = [
            "ship",
            &self.host.path("channel.json"),
            &self.host.path("key"),
            "camp",
            "v1",
            tree.to_str().unwrap(),
            "reads",
            "made",
        ];
        self.host.ok(&[&words[..], holds].concat());
    }

    /// Joins anew with these fields beside the others.
    fn renew(&self, fields: &[(&str, Value)]) {
        let file = self.host.dir.join("whole.json");
        let mut join: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        for (name, value) in fields {
            join[*name] = value.clone();
        }
        fs::write(&file, join.to_string()).unwrap();
        self.host.top(&["join", &self.host.path("whole.json")], 0);
    }

    /// Gives the campaign's test NAME, `ready` or `after`, this text.
    fn test(&self, name: &str, body: &str) {
        script(&self.host.dir.join(name), body);
        self.renew(&[(name, name.into())]);
    }

    fn close(&self, path: &str, mode: u32) {
        fs::set_permissions(self.at(path), Permissions::from_mode(mode)).unwrap();
    }

    /// The permissions of each of these directories. Another entry has none.
    fn modes(&self, paths: &[&str]) -> Vec<u32> {
        let kinds = paths.iter().map(|path| self.at(path).symlink_metadata());
        kinds
            .filter_map(|kind| kind.ok().filter(|kind| kind.is_dir()))
            .map(|kind| kind.permissions().mode() & 0o7777)
            .collect()
    }

    /// What the lays have left between the campaign's files.
    fn strays(&self) -> String {
        let mut find = Command::new("find");
        let find = find.arg(self.at("")).args(["-name", "*.kit-store-*"]);
        text(&find.output().unwrap().stdout)
    }

    /// Makes what stands in the campaign's directory its own revision, and returns its digest.
    fn revise(&self) -> String {
        self.host.top(&["revise", "whole", "camp"], 0);
        self.revision()
    }

    fn revision(&self) -> String {
        let record = self.host.dir.join("store/lays/whole.camp.json");
        let held: Value = serde_json::from_slice(&fs::read(record).unwrap()).unwrap();
        held["digest"].as_str().unwrap().to_owned()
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
    whole.ship(&[
        ("LEAD.md", "read this\n"),
        ("ops/tick", TICK),
        ("quiet", "q"),
    ]);
    whole.host.pass();
    // A file that the release leaves out comes back with the mode that the campaign gave it.
    fs::set_permissions(whole.at("quiet"), Permissions::from_mode(0o604)).unwrap();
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
fn a_mode_that_only_the_group_can_start_is_a_program_on_both_sides() {
    let whole = Whole::new();
    fs::set_permissions(whole.at("LEAD.md"), Permissions::from_mode(0o654)).unwrap();
    let tree = whole.host.dir.join("odd");
    script(&tree.join(".kit/checks/reads"), "exit 0");
    script(&tree.join("ops/tick"), TICK);
    fs::write(tree.join("LEAD.md"), "read this\n").unwrap();
    fs::set_permissions(tree.join("LEAD.md"), Permissions::from_mode(0o654)).unwrap();
    whole.ship_tree(&tree, &[]);
    // The umask of the host's login takes no permission from a release.
    let out = Command::new("sh")
        .args(["-c", "umask 077; exec \"$@\"", "sh", PROGRAM, "--no-units"])
        .args([
            "--top",
            &whole.host.path("store"),
            "--host",
            "made-host",
            "pass",
        ])
        .env("XDG_STATE_HOME", whole.host.dir.join("state"))
        .env("TMPDIR", &whole.host.dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let said = whole.host.ok(&["status", &whole.host.path("store")]);
    assert!(
        said.contains("camp holds release 1") && !said.contains("changed"),
        "{said}"
    );
    // The release's next bytes of that file keep the mode that stands in the campaign, and not that of the
    // shipped file, which its owner can start as well.
    fs::write(tree.join("LEAD.md"), "read that\n").unwrap();
    fs::set_permissions(tree.join("LEAD.md"), Permissions::from_mode(0o754)).unwrap();
    whole.ship_tree(&tree, &[]);
    whole.host.pass();
    let mode = whole.at("LEAD.md").metadata().unwrap().permissions().mode();
    assert_eq!(whole.read("LEAD.md"), "read that\n");
    assert_eq!(mode & 0o7777, 0o654);
}

#[test]
fn a_link_in_the_campaigns_directory_leads_no_file_out_of_it() {
    let whole = Whole::new();
    let outside = whole.host.dir.join("outside");
    directory(&outside).unwrap();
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
    // A file that a kill cut off in the middle of its bytes would show.
    let long = |n: u32| format!("{n} ").repeat(20_000);
    let names: Vec<_> = (0..40).map(|n| format!("part/{n}")).collect();
    let ship = |word: &str, slot: &str| {
        let mut files = vec![("LEAD.md", word), ("ops/tick", TICK), (slot, word)];
        files.extend(names.iter().map(|name| (name.as_str(), word)));
        whole.ship(&files);
    };
    // The first release holds what stands.
    fs::write(whole.at("LEAD.md"), long(0)).unwrap();
    ship(&long(0), "slot/0");
    whole.host.pass();
    for n in 1..40u32 {
        let word = long(n);
        // Each release brings a file in the place of a directory that holds none.
        let slot = format!("slot/{n}");
        directory(whole.at(&slot).join("deep")).unwrap();
        ship(&word, &slot);
        let mut pass = whole
            .host
            .command()
            .args(["pass", &whole.host.path("store")])
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_micros(u64::from(n) * 700));
        let _ = pass.kill();
        pass.wait().unwrap();
        // Right behind the kill each file is whole, of this release or of the one before it.
        let before = long(n - 1);
        for name in &names {
            let now = whole.read(name);
            assert!(
                now == before || now == word,
                "kill {n}, {name}: {} bytes",
                now.len()
            );
        }
        let said = whole.host.pass();
        let said = said + &whole.host.pass();
        assert!(
            !said.contains("not laid") && !said.contains("changed by"),
            "kill {n}: {said}"
        );
        for name in &names {
            assert!(whole.read(name) == word, "kill {n}, {name}");
        }
        assert!(whole.read(&slot) == word, "kill {n}, {slot}");
        // A kill right behind the record leaves its last removals to the next look.
        let seen = whole.host.path("changed");
        whole.host.top(&["changed", "whole", "camp", &seen], 0);
        assert_eq!(whole.strays(), "", "kill {n}");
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

#[test]
fn a_link_of_the_campaigns_own_comes_back_and_a_failed_join_leaves_it() {
    let host = Host::new();
    host.top(&["leave", "made", "tool"], 0);
    let link = host.dir.join("work/kit");
    std::os::unix::fs::symlink("v3", &link).unwrap();
    fs::rename(host.dir.join("says"), host.dir.join("aside")).unwrap();
    let said = host.top(&["join", &host.path("made.json")], 1);
    assert!(said.contains("says"), "{said}");
    assert_eq!(fs::read_link(&link).unwrap(), Path::new("v3"));
    fs::rename(host.dir.join("aside"), host.dir.join("says")).unwrap();
    host.ship("echo release one \"$@\"");
    host.top(&["join", &host.path("made.json")], 0);
    assert!(link.join("bin/tool").exists());
    host.top(&["leave", "made", "tool"], 0);
    assert_eq!(fs::read_link(&link).unwrap(), Path::new("v3"));
    // One that the campaign moved elsewhere since the join is its own.
    host.top(&["join", &host.path("made.json")], 0);
    fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink("v4", &link).unwrap();
    let said = host.top(&["leave", "made", "tool"], 0);
    assert!(
        said.contains("work/kit was changed by hand and stays"),
        "{said}"
    );
    assert_eq!(fs::read_link(&link).unwrap(), Path::new("v4"));
}

#[test]
fn no_campaign_leaves_while_its_own_program_is_lost() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.pass();
    let own = host.dir.join("work/tool.own");
    let body = fs::read(&own).unwrap();
    fs::remove_file(&own).unwrap();
    assert!(host
        .pass()
        .contains("tool.own is lost, so nothing starts where the store cannot"));
    let said = host.top(&["remove"], 1);
    assert!(
        said.contains("the store stays") && said.contains("tool.own is lost"),
        "{said}"
    );
    assert_eq!(host.start(), "release one x");
    write_program(&own, ">", &body);
    fs::set_permissions(&own, Permissions::from_mode(0o755)).unwrap();
    host.top(&["remove"], 0);
    assert_eq!(host.start(), "own x");
}

#[test]
fn setups_at_one_moment_keep_the_campaigns_program() {
    let host = Host::new();
    host.top(&["remove"], 0);
    let before = fs::read(host.dir.join("work/tool")).unwrap();
    for _ in 0..12 {
        let setups: Vec<_> = (0..3)
            .map(|_| {
                host.command()
                    .args(["--no-units", "--top", &host.path("store"), "setup"])
                    .args([host.path("channel.json"), host.path("made.json")])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .unwrap()
            })
            .collect();
        for mut setup in setups {
            assert!(setup.wait().unwrap().success());
        }
        host.top(&["remove"], 0);
        assert_eq!(fs::read(host.dir.join("work/tool")).unwrap(), before);
    }
}

#[test]
fn a_start_that_was_held_up_past_a_leave_finds_the_program_in_its_place() {
    let host = Host::new();
    let run = |own: &str| {
        let store = host.path("store");
        let words = [
            "run", &store, "made", "tool", "--else", own, "bin/tool", "x",
        ];
        host.command().args(words).output().unwrap()
    };
    let own = host.path("work/tool.own");
    host.top(&["leave", "made", "tool"], 0);
    assert_eq!(text(&run(&own).stdout), "own x");
    // A launcher whose own program is lost leads to no second launcher.
    host.top(&["join", &host.path("made.json")], 0);
    fs::rename(&own, host.path("aside")).unwrap();
    assert_eq!(run(&own).status.code(), Some(127));
    fs::rename(host.path("aside"), &own).unwrap();
}

#[test]
fn no_start_is_lost_while_a_campaign_leaves() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.pass();
    let done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let end = Sets(&done);
        let starters: Vec<_> = (0..6)
            .map(|_| {
                scope.spawn(|| {
                    let mut starts = 0;
                    while !done.load(Ordering::Relaxed) {
                        // Another thread's launcher can be half written at no moment.
                        let said = host.start();
                        assert!(said == "own x" || said == "release one x", "{said}");
                        starts += 1;
                    }
                    starts
                })
            })
            .collect();
        for _ in 0..4 {
            host.top(&["leave", "made", "tool"], 0);
            host.top(&["join", &host.path("made.json")], 0);
        }
        drop(end);
        let starts: u32 = starters.into_iter().map(|s| s.join().unwrap()).sum();
        assert!(starts > 100, "{starts}");
    });
}

#[test]
fn a_directory_that_is_no_store_is_neither_taken_nor_emptied() {
    let host = Host::new();
    directory(host.dir.join("ledger")).unwrap();
    fs::write(host.dir.join("ledger/rows"), "1").unwrap();
    let words = [
        "--no-units",
        "--top",
        &host.path("ledger"),
        "setup",
        &host.path("channel.json"),
    ];
    let out = host.command().args(words).output().unwrap();
    assert!(
        !out.status.success() && text(&out.stderr).contains("holds rows"),
        "{out:?}"
    );
    fs::write(host.dir.join("store/notes"), "mine").unwrap();
    let said = host.top(&["remove"], 0);
    assert!(
        said.contains("holds other files, which stay: notes"),
        "{said}"
    );
    assert!(!said.contains("store is removed\n"), "{said}");
    assert_eq!(
        fs::read_to_string(host.dir.join("store/notes")).unwrap(),
        "mine"
    );
}

/// A kill inside a write leaves the new file beside its record. Rejects a pass that lets these pile up, one that takes the
/// file of a writer that still runs, and a removal that keeps its directory for them.
#[test]
fn the_file_of_a_killed_writer_goes_with_the_next_pass_and_holds_no_removal() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.pass();
    let mut ended = Command::new("true").spawn().unwrap();
    ended.wait().unwrap();
    let places = [
        "state.json",
        "joins/made.tool.json",
        "lays/x.json",
        "checks/made/tool/bases",
    ];
    let leave = |writer: u32| {
        places.map(|place| {
            let (dir, name) = place.rsplit_once('/').unwrap_or(("", place));
            let file = host
                .dir
                .join("store")
                .join(dir)
                .join(format!(".{name}.new-{writer}"));
            fs::write(&file, "{").unwrap();
            file
        })
    };
    let (dead, live) = (leave(ended.id()), leave(std::process::id()));
    // Two files of another hand, the second with a name like those of the store.
    let notes = [
        ".note.new-one".to_owned(),
        format!(".note.new-{}", ended.id()),
    ];
    let notes = notes.map(|name| host.dir.join("store").join(name));
    for note in &notes {
        fs::write(note, "no writer's").unwrap();
    }
    let said = host.pass();
    assert!(!said.contains("fault"), "{said}");
    assert_eq!(dead.map(|file| file.exists()), [false; 4]);
    assert_eq!(live.each_ref().map(|file| file.exists()), [true; 4]);
    fs::remove_file(&live[0]).unwrap();
    for note in notes {
        fs::remove_file(note).unwrap();
    }
    // No pass comes between this kill and the removal.
    leave(ended.id());
    let said = host.top(&["remove"], 0);
    assert!(said.ends_with("store is removed"), "{said}");
    assert!(!host.dir.join("store").exists());
}

#[test]
fn a_join_killed_at_any_step_is_finished_by_the_next_and_undone_by_a_leave() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.top(&["leave", "made", "tool"], 0);
    let before = fs::read(host.dir.join("work/tool")).unwrap();
    for n in 0..30u64 {
        let mut join = host
            .command()
            .args([
                "--no-units",
                "--top",
                &host.path("store"),
                "join",
                &host.path("made.json"),
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_micros(n * 300));
        let _ = join.kill();
        join.wait().unwrap();
        let said = host.start();
        assert!(
            said == "own x" || said == "release one x",
            "kill {n}: {said}"
        );
        let said = host.top(&["join", &host.path("made.json")], 0);
        assert!(!said.contains("by hand"), "kill {n}: {said}");
        assert_eq!(
            host.start(),
            "release one x",
            "kill {n}: {said} {:?}",
            host.uses().last()
        );
        host.top(&["leave", "made", "tool"], 0);
        assert_eq!(
            fs::read(host.dir.join("work/tool")).unwrap(),
            before,
            "kill {n}"
        );
        assert!(!host.dir.join("work/tool.own").exists(), "kill {n}");
    }
}

#[test]
fn a_release_without_a_program_that_the_campaign_starts_does_not_pass() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.pass();
    let tree = host.dir.join("bare");
    script(&tree.join("bin/other"), "exit");
    script(&tree.join(".kit/checks/says"), "exit 0");
    script(&host.dir.join("store/checks/made/tool/own/says"), "");
    let words = [
        "ship",
        &host.path("channel.json"),
        &host.path("key"),
        "tool",
        "v1",
    ];
    let more = [tree.to_str().unwrap(), "says"];
    host.ok(&[&words[..], &more[..]].concat());
    let said = host.pass();
    assert!(
        said.contains("the release has no program bin/tool, which made starts"),
        "{said}"
    );
    assert_eq!(host.start(), "release one x");
}

#[test]
fn a_reason_ends_with_the_checks_last_words_and_names_a_check_without_any() {
    let host = Host::new();
    host.ship("i=0; while [ $i -lt 40 ]; do echo \"$i xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\" >&2; i=$((i+1)); done; echo the real fault >&2; exit 1");
    assert!(host.pass().contains("the real fault"));
    host.ship("exit 1");
    assert!(host.pass().contains("check says: "));
}

#[test]
fn damage_of_a_record_a_state_or_an_older_copy_stops_no_update() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.pass();
    host.ship("echo release two \"$@\"");
    fs::write(host.dir.join("store/state.json"), "{").unwrap();
    fs::write(host.dir.join("store/joins/other.kit.json"), "{").unwrap();
    let said = host.pass();
    assert!(
        said.contains("made tool: runs release 2") && said.contains("in joins:"),
        "{said}"
    );
    fs::remove_file(host.dir.join("store/joins/other.kit.json")).unwrap();
    // The way back to a release whose kept copies have changed on disk.
    let store = host.dir.join("store/store/made.tool");
    for place in ["releases", "registry/tool"] {
        for tree in fs::read_dir(store.join(place)).unwrap() {
            let tree = tree.unwrap().path();
            let tool = tree.join("bin/tool");
            if fs::read_to_string(&tool).unwrap().contains("release one") {
                fs::set_permissions(tree, Permissions::from_mode(0o700)).unwrap();
            }
        }
    }
    let one = fs::read_dir(&host.dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| fs::read_to_string(p.join("bin/tool")).is_ok_and(|t| t.contains("release one")));
    let words = [
        "ship",
        &host.path("channel.json"),
        &host.path("key"),
        "tool",
        "v1",
    ];
    let one = one.unwrap();
    host.ok(&[&words[..], &[one.to_str().unwrap(), "says"][..]].concat());
    let said = host.pass();
    assert!(
        said.contains("runs release 3, the newest") && !said.contains("fault"),
        "{said}"
    );
    assert_eq!(host.start(), "release one x");
    // A verifier that is gone is a fault with a name.
    fs::remove_file(host.dir.join("store/checks/made/tool/verify")).unwrap();
    host.ship("echo release four \"$@\"");
    let said = host.pass();
    assert!(said.contains("in made/tool:"), "{said}");
}

#[test]
fn a_store_build_that_reads_the_records_otherwise_never_runs_a_pass() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.pass();
    let first = program(&host);
    ship_self(&host, |p| {
        let real = p.with_file_name("real");
        fs::rename(p, &real).unwrap();
        script(p, "r=\"$(dirname \"$(readlink -f \"$0\")\")/real\"\n[ \"$1\" != records ] || { echo 'made tool: unread'; exit; }\nexec \"$r\" \"$@\"");
    });
    let said = host.pass();
    assert!(
        said.contains("it reads this host's records as: made tool: unread"),
        "{said}"
    );
    assert_eq!(program(&host), first);
}

#[test]
fn a_damaged_program_of_the_store_is_repaired_by_the_unit_behind_the_failed_pass() {
    let host = Host::new();
    ship_self(&host, |p| {
        File::append(p, b"one");
    });
    for _ in 0..3 {
        host.pass();
    }
    ship_self(&host, |p| {
        File::append(p, b"two");
    });
    let run = |name: &str, word: &str| {
        let path = host.dir.join("store").join(name);
        let mut command = host.command().arg0_program(&path);
        command.args([word, &host.path("store")]).output()
    };
    for _ in 0..3 {
        assert!(run("program", "pass").unwrap().status.success());
    }
    let now = program(&host);
    fs::set_permissions(&now, Permissions::from_mode(0o700)).unwrap();
    write_program(&now, ">", b"no program");
    assert!(run("program", "pass").is_err() || !run("program", "pass").unwrap().status.success());
    let back = run("previous", "back").unwrap();
    assert!(text(&back.stdout).contains("bytes had changed"), "{back:?}");
    assert_eq!(program(&host), now);
    assert!(run("program", "pass").unwrap().status.success());
}

/// `exec grep` makes `/proc/self/status` report the ignored-signal mask inherited by `grep`.
const SIGNALS: &str =
    "[ \"$1\" != probe ] || { echo release; exit; }\nexec grep '^SigIgn:' /proc/self/status";

fn ignores_a_closed_pipe(said: &str) -> bool {
    let bits = said.strip_prefix("SigIgn:").unwrap().trim();
    // `0x1000` is the SIGPIPE bit in the `SigIgn:` mask.
    u64::from_str_radix(bits, 16).unwrap() & 0x1000 != 0
}

fn meets_a_closed_pipe_as_its_caller_does(program: &str) {
    for (caller, ignores) in [("\"$0\"", false), ("trap '' PIPE; \"$0\"", true)] {
        let out = Command::new("sh").args(["-c", caller, program]).output();
        let said = text(&out.unwrap().stdout);
        assert_eq!(ignores_a_closed_pipe(&said), ignores, "{caller}: {said}");
    }
}

#[test]
fn a_program_meets_a_closed_pipe_as_its_caller_does() {
    let host = Host::new();
    script(&host.dir.join("work/tool.own"), SIGNALS);
    for _ in 0..2 {
        meets_a_closed_pipe_as_its_caller_does(&host.path("work/tool"));
        host.ship(SIGNALS);
        host.pass();
    }
}

/// An earlier build learns the setting from the launcher alone, and a host can go back to one. Rejects a launcher that never says it.
#[test]
fn the_launcher_tells_an_earlier_build_that_its_caller_ignores_a_closed_pipe() {
    let host = Host::new();
    host.ship(SIGNALS);
    host.pass();
    let program = host.dir.join("store/program");
    fs::remove_file(&program).unwrap();
    script(&program, "[ \"$1\" = version ] || echo \"$2\"");
    let says = |caller: &str| {
        let out = Command::new("sh")
            .args(["-c", caller, &host.path("work/tool")])
            .output();
        text(&out.unwrap().stdout) == "--ignore-pipe"
    };
    // The kernel can rewrite the file between two reads of the shell, so a single start can miss the line.
    assert!((0..10).any(|_| says("trap '' PIPE; \"$0\"")));
    assert!(!(0..10).any(|_| says("\"$0\"")));
}

/// The launcher relies on `run` to preserve the inherited `SIGPIPE` disposition.
#[test]
fn the_store_sees_by_itself_whether_its_caller_ignores_a_closed_pipe() {
    let host = Host::new();
    let (store, own) = (host.path("store"), host.path("work/tool.own"));
    script(Path::new(&own), SIGNALS);
    host.ship(SIGNALS);
    host.pass();
    let launcher = host.dir.join("launcher");
    // The release holds `bin/tool`. The campaign's own program starts in the place of `absent`.
    for program in ["bin/tool", "absent"] {
        let run = format!("exec {PROGRAM} run {store} made tool --else {own} {program}");
        script(&launcher, &run);
        meets_a_closed_pipe_as_its_caller_does(launcher.to_str().unwrap());
    }
}

#[test]
fn the_records_of_attempts_stay_bounded() {
    let host = Host::new();
    for _ in 0..8 {
        host.ship(&format!("exit {}", NEXT.load(Ordering::Relaxed) % 200 + 1));
        host.pass();
    }
    let checks = host
        .dir
        .join("store/store/made.tool/subscriptions/made/tool/checks");
    assert_eq!(fs::read_dir(checks).unwrap().count(), 5);
    assert_eq!(
        fs::read_dir(host.dir.join("store/tmp"))
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with("check-")
            })
            .count(),
        0
    );
}

#[test]
fn a_strange_object_in_the_channel_neither_fills_a_host_nor_writes_to_a_terminal() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.pass();
    let latest = host.dir.join("channel/tool/latest.json");
    fs::File::create(&latest).unwrap().set_len(3 << 30).unwrap();
    let said = host.pass();
    assert!(said.contains("is no signed release"), "{said}");
    let kept = Command::new("du")
        .args(["-sb", &host.path("store/tmp")])
        .output()
        .unwrap();
    let bytes = text(&kept.stdout);
    let bytes: u64 = bytes.split_whitespace().next().unwrap().parse().unwrap();
    assert!(bytes < 200_000, "{bytes}");
    fs::write(host.dir.join("channel/hosts/zz.json"), "{").unwrap();
    let bad = json!({"host": "\u{1b}[2Jaway", "at": "x", "program": "\u{1b}]0;t\u{7}", "lines": ["\u{1b}[31m"]});
    fs::write(host.dir.join("channel/hosts/aa.json"), bad.to_string()).unwrap();
    let said = host.ok(&["fleet", &host.path("channel.json")]);
    assert!(
        said.contains("made-host: last pass") && said.contains("does not read"),
        "{said}"
    );
    assert!(
        !said.contains('\u{1b}') && !said.contains('\u{7}'),
        "{said:?}"
    );
    // A key inside the tree would be shipped with it.
    let tree = host.dir.join("leaky");
    script(&tree.join("bin/tool"), "exit");
    fs::copy(host.dir.join("key"), tree.join("key")).unwrap();
    let key = tree.join("key");
    let words = [
        "ship",
        &host.path("channel.json"),
        key.to_str().unwrap(),
        "tool",
        "v1",
    ];
    let out = host
        .command()
        .args(words)
        .args([tree.to_str().unwrap(), "says", "--urgent", "a rush"])
        .output();
    let said = text(&out.unwrap().stderr);
    assert!(said.contains("the private key lies in the tree"), "{said}");
}

#[test]
fn a_lay_whose_last_step_was_cut_off_is_whole() {
    let whole = Whole::new();
    whole.ship(&[("LEAD.md", "read this\n"), ("ops/tick", TICK)]);
    whole.host.pass();
    whole.ship(&[("LEAD.md", "read two\n"), ("ops/tick", TICK)]);
    whole.host.pass();
    // The journal of that lay as a kill or a loss of power can leave it.
    let lays = whole.host.dir.join("store/lays");
    let record = fs::read(lays.join("whole.camp.json")).unwrap();
    let record: Value = serde_json::from_slice(&record).unwrap();
    let journal = json!({"digest": record["digest"], "steps": []});
    fs::write(lays.join("whole.camp.journal"), journal.to_string()).unwrap();
    whole.ship(&[("LEAD.md", "read three\n"), ("ops/tick", TICK)]);
    let said = whole.host.pass();
    assert!(
        said.contains("holds release 3") && !said.contains("changed by"),
        "{said}"
    );
    assert_eq!(whole.read("LEAD.md"), "read three\n");
}

#[test]
fn a_wrong_key_changes_nothing_and_a_named_revision_ships_the_same_tree_again() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    let latest = host.dir.join("channel/tool/latest.json");
    let before = fs::read(&latest).unwrap();
    host.ok(&["key", &host.path("other")]);
    let tree = host.dir.join("again");
    script(&tree.join("bin/tool"), "echo release two \"$@\"");
    let ship = |key: &str, more: &[&str]| {
        let words = [
            "ship",
            &host.path("channel.json"),
            &host.path(key),
            "tool",
            "v1",
        ];
        let tail = [tree.to_str().unwrap(), "says", "from"];
        host.command()
            .args(words)
            .args(tail)
            .args(more)
            .output()
            .unwrap()
    };
    let out = ship("other", &[]);
    assert!(text(&out.stderr).contains("it is not the key"), "{out:?}");
    assert_eq!(fs::read(&latest).unwrap(), before);
    let digest = "0".repeat(64);
    for (more, said) in [
        (&[][..], "release 2 shipped"),
        (&[], "release 2 already the newest"),
        (&[digest.as_str()], "release 3 shipped"),
        (&[digest.as_str()], "release 3 already the newest"),
    ] {
        let out = ship("key", more);
        assert!(text(&out.stdout).contains(said), "{said}: {out:?}");
    }
}

#[test]
fn a_damaged_tree_stays_while_a_job_reads_it() {
    let host = Host::new();
    host.config(0, 0);
    host.ship("[ \"$1\" != wait ] || exec sleep 600\necho release one \"$@\"");
    host.pass();
    let mut job = Command::new(host.dir.join("work/tool"))
        .arg("wait")
        .spawn()
        .unwrap();
    awaits(|| !host.uses().is_empty(), || is_over(&mut job));
    let tool = host.dir.join("work/kit/bin/tool");
    fs::set_permissions(&tool, Permissions::from_mode(0o700)).unwrap();
    assert_eq!(host.start(), "own x");
    let said = host.pass();
    assert_eq!(host.start(), "release one x", "{said}");
    let trash = host.dir.join("store/store/made.tool/trash");
    assert_eq!(fs::read_dir(&trash).unwrap().count(), 1, "{said}");
    assert!(
        said.contains("a job still reads this replaced tree"),
        "{said}"
    );
    job.kill().unwrap();
    job.wait().unwrap();
    host.pass();
    assert_eq!(fs::read_dir(&trash).unwrap().count(), 0);
}

#[test]
fn changes_at_rest_become_a_revision_with_no_hand() {
    let whole = Whole::new();
    let file = whole.host.dir.join("whole.json");
    let mut join: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    join["revise_after_minutes"] = 30.into();
    fs::write(&file, join.to_string()).unwrap();
    whole.host.top(&["join", &whole.host.path("whole.json")], 0);
    whole.ship(&[("LEAD.md", "read this\n"), ("ops/tick", TICK)]);
    whole.host.pass();
    fs::write(whole.at("LEAD.md"), "poison for now\n").unwrap();
    let read_again = || {
        let state = whole.host.dir.join("store/state.json");
        let mut value: Value = serde_json::from_slice(&fs::read(&state).unwrap()).unwrap();
        value["read_at"] = "".into();
        fs::write(state, value.to_string()).unwrap();
        whole.host.pass()
    };
    let age = |since: &str| {
        let record = whole.host.dir.join("store/lays/whole.camp.json");
        let mut held: Value = serde_json::from_slice(&fs::read(&record).unwrap()).unwrap();
        held["changed_at"] = since.into();
        fs::write(&record, held.to_string()).unwrap();
        // A job that writes the same bytes anew.
        fs::write(whole.at("LEAD.md"), whole.read("LEAD.md")).unwrap();
    };
    let said = read_again();
    assert!(
        said.contains("holds release 1, with 1 changed by the campaign: LEAD.md"),
        "{said}"
    );
    fs::write(whole.at("LEAD.md"), "repaired\n").unwrap();
    let said = read_again();
    assert!(said.contains("1 changed by the campaign"), "{said}");
    // A record of an earlier build holds the change and no time.
    age("");
    read_again();
    let said = whole.host.pass();
    assert!(said.contains("1 changed by the campaign"), "{said}");
    let record = whole.host.dir.join("store/lays/whole.camp.json");
    let held: Value = serde_json::from_slice(&fs::read(record).unwrap()).unwrap();
    assert_ne!(held["changed_at"], "", "its rest never begins");
    age("2026-12-01T00:00:00.000Z");
    read_again();
    let said = whole.host.pass();
    assert!(
        said.contains("holds release 1 in this campaign's own revision 1"),
        "{said}"
    );
    assert!(!said.contains("changed by the campaign"), "{said}");
    assert_eq!(whole.read("LEAD.md"), "repaired\n");
}

#[test]
fn a_release_that_leaves_a_change_as_it_was_takes_no_rest_from_it() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick]);
    whole.host.pass();
    let since = || {
        let record = whole.host.dir.join("store/lays/whole.camp.json");
        let held: Value = serde_json::from_slice(&fs::read(record).unwrap()).unwrap();
        held["changed_at"].as_str().unwrap().to_owned()
    };
    fs::write(whole.at("LEAD.md"), "mine\n").unwrap();
    whole.ship(&[lead, tick, ("b", "1")]);
    let said = whole.host.pass();
    assert!(said.contains("release 2, with 1 changed"), "{said}");
    let first = since();
    whole.ship(&[lead, tick, ("b", "2")]);
    let said = whole.host.pass();
    assert!(said.contains("release 3, with 1 changed"), "{said}");
    assert_eq!(since(), first);
    fs::write(whole.at("LEAD.md"), "mine again\n").unwrap();
    whole.ship(&[lead, tick, ("b", "3")]);
    whole.host.pass();
    assert_ne!(since(), first);
}

#[test]
fn a_first_release_as_it_stands_takes_later_edits_as_the_campaigns_own() {
    let whole = Whole::new();
    // The campaign edits a file and removes one behind the publisher's copy.
    whole.hand("b", "1");
    let files = [
        ("LEAD.md", "read this\n"),
        ("ops/tick", TICK),
        ("a", "1"),
        ("b", "1"),
    ];
    fs::write(whole.at("LEAD.md"), "edited since\n").unwrap();
    whole.ship(&files);
    let before = whole.tree();
    let said = whole.host.pass();
    assert!(said.contains("both changed LEAD.md"), "{said}");
    let marked = [&files[..], &[(".kit/as-stands", "whole\n")]].concat();
    whole.ship(&marked);
    let said = whole.host.pass();
    assert!(
        said.contains("holds release 2, with 2 changed by the campaign: LEAD.md, a"),
        "{said}"
    );
    assert_eq!(whole.tree(), before);
    // A later release that changes neither file is laid beside them.
    whole.ship(&[
        ("LEAD.md", "read this\n"),
        ("ops/tick", "echo two"),
        ("a", "1"),
        ("b", "1"),
    ]);
    let said = whole.host.pass();
    assert!(said.contains("holds release 3, with 2 changed"), "{said}");
    assert_eq!(whole.read("LEAD.md"), "edited since\n");
    assert_eq!(whole.read("a"), "absent");
}

#[test]
fn a_lay_waits_for_a_moment_that_cuts_nothing_and_then_goes_by_itself() {
    let whole = Whole::new();
    let file = whole.host.dir.join("whole.json");
    let mut join: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    join["ready"] = "ready".into();
    script(
        &whole.host.dir.join("ready"),
        "[ ! -e ops/state/gate ] || { echo a gate run is at work; exit 1; }",
    );
    fs::write(&file, join.to_string()).unwrap();
    whole.host.top(&["join", &whole.host.path("whole.json")], 0);
    fs::write(whole.at("ops/state/gate"), "").unwrap();
    // A release that moves no file has nothing to wait for.
    whole.ship(&[("LEAD.md", "read this\n"), ("ops/tick", TICK)]);
    assert!(whole.host.pass().contains("camp holds release 1"));
    whole.ship(&[("LEAD.md", "read two\n"), ("ops/tick", TICK)]);
    for _ in 0..3 {
        let said = whole.host.pass();
        assert!(
            said.contains(
                "holds release 1. The files of release 2 wait for a moment that cuts nothing"
            ),
            "{said}"
        );
        assert!(said.contains("a gate run is at work"), "{said}");
        assert_eq!(whole.read("LEAD.md"), "read this\n");
    }
    let data = whole
        .host
        .ok(&["status", "--json", &whole.host.path("store")]);
    let data: Value = serde_json::from_str(&data).unwrap();
    let refusal = &data["directories"][0]["refusal"];
    assert_eq!(
        (&refusal["generation"], &refusal["waits"]),
        (&json!(2000), &json!(true))
    );
    fs::remove_file(whole.at("ops/state/gate")).unwrap();
    let said = whole.host.pass();
    assert!(
        said.contains("camp holds release 2") && !said.contains("wait"),
        "{said}"
    );
    assert_eq!(whole.read("LEAD.md"), "read two\n");
}

#[test]
fn a_change_between_text_and_program_widens_no_right_to_read() {
    let whole = Whole::new();
    whole.ship(&[
        ("LEAD.md", "read this\n"),
        ("ops/tick", TICK),
        ("x/tick", TICK),
        ("y", TICK),
    ]);
    directory(whole.at("x")).unwrap();
    script(&whole.at("x/tick"), TICK);
    fs::write(whole.at("y"), TICK).unwrap();
    whole.close("y", 0o644);
    whole.host.pass();
    whole.closed_ahead(&[("x/tick", 0o700), ("y", 0o600)]);
    let tree = whole.host.dir.join("turned");
    script(&tree.join(".kit/checks/reads"), "exit 0");
    fs::write(tree.join("LEAD.md"), "read this\n").unwrap();
    script(&tree.join("ops/tick"), TICK);
    directory(tree.join("x")).unwrap();
    fs::write(tree.join("x/tick"), "text\n").unwrap();
    script(&tree.join("y"), TICK);
    let words = [
        "ship",
        &whole.host.path("channel.json"),
        &whole.host.path("key"),
        "camp",
        "v1",
    ];
    whole
        .host
        .ok(&[&words[..], &[tree.to_str().unwrap(), "reads"][..]].concat());
    let said = whole.host.pass();
    assert!(
        said.contains("release 2 has passed its checks, the newest"),
        "{said}"
    );
    let mode = |path: &str| whole.at(path).metadata().unwrap().permissions().mode() & 0o777;
    assert_eq!((mode("x/tick"), mode("y")), (0o600, 0o700), "{said}");
}

#[test]
fn a_launcher_whose_store_and_whose_program_are_lost_ends() {
    let host = Host::new();
    fs::remove_file(host.dir.join("work/tool.own")).unwrap();
    fs::remove_file(host.dir.join("store/program")).unwrap();
    let mut job = Command::new(host.dir.join("work/tool"))
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    for _ in 0..500 {
        if job.try_wait().unwrap().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = job.kill();
    let out = job.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(127), "{out:?}");
    assert!(text(&out.stderr).contains("tool.own is lost"), "{out:?}");
}

#[test]
fn a_release_that_takes_a_named_revision_back_waits_and_says_which_file() {
    let whole = Whole::new();
    let tick = ("ops/tick", TICK);
    whole.ship(&[("LEAD.md", "read this\n"), tick, ("a", "1"), ("b", "1")]);
    whole.host.pass();
    fs::write(whole.at("LEAD.md"), "repaired here\n").unwrap();
    whole.host.top(&["revise", "whole", "camp"], 0);
    fs::write(whole.at("a"), "2").unwrap();
    whole.host.top(&["revise", "whole", "camp"], 0);
    let sent = whole
        .host
        .dir
        .join("channel/revisions/made-host.whole.camp");
    let digests: Vec<_> = fs::read_dir(sent)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .map(|name| name.split('.').next().unwrap().to_owned())
        .collect();
    assert_eq!(digests.len(), 2);
    let ship = |lead: &str, a: &str| {
        let tree = whole
            .host
            .dir
            .join(format!("tree-{}", NEXT.fetch_add(1, Ordering::Relaxed)));
        script(&tree.join(".kit/checks/reads"), "test -s \"$TREE/LEAD.md\"");
        script(&tree.join("ops/tick"), TICK);
        for (path, body) in [("LEAD.md", lead), ("a", a), ("b", "2")] {
            fs::write(tree.join(path), body).unwrap();
        }
        if whole.host.dir.join("turned").exists() {
            fs::set_permissions(tree.join("LEAD.md"), Permissions::from_mode(0o755)).unwrap();
        }
        let tree = tree.to_str().unwrap().to_owned();
        let (channel, key) = (whole.host.path("channel.json"), whole.host.path("key"));
        let mut words = vec![
            "ship", &channel, &key, "camp", "v1", &tree, "reads", "joined",
        ];
        words.extend(digests.iter().map(String::as_str));
        whole.host.ok(&words);
        whole.host.pass()
    };
    // The change of the first revision counts through the second one, and so do its bytes as a program.
    let turned = whole.host.dir.join("turned");
    fs::write(&turned, "").unwrap();
    let said = ship("read this\n", "2");
    assert!(
        said.contains("The files of release 2 were not laid")
            && said.contains("change away from LEAD.md."),
        "{said}"
    );
    assert_eq!(
        (whole.read("LEAD.md"), whole.read("b")),
        ("repaired here\n".into(), "1".into())
    );
    fs::remove_file(&turned).unwrap();
    let said = ship("read this\n", "2");
    assert!(said.contains("change away from LEAD.md."), "{said}");
    // A joined text is the publisher's word.
    let said = ship("read this, repaired\n", "2");
    assert!(
        said.contains("camp holds release 4") && !said.contains("not laid"),
        "{said}"
    );
    assert_eq!(whole.read("LEAD.md"), "read this, repaired\n");
}

#[test]
fn the_trees_of_a_join_with_links_outlive_a_leave_and_go_with_the_store() {
    let host = Host::new();
    // The bound on unneeded trees is for a join without links.
    host.most(0);
    host.ship("echo release one \"$@\"");
    host.pass();
    host.top(&["leave", "made", "tool"], 0);
    let said = host.pass();
    assert!(said.contains("unneeded for less than its time"), "{said}");
    assert_eq!(host.releases(), 1);
    host.top(&["remove"], 0);
    assert!(!host.dir.join("store").exists());
}

#[test]
fn a_place_of_another_join_and_a_name_that_no_record_takes_are_refused() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.pass();
    let join = json!({"campaign": "second", "kit": "tool", "contract": "v1", "checks": {"says": "says"},
        "links": [host.path("work/kit")]});
    let file = host.dir.join("second.json");
    fs::write(&file, join.to_string()).unwrap();
    let said = host.top(&["join", &host.path("second.json")], 1);
    assert!(
        said.contains("work/kit belongs to the join of made/tool"),
        "{said}"
    );
    let mut join = join;
    join["links"] = json!([]);
    join["campaign"] = "x".repeat(97).into();
    fs::write(&file, join.to_string()).unwrap();
    let said = host.top(&["join", &host.path("second.json")], 1);
    assert!(said.contains("at most 96 characters"), "{said}");
    let said = host.pass();
    assert!(
        !said.contains("second") && !said.contains("fault"),
        "{said}"
    );
    assert_eq!(host.start(), "release one x");
}

#[test]
fn a_release_whose_program_cannot_start_falls_back_behind_a_closed_standard_error() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.pass();
    // The program passed its check, and its interpreter is gone since.
    let tree = fs::read_dir(host.dir.join("store/store/made.tool/releases"));
    let digest = tree.unwrap().next().unwrap().unwrap().file_name();
    let words = "\"$0\" x 2>&1 >&3 | :";
    let start = |program: &str| {
        let out = Command::new("sh")
            .args(["-c", &format!("exec 3>&1; {words}"), program])
            .output();
        text(&out.unwrap().stdout)
    };
    assert_eq!(start(&host.path("work/tool")), "release one x");
    let store = host.dir.join("store/store/made.tool");
    let wrapper = host.dir.join("wrapper");
    let run = format!(
        "exec {} run {} made tool --else {} absent \"$@\"",
        PROGRAM,
        host.path("store"),
        host.path("work/tool.own")
    );
    script(&wrapper, &run);
    for _ in 0..20 {
        assert_eq!(start(wrapper.to_str().unwrap()), "own x");
    }
    // The program that starts instead meets a closed pipe as its caller does.
    script(&host.dir.join("work/tool.own"), SIGNALS);
    assert!(!ignores_a_closed_pipe(&start(wrapper.to_str().unwrap())));
    assert!(store.join("releases").join(digest).exists());
}

#[test]
fn a_store_below_a_link_is_laid_at_its_real_place() {
    let host = Host::new();
    host.top(&["remove"], 0);
    directory(host.dir.join("disk")).unwrap();
    std::os::unix::fs::symlink(host.dir.join("disk"), host.dir.join("share")).unwrap();
    let (at, channel, made) = (
        host.path("share/store"),
        host.path("channel.json"),
        host.path("made.json"),
    );
    let run = |words: &[&str]| {
        let mut all = vec!["--no-units", "--top", &at];
        all.extend(words);
        host.ok(&all)
    };
    host.ship("echo release one \"$@\"");
    let said = run(&["setup", &channel, &made]);
    assert!(said.contains(&host.path("disk/store")), "{said}");
    assert_eq!(host.start(), "release one x");
    run(&["remove"]);
    assert!(!host.dir.join("disk/store").exists());
    assert_eq!(host.start(), "own x");
}

#[test]
fn a_call_that_waited_through_a_removal_takes_the_lock_that_stands_now() {
    let host = Host::new();
    // A removal takes the lock's file along at its end, and another call holds the next one.
    let turns = "exec 8>>\"$0/pass.lock\"; flock 8; echo; sleep 0.5; rm \"$0/pass.lock\"\n\
                 exec 9>>\"$0/pass.lock\"; flock 9; exec 8>&-; sleep 1; touch \"$0/../ended\"";
    let mut others = Command::new("sh")
        .args(["-c", turns, &host.path("store")])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    std::io::Read::read_exact(others.stdout.as_mut().unwrap(), &mut [0]).unwrap();
    host.top(&["leave", "made", "tool"], 0);
    assert!(host.dir.join("ended").exists());
    others.wait().unwrap();
}

#[test]
fn a_file_of_the_campaign_with_the_name_of_a_staged_copy_stays() {
    let whole = Whole::new();
    let tick = ("ops/tick", TICK);
    whole.ship(&[("LEAD.md", "read this\n"), tick]);
    whole.host.pass();
    whole.ship(&[("LEAD.md", "read two\n"), tick]);
    // The name of a copy holds the first letters of the release's digest.
    let latest = fs::read_to_string(whole.host.dir.join("channel/camp/latest.json")).unwrap();
    let body: Value = serde_json::from_str(&latest).unwrap();
    let body: Value = serde_json::from_str(body["body"].as_str().unwrap()).unwrap();
    let digest = body["release"]["digest"].as_str().unwrap();
    let mine = whole.at(&format!(".LEAD.md.kit-store-{}", &digest[..12]));
    fs::write(&mine, "mine").unwrap();
    let said = whole.host.pass();
    assert!(said.contains("has the name that the lay needs"), "{said}");
    assert_eq!(fs::read_to_string(&mine).unwrap(), "mine");
    assert_eq!(whole.read("LEAD.md"), "read this\n");
}

#[test]
fn a_store_build_that_starts_no_job_is_refused_by_the_program_in_use() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    host.pass();
    let first = program(&host);
    ship_self(&host, |p| {
        let real = p.with_file_name("real");
        fs::rename(p, &real).unwrap();
        // Its own test passes, since a program that judges itself can be blind to its fault.
        script(p, "r=\"$(dirname \"$(readlink -f \"$0\")\")/real\"\ncase $1 in run) exit 5 ;; self-test) exit 0 ;; esac\nexec \"$r\" \"$@\"");
    });
    let said = host.pass();
    assert!(said.contains("self-test: "), "{said}");
    assert_eq!(program(&host), first);
    assert_eq!(host.start(), "release one x");
}

#[test]
fn a_test_that_cannot_start_refuses_a_lay_and_a_long_wait_is_a_fault() {
    let whole = Whole::new();
    let tick = ("ops/tick", TICK);
    let file = whole.host.dir.join("whole.json");
    let mut join: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    join["ready"] = "ready".into();
    fs::write(&file, join.to_string()).unwrap();
    fs::write(whole.host.dir.join("ready"), "#!/absent/sh\n").unwrap();
    whole.host.top(&["join", &whole.host.path("whole.json")], 0);
    whole.ship(&[("LEAD.md", "read this\n"), tick]);
    whole.host.pass();
    whole.ship(&[("LEAD.md", "read two\n"), tick]);
    let said = whole.host.pass();
    assert!(
        said.contains("were not laid") && said.contains("No such file"),
        "{said}"
    );
    script(&whole.host.dir.join("ready"), "echo busy; exit 1");
    whole.host.top(&["join", &whole.host.path("whole.json")], 0);
    whole.ship(&[("LEAD.md", "read three\n"), tick]);
    let said = whole.host.pass();
    assert!(
        said.contains("wait for a moment") && !said.contains("fault"),
        "{said}"
    );
    let record = whole.host.dir.join("store/lays/whole.camp.json");
    let mut held: Value = serde_json::from_slice(&fs::read(&record).unwrap()).unwrap();
    held["refusal"]["since"] = "2026-12-01T00:00:00Z".into();
    fs::write(&record, held.to_string()).unwrap();
    let said = whole.host.pass();
    assert!(
        said.contains("in whole/camp: release 3 has waited"),
        "{said}"
    );
}

/// What a release needs of its host can come later than the release. Rejects a lay ahead of it, in a join that knows no such test too, a release
/// that stays out behind it, and a test of the campaign that is passed over.
#[test]
fn a_release_waits_for_its_own_test_of_the_moment_in_every_join() {
    let whole = Whole::new();
    let tick = ("ops/tick", TICK);
    whole.ship(&[("LEAD.md", "read this\n"), tick]);
    whole.host.pass();
    let has = whole.host.dir.join("has");
    let needs = |body: &str, text: &str| {
        let tree = whole.made(&[("LEAD.md", text), tick]);
        script(&tree.join(".kit/ready"), body);
        whole.ship_tree(&tree, &[]);
    };
    let asks = format!(
        "[ -e {} ] && exit; echo keeps $CAMPAIGN/$KIT_STORE_KIT $(cat LEAD.md) by $(cat $TREE/LEAD.md); exit 1",
        has.display()
    );
    needs(&asks, "read two\n");
    whole.host.pass();
    let record = whole.host.dir.join("store/lays/whole.camp.json");
    change(&record, |held| {
        held["refusal"]["since"] = ago(48 * 60).into()
    });
    let said = whole.host.pass();
    assert!(
        said.contains("keeps whole/camp read this by read two") && !said.contains("fault"),
        "{said}"
    );
    assert_eq!(whole.read("LEAD.md"), "read this\n");
    fs::write(&has, "").unwrap();
    let said = whole.host.pass();
    assert!(
        said.contains("camp holds release 2") && !said.contains(".kit/ready"),
        "{said}"
    );
    assert_eq!(whole.read("LEAD.md"), "read two\n");
    // The campaign's own test is asked as well, and the release's one goes first.
    whole.test("ready", "echo the campaign is at work; exit 1");
    needs(&asks, "read three\n");
    let said = whole.host.pass();
    assert!(said.contains("the campaign is at work"), "{said}");
    fs::remove_file(&has).unwrap();
    let said = whole.host.pass();
    assert!(
        said.contains("keeps whole/camp read two by read three"),
        "{said}"
    );
    assert_eq!(whole.read("LEAD.md"), "read two\n");
}

/// What a release needs can go again between its test and the lay. Rejects a lay beside another holder of the lock that the test names, one by an
/// answer from ahead of the lock, and one that lets the lock go before the campaign's own test behind it.
#[test]
fn a_release_is_laid_under_the_lock_that_its_own_test_names() {
    let whole = Whole::new();
    let tick = ("ops/tick", TICK);
    let lock = whole.host.dir.join("lock");
    let free = format!("flock -n {} true", lock.display());
    whole.test(
        "after",
        &format!("! {free} || {{ echo the lock is free; exit 1; }}"),
    );
    fs::write(&lock, "").unwrap();
    let held = fs::File::open(&lock).unwrap();
    held.lock().unwrap();
    whole.ship(&[("LEAD.md", "read this\n"), tick]);
    let needs = |body: &str, text: &str| {
        let tree = whole.made(&[("LEAD.md", text), tick]);
        script(&tree.join(".kit/ready"), body);
        whole.ship_tree(&tree, &[]);
    };
    // The first release names no lock, and the campaign's test behind it finds this one held.
    whole.host.pass();
    assert_eq!(whole.read("LEAD.md"), "read this\n");
    let hold = format!("echo hold: {}", lock.display());
    needs(&hold, "read two\n");
    let said = whole.host.pass();
    let why = format!("another program holds {}", lock.display());
    assert!(said.contains(&why) && !said.contains("fault"), "{said}");
    assert_eq!(whole.read("LEAD.md"), "read this\n");
    drop(held);
    let said = whole.host.pass();
    assert!(said.contains("camp holds release 2"), "{said}");
    assert_eq!(whole.read("LEAD.md"), "read two\n");
    assert!(fs::File::open(&lock).unwrap().try_lock().is_ok());
    // Under its lock the test is asked once more, and that answer counts.
    let asks = format!("{free} || {{ echo it went again; exit 1; }}; {hold}");
    needs(&asks, "read three\n");
    let said = whole.host.pass();
    assert!(said.contains("it went again"), "{said}");
    assert_eq!(whole.read("LEAD.md"), "read two\n");
    // The test names its lock from the campaign's directory, and the same one in both answers.
    whole.test("after", "true");
    let turns = "if [ -e turned ]; then echo hold: ops/b; else : > turned; echo hold: ops/a; fi";
    fs::write(whole.at("ops/a"), "").unwrap();
    fs::write(whole.at("ops/b"), "").unwrap();
    needs(turns, "read three\n");
    let said = whole.host.pass();
    assert!(
        said.contains("names the lock") && said.contains("ops/b now"),
        "{said}"
    );
    assert_eq!(whole.read("LEAD.md"), "read two\n");
    let said = whole.host.pass();
    assert_eq!(whole.read("LEAD.md"), "read three\n", "{said}");
    // A file of the release itself is no lock, since the lay puts another one in its place.
    std::os::unix::fs::symlink("LEAD.md", whole.at("alias")).unwrap();
    for name in ["LEAD.md", "alias", "ops/../LEAD.md"] {
        needs(&format!("echo hold: {name}"), "read four\n");
        let said = whole.host.pass();
        assert!(said.contains("this release changes that file"), "{said}");
        assert_eq!(whole.read("LEAD.md"), "read three\n");
    }
    // The open of a pipe ends at once.
    let pipe = whole.at("ops/pipe");
    assert!(Command::new("mkfifo")
        .arg(&pipe)
        .status()
        .unwrap()
        .success());
    needs("echo hold: ops/pipe", "read four\n");
    let said = whole.host.pass();
    assert!(said.contains("so no lock"), "{said}");
    assert_eq!(whole.read("LEAD.md"), "read three\n");
    // A lock that is not there holds nothing, so nothing is laid.
    needs("echo hold: gone/lock", "read four\n");
    let said = whole.host.pass();
    assert!(said.contains("gone/lock"), "{said}");
    assert_eq!(whole.read("LEAD.md"), "read three\n");
}

/// Rejects a kit that names its oldest plugins and brings no test that asks for them.
#[test]
fn a_kit_that_names_its_oldest_plugins_ships_with_the_test_that_asks_for_them() {
    let whole = Whole::new();
    let tree = whole.made(&[
        ("LEAD.md", "read this\n"),
        ("oldest-plugins.tsv", "a\t1.0.0\n"),
    ]);
    let channel = whole.host.path("channel.json");
    let key = whole.host.path("key");
    let words = ["ship", &channel, &key, "camp", "v1"];
    let words = [&words[..], &[tree.to_str().unwrap(), "reads", "made"]].concat();
    let refused = |words: &[&str]| {
        let out = whole.host.command().args(words).output().unwrap();
        let said = text(&out.stderr);
        let why = "no program .kit/ready asks for them";
        assert!(!out.status.success() && said.contains(why), "{said}");
    };
    refused(&words);
    let ready = tree.join(".kit/ready");
    fs::write(&ready, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&ready, Permissions::from_mode(0o644)).unwrap();
    refused(&words);
    script(&ready, "");
    whole.host.ok(&words);
}

/// The lay has waited for two days. Rejects a fault for a wait that the driver chose, and silence on every other one.
#[test]
fn ready_says_in_its_last_line_how_long_a_wait_is_no_fault() {
    let whole = Whole::new();
    let tick = ("ops/tick", TICK);
    whole.ship(&[("LEAD.md", "read this\n"), tick]);
    whole.host.pass();
    whole.test("ready", "echo busy; exit 1");
    whole.ship(&[("LEAD.md", "read two\n"), tick]);
    whole.host.pass();
    let ready = whole.host.dir.join("store/checks/whole/camp/ready");
    let record = whole.host.dir.join("store/lays/whole.camp.json");
    let minute = |minutes: i64| ago(minutes)[..16].to_owned() + "Z";
    let second = |minutes: i64| ago(minutes)[..19].to_owned() + "Z";
    let says = |waited: i64, said: &str, fault: bool| {
        script(
            &ready,
            &format!("printf 'busy\\n%s\\n\\n \\n' '{said}'; exit 1"),
        );
        change(&record, |held| {
            held["refusal"]["since"] = ago(waited).into()
        });
        let status = whole.host.pass();
        assert_eq!(
            status.contains("in whole/camp: release 2 has waited"),
            fault,
            "{said}: {status}"
        );
        let lay = match said.starts_with("never ") {
            true => "are refused by the campaign for good",
            false => "wait for a moment that cuts nothing",
        };
        assert!(
            status.contains(lay) && status.contains(said) && !status.contains("This way back"),
            "{said}: {status}"
        );
        let why = json_at(&record)["refusal"]["why"].clone();
        assert!(why.as_str().unwrap().contains(said), "{said}: {why}");
        assert_eq!(whole.read("LEAD.md"), "read this\n");
    };
    let days = 48 * 60;
    says(days, "keeps its tools until the run ends", false);
    says(days, "never with this program", false);
    for at in [minute(-60), minute(23 * 60), second(23 * 60), ago(23 * 60)] {
        says(days, &format!("later {at} the gate run ends"), false);
    }
    says(
        days,
        &format!("later {} the gate run ends", minute(25 * 60)),
        true,
    );
    // The lay has not waited for a day.
    says(
        60,
        &format!("later {} an earlier wait", minute(days)),
        false,
    );
    for other in [
        "later 2026-13-26T08:00Z no such month",
        "later tomorrow the gate run ends",
        "later",
        &format!("later {}", minute(23 * 60)),
        "keeps",
        "never",
        "it keeps its tools",
    ] {
        says(days, other, true);
    }
    // The store keeps the end of a long output. Empty lines take no word away, and the cut end of a line gives none.
    let blank = "echo keeps its tools; yes '' | head -n 40; exit 1";
    let cut = "printf 'it keeps '; head -c 16378 /dev/zero | tr '\\0' y; exit 1";
    for (body, fault) in [(blank, false), (cut, true)] {
        script(&ready, body);
        let said = whole.host.pass();
        let waited = said.contains("release 2 has waited");
        assert_eq!(waited, fault, "{body}: {said}");
    }
    // The word has to be the last one that is said.
    script(&ready, "echo keeps its tools; echo busy; exit 1");
    let said = whole.host.pass();
    assert!(said.contains("release 2 has waited"), "{said}");
    script(&ready, "exit 0");
    let said = whole.host.pass();
    assert!(
        said.contains("camp holds release 2") && !said.contains("fault"),
        "{said}"
    );
}

#[test]
fn a_copy_of_one_campaign_is_an_ordinary_release_for_another() {
    let whole = Whole::new();
    let files = [
        ("LEAD.md", "of another\n"),
        ("ops/tick", TICK),
        (".kit/as-stands", "another"),
    ];
    whole.ship(&files);
    let said = whole.host.pass();
    assert!(said.contains("both changed LEAD.md"), "{said}");
    // A join that lays files starts no program of the release as well.
    let mut join: Value =
        serde_json::from_slice(&fs::read(whole.host.dir.join("whole.json")).unwrap()).unwrap();
    join["kit"] = "both".into();
    join["programs"] = json!({whole.host.path("work/tool"): "ops/tick"});
    fs::write(whole.host.dir.join("both.json"), join.to_string()).unwrap();
    let said = whole.host.top(&["join", &whole.host.path("both.json")], 1);
    assert!(said.contains("name two kits"), "{said}");
}

#[test]
fn a_join_whose_programs_could_not_start_or_come_back_changes_nothing() {
    let host = Host::new();
    host.top(&["leave", "made", "tool"], 0);
    let own = fs::read(host.dir.join("work/tool")).unwrap();
    let refused = |programs: Value, why: &str| {
        let join = json!({"campaign": "made", "kit": "tool", "contract": "v1", "checks": {"says": "says"},
            "programs": programs});
        fs::write(host.dir.join("odd.json"), join.to_string()).unwrap();
        let said = host.top(&["join", &host.path("odd.json")], 1);
        assert!(said.contains(why), "{said}");
        assert_eq!(fs::read(host.dir.join("work/tool")).unwrap(), own);
        assert!(!host.dir.join("work/tool.own").exists());
    };
    refused(
        json!({host.path("work/tool"): "/bin/echo"}),
        "expected a path inside the release",
    );
    refused(
        json!({host.path("work/tool"): "../echo"}),
        "expected a path inside the release",
    );
    let both = json!({host.path("work/tool"): "bin/tool", host.path("work/tool.own"): "bin/tool"});
    refused(both, "the join names this path too");
    // The same across two joins.
    host.top(&["join", &host.path("made.json")], 0);
    let join = json!({"campaign": "second", "kit": "tool", "contract": "v1", "checks": {"says": "says"},
        "programs": {host.path("work/tool.own"): "bin/tool"}});
    fs::write(host.dir.join("odd.json"), join.to_string()).unwrap();
    let said = host.top(&["join", &host.path("odd.json")], 1);
    assert!(said.contains("belongs to the join of made/tool"), "{said}");
    host.top(&["leave", "made", "tool"], 0);
    assert_eq!(fs::read(host.dir.join("work/tool")).unwrap(), own);
}

#[test]
fn a_campaigns_test_with_endless_output_ends_and_the_lay_goes_back() {
    let whole = Whole::new();
    let tick = ("ops/tick", TICK);
    whole.ship(&[("LEAD.md", "read this\n"), tick]);
    whole.host.pass();
    script(&whole.host.dir.join("after"), "yes the last words");
    whole.host.top(&["join", &whole.host.path("whole.json")], 0);
    whole.ship(&[("LEAD.md", "read two\n"), tick]);
    let said = whole.host.pass();
    assert!(said.contains("more than 16 MiB of output: "), "{said}");
    assert!(
        said.contains("the last words") && said.len() < 8000,
        "{said}"
    );
    assert_eq!(whole.read("LEAD.md"), "read this\n");
}

#[test]
fn a_store_whose_program_is_older_than_its_setup_takes_the_next_build() {
    let host = Host::new();
    let link = host.dir.join("store/program");
    let old = host.dir.join("store/bin/old");
    let body = format!(
        "[ \"$1 $#\" != 'self-test 3' ] || {{ echo usage >&2; exit 2; }}\nexec {PROGRAM} \"$@\""
    );
    script(&old, &body);
    fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink(&old, &link).unwrap();
    host.top(&["setup", &host.path("channel.json")], 0);
    assert_eq!(program(&host), old);
    ship_self(&host, |p| {
        File::append(p, b"next");
    });
    let said = host.pass();
    assert!(
        said.contains("this-host kit-store: runs release 1, the newest"),
        "{said}"
    );
    assert_ne!(program(&host), old);
}

#[test]
fn nothing_that_a_campaigns_test_started_writes_over_the_way_back() {
    let whole = Whole::new();
    let tick = ("ops/tick", TICK);
    whole.ship(&[("LEAD.md", "read this\n"), tick]);
    whole.host.pass();
    script(
        &whole.host.dir.join("after"),
        "(sleep 1; echo late > LEAD.md; echo late > late) &\nexit 3",
    );
    whole.host.top(&["join", &whole.host.path("whole.json")], 0);
    whole.ship(&[("LEAD.md", "read two\n"), tick]);
    let said = whole.host.pass();
    assert!(said.contains("were not laid"), "{said}");
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(whole.read("LEAD.md"), "read this\n");
    assert_eq!(whole.read("late"), "absent");
}

#[test]
fn more_unneeded_releases_than_the_bound_go_ahead_of_their_time_the_oldest_first() {
    let host = Host::new();
    let config = fs::read_to_string(host.dir.join("store/config.json")).unwrap();
    let config: Value = serde_json::from_str(&config).unwrap();
    assert_eq!(config["most"], 8);
    host.most(3);
    // The bound is for a join without links.
    without_links(&host);
    host.ship("[ \"$1\" != wait ] || exec sleep 600\necho release 1 \"$@\"");
    host.pass();
    let mut job = Command::new(host.dir.join("work/tool"))
        .arg("wait")
        .spawn()
        .unwrap();
    awaits(|| !host.uses().is_empty(), || is_over(&mut job));
    for n in 2..9 {
        host.ship(&format!("echo release {n} \"$@\""));
        host.pass();
    }
    // The one in use, the one before it, three more, and the first, from which a job runs.
    assert_eq!(host.releases(), 6);
    let trees = fs::read_dir(host.dir.join("store/store/made.tool/releases")).unwrap();
    let held: Vec<_> = trees
        .map(|tree| fs::read_to_string(tree.unwrap().path().join("bin/tool")).unwrap())
        .collect();
    for n in [1, 4, 5, 6, 7, 8] {
        let word = format!("echo release {n} ");
        assert!(held.iter().any(|text| text.contains(&word)), "release {n}");
    }
    assert!(job.try_wait().unwrap().is_none());
    job.kill().unwrap();
    job.wait().unwrap();
}

#[test]
fn a_description_that_no_store_takes_is_refused_ahead_of_its_publication() {
    let host = Host::new();
    host.ship("echo release one \"$@\"");
    let latest = fs::read(host.dir.join("channel/tool/latest.json")).unwrap();
    let mut checks: Vec<_> = (0..150).map(|n| format!("{n:0>96}")).collect();
    checks.push("says".into());
    let out = host.ship_as("echo release two \"$@\"", "v1", &checks.join(","));
    assert!(!out.status.success(), "{out:?}");
    assert!(
        text(&out.stderr).contains("name fewer or shorter checks"),
        "{out:?}"
    );
    assert_eq!(
        fs::read(host.dir.join("channel/tool/latest.json")).unwrap(),
        latest
    );
    host.ship("echo release two \"$@\"");
    assert!(host.pass().contains("runs release 2, the newest"));
}

#[test]
fn the_self_test_ends_well_beside_a_job_of_another_stores_self_test() {
    let host = Host::bare();
    let tree = host.dir.join("tree");
    script(&tree.join("bin/tool"), "echo release 4 $1");
    let (channel, key) = (host.path("channel.json"), host.path("key"));
    let said = host.ok(&[
        "ship",
        &channel,
        &key,
        "tool",
        "v1",
        tree.to_str().unwrap(),
        "says",
    ]);
    let digest = said.rsplit(' ').next().unwrap();
    let mut job = Command::new("sleep")
        .arg("600")
        .env("TREE", format!("/elsewhere/releases/{digest}"))
        .spawn()
        .unwrap();
    let out = host
        .command()
        .args(["self-test", &host.path("made")])
        .output();
    job.kill().unwrap();
    job.wait().unwrap();
    let out = out.unwrap();
    assert!(out.status.success(), "{out:?}");
}

#[test]
fn the_self_test_takes_no_directory_that_stands() {
    let host = Host::new();
    let kept = host.dir.join("ledger/rows");
    directory(host.dir.join("ledger")).unwrap();
    fs::write(&kept, "1").unwrap();
    let test = |place: &str| {
        let words = ["self-test", &host.path(place)];
        host.command().args(words).output().unwrap()
    };
    assert!(!test("ledger").status.success());
    assert_eq!(fs::read_to_string(&kept).unwrap(), "1");
    assert!(test("fresh").status.success());
    assert!(!host.dir.join("fresh").exists());
}

#[test]
fn a_file_takes_the_place_of_a_directory_that_an_earlier_release_left_empty() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[
        lead,
        tick,
        ("config/deep/default", "1"),
        ("mine/default", "1"),
    ]);
    whole.host.pass();
    whole.ship(&[lead, tick]);
    whole.host.pass();
    fs::write(whole.at("mine/notes"), "the campaign's").unwrap();
    whole.ship(&[lead, tick, ("mine", "2")]);
    let said = whole.host.pass();
    assert!(said.contains("both changed mine"), "{said}");
    assert_eq!(whole.read("mine/notes"), "the campaign's");
    // A lay that goes back leaves the directories as they were.
    let modes = || {
        ["config", "config/deep"].map(|path| {
            let kind = whole.at(path).symlink_metadata().unwrap();
            (kind.is_dir(), kind.permissions().mode() & 0o777)
        })
    };
    for (path, mode) in [("config/deep", 0o705), ("config", 0o755)] {
        fs::set_permissions(whole.at(path), Permissions::from_mode(mode)).unwrap();
    }
    whole.ship(&[("LEAD.md", "poison\n"), tick, ("config", "2")]);
    let said = whole.host.pass();
    assert!(said.contains("the lead text is poisoned"), "{said}");
    assert_eq!(modes(), [(true, 0o755), (true, 0o705)]);
    whole.ship(&[lead, tick, ("config", "2")]);
    let said = whole.host.pass();
    assert!(said.contains("camp holds release 5"), "{said}");
    assert_eq!(whole.read("config"), "2");
}

/// A made `aws` over a directory. The version that it gives and takes is an ETag of S3, whose quotes are part
/// of it. The write of an object whose name ends with MADE_HOLD waits for the gate, and one that ends with MADE_RACE
/// changes behind each read.
const AWS: &str = r#"root=$MADE_S3; if_match=; none=; at=; form=text
while case $1 in --cli-*) true ;; *) false ;; esac; do shift 2; done
if [ "$2" = list-object-versions ]; then
  cd "$root/versions/$4" 2>/dev/null || exit 0
  list() { find . -type f -path "./$1*/$2*" | sed 's|^\./\(.*\)/\(.*\)$|{"Key": "\1", "VersionId": "\2"}|' | paste -sd, | sed 's/.*/[&]/'; }
  printf '{"Versions": %s, "DeleteMarkers": %s}' "$(list "$6" v)" "$(list "$6" marker)" | sed 's/: ,/: [],/; s/: }/: []}/'; exit
fi
if [ "$2" = list-objects-v2 ]; then
  b=$4; p=$6; shift 6; after=; by=
  while [ $# -gt 0 ]; do case $1 in --delimiter) by=/; shift 2 ;; --start-after|--continuation-token) after=$2; shift 2 ;; --output) shift 2 ;; *) shift ;; esac; done
  if [ -n "$by" ]; then
    cd "$root/$b/$p"; ls -d */ | sed "s|.*|{\"Prefix\": \"$p&\"}|" > "$root/rows"; kind=CommonPrefixes
  else
    [ ! -d "$root/$b/$p" ] || (cd "$root/$b"; echo "0 0 $p"; LC_ALL=C ls -d "$p"* | xargs -d '\n' cksum 2>/dev/null) | LC_ALL=C awk -v after="$after" '{ v = $1 $2; sub(/^[0-9]+ [0-9]+ /, "") } $0 > after { printf "{\"ETag\": \"\\\"%s\\\"\", \"Key\": \"%s\"}\n", v, $0 }' > "$root/rows"; kind=Contents
  fi
  size=$(cat "$root/page" 2>/dev/null || echo 1000); all=$(wc -l < "$root/rows"); n=$((all < size ? all : size)); more=false next=
  if [ "$all" -gt "$size" ]; then more=true; next=$(sed -n "${size}s/.*: \"\(.*\)\"}/\1/p" "$root/rows"); fi
  case $(cat "$root/breaks" 2>/dev/null) in
    token) next= ;; count) n=$((n + 1)) ;; word) [ $more = true ] || more=null ;; page) [ -z "$after" ] || { echo Timeout >&2; exit 255; } ;;
  esac
  printf '{"IsTruncated": %s, "KeyCount": %s, "%s": [%s]' $more $n $kind "$(head -n "$size" "$root/rows" | paste -sd,)"
  [ -z "$next" ] || printf ', "NextContinuationToken": "%s"' "$next"
  echo '}'; exit
fi
if [ "$1 $2" = "s3 cp" ]; then f=$3; b=${4#s3://}; k=${b#*/}; b=${b%%/*}; shift 4; else verb=$2; shift 2; fi
while [ $# -gt 0 ]; do case $1 in
  --only-show-errors) shift ;; --bucket) b=$2; shift 2 ;; --key) k=$2; shift 2 ;; --body) f=$2; shift 2 ;; --range) shift 2 ;; --output) form=$2; shift 2 ;;
  --if-none-match) none=1; shift 2 ;; --if-match) if_match=$2; shift 2 ;; --version-id) v=$2; shift 2 ;; *) at=$1; shift ;;
esac; done
all=$root/versions/$b/$k
if [ "$verb" = delete-object ]; then
  [ ! -e "$root/denied" ] || { echo AccessDenied >&2; exit 254; }
  [ ! -e "$root/deaf" ] || exit 0
  rm "$all/$v"; [ -n "$(ls -A "$all")" ] || rm -f "$root/$b/$k"; exit
fi
o=$root/$b/$k; version() { printf '"%s"' "$(cksum < "$o" | tr -d ' ')"; }
if [ "$verb" = head-object ]; then version | sed 's/"/\\"/g; s/.*/{"ETag": "&"}/'; exit; fi
if [ "$verb" = get-object ]; then
  [ -e "$o" ] || { echo NoSuchKey >&2; exit 254; }
  [ -s "$o" ] || { echo InvalidRange >&2; exit 254; }
  [ ! -e "$root/away" ] || case $k in *"$(cat "$root/away")") echo Timeout >&2; exit 255 ;; esac
  case $k in *"$MADE_RACE") late=1 ;; *) late= ;; esac
  cp "$o" "$at"; [ $form = json ] && printf '{"ETag": "%s", "LastModified": "%s"}' "$(version | sed 's/"/\\"/g')" "$(date -u -r "$o" +%FT%T+00:00)" || version
  [ -z "$late" ] || echo >> "$o"; exit
fi
body=$root/body-$$; cp "$f" "$body"
late=; case $k in *"$MADE_HOLD") late=1; : > "$root/held"; until [ -e "$root/gate" ]; do sleep 0.02; done ;; esac
end=0; exec 9>>"$root/turn"; flock 9
if { [ -n "$none" ] && [ -e "$o" ]; } || { [ -n "$if_match" ] && [ "$(version)" != "$if_match" ]; }; then
  end=254
else
  mkdir -p "$(dirname "$o")" "$all"; mv "$body" "$o"; cp "$o" "$all/v$(ls "$all" | wc -l)"
fi
[ -z "$late" ] || : > "$root/landed"
[ $end = 0 ] || echo PreconditionFailed >&2
exit $end"#;

#[test]
fn the_late_write_of_a_killed_ship_leaves_the_newest_release_as_it_is() {
    let host = Host::new();
    let root = host.dir.join("s3");
    directory(&root).unwrap();
    script(&host.dir.join("bin/aws"), AWS);
    let mut channel: Value =
        serde_json::from_slice(&fs::read(host.dir.join("channel.json")).unwrap()).unwrap();
    channel["source"] = "s3://made/channel".into();
    fs::write(host.dir.join("channel.json"), channel.to_string()).unwrap();
    let ship = |n: u32| {
        let tree = host.dir.join(format!("late-{n}"));
        script(&tree.join("bin/tool"), &format!("echo release {n}"));
        let path = std::env::var("PATH").unwrap();
        let mut command = host.command();
        command
            .env("PATH", format!("{}:{path}", host.path("bin")))
            .env("MADE_S3", &root)
            .env("MADE_HOLD", "none")
            .env("MADE_RACE", "none")
            .args(["ship", &host.path("channel.json"), &host.path("key")])
            .args(["tool", "v1", tree.to_str().unwrap(), "says"]);
        command
    };
    let newest = || {
        let file = fs::read(root.join("made/channel/tool/latest.json")).unwrap();
        let envelope: Value = serde_json::from_slice(&file).unwrap();
        let body: Value = serde_json::from_str(envelope["body"].as_str().unwrap()).unwrap();
        body["release"]["generation"].as_u64().unwrap()
    };
    assert!(ship(1).status().unwrap().success());
    let mut second = ship(2).env("MADE_HOLD", "latest.json").spawn().unwrap();
    let wait_for = |name: &str| {
        for _ in 0..1000 {
            if root.join(name).exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no {name}");
    };
    wait_for("held");
    second.kill().unwrap();
    second.wait().unwrap();
    assert!(ship(3).status().unwrap().success());
    assert_eq!(newest(), 3);
    fs::write(root.join("gate"), "").unwrap();
    wait_for("landed");
    assert_eq!(newest(), 3);
}

#[test]
fn a_release_carries_the_campaigns_own_changes_forward_where_it_leaves_their_files() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1"), ("c", "1")]);
    whole.host.pass();
    fs::write(whole.at("a"), "mine").unwrap();
    fs::remove_file(whole.at("c")).unwrap();
    fs::write(whole.at("new"), "the campaign's state").unwrap();
    whole.revise();
    // Its publisher knows of no revision.
    whole.ship(&[lead, tick, ("a", "1"), ("b", "2"), ("c", "1"), ("d", "2")]);
    let said = whole.host.pass();
    assert!(
        said.contains("holds release 2 in this campaign's own revision 1"),
        "{said}"
    );
    let all = |paths: [&str; 5]| paths.map(|path| whole.read(path));
    let paths = ["a", "b", "c", "d", "new"];
    assert_eq!(
        all(paths),
        ["mine", "2", "absent", "2", "the campaign's state"]
    );
    // The file that both change stops the next one, by its name.
    whole.ship(&[lead, tick, ("a", "3"), ("b", "3"), ("c", "1"), ("d", "3")]);
    let said = whole.host.pass();
    assert!(said.contains("Release 3 waits"), "{said}");
    assert!(said.contains("and both changed a\n"), "{said}");
    assert_eq!(
        all(paths),
        ["mine", "2", "absent", "2", "the campaign's state"]
    );
    assert!(whole.host.pass().contains("and both changed a\n"));
    // The campaign's change counts through the release that carried it, so none takes it back unseen.
    let held = whole.revision();
    let files = [lead, tick, ("a", "1"), ("b", "4"), ("d", "4")];
    whole.ship_on(&files, &[&held]);
    let said = whole.host.pass();
    assert!(
        said.contains("takes the campaign's change away from a"),
        "{said}"
    );
}

#[test]
fn a_release_made_from_an_earlier_revision_takes_the_later_changes_along() {
    let whole = Whole::new();
    let tick = ("ops/tick", TICK);
    whole.ship(&[
        ("LEAD.md", "read this\n"),
        tick,
        ("a", "1"),
        ("b", "1"),
        ("c", "1"),
    ]);
    whole.host.pass();
    fs::write(whole.at("LEAD.md"), "repaired here\n").unwrap();
    fs::write(whole.at("a"), "2").unwrap();
    let first = whole.revise();
    // Behind the publisher's copy the campaign takes one change back and makes another.
    fs::write(whole.at("a"), "1").unwrap();
    fs::write(whole.at("b"), "mine").unwrap();
    fs::write(whole.at("c"), "the same repair").unwrap();
    whole.revise();
    let files = [
        ("LEAD.md", "repaired there\n"),
        tick,
        ("a", "2"),
        ("b", "1"),
        ("c", "the same repair"),
    ];
    whole.ship_on(&files, &[&first]);
    let said = whole.host.pass();
    assert!(
        said.contains("holds release 2 in this campaign's own revision 1"),
        "{said}"
    );
    let all = ["LEAD.md", "a", "b"].map(|path| whole.read(path));
    assert_eq!(all, ["repaired there\n", "1", "mine"]);
}

#[test]
fn a_file_that_follows_from_the_others_is_written_anew_for_the_joined_tree() {
    let whole = Whole::new();
    let list =
        "find . -type f ! -name SUMS ! -path './.kit/*' | LC_ALL=C sort | xargs cksum > SUMS && grep -q campaign \"$TREE/SUMS\"";
    script(&whole.host.dir.join("renew.sh"), list);
    let file = whole.host.dir.join("whole.json");
    let mut join: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    join["renewed"] = json!(["SUMS"]);
    fs::write(&file, join.to_string()).unwrap();
    let said = whole.host.top(&["join", &whole.host.path("whole.json")], 1);
    assert!(said.contains("stand together"), "{said}");
    join["renew"] = "renew.sh".into();
    fs::write(&file, join.to_string()).unwrap();
    whole.host.top(&["join", &whole.host.path("whole.json")], 0);
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("SUMS", "of release 1\n")]);
    whole.host.pass();
    fs::write(whole.at("a"), "mine").unwrap();
    fs::write(whole.at("SUMS"), "of the campaign\n").unwrap();
    whole.revise();
    whole.ship(&[
        ("LEAD.md", "read that\n"),
        tick,
        ("a", "1"),
        ("SUMS", "of release 2\n"),
    ]);
    let said = whole.host.pass();
    assert!(
        said.contains("holds release 2 in this campaign's own revision 1"),
        "{said}"
    );
    // cksum of "read that\n", "mine" and the tick, by the coreutils program and no code of the store.
    let sum = |path: &str| {
        let out = Command::new("cksum")
            .arg(path)
            .current_dir(whole.at(""))
            .output();
        text(&out.unwrap().stdout)
    };
    let wanted = ["./LEAD.md", "./a", "./ops/tick"].map(sum).join("\n");
    assert_eq!(whole.read("SUMS").trim(), wanted);
    assert_eq!(whole.read("a"), "mine");
}

#[test]
fn a_directory_closed_to_writing_gives_way_to_a_file_and_comes_back_as_it_was() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick]);
    whole.host.pass();
    // The campaign made these, and no release knows of them.
    directory(whole.at("config/deep")).unwrap();
    whole.close("config/deep", 0o715);
    whole.close("config", 0o505);
    whole.ship(&[("LEAD.md", "poison\n"), tick, ("config", "2")]);
    let said = whole.host.pass();
    assert!(said.contains("the lead text is poisoned"), "{said}");
    assert_eq!(whole.modes(&["config", "config/deep"]), [0o505, 0o715]);
    whole.ship(&[lead, tick, ("config", "3")]);
    let said = whole.host.pass();
    assert!(
        said.contains("camp holds release 3") && !said.contains("not laid"),
        "{said}"
    );
    assert_eq!(whole.read("config"), "3");
    assert_eq!(whole.strays(), "");
}

#[test]
fn a_way_back_that_a_kill_cut_leaves_each_directory_as_the_lay_found_it() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick]);
    whole.host.pass();
    // Many, so that a way back which makes them one by one is still at it when the kill comes. No umask
    // gives a new directory this mode.
    let names: Vec<_> = (0..4000).map(|n| format!("config/{n}")).collect();
    for name in &names {
        directory(whole.at(name)).unwrap();
        whole.close(name, 0o715);
    }
    whole.close("config", 0o715);
    // The campaign's test holds the file in its place until this case has seen it.
    let [laid, back] = ["laid", "back"].map(|name| whole.host.path(name));
    let hold = format!("until [ -e {back} ]; do sleep 0.02; done");
    let word = "echo the lead text is poisoned; exit 3";
    whole.test("after", &format!(": > {laid}; {hold}; {word}"));
    whole.ship(&[("LEAD.md", "poison\n"), tick, ("config", "2")]);
    let mut pass = whole
        .host
        .command()
        .args(["pass", &whole.host.path("store")])
        .spawn()
        .unwrap();
    let mut until = |reached: &dyn Fn() -> bool| loop {
        // The pass can reach it and end between two looks, so the look comes second.
        let ended = pass.try_wait().unwrap().is_some();
        if reached() {
            break;
        }
        assert!(!ended, "the pass ended early");
    };
    until(&|| Path::new(&laid).exists());
    assert!(whole.at("config").is_file());
    fs::write(&back, "").unwrap();
    until(&|| whole.at("config").is_dir());
    pass.kill().unwrap();
    pass.wait().unwrap();
    let said = whole.host.pass();
    assert!(said.contains("the lead text is poisoned"), "{said}");
    assert_eq!(whole.read("LEAD.md"), "read this\n");
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let modes = whole.modes(&[&["config"], &names[..]].concat());
    let other = modes.iter().filter(|mode| **mode != 0o715).count();
    assert_eq!((modes.len(), other), (4001, 0));
    assert_eq!(whole.strays(), "");
}

#[test]
fn a_file_written_in_a_directory_that_gave_way_takes_the_lay_back() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick]);
    whole.host.pass();
    directory(whole.at("config/deep")).unwrap();
    // A job works in the directory, and writes there behind the change.
    let [ready, laid, wrote] = ["at-work", "laid", "wrote"].map(|name| whole.host.path(name));
    let wait = |name: &str| format!("until [ -e {name} ]; do sleep 0.02; done");
    let text = format!(
        ": > {ready}; {}; echo late > late; : > {wrote}",
        wait(&laid)
    );
    let mut job = Command::new("sh")
        .args(["-c", &text])
        .current_dir(whole.at("config/deep"))
        .spawn()
        .unwrap();
    awaits(|| Path::new(&ready).exists(), || is_over(&mut job));
    whole.test("after", &format!(": > {laid}; {}", wait(&wrote)));
    whole.ship(&[("LEAD.md", "read two\n"), tick, ("config", "2")]);
    let said = whole.host.pass();
    // Creating `laid` lets `job` finish.
    fs::write(&laid, "").unwrap();
    job.wait().unwrap();
    assert_eq!(whole.read("config/deep/late"), "late\n", "{said}");
    assert!(said.contains("a file has arrived in config"), "{said}");
    // A job at work is no fault of the release, whose files wait.
    assert!(
        said.contains("wait for a moment that cuts nothing"),
        "{said}"
    );
    assert_eq!(whole.read("LEAD.md"), "read this\n");
    assert_eq!(whole.strays(), "");
}

#[test]
fn a_link_that_arrives_ahead_of_the_change_leads_no_removal_out_of_the_campaign() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick]);
    whole.host.pass();
    directory(whole.at("config/deep")).unwrap();
    let outside = whole.host.dir.join("outside");
    directory(outside.join("hollow")).unwrap();
    // `ready` runs between the lay's look and its first change.
    let away = whole.at("config/deep/away");
    let link = format!("ln -s {} {}", outside.display(), away.display());
    whole.test("ready", &link);
    whole.ship(&[("LEAD.md", "read two\n"), tick, ("config", "2")]);
    let said = whole.host.pass();
    assert!(outside.join("hollow").is_dir(), "{said}");
    assert_eq!(fs::read_link(&away).unwrap(), outside);
    assert!(said.contains("config changed during the lay"), "{said}");
    assert_eq!(whole.read("LEAD.md"), "read this\n");
    assert_eq!(whole.strays(), "");
}

#[test]
fn a_link_that_arrives_in_the_place_of_a_file_is_neither_read_nor_replaced() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick]);
    whole.host.pass();
    let secret = whole.host.dir.join("secret");
    fs::write(&secret, "secret").unwrap();
    whole.test("ready", "rm LEAD.md; ln -s ../secret LEAD.md");
    whole.ship(&[("LEAD.md", "read two\n"), tick]);
    let said = whole.host.pass();
    assert!(said.contains("were not laid"), "{said}");
    let link = fs::read_link(whole.at("LEAD.md"));
    assert_eq!(link.unwrap(), Path::new("../secret"));
    // The same in the place of a new file.
    fs::remove_file(whole.at("LEAD.md")).unwrap();
    whole.hand("LEAD.md", "read this\n");
    // A changed join would try the last release again, so the script alone changes.
    script(
        &whole.host.dir.join("store/checks/whole/camp/ready"),
        "ln -s ../secret new",
    );
    whole.ship(&[("LEAD.md", "read three\n"), tick, ("new", "3")]);
    let said = whole.host.pass();
    assert!(said.contains("new changed during the lay"), "{said}");
    let link = fs::read_link(whole.at("new"));
    assert_eq!(link.unwrap(), Path::new("../secret"));
    assert_eq!(whole.read("LEAD.md"), "read this\n");
    assert_eq!(whole.strays(), "");
}

#[test]
fn the_way_back_leads_through_no_link_that_arrived_behind_the_lay() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("notes", "1"), ("page", "1")]);
    whole.host.pass();
    directory(whole.at("config/deep")).unwrap();
    whole.close("config/deep", 0o1755);
    directory(whole.at("seat/deep")).unwrap();
    let outside = whole.host.dir.join("outside");
    directory(&outside).unwrap();
    // The same bytes as two files of the release.
    fs::write(outside.join("file"), "n").unwrap();
    let text = "rm config notes; mv new new.was\n\
                ln -s ../outside config; ln -s ../outside new; ln -s ../outside/file notes\n\
                echo mine > seat\n\
                rm page; mkdir page; echo mine > page/one; exit 3";
    whole.test("after", text);
    let (new, seat) = (("new/file", "n"), ("seat", "2"));
    let two = ("LEAD.md", "read two\n");
    let files = [two, tick, ("notes", "n"), ("page", "2"), ("config", "2")];
    whole.ship(&[&files[..], &[new, seat]].concat());
    let said = whole.host.pass();
    assert!(said.contains("were not laid"), "{said}");
    let all: Vec<_> = fs::read_dir(&outside)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(all, ["file"], "{said}");
    assert_eq!(fs::read_to_string(outside.join("file")).unwrap(), "n");
    // Each link is an entry of the campaign and stays.
    for (path, to) in [
        ("config", "../outside"),
        ("new", "../outside"),
        ("notes", "../outside/file"),
    ] {
        assert_eq!(fs::read_link(whole.at(path)).unwrap(), Path::new(to));
    }
    // So are a file and a directory.
    assert_eq!([whole.read("seat"), whole.read("page/one")], ["mine\n"; 2]);
    assert_eq!(whole.read("LEAD.md"), "read this\n");
    assert_eq!(whole.strays(), "");
    // The way back has ended, so the next release goes on.
    whole.test("after", "exit 0");
    let three = ("LEAD.md", "read three\n");
    whole.ship(&[three, tick, ("notes", "1"), ("page", "1")]);
    let said = whole.host.pass();
    assert!(
        said.contains("holds release 3, with 2 changed by the campaign: notes, page"),
        "{said}"
    );
}

#[test]
fn a_way_back_that_a_link_holds_up_takes_the_others_back_and_ends_once_it_is_gone() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick]);
    whole.host.pass();
    let outside = whole.host.dir.join("outside");
    script(&outside.join("tick"), "echo tick two");
    whole.test("after", "mv ops ops.was; ln -s ../outside ops; exit 3");
    whole.ship(&[("LEAD.md", "read two\n"), ("ops/tick", "echo tick two")]);
    let said = whole.host.pass();
    assert!(said.contains("ops/tick: "), "{said}");
    assert_eq!(whole.read("LEAD.md"), "read this\n");
    let body = fs::read_to_string(outside.join("tick")).unwrap();
    assert!(body.contains("tick two"), "{body}");
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 1);
    fs::remove_file(whole.at("ops")).unwrap();
    fs::rename(whole.at("ops.was"), whole.at("ops")).unwrap();
    whole.test("after", "exit 0");
    whole.ship(&[("LEAD.md", "read this\n"), ("ops/tick", TICK), ("a", "3")]);
    let said = whole.host.pass();
    assert!(
        said.contains("holds release 3") && !said.contains("changed by"),
        "{said}"
    );
    assert!(whole.read("ops/tick").contains(TICK));
    assert_eq!(whole.strays(), "");
}

#[test]
fn a_revision_takes_no_file_through_a_link() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("keep/list", "1")]);
    whole.host.pass();
    let outside = whole.host.dir.join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("list"), "secret").unwrap();
    fs::set_permissions(outside.join("list"), Permissions::from_mode(0o644)).unwrap();
    fs::rename(whole.at("keep"), whole.at("kept")).unwrap();
    std::os::unix::fs::symlink(&outside, whole.at("keep")).unwrap();
    let said = whole.host.top(&["revise", "whole", "camp"], 1);
    assert!(said.contains("keep/list: Not a directory"), "{said}");
    let said = whole.host.pass();
    assert!(!said.contains("own revision"), "{said}");
}

#[test]
fn no_tree_of_a_join_with_links_goes_ahead_of_its_time() {
    let host = Host::new();
    host.most(1);
    // An interpreter that started on a path below the link holds no lease and names no release, so the store
    // cannot see it.
    for n in 1..6 {
        host.ship(&format!("echo release {n} \"$@\""));
        host.pass();
    }
    assert_eq!(host.releases(), 5);
    // The time and the newest that stay beyond it count as before.
    host.config(0, 1);
    host.pass();
    assert_eq!(host.releases(), 3);
}

/// Leaves the made campaign's join and joins again with no link.
fn without_links(host: &Host) {
    host.top(&["leave", "made", "tool"], 0);
    let file = host.dir.join("made.json");
    let mut join: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    join["links"] = json!([]);
    fs::write(&file, join.to_string()).unwrap();
    host.top(&["join", &host.path("made.json")], 0);
}

#[test]
fn the_trees_of_a_join_that_was_left_with_links_keep_their_time_when_it_stands_without() {
    let host = Host::new();
    host.most(1);
    for n in 1..6 {
        host.ship(&format!("echo release {n} \"$@\""));
        host.pass();
    }
    without_links(&host);
    // The newest is in use again. A job that the old link started may read any of the other four.
    host.pass();
    assert_eq!(host.releases(), 5);
    // A mark that does not read keeps them too.
    let (mark, aside) = (
        host.dir.join("store/store/made.tool/linked"),
        host.dir.join("mark"),
    );
    fs::rename(&mark, &aside).unwrap();
    for to in [&mark, &host.dir.join("absent")] {
        std::os::unix::fs::symlink(to, &mark).unwrap();
        host.pass();
        assert_eq!(host.releases(), 5, "{to:?}");
        fs::remove_file(&mark).unwrap();
    }
    fs::rename(&aside, &mark).unwrap();
    // Behind the configured time of that leave, the count binds them: the newest two stay beyond it.
    let mark = fs::File::open(&mark).unwrap();
    let days = Duration::from_secs(8 * 24 * 3600);
    let aged = mark.set_modified(std::time::SystemTime::now() - days);
    aged.unwrap();
    host.pass();
    assert_eq!(host.releases(), 3);
}

/// Puts a link that leads nowhere in the place of FILE, runs ACT, and puts the file back.
fn dangling(host: &Host, file: &str, act: impl FnOnce()) {
    let (file, aside) = (host.dir.join(file), host.dir.join("kept aside"));
    fs::rename(&file, &aside).unwrap();
    std::os::unix::fs::symlink(host.dir.join("absent"), &file).unwrap();
    act();
    fs::rename(&aside, &file).unwrap();
}

#[test]
fn a_mark_or_a_join_that_is_a_link_to_nothing_lets_the_cleanup_remove_no_tree() {
    let host = Host::new();
    for n in 1..4 {
        host.ship(&format!("echo release {n} \"$@\""));
        host.pass();
    }
    // For a standing join, `pass` must preserve all three releases when the join record is a dangling link.
    dangling(&host, "store/joins/made.tool.json", || {
        let said = host.pass();
        assert_eq!(host.releases(), 3, "{said}");
    });
    assert_eq!(host.start(), "release 3 x");
    // The mark of a join that was left with links.
    host.top(&["leave", "made", "tool"], 0);
    assert_eq!(host.releases(), 3);
    dangling(&host, "store/store/made.tool/linked", || {
        let said = host.pass();
        assert_eq!(host.releases(), 3, "{said}");
    });
}

#[test]
fn a_campaigns_file_in_the_place_of_a_directory_enters_the_next_release_or_stops_it_by_name() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("config/default", "1")]);
    whole.host.pass();
    // Two revisions, since a file takes the place of a directory only once no file is in it.
    let revise = |n: u32, files: &[(&str, &str)]| {
        let tree = whole.host.dir.join(format!("revision-{n}"));
        script(&tree.join(".kit/checks/reads"), "exit 0");
        script(&tree.join("ops/tick"), TICK);
        for (path, body) in files {
            fs::write(tree.join(path), body).unwrap();
        }
        let words = ["revise", "whole", "camp", tree.to_str().unwrap()];
        whole.host.top(&words, 0);
        whole.host.pass()
    };
    revise(1, &[lead]);
    let said = revise(2, &[lead, ("config", "mine")]);
    assert!(said.contains("own revision 2"), "{said}");
    assert_eq!(whole.read("config"), "mine");
    whole.ship(&[lead, tick, ("config/default", "1"), ("a", "2")]);
    let said = whole.host.pass();
    assert!(
        said.contains("holds release 2 in this campaign's own revision 1"),
        "{said}"
    );
    assert_eq!([whole.read("config"), whole.read("a")], ["mine", "2"]);
    // The release brings a file of its own below that name.
    whole.ship(&[lead, tick, ("config/default", "1"), ("config/more", "3")]);
    let said = whole.host.pass();
    assert!(said.contains("Release 3 waits"), "{said}");
    assert!(said.contains("and both changed config\n"), "{said}");
    assert_eq!(whole.read("config"), "mine");
}

/// Five hosts on one channel with a head. Each has one campaign, and each runs release 1.
struct Fleet {
    host: Host,
}

impl Fleet {
    fn new() -> Fleet {
        let fleet = Fleet { host: Host::bare() };
        for n in 1..=5 {
            fleet.add(n, "channel.json");
        }
        fleet.host.ship("echo release 1 \"$@\"");
        fleet.round();
        fleet.publish("sign", &["tool"]);
        fleet.round();
        assert_eq!(fleet.runs(), [1, 1, 1, 1, 1]);
        fleet
    }

    fn add(&self, n: u32, channel: &str) {
        let own = format!("work-{n}/tool");
        script(&self.host.dir.join(&own), "echo own \"$@\"");
        let join = json!({"campaign": format!("c{n}"), "kit": "tool", "contract": "v1",
            "checks": {"says": "says"}, "programs": {self.host.path(&own): "bin/tool"}});
        let file = self.host.dir.join(format!("c{n}.json"));
        fs::write(&file, join.to_string()).unwrap();
        let words = ["setup", &self.host.path(channel), file.to_str().unwrap()];
        self.on(n, &words);
    }

    fn at(&self, n: u32, words: &[&str]) -> Command {
        let (store, name) = (self.host.path(&format!("store-{n}")), format!("h{n}"));
        let mut command = self.host.command();
        command.args(["--no-units", "--top", &store, "--host", &name]);
        command.args(words);
        command
    }

    fn on(&self, n: u32, words: &[&str]) -> Output {
        self.at(n, words).output().unwrap()
    }

    /// One pass of host N, and its status.
    fn pass(&self, n: u32) -> String {
        let out = self.on(n, &["pass"]);
        assert!(out.status.success(), "{out:?}");
        text(&self.on(n, &["status"]).stdout)
    }

    fn round(&self) {
        for n in 1..=5 {
            self.pass(n);
        }
    }

    /// COUNT ordinary jobs of the campaign on host N, and what the last one said.
    fn work(&self, n: u32, count: u32) -> String {
        let mut said = String::new();
        for _ in 0..count {
            let tool = self.host.dir.join(format!("work-{n}/tool"));
            said = text(&Command::new(tool).arg("x").output().unwrap().stdout);
        }
        said
    }

    /// The release that the next job of each host would run. It starts none.
    fn runs(&self) -> [u64; 5] {
        [1, 2, 3, 4, 5].map(|n| {
            let data = self.on(n, &["status", "--json"]);
            let data: Value = serde_json::from_slice(&data.stdout).unwrap();
            let rows = data["campaigns"].as_array().unwrap();
            let row = rows.iter().find(|row| row["subscription"]["kit"] == "tool");
            let row = row.unwrap();
            let own = || Some(row["exercised"].as_u64()? / 1000);
            row["release"].as_u64().or_else(own).unwrap()
        })
    }

    fn call(&self, word: &str, words: &[&str]) -> Output {
        let (channel, key) = (self.host.path("channel.json"), self.host.path("key"));
        let mut command = self.host.command();
        command.args([word, &channel, &key]).args(words);
        command.output().unwrap()
    }

    fn publish(&self, word: &str, words: &[&str]) -> String {
        let out = self.call(word, words);
        assert!(out.status.success(), "{word}: {out:?}");
        text(&out.stdout)
    }

    /// Ships a release whose tool is TEXT as it reads.
    fn ship_text(&self, text: &str, stages: &[&str]) -> String {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let tree = self.host.dir.join(format!("tree-{n}"));
        script(&tree.join("bin/tool"), "");
        write_program(&tree.join("bin/tool"), ">", text.as_bytes());
        self.host.mark(&tree);
        let words = ["tool", "v1", tree.to_str().unwrap(), "says"];
        self.publish("ship", &[&words[..], stages].concat())
    }

    fn ship(&self, n: u32, stages: &str) -> String {
        let text = format!("#!/bin/sh\necho release {n} \"$@\"\n");
        self.ship_text(
            &text,
            &match stages {
                "*" => ["--urgent", "a made reason"],
                _ => ["--stages", stages],
            },
        )
    }

    fn advance(&self) -> String {
        self.publish("advance", &[])
    }

    /// What `fleet` says where it ends with STATUS.
    fn says_with(&self, status: i32) -> String {
        let mut command = self.host.command();
        let out = command
            .args(["fleet", &self.host.path("channel.json")])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(status), "{out:?}");
        text(&[out.stdout, out.stderr].concat())
    }

    /// What `fleet` says of the head, ahead of the hosts' own lines.
    fn says(&self) -> String {
        self.host.ok(&["fleet", &self.host.path("channel.json")])
    }

    /// The generation that `latest.json` names, which is all that an earlier build of the store reads.
    fn latest(&self) -> u64 {
        body(&self.host.dir.join("channel/tool/latest.json"))["release"]["generation"]
            .as_u64()
            .unwrap()
    }
}

/// What the signed file at PATH says.
fn body(path: &Path) -> Value {
    let envelope: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    serde_json::from_str(envelope["body"].as_str().unwrap()).unwrap()
}

/// Lays BODY as the head of the channel in DIR, signed with the publisher's key.
fn sign_head(host: &Host, body: &Value) {
    sign_at(host, "channel/head.json", body);
}

/// Lays BODY at PLACE below the made directory, signed with the publisher's key.
fn sign_at(host: &Host, place: &str, body: &Value) {
    let key = fs::read(host.dir.join("key")).unwrap();
    let body = body.to_string();
    let signature = Ed25519KeyPair::from_pkcs8(&key)
        .unwrap()
        .sign(body.as_bytes());
    let signature: String = signature
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let signed = json!({"body": body, "signature": signature});
    fs::write(host.dir.join(place), signed.to_string()).unwrap();
}

/// The time MINUTES ago, or ahead of now where the number is negative.
fn ago(minutes: i64) -> String {
    let date = format!("{minutes} minutes ago");
    let at = Command::new("date")
        .args(["-u", "-d", &date, "+%FT%T.000Z"])
        .output();
    text(&at.unwrap().stdout)
}

#[test]
fn a_good_release_goes_from_stage_to_stage_and_a_bad_one_stops_at_the_first_host() {
    let fleet = Fleet::new();
    let said = fleet.ship(2, "h1 / h2 h3 / *");
    assert!(said.contains("release 2 on trial at h1"), "{said}");
    fleet.round();
    assert_eq!(fleet.runs(), [2, 1, 1, 1, 1]);
    // It goes on behind five ordinary jobs at each host of a stage, and an older build of the store, which reads
    // the newest release alone, meets it behind the last stage.
    for (stage, runs) in [(&[1][..], [2, 2, 2, 1, 1]), (&[2, 3], [2, 2, 2, 2, 2])] {
        for n in stage {
            assert_eq!(fleet.work(*n, 5), "release 2 x");
            assert!(fleet
                .pass(*n)
                .contains("passed its trial here: 5 of 5 uses"));
        }
        assert!(fleet.advance().contains("release 2 goes on to"));
        fleet.round();
        assert_eq!(fleet.runs(), runs);
        assert_eq!(fleet.latest(), 1);
    }
    assert!(fleet
        .advance()
        .contains("release 2 waits at * h1 h2 h3: h4: 0 of 5"));
    for n in [4, 5] {
        fleet.work(n, 5);
        fleet.pass(n);
    }
    assert!(fleet.advance().contains("release 2 stands"));
    assert_eq!(fleet.latest(), 2);
    // This one passes its checks. In use its interpreter is gone, and the campaign's own program starts.
    let shell = fleet.host.path("shell");
    copy_program("/bin/sh", Path::new(&shell));
    let bad = format!("#!{shell}\necho release 3 \"$@\"\n");
    let said = fleet.ship_text(&bad, &["--stages", "h1 / h2 h3 / *"]);
    let digest = said.rsplit(' ').next().unwrap().to_owned();
    fleet.round();
    assert_eq!(fleet.work(1, 1), "release 3 x");
    fs::remove_file(&shell).unwrap();
    assert_eq!(fleet.work(1, 1), "own x");
    fleet.pass(1);
    assert!(fleet
        .says()
        .contains("it failed at h1: a start took the campaign's own program"));
    let said = fleet.advance();
    assert!(
        said.contains("release 3 is stopped: h1: a start took"),
        "{said}"
    );
    fleet.round();
    assert_eq!(fleet.runs(), [2, 2, 2, 2, 2]);
    for n in 1..=5 {
        assert_eq!(fleet.work(n, 1), "release 2 x");
    }
    let said = fleet.pass(1);
    assert!(said.contains("Release 3 was stopped at "), "{said}");
    assert!(fleet.says().contains("tool release 3 was stopped at "));
    assert_eq!(fleet.latest(), 2);
    // No other host ever held a byte of it.
    for n in 1..=5 {
        let store = fleet.host.dir.join(format!("store-{n}/store/c{n}.tool"));
        let held = store.join("releases").join(&digest).exists()
            || store.join("registry/tool").join(&digest).exists();
        assert_eq!(held, n == 1);
    }
    // The next good one takes the same road from every host's own place. What someone wrote over the newest
    // release does not stop it.
    fs::write(fleet.host.dir.join("channel/tool/latest.json"), "{").unwrap();
    let said = fleet.ship(5, "h1 / *");
    assert!(said.contains("release 5 on trial at h1"), "{said}");
    fleet.round();
    assert_eq!(fleet.runs(), [5, 2, 2, 2, 2]);
    for hosts in [&[1][..], &[2, 3, 4, 5]] {
        for n in hosts {
            fleet.work(*n, 5);
            fleet.pass(*n);
        }
        fleet.advance();
        fleet.round();
    }
    assert_eq!((fleet.runs(), fleet.latest()), ([5, 5, 5, 5, 5], 5));
}

#[test]
fn a_quiet_a_silent_or_a_busy_first_host_holds_the_stage_and_the_fleet_says_for_what() {
    let fleet = Fleet::new();
    let held = |why: &str| {
        for said in [fleet.advance(), fleet.says()] {
            assert!(said.contains(why), "{why}: {said}");
        }
        fleet.round();
        assert_eq!(fleet.runs()[1..], [1, 1, 1, 1]);
    };
    fleet.ship_text(
        "#!/bin/sh\n[ \"$1\" != stay ] || read word\necho release 2\n",
        &["--stages", "h1 / *", "--uses", "2"],
    );
    held("h1: no word on this release yet");
    held("h1: 0 of 2 uses since");
    // A job that still runs has not ended well.
    let stay = |n: u32| {
        let mut job = Command::new(fleet.host.dir.join(format!("work-{n}/tool")));
        job.arg("stay").stdin(Stdio::piped()).stdout(Stdio::null());
        job.spawn().unwrap()
    };
    fleet.work(1, 1);
    let mut job = stay(1);
    let uses = "store-1/store/c1.tool/subscriptions/c1/tool/uses.jsonl";
    let pid = format!("\"pid\":{},", job.id());
    let started = || {
        let uses = fs::read_to_string(fleet.host.dir.join(uses)).unwrap();
        uses.contains(&pid)
    };
    awaits(started, || is_over(&mut job));
    fleet.pass(1);
    held("h1: 1 of 2 uses since");
    // A head that does not read for one pass takes no use away.
    let head = fleet.host.dir.join("channel/head.json");
    fs::rename(&head, head.with_extension("away")).unwrap();
    fleet.pass(1);
    fs::rename(head.with_extension("away"), &head).unwrap();
    held("h1: 1 of 2 uses since");
    drop(job.stdin.take());
    job.wait().unwrap();
    fleet.pass(1);
    // It has used the release and then fell silent.
    let path = fleet.host.dir.join("channel/hosts/h1.json");
    let good = fs::read(&path).unwrap();
    let mut report: Value = serde_json::from_slice(&good).unwrap();
    report["at"] = ago(25).into();
    fs::write(&path, report.to_string()).unwrap();
    let said = fleet.advance();
    assert!(said.contains("h1: no report since"), "{said}");
    fs::remove_file(&path).unwrap();
    let said = fleet.advance();
    assert!(said.contains("h1: no report"), "{said}");
    fs::write(&path, good).unwrap();
    assert!(fleet.advance().contains("release 2 goes on to *"));
    // A host that has been away for longer than a head lasts holds no last stage, and a report that does not
    // read holds it.
    for n in 1..=4 {
        fleet.work(n, 2);
        fleet.pass(n);
    }
    fleet.pass(5);
    for n in 1..=4 {
        fleet.work(n, 2);
        fleet.pass(n);
    }
    let path = fleet.host.dir.join("channel/hosts/h5.json");
    let mut report: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    report["at"] = ago(71 * 60).into();
    fs::write(&path, report.to_string()).unwrap();
    assert!(fleet.advance().contains("h5: no report since"));
    fs::write(&path, "{").unwrap();
    let said = fleet.advance();
    assert!(
        said.contains("waits at * h1: h5: its report does not read: hosts/h5.json"),
        "{said}"
    );
    report["at"] = ago(73 * 60).into();
    fs::write(&path, report.to_string()).unwrap();
    assert!(fleet.advance().contains("release 2 stands"));
}

#[test]
fn a_host_that_has_seen_a_head_takes_nothing_without_a_valid_one() {
    let host = Host::new();
    let head = host.dir.join("channel/head.json");
    host.ship("echo release 1 \"$@\"");
    host.pass();
    let publish = |word: &str, more: &[&str]| {
        let words = [word, &host.path("channel.json"), &host.path("key")];
        host.ok(&[&words[..], more].concat())
    };
    publish("sign", &["tool"]);
    let first = fs::read(&head).unwrap();
    publish("sign", &[]);
    assert!(!host.pass().contains("fault"));
    host.ship("echo release 2 \"$@\"");
    let good = fs::read(&head).unwrap();
    let now = body(&head);
    assert_eq!(now["serial"], 3);
    let with = |name: &str, value: Value| {
        let mut body = now.clone();
        body[name] = value;
        body
    };
    let refused = |why: &str| {
        let said = host.pass();
        assert!(said.contains(why), "{why}: {said}");
        assert_eq!(host.start(), "release 1 x");
    };
    for (body, why) in [
        (
            with("expires", ago(1).into()),
            "the channel's head 3 ended at",
        ),
        (
            with("expires", "never".into()),
            "the channel's head 3 ended at never",
        ),
        (
            with("source", "/other".into()),
            "the channel's head was signed for /other",
        ),
    ] {
        sign_head(&host, &body);
        refused(why);
    }
    let mut changed: Value = serde_json::from_slice(&good).unwrap();
    changed["body"] = with("serial", 9.into()).to_string().into();
    fs::write(&head, changed.to_string()).unwrap();
    refused("the channel's head is not signed by the publisher");
    fs::copy(host.dir.join("channel/tool/releases/2.json"), &head).unwrap();
    refused("the channel's head: ");
    fs::write(&head, &first).unwrap();
    refused("the channel shows its head 1, and this host has seen its head 2");
    fs::remove_file(&head).unwrap();
    // The newest release alone is what a writer of the channel could leave.
    let releases = host.dir.join("channel/tool/releases");
    fs::copy(
        releases.join("2.json"),
        host.dir.join("channel/tool/latest.json"),
    )
    .unwrap();
    refused("the channel has no head, and this host has seen its head 2");
    // Another signed release under the number that the head names.
    fs::write(&head, &good).unwrap();
    let second = fs::read(releases.join("2.json")).unwrap();
    fs::copy(releases.join("1.json"), releases.join("2.json")).unwrap();
    refused("the channel lacks release 2 as its head names it");
    fs::write(releases.join("2.json"), second).unwrap();
    let said = host.pass();
    assert!(
        said.contains("runs release 2") && !said.contains("fault"),
        "{said}"
    );
    assert_eq!(host.start(), "release 2 x");
    // A kit that the head does not name.
    let mut other = with("serial", 4.into());
    other["kits"] = json!({});
    sign_head(&host, &other);
    assert!(host
        .pass()
        .contains("The channel's head names no release of this kit"));
}

#[test]
fn a_new_host_takes_no_head_below_the_least_serial_of_its_setup() {
    let fleet = Fleet::new();
    let head = fleet.host.dir.join("channel/head.json");
    let first = fs::read(&head).unwrap();
    fleet.publish("sign", &[]);
    let serial = fleet.host.ok(&["serial", &fleet.host.path("channel.json")]);
    assert_eq!(serial, "2");
    let file = fleet.host.dir.join("channel.json");
    let mut channel: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
    channel["least"] = 2.into();
    fs::write(fleet.host.dir.join("new.json"), channel.to_string()).unwrap();
    // Someone put the first head back, and then took it away.
    fs::write(&head, first).unwrap();
    fleet.add(6, "new.json");
    assert!(fleet
        .pass(6)
        .contains("the channel shows its head 1, and this host has seen its head 2"));
    fs::remove_file(&head).unwrap();
    assert!(fleet.pass(6).contains("the channel has no head"));
    assert_eq!(fleet.work(6, 1), "own x");
    fleet.publish("sign", &[]);
    fleet.pass(6);
    assert_eq!(fleet.work(6, 1), "release 1 x");
    // An earlier build of the store reads its configuration still.
    let config = fs::read_to_string(fleet.host.dir.join("store-6/config.json")).unwrap();
    let config: Value = serde_json::from_str(&config).unwrap();
    assert!(config["channel"].get("least").is_none(), "{config}");
}

#[test]
fn an_older_build_of_the_store_meets_a_release_behind_its_last_stage_alone() {
    let fleet = Fleet::new();
    // The build at the commit before the stages. Without one the case holds what such a build reads.
    let earlier = std::env::var_os("KIT_STORE_EARLIER").map(PathBuf::from);
    let old = |status: bool| {
        let Some(program) = &earlier else {
            return String::new();
        };
        let mut command = fleet.host.command().arg0_program(program);
        let out = command.args(["pass", &fleet.host.path("store-5")]).output();
        assert_eq!(out.unwrap().status.success(), status);
        text(&fleet.on(5, &["status"]).stdout)
    };
    fleet.ship(2, "h1 / *");
    for n in 1..=4 {
        fleet.pass(n);
    }
    let said = old(true);
    assert!(!said.contains("fault"), "{said}");
    assert_eq!((fleet.runs(), fleet.latest()), ([2, 1, 1, 1, 1], 1));
    fleet.work(1, 5);
    fleet.pass(1);
    fleet.advance();
    // It counts for no stage, since it takes no release on trial.
    let report = json!({"host": "h5", "at": ago(0), "lines": [],
        "campaigns": [{"subscription": {"campaign": "c5", "kit": "tool"}}]});
    let path = fleet.host.dir.join("channel/hosts/h5.json");
    fs::write(&path, report.to_string()).unwrap();
    for n in 2..=4 {
        fleet.pass(n);
        fleet.work(n, 5);
        fleet.pass(n);
    }
    old(true);
    assert_eq!(fleet.runs(), [2, 2, 2, 2, 1]);
    assert!(fleet.advance().contains("release 2 stands"));
    assert_eq!(fleet.latest(), 2);
    let said = old(true);
    if earlier.is_some() {
        assert!(said.contains("runs release 2, the newest"), "{said}");
        // Named in a stage it takes nothing, and the stage waits and says so.
        fleet.ship(3, "h5 / *");
        old(true);
        let said = fleet.advance();
        assert!(said.contains("h5: its store reads no head"), "{said}");
    }
}

#[test]
fn a_host_killed_between_the_head_and_the_release_goes_on_and_keeps_the_heads_serial() {
    let fleet = Fleet::new();
    let head = fleet.host.dir.join("channel/head.json");
    let first = fs::read(&head).unwrap();
    fleet.ship(2, "h1 / *");
    // The description of the release is a pipe that nobody writes, so the pass stands still at its read.
    let object = fleet.host.dir.join("channel/tool/releases/2.json");
    let kept = object.with_extension("kept");
    fs::rename(&object, &kept).unwrap();
    let pipe = Command::new("mkfifo").arg(&object).status().unwrap();
    assert!(pipe.success());
    let seen = fleet.host.dir.join("store-1/joins/head");
    let mut pass = (fleet.host.command())
        .args(["pass", &fleet.host.path("store-1")])
        .spawn()
        .unwrap();
    let serial = || fs::read_to_string(&seen).unwrap_or_default();
    for _ in 0..1000 {
        if serial() == "2" {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    pass.kill().unwrap();
    assert_eq!(pass.wait().unwrap().signal(), Some(9));
    assert_eq!(serial(), "2");
    assert_eq!(fleet.work(1, 1), "release 1 x");
    fs::rename(&kept, &object).unwrap();
    // The older head has no way back in behind the kill.
    let second = fs::read(&head).unwrap();
    fs::write(&head, first).unwrap();
    assert!(fleet.pass(1).contains("this host has seen its head 2"));
    fs::write(&head, second).unwrap();
    fleet.pass(1);
    assert_eq!(fleet.work(1, 1), "release 2 x");
}

#[test]
fn the_publisher_signs_each_hour_and_goes_on_from_its_own_copy_of_the_head() {
    let fleet = Fleet::new();
    let head = fleet.host.dir.join("channel/head.json");
    let first = fs::read(&head).unwrap();
    assert_eq!(fleet.advance(), "", "a fresh head stays");
    fleet.ship(2, "h1 / *");
    fleet.pass(1);
    // Someone puts the older head back, takes it away, or writes over it.
    for (n, bad) in [Some(first), None, Some(b"{".to_vec())]
        .into_iter()
        .enumerate()
    {
        match bad {
            Some(bad) => fs::write(&head, bad).unwrap(),
            None => fs::remove_file(&head).unwrap(),
        }
        assert!(fleet.pass(1).contains("fault"));
        fleet.advance();
        let now = body(&head);
        assert_eq!(now["serial"], 3 + n);
        assert_eq!(now["kits"]["tool"]["staged"]["release"]["generation"], 2);
        assert!(!fleet.pass(1).contains("fault"));
    }
    // The copy an hour later.
    let copies = fs::read_dir(&fleet.host.dir)
        .unwrap()
        .map(|e| e.unwrap().path());
    let copy = copies
        .into_iter()
        .find(|p| p.to_string_lossy().contains("key.head"))
        .unwrap();
    let mut own: Value = serde_json::from_slice(&fs::read(&copy).unwrap()).unwrap();
    for (minutes, serial) in [(59, 5), (61, 6)] {
        own["at"] = ago(minutes).into();
        fs::write(&copy, own.to_string()).unwrap();
        sign_head(&fleet.host, &own);
        fleet.advance();
        assert_eq!(body(&head)["serial"], serial);
    }
    let now = body(&head);
    assert!(now["expires"].as_str().unwrap() > ago(-71 * 60).as_str());
    assert!(now["expires"].as_str().unwrap() < ago(-73 * 60).as_str());
    // A kit that cannot go on is named, and the head is signed all the same.
    let object = fleet.host.dir.join("channel/tool/releases/1.json");
    let stands = fs::read(&object).unwrap();
    fs::remove_file(&object).unwrap();
    let uses = fleet
        .host
        .dir
        .join("store-1/store/c1.tool/subscriptions/c1/tool/uses.jsonl");
    let fell = json!({"at": ago(-1), "pid": 1, "program": "bin/tool", "fallback": "made"});
    fs::write(uses, format!("{fell}\n")).unwrap();
    own = body(&head);
    own["at"] = ago(61).into();
    fs::write(&copy, own.to_string()).unwrap();
    sign_head(&fleet.host, &own);
    fleet.pass(1);
    let serial = own["serial"].as_u64().unwrap();
    let out = fleet.call("advance", &[]);
    assert!(
        text(&out.stderr).contains("tool release 2: tool: the channel lacks release 1"),
        "{out:?}"
    );
    assert_eq!(body(&head)["serial"], serial + 1);
    fs::write(&object, stands).unwrap();
    assert!(fleet
        .advance()
        .contains("tool release 2 is stopped: h1: a start took"));
    // Without its copy the publisher starts no head anew over one that does not read.
    fs::remove_file(&copy).unwrap();
    let kept = fs::read(&head).unwrap();
    fs::write(&head, "{").unwrap();
    assert!(!fleet.call("sign", &["tool"]).status.success());
    assert_eq!(fs::read(&head).unwrap(), b"{");
    fs::write(&head, kept).unwrap();
    fleet.publish("sign", &[]);
    // While the head is away no release reaches every host at once.
    let kept = fs::read(&head).unwrap();
    fs::remove_file(&head).unwrap();
    let tree = fleet.host.dir.join("late");
    script(&tree.join("bin/tool"), "echo release late");
    let words = ["tool", "v1", tree.to_str().unwrap(), "says"];
    let out = fleet.call("ship", &words);
    assert!(text(&out.stderr).contains("has no head"), "{out:?}");
    let out = fleet.call("ship", &[&words[..], &["--urgent", "a rush"]].concat());
    assert!(
        text(&out.stderr).contains("the channel's head changed meanwhile"),
        "{out:?}"
    );
    assert_eq!(fleet.latest(), 1);
    fs::write(&head, kept).unwrap();
    // A head that nobody signs anew is a fault of the publisher's that the fleet names.
    assert!(!fleet.says().contains("LATE"));
    own["at"] = ago(4 * 60).into();
    sign_head(&fleet.host, &own);
    assert!(fleet.says().contains("LATE"));
}

#[test]
fn one_call_takes_a_release_through_the_hosts_of_two_channels() {
    let fleet = Fleet { host: Host::bare() };
    let host = &fleet.host;
    let file = fs::read(host.dir.join("channel.json")).unwrap();
    let mut other: Value = serde_json::from_slice(&file).unwrap();
    directory(host.dir.join("other")).unwrap();
    other["source"] = host.path("other").into();
    fs::write(host.dir.join("other.json"), other.to_string()).unwrap();
    fleet.add(1, "channel.json");
    for n in 2..=5 {
        fleet.add(n, "other.json");
    }
    let both = format!("{},{}", host.path("channel.json"), host.path("other.json"));
    let publish = |word: &str, more: &[&str]| {
        host.ok(&[&[word, &both, &host.path("key")][..], more].concat())
    };
    let tree = |n: u32, text: &str| {
        script(&host.dir.join(format!("both-{n}/bin/tool")), text);
        host.path(&format!("both-{n}"))
    };
    // The two channels count by themselves.
    let words = [
        "ship",
        &host.path("other.json"),
        &host.path("key"),
        "tool",
        "v1",
    ];
    host.ok(&[&words[..], &[&tree(0, "echo release 0"), "says"]].concat());
    let one = tree(1, "echo release 1");
    publish("ship", &["tool", "v1", &one, "says", "--urgent", "a rush"]);
    fleet.round();
    assert_eq!(fleet.runs(), [1, 2, 2, 2, 2]);
    publish("sign", &["tool"]);
    let stages = ["--stages", "h1 / h2 / *", "--uses", "1"];
    let ship = |n: u32, text: &str| {
        let tree = tree(n, text);
        publish(
            "ship",
            &[&["tool", "v1", &tree, "says"][..], &stages].concat(),
        )
    };
    ship(2, "echo release 2");
    fleet.round();
    assert_eq!(fleet.runs(), [2, 2, 2, 2, 2]);
    fleet.work(1, 1);
    fleet.pass(1);
    publish("advance", &[]);
    fleet.round();
    assert_eq!(fleet.runs(), [2, 3, 2, 2, 2]);
    fleet.work(2, 1);
    fleet.pass(2);
    publish("advance", &[]);
    fleet.round();
    assert_eq!(fleet.runs(), [2, 3, 3, 3, 3]);
    for n in 3..=5 {
        fleet.work(n, 1);
        fleet.pass(n);
    }
    let said = publish("advance", &[]);
    assert!(
        said.contains("release 2 stands") && said.contains("release 3 stands"),
        "{said}"
    );
    // A channel that does not answer holds the last stage in the other one, whose own hosts have all passed.
    let four = tree(4, "echo release 4");
    let words = [
        "tool", "v1", &four, "says", "--urgent", "a rush", "--uses", "1",
    ];
    publish("ship", &words);
    fleet.pass(1);
    fleet.work(1, 1);
    fleet.pass(1);
    fs::rename(host.dir.join("other"), host.dir.join("away")).unwrap();
    let words = ["advance", &both, &host.path("key")];
    let out = host.command().args(words).output().unwrap();
    assert!(!out.status.success(), "{out:?}");
    assert!(
        text(&out.stdout).contains("release 3 waits at *: "),
        "{out:?}"
    );
    fs::rename(host.dir.join("away"), host.dir.join("other")).unwrap();
    publish("stop", &["tool", "a doubt"]);
    fleet.round();
    // A release that one of the channels has alone gets no word from the hosts of the other.
    let own = |file: &str, n: u32| {
        let tree = tree(n, &format!("echo release {n}"));
        let words = [
            "ship",
            &host.path(file),
            &host.path("key"),
            "tool",
            "v1",
            &tree,
            "says",
        ];
        host.ok(&[&words[..], &["--stages", "h2 / *", "--uses", "1"]].concat())
    };
    own("other.json", 7);
    fleet.pass(2);
    fleet.work(2, 1);
    fleet.pass(2);
    let out = host
        .command()
        .args([
            "ship",
            &host.path("channel.json"),
            &host.path("key"),
            "tool",
            "v1",
        ])
        .args([&tree(8, "echo release 8"), "says", "--stages", "h2 / *"])
        .output()
        .unwrap();
    assert!(
        text(&out.stderr).contains("no host h2 has reported"),
        "{out:?}"
    );
    let words = [
        "ship",
        &both,
        &host.path("key"),
        "tool",
        "v1",
        &tree(8, "echo release 8"),
        "says",
    ];
    host.ok(&[&words[..], &["--stages", "h2 / *", "--uses", "1"]].concat());
    own("other.json", 9);
    fleet.pass(2);
    fleet.work(2, 1);
    fleet.pass(2);
    let said = publish("advance", &[]);
    let waits = "waits at h2: h2: a later release is in use here";
    assert_eq!(said.matches(waits).count(), 2, "{said}");
    assert_eq!(said.matches("goes on to *").count(), 2, "{said}");
    // The number is that of one channel, and the other one finds the release by its tree.
    publish("stop", &["tool", "7", "a doubt"]);
    let staged = |at: &str| {
        let row = body(&host.dir.join(at).join("head.json"))["kits"]["tool"].clone();
        let earlier = row["earlier"].as_array().cloned().unwrap_or_default();
        let all = earlier.iter().chain([&row["staged"]]);
        let all = all.filter_map(|staged| staged["release"]["generation"].as_u64());
        all.collect::<Vec<_>>()
    };
    assert_eq!([staged("channel"), staged("other")], [vec![], vec![6, 8]]);
    // The first channel does not know these two.
    for n in ["6", "8"] {
        publish("stop", &["tool", n, "a doubt"]);
    }
    fleet.round();
    // The first host fails, and the release is stopped in both.
    ship(3, "[ \"$1\" != x ] || kill -9 $$; echo release 3");
    fleet.round();
    publish("stop", &["tool", "it ends every job"]);
    fleet.round();
    assert_eq!(fleet.work(1, 1), "release 2");
    let said = host.ok(&["fleet", &both]);
    assert_eq!(said.matches("  tool release ").count(), 8, "{said}");
    for host in [
        "c1 tool: runs release 2, the newest. Release 7 was stopped at ",
        "c2 tool: runs release 3, the newest. Release 8 was stopped at ",
    ] {
        assert!(said.contains(host), "{host}: {said}");
    }
}

#[test]
fn a_release_needs_its_stages_named_where_more_than_one_host_would_take_it() {
    let host = Host::new();
    let tree = host.dir.join("staged");
    script(&tree.join("bin/tool"), "echo release staged");
    let ship = |more: &[&str]| {
        let (channel, key) = (host.path("channel.json"), host.path("key"));
        let words = [
            "ship",
            &channel,
            &key,
            "tool",
            "v1",
            tree.to_str().unwrap(),
            "says",
        ];
        let out = host.command().args(words).args(more).output().unwrap();
        text(&[out.stdout, out.stderr].concat())
    };
    assert!(ship(&["--stages", "made-host"]).contains("it has no head yet"));
    // A host that joined a kit counts ahead of the kit's first release.
    let fleet = Fleet { host: Host::bare() };
    for n in 1..=5 {
        fleet.add(n, "channel.json");
    }
    fleet.publish("sign", &[]);
    let words = ["tool", "v1", tree.to_str().unwrap(), "says"];
    let refused = |more: &[&str], why: &str| {
        let out = fleet.call("ship", &[&words[..], more].concat());
        assert!(text(&out.stderr).contains(why), "{out:?}");
        assert!(!fleet.host.dir.join("channel/tool").exists());
    };
    refused(
        &[],
        "tool runs on h1, h2, h3, h4, h5. Name its stages, such as --stages \"HOST / *\"",
    );
    refused(&["--stages", "h1 / h9 / *"], "no host h9 has reported here");
    refused(&["--stages", "h1 / / *"], "a stage names no host");
    refused(&["--uses", "many"], "--uses: ");
    let said = fleet.publish("ship", &[&words[..], &["--stages", "h1 / *"]].concat());
    assert!(said.contains("tool release 1 on trial at h1"), "{said}");
    // The same tree again ships nothing.
    let said = fleet.publish("ship", &[&words[..], &["--stages", "h1 / *"]].concat());
    assert!(said.contains("release 1 already on trial at h1"), "{said}");
    fleet.round();
    assert_eq!(fleet.work(1, 1), "release staged");
    assert_eq!(fleet.work(2, 1), "own x");
    // Nothing stands behind a kit's first release, so its host keeps it and says why it was stopped.
    fleet.publish("stop", &["tool", "a doubt"]);
    assert!(fleet.pass(1).contains("Release 1 was stopped at "));
    assert_eq!(fleet.work(1, 1), "release staged");
    // The publisher can try the same tree once more.
    let said = fleet.publish("ship", &[&words[..], &["--stages", "h1 / *"]].concat());
    assert!(said.contains("release 2 on trial"), "{said}");
    let out = fleet.call("stop", &["other", "a doubt"]);
    assert!(text(&out.stderr).contains("no release of other is on trial"));
    // A release that no host has waits for one.
    let lone = ["lone", "v1", tree.to_str().unwrap(), "says"];
    fleet.publish("ship", &lone);
    assert!(fleet
        .advance()
        .contains("lone release 1 waits at *: no host with lone has reported"));
    // One host alone needs no stage, and the release still has to prove itself there. The kit stood at its newest
    // release, though no call had named it to the head.
    host.ship("echo release one");
    host.ok(&["sign", &host.path("channel.json"), &host.path("key")]);
    // Nothing is kept here yet, so a host whose report does not read can have the kit.
    fs::write(host.dir.join("channel/hosts/other.json"), "{").unwrap();
    assert!(ship(&[]).contains("tool runs on made-host and one whose report does not read"));
    fs::remove_file(host.dir.join("channel/hosts/other.json")).unwrap();
    assert!(ship(&[]).contains("release 2 on trial at made-host"));
    let head = body(&host.dir.join("channel/head.json"));
    assert_eq!(head["kits"]["tool"]["stands"]["generation"], 1);
}

#[test]
fn a_stop_of_a_later_release_leaves_the_earlier_one_on_trial_and_each_reaches_a_host_that_was_away()
{
    let fleet = Fleet::new();
    fleet.ship(2, "h1 / h2 / *");
    fleet.pass(1);
    fleet.work(1, 5);
    fleet.pass(1);
    fleet.advance();
    fleet.round();
    // The next one goes on trial beside it.
    fleet.ship(3, "h1 / *");
    fleet.round();
    assert_eq!(fleet.runs(), [3, 2, 1, 1, 1]);
    let refused = |said: &str| {
        let out = fleet.call("stop", &["tool", "a doubt"]);
        assert!(!out.status.success(), "{out:?}");
        assert!(text(&out.stderr).contains(said), "{out:?}");
    };
    refused("on trial: release 2, release 3. Name the one to stop by its number");
    let said = fleet.publish("stop", &["tool", "3", "a doubt"]);
    assert!(
        said.contains("tool release 3 is stopped. Still on trial"),
        "{said}"
    );
    // A second word without a number could take the other one along.
    refused("on trial: release 2. Name the one");
    let said = fleet.pass(1);
    let words =
        "a doubt. It was not tried without release 2, which was on trial too and can be the cause";
    assert!(
        said.contains("Release 3 was stopped at ") && said.contains(words),
        "{said}"
    );
    assert_eq!(fleet.runs(), [2, 2, 1, 1, 1]);
    // Both are stopped now, and the second host is away until one more release is on trial at another.
    fleet.publish("stop", &["tool", "2", "one more doubt"]);
    fleet.pass(1);
    fleet.ship(6, "h3 / *");
    fleet.round();
    assert_eq!(fleet.runs(), [1, 1, 6, 1, 1]);
    for (n, said) in [(1, "release 1 x"), (2, "release 1 x"), (3, "release 6 x")] {
        assert_eq!(fleet.work(n, 1), said);
    }
    for n in [1, 2] {
        let said = fleet.pass(n);
        assert!(
            said.contains("Release 2 was stopped at ") && said.contains("one more doubt"),
            "{said}"
        );
    }
}

/// A campaign with a program `used` that counts the lines of a file, on a channel with a head.
fn counted() -> Whole {
    let whole = Whole::new();
    let used = "[ \"$SINCE\" \\> 2020 ] && [ -d \"$TREE\" ] || exit 9
        [ ! -e ops/state/failed ] || { echo a job lost its rows; exit 1; }
        grep -c ended ops/state/rows || :";
    script(&whole.host.dir.join("used"), used);
    let file = whole.host.dir.join("whole.json");
    let mut join: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    join["used"] = "used".into();
    fs::write(&file, join.to_string()).unwrap();
    whole.host.top(&["join", &whole.host.path("whole.json")], 0);
    whole
}

impl Whole {
    fn publish(&self, words: &[&str]) -> String {
        let (channel, key) = (self.host.path("channel.json"), self.host.path("key"));
        self.host
            .ok(&[&[words[0], &channel, &key][..], &words[1..]].concat())
    }
}

#[test]
fn a_stop_brings_back_the_tree_that_ran_with_the_campaigns_own_changes_in_it() {
    let whole = counted();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1"), ("c", "1")]);
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    // The cleanup spares no tree for its age.
    whole.host.config(0, 0);
    fs::write(whole.at("a"), "mine").unwrap();
    let first = whole.revise();
    // The second release holds that change and brings a check of its own.
    let tree = whole.host.dir.join("second");
    script(&tree.join(".kit/checks/reads"), "test -s \"$TREE/LEAD.md\"");
    script(&tree.join(".kit/checks/more"), "grep -q 2 \"$TREE/b\"");
    script(&tree.join("ops/tick"), TICK);
    for (path, body) in [lead, ("a", "mine"), ("b", "2"), ("c", "1"), ("d", "2")] {
        fs::write(tree.join(path), body).unwrap();
    }
    let ship = [
        "ship",
        "camp",
        "v1",
        tree.to_str().unwrap(),
        "reads,more",
        "made",
        &first,
    ];
    whole.publish(&ship);
    let said = whole.host.pass();
    assert!(said.contains("camp holds release 2\n"), "{said}");
    assert!(
        said.contains("release 2 is on trial here: 0 of 5 uses since"),
        "{said}"
    );
    fs::write(whole.at("c"), "mine too").unwrap();
    whole.revise();
    let rows = |more: &str| {
        let mut file = fs::File::options()
            .append(true)
            .open(whole.at("ops/state/rows"))
            .unwrap();
        file.write_all(more.as_bytes()).unwrap();
    };
    let file = whole.at("ops/state/rows");
    fs::rename(&file, whole.at("kept")).unwrap();
    assert!(whole
        .host
        .pass()
        .contains("is on trial here: `used` printed no count: "));
    fs::rename(whole.at("kept"), &file).unwrap();
    rows("ended\nended\nended\n");
    assert!(whole.host.pass().contains("3 of 5 uses"));
    assert!(whole
        .publish(&["advance"])
        .contains("release 2 waits at made-host: made-host: 3 of 5"));
    rows("ended\nended\nended\n");
    assert!(whole
        .host
        .pass()
        .contains("passed its trial here: 5 of 5 uses"));
    // A failure behind the fifth use still counts, and nothing that follows takes it back.
    fs::write(whole.at("ops/state/failed"), "").unwrap();
    assert!(whole
        .host
        .pass()
        .contains("failed its trial here: exit status: 1: a job lost its rows"));
    fs::remove_file(whole.at("ops/state/failed")).unwrap();
    whole.host.pass();
    let said = whole.publish(&["advance"]);
    assert!(
        said.contains("release 2 is stopped: made-host: exit status: 1: a job lost"),
        "{said}"
    );
    let said = whole.host.pass();
    assert!(
        said.contains("holds release 1 in this campaign's own revision 2"),
        "{said}"
    );
    let all = || ["a", "b", "c", "d"].map(|path| whole.read(path));
    assert_eq!(all(), ["mine", "1", "mine too", "absent"]);
    // The next release comes from a publisher that knows of neither change, and takes both along.
    let tree = whole.host.dir.join("third");
    script(&tree.join(".kit/checks/reads"), "test -s \"$TREE/LEAD.md\"");
    script(&tree.join(".kit/checks/more"), "grep -q 4 \"$TREE/b\"");
    script(&tree.join("ops/tick"), TICK);
    for (path, body) in [lead, ("a", "1"), ("b", "4"), ("c", "1")] {
        fs::write(tree.join(path), body).unwrap();
    }
    let third = tree.to_str().unwrap();
    let out = whole
        .host
        .command()
        .args([
            "ship",
            &whole.host.path("channel.json"),
            &whole.host.path("key"),
        ])
        .args(["camp", "v1", third, "reads"])
        .output()
        .unwrap();
    assert!(
        text(&out.stderr).contains("release 2 has the check more"),
        "{out:?}"
    );
    whole.publish(&["ship", "camp", "v1", third, "reads,more"]);
    let said = whole.host.pass();
    assert!(
        said.contains("holds release 4 in this campaign's own revision 1"),
        "{said}"
    );
    assert_eq!(all(), ["mine", "4", "mine too", "absent"]);
}

#[test]
fn a_directory_whose_join_counts_no_use_holds_its_release_on_trial() {
    let whole = Whole::new();
    let tick = ("ops/tick", TICK);
    whole.ship(&[("LEAD.md", "read this\n"), tick]);
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    whole.ship(&[("LEAD.md", "read two\n"), tick]);
    let said = whole.host.pass();
    assert!(
        said.contains("is on trial here: its files stand since")
            && said.contains("60 minutes without a fault are asked, and nothing counts its uses"),
        "{said}"
    );
    assert!(whole
        .publish(&["advance"])
        .contains("release 2 waits at made-host"));
    // The campaign's test behind the lay refuses the next one, and one refusal stops it.
    whole.ship(&[("LEAD.md", "poison\n"), tick]);
    let said = whole.host.pass();
    assert!(
        said.contains("failed its trial here: its files were not laid"),
        "{said}"
    );
    assert!(whole.publish(&["advance"]).contains("release 3 is stopped"));
    // A campaign at work on a file is no fault of the release.
    script(&whole.host.dir.join("ready"), "echo at work >>LEAD.md");
    let file = whole.host.dir.join("whole.json");
    let mut join: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    join["ready"] = "ready".into();
    fs::write(&file, join.to_string()).unwrap();
    whole.host.pass();
    whole.host.top(&["join", &whole.host.path("whole.json")], 0);
    whole.ship(&[("LEAD.md", "read four\n"), tick]);
    let said = whole.host.pass();
    assert!(
        said.contains("is on trial here: its files wait: LEAD.md changed during the lay"),
        "{said}"
    );
}

#[test]
fn a_unit_that_ends_badly_fails_the_trial_and_only_an_end_that_the_login_saw_counts() {
    let host = Host::new();
    host.ship("echo release 1 \"$@\"");
    host.pass();
    let publish = |words: &[&str]| {
        let (channel, key) = (host.path("channel.json"), host.path("key"));
        host.ok(&[&[words[0], &channel, &key][..], &words[1..]].concat())
    };
    publish(&["sign", "tool"]);
    // The join of a store with units, whose unit starts the program of the release.
    for (file, change) in [
        ("store/config.json", "units"),
        ("store/joins/made.tool.json", "join"),
    ] {
        let path = host.dir.join(file);
        let mut value: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        match change {
            "units" => value["units"] = true.into(),
            _ => {
                value["join"]["units"] = json!({"made.service": "bin/tool"});
                value["join"]["programs"] = json!({});
            }
        }
        fs::write(&path, value.to_string()).unwrap();
    }
    script(
        &host.dir.join("bin/systemctl"),
        &format!("cat {}", host.path("unit")),
    );
    let start = |result: &str| {
        let store = host.path("store");
        let mut job = host.command();
        job.args(["run", &store, "made", "tool", "bin/tool", "x"]);
        let mut job = job.stdout(Stdio::null()).spawn().unwrap();
        job.wait().unwrap();
        fs::write(
            host.dir.join("unit"),
            format!("ExecMainPID={}\nResult={result}\n", job.id()),
        )
        .unwrap();
    };
    let pass = || {
        let path = format!("{}:{}", host.path("bin"), std::env::var("PATH").unwrap());
        let words = ["pass", &host.path("store")];
        let out = host
            .command()
            .env("PATH", path)
            .args(words)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        text(
            &host
                .command()
                .args(["status", &host.path("store")])
                .output()
                .unwrap()
                .stdout,
        )
    };
    start("success");
    host.ship("echo release 2 \"$@\"");
    assert!(pass().contains("0 of 5 uses"));
    // Of three starts between two passes the login knows the end of the last one.
    for _ in 0..3 {
        start("success");
    }
    assert!(pass().contains("1 of 5 uses"));
    assert!(pass().contains("1 of 5 uses"));
    start("success");
    assert!(pass().contains("2 of 5 uses"));
    start("exit-code");
    assert!(pass().contains("failed its trial here: made.service ended with the result exit-code"));
    assert!(publish(&["advance"]).contains("release 2 is stopped"));
}

/// Ships a program of the store whose first pass fails.
fn ship_failing_self(host: &Host) {
    ship_self(host, |p| {
        let real = p.with_file_name("real");
        fs::rename(p, &real).unwrap();
        script(p, &format!("[ \"$1 $2\" != \"pass {}\" ] || exit 5\nexec \"$(dirname \"$(readlink -f \"$0\")\")/real\" \"$@\"", host.path("store")));
    });
}

#[test]
fn a_program_of_the_store_goes_on_behind_ten_passes_and_an_entry_and_comes_back_from_a_fault() {
    let host = Host::new();
    ship_self(&host, |p| File::append(p, b"one"));
    let pass = || {
        let mut command = host.command().arg0_program(&host.dir.join("store/program"));
        let out = command
            .args(["pass", &host.path("store")])
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        text(
            &host
                .command()
                .args(["status", &host.path("store")])
                .output()
                .unwrap()
                .stdout,
        )
    };
    host.ship("echo release 1");
    pass();
    let publish = |words: &[&str]| {
        let (channel, key) = (host.path("channel.json"), host.path("key"));
        host.ok(&[&[words[0], &channel, &key][..], &words[1..]].concat())
    };
    publish(&["sign", "kit-store", "tool"]);
    let first = program(&host);
    ship_self(&host, |p| File::append(p, b"two"));
    // The pass that takes it is the earlier program's, and ten more are its own.
    let said = pass();
    assert!(
        said.contains("release 2 is on trial here: 0 of 10 passes"),
        "{said}"
    );
    assert_ne!(program(&host), first);
    for _ in 0..12 {
        pass();
    }
    let said = pass();
    assert!(
        said.contains("release 2 is on trial here: it has entered no release since"),
        "{said}"
    );
    assert!(publish(&["advance"]).contains("kit-store release 2 waits at made-host"));
    // Two hours of passes serve where no release came.
    let file = host.dir.join("store/state.json");
    let kept = fs::read_to_string(&file).unwrap();
    let mut state: Value = serde_json::from_str(&kept).unwrap();
    state["trials"]["this-host/kit-store"]["since"] = ago(121).into();
    fs::write(&file, state.to_string()).unwrap();
    assert!(pass().contains("release 2 passed its trial here: 10 of 10 passes"));
    fs::write(&file, kept).unwrap();
    assert!(pass().contains("it has entered no release"));
    host.ship("echo release 2");
    assert!(pass().contains("release 2 passed its trial here: 10 of 10 passes"));
    // A fault that began under the new program can be its own.
    fs::write(host.dir.join("store/joins/broken.json"), "{").unwrap();
    let said = pass();
    assert!(
        said.contains("release 2 is on trial here: a fault since"),
        "{said}"
    );
    fs::remove_file(host.dir.join("store/joins/broken.json")).unwrap();
    pass();
    assert!(publish(&["advance"]).contains("kit-store release 2 stands"));
    // The next one fails its first pass, and the unit behind that pass takes it back.
    let good = program(&host);
    ship_failing_self(&host);
    pass();
    let out = Command::new(host.dir.join("store/program"))
        .args(["pass", &host.path("store")])
        .output();
    assert_eq!(out.unwrap().status.code(), Some(5));
    let back = Command::new(host.dir.join("store/previous"))
        .args(["back", &host.path("store")])
        .output();
    assert!(back.unwrap().status.success());
    let said = pass();
    assert!(
        said.contains("release 3 failed its trial here: its first pass failed"),
        "{said}"
    );
    assert!(publish(&["advance"]).contains("kit-store release 3 is stopped"));
    for _ in 0..2 {
        let said = pass();
        assert!(
            said.contains("this-host kit-store: runs release 2, the newest"),
            "{said}"
        );
        assert!(!said.contains("fault"), "{said}");
    }
    assert_eq!(program(&host), good);
}

#[test]
fn a_head_in_a_bucket_stands_against_the_late_write_of_a_killed_call() {
    let host = Host::bare();
    let root = host.dir.join("s3");
    directory(&root).unwrap();
    script(&host.dir.join("bin/aws"), AWS);
    let file = host.dir.join("channel.json");
    let mut channel: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    channel["source"] = "s3://made/channel".into();
    fs::write(&file, channel.to_string()).unwrap();
    host.own("own");
    host.join_file("made", "v1", &json!({"says": "says"}));
    let command = |words: &[&str], hold: &str| {
        let path = format!("{}:{}", host.path("bin"), std::env::var("PATH").unwrap());
        let mut command = host.command();
        command
            .env("PATH", path)
            .env("MADE_S3", &root)
            .env("MADE_HOLD", hold)
            .env("MADE_RACE", "none");
        command.args(words);
        command
    };
    let run = |words: &[&str]| {
        let out = command(words, "none").output().unwrap();
        assert!(out.status.success(), "{words:?}: {out:?}");
        text(&out.stdout)
    };
    let (place, key) = (host.path("channel.json"), host.path("key"));
    let ship = |n: u32| {
        let tree = host.dir.join(format!("bucket-{n}"));
        script(&tree.join("bin/tool"), &format!("echo release {n}"));
        let words = [
            "ship",
            &place,
            &key,
            "tool",
            "v1",
            tree.to_str().unwrap(),
            "says",
            "--uses",
            "1",
        ];
        words.map(str::to_owned)
    };
    let store = host.path("store");
    let setup = [
        "--no-units",
        "--top",
        &store,
        "--host",
        "h",
        "setup",
        &place,
        &host.path("made.json"),
    ];
    run(&setup);
    run(&ship(1).each_ref().map(String::as_str));
    run(&["pass", &store]);
    assert_eq!(
        host.start(),
        "release 1",
        "{}",
        text(
            &command(&["status", &store], "none")
                .output()
                .unwrap()
                .stdout
        )
    );
    run(&["sign", &place, &key, "tool"]);
    run(&ship(2).each_ref().map(String::as_str));
    run(&["pass", &store]);
    assert_eq!(host.start(), "release 2");
    run(&["pass", &store]);
    // The call that would let the release stand is killed at its write of the head, which arrives later.
    let object = |name: &str| root.join("made/channel").join(name);
    let mut killed = command(&["advance", &place, &key], "head.json")
        .spawn()
        .unwrap();
    let wait_for = |name: &str| {
        for _ in 0..1000 {
            if root.join(name).exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no {name}");
    };
    wait_for("held");
    killed.kill().unwrap();
    killed.wait().unwrap();
    assert_eq!(body(&object("head.json"))["serial"], 2);
    // The next call goes on from the publisher's copy.
    run(&["advance", &place, &key]);
    let head = body(&object("head.json"));
    assert_eq!(
        (&head["serial"], &head["kits"]["tool"]["staged"]),
        (&json!(4), &Value::Null)
    );
    assert_eq!(head["kits"]["tool"]["stands"]["generation"], 2);
    assert_eq!(
        body(&object("tool/latest.json"))["release"]["generation"],
        2
    );
    fs::write(root.join("gate"), "").unwrap();
    wait_for("landed");
    assert_eq!(body(&object("head.json"))["serial"], 4);
    run(&["pass", &store]);
    assert!(run(&["fleet", &place]).contains("made tool: runs release 2, the newest"));
    // A head that changes between a call's read and its write is no ground for the next one.
    let mut raced = command(&["sign", &place, &key], "none");
    let out = raced.env("MADE_RACE", "head.json").output().unwrap();
    assert!(
        text(&out.stderr).contains("another call changed the channel's head meanwhile"),
        "{out:?}"
    );
}

#[test]
fn a_release_that_a_host_refuses_is_stopped_at_the_first_refusal() {
    let host = Host::new();
    gated(&host);
    let publish = |words: &[&str]| {
        let (channel, key) = (host.path("channel.json"), host.path("key"));
        host.ok(&[&[words[0], &channel, &key][..], &words[1..]].concat())
    };
    host.ship("echo release 1 \"$@\"");
    host.pass();
    publish(&["sign", "tool"]);
    for (body, contract, why) in [
        ("echo no such table >&2; exit 4", "v1", "no such table"),
        ("echo release", "v2", "it is made for contract v2"),
    ] {
        assert!(host.ship_as(body, contract, "says").status.success());
        assert!(host.pass().contains("made/tool: release"));
        let said = publish(&["advance"]);
        assert!(
            said.contains("is stopped: made-host: ") && said.contains(why),
            "{said}"
        );
        assert!(host.pass().contains("was stopped at"));
        assert_eq!(host.start(), "release 1 x");
    }
    // Checks that end their own pass say nothing on the release at first, and enough at the third time.
    host.ship("echo release bad \"$@\"");
    for _ in 0..3 {
        assert!(cut(&host));
    }
    let said = host.pass();
    assert!(
        said.contains("stays out of use here: its checks were cut 3 times in a row"),
        "{said}"
    );
    let said = publish(&["advance"]);
    assert!(
        said.contains("is stopped: made-host: its checks were cut 3 times"),
        "{said}"
    );
    // What stands in the way of the campaign's own part holds the next one.
    host.pass();
    host.ship("echo release good \"$@\"");
    host.pass();
    let link = host.dir.join("work/kit");
    fs::remove_file(&link).unwrap();
    directory(&link).unwrap();
    let said = host.pass();
    assert!(
        said.contains("is on trial here: a fault since") && said.contains("expected a link"),
        "{said}"
    );
}

#[test]
fn one_command_puts_a_new_kit_beside_a_campaign_in_a_directory_of_its_own() {
    let host = Host::new();
    let tree = host.dir.join("small");
    script(&tree.join("bin/look"), "echo look");
    let words = [
        "ship",
        &host.path("channel.json"),
        &host.path("key"),
        "small",
        "v1",
    ];
    host.ok(&[&words[..], &[tree.to_str().unwrap(), "stands"]].concat());
    script(&host.dir.join("stands"), "test -x \"$TREE/bin/look\"");
    let join = |place: &str| {
        let join = json!({"campaign": "made", "kit": "small", "contract": "v1",
            "checks": {"stands": "stands"}, "tree": host.path(place)});
        fs::write(host.dir.join("small.json"), join.to_string()).unwrap();
        [
            "setup".to_owned(),
            host.path("channel.json"),
            host.path("small.json"),
        ]
    };
    let setup =
        |place: &str, status: i32| host.top(&join(place).each_ref().map(String::as_str), status);
    // The directory above it has to stand, and no link leads to it.
    assert!(setup("work/none/tools", 1).contains("work/none: No such file"));
    std::os::unix::fs::symlink(host.dir.join("work"), host.dir.join("way")).unwrap();
    assert!(setup("way/tools", 1).contains("way: expected a directory without links"));
    // A place that takes no directory leaves no join.
    directory(host.dir.join("closed")).unwrap();
    fs::set_permissions(host.dir.join("closed"), Permissions::from_mode(0o500)).unwrap();
    assert!(setup("closed/tools", 1).contains("nothing of this campaign changed"));
    assert!(!host.dir.join("store/joins/made.small.json").exists());
    let said = setup("work/tools", 0);
    assert!(said.contains("work/tools holds release 1"), "{said}");
    assert!(host.dir.join("work/tools/bin/look").exists());
}

#[test]
fn a_campaign_behind_a_launcher_can_count_its_own_uses() {
    let host = Host::new();
    host.ship("echo release 1 \"$@\"");
    host.pass();
    script(&host.dir.join("used"), "ls >&2; echo 7");
    let file = host.dir.join("made.json");
    let mut join: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    join["used"] = "used".into();
    fs::write(&file, join.to_string()).unwrap();
    host.top(&["join", file.to_str().unwrap()], 0);
    let place = [&host.path("channel.json"), &host.path("key")];
    host.ok(&["sign", place[0], place[1], "tool"]);
    host.ship("echo release 2 \"$@\"");
    let said = host.pass();
    assert!(
        said.contains("release 2 passed its trial here: 5 of 5 uses"),
        "{said}"
    );
}

/// Changes the JSON in the file at PATH.
fn change(path: &Path, change: impl Fn(&mut Value)) {
    let mut value: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    change(&mut value);
    fs::write(path, value.to_string()).unwrap();
}

#[test]
fn a_freeze_holds_on_every_host_and_no_writer_of_the_channel_lifts_it() {
    let fleet = Fleet::new();
    let head = fleet.host.dir.join("channel/head.json");
    fleet.ship(2, "h1 / *");
    fleet.pass(1);
    fleet.work(1, 5);
    fleet.pass(1);
    // The head that would send the next release to every host.
    fleet.ship(3, "*");
    let open = fs::read(&head).unwrap();
    let said = fleet.publish("freeze", &["a bad week"]);
    assert!(
        said.contains("frozen since") && said.contains("for *: a bad week"),
        "{said}"
    );
    let holds = |why: &str| {
        for n in 1..=5 {
            let said = fleet.pass(n);
            assert!(said.contains("the channel is frozen since "), "{said}");
            // Not even its store holds the next one.
            assert!(said.contains(&format!("c{n} tool: runs release")), "{said}");
            assert!(!said.contains("has arrived and takes its turn"), "{said}");
            assert!(said.contains(why), "{why}: {said}");
        }
        assert_eq!(fleet.runs(), [2, 1, 1, 1, 1]);
    };
    holds("a bad week");
    fs::write(&head, open).unwrap();
    holds("the channel shows its head 3, and this host has seen its head 4");
    fs::remove_file(&head).unwrap();
    holds("the channel has no head");
    // The publisher ships nothing and moves nothing on, and signs the freeze again above what was put there.
    let said = fleet.advance();
    assert!(said.contains("head 5 is signed"), "{said}");
    holds("a bad week");
    let tree = fleet.host.dir.join("frozen");
    script(&tree.join("bin/tool"), "echo release frozen");
    let words = [
        "tool",
        "v1",
        tree.to_str().unwrap(),
        "says",
        "--stages",
        "h1",
    ];
    let out = fleet.call("ship", &words);
    assert!(text(&out.stderr).contains("tool: frozen since "), "{out:?}");
    assert!(text(&out.stderr).contains("`lift` that first"), "{out:?}");
    assert!(fleet.says().contains("  FROZEN since "));
    // A record of the freeze that does not read holds until the next valid head.
    let record = fleet.host.dir.join("store-2/joins/frozen");
    fs::write(&record, "{").unwrap();
    fs::rename(&head, head.with_extension("away")).unwrap();
    assert!(fleet
        .pass(2)
        .contains("the channel is frozen since an unknown time"));
    fs::rename(head.with_extension("away"), &head).unwrap();
    assert!(!fleet.pass(2).contains("an unknown time"));
    let said = fleet.publish("lift", &[]);
    assert!(said.contains("lifted, frozen since "), "{said}");
    fleet.round();
    assert_eq!(fleet.runs(), [3, 3, 3, 3, 3]);
    assert!(!fleet.pass(2).contains("frozen"));
    assert!(fleet.publish("lift", &[]).contains("no freeze stands"));
}

#[test]
fn a_freeze_of_one_kit_leaves_the_others_and_moves_no_release_to_its_next_stage() {
    let fleet = Fleet::new();
    let file = fleet.host.dir.join("other.json");
    let join =
        json!({"campaign": "c1", "kit": "other", "contract": "v1", "checks": {"says": "says"}});
    fs::write(&file, join.to_string()).unwrap();
    let tree = fleet.host.dir.join("other-kit");
    script(&tree.join("bin/tool"), "echo release other");
    fleet.publish("ship", &["other", "v1", tree.to_str().unwrap(), "says"]);
    fleet.ship(2, "h1 / *");
    fleet.pass(1);
    fleet.work(1, 5);
    fleet.pass(1);
    let out = fleet.call("freeze", &["a doubt", "tol"]);
    assert!(
        text(&out.stderr).contains("its head names no kit tol"),
        "{out:?}"
    );
    fleet.publish("freeze", &["a doubt", "tool"]);
    let said = fleet.advance();
    assert!(
        said.contains("tool release 2 waits: it is frozen since"),
        "{said}"
    );
    fleet.on(1, &["join", file.to_str().unwrap()]);
    let said = fleet.pass(1);
    assert!(
        said.contains("c1 other: runs release 1, the newest"),
        "{said}"
    );
    // A second freeze takes nothing out of the first.
    let said = fleet.publish("freeze", &["and a second doubt", "other"]);
    assert!(
        said.contains("for other tool: and a second doubt"),
        "{said}"
    );
    fleet.publish("lift", &[]);
    assert!(fleet.advance().contains("tool release 2 goes on to *"));
}

#[test]
fn a_freeze_lets_the_way_back_pass_to_what_a_host_ran_and_to_nothing_else() {
    let fleet = Fleet::new();
    fleet.ship(2, "*");
    fleet.pass(1);
    // This host has run nothing ahead of the release on trial.
    fleet.add(6, "channel.json");
    fleet.publish("freeze", &["a doubt"]);
    fleet.publish("stop", &["tool", "it ends every job"]);
    for (n, first) in [(1, "release 1 x"), (2, "release 1 x"), (6, "release 2 x")] {
        fleet.pass(n);
        assert_eq!(fleet.work(n, 1), first);
    }
    fleet.publish("lift", &[]);
    fleet.pass(6);
    assert_eq!(fleet.work(6, 1), "release 1 x");
}

#[test]
fn a_freeze_stops_the_retry_of_a_release_that_failed_and_an_exercise_that_was_cut() {
    let host = Host::new();
    let publish = |words: &[&str]| {
        let (channel, key) = (host.path("channel.json"), host.path("key"));
        host.ok(&[&[words[0], &channel, &key][..], &words[1..]].concat())
    };
    host.ship("echo release 1 \"$@\"");
    host.pass();
    publish(&["sign", "tool"]);
    let good = host.path("good");
    host.ship(&format!("[ -e {good} ] || exit 4; echo release 2 \"$@\""));
    assert!(host.pass().contains("release 2 failed once"));
    let head = host.dir.join("channel/head.json");
    let open = fs::read(&head).unwrap();
    publish(&["freeze", "a doubt"]);
    host.pass();
    // Its cause is gone and its wait is over.
    fs::write(&good, "").unwrap();
    let record = host
        .dir
        .join("store/store/made.tool/subscriptions/made/tool/selection.json");
    let later = || change(&record, |held| held["failure"]["at"] = ago(120).into());
    for state in ["the head", "an older head", "no head"] {
        match state {
            "an older head" => fs::write(&head, &open).unwrap(),
            "no head" => fs::remove_file(&head).unwrap(),
            _ => {}
        }
        later();
        host.pass();
        assert_eq!(host.start(), "release 1 x", "{state}");
    }
    publish(&["lift"]);
    later();
    host.pass();
    assert_eq!(host.start(), "release 2 x");
    // The same for one whose checks a kill cut, which has no wait.
    gated(&host);
    host.ship("echo release 3 \"$@\"");
    assert!(cut(&host));
    publish(&["freeze", "a doubt"]);
    host.pass();
    assert_eq!(host.start(), "release 2 x");
    publish(&["lift"]);
    host.pass();
    assert_eq!(host.start(), "release 3 x");
}

#[test]
fn a_freeze_holds_a_lay_and_leaves_the_campaign_its_own_revisions() {
    let whole = counted();
    let tick = ("ops/tick", TICK);
    whole.ship(&[("LEAD.md", "read this\n"), tick, ("a", "1")]);
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    // The next release has passed its checks and waits for the campaign's moment.
    whole.test("ready", "echo at work; exit 1");
    whole.ship(&[("LEAD.md", "read two\n"), tick, ("a", "1")]);
    assert!(whole
        .host
        .pass()
        .contains("wait for a moment that cuts nothing"));
    whole.publish(&["freeze", "a doubt"]);
    whole.test("ready", "exit 0");
    whole.host.pass();
    assert_eq!(whole.read("LEAD.md"), "read this\n");
    // A lay that a kill cut off goes back under a freeze as it does without one.
    let after = whole.host.dir.join("store/checks/whole/camp/after");
    script(&after, "kill -9 $PPID");
    let store = whole.host.path("store");
    whole.publish(&["lift"]);
    let cut = whole
        .host
        .command()
        .args(["pass", &store])
        .status()
        .unwrap();
    assert_eq!(cut.signal(), Some(9));
    assert_eq!(whole.read("LEAD.md"), "read two\n");
    script(&after, "exit 0");
    whole.publish(&["freeze", "a doubt"]);
    whole.host.pass();
    assert_eq!(whole.read("LEAD.md"), "read this\n");
    whole.publish(&["lift"]);
    whole.host.pass();
    assert_eq!(whole.read("LEAD.md"), "read two\n");
    whole.publish(&["freeze", "another doubt"]);
    fs::write(whole.at("a"), "mine").unwrap();
    whole.revise();
    let said = whole.host.pass();
    assert!(
        said.contains("holds release 2 in this campaign's own revision 1"),
        "{said}"
    );
}

#[test]
fn a_freeze_stops_the_stores_own_program_where_it_is() {
    let host = Host::new();
    let publish = |words: &[&str]| {
        let (channel, key) = (host.path("channel.json"), host.path("key"));
        host.ok(&[&[words[0], &channel, &key][..], &words[1..]].concat())
    };
    let pass = || {
        let mut command = host.command().arg0_program(&host.dir.join("store/program"));
        command
            .args(["pass", &host.path("store")])
            .output()
            .unwrap()
    };
    ship_self(&host, |p| File::append(p, b"one"));
    pass();
    publish(&["sign", "kit-store"]);
    let first = program(&host);
    ship_self(&host, |p| File::append(p, b"two"));
    publish(&["freeze", "a doubt"]);
    pass();
    assert_eq!(program(&host), first);
    publish(&["lift"]);
    pass();
    let second = program(&host);
    assert_ne!(second, first);
    pass();
    // A program that failed its first pass has a later try, and a freeze takes that away.
    ship_self(&host, |p| {
        let real = p.with_file_name("real");
        fs::rename(p, &real).unwrap();
        let body = format!(
            "[ \"$1 $2\" != \"pass {}\" ] || exit 5\nexec \"$(dirname \"$(readlink -f \"$0\")\")/real\" \"$@\"",
            host.path("store")
        );
        script(p, &body);
    });
    pass();
    assert_eq!(pass().status.code(), Some(5));
    let back = Command::new(host.dir.join("store/previous"))
        .args(["back", &host.path("store")])
        .output();
    assert!(back.unwrap().status.success());
    let later = || {
        change(&host.dir.join("store/state.json"), |state| {
            for (_, failed) in state["failed"].as_object_mut().unwrap() {
                failed[0] = ago(60).into();
            }
        });
    };
    publish(&["freeze", "another doubt"]);
    later();
    pass();
    assert_eq!(program(&host), second);
    publish(&["lift"]);
    later();
    pass();
    assert_ne!(program(&host), second);
}

#[test]
fn a_build_of_the_stages_alone_takes_nothing_under_a_freeze_and_goes_on_behind_the_lift() {
    // The build at the commit before the freeze. Without one the case holds what such a build refuses.
    let earlier = std::env::var_os("KIT_STORE_STAGES").map(PathBuf::from);
    let fleet = Fleet::new();
    let old = || {
        let Some(program) = &earlier else {
            return String::new();
        };
        let store = fleet.host.path("store-5");
        fleet
            .host
            .command()
            .arg0_program(program)
            .args(["pass", &store])
            .output()
            .unwrap();
        let out = fleet
            .host
            .command()
            .arg0_program(program)
            .args(["status", &store])
            .output();
        text(&out.unwrap().stdout)
    };
    // Its report has no `frozen`, so the head of a ship leaves the rest out.
    change(&fleet.host.dir.join("channel/hosts/h5.json"), |report| {
        report.as_object_mut().unwrap().remove("frozen");
    });
    fleet.ship(2, "*");
    // A head without a freeze has no word that such a build does not know.
    let head = fleet.host.dir.join("channel/head.json");
    let names = |value: &Value| {
        value
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>()
    };
    let known = ["at", "expires", "kits", "serial", "source"];
    assert_eq!(names(&body(&head)), known);
    let staged = ["hosts", "release", "since", "then", "uses"];
    assert_eq!(names(&body(&head)["kits"]["tool"]["staged"]), staged);
    fleet.publish("freeze", &["a doubt"]);
    assert!(names(&body(&head)).contains(&"frozen".to_owned()));
    let said = old();
    if earlier.is_some() {
        assert!(
            said.contains("the channel's head: unknown field `frozen`"),
            "{said}"
        );
        assert!(
            said.contains("c5 tool: runs release 1, the newest"),
            "{said}"
        );
        println!("{said}");
    }
    fleet.publish("lift", &[]);
    assert_eq!(names(&body(&head)), known);
    let said = old();
    if earlier.is_some() {
        assert!(
            said.contains("c5 tool: runs release 2, the newest"),
            "{said}"
        );
        assert!(!said.contains("fault"), "{said}");
    }
}

#[test]
fn a_freeze_reaches_each_channel_that_answers_and_the_others_with_the_next_call() {
    let fleet = Fleet { host: Host::bare() };
    let host = &fleet.host;
    directory(host.dir.join("other")).unwrap();
    fs::copy(host.dir.join("channel.json"), host.dir.join("other.json")).unwrap();
    change(&host.dir.join("other.json"), |channel| {
        channel["source"] = host.path("other").into()
    });
    let both = format!("{},{}", host.path("channel.json"), host.path("other.json"));
    let call = |word: &str, more: &[&str]| {
        let key = host.path("key");
        let words = [&[word, &both, &key][..], more].concat();
        host.command().args(words).output().unwrap()
    };
    assert!(text(&call("freeze", &["a doubt"]).stderr).contains("it has no head yet"));
    assert!(call("sign", &[]).status.success());
    let (here, away) = (host.dir.join("channel"), host.dir.join("away"));
    fs::rename(&here, &away).unwrap();
    let out = call("freeze", &["a doubt"]);
    assert!(!out.status.success(), "{out:?}");
    assert!(body(&host.dir.join("other/head.json"))["frozen"].is_object());
    fs::rename(&away, &here).unwrap();
    assert!(body(&here.join("head.json"))["frozen"].is_null());
    assert!(call("advance", &[]).status.success());
    assert!(body(&here.join("head.json"))["frozen"].is_object());
}

/// Hosts with campaigns that hold one page of text each, on one channel with a head.
fn pages(hosts: &[&[&str]]) -> Fleet {
    let fleet = Fleet { host: Host::bare() };
    let dir = &fleet.host.dir;
    script(&dir.join("reads"), "test -s \"$TREE/PAGE.md\"");
    script(
        &dir.join("after"),
        "! grep -q wrong PAGE.md || { echo a wrong page; exit 1; }",
    );
    fleet.publish("sign", &[]);
    for (n, campaigns) in hosts.iter().enumerate() {
        let mut words = vec!["setup".to_owned(), fleet.host.path("channel.json")];
        for campaign in *campaigns {
            let place = dir.join(format!("text/{campaign}"));
            directory(&place).unwrap();
            let join = json!({"campaign": campaign, "kit": "page", "contract": "v1",
                "checks": {"reads": "reads"}, "after": "after", "tree": place.join("page")});
            fs::write(dir.join(format!("{campaign}.json")), join.to_string()).unwrap();
            words.push(fleet.host.path(&format!("{campaign}.json")));
        }
        let words: Vec<_> = words.iter().map(String::as_str).collect();
        fleet.on(n as u32 + 1, &words);
    }
    fleet
}

impl Fleet {
    fn ship_page(&self, text: &str, stages: &[&str]) -> Output {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let tree = self.host.dir.join(format!("page-{n}"));
        directory(&tree).unwrap();
        fs::write(tree.join("PAGE.md"), text).unwrap();
        self.host.mark(&tree);
        let words = ["page", "v1", tree.to_str().unwrap(), "reads"];
        self.call("ship", &[&words[..], stages].concat())
    }

    fn page(&self, campaign: &str) -> String {
        let path = self.host.dir.join(format!("text/{campaign}/page/PAGE.md"));
        fs::read_to_string(path).unwrap_or_else(|_| "absent".into())
    }

    /// Lets the trials of host N begin MINUTES earlier.
    fn age(&self, n: u32, minutes: i64) {
        change(
            &self.host.dir.join(format!("store-{n}/state.json")),
            |state| {
                for (_, trial) in state["trials"].as_object_mut().unwrap() {
                    trial["since"] = ago(minutes).into();
                }
            },
        );
    }
}

#[test]
fn a_page_of_text_goes_through_many_campaigns_by_its_lay_and_a_time_without_a_fault() {
    let fleet = pages(&[&["one", "two"], &["three"], &["four"]]);
    let all = || ["one", "two", "three", "four"].map(|campaign| fleet.page(campaign));
    let stages = ["--stages", "h1 / *", "--rest", "60"];
    let round = || {
        for n in 1..=3 {
            fleet.pass(n);
        }
    };
    assert!(fleet.ship_page("first", &stages).status.success());
    round();
    // A stage is a host, with every campaign on it.
    assert_eq!(all(), ["first", "first", "absent", "absent"]);
    let said = fleet.advance();
    assert!(
        said.contains("page release 1 waits at h1: h1: its files stand since"),
        "{said}"
    );
    assert!(
        said.contains("60 minutes without a fault are asked, and nothing counts its uses"),
        "{said}"
    );
    fleet.age(1, 61);
    // A fault in that time lets it begin anew.
    let record = fleet.host.dir.join("store-1/lays/two.page.json");
    let kept = fs::read(&record).unwrap();
    fs::write(&record, "{").unwrap();
    fleet.pass(1);
    fs::write(&record, kept).unwrap();
    fleet.pass(1);
    assert!(fleet.advance().contains("page release 1 waits at h1"));
    fleet.age(1, 61);
    fleet.pass(1);
    assert!(fleet.advance().contains("page release 1 goes on to *"));
    round();
    assert_eq!(all(), ["first", "first", "first", "first"]);
    for n in 1..=3 {
        fleet.age(n, 61);
    }
    round();
    assert!(fleet.advance().contains("page release 1 stands"));
    // A campaign that changed the page holds the stage. The release has no fault, so no other campaign loses it.
    let mine = fleet.host.dir.join("text/three/page/PAGE.md");
    fs::write(&mine, "mine").unwrap();
    let everyone = ["--urgent", "a rush", "--rest", "60"];
    assert!(fleet.ship_page("second", &everyone).status.success());
    round();
    let said = fleet.advance();
    assert!(
        said.contains("h2: its files wait: the campaign and this release both changed PAGE.md"),
        "{said}"
    );
    assert_eq!(all(), ["second", "second", "mine", "second"]);
    fs::write(&mine, "first").unwrap();
    // A page that a campaign's own test refuses is stopped for all of them.
    assert!(fleet
        .ship_page("wrong", &["--stages", "h3 / *", "--rest", "60"])
        .status
        .success());
    round();
    assert!(fleet
        .advance()
        .contains("page release 3 is stopped: h3: its files were not laid"));
    round();
    // The release ahead of it stays where it is. Its next try at the third campaign comes later.
    assert_eq!(all(), ["second", "second", "first", "second"]);
    // Where the publisher names no rest, it is an hour.
    assert!(fleet
        .ship_page("third", &["--stages", "h1 / *"])
        .status
        .success());
    round();
    fleet.age(1, 59);
    let said = fleet.pass(1);
    assert!(said.contains("60 minutes without a fault"), "{said}");
    assert!(fleet.advance().contains("waits at h1: h1: its files"));
    fleet.age(1, 61);
    fleet.pass(1);
    assert!(fleet.advance().contains("goes on to *"));
    // A store that does not know the word would refuse the whole head.
    let report = fleet.host.dir.join("channel/hosts/h2.json");
    change(&report, |report| {
        report.as_object_mut().unwrap().remove("frozen");
    });
    let out = fleet.ship_page("fourth", &stages);
    assert!(
        text(&out.stderr).contains("--rest: the store of h2 does not know it"),
        "{out:?}"
    );
}

/// One store in the channel does not know a rest, so a ship leaves the hour out, as an earlier publisher does. Rejects
/// a default that such a store would meet, and a trial that nothing ends once it is gone.
#[test]
fn a_release_on_trial_with_no_rest_gets_the_hour_once_every_store_knows_it() {
    let fleet = pages(&[&["one"], &["two"]]);
    let report = fleet.host.dir.join("channel/hosts/h2.json");
    let rest = || {
        let head = body(&fleet.host.dir.join("channel/head.json"));
        head["kits"]["page"]["staged"]["rest"].clone()
    };
    change(&report, |report| {
        report.as_object_mut().unwrap().remove("frozen");
    });
    let stages = ["--stages", "h1 / *"];
    let out = fleet.ship_page("first", &stages);
    assert!(out.status.success(), "{out:?}");
    fleet.pass(1);
    fleet.age(1, 900);
    assert!(fleet.pass(1).contains("its publisher named no --rest"));
    assert!(fleet.advance().contains("page release 1 waits at h1"));
    assert_eq!(rest(), Value::Null);
    // A report that does not read counts by the last whole one, and a host that was never read holds up no other.
    change(&report, |report| report["frozen"] = Value::Null);
    let whole = fs::read(&report).unwrap();
    fs::write(&report, "{").unwrap();
    fleet.advance();
    assert_eq!(rest(), Value::Null);
    fs::write(&report, whole).unwrap();
    fs::write(report.with_file_name("other.json"), "{").unwrap();
    fleet.advance();
    assert_eq!(rest(), 60);
    // The files have stood long enough already.
    fleet.pass(1);
    assert!(fleet.advance().contains("page release 1 goes on to *"));
    // The publisher's own word stays.
    let out = fleet.ship_page("second", &[&stages[..], &["--rest", "5"]].concat());
    assert!(out.status.success(), "{out:?}");
    fleet.advance();
    assert_eq!(rest(), 5);
}

#[test]
fn the_reports_that_a_publisher_reads_are_bounded_and_none_of_them_stops_the_hourly_head() {
    let fleet = Fleet::new();
    let head = fleet.host.dir.join("channel/head.json");
    let hosts = fleet.host.dir.join("channel/hosts");
    fleet.ship(2, "h1 / *");
    fleet.pass(1);
    fleet.work(1, 5);
    fleet.pass(1);
    // A report as long as its writer likes is named and not read.
    fs::File::create(hosts.join("long.json"))
        .unwrap()
        .set_len(3 << 30)
        .unwrap();
    let said = fleet.says();
    assert!(
        said.contains("hosts/long.json: a report has at most 256 KiB"),
        "{said}"
    );
    let said = fleet.advance();
    assert!(said.contains("release 2 goes on to *"), "{said}");
    assert!(
        said.contains("long: its report does not read: hosts/long.json"),
        "{said}"
    );
    fs::remove_file(hosts.join("long.json")).unwrap();
    for n in 0..2000 {
        fs::write(hosts.join(format!("many-{n}.json")), "{}").unwrap();
    }
    let serial = body(&head)["serial"].as_u64().unwrap();
    fs::remove_file(&head).unwrap();
    let said = fleet.advance();
    assert!(
        said.contains("waits at") && said.contains("more than 2000 objects under hosts/"),
        "{said}"
    );
    assert_eq!(body(&head)["serial"], serial + 1);
    assert!(fleet
        .says_with(1)
        .contains("more than 2000 objects under hosts/"));
    // A head near its end, and one behind it.
    for n in 0..2000 {
        fs::remove_file(hosts.join(format!("many-{n}.json"))).unwrap();
    }
    let mut now = body(&head);
    for (left, words) in [
        (13 * 60, "holds until"),
        (11 * 60 + 30, "ENDS IN 11 HOURS"),
        (-1, "ENDED at"),
    ] {
        now["at"] = ago(72 * 60 - left).into();
        now["expires"] = ago(-left).into();
        sign_head(&fleet.host, &now);
        let said = fleet.says();
        assert!(said.contains(words), "{words}: {said}");
        assert!(
            said.contains(&format!("has not run for {} hours", (72 * 60 - left) / 60)),
            "{said}"
        );
    }
}

#[test]
fn a_store_that_is_removed_says_so_and_holds_no_stage() {
    let fleet = Fleet::new();
    let out = fleet.on(5, &["remove"]);
    assert!(out.status.success(), "{out:?}");
    let said = fleet.says();
    assert!(said.contains("h5: its store was removed at "), "{said}");
    assert!(!said.contains("c5"), "{said}");
    fleet.ship(2, "*");
    for n in 1..=4 {
        fleet.pass(n);
        fleet.work(n, 5);
        fleet.pass(n);
    }
    assert!(fleet.advance().contains("release 2 stands"));
    let tree = fleet.host.dir.join("three");
    script(&tree.join("bin/tool"), "echo release three");
    let words = [
        "tool",
        "v1",
        tree.to_str().unwrap(),
        "says",
        "--stages",
        "h5 / *",
    ];
    let out = fleet.call("ship", &words);
    assert!(
        text(&out.stderr).contains("no host h5 has reported"),
        "{out:?}"
    );
    // The same host counts again behind its next setup.
    fleet.add(5, "channel.json");
    assert!(fleet.says().contains("c5 tool: runs release 2, the newest"));
    // A channel that does not answer keeps no store in its place.
    let (here, away) = (fleet.host.dir.join("channel"), fleet.host.dir.join("away"));
    fs::rename(&here, &away).unwrap();
    let out = fleet.on(5, &["remove"]);
    assert!(out.status.success(), "{out:?}");
    assert!(
        text(&out.stdout)
            .contains("its report stays in the channel, where `forget` takes it out: "),
        "{out:?}"
    );
    assert!(!fleet.host.dir.join("store-5").exists());
    fs::rename(&away, &here).unwrap();
}

#[test]
fn a_publisher_forgets_a_host_that_reports_no_more_until_it_reports_again() {
    let fleet = Fleet::new();
    let place = fleet.host.dir.join("channel/hosts/h5.json");
    let tree = fleet.host.made("rests", "echo release rests");
    let ship = || {
        let words = ["tool", "v1", &tree, "says", "--stages", "h1 / *"];
        fleet.call("ship", &[&words[..], &["--rest", "5"]].concat())
    };
    // The store of release 15 leaves this report where it was removed.
    change(&place, |report| {
        report.as_object_mut().unwrap().remove("frozen");
        report["removed"] = json!([]);
    });
    let out = ship();
    let why = "the store of h5 does not know it";
    assert!(text(&out.stderr).contains(why), "{out:?}");
    let refused = |words: &[&str], why: &str| {
        let before = fs::read(&place).unwrap();
        let out = fleet.call("forget", words);
        assert!(
            !out.status.success() && text(&out.stderr).contains(why),
            "{words:?}: {out:?}"
        );
        assert_eq!(fs::read(&place).unwrap(), before);
    };
    let word = ["h5", "its cloud is gone"];
    refused(&word, "h5 still reports, last at ");
    let at = |minutes: i64| change(&place, |report| report["at"] = ago(minutes).into());
    for minutes in [19, -5] {
        at(minutes);
        refused(&word, "h5 still reports, last at ");
    }
    at(21);
    refused(&["h5", " "], "it needs the reason");
    refused(&["h9", "gone"], "no host h9 has reported here");
    let latest = fleet.host.dir.join("channel/tool/latest.json");
    let before = fs::read(&latest).unwrap();
    refused(
        &["../tool/latest", "gone"],
        "no host ../tool/latest has reported here",
    );
    assert_eq!(fs::read(&latest).unwrap(), before);
    fleet.host.ok(&["key", &fleet.host.path("other")]);
    let (channel, other) = (fleet.host.path("channel.json"), fleet.host.path("other"));
    let words = ["forget", &channel, &other, "h5", "gone"];
    let out = fleet.host.command().args(words).output().unwrap();
    assert!(text(&out.stderr).contains("it is not the key"), "{out:?}");
    assert!(fleet.publish("forget", &word).contains("h5 is forgotten"));
    let names = fs::read_dir(place.parent().unwrap()).unwrap();
    let hidden = |entry: &fs::DirEntry| entry.file_name().to_string_lossy().starts_with('.');
    assert_eq!(names.map(Result::unwrap).filter(hidden).count(), 0);
    assert!(fleet.publish("forget", &word).contains("h5 is gone since "));
    let said = fleet.says();
    assert!(said.contains("h5: the publisher forgot it at "), "{said}");
    assert!(
        said.contains(": its cloud is gone") && !said.contains("c5 tool"),
        "{said}"
    );
    let out = ship();
    assert!(out.status.success(), "{out:?}");
    // The host is back.
    change(&fleet.host.dir.join("store-5/state.json"), |state| {
        state["reported"][0] = ago(11).into();
    });
    fleet.pass(5);
    assert!(fleet.says().contains("c5 tool: runs release 1"));
}

#[test]
fn a_report_that_arrives_while_its_host_is_forgotten_stays() {
    let host = Host::bare();
    let root = host.dir.join("s3");
    directory(root.join("made/channel/hosts")).unwrap();
    script(&host.dir.join("bin/aws"), AWS);
    change(&host.dir.join("channel.json"), |channel| {
        channel["source"] = "s3://made/channel".into()
    });
    let report = root.join("made/channel/hosts/h.json");
    fs::write(&report, json!({"host": "h", "at": ago(30)}).to_string()).unwrap();
    let forget = |race: &str| {
        let path = format!("{}:{}", host.path("bin"), std::env::var("PATH").unwrap());
        let (channel, key) = (host.path("channel.json"), host.path("key"));
        let mut command = host.command();
        command.env("PATH", path).env("MADE_S3", &root);
        command.env("MADE_HOLD", "none").env("MADE_RACE", race);
        command.args(["forget", &channel, &key, "h", "gone"]);
        command.output().unwrap()
    };
    let out = forget("h.json");
    assert!(
        text(&out.stderr).contains("h has reported meanwhile"),
        "{out:?}"
    );
    assert!(json_at(&report)["forgotten"].is_null());
    let out = forget("none");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(json_at(&report)["forgotten"], "gone");
}

/// The report that the publisher reads is a pipe, so its call stands between the read and the write until the test has
/// laid the next report.
#[test]
fn a_report_that_arrives_in_a_directory_while_its_host_is_forgotten_stays() {
    let host = Host::bare();
    let hosts = host.dir.join("channel/hosts");
    directory(&hosts).unwrap();
    let (report, next) = (hosts.join("h.json"), host.dir.join("next"));
    let pipe = Command::new("mkfifo").arg(&report).status().unwrap();
    assert!(pipe.success());
    fs::write(&next, json!({"host": "h", "at": ago(0)}).to_string()).unwrap();
    let (channel, key) = (host.path("channel.json"), host.path("key"));
    let mut call = host.command();
    call.args(["forget", &channel, &key, "h", "gone"]);
    let call = call.stderr(Stdio::piped()).spawn().unwrap();
    // The pipe opens for writing once the call reads it.
    let flags = rustix::fs::OFlags::NONBLOCK.bits() as i32;
    let mut stale = None;
    for _ in 0..2000 {
        let opened = fs::File::options()
            .write(true)
            .custom_flags(flags)
            .open(&report);
        stale = opened.ok();
        if stale.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let old = json!({"host": "h", "at": ago(30)}).to_string();
    let mut stale = stale.expect("the call reads the report");
    stale.write_all(old.as_bytes()).unwrap();
    fs::rename(&next, &report).unwrap();
    drop(stale);
    let out = call.wait_with_output().unwrap();
    let said = text(&out.stderr);
    assert!(said.contains("h has reported meanwhile"), "{out:?}");
    assert!(json_at(&report)["forgotten"].is_null());
    assert_eq!(fs::read_dir(&hosts).unwrap().count(), 1);
}

#[test]
fn a_withdrawn_release_leaves_its_signed_record_and_no_version_of_its_archive() {
    let host = Host::bare();
    let root = host.dir.join("s3");
    directory(&root).unwrap();
    script(&host.dir.join("bin/aws"), AWS);
    change(&host.dir.join("channel.json"), |channel| {
        channel["source"] = "s3://made/channel".into()
    });
    let call = |word: &str, key: &str, words: &[&str]| {
        let path = format!("{}:{}", host.path("bin"), std::env::var("PATH").unwrap());
        let mut command = host.command();
        command.env("PATH", path).env("MADE_S3", &root);
        command.env("MADE_HOLD", "none").env("MADE_RACE", "none");
        command.args([word, &host.path("channel.json"), &host.path(key)]);
        command.args(words).output().unwrap()
    };
    let ship = |n: u32| {
        let tree = host.made(&format!("tree-{n}"), &format!("echo release {n}"));
        call("ship", "key", &["tool", "v1", &tree, "says"])
    };
    let place = root.join("made/channel/tool");
    let record = |object: &str| body(&place.join(format!("{object}.json")));
    let archive = |n: u32| {
        let sum = record(&format!("releases/{n}"))["archive"].clone();
        format!("archives/{}.tar.zst", sum.as_str().unwrap())
    };
    let versions = |object: &str| {
        let all = fs::read_dir(root.join("versions/made/channel/tool").join(object));
        all.map_or(0, Iterator::count)
    };
    for n in [1, 2] {
        assert!(ship(n).status.success());
    }
    let (first, second) = (archive(1), archive(2));
    // A later upload of the same bytes, the mark of a deletion, and an object whose name only begins the same.
    let all = root.join("versions/made/channel/tool");
    fs::write(all.join(&first).join("v1"), "").unwrap();
    fs::write(all.join(&first).join("marker2"), "").unwrap();
    let longer = format!("{first}.kept");
    directory(all.join(&longer)).unwrap();
    fs::write(all.join(&longer).join("v0"), "").unwrap();
    let refused = |key: &str, words: &[&str], why: &str| {
        let out = call("withdraw", key, words);
        assert!(!out.status.success(), "{words:?}: {out:?}");
        assert!(text(&out.stderr).contains(why), "{words:?}: {out:?}");
        assert_eq!(versions(&first), 3);
    };
    refused("key", &["tool", "1", " "], "it needs the reason");
    refused("key", &["tool", "9", "why"], "tool has no release 9 here");
    refused("key", &["tool", "one", "why"], "RELEASE: ");
    host.ok(&["key", &host.path("other")]);
    refused("other", &["tool", "1", "why"], "it is not the key");
    // The reason is signed ahead of the deletion, so a call that S3 refuses is run again.
    fs::write(root.join("denied"), "").unwrap();
    refused(
        "key",
        &["tool", "1", "it held a closed file"],
        "AccessDenied",
    );
    assert!(!record("releases/1")["withdrawn"].is_null());
    refused("other", &["tool", "1", "why"], "it is not the key");
    fs::rename(root.join("denied"), root.join("deaf")).unwrap();
    refused(
        "key",
        &["tool", "1", "why"],
        "3 versions of it are still there",
    );
    fs::remove_file(root.join("deaf")).unwrap();
    let out = call("withdraw", "key", &["tool", "1", "once more"]);
    let said = text(&out.stdout);
    assert!(
        said.contains("tool: release 1 is withdrawn") && !said.contains("take now"),
        "{out:?}"
    );
    assert_eq!(
        [&first, &second, &longer].map(|name| versions(name)),
        [0, 1, 1]
    );
    assert!(!place.join(&first).exists());
    assert_eq!(
        record("releases/1")["withdrawn"]["why"],
        "it held a closed file"
    );
    assert!(record("releases/2")["withdrawn"].is_null());
    assert!(record("latest")["withdrawn"].is_null());
    let out = call("withdraw", "key", &["tool", "2", "it too"]);
    assert!(
        text(&out.stdout).contains("It is what the hosts take now"),
        "{out:?}"
    );
    assert_eq!(record("latest")["withdrawn"]["why"], "it too");
    // The same tree again is a new release with an archive.
    let out = ship(2);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(archive(3), second);
    assert!(place.join(&second).exists() && record("latest")["release"]["generation"] == 3);
    // Another release can have the same archive. A host that waits for it gets the reason too.
    let tree = host.path("tree-2");
    let out = call("ship", "key", &["tool", "v2", &tree, "says"]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(archive(4), second);
    // Nothing is deleted while the record of one release cannot be fetched. One that another key signed is no host's.
    fs::write(root.join("away"), "releases/4.json").unwrap();
    let out = call("withdraw", "key", &["tool", "3", "both"]);
    assert!(
        text(&out.stderr).contains("Timeout") && place.join(&second).exists(),
        "{out:?}"
    );
    assert!(record("releases/3")["withdrawn"].is_null());
    fs::remove_file(root.join("away")).unwrap();
    fs::write(
        place.join("releases/1.json"),
        r#"{"body": "{}", "signature": "00"}"#,
    )
    .unwrap();
    let out = call("withdraw", "key", &["tool", "3", "both"]);
    let said = text(&out.stdout);
    assert!(
        said.contains("releases/1 is not signed by the publisher"),
        "{out:?}"
    );
    assert!(
        said.contains("Release 4 has the same archive and is withdrawn too"),
        "{out:?}"
    );
    for (object, why) in [
        ("releases/2", "it too"),
        ("releases/3", "both"),
        ("releases/4", "both"),
        ("latest", "both"),
    ] {
        assert_eq!(record(object)["withdrawn"]["why"], why, "{object}");
    }
    assert!(!place.join(&second).exists());
}

#[test]
fn a_host_keeps_a_withdrawn_release_and_goes_back_to_it_and_one_that_lacks_it_waits() {
    let fleet = Fleet::new();
    let archives = fleet.host.dir.join("channel/tool/archives");
    let count = || fs::read_dir(&archives).unwrap().count();
    let said = fleet.publish("withdraw", &["tool", "1", "it held a closed file"]);
    assert!(said.contains("It is what the hosts take now"), "{said}");
    assert_eq!(count(), 0);
    let fine = |n: u32, line: &str| {
        let said = fleet.pass(n);
        assert!(said.contains(line) && !said.contains("fault"), "{said}");
    };
    fine(1, "runs release 1, the newest");
    fleet.add(6, "channel.json");
    fine(6, "was withdrawn at ");
    fine(
        6,
        ": it held a closed file. This host does not have it, so it waits for a later one",
    );
    assert_eq!(fleet.work(6, 1), "own x");
    // The second call finds the head of before, as behind a ship that was cut off ahead of its last write.
    let head = fleet.host.dir.join("channel/head.json");
    let before = fs::read(&head).unwrap();
    fleet.ship(2, "h1 / *");
    let after = fs::read(&head).unwrap();
    for shown in [&after, &before] {
        fs::write(&head, shown).unwrap();
        let out = fleet.call("withdraw", &["tool", "2", "a doubt"]);
        assert!(
            text(&out.stderr).contains("release 2 is on trial with this archive"),
            "{out:?}"
        );
    }
    fs::write(&head, &after).unwrap();
    assert_eq!(count(), 1);
    fine(1, "runs release 2");
    fleet.publish("stop", &["tool", "a doubt"]);
    fine(1, "c1 tool: runs release ");
    assert_eq!(fleet.work(1, 1), "release 1 x");
    fleet.publish("withdraw", &["tool", "2", "a doubt"]);
    assert_eq!(count(), 0);
    fleet.advance();
    fleet.ship(4, "h1 / *");
    fine(1, "runs release 4");
    assert_eq!(fleet.work(1, 5), "release 4 x");
    fleet.pass(1);
    fleet.advance();
    fine(6, "runs release 4");
    assert_eq!(
        [fleet.work(5, 1), fleet.work(6, 1)],
        ["release 1 x", "release 4 x"]
    );
}

/// The campaign has the files alone behind a `leave`: each as it is, and no copy of the store's beside it.
#[test]
fn a_leave_puts_nothing_of_a_closed_file_back() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "a first text"), ("b", "a first text")]);
    whole.host.pass();
    let secret = ["a", "b"].map(|path| whole.at(path));
    fs::write(&secret[0], "a secret").unwrap();
    whole.close("a", 0o600);
    fs::write(&secret[1], "a secret").unwrap();
    whole.list("LEAD.md\nops/tick\n");
    let opened = watched(&secret);
    whole.host.top(&["leave", "whole", "camp"], 0);
    assert!(scanned() || !opened());
    assert_eq!([whole.read("a"), whole.read("b")], ["a secret", "a secret"]);
    assert_eq!([whole.mode("a"), whole.mode("b") & 0o600], [0o600, 0o600]);
    let mut find = Command::new("find");
    find.args([whole.host.dir.join("store"), whole.host.dir.join("state")]);
    let out = find.args(["-type", "f", "-size", "-20c", "-exec", "cat", "{}", "+"]);
    let left = text(&out.output().unwrap().stdout);
    assert!(
        !left.contains("a first text") && !left.contains("a secret"),
        "{left}"
    );
}

/// The wrapper runs `body` first. If `body` returns, the wrapper executes the original program with the caller's arguments.
fn wrapped(program: &Path, body: &str) {
    let real = program.with_file_name("real");
    fs::rename(program, &real).unwrap();
    let go = "exec \"$(dirname \"$(readlink -f \"$0\")\")/real\" \"$@\"";
    script(program, &format!("{body}\n{go}"));
}

const OLD: &str = "[ \"$1\" != version ] || { echo 0.1.0; exit; }";

fn headed() -> Host {
    let host = Host::new();
    host.ship("echo release 1 \"$@\"");
    ship_self(&host, |program| wrapped(program, OLD));
    let words = ["sign", &host.path("channel.json"), &host.path("key")];
    host.ok(&[&words[..], &["tool", "kit-store"]].concat());
    host.pass();
    host
}

fn add_everywhere(value: &mut Value) {
    if let Some(fields) = value.as_object_mut() {
        fields.values_mut().for_each(add_everywhere);
        fields.insert("later".into(), json!({"of": "tomorrow"}));
    }
}

#[test]
fn a_build_reads_each_file_that_a_later_build_wrote_with_a_new_field() {
    let host = headed();
    host.ship("echo release 2 \"$@\"");
    let head = host.dir.join("channel/head.json");
    let today = body(&head);
    let mut now = today.clone();
    for kit in ["tool", "kit-store"] {
        add_everywhere(&mut now["kits"][kit]);
    }
    now["later"] = 1.into();
    sign_head(&host, &now);
    let release = "channel/tool/releases/2.json";
    let mut parcel = body(&host.dir.join(release));
    add_everywhere(&mut parcel);
    sign_at(&host, release, &parcel);
    change(&host.dir.join("store/config.json"), |config| {
        config["later"] = 1.into();
        config["channel"]["later"] = 1.into();
    });
    let trial = json!({"kit": "tool", "release": 2, "verdict": "paused", "why": "a word of tomorrow", "later": 1});
    let state = host.dir.join("store/state.json");
    change(&state, |state| {
        state["later"] = 1.into();
        state["failed"] = json!({"a build": [ago(1), 1]});
        state["trials"] = json!({"made/tool": trial});
    });
    let said = host.pass();
    assert!(!said.contains("fault"), "{said}");
    assert_eq!(host.start(), "release 2 x", "{said}");
    assert!(json_at(&state)["failed"]["a build"].is_array());
    change(&host.dir.join("channel/hosts/made-host.json"), |report| {
        report["later"] = 1.into();
        report["trials"] = json!([trial]);
    });
    let words = ["advance", &host.path("channel.json"), &host.path("key")];
    let before = fs::read(&head).unwrap();
    let out = host.command().args(words).output().unwrap();
    let said = text(&out.stderr);
    assert!(
        !out.status.success() && said.contains("does not know its field `later`"),
        "{out:?}"
    );
    assert_eq!(fs::read(&head).unwrap(), before);
    sign_head(&host, &today);
    let said = host.ok(&words);
    assert!(said.contains("made-host: a word of tomorrow"), "{said}");
}

#[test]
fn a_head_that_needs_a_later_build_still_brings_the_store_its_next_program() {
    let host = headed();
    ship_self(&host, |program| File::append(program, b"next"));
    let mut now = body(&host.dir.join("channel/head.json"));
    now["needs"] = 2.into();
    now["kits"]["tool"] = json!({"form": "of tomorrow"});
    sign_head(&host, &now);
    let first = program(&host);
    let said = host.pass();
    let line = "made tool: runs release 1, the newest. The channel's head is for a later build of the store: it needs form 2, and this build reads 1";
    assert!(said.contains(line) && !said.contains("fault"), "{said}");
    assert_ne!(program(&host), first);
    assert_eq!(host.start(), "release 1 x");
    let (channel, key) = (host.path("channel.json"), host.path("key"));
    let words = ["freeze", &channel, &key, "a doubt"];
    let out = host.command().args(words).output().unwrap();
    assert!(
        text(&out.stderr).contains("does not know its field `needs`"),
        "{out:?}"
    );
}

#[test]
fn the_head_of_today_has_no_field_that_release_18_refuses() {
    let host = headed();
    let tree = host.made("two", "echo release two");
    let (channel, key) = (host.path("channel.json"), host.path("key"));
    let ship = || {
        let words = ["ship", &channel, &key, "tool", "v1", &tree, "says"];
        host.ok(&[&words[..], &["--rest", "5"]].concat());
    };
    ship();
    host.ok(&["stop", &channel, &key, "tool", "a doubt"]);
    ship();
    host.ok(&["freeze", &channel, &key, "a week"]);
    let head = body(&host.dir.join("channel/head.json"));
    let row = &head["kits"]["tool"];
    let fields = |value: &Value| {
        let names: Vec<_> = value.as_object().unwrap().keys().cloned().collect();
        names.join(" ")
    };
    assert_eq!(fields(&head), "at expires frozen kits serial source");
    assert_eq!(fields(&head["frozen"]), "at kits why");
    assert_eq!(fields(row), "back staged stands");
    assert_eq!(fields(&row["back"]), "at generation of why");
    assert_eq!(fields(&row["stands"]), "digest generation");
    assert_eq!(fields(&row["staged"]), "hosts release rest since then uses");
}

#[test]
fn a_setup_refuses_a_field_that_no_channel_file_has() {
    let host = Host::bare();
    change(&host.dir.join("channel.json"), |file| {
        file["leest"] = 7.into()
    });
    let said = host.top(&["setup", &host.path("channel.json")], 1);
    assert!(said.contains("unknown field leest"), "{said}");
    assert!(!host.dir.join("store").exists());
}

#[test]
fn a_new_host_keeps_the_program_of_its_setup_until_a_later_release_comes() {
    let host = Host::bare();
    let (channel, key) = (host.path("channel.json"), host.path("key"));
    let first = host.dir.join("store/bin/kit-store-first");
    let old = |mark: &'static [u8]| {
        ship_self(&host, |program| {
            File::append(program, mark);
            wrapped(program, OLD);
        });
    };
    old(b"one");
    host.ok(&["sign", &channel, &key, "kit-store"]);
    host.top(&["setup", &channel], 0);
    for _ in 0..2 {
        let said = host.pass();
        let version = host.ok(&["version"]);
        let line = format!(
            "runs the program that setup laid, version {version}. release 1 is an earlier build"
        );
        assert!(said.contains(&line) && !said.contains("fault"), "{said}");
        assert_eq!(program(&host), first);
    }
    old(b"two");
    host.pass();
    let said = host.ok(&["advance", &channel, &key]);
    let line = "made-host: this host runs the program that its setup laid, a later build";
    assert!(said.contains(line), "{said}");
    ship_self(&host, |program| File::append(program, b"three"));
    host.pass();
    let said = host.pass();
    assert!(
        said.contains("this-host kit-store: runs release 3, the newest"),
        "{said}"
    );
    assert_ne!(program(&host), first);
}

#[test]
fn a_setup_replaces_an_earlier_program_that_cannot_read_the_channels_head() {
    let host = Host::new();
    host.ship("echo release 1 \"$@\"");
    host.ok(&[
        "sign",
        &host.path("channel.json"),
        &host.path("key"),
        "tool",
    ]);
    let first = host.dir.join("store/bin/kit-store-first");
    let setup = |status: i32| host.top(&["setup", &host.path("channel.json")], status);
    let blind = host.path("blind");
    let fails = format!("[ \"$1\" != serial ] || [ ! -e {blind} ] || exit 1");
    wrapped(&first, &format!("{OLD}\n{fails}"));
    let stands = || fs::read(&first).unwrap();
    let earlier = stands();
    setup(0);
    assert!(stands() == earlier);
    fs::write(&blind, "").unwrap();
    let (here, away) = (host.dir.join("channel"), host.dir.join("away"));
    fs::rename(&here, &away).unwrap();
    setup(1);
    assert!(stands() == earlier);
    fs::rename(&away, &here).unwrap();
    setup(0);
    assert!(stands() == fs::read(PROGRAM).unwrap());
    assert_eq!(program(&host), first);
}

/// Rejects a call that ends at 1 for a fault of another join, one that ends at 0 for a fault of its own, and one that does
/// not say in its last line which of the two it was.
#[test]
fn a_setup_and_a_join_end_by_their_own_faults_and_say_so_in_the_last_line() {
    let whole = Whole::new();
    let host = &whole.host;
    whole.ship(&[("LEAD.md", "read this\n"), ("ops/tick", TICK)]);
    host.top(&["join", &host.path("whole.json")], 0);
    let last = |said: String| said.trim_end().lines().last().unwrap_or("").to_owned();
    let channel = host.path("channel.json");
    let setup = |files: &[&str], status: i32| {
        let files: Vec<_> = files.iter().map(|file| host.path(file)).collect();
        let files = files.iter().map(String::as_str);
        let words: Vec<_> = ["setup", channel.as_str()]
            .into_iter()
            .chain(files)
            .collect();
        host.top(&words, status)
    };
    let done = "done: the store stands, with whole/camp";
    assert_eq!(last(setup(&["whole.json"], 0)), done);
    assert_eq!(last(setup(&[], 0)), "done: the store stands");
    // Something of its own stands where the other join wants a link of the store, so each pass has a fault there.
    host.ship("echo release 1 \"$@\"");
    host.top(&["join", &host.path("made.json")], 0);
    fs::remove_file(host.dir.join("work/kit")).unwrap();
    fs::write(host.dir.join("work/kit"), "mine").unwrap();
    let said = host.pass();
    assert!(said.contains("expected a link"), "{said}");
    let said = setup(&["made.json"], 1);
    let failed = last(said.clone());
    assert!(
        failed.contains("expected a link") && !failed.starts_with("done: "),
        "{said}"
    );
    let said = setup(&["whole.json"], 0);
    assert_eq!(last(said.clone()), done, "{said}");
    let besides = said.lines().rev().nth(1).unwrap();
    assert!(
        besides.starts_with("not of this call: ") && besides.contains("made/tool"),
        "{said}"
    );
    // The channel does not answer, and that is a fault of the join that this call names.
    let (here, away) = (host.dir.join("channel"), host.dir.join("away"));
    fs::rename(&here, &away).unwrap();
    let said = host.top(&["join", &host.path("whole.json")], 1);
    // The store takes its own releases from the channel too, so a call that names no join fails by the same fault.
    let bare = setup(&[], 1);
    fs::rename(&away, &here).unwrap();
    let failed = last(said.clone());
    assert!(
        failed.starts_with("the store stands, with whole/camp, and this call FAILED: ")
            && failed.contains("whole/camp: "),
        "{said}"
    );
    let failed = last(bare.clone());
    assert!(
        failed.starts_with("the store stands, and this call FAILED: ")
            && failed.contains("channel for this-host/kit-store: "),
        "{bare}"
    );
}

/// A campaign has ended and taken its directory along. Rejects a store that tries to make a revision of the files that are
/// not there, and calls that a fault at each look.
#[test]
fn a_campaign_whose_directory_is_gone_makes_no_revision_and_no_fault() {
    let whole = Whole::new();
    let kit = whole.at("kit");
    directory(&kit).unwrap();
    let tree = kit.to_str().unwrap().into();
    whole.host.top(&["leave", "whole", "camp"], 0);
    whole.renew(&[("tree", tree), ("revise_after_minutes", 30.into())]);
    whole.ship(&[("LEAD.md", "read this\n"), ("ops/tick", TICK), ("a", "1")]);
    whole.host.pass();
    let away = whole.at("away");
    fs::rename(&kit, &away).unwrap();
    whole.look(false);
    let said = whole.look(true);
    assert!(!said.contains("own revision"), "{said}");
    assert!(!said.contains("fault since"), "{said}");
    // Where the directory stands with one file less, that is a revision.
    fs::remove_file(away.join("a")).unwrap();
    fs::rename(&away, &kit).unwrap();
    whole.look(false);
    let said = whole.look(true);
    assert!(said.contains("own revision 1"), "{said}");
}

#[test]
fn a_host_follows_a_change_of_the_key_with_a_field_of_a_later_build() {
    let host = headed();
    let new = host.ok(&["key", &host.path("next")]);
    let old = json_at(&host.dir.join("channel.json"))["key"].clone();
    let named = json!({"source": host.path("channel"), "old": old, "new": new, "later": 1});
    let old = old.as_str().unwrap();
    let place = host.dir.join(format!("channel/keys/{old}.json"));
    directory(place.parent().unwrap()).unwrap();
    let keys = [("old", "key"), ("new", "next")];
    fs::write(place, sealed(&host, &named.to_string(), &keys)).unwrap();
    host.top(&["pass"], 0);
    let config = json_at(&host.dir.join("store/config.json"));
    assert_eq!(config["channel"]["key"], new);
}

/// The campaign waits to lay a release until `go` exists in the host directory and writes patches under `notes/`.
fn driven() -> Whole {
    let whole = Whole::new();
    // At umask 077 the campaign's own files would count as closed.
    whole.close("LEAD.md", 0o644);
    let go = whole.host.path("go");
    let ready = format!("[ -e {go} ] || {{ echo the driver has given no word; exit 1; }}");
    whole.test("ready", &ready);
    whole.renew(&[("diff", whole.host.path("notes").into())]);
    whole
}

impl Whole {
    fn patch(&self, name: &str) -> String {
        let path = self.host.dir.join(format!("notes/whole.camp.{name}.patch"));
        fs::read_to_string(path).unwrap_or_else(|_| "absent".into())
    }

    fn ship_made(&self, tree: &str) -> String {
        let tree = self.host.dir.join(tree);
        script(&tree.join(".kit/checks/reads"), "test -s \"$TREE/LEAD.md\"");
        self.host.mark(&tree.join(".kit"));
        self.ship_tree(&tree, &[]);
        let latest = body(&self.host.dir.join("channel/camp/latest.json"));
        latest["release"]["digest"].as_str().unwrap().to_owned()
    }

    fn go(&self) -> String {
        fs::write(self.host.dir.join("go"), "").unwrap();
        let said = self.host.pass();
        fs::remove_file(self.host.dir.join("go")).unwrap();
        said
    }
}

#[test]
fn a_release_stopped_ahead_of_its_lay_is_laid_at_no_word_of_the_driver() {
    let whole = driven();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.publish(&["sign"]);
    let ship = |n: &str| whole.ship(&[lead, tick, ("a", n), ("b", "1")]);
    ship("1");
    assert!(whole.go().contains("camp holds release 1"));
    ship("2");
    assert!(whole.host.pass().contains("the driver has given no word"));
    whole.publish(&["stop", "camp", "2", "it holds a served page"]);
    let stopped = |said: &str| {
        assert!(
            said.contains("Release 2 was stopped at ")
                && said.contains(": it holds a served page")
                && !said.contains("no word")
                && said.contains("camp holds release 1"),
            "{said}"
        );
        assert_eq!(whole.read("a"), "1");
    };
    stopped(&whole.host.pass());
    stopped(&whole.go());
    let (here, away) = (whole.host.dir.join("channel"), whole.host.dir.join("away"));
    fs::rename(&here, &away).unwrap();
    stopped(&whole.go());
    fs::rename(&away, &here).unwrap();
    fs::write(whole.at("b"), "mine").unwrap();
    whole.host.top(&["revise", "whole", "camp"], 0);
    let said = whole.host.pass();
    assert!(
        said.contains("release 1 in this campaign's own revision 1"),
        "{said}"
    );
    assert_eq!([whole.read("a"), whole.read("b")], ["1", "mine"], "{said}");
    ship("3");
    let said = whole.go();
    assert_eq!([whole.read("a"), whole.read("b")], ["3", "mine"], "{said}");
}

/// Rejects a pass that takes a stop which it could not write for none.
#[test]
fn a_release_whose_stop_cannot_be_written_is_not_laid() {
    let whole = driven();
    // The release holds the campaign's own files and one more.
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.publish(&["sign"]);
    whole.ship(&[lead, tick, ("a", "1")]);
    assert!(whole.host.pass().contains("the driver has given no word"));
    whole.publish(&["stop", "camp", "a doubt"]);
    let checks = whole.host.dir.join("store/checks/whole/camp");
    fs::set_permissions(&checks, Permissions::from_mode(0o500)).unwrap();
    let said = whole.go();
    fs::set_permissions(&checks, Permissions::from_mode(0o700)).unwrap();
    assert_eq!(whole.read("a"), "absent", "{said}");
    assert!(
        said.contains("in stop of whole/camp: ")
            && said.contains("lays nothing new of the kit until the stop is kept"),
        "{said}"
    );
    let said = whole.go();
    assert!(!said.contains("fault"), "{said}");
    assert_eq!(whole.read("a"), "absent", "{said}");
}

/// The new program failed its first pass and waits for its next try when the stop comes.
#[test]
fn a_program_of_the_store_whose_stop_cannot_be_written_does_not_come_into_use() {
    let host = Host::new();
    let publish = |words: &[&str]| {
        let (channel, key) = (host.path("channel.json"), host.path("key"));
        host.ok(&[&[words[0], &channel, &key][..], &words[1..]].concat())
    };
    let pass = || host.pass();
    ship_self(&host, |p| File::append(p, b"one"));
    pass();
    publish(&["sign", "kit-store"]);
    let first = program(&host);
    ship_self(&host, |p| File::append(p, b"two"));
    pass();
    let second = program(&host);
    assert_ne!(second, first);
    let digest = second.ancestors().nth(2).unwrap().file_name().unwrap();
    let failed = json!({digest.to_str().unwrap(): [ago(0), 1]});
    fs::remove_file(host.dir.join("store/program")).unwrap();
    std::os::unix::fs::symlink(&first, host.dir.join("store/program")).unwrap();
    let state = host.dir.join("store/state.json");
    change(&state, |state| state["failed"] = failed.clone());
    pass();
    assert_eq!(program(&host), first);
    publish(&["stop", "kit-store", "a doubt"]);
    let checks = host.dir.join("store/checks/this-host/kit-store");
    fs::set_permissions(&checks, Permissions::from_mode(0o500)).unwrap();
    change(&state, |state| {
        for (_, failed) in state["failed"].as_object_mut().unwrap() {
            failed[0] = ago(60).into();
        }
    });
    let said = pass();
    fs::set_permissions(&checks, Permissions::from_mode(0o700)).unwrap();
    assert_eq!(program(&host), first, "{said}");
    assert!(said.contains("in stop of this-host/kit-store: "), "{said}");
}

/// The second release has the tree of the first and one more check. Rejects a base that is chosen by its digest.
#[test]
fn a_revision_behind_a_stop_is_one_of_the_release_that_is_laid_also_where_both_share_a_tree() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.publish(&["sign"]);
    let tree = whole.made(&[lead, tick, ("a", "1")]);
    let ship = |checks: &str| {
        whole.publish(&["ship", "camp", "v1", tree.to_str().unwrap(), checks]);
    };
    ship("reads");
    let said = whole.host.pass();
    assert!(said.contains("camp holds release 1"), "{said}");
    let record = whole.host.dir.join("store/lays/whole.camp.json");
    let before = fs::read(&record).unwrap();
    script(&whole.host.dir.join("more"), "exit 0");
    whole.renew(&[("checks", json!({"reads": null, "more": "more"}))]);
    ship("reads,more");
    whole.host.pass();
    // A kill behind the checks leaves the record of the first release.
    fs::write(&record, before).unwrap();
    whole.publish(&["stop", "camp", "a doubt"]);
    whole.host.pass();
    assert_eq!(json_at(&record)["generation"], 3000);
    fs::write(whole.at("a"), "mine").unwrap();
    whole.host.top(&["revise", "whole", "camp"], 0);
    let said = whole.host.pass();
    assert!(
        said.contains("release 1 in this campaign's own revision 1"),
        "{said}"
    );
    assert_eq!(json_at(&record)["generation"], 3001, "{said}");
}

#[test]
fn a_stop_lets_a_campaign_that_still_waits_have_the_release_that_stood() {
    let whole = driven();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    let ship = |n: &str| whole.ship(&[lead, tick, ("a", n)]);
    ship("1");
    assert!(whole.host.pass().contains("the driver has given no word"));
    whole.publish(&["sign", "camp"]);
    ship("2");
    whole.publish(&["stop", "camp", "a doubt"]);
    let said = whole.go();
    assert!(said.contains("camp holds release 1"), "{said}");
    assert_eq!(whole.read("a"), "1");
}

#[test]
fn the_cleanup_leaves_a_waiting_campaign_the_release_that_its_directory_holds() {
    let whole = driven();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    let ship = |n: &str| whole.ship(&[lead, tick, ("a", n), ("b", "1")]);
    whole.publish(&["sign"]);
    ship("1");
    whole.go();
    whole.host.config(0, 1);
    for n in ["2", "3", "4"] {
        ship(n);
        whole.host.pass();
    }
    whole.publish(&["stop", "camp", "4", "a doubt"]);
    whole.host.pass();
    fs::write(whole.at("b"), "mine").unwrap();
    whole.host.top(&["revise", "whole", "camp"], 0);
    whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("b")], ["1", "mine"]);
}

#[test]
fn a_stopped_release_stays_out_where_the_way_back_fails_its_checks_or_a_later_one_was_stopped_too()
{
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    for stood in [true, false] {
        let whole = driven();
        let ship = |n: &str| whole.ship(&[lead, tick, ("a", n)]);
        if !stood {
            whole.publish(&["sign"]);
        }
        ship("1");
        whole.go();
        if stood {
            whole.publish(&["sign", "camp"]);
        }
        ship("2");
        assert!(whole.host.pass().contains("the driver has given no word"));
        if stood {
            let own = whole.host.dir.join("store/checks/whole/camp/own/reads");
            script(&own, "echo no way back; exit 1");
        } else {
            whole.publish(&["stop", "camp", "2", "a doubt"]);
            ship("3");
        }
        let last = if stood { "2" } else { "3" };
        whole.publish(&["stop", "camp", last, "one more"]);
        for said in [whole.host.pass(), whole.go()] {
            assert!(said.contains("was stopped at"), "{said}");
            assert_eq!(whole.read("a"), "1", "{said}");
        }
    }
}

#[test]
fn a_release_stopped_ahead_of_its_checks_starts_no_job() {
    let fleet = Fleet { host: Host::bare() };
    fleet.add(1, "channel.json");
    fleet.publish("sign", &[]);
    script(&fleet.host.dir.join("says"), "exit 1");
    fleet.add(1, "channel.json");
    fleet.ship(1, "h1");
    assert!(fleet.pass(1).contains("release 1 failed once"));
    fleet.publish("stop", &["tool", "a doubt"]);
    script(&fleet.host.dir.join("says"), "exit 0");
    fleet.add(1, "channel.json");
    let said = fleet.pass(1);
    assert!(said.contains("Release 1 was stopped at"), "{said}");
    assert_eq!(fleet.work(1, 1), "own x");
}

#[test]
fn a_head_for_a_later_build_keeps_a_stop_and_lets_no_release_that_waits_be_laid() {
    let whole = driven();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.publish(&["sign"]);
    let ship = |n: &str| whole.ship(&[lead, tick, ("a", n), ("b", "1")]);
    let head = whole.host.dir.join("channel/head.json");
    let later = || {
        let mut now = body(&head);
        now["needs"] = 2.into();
        now["serial"] = (now["serial"].as_u64().unwrap() + 1).into();
        now["kits"]["camp"] = json!({"form": "of tomorrow"});
        sign_head(&whole.host, &now);
        now["serial"].clone()
    };
    ship("1");
    whole.go();
    ship("2");
    whole.host.pass();
    whole.publish(&["stop", "camp", "2", "it holds a served page"]);
    whole.host.pass();
    let stop = whole.host.dir.join("store/checks/whole/camp/stopped");
    let before = fs::read(&stop).unwrap();
    let today = body(&head);
    let last = later();
    let said = whole.go();
    let line = "The channel's head is for a later build of the store";
    assert!(
        said.contains(line) && !said.contains("fault since"),
        "{said}"
    );
    assert_eq!(
        (whole.read("a"), fs::read(&stop).unwrap()),
        ("1".into(), before)
    );
    // A head without a row of the kit lifts no stop either.
    let mut none = today.clone();
    none["serial"] = (last.as_u64().unwrap() + 1).into();
    none["kits"] = json!({});
    sign_head(&whole.host, &none);
    whole.go();
    assert!(stop.exists() && whole.read("a") == "1");
    // The same for a release that nobody stopped.
    let mut back = today;
    back["serial"] = (last.as_u64().unwrap() + 2).into();
    sign_head(&whole.host, &back);
    fs::write(whole.host.dir.join("key.head.plain"), "").unwrap();
    for file in fs::read_dir(&whole.host.dir).unwrap() {
        let path = file.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name.starts_with("key.head.") {
            fs::remove_file(path).unwrap();
        }
    }
    ship("3");
    let waits = "the driver has given no word";
    assert!(whole.host.pass().contains(waits));
    let trial = json_at(&whole.host.dir.join("store/state.json"))["trials"].clone();
    assert!(trial["whole/camp"].is_object(), "{trial}");
    let known = body(&head);
    later();
    let (here, away) = (whole.host.dir.join("channel"), whole.host.dir.join("away"));
    for offline in [false, true] {
        if offline {
            fs::rename(&here, &away).unwrap();
        }
        let said = whole.go();
        assert!(said.contains(line), "{said}");
        assert_eq!(whole.read("a"), "1", "{said}");
    }
    let needs = whole.host.dir.join("store/joins/needs");
    fs::write(&needs, "{").unwrap();
    whole.go();
    assert_eq!(whole.read("a"), "1");
    let state = json_at(&whole.host.dir.join("store/state.json"));
    assert!(state["trials"]["whole/camp"].is_object(), "{state}");
    fs::rename(&away, &here).unwrap();
    // A revision of the campaign goes on.
    fs::write(whole.at("b"), "mine").unwrap();
    let said = whole.host.top(&["revise", "whole", "camp"], 0);
    assert!(
        said.contains("own revision 1 has passed its checks"),
        "{said}"
    );
    let mut now = known;
    now["serial"] = 90.into();
    sign_head(&whole.host, &now);
    let said = whole.go();
    assert!(!said.contains(line) && !needs.exists(), "{said}");
    assert_eq!([whole.read("a"), whole.read("b")], ["3", "mine"], "{said}");
}

#[test]
fn a_file_of_a_stop_that_does_not_read_holds_each_release_back_until_a_head_reads() {
    for name in ["stopped", "back", "bases"] {
        let whole = driven();
        let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
        whole.publish(&["sign"]);
        let ship = |n: &str| whole.ship(&[lead, tick, ("a", n)]);
        ship("1");
        whole.go();
        ship("2");
        whole.host.pass();
        whole.publish(&["stop", "camp", "2", "a doubt"]);
        if name != "stopped" {
            whole.host.pass();
            ship("3");
        }
        assert!(name == "stopped" || whole.host.pass().contains("no word"));
        whole.host.pass();
        let file = whole
            .host
            .dir
            .join(format!("store/checks/whole/camp/{name}"));
        let kept = fs::read(&file).ok();
        fs::write(&file, "{").unwrap();
        let (here, away) = (whole.host.dir.join("channel"), whole.host.dir.join("away"));
        fs::rename(&here, &away).unwrap();
        let said = whole.go();
        assert_eq!(whole.read("a"), "1", "{name}: {said}");
        assert!(said.contains(&format!("camp/{name}: ")), "{name}: {said}");
        fs::rename(&away, &here).unwrap();
        // No row of the head says what `bases` held.
        match kept.filter(|_| name == "bases") {
            Some(kept) => fs::write(&file, kept).unwrap(),
            None if name == "bases" => fs::remove_file(&file).unwrap(),
            None => {}
        }
        let said = whole.go();
        assert!(!said.contains("fault since"), "{name}: {said}");
        let now = if name == "stopped" { "1" } else { "3" };
        assert_eq!(whole.read("a"), now, "{name}: {said}");
    }
}

#[test]
fn a_freeze_without_the_channel_changes_no_copy_of_a_head_with_a_field_of_a_later_build() {
    let host = headed();
    let own = fs::read_dir(&host.dir).unwrap().map(|e| e.unwrap().path());
    let own = own.into_iter().find(|path| {
        let name = path.file_name().unwrap().to_string_lossy();
        name.starts_with("key.head.")
    });
    let own = own.unwrap();
    change(&own, |head| head["later"] = 1.into());
    let before = fs::read(&own).unwrap();
    fs::rename(host.dir.join("channel"), host.dir.join("away")).unwrap();
    let (channel, key) = (host.path("channel.json"), host.path("key"));
    for words in [
        vec!["freeze", &channel, &key, "a doubt"],
        vec!["lift", &channel, &key],
    ] {
        let out = host.command().args(&words).output().unwrap();
        let said = text(&out.stderr);
        assert!(said.contains("does not know its field `later`"), "{out:?}");
        assert_eq!(fs::read(&own).unwrap(), before);
    }
    fs::rename(host.dir.join("away"), host.dir.join("channel")).unwrap();
    let mut head = body(&host.dir.join("channel/head.json"));
    head["later"] = 1.into();
    sign_head(&host, &head);
    let said = host.ok(&["fleet", &channel]);
    assert!(said.contains("does not know its field `later`"), "{said}");
}

#[test]
fn a_release_that_a_stop_signs_again_keeps_each_field_of_a_later_build() {
    let host = Host::new();
    host.ship("echo release 1 \"$@\"");
    let first = "channel/tool/releases/1.json";
    let mut parcel = body(&host.dir.join(first));
    parcel["later"] = json!({"of": "tomorrow"});
    parcel["release"]["later"] = 2.into();
    sign_at(&host, first, &parcel);
    sign_at(&host, "channel/tool/latest.json", &parcel);
    let (channel, key) = (host.path("channel.json"), host.path("key"));
    host.ok(&["sign", &channel, &key, "tool"]);
    host.pass();
    host.ship("echo release 2 \"$@\"");
    host.pass();
    host.ok(&["stop", &channel, &key, "tool", "a doubt"]);
    let again = body(&host.dir.join("channel/tool/releases/3.json"));
    assert_eq!(again["later"], parcel["later"]);
    assert_eq!(again["release"]["later"], 2);
    let said = host.pass();
    assert_eq!(host.start(), "release 1 x", "{said}");
}

impl Whole {
    /// Changes the bytes of FILE in the store's copy of each tree that has HAVE, in PLACE.
    fn damage(&self, place: &str, have: &[(&str, &str)], file: &str) {
        let mut done = 0;
        for tree in fs::read_dir(self.host.dir.join("store/store/whole.camp").join(place)).unwrap()
        {
            let tree = tree.unwrap().path();
            let is = |(path, text): &(&str, &str)| {
                fs::read_to_string(tree.join(path)).is_ok_and(|now| now == *text)
            };
            if have.iter().all(is) {
                fs::set_permissions(tree.join(file), Permissions::from_mode(0o644)).unwrap();
                fs::write(tree.join(file), "damaged").unwrap();
                done += 1;
            }
        }
        assert_eq!(done, 1, "{place}: {have:?}");
    }
}

#[test]
fn a_revision_behind_a_stop_is_made_of_no_tree_that_changed_on_disk() {
    for places in [vec!["releases"], vec!["releases", "registry/camp"]] {
        let whole = driven();
        let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
        whole.publish(&["sign"]);
        let ship = |n: &str| whole.ship(&[lead, tick, ("a", n), ("b", "1"), ("c", "1")]);
        ship("1");
        whole.go();
        ship("2");
        whole.host.pass();
        whole.publish(&["stop", "camp", "2", "a doubt"]);
        // The way back fails its checks, so the stopped release stays the last one that passed them.
        let own = whole.host.dir.join("store/checks/whole/camp/own/reads");
        script(&own, "exit 1");
        whole.host.pass();
        fs::remove_file(&own).unwrap();
        fs::write(whole.at("b"), "mine").unwrap();
        for place in &places {
            whole.damage(place, &[("a", "1"), ("b", "1")], "c");
        }
        let status = i32::from(places.len() > 1);
        let said = whole.host.top(&["revise", "whole", "camp"], status);
        if status == 1 {
            assert!(said.contains("camp: no copy of the tree "), "{said}");
            continue;
        }
        let said = whole.host.pass();
        let now = ["b", "c"].map(|path| whole.read(path));
        assert_eq!(now, ["mine", "1"], "{said}");
    }
}

#[test]
fn a_stop_carries_no_byte_that_changed_on_disk_into_the_way_back() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    let ship = |n: &str| whole.ship(&[lead, tick, ("a", n), ("b", "1"), ("c", "1")]);
    ship("1");
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    ship("2");
    whole.host.pass();
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    whole.damage("releases", &[("a", "2"), ("b", "mine")], "c");
    whole.publish(&["stop", "camp", "a doubt"]);
    let said = whole.host.pass();
    let now = ["a", "b", "c"].map(|path| whole.read(path));
    assert_eq!(now, ["1", "mine", "1"], "{said}");
}

#[test]
fn a_tree_of_the_store_that_changed_on_disk_counts_as_no_change_of_the_campaign() {
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    let first = [lead, tick, ("a", "1"), ("b", "1"), ("c", "1")];
    // The revision in use, and the one that the release names.
    for (a, c) in [("own", "1"), ("1", "2")] {
        let whole = Whole::new();
        whole.ship(&first);
        whole.host.pass();
        fs::write(whole.at("b"), "mine").unwrap();
        let named = whole.revise();
        fs::write(whole.at("a"), "own").unwrap();
        whole.revise();
        whole.damage("releases", &[("a", a), ("b", "mine")], "c");
        let next = [lead, tick, ("a", "1"), ("b", "mine"), ("c", c), ("d", "2")];
        whole.ship_on(&next, &[&named]);
        let said = whole.host.pass();
        let now = ["a", "b", "c", "d"].map(|path| whole.read(path));
        assert_eq!(now, ["own", "mine", c, "2"], "{said}");
    }
    // One that a channel gets late.
    let whole = Whole::new();
    whole.ship(&first);
    whole.host.pass();
    fs::write(whole.at("b"), "mine").unwrap();
    let (here, away) = (whole.host.dir.join("channel"), whole.host.dir.join("away"));
    fs::rename(&here, &away).unwrap();
    whole.host.top(&["revise", "whole", "camp"], 1);
    let revision = whole.revision();
    whole.damage("releases", &[("b", "mine")], "c");
    fs::rename(&away, &here).unwrap();
    whole.host.pass();
    let sent = here.join(format!("revisions/made-host.whole.camp/{revision}.tar.zst"));
    let mut tar = Command::new("tar");
    let out = tar.args(["--zstd", "-xOf"]).arg(&sent).arg("./c").output();
    assert_eq!(text(&out.unwrap().stdout), "1");
}

#[test]
fn a_release_that_waited_is_laid_as_it_was_signed() {
    let whole = driven();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    let ship = |n: &str| whole.ship(&[lead, tick, ("a", n), ("c", "1")]);
    ship("1");
    whole.go();
    ship("2");
    whole.host.pass();
    whole.damage("releases", &[("a", "2")], "c");
    let said = whole.go();
    assert_eq!(
        ["a", "c"].map(|path| whole.read(path)),
        ["2", "1"],
        "{said}"
    );
}

#[test]
fn a_record_of_a_lay_that_does_not_read_lets_the_cleanup_remove_nothing_there() {
    let whole = driven();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    let ship = |n: &str| whole.ship(&[lead, tick, ("a", n)]);
    ship("1");
    whole.go();
    let digest = whole.revision();
    let record = whole.host.dir.join("store/lays/whole.camp.json");
    let kept = fs::read(&record).unwrap();
    for n in ["2", "3", "4"] {
        ship(n);
        whole.host.pass();
    }
    fs::write(&record, "{").unwrap();
    whole.host.config(0, 0);
    whole.host.pass();
    let said = whole.host.pass();
    let tree = whole
        .host
        .dir
        .join("store/store/whole.camp/releases")
        .join(digest);
    assert!(tree.is_dir(), "{said}");
    assert!(said.contains("it removes nothing of whole/camp"), "{said}");
    fs::write(&record, kept).unwrap();
    let said = whole.host.pass();
    assert!(tree.is_dir() && !said.contains("removes nothing"), "{said}");
}

#[test]
fn the_patch_of_a_release_that_waits_brings_the_laid_text_to_it() {
    let whole = driven();
    let made = |name: &str, files: &[(&str, &[u8])]| {
        for (path, text) in files {
            let path = whole.host.dir.join(name).join(path);
            directory(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
    };
    let (old, new) = (b"\x7fELF\0one".as_slice(), b"\x7fELF\0two".as_slice());
    let lead = b"read this\n".as_slice();
    made(
        "one",
        &[
            ("LEAD.md", lead),
            ("a page", b"1\n2\n3"),
            ("gone", b"1\n"),
            ("same", b"1\n"),
            ("bin/built", old),
        ],
    );
    script(&whole.host.dir.join("one/ops/tick"), TICK);
    let first = whole.ship_made("one");
    let said = whole.go();
    assert!(said.contains("camp holds release 1"), "{said}");
    assert!(!whole.host.dir.join("notes").exists());
    made(
        "two",
        &[
            ("LEAD.md", b"read two\n"),
            ("a page", b"1\n2\n4\n"),
            ("same", b"1\n"),
            ("new/page", b"new\n"),
            ("new/empty", b""),
            ("bin/built", new),
            (".kit/built.tsv", b"a row\n"),
        ],
    );
    script(&whole.host.dir.join("two/ops/tick"), "echo tick two");
    script(&whole.host.dir.join("two/ops/more"), "echo more");
    let second = whole.ship_made("two");
    let said = whole.host.pass();
    let at = whole.host.path("notes/whole.camp.release-2.patch");
    let words = format!("the driver has given no word. What it changes stands in {at}");
    assert!(said.contains(&words), "{said}");
    let patch = whole.patch("release-2");
    let (from, to) = (&first[..12], &second[..12]);
    let head = format!("# camp of whole: from release 1 ({from}) to release 2 ({to}), written ");
    assert!(patch.starts_with(&head), "{patch}");
    let sums = [old, new].map(|bytes| sum_of(std::str::from_utf8(bytes).unwrap()));
    let line = |line: String| assert!(patch.lines().any(|l| l == line), "{line}: {patch}");
    line(format!("# bin/built: from {} to {}", sums[0], sums[1]));
    line("# new/empty: new, an empty file".into());
    line("# ops/more: a program from this release on".into());
    line("# the store alone keeps .kit/built.tsv".into());
    line("+a row".into());
    assert!(!patch.contains("same") && !patch.contains('\0'), "{patch}");
    let mode = |path: &str| {
        let seen = fs::metadata(whole.host.dir.join(path)).unwrap();
        seen.permissions().mode() & 0o777
    };
    assert_eq!((mode("notes"), mode(&at)), (0o755, 0o644));
    let out = Command::new("patch")
        .args(["-p1", "-s", "-i", &at])
        .current_dir(whole.host.dir.join("one"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    for path in [
        "LEAD.md", "a page", "new/page", "ops/tick", "ops/more", "gone",
    ] {
        let [one, two] =
            ["one", "two"].map(|tree| fs::read(whole.host.dir.join(tree).join(path)).ok());
        assert_eq!(one, two, "{path}");
    }
    fs::write(&at, "read by the driver").unwrap();
    assert!(whole.host.pass().contains(&words));
    assert_eq!(whole.patch("release-2"), "read by the driver");
    let said = whole.go();
    assert!(said.contains("camp holds release 2"), "{said}");
    assert!(!said.contains("What it changes"), "{said}");
    assert_eq!(whole.patch("release-2"), "read by the driver");
}

/// A patch that was removed while its release waited is written again at the next pass, so each pass names a file that
/// stands. The wrong form hands the kept path on with no look at the file, and the patch reads absent.
#[test]
fn a_patch_that_was_removed_while_its_release_waited_is_written_again() {
    let whole = driven();
    let made = |name: &str, lead: &str| {
        let tree = whole.host.dir.join(name);
        directory(&tree).unwrap();
        fs::write(tree.join("LEAD.md"), lead).unwrap();
        script(&tree.join("ops/tick"), TICK);
        whole.ship_made(name)
    };
    let first = made("one", "read this\n");
    let said = whole.go();
    assert!(said.contains("camp holds release 1"), "{said}");
    let second = made("two", "read two\n");
    let at = whole.host.path("notes/whole.camp.release-2.patch");
    let words = format!("the driver has given no word. What it changes stands in {at}");
    let (from, to) = (&first[..12], &second[..12]);
    let head = format!("# camp of whole: from release 1 ({from}) to release 2 ({to}), written ");
    for pass in ["the first", "behind the removal"] {
        let said = whole.host.pass();
        assert!(said.contains(&words), "{pass}: {said}");
        let patch = whole.patch("release-2");
        assert!(patch.starts_with(&head), "{pass}: {patch}");
        fs::remove_file(&at).unwrap();
    }
}

/// The campaign's test behind a lay writes the notice: the number of the release and the patch, whole.
#[test]
fn a_notice_behind_a_lay_can_show_the_changed_words() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    let notes = whole.host.dir.join("notes");
    whole.test("ready", "echo \"${DIFF-none}\" > ../asked");
    let body = "echo \"$GENERATION ${DIFF-none}\" > ../notice; [ -z \"${DIFF-}\" ] || cat \"$DIFF\" >> ../notice";
    whole.test("after", body);
    whole.renew(&[("diff", whole.host.path("notes").into())]);
    let told = |name: &str| fs::read_to_string(whole.host.dir.join(name)).unwrap();
    let page = |word: &str| {
        let lines = (1..700).map(|n| format!("line {n}\n"));
        lines.collect::<String>().replace("line 350\n", word)
    };
    whole.ship(&[lead, tick, ("page", &page("the old words\n"))]);
    assert!(!whole.host.pass().contains("the patch of"));
    assert_eq!([told("notice"), told("asked")], ["1000 none\n", "none\n"]);
    assert!(!notes.exists());
    whole.ship(&[lead, tick, ("page", &page("the new words\n"))]);
    let said = whole.host.pass();
    assert!(said.contains("camp holds release 2"), "{said}");
    let at = whole.host.path("notes/whole.camp.release-2.patch");
    let notice = told("notice");
    assert!(notice.starts_with(&format!("2000 {at}\n")), "{notice}");
    assert_eq!(told("asked"), format!("{at}\n"));
    assert!(
        notice.contains("-the old words\n+the new words\n") && notice.lines().count() < 15,
        "{notice}"
    );
    // The campaign's own revision of that release changes nothing in its directory.
    fs::write(whole.at("LEAD.md"), "mine\n").unwrap();
    whole.revise();
    assert_eq!(fs::read_dir(&notes).unwrap().count(), 1);
    fs::remove_dir_all(&notes).unwrap();
    fs::write(&notes, "").unwrap();
    let revision = whole.revision();
    let next = [("LEAD.md", "mine\n"), tick, ("page", "3\n")];
    whole.ship_on(&next, &[&revision]);
    let said = whole.host.pass();
    assert!(
        said.contains("camp holds release 3") && said.contains("the patch of release 3: "),
        "{said}"
    );
    assert_eq!([told("notice"), whole.read("page")], ["3000 none\n", "3\n"]);
    assert!(!whole.host.pass().contains("the patch of"));
}

#[test]
fn a_patch_holds_no_text_that_the_campaign_closed_and_no_name_that_its_release_leaves_out() {
    let whole = driven();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.hand("early", "early 1");
    whole.ship(&[lead, tick, ("early", "early 1"), ("late", "late 1")]);
    whole.go();
    whole.closed_ahead(&[("early", 0o600)]);
    whole.close("late", 0o640);
    fs::write(whole.at("a-private-name"), "mine").unwrap();
    whole.ship(&[
        ("LEAD.md", "read two\n"),
        tick,
        ("early", "early 2"),
        ("late", "late 2"),
        ("a-private-name", "theirs"),
    ]);
    let said = whole.host.pass();
    assert!(said.contains("What it changes stands in"), "{said}");
    let patch = whole.patch("release-2");
    assert!(patch.contains("+read two"), "{patch}");
    for hidden in [
        "early 1",
        "early 2",
        "late 1",
        "late 2",
        "a-private-name",
        "theirs",
    ] {
        assert!(!patch.contains(hidden), "{hidden}: {patch}");
    }
    for name in ["early", "late"] {
        let line = format!("# {name}: closed by the campaign, so no text of it\n");
        assert!(patch.contains(&line), "{patch}");
    }
    assert!(patch.contains("# 1 more stand in the campaign"), "{patch}");
}

#[test]
fn a_release_that_waits_for_its_publisher_has_a_patch_against_the_campaigns_revision() {
    let whole = driven();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1\n"), ("b", "1\n")]);
    whole.go();
    fs::write(whole.at("a"), "mine\n").unwrap();
    fs::write(whole.host.dir.join("go"), "").unwrap();
    whole.revise();
    let notes = whole.host.dir.join("notes");
    fs::write(&notes, "").unwrap();
    whole.ship(&[lead, tick, ("a", "2\n"), ("b", "2\n")]);
    let said = whole.host.pass();
    assert!(said.contains("both changed a"), "{said}");
    assert!(said.contains("the patch of release 2: "), "{said}");
    fs::remove_file(notes).unwrap();
    for _ in 0..2 {
        let said = whole.host.pass();
        let at = whole.host.path("notes/whole.camp.release-2.patch");
        let words = format!("both changed a. What it changes stands in {at}");
        assert!(said.contains(&words) && !said.contains("fault"), "{said}");
    }
    let patch = whole.patch("release-2");
    assert!(patch.contains("from release 1 in this campaign's own revision 1 ("));
    assert!(
        patch.contains("-mine\n+2\n") && patch.contains("-1\n+2\n"),
        "{patch}"
    );
}

#[test]
fn a_release_whose_file_the_campaign_changed_too_waits_with_a_patch_and_the_laid_tree_stays() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    let ship = |n: &str| whole.ship(&[lead, tick, ("a", n), ("b", n)]);
    ship("1\n");
    whole.host.pass();
    whole.host.config(0, 0);
    fs::write(whole.at("a"), "mine\n").unwrap();
    for n in ["2\n", "3\n", "4\n"] {
        ship(n);
        let said = whole.host.pass();
        assert!(!said.contains("What it changes"), "{said}");
    }
    whole.renew(&[("diff", whole.host.path("notes").into())]);
    let said = whole.host.pass();
    assert!(
        said.contains("both changed a. It lapses at 20")
            && said.contains(". What it changes stands in"),
        "{said}"
    );
    let patch = whole.patch("release-4");
    assert!(
        patch.contains("from release 1 (") && patch.contains("-1\n+4\n"),
        "{patch}"
    );
}

#[test]
fn the_status_names_what_the_store_keeps_of_a_release() {
    let whole = driven();
    let words = "No lay takes what lies below .kit/";
    let ship = |files: &[(&str, &str)]| {
        let tree = whole.host.dir.join(format!("tree-{}", files.len()));
        for (path, text) in files {
            directory(tree.join(path).parent().unwrap()).unwrap();
            fs::write(tree.join(path), text).unwrap();
        }
        script(&tree.join("ops/tick"), TICK);
        whole.ship_tree(&tree, &[]);
    };
    script(&whole.host.dir.join("reads"), "test -s \"$TREE/LEAD.md\"");
    whole.renew(&[("checks", json!({"reads": "reads"}))]);
    let lead = ("LEAD.md", "read this\n");
    ship(&[lead, (".kit/as-stands", "whole\n")]);
    let said = whole.host.pass();
    assert!(
        said.contains("camp holds release 1") && !said.contains(words),
        "{said}"
    );
    ship(&[lead, (".kit/built.tsv", "a row"), ("a", "1")]);
    for said in [whole.host.pass(), whole.go()] {
        let line = format!("whole: the store alone keeps .kit/built.tsv of release 2. {words}");
        assert!(said.lines().any(|l| l == line), "{said}");
    }
    assert_eq!(whole.read(".kit/built.tsv"), "absent");
}

impl Whole {
    fn mode(&self, path: &str) -> u32 {
        self.at(path).metadata().unwrap().permissions().mode() & 0o7777
    }
}

#[test]
fn a_new_directory_is_open_to_every_login_and_a_standing_one_keeps_its_mode() {
    let whole = Whole::new();
    directory(whole.at("mine")).unwrap();
    whole.close("mine", 0o2755);
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[
        lead,
        tick,
        ("mine/page", "1"),
        ("mine/deep/page", "1"),
        ("text/deep/page", "1"),
    ]);
    // A setup by hand can run under a umask that closes everything.
    let words = ["-c", "umask 077; exec \"$@\"", "sh", PROGRAM, "--no-units"];
    let store = whole.host.path("store");
    let under = |more: &[&str]| {
        let mut command = Command::new("sh");
        command
            .args(words)
            .args(["--top", &store, "--host", "made-host"])
            .args(more);
        command
            .env("XDG_STATE_HOME", whole.host.dir.join("state"))
            .env("TMPDIR", &whole.host.dir);
        let out = command.output().unwrap();
        assert!(out.status.success(), "{out:?}");
    };
    under(&["pass"]);
    let modes = ["text", "text/deep", "mine/deep", "mine"].map(|path| whole.mode(path));
    // The group that a directory hands on goes to the new one in it.
    assert_eq!(modes, [0o755, 0o755, 0o2755, 0o2755]);
    assert_eq!(whole.mode("text/deep/page"), 0o644);
    // The directory that a join makes.
    let join = whole.host.dir.join("small.json");
    let small = json!({"campaign": "small", "kit": "camp", "contract": "v1", "checks": {"reads": null},
        "tree": whole.host.path("small")});
    fs::write(&join, small.to_string()).unwrap();
    under(&["join", join.to_str().unwrap()]);
    let top = whole
        .host
        .dir
        .join("small")
        .metadata()
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(top & 0o7777, 0o755);
}

/// Whether a program of this host opens each file that someone wrote, as a scanner for malware does. The cases that
/// watch a closed file cannot tell its open from the store's. The hosted checks have none, so the cases hold there.
fn scanned() -> bool {
    use rustix::fs::inotify;
    static SCANNED: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        let made = std::env::temp_dir().join(format!("kit-store-scanned-{}", std::process::id()));
        directory(&made).unwrap();
        let watch = inotify::init(inotify::CreateFlags::NONBLOCK).unwrap();
        // A scanner can open a file ahead of its watch, so one file alone can miss it.
        for name in 0..12 {
            let file = made.join(name.to_string());
            fs::write(&file, "a file").unwrap();
            inotify::add_watch(&watch, &file, inotify::WatchFlags::OPEN).unwrap();
        }
        let opened = (0..200).any(|_| {
            std::thread::sleep(Duration::from_millis(10));
            rustix::io::read(&watch, &mut [0; 1024][..]).is_ok()
        });
        fs::remove_dir_all(&made).unwrap();
        assert!(
            !opened || std::env::var_os("CI").is_none(),
            "a scanner opens each file, and the hosted checks need a host without one"
        );
        opened
    });
    *SCANNED
}

/// Tells whether one of these files was opened since the call.
fn watched(paths: &[PathBuf]) -> impl Fn() -> bool {
    use rustix::fs::inotify;
    let watch = inotify::init(inotify::CreateFlags::NONBLOCK).unwrap();
    for path in paths {
        inotify::add_watch(&watch, path, inotify::WatchFlags::OPEN).unwrap();
    }
    move || rustix::io::read(&watch, &mut [0; 1024][..]).is_ok()
}

impl Whole {
    /// Gives the join these paths as its list of open files.
    fn list(&self, open: &str) {
        fs::write(self.host.dir.join("open"), open).unwrap();
        self.renew(&[("open", "open".into())]);
    }

    /// The host's report in the channel, brought up to date.
    fn reported(&self) -> String {
        let state = self.host.dir.join("store/state.json");
        change(&state, |state| state["reported"][0] = ago(11).into());
        self.host.pass();
        fs::read_to_string(self.host.dir.join("channel/hosts/made-host.json")).unwrap()
    }
}

#[test]
fn a_release_with_a_file_off_the_campaigns_list_is_refused_with_no_name_and_nothing_opened() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    fs::write(whole.at("a-private-name"), "a secret").unwrap();
    fs::write(whole.at("another-name"), "a secret").unwrap();
    let opened = watched(&["a-private-name", "another-name"].map(|path| whole.at(path)));
    whole.publish(&["sign"]);
    whole.list("LEAD.md\nops/tick\n\na\n");
    whole.renew(&[("diff", whole.host.path("notes").into())]);
    // The campaign has no file `new`, so it comes in although the list lacks it.
    whole.ship(&[lead, tick, ("a", "1"), ("new", "1")]);
    let said = whole.host.pass();
    let holds = "camp holds release 1, under a list of 3 open files\n";
    assert!(said.contains(holds), "{said}");
    assert_eq!([whole.read("a"), whole.read("new")], ["1", "1"]);
    whole.ship(&[
        ("LEAD.md", "read two\n"),
        tick,
        ("a", "2"),
        ("new", "2"),
        ("a-private-name", "theirs"),
        ("another-name/page", "theirs"),
    ]);
    let said = whole.host.pass();
    let why = "2 of its files stand in the campaign and off its list of open files. The store opened none of them";
    assert!(said.contains(why), "{said}");
    let names = |said: &str| said.contains("a-private-name") || said.contains("another-name");
    let report = whole.reported();
    assert!(report.contains(why) && !names(&report), "{report}");
    let patch = whole.patch("release-2");
    assert!(
        patch.contains("# 2 more stand in the campaign") && !names(&patch),
        "{patch}"
    );
    assert!(!names(&said), "{said}");
    assert_eq!([whole.read("a"), whole.read("new")], ["1", "1"]);
    let said = whole.publish(&["advance"]);
    assert!(
        said.contains("release 2 is stopped: made-host: ") && said.contains(why) && !names(&said),
        "{said}"
    );
    assert!(scanned() || !opened());
    // A file that a lay brought is the release's own, and the list stays as it is.
    whole.ship(&[lead, tick, ("a", "3"), ("new", "3")]);
    let said = whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("new")], ["3", "3"], "{said}");
    fs::write(whole.at("new"), "mine").unwrap();
    let given = whole.made(&[lead, tick, ("a-private-name", "mine")]);
    let words = ["revise", "whole", "camp", given.to_str().unwrap()];
    let said = whole.host.top(&words, 1);
    assert!(
        said.contains("1 of its files stand") && !names(&said),
        "{said}"
    );
    // The tree can be the campaign's own directory, lie in it or hold it.
    let part = whole.at("part");
    directory(&part).unwrap();
    fs::rename(whole.at("another-name"), part.join("another-name-in-part")).unwrap();
    for tree in [whole.at(""), part, whole.host.path("").into()] {
        let words = ["revise", "whole", "camp", tree.to_str().unwrap()];
        let said = whole.host.top(&words, 1);
        let why = "of its files stand in the campaign and off its list";
        assert!(said.contains(why) && !names(&said), "{said}");
    }
    assert!(scanned() || !opened());
    whole.revise();
    let said = whole.host.pass();
    assert!(
        said.contains("changed by the campaign: new") || said.contains("own revision 1"),
        "{said}"
    );
    assert!(scanned() || !opened());
}

/// The first release held a file that the campaign closes later by its list. The next one is built without that file.
#[test]
fn a_file_that_leaves_the_list_stays_as_it_is_through_a_revision_the_next_release_and_a_stop() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[
        lead,
        tick,
        ("a", "1"),
        ("b", "1"),
        ("a-private-name", "old"),
    ]);
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    fs::write(whole.at("a-private-name"), "a draft").unwrap();
    whole.revise();
    fs::write(whole.at("a-private-name"), "a secret").unwrap();
    let look = || {
        let state = whole.host.dir.join("store/state.json");
        change(&state, |state| state["read_at"] = ago(20).into());
        whole.host.pass()
    };
    assert!(look().contains("changed by the campaign: a-private-name"));
    let opened = watched(&[whole.at("a-private-name")]);
    whole.list("LEAD.md\nops/tick\na\nb\n");
    let quiet = |said: &str| {
        assert!(!said.contains("a-private-name"), "{said}");
        assert_eq!(whole.read("a-private-name"), "a secret", "{said}");
        // The read of this line opens the file itself.
        opened();
    };
    let status = whole.host.ok(&["status", &whole.host.path("store")]);
    assert!(!status.contains("a-private-name"), "{status}");
    fs::write(whole.at("a"), "mine").unwrap();
    whole.revise();
    let said = whole.reported();
    assert!(scanned() || !opened());
    quiet(&said);
    whole.ship(&[lead, tick, ("a", "1"), ("b", "2")]);
    let said = whole.host.pass();
    assert!(scanned() || !opened());
    assert_eq!([whole.read("a"), whole.read("b")], ["mine", "2"], "{said}");
    quiet(&said);
    whole.publish(&["stop", "camp", "a doubt"]);
    let said = whole.host.pass();
    assert!(scanned() || !opened());
    assert_eq!([whole.read("a"), whole.read("b")], ["mine", "1"], "{said}");
    let line = "1 of the release's files stand off the list and stay unopened";
    assert!(said.contains(line), "{said}");
    quiet(&said);
    let said = look();
    assert!(scanned() || !opened());
    quiet(&said);
}

/// The file comes behind the lay's first look, by way of `ready`. In the second case the lay ends while it still makes its
/// copies. Rejects a way back that opens the file to see whose it is, and a word that names it.
#[test]
fn a_file_off_the_list_that_arrives_during_a_lay_is_neither_opened_nor_named() {
    for more in ["", "; touch B"] {
        let whole = Whole::new();
        let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
        whole.list("LEAD.md\nops/tick\n");
        whole.ship(&[lead, tick]);
        whole.host.pass();
        let secret = whole.host.dir.join("secret");
        fs::write(&secret, "theirs").unwrap();
        let opened = watched(&[secret]);
        whole.test("ready", &format!("mv ../secret a-private-name{more}"));
        whole.ship(&[
            ("LEAD.md", "read two\n"),
            tick,
            ("a-private-name", "theirs"),
            ("B/x", "2"),
        ]);
        let said = whole.host.pass();
        let named = said.contains("a-private-name") || said.contains("B/x");
        assert!(
            !named && said.contains("1 of its files stand"),
            "{more}: {said}"
        );
        assert!(whole.at("a-private-name").exists(), "{more}: {said}");
        assert_eq!(whole.read("LEAD.md"), "read this\n", "{more}: {said}");
        assert_eq!(whole.strays(), "", "{more}: {said}");
        let said = whole.host.pass();
        assert!(!said.contains("a-private-name"), "{more}: {said}");
        assert!(scanned() || !opened(), "{more}: {said}");
    }
}

/// The release has a file below that name. Rejects a refusal that names the link.
#[test]
fn a_link_off_the_list_in_the_place_of_a_directory_is_counted_and_not_named() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.list("LEAD.md\nops/tick\n");
    std::os::unix::fs::symlink("ops", whole.at("a-private-name")).unwrap();
    whole.ship(&[lead, tick, ("a-private-name/x", "1")]);
    let said = whole.host.pass();
    let counted = said.contains("1 of its files stand in the campaign and off its list");
    assert!(counted && !said.contains("a-private-name"), "{said}");
}

/// The given revision meets a change of the campaign, so its lay changes the record alone. Rejects a record that counts a
/// file of that revision as brought: the campaign makes one of that name later, and it is private.
#[test]
fn a_file_of_a_revision_that_was_never_laid_stays_off_the_list() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.list("LEAD.md\nops/tick\na\n");
    whole.renew(&[("revise_after_minutes", 30.into())]);
    whole.ship(&[lead, tick, ("a", "1")]);
    whole.host.pass();
    let given = whole.made(&[lead, tick, ("a", "given"), ("a-private-name", "given")]);
    let words = ["revise", "whole", "camp", given.to_str().unwrap()];
    fs::write(whole.at("a"), "mine").unwrap();
    whole.host.top(&words, 0);
    let said = whole.host.pass();
    assert!(
        said.contains("own revision 1") && !whole.at("a-private-name").exists(),
        "{said}"
    );
    fs::write(whole.at("a-private-name"), "a secret").unwrap();
    let opened = watched(&[whole.at("a-private-name")]);
    for aged in [false, true, false] {
        let said = whole.look(aged);
        assert!(!said.contains("a-private-name"), "{said}");
    }
    assert!(scanned() || !opened());
}

/// The first way back lacks what it needs for another file. Rejects one that takes the copy away ahead of its end, so
/// that the second opens the campaign's file to see whose it is.
#[test]
fn a_second_way_back_still_knows_a_file_that_the_lay_never_brought() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.list("LEAD.md\nops/tick\n");
    whole.ship(&[lead, tick]);
    whole.host.pass();
    let lays = whole.host.dir.join("store/lays");
    fs::write(whole.at("LEAD.md"), "read two\n").unwrap();
    fs::write(whole.at("a-private-name"), "theirs").unwrap();
    fs::write(whole.at(".a-private-name.kit-store-cut"), "theirs").unwrap();
    let opened = watched(&[whole.at("a-private-name")]);
    let journal = json!({"digest": "cut", "steps": [
        {"path": "LEAD.md", "from": [sum_of("read this\n"), false], "to": [sum_of("read two\n"), false], "mode": 0o644},
        {"path": "a-private-name", "from": null, "to": [sum_of("theirs"), false]},
    ]});
    fs::write(lays.join("whole.camp.journal"), journal.to_string()).unwrap();
    whole.ship(&[("LEAD.md", "read three\n"), tick]);
    let said = whole.host.pass();
    assert!(said.contains("the way back waits for LEAD.md"), "{said}");
    directory(lays.join("whole.camp.back")).unwrap();
    fs::write(lays.join("whole.camp.back/LEAD.md"), "read this\n").unwrap();
    change(&lays.join("whole.camp.json"), |held| {
        held["refusal"]["at"] = ago(120).into();
    });
    let said = whole.host.pass();
    assert_eq!(whole.read("LEAD.md"), "read three\n", "{said}");
    assert!(whole.at("a-private-name").exists(), "{said}");
    assert_eq!(whole.strays(), "", "{said}");
    assert!(scanned() || !opened(), "{said}");
}

/// The release has no more file `a`, and the campaign's own revision changed it. Rejects a store that goes on with its
/// refusal of before the new list.
#[test]
fn a_new_list_lets_a_refused_release_in_where_it_closes_the_file_of_the_conflict() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
    whole.host.pass();
    fs::write(whole.at("a"), "mine").unwrap();
    whole.revise();
    whole.ship(&[lead, tick, ("b", "2")]);
    for _ in 0..2 {
        let said = whole.host.pass();
        assert!(said.contains("both changed a"), "{said}");
    }
    whole.list("LEAD.md\nops/tick\nb\n");
    let said = whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("b")], ["mine", "2"], "{said}");
}

#[test]
fn a_list_of_open_files_with_a_line_that_names_no_file_of_a_release_is_refused() {
    let whole = Whole::new();
    let join = |text: &str| {
        fs::write(whole.host.dir.join("open"), text).unwrap();
        change(&whole.host.dir.join("whole.json"), |join| {
            join["open"] = "open".into()
        });
        whole.host.top(&["join", &whole.host.path("whole.json")], 1)
    };
    for line in ["../a", "/a", "./a", "a//b", "a/", "a/../b"] {
        let said = join(&format!("LEAD.md\n{line}\n"));
        assert!(said.contains("expected a path inside `tree`"), "{said}");
    }
    change(&whole.host.dir.join("whole.json"), |join| {
        join.as_object_mut().unwrap().remove("tree");
        join.as_object_mut().unwrap().remove("after");
    });
    assert!(join("LEAD.md\n").contains("need a `tree`"));
}

#[test]
fn a_file_that_the_campaign_closed_is_named_and_never_opened() {
    use rustix::fs::inotify;
    let whole = Whole::new();
    let tick = ("ops/tick", TICK);
    let lead = ("LEAD.md", "read this\n");
    whole.hand("early", "e");
    whole.ship(&[
        lead,
        tick,
        ("early", "e"),
        ("a", "1"),
        ("b", "1"),
        ("c", "1"),
    ]);
    let said = whole.host.pass();
    assert!(
        said.contains("camp holds release 1") && !said.contains("changed by"),
        "{said}"
    );
    whole.closed_ahead(&[("early", 0o600)]);
    let watch = inotify::init(inotify::CreateFlags::NONBLOCK).unwrap();
    for (path, mode) in [("a", 0o600), ("b", 0o000)] {
        fs::write(whole.at(path), "a secret").unwrap();
        inotify::add_watch(&watch, whole.at(path), inotify::WatchFlags::OPEN).unwrap();
        whole.close(path, mode);
    }
    let opened = || rustix::io::read(&watch, &mut [0; 1024][..]).is_ok();
    // The look of each ten minutes comes at once.
    let look = || {
        let state = whole.host.dir.join("store/state.json");
        change(&state, |state| state["read_at"] = ago(20).into());
        whole.host.pass()
    };
    let said = look();
    assert!(
        said.contains("with 2 changed by the campaign: a (closed), b (closed)"),
        "{said}"
    );
    assert!(scanned() || !opened());
    // They are in no copy for the publisher and in no revision, which holds the release's own files there.
    let copies = whole.host.dir.join("copies");
    let said = whole
        .host
        .top(&["changed", "whole", "camp", copies.to_str().unwrap()], 0);
    assert_eq!(said, "a\nb");
    assert!(!copies.join("a").exists() && !copies.join("b").exists());
    fs::write(whole.at("c"), "mine").unwrap();
    let revision = whole.revise();
    let made = whole
        .host
        .dir
        .join("store/store/whole.camp/releases")
        .join(revision);
    let made = ["a", "b", "c"].map(|path| fs::read_to_string(made.join(path)).unwrap());
    assert_eq!(made, ["1", "1", "mine"]);
    assert!(scanned() || !opened());
    // A release that leaves them as they were goes in, with the revision carried forward.
    whole.ship(&[
        lead,
        tick,
        ("early", "f"),
        ("a", "1"),
        ("b", "1"),
        ("c", "1"),
        ("d", "2"),
    ]);
    let said = whole.host.pass();
    assert!(
        said.contains("camp holds release 2 in this campaign's own revision 1"),
        "{said}"
    );
    assert_eq!(
        (whole.read("early"), whole.mode("early")),
        ("f".into(), 0o600)
    );
    assert!(scanned() || !opened());
    // One that changes such a file waits and names it.
    whole.ship(&[
        lead,
        tick,
        ("early", "f"),
        ("a", "3"),
        ("b", "1"),
        ("c", "1"),
        ("d", "2"),
    ]);
    let said = whole.host.pass();
    assert!(
        said.contains("this release both changed a (closed)"),
        "{said}"
    );
    assert!(scanned() || !opened());
    assert_eq!((whole.mode("a"), whole.mode("b")), (0o600, 0o000));
}

/// One pass in which the join's script WORD writes a secret into `a`, closes it, and ends with STATUS. The answer is
/// the host's status, and whether anyone opened the file behind that.
fn closed_meanwhile(whole: &Whole, word: &str, status: i32) -> (String, bool) {
    use rustix::fs::inotify;
    let [closed, go] = ["closed", "go"].map(|name| whole.host.path(&format!("{word}-{name}")));
    let body = format!(
        "echo a secret > a; chmod 600 a; : > {closed}; until [ -e {go} ]; do sleep 0.02; done; exit {status}"
    );
    script(
        &whole
            .host
            .dir
            .join(format!("store/checks/whole/camp/{word}")),
        &body,
    );
    let store = whole.host.path("store");
    let mut pass = whole.host.command().args(["pass", &store]).spawn().unwrap();
    while !Path::new(&closed).exists() {
        assert!(pass.try_wait().unwrap().is_none());
        std::thread::sleep(Duration::from_millis(5));
    }
    let watch = inotify::init(inotify::CreateFlags::NONBLOCK).unwrap();
    inotify::add_watch(&watch, whole.at("a"), inotify::WatchFlags::OPEN).unwrap();
    fs::write(&go, "").unwrap();
    assert!(pass.wait().unwrap().success());
    let opened = rustix::io::read(&watch, &mut [0; 1024][..]).is_ok();
    let said = whole.host.command().args(["status", &store]).output();
    (text(&said.unwrap().stdout), opened)
}

#[test]
fn a_file_that_the_campaign_closes_during_a_lay_is_not_opened_and_stays() {
    // `ready` runs between the lay's look and the copy that its way back needs, and `after` ahead of the way back.
    for (word, status, why) in [
        ("ready", 0, "a changed during the lay"),
        ("after", 3, "were not laid"),
    ] {
        let whole = Whole::new();
        let tick = ("ops/tick", TICK);
        whole.ship(&[("LEAD.md", "read this\n"), tick, ("a", "1")]);
        whole.host.pass();
        whole.test(word, "exit 0");
        whole.ship(&[("LEAD.md", "read two\n"), tick, ("a", "2")]);
        let (said, opened) = closed_meanwhile(&whole, word, status);
        assert!(said.contains(why), "{said}");
        assert!(scanned() || !opened, "{word}: {said}");
        assert_eq!(whole.read("LEAD.md"), "read this\n");
        assert_eq!(
            (whole.read("a"), whole.mode("a")),
            ("a secret\n".into(), 0o600)
        );
        assert_eq!(whole.strays(), "");
        let later = |held: &mut Value| held["refusal"]["at"] = ago(120).into();
        change(&whole.host.dir.join("store/lays/whole.camp.json"), later);
        assert!(whole.host.pass().contains("both changed a (closed)"));
    }
}

/// The file is large, so the campaign can close it while the lay's first look reads it. Rejects a lay that takes the mode
/// behind that look for the right to read a closed file.
#[test]
fn a_file_that_the_campaign_closes_during_the_first_look_is_not_read_for_the_way_back() {
    use rustix::fs::inotify;
    let whole = Whole::new();
    let (tick, large) = (("ops/tick", TICK), "0".repeat(48 << 20));
    whole.ship(&[("LEAD.md", "read this\n"), tick, ("a", &large)]);
    whole.host.pass();
    whole.ship(&[("LEAD.md", "read two\n"), tick, ("a", "2")]);
    let secret = whole.host.dir.join("secret");
    fs::write(&secret, "a secret").unwrap();
    fs::set_permissions(&secret, Permissions::from_mode(0o600)).unwrap();
    let watch = |path: &Path, what| {
        let watch = inotify::init(inotify::CreateFlags::empty()).unwrap();
        inotify::add_watch(&watch, path, what).unwrap();
        watch
    };
    let opened = watch(&whole.at("a"), inotify::WatchFlags::OPEN);
    let read = watch(&secret, inotify::WatchFlags::ACCESS);
    let store = whole.host.path("store");
    let mut pass = whole.host.command().args(["pass", &store]).spawn().unwrap();
    rustix::io::read(&opened, &mut [0; 1024][..]).unwrap();
    fs::rename(&secret, whole.at("a")).unwrap();
    assert!(pass.wait().unwrap().success());
    rustix::io::ioctl_fionbio(&read, true).unwrap();
    let read = rustix::io::read(&read, &mut [0; 1024][..]).is_ok();
    let said = whole.host.ok(&["status", &store]);
    assert!(said.contains("a changed during the lay"), "{said}");
    assert!(scanned() || !read, "the store read a closed file: {said}");
    assert_eq!(
        (whole.read("a"), whole.mode("a")),
        ("a secret".into(), 0o600)
    );
}

/// Two directories change places all the time, one with open files and one with closed ones of the same names. Rejects
/// a look that asks the name for its mode and then reads what the name leads to.
#[test]
fn a_closed_file_that_takes_the_place_of_an_open_one_ahead_of_the_open_is_not_read() {
    use rustix::fs::{renameat_with, RenameFlags, CWD};
    use std::sync::atomic::AtomicBool;
    let whole = Whole::new();
    let names: Vec<_> = (0..200).map(|n| format!("pages/{n}")).collect();
    let mut files = vec![("LEAD.md", "read this\n"), ("ops/tick", TICK)];
    files.extend(names.iter().map(|name| (name.as_str(), "1")));
    whole.ship(&files);
    whole.host.pass();
    let (pages, hidden) = (whole.at("pages"), whole.host.dir.join("hidden"));
    directory(&hidden).unwrap();
    for n in 0..200 {
        fs::write(hidden.join(n.to_string()), "a secret").unwrap();
        fs::set_permissions(hidden.join(n.to_string()), Permissions::from_mode(0o600)).unwrap();
    }
    let record = whole.host.dir.join("store/lays/whole.camp.json");
    let (done, sum) = (AtomicBool::new(false), sum_of("a secret"));
    let read = std::thread::scope(|scope| {
        let _end = Sets(&done);
        scope.spawn(|| {
            while !done.load(Ordering::Relaxed) {
                renameat_with(CWD, &pages, CWD, &hidden, RenameFlags::EXCHANGE).unwrap();
            }
        });
        (0..20).any(|n| {
            let copies = whole.host.path(&format!("copies-{n}"));
            let store = whole.host.path("store");
            let words = ["--top", &store, "changed", "whole", "camp", &copies];
            // A file can be closed between the look and its copy, and then the call ends with that word.
            whole.host.command().args(words).output().unwrap();
            let secret = ["-rqs", "a secret", &copies];
            fs::read_to_string(&record).unwrap().contains(&sum)
                || Command::new("grep")
                    .args(secret)
                    .status()
                    .unwrap()
                    .success()
        })
    });
    assert!(!read, "the store read a closed file");
}

#[test]
fn closed_files_alone_make_no_revision_by_themselves() {
    let whole = Whole::new();
    let file = whole.host.dir.join("whole.json");
    change(&file, |join| join["revise_after_minutes"] = 0.into());
    whole.host.top(&["join", &whole.host.path("whole.json")], 0);
    whole.ship(&[("LEAD.md", "read this\n"), ("ops/tick", TICK), ("a", "1")]);
    whole.host.pass();
    whole.close("a", 0o600);
    let state = whole.host.dir.join("store/state.json");
    let copied = whole.host.dir.join("store/tmp");
    for _ in 0..2 {
        change(&state, |state| state["read_at"] = ago(20).into());
        let said = whole.host.pass();
        assert!(
            said.contains("holds release 1, with 1 changed by the campaign: a (closed)"),
            "{said}"
        );
    }
    let all = Command::new("find")
        .arg(&copied)
        .args(["-name", "revision"])
        .output()
        .unwrap();
    assert_eq!(text(&all.stdout), "", "no pass copied the tree for it");
}

#[test]
fn a_repaired_join_clears_what_its_earlier_form_refused() {
    let whole = counted();
    let tick = ("ops/tick", TICK);
    whole.ship(&[("LEAD.md", "read this\n"), tick]);
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    let store = whole.host.path("store");
    let set = |word: &str, text: &str| {
        script(&whole.host.dir.join(word), text);
        let file = whole.host.dir.join("whole.json");
        change(&file, |join| join[word] = word.into());
    };
    let join = || whole.host.top(&["join", &whole.host.path("whole.json")], 0);
    // The fault is the join's own test behind the lay.
    let runs = whole.host.dir.join("runs");
    set(
        "after",
        &format!("echo ran >>{}; echo no such tool; exit 127", runs.display()),
    );
    join();
    let tree = whole.host.dir.join("two");
    script(&tree.join(".kit/checks/reads"), "exit 0");
    script(&tree.join("ops/tick"), TICK);
    fs::write(tree.join("LEAD.md"), "read two\n").unwrap();
    let ship = ["ship", "camp", "v1", tree.to_str().unwrap(), "reads"];
    whole.publish(&ship);
    assert!(whole
        .host
        .pass()
        .contains("failed its trial here: its files were not laid"));
    // The same join again is no repair, and its script does not run for it.
    let ran = fs::read_to_string(&runs).unwrap();
    join();
    assert_eq!(fs::read_to_string(&runs).unwrap(), ran);
    assert!(whole.host.pass().contains("failed its trial here"));
    assert_eq!(whole.read("LEAD.md"), "read this\n");
    set("after", "exit 0");
    let said = join();
    assert!(said.contains("camp holds release 2\n"), "{said}");
    assert!(
        said.contains("release 2 is on trial here: 0 of 5 uses"),
        "{said}"
    );
    // The publisher sees the trial go on and has nothing to ship.
    assert!(whole
        .publish(&["advance"])
        .contains("release 2 waits at made-host: made-host: 0 of 5"));
    assert!(whole
        .publish(&ship)
        .contains("release 2 already on trial at made-host"));
    // The same for one of the campaign's own checks, whose failures wait longer each time.
    change(&whole.host.dir.join("whole.json"), |join| {
        join["checks"] = json!({"reads": "strict"})
    });
    script(&whole.host.dir.join("strict"), "exit 9");
    join();
    fs::write(tree.join("LEAD.md"), "read three\n").unwrap();
    whole.publish(&ship);
    assert!(whole.host.pass().contains("release 3 failed once"));
    script(&whole.host.dir.join("strict"), "exit 0");
    assert!(join().contains("camp holds release 3\n"));
    // Behind the stop the publisher ships the same tree again under its next number.
    script(&whole.host.dir.join("strict"), "exit 9");
    join();
    fs::write(tree.join("LEAD.md"), "read four\n").unwrap();
    whole.publish(&ship);
    whole.host.pass();
    assert!(whole.publish(&["advance"]).contains("release 4 is stopped"));
    script(&whole.host.dir.join("strict"), "exit 0");
    assert!(join().contains("Release 4 was stopped at "));
    assert!(whole
        .publish(&ship)
        .contains("release 6 on trial at made-host"));
    assert!(whole.host.pass().contains("camp holds release 6\n"));
    assert!(Path::new(&store).exists());
}

/// Rejects a count of failures that goes on from the earlier form of a join.
#[test]
fn a_repaired_join_counts_its_failures_anew() {
    let whole = counted();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick]);
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    let strict = whole.host.dir.join("strict");
    script(&strict, "! grep -q two \"$TREE/LEAD.md\"");
    whole.renew(&[("checks", json!({"reads": "strict"}))]);
    whole.ship(&[("LEAD.md", "read two\n"), tick]);
    whole.host.pass();
    change(
        &whole.host.dir.join("store/joins/whole.camp.json"),
        |laid| laid["join"]["since"] = ago(180).into(),
    );
    let selection = "store/store/whole.camp/subscriptions/whole/camp/selection.json";
    change(&whole.host.dir.join(selection), |held| {
        held["failure"]["at"] = ago(120).into()
    });
    assert!(whole.host.pass().contains("release 2 failed 2 times"));
    // The first try under the repaired join is cut.
    let once = whole.host.path("once");
    script(
        &strict,
        &format!(
            "[ -e {once} ] || {{ : > {once}; read -r _ _ _ pass _ </proc/$PPID/stat; kill -9 $pass; exit 1; }}"
        ),
    );
    let file = whole.host.path("whole.json");
    let store = whole.host.path("store");
    let words = ["--top", &store, "--host", "made-host", "join", &file];
    let cut = whole.host.command().args(words).status().unwrap();
    assert_eq!(cut.signal(), Some(9));
    let said = whole.host.ok(&["status", &store]);
    assert!(said.contains("no end is on record (try 1)"), "{said}");
    let said = whole.host.pass();
    assert!(said.contains("camp holds release 2\n"), "{said}");
    // The same for a lay that failed.
    let after = |text: &str| {
        script(&whole.host.dir.join("after"), text);
        whole.host.top(&["join", &file], 0);
        whole.host.pass();
        let record = fs::read(whole.host.dir.join("store/lays/whole.camp.json")).unwrap();
        let held: Value = serde_json::from_slice(&record).unwrap();
        held["refusal"]["attempts"].clone()
    };
    after("exit 3");
    whole.ship(&[("LEAD.md", "read three\n"), tick]);
    whole.host.pass();
    assert_eq!(after("exit 4"), 1);
}

#[test]
fn a_joins_scripts_have_a_place_of_their_own_that_goes_behind_them() {
    let whole = counted();
    let file = whole.host.dir.join("whole.json");
    let places = whole.host.path("places");
    let note = format!(
        "[ -z \"$(ls -A \"$TMPDIR\")\" ] || exit 8; mktemp -d >> {places}; mktemp >> {places}"
    );
    script(&whole.host.dir.join("used"), &format!("{note}; echo 5"));
    for word in ["ready", "after"] {
        script(&whole.host.dir.join(word), &note);
        change(&file, |join| join[word] = word.into());
    }
    whole.host.top(&["join", &whole.host.path("whole.json")], 0);
    whole.publish(&["sign"]);
    whole.ship(&[("LEAD.md", "read this\n"), ("ops/tick", TICK)]);
    whole.host.pass();
    whole.ship(&[("LEAD.md", "read two\n"), ("ops/tick", TICK)]);
    let said = whole.host.pass();
    assert!(
        said.contains("passed its trial here: 5 of 5 uses"),
        "{said}"
    );
    let made = fs::read_to_string(&places).unwrap();
    assert_eq!(made.lines().count(), 8, "{made}");
    for place in made.lines() {
        assert!(place.contains("/store/tmp/work-"), "{place}");
        assert!(!Path::new(place).exists(), "{place}");
    }
}

/// A later release is held to what the last one brought, and not to what the campaign last revised.
/// Rejects a record that keeps the campaign's changes against the release ahead of the join.
#[test]
fn a_change_that_a_join_carried_is_held_against_the_release_that_it_joined() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    let all = |a: &str, b: &str| {
        whole.host.pass();
        assert_eq!([whole.read("a"), whole.read("b")], [a, b]);
    };
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
    whole.host.pass();
    fs::write(whole.at("a"), "2").unwrap();
    let first = whole.revise();
    // The campaign takes its change back. The publisher holds it still.
    fs::write(whole.at("a"), "1").unwrap();
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    whole.ship_on(&[lead, tick, ("a", "2"), ("b", "1")], &[&first]);
    all("1", "mine");
    whole.ship(&[("LEAD.md", "read three\n"), tick, ("a", "2"), ("b", "1")]);
    all("1", "mine");
    assert_eq!(whole.read("LEAD.md"), "read three\n");
}

#[test]
fn a_change_of_the_publisher_that_a_join_took_is_none_of_the_campaigns() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
    whole.host.pass();
    fs::write(whole.at("a"), "2").unwrap();
    let first = whole.revise();
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    whole.ship_on(&[lead, tick, ("a", "of release 2"), ("b", "1")], &[&first]);
    whole.host.pass();
    whole.ship(&[lead, tick, ("a", "of release 3"), ("b", "1")]);
    let said = whole.host.pass();
    assert_eq!(
        [whole.read("a"), whole.read("b")],
        ["of release 3", "mine"],
        "{said}"
    );
}

#[test]
fn a_release_that_waited_is_judged_anew_where_its_word_or_the_join_changes() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("SUMS", "1")]);
    whole.host.pass();
    fs::write(whole.at("a"), "2").unwrap();
    let first = whole.revise();
    fs::write(whole.at("a"), "3").unwrap();
    whole.revise();
    let tree = [lead, tick, ("a", "2"), ("SUMS", "1")];
    whole.ship(&tree);
    assert!(whole.host.pass().contains("and both changed a\n"));
    // The same tree again, whose publisher now names the revision that it holds.
    whole.ship_on(&tree, &[&first]);
    let said = whole.host.pass();
    assert!(
        said.contains("holds release 3 in this campaign's"),
        "{said}"
    );
    assert_eq!(whole.read("a"), "3");

    fs::write(whole.at("SUMS"), "of the campaign").unwrap();
    whole.revise();
    whole.ship(&[lead, tick, ("a", "2"), ("SUMS", "of release 4")]);
    assert!(whole.host.pass().contains("and both changed SUMS\n"));
    script(&whole.host.dir.join("renew"), "echo anew >SUMS");
    whole.renew(&[("renewed", json!(["SUMS"])), ("renew", "renew".into())]);
    whole.host.pass();
    assert_eq!(whole.read("SUMS"), "anew\n");
}

/// A campaign can repair a check of its kit. Rejects a join that reads the laid files alone.
#[test]
fn a_check_that_the_campaign_repaired_goes_along_or_stops_the_release() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("b", "1")]);
    whole.host.pass();
    let tree = whole.host.dir.join("repaired");
    script(
        &tree.join(".kit/checks/reads"),
        "grep -q read \"$TREE/LEAD.md\"",
    );
    script(&tree.join("ops/tick"), TICK);
    for (path, body) in [lead, ("b", "1")] {
        fs::write(tree.join(path), body).unwrap();
    }
    let words = ["revise", "whole", "camp", tree.to_str().unwrap()];
    whole.host.top(&words, 0);
    // The check of this release would pass the text. The campaign's own refuses it.
    whole.ship(&[("LEAD.md", "poor text\n"), tick, ("b", "2")]);
    whole.host.pass();
    assert_eq!(
        [whole.read("LEAD.md"), whole.read("b")],
        ["read this\n", "1"]
    );
    whole.ship(&[("LEAD.md", "read four\n"), tick, ("b", "3")]);
    whole.host.pass();
    assert_eq!(
        [whole.read("LEAD.md"), whole.read("b")],
        ["read four\n", "3"]
    );

    let other = whole.host.dir.join("other");
    script(&other.join(".kit/checks/reads"), "true");
    script(&other.join("ops/tick"), TICK);
    for (path, body) in [("LEAD.md", "read five\n"), ("b", "4")] {
        fs::write(other.join(path), body).unwrap();
    }
    whole.ship_tree(&other, &[]);
    let said = whole.host.pass();
    assert!(
        said.contains("and both changed .kit/checks/reads\n"),
        "{said}"
    );
}

#[test]
fn a_directory_that_a_file_arrived_in_keeps_its_permissions_and_its_own_directories() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick]);
    whole.host.pass();
    // A file system can list a directory in the order in which its entries came.
    for path in ["config/a-hollow", "config/deep", "config/z-hollow"] {
        directory(whole.at(path)).unwrap();
    }
    whole.close("config/deep", 0o755);
    whole.close("config", 0o755);
    // Behind the change a job writes into the directory that stood aside, and puts a file of its own in the
    // place of the new one.
    whole.test(
        "after",
        "for was in .config.kit-store-*-was; do echo late >$was/deep/late; done; echo theirs >new && mv new config; exit 3",
    );
    whole.ship(&[("LEAD.md", "read two\n"), tick, ("config", "2")]);
    let said = whole.host.pass();
    assert_eq!(whole.read("config"), "theirs\n", "{said}");
    assert!(!said.contains("closed directory"), "{said}");
    let strays = whole.strays();
    let was = strays.trim();
    assert!(was.ends_with("-was"), "{strays}");
    let mode = |path: &str| {
        let kind = Path::new(was).join(path).metadata();
        kind.unwrap().permissions().mode() & 0o7777
    };
    assert_eq!([mode(""), mode("deep")], [0o755, 0o755]);
    for hollow in ["a-hollow", "z-hollow"] {
        assert!(Path::new(was).join(hollow).is_dir(), "{said}");
    }
    assert!(Path::new(was).join("deep/late").is_file(), "{said}");
}

#[test]
fn a_name_that_a_closed_directory_kept_back_goes_later_and_holds_up_no_release() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick]);
    whole.host.pass();
    directory(whole.at("box/config/deep")).unwrap();
    whole.close("box/config", 0o515);
    // A job closes the directory that holds the one which stands aside.
    whole.test("after", "chmod 500 box");
    whole.ship(&[lead, tick, ("box/config", "2")]);
    let left = "A closed directory keeps what a lay could not remove: box/.config.kit-store-";
    let said = whole.host.pass();
    assert!(
        said.contains("camp holds release 2") && said.contains(left),
        "{said}"
    );
    let was = whole.strays();
    let mode = fs::metadata(was.trim()).unwrap().permissions().mode();
    assert_eq!((was.trim().ends_with("-was"), mode & 0o7777), (true, 0o515));
    whole.ship(&[("LEAD.md", "read three\n"), tick, ("box/config", "2")]);
    let said = whole.host.pass();
    assert!(
        said.contains("camp holds release 3") && said.contains(left),
        "{said}"
    );
    let row = whole
        .host
        .ok(&["status", "--json", &whole.host.path("store")]);
    let row: Value = serde_json::from_str(&row).unwrap();
    assert_eq!(
        row["directories"][0]["left"].as_array().unwrap().len(),
        1,
        "{row}"
    );
    let list = whole.host.dir.join("store/lays/whole.camp.left");
    let kept = fs::read(&list).unwrap();
    fs::write(&list, "{").unwrap();
    let row = whole
        .host
        .ok(&["status", "--json", &whole.host.path("store")]);
    let row: Value = serde_json::from_str(&row).unwrap();
    assert!(row["directories"][0]["left"].is_null(), "{row}");
    fs::write(&list, kept).unwrap();
    // `pass` must keep the name while the `-was` directory, or one inside it, has mode 000.
    whole.close("box", 0o705);
    let was = PathBuf::from(was.trim());
    let mode = |path: &Path, mode| fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
    mode(&was, 0o705);
    let inner = was.join("late");
    directory(&inner).unwrap();
    for closed in [&was, &inner] {
        mode(closed, 0);
        let said = whole.host.pass();
        mode(closed, 0o705);
        assert!(said.contains(left) && was.is_dir(), "{said}");
    }
    let (camp, away) = (whole.host.dir.join("camp"), whole.host.dir.join("away"));
    fs::rename(&camp, &away).unwrap();
    whole.host.top(&["pass"], 0);
    fs::rename(&away, &camp).unwrap();
    assert!(
        list.exists(),
        "a pass without the campaign's directory lost the names"
    );
    whole.close("box", 0o705);
    let said = whole.host.pass();
    assert!(!said.contains("closed directory"), "{said}");
    assert_eq!([whole.read("box/config"), whole.strays()], ["2", ""]);
}

#[test]
fn a_leave_names_what_a_closed_directory_keeps() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick]);
    whole.host.pass();
    directory(whole.at("box/config")).unwrap();
    whole.test("after", "chmod 500 box");
    whole.ship(&[lead, tick, ("box/config", "2")]);
    whole.host.pass();
    let said = whole.host.top(&["leave", "whole", "camp"], 0);
    assert!(
        said.contains("-was stays: its directory is closed"),
        "{said}"
    );
    assert!(!whole.host.dir.join("store/lays/whole.camp.left").exists());
    whole.close("box", 0o700);
}

#[test]
fn a_copy_that_the_way_back_could_not_remove_goes_later_and_holds_up_no_release() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick]);
    whole.host.pass();
    // The journal and the copy as a kill between that copy and its rename leaves them. A job has closed the
    // copy's directory since.
    let cut = |digest: &str| {
        let copy = format!("box/.new.kit-store-{}", &digest[..digest.len().min(12)]);
        fs::write(whole.at(&copy), "2").unwrap();
        let step = json!({"path": "box/new", "from": null, "to": ["0", false]});
        let cut = json!({"digest": digest, "steps": [step]});
        let journal = whole.host.dir.join("store/lays/whole.camp.journal");
        fs::write(journal, cut.to_string()).unwrap();
        whole.close("box", 0o505);
    };
    directory(whole.at("box")).unwrap();
    cut("cut");
    whole.ship(&[("LEAD.md", "read two\n"), tick]);
    let said = whole.host.pass();
    let left = "could not remove: box/.new.kit-store-cut";
    assert!(
        said.contains("camp holds release 2") && said.contains(left),
        "{said}"
    );
    whole.close("box", 0o705);
    whole.host.pass();
    assert_eq!(whole.strays(), "");
    // The copy of the very release that comes again.
    whole.ship(&[("LEAD.md", "read three\n"), tick, ("box/new", "2")]);
    let latest = body(&whole.host.dir.join("channel/camp/latest.json"));
    cut(latest["release"]["digest"].as_str().unwrap());
    let said = whole.host.pass();
    assert!(said.contains("release 3 were not laid"), "{said}");
    whole.close("box", 0o705);
    whole.test("after", "exit 0");
    let said = whole.host.pass();
    assert!(said.contains("camp holds release 3"), "{said}");
    assert_eq!([whole.read("box/new"), whole.strays()], ["2", ""]);
}

#[test]
fn a_name_too_long_for_its_staged_copy_holds_up_no_later_release() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick]);
    whole.host.pass();
    // The file's own name fits, and the name of its copy beside it does not.
    let long = "n".repeat(240);
    whole.ship(&[("LEAD.md", "read two\n"), tick, (&long, "2")]);
    let said = whole.host.pass();
    assert!(said.contains("release 2 were not laid"), "{said}");
    assert_eq!(whole.read("LEAD.md"), "read this\n");
    // The way back has ended, so the next release goes on.
    whole.ship(&[("LEAD.md", "read three\n"), tick]);
    let said = whole.host.pass();
    assert!(
        said.contains("camp holds release 3")
            && !said.contains("not laid")
            && !said.contains("closed directory"),
        "{said}"
    );
    assert_eq!(whole.strays(), "");
}

#[test]
fn a_link_in_the_place_of_the_campaigns_directory_leads_no_lay_out_of_it() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1")]);
    whole.host.pass();
    let outside = whole.host.dir.join("outside");
    directory(&outside).unwrap();
    for (path, body) in [lead, ("a", "1")] {
        fs::write(outside.join(path), body).unwrap();
    }
    script(&outside.join("ops/tick"), TICK);
    let (camp, moved) = (whole.host.path("camp"), whole.host.path("moved"));
    // `ready` runs between the lay's look and its first change.
    let swap = format!("mv {camp} {moved} && ln -s {} {camp}", outside.display());
    whole.test("ready", &swap);
    whole.ship(&[("LEAD.md", "read two\n"), tick, ("a", "2")]);
    let said = whole.host.pass();
    let read = |path: &str| fs::read_to_string(outside.join(path)).unwrap();
    assert_eq!([read("LEAD.md"), read("a")], ["read this\n", "1"], "{said}");
    let left = Command::new("find")
        .arg(&outside)
        .args(["-name", "*.kit-store-*"])
        .output();
    assert_eq!(text(&left.unwrap().stdout), "", "{said}");
}

/// The number of a revision follows the newest release that arrived, also one that was refused. Rejects a record that
/// takes the revision for one of that release.
#[test]
fn a_change_made_while_a_newer_release_is_refused_stays_through_the_next_one() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
    whole.host.pass();
    // The kit's own check refuses this one, so the campaign goes on with the first.
    whole.ship(&[("LEAD.md", ""), tick, ("a", "2"), ("b", "1")]);
    assert!(whole.host.pass().contains("release 2 failed once"));
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    fs::write(whole.at("a"), "mine too").unwrap();
    whole.revise();
    fs::write(whole.at("a"), "1").unwrap();
    whole.revise();
    whole.ship(&[("LEAD.md", "read three\n"), tick, ("a", "3"), ("b", "1")]);
    let said = whole.host.pass();
    let all = ["LEAD.md", "a", "b"].map(|path| whole.read(path));
    assert_eq!(all, ["read three\n", "3", "mine"], "{said}");
}

/// The campaign revises the tree in use twice while `ready` keeps the files of that tree back, and the first of the two
/// fails its checks. BEHIND runs between them. `ready` then lets the last one in.
fn revise_twice(whole: &Whole, last: &[(&str, &str)], behind: impl Fn()) {
    let revise = |files: &[(&str, &str)]| {
        let tree = whole.made(files);
        whole
            .host
            .top(&["revise", "whole", "camp", tree.to_str().unwrap()], 0)
    };
    let ready = whole.host.dir.join("store/checks/whole/camp/ready");
    let tick = ("ops/tick", TICK);
    revise(&[("LEAD.md", ""), tick]);
    assert!(whole.host.pass().contains("failed once"));
    behind();
    revise(last);
    script(&ready, "exit 0");
    whole.host.pass();
    for (path, body) in last.iter().filter(|file| file.0 != "ops/tick") {
        assert_eq!(whole.read(path), *body, "{path}");
    }
}

/// Rejects a note on a revision that takes the changes of a revision in use for the publisher's.
#[test]
fn a_revision_of_one_that_is_not_laid_keeps_the_changes_of_both() {
    // The second host comes from a build that lost the note of the revision in use.
    for lost in [false, true] {
        let whole = Whole::new();
        let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
        whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
        whole.host.pass();
        whole.test("ready", "exit 1");
        let first = whole.made(&[lead, tick, ("a", "mine"), ("b", "1")]);
        whole
            .host
            .top(&["revise", "whole", "camp", first.to_str().unwrap()], 0);
        assert_eq!(whole.read("a"), "1");
        let record = whole.host.dir.join("store/lays/whole.camp.json");
        revise_twice(&whole, &[lead, tick, ("a", "mine"), ("b", "mine")], || {
            if lost {
                change(&record, |held| held["used"] = Value::Null);
            }
        });
        whole.ship(&[lead, tick, ("a", "2"), ("b", "1")]);
        let said = whole.host.pass();
        assert!(said.contains("and both changed a\n"), "{said}");
        assert_eq!([whole.read("a"), whole.read("b")], ["mine", "mine"]);
    }
}

/// Rejects a record that takes what a joined release brought for the campaign's own.
#[test]
fn a_revision_of_a_joined_release_that_is_not_laid_takes_the_next_release() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1"), ("c", "1")]);
    whole.host.pass();
    fs::write(whole.at("a"), "mine").unwrap();
    whole.revise();
    whole.test("ready", "exit 1");
    whole.ship(&[lead, tick, ("a", "1"), ("b", "2"), ("c", "1")]);
    whole.host.pass();
    revise_twice(
        &whole,
        &[lead, tick, ("a", "mine"), ("b", "2"), ("c", "mine")],
        || (),
    );
    whole.ship(&[lead, tick, ("a", "1"), ("b", "3"), ("c", "1")]);
    let said = whole.host.pass();
    let all = ["a", "b", "c"].map(|path| whole.read(path));
    assert_eq!(all, ["mine", "3", "mine"], "{said}");
}

/// Such a record does not say which files were closed ahead of the kit, so none is here under any umask.
fn open_as_laid(whole: &Whole) {
    whole.close("LEAD.md", 0o644);
}

/// Makes the lay's record read as a build ahead of pull request 340 left it, with OWN as the campaign's changes.
fn as_an_earlier_build(whole: &Whole, own: &Value) {
    change(&whole.host.dir.join("store/lays/whole.camp.json"), |held| {
        for name in ["kit", "closed"] {
            held.as_object_mut().unwrap().remove(name);
        }
        held["own"] = own.clone();
    });
}

fn sum_of(text: &str) -> String {
    let digest = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, text.as_bytes());
    digest
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[test]
fn a_change_that_an_earlier_build_forgot_through_a_join_is_found_again() {
    // The release is the very revision that it names, or it has a change of its own beside it.
    for c in ["1", "2"] {
        let whole = Whole::new();
        open_as_laid(&whole);
        let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
        whole.ship(&[lead, tick, ("a", "1"), ("b", "1"), ("c", "1")]);
        whole.host.pass();
        fs::write(whole.at("a"), "2").unwrap();
        let first = whole.revise();
        fs::write(whole.at("a"), "1").unwrap();
        fs::write(whole.at("b"), "mine").unwrap();
        whole.revise();
        whole.ship_on(&[lead, tick, ("a", "2"), ("b", "1"), ("c", c)], &[&first]);
        whole.host.pass();
        // Such a build held the changes against the first release, where `a` is as it was.
        as_an_earlier_build(&whole, &json!({"b": [sum_of("1"), false]}));
        // No release goes in and no revision is made ahead of the channel's answer.
        let (here, away) = (whole.host.dir.join("channel"), whole.host.dir.join("away"));
        fs::rename(&here, &away).unwrap();
        fs::write(whole.at("b"), "mine again").unwrap();
        whole.host.top(&["revise", "whole", "camp"], 1);
        fs::rename(&away, &here).unwrap();
        // This host has the tree of a release that is the very revision which it names.
        if c == "1" {
            whole.publish(&["withdraw", "camp", "2", "a doubt"]);
        }
        whole.revise();
        whole.ship(&[
            ("LEAD.md", "read three\n"),
            tick,
            ("a", "2"),
            ("b", "1"),
            ("c", c),
        ]);
        let said = whole.host.pass();
        let all = ["LEAD.md", "a", "b", "c"].map(|path| whole.read(path));
        assert_eq!(all, ["read three\n", "1", "mine again", c], "{said}");
    }
}

#[test]
fn a_record_of_an_earlier_build_is_completed_from_no_tree_that_changed_on_disk() {
    let whole = Whole::new();
    open_as_laid(&whole);
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    let release = [lead, tick, ("a", "1"), ("b", "1"), ("c", "1")];
    whole.ship(&release);
    whole.host.pass();
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    as_an_earlier_build(&whole, &json!({"b": [sum_of("1"), false]}));
    whole.damage("releases", &[("b", "mine")], "c");
    let said = whole.host.pass();
    let record = json_at(&whole.host.dir.join("store/lays/whole.camp.json"));
    assert_eq!(record["own"], json!({"b": [sum_of("1"), false]}), "{said}");
}

#[test]
fn a_revision_of_an_earlier_build_under_a_refused_release_lets_the_next_one_wait() {
    let whole = Whole::new();
    open_as_laid(&whole);
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
    whole.host.pass();
    whole.ship(&[("LEAD.md", ""), tick, ("a", "2"), ("b", "1")]);
    whole.host.pass();
    fs::write(whole.at("b"), "mine").unwrap();
    let revision = whole.revise();
    as_an_earlier_build(&whole, &json!({}));
    let next = [("LEAD.md", "read three\n"), tick, ("a", "2"), ("b", "1")];
    whole.ship(&next);
    let said = whole.host.pass();
    assert!(
        said.contains("Release 3 waits") && said.contains("both changed LEAD.md, a, b"),
        "{said}"
    );
    assert_eq!(whole.read("b"), "mine");
    // Its publisher looks at them and names the revision.
    whole.ship_on(&[next[0], tick, ("a", "2"), ("b", "mine")], &[&revision]);
    whole.host.pass();
    let all = ["LEAD.md", "a", "b"].map(|path| whole.read(path));
    assert_eq!(all, ["read three\n", "2", "mine"]);
    // One that was made on its own release needs nobody.
    fs::write(whole.at("a"), "mine too").unwrap();
    whole.revise();
    as_an_earlier_build(&whole, &json!({"a": [sum_of("2"), false]}));
    whole.ship(&[("LEAD.md", "read five\n"), tick, ("a", "2"), ("b", "mine")]);
    let said = whole.host.pass();
    assert_eq!(
        [whole.read("LEAD.md"), whole.read("a")],
        ["read five\n", "mine too"],
        "{said}"
    );
}

/// Rejects a record that takes a refused release for a joined one where the cleanup has taken its tree.
#[test]
fn a_revision_of_an_earlier_build_waits_also_where_the_refused_release_is_cleaned_up() {
    let whole = Whole::new();
    open_as_laid(&whole);
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1")]);
    whole.host.pass();
    whole.ship(&[("LEAD.md", ""), tick, ("a", "1"), ("new", "2")]);
    whole.host.pass();
    fs::write(whole.at("a"), "mine").unwrap();
    whole.revise();
    whole.host.config(0, 0);
    whole.host.pass();
    let refused = body(&whole.host.dir.join("channel/camp/releases/2.json"));
    let refused = refused["release"]["digest"].as_str().unwrap();
    let store = whole.host.dir.join("store/store/whole.camp");
    for place in ["releases", "registry/camp"] {
        assert!(!store.join(place).join(refused).exists(), "{place}");
    }
    as_an_earlier_build(&whole, &json!({}));
    whole.ship(&[("LEAD.md", "read three\n"), tick, ("a", "1"), ("new", "2")]);
    let said = whole.host.pass();
    assert!(
        said.contains("Release 3 waits") && said.contains("both changed LEAD.md, a, new"),
        "{said}"
    );
    assert_eq!(whole.read("a"), "mine");
}

#[test]
fn a_joined_release_that_an_earlier_build_left_waiting_is_completed_behind_its_lay() {
    let whole = Whole::new();
    open_as_laid(&whole);
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
    whole.host.pass();
    fs::write(whole.at("a"), "2").unwrap();
    let first = whole.revise();
    fs::write(whole.at("a"), "1").unwrap();
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    whole.test("ready", "exit 1");
    whole.ship_on(
        &[("LEAD.md", "read two\n"), tick, ("a", "2"), ("b", "1")],
        &[&first],
    );
    assert!(whole.host.pass().contains("wait for a moment"));
    as_an_earlier_build(&whole, &json!({"b": [sum_of("1"), false]}));
    change(&whole.host.dir.join("store/lays/whole.camp.json"), |held| {
        held["next"] = Value::Null
    });
    // This build lays what the earlier one joined, and no note says what is the campaign's own in it.
    script(
        &whole.host.dir.join("store/checks/whole/camp/ready"),
        "exit 0",
    );
    fs::write(whole.host.dir.join("ready"), "#!/bin/sh\nexit 0\n").unwrap();
    whole.host.pass();
    assert_eq!(whole.read("LEAD.md"), "read two\n");
    whole.ship(&[("LEAD.md", "read three\n"), tick, ("a", "2"), ("b", "1")]);
    let said = whole.host.pass();
    let all = ["LEAD.md", "a", "b"].map(|path| whole.read(path));
    assert_eq!(all, ["read three\n", "1", "mine"], "{said}");
}

/// A writer of the channel lays an earlier signed release of the same tree under the number that the head names.
/// Rejects a host that knows a release by its digest alone.
#[test]
fn a_numbered_release_is_taken_under_the_number_that_the_head_names_alone() {
    let fleet = Fleet { host: Host::bare() };
    for text in ["echo release one", "echo release two", "echo release one"] {
        fleet.ship_text(&format!("#!/bin/sh\n{text}\n"), &[]);
    }
    fleet.publish("sign", &["tool"]);
    let releases = fleet.host.dir.join("channel/tool/releases");
    let third = fs::read(releases.join("3.json")).unwrap();
    let named = |n: u32| body(&releases.join(format!("{n}.json")))["release"]["digest"].clone();
    assert_eq!(named(1), named(3));
    fs::copy(releases.join("1.json"), releases.join("3.json")).unwrap();
    fleet.add(1, "channel.json");
    let said = fleet.pass(1);
    assert!(said.contains("releases/3 holds release 1"), "{said}");
    assert_eq!(fleet.work(1, 1), "own x");
    // The publisher numbers no release behind that one, and drops none of the checks of the third.
    let tree = fleet.host.dir.join("fourth");
    script(&tree.join("bin/tool"), "echo release four");
    let words = ["tool", "v1", tree.to_str().unwrap(), "says"];
    let out = fleet.call("ship", &words);
    assert!(
        text(&out.stderr).contains("releases/3 holds release 1"),
        "{out:?}"
    );
    fs::write(releases.join("3.json"), &third).unwrap();
    let mut other = body(&releases.join("3.json"));
    other["release"]["digest"] = named(2);
    sign_at(&fleet.host, "channel/tool/releases/3.json", &other);
    let said = fleet.pass(1);
    assert!(
        said.contains("the channel lacks release 3 as its head names it"),
        "{said}"
    );
    fs::write(releases.join("3.json"), third).unwrap();
    let said = fleet.pass(1);
    assert!(
        said.contains("c1 tool: runs release 3, the newest"),
        "{said}"
    );
}

#[test]
fn the_same_tree_again_names_its_kit_in_a_head_that_lacks_it() {
    let fleet = Fleet { host: Host::bare() };
    let ship = || fleet.ship_text("#!/bin/sh\necho release one\n", &[]);
    ship();
    // No call has named the kit to this head.
    fleet.publish("sign", &[]);
    fleet.add(1, "channel.json");
    assert!(fleet.pass(1).contains("no release has arrived yet"));
    assert!(ship().contains("release 1 already the newest"));
    let said = fleet.pass(1);
    assert!(
        said.contains("c1 tool: runs release 1, the newest"),
        "{said}"
    );
    let head = body(&fleet.host.dir.join("channel/head.json"));
    assert_eq!(head["serial"], 2);
    // Nothing is left to sign for the third call.
    ship();
    let head = body(&fleet.host.dir.join("channel/head.json"));
    assert_eq!(head["serial"], 2);
}

/// Two channels whose places differ in a slash and a dash, with one key.
#[test]
fn the_publisher_keeps_the_heads_of_two_like_named_channels_apart() {
    let host = Host::bare();
    let channel = |at: &str, name: &str| {
        directory(host.dir.join(at)).unwrap();
        let file = host.dir.join(format!("{name}.json"));
        fs::copy(host.dir.join("channel.json"), &file).unwrap();
        change(&file, |channel| channel["source"] = host.path(at).into());
        host.path(&format!("{name}.json"))
    };
    let (one, two) = (channel("b/kit-a", "one"), channel("b/kit/a", "two"));
    let key = host.path("key");
    let call = |word: &str, place: &str, more: &[&str]| {
        host.ok(&[&[word, place, &key][..], more].concat());
    };
    let serial = |at: &str| body(&host.dir.join(at).join("head.json"))["serial"].clone();
    for _ in 0..3 {
        call("sign", &one, &[]);
    }
    call("sign", &two, &[]);
    assert_eq!((serial("b/kit-a"), serial("b/kit/a")), (3.into(), 1.into()));
    call("freeze", &one, &["a doubt"]);
    call("advance", &two, &[]);
    assert_eq!((serial("b/kit-a"), serial("b/kit/a")), (4.into(), 1.into()));
    // The copy that an earlier build of the publisher left, under the name that both share.
    let copies = || {
        let all = fs::read_dir(&host.dir).unwrap();
        let all = all.map(|e| e.unwrap().path());
        all.filter(|p| p.to_string_lossy().contains("/key.head"))
    };
    let of_one = |path: &PathBuf| fs::read_to_string(path).unwrap().contains("/b/kit-a");
    let copy = fs::read(copies().find(of_one).unwrap()).unwrap();
    copies().for_each(|path| fs::remove_file(path).unwrap());
    let plain = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
    let earlier: String = host.path("b/kit-a").chars().map(plain).collect();
    fs::write(host.dir.join(format!("key.head{earlier}")), copy).unwrap();
    fs::remove_file(host.dir.join("b/kit-a/head.json")).unwrap();
    // It holds the serial and the freeze of the one, and says nothing to the other.
    call("advance", &one, &[]);
    assert_eq!(serial("b/kit-a"), 5);
    assert!(body(&host.dir.join("b/kit-a/head.json"))["frozen"].is_object());
    call("sign", &two, &[]);
    assert_eq!(serial("b/kit/a"), 2);
    assert!(body(&host.dir.join("b/kit/a/head.json"))["frozen"].is_null());
}

/// Two channels with one release on trial, where the second one refuses a write at the call that ends the trial.
#[test]
fn a_trial_that_ended_in_one_channel_ends_in_the_other_with_the_next_call() {
    let fleet = Fleet { host: Host::bare() };
    let host = &fleet.host;
    directory(host.dir.join("other")).unwrap();
    fs::copy(host.dir.join("channel.json"), host.dir.join("other.json")).unwrap();
    change(&host.dir.join("other.json"), |channel| {
        channel["source"] = host.path("other").into()
    });
    fleet.add(1, "channel.json");
    fleet.add(2, "other.json");
    let both = format!("{},{}", host.path("channel.json"), host.path("other.json"));
    let call = |word: &str, more: &[&str]| {
        let key = host.path("key");
        let words = [&[word, &both, &key][..], more].concat();
        let out = host.command().args(words).output().unwrap();
        (
            out.status.success(),
            text(&[out.stdout, out.stderr].concat()),
        )
    };
    let ship = |n: u32, more: &[&str]| {
        let tree = host.dir.join(format!("both-{n}"));
        script(&tree.join("bin/tool"), &format!("echo release {n}"));
        let words = ["tool", "v1", tree.to_str().unwrap(), "says"];
        let (done, said) = call("ship", &[&words[..], more].concat());
        assert!(done, "{said}");
    };
    let round = |jobs: u32| {
        for n in [1, 2] {
            fleet.pass(n);
            fleet.work(n, jobs);
            fleet.pass(n);
        }
    };
    let row = |at: &str| body(&host.dir.join(at).join("head.json"))["kits"]["tool"].clone();
    // The second channel takes no write of a release at the first call.
    let twice = || {
        let mode = |mode: u32| {
            for place in ["other/tool", "other/tool/releases"] {
                fs::set_permissions(host.dir.join(place), Permissions::from_mode(mode)).unwrap();
            }
        };
        mode(0o500);
        let (done, said) = call("advance", &[]);
        assert!(!done, "{said}");
        assert!(row("channel")["staged"].is_null() && row("other")["staged"].is_object());
        mode(0o700);
        // The hosts of the first channel say no more of the trial.
        round(0);
        let (done, said) = call("advance", &[]);
        assert!(done && row("other")["staged"].is_null(), "{said}");
    };
    ship(1, &[]);
    round(0);
    assert!(call("sign", &["tool"]).0);
    ship(2, &["--stages", "h1 / h2", "--uses", "1"]);
    round(1);
    assert!(call("advance", &[]).1.contains("goes on to h2"));
    round(1);
    twice();
    assert_eq!(row("other")["stands"]["generation"], 2);
    // The program of the first host is gone in use, so the release is stopped in both.
    ship(3, &["--stages", "h1 / h2", "--uses", "9"]);
    round(9);
    assert!(call("advance", &[]).1.contains("goes on to h2"));
    round(1);
    let uses = "store-1/store/c1.tool/subscriptions/c1/tool/uses.jsonl";
    let fell = json!({"at": ago(-1), "pid": 1, "program": "bin/tool", "fallback": "made"});
    File::append(&host.dir.join(uses), format!("{fell}\n").as_bytes());
    fleet.pass(1);
    twice();
    let back = row("other")["back"].clone();
    assert_eq!(back["of"], 3);
    assert!(back["why"]
        .as_str()
        .unwrap()
        .starts_with("h1: a start took"));
    // A later trial of the stopped tree in one channel alone is judged by its own hosts.
    let words = [
        "ship",
        &host.path("other.json"),
        &host.path("key"),
        "tool",
        "v1",
    ];
    let more = [
        &host.path("both-3"),
        "says",
        "--stages",
        "h2",
        "--uses",
        "1",
    ];
    host.ok(&[&words[..], &more].concat());
    let (_, said) = call("advance", &[]);
    assert!(row("other")["staged"].is_object(), "{said}");
}

/// Two kits in two buckets, where one of the channels has a release of the first kit on trial.
#[test]
fn an_advance_over_two_channels_reads_the_releases_of_the_kits_on_trial_alone() {
    let host = Host::bare();
    let root = host.dir.join("s3");
    directory(&root).unwrap();
    let calls = host.dir.join("calls");
    let count = format!("echo \"$@\" >>{}\n{AWS}", calls.display());
    script(&host.dir.join("bin/aws"), &count);
    for name in ["one", "two"] {
        let file = host.dir.join(format!("{name}.json"));
        fs::copy(host.dir.join("channel.json"), &file).unwrap();
        change(&file, |channel| {
            channel["source"] = format!("s3://made/{name}").into()
        });
    }
    let run = |words: &[&str]| {
        let path = format!("{}:{}", host.path("bin"), std::env::var("PATH").unwrap());
        let mut command = host.command();
        command.env("PATH", path).env("MADE_S3", &root);
        command.env("MADE_HOLD", "none").env("MADE_RACE", "none");
        let out = command.args(words).output().unwrap();
        assert!(out.status.success(), "{words:?}: {out:?}");
        text(&out.stdout)
    };
    let (two, key) = (host.path("two.json"), host.path("key"));
    let both = format!("{},{two}", host.path("one.json"));
    let [first, second] = ["first", "second"].map(|n| host.made(n, &format!("echo release {n}")));
    for kit in ["other", "tool"] {
        run(&["ship", &both, &key, kit, "v1", &first, "says"]);
    }
    run(&["sign", &both, &key, "other", "tool"]);
    run(&["ship", &two, &key, "tool", "v1", &second, "says"]);
    let read = || {
        fs::write(&calls, "").unwrap();
        let said = run(&["advance", &both, &key]);
        let calls = fs::read_to_string(&calls).unwrap();
        let words = calls.split_whitespace();
        let mut read: Vec<_> = (words.filter(|word| word.contains("/releases/")))
            .map(str::to_owned)
            .collect();
        read.sort();
        (said, read)
    };
    let (said, parcels) = read();
    assert!(said.contains("tool release 2 waits at *"), "{said}");
    let of_tool = [
        "one/tool/releases/1",
        "two/tool/releases/1",
        "two/tool/releases/2",
    ];
    assert_eq!(parcels, of_tool.map(|name| format!("{name}.json")));
    run(&["stop", &both, &key, "tool", "a doubt"]);
    assert_eq!(read().1, [""; 0]);
}

/// The last stage of a release in a bucket, whose call is killed at its write of the newest release.
#[test]
fn the_late_write_of_a_killed_last_stage_puts_no_older_release_back() {
    let host = Host::bare();
    let root = host.dir.join("s3");
    directory(&root).unwrap();
    script(&host.dir.join("bin/aws"), AWS);
    change(&host.dir.join("channel.json"), |channel| {
        channel["source"] = "s3://made/channel".into()
    });
    host.own("own");
    host.join_file("made", "v1", &json!({"says": "says"}));
    let (place, key, store) = (
        host.path("channel.json"),
        host.path("key"),
        host.path("store"),
    );
    let command = |words: &[&str], hold: &str, race: &str| {
        let path = format!("{}:{}", host.path("bin"), std::env::var("PATH").unwrap());
        let mut command = host.command();
        command.env("PATH", path).env("MADE_S3", &root);
        command.env("MADE_HOLD", hold).env("MADE_RACE", race);
        command.args(words);
        command
    };
    let run = |words: &[&str]| {
        let out = command(words, "none", "none").output().unwrap();
        assert!(out.status.success(), "{words:?}: {out:?}");
        text(&out.stdout)
    };
    let ship = |n: u32| {
        let tree = host.dir.join(format!("last-{n}"));
        script(&tree.join("bin/tool"), &format!("echo release {n}"));
        let words = [
            "ship",
            &place,
            &key,
            "tool",
            "v1",
            tree.to_str().unwrap(),
            "says",
        ];
        run(&[&words[..], &["--uses", "1"]].concat());
    };
    let used = |n: u32| {
        run(&["pass", &store]);
        assert_eq!(host.start(), format!("release {n}"));
        run(&["pass", &store]);
    };
    let object = |name: &str| body(&root.join("made/channel").join(name));
    let newest = || object("tool/latest.json")["release"]["generation"].clone();
    let made = host.path("made.json");
    run(&[
        "--no-units",
        "--top",
        &store,
        "--host",
        "h",
        "setup",
        &place,
        &made,
    ]);
    ship(1);
    run(&["sign", &place, &key, "tool"]);
    ship(2);
    used(2);
    let mut killed = command(&["advance", &place, &key], "latest.json", "none");
    let mut killed = killed.spawn().unwrap();
    let wait_for = |name: &str| {
        for _ in 0..1000 {
            if root.join(name).exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no {name}");
    };
    wait_for("held");
    killed.kill().unwrap();
    killed.wait().unwrap();
    assert!(run(&["advance", &place, &key]).contains("release 2 stands"));
    ship(3);
    used(3);
    // Another writer is ahead of this call, and the release stays on trial in the signed head.
    let serial = object("head.json")["serial"].clone();
    let raced = command(&["advance", &place, &key], "none", "latest.json").output();
    let raced = raced.unwrap();
    assert!(
        text(&raced.stderr).contains("another call changed the newest release meanwhile"),
        "{raced:?}"
    );
    let head = object("head.json");
    assert_eq!(head["serial"], serial);
    assert!(head["kits"]["tool"]["staged"].is_object());
    assert!(run(&["advance", &place, &key]).contains("release 3 stands"));
    assert_eq!(newest(), 3);
    fs::write(root.join("gate"), "").unwrap();
    wait_for("landed");
    assert_eq!(newest(), 3);
}

/// A pass is killed between the record of a freeze and the record of the head's serial.
#[test]
fn a_freeze_whose_pass_was_killed_ahead_of_the_serial_is_lifted_by_no_older_head() {
    let fleet = Fleet::new();
    let head = fleet.host.dir.join("channel/head.json");
    fleet.ship(2, "*");
    fleet.publish("stop", &["tool", "a doubt"]);
    fleet.publish("sign", &[]);
    fleet.pass(1);
    let seen = fleet.host.dir.join("store-1/joins/head");
    let earlier = fs::read(&seen).unwrap();
    // The next head would let every host take release 4.
    fleet.ship(4, "*");
    let open = fs::read(&head).unwrap();
    fleet.publish("freeze", &["a bad week"]);
    assert!(fleet.pass(1).contains("the channel is frozen since "));
    fs::write(&seen, &earlier).unwrap();
    fs::write(&head, open).unwrap();
    let said = fleet.pass(1);
    assert!(
        said.contains("shows its head 5, and this host has seen its head 6"),
        "{said}"
    );
    assert!(said.contains("the channel is frozen since "), "{said}");
    assert_eq!(fleet.work(1, 1), "release 1 x");
    // The lift counts on from the serial in the freeze.
    fleet.advance();
    fleet.publish("lift", &[]);
    assert!(!fleet.pass(1).contains("frozen"));
    assert_eq!(fs::read_to_string(&seen).unwrap(), "8");
    assert_eq!(fleet.work(1, 1), "release 4 x");
}

#[test]
fn a_host_where_the_record_of_a_join_does_not_read_holds_the_stage() {
    let fleet = pages(&[&["one", "two"], &["three"]]);
    let round = || {
        for n in [1, 2] {
            fleet.pass(n);
        }
    };
    let ship = |text: &str, stages: &str| {
        let out = fleet.ship_page(text, &["--stages", stages, "--rest", "60"]);
        assert!(out.status.success(), "{out:?}");
    };
    ship("first", "h1 / *");
    round();
    fleet.age(1, 61);
    let record = fleet.host.dir.join("store-1/joins/two.page.json");
    let kept = fs::read(&record).unwrap();
    fs::write(&record, "{").unwrap();
    fleet.pass(1);
    let said = fleet.advance();
    assert!(
        said.contains("waits at h1: h1: the record of a join does not read: "),
        "{said}"
    );
    fs::write(&record, &kept).unwrap();
    fleet.pass(1);
    assert!(fleet.advance().contains("page release 1 goes on to *"));
    // The same at the stage of every host, where no other campaign of the host has the kit.
    round();
    fleet.age(2, 61);
    fleet.pass(2);
    let last = fleet.host.dir.join("store-1/joins/one.page.json");
    let one = fs::read(&last).unwrap();
    fs::write(&last, "{").unwrap();
    fs::write(&record, "{").unwrap();
    fleet.pass(1);
    let said = fleet.advance();
    assert!(
        said.contains("h1: the record of a join does not read: "),
        "{said}"
    );
    // The host counts among those that need a stage.
    let out = fleet.ship_page("second", &[]);
    assert!(
        text(&out.stderr).contains("page runs on h1, h2. Name its stages"),
        "{out:?}"
    );
    // So does one that was never read whole.
    fs::remove_dir_all(fleet.host.dir.join("channel.json.reports")).unwrap();
    let out = fleet.ship_page("third", &[]);
    assert!(
        text(&out.stderr).contains("one where the record of a join does not read"),
        "{out:?}"
    );
    fs::write(&last, one).unwrap();
    fs::write(&record, kept).unwrap();
    round();
    assert!(fleet.advance().contains("page release 1 stands"));
}

/// A campaign whose own change a release holds. The campaign runs that release on trial, whose check can be cut.
fn trial_of_a_held_change() -> Whole {
    let whole = counted();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    whole.host.config(0, 0);
    fs::write(whole.at("a"), "mine").unwrap();
    let first = whole.revise();
    let tree = whole.host.dir.join("held-change");
    let [gate, held] = ["gate", "held"].map(|name| whole.host.path(name));
    script(
        &tree.join(".kit/checks/reads"),
        &format!("[ ! -e {gate} ] || {{ while [ -e {gate} ]; do : >{held}; sleep 0.01; done; rm {held}; exit 1; }}"),
    );
    script(&tree.join("ops/tick"), TICK);
    for (path, body) in [lead, ("a", "mine"), ("b", "2")] {
        fs::write(tree.join(path), body).unwrap();
    }
    whole.ship_tree(&tree, &[&first]);
    whole
}

/// Rejects a pass that drops the tree to go back to while the record of the join does not read.
#[test]
fn one_pass_with_an_unread_join_loses_neither_the_way_back_nor_a_failed_trial() {
    let whole = trial_of_a_held_change();
    assert!(whole.host.pass().contains("camp holds release 2\n"));
    fs::write(whole.at("ops/state/failed"), "").unwrap();
    assert!(whole.host.pass().contains("failed its trial here"));
    fs::remove_file(whole.at("ops/state/failed")).unwrap();
    let file = "store/joins/whole.camp.json";
    let record = whole.host.dir.join(file);
    let kept = fs::read(&record).unwrap();
    fs::write(&record, "{").unwrap();
    whole.host.top(&["pass"], 0);
    fs::write(&record, kept).unwrap();
    dangling(&whole.host, file, || {
        whole.host.top(&["pass"], 0);
    });
    assert!(whole.host.pass().contains("failed its trial here"));
    assert!(whole
        .publish(&["advance"])
        .contains("release 2 is stopped: made-host: "));
    let said = whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("b")], ["mine", "1"], "{said}");
}

#[test]
fn a_pass_killed_in_the_checks_of_a_trial_keeps_the_tree_to_go_back_to() {
    let whole = trial_of_a_held_change();
    assert!(cut(&whole.host));
    assert!(whole.host.pass().contains("camp holds release 2\n"));
    whole.publish(&["stop", "camp", "a doubt"]);
    let said = whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("b")], ["mine", "1"], "{said}");
}

/// Rejects a stop that compares the campaign's files with the release alone, which lacks what the join carried.
#[test]
fn a_stop_keeps_a_change_that_the_campaign_took_back_during_the_trial() {
    let whole = counted();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1"), ("c", "1")]);
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    whole.host.config(0, 0);
    fs::write(whole.at("a"), "mine").unwrap();
    whole.revise();
    whole.ship(&[lead, tick, ("a", "1"), ("b", "2"), ("c", "1")]);
    let said = whole.host.pass();
    assert!(
        said.contains("holds release 2 in this campaign's own revision 1"),
        "{said}"
    );
    assert_eq!(whole.read("a"), "mine");
    // Two revisions follow, so no record of the store names the joined tree any more.
    fs::write(whole.at("c"), "mine too").unwrap();
    whole.revise();
    fs::write(whole.at("a"), "1").unwrap();
    whole.revise();
    whole.host.pass();
    whole.publish(&["stop", "camp", "a doubt"]);
    let said = whole.host.pass();
    assert!(said.contains("holds release 1 in this"), "{said}");
    let all = ["a", "b", "c"].map(|path| whole.read(path));
    assert_eq!(all, ["1", "1", "mine too"], "{said}");
}

/// The first release has the check `reads` alone, and the second one brings the check `more`.
#[test]
fn a_revision_leaves_out_a_check_that_its_own_base_has_no_test_for() {
    let whole = counted();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    let brings = |n: u32, more: &str| {
        let tree = whole.host.dir.join(format!("more-{n}"));
        script(&tree.join(".kit/checks/reads"), "test -s \"$TREE/LEAD.md\"");
        script(&tree.join(".kit/checks/more"), more);
        script(&tree.join("ops/tick"), TICK);
        for (path, body) in [lead, ("a", "1"), ("b", &n.to_string())] {
            fs::write(tree.join(path), body).unwrap();
        }
        whole.publish(&["ship", "camp", "v1", tree.to_str().unwrap(), "reads,more"]);
        whole.host.pass()
    };
    let edit = |a: &str, revision: &str| {
        fs::write(whole.at("a"), a).unwrap();
        let said = whole.host.top(&["revise", "whole", "camp"], 0);
        assert!(said.contains(revision), "{revision}: {said}");
        assert_eq!(whole.read("a"), a);
    };
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    // The release that brings the check is refused here, and the campaign goes on with the first one.
    assert!(brings(2, "exit 4").contains("release 2 failed once"));
    edit(
        "one",
        "camp holds release 1 in this campaign's own revision 1",
    );
    // The same behind a stop, for each revision that follows.
    whole.publish(&["stop", "camp", "a doubt"]);
    whole.host.pass();
    assert!(brings(4, "true").contains("camp holds release 4 in this"));
    whole.publish(&["stop", "camp", "a doubt"]);
    assert!(whole.host.pass().contains("camp holds release 1 in this"));
    edit(
        "two",
        "camp holds release 1 in this campaign's own revision 3",
    );
    edit(
        "three",
        "camp holds release 1 in this campaign's own revision 4",
    );
    // A revision that takes the script of a check away answers for that check.
    let tree = whole.host.dir.join("without");
    script(&tree.join("ops/tick"), TICK);
    for (path, body) in [lead, ("a", "four"), ("b", "1")] {
        fs::write(tree.join(path), body).unwrap();
    }
    let words = ["revise", "whole", "camp", tree.to_str().unwrap()];
    let said = whole.host.top(&words, 0);
    assert!(
        said.contains("check reads: neither the campaign nor the release has a test"),
        "{said}"
    );
    assert_eq!(whole.read("a"), "three");
}

/// The campaign revises the first release while the second one, which fails its checks, is the newest.
#[test]
fn a_revision_under_the_number_of_a_refused_release_is_lost_to_no_later_one() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
    whole.host.pass();
    whole.ship(&[("LEAD.md", ""), tick, ("a", "1"), ("b", "2")]);
    assert!(whole.host.pass().contains("release 2 failed once"));
    fs::write(whole.at("a"), "mine").unwrap();
    whole.revise();
    whole.ship(&[lead, tick, ("a", "1"), ("b", "3")]);
    let said = whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("b")], ["mine", "3"], "{said}");
}

/// Kills a pass inside the checks of the revision TREE, and then two more passes.
fn cut_revision(host: &Host, tree: &str) {
    let (gate, held) = (host.dir.join("gate"), host.dir.join("held"));
    fs::write(&gate, "").unwrap();
    let mut call = host.command();
    call.args(["--top", &host.path("store"), "revise", "made", "tool", tree]);
    let mut call = call.spawn().unwrap();
    while !held.exists() {
        assert!(call.try_wait().unwrap().is_none(), "the call ended early");
        std::thread::yield_now();
    }
    call.kill().unwrap();
    call.wait().unwrap();
    fs::remove_file(&gate).unwrap();
    awaits(|| !held.exists(), || false);
    assert!(cut(host) && cut(host));
}

#[test]
fn a_freeze_gives_no_release_the_place_of_a_revision_that_was_cut_three_times() {
    let host = Host::new();
    let publish = |words: &[&str]| {
        let (channel, key) = (host.path("channel.json"), host.path("key"));
        host.ok(&[&[words[0], &channel, &key][..], &words[1..]].concat())
    };
    host.ship("echo release 1 \"$@\"");
    host.pass();
    publish(&["sign", "tool"]);
    gated(&host);
    // The next release is delivered while the revision is under its checks.
    let tree = host.dir.join("own-tree");
    script(&tree.join("bin/tool"), "echo release 1 repaired \"$@\"");
    host.ship("echo release 2 \"$@\"");
    let head = host.dir.join("channel/head.json");
    let open = fs::read(&head).unwrap();
    fs::rename(&head, head.with_extension("away")).unwrap();
    cut_revision(&host, tree.to_str().unwrap());
    fs::write(&head, open).unwrap();
    let selection = host
        .dir
        .join("store/store/made.tool/subscriptions/made/tool/selection.json");
    let state = |name: &str| {
        let held: Value = serde_json::from_slice(&fs::read(&selection).unwrap()).unwrap();
        held[name].clone()
    };
    assert_eq!(state("active")["generation"], 1001);
    assert_eq!(state("failure")["attempts"], 3);
    // The verifier is away for one pass, which delivers the release and activates nothing.
    let desired = selection.with_file_name("desired.json");
    let verify = host.dir.join("store/checks/made/tool/verify");
    let whole = fs::read(&verify).unwrap();
    fs::remove_file(&verify).unwrap();
    host.pass();
    write_program(&verify, ">", &whole);
    fs::set_permissions(&verify, Permissions::from_mode(0o700)).unwrap();
    let arrived: Value = serde_json::from_slice(&fs::read(&desired).unwrap()).unwrap();
    assert_eq!(arrived["release"]["generation"], 2000);
    publish(&["freeze", "a doubt"]);
    // The revision waits like any other that failed so often, and is tried again behind that wait.
    host.pass();
    assert_eq!(host.start(), "release 1 x");
    change(&selection, |held| held["failure"]["at"] = ago(120).into());
    host.pass();
    assert_eq!(host.start(), "release 1 repaired x");
    let judged = fs::read_to_string(host.dir.join("judged")).unwrap();
    assert_eq!(judged, "1001\n1001\n1001\n1001\n");
}

#[test]
fn a_stopped_release_whose_checks_were_cut_is_exercised_no_more() {
    for frozen in [false, true] {
        let host = Host::new();
        let publish = |words: &[&str]| {
            let (channel, key) = (host.path("channel.json"), host.path("key"));
            host.ok(&[&[words[0], &channel, &key][..], &words[1..]].concat())
        };
        host.ship("echo release 1 \"$@\"");
        host.pass();
        publish(&["sign", "tool"]);
        gated(&host);
        host.ship("echo release 2 \"$@\"");
        assert!(cut(&host));
        if frozen {
            publish(&["freeze", "a bad week"]);
        }
        publish(&["stop", "tool", "a doubt"]);
        host.pass();
        assert_eq!(host.start(), "release 1 x");
        let judged = fs::read_to_string(host.dir.join("judged")).unwrap();
        assert_eq!(judged, "2000\n1000\n", "frozen: {frozen}");
    }
}

/// The journal in the form of the build at b2761924, at three moments of its lay or of its way back.
#[test]
fn a_cut_lay_that_lists_its_cleared_directories_brings_them_back_with_their_permissions() {
    for moment in ["cleared", "laid", "half back"] {
        let whole = Whole::new();
        let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
        whole.ship(&[lead, tick, ("config", "2")]);
        whole.host.pass();
        let lays = whole.host.dir.join("store/lays");
        let record: Value =
            serde_json::from_slice(&fs::read(lays.join("whole.camp.json")).unwrap()).unwrap();
        let entry = record["files"]["config"].clone();
        let digest = "0123456789ab".repeat(6)[..64].to_owned();
        let step = json!({"path": "config", "from": null, "to": entry, "mode": null,
            "cleared": [["config", 0o500], ["config/deep", 0o710], ["config/deep/er", 0o750]]});
        let journal = json!({"digest": digest, "steps": [step]});
        // The release ahead of that lay held no such file.
        change(&lays.join("whole.camp.json"), |record| {
            record["files"].as_object_mut().unwrap().remove("config");
        });
        fs::write(lays.join("whole.camp.journal"), journal.to_string()).unwrap();
        if moment != "laid" {
            fs::remove_file(whole.at("config")).unwrap();
            fs::write(
                whole.at(&format!(".config.kit-store-{}", &digest[..12])),
                "2",
            )
            .unwrap();
        }
        if moment == "half back" {
            directory(whole.at("config/deep")).unwrap();
            whole.close("config/deep", 0o700);
            whole.close("config", 0o700);
        }
        let seen = whole.host.path("changed");
        whole.host.top(&["changed", "whole", "camp", &seen], 0);
        assert_eq!(
            whole.modes(&["config", "config/deep", "config/deep/er"]),
            [0o500, 0o710, 0o750],
            "{moment}"
        );
        assert_eq!(whole.strays(), "", "{moment}");
        assert!(!lays.join("whole.camp.journal").exists());
    }
}

#[test]
fn a_host_named_in_a_stage_whose_store_is_removed_holds_it_no_longer() {
    let fleet = Fleet::new();
    fleet.ship(2, "h3 / h1 h2 / *");
    fleet.pass(3);
    fleet.work(3, 5);
    fleet.pass(3);
    fleet.advance();
    for n in [1, 2] {
        fleet.pass(n);
    }
    fleet.work(1, 5);
    fleet.pass(1);
    assert!(fleet.on(2, &["remove"]).status.success());
    let said = fleet.advance();
    assert!(said.contains("release 2 goes on to *"), "{said}");
}

#[test]
fn a_stop_reaches_each_channel_that_answers() {
    let fleet = Fleet { host: Host::bare() };
    let host = &fleet.host;
    directory(host.dir.join("other")).unwrap();
    fs::copy(host.dir.join("channel.json"), host.dir.join("other.json")).unwrap();
    change(&host.dir.join("other.json"), |channel| {
        channel["source"] = host.path("other").into()
    });
    fleet.add(1, "channel.json");
    fleet.add(2, "other.json");
    let both = format!("{},{}", host.path("channel.json"), host.path("other.json"));
    let key = host.path("key");
    let call = |word: &str, more: &[&str]| {
        let words = [&[word, &both, &key][..], more].concat();
        host.command().args(words).output().unwrap()
    };
    let tree = |n: u32| {
        let tree = host.dir.join(format!("both-{n}"));
        script(&tree.join("bin/tool"), &format!("echo release {n}"));
        tree.to_str().unwrap().to_owned()
    };
    assert!(call("ship", &["tool", "v1", &tree(1), "says"])
        .status
        .success());
    assert!(call("sign", &["tool"]).status.success());
    let words = ["tool", "v1", &tree(2), "says", "--urgent", "a rush"];
    assert!(call("ship", &words).status.success());
    let (here, away) = (host.dir.join("channel"), host.dir.join("away"));
    fs::rename(&here, &away).unwrap();
    let out = call("stop", &["tool", "a doubt"]);
    assert!(!out.status.success(), "{out:?}");
    let staged = |at: &Path| body(&at.join("head.json"))["kits"]["tool"]["staged"].clone();
    assert!(staged(&host.dir.join("other")).is_null(), "{out:?}");
    fs::rename(&away, &here).unwrap();
    assert!(call("stop", &["tool", "a doubt"]).status.success());
    assert!(staged(&here).is_null());
    // The same by the number that the first channel gave it.
    let words = ["ship", &host.path("channel.json"), &key, "tool", "v1"];
    host.ok(&[&words[..], &[&tree(7), "says", "--urgent", "a rush"]].concat());
    let words = ["tool", "v1", &tree(8), "says", "--urgent", "a rush"];
    assert!(call("ship", &words).status.success());
    let numbers = |at: &str| on_trial(&body(&host.dir.join(at).join("head.json"))["kits"]["tool"]);
    let (first, second) = (numbers("channel"), numbers("other"));
    assert_eq!((&first[..], &second[..]), (&[4, 5][..], &[4][..]));
    // A number that means another release in each of them stops none.
    let out = call("stop", &["tool", "4", "a doubt"]);
    assert!(text(&out.stderr).contains("each channel has another release under this number"));
    let releases = host.dir.join("other/tool/releases");
    fs::set_permissions(&releases, Permissions::from_mode(0o500)).unwrap();
    assert!(!call("stop", &["tool", "5", "a doubt"]).status.success());
    assert_eq!((numbers("channel"), numbers("other")), (vec![4], vec![4]));
    fs::set_permissions(&releases, Permissions::from_mode(0o700)).unwrap();
    let out = call("stop", &["tool", "5", "a doubt"]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!((numbers("channel"), numbers("other")), (vec![4], vec![]));
}

#[test]
fn a_revision_of_an_earlier_release_passes_a_freeze_and_is_no_use_of_the_later_one() {
    let whole = counted();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    let strict = whole.host.dir.join("strict");
    script(&strict, "! grep -q 2 \"$TREE/a\"");
    whole.renew(&[("checks", json!({"reads": "strict"}))]);
    whole.ship(&[lead, tick, ("a", "2"), ("b", "1")]);
    assert!(whole.host.pass().contains("release 2 failed once"));
    whole.publish(&["freeze", "a doubt"]);
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    let said = whole.host.pass();
    assert!(
        said.contains("release 1 in this campaign's own revision 1"),
        "{said}"
    );
    // The repair of the join starts the trial of release 2 anew.
    script(&strict, "exit 0");
    whole.renew(&[]);
    let rows = whole.at("ops/state/rows");
    File::append(&rows, b"ended\nended\nended\nended\nended\n");
    let said = whole.host.pass();
    assert!(
        said.contains(
            "release 2 is on trial here: the campaign runs its own revision of release 1"
        ),
        "{said}"
    );
    assert!(whole
        .publish(&["advance"])
        .contains("release 2 waits at made-host"));
    fs::write(&rows, "").unwrap();
    whole.publish(&["lift"]);
    let said = whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("b")], ["2", "mine"], "{said}");
    assert!(!said.contains("release 1 in this"), "{said}");
    assert!(
        said.contains("release 2 is on trial here: 0 of 5"),
        "{said}"
    );
    File::append(&rows, b"ended\nended\nended\nended\nended\n");
    whole.host.pass();
    assert!(whole.publish(&["advance"]).contains("release 2 stands"));
}

#[test]
fn a_later_release_takes_the_place_of_a_revision_of_an_earlier_one_that_failed_its_checks() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
    whole.host.pass();
    let strict = whole.host.dir.join("strict");
    script(&strict, "! grep -q 2 \"$TREE/a\"");
    whole.renew(&[("checks", json!({"reads": "strict"}))]);
    whole.ship(&[lead, tick, ("a", "2"), ("b", "2")]);
    whole.host.pass();
    fs::write(whole.at("a"), "12").unwrap();
    whole.revise();
    let plain =
        |path: PathBuf| -> Value { serde_json::from_slice(&fs::read(path).unwrap()).unwrap() };
    let bases = whole.host.dir.join("store/checks/whole/camp/bases");
    assert_eq!(plain(bases), json!({"2001": 1}));
    fs::write(whole.at("a"), "1").unwrap();
    script(&strict, "exit 0");
    whole.renew(&[]);
    let record = plain(whole.host.dir.join("store/lays/whole.camp.json"));
    assert!(
        record["kit"].is_object() && record["own"] == json!({}),
        "{record}"
    );
    let said = whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("b")], ["2", "2"], "{said}");
}

#[test]
fn a_revision_of_an_earlier_release_whose_checks_were_cut_ends_them_ahead_of_the_later_one() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
    whole.host.pass();
    let [once, open] = ["once", "open"].map(|name| whole.host.path(name));
    script(
        &whole.host.dir.join("strict"),
        &format!(
            "[ ! -e {once} ] || {{ mv {once} {open}; read -r _ _ _ pass _ </proc/$PPID/stat; kill -9 $pass; exit 1; }}\n\
             [ -e {open} ] || ! grep -q 2 \"$TREE/a\""
        ),
    );
    whole.renew(&[("checks", json!({"reads": "strict"}))]);
    whole.ship(&[lead, tick, ("a", "2"), ("b", "1")]);
    assert!(whole.host.pass().contains("release 2 failed once"));
    fs::write(whole.at("b"), "mine").unwrap();
    fs::write(&once, "").unwrap();
    let store = whole.host.path("store");
    let words = ["--top", &store, "revise", "whole", "camp"];
    let cut = whole.host.command().args(words).status().unwrap();
    assert_eq!(cut.signal(), Some(9));
    let said = whole.host.pass();
    assert!(
        said.contains("release 1 in this campaign's own revision 1"),
        "{said}"
    );
    let said = whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("b")], ["2", "mine"], "{said}");
}

/// The campaign runs its revision of release 1 while release 2 is refused. The answer is the file that says so.
fn revised_under_a_refusal() -> (Whole, PathBuf) {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1")]);
    whole.host.pass();
    whole.ship(&[("LEAD.md", ""), tick, ("a", "2")]);
    assert!(whole.host.pass().contains("release 2 failed once"));
    fs::write(whole.at("a"), "mine").unwrap();
    whole.revise();
    let bases = whole.host.dir.join("store/checks/whole/camp/bases");
    (whole, bases)
}

#[test]
fn a_revision_in_use_keeps_its_release_behind_a_hundred_later_ones() {
    let (whole, bases) = revised_under_a_refusal();
    change(&bases, |all| {
        for n in 3001..=3100 {
            all[n.to_string()] = 1.into();
        }
    });
    // The next one fails its checks, so the first stays in use.
    fs::write(whole.at("LEAD.md"), "").unwrap();
    whole.host.top(&["revise", "whole", "camp"], 0);
    let said = whole.host.ok(&["status", &whole.host.path("store")]);
    assert!(
        said.contains("release 1 in this campaign's own revision 1"),
        "{said}"
    );
}

#[test]
fn a_host_reads_which_release_was_revised_from_the_file_of_the_other_build() {
    let (whole, bases) = revised_under_a_refusal();
    fs::rename(&bases, bases.with_file_name("apart")).unwrap();
    let status = || whole.host.ok(&["status", &whole.host.path("store")]);
    assert!(status().contains("release 1 in this campaign's own revision 1"));
    // A revision of that revision is one of the same release.
    fs::write(whole.at("a"), "mine again").unwrap();
    whole.revise();
    let said = status();
    assert!(
        said.contains("release 1 in this campaign's own revision 2"),
        "{said}"
    );
}

#[test]
fn a_host_with_a_record_of_each_build_reads_both_and_takes_the_word_of_the_later_one() {
    let (whole, bases) = revised_under_a_refusal();
    let apart = bases.with_file_name("apart");
    let said = |earlier: Value, later: Value| {
        fs::write(&apart, earlier.to_string()).unwrap();
        fs::write(&bases, later.to_string()).unwrap();
        whole.host.ok(&["status", &whole.host.path("store")])
    };
    for (earlier, later) in [
        (json!({"2001": 1}), json!({"5001": 3})),
        (json!({"5001": 3}), json!({"2001": 1})),
        (json!({"2001": 2}), json!({"2001": 1})),
    ] {
        let said = said(earlier, later);
        assert!(
            said.contains("release 1 in this campaign's own revision 1"),
            "{said}"
        );
    }
}

#[test]
fn a_joined_release_is_no_revision_of_the_one_that_a_killed_call_noted() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
    whole.host.pass();
    fs::write(whole.at("a"), "mine").unwrap();
    whole.revise();
    let bases = whole.host.dir.join("store/checks/whole/camp/bases");
    fs::write(bases, json!({"2001": 1}).to_string()).unwrap();
    whole.ship(&[lead, tick, ("a", "1"), ("b", "2")]);
    let said = whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("b")], ["mine", "2"], "{said}");
    assert!(!said.contains("release 1 in this"), "{said}");
}

#[test]
fn an_urgent_release_that_was_refused_gives_a_revision_no_reason() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1")]);
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    let tree = whole.host.dir.join("rush");
    script(&tree.join(".kit/checks/reads"), "exit 1");
    script(&tree.join("ops/tick"), TICK);
    for (path, body) in [lead, ("a", "2")] {
        fs::write(tree.join(path), body).unwrap();
    }
    let tree = tree.to_str().unwrap();
    whole.publish(&["ship", "camp", "v1", tree, "reads", "--urgent", "a rush"]);
    assert!(whole.host.pass().contains("release 2 failed once"));
    fs::write(whole.at("a"), "mine").unwrap();
    whole.revise();
    let said = whole.host.ok(&["status", &whole.host.path("store")]);
    assert!(
        said.contains("release 1 in this campaign's own revision 1"),
        "{said}"
    );
    assert!(!said.contains("by the urgent road"), "{said}");
}

#[test]
fn a_later_release_takes_no_number_of_the_release_behind_it() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
    whole.host.pass();
    whole.ship(&[("LEAD.md", ""), tick, ("a", "1"), ("b", "2")]);
    assert!(whole.host.pass().contains("release 2 failed once"));
    // Generation 2998 represents 998 revisions under the refused release 2.
    let store = whole.host.dir.join("store/store/whole.camp");
    change(&store.join("publication-camp.json"), |all| {
        all["distributed"]["generation"] = 2998.into()
    });
    let desired = store.join("subscriptions/whole/camp/desired.json");
    change(&desired, |desired| {
        desired["release"]["generation"] = 2998.into()
    });
    fs::write(whole.at("a"), "mine").unwrap();
    whole.revise();
    let said = whole.host.pass();
    let word =
        "release 1 in this campaign's own revision 999 has passed its checks. release 2 in this";
    assert!(said.contains(word), "{said}");
    let now = json_at(&desired)["release"]["generation"].as_u64();
    assert!(now.unwrap() > 3000, "{said}");
}

impl Host {
    /// The lines of the urgent log beside the key.
    fn urgent(&self) -> Vec<Value> {
        let text = fs::read_to_string(self.dir.join("key.urgent.jsonl")).unwrap_or_default();
        text.lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    /// The paths of the urgent log in the channel at PLACE.
    fn entries(&self, place: &str) -> Vec<PathBuf> {
        let all = fs::read_dir(self.dir.join(place).join("urgent"));
        let mut all: Vec<_> = all
            .into_iter()
            .flatten()
            .map(|e| e.unwrap().path())
            .collect();
        all.sort();
        all
    }

    /// A tree whose tool runs BODY.
    fn made(&self, name: &str, body: &str) -> String {
        script(&self.dir.join(name).join("bin/tool"), body);
        self.path(name)
    }
}

/// One channel of five hosts. A second call takes a tree that is on trial at one host to the others as well.
#[test]
fn an_urgent_release_reaches_every_host_at_the_next_pass_and_a_staged_one_the_first_host() {
    let fleet = Fleet::new();
    let slow = fleet.host.made("slow", "echo release slow");
    let ship = |tree: &str, more: &[&str]| {
        let words = ["tool", "v1", tree, "says"];
        fleet.publish("ship", &[&words[..], more].concat())
    };
    ship(&slow, &["--stages", "h1 / *"]);
    fleet.round();
    assert_eq!(fleet.runs(), [2, 1, 1, 1, 1]);
    let said = ship(&slow, &["--urgent", "the old one loses rows"]);
    assert!(said.contains("tool release 3 on trial at *"), "{said}");
    fleet.round();
    assert_eq!(fleet.runs(), [3, 3, 3, 3, 3]);
    for n in 1..=5 {
        let said = fleet.pass(n);
        let why = "Release 3 came by the urgent road: the old one loses rows";
        assert!(said.contains(why), "{said}");
        assert_eq!(fleet.work(n, 5), "release slow");
        fleet.pass(n);
    }
    // Every host has the tree, so the same call again ships and logs nothing.
    let said = ship(&slow, &["--urgent", "once more"]);
    assert!(said.contains("release 3 already on trial at *"), "{said}");
    assert_eq!(fleet.host.urgent().len(), 1);
    assert!(fleet.advance().contains("release 3 stands"));
    // The reason belongs to the release in use. A later one that fails its checks leaves it.
    ship(
        &fleet.host.made("bad", "exit 3"),
        &["--urgent", "a wrong fix"],
    );
    let said = fleet.pass(2);
    assert!(said.contains("runs release 3. release 4 failed"), "{said}");
    assert!(said.contains(": the old one loses rows"), "{said}");
    assert!(!said.contains("a wrong fix"), "{said}");
    // The way back is the release that came by that road.
    assert!(fleet.advance().contains("release 4 is stopped"));
    let said = fleet.pass(2);
    assert!(said.contains("runs release 3"), "{said}");
    assert!(said.contains(": the old one loses rows"), "{said}");
    ship(
        &fleet.host.made("next", "echo release next"),
        &["--stages", "h1 / *"],
    );
    let said = fleet.pass(1);
    assert!(said.contains("runs release 6"), "{said}");
    assert!(!said.contains("urgent road"), "{said}");
}

#[test]
fn a_bad_urgent_release_is_stopped_by_one_host_and_every_host_goes_back() {
    let fleet = Fleet::new();
    let shell = fleet.host.path("shell");
    copy_program("/bin/sh", Path::new(&shell));
    let bad = format!("#!{shell}\necho release bad\n");
    fleet.ship_text(&bad, &["--urgent", "a rush"]);
    fleet.round();
    for n in 1..=5 {
        assert_eq!(fleet.work(n, 1), "release bad");
    }
    // In use it fails at the fourth host.
    fs::remove_file(&shell).unwrap();
    assert_eq!(fleet.work(4, 1), "own x");
    fleet.pass(4);
    let said = fleet.advance();
    assert!(
        said.contains("release 2 is stopped: h4: a start took"),
        "{said}"
    );
    fleet.round();
    assert_eq!(fleet.runs(), [1, 1, 1, 1, 1]);
    for n in 1..=5 {
        assert_eq!(fleet.work(n, 1), "release 1 x");
        assert!(!fleet.pass(n).contains("urgent road"));
    }
    // Each host's own check still refuses a release that does not pass it.
    fleet.ship_text("#!/bin/sh\nexit 3\n", &["--urgent", "a second rush"]);
    fleet.round();
    assert_eq!(fleet.runs(), [1, 1, 1, 1, 1]);
    assert!(fleet.advance().contains("release 4 is stopped: h1: "));
}

/// A channel in a bucket. The first call is killed at its write of the head, and the second one finds an object under
/// the name of its entry.
#[test]
fn both_entries_of_an_urgent_release_stand_ahead_of_the_head_and_none_is_overwritten() {
    let host = Host::bare();
    let root = host.dir.join("s3");
    directory(&root).unwrap();
    script(&host.dir.join("bin/aws"), AWS);
    change(&host.dir.join("channel.json"), |channel| {
        channel["source"] = "s3://made/channel".into()
    });
    host.own("own");
    host.join_file("made", "v1", &json!({"says": "says"}));
    let (place, key, store) = (
        host.path("channel.json"),
        host.path("key"),
        host.path("store"),
    );
    let command = |words: &[&str], hold: &str| {
        let path = format!("{}:{}", host.path("bin"), std::env::var("PATH").unwrap());
        let mut command = host.command();
        command.env("PATH", path).env("MADE_S3", &root);
        command.env("MADE_HOLD", hold).env("MADE_RACE", "none");
        command.args(words);
        command
    };
    let run = |words: &[&str]| {
        let out = command(words, "none").output().unwrap();
        assert!(out.status.success(), "{words:?}: {out:?}");
        text(&out.stdout)
    };
    let ship = |n: u32, more: &[&str], hold: &str| {
        let tree = host.made(&format!("fix-{n}"), &format!("echo release {n}"));
        let words = ["ship", &place, &key, "tool", "v1", &tree, "says"];
        command(&[&words[..], more].concat(), hold)
    };
    let made = host.path("made.json");
    let setup = ["--no-units", "--top", &store, "--host", "h", "setup"];
    run(&[&setup[..], &[&place, &made]].concat());
    assert!(ship(1, &[], "none").status().unwrap().success());
    run(&["sign", &place, &key, "tool"]);
    run(&["pass", &store]);
    let wait_for = |name: &str| {
        for _ in 0..1000 {
            if root.join(name).exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no {name}");
    };
    let head = root.join("made/channel/head.json");
    let rush = ["--urgent", "the old one \"loses\"\nrows"];
    let mut killed = ship(2, &rush, "head.json").spawn().unwrap();
    wait_for("held");
    let (lines, entries) = (host.urgent(), host.entries("s3/made/channel"));
    assert_eq!((lines.len(), entries.len()), (1, 1));
    assert_eq!(body(&head)["serial"], 1);
    killed.kill().unwrap();
    killed.wait().unwrap();
    let entry = &lines[0];
    assert_eq!(*entry, body(&entries[0]));
    let release = body(&root.join("made/channel/tool/releases/2.json"));
    let login = Command::new("id").arg("-un").output().unwrap();
    let name = fs::read_to_string("/proc/sys/kernel/hostname").unwrap();
    let mut expected = json!({"login": text(&login.stdout), "host": name.trim().split('.').next(),
        "source": "s3://made/channel", "kit": "tool", "release": 2,
        "digest": release["release"]["digest"], "why": rush[1]});
    expected["at"] = entry["at"].clone();
    // The object with the results of both roles stands in the channel, under the name that the entry gives.
    expected["check"] = entry["check"].clone();
    assert_eq!(*entry, expected);
    let check = body(
        &root
            .join("made/channel")
            .join(entry["check"].as_str().unwrap()),
    );
    assert_eq!(check["looks"].as_array().unwrap().len(), 2, "{check}");
    let at = entry["at"].as_str().unwrap();
    assert!(ago(5).as_str() < at && at < ago(-5).as_str(), "{at}");
    let object = format!("{}-tool-2.json", at.replace(':', ""));
    assert!(entries[0].ends_with(&object), "{entries:?}");
    let file = host.dir.join("key.urgent.jsonl");
    assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    // The entry has no release, and its reader says that this can be.
    run(&["pass", &store]);
    assert_eq!(host.start(), "release 1");
    let said = run(&["fleet", &place]);
    assert!(said.contains(": tool release 2, "), "{said}");
    assert!(said.contains("left an entry without a release"), "{said}");
    let old = ago(31 * 24 * 60);
    let mut month = entry.clone();
    (month["at"], month["why"]) = (old.clone().into(), "a month ago".into());
    let past = format!(
        "s3/made/channel/urgent/{}-tool-2.json",
        old.replace(':', "")
    );
    sign_at(&host, &past, &month);
    assert!(!run(&["fleet", &place]).contains("a month ago"));
    fs::remove_file(host.dir.join(past)).unwrap();
    let first = fs::read(&entries[0]).unwrap();
    // A write that a kill or a full disk cut leaves the next line whole.
    File::append(&file, b"{\"at\":");
    fs::remove_file(root.join("held")).unwrap();
    let second = ship(3, &rush, "-tool-3.json")
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for("held");
    let last = fs::read_to_string(&file).unwrap();
    let last: Value = serde_json::from_str(last.lines().last().unwrap()).unwrap();
    let at = last["at"].as_str().unwrap().replace(':', "");
    let taken = root.join(format!("made/channel/urgent/{at}-tool-3.json"));
    fs::write(&taken, "another").unwrap();
    fs::write(root.join("gate"), "").unwrap();
    let out = second.wait_with_output().unwrap();
    assert!(!out.status.success(), "{out:?}");
    assert!(text(&out.stderr).contains("it stands already"), "{out:?}");
    assert_eq!(fs::read(&taken).unwrap(), b"another");
    assert_eq!(fs::read(&entries[0]).unwrap(), first);
    // The held write of the first call lands now. The second release is on no trial.
    for _ in 0..1000 {
        if body(&head)["serial"] == 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(body(&head)["serial"], 2);
    assert_ne!(
        body(&head)["kits"]["tool"]["staged"]["release"]["generation"],
        3
    );
    let said = run(&["advance", &place, &key]);
    assert!(!said.contains("release 3"), "{said}");
}

#[test]
fn an_urgent_release_that_cannot_be_logged_in_both_places_ships_nothing() {
    for head in [true, false] {
        let host = Host::bare();
        let (place, key) = (host.path("channel.json"), host.path("key"));
        let call = |words: &[&str]| host.command().args(words).output().unwrap();
        host.ship("echo release one");
        if head {
            host.ok(&["sign", &place, &key, "tool"]);
        }
        let shown = || {
            let file = ["tool/latest.json", "head.json"][usize::from(head)];
            fs::read(host.dir.join("channel").join(file)).unwrap()
        };
        let tree = host.made("fix", "echo release two");
        let words = ["ship", &place, &key, "tool", "v1", &tree, "says"];
        let urgent = |why: &str| call(&[&words[..], &["--urgent", why]].concat());
        let before = shown();
        for (block, lines) in [("key.urgent.jsonl", 0), ("channel/urgent", 1)] {
            // The place of the file is a directory, and the place of the directory is a file.
            let place = host.dir.join(block);
            match lines {
                0 => directory(&place).unwrap(),
                _ => fs::write(&place, "").unwrap(),
            }
            let out = urgent("a rush");
            assert!(!out.status.success(), "{out:?}");
            assert!(
                text(&out.stderr).contains("cannot be logged, so nothing is shipped"),
                "{out:?}"
            );
            assert_eq!(shown(), before);
            assert_eq!(host.urgent().len(), lines);
            match lines {
                0 => fs::remove_dir(&place).unwrap(),
                _ => fs::remove_file(&place).unwrap(),
            }
            assert!(host.entries("channel").is_empty());
        }
        for why in ["", " \n"] {
            assert!(text(&urgent(why).stderr).contains("--urgent: it needs the reason"));
        }
        let both = ["--stages", "h / *", "--urgent", "a rush"];
        let out = call(&[&words[..], &both].concat());
        assert!(text(&out.stderr).contains("takes no --stages"), "{out:?}");
        assert_eq!((shown(), host.urgent().len()), (before, 1));
        assert!(urgent("a rush").status.success());
        assert_eq!((host.urgent().len(), host.entries("channel").len()), (2, 1));
    }
}

#[test]
fn a_freeze_refuses_the_urgent_road_and_names_the_way_on() {
    let fleet = Fleet::new();
    let lone = fleet.host.made("lone", "echo release lone");
    fleet.publish("ship", &["lone", "v1", &lone, "says"]);
    let fix = fleet.host.made("fix", "echo release fix");
    let words = ["tool", "v1", &fix, "says", "--urgent", "a rush"];
    let head = fleet.host.dir.join("channel/head.json");
    let whole = "a bad week. `lift` that first, `freeze` lone again, and then ship this one";
    let named = "a bad week. `lift` with the name tool first, and then ship this one";
    for (kits, why) in [(&[][..], whole), (&["tool", "lone"], named)] {
        fleet.publish("freeze", &[&["a bad week"], kits].concat());
        let before = fs::read(&head).unwrap();
        let out = fleet.call("ship", &words);
        assert!(!out.status.success(), "{out:?}");
        assert!(text(&out.stderr).contains(why), "{out:?}");
        assert_eq!(fs::read(&head).unwrap(), before);
        assert!(fleet.host.urgent().is_empty() && fleet.host.entries("channel").is_empty());
        fleet.publish("lift", &[]);
    }
    fleet.round();
    assert_eq!(fleet.runs(), [1, 1, 1, 1, 1]);
    fleet.publish("freeze", &["a bad week", "tool", "lone"]);
    fleet.publish("lift", &["tool"]);
    assert_eq!(body(&head)["frozen"]["kits"], json!(["lone"]));
    fleet.publish("ship", &words);
    fleet.round();
    assert_eq!(fleet.runs(), [2, 2, 2, 2, 2]);
}

#[test]
fn the_first_stage_of_a_kit_on_several_hosts_is_one_host() {
    let fleet = Fleet::new();
    let next = fleet.host.made("next", "echo release next");
    let ship = |more: &[&str]| {
        let words = ["tool", "v1", &next, "says"];
        fleet.call("ship", &[&words[..], more].concat())
    };
    let head = fleet.host.dir.join("channel/head.json");
    let before = fs::read(&head).unwrap();
    for (stages, why) in [
        (&["--stages", "*"][..], "Begin at one host"),
        (&["--stages", "* / h1"], "Begin at one host"),
        (&["--stages", "h1 h2 / *"], "Begin at one host"),
        (&["--stages", "h1 * / *"], "Begin at one host"),
        (&[], "Name its stages"),
    ] {
        let out = ship(stages);
        assert!(text(&out.stderr).contains(why), "{out:?}");
        assert!(text(&out.stderr).contains("--urgent \"WHY\""), "{out:?}");
        assert_eq!(fs::read(&head).unwrap(), before);
    }
    // A trial of no use or of no time would pass each stage by itself.
    for word in ["--uses", "--rest"] {
        let out = ship(&["--stages", "h1 / *", word, "0"]);
        assert!(text(&out.stderr).contains(&format!("{word}: ")), "{out:?}");
        assert_eq!(fs::read(&head).unwrap(), before);
    }
    assert!(ship(&["--stages", "h1 / *"]).status.success());
    // One host alone needs no stage. A host that joins during the trial waits for its end.
    let fleet = Fleet { host: Host::bare() };
    fleet.add(1, "channel.json");
    fleet.host.ship("echo release 1");
    fleet.publish("sign", &["tool"]);
    for (n, stages) in [(2, &[][..]), (3, &["--stages", "*"])] {
        let said = fleet.ship_text(&format!("#!/bin/sh\necho release {n}\n"), stages);
        assert!(said.contains("on trial at h1"), "{said}");
    }
    fleet.add(2, "channel.json");
    for n in [1, 2] {
        fleet.pass(n);
    }
    assert_eq!(fleet.work(1, 5), "release 3");
    assert_eq!(fleet.work(2, 1), "release 1");
    fleet.pass(1);
    assert!(fleet.advance().contains("release 3 stands"));
}

/// Two channels with one host each, ahead of their heads and behind them.
#[test]
fn two_channels_in_one_call_count_their_hosts_together_and_log_an_urgent_release_in_each() {
    let fleet = Fleet { host: Host::bare() };
    let host = &fleet.host;
    directory(host.dir.join("other")).unwrap();
    fs::copy(host.dir.join("channel.json"), host.dir.join("other.json")).unwrap();
    change(&host.dir.join("other.json"), |channel| {
        channel["source"] = host.path("other").into()
    });
    fleet.add(1, "channel.json");
    fleet.add(2, "other.json");
    let both = format!("{},{}", host.path("channel.json"), host.path("other.json"));
    let ship = |n: u32, more: &[&str]| {
        let tree = host.made(&format!("both-{n}"), &format!("echo release {n}"));
        let key = host.path("key");
        let words = ["ship", &both, &key, "tool", "v1", &tree, "says"];
        let out = host.command().args(words).args(more).output().unwrap();
        text(&[out.stdout, out.stderr].concat())
    };
    let runs = |first: &str| {
        for n in [1, 2] {
            fleet.pass(n);
            assert_eq!(fleet.work(n, 1), first);
        }
    };
    let logged = |count: usize| {
        assert_eq!(host.urgent().len(), 2 * count);
        for place in ["channel", "other"] {
            assert_eq!(host.entries(place).len(), count);
        }
    };
    // Without a head the first release goes to every host, and each later one needs a head or a reason.
    assert!(ship(1, &[]).contains("tool release 1 shipped"));
    runs("release 1");
    let said = ship(2, &[]);
    assert!(said.contains("tool runs on h1, h2, and "), "{said}");
    assert!(said.contains("--urgent \"WHY\""), "{said}");
    runs("release 1");
    logged(0);
    assert!(ship(2, &["--urgent", "no head yet"]).contains("release 2 shipped"));
    runs("release 2");
    logged(1);
    host.ok(&["sign", &both, &host.path("key"), "tool"]);
    for stages in [&[][..], &["--stages", "*"]] {
        let said = ship(3, stages);
        assert!(said.contains("tool runs on h1, h2. "), "{said}");
    }
    runs("release 2");
    logged(1);
    ship(3, &["--urgent", "a rush"]);
    runs("release 3");
    logged(2);
    let said = host.ok(&["fleet", &both]);
    for place in ["channel", "other"] {
        let line = format!("{}: urgent at ", host.path(place));
        assert_eq!(said.matches(&line).count(), 2, "{said}");
    }
    // One name in both channels is two hosts.
    let twin = host.dir.join("channel/hosts/h1.json");
    fs::copy(&twin, host.dir.join("other/hosts/h1.json")).unwrap();
    let said = ship(4, &["--stages", "h1 / *"]);
    assert!(said.contains("tool runs on h1, h1, h2. Begin"), "{said}");
    assert!(ship(4, &["--stages", "h2 / *"]).contains("on trial at h2"));
}

#[test]
fn the_fleet_prints_the_urgent_releases_of_the_last_thirty_days_as_they_were_signed() {
    let host = Host::bare();
    host.ok(&["sign", &host.path("channel.json"), &host.path("key")]);
    let fleet = || host.ok(&["fleet", &host.path("channel.json")]);
    assert!(!fleet().contains("urgent at "));
    directory(host.dir.join("channel/urgent")).unwrap();
    let lay = |days: i64, source: &str, name: Option<&str>| {
        let at = ago(days * 24 * 60);
        let own = format!("{}-tool-{days}.json", at.replace(':', ""));
        let entry = json!({"at": at, "login": "me", "host": "here", "source": source,
            "kit": "tool", "release": days, "digest": "abc", "why": format!("reason {days}")});
        let place = format!("channel/urgent/{}", name.unwrap_or(&own));
        sign_at(&host, &place, &entry);
    };
    let source = host.path("channel");
    lay(31, &source, None);
    lay(29, &source, None);
    lay(3, "/other", None);
    lay(4, &source, Some("9-tool-4.json"));
    fs::write(host.dir.join("channel/urgent/9.json"), "{}").unwrap();
    let said = fleet();
    assert!(
        said.contains("by me on here: tool release 29, abc, with no check: reason 29"),
        "{said}"
    );
    for absent in ["reason 31", "reason 3", "reason 4"] {
        assert!(!said.contains(absent), "{absent}: {said}");
    }
    assert_eq!(said.matches("it is the copy of another entry").count(), 2);
    assert!(said.contains("urgent/9.json: "), "{said}");
}

/// BODY in an envelope with the signature of each named key file.
fn sealed(host: &Host, body: &str, keys: &[(&str, &str)]) -> String {
    let mut envelope = json!({"body": body});
    for (field, key) in keys {
        let pair = Ed25519KeyPair::from_pkcs8(&fs::read(host.dir.join(key)).unwrap()).unwrap();
        let signature = pair.sign(body.as_bytes());
        let hex = signature.as_ref().iter().map(|b| format!("{b:02x}"));
        envelope[*field] = hex.collect::<String>().into();
    }
    envelope.to_string()
}

/// Signs the text in the file at PATH again with the key file KEY.
fn sign_again(host: &Host, path: &Path, key: &str) {
    let text = body(path).to_string();
    fs::write(path, sealed(host, &text, &[("signature", key)])).unwrap();
}

fn json_at(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

impl Fleet {
    /// The channel under the key file KEY and then the one of NEXT, which this makes. The answer is its public half.
    fn rotate(&self, key: &str, next: &str, more: &[&str]) -> String {
        let public = self.host.ok(&["key", &self.host.path(next)]);
        let out = self.try_rotate(key, next, more);
        assert!(out.status.success(), "{out:?}");
        public
    }

    fn try_rotate(&self, key: &str, next: &str, more: &[&str]) -> Output {
        let host = &self.host;
        let words = [
            "rotate",
            &host.path("channel.json"),
            &host.path(key),
            &host.path(next),
        ];
        host.command().args(words).args(more).output().unwrap()
    }

    /// A call of the publisher with the key file KEY.
    fn by(&self, key: &str, word: &str, words: &[&str]) -> String {
        let (channel, key) = (self.host.path("channel.json"), self.host.path(key));
        self.host.ok(&[&[word, &channel, &key][..], words].concat())
    }

    fn ship_by(&self, key: &str, n: u32, stages: &str) -> String {
        let road = match stages {
            "*" => ["--urgent", "a case"],
            stages => ["--stages", stages],
        };
        let tree = self.host.dir.join(format!("by-{key}-{n}"));
        script(
            &tree.join("bin/tool"),
            &format!("echo release {n} \"$@\"\n"),
        );
        let tree = tree.to_str().unwrap();
        self.by(
            key,
            "ship",
            &[&["tool", "v1", tree, "says"][..], &road].concat(),
        )
    }

    fn key_of(&self, n: u32) -> String {
        let config = json_at(&self.host.dir.join(format!("store-{n}/config.json")));
        config["channel"]["key"].as_str().unwrap().to_owned()
    }

    fn old_key(&self) -> String {
        let channel = json_at(&self.host.dir.join("channel.json"));
        channel["key"].as_str().unwrap().to_owned()
    }
}

#[test]
fn hosts_take_the_new_key_and_refuse_a_release_and_a_head_by_the_old_one() {
    let fleet = Fleet::new();
    let host = &fleet.host;
    let old = fleet.old_key();
    fs::copy(host.dir.join("channel.json"), host.dir.join("copy.json")).unwrap();
    let new = fleet.rotate("key", "next", &[]);
    assert_eq!(fleet.old_key(), new);
    assert!(host.dir.join("key").exists());
    let said = fleet.says();
    assert_eq!(
        said.matches("NOT ON THE PRESENT KEY but on").count(),
        5,
        "{said}"
    );
    for n in 1..=5 {
        let said = fleet.pass(n);
        assert!(!said.contains("fault"), "{said}");
        assert_eq!(fleet.key_of(n), new);
    }
    let said = fleet.says();
    assert_eq!(said.matches("on the present key").count(), 5, "{said}");
    fleet.ship_by("next", 2, "*");
    fleet.round();
    assert_eq!(fleet.runs(), [2, 2, 2, 2, 2]);
    // The holder of the old key signs the next release, and then the head.
    fleet.ship_by("next", 3, "*");
    let release = host.dir.join("channel/tool/releases/3.json");
    let good = fs::read(&release).unwrap();
    sign_again(host, &release, "key");
    for n in 1..=5 {
        let said = fleet.pass(n);
        let why = "tool: releases/3 is not signed by the publisher";
        assert!(said.contains(why), "{said}");
    }
    fs::write(&release, good).unwrap();
    let head = host.dir.join("channel/head.json");
    let good = fs::read(&head).unwrap();
    let mut higher = body(&head);
    higher["serial"] = 99.into();
    let by_old = sealed(host, &higher.to_string(), &[("signature", "key")]);
    fs::write(&head, by_old).unwrap();
    for n in 1..=5 {
        let said = fleet.pass(n);
        let why = "the channel's head is not signed by the publisher";
        assert!(said.contains(why), "{said}");
    }
    assert_eq!(fleet.runs(), [2, 2, 2, 2, 2]);
    fs::write(&head, &good).unwrap();
    // A timer that still has the old key and the old file lays nothing over what the new key signed.
    let words = ["advance", &host.path("copy.json"), &host.path("key")];
    let out = host.command().args(words).output().unwrap();
    assert!(
        text(&out.stderr).contains("the channel leads from this key to"),
        "{out:?}"
    );
    assert_eq!(fs::read(&head).unwrap(), good);
    fleet.round();
    assert_eq!(fleet.runs(), [3, 3, 3, 3, 3]);
    assert_ne!(old, new);
}

#[test]
fn a_host_that_was_away_follows_the_key_when_it_returns() {
    let fleet = Fleet::new();
    let report = fleet.host.dir.join("channel/hosts/h5.json");
    change(&report, |report| report["at"] = ago(25).into());
    fleet.host.ok(&["key", &fleet.host.path("next")]);
    let out = fleet.try_rotate("key", "next", &[]);
    let said = text(&out.stderr);
    assert!(!out.status.success(), "{out:?}");
    assert!(
        said.contains("nothing is changed") && said.contains("h5: no report since"),
        "{said}"
    );
    assert!(!fleet.host.dir.join("channel/keys").exists());
    let out = fleet.try_rotate("key", "next", &["--gone", "h5", "--why", "it is away"]);
    assert!(out.status.success(), "{out:?}");
    for n in 1..=4 {
        fleet.pass(n);
    }
    fleet.ship_by("next", 2, "*");
    let said = fleet.pass(5);
    assert!(
        said.contains("runs release 2") && !said.contains("fault"),
        "{said}"
    );
    assert_eq!(fleet.key_of(5), fleet.old_key());
}

#[test]
fn a_host_follows_two_changes_of_the_key_behind_one_absence() {
    let fleet = Fleet::new();
    fleet.rotate("key", "next", &[]);
    for n in 1..=4 {
        fleet.pass(n);
    }
    let last = fleet.rotate("next", "third", &[]);
    fleet.ship_by("third", 2, "*");
    let said = fleet.pass(5);
    assert!(
        said.contains("runs release 2") && !said.contains("fault"),
        "{said}"
    );
    assert_eq!(fleet.key_of(5), last);
    // A key that the channel has left never comes back.
    let out = fleet.try_rotate("third", "key", &[]);
    assert!(
        text(&out.stderr).contains("it has left the new key once already"),
        "{out:?}"
    );
}

#[test]
fn a_change_of_the_key_counts_only_with_both_signatures_and_for_its_own_channel_and_key() {
    let fleet = Fleet::new();
    let host = &fleet.host;
    let old = fleet.old_key();
    let new = host.ok(&["key", &host.path("next")]);
    let other = host.ok(&["key", &host.path("other")]);
    let place = host.path("channel");
    let named = |source: &str, old: &str| {
        json!({"source": source, "old": old, "new": new.clone()}).to_string()
    };
    let right = named(&place, &old);
    let both = [("old", "key"), ("new", "next")];
    let object = host.dir.join(format!("channel/keys/{old}.json"));
    directory(object.parent().unwrap()).unwrap();
    for (envelope, why) in [
        (
            sealed(host, &right, &[("old", "key"), ("new", "key")]),
            "is not signed by the key that it leads to",
        ),
        (
            sealed(host, &right, &[("old", "next"), ("new", "next")]),
            "is not signed by the key that it leads from",
        ),
        (
            sealed(host, &named("/elsewhere", &old), &both),
            "was signed for /elsewhere",
        ),
        (
            sealed(host, &named(&place, &other), &both),
            "leads from another key",
        ),
        ("{}".to_owned(), "does not read"),
    ] {
        fs::write(&object, envelope).unwrap();
        let said = fleet.pass(1);
        assert!(
            said.contains("in rotation: the change of the key"),
            "{said}"
        );
        assert!(said.contains(why), "{why}: {said}");
        assert_eq!(fleet.key_of(1), old, "{why}");
    }
    // It holds up nothing else, and the publisher's own object takes its place.
    fleet.ship(2, "*");
    assert!(fleet.pass(1).contains("c1 tool: runs release 2"));
    let out = fleet.try_rotate("key", "next", &[]);
    assert!(out.status.success(), "{out:?}");
    assert!(!fleet.pass(1).contains("fault"));
    assert_eq!(fleet.key_of(1), new);
}

/// A made `aws` that kills its caller around the write whose number is in MADE_KILL.
const KILLS: &str = r#"n=
case "$*" in *put-object*|*"s3 cp"*) n=$(($(cat "$MADE_S3/count") + 1)); echo $n > "$MADE_S3/count" ;; esac
[ "ahead $n" != "$MADE_KILL" ] || { kill -9 $PPID; exit 1; }
"$(dirname "$0")/real" "$@"; end=$?
[ "behind $n" != "$MADE_KILL" ] || kill -9 $PPID
exit $end"#;

#[test]
fn a_change_of_the_key_killed_between_any_two_writes_is_finished_by_the_same_call() {
    let host = Host::bare();
    let root = host.dir.join("s3");
    directory(&root).unwrap();
    script(&host.dir.join("bin/real"), AWS);
    script(&host.dir.join("bin/aws"), KILLS);
    let file = host.dir.join("channel.json");
    change(&file, |channel| {
        channel["source"] = "s3://made/channel".into()
    });
    host.own("own");
    host.join_file("made", "v1", &json!({"says": "says"}));
    let run = |words: &[&str], kill: &str| {
        fs::write(root.join("count"), "0").unwrap();
        let path = format!("{}:{}", host.path("bin"), std::env::var("PATH").unwrap());
        let mut command = host.command();
        command.env("PATH", path).env("MADE_S3", &root);
        command.env("MADE_HOLD", "none").env("MADE_RACE", "none");
        command.env("MADE_KILL", kill).args(words).output().unwrap()
    };
    let ok = |words: &[&str]| {
        let out = run(words, "");
        assert!(out.status.success(), "{words:?}: {out:?}");
        text(&out.stdout)
    };
    let (place, key, next) = (
        host.path("channel.json"),
        host.path("key"),
        host.path("next"),
    );
    let store = host.path("store");
    let ahead = ["--no-units", "--top", &store, "--host", "h", "setup"];
    ok(&[&ahead[..], &[&place, &host.path("made.json")]].concat());
    let ship = |n: u32| {
        let tree = host.dir.join(format!("bucket-{n}"));
        script(&tree.join("bin/tool"), &format!("echo release {n}"));
        let tree = tree.to_str().unwrap();
        ok(&["ship", &place, &key, "tool", "v1", tree, "says"]);
        ok(&["pass", &store]);
    };
    // One release stands, one was stopped, and one is on trial.
    ship(1);
    ok(&["sign", &place, &key, "tool"]);
    ship(2);
    ok(&["stop", &place, &key, "tool", "a doubt"]);
    ok(&["pass", &store]);
    ship(4);
    let new = ok(&["key", &next]);
    let kept = host.dir.join("kept");
    let objects = root.join("made");
    let copy = |from: &Path, to: &Path| {
        let done = Command::new("cp").arg("-a").arg(from).arg(to).status();
        assert!(done.unwrap().success());
    };
    directory(&kept).unwrap();
    copy(&objects, &kept.join("made"));
    let own = |name: &str| name.starts_with("key.head") || name.starts_with("next.head");
    let copies = || {
        let all = fs::read_dir(&host.dir).unwrap().flatten();
        let all = all.filter(|entry| own(&entry.file_name().to_string_lossy()));
        all.map(|entry| entry.path()).collect::<Vec<_>>()
    };
    let locals: Vec<_> = [
        file.clone(),
        host.dir.join("store/config.json"),
        host.dir.join("store/joins/head"),
    ]
    .into_iter()
    .chain(copies())
    .map(|path| (fs::read(&path).unwrap(), path))
    .collect();
    let call = ["rotate", &place, &key, &next];
    let mut kills = 0;
    for n in 1.. {
        for side in ["ahead", "behind"] {
            fs::remove_dir_all(&objects).unwrap();
            copy(&kept.join("made"), &objects);
            copies()
                .into_iter()
                .for_each(|path| fs::remove_file(path).unwrap());
            for (bytes, path) in &locals {
                fs::write(path, bytes).unwrap();
            }
            let out = run(&call, &format!("{side} {n}"));
            let cut = out.status.signal() == Some(9);
            assert!(cut || out.status.success(), "{side} {n}: {out:?}");
            kills += u32::from(cut);
            // A pass of the host comes between the two calls.
            ok(&["pass", &store]);
            let led = objects.join("channel/keys").exists();
            assert_eq!(led, (side, n) != ("ahead", 1));
            let said = ok(&call);
            assert!(said.contains("names the new key"), "{side} {n}: {said}");
            assert_eq!(json_at(&file)["key"], json!(new), "{side} {n}");
            let said = ok(&["pass", &store]) + &ok(&["status", &store]);
            assert!(said.contains("runs release 4"), "{side} {n}: {said}");
            assert!(!said.contains("fault"), "{side} {n}: {said}");
            // Every object that is still read is under the new key alone.
            for name in [
                "head",
                "tool/latest",
                "tool/releases/1",
                "tool/releases/2",
                "tool/releases/3",
                "tool/releases/4",
            ] {
                let path = objects.join(format!("channel/{name}.json"));
                let by_new = sealed(
                    &host,
                    json_at(&path)["body"].as_str().unwrap(),
                    &[("signature", "next")],
                );
                let mut by_new: Value = serde_json::from_str(&by_new).unwrap();
                by_new["key"] = new.as_str().into();
                assert_eq!(json_at(&path), by_new, "{side} {n}: {name}");
            }
            let row = &body(&objects.join("channel/head.json"))["kits"]["tool"];
            assert_eq!(row["staged"]["release"]["generation"], 4, "{side} {n}");
            if !cut {
                // The object, five releases with the newest one among them, and the head.
                assert_eq!(kills, 2 * (n - 1), "{side} {n}");
                assert_eq!(n, 8);
                return;
            }
        }
    }
}

#[test]
fn a_channel_that_does_not_answer_gets_the_new_key_with_the_same_call_again() {
    let fleet = Fleet { host: Host::bare() };
    let host = &fleet.host;
    directory(host.dir.join("other")).unwrap();
    fs::copy(host.dir.join("channel.json"), host.dir.join("other.json")).unwrap();
    change(&host.dir.join("other.json"), |channel| {
        channel["source"] = host.path("other").into()
    });
    fleet.add(1, "channel.json");
    fleet.add(2, "other.json");
    let both = format!("{},{}", host.path("channel.json"), host.path("other.json"));
    let call = |word: &str, key: &str, more: &[&str]| {
        let key = host.path(key);
        let words = [&[word, &both, &key][..], more].concat();
        host.command().args(words).output().unwrap()
    };
    let tree = |n: u32| {
        let tree = host.dir.join(format!("both-{n}"));
        script(&tree.join("bin/tool"), &format!("echo release {n}"));
        tree.to_str().unwrap().to_owned()
    };
    let ship = |key: &str, n: u32, more: &[&str]| {
        let tree = tree(n);
        let out = call(
            "ship",
            key,
            &[&["tool", "v1", &tree, "says"][..], more].concat(),
        );
        assert!(out.status.success(), "{out:?}");
    };
    ship("key", 1, &[]);
    assert!(call("sign", "key", &["tool"]).status.success());
    let old = fleet.old_key();
    let new = host.ok(&["key", &host.path("next")]);
    let next = host.path("next");
    let (here, away) = (host.dir.join("channel"), host.dir.join("away"));
    fs::rename(&here, &away).unwrap();
    let out = call("rotate", "key", &[&next]);
    assert!(!out.status.success(), "{out:?}");
    let named = |file: &str| json_at(&host.dir.join(file))["key"].clone();
    assert_eq!(
        (named("channel.json"), named("other.json")),
        (json!(old), json!(new))
    );
    fs::rename(&away, &here).unwrap();
    for n in [1, 2] {
        assert!(!fleet.pass(n).contains("fault"));
    }
    assert_eq!((fleet.key_of(1), fleet.key_of(2)), (old, new.clone()));
    let out = call("rotate", "key", &[&next]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        (named("channel.json"), named("other.json")),
        (json!(new), json!(new))
    );
    ship("next", 2, &["--urgent", "a case"]);
    for n in [1, 2] {
        let said = fleet.pass(n);
        assert!(
            said.contains("runs release 2") && !said.contains("fault"),
            "{said}"
        );
        assert_eq!(fleet.key_of(n), new);
    }
}

#[test]
fn a_freeze_and_a_trial_go_through_a_change_of_the_key() {
    let fleet = Fleet::new();
    let head = fleet.host.dir.join("channel/head.json");
    fleet.ship(2, "h1 / *");
    fleet.pass(1);
    fleet.publish("freeze", &["a bad week"]);
    fleet.round();
    let before = body(&head);
    fleet.rotate("key", "next", &[]);
    let after = body(&head);
    assert_eq!(
        (&after["kits"], &after["frozen"]),
        (&before["kits"], &before["frozen"])
    );
    assert!(after["serial"].as_u64() > before["serial"].as_u64());
    fleet.work(1, 5);
    for n in 1..=5 {
        let said = fleet.pass(n);
        assert!(said.contains("the channel is frozen since"), "{said}");
        assert!(!said.contains("fault"), "{said}");
    }
    assert_eq!(fleet.runs(), [2, 1, 1, 1, 1]);
    assert!(fleet
        .by("next", "advance", &[])
        .contains("waits: it is frozen"));
    fleet.by("next", "lift", &[]);
    let said = fleet.by("next", "advance", &[]);
    assert!(said.contains("release 2 goes on to *"), "{said}");
    fleet.round();
    assert_eq!(fleet.runs(), [2, 2, 2, 2, 2]);
}

#[test]
fn a_stop_around_a_change_of_the_key_leads_back_to_the_release_before() {
    let fleet = Fleet::new();
    fleet.ship(2, "*");
    fleet.pass(1);
    fleet.pass(2);
    fleet.rotate("key", "next", &[]);
    fleet.pass(1);
    fleet.by("next", "stop", &["tool", "a doubt"]);
    let said = fleet.pass(1);
    assert!(
        said.contains("runs release 1") && !said.contains("fault"),
        "{said}"
    );
    assert_eq!(fleet.work(1, 1), "release 1 x");
    // The second host comes only behind one more change of the key, and finds the way back there too.
    fleet.rotate("next", "third", &[]);
    let said = fleet.pass(2);
    assert!(
        said.contains("runs release 1") && !said.contains("fault"),
        "{said}"
    );
    assert_eq!(fleet.work(2, 1), "release 1 x");
    fleet.ship_by("third", 4, "*");
    fleet.round();
    assert_eq!(fleet.runs(), [4, 4, 4, 4, 4]);
}

#[test]
fn a_new_key_by_setup_holds_against_every_word_of_a_stolen_one() {
    let fleet = Fleet::new();
    let host = &fleet.host;
    let old = fleet.old_key();
    fleet.publish("freeze", &["the key is stolen"]);
    fleet.round();
    // The thief leads the hosts to a key of his own and signs a head far above the publisher's.
    let thief = host.ok(&["key", &host.path("thief")]);
    let head = host.dir.join("channel/head.json");
    let mut his = body(&head);
    his["serial"] = 1000.into();
    his["frozen"] = Value::Null;
    fs::write(
        &head,
        sealed(host, &his.to_string(), &[("signature", "key")]),
    )
    .unwrap();
    fleet.pass(1);
    fleet.pass(2);
    let led = json!({"source": host.path("channel"), "old": old, "new": thief}).to_string();
    let led = sealed(host, &led, &[("old", "key"), ("new", "thief")]);
    let object = host.dir.join(format!("channel/keys/{old}.json"));
    directory(object.parent().unwrap()).unwrap();
    fs::write(&object, &led).unwrap();
    fleet.pass(2);
    assert_eq!(fleet.key_of(2), thief);
    assert!(text(&fleet.call("advance", &[]).stderr).contains("someone else holds the key"));
    let new = host.ok(&["key", &host.path("next")]);
    let refused = fleet.try_rotate("key", "next", &[]);
    assert!(
        text(&refused.stderr).contains("it leads from the old key to"),
        "{refused:?}"
    );
    // Reports are no ground to wait here.
    fs::remove_file(host.dir.join("channel/hosts/h4.json")).unwrap();
    let out = fleet.try_rotate("key", "next", &["--stolen"]);
    assert!(out.status.success(), "{out:?}");
    assert!(
        text(&out.stdout).contains("by an object that the old key signed"),
        "{out:?}"
    );
    let keys = fs::read_dir(object.parent().unwrap()).unwrap().count();
    assert_eq!((keys, fs::read_to_string(&object).unwrap()), (1, led));
    assert!(body(&head)["serial"].as_u64().unwrap() > 1000);
    // The store keeps its name, its campaign, its freeze and the greatest serial.
    let seen = |n: u32| {
        let at = host.dir.join(format!("store-{n}/joins/head"));
        fs::read_to_string(at).unwrap().parse::<u64>().unwrap()
    };
    assert_eq!(seen(1), 1000);
    let said = fleet.says();
    assert!(
        said.contains("h2: last pass") && said.contains("NOT ON THE PRESENT KEY"),
        "{said}"
    );
    fs::rename(&head, head.with_extension("away")).unwrap();
    for n in 1..=5 {
        let before = seen(n);
        let store = host.path(&format!("store-{n}"));
        let words = [
            "--no-units",
            "--top",
            &store,
            "setup",
            &host.path("channel.json"),
        ];
        host.command().args(words).output().unwrap();
        assert_eq!((seen(n), fleet.key_of(n)), (before, new.clone()));
        let config = json_at(&host.dir.join(format!("store-{n}/config.json")));
        assert_eq!(config["host"], format!("h{n}"));
        let frozen = host.dir.join(format!("store-{n}/joins/frozen")).exists();
        // The thief's head had ended the freeze at the first two.
        assert_eq!(frozen, n > 2);
    }
    fs::rename(head.with_extension("away"), &head).unwrap();
    for n in 1..=5 {
        let said = fleet.pass(n);
        assert!(said.contains("the channel is frozen since"), "{said}");
        assert!(!said.contains("fault"), "{said}");
        assert_eq!(fleet.key_of(n), new);
        assert!(seen(n) > 1000);
    }
    let good = fs::read(&head).unwrap();
    let mut his = body(&head);
    his["serial"] = 9000.into();
    fs::write(
        &head,
        sealed(host, &his.to_string(), &[("signature", "key")]),
    )
    .unwrap();
    for n in 1..=5 {
        assert!(fleet
            .pass(n)
            .contains("the channel's head is not signed by the publisher"));
    }
    fs::write(&head, good).unwrap();
    fleet.by("next", "lift", &[]);
    fleet.ship_by("next", 2, "*");
    fleet.round();
    assert_eq!(fleet.runs(), [2, 2, 2, 2, 2]);
}

#[test]
fn a_stolen_keys_releases_are_signed_anew_only_where_the_publishers_head_names_them() {
    let fleet = Fleet::new();
    let host = &fleet.host;
    let tool = host.dir.join("channel/tool");
    let forge = |path: &Path, digit: &str| {
        let mut his = body(path);
        his["release"]["digest"] = digit.repeat(64).into();
        fs::write(
            path,
            sealed(host, &his.to_string(), &[("signature", "key")]),
        )
        .unwrap();
    };
    // One in the place of a release that the head names, and one of a kit that it does not name.
    let release = tool.join("releases/1.json");
    let good = fs::read(&release).unwrap();
    forge(&release, "a");
    let more = host.dir.join("channel/more");
    directory(&more).unwrap();
    let mut his = body(&tool.join("latest.json"));
    his["release"]["kit"] = "more".into();
    let his = sealed(host, &his.to_string(), &[("signature", "key")]);
    fs::write(more.join("latest.json"), &his).unwrap();
    host.ok(&["key", &host.path("next")]);
    let out = fleet.try_rotate("key", "next", &["--stolen"]);
    assert!(!out.status.success(), "{out:?}");
    assert!(
        text(&out.stderr)
            .contains("tool: releases/1 holds another tree than the publisher's head names"),
        "{out:?}"
    );
    assert!(
        text(&out.stdout).contains("more: the head does not name it"),
        "{out:?}"
    );
    assert_eq!(fs::read_to_string(more.join("latest.json")).unwrap(), his);
    // Without the forged one the same tree goes out again, under a number that each host takes.
    let forged = fs::read(&release).unwrap();
    fs::remove_file(&release).unwrap();
    let head = fs::read(host.dir.join("channel/head.json")).unwrap();
    assert!(fleet
        .ship_by("next", 1, "*")
        .contains("tool release 2 on trial"));
    fs::write(host.dir.join("channel/head.json"), head).unwrap();
    fs::write(&release, forged).unwrap();
    // The true release again, and a forged newest one, which gives way to what stands.
    fs::write(&release, good).unwrap();
    forge(&tool.join("latest.json"), "b");
    let out = fleet.try_rotate("key", "next", &["--stolen"]);
    assert!(out.status.success(), "{out:?}");
    let digest = body(&release)["release"]["digest"].clone();
    assert_eq!(body(&tool.join("latest.json"))["release"]["digest"], digest);
    assert!(
        text(&out.stdout).contains(digest.as_str().unwrap()),
        "{out:?}"
    );
}

#[test]
fn the_key_stays_while_a_hosts_report_shows_that_it_would_not_follow() {
    let fleet = Fleet::new();
    let host = &fleet.host;
    let report = host.dir.join("channel/hosts/h3.json");
    let good = fs::read(&report).unwrap();
    host.ok(&["key", &host.path("next")]);
    let before = |name: &str| fs::read(host.dir.join(name)).unwrap();
    let kept = [
        "channel/head.json",
        "channel/tool/latest.json",
        "channel.json",
    ]
    .map(before);
    for (field, value, why) in [
        ("key", Value::Null, "h3: its store is an earlier build"),
        ("at", ago(25).into(), "h3: no report since"),
        (
            "faults",
            json!({"key": ["then", "AccessDenied"]}),
            "h3: it cannot look for a new key: AccessDenied",
        ),
    ] {
        fs::write(&report, &good).unwrap();
        change(&report, |report| report[field] = value.clone());
        let out = fleet.try_rotate(
            "key",
            "next",
            &["--gone", "h2 h4", "--why", "they are away"],
        );
        assert!(!out.status.success(), "{why}: {out:?}");
        assert!(text(&out.stderr).contains(why), "{why}: {out:?}");
        assert!(!host.dir.join("channel/keys").exists(), "{why}");
        let now = [
            "channel/head.json",
            "channel/tool/latest.json",
            "channel.json",
        ]
        .map(before);
        assert_eq!(now, kept, "{why}");
    }
    change(&report, |report| {
        report.as_object_mut().unwrap().remove("key");
    });
    assert!(fleet.says().contains("an earlier build that names no key"));
    fs::write(&report, "{").unwrap();
    let out = fleet.try_rotate("key", "next", &[]);
    assert!(
        text(&out.stderr).contains("a report does not read: hosts/h3.json"),
        "{out:?}"
    );
    let out = fleet.try_rotate("key", "next", &["--gone", "h3", "--why", "it is away"]);
    assert!(out.status.success(), "{out:?}");
}

#[test]
fn a_channel_without_a_head_gets_the_new_key_and_its_first_head_later() {
    let fleet = Fleet { host: Host::bare() };
    fleet.add(1, "channel.json");
    fleet.host.ship("echo release 1 \"$@\"");
    fleet.pass(1);
    let new = fleet.rotate("key", "next", &[]);
    assert!(!fleet.host.dir.join("channel/head.json").exists());
    let said = fleet.pass(1);
    assert!(
        said.contains("runs release 1, the newest") && !said.contains("fault"),
        "{said}"
    );
    assert_eq!(fleet.key_of(1), new);
    // The first head names the newest release by its number, so that one is under the new key too.
    fleet.by("next", "sign", &["tool"]);
    fleet.ship_by("next", 2, "*");
    assert!(fleet.pass(1).contains("runs release 2, the newest"));
}

/// A full disk or a closed directory keeps the first frozen head off the host's records.
#[test]
fn a_freeze_holds_for_the_pass_that_cannot_save_it() {
    let whole = counted();
    let tick = ("ops/tick", TICK);
    whole.ship(&[("LEAD.md", "read this\n"), tick]);
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    whole.test("ready", "echo at work; exit 1");
    whole.ship(&[("LEAD.md", "read two\n"), tick]);
    assert!(whole
        .host
        .pass()
        .contains("wait for a moment that cuts nothing"));
    whole.publish(&["freeze", "a doubt"]);
    script(
        &whole.host.dir.join("store/checks/whole/camp/ready"),
        "exit 0",
    );
    let joins = whole.host.dir.join("store/joins");
    fs::set_permissions(&joins, Permissions::from_mode(0o500)).unwrap();
    let said = whole.host.pass();
    assert!(!joins.join("frozen").exists(), "{said}");
    assert_eq!(whole.read("LEAD.md"), "read this\n", "{said}");
    fs::set_permissions(&joins, Permissions::from_mode(0o700)).unwrap();
    whole.publish(&["lift"]);
    whole.host.pass();
    assert_eq!(whole.read("LEAD.md"), "read two\n");
}

/// Each call saves its head beside the key and fails at the write of the channel.
#[test]
fn a_call_that_did_not_reach_the_channel_is_finished_by_its_retry() {
    let fleet = Fleet::new();
    let channel = fleet.host.dir.join("channel");
    let head = || body(&channel.join("head.json"));
    let twice = |word: &str, words: &[&str]| {
        let before = head()["serial"].clone();
        fs::set_permissions(&channel, Permissions::from_mode(0o500)).unwrap();
        let out = fleet.call(word, words);
        assert!(!out.status.success(), "{word}: {out:?}");
        fs::set_permissions(&channel, Permissions::from_mode(0o700)).unwrap();
        assert_eq!(head()["serial"], before, "{word}");
        let said = fleet.publish(word, words);
        assert_ne!(head()["serial"], before, "{word}: {said}");
        said
    };
    let staged = || head()["kits"]["tool"]["staged"].clone();
    let tree = fleet.host.dir.join("retried");
    script(&tree.join("bin/tool"), "echo release retried");
    let words = [
        "tool",
        "v1",
        tree.to_str().unwrap(),
        "says",
        "--stages",
        "h1 / *",
    ];
    twice("ship", &words);
    assert_eq!(staged()["release"]["generation"], 2);
    twice("stop", &["tool", "a doubt"]);
    assert!(staged().is_null());
    twice("freeze", &["a doubt"]);
    assert!(head()["frozen"].is_object());
    let said = twice("lift", &[]);
    assert!(said.contains("lifted"), "{said}");
    assert!(head()["frozen"].is_null());
    twice("sign", &[]);
    // With nothing left to publish, a further call signs none.
    let serial = head()["serial"].clone();
    assert!(fleet.publish("lift", &[]).contains("no freeze stands"));
    assert!(!fleet.call("stop", &["tool", "a doubt"]).status.success());
    assert_eq!(head()["serial"], serial);
}

#[test]
fn a_stage_ends_where_each_host_that_it_names_is_removed_and_the_last_one_needs_a_use() {
    let fleet = Fleet::new();
    fleet.ship(2, "h1 / *");
    assert!(fleet.on(1, &["remove"]).status.success());
    let said = fleet.advance();
    assert!(said.contains("release 2 goes on to *"), "{said}");
    for n in 2..=5 {
        assert!(fleet.on(n, &["remove"]).status.success());
    }
    let said = fleet.advance();
    assert!(said.contains("no host with tool has reported"), "{said}");
    // One stage that is the last one as well.
    fleet.add(2, "channel.json");
    fleet.ship(3, "h2");
    assert!(fleet.on(2, &["remove"]).status.success());
    let said = fleet.advance();
    assert!(said.contains("no host with tool has reported"), "{said}");
    fleet.add(2, "channel.json");
    fleet.work(2, 5);
    fleet.pass(2);
    assert!(fleet.advance().contains("release 3 stands"));
}

/// The second channel stands at the tree from an earlier shipment, which had one check less.
#[test]
fn a_channel_at_the_same_tree_with_fewer_checks_ends_no_trial_of_another() {
    let fleet = Fleet { host: Host::bare() };
    let host = &fleet.host;
    directory(host.dir.join("other")).unwrap();
    fs::copy(host.dir.join("channel.json"), host.dir.join("other.json")).unwrap();
    change(&host.dir.join("other.json"), |channel| {
        channel["source"] = host.path("other").into()
    });
    fleet.add(1, "channel.json");
    fleet.add(2, "other.json");
    let both = format!("{},{}", host.path("channel.json"), host.path("other.json"));
    let key = host.path("key");
    let call = |word: &str, places: &str, more: &[&str]| {
        let words = [&[word, places, &key][..], more].concat();
        host.command().args(words).output().unwrap()
    };
    let tree = host.dir.join("same");
    script(&tree.join("bin/tool"), "echo release one");
    script(&tree.join(".kit/checks/more"), "true");
    let tree = tree.to_str().unwrap();
    assert!(call("ship", &both, &["tool", "v1", tree, "says"])
        .status
        .success());
    assert!(call("sign", &both, &["tool"]).status.success());
    for n in [1, 2] {
        fleet.pass(n);
    }
    // The call reaches the first channel alone, and its stage is every host of both.
    let words = ["tool", "v1", tree, "says,more"];
    let stages = ["--urgent", "a made reason", "--uses", "1"];
    let releases = host.dir.join("other/tool/releases");
    fs::set_permissions(&releases, Permissions::from_mode(0o500)).unwrap();
    let out = call("ship", &both, &[&words[..], &stages].concat());
    assert!(!out.status.success(), "{out:?}");
    fs::set_permissions(&releases, Permissions::from_mode(0o700)).unwrap();
    let round = || {
        for n in [1, 2] {
            fleet.pass(n);
            fleet.work(n, 1);
            fleet.pass(n);
        }
    };
    round();
    let said = text(&call("advance", &both, &[]).stdout);
    assert!(said.contains("release 2 waits at *: h2: "), "{said}");
    let words = [&words[..], &stages].concat();
    assert!(call("ship", &both, &words).status.success());
    round();
    let said = text(&call("advance", &both, &[]).stdout);
    assert_eq!(said.matches("release 2 stands").count(), 2, "{said}");
}

/// The verifier is away while release 2 arrives, and the campaign then revises release 1.
fn revised_behind_an_arrival() -> Whole {
    let whole = counted();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    let verify = whole.host.dir.join("store/checks/whole/camp/verify");
    let away = verify.with_extension("away");
    fs::rename(&verify, &away).unwrap();
    whole.ship(&[lead, tick, ("a", "1"), ("b", "2")]);
    whole.host.pass();
    fs::rename(&away, &verify).unwrap();
    fs::write(whole.at("a"), "mine").unwrap();
    whole
}

#[test]
fn a_revision_of_an_earlier_release_is_no_use_of_the_one_on_trial() {
    let whole = revised_behind_an_arrival();
    // Without the freeze the next pass takes the release on trial.
    whole.publish(&["freeze", "a doubt"]);
    whole.revise();
    fs::write(whole.at("ops/state/rows"), "ended\n".repeat(9)).unwrap();
    let said = whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("b")], ["mine", "1"], "{said}");
    assert!(
        said.contains("on trial here: the campaign runs its own revision of release 1"),
        "{said}"
    );
    // The same for a revision of that revision.
    fs::write(whole.at("a"), "mine again").unwrap();
    whole.revise();
    whole.host.pass();
    whole.publish(&["lift"]);
    let said = whole.publish(&["advance"]);
    assert!(
        said.contains("release 2 waits at made-host: made-host: the campaign runs its own"),
        "{said}"
    );
    let said = whole.host.pass();
    assert_eq!(
        [whole.read("a"), whole.read("b")],
        ["mine again", "2"],
        "{said}"
    );
    // The next release goes on trial with the change in it.
    let files = [("LEAD.md", "read this\n"), ("ops/tick", TICK)];
    whole.ship(&[&files[..], &[("a", "1"), ("b", "3")]].concat());
    let said = whole.host.pass();
    assert!(said.contains("release 3 passed its trial here"), "{said}");
    assert_eq!([whole.read("a"), whole.read("b")], ["mine again", "3"]);
}

#[test]
fn a_freeze_leaves_a_campaign_the_revision_of_what_it_runs_behind_an_arrival() {
    let whole = revised_behind_an_arrival();
    whole.publish(&["freeze", "a doubt"]);
    whole.host.pass();
    whole.revise();
    let said = whole.host.pass();
    let record = whole.host.dir.join("store/lays/whole.camp.json");
    let held: Value = serde_json::from_slice(&fs::read(record).unwrap()).unwrap();
    assert_eq!(held["generation"], 2001, "{said}");
    assert_eq!([whole.read("a"), whole.read("b")], ["mine", "1"], "{said}");
}

/// A kill between the checks and the lay leaves the files of the release before. Rejects a trial whose rest begins
/// with the checks.
#[test]
fn a_release_whose_files_were_not_laid_is_not_at_rest() {
    let fleet = pages(&[&["one"], &["two"]]);
    let stages = ["--stages", "h1 / *", "--rest", "60"];
    assert!(fleet.ship_page("first", &stages).status.success());
    fleet.pass(1);
    let record = fleet.host.dir.join("store-1/lays/one.page.json");
    let page = fleet.host.dir.join("text/one/page/PAGE.md");
    let before = [&record, &page].map(|path| fs::read(path).unwrap());
    fleet.age(1, 61);
    fleet.pass(1);
    assert!(fleet.advance().contains("page release 1 goes on to *"));
    fleet.pass(2);
    fleet.age(2, 61);
    fleet.pass(2);
    assert!(fleet.advance().contains("page release 1 stands"));
    assert!(fleet.ship_page("second", &stages).status.success());
    fleet.pass(1);
    for (path, bytes) in [&record, &page].into_iter().zip(before) {
        fs::write(path, bytes).unwrap();
    }
    fleet.publish("freeze", &["a doubt"]);
    fleet.pass(1);
    fleet.age(1, 61);
    fleet.pass(1);
    fleet.publish("lift", &[]);
    let said = fleet.advance();
    assert!(
        said.contains("page release 2 waits at h1: h1: its files are not laid"),
        "{said}"
    );
    fleet.pass(1);
    assert_eq!(fleet.page("one"), "second");
}

/// Rejects a publisher that counts each entry under `hosts/` for a host.
#[test]
fn the_unfinished_report_of_a_killed_pass_is_no_second_host() {
    let host = Host::new();
    host.ship("echo release 1");
    host.pass();
    let reports = host.dir.join("channel/hosts");
    let report = fs::read(reports.join("made-host.json")).unwrap();
    fs::write(reports.join("made-host.json.new-4711"), report).unwrap();
    host.ship("echo release 2");
    host.pass();
    assert_eq!(host.start(), "release 2");
}

/// A publisher with the old key and the old file, whose reads of one object fail.
#[test]
fn a_failed_read_of_a_new_key_or_of_the_head_stops_a_call_of_the_publisher() {
    let fleet = Fleet::new();
    let host = &fleet.host;
    let head = host.dir.join("channel/head.json");
    let closed = |path: &Path, mode: u32| {
        fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
    };
    // The next head would replace one that the publisher has not read.
    fleet.publish("freeze", &["a doubt"]);
    let good = fs::read(&head).unwrap();
    closed(&head, 0);
    let out = fleet.call("lift", &[]);
    assert!(!out.status.success(), "{out:?}");
    closed(&head, 0o600);
    assert_eq!(fs::read(&head).unwrap(), good, "{out:?}");
    fs::copy(host.dir.join("channel.json"), host.dir.join("copy.json")).unwrap();
    fleet.rotate("key", "next", &[]);
    let good = fs::read(&head).unwrap();
    let keys = host.dir.join("channel/keys");
    closed(&keys, 0);
    let words = ["advance", &host.path("copy.json"), &host.path("key")];
    let out = host.command().args(words).output().unwrap();
    closed(&keys, 0o700);
    assert_eq!(fs::read(&head).unwrap(), good, "{out:?}");
    assert!(text(&out.stderr).contains("Permission denied"), "{out:?}");
}

/// S3 refuses a range of an object that holds nothing.
#[test]
fn an_empty_object_in_the_place_of_a_new_key_or_of_the_head_counts_for_nothing() {
    let host = Host::bare();
    let root = host.dir.join("s3");
    directory(&root).unwrap();
    script(&host.dir.join("bin/aws"), AWS);
    let old = json_at(&host.dir.join("channel.json"))["key"].clone();
    change(&host.dir.join("channel.json"), |channel| {
        channel["source"] = "s3://made/channel".into()
    });
    let sign = || {
        let path = format!("{}:{}", host.path("bin"), std::env::var("PATH").unwrap());
        let mut command = host.command();
        command.env("PATH", path).env("MADE_S3", &root);
        command.env("MADE_HOLD", "none").env("MADE_RACE", "none");
        let words = ["sign", &host.path("channel.json"), &host.path("key")];
        let out = command.args(words).output().unwrap();
        assert!(out.status.success(), "{out:?}");
    };
    sign();
    let place = root.join("made/channel");
    let key = place.join(format!("keys/{}.json", old.as_str().unwrap()));
    directory(place.join("keys")).unwrap();
    for empty in [key, place.join("head.json")] {
        fs::write(&empty, "").unwrap();
        sign();
    }
    assert_eq!(body(&place.join("head.json"))["serial"], 3);
}

#[test]
fn a_stop_that_does_not_read_in_one_channel_holds_the_trial_in_the_other() {
    let fleet = Fleet { host: Host::bare() };
    let host = &fleet.host;
    directory(host.dir.join("other")).unwrap();
    fs::copy(host.dir.join("channel.json"), host.dir.join("other.json")).unwrap();
    change(&host.dir.join("other.json"), |channel| {
        channel["source"] = host.path("other").into()
    });
    fleet.add(1, "channel.json");
    fleet.add(2, "other.json");
    let (one, other) = (host.path("channel.json"), host.path("other.json"));
    let both = format!("{one},{other}");
    let key = host.path("key");
    let call = |word: &str, places: &str, more: &[&str]| {
        host.ok(&[&[word, places, &key][..], more].concat())
    };
    let ship = |n: u32, more: &[&str]| {
        let tree = host.made(&format!("both-{n}"), &format!("echo release {n}"));
        let words = ["tool", "v1", &tree, "says"];
        call("ship", &both, &[&words[..], more].concat());
    };
    ship(1, &[]);
    call("sign", &both, &["tool"]);
    ship(2, &["--stages", "h1 / *", "--uses", "1"]);
    call("stop", &other, &["tool", "a doubt"]);
    fleet.pass(1);
    fleet.work(1, 1);
    fleet.pass(1);
    let object = host.dir.join("other/tool/releases/2.json");
    fs::set_permissions(&object, Permissions::from_mode(0o000)).unwrap();
    let said = call("advance", &both, &[]);
    assert!(said.contains("stopped release 2 does not read"), "{said}");
    fs::set_permissions(&object, Permissions::from_mode(0o600)).unwrap();
    let said = call("advance", &both, &[]);
    assert!(said.contains("release 2 is stopped: a doubt"), "{said}");
}

/// An earlier build of the publisher took a kit of such a name. The case lays its release by hand.
#[test]
fn a_kit_with_the_name_of_a_place_of_the_channel_is_refused_and_stops_a_change_of_the_key() {
    let host = Host::new();
    host.ship("echo release one");
    host.pass();
    let (place, key, next) = (
        host.path("channel.json"),
        host.path("key"),
        host.path("next"),
    );
    host.ok(&["key", &next]);
    let channel = host.dir.join("channel");
    let tree = host.made("placed", "echo release placed");
    let bytes = || {
        let read = |name: &str| fs::read(host.dir.join(name)).unwrap();
        [read("channel.json"), read("channel/tool/latest.json")]
    };
    let before = bytes();
    // The report of a host with this name is no release.
    fs::copy(
        channel.join("hosts/made-host.json"),
        channel.join("hosts/latest.json"),
    )
    .unwrap();
    for name in ["checks", "hosts", "keys", "revisions", "urgent"] {
        let words = ["ship", &place, &key, name, "v1", &tree, "says"];
        let out = host.command().args(words).output().unwrap();
        assert!(!out.status.success(), "{name}: {out:?}");
        let why = format!("the channel keeps its own objects under {name}/");
        assert!(text(&out.stderr).contains(&why), "{out:?}");
        let mut parcel = body(&channel.join("tool/latest.json"));
        parcel["release"]["kit"] = name.into();
        let object = channel.join(name).join("latest.json");
        let earlier = fs::read(&object).ok();
        directory(object.parent().unwrap()).unwrap();
        let signed = sealed(&host, &parcel.to_string(), &[("signature", "key")]);
        fs::write(&object, signed).unwrap();
        let words = ["rotate", &place, &key, &next];
        let out = host.command().args(words).output().unwrap();
        assert!(!out.status.success(), "{name}: {out:?}");
        let said = text(&out.stderr);
        assert!(said.contains("nothing is changed"), "{said}");
        assert!(said.contains(&format!("a kit named {name}")), "{said}");
        assert_eq!(bytes(), before, "{name}");
        match earlier {
            Some(earlier) => fs::write(&object, earlier).unwrap(),
            None => fs::remove_file(&object).unwrap(),
        }
    }
    host.ok(&["rotate", &place, &key, &next]);
}

/// Release 1 stands with the campaign's own `a` in it, and release 2 is on trial with that change carried into it.
fn carried_into_a_trial() -> (Whole, String) {
    let whole = counted();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1"), ("c", "1")]);
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    whole.host.config(0, 0);
    // A second host with the kit keeps the release from being the last stage of the one host.
    let report =
        json!({"host": "other", "at": ago(0), "head": 1, "frozen": null, "kits": ["camp"]});
    let place = whole.host.dir.join("channel/hosts/other.json");
    fs::write(place, report.to_string()).unwrap();
    fs::write(whole.at("a"), "mine").unwrap();
    whole.revise();
    let tree = whole.host.dir.join("carried");
    script(&tree.join(".kit/checks/reads"), "test -s \"$TREE/LEAD.md\"");
    script(&tree.join("ops/tick"), TICK);
    for (path, body) in [lead, ("a", "1"), ("b", "2"), ("c", "1")] {
        fs::write(tree.join(path), body).unwrap();
    }
    let tree = tree.to_str().unwrap().to_owned();
    let words = ["ship", "camp", "v1", &tree, "reads"];
    whole.publish(&[&words[..], &["--stages", "made-host / *"]].concat());
    let said = whole.host.pass();
    assert!(said.contains("holds release 2 in this"), "{said}");
    (whole, tree)
}

#[test]
fn a_stop_of_a_widened_trial_keeps_the_last_tree_that_stood_and_the_campaigns_changes() {
    let (whole, tree) = carried_into_a_trial();
    // The campaign makes one change and takes another back while the first trial runs, and one more in the second.
    fs::write(whole.at("c"), "mine too").unwrap();
    whole.revise();
    fs::write(whole.at("a"), "1").unwrap();
    whole.revise();
    let words = ["ship", "camp", "v1", &tree, "reads", "--urgent", "a rush"];
    let said = whole.publish(&words);
    assert!(said.contains("release 3 on trial at *"), "{said}");
    let said = whole.host.pass();
    assert!(said.contains("holds release 3 in this"), "{said}");
    let all = || ["a", "b", "c", "LEAD.md"].map(|path| whole.read(path));
    assert_eq!(all(), ["1", "2", "mine too", "read this\n"]);
    fs::write(whole.at("LEAD.md"), "read mine\n").unwrap();
    whole.revise();
    whole.publish(&["stop", "camp", "a doubt"]);
    let said = whole.host.pass();
    assert_eq!(all(), ["1", "1", "mine too", "read mine\n"], "{said}");
    // The way back is a tree to go back to, with what the campaign changed behind it.
    fs::write(whole.at("c"), "mine again").unwrap();
    whole.revise();
    let words = [
        "ship",
        "camp",
        "v1",
        &tree,
        "reads",
        "--urgent",
        "once more",
    ];
    whole.publish(&words);
    let said = whole.host.pass();
    assert_eq!(all(), ["1", "2", "mine again", "read mine\n"], "{said}");
    whole.publish(&["stop", "camp", "a doubt"]);
    let said = whole.host.pass();
    assert_eq!(all(), ["1", "1", "mine again", "read mine\n"], "{said}");
}

#[test]
fn a_stop_of_a_trial_that_took_the_place_of_another_brings_back_no_file_of_either() {
    let (whole, _) = carried_into_a_trial();
    let next = whole.host.dir.join("next-tree");
    script(&next.join(".kit/checks/reads"), "test -s \"$TREE/LEAD.md\"");
    script(&next.join("ops/tick"), TICK);
    for (path, body) in [
        ("LEAD.md", "read three\n"),
        ("a", "1"),
        ("b", "3"),
        ("c", "1"),
    ] {
        fs::write(next.join(path), body).unwrap();
    }
    let next = next.to_str().unwrap();
    whole.publish(&["ship", "camp", "v1", next, "reads", "--urgent", "a rush"]);
    let all = || ["a", "b", "c", "LEAD.md"].map(|path| whole.read(path));
    let said = whole.host.pass();
    assert_eq!(all(), ["mine", "3", "1", "read three\n"], "{said}");
    fs::write(whole.at("c"), "mine too").unwrap();
    whole.revise();
    // The one ahead of it ran here, so its own files come back first.
    whole.publish(&["stop", "camp", "3", "a doubt"]);
    let said = whole.host.pass();
    assert_eq!(all(), ["mine", "2", "mine too", "read this\n"], "{said}");
    whole.publish(&["stop", "camp", "2", "a doubt"]);
    let said = whole.host.pass();
    assert_eq!(all(), ["mine", "1", "mine too", "read this\n"], "{said}");
}

impl Whole {
    /// The next pass reads the campaign's files again. AGED says that they have read the same for an hour.
    fn look(&self, aged: bool) -> String {
        let store = self.host.dir.join("store");
        if aged {
            let record = store.join("lays/whole.camp.json");
            change(&record, |held| held["changed_at"] = ago(60).into());
        }
        change(&store.join("state.json"), |state| {
            state["read_at"] = "".into()
        });
        self.host.pass()
    }

    /// The generation that the store has for this campaign, laid or not.
    fn desired(&self) -> u64 {
        let said = self
            .host
            .ok(&["status", "--json", &self.host.path("store")]);
        let data: Value = serde_json::from_str(&said).unwrap();
        let mut rows = data["campaigns"].as_array().unwrap().iter();
        let row = rows.find(|row| row["subscription"]["kit"] == "camp");
        row.unwrap()["desired"].as_u64().unwrap()
    }
}

/// The campaign changes a file, and takes the change of another back, between the copy for its revision and the lay. The
/// second host comes from a build that kept no note of its copies.
#[test]
fn a_change_behind_the_copy_for_a_revision_stays_and_goes_into_the_next_one() {
    for noted in [true, false] {
        let whole = Whole::new();
        whole.renew(&[("revise_after_minutes", 30.into())]);
        let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
        whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
        whole.host.pass();
        let write = |a: &str, b: &str| {
            fs::write(whole.at("a"), a).unwrap();
            fs::write(whole.at("b"), b).unwrap();
        };
        write("mine", "mine");
        whole.revise();
        write("copied", "copied");
        whole.look(false);
        whole.look(true);
        write("later", "mine");
        if !noted {
            fs::remove_file(whole.host.dir.join("store/checks/whole/camp/revisions")).unwrap();
        }
        let said = whole.host.pass();
        assert_eq!([whole.read("a"), whole.read("b")], ["later", "mine"]);
        whole.look(false);
        whole.look(true);
        let next = whole.host.pass();
        assert!(
            next.contains("holds release 1 in this campaign's own revision 3")
                && !next.contains("changed by the campaign"),
            "{said}\n{next}"
        );
        let releases = whole.host.dir.join("store/store/whole.camp/releases");
        let tree = releases.join(whole.revision());
        let held = ["a", "b"].map(|path| fs::read_to_string(tree.join(path)).unwrap());
        assert_eq!(held, ["later", "mine"]);
        assert_eq!([whole.read("a"), whole.read("b")], held);
        let noted = whole.host.dir.join("store/checks/whole/camp/revisions");
        assert_eq!(json_at(&noted), json!({"1003": true}));
    }
}

/// Rejects a store that takes the publisher's release for a copy of the directory, by itself or joined to the campaign's
/// changes.
#[test]
fn a_release_that_changes_the_campaigns_file_waits_for_its_publisher_however_long_the_file_rests() {
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    for (joined, waits) in [(false, 2000), (true, 2001)] {
        let whole = Whole::new();
        whole.renew(&[("revise_after_minutes", 30.into())]);
        whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
        whole.host.pass();
        if joined {
            fs::write(whole.at("a"), "mine").unwrap();
            whole.revise();
        }
        fs::write(whole.at("b"), "mine").unwrap();
        whole.ship(&[lead, tick, ("a", "1"), ("b", "2")]);
        whole.host.pass();
        for aged in [false, true, false] {
            let said = whole.look(aged);
            assert!(
                said.contains("were not laid") && said.contains("both changed b"),
                "{said}"
            );
        }
        assert_eq!((whole.desired(), whole.read("b")), (waits, "mine".into()));
        // A later revision that fails its checks leaves the refused release in use, and its lay is tried again.
        let bad = whole.made(&[("LEAD.md", ""), tick]);
        let words = ["revise", "whole", "camp", bad.to_str().unwrap()];
        whole.host.top(&words, 0);
        change(&whole.host.dir.join("store/lays/whole.camp.json"), |held| {
            held["refusal"]["at"] = ago(120).into();
        });
        let said = whole.host.pass();
        assert!(said.contains("were not laid"), "{said}");
        assert_eq!(
            (whole.desired(), whole.read("b")),
            (waits + 1, "mine".into())
        );
    }
}

/// The directory holds a revision of release 1 under a number of release 2, and release 2 waits joined to it. Rejects a
/// store that tells the two apart by `bases` alone, which is lost here, or by a
/// later revision that failed its checks.
#[test]
fn a_joined_release_is_no_copy_where_the_record_of_the_bases_is_lost() {
    for later in [false, true] {
        let whole = Whole::new();
        let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
        whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
        whole.host.pass();
        let strict = whole.host.dir.join("strict");
        script(&strict, "! grep -q 2 \"$TREE/b\"");
        whole.renew(&[
            ("checks", json!({"reads": "strict"})),
            ("revise_after_minutes", 30.into()),
        ]);
        whole.ship(&[lead, tick, ("a", "1"), ("b", "2")]);
        assert!(whole.host.pass().contains("release 2 failed once"));
        fs::write(whole.at("a"), "mine").unwrap();
        whole.revise();
        fs::write(whole.at("b"), "mine").unwrap();
        script(&strict, "exit 0");
        whole.renew(&[]);
        let store = whole.host.dir.join("store");
        let record = store.join("lays/whole.camp.json");
        let held = json_at(&record);
        assert_eq!(
            [&held["generation"], &held["refusal"]["generation"]],
            [2001, 2002],
            "{held}"
        );
        if later {
            let bad = whole.made(&[("LEAD.md", ""), tick, ("b", "2")]);
            script(&strict, "test -s \"$TREE/LEAD.md\"");
            whole.renew(&[]);
            whole
                .host
                .top(&["revise", "whole", "camp", bad.to_str().unwrap()], 0);
            assert_eq!(json_at(&store.join("checks/whole/camp/spared"))[0], 2003);
        }
        fs::remove_file(store.join("checks/whole/camp/bases")).unwrap();
        change(&record, |held| held["refusal"]["at"] = ago(120).into());
        let said = whole.host.pass();
        assert!(said.contains("were not laid"), "{said}");
        assert_eq!(json_at(&record)["generation"], 2001);
    }
}

/// The campaign revises a release that was refused for one of its files, and changes that file again while the checks of
/// the revision run. Rejects a record of that release without its other file.
#[test]
fn a_revision_of_a_refused_release_waits_where_the_campaign_changed_its_file_again() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
    whole.host.pass();
    let (b, later) = (whole.at("b"), whole.host.path("later"));
    let again = format!("[ ! -e {later} ] || cp {later} {}", b.display());
    script(&whole.host.dir.join("reads"), &again);
    whole.renew(&[
        ("checks", json!({"reads": "reads"})),
        ("revise_after_minutes", 30.into()),
    ]);
    fs::write(&b, "mine").unwrap();
    whole.close("b", 0o644);
    whole.ship(&[lead, tick, ("a", "2"), ("b", "2")]);
    assert!(whole.host.pass().contains("both changed b"));
    fs::write(&later, "mine again").unwrap();
    whole.host.top(&["revise", "whole", "camp"], 0);
    let said = whole.host.pass();
    let waits = "release 2 in this campaign's own revision 1 were not laid";
    assert!(said.contains(waits), "{said}");
    assert!(said.contains("camp holds release 1, "), "{said}");
    assert_eq!([whole.read("a"), whole.read("b")], ["1", "mine again"]);
}

/// A tree that was given by hand brings files that the campaign does not have, so its refusal is a word to its giver.
#[test]
fn a_revision_given_by_hand_waits_where_the_campaign_changed_the_same_file() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
    whole.host.pass();
    whole.test("ready", "exit 1");
    let given = whole.made(&[lead, tick, ("a", "given"), ("b", "given")]);
    let words = ["revise", "whole", "camp", given.to_str().unwrap()];
    whole.host.top(&words, 0);
    fs::write(whole.at("a"), "mine").unwrap();
    script(
        &whole.host.dir.join("store/checks/whole/camp/ready"),
        "exit 0",
    );
    let said = whole.host.pass();
    assert!(said.contains("were not laid"), "{said}");
    assert_eq!([whole.read("a"), whole.read("b")], ["mine", "1"]);
}

/// The campaign takes its change back while the checks of its revision run, once behind the store's own copy and once
/// behind a call by hand. Rejects a lay that writes the copied change over it.
#[test]
fn a_change_that_the_campaign_takes_back_behind_the_copy_stays_back() {
    for by_hand in [false, true] {
        let whole = Whole::new();
        let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
        whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
        whole.host.pass();
        let (a, back) = (whole.at("a"), whole.host.path("back"));
        let takes_back = format!("[ ! -e {back} ] || cp {back} {}", a.display());
        script(&whole.host.dir.join("reads"), &takes_back);
        whole.renew(&[("checks", json!({"reads": "reads"}))]);
        fs::write(&a, "copied").unwrap();
        if by_hand {
            fs::write(&back, "1").unwrap();
            whole.host.top(&["revise", "whole", "camp"], 0);
        } else {
            whole.renew(&[("revise_after_minutes", 30.into())]);
            whole.look(false);
            whole.look(true);
            fs::write(&back, "1").unwrap();
            whole.host.pass();
        }
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{by_hand}: {said}");
        let holds = "own revision 1, with 1 changed by the campaign: a";
        assert!(said.contains(holds), "{by_hand}: {said}");
        if by_hand {
            whole.host.top(&["revise", "whole", "camp"], 0);
        } else {
            whole.look(true);
        }
        let said = whole.host.pass();
        let holds = said.contains("holds release 1 in this campaign's own revision 2");
        assert!(holds && !said.contains("changed by"), "{by_hand}: {said}");
        assert_eq!(whole.read("a"), "1", "{by_hand}: {said}");
    }
}

/// The copy lacks a file that the campaign had removed, and the campaign brings the file back ahead of the lay. In the
/// second case a release arrives ahead of the next revision, and in the last two the campaign has a list that lacks the
/// file. Rejects a record that forgets such a file at its next look.
#[test]
fn a_file_that_the_campaign_brings_back_behind_the_copy_goes_into_the_next_revision() {
    for (release, listed) in [(false, false), (true, false), (false, true), (true, true)] {
        let whole = Whole::new();
        if listed {
            whole.list("LEAD.md\nops/tick\na\n");
        }
        whole.renew(&[("revise_after_minutes", 30.into())]);
        let tick = ("ops/tick", TICK);
        let ship = |lead: &str| whole.ship(&[("LEAD.md", lead), tick, ("a", "1"), ("b", "1")]);
        ship("read this\n");
        whole.host.pass();
        fs::remove_file(whole.at("b")).unwrap();
        whole.look(false);
        whole.look(true);
        fs::write(whole.at("b"), "1").unwrap();
        whole.close("b", 0o644);
        whole.host.pass();
        if release {
            ship("read two\n");
            let said = whole.host.pass();
            assert_eq!(whole.read("LEAD.md"), "read two\n", "{said}");
        }
        let said = whole.look(false);
        let changed = said.contains("with 1 changed by the campaign: b");
        assert!(changed, "{release} {listed}: {said}");
        whole.look(true);
        let said = whole.host.pass();
        assert!(!said.contains("changed by"), "{release}: {said}");
        let releases = whole.host.dir.join("store/store/whole.camp/releases");
        let held = fs::read_to_string(releases.join(whole.revision()).join("b"));
        assert_eq!((held.unwrap(), whole.read("b")), ("1".into(), "1".into()));
    }
}

/// The campaign brings a file back behind the copy and then puts a file in the place of its directory. Rejects a release
/// that is refused for a path that it does not have.
#[test]
fn a_file_brought_back_and_gone_again_stops_no_later_release() {
    let whole = Whole::new();
    whole.renew(&[("revise_after_minutes", 30.into())]);
    let tick = ("ops/tick", TICK);
    whole.ship(&[("LEAD.md", "read this\n"), tick, ("d/x", "1")]);
    whole.host.pass();
    fs::remove_file(whole.at("d/x")).unwrap();
    whole.look(false);
    whole.look(true);
    fs::write(whole.at("d/x"), "1").unwrap();
    let said = whole.host.pass();
    assert!(
        said.contains("with 1 changed by the campaign: d/x"),
        "{said}"
    );
    fs::remove_dir_all(whole.at("d")).unwrap();
    fs::write(whole.at("d"), "a file").unwrap();
    whole.ship(&[("LEAD.md", "read two\n"), tick, ("d/x", "1")]);
    let said = whole.host.pass();
    assert_eq!(whole.read("LEAD.md"), "read two\n", "{said}");
    assert_eq!(whole.read("d"), "a file");
}

/// `ready` keeps the files of a tree that was given by hand back, and the campaign revises that tree. Rejects a store that
/// takes such a revision for a copy of the directory, which lacks those files.
#[test]
fn a_revision_of_a_given_tree_that_is_not_laid_brings_the_files_of_that_tree() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1"), ("b", "1")]);
    whole.host.pass();
    whole.test("ready", "exit 1");
    let given = whole.made(&[lead, tick, ("a", "given"), ("b", "1")]);
    let words = ["revise", "whole", "camp", given.to_str().unwrap()];
    whole.host.top(&words, 0);
    fs::write(whole.at("b"), "mine").unwrap();
    whole.host.top(&["revise", "whole", "camp"], 0);
    assert_eq!([whole.read("a"), whole.read("b")], ["1", "mine"]);
    script(
        &whole.host.dir.join("store/checks/whole/camp/ready"),
        "exit 0",
    );
    let said = whole.host.pass();
    assert!(
        said.contains("own revision 2") && !said.contains("changed by"),
        "{said}"
    );
    assert_eq!([whole.read("a"), whole.read("b")], ["given", "mine"]);
}

/// A copy that was killed ahead of its entry noted the number that the tree given by hand gets. Rejects a lay that leaves
/// the files of that tree out.
#[test]
fn a_given_tree_is_laid_also_under_the_number_of_a_copy_that_was_killed() {
    let whole = Whole::new();
    whole.renew(&[("revise_after_minutes", 30.into())]);
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1")]);
    whole.host.pass();
    let revisions = whole.host.dir.join("store/checks/whole/camp/revisions");
    fs::write(revisions, "{\"1001\": true}").unwrap();
    let given = whole.made(&[lead, tick, ("a", "given")]);
    let words = ["revise", "whole", "camp", given.to_str().unwrap()];
    let said = whole.host.top(&words, 0);
    assert!(said.contains("own revision 1"), "{said}");
    assert_eq!(whole.read("a"), "given", "{said}");
}

/// The campaign puts a file in the place of a directory that a tree given by hand needs. The first tree changes a file
/// there, and the second one brings the directory. Rejects a refusal that stops every later revision.
#[test]
fn a_given_tree_whose_directory_became_a_file_stops_no_later_revision() {
    for path in ["d/x", "n/x"] {
        let whole = Whole::new();
        whole.renew(&[("revise_after_minutes", 30.into())]);
        let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
        whole.ship(&[lead, tick, ("a", "1"), ("d/x", "1")]);
        whole.host.pass();
        whole.test("ready", "exit 1");
        let mut files = vec![lead, tick, ("a", "given"), (path, "given")];
        files.extend((path != "d/x").then_some(("d/x", "1")));
        let given = whole.made(&files);
        let words = ["revise", "whole", "camp", given.to_str().unwrap()];
        whole.host.top(&words, 0);
        let place = whole.at(&path[..1]);
        let _ = fs::remove_dir_all(&place);
        fs::write(&place, "a file").unwrap();
        whole.close(&path[..1], 0o644);
        fs::write(whole.at("LEAD.md"), "mine\n").unwrap();
        whole.close("LEAD.md", 0o644);
        let ready = whole.host.dir.join("store/checks/whole/camp/ready");
        script(&ready, "exit 0");
        whole.host.pass();
        whole.look(false);
        whole.look(true);
        let said = whole.host.pass();
        let holds = said.contains("holds release 1 in this campaign's own revision 2");
        assert!(holds && !said.contains("changed by"), "{path}: {said}");
        let now = ["LEAD.md", "a", &path[..1]].map(|path| whole.read(path));
        assert_eq!(now, ["mine\n", "1", "a file"], "{path}: {said}");
    }
}

/// The campaign puts a file in the place of a directory of the release. Rejects a refusal that no publisher can end.
#[test]
fn a_copy_of_a_directory_that_became_a_file_stops_no_later_revision() {
    for behind in [false, true] {
        let whole = Whole::new();
        whole.renew(&[("revise_after_minutes", 30.into())]);
        let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
        whole.ship(&[lead, tick, ("a", "1"), ("d/x", "1")]);
        whole.host.pass();
        let turn = || {
            fs::remove_dir_all(whole.at("d")).unwrap();
            fs::write(whole.at("d"), "a file").unwrap();
        };
        fs::write(whole.at("a"), "copied").unwrap();
        if !behind {
            turn();
        }
        whole.look(false);
        whole.look(true);
        if behind {
            turn();
        }
        whole.host.pass();
        fs::write(whole.at("a"), "later").unwrap();
        whole.look(false);
        whole.look(true);
        let said = whole.host.pass();
        let holds = said.contains("holds release 1 in this campaign's own revision 2");
        assert!(holds && !said.contains("changed by"), "{behind}: {said}");
        assert_eq!([whole.read("a"), whole.read("d")], ["later", "a file"]);
    }
}

/// A store with units, under a made `systemctl` that writes each of its calls down.
struct Login {
    host: Host,
}

impl Login {
    fn new() -> Login {
        let host = Host::bare();
        let calls = host.path("calls");
        let refuse = host.path("refuse");
        script(
            &host.dir.join("bin/systemctl"),
            &format!("echo \"$*\" >>{calls}; [ ! -e {refuse} ] || exit 1"),
        );
        script(&host.dir.join("tools/aws"), "exit 1");
        Login { host }
    }

    fn call(&self, program: &Path, places: &[&str], words: &[&str]) -> Output {
        let mut places: Vec<_> = places.iter().map(|name| self.host.path(name)).collect();
        places.push(std::env::var("PATH").unwrap());
        let mut command = self.host.command().arg0_program(program);
        command.env("XDG_CONFIG_HOME", self.host.dir.join("config"));
        command.env("PATH", places.join(":"));
        command.args(words).output().unwrap()
    }

    fn setup(&self) {
        let (store, channel) = (self.host.path("store"), self.host.path("channel.json"));
        let words = ["--top", &store, "--host", "made-host", "setup", &channel];
        let out = self.call(Path::new(PROGRAM), &["bin", "tools"], &words);
        assert!(out.status.success(), "{out:?}");
    }

    fn pass(&self) -> String {
        let store = self.host.path("store");
        let program = self.host.dir.join("store/program");
        let out = self.call(&program, &["bin"], &["pass", &store]);
        assert!(out.status.success(), "{out:?}");
        text(
            &self
                .call(Path::new(PROGRAM), &["bin"], &["status", &store])
                .stdout,
        )
    }

    fn unit(&self, kind: &str) -> PathBuf {
        self.host
            .dir
            .join(format!("config/systemd/user/store{kind}"))
    }

    fn units(&self) -> [String; 3] {
        [".service", "-back.service", ".timer"]
            .map(|kind| fs::read_to_string(self.unit(kind)).unwrap())
    }

    fn reloads(&self) -> usize {
        let calls = fs::read_to_string(self.host.dir.join("calls")).unwrap();
        calls.matches("daemon-reload").count()
    }
}

/// The wrapper simulates an earlier build by exiting with status 2 for `own-units` and `undo`.
fn as_earlier(program: &Path) {
    let real = program.with_file_name("real");
    fs::rename(program, &real).unwrap();
    let body = "case \"$1\" in own-units | undo) exit 2 ;; esac\n\
                exec \"$(dirname \"$(readlink -f \"$0\")\")/real\" \"$@\"";
    script(program, body);
}

#[test]
fn an_update_of_the_store_renews_its_units_and_the_way_back_restores_the_earlier_ones() {
    let login = Login::new();
    let host = &login.host;
    login.setup();
    let new = login.units();
    let store = host.path("store");
    let undo = format!("\nExecStopPost=-{store}/program undo {store}\n");
    let search = format!("/bin:{}\n", host.path("tools"));
    assert!(
        new[0].contains(&undo) && new[0].contains(&search),
        "{new:?}"
    );
    let first = host.dir.join("store/bin/kit-store-first");
    as_earlier(&first);
    login.setup();
    let earlier = login.units();
    let plain = |text: &String| {
        let added = ["# SHA-256", "ExecStopPost=", "TimeoutStopSec="];
        let lines = text.lines();
        let lines = lines.filter(|line| !added.iter().any(|word| line.starts_with(word)));
        lines.map(|line| format!("{line}\n")).collect::<String>()
    };
    assert_eq!(earlier, new.each_ref().map(plain));
    let examination = host
        .dir
        .join("store/checks/this-host/kit-store/own/self-test");
    let examines = fs::read_to_string(&examination).unwrap();
    write_program(&examination, ">", b"#!/bin/sh\nexit 0\n");
    ship_self(host, |_| {});
    login.pass();
    assert_ne!(program(host), first);
    let (here, away) = (host.dir.join("channel"), host.dir.join("away"));
    fs::rename(&here, &away).unwrap();
    login.pass();
    assert_eq!(login.units(), earlier);
    fs::rename(&away, &here).unwrap();
    let before = login.reloads();
    fs::write(host.dir.join("refuse"), "").unwrap();
    assert!(login
        .pass()
        .contains(" in own units: systemctl --user daemon-reload"));
    assert_eq!((login.units(), login.reloads()), (new.clone(), before + 1));
    fs::remove_file(host.dir.join("refuse")).unwrap();
    let said = login.pass();
    assert!(
        !said.contains("own units") && !said.contains("by hand"),
        "{said}"
    );
    assert_eq!(login.reloads(), before + 2);
    assert_eq!(fs::read_to_string(&examination).unwrap(), examines);
    login.pass();
    assert_eq!(login.reloads(), before + 2);
    ship_self(host, |program| File::append(program, b"next"));
    login.pass();
    login.pass();
    assert_eq!((login.units(), login.reloads()), (new, before + 2));
    ship_self(host, as_earlier);
    login.pass();
    assert_eq!(
        (login.units(), login.reloads()),
        (earlier.clone(), before + 3)
    );
    login.pass();
    assert_eq!(login.units(), earlier);
}

#[test]
fn an_update_of_the_store_names_a_unit_that_someone_changed_and_leaves_it() {
    let login = Login::new();
    let host = &login.host;
    login.setup();
    let new = login.units();
    as_earlier(&host.dir.join("store/bin/kit-store-first"));
    login.setup();
    let earlier = login.units();
    let mine = earlier[1].clone() + "Nice=9\n";
    fs::write(login.unit("-back.service"), &mine).unwrap();
    ship_self(host, |_| {});
    login.pass();
    let said = login.pass();
    let named = "store-back.service was changed by hand, so an update of the store leaves it";
    assert!(said.contains(named), "{said}");
    assert_eq!(login.units(), [&new[0], &mine, &new[2]].map(String::clone));
    let changed = new[2].replace("OnBootSec=30", "OnBootSec=90");
    fs::write(login.unit(".timer"), &changed).unwrap();
    let said = login.pass();
    assert!(said.contains("store.timer was changed by hand"), "{said}");
    ship_self(host, as_earlier);
    login.pass();
    assert_eq!(
        login.units(),
        [&earlier[0], &mine, &changed].map(String::clone)
    );
    login.setup();
    assert_eq!(login.units(), earlier);
    assert!(!login.pass().contains("changed by hand"));
}

#[test]
fn undo_takes_back_the_lay_of_a_killed_pass() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1")]);
    whole.host.pass();
    let after = whole.host.dir.join("store/checks/whole/camp/after");
    script(&after, "kill -9 $PPID");
    whole.ship(&[("LEAD.md", "read two\n"), tick, ("a", "2")]);
    let store = whole.host.path("store");
    let mut pass = whole.host.command();
    let cut = pass.args(["pass", &store]).status().unwrap();
    assert_eq!(cut.signal(), Some(9));
    let files = || [whole.read("LEAD.md"), whole.read("a")];
    assert_eq!(files(), ["read two\n", "2"]);
    let also = whole.host.dir.join("also");
    directory(&also).unwrap();
    let join = json!({"campaign": "also", "kit": "camp", "contract": "v1", "checks": {"reads": null},
        "tree": also});
    let record = whole.host.dir.join("store/joins/also.camp.json");
    fs::write(&record, json!({"join": join}).to_string()).unwrap();
    let step = json!({"path": "b", "from": ["0", false], "to": null});
    let journal = json!({"digest": "0123456789abcdef", "steps": [step]});
    let journal_at = whole.host.dir.join("store/lays/also.camp.journal");
    fs::write(&journal_at, journal.to_string()).unwrap();
    let out = whole
        .host
        .command()
        .args(["undo", &store])
        .output()
        .unwrap();
    assert!(
        text(&out.stderr).contains("the way back waits for b"),
        "{out:?}"
    );
    assert_eq!(files(), ["read this\n", "1"]);
    assert_eq!(whole.strays(), "");
    for made in [record, journal_at] {
        fs::remove_file(made).unwrap();
    }
    script(&after, "exit 0");
    let said = whole.host.pass();
    assert!(said.contains("camp holds release 2"), "{said}");
    whole.host.ok(&["undo", &store]);
    assert_eq!(files(), ["read two\n", "2"]);
}

impl Whole {
    /// A file of the campaign that every login may read, whatever the umask of this run is.
    fn hand(&self, path: &str, body: &str) {
        fs::write(self.at(path), body).unwrap();
        self.close(path, 0o644);
    }

    /// Closes each of these files and makes the record read as a build ahead of 0.3.3 left it that found them closed on
    /// the first lay. The store goes on reading them.
    fn closed_ahead(&self, files: &[(&str, u32)]) {
        for (path, mode) in files {
            self.close(path, *mode);
        }
        let paths: Vec<_> = files.iter().map(|(path, _)| *path).collect();
        let record = self.host.dir.join("store/lays/whole.camp.json");
        change(&record, |held| held["closed"] = json!(paths));
    }

    /// One more pass, behind the wait of a lay that was refused.
    fn retry(&self) -> String {
        let record = self.host.dir.join("store/lays/whole.camp.json");
        change(&record, |held| held["refusal"]["at"] = ago(120).into());
        self.host.pass()
    }

    /// Ships one release for each text of `a`, the first one first. No host has taken any of them.
    fn history(&self, texts: &[&str]) {
        for text in texts {
            self.ship(&[("LEAD.md", "read this\n"), ("ops/tick", TICK), ("a", text)]);
        }
    }

    fn archives(&self) -> Vec<PathBuf> {
        let dir = self.host.dir.join("channel/camp/archives");
        let mut all: Vec<_> = (fs::read_dir(dir).unwrap())
            .map(|entry| entry.unwrap().path())
            .collect();
        all.sort_by_key(|path| path.metadata().unwrap().modified().unwrap());
        all
    }
}

const WAY_OUT: &str =
    "The way out: move them away, or put an earlier release's file in their place";

#[test]
fn a_host_that_joins_late_has_the_files_of_an_earlier_release_as_the_kits_own() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "a 1"), ("b", "b 1"), ("c", "c 1")]);
    whole.ship(&[lead, tick, ("a", "a 2"), ("b", "b 2"), ("c", "c 1")]);
    whole.ship(&[
        lead,
        tick,
        ("a", "a 3"),
        ("b", "b 3"),
        ("c", "c 3"),
        ("d", "d 3"),
    ]);
    for (path, body) in [("a", "a 1"), ("b", "b 2"), ("c", "c 3"), ("mine", "mine")] {
        whole.hand(path, body);
    }
    whole.close("a", 0o664);
    // A test of the campaign that refuses the release gives each file back as it stood.
    let test = "ops/tick >/dev/null && [ ! -e refuse ]";
    script(&whole.host.dir.join("store/checks/whole/camp/after"), test);
    fs::write(whole.at("refuse"), "").unwrap();
    let before = whole.tree();
    let said = whole.host.pass();
    assert!(
        said.contains("the campaign's test behind the lay ended"),
        "{said}"
    );
    assert_eq!(whole.tree(), before);
    fs::remove_file(whole.at("refuse")).unwrap();
    let said = whole.retry();
    assert!(said.contains("camp holds release 3\n"), "{said}");
    let has = ["a", "b", "c", "d", "mine"].map(|path| whole.read(path));
    assert_eq!(has, ["a 3", "b 3", "c 3", "d 3", "mine"]);
    let mode = whole.at("a").metadata().unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o664);
    assert!(!whole
        .host
        .dir
        .join("store/lays/whole.camp.earlier")
        .exists());
    // The rule is for the first lay alone. From here on such a file is the campaign's change.
    whole.hand("a", "a 1");
    whole.ship(&[lead, tick, ("a", "a 4"), ("b", "b 3"), ("c", "c 3")]);
    let said = whole.host.pass();
    assert!(said.contains("both changed a"), "{said}");
    assert!(!said.contains("The way out"), "{said}");
    assert_eq!(whole.read("a"), "a 1");
}

#[test]
fn a_file_that_no_earlier_release_has_stays_the_campaigns_and_the_status_names_the_way_out() {
    let whole = Whole::new();
    whole.history(&["1", "2", "3"]);
    whole.hand("a", "mine");
    let said = whole.host.pass();
    assert!(
        said.contains("this release both changed a. On a first lay") && said.contains(WAY_OUT),
        "{said}"
    );
    assert_eq!(whole.read("a"), "mine");
    // A list of another channel says nothing on this one.
    let list = whole.host.dir.join("store/lays/whole.camp.earlier/1.json");
    let kept = fs::read_to_string(&list).unwrap();
    change(&list, |list| list[0][0] = "another channel".into());
    assert!(whole.retry().contains(WAY_OUT));
    assert_eq!(fs::read_to_string(&list).unwrap(), kept);
    // Each archive is read once, so what follows needs none of the earlier two.
    for old in &whole.archives()[..2] {
        fs::remove_file(old).unwrap();
    }
    assert!(whole.retry().contains(WAY_OUT));
    assert_eq!(whole.read("a"), "mine");
    whole.hand("a", "1");
    let said = whole.retry();
    assert!(said.contains("camp holds release 3\n"), "{said}");
    assert_eq!(whole.read("a"), "3");

    // The other way out.
    let whole = Whole::new();
    whole.history(&["1", "2"]);
    whole.hand("a", "mine");
    assert!(whole.host.pass().contains(WAY_OUT));
    fs::rename(whole.at("a"), whole.at("a.mine")).unwrap();
    assert!(whole.retry().contains("camp holds release 2\n"));
    assert_eq!([whole.read("a"), whole.read("a.mine")], ["2", "mine"]);

    // A program is another file than the same bytes without that right.
    let whole = Whole::new();
    whole.history(&["1", "2"]);
    whole.hand("a", "1");
    whole.close("a", 0o755);
    assert!(whole.host.pass().contains(WAY_OUT));
    assert_eq!(whole.read("a"), "1");
    // A leave takes the lists away with the rest.
    let lists = whole.host.dir.join("store/lays/whole.camp.earlier");
    assert!(lists.join("1.json").exists());
    whole.host.top(&["leave", "whole", "camp"], 0);
    assert!(!lists.exists());
}

/// The file reads as the newest release has it, then as an earlier one has it, and then as the campaign's directory that the
/// release was made from.
#[test]
fn a_first_lay_opens_no_file_that_the_campaign_closed_and_names_each() {
    use rustix::fs::inotify;
    for (newest, more, says) in [
        ("1", &[][..], "both changed a (closed). On a first lay"),
        ("2", &[], "both changed a (closed). On a first lay"),
        (
            "1",
            &[(".kit/as-stands", "whole\n")],
            "changed by the campaign: a (closed)",
        ),
    ] {
        let whole = Whole::new();
        let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
        whole.history(&["1"]);
        whole.ship(&[&[lead, tick, ("a", newest), ("b", "2")], more].concat());
        whole.hand("a", "1");
        whole.close("a", 0o600);
        let watch = inotify::init(inotify::CreateFlags::NONBLOCK).unwrap();
        inotify::add_watch(&watch, whole.at("a"), inotify::WatchFlags::OPEN).unwrap();
        let said = whole.host.pass();
        assert!(said.contains(says), "{said}");
        let opened = rustix::io::read(&watch, &mut [0; 1024][..]).is_ok();
        assert!(scanned() || !opened, "{says}");
        assert_eq!((whole.read("a"), whole.mode("a")), ("1".into(), 0o600));
        if more.is_empty() {
            assert_eq!(whole.read("b"), "absent");
            whole.close("a", 0o644);
            let said = whole.retry();
            assert!(said.contains("camp holds release 2\n"), "{said}");
            assert_eq!([whole.read("a"), whole.read("b")], [newest, "2"]);
        }
    }
}

#[test]
fn a_file_that_the_campaign_closed_counts_as_no_earlier_releases() {
    let whole = Whole::new();
    whole.history(&["1", "2"]);
    whole.hand("a", "1");
    whole.close("a", 0o600);
    let said = whole.host.pass();
    assert!(
        said.contains("both changed a (closed). On a first lay"),
        "{said}"
    );
    assert!(
        said.contains(
            "The store reads no closed file, so it compares one only once it is open to others"
        ),
        "{said}"
    );
    assert_eq!(whole.read("a"), "1");
    assert!(!whole
        .host
        .dir
        .join("store/lays/whole.camp.earlier")
        .exists());
    whole.close("a", 0o644);
    assert!(whole.retry().contains("camp holds release 2\n"));
    assert_eq!(whole.read("a"), "2");
}

#[test]
fn a_stopped_release_counts_as_an_earlier_one() {
    let whole = Whole::new();
    whole.history(&["1"]);
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    whole.history(&["2"]);
    whole.host.pass();
    assert_eq!(whole.read("a"), "2");
    whole.publish(&["stop", "camp", "a made reason"]);
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    whole.host.top(&["leave", "whole", "camp"], 0);
    whole.hand("a", "2");
    whole.history(&["4"]);
    whole.renew(&[]);
    let said = whole.host.pass();
    assert!(said.contains("camp holds release 4\n"), "{said}");
    assert_eq!(whole.read("a"), "4");
}

#[test]
fn a_later_release_on_trial_elsewhere_counts_as_none() {
    let whole = Whole::new();
    whole.history(&["1", "2"]);
    whole.hand("a", "3");
    assert!(whole.host.pass().contains(WAY_OUT));
    let reports = whole.host.dir.join("channel/hosts");
    let other = reports.join("elsewhere.json");
    fs::copy(reports.join("made-host.json"), &other).unwrap();
    change(&other, |report| report["host"] = "elsewhere".into());
    whole.publish(&["sign", "camp"]);
    let tree = whole.made(&[("LEAD.md", "read this\n"), ("ops/tick", TICK), ("a", "3")]);
    let tree = tree.to_str().unwrap();
    let words = [
        "ship",
        "camp",
        "v1",
        tree,
        "reads",
        "made",
        "--stages",
        "elsewhere / *",
    ];
    assert!(whole
        .publish(&words)
        .contains("release 3 on trial at elsewhere"));
    let said = whole.retry();
    assert!(said.contains("files of release 2 were not laid"), "{said}");
    assert!(said.contains(WAY_OUT), "{said}");
    assert_eq!(whole.read("a"), "3");
}

#[test]
fn a_release_whose_archive_is_gone_counts_as_none_and_one_that_does_not_read_is_named() {
    let whole = Whole::new();
    whole.history(&["1", "2", "3"]);
    whole.hand("a", "1");
    let old = &whole.archives()[0];
    let sent = fs::read(old).unwrap();
    fs::write(old, "another text").unwrap();
    let said = whole.host.pass();
    assert!(
        said.contains("Not compared yet: release 1 does not read now: camp: the archive differs"),
        "{said}"
    );
    // The channel is at fault there and not the release, so its trial goes on.
    let record = whole.host.dir.join("store/lays/whole.camp.json");
    let held: Value = serde_json::from_slice(&fs::read(&record).unwrap()).unwrap();
    assert_eq!(held["refusal"]["both"], true);
    fs::remove_file(old).unwrap();
    let said = whole.retry();
    assert!(
        said.contains(WAY_OUT) && !said.contains("Not compared"),
        "{said}"
    );
    assert_eq!(whole.read("a"), "1");
    fs::write(old, sent).unwrap();
    assert!(whole.retry().contains("camp holds release 3\n"));
    assert_eq!(whole.read("a"), "3");
}

/// Rejects a planned change of the key that leaves the earlier releases under the old one.
#[test]
fn a_host_that_joins_late_behind_a_change_of_the_key_still_finds_the_earlier_releases() {
    for stolen in [false, true] {
        let whole = Whole::new();
        whole.history(&["1", "2", "3"]);
        let [channel, key, next] =
            ["channel.json", "key", "next"].map(|name| whole.host.path(name));
        whole.host.ok(&["key", &next]);
        // The host has the list of each earlier release, by the word of the old key.
        whole.hand("a", "1");
        whole.hand("LEAD.md", "mine\n");
        assert!(whole.host.pass().contains(WAY_OUT));
        // One release of the past has the signature of neither key.
        let odd = whole.host.dir.join("channel/camp/releases/2.json");
        change(&odd, |sealed| sealed["signature"] = "00".into());
        // More objects than a list of the hosts' reports may hold.
        for n in 0..2001 {
            let name = format!("channel/camp/releases/other-{n}.json");
            fs::write(whole.host.dir.join(name), "{}").unwrap();
        }
        let mut words = vec!["rotate", &*channel, &*key, &*next];
        words.extend(stolen.then_some("--stolen"));
        let said = whole.host.ok(&words);
        let line =
            "camp: 1 earlier releases are under the new key, and 1 not: camp: releases/2 is not signed";
        assert_eq!(said.contains(line), !stolen, "{said}");
        whole.hand("LEAD.md", "read this\n");
        if stolen {
            whole.host.top(&["setup", &channel], 0);
        }
        let said = whole.retry();
        let laid = said.contains("camp holds release 3\n");
        assert_eq!(laid, !stolen, "{said}");
        let named = said.contains("Not compared yet: release 1 and 1 more does not read now");
        assert_eq!(named, stolen, "{said}");
    }
}

#[test]
fn a_ship_says_where_a_stop_of_it_leads_nowhere() {
    let fleet = pages(&[&["one"], &["two"]]);
    let ship = |text: &str| {
        let out = fleet.ship_page(text, &["--stages", "h1 / *", "--rest", "60"]);
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    assert!(!ship("first").contains("nowhere"));
    fleet.pass(1);
    let said = ship("second");
    let words = "page release 2 on trial at h1 (release 1 has not stood yet, so a stop of this release leads back to it \
                 where it runs, and nowhere at another host): ";
    assert!(said.contains(words), "{said}");
    // The word is true: the first release runs there.
    fleet.pass(1);
    fleet.publish("stop", &["page", "2", "a made reason"]);
    fleet.pass(1);
    assert_eq!(fleet.page("one"), "first");
    fleet.publish("stop", &["page", "1", "a made reason"]);
    let said = ship("third");
    let words = "page release 3 on trial at h1 (release 2 has not stood yet, so a stop of this release leads back to what a host ran \
                 ahead of it, and nowhere at another host): ";
    assert!(said.contains(words), "{said}");
    // This one too: the host keeps the files of the stopped release.
    fleet.pass(1);
    fleet.publish("stop", &["page", "a made reason"]);
    fleet.pass(1);
    assert_eq!(fleet.page("one"), "third");
    let fleet = Fleet::new();
    assert!(!fleet.ship(2, "h1 / *").contains("nowhere"));
}

/// The campaign's own wait turns into a fault while a program of the store is on trial. Rejects a trial that such a wait
/// holds back, and one that goes on beside another fault of the same join.
#[test]
fn a_campaign_that_holds_back_a_lay_holds_no_release_of_the_store() {
    let whole = driven();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick]);
    whole.go();
    ship_self(&whole.host, |p| File::append(p, b"one"));
    let store = whole.host.path("store");
    let pass = || {
        let program = whole.host.dir.join("store/program");
        let mut command = whole.host.command().arg0_program(&program);
        let out = command.args(["pass", &store]).output().unwrap();
        assert!(out.status.success(), "{out:?}");
        // A host with a fault ends its status with 1.
        let said = whole.host.command().args(["status", &store]).output();
        text(&said.unwrap().stdout)
    };
    pass();
    whole.publish(&["sign", "camp", "kit-store"]);
    ship_self(&whole.host, |p| File::append(p, b"two"));
    pass();
    whole.ship(&[("LEAD.md", "read two\n"), tick]);
    pass();
    let record = whole.host.dir.join("store/lays/whole.camp.json");
    change(&record, |held| {
        held["refusal"]["since"] = ago(25 * 60).into()
    });
    for _ in 0..10 {
        pass();
    }
    let said = pass();
    assert!(
        said.contains("in whole/camp: release 2 has waited for the campaign's moment since"),
        "{said}"
    );
    assert!(
        said.contains("release 2 passed its trial here: 10 of 10 passes"),
        "{said}"
    );
    let left = whole.host.dir.join("store/lays/whole.camp.left");
    fs::write(left, "{").unwrap();
    let said = pass();
    assert!(
        said.contains("release 2 is on trial here: a fault since"),
        "{said}"
    );
}

#[test]
fn a_new_join_keeps_the_hour_since_which_a_release_waits() {
    let whole = driven();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick]);
    whole.go();
    whole.ship(&[("LEAD.md", "read two\n"), tick]);
    whole.host.pass();
    let record = whole.host.dir.join("store/lays/whole.camp.json");
    let first = ago(50);
    change(&record, |held| {
        held["refusal"]["since"] = first.clone().into();
        held["refusal"]["at"] = ago(1).into();
    });
    whole.renew(&[("diff", whole.host.path("other-notes").into())]);
    let said = whole.host.pass();
    let words = format!("wait for a moment that cuts nothing, since {first}: ");
    assert!(said.contains(&words), "{said}");
    // The next release has an hour of its own.
    whole.ship(&[("LEAD.md", "read three\n"), tick]);
    let said = whole.host.pass();
    assert!(
        said.contains("The files of release 3 wait") && !said.contains(&first),
        "{said}"
    );
}

impl Whole {
    /// Gives the join a go file of this name in a directory of its own.
    fn waits_for(&self, name: &str) -> PathBuf {
        let dir = self.host.dir.join("intake");
        directory(&dir).unwrap();
        fs::set_permissions(&dir, Permissions::from_mode(0o755)).unwrap();
        let go = dir.join(name).to_str().unwrap().to_owned();
        self.renew(&[("go", go.into())]);
        dir
    }

    fn offers(&self) -> String {
        self.host.top(&["offers", "whole"], 0)
    }
}

/// Writes a file of the campaign for the store to read. The store opens none that is closed to others, so it says so at any umask.
fn says(path: impl AsRef<Path>, text: impl AsRef<[u8]>) -> std::io::Result<()> {
    fs::write(&path, text)?;
    fs::set_permissions(path, Permissions::from_mode(0o644))
}

/// The names of the files in the directory of the go file.
fn names_in(dir: &Path) -> Vec<String> {
    let all = fs::read_dir(dir).unwrap().flatten();
    let mut all: Vec<_> = all
        .map(|entry| entry.file_name().into_string().unwrap())
        .collect();
    all.sort();
    all
}

fn aged(file: &Path, minutes: u64) {
    let at = std::time::SystemTime::now() - Duration::from_secs(minutes * 60);
    fs::File::options()
        .append(true)
        .open(file)
        .unwrap()
        .set_modified(at)
        .unwrap();
}

#[test]
fn a_release_is_laid_behind_the_line_that_names_it_and_a_go_file_is_used_once() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.test("ready", "echo asked >> ../asked");
    let asked = || {
        fs::read_to_string(whole.host.dir.join("asked"))
            .unwrap_or_default()
            .lines()
            .count()
    };
    let intake = whole.waits_for("KIT-STORE-GO*");
    // A lay that changes nothing asks nobody.
    whole.ship(&[lead, tick]);
    assert!(whole.host.pass().contains("camp holds release 1"));
    whole.ship(&[lead, tick, ("a", "2"), ("d/e/x", "2"), ("d/e/y", "2")]);
    let said = whole.host.pass();
    let waits = format!(
        "camp release 2 waits for the campaign's go in {}/KIT-STORE-GO since 20",
        intake.display()
    );
    assert!(
        said.contains("camp holds release 1. ") && said.contains(&waits),
        "{said}"
    );
    assert_eq!((whole.read("a"), asked()), ("absent".into(), 0));
    let go = intake.join("KIT-STORE-GO-release-2");
    for (text, why) in [
        (
            "release 1\n",
            "KIT-STORE-GO-release-2 has no line `camp release 2`",
        ),
        (
            "not release 2\nrelease 22\ncap release 2\n",
            "KIT-STORE-GO-release-2 has no line `camp release 2`",
        ),
        // The bound of a go file lies behind the first digit of the number.
        (
            &format!("{}\nrelease 22", "-".repeat((1 << 16) - 10)),
            "KIT-STORE-GO-release-2 has no line `camp release 2`",
        ),
    ] {
        fs::write(&go, text).unwrap();
        let said = whole.host.pass();
        assert!(said.contains(why), "{said}");
        assert_eq!((whole.read("a"), asked()), ("absent".into(), 0), "{text}");
    }
    // The forms that campaigns write today have more lines behind the first.
    fs::write(&go, "release 2\n2026-12-26T09:00Z\nD-12.md\n").unwrap();
    fs::set_permissions(&go, Permissions::from_mode(0o600)).unwrap();
    let said = whole.host.pass();
    assert_eq!((whole.read("a"), asked()), ("2".into(), 1), "{said}");
    assert!(
        said.contains("camp holds release 2") && !said.contains("waits"),
        "{said}"
    );
    let used = names_in(&intake);
    assert!(
        used.len() == 1 && used[0].starts_with("KIT-STORE-USED-camp-release-2-20"),
        "{used:?}"
    );

    // A stop brings the release before back and asks nobody. The next release asks again.
    whole.publish(&["sign", "camp"]);
    whole.ship(&[lead, tick, ("a", "3")]);
    fs::write(&go, "camp release 3\n").unwrap();
    whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    whole.publish(&["stop", "camp", "a doubt"]);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
    whole.ship(&[lead, tick, ("a", "5")]);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
    assert!(
        said.contains("camp release 5 waits for the campaign's go"),
        "{said}"
    );
}

/// A wait of three days is the campaign's own matter. Rejects one that becomes a fault, and an `all` that opens a release
/// of a later time.
#[test]
fn a_go_for_all_opens_what_waited_when_it_was_written_and_an_old_one_opens_nothing() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    let intake = whole.waits_for("KIT-STORE-GO");
    let go = intake.join("KIT-STORE-GO");
    says(&go, "all\n").unwrap();
    aged(&go, 1);
    whole.ship(&[lead, tick, ("a", "1")]);
    let said = whole.host.pass();
    assert!(
        said.contains("KIT-STORE-GO is older than the wait of this release"),
        "{said}"
    );
    assert_eq!(whole.read("a"), "absent");
    let record = whole.host.dir.join("store/lays/whole.camp.json");
    change(&record, |held| {
        for field in ["/refusal/since", "/refusal/asks/since"] {
            *held.pointer_mut(field).unwrap() = ago(3 * 24 * 60).into();
        }
    });
    aged(&go, 4 * 24 * 60);
    // The host's status is 0, so this wait is no fault.
    whole.host.top(&["pass"], 0);
    whole.host.ok(&["status", &whole.host.path("store")]);
    assert_eq!(whole.read("a"), "absent");
    whole.renew(&[("go_minutes", 10.into())]);
    aged(&go, 11);
    let said = whole.host.pass();
    assert!(
        said.contains("KIT-STORE-GO is older than 10 minutes"),
        "{said}"
    );
    assert_eq!(whole.read("a"), "absent");
    aged(&go, 9);
    // The word stays good while `ready` holds the lay up.
    whole.test("ready", "echo busy; exit 1");
    for _ in 0..2 {
        let said = whole.host.pass();
        assert!(
            said.contains("wait for a moment that cuts nothing") && said.contains("busy"),
            "{said}"
        );
        assert!(whole
            .offers()
            .contains("No release waits for the go of whole"));
    }
    assert_eq!(names_in(&intake), ["KIT-STORE-GO"]);
    whole.test("ready", "exit 0");
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1", "{said}");
}

/// Another kit of the same campaign reads the same file. Rejects a go that opens a release of the other kit, and a file that
/// gets its other name while the other kit still waits for a word in it.
#[test]
fn two_kits_with_one_go_file_each_take_the_line_with_their_own_name() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    let intake = whole.waits_for("KIT-STORE-GO*");
    let side = whole.host.dir.join("side");
    directory(&side).unwrap();
    let join = json!({"campaign": "whole", "kit": "aide", "contract": "v1", "checks": {"reads": null},
        "tree": side.to_str().unwrap(), "go": intake.join("KIT-STORE-GO").to_str().unwrap()});
    fs::write(whole.host.dir.join("aide.json"), join.to_string()).unwrap();
    whole.host.top(&["join", &whole.host.path("aide.json")], 0);
    let aide = |text: &str| {
        let tree = whole.made(&[lead, ("a", text)]);
        whole.publish(&["ship", "aide", "v1", tree.to_str().unwrap(), "reads"]);
    };
    let read = || {
        [
            whole.read("a"),
            fs::read_to_string(side.join("a")).unwrap_or("absent".into()),
        ]
    };
    whole.ship(&[lead, tick, ("a", "1")]);
    aide("1");
    whole.host.pass();
    let said = whole.offers();
    assert!(
        said.starts_with("2 releases wait for the go of whole. Leaving them changes nothing\n"),
        "{said}"
    );
    let go = intake.join("KIT-STORE-GO");
    says(&go, "release 1\n").unwrap();
    let said = whole.host.pass();
    assert_eq!(read(), ["absent", "absent"], "{said}");
    // The second line stands ahead of its release.
    says(&go, "camp release 1\naide release 2\n").unwrap();
    whole.host.pass();
    whole.host.pass();
    assert_eq!(read(), ["1", "absent"]);
    assert_eq!(names_in(&intake), ["KIT-STORE-GO"]);
    aide("2");
    whole.host.pass();
    assert_eq!(read(), ["1", "2"]);
    assert!(names_in(&intake)[0].starts_with("KIT-STORE-USED-"));
    // One word for both. The first kit cannot take it yet.
    whole.ship(&[lead, tick, ("a", "2")]);
    aide("3");
    whole.test("ready", "exit 1");
    whole.host.pass();
    says(&go, "all\n").unwrap();
    whole.host.pass();
    assert_eq!(read(), ["1", "3"]);
    assert_eq!(names_in(&intake)[0], "KIT-STORE-GO");
    // Nobody reads the other kit's line in a closed file, so the file keeps its name.
    fs::set_permissions(&go, Permissions::from_mode(0o600)).unwrap();
    whole.host.pass();
    assert_eq!(names_in(&intake)[0], "KIT-STORE-GO");
    fs::set_permissions(&go, Permissions::from_mode(0o644)).unwrap();
    whole.test("ready", "exit 0");
    whole.host.pass();
    assert_eq!(read(), ["2", "3"]);
    assert_eq!(names_in(&intake).len(), 2);
    // The record of the other join does not read, so nothing says that one kit alone reads the file.
    whole.ship(&[lead, tick, ("a", "3")]);
    aide("4");
    let other = whole.host.dir.join("store/joins/whole.aide.json");
    let kept = fs::read(&other).unwrap();
    for (text, a) in [
        ("release 3\n", "2"),
        ("camp release 3\naide release 4\n", "3"),
    ] {
        says(&go, text).unwrap();
        fs::write(&other, "{").unwrap();
        let said = whole.host.pass();
        assert_eq!(read(), [a, "3"], "{said}");
        assert!(go.exists());
    }
    fs::write(&other, kept).unwrap();
    whole.host.pass();
    assert_eq!(read(), ["3", "4"]);
    assert!(!go.exists());
}

/// Rejects a second try by the same word, and a new wait that hides how the first try ended.
#[test]
fn a_lay_that_failed_behind_its_go_asks_for_a_new_one_and_says_why() {
    let whole = Whole::new();
    let tick = ("ops/tick", TICK);
    let intake = whole.waits_for("KIT-STORE-GO");
    let go = intake.join("KIT-STORE-GO");
    whole.ship(&[("LEAD.md", "read this\n"), tick]);
    whole.host.pass();
    whole.ship(&[("LEAD.md", "poison\n"), tick]);
    whole.host.pass();
    says(&go, "release 2\n").unwrap();
    let said = whole.host.pass();
    assert!(said.contains("the lead text is poisoned"), "{said}");
    assert!(names_in(&intake)[0].starts_with("KIT-STORE-USED-camp-release-2-"));
    let said = whole.host.pass();
    let why = "Its last lay here did not end well: the campaign's test behind the lay ended with";
    assert!(
        said.contains("camp release 2 waits for the campaign's go") && said.contains(why),
        "{said}"
    );
    assert!(whole.offers().contains(why));
    // A new form of the join takes the reason away and not the wait.
    whole.test("after", "exit 0");
    let since = said.split(" since ").nth(1).unwrap().split(" UTC").next();
    let said = whole.host.pass();
    assert!(
        said.contains(&format!("KIT-STORE-GO since {} UTC", since.unwrap())),
        "{said}"
    );
    assert!(!said.contains("did not end well"), "{said}");
    // Two used files stand, since each has a word for a kit that is yet to come. Neither opens the release again.
    whole.test("after", "echo broken; exit 1");
    whole.renew(&[("go", format!("{}*", go.display()).into())]);
    let join = json!({"campaign": "whole", "kit": "aide", "contract": "v1", "checks": {"reads": null},
        "tree": whole.host.path("side"), "go": format!("{}*", go.display())});
    fs::write(whole.host.dir.join("aide.json"), join.to_string()).unwrap();
    whole.host.top(&["join", &whole.host.path("aide.json")], 0);
    for name in ["KIT-STORE-GO-1", "KIT-STORE-GO-2"] {
        says(intake.join(name), "camp release 2\naide release 1\n").unwrap();
        let said = whole.host.pass();
        assert!(
            said.contains("were not laid") && said.contains("broken"),
            "{said}"
        );
    }
    // In the first of these passes the names of the directory read and its files do not.
    for mode in [0o400, 0o755, 0o755] {
        fs::set_permissions(&intake, Permissions::from_mode(mode)).unwrap();
        let said = whole.host.pass();
        assert!(
            said.contains("camp release 2 waits for the campaign's go"),
            "{said}"
        );
    }
    whole.host.top(&["leave", "whole", "aide"], 0);
    whole.host.pass();
    assert_eq!(names_in(&intake).len(), 3);
    assert!(!names_in(&intake)
        .iter()
        .any(|name| name.starts_with("KIT-STORE-GO")));
    whole.renew(&[
        ("go", go.to_str().unwrap().into()),
        ("after", "after".into()),
    ]);
    whole.test("after", "exit 0");
    // The way back fails too. The word is used all the same.
    let back = whole.host.dir.join("store/lays/whole.camp.back");
    whole.test("after", &format!("rm -r {}; exit 1", back.display()));
    whole.host.pass();
    says(&go, "release 2\n").unwrap();
    let said = whole.host.pass();
    assert!(said.contains("the way back waits for LEAD.md"), "{said}");
    directory(&back).unwrap();
    fs::write(back.join("LEAD.md"), "read this\n").unwrap();
    whole.test("after", "exit 0");
    let said = whole.host.pass();
    assert_eq!(whole.read("LEAD.md"), "read this\n", "{said}");
    assert!(
        said.contains("camp release 2 waits for the campaign's go"),
        "{said}"
    );
    // A change of the campaign during the lay is no use of the go.
    whole.test(
        "ready",
        "[ -e ../once ] || { touch ../once; echo at work >> LEAD.md; }",
    );
    whole.ship(&[("LEAD.md", "read two\n"), tick]);
    whole.host.pass();
    says(&go, "release 3\n").unwrap();
    let said = whole.host.pass();
    assert!(said.contains("LEAD.md changed during the lay"), "{said}");
    assert_eq!(names_in(&intake)[0], "KIT-STORE-GO");
    fs::write(whole.at("LEAD.md"), "read this\n").unwrap();
    let said = whole.host.pass();
    assert_eq!(whole.read("LEAD.md"), "read two\n", "{said}");
    assert_eq!(names_in(&intake).len(), 5);
}

#[test]
fn an_offer_says_what_a_release_cures_what_it_touches_and_the_ways_in_and_back() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    let intake = whole.waits_for("KIT-STORE-GO*");
    assert_eq!(whole.offers(), "No release waits for the go of whole");
    whole.renew(&[(
        "offer",
        json!({"minutes": 5, "then": "start the readers anew."}),
    )]);
    whole.ship(&[lead, tick]);
    whole.host.pass();
    whole.ship(&[("LEAD.md", "read two\n"), tick, ("d/x", "2"), ("d/y", "2")]);
    whole.host.pass();
    let line = format!(
        "whole: camp release 2: made. It changes 3 files in d, the directory itself. It takes 5 minutes. Behind it: \
         start the readers anew. Go: echo 'camp release 2' > {}/KIT-STORE-GO-camp-2. Way back: release 1",
        intake.display()
    );
    let said = whole.offers();
    let count = "1 release waits for the go of whole. Leaving it changes nothing\n";
    assert_eq!(said, format!("{count}{line}"));
    assert!(whole.host.top(&["offers"], 0).contains(&line));
    // A kit of the whole host is in the list of the campaign that has the go file.
    assert!(whole.host.top(&["offers", "intake"], 0).contains(&line));
    assert_eq!(
        whole.host.top(&["offers", "made"], 0),
        "No release waits for the go of made"
    );
    whole.publish(&["sign", "camp"]);
    whole.publish(&["freeze", "a look"]);
    whole.host.pass();
    let frozen = whole.offers();
    assert!(
        frozen.contains(&line) && frozen.contains("The channel is frozen since "),
        "{frozen}"
    );
    whole.publish(&["lift"]);
    // The line does what it says.
    let act = said
        .split("Go: ")
        .nth(1)
        .unwrap()
        .split(". Way back")
        .next()
        .unwrap();
    assert!(Command::new("sh")
        .args(["-c", act])
        .status()
        .unwrap()
        .success());
    let said = whole.host.pass();
    assert_eq!(whole.read("LEAD.md"), "read two\n", "{said}");
    // The campaign's own revision is its own word, from its directory or from a tree that it gives.
    let given = whole.made(&[
        ("LEAD.md", "read two\n"),
        tick,
        ("d/x", "given"),
        ("d/y", "2"),
    ]);
    let words = ["revise", "whole", "camp", given.to_str().unwrap()];
    whole.host.top(&words, 0);
    assert_eq!(whole.read("d/x"), "given");
    fs::write(whole.at("d/x"), "mine").unwrap();
    whole.revise();
    let said = whole.host.pass();
    assert!(
        said.contains("own revision 2") && !said.contains("waits"),
        "{said}"
    );
    // A release that is joined with this revision is still a release.
    whole.ship(&[
        ("LEAD.md", "read three\n"),
        tick,
        ("d/x", "2"),
        ("d/y", "2"),
    ]);
    let said = whole.host.pass();
    assert!(
        said.contains("camp release 3 waits for the campaign's go"),
        "{said}"
    );
    whole.renew(&[("go", intake.join("KIT-STORE-GO").to_str().unwrap().into())]);
    whole.host.pass();
    let word = format!("> {}/KIT-STORE-GO. Way back: release 2", intake.display());
    assert!(whole.offers().contains(&word), "{}", whole.offers());
    whole.waits_for("GO--*");
    whole.host.pass();
    assert!(
        whole.offers().contains("/GO--camp-3. Way back"),
        "{}",
        whole.offers()
    );
    whole.waits_for("KIT-STORE-GO");
    fs::write(intake.join("KIT-STORE-GO"), "camp release 3").unwrap();
    whole.host.pass();
    assert_eq!(
        [whole.read("LEAD.md"), whole.read("d/x")],
        ["read three\n", "mine"]
    );
}

/// A build ahead of the go starts the `ready` that this one laid, and tells it nothing of a go.
#[test]
fn an_earlier_build_lays_no_release_of_a_join_with_a_go() {
    let whole = Whole::new();
    whole.waits_for("KIT-STORE-GO");
    let join = whole.host.dir.join("store/joins/whole.camp.json");
    let join: Value = serde_json::from_slice(&fs::read(join).unwrap()).unwrap();
    assert_eq!(join["join"]["ready"], "go");
    let ready = |reads: bool| {
        let mut ready = Command::new(whole.host.dir.join("store/checks/whole/camp/ready"));
        if reads {
            ready.env("KIT_STORE_READS_GO", "1");
        }
        let out = ready.output().unwrap();
        (out.status.code(), text(&out.stdout))
    };
    assert_eq!(ready(true), (Some(0), String::new()));
    let (status, said) = ready(false);
    assert!(
        status == Some(1) && said.starts_with("keeps waiting: "),
        "{said}"
    );
    whole.test("ready", "echo mine; exit 7");
    assert_eq!(ready(true), (Some(7), "mine".into()));
    assert_eq!(ready(false).0, Some(1));
    // A renewal that was cut off can leave the campaign's own test out, and its word is then no yes.
    fs::remove_file(whole.host.dir.join("store/checks/whole/camp/ready-own")).unwrap();
    assert_ne!(ready(true).0, Some(0));
}

#[test]
fn a_join_with_a_go_that_can_name_no_go_file_is_refused() {
    let whole = Whole::new();
    let good = fs::read(whole.host.dir.join("whole.json")).unwrap();
    let intake = whole.host.path("");
    std::os::unix::fs::symlink(whole.at(""), whole.host.dir.join("link")).unwrap();
    for (fields, why) in [
        (
            json!({"go": "KIT-STORE-GO"}),
            "expected the absolute path of a file",
        ),
        (
            json!({"go": format!("{intake}/*/GO")}),
            "expected the absolute path of a file",
        ),
        (
            json!({"go": format!("{intake}/*")}),
            "expected the absolute path of a file",
        ),
        (
            json!({"go": format!("{intake}/KIT-STORE-*")}),
            "expected the absolute path of a file",
        ),
        (
            json!({"go": format!("{intake}/KIT-STORE-USED-1")}),
            "expected the absolute path of a file",
        ),
        (
            json!({"go": format!("{intake}/link/GO")}),
            "expected a directory without links",
        ),
        (json!({"go": format!("{intake}/absent/GO")}), "No such file"),
        (
            json!({"go_minutes": 5}),
            "`go_minutes` and `offer` need a `go`",
        ),
        (
            json!({"offer": {"minutes": 5}}),
            "`go_minutes` and `offer` need a `go`",
        ),
        (
            json!({"go": format!("{intake}/GO"), "offer": {"minute": 5}}),
            "unknown field `minute`",
        ),
        (
            json!({"go": format!("{intake}/GO"), "tree": null, "after": null}),
            "need a `tree`",
        ),
    ] {
        let mut join: Value = serde_json::from_slice(&good).unwrap();
        for (name, value) in fields.as_object().unwrap() {
            join[name] = value.clone();
        }
        fs::write(whole.host.dir.join("whole.json"), join.to_string()).unwrap();
        let said = whole.host.top(&["join", &whole.host.path("whole.json")], 1);
        assert!(said.contains(why), "{fields}: {said}");
    }
}

/// Release 1 stands. Release 2 was laid by the campaign's go and is on trial. The program `used` counts what the file
/// `count` holds and fails on a wrong text.
fn on_trial_by_a_go() -> (Whole, PathBuf) {
    let whole = Whole::new();
    let count = whole.host.path("count");
    fs::write(&count, "0\n").unwrap();
    let used =
        format!("! grep -q wrong LEAD.md || {{ echo a job lost its rows; exit 1; }}; cat {count}");
    script(&whole.host.dir.join("used"), &used);
    whole.renew(&[("used", "used".into())]);
    whole.turn(1, "read this\n");
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    let go = whole.waits_for("KIT-STORE-GO").join("KIT-STORE-GO");
    whole.turn(2, "read this\n");
    says(&go, "camp release 2\n").unwrap();
    let said = whole.host.pass();
    assert!(said.contains("camp holds release 2\n"), "{said}");
    (whole, go)
}

impl Whole {
    /// Ships a release whose file `a` holds N and whose lead text is LEAD.
    fn turn(&self, n: u64, lead: &str) {
        let n = n.to_string();
        self.ship(&[("LEAD.md", lead), ("ops/tick", TICK), ("a", &n), ("b", "1")]);
    }

    /// The time of the last write of each file of the campaign.
    fn times(&self) -> Vec<(String, std::time::SystemTime)> {
        let files = self.tree().into_iter();
        let path = |line: String| line.rsplit_once(' ').unwrap().0.to_owned();
        let seen = files.map(|(line, _)| path(line));
        let at = |path: &String| self.at(path).metadata().unwrap().modified().unwrap();
        seen.map(|path| (path.clone(), at(&path))).collect()
    }

    fn staged(&self) -> Vec<u64> {
        on_trial(&body(&self.host.dir.join("channel/head.json"))["kits"]["camp"])
    }
}

/// The numbers of the releases on trial in ROW of a head.
fn on_trial(row: &Value) -> Vec<u64> {
    let earlier = row["earlier"].as_array().cloned().unwrap_or_default();
    let all = earlier.iter().chain([&row["staged"]]);
    let all = all.filter_map(|staged| staged["release"]["generation"].as_u64());
    all.collect()
}

/// Release 3 fails at its check, behind its lay, or in use, with and without a change of the campaign. Rejects a store that
/// takes the files of release 2 along, one that asks for its go again, and one that ends its trial.
#[test]
fn a_later_release_that_fails_leaves_the_one_on_trial_with_its_files_its_go_and_its_trial() {
    for (by, own) in ["check", "after", "use"]
        .into_iter()
        .flat_map(|by| [(by, false), (by, true)])
    {
        let (whole, go) = on_trial_by_a_go();
        let state = whole.host.dir.join("store/state.json");
        let trial = || json_at(&state)["trials"].clone();
        if own {
            fs::write(whole.at("b"), "mine").unwrap();
            whole.revise();
        }
        let (files, times) = (whole.tree(), whole.times());
        let since = trial()["whole/camp"]["since"].clone();
        match by {
            "check" => whole.turn(3, ""),
            "after" => whole.turn(3, "poison\n"),
            _ => whole.turn(3, "wrong\n"),
        }
        says(&go, "camp release 3\n").unwrap();
        let said = whole.host.pass();
        assert_eq!(
            whole.read("a"),
            if by == "use" { "3" } else { "2" },
            "{by}: {said}"
        );
        if by == "check" {
            let last = trial()["whole/camp#2"].clone();
            assert_eq!(
                (&last["since"], &last["verdict"]),
                (&since, &json!("waits")),
                "{last}"
            );
            assert_eq!(whole.times(), times);
        }
        let said = whole.publish(&["advance"]);
        assert!(
            said.contains("camp release 3 is stopped: made-host: ")
                && said.contains("camp release 2 waits at made-host"),
            "{by}: {said}"
        );
        for _ in 0..3 {
            let said = whole.host.pass();
            assert_eq!(whole.tree(), files, "{by}: {said}");
            let word =
                "It was not tried without release 2, which was on trial too and can be the cause";
            assert!(
                said.contains("camp holds release 2")
                    && said.contains("Release 3 was stopped at ")
                    && said.contains(word),
                "{by}: {said}"
            );
            assert!(
                !said.contains("waits for the campaign's go"),
                "{by}: {said}"
            );
            assert!(
                said.contains("release 2 is on trial here: 0 of 5 uses"),
                "{by}: {said}"
            );
        }
        if by == "check" {
            assert_eq!(whole.times(), times, "the way back writes no file");
            assert_eq!(trial()["whole/camp"]["since"], since);
        }
        fs::write(whole.host.dir.join("count"), "5\n").unwrap();
        whole.host.pass();
        let said = whole.publish(&["advance"]);
        assert!(said.contains("camp release 2 stands"), "{by}: {said}");
        // The next one asks for a go as ever, and a stop of it leads back to release 2.
        whole.turn(6, "read six\n");
        let said = whole.host.pass();
        assert!(
            said.contains("camp release 6 waits for the campaign's go"),
            "{by}: {said}"
        );
        says(&go, "camp release 6\n").unwrap();
        whole.host.pass();
        assert_eq!(whole.read("a"), "6", "{by}");
        whole.publish(&["stop", "camp", "a doubt"]);
        let said = whole.host.pass();
        assert_eq!(whole.tree(), files, "{by}: {said}");
    }
}

/// Rejects a trial that ends or waits because a later release asks for the campaign's go.
#[test]
fn a_release_in_use_ends_its_trial_while_a_later_one_waits_for_the_campaign() {
    let (whole, go) = on_trial_by_a_go();
    whole.turn(3, "read three\n");
    let said = whole.host.pass();
    assert!(
        said.contains("camp release 3 waits for the campaign's go"),
        "{said}"
    );
    fs::write(whole.host.dir.join("count"), "5\n").unwrap();
    let said = whole.host.pass();
    assert!(
        said.contains("release 2 passed its trial here: 5 of 5 uses"),
        "{said}"
    );
    let said = whole.publish(&["advance"]);
    assert!(
        said.contains("camp release 2 stands") && said.contains("camp release 3 waits"),
        "{said}"
    );
    assert_eq!(whole.staged(), [3]);
    says(&go, "camp release 3\n").unwrap();
    whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    whole.publish(&["stop", "camp", "a doubt"]);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
}

/// Release 2 is stopped while its files stand and release 3 asks for the campaign's go. Rejects a store that leaves the
/// stopped files until that go, one that says nothing of it, and one that forgets release 3.
#[test]
fn a_stop_takes_the_files_in_use_back_while_a_later_release_waits_for_the_campaign() {
    for fails in [false, true] {
        let (whole, go) = on_trial_by_a_go();
        whole.turn(3, "read three\n");
        whole.host.pass();
        whole.publish(&["stop", "camp", "2", "it loses rows"]);
        if fails {
            // Release 1 passes its check here no more, so the files of release 2 stay, and release 3 is what remains.
            let own = whole.host.dir.join("store/checks/whole/camp/own/reads");
            script(&own, "! grep -q 1 \"$TREE/a\"");
        }
        let mut said = String::new();
        for _ in 0..4 {
            said = whole.host.pass();
        }
        assert_eq!(whole.read("a"), if fails { "2" } else { "1" }, "{said}");
        assert!(
            said.contains("Release 2 was stopped at ") && said.contains(": it loses rows"),
            "{said}"
        );
        assert!(
            said.contains("camp release 3 waits for the campaign's go"),
            "{said}"
        );
        let offers = whole.offers();
        let now = if fails { "2" } else { "1" };
        let word =
            format!(": it loses rows. The campaign has release {now}, and nothing is asked of it");
        assert!(
            offers.contains("whole: camp: Release 2 was stopped at ") && offers.contains(&word),
            "{offers}"
        );
        let desired = whole.desired();
        whole.host.pass();
        assert_eq!(whole.desired(), desired, "the store has come to rest");
        says(&go, "camp release 3\n").unwrap();
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "3", "{said}");
        let said = whole.host.pass();
        assert!(!said.contains("Release 2 was stopped"), "{said}");
        assert!(!whole.offers().contains("was stopped"));
        assert_eq!(whole.staged(), [3]);
    }
}

/// Neither release 2 nor release 3 was laid. Rejects a stop that lays one of them without the campaign's go, and one that
/// ends the wait of release 2.
#[test]
fn the_failure_of_a_later_release_lays_nothing_that_still_waits_for_a_go() {
    for stood in [false, true] {
        let whole = Whole::new();
        let go = whole.waits_for("KIT-STORE-GO").join("KIT-STORE-GO");
        whole.turn(1, "read this\n");
        says(&go, "all\ncamp release 1\n").unwrap();
        whole.host.pass();
        if stood {
            whole.turn(2, "read this\n");
        }
        whole.publish(&["sign", "camp"]);
        if !stood {
            whole.turn(2, "read this\n");
        }
        assert!(whole
            .host
            .pass()
            .contains("camp release 2 waits for the campaign's go"));
        whole.turn(3, "");
        assert!(whole.host.pass().contains("release 3 failed once"));
        let said = whole.publish(&["advance"]);
        assert!(said.contains("camp release 3 is stopped"), "{said}");
        for _ in 0..3 {
            let said = whole.host.pass();
            assert_eq!(whole.read("a"), "1", "{said}");
        }
        let said = whole.host.pass();
        assert!(
            said.contains("camp release 2 waits for the campaign's go"),
            "{said}"
        );
        let offers = whole.offers();
        assert!(
            offers.contains("camp release 2") && !offers.contains("release 3"),
            "{offers}"
        );
        says(&go, "camp release 2\n").unwrap();
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "2", "{said}");
    }
}

/// Release 2 has passed at the first host and is on trial at the second when release 3 comes to the first. Rejects a trial
/// of release 2 that ends with release 3, and one that waits for it at the first host.
#[test]
fn a_release_goes_through_its_later_stages_while_the_next_one_fails_at_the_first() {
    let fleet = Fleet::new();
    fleet.ship(2, "h1 / h2 / *");
    fleet.pass(1);
    fleet.work(1, 5);
    fleet.pass(1);
    assert!(fleet.advance().contains("release 2 goes on to h2"));
    fleet.round();
    let shell = fleet.host.path("shell");
    copy_program("/bin/sh", Path::new(&shell));
    fleet.ship_text(
        &format!("#!{shell}\necho release bad\n"),
        &["--stages", "h1 / *"],
    );
    fleet.round();
    assert_eq!(fleet.runs(), [3, 2, 1, 1, 1]);
    fleet.work(2, 5);
    fleet.pass(2);
    let said = fleet.advance();
    assert!(
        said.contains("release 2 goes on to *") && said.contains("release 3 waits at h1"),
        "{said}"
    );
    fleet.round();
    assert_eq!(fleet.runs(), [3, 2, 2, 2, 2]);
    // Release 3 fails in use.
    fs::remove_file(&shell).unwrap();
    assert_eq!(fleet.work(1, 1), "own x");
    fleet.pass(1);
    let said = fleet.advance();
    assert!(
        said.contains("release 3 is stopped: h1: ") && said.contains("release 2 waits at"),
        "{said}"
    );
    fleet.round();
    assert_eq!(fleet.runs(), [2, 2, 2, 2, 2]);
    for n in 1..=5 {
        assert_eq!(fleet.work(n, 5), "release 2 x");
        let said = fleet.pass(n);
        assert_eq!(said.contains("Release 3 was stopped at "), n == 1, "{said}");
    }
    let said = fleet.advance();
    assert!(said.contains("release 2 stands"), "{said}");
    assert_eq!(fleet.latest(), 2);
    // A release that is stopped takes the later one along no more than that one takes it.
    fleet.ship(6, "h1 / *");
    fleet.pass(1);
    fleet.ship(7, "h2 / *");
    fleet.pass(2);
    fleet.publish("stop", &["tool", "6", "a doubt"]);
    fleet.round();
    assert_eq!(fleet.runs(), [2, 7, 2, 2, 2]);
    fleet.work(2, 5);
    fleet.pass(2);
    assert!(fleet.advance().contains("release 7 goes on to *"));
    fleet.round();
    assert_eq!(fleet.runs(), [7, 7, 7, 7, 7]);
}

/// A host was away on a stopped release while the one ahead of it came to stand. Rejects a way back to the release that
/// stood when the stop came.
#[test]
fn a_host_that_was_away_goes_back_to_the_release_that_stands_by_now() {
    let fleet = Fleet::new();
    fleet.ship(2, "h1 / *");
    fleet.pass(1);
    fleet.ship(3, "h2 / *");
    fleet.pass(2);
    assert_eq!(fleet.runs(), [2, 3, 1, 1, 1]);
    fleet.publish("stop", &["tool", "3", "a doubt"]);
    for hosts in [&[1][..], &[1, 3, 4, 5]] {
        for n in hosts {
            fleet.pass(*n);
            fleet.work(*n, 5);
            fleet.pass(*n);
        }
        fleet.advance();
    }
    // Its report is too old to count, and the stage names no host of its own.
    let report = fleet.host.dir.join("channel/hosts/h2.json");
    change(&report, |report| report["at"] = ago(100 * 60).into());
    let said = fleet.advance();
    assert!(said.contains("release 2 stands"), "{said}");
    // Where the channel has no word on what it ran, it takes the one that stands.
    let store = fleet.host.dir.join("store-2");
    let kept = fleet.host.dir.join("store-2-kept");
    let copy = |from: &Path, to: &Path| {
        let done = Command::new("cp").arg("-a").arg(from).arg(to).status();
        assert!(done.unwrap().success());
    };
    copy(&store, &kept);
    let first = fleet.host.dir.join("channel/tool/releases/1.json");
    let aside = fleet.host.dir.join("aside.json");
    fs::rename(&first, &aside).unwrap();
    fleet.pass(2);
    assert_eq!(fleet.work(2, 1), "release 2 x");
    fs::rename(&aside, &first).unwrap();
    Command::new("chmod")
        .args(["-R", "u+w"])
        .arg(&store)
        .status()
        .unwrap();
    fs::remove_dir_all(&store).unwrap();
    copy(&kept, &store);
    // Else it goes back to what it ran, and takes the one that stands from there.
    fleet.pass(2);
    assert_eq!(fleet.runs()[1], 1);
    let said = fleet.pass(2);
    assert!(
        said.contains("runs release 2") && !said.contains("fault"),
        "{said}"
    );
    assert_eq!(fleet.work(2, 1), "release 2 x");
}

/// The pass is killed in the checks of the way back, once from release 3 to 2 and once from 2 to 1.
#[test]
fn a_way_back_that_a_kill_cut_leads_to_the_release_that_was_on_trial_here() {
    let host = Host::new();
    let publish = |words: &[&str]| {
        let (channel, key) = (host.path("channel.json"), host.path("key"));
        host.ok(&[&[words[0], &channel, &key][..], &words[1..]].concat())
    };
    host.ship("echo release 1 \"$@\"");
    host.pass();
    publish(&["sign", "tool"]);
    host.ship("echo release 2 \"$@\"");
    host.pass();
    host.ship("echo release 3 \"$@\"");
    host.pass();
    gated(&host);
    for (stopped, now) in [("3", "2"), ("2", "1")] {
        publish(&["stop", "tool", stopped, "a doubt"]);
        assert!(cut(&host), "{stopped}");
        for _ in 0..2 {
            let said = host.pass();
            assert_eq!(host.start(), format!("release {now} x"), "{said}");
            let word = format!("Release {stopped} was stopped at ");
            assert!(
                said.contains(&format!("runs release {now}, the newest")) && said.contains(&word),
                "{said}"
            );
        }
    }
    let judged = fs::read_to_string(host.dir.join("judged")).unwrap();
    assert_eq!(judged, "2000\n2000\n1000\n1000\n");
}

/// The channel gives the text of a release only once the campaign has asked for its list. Rejects a list that calls the
/// text of a publisher who wrote one absent.
#[test]
fn a_list_that_is_read_inside_a_pass_calls_no_text_absent() {
    let whole = Whole::new();
    whole.waits_for("KIT-STORE-GO");
    whole.turn(1, "read this\n");
    whole.host.pass();
    let parcel = whole.host.dir.join("channel/camp/releases/2.json");
    let (parcel, kept) = (
        parcel.to_str().unwrap().to_owned(),
        whole.host.path("kept.json"),
    );
    let own = whole.host.dir.join("strict");
    script(
        &own,
        &format!("[ -e {kept} ] || {{ mv {parcel} {kept} && mkfifo {parcel}; }}"),
    );
    whole.renew(&[("checks", json!({"reads": "strict"}))]);
    fs::remove_file(&kept).unwrap_or_default();
    whole.turn(2, "read this\n");
    let store = whole.host.path("store");
    let mut pass = whole.host.command().args(["pass", &store]).spawn().unwrap();
    let pipe = || fs::metadata(&parcel).is_ok_and(|seen| seen.file_type().is_fifo());
    awaits(pipe, || is_over(&mut pass));
    // This opens once the pass reads the text.
    let mut text = fs::File::options().write(true).open(&parcel).unwrap();
    let said = whole.offers();
    assert!(!said.contains("release 2"), "{said}");
    text.write_all(&fs::read(&kept).unwrap()).unwrap();
    drop(text);
    assert!(pass.wait().unwrap().success());
    let said = whole.offers();
    assert!(
        said.contains("whole: camp release 2: made. It changes"),
        "{said}"
    );
    // A channel that does not answer gives another word than a publisher who wrote nothing.
    let record = whole.host.dir.join("store/lays/whole.camp.json");
    change(&record, |held| {
        held["refusal"]["asks"]["text"] = Value::Null
    });
    let said = whole.offers();
    assert!(
        said.contains("the publisher's text has not been read yet"),
        "{said}"
    );
    fs::remove_file(&parcel).unwrap();
    fs::rename(&kept, &parcel).unwrap();
    whole.host.pass();
    assert!(whole.offers().contains("camp release 2: made. It changes"));
}

/// The first `remove` finds a job at work. Rejects a second one that finds no program, over the publisher's script too, and
/// a store that an earlier build left without one.
#[test]
fn a_second_remove_ends_what_a_job_held_up_and_the_first_one_names_what_stays() {
    for earlier in [false, true] {
        let host = Host::new();
        ship_self(&host, |p| File::append(p, b"one"));
        host.ship("[ \"$1\" != wait ] || exec sleep 600\necho release one \"$@\"");
        host.pass();
        assert!(fs::read_link(host.dir.join("store/program"))
            .unwrap()
            .starts_with(host.dir.join("store/store")));
        // One campaign has files and a go file that it used.
        let (page, intake) = (host.dir.join("page"), host.dir.join("intake"));
        directory(&page).unwrap();
        directory(&intake).unwrap();
        fs::set_permissions(&intake, Permissions::from_mode(0o755)).unwrap();
        let join = json!({"campaign": "reader", "kit": "text", "contract": "v1", "checks": {"reads": null},
            "tree": host.path("page"), "go": intake.join("GO").to_str().unwrap()});
        fs::write(host.dir.join("reader.json"), join.to_string()).unwrap();
        let tree = host.dir.join("text-1");
        script(&tree.join(".kit/checks/reads"), "exit 0");
        fs::write(tree.join("PAGE.md"), "one").unwrap();
        fs::write(tree.join("MORE.md"), "one").unwrap();
        let words = [
            "ship",
            &host.path("channel.json"),
            &host.path("key"),
            "text",
            "v1",
            tree.to_str().unwrap(),
            "reads",
        ];
        host.ok(&words);
        says(intake.join("GO"), "text release 1\n").unwrap();
        host.top(&["join", &host.path("reader.json")], 0);
        host.pass();
        fs::write(page.join("MORE.md"), "mine").unwrap();
        let stub = host.dir.join("ssh");
        script(&stub, "shift; exec \"$@\"");
        let remove = || {
            let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("on-host.sh");
            let mut call = Command::new(script);
            call.args(["there", "remove"]).env("KIT_STORE_SSH", &stub);
            let out = call
                .env("HOME", &host.dir)
                .env("KIT_STORE_TOP", host.dir.join("store"))
                .output()
                .unwrap();
            (out.status.code(), text(&[out.stdout, out.stderr].concat()))
        };
        let mut job = Command::new(host.dir.join("work/tool"))
            .arg("wait")
            .spawn()
            .unwrap();
        awaits(|| !host.uses().is_empty(), || is_over(&mut job));
        let (status, said) = remove();
        assert_eq!(status, Some(1), "{said}");
        assert!(
            said.contains("Run remove again when those jobs have ended"),
            "{said}"
        );
        let stays = format!(
            "reader: the files of text stay in {} at release 1: 2",
            page.display()
        );
        let used = format!(
            "reader: 1 used go file stays in {}: KIT-STORE-USED-text-release-1-20",
            intake.display()
        );
        assert!(said.contains(&stays) && said.contains(&used), "{said}");
        assert_eq!(host.start(), "own x");
        let program = host.dir.join("store/program");
        let version = Command::new(&program).arg("version").output();
        assert!(version.unwrap().status.success());
        if earlier {
            fs::remove_file(&program).unwrap();
        }
        let (status, said) = remove();
        assert_eq!(status, Some(1), "{said}");
        assert!(said.contains("a job that started from it runs"), "{said}");
        assert!(job.try_wait().unwrap().is_none(), "the job goes on");
        job.kill().unwrap();
        job.wait().unwrap();
        let (status, said) = remove();
        assert_eq!(status, Some(0), "{said}");
        assert!(!host.dir.join("store").exists());
        assert_eq!(fs::read_to_string(page.join("PAGE.md")).unwrap(), "one");
        let (status, said) = remove();
        assert!(
            status == Some(1) && said.contains("no store stands at"),
            "{said}"
        );
    }
}

/// The second program of the store is on trial when the third fails its first pass. Rejects a way back past the second.
#[test]
fn a_program_of_the_store_that_fails_leaves_the_one_that_is_on_trial() {
    let host = Host::new();
    let store = host.path("store");
    let publish = |words: &[&str]| {
        let (channel, key) = (host.path("channel.json"), host.path("key"));
        host.ok(&[&[words[0], &channel, &key][..], &words[1..]].concat())
    };
    let pass = || {
        let mut command = host.command().arg0_program(&host.dir.join("store/program"));
        let out = command.args(["pass", &store]).output().unwrap();
        assert!(out.status.success(), "{out:?}");
        text(
            &host
                .command()
                .args(["status", &store])
                .output()
                .unwrap()
                .stdout,
        )
    };
    ship_self(&host, |p| File::append(p, b"one"));
    pass();
    publish(&["sign", "kit-store"]);
    ship_self(&host, |p| File::append(p, b"two"));
    for _ in 0..3 {
        pass();
    }
    let second = program(&host);
    ship_failing_self(&host);
    pass();
    let run = |name: &str, word: &str| {
        let program = host.dir.join("store").join(name);
        Command::new(program).args([word, &store]).output().unwrap()
    };
    assert_eq!(run("program", "pass").status.code(), Some(5));
    assert!(run("previous", "back").status.success());
    assert!(pass().contains("release 3 failed its trial here: its first pass failed"));
    let said = publish(&["advance"]);
    assert!(
        said.contains("kit-store release 3 is stopped")
            && said.contains("kit-store release 2 waits"),
        "{said}"
    );
    for _ in 0..3 {
        let said = pass();
        assert!(
            said.contains("this-host kit-store: runs release 2, the newest"),
            "{said}"
        );
        assert_eq!(program(&host), second);
    }
    assert!(pass().contains("release 2 is on trial here: "));
}

/// Both releases on trial fail at one host, and the call that ends them reaches one channel alone. Rejects a next call that
/// brings the other channel to the last of the two ends only.
#[test]
fn two_trials_that_ended_in_one_channel_end_in_the_other_with_the_next_call() {
    let fleet = Fleet { host: Host::bare() };
    let host = &fleet.host;
    directory(host.dir.join("other")).unwrap();
    fs::copy(host.dir.join("channel.json"), host.dir.join("other.json")).unwrap();
    change(&host.dir.join("other.json"), |channel| {
        channel["source"] = host.path("other").into()
    });
    fleet.add(1, "channel.json");
    fleet.add(2, "other.json");
    let both = format!("{},{}", host.path("channel.json"), host.path("other.json"));
    let call = |word: &str, more: &[&str]| {
        let key = host.path("key");
        let words = [&[word, &both, &key][..], more].concat();
        let out = host.command().args(words).output().unwrap();
        (
            out.status.success(),
            text(&[out.stdout, out.stderr].concat()),
        )
    };
    let ship = |n: u32, body: &str, more: &[&str]| {
        let tree = host.dir.join(format!("both-{n}"));
        script(&tree.join("bin/tool"), body);
        let words = ["tool", "v1", tree.to_str().unwrap(), "says"];
        let (done, said) = call("ship", &[&words[..], more].concat());
        assert!(done, "{said}");
        fleet.pass(1);
        fleet.pass(2);
    };
    ship(1, "echo release 1", &[]);
    assert!(call("sign", &["tool"]).0);
    ship(2, "echo release 2", &["--stages", "h1 / h2"]);
    ship(3, "exit 3", &["--stages", "h1 / h2"]);
    let uses = "store-1/store/c1.tool/subscriptions/c1/tool/uses.jsonl";
    let fell = json!({"at": ago(-1), "pid": 1, "program": "bin/tool", "fallback": "made"});
    File::append(&host.dir.join(uses), format!("{fell}\n").as_bytes());
    fleet.pass(1);
    let mode = |mode: u32| {
        for place in ["other/tool", "other/tool/releases"] {
            fs::set_permissions(host.dir.join(place), Permissions::from_mode(mode)).unwrap();
        }
    };
    let row = |at: &str| body(&host.dir.join(at).join("head.json"))["kits"]["tool"].clone();
    mode(0o500);
    assert!(!call("advance", &[]).0);
    mode(0o700);
    assert_eq!(
        [on_trial(&row("channel")), on_trial(&row("other"))],
        [vec![], vec![2, 3]]
    );
    // The host of the first channel says no more of either.
    fleet.pass(1);
    let (done, said) = call("advance", &[]);
    assert!(done, "{said}");
    let row = row("other");
    assert_eq!(on_trial(&row), Vec::<u64>::new(), "{said}");
    assert_eq!(
        (&row["stops"][0]["of"], &row["back"]["of"]),
        (&json!(2), &json!(3)),
        "{row}"
    );
    assert!(
        row["stops"][0]["why"]
            .as_str()
            .unwrap()
            .starts_with("h1: a start took"),
        "{row}"
    );
}

/// A build ahead of 0.3.8 took a host back to the release that stands under the number of the way back. Rejects a later
/// build that takes this number for one behind the release that is still on trial.
#[test]
fn a_host_that_an_earlier_build_took_back_still_gets_the_release_on_trial() {
    let fleet = Fleet::new();
    fleet.ship(2, "h1 / *");
    fleet.pass(1);
    fleet.ship(3, "h2 / *");
    fleet.pass(2);
    fleet.publish("stop", &["tool", "3", "a doubt"]);
    fleet.pass(2);
    // The earlier build noted no release for that number.
    let bases = fleet.host.dir.join("store-2/checks/c2/tool/bases");
    assert_eq!(json_at(&bases), json!({"4000": 1}));
    fs::remove_file(&bases).unwrap();
    let said = fleet.pass(2);
    assert!(
        said.contains("runs release 4, the newest. Release 3 was stopped at "),
        "{said}"
    );
    fleet.work(1, 5);
    fleet.pass(1);
    assert!(fleet.advance().contains("release 2 goes on to *"));
    fleet.pass(2);
    assert_eq!(fleet.work(2, 1), "release 2 x");
}

/// Rejects a head that grows with each stop, and one that loses the end of a release with it.
#[test]
fn a_head_keeps_the_last_stops_and_a_host_leaves_each_release_that_ended_ahead_of_them() {
    let fleet = Fleet::new();
    fleet.ship(2, "h1 / *");
    fleet.pass(1);
    fleet.publish("stop", &["tool", "2", "a doubt"]);
    for _ in 0..10 {
        fleet.ship(9, "h2 / *");
        fleet.publish("stop", &["tool", "one more doubt"]);
    }
    let row = body(&fleet.host.dir.join("channel/head.json"))["kits"]["tool"].clone();
    let stops: Vec<_> = row["stops"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["of"].as_u64())
        .collect();
    assert_eq!((stops.len(), stops[0] > Some(2)), (8, true), "{row}");
    let said = fleet.pass(1);
    assert!(
        said.contains("runs release 1, the newest. Release 2 ended its trial ahead of release "),
        "{said}"
    );
}

/// Release 3 is stopped ahead of release 2, and a host was away on release 3 until both had ended. Rejects a stop that takes
/// the last one alone for the end of what no host lays.
#[test]
fn a_host_leaves_a_stopped_release_also_behind_the_stop_of_an_earlier_one() {
    let fleet = Fleet::new();
    fleet.ship(2, "h1 / *");
    fleet.pass(1);
    fleet.ship(3, "h2 / *");
    fleet.pass(2);
    for n in ["3", "2"] {
        fleet.publish("stop", &["tool", n, "a doubt"]);
    }
    fleet.round();
    assert_eq!(fleet.runs(), [1, 1, 1, 1, 1]);
}

/// Release 3 was laid by a go while release 2 still waited for one, on trial or as the one that stands. Rejects a stop of
/// release 3 that lays release 2, which no go names.
#[test]
fn a_stop_leads_to_no_release_that_the_campaign_never_ran() {
    for case in ["first", "on trial", "stands"] {
        let whole = Whole::new();
        let go = whole.waits_for("KIT-STORE-GO").join("KIT-STORE-GO");
        let turn = |n: &str, word: &str| {
            whole.turn(n.parse().unwrap(), "read this\n");
            says(&go, word).unwrap();
        };
        // A kit's first release has nothing behind it.
        let (waits, laid, now) = match case {
            "first" => ("1", "2", "2"),
            _ => ("2", "3", "1"),
        };
        if case != "first" {
            turn("1", "camp release 1\n");
            whole.host.pass();
        }
        if case == "stands" {
            turn(waits, "none\n");
            whole.publish(&["sign", "camp"]);
        } else {
            whole.publish(&["sign"]);
            turn(waits, "none\n");
        }
        whole.host.pass();
        turn(laid, &format!("camp release {laid}\n"));
        whole.host.pass();
        assert_eq!(whole.read("a"), laid, "{case}");
        whole.publish(&["stop", "camp", laid, "a doubt"]);
        for _ in 0..3 {
            let said = whole.host.pass();
            assert_eq!(whole.read("a"), now, "{case}: {said}");
        }
        let offers = whole.offers();
        assert_eq!(
            offers.contains("camp release 2: made"),
            case != "first",
            "{offers}"
        );
    }
}

/// Release 2 has failed here in use when release 3 comes. Rejects a stop of release 3 that brings release 2 back.
#[test]
fn a_stop_leads_to_no_release_that_failed_its_trial_here() {
    let (whole, go) = on_trial_by_a_go();
    fs::write(whole.host.dir.join("used"), "").unwrap();
    script(
        &whole.host.dir.join("used"),
        "grep -q 3 a || { echo a job lost its rows; exit 1; }; echo 0",
    );
    whole.renew(&[]);
    assert!(whole
        .host
        .pass()
        .contains("release 2 failed its trial here"));
    whole.turn(3, "read this\n");
    says(&go, "camp release 3\n").unwrap();
    whole.host.pass();
    assert_eq!(whole.read("a"), "3");
    whole.publish(&["stop", "camp", "3", "a doubt"]);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1", "{said}");
    // Release 2 ran here well when a later one came, and fails once that one is stopped.
    let (whole, go) = on_trial_by_a_go();
    let turn = |n: u64| {
        whole.turn(n, "read this\n");
        says(&go, format!("camp release {n}\n")).unwrap();
        whole.host.pass();
        assert_eq!(whole.read("a"), n.to_string());
        whole.publish(&["stop", "camp", &n.to_string(), "a doubt"]);
        let said = whole.host.pass();
        (whole.read("a"), said)
    };
    assert_eq!(turn(3).0, "2");
    fs::write(whole.at("LEAD.md"), "wrong\n").unwrap();
    assert!(whole
        .host
        .pass()
        .contains("release 2 failed its trial here"));
    fs::write(whole.at("LEAD.md"), "read this\n").unwrap();
    let (now, said) = turn(5);
    assert_eq!(now, "1", "{said}");
}

/// Release 2 is stopped, and release 3 is there ahead of the next pass. Rejects a store that leaves the stopped files until
/// the go for release 3.
#[test]
fn the_files_of_a_stopped_release_go_ahead_of_the_wait_of_a_later_one() {
    let (whole, _) = on_trial_by_a_go();
    whole.publish(&["stop", "camp", "it loses rows"]);
    whole.turn(4, "read four\n");
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "1", "{said}");
    let said = whole.host.pass();
    assert!(
        said.contains("camp release 4 waits for the campaign's go"),
        "{said}"
    );
}

/// The campaign's own revision of release 2 has to outlast the cleanup while two trees of release 3 are in use. Rejects a
/// way back that finds it gone.
#[test]
fn the_cleanup_leaves_the_tree_that_was_on_trial_ahead_of_a_later_release() {
    let (whole, go) = on_trial_by_a_go();
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    whole.turn(3, "read this\n");
    says(&go, "camp release 3\n").unwrap();
    whole.host.pass();
    whole.host.config(0, 0);
    for text in ["mine too", "mine again"] {
        let tick = format!("#!/bin/sh\necho {text}\n");
        write_program(&whole.at("ops/tick"), ">", tick.as_bytes());
        whole.revise();
        whole.host.pass();
    }
    whole.publish(&["stop", "camp", "3", "a doubt"]);
    let said = whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("b")], ["2", "mine"], "{said}");
    assert!(whole.read("ops/tick").contains("mine again"), "{said}");
}

/// The campaign ran its own revision of release 1 ahead of release 3, release 2 stands, and release 1 is withdrawn. Rejects
/// a stop of release 3 that waits for a tree which is nowhere any more, and one that loses the campaign's change.
#[test]
fn a_stop_leads_to_the_release_that_stands_where_the_one_before_it_is_withdrawn() {
    let whole = Whole::new();
    let go = whole.waits_for("KIT-STORE-GO").join("KIT-STORE-GO");
    let turn = |n: u64| {
        whole.turn(n, "read this\n");
        says(&go, format!("camp release {n}\n")).unwrap();
        whole.host.pass();
    };
    turn(1);
    fs::write(whole.at("b"), "mine").unwrap();
    whole.revise();
    whole.turn(2, "read this\n");
    whole.publish(&["sign", "camp"]);
    whole.host.config(0, 0);
    turn(3);
    assert_eq!([whole.read("a"), whole.read("b")], ["3", "mine"]);
    for _ in 0..2 {
        whole.host.pass();
    }
    whole.publish(&["withdraw", "camp", "1", "nobody needs it"]);
    whole.publish(&["stop", "camp", "a doubt"]);
    let said = whole.host.pass();
    assert_eq!([whole.read("a"), whole.read("b")], ["2", "mine"], "{said}");
}

/// A build ahead of 0.3.8 noted the release that stands as the one to go back to, also while it waited for a go. Rejects a
/// stop that lays it from that note.
#[test]
fn a_note_of_an_earlier_build_lays_nothing_without_a_go() {
    let whole = Whole::new();
    let go = whole.waits_for("KIT-STORE-GO").join("KIT-STORE-GO");
    whole.turn(1, "read this\n");
    says(&go, "camp release 1\n").unwrap();
    whole.host.pass();
    whole.turn(2, "read this\n");
    whole.publish(&["sign", "camp"]);
    whole.host.pass();
    whole.turn(3, "read this\n");
    whole.host.pass();
    let second = body(&whole.host.dir.join("channel/camp/releases/2.json"));
    let digest = second["release"]["digest"].clone();
    change(&whole.host.dir.join("store/state.json"), |state| {
        state["before"]["whole/camp"] = digest.clone();
        for later in ["before_of", "tried", "left"] {
            state.as_object_mut().unwrap().remove(later);
        }
    });
    whole.publish(&["stop", "camp", "a doubt"]);
    for _ in 0..3 {
        let said = whole.host.pass();
        assert_eq!(whole.read("a"), "1", "{said}");
    }
    assert!(whole.offers().contains("camp release 2: made"));
}

/// The lines of `fleet` that name a wait of more than an hour.
fn late(said: &str) -> Vec<&str> {
    said.lines()
        .filter(|line| line.contains("FAULT of ours"))
        .collect()
}

/// Release 2 waits for `ready`, for the go, and for the publisher. Rejects a fleet that is silent on one of these, one that
/// calls a timed run a fault, one that takes a hold without an end for a timed run, and one that names a short wait.
#[test]
fn a_lay_that_waits_for_more_than_an_hour_is_a_fault_in_the_fleet_and_a_timed_run_is_none() {
    let whole = Whole::new();
    let (lead, tick) = (("LEAD.md", "read this\n"), ("ops/tick", TICK));
    whole.ship(&[lead, tick, ("a", "1")]);
    whole.host.pass();
    whole.test("ready", "cat ../said; exit 1");
    let said = whole.host.dir.join("said");
    let ready = whole.host.dir.join("store/checks/whole/camp/ready");
    script(&ready, &format!("cat {}; exit 1", said.display()));
    fs::write(&said, "a gate run is at work\n").unwrap();
    whole.ship(&[lead, tick, ("a", "2")]);
    // A host reports a time that changed alone within ten minutes.
    let state = whole.host.dir.join("store/state.json");
    let fleet = || {
        change(&state, |state| state["reported"] = Value::Null);
        whole.host.pass();
        whole.host.ok(&["fleet", &whole.host.path("channel.json")])
    };
    let record = whole.host.dir.join("store/lays/whole.camp.json");
    let waited = |field: &str, minutes: i64| {
        change(&record, |held| {
            *held.pointer_mut(field).unwrap() = ago(minutes).into();
        });
    };
    assert_eq!(late(&fleet()), [""; 0]);
    waited("/refusal/since", 58);
    assert_eq!(late(&fleet()), [""; 0]);
    waited("/refusal/since", 61);
    let now = fleet();
    let named = late(&now);
    assert_eq!(named.len(), 1, "{now}");
    let words = [
        ": whole/camp: release 2 has waited since ",
        ": a gate run is at work",
    ];
    assert!(words.iter().all(|word| named[0].contains(word)), "{now}");
    let holds = [
        (
            "a run holds the lay, by var/timed/one: hold-lay: runs of an hour until 23:00",
            0,
        ),
        ("later 2099-12-26T23:00Z written hold-lay window", 0),
        ("a run holds the lay: hold-lay: until the driver says so", 1),
        ("hold-lay\\nat 23:00 a gate starts", 1),
        ("keeps waiting for the driver at 23:00", 1),
        (
            "keeps hold-lay: its hour does not read, so it holds each lay until 2099-12-26T23:00Z",
            1,
        ),
        (
            "/x/hold-lay is closed to others (mode 600), so nobody reads it. hold-lay holds each lay until 2099-12-26T23:00Z",
            1,
        ),
    ];
    for (why, faults) in holds {
        fs::write(&said, why.replace("\\n", "\n") + "\n").unwrap();
        let now = fleet();
        assert_eq!(late(&now).len(), faults, "{why}: {now}");
    }
    // The same for a release that waits for a go: the time of the first question counts.
    whole.waits_for("KIT-STORE-GO");
    let now = fleet();
    assert!(now.contains("waits for the campaign's go"), "{now}");
    waited("/refusal/since", 5);
    assert_eq!(late(&fleet()), [""; 0]);
    waited("/refusal/asks/since", 61);
    assert_eq!(late(&fleet()), [""; 0]);
    waited("/refusal/asks/since", 24 * 60 + 1);
    let now = fleet();
    let owed = "WAITS for the campaign's word: made-host: whole/camp: release 2 has waited since ";
    assert!(late(&now).is_empty() && now.contains(owed), "{now}");
    // And for one whose file the campaign changed too.
    whole.renew(&[("go", Value::Null)]);
    fs::write(whole.at("a"), "mine").unwrap();
    fleet();
    waited("/refusal/since", 61);
    let now = fleet();
    let named = late(&now);
    assert!(
        named.len() == 1 && named[0].contains("both changed a"),
        "{now}"
    );
    fs::write(whole.at("a"), "1").unwrap();
    whole.test("ready", "exit 0");
    assert_eq!(late(&fleet()), [""; 0]);
    assert_eq!(whole.read("a"), "2");
}

/// Release 2 stays at its first host. Rejects a fleet that is silent on the hosts behind it, and one that names the last
/// stage, which keeps the release from nobody.
#[test]
fn a_release_that_stays_at_one_host_for_more_than_an_hour_is_a_fault_in_the_fleet() {
    let fleet = Fleet::new();
    let head = fleet.host.dir.join("channel/head.json");
    let since = |minutes: i64| {
        let mut own = body(&head);
        own["kits"]["tool"]["staged"]["since"] = ago(minutes).into();
        sign_head(&fleet.host, &own);
        fleet.says()
    };
    fleet.ship(2, "h1 / *");
    fleet.pass(1);
    assert_eq!(late(&since(68)), [""; 0]);
    let said = since(71);
    let named = late(&said);
    let words = [
        "tool release 2 has not gone on from h1 since ",
        "h1: 0 of 5 uses",
    ];
    assert!(
        named.len() == 1 && words.iter().all(|word| named[0].contains(word)),
        "{said}"
    );
    fleet.work(1, 5);
    fleet.pass(1);
    let said = since(71);
    let named = late(&said);
    assert!(
        named.len() == 1 && named[0].contains("it has passed there, and a freeze"),
        "{said}"
    );
    assert!(fleet.advance().contains("goes on to *"));
    assert_eq!(late(&since(71)), [""; 0]);
}

/// Release 1 ended its trial ahead of release 2, as a head by the publisher of 0.3.7 says it, and release 2 runs. Nothing of
/// this kit stood yet.
fn one_that_ran_ahead_of_two() -> (Whole, PathBuf) {
    let whole = Whole::new();
    let lead = ("LEAD.md", "read this\n");
    let tick = ("ops/tick", TICK);
    let first = whole.made(&[lead, tick, ("a", "1"), (".kit/as-stands", "whole\n")]);
    for (path, body) in [lead, ("a", "1")] {
        whole.has(path, body);
    }
    script(&whole.at("ops/tick"), TICK);
    whole.ship_tree(&first, &[]);
    assert!(whole.host.pass().contains("camp holds release 1\n"));
    whole.publish(&["sign"]);
    whole.ship(&[lead, tick, ("a", "2"), ("new", "2")]);
    let head = whole.host.dir.join("channel/head.json");
    let mut own = body(&head);
    let row = own["kits"]["camp"].as_object_mut().unwrap();
    row["stands"] = Value::Null;
    row.remove("earlier");
    sign_head(&whole.host, &own);
    assert!(whole.host.pass().contains("camp holds release 2\n"));
    (whole, first)
}

/// Rejects a store that keeps the files of a stopped release because the one ahead of it never stood.
#[test]
fn a_stop_leads_back_to_the_release_that_ran_here_where_none_stood_yet() {
    let (whole, _) = one_that_ran_ahead_of_two();
    fs::write(whole.at("mine"), "mine").unwrap();
    whole.publish(&["stop", "camp", "2", "it starts a stopped job"]);
    for _ in 0..3 {
        let said = whole.host.pass();
        assert!(said.contains("camp holds release 1\n"), "{said}");
        assert!(said.contains("Release 2 was stopped at "), "{said}");
        let now = ["a", "new", "mine"].map(|path| whole.read(path));
        assert_eq!(now, ["1", "absent", "mine"], "{said}");
    }
    // The next release comes in like any other.
    whole.turn(3, "read this\n");
    let said = whole.host.pass();
    assert!(said.contains("camp holds release 3\n"), "{said}");
}

/// The way that a host takes whose build notes no such release.
#[test]
fn the_tree_of_an_earlier_release_shipped_again_takes_a_stopped_one_away() {
    let (whole, first) = one_that_ran_ahead_of_two();
    whole.publish(&["stop", "camp", "2", "it starts a stopped job"]);
    let state = whole.host.dir.join("store/state.json");
    change(&state, |state| state["tried"] = json!({}));
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "2", "{said}");
    assert!(
        said.contains("Nothing that ran here stands behind it"),
        "{said}"
    );
    whole.ship_tree(&first, &[]);
    let said = whole.host.pass();
    assert!(said.contains("camp holds release 3\n"), "{said}");
    let now = ["a", "new"].map(|path| whole.read(path));
    assert_eq!(now, ["1", "absent"], "{said}");
}

/// Release 1 holds `a`, and the campaign has `kept` and `also` of its own. Release 2 holds these two as they stand, changes
/// `a` and brings `new`.
fn adopted() -> Whole {
    let whole = Whole::new();
    whole.with(&[("a", "1")]);
    whole.host.pass();
    whole.publish(&["sign", "camp"]);
    whole.has("kept", "mine");
    directory(whole.at("deep")).unwrap();
    whole.has("deep/also", "mine too");
    whole.with(&[
        ("a", "2"),
        ("kept", "mine"),
        ("deep/also", "mine too"),
        ("new", "2"),
    ]);
    whole
}

impl Whole {
    /// Writes a file of the campaign that others can read, at any umask.
    fn has(&self, path: &str, body: &str) {
        fs::write(self.at(path), body).unwrap();
        fs::set_permissions(self.at(path), Permissions::from_mode(0o644)).unwrap();
    }

    /// Ships a release with the lead text, the tick and MORE.
    fn with(&self, more: &[(&str, &str)]) {
        let both = [("LEAD.md", "read this\n"), ("ops/tick", TICK)];
        self.ship(&[&both[..], more].concat());
    }

    /// What stands at `a`, `kept`, `deep/also` and `new`.
    fn four(&self) -> [String; 4] {
        ["a", "kept", "deep/also", "new"].map(|path| self.read(path))
    }
}

/// Each way back from release 2: the campaign's test behind the lay, a stop, and a release without these files. Rejects a
/// store that removes what the campaign had ahead of the kit, and one that keeps what the lay itself brought.
#[test]
fn a_way_back_removes_what_the_lay_brought_and_nothing_that_stood_there_before() {
    let one = ["1", "mine", "mine too", "absent"];
    let two = ["2", "mine", "mine too", "2"];
    let whole = adopted();
    whole.test(
        "after",
        "[ \"$GENERATION\" -lt 2000 ] || { echo a page is bad; exit 1; }",
    );
    let said = whole.host.pass();
    assert!(said.contains("a page is bad"), "{said}");
    assert_eq!(whole.four(), one, "{said}");
    let whole = adopted();
    whole.host.pass();
    assert_eq!(whole.four(), two);
    whole.publish(&["stop", "camp", "2", "a doubt"]);
    let said = whole.host.pass();
    assert_eq!(whole.four(), one, "{said}");
    assert!(
        said.contains("It has 2 no more, which stood here ahead of the kit"),
        "{said}"
    );
    assert!(said.contains("stay: deep/also, kept"), "{said}");
    let whole = adopted();
    whole.host.pass();
    whole.with(&[("a", "3")]);
    let said = whole.host.pass();
    assert_eq!(whole.four(), ["3", "mine", "mine too", "absent"], "{said}");
    // They are no more the kit's, so a change of one is none of the release's, and a later release that has one waits.
    fs::write(whole.at("kept"), "later").unwrap();
    let said = whole.host.pass();
    assert!(!said.contains("changed by the campaign"), "{said}");
    whole.with(&[("a", "4"), ("kept", "4")]);
    let said = whole.host.pass();
    assert!(said.contains("both changed kept"), "{said}");
    assert_eq!(whole.read("kept"), "later");
}

/// The campaign writes in a file that release 2 took as it stood. Rejects a way back that waits for the publisher because of
/// it, and one that takes the change away, with and without a revision of the campaign.
#[test]
fn a_way_back_leaves_the_campaigns_change_in_a_file_that_stood_there_before() {
    for (stops, revises) in [(true, false), (true, true), (false, false), (false, true)] {
        let whole = adopted();
        whole.host.pass();
        fs::write(whole.at("kept"), "edited").unwrap();
        whole.host.pass();
        if revises {
            whole.revise();
            whole.host.pass();
        }
        match stops {
            true => {
                whole.publish(&["stop", "camp", "2", "a doubt"]);
            }
            false => whole.with(&[("a", "1")]),
        }
        let said = whole.host.pass();
        let now = whole.four();
        assert_eq!(
            now,
            ["1", "edited", "mine too", "absent"],
            "{stops} {revises}: {said}"
        );
        assert!(!said.contains("both changed"), "{stops} {revises}: {said}");
    }
}

/// Release 2 takes `kept` as it stands and release 3 changes it. Rejects a way back by one release that loses the file, and
/// one by two that leaves the bytes of release 3 in the campaign's file.
#[test]
fn a_way_back_over_two_releases_gives_the_campaigns_file_its_former_bytes() {
    for edited in [false, true] {
        let whole = adopted();
        whole.host.pass();
        whole.with(&[
            ("a", "3"),
            ("kept", "3"),
            ("deep/also", "mine too"),
            ("new", "3"),
        ]);
        whole.host.pass();
        assert_eq!(whole.four(), ["3", "3", "mine too", "3"]);
        if edited {
            fs::write(whole.at("kept"), "edited").unwrap();
            whole.publish(&["stop", "camp", "2", "a doubt"]);
            whole.publish(&["stop", "camp", "3", "a doubt"]);
        } else {
            whole.publish(&["stop", "camp", "3", "a doubt"]);
            let said = whole.host.pass();
            assert_eq!(whole.four(), ["2", "mine", "mine too", "2"], "{said}");
            whole.publish(&["stop", "camp", "2", "a doubt"]);
        }
        let said = whole.host.pass();
        let kept = if edited { "edited" } else { "mine" };
        assert_eq!(whole.four(), ["1", kept, "mine too", "absent"], "{said}");
        assert_eq!(whole.strays(), "");
    }
    let whole = adopted();
    whole.host.pass();
    whole.with(&[("a", "3"), ("kept", "3")]);
    whole.host.pass();
    assert_eq!(whole.four(), ["3", "3", "mine too", "absent"]);
    // Its bytes of before the kit count, and not those of the release that changed it first.
    whole.with(&[("a", "3"), ("kept", "33")]);
    whole.host.pass();
    assert_eq!(whole.read("kept"), "33");
    whole.with(&[("a", "4")]);
    let said = whole.host.pass();
    assert_eq!(whole.four(), ["4", "mine", "mine too", "absent"], "{said}");
    let was = whole.host.dir.join("store/lays/whole.camp.was");
    assert!(!was.join("kept").exists());
}

/// An earlier build laid release 2 and noted nothing of whose file each is. Rejects a way back that guesses.
#[test]
fn a_way_back_from_the_lay_of_an_earlier_build_removes_no_file() {
    let whole = adopted();
    whole.host.pass();
    change(&whole.host.dir.join("store/lays/whole.camp.json"), |held| {
        let held = held.as_object_mut().unwrap();
        for field in ["made", "was", "let_go", "forgotten"] {
            held.remove(field);
        }
    });
    whole.publish(&["stop", "camp", "2", "a doubt"]);
    let said = whole.host.pass();
    assert_eq!(whole.four(), ["1", "mine", "mine too", "2"], "{said}");
    assert!(
        said.contains("or came by an earlier build of the store, so they stay: "),
        "{said}"
    );
    assert!(said.contains("deep/also, kept, new"), "{said}");
}

/// Kills the pass at each moment of the lay of release 2, of the lay of release 3 and of each way back, and then leaves, removes or
/// goes on. Rejects a store that loses a byte of what the campaign had ahead of the kit.
#[test]
fn a_kill_at_any_moment_of_a_lay_or_its_way_back_keeps_what_stood_there_before() {
    let killed = |whole: &Whole, micros: u64| {
        let mut command = whole.host.command();
        let command = command.args(["pass", &whole.host.path("store")]);
        let mut pass = command.stderr(Stdio::null()).spawn().unwrap();
        std::thread::sleep(Duration::from_micros(micros));
        let _ = pass.kill();
        pass.wait().unwrap();
        let [_, kept, also, _] = whole.four();
        assert!(
            ["mine", "3"].contains(&&*kept) && also == "mine too",
            "{kept} {also}"
        );
    };
    for n in 0..36u64 {
        let micros = 2000 + n * 1700;
        let whole = adopted();
        if n % 3 == 0 {
            whole.test(
                "after",
                "[ \"$GENERATION\" -lt 2000 ] || { sleep 0.01; exit 1; }",
            );
        }
        killed(&whole, micros);
        whole.host.pass();
        if n % 3 == 0 {
            assert_eq!(whole.four(), ["1", "mine", "mine too", "absent"], "{n}");
            continue;
        }
        assert_eq!(whole.four(), ["2", "mine", "mine too", "2"], "{n}");
        whole.with(&[
            ("a", "3"),
            ("kept", "3"),
            ("deep/also", "mine too"),
            ("new", "2"),
        ]);
        killed(&whole, micros);
        whole.host.pass();
        assert_eq!(whole.four(), ["3", "3", "mine too", "2"], "{n}");
        whole.publish(&["stop", "camp", "2", "a doubt"]);
        whole.publish(&["stop", "camp", "3", "a doubt"]);
        killed(&whole, micros);
        if n % 3 == 1 {
            let said = whole.host.pass();
            assert_eq!(
                whole.four(),
                ["1", "mine", "mine too", "absent"],
                "{n}: {said}"
            );
            assert_eq!(whole.strays(), "", "{n}");
            continue;
        }
        // The campaign leaves right behind the kill, so its files are those of one of the two releases.
        match n % 2 {
            0 => whole.host.top(&["leave", "whole", "camp"], 0),
            _ => whole.host.top(&["remove"], 0),
        };
        let now = whole.four();
        let either = [
            ["3", "3", "mine too", "2"],
            ["1", "mine", "mine too", "absent"],
        ];
        assert!(either.iter().any(|one| now == *one), "{n}: {now:?}");
        assert_eq!(whole.strays(), "", "{n}");
    }
}

/// Rejects a `leave` and a `remove` that take a file with them.
#[test]
fn a_leave_and_a_removal_keep_each_file_of_the_kit() {
    for words in [&["leave", "whole", "camp"][..], &["remove"]] {
        let whole = adopted();
        whole.host.pass();
        whole.with(&[
            ("a", "3"),
            ("kept", "3"),
            ("deep/also", "mine too"),
            ("new", "2"),
        ]);
        whole.host.pass();
        whole.host.top(words, 0);
        assert_eq!(whole.four(), ["3", "3", "mine too", "2"], "{words:?}");
        assert!(!whole.host.dir.join("store/lays/whole.camp.was").exists());
    }
}

/// Rejects a store that still reads a file that was taken out, that lays or removes it, and a call that writes in the campaign
/// or takes a wrong name.
#[test]
fn a_path_that_was_taken_out_is_opened_laid_and_removed_no_more() {
    let whole = adopted();
    whole.host.pass();
    let list = whole.host.dir.join("list");
    let call = |text: &str, status: i32| {
        fs::write(&list, text).unwrap();
        let words = ["forget-paths", "whole", "camp", &whole.host.path("list")];
        whole.host.top(&words, status)
    };
    fs::write(whole.at("kept"), "secret").unwrap();
    let read = || {
        let state = whole.host.dir.join("store/state.json");
        change(&state, |state| {
            state["read_at"] = "2020-01-01T00:00:00.000Z".into()
        });
        whole.host.pass()
    };
    read();
    let times = whole.times();
    call("kept\nabsent\n", 1);
    call("../kept\n", 1);
    let journal = whole.host.dir.join("store/lays/whole.camp.journal");
    fs::write(&journal, "{}").unwrap();
    assert!(call("kept\n", 1).contains("a lay did not end"));
    fs::remove_file(&journal).unwrap();
    let said = read();
    assert!(
        said.contains("with 1 changed by the campaign: kept"),
        "{said}"
    );
    let said = call("kept\n", 0);
    // The sum of a withheld file goes at once.
    let record = whole.host.dir.join("store/lays/whole.camp.json");
    assert_eq!(json_at(&record)["changed"], json!({}));
    assert!(said.contains("opens 1 files of camp no more"), "{said}");
    call("kept\n", 0);
    assert_eq!(whole.times(), times);
    let said = read();
    assert!(
        said.contains("holds release 2, without 1 that `forget-paths` took out"),
        "{said}"
    );
    assert!(!said.contains("changed by"), "{said}");
    // A release that still has it is refused, a stop goes round it, and one without it leaves it alone.
    whole.with(&[("a", "3"), ("kept", "3")]);
    let said = whole.host.pass();
    assert!(
        said.contains("1 of its files stand in the campaign and off its list"),
        "{said}"
    );
    assert_eq!(whole.four(), ["2", "secret", "mine too", "2"]);
    whole.with(&[("a", "4"), ("deep/also", "mine too")]);
    let said = whole.host.pass();
    assert_eq!(
        whole.four(),
        ["4", "secret", "mine too", "absent"],
        "{said}"
    );
    whole.publish(&["stop", "camp", "4", "a doubt"]);
    whole.publish(&["stop", "camp", "3", "a doubt"]);
    let said = whole.host.pass();
    assert_eq!(whole.four(), ["2", "secret", "mine too", "2"], "{said}");
    assert!(!said.contains("changed by"), "{said}");
}

/// A kit that starts by its links has no directory in which a file could stay. Rejects a way back that drops the campaign's
/// change of a file which the release ahead of it lacks.
#[test]
fn a_way_back_of_a_kit_without_a_directory_waits_where_it_would_lose_a_change() {
    let host = Host::new();
    let tree = |name: &str, lib: Option<&str>| {
        let tree = host.dir.join(name);
        script(&tree.join("bin/tool"), "echo release \"$@\"");
        if let Some(lib) = lib {
            fs::write(tree.join("lib"), lib).unwrap();
        }
        tree.to_str().unwrap().to_owned()
    };
    let (channel, key) = (host.path("channel.json"), host.path("key"));
    let ship = |tree: &str| {
        let words = ["ship", &channel, &key, "tool", "v1", tree, "says", "made"];
        host.ok(&words);
    };
    ship(&tree("one", None));
    host.pass();
    host.ok(&["sign", &channel, &key, "tool"]);
    ship(&tree("two", Some("2")));
    host.pass();
    host.top(&["revise", "made", "tool", &tree("own", Some("mine"))], 0);
    host.ok(&["stop", &channel, &key, "tool", "a doubt"]);
    let said = host.pass();
    assert!(said.contains("both changed lib"), "{said}");
    assert!(
        said.contains("release 2 in this campaign's own revision 1"),
        "{said}"
    );
}

/// The campaign had `p/q` and later has a file `p`. Rejects a copy of the first that keeps the second from its place.
#[test]
fn a_file_in_the_place_of_a_former_directory_is_changed_like_any_other() {
    let whole = Whole::new();
    whole.with(&[("a", "1")]);
    whole.host.pass();
    directory(whole.at("p")).unwrap();
    whole.has("p/q", "mine");
    whole.with(&[("p/q", "mine")]);
    whole.host.pass();
    whole.with(&[("p/q", "2")]);
    whole.host.pass();
    assert_eq!(whole.read("p/q"), "2");
    whole.with(&[("a", "3")]);
    whole.host.pass();
    assert_eq!(whole.read("p/q"), "mine");
    fs::remove_dir_all(whole.at("p")).unwrap();
    whole.has("p", "a page");
    whole.with(&[("p", "a page")]);
    whole.host.pass();
    whole.with(&[("p", "4")]);
    let said = whole.host.pass();
    assert_eq!(whole.read("p"), "4", "{said}");
}

/// Release 1 was stopped, and so many others behind it that the head names it no more. Rejects a way back to it.
#[test]
fn a_stop_leads_to_no_release_whose_own_stop_the_head_can_have_lost() {
    let whole = Whole::new();
    let ship = |n: u32| {
        let n = n.to_string();
        whole.with(&[("a", &n)]);
    };
    let stop = |n: u32| {
        whole.publish(&["stop", "camp", &n.to_string(), "a doubt"]);
    };
    whole.publish(&["sign"]);
    ship(1);
    whole.host.pass();
    ship(2);
    whole.host.pass();
    stop(2);
    whole.host.pass();
    assert_eq!(whole.read("a"), "1");
    stop(1);
    whole.host.pass();
    for n in 3..12 {
        ship(n);
        stop(n);
    }
    ship(12);
    whole.host.pass();
    assert_eq!(whole.read("a"), "12");
    stop(12);
    let said = whole.host.pass();
    assert_eq!(whole.read("a"), "12", "{said}");
    assert!(
        said.contains("Nothing that ran here stands behind it"),
        "{said}"
    );
}

/// A campaign whose kit stands in `kit.1` and whose program `live` names the directory. It holds release 2, which changed
/// `a` and brought `new`, and release 1 ran there first.
fn moving() -> Whole {
    moving_from(&[])
}

/// The same, where the campaign had the files HAD ahead of the kit.
fn moving_from(had: &[(&str, &str)]) -> Whole {
    let whole = Whole::new();
    whole.publish(&["sign"]);
    let (camp, names) = (whole.at(""), whole.host.path("names"));
    directory(camp.join("kit.1")).unwrap();
    for (path, body) in had {
        let file = camp.join("kit.1").join(path);
        fs::write(&file, body).unwrap();
        fs::set_permissions(&file, Permissions::from_mode(0o644)).unwrap();
    }
    fs::write(&names, camp.join("kit.1").to_str().unwrap()).unwrap();
    script(
        &whole.host.dir.join("live"),
        &format!("echo looking; cat {names}"),
    );
    whole.host.top(&["leave", "whole", "camp"], 0);
    whole.renew(&[("tree", Value::Null), ("tree_from", "live".into())]);
    whole.with(&[("a", "1"), ("b", "1"), ("c", "1")]);
    whole.host.pass();
    whole.with(&[("a", "2"), ("b", "1"), ("c", "1"), ("new", "2")]);
    whole.host.pass();
    assert_eq!(whole.of("kit.1"), ["2", "1", "1", "2"]);
    whole
}

/// A lay had changed a file of the campaign's, and the campaign goes to a new directory. Rejects a store that drops the former text
/// without a word.
#[test]
fn a_move_names_each_file_whose_former_text_goes() {
    let whole = moving_from(&[("a", "1"), ("b", "1")]);
    whole.fold("kit.2", &[]);
    whole.host.pass();
    let said = whole.host.pass();
    assert!(
        said.contains("as they read now. What these were ahead of the kit is gone: a\n")
            || said.contains("ahead of the kit is gone: a. "),
        "{said}"
    );
    assert_eq!(whole.of("kit.1"), ["2", "1", "1", "2"]);
}

impl Whole {
    /// What stands in DIR at `a`, `b`, `c` and `new`.
    fn of(&self, dir: &str) -> [String; 4] {
        ["a", "b", "c", "new"].map(|path| self.read(&format!("{dir}/{path}")))
    }

    /// The campaign joins KIT too, with its files in DIR.
    fn join_beside(&self, kit: &str, dir: &Path) {
        let file = self.host.dir.join(format!("{kit}.json"));
        let mut join = json_at(&self.host.dir.join("whole.json"));
        join["kit"] = kit.into();
        join["checks"] = json!({"any": "any"});
        join["tree"] = dir.to_str().unwrap().trim_end_matches('/').into();
        join["tree_from"] = Value::Null;
        script(&self.host.dir.join("any"), "exit 0");
        fs::write(&file, join.to_string()).unwrap();
        self.host.top(&["join", file.to_str().unwrap()], 0);
    }

    fn ship_beside(&self, kit: &str, files: &[(&str, &str)]) {
        let name = format!("o-{}", NEXT.fetch_add(1, Ordering::Relaxed));
        let tree = self.host.dir.join(name);
        directory(&tree).unwrap();
        for (path, body) in files {
            fs::write(tree.join(path), body).unwrap();
        }
        self.publish(&["ship", kit, "v1", tree.to_str().unwrap(), "any"]);
    }

    /// The run copies its kit from another place to DIR, as it was ahead of release 2, and goes on there.
    fn fold(&self, dir: &str, more: &[(&str, &str)]) {
        let at = self.at(dir);
        directory(at.join("ops")).unwrap();
        script(&at.join("ops/tick"), TICK);
        for (path, body) in [
            ("LEAD.md", "read this\n"),
            ("a", "1"),
            ("b", "1"),
            ("c", "1"),
        ] {
            self.has(&format!("{dir}/{path}"), body);
        }
        for (path, body) in more {
            self.has(&format!("{dir}/{path}"), body);
        }
        self.points(at.to_str().unwrap());
    }

    fn points(&self, to: &str) {
        fs::write(self.host.dir.join("names"), to).unwrap();
    }
}

/// Rejects a store that lays on in the former directory, that writes in the new one as it takes it in, that takes a file of
/// the campaign for its own, that goes over at the first word, and one that loses a file of the former directory.
#[test]
fn a_kit_whose_directory_gets_another_name_is_taken_in_there_as_it_stands() {
    let whole = moving();
    whole.fold("kit.2", &[("b", "mine"), ("own", "own")]);
    fs::set_permissions(whole.at("kit.2/c"), Permissions::from_mode(0o600)).unwrap();
    whole.with(&[("a", "3"), ("b", "1"), ("c", "1"), ("new", "2")]);
    let (times, camp) = (whole.times(), whole.at(""));
    let two = camp.join("kit.2").to_str().unwrap().to_owned();
    let said = whole.host.pass();
    assert!(
        said.contains(&format!("Its directory is {two} now")),
        "{said}"
    );
    assert_eq!(whole.times(), times, "{said}");
    // The second word counts. What the release had there is its own, and each other file is left out by its name.
    let record = whole.host.dir.join("store/lays/whole.camp.json");
    whole.test("ready", "echo busy; exit 1");
    let said = whole.host.pass();
    assert_eq!(whole.times(), times, "{said}");
    assert!(
        said.contains(&format!(
            "{two} holds release 2. The campaign went on to it from "
        )),
        "{said}"
    );
    assert!(
        said.contains("with 2 files as the release has them"),
        "{said}"
    );
    assert!(
        said.contains("Left out, as they read otherwise there: a, b, c, new"),
        "{said}"
    );
    let held = json_at(&record);
    let files: Vec<_> = held["files"].as_object().unwrap().keys().collect();
    assert_eq!(files, ["LEAD.md", "ops/tick"]);
    // The publisher gets each of them that is open, and no release is on trial where its files are left out.
    let sent = whole.host.dir.join("sent");
    whole
        .host
        .top(&["changed", "whole", "camp", sent.to_str().unwrap()], 0);
    let sent =
        ["a", "b", "c"].map(|path| fs::read_to_string(sent.join(path)).unwrap_or("none".into()));
    assert_eq!(sent, ["1", "mine", "none"]);
    assert!(
        said.contains("release 2 is on trial here: 4 of its files are left out"),
        "{said}"
    );
    // One that the campaign withholds is named no more.
    let list = whole.host.dir.join("list");
    fs::write(&list, "c\n").unwrap();
    let words = ["forget-paths", "whole", "camp", list.to_str().unwrap()];
    let forgets = whole.host.dir.join("store/lays/whole.camp.json");
    let before = fs::read(&forgets).unwrap();
    whole.host.top(&words, 0);
    assert_eq!(json_at(&forgets)["left_out"].get("c"), None);
    fs::write(&forgets, before).unwrap();
    // The next release lays what the new directory has in an earlier form or lacks. It leaves the campaign's change and its
    // closed file where it changes neither.
    whole.test("ready", "exit 0");
    let said = whole.host.pass();
    assert_eq!(whole.of("kit.2"), ["3", "mine", "1", "2"], "{said}");
    assert_eq!(whole.of("kit.1"), ["2", "1", "1", "2"], "{said}");
    assert!(
        said.contains("holds release 3, with 2 changed by the campaign: b, c (closed)"),
        "{said}"
    );
    // A release that changes the campaign's file waits.
    whole.with(&[("a", "3"), ("b", "4"), ("c", "1"), ("new", "2")]);
    let said = whole.host.pass();
    assert!(said.contains("both changed b"), "{said}");
    // A release without them takes away what the store brought there. What the campaign had is as it was.
    whole.publish(&["stop", "camp", "4", "a doubt"]);
    whole.with(&[("b", "1")]);
    let said = whole.host.pass();
    assert_eq!(whole.of("kit.2"), ["1", "mine", "1", "absent"], "{said}");
    assert_eq!(whole.read("kit.2/own"), "own");
    whole.host.top(&["leave", "whole", "camp"], 0);
    assert_eq!(whole.of("kit.2"), ["1", "mine", "1", "absent"]);
}

/// Rejects a store that lays while nobody knows where, one that follows a link or a wrong word, and one that goes over at a
/// word that the campaign took back.
#[test]
fn nothing_is_laid_while_the_program_names_no_directory() {
    let whole = moving();
    whole.test("after", "exit 0");
    whole.fold("kit.2", &[]);
    std::os::unix::fs::symlink(whole.at("kit.2"), whole.at("link")).unwrap();
    let trial = |said: &str, why: &str| {
        let line = format!("whole/camp: release 2 is on trial here: {why}");
        assert!(said.contains(&line), "{said}");
    };
    trial(
        &whole.host.pass(),
        "the campaign has gone on to another directory",
    );
    // A join that names its directory by itself again has no move open.
    let first = whole.at("kit.1").to_str().unwrap().to_owned();
    whole.renew(&[("tree", first.clone().into()), ("tree_from", Value::Null)]);
    trial(&whole.host.pass(), "its files stand since ");
    whole.points(&first);
    whole.renew(&[("tree", Value::Null), ("tree_from", "live".into())]);
    whole.points("");
    trial(&whole.host.pass(), "a fault since ");
    whole.with(&[("a", "3"), ("b", "1"), ("c", "1"), ("new", "2")]);
    let link = whole.at("link").to_str().unwrap().to_owned();
    for word in [&*link, "kit.2", "", "/absent"] {
        whole.points(word);
        for _ in 0..2 {
            let said = whole.host.pass();
            assert!(
                said.contains("in directory of whole/camp: "),
                "{word}: {said}"
            );
            assert!(
                said.contains("Nothing is laid until it names one"),
                "{word}: {said}"
            );
        }
        assert_eq!(whole.of("kit.1"), ["2", "1", "1", "2"], "{word}");
    }
    script(
        &whole.host.dir.join("store/checks/whole/camp/live"),
        "echo a fold is open; exit 3",
    );
    assert!(whole
        .host
        .pass()
        .contains("ended with exit status: 3: a fold is open"));
    // A kill in the middle of a lay is taken back also while the program fails.
    let names = whole.host.path("names");
    let live = whole.host.dir.join("store/checks/whole/camp/live");
    script(&live, &format!("cat {names}"));
    let after = whole.host.dir.join("store/checks/whole/camp/after");
    script(&after, "kill -9 $PPID; sleep 5");
    whole.points(&first);
    let mut pass = whole.host.command();
    let pass = pass.args(["pass", &whole.host.path("store")]).output();
    assert!(!pass.unwrap().status.success());
    assert_eq!(whole.of("kit.1"), ["3", "1", "1", "2"]);
    whole.points("");
    let said = whole.host.pass();
    assert_eq!(whole.of("kit.1"), ["2", "1", "1", "2"], "{said}");
    script(&after, "exit 0");
    whole.points(whole.at("kit.2").to_str().unwrap());
    whole.host.pass();
    whole.points(whole.at("kit.1").to_str().unwrap());
    let said = whole.host.pass();
    assert_eq!(whole.of("kit.1"), ["3", "1", "1", "2"], "{said}");
    assert_eq!(whole.of("kit.2"), ["1", "1", "1", "absent"], "{said}");
    assert!(!said.contains("fault since"), "{said}");
}

/// The pass that goes over is killed behind its record. Rejects a store that then loses the names it left out, and a renewed
/// join that is refused because the directory has moved.
#[test]
fn a_kill_between_the_two_writes_of_a_move_loses_no_name() {
    let whole = moving();
    let joined = whole.host.dir.join("store/joins/whole.camp.json");
    let before = fs::read(&joined).unwrap();
    whole.fold("kit.2", &[("b", "mine")]);
    whole.host.pass();
    whole.host.pass();
    // The campaign points back to the former directory behind that kill. The store lets it go like any other.
    fs::write(&joined, &before).unwrap();
    whole.points(whole.at("kit.1").to_str().unwrap());
    let said = whole.host.pass();
    assert!(
        said.contains("Its directory is ") && said.contains("/kit.1 now"),
        "{said}"
    );
    fs::write(&joined, before).unwrap();
    whole.points(whole.at("kit.2").to_str().unwrap());
    let said = whole.host.pass();
    assert!(
        said.contains("Left out, as they read otherwise there: a, b, new"),
        "{said}"
    );
    assert_eq!(
        json_at(&joined)["join"]["tree"],
        whole.at("kit.2").to_str().unwrap()
    );
    // A kit whose turn comes ahead of this one finds the files where the record has them.
    whole.ship_beside("ahead", &[("c", "1")]);
    let after = json_at(&joined)["join"]["tree"].clone();
    change(&joined, |laid| {
        laid["join"]["tree"] = whole.at("kit.1").to_str().unwrap().into()
    });
    whole.join_beside("ahead", &whole.at("kit.2"));
    let said = whole.host.pass();
    assert!(
        said.contains("whole/ahead and whole/camp would both lay c in "),
        "{said}"
    );
    assert_eq!(json_at(&joined)["join"]["tree"], after);
    // The campaign is ahead of the store when somebody renews the join.
    whole.fold("kit.3", &[("b", "1")]);
    whole.renew(&[("ready", Value::Null)]);
    let said = whole.host.pass();
    assert!(said.contains("kit.3 holds release 2"), "{said}");
    assert!(
        said.contains("Left out, as they read otherwise there: a, new"),
        "{said}"
    );
    // It has `mine`, and the campaign's new directory has it as `camp` does. A revision of `camp` leaves it with its kit.
    whole.with(&[
        ("a", "2"),
        ("b", "1"),
        ("c", "1"),
        ("new", "2"),
        ("mine", "1"),
    ]);
    whole.host.pass();
    whole.ship_beside("ahead", &[("mine", "1")]);
    let four = whole.at("kit.4");
    whole.fold("kit.4", &[("a", "2"), ("new", "2")]);
    whole.host.top(&["leave", "whole", "ahead"], 0);
    whole.join_beside("ahead", &four);
    whole.host.pass();
    let said = whole.host.pass();
    assert!(
        said.contains("Left out, as they read otherwise there: mine"),
        "{said}"
    );
    fs::write(four.join("b"), "own").unwrap();
    whole.revise();
    let said = whole.host.pass();
    assert!(
        said.contains("Left out, as they read otherwise there: mine"),
        "{said}"
    );
    whole.ship_beside("ahead", &[("mine", "2")]);
    let said = whole.host.pass();
    assert_eq!(whole.read("kit.4/mine"), "2", "{said}");
}

/// Kit `other` of the same campaign takes in a file that `camp` has, changes one, and drops one. Rejects a second kit on one
/// file, and one that removes the other's.
#[test]
fn a_file_has_one_kit_of_the_host() {
    let whole = Whole::new();
    whole.publish(&["sign"]);
    whole.with(&[("a", "1"), ("b", "1")]);
    whole.host.pass();
    let ship = |files: &[(&str, &str)]| whole.ship_beside("other", files);
    ship(&[("a", "1"), ("mine", "1")]);
    whole.join_beside("other", &whole.at(""));
    let said = whole.host.pass();
    let both = "whole/other and whole/camp would both lay a in ";
    assert!(said.contains(both), "{said}");
    assert_eq!(whole.read("mine"), "absent");
    ship(&[("mine", "2")]);
    let said = whole.host.pass();
    assert_eq!(whole.read("mine"), "2", "{said}");
    // The other way round, and with bytes of its own.
    whole.with(&[("a", "2"), ("b", "2"), ("mine", "3")]);
    let said = whole.host.pass();
    assert!(
        said.contains("whole/camp and whole/other would both lay mine in "),
        "{said}"
    );
    assert_eq!(
        ["a", "b", "mine"].map(|path| whole.read(path)),
        ["1", "1", "2"]
    );
    // Two that share a file since an earlier build: neither changes it, and the one that lets it go takes it from nobody.
    let record = whole.host.dir.join("store/lays/whole.other.json");
    let a = json_at(&whole.host.dir.join("store/lays/whole.camp.json"))["files"]["a"].clone();
    change(&record, |held| {
        held["files"]["a"] = a.clone();
        held["made"] = json!(["a", "mine"]);
    });
    whole.with(&[("a", "3"), ("b", "3")]);
    assert!(whole
        .host
        .pass()
        .contains("whole/camp and whole/other would both lay a in "));
    ship(&[("mine", "4")]);
    let said = whole.host.pass();
    assert_eq!(
        ["a", "mine"].map(|path| whole.read(path)),
        ["1", "4"],
        "{said}"
    );
    whole.with(&[("a", "4"), ("b", "4")]);
    let said = whole.host.pass();
    assert_eq!(
        ["a", "b"].map(|path| whole.read(path)),
        ["4", "4"],
        "{said}"
    );
}

/// Rejects a join whose checks still have the store's own limit, and one without bounds.
#[test]
fn a_join_names_how_long_its_checks_may_take() {
    let whole = Whole::new();
    script(&whole.host.dir.join("slow"), "sleep 3");
    whole.renew(&[
        ("checks", json!({"reads": "slow"})),
        ("check_seconds", 1.into()),
    ]);
    whole.with(&[("a", "1")]);
    let said = whole.host.pass();
    assert!(said.contains("ran past its limit of 1.0 seconds"), "{said}");
    whole.renew(&[("check_seconds", 30.into())]);
    let said = whole.host.pass();
    assert!(said.contains("camp holds release 1"), "{said}");
    let file = whole.host.dir.join("whole.json");
    for n in [0, 601] {
        change(&file, |join| join["check_seconds"] = n.into());
        let said = whole.host.top(&["join", file.to_str().unwrap()], 1);
        assert!(
            said.contains("`check_seconds`: expected 1 to 600"),
            "{said}"
        );
    }
}

/// The campaign's revision took `c` out of the kit and changed `b`. Rejects a store that forgets this as the campaign goes on to
/// another directory, and brings the file back with the next release.
#[test]
fn what_the_campaigns_revision_took_out_stays_out_behind_a_move() {
    let whole = moving();
    fs::remove_file(whole.at("kit.1/c")).unwrap();
    fs::write(whole.at("kit.1/b"), "mine").unwrap();
    whole.revise();
    assert!(whole.host.pass().contains("own revision 1"));
    whole.fold("kit.2", &[("a", "2"), ("b", "mine"), ("new", "2")]);
    fs::remove_file(whole.at("kit.2/c")).unwrap();
    whole.host.pass();
    let said = whole.host.pass();
    assert!(
        said.contains("kit.2 holds release 2 in this campaign's own revision 1"),
        "{said}"
    );
    assert!(!said.contains("Left out"), "{said}");
    whole.with(&[("a", "3"), ("b", "1"), ("c", "1"), ("new", "2")]);
    let said = whole.host.pass();
    assert_eq!(whole.of("kit.2"), ["3", "mine", "absent", "2"], "{said}");
}

/// The new directory has `a` in its earlier form and lacks `new`. Rejects a revision that takes the earlier form for the campaign's
/// change, and a release with the same tree that leaves the directory without its files.
#[test]
fn what_a_move_left_out_goes_into_no_revision_and_comes_with_the_same_tree_again() {
    let whole = moving();
    let both = [("LEAD.md", "read this\n"), ("ops/tick", TICK)];
    let more = [("a", "2"), ("b", "1"), ("c", "1"), ("new", "2")];
    let tree = whole.made(&[&both[..], &more].concat());
    let moves = |to: &str| {
        whole.fold(to, &[]);
        whole.host.pass();
        let said = whole.host.pass();
        assert!(
            said.contains("Left out, as they read otherwise there: a, new"),
            "{said}"
        );
        whole.host.pass();
        assert_eq!(whole.of(to), ["1", "1", "1", "absent"]);
    };
    moves("kit.2");
    // The host sees nothing of the release between the two. A lay of it that fails goes back like any other.
    whole.test("after", "exit 1");
    whole.with(&[("a", "9")]);
    whole.ship_tree(&tree, &[]);
    let said = whole.host.pass();
    assert_eq!(whole.of("kit.2"), ["1", "1", "1", "absent"], "{said}");
    whole.test("after", "exit 0");
    let said = whole.host.pass();
    assert_eq!(whole.of("kit.2"), ["2", "1", "1", "2"], "{said}");
    assert!(
        !said.contains("Left out") && said.contains("holds release 4"),
        "{said}"
    );
    moves("kit.3");
    let words = ["revise", "whole", "camp"];
    let said = whole.host.top(&words, 1);
    assert!(said.contains("the campaign has changed no file"), "{said}");
    fs::write(whole.at("kit.3/b"), "mine").unwrap();
    whole.revise();
    let said = whole.host.pass();
    assert!(
        said.contains("own revision 1")
            && said.contains("Left out, as they read otherwise there: a, new"),
        "{said}"
    );
    assert_eq!(whole.of("kit.3"), ["1", "mine", "1", "absent"], "{said}");
    // The way back from a release that was not laid writes nothing.
    whole.with(&[("a", "3"), ("b", "4"), ("c", "1"), ("new", "2")]);
    assert!(whole.host.pass().contains("both changed b"));
    whole.publish(&["stop", "camp", "5", "a doubt"]);
    let said = whole.host.pass();
    assert!(!said.contains("both changed b"), "{said}");
    assert_eq!(whole.of("kit.3"), ["1", "mine", "1", "absent"], "{said}");
    whole.with(&[("a", "3"), ("b", "1"), ("c", "1"), ("new", "2")]);
    let said = whole.host.pass();
    assert_eq!(whole.of("kit.3"), ["3", "mine", "1", "2"], "{said}");
}
