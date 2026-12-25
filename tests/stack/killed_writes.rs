//! A worker killed over a write of the runtime's own that is open in its hands, a laying or the
//! reply, with a second worker beside it (issue 183). Each case holds the write open by
//! construction, with no seam in the program: a laying waits for the lock of its holder's
//! directory of instructions, which the case holds; the reply waits at its removal of the hold,
//! behind its result's publication, a system call that `strace` holds back in the first worker.
//! The second worker starts once the first has the write, so the kill falls on the write's one
//! worker. The made delay is [`PAST_THE_TIMEOUT`]. The earlier cases kill a worker over an
//! application, a read or no activity: they pass a laying and a reply that the engine holds as
//! started for 60 seconds. Four cases more hold a living worker: a read at its look-up of the
//! target's path and one at its thread's start, each inside the timeout and ahead of its
//! heartbeats, and a laying inside the first interval of its heartbeats and past two of them. One
//! case more kills a worker while its laying waits for its turn, ahead of its first heartbeat.

use super::driver::history;
use super::signals::attempt;
use super::*;

use temporalio_common::protos::temporal::api::enums::v1::{PendingActivityState, TimeoutType};

/// How long a write is held open ahead of the kill: past the heartbeat timeout of 3 seconds.
const PAST_THE_TIMEOUT: Duration = Duration::from_secs(4);

/// Whether the kernel lists the process `pid` as one that waits for a lock of `flock`.
pub(super) fn waits_for_a_lock(pid: &str) -> bool {
    let locks = fs::read_to_string("/proc/locks").expect("read the kernel's locks");
    locks.lines().any(|lock| {
        let fields: Vec<&str> = lock.split_whitespace().collect();
        matches!(fields[..], [_, "->", "FLOCK", _, _, waiter, ..] if waiter == pid)
    })
}

impl Case {
    fn worker_id(&self) -> String {
        let worker = self.worker.as_ref().expect("a worker runs");
        worker.child.id().to_string()
    }

    /// Starts the worker under `strace`, which holds back for `delay` the first call of `calls` on
    /// `path`, or on any where none is given, that each of its threads makes.
    pub(super) fn start_held(&mut self, calls: &str, path: Option<&Path>, delay: &str) {
        self.start_held_at(calls, path, delay, 1);
    }

    /// The same for the call number `nth` of `calls` on `path` that each of its threads makes.
    pub(super) fn start_held_at(
        &mut self,
        calls: &str,
        path: Option<&Path>,
        delay: &str,
        nth: u32,
    ) {
        let trace = format!("trace={calls}");
        let inject = format!("inject={calls}:delay_enter={delay}:when={nth}");
        let mut args = vec!["-f", "-qq", "--kill-on-exit", "--seccomp-bpf"];
        args.extend(["-o", "/dev/null"]);
        if let Some(path) = path {
            args.extend(["-P", path.to_str().expect("a UTF-8 path")]);
        }
        args.extend(["-e", &trace, "-e", &inject]);
        args.extend([env!("CARGO_BIN_EXE_factory-runtime"), "worker"]);
        args.extend(["--apply", "sh apply.sh", "--verify", "sh verify.sh"]);
        let strace = Path::new("strace");
        let (dir, namespace) = (self.dir.path(), &self.namespace);
        self.worker = Some(Process::start(strace, "worker", dir, namespace, &args));
    }

