//! The rules of the workload: its values, the send schedule, how an update ended, nearest rank,
//! the spread over runs, the figures a comparison judges and the comparison of two arms. No
//! function here reads a file or a clock, and `tests/workload.rs` holds each rule to values
//! worked by hand.

use std::time::{Duration, SystemTime};

use factory_runtime::update::Outcome;
use serde_json::{Map, Value};

/// The workload's identifier, carried by every run's line. Change it where the workload that
/// `docs/PERFORMANCE.md` defines changes; the example's own bytes are told by the digest beside it.
pub const WORKLOAD: &str = "dashboard-update-3";

/// The reference workload (working values): the arrival rate a second and the arrival window.
pub const LOAD_RATE: f64 = 1.0;
pub const LOAD_SECONDS: u64 = 60;
/// The scripted owner's answer behind its instruction's appearance, in the load scenario and in
/// the warm updates of the load and the idle scenarios.
pub const LOAD_ANSWER_MS: u64 = 100;
/// The runs of a report, and the fewest runs an arm that a comparison judges.
pub const RUNS: usize = 5;
/// A start that the server accepts later than this behind its moment makes the run invalid.
pub const LATE_MS: u64 = 100;
/// A result that appears later than this behind its request's deadline, counted from the
/// request's acceptance, makes the run invalid.
pub const GRACE_SECONDS: u64 = 60;
/// The idle scenario's window, counted from its instruction's appearance.
pub const IDLE_SECONDS: u64 = 60;
/// The recovery scenario: arrivals a second, their window and the owner's answer.
pub const RECOVERY_RATE: f64 = 8.0;
pub const RECOVERY_SECONDS: u64 = 10;
pub const RECOVERY_ANSWER_MS: u64 = 1_000;
/// The threshold of a comparison, as a share of the base arm's median.
pub const THRESHOLD: f64 = 0.1;
/// How far the wall clock may run apart from the monotonic clock between two readings of the
/// two, one behind the other, before a run is invalid.
pub const CLOCK_MS: u64 = 5;

/// How far apart on the monotonic clock the two readings of the clocks on either side of the
/// recovery's kill may stand, as `drive::clocks` holds its own pair. A worker completes no workflow
/// task that soon behind the kill, and an activity is scheduled only where one completes, so the
/// audit over the two readings counts no activity that the next worker's work schedules.
pub const KILL_MS: u64 = 1;

/// The most time that the first reading of the CPU time of a meter's window takes, and the most
/// that the reading which closes the window returns behind its end: the lead that the definitions
/// give the start of the readings.
pub const METER_MS: u64 = 50;

/// The files' tick, the most that the result of an update open at the recovery's kill may appear
/// ahead of the kill, past which the run is refused: two ticks of a kernel of 100 ticks a second, the
/// slowest that Linux offers on arm64 and amd64. A file's change time is the kernel's coarse clock,
/// which moves at a tick by whole ticks alone, so what is left over of a tick adds to the time since
/// the last one, and the change time stands under two ticks ahead of the clock itself.
pub const TICK_MS: u64 = 20;

/// The groups whose CPU time and memory a run reads, in the order of every reading.
pub const GROUPS: [&str; 3] = ["worker", "server", "database"];

/// The number of arrivals of a window: the moments of the schedule, by [`send_at`] at the
/// [`interval`] of `rate`, that stand ahead of the window's end, in whole nanoseconds.
pub fn arrivals(rate: f64, seconds: u64) -> u64 {
    let window = u128::from(seconds) * 1_000_000_000;
    let count = window.div_ceil(interval(rate).as_nanos());
    u64::try_from(count).unwrap_or(u64::MAX)
}

/// The interval between two arrivals at `rate` a second, which is above 0: 1/rate seconds, rounded
/// up to the whole nanosecond. The quotient is rounded to a float ahead of its ceiling, so one just
/// above a whole number can reach it as that number; the product of the two, rounded once, tells,
/// at each interval under 2^53 nanoseconds.
pub fn interval(rate: f64) -> Duration {
    let nanos = (1e9 / rate).ceil();
    let short = nanos.mul_add(rate, -1e9) < 0.0;
    Duration::from_nanos((nanos as u64).saturating_add(u64::from(short)))
}

