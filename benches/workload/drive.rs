//! The driver of one run on the stack that `./check.sh` starts: a namespace and a worker of the
//! run's own, the updates' directories, the open arrivals, the scripted owner, the wait for the
//! results and the histories. The worker is the binary's `worker` subcommand as a child process
//! on the example's applier and verifier; requests and answers go by the library calls behind
//! `request` and `answer`, on one client.
//!
//! The run works in a directory of its own making under the system's temporary directory, which
//! the caller trusts as `docs/TRUST.md` states, and removes it and its processes on every return.

use std::collections::BTreeMap;
use std::fs;
use std::future::Future;
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use factory_runtime::checkpoint::sha256;
use factory_runtime::connection::Target;
use factory_runtime::update::{read_text, shown, Outcome, Request};
use factory_runtime::workflow::{self, Activities, TargetUpdate};
use serde_json::{json, Map, Value};
use temporalio_client::errors::WorkflowInteractionError;
use temporalio_client::grpc::WorkflowService;
use temporalio_client::{tonic, Client, RegisterNamespaceOptions, WorkflowFetchHistoryOptions};
use temporalio_common::protos::temporal::api::enums::v1::EventType;
use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;
use temporalio_common::protos::temporal::api::history::v1::HistoryEvent;
use temporalio_common::ActivityDefinition;

use crate::meter::{children, stat, Cpu, End, Meter, Stack};
use crate::record::{
    accepted_late, in_place, line, oracle, plain, unmoved, untimed, Fault, Kind, Run, Times,
    Update, Window, WORKER_OWN_CPU_MS,
};
use crate::rules::{
    drift, send_at, CLOCK_MS, GRACE_SECONDS, GROUPS, KILL_MS, LOAD_ANSWER_MS, METER_MS,
};

/// How often the owner, the waits and the reading of a history look again.
pub const POLL: Duration = Duration::from_millis(10);

/// How long a script that outlived its worker has to end behind its kill.
const STOP: Duration = Duration::from_secs(5);

/// Why a script of the run outlived it unstopped, or its work directory stays: a fault of it.
static SURVIVOR: OnceLock<String> = OnceLock::new();

pub fn survivor() -> Option<String> {
    SURVIVOR.get().cloned()
}

/// A directory of the run's own, removed with what it holds when dropped, unless a mount is in it.
/// One that stays, by a mount or by a removal that failed, is a fault of the run. Its path is the
/// one it resolved to at its making, against which [`in_place`] reads each file below it.
pub struct Workdir(pub PathBuf);

impl Workdir {
    pub fn new(name: &str) -> Result<Workdir, Fault> {
        let fault = |e: std::io::Error| Fault(format!("no work directory {name}: {e}"));
        let path = std::env::temp_dir().join(name);
        let made = fs::create_dir(&path).and_then(|()| fs::canonicalize(&path));
        Ok(Workdir(made.map_err(fault)?))
    }
}

impl Drop for Workdir {
    fn drop(&mut self) {
        let why = match mounted(&self.0) {
            Ok(false) => match fs::remove_dir_all(&self.0) {
                Ok(()) => return,
                Err(e) => format!("its removal failed: {e}"),
            },
            Ok(true) => "a file system is mounted at it or below it".to_owned(),
            Err(e) => format!("its mounts do not read: {e}"),
        };
        let why = format!("the work directory {} stays, since {why}", self.0.display());
        let held = SURVIVOR.set(why);
        held.unwrap_or_else(|why| eprintln!("workload: {why}"));
    }
}

/// Whether the kernel's list of this process's mounts, as it stands when read, names a mount
/// point at `path` or below it; a list not UTF-8, or one that [`names_a_mount`] does not read,
/// errs.
fn mounted(path: &Path) -> std::io::Result<bool> {
    let list = fs::read_to_string("/proc/self/mountinfo")?;
    names_a_mount(&fs::canonicalize(path)?, &list)
}

/// Whether `list`, in the form of the kernel's list of mounts, names a mount point at the
/// resolved path `path` or below it. The list writes a blank, a tab, a line's end and a backslash
/// as a backslash and three octal digits, and other bytes as they are. A list with no line, or
/// with a line whose fifth field, the mount point, is missing or empty, errs: it clears no
/// directory.
pub fn names_a_mount(path: &Path, list: &str) -> std::io::Result<bool> {
    let mut root = String::new();
    for c in path.to_string_lossy().chars() {
        match c {
            ' ' | '\t' | '\n' | '\\' => root += &format!("\\{:03o}", c as u32),
            c => root.push(c),
        }
    }
    // A mount below the directory begins with its name and a slash, which the root's name is.
    let below = if root == "/" {
        root.clone()
    } else {
        format!("{root}/")
    };
    let points: Option<Vec<&str>> = list
        .lines()
        .map(|line| line.split(' ').nth(4).filter(|point| !point.is_empty()))
        .collect();
    match points {
        Some(points) if !points.is_empty() => Ok(points
            .iter()
            .any(|point| *point == root || point.starts_with(&below))),
        _ => Err(std::io::Error::other(
            "the list holds no line, or a line with no mount point",
        )),
    }
}

/// A worker process of the run. Dropping it ends the process by its id where nothing did, reaps
/// it, then stops every process of the run that outlived its worker, by [`sweep`], so that no
/// process of the run outlives the run and none writes into its directory behind the removal.
pub struct Worker {
    child: Child,
    status: Option<ExitStatus>,
}

/// The ids of the run's workers that run and are not reaped, which a sweep leaves alone. A
/// worker is spawned and noted under its lock, and a sweep reads the processes under it.
static RUNNING: Mutex<Vec<u32>> = Mutex::new(Vec::new());

impl Worker {
    /// Spawns the worker `command` and notes it running.
    pub fn spawn(command: &mut Command) -> std::io::Result<Worker> {
        let mut running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
        let child = command.spawn()?;
        running.push(child.id());
        Ok(Worker {
            child,
            status: None,
        })
    }

    pub fn id(&self) -> u32 {
        self.child.id()
    }

    /// Ends the process by its id and gives the wall clock's readings on either side of the
    /// signal; the later is the kill's moment. The clocks are read as a pair, the process is read
    /// running, the signal goes, and both clocks are read again. A process that does not run, a
    /// signal that does not go, and readings further apart than `bound` on the monotonic clock are
    /// faults. No status names a signal's sender; whoever sent it, the process had not ended at
    /// the earlier reading, so its end stands at most `bound` ahead of the kill's moment.
    pub fn kill(&mut self, bound: Duration) -> Result<(SystemTime, SystemTime), Fault> {
        let (from, ahead) = clocks();
        if !self.running() {
            let status = self.reap().map(|status| status.to_string());
            let status = status.unwrap_or_else(|e| format!("not reaped: {e}"));
            return Err(Fault(format!(
                "the worker ended ahead of its kill, {status}"
            )));
        }
        (self.child.kill()).map_err(|e| Fault(format!("the worker's kill did not go: {e}")))?;
        let kill = SystemTime::now();
        let apart = from.elapsed();
        if apart > bound {
            return Err(Fault(format!(
                "the clocks' readings on either side of the kill stand {apart:?} apart, past the \
                 bound of {bound:?}; the run is invalid"
            )));
        }
        Ok((ahead, kill))
    }

    /// Whether the process runs: neither reaped nor ended.
    pub fn running(&mut self) -> bool {
        self.status.is_none() && matches!(self.child.try_wait(), Ok(None))
    }

    /// Waits for the process's end, once, and gives its status.
    pub fn reap(&mut self) -> std::io::Result<ExitStatus> {
        if let Some(status) = self.status {
            return Ok(status);
        }
        let waited = self.child.wait();
        let id = self.child.id();
        RUNNING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|pid| *pid != id);
        let status = waited?;
        self.status = Some(status);
        Ok(status)
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        if let Err(e) = self.reap() {
            let _ = SURVIVOR.set(format!("the worker {} was not reaped: {e}", self.id()));
        }
        if let Err(why) = sweep() {
            let _ = SURVIVOR.set(why);
        }
    }
}

/// The run's own children but its running workers, by their ids and start times. The run reaps
/// the orphans of its processes, so each script that a worker started, once the worker ends, and
/// each process that a script left behind, once the script ends, is a child of the run's process;
/// the run starts no other child than its workers.
pub fn left_behind() -> Result<Vec<(u32, u64)>, Fault> {
    let running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
    let mut left = children(std::process::id())?;
    left.retain(|(pid, _)| !running.contains(pid));
    Ok(left)
}

/// The ids of the processes of `behind` that do not stand in `ahead`, each told by its id and its
/// start time, since the kernel gives an ended process's id again.
pub fn came_since(ahead: &[(u32, u64)], behind: &[(u32, u64)]) -> Vec<u32> {
    let since = behind.iter().filter(|process| !ahead.contains(process));
    since.map(|(pid, _)| *pid).collect()
}

/// Refuses a recovery whose killed worker, once reaped, left a command that it had started: an
/// activity ran on it at the kill, whatever the histories record. A child of the run that stood in
/// `ahead`, the list of [`left_behind`] right ahead of the kill, is what an ended command had left
/// by then; one that came since is the kill's, ended or not, since it can have ended by this look.
pub fn none_left(ahead: &[(u32, u64)]) -> Result<(), Fault> {
    let left = came_since(ahead, &left_behind()?);
    if left.is_empty() {
        return Ok(());
    }
    Err(Fault(format!(
        "the killed worker left commands that it had started: processes {left:?}"
    )))
}

