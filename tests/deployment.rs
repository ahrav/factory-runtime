//! The ordinary installer and its caller, with no server. The probe runs the
//! selected executable. Its output names the checks that executable supports.

mod common;

use common::TempDir;
use factory_runtime::deployment::Observation;
use factory_runtime::update::rfc3339;
use serde_json::{json, Value};
use std::fs::{self, DirBuilder, Permissions};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

const READ: &[&str] = &["read"];
const BOTH: &[&str] = &["read", "write"];
const VERIFY: &str = r#"#!/bin/sh
set -eu
tree=$(jq -er 'select(.purpose == "exercise") | .tree' "$1")
passed=$("$tree/run")
echo "$passed" >> "$(dirname "$0")/calls"
jq --argjson passed "$passed" '
  {subscription, generation, loaded:(.tree | split("/") | last), passed:$passed}
  | FILTER' "$1" > "$2"
"#;

/// The reader of a caller that consults its own old job record. Neither the selection
/// request nor its generation is sufficient to generate a record.
const READER: &str = r#"#!/bin/sh
set -eu
jq -e '.purpose == "observe"' "$1" >/dev/null
cat "$(dirname "$0")/last-operation" > "$2"
"#;

/// Creates `dir` with modes of its own, since the store refuses a directory that the caller's
/// umask leaves writable by its group.
fn private(dir: &Path) {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .unwrap();
}

fn executable(path: &Path, script: &str) {
    fs::write(path, script).unwrap();
    fs::set_permissions(path, Permissions::from_mode(0o700)).unwrap();
}

struct Campaign {
    temp: TempDir,
    root: PathBuf,
}

impl Campaign {
    fn new() -> Self {
        let temp = TempDir::new();
        let root = temp.path().canonicalize().unwrap().join("store");
        let subscription = root.join("subscriptions/sample/editor");
        private(&subscription);
        fs::write(
            subscription.join("policy.json"),
            r#"{"contract":"v1","checks":["read"]}"#,
        )
        .unwrap();
        let campaign = Self { temp, root };
        campaign.verifier(".");
        campaign
    }

    fn verifier(&self, filter: &str) {
        executable(
            &self.root.with_file_name("verify"),
            &VERIFY.replace("FILTER", filter),
        );
    }

    fn command(&self, action: &str, expected: i32) -> String {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_factory-runtime"));
        cmd.args(["kit", action]);
        if action == "digest" {
            cmd.arg(self.root.join("source"));
        } else {
            cmd.arg(&self.root);
            if matches!(action, "reconcile" | "observe") {
                cmd.arg(self.root.with_file_name("verify"));
            }
            if action != "status" {
                cmd.args(["sample", "editor"]);
            }
            if action == "publish" {
                cmd.arg(self.temp.path().join("release"));
            }
        }
        let output = cmd.output().unwrap();
        assert_eq!(output.status.code(), Some(expected), "{cmd:?}: {output:?}");
        String::from_utf8(output.stdout)
            .unwrap()
            .trim_end()
            .to_owned()
    }

    fn release(&self, generation: u64, checks: &[&str]) -> Value {
        let source = self.root.join("source");
        fs::create_dir(&source).unwrap();
        let supported = json!(checks);
        executable(
            &source.join("run"),
            &format!("#!/bin/sh\necho '{supported}'\n"),
        );
        let digest = self.command("digest", 0);
        let registry = self.root.join("registry/editor");
        private(&registry);
        fs::rename(source, registry.join(&digest)).unwrap();
        json!({"kit":"editor","contract":"v1","generation":generation,"digest":digest,
               "checks":supported,"ready_at":rfc3339(SystemTime::now())})
    }

    fn publish(&self, release: &Value, expected: i32) {
        self.temp.write("release", &release.to_string());
        self.command("publish", expected);
    }

    fn inspect(&self) -> Observation {
        serde_json::from_str(&self.command("inspect", 0)).unwrap()
    }
}

impl Drop for Campaign {
    fn drop(&mut self) {
        // Allow TempDir to remove the read-only copies of the one-file releases.
        for cache in ["releases", "registry/editor"] {
            let Ok(entries) = fs::read_dir(self.root.join(cache)) else {
                continue;
            };
            for entry in entries.flatten() {
                let _ = fs::set_permissions(entry.path(), Permissions::from_mode(0o700));
            }
        }
    }
}

