//! The workload of `./bench.sh`: independent dashboard updates of the shipped example on the
//! stack that `./check.sh` starts, as `docs/PERFORMANCE.md` defines them.
//!
//! The program runs each run as a child process, `run`, and reads one line of JSON from it.
//! With `--base` and `--base-run` it runs the base arm's own `run` by turns with its own, and
//! compares the two arms; that line is all that passes between them.

mod drive;
mod record;
mod rules;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, SystemTime};

use serde_json::{json, Value};

use rules::{judge, spread, Reading, Worse};

const USAGE: &str = "usage: ./bench.sh [--against REVISION] [--scenario load|idle|recovery] \
[--rate PER_SECOND] [--seconds SECONDS] [--runs RUNS] [--example DIRECTORY]";

/// A scenario of the workload.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scenario {
    Load,
    Idle,
    Recovery,
}

impl Scenario {
    fn name(self) -> &'static str {
        match self {
            Scenario::Load => "load",
            Scenario::Idle => "idle",
            Scenario::Recovery => "recovery",
        }
    }
}

/// The program's options. `rate`, `seconds` and `example` stay unset where the caller gave none,
/// so each arm's `run` takes its own defaults.
struct Options {
    scenario: Scenario,
    rate: Option<f64>,
    seconds: Option<u64>,
    runs: usize,
    example: Option<PathBuf>,
    base: Option<String>,
    base_run: Option<PathBuf>,
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut options = Options {
        scenario: Scenario::Load,
        rate: None,
        seconds: None,
        runs: rules::RUNS,
        example: None,
        base: None,
        base_run: None,
    };
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        // cargo bench hands every bench target `--bench`.
        if flag == "--bench" {
            continue;
        }
        let value = args.next().ok_or_else(|| format!("{flag} takes a value"))?;
        let bad = || format!("{flag} takes a value of its form, not {value}");
        match flag.as_str() {
            "--scenario" => {
                options.scenario = match value.as_str() {
                    "load" => Scenario::Load,
                    "idle" => Scenario::Idle,
                    "recovery" => Scenario::Recovery,
                    _ => return Err(bad()),
                }
            }
            "--rate" => {
                let rate: f64 = value.parse().map_err(|_| bad())?;
                if !(rate.is_finite() && rate > 0.0) {
                    return Err(bad());
                }
                options.rate = Some(rate);
            }
            "--seconds" => {
                options.seconds = Some(value.parse().ok().filter(|s| *s > 0).ok_or_else(bad)?)
            }
            "--runs" => options.runs = value.parse().ok().filter(|r| *r > 0).ok_or_else(bad)?,
            "--example" => options.example = Some(PathBuf::from(value)),
            "--base" => options.base = Some(value.clone()),
            "--base-run" => options.base_run = Some(PathBuf::from(value)),
            _ => return Err(format!("{flag} is no option")),
        }
    }
    if options.scenario == Scenario::Idle && options.rate.is_some() {
        return Err("--rate does not apply to the idle scenario".into());
    }
    if options.base.is_some() != options.base_run.is_some() {
        return Err("--base and --base-run go together".into());
    }
    Ok(options)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (child, args) = match args.split_first() {
        Some((first, rest)) if first == "run" => (true, rest),
        _ => (false, &args[..]),
    };
    let options = match parse(args) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("workload: {message}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if child {
        run(&options)
    } else {
        report(&options)
    }
}

/// One run: its line of JSON on the output and status 0, or its fault and status 1.
fn run(options: &Options) -> ExitCode {
    let example = options
        .example
        .clone()
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/dashboard-update"));
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let namespace = format!("factory-runtime-bench-{}-{nanos}", std::process::id());
    let arrivals = |rate: f64, seconds: u64, answer_ms: u64| drive::Arrivals {
        count: rules::arrivals(rate, seconds),
        interval: rules::interval(rate),
        window: Duration::from_secs(seconds),
        answer: Duration::from_millis(answer_ms),
    };
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(e) => {
            eprintln!("workload: no runtime: {e}");
            return ExitCode::FAILURE;
        }
    };
    let ran = runtime.block_on(async {
        match options.scenario {
            Scenario::Load => {
                let rate = options.rate.unwrap_or(rules::LOAD_RATE);
                let seconds = options.seconds.unwrap_or(rules::LOAD_SECONDS);
                let parameters = json!({
                    "rate": rate, "seconds": seconds, "answer_ms": rules::LOAD_ANSWER_MS,
                    "late_ms": rules::LATE_MS, "grace_s": rules::GRACE_SECONDS,
                });
                let stack = drive::Stack::from_env()?;
                let arrivals = arrivals(rate, seconds, rules::LOAD_ANSWER_MS);
                drive::load(&namespace, &example, &arrivals, Some(&stack), parameters).await
            }
            Scenario::Idle => {
                let seconds = options.seconds.unwrap_or(rules::IDLE_SECONDS);
                let parameters = json!({ "seconds": seconds, "grace_s": rules::GRACE_SECONDS });
                let stack = drive::Stack::from_env()?;
                drive::idle(&namespace, &example, seconds, &stack, parameters).await
            }
            Scenario::Recovery => {
                let rate = options.rate.unwrap_or(rules::RECOVERY_RATE);
                let seconds = options.seconds.unwrap_or(rules::RECOVERY_SECONDS);
                let parameters = json!({
                    "rate": rate, "seconds": seconds, "answer_ms": rules::RECOVERY_ANSWER_MS,
                    "late_ms": rules::LATE_MS, "grace_s": rules::GRACE_SECONDS,
                });
                let arrivals = arrivals(rate, seconds, rules::RECOVERY_ANSWER_MS);
                drive::recovery(&namespace, &example, &arrivals, parameters).await
            }
        }
    });
    match ran {
        Ok(line) => {
            println!("{line}");
            ExitCode::SUCCESS
        }
        Err(fault) => {
            eprintln!("workload: {fault}");
            ExitCode::FAILURE
        }
    }
}

