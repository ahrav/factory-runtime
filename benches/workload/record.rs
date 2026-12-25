//! The line of one run: the files' oracle first, then the counts and the figures. A run whose
//! files fail the oracle, or that the driver found invalid, gets a [`Fault`] and no figure.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use factory_runtime::update::{Outcome, UpdateResult};
use serde_json::{json, Map, Value};

use crate::rules::{
    ended, first_late, in_grace, nearest_rank, Ended, GRACE_SECONDS, GROUPS, LATE_MS, TICK_MS,
    WORKLOAD,
};

/// Why a run has no figures: the update it names, where one is to blame, and what is wrong.
#[derive(Debug, PartialEq, Eq)]
pub struct Fault(pub String);

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The times of one update on the server's clock, read from its workflow's history.
#[derive(Clone, Debug, PartialEq)]
pub struct Times {
    /// The accepted request: the workflow's start event.
    pub accepted: SystemTime,
    /// Every workflow task started, in order.
    pub tasks: Vec<SystemTime>,
    /// The starts of the workflow tasks that a worker completed, those a `WorkflowTaskCompleted`
    /// event names, in order: a task the server handed to a poll that no worker answers, as the
    /// killed worker's last, times out and is left out.
    pub completed_tasks: Vec<SystemTime>,
    /// The completion of the reply, the activity that writes the result file.
    pub replied: Option<SystemTime>,
}

/// One update of a run: its id, its result file and its target file, each by the path that
/// [`in_place`] reads, the line its change adds, its request's deadline, its times, and the moment
/// its result appeared at its name, which the runtime links into place: the file's change time,
/// read behind the run's wait.
#[derive(Clone, Debug)]
pub struct Update {
    pub id: String,
    pub result: PathBuf,
    pub target: PathBuf,
    pub line: String,
    pub deadline: Duration,
    pub times: Option<Times>,
    pub appeared: Option<SystemTime>,
}

/// The arrival window of a run.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub start: SystemTime,
    pub end: SystemTime,
}

/// A scenario, with what it adds to the line.
#[derive(Clone, Debug)]
pub enum Kind {
    /// The arrival window; its figures are the delays, the verified completions a second and
    /// the groups' CPU time for each completed update.
    Load(Window),
    /// The idle window; its figures are the driver's alone.
    Idle,
    /// The arrival window, the worker's kill and the updates open at it, by their index in the
    /// run's updates.
    Recovery {
        window: Window,
        kill: SystemTime,
        open: Vec<usize>,
    },
}

impl Kind {
    /// The scenario's name, as the line and the command's `--scenario` spell it.
    pub fn name(&self) -> &'static str {
        match self {
            Kind::Load(_) => "load",
            Kind::Idle => "idle",
            Kind::Recovery { .. } => "recovery",
        }
    }
}

/// A run as the driver saw it. `example` is the digest of the copy of the example that its worker
/// ran on, by `drive::example_digest`. `figures` holds those the driver read itself: in `load` each
/// group's CPU time from 50 ms ahead of the first arrival to the run's sight of the last result,
/// `<group>_cpu_ms`, which the line divides by the completed updates, and its peak memory; and
/// [`WORKER_OWN_CPU_MS`], which the line states for each completed update alone.
pub struct Run {
    pub example: String,
    pub parameters: Value,
    pub kind: Kind,
    pub updates: Vec<Update>,
    pub figures: Map<String, Value>,
}

/// The name under which `load` hands the line the part of `worker_cpu_ms` that the worker process
/// itself took; the rest is its commands'.
pub const WORKER_OWN_CPU_MS: &str = "worker_own_cpu_ms";

/// An update's times as the line reads them, its reply recorded, with its result's appearance.
struct Read<'a> {
    accepted: SystemTime,
    first_task: SystemTime,
    replied: SystemTime,
    appeared: SystemTime,
    completed_tasks: &'a [SystemTime],
}

/// The metadata of the entry at the name `path` itself, no link followed: an error of another kind
/// than "not found" where the entry is no regular file, and "not found" only where none stands.
pub fn plain(path: &Path) -> io::Result<fs::Metadata> {
    let metadata = fs::symlink_metadata(path)?;
    match metadata.is_file() {
        true => Ok(metadata),
        false => Err(io::Error::other("it is no regular file")),
    }
}

/// Holds the directory `dir` of an update's files to the place that the run named. A run names its
/// own directory as it resolved at its making, and each directory below it is new behind that, so
/// where `dir` resolves to another place now, a link took the place of one of them: an error that
/// names it and that place.
pub fn unmoved(dir: &Path) -> io::Result<()> {
    let now = fs::canonicalize(dir)?;
    if now != dir {
        let (dir, now) = (dir.display(), now.display());
        return Err(io::Error::other(format!(
            "its directory {dir} resolves to {now}"
        )));
    }
    Ok(())
}

