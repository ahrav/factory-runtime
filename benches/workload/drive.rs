//! The driver of one run on the stack that `./check.sh` starts: a namespace and a worker of the
//! run's own, the updates' directories, the open arrivals, the scripted owner, the wait for the
//! results, the histories and the readings of `/proc`. The worker is the binary's `worker`
//! subcommand as a child process, on the example's applier and verifier; requests and answers
//! go by the library calls behind `request` and `answer`, on one client.
//!
//! The run works in a directory of its own making under the system's temporary directory, which
//! the caller trusts as `docs/TRUST.md` states, and removes it and its processes on every end.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use factory_runtime::connection::Target;
use factory_runtime::update::Request;
use factory_runtime::workflow::{Activities, DashboardUpdate, TASK_QUEUE};
use temporalio_client::grpc::WorkflowService;
use temporalio_client::{
    tonic, Client, RegisterNamespaceOptions, WorkflowFetchHistoryOptions, WorkflowIdReusePolicy,
    WorkflowSignalOptions, WorkflowStartOptions,
};
use temporalio_common::protos::temporal::api::enums::v1::EventType;
use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;
use temporalio_common::ActivityDefinition;

use factory_runtime::update::Outcome;
use serde_json::{json, Map, Value};
use temporalio_common::protos::temporal::api::history::v1::HistoryEvent;

use crate::record::{line, oracle, Fault, Kind, Run, Times, Update};
use crate::rules::{late, send_at, GRACE_SECONDS, LATE_MS, LOAD_ANSWER_MS};

/// How often the owner, the wait for results and the wait for files look again.
const POLL: Duration = Duration::from_millis(10);

/// A directory of the run's own, removed with what it holds when dropped.
struct Workdir(PathBuf);

