//! Each dashboard update test runs the built binary's subcommands as child processes on the
//! stack that `./check.sh` starts, on its own copy of the
//! shipped example in a temporary directory and with its own request id. Every expectation comes
//! from the dashboard target, the result file, the instruction files and the workflow's state as
//! the client reads it.
//!
//! Each case registers a namespace of its own and hands it to its `worker`, `request` and
//! `answer` in `TEMPORAL_NAMESPACE`, or to its own client where a case starts the workflow
//! itself, so a case is alone on the one task queue and the cases run
//! side by side. Each wait of a case ends at the latest moment its expectation allows, counted
//! from the request's start by the request's own deadlines; the cases set no time bound of their
//! own, and the made delays are case 5's, ahead of its worker's start, the second that case 9's
//! applier takes, in which the signal reaches its worker, and the two seconds that each load
//! case gives its read-out's query to reach the server ahead of its worker's start.
//! The outage's case of
//! `stack/outage.rs` is the one that runs alone, in a step of its own behind the others, since it
//! stops for 18 seconds the cluster they share and a case beside it would fail by that outage.

mod common;
mod support;

#[path = "stack/address.rs"]
mod address;
#[path = "stack/driver.rs"]
mod driver;
#[path = "stack/effect.rs"]
mod effect;
#[path = "stack/load.rs"]
mod load;
#[path = "stack/outage.rs"]
mod outage;
#[path = "stack/power.rs"]
mod power;
#[path = "stack/record.rs"]
mod record;
#[path = "stack/refusal.rs"]
mod refusal;
#[path = "stack/transfer.rs"]
mod transfer;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant, SystemTime};

use common::{example, TempDir};
use factory_runtime::update::{Effect, Outcome, Request, RequestFile, Stage, UpdateResult};
use factory_runtime::workflow::{Activities, DashboardUpdate, TASK_QUEUE};
use rustix::process::{kill_process, Pid, Signal};
use temporalio_client::errors::WorkflowInteractionError;
use temporalio_client::{
    Client, WorkflowDescribeOptions, WorkflowExecutionStatus, WorkflowFetchHistoryOptions,
    WorkflowStartOptions,
};
use temporalio_common::protos::temporal::api::enums::v1::EventType;
use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;
use temporalio_common::protos::temporal::api::history::v1::HistoryEvent;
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
    fn start(name: &str, dir: &Path, namespace: &str, args: &[&str]) -> Process {
        let log = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join(format!("{name}.log")))
            .expect("open a log");
        let child = Command::new(env!("CARGO_BIN_EXE_factory-runtime"))
            .current_dir(dir)
            .env("TEMPORAL_NAMESPACE", namespace)
            .args(args)
            .stdin(Stdio::null())
            .stdout(log.try_clone().expect("share the log"))
            .stderr(log)
            .spawn()
            .unwrap_or_else(|e| panic!("start {name}: {e}"));
        Process {
            name: name.to_owned(),
            child,
        }
    }

    /// Sends the process SIGTERM, the signal a supervisor stops it by.
    fn terminate(&self) {
        kill_process(Pid::from_child(&self.child), Signal::TERM)
            .unwrap_or_else(|e| panic!("signal {}: {e}", self.name));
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
        }
    }

    /// The worker runs in the case's directory, where the scripts' relative paths resolve.
    fn start_worker(&mut self) {
        let apply = format!("sh {}", self.applier);
        let args = ["worker", "--apply", &apply, "--verify", "sh verify.sh"];
        self.worker = Some(self.start("worker", &args));
    }

    fn start(&self, name: &str, args: &[&str]) -> Process {
        Process::start(name, self.dir.path(), &self.namespace, args)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// Starts `request` on the case's request file, and returns it with the moment of its start.
    fn request(&self) -> (Process, Instant, SystemTime) {
        let file = self.path("request.json");
        let file = file.to_str().expect("a UTF-8 path");
        let started = (Instant::now(), SystemTime::now());
        let process = self.start("request", &["request", file]);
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
            .start_workflow(DashboardUpdate::run, file.clone(), options)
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
        let handle = self.client.get_workflow_handle::<DashboardUpdate>(id);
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
            .get_workflow_handle::<DashboardUpdate>(id)
            .describe(WorkflowDescribeOptions::default())
            .await
            .expect("describe the workflow")
            .status()
    }

    /// The workflow's start as the server reports it, once the server has accepted the request;
    /// the case fails where it has not accepted it at `until`.
    async fn accepted(&self, id: &str, until: Instant) -> SystemTime {
        let handle = self.client.get_workflow_handle::<DashboardUpdate>(id);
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
    /// Prints the processes' logs where the case fails, ahead of the worker's end.
    fn drop(&mut self) {
        if std::thread::panicking() {
            let Ok(entries) = fs::read_dir(self.dir.path()) else {
                return;
            };
            for path in entries.filter_map(|entry| Some(entry.ok()?.path())) {
                if path.extension().is_some_and(|extension| extension == "log") {
                    let log = fs::read_to_string(&path).unwrap_or_default();
                    eprintln!("--- {}\n{log}", path.file_name().unwrap().display());
                }
            }
        }
    }
}

/// The line the change adds to the target for the request `id`.
fn line(id: &str) -> String {
    format!("- {CHANGE} (request {id})")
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

    assert!(case.answer(id, "ada", until).await.success());
    let status = request.wait(until).await;

    assert!(status.success(), "request ended with {status}");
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
    assert!(
        !case.answer(id, "ada", until).await.success(),
        "an answer to the closed update was taken"
    );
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
    // The verifier fails each of its three attempts, and the result names the last one's file.
    let evidence = case.path("runs/unchanged-target/verify/attempt-3/evidence.md");
    assert_eq!(result.evidence.as_deref(), Some(evidence.as_path()));
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Completed);
}

