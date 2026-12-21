//! The allocation's two commands on the stack: two competing changes on a worker started last,
//! and an allocation that ended. Each case works in a namespace of its own and a directory of its
//! own, with no request and no duty: the allocation needs neither, and a change moves none. Every
//! expectation comes from the commands' statuses and printed lines, the read-out's file, texts
//! written here by hand and the allocation's history as the client reads it.

use super::transfer::time_of;
use super::*;
use factory_runtime::update::rfc3339;
use factory_runtime::workflow::{Allocation, ALLOCATION_ID};
use temporalio_client::WorkflowTerminateOptions;

/// The bound of each case, the stack case's bound of the specification of scaling (R9).
const BOUND: Duration = Duration::from_secs(30);

/// A limits' file of one key, `reports` and `board`, with its three numbers, and the directory of
/// its instructions, `leads-<name>`.
fn limits(name: &str, (leads, held, spare): (u64, u64, u64)) -> String {
    format!(
        "{{\"version\": 0, \"instructions\": \"leads-{name}\", \"limits\": [{{\"scope\": \
         \"reports\", \"responsibility\": \"board\", \"leads_at_most\": {leads}, \
         \"held_at_most\": {held}, \"spare_seconds\": {spare}}}]}}\n"
    )
}

/// The read-out of an allocation at version 1, taken at `at`, that holds the limits of the file
/// `name` with its three numbers, beside an empty actual: D7's form, written by hand.
fn read_out(dir: &Path, at: &str, name: &str, (leads, held, spare): (u64, u64, u64)) -> String {
    let instructions = dir.join(format!("leads-{name}"));
    let instructions = instructions.to_str().expect("a UTF-8 path");
    format!(
        r#"{{
  "version": 0,
  "allocation_version": 1,
  "versions": [
    {{
      "version": 1,
      "at": "{at}"
    }}
  ],
  "requested": {{
    "instructions": "{instructions}",
    "limits": [
      {{
        "scope": "reports",
        "responsibility": "board",
        "leads_at_most": {leads},
        "held_at_most": {held},
        "spare_seconds": {spare}
      }}
    ]
  }}
}}
"#
    )
}

/// One case's directory, namespace and client, with the worker that it starts last.
struct Allocating {
    worker: Option<Process>,
    dir: TempDir,
    namespace: String,
    client: Client,
}

impl Allocating {
    async fn new(name: &str) -> Allocating {
        let namespace = support::namespace(name);
        let client = support::client(&namespace).await;
        Allocating {
            worker: None,
            dir: TempDir::new(),
            namespace,
            client,
        }
    }

    /// A worker of the duties, whose applier and verifier no duty starts.
    fn start_worker(&mut self) {
        let args = ["worker", "--apply", "true", "--verify", "true"];
        let worker = Process::start("worker", self.dir.path(), &self.namespace, &args);
        self.worker = Some(worker);
    }

    /// Starts `allocate` on the file `name` that expects `expect`; its lines go to `<log>.log`.
    fn allocate(&self, log: &str, name: &str, expect: u64) -> Process {
        let file = self.dir.path().join(name);
        let file = file.to_str().expect("a UTF-8 path");
        let args = ["allocate", "--file", file, "--expect", &expect.to_string()];
        Process::start(log, self.dir.path(), &self.namespace, &args)
    }

    /// Runs `allocate` to its end, and returns its status and its printed lines.
    async fn allocated(&self, log: &str, name: &str, expect: u64, until: Instant) -> (i32, String) {
        let status = self.allocate(log, name, expect).wait(until).await;
        (status.code().expect("a status"), self.log(log))
    }

    /// Runs `allocation --out out.json` to its end, and returns its status and its printed lines.
    async fn allocation(&self, log: &str, until: Instant) -> (i32, String) {
        let args = ["allocation", "--out", "out.json"];
        let process = Process::start(log, self.dir.path(), &self.namespace, &args);
        let status = { process }.wait(until).await;
        (status.code().expect("a status"), self.log(log))
    }

    fn log(&self, name: &str) -> String {
        fs::read_to_string(self.dir.path().join(format!("{name}.log"))).expect("read a log")
    }

    async fn history(&self) -> Vec<HistoryEvent> {
        self.client
            .get_workflow_handle::<Allocation>(ALLOCATION_ID)
            .fetch_history(WorkflowFetchHistoryOptions::default())
            .into_events()
            .await
            .expect("read the allocation's history")
    }

    /// Holds that no printed line of the case and no file it wrote holds the allocation's id, the
    /// namespace or the task queue's name.
    fn names_none(&self) {
        for entry in fs::read_dir(self.dir.path()).expect("list the case's directory") {
            let path = entry.expect("an entry").path();
            let text = fs::read_to_string(&path).expect("read a file of the case");
            for name in [ALLOCATION_ID, &self.namespace, TASK_QUEUE] {
                assert!(
                    !text.contains(name),
                    "{} holds {name}: {text}",
                    path.display()
                );
            }
        }
    }
}

impl Drop for Allocating {
    /// Prints the processes' logs where the case fails.
    fn drop(&mut self) {
        if std::thread::panicking() {
            for entry in fs::read_dir(self.dir.path())
                .into_iter()
                .flatten()
                .flatten()
            {
                let log = fs::read_to_string(entry.path()).unwrap_or_default();
                eprintln!("--- {}\n{log}", entry.file_name().display());
            }
        }
    }
}

/// The path that a change's signal carries, where `event` is one.
fn signalled(event: &HistoryEvent) -> Option<String> {
    let Some(Attributes::WorkflowExecutionSignaledEventAttributes(signal)) = &event.attributes
    else {
        return None;
    };
    let payload = signal.input.as_ref()?.payloads.first()?;
    let change: serde_json::Value = serde_json::from_slice(&payload.data).ok()?;
    Some(change["path"].as_str()?.to_owned())
}