/// The readings of `meter`'s window, the groups' CPU time and each group's peak memory in MiB; a
/// fault where a process of [`left_behind`] stands behind the window's end: one that a script
/// left behind, or one of a command that the worker stopped at its limit, which the listing does not
/// tell apart. Once its command ends it is no descendant of the worker, so the worker's group leaves
/// its CPU time and its memory out.
pub fn read_window(meter: Meter) -> Result<(Cpu, [f64; 3]), Fault> {
    let readings = meter.finish()?;
    let left = came_since(&[], &left_behind()?);
    if left.is_empty() {
        return Ok(readings);
    }
    Err(Fault(format!(
        "processes that no worker of the run holds stand at the window's end, left by a script or by \
         a command stopped at its limit: processes {left:?}"
    )))
}

/// Stops each process of the run that outlived its worker: each of [`left_behind`] goes, with the
/// group it leads, by [`stop`], until none is left; one that does not end by the bound is a fault.
fn sweep() -> Result<(), String> {
    let until = Instant::now() + STOP;
    loop {
        let left = left_behind().map_err(|fault| {
            format!("the processes of the run do not read, so none is known stopped: {fault}")
        })?;
        if left.is_empty() {
            return Ok(());
        }
        for (pid, started) in left {
            stop(pid, started)?;
        }
        if Instant::now() >= until {
            return Err("the processes of the run did not end behind their kill".into());
        }
    }
}

/// Stops the script `pid` that started at `started`, with the group it leads, where that
/// process is this process's child and not reaped, so that neither id can name another process
/// when the signal goes; nothing where the id is gone or names a process of another start.
pub fn stop(pid: u32, started: u64) -> Result<(), String> {
    use rustix::process::{kill_process, kill_process_group, waitpid, Pid, Signal, WaitOptions};
    let held = stat(pid)
        .map_err(|fault| fault.0)?
        .filter(|stat| stat.started == started);
    let (Some(id), Some(held)) = (Pid::from_raw(pid as i32), held) else {
        return Ok(());
    };
    if held.parent != std::process::id() {
        return Err(format!("the script {pid} is out of the run's hold"));
    }
    let _ = kill_process_group(id, Signal::KILL);
    let _ = kill_process(id, Signal::KILL);
    let until = Instant::now() + STOP;
    while let Ok(None) = waitpid(Some(id), WaitOptions::NOHANG) {
        if Instant::now() >= until {
            return Err(format!("the script {pid} did not end behind its kill"));
        }
        std::thread::sleep(POLL);
    }
    Ok(())
}

/// One answer the owner owes: the update, the name it answers in, the instruction of that name,
/// and how long behind the instruction's appearance the answer goes.
struct Due {
    id: String,
    name: String,
    instruction: PathBuf,
    result: PathBuf,
    after: Duration,
    answered: bool,
}

impl Due {
    /// When this answer comes due, by [`comes_due`].
    fn comes_due(&self) -> Result<Option<SystemTime>, Fault> {
        comes_due(&self.instruction, self.after)
    }
}

/// When the answer to the instruction at `instruction` comes due by the owner's rule, `after`
/// behind the instruction's appearance; none where it has not appeared.
pub fn comes_due(instruction: &Path, after: Duration) -> Result<Option<SystemTime>, Fault> {
    Ok(instructed(instruction)?.map(|at| at + after))
}

/// Whether every answer of `laid`, by the moments at which each comes due, is due at `now`: one that
/// comes due at `now` is, and where no instruction is laid nothing is.
pub fn all_due(laid: &[SystemTime], now: SystemTime) -> bool {
    !laid.is_empty() && laid.iter().all(|at| now >= *at)
}

