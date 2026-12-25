//! Each update test runs the built binary's subcommands as child processes on the
//! stack that `./check.sh` starts, on its own copy of the
//! shipped example in a temporary directory and with its own request id. Every expectation comes
//! from the dashboard target, the result file, the instruction files, the workflow's state as
//! the client reads it, what a case's made scripts write in its directory, and the commands'
//! standard output and error, each read on its own.
//!
//! Each case registers a namespace of its own and hands it to its `worker`, `request` and
//! `answer` in `TEMPORAL_NAMESPACE`, or to its own client where a case starts the workflow
//! itself, so a case is alone on the one task queue and the cases run
//! side by side. Each wait of a case ends at the latest moment its expectation allows, counted
//! from the request's start by the request's own deadlines; the cases set no time bound of their
//! own, save the 30 seconds of a command in a namespace that the server does not hold, of a
//! worker stopped with no update and of the README script's runs behind its first, which no
//! request bounds, the 5 seconds of a read of an id that the namespace never held, the 10
//! seconds in which the script's processes end behind it, those that the
//! cases of the stop (`stack/signals.rs`) name, and the 30 seconds of each case of the allocation
//! (`stack/allocation.rs`, `stack/stopped_holder.rs`, `stack/turn.rs`), twice that for the run
//! carried back to an earlier build, which waits on no
//! request's deadline; and the made delays are case 5's, ahead of
//! its worker's start, the gate of the applier of case 9 and of the hangup case, which holds it
//! open through the signal to its worker, those that the cases of the stop name, and the two
//! seconds that each load case gives its read-out's query to reach the server ahead of its
//! worker's start, and in `stack/threads.rs` the idle 11 seconds and the waits of 3 seconds and
//! of 1 second, with two bounds of its own: the 10 seconds past its first case's request
//! deadline and the 20 seconds in which its second request lays its instruction, and the seconds
//! for which the cases of refused writes close a directory or let the worker open no file, and
//! the interval cases' faults, and in `stack/updates.rs` the 60 seconds of a case whose requests'
//! deadlines lie hours ahead and the 15 seconds in which each of its reads ends, and the 30
//! seconds from its start in which the `request` of its case with no worker ends. In
//! `stack/overlapping_reads.rs` the 5 seconds between its readers' start and the example's are a
//! made delay, and in `stack/transfer.rs` the waits and delays that its constants and its made
//! applier name, and in `stack/cancel.rs` the two seconds ahead of its worker's second start; its
//! case over the request's deadline ends each wait where `request` ends its own, 12 seconds
//! behind that deadline.
//! The cases of `stack/joined_tasks.rs` end each wait 15 seconds behind their request's deadline.
//! Those of `stack/carried.rs` bound every wait by 90 seconds from their worker's or client's start,
//! and its case of an unanswered question two commands by 35 seconds, 5 past the 30 of their calls.
//! The cases of `stack/killed_writes.rs` hold a write for 4 seconds, or a read's look-up or thread
//! for 2.3 with its verifier for 1, and bound the update's end by
//! 10 or 15 seconds from a worker's kill.
//! The made delays of `stack/failed_room.rs` are the constants it names, the 5 seconds for which
//! its fourth case watches its worker and the 13 behind which that case stops it among them, and
//! one second in its first case; its cases bound a
//! wait for a laying or an application by up to 40 seconds, a failed worker's end by 30, as the
//! end at status 0 of its fourth case's worker, that case's wait for an instruction by 20, its
//! wait for its relay's count of the refused polls by 120, an update's end by up to 60, and the
//! end of its fifth case's worker, whose polls are refused then, by 80.
//! Those of `stack/healed_link.rs` are the same 5 and 13 seconds and the 8 seconds for which its
//! second case holds an applier; each of its cases bounds its wait for its relay's count by the
//! same 120 seconds; its first case bounds its waits ahead of the refusal by 40 seconds, for
//! a waiting application by 10, and its updates' end by 70 from the moment the server takes the
//! polls again; its second its waits by 60 from its request's start, that `request` by 215 and
//! its record by 30; its third its waits by 30 and, once the polls are taken again, by 60; each
//! bounds its worker's end at a SIGTERM by 30, the fourth, whose polls are refused then, by 80.
//! The export's
//! case holds its applier until it has refused an export over the running application, and ends
//! with one export that waits out the record's call timeout with its worker stopped, beside a
//! resume that waits out its own, whose waits end 40 seconds behind its start. The case of two
//! installations in `stack/checkpoint.rs` starts and removes two servers of its own, one behind
//! the other, each of which has 30 seconds to serve. In
//! `stack/rehearsal.rs` the made delay of 2 seconds ahead of its second worker's start, inside its
//! request's deadline of 30 seconds.
//! The outage's case of
//! `stack/outage.rs` is the one that runs alone, in a step of its own behind the others, since it
//! stops for 18 seconds the cluster they share and a case beside it would fail by that outage.
//! The case of two passed duties in `stack/engine.rs` keeps its second duty's worker away until one
//! second behind that duty's deadline, a made delay.

mod common;
#[path = "support/installation.rs"]
mod installation;
mod support;

#[path = "stack/address.rs"]
mod address;
#[path = "stack/allocation.rs"]
mod allocation;
#[path = "stack/cancel.rs"]
mod cancel;
#[path = "stack/cancelled_laying.rs"]
mod cancelled_laying;
#[path = "stack/checkpoint.rs"]
mod checkpoint;
#[path = "stack/deployment.rs"]
mod deployment;
#[path = "stack/driver.rs"]
mod driver;
#[path = "stack/effect.rs"]
mod effect;
#[path = "stack/ends.rs"]
mod ends;
#[path = "stack/engine.rs"]
mod engine;
#[path = "stack/export.rs"]
mod export;
#[path = "stack/failed_room.rs"]
mod failed_room;
#[path = "stack/healed_link.rs"]
mod healed_link;
#[path = "stack/held_path.rs"]
mod held_path;
#[path = "stack/interval.rs"]
mod interval;
#[path = "stack/joined_tasks.rs"]
mod joined_tasks;
#[path = "stack/load.rs"]
mod load;
#[path = "stack/memory.rs"]
mod memory;
#[path = "stack/moves.rs"]
mod moves;
#[path = "stack/outage.rs"]
mod outage;
#[path = "stack/overlapping_reads.rs"]
mod overlapping_reads;
#[path = "stack/planned_job.rs"]
mod planned_job;
#[path = "stack/power.rs"]
mod power;
#[path = "stack/read_under_way.rs"]
mod read_under_way;
#[path = "stack/record.rs"]
mod record;
#[path = "stack/refusal.rs"]
mod refusal;
#[path = "stack/refused_writes.rs"]
mod refused_writes;
#[path = "stack/resumed_answer.rs"]
mod resumed_answer;
#[path = "stack/signals.rs"]
mod signals;
#[path = "stack/stopped_holder.rs"]
mod stopped_holder;
#[path = "stack/threads.rs"]
mod threads;
#[path = "stack/transfer.rs"]
mod transfer;
#[path = "stack/turn.rs"]
mod turn;
#[path = "stack/updates.rs"]
mod updates;

#[path = "stack/killed_writes.rs"]
mod killed_writes;

#[path = "stack/list.rs"]
mod list;

#[path = "stack/replay.rs"]
mod replay;

#[path = "stack/rehearsal.rs"]
mod rehearsal;

#[path = "stack/schedules.rs"]
mod schedules;

#[path = "stack/carried.rs"]
mod carried;

use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant, SystemTime};

use common::{example, recorded, signal_started, start_of, stat_of, tree, TempDir};
use factory_runtime::update::{Effect, Outcome, Request, RequestFile, Stage, UpdateResult};
use factory_runtime::workflow::{request_input, Activities, TargetUpdate, TASK_QUEUE};
use rustix::fs::OFlags;
use rustix::process::{
    kill_process, kill_process_group, waitid, Pid, Signal, WaitId, WaitIdOptions,
};
use temporalio_client::errors::WorkflowInteractionError;
use temporalio_client::grpc::WorkflowService;
use temporalio_client::{
    tonic, Client, WorkflowDescribeOptions, WorkflowExecutionStatus, WorkflowFetchHistoryOptions,
    WorkflowStartOptions,
};
use temporalio_common::protos::temporal::api::enums::v1::EventType;
use temporalio_common::protos::temporal::api::failure::v1::failure::FailureInfo;
use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;
use temporalio_common::protos::temporal::api::history::v1::HistoryEvent;
use temporalio_common::protos::temporal::api::workflowservice::v1::DescribeNamespaceRequest;
use temporalio_common::ActivityDefinition;

/// The dashboard target as the cases lay it down, with a line of another request.
const DASHBOARD: &str = "# Dashboard\n\n- Show the open incidents (request earlier-update)\n";

/// The change of every request of the cases, as the shipped request holds it.
const CHANGE: &str = "Show the count of builds that passed this week";

/// How often a wait looks again.
const POLL: Duration = Duration::from_millis(100);

/// A child process of a case, in the case's namespace. Dropping it ends the process by the id it
/// was started with and reaps it, on every exit of the case, a failed assertion among them.
struct Process {
    name: String,
    child: Child,
}