    /// Kills the worker, which holds the first attempt of `activity` open, once a second worker
    /// serves beside it and the attempt has stood open past the heartbeat timeout, and returns
    /// the moment behind the kill. An attempt that the engine gave up while its worker lived
    /// fails the case, as where the write has the timeout and sends no heartbeat.
    async fn kill_over(&mut self, id: &str, activity: &str, until: Instant) -> Instant {
        while attempt(self, id, activity).await != Some((1, true)) {
            assert!(Instant::now() < until, "no open {activity} in time");
            tokio::time::sleep(POLL).await;
        }
        let open = Instant::now();
        let first = self.worker.take();
        self.start_worker();
        while self.log("worker").matches(&serves(self)).count() < 2 {
            assert!(Instant::now() < until, "no second worker in time");
            tokio::time::sleep(POLL).await;
        }
        tokio::time::sleep_until((open + PAST_THE_TIMEOUT).into()).await;
        let held = attempt(self, id, activity).await;
        assert_eq!(held, Some((1, true)), "{activity} ahead of the kill");
        drop(first);
        Instant::now()
    }

    /// Holds that the last `activity` of the history missed its heartbeat at its first attempt
    /// and was completed at its second by the worker that runs.
    async fn taken_over(&self, id: &str, activity: &str) {
        let events = history(self, id).await;
        let scheduled = events.iter().rfind(|event| schedules(event, activity));
        let scheduled = scheduled.expect("the activity's schedule").event_id;
        let started = events.iter().find_map(|event| match &event.attributes {
            Some(Attributes::ActivityTaskStartedEventAttributes(started))
                if started.scheduled_event_id == scheduled =>
            {
                Some(started)
            }
            _ => None,
        });
        let started = started.expect("the activity's start");
        let missed = started.last_failure.as_ref().is_some_and(|failure| {
            matches!(&failure.failure_info, Some(FailureInfo::TimeoutFailureInfo(timeout))
                if timeout.timeout_type() == TimeoutType::Heartbeat)
        });
        assert!(missed, "the first attempt's end: {started:?}");
        let completed = events.iter().find_map(|event| match &event.attributes {
            Some(Attributes::ActivityTaskCompletedEventAttributes(completed))
                if completed.scheduled_event_id == scheduled =>
            {
                completed.identity.split('@').next()
            }
            _ => None,
        });
        let survivor = self.worker_id();
        assert_eq!((started.attempt, completed), (2, Some(survivor.as_str())));
    }
}

/// A worker killed over the open laying of the instruction of `name`, under the duty's deadline
/// of `duty` seconds and the request's of 40: the instruction comes to stand and the update
/// completes in that name inside 15 seconds of the kill.
async fn a_laying_goes_on(id: &str, name: &str, duty: u64) {
    let mut case = Case::without_worker(Some(&request(id, duty, 40)), None).await;
    let holder = case.path(&format!("assignments/{name}"));
    fs::create_dir_all(&holder).expect("make the holder's directory");
    let turn = fs::File::open(&holder).expect("open the holder's directory");
    turn.lock().expect("take the turn of its layings");
    case.start_worker();
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    while !waits_for_a_lock(&case.worker_id()) {
        assert!(Instant::now() < until, "no laying waits for its turn");
        tokio::time::sleep(POLL).await;
    }
    let assign = ActivityDefinition::name(&Activities::assign);
    let killed = case.kill_over(id, assign, until).await;
    drop(turn);

    let until = killed + Duration::from_secs(15);
    case.wait_for(&format!("assignments/{name}/{id}.md"), until)
        .await;
    assert!(case.answer(id, name, until).await.success());
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some(name));
    case.taken_over(id, assign).await;
}

/// The owner's laying: rejects one that the engine holds as started to the duty's deadline of 20
/// seconds, at which the duty goes to the successor and the owner is never asked.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_killed_over_the_owners_laying_leaves_it_to_the_worker_beside_it() {
    a_laying_goes_on("killed-over-laying", "ada", 20).await;
}

/// The successor's laying, behind the duty's deadline of 2 seconds: rejects one that the engine
/// holds as started to the request's deadline, at which the update fails at `assignment`.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_killed_over_the_successors_laying_leaves_it_to_the_worker_beside_it() {
    a_laying_goes_on("killed-over-handoff", "lin", 2).await;
}

