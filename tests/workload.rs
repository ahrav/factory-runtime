//! The workload's rules and its line, held to values worked by hand, and its short form on the
//! stack. The harness's code is shared by `#[path]`, so these tests read the code that
//! `./bench.sh` runs.
//!
//! The short form, marked `#[ignore]`, starts 5 updates at once on one worker through the
//! harness's driver and reads the counts and the files' oracle alone: it holds each revision's
//! harness to its own runtime, which a comparison of two revisions rests on.

#[allow(dead_code)]
#[path = "../benches/workload/drive.rs"]
mod drive;
#[allow(dead_code)]
#[path = "../benches/workload/record.rs"]
mod record;
#[allow(dead_code)]
#[path = "../benches/workload/rules.rs"]
mod rules;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use factory_runtime::connection::Target;
use factory_runtime::update::{Outcome, Stage};
use record::{line, Fault, Kind, Run, Times, Update};
use rules::{Ended, Reading, Worse};
use serde_json::{json, Map, Value};

/// A directory of its own under the system's temporary directory, removed when dropped.
struct Dir(PathBuf);

impl Dir {
    fn new(case: &str) -> Dir {
        let path = std::env::temp_dir().join(format!(
            "factory-runtime-workload-{case}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("make the case's directory");
        Dir(path)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The text of a result file of the update `id`, written by hand in the format of the result.
fn result(id: &str, outcome: Outcome) -> String {
    match outcome {
        Outcome::Completed => format!(
            "{{\"version\": 0, \"id\": \"{id}\", \"outcome\": \"completed\", \"answered_by\": \
             \"ada\", \"evidence\": \"/evidence.md\", \"live_adoption\": \"pending\"}}\n"
        ),
        Outcome::Failed(stage) => format!(
            "{{\"version\": 0, \"id\": \"{id}\", \"outcome\": \"failed\", \"failed_stage\": \
             \"{}\",{} \"live_adoption\": \"pending\"}}\n",
            stage.name(),
            // An answer stands in every result but one of a failed assignment.
            if stage == Stage::Assignment {
                ""
            } else {
                " \"answered_by\": \"ada\","
            }
        ),
    }
}

/// Lays the update `id` in `dir`: its result where given, and its target with its line `held`
/// times. Its times stand `queue` and `latency` milliseconds behind its acceptance, which
/// stands `accepted` behind the result's writing.
fn update(dir: &Dir, id: &str, outcome: Option<Outcome>, held: usize) -> Update {
    let at = dir.0.join(id);
    fs::create_dir_all(at.join("dashboard")).expect("make the update's directory");
    let line = format!("- Show the count of builds that passed this week (request {id})");
    let target = at.join("dashboard/dashboard.md");
    let mut text = String::from("# Dashboard\n");
    for _ in 0..held {
        text.push_str(&line);
        text.push('\n');
    }
    fs::write(&target, text).expect("write the target");
    if let Some(outcome) = outcome {
        fs::write(at.join("result.json"), result(id, outcome)).expect("write the result");
    }
    Update {
        id: id.to_owned(),
        result: at.join("result.json"),
        target,
        line,
        deadline: Duration::from_secs(120),
        times: None,
    }
}

/// The moment the result of `update` was written.
fn written(update: &Update) -> SystemTime {
    fs::metadata(&update.result)
        .and_then(|m| m.modified())
        .expect("the result's time")
}

/// Times whose acceptance stands `accepted_ago` ahead of the result's writing, with the first
/// workflow task and the reply `queue_ms` and `latency_ms` behind the acceptance.
fn times(update: &Update, accepted_ago: Duration, queue_ms: u64, latency_ms: u64) -> Times {
    let accepted = written(update) - accepted_ago;
    Times {
        accepted,
        tasks: vec![accepted + Duration::from_millis(queue_ms)],
        replied: Some(accepted + Duration::from_millis(latency_ms)),
    }
}

fn load_run(updates: Vec<Update>, start: SystemTime, end: SystemTime) -> Run {
    Run {
        scenario: "load",
        parameters: json!({"rate": 1.0}),
        kind: Kind::Load { start, end },
        updates,
        figures: Map::new(),
        cpu_ms: vec![("worker", 300.0)],
    }
}

/// A run of four updates, three completed with their lines once and one failed at its
/// deadline, makes the line of the figures worked by hand: queue delays of 10, 20, 30 and 40 ms
/// and latencies of 100 to 400 ms give a median at rank 2 of 4 and a p95 at rank 4; three
/// completions written inside a window of 20 seconds give 0.15 a second; 300 ms of the worker's
/// CPU over three completions give 100 ms each. Rejects a latency over completed updates alone,
/// whose p95 would read 300 ms.
#[test]
fn a_correct_run_makes_its_line_with_the_figures_worked_by_hand() {
    let dir = Dir::new("correct");
    let mut updates = vec![
        update(&dir, "u-1", Some(Outcome::Completed), 1),
        update(&dir, "u-2", Some(Outcome::Completed), 1),
        update(&dir, "u-3", Some(Outcome::Completed), 1),
        update(&dir, "u-4", Some(Outcome::Failed(Stage::Assignment)), 0),
    ];
    let quick = Duration::from_secs(1);
    for (at, update) in updates.iter_mut().enumerate() {
        let n = at as u64 + 1;
        // The failed one was written 121 seconds behind its acceptance, past its deadline.
        let ago = if n == 4 {
            Duration::from_secs(121)
        } else {
            quick
        };
        update.times = Some(times(update, ago, 10 * n, 100 * n));
    }
    let start = written(&updates[0]) - Duration::from_secs(10);
    let line = line(&load_run(updates, start, start + Duration::from_secs(20)))
        .expect("a correct run has a line");
    let line: Value = serde_json::from_str(&line).expect("the line is JSON");
    assert_eq!(line["workload"], rules::WORKLOAD);
    assert_eq!(
        line["counts"],
        json!({"started": 4, "completed": 3, "failed": 0, "timed_out": 1})
    );
    let figure = |name: &str| line["figures"][name].as_f64().expect(name);
    assert_eq!(figure("queue_delay_median_ms"), 20.0);
    assert_eq!(figure("queue_delay_p95_ms"), 40.0);
    assert_eq!(figure("latency_median_ms"), 200.0);
    assert_eq!(figure("latency_p95_ms"), 400.0);
    assert_eq!(figure("verified_per_second"), 0.15);
    assert_eq!(figure("worker_cpu_per_completion_ms"), 100.0);
}

/// The line's function returns the fault, which names the update, and no line.
fn faulted(case: &str, outcome: Option<Outcome>, held: usize) -> Fault {
    let dir = Dir::new(case);
    let good = update(&dir, "u-1", Some(Outcome::Completed), 1);
    let bad = update(&dir, "u-2", outcome, held);
    let mut updates = vec![good, bad];
    for update in &mut updates {
        update.times = Some(Times {
            accepted: SystemTime::now(),
            tasks: vec![SystemTime::now()],
            replied: Some(SystemTime::now()),
        });
    }
    let now = SystemTime::now();
    line(&load_run(updates, now, now + Duration::from_secs(1))).expect_err("a faulty run")
}

#[test]
fn a_missing_result_is_a_fault_and_no_figure() {
    assert_eq!(
        faulted("missing-result", None, 0).0,
        "update u-2: no result"
    );
}

#[test]
fn a_missing_line_of_a_completed_update_is_a_fault_and_no_figure() {
    let fault = faulted("missing-line", Some(Outcome::Completed), 0);
    assert_eq!(
        fault.0,
        "update u-2: completed with its line 0 times in its target, where once is due"
    );
}

#[test]
fn a_doubled_line_of_a_completed_update_is_a_fault_and_no_figure() {
    let fault = faulted("doubled-line", Some(Outcome::Completed), 2);
    assert_eq!(
        fault.0,
        "update u-2: completed with its line 2 times in its target, where once is due"
    );
}

/// The oracle asks nothing of a failed update's target: a failed update with no line, or with
/// two, is counted and no fault.
#[test]
fn a_failed_updates_target_is_asked_nothing() {
    for held in [0, 2] {
        let dir = Dir::new(&format!("failed-{held}"));
        let failed = update(
            &dir,
            "u-1",
            Some(Outcome::Failed(Stage::Verification)),
            held,
        );
        let ended = record::oracle(&[failed]).expect("no fault");
        assert_eq!(ended[0].0, Outcome::Failed(Stage::Verification));
    }
}

/// A recovery run with no update open at the kill is invalid, and one whose open update ended
/// failed is a fault.
#[test]
fn a_recovery_with_none_open_or_an_open_one_failed_has_no_figure() {
    let dir = Dir::new("recovery");
    let mut updates = vec![update(
        &dir,
        "u-1",
        Some(Outcome::Failed(Stage::Application)),
        0,
    )];
    updates[0].times = Some(times(&updates[0], Duration::from_secs(1), 10, 100));
    let kill = written(&updates[0]) - Duration::from_millis(500);
    let run = |open: Vec<usize>| Run {
        scenario: "recovery",
        parameters: json!({}),
        kind: Kind::Recovery { kill, open },
        updates: updates.clone(),
        figures: Map::new(),
        cpu_ms: Vec::new(),
    };
    assert_eq!(
        line(&run(vec![])).expect_err("none open").0,
        "no update stood open at the kill"
    );
    assert_eq!(
        line(&run(vec![0])).expect_err("open and failed").0,
        "update u-1: open at the kill, it did not end completed"
    );
}

/// A `failed` result written at or behind its request's deadline is `timed out`, one written
/// ahead of it `failed`, and a `completed` one is `completed` whenever it was written.
#[test]
fn a_failure_at_the_deadline_is_timed_out_and_one_ahead_of_it_failed() {
    let accepted = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
    let deadline = Duration::from_secs(120);
    let failed = Outcome::Failed(Stage::Assignment);
    let at = |seconds| accepted + Duration::from_secs(seconds);
    assert_eq!(
        rules::ended(failed, at(119), accepted, deadline),
        Ended::Failed
    );
    assert_eq!(
        rules::ended(failed, at(120), accepted, deadline),
        Ended::TimedOut
    );
    assert_eq!(
        rules::ended(failed, at(130), accepted, deadline),
        Ended::TimedOut
    );
    let completed = Outcome::Completed;
    assert_eq!(
        rules::ended(completed, at(130), accepted, deadline),
        Ended::Completed
    );
}

/// The k-th send stands k intervals behind the run's start, whatever came before it: at 4 a
/// second the fourth send (k = 3) stands at 750 ms, at 1 a second the 60th at 59 s.
#[test]
fn the_kth_send_stands_k_intervals_behind_the_start() {
    assert_eq!(
        rules::send_at(3, rules::interval(4.0)),
        Duration::from_millis(750)
    );
    assert_eq!(
        rules::send_at(59, rules::interval(1.0)),
        Duration::from_secs(59)
    );
    assert_eq!(rules::send_at(0, rules::interval(8.0)), Duration::ZERO);
    assert_eq!(rules::arrivals(1.0, 60), 60);
    assert_eq!(rules::arrivals(8.0, 10), 80);
    assert_eq!(rules::arrivals(0.5, 5), 2);
}

/// A send more than the bound behind its moment is late; one at the bound, or ahead of its
/// moment, is not.
#[test]
fn a_send_past_the_bound_is_late() {
    let ms = Duration::from_millis;
    assert!(!rules::late(ms(750), ms(850), ms(100)));
    assert!(rules::late(ms(750), ms(851), ms(100)));
    assert!(!rules::late(ms(750), ms(700), ms(100)));
}

/// Nearest rank takes the ⌈p·n/100⌉-th smallest value: the p95 of 1 to 20 is 19, of 1 to 10 is
/// 10, the median of 5 values the third, of 4 values the second; no value gives none.
#[test]
fn nearest_rank_takes_the_ceiling_of_the_rank() {
    let one_to = |n: u32| (1..=n).map(f64::from).rev().collect::<Vec<f64>>();
    assert_eq!(rules::nearest_rank(&one_to(20), 95), Some(19.0));
    assert_eq!(rules::nearest_rank(&one_to(10), 95), Some(10.0));
    assert_eq!(rules::nearest_rank(&one_to(5), 50), Some(3.0));
    assert_eq!(rules::nearest_rank(&one_to(4), 50), Some(2.0));
    assert_eq!(rules::nearest_rank(&[7.0], 95), Some(7.0));
    assert_eq!(rules::nearest_rank(&[], 50), None);
}

#[test]
fn a_spread_is_the_least_the_median_and_the_greatest() {
    let spread = rules::spread(&[5.0, 1.0, 3.0, 2.0, 4.0]).expect("values");
    assert_eq!(
        (spread.least, spread.median, spread.greatest),
        (1.0, 3.0, 5.0)
    );
    assert_eq!(rules::spread(&[]), None);
}

/// Each reading of the rule, on arms worked by hand. Rejects a rule that reads two noisy sets
/// of runs as a difference, and one that reads too few runs.
#[test]
fn a_comparison_reads_a_difference_only_where_the_runs_show_one() {
    let base = [100.0, 101.0, 102.0, 103.0, 104.0];
    let judge = |head: &[f64], worse| rules::judge(head, &base, worse, rules::THRESHOLD);
    // Ranges apart and medians 20 % apart: the head's on the worse side reads slower.
    let higher = [120.0, 121.0, 122.0, 123.0, 124.0];
    assert_eq!(judge(&higher, Worse::Greater), Reading::Slower);
    assert_eq!(judge(&higher, Worse::Smaller), Reading::Faster);
    let lower = [80.0, 81.0, 82.0, 83.0, 84.0];
    assert_eq!(judge(&lower, Worse::Greater), Reading::Faster);
    assert_eq!(judge(&lower, Worse::Smaller), Reading::Slower);
    // Ranges apart, medians 8 % apart: inside the threshold of 10.2.
    let near = [108.0, 109.0, 110.0, 111.0, 112.0];
    assert_eq!(judge(&near, Worse::Greater), Reading::Inconclusive);
    // Medians 20 % apart, ranges overlapping at one run.
    let overlapping = [104.0, 121.0, 122.0, 123.0, 124.0];
    assert_eq!(judge(&overlapping, Worse::Greater), Reading::Inconclusive);
    // Four runs of the head.
    assert_eq!(judge(&higher[..4], Worse::Greater), Reading::Inconclusive);
    assert_eq!(
        rules::judge(&higher, &base[..4], Worse::Greater, rules::THRESHOLD),
        Reading::Inconclusive
    );
    // The head against itself.
    assert_eq!(judge(&base, Worse::Greater), Reading::Inconclusive);
}

/// Each value that `docs/PERFORMANCE.md` states stands on the line that names it, as the
/// program's default. Rejects a default changed in the program alone.
#[test]
fn the_definitions_state_the_programs_defaults() {
    let text =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/PERFORMANCE.md"))
            .expect("read the definitions");
    let values = [
        (
            "The reference rate",
            format!("{} update a second", rules::LOAD_RATE),
        ),
        (
            "The arrival window",
            format!("{} seconds", rules::LOAD_SECONDS),
        ),
        (
            "The owner's answer in `load`",
            format!("{} ms", rules::LOAD_ANSWER_MS),
        ),
        ("The runs", format!("{} runs", rules::RUNS)),
        ("The bound on a late send", format!("{} ms", rules::LATE_MS)),
        ("The grace", format!("{} seconds", rules::GRACE_SECONDS)),
        (
            "The idle window",
            format!("{} seconds", rules::IDLE_SECONDS),
        ),
        (
            "The recovery's rate",
            format!("{} updates a second", rules::RECOVERY_RATE),
        ),
        (
            "The recovery's window",
            format!("{} seconds", rules::RECOVERY_SECONDS),
        ),
        (
            "The owner's answer in `recovery`",
            format!("{} ms", rules::RECOVERY_ANSWER_MS),
        ),
        (
            "The threshold",
            format!("{} of the base arm's median", rules::THRESHOLD),
        ),
        (
            "The workload's identifier",
            format!("`{}`", rules::WORKLOAD),
        ),
    ];
    for (name, value) in values {
        let lines: Vec<&str> = text
            .lines()
            .filter(|line| line.starts_with(&format!("- {name}")))
            .collect();
        assert_eq!(lines.len(), 1, "{name} is named on one line: {lines:?}");
        assert!(
            lines[0].contains(&value),
            "{name}: {} holds no {value}",
            lines[0]
        );
    }
}

/// The short form: 5 updates at once on one worker, through the harness's driver; every one
/// completes, with its one result and its line once in its target.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the stack that ./check.sh starts"]
async fn five_updates_at_once_complete_with_their_lines_once() {
    let base = Target::from_env()
        .unwrap_or_else(|e| panic!("{e}"))
        .namespace;
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/dashboard-update");
    let arrivals = drive::Arrivals {
        count: 5,
        interval: Duration::ZERO,
        window: Duration::from_secs(1),
        answer: Duration::from_millis(rules::LOAD_ANSWER_MS),
    };
    let started = std::time::Instant::now();
    let line = drive::load(
        &format!("{base}-workload"),
        &example,
        &arrivals,
        None,
        json!({}),
    )
    .await
    .unwrap_or_else(|fault| panic!("{fault}"));
    eprintln!(
        "the short form ran in {:.1} s",
        started.elapsed().as_secs_f64()
    );
    let line: Value = serde_json::from_str(&line).expect("the line is JSON");
    assert_eq!(
        line["counts"],
        json!({"started": 5, "completed": 5, "failed": 0, "timed_out": 0})
    );
}