const FAILING_APPLIER: &str = "#!/bin/sh
echo started >> applications.log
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
    let said = fs::read_to_string(case.path("request.log")).expect("read what request printed");
    let line = format!("request {id}: failed at application, effect absent; result ");
    assert!(said.starts_with(&line), "{said}");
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
}

const TALKING_APPLIER: &str = "#!/bin/sh
echo a-marker-of-the-appliers-output >&2
exit 3
";

/// What a failing applier prints stays in its attempt's directory (issue #81): the marker stands
/// in each attempt's `output.log`, each of the applier's three failures in the update's history
/// is the exit status with that attempt's log's path, and each read behind it the verifier's
/// status with its own log's path, written out by hand here, and no event of the history holds
/// the marker. The history is read as its events' debug text, which shows each string of an event
/// whole and a payload's bytes in base64. Rejects an activity whose message carries the last
/// lines of its command's output.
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
    for (log, _) in &logs {
        let printed = fs::read_to_string(log).expect("read the attempt's log");
        assert_eq!(printed, "a-marker-of-the-appliers-output\n");
    }
    let events = case
        .client
        .get_workflow_handle::<DashboardUpdate>(id)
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
    let history = format!("{events:?}");
    assert!(
        !history.contains("a-marker"),
        "the history holds the marker"
    );
}

