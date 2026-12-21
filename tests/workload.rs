//! The workload's rules and its line, held to values worked by hand, and its short form on the
//! stack. The harness's code is shared by `#[path]`, so these tests read the code that
//! `./bench.sh` runs.
//!
//! The short form, marked `#[ignore]`, starts 5 updates at once on one worker through the
//! harness's driver and reads the counts and the files' oracle alone: it holds each revision's
//! harness to its own runtime, which a comparison of two revisions rests on.

#[allow(dead_code)]
mod common;
#[allow(dead_code)]
#[path = "../benches/workload/drive.rs"]
mod drive;
#[allow(dead_code)]
#[path = "../benches/workload/meter.rs"]
mod meter;
#[allow(dead_code)]
#[path = "../benches/workload/record.rs"]
mod record;
#[allow(dead_code)]
#[path = "../benches/workload/rules.rs"]
mod rules;

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use common::TempDir;
use factory_runtime::connection::Target;
use factory_runtime::update::{Outcome, Stage};
use record::{line, Fault, Kind, Run, Times, Update, Window};
use rules::{Ended, Reading, Worse};
use serde_json::{json, Map, Value};

/// The text of a result file of the update `id`, written by hand in the result's format: an
/// answer stands in every result but one of a failed assignment.
fn result(id: &str, outcome: Outcome) -> String {
    match outcome {
        Outcome::Completed => format!(
            "{{\"version\": 0, \"id\": \"{id}\", \"outcome\": \"completed\", \"answered_by\": \
             \"ada\", \"evidence\": \"/evidence.md\", \"live_adoption\": \"pending\"}}\n"
        ),
        Outcome::Failed(stage) => {
            let answer = match stage {
                Stage::Assignment => "",
                _ => " \"answered_by\": \"ada\",",
            };
            format!(
                "{{\"version\": 0, \"id\": \"{id}\", \"outcome\": \"failed\", \"failed_stage\": \
                 \"{}\",{answer} \"live_adoption\": \"pending\"}}\n",
                stage.name()
            )
        }
    }
}