/// The moment of the `k`-th send, the first being 0, counted from the run's start.
pub fn send_at(k: u64, interval: Duration) -> Duration {
    interval * u32::try_from(k).unwrap_or(u32::MAX)
}

/// Whether a start accepted `accepted` behind the run's start, scheduled `scheduled` behind it, is
/// later than the bound.
pub fn late(scheduled: Duration, accepted: Duration, bound: Duration) -> bool {
    accepted.saturating_sub(scheduled) > bound
}

/// The first late start of a run, by its place in the schedule, with how far its acceptance stands
/// behind its moment: `accepted` holds the moment the server accepted each start, behind the run's
/// start, the k-th at its place.
pub fn first_late(
    accepted: &[Duration],
    interval: Duration,
    bound: Duration,
) -> Option<(usize, Duration)> {
    let found = (0u64..)
        .zip(accepted)
        .position(|(k, at)| late(send_at(k, interval), *at, bound))?;
    Some((found, accepted[found] - send_at(found as u64, interval)))
}

/// How far the wall clock ran apart from the monotonic clock between two readings of both: its
/// advance from `wall_from` to `wall_to` against the monotonic clock's `monotonic`, either way, a
/// wall clock that went back counted with the whole of its way back.
pub fn drift(monotonic: Duration, wall_from: SystemTime, wall_to: SystemTime) -> Duration {
    match wall_to.duration_since(wall_from) {
        Ok(wall) => wall.abs_diff(monotonic),
        Err(back) => back.duration() + monotonic,
    }
}

/// How an update ended, as a report counts it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Completed,
    Failed,
    TimedOut,
}

/// A `failed` result that appeared at or behind its request's deadline, counted from the
/// request's acceptance, is `timed out`; every other `failed` one is `failed`.
pub fn ended(
    outcome: Outcome,
    appeared: SystemTime,
    accepted: SystemTime,
    deadline: Duration,
) -> Ended {
    match outcome {
        Outcome::Completed => Ended::Completed,
        Outcome::Failed(_) if appeared >= accepted + deadline => Ended::TimedOut,
        Outcome::Failed(_) => Ended::Failed,
    }
}

/// Whether a result that appeared at `appeared` came within the grace behind its request's
/// deadline `deadline`, counted from the request's acceptance `accepted`: at the grace's end
/// itself it did.
pub fn in_grace(appeared: SystemTime, accepted: SystemTime, deadline: Duration) -> bool {
    appeared <= accepted + deadline + Duration::from_secs(GRACE_SECONDS)
}

/// The value of nearest rank `percent` of `values`: the ⌈percent·n/100⌉-th smallest, and the
/// smallest at percent 0.
pub fn nearest_rank(values: &[f64], percent: usize) -> Option<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let rank = (percent * sorted.len()).div_ceil(100).max(1);
    sorted.get(rank - 1).copied()
}

/// The least, the median by nearest rank and the greatest of a figure over runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spread {
    pub least: f64,
    pub median: f64,
    pub greatest: f64,
}

pub fn spread(values: &[f64]) -> Option<Spread> {
    Some(Spread {
        least: nearest_rank(values, 0)?,
        median: nearest_rank(values, 50)?,
        greatest: nearest_rank(values, 100)?,
    })
}

/// Which side of a figure is the worse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Worse {
    Greater,
    Smaller,
}

/// The counts that every run's line holds.
const COUNTS: [&str; 4] = ["started", "completed", "failed", "timed_out"];

