//! The workload of `./bench.sh`: independent dashboard updates of the shipped example on the
//! stack that `./check.sh` starts, as `docs/PERFORMANCE.md` defines them.
//!
//! The program runs each run as a child process, `run`, and reads one line of JSON from it.
//! With `--base` and `--base-run` it runs the base arm's own `run` by turns with its own, and
//! compares the two arms; that line is all that passes between them.
//!
//! `tests/workload.rs` shares this file by `#[path]`, so the program's parts are public to it.

pub mod drive;
pub mod meter;
pub mod record;
pub mod rules;

use std::ffi::OsString;
use std::fmt::Write as _;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, SystemTime};

use serde_json::{json, Value};

use record::Fault;
use rules::{comparable, judge_runs, spread, worse, Reading};

pub const USAGE: &str = "usage: ./bench.sh [--against REVISION] [--scenario load|idle|recovery] \
[--rate PER_SECOND] [--seconds SECONDS] [--runs RUNS] [--example DIRECTORY] [--examples-differ]";

/// What the build compiled the harness with, by the names under which cargo hands the program that
/// it starts the same two: the tree, and the worker's program.
const BUILT: [(&str, &str); 2] = [
    ("CARGO_MANIFEST_DIR", env!("CARGO_MANIFEST_DIR")),
    (
        "CARGO_BIN_EXE_factory-runtime",
        env!("CARGO_BIN_EXE_factory-runtime"),
    ),
];

/// The shipped example of the tree that the harness was built in.
const SHIPPED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/dashboard-update");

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
/// so each arm's `run` takes its own defaults. `examples_differ` is the report's own: no arm's `run`
/// is handed it, since an earlier harness's ends on a word it does not know.
pub struct Options {
    scenario: Scenario,
    rate: Option<f64>,
    seconds: Option<u64>,
    runs: usize,
    example: Option<PathBuf>,
    examples_differ: bool,
    base: Option<String>,
    base_run: Option<PathBuf>,
}