/// An arm of a comparison, or the one arm of a report.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Arm {
    Head,
    Base,
}

impl Arm {
    fn name(self) -> &'static str {
        match self {
            Arm::Head => "head",
            Arm::Base => "base",
        }
    }
}

/// Runs the arm's `run` once with the caller's options and reads its line, the last line of its
/// output.
fn run_arm(program: &Path, options: &Options) -> Option<Value> {
    let mut command = Command::new(program);
    command.args(["run", "--scenario", options.scenario.name()]);
    if let Some(rate) = options.rate {
        command.args(["--rate", &rate.to_string()]);
    }
    if let Some(seconds) = options.seconds {
        command.args(["--seconds", &seconds.to_string()]);
    }
    if let Some(example) = &options.example {
        command.arg("--example").arg(example);
    }
    let output = command
        .stdin(Stdio::null())
        .stderr(Stdio::inherit())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    serde_json::from_str(text.lines().rev().find(|line| !line.trim().is_empty())?).ok()
}

/// The figures a comparison judges, by their name's ending or whole name, with the worse side;
/// every other figure is printed and judged by none.
fn worse(name: &str) -> Option<Worse> {
    if name == "verified_per_second" {
        return Some(Worse::Smaller);
    }
    let greater = name.starts_with("queue_delay_")
        || name.starts_with("latency_")
        || name.starts_with("recovery_")
        || name.ends_with("_cpu_per_completion_ms")
        || name.ends_with("_idle_cpu_s")
        || name.ends_with("_peak_mib");
    greater.then_some(Worse::Greater)
}

/// Runs the runs, one by one on the one stack, and prints the report, or the comparison where a
/// base arm is given. A run with no line ends the command above status 0 with no figure.
fn report(options: &Options) -> ExitCode {
    let head = match std::env::current_exe() {
        Ok(program) => program,
        Err(e) => {
            eprintln!("workload: the program's own path does not read: {e}");
            return ExitCode::FAILURE;
        }
    };
    // The arm that goes first changes from pair to pair.
    let order: Vec<Arm> = match options.base_run {
        Some(_) => (0..options.runs)
            .flat_map(|pair| match pair % 2 {
                0 => [Arm::Head, Arm::Base],
                _ => [Arm::Base, Arm::Head],
            })
            .collect(),
        None => vec![Arm::Head; options.runs],
    };
    let mut lines: Vec<(Arm, Value)> = Vec::new();
    for (at, arm) in order.iter().enumerate() {
        eprintln!(
            "workload: run {} of {}, {}",
            at + 1,
            order.len(),
            arm.name()
        );
        let program = match arm {
            Arm::Head => head.as_path(),
            Arm::Base => options.base_run.as_deref().unwrap_or(&head),
        };
        let Some(line) = run_arm(program, options) else {
            eprintln!(
                "workload: run {} of {} ({}) gave no line; no figure is printed",
                at + 1,
                order.len(),
                arm.name()
            );
            return ExitCode::FAILURE;
        };
        lines.push((*arm, line));
    }
    let first = &lines[0].1;
    let same = |line: &Value| {
        ["workload", "scenario", "parameters"]
            .iter()
            .all(|key| line[key] == first[key])
    };
    if let Some((arm, differs)) = lines.iter().find(|(_, line)| !same(line)) {
        eprintln!(
            "workload: the arms' workloads differ ({} runs {} with {}, against {} with {}); \
             no figure is compared",
            arm.name(),
            differs["workload"],
            differs["parameters"],
            first["workload"],
            first["parameters"]
        );
        return ExitCode::FAILURE;
    }
    println!(
        "The workload {}, scenario {}, parameters {}.",
        first["workload"].as_str().unwrap_or(""),
        first["scenario"].as_str().unwrap_or(""),
        first["parameters"]
    );
    println!("{} on {}.", commits(options), host());
    let arms: Vec<Arm> = match options.base {
        Some(_) => {
            println!(
                "{} runs an arm by turns on one stack: the head first in the odd pairs, the base \
                 first in the even ones. A judged figure reads slower or faster where each arm \
                 has {} runs or more, the arms' ranges do not overlap and the medians differ by \
                 more than {} of the base arm's median; else inconclusive.",
                options.runs,
                rules::RUNS,
                rules::THRESHOLD
            );
            vec![Arm::Head, Arm::Base]
        }
        None => {
            println!(
                "{} runs one by one on one stack, in the order of their numbers.",
                options.runs
            );
            vec![Arm::Head]
        }
    };
    println!();
    let columns: Vec<String> = arms
        .iter()
        .map(|arm| {
            format!(
                "{:>32}",
                format!("{} least / median / greatest", arm.name())
            )
        })
        .collect();
    println!(
        "{:<34}{}{}",
        "figure",
        columns.join(""),
        if arms.len() > 1 { "  reading" } else { "" }
    );
    for (section, judged) in [("counts", false), ("figures", true)] {
        let Some(names) = first[section].as_object() else {
            continue;
        };
        for name in ordered(names.keys()) {
            let name = name.as_str();
            let values = |arm: Arm| -> Vec<f64> {
                lines
                    .iter()
                    .filter(|(of, _)| *of == arm)
                    .filter_map(|(_, line)| line[section][name].as_f64())
                    .collect()
            };
            let cells: Vec<String> = arms
                .iter()
                .map(|arm| match spread(&values(*arm)) {
                    Some(s) => format!(
                        "{:>32}",
                        format!(
                            "{} / {} / {}",
                            shown(s.least),
                            shown(s.median),
                            shown(s.greatest)
                        )
                    ),
                    None => format!("{:>32}", "no value"),
                })
                .collect();
            let reading = match (arms.len() > 1, judged.then(|| worse(name)).flatten()) {
                (false, _) => String::new(),
                (true, None) => "  not judged".into(),
                (true, Some(side)) => {
                    let reading: Reading = judge(
                        &values(Arm::Head),
                        &values(Arm::Base),
                        side,
                        rules::THRESHOLD,
                    );
                    format!("  {}", reading.name())
                }
            };
            println!("{name:<34}{}{reading}", cells.join(""));
        }
    }
    ExitCode::SUCCESS
}