impl Workdir {
    fn new() -> Result<Workdir, Fault> {
        let base = std::path::absolute(std::env::temp_dir()).map_err(|e| Fault(e.to_string()))?;
        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = base.join(format!(
            "factory-runtime-bench-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir(&path).map_err(|e| Fault(format!("no work directory: {e}")))?;
        Ok(Workdir(path))
    }
}

impl Drop for Workdir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A worker process, ended by its process id and reaped when dropped.
struct Worker(Child);

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// One answer the owner owes: the update, its present owner, its instruction, and how long
/// behind the instruction's appearance the answer goes.
struct Due {
    id: String,
    name: String,
    instruction: PathBuf,
    after: Duration,
    answered: bool,
}

/// The scripted owner: it answers each update `after` behind its instruction file's appearance,
/// by the file's time, unless it is held; a held answer goes once the hold ends.
struct Owner {
    dues: Arc<Mutex<Vec<Due>>>,
    held: Arc<AtomicBool>,
    task: tokio::task::JoinHandle<()>,
}

impl Owner {
    fn start(client: Client) -> Owner {
        let dues: Arc<Mutex<Vec<Due>>> = Arc::default();
        let held: Arc<AtomicBool> = Arc::default();
        let (looked, holding) = (dues.clone(), held.clone());
        let task = tokio::spawn(async move {
            loop {
                tokio::time::sleep(POLL).await;
                if holding.load(Ordering::SeqCst) {
                    continue;
                }
                let now = SystemTime::now();
                let mut dues = looked.lock().expect("the owner's list");
                for due in dues.iter_mut().filter(|due| !due.answered) {
                    let appeared = fs::metadata(&due.instruction).and_then(|m| m.modified());
                    if appeared.is_ok_and(|at| now >= at + due.after) {
                        due.answered = true;
                        let handle = client.get_workflow_handle::<DashboardUpdate>(&due.id);
                        let name = due.name.clone();
                        // A signal to an update that has ended already is refused and leaves
                        // it as it ended.
                        tokio::spawn(async move {
                            let options = WorkflowSignalOptions::default();
                            let _ = handle.signal(DashboardUpdate::answer, name, options).await;
                        });
                    }
                }
            }
        });
        Owner { dues, held, task }
    }

    /// The instruction stands in `assignments/<name>/<id>.md` beside the result file; `owe`
    /// returns its path.
    fn owe(&self, request: &Request, after: Duration) -> PathBuf {
        let beside = request.result().parent().unwrap_or(Path::new("/"));
        let instruction = beside
            .join("assignments")
            .join(request.owner())
            .join(format!("{}.md", request.id()));
        self.dues.lock().expect("the owner's list").push(Due {
            id: request.id().to_owned(),
            name: request.owner().to_owned(),
            instruction: instruction.clone(),
            after,
            answered: false,
        });
        instruction
    }

    fn hold(&self, on: bool) {
        self.held.store(on, Ordering::SeqCst);
    }

    fn answered(&self, id: &str) -> bool {
        let dues = self.dues.lock().expect("the owner's list");
        dues.iter().any(|due| due.id == id && due.answered)
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// An update laid ahead of its send: its owner's instruction's path, the update as a line counts
/// it, and its request.
struct Prepared {
    instruction: PathBuf,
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
    example: PathBuf,
    work: Workdir,
    workers: u32,
}

impl Driver {
    /// Registers `namespace` on the server that `TEMPORAL_ADDRESS` names, with no question ahead
    /// of the registration and a namespace the server holds already counted as registered, and
    /// starts the run's worker on the example's scripts.
    pub async fn new(namespace: &str, example: &Path) -> Result<Driver, Fault> {
        let example = std::path::absolute(example).map_err(|e| Fault(e.to_string()))?;
        if example
            .to_str()
            .is_none_or(|text| text.contains(char::is_whitespace))
        {
            return Err(Fault(
                "the example's path is not UTF-8 text with no blank".into(),
            ));
        }
        let address = Target::from_env()
            .map_err(|e| Fault(e.to_string()))?
            .address;
        let target = Target {
            address,
            namespace: namespace.to_owned(),
        };
        let client = target.connect().await.map_err(|e| Fault(e.to_string()))?;
        let options = RegisterNamespaceOptions::builder()
            .namespace(namespace.to_owned())
            .description("a run of the workload of ./bench.sh")
            .build();
        match client
            .clone()
            .register_namespace(tonic::Request::new(options.into()))
            .await
        {
            Ok(_) => {}
            Err(status) if status.code() == tonic::Code::AlreadyExists => {}
            Err(status) => return Err(Fault(format!("the namespace did not register: {status}"))),
        }
        let mut driver = Driver {
            owner: Owner::start(client.clone()),
            worker: None,
            client,
            namespace: namespace.to_owned(),
            example,
            work: Workdir::new()?,
            workers: 0,
        };
        driver.start_worker()?;
        Ok(driver)
    }

    /// Starts a worker of the run's namespace in the run's directory.
    fn start_worker(&mut self) -> Result<(), Fault> {
        self.workers += 1;
        let script = |name: &str| format!("sh {}", self.example.join(name).display());
        let log = fs::File::create(self.work.0.join(format!("worker-{}.log", self.workers)))
            .map_err(|e| Fault(format!("no worker log: {e}")))?;
        let child = Command::new(env!("CARGO_BIN_EXE_factory-runtime"))
            .args([
                "worker",
                "--apply",
                &script("apply.sh"),
                "--verify",
                &script("verify.sh"),
            ])
            .current_dir(&self.work.0)
            .env("TEMPORAL_NAMESPACE", &self.namespace)
            .stdin(Stdio::null())
            .stdout(log.try_clone().map_err(|e| Fault(e.to_string()))?)
            .stderr(log)
            .spawn()
            .map_err(|e| Fault(format!("the worker did not start: {e}")))?;
        self.worker = Some(Worker(child));
        Ok(())
    }

    /// The worker's process id.
    pub fn worker_pid(&self) -> u32 {
        self.worker.as_ref().map_or(0, |worker| worker.0.id())
    }

    /// Lays the update `id`: a directory of its own with the example's request, with the id and
    /// with both deadlines `later` seconds behind the example's, and the request's target with
    /// `dashboard.md`. The owner answers it `after` behind its instruction's appearance.
    fn prepare(&self, id: &str, later: u64, after: Duration) -> Result<Prepared, Fault> {
        let fault = |e: String| Fault(format!("update {id}: {e}"));
        let text = fs::read_to_string(self.example.join("request.json"))
            .map_err(|e| fault(format!("the example's request does not read: {e}")))?;
        let mut value: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| fault(e.to_string()))?;
        value["id"] = id.into();
        for field in ["duty_deadline_seconds", "deadline_seconds"] {
            let seconds = value[field].as_u64().unwrap_or(0);
            value[field] = (seconds + later).into();
        }
        let dir = self.work.0.join(id);
        let file = dir.join("request.json");
        fs::create_dir(&dir)
            .and_then(|()| fs::write(&file, format!("{value:#}\n")))
            .map_err(|e| fault(e.to_string()))?;
        let request = Request::read(&file)
            .and_then(|request| request.check().map(|()| request))
            .and_then(|request| request.check_paths().map(|()| request))
            .map_err(|e| fault(e.to_string()))?;
        let target = request.target().join("dashboard.md");
        fs::create_dir_all(request.target())
            .and_then(|()| fs::write(&target, "# Dashboard\n"))
            .map_err(|e| fault(e.to_string()))?;
        let instruction = self.owner.owe(&request, after);
        let update = Update {
            id: id.to_owned(),
            result: request.result().to_owned(),
            target,
            line: format!("- {} (request {id})", request.change()),
            deadline: Duration::from_secs(request.deadline_seconds()),
            times: None,
        };
        Ok(Prepared {
            instruction,
            update,
            request,
        })
    }

    /// Sends each prepared update at its moment of the schedule counted from `start`, whatever
    /// the replies do: each start is a task of its own. A send later than `bound` behind its
    /// moment makes the run invalid.
    async fn send(
        &self,
        prepared: &[Prepared],
        interval: Duration,
        bound: Duration,
        start: Instant,
    ) -> Result<(), Fault> {
        let mut sends = Vec::new();
        let mut late_send = None;
        for (k, update) in (0u64..).zip(prepared) {
            let scheduled = send_at(k, interval);
            tokio::time::sleep_until((start + scheduled).into()).await;
            let sent = start.elapsed();
            if late_send.is_none() && late(scheduled, sent, bound) {
                late_send = Some((&update.update.id, sent - scheduled));
            }
            sends.push(tokio::spawn(start_one(
                self.client.clone(),
                update.request.clone(),
            )));
        }
        for (update, send) in prepared.iter().zip(sends) {
            let started = send.await.map_err(|e| Fault(e.to_string()))?;
            started.map_err(|e| {
                Fault(format!(
                    "update {}: it did not start: {e}",
                    update.update.id
                ))
            })?;
        }
        match late_send {
            Some((id, by)) => Err(Fault(format!(
                "update {id}: sent {} ms behind its moment, past the bound of {} ms; the run is \
                 invalid",
                by.as_millis(),
                bound.as_millis()
            ))),
            None => Ok(()),
        }
    }

    /// Waits until every update has its result file, or until `until`.
    async fn wait(&self, updates: &[Update], until: Instant) {
        while Instant::now() < until && !updates.iter().all(|update| update.result.exists()) {
            tokio::time::sleep(POLL).await;
        }
    }

    /// Reads each update's times from its workflow's history.
    async fn histories(&self, updates: &mut [Update]) {
        for update in updates {
            update.times = self.times(&update.id).await;
        }
    }

    async fn times(&self, id: &str) -> Option<Times> {
        let handle = self.client.get_workflow_handle::<DashboardUpdate>(id);
        let options = WorkflowFetchHistoryOptions::default();
        let events = handle.fetch_history(options).into_events().await.ok()?;
        let at = |event: &HistoryEvent| SystemTime::try_from(event.event_time?).ok();
        let of = |kind| {
            events
                .iter()
                .filter(move |event| event.event_type() == kind)
        };
        let accepted = of(EventType::WorkflowExecutionStarted).find_map(at)?;
        let tasks = of(EventType::WorkflowTaskStarted).filter_map(at).collect();
        let reply = ActivityDefinition::name(&Activities::reply);
        let scheduled: Vec<i64> = events
            .iter()
            .filter(|event| {
                matches!(&event.attributes,
                    Some(Attributes::ActivityTaskScheduledEventAttributes(scheduled))
                    if scheduled.activity_type.as_ref().is_some_and(|kind| kind.name == reply))
            })
            .map(|event| event.event_id)
            .collect();
        let replied = events
            .iter()
            .filter(|event| {
                matches!(&event.attributes,
                    Some(Attributes::ActivityTaskCompletedEventAttributes(completed))
                    if scheduled.contains(&completed.scheduled_event_id))
            })
            .filter_map(at)
            .next_back();
        Some(Times {
            accepted,
            tasks,
            replied,
        })
    }

    /// The update ahead of the arrivals, which warms the run and stands outside its figures: it
    /// must complete.
    async fn warm(&self, after: Duration) -> Result<(), Fault> {
        let warm = self.prepare("warm", 0, after)?;
        start_one(self.client.clone(), warm.request.clone())
            .await
            .map_err(|e| Fault(format!("the warm update did not start: {e}")))?;
        let until = Instant::now() + warm.update.deadline + Duration::from_secs(GRACE_SECONDS);
        self.wait(std::slice::from_ref(&warm.update), until).await;
        match oracle(std::slice::from_ref(&warm.update))?.first() {
            Some((Outcome::Completed, _)) => Ok(()),
            _ => Err(Fault(
                "update warm: the warm update did not complete".into(),
            )),
        }
    }

    /// The updates `u-1` to `u-<count>`, each answered `after` behind its instruction.
    fn prepare_all(&self, count: u64, after: Duration) -> Result<Vec<Prepared>, Fault> {
        (1..=count)
            .map(|k| self.prepare(&format!("u-{k}"), 0, after))
            .collect()
    }
}

/// Starts the update's workflow as `request` starts it: on the task queue, under the request's
/// id, refusing an id that ran before.
async fn start_one(client: Client, request: Request) -> Result<(), String> {
    let options = WorkflowStartOptions::new(TASK_QUEUE, request.id())
        .id_reuse_policy(WorkflowIdReusePolicy::RejectDuplicate)
        .build();
    client
        .start_workflow(DashboardUpdate::run, request, options)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// The names of the three groups a run reads in `/proc`, in the order of every reading.
pub const GROUPS: [&str; 3] = ["worker", "server", "database"];

/// Linux reports a process's times in clock ticks of 1/100 second to every user program.
const TICK_MS: f64 = 10.0;

/// The server's process id and the database's postmaster, as `./check.sh` hands them to its
/// command in `FACTORY_RUNTIME_SERVER_PID` and `FACTORY_RUNTIME_CLUSTER`, whose `postmaster.pid`
/// names the postmaster first.
pub struct Stack {
    server: u32,
    postmaster: u32,
}

impl Stack {
    pub fn from_env() -> Result<Stack, Fault> {
        let var = |name: &str| {
            std::env::var(name).map_err(|_| Fault(format!("{name} is unset: run under ./bench.sh")))
        };
        let pid = |text: &str, what: &str| {
            text.trim()
                .parse()
                .map_err(|_| Fault(format!("{what} names no process id")))
        };
        let server = pid(
            &var("FACTORY_RUNTIME_SERVER_PID")?,
            "FACTORY_RUNTIME_SERVER_PID",
        )?;
        let cluster = PathBuf::from(var("FACTORY_RUNTIME_CLUSTER")?);
        let text = fs::read_to_string(cluster.join("postmaster.pid"))
            .map_err(|e| Fault(format!("the cluster's postmaster.pid does not read: {e}")))?;
        let postmaster = pid(text.lines().next().unwrap_or(""), "postmaster.pid")?;
        Ok(Stack { server, postmaster })
    }

    fn roots(&self, worker: u32) -> [u32; 3] {
        [worker, self.server, self.postmaster]
    }
}

/// Each process of the host, by its id: its parent's id and its user and system time, that of
/// its ended children included, in ticks.
fn processes() -> HashMap<u32, (u32, u64)> {
    let mut table = HashMap::new();
    for entry in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse().ok())
        else {
            continue;
        };
        let Ok(stat) = fs::read_to_string(entry.path().join("stat")) else {
            continue;
        };
        // The fields behind the command's closing parenthesis, from the state on: the parent's
        // id is the second, utime, stime, cutime and cstime the twelfth to the fifteenth.
        let Some((_, rest)) = stat.rsplit_once(')') else {
            continue;
        };
        let fields: Vec<&str> = rest.split_whitespace().collect();
        let number = |at: usize| {
            fields
                .get(at)
                .and_then(|f| f.parse::<u64>().ok())
                .unwrap_or(0)
        };
        let ticks = number(11) + number(12) + number(13) + number(14);
        table.insert(pid, (number(1) as u32, ticks));
    }
    table
}

/// The group of `root`: the process and its descendants.
fn members(table: &HashMap<u32, (u32, u64)>, root: u32) -> Vec<u32> {
    let mut group = vec![root];
    let mut at = 0;
    while at < group.len() {
        let parent = group[at];
        group.extend(
            table
                .iter()
                .filter(|(_, (ppid, _))| *ppid == parent)
                .map(|(pid, _)| *pid),
        );
        at += 1;
    }
    group.retain(|pid| table.contains_key(pid));
    group
}

/// The CPU time of each group, in milliseconds.
fn cpu_ms(roots: [u32; 3]) -> [f64; 3] {
    let table = processes();
    roots.map(|root| {
        let ticks: u64 = members(&table, root).iter().map(|pid| table[pid].1).sum();
        ticks as f64 * TICK_MS
    })
}

/// The summed proportional set size of each group, in KiB.
fn pss_kib(roots: [u32; 3]) -> [u64; 3] {
    let table = processes();
    roots.map(|root| {
        members(&table, root)
            .iter()
            .filter_map(|pid| fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).ok())
            .filter_map(|text| {
                let line = text.lines().find(|line| line.starts_with("Pss:"))?;
                line.split_whitespace().nth(1)?.parse::<u64>().ok()
            })
            .sum()
    })
}

/// Samples the groups' memory each second on a thread of its own, and keeps each peak.
struct Sampler {
    stop: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<[u64; 3]>,
}

impl Sampler {
    fn start(roots: [u32; 3]) -> Sampler {
        let stop: Arc<AtomicBool> = Arc::default();
        let stopped = stop.clone();
        let thread = std::thread::spawn(move || {
            let mut peak = [0; 3];
            let sample = |peak: &mut [u64; 3]| {
                for (peak, now) in peak.iter_mut().zip(pss_kib(roots)) {
                    *peak = (*peak).max(now);
                }
            };
            loop {
                sample(&mut peak);
                let next = Instant::now() + Duration::from_secs(1);
                while Instant::now() < next {
                    if stopped.load(Ordering::SeqCst) {
                        sample(&mut peak);
                        return peak;
                    }
                    std::thread::sleep(POLL);
                }
            }
        });
        Sampler { stop, thread }
    }

