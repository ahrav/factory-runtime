//! The turn of the allocation's history beside the stopped holder's case (issue #106): the head
//! takes over a run that the earlier build drove past the engine's suggestion, the engine refuses
//! a turn while a tell waits, a run carried back to a build with no turn is served again, and a run
//! whose carried record does not read keeps its input. The allocation runs on the product's own
//! worker; its changes and the tells of made-up duties come from a client of the case, by hand. The
//! expectations come from the histories and from what the case sent.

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
use temporalio_common::protos::temporal::api::workflow::v1::PendingWorkflowTaskInfo;

/// The bound of each case but the one carried back, which takes twice it: the stack case's bound of
/// the specification of scaling (R9).
const BOUND: Duration = Duration::from_secs(30);

/// The line of `allocate` where the engine gave no read-out ahead of its change (README, "The
/// allocation").
const UNSENT: &str = "factory-runtime: the change has no outcome: the engine gave no read-out \
                      ahead of it, and it was not sent; the same command again or allocation \
                      settles it\n";

/// The text `data` as one JSON payload.
fn payload(data: String) -> RawValue {
    RawValue::new(vec![Payload {
        metadata: [("encoding".to_owned(), b"json/plain".to_vec())].into(),
        data: data.into_bytes(),
        ..Default::default()
    }])
}