/// Case 4, neither the owner nor the successor answers: the update fails at its assignment,
/// with its result written no earlier than the request's deadline and earlier than the duty's
/// deadline added to it. Rejects a handoff that sets the request's deadline again.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn no_answer_fails_the_assignment_at_the_original_deadline() {
    let id = "nobody-answers";
    let case = Case::new(Some(&request(id, 4, 6)), None).await;
    let (duty, deadline) = case.deadlines();
    let (mut request, started, started_at) = case.request();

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
    let written = case.written();
    assert!(
        written >= started_at + deadline,
        "written ahead of the deadline"
    );
    assert!(
        written < started_at + deadline + duty,
        "written as late as a deadline set again"
    );
    assert_eq!(
        case.assignments(),
        ["ada/nobody-answers.md", "lin/nobody-answers.md"]
    );
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Completed);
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
    let (mut request, started, started_at) = case.request();
    let until = started + deadline;

    case.accepted(id, until).await;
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
    let written = case.written();
    assert!(
        written >= started_at + deadline,
        "written ahead of the deadline"
    );
    assert!(
        written < started_at + deadline + duty,
        "written as late as a deadline counted from the first workflow task"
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

/// A made applier: it records its start, takes a second, and then applies as the shipped applier
/// does.
const SLOW_APPLIER: &str = "#!/bin/sh
echo started >> applications.log
sleep 1
exec sh apply.sh \"$1\" \"$2\"
";

/// Case 9, a worker stopped over an open application: SIGTERM reaches the worker while its
/// applier runs. The worker ends at status 0 behind the application, with the target changed, and
/// a second worker carries the update to `completed` on the one application. Rejects a worker
/// that ends at the signal, which loses the application's outcome: the update then fails at
/// `application` behind a target that the applier, left running, has changed.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_stopped_over_an_open_application_ends_behind_it_and_the_update_completes() {
    let id = "stopped-worker";
    let mut case = Case::new(Some(&request(id, 20, 120)), Some(SLOW_APPLIER)).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.wait_for("assignments/ada/stopped-worker.md", until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    case.wait_for("applications.log", until).await;
    assert_eq!(
        case.dashboard(),
        DASHBOARD,
        "the application ended ahead of the signal"
    );
    let mut worker = case.worker.take().expect("the case's worker");
    worker.terminate();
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
}

/// A refused request file fails the update ahead of every activity: a client of the case's own
/// starts the workflow with a carried form whose text names a result with the result writer's
/// staging prefix, while the `request.json` on disk is valid; an answer in the owner's name ends
/// at status 0 and waits with it, and the worker starts last. The update fails inside the
/// request's deadline with the reader's message, which names the field `result`, with no activity
/// scheduled, no file of the runtime laid and the dashboard unchanged. Rejects a workflow that
/// hands the file on unread, one that reads the file on disk, and one that fails with another
/// message than the reader's.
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
        .get_workflow_handle::<DashboardUpdate>(id)
        .fetch_history(WorkflowFetchHistoryOptions::default())
        .into_events()
        .await
        .expect("read the workflow's history");
    let failure = events
        .iter()
        .find_map(|event| match &event.attributes {
            Some(Attributes::WorkflowExecutionFailedEventAttributes(failed)) => {
                Some(failed.failure.as_ref()?.message.clone())
            }
            _ => None,
        })
        .expect("the history holds the failure");
    assert!(failure.contains(&format!("field `{field}`")), "{failure}");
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
/// a worker of its namespace: `request` ends at status 1 with the reader's refusal alone, which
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
    let file = case.dir.write("request.json", &text);
    let (mut request, started, _) = case.request();
    let status = request.wait(started + deadline).await;

    assert_eq!(status.code(), Some(1), "request ended with {status}");
    let log = fs::read_to_string(case.path("request.log")).expect("read the request's log");
    let refusal = format!(
        "factory-runtime: {}: field `text`: expected at most {TEXT_BOUND} bytes, found {}\n",
        file.display(),
        TEXT_BOUND + 1
    );
    assert_eq!(log, refusal);
    let described = case
        .client
        .get_workflow_handle::<DashboardUpdate>(id)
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
/// result, each read-out holding the request's text as filed, `request` gets its reply at status
/// 0, and the target holds the change once. Rejects a bound at which the reply's input or the
/// record's read-out is larger than one payload, and a read-out that carries another text.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_quote_dense_request_at_the_texts_bound_gets_its_reply() {
    let id = "text-at-bound";
    let short = request(id, 20, 120);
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
    };
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    let (held, out) = case.record(id, "held.json", until).await;
    assert!(held.success(), "record ended with {held} while held");
    carries(out, "while held");
    assert!(case.answer(id, "ada", until).await.success());
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("ada"));
    let (closed, out) = case.record(id, "closed.json", until).await;
    assert!(closed.success(), "record ended with {closed} once closed");
    carries(out, "once closed");
    let marker = format!(" (request {id})");
    let board = case.dashboard();
    let lines = board.lines().filter(|line| line.ends_with(&marker)).count();
    assert_eq!(lines, 1, "the target holds the change other than once");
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