impl Process {
    /// Starts `program`, a build of the runtime, as the process `name`, with its standard error
    /// appended to `<name>.log` and its standard output to `<name>.out.log` in `dir`, so a case
    /// reads each stream on its own.
    fn start(program: &Path, name: &str, dir: &Path, namespace: &str, args: &[&str]) -> Process {
        let open = |file: String| {
            fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join(file))
                .expect("open a log")
        };
        let streams = [format!("{name}.out.log"), format!("{name}.log")].map(open);
        Process::spawn(program, name, dir, namespace, args, streams)
    }

    /// Starts the command with both of its streams on the full device, where no line of it can
    /// be written.
    fn unwritable(name: &str, dir: &Path, namespace: &str, args: &[&str]) -> Process {
        let full = || {
            fs::OpenOptions::new()
                .write(true)
                .open("/dev/full")
                .expect("the full device")
        };
        let head = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));
        Process::spawn(head, name, dir, namespace, args, [full(), full()])
    }

    /// Starts the command in `dir` and the case's namespace, with its standard output and its
    /// standard error on `streams`, in that order.
    fn spawn(
        program: &Path,
        name: &str,
        dir: &Path,
        namespace: &str,
        args: &[&str],
        [stdout, stderr]: [fs::File; 2],
    ) -> Process {
        // Each process starts at umask 022, whatever the caller's.
        let child = Command::new("sh")
            .args(["-c", "umask 022; exec \"$0\" \"$@\""])
            .arg(program)
            .current_dir(dir)
            .env("TEMPORAL_NAMESPACE", namespace)
            .args(args)
            .stdin(Stdio::null())
            .stdout(stdout)
            .stderr(stderr)
            .spawn()
            .unwrap_or_else(|e| panic!("start {name}: {e}"));
        Process {
            name: name.to_owned(),
            child,
        }
    }

    /// Sends the process `signal`.
    fn signal(&self, signal: Signal) {
        kill_process(Pid::from_child(&self.child), signal)
            .unwrap_or_else(|e| panic!("signal {}: {e}", self.name));
    }

    /// Sends the process SIGTERM, the signal a supervisor stops it by.
    fn terminate(&self) {
        self.signal(Signal::TERM);
    }

    /// The process's number and its start, one line, as a made applier reads them to
    /// look for that process ahead of its signal.
    fn recorded(&self) -> String {
        let pid = Pid::from_child(&self.child);
        let start = start_of(pid).unwrap_or_else(|| panic!("{} is gone", self.name));
        format!("{} {start}\n", pid.as_raw_nonzero())
    }

    /// Waits for the process to end, and fails the case where it has not ended at `until`.
    async fn wait(&mut self, until: Instant) -> ExitStatus {
        loop {
            if let Some(status) = self.child.try_wait().expect("look at the process") {
                return status;
            }
            assert!(Instant::now() < until, "{} did not end in time", self.name);
            tokio::time::sleep(POLL).await;
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// One case: its directory with the copy of the example, its worker, its namespace and a client
/// bound to it. The fields drop in this order, so the worker ends ahead of its directory's
/// removal.
struct Case {
    worker: Option<Process>,
    dir: TempDir,
    namespace: String,
    client: Client,
    applier: &'static str,
    /// The address of the server the case's commands use, where it is no longer the shared one.
    server: Option<String>,
}

impl Case {
    /// Copies the shipped example with the dashboard target, writes `request` over the shipped
    /// request where given, registers the namespace of the request's id, and starts the worker on
    /// the shipped verifier and on `applier`, a script's text, where given, else on the shipped
    /// applier.
    async fn new(request: Option<&str>, applier: Option<&str>) -> Case {
        let mut case = Case::without_worker(request, applier).await;
        case.start_worker();
        case
    }

    async fn without_worker(request: Option<&str>, applier: Option<&str>) -> Case {
        let dir = TempDir::new();
        for name in ["request.json", "apply.sh", "verify.sh"] {
            fs::copy(example(name), dir.path().join(name)).expect("copy the example");
        }
        if let Some(text) = request {
            dir.write("request.json", text);
        }
        fs::create_dir(dir.path().join("dashboard")).expect("create the target");
        dir.write("dashboard/dashboard.md", DASHBOARD);
        let applier = match applier {
            Some(text) => {
                dir.write("made-apply.sh", text);
                "made-apply.sh"
            }
            None => "apply.sh",
        };
        let id = Request::read(&dir.path().join("request.json"))
            .expect("the case's request reads")
            .id()
            .to_owned();
        let namespace = support::namespace(&id);
        let client = support::client(&namespace).await;
        Case {
            worker: None,
            dir,
            namespace,
            client,
            applier,
            server: None,
        }
    }

    /// Moves the case with its directory to the server at `address`, in a namespace of the same
    /// name there, with no worker.
    async fn move_to(&mut self, address: &str) {
        self.worker = None;
        self.client = support::client_at(address.to_owned(), &self.namespace).await;
        self.server = Some(address.to_owned());
    }

    /// The worker runs in the case's directory, where the scripts' relative paths resolve. Its
    /// options go in the order other than the usage's, so a worker that swaps them fails every
    /// case.
    fn start_worker(&mut self) {
        let apply = format!("sh {}", self.applier);
        let args = ["worker", "--verify", "sh verify.sh", "--apply", &apply];
        self.worker = Some(self.start("worker", &args));
    }

    fn start(&self, name: &str, args: &[&str]) -> Process {
        let head = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));
        // `env` names the case's own server and becomes the command under the same process id.
        if let Some(address) = &self.server {
            let head = head.to_str().expect("a UTF-8 path");
            let named = [&format!("TEMPORAL_ADDRESS={address}"), head];
            let args = [&named[..], args].concat();
            let env = Path::new("env");
            return Process::start(env, name, self.dir.path(), &self.namespace, &args);
        }
        Process::start(head, name, self.dir.path(), &self.namespace, args)
    }

    /// The standard error of the case's process `name` so far.
    fn log(&self, name: &str) -> String {
        log(self.dir.path(), name)
    }

    /// The standard output of the case's process `name` so far.
    fn out(&self, name: &str) -> String {
        log(self.dir.path(), &format!("{name}.out"))
    }

    /// Waits until the case's worker has written `lines` lines, which a thread of its own writes
    /// behind the reports they tell of, and returns its log; past `until` it returns the log as
    /// it stands, for the case's assertion to show.
    async fn worker_log(&self, lines: usize, until: Instant) -> String {
        loop {
            let log = self.log("worker");
            if log.matches('\n').count() >= lines || Instant::now() >= until {
                return log;
            }
            tokio::time::sleep(POLL).await;
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// Starts `request` on the case's request file, and returns it with the moment of its start.
    fn request(&self) -> (Process, Instant, SystemTime) {
        let started = (Instant::now(), SystemTime::now());
        let process = self.start("request", &["request", "request.json"]);
        (process, started.0, started.1)
    }

    /// Starts the update `id` by a client of the case's own, with the path of the case's request
    /// file and `text` as its carried form, and returns that form.
    async fn start_carried(&self, id: &str, text: &str) -> RequestFile {
        let file: RequestFile = serde_json::from_value(serde_json::json!({
            "path": self.path("request.json").to_str().expect("a UTF-8 path"),
            "text": text,
        }))
        .expect("the carried form decodes");
        let options = WorkflowStartOptions::new(TASK_QUEUE, id).build();
        self.client
            .start_workflow(TargetUpdate::run, request_input(&file), options)
            .await
            .expect("the server takes the update");
        file
    }

    /// Waits for the update `id` to close and returns its status; the case fails where the
    /// update still runs at `until`.
    async fn closed(&self, id: &str, until: Instant) -> WorkflowExecutionStatus {
        loop {
            let status = self.status(id).await;
            if status != WorkflowExecutionStatus::Running {
                return status;
            }
            assert!(Instant::now() < until, "the update did not end in time");
            tokio::time::sleep(POLL).await;
        }
    }

    /// Runs `answer` once in the name `name`, and returns how it ended. Its output goes to
    /// `answer-<name>.log`.
    async fn answer(&self, id: &str, name: &str, until: Instant) -> ExitStatus {
        let args = ["answer", "--request", id, "--as", name];
        self.start(&format!("answer-{name}"), &args)
            .wait(until)
            .await
    }

    /// Runs `record` once for the request `id` into `out` in the case's directory, and returns
    /// how it ended with the bytes of the file that stands at `out` behind it.
    async fn record(&self, id: &str, out: &str, until: Instant) -> (ExitStatus, Option<Vec<u8>>) {
        let args = ["record", "--request", id, "--out", out];
        let status = self.start("record", &args).wait(until).await;
        (status, fs::read(self.path(out)).ok())
    }

    /// The wait ends when history shows a workflow task completion after the `signals`-th signal,
    /// or panics if the wait times out at `until`. The result is `true` if any event in that
    /// history schedules `Activities::apply`.
    async fn applied_by_signal(&self, id: &str, signals: usize, until: Instant) -> bool {
        let handle = self.client.get_workflow_handle::<TargetUpdate>(id);
        let apply = ActivityDefinition::name(&Activities::apply).to_owned();
        loop {
            let history = handle
                .fetch_history(WorkflowFetchHistoryOptions::default())
                .into_events();
            let events = tokio::time::timeout_at(until.into(), history)
                .await
                .unwrap_or_else(|_| {
                    panic!("the workflow took no task behind signal {signals} in time")
                })
                .expect("read the workflow's history");
            let behind = events
                .iter()
                .enumerate()
                .filter(|(_, event)| event.event_type() == EventType::WorkflowExecutionSignaled)
                .nth(signals - 1)
                .map_or(&[][..], |(at, _)| &events[at..]);
            if behind
                .iter()
                .any(|event| event.event_type() == EventType::WorkflowTaskCompleted)
            {
                return events.iter().any(|event| schedules(event, &apply));
            }
            assert!(
                Instant::now() < until,
                "the workflow took no task behind signal {signals} in time"
            );
            tokio::time::sleep(POLL).await;
        }
    }

    /// Waits for the file `name` of the case's directory, and fails the case where it is not
    /// there at `until`.
    async fn wait_for(&self, name: &str, until: Instant) {
        let path = self.path(name);
        while !path.is_file() {
            assert!(Instant::now() < until, "{name} is not there in time");
            tokio::time::sleep(POLL).await;
        }
    }

    fn dashboard(&self) -> String {
        fs::read_to_string(self.path("dashboard/dashboard.md")).expect("read the target")
    }

    fn written(&self) -> SystemTime {
        fs::metadata(self.path("result.json"))
            .and_then(|metadata| metadata.modified())
            .expect("the result's time")
    }

    /// The instruction files laid, as `<name>/<file>` in order.
    fn assignments(&self) -> Vec<String> {
        let mut laid = Vec::new();
        for owner in fs::read_dir(self.path("assignments")).expect("list the assignments") {
            let owner = owner.expect("an entry").path();
            for file in fs::read_dir(&owner).expect("list an owner's assignments") {
                let file = file.expect("an entry").path();
                let relative = file.strip_prefix(self.path("assignments")).expect("inside");
                laid.push(relative.to_string_lossy().into_owned());
            }
        }
        laid.sort();
        laid
    }

    fn result(&self, id: &str) -> UpdateResult {
        let written: Vec<String> = fs::read_dir(self.dir.path())
            .expect("list the case's directory")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .filter(|name| name.contains("result"))
            .collect();
        assert_eq!(written, ["result.json"]);
        let path = self.path("result.json");
        let text = fs::read_to_string(&path).expect("read the result");
        let value: serde_json::Value =
            serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}"));
        assert_eq!(value["live_adoption"], "pending", "{text}");
        let result = UpdateResult::read(&path).unwrap_or_else(|e| panic!("{e}: {text}"));
        assert_eq!(result.id, id, "{text}");
        result
    }

    /// The workflow's status as the client reads it.
    async fn status(&self, id: &str) -> WorkflowExecutionStatus {
        self.client
            .get_workflow_handle::<TargetUpdate>(id)
            .describe(WorkflowDescribeOptions::default())
            .await
            .expect("describe the workflow")
            .status()
    }

    /// The workflow's start as the server reports it, once the server has accepted the request;
    /// the case fails where it has not accepted it at `until`.
    async fn accepted(&self, id: &str, until: Instant) -> SystemTime {
        let handle = self.client.get_workflow_handle::<TargetUpdate>(id);
        loop {
            let described = handle.describe(WorkflowDescribeOptions::default()).await;
            if let Some(start) = described.ok().and_then(|described| described.start_time()) {
                return start;
            }
            assert!(Instant::now() < until, "the workflow did not start in time");
            tokio::time::sleep(POLL).await;
        }
    }

    /// The sleep target is the server-reported start time for workflow `id` plus `after`.
    async fn sleep_behind_start(&self, id: &str, after: Duration, until: Instant) {
        let start = self.accepted(id, until).await;
        let left = (start + after)
            .duration_since(SystemTime::now())
            .unwrap_or_default();
        tokio::time::sleep(left).await;
    }

    /// The request's deadlines, read from the case's request file.
    fn deadlines(&self) -> (Duration, Duration) {
        let request = Request::read(&self.path("request.json")).expect("the request reads");
        (
            Duration::from_secs(request.duty_deadline_seconds()),
            Duration::from_secs(request.deadline_seconds()),
        )
    }
}

impl Drop for Case {
    /// Prints the end of each of the processes' logs where the case fails, ahead of the worker's
    /// end.
    fn drop(&mut self) {
        if std::thread::panicking() {
            print_logs(self.dir.path(), |log| eprintln!("{log}"));
        }
    }
}

/// Hands `print` the end of each log of `dir` under its name. A panic of `print`, as `eprintln!`
/// gives where standard error takes no write, ends with that log: one that left the drop of a
/// failed case would abort the process.
fn print_logs(dir: &Path, print: fn(&str)) {
    let entries = fs::read_dir(dir).into_iter().flatten();
    let paths = entries.filter_map(|entry| Some(entry.ok()?.path()));
    for path in paths.filter(|path| path.extension() == Some("log".as_ref())) {
        if let Some(log) = log_end(&path) {
            let log = String::from_utf8_lossy(&log);
            let log = format!("--- {}\n{log}", path.file_name().unwrap().display());
            let _ = std::panic::catch_unwind(|| print(&log));
        }
    }
}

/// Rejects a failed case whose print of a log that fails ends the process or leaves the next log
/// out.
#[test]
fn a_print_that_fails_leaves_the_failed_case_its_next_log() {
    static PRINTED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let dir = TempDir::new();
    dir.write("one.log", "1");
    dir.write("two.log", "2");
    print_logs(dir.path(), |log| {
        PRINTED.lock().expect("the list").push(log.to_owned());
        std::panic::resume_unwind(Box::new("no write"));
    });
    let mut printed = PRINTED.lock().expect("the list").clone();
    printed.sort();
    assert_eq!(printed, ["--- one.log\n1", "--- two.log\n2"]);
}

/// The last 64 KiB of the log at `path`, or none where a read of it fails or no regular file stands
/// there, which the opened file tells with no wait for a pipe's writer.
fn log_end(path: &Path) -> Option<Vec<u8>> {
    const END: u64 = 64 * 1024;
    let look = OFlags::NONBLOCK | OFlags::NOFOLLOW;
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(look.bits() as i32)
        .open(path);
    let mut file = file.ok()?;
    let log = file.metadata().ok().filter(|log| log.is_file())?;
    file.seek(SeekFrom::Start(log.len().saturating_sub(END)))
        .ok()?;
    let mut end = Vec::new();
    file.take(END).read_to_end(&mut end).ok()?;
    Some(end)
}

/// Rejects a failed case that reads a log whole, under which a build's own large log exhausts the
/// memory and hides the failure, one that follows a link or stops at a directory, and one that waits
/// for the writer of a pipe ahead of the worker's end.
#[test]
fn a_failed_case_reads_the_end_of_a_log_that_is_a_file() {
    let dir = TempDir::new();
    let end = "b".repeat(65_535) + "c";
    let long = dir.write("long.log", &format!("a{end}"));
    let short = dir.write("short.log", "one line\n");
    assert!(log_end(&long).is_some_and(|read| read == end.as_bytes()));
    assert_eq!(log_end(&short).as_deref(), Some(&b"one line\n"[..]));
    let [pipe, directory, link] = ["x.log", "y.log", "z.log"].map(|name| dir.path().join(name));
    let made = Command::new("mkfifo").arg(&pipe).status();
    assert!(made.expect("run mkfifo").success());
    fs::create_dir(&directory).expect("create a directory");
    std::os::unix::fs::symlink(&short, &link).expect("create a link");
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || sender.send([pipe, directory, link].map(|path| log_end(&path))));
    let read = receiver.recv_timeout(Duration::from_secs(10));
    assert_eq!(read.expect("a look inside 10 seconds"), [None, None, None]);
}

/// The line the change adds to the target for the request `id`.
fn line(id: &str) -> String {
    format!("- {CHANGE} (request {id})")
}

/// The line of the case's `request` of `id` behind its start, on its standard error; the owner
/// of every case's request is `ada` and its successor `lin`, and the line names the two
/// deadlines that the case's request file states.
fn waits(case: &Case, id: &str) -> String {
    format!(
        "factory-runtime: request {id} started; it waits for its reply from a worker of the \
         namespace {}, and where the owner's instruction is laid, it stands at {}; ada answers \
         {}",
        case.namespace,
        case.path(&format!("assignments/ada/{id}.md")).display(),
        deadlines(case, "lin")
    )
}

/// The end of that line: the case's two deadlines, with whose the duty is behind the first.
fn deadlines(case: &Case, successor: &str) -> String {
    let (duty, deadline) = case.deadlines();
    format!(
        "inside {} seconds of the start (`duty_deadline_seconds`), behind which the duty and an \
         instruction of its own are {successor}'s, and the update ends at {} seconds \
         (`deadline_seconds`)\n",
        duty.as_secs(),
        deadline.as_secs()
    )
}

/// What the line behind a failed application or verification of `id` says of the record.
fn runs_in_the_record(id: &str) -> String {
    format!(
        "`factory-runtime record --request {id} --out <file>` shows how each run ended, one that \
         the request's deadline or a transfer left open among them"
    )
}

/// The worker's line at its start, on its standard error, in the case's namespace, with the build
/// it is, its working directory, its two commands as it starts them, each with the paths of an
/// attempt's instruction and evidence behind its words (part 5 of the contract), and that it was
/// given no holders file, by [`UNHELD`].
fn serves(case: &Case) -> String {
    format!(
        "factory-runtime: the worker serves the namespace {} of the server at {}; SIGTERM, \
         SIGINT or SIGHUP stops it; it is version {}, works in {}, applies by \
         `sh {} <instruction> <evidence>` and verifies by \
         `sh verify.sh <instruction> <evidence>`{UNHELD}",
        case.namespace,
        address(),
        version(),
        case.dir.path().display(),
        case.applier
    )
}

/// The end of that line for a worker given no holders file.
const UNHELD: &str = ", and was given no holders file, so it resolves no address\n";

