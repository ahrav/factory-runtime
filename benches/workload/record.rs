//! The line of one run: the files' oracle first, then the counts and the figures. A run whose
//! files fail the oracle, or that the driver found invalid, gets a [`Fault`] and no figure.

use std::fmt;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use factory_runtime::update::{Outcome, UpdateResult};
use serde_json::{json, Map, Value};

use crate::rules::{ended, nearest_rank, Ended, WORKLOAD};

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
    /// The completion of the reply, the activity that writes the result file.
    pub replied: Option<SystemTime>,
}

/// One update of a run: its id, its result file, its target file, the line its change adds, its
/// request's deadline and its times.
#[derive(Clone, Debug)]
pub struct Update {
    pub id: String,
    pub result: PathBuf,
    pub target: PathBuf,
    pub line: String,
    pub deadline: Duration,
    pub times: Option<Times>,
}

/// A scenario, with what it adds to the line.
#[derive(Clone, Debug)]
pub enum Kind {
    /// The arrival window; its figures are the delays and the verified completions a second.
    Load { start: SystemTime, end: SystemTime },
    /// The idle window; its figures are the driver's alone.
    Idle,
    /// The worker's kill and the updates open at it, by their index in the run's updates.
    Recovery { kill: SystemTime, open: Vec<usize> },
}

impl Kind {
    /// The scenario's name, as the line and the command's `--scenario` spell it.
    pub fn name(&self) -> &'static str {
        match self {
            Kind::Load { .. } => "load",
            Kind::Idle => "idle",
            Kind::Recovery { .. } => "recovery",
        }
    }
}

/// A run as the driver saw it. `figures` holds those the driver read itself, such as the CPU
/// time and the peak memory of each group; `cpu_ms` names the groups' CPU time from the first
/// arrival to the last result, which the line divides by the completed updates.
pub struct Run {
    pub parameters: Value,
    pub kind: Kind,
    pub updates: Vec<Update>,
    pub figures: Map<String, Value>,
    pub cpu_ms: Vec<(&'static str, f64)>,
}

/// How each update ended, by the files, with its result's time: every update started has its
/// one result, naming its request, and every `completed` one has its line exactly once in its
/// target. A failed or timed-out update's target is asked nothing.
pub fn oracle(updates: &[Update]) -> Result<Vec<(Outcome, SystemTime)>, Fault> {
    updates
        .iter()
        .map(|update| {
            let fault = |what: String| Fault(format!("update {}: {what}", update.id));
            let path = &update.result;
            let result = match UpdateResult::read(path) {
                Ok(result) => result,
                Err(_) if !path.exists() => return Err(fault("no result".into())),
                Err(e) => return Err(fault(format!("its result does not read: {e}"))),
            };
            if result.id != update.id {
                return Err(fault(format!("its result names {}", result.id)));
            }
            let written = fs::metadata(path)
                .and_then(|metadata| metadata.modified())
                .map_err(|e| fault(format!("its result's time does not read: {e}")))?;
            if result.outcome == Outcome::Completed {
                let text = fs::read_to_string(&update.target)
                    .map_err(|e| fault(format!("its target does not read: {e}")))?;
                let held = text.lines().filter(|line| *line == update.line).count();
                if held != 1 {
                    return Err(fault(format!(
                        "completed with its line {held} times in its target, where once is due"
                    )));
                }
            }
            Ok((result.outcome, written))
        })
        .collect()
}

/// The run's line of JSON, or the fault that leaves it with no figure.
pub fn line(run: &Run) -> Result<String, Fault> {
    let outcomes = oracle(&run.updates)?;
    // Each update's acceptance, its first workflow task and its reply's completion.
    let mut times = Vec::new();
    for update in &run.updates {
        let found = update.times.as_ref().and_then(|t| {
            let replied = t.replied?;
            Some((t.accepted, t.tasks.first().copied()?, replied, &t.tasks))
        });
        let no_reply = || Fault(format!("update {}: no reply in its history", update.id));
        times.push(found.ok_or_else(no_reply)?);
    }
    let ends: Vec<Ended> = outcomes
        .iter()
        .zip(&run.updates)
        .zip(&times)
        .map(|(((outcome, written), update), t)| ended(*outcome, *written, t.0, update.deadline))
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
    let since = |later: SystemTime, earlier: SystemTime| {
        later
            .duration_since(earlier)
            .unwrap_or_default()
            .as_secs_f64()
    };
    match &run.kind {
        Kind::Load { start, end } => {
            let queue: Vec<f64> = times.iter().map(|t| since(t.1, t.0) * 1e3).collect();
            let latency: Vec<f64> = times.iter().map(|t| since(t.2, t.0) * 1e3).collect();
            for (name, values) in [("queue_delay", &queue), ("latency", &latency)] {
                for (rank, label) in [(50, "median"), (95, "p95")] {
                    let value = nearest_rank(values, rank).map_or(Value::Null, Value::from);
                    figures.insert(format!("{name}_{label}_ms"), value);
                }
            }
            let verified = outcomes
                .iter()
                .filter(|(outcome, written)| {
                    *outcome == Outcome::Completed && written >= start && written <= end
                })
                .count();
            let per_second = verified as f64 / since(*end, *start);
            figures.insert("verified_per_second".into(), json!(per_second));
            for (group, cpu) in &run.cpu_ms {
                let each = (completed > 0).then(|| cpu / completed as f64);
                figures.insert(format!("{group}_cpu_per_completion_ms"), json!(each));
            }
        }
        Kind::Idle => {}
        Kind::Recovery { kill, open } => {
            if open.is_empty() {
                return Err(Fault("no update stood open at the kill".into()));
            }
            for &at in open {
                if outcomes[at].0 != Outcome::Completed {
                    let id = &run.updates[at].id;
                    let fault = format!("update {id}: open at the kill, it did not end completed");
                    return Err(Fault(fault));
                }
            }
            let first = times
                .iter()
                .flat_map(|t| t.3.iter().copied())
                .filter(|task| task > kill)
                .min()
                .ok_or_else(|| Fault("no workflow task started behind the kill".into()))?;
            let last = open.iter().map(|&at| outcomes[at].1).max().unwrap_or(*kill);
            figures.insert("recovery_first_task_s".into(), json!(since(first, *kill)));
            figures.insert("recovery_last_result_s".into(), json!(since(last, *kill)));
            counts["open_at_kill"] = json!(open.len());
        }
    }
    let line = json!({
        "workload": WORKLOAD,
        "scenario": run.kind.name(),
        "parameters": run.parameters,
        "counts": counts,
        "figures": figures,
    });
    Ok(line.to_string())
}