/// The reply: a worker killed over it, its result published, leaves a result that reads
/// `completed`, and the update ends inside 10 seconds of the kill. Rejects a reply that the
/// engine holds as started for 60 seconds, over which `request` ends at status 3.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_killed_over_the_reply_leaves_it_to_the_worker_beside_it() {
    let id = "killed-over-reply";
    let mut case = Case::without_worker(Some(&request(id, 20, 30)), None).await;
    let hold = case.path("holds/result.json");
    case.start_held("/^unlink", Some(&hold), "60s");
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    case.wait_for("result.json", until).await;
    let reply = ActivityDefinition::name(&Activities::reply);
    let killed = case.kill_over(id, reply, until).await;
    assert!(hold.is_file(), "the first worker's reply removed its hold");

    let status = request.wait(killed + Duration::from_secs(10)).await;
    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.result(id).outcome, Outcome::Completed);
    case.taken_over(id, reply).await;
}

/// How long a call of a living worker is held in the cases of a read that keeps its attempt:
/// past two intervals of a heartbeat, inside the heartbeat timeout of 3 seconds.
const INSIDE_THE_TIMEOUT: &str = "2300ms";

/// A living worker keeps the read of the update `id` where `strace` holds the first call of
/// `calls` that each of its threads makes, on `path` where one is given, for
/// [`INSIDE_THE_TIMEOUT`], ahead of the read's heartbeats, and the verifier then waits a second,
/// so that the attempt stands open past its heartbeat timeout of 3 seconds: the engine's history
/// shows the read's one attempt started and, 3.3 seconds or longer behind its start, completed,
/// with no timeout of it, and the update completes.
async fn a_held_read_keeps_its_attempt(id: &str, calls: &str, path: Option<&str>) {
    let mut case = Case::without_worker(Some(&request(id, 20, 40)), None).await;
    fs::rename(case.path("verify.sh"), case.path("shipped-verify.sh")).expect("keep the verifier");
    let waiting = "#!/bin/sh\nsleep 1\nexec sh shipped-verify.sh \"$@\"\n";
    case.dir.write("verify.sh", waiting);
    let path = path.map(|name| case.path(name));
    case.start_held(calls, path.as_deref(), INSIDE_THE_TIMEOUT);
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    let status = request.wait(until).await;

    let events = history(&case, id).await;
    let read = ActivityDefinition::name(&Activities::verify);
    let scheduled = events.iter().find(|event| schedules(event, read));
    let scheduled = scheduled.expect("the read's schedule").event_id;
    let of_read = events.iter().filter_map(|event| {
        let by = match event.attributes.as_ref()? {
            Attributes::ActivityTaskStartedEventAttributes(start) => start.scheduled_event_id,
            Attributes::ActivityTaskCompletedEventAttributes(end) => end.scheduled_event_id,
            Attributes::ActivityTaskTimedOutEventAttributes(end) => end.scheduled_event_id,
            _ => return None,
        };
        let at = event.event_time.as_ref()?;
        (by == scheduled).then(|| (event.event_type(), stamp(at.seconds, at.nanos)))
    });
    let of_read: Vec<(EventType, i128)> = of_read.collect();
    let [(EventType::ActivityTaskStarted, began), (EventType::ActivityTaskCompleted, ended)] =
        of_read[..]
    else {
        panic!("the read's events: {of_read:?}");
    };
    let open = ended - began;
    assert!(open >= 3_300_000_000, "the read stood open for {open} ns");
    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.result(id).outcome, Outcome::Completed);
}

/// A read whose look-up of the target's path takes [`INSIDE_THE_TIMEOUT`], in its admission, by
/// [`a_held_read_keeps_its_attempt`]. Rejects a first heartbeat one interval behind the start of
/// the thread that heartbeats, 3.3 seconds behind the hand-over of the read's work, under which
/// the engine ends the read at 3 seconds.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_read_whose_paths_are_slow_to_look_up_keeps_its_attempt() {
    a_held_read_keeps_its_attempt("slow-look-up", "/^readlink", Some("dashboard")).await;
}