/// The version of the build under test: the package's, with the commit that the environment of
/// this test's build named, which is the binary's as well.
fn version() -> String {
    match option_env!("FACTORY_RUNTIME_COMMIT") {
        None | Some("") => env!("CARGO_PKG_VERSION").to_owned(),
        Some(commit) => format!("{}+{commit}", env!("CARGO_PKG_VERSION")),
    }
}

/// The worker's line at the signal that stops it, on its standard error, where it runs a command.
const STOPS: &str = "factory-runtime: the worker stops: it polls for no new task, runs one that a \
                     poll standing at the signal still hands it, and waits for the commands it \
                     runs, each of which it stops at its attempt's limit of 60 seconds\n";

/// That line where it runs none.
const STOPS_IDLE: &str = "factory-runtime: the worker stops: it runs no command now, takes no new \
                          task but one that a poll standing at the signal still hands it, and \
                          ends once the server has ended its polls\n";

/// The last line of a worker that ends at status 0.
const HAS_ENDED: &str = "factory-runtime: the worker has ended, at status 0: its polls are ended \
                         and each command it started has ended\n";

/// The log `name` of a process that ran in `dir`: its standard error, or with the name
/// `<process>.out` its standard output.
fn log(dir: &Path, name: &str) -> String {
    fs::read_to_string(dir.join(format!("{name}.log"))).expect("read a command's log")
}

/// What stands in an applier's attempt's log at `log` behind the runner's two lines: `runner`, and
/// the one that says where the syncs ahead of the applier's start ended.
fn behind_the_walk(log: &Path, runner: &str) -> String {
    let printed = fs::read_to_string(log).expect("read the attempt's log");
    let behind = printed.strip_prefix(runner).expect("the runner's line");
    let (walk, behind) = behind.split_once('\n').expect("the line of the syncs");
    let said = "the runner: synced the instruction and each directory up to /";
    assert!(walk.starts_with(said), "{walk}");
    behind.to_owned()
}

/// The address of the stack's server, as `TEMPORAL_ADDRESS` names it.
fn address() -> String {
    factory_runtime::connection::Target::from_env()
        .unwrap_or_else(|e| panic!("{e}"))
        .address
}

/// Runs `request` of a copy of the case's request file in a directory of its own, in the case's
/// namespace, and returns the command's status and its standard error; its standard output stays
/// empty, and the directory goes with the call.
async fn request_elsewhere(case: &Case, until: Instant) -> (ExitStatus, String) {
    let elsewhere = TempDir::new();
    let text = fs::read_to_string(case.path("request.json")).expect("read the request");
    let file = elsewhere.write("request.json", &text);
    let args = ["request", file.to_str().expect("a UTF-8 path")];
    let head = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));
    let status = Process::start(head, "request", elsewhere.path(), &case.namespace, &args)
        .wait(until)
        .await;
    assert_eq!(log(elsewhere.path(), "request.out"), "");
    (status, log(elsewhere.path(), "request"))
}

fn schedules(event: &HistoryEvent, activity: &str) -> bool {
    matches!(
        &event.attributes,
        Some(Attributes::ActivityTaskScheduledEventAttributes(scheduled))
            if scheduled.activity_type.as_ref().is_some_and(|kind| kind.name == activity)
    )
}

/// A request of a case's own, in the shipped request's form with its own id and deadlines.
fn request(id: &str, duty_deadline_seconds: u64, deadline_seconds: u64) -> String {
    format!(
        "{{\"version\": 0, \"id\": \"{id}\", \"scope\": \"reports\", \"responsibility\": \"board\", \
         \"target\": \"dashboard\", \"change\": \"{CHANGE}\", \
         \"owner\": \"ada\", \"successor\": \"lin\", \
         \"duty_deadline_seconds\": {duty_deadline_seconds}, \
         \"deadline_seconds\": {deadline_seconds}, \"result\": \"result.json\"}}\n"
    )
}

/// Case 1, the whole run: the shipped request, applier and verifier, and a scripted lead that
/// answers once in the owner's name and is gone. Rejects a stage left out, a target changed other
/// than once, and a later stage that asks the lead.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn the_whole_run_completes_behind_the_owners_one_answer() {
    let id = "dashboard-update-1";
    let case = Case::new(None, None).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.wait_for("assignments/ada/dashboard-update-1.md", until)
        .await;
    let instruction = fs::read_to_string(case.path("assignments/ada/dashboard-update-1.md"))
        .expect("read the owner's instruction");
    assert!(
        instruction.contains(&format!("- request: {id}\n")),
        "{instruction}"
    );
    assert!(
        instruction.contains(&format!("- change: {CHANGE}\n")),
        "{instruction}"
    );
    assert!(
        instruction.contains("factory-runtime answer --request dashboard-update-1 --as ada"),
        "{instruction}"
    );
    assert_eq!(
        case.dashboard(),
        DASHBOARD,
        "the target changed ahead of the answer"
    );
    // The worker said that it serves ahead of its first poll, on its standard error alone.
    assert_eq!(case.log("worker"), serves(&case));
    assert_eq!(case.out("worker"), "");
    // A second request of the id from another directory, while the update is open, starts
    // nothing and names where the open update's result will stand: at the path its own request
    // named, which the server gives with the request it was started from, and no path of this
    // copy, where no result of that update ever stands; and no run of the engine.
    // Rejects a command that prints the library's text, which names a run id, and one that names
    // the copy's `result`.
    let (again, said) = request_elsewhere(&case, until).await;
    assert_eq!(again.code(), Some(3), "{said}");
    let open = format!(
        "factory-runtime: request {id} did not start: the namespace {} holds an open update of \
         this id, and an id serves one update; its result will stand at {}, the result's path \
         that its own request named\n",
        case.namespace,
        case.path("result.json").display()
    );
    assert_eq!(said, open);
    // A request of the id beside the first whose `result` names an entry that stands: the entry
    // refuses it, and the server's word names the path of the open update's own result. Rejects
    // a word that calls the update ended, or reads the second file's path as the update's.
    let text = fs::read_to_string(case.path("request.json")).expect("read the request");
    let named = |result: &str| text.replace("\"result.json\"", &format!("\"{result}\""));
    let early = case.dir.write("early-request.json", &named("early.json"));
    let early = early.to_str().expect("a UTF-8 path");
    let failed = format!(
        r#"{{"version": 0, "id": "{id}", "outcome": "failed", "failed_stage": "application",
        "answered_by": "ada", "effect": "absent", "evidence": "/evidence.md",
        "live_adoption": "pending"}}"#
    );
    let held = case.dir.write("early.json", &failed);
    let again = case.start("early", &["request", early]).wait(until).await;
    assert_eq!(again.code(), Some(3));
    let stands = format!(
        "factory-runtime: {}: a file stands at the result's path: the result of request {id}, \
         which failed at application, effect absent; the update of this id is open, and its \
         result will stand at {}, the result's path that its own request named\n",
        held.display(),
        case.path("result.json").display()
    );
    assert_eq!(case.log("early"), stands);
    // With no entry at that path the owner's instruction refuses the same file, and the hold of
    // the id refuses the first file itself: each names the path of the open update's own result.
    // Rejects either refusal with no word of the update, and the second file's path in the word.
    fs::remove_file(&held).expect("clear the second file's path");
    let laid = case.start("laid", &["request", early]).wait(until).await;
    assert_eq!(laid.code(), Some(3));
    let stands = format!(
        "factory-runtime: {}: an instruction of this id stands beside the result, so this request \
         starts nothing; the update of this id is open, and its result will stand at {}, the \
         result's path that its own request named\n",
        case.path("assignments/ada/dashboard-update-1.md").display(),
        case.path("result.json").display()
    );
    assert_eq!(case.log("laid"), stands);
    let first = case.path("request.json");
    let first = ["request", first.to_str().expect("a UTF-8 path")];
    let held = case.start("held", &first).wait(until).await;
    assert_eq!(held.code(), Some(3));
    let stands = format!(
        "factory-runtime: {}: the hold of this id stands on the result's path, so this request \
         starts nothing; the update of this id is open, and its result will stand at {}\n",
        case.path("holds/result.json").display(),
        case.path("result.json").display()
    );
    assert_eq!(case.log("held"), stands);

    // The options of `answer` in the order other than the usage's.
    let answered = case
        .start("answer-ada", &["answer", "--as", "ada", "--request", id])
        .wait(until)
        .await;
    assert!(answered.success());
    let status = request.wait(until).await;

    assert!(status.success(), "request ended with {status}");
    // `request` said on its standard error that it started and where the owner's instruction
    // stands where it is laid, and its standard output holds the one outcome line.
    assert_eq!(case.log("request"), waits(&case, id));
    let completed = format!(
        "request {id}: completed; result {}\n",
        case.path("result.json").display()
    );
    assert_eq!(case.out("request"), completed);
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("ada"));
    let evidence = case.path("runs/dashboard-update-1/verify/attempt-1/evidence.md");
    assert_eq!(result.evidence.as_deref(), Some(evidence.as_path()));
    let quoted = fs::read_to_string(&evidence).expect("read the verifier's evidence");
    assert!(quoted.contains(&format!("> {}\n", line(id))), "{quoted}");
    assert!(case
        .path("runs/dashboard-update-1/apply/attempt-1/evidence.md")
        .is_file());
    assert_eq!(case.assignments(), ["ada/dashboard-update-1.md"]);
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Completed);
    // Each workflow task of the run names the worker's build id at the engine: the version, with
    // the commit where the build was given one (issue #156).
    let builds: Vec<String> = driver::history(&case, id)
        .await
        .into_iter()
        .filter_map(|event| match event.attributes {
            Some(Attributes::WorkflowTaskCompletedEventAttributes(task)) => {
                #[expect(
                    deprecated,
                    reason = "an unversioned worker's build id stands here alone"
                )]
                let stamp = task.worker_version;
                Some(stamp.map_or(String::new(), |stamp| stamp.build_id))
            }
            _ => None,
        })
        .collect();
    assert!(!builds.is_empty());
    assert!(builds.iter().all(|build| *build == version()), "{builds:?}");
    assert!(
        !case.answer(id, "ada", until).await.success(),
        "an answer to the closed update was taken"
    );
    // The first answer's line, on the standard output, says which server took it, in which
    // namespace, what must hold for it to count, and where to read whose answer counted last; the
    // refusal behind the update's end, on the standard error, says how the update stands, where the
    // library names its type for an update.
    let took = format!(
        "request dashboard-update-1: the server at {} took the answer of ada in the namespace {}; \
         it counts only if, when a worker's task reads it, the duty is not moving, ada is its \
         present holder at the first version that it held and its assignment is open; unless a \
         transfer read later in that task takes the duty first, or that task holds a cancel \
         request, the next step for a counted answer is an application or, if a target read is \
         due, a read that completes the update if it finds the change present; the result's \
         answered_by, if present, names whose answer counted last\n",
        address(),
        case.namespace
    );
    assert_eq!(case.out("answer-ada"), took);
    let ended = format!(
        "factory-runtime: request {id}: ended: the update has ended by its reply, and no answer was \
         delivered; read its result at the path its request named, or its record\n"
    );
    assert_eq!(case.log("answer-ada"), ended);
    // Behind the end a second request from another directory is told that the update ended,
    // and where its result stands; it is told to take no new `id`.
    let (again, said) = request_elsewhere(&case, until).await;
    assert_eq!(again.code(), Some(3), "{said}");
    let closed = format!(
        "factory-runtime: request {id} did not start: the namespace {} holds an update of this \
         id that has ended, and an id serves one update; where it wrote a result, that result \
         stands at {}, the `result` of the file it was started from\n",
        case.namespace,
        case.path("result.json").display()
    );
    assert_eq!(said, closed);
    // A second request of the file itself, from its own directory, the rerun of the example:
    // the result and the runs of the id stand there, and the refusal says by the result that the
    // update of this id completed. Rejects a look at the runs ahead of the result, which tells
    // the caller of a completed update that it may be open.
    let file = case.path("request.json");
    let again = case
        .start("rerun", &["request", file.to_str().expect("a UTF-8 path")])
        .wait(until)
        .await;
    assert_eq!(again.code(), Some(3));
    let stands = format!(
        "factory-runtime: {}: a file stands at the result's path: the result of request {id}, \
         which completed\n",
        case.path("result.json").display()
    );
    assert_eq!(case.log("rerun"), stands);
    assert_eq!(case.out("rerun"), "");
    // A request of the id in the same directory that names another `result`, where nothing
    // stands: the runs of the id refuse it, and the server's word names the path where the
    // update's result stands. Rejects a line that reads the second file's path as the update's,
    // which says of a completed update that it ended with no result.
    let other = case.dir.write("other-request.json", &named("other.json"));
    let other = other.to_str().expect("a UTF-8 path");
    let again = case.start("other", &["request", other]).wait(until).await;
    assert_eq!(again.code(), Some(3));
    let stands = format!(
        "; the update of this id has ended; where it wrote a result, that result stands at {}, \
         the `result` of the file it was started from\n",
        case.path("result.json").display()
    );
    let said = case.log("other");
    assert!(said.ends_with(&stands), "{said}");
    assert!(!said.contains("with no result"), "{said}");
}