pub fn parse(args: &[String]) -> Result<Options, String> {
    let mut options = Options {
        scenario: Scenario::Load,
        rate: None,
        seconds: None,
        runs: rules::RUNS,
        example: None,
        examples_differ: false,
        base: None,
        base_run: None,
    };
    // cargo bench hands every bench target `--bench` behind the caller's words, where an option
    // that stands last with no value would take it as its own.
    let args = match args.split_last() {
        Some((last, rest)) if last == "--bench" => rest,
        _ => args,
    };
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        if flag == "--examples-differ" {
            options.examples_differ = true;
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
                let rate = value
                    .parse()
                    .ok()
                    .filter(|r: &f64| r.is_finite() && *r > 0.0);
                options.rate = Some(rate.ok_or_else(bad)?);
            }
            "--seconds" => {
                options.seconds = Some(value.parse().ok().filter(|s| *s > 0).ok_or_else(bad)?)
            }
            "--runs" => options.runs = value.parse().ok().filter(|r| *r > 0).ok_or_else(bad)?,
            "--example" => options.example = Some(PathBuf::from(value)),
            "--base" if options.base.is_none() => options.base = Some(value.clone()),
            "--base-run" if options.base_run.is_none() => {
                options.base_run = Some(PathBuf::from(value))
            }
            "--base" | "--base-run" => return Err(format!("{flag} stands twice")),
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

/// The arguments `args` as text, or the refusal of one that is no UTF-8.
pub fn words(args: impl Iterator<Item = OsString>) -> Result<Vec<String>, String> {
    let refused = |_| "an argument is no UTF-8".to_owned();
    args.map(|arg| arg.into_string().map_err(refused)).collect()
}

fn main() -> ExitCode {
    let read = words(std::env::args_os().skip(1)).and_then(|args| match args.split_first() {
        Some((first, rest)) if first == "run" => Ok((true, parse(rest)?)),
        _ => Ok((false, parse(&args)?)),
    });
    let (child, options) = match read {
        Ok(read) => read,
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

/// The arrivals of `rate` a second over `seconds`, each answered `answer_ms` behind its
/// instruction. The schedule accepts intervals of at least 1 nanosecond and less than 2^53
/// nanoseconds (about 104 days) and counts up to `u32::MAX`.
fn arrivals(rate: f64, seconds: u64, answer_ms: u64) -> Result<drive::Arrivals, Fault> {
    let count = rules::arrivals(rate, seconds);
    if !(1.0..(1_u64 << 53) as f64).contains(&(1e9 / rate)) || count > u64::from(u32::MAX) {
        return Err(Fault(format!(
            "{rate} a second over {seconds} seconds is no schedule the run can hold"
        )));
    }
    Ok(drive::Arrivals {
        count,
        interval: rules::interval(rate),
        window: Duration::from_secs(seconds),
        answer: Duration::from_millis(answer_ms),
    })
}

/// What a run does with the caller's options: its scenario's arrivals, none in `idle`, its window
/// in seconds and the parameters its line names. A value the caller gave none of is the
/// scenario's default.
pub fn plan(options: &Options) -> Result<(Option<drive::Arrivals>, u64, Value), Fault> {
    let grace = rules::GRACE_SECONDS;
    let (rate, seconds, answer) = match options.scenario {
        Scenario::Load => (rules::LOAD_RATE, rules::LOAD_SECONDS, rules::LOAD_ANSWER_MS),
        Scenario::Recovery => (
            rules::RECOVERY_RATE,
            rules::RECOVERY_SECONDS,
            rules::RECOVERY_ANSWER_MS,
        ),
        Scenario::Idle => {
            let seconds = options.seconds.unwrap_or(rules::IDLE_SECONDS);
            let parameters = json!({ "seconds": seconds, "grace_s": grace });
            return Ok((None, seconds, parameters));
        }
    };
    let rate = options.rate.unwrap_or(rate);
    let seconds = options.seconds.unwrap_or(seconds);
    let parameters = json!({
        "rate": rate, "seconds": seconds, "answer_ms": answer,
        "late_ms": rules::LATE_MS, "grace_s": grace,
    });
    Ok((Some(arrivals(rate, seconds, answer)?), seconds, parameters))
}

/// One run in a namespace of its own: its line of JSON on the output and status 0, or its
/// fault and status 1.
fn run(options: &Options) -> ExitCode {
    let example = options.example.clone().unwrap_or(SHIPPED.into());
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let namespace = format!("factory-runtime-bench-{}-{nanos}", std::process::id());
    let ran = async {
        let (arrivals, seconds, parameters) = plan(options)?;
        match (options.scenario, arrivals) {
            (Scenario::Load, Some(arrivals)) => {
                let stack = meter::Stack::from_env()?;
                drive::load(&namespace, &example, &arrivals, Some(&stack), parameters).await
            }
            (Scenario::Recovery, Some(arrivals)) => {
                drive::recovery(&namespace, &example, &arrivals, parameters).await
            }
            _ => {
                let stack = meter::Stack::from_env()?;
                drive::idle(&namespace, &example, seconds, &stack, parameters).await
            }
        }
    };
    let ran = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime.block_on(ran),
        Err(e) => Err(Fault(format!("no runtime: {e}"))),
    };
    // A script that outlived its worker and could not be stopped leaves the run with no figure.
    let ran = ran.and_then(|line| drive::survivor().map_or(Ok(line), |why| Err(Fault(why))));
    match ran {
        Ok(line) => {
            println!("{line}");
            ExitCode::SUCCESS
        }
        Err(fault) => {
            eprintln!("workload: {fault}");
            if let Some(why) = drive::survivor().filter(|why| *why != fault.0) {
                eprintln!("workload: {why}");
            }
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

/// Runs the arm's program `run` once with the caller's options, and reads the last line of its
/// output as JSON, or gives why there is none.
fn run_arm(program: &Path, options: &Options) -> Result<Value, String> {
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
        .output();
    let output = output.map_err(|e| format!("it did not start: {e}"))?;
    if !output.status.success() {
        return Err(format!("it ended, {}", output.status));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let last = text
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("");
    serde_json::from_str(last).map_err(|e| no_line(e.to_string()))
}

/// That a run's last line is no line of a run, for the reason `why`.
fn no_line(why: String) -> String {
    format!("its last line is no line of a run: {why}")
}

/// Refuses a harness that runs in another tree than the one it was built in, or with another
/// worker's program: `run` holds what cargo names at the run for each of [`BUILT`], and one that it
/// does not name is the build's. Two names of one directory or file are one place.
fn built_here(run: &[Option<OsString>; 2]) -> Result<(), String> {
    let place = |path: &Path| std::fs::metadata(path).map(|at| (at.dev(), at.ino())).ok();
    for ((name, built), run) in BUILT.iter().zip(run) {
        let Some(run) = run.as_deref().map(Path::new) else {
            continue;
        };
        let built = Path::new(built);
        if run != built && (place(run).is_none() || place(run) != place(built)) {
            return Err(format!(
                "the harness was built with {name} at {} and runs with it at {}; build it anew in \
                 the tree it runs in, behind a `cargo clean` there; no run is started",
                built.display(),
                run.display()
            ));
        }
    }
    Ok(())
}

/// Prints the report of the program's own runs, or the comparison where a base arm is given;
/// where [`reported`] gives none, it prints why and no figure, and ends the command above status 0.
fn report(options: &Options) -> ExitCode {
    let run = BUILT.map(|(name, _)| std::env::var_os(name));
    let reported = std::env::current_exe()
        .map_err(|e| format!("the program's own path does not read: {e}"))
        .and_then(|head| reported(&head, &run, options));
    match reported {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("workload: {why}");
            ExitCode::FAILURE
        }
    }
}

/// Runs the runs one by one on the one stack, the head arm's by the program `head`, and gives
/// the report's text, or the comparison's where a base arm is given. A harness that
/// [`built_here`] refuses starts no run. A run with no line leaves no text, and so do two arms whose
/// workloads differ, an arm whose runs ran on two examples, and two arms that ran on two unless the
/// options say that they differ; no run starts behind the line that shows it. A line is held to the
/// first by what names its workload ahead of anything else it holds, which is that workload's to
/// say, and by its example ahead of its counts and figures. The report says whether the arms ran the
/// tree's own example, whose digest is read ahead of the first run where the options name another
/// directory.
pub fn reported(
    head: &Path,
    run: &[Option<OsString>; 2],
    options: &Options,
) -> Result<String, String> {
    built_here(run)?;
    let arms = 1 + usize::from(options.base_run.is_some());
    let of = (options.runs.checked_mul(arms))
        .ok_or_else(|| format!("{} runs an arm are past the command's count", options.runs))?;
    // With no `--example` each arm runs the shipped example of its own tree. A caller's is a copy of
    // the shipped one only by its digest.
    let shipped = match &options.example {
        Some(_) => Some(
            drive::example_digest(Path::new(SHIPPED))
                .map_err(|e| format!("the shipped example was not read: {e}; no run is started"))?,
        ),
        None => None,
    };
    let mut lines: Vec<(Arm, Value)> = Vec::new();
    for at in 0..of {
        // The arm that goes first changes from pair to pair.
        let (arm, program) = match &options.base_run {
            Some(base) if matches!(at % 4, 1 | 2) => (Arm::Base, base.as_path()),
            _ => (Arm::Head, head),
        };
        let (number, name) = (at + 1, arm.name());
        eprintln!("workload: run {number} of {of}, {name}");
        let first = lines.first().map(|(_, line)| line);
        let none = |why: String| {
            format!("run {number} of {of} ({name}) gave no line: {why}; no figure is printed")
        };
        let line = run_arm(program, options).map_err(none)?;
        rules::named(&line).map_err(|why| none(no_line(why)))?;
        if let Some(first) = first.filter(|first| !rules::one_workload(&line, first)) {
            return Err(workloads_differ(arm, &line, first));
        }
        let example = rules::example(&line).map_err(|why| none(no_line(why)))?;
        // Every run copies the one directory that `--example` names, so there two digests are its
        // change under the command; with none they are the trees' own.
        let changed = |earlier: usize, read: &str| {
            let dir = options.example.as_ref()?.display();
            Some(format!(
                "the example's directory {dir} changed under the command: run {} read {read}, run \
                 {number} read {example}; no figure is printed; leave the directory as it is while \
                 the command runs",
                earlier + 1
            ))
        };
        let of_arm = lines.iter().position(|(of, _)| *of == arm);
        let earlier = of_arm.map(|at| (at, digest(&lines[at].1)));
        if let Some((at, earlier)) = earlier.filter(|(_, earlier)| *earlier != example) {
            return Err(changed(at, earlier).unwrap_or_else(|| {
                format!(
                    "the runs of one arm ran on two examples ({name}: {earlier}, then {example}); \
                     no figure is printed"
                )
            }));
        }
        // The first line is the head's, and each arm's own digests are equal by here.
        let head = first.map(digest).filter(|head| *head != example);
        if let Some(head) = head.filter(|_| !options.examples_differ) {
            return Err(changed(0, head).unwrap_or_else(|| {
                format!(
                    "the arms ran two examples (head: {head}, base: {example}); no figure is \
                     compared; --examples-differ compares them"
                )
            }));
        }
        rules::whole(&line, first).map_err(|why| none(no_line(why)))?;
        if let Some(first) = first.filter(|first| !comparable(&line, first)) {
            return Err(workloads_differ(arm, &line, first));
        }
        lines.push((arm, line));
    }
    let first = &lines[0].1;
    let mut text = format!(
        "The workload {}, scenario {}, parameters {}.\n",
        first["workload"].as_str().unwrap_or(""),
        first["scenario"].as_str().unwrap_or(""),
        first["parameters"]
    );
    let _ = writeln!(text, "{}, on {}.", commits(options), host());
    let base = lines.iter().find(|(arm, _)| *arm == Arm::Base);
    // The shipped example's digest where a run ran on another, which only `--example` can name.
    let other = shipped.filter(|shipped| lines.iter().any(|(_, line)| digest(line) != shipped));
    let head = digest(first);
    let whose = match &other {
        None => "the tree's examples/dashboard-update.".to_owned(),
        Some(tree) => format!(
            "a directory of the caller's; the tree's examples/dashboard-update reads {tree}."
        ),
    };
    let _ = match base.map(|(_, line)| digest(line)) {
        None => writeln!(text, "The example's digest is {head}, {whose}"),
        Some(base) if base == head => {
            writeln!(text, "The example's digest is {head} in both arms, {whose}")
        }
        Some(base) => {
            let reads = |tree| format!(" The tree's examples/dashboard-update reads {tree}.");
            let reads = other.as_ref().map(reads).unwrap_or_default();
            writeln!(
                text,
                "By --examples-differ, the arms ran two examples: the head's digest is {head}, the \
                 base's {base}.{reads}"
            )
        }
    };
    let arms = match options.base {
        Some(_) => {
            let _ = writeln!(
                text,
                "{} runs an arm by turns on one stack: the head first in the odd pairs, the base \
                 first in the even ones. A judged figure reads slower or faster where each arm \
                 has {} runs or more, the arms' ranges do not overlap and the medians differ by \
                 more than {} of the base arm's median, a difference within a billionth of the \
                 greater median standing at it; else inconclusive.",
                options.runs,
                rules::RUNS,
                rules::THRESHOLD
            );
            vec![Arm::Head, Arm::Base]
        }
        None => {
            let runs = options.runs;
            let _ = writeln!(
                text,
                "{runs} runs one by one on one stack, in the order of their numbers."
            );
            vec![Arm::Head]
        }
    };
    text.push('\n');
    table(&mut text, &arms, &lines, other.is_none());
    Ok(text)
}

/// The digest that the line `line` states of its run's example, held to its form already.
fn digest(line: &Value) -> &str {
    line["example"].as_str().unwrap_or("")
}

/// The refusal of the line `line` of the arm `arm` whose workload, or whose count of started
/// updates, is not the command's first line's, `first`.
fn workloads_differ(arm: Arm, line: &Value, first: &Value) -> String {
    format!(
        "the arms' workloads differ ({} runs {} {} with {} and starts {} updates, against {} {} \
         with {} and {}); no figure is compared",
        arm.name(),
        line["workload"],
        line["scenario"],
        line["parameters"],
        line["counts"]["started"],
        first["workload"],
        first["scenario"],
        first["parameters"],
        first["counts"]["started"]
    )
}

/// Writes each count and figure of the lines with its least, median and greatest for each arm,
/// over the arm's runs that hold it and with their count where a run holds none, and, behind two
/// arms, its reading; a name that [`rules::names`] does not hold is no figure of the harness. The
/// figures of [`rules::HELD_TO_SHIPPED`] are judged only where `shipped` says that each arm ran the
/// shipped example.
fn table(text: &mut String, arms: &[Arm], lines: &[(Arm, Value)], shipped: bool) {
    let cell = |text: String| format!("  {text:>30}");
    let heads: Vec<String> = arms
        .iter()
        .map(|arm| cell(format!("{} least / median / greatest", arm.name())))
        .collect();
    let compared = arms.len() > 1;
    let reading = if compared { "  reading" } else { "" };
    let _ = writeln!(text, "{:<37}{}{reading}", "figure", heads.join(""));
    let (first, known) = (&lines[0].1, rules::names());
    for section in ["counts", "figures"] {
        let Some(held) = first[section].as_object() else {
            continue;
        };
        for name in ordered(held.keys()) {
            let values = |arm: Arm| -> Vec<Option<f64>> {
                let of = lines.iter().filter(|(of, _)| *of == arm);
                of.map(|(_, line)| line[section][name].as_f64()).collect()
            };
            let held = |arm: Arm| values(arm).into_iter().flatten().collect::<Vec<f64>>();
            let cells: Vec<String> = arms
                .iter()
                .map(|arm| {
                    let held = held(*arm);
                    let runs = values(*arm).len();
                    let of = match held.len() == runs {
                        true => String::new(),
                        false => format!(" ({} of {runs})", held.len()),
                    };
                    match spread(&held) {
                        Some(s) => {
                            let (least, median) = (shown(s.least), shown(s.median));
                            cell(format!("{least} / {median} / {}{of}", shown(s.greatest)))
                        }
                        None => cell(format!("no value{of}")),
                    }
                })
                .collect();
            let held_back = !shipped && rules::HELD_TO_SHIPPED.contains(&name.as_str());
            let reading = match (compared, worse(name).filter(|_| !held_back)) {
                (false, _) => String::new(),
                (true, None) if known.iter().any(|(known, _)| known == name) => {
                    "  not judged".into()
                }
                (true, None) => "  no figure of this harness".into(),
                (true, Some(side)) => {
                    let (head, base) = (values(Arm::Head), values(Arm::Base));
                    let short = head.iter().chain(&base).any(Option::is_none);
                    let open = |arm: Arm| -> Vec<f64> {
                        let of = lines.iter().filter(|(of, _)| *of == arm);
                        of.filter_map(|(_, line)| line["counts"]["open_at_kill"].as_f64())
                            .collect()
                    };
                    let differs = rules::HELD_TO_OPEN.contains(&name.as_str())
                        && rules::open_differs(&open(Arm::Head), &open(Arm::Base));
                    let (reading, why) = match (short, differs) {
                        (true, _) => (Reading::Inconclusive, ", a run holds no value"),
                        (false, true) => (
                            Reading::Inconclusive,
                            ", the arms' medians of open_at_kill differ",
                        ),
                        (false, false) => (judge_runs(&head, &base, side), ""),
                    };
                    format!("  {}{why}", reading.name())
                }
            };
            let _ = writeln!(text, "{name:<37}{}{reading}", cells.join(""));
        }
    }
}

/// A line's names in the order of [`rules::names`], any other behind them.
fn ordered<'a>(held: impl Iterator<Item = &'a String>) -> Vec<&'a String> {
    let order: Vec<String> = rules::names().into_iter().map(|(name, _)| name).collect();
    let mut held: Vec<&String> = held.collect();
    held.sort_by_key(|name| {
        order
            .iter()
            .position(|known| known == *name)
            .unwrap_or(order.len())
    });
    held
}

/// A figure as a whole number where it is one, else with three decimals under 10, one under 100
/// and none above.
fn shown(value: f64) -> String {
    match value.abs() {
        _ if value.fract() == 0.0 => format!("{value:.0}"),
        v if v >= 100.0 => format!("{value:.0}"),
        v if v >= 10.0 => format!("{value:.1}"),
        _ => format!("{value:.3}"),
    }
}

/// The commit the head's harness stands on, with whether its tracked files are as committed,
/// and the base's commit.
fn commits(options: &Options) -> String {
    let dir = env!("CARGO_MANIFEST_DIR");
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        output.status.success().then_some(text)
    };
    let changes = git(&["status", "--porcelain", "--untracked-files=no"]);
    let head = match (git(&["rev-parse", "HEAD"]), changes) {
        (Some(commit), Some(changes)) if changes.is_empty() => {
            format!("commit {commit}, its tracked files as committed")
        }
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
    let cores = std::thread::available_parallelism()
        .map_or("an unknown count of".into(), |n| n.to_string());
    let meminfo = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let kib: Option<u64> = meminfo
        .lines()
        .find(|line| line.starts_with("MemTotal:"))
        .and_then(|line| line.split_whitespace().nth(1)?.parse().ok());
    let memory = kib.map_or("an unknown amount".into(), |kib| {
        format!("{:.0} GiB", kib as f64 / (1024.0 * 1024.0))
    });
    let arch = std::env::consts::ARCH;
    format!("a host of {arch}, {cores} cores and {memory} of memory")
}
