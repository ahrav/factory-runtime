//! The turn of the allocation's history beside the stopped holder's case (issue #106): the head
//! takes over a run that the earlier build drove past the engine's suggestion, the engine refuses
//! a turn while a tell waits, a run carried back to a build with no turn or no driver is served
//! again, and a run whose carried record does not read keeps its input. The allocation runs on the
//! product's own
//! worker; its changes and the tells of made-up duties come from a client of the case, by hand. The
//! expectations come from the histories and from what the case sent.

use super::allocation::{limits, within};
use super::driver::count;
use super::replay::{failed_task, EARLIER};
use super::stopped_holder::{counted, counts, rests};
use super::*;
use factory_runtime::update::record::{Summary, WorkState};
use factory_runtime::workflow::{send_change, Allocation, Change, ALLOCATION_ID, ALLOCATION_QUEUE};
use futures::StreamExt;
use serde_json::{json, Value};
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
pub(super) fn payload(data: String) -> RawValue {
    RawValue::new(vec![Payload {
        metadata: [("encoding".to_owned(), b"json/plain".to_vec())].into(),
        data: data.into_bytes(),
        ..Default::default()
    }])
}

/// A limits' file with no entry, which every build of the allocation reads, and the directory of its
/// instructions, `leads-<name>`.
pub(super) fn no_entry(name: &str) -> String {
    format!("{{\"version\": 0, \"instructions\": \"leads-{name}\", \"limits\": []}}\n")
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

/// The standing version of the allocation's read-out `read`.
fn version_of(read: &str) -> Option<u64> {
    let out: Value = serde_json::from_str(read).expect("the read-out is one JSON object");
    out["allocation_version"].as_u64()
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
        let version = async || version_of(&self.read_out("allocation", until).await);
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

    /// Sends a change of 1.5 MB that expects another version, so it changes nothing.
    async fn large(&self, until: Instant) {
        let (path, text) = ("/factory/limits.json".to_owned(), "x".repeat(1_500_000));
        let expect = 9;
        let large = Change { path, text, expect };
        let sent = within(until, send_change(&self.client, &large)).await;
        assert_eq!(sent, Ok(()));
    }

    /// Has `allocate` take `version` by a file of its own, whose limits no other version states.
    async fn take(&self, version: u64, until: Instant) {
        let name = format!("limits-{version}.json");
        let text = limits(&version.to_string(), (version, 4, 60));
        self.dir.write(&name, &text);
        let ended = self.allocated(&name, &name, version - 1, until).await;
        assert_eq!(ended, (0, format!("allocation: version {version}\n")));
    }

    /// Holds by hand the versions to `version`, its limits, and an idle duty of `ada` where `told`.
    fn holds(&self, read: &str, version: u64, told: bool) {
        let out: Value = serde_json::from_str(read).expect("the read-out is one JSON object");
        let versions = out["versions"].as_array().expect("the versions").iter();
        let numbers = versions.map(|taken| taken["version"].as_u64());
        assert!(numbers.eq((1..=version).map(Some)), "{read}");
        let limits = json!([{"scope": "reports", "responsibility": "board",
            "leads_at_most": version, "held_at_most": 4, "spare_seconds": 60, "ask_seconds": 60}]);
        let leads = self.path(&format!("leads-{version}"));
        assert_eq!(
            out["requested"],
            json!({"instructions": leads, "limits": limits})
        );
        let duty = told.then(|| counts(&[("ada", "idle", 1)]));
        assert_eq!(out.get("actual").map(|_| counted(read)), duty);
    }

    /// How many events `kind` the run `run` holds, behind which no turn came.
    async fn held(&self, run: &str, kind: EventType, until: Instant) -> usize {
        let runs = self.runs(run, until).await;
        assert_eq!(runs.len(), 1, "a further turn came between");
        count(&runs[0], kind)
    }

    /// Sends the tell of one made-up duty of `ada`, whose end lies an hour ahead.
    async fn tells(&self, until: Instant) {
        let handle = self.client.get_workflow_handle::<Allocation>(ALLOCATION_ID);
        let made = tell("made-duty".to_owned(), "reports");
        let sent = handle.signal(Allocation::tell, made, WorkflowSignalOptions::default());
        within(until, sent).await.expect("send a tell");
    }

    /// Whether the build `alone` holds the turn, whether it holds the driver, and whether it reads
    /// the head's limits: a run that no other build serves turns past the engine's suggestion or does
    /// not, has a timer for the end of the duty it is told of or has none, and takes version 1 or,
    /// where the build refuses `ask_seconds`, stays at 0.
    async fn turns_drives_and_reads(&self, alone: &Path, until: Instant) -> (bool, bool, bool) {
        let _worker = self.serve(alone);
        self.change(0, until).await;
        self.tells(until).await;
        let first = self.current(until).await;
        loop {
            self.large(until).await;
            let runs = self.rested(&first, until).await;
            if runs.len() > 1 || suggested(&runs[0]) > 0 {
                let drives = count(&runs[0], EventType::TimerStarted) > 0;
                let reads = version_of(&self.read_out("control", until).await) == Some(1);
                return (runs.len() > 1, drives, reads);
            }
        }
    }

    /// Hands `run`, which stands at `version` with no worker, to the build `to` and back to the
    /// head: `to` gives the read-out `owed` and takes the next version by a completed task, with no
    /// failed one, and the head then counts the duty at that version. Where `owed` counts no duty,
    /// one tells while `to` serves. Where `to` does not read the head's limits, by `reads`, the run is
    /// across the third declared break: `to` completes a task and reads version 0 out, with no failed
    /// task, and the head then gives the read-out `owed`.
    async fn crosses(
        &self,
        (to, reads): (&Path, bool),
        run: &str,
        owed: &str,
        version: u64,
        until: Instant,
    ) {
        let tasks = async |end| self.held(run, end, until).await;
        let stood = tasks(EventType::WorkflowTaskCompleted).await;
        let fell = tasks(EventType::WorkflowTaskFailed).await;
        let mut worker = self.serve(to);
        if reads {
            assert_eq!(self.read_out("back", until).await, owed);
            self.take(version + 1, until).await;
            let out: Value = serde_json::from_str(owed).expect("the read-out is one JSON object");
            if out.get("actual").is_none() {
                self.tells(until).await;
                self.rested(run, until).await;
            }
        } else {
            self.change(9, until).await;
            self.rested(run, until).await;
            let back = self.read_out("back", until).await;
            assert_eq!(version_of(&back), Some(0), "{back}");
            println!("a declared break: version {version} reads 0 under the earlier build");
        }
        worker.terminate();
        assert!(worker.wait(until).await.success(), "the earlier worker");
        assert!(tasks(EventType::WorkflowTaskCompleted).await > stood);
        assert_eq!(tasks(EventType::WorkflowTaskFailed).await, fell);
        let _worker = self.serve(Path::new(env!("CARGO_BIN_EXE_factory-runtime")));
        let forth = self.read_out("forth", until).await;
        match reads {
            true => self.holds(&forth, version + 1, true),
            false => assert_eq!(forth, owed),
        }
    }
}

/// The turn of a run that the earlier build drove past the engine's suggestion, under limits with no
/// entry. The earlier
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
    let (mut worker, own) = case.begun(first, &no_entry("first"), until).await;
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
        case.dir.write("second.json", &no_entry("second"));
        let taken = case.allocated("second", "second.json", 1, until).await;
        assert_eq!(taken, (0, "allocation: version 2\n".into()));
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

/// An allocation carried back to a build with no turn or no driver, and forth again
/// (`docs/UPGRADING.md`, the three declared breaks). Under the head a first change starts the
/// allocation, and changes that expect
/// another version, of 1.5 MB each, pass the engine's own suggestion of a new history by its bytes
/// and turn the run once. Behind the turn a change takes version 2, and a duty of `ada` that tells
/// stands idle, by hand the one duty of the read-out, which the case keeps; for its end the driver
/// starts the run's timer. The head's worker
/// stops, and one of the earlier build serves the namespace: the run's next task, brought by a
/// change that changes nothing, fails, at the carried form of a build with no turn or of one that
/// refuses the `ask_seconds` of the limits in it, or else at what the driver commanded. At its third
/// attempt the head's `allocation` ends at 1 and
/// writes nothing, and its `allocate` at 3, each with a line of its own; behind them that
/// worker lays the instruction of a second duty inside [`BOUND`]. That worker stops, and the head's
/// serves again: once the task completes, the read-out is the one kept, byte for byte, so it holds
/// nothing of the second duty, whose request lacks `tell`, a field that such a build refuses; and a
/// change that expects version 2 is taken. The case takes twice [`BOUND`]: the engine learns of a
/// task's first failure alone and waits out the 10 seconds of each further attempt.
///
/// It needs an earlier build with the allocation on its own queue. One with no turn is `main` at
/// `2c316bbdd73d1a7ce9db05788886c29b60fdab47`, which `FACTORY_RUNTIME_REPLAY_BASE` names to
/// `./check.sh`. A control run that the earlier build alone serves past the suggestion tells which
/// build stands, by whether it turned, whether its history holds a timer behind the tell of a
/// duty and whether it took the head's limits, and the case prints it. One with all three owes the
/// carried run [`Case::crosses`].
///
/// A run that has not turned crosses the same way ahead of that. A build with the driver owes the
/// read-out that counts the duty; one with none takes the run ahead of any duty, so ahead of any
/// command of the driver, and the duty tells while that build serves. One that refuses `ask_seconds`
/// owes version 0 and no failed task, and the head behind it the read-out that stood.
///
/// Rejects a head that loses a change or a duty's tell taken ahead of the way back, one that
/// cannot serve a run again behind an earlier build's failed tasks, and a way back on which the
/// laying of a duty's instruction stops; and a turn that loses the limits or a version's moment.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_run_carried_back_waits_whole_and_is_served_again() {
    use EventType::{WorkflowTaskCompleted, WorkflowTaskFailed};
    let Some(earlier) = std::env::var_os(EARLIER).map(PathBuf::from) else {
        println!("no earlier build was handed in {EARLIER}: the case holds nothing");
        return;
    };
    let case = Case::allocating("carried-back").await;
    let control = Case::allocating("carried-back-control").await;
    let until = Instant::now() + 2 * BOUND;
    let (turns, drives, reads) = control.turns_drives_and_reads(&earlier, until).await;
    println!(
        "the earlier build holds the turn: {turns}, the driver: {drives}, `ask_seconds`: {reads}"
    );
    let head = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));

    let unturned = Case::allocating("not-turned").await;
    let mut worker = unturned.serve(head);
    unturned.take(1, until).await;
    let run = unturned.current(until).await;
    let mut owed = unturned.read_out("untold", until).await;
    unturned.holds(&owed, 1, false);
    let idle = |told: &Summary| told.work_state == Some(WorkState::Idle);
    let _counted = drives.then(|| unturned.duty("telling-duty", "ada", true));
    if drives {
        unturned.instruction("telling-duty", "ada", until).await;
        unturned.told("telling-duty", until, idle).await;
        owed = unturned.read_out("counted", until).await;
        unturned.holds(&owed, 1, true);
    }
    worker.terminate();
    assert!(worker.wait(until).await.success(), "the head's worker");
    let to = (earlier.as_path(), reads);
    unturned.crosses(to, &run, &owed, 1, until).await;

    let mut worker = case.serve(head);
    case.take(1, until).await;
    let first = case.current(until).await;
    let ahead = case.read_out("ahead", until).await;
    let mut runs = 1;
    while runs == 1 {
        case.large(until).await;
        runs = case.rested(&first, until).await.len();
    }
    assert_eq!(runs, 2);
    let second = case.current(until).await;
    let behind = case.read_out("behind", until).await;
    assert_eq!(behind, ahead, "the read-outs on the two sides of the turn");
    case.take(2, until).await;
    let _telling = case.duty("telling-duty", "ada", true);
    case.instruction("telling-duty", "ada", until).await;
    case.told("telling-duty", until, idle).await;
    let kept = case.read_out("kept", until).await;
    case.holds(&kept, 2, true);

    worker.terminate();
    assert!(worker.wait(until).await.success(), "the head's worker");
    let tasks = async |end| case.held(&second, end, until).await;
    let stood = tasks(WorkflowTaskCompleted).await;
    let fell = tasks(WorkflowTaskFailed).await;
    fs::remove_file(case.path("out.json")).expect("remove the read-out");
    let signals = tasks(EventType::WorkflowExecutionSignaled).await;
    if turns && drives && reads {
        return case.crosses(to, &second, &kept, 2, until).await;
    }
    worker = case.serve(&earlier);
    case.change(9, until).await;
    while tasks(WorkflowTaskFailed).await == fell {
        let completed = tasks(WorkflowTaskCompleted).await;
        assert_eq!(completed, stood, "the earlier build completed it");
        tokio::time::sleep(POLL).await;
    }
    let failed = failed_task(&case.runs(&second, until).await[0]).expect("a failed task");
    let cause = match (turns, reads) {
        (true, true) => {
            "NON_DETERMINISTIC_ERROR: [TMPRL1100] Nondeterminism error: Non-deprecated patch \
             marker encountered for change allocation-driver-"
        }
        (true, false) => {
            "WORKFLOW_WORKER_UNHANDLED_FAILURE: Workflow function panicked: the carried record does \
             not read: field `limits[0].ask_seconds`: unknown field"
        }
        (false, _) => "WORKFLOW_WORKER_UNHANDLED_FAILURE: Failed to create workflow",
    };
    assert!(failed.contains(cause), "{failed}");
    while case.pending(until).await.attempt < 3 {
        tokio::time::sleep(POLL).await;
    }
    let (status, line) = case.allocation("back", until).await;
    let own = line.starts_with("factory-runtime: ") && line.lines().count() == 1;
    assert!(status == 1 && own, "allocation ended at {status}: {line}");
    assert!(!case.path("out.json").exists());
    let change = case.allocated("unsent", "limits-2.json", 2, until).await;
    assert_eq!(change, (3, UNSENT.into()));
    let _silent = case.duty("silent-duty", "ada", false);
    let soon = until.min(Instant::now() + BOUND);
    let laid = case.instruction("silent-duty", "ada", soon).await;
    let answer = "factory-runtime answer --request silent-duty --as ada --authority 1\n";
    assert!(laid.contains("\n- request: silent-duty\n") && laid.contains(answer));

    worker.terminate();
    assert!(worker.wait(until).await.success(), "the earlier worker");
    let stood = tasks(WorkflowTaskCompleted).await;
    worker = case.serve(head);
    while tasks(WorkflowTaskCompleted).await == stood {
        tokio::time::sleep(POLL).await;
    }
    let sent = tasks(EventType::WorkflowExecutionSignaled).await - signals;
    assert_eq!(sent, 1, "the refused command sent its change");
    assert_eq!(case.read_out("forth", until).await, kept);
    case.take(3, until).await;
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