/// Each command in a namespace that the server does not hold ends at status 1, `request` at 3,
/// with the address and the namespace named and the next step, the worker last of them; behind
/// the worker's end the server holds no namespace of that name, so no command made one. Rejects
/// a worker that
/// hands the namespace to the engine's worker unasked: that one was silent for 60 seconds and
/// outlasted a SIGTERM by 20, and fails this case at its 30 seconds. Rejects a `request` that
/// prints the server's refusal of its start and an `answer` that reads the refusal as an update
/// that is not found.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_command_in_a_namespace_the_server_does_not_hold_ends_with_the_namespace_named() {
    let dir = TempDir::new();
    let namespace = support::namespace("held-by-no-server");
    fs::copy(example("request.json"), dir.path().join("request.json")).expect("copy the request");
    let refused = format!(
        "factory-runtime: the server at {} holds no namespace {namespace}, and the runtime \
         creates none: register the namespace on the server, or name one it holds in \
         TEMPORAL_NAMESPACE\n",
        address()
    );
    let commands: [(&str, &[&str]); 5] = [
        ("request", &["request", "request.json"]),
        (
            "answer",
            &["answer", "--request", "dashboard-update-1", "--as", "ada"],
        ),
        (
            "record",
            &[
                "record",
                "--request",
                "dashboard-update-1",
                "--out",
                "r.json",
            ],
        ),
        (
            "transfer",
            &[
                "transfer",
                "--request",
                "dashboard-update-1",
                "--to",
                "kai",
                "--expect",
                "1",
            ],
        ),
        ("worker", &["worker", "--apply", "true", "--verify", "true"]),
    ];
    let head = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));
    for (name, args) in commands {
        let mut command = Process::start(head, name, dir.path(), &namespace, args);
        let status = command.wait(Instant::now() + Duration::from_secs(30)).await;
        let said = log(dir.path(), name);
        let status_of = if name == "request" { 3 } else { 1 };
        assert_eq!(status.code(), Some(status_of), "{name}: {said}");
        assert_eq!(said, refused, "{name}");
        assert_eq!(log(dir.path(), &format!("{name}.out")), "", "{name}");
    }
    let target = factory_runtime::connection::Target {
        address: address(),
        namespace: namespace.clone(),
    };
    let client = target.connect().await.unwrap_or_else(|e| panic!("{e}"));
    let asked = DescribeNamespaceRequest {
        namespace,
        ..Default::default()
    };
    let found = client
        .clone()
        .describe_namespace(tonic::Request::new(asked))
        .await;
    assert_eq!(
        found.map(|_| ()).map_err(|e| e.code()),
        Err(tonic::Code::NotFound)
    );
}

/// A request whose file its owner keeps at mode 600, on a worker and a `record` that both run at
/// umask 022: the owner's instruction with its two directories, and a record written where none
/// stood, take the request file's bits, by hand 600 for a file and 700 for a directory, and no
/// set-ID or sticky bit but the set-group-ID bit that a directory takes from the one above it.
/// Rejects
/// an assignment or a new record left at the umask's mode, 644 and 755 there (issue #83).
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_owner_only_request_leaves_an_owner_only_assignment_and_record() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let id = "owner-only";
    let mut case = Case::without_worker(Some(&request(id, 20, 120)), None).await;
    let kept = fs::Permissions::from_mode(0o600);
    fs::set_permissions(case.path("request.json"), kept).expect("keep the request");
    case.start_worker();
    let (_request, started, _) = case.request();
    let until = started + case.deadlines().1;
    let laid = "assignments/ada/owner-only.md";
    case.wait_for(laid, until).await;
    let (status, _) = case.record(id, "record.json", until).await;
    assert!(status.success(), "record ended with {status}");
    let mode = |name: &str| fs::metadata(case.path(name)).expect(name).mode() & 0o7777;
    let modes = ["assignments", "assignments/ada", laid, "record.json"].map(mode);
    let group = mode(".") & 0o2000;
    assert_eq!(modes, [0o700 | group, 0o700 | group, 0o600, 0o600]);
}

/// Case 2, the lead stopped ahead of its answer: nobody answers in the owner's name by the
/// duty's deadline, and the successor's answer ahead of it changes nothing. The successor's
/// instruction stands behind the duty's deadline, where the target holds the handoff's version
/// and refuses the shipped applier under version 1 (group 5 of `stack/refusal.rs`), a late
/// answer in the owner's name changes nothing, and the successor's answer completes the update
/// inside the request's deadline.
/// Rejects a workflow that waits for the lead with no deadline, which never replies, one
/// that takes any answer, and a handoff that installs nothing.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn the_successor_completes_inside_the_deadline_where_the_lead_stopped() {
    let id = "lead-stopped";
    let case = Case::new(Some(&request(id, 2, 30)), None).await;
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.wait_for("assignments/ada/lead-stopped.md", until)
        .await;
    assert!(case.answer(id, "lin", until).await.success());
    assert!(
        started.elapsed() < duty,
        "the successor's early answer went out behind the duty's deadline"
    );
    assert!(
        !case.applied_by_signal(id, 1, until).await,
        "the successor's answer ahead of the handoff started a stage"
    );

    case.wait_for("assignments/lin/lead-stopped.md", until)
        .await;
    assert!(
        started.elapsed() >= duty,
        "the successor's instruction stood ahead of the duty's deadline"
    );
    refusal::expired_authority_is_refused(&case, id);
    let instruction = fs::read_to_string(case.path("assignments/lin/lead-stopped.md"))
        .expect("read the successor's instruction");
    assert!(
        instruction.contains("- request: lead-stopped\n"),
        "{instruction}"
    );
    assert!(
        instruction.contains("factory-runtime answer --request lead-stopped --as lin"),
        "{instruction}"
    );
    assert_eq!(
        case.dashboard(),
        DASHBOARD,
        "the target changed ahead of an answer"
    );

    assert!(case.answer(id, "ada", until).await.success());
    assert!(
        !case.applied_by_signal(id, 2, until).await,
        "the owner's answer behind the handoff started a stage"
    );
    assert!(case.answer(id, "lin", until).await.success());
    assert!(
        case.applied_by_signal(id, 3, until).await,
        "the successor's answer behind the handoff started no application"
    );
    let status = request.wait(until).await;

    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("lin"));
    let evidence = case.path("runs/lead-stopped/verify/attempt-1/evidence.md");
    assert_eq!(result.evidence.as_deref(), Some(evidence.as_path()));
    assert_eq!(
        case.assignments(),
        ["ada/lead-stopped.md", "lin/lead-stopped.md"]
    );
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Completed);
}

/// A made applier: it writes evidence of a success, ends at status 0 and leaves the target.
const UNCHANGED_TARGET_APPLIER: &str = "#!/bin/sh
printf '# Application\\n\\nApplied the change.\\n' >\"$2\"
";

/// Case 3, an applier that reports success over an unchanged target: the verifier reads the
/// target itself and the update fails at its verification. Rejects a reply taken from the
/// applier's report.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_reported_success_over_an_unchanged_target_fails_the_verification() {
    let id = "unchanged-target";
    let case = Case::new(Some(&request(id, 20, 120)), Some(UNCHANGED_TARGET_APPLIER)).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.wait_for("assignments/ada/unchanged-target.md", until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    let status = request.wait(until).await;

    assert!(!status.success(), "request ended with {status}");
    assert_eq!(case.dashboard(), DASHBOARD);
    assert!(case
        .path("runs/unchanged-target/apply/attempt-1/evidence.md")
        .is_file());
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Failed(Stage::Verification));
    assert_eq!(result.answered_by.as_deref(), Some("ada"));
    // The verifier judges no in each of its three runs, and the result names the third one's
    // file, which holds the verifier's own words on the target it read; no fourth starts.
    let evidence = case.path("runs/unchanged-target/verify/attempt-3/evidence.md");
    assert_eq!(result.evidence.as_deref(), Some(evidence.as_path()));
    let text = fs::read_to_string(&evidence).expect("read the evidence that the result names");
    assert!(
        text.contains("\nFailed: 0 lines of the dashboard at "),
        "{text}"
    );
    assert!(
        !case.path("runs/unchanged-target/verify/attempt-4").exists(),
        "a fourth verifier ran"
    );
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Completed);
    // When verification fails, `request` reports on stderr the runs directory of the applier
    // and the verifier, behind the line of its start and with no other line.
    let outcome = format!(
        "request {id}: ended: failed at verification, effect absent; read the result {}\n",
        case.path("result.json").display()
    );
    assert_eq!(case.out("request"), outcome);
    let failed = format!(
        "factory-runtime: request {id}: ended: the files that the runs of the applier and of the \
         verifier wrote, their instructions, their output and any evidence, stand under {}; {}\n",
        case.path("runs/unchanged-target").display(),
        runs_in_the_record(id)
    );
    let said = format!("{}{failed}", waits(&case, id));
    assert_eq!(case.log("request"), said);
}

/// A made applier: the shipped one, behind which the dashboard loses its read bits, as where the
/// verifier's party may not read the target.
const UNREADABLE_BEHIND_APPLIER: &str = "#!/bin/sh
sh \"$(dirname \"$0\")/apply.sh\" \"$@\" || exit
chmod a-r dashboard/dashboard.md
";

/// The change is applied and no read of the verifier may see it up to the request's deadline of 12
/// seconds, so the update fails at
/// `verification` with `effect` `unread` over a change that stands (issue #195). The line behind
/// that end and the line of a second `request` of the file are written by hand: each asks for a
/// read of the target and names no new `id` as a step, and the target, read again, shows the
/// change once. Rejects a line that sends its reader to a further update under a new `id`, which
/// applies the change a second time.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn the_lines_behind_an_unread_verification_name_no_new_id() {
    use std::os::unix::fs::PermissionsExt;
    let id = "unread-verification";
    let case = Case::new(Some(&request(id, 10, 12)), Some(UNREADABLE_BEHIND_APPLIER)).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline + Duration::from_secs(15);
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    let status = request.wait(until).await;

    assert_eq!(status.code(), Some(1), "request ended with {status}");
    let result = case.path("result.json");
    let outcome = format!(
        "request {id}: ended: failed at verification, effect unread; read the result {}\n",
        result.display()
    );
    assert_eq!(case.out("request"), outcome);
    let read = "the result says nothing more of the target than its effect states, and the \
                application's entry in `record` names its outcome and any evidence: read the \
                target, once no applier of that update can write, ahead of any further request, \
                which under a new `id` applies the change again where it stands\n";
    let failed = format!(
        "factory-runtime: request {id}: ended: the files that the runs of the applier and of the \
         verifier wrote, their instructions, their output and any evidence, stand under {}; {}; \
         {read}",
        case.path(&format!("runs/{id}")).display(),
        runs_in_the_record(id)
    );
    let said = format!("{}{failed}", waits(&case, id));
    assert_eq!(case.log("request"), said);
    let file = case.path("request.json");
    let file = file.to_str().expect("a UTF-8 path");
    let again = case.start("rerun", &["request", file]).wait(until).await;
    assert_eq!(again.code(), Some(3));
    let stands = format!(
        "factory-runtime: {}: a file stands at the result's path: the result of request {id}, \
         which failed at verification, effect unread: the target can hold the change, whole or in \
         part, and can still change while an applier of that update runs; {read}",
        result.display()
    );
    assert_eq!(case.log("rerun"), stands);
    let dashboard = case.path("dashboard/dashboard.md");
    fs::set_permissions(&dashboard, fs::Permissions::from_mode(0o644)).expect("open the target");
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
}

const FAILING_APPLIER: &str = "#!/bin/sh
echo started >> applications.log
exit 1
";

/// A made applier that installs a version as the shipped applier does, where its instruction
/// names no change, and fails every application.
const FAILING_APPLICATION: &str = "#!/bin/sh
grep -q '^- change: ' \"$1\" || exec sh \"$(dirname \"$0\")/apply.sh\" \"$@\"
exit 1
";

/// An applier that fails: each failed application is followed by a read of the target, which
/// finds the change absent and alone lets a further application start, and the update fails at
/// `application` with `effect` `absent` and the evidence of that read. The record's entries are
/// pairs, each a failed application with a read that found the change absent directly behind
/// it, and `request` prints the failed stage with the effect. Rejects a retry with no read, a
/// failed result that says nothing of the target, and a `request` that prints no effect.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_failed_application_fails_the_update_with_the_change_read_absent() {
    let id = "failed-application";
    let case = Case::new(Some(&request(id, 20, 120)), Some(FAILING_APPLIER)).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.wait_for("assignments/ada/failed-application.md", until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    let status = request.wait(until).await;

    assert!(!status.success(), "request ended with {status}");
    assert_eq!(case.dashboard(), DASHBOARD);
    let started_runs =
        fs::read_to_string(case.path("applications.log")).expect("read the applier's runs");
    let closed = record::read_out(&case, id, |out| out["state"] == "closed", until).await;
    let entries = closed["actions"].as_array().expect("the actions");
    let applications = entries.iter().filter(|a| a["kind"] == "apply").count();
    assert_eq!(started_runs, "started\n".repeat(applications), "{closed}");
    assert!(!entries.is_empty() && entries.len() % 2 == 0, "{closed}");
    for pair in entries.chunks(2) {
        let read = [
            &pair[0]["kind"],
            &pair[0]["outcome"],
            &pair[1]["kind"],
            &pair[1]["found"],
        ];
        assert_eq!(read, ["apply", "failed", "verify", "absent"], "{closed}");
    }
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Failed(Stage::Application));
    assert_eq!(result.answered_by.as_deref(), Some("ada"));
    assert_eq!(result.effect, Some(Effect::Absent));
    let evidence = result.evidence.expect("the read's evidence");
    assert!(evidence.starts_with(case.path("runs/failed-application/verify")));
    let read = fs::read_to_string(&evidence).expect("read the read's evidence");
    assert!(read.contains("- found: absent\n"), "{read}");
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Completed);
    // The result names the failed stage alone, so `request` names on its standard error where
    // the stage's files stand, behind the line of its start and with no other line; its
    // standard output holds the one outcome line.
    let outcome = format!(
        "request {id}: ended: failed at application, effect absent; read the result {}\n",
        case.path("result.json").display()
    );
    assert_eq!(case.out("request"), outcome);
    let failed = format!(
        "factory-runtime: request {id}: ended: the files that the runs of the applier wrote, their \
         instructions, their output and any evidence, stand under {}; {}\n",
        case.path("runs/failed-application").display(),
        runs_in_the_record(id)
    );
    let said = format!("{}{failed}", waits(&case, id));
    assert_eq!(case.log("request"), said);
    // A second request of the file, behind the failed result, while the server holds the update
    // as ended and adds no word: the refusal names the effect that the result states and what a
    // further update of the change takes, written by hand. Rejects a line that names the step
    // only where no server answers, as the plain case has it, and one that puts the server's
    // word on an ended update in the step's place.
    let file = case.path("request.json");
    let file = file.to_str().expect("a UTF-8 path");
    let again = case.start("rerun", &["request", file]).wait(until).await;
    assert_eq!(again.code(), Some(3));
    let stands = format!(
        "factory-runtime: {}: a file stands at the result's path: the result of request {id}, \
         which failed at application, effect absent; an id serves one update and the runtime \
         replaces no result: once the update of this id has ended, a further update of the \
         change takes a new `id` in {file}, and another `result` there or this one moved away\n",
        case.path("result.json").display()
    );
    assert_eq!(case.log("rerun"), stands);
}