    /// Takes one more sample and returns each group's peak, in MiB.
    fn finish(self) -> [f64; 3] {
        self.stop.store(true, Ordering::SeqCst);
        let peak = self.thread.join().unwrap_or([0; 3]);
        peak.map(|kib| kib as f64 / 1024.0)
    }
}

/// The readings of a window: each group's CPU time from its start, and its memory's peak.
struct Meter {
    roots: [u32; 3],
    before: [f64; 3],
    sampler: Sampler,
}

impl Meter {
    fn start(roots: [u32; 3]) -> Meter {
        Meter {
            roots,
            before: cpu_ms(roots),
            sampler: Sampler::start(roots),
        }
    }

    /// Each group's CPU time over the window in milliseconds, and its peak memory in MiB.
    fn finish(self) -> ([f64; 3], [f64; 3]) {
        let after = cpu_ms(self.roots);
        let peak = self.sampler.finish();
        (std::array::from_fn(|at| after[at] - self.before[at]), peak)
    }
}

/// The arrivals of a run: `count` of them one `interval` apart from its start, over an arrival
/// window of `window`, each answered `answer` behind its instruction's appearance.
pub struct Arrivals {
    pub count: u64,
    pub interval: Duration,
    pub window: Duration,
    pub answer: Duration,
}

/// The lead from the last update laid to the first send.
const LEAD: Duration = Duration::from_millis(50);

/// The latest moment a run waits for its updates' results: the grace behind the latest request
/// deadline it started.
fn last_wait(prepared: &[Prepared]) -> Instant {
    let deadline = prepared
        .iter()
        .map(|p| p.update.deadline)
        .max()
        .unwrap_or_default();
    Instant::now() + deadline + Duration::from_secs(GRACE_SECONDS)
}

/// The load scenario: open arrivals with the groups' CPU time and memory read from the first
/// arrival to the last result, where `stack` is given; it returns the run's line.
pub async fn load(
    namespace: &str,
    example: &Path,
    arrivals: &Arrivals,
    stack: Option<&Stack>,
    parameters: Value,
) -> Result<String, Fault> {
    let driver = Driver::new(namespace, example).await?;
    driver.warm(arrivals.answer).await?;
    let prepared = driver.prepare_all(arrivals.count, arrivals.answer)?;
    let start = Instant::now() + LEAD;
    tokio::time::sleep_until(start.into()).await;
    let started = SystemTime::now();
    let meter = stack.map(|stack| Meter::start(stack.roots(driver.worker_pid())));
    driver
        .send(
            &prepared,
            arrivals.interval,
            Duration::from_millis(LATE_MS),
            start,
        )
        .await?;
    let until = last_wait(&prepared);
    let mut updates: Vec<Update> = prepared.into_iter().map(|p| p.update).collect();
    driver.wait(&updates, until).await;
    let readings = meter.map(Meter::finish);
    driver.histories(&mut updates).await;
    let mut figures = Map::new();
    let mut cpu = Vec::new();
    if let Some((cpu_ms, peak)) = readings {
        for (at, group) in GROUPS.iter().enumerate() {
            figures.insert(format!("{group}_cpu_ms"), json!(cpu_ms[at]));
            figures.insert(format!("{group}_peak_mib"), json!(peak[at]));
            cpu.push((*group, cpu_ms[at]));
        }
    }
    line(&Run {
        scenario: "load",
        parameters,
        kind: Kind::Load {
            start: started,
            end: started + arrivals.window,
        },
        updates,
        figures,
        cpu_ms: cpu,
    })
}

/// The idle scenario: one update open and unanswered, its deadlines `seconds` behind the
/// example's, read over `seconds` from its instruction's appearance, at whose end the owner
/// answers; it returns the run's line.
pub async fn idle(
    namespace: &str,
    example: &Path,
    seconds: u64,
    stack: &Stack,
    parameters: Value,
) -> Result<String, Fault> {
    let driver = Driver::new(namespace, example).await?;
    driver.warm(Duration::from_millis(LOAD_ANSWER_MS)).await?;
    let window = Duration::from_secs(seconds);
    let open = driver.prepare("idle", seconds, window)?;
    start_one(driver.client.clone(), open.request.clone())
        .await
        .map_err(|e| Fault(format!("update idle: it did not start: {e}")))?;
    let until = last_wait(std::slice::from_ref(&open));
    let appeared = loop {
        if let Ok(at) = fs::metadata(&open.instruction).and_then(|m| m.modified()) {
            break at;
        }
        if Instant::now() >= until {
            return Err(Fault("update idle: no instruction was laid".into()));
        }
        tokio::time::sleep(POLL).await;
    };
    let meter = Meter::start(stack.roots(driver.worker_pid()));
    let left = (appeared + window)
        .duration_since(SystemTime::now())
        .unwrap_or_default();
    tokio::time::sleep(left).await;
    let (cpu_ms, peak) = meter.finish();
    let mut updates = vec![open.update];
    driver.wait(&updates, until).await;
    driver.histories(&mut updates).await;
    let mut figures = Map::new();
    for (at, group) in GROUPS.iter().enumerate() {
        figures.insert(format!("{group}_idle_cpu_s"), json!(cpu_ms[at] / 1e3));
        figures.insert(format!("{group}_peak_mib"), json!(peak[at]));
    }
    line(&Run {
        scenario: "idle",
        parameters,
        kind: Kind::Idle,
        updates,
        figures,
        cpu_ms: Vec::new(),
    })
}

/// The recovery scenario: at the arrival window's end the owner holds its answers until every
/// update stands in its assignment with its instruction laid or has its result, so the updates
/// open at the kill are open in the assignment; then the worker is killed by its process id and
/// the next one started at once, and the owner answers again. It returns the run's line.
pub async fn recovery(
    namespace: &str,
    example: &Path,
    arrivals: &Arrivals,
    parameters: Value,
) -> Result<String, Fault> {
    let mut driver = Driver::new(namespace, example).await?;
    driver.warm(arrivals.answer).await?;
    let prepared = driver.prepare_all(arrivals.count, arrivals.answer)?;
    let start = Instant::now() + LEAD;
    driver
        .send(
            &prepared,
            arrivals.interval,
            Duration::from_millis(LATE_MS),
            start,
        )
        .await?;
    tokio::time::sleep_until((start + arrivals.window).into()).await;
    driver.owner.hold(true);
    let until = last_wait(&prepared);
    let settled = |p: &Prepared| {
        p.update.result.exists() || (p.instruction.exists() && !driver.owner.answered(&p.update.id))
    };
    while Instant::now() < until && !prepared.iter().all(settled) {
        tokio::time::sleep(POLL).await;
    }
    let kill = SystemTime::now();
    driver.worker = None;
    let open: Vec<usize> = (0..prepared.len())
        .filter(|&at| !prepared[at].update.result.exists())
        .collect();
    driver.start_worker()?;
    driver.owner.hold(false);
    let mut updates: Vec<Update> = prepared.into_iter().map(|p| p.update).collect();
    driver.wait(&updates, until).await;
    driver.histories(&mut updates).await;
    line(&Run {
        scenario: "recovery",
        parameters,
        kind: Kind::Recovery { kill, open },
        updates,
        figures: Map::new(),
        cpu_ms: Vec::new(),
    })
}