/// Lays the update `id` in `dir`: its result where given, and its target with its line `held`
/// times. Its times are left unread.
fn update(dir: &TempDir, id: &str, outcome: Option<Outcome>, held: usize) -> Update {
    let at = dir.path().join(id);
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
/// workflow task and the reply `queue_ms` and `latency_ms` behind the acceptance, and a second
/// task a millisecond ahead of the reply.
fn times(update: &Update, accepted_ago: Duration, queue_ms: u64, latency_ms: u64) -> Times {
    let accepted = written(update) - accepted_ago;
    let ms = Duration::from_millis;
    Times {
        accepted,
        tasks: vec![accepted + ms(queue_ms), accepted + ms(latency_ms - 1)],
        replied: Some(accepted + ms(latency_ms)),
    }
}

/// A load run whose driver read 300 ms of the worker's CPU time.
fn load_run(updates: Vec<Update>, start: SystemTime, end: SystemTime) -> Run {
    let mut figures = Map::new();
    figures.insert("worker_cpu_ms".into(), json!(300.0));
    Run {
        parameters: json!({"rate": 1.0}),
        kind: Kind::Load(Window { start, end }),
        updates,
        figures,
    }
}

/// A run of four updates, three completed with their lines once and one failed at its
/// deadline, makes the line of the figures worked by hand: queue delays of 10, 20, 30 and 40 ms
/// and latencies of 100 to 400 ms give a median at rank 2 of 4 and a p95 at rank 4; two
/// completions written inside a window of 20 seconds, the third behind it, give 0.1 a second;
/// 300 ms of the worker's CPU over three completed updates give 100 ms each. Rejects a latency
/// over completed updates alone, whose p95 would read 300 ms, and a rate that counts the
/// completion behind the window, which would read 0.15.
#[test]
fn a_correct_run_makes_its_line_with_the_figures_worked_by_hand() {
    let dir = TempDir::new();
    let mut updates = vec![
        update(&dir, "u-1", Some(Outcome::Completed), 1),
        update(&dir, "u-2", Some(Outcome::Completed), 1),
        update(&dir, "u-3", Some(Outcome::Completed), 1),
        update(&dir, "u-4", Some(Outcome::Failed(Stage::Assignment)), 0),
    ];
    for (n, update) in (1..).zip(updates.iter_mut()) {
        // The failed one was written 121 seconds behind its acceptance, past its deadline.
        let ago = Duration::from_secs(if n == 4 { 121 } else { 1 });
        update.times = Some(times(update, ago, 10 * n, 100 * n));
    }
    let start = written(&updates[0]) - Duration::from_secs(10);
    let end = start + Duration::from_secs(20);
    let behind = fs::File::options().write(true).open(&updates[2].result);
    behind
        .and_then(|file| file.set_modified(end + Duration::from_secs(1)))
        .expect("move the third result behind the window");
    let line = line(&load_run(updates, start, end)).expect("a correct run has a line");
    let line: Value = serde_json::from_str(&line).expect("the line is JSON");
    assert_eq!(line["workload"], rules::WORKLOAD);
    assert_eq!(line["scenario"], "load");
    assert_eq!(
        line["counts"],
        json!({"started": 4, "completed": 3, "failed": 0, "timed_out": 1})
    );
    let figure = |name: &str| line["figures"][name].as_f64().expect(name);
    assert_eq!(figure("queue_delay_median_ms"), 20.0);
    assert_eq!(figure("queue_delay_p95_ms"), 40.0);
    assert_eq!(figure("latency_median_ms"), 200.0);
    assert_eq!(figure("latency_p95_ms"), 400.0);
    assert_eq!(figure("verified_per_second"), 0.1);
    assert_eq!(figure("worker_cpu_per_completion_ms"), 100.0);
    // Every name the line holds stands in the report's table.
    let table: Vec<String> = rules::names().into_iter().map(|(name, _)| name).collect();
    for section in ["counts", "figures"] {
        for name in line[section].as_object().expect(section).keys() {
            assert!(table.contains(name), "{name} is not in the table");
        }
    }
}

/// The line's function returns the fault, which names the update, and no line.
fn faulted(outcome: Option<Outcome>, held: usize) -> Fault {
    let dir = TempDir::new();
    let good = update(&dir, "u-1", Some(Outcome::Completed), 1);
    let bad = update(&dir, "u-2", outcome, held);
    let mut updates = vec![good, bad];
    let now = SystemTime::now();
    for update in &mut updates {
        update.times = Some(Times {
            accepted: now,
            tasks: vec![now],
            replied: Some(now),
        });
    }
    line(&load_run(updates, now, now + Duration::from_secs(1))).expect_err("a faulty run")
}

#[test]
fn a_missing_result_is_a_fault_and_no_figure() {
    assert_eq!(faulted(None, 0).0, "update u-2: no result");
}

#[test]
fn a_missing_line_of_a_completed_update_is_a_fault_and_no_figure() {
    let fault = faulted(Some(Outcome::Completed), 0);
    assert_eq!(
        fault.0,
        "update u-2: completed with its line 0 times in its target, where once is due"
    );
}

#[test]
fn a_doubled_line_of_a_completed_update_is_a_fault_and_no_figure() {
    let fault = faulted(Some(Outcome::Completed), 2);
    assert_eq!(
        fault.0,
        "update u-2: completed with its line 2 times in its target, where once is due"
    );
}

/// A completed update whose history records no reply is a fault, not an update left out of the
/// delays.
#[test]
fn a_completed_update_with_no_reply_in_its_history_is_a_fault_and_no_figure() {
    let dir = TempDir::new();
    let mut updates = vec![
        update(&dir, "u-1", Some(Outcome::Completed), 1),
        update(&dir, "u-2", Some(Outcome::Completed), 1),
    ];
    for update in &mut updates {
        update.times = Some(times(update, Duration::from_secs(1), 10, 100));
    }
    updates[1].times.as_mut().expect("times").replied = None;
    let now = SystemTime::now();
    let fault = line(&load_run(updates, now, now)).expect_err("no reply");
    assert_eq!(fault.0, "update u-2: no reply in its history");
}

/// A result that names another request is a fault.
#[test]
fn a_result_of_another_request_is_a_fault() {
    let dir = TempDir::new();
    let other = update(&dir, "u-1", None, 1);
    fs::write(&other.result, result("u-9", Outcome::Completed)).expect("write the result");
    let fault = record::oracle(&[other]).expect_err("another request's result");
    assert_eq!(fault.0, "update u-1: its result names u-9");
}

/// The oracle asks nothing of a failed update's target: a failed update with no line, or with
/// two, is counted and no fault.
#[test]
fn a_failed_updates_target_is_asked_nothing() {
    for held in [0, 2] {
        let dir = TempDir::new();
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

/// A recovery run reads the times worked by hand from the kill. Two updates stand open: one
/// with tasks a second ahead of the kill and 2 seconds behind it and its result half a second
/// behind, the other with a task 3 seconds behind the kill and its result 1.5 seconds behind.
/// They give 2 s to the first task behind the kill, 1.5 s to the last result, and no completion
/// inside an arrival window that ends at the kill. A third update, closed ahead of the kill, has
/// its closing task a second behind the kill. Rejects a first task taken over every task, which
/// reads 0, over every update, which reads 1, the latest task in place of the first, which
/// reads 3, and the first result in place of the last, which reads 0.5. A run with none open is
/// invalid, and an open update that failed is a fault.
#[test]
fn a_recovery_reads_its_times_from_the_kill_and_needs_its_open_updates_completed() {
    let dir = TempDir::new();
    let mut done = update(&dir, "u-1", Some(Outcome::Completed), 1);
    let kill = written(&done) - Duration::from_millis(500);
    let s = Duration::from_secs;
    done.times = Some(Times {
        accepted: kill - s(2),
        tasks: vec![kill - s(1), kill + s(2)],
        replied: Some(written(&done)),
    });
    let mut later = update(&dir, "u-2", Some(Outcome::Completed), 1);
    let moved = fs::File::options().write(true).open(&later.result);
    moved
        .and_then(|file| file.set_modified(kill + Duration::from_millis(1_500)))
        .expect("move the second result");
    later.times = Some(Times {
        accepted: kill - s(1),
        tasks: vec![kill + s(3)],
        replied: Some(written(&later)),
    });
    let mut failed = update(&dir, "u-3", Some(Outcome::Failed(Stage::Application)), 0);
    failed.times = Some(times(&failed, s(1), 10, 100));
    // An update that was not open at the kill: its closing task behind the kill is no task of
    // the recovery.
    let mut closed = update(&dir, "u-4", Some(Outcome::Completed), 1);
    closed.times = Some(Times {
        accepted: kill - s(3),
        tasks: vec![kill - s(2), kill + s(1)],
        replied: Some(kill - s(1)),
    });
    let window = Window {
        start: kill - s(10),
        end: kill,
    };
    let run = |updates: Vec<Update>, open: Vec<usize>| Run {
        parameters: json!({}),
        kind: Kind::Recovery { window, kill, open },
        updates,
        figures: Map::new(),
    };
    let updates = vec![done.clone(), later, closed];
    let line = line(&run(updates, vec![0, 1])).expect("a correct recovery");
    let line: Value = serde_json::from_str(&line).expect("the line is JSON");
    assert_eq!(line["counts"]["open_at_kill"], 2);
    let figure = |name: &str| line["figures"][name].as_f64().expect(name);
    assert!((figure("recovery_first_task_s") - 2.0).abs() < 1e-9);
    assert!((figure("recovery_last_result_s") - 1.5).abs() < 1e-9);
    assert_eq!(figure("verified_per_second"), 0.0);
    assert_eq!(
        record::line(&run(vec![done], vec![]))
            .expect_err("none open")
            .0,
        "no update stood open at the kill"
    );
    assert_eq!(
        record::line(&run(vec![failed], vec![0]))
            .expect_err("open and failed")
            .0,
        "update u-3: open at the kill, it did not end completed"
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

/// The k-th send stands k intervals behind the run's start: at 4 a second the fourth send
/// (k = 3) stands at 750 ms, at 1 a second the 60th at 59 s. A window holds the moments inside
/// it: 60 at 1 a second over 60 s, 3 at 0.5 a second over 5 s (0, 2 and 4 s), 3 at 0.1 a
/// second over 30 s (0, 10 and 20 s).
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
    assert_eq!(rules::arrivals(0.5, 5), 3);
    assert_eq!(rules::arrivals(0.1, 30), 3);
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
    // ⌈95 · 15 / 100⌉ is 15, where rounding the rank gives 14.
    assert_eq!(rules::nearest_rank(&one_to(15), 95), Some(15.0));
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
    // The median of four by nearest rank is the second value, not their mean nor the mean of
    // the two middle ones.
    let skewed = rules::spread(&[4.0, 1.0, 100.0, 2.0]).expect("values");
    assert_eq!(
        (skewed.least, skewed.median, skewed.greatest),
        (1.0, 2.0, 100.0)
    );
}

/// Each reading of the rule, on arms worked by hand. Rejects a rule that reads two noisy sets
/// of runs as a difference, one that reads too few runs, and one that takes the threshold from
/// the head's median.
#[test]
fn a_comparison_reads_a_difference_only_where_the_runs_show_one() {
    let base = [100.0, 101.0, 102.0, 103.0, 104.0];
    let judge = |head: &[f64], worse| rules::judge(head, &base, worse);
    // Ranges apart and medians 20 % apart: the head's on the worse side reads slower.
    let higher = [120.0, 121.0, 122.0, 123.0, 124.0];
    assert_eq!(judge(&higher, Worse::Greater), Reading::Slower);
    assert_eq!(judge(&higher, Worse::Smaller), Reading::Faster);
    let lower = [80.0, 81.0, 82.0, 83.0, 84.0];
    assert_eq!(judge(&lower, Worse::Greater), Reading::Faster);
    assert_eq!(judge(&lower, Worse::Smaller), Reading::Slower);
    // Ranges apart, medians 8 apart: inside the threshold of 10.2.
    let near = [108.0, 109.0, 110.0, 111.0, 112.0];
    assert_eq!(judge(&near, Worse::Greater), Reading::Inconclusive);
    // Medians 9.5 apart: inside a tenth of the base's median, 10.2, outside a tenth of the
    // head's, 9.25.
    let under = [90.5, 91.5, 92.5, 93.5, 94.5];
    assert_eq!(judge(&under, Worse::Greater), Reading::Inconclusive);
    // Medians 20 % apart, ranges overlapping at one run.
    let overlapping = [104.0, 121.0, 122.0, 123.0, 124.0];
    assert_eq!(judge(&overlapping, Worse::Greater), Reading::Inconclusive);
    // Four runs of one arm.
    assert_eq!(judge(&higher[..4], Worse::Greater), Reading::Inconclusive);
    let short_base = rules::judge(&higher, &base[..4], Worse::Greater);
    assert_eq!(short_base, Reading::Inconclusive);
    // The head against itself.
    assert_eq!(judge(&base, Worse::Greater), Reading::Inconclusive);
}

/// A figure that a run of either arm holds no value of reads inconclusive over six runs an arm,
/// where the five other runs' values would read faster. Rejects a rule that judges the runs
/// holding a value and passes the others by.
#[test]
fn a_comparison_judges_no_figure_that_a_run_holds_no_value_of() {
    let head: Vec<Option<f64>> = (80..86).map(|v| Some(f64::from(v))).collect();
    let base: Vec<Option<f64>> = (100..106).map(|v| Some(f64::from(v))).collect();
    let judge =
        |head: &[Option<f64>], base: &[Option<f64>]| rules::judge_runs(head, base, Worse::Greater);
    assert_eq!(judge(&head, &base), Reading::Faster);
    let (mut short_head, mut short_base) = (head.clone(), base.clone());
    short_head[2] = None;
    short_base[5] = None;
    assert_eq!(judge(&short_head, &base), Reading::Inconclusive);
    assert_eq!(judge(&head, &short_base), Reading::Inconclusive);
}

/// A script that outlived its worker is stopped with its group only where its id still names the
/// process of its noted start time and that process is this process's own: a group led by a
/// process of another start runs on, as one that took a reaped script's id, and so does a
/// member that another process holds. Rejects a stop by the id alone, which kills the other
/// group, and a stop that signals the leader alone, which leaves its member running.
#[test]
fn a_script_is_stopped_only_where_its_id_still_names_it() {
    use std::os::unix::process::CommandExt;
    let mut group = std::process::Command::new("sh");
    let group = group.args(["-c", "sleep 30 & wait"]).process_group(0);
    let pid = group.spawn().expect("a group").id();
    let started = meter::stat(pid).expect("its stat").1;
    let member = loop {
        if let Some(&member) = meter::descendants(pid).first() {
            break member;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let member_started = meter::stat(member).expect("the member's stat").1;
    // The state behind the command's closing parenthesis: `Z` once it has ended.
    let ended = |p: u32| {
        let stat = fs::read_to_string(format!("/proc/{p}/stat"));
        stat.map_or(true, |stat| stat.contains(") Z"))
    };
    assert!(
        drive::stop(member, member_started).is_err(),
        "out of the hold"
    );
    assert_eq!(drive::stop(pid, started + 1), Ok(()));
    assert!(!ended(pid) && !ended(member), "the other group was killed");
    assert_eq!(drive::stop(pid, started), Ok(()));
    let waited = |p| {
        (0..100).any(|_| {
            ended(p) || {
                std::thread::sleep(Duration::from_millis(10));
                false
            }
        })
    };
    assert!(
        meter::stat(pid).is_none() && waited(member),
        "its member runs on"
    );
}

/// An activity stands open at a moment where the history schedules it by then and completes it
/// behind it, as the successor's assignment behind a handoff does while the owner's stands
/// completed. Rejects a reading that takes any completed assignment as no activity open.
#[test]
fn an_activity_scheduled_and_not_completed_by_a_moment_stands_open_at_it() {
    use temporalio_common::protos::temporal::api::enums::v1::EventType;
    use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;
    use temporalio_common::protos::temporal::api::history::v1::*;
    let t = |s: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(1_000 + s);
    // An event at `s` that schedules the activity `id`, or that completes the one `done` names.
    let event = |event_id, s, done: Option<i64>| HistoryEvent {
        event_id,
        event_time: Some(t(s).into()),
        event_type: done.map_or(EventType::ActivityTaskScheduled, |_| EventType::Unspecified)
            as i32,
        attributes: done.map(|scheduled_event_id| {
            let done = ActivityTaskCompletedEventAttributes {
                scheduled_event_id,
                ..Default::default()
            };
            Attributes::ActivityTaskCompletedEventAttributes(done)
        }),
        ..Default::default()
    };
    let events = [
        event(5, 0, None),
        event(7, 1, Some(5)),
        event(9, 3, None),
        event(11, 5, Some(9)),
    ];
    let open: Vec<bool> = [0, 2, 4, 6].map(|s| drive::open_at(&events, t(s))).into();
    assert_eq!(open, [true, false, true, false]);
}

/// An update's request is the example's with its id, its deadlines moved, and its target and
/// result inside the update's own directory whatever paths the example names. Rejects a
/// request that keeps the example's paths, which would write outside the run's directory.
#[test]
fn an_updates_request_keeps_its_files_in_its_own_directory() {
    let example = "{\"version\": 0, \"id\": \"x\", \"target\": \"/elsewhere\", \"change\": \"c\", \
                   \"owner\": \"ada\", \"successor\": \"lin\", \"duty_deadline_seconds\": 20, \
                   \"deadline_seconds\": 120, \"result\": \"../result.json\"}";
    let laid = drive::laid_request(example, "u-7", 60).expect("a request");
    let laid: Value = serde_json::from_str(&laid).expect("JSON");
    assert_eq!(laid["id"], "u-7");
    assert_eq!(laid["target"], "dashboard");
    assert_eq!(laid["result"], "result.json");
    assert_eq!(laid["duty_deadline_seconds"], 80);
    assert_eq!(laid["deadline_seconds"], 180);
    assert!(drive::laid_request("[]", "u-7", 0).is_err());
    let huge = example.replace("120", &u64::MAX.to_string());
    assert!(drive::laid_request(&huge, "u-7", 60).is_err());
}

/// The figures a comparison judges, with their worse sides, and those it judges none of.
/// Rejects verified completions judged with the greater as the worse, and a count or the CPU
/// time over the arrivals judged at all.
#[test]
fn a_comparison_judges_the_figures_of_its_definition() {
    let greater = [
        "queue_delay_median_ms",
        "queue_delay_p95_ms",
        "latency_median_ms",
        "latency_p95_ms",
        "recovery_first_task_s",
        "recovery_last_result_s",
        "worker_cpu_per_completion_ms",
        "server_idle_cpu_s",
        "database_peak_mib",
    ];
    for name in greater {
        assert_eq!(rules::worse(name), Some(Worse::Greater), "{name}");
    }
    assert_eq!(rules::worse("verified_per_second"), Some(Worse::Smaller));
    for name in [
        "started",
        "timed_out",
        "open_at_kill",
        "worker_cpu_ms",
        "unknown",
    ] {
        assert_eq!(rules::worse(name), None, "{name}");
    }
}

/// Two lines compare where their workload, scenario and parameters are equal, and not where one
/// of them differs, a parameter among them.
#[test]
fn a_comparison_compares_no_arms_whose_workloads_differ() {
    let line = |workload: &str, scenario: &str, rate: f64| {
        json!({
            "workload": workload, "scenario": scenario, "parameters": {"rate": rate},
            "counts": {"started": 1}, "figures": {},
        })
    };
    let one = line(rules::WORKLOAD, "load", 1.0);
    let mut same = line(rules::WORKLOAD, "load", 1.0);
    same["figures"]["latency_p95_ms"] = json!(5.0);
    assert!(rules::comparable(&one, &same));
    assert!(!rules::comparable(
        &one,
        &line("dashboard-update-2", "load", 1.0)
    ));
    assert!(!rules::comparable(
        &one,
        &line(rules::WORKLOAD, "idle", 1.0)
    ));
    assert!(!rules::comparable(
        &one,
        &line(rules::WORKLOAD, "load", 4.0)
    ));
}

/// Each value that `docs/PERFORMANCE.md` states stands on the line that names it, as the
/// constant the program takes its default from, behind the colon. Rejects a constant changed
/// alone.
#[test]
fn the_definitions_state_the_programs_defaults() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/PERFORMANCE.md");
    let text = fs::read_to_string(path).expect("read the definitions");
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
        let named = |line: &&str| line.starts_with(&format!("- {name}"));
        let lines: Vec<&str> = text.lines().filter(named).collect();
        assert_eq!(lines.len(), 1, "{name} is named on one line: {lines:?}");
        let stated = format!(": {value}");
        assert!(
            lines[0].contains(&stated),
            "{name}: {} states no {value}",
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
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .expect("a clock behind 1970")
        .as_nanos();
    let namespace = format!("{base}-workload-{}-{nanos}", std::process::id());
    let line = drive::load(&namespace, &example, &arrivals, None, json!({}))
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
