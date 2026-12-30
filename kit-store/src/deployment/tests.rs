//! The store's own steps on a made campaign: a delivery, a pass and a pin. The verifier runs the
//! selected release, whose output names the checks that it supports.

use super::*;
use crate::durable::{recorder, staging};
use serde_json::{json, Value};
use std::fs::{DirBuilder, Permissions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::process::{Command, Stdio};

const READ: &[&str] = &["read"];
const BOTH: &[&str] = &["read", "write"];
const POLICY: &str = r#"{"contract":"v1","checks":["read"]}"#;
const VERIFY: &str = r#"#!/bin/sh
set -eu
tree=$(jq -er 'select(.purpose == "exercise") | .tree' "$1")
# The store copied this program in the test's own process, so another test's fork can still hold it open, and it cannot start.
# A shell that reads it needs no such start.
[ -x "$tree/run" ]
passed=$(sh "$tree/run")
echo "$passed" >> "$(dirname "$0")/calls"
jq --argjson passed "$passed" '
  {subscription, generation, loaded:(.tree | split("/") | last), passed:$passed}
  | FILTER' "$1" > "$2"
"#;

/// Writes a program by a child. A program cannot start while a process holds it open for writing, and a process that
/// another test forks at that moment holds each file that this one has open.
pub fn executable(path: &Path, script: &str) {
    let mut child = Command::new("install")
        .args(["-m", "700", "/dev/stdin"])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    input.write_all(script.as_bytes()).unwrap();
    drop(input);
    assert!(child.wait().unwrap().success());
}

/// A store with the subscription `sample/editor`, whose verifier asks each release for `read`.
struct Campaign {
    dir: PathBuf,
    root: PathBuf,
}

impl Campaign {
    fn new() -> Self {
        let dir = staging(&std::env::temp_dir().canonicalize().unwrap().join("store")).unwrap();
        let root = dir.join("store");
        let campaign = Self { dir, root };
        campaign.subscribe("sample/editor", POLICY);
        campaign.verifier(".");
        campaign
    }

    fn key(&self, campaign: &str) -> Subscription {
        Subscription {
            campaign: campaign.into(),
            kit: "editor".into(),
        }
    }

    /// Creates the subscription with a mode of its own, since the store refuses a directory that
    /// the caller's umask leaves writable by its group.
    fn subscribe(&self, name: &str, policy: &str) -> PathBuf {
        let dir = self.root.join("subscriptions").join(name);
        let mut new = DirBuilder::new();
        new.recursive(true).mode(0o700).create(&dir).unwrap();
        fs::write(dir.join("policy.json"), policy).unwrap();
        dir
    }

    fn verifier(&self, filter: &str) {
        executable(&self.dir.join("verify"), &VERIFY.replace("FILTER", filter));
    }

    /// Builds a release whose program names `checks`, at `root/DIGEST`.
    fn release(&self, generation: u64, checks: &[&str]) -> Value {
        let source = self.root.join("source");
        fs::create_dir(&source).unwrap();
        let supported = json!(checks);
        executable(
            &source.join("run"),
            &format!("#!/bin/sh\necho '{supported}'\n"),
        );
        let digest = bundle::digest(&source).unwrap();
        fs::rename(source, self.root.join(&digest)).unwrap();
        json!({"kit":"editor","contract":"v1","generation":generation,"digest":digest,
               "checks":supported,"ready_at":rfc3339(SystemTime::now())})
    }

    /// The outcome of a delivery for each subscription of the kit, or none where it was refused.
    fn outcomes(&self, release: &Value) -> Option<BTreeMap<String, bool>> {
        let tree = self.root.join(release["digest"].as_str().unwrap());
        let file = self.dir.join("release");
        fs::write(&file, release.to_string()).unwrap();
        let outcomes = distribute(&self.root, &tree, &file).ok()?;
        let told = |(key, result): (Subscription, io::Result<()>)| (key.campaign, result.is_ok());
        Some(outcomes.into_iter().map(told).collect())
    }

    /// Whether every subscription of the kit took `release`.
    fn publish(&self, release: &Value) -> bool {
        self.outcomes(release)
            .is_some_and(|all| all.into_values().all(|taken| taken))
    }

    fn pass(&self, campaign: &str) -> io::Result<Observation> {
        let verify = self.dir.join("verify");
        let key = self.key(campaign);
        reconcile(&self.root, &verify, &key, ("", PROBE), |_, refused| {
            refused.is_none()
        })
    }

    /// One pass of `sample`, and whether it ends on the target.
    fn reconcile(&self) -> bool {
        self.pass("sample").is_ok_and(|seen| on_target(&seen))
    }

    fn inspect(&self) -> Observation {
        inspect(&self.root, &self.key("sample")).unwrap()
    }

    fn pin(&self) -> io::Result<PinnedRelease> {
        pin(&self.root, &self.key("sample"))
    }

    fn tree(&self) -> PathBuf {
        self.pin().unwrap().tree
    }

    fn calls(&self) -> usize {
        fs::read_to_string(self.dir.join("calls"))
            .unwrap()
            .lines()
            .count()
    }
}

impl Drop for Campaign {
    fn drop(&mut self) {
        // The sealed copies are read-only.
        for cache in ["releases", "registry/editor"] {
            let entries = fs::read_dir(self.root.join(cache));
            for entry in entries.into_iter().flatten().flatten() {
                let _ = fs::set_permissions(entry.path(), Permissions::from_mode(0o700));
            }
        }
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// The target passed its exercise and is in use.
fn on_target(seen: &Observation) -> bool {
    !seen.paused
        && seen.failed.is_none()
        && seen.incompatible.is_none()
        && seen.active == Some(seen.desired)
        && seen.exercised == seen.active
}

/// The checks that the release at `tree` names. A shell reads its program, as in `VERIFY`.
fn run(tree: &Path) -> Value {
    let program = tree.join("run");
    let result = Command::new("sh").arg(program).output().unwrap();
    assert!(result.status.success());
    serde_json::from_slice(&result.stdout).unwrap()
}

#[test]
fn publishing_keeps_one_cumulative_target() {
    let c = Campaign::new();
    let current = c.release(3, BOTH);
    assert!(c.publish(&current));
    assert!(c.publish(&current));
    for (generation, field, value) in [
        (2, "checks", json!(BOTH)),
        (3, "digest", json!("a".repeat(64))),
        (4, "checks", json!(READ)),
        (4, "kit", json!("other")),
        // Compatible, with no tree in the registry: the worker could install nothing.
        (4, "digest", json!("a".repeat(64))),
        (4, "ready_at", json!("2021-02-29T00:00:00.000Z")),
        (4, "ready_at", json!("2999-01-01T00:00:00.000Z")),
    ] {
        let mut other = current.clone();
        other["generation"] = json!(generation);
        other[field] = value;
        assert!(!c.publish(&other));
    }
    let pending = c.inspect();
    assert_eq!(pending.desired, 3);
    assert_eq!(pending.installed, None);
    assert!(pending.paused);
    assert!(c.pin().is_err());
    assert!(c.reconcile());
    assert!(on_target(&c.inspect()));
}

#[test]
fn a_new_target_does_not_restart_the_ten_minute_clock() {
    let c = Campaign::new();
    let mut release = c.release(1, READ);
    let now = SystemTime::now();
    release["ready_at"] = json!(rfc3339(now - Duration::from_secs(1500)));
    assert!(c.publish(&release));
    assert!(c.reconcile());
    let overdue = rfc3339(now - Duration::from_secs(601));
    release["generation"] = json!(2);
    release["ready_at"] = json!(overdue);
    assert!(c.publish(&release));
    release["generation"] = json!(3);
    release["ready_at"] = json!(rfc3339(now));
    assert!(c.publish(&release));
    let pending = c.inspect();
    assert_eq!(pending.oldest, overdue);
    assert!(pending.overdue && !pending.paused && !on_target(&pending));
    c.pin().unwrap();
    assert!(c.reconcile());
    let current = c.inspect();
    assert_eq!(current.exercised, Some(3));
    assert!(!current.overdue && on_target(&current));
    c.pin().unwrap();
}

#[test]
fn only_a_matching_exercise_releases_new_calls_and_old_pins_stay_valid() {
    let c = Campaign::new();
    let first = c.release(1, READ);
    assert!(c.publish(&first));
    assert!(c.reconcile());
    assert!(c.reconcile());
    assert_eq!(c.calls(), 1);
    let old = c.tree();
    assert!(c.publish(&c.release(2, BOTH)));
    assert_eq!(c.tree(), old);
    for wrong in [
        ".generation = 1",
        ".subscription.campaign = \"other\"",
        &format!(".loaded = {}", first["digest"]),
        ".passed = [\"read\", \"other\"]",
    ] {
        c.verifier(wrong);
        assert!(!c.reconcile());
        let failed = c.inspect();
        assert_eq!(failed.failed, Some(2));
        assert_eq!(failed.installed, Some(2));
        assert_eq!(failed.active, Some(1));
        assert_eq!(failed.exercised, Some(1));
        assert!(!failed.paused && !on_target(&failed));
        assert_eq!(c.pin().unwrap().generation, 1);
        assert_eq!(c.tree(), old);
    }
    c.verifier(".");
    assert!(c.reconcile());
    let ready = c.inspect();
    assert!(on_target(&ready));
    assert_eq!(ready.previous, Some(1));
    assert_eq!(ready.failed, None);
    assert_eq!(run(&c.tree()), json!(BOTH));
    assert_eq!(run(&old), json!(READ));
}

#[test]
fn one_publication_reaches_compatible_campaigns_and_reports_each_refusal() {
    let c = Campaign::new();
    let release = c.release(4, BOTH);
    let source = c.root.join(release["digest"].as_str().unwrap());
    for (name, contract) in [
        ("second/editor", "v1"),
        ("third/editor", "other"),
        ("fourth/other", "v1"),
    ] {
        let policy = json!({"contract":contract,"checks":READ});
        c.subscribe(name, &policy.to_string());
    }
    for _ in 0..2 {
        let told = [("sample", true), ("second", true), ("third", false)];
        let told = told.map(|(campaign, taken)| (campaign.to_owned(), taken));
        assert_eq!(c.outcomes(&release), Some(BTreeMap::from(told)));
    }
    let blocked = inspect(&c.root, &c.key("third")).unwrap();
    assert_eq!(blocked.incompatible, Some(4));
    assert!(blocked.paused);
    assert!(pin(&c.root, &c.key("third")).is_err());
    let subscriptions = c.root.join("subscriptions");
    let first = fs::read(subscriptions.join("sample/editor/desired.json")).unwrap();
    assert_eq!(
        first,
        fs::read(subscriptions.join("second/editor/desired.json")).unwrap()
    );
    executable(&source.join("run"), "#!/bin/sh\nexit 1\n");
    assert!(c.reconcile());
    assert_eq!(run(&c.tree()), json!(BOTH));
    let active = c.tree();
    fs::set_permissions(&active, Permissions::from_mode(0o700)).unwrap();
    assert!(c.pin().is_err());
    assert!(inspect(&c.root, &c.key("sample")).is_err());
}

#[test]
fn a_refused_release_is_exercised_where_the_caller_lets_it_under_a_policy_that_fits() {
    let c = Campaign::new();
    assert!(c.publish(&c.release(1, READ)));
    assert!(c.reconcile());
    let mut next = c.release(2, BOTH);
    next["contract"] = json!("v2");
    assert!(!c.publish(&next));
    let [verify, away] = ["verify", "away"].map(|name| c.dir.join(name));
    let key = c.key("sample");
    let lets = || reconcile(&c.root, &verify, &key, ("", PROBE), |_, _| true);
    assert!(!on_target(&lets().unwrap()));
    let policy = c.root.join("subscriptions/sample/editor/policy.json");
    fs::write(policy, r#"{"contract":"v2","checks":["read"]}"#).unwrap();
    assert!(!c.reconcile());
    for lost in [&verify, &c.root.join("registry/editor")] {
        fs::rename(lost, &away).unwrap();
        assert!(lets().is_err());
        fs::rename(&away, lost).unwrap();
        assert!(!c.reconcile());
    }
    assert_eq!(c.inspect().incompatible, Some(2));
    assert!(on_target(&lets().unwrap()));
    assert!(c.publish(&next));
    next["generation"] = json!(3);
    assert!(c.publish(&next));
    assert_eq!(c.inspect().incompatible, None);
}

#[test]
fn an_exercise_that_was_cut_goes_on_ahead_of_a_refused_release_that_may_not_go() {
    for (lets, runs) in [(false, (Some(2), Some(3))), (true, (Some(3), None))] {
        let c = Campaign::new();
        let mut release = c.release(1, READ);
        assert!(c.publish(&release));
        assert!(c.reconcile());
        let dir = c.root.join("subscriptions/sample/editor");
        let [selection, policy] = ["selection.json", "policy.json"].map(|name| dir.join(name));
        let cut = format!("#!/bin/sh\ncp {0} {0}.cut\nexit 1\n", selection.display());
        let verify = c.dir.join("verify");
        executable(&verify, &cut);
        release["generation"] = json!(2);
        assert!(c.publish(&release));
        assert!(!c.reconcile());
        let mut cut: Value = read(&dir.join("selection.json.cut")).unwrap();
        cut["failure"]["attempts"] = INTERRUPTED_TRIES.into();
        fs::write(&selection, cut.to_string()).unwrap();
        c.verifier(".");
        let first = fs::read(&policy).unwrap();
        fs::write(&policy, r#"{"contract":"v2","checks":["read"]}"#).unwrap();
        assert!(!c.publish(&c.release(3, BOTH)));
        fs::write(&policy, first).unwrap();
        let may = |_: u64, refused: Option<&str>| lets || refused.is_none();
        let seen = reconcile(&c.root, &verify, &c.key("sample"), ("", PROBE), may).unwrap();
        assert_eq!((seen.exercised, seen.incompatible), runs);
    }
}

fn a_sync_fails_ahead_of_an_exercise(at: usize, next: &str) -> bool {
    let c = Campaign::new();
    let first = c.release(1, READ);
    assert!(c.publish(&first));
    assert!(c.reconcile());
    let of = |generation: u64, contract: &str| {
        let mut release = first.clone();
        release["generation"] = json!(generation);
        release["contract"] = json!(contract);
        release
    };
    assert!(!c.publish(&of(2, "v2")));
    let policy = c.root.join("subscriptions/sample/editor/policy.json");
    fs::write(policy, r#"{"contract":"v2","checks":["read"]}"#).unwrap();
    let calls = || {
        let calls = fs::read_to_string(c.dir.join("calls")).unwrap();
        calls.lines().count()
    };
    let (verify, key, begun) = (c.dir.join("verify"), c.key("sample"), calls());
    recorder::start(Some(at), None);
    let failed = reconcile(&c.root, &verify, &key, ("", PROBE), |_, _| true);
    recorder::take();
    if calls() > begun {
        return false;
    }
    assert!(failed.is_err(), "{at}, {next}");
    assert!(!c.reconcile(), "{at}, {next}");
    let seen = c.inspect();
    let counted = seen.failure.is_some_and(|failure| failure.interrupted);
    assert_eq!(c.publish(&of(3, next)), next == "v2");
    let may = |_: u64, refused: Option<&str>| refused.is_none();
    let seen = reconcile(&c.root, &verify, &key, ("", PROBE), may).unwrap();
    let runs = match (next, counted) {
        ("v2", _) => 3,
        (_, true) => 2,
        _ => 1,
    };
    assert_eq!(seen.exercised, Some(runs), "{at}, {next}");
    assert_eq!(calls() - begun, usize::from(runs > 1), "{at}, {next}");
    true
}

#[test]
fn a_disk_error_ahead_of_an_exercise_leaves_a_refused_release_refused() {
    for next in ["v2", "v3"] {
        let failed = (0..).take_while(|at| a_sync_fails_ahead_of_an_exercise(*at, next));
        assert!(failed.count() > 0, "no write ahead of the exercise");
    }
}

#[test]
fn a_refused_release_leaves_new_calls_on_the_last_one_that_passed() {
    let c = Campaign::new();
    let first = c.release(2, READ);
    assert!(c.publish(&first));
    assert!(c.reconcile());
    let pin = c.tree();

    let mut refused = c.release(3, BOTH);
    refused["contract"] = json!("v2");
    for (field, value) in [
        ("generation", json!(1)),
        ("generation", json!(2)),
        ("kit", json!("another")),
        ("checks", json!(["write"])),
        ("digest", json!("invalid")),
        ("digest", json!("a".repeat(64))),
    ] {
        let mut invalid = refused.clone();
        invalid[field] = value;
        assert!(!c.publish(&invalid));
        assert_eq!(c.tree(), pin);
    }

    for _ in 0..2 {
        assert!(!c.publish(&refused));
        assert_eq!(c.tree(), pin);
        assert!(!c.reconcile());
        let blocked = c.inspect();
        assert!(!blocked.paused && !on_target(&blocked));
        assert_eq!(blocked.active, Some(2));
        assert_eq!(blocked.desired, 3);
        assert_eq!(blocked.incompatible, Some(3));
        assert_eq!(blocked.installed, Some(2));
        assert_eq!(run(&pin), json!(READ));
    }
    assert!(!c.publish(&first));
    let mut fixed = refused;
    fixed["contract"] = json!("v1");
    assert!(!c.publish(&fixed));
    fixed["generation"] = json!(4);
    assert!(c.publish(&fixed));
    assert_eq!(c.inspect().incompatible, Some(3));
    assert_eq!(c.tree(), pin);
    assert!(c.reconcile());
    assert_eq!(c.inspect().incompatible, None);
    assert!(on_target(&c.inspect()));
    assert_eq!(run(&c.tree()), json!(BOTH));
    assert_eq!(run(&pin), json!(READ));
}

#[test]
fn an_enrollment_uses_the_store_release_after_retries_and_missed_publications() {
    let c = Campaign::new();
    let current = c.release(3, BOTH);
    assert!(c.publish(&current));
    assert!(c.reconcile());
    let pin = c.tree();

    let policy = c.subscribe("late/editor", POLICY).join("policy.json");
    let mut stale = current.clone();
    stale["generation"] = json!(1);
    assert!(!c.publish(&stale));
    let result = c.pass("late").unwrap();
    assert_eq!(result.exercised, Some(3));
    assert_eq!(super::pin(&c.root, &c.key("late")).unwrap().tree, pin);

    fs::write(&policy, "incomplete").unwrap();
    let mut next = current.clone();
    next["generation"] = json!(4);
    assert!(!c.publish(&next));
    assert!(c.reconcile());
    fs::write(&policy, POLICY).unwrap();
    assert!(c.publish(&next));
    assert_eq!(inspect(&c.root, &c.key("late")).unwrap().desired, 4);
    assert!(on_target(&c.pass("late").unwrap()));
}

#[test]
fn tightening_policy_admits_a_new_cumulative_release() {
    let c = Campaign::new();
    assert!(c.publish(&c.release(1, READ)));
    assert!(c.reconcile());
    let old = c.tree();
    fs::write(
        c.root.join("subscriptions/sample/editor/policy.json"),
        r#"{"contract":"v1","checks":["read","write"]}"#,
    )
    .unwrap();
    assert!(c.inspect().paused);
    assert!(c.pin().is_err());
    // The worker's own report of a refused target says the same as a read of the store.
    let mut refused = c.release(2, BOTH);
    refused["contract"] = json!("v2");
    assert!(!c.publish(&refused));
    let told = c.pass("sample").unwrap();
    assert_eq!((told.paused, told.incompatible), (true, Some(2)));
    let mut fixed = refused;
    fixed["contract"] = json!("v1");
    fixed["generation"] = json!(3);
    assert!(c.publish(&fixed));
    assert!(c.inspect().paused);
    assert!(c.pin().is_err());
    assert!(c.reconcile());
    assert!(on_target(&c.inspect()));
    assert_eq!(run(&c.tree()), json!(BOTH));
    assert_eq!(run(&old), json!(READ));
}

#[test]
fn an_interrupted_exercise_resumes_only_if_the_policy_still_permits_it() {
    for tighten in [false, true] {
        let c = Campaign::new();
        let mut release = c.release(1, READ);
        assert!(c.publish(&release));
        assert!(c.reconcile());
        let pin = c.tree();

        // Restore exactly the durable selection the verifier saw before
        // returning anything. This models a worker loss without a timed kill.
        let dir = c.root.join("subscriptions/sample/editor");
        executable(
            &c.dir.join("verify"),
            r#"#!/bin/sh
set -eu
home=$(dirname "$0")
cp "$home/store/subscriptions/sample/editor/selection.json" "$home/provisional"
exit 1
"#,
        );
        release["generation"] = json!(2);
        assert!(c.publish(&release));
        assert!(!c.reconcile());
        fs::copy(c.dir.join("provisional"), dir.join("selection.json")).unwrap();
        c.verifier(".");
        let interrupted = c.inspect();
        assert_eq!(interrupted.active, Some(2));
        assert_eq!(interrupted.exercised, Some(1));
        assert!(!interrupted.paused && !on_target(&interrupted));
        assert_eq!(c.tree(), pin);
        if tighten {
            fs::write(
                dir.join("policy.json"),
                r#"{"contract":"v1","checks":["read","write"]}"#,
            )
            .unwrap();
        }
        assert!(c.publish(&c.release(3, BOTH)));
        assert_eq!(c.pin().is_err(), tighten);
        if !tighten {
            assert!(!c.reconcile());
            assert_eq!(c.inspect().exercised, Some(2));
        }
        assert!(c.reconcile());
        let ready = c.inspect();
        assert_eq!(ready.previous, Some(if tighten { 1 } else { 2 }));
        assert_eq!(ready.exercised, Some(3));
        assert!(on_target(&ready));
        assert_eq!(c.calls(), if tighten { 2 } else { 3 });
        assert_eq!(run(&pin), json!(READ));
        assert_eq!(run(&c.tree()), json!(BOTH));
    }
}

#[test]
fn a_missed_release_keeps_its_deadline_across_replacement() {
    for (interrupted, unreadable) in [(false, false), (true, false), (false, true)] {
        let c = Campaign::new();
        let laggard = c.key("late");
        let dir = c.subscribe("late/editor", POLICY);
        let policy = dir.join("policy.json");
        let now = SystemTime::now();
        let mut first = c.release(1, READ);
        first["ready_at"] = json!(rfc3339(now - Duration::from_secs(1200)));
        assert!(c.publish(&first));
        assert!(c.reconcile());
        assert!(on_target(&c.pass("late").unwrap()));
        let old = pin(&c.root, &laggard).unwrap();
        let prior = fs::read(dir.join("desired.json")).unwrap();
        let mut next = c.release(2, BOTH);
        let overdue = rfc3339(now - Duration::from_secs(900));
        next["ready_at"] = json!(overdue);

        if interrupted {
            assert!(c.publish(&next));
            // Restore the last subscriber file from before fan-out. The store
            // release committed, but this subscriber write never finished.
            fs::write(dir.join("desired.json"), prior).unwrap();
        } else {
            fs::write(&policy, "incomplete").unwrap();
            assert!(!c.publish(&next));
            fs::write(&policy, POLICY).unwrap();
            assert_eq!(pin(&c.root, &laggard).unwrap().generation, 1);
            let missed = inspect(&c.root, &laggard).unwrap();
            assert!(missed.overdue && !missed.paused);
            assert_eq!(missed.desired, 2);
        }
        assert!(c.reconcile());
        next["generation"] = json!(3);
        next["ready_at"] = json!(rfc3339(now));
        if unreadable {
            // A directory where a file belongs forces a read failure even
            // under a privileged test runner. Neither local record is usable.
            for name in ["desired.json", "selection.json"] {
                fs::rename(dir.join(name), dir.join(format!("{name}.saved"))).unwrap();
                fs::create_dir(dir.join(name)).unwrap();
            }
            assert!(!c.publish(&next));
            for name in ["desired.json", "selection.json"] {
                fs::remove_dir(dir.join(name)).unwrap();
                fs::rename(dir.join(format!("{name}.saved")), dir.join(name)).unwrap();
            }
        } else {
            assert!(c.publish(&next));
        }
        // A current subscriber keeps its grace period, even though the
        // lagging one still owes the second generation's work.
        assert_eq!(c.inspect().oldest, rfc3339(now));
        c.pin().unwrap();
        let missed = inspect(&c.root, &laggard).unwrap();
        assert_eq!(missed.desired, 3);
        assert_eq!(missed.oldest, overdue);
        assert!(missed.overdue && !missed.paused);
        assert_eq!(pin(&c.root, &laggard).unwrap().tree, old.tree);
        assert_eq!(run(&old.tree), json!(READ));
        if unreadable {
            // Restoring the files and publishing again must not erase the
            // missed clock, even when no worker has repaired the old target.
            next["generation"] = json!(4);
            assert!(c.publish(&next));
            assert_eq!(inspect(&c.root, &laggard).unwrap().oldest, overdue);
            c.pin().unwrap();
        }
        assert!(on_target(&c.pass("late").unwrap()));
        assert_eq!(
            pin(&c.root, &laggard).unwrap().generation,
            if unreadable { 4 } else { 3 }
        );
    }
}

#[test]
fn a_wave_of_missed_writes_cannot_block_the_next_release() {
    let c = Campaign::new();
    // Five hundred maximum-length names plus a complete large release
    // overflow a single deployment document if each name keeps its own clock.
    for n in 0..500 {
        c.subscribe(&format!("run{n:093}/editor"), "incomplete");
    }
    let names: Vec<_> = (0..231).map(|n| format!("read-assignment-{n}")).collect();
    let mut checks = vec!["read"];
    checks.extend(names.iter().map(String::as_str));
    let mut release = c.release(1, &checks);
    assert!(!c.publish(&release));
    assert!(c.reconcile());
    release["generation"] = json!(2);
    assert!(!c.publish(&release));
    assert!(c.reconcile());
    assert_eq!(c.inspect().exercised, Some(2));
}

/// Rejects an idle pass that hashes the tree on each scan, and a pin that trusts a
/// changed one. The mode stands for any change that the check of a sealed tree refuses.
#[test]
fn an_idle_pass_reads_no_tree_and_a_pin_does() {
    let c = Campaign::new();
    assert!(c.publish(&c.release(1, READ)));
    assert!(c.reconcile());
    let tree = c.tree();
    fs::set_permissions(&tree, Permissions::from_mode(0o700)).unwrap();
    assert!(c.reconcile());
    status(&c.root).unwrap();
    assert!(c.pin().is_err());
    assert_eq!(c.calls(), 1);
}

/// Each subscription's line stands on its own: one that is current, one behind a failed
/// release, one with no release yet and one whose policy does not read.
#[test]
fn a_status_reads_every_subscription_and_names_the_one_that_does_not_read() {
    let c = Campaign::new();
    assert!(c.publish(&c.release(1, READ)));
    assert!(c.reconcile());
    assert!(c.publish(&c.release(2, BOTH)));
    c.verifier(".generation = 1");
    assert!(!c.reconcile());
    c.subscribe("other/viewer", POLICY);
    let broken = c.subscribe("third/editor", "incomplete");
    let desired = c.root.join("subscriptions/sample/editor/desired.json");
    fs::copy(desired, broken.join("desired.json")).unwrap();
    fs::write(c.root.join("subscriptions/stray"), "a file\n").unwrap();

    let seen = status(&c.root).unwrap();
    let names: Vec<_> = seen.iter().map(|(key, _)| key.campaign.as_str()).collect();
    assert_eq!(names, ["other", "sample", "stray", "third"]);
    let waiting = seen[0].1.as_ref().unwrap_err();
    assert_eq!(waiting.kind(), ErrorKind::NotFound);
    assert_eq!(waiting.to_string(), "no release");
    let failed = seen[1].1.as_ref().unwrap();
    let read = (
        failed.desired,
        failed.exercised,
        failed.failed,
        failed.paused,
    );
    assert_eq!(read, (2, Some(1), Some(2), false));
    for (_, unread) in &seen[2..] {
        assert_ne!(unread.as_ref().unwrap_err().kind(), ErrorKind::NotFound);
    }
}

/// Subscribers that stopped on many different generations, each behind a policy that does not
/// read. Rejects a record that keeps one clock for each of them, whose write fails for want of
/// room and keeps the release from the subscriber that is well.
#[test]
fn many_lagging_generations_cannot_block_the_next_release() {
    let c = Campaign::new();
    let mut release = c.release(3000, READ);
    assert!(c.publish(&release));
    assert!(c.reconcile());
    for generation in 1..=2500 {
        let sub = c.subscribe(&format!("run{generation}/editor"), "incomplete");
        let mut old = release.clone();
        old["generation"] = json!(generation);
        let desired = json!({"release": old, "oldest": release["ready_at"]});
        fs::write(sub.join("desired.json"), desired.to_string()).unwrap();
    }
    for generation in [3001, 3002] {
        release["generation"] = json!(generation);
        assert!(!c.publish(&release), "the lagging ones report their policy");
        assert!(c.reconcile());
        assert_eq!(c.inspect().exercised, Some(generation));
    }
}

/// A delivery names a tree, and the store may hold the description's digest from an earlier one.
/// Rejects a delivery that ships the held tree as a new generation and reports the named one as
/// published.
#[test]
fn a_tree_that_differs_from_its_description_is_refused_under_a_held_digest() {
    let c = Campaign::new();
    let mut release = c.release(1, READ);
    assert!(c.publish(&release));
    assert!(c.reconcile());
    let source = c.root.join(release["digest"].as_str().unwrap());
    executable(
        &source.join("run"),
        "#!/bin/sh\necho '[\"read\", \"repaired\"]'\n",
    );
    release["generation"] = json!(2);
    assert!(!c.publish(&release));
    let kept = c.inspect();
    assert_eq!((kept.desired, kept.exercised), (1, Some(1)));
}

/// Rejects a pass that records the settled release as failed where its tree is missing for a
/// while: the next pass would install it over itself and lose the generation before it, the time
/// of its exercise and the receipt of its use.
#[test]
fn a_settled_selection_outlives_a_tree_that_is_missing_for_a_while() {
    let c = Campaign::new();
    assert!(c.publish(&c.release(1, READ)));
    assert!(c.reconcile());
    let second = c.release(2, BOTH);
    assert!(c.publish(&second));
    assert!(c.reconcile());
    let record = c.root.join("subscriptions/sample/editor/selection.json");
    let before = fs::read_to_string(&record).unwrap();
    let digest = second["digest"].as_str().unwrap();
    let held =
        [c.root.join("releases"), c.root.join("registry/editor")].map(|dir| dir.join(digest));
    for tree in &held {
        fs::set_permissions(tree, Permissions::from_mode(0o700)).unwrap();
        fs::rename(tree, tree.with_extension("away")).unwrap();
    }
    assert!(!c.reconcile());
    assert!(c.pin().is_err());
    assert_eq!(fs::read_to_string(&record).unwrap(), before);
    fs::rename(held[1].with_extension("away"), &held[1]).unwrap();
    assert!(c.reconcile());
    c.pin().unwrap();
    assert_eq!(fs::read_to_string(&record).unwrap(), before);
}

/// Subscribers that each stopped one release later than the one before, past the bound on
/// clocks. The first still owes the second release from its own ready time. One clock that stands
/// for many can only be earlier. Rejects a bound that restarts that clock.
#[test]
fn a_bounded_record_keeps_the_earliest_clock_still_owed() {
    let c = Campaign::new();
    let start = SystemTime::now() - Duration::from_secs(3600);
    let ready = |generation: u64| rfc3339(start + Duration::from_secs(generation));
    let mut release = c.release(1, READ);
    for generation in 1..=260 {
        let sub = c.subscribe(&format!("run{generation}/editor"), POLICY);
        release["generation"] = json!(generation);
        release["ready_at"] = json!(ready(generation));
        c.publish(&release);
        if generation == 1 {
            assert!(on_target(&c.pass("run1").unwrap()));
        }
        fs::write(sub.join("policy.json"), "incomplete").unwrap();
    }
    for generation in [261, 262] {
        release["generation"] = json!(generation);
        release["ready_at"] = json!(ready(generation));
        c.publish(&release);
    }
    let sub = c.root.join("subscriptions/run1/editor");
    fs::write(sub.join("policy.json"), POLICY).unwrap();
    let seen = inspect(&c.root, &c.key("run1")).unwrap();
    assert_eq!(seen.desired, 262);
    assert!(seen.overdue && seen.oldest <= ready(2), "{}", seen.oldest);
}

/// A store's host whose clock ran ahead when it took a release, and was then set right, holds
/// records whose ready time lies ahead of the clock. The selection passed its exercise, so the
/// commands that read the store must go on, and a release with a right ready time must be taken.
#[test]
fn a_clock_set_back_behind_a_delivery_leaves_the_store_usable() {
    let c = Campaign::new();
    let first = c.release(1, READ);
    assert!(c.publish(&first));
    assert!(c.reconcile());
    let pin = c.tree();

    // Each record as a clock one hour ahead would have left it: the description's ready time
    // is the publisher's own reading of that clock.
    let ready = first["ready_at"].as_str().unwrap();
    let ahead = rfc3339(SystemTime::now() + Duration::from_secs(3600));
    let dir = c.root.join("subscriptions/sample/editor");
    for record in [
        dir.join("desired.json"),
        dir.join("selection.json"),
        c.root.join("publication-editor.json"),
    ] {
        let text = fs::read_to_string(&record).unwrap();
        assert!(text.contains(ready), "{record:?}");
        fs::write(&record, text.replace(ready, &ahead)).unwrap();
    }

    assert_eq!(c.tree(), pin);
    assert!(on_target(&c.inspect()));
    assert!(c.reconcile());
    assert!(c.publish(&c.release(2, BOTH)));
    assert!(c.reconcile());
    assert_eq!(c.inspect().exercised, Some(2));
    assert_eq!(run(&pin), json!(READ));
}
