//! The turn of the allocation's history beside the stopped holder's case (issue #106): the head
//! takes over a run that the earlier build drove past the engine's suggestion, the engine refuses
//! a turn while a tell waits, and a run whose carried record does not read keeps its input. The
//! allocation runs on the product's own worker, and its changes and tells come from a client of
//! the case, by hand. The expectations come from the histories and from what the case sent.

use super::allocation::{limits, within};
use super::driver::count;
use super::replay::EARLIER;
use super::stopped_holder::{counted, counts, rests};
use super::*;
use factory_runtime::update::record::{Summary, WorkState};
use factory_runtime::workflow::{send_change, Allocation, Change, ALLOCATION_ID, ALLOCATION_QUEUE};
use futures::StreamExt;
use temporalio_client::WorkflowSignalOptions;
use temporalio_common::data_converters::RawValue;
use temporalio_common::protos::temporal::api::common::v1::Payload;
use temporalio_common::protos::temporal::api::enums::v1::WorkflowTaskFailedCause;

/// The bound of each case, the stack case's bound of the specification of scaling (R9).
const BOUND: Duration = Duration::from_secs(30);

/// The text `data` as one JSON payload.
pub(super) fn payload(data: String) -> RawValue {
    RawValue::new(vec![Payload {
        metadata: [("encoding".to_owned(), b"json/plain".to_vec())].into(),
        data: data.into_bytes(),
        ..Default::default()
    }])
}

/// The first tell of a made-up duty of `ada` in `scope`, idle and not to be moved.
fn tell(request: String, scope: &str) -> RawValue {
    payload(serde_json::to_string(&summary(request, scope, false)).expect("a summary encodes"))
}

/// The first summary of a made-up duty of `ada` in `scope`, idle, which moves where `may_move`.
pub(super) fn summary(request: String, scope: &str, may_move: bool) -> Summary {
    let now = SystemTime::now();
    Summary {
        request,
        number: 1,
        scope: scope.to_owned(),
        responsibility: "board".to_owned(),
        accepted_at: now,
        closes_by: now + Duration::from_secs(3600),
        holder: Some("ada".to_owned()),
        authority_version: 1,
        cause: Some("accepted".to_owned()),
        successor: Some("lin".to_owned()),
        state: "held".to_owned(),
        work_state: Some(WorkState::Idle),
        may_move,
    }
}

/// How many completed workflow tasks of `events` the engine handed its suggestion of a new
/// history.
fn suggested(events: &[HistoryEvent]) -> usize {
    let start = |event: &HistoryEvent| match &event.attributes {
        Some(Attributes::WorkflowTaskStartedEventAttributes(started)) => {
            started.suggest_continue_as_new
        }
        _ => false,
    };
    let completed = |pair: &&[HistoryEvent]| {
        start(&pair[0]) && pair[1].event_type() == EventType::WorkflowTaskCompleted
    };
    events.windows(2).filter(completed).count()
}

/// Whether a turn of the run of `events` was refused, since a signal waited.
fn refused(events: &[HistoryEvent]) -> bool {
    events.iter().any(|event| match &event.attributes {
        Some(Attributes::WorkflowTaskFailedEventAttributes(failed)) => {
            failed.cause() == WorkflowTaskFailedCause::UnhandledCommand
        }
        _ => false,
    })
}

/// The task queue on which the run of `events` was started.
fn queue(events: &[HistoryEvent]) -> &str {
    match &events[0].attributes {
        Some(Attributes::WorkflowExecutionStartedEventAttributes(start)) => {
            &start.task_queue.as_ref().expect("a task queue").name
        }
        _ => panic!("the history opens with no start"),
    }
}

impl Case {
    /// Starts the worker of the build `program`, which serves no duty.
    pub(super) fn serve(&self, program: &Path) -> Process {
        let args = ["worker", "--apply", "true", "--verify", "true"];
        Process::start(program, "worker", self.dir.path(), &self.namespace, &args)
    }