/// The metadata of the file of an update at `path`, by [`plain`], in the directory that the run
/// named, by [`unmoved`]: an error where a link took that directory's place, also where the file it
/// leads to is a regular one.
pub fn in_place(path: &Path) -> io::Result<fs::Metadata> {
    unmoved(path.parent().unwrap_or(path))?;
    plain(path)
}

/// The fault of an update whose history gives no times, by `drive::times`.
pub fn untimed(id: &str) -> Fault {
    Fault(format!(
        "update {id}: its history gives no times: its acceptance, a workflow task or its reply's \
         completion has none"
    ))
}

/// How each update ended, by the files, each read only where the entry at its name is itself a
/// regular file in the directory that the run named, by [`in_place`]: every update started has its
/// one result, naming its request, and every `completed` one has its line exactly once in its
/// target. A failed or timed-out update's target is asked nothing.
pub fn oracle(updates: &[Update]) -> Result<Vec<Outcome>, Fault> {
    updates
        .iter()
        .map(|update| {
            let fault = |what: String| Fault(format!("update {}: {what}", update.id));
            let path = &update.result;
            let unread = |e: String| fault(format!("its result does not read: {e}"));
            in_place(path).map_err(|e| match e.kind() {
                io::ErrorKind::NotFound => fault("no result".into()),
                _ => unread(e.to_string()),
            })?;
            let result = UpdateResult::read(path).map_err(|e| unread(e.to_string()))?;
            if result.id != update.id {
                return Err(fault(format!("its result names {}", result.id)));
            }
            if result.outcome == Outcome::Completed {
                let path = update.target.display();
                let text = in_place(&update.target)
                    .and_then(|_| fs::read_to_string(&update.target))
                    .map_err(|e| fault(format!("its target does not read at {path}: {e}")))?;
                let held = text.lines().filter(|line| *line == update.line).count();
                if held != 1 {
                    return Err(fault(format!(
                        "completed with the line `{}` {held} times in {path}, where once is due; \
                         the harness lays that file and reads there the line that the example's \
                         applier adds",
                        update.line
                    )));
                }
            }
            Ok(result.outcome)
        })
        .collect()
}

/// The seconds from `earlier` to `later` of `what`; a fault where `later` stands ahead,
/// which no run's own course gives, so that a pair the clocks reversed is no figure of 0.
fn seconds(later: SystemTime, earlier: SystemTime, what: &str) -> Result<f64, Fault> {
    let elapsed = later.duration_since(earlier);
    let reversed = |_| Fault(format!("{what}: its times stand reversed"));
    Ok(elapsed.map_err(reversed)?.as_secs_f64())
}

/// Refuses a run of arrivals whose k-th update the server accepted more than the bound behind
/// the k-th moment of its schedule, `interval` apart from the arrival window's start `start`. The
/// run's delays count from the acceptance, so a start held back on its way, ahead of the
/// client's call or inside the client, is as late as one sent late.
pub fn accepted_late(
    updates: &[Update],
    start: SystemTime,
    interval: Duration,
) -> Result<(), Fault> {
    let bound = Duration::from_millis(LATE_MS);
    let mut accepted = Vec::new();
    for update in updates {
        let times = update.times.as_ref();
        let at = times.ok_or_else(|| untimed(&update.id))?.accepted;
        accepted.push(at.duration_since(start).unwrap_or_default());
    }
    match first_late(&accepted, interval, bound) {
        Some((k, by)) => Err(Fault(format!(
            "update {}: accepted {} ms behind its moment, past the bound of {} ms; the run is \
             invalid",
            updates[k].id,
            by.as_millis(),
            bound.as_millis()
        ))),
        None => Ok(()),
    }
}