/// When the instruction at the name `path` appeared, by [`appeared`]; none where no entry stands
/// at the name itself. Any other error is a fault, among them an entry that is no regular file and a
/// directory that a link replaced, by [`in_place`]: an instruction that stands and does not read is
/// owed its answer. The notice that the runtime puts in the place of a former holder's instruction,
/// told by its first line, is none.
pub fn instructed(path: &Path) -> Result<Option<SystemTime>, Fault> {
    let unread = |e| {
        Fault(format!(
            "the instruction {} does not read: {e}",
            path.display()
        ))
    };
    match appeared(path) {
        Ok(at) => {
            let notice = fs::read(path).map_err(unread)?;
            Ok((!notice.starts_with(b"# Assignment moved on\n")).then_some(at))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(unread(e)),
    }
}

/// Whether a pass of the owner that reads the monotonic clock at `now` sends no answer: where the
/// owner is held, or where `end`, the arrival window's end that the recovery gave it, has come.
pub fn holds(held: bool, end: Option<Instant>, now: Instant) -> bool {
    held || end.is_some_and(|end| now >= end)
}

/// The scripted owner: it answers in each name `after` behind that name's instruction file's
/// appearance, its link into place, unless it is held, by [`holds`]; a held answer goes once the
/// hold ends, in a look that the hold's end wakes, with no wait for the next look.
/// An answer that does not go is kept, by [`answer_failed`], as is an instruction that does not
/// read, and the run that owes it faults; each answer's task is joined ahead of the run's line,
/// by [`Owner::settled`].
pub struct Owner {
    dues: Arc<Mutex<Vec<Due>>>,
    /// Whether the owner is held, and the arrival window's end where the recovery gave it.
    held: Arc<Mutex<(bool, Option<Instant>)>>,
    wake: Arc<tokio::sync::Notify>,
    failed: Arc<Mutex<Option<String>>>,
    answers: Arc<Mutex<Vec<tokio::task::JoinHandle<()>>>>,
    task: tokio::task::JoinHandle<()>,
}

/// Why the answer of `name` to the update `id` that ended as `sent` did not go; none where it
/// went, or where the server refused it as sent to no open workflow and `history`, the update's
/// history read behind the refusal, records the workflow's close, which owes no answer. Whether
/// the update has its result, by the successor's answer behind a handoff among others, forgives
/// nothing.
pub fn answer_failed(
    id: &str,
    name: &str,
    sent: &Result<(), WorkflowInteractionError>,
    history: &Result<Vec<HistoryEvent>, String>,
) -> Option<String> {
    let e = sent.as_ref().err()?;
    let refused = matches!(e, WorkflowInteractionError::NotFound(_));
    let more = match history {
        Ok(events) if refused && closed(events) => return None,
        Ok(_) if refused => ", and its history records no close".into(),
        Err(unread) if refused => format!(", and its history does not read: {unread}"),
        _ => String::new(),
    };
    Some(format!(
        "update {id}: the answer of {name} did not go: {e}{more}"
    ))
}

/// Sends the answer of `name` to the update `id` by the library's `answer`, and gives why it did
/// not go, by [`answer_failed`], for which it reads the history behind a `NotFound` alone.
async fn send_answer(client: Client, id: String, name: String) -> Option<String> {
    let sent = workflow::answer(&client, &id, name.clone(), None, workflow::token()).await;
    let history = match sent {
        Err(WorkflowInteractionError::NotFound(_)) => history(&client, &id).await,
        _ => Ok(Vec::new()),
    };
    answer_failed(&id, &name, &sent, &history)
}

impl Owner {
    /// Starts the owner, which sends each answer by `send`, called with the update's id and the
    /// name that answers in the pass that decides on the answer: its future gives why the answer
    /// did not go, and none where it went.
    pub fn start<A>(send: impl Fn(String, String) -> A + Send + 'static) -> Owner
    where
        A: Future<Output = Option<String>> + Send + 'static,
    {
        let dues: Arc<Mutex<Vec<Due>>> = Arc::default();
        let held: Arc<Mutex<(bool, Option<Instant>)>> = Arc::default();
        let failed: Arc<Mutex<Option<String>>> = Arc::default();
        let answers: Arc<Mutex<Vec<tokio::task::JoinHandle<()>>>> = Arc::default();
        let wake: Arc<tokio::sync::Notify> = Arc::default();
        let (looked, holding, failing) = (dues.clone(), held.clone(), failed.clone());
        let (going, waking) = (answers.clone(), wake.clone());
        let task = tokio::spawn(async move {
            loop {
                // The owner looks each POLL, and at once where the hold's end wakes it.
                tokio::select! {
                    () = tokio::time::sleep(POLL) => {}
                    () = waking.notified() => {}
                }
                let mut dues = looked.lock().expect("the owner's list");
                // Read behind the lock, so a hold that came while this pass waited for it holds
                // this pass as well, and again ahead of each answer, so a pass that the window's
                // end falls inside decides on none from it on. The recovery's settle, which reads
                // behind that end, so reads no answer that is decided on behind its reading.
                let stopped = || {
                    let (held, end) = *holding.lock().expect("the owner's hold");
                    holds(held, end, Instant::now())
                };
                if stopped() {
                    continue;
                }
                // Read behind the lock, so a hold ended meanwhile sends what the settle read due.
                let now = SystemTime::now();
                // An update with its result is owed nothing more, so the list holds the open
                // updates and the answers that went.
                dues.retain(|due| due.answered || !due.result.exists());
                for due in dues.iter_mut().filter(|due| !due.answered) {
                    let at = due.comes_due().unwrap_or_else(|fault| {
                        let mut failed = failing.lock().expect("the owner's failure");
                        failed.get_or_insert(fault.0);
                        None
                    });
                    if at.is_some_and(|at| now >= at) {
                        if stopped() {
                            break;
                        }
                        due.answered = true;
                        let answer = send(due.id.clone(), due.name.clone());
                        let failing = failing.clone();
                        let answer = tokio::spawn(async move {
                            if let Some(why) = answer.await {
                                let mut failed = failing.lock().expect("the owner's failure");
                                failed.get_or_insert(why);
                            }
                        });
                        going.lock().expect("the owner's answers").push(answer);
                    }
                }
            }
        });
        Owner {
            dues,
            held,
            wake,
            failed,
            answers,
            task,
        }
    }

    pub fn owe(&self, update: &Update, name: &str, instruction: &Path, after: Duration) {
        self.dues.lock().expect("the owner's list").push(Due {
            id: update.id.clone(),
            name: name.to_owned(),
            instruction: instruction.to_owned(),
            result: update.result.clone(),
            after,
            answered: false,
        });
    }

    /// Holds the owner's answers from now on, or ends the hold, one from a window's end as well.
    pub fn hold(&self, on: bool) {
        *self.held.lock().expect("the owner's hold") = (on, None);
        if !on {
            self.wake.notify_one();
        }
    }

    /// Holds the owner's answers from the arrival window's end `end` on, and not ahead of it.
    pub fn hold_from(&self, end: Instant) {
        *self.held.lock().expect("the owner's hold") = (false, Some(end));
    }

    /// Whether an answer to the update `id` was sent, in any name.
    fn answered(&self, id: &str) -> bool {
        let dues = self.dues.lock().expect("the owner's list");
        dues.iter().any(|due| due.id == id && due.answered)
    }

    /// Whether the update `id` is owed an answer whose instruction has appeared, and every such
    /// answer is due now, by [`all_due`], so the owner's first pass behind a hold sends them.
    fn due(&self, id: &str) -> Result<bool, Fault> {
        let now = SystemTime::now();
        let dues = self.dues.lock().expect("the owner's list");
        let owed = dues.iter().filter(|due| due.id == id && !due.answered);
        let laid = owed.filter_map(|due| due.comes_due().transpose());
        let laid = laid.collect::<Result<Vec<SystemTime>, Fault>>()?;
        Ok(all_due(&laid, now))
    }

    /// When each answer owed to the updates `ids` whose instruction has appeared came due.
    fn came_due(&self, ids: &[&String]) -> Result<Vec<(String, SystemTime)>, Fault> {
        let dues = self.dues.lock().expect("the owner's list");
        let owed = dues.iter().filter(|due| ids.contains(&&due.id));
        let came = |due: &Due| Ok(due.comes_due()?.map(|at| (due.id.clone(), at)));
        owed.filter_map(|due| came(due).transpose()).collect()
    }

    /// The first answer that did not go or instruction that did not read, where one did not.
    fn failure(&self) -> Option<String> {
        self.failed.lock().expect("the owner's failure").clone()
    }

    /// Joins every answer's task sent so far, and gives the first failure. It takes the lock
    /// under which a pass decides on an answer, starts its task and registers it, so an answer
    /// that a pass has decided on is joined.
    pub async fn settled(&self) -> Result<(), Fault> {
        let answers = {
            let _pass = self.dues.lock().expect("the owner's list");
            std::mem::take(&mut *self.answers.lock().expect("the owner's answers"))
        };
        for answer in answers {
            (answer.await).map_err(|e| Fault(format!("an answer's task ended: {e}")))?;
        }
        self.failure().map_or(Ok(()), |why| Err(Fault(why)))
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        self.task.abort();
        for answer in self.answers.lock().expect("the owner's answers").iter() {
            answer.abort();
        }
    }
}

/// How often the watch of the clocks reads them.
pub const CLOCK_LOOK: Duration = Duration::from_millis(100);

/// The host's two clocks read as a pair: the wall clock read between two readings of the
/// monotonic clock no more than a millisecond apart, so the pair stands for one moment.
pub fn clocks() -> (Instant, SystemTime) {
    loop {
        let (before, wall, after) = (Instant::now(), SystemTime::now(), Instant::now());
        if after.duration_since(before) <= Duration::from_millis(1) {
            return (before, wall);
        }
    }
}

/// A watch of the host's clocks over a run. Every time a run reads is on the wall clock: the
/// server's stamps, the files' times, and the schedule's and the kill's moments, so a step of
/// it, or a suspend of the host, which the monotonic clock does not take, moves those times
/// against one another. A thread of its own reads the clocks by `read` each [`CLOCK_LOOK`] and
/// keeps the greatest drift between two readings one behind the other, by [`drift`].
pub struct Clocks {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<Duration>>,
}

impl Clocks {
    pub fn watch(mut read: impl FnMut() -> (Instant, SystemTime) + Send + 'static) -> Clocks {
        let stop: Arc<AtomicBool> = Arc::default();
        let stopped = stop.clone();
        let thread = std::thread::spawn(move || {
            let (mut last, mut worst) = (read(), Duration::ZERO);
            loop {
                let stopping = stopped.load(Ordering::SeqCst);
                let now = read();
                let monotonic = now.0.saturating_duration_since(last.0);
                worst = worst.max(drift(monotonic, last.1, now.1));
                last = now;
                if stopping {
                    return worst;
                }
                std::thread::park_timeout(CLOCK_LOOK);
            }
        });
        Clocks {
            stop,
            thread: Some(thread),
        }
    }

    /// Ends the watch with a last reading: a fault where the clocks drifted apart by more than
    /// [`CLOCK_MS`] between two readings.
    pub fn check(mut self) -> Result<(), Fault> {
        self.stop.store(true, Ordering::SeqCst);
        let thread = self.thread.take().expect("the watch's thread");
        thread.thread().unpark();
        let worst = thread
            .join()
            .map_err(|_| Fault("the watch of the clocks ended".into()))?;
        if worst > Duration::from_millis(CLOCK_MS) {
            return Err(Fault(format!(
                "the host's wall clock moved {} ms apart from its monotonic clock, past the bound \
                 of {CLOCK_MS} ms; the run is invalid",
                worst.as_millis()
            )));
        }
        Ok(())
    }
}

impl Drop for Clocks {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = &self.thread {
            thread.thread().unpark();
        }
    }
}

/// An update laid ahead of its send: the instruction of its owner and of its successor, the
/// answer's delay, the update as a line counts it, and its request.
struct Prepared {
    instructions: [(String, PathBuf); 2],
    after: Duration,
    update: Update,
    request: Request,
}

/// One run's namespace, worker, owner and directory. The fields drop in this order, so the
/// owner and the worker end ahead of the directory's removal.
pub struct Driver {
    owner: Owner,
    worker: Option<Worker>,
    client: Client,
    namespace: String,
    /// The digest of the run's copy of the example, as laid for the first worker.
    example: String,
    clocks: Option<Clocks>,
    work: Workdir,
}

impl Driver {
    /// Registers `namespace` on the server that `TEMPORAL_ADDRESS` names, with no question ahead
    /// of the registration and a namespace the server holds already counted as registered, and
    /// starts the run's worker on the example's scripts in a directory named as the namespace.
    pub async fn new(namespace: &str, example: &Path) -> Result<Driver, Fault> {
        let example = std::path::absolute(example)
            .map_err(|e| Fault(format!("the example's path does not resolve: {e}")))?;
        let address = Target::from_env()
            .map_err(|e| Fault(e.to_string()))?
            .address;
        let namespace = namespace.to_owned();
        let target = Target {
            address,
            namespace: namespace.clone(),
        };
        let client = target.connect().await.map_err(|e| Fault(e.to_string()))?;
        // The run reaps the orphans of its processes, so a killed worker's scripts stay its own.
        rustix::process::set_child_subreaper(Some(rustix::process::getpid()))
            .map_err(|e| Fault(format!("the run does not reap its orphans: {e}")))?;
        let options = RegisterNamespaceOptions::builder()
            .namespace(namespace.clone())
            .description("a run of the workload of ./bench.sh")
            .build();
        let registered = client
            .clone()
            .register_namespace(tonic::Request::new(options.into()))
            .await;
        match registered {
            Ok(_) => {}
            Err(status) if status.code() == tonic::Code::AlreadyExists => {}
            Err(status) => return Err(Fault(format!("the namespace did not register: {status}"))),
        }
        let answering = client.clone();
        let mut driver = Driver {
            owner: Owner::start(move |id, name| send_answer(answering.clone(), id, name)),
            worker: None,
            client,
            work: Workdir::new(&namespace)?,
            namespace,
            example: String::new(),
            clocks: Some(Clocks::watch(clocks)),
        };
        let copy = driver.work.0.join(EXAMPLE);
        copy_for_run(&example, &copy)
            .map_err(|e| Fault(format!("the example's directory was not copied: {e}")))?;
        driver.example = example_digest(&copy)
            .map_err(|e| Fault(format!("the example's copy was not read: {e}")))?;
        driver.start_worker()?;
        Ok(driver)
    }

    /// Starts a worker of the run's namespace in the run's directory, by [`worker_command`].
    fn start_worker(&mut self) -> Result<(), Fault> {
        let program = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));
        let mut command = worker_command(program, &self.work.0, &self.namespace);
        let worker = Worker::spawn(&mut command)
            .map_err(|e| Fault(format!("the worker did not start: {e}")))?;
        self.worker = Some(worker);
        Ok(())
    }

    fn worker_pid(&self) -> u32 {
        self.worker.as_ref().expect("the run's worker").id()
    }

    /// Ends the watch of the clocks, kept from the driver's start: a fault where they drifted
    /// apart over the run. Each scenario asks it last ahead of the run's line, so a run that a
    /// stepped clock also made late names the late start, and one whose times it reversed names the
    /// clocks' fault, since [`line`] reads the times' order.
    fn clocks_held(&mut self) -> Result<(), Fault> {
        self.clocks.take().map_or(Ok(()), Clocks::check)
    }

    /// Lays the update `id`: a directory of its own with the request of the run's copy of the
    /// example, with the id and with both deadlines `later` seconds behind the example's, and the
    /// request's target with `dashboard.md`. The owner answers it `after` behind its instruction's
    /// appearance. The line is the one the example's applier appends, `- <change> (request <id>)`.
    fn prepare(&self, id: &str, later: u64, after: Duration) -> Result<Prepared, Fault> {
        let fault = |e: String| Fault(format!("update {id}: {e}"));
        let value = copied_request(&self.work.0, id, later).map_err(fault)?;
        let dir = self.work.0.join(id);
        let file = dir.join("request.json");
        fs::create_dir(&dir)
            .and_then(|()| fs::write(&file, value))
            .map_err(|e| fault(format!("its request was not written: {e}")))?;
        let request = Request::read(&file)
            .and_then(|request| request.check_paths().map(|()| request))
            .map_err(|e| fault(format!("its request is refused: {e}")))?;
        let target = request.target().join(TARGET_FILE);
        let mut new = fs::OpenOptions::new();
        fs::create_dir_all(request.target())
            .and_then(|()| new.write(true).create_new(true).open(&target))
            .and_then(|mut file| std::io::Write::write_all(&mut file, TARGET_TEXT.as_bytes()))
            .map_err(|e| fault(format!("its target was not laid: {e}")))?;
        // The instructions stand in `assignments/<name>/<id>.md` beside the result file.
        let beside = request.result().parent().unwrap_or(Path::new("/"));
        let instruction = |name: &str| {
            let path = beside
                .join("assignments")
                .join(name)
                .join(format!("{id}.md"));
            (name.to_owned(), path)
        };
        let pair = request
            .pair()
            .ok_or_else(|| fault("its request names no pair".to_owned()))?;
        Ok(Prepared {
            instructions: [instruction(&pair.owner), instruction(&pair.successor)],
            after,
            update: Update {
                id: id.to_owned(),
                result: request.result().to_owned(),
                target,
                line: format!("- {} (request {id})", request.change()),
                deadline: Duration::from_secs(request.deadline_seconds()),
                times: None,
                appeared: None,
            },
            request,
        })
    }

    /// The owner owes the update an answer in its owner's name and, behind a handoff, in its
    /// successor's.
    fn owe(&self, prepared: &Prepared) {
        for (name, instruction) in &prepared.instructions {
            let update = &prepared.update;
            self.owner.owe(update, name, instruction, prepared.after);
        }
    }

    /// Sends each prepared update at its moment of the schedule counted from `start`, whatever
    /// the replies do: each start is a task of its own. It gives the latest moment the run waits
    /// for a result, by [`grace_end`] of each start's reply. Whether a start came late is read
    /// from its acceptance behind the run, by [`accepted_late`].
    async fn send(
        &self,
        prepared: &[Prepared],
        interval: Duration,
        start: Instant,
    ) -> Result<Instant, Fault> {
        let mut sends = Vec::new();
        for (k, update) in (0u64..).zip(prepared) {
            let moment = start + send_at(k, interval);
            tokio::time::sleep_until(moment.into()).await;
            self.owe(update);
            let (client, request) = (self.client.clone(), update.request.clone());
            sends.push(tokio::spawn(async move {
                start_one(client, request).await.map(|()| Instant::now())
            }));
        }
        let mut until = start;
        for (update, send) in prepared.iter().zip(sends) {
            let id = &update.update.id;
            let joined = send
                .await
                .map_err(|e| Fault(format!("update {id}: its send: {e}")))?;
            until = until.max(grace_end(joined?, update.update.deadline));
        }
        Ok(until)
    }

    /// Waits until every update has its result file, or until `until`, where a missing result
    /// is a fault; a worker that ends on the way is a fault, and so is an answer that did not go.
    async fn wait(&mut self, updates: &[Update], until: Instant) -> Result<(), Fault> {
        loop {
            if let Some(why) = self.owner.failure() {
                return Err(Fault(why));
            }
            let missing = updates.iter().find(|update| !update.result.exists());
            let Some(missing) = missing else {
                return Ok(());
            };
            if Instant::now() >= until {
                let id = &missing.id;
                return Err(Fault(format!("update {id}: no result by the grace's end")));
            }
            let worker = &mut self.worker.as_mut().expect("the run's worker").child;
            if let Ok(Some(status)) = worker.try_wait() {
                return Err(Fault(format!("the worker ended, {status}")));
            }
            tokio::time::sleep(POLL).await;
        }
    }

    async fn history(&self, id: &str) -> Result<Vec<HistoryEvent>, String> {
        history(&self.client, id).await
    }

    /// Reads each update's times from its workflow's history. The reply links its result file
    /// ahead of reporting its completion, so an update with a result is read again until its
    /// history records the reply, or until `until`.
    async fn histories(&self, updates: &mut [Update], until: Instant) -> Result<(), Fault> {
        for update in updates {
            loop {
                let read = self.history(&update.id).await;
                let times = read.as_deref().ok().and_then(times);
                let replied = times.as_ref().is_some_and(|t| t.replied.is_some());
                if replied || !update.result.exists() || Instant::now() >= until {
                    if let Err(e) = read {
                        let id = &update.id;
                        return Err(Fault(format!(
                            "update {id}: its history does not read: {e}"
                        )));
                    }
                    update.times = times;
                    update.appeared = appeared(&update.result).ok();
                    break;
                }
                tokio::time::sleep(POLL).await;
            }
        }
        Ok(())
    }

    /// The update ahead of the arrivals, which warms the run and stands outside its figures: it
    /// must complete, its workflow must close, so that no work of it stands in the readings that
    /// start behind it, and it is held to what every update is held to, by [`warmed`].
    async fn warm(&mut self, after: Duration) -> Result<(), Fault> {
        let warm = self.prepare("warm", 0, after)?;
        self.owe(&warm);
        start_one(self.client.clone(), warm.request.clone()).await?;
        let until = grace_end(Instant::now(), warm.update.deadline);
        self.wait(std::slice::from_ref(&warm.update), until).await?;
        self.owner.settled().await?;
        if oracle(std::slice::from_ref(&warm.update))?.first() != Some(&Outcome::Completed) {
            return Err(Fault("update warm: it did not complete".into()));
        }
        loop {
            let events = self.history("warm").await;
            let events = events.map_err(|e| Fault(format!("update warm: its history: {e}")))?;
            if closed(&events) {
                break;
            }
            if Instant::now() >= until {
                return Err(Fault("update warm: its workflow did not close".into()));
            }
            tokio::time::sleep(POLL).await;
        }
        let mut updates = [warm.update];
        self.histories(&mut updates, until).await?;
        let [update] = updates;
        warmed(update)
    }

    /// Hands on what the run on this driver gave. Ahead of a fault it prints what [`outputs`] reads
    /// for it on the error stream, since the run's directory goes with the driver; a write that
    /// fails leaves the fault as it is.
    fn ended(&self, ran: Result<String, Fault>) -> Result<String, Fault> {
        if let Err(fault) = &ran {
            let text = outputs(&self.work.0, fault);
            let _ = std::io::Write::write_all(&mut std::io::stderr(), text.as_bytes());
        }
        ran
    }

    /// The updates `u-1` to `u-<count>`, each answered `after` behind its instruction.
    fn prepare_all(&self, count: u64, after: Duration) -> Result<Vec<Prepared>, Fault> {
        (1..=count)
            .map(|k| self.prepare(&format!("u-{k}"), 0, after))
            .collect()
    }
}