#[test]
fn publishing_keeps_one_cumulative_target() {
    let c = Campaign::new();
    let current = c.release(3, BOTH);
    c.publish(&current, 0);
    c.publish(&current, 0);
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
        c.publish(&other, 1);
    }
    let pending = c.inspect();
    assert_eq!(pending.desired, 3);
    assert_eq!(pending.installed, None);
    assert!(pending.paused);
    c.command("resolve", 1);
    c.command("reconcile", 0);
    assert!(c.inspect().ready());
}

#[test]
fn a_new_target_does_not_restart_the_ten_minute_clock() {
    let c = Campaign::new();
    let mut release = c.release(1, READ);
    let now = SystemTime::now();
    release["ready_at"] = json!(rfc3339(now - Duration::from_secs(1500)));
    c.publish(&release, 0);
    c.command("reconcile", 0);
    let overdue = rfc3339(now - Duration::from_secs(601));
    release["generation"] = json!(2);
    release["ready_at"] = json!(overdue);
    c.publish(&release, 0);
    release["generation"] = json!(3);
    release["ready_at"] = json!(rfc3339(now));
    c.publish(&release, 0);
    let pending = c.inspect();
    assert_eq!(pending.oldest, overdue);
    assert!(pending.overdue && !pending.paused && !pending.ready());
    c.command("resolve", 0);
    c.command("reconcile", 0);
    let current = c.inspect();
    assert_eq!(current.exercised, Some(3));
    assert!(!current.overdue && current.ready());
    c.command("resolve", 0);
}

fn run_pin(path: &str) -> Value {
    let result = Command::new(Path::new(path).join("run")).output().unwrap();
    assert!(result.status.success());
    serde_json::from_slice(&result.stdout).unwrap()
}

#[test]
fn only_a_matching_exercise_releases_new_calls_and_old_pins_stay_valid() {
    let c = Campaign::new();
    let first = c.release(1, READ);
    c.publish(&first, 0);
    c.command("reconcile", 0);
    c.command("reconcile", 0);
    let calls = c.temp.path().join("calls");
    assert_eq!(fs::read_to_string(&calls).unwrap(), "[\"read\"]\n");
    let old = c.command("resolve", 0);
    c.publish(&c.release(2, BOTH), 0);
    assert_eq!(c.command("resolve", 0), old);
    for wrong in [
        ".generation = 1",
        ".subscription.campaign = \"other\"",
        &format!(".loaded = {}", first["digest"]),
        ".passed = [\"read\", \"other\"]",
    ] {
        c.verifier(wrong);
        c.command("reconcile", 1);
        let failed = c.inspect();
        assert_eq!(failed.failed, Some(2));
        assert_eq!(failed.installed, Some(2));
        assert_eq!(failed.active, Some(1));
        assert_eq!(failed.exercised, Some(1));
        assert!(!failed.paused && !failed.ready());
        let pin: Value = serde_json::from_str(&c.command("pin", 0)).unwrap();
        assert_eq!(pin["generation"], json!(1));
        assert_eq!(c.command("resolve", 0), old);
    }
    c.verifier(".");
    c.command("reconcile", 0);
    let ready = c.inspect();
    assert!(ready.ready());
    assert_eq!(ready.previous, Some(1));
    assert_eq!(ready.failed, None);
    assert_eq!(run_pin(&c.command("resolve", 0)), json!(BOTH));
    assert_eq!(run_pin(&old), json!(READ));
}