/// The run's line of JSON, or the fault that leaves it with no figure. Each update's result must
/// appear at or behind its acceptance and at or ahead of its reply's completion, and its first
/// workflow task start between the two, as one clock records them; else the times are no update's.
pub fn line(run: &Run) -> Result<String, Fault> {
    let outcomes = oracle(&run.updates)?;
    let mut read = Vec::new();
    for update in &run.updates {
        let id = &update.id;
        let t = update.times.as_ref().ok_or_else(|| untimed(id))?;
        let found = t.tasks.first().zip(t.replied).map(|(first, replied)| Read {
            accepted: t.accepted,
            first_task: *first,
            replied,
            appeared: SystemTime::UNIX_EPOCH,
            completed_tasks: &t.completed_tasks,
        });
        let no_reply = || Fault(format!("update {id}: no reply in its history"));
        let mut found = found.ok_or_else(no_reply)?;
        let unread = || Fault(format!("update {id}: its result's time does not read"));
        found.appeared = update.appeared.ok_or_else(unread)?;
        if found.appeared < found.accepted || found.appeared > found.replied {
            return Err(Fault(format!(
                "update {id}: its result appeared outside its history, ahead of its acceptance \
                 or behind its reply"
            )));
        }
        if found.first_task < found.accepted || found.first_task > found.replied {
            return Err(Fault(format!("update {id}: its times stand reversed")));
        }
        if !in_grace(found.appeared, found.accepted, update.deadline) {
            return Err(Fault(format!(
                "update {id}: its result appeared past the grace of {GRACE_SECONDS} seconds \
                 behind its deadline, counted from its acceptance; the run is invalid"
            )));
        }
        read.push(found);
    }
    let ends: Vec<Ended> = outcomes
        .iter()
        .zip(&run.updates)
        .zip(&read)
        .map(|((outcome, update), t)| ended(*outcome, t.appeared, t.accepted, update.deadline))
        .collect();
    let count = |kind| ends.iter().filter(|e| **e == kind).count();
    let completed = count(Ended::Completed);
    let mut counts = json!({
        "started": run.updates.len(),
        "completed": completed,
        "failed": count(Ended::Failed),
        "timed_out": count(Ended::TimedOut),
    });
    let mut figures = run.figures.clone();
    // The completed updates whose result appeared inside the window, over its length.
    let verified = |window: &Window| -> Result<Value, Fault> {
        let inside = (outcomes.iter().zip(&read)).filter(|(outcome, t)| {
            **outcome == Outcome::Completed
                && t.appeared >= window.start
                && t.appeared <= window.end
        });
        let length = seconds(window.end, window.start, "the window")?;
        Ok(json!(inside.count() as f64 / length))
    };
    let ids = || {
        run.updates
            .iter()
            .map(|update| format!("update {}", update.id))
    };
    match &run.kind {
        Kind::Load(window) => {
            let queue = (read.iter().zip(ids()))
                .map(|(t, id)| seconds(t.first_task, t.accepted, &id))
                .collect::<Result<Vec<f64>, Fault>>()?;
            let latency = (read.iter().zip(ids()))
                .map(|(t, id)| seconds(t.replied, t.accepted, &id))
                .collect::<Result<Vec<f64>, Fault>>()?;
            for (name, values) in [("queue_delay", &queue), ("latency", &latency)] {
                for (rank, label) in [(50, "median"), (95, "p95")] {
                    let value = nearest_rank(values, rank).map(|seconds| seconds * 1e3);
                    figures.insert(format!("{name}_{label}_ms"), json!(value));
                }
            }
            figures.insert("verified_per_second".into(), verified(window)?);
            let cpu = |name: &str| run.figures.get(name).and_then(Value::as_f64);
            let own = cpu(WORKER_OWN_CPU_MS);
            let commands = cpu("worker_cpu_ms").zip(own).map(|(all, own)| all - own);
            figures.remove(WORKER_OWN_CPU_MS);
            let groups = GROUPS.map(|group| (group, cpu(&format!("{group}_cpu_ms"))));
            let parts = [("worker_own", own), ("worker_commands", commands)];
            for (of, cpu) in groups.into_iter().chain(parts) {
                if let Some(cpu) = cpu {
                    let each = (completed > 0).then(|| cpu / completed as f64);
                    figures.insert(format!("{of}_cpu_per_completion_ms"), json!(each));
                }
            }
        }
        Kind::Idle => {}
        Kind::Recovery { window, kill, open } => {
            if open.is_empty() {
                return Err(Fault("no update stood open at the kill".into()));
            }
            for &at in open {
                let id = &run.updates[at].id;
                if outcomes[at] != Outcome::Completed {
                    let fault = format!("update {id}: open at the kill, it did not end completed");
                    return Err(Fault(fault));
                }
                // A result that appeared ahead of the kill is of no update open at it. The kill is
                // the later of its two readings of the clock itself, and the result is read on the
                // files' coarse one, so one of the kill's own moment can stand under two ticks ahead.
                if read[at].appeared + Duration::from_millis(TICK_MS) < *kill {
                    let fault =
                        format!("update {id}: open at the kill, its result appeared ahead of it");
                    return Err(Fault(fault));
                }
            }
            // The first task behind the kill that a worker completed is one of an update open
            // at it, which only the next worker can take: its signal goes once that worker runs.
            // A task stamped behind the kill can be the killed worker's, handed to its poll in
            // the moment ahead of the poll's drop, and timed out; it counts for no recovery.
            let first = open
                .iter()
                .flat_map(|&at| read[at].completed_tasks.iter().copied())
                .filter(|task| task > kill)
                .min()
                .ok_or_else(|| {
                    Fault("no workflow task started behind the kill was completed".into())
                })?;
            let last = open.iter().map(|&at| read[at].appeared);
            let last = last.fold(*kill, SystemTime::max);
            figures.insert("verified_per_second".into(), verified(window)?);
            let first = seconds(first, *kill, "the recovery")?;
            figures.insert("recovery_first_task_s".into(), json!(first));
            let last = seconds(last, *kill, "the recovery")?;
            figures.insert("recovery_last_result_s".into(), json!(last));
            counts["open_at_kill"] = json!(open.len());
        }
    }
    let line = json!({
        "workload": WORKLOAD,
        "scenario": run.kind.name(),
        "parameters": run.parameters,
        "example": run.example,
        "counts": counts,
        "figures": figures,
    });
    Ok(line.to_string())
}