/// A read whose thread starts [`INSIDE_THE_TIMEOUT`] behind the hand-over of its work, as on a
/// worker whose host is busy: the hold falls on the call by which a thread takes its name, ahead
/// of the activity's first statement. Rejects a first heartbeat one interval behind that
/// statement, 3.3 seconds behind the hand-over as well.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_read_whose_thread_starts_late_keeps_its_attempt() {
    a_held_read_keeps_its_attempt("late-thread", "prctl", None).await;
}

/// How long the look-up of a laying's paths is held in the case of a write that ends inside the
/// first interval of its heartbeats, which is a second.
const INSIDE_THE_INTERVAL: &str = "400ms";

/// How long it is held in the case of a write that runs past two intervals of its heartbeats: it
/// ends inside the heartbeat timeout of 3 seconds, so the engine ends no attempt of a worker
/// that sends no heartbeat, and the readings alone tell of one.
const PAST_TWO_INTERVALS: &str = "2600ms";

/// A time of the engine's clock, `seconds` and `nanos`, in nanoseconds.
fn stamp(seconds: i64, nanos: i32) -> i128 {
    i128::from(seconds) * 1_000_000_000 + i128::from(nanos)
}

/// The laying of the update `id` where the engine describes it as started: its attempt's start,
/// by [`stamp`], and how far behind that start the last heartbeat stands that the engine
/// recorded, both of them times of the engine's clock, or `None` where it has recorded none.
async fn open_laying(case: &Case, id: &str) -> Option<(i128, Option<Duration>)> {
    let handle = case.client.get_workflow_handle::<TargetUpdate>(id);
    let described = handle.describe(WorkflowDescribeOptions::default()).await;
    let assign = ActivityDefinition::name(&Activities::assign);
    let pending = described.ok()?.raw_description.pending_activities;
    let open = pending.into_iter().find(|open| {
        let laying = open.activity_type.as_ref();
        let laying = laying.is_some_and(|kind| kind.name == assign);
        laying && open.state() == PendingActivityState::Started
    })?;
    let start = open.last_started_time.expect("a started attempt's start");
    let start = stamp(start.seconds, start.nanos);
    let beat = open.last_heartbeat_time.map(|beat| {
        let behind = u64::try_from(stamp(beat.seconds, beat.nanos) - start);
        Duration::from_nanos(behind.expect("a heartbeat behind its attempt's start"))
    });
    Some((start, beat))
}

/// What each description of the update `id` showed of its laying, open on a living worker whose
/// look-up of the target's path takes `held`: the heartbeat that [`open_laying`] reads, each
/// [`POLL`] until the instruction stands.
async fn heartbeats_of_a_held_laying(id: &str, held: &str) -> Vec<Option<Duration>> {
    let mut case = Case::without_worker(Some(&request(id, 20, 40)), None).await;
    case.start_held("/^readlink", Some(&case.path("dashboard")), held);
    let (duty, _) = case.deadlines();
    let (_request, started, _) = case.request();
    let mut shown = Vec::new();
    while !case.path(&format!("assignments/ada/{id}.md")).exists() {
        assert!(started.elapsed() < duty, "the laying did not end in time");
        shown.extend(open_laying(&case, id).await.map(|(_, beat)| beat));
        tokio::time::sleep(POLL).await;
    }
    shown
}

/// A laying whose look-up of the target's path takes [`INSIDE_THE_INTERVAL`] stands open that long
/// with no heartbeat that the engine recorded, and the instruction is laid: the engine counts the
/// heartbeat timeout from the attempt's start, so the first heartbeat comes an interval behind
/// it. Rejects a heartbeat at the attempt's start, which costs the engine one write of the
/// update's state to its database for each activity that heartbeats and tells it nothing that the
/// start has not told it.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_laying_that_ends_inside_its_first_interval_sends_no_heartbeat() {
    let shown = heartbeats_of_a_held_laying("short-laying", INSIDE_THE_INTERVAL).await;
    assert!(!shown.is_empty(), "no reading met the laying open");
    let beat = shown.iter().flatten().next();
    assert_eq!(beat, None, "a heartbeat inside the first interval");
}