/// The command that starts the worker `program` on `namespace` in the run's directory `work`, on
/// the copy of the example's directory there, by the scripts' paths `example/apply.sh` and
/// `example/verify.sh`: no path with a blank reaches its commands, which it splits at blank
/// space, and a script finds the files beside it by its own path. Its errors reach the
/// command's error stream; its output goes nowhere, since the run's line is the run's output.
/// It gets no `LD_LIBRARY_PATH`: cargo sets one for the harness, and the loader of each program that
/// the example's scripts start would search it, a cost that no operator's worker has.
pub fn worker_command(program: &Path, work: &Path, namespace: &str) -> Command {
    let mut command = Command::new(program);
    command
        .args([
            "worker",
            "--apply",
            "sh example/apply.sh",
            "--verify",
            "sh example/verify.sh",
        ])
        .current_dir(work)
        .env("TEMPORAL_NAMESPACE", namespace)
        .env_remove("LD_LIBRARY_PATH")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    command
}

/// Holds the warm update, its times and its result's appearance read, to the checks of a run's
/// line, by [`line`], and drops the line: no figure stands on it.
pub fn warmed(update: Update) -> Result<(), Fault> {
    let run = Run {
        example: String::new(),
        parameters: Value::Null,
        kind: Kind::Idle,
        updates: vec![update],
        figures: Map::new(),
    };
    line(&run).map(drop)
}

/// How many of an `output.log`'s last lines [`outputs`] gives.
const OUTPUT_LINES: usize = 20;