const TALKING_APPLIER: &str = "#!/bin/sh
echo a-marker-of-the-appliers-output >&2
exit 3
";

/// What a failing applier prints stays in its attempt's directory (issue #81): the marker stands
/// in each attempt's `output.log`, behind the runner's line with the worker's process id and
/// working directory; each of the applier's three failures in the update's history
/// is the exit status with that attempt's log's path, and each read behind it the verifier's
/// status with its own log's path, written out by hand here, and no event of the history holds
/// the marker. The worker says each of the six on its standard error, one line an engine
/// attempt, with its directory's number and the history's message (issue #156). The history is
/// read as its events' debug text, which shows each string of an event
/// whole and, of a payload of more than 64 bytes, the first and the last 32 alone, in base64: so
/// the case sees no output that an activity put in a payload. Rejects an activity whose message
/// carries the last
/// lines of its command's output, and a worker that says nothing of a failed attempt, or numbers
/// each action's by the engine's attempt, which is 1 for all.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_failed_appliers_output_stands_in_its_log_and_not_in_the_history() {
    let id = "talking-applier";
    let case = Case::new(Some(&request(id, 20, 120)), Some(TALKING_APPLIER)).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.wait_for("assignments/ada/talking-applier.md", until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    assert!(!request.wait(until).await.success());

    let runs = case.path("runs/talking-applier");
    let logs = [1, 2, 3].map(|n| {
        let log = |stage| runs.join(format!("{stage}/attempt-{n}/output.log"));
        (log("apply"), log("verify"))
    });
    let worker = case.worker.as_ref().expect("the case's worker").child.id();
    let runner = format!(
        "the runner: the worker's process {worker}, in the working directory {}\n",
        case.dir.path().display()
    );
    for (log, _) in &logs {
        let printed = behind_the_walk(log, &runner);
        assert_eq!(printed, "a-marker-of-the-appliers-output\n");
    }
    let events = case
        .client
        .get_workflow_handle::<TargetUpdate>(id)
        .fetch_history(WorkflowFetchHistoryOptions::default())
        .into_events()
        .await
        .expect("read the workflow's history");
    let failed = |event: &HistoryEvent| match &event.attributes {
        Some(Attributes::ActivityTaskFailedEventAttributes(failed)) => {
            Some(failed.failure.as_ref()?.message.clone())
        }
        _ => None,
    };
    let failures: Vec<String> = events.iter().filter_map(failed).collect();
    let end = "the process ended with exit status: 3 and wrote no evidence";
    let read = "the process ended with exit status: 1";
    let expected: Vec<String> = logs
        .iter()
        .flat_map(|(applied, verified)| {
            [
                format!("{end}; its output stands in {}", applied.display()),
                format!("{read}; its output stands in {}", verified.display()),
            ]
        })
        .collect();
    assert_eq!(failures, expected);
    let kinds = ["apply", "verify"].iter().cycle();
    let lines = expected
        .iter()
        .zip(kinds)
        .enumerate()
        .map(|(at, (why, kind))| {
            let n = at / 2 + 1;
            format!("factory-runtime: request {id}: {kind} failed at attempt {n}: {why}\n")
        });
    let said = serves(&case) + &lines.collect::<String>();
    assert_eq!(case.worker_log(1 + failures.len(), until).await, said);
    let history = format!("{events:?}");
    assert!(
        !history.contains("a-marker-of-the-appliers-output"),
        "the history holds the marker"
    );
}

/// A worker whose applier's program does not stand (issue #156): each application ends with no
/// command started, in a directory of its own whose log holds the runner's line and, behind it,
/// the program and the reason, and the worker says each in one line by that directory's number;
/// each read behind it finds the change absent, and the update fails at its application. The
/// lines are written by hand. Rejects a worker that says nothing of an attempt that its own code
/// ended outside the command's run, as one whose program cannot start, and one that starts with
/// no word of that program.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_applier_that_cannot_start_is_told_by_its_attempts_directory() {
    let id = "absent-applier";
    let mut case = Case::without_worker(Some(&request(id, 20, 60)), None).await;
    let program = case.path("no-applier");
    let program = program.to_str().expect("a UTF-8 path");
    let args = ["worker", "--apply", program, "--verify", "sh verify.sh"];
    case.worker = Some(case.start("worker", &args));
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    let status = request.wait(until).await;

    assert_eq!(status.code(), Some(1), "request ended with {status}");
    let outcome = case.result(id).outcome;
    assert_eq!(outcome, Outcome::Failed(Stage::Application));
    let runs = case.path(&format!("runs/{id}"));
    let worker = case.worker.as_ref().expect("the case's worker").child.id();
    let cause = "No such file or directory (os error 2)";
    let lines = [1, 2, 3].map(|n| {
        let log = runs.join(format!("apply/attempt-{n}/output.log"));
        let runner = format!(
            "the runner: the worker's process {worker}, in the working directory {}\n",
            case.dir.path().display()
        );
        let said = format!("the runner did not start {program}: {cause}\n");
        assert_eq!(behind_the_walk(&log, &runner), said);
        format!(
            "factory-runtime: request {id}: apply failed at attempt {n}: the process cannot \
             start: {cause}\n\
             factory-runtime: request {id}: verify failed at attempt {n}: the process ended with \
             exit status: 1; its output stands in {}\n",
            runs.join(format!("verify/attempt-{n}/output.log"))
                .display()
        )
    });
    let serves = serves(&case).replace("`sh apply.sh ", &format!("`{program} "));
    let absent = format!(
        "factory-runtime: the worker cannot start the program `{program}` of --apply: it finds no \
         file at that path that it may execute; it serves on, and each run of that command fails \
         until one stands\n"
    );
    let said = serves + &absent + &lines.concat();
    assert_eq!(case.worker_log(8, until).await, said);
}

/// An application whose request the worker's reader refuses, here since the directory that the
/// request's `result` names through `..` went behind the laying, ends with no directory of its
/// own: the worker says it in one line with no number, which names the directory to make, and
/// once the case has made it again the update completes with the change once (issue #156).
/// Rejects a worker that says nothing of an action it refused ahead of its attempt's directory.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_application_whose_request_is_refused_is_told_and_completes_once_repaired() {
    let id = "gone-directory";
    let text = request(id, 20, 60).replace("\"result.json\"", "\"sub/../result.json\"");
    let mut case = Case::without_worker(Some(&text), None).await;
    let sub = case.path("sub");
    fs::create_dir(&sub).expect("make the directory");
    case.start_worker();
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    fs::remove_dir(&sub).expect("remove the directory");
    assert!(case.answer(id, "ada", until).await.success());
    let lines = case.worker_log(2, until).await;
    fs::create_dir(&sub).expect("make the directory again");
    let status = request.wait(until).await;

    let refused = format!(
        "factory-runtime: request {id}: apply failed: field `result`: expected {}/.. to be a \
         directory that stands: No such file or directory (os error 2); the attempt left no \
         directory",
        sub.display()
    );
    let behind = lines.strip_prefix(&serves(&case));
    assert_eq!(
        behind.and_then(|lines| lines.lines().next()),
        Some(&*refused)
    );
    assert_eq!(status.code(), Some(0), "request ended with {status}");
    assert_eq!(case.result(id).outcome, Outcome::Completed);
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
}

/// Case 4, neither the owner nor the successor answers: the update fails at its assignment,
/// with the reply that writes its result asked for no earlier than the request's deadline and
/// earlier than the duty's deadline added to it. Rejects a handoff that sets the request's deadline
/// again.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn no_answer_fails_the_assignment_at_the_original_deadline() {
    let id = "nobody-answers";
    let case = Case::new(Some(&request(id, 4, 6)), None).await;
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();

    // The instruction is due inside the deadline, and the result no later than a deadline set
    // again would bring it.
    case.wait_for("assignments/lin/nobody-answers.md", started + deadline)
        .await;
    let status = request.wait(started + deadline + duty).await;

    assert!(!status.success(), "request ended with {status}");
    assert_eq!(case.dashboard(), DASHBOARD);
    for stage in ["apply", "verify"] {
        let path = case.path(&format!("runs/nobody-answers/{stage}"));
        assert!(!path.exists(), "a stage behind the assignment ran");
    }
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Failed(Stage::Assignment));
    assert_eq!(result.answered_by, None);
    assert_eq!(result.evidence, None);
    let accepted = case.accepted(id, started + deadline + duty).await;
    let replied = case.replied(id).await;
    assert!(
        replied >= accepted + deadline,
        "replied ahead of the deadline"
    );
    assert!(
        replied < accepted + deadline + duty,
        "replied as late as a deadline set again"
    );
    assert_eq!(
        case.assignments(),
        ["ada/nobody-answers.md", "lin/nobody-answers.md"]
    );
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Completed);
    let outcome = format!(
        "request {id}: ended: failed at assignment; read the result {}\n",
        case.path("result.json").display()
    );
    assert_eq!(case.out("request"), outcome);
    let failed = format!(
        "factory-runtime: request {id}: ended: no application started under a counted answer in the \
         name of ada or of lin inside the request's deadlines, or an instruction was not laid; \
         an instruction that was laid stands under {}\n",
        case.path("assignments").display()
    );
    let said = format!("{}{failed}", waits(&case, id));
    assert_eq!(case.log("request"), said);
}

/// Case 5's one made delay: its worker starts this long behind its request, behind the duty's
/// deadline and ahead of the request's.
const WORKER_DELAY: Duration = Duration::from_secs(4);

/// Case 5, a request that waits for its worker: the owner answers as soon as the server accepts
/// the request, ahead of the duty's deadline, while no worker of the namespace runs; the worker
/// starts behind the duty's deadline, and nobody answers again. The task that reads the owner's
/// answer stands behind the duty's deadline, so it counts for nothing: the successor's
/// instruction is the one laid, and the update fails at its assignment at the request's deadline
/// counted from the request's acceptance. Rejects a workflow that counts its deadlines from its
/// first task, which replies 4 seconds late, and one that takes a queued answer ahead of a
/// handoff that is due, which completes the update in the owner's name.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_late_worker_finds_the_duty_handed_off_and_the_deadline_from_the_start() {
    let id = "late-worker";
    let mut case = Case::without_worker(Some(&request(id, 2, 6)), None).await;
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    let accepted = case.accepted(id, until).await;
    assert!(case.answer(id, "ada", until).await.success());
    assert!(
        started.elapsed() < duty,
        "the owner's answer went out behind the duty's deadline"
    );
    tokio::time::sleep_until((started + WORKER_DELAY).into()).await;
    case.start_worker();
    case.wait_for("assignments/lin/late-worker.md", until).await;
    assert!(
        !case.applied_by_signal(id, 1, until).await,
        "the owner's answer ahead of the duty's deadline, read behind it, started a stage"
    );
    let status = request.wait(until + duty).await;

    assert!(!status.success(), "request ended with {status}");
    assert_eq!(case.dashboard(), DASHBOARD);
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Failed(Stage::Assignment));
    assert_eq!(result.answered_by, None);
    let replied = case.replied(id).await;
    assert!(
        replied >= accepted + deadline,
        "replied ahead of the deadline"
    );
    assert!(
        replied < accepted + deadline + duty,
        "replied as late as a deadline counted from the first workflow task"
    );
    assert_eq!(case.assignments(), ["lin/late-worker.md"]);
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Completed);
}

/// The request deadline counts from the moment the server accepts the request.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_behind_the_deadline_fails_the_assignment_with_nothing_laid() {
    let id = "spent-deadline";
    let mut case = Case::without_worker(Some(&request(id, 2, 4)), None).await;
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();

    case.sleep_behind_start(id, deadline, started + deadline)
        .await;
    case.start_worker();
    let status = request.wait(started + deadline + duty).await;

    assert!(!status.success(), "request ended with {status}");
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Failed(Stage::Assignment));
    assert_eq!(result.answered_by, None);
    assert!(
        !case.path("assignments").exists(),
        "an instruction was laid behind the deadline"
    );
    assert!(
        !case.path("runs").exists(),
        "a stage ran behind the deadline"
    );
    assert_eq!(case.dashboard(), DASHBOARD);
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Completed);
}

#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_linked_assignments_directory_fails_the_assignment_with_nothing_laid_through_it() {
    let id = "linked-assignments";
    let case = Case::new(Some(&request(id, 20, 120)), None).await;
    fs::create_dir(case.path("elsewhere")).expect("lay another directory");
    std::os::unix::fs::symlink(case.path("elsewhere"), case.path("assignments"))
        .expect("link the assignments directory");
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();

    let status = request.wait(started + deadline).await;

    assert!(!status.success(), "request ended with {status}");
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Failed(Stage::Assignment));
    let laid: Vec<_> = fs::read_dir(case.path("elsewhere"))
        .expect("list the linked directory")
        .collect();
    assert!(laid.is_empty(), "an instruction was laid through the link");
    assert!(!case.path("runs").exists(), "a stage ran");
    assert_eq!(case.dashboard(), DASHBOARD);
}

/// A made applier: it records its start, waits for the case's gate, ten seconds at most, and then
/// applies as the shipped applier does.
const GATED_APPLIER: &str = "#!/bin/sh
echo started >> applications.log
i=0; while [ ! -e gate ] && [ $i -lt 200 ]; do sleep 0.05; i=$((i + 1)); done
exec sh apply.sh \"$1\" \"$2\"
";