/// Case 1 of ticket 102, two competing changes on a worker started last. Ahead of the first change
/// `allocation` ends above 0 and writes nothing. With no worker, two changes that expect version 0,
/// with different limits, run side by side and each ends at 3. The worker starts, and one task
/// judges both, as the history shows: both signals stand ahead of its start, the case's
/// arrangement, without which it fails. The first in the history sent again ends at 0 at version
/// 1, and the other sent again at 1; the read-out equals the text written by hand of the first
/// one's limits at version 1, taken at that task's time, beside an empty actual; a further change
/// that expects 1, with the other's limits, ends at 0 at version 2. No printed line and no file
/// holds the allocation's id, the namespace or the task queue's name. Rejects two competing
/// changes both reported at 0, as a record that takes a change whatever version it expects gives;
/// a refusal read from a transport error; and an allocation started by the worker.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn of_two_changes_that_expect_version_0_one_stands_and_the_other_is_refused() {
    let mut case = Allocating::new("two-changes").await;
    let until = Instant::now() + BOUND;
    let numbers = [("first", (2, 2, 60)), ("second", (3, 1, 30))];
    for (name, held) in numbers {
        case.dir.write(&format!("{name}.json"), &limits(name, held));
    }

    let (status, printed) = case.allocation("allocation-before", until).await;
    assert_eq!(status, 1, "{printed}");
    assert!(printed.contains("no allocation stands"), "{printed}");
    assert!(!case.dir.path().join("out.json").exists());

    let mut sent =
        numbers.map(|(name, _)| case.allocate(&format!("{name}-0"), &format!("{name}.json"), 0));
    for (process, (name, _)) in sent.iter_mut().zip(numbers) {
        let status = process.wait(until).await;
        let printed = case.log(&format!("{name}-0"));
        assert_eq!(status.code(), Some(3), "{printed}");
        let line = "no outcome in 15s; the same command again or allocation settles it\n";
        assert!(printed.ends_with(line), "{printed}");
    }

    case.start_worker();
    let events = loop {
        let events = case.history().await;
        if events
            .iter()
            .any(|e| e.event_type() == EventType::WorkflowTaskCompleted)
        {
            break events;
        }
        assert!(Instant::now() < until, "the worker took no task in time");
        tokio::time::sleep(POLL).await;
    };
    let first_task = (events.iter())
        .position(|e| e.event_type() == EventType::WorkflowTaskStarted)
        .expect("a started task");
    let ahead: Vec<String> = events[..first_task].iter().filter_map(signalled).collect();
    let paths = numbers.map(|(name, _)| {
        let path = case.dir.path().join(format!("{name}.json"));
        path.to_str().expect("a UTF-8 path").to_owned()
    });
    assert!(
        ahead == paths || ahead == [paths[1].clone(), paths[0].clone()],
        "both changes do not stand ahead of the first task: {ahead:?}"
    );
    let (won, lost) = if ahead[0] == paths[0] {
        (numbers[0], numbers[1])
    } else {
        (numbers[1], numbers[0])
    };
    let at = rfc3339(time_of(&events[first_task]));

    let (status, printed) = case
        .allocated("won-again", &format!("{}.json", won.0), 0, until)
        .await;
    assert_eq!((status, printed.as_str()), (0, "allocation: version 1\n"));
    let (status, printed) = case
        .allocated("lost-again", &format!("{}.json", lost.0), 0, until)
        .await;
    let refused = "factory-runtime: expected version 0, the allocation stands at version 1\n";
    assert_eq!((status, printed.as_str()), (1, refused));

    let (status, printed) = case.allocation("allocation-behind", until).await;
    assert_eq!(status, 0, "{printed}");
    let written = fs::read_to_string(case.dir.path().join("out.json")).expect("read the read-out");
    assert_eq!(written, read_out(case.dir.path(), &at, won.0, won.1));

    let (status, printed) = case
        .allocated("rollback", &format!("{}.json", lost.0), 1, until)
        .await;
    assert_eq!((status, printed.as_str()), (0, "allocation: version 2\n"));
    case.names_none();
}

/// An allocation ended from outside, by a termination: `allocate` that expects version 0 and
/// one that expects version 1 each end at 1 with the line of an ended allocation, and
/// `allocation` ends at 1 with that line and writes nothing. Rejects a first change that starts
/// a new allocation behind an ended one while the engine keeps the closed run, and an ended
/// allocation read as no allocation or as no outcome.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_ended_allocation_refuses_each_change_and_its_read_out() {
    let mut case = Allocating::new("ended-allocation").await;
    let until = Instant::now() + BOUND;
    case.dir.write("limits.json", &limits("first", (2, 2, 60)));
    case.start_worker();
    let (status, printed) = case.allocated("first", "limits.json", 0, until).await;
    assert_eq!((status, printed.as_str()), (0, "allocation: version 1\n"));

    let handle = case.client.get_workflow_handle::<Allocation>(ALLOCATION_ID);
    let reason = "the case ends the allocation from outside";
    let options = WorkflowTerminateOptions::builder().reason(reason).build();
    handle
        .terminate(options)
        .await
        .expect("terminate the allocation");

    let ended = "factory-runtime: the allocation of this namespace has ended\n";
    for expect in [0, 1] {
        let log = format!("ended-{expect}");
        let (status, printed) = case.allocated(&log, "limits.json", expect, until).await;
        assert_eq!((status, printed.as_str()), (1, ended));
    }
    let (status, printed) = case.allocation("allocation-ended", until).await;
    assert_eq!((status, printed.as_str()), (1, ended));
    assert!(!case.dir.path().join("out.json").exists());
    case.names_none();
}
