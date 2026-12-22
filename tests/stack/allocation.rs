//! The allocation's two commands on the stack: two competing changes on a worker started last,
//! an allocation that no worker answers, and one that ended. Each case is a `Case` with a
//! directory and a namespace of its own and no request: the allocation needs no duty, and a change
//! moves none. Every expectation comes from the commands' statuses and printed lines, the
//! read-out's file, texts written here by hand and the allocation's history as the client reads
//! it.

use super::transfer::time_of;
use super::*;
use factory_runtime::update::rfc3339;
use factory_runtime::workflow::{send_change, Allocation, Change, ALLOCATION_ID};
use temporalio_client::{
    grpc::WorkflowService, tonic, WorkflowSignalOptions, WorkflowTerminateOptions,
};
use temporalio_common::data_converters::RawValue;
use temporalio_common::protos::temporal::api::common::v1::Payload;
use temporalio_common::protos::temporal::api::enums::v1::TaskQueueType;
use temporalio_common::protos::temporal::api::taskqueue::v1::TaskQueue;
use temporalio_common::protos::temporal::api::workflowservice::v1::DescribeTaskQueueRequest;

/// The bound of each case, the stack case's bound of the specification of scaling (R9).
const BOUND: Duration = Duration::from_secs(30);

/// The line of a change with no outcome, as the ticket words it.
const NO_OUTCOME: &str =
    "factory-runtime: no outcome in 15s; the same command again or allocation settles it\n";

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