    /// Starts the allocation with the limits `text` by the worker and the `allocate` of the build
    /// `program`, and returns the worker that serves it and whether that build started it. A build
    /// with no such command ends at 2, and the head starts it. One ahead of `ask_seconds` refuses
    /// the entry by that field and takes it without: the run is then across a declared break
    /// (`docs/UPGRADING.md`). That build reads it out at version 1 and the head at 0, with no failed
    /// task, and the head's first change goes on in the same run.
    pub(super) async fn begun(
        &self,
        program: &Path,
        text: &str,
        until: Instant,
    ) -> (Process, bool) {
        let head = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));
        let mut worker = self.serve(program);
        let args = ["allocate", "--file", "limits.json", "--expect", "0"];
        let allocate = async |text: &str| {
            self.dir.write("limits.json", text);
            let (dir, name) = (self.dir.path(), "allocate");
            let mut run = Process::start(program, name, dir, &self.namespace, &args);
            run.wait(until).await.code()
        };
        let version = async || {
            let out = self.read_out("allocation", until).await;
            let out: serde_json::Value = serde_json::from_str(&out).expect("one JSON object");
            out["allocation_version"].as_u64()
        };
        let mut code = allocate(text).await;
        let broken = code == Some(1) && self.log("allocate").contains("`limits[0].ask_seconds`");
        if broken {
            code = allocate(&text.replace(", \"ask_seconds\": 60", "")).await;
            assert_eq!((code, version().await), (Some(0), Some(1)));
        } else if code == Some(0) {
            return (worker, true);
        }
        assert!(
            broken || code == Some(2),
            "{code:?}: {}",
            self.log("allocate")
        );
        worker.terminate();
        worker.wait(until).await;
        worker = self.serve(head);
        if broken {
            assert_eq!(
                version().await,
                Some(0),
                "the head's first read-out of the run"
            );
            println!("a declared break: version 1 under the earlier build reads 0 under the head");
        }
        self.dir.write("limits.json", text);
        let changed = self.allocated("change", "limits.json", 0, until).await;
        assert_eq!(changed, (0, "allocation: version 1\n".into()));
        (worker, false)
    }

    /// Sends a change that expects `expect`, whose limits name the key `reports`, `board`.
    async fn change(&self, expect: u64, until: Instant) {
        let path = "/factory/limits.json".to_owned();
        let text = limits("first", (2, 4, 60));
        let change = Change { path, text, expect };
        let sent = within(until, send_change(&self.client, &change)).await;
        assert_eq!(sent, Ok(()));
    }

    /// The allocation's runs from `first` on, once no workflow task of the last one stands open.
    async fn rested(&self, first: &str, until: Instant) -> Vec<Vec<HistoryEvent>> {
        loop {
            let runs = self.runs(first, until).await;
            if runs.last().is_some_and(|events| rests(events)) {
                return runs;
            }
            tokio::time::sleep(POLL).await;
        }
    }
}

/// The turn of a run that the earlier build drove past the engine's suggestion. The earlier
/// build's `allocate` starts the allocation, and its worker takes changes that expect another
/// version, each a signal that changes nothing, until a task of its was handed the suggestion, and
/// behind it a change that takes version 2; the record is read out and that worker is killed. The
/// head's worker takes the run over on the allocation's own queue, where the earlier build started
/// it: the next task, brought by one more change that changes nothing, turns it, the next run stands
/// on that queue as well, and the read-out behind the turn equals the one ahead. A build that starts
/// the run on the duties' queue of the earlier name is no earlier build for this case, since no
/// worker of the head serves such a run.
///
/// The case tells by the run alone whether one stands to take over. None does where the first
/// build turns by itself, as the head's does where `./check.sh` hands the case no earlier program,
/// nor where the earlier build started none that the head reads ([`Case::begun`]). The case says so in one line,
/// and holds that a run turned by itself and that the read-out behind the turn equals the one
/// ahead.
///
/// Then tells of made-up duties, 16 at a time with no rest between, reach the runs that follow,
/// until the engine has refused a turn since a tell waited and that run has turned at a later
/// task all the same. The read-out counts each duty that was told. A tell above the server's
/// bound of a signal's input, 2 MiB, is refused at the server, and the read-out behind it is the
/// one ahead of it.
///
/// Rejects a turn under no patch, whose replay turns at the earlier build's own first task with
/// a suggestion and loses the version taken behind it, one under a patch of one name, which
/// never turns such a run, one that puts the next run on another queue than the allocation's own, a
/// turn that drops the tells it did not read, and one that is not tried again.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_run_past_the_suggestion_turns_at_its_next_task_and_a_refused_turn_loses_no_tell() {
    let case = Case::allocating("turn-taken-over").await;
    let until = Instant::now() + BOUND;
    let head = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));
    let earlier = std::env::var_os(EARLIER).map(PathBuf::from);
    let first = earlier.as_deref().unwrap_or(head);
    let limits = limits("first", (2, 4, 60));
    let (mut worker, own) = case.begun(first, &limits, until).await;
    let none = match own {
        true => "the first worker's build turned its run",
        false => "the earlier build started no allocation that the head reads",
    };
    let first = case.current(until).await;
    let ahead = case.read_out("allocation", until).await;
    let runs = loop {
        case.change(9, until).await;
        let runs = case.rested(&first, until).await;
        if runs.len() > 1 || suggested(&runs[0]) > 0 {
            break runs;
        }
    };
    if runs.len() > 1 {
        println!("{none}: no run stands for the head to take over");
        assert_eq!(case.read_out("allocation", until).await, ahead);
    } else {
        case.change(1, until).await;
        let stood = case.rested(&first, until).await;
        assert_eq!((stood.len(), suggested(&stood[0])), (1, 2));
        let ahead = case.read_out("allocation", until).await;
        drop(worker);
        worker = case.serve(head);
        case.change(9, until).await;
        let turned = case.rested(&first, until).await;
        assert_eq!(turned.len(), 2, "the run did not turn at its next task");
        let tasks = |runs: &[Vec<_>]| count(&runs[0], EventType::WorkflowTaskCompleted);
        assert_eq!(tasks(&turned), tasks(&stood) + 1);
        assert_eq!(queue(&turned[1]), ALLOCATION_QUEUE);
        assert_eq!(case.read_out("allocation", until).await, ahead);
    }

    let allocation = case.client.get_workflow_handle::<Allocation>(ALLOCATION_ID);
    let send = |input| allocation.signal(Allocation::tell, input, WorkflowSignalOptions::default());
    let mut told = 0;
    loop {
        let tells = (told..told + 64).map(|n| send(tell(format!("made-{n}"), "reports")));
        let sends = futures::stream::iter(tells).buffer_unordered(16);
        for sent in within(until, sends.collect::<Vec<_>>()).await {
            sent.expect("send a tell");
        }
        told += 64;
        let runs = case.runs(&first, until).await;
        let (_, turned) = runs.split_last().expect("a run");
        if turned.iter().any(|events| refused(events)) {
            break;
        }
    }
    case.rested(&first, until).await;
    let read = case.read_out("allocation", until).await;
    assert_eq!(counted(&read), counts(&[("ada", "idle", told)]));

    let above = tell("made-above".to_owned(), &"s".repeat(2 * 1024 * 1024));
    let refusal = within(until, send(above)).await.expect_err("a refusal");
    let WorkflowInteractionError::Rpc(status) = &refusal else {
        panic!("the server took no part in the refusal: {refusal:?}");
    };
    assert_eq!(status.code(), tonic::Code::InvalidArgument, "{status}");
    assert_eq!(case.read_out("allocation", until).await, read);
    case.names_none();
    drop(worker);
}