#[test]
#[cfg(target_os = "linux")]
fn losing_the_installer_ends_the_verifier_and_its_child_excludes_a_second_check() {
    use std::time::Instant;

    fn wait(mut ready: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !ready() {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for the fixture"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    let c = Campaign::new();
    let first = c.release(1, READ);
    c.publish(&first, 0);
    c.command("reconcile", 0);
    let old = c.command("resolve", 0);
    c.publish(&c.release(2, BOTH), 0);
    // The adapter waits for a child that keeps its inherited descriptors
    // even after the adapter dies. Bound the child's life if the test ends.
    let verifier = c.temp.path().join("wait-for-child");
    let hold = c.temp.write("hold", "");
    executable(
        &verifier,
        r#"#!/bin/sh
echo $$ > adapter.pid
sh -c '
    echo $$ > check.pid
    n=0
    while [ -f hold ] && [ "$n" -lt 400 ]; do sleep .05; n=$((n + 1)); done
'
exit 1
"#,
    );
    let mut installer = Command::new(env!("CARGO_BIN_EXE_factory-runtime"))
        .current_dir(c.temp.path())
        .args(["kit", "reconcile"])
        .arg(&c.root)
        .arg(&verifier)
        .args(["sample", "editor"])
        .spawn()
        .unwrap();
    let pid = |name| {
        fs::read_to_string(c.temp.path().join(name))
            .ok()?
            .trim()
            .parse::<u32>()
            .ok()
    };
    wait(|| pid("check.pid").is_some());
    let running = |name| {
        let pid = pid(name).unwrap();
        fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| {
            stat.rsplit_once(')')
                .is_some_and(|(_, s)| !s.starts_with(" Z"))
        })
    };
    installer.kill().unwrap();
    installer.wait().unwrap();
    wait(|| !running("adapter.pid"));
    assert!(running("check.pid"));
    assert_eq!(c.command("resolve", 0), old);
    assert_eq!(run_pin(&old), json!(READ));
    let receipt = json!({"subscription":{"campaign":"sample","kit":"editor"},
        "generation":1,"loaded":first["digest"],"capability":"read","operation":"task-1",
        "observed_at":rfc3339(SystemTime::now())});
    c.temp.write("last-operation", &receipt.to_string());
    executable(&c.root.with_file_name("verify"), READER);
    c.command("observe", 0);
    c.verifier(".");
    c.command("reconcile", 1);
    let blocked = c.inspect();
    assert_eq!(blocked.exercised, Some(1));
    assert_eq!(blocked.used.unwrap().operation, "task-1");
    assert!(blocked
        .failure
        .unwrap()
        .why
        .contains("earlier kit exercise"));
    assert!(running("check.pid"));
    fs::remove_file(hold).unwrap();
    wait(|| !running("check.pid"));
    c.command("reconcile", 0);
    assert_eq!(run_pin(&c.command("resolve", 0)), json!(BOTH));
}

#[test]
fn an_exercise_and_a_path_do_not_prove_ordinary_use() {
    let c = Campaign::new();
    let first = c.release(1, READ);
    c.publish(&first, 0);
    c.command("reconcile", 0);
    let pin = c.command("resolve", 0);
    assert!(c.inspect().used.is_none());

    executable(&c.root.with_file_name("verify"), READER);
    c.command("observe", 1);
    assert_eq!(run_pin(&pin), json!(READ));
    let receipt = json!({"subscription":{"campaign":"sample","kit":"editor"},
        "generation":1,"loaded":first["digest"],"capability":"read","operation":"task-1",
        "observed_at":rfc3339(SystemTime::now())});
    for (field, value) in [
        ("observed_at", json!("2000-01-01T00:00:00.000Z")),
        ("capability", json!("write")),
        ("loaded", json!("e".repeat(64))),
        ("generation", json!(2)),
    ] {
        let mut wrong = receipt.clone();
        wrong[field] = value;
        c.temp.write("last-operation", &wrong.to_string());
        c.command("observe", 1);
        assert!(c.inspect().used.is_none());
    }
    c.temp.write("last-operation", &receipt.to_string());
    c.command("observe", 0);
    assert_eq!(c.inspect().used.unwrap().operation, "task-1");
    c.verifier(".");
    // Two generations can use the same executable. Until the second
    // passes its exercise, the caller must still record the first.
    let mut next = first.clone();
    next["generation"] = json!(2);
    c.publish(&next, 0);
    let before: Value = serde_json::from_str(&c.command("pin", 0)).unwrap();
    assert_eq!(
        before,
        json!({"tree":pin,"generation":1,"digest":first["digest"]})
    );
    c.command("reconcile", 0);
    let after: Value = serde_json::from_str(&c.command("pin", 0)).unwrap();
    assert_eq!(
        after,
        json!({"tree":pin,"generation":2,"digest":first["digest"]})
    );
    executable(&c.root.with_file_name("verify"), READER);
    c.command("observe", 1);
    assert!(c.inspect().used.is_none());
    c.verifier(".");
    c.publish(&c.release(3, BOTH), 0);
    c.command("reconcile", 0);
    executable(&c.root.with_file_name("verify"), READER);
    c.command("observe", 1);
    assert!(c.inspect().used.is_none());
}

#[test]
fn one_publication_reaches_compatible_campaigns_and_reports_each_refusal() {
    use factory_runtime::deployment::distribute;
    use std::collections::BTreeMap;
    let c = Campaign::new();
    let release = c.release(4, BOTH);
    let source = c.root.join("source");
    let registry = c
        .root
        .join("registry/editor")
        .join(release["digest"].as_str().unwrap());
    fs::rename(&registry, &source).unwrap();
    let file = c.temp.write("release", &release.to_string());
    let subscriptions = c.root.join("subscriptions");
    for (name, contract) in [
        ("second/editor", "v1"),
        ("third/editor", "other"),
        ("fourth/other", "v1"),
    ] {
        let dir = subscriptions.join(name);
        private(&dir);
        fs::write(
            dir.join("policy.json"),
            json!({"contract":contract,"checks":READ}).to_string(),
        )
        .unwrap();
    }
    for _ in 0..2 {
        let deliveries: BTreeMap<_, _> = distribute(&c.root, &source, &file)
            .unwrap()
            .into_iter()
            .map(|(key, result)| (key.campaign, result.is_ok()))
            .collect();
        assert_eq!(
            deliveries,
            BTreeMap::from([
                ("sample".to_string(), true),
                ("second".to_string(), true),
                ("third".to_string(), false)
            ])
        );
    }
    let third = factory_runtime::deployment::Subscription {
        campaign: "third".into(),
        kit: "editor".into(),
    };
    let blocked = factory_runtime::deployment::inspect(&c.root, &third).unwrap();
    assert_eq!(blocked.incompatible, Some(4));
    assert!(blocked.paused);
    assert!(factory_runtime::deployment::resolve(&c.root, &third).is_err());
    let first = fs::read(subscriptions.join("sample/editor/desired.json")).unwrap();
    assert_eq!(
        first,
        fs::read(subscriptions.join("second/editor/desired.json")).unwrap()
    );
    executable(&source.join("run"), "#!/bin/sh\nexit 1\n");
    c.command("reconcile", 0);
    assert_eq!(run_pin(&c.command("resolve", 0)), json!(BOTH));
    let active = c.command("resolve", 0);
    fs::set_permissions(&active, Permissions::from_mode(0o700)).unwrap();
    c.command("resolve", 1);
    c.command("inspect", 1);
}

#[test]
fn a_refused_release_leaves_new_calls_on_the_last_one_that_passed() {
    let c = Campaign::new();
    let first = c.release(2, READ);
    c.publish(&first, 0);
    c.command("reconcile", 0);
    let pin = c.command("resolve", 0);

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
        c.publish(&invalid, 1);
        assert_eq!(c.command("resolve", 0), pin);
    }

    for _ in 0..2 {
        c.publish(&refused, 1);
        assert_eq!(c.command("resolve", 0), pin);
        c.command("reconcile", 1);
        let blocked = c.inspect();
        assert!(!blocked.paused && !blocked.ready());
        assert_eq!(blocked.active, Some(2));
        assert_eq!(blocked.desired, 3);
        assert_eq!(blocked.incompatible, Some(3));
        assert_eq!(blocked.installed, Some(2));
        assert_eq!(run_pin(&pin), json!(READ));
    }
    c.publish(&first, 1);
    let mut fixed = refused;
    fixed["contract"] = json!("v1");
    c.publish(&fixed, 1);
    fixed["generation"] = json!(4);
    c.publish(&fixed, 0);
    assert_eq!(c.inspect().incompatible, Some(3));
    assert_eq!(c.command("resolve", 0), pin);
    c.command("reconcile", 0);
    assert_eq!(c.inspect().incompatible, None);
    assert!(c.inspect().ready());
    assert_eq!(run_pin(&c.command("resolve", 0)), json!(BOTH));
    assert_eq!(run_pin(&pin), json!(READ));
}