/// The end of a client's `call`, which the case fails where it has not come at `until`.
async fn within<T>(until: Instant, call: impl std::future::Future<Output = T>) -> T {
    let ended = tokio::time::timeout_at(until.into(), call).await;
    ended.unwrap_or_else(|_| panic!("a call of the client did not end in time"))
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

impl Case {
    /// A case of the allocation: a directory and a namespace of its own, no request and no
    /// worker. Its worker's applier, `true`, runs for no duty.
    async fn allocating(name: &str) -> Case {
        let namespace = support::namespace(name);
        let client = support::client(&namespace).await;
        Case {
            worker: None,
            dir: TempDir::new(),
            namespace,
            client,
            applier: "true",
        }
    }

    /// Starts `allocate` on the file `name` that expects `expect`; its lines go to `<log>.log`.
    fn allocate(&self, log: &str, name: &str, expect: u64) -> Process {
        let file = self.path(name);
        let file = file.to_str().expect("a UTF-8 path");
        let expect = expect.to_string();
        self.start(log, &["allocate", "--file", file, "--expect", &expect])
    }

    /// Runs `allocate` to its end, and returns its status and its printed lines.
    async fn allocated(&self, log: &str, name: &str, expect: u64, until: Instant) -> (i32, String) {
        let status = self.allocate(log, name, expect).wait(until).await;
        (status.code().expect("a status"), self.log(log))
    }

    /// Runs `allocation --out out.json` to its end, and returns its status and its printed lines.
    async fn allocation(&self, log: &str, until: Instant) -> (i32, String) {
        let args = ["allocation", "--out", "out.json"];
        let status = self.start(log, &args).wait(until).await;
        (status.code().expect("a status"), self.log(log))
    }

    fn log(&self, name: &str) -> String {
        fs::read_to_string(self.path(&format!("{name}.log"))).expect("read a log")
    }

    /// Waits until the worker polls the task queue for workflow tasks, and fails the case where it
    /// does not at `until`.
    async fn polled(&self, until: Instant) {
        let request = DescribeTaskQueueRequest {
            namespace: self.namespace.clone(),
            task_queue: Some(TaskQueue {
                name: TASK_QUEUE.to_owned(),
                ..Default::default()
            }),
            task_queue_type: TaskQueueType::Workflow as i32,
            ..Default::default()
        };
        let mut client = self.client.clone();
        loop {
            let describe = client.describe_task_queue(tonic::Request::new(request.clone()));
            let described = within(until, describe)
                .await
                .expect("describe the task queue");
            if !described.into_inner().pollers.is_empty() {
                return;
            }
            assert!(Instant::now() < until, "the worker did not poll in time");
            tokio::time::sleep(POLL).await;
        }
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

/// Case 1 of ticket 102, two competing changes on a worker started last. Ahead of the first change
/// `allocation` ends at 1 and writes nothing, and a change that expects version 1 ends at 1 with
/// the allocation at version 0. With no worker, two changes that expect version 0, with different
/// limits, run side by side and each ends at 3. The worker starts, and one task judges both, as
/// the history shows: both signals stand ahead of its start, the case's arrangement, without
/// which it fails. The first in the history sent again ends at 0 at version 1, and the other sent
/// again at 1; the read-out equals the text written by hand of the first one's limits at version
/// 1, taken at that task's time, beside an empty actual; a further change that expects 1, with the
/// other's limits, ends at 0 at version 2, and that file sent again expecting 0 ends at 1. No
/// printed line and no file holds the allocation's id, the namespace or the task queue's name.
/// Rejects two competing changes both reported at 0, as a record that takes a change whatever
/// version it expects gives; no allocation read as no outcome; and an end at 0 on the limits
/// alone, with the version left out.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn of_two_changes_that_expect_version_0_one_stands_and_the_other_is_refused() {
    let mut case = Case::allocating("two-changes").await;
    let until = Instant::now() + BOUND;
    let numbers = [("first", (2, 2, 60)), ("second", (3, 1, 30))];
    for (name, held) in numbers {
        case.dir.write(&format!("{name}.json"), &limits(name, held));
    }
    let none = "factory-runtime: no allocation stands\n";
    assert_eq!(
        case.allocation("allocation-ahead", until).await,
        (1, none.into())
    );
    assert!(!case.path("out.json").exists());
    let at_0 = "factory-runtime: expected version 1, the allocation stands at version 0\n";
    let ahead = case.allocated("first-1", "first.json", 1, until).await;
    assert_eq!(ahead, (1, at_0.into()));

    let mut sent =
        numbers.map(|(name, _)| case.allocate(&format!("{name}-0"), &format!("{name}.json"), 0));
    for (process, (name, _)) in sent.iter_mut().zip(numbers) {
        let status = process.wait(until).await.code();
        assert_eq!(
            (status, case.log(&format!("{name}-0"))),
            (Some(3), NO_OUTCOME.into())
        );
    }

    case.start_worker();
    let events = loop {
        let events = within(until, case.history(ALLOCATION_ID)).await;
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
        let path = case.path(&format!("{name}.json"));
        path.to_str().expect("a UTF-8 path").to_owned()
    });
    let other_order = [paths[1].clone(), paths[0].clone()];
    assert!(
        ahead == paths || ahead == other_order,
        "both changes do not stand ahead of the first task: {ahead:?}"
    );
    let (won, lost) = if ahead[0] == paths[0] {
        (numbers[0], numbers[1])
    } else {
        (numbers[1], numbers[0])
    };
    let at = rfc3339(time_of(&events[first_task]));
    let (won_file, lost_file) = (format!("{}.json", won.0), format!("{}.json", lost.0));

    let again = case.allocated("won-again", &won_file, 0, until).await;
    assert_eq!(again, (0, "allocation: version 1\n".into()));
    let refused = "factory-runtime: expected version 0, the allocation stands at version 1\n";
    let again = case.allocated("lost-again", &lost_file, 0, until).await;
    assert_eq!(again, (1, refused.into()));

    let (status, printed) = case.allocation("allocation-behind", until).await;
    assert_eq!(status, 0, "{printed}");
    let written = fs::read_to_string(case.path("out.json")).expect("read the read-out");
    assert_eq!(written, read_out(case.dir.path(), &at, won.0, won.1));

    let rollback = case.allocated("rollback", &lost_file, 1, until).await;
    assert_eq!(rollback, (0, "allocation: version 2\n".into()));
    let refused = "factory-runtime: expected version 0, the allocation stands at version 2\n";
    let behind = case.allocated("lost-behind", &lost_file, 0, until).await;
    assert_eq!(behind, (1, refused.into()));
    case.names_none();
}

/// An allocation that no worker answers: a first change starts it with no worker, and
/// `allocation` ends at 1 behind its 15 seconds with the line of no worker and writes nothing.
/// Rejects an `allocation` whose read has no bound, and one that writes where no read-out came.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_allocation_that_no_worker_answers_writes_no_read_out() {
    let case = Case::allocating("unanswered-allocation").await;
    let until = Instant::now() + BOUND;
    let text = limits("first", (2, 2, 60));
    let path = case.dir.write("limits.json", &text);
    let path = path.to_str().expect("a UTF-8 path").to_owned();
    let change = Change {
        path,
        text,
        expect: 0,
    };
    let sent = within(until, send_change(&case.client, &change)).await;
    assert_eq!(sent, Some(()));
    let unanswered = "factory-runtime: no worker gave the allocation in 15s\n";
    let read = case.allocation("allocation", until).await;
    assert_eq!(read, (1, unanswered.into()));
    assert!(!case.path("out.json").exists());
    case.names_none();
}

