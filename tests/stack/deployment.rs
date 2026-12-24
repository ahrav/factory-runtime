//! Kit adoption on the server: the subscription's workflow, its worker and the commands that
//! deliver and read back. Each case has a store and a namespace of its own. The verifier notes
//! the generation of each exercise in `calls` and waits while `hold-<generation>` stands beside
//! it, so a case decides what happens during an exercise.

use super::*;
use factory_runtime::deployment::{bundle, pin, status, Observation, Subscription};
use factory_runtime::update::rfc3339;
use factory_runtime::workflow::notify;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

const VERIFY: &str = r#"#!/bin/sh
set -eu
home=$(dirname "$0")
generation=$(jq -er .generation "$1")
echo "$generation" >>"$home/calls"
while [ -e "$home/hold-$generation" ]; do sleep 0.1; done
jq '{subscription, generation, loaded: (.tree | split("/") | last), passed: .checks}' "$1" >"$2"
"#;

struct Store {
    case: Case,
    root: PathBuf,
    key: Subscription,
}

impl Store {
    async fn new(id: &str) -> Store {
        let case = Case::without_worker(Some(&request(id, 300, 600)), None).await;
        let home = case
            .dir
            .path()
            .canonicalize()
            .expect("the case's directory");
        let root = home.join("store");
        let subscription = root.join("subscriptions/sample/editor");
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&subscription)
            .expect("create the subscription");
        let policy = r#"{"contract":"v1","checks":["read"]}"#;
        fs::write(subscription.join("policy.json"), policy).expect("write the policy");
        let verify = home.join("verify");
        fs::write(&verify, VERIFY).expect("write the verifier");
        fs::set_permissions(verify, fs::Permissions::from_mode(0o700)).expect("its mode");
        let key = Subscription {
            campaign: "sample".into(),
            kit: "editor".into(),
        };
        Store { case, root, key }
    }

    fn worker(&self, name: &str) -> Process {
        let verify = self.root.with_file_name("verify");
        let paths = [&self.root, &verify].map(|path| path.to_str().expect("a UTF-8 path"));
        self.case
            .start(name, &["kit", "worker", paths[0], paths[1]])
    }

    async fn deliver(&self, generation: u64, until: Instant) {
        let tree = self.root.with_file_name(format!("tree-{generation}"));
        fs::create_dir(&tree).expect("create a tree");
        fs::write(tree.join("run"), generation.to_string()).expect("write its file");
        let release = serde_json::json!({
            "kit": "editor", "contract": "v1", "generation": generation, "checks": ["read"],
            "digest": bundle::digest(&tree).expect("the tree's digest"),
            "ready_at": rfc3339(SystemTime::now()),
        });
        let file = self
            .root
            .with_file_name(format!("release-{generation}.json"));
        fs::write(&file, release.to_string()).expect("write the release");
        let paths = [&self.root, &tree, &file].map(|path| path.to_str().expect("a UTF-8 path"));
        let args = ["kit", "deliver", paths[0], paths[1], paths[2]];
        let ended = self.case.start("deliver", &args).wait(until).await;
        assert!(ended.success(), "deliver: {}", self.case.log("deliver"));
    }

    fn hold(&self, generation: u64) -> PathBuf {
        self.root.with_file_name(format!("hold-{generation}"))
    }

    fn calls(&self) -> Vec<String> {
        let calls = fs::read_to_string(self.case.path("calls")).unwrap_or_default();
        calls.lines().map(str::to_owned).collect()
    }

    fn seen(&self) -> Option<Observation> {
        let mut all = status(&self.root).expect("read the store");
        all.pop().and_then(|(_, seen)| seen.ok())
    }

    async fn until(&self, what: &str, until: Instant, done: impl Fn(&Store) -> bool) {
        while !done(self) {
            assert!(
                Instant::now() < until,
                "{what} did not come in time: {:?}, exercises {:?}\n{}",
                self.seen(),
                self.calls(),
                self.case.log("kit-worker")
            );
            tokio::time::sleep(POLL).await;
        }
    }

    async fn exercised(&self, generation: u64, until: Instant) {
        let what = format!("the exercise of generation {generation}");
        let done = |store: &Store| {
            let seen = store.seen();
            seen.is_some_and(|seen| seen.exercised == Some(generation) && seen.ready())
        };
        self.until(&what, until, done).await;
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        // A sealed tree refuses the removal of its one file until its owner may write there.
        for cache in ["releases", "registry/editor"] {
            for entry in fs::read_dir(self.root.join(cache)).into_iter().flatten() {
                let Ok(entry) = entry else { continue };
                let _ = fs::set_permissions(entry.path(), fs::Permissions::from_mode(0o700));
            }
        }
    }
}

fn seconds(count: u64) -> Instant {
    Instant::now() + Duration::from_secs(count)
}