fn distribute(c: &Campaign, release: &Value) -> bool {
    let source = c.root.join(release["digest"].as_str().unwrap());
    let registry = c
        .root
        .join("registry/editor")
        .join(release["digest"].as_str().unwrap());
    if !source.exists() {
        fs::rename(registry, &source).unwrap();
    }
    let file = c.temp.write("release", &release.to_string());
    factory_runtime::deployment::distribute(&c.root, &source, &file)
        .is_ok_and(|outcomes| outcomes.into_iter().all(|(_, result)| result.is_ok()))
}

#[test]
fn an_enrollment_uses_the_store_release_after_retries_and_missed_publications() {
    use factory_runtime::deployment::{inspect, reconcile, resolve, Subscription};
    let c = Campaign::new();
    let current = c.release(3, BOTH);
    assert!(distribute(&c, &current));
    c.command("reconcile", 0);
    let pin = c.command("resolve", 0);

    let late = Subscription {
        campaign: "late".into(),
        kit: "editor".into(),
    };
    let dir = c.root.join("subscriptions/late/editor");
    private(&dir);
    let policy = dir.join("policy.json");
    fs::write(&policy, r#"{"contract":"v1","checks":["read"]}"#).unwrap();
    let verifier = c.root.with_file_name("verify");
    let mut stale = current.clone();
    stale["generation"] = json!(1);
    assert!(!distribute(&c, &stale));
    let result = reconcile(&c.root, &verifier, &late).unwrap();
    assert_eq!(result.exercised, Some(3));
    assert_eq!(resolve(&c.root, &late).unwrap(), Path::new(&pin));

    fs::write(&policy, "incomplete").unwrap();
    let mut next = current.clone();
    next["generation"] = json!(4);
    assert!(!distribute(&c, &next));
    c.command("reconcile", 0);
    fs::write(&policy, r#"{"contract":"v1","checks":["read"]}"#).unwrap();
    assert!(distribute(&c, &next));
    assert_eq!(inspect(&c.root, &late).unwrap().desired, 4);
    assert!(reconcile(&c.root, &verifier, &late).unwrap().ready());
}

#[test]
fn tightening_policy_admits_a_new_cumulative_release() {
    let c = Campaign::new();
    c.publish(&c.release(1, READ), 0);
    c.command("reconcile", 0);
    let old = c.command("resolve", 0);
    fs::write(
        c.root.join("subscriptions/sample/editor/policy.json"),
        r#"{"contract":"v1","checks":["read","write"]}"#,
    )
    .unwrap();
    assert!(c.inspect().paused);
    c.command("resolve", 1);
    // The worker's own report of a refused target says the same as a read of the store.
    let mut refused = c.release(2, BOTH);
    refused["contract"] = json!("v2");
    c.publish(&refused, 1);
    let told: Value = serde_json::from_str(&c.command("reconcile", 1)).unwrap();
    assert_eq!(
        json!([told["paused"], told["incompatible"]]),
        json!([true, 2])
    );
    let mut fixed = refused;
    fixed["contract"] = json!("v1");
    fixed["generation"] = json!(3);
    c.publish(&fixed, 0);
    assert!(c.inspect().paused);
    c.command("resolve", 1);
    c.command("reconcile", 0);
    assert!(c.inspect().ready());
    assert_eq!(run_pin(&c.command("resolve", 0)), json!(BOTH));
    assert_eq!(run_pin(&old), json!(READ));
}

#[test]
fn a_staged_release_reserves_its_generation_without_enrolling_peers() {
    use factory_runtime::deployment::{publish, reconcile, resolve, Subscription};
    let c = Campaign::new();
    let first = c.release(3, BOTH);
    c.publish(&first, 0);
    c.command("reconcile", 0);
    let late = Subscription {
        campaign: "late".into(),
        kit: "editor".into(),
    };
    let dir = c.root.join("subscriptions/late/editor");
    private(&dir);
    fs::write(
        dir.join("policy.json"),
        r#"{"contract":"v1","checks":["read"]}"#,
    )
    .unwrap();
    let verifier = c.root.with_file_name("verify");
    assert!(reconcile(&c.root, &verifier, &late).is_err());

    let mut other = c.release(3, &["write", "read"]);
    other["ready_at"] = first["ready_at"].clone();
    let file = c.temp.write("other", &other.to_string());
    assert!(publish(&c.root, &late, &file).is_err());
    assert!(!distribute(&c, &other));
    assert!(reconcile(&c.root, &verifier, &late).is_err());
    assert!(distribute(&c, &first));
    assert!(reconcile(&c.root, &verifier, &late).unwrap().ready());
    assert_eq!(
        resolve(&c.root, &late).unwrap(),
        Path::new(&c.command("resolve", 0))
    );
}

#[test]
fn an_interrupted_exercise_resumes_only_if_the_policy_still_permits_it() {
    for tighten in [false, true] {
        let c = Campaign::new();
        let mut release = c.release(1, READ);
        c.publish(&release, 0);
        c.command("reconcile", 0);
        let pin = c.command("resolve", 0);

        // Restore exactly the durable selection the verifier saw before
        // returning anything. This models a worker loss without a timed kill.
        let dir = c.root.join("subscriptions/sample/editor");
        executable(
            &c.root.with_file_name("verify"),
            r#"#!/bin/sh
set -eu
home=$(dirname "$0")
cp "$home/store/subscriptions/sample/editor/selection.json" "$home/provisional"
exit 1
"#,
        );
        release["generation"] = json!(2);
        c.publish(&release, 0);
        c.command("reconcile", 1);
        fs::copy(
            c.temp.path().join("provisional"),
            dir.join("selection.json"),
        )
        .unwrap();
        c.verifier(".");
        let interrupted = c.inspect();
        assert_eq!(interrupted.active, Some(2));
        assert_eq!(interrupted.exercised, Some(1));
        assert!(!interrupted.paused && !interrupted.ready());
        assert_eq!(c.command("resolve", 0), pin);
        // A job that took that pin meanwhile can still show its use.
        let receipt = json!({"subscription":{"campaign":"sample","kit":"editor"},
            "generation":1,"loaded":release["digest"],"capability":"read",
            "operation":"task-1","observed_at":rfc3339(SystemTime::now())});
        c.temp.write("last-operation", &receipt.to_string());
        executable(&c.root.with_file_name("verify"), READER);
        c.command("observe", 0);
        assert_eq!(c.inspect().used.unwrap().generation, 1);
        c.verifier(".");

        if tighten {
            fs::write(
                dir.join("policy.json"),
                r#"{"contract":"v1","checks":["read","write"]}"#,
            )
            .unwrap();
        }
        c.publish(&c.release(3, BOTH), 0);
        c.command("resolve", i32::from(tighten));
        if !tighten {
            c.command("reconcile", 1);
            assert_eq!(c.inspect().exercised, Some(2));
        }
        c.command("reconcile", 0);
        let ready = c.inspect();
        assert_eq!(ready.previous, Some(if tighten { 1 } else { 2 }));
        assert_eq!(ready.exercised, Some(3));
        assert!(ready.ready());
        let calls = fs::read_to_string(c.temp.path().join("calls")).unwrap();
        assert_eq!(calls.lines().count(), if tighten { 2 } else { 3 });
        assert_eq!(run_pin(&pin), json!(READ));
        assert_eq!(run_pin(&c.command("resolve", 0)), json!(BOTH));
    }
}

#[test]
fn a_missed_release_keeps_its_deadline_across_replacement() {
    use factory_runtime::deployment::{inspect, pin, reconcile, Subscription};
    for (interrupted, unreadable) in [(false, false), (true, false), (false, true)] {
        let c = Campaign::new();
        let laggard = Subscription {
            campaign: "late".into(),
            kit: "editor".into(),
        };
        let dir = c.root.join("subscriptions/late/editor");
        private(&dir);
        let policy = dir.join("policy.json");
        let valid = r#"{"contract":"v1","checks":["read"]}"#;
        fs::write(&policy, valid).unwrap();
        let verifier = c.root.with_file_name("verify");
        let now = SystemTime::now();
        let mut first = c.release(1, READ);
        first["ready_at"] = json!(rfc3339(now - Duration::from_secs(1200)));
        assert!(distribute(&c, &first));
        c.command("reconcile", 0);
        assert!(reconcile(&c.root, &verifier, &laggard).unwrap().ready());
        let old = pin(&c.root, &laggard).unwrap();
        let prior = fs::read(dir.join("desired.json")).unwrap();
        let mut next = c.release(2, BOTH);
        let overdue = rfc3339(now - Duration::from_secs(900));
        next["ready_at"] = json!(overdue);

        if interrupted {
            assert!(distribute(&c, &next));
            // Restore the last subscriber file from before fan-out. The store
            // release committed, but this subscriber write never finished.
            fs::write(dir.join("desired.json"), prior).unwrap();
        } else {
            fs::write(&policy, "incomplete").unwrap();
            assert!(!distribute(&c, &next));
            fs::write(&policy, valid).unwrap();
            assert_eq!(pin(&c.root, &laggard).unwrap().generation, 1);
            let missed = inspect(&c.root, &laggard).unwrap();
            assert!(missed.overdue && !missed.paused);
            assert_eq!(missed.desired, 2);
        }
        c.command("reconcile", 0);
        next["generation"] = json!(3);
        next["ready_at"] = json!(rfc3339(now));
        if unreadable {
            // A directory where a file belongs forces a read failure even
            // under a privileged test runner. Neither local record is usable.
            for name in ["desired.json", "selection.json"] {
                fs::rename(dir.join(name), dir.join(format!("{name}.saved"))).unwrap();
                fs::create_dir(dir.join(name)).unwrap();
            }
            assert!(!distribute(&c, &next));
            for name in ["desired.json", "selection.json"] {
                fs::remove_dir(dir.join(name)).unwrap();
                fs::rename(dir.join(format!("{name}.saved")), dir.join(name)).unwrap();
            }
        } else {
            assert!(distribute(&c, &next));
        }
        // A current subscriber keeps its grace period, even though the
        // lagging one still owes the second generation's work.
        assert_eq!(c.inspect().oldest, rfc3339(now));
        c.command("pin", 0);
        let missed = inspect(&c.root, &laggard).unwrap();
        assert_eq!(missed.desired, 3);
        assert_eq!(missed.oldest, overdue);
        assert!(missed.overdue && !missed.paused);
        assert_eq!(pin(&c.root, &laggard).unwrap().tree, old.tree);
        assert_eq!(run_pin(old.tree.to_str().unwrap()), json!(READ));
        if unreadable {
            // Restoring the files and publishing again must not erase the
            // missed clock, even when no worker has repaired the old target.
            next["generation"] = json!(4);
            assert!(distribute(&c, &next));
            assert_eq!(inspect(&c.root, &laggard).unwrap().oldest, overdue);
            c.command("pin", 0);
        }
        assert!(reconcile(&c.root, &verifier, &laggard).unwrap().ready());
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
        let sub = c.root.join(format!("subscriptions/run{n:093}/editor"));
        private(&sub);
        fs::write(sub.join("policy.json"), "incomplete").unwrap();
    }
    let names: Vec<_> = (0..231).map(|n| format!("read-assignment-{n}")).collect();
    let mut checks = vec!["read"];
    checks.extend(names.iter().map(String::as_str));
    let mut release = c.release(1, &checks);
    assert!(!distribute(&c, &release));
    c.command("reconcile", 0);
    release["generation"] = json!(2);
    assert!(!distribute(&c, &release));
    c.command("reconcile", 0);
    assert_eq!(c.inspect().exercised, Some(2));
}

/// Rejects an idle pass that hashes the tree on each scan, and a pin that trusts a
/// changed one. The mode stands for any change that the check of a sealed tree refuses.
#[test]
fn an_idle_pass_reads_no_tree_and_a_pin_does() {
    let c = Campaign::new();
    c.publish(&c.release(1, READ), 0);
    c.command("reconcile", 0);
    let tree = c.command("resolve", 0);
    fs::set_permissions(&tree, Permissions::from_mode(0o700)).unwrap();
    c.command("reconcile", 0);
    c.command("status", 0);
    c.command("resolve", 1);
    let calls = fs::read_to_string(c.temp.path().join("calls")).unwrap();
    assert_eq!(calls.lines().count(), 1);
}

/// Each subscription's line stands on its own: one that is current, one behind a failed
/// release, one with no release yet and one whose policy does not read.
#[test]
fn a_status_reads_every_subscription_and_names_the_one_that_does_not_read() {
    let c = Campaign::new();
    let policy = r#"{"contract":"v1","checks":["read"]}"#;
    c.publish(&c.release(1, READ), 0);
    c.command("reconcile", 0);
    c.publish(&c.release(2, BOTH), 0);
    c.verifier(".generation = 1");
    c.command("reconcile", 1);
    let waiting = c.root.join("subscriptions/other/viewer");
    private(&waiting);
    fs::write(waiting.join("policy.json"), policy).unwrap();
    let lines = |expected| -> Vec<Value> {
        let text = c.command("status", expected);
        let line = |line| serde_json::from_str(line).unwrap();
        text.lines().map(line).collect()
    };
    let seen = lines(0);
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[0]["subscription"]["campaign"], json!("other"));
    assert_eq!(seen[0]["error"], json!("no release"));
    let failed = &seen[1];
    assert_eq!(
        json!([
            failed["desired"],
            failed["exercised"],
            failed["failed"],
            failed["paused"]
        ]),
        json!([2, 1, 2, false])
    );
    let broken = c.root.join("subscriptions/third/editor");
    private(&broken);
    fs::write(broken.join("policy.json"), "incomplete").unwrap();
    fs::copy(
        c.root.join("subscriptions/sample/editor/desired.json"),
        broken.join("desired.json"),
    )
    .unwrap();
    c.temp.write("store/subscriptions/stray", "a file\n");
    let seen = lines(1);
    assert_eq!(seen.len(), 4);
    assert_eq!(seen[2]["subscription"]["campaign"], json!("stray"));
    fs::remove_file(c.root.join("subscriptions/stray")).unwrap();
    let seen = lines(1);
    assert_eq!(seen.len(), 3);
    assert!(seen[2]["error"].is_string());
    assert_eq!(seen[1], *failed);
    fs::remove_dir_all(&broken).unwrap();
    lines(0);
    fs::remove_file(c.root.join("subscriptions/sample/editor/policy.json")).unwrap();
    assert!(lines(1)[1]["error"].is_string());
}

/// Subscribers that stopped on many different generations, each behind a policy that does not
/// read. Rejects a record that keeps one clock for each of them, whose write fails for want of
/// room and keeps the release from the subscriber that is well.
#[test]
fn many_lagging_generations_cannot_block_the_next_release() {
    let c = Campaign::new();
    let mut release = c.release(3000, READ);
    assert!(distribute(&c, &release));
    c.command("reconcile", 0);
    for generation in 1..=2500 {
        let sub = c.root.join(format!("subscriptions/run{generation}/editor"));
        private(&sub);
        fs::write(sub.join("policy.json"), "incomplete").unwrap();
        let mut old = release.clone();
        old["generation"] = json!(generation);
        let desired = json!({"release": old, "oldest": release["ready_at"]});
        fs::write(sub.join("desired.json"), desired.to_string()).unwrap();
    }
    for generation in [3001, 3002] {
        release["generation"] = json!(generation);
        assert!(
            !distribute(&c, &release),
            "the lagging ones report their policy"
        );
        c.command("reconcile", 0);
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
    assert!(distribute(&c, &release));
    c.command("reconcile", 0);
    let source = c.root.join(release["digest"].as_str().unwrap());
    executable(
        &source.join("run"),
        "#!/bin/sh\necho '[\"read\", \"repaired\"]'\n",
    );
    release["generation"] = json!(2);
    assert!(!distribute(&c, &release));
    let kept = c.inspect();
    assert_eq!((kept.desired, kept.exercised), (1, Some(1)));
}

/// Rejects a pass that records the settled release as failed where its tree is missing for a
/// while: the next pass would install it over itself and lose the generation before it, the time
/// of its exercise and the receipt of its use.
#[test]
fn a_settled_selection_outlives_a_tree_that_is_missing_for_a_while() {
    let c = Campaign::new();
    c.publish(&c.release(1, READ), 0);
    c.command("reconcile", 0);
    let second = c.release(2, BOTH);
    c.publish(&second, 0);
    c.command("reconcile", 0);
    let record = c.root.join("subscriptions/sample/editor/selection.json");
    let before = fs::read_to_string(&record).unwrap();
    let digest = second["digest"].as_str().unwrap();
    let held =
        [c.root.join("releases"), c.root.join("registry/editor")].map(|dir| dir.join(digest));
    for tree in &held {
        fs::set_permissions(tree, Permissions::from_mode(0o700)).unwrap();
        fs::rename(tree, tree.with_extension("away")).unwrap();
    }
    c.command("reconcile", 1);
    c.command("resolve", 1);
    assert_eq!(fs::read_to_string(&record).unwrap(), before);
    fs::rename(held[1].with_extension("away"), &held[1]).unwrap();
    c.command("reconcile", 0);
    c.command("resolve", 0);
    assert_eq!(fs::read_to_string(&record).unwrap(), before);
}

/// Subscribers that each stopped one release later than the one before, past the bound on
/// clocks. The first still owes the second release from its own ready time. One clock that stands
/// for many can only be earlier. Rejects a bound that restarts that clock.
#[test]
fn a_bounded_record_keeps_the_earliest_clock_still_owed() {
    use factory_runtime::deployment::{inspect, reconcile, Subscription};
    let c = Campaign::new();
    let first = Subscription {
        campaign: "run1".into(),
        kit: "editor".into(),
    };
    let start = SystemTime::now() - Duration::from_secs(3600);
    let ready = |generation: u64| rfc3339(start + Duration::from_secs(generation));
    let mut release = c.release(1, READ);
    let policy = r#"{"contract":"v1","checks":["read"]}"#;
    for generation in 1..=260 {
        let sub = c.root.join(format!("subscriptions/run{generation}/editor"));
        private(&sub);
        fs::write(sub.join("policy.json"), policy).unwrap();
        release["generation"] = json!(generation);
        release["ready_at"] = json!(ready(generation));
        distribute(&c, &release);
        if generation == 1 {
            let verifier = c.root.with_file_name("verify");
            let seen = reconcile(&c.root, &verifier, &first).unwrap();
            assert!(seen.ready());
        }
        fs::write(sub.join("policy.json"), "incomplete").unwrap();
    }
    for generation in [261, 262] {
        release["generation"] = json!(generation);
        release["ready_at"] = json!(ready(generation));
        distribute(&c, &release);
    }
    let sub = c.root.join("subscriptions/run1/editor");
    fs::write(sub.join("policy.json"), policy).unwrap();
    let seen = inspect(&c.root, &first).unwrap();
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
    c.publish(&first, 0);
    c.command("reconcile", 0);
    let pin = c.command("resolve", 0);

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

    assert_eq!(c.command("resolve", 0), pin);
    assert!(c.inspect().ready());
    c.command("reconcile", 0);
    c.publish(&c.release(2, BOTH), 0);
    c.command("reconcile", 0);
    assert_eq!(c.inspect().exercised, Some(2));
    assert_eq!(run_pin(&pin), json!(READ));
}