/// The most bytes of an `output.log`'s end that those lines hold, their line feeds among them.
const OUTPUT_BYTES: usize = 4096;

/// The end of each `output.log` of the update that `fault` names, as the error stream gets it: a
/// head line with the file's path in the run's directory `work`, then its last lines, each control
/// character but the tab escaped; empty where the fault names no update. A last line that alone
/// holds more than [`OUTPUT_BYTES`] gives its own last bytes, up to that bound. A fault of an update
/// begins `update <id>: `. The worker keeps that update's attempts below `<id>/runs/<id>`, as
/// `<stage>/attempt-<n>/output.log`; every regular file of the name below it counts, no link is
/// followed, and the files stand in the order of their paths. Where a link took the place of
/// `<id>/runs/<id>` or of a directory above it, by [`unmoved`], nothing below it is read, and one
/// line names the place it leads to. What does not read gives one line with the reason, and what
/// does not stand gives none.
pub fn outputs(work: &Path, fault: &Fault) -> String {
    use std::io::{Error, ErrorKind, Read};
    let named = fault.0.strip_prefix("update ");
    let Some((id, _)) = named.and_then(|named| named.split_once(": ")) else {
        return String::new();
    };
    let part = |path: &Path| format!("workload: update {id}: {}", shown(&path.to_string_lossy()));
    let unread = |e: Error| format!(" was not read: {}\n", shown(&e.to_string()));
    let attempts = Path::new(id).join("runs").join(id);
    match unmoved(&work.join(&attempts)) {
        Err(e) if e.kind() == ErrorKind::NotFound => return String::new(),
        Err(e) => return part(&attempts) + &unread(e),
        Ok(()) => {}
    }
    let mut parts = BTreeMap::new();
    let mut found = vec![attempts];
    while let Some(path) = found.pop() {
        let at = work.join(&path);
        let mut read = || {
            let entry = fs::symlink_metadata(&at)?;
            let mut bytes = None;
            if entry.is_dir() {
                for entry in fs::read_dir(&at)? {
                    found.push(path.join(entry?.file_name()));
                }
            } else if entry.is_file() && path.ends_with("output.log") {
                // A process that left its command's group can write on, so the read has an end.
                let file = fs::File::open(&at)?;
                file.take(entry.len())
                    .read_to_end(bytes.insert(Vec::new()))?;
            }
            Ok::<_, Error>(bytes)
        };
        let read = read();
        let mut part = part(&path);
        match read {
            Ok(Some(bytes)) => {
                let lines = || bytes.split_inclusive(|byte| *byte == b'\n');
                let mut held = 0;
                let fits = |line: &&[u8]| {
                    held += line.len();
                    held <= OUTPUT_BYTES
                };
                let last = lines().rev().take(OUTPUT_LINES).take_while(fits);
                let mut last: Vec<&[u8]> = last.collect();
                let mut what = format!("its last {}", last.len());
                if let Some(line) = lines().next_back().filter(|line| line.len() > OUTPUT_BYTES) {
                    last = vec![&line[line.len() - OUTPUT_BYTES..]];
                    what = format!("the last {OUTPUT_BYTES} bytes of its last line,");
                }
                part += &format!(", {what} of {} lines:\n", lines().count());
                for line in last.iter().rev() {
                    let line = String::from_utf8_lossy(line.strip_suffix(b"\n").unwrap_or(line));
                    let line: Vec<String> = line.split('\t').map(shown).collect();
                    part += &format!("    {}\n", line.join("\t"));
                }
            }
            Ok(None) => continue,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => part += &unread(e),
        }
        parts.insert(path, part);
    }
    parts.into_values().collect()
}

/// The name of the copy of the example's directory in the run's directory, which no update's
/// directory takes.
const EXAMPLE: &str = "example";

/// The name of the one file that the harness lays in each update's target.
pub(crate) const TARGET_FILE: &str = "dashboard.md";

/// The content that the harness lays in that file, one line with its line feed.
pub(crate) const TARGET_TEXT: &str = "# Dashboard\n";

/// Copies the example's directory `from` whole to the new directory `to`: each directory, each
/// file with its mode, and each symbolic link with its target's text. Where [`climbs`] finds a
/// relative target that leaves the example, the copy prefixes it with the source link's parent
/// directory, for a dangling link as well. Any other entry is a fault. [`copy_example`] rejects a
/// `to` below `from` before copying, because the traversal would descend into the destination.
pub fn copy_example(from: &Path, to: &Path) -> std::io::Result<()> {
    let root = fs::canonicalize(from)?;
    if fs::canonicalize(to.parent().unwrap_or(to))?.starts_with(&root) {
        let what = "the run's directory stands inside the example's";
        return Err(std::io::Error::other(what));
    }
    copy_entries(&root, to, 0)
}

/// `from` names the resolved source directory; `depth` counts directory levels from the example
/// root.
fn copy_entries(from: &Path, to: &Path, depth: usize) -> std::io::Result<()> {
    fs::create_dir(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (path, into) = (entry.path(), to.join(entry.file_name()));
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_entries(&path, &into, depth + 1)?;
        } else if kind.is_file() {
            fs::copy(&path, &into)?;
        } else if kind.is_symlink() {
            let mut leads = fs::read_link(&path)?;
            if climbs(depth, &leads) {
                leads = from.join(leads);
            }
            std::os::unix::fs::symlink(leads, &into)?;
        } else {
            let what = format!("{} is no file, directory or link", path.display());
            return Err(std::io::Error::other(what));
        }
    }
    Ok(())
}

/// The digest of what the directory `dir` holds: the SHA-256 of one record for each entry below it,
/// `<kind> <length> <path> <length> <body>` and a line's end, sorted by the entries' paths below
/// `dir` in byte order. The kind is `d`, `l`, `x` for a file with any execute bit, or `f`, and an
/// entry of another kind is an error; a length counts the bytes behind it, in ASCII decimal; paths
/// and link targets are raw bytes; and the body is a file's bytes, a link's target, no link being
/// followed, or empty for a directory. The lengths keep a name or a body that holds a blank or a
/// line's end from reading as another record. Times, owners and the other bits of a mode stay out.
pub fn example_digest(dir: &Path) -> std::io::Result<String> {
    use std::ffi::OsString;
    use std::io::Write;
    use std::os::unix::ffi::OsStringExt;
    use std::os::unix::fs::PermissionsExt;
    let mut entries = BTreeMap::new();
    let mut dirs = vec![PathBuf::new()];
    while let Some(within) = dirs.pop() {
        for entry in fs::read_dir(dir.join(&within))? {
            let entry = entry?;
            let (at, path) = (entry.path(), within.join(entry.file_name()));
            let metadata = entry.metadata()?;
            let (kind, length, target) = if metadata.is_dir() {
                dirs.push(path.clone());
                ('d', 0, Vec::new())
            } else if metadata.is_symlink() {
                let target = fs::read_link(&at)?.into_os_string().into_vec();
                ('l', target.len() as u64, target)
            } else if metadata.is_file() {
                let runs = metadata.permissions().mode() & 0o111 != 0;
                (if runs { 'x' } else { 'f' }, metadata.len(), Vec::new())
            } else {
                let what = format!("{} is no file, directory or link", at.display());
                return Err(std::io::Error::other(what));
            };
            entries.insert(path.into_os_string().into_vec(), (kind, length, target));
        }
    }
    let (records, mut into) = std::io::pipe()?;
    let write = move || {
        for (path, (kind, length, target)) in entries {
            write!(into, "{kind} {} ", path.len())?;
            into.write_all(&path)?;
            write!(into, " {length} ")?;
            into.write_all(&target)?;
            if matches!(kind, 'f' | 'x') {
                let mut file = fs::File::open(dir.join(OsString::from_vec(path)))?;
                if std::io::copy(&mut file, &mut into)? != length {
                    return Err(std::io::Error::other("a file changed under its digest"));
                }
            }
            into.write_all(b"\n")?;
        }
        Ok(())
    };
    std::thread::scope(|threads| {
        let written = threads.spawn(write);
        let digest = sha256(records);
        let ended = |_| std::io::Error::other("the records' writer ended");
        written.join().map_err(ended)??;
        digest.map(|(_, digest)| digest)
    })
}

/// `climbs` returns true if any prefix of the relative link target `leads` crosses above the
/// example root. `depth` counts the levels from the example root to the link's parent directory.
fn climbs(depth: usize, leads: &Path) -> bool {
    let step = |depth: usize, part| match part {
        Component::ParentDir => depth.checked_sub(1),
        Component::Normal(_) => Some(depth + 1),
        _ => Some(depth),
    };
    leads.components().try_fold(depth, step).is_none()
}

/// Copies the example `from` to the run's new directory `to` by [`copy_example`], its request as a
/// regular file also where the example holds a link at its name: the link is followed from the
/// example's own directory, once, so each update of the run is laid from one text.
/// If [`example_request`] refuses the source request, `copy_for_run` leaves `to` unchanged.
pub fn copy_for_run(from: &Path, to: &Path) -> std::io::Result<()> {
    let named = from.join("request.json");
    let source = fs::canonicalize(&named).unwrap_or(named);
    let text = example_request(&source).map_err(std::io::Error::other)?;
    copy_example(from, to)?;
    let request = to.join("request.json");
    if fs::symlink_metadata(&request).is_ok_and(|entry| entry.is_symlink()) {
        fs::remove_file(&request)?;
        fs::write(&request, text)?;
    }
    Ok(())
}