/// Two releases that arrive during an exercise leave it to finish and end at the newest, with no
/// exercise of the one between. The second exercise starts well inside the scan of 30 seconds.
/// Rejects a workflow that loses a notice received during an attempt, one that restarts the
/// attempt, and one that installs each release in turn.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn releases_that_arrive_during_an_exercise_end_at_the_newest() {
    let store = Store::new("kit-burst").await;
    fs::write(store.hold(1), "").expect("hold the first exercise");
    let _worker = store.worker("kit-worker");
    store.deliver(1, seconds(20)).await;
    let first = |store: &Store| store.calls() == ["1"];
    store.until("the first exercise", seconds(20), first).await;
    store.deliver(2, seconds(10)).await;
    store.deliver(3, seconds(10)).await;
    assert!(
        pin(&store.root, &store.key).is_err(),
        "no release has passed yet"
    );
    fs::remove_file(store.hold(1)).expect("end the hold");
    store.exercised(3, seconds(15)).await;
    assert_eq!(store.calls(), ["1", "3"]);
    let pinned = pin(&store.root, &store.key).expect("pin the newest");
    assert_eq!(pinned.generation, 3);
}

/// A worker killed inside an exercise leaves new jobs on the release before it, and the next
/// worker finishes the update with no notice. Rejects a selection that a job could take ahead of
/// its exercise, and an attempt that a lost worker keeps open past the engine's timeout.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_killed_inside_an_exercise_leaves_the_update_to_the_next_one() {
    let store = Store::new("kit-killed-worker").await;
    let worker = store.worker("kit-worker");
    store.deliver(1, seconds(20)).await;
    store.exercised(1, seconds(20)).await;
    fs::write(store.hold(2), "").expect("hold the second exercise");
    store.deliver(2, seconds(10)).await;
    let second = |store: &Store| store.calls() == ["1", "2"];
    store
        .until("the second exercise", seconds(20), second)
        .await;
    drop(worker);
    let seen = store.seen().expect("the subscription reads");
    assert_eq!((seen.active, seen.exercised), (Some(2), Some(1)));
    let pinned = pin(&store.root, &store.key).expect("pin the one before");
    assert_eq!(pinned.generation, 1);
    fs::remove_file(store.hold(2)).expect("end the hold");
    let _worker = store.worker("kit-worker");
    store.exercised(2, seconds(110)).await;
    assert_eq!(store.calls(), ["1", "2", "2"]);
}

/// A worker stopped over an exercise while its host has no process id left waits for the exercise,
/// reports its end to the engine and ends at status 0. This worker holds its workflow and its
/// activity on one worker of the SDK, whose stop asks for the refused thread. The case lowers the
/// worker's own limit inside the exercise, sends SIGTERM and ends the exercise a second later.
/// Rejects a stop that takes the refused thread for the end of its drain while an activity still
/// runs: it ends inside that second, or at 0 with the activity open in the history.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_stopped_over_an_exercise_with_no_process_id_left_reports_its_end() {
    let store = Store::new("kit-stopped-with-no-thread").await;
    fs::write(store.hold(1), "").expect("hold the exercise");
    let mut worker = store.worker("kit-worker");
    store.deliver(1, seconds(20)).await;
    let first = |store: &Store| store.calls() == ["1"];
    store.until("the exercise", seconds(20), first).await;
    threads::may_start(&worker, Some(1));
    worker.terminate();
    tokio::time::sleep(Duration::from_secs(1)).await;
    let ended = worker.child.try_wait().expect("look at the worker");
    let said = || store.case.log("kit-worker");
    assert_eq!(ended, None, "the worker left its exercise: {}", said());
    fs::remove_file(store.hold(1)).expect("end the hold");
    let ended = worker.wait(seconds(20)).await;
    assert_eq!(ended.code(), Some(0), "{}", said());
    threads::one_line_of_the_refusal(&said());
    let events = driver::history(&store.case, "factory-runtime.deployment.sample.editor").await;
    let count = |kind| driver::count(&events, kind);
    let (started, completed) = (
        count(EventType::ActivityTaskStarted),
        count(EventType::ActivityTaskCompleted),
    );
    assert_eq!((started, completed), (1, 1), "the exercise's end is lost");
}

/// Notices past the bound of one history turn the subscription into a further run under the same
/// id, and a release delivered behind the turn is taken. Rejects a history that grows with the
/// subscription's age, and a turn that ends the subscription.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_long_subscription_turns_its_history_and_takes_the_next_release() {
    let store = Store::new("kit-turn").await;
    let _worker = store.worker("kit-worker");
    store.deliver(1, seconds(20)).await;
    store.exercised(1, seconds(20)).await;
    let client = &store.case.client;
    let id = "factory-runtime.deployment.sample.editor";
    let handle = client.get_workflow_handle::<TargetUpdate>(id);
    let run = || async {
        let told = handle.describe(WorkflowDescribeOptions::default()).await;
        told.expect("describe the subscription").run_id().to_owned()
    };
    let first = run().await;
    let until = seconds(90);
    while run().await == first {
        assert!(Instant::now() < until, "the history did not turn in time");
        let sent = notify(client, store.key.clone()).await;
        sent.expect("notify the subscription");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    store.deliver(2, seconds(10)).await;
    store.exercised(2, seconds(15)).await;
    assert_eq!(store.calls(), ["1", "2"]);
}