/// Every count and figure a run's line can hold, in the report's order, each with the side a
/// comparison judges the worse; the counts and the groups' CPU time over the arrivals are
/// printed and judged by none, and those of [`HELD_TO_SHIPPED`] by none over a caller's example.
pub fn names() -> Vec<(String, Option<Worse>)> {
    let counts = COUNTS.into_iter().chain(["open_at_kill"]);
    let mut names: Vec<(String, Option<Worse>)> =
        counts.map(|name| (name.to_string(), None)).collect();
    let greater = [
        "queue_delay_median_ms",
        "queue_delay_p95_ms",
        "latency_median_ms",
        "latency_p95_ms",
    ];
    names.extend(greater.map(|name| (name.to_string(), Some(Worse::Greater))));
    names.push(("verified_per_second".into(), Some(Worse::Smaller)));
    for name in ["recovery_first_task_s", "recovery_last_result_s"] {
        names.push((name.into(), Some(Worse::Greater)));
    }
    for group in GROUPS {
        names.push((format!("{group}_cpu_ms"), None));
        // The worker's time stands with its two parts beside it.
        let parts: &[&str] = match group {
            "worker" => &["worker", "worker_own", "worker_commands"],
            _ => &[group],
        };
        for of in parts {
            names.push((format!("{of}_cpu_per_completion_ms"), Some(Worse::Greater)));
        }
        for reading in ["idle_cpu_s", "peak_mib"] {
            names.push((format!("{group}_{reading}"), Some(Worse::Greater)));
        }
    }
    names
}

/// The side a comparison judges the worse of the figure `name`; none for a count, for the CPU
/// time over the arrivals and for a name the table does not hold.
pub fn worse(name: &str) -> Option<Worse> {
    names()
        .into_iter()
        .find(|(known, _)| known == name)
        .and_then(|(_, side)| side)
}

/// The object `key` of a run's line, or that it holds none.
fn object<'a>(line: &'a Value, key: &str) -> Result<&'a Map<String, Value>, String> {
    let held = line[key].as_object();
    held.ok_or_else(|| format!("its {key} are no object"))
}

/// Holds what `line` names its run's workload by to its form, or says where it leaves it: the
/// workload's identifier and the scenario are text and the parameters an object. What else a line
/// holds is its identifier's to say, so it is read behind [`one_workload`].
pub fn named(line: &Value) -> Result<(), String> {
    for key in ["workload", "scenario"] {
        if !line[key].is_string() {
            return Err(format!("its {key} is no text"));
        }
    }
    object(line, "parameters").map(drop)
}

/// The digest of the example that the run of `line` ran on, or that it states none: 64 lower-case
/// hex digits.
pub fn example(line: &Value) -> Result<&str, String> {
    let hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
    let digest = line["example"].as_str();
    let digest = digest.filter(|text| text.len() == 64 && text.bytes().all(hex));
    digest.ok_or_else(|| "it states no digest of its example".into())
}

/// Holds the counts and the figures of `line` to the form of a run's line, or says where they leave
/// it: each count is a whole number of 0 or more, the four that every line holds among them; each
/// figure is empty or a number of 0 or more, finite as every number the parser takes; and the
/// counts and the figures have the names of the command's first line, `first`, so every run holds
/// each row's name, with a value or an empty one.
pub fn whole(line: &Value, first: Option<&Value>) -> Result<(), String> {
    let object = |key: &str| object(line, key);
    let (counts, figures) = (object("counts")?, object("figures")?);
    if let Some(name) = COUNTS.iter().find(|name| !counts.contains_key(**name)) {
        return Err(format!("it lacks the count {name}"));
    }
    if let Some((name, value)) = counts.iter().find(|(_, value)| !value.is_u64()) {
        return Err(format!(
            "its count {name} is {value}, no whole number of 0 or more"
        ));
    }
    let read = |value: &Value| match value.as_f64() {
        Some(number) => number >= 0.0,
        None => value.is_null(),
    };
    if let Some((name, value)) = figures.iter().find(|(_, value)| !read(value)) {
        return Err(format!(
            "its figure {name} is {value}, no number of 0 or more"
        ));
    }
    for (section, held) in [("counts", counts), ("figures", figures)] {
        let Some(due) = first.and_then(|first| first[section].as_object()) else {
            continue;
        };
        let mut names = due.keys().chain(held.keys());
        if let Some(name) = names.find(|name| due.contains_key(*name) != held.contains_key(*name)) {
            return Err(format!(
                "its {section} are not the first line's: one of the two lacks {name}"
            ));
        }
    }
    Ok(())
}