/// The request of the update `id`, by [`laid_request`], from the copy of the example in the run's
/// directory `work`, which an edit of the example the caller named does not reach.
pub fn copied_request(work: &Path, id: &str, later: u64) -> Result<String, String> {
    let text = example_request(&work.join(EXAMPLE).join("request.json"))?;
    laid_request(&text, id, later)
}

/// The text of the example's request at `path`, which the runtime's reader of a request takes; the
/// entry at the name is itself a regular file, by [`plain`], as [`copy_for_run`] lays it.
pub fn example_request(path: &Path) -> Result<String, String> {
    let refused = |why: String| format!("the example's request is refused: {why}");
    plain(path).map_err(|e| refused(e.to_string()))?;
    let read = Request::read(path).and_then(|_| read_text(path));
    read.map(|(_, text)| text)
        .map_err(|e| refused(e.to_string()))
}

/// The request of the update `id` from the example's request text: the id set, both deadlines
/// `later` seconds behind the example's, and the target and the result inside the update's own
/// directory, whatever paths the example names, so no update writes outside it.
pub fn laid_request(text: &str, id: &str, later: u64) -> Result<String, String> {
    let mut value: Value = serde_json::from_str(text)
        .map_err(|e| format!("the example's request is not JSON: {e}"))?;
    let fields = value
        .as_object_mut()
        .ok_or("the example's request is not an object")?;
    fields.insert("id".into(), id.into());
    fields.insert("target".into(), "dashboard".into());
    fields.insert("result".into(), "result.json".into());
    for field in ["duty_deadline_seconds", "deadline_seconds"] {
        let seconds = fields.get(field).and_then(Value::as_u64);
        let laid = seconds.and_then(|seconds| seconds.checked_add(later));
        let laid = laid.ok_or_else(|| format!("the example's {field} is no count"))?;
        fields.insert(field.into(), laid.into());
    }
    Ok(format!("{value:#}\n"))
}

/// Starts the update's workflow by the library's `start`, the call `request` makes: on the task
/// queue, under the request's id, refusing an id that ran before.
async fn start_one(client: Client, request: Request) -> Result<(), Fault> {
    let id = request.id().to_owned();
    let started = workflow::start(&client, request).await.map(|_| ());
    started.map_err(|e| Fault(format!("update {id}: it did not start: {e}")))
}

/// The history of the update `id`'s workflow, as the server holds it, or why it does not read.
async fn history(client: &Client, id: &str) -> Result<Vec<HistoryEvent>, String> {
    let handle = client.get_workflow_handle::<TargetUpdate>(id);
    let options = WorkflowFetchHistoryOptions::default();
    let events = handle.fetch_history(options).into_events().await;
    events.map_err(|e| e.to_string())
}

/// The moment a file of the runtime appeared at its name: the runtime lays it under another name,
/// syncs it and links it into place, and the link sets the inode's change time, where the file's
/// modification time stands at its writing ahead of the sync. The entry at the name is read itself,
/// by [`in_place`], since the runtime links a regular file there and no other entry.
pub fn appeared(path: &Path) -> std::io::Result<SystemTime> {
    use std::os::unix::fs::MetadataExt;
    let metadata = in_place(path)?;
    let nanos = u32::try_from(metadata.ctime_nsec()).unwrap_or(0);
    let seconds = u64::try_from(metadata.ctime()).unwrap_or(0);
    Ok(SystemTime::UNIX_EPOCH + Duration::new(seconds, nanos))
}

/// The one pair of deadlines of a run, its duty deadline and its deadline in seconds, from every
/// update's id and pair in `updates`; a fault that names the first update whose pair is not the
/// first one's, and where `updates` is empty.
pub fn one_pair(updates: &[(&str, (u64, u64))]) -> Result<(u64, u64), Fault> {
    let (_, first) = *(updates.first()).ok_or_else(|| Fault("the run has no update".into()))?;
    match updates.iter().find(|(_, pair)| *pair != first) {
        Some((id, (duty, deadline))) => Err(Fault(format!(
            "update {id}: its deadlines of {duty} and {deadline} s are not the {} and {} s of the \
             run's first",
            first.0, first.1
        ))),
        None => Ok(first),
    }
}

/// The run's parameters with the deadlines of its updates' requests, by [`one_pair`], the
/// example's with any window added, so arms whose deadlines differ compare as differing workloads.
fn with_deadlines(mut parameters: Value, prepared: &[Prepared]) -> Result<Value, Fault> {
    let pair = |p: &Prepared| {
        let request = &p.request;
        (request.duty_deadline_seconds(), request.deadline_seconds())
    };
    let pairs: Vec<_> = (prepared.iter())
        .map(|p| (p.update.id.as_str(), pair(p)))
        .collect();
    let (duty, deadline) = one_pair(&pairs)?;
    parameters["duty_deadline_s"] = duty.into();
    parameters["deadline_s"] = deadline.into();
    Ok(parameters)
}

/// The moment of an event, on the server's clock.
fn at(event: &HistoryEvent) -> Option<SystemTime> {
    SystemTime::try_from(event.event_time?).ok()
}

/// The event by which the history records the last completion of an activity of the type
/// `activity`.
fn completed<'a>(events: &'a [HistoryEvent], activity: &str) -> Option<&'a HistoryEvent> {
    let scheduled: Vec<i64> = events
        .iter()
        .filter(|event| {
            matches!(&event.attributes,
                Some(Attributes::ActivityTaskScheduledEventAttributes(scheduled))
                if scheduled.activity_type.as_ref().is_some_and(|kind| kind.name == activity))
        })
        .map(|event| event.event_id)
        .collect();
    events.iter().rfind(|event| {
        matches!(&event.attributes,
            Some(Attributes::ActivityTaskCompletedEventAttributes(done))
            if scheduled.contains(&done.scheduled_event_id))
    })
}

/// Whether the history records its workflow's close.
pub fn closed(events: &[HistoryEvent]) -> bool {
    events.iter().any(|event| {
        matches!(
            event.event_type(),
            EventType::WorkflowExecutionCompleted
                | EventType::WorkflowExecutionFailed
                | EventType::WorkflowExecutionTimedOut
                | EventType::WorkflowExecutionCanceled
                | EventType::WorkflowExecutionTerminated
                | EventType::WorkflowExecutionContinuedAsNew
        )
    })
}

/// Whether the history holds no timer that fired and no activity scheduled behind `from` and at
/// or ahead of `to`: the workflow waited, as it does on an answer, over that time. One with no time
/// counts inside it. The owner's assignment, the history's first scheduling of an assignment, laid
/// the instruction whose appearance is `from`, so its scheduling, where it has a time, is ahead of
/// the window whatever its stamp reads: a file's change time is the kernel's coarse clock, which can
/// stand ahead of the server's stamp of that scheduling. A history with no assignment scheduled is
/// not quiet.
pub fn quiet(events: &[HistoryEvent], from: SystemTime, to: SystemTime) -> bool {
    let assign = ActivityDefinition::name(&Activities::assign);
    let owners = events.iter().find(|event| {
        matches!(&event.attributes,
            Some(Attributes::ActivityTaskScheduledEventAttributes(scheduled))
            if scheduled.activity_type.as_ref().is_some_and(|kind| kind.name == assign))
    });
    let Some(owners) = owners else {
        return false;
    };
    !events.iter().any(|event| {
        let kind = event.event_type();
        let inside = |t| event.event_id != owners.event_id && t > from && t <= to;
        at(event).is_none_or(inside)
            && matches!(
                kind,
                EventType::TimerFired | EventType::ActivityTaskScheduled
            )
    })
}

/// Whether an activity of the history stood open at the moment `when`, by [`open_over`].
pub fn open_at(events: &[HistoryEvent], when: SystemTime) -> bool {
    open_over(events, when, when)
}