/// A stop of the worker over an open application: `signal` reaches the worker of the request
/// `id` while its applier waits at its gate, which the case opens once it has read what the worker
/// says at the signal. The worker ends at status 0 behind the application, with the
/// target changed, and a second worker carries the update to `completed` on the one
/// application. That worker, whose read has ended, is then stopped, and each worker's log holds
/// three lines, by hand from the contract's part 6: the start's, the stop's form for what it ran
/// and the last one. Rejects a clean end with no line, and a stop behind a command's end that
/// says that the worker waits for it.
async fn a_stop_over_an_open_application(id: &str, signal: Signal) {
    let mut case = Case::new(Some(&request(id, 20, 120)), Some(GATED_APPLIER)).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    case.wait_for("applications.log", until).await;
    assert_eq!(
        case.dashboard(),
        DASHBOARD,
        "the application ended ahead of the signal"
    );
    let mut worker = case.worker.take().expect("the case's worker");
    worker.signal(signal);
    // The worker says at the signal that it waits for its commands, while the applier stands at
    // its gate: an operator who sent the signal over an open application otherwise reads nothing
    // for up to 60 seconds. Rejects a worker that says it behind its wait.
    while !case.log("worker").ends_with(STOPS) {
        assert!(Instant::now() < until, "{}", case.log("worker"));
        tokio::time::sleep(POLL).await;
    }
    // The applier still stands at its gate, so a line written behind the wait finds the target
    // changed.
    assert_eq!(
        case.dashboard(),
        DASHBOARD,
        "the worker said it behind its wait"
    );
    assert!(
        worker
            .child
            .try_wait()
            .expect("look at the worker")
            .is_none(),
        "the worker ended ahead of its line"
    );
    case.dir.write("gate", "");
    let ended = worker.wait(until).await;

    assert!(
        ended.success(),
        "the worker ended with {ended} over an open application"
    );
    assert_eq!(
        case.dashboard(),
        format!("{DASHBOARD}{}\n", line(id)),
        "the worker ended ahead of its application"
    );
    // The stopped worker said its three lines and no other.
    let first = format!("{}{STOPS}{HAS_ENDED}", serves(&case));
    assert_eq!(case.log("worker"), first);
    // The engine holds no open application behind the worker's end and ahead of the second
    // worker's start, so it took the first one's report. Rejects a worker that ends at status 0
    // with its application unreported, over which the second reads the change and completes.
    let apply = ActivityDefinition::name(&Activities::apply);
    let open = signals::attempt(&case, id, apply).await;
    assert_eq!(
        open, None,
        "the worker ended with no report of its application"
    );
    drop(worker);
    case.start_worker();
    let status = request.wait(until).await;

    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let started_runs =
        fs::read_to_string(case.path("applications.log")).expect("read the applier's runs");
    assert_eq!(
        started_runs, "started\n",
        "the applier started more than once"
    );
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("ada"));
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Completed);
    let mut second = case.worker.take().expect("the second worker");
    second.signal(signal);
    let ended = second.wait(until).await;
    assert_eq!(
        ended.code(),
        Some(0),
        "the second worker ended with {ended}"
    );
    let second = format!("{}{STOPS_IDLE}{HAS_ENDED}", serves(&case));
    assert_eq!(case.log("worker"), first + &second);
}

/// A worker stopped by SIGINT, with no update open: it says at the signal that it stops and runs
/// no command, ends at status 0 and says so, and says no other line. Rejects a worker that leaves SIGINT at its default,
/// which ends it by the signal with no line and loses the outcome of a command it runs, and one
/// that takes SIGINT and runs on, which fails this case at its 30 seconds, a working value.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_stopped_by_sigint_says_that_it_stops_and_ends_at_status_0() {
    let mut case = Case::new(Some(&request("interrupted-worker", 20, 120)), None).await;
    let until = Instant::now() + Duration::from_secs(30);
    // The worker takes the signal from its default ahead of its line at its start.
    while case.log("worker") != serves(&case) {
        assert!(Instant::now() < until, "{}", case.log("worker"));
        tokio::time::sleep(POLL).await;
    }
    let mut worker = case.worker.take().expect("the case's worker");
    kill_process(Pid::from_child(&worker.child), Signal::INT).expect("signal the worker");
    let ended = worker.wait(until).await;

    assert_eq!(ended.code(), Some(0), "the worker ended with {ended}");
    let said = format!("{}{STOPS_IDLE}{HAS_ENDED}", serves(&case));
    assert_eq!(case.log("worker"), said);
    assert_eq!(case.out("worker"), "");
}

/// A worker whose standard error is a full pipe with no reader from its start, signalled with
/// SIGTERM once it holds both stop signals, with no update open, ends at status 0 inside 30
/// seconds, a working value. Rejects a stop, or a line at its start (a second reader's finding at
/// c4481a4), that it waits behind: either blocks on the pipe with both signals taken.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_whose_error_stream_is_a_full_pipe_stops_at_sigterm() {
    use std::io::Write;
    let case = Case::without_worker(Some(&request("full-pipe-worker", 20, 120)), None).await;
    let until = Instant::now() + Duration::from_secs(30);
    let (reader, mut writer) = std::io::pipe().expect("a pipe");
    let stderr = std::os::fd::OwnedFd::from(writer.try_clone().expect("a copy of its end"));
    let size = rustix::pipe::fcntl_getpipe_size(&reader).expect("the pipe's size");
    writer.write_all(&vec![0; size]).expect("fill the pipe");
    let out = fs::File::create(case.path("worker.out.log")).expect("a log");
    let apply = format!("sh {}", case.applier);
    let args = ["worker", "--apply", &apply, "--verify", "sh verify.sh"];
    let mut worker = Process::spawn(
        Path::new(env!("CARGO_BIN_EXE_factory-runtime")),
        "worker",
        case.dir.path(),
        &case.namespace,
        &args,
        [out, stderr.into()],
    );
    // The worker's mask of caught signals: SIGINT is its bit 1 and SIGTERM its bit 14.
    let status = format!("/proc/{}/status", worker.child.id());
    let caught = || {
        let text = fs::read_to_string(&status).expect("the worker's status");
        let mask = text.lines().find_map(|line| line.strip_prefix("SigCgt:"));
        mask.and_then(|mask| u64::from_str_radix(mask.trim(), 16).ok())
    };
    while caught().is_none_or(|mask| mask & 0x4002 != 0x4002) {
        assert!(Instant::now() < until, "no stop signal taken in time");
        tokio::time::sleep(POLL).await;
    }
    worker.terminate();
    let ended = worker.wait(until).await;

    assert_eq!(ended.code(), Some(0), "the worker ended with {ended}");
    drop(reader);
}

/// A worker whose standard error is a full pipe with no reader from its start, over an applier
/// that fails: each failed attempt's report reaches the engine all the same, so the update ends
/// `failed` at its application inside its deadline, with no attempt that the engine timed out,
/// and the worker then stops at SIGTERM (issue #156). Rejects a line written on the activity's
/// own thread, which blocks there ahead of the report.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_failed_attempts_report_waits_for_no_full_error_stream() {
    use std::io::Write;
    let id = "full-pipe-failure";
    let case = Case::without_worker(Some(&request(id, 20, 60)), Some(FAILING_APPLICATION)).await;
    let (reader, mut writer) = std::io::pipe().expect("a pipe");
    let stderr = std::os::fd::OwnedFd::from(writer.try_clone().expect("a copy of its end"));
    let size = rustix::pipe::fcntl_getpipe_size(&reader).expect("the pipe's size");
    writer.write_all(&vec![0; size]).expect("fill the pipe");
    let out = fs::File::create(case.path("worker.out.log")).expect("a log");
    let apply = format!("sh {}", case.applier);
    let mut worker = Process::spawn(
        Path::new(env!("CARGO_BIN_EXE_factory-runtime")),
        "worker",
        case.dir.path(),
        &case.namespace,
        &["worker", "--apply", &apply, "--verify", "sh verify.sh"],
        [out, stderr.into()],
    );
    let (_, deadline) = case.deadlines();
    let (mut asked, started, _) = case.request();
    let until = started + deadline;
    case.wait_for("assignments/ada/full-pipe-failure.md", until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    let status = asked.wait(until).await;

    assert_eq!(status.code(), Some(1));
    let outcome = case.result(id).outcome;
    assert_eq!(outcome, Outcome::Failed(Stage::Application));
    let events = driver::history(&case, id).await;
    let timed_out = driver::count(&events, EventType::ActivityTaskTimedOut);
    assert_eq!(timed_out, 0, "attempts that the engine timed out");
    worker.terminate();
    assert_eq!(worker.wait(until).await.code(), Some(0));
    drop(reader);
}

/// A whole run whose every line goes to the full device, where none can be written, ends at the
/// statuses its work gives: the worker's two lines, the line of `request` behind its start, its
/// outcome line and the line behind its failed application, `transfer`'s two and `answer`'s. The
/// update fails at its application, so `request` and the refused transfer end at status 1, and
/// the rest at 0; the install of `kai`'s version runs the shipped applier, so the update reaches
/// the application. Rejects a line printed by a macro that panics on a failed write, which ends
/// its command at 101.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_run_whose_lines_cannot_be_written_ends_at_the_statuses_of_its_work() {
    let id = "unwritable-lines";
    let case = Case::without_worker(Some(&request(id, 20, 120)), Some(FAILING_APPLICATION)).await;
    let (_, deadline) = case.deadlines();
    let unwritable =
        |name, args: &[&str]| Process::unwritable(name, case.dir.path(), &case.namespace, args);
    let apply = format!("sh {}", case.applier);
    let mut worker = unwritable(
        "worker",
        &["worker", "--apply", &apply, "--verify", "sh verify.sh"],
    );
    let file = case.path("request.json");
    let until = Instant::now() + deadline;
    let mut request = unwritable(
        "request",
        &["request", file.to_str().expect("a UTF-8 path")],
    );

    case.wait_for("assignments/ada/unwritable-lines.md", until)
        .await;
    let transfer = |to| ["transfer", "--request", id, "--to", to, "--expect", "1"];
    let taken = unwritable("transfer", &transfer("kai")).wait(until).await;
    let refused = unwritable("transfer", &transfer("rue")).wait(until).await;
    case.wait_for("assignments/kai/unwritable-lines.md", until)
        .await;
    let answer = ["answer", "--request", id, "--as", "kai", "--authority", "2"];
    let answered = unwritable("answer", &answer).wait(until).await;
    let status = request.wait(until).await;
    worker.terminate();
    let ended = worker.wait(until).await;

    assert_eq!(taken.code(), Some(0), "transfer to kai: {taken}");
    assert_eq!(refused.code(), Some(1), "transfer to rue: {refused}");
    assert_eq!(answered.code(), Some(0), "answer ended with {answered}");
    assert_eq!(status.code(), Some(1), "request ended with {status}");
    assert_eq!(ended.code(), Some(0), "the worker ended with {ended}");
    assert_eq!(case.result(id).outcome, Outcome::Failed(Stage::Application));
}

/// Case 9, a worker stopped over an open application: SIGTERM reaches the worker while its
/// applier runs. The worker ends at status 0 behind the application, with the target changed, and
/// a second worker carries the update to `completed` on the one application. Rejects a worker
/// that ends at the signal, which loses the application's outcome: the update then fails at
/// `application` behind a target that the applier, left running, has changed.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_stopped_over_an_open_application_ends_behind_it_and_the_update_completes() {
    a_stop_over_an_open_application("stopped-worker", Signal::TERM).await;
}

/// A refused request file fails the update ahead of every activity: a client of the case's own
/// starts the workflow with a carried form whose text names a result with the result writer's
/// staging prefix, while the `request.json` on disk is valid; an answer in the owner's name ends
/// at status 0 and waits with it, and the worker starts last. The update fails inside the
/// request's deadline with the reader's message, which names the field `result`, as a failure
/// marked non-retryable, with no activity
/// scheduled, no file of the runtime laid and the dashboard unchanged. Rejects a workflow that
/// hands the file on unread, one that reads the file on disk, one that fails with another
/// message than the reader's, and one whose failure a caller's retry policy would run again.
/// A request started under another workflow id than its own fails the same way, by the field
/// `id` (a finding at high of the address unit's review, issue 49).
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_refused_request_file_fails_the_update_ahead_of_every_activity() {
    let valid = request("refused-file", 5, 30);
    let text = valid.replace("\"result.json\"", "\".result-staging-1-0\"");
    refused_ahead_of_every_activity(&valid, "refused-file", &text, "result").await;
}

#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_request_started_under_another_id_fails_the_update_ahead_of_every_activity() {
    let valid = request("own-id", 5, 30);
    refused_ahead_of_every_activity(&valid, "other-id", &valid, "id").await;
}

async fn refused_ahead_of_every_activity(valid: &str, id: &str, text: &str, field: &str) {
    let mut case = Case::without_worker(Some(valid), None).await;
    let (_, deadline) = case.deadlines();
    let until = Instant::now() + deadline;
    let file = case.start_carried(id, text).await;
    assert!(case.answer(id, "ada", until).await.success());
    case.start_worker();

    assert_eq!(
        case.closed(id, until).await,
        WorkflowExecutionStatus::Failed
    );
    let events = case
        .client
        .get_workflow_handle::<TargetUpdate>(id)
        .fetch_history(WorkflowFetchHistoryOptions::default())
        .into_events()
        .await
        .expect("read the workflow's history");
    let (failure, non_retryable) = events
        .iter()
        .find_map(|event| match &event.attributes {
            Some(Attributes::WorkflowExecutionFailedEventAttributes(failed)) => {
                let failure = failed.failure.as_ref()?;
                let flag = match &failure.failure_info {
                    Some(FailureInfo::ApplicationFailureInfo(info)) => Some(info.non_retryable),
                    _ => None,
                };
                Some((failure.message.clone(), flag))
            }
            _ => None,
        })
        .expect("the history holds the failure");
    assert!(failure.contains(&format!("field `{field}`")), "{failure}");
    // The refusal is the same at every run, so a caller's retry policy runs it no further.
    assert_eq!(non_retryable, Some(true), "{failure}");
    if let Err(refusal) = Request::parse(file) {
        assert_eq!(failure, refusal.to_string());
    }
    // The request's deadline counts from the server's acceptance, the history's first event.
    let at = |event: &HistoryEvent| {
        let time = event.event_time.as_ref().expect("an event's time");
        Duration::new(time.seconds as u64, time.nanos as u32)
    };
    let failed = events
        .iter()
        .find(|event| event.event_type() == EventType::WorkflowExecutionFailed)
        .expect("the history holds the failure");
    assert!(
        at(failed) - at(&events[0]) < deadline,
        "the update failed behind its deadline"
    );
    let scheduled = events
        .iter()
        .filter(|event| event.event_type() == EventType::ActivityTaskScheduled)
        .count();
    assert_eq!(scheduled, 0, "activities were scheduled for a refused file");
    for name in ["assignments", "runs", "result.json", ".result-staging-1-0"] {
        assert!(!case.path(name).exists(), "{name} stands");
    }
    assert_eq!(case.dashboard(), DASHBOARD);
}