/// Whether two runs' lines both hold a value at each place of `places`, the same in both.
fn equal(one: &Value, other: &Value, places: &[&str]) -> bool {
    (places.iter()).all(|at| match (one.pointer(at), other.pointer(at)) {
        (Some(one), Some(other)) => !one.is_null() && one == other,
        _ => false,
    })
}

/// Whether two runs' lines name one workload: each holds its identifier, its scenario and its
/// parameters, and the three are equal.
pub fn one_workload(one: &Value, other: &Value) -> bool {
    equal(one, other, &["/workload", "/scenario", "/parameters"])
}

/// Whether two runs' lines may be compared: they name one workload, by [`one_workload`], and hold
/// one count of started updates. Two revisions whose rules of the schedule differ can start another
/// count at one rate, which the workload's three names do not tell.
pub fn comparable(one: &Value, other: &Value) -> bool {
    one_workload(one, other) && equal(one, other, &["/counts/started"])
}

/// The reading of one judged figure of a comparison.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    Slower,
    Faster,
    Inconclusive,
}

impl Reading {
    pub fn name(self) -> &'static str {
        match self {
            Reading::Slower => "slower",
            Reading::Faster => "faster",
            Reading::Inconclusive => "inconclusive",
        }
    }
}

/// Reads `slower` or `faster` where each arm has at least [`RUNS`] runs, the arms' ranges do not
/// overlap and their medians differ by more than [`THRESHOLD`] of the base arm's median and a
/// billionth of the greater median, by the side the head's median stands on; else `inconclusive`.
pub fn judge(head: &[f64], base: &[f64], worse: Worse) -> Reading {
    if head.len() < RUNS || base.len() < RUNS {
        return Reading::Inconclusive;
    }
    let (Some(h), Some(b)) = (spread(head), spread(base)) else {
        return Reading::Inconclusive;
    };
    let overlap = h.least <= b.greatest && b.least <= h.greatest;
    // A difference within the rounding of the figures' own arithmetic of the threshold stands
    // at it: medians a tenth apart, as 0.33 against 0.3 or 1.1 against 1, differ in floating
    // point by a hair more than a tenth of the base's median, which the definitions read as no
    // more than it. A billionth of the greater median holds that rounding with room.
    let margin = 1e-9 * h.median.abs().max(b.median.abs());
    let within = (h.median - b.median).abs() <= THRESHOLD * b.median.abs() + margin;
    if overlap || within {
        return Reading::Inconclusive;
    }
    match (worse, h.median > b.median) {
        (Worse::Greater, true) | (Worse::Smaller, false) => Reading::Slower,
        _ => Reading::Faster,
    }
}

/// [`judge`] over every run of both arms where each holds a value of the figure; else
/// `inconclusive`, since the runs that hold none would leave a set they chose to be judged.
pub fn judge_runs(head: &[Option<f64>], base: &[Option<f64>], worse: Worse) -> Reading {
    let all = |runs: &[Option<f64>]| runs.iter().copied().collect::<Option<Vec<f64>>>();
    match (all(head), all(base)) {
        (Some(head), Some(base)) => judge(&head, &base, worse),
        _ => Reading::Inconclusive,
    }
}

/// The figures that a comparison judges only where each arm ran the shipped example. The kernel puts
/// the time of a child whose parent ignores the signal of its end into no record, so both read low
/// over a caller's applier or verifier that starts its programs so; the shipped scripts start none so.
pub const HELD_TO_SHIPPED: [&str; 2] = [
    "worker_cpu_per_completion_ms",
    "worker_commands_cpu_per_completion_ms",
];

/// The figures that read `inconclusive` where [`open_differs`]: a latest result among more
/// updates open at the kill comes later by a recovery no slower.
pub const HELD_TO_OPEN: [&str; 2] = ["recovery_first_task_s", "recovery_last_result_s"];

/// Whether the arms' medians by nearest rank of the count `open_at_kill`, `head` and `base` each
/// its arm's runs that hold it, differ.
pub fn open_differs(head: &[f64], base: &[f64]) -> bool {
    nearest_rank(head, 50) != nearest_rank(base, 50)
}