/// An allocation that ended. With the worker polling and no change sent, `allocation` ends at 1
/// with no allocation standing; the first change starts the allocation, whose history opens with
/// that change's signal; a change's payload that does not read changes nothing and fails no task,
/// and a change that expects version 1 ends at 0 at version 2. Behind the allocation's end from
/// outside, by a termination, `allocate` that expects version 0 and one that expects version 2
/// each end at 1 with the line of an ended allocation, and `allocation` ends at 1 with that line
/// and writes nothing. Rejects an allocation started by the worker, a signal whose payload fails
/// the task, a first change that starts a new allocation behind an ended one while the engine
/// keeps the closed run, and an ended allocation read as no allocation or as no outcome.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_ended_allocation_refuses_each_change_and_its_read_out() {
    let mut case = Case::allocating("ended-allocation").await;
    let until = Instant::now() + BOUND;
    let file = case.dir.write("limits.json", &limits("first", (2, 2, 60)));
    case.start_worker();
    case.polled(until).await;
    let none = "factory-runtime: no allocation stands\n";
    assert_eq!(
        case.allocation("allocation-ahead", until).await,
        (1, none.into())
    );

    let first = case.allocated("first", "limits.json", 0, until).await;
    assert_eq!(first, (0, "allocation: version 1\n".into()));
    let events = within(until, case.history(ALLOCATION_ID)).await;
    let opened: Vec<EventType> = events
        .iter()
        .take(2)
        .map(HistoryEvent::event_type)
        .collect();
    let started = [
        EventType::WorkflowExecutionStarted,
        EventType::WorkflowExecutionSignaled,
    ];
    assert_eq!(
        opened, started,
        "the allocation's run opened with no change"
    );
    assert_eq!(signalled(&events[1]).as_deref(), file.to_str());

    let handle = case.client.get_workflow_handle::<Allocation>(ALLOCATION_ID);
    let payload = Payload {
        metadata: [("encoding".to_owned(), b"json/plain".to_vec())].into(),
        data: b"no change".to_vec(),
        ..Default::default()
    };
    let unread = RawValue::new(vec![payload]);
    let options = WorkflowSignalOptions::default();
    let signal = handle.signal(Allocation::change, unread, options);
    within(until, signal).await.expect("send the payload");
    let second = case.allocated("second", "limits.json", 1, until).await;
    assert_eq!(second, (0, "allocation: version 2\n".into()));
    let failed = |e: &HistoryEvent| e.event_type() == EventType::WorkflowTaskFailed;
    let events = within(until, case.history(ALLOCATION_ID)).await;
    assert!(!events.iter().any(failed), "a task failed");

    let reason = "the case ends the allocation from outside";
    let options = WorkflowTerminateOptions::builder().reason(reason).build();
    let terminate = handle.terminate(options);
    within(until, terminate)
        .await
        .expect("terminate the allocation");
    let ended = "factory-runtime: the allocation of this namespace has ended\n";
    for expect in [0, 2] {
        let log = format!("ended-{expect}");
        let refused = case.allocated(&log, "limits.json", expect, until).await;
        assert_eq!(refused, (1, ended.into()));
    }
    assert_eq!(
        case.allocation("allocation-ended", until).await,
        (1, ended.into())
    );
    assert!(!case.path("out.json").exists());
    case.names_none();
}