/// The reader's bound on a request's text, in UTF-8 bytes.
const TEXT_BOUND: usize = 196_608;

/// A request whose text is one byte above the reader's bound, under an id of its own and beside
/// a worker of its namespace: `request` ends at status 3 with the reader's refusal alone, which
/// names the field `text`, the text's size and the bound; the server holds no execution of the
/// id, in its own words for that, which are not its words for a namespace it does not hold;
/// and no instruction, no run and no result stands, with the target as it stood. Rejects a
/// command that starts such a request: near the largest that the engine starts, the reply's
/// input was above the server's limit of one payload, the task that starts the reply failed at
/// every attempt, and `request` waited behind both deadlines over a changed target.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_request_one_byte_above_the_texts_bound_is_refused_ahead_of_any_start() {
    let id = "text-above-bound";
    let short = request(id, 5, 30);
    let case = Case::new(Some(&short), None).await;
    let (_, deadline) = case.deadlines();
    let fill = TEXT_BOUND + 1 - short.replace(CHANGE, "").len();
    let text = short.replace(CHANGE, &"x".repeat(fill));
    assert_eq!(text.len(), TEXT_BOUND + 1);
    // `Case::new` and `deadlines` read the case's file by the reader, so the longer text is laid
    // behind both.
    case.dir.write("request.json", &text);
    let (mut request, started, _) = case.request();
    let status = request.wait(started + deadline).await;

    assert_eq!(status.code(), Some(3), "request ended with {status}");
    let log = fs::read_to_string(case.path("request.log")).expect("read the request's log");
    let refusal = format!(
        "factory-runtime: request.json: field `text`: expected at most {TEXT_BOUND} bytes, found {}\n",
        TEXT_BOUND + 1
    );
    assert_eq!(log, refusal);
    let described = case
        .client
        .get_workflow_handle::<TargetUpdate>(id)
        .describe(WorkflowDescribeOptions::default())
        .await;
    let absent = format!("workflow not found for ID: {id}");
    assert!(
        matches!(&described, Err(WorkflowInteractionError::NotFound(told)) if told.message() == absent),
        "the server holds an execution of {id}, or answered in other words: {:?}",
        described.map(|execution| execution.status())
    );
    for name in ["assignments", "runs", "result.json"] {
        assert!(!case.path(name).exists(), "{name} stands");
    }
    assert_eq!(case.dashboard(), DASHBOARD);
}

/// A quote-dense request of exactly the text's bound, each quote spelled `\"` in the file, is
/// held, answered and closed on the stack: the record reads out while it is held and behind its
/// result, each read-out holding the request's text as filed with its state, `held` and `closed`,
/// and the second the result as its file holds it; `request` gets its reply at status 0, and the
/// target holds the change once, whole, behind what stood there. Rejects a bound at which the
/// reply's input or the
/// record's read-out is larger than one payload, a read-out that carries another text or none of
/// the result, and an applier that writes the change short beside its marker.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_quote_dense_request_at_the_texts_bound_gets_its_reply() {
    let id = "text-at-bound";
    // The held read can take its 15 seconds on a slow host, ahead of the owner's answer.
    let short = request(id, 60, 120);
    let room = TEXT_BOUND - short.replace(CHANGE, "").len();
    let change = format!("{}{}", "x".repeat(room % 2), r#"\""#.repeat(room / 2));
    let text = short.replace(CHANGE, &change);
    assert_eq!(text.len(), TEXT_BOUND);
    let case = Case::new(Some(&text), None).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    let carries = |out: Option<Vec<u8>>, when: &str| {
        let out = out.unwrap_or_else(|| panic!("no read-out stands {when}"));
        let out: serde_json::Value = serde_json::from_slice(&out).expect("one JSON object");
        let carried = out["request"]["text"].as_str();
        assert!(
            carried == Some(text.as_str()),
            "the read-out {when} holds another text"
        );
        out
    };
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    let (held, out) = case.record(id, "held.json", until).await;
    assert!(held.success(), "record ended with {held} while held");
    assert_eq!(carries(out, "while held")["state"], "held");
    assert!(case.answer(id, "ada", until).await.success());
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("ada"));
    let (closed, out) = case.record(id, "closed.json", until).await;
    assert!(closed.success(), "record ended with {closed} once closed");
    let read = carries(out, "once closed");
    assert_eq!(read["state"], "closed");
    let replied = fs::read_to_string(case.path("result.json")).expect("read the result");
    let replied: serde_json::Value = serde_json::from_str(&replied).expect("one JSON object");
    assert_eq!(read["result"], replied);
    let change = change.replace(r#"\""#, "\"");
    let expected = format!("{DASHBOARD}- {change} (request {id})\n");
    assert!(
        case.dashboard() == expected,
        "the target holds the change other than once, whole"
    );
}

/// The request `short` with quote characters for its change, each `\"` in the file, up to the
/// text's bound: the plain text that encodes to the most bytes.
fn quote_dense(short: &str) -> String {
    let room = TEXT_BOUND - short.replace(CHANGE, "").len();
    let change = format!("{}{}", "x".repeat(room % 2), r#"\""#.repeat(room / 2));
    let text = short.replace(CHANGE, &change);
    assert_eq!(text.len(), TEXT_BOUND);
    text
}

/// A request that the reader accepts and `check_paths` refuses fails in its activities with
/// nothing laid: a client of the case's own starts the workflow with a carried form whose result
/// is named `runs`, the runtime's directory, which the `request` command refuses ahead of any
/// start. Rejects a first instruction's activity that leaves `check_paths` out, which lays the
/// instruction, and a reply's activity that does, which writes the result at the directory's
/// name.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_result_named_as_the_runtimes_directory_fails_the_update_with_nothing_laid() {
    let id = "result-named-runs";
    let valid = request(id, 5, 30);
    let case = Case::new(Some(&valid), None).await;
    let (_, deadline) = case.deadlines();
    let until = Instant::now() + deadline;
    case.start_carried(id, &valid.replace("\"result.json\"", "\"runs\""))
        .await;

    assert_eq!(
        case.closed(id, until).await,
        WorkflowExecutionStatus::Failed
    );
    for name in ["assignments", "runs", "result.json"] {
        assert!(!case.path(name).exists(), "{name} stands");
    }
    assert_eq!(case.dashboard(), DASHBOARD);
}

/// An answer that waits with the start counts: the owner answers as soon as the server accepts
/// the request, while no worker of the namespace runs, and the worker starts ahead of the duty's
/// deadline. The workflow reads the request in its first task ahead of the answer, so the update
/// completes in the owner's name. Rejects a workflow whose answer meets an unread request.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_answer_that_waits_with_the_start_counts() {
    let id = "early-answer";
    let mut case = Case::without_worker(Some(&request(id, 20, 60)), None).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.accepted(id, until).await;
    assert!(case.answer(id, "ada", until).await.success());
    case.start_worker();
    let status = request.wait(until).await;

    assert!(status.success(), "request ended with {status}");
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("ada"));
}

/// A working value: how long the README's script may run in its runs behind the first, which
/// end well ahead of the request's deadline, within a second or two on a quiet host.
const SCRIPT_END: Duration = Duration::from_secs(30);

/// A working value: how long the script's worker and `request` may take to end once the script
/// has ended, where the worker ends a TERM within a second on a quiet host.
const STOPPED: Duration = Duration::from_secs(10);

/// The README's example script as the README holds it, the block that begins with `set -e`,
/// with its one line that names the server and the namespace naming the stack's address and
/// `namespace`; a README with no such line, or with two, fails the case.
fn readme_script_in(namespace: &str) -> String {
    let address = factory_runtime::connection::Target::from_env()
        .expect("the stack's address")
        .address;
    let readme = tree().join("README.md");
    let text = fs::read_to_string(readme).expect("read the README");
    let mut script: Vec<String> = text
        .lines()
        .skip_while(|line| *line != "    set -e")
        .map_while(|line| line.strip_prefix("    "))
        .map(str::to_owned)
        .collect();
    let named: Vec<&mut String> = script
        .iter_mut()
        .filter(|line| line.starts_with("export TEMPORAL_ADDRESS="))
        .collect();
    let [line]: [&mut String; 1] = named
        .try_into()
        .unwrap_or_else(|named: Vec<_>| panic!("{} lines name the server", named.len()));
    *line = format!("export TEMPORAL_ADDRESS={address} TEMPORAL_NAMESPACE={namespace}");
    script.join("\n") + "\n"
}

/// The processes that work in `demo`, each with its command line, its words apart by a NUL, and
/// with its start as `start_of` reads it ahead of the directory and the command line. The
/// kernel names a process's directory by its path without symbolic links, as `demo` is named,
/// and names none for a process that has ended.
fn working_in(
    demo: &Path,
    mut start_of: impl FnMut(Pid) -> Option<String>,
) -> Vec<(Pid, String, String)> {
    let entries = fs::read_dir("/proc").into_iter().flatten().flatten();
    let found = entries.filter_map(|entry| {
        let pid = Pid::from_raw(entry.file_name().to_str()?.parse().ok()?)?;
        let start = start_of(pid)?;
        let cwd = fs::read_link(entry.path().join("cwd")).ok()?;
        let line = fs::read(entry.path().join("cmdline")).ok()?;
        (cwd == demo).then(|| (pid, String::from_utf8_lossy(&line).into_owned(), start))
    });
    found.collect()
}

/// The example's worker in `demo`, found by its directory and its subcommand, and its start,
/// where `start_of` reads the same start behind the two as ahead of them: a number that went
/// to a process of another start during the lookup names no worker.
fn worker_in(
    demo: &Path,
    mut start_of: impl FnMut(Pid) -> Option<String>,
) -> Option<(Pid, String)> {
    let mut working = working_in(demo, &mut start_of).into_iter();
    let (pid, _, start) = working.find(|(_, line, _)| line.split('\0').nth(1) == Some("worker"))?;
    (start_of(pid).as_ref() == Some(&start)).then_some((pid, start))
}

/// A number whose start reads otherwise behind the lookup's look at its process than ahead of it
/// names no worker, one of one start names it, and one whose process ends at the first read
/// names none; rejects a lookup that reads the start once, or first reads it behind its look.
#[test]
fn a_number_whose_start_changes_during_the_lookup_names_no_worker() {
    let dir = TempDir::new();
    let demo = &dir.path().canonicalize().expect("the copy's path");
    dir.write("worker", "echo\nread line\n");
    let mut shell = Command::new("sh");
    shell.arg("worker").current_dir(demo).stdin(Stdio::piped());
    let mut worker = shell.stdout(Stdio::piped()).spawn().expect("sh runs");
    let pid = Pid::from_child(&worker);
    // The shell prints behind its exec alone, so its command line stands for every lookup.
    let mut output = worker.stdout.take().expect("its output");
    let printed = std::io::Read::read_exact(&mut output, &mut [0]);
    let mut reads = 0;
    let changed = worker_in(demo, |asked| {
        reads += u32::from(asked == pid);
        Some(reads.to_string())
    });
    let stood = worker_in(demo, |_| Some("7".to_owned()));
    let ended = worker_in(demo, |asked| {
        if asked == pid {
            let _ = worker.kill().and_then(|()| worker.wait());
        }
        Some("7".to_owned())
    });
    let _ = worker.kill();
    let _ = worker.wait();
    printed.expect("the shell's line");
    assert_eq!(changed, None, "a number of two starts named a worker");
    assert_eq!(stood, Some((pid, "7".to_owned())));
    assert_eq!(ended, None, "a process ended at the first read was named");
}

/// A number that names a process of another start is sent nothing; rejects a stop by number.
#[test]
fn a_number_that_names_a_process_of_another_start_is_sent_nothing() {
    let mut other = Command::new("sleep").arg("9").spawn().expect("sleep runs");
    signal_started(Pid::from_child(&other), "another start", Signal::KILL).expect("nothing sent");
    std::thread::sleep(Duration::from_millis(200));
    let ended = other.try_wait().ok().flatten();
    let _ = other.kill();
    assert_eq!(ended, None, "another process was signalled");
}

/// A made applier's look at its worker, as a child of this process: over this process's number with
/// another start it ends at status 1 and says so in `unsent`, and with the true start it goes on to
/// its signal, here a file. Rejects a look at the number alone, and one that refuses each start.
#[test]
fn a_made_applier_signals_no_process_of_its_workers_number_and_another_start() {
    let dir = TempDir::new();
    let script = format!("set -eu\n{}own_worker\n: >signal\n", effect::OWN_WORKER);
    let own = rustix::process::getpid();
    let start = start_of(own).expect("this process's start");
    let ends = [format!("{start}0"), start].map(|start| {
        dir.write("worker.pid", &format!("{} {start}\n", own.as_raw_nonzero()));
        let mut shell = Command::new("sh");
        let ended = shell.args(["-c", &script]).current_dir(dir.path()).status();
        let marks = ["unsent", "signal"].map(|name| fs::remove_file(dir.path().join(name)).is_ok());
        (ended.expect("sh runs").code(), marks)
    });
    assert_eq!(ends, [(Some(1), [true, false]), (Some(0), [false, true])]);
}

/// The one directory that the script made in its `TMPDIR`, the example's copy.
fn made_in(tmp: &Path) -> Option<PathBuf> {
    let entry = fs::read_dir(tmp)
        .expect("the script's TMPDIR")
        .flatten()
        .next();
    entry.map(|entry| entry.path())
}

/// The script's shell, which leads a process group of its own. It is left unreaped until its
/// group is signalled, so the group's id names its group and no later one, as the runner does;
/// dropping an unreaped one kills its group and reaps it, on every end of the case.
struct Leader(Option<Child>);