/// A laying whose look-up of the target's path takes [`PAST_TWO_INTERVALS`] on a living worker
/// heartbeats each second behind its first one: counting the seconds of its attempt from its
/// start, the engine records no heartbeat inside the first, one inside the second, one inside the
/// third, and one inside each later one up to the last that shows any. Rejects a first heartbeat
/// that never comes or comes later than a second behind the start, which a write that ends
/// inside the timeout would hide, heartbeats that end behind the first, and a heartbeat at the
/// attempt's start.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_laying_past_two_intervals_heartbeats_in_each_second_behind_its_first() {
    let shown = heartbeats_of_a_held_laying("long-laying", PAST_TWO_INTERVALS).await;
    let beats = shown.iter().flatten().map(Duration::as_secs);
    let seconds: std::collections::BTreeSet<u64> = beats.collect();
    let last = seconds.last().copied().unwrap_or_default();
    let each = seconds.iter().copied().eq(1..=last);
    assert!(
        last >= 2 && each,
        "the attempt's seconds with a heartbeat: {seconds:?}"
    );
}

/// A worker killed ahead of its laying's first heartbeat loses the attempt to the heartbeat
/// timeout, which the engine counts from the attempt's start where it recorded no heartbeat: a
/// worker started behind the kill takes the second attempt, no sooner than 4 seconds behind the
/// first one's start, the timeout's 3 and the 1 second ahead of a second try, and the update
/// completes inside 15 seconds of the kill. Rejects an engine, or options of the laying, under
/// which an attempt with no heartbeat stands for its 60 seconds, and an attempt given up ahead of
/// its timeout.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_killed_ahead_of_its_layings_first_heartbeat_loses_the_attempt_at_the_timeout() {
    let (id, name) = ("killed-ahead-of-a-heartbeat", "ada");
    let mut case = Case::without_worker(Some(&request(id, 20, 40)), None).await;
    let holder = case.path(&format!("assignments/{name}"));
    fs::create_dir_all(&holder).expect("make the holder's directory");
    let turn = fs::File::open(&holder).expect("open the holder's directory");
    turn.lock().expect("take the turn of its layings");
    case.start_worker();
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    while !waits_for_a_lock(&case.worker_id()) {
        assert!(started.elapsed() < deadline, "no laying waits for its turn");
        tokio::time::sleep(POLL).await;
    }
    drop(case.worker.take());
    let killed = Instant::now();
    let open = open_laying(&case, id).await;
    let (first, beat) = open.expect("the laying open behind the kill");
    assert_eq!(beat, None, "a heartbeat ahead of the kill");
    drop(turn);
    case.start_worker();

    let until = killed + Duration::from_secs(15);
    case.wait_for(&format!("assignments/{name}/{id}.md"), until)
        .await;
    assert!(case.answer(id, name, until).await.success());
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.result(id).outcome, Outcome::Completed);
    let assign = ActivityDefinition::name(&Activities::assign);
    case.taken_over(id, assign).await;
    let events = history(&case, id).await;
    let second = events.iter().find_map(|event| match &event.attributes {
        Some(Attributes::ActivityTaskStartedEventAttributes(start)) if start.attempt == 2 => {
            event.event_time.as_ref()
        }
        _ => None,
    });
    let second = second.expect("the second attempt's start");
    let apart = stamp(second.seconds, second.nanos) - first;
    println!("the second attempt started {apart} ns behind the first");
    assert!(
        apart >= 4_000_000_000,
        "the attempts' starts: {apart} ns apart"
    );
}