/// Whether an activity of the history stood open over the moments `from` to `to`: scheduled by
/// `to` and not ended by `from`, by its completion, its failure, its timeout or its cancellation;
/// or, where it was retried or the server timed its started attempt out, still inside the
/// start-to-close timeout behind its last attempt's start. The history records no attempt ahead
/// of the last, and the server's timeout does not tell that the attempt's command ended, so a
/// command can run on the worker until then, behind the activity's end as well; with no timeout
/// recorded such an activity stands open from its scheduling on. A failure and a cancellation of
/// a started attempt are recorded by its worker's report alone, so they end it. An end with no
/// start recorded can stand behind an earlier attempt that the server timed out; it ends the
/// activity, since the runtime retries only a resolution, a laying and a reply, which start no
/// command, so what that attempt still runs ends with its worker. A scheduling with no time counts
/// scheduled by `to`, and an end with no time ends nothing.
pub fn open_over(events: &[HistoryEvent], from: SystemTime, to: SystemTime) -> bool {
    let ended = |e: &&HistoryEvent| at(e).is_some_and(|t| t <= from);
    let ended: Vec<_> = events.iter().filter(ended).collect();
    let done = |id| {
        ended.iter().any(|e| match &e.attributes {
            Some(Attributes::ActivityTaskCompletedEventAttributes(d)) => d.scheduled_event_id == id,
            Some(Attributes::ActivityTaskFailedEventAttributes(d)) => d.scheduled_event_id == id,
            Some(Attributes::ActivityTaskTimedOutEventAttributes(d)) => d.scheduled_event_id == id,
            Some(Attributes::ActivityTaskCanceledEventAttributes(d)) => d.scheduled_event_id == id,
            _ => false,
        })
    };
    let timed_out = |id| {
        events.iter().any(|e| {
            matches!(&e.attributes,
                Some(Attributes::ActivityTaskTimedOutEventAttributes(d))
                if d.scheduled_event_id == id)
        })
    };
    // The moment up to which the audit holds the activity `scheduled` open, where it was retried or
    // a started attempt timed out; none where neither was, and the end of time where its timeout is
    // unknown.
    let outlived = |scheduled: &HistoryEvent| {
        let id = scheduled.event_id;
        let last = events.iter().find_map(|e| match &e.attributes {
            Some(Attributes::ActivityTaskStartedEventAttributes(s))
                if s.scheduled_event_id == id && (s.attempt > 1 || timed_out(id)) =>
            {
                Some(at(e))
            }
            _ => None,
        })?;
        let timeout = match &scheduled.attributes {
            Some(Attributes::ActivityTaskScheduledEventAttributes(s)) => s.start_to_close_timeout,
            _ => None,
        };
        let timeout = timeout.and_then(|t| {
            Some(Duration::new(
                u64::try_from(t.seconds).ok()?,
                u32::try_from(t.nanos).ok()?,
            ))
        });
        Some(last.zip(timeout).map(|(last, timeout)| last + timeout))
    };
    events.iter().any(|e| {
        let scheduled =
            e.event_type() == EventType::ActivityTaskScheduled && at(e).is_none_or(|t| t <= to);
        let may_run = || outlived(e).is_some_and(|until| until.is_none_or(|until| from < until));
        scheduled && (!done(e.event_id) || may_run())
    })
}

/// Refuses a recovery where the history of any of its updates `ids`, `histories` by their ids, shows
/// an activity open over the kill, by [`open_over`] between the clocks' readings on either side of
/// it: `ahead`, at which the worker ran, and the kill's own moment `kill`; and where `histories`
/// holds none of an update.
pub fn open_at_kill(
    ids: &[&str],
    histories: &[(String, Vec<HistoryEvent>)],
    ahead: SystemTime,
    kill: SystemTime,
) -> Result<(), Fault> {
    let read = |id: &str| (histories.iter()).any(|(read, events)| read == id && !events.is_empty());
    if let Some(id) = ids.iter().find(|id| !read(id)) {
        let none = format!("update {id}: no history at the audit of the kill");
        return Err(Fault(none));
    }
    let mut open = histories.iter();
    match open.find(|(_, events)| open_over(events, ahead, kill)) {
        Some((id, _)) => Err(Fault(format!(
            "update {id}: an activity stood open at the kill"
        ))),
        None => Ok(()),
    }
}

/// What a pass of the recovery's settle read of one update: its history, or why it does not read,
/// whether an answer to it was sent, and whether each answer it is owed is due.
pub struct Seen {
    pub id: String,
    pub history: Result<Vec<HistoryEvent>, String>,
    pub answered: bool,
    pub due: bool,
}

/// What keeps the kill waiting behind a pass that read `seen` at `now`, by the first update that
/// is not settled; none where each is. An update is settled where its history shows no activity
/// open and its reply completed, or its instruction laid, no answer sent and that answer due by
/// the owner's rule, so no part of the owner's delay stands in the time to the last result. The
/// owner's `failure`, where one is, is the run's fault.
pub fn unsettled(
    failure: Option<String>,
    seen: &[Seen],
    now: SystemTime,
) -> Result<Option<String>, Fault> {
    if let Some(why) = failure {
        return Err(Fault(why));
    }
    let reply = ActivityDefinition::name(&Activities::reply);
    let assign = ActivityDefinition::name(&Activities::assign);
    Ok(seen.iter().find_map(|update| {
        let why = match &update.history {
            Err(e) => format!("its history does not read: {e}"),
            Ok(events) => {
                let replied = completed(events, reply).is_some();
                let waits = completed(events, assign).is_some() && !update.answered && update.due;
                if (replied || waits) && !open_at(events, now) {
                    return None;
                }
                "its instruction is not laid, an activity is open, or an answer went or is not due"
                    .into()
            }
        };
        Some(format!("update {}: {why}", update.id))
    }))
}

/// Refuses a recovery where an answer owed to an update open at the kill, `due` by its id with
/// the moment it came due, came due behind the kill: an instruction laid behind the settle's
/// reading, as a handoff the kill fell inside lays, puts a part of the owner's delay in the time.
pub fn due_behind_kill(due: &[(String, SystemTime)], kill: SystemTime) -> Result<(), Fault> {
    match due.iter().find(|(_, at)| *at > kill) {
        Some((id, _)) => Err(Fault(format!(
            "update {id}: an answer came due behind the kill"
        ))),
        None => Ok(()),
    }
}

/// Whether the signal KILL ended a worker, by its status, which does not name the signal's sender.
pub fn ended_by_kill(status: ExitStatus) -> bool {
    use std::os::unix::process::ExitStatusExt;
    status.signal() == Some(rustix::process::Signal::KILL.as_raw())
}

/// An update's times from its history: its acceptance, its workflow tasks, those of them a
/// worker completed, and its reply; none where the acceptance, a workflow task started or the
/// reply's completion has no time, since the times that are left would stand for others.
pub fn times(events: &[HistoryEvent]) -> Option<Times> {
    let of = |kind| {
        events
            .iter()
            .filter(move |event| event.event_type() == kind)
    };
    let done: Vec<i64> = (events.iter())
        .filter_map(|event| match &event.attributes {
            Some(Attributes::WorkflowTaskCompletedEventAttributes(d)) => Some(d.started_event_id),
            _ => None,
        })
        .collect();
    let completed_tasks = of(EventType::WorkflowTaskStarted)
        .filter(|event| done.contains(&event.event_id))
        .map(at)
        .collect::<Option<_>>()?;
    let replied = match completed(events, ActivityDefinition::name(&Activities::reply)) {
        Some(reply) => Some(at(reply)?),
        None => None,
    };
    Some(Times {
        accepted: of(EventType::WorkflowExecutionStarted).find_map(at)?,
        tasks: of(EventType::WorkflowTaskStarted)
            .map(at)
            .collect::<Option<_>>()?,
        completed_tasks,
        replied,
    })
}

/// The latest moment a run waits for the result of a request of the deadline `deadline` whose
/// start replied at `replied`: the grace behind the deadline counted from the reply. The reply
/// comes behind the server's acceptance, so the wait ends no earlier than the grace counted from
/// the acceptance, which the line holds each result to.
fn grace_end(replied: Instant, deadline: Duration) -> Instant {
    replied + deadline + Duration::from_secs(GRACE_SECONDS)
}

/// The arrivals of a run: `count` of them one `interval` apart from its start, over an arrival
/// window of `window`, each answered `answer` behind its instruction's appearance.
pub struct Arrivals {
    pub count: u64,
    pub interval: Duration,
    pub window: Duration,
    pub answer: Duration,
}

/// The lead from the end of the meter's first reading to the first send, and the most that the
/// meter's first reading of the idle window may end behind its instruction's appearance.
pub const LEAD: Duration = Duration::from_millis(50);

/// The bound of a meter's readings at each end of its window.
const METER: Duration = Duration::from_millis(METER_MS);

/// The start of the schedule `arrivals`, `LEAD` from now, its window's end on the same clock, and
/// its arrival window on the host's wall clock; a fault where the window ends past the range of
/// either clock.
pub fn schedule(arrivals: &Arrivals) -> Result<(Instant, Instant, Window), Fault> {
    let (now, wall) = clocks();
    let (start, at) = (now + LEAD, wall + LEAD);
    let ends = start.checked_add(arrivals.window);
    let (ends, end) = (ends.zip(at.checked_add(arrivals.window))).ok_or_else(|| {
        let seconds = arrivals.window.as_secs();
        Fault(format!(
            "the arrival window of {seconds} seconds ends past the clocks' range"
        ))
    })?;
    Ok((start, ends, Window { start: at, end }))
}

/// The load scenario: open arrivals, with the groups' CPU time and memory read from the lead
/// ahead of the first arrival to the last result where `stack` is given; it returns the run's
/// line.
pub async fn load(
    namespace: &str,
    example: &Path,
    arrivals: &Arrivals,
    stack: Option<&Stack>,
    parameters: Value,
) -> Result<String, Fault> {
    let mut driver = Driver::new(namespace, example).await?;
    let ran = load_on(&mut driver, arrivals, stack, parameters).await;
    driver.ended(ran)
}