/// A run whose carried record does not read. A client starts the allocation with the tree's
/// carried form under version 1, as a later build's turn would. The head's worker fails the
/// run's task by a message that names both versions, and the run stays open with its input as it
/// was; the same worker then lays the instruction of a duty. The engine gives no read-out of such a
/// run, so `allocate` ends at 3 with the line that says so, for a change that expects version 0
/// and for one that expects version 1, and the history holds no signal. Rejects a build that
/// starts such a run anew from an empty record or ends it, a worker that ends by it, and a change
/// sent behind a read that gave no read-out, a first one or a later one.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_run_whose_carried_record_does_not_read_stays_open_with_its_input() {
    let id = "carried-record";
    let mut case = Case::new(Some(&request(id, 20, 120)), None).await;
    let until = Instant::now() + BOUND;
    let carried = include_str!("../allocation/carried-v0.json");
    let later = carried.replacen("\"version\": 0", "\"version\": 1", 1);
    let options = WorkflowStartOptions::new(ALLOCATION_QUEUE, ALLOCATION_ID).build();
    let input = payload(later.clone());
    let started = (case.client).start_workflow(Allocation::run, input, options);
    within(until, started).await.expect("start the run");
    let (failed, events) = loop {
        let events = within(until, case.history(ALLOCATION_ID)).await;
        let failed = events.iter().find_map(|event| match &event.attributes {
            Some(Attributes::WorkflowTaskFailedEventAttributes(failed)) => failed.failure.clone(),
            _ => None,
        });
        if let Some(failed) = failed {
            break (failed.message, events);
        }
        tokio::time::sleep(POLL).await;
    };
    let named = "expected a carried record of version 0, found version 1";
    assert!(failed.contains(named), "{failed}");
    let _duty = case.request();
    case.instruction(id, "ada", until).await;
    let status = within(until, case.status(ALLOCATION_ID)).await;
    assert_eq!(status, WorkflowExecutionStatus::Running);
    let Some(Attributes::WorkflowExecutionStartedEventAttributes(start)) = &events[0].attributes
    else {
        panic!("the history opens with no start");
    };
    let input = start.input.as_ref().expect("the run's input");
    assert_eq!(input.payloads[0].data, later.into_bytes());

    case.dir.write("limits.json", &limits("first", (2, 4, 60)));
    let handle = case.client.get_workflow_handle::<Allocation>(ALLOCATION_ID);
    // From the task's third attempt on the engine refuses a read at once; ahead of it one waits.
    // With the worker gone in the second, no attempt runs in which the engine would hold a signal
    // back from the history.
    let mut attempt = 0;
    while attempt < 3 {
        tokio::time::sleep(POLL).await;
        let described = within(until, handle.describe(WorkflowDescribeOptions::default())).await;
        let described = described.expect("describe the allocation").raw_description;
        let task = described.pending_workflow_task.expect("the run's task");
        attempt = task.attempt;
        if attempt == 2 && task.started_time.is_some() {
            drop(case.worker.take());
        }
    }
    let line = "factory-runtime: the change has no outcome: the engine gave no read-out ahead of \
                it, and it was not sent; the same command again or allocation settles it\n";
    for expect in [0, 1] {
        let log = format!("allocate-{expect}");
        let unread = case.allocated(&log, "limits.json", expect, until).await;
        let events = within(until, case.history(ALLOCATION_ID)).await;
        let signals = count(&events, EventType::WorkflowExecutionSignaled);
        assert_eq!(
            (unread, signals),
            ((3, line.into()), 0),
            "expecting {expect}"
        );
    }
}