/// The first tell of a made-up duty of `ada` in `scope`, idle and not to be moved.
fn tell(request: String, scope: &str) -> RawValue {
    let now = SystemTime::now();
    let summary = Summary {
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
        may_move: false,
    };
    payload(serde_json::to_string(&summary).expect("a summary encodes"))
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
    /// Starts the worker of the build `program`, whose two commands, `true`, run for no duty.
    fn serve(&self, program: &Path) -> Process {
        let args = ["worker", "--apply", "true", "--verify", "true"];
        Process::start(program, "worker", self.dir.path(), &self.namespace, &args)
    }

    /// Sends a change that expects `expect`, whose limits name the key `reports`, `board`.
    async fn change(&self, expect: u64, until: Instant) {
        let path = "/factory/limits.json".to_owned();
        let text = limits("first", (2, 4, 60));
        let change = Change { path, text, expect };
        let sent = within(until, send_change(&self.client, &change)).await;
        assert_eq!(sent, Ok(()));
    }

    /// The allocation's open workflow task with its attempt: from the third on the engine refuses
    /// a read at once.
    async fn pending(&self, until: Instant) -> PendingWorkflowTaskInfo {
        let handle = self.client.get_workflow_handle::<Allocation>(ALLOCATION_ID);
        let described = within(until, handle.describe(WorkflowDescribeOptions::default())).await;
        let described = described.expect("describe the allocation").raw_description;
        described.pending_workflow_task.expect("the run's task")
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
/// nor where the earlier build has no `allocate` and started none. The case says so in one line,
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
    let mut worker = case.serve(earlier.as_deref().unwrap_or(head));
    case.dir.write("limits.json", &limits("first", (2, 4, 60)));
    let args = ["allocate", "--file", "limits.json", "--expect", "0"];
    let program = earlier.as_deref().unwrap_or(head);
    let mut allocate = Process::start(program, "allocate", case.dir.path(), &case.namespace, &args);
    let mut none = "the first worker's build turned its run";
    if !allocate.wait(until).await.success() {
        none = "the earlier build started no allocation";
        drop(worker);
        worker = case.serve(head);
        case.change(0, until).await;
    }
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

/// An allocation carried back to a build with no turn, and forth again (`docs/UPGRADING.md`, the
/// declared break). Under the head a first change starts the allocation, and changes that expect
/// another version, of 1.5 MB each, pass the engine's own suggestion of a new history by its bytes
/// and turn the run once. Behind the turn a change takes version 2, and a duty of `ada` that tells
/// stands idle, by hand the one duty of the read-out, which the case keeps. The head's worker
/// stops, and one of the earlier build serves the namespace: the run's next task, brought by a
/// change that changes nothing, fails. At its third attempt the head's `allocation` ends at 1 and
/// writes nothing, and its `allocate` at 3, each with the line of a refused read; behind them that
/// worker lays the instruction of a second duty inside [`BOUND`]. That worker stops, and the head's
/// serves again: once the task completes, the read-out is the one kept, byte for byte, so it holds
/// nothing of the second duty, whose request lacks `tell`, a field that such a build refuses; and a
/// change that expects version 2 is taken. The case takes twice [`BOUND`]: the engine learns of a
/// task's first failure alone and waits out the 10 seconds of each further attempt.
///
/// It needs an earlier build with the allocation on its own queue and with no turn, as `main` at
/// `2c316bbdd73d1a7ce9db05788886c29b60fdab47`, which `FACTORY_RUNTIME_REPLAY_BASE` names to
/// `./check.sh`. The run alone tells: where the earlier build completes the task, it holds the
/// turn, and the case says so in one line and holds its read-out to the one kept.
///
/// Rejects a head that loses a change or a duty's tell taken ahead of the way back, one that
/// cannot serve a run again behind an earlier build's failed tasks, and a way back on which the
/// laying of a duty's instruction stops.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_run_carried_back_waits_whole_and_is_served_again() {
    use EventType::{WorkflowTaskCompleted, WorkflowTaskFailed};
    let Some(earlier) = std::env::var_os(EARLIER).map(PathBuf::from) else {
        println!("no earlier build was handed in {EARLIER}: the case holds nothing");
        return;
    };
    let case = Case::allocating("carried-back").await;
    let until = Instant::now() + 2 * BOUND;
    let head = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));
    let mut worker = case.serve(head);
    case.dir.write("limits.json", &limits("first", (2, 4, 60)));
    let taken = |version| (0, format!("allocation: version {version}\n"));
    let started = case.allocated("start", "limits.json", 0, until).await;
    assert_eq!(started, taken(1));
    let first = case.current(until).await;
    let (path, text) = ("/factory/limits.json".to_owned(), "x".repeat(1_500_000));
    let expect = 9;
    let large = Change { path, text, expect };
    let mut runs = 1;
    while runs == 1 {
        let sent = within(until, send_change(&case.client, &large)).await;
        assert_eq!(sent, Ok(()));
        runs = case.rested(&first, until).await.len();
    }
    assert_eq!(runs, 2);
    let behind = case.allocated("behind", "limits.json", 1, until).await;
    assert_eq!(behind, taken(2), "the change behind the turn");
    let _telling = case.duty("telling-duty", "ada", true);
    case.instruction("telling-duty", "ada", until).await;
    let idle = |told: &Summary| told.work_state == Some(WorkState::Idle);
    case.told("telling-duty", until, idle).await;
    let kept = case.read_out("kept", until).await;
    assert_eq!(counted(&kept), counts(&[("ada", "idle", 1)]));

    let second = case.current(until).await;
    let tasks = async |end| count(&case.runs(&second, until).await[0], end);
    let stood = tasks(WorkflowTaskCompleted).await;
    let fell = tasks(WorkflowTaskFailed).await;
    fs::remove_file(case.path("out.json")).expect("remove the read-out");
    worker.terminate();
    assert!(worker.wait(until).await.success(), "the head's worker");
    worker = case.serve(&earlier);
    case.change(9, until).await;
    while tasks(WorkflowTaskFailed).await == fell {
        if tasks(WorkflowTaskCompleted).await > stood {
            println!("the earlier build holds the turn and serves the run: nothing stands to show");
            assert_eq!(case.read_out("served", until).await, kept);
            return;
        }
        tokio::time::sleep(POLL).await;
    }
    while case.pending(until).await.attempt < 3 {
        tokio::time::sleep(POLL).await;
    }
    let read = case.allocation("back", until).await;
    let unread = "factory-runtime: the engine gave no read-out of the allocation\n";
    assert_eq!(read, (1, unread.into()));
    assert!(!case.path("out.json").exists());
    let change = case.allocated("back-change", "limits.json", 2, until).await;
    assert_eq!(change, (3, UNSENT.into()));
    let _silent = case.duty("silent-duty", "ada", false);
    let soon = until.min(Instant::now() + BOUND);
    case.instruction("silent-duty", "ada", soon).await;

    worker.terminate();
    assert!(worker.wait(until).await.success(), "the earlier worker");
    worker = case.serve(head);
    while tasks(WorkflowTaskCompleted).await == stood {
        tokio::time::sleep(POLL).await;
    }
    assert_eq!(case.read_out("forth", until).await, kept);
    let last = case.allocated("last", "limits.json", 2, until).await;
    assert_eq!(last, taken(3));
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
    // Ahead of the third attempt, whose number [`Case::pending`] gives, a read waits.
    // With the worker gone in the second, no attempt runs in which the engine would hold a signal
    // back from the history.
    let mut attempt = 0;
    while attempt < 3 || case.worker.is_some() {
        tokio::time::sleep(POLL).await;
        let task = case.pending(until).await;
        attempt = task.attempt;
        if attempt > 1 && task.started_time.is_some() {
            drop(case.worker.take());
            attempt = 0; // Look on until this attempt has ended, also where it is a later one.
        }
    }
    for expect in [0, 1] {
        let log = format!("allocate-{expect}");
        let unread = case.allocated(&log, "limits.json", expect, until).await;
        let events = within(until, case.history(ALLOCATION_ID)).await;
        let signals = count(&events, EventType::WorkflowExecutionSignaled);
        assert_eq!(
            (unread, signals),
            ((3, UNSENT.into()), 0),
            "expecting {expect}"
        );
    }
}