/// A figure with three significant places at most behind the point.
fn shown(value: f64) -> String {
    match value.abs() {
        _ if value.fract() == 0.0 => format!("{value:.0}"),
        v if v >= 100.0 => format!("{value:.0}"),
        v if v >= 10.0 => format!("{value:.1}"),
        _ => format!("{value:.3}"),
    }
}

/// The commit the head's harness stands on, with whether its tree is clean, and the base's.
fn commits(options: &Options) -> String {
    let dir = env!("CARGO_MANIFEST_DIR");
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
    };
    let head = match (
        git(&["rev-parse", "HEAD"]),
        git(&["status", "--porcelain", "--untracked-files=no"]),
    ) {
        (Some(commit), Some(changes)) if changes.is_empty() => format!("commit {commit}, clean"),
        (Some(commit), Some(_)) => format!("commit {commit} with changes to its tracked files"),
        _ => "an unknown commit".into(),
    };
    match &options.base {
        Some(base) => format!("The head at {head}; the base at commit {base}"),
        None => format!("The harness at {head}"),
    }
}

/// The host's shape: its architecture, its cores and its memory.
fn host() -> String {
    let cores = std::thread::available_parallelism().map_or(0, |n| n.get());
    let kib: u64 = std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| {
            let line = text
                .lines()
                .find(|line| line.starts_with("MemTotal:"))?
                .to_owned();
            line.split_whitespace().nth(1)?.parse().ok()
        })
        .unwrap_or(0);
    format!(
        "a host of {}, {cores} cores and {:.0} GiB of memory",
        std::env::consts::ARCH,
        kib as f64 / (1024.0 * 1024.0)
    )
}

/// The names of a line's counts or figures in the report's order: the counts of the updates,
/// the delays, the rate and the recovery times, then each group's readings; any other after.
fn ordered<'a>(names: impl Iterator<Item = &'a String>) -> Vec<&'a String> {
    let mut order: Vec<String> = [
        "started",
        "completed",
        "failed",
        "timed_out",
        "open_at_kill",
        "queue_delay_median_ms",
        "queue_delay_p95_ms",
        "latency_median_ms",
        "latency_p95_ms",
        "verified_per_second",
        "recovery_first_task_s",
        "recovery_last_result_s",
    ]
    .map(String::from)
    .to_vec();
    for group in drive::GROUPS {
        for reading in ["cpu_ms", "cpu_per_completion_ms", "idle_cpu_s", "peak_mib"] {
            order.push(format!("{group}_{reading}"));
        }
    }
    let mut names: Vec<&String> = names.collect();
    names.sort_by_key(|name| {
        order
            .iter()
            .position(|known| known == *name)
            .unwrap_or(order.len())
    });
    names
}