/// [`load`] on the run's driver.
async fn load_on(
    driver: &mut Driver,
    arrivals: &Arrivals,
    stack: Option<&Stack>,
    parameters: Value,
) -> Result<String, Fault> {
    driver.warm(arrivals.answer).await?;
    let prepared = driver.prepare_all(arrivals.count, arrivals.answer)?;
    let parameters = with_deadlines(parameters, &prepared)?;
    let roots = stack.map(|stack| stack.roots(driver.worker_pid()));
    // The readings end where the run sees the last result, whatever the starts' replies do.
    let results = prepared.iter().map(|p| p.update.result.clone()).collect();
    let meter = roots.map(|roots| Meter::start(roots, End::Files(results), METER));
    let meter = meter.transpose()?;
    let (start, _, window) = schedule(arrivals)?;
    let until = driver.send(&prepared, arrivals.interval, start).await?;
    let mut updates: Vec<Update> = prepared.into_iter().map(|p| p.update).collect();
    driver.wait(&updates, until).await?;
    let readings = meter.map(read_window).transpose()?;
    driver.histories(&mut updates, until).await?;
    accepted_late(&updates, window.start, arrivals.interval)?;
    let mut figures = Map::new();
    if let Some((cpu, peak)) = readings {
        figures.insert(WORKER_OWN_CPU_MS.into(), json!(cpu.worker_own));
        for (at, group) in GROUPS.iter().enumerate() {
            figures.insert(format!("{group}_cpu_ms"), json!(cpu.groups[at]));
            figures.insert(format!("{group}_peak_mib"), json!(peak[at]));
        }
    }
    driver.owner.settled().await?;
    driver.clocks_held()?;
    line(&Run {
        example: driver.example.clone(),
        parameters,
        kind: Kind::Load(window),
        updates,
        figures,
    })
}

/// Refuses an idle window that ends at `end` where that moment, with the meter's bound `bound`
/// behind it, does not stand ahead of the acceptance `accepted` plus each of the request's two
/// deadlines, `duty` and `deadline`: what the workflow does at a deadline is no cost of an update
/// at rest.
pub fn ahead_of_deadlines(
    accepted: SystemTime,
    end: SystemTime,
    bound: Duration,
    duty: Duration,
    deadline: Duration,
) -> Result<(), Fault> {
    for (name, after) in [("duty deadline", duty), ("deadline", deadline)] {
        if end + bound >= accepted + after {
            return Err(Fault(format!(
                "update idle: the window's end, with the bound of {} ms behind it, does not stand \
                 ahead of the {name}, {} s behind the acceptance; the run is invalid",
                bound.as_millis(),
                after.as_secs_f64()
            )));
        }
    }
    Ok(())
}

/// The idle scenario: one update open and unanswered, its deadlines `seconds` behind the
/// example's, read over `seconds` from its instruction's appearance. The owner is held over the
/// window, so its answer and what the answer starts stand behind the readings; then it answers,
/// and the run ends as any run does. It returns the run's line.
pub async fn idle(
    namespace: &str,
    example: &Path,
    seconds: u64,
    stack: &Stack,
    parameters: Value,
) -> Result<String, Fault> {
    let mut driver = Driver::new(namespace, example).await?;
    let ran = idle_on(&mut driver, seconds, stack, parameters).await;
    driver.ended(ran)
}

/// [`idle`] on the run's driver.
async fn idle_on(
    driver: &mut Driver,
    seconds: u64,
    stack: &Stack,
    parameters: Value,
) -> Result<String, Fault> {
    driver.warm(Duration::from_millis(LOAD_ANSWER_MS)).await?;
    let open = driver.prepare("idle", seconds, Duration::ZERO)?;
    let parameters = with_deadlines(parameters, std::slice::from_ref(&open))?;
    driver.owner.hold(true);
    driver.owe(&open);
    start_one(driver.client.clone(), open.request.clone()).await?;
    let until = grace_end(Instant::now(), open.update.deadline);
    let instruction = &open.instructions[0].1;
    let appeared = loop {
        if let Some(at) = instructed(instruction)? {
            break at;
        }
        if Instant::now() >= until {
            return Err(Fault("update idle: no instruction was laid".into()));
        }
        tokio::time::sleep(POLL).await;
    };
    let end = appeared + Duration::from_secs(seconds);
    let meter = Meter::start(stack.roots(driver.worker_pid()), End::At(end), METER)?;
    let lag = SystemTime::now()
        .duration_since(appeared)
        .unwrap_or_default();
    if lag > LEAD {
        return Err(Fault(format!(
            "update idle: the readings started {} ms behind the instruction's appearance, past \
             {} ms; the run is invalid",
            lag.as_millis(),
            LEAD.as_millis()
        )));
    }
    tokio::time::sleep(end.duration_since(SystemTime::now()).unwrap_or_default()).await;
    let (cpu, peak) = read_window(meter)?;
    // Holding the answers holds none of the workflow's timers: a deadline at the window's end or
    // inside it puts its work in the readings, and so does any other timer that fires inside it.
    let events = (driver.history("idle").await)
        .map_err(|e| Fault(format!("update idle: its history: {e}")))?;
    let accepted = times(&events).ok_or_else(|| untimed("idle"))?.accepted;
    let duty = Duration::from_secs(open.request.duty_deadline_seconds());
    ahead_of_deadlines(accepted, end, METER, duty, open.update.deadline)?;
    if !quiet(&events, appeared, end) {
        return Err(Fault(
            "update idle: a timer fired or an activity was scheduled inside the idle window, or its \
             history holds no assignment; the run is invalid"
                .into(),
        ));
    }
    driver.owner.hold(false);
    let mut updates = vec![open.update];
    driver.wait(&updates, until).await?;
    driver.histories(&mut updates, until).await?;
    let mut figures = Map::new();
    for (at, group) in GROUPS.iter().enumerate() {
        figures.insert(format!("{group}_idle_cpu_s"), json!(cpu.groups[at] / 1e3));
        figures.insert(format!("{group}_peak_mib"), json!(peak[at]));
    }
    driver.owner.settled().await?;
    driver.clocks_held()?;
    line(&Run {
        example: driver.example.clone(),
        parameters,
        kind: Kind::Idle,
        updates,
        figures,
    })
}

/// The recovery scenario: at the arrival window's end the owner holds its answers until one pass
/// of the settle finds every update settled, by [`unsettled`], so every update open at the kill is
/// open in its assignment and no activity is open on the worker. Then the worker is killed by its
/// process id, the next one starts at once, and the owner answers again. It returns the run's
/// line, none where the kill's moment is not known, by [`Worker::kill`], or the killed worker left
/// a command, or a history shows an activity open over the kill, or an answer owed to an update
/// open at it came due behind it. The settle waits for each such answer to come due, so the owner
/// sends them in its first pass behind the kill.
pub async fn recovery(
    namespace: &str,
    example: &Path,
    arrivals: &Arrivals,
    parameters: Value,
) -> Result<String, Fault> {
    let mut driver = Driver::new(namespace, example).await?;
    let ran = recovery_on(&mut driver, arrivals, parameters).await;
    driver.ended(ran)
}

/// [`recovery`] on the run's driver.
async fn recovery_on(
    driver: &mut Driver,
    arrivals: &Arrivals,
    parameters: Value,
) -> Result<String, Fault> {
    driver.warm(arrivals.answer).await?;
    let prepared = driver.prepare_all(arrivals.count, arrivals.answer)?;
    let parameters = with_deadlines(parameters, &prepared)?;
    let (start, end, window) = schedule(arrivals)?;
    // The owner holds from the window's end on, whatever the starts' answers do.
    driver.owner.hold_from(end);
    let until = driver.send(&prepared, arrivals.interval, start).await?;
    tokio::time::sleep_until(end.into()).await;
    // The kill waits for one pass that reads every update settled at its reading.
    loop {
        let mut seen = Vec::new();
        for id in prepared.iter().map(|prepared| &prepared.update.id) {
            seen.push(Seen {
                id: id.clone(),
                history: driver.history(id).await,
                answered: driver.owner.answered(id),
                due: driver.owner.due(id)?,
            });
        }
        let unsettled = unsettled(driver.owner.failure(), &seen, SystemTime::now())?;
        let Some(why) = unsettled else { break };
        if Instant::now() >= until {
            return Err(Fault(format!("{why}, at the limit of the settle")));
        }
        tokio::time::sleep(POLL).await;
    }
    let mut old = driver.worker.take().expect("the run's worker");
    let stood = left_behind()?;
    let (ahead, kill) = old.kill(Duration::from_millis(KILL_MS))?;
    let open: Vec<usize> = (0..prepared.len())
        .filter(|&at| !prepared[at].update.result.exists())
        .collect();
    driver.start_worker()?;
    driver.owner.hold(false);
    let status = old
        .reap()
        .map_err(|e| Fault(format!("the killed worker: {e}")))?;
    if !ended_by_kill(status) {
        return Err(Fault(format!(
            "the worker ended ahead of its kill, {status}"
        )));
    }
    none_left(&stood)?;
    drop(old);
    let mut updates: Vec<Update> = prepared.into_iter().map(|p| p.update).collect();
    driver.wait(&updates, until).await?;
    // A timer can schedule an activity behind the last pass, which the histories tell; every
    // update's, with its reply or its result as well, since a reply or a result does not tell
    // that no other activity of it ran at the kill.
    let mut histories = Vec::new();
    let ids: Vec<&str> = updates.iter().map(|update| update.id.as_str()).collect();
    for id in &ids {
        let events = driver.history(id).await;
        let events = events.map_err(|e| Fault(format!("update {id}: {e}")))?;
        histories.push((id.to_string(), events));
    }
    open_at_kill(&ids, &histories, ahead, kill)?;
    let ids: Vec<&String> = open.iter().map(|&at| &updates[at].id).collect();
    due_behind_kill(&driver.owner.came_due(&ids)?, kill)?;
    driver.histories(&mut updates, until).await?;
    accepted_late(&updates, window.start, arrivals.interval)?;
    driver.owner.settled().await?;
    driver.clocks_held()?;
    line(&Run {
        example: driver.example.clone(),
        parameters,
        kind: Kind::Recovery { window, kill, open },
        updates,
        figures: Map::new(),
    })
}