impl Leader {
    /// Whether the shell has ended, by a look that reaps nothing. A failed look counts as an
    /// end.
    fn has_ended(&self) -> bool {
        let Some(child) = self.0.as_ref() else {
            return true;
        };
        let flags = WaitIdOptions::EXITED | WaitIdOptions::NOWAIT | WaitIdOptions::NOHANG;
        waitid(WaitId::Pid(Pid::from_child(child)), flags).map_or(true, |found| found.is_some())
    }

    /// Kills the shell's group and reaps the shell.
    fn end(&mut self) -> Option<ExitStatus> {
        let mut child = self.0.take()?;
        let _ = kill_process_group(Pid::from_child(&child), Signal::KILL);
        child.wait().ok()
    }
}

impl Drop for Leader {
    fn drop(&mut self) {
        self.end();
    }
}

/// What the case does to a run of the script once the owner's instruction stands.
#[derive(Clone, Copy, PartialEq)]
enum Once {
    Nothing,
    /// Kills the script's worker.
    EndTheWorker,
    /// Sends the script's shell a TERM.
    Term,
}

/// Runs the script `script` by `sh` from `root`, a stand-in of the repository's top, with
/// `TMPDIR` at `tmp`, and returns its status and the example's copy that it made. The stand-in
/// is the top level of no repository, and `git` looks for none above it, wherever the caller's
/// `TMPDIR` stands; the script's environment holds no `FACTORY_RUNTIME_COMMIT` of the caller's.
/// The script
/// leads a process group of its own: one that has not ended after `limit` is killed with its
/// group and fails the case, and the group is killed behind every end. Once the script has
/// ended, a process that still works in the example's copy after [`STOPPED`] fails the case:
/// that rejects a script whose exit leaves its worker or `request` running.
async fn run_readme_script(
    root: &Path,
    script: &Path,
    tmp: PathBuf,
    limit: Duration,
    once: Once,
) -> (ExitStatus, PathBuf) {
    use std::os::unix::process::CommandExt;
    fs::create_dir(&tmp).expect("the script's TMPDIR");
    let log = tmp.with_extension("log");
    let output = fs::File::create(&log).expect("the script's log");
    let path = std::env::var("PATH").expect("a PATH");
    let child = Command::new("sh")
        .arg(script)
        .current_dir(root)
        .env("PATH", format!("{}:{path}", root.join("bin").display()))
        .env("TMPDIR", &tmp)
        .env(
            "GIT_CEILING_DIRECTORIES",
            root.parent().expect("a directory above it"),
        )
        .env_remove("FACTORY_RUNTIME_COMMIT")
        .stdin(Stdio::null())
        .stdout(output.try_clone().expect("share the log"))
        .stderr(output)
        .process_group(0)
        .spawn()
        .expect("sh runs");
    let shell = Pid::from_child(&child);
    let mut leader = Leader(Some(child));
    let started = Instant::now();
    let until = started + limit;
    let mut acted = once == Once::Nothing;
    while !leader.has_ended() {
        // A poll a hundred times as often as the script's own, so that the worker ends well
        // ahead of the update's end where the script answers at once. The shell took its traps
        // ahead of the instruction, and it stands unreaped, so its id names it.
        if !acted {
            let laid = made_in(&tmp)
                .filter(|demo| demo.join("assignments/ada/dashboard-update-1.md").exists());
            if let Some((worker, start)) = laid.and_then(|demo| worker_in(&demo, start_of)) {
                let _ = match once {
                    Once::Term => kill_process(shell, Signal::TERM),
                    _ => signal_started(worker, &start, Signal::KILL),
                };
                acted = true;
            }
        }
        if Instant::now() > until {
            leader.end();
            let said = fs::read_to_string(&log).unwrap_or_default();
            panic!("the README's script did not end within {limit:?}: {said}");
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let took = started.elapsed();
    let said = fs::read_to_string(&log).expect("read the script's log");
    let demo = made_in(&tmp).unwrap_or_else(|| panic!("the script made no copy: {said}"));
    // The shell stays unreaped, and its group unkilled, while the script's processes end.
    let stopped_by = Instant::now() + STOPPED;
    let mut left = working_in(&demo, start_of);
    while !left.is_empty() && Instant::now() < stopped_by {
        tokio::time::sleep(Duration::from_millis(10)).await;
        left = working_in(&demo, start_of);
    }
    let stopped = STOPPED - stopped_by.saturating_duration_since(Instant::now());
    let status = leader.end().expect("the shell's status");
    println!("the README's script ended with {status} in {took:.1?}, its processes {stopped:.1?} behind it: {said}");
    assert!(
        left.is_empty(),
        "the script's exit left {left:?} running: {said}"
    );
    assert!(acted, "the script ended ahead of the case's act: {said}");
    (status, demo)
}

/// The README's example script, run as its text stands but for its line that names the server
/// and the namespace. Its first run completes the example at status 0. A second run of the same
/// id ends at status 1, where `request` ends first, a rerun in the first run's namespace under
/// another id in the script's one line `id=` completes and leaves the tree's example as shipped,
/// a run in another namespace whose worker
/// the case ends behind the assignment ends above status 0, a run in a third that the case
/// sends a TERM behind the assignment ends at status 1, and a run in a fourth whose
/// worker ends at its start, ahead of the assignment, ends above status 0. Rejects a script
/// whose waits ask
/// for the worker and for `request` by one `kill -0`, which succeeds while one of them lives,
/// one that waits behind the answer for `request` alone, one whose first wait asks for
/// `request` alone, each of which fails a run at its [`SCRIPT_END`], one with no trap of
/// the signals, which a TERM ends by the signal, and one whose rerun takes its new id in a
/// tracked file of the tree or in more than the one line. The
/// first run and the rerun are bounded by the shipped request's deadline.
///
/// The script's line that gives the build its commit runs as written, in a tree with no
/// repository: the script's `cargo build` is given the variable exported and empty. Rejects a
/// script with no such line, one whose line stands behind its `cargo build` or exports another
/// variable, each of which gives the build no such variable, and one whose line ends the script
/// where `git` finds no repository.
///
/// The repository's top is a stand-in: the shipped example, the built binary at `target/debug`,
/// and a `cargo` on the `PATH` that builds nothing and writes down its first word and what the
/// variable held, since the binary under test is built, and rejects a script that asks it for
/// other than a `build --target-dir target`. In
/// the fifth run the stand-in's binary ends its `worker` at once and is the built binary in
/// every other command.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn the_readmes_script_completes_and_ends_where_either_of_its_processes_ends() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new();
    let root = &dir.path().canonicalize().expect("the stand-in's path");
    for sub in ["examples/dashboard-update", "target/debug", "bin"] {
        fs::create_dir_all(root.join(sub)).expect("a directory of the stand-in");
    }
    for name in ["request.json", "apply.sh", "verify.sh"] {
        let copy = root.join("examples/dashboard-update").join(name);
        fs::copy(example(name), copy).expect("copy the example");
    }
    let binary = root.join("target/debug/factory-runtime");
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_factory-runtime"), &binary).expect("the binary");
    let given = "#!/bin/sh\necho \"$1 ${FACTORY_RUNTIME_COMMIT-unset}\" >>\"$0.given\"\n\
                 [ \"$#:$*\" = '3:build --target-dir target' ] && exit\n\
                 echo \"cargo $*: asked for no build into ./target\" >&2\nexit 1\n";
    let cargo = dir.write("bin/cargo", given);
    let runs = |file: &Path| {
        fs::set_permissions(file, fs::Permissions::from_mode(0o755)).expect("its mode");
    };
    runs(&cargo);
    let mut scripts = Vec::new();
    for case in [
        "readme-script",
        "readme-script-worker-ended",
        "readme-script-term",
        "readme-script-worker-ended-first",
    ] {
        let namespace = support::namespace(case);
        support::client(&namespace).await;
        scripts.push(dir.write(&format!("{case}.sh"), &readme_script_in(&namespace)));
    }
    let run = |script, tmp: &str, limit, once| {
        run_readme_script(root, script, root.join(tmp), limit, once)
    };

    let request = Request::read(&example("request.json")).expect("the shipped request");
    let deadline = Duration::from_secs(request.deadline_seconds());
    let (first, demo) = run(&scripts[0], "tmp-1", deadline, Once::Nothing).await;
    assert_eq!(first.code(), Some(0), "the first run");
    let result = UpdateResult::read(&demo.join("result.json")).expect("the first run's result");
    assert_eq!(result.outcome, Outcome::Completed);
    let given = fs::read_to_string(cargo.with_extension("given")).expect("what cargo was given");
    assert_eq!(given, "build \n", "the script's build and its commit");

    let (second, _) = run(&scripts[0], "tmp-2", SCRIPT_END, Once::Nothing).await;
    assert_eq!(second.code(), Some(1), "the second run of the id");

    // The rerun the README names: another id in the script's one line, in the same namespace.
    let text = fs::read_to_string(&scripts[0]).expect("read the first script");
    let line = "\nid=dashboard-update-1\n";
    assert_eq!(text.matches(line).count(), 1, "the script's lines `id=`");
    let another = text.replace(line, "\nid=dashboard-update-2\n");
    let rerun = dir.write("readme-script-rerun.sh", &another);
    let (again, demo) = run(&rerun, "tmp-rerun", deadline, Once::Nothing).await;
    assert_eq!(again.code(), Some(0), "the rerun under another id");
    let result = UpdateResult::read(&demo.join("result.json")).expect("the rerun's result");
    assert_eq!(result.id, "dashboard-update-2");
    assert_eq!(result.outcome, Outcome::Completed);
    for name in ["request.json", "apply.sh", "verify.sh"] {
        let shipped = fs::read(example(name)).expect("the shipped example");
        let stands = fs::read(root.join("examples/dashboard-update").join(name)).expect("its copy");
        assert_eq!(stands, shipped, "the rerun changed the tree's {name}");
    }

    let (third, _) = run(&scripts[1], "tmp-3", SCRIPT_END, Once::EndTheWorker).await;
    let above_0 = third.code().is_some_and(|code| code > 0);
    assert!(above_0, "the run whose worker ended: {third}");

    let (fourth, _) = run(&scripts[2], "tmp-4", SCRIPT_END, Once::Term).await;
    assert_eq!(fourth.code(), Some(1), "the run that a TERM ended");

    // The stand-in's binary now ends its worker at once, while `request` waits for its reply.
    fs::rename(&binary, binary.with_extension("built")).expect("move the binary");
    let ends = "#!/bin/sh\n[ \"$1\" != worker ] || exit 1\nexec \"$0.built\" \"$@\"\n";
    runs(&dir.write("target/debug/factory-runtime", ends));
    let (fifth, _) = run(&scripts[3], "tmp-5", SCRIPT_END, Once::Nothing).await;
    let above_0 = fifth.code().is_some_and(|code| code > 0);
    assert!(above_0, "the run whose worker ended first: {fifth}");
}

/// A made applier: the shipped one, behind which the dashboard loses its read bits while the file
/// `no-read` stands beside the request, as where the verifier's party may not read the target for a
/// while.
const UNREADABLE_WHILE_MARKED: &str = "#!/bin/sh
sh \"$(dirname \"$0\")/apply.sh\" \"$@\" || exit
[ ! -e no-read ] || chmod a-r dashboard/dashboard.md
";

/// An outage of the verifier that outlasts its first three reads and ends inside the request's
/// deadline (issue 220): from the owner's answer on the shipped verifier may not read the target
/// that the shipped applier changed, and the operator gives the read back once four reads have
/// ended. The fifth finds the change, and the update ends `completed` with the request's line once
/// in the target, one application and one request id from the request to the result. The fourth read
/// opens 4 seconds behind the third one's end and the fifth 8 behind the fourth's, and no sooner.
/// Rejects reads that end by their count, whose reader sends a further request that changes the
/// target a second time, and a wait that does not grow.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_verifiers_outage_inside_the_deadline_leaves_the_change_once_on_one_request() {
    use std::os::unix::fs::PermissionsExt;
    let id = "unread-once";
    let applier = Some(UNREADABLE_WHILE_MARKED);
    let mut case = Case::without_worker(Some(&request(id, 20, 120)), applier).await;
    case.dir.write("no-read", "");
    case.start_worker();
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    let ended = |out: &serde_json::Value, count: usize| {
        let actions = out["actions"].as_array().into_iter().flatten();
        let reads = actions.filter(|a| a["kind"] == "verify" && a["outcome"] != "open");
        reads.count() == count
    };
    let reads = |out: &serde_json::Value| ended(out, 4) || out["state"] == "closed";
    record::read_out(&case, id, reads, until).await;
    // The operator's repair: the verifier's party reads the target again.
    let dashboard = case.path("dashboard/dashboard.md");
    fs::set_permissions(&dashboard, fs::Permissions::from_mode(0o644)).expect("give the read back");
    let status = request.wait(until).await;

    assert!(status.success(), "request ended with {status}");
    let outcome = format!(
        "request {id}: completed; result {}\n",
        case.path("result.json").display()
    );
    assert_eq!(case.out("request"), outcome);
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    let text = fs::read_to_string(case.path("result.json")).expect("read the result");
    assert!(text.contains("\"version\": 0,"), "{text}");
    let closed = record::read_out(&case, id, |out| out["state"] == "closed", until).await;
    let actions = closed["actions"].as_array().expect("the actions");
    let kinds: Vec<_> = actions.iter().map(|a| a["kind"].as_str()).collect();
    let reads = [Some("verify"); 5];
    assert_eq!(kinds, [&[Some("apply")], &reads[..]].concat(), "{closed}");
    let moment = |at: usize, field: &str| {
        let text = actions[at][field].as_str().expect("a moment");
        factory_runtime::update::parse_rfc3339(text).expect("a moment of the form")
    };
    for (read, seconds) in [(4, 4), (5, 8)] {
        let waited = moment(read, "started_at").duration_since(moment(read - 1, "ended_at"));
        let waited = waited.expect("a read behind the one before");
        let wait = Duration::from_secs(seconds);
        assert!(
            (wait..wait * 3 / 2).contains(&waited),
            "read {read} opened {waited:?} behind the end ahead of it: {closed}"
        );
    }
}
