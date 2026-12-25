//! The workload's rules and its line, held to values worked by hand, and its short form on the
//! stack. The harness's code is shared by `#[path]`, the program's own file with its modules,
//! so these tests read the code that `./bench.sh` runs.
//!
//! The cases marked `#[ignore]` run the harness's driver on the stack. The short form starts 5
//! updates at once on one worker and reads the counts, the files' oracle and what the run leaves
//! behind, and no figure: it holds each revision's harness to its own runtime, which a comparison
//! of two revisions rests on. Beside it a run of a request with no pair starts no update; an idle
//! run of 2 seconds gives its six figures; a load and an idle run over a process that a script left
//! have no line; a load of one arrival states its copy's digest and the worker's two parts; and the
//! recovery runs at the definitions' values, where a slower applier moves its last result, and with
//! two updates open, where a command that the killed worker left refuses the run and an ended child
//! of a completed activity does not.

mod common;
#[allow(dead_code)]
#[path = "../benches/workload/main.rs"]
mod program;

use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use common::TempDir;
use factory_runtime::connection::Target;
use factory_runtime::update::{Outcome, Request, Stage};
use factory_runtime::workflow;
use program::{drive, meter, record, rules};
use record::{line, Fault, Kind, Run, Times, Update, Window};
use rules::{Ended, Reading, Worse};
use serde_json::{json, Map, Value};

/// The text of a result file of the update `id`, written by hand in the result's format: an
/// answer stands in every result but one of a failed assignment, and a failed application or
/// verification states its effect `unread`, which asks no evidence.
fn result(id: &str, outcome: Outcome) -> String {
    match outcome {
        Outcome::Completed => format!(
            "{{\"version\": 0, \"id\": \"{id}\", \"outcome\": \"completed\", \"answered_by\": \
             \"ada\", \"evidence\": \"/evidence.md\", \"live_adoption\": \"pending\"}}\n"
        ),
        Outcome::Failed(stage) => {
            let answer = match stage {
                Stage::Assignment => "",
                _ => " \"answered_by\": \"ada\", \"effect\": \"unread\",",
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
        appeared: outcome.map(|_| SystemTime::now()),
    }
}

/// The moment the result of `update` appeared.
fn written(update: &Update) -> SystemTime {
    update.appeared.expect("the result's time")
}

/// Times whose acceptance stands `latency_ms` ahead of the result's appearance, with the first
/// workflow task `queue_ms` behind the acceptance, a second task a millisecond ahead of the
/// reply, and the reply's completion at the result's appearance.
fn times(update: &Update, queue_ms: u64, latency_ms: u64) -> Times {
    let ms = Duration::from_millis;
    let accepted = written(update) - ms(latency_ms);
    Times {
        accepted,
        tasks: vec![accepted + ms(queue_ms), accepted + ms(latency_ms - 1)],
        completed_tasks: vec![accepted + ms(queue_ms), accepted + ms(latency_ms - 1)],
        replied: Some(written(update)),
    }
}

/// The digest that a made line states of its run's example.
const EXAMPLE: &str = "0a7dbf31909fefb3b3ebab4216fa8c318ed020fdc4d17d7c7fa8a03ea28415db";

/// A load run whose driver read 300 ms of the worker's CPU time.
fn load_run(updates: Vec<Update>, start: SystemTime, end: SystemTime) -> Run {
    let mut figures = Map::new();
    figures.insert("worker_cpu_ms".into(), json!(300.0));
    Run {
        example: EXAMPLE.into(),
        parameters: json!({"rate": 1.0}),
        kind: Kind::Load(Window { start, end }),
        updates,
        figures,
    }
}

/// A run of four updates, three completed with their lines once and one failed at its
/// deadline, makes the line of the figures worked by hand: queue delays of 10, 20, 30 and 40 ms
/// and latencies of 100, 200 and 300 ms and 121 s give a median at rank 2 of 4 and a p95 at rank
/// 4; two completions that appeared inside a window of 20 seconds, the third behind it, give
/// 0.1 a second; 300 ms of the worker's CPU over three completed updates give 100 ms each.
/// Rejects a latency over completed updates alone, whose p95 would read 300 ms, and a rate that
/// counts the completion behind the window, which would read 0.15.
#[test]
fn a_correct_run_makes_its_line_with_the_figures_worked_by_hand() {
    let dir = TempDir::new();
    let mut updates = vec![
        update(&dir, "u-1", Some(Outcome::Completed), 1),
        update(&dir, "u-2", Some(Outcome::Completed), 1),
        update(&dir, "u-3", Some(Outcome::Completed), 1),
        update(&dir, "u-4", Some(Outcome::Failed(Stage::Assignment)), 0),
    ];
    let start = written(&updates[0]) - Duration::from_secs(10);
    let end = start + Duration::from_secs(20);
    updates[2].appeared = Some(end + Duration::from_secs(1));
    for (n, update) in (1..).zip(updates.iter_mut()) {
        // The failed one appeared 121 seconds behind its acceptance, past its deadline.
        let latency = if n == 4 { 121_000 } else { 100 * n };
        update.times = Some(times(update, 10 * n, latency));
    }
    let line = line(&load_run(updates, start, end)).expect("a correct run has a line");
    let line: Value = serde_json::from_str(&line).expect("the line is JSON");
    assert_eq!(line["workload"], rules::WORKLOAD);
    assert_eq!(line["scenario"], "load");
    assert_eq!(line["example"], EXAMPLE);
    assert_eq!(
        line["counts"],
        json!({"started": 4, "completed": 3, "failed": 0, "timed_out": 1})
    );
    let figure = |name: &str| line["figures"][name].as_f64().expect(name);
    assert_eq!(figure("queue_delay_median_ms"), 20.0);
    assert_eq!(figure("queue_delay_p95_ms"), 40.0);
    assert_eq!(figure("latency_median_ms"), 200.0);
    assert_eq!(figure("latency_p95_ms"), 121_000.0);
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

/// The line tells the worker's own CPU time from its commands' for each completed update: 3,000 ms
/// of the worker's group, 600 of them the worker process's own, over 60 completed give 50, 10 and
/// 40 ms, and no time of the worker's own over the arrivals, which the report has no row for. A run
/// with none completed has the three names with no value. Rejects a part over the updates started,
/// here 61, and commands' time that holds the worker's own.
#[test]
fn a_load_line_tells_the_workers_own_cpu_time_from_its_commands() {
    let dir = TempDir::new();
    let line = |completed: usize| {
        let mut updates: Vec<Update> = (0..completed)
            .map(|n| update(&dir, &format!("u-{n}"), Some(Outcome::Completed), 1))
            .collect();
        updates.push(update(
            &dir,
            "f",
            Some(Outcome::Failed(Stage::Assignment)),
            0,
        ));
        for update in &mut updates {
            update.times = Some(times(update, 10, 100));
        }
        let start = written(&updates[0]);
        let mut run = load_run(updates, start, start + Duration::from_secs(60));
        run.figures.insert("worker_cpu_ms".into(), json!(3_000.0));
        run.figures.insert("worker_own_cpu_ms".into(), json!(600.0));
        let line = line(&run).expect("a correct run has a line");
        serde_json::from_str::<Value>(&line).expect("the line is JSON")["figures"].take()
    };
    let parts = ["worker", "worker_own", "worker_commands"];
    let each = parts.map(|part| format!("{part}_cpu_per_completion_ms"));
    let figures = line(60);
    let read = each.clone().map(|name| figures[name].as_f64());
    assert_eq!(read, [Some(50.0), Some(10.0), Some(40.0)]);
    assert_eq!(figures.get("worker_own_cpu_ms"), None);
    let none = line(0);
    assert_eq!(
        each.map(|name| none.get(name).cloned()),
        [const { Some(Value::Null) }; 3]
    );
}

/// The line's p95 over twenty updates is the nineteenth smallest value and its median the
/// tenth: queue delays of 1 to 20 ms and latencies of 10 to 200 ms read 10 and 19 ms, and 100
/// and 190 ms. Rejects a p95 that is the greatest value, which the four updates of the run
/// above cannot tell from the p95.
#[test]
fn the_p95_of_twenty_updates_is_the_nineteenth_smallest() {
    let dir = TempDir::new();
    let mut updates: Vec<Update> = (1..=20)
        .map(|n| update(&dir, &format!("u-{n}"), Some(Outcome::Completed), 1))
        .collect();
    // The slowest update stands first, so no figure rests on the updates' order.
    for (n, update) in (1..=20).rev().zip(updates.iter_mut()) {
        update.times = Some(times(update, n, 10 * n));
    }
    let now = SystemTime::now();
    let line = line(&load_run(updates, now, now + Duration::from_secs(1)));
    let line: Value = serde_json::from_str(&line.expect("a line")).expect("the line is JSON");
    let expected = [
        ("queue_delay_median_ms", 10.0),
        ("queue_delay_p95_ms", 19.0),
        ("latency_median_ms", 100.0),
        ("latency_p95_ms", 190.0),
    ];
    for (name, value) in expected {
        let read = line["figures"][name].as_f64().expect(name);
        assert!((read - value).abs() < 1e-6, "{name} reads {read}");
    }
}

/// A run's latency ends at the reply's completion and its rate counts a completion at its result's
/// appearance: of a run whose one result appears 1 s behind the acceptance and whose reply
/// completes 3 s behind it, over a window of 2 s from the acceptance, the latency reads 3000 ms and
/// the rate 0.5 a second. Rejects a latency that ends at the appearance, which reads 1000 ms, and a
/// completion counted at its reply, which reads 0 a second; in the runs above the two moments are
/// one.
#[test]
fn the_latency_ends_at_the_reply_and_the_completion_counts_at_the_results_appearance() {
    let dir = TempDir::new();
    let s = Duration::from_secs;
    let mut one = update(&dir, "u-1", Some(Outcome::Completed), 1);
    let accepted = written(&one) - s(1);
    let mut read = times(&one, 10, 1_000);
    read.replied = Some(accepted + s(3));
    one.times = Some(read);
    let line = line(&load_run(vec![one], accepted, accepted + s(2))).expect("a line");
    let line: Value = serde_json::from_str(&line).expect("the line is JSON");
    assert_eq!(line["figures"]["latency_median_ms"], 3_000.0);
    assert_eq!(line["figures"]["verified_per_second"], 0.5);
}

/// The line's function returns the fault, which names the update, laid in `dir`, and no line.
fn faulted(dir: &TempDir, outcome: Option<Outcome>, held: usize) -> Fault {
    let good = update(dir, "u-1", Some(Outcome::Completed), 1);
    let bad = update(dir, "u-2", outcome, held);
    let mut updates = vec![good, bad];
    let now = SystemTime::now();
    for update in &mut updates {
        update.appeared = update.appeared.map(|_| now);
        update.times = Some(Times {
            accepted: now,
            tasks: vec![now],
            completed_tasks: vec![now],
            replied: Some(now),
        });
    }
    line(&load_run(updates, now, now + Duration::from_secs(1))).expect_err("a faulty run")
}

#[test]
fn a_missing_result_is_a_fault_and_no_figure() {
    let dir = TempDir::new();
    assert_eq!(faulted(&dir, None, 0).0, "update u-2: no result");
}

/// The fault names the line that is due, whole, and the file that was read. This case and those
/// below that hold its words reject a refusal that names the target's directory or the result in
/// the place of that file, and one that prints the line without its update's id.
#[test]
fn a_missing_line_of_a_completed_update_is_a_fault_and_no_figure() {
    let dir = TempDir::new();
    let fault = faulted(&dir, Some(Outcome::Completed), 0);
    assert_eq!(
        fault.0,
        format!(
            "update u-2: completed with the line `- Show the count of builds that passed this week \
             (request u-2)` 0 times in {}/u-2/dashboard/dashboard.md, where once is due; the \
             harness lays that file and reads there the line that the example's applier adds",
            dir.path().display()
        )
    );
}

#[test]
fn a_doubled_line_of_a_completed_update_is_a_fault_and_no_figure() {
    let dir = TempDir::new();
    let fault = faulted(&dir, Some(Outcome::Completed), 2);
    assert_eq!(
        fault.0,
        format!(
            "update u-2: completed with the line `- Show the count of builds that passed this week \
             (request u-2)` 2 times in {}/u-2/dashboard/dashboard.md, where once is due; the \
             harness lays that file and reads there the line that the example's applier adds",
            dir.path().display()
        )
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
        update.times = Some(times(update, 10, 100));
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

/// A line of the target that holds the update's line as a part of it is not the update's line:
/// a completed update whose target holds its line only with words behind it and ahead of it has
/// its line 0 times. Rejects an oracle that counts each line holding the update's line.
#[test]
fn a_line_that_holds_the_updates_line_as_a_part_is_not_its_line() {
    let dir = TempDir::new();
    let completed = update(&dir, "u-1", Some(Outcome::Completed), 0);
    let line = &completed.line;
    let text = format!("# Dashboard\n{line} and more\nahead of {line}\n");
    fs::write(&completed.target, text).expect("write the target");
    let fault = record::oracle(&[completed]).expect_err("no line of its own");
    assert_eq!(
        fault.0,
        format!(
            "update u-1: completed with the line `- Show the count of builds that passed this week \
             (request u-1)` 0 times in {}/u-1/dashboard/dashboard.md, where once is due; the \
             harness lays that file and reads there the line that the example's applier adds",
            dir.path().display()
        )
    );
}

/// The oracle asks nothing of a failed update's target: a failed update with no line, or with
/// two, is counted and no fault, and so is one with a directory at its target's name. Rejects an
/// oracle that asks the type of every update's target, which leaves a run with no figure where an
/// update that failed is counted `failed`.
#[test]
fn a_failed_updates_target_is_asked_nothing() {
    let ended = |failed: Update| record::oracle(&[failed]).expect("no fault");
    for held in [0, 2] {
        let dir = TempDir::new();
        let failed = update(
            &dir,
            "u-1",
            Some(Outcome::Failed(Stage::Verification)),
            held,
        );
        assert_eq!(ended(failed)[0], Outcome::Failed(Stage::Verification));
    }
    let dir = TempDir::new();
    let failed = update(&dir, "u-1", Some(Outcome::Failed(Stage::Verification)), 1);
    fs::remove_file(&failed.target).expect("remove the target");
    fs::create_dir(&failed.target).expect("a directory at its name");
    assert_eq!(ended(failed)[0], Outcome::Failed(Stage::Verification));
}

/// A failed update is counted also where its target does not read: with a directory at the
/// target's name, and with none, the oracle gives its outcome and no fault. Rejects an oracle that
/// reads each target ahead of the outcome, which the case above cannot tell from this one, since
/// every target of it reads.
#[test]
fn a_failed_update_whose_target_does_not_read_is_counted_and_no_fault() {
    let dir = TempDir::new();
    let failed = Outcome::Failed(Stage::Application);
    let update = update(&dir, "u-1", Some(failed), 0);
    fs::remove_file(&update.target).expect("remove the target");
    assert_eq!(
        record::oracle(std::slice::from_ref(&update)),
        Ok(vec![failed])
    );
    fs::create_dir(&update.target).expect("a directory at its name");
    assert_eq!(record::oracle(&[update]), Ok(vec![failed]));
}

/// Lays a pipe at `path`.
fn pipe(path: &Path) {
    let made = std::process::Command::new("mkfifo").arg(path).status();
    assert!(made.expect("mkfifo runs").success(), "a pipe");
}

/// The oracle reads an update's own files: a target that is a link to a file outside its
/// directory, a result that is such a link, and a target that is a pipe with no writer are each a
/// fault that names the update, and a target's names the file, where the files that the links lead
/// to would pass. The oracle runs on a thread with a bound, since a read of the pipe does not
/// return. Rejects an oracle that reads what a link leads to, and one that opens the entry ahead of
/// asking its type.
#[test]
fn a_result_or_a_target_that_is_no_regular_file_is_a_fault_of_its_update() {
    let (dir, outside) = (TempDir::new(), TempDir::new());
    let linked = |path: &Path, name: &str| {
        let to = outside.path().join(name);
        fs::rename(path, &to).expect("move the file outside");
        std::os::unix::fs::symlink(to, path).expect("the link to it");
    };
    let laid = |id: &str| update(&dir, id, Some(Outcome::Completed), 1);
    let updates = [laid("u-1"), laid("u-2"), laid("u-3")];
    linked(&updates[0].target, "target");
    linked(&updates[1].result, "result.json");
    fs::remove_file(&updates[2].target).expect("remove the target");
    pipe(&updates[2].target);
    let at = dir.path().display();
    let due = [
        format!("target does not read at {at}/u-1/dashboard/dashboard.md"),
        "result does not read".to_owned(),
        format!("target does not read at {at}/u-3/dashboard/dashboard.md"),
    ];
    for (update, what) in updates.into_iter().zip(due) {
        let (id, (told, read)) = (update.id.clone(), std::sync::mpsc::channel());
        std::thread::spawn(move || told.send(record::oracle(&[update])));
        let read = read.recv_timeout(Duration::from_secs(5));
        let read = read.unwrap_or_else(|_| panic!("the oracle of {id} does not return"));
        let fault = format!("update {id}: its {what}: it is no regular file");
        assert_eq!(read, Err(Fault(fault)));
    }
}

/// An update's files are read from the directories that the run laid: where a link to a directory
/// that holds the same files took the place of one of them since, the run has no line and its
/// fault names the directory and where it resolves now, for the target's directory, for the
/// result's and for one above the instruction's; with each untouched the update counts completed
/// and the instruction has its time. The run's own directory, with which each such path starts, is
/// named as it resolves at its making, so one made through a link is no fault. Rejects a look at
/// the last name alone, the file's or its directory's, a comparison of the path's text with the
/// one laid, which no link changes, and a run's directory named through a link.
#[test]
fn a_directory_of_an_updates_files_that_a_link_replaced_is_a_fault() {
    use std::os::unix::fs::symlink;
    let dir = TempDir::new();
    let at = |name: &str| dir.path().join(name);
    let replace = |name: &str, by: &str| {
        fs::rename(at(name), at(by)).expect("the directory moves");
        symlink(at(by), at(name)).expect("a link in its place");
    };
    let moved = |from: &str, to: &str| {
        let (from, to) = (at(from), at(to));
        format!(
            "does not read: its directory {} resolves to {}",
            from.display(),
            to.display()
        )
    };
    for (id, name, what) in [("u-1", "u-1/dashboard", "target"), ("u-2", "u-2", "result")] {
        let mut update = update(&dir, id, Some(Outcome::Completed), 1);
        update.times = Some(times(&update, 10, 100));
        let end = written(&update);
        let run = load_run(vec![update], end - Duration::from_secs(1), end);
        let whole = line(&run).unwrap_or_else(|fault| panic!("untouched: {fault}"));
        let whole: Value = serde_json::from_str(&whole).expect("the line is JSON");
        assert_eq!(whole["counts"]["completed"], 1, "{whole}");
        replace(name, "moved");
        let fault = format!("update {id}: its {what} {}", moved(name, "moved"));
        let file = at("u-1/dashboard/dashboard.md");
        let read = format!("its target does not read at {}:", file.display());
        let fault = fault.replace("its target does not read:", &read);
        assert_eq!(line(&run), Err(Fault(fault)));
        fs::rename(at("moved"), at(&format!("{id}-was"))).expect("the name is free again");
    }
    fs::create_dir_all(at("assignments/ada")).expect("the instruction's directory");
    let instruction = dir.write("assignments/ada/u-3.md", "");
    let laid = drive::instructed(&instruction).expect("the instruction reads");
    assert!(laid.is_some(), "no instruction");
    replace("assignments", "elsewhere");
    let why = moved("assignments/ada", "elsewhere/ada");
    let fault = format!("the instruction {} {why}", instruction.display());
    assert_eq!(drive::instructed(&instruction), Err(Fault(fault)));
    fs::create_dir(at("real")).expect("a directory");
    symlink("real", at("named")).expect("a link to it");
    let through = at("named/run");
    let work = drive::Workdir::new(through.to_str().expect("UTF-8")).expect("a work directory");
    assert_eq!(work.0, at("real/run"));
}

/// Ahead of the fault of an update the run prints the end of each `output.log` of that update's
/// attempts, laid here as the worker lays them, with the text for `u-1` written by hand. Rejects a
/// build that prints a file's first lines, one that prints every update's files, one that prints
/// each path whole, as the system holds it, and one that hands an escape character through; and, by
/// `u-3`, whose last 4,096 bytes start inside its first line, one that has no bound of bytes. The
/// file of `u-5` is one line of 5,000 letters, of which the last 4,095 and the line feed are due: it
/// rejects a build that cuts at a line's start alone, which prints `its last 0 of 1 lines` and
/// nothing of the file. An update with no directory of attempts, and a fault that names no update,
/// give no text.
#[test]
fn a_fault_of_an_update_shows_the_end_of_each_output_log_of_its_attempts() {
    let dir = TempDir::new();
    let long = |letter: &str| letter.repeat(1_999) + "\n";
    let lines: String = (1..=25).map(|n| format!("line {n}\n")).collect();
    for (path, text) in [
        (
            "u-1/runs/u-1/apply/attempt-1/output.log",
            "the first line\napply.sh: no dashboard at dashboard/status.md\n",
        ),
        ("u-1/runs/u-1/verify/attempt-1/output.log", &lines),
        ("u-1/runs/u-1/verify/attempt-2/output.log", ""),
        (
            "u-1/runs/u-1/verify/attempt-3/output.log",
            "a \u{1b}[2J and a\ttab\n",
        ),
        ("u-2/runs/u-2/apply/attempt-1/output.log", "of u-2\n"),
        ("u-1/runs/u-1/apply/attempt-1/other.log", "of other.log\n"),
        (
            "u-3/runs/u-3/apply/attempt-1/output.log",
            &["a", "b", "c"].map(long).concat(),
        ),
        (
            "u-5/runs/u-5/apply/attempt-1/output.log",
            &("a".repeat(905) + &"b".repeat(4_095) + "\n"),
        ),
    ] {
        let file = dir.path().join(path);
        fs::create_dir_all(file.parent().expect("a parent")).expect("make the attempt");
        dir.write(path, text);
    }
    let shown = |fault: &str| drive::outputs(dir.path(), &Fault(fault.into()));
    let expected = "\
workload: update u-1: u-1/runs/u-1/apply/attempt-1/output.log, its last 2 of 2 lines:
    the first line
    apply.sh: no dashboard at dashboard/status.md
workload: update u-1: u-1/runs/u-1/verify/attempt-1/output.log, its last 20 of 25 lines:
    line 6
    line 7
    line 8
    line 9
    line 10
    line 11
    line 12
    line 13
    line 14
    line 15
    line 16
    line 17
    line 18
    line 19
    line 20
    line 21
    line 22
    line 23
    line 24
    line 25
workload: update u-1: u-1/runs/u-1/verify/attempt-2/output.log, its last 0 of 0 lines:
workload: update u-1: u-1/runs/u-1/verify/attempt-3/output.log, its last 1 of 1 lines:
    a \\u{1b}[2J and a\ttab
";
    assert_eq!(shown("update u-1: it did not complete"), expected);
    let bounded = shown("update u-3: no result");
    let (head, kept) = bounded.split_once('\n').expect("a head line");
    assert_eq!(
        head,
        "workload: update u-3: u-3/runs/u-3/apply/attempt-1/output.log, its last 2 of 3 lines:"
    );
    assert_eq!(kept, format!("    {}    {}", long("b"), long("c")));
    let cut = shown("update u-5: no result");
    let (head, kept) = cut.split_once('\n').expect("a head line");
    assert_eq!(
        head,
        "workload: update u-5: u-5/runs/u-5/apply/attempt-1/output.log, the last 4096 bytes of its last \
         line, of 1 lines:"
    );
    assert_eq!(kept, format!("    {}\n", "b".repeat(4_095)));
    assert_eq!(shown("update u-4: it did not start: refused"), "");
    assert_eq!(shown("the worker ended, exit status: 1"), "");
}

/// The logs of an update's attempts are read in the directory that the run named for them. Where a
/// link took the place of the update's directory, of `runs` or of `runs/<id>`, each leading to a
/// directory outside the run with an `output.log` of its own, one line written by hand names both
/// places and no line of that file is printed; with no link the file's end is. Rejects a build that
/// asks the names at `runs/<id>` and below alone, which prints the outside file's line for the
/// first two.
#[test]
fn the_logs_of_an_update_whose_directory_a_link_replaced_are_not_read() {
    let (dir, outside) = (TempDir::new(), TempDir::new());
    let (run, other) = (dir.path().display(), outside.path().display());
    for (id, replaced) in [
        ("u-1", Some("u-1")),
        ("u-2", Some("u-2/runs")),
        ("u-3", Some("u-3/runs/u-3")),
        ("u-4", None),
    ] {
        for (at, text) in [(&dir, "of the run\n"), (&outside, "of a file outside\n")] {
            let attempt = format!("{id}/runs/{id}/apply/attempt-1");
            fs::create_dir_all(at.path().join(&attempt)).expect("make the attempt");
            at.write(&format!("{attempt}/output.log"), text);
        }
        let due = match replaced {
            Some(name) => {
                let link = dir.path().join(name);
                fs::remove_dir_all(&link).expect("the directory goes");
                std::os::unix::fs::symlink(outside.path().join(name), link).expect("a link");
                format!(
                    "workload: update {id}: {id}/runs/{id} was not read: its directory \
                     {run}/{id}/runs/{id} resolves to {other}/{id}/runs/{id}\n"
                )
            }
            None => format!(
                "workload: update {id}: {id}/runs/{id}/apply/attempt-1/output.log, its last 1 of 1 \
                 lines:\n    of the run\n"
            ),
        };
        let fault = Fault(format!("update {id}: it did not complete"));
        assert_eq!(drive::outputs(dir.path(), &fault), due);
    }
}

/// A recovery run reads the times worked by hand from the kill. Two updates stand open, each
/// with a task a second ahead of the kill: one has its next task 0.2 seconds behind the kill and its
/// result half a second behind, the other its next task 0.3 seconds behind and its result 1.5
/// seconds behind. They give 0.2 s to the first task behind the kill and 1.5 s to the last result. A
/// third update, with its reply completed a second ahead of the kill and so not open at it, has its
/// closing task 0.1 seconds behind the kill, and is the one completion inside an arrival window of
/// 10 seconds that ends at the kill: 0.1 a second. Rejects a first task taken over every task, which
/// is a fault, over every update, which reads 0.1, the latest task in place of the first, which
/// reads 0.3, and the first result in place of the last, which reads 0.5. A run with none open is
/// invalid, and an open update that failed is a fault.
#[test]
fn a_recovery_reads_its_times_from_the_kill_and_needs_its_open_updates_completed() {
    let dir = TempDir::new();
    let mut done = update(&dir, "u-1", Some(Outcome::Completed), 1);
    let kill = written(&done) - Duration::from_millis(500);
    let (s, ms) = (Duration::from_secs, Duration::from_millis);
    done.times = Some(Times {
        accepted: kill - s(2),
        tasks: vec![kill - s(1), kill + ms(200)],
        completed_tasks: vec![kill - s(1), kill + ms(200)],
        replied: Some(written(&done)),
    });
    let mut later = update(&dir, "u-2", Some(Outcome::Completed), 1);
    later.appeared = Some(kill + Duration::from_millis(1_500));
    later.times = Some(Times {
        accepted: kill - s(1),
        tasks: vec![kill - s(1), kill + ms(300)],
        completed_tasks: vec![kill - s(1), kill + ms(300)],
        replied: Some(written(&later)),
    });
    let mut failed = update(&dir, "u-3", Some(Outcome::Failed(Stage::Application)), 0);
    failed.times = Some(times(&failed, 10, 1_500));
    // An update that was not open at the kill: its closing task behind the kill is no task of
    // the recovery.
    let mut closed = update(&dir, "u-4", Some(Outcome::Completed), 1);
    closed.appeared = Some(kill - s(1));
    closed.times = Some(Times {
        accepted: kill - s(3),
        tasks: vec![kill - s(2), kill + ms(100)],
        completed_tasks: vec![kill - s(2), kill + ms(100)],
        replied: Some(kill - s(1)),
    });
    let window = Window {
        start: kill - s(10),
        end: kill,
    };
    let run = |updates: Vec<Update>, open: Vec<usize>| Run {
        example: EXAMPLE.into(),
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
    assert!((figure("recovery_first_task_s") - 0.2).abs() < 1e-9);
    assert!((figure("recovery_last_result_s") - 1.5).abs() < 1e-9);
    assert_eq!(figure("verified_per_second"), 0.1);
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

/// A recovery counts no result as one of an update open at the kill that appeared ahead of the
/// kill by more than the files' tick, 20 ms by the kernel's rule: two ticks of 10 ms, since the
/// coarse clock keeps what is left of a tick. Of two updates open at it the later one's result
/// stands 1.5 s behind; the other's half a second ahead, and 21 ms ahead, is the run's fault,
/// whichever of the two the run lists first, and at the kill itself, 19 ms ahead and 20 ms ahead, has
/// its line, with 1.5 s to the last result. A lone open update whose result stands 20 ms
/// ahead reads as one at the kill, 0 s. The arrivals ended a second ahead of the kill. Rejects a
/// line that holds the latest result alone to the kill, which counts the early one as open at the
/// kill and among the verified completions, one that holds the first open update alone to the
/// kill, one that holds a result to the arrivals' end, and one that allows no tick or one alone,
/// which refuses a result of the kill's own moment.
#[test]
fn a_recovery_with_an_open_result_ahead_of_its_kill_is_a_fault_and_no_figure() {
    let (ms, s) = (Duration::from_millis, Duration::from_secs);
    let dir = TempDir::new();
    let open = |id: &str| update(&dir, id, Some(Outcome::Completed), 1);
    let (early, late) = (open("u-1"), open("u-2"));
    let kill = written(&early);
    // The update with its result at `appeared` and a task that a worker completed 0.1 s behind
    // the kill.
    let at = |update: &Update, appeared: SystemTime| {
        let mut update = update.clone();
        update.appeared = Some(appeared);
        update.times = Some(Times {
            accepted: kill - s(2),
            tasks: vec![kill + ms(100)],
            completed_tasks: vec![kill + ms(100)],
            replied: Some(kill + s(2)),
        });
        update
    };
    let run = |updates: Vec<Update>| {
        let window = Window {
            start: kill - s(10),
            end: kill - s(1),
        };
        let open = (0..updates.len()).collect();
        let line = line(&Run {
            example: EXAMPLE.into(),
            parameters: json!({}),
            kind: Kind::Recovery { window, kill, open },
            updates,
            figures: Map::new(),
        });
        line.map(|line| {
            let line: Value = serde_json::from_str(&line).expect("the line is JSON");
            let last = line["figures"]["recovery_last_result_s"].as_f64();
            (line["counts"]["open_at_kill"].as_u64(), last)
        })
    };
    let two = |ahead: Duration| run(vec![at(&early, kill - ahead), at(&late, kill + ms(1_500))]);
    let fault = "update u-1: open at the kill, its result appeared ahead of it";
    for ahead in [ms(500), ms(21)] {
        assert_eq!(two(ahead), Err(Fault(fault.into())), "{ahead:?} ahead");
    }
    let listed_last = run(vec![
        at(&late, kill + ms(1_500)),
        at(&early, kill - ms(500)),
    ]);
    assert_eq!(listed_last, Err(Fault(fault.into())), "listed last");
    for ahead in [ms(0), ms(19), ms(20)] {
        assert_eq!(two(ahead), Ok((Some(2), Some(1.5))), "{ahead:?} ahead");
    }
    let alone = run(vec![at(&early, kill - ms(20))]);
    assert_eq!(alone, Ok((Some(1), Some(0.0))));
}

/// A result whose time stands ahead of its update's acceptance, or behind its reply's completion,
/// leaves the run with no figure, as a step of the wall clock between the two sets it; so does a
/// pair of times the clocks reversed, as a first task ahead of the acceptance, where the line
/// would read a delay of 0. A result at its reply's completion, as the reply links it ahead of
/// its end, has its figures. A first task 1 ms ahead of the acceptance or 1 ms behind the reply is
/// that fault in an `idle` and in a `recovery` run as well, which read no delay. Rejects a line that
/// takes the result's time unchecked against its history, one that reads a reversed pair as 0, and
/// one that holds a pair in the scenario alone whose figure reads it.
#[test]
fn a_result_or_a_task_out_of_its_historys_order_is_a_fault_and_no_figure() {
    let dir = TempDir::new();
    let mut one = update(&dir, "u-1", Some(Outcome::Completed), 1);
    one.times = Some(times(&one, 10, 100));
    let now = written(&one);
    let (ms, second) = (Duration::from_millis, Duration::from_secs(1));
    let window = Window {
        start: now,
        end: now + second,
    };
    let run_as = |one: &Update, kind: Kind| {
        let mut run = load_run(vec![one.clone()], now, now + second);
        run.kind = kind;
        line(&run)
    };
    let run = |one: &Update| run_as(one, Kind::Load(window));
    assert!(run(&one).is_ok(), "a result at its reply");
    let outside =
        "update u-1: its result appeared outside its history, ahead of its acceptance or \
                   behind its reply";
    for moved in [now - Duration::from_secs(1), now + Duration::from_millis(1)] {
        let mut moved_one = one.clone();
        moved_one.appeared = Some(moved);
        assert_eq!(run(&moved_one).expect_err("out of its history").0, outside);
    }
    let mut reversed = one.clone();
    let accepted = reversed.times.as_ref().expect("times").accepted;
    let recovery = || Kind::Recovery {
        window,
        kill: now - ms(50),
        open: vec![0],
    };
    for first in [accepted - ms(1), now + ms(1)] {
        reversed.times.as_mut().expect("times").tasks[0] = first;
        for kind in [Kind::Load(window), Kind::Idle, recovery()] {
            let name = kind.name();
            let fault = run_as(&reversed, kind).expect_err(name);
            assert_eq!(fault.0, "update u-1: its times stand reversed", "{name}");
        }
    }
    assert!(run_as(&one, recovery()).is_ok(), "in order, recovery");
}

/// A file's appearance at its name is read from its change time, which its link into place sets,
/// and not from its modification time, which stands at its writing ahead of its sync and its
/// link: a file whose modification time is set an hour back appeared at or behind the moment
/// the test took ahead of its writing. Rejects a reading of the modification time.
#[test]
fn a_files_appearance_is_its_change_time_and_not_its_modification_time() {
    let dir = TempDir::new();
    let ahead = SystemTime::now() - Duration::from_secs(1);
    let path = dir.write("result.json", "{}");
    let file = fs::File::options()
        .write(true)
        .open(&path)
        .expect("the file");
    file.set_modified(ahead - Duration::from_secs(3_600))
        .expect("its modification time");
    let appeared = drive::appeared(&path).expect("its appearance");
    assert!(appeared >= ahead, "{appeared:?} stands ahead of {ahead:?}");
}

/// An instruction is a regular file at its own name: a directory, a link to a file and a pipe
/// there are an error that is not "not found", and so a fault of the run, where no entry is "not
/// found" and a file gives its change time. Rejects a read that follows the name to another file
/// or takes the time of whatever stands there, under which the owner answers what no worker laid.
#[test]
fn an_instruction_that_is_no_regular_file_is_a_fault() {
    use std::os::unix::fs::MetadataExt;
    let dir = TempDir::new();
    let at = |name: &str| dir.path().join(name);
    let absent = drive::appeared(&at("absent")).expect_err("no entry");
    assert_eq!(absent.kind(), std::io::ErrorKind::NotFound);
    let file = dir.write("file", "");
    let read = fs::symlink_metadata(&file).expect("the file's record");
    let changed = Duration::new(read.ctime() as u64, read.ctime_nsec() as u32);
    let laid = drive::appeared(&file).expect("its appearance");
    assert_eq!(laid, SystemTime::UNIX_EPOCH + changed);
    fs::create_dir(at("directory")).expect("a directory");
    std::os::unix::fs::symlink(&file, at("link")).expect("a link to the file");
    pipe(&at("pipe"));
    for path in ["directory", "link", "pipe"].map(at) {
        let error = drive::appeared(&path).expect_err("no regular file");
        assert_ne!(error.kind(), std::io::ErrorKind::NotFound, "{path:?}");
        let fault = format!(
            "the instruction {} does not read: it is no regular file",
            path.display()
        );
        assert_eq!(drive::instructed(&path), Err(Fault(fault)));
    }
}

/// A former holder's path that holds the notice of this request gives the scripted owner no
/// appearance of an instruction and no answer due, though the notice's link into place moved the
/// path's change time; the same path with the holder's instruction gives both, the answer 100 ms
/// behind the appearance. The two files are the runtime's own texts. Rejects an owner that takes
/// any file at a holder's path for its instruction, which answers in a former holder's name.
#[test]
fn a_former_holders_notice_is_no_instructions_appearance_and_is_owed_no_answer() {
    use factory_runtime::update::{assignment_instruction, moved_notice, Request, Terms};
    let request = Request::read(&common::example("request.json")).expect("the example's request");
    let terms = Terms {
        accepted_at: SystemTime::UNIX_EPOCH + Duration::from_secs(1_000),
        successor: "lin".to_owned(),
        answer_by: true,
        former: None,
    };
    let dir = TempDir::new();
    let after = Duration::from_millis(100);
    let read = |text: &str| {
        let path = dir.write("ada.md", text);
        let stands = drive::appeared(&path).expect("its change time");
        let read = (drive::instructed(&path), drive::comes_due(&path, after));
        (read, stands)
    };
    let (noticed, _) = read(&moved_notice(&request, "ada", 2, &terms));
    assert_eq!(noticed, (Ok(None), Ok(None)), "the notice");
    let (instructed, at) = read(&assignment_instruction(&request, "ada", 1, &terms));
    let both = (Ok(Some(at)), Ok(Some(at + after)));
    assert_eq!(instructed, both, "the instruction");
}

/// The drift of the wall clock from the monotonic clock between two readings, by values worked
/// by hand: a wall clock that went 1 s while the monotonic clock went 1 s drifted none, one that
/// went 1.5 s drifted 0.5 s, one that went 0.5 s drifted 0.5 s, and one that went 0.2 s back
/// drifted 1.2 s. Rejects a drift that takes a wall clock gone back as gone none.
#[test]
fn the_wall_clocks_drift_is_read_against_the_monotonic_clock_either_way() {
    let (s, ms) = (Duration::from_secs, Duration::from_millis);
    let at = SystemTime::UNIX_EPOCH + s(1_000);
    assert_eq!(rules::drift(s(1), at, at + s(1)), Duration::ZERO);
    assert_eq!(rules::drift(s(1), at, at + ms(1_500)), ms(500));
    assert_eq!(rules::drift(s(1), at, at + ms(500)), ms(500));
    assert_eq!(rules::drift(s(1), at, at - ms(200)), ms(1_200));
}

/// The watch of the clocks, on a made clock, finds a step of the wall clock of a second between
/// two readings and leaves the run with no figure, where a made clock whose two halves go
/// together passes. Rejects a watch that compares the clocks over the whole run alone, which a
/// step and its way back pass.
#[test]
fn a_step_of_the_wall_clock_over_a_run_leaves_it_with_no_figure() {
    use std::time::Instant;
    // A made clock that goes 100 ms a reading on both halves, its wall clock stepped a second
    // forward at the third reading and back at the sixth where `step` is set.
    let made = |step: bool| {
        let (start, wall) = (
            Instant::now(),
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_000),
        );
        let mut readings = 0u32;
        move || {
            readings += 1;
            let gone = Duration::from_millis(100) * readings;
            let stepped = step && (3..6).contains(&readings);
            let wall = wall + gone + Duration::from_secs(u64::from(stepped));
            (start + gone, wall)
        }
    };
    let watch = drive::Clocks::watch(made(false));
    std::thread::sleep(Duration::from_millis(350));
    assert_eq!(watch.check(), Ok(()));
    let watch = drive::Clocks::watch(made(true));
    std::thread::sleep(Duration::from_millis(750));
    let fault = watch.check().expect_err("a step");
    assert!(
        fault
            .0
            .starts_with("the host's wall clock moved 1000 ms apart"),
        "{fault}"
    );
}

/// A run of arrivals is invalid where the server accepted an update more than the bound behind
/// its moment, counted from the arrival window's start: at 4 a second, acceptances 0, 260, 610
/// and 1000 ms behind the start stand 0, 10, 110 and 250 ms behind their moments, so the third
/// is late by 110 ms; acceptances 100 ms behind each moment, at the bound, are not. The delays
/// count from the acceptance, so a start held back in the client ahead of its request is late.
/// Rejects a check that reads the moment a start was issued, ahead of the client, which a start
/// held back inside the client passes.
#[test]
fn a_start_accepted_past_the_bound_behind_its_moment_makes_the_run_invalid() {
    let dir = TempDir::new();
    let start = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
    let ms = Duration::from_millis;
    let run = |accepted: [u64; 4]| {
        let updates: Vec<Update> = (1..=4)
            .zip(accepted)
            .map(|(n, at)| {
                let mut one = update(&dir, &format!("u-{n}-{at}"), None, 0);
                let accepted = start + ms(at);
                one.times = Some(Times {
                    accepted,
                    tasks: vec![accepted],
                    completed_tasks: vec![accepted],
                    replied: Some(accepted),
                });
                one
            })
            .collect();
        record::accepted_late(&updates, start, ms(250))
    };
    let fault = run([0, 260, 610, 1000]).expect_err("a start accepted late");
    assert_eq!(
        fault.0,
        "update u-3-610: accepted 110 ms behind its moment, past the bound of 100 ms; the run is \
         invalid"
    );
    assert_eq!(run([100, 350, 600, 850]), Ok(()));
}

/// A result must appear by the grace behind its request's deadline counted from its update's
/// acceptance, in every scenario alike: with a deadline of 120 seconds and the grace of 60, a
/// result 180 seconds behind its acceptance has its figures, and one 180.001 seconds behind
/// leaves a `load` run and an `idle` run with none, though the wait saw it. The `idle` line holds
/// no verified completions a second, since `idle` has no arrival window. Rejects a run that
/// takes every result its wait saw, as one first linked behind the grace's end and seen by the
/// poll behind it, a grace counted from another moment in one scenario than in another, and an
/// `idle` line that carries a rate over no window.
#[test]
fn a_result_that_appeared_past_the_grace_leaves_the_run_with_no_figure() {
    let dir = TempDir::new();
    let mut one = update(&dir, "u-1", Some(Outcome::Completed), 1);
    let now = written(&one);
    let run = |one: &Update, kind: Kind| {
        let mut run = load_run(vec![one.clone()], now, now + Duration::from_secs(1));
        run.kind = kind;
        line(&run)
    };
    let load = || {
        Kind::Load(Window {
            start: now,
            end: now + Duration::from_secs(1),
        })
    };
    one.times = Some(times(&one, 10, 180_000));
    assert!(run(&one, load()).is_ok(), "at the grace's end");
    let idle = run(&one, Kind::Idle).expect("at the grace's end, idle");
    assert!(!idle.contains("verified_per_second"), "{idle}");
    one.times = Some(times(&one, 10, 180_001));
    let past = "update u-1: its result appeared past the grace of 60 seconds behind its deadline, \
                counted from its acceptance; the run is invalid";
    assert_eq!(run(&one, load()).expect_err("past the grace").0, past);
    assert_eq!(
        run(&one, Kind::Idle).expect_err("past the grace, idle").0,
        past
    );
}

/// The warm update is held to its history and to the grace as any update of a run is: with a
/// deadline of 120 s and the grace of 60 s, a result 180 s behind its acceptance passes and one a
/// millisecond later is past the grace; one whose history records no completion of its reply, and
/// one whose result appeared a second ahead of its acceptance, are faults. Rejects a warm update
/// that is held to its outcome and to its workflow's close alone, which passes each of the three.
#[test]
fn the_warm_update_is_held_to_its_history_and_to_the_grace_from_its_acceptance() {
    let dir = TempDir::new();
    let warm = |latency_ms| {
        let mut warm = update(&dir, "warm", Some(Outcome::Completed), 1);
        warm.times = Some(times(&warm, 10, latency_ms));
        warm
    };
    assert_eq!(drive::warmed(warm(180_000)), Ok(()));
    let past =
        "update warm: its result appeared past the grace of 60 seconds behind its deadline, \
                counted from its acceptance; the run is invalid";
    assert_eq!(drive::warmed(warm(180_001)), Err(Fault(past.into())));
    let mut unreplied = warm(100);
    unreplied.times.as_mut().expect("times").replied = None;
    let none = "update warm: no reply in its history";
    assert_eq!(drive::warmed(unreplied), Err(Fault(none.into())));
    let mut early = warm(100);
    let accepted = early.times.as_ref().expect("times").accepted;
    early.appeared = Some(accepted - Duration::from_secs(1));
    let fault = drive::warmed(early).expect_err("a result ahead of its acceptance");
    let outside = "update warm: its result appeared outside its history";
    assert!(fault.0.starts_with(outside), "{fault}");
}

/// The events of a made history, each typed and with its attributes as the server records them.
mod made {
    use std::time::{Duration, SystemTime};
    use temporalio_common::protos::temporal::api::common::v1::ActivityType;
    use temporalio_common::protos::temporal::api::enums::v1::EventType;
    use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;
    pub use temporalio_common::protos::temporal::api::history::v1::HistoryEvent;
    use temporalio_common::protos::temporal::api::history::v1::*;

    /// The moment `ms` behind 1000 s of the epoch, where each made history starts.
    pub fn at(ms: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_millis(1_000_000 + ms)
    }

    /// The event `event_id` at the moment `ms`.
    pub fn event(event_id: i64, ms: u64, attributes: Attributes) -> HistoryEvent {
        let kind = match &attributes {
            Attributes::ActivityTaskScheduledEventAttributes(_) => EventType::ActivityTaskScheduled,
            Attributes::ActivityTaskStartedEventAttributes(_) => EventType::ActivityTaskStarted,
            Attributes::ActivityTaskCompletedEventAttributes(_) => EventType::ActivityTaskCompleted,
            Attributes::ActivityTaskFailedEventAttributes(_) => EventType::ActivityTaskFailed,
            Attributes::ActivityTaskCanceledEventAttributes(_) => EventType::ActivityTaskCanceled,
            Attributes::ActivityTaskTimedOutEventAttributes(_) => EventType::ActivityTaskTimedOut,
            other => panic!("no event of an activity: {other:?}"),
        };
        HistoryEvent {
            event_id,
            event_time: Some(at(ms).into()),
            event_type: kind as i32,
            attributes: Some(attributes),
            ..Default::default()
        }
    }

    /// The scheduling of the activity `name`, with a start-to-close timeout of `timeout` seconds
    /// where one is given.
    pub fn scheduled(name: &str, timeout: Option<u64>) -> Attributes {
        let timeout = timeout.map(Duration::from_secs);
        Attributes::ActivityTaskScheduledEventAttributes(ActivityTaskScheduledEventAttributes {
            activity_type: Some(ActivityType { name: name.into() }),
            start_to_close_timeout: timeout.and_then(|timeout| timeout.try_into().ok()),
            ..Default::default()
        })
    }

    /// The start of the attempt `attempt` of the activity that the event `of` scheduled.
    pub fn started(of: i64, attempt: i32) -> Attributes {
        Attributes::ActivityTaskStartedEventAttributes(ActivityTaskStartedEventAttributes {
            scheduled_event_id: of,
            attempt,
            ..Default::default()
        })
    }

    /// The completion of the activity that the event `of` scheduled.
    pub fn completed(of: i64) -> Attributes {
        Attributes::ActivityTaskCompletedEventAttributes(ActivityTaskCompletedEventAttributes {
            scheduled_event_id: of,
            ..Default::default()
        })
    }

    /// The failure that a worker reported of the activity that the event `of` scheduled.
    pub fn failed(of: i64) -> Attributes {
        Attributes::ActivityTaskFailedEventAttributes(ActivityTaskFailedEventAttributes {
            scheduled_event_id: of,
            ..Default::default()
        })
    }

    /// The cancellation of the activity that the event `of` scheduled.
    pub fn canceled(of: i64) -> Attributes {
        Attributes::ActivityTaskCanceledEventAttributes(ActivityTaskCanceledEventAttributes {
            scheduled_event_id: of,
            ..Default::default()
        })
    }

    /// The server's timeout of the activity that the event `of` scheduled.
    pub fn timed_out(of: i64) -> Attributes {
        Attributes::ActivityTaskTimedOutEventAttributes(ActivityTaskTimedOutEventAttributes {
            scheduled_event_id: of,
            ..Default::default()
        })
    }
}

/// An answer that did not go is a fault of the run whatever became of its update, as one that
/// failed on its way under load while a handoff gave the update its result by the successor's
/// answer; only the server's refusal of an answer to a workflow whose history records its close,
/// by any of the six events that close one, owes nothing. Rejects an owner that forgives a failed
/// answer where the update has its result, one that forgives every `NotFound`, as one to a
/// workflow that the server does not know, and one that reads a completion alone as a close.
#[test]
fn an_answer_that_did_not_go_is_a_fault_and_one_to_a_closed_workflow_is_none() {
    use temporalio_client::errors::WorkflowInteractionError;
    use temporalio_client::tonic::Status;
    use temporalio_common::protos::temporal::api::enums::v1::EventType;
    let of = |kinds: &[EventType]| -> Result<Vec<made::HistoryEvent>, String> {
        let event = |kind: &EventType| made::HistoryEvent {
            event_type: *kind as i32,
            ..Default::default()
        };
        Ok(kinds.iter().map(event).collect())
    };
    let open = of(&[EventType::WorkflowExecutionStarted]);
    let closed = of(&[
        EventType::WorkflowExecutionStarted,
        EventType::WorkflowExecutionCompleted,
    ]);
    let overloaded = Err(WorkflowInteractionError::Rpc(Status::unavailable(
        "overloaded",
    )));
    let refused = Err(WorkflowInteractionError::NotFound(Status::not_found(
        "workflow execution already completed",
    )));
    let failure = |sent, history| drive::answer_failed("u-1", "ada", sent, history);
    let prefix = "update u-1: the answer of ada did not go: ";
    let why = failure(&overloaded, &closed).expect("a fault");
    assert!(why.starts_with(prefix), "{why}");
    assert_eq!(failure(&refused, &closed), None);
    for close in [
        EventType::WorkflowExecutionFailed,
        EventType::WorkflowExecutionTimedOut,
        EventType::WorkflowExecutionCanceled,
        EventType::WorkflowExecutionTerminated,
        EventType::WorkflowExecutionContinuedAsNew,
    ] {
        let ended = of(&[EventType::WorkflowExecutionStarted, close]);
        let forgiven = drive::answer_failed("u-1", "ada", &refused, &ended);
        assert_eq!(forgiven, None, "{close:?}");
    }
    assert_eq!(failure(&Ok(()), &open), None);
    let why = failure(&refused, &open).expect("no close recorded");
    assert!(why.starts_with(prefix), "{why}");
    assert!(why.ends_with("its history records no close"), "{why}");
    let why = failure(&refused, &Err("no server".into())).expect("no history");
    assert!(
        why.ends_with("its history does not read: no server"),
        "{why}"
    );
}

/// The join of the answers waits for an answer that a pass of the owner has decided on and not
/// yet started: while the pass is held in its call of the send, ahead of the answer's task, the
/// join has not returned, and once the send goes on and fails 50 ms later, its failure is the
/// join's. An instruction that stands and does not read, a link to itself, is the join's fault as
/// well, by the owner's next look. Rejects a join that takes the answers registered so far with no
/// regard to a pass at work, or ahead of the pass's lock, under which the run's line is made ahead
/// of that answer's failure, and an owner that drops the fault of an instruction's read, under
/// which the run owes that answer nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_join_of_the_answers_waits_for_one_that_a_pass_has_decided_on() {
    use std::sync::mpsc;
    let dir = TempDir::new();
    let open = update(&dir, "u-1", None, 0);
    let instruction = dir.write("instruction.md", "");
    let (deciding, decided) = mpsc::channel();
    let (go, held) = mpsc::channel::<()>();
    let owner = drive::Owner::start(move |id, name| {
        let _ = deciding.send(());
        let _ = held.recv_timeout(Duration::from_secs(10));
        async move {
            tokio::time::sleep(Duration::from_millis(50)).await;
            Some(format!("{id}: the answer of {name} failed"))
        }
    });
    owner.owe(&open, "ada", &instruction, Duration::ZERO);
    let limit = Duration::from_secs(5);
    decided.recv_timeout(limit).expect("a pass that decides");
    let join = tokio::spawn(async move { owner.settled().await });
    std::thread::sleep(Duration::from_millis(100));
    assert!(!join.is_finished(), "the join passed the held answer by");
    go.send(()).expect("the pass waits");
    let fault = join.await.expect("the join").expect_err("a failed answer");
    assert_eq!(fault.0, "u-1: the answer of ada failed");
    let owner = drive::Owner::start(|_, _| async { None });
    let itself = dir.path().join("itself");
    std::os::unix::fs::symlink("itself", &itself).expect("a link to itself");
    owner.owe(&open, "ada", &itself, Duration::ZERO);
    let deadline = std::time::Instant::now() + limit;
    let fault = loop {
        if let Err(fault) = owner.settled().await {
            break fault.0;
        }
        let looked = std::time::Instant::now() < deadline;
        assert!(looked, "the owner kept no fault of the instruction's read");
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    let named = format!("the instruction {} does not read: ", itself.display());
    assert!(fault.starts_with(&named), "{fault}");
}

/// A pass of the recovery's settle ends the run where the owner has a failure, and lets the kill
/// go only where no activity of any update is open. Of two updates the first waits on its owner,
/// its instruction laid at 1 s and its answer due. The second, its reply completed at 2 s with a
/// verification scheduled at 1 s and not ended, holds the kill back; with that verification
/// completed at 3 s nothing does. The first holds it back where its answer went or is not due, or
/// its history does not read, or while a second assignment of it, a handoff's, scheduled at 2 s,
/// is open. Rejects a settle that passes a replied update whatever else of it runs, which kills a
/// worker at work, one that reads an open activity of a replied update alone, and one that reads
/// no failure of the owner.
#[test]
fn a_settles_pass_reads_the_owners_failure_and_passes_no_update_with_an_activity_open() {
    use made::{completed, event, scheduled};
    let seen = |id: &str, history| drive::Seen {
        id: id.into(),
        history,
        answered: false,
        due: true,
    };
    let laid = [
        event(5, 0, scheduled("Activities::assign", Some(60))),
        event(7, 1_000, completed(5)),
    ];
    let mut replied = vec![
        event(9, 1_000, scheduled("Activities::verify", Some(60))),
        event(11, 1_000, scheduled("Activities::reply", Some(60))),
        event(13, 2_000, completed(11)),
    ];
    let waits = || seen("u-1", Ok(laid.to_vec()));
    let pass = |seen: &[drive::Seen]| drive::unsettled(None, seen, made::at(4_000));
    let open = |id: &str| {
        let why =
            "its instruction is not laid, an activity is open, or an answer went or is not due";
        Ok(Some(format!("update {id}: {why}")))
    };
    let runs = pass(&[waits(), seen("u-2", Ok(replied.clone()))]);
    assert_eq!(runs, open("u-2"), "a verification runs");
    replied.push(event(15, 3_000, completed(9)));
    let settled = [waits(), seen("u-2", Ok(replied))];
    assert_eq!(pass(&settled), Ok(None));
    let failed = drive::unsettled(Some("no answer".into()), &settled, made::at(4_000));
    assert_eq!(failed, Err(Fault("no answer".into())));
    let (mut went, mut early) = (waits(), waits());
    went.answered = true;
    early.due = false;
    assert_eq!(pass(&[went]), open("u-1"), "its answer went");
    assert_eq!(pass(&[early]), open("u-1"), "its answer is not due");
    let mut handed = laid.to_vec();
    handed.push(event(9, 2_000, scheduled("Activities::assign", Some(60))));
    let handed = pass(&[seen("u-1", Ok(handed))]);
    assert_eq!(handed, open("u-1"), "a handoff's assignment runs");
    let unread = pass(&[seen("u-1", Err("no server".into()))]);
    let why = "update u-1: its history does not read: no server";
    assert_eq!(unread, Ok(Some(why.into())));
}

/// An instruction's time is its file's change time, and its answer comes due the owner's delay of
/// 1.5 s behind that time; neither is where no entry stands at the name. A name below a plain
/// file, a link to itself and a link to a name that does not stand are faults that name the file.
/// Rejects a rule that takes every error as an instruction not laid, under which the owner owes
/// nothing, one that takes a link that leads nowhere so by the error's kind, and one that has the
/// answer due at the instruction's appearance.
#[test]
fn an_instruction_that_does_not_read_is_a_fault_and_one_not_laid_is_none() {
    use std::os::unix::fs::symlink;
    let dir = TempDir::new();
    let (delay, instruction) = (Duration::from_millis(1_500), dir.path().join("u-1.md"));
    assert_eq!(drive::comes_due(&instruction, delay), Ok(None));
    let below = dir.path().join("ada/u-1.md");
    assert_eq!(drive::instructed(&below), Ok(None), "no directory yet");
    fs::write(&instruction, "").expect("the instruction");
    let laid = drive::appeared(&instruction).expect("its change time");
    assert_eq!(drive::instructed(&instruction), Ok(Some(laid)));
    let due = drive::comes_due(&instruction, delay);
    assert_eq!(due, Ok(Some(laid + delay)));
    let (itself, nowhere) = (dir.path().join("itself"), dir.path().join("nowhere"));
    symlink("itself", &itself).expect("a link to itself");
    symlink("absent", &nowhere).expect("a link to no entry");
    for path in [instruction.join("u-1.md"), itself, nowhere] {
        let fault = drive::comes_due(&path, delay).expect_err("a fault");
        let named = format!("the instruction {} does not read: ", path.display());
        assert!(fault.0.starts_with(&named), "{fault}");
    }
}

/// The answers owed to an update are due where an instruction is laid and the answer to every laid
/// one is due: with none laid they are not; one that comes due at the moment of the look is, and
/// one a millisecond behind it is not; of two, the second not yet due keeps the first back, in
/// either order. Rejects a rule that takes one due answer for all, under which the recovery's kill
/// falls inside the owner's delay behind a handoff's instruction, and one that takes no
/// instruction laid as due.
#[test]
fn an_update_is_due_where_an_answer_is_laid_and_every_laid_one_is_due() {
    let (now, ms) = (made::at(5_000), Duration::from_millis(1));
    assert!(!drive::all_due(&[], now), "none laid");
    assert!(drive::all_due(&[now], now), "due at the look");
    assert!(!drive::all_due(&[now + ms], now), "a millisecond ahead");
    assert!(drive::all_due(&[now - ms, now], now), "both due");
    for laid in [[now, now + ms], [now + ms, now]] {
        assert!(!drive::all_due(&laid, now), "one of two");
    }
}

/// The idle window's end, with the meter's bound of 50 ms behind it, stands ahead of both of the
/// request's deadlines, counted from the acceptance: a window that ends 60.030 s behind it is a
/// fault with either deadline at 60.080 s, which the fault names, and stands with it at 60.081 s.
/// Rejects a check of one deadline alone, one that leaves the bound out, and one that takes a
/// deadline at the bound's end as behind it.
#[test]
fn an_idle_window_that_reaches_a_deadline_is_refused_by_the_deadlines_name() {
    let (ms, accepted) = (Duration::from_millis, made::at(0));
    let window = |duty, deadline| {
        let (end, bound) = (accepted + ms(60_030), ms(50));
        drive::ahead_of_deadlines(accepted, end, bound, ms(duty), ms(deadline))
    };
    let fault = |name: &str| {
        Err(Fault(format!(
            "update idle: the window's end, with the bound of 50 ms behind it, does not stand \
             ahead of the {name}, 60.08 s behind the acceptance; the run is invalid"
        )))
    };
    assert_eq!(window(60_080, 160_000), fault("duty deadline"));
    assert_eq!(window(160_000, 60_080), fault("deadline"));
    assert_eq!(window(60_081, 160_000), Ok(()));
    assert_eq!(window(160_000, 60_081), Ok(()));
}

/// The run's worker runs on a copy of the example's whole directory, so a script finds what
/// stands beside it: an applier that loads a helper by its own path, from a directory below it,
/// and reads a file by a link beside it, runs from the run's directory by the path
/// `example/apply.sh`, as the worker calls it, and prints the helper's word and the file's.
/// Rejects a copy of the two entry scripts alone, under which the helper is not found.
#[test]
fn the_worker_runs_on_a_copy_of_the_examples_whole_directory() {
    use std::os::unix::fs::PermissionsExt;
    let (example, run) = (TempDir::new(), TempDir::new());
    let apply = "#!/bin/sh\nset -eu\nhere=$(dirname \"$0\")\n. \"$here/lib/helper.sh\"\n\
                 printf '%s %s\\n' \"$(word)\" \"$(cat \"$here/data\")\"\n";
    let path = example.write("apply.sh", apply);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("its mode");
    example.write("verify.sh", "#!/bin/sh\nexit 0\n");
    fs::create_dir(example.path().join("lib")).expect("a directory of the example");
    example.write("lib/helper.sh", "word() { echo helped; }\n");
    example.write("data.txt", "read\n");
    std::os::unix::fs::symlink("data.txt", example.path().join("data")).expect("a link");
    let copy = run.path().join("example");
    drive::copy_example(example.path(), &copy).expect("the copy");
    let mode = fs::metadata(copy.join("apply.sh")).expect("the copy's applier");
    assert_eq!(mode.permissions().mode() & 0o777, 0o755);
    let ran = std::process::Command::new("sh")
        .arg("example/apply.sh")
        .current_dir(run.path())
        .output()
        .expect("the applier runs");
    let said = String::from_utf8_lossy(&ran.stderr);
    assert!(ran.status.success(), "{said}");
    assert_eq!(String::from_utf8_lossy(&ran.stdout), "helped read\n");
}

/// A copy of the example into a directory inside it is refused ahead of the copy, also where the
/// example is named by a link to it or the run's directory by a link that leads into it, and lays
/// nothing there; one into a directory whose name starts with the example's goes. Rejects a walk
/// that meets its own copy, which lays it again below itself until a path is too long, and a
/// comparison of the paths' text.
#[test]
fn a_copy_into_the_examples_own_directory_is_refused() {
    let dir = TempDir::new();
    let (example, named) = (dir.path().join("example"), dir.path().join("named"));
    let (inside, beside) = (example.join("scratch/run"), dir.path().join("example-run"));
    for made in [&inside, &beside] {
        fs::create_dir_all(made).expect("a run's directory");
    }
    std::os::unix::fs::symlink(&example, &named).expect("a link to the example");
    let through = dir.path().join("through");
    std::os::unix::fs::symlink(&inside, &through).expect("a link to the run's directory");
    for (from, to) in [(&example, &inside), (&named, &inside), (&example, &through)] {
        let refused = drive::copy_example(from, &to.join("example"));
        let why = refused.expect_err("a copy into the example").to_string();
        assert_eq!(why, "the run's directory stands inside the example's");
        let laid = fs::read_dir(&inside).expect("the run's directory").count();
        assert_eq!(laid, 0, "the refusal laid an entry");
    }
    drive::copy_example(&example, &beside.join("example")).expect("a copy beside the example");
}

/// A relative link that leads out of the example leads to the same place from the run's copy: an
/// example whose `apply.sh` is the link `../shared/apply.sh` runs from the copy, which stands at
/// another depth, and prints "applied"; a relative link to a file of the example, one that steps
/// down into it and back up, and one to no entry stay as they read. Rejects a copy that lays every
/// link as it reads, from which `sh` finds no applier, one that lays every link as a whole path,
/// which leads out of the copy to the file that the caller can edit, and one that counts no step
/// down, which lays such a path for a link that never leaves.
/// The target `../demo/real.sh` leaves and re-enters the source tree, so `back.sh` must still
/// resolve to the source's `real.sh` from the copy.
#[test]
fn a_relative_link_that_leaves_the_example_names_the_same_place_from_the_copy() {
    use std::os::unix::fs::symlink;
    let dir = TempDir::new();
    let (example, copy) = (dir.path().join("demo"), dir.path().join("a/run/example"));
    for made in ["demo/lib", "shared", "a/run"] {
        fs::create_dir_all(dir.path().join(made)).expect("a directory");
    }
    dir.write("shared/apply.sh", "echo applied\n");
    dir.write("demo/real.sh", "echo real\n");
    dir.write("demo/data.txt", "");
    let leaving = [
        ("../shared/apply.sh", "apply.sh", "applied\n"),
        ("../demo/real.sh", "back.sh", "real\n"),
        ("../../shared/apply.sh", "lib/apply.sh", "applied\n"),
        ("../shared/later.sh", "later.sh", "later\n"),
    ];
    let staying = [
        ("data.txt", "data"),
        ("absent", "nowhere"),
        ("../data.txt", "lib/data"),
        ("lib/../data.txt", "roundabout"),
    ];
    let left = leaving.iter().map(|(leads, name, _)| (*leads, *name));
    for (leads, name) in left.chain(staying) {
        symlink(leads, example.join(name)).expect("a link of the example");
    }
    drive::copy_example(&example, &copy).expect("the copy");
    dir.write("shared/later.sh", "echo later\n");
    for (leads, name, prints) in leaving {
        let mut script = std::process::Command::new("sh");
        let ran = script.arg(copy.join(name)).output().expect("sh runs");
        let said = String::from_utf8_lossy(&ran.stderr);
        let printed = String::from_utf8_lossy(&ran.stdout);
        assert_eq!(printed, prints, "{leads}: {said}");
    }
    for (leads, name) in staying {
        let read = fs::read_link(copy.join(name)).expect("a link of the copy");
        assert_eq!(read, Path::new(leads));
    }
}

/// The digest of an example's directory is the SHA-256 of its entries' records: a file `a` of the
/// line `x`, a link `b` to it, a directory `d` with the empty file `c`, and a file `e` of the line
/// `y` with an execute bit, each line with its end, give the value that `sha256sum` gives of the five records as `printf`
/// writes them, in which `d.e`, added to them, stands ahead of `d/c`; and a file whose name holds a
/// blank and a line's end gives its one record's. The directory laid again, with other times, other
/// read and write bits and one execute bit alone, the group's, the owner's and the others' in turn,
/// gives the same value. A directory `d` with the file `c` of the line `x` and an empty file whose
/// path has 12 bytes, a link `g` to `d`, and an empty file whose name is the bytes c3 a9 ff, an `é`
/// and a byte outside UTF-8, give the value of their five records, in which the link is one record
/// and no entry stands below it, the long path's length reads `12` and the last name's `3`. Each
/// change of a row gives a digest that no other row gives: a byte, a name, a link's target, an
/// execute bit, an added file, and the bytes that two files hold cut into one. Rejects a digest
/// that takes a mode whole or a time in, one that reads one of the three execute bits alone or a
/// write bit as one, one that follows a link, to a file or into a directory, or leaves out a name,
/// one that sorts a directory's names by themselves, one that counts a name's characters or writes
/// it as text, a length that is not decimal, and records with no lengths, under which the last two
/// rows read as one.
#[test]
fn an_examples_digest_is_the_one_of_its_entries_records() {
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::{symlink, PermissionsExt};
    let mode = |path: &Path, bits: u32| {
        fs::set_permissions(path, fs::Permissions::from_mode(bits)).expect("its mode");
    };
    let laid = |plain: u32, runs: u32| {
        let dir = TempDir::new();
        fs::create_dir(dir.path().join("d")).expect("a directory");
        mode(&dir.write("e", "y\n"), runs);
        mode(&dir.write("d/c", ""), plain);
        symlink("a", dir.path().join("b")).expect("a link");
        mode(&dir.write("a", "x\n"), plain);
        dir
    };
    let digest = |dir: &TempDir| drive::example_digest(dir.path()).expect("a digest");
    let hand = "0a7dbf31909fefb3b3ebab4216fa8c318ed020fdc4d17d7c7fa8a03ea28415db";
    assert_eq!(digest(&laid(0o644, 0o755)), hand);
    for (plain, runs) in [(0o600, 0o610), (0o666, 0o700), (0o622, 0o601)] {
        let again = laid(plain, runs);
        let file = fs::File::open(again.path().join("a")).expect("a file");
        let past = SystemTime::UNIX_EPOCH + Duration::from_secs(1);
        file.set_modified(past).expect("its time");
        assert_eq!(digest(&again), hand, "modes {plain:o} and {runs:o}");
    }
    let spaced = TempDir::new();
    spaced.write("a b\nc", "x\n");
    let one = "bb771b15a3ae044ec7b904da0d1428be30606f92421039b24263bd3747af7059";
    assert_eq!(digest(&spaced), one);
    let raw = TempDir::new();
    fs::create_dir(raw.path().join("d")).expect("a directory");
    raw.write("d/c", "x\n");
    raw.write("d/0123456789", "");
    symlink("d", raw.path().join("g")).expect("a link to a directory");
    let name = std::ffi::OsStr::from_bytes(b"\xc3\xa9\xff");
    fs::write(raw.path().join(name), "").expect("a name outside UTF-8");
    let five = "7b0507e9189b3a5c8752903affa6c2d8e23a87c990e6818d615e1a1c295d83b5";
    assert_eq!(digest(&raw), five);
    let ordered = laid(0o644, 0o755);
    ordered.write("d.e", "");
    let six = "afe2e0f5a9d091e94ba40695aec6acb6d4db363f9a4d44225003666f2759923a";
    assert_eq!(digest(&ordered), six);
    type Change = fn(&Path) -> std::io::Result<()>;
    let rows: [(&str, Change); 8] = [
        ("nothing", |_| Ok(())),
        ("a byte", |dir| fs::write(dir.join("a"), "z\n")),
        ("a name", |dir| fs::rename(dir.join("d/c"), dir.join("d/g"))),
        ("a link", |dir| {
            fs::remove_file(dir.join("b"))?;
            symlink("e", dir.join("b"))
        }),
        ("an execute bit", |dir| {
            fs::set_permissions(dir.join("e"), fs::Permissions::from_mode(0o644))
        }),
        ("an added file", |dir| fs::write(dir.join("d/f"), "")),
        ("two files", |dir| {
            fs::write(dir.join("a"), "x")?;
            fs::write(dir.join("aa"), "y")
        }),
        ("the two in one", |dir| {
            fs::write(dir.join("a"), "x\nf aa y")
        }),
    ];
    let mut read: Vec<(String, &str)> = Vec::new();
    for (row, change) in rows {
        let dir = laid(0o644, 0o755);
        change(dir.path()).expect(row);
        let digest = digest(&dir);
        let same = read.iter().find(|(other, _)| *other == digest);
        assert_eq!(same, None, "{row} gives the digest of another row");
        read.push((digest, row));
    }
}

/// `hand` comes from `sha256sum` over `f 3 big 268435456 `, 256 MiB of zero bytes and a newline.
#[test]
fn an_examples_digest_streams_a_large_file() {
    const LENGTH: u64 = 256 << 20;
    let peak = || -> u64 {
        let status = fs::read_to_string("/proc/self/status").expect("its status");
        let line = status.lines().find_map(|line| line.strip_prefix("VmHWM:"));
        let kib = line.and_then(|line| line.trim().strip_suffix(" kB"));
        kib.expect("a peak").parse().expect("a peak in KiB")
    };
    let dir = TempDir::new();
    let file = fs::File::create(dir.path().join("big")).expect("a file");
    file.set_len(LENGTH).expect("its length");
    let before = peak();
    let digest = drive::example_digest(dir.path()).expect("a digest");
    let rose = (peak() - before) * 1024;
    let hand = "97020f1cd66833eef43d63d5f0714966336eb8215333cf15802968d4121bb849";
    assert_eq!(digest, hand);
    assert!(rose < LENGTH / 4, "the peak rose by {rose} bytes");
}

/// Cargo sets `LD_LIBRARY_PATH` for the test process, and names it its tree. A stand-in worker
/// receives the run's namespace with `LD_LIBRARY_PATH` unset, and the caller's other variables,
/// cargo's name of the tree among them. The stand-in writes fixed markers because environment
/// values can contain credentials. Rejects a command that hands the path on, with a value or with
/// none, and one that starts the worker with no variable of the caller's.
#[test]
fn the_worker_starts_with_no_library_path() {
    let given = ["LD_LIBRARY_PATH", "CARGO_MANIFEST_DIR"].map(std::env::var_os);
    let set = given.iter().all(Option::is_some);
    assert!(set, "run by cargo test, which sets the path and the tree");
    let dir = TempDir::new();
    let script = "#!/bin/sh\nexec >seen\n\
                  [ \"$TEMPORAL_NAMESPACE\" != the-run ] || echo the namespace\n\
                  [ -n \"${LD_LIBRARY_PATH+set}\" ] || echo no library path\n\
                  [ -z \"${CARGO_MANIFEST_DIR+set}\" ] || echo the tree\n";
    let worker = stand_in(dir.path(), "worker", script);
    let ran = drive::worker_command(&worker, dir.path(), "the-run").status();
    assert!(ran.expect("the stand-in starts").success());
    let seen = fs::read_to_string(dir.path().join("seen")).expect("what it saw");
    assert_eq!(seen, "the namespace\nno library path\nthe tree\n");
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

/// The arrivals of a window are the schedule's moments ahead of its end, in whole nanoseconds, the
/// interval being 1/rate seconds rounded up to one: 30 at 3 a second over 10 s, 3 at 0.3 and 70 at
/// 7, where the send behind the last stands at or behind the window's end and the last ahead of it.
/// At a rate a hair above 0.01 a second the eleventh moment, 40 ns ahead of the end of 1000 s, is an
/// arrival. At a rate a hair above 3, whose 1/rate stands under a billionth of a nanosecond above
/// 333333333 ns, the interval is 333333334 ns and the arrivals of 1 s are 3. At 3.000000006 a
/// second, whose 1/rate stands between 333333332 and 333333333 ns, the interval is 333333333 ns,
/// and the fourth moment, 999999999 ns behind the start, is an arrival of 1 s. The values of the
/// definitions keep their counts and their intervals. Rejects an interval rounded to the nearest
/// nanosecond, whose thirty-first moment at 3 a second stands inside the window, the ceiling of a
/// quotient already rounded down to a whole number, which gives 4 arrivals there, a count with a
/// margin, which drops the eleventh, and a count that takes the window's last nanosecond for its
/// end, which drops that fourth.
#[test]
fn a_windows_arrivals_are_the_moments_of_its_schedule_ahead_of_its_end() {
    let window = Duration::from_secs(10);
    assert_eq!(rules::arrivals(0.0100000000005, 1_000), 11);
    let rounded = [
        (3.000000003, 333_333_334),
        (3.000000006, 333_333_333),
        (0.0100000000005, 99_999_999_996),
        (3.0, 333_333_334),
        (0.3, 3_333_333_334),
        (7.0, 142_857_143),
        (1.0, 1_000_000_000),
        (8.0, 125_000_000),
    ];
    for (rate, nanos) in rounded {
        let interval = rules::interval(rate);
        assert_eq!(interval, Duration::from_nanos(nanos), "{rate} a second");
    }
    assert_eq!(rules::arrivals(3.000000003, 1), 3);
    assert_eq!(rules::arrivals(3.000000006, 1), 4);
    for (rate, count) in [(3.0, 30), (0.3, 3), (7.0, 70)] {
        assert_eq!(rules::arrivals(rate, 10), count, "{rate} a second");
        let interval = rules::interval(rate);
        let next = rules::send_at(count, interval);
        assert!(next >= window, "{rate} a second: a moment at {next:?}");
        let last = rules::send_at(count - 1, interval);
        assert!(last < window, "{rate} a second: the last at {last:?}");
    }
    assert_eq!(rules::arrivals(1.0, 60), 60);
    assert_eq!(rules::arrivals(8.0, 10), 80);
}

/// A run has one pair of deadlines, read from each of its updates: the pair 20 and 120 s three
/// times is that pair, and another deadline of either kind in the second update or in the third
/// alone is the fault that names that update. A run with no update is a fault as well. Rejects
/// parameters read from the first update alone, a pair held to the first's in the second update
/// alone or in the last alone, and a run of no update read as the pair 0 and 0.
#[test]
fn a_run_whose_updates_differ_in_a_deadline_is_a_fault_that_names_the_second() {
    let first = (20, 120);
    let read = |second, third| drive::one_pair(&[("u-1", first), ("u-2", second), ("u-3", third)]);
    assert_eq!(read(first, first), Ok(first));
    for (duty, deadline) in [(20, 300), (30, 120)] {
        let fault = |id: &str| {
            Err(Fault(format!(
                "update {id}: its deadlines of {duty} and {deadline} s are not the 20 and 120 s \
                 of the run's first"
            )))
        };
        assert_eq!(read((duty, deadline), first), fault("u-2"));
        assert_eq!(read(first, (duty, deadline)), fault("u-3"));
    }
    let none = Err(Fault("the run has no update".into()));
    assert_eq!(drive::one_pair(&[]), none);
}

/// The owner holds its answers from the arrival window's end on, whether its flag is set or not:
/// unheld it sends 1 ms ahead of the end, and holds at the end and 1 ms behind it. Held, it holds
/// ahead of the end as well, and with no end given and no hold it sends. Rejects an owner held by
/// its flag alone, which a timer sets behind the end.
#[test]
fn the_owner_holds_its_answers_at_the_windows_end() {
    let (ms, end) = (Duration::from_millis(1), std::time::Instant::now());
    let holds = |held, now| drive::holds(held, Some(end), now);
    assert!(!holds(false, end - ms), "ahead of the end");
    assert!(holds(false, end), "at the end");
    assert!(holds(false, end + ms), "behind the end");
    assert!(holds(true, end - ms), "held ahead of the end");
    assert!(!drive::holds(false, None, end), "no end and no hold");
}

/// A pass of the owner that the window's end falls inside decides on no answer from that end on,
/// and the answer it left goes once the hold ends: of two answers due, the pass is held in its call
/// of the first one's send until the end has passed, and calls no other over several looks, and the
/// second goes behind the hold's end. Rejects a pass that reads the end once, at its start, which
/// answers the second behind the end, one that asks the hold's flag alone, and a hold's end that
/// keeps the window's.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_pass_that_the_windows_end_falls_inside_answers_no_more_until_the_hold_ends() {
    use std::sync::mpsc;
    let dir = TempDir::new();
    let instruction = dir.write("instruction.md", "");
    let (deciding, decided) = mpsc::channel();
    let (go, first) = mpsc::channel::<()>();
    let owner = drive::Owner::start(move |id, _| {
        let _ = deciding.send(id);
        // The first call waits for the test; the test ends the wait of every later one.
        let _ = first.recv_timeout(Duration::from_secs(10));
        async { None }
    });
    // Held while the two are owed, so that one pass finds both due.
    owner.hold(true);
    for id in ["u-1", "u-2"] {
        let open = update(&dir, id, None, 0);
        owner.owe(&open, "ada", &instruction, Duration::ZERO);
    }
    let end = std::time::Instant::now() + Duration::from_secs(1);
    owner.hold_from(end);
    let next = |wait| decided.recv_timeout(wait).ok();
    assert_eq!(next(Duration::from_secs(5)).as_deref(), Some("u-1"));
    std::thread::sleep(end.saturating_duration_since(std::time::Instant::now()));
    go.send(()).expect("the pass waits");
    let more = next(Duration::from_millis(200));
    assert_eq!(more, None, "an answer decided on behind the window's end");
    drop(go);
    owner.hold(false);
    assert_eq!(next(Duration::from_secs(5)).as_deref(), Some("u-2"));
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

/// The first late send of a run at 4 a second, by moments worked by hand: sends at 0, 260, 610
/// and 1000 ms stand 0, 10, 110 and 250 ms behind their moments of 0, 250, 500 and 750 ms, so
/// the third is the first late one, by 110 ms, and sends each 100 ms behind its moment, at the
/// bound, hold none. Sends 290 ms apart fall 40 ms further behind with each, and the fourth
/// stands 120 ms behind its moment. Rejects a lateness read against the send ahead, which
/// finds each of those 40 ms late and none past the bound.
#[test]
fn the_first_late_send_is_read_against_the_schedule_from_the_runs_start() {
    let ms = Duration::from_millis;
    let first = |sent: [u64; 4]| rules::first_late(&sent.map(ms), ms(250), ms(100));
    assert_eq!(first([0, 260, 610, 1000]), Some((2, ms(110))));
    assert_eq!(first([100, 350, 600, 850]), None);
    assert_eq!(first([0, 290, 580, 870]), Some((3, ms(120))));
    assert_eq!(rules::first_late(&[], ms(250), ms(100)), None);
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
/// of runs as a difference, one that reads too few runs, one that takes the threshold from
/// the head's median, and one that reads a difference at the threshold itself.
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
    // Ranges apart and medians 8 apart, the threshold itself where the base's median is 80: a
    // difference is more than the threshold.
    let (at, eighty) = (
        [86.0, 87.0, 88.0, 89.0, 90.0],
        [78.0, 79.0, 80.0, 81.0, 82.0],
    );
    let at_the_threshold = rules::judge(&at, &eighty, Worse::Greater);
    assert_eq!(at_the_threshold, Reading::Inconclusive);
    // Medians a tenth apart in decimal, 1.1 against 1 and 0.33 against 0.3, whose floating-point
    // difference stands a hair above a tenth of the base's median, stand at the threshold; a
    // ten-thousandth beyond it reads a difference.
    let one = [0.96, 0.98, 1.0, 1.01, 1.02];
    let tenth_up = [1.08, 1.09, 1.1, 1.11, 1.12];
    assert_eq!(
        rules::judge(&tenth_up, &one, Worse::Greater),
        Reading::Inconclusive
    );
    let point_three = [0.29, 0.295, 0.3, 0.301, 0.302];
    let point_three_three = [0.32, 0.325, 0.33, 0.335, 0.34];
    let read = rules::judge(&point_three_three, &point_three, Worse::Greater);
    assert_eq!(read, Reading::Inconclusive);
    let beyond = [1.08, 1.09, 1.1001, 1.11, 1.12];
    assert_eq!(rules::judge(&beyond, &one, Worse::Greater), Reading::Slower);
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
    let started = meter::stat(pid).ok().flatten().expect("its stat").started;
    let member = loop {
        if let Some(&member) = meter::descendants(pid).expect("the processes").first() {
            break member;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let member_started = meter::stat(member)
        .ok()
        .flatten()
        .expect("the member stat")
        .started;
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
        meter::stat(pid).is_ok_and(|stat| stat.is_none()) && waited(member),
        "its member runs on"
    );
}

/// A worker's teardown stops every process of the run that outlived the worker, whatever the
/// worker did. A stand-in of a worker starts two scripts, each in a session of its own, and ends
/// on its own; one script runs on, the other ends and leaves its child behind. The scripts are
/// a shell named by 16 bytes, so the kernel cuts the name inside its last character and their
/// records in `/proc` hold a name that is no UTF-8. Behind the worker's drop no child of the
/// run's process stands, no sleep of theirs runs, and no fault is named. The test runs in a
/// process of its own that reaps its orphans, so no other test's process stands among its
/// children. Rejects a teardown that stops the descendants the worker had at its end, of which a
/// worker that ended has none, and a reading of `/proc` that passes a record by.
#[test]
fn a_workers_teardown_stops_every_process_of_the_run_that_outlived_it() {
    use std::process::Command;
    if !alone("a_workers_teardown_stops_every_process_of_the_run_that_outlived_it") {
        return;
    }
    let me = rustix::process::getpid();
    rustix::process::set_child_subreaper(Some(me)).expect("the test reaps its orphans");
    let dir = TempDir::new();
    let found = Command::new("sh").args(["-c", "command -v sh"]).output();
    let shell = String::from_utf8(found.expect("the shell's path").stdout).expect("a path");
    let named = dir.path().join("aaaaaaaaaaaaaa\u{e9}");
    std::os::unix::fs::symlink(shell.trim(), &named).expect("the scripts' program");
    let worker = "setsid \"$S\" -c '\"$S\" -c \"sleep 31; :\" & exit 0' &\n\
                  setsid \"$S\" -c 'sleep 31; :' &\nexit 0";
    let mut command = Command::new("sh");
    let cwd = fs::canonicalize(dir.path()).expect("the scripts' directory");
    command.current_dir(&cwd);
    command.args(["-c", worker]).env("S", &named);
    // The scripts hold no pipe of the test's, so a test that fails ends.
    let null = std::process::Stdio::null;
    command.stdin(null()).stdout(null()).stderr(null());
    let mut worker = drive::Worker::spawn(&mut command).expect("a stand-in of a worker");
    assert!(
        worker.reap().expect("its end").success(),
        "the worker's end"
    );
    let comm = |pid: u32| fs::read(format!("/proc/{pid}/comm")).unwrap_or_default();
    // A script that ended stands as a zombie until it is reaped: `Z` behind its name.
    let runs = |pid: u32| {
        let record = fs::read(format!("/proc/{pid}/stat")).unwrap_or_default();
        let close = record.iter().rposition(|byte| *byte == b')');
        close.is_some_and(|at| record.get(at + 2) != Some(&b'Z'))
    };
    let scripts = || {
        let children = meter::children(std::process::id()).expect("the run's children");
        let named =
            (children.into_iter()).filter(|(pid, _)| comm(*pid).starts_with(b"aaaa") && runs(*pid));
        named.map(|(pid, _)| pid).collect::<Vec<u32>>()
    };
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while scripts().len() != 2 {
        assert!(
            std::time::Instant::now() < deadline,
            "the scripts: {:?}",
            scripts()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let script = scripts()[0];
    assert!(String::from_utf8(comm(script)).is_err(), "a name of UTF-8");
    // Other runs can have the same command line. Only these scripts use this directory.
    let sleeps = || {
        fs::read_dir("/proc")
            .expect("/proc")
            .flatten()
            .filter(|entry| {
                let path = entry.path();
                fs::read_link(path.join("cwd")).is_ok_and(|dir| dir == cwd)
                    && fs::read(path.join("cmdline")).is_ok_and(|line| line == b"sleep\x0031\x00")
            })
            .count()
    };
    while sleeps() != 2 {
        assert!(std::time::Instant::now() < deadline, "the scripts' sleeps");
        std::thread::sleep(Duration::from_millis(10));
    }
    drop(worker);
    assert_eq!(sleeps(), 0, "a sleep of the scripts runs on");
    let children = meter::children(std::process::id()).expect("the run's children");
    assert_eq!(children, [], "processes of the run stand");
    assert_eq!(drive::survivor(), None);
}

/// A census of `/proc` that a reap cut across does not hold still up to the one behind it, so
/// no group's CPU time is read from it: where the census read a child alive and its parent
/// behind the reap, which counts the child's 5 ticks twice, the child is gone behind it; where it
/// read the parent ahead of the reap and the child gone, which loses them, the parent's time of
/// its reaped children grows behind it. A pair in which only a process's own time grows holds
/// still, and its groups read the ticks worked by hand. A member that came between the two, whose
/// ticks the first lacks, one that went to another parent in its group, and one of another start
/// under the same id leave the pair not agreed, though every member of the first stands in the
/// second with its time; so does a pair in which the third group alone differs, its root's time of
/// its reaped children grown. Rejects a census read once, a check of the members alone or of their
/// reaped children's time alone, each of which passes one of the two cuts, a check of the first
/// census's members alone, one that leaves a member's start out, and one of the first two groups
/// alone.
#[test]
fn a_census_that_a_reap_cuts_across_gives_no_cpu_time() {
    use std::collections::HashMap;
    let stat = |parent, ticks, children_ticks| meter::Stat {
        parent,
        ticks,
        children_ticks,
        started: 1,
        flags: 0,
        ended: false,
    };
    let table = |stats: &[(u32, meter::Stat)]| stats.iter().copied().collect::<HashMap<_, _>>();
    let roots = [10, 20, 30];
    let others = [(20, stat(1, 7, 0)), (30, stat(1, 9, 0))];
    let with = |more: &[(u32, meter::Stat)]| table(&[&others[..], more].concat());
    let reaped = with(&[(10, stat(1, 3, 5))]);
    let doubled = with(&[(10, stat(1, 3, 5)), (11, stat(10, 5, 0))]);
    assert!(
        !meter::held_still(&doubled, &reaped, roots),
        "the doubled census"
    );
    let lost = with(&[(10, stat(1, 3, 0))]);
    assert!(
        !meter::held_still(&lost, &reaped, roots),
        "the census that lost the child"
    );
    let first = with(&[(10, stat(1, 3, 0)), (11, stat(10, 5, 0))]);
    let second = with(&[(10, stat(1, 4, 0)), (11, stat(10, 6, 0))]);
    assert!(
        meter::held_still(&first, &second, roots),
        "a census that held still"
    );
    assert_eq!(meter::group_ticks(&first, roots), Ok([8, 7, 9]));
    let came = [
        (10, stat(1, 3, 0)),
        (11, stat(10, 5, 0)),
        (12, stat(10, 2, 0)),
    ];
    let three = with(&came);
    assert!(!meter::held_still(&first, &three, roots), "a member came");
    let mut moved = came;
    moved[2].1.parent = 11;
    assert!(
        !meter::held_still(&three, &with(&moved), roots),
        "a member went to another parent"
    );
    let mut again = came;
    again[2].1.started = 2;
    assert!(
        !meter::held_still(&three, &with(&again), roots),
        "a member of another start"
    );
    let mut third = first.clone();
    third.insert(30, stat(1, 9, 4));
    assert!(
        !meter::held_still(&first, &third, roots),
        "the third group's reaped time grew"
    );
}

/// A reading of the groups' CPU time is the first census of the first pair of censuses, one behind
/// the other, that agrees. Over a made sequence of one process whose own time reads 10, 20, 30 and
/// 40 ticks, and whose reaped children's time grows ahead of the third census alone, from 1 to 6
/// ticks, the first pair agrees: 11 ticks, 110 ms. With the children's time grown ahead of the
/// second census as well, the second pair, of 20 and 30 ticks, is the first that agrees: 26 ticks,
/// 260 ms. A sequence in which it grows at each census has no reading behind exactly 100 censuses.
/// Rejects a loop that reads the second census of the pair, one that reads its first census
/// whatever pair agrees, and one that takes more or fewer than its bound.
#[test]
fn a_reading_of_the_cpu_time_is_the_first_census_of_the_first_pair_that_agrees() {
    use std::collections::HashMap;
    // The reading over censuses whose n-th, from 0, has the children's time `reaped(n)`, and how
    // many were taken.
    let read = |reaped: fn(u64) -> u64| {
        let mut taken = 0;
        let census = || {
            let stat = meter::Stat {
                parent: 0,
                ticks: 10 * (taken + 1),
                children_ticks: reaped(taken),
                started: 5,
                flags: 0,
                ended: false,
            };
            taken += 1;
            Ok(HashMap::from([(1, stat)]))
        };
        let read = meter::held_cpu_ms(census, [1; 3]);
        (read.map(|cpu| (cpu.groups, cpu.worker_own)), taken)
    };
    let first = read(|n| if n < 2 { 1 } else { 6 });
    assert_eq!(first, (Ok(([110.0; 3], 100.0)), 2));
    let second = read(|n| if n < 1 { 1 } else { 6 });
    assert_eq!(second, (Ok(([260.0; 3], 200.0)), 3));
    let (none, taken) = read(|n| n);
    let fault = "the groups' CPU time did not read whole: no census of 100 held still";
    assert_eq!((none, taken), (Err(Fault(fault.into())), 100));
}

/// A reading of the CPU time tells the worker process's own time from its commands': of a root with 3
/// ticks of its own and a child with 5, the worker's group reads 80 ms and the worker's own time 30
/// in both of two censuses, one in which the child runs and one in which the root has reaped it, so
/// the commands' time, the rest, is 50 in both. Rejects a split that counts the root's reaped
/// children as its own, which reads 80 in the second, and a group that leaves the running child
/// out, which reads 30 in the first.
#[test]
fn a_reading_of_the_cpu_time_tells_the_workers_own_from_its_commands() {
    use std::collections::HashMap;
    let stat = |parent, ticks, children_ticks| meter::Stat {
        parent,
        ticks,
        children_ticks,
        started: 1,
        flags: 0,
        ended: false,
    };
    let others = [(20, stat(1, 7, 0)), (30, stat(1, 9, 0))];
    let runs = [(10, stat(1, 3, 0)), (11, stat(10, 5, 0))];
    let reaped = [(10, stat(1, 3, 5))];
    for worker in [&runs[..], &reaped[..]] {
        let census: HashMap<_, _> = others.iter().chain(worker).copied().collect();
        let read = meter::held_cpu_ms(|| Ok(census.clone()), [10, 20, 30]);
        let cpu = meter::Cpu {
            groups: [80.0, 70.0, 90.0],
            worker_own: 30.0,
        };
        assert_eq!(read, Ok(cpu));
    }
}

/// A group whose root has ended gives no CPU time, also while the root stands unreaped: over two
/// made records, of a server that sleeps and of a worker in the state `Z` of an ended process, each
/// with 11 ticks of its own and 15 of its ended children, the worker's group is the fault that says
/// it is gone, and with that record in the state `S` it reads 26. A member that ended and is not
/// reaped keeps its time in its group. Rejects a census that takes an ended root for a running
/// one, whose window ends in readings of a worker that did no work of it.
#[test]
fn a_root_that_ended_and_is_not_reaped_gives_its_group_no_cpu_time() {
    let ticks = |worker: &str, member: &str| {
        let dir = TempDir::new();
        for (pid, state, parent) in [(1, "S", 0), (2, worker, 1), (3, member, 1)] {
            let record =
                format!("{pid} (p) {state} {parent} 0 0 0 -1 0 0 0 0 0 5 6 7 8 20 0 1 0 9\n");
            let process = dir.path().join(pid.to_string());
            fs::create_dir(&process).expect("a process's directory");
            fs::write(process.join("stat"), record).expect("its record");
        }
        let table = meter::processes_at(dir.path()).expect("a table");
        meter::group_ticks(&table, [2, 1, 1])
    };
    assert_eq!(ticks("S", "S"), Ok([26, 78, 78]));
    assert_eq!(ticks("S", "Z"), Ok([26, 78, 78]));
    let gone = "the worker process is gone";
    assert_eq!(ticks("Z", "S"), Err(Fault(gone.into())));
}

/// A group's memory sums every member's: a member's record of 300 KiB reads 300, one gone reads
/// none, and one that states no size, or does not read for another cause, is a fault that names
/// it, as is one whose directory stands with its `stat` record and no record of its memory, and
/// the group of that member has no sum. On the host's own `/proc` a process that ended and is not
/// reaped reads none. Rejects a sum that passes such a member by and reports the rest as the
/// group's, and a fault for a process whose end the run has not reaped.
#[test]
fn a_member_whose_memory_does_not_read_leaves_the_group_with_no_memory_figure() {
    let dir = TempDir::new();
    let rollup = |pid: &str, text: &str| {
        fs::create_dir(dir.path().join(pid)).expect("a process's directory");
        fs::write(dir.path().join(pid).join("smaps_rollup"), text).expect("its record");
    };
    rollup(
        "5",
        "0-1 ---p 00000000 00:00 0 [rollup]\nRss: 900 kB\nPss: 300 kB\n",
    );
    rollup("6", "0-1 ---p 00000000 00:00 0 [rollup]\nRss: 900 kB\n");
    fs::create_dir_all(dir.path().join("7/smaps_rollup")).expect("a record that does not read");
    assert_eq!(meter::pss_of(dir.path(), 5), Ok(300));
    assert_eq!(meter::pss_of(dir.path(), 8), Ok(0));
    let fault = meter::pss_of(dir.path(), 6).expect_err("no size");
    assert_eq!(fault.0, "the memory of process 6 states no size");
    let fault = meter::pss_of(dir.path(), 7).expect_err("no read");
    assert!(
        fault.0.starts_with("the memory of process 7 does not read"),
        "{fault}"
    );
    let mut ended = std::process::Command::new("true").spawn().expect("a child");
    let ends = || {
        let stat = fs::read_to_string(format!("/proc/{}/stat", ended.id()));
        stat.is_ok_and(|stat| stat.contains(") Z"))
    };
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while !ends() {
        assert!(std::time::Instant::now() < deadline, "the child runs on");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(meter::pss_of(Path::new("/proc"), ended.id()), Ok(0));
    ended.wait().expect("its end");
    fs::create_dir(dir.path().join("9")).expect("a process's directory");
    let stat = "9 (p) S 1 0 0 0 -1 0 0 0 0 0 0 0 0 0 20 0 1 0 9\n";
    fs::write(dir.path().join("9/stat"), stat).expect("its record");
    let unread = "the memory of process 9 does not read";
    let fault = meter::pss_of(dir.path(), 9).expect_err("no record of its memory");
    assert!(fault.0.starts_with(unread), "{fault}");
    let fault = meter::pss_kib(dir.path(), [9, 9, 9]).expect_err("a group of that member");
    assert!(fault.0.starts_with(unread), "{fault}");
}

/// In the worker's group a member other than its root that bears the kernel's mark of a process
/// created and not yet executing a program, 0x40 in its flags word, is left out of the memory
/// sum, as a child the worker spawned shares its address space until its exec; in another group
/// the mark keeps its member, as a database server process forked with an address space of its
/// own. From a made process directory: the worker 1 of 100 KiB with a marked child 2 of 100 KiB
/// and a child 3 of 30 KiB without the mark sums 130, and the server 4 of 50 KiB with a marked
/// child 5 of 7 KiB sums 57. Rejects a sum over every member, which reads 230 for the worker,
/// and one that leaves the mark out in every group, which reads 50 for the server.
#[test]
fn a_child_of_the_worker_that_has_not_executed_is_left_out_of_its_memory() {
    let dir = TempDir::new();
    let process = |pid: u32, parent: u32, flags: u64, kib: u64| {
        let at = dir.path().join(pid.to_string());
        fs::create_dir(&at).expect("a process's directory");
        let stat = format!("{pid} (p) S {parent} 0 0 0 -1 {flags} 0 0 0 0 0 0 0 0 20 0 1 0 9\n");
        fs::write(at.join("stat"), stat).expect("its record");
        fs::write(at.join("smaps_rollup"), format!("Pss: {kib} kB\n")).expect("its memory");
    };
    process(1, 0, 0x400100, 100);
    process(2, 1, 0x400140, 100);
    process(3, 1, 0x400100, 30);
    process(4, 0, 0x400100, 50);
    process(5, 4, 0x400040, 7);
    assert_eq!(meter::pss_kib(dir.path(), [1, 4, 9]), Ok([130, 57, 0]));
}

/// Whether this process runs the test `test` alone. Where it does not, it runs the test in a
/// process of its own, this binary with the test alone, and asserts that it passed: a worker's
/// drop stops every child of its process, which in this process would take other tests'.
fn alone(test: &str) -> bool {
    if std::env::var_os("FACTORY_RUNTIME_TEST_ALONE").is_some() {
        return true;
    }
    let exe = std::env::current_exe().expect("this binary");
    let mut alone = std::process::Command::new(exe);
    alone.args(["--exact", test]);
    let ran = alone.env("FACTORY_RUNTIME_TEST_ALONE", "1").output();
    let ran = ran.expect("the test alone");
    let said = String::from_utf8_lossy(&ran.stderr);
    let out = String::from_utf8_lossy(&ran.stdout);
    assert!(ran.status.success(), "{out}{said}");
    assert!(out.contains("1 passed"), "the child ran no test: {out}");
    false
}

/// A test that [`alone`] is asked for by a name that no test has fails, where its child ends at
/// status 0 with no test run. Rejects a helper that reads the child's status alone, under which a
/// case whose name was changed in one place passes and holds nothing.
#[test]
#[should_panic(expected = "the child ran no test")]
fn alone_fails_where_the_child_ran_no_test() {
    alone("a_name_that_no_test_has");
}

/// How the fault of a kill whose two readings stand past its bound begins.
const APART: &str = "the clocks' readings on either side of the kill stand ";

/// A worker that ended on its own runs no more, and its kill is the fault that names its status,
/// which is no kill's; one that runs, killed, ended by the kill, whose later reading stands behind
/// its earlier one; one that a TERM ended did not end by the kill; and a kill under a bound of 0,
/// which no two readings meet, is the fault of the readings. Rejects a kill that goes unasked
/// whether the worker runs, under which a worker that had crashed makes the kill a no-op and its
/// recovery times count from a kill behind the worker's end, one that holds its readings to no
/// bound, one that gives the reading ahead of the signal as the kill's moment, and an end by any
/// signal read as the kill's.
#[test]
fn a_worker_that_ended_ahead_of_its_kill_is_told_from_a_killed_one() {
    use std::process::Command;
    if !alone("a_worker_that_ended_ahead_of_its_kill_is_told_from_a_killed_one") {
        return;
    }
    let mut ended = drive::Worker::spawn(Command::new("sh").args(["-c", "exit 3"]));
    let ended = ended.as_mut().expect("a worker that ends");
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while ended.running() {
        assert!(std::time::Instant::now() < deadline, "the worker runs on");
        std::thread::sleep(Duration::from_millis(10));
    }
    // No reading of this test's stands this far from another.
    let bound = Duration::from_secs(60);
    let fault = ended.kill(bound).expect_err("a kill of an ended worker");
    let named = "the worker ended ahead of its kill, exit status: 3";
    assert_eq!(fault.0, named);
    let status = ended.reap().expect("its status");
    assert!(!drive::ended_by_kill(status), "{status}");
    let mut alive = drive::Worker::spawn(Command::new("sleep").arg("30"));
    let alive = alive.as_mut().expect("a worker that runs");
    assert!(alive.running(), "a worker that runs");
    let (ahead, kill) = alive.kill(bound).expect("the kill's readings");
    assert!(ahead < kill, "{ahead:?} to {kill:?}");
    let status = alive.reap().expect("its status");
    assert!(drive::ended_by_kill(status), "{status}");
    assert!(!alive.running(), "a killed worker runs");
    let mut stopped = drive::Worker::spawn(Command::new("sleep").arg("30"));
    let stopped = stopped.as_mut().expect("a worker that runs");
    let pid = stopped.id().to_string();
    let term = Command::new("kill").args(["-TERM", &pid]).status();
    assert!(term.expect("kill runs").success(), "no TERM went");
    let status = stopped.reap().expect("its status");
    assert!(!drive::ended_by_kill(status), "{status}");
    let mut unheld = drive::Worker::spawn(Command::new("sleep").arg("30"));
    let unheld = unheld.as_mut().expect("a worker that runs");
    let fault = unheld.kill(Duration::ZERO).expect_err("readings apart");
    assert!(fault.0.starts_with(APART), "{fault}");
}

/// What came since a list of processes was taken is each process of the later list that the
/// earlier does not hold by its id and its start time both: one of another id, and one that took
/// an ended one's id and so started later. One that both hold, and one that is gone, did not
/// come. Rejects a comparison by the id alone or by the start alone, each of which passes a
/// command that the killed worker left.
#[test]
fn a_process_came_since_a_list_that_does_not_hold_its_id_with_its_start() {
    let ahead = [(10, 500), (11, 500), (12, 600)];
    let behind = [(10, 500), (12, 700), (13, 500)];
    assert_eq!(drive::came_since(&ahead, &behind), [12, 13]);
    assert_eq!(drive::came_since(&ahead, &ahead), [0u32; 0]);
    assert_eq!(drive::came_since(&[], &behind), [10, 12, 13]);
}

/// A command that a killed worker started and left is a fault of the run, read behind the
/// worker's reap: a stand-in of a worker whose `sleep` runs on behind its kill leaves it, where a
/// stand-in that started nothing leaves none, and a worker that runs is not counted. A child that
/// ended ahead of each kill and that the run has not reaped, as a completed activity's command
/// leaves, is no fault and is not named, where one of the killed worker's that ended is both. The
/// test runs in a process of its own that reaps its orphans, as a run does. Rejects a recovery
/// that reads the histories alone, which record no command that runs on behind its attempt's end,
/// one that counts every child of the run, and one that passes an ended child by.
#[test]
fn a_command_that_a_killed_worker_left_is_a_fault_of_the_run() {
    use std::process::Command;
    if !alone("a_command_that_a_killed_worker_left_is_a_fault_of_the_run") {
        return;
    }
    let me = rustix::process::getpid();
    rustix::process::set_child_subreaper(Some(me)).expect("the test reaps its orphans");
    let null = std::process::Stdio::null;
    let spawned = |script: &str| {
        let mut worker = Command::new("sh");
        let worker = worker.args(["-c", script]).stdout(null()).stderr(null());
        drive::Worker::spawn(worker).expect("a stand-in")
    };
    let bound = Duration::from_secs(60);
    let ended = |pid: u32| {
        let stat = fs::read_to_string(format!("/proc/{pid}/stat"));
        stat.expect("a child not reaped").contains(") Z")
    };
    // The first child that `list` gives, once it stands, ended where `ends` asks it.
    let first = |list: &dyn Fn() -> Vec<u32>, ends: bool| {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(&pid) = list().first().filter(|pid| !ends || ended(**pid)) {
                return pid;
            }
            assert!(std::time::Instant::now() < deadline, "no command started");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    let listed = || drive::left_behind().expect("the run's children");
    // The inner shell ends at once, so its own child is the run's, and ends unreaped.
    let _next = spawned("(sleep 0.2 &); exec sleep 30");
    first(&|| listed().iter().map(|(pid, _)| *pid).collect(), true);
    let mut idle = spawned("exec sleep 30");
    let stood = listed();
    idle.kill(bound).expect("its kill");
    idle.reap().expect("its end");
    assert_eq!(drive::none_left(&stood), Ok(()));
    let left = "the killed worker left commands that it had started: processes";
    // A shell that turns into `sleep` reaps no child, so the second one's ended command stands.
    for (script, ends) in [
        ("sleep 32 & wait", false),
        ("sleep 0.2 & exec sleep 30", true),
    ] {
        let mut busy = spawned(script);
        let of = || meter::descendants(busy.id()).expect("the processes");
        let command = first(&of, ends);
        let stood = listed();
        busy.kill(bound).expect("its kill");
        busy.reap().expect("its end");
        let fault = Fault(format!("{left} [{command}]"));
        assert_eq!(drive::none_left(&stood), Err(fault), "{script}");
    }
}

/// A process that a script left behind is a fault of the run where its window ends, since its CPU
/// time stands in no group: a stand-in of a worker whose script leaves a sleeping child gives that
/// fault, which names the child, and one whose script waits for its child gives the window's
/// readings. The test runs in a process of its own that reaps its orphans, as a run does. Rejects a
/// window read from the worker's descendants alone, which the child left when its script ended.
#[test]
fn a_process_that_a_script_left_behind_is_a_fault_where_the_window_ends() {
    use std::process::Command;
    if !alone("a_process_that_a_script_left_behind_is_a_fault_where_the_window_ends") {
        return;
    }
    let me = rustix::process::getpid();
    rustix::process::set_child_subreaper(Some(me)).expect("the test reaps its orphans");
    let dir = TempDir::new();
    let ended = dir.path().join("ended");
    let null = std::process::Stdio::null;
    // A worker that ran the script `script` to its end and runs on.
    let behind = |script: &str| {
        let mut worker = Command::new("sh");
        worker.args(["-c", "sh -c \"$1\"; : >\"$2\"; exec sleep 30", "sh", script]);
        worker.arg(&ended).stdout(null()).stderr(null());
        let worker = drive::Worker::spawn(&mut worker).expect("a stand-in");
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !ended.exists() {
            assert!(std::time::Instant::now() < deadline, "the script runs on");
            std::thread::sleep(Duration::from_millis(10));
        }
        fs::remove_file(&ended).expect("remove the mark");
        worker
    };
    let window = |worker: &drive::Worker| {
        // A bound that no reading of this test's comes near.
        let (end, bound) = (meter::End::At(SystemTime::now()), Duration::from_secs(60));
        let meter = meter::Meter::start([worker.id(); 3], end, bound);
        drive::read_window(meter.expect("a meter"))
    };
    let waits = behind("sleep 0.1 & wait");
    let read = window(&waits);
    assert!(read.is_ok(), "{read:?}");
    let leaves = behind("sleep 33 &");
    let left = drive::left_behind().expect("the run's children");
    let [(child, _)] = left[..] else {
        panic!("one process left: {left:?}");
    };
    let what =
        "processes that no worker of the run holds stand at the window's end, left by a script \
                or by a command stopped at its limit";
    let fault = Fault(format!("{what}: processes [{child}]"));
    assert_eq!(window(&leaves), Err(fault));
}

/// A recovery's audit of the kill reads every update's history, one with its reply completed
/// as well: an update whose reply completed ahead of the kill while another of its activities
/// ran across it, as a timeout's reply does, fails the run behind an update with no activity
/// open. A retried activity stands open inside the start-to-close timeout of 60 s behind its
/// last attempt's start, at 61 s: at 75 s, behind the retry's completion at 70 s, and not at
/// 121 s; one with no timeout recorded at 200 s; one of one attempt behind its completion, not.
/// Over a kill read between 1000.000 s and 1000.001 s an activity scheduled at the later reading
/// is open and one at 1000.002 s is not, and one completed between the two, at 1000.0005 s, is
/// open and one at the earlier is not, and the audit of the kill hands both readings on. Rejects an
/// audit of the updates with no result or reply alone, a retried activity taken as ended at its
/// completion, which a timed-out attempt still running at the kill passes, and an audit at the
/// later reading alone, in the rule or in its call, which passes an activity that ran at the
/// earlier.
#[test]
fn the_kill_audit_reads_every_update_and_a_retried_activitys_earlier_attempt() {
    use made::{completed, event, scheduled, started};
    let t = |s: u64| made::at(s * 1_000);
    let activity = |timeout, attempt, start: u64, end: u64| {
        vec![
            event(5, 0, scheduled("Activities::verify", timeout)),
            event(6, start * 1_000, started(5, attempt)),
            event(7, end * 1_000, completed(5)),
        ]
    };
    let retried = activity(Some(60), 2, 61, 70);
    let open: Vec<bool> = [75, 121, 122]
        .map(|s| drive::open_at(&retried, t(s)))
        .into();
    assert_eq!(open, [true, false, false]);
    assert!(
        drive::open_at(&activity(None, 2, 61, 70), t(200)),
        "no timeout recorded"
    );
    assert!(
        !drive::open_at(&activity(Some(60), 1, 1, 70), t(75)),
        "one attempt"
    );
    // An update with its reply completed at 1 s and its verification across the kill at 3 s.
    let mut replied = activity(Some(60), 1, 0, 1);
    replied.extend([
        event(9, 2_000, scheduled("Activities::verify", Some(60))),
        event(10, 2_000, started(9, 1)),
        event(11, 5_000, completed(9)),
    ]);
    let histories = [
        ("u-1".to_owned(), activity(Some(60), 1, 0, 1)),
        ("u-2".to_owned(), replied),
    ];
    let ids = ["u-1", "u-2"];
    let audit = |count| drive::open_at_kill(&ids[..count], &histories[..count], t(3), t(3));
    let fault = audit(2).expect_err("an activity across the kill");
    assert_eq!(fault.0, "update u-2: an activity stood open at the kill");
    assert_eq!(audit(1), Ok(()));
    // Over the kill's two readings, at the history's start and 1 ms behind it.
    let over = |events: &[made::HistoryEvent]| drive::open_over(events, t(0), made::at(1));
    let laid = |ms| over(&[event(5, ms, scheduled("Activities::verify", Some(60)))]);
    assert_eq!([1, 2].map(laid), [true, false], "scheduled");
    let ended = |behind: Duration| {
        let mut events = activity(Some(60), 1, 0, 0);
        events[2].event_time = Some((t(0) + behind).into());
        events
    };
    let between = ended(Duration::from_micros(500));
    assert!(over(&between), "completed between them");
    assert!(!over(&ended(Duration::ZERO)), "completed at the earlier");
    let histories = [("u-3".to_owned(), between)];
    let fault =
        drive::open_at_kill(&["u-3"], &histories, t(0), made::at(1)).expect_err("both readings");
    assert_eq!(fault.0, "update u-3: an activity stood open at the kill");
}

/// The kill's audit names an update that it was handed no history of: of three updates with two
/// histories, the third, which stands last, is that fault, as it is with a history of no event, and
/// with its history the audit passes. Rejects an audit that walks the histories it has, which
/// passes over an update without one, and one that takes an empty history for one with nothing open.
#[test]
fn the_kill_audit_names_an_update_with_no_history() {
    use made::{completed, event, scheduled};
    let ended = |id: &str| {
        let verify = scheduled("Activities::verify", Some(60));
        (
            id.to_owned(),
            vec![event(5, 0, verify), event(6, 1_000, completed(5))],
        )
    };
    let histories = ["u-1", "u-2", "u-3"].map(ended);
    let (ids, kill) = (["u-1", "u-2", "u-3"], made::at(3_000));
    let audit = |count| drive::open_at_kill(&ids, &histories[..count], kill, kill);
    let fault = "update u-3: no history at the audit of the kill";
    assert_eq!(audit(2), Err(Fault(fault.into())));
    assert_eq!(audit(3), Ok(()));
    let mut empty = histories.clone();
    empty[2].1.clear();
    let audit = drive::open_at_kill(&ids, &empty, kill, kill);
    assert_eq!(audit, Err(Fault(fault.into())), "an empty history");
}

/// A recovery is refused where an answer owed to an update open at the kill came due behind
/// the kill, by a millisecond as well, and stands where each came due at the kill or ahead of
/// it. Rejects an audit that reads the first answer alone, or refuses one due at the kill.
#[test]
fn a_recovery_with_an_answer_due_behind_its_kill_is_refused() {
    let kill = SystemTime::UNIX_EPOCH + Duration::from_secs(100);
    let ms = Duration::from_millis(1);
    let due = [
        ("u-1".to_owned(), kill - ms),
        ("u-1".to_owned(), kill),
        ("u-2".to_owned(), kill + ms),
    ];
    let fault = drive::due_behind_kill(&due, kill).expect_err("an answer due behind the kill");
    assert_eq!(fault.0, "update u-2: an answer came due behind the kill");
    assert_eq!(drive::due_behind_kill(&due[..2], kill), Ok(()));
    assert_eq!(drive::due_behind_kill(&[], kill), Ok(()));
}

/// A process's record is read behind the last closing parenthesis of its name, whose bytes need
/// be no UTF-8, and a table of the processes holds such a process: from a made process directory,
/// the process 42, named `a) b` and a byte that starts a character it does not end, has the
/// parent 7, 11 ticks of its own, 15 of its ended children and the start 999. A record that does
/// not parse leaves no table, where a process gone between the listing and its read is left
/// out. Rejects a reading of the record as text, which passes the process by and leaves its
/// children out of every group, and a name read to its first closing parenthesis.
#[test]
fn a_processs_record_is_read_whatever_bytes_its_name_holds() {
    let dir = TempDir::new();
    let record = |pid: &str, bytes: &[u8]| {
        fs::create_dir(dir.path().join(pid)).expect("a process's directory");
        fs::write(dir.path().join(pid).join("stat"), bytes).expect("its record");
    };
    let fields = b" S 7 42 42 0 -1 4194560 100 0 0 0 5 6 7 8 20 0 1 0 999 12345 67 \n";
    record("42", &[b"42 (a) b\xc3)".as_slice(), fields].concat());
    fs::create_dir(dir.path().join("44")).expect("a process gone, its record with it");
    let table = meter::processes_at(dir.path()).expect("a table");
    let expected = meter::Stat {
        parent: 7,
        ticks: 11,
        children_ticks: 15,
        started: 999,
        flags: 4194560,
        ended: false,
    };
    assert_eq!(table.get(&42), Some(&expected));
    assert_eq!(table.len(), 1);
    record("43", b"43 (cut");
    let fault = meter::processes_at(dir.path()).expect_err("a record that does not parse");
    assert_eq!(fault.0, "the record of process 43 does not parse");
}

/// A group's CPU time over a window holds that of its ended children and of the descendants of
/// its children, and none from ahead of the window. A shell takes 100 ms of CPU time by its own
/// reading of `/proc`, starts a child that takes as much and ends, then a child whose own child
/// takes 100 ms and stays, so the group took some 300 ms over a window around the three, the
/// shell's own time some 100 of them, and next to none, the shell itself included, over a window
/// behind them. A tick of the shell's start can stand ahead of the first window. Rejects a reading that leaves out a process's ended children or a child's
/// descendants, which reads near 200 ms, one that reads the time since the processes started, which
/// reads 300 ms over the second window, or 100 of the shell's own, and one that counts the time of
/// the ended child as the shell's.
#[test]
fn a_groups_cpu_time_holds_its_ended_children_and_its_descendants_over_its_window() {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    // Ends once the shell that runs it has 10 clock ticks of user and system time: the
    // twelfth and the thirteenth field behind the name in its own stat.
    let burn = "while :; do read -r s </proc/self/stat; set -- ${s##*) }; \
                [ $((${12} + ${13})) -lt 10 ] || break; done";
    let script = r#"read -r go; eval "$BURN"; sh -c "$BURN"
        sh -c 'sh -c "$BURN; echo burned; exec sleep 30" & wait' & wait"#;
    let mut group = Command::new("sh");
    let group = group
        .args(["-c", script])
        .env("BURN", burn)
        .process_group(0);
    let piped = group.stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut shell = piped.spawn().expect("a group");
    let roots = [shell.id(); 3];
    // Each window ends where the run sees the file `end`, laid behind the work.
    let dir = TempDir::new();
    let end = || meter::End::Files(vec![dir.path().join("end")]);
    // A bound that no reading of this test's comes near.
    let bound = Duration::from_secs(60);
    let around = meter::Meter::start(roots, end(), bound).expect("a meter");
    let mut go = shell.stdin.take().expect("the shell's input");
    go.write_all(b"go\n").expect("start the work");
    let mut burned = String::new();
    let mut output = BufReader::new(shell.stdout.take().expect("the shell's output"));
    output.read_line(&mut burned).expect("the work's end");
    dir.write("end", "");
    let (cpu, _) = around.finish().expect("the readings around the work");
    let behind = meter::Meter::start(roots, end(), bound).expect("a second meter");
    let (idle, _) = behind.finish().expect("the readings behind the work");
    let pid = rustix::process::Pid::from_raw(shell.id() as i32).expect("the group's id");
    let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
    let _ = shell.wait();
    assert_eq!(burned, "burned\n");
    assert!(cpu.groups[0] >= 280.0, "the group took {cpu:?}");
    let own = cpu.worker_own;
    assert!((80.0..180.0).contains(&own), "the shell took {own} ms");
    assert!(idle.groups[0] < 100.0, "behind the work: {idle:?}");
    assert!(idle.worker_own < 100.0, "behind the work: {idle:?}");
}

/// A meter's window ends at its end, and not where the meter is finished: a shell that takes
/// 100 ms of CPU time behind the end, a file laid or a moment passed, and ahead of the finish
/// took next to none over the window. The meter's reader returns within 2 seconds of the end, a
/// working value: of the file's laying, which the meter's own bound does not see, since that counts
/// from the reader's sight of the file, or of the moment itself. Each end comes 100 ms behind the
/// meter's start, so the reader has looked for it and found none. Rejects a meter that reads the
/// groups at its finish, as one finished behind the replies of every start in `load`, which reads
/// 100 ms or more, one whose reader comes to the end late, and one whose reader looks for the end
/// each 3 seconds, which an end that stands at its first look does not tell.
#[test]
fn a_meters_window_ends_at_its_end_and_not_at_its_finish() {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::time::Instant;
    const RETURN: Duration = Duration::from_secs(2);
    const AHEAD: Duration = Duration::from_millis(100);
    let burn = "while :; do read -r s </proc/self/stat; set -- ${s##*) }; \
                [ $((${12} + ${13})) -lt 10 ] || break; done";
    let dir = TempDir::new();
    for by_file in [true, false] {
        let script = "read -r go; sh -c \"$BURN\"; echo burned; exec sleep 30";
        let mut group = Command::new("sh");
        let group = group.args(["-c", script]).env("BURN", burn);
        let piped = group
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let mut shell = piped.spawn().expect("a group");
        // A bound that no reading of this test's comes near.
        let (roots, bound) = ([shell.id(); 3], Duration::from_secs(60));
        let mut ended = Instant::now() + AHEAD;
        let end = match by_file {
            true => meter::End::Files(vec![dir.path().join("end")]),
            false => meter::End::At(SystemTime::now() + AHEAD),
        };
        let meter = meter::Meter::start(roots, end.clone(), bound).expect("a meter");
        if by_file {
            std::thread::sleep(AHEAD);
            ended = Instant::now();
            dir.write("end", "");
        }
        // Start the extra work only after the meter has taken its last reading.
        let returned = loop {
            // The clock is read behind the look, so a return seen late is no return in time.
            let finished = meter.reader_finished();
            let since = ended.elapsed();
            if finished || since >= RETURN {
                break since;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        if returned >= RETURN {
            let _ = shell.kill();
            let _ = shell.wait();
            panic!("{end:?}: the reader had not returned {returned:?} behind the window's end");
        }
        let mut go = shell.stdin.take().expect("the shell's input");
        go.write_all(b"go\n").expect("start the work");
        let mut burned = String::new();
        let mut output = BufReader::new(shell.stdout.take().expect("the shell's output"));
        output.read_line(&mut burned).expect("the work's end");
        let (cpu, _) = meter.finish().expect("the readings");
        let pid = rustix::process::Pid::from_raw(shell.id() as i32).expect("the group's id");
        let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
        let _ = shell.wait();
        assert_eq!(burned, "burned\n");
        let took = cpu.groups[0];
        assert!(took < 100.0, "{end:?}: the window took {took} ms");
    }
}

/// A meter's readings of the CPU time stand inside its bound at each end of the window, or the
/// window has no figure: over a child that sleeps, a bound of 0 is the first reading's fault, as is
/// one of a microsecond, under which no reading of the processes takes; an end a second back is
/// the last reading's at a bound of 500 ms and gives readings at one of 5 s. Rejects a meter that
/// reads whenever it comes to, under which the CPU time of a window is that of a longer one, and
/// one that starts its clock behind the first reading, which holds any bound above 0.
#[test]
fn a_meter_whose_reading_stands_past_its_bound_gives_no_figure() {
    let mut sleep = std::process::Command::new("sleep");
    let mut sleep = sleep.arg("30").spawn().expect("a child");
    let roots = [sleep.id(); 3];
    let read = |bound| {
        let end = SystemTime::now() - Duration::from_secs(1);
        meter::Meter::start(roots, meter::End::At(end), bound)?.finish()
    };
    let reads = [0, 1, 500_000, 5_000_000].map(|us| read(Duration::from_micros(us)));
    let _ = sleep.kill();
    let _ = sleep.wait();
    let [none, first, last, held] = reads;
    let took = "the window's first reading of the CPU time took ";
    for first in [none, first] {
        let fault = first.expect_err("a first reading past the bound").0;
        assert!(fault.starts_with(took), "{fault}");
    }
    let fault = last.expect_err("a last reading past the bound").0;
    let behind = "the window's last reading of the CPU time stands behind its end by ";
    assert!(fault.starts_with(behind), "{fault}");
    assert!(held.is_ok(), "{held:?}");
}

/// A meter finished ahead of its window's end gives no figure: with an end that comes in an hour,
/// far beyond its next look and its next sample, the finish is the fault that says so. Rejects a meter
/// that takes its end as come at the finish, whose readings are of a shorter window than the run
/// names.
#[test]
fn a_meter_finished_ahead_of_its_end_gives_no_figure() {
    let mut sleep = std::process::Command::new("sleep");
    let mut sleep = sleep.arg("30").spawn().expect("a child");
    let end = meter::End::At(SystemTime::now() + Duration::from_secs(3_600));
    let meter = meter::Meter::start([sleep.id(); 3], end, Duration::from_secs(60));
    let read = meter.and_then(meter::Meter::finish);
    let _ = sleep.kill();
    let _ = sleep.wait();
    let fault = "the meter's window had not ended at its finish";
    assert_eq!(read, Err(Fault(fault.into())));
}

/// The warm update's workflow has closed where its history records the close, and not at its
/// reply's completion; and the idle window is quiet where no timer fired and no activity was
/// scheduled inside it, as the duty deadline's handoff to the successor does, the owner's
/// assignment that laid the instruction aside. Rejects a warm update taken as done at its
/// result, whose workflow's last task still runs into the readings, an idle window that a
/// handoff falls inside and is read all the same, and one refused for the owner's assignment
/// where the instruction's coarse change time reads ahead of its scheduling.
#[test]
fn a_workflow_closes_at_its_close_and_an_idle_window_holds_no_timer_or_activity() {
    use temporalio_common::protos::temporal::api::common::v1::ActivityType;
    use temporalio_common::protos::temporal::api::enums::v1::EventType::{self, *};
    use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;
    use temporalio_common::protos::temporal::api::history::v1::*;
    let t = |s: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(1_000 + s);
    // Each activity scheduled is an assignment, by the name the stack records.
    let history = |kinds: &[(EventType, u64)]| -> Vec<HistoryEvent> {
        (1..)
            .zip(kinds)
            .map(|(event_id, (kind, s))| HistoryEvent {
                event_id,
                event_time: Some(t(*s).into()),
                event_type: *kind as i32,
                attributes: (*kind == ActivityTaskScheduled).then(|| {
                    Attributes::ActivityTaskScheduledEventAttributes(
                        ActivityTaskScheduledEventAttributes {
                            activity_type: Some(ActivityType {
                                name: "Activities::assign".into(),
                            }),
                            ..Default::default()
                        },
                    )
                }),
                ..Default::default()
            })
            .collect()
    };
    let replied = [
        (WorkflowExecutionStarted, 0),
        (ActivityTaskScheduled, 1),
        (ActivityTaskCompleted, 2),
        (WorkflowTaskScheduled, 2),
        (WorkflowTaskStarted, 3),
    ];
    assert!(!drive::closed(&history(&replied)), "open at its reply");
    let whole = [
        &replied[..],
        &[(WorkflowTaskCompleted, 4), (WorkflowExecutionCompleted, 4)],
    ];
    assert!(
        drive::closed(&history(&whole.concat())),
        "closed at its close"
    );
    // An assignment laid at 2 s, the window from 2 to 62 s, and the duty deadline at 22 s.
    let waiting = [
        (WorkflowExecutionStarted, 0),
        (TimerStarted, 0),
        (ActivityTaskScheduled, 1),
        (ActivityTaskCompleted, 2),
        (WorkflowTaskStarted, 3),
    ];
    assert!(
        drive::quiet(&history(&waiting), t(2), t(62)),
        "a quiet window"
    );
    for (kind, s) in [(TimerFired, 22), (ActivityTaskScheduled, 22)] {
        let handoff = history(&[&waiting[..], &[(kind, s)]].concat());
        assert!(
            !drive::quiet(&handoff, t(2), t(62)),
            "{kind:?} inside the window"
        );
        assert!(
            drive::quiet(&handoff, t(22), t(62)),
            "{kind:?} at the window's start"
        );
        assert!(
            drive::quiet(&handoff, t(2), t(21)),
            "{kind:?} behind the window"
        );
    }
    // The instruction's change time, on the kernel's coarse clock, reads 5 ms ahead of the
    // server's stamp of the owner's assignment that laid it: the window is quiet all the same,
    // and a successor's assignment or a timer inside it still is not.
    let mut coarse = history(&waiting);
    coarse[2].event_time = Some((t(2) + Duration::from_millis(5)).into());
    assert!(drive::quiet(&coarse, t(2), t(62)), "the owner's assignment");
    for (kind, s) in [(TimerFired, 22), (ActivityTaskScheduled, 22)] {
        let mut handoff = history(&[&waiting[..], &[(kind, s)]].concat());
        handoff[2].event_time = coarse[2].event_time;
        let inside = !drive::quiet(&handoff, t(2), t(62));
        assert!(inside, "{kind:?} behind the owner's assignment");
    }
    // A history that schedules no assignment does not show the owner's, so it is not quiet.
    let mut other = history(&waiting);
    other[2].attributes = None;
    assert!(!drive::quiet(&other, t(2), t(62)), "no assignment");
}

/// An event with no time is passed by at no reading: a timer fired or an activity scheduled with
/// none, the owner's assignment among them, leaves an idle window not quiet, where an event of
/// another kind with none, which the audit does not read, leaves it quiet; an activity scheduled
/// with none stands open, and so does
/// one whose completion has none; an acceptance, a workflow task, the first or a later one, or a
/// reply's completion with none leaves its update with no times, and the run that holds it with no
/// line and no check of its starts. Rejects a reading that skips
/// such an event, under which the window reads quiet, the kill's audit passes the activity, and the
/// queue delay ends at the second task; one that takes every event with no time for a timer; and a
/// check of late starts that leaves such an update out.
#[test]
fn an_event_with_no_time_is_not_quiet_ends_nothing_and_gives_no_times() {
    use made::{completed, event, scheduled, HistoryEvent};
    use temporalio_common::protos::temporal::api::enums::v1::EventType::{self, *};
    let untimed = |event: HistoryEvent| HistoryEvent {
        event_time: None,
        ..event
    };
    let bare = |event_id, ms, kind: EventType| HistoryEvent {
        event_id,
        event_time: Some(made::at(ms).into()),
        event_type: kind as i32,
        ..Default::default()
    };
    let assign = || scheduled("Activities::assign", Some(60));
    let waits = vec![event(5, 0, assign()), event(7, 1_000, completed(5))];
    let quiet = |more: Option<HistoryEvent>| {
        let events: Vec<_> = waits.iter().cloned().chain(more).collect();
        drive::quiet(&events, made::at(2_000), made::at(62_000))
    };
    assert!(quiet(None), "a quiet window");
    assert!(!quiet(Some(untimed(bare(9, 0, TimerFired)))), "a timer");
    let task = untimed(bare(9, 0, WorkflowTaskStarted));
    assert!(quiet(Some(task)), "an event of another kind");
    let successors = untimed(event(9, 0, assign()));
    assert!(!quiet(Some(successors.clone())), "an activity");
    let mut owners = waits.clone();
    owners[0].event_time = None;
    let read = drive::quiet(&owners, made::at(2_000), made::at(62_000));
    assert!(!read, "the owner's assignment");
    let open = |events: &[HistoryEvent]| drive::open_at(events, made::at(3_000));
    assert!(!open(&waits), "an activity completed");
    assert!(open(&[successors]), "a scheduling with no time");
    let ended = [event(5, 0, assign()), untimed(event(7, 0, completed(5)))];
    assert!(open(&ended), "an end with no time");
    let history = [
        bare(1, 0, WorkflowExecutionStarted),
        bare(3, 6, WorkflowTaskStarted),
        bare(5, 29, WorkflowTaskStarted),
        event(7, 189, scheduled("Activities::reply", Some(60))),
        event(9, 200, completed(7)),
    ];
    let times = drive::times(&history).expect("the times of a whole history");
    assert_eq!(times.tasks, [6, 29].map(made::at));
    let events = [
        (0, "an acceptance"),
        (1, "a first task"),
        (2, "a second task"),
        (4, "a reply's completion"),
    ];
    for (at, what) in events {
        let mut history = history.clone();
        history[at] = untimed(history[at].clone());
        assert_eq!(drive::times(&history), None, "{what} with no time");
    }
    let dir = TempDir::new();
    let updates = vec![update(&dir, "u-1", Some(Outcome::Completed), 1)];
    let run = load_run(updates, made::at(0), made::at(1_000));
    let fault = "update u-1: its history gives no times: its acceptance, a workflow task or its \
                 reply's completion has none";
    assert_eq!(line(&run), Err(Fault(fault.into())));
    let late = record::accepted_late(&run.updates, made::at(0), Duration::from_secs(1));
    assert_eq!(late, Err(Fault(fault.into())));
}

/// An activity stands open at a moment where the history schedules it by then and completes it
/// behind it, as the successor's assignment behind a handoff does while the owner's stands
/// completed, each event typed as the server records it. Rejects a reading that takes any
/// completed assignment as no activity open, and one that reads an activity's end by its event's
/// type and leaves the completion's out.
#[test]
fn an_activity_scheduled_and_not_completed_by_a_moment_stands_open_at_it() {
    use made::{completed, event, scheduled};
    let assign = || scheduled("Activities::assign", Some(60));
    let events = [
        event(5, 0, assign()),
        event(7, 1_000, completed(5)),
        event(9, 3_000, assign()),
        event(11, 5_000, completed(9)),
    ];
    let open: Vec<bool> = [0, 2, 4, 6]
        .map(|s| drive::open_at(&events, made::at(s * 1_000)))
        .into();
    assert_eq!(open, [true, false, true, false]);
}

/// An activity of one attempt that was canceled ahead of its start, as the owner's assignment
/// that a handoff cancels while the successor's completes, or timed out ahead of it, has ended by
/// that event, and so has an install whose worker reported its failure. An install started at 1 s
/// that the server timed out at 4 s, 3 s of no heartbeat behind its start, stands open until the
/// start-to-close timeout of 60 s behind its start: at 60 s, and not at 61 s. Rejects a reading
/// that ends an activity on its completion alone, under which a canceled assignment stands open
/// for good, and one that takes the server's timeout as the end of a command that the worker may
/// still run. The server writes no start of a retried activity that ends between two attempts, so
/// the first half holds while the runtime retries no activity that starts a command. Each activity
/// is read by its own events: beside that install an application of one attempt, with 120 s, that
/// completed at 1 s changes none of the four readings. Rejects a reading that takes the last
/// attempt's start, or the timeout, of another activity of the history as this one's.
#[test]
fn an_activity_canceled_failed_or_timed_out_by_a_moment_has_ended_by_it() {
    use made::{canceled, completed, event, failed, scheduled, started, timed_out};
    let assign = || scheduled("Activities::assign", Some(60));
    let open = |events: &[made::HistoryEvent], at: [u64; 4]| {
        at.map(|s| drive::open_at(events, made::at(s * 1_000)))
    };
    for end in [canceled(5), timed_out(5)] {
        let events = [
            event(5, 0, assign()),
            event(7, 1_000, end),
            event(9, 3_000, assign()),
            event(11, 5_000, completed(9)),
        ];
        let read = open(&events, [0, 2, 4, 6]);
        assert_eq!(read, [true, false, true, false], "{events:?}");
    }
    let ran = |end| {
        [
            event(5, 0, scheduled("Activities::install", Some(60))),
            event(6, 1_000, started(5, 1)),
            event(7, 4_000, end),
        ]
    };
    let read = open(&ran(failed(5)), [3, 4, 60, 61]);
    assert_eq!(read, [true, false, false, false], "a failure reported");
    let read = open(&ran(timed_out(5)), [3, 4, 60, 61]);
    assert_eq!(
        read,
        [true, true, true, false],
        "a started attempt timed out"
    );
    let mut beside = vec![
        event(1, 0, scheduled("Activities::apply", Some(120))),
        event(2, 0, started(1, 1)),
        event(3, 1_000, completed(1)),
    ];
    beside.extend(ran(timed_out(5)));
    let read = open(&beside, [3, 4, 60, 61]);
    assert_eq!(read, [true, true, true, false], "beside an application");
}

/// An update's times are read from its history as the stack recorded one of the short form's
/// updates, its moments rounded to the millisecond: the acceptance is the start event, the
/// tasks are the workflow tasks started, at 6, 29, 123, 153, 183 and 205 ms, and the reply is
/// the completion at 200 ms of the activity that writes the result, the last of its four
/// activities. Rejects tasks read where they are scheduled, the first at 0 ms, an acceptance
/// read at the first task's start, and a reply read from another activity's completion, as
/// the assignment's at 24 ms. A history cut ahead of the reply's completion holds no reply, and
/// one with no start event no times.
#[test]
fn an_updates_times_are_read_from_its_history_as_the_stack_records_it() {
    use temporalio_common::protos::temporal::api::common::v1::ActivityType;
    use temporalio_common::protos::temporal::api::enums::v1::EventType::{self, *};
    use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;
    use temporalio_common::protos::temporal::api::history::v1::*;
    let t = |ms: u64| SystemTime::UNIX_EPOCH + Duration::from_millis(1_000_000 + ms);
    // An event's attributes where it schedules the activity `name`, or completes the one that
    // the event `of` scheduled.
    let scheduled = |name: &str| {
        let activity_type = Some(ActivityType { name: name.into() });
        Attributes::ActivityTaskScheduledEventAttributes(ActivityTaskScheduledEventAttributes {
            activity_type,
            ..Default::default()
        })
    };
    let completed = |of: i64| {
        Attributes::ActivityTaskCompletedEventAttributes(ActivityTaskCompletedEventAttributes {
            scheduled_event_id: of,
            ..Default::default()
        })
    };
    // The recorded history: each event's type, its moment in ms behind the first, and its
    // attributes where the reading takes them; an event's id is its place, from 1.
    let recorded: [(EventType, u64, Option<Attributes>); 35] = [
        (WorkflowExecutionStarted, 0, None),
        (WorkflowTaskScheduled, 0, None),
        (WorkflowTaskStarted, 6, None),
        (WorkflowTaskCompleted, 15, None),
        (TimerStarted, 15, None),
        (TimerStarted, 15, None),
        (
            ActivityTaskScheduled,
            15,
            Some(scheduled("Activities::assign")),
        ),
        (ActivityTaskStarted, 15, None),
        (ActivityTaskCompleted, 24, Some(completed(7))),
        (WorkflowTaskScheduled, 24, None),
        (WorkflowTaskStarted, 29, None),
        (WorkflowTaskCompleted, 38, None),
        (WorkflowExecutionSignaled, 119, None),
        (WorkflowTaskScheduled, 119, None),
        (WorkflowTaskStarted, 123, None),
        (WorkflowTaskCompleted, 129, None),
        (
            ActivityTaskScheduled,
            129,
            Some(scheduled("Activities::apply")),
        ),
        (ActivityTaskStarted, 129, None),
        (ActivityTaskCompleted, 148, Some(completed(17))),
        (WorkflowTaskScheduled, 148, None),
        (WorkflowTaskStarted, 153, None),
        (WorkflowTaskCompleted, 159, None),
        (
            ActivityTaskScheduled,
            159,
            Some(scheduled("Activities::verify")),
        ),
        (ActivityTaskStarted, 159, None),
        (ActivityTaskCompleted, 176, Some(completed(23))),
        (WorkflowTaskScheduled, 176, None),
        (WorkflowTaskStarted, 183, None),
        (WorkflowTaskCompleted, 189, None),
        (
            ActivityTaskScheduled,
            189,
            Some(scheduled("Activities::reply")),
        ),
        (ActivityTaskStarted, 189, None),
        (ActivityTaskCompleted, 200, Some(completed(29))),
        (WorkflowTaskScheduled, 200, None),
        (WorkflowTaskStarted, 205, None),
        (WorkflowTaskCompleted, 215, None),
        (WorkflowExecutionCompleted, 215, None),
    ];
    let events: Vec<HistoryEvent> = (1..)
        .zip(recorded)
        .map(|(event_id, (kind, ms, attributes))| HistoryEvent {
            event_id,
            event_time: Some(t(ms).into()),
            event_type: kind as i32,
            attributes,
            ..Default::default()
        })
        .collect();
    let times = drive::times(&events).expect("the times of a whole history");
    assert_eq!(times.accepted, t(0));
    assert_eq!(times.tasks, [6, 29, 123, 153, 183, 205].map(t));
    assert_eq!(times.replied, Some(t(200)));
    let cut = drive::times(&events[..30]).expect("the times of a history cut");
    assert_eq!(cut.replied, None);
    assert_eq!(drive::times(&events[1..]), None);
}

/// A recovery's first task is the first task behind the kill that a worker completed, as its
/// update's history names it by its start's id. An update open at the kill has a task started
/// 1 s behind it that timed out, as one the server handed to the killed worker's poll ahead of
/// its drop does, and one started 2 s behind it that a worker completed: they give 2 s. The
/// same history with the completed task taken out holds no task behind the kill that a worker
/// completed, and is refused. Rejects a first task read over every task started, which reads
/// 1 s and gives the second history a figure.
#[test]
fn a_recoverys_first_task_is_the_first_behind_the_kill_that_a_worker_completed() {
    use temporalio_common::protos::temporal::api::common::v1::ActivityType;
    use temporalio_common::protos::temporal::api::enums::v1::EventType::{self, *};
    use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;
    use temporalio_common::protos::temporal::api::history::v1::*;
    let dir = TempDir::new();
    let open = update(&dir, "u-1", Some(Outcome::Completed), 1);
    let s = Duration::from_secs;
    // The history's first moment, a second ahead of the kill; its result appears 4 s behind.
    let base = written(&open) - s(4);
    let kill = base + s(1);
    let reply =
        Attributes::ActivityTaskScheduledEventAttributes(ActivityTaskScheduledEventAttributes {
            activity_type: Some(ActivityType {
                name: "Activities::reply".into(),
            }),
            ..Default::default()
        });
    let replied =
        Attributes::ActivityTaskCompletedEventAttributes(ActivityTaskCompletedEventAttributes {
            scheduled_event_id: 6,
            ..Default::default()
        });
    let task_done =
        Attributes::WorkflowTaskCompletedEventAttributes(WorkflowTaskCompletedEventAttributes {
            started_event_id: 4,
            ..Default::default()
        });
    // Each event's type, its moment in ms behind the first, and its attributes; its id is its
    // place, from 1.
    let recorded: [(EventType, u64, Option<Attributes>); 7] = [
        (WorkflowExecutionStarted, 0, None),
        (WorkflowTaskStarted, 2_000, None),
        (WorkflowTaskTimedOut, 2_500, None),
        (WorkflowTaskStarted, 3_000, None),
        (WorkflowTaskCompleted, 3_100, Some(task_done)),
        (ActivityTaskScheduled, 3_100, Some(reply)),
        (ActivityTaskCompleted, 4_000, Some(replied)),
    ];
    let events: Vec<HistoryEvent> = (1..)
        .zip(recorded)
        .map(|(event_id, (kind, ms, attributes))| HistoryEvent {
            event_id,
            event_time: Some((base + Duration::from_millis(ms)).into()),
            event_type: kind as i32,
            attributes,
            ..Default::default()
        })
        .collect();
    let run = |events: &[HistoryEvent]| {
        let mut open = open.clone();
        open.times = drive::times(events);
        let window = Window {
            start: kill - s(10),
            end: kill,
        };
        line(&Run {
            example: EXAMPLE.into(),
            parameters: json!({}),
            kind: Kind::Recovery {
                window,
                kill,
                open: vec![0],
            },
            updates: vec![open],
            figures: Map::new(),
        })
    };
    let read = run(&events).expect("a recovery with a task completed behind the kill");
    let read: Value = serde_json::from_str(&read).expect("the line is JSON");
    assert_eq!(read["figures"]["recovery_first_task_s"], 2.0);
    let timed_out: Vec<HistoryEvent> = (events.iter())
        .filter(|event| ![4, 5].contains(&event.event_id))
        .cloned()
        .collect();
    let fault = run(&timed_out).expect_err("no task behind the kill completed");
    assert_eq!(
        fault.0,
        "no workflow task started behind the kill was completed"
    );
}

/// An update's request is the example's with its id, its deadlines moved, and its target and
/// result inside the update's own directory whatever paths the example names: an example whose
/// target is `board` and whose result is `out/result.json`, both inside its own directory, gives
/// `dashboard` and `result.json` as well. Rejects a request that keeps the example's paths, which
/// would write outside the run's directory, and one that keeps those it reads as safe.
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
    let inside = example.replace("/elsewhere", "board");
    let inside = inside.replace("../result.json", "out/result.json");
    let inside = drive::laid_request(&inside, "u-7", 60).expect("a request");
    assert_eq!(serde_json::from_str::<Value>(&inside).expect("JSON"), laid);
    assert!(drive::laid_request("[]", "u-7", 0).is_err());
    let huge = example.replace("120", &u64::MAX.to_string());
    assert!(drive::laid_request(&huge, "u-7", 60).is_err());
}

/// A run's requests are read from its own copy of the example: with the deadlines 20 and 120 s
/// copied as a run copies them, 30 and 300 s written into the example that the caller named leave
/// the request at 20 and 120 s, and written into the run's copy they are the request's; a copy
/// that repeats `change` is refused by the runtime's reader, as the example's own is. Rejects a
/// request read from the caller's directory, under which an edit during a run changes its updates,
/// and a copy read by the harness's rewrite alone, which keeps the last of two values.
#[test]
fn a_runs_requests_are_read_from_its_copy_of_the_example() {
    let dir = TempDir::new();
    let (named, work) = (dir.path().join("named"), dir.path().join("work"));
    let shipped = fs::read_to_string(common::example("request.json")).expect("read");
    let shipped: Value = serde_json::from_str(&shipped).expect("the shipped request");
    let write = |example: &Path, duty: u64, deadline: u64| {
        let mut request = shipped.clone();
        request["duty_deadline_seconds"] = duty.into();
        request["deadline_seconds"] = deadline.into();
        fs::write(example.join("request.json"), request.to_string()).expect("the request");
    };
    let read = || {
        let laid = drive::copied_request(&work, "u-1", 0).expect("a request");
        let laid: Value = serde_json::from_str(&laid).expect("JSON");
        ["duty_deadline_seconds", "deadline_seconds"].map(|field| laid[field].as_u64())
    };
    fs::create_dir(&named).expect("the example");
    fs::create_dir(&work).expect("the run's directory");
    write(&named, 20, 120);
    let copy = work.join("example");
    drive::copy_example(&named, &copy).expect("the copy");
    write(&named, 30, 300);
    assert_eq!(read(), [Some(20), Some(120)], "the example edited");
    write(&named, 20, 120);
    write(&copy, 30, 300);
    assert_eq!(read(), [Some(30), Some(300)], "the copy edited");
    let text = fs::read_to_string(copy.join("request.json")).expect("the copy's request");
    let twice = text.replacen("\"change\":", "\"change\":\"another\",\"change\":", 1);
    assert_ne!(twice, text, "the request names its change");
    fs::write(copy.join("request.json"), twice).expect("a request that repeats a field");
    let why = drive::copied_request(&work, "u-1", 0).expect_err("a request the reader refuses");
    let refused = why.starts_with("the example's request is refused: ") && why.contains("change");
    assert!(refused, "{why}");
}

/// The run's copy of an example holds the request itself where the example holds a link at its
/// name, and every other link as the link it is: a relative link to a file beside the example and a
/// link by the whole path both give the text that the file held at the copy, also once that file has
/// another. A link to a directory is an error. Rejects a copy that lays the link, under which the
/// run reads the file as it now stands.
/// A 196,609-byte request exceeds the 196,608-byte copy limit, so `copy_for_run` rejects it before
/// creating the run's directory, both as the example's file and as a link's target.
#[test]
fn a_runs_copy_holds_the_request_that_a_link_of_the_example_leads_to() {
    use std::os::unix::fs::symlink;
    let dir = TempDir::new();
    let shipped = fs::read_to_string(common::example("request.json")).expect("read");
    let request = |change: &str| {
        let mut request: Value = serde_json::from_str(&shipped).expect("the shipped request");
        request["change"] = change.into();
        request.to_string()
    };
    let beside = dir.write("beside.json", "");
    let links = [Path::new("../beside.json"), beside.as_path()];
    for (n, link) in links.into_iter().enumerate() {
        fs::write(&beside, request("at the copy")).expect("the request");
        let example = dir.path().join(format!("example-{n}"));
        fs::create_dir(&example).expect("the example");
        symlink(link, example.join("request.json")).expect("the request's link");
        symlink("data", example.join("other")).expect("another link");
        fs::create_dir(dir.path().join(format!("run-{n}"))).expect("the run's directory");
        let copy = dir.path().join(format!("run-{n}/example"));
        drive::copy_for_run(&example, &copy).expect("the copy");
        fs::write(&beside, request("behind it")).expect("another request");
        let laid = fs::read_to_string(copy.join("request.json")).expect("the run's request");
        assert_eq!(laid, request("at the copy"), "{link:?}");
        let other = fs::read_link(copy.join("other")).expect("the other link");
        assert_eq!(other, Path::new("data"));
    }
    let example = dir.path().join("example-2");
    fs::create_dir(&example).expect("the example");
    let (named, run) = (example.join("request.json"), dir.path().join("run-2"));
    symlink(".", &named).expect("a link to a directory");
    let refused = || drive::copy_for_run(&example, &run).expect_err("no request");
    let why = refused().to_string();
    assert_eq!(
        why,
        "the example's request is refused: it is no regular file"
    );
    let long = format!("{shipped}{}", " ".repeat(196_609 - shipped.len()));
    fs::write(&beside, &long).expect("a long request");
    fs::remove_file(&named).expect("the link goes");
    symlink("../beside.json", &named).expect("a link to the long request");
    let linked = refused().to_string();
    fs::remove_file(&named).expect("the link goes");
    fs::write(&named, &long).expect("the long request itself");
    for why in [linked, refused().to_string()] {
        assert!(why.contains("196608"), "{why}");
    }
    assert!(!run.exists(), "a refused example was copied");
}

/// The example's request is read as the runtime reads a request: the shipped one gives its text,
/// and refused, each by the reader's own words, are one that repeats `change`, one a byte above the
/// 196,608 bytes that a request may have, and a pipe, whose read would not return, as is a link to
/// one. The reads run on a thread with a bound. Rejects a request read by the harness's rewrite
/// alone, which keeps the last of two values and takes a text of any size.
#[test]
fn the_examples_request_is_read_as_the_runtime_reads_a_request() {
    let dir = TempDir::new();
    let shipped = common::example("request.json");
    let text = fs::read_to_string(&shipped).expect("the shipped request");
    assert_eq!(drive::example_request(&shipped), Ok(text.clone()));
    let change = "\"change\": \"another\",\n  \"change\":";
    let repeated = dir.write("repeated.json", &text.replace("\"change\":", change));
    let long = format!("{text}{}", " ".repeat(196_609 - text.len()));
    let long = dir.write("long.json", &long);
    let (piped, linked) = (dir.path().join("pipe"), dir.path().join("link"));
    pipe(&piped);
    std::os::unix::fs::symlink(&piped, &linked).expect("a link to the pipe");
    let reasons = [
        (repeated, "change"),
        (long, "196608"),
        (piped, "it is no regular file"),
        (linked, "it is no regular file"),
    ];
    for (path, reason) in reasons {
        let (told, read) = std::sync::mpsc::channel();
        let asked = path.clone();
        std::thread::spawn(move || told.send(drive::example_request(&asked)));
        let read = read.recv_timeout(Duration::from_secs(5));
        let read = read.unwrap_or_else(|_| panic!("the read of {path:?} does not return"));
        let why = read.expect_err("a request that the reader refuses");
        assert!(
            why.starts_with("the example's request is refused: "),
            "{why}"
        );
        assert!(why.contains(reason), "{why}");
    }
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
        "worker_own_cpu_per_completion_ms",
        "worker_commands_cpu_per_completion_ms",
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
/// of them differs, a parameter among them, nor where both lack one of the three.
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
        &line("dashboard-update-1", "load", 1.0)
    ));
    assert!(!rules::comparable(
        &one,
        &line(rules::WORKLOAD, "idle", 1.0)
    ));
    assert!(!rules::comparable(
        &one,
        &line(rules::WORKLOAD, "load", 4.0)
    ));
    for key in ["workload", "scenario", "parameters"] {
        let mut lacks = one.clone();
        lacks.as_object_mut().expect("a line").remove(key);
        assert!(!rules::comparable(&lacks, &lacks), "both lack {key}");
    }
}

/// Two arms that start another count of updates at one rate are not compared, and the refusal
/// names both counts. At 416.7 a second over 593 s the interval is 2399809 ns, of which 247103 span
/// the window with 3327 ns over and 247102 do not, so 247103 updates start; a revision that counts
/// the 247103.1 of rate times seconds up starts 247104. The same two arms with one count compare.
/// Rejects arms held to the identifier, the scenario and the parameters alone.
#[test]
fn arms_that_start_another_count_at_one_rate_are_not_compared() {
    let compared = |base_starts: u64| {
        let dir = TempDir::new();
        let line = |started: u64| {
            let mut line = run_line(416.7, json!({"latency_p95_ms": 5})).expect("a line");
            line["counts"]["started"] = json!(started);
            line["counts"]["completed"] = json!(started);
            Some(line)
        };
        let head = arm(&dir, "head", &[line(rules::arrivals(416.7, 593))]);
        let base = arm(&dir, "base", &[line(base_starts)]);
        let base = base.to_str().expect("a path").to_owned();
        let args = ["--runs", "1", "--base", "0abc", "--base-run", &base];
        reported(&head, &args)
    };
    let refused = compared(247_104).expect_err("arms of two counts");
    let counts = [
        "and starts 247104 updates, against ",
        " and 247103); no figure",
    ];
    for count in counts {
        assert!(refused.contains(count), "{refused}");
    }
    let report = compared(247_103).expect("arms of one count");
    assert_eq!(row(&report, "latency_p95_ms").last(), Some(&"inconclusive"));
}

/// A program `name` in `dir` that runs the shell script `script`. The program is copied by a
/// process of its own, so no process of the tests holds it open when it starts.
fn stand_in(dir: &Path, name: &str, script: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let (text, program) = (dir.join(format!("{name}.text")), dir.join(name));
    fs::write(&text, script).expect("write the script");
    let copied = std::process::Command::new("cp")
        .arg(text)
        .arg(&program)
        .status();
    assert!(copied.is_ok_and(|status| status.success()), "copy {name}");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("its mode");
    program
}

/// An arm's stand-in in `dir`: a program that records its words in the file `calls` and prints
/// the line of its run, the n-th of `lines` at its n-th call; a run that has none ends at
/// status 1 and prints nothing.
fn arm(dir: &TempDir, name: &str, lines: &[Option<Value>]) -> std::path::PathBuf {
    for (n, line) in (1..).zip(lines) {
        if let Some(line) = line {
            dir.write(&format!("{name}.{n}"), &format!("{line}\n"));
        }
    }
    let script = "#!/bin/sh\ncd \"$(dirname \"$0\")\" || exit 2\nname=$(basename \"$0\")\n\
                  echo \"$name $*\" >>calls\n\
                  exec cat \"$name.$(grep -c \"^$name \" calls)\" 2>/dev/null\n";
    stand_in(dir.path(), name, script)
}

/// The line of a load run with the figures `figures`.
fn run_line(rate: f64, figures: Value) -> Option<Value> {
    Some(json!({
        "workload": rules::WORKLOAD, "scenario": "load", "parameters": {"rate": rate},
        "example": EXAMPLE,
        "counts": {"started": 5, "completed": 5, "failed": 0, "timed_out": 0},
        "figures": figures,
    }))
}

/// The report of the program `head` under the options `args`, or why there is none, as cargo names
/// no tree and no worker's program to it.
fn reported(head: &Path, args: &[&str]) -> Result<String, String> {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let options = program::parse(&args).expect("options");
    program::reported(head, &[None, None], &options)
}

/// The digest of the tree's own example, read from a copy made as a run makes it.
fn trees_digest() -> String {
    let copy = TempDir::new();
    let copy = copy.path().join("example");
    drive::copy_for_run(&common::example(""), &copy).expect("a run's copy");
    drive::example_digest(&copy).expect("a digest")
}

/// The words of the report's row of the figure `name`.
fn row<'a>(report: &'a str, name: &str) -> Vec<&'a str> {
    let row = report.lines().find(|line| line.starts_with(name));
    row.expect(name).split_whitespace().collect()
}

/// A report gives each count and figure with its least, median and greatest over its runs, of
/// 30, 10 and 20 ms the row `10 / 20 / 30`, states its runs' digest of the example, here a
/// caller's, beside the tree's own, and hands each run its scenario and the caller's values. Of the
/// tree it names a commit and its example's place in it, and of the host its architecture, cores and
/// memory: rejects a report that holds another path, as the tree's or a program's, or a host's name,
/// one that says "the tree's" of a caller's directory, and one that names the caller's digest as the
/// tree's.
#[test]
fn a_report_gives_each_figure_over_its_runs_and_of_the_host_its_shape_alone() {
    let dir = TempDir::new();
    let lines = [30.0, 10.0, 20.0].map(|p95| run_line(2.0, json!({"latency_p95_ms": p95})));
    let head = arm(&dir, "head", &lines);
    let args = [
        "--runs",
        "3",
        "--rate",
        "2",
        "--seconds",
        "7",
        "--example",
        "copy",
    ];
    let report = reported(&head, &args).expect("a report");
    assert_eq!(
        row(&report, "started"),
        ["started", "5", "/", "5", "/", "5"]
    );
    let p95 = ["latency_p95_ms", "10", "/", "20", "/", "30"];
    assert_eq!(row(&report, "latency_p95_ms"), p95);
    let tree = trees_digest();
    let stated = format!(
        "The example's digest is {EXAMPLE}, a directory of the caller's; the tree's \
         examples/dashboard-update reads {tree}."
    );
    assert_eq!(report.lines().nth(2), Some(stated.as_str()));
    let calls = fs::read_to_string(dir.path().join("calls")).expect("the calls");
    let call = "head run --scenario load --rate 2 --seconds 7 --example copy\n";
    assert_eq!(calls, call.repeat(3));
    let named = report
        .lines()
        .nth(1)
        .expect("the line of the commit and the host");
    let parts = named.strip_prefix("The harness at ");
    let (commit, host) = parts
        .and_then(|rest| rest.rsplit_once(", on "))
        .expect(named);
    let hex = |text: &str| text.len() == 40 && text.bytes().all(|b| b.is_ascii_hexdigit());
    let state = |rest: &'static str| commit.strip_prefix("commit ")?.strip_suffix(rest);
    let committed =
        state(", its tracked files as committed").or(state(" with changes to its tracked files"));
    assert!(
        commit == "an unknown commit" || committed.is_some_and(hex),
        "{named}"
    );
    let words: Vec<&str> = host.split(' ').collect();
    let count = |at: usize| words.get(at).filter(|word| word.parse::<u32>().is_ok());
    let (cores, memory) = (count(4).expect(named), count(7).expect(named));
    let arch = std::env::consts::ARCH;
    let shape = format!("a host of {arch}, {cores} cores and {memory} GiB of memory.");
    assert_eq!(host, shape);
    let path = report
        .split_whitespace()
        .find(|word| !["/", "examples/dashboard-update"].contains(word) && word.contains('/'));
    assert_eq!(path, None, "the report holds a path");
}

/// A run that gives no line leaves the command with no report and no later run: of three
/// runs whose second ends at status 1, the report is the reason alone and the third does not
/// start. Rejects a report over the runs that gave a line.
#[test]
fn a_run_with_no_line_leaves_no_report_and_starts_no_later_run() {
    let dir = TempDir::new();
    let line = || run_line(1.0, json!({"latency_p95_ms": 10.0}));
    let head = arm(&dir, "head", &[line(), None, line()]);
    let why = reported(&head, &["--runs", "3"]).expect_err("no report");
    let expected = "run 2 of 3 (head) gave no line: it ended, exit status: 1; no figure is printed";
    assert_eq!(why, expected);
    let calls = fs::read_to_string(dir.path().join("calls")).expect("the calls");
    assert_eq!(calls, "head run --scenario load\n".repeat(2));
}

/// A run whose last line is no line of a run leaves no report, and the command says which run and
/// where its line leaves the form. Each spoiled line stands as the second of two runs behind a
/// whole one, and the whole line in its place gives a report over both, as does one whose figure
/// is 0, with the row `0 / 0 / 10`. Rejects a reader that takes any JSON value as a line, which
/// reports a row over the runs that hold its name; of the first eight, that reader refuses the
/// array and the line with no workload in other words, as arms whose workloads differ. The thirteen
/// behind them hold each further clause of the form: rejects a check that takes a scenario of any
/// kind, parameters that are a list or absent, an example with no digest, one in upper case, one a
/// digit short or long or one with a letter behind `f`, a count that is empty or below 0, a figure
/// that is a list, a count that the first line lacks, or a line whose one figure has another name
/// than the first line's. A line that lacks any one of the four counts is refused where no other
/// line stands beside it, as is one whose further count is text or whose figure that no comparison
/// judges stands below 0, and a base arm's negative latencies, whose row would read the head
/// `slower`, are refused. A base arm's line is held to the command's first line, the head's: one
/// with a figure more is refused, where a check against its own arm's first line gives a report
/// with no row of that figure.
#[test]
fn a_line_that_is_no_line_of_a_run_leaves_no_report() {
    let whole = || run_line(1.0, json!({"latency_p95_ms": 10.0})).expect("a line");
    let reported_over = |lines: Vec<Value>| {
        let dir = TempDir::new();
        let runs = lines.len().to_string();
        let head = arm(
            &dir,
            "head",
            &lines.into_iter().map(Some).collect::<Vec<_>>(),
        );
        reported(&head, &["--runs", &runs])
    };
    // The whole line with one value set, and with one name taken out of the object at `at`.
    let set = |section: &str, name: &str, value: Value| {
        let mut line = whole();
        line[section][name] = value;
        line
    };
    let without = |at: &str, name: &str| {
        let mut line = whole();
        let object = line.pointer_mut(at).and_then(Value::as_object_mut);
        object.and_then(|object| object.remove(name)).expect(name);
        line
    };
    let top = |name: &str, value: Value| {
        let mut line = whole();
        line[name] = value;
        line
    };
    let cases = [
        (
            without("/counts", "completed"),
            "it lacks the count completed",
        ),
        (
            set("counts", "failed", json!("0")),
            "its count failed is \"0\", no whole number of 0 or more",
        ),
        (
            set("counts", "started", json!(5.5)),
            "its count started is 5.5, no whole number of 0 or more",
        ),
        (without("", "figures"), "its figures are no object"),
        (
            set("figures", "latency_p95_ms", json!("10")),
            "its figure latency_p95_ms is \"10\", no number of 0 or more",
        ),
        (
            set("figures", "worker_peak_mib", json!(20.0)),
            "its figures are not the first line's: one of the two lacks worker_peak_mib",
        ),
        (json!([whole()]), "its workload is no text"),
        (without("", "workload"), "its workload is no text"),
        (top("scenario", json!(7)), "its scenario is no text"),
        (
            top("parameters", json!([1.0])),
            "its parameters are no object",
        ),
        (without("", "parameters"), "its parameters are no object"),
        (without("", "example"), "it states no digest of its example"),
        (
            top("example", json!(EXAMPLE.to_uppercase())),
            "it states no digest of its example",
        ),
        (
            top("example", json!(EXAMPLE[1..])),
            "it states no digest of its example",
        ),
        (
            top("example", json!(format!("{EXAMPLE}0"))),
            "it states no digest of its example",
        ),
        (
            top("example", json!(format!("g{}", &EXAMPLE[1..]))),
            "it states no digest of its example",
        ),
        (
            set("counts", "failed", json!(-1)),
            "its count failed is -1, no whole number of 0 or more",
        ),
        (
            set("counts", "failed", json!(null)),
            "its count failed is null, no whole number of 0 or more",
        ),
        (
            set("figures", "latency_p95_ms", json!([10.0])),
            "its figure latency_p95_ms is [10.0], no number of 0 or more",
        ),
        (
            set("counts", "open_at_kill", json!(1)),
            "its counts are not the first line's: one of the two lacks open_at_kill",
        ),
        (
            run_line(1.0, json!({"latency_median_ms": 10.0})).expect("a line"),
            "its figures are not the first line's: one of the two lacks latency_p95_ms",
        ),
    ];
    let refused = |number: usize, of: usize, arm: &str, why: &str| {
        format!(
            "run {number} of {of} ({arm}) gave no line: its last line is no line of a run: {why}; \
             no figure is printed"
        )
    };
    for (line, why) in cases {
        let report = reported_over(vec![whole(), line]);
        assert_eq!(report, Err(refused(2, 2, "head", why)));
    }
    let both = reported_over(vec![whole(), whole()]).expect("a report over whole lines");
    let p95 = ["latency_p95_ms", "10", "/", "10", "/", "10"];
    assert_eq!(row(&both, "latency_p95_ms"), p95);
    let zero = reported_over(vec![whole(), set("figures", "latency_p95_ms", json!(0))]);
    let zero = zero.expect("a report over a figure of 0");
    let p95 = ["latency_p95_ms", "0", "/", "0", "/", "10"];
    assert_eq!(row(&zero, "latency_p95_ms"), p95);
    for count in ["started", "completed", "failed", "timed_out"] {
        let alone = reported_over(vec![without("/counts", count)]);
        let why = format!("it lacks the count {count}");
        assert_eq!(alone, Err(refused(1, 1, "head", &why)));
    }
    let alone = [
        (
            set("counts", "open_at_kill", json!("8")),
            "its count open_at_kill is \"8\", no whole number of 0 or more",
        ),
        (
            set("figures", "worker_cpu_ms", json!(-1)),
            "its figure worker_cpu_ms is -1, no number of 0 or more",
        ),
    ];
    for (line, why) in alone {
        let alone = reported_over(vec![line]);
        assert_eq!(alone, Err(refused(1, 1, "head", why)));
    }
    let dir = TempDir::new();
    let lines = |least: i32| -> Vec<Option<Value>> {
        let latency = |n| run_line(1.0, json!({"latency_p95_ms": least + n}));
        (0..5).map(latency).collect()
    };
    let head = arm(&dir, "head", &lines(100));
    let base = arm(&dir, "base", &lines(-100));
    let base = base.to_str().expect("a path");
    let compared = reported(&head, &["--base", "0abc", "--base-run", base]);
    let why = "its figure latency_p95_ms is -100, no number of 0 or more";
    assert_eq!(compared, Err(refused(2, 10, "base", why)));
    let dir = TempDir::new();
    let head = arm(&dir, "head", &[Some(whole())]);
    let more = set("figures", "worker_peak_mib", json!(20.0));
    let base = arm(&dir, "base", &[Some(more)]);
    let base = base.to_str().expect("a path");
    let compared = reported(
        &head,
        &["--runs", "1", "--base", "0abc", "--base-run", base],
    );
    let why = "its figures are not the first line's: one of the two lacks worker_peak_mib";
    assert_eq!(compared, Err(refused(2, 2, "base", why)));
}

/// A figure that a run of an arm holds no value of says in its row how many of that arm's runs
/// hold one, in a report of one arm as in a comparison, and an arm whose runs all hold it says
/// nothing of them. An arm's values 30, none and 20 give the row `20 / 20 / 30`, the median at
/// rank 1 of the 2 values, with `2 of 3`; an arm with no value at all reads `no value` with
/// `0 of 3`. Rejects a row with the spread alone, and one that counts the arm's runs.
#[test]
fn a_spread_over_a_part_of_an_arms_runs_says_how_many_hold_the_figure() {
    let lines = |values: [Option<f64>; 3]| {
        let line = |value| {
            let figures = json!({"latency_p95_ms": value, "worker_cpu_per_completion_ms": null});
            run_line(1.0, figures)
        };
        values.map(line)
    };
    let dir = TempDir::new();
    let head = arm(&dir, "head", &lines([Some(30.0), None, Some(20.0)]));
    let report = reported(&head, &["--runs", "3"]).expect("a report");
    let p95 = row(&report, "latency_p95_ms").join(" ");
    assert_eq!(p95, "latency_p95_ms 20 / 20 / 30 (2 of 3)");
    let empty = row(&report, "worker_cpu_per_completion_ms").join(" ");
    assert_eq!(empty, "worker_cpu_per_completion_ms no value (0 of 3)");
    let dir = TempDir::new();
    let head = arm(&dir, "head", &lines([10.0, 11.0, 12.0].map(Some)));
    let base = arm(&dir, "base", &lines([Some(30.0), None, Some(20.0)]));
    let base = base.to_str().expect("a path");
    let args = ["--runs", "3", "--base", "0abc", "--base-run", base];
    let compared = reported(&head, &args).expect("a comparison");
    let p95 = row(&compared, "latency_p95_ms").join(" ");
    let read = "latency_p95_ms 10 / 11 / 12 20 / 20 / 30 (2 of 3) \
                inconclusive, a run holds no value";
    assert_eq!(p95, read);
}

/// A cell that its count makes wider than its column moves its row and runs into no other: a base
/// arm of 11 runs, 10 of which hold the figure, writes a cell of 32 characters, two blanks behind
/// the head's greatest value. Rejects a table that pads each cell to its column alone, whose row
/// reads `5.0074.934`.
#[test]
fn a_cell_wider_than_its_column_stands_apart_from_the_one_ahead_of_it() {
    let dir = TempDir::new();
    let lines = |values: [Option<f64>; 11]| {
        values.map(|value| run_line(1.0, json!({"queue_delay_median_ms": value})))
    };
    let (head, base) = (
        [
            4.893, 4.9, 4.91, 4.92, 4.93, 4.958, 4.96, 4.97, 4.98, 4.99, 5.007,
        ]
        .map(Some),
        [4.934, 4.94, 4.95, 4.96, 4.962, 4.97, 4.98, 4.99, 5.0, 5.02].map(Some),
    );
    let mut holed = [None; 11];
    holed[..10].copy_from_slice(&base);
    let head = arm(&dir, "head", &lines(head));
    let base = arm(&dir, "base", &lines(holed));
    let base = base.to_str().expect("a path");
    let args = ["--runs", "11", "--base", "0abc", "--base-run", base];
    let report = reported(&head, &args).expect("a comparison");
    let row = report.lines().find(|line| line.starts_with("queue_delay"));
    let due = "queue_delay_median_ms                           4.893 / 4.958 / 5.007  \
               4.934 / 4.962 / 5.020 (10 of 11)  inconclusive, a run holds no value";
    assert_eq!(row, Some(due));
}

/// A comparison runs its arms by turns, the head first in the odd pairs and the base first in
/// the even ones, and reads each judged figure over every run of both arms. Over six runs an
/// arm, latencies of 120 to 125 ms against 100 to 105 read `slower`, equal queue delays
/// `inconclusive`, and the count of updates is not judged; verified completions of 80 to 85 a
/// second against 100 to 105 would read `slower`, and read `inconclusive` where one run of the
/// head holds none. Over four runs an arm the same latencies read `inconclusive`, and arms whose
/// rates differ give no report, behind the first pair alone of the twelve runs asked. Rejects a
/// head that goes first in every pair, a table that judges the runs holding a value, a report that
/// compares arms whose workloads differ, and a comparison that makes every run ahead of the look.
#[test]
fn a_comparison_runs_its_arms_by_turns_and_reports_no_arms_whose_workloads_differ() {
    // The lines of an arm's runs; the run `lacks` names holds no verified completions.
    let lines = |rate: f64, latency: u32, verified: u32, runs: u32, lacks: Option<u32>| {
        let figures = |n: u32| {
            let verified = (lacks != Some(n)).then_some(verified + n);
            json!({"latency_p95_ms": latency + n, "queue_delay_p95_ms": 5,
                   "verified_per_second": verified})
        };
        let lines = (0..runs).map(|n| run_line(rate, figures(n)));
        lines.collect::<Vec<Option<Value>>>()
    };
    let compared = |runs: u32, base_rate: f64| {
        let dir = TempDir::new();
        let head = arm(&dir, "head", &lines(1.0, 120, 80, runs, Some(2)));
        let base = arm(&dir, "base", &lines(base_rate, 100, 100, runs, None));
        let (runs, base) = (runs.to_string(), base.to_str().expect("a path").to_owned());
        let args = ["--runs", &runs, "--base", "0abc", "--base-run", &base];
        let calls = || fs::read_to_string(dir.path().join("calls")).expect("the calls");
        (reported(&head, &args), calls())
    };
    let (report, calls) = compared(6, 1.0);
    let report = report.expect("a comparison");
    let order: Vec<&str> = calls.lines().filter_map(|l| l.split(' ').next()).collect();
    let (odd, even) = (["head", "base"], ["base", "head"]);
    assert_eq!(order, [odd, even, odd, even, odd, even].concat());
    let latency = row(&report, "latency_p95_ms");
    let spreads = ["120", "/", "122", "/", "125", "100", "/", "102", "/", "105"];
    assert_eq!(latency[1..], [&spreads[..], &["slower"]].concat());
    assert_eq!(
        row(&report, "queue_delay_p95_ms").last(),
        Some(&"inconclusive")
    );
    assert_eq!(row(&report, "started")[11..], ["not", "judged"]);
    let verified = row(&report, "verified_per_second");
    let no_value = ["inconclusive,", "a", "run", "holds", "no", "value"];
    assert_eq!(
        verified[1..9],
        ["80", "/", "83", "/", "85", "(5", "of", "6)"]
    );
    assert_eq!(verified[14..], no_value);
    let (four, _) = compared(4, 1.0);
    let four = four.expect("a comparison of four runs an arm");
    assert_eq!(row(&four, "latency_p95_ms").last(), Some(&"inconclusive"));
    let (differing, calls) = compared(6, 4.0);
    let why = differing.expect_err("arms whose rates differ");
    assert!(
        why.starts_with("the arms' workloads differ (base runs "),
        "{why}"
    );
    assert_eq!(calls.lines().count(), 2, "{calls}");
}

/// A figure that the harness's table of names does not hold reads as no figure of it beside its
/// spreads, where a count reads as not judged: two arms whose lines hold `latency_p59_ms`, of 120
/// to 124 ms against 100 to 104, and `latency_p95`, a name of the table cut short of its unit, get
/// no judgment of either. Rejects one reading for both, under which a figure misspelled in the
/// lines passes as one that no comparison judges, and a name read by its beginning.
#[test]
fn a_figure_that_the_table_of_names_does_not_hold_reads_so() {
    let dir = TempDir::new();
    let lines = |least: u32| {
        let figures = |n| json!({"latency_p59_ms": least + n, "latency_p95": least + n});
        let line = |n| run_line(1.0, figures(n));
        (0..5).map(line).collect::<Vec<Option<Value>>>()
    };
    let (head, base) = (
        arm(&dir, "head", &lines(120)),
        arm(&dir, "base", &lines(100)),
    );
    let base = base.to_str().expect("a path");
    let report = reported(&head, &["--base", "0abc", "--base-run", base]).expect("a report");
    let reading = |name: &str| row(&report, name)[11..].join(" ");
    assert_eq!(reading("latency_p59_ms"), "no figure of this harness");
    assert_eq!(reading("latency_p95"), "no figure of this harness");
    assert_eq!(reading("started"), "not judged");
}

/// The starts that the stand-in arms in `dir` recorded, each with its words.
fn starts(dir: &TempDir) -> Vec<String> {
    let calls = fs::read_to_string(dir.path().join("calls")).unwrap_or_default();
    calls.lines().map(String::from).collect()
}

/// A comparison of 5 runs an arm holds its arms to one example. Where the base arm's digest is
/// another than the head's it is refused at the first line that shows it, with both digests and no
/// run behind it, also where that line's figure is out of its form; with `--examples-differ` it
/// judges the arms, its head says that they ran two examples with both digests, and no arm is
/// handed the word, which stands ahead of the command's other words and takes none of them as a
/// value. Over one digest its head states that digest, and the word changes nothing. One arm whose
/// runs state two digests ends the command at the second, with the word as without it, in a
/// comparison as in a report of one arm. With `--example` the head states the tree's digest beside a
/// caller's one or two, and both refusals say that the directory changed and name the two runs by
/// their numbers in the command, by hand runs 1 and 2 across the arms, 2 and 3 of the base, 1 and 4
/// of the head and 1 and 2 of a report's one arm. Rejects a comparison that drops the digests, one
/// that reads the figures first, one that starts every run ahead of the look, a word that is handed
/// to an arm's `run`, one that takes a value, a word that waives an arm's own two digests, a head
/// that says nothing of the tree's example where a caller's arms differ, a refusal that offers the
/// word over a directory that changed, one that says so where no `--example` was given, and one that
/// names the arms and not the runs.
#[test]
fn a_comparison_holds_its_arms_to_one_example_unless_told_that_they_differ() {
    const OTHER: &str = "bb771b15a3ae044ec7b904da0d1428be30606f92421039b24263bd3747af7059";
    // The report over a head and a base whose runs state the digests `head` and `base`, the base's
    // latencies at `latency`, with the words `more`, and the arms' starts.
    let compared = |head: [&str; 5], base: [&str; 5], latency: i32, more: &[&str]| {
        let dir = TempDir::new();
        let lines = |examples: [&str; 5], latency: i32| {
            examples.map(|example| {
                let mut line = run_line(1.0, json!({"latency_p95_ms": latency}))?;
                line["example"] = json!(example);
                Some(line)
            })
        };
        let head = arm(&dir, "head", &lines(head, 200));
        let base = arm(&dir, "base", &lines(base, latency));
        let base = base.to_str().expect("a path");
        let args = [more, &["--base", "0abc", "--base-run", base]].concat();
        (reported(&head, &args), starts(&dir))
    };
    let word = &["--examples-differ"][..];
    let example = &["--example", "copy"][..];
    let tree = trees_digest();
    let start = |arm: &str| format!("{arm} run --scenario load");
    let turns = ["head", "base", "base", "head"].map(start);
    let handed = turns
        .each_ref()
        .map(|start| format!("{start} --example copy"));
    let changed = |earlier: u32, later: u32| {
        format!(
            "the example's directory copy changed under the command: run {earlier} read {EXAMPLE}, \
             run {later} read {OTHER}; no figure is printed; leave the directory as it is while the \
             command runs"
        )
    };
    for latency in [100, -100] {
        let refused = compared([EXAMPLE; 5], [OTHER; 5], latency, &[]);
        let why = format!(
            "the arms ran two examples (head: {EXAMPLE}, base: {OTHER}); no figure is compared; \
             --examples-differ compares them"
        );
        assert_eq!(refused, (Err(why), turns[..2].to_vec()));
        let refused = compared([EXAMPLE; 5], [OTHER; 5], latency, example);
        assert_eq!(refused, (Err(changed(1, 2)), handed[..2].to_vec()));
    }
    let (told, ran) = compared([EXAMPLE; 5], [OTHER; 5], 100, word);
    let told = told.expect("a comparison of two examples");
    let stated = |tree: &str| {
        format!(
            "\nBy --examples-differ, the arms ran two examples: the head's digest is {EXAMPLE}, the \
             base's {OTHER}.{tree}\n"
        )
    };
    assert!(told.contains(&stated("")), "{told}");
    assert_eq!(row(&told, "latency_p95_ms").last(), Some(&"slower"));
    assert_eq!(ran.len(), 10);
    for ran in ran {
        assert!(turns.contains(&ran), "an arm was started by {ran}");
    }
    let both = &[example, word].concat()[..];
    let (told, _) = compared([EXAMPLE; 5], [OTHER; 5], 100, both);
    let told = told.expect("a comparison of two examples with --example");
    let read = format!(" The tree's examples/dashboard-update reads {tree}.");
    assert!(told.contains(&stated(&read)), "{told}");
    let (one, _) = compared([EXAMPLE; 5], [EXAMPLE; 5], 100, &[]);
    let (with, _) = compared([EXAMPLE; 5], [EXAMPLE; 5], 100, word);
    assert_eq!(with, one, "the word over one digest");
    let (one, _) = compared([EXAMPLE; 5], [EXAMPLE; 5], 100, example);
    let stated = format!(
        "\nThe example's digest is {EXAMPLE} in both arms, a directory of the caller's; the tree's \
         examples/dashboard-update reads {tree}.\n"
    );
    let one = one.expect("a comparison of one example");
    assert!(one.contains(&stated), "{one}");
    let two = |arm: &str| {
        format!(
            "the runs of one arm ran on two examples ({arm}: {EXAMPLE}, then {OTHER}); no figure is \
             printed"
        )
    };
    let turned = [EXAMPLE, OTHER, OTHER, OTHER, OTHER];
    for more in [&[], word] {
        let refused = compared([EXAMPLE; 5], turned, 100, more);
        assert_eq!(refused, (Err(two("base")), turns[..3].to_vec()));
        let refused = compared(turned, [EXAMPLE; 5], 100, more);
        assert_eq!(refused, (Err(two("head")), turns.to_vec()));
    }
    for more in [example, both] {
        let refused = compared([EXAMPLE; 5], turned, 100, more);
        assert_eq!(refused, (Err(changed(2, 3)), handed[..3].to_vec()));
        let refused = compared(turned, [EXAMPLE; 5], 100, more);
        assert_eq!(refused, (Err(changed(1, 4)), handed.to_vec()));
    }
    let dir = TempDir::new();
    let mut other = run_line(1.0, json!({})).expect("a line");
    other["example"] = json!(OTHER);
    let head = arm(&dir, "head", &[run_line(1.0, json!({})), Some(other)]);
    assert_eq!(reported(&head, &[]), Err(two("head")));
    assert_eq!(starts(&dir), [start("head"), start("head")]);
    fs::remove_file(dir.path().join("calls")).expect("the calls");
    assert_eq!(reported(&head, example), Err(changed(1, 2)));
}

/// The third line of a report on the tree's own example says that the digest is the tree's, in a
/// report of one arm and in a comparison: with `--example` where the runs state the digest of the
/// tree's example, and with none whatever digest they state, here a made one, since they copied that
/// directory. Rejects a line that says "a directory of the caller's" wherever `--example` was given,
/// and one that asks the digests where it was not.
#[test]
fn a_report_on_the_trees_example_says_so() {
    let tree = &trees_digest()[..];
    for (digest, example) in [(tree, &["--example", "copy"][..]), (EXAMPLE, &[])] {
        let mut line = run_line(1.0, json!({})).expect("a line");
        line["example"] = json!(digest);
        let dir = TempDir::new();
        let lines = vec![Some(line); 2];
        let (head, base) = (arm(&dir, "head", &lines), arm(&dir, "base", &lines));
        let base = base.to_str().expect("a path");
        let compared = &["--base", "0abc", "--base-run", base][..];
        for (arms, of) in [(&[][..], ""), (compared, " in both arms")] {
            let report = reported(&head, &[&["--runs", "1"], arms, example].concat());
            let stated = format!(
                "The example's digest is {digest}{of}, the tree's examples/dashboard-update."
            );
            assert_eq!(report.expect("a report").lines().nth(2), Some(&stated[..]));
        }
    }
}

/// A comparison judges the worker's CPU time for each completion, whole and as its commands' part,
/// only where each arm ran the shipped example, and the worker's own part always. By hand: the
/// medians differ by 10, 8 and 2 ms, each more than a tenth of the base's, 4, 2.8 and 1.2, so a
/// judged row reads `faster`. A caller's example, of one digest in both arms or of two under
/// `--examples-differ`, leaves the first two `not judged`, also where the head's digest alone is the
/// shipped one's. A caller's copy of the shipped example, whose digest is read here from a copy made
/// as a run makes it, and the two trees' own examples, equal or not, leave all three judged. Rejects
/// a comparison that judges the two rows over a caller's example, one that takes the word from a
/// copy of the shipped example, one that takes it from the worker's own part as well, and one that
/// reads the head's digest alone.
#[test]
fn a_comparison_judges_the_commands_cpu_time_over_the_shipped_example_alone() {
    const CALLERS: &str = "bb771b15a3ae044ec7b904da0d1428be30606f92421039b24263bd3747af7059";
    let shipped = &trees_digest();
    let compared = |head: &str, base: &str, more: &[&str]| {
        let dir = TempDir::new();
        let lines = |example: &str, [all, commands, own]: [u32; 3]| {
            let mut line = run_line(
                1.0,
                json!({"worker_cpu_per_completion_ms": all,
                       "worker_commands_cpu_per_completion_ms": commands,
                       "worker_own_cpu_per_completion_ms": own}),
            );
            line.as_mut().expect("a line")["example"] = json!(example);
            vec![line; 5]
        };
        let head = arm(&dir, "head", &lines(head, [30, 20, 10]));
        let base = arm(&dir, "base", &lines(base, [40, 28, 12]));
        let base = base.to_str().expect("a path");
        let args = [more, &["--base", "0abc", "--base-run", base]].concat();
        let report = reported(&head, &args).expect("a comparison");
        ["worker_cpu_per", "worker_commands", "worker_own"].map(|name| row(&report, name).join(" "))
    };
    let judged = [
        "worker_cpu_per_completion_ms 30 / 30 / 30 40 / 40 / 40 faster",
        "worker_commands_cpu_per_completion_ms 20 / 20 / 20 28 / 28 / 28 faster",
        "worker_own_cpu_per_completion_ms 10 / 10 / 10 12 / 12 / 12 faster",
    ];
    let callers = [
        "worker_cpu_per_completion_ms 30 / 30 / 30 40 / 40 / 40 not judged",
        "worker_commands_cpu_per_completion_ms 20 / 20 / 20 28 / 28 / 28 not judged",
        "worker_own_cpu_per_completion_ms 10 / 10 / 10 12 / 12 / 12 faster",
    ];
    let example = &["--example", "copy"][..];
    let word = &["--examples-differ"][..];
    let both = &[example, word].concat()[..];
    assert_eq!(compared(CALLERS, CALLERS, example), callers, "a caller's");
    assert_eq!(compared(shipped, shipped, example), judged, "a copy");
    assert_eq!(compared(CALLERS, EXAMPLE, both), callers, "two callers'");
    assert_eq!(compared(shipped, CALLERS, both), callers, "one shipped");
    assert_eq!(compared(shipped, shipped, &[]), judged, "one tree's");
    assert_eq!(compared(shipped, CALLERS, word), judged, "two trees'");
}

/// A base arm's line under an earlier identifier, which has neither the example's digest nor the
/// names that came behind it, is refused as another workload with both identifiers, with
/// `--examples-differ` as without it, and no run starts behind it. Rejects a comparison that holds
/// the line to this identifier's form ahead of its identifier, which calls it no line of a run, and
/// a word that waives the identifiers.
#[test]
fn a_line_of_an_earlier_identifier_is_refused_by_the_identifiers() {
    for more in [&[][..], &["--examples-differ"]] {
        let dir = TempDir::new();
        let new =
            json!({"worker_cpu_per_completion_ms": 50, "worker_own_cpu_per_completion_ms": 10});
        let head = arm(&dir, "head", &[run_line(1.0, new)]);
        let mut line = run_line(1.0, json!({"worker_cpu_per_completion_ms": 50})).expect("a line");
        line["workload"] = json!("dashboard-update-2");
        line.as_object_mut().expect("a line").remove("example");
        let base = arm(&dir, "base", &[Some(line)]);
        let base = base.to_str().expect("a path");
        let args = [&["--base", "0abc", "--base-run", base], more].concat();
        let why = "the arms' workloads differ (base runs \"dashboard-update-2\" \"load\" with \
                   {\"rate\":1.0} and starts 5 updates, against \"dashboard-update-3\" \"load\" with \
                   {\"rate\":1.0} and 5); no figure is compared";
        assert_eq!(reported(&head, &args), Err(why.into()));
        assert_eq!(starts(&dir).len(), 2);
    }
}

/// A base arm's line of another digest that names other parameters is refused as another
/// workload's, with `--examples-differ` as without it, and so is one that states another count of
/// started updates under the word; no run starts behind either. By hand: the head runs at 1 a
/// second and starts 5, the base at 2 a second, or at 1 and starts 6. Rejects a comparison that
/// reads a line's parameters behind its example, which refuses the first line by the digests, and
/// a word that waives the count of started updates with the digests.
#[test]
fn a_line_of_another_workload_and_another_example_is_refused_by_the_workload() {
    const OTHER: &str = "bb771b15a3ae044ec7b904da0d1428be30606f92421039b24263bd3747af7059";
    let word = &["--examples-differ"][..];
    for (rate, started, more) in [(2.0, 5, &[][..]), (2.0, 5, word), (1.0, 6, word)] {
        let dir = TempDir::new();
        let head = arm(&dir, "head", &[run_line(1.0, json!({}))]);
        let mut line = run_line(rate, json!({})).expect("a line");
        line["example"] = json!(OTHER);
        line["counts"]["started"] = json!(started);
        let base = arm(&dir, "base", &[Some(line)]);
        let base = base.to_str().expect("a path");
        let args = [&["--base", "0abc", "--base-run", base], more].concat();
        let why = format!(
            "the arms' workloads differ (base runs \"dashboard-update-3\" \"load\" with \
             {{\"rate\":{rate:?}}} and starts {started} updates, against \"dashboard-update-3\" \
             \"load\" with {{\"rate\":1.0}} and 5); no figure is compared"
        );
        assert_eq!(reported(&head, &args), Err(why));
        assert_eq!(starts(&dir).len(), 2);
    }
}

/// A harness that runs in another tree than its build's, or with another worker's program, starts
/// no run and names the two places: the pair that cargo names at the run differs from the build's
/// in the tree, and in the program alone, also where cargo names the one that differs and not the
/// other, and where the tree it names does not stand. A pair that names the build's own tree by a
/// link to it, and one of the build's own two paths, give the report. Rejects a harness that
/// reports the tree it was built in as the one it runs in, one that compares the paths' text, which
/// refuses a tree built in place under a second name, one that makes no check where cargo names
/// one of the two alone, and one that takes a place that is gone for the build's.
#[test]
fn a_harness_of_another_trees_build_starts_no_run() {
    let built = [
        env!("CARGO_MANIFEST_DIR"),
        env!("CARGO_BIN_EXE_factory-runtime"),
    ];
    let names = ["CARGO_MANIFEST_DIR", "CARGO_BIN_EXE_factory-runtime"];
    let dir = TempDir::new();
    let head = arm(&dir, "head", &[run_line(1.0, json!({}))]);
    let options = program::parse(&["--runs", "1"].map(String::from)).expect("options");
    let run = |tree: Option<&Path>, worker: Option<&Path>| {
        let run = [tree, worker].map(|path| path.map(|path| path.as_os_str().to_owned()));
        program::reported(&head, &run, &options)
    };
    let (tree, worker) = (Path::new(built[0]), Path::new(built[1]));
    let program = dir.write("factory-runtime", "");
    let (other, gone) = (dir.path(), dir.path().join("gone"));
    // The pair that cargo names, and which of the two is refused.
    let refused = [
        (Some(other), Some(worker), 0),
        (Some(tree), Some(program.as_path()), 1),
        (Some(other), None, 0),
        (None, Some(program.as_path()), 1),
        (Some(gone.as_path()), Some(worker), 0),
    ];
    for (tree, worker, at) in refused {
        let ran = [tree, worker][at].expect("the place that differs");
        let why = run(tree, worker).expect_err("another tree's build");
        let places = format!(
            "the harness was built with {} at {} and runs with it at {}; build it anew",
            names[at],
            built[at],
            ran.display()
        );
        assert!(why.starts_with(&places), "{why}");
        assert_eq!(starts(&dir), [""; 0], "{why}");
    }
    let named = dir.path().join("named");
    std::os::unix::fs::symlink(tree, &named).expect("a link to the tree");
    let ran = run(Some(&named), Some(worker));
    assert!(ran.is_ok(), "the tree by a second name");
    assert_eq!(starts(&dir).len(), 1);
}

/// A comparison reads the two recovery times `inconclusive`, with the cause, where the arms'
/// medians of the updates open at the kill differ, and judges them as any figure where they are
/// equal. Against a base of 8 open in each run and last results of 0.188 to 0.192 s, a head of
/// 10 to 12 open reads both times `inconclusive`, its cause named, at equal times and at last
/// results of 0.255 to 0.259 s, and so does one of 8, 8, 9, 9 and 9 open, whose least is the
/// base's and whose median is 9; a head of 8, 8, 8, 9 and 9 open, median 8, reads those last
/// results `slower` and equal times `inconclusive` with no cause. The verified completions a
/// second, equal in every run, read `inconclusive` with no cause whatever the counts. Rejects a
/// comparison that judges the times whatever the counts, one that holds them to any run's count or
/// to another rank than the median, and one that holds every judged figure to the counts.
#[test]
fn a_comparison_holds_the_recovery_times_to_the_count_open_at_kill() {
    let lines = |open: [u32; 5], last: f64| {
        let line = |(n, open): (u32, u32)| {
            Some(json!({
                "workload": rules::WORKLOAD, "scenario": "recovery", "parameters": {"rate": 8.0},
                "example": EXAMPLE,
                "counts": {"started": 80, "completed": 80, "failed": 0, "timed_out": 0,
                    "open_at_kill": open},
                "figures": {"recovery_first_task_s": 0.006, "verified_per_second": 7.2,
                    "recovery_last_result_s": last + f64::from(n) / 1000.0},
            }))
        };
        (0..).zip(open).map(line).collect::<Vec<Option<Value>>>()
    };
    let compared = |open: [u32; 5], last: f64| {
        let dir = TempDir::new();
        let head = arm(&dir, "head", &lines(open, last));
        let base = arm(&dir, "base", &lines([8; 5], 0.188));
        let base = base.to_str().expect("a path").to_owned();
        let args = [
            "--scenario",
            "recovery",
            "--base",
            "0abc",
            "--base-run",
            &base,
        ];
        reported(&head, &args).expect("a comparison")
    };
    let reading = |report: &str, name: &str| row(report, name)[11..].join(" ");
    let differ = "inconclusive, the arms' medians of open_at_kill differ";
    for last in [0.188, 0.255] {
        let report = compared([10, 11, 12, 10, 11], last);
        assert_eq!(reading(&report, "recovery_first_task_s"), differ);
        assert_eq!(reading(&report, "recovery_last_result_s"), differ);
        assert_eq!(reading(&report, "open_at_kill"), "not judged");
        assert_eq!(reading(&report, "verified_per_second"), "inconclusive");
    }
    let report = compared([8, 8, 9, 9, 9], 0.255);
    assert_eq!(reading(&report, "recovery_last_result_s"), differ);
    let report = compared([8, 8, 8, 9, 9], 0.255);
    assert_eq!(reading(&report, "recovery_last_result_s"), "slower");
    assert_eq!(reading(&report, "recovery_first_task_s"), "inconclusive");
    let report = compared([8, 8, 8, 9, 9], 0.188);
    assert_eq!(reading(&report, "recovery_last_result_s"), "inconclusive");
}

/// A copy of `bench.sh` in a directory of its own, beside a stand-in of `check.sh` that records
/// its words in the file `calls`, and the commit of an earlier build where one reaches it, with
/// stand-ins on the `PATH` of `git`, which answers by the
/// arms `git` of a shell's `case` on its first two words, and of `cargo`, which records the
/// directory it builds in, leaves a build in its target directory with its units in its build
/// directory and names the workload's program there. The cache is the directory `cache` beside
/// them, and the script's temporary files go to the directory `scratch`.
struct Bench {
    _dir: TempDir,
    at: std::path::PathBuf,
}

/// The arms of a stand-in of `git` that resolves the revision `v<digit>` to the commit of 40 times
/// its digit, finds the workload in it, archives the directory `source` beside the script, lists
/// its files as the commit's paths, names a file that does not stand as the clone's attributes
/// file, and reads past each setting that the script gives it.
const ARCHIVING: &str = "\"rev-parse --verify\") rev=${4%%^*}; \
    printf '%040d\\n' 0 | tr 0 \"${rev#v}\" ;;\n\
    \"rev-parse --git-path\") echo \"$STAND_IN/attributes\" ;;\n\
    \"cat-file -e\") exit 0 ;;\n\
    \"-c core.\"*) shift 2; exec \"$0\" \"$@\" ;;\n\
    \"ls-tree -r\") cd \"$STAND_IN/source\" && find . ! -type d -printf '%P\\0' ;;\n\
    \"archive \"*) tar -c -C \"$STAND_IN/source\" . ;;";

impl Bench {
    fn new(git: &str) -> Bench {
        let dir = TempDir::new();
        let at = fs::canonicalize(dir.path()).expect("the directory's path");
        for sub in ["tree", "bin", "scratch"] {
            fs::create_dir(at.join(sub)).expect("a directory");
        }
        let script = common::tree().join("bench.sh");
        fs::copy(script, at.join("tree/bench.sh")).expect("copy bench.sh");
        let record = "#!/bin/sh\necho \"$(basename \"$0\") $*\" >>\"$STAND_IN/calls\"\n";
        let base = r#"[ -z "${FACTORY_RUNTIME_REPLAY_BASE+set}" ] ||
    echo "an earlier build of $FACTORY_RUNTIME_REPLAY_BASE" >>"$STAND_IN/calls"
"#;
        stand_in(&at.join("tree"), "check.sh", &format!("{record}{base}"));
        let git = format!("{record}case \"$1 $2\" in\n{git}\n*) exit 2 ;;\nesac\n");
        stand_in(&at.join("bin"), "git", &git);
        let built = r#"echo "built in $PWD" >>"$STAND_IN/calls"
mkdir -p "$CARGO_TARGET_DIR" && : >"$CARGO_TARGET_DIR/workload" || exit 2
units=${CARGO_BUILD_BUILD_DIR:-$CARGO_TARGET_DIR}
mkdir -p "$units" && : >"$units/units" || exit 2
printf '{"reason":"compiler-artifact","target":{"kind":["bench"]},"executable":"%s"}\n' \
    "$CARGO_TARGET_DIR/workload"
"#;
        stand_in(&at.join("bin"), "cargo", &format!("{record}{built}"));
        Bench { _dir: dir, at }
    }

    /// Runs the script with `args` in the directory's top: its status, its error stream and the
    /// calls of the stand-ins. A script that hangs is ended behind 30 seconds, at status 124.
    fn run(&self, args: &[&str]) -> (Option<i32>, String, String) {
        self.run_with(args, &[])
    }

    /// [`Bench::run`] where the caller's environment holds the variables `set` as well.
    fn run_with(&self, args: &[&str], set: &[(&str, &Path)]) -> (Option<i32>, String, String) {
        let output = self.command(args).envs(set.iter().copied()).output();
        let output = output.expect("bash runs");
        let calls = fs::read_to_string(self.at.join("calls")).unwrap_or_default();
        let _ = fs::remove_file(self.at.join("calls"));
        let errors = String::from_utf8_lossy(&output.stderr).into_owned();
        (output.status.code(), errors, calls)
    }

    /// The command that runs the script with `args`, as [`Bench::run`] does: by its path from the
    /// directory's top, a relative word, for which a shell's cd reads a CDPATH.
    fn command(&self, args: &[&str]) -> std::process::Command {
        let at = &self.at;
        let path = std::env::var("PATH").expect("a PATH");
        let mut bench = std::process::Command::new("timeout");
        bench.args(["30", "bash"]);
        bench.arg("tree/bench.sh").args(args);
        bench.env("TMPDIR", at.join("scratch"));
        bench.current_dir(at).env("STAND_IN", at);
        bench.env("PATH", format!("{}:{path}", at.join("bin").display()));
        bench.env("FACTORY_RUNTIME_CACHE", at.join("cache"));
        bench
    }
}

/// `./bench.sh` hands `./check.sh` the workload's command with the caller's arguments, an
/// example's relative path read against the caller's directory, and refuses a revision whose
/// commit holds no workload by its name, ahead of any tree laid and any stack started. The
/// script runs in a copy of its own beside a stand-in of `check.sh`, with a stand-in of `git`
/// that resolves the revision and finds no workload in its commit. Rejects a command that goes
/// on to lay and build such a revision, and one that leaves `./check.sh` a caller's
/// `FACTORY_RUNTIME_REPLAY_BASE`, by which each run of the workload would build that commit.
#[test]
fn bench_sh_hands_the_workload_to_check_sh_and_refuses_a_revision_with_no_workload() {
    let commit = "0123456789abcdef0123456789abcdef01234567";
    let git = format!("\"rev-parse --verify\") echo {commit} ;;\n\"cat-file -e\") exit 1 ;;");
    let bench = Bench::new(&git);
    let at = &bench.at;
    let handed = format!(
        "check.sh cargo bench --locked --bench workload -- --runs 1 --example {}/copy\n",
        at.display()
    );
    let words = ["--runs", "1", "--example", "copy"];
    let passed = bench.run_with(&words, &[("FACTORY_RUNTIME_REPLAY_BASE", Path::new("v0"))]);
    assert_eq!(passed, (Some(0), String::new(), handed));
    let (status, errors, calls) = bench.run(&["--against", "v0"]);
    let refusal = format!("bench.sh: the revision v0 ({commit}) holds no workload\n");
    assert_eq!((status, errors), (Some(1), refusal));
    assert!(
        !calls.contains("check.sh"),
        "the stack was started: {calls}"
    );
    assert!(!at.join("cache/bench").exists(), "a tree was laid");
}

/// `./bench.sh` works in the directory that holds it, whatever CDPATH the caller's environment
/// holds: called as `tree/bench.sh` with a CDPATH that names a directory in which another `tree`
/// stands, it hands the workload to the `check.sh` beside itself. By hand: that stand-in writes
/// its own name ahead of its words, and the other tree's writes `another directory's check.sh`.
/// Rejects a script whose cd into its directory reads the caller's CDPATH: it enters the other
/// tree and starts the `check.sh` that stands there.
#[test]
fn bench_sh_works_in_the_directory_that_holds_it_whatever_cdpath_the_caller_holds() {
    let bench = Bench::new("");
    let at = &bench.at;
    fs::create_dir_all(at.join("elsewhere/tree")).expect("another directory named tree");
    let other = "#!/bin/sh\necho \"another directory's check.sh $*\" >>\"$STAND_IN/calls\"\n";
    stand_in(&at.join("elsewhere/tree"), "check.sh", other);
    let elsewhere = at.join("elsewhere");
    let set = [("CDPATH", elsewhere.as_path())];
    let handed = "check.sh cargo bench --locked --bench workload -- --runs 1\n";
    let (status, errors, calls) = bench.run_with(&["--runs", "1"], &set);
    assert_eq!(
        (status, errors.as_str(), calls.as_str()),
        (Some(0), "", handed)
    );
}

/// `./bench.sh --against` keeps under `bench/` of the cache directory the trees of 3 base arms,
/// each with its build: the one it compares against and the 2 used last before it. Against the
/// revisions v1 to v4 in turn, whose commits are 40 times their digit, v1's tree goes at v4;
/// then v2 is compared against once more, with no tree laid again, and at v5 the tree that goes
/// is v3's, the one used longest ago, where v2's was laid first. Each comparison asks `git` for
/// the archive of its commit, builds in that commit's tree and hands `check.sh` its commit and
/// the program built there, and no commit that its caller names for an earlier build. A directory
/// under `bench/` that is no commit's stays. Rejects a
/// command that keeps every tree, one that removes by the order of laying, one that lays a tree
/// from another commit's archive than the one it names, one that builds the head's own
/// directory for the base arm, and one that clears the caller's `FACTORY_RUNTIME_REPLAY_BASE` on a
/// plain run alone.
#[test]
fn bench_sh_keeps_the_trees_of_the_three_base_arms_used_last() {
    let bench = Bench::new(ARCHIVING);
    let (at, trees) = (&bench.at, bench.at.join("cache/bench"));
    fs::create_dir(at.join("source")).expect("the commits' tree");
    fs::write(at.join("source/Cargo.toml"), "").expect("a file of the tree");
    fs::create_dir_all(trees.join("kept-by-hand")).expect("a directory that is no commit's");
    let commit = |digit: u32| digit.to_string().repeat(40);
    // Sets when the tree of the digit's commit was used last, in seconds of the epoch.
    let used_at = |digit: u32, seconds: u64| set_time(&trees.join(commit(digit)), seconds);
    set_time(&trees.join("kept-by-hand"), 0);
    let standing = || {
        let entries = fs::read_dir(&trees).expect("the trees");
        let name = |entry: std::io::Result<fs::DirEntry>| {
            let name = entry.expect("an entry").file_name();
            name.into_string().expect("a name")
        };
        let mut names: Vec<String> = entries.map(name).collect();
        names.sort();
        names
    };
    // Compares against the digit's revision, and gives the calls of the stand-ins.
    let against = |digit: u32| {
        let revision = format!("v{digit}");
        let words = ["--against", &revision, "--runs", "1"];
        let caller = [("FACTORY_RUNTIME_REPLAY_BASE", Path::new("v0"))];
        let (status, errors, calls) = bench.run_with(&words, &caller);
        assert_eq!((status, errors.as_str()), (Some(0), ""), "against v{digit}");
        let tree = trees.join(commit(digit));
        let handed = format!(
            "check.sh cargo bench --locked --bench workload -- --base {} --base-run {} --runs 1\n",
            commit(digit),
            tree.join("target/workload").display()
        );
        assert!(calls.ends_with(&handed), "against v{digit}: {calls}");
        let archived =
            |call: &str| call.starts_with("git archive ") && call.ends_with(&commit(digit));
        assert!(calls.lines().any(archived), "against v{digit}: {calls}");
        let built = format!("built in {}\n", tree.display());
        assert!(calls.contains(&built), "against v{digit}: {calls}");
        assert!(tree.join("Cargo.toml").exists(), "v{digit}'s tree is laid");
        calls
    };
    let kept = |digits: &[u32]| {
        let mut names: Vec<String> = digits.iter().map(|digit| commit(*digit)).collect();
        names.push("kept-by-hand".into());
        names
    };
    for digit in 1..=3 {
        against(digit);
        used_at(digit, 1_000 * u64::from(digit));
    }
    assert_eq!(standing(), kept(&[1, 2, 3]));
    against(4);
    used_at(4, 4_000);
    assert_eq!(standing(), kept(&[2, 3, 4]));
    let build = trees.join(commit(2)).join("target/kept");
    fs::write(&build, "").expect("a file of v2's build");
    against(2);
    assert!(build.exists(), "v2's tree was laid again");
    against(5);
    assert_eq!(standing(), kept(&[2, 4, 5]));
    // The definitions state the count the script keeps.
    let path = common::tree().join("docs/PERFORMANCE.md");
    let text = fs::read_to_string(path).expect("read the definitions");
    assert!(text.contains("The trees of 3 commits stay"), "the count");
}

/// `./bench.sh --against` removes no tree that a comparison beside it laid. A tree of v1 stands
/// with no mark; the first comparison is held in its move of that tree aside, by a stand-in of
/// `mv` that waits there, and a second one starts. Once the second waits for the lock, which a
/// stand-in of `flock` records, or has ended, the first goes on. Both end at status 0 and one tree
/// is laid in all. Rejects a script that judges a tree and removes it by name with no lock over
/// the two, under which the second lays and builds the tree while the first is held and the first
/// then removes it, its build with it.
#[test]
fn bench_sh_removes_no_tree_that_a_comparison_beside_it_laid() {
    let bench = Bench::new(ARCHIVING);
    let (at, commit) = (&bench.at, "1".repeat(40));
    fs::create_dir(at.join("source")).expect("the commit's tree");
    fs::write(at.join("source/Cargo.toml"), "").expect("a file of the tree");
    fs::create_dir_all(at.join("cache/bench").join(&commit)).expect("a tree with no mark");
    let passed_on = |name: &str, first: &str| {
        let script = format!("#!/bin/sh\n{first}\nPATH=${{PATH#*:}} exec {name} \"$@\"\n");
        stand_in(&at.join("bin"), name, &script);
    };
    passed_on("flock", "echo \"flock $*\" >>\"$STAND_IN/locks\"");
    passed_on(
        "mv",
        "case \"$*\" in\n\
         *.gone.*) mkdir \"$STAND_IN/held\" 2>/dev/null &&\n\
         until [ -e \"$STAND_IN/go\" ]; do sleep 0.01; done ;;\n\
         *) echo laid >>\"$STAND_IN/laid\" ;;\nesac",
    );
    let start = || {
        let mut bench = bench.command(&["--against", "v1", "--runs", "1"]);
        bench.spawn().expect("bash runs")
    };
    let until = |what: &str, holds: &mut dyn FnMut() -> bool| {
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        while !holds() {
            assert!(std::time::Instant::now() < deadline, "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let mut first = start();
    until("the first is not held", &mut || at.join("held").exists());
    let mut second = start();
    // Optionless calls identify tree setup lock requests.
    until("the second neither waits nor ends", &mut || {
        let locks = fs::read_to_string(at.join("locks")).unwrap_or_default();
        let setup = locks.lines().filter(|call| !call.contains('-'));
        setup.count() == 2 || second.try_wait().expect("the second").is_some()
    });
    fs::write(at.join("go"), "").expect("the first goes on");
    let ends = [&mut first, &mut second].map(|bench| bench.wait().expect("its end").code());
    assert_eq!(ends, [Some(0); 2]);
    let laid = fs::read_to_string(at.join("laid")).expect("a tree laid");
    assert_eq!(laid, "laid\n", "the tree was laid more than once");
}

/// `./bench.sh --against` prunes no tree while another comparison runs: a holder of the shared
/// lock that a comparison keeps through its runs leaves v1's tree standing at the fourth
/// comparison, which says so and runs; with the lock let go, the next comparison prunes it. The
/// command that `./bench.sh` ends as holds that lock, and no longer the one of the laying: a
/// stand-in of `check.sh` cannot take the first whole, and takes the second. Rejects a script that
/// prunes a tree under a running comparison, one that lets its own lock go ahead of its runs, and
/// one that keeps the laying's lock through them, behind which a comparison beside it waits for
/// the runs' end.
/// A running comparison protects benchmark trees and their builds from cleanup, even when a tree
/// lacks `.bench-laid`.
#[test]
fn bench_sh_removes_no_tree_while_another_comparison_runs() {
    let bench = Bench::new(ARCHIVING);
    let (at, trees) = (&bench.at, bench.at.join("cache/bench"));
    fs::create_dir(at.join("source")).expect("the commits' tree");
    fs::write(at.join("source/Cargo.toml"), "").expect("a file of the tree");
    let asks =
        "#!/bin/sh\nflock -n \"$STAND_IN/cache/bench.use.lock\" true || : >\"$STAND_IN/kept\"\n\
         flock -n \"$STAND_IN/cache/bench.lay.lock\" true && : >\"$STAND_IN/free\"\n";
    stand_in(&at.join("tree"), "check.sh", asks);
    let tree = |digit: u32| trees.join(digit.to_string().repeat(40));
    let against = |digit: u32| {
        let (status, errors, _) = bench.run(&["--against", &format!("v{digit}"), "--runs", "1"]);
        assert_eq!(status, Some(0), "against v{digit}: {errors}");
        set_time(&tree(digit), 1_000 * u64::from(digit));
        errors
    };
    for digit in 1..=3 {
        assert_eq!(against(digit), "", "against v{digit}");
    }
    assert!(at.join("kept").exists(), "the runs hold no lock");
    assert!(at.join("free").exists(), "the runs hold the laying's lock");
    let lock = fs::File::open(at.join("cache/bench.use.lock")).expect("the lock");
    lock.lock_shared().expect("another comparison's lock");
    let said = "bench.sh: the trees were not pruned: another comparison runs\n";
    assert_eq!(against(4), said);
    assert!(tree(1).is_dir(), "a tree went under a running comparison");
    fs::remove_file(tree(2).join(".bench-laid")).expect("v2's mark");
    let (status, errors, calls) = bench.run(&["--against", "v2", "--runs", "1"]);
    let why = format!(
        "bench.sh: the tree of {} does not stand as its commit holds it, and another comparison \
         runs\n",
        "2".repeat(40)
    );
    assert_eq!((status, errors), (Some(1), why));
    assert!(!calls.contains("cargo"), "v2's tree was built: {calls}");
    assert!(tree(2).join("target/workload").exists(), "v2's build went");
    drop(lock);
    assert_eq!(against(4), "");
    assert!(!tree(1).exists(), "v1's tree stays");
}

/// The `flock` stand-in requires a readable descriptor for a shared lock. It reads the descriptor's
/// flags, whose last octal digit is 1 for a file open for writing alone.
#[test]
fn bench_sh_takes_its_shared_lock_on_a_file_open_for_reading() {
    let bench = Bench::new(ARCHIVING);
    let at = &bench.at;
    fs::create_dir(at.join("source")).expect("the commit's tree");
    fs::write(at.join("source/Cargo.toml"), "").expect("a file of the tree");
    let client = "#!/bin/sh\n[ \"$1\" != -s ] || {\n: >\"$STAND_IN/shared\"\n\
                  ! grep -q '^flags:.*1$' /proc/self/fdinfo/\"$2\"; } || exit 65\n\
                  PATH=${PATH#*:} exec flock \"$@\"\n";
    stand_in(&at.join("bin"), "flock", client);
    let (status, errors, _) = bench.run(&["--against", "v1", "--runs", "1"]);
    assert_eq!((status, errors.as_str()), (Some(0), ""));
    assert!(at.join("shared").exists(), "no shared lock was asked");
}

/// `./bench.sh --against` lays a tree again where the removal of the one that stood with no mark
/// moved it aside and then failed: its name is free. A stand-in of `rm` fails at the first removal
/// that crosses no file system. Rejects a script that ends there, though nothing stands in the way
/// of the laying.
#[test]
fn bench_sh_lays_again_a_tree_with_no_mark_whose_removal_freed_its_name_and_failed() {
    let bench = Bench::new(ARCHIVING);
    let at = &bench.at;
    fs::create_dir(at.join("source")).expect("the commit's tree");
    fs::write(at.join("source/Cargo.toml"), "").expect("a file of the tree");
    let tree = at.join("cache/bench").join("1".repeat(40));
    fs::create_dir_all(&tree).expect("a tree with no mark");
    let failing = "#!/bin/sh\ncase \" $* \" in *\" --one-file-system \"*)\n\
                   mkdir \"$STAND_IN/failed\" 2>/dev/null && exit 1 ;;\nesac\n\
                   PATH=${PATH#*:} exec rm \"$@\"\n";
    stand_in(&at.join("bin"), "rm", failing);
    let (status, errors, _) = bench.run(&["--against", "v1", "--runs", "1"]);
    assert_eq!((status, errors.as_str()), (Some(0), ""));
    assert!(at.join("failed").exists(), "no removal failed");
    assert!(tree.join("Cargo.toml").exists(), "the tree was not laid");
}

/// `./bench.sh --against` sweeps what its own removals left aside and nothing else: a directory
/// `.gone.by-hand` under `bench/` of the cache stays behind a comparison, as do names that miss
/// the script's form by one part, and one of that form, its commit of 40 or of 64 digits, goes.
/// Rejects a sweep of every name that starts with `.gone.`, which removes a caller's own
/// directory, and a script that sweeps nothing.
#[test]
fn bench_sh_sweeps_no_aside_directory_of_another_name() {
    let bench = Bench::new(ARCHIVING);
    let (at, trees) = (&bench.at, bench.at.join("cache/bench"));
    fs::create_dir(at.join("source")).expect("the commit's tree");
    fs::write(at.join("source/Cargo.toml"), "").expect("a file of the tree");
    let commit = "2".repeat(40);
    let stay = [
        ".gone.by-hand".into(),
        format!(".gone.{commit}.17"),
        format!(".gone.{commit}.17.x"),
    ];
    let go = [40, 64].map(|digits| format!(".gone.{}.17.4", "2".repeat(digits)));
    for name in stay.iter().chain(&go) {
        fs::create_dir_all(trees.join(name)).expect("a directory laid aside");
    }
    let (status, errors, _) = bench.run(&["--against", "v1", "--runs", "1"]);
    assert_eq!((status, errors.as_str()), (Some(0), ""));
    for name in &stay {
        assert!(trees.join(name).is_dir(), "{name} was removed");
    }
    for name in &go {
        assert!(!trees.join(name).exists(), "{name} stays");
    }
}

/// `./bench.sh --against` refuses a cache directory whose path holds a character that Cargo's JSON
/// writes escaped, a quote, a backslash or a control character, ahead of any tree laid; a report,
/// which reads no program's path there, goes. Rejects a script that lays and builds the base arm
/// there and hands on a program's path that names no file, which ends the command behind the
/// stack's start.
#[test]
fn bench_sh_refuses_a_cache_whose_path_json_would_escape() {
    let bench = Bench::new(ARCHIVING);
    let at = &bench.at;
    fs::create_dir(at.join("source")).expect("the commit's tree");
    for name in ["a \"quote\"", "a\\backslash", "a\ttab"] {
        let cache = at.join(name);
        let set = [("FACTORY_RUNTIME_CACHE", cache.as_path())];
        let (status, errors, calls) = bench.run_with(&["--against", "v1", "--runs", "1"], &set);
        let refusal = format!(
            "bench.sh: the cache directory's path holds a quote, a backslash or a control \
             character: {}\n",
            cache.display()
        );
        assert_eq!((status, errors), (Some(1), refusal), "{name:?}");
        assert_eq!((calls.as_str(), cache.exists()), ("", false), "{name:?}");
        let (status, errors, _) = bench.run_with(&["--runs", "1"], &set);
        assert_eq!((status, errors.as_str()), (Some(0), ""), "{name:?}");
    }
}

/// `./bench.sh` takes the word behind `--example` as a directory's name whatever it is: one
/// named `--against` goes to the program as the caller's own directory. The option `--against`
/// behind another word is refused still. Rejects a script that reads each word as an option.
#[test]
fn bench_sh_takes_an_examples_directory_spelled_as_an_option() {
    let bench = Bench::new(ARCHIVING);
    let (status, errors, calls) = bench.run(&["--example", "--against"]);
    assert_eq!((status, errors.as_str()), (Some(0), ""));
    let handed = format!("--example {}/--against\n", bench.at.display());
    assert!(calls.ends_with(&handed), "{calls}");
    let refused = bench.run(&["--runs", "1", "--against", "v1"]);
    let refusal = "bench.sh: --against goes first\n".to_owned();
    assert_eq!(refused, (Some(1), refusal, String::new()));
}

/// `./bench.sh --against` runs no tree that stands under its commit's name in part. A tree laid
/// with no mark of its commit, as a removal cut short by an earlier harness leaves one, is laid
/// again; and a removal of the script's own that is cut short, by a stand-in of `rm` that takes
/// one file of the tree and fails, leaves no tree under the commit's name, so the next comparison
/// lays it whole. Rejects a script that reuses a tree by its name alone, and one that marks its
/// trees but removes them in place, under which the tree cut short keeps its mark.
#[test]
fn bench_sh_runs_no_tree_that_stands_in_part() {
    let bench = Bench::new(ARCHIVING);
    let (at, trees) = (&bench.at, bench.at.join("cache/bench"));
    fs::create_dir(at.join("source")).expect("the commits' tree");
    for file in ["Cargo.toml", "rust-toolchain.toml"] {
        fs::write(at.join("source").join(file), "").expect("a file of the tree");
    }
    let tree = |digit: u32| trees.join(digit.to_string().repeat(40));
    let against = |digit: u32| bench.run(&["--against", &format!("v{digit}"), "--runs", "1"]);
    // A tree of v1 with its first file alone and no mark.
    fs::create_dir_all(tree(1)).expect("a tree in part");
    fs::write(tree(1).join("Cargo.toml"), "").expect("its one file");
    let (status, errors, _) = against(1);
    assert_eq!((status, errors.as_str()), (Some(0), ""), "against v1");
    assert!(
        tree(1).join("rust-toolchain.toml").exists(),
        "v1's tree stands in part"
    );
    // A removal that takes the toolchain's file of the tree it removes, and fails.
    let cut = "#!/bin/sh\ncase \" $* \" in *\" --one-file-system \"*)\n\
               for dir; do :; done; PATH=${PATH#*:} rm -f -- \"$dir/rust-toolchain.toml\"; exit 1 ;;\n\
               esac\nPATH=${PATH#*:} exec rm \"$@\"\n";
    stand_in(&at.join("bin"), "rm", cut);
    for digit in 2..=4 {
        set_time(&tree(digit - 1), 1_000 * u64::from(digit));
        let (status, _, _) = against(digit);
        assert_eq!(status, Some(0), "against v{digit}");
    }
    assert!(
        !tree(1).exists(),
        "v1's tree stands under its name, cut short"
    );
    fs::remove_file(at.join("bin/rm")).expect("the stand-in of rm goes");
    let (status, _, _) = against(1);
    assert_eq!(status, Some(0), "against v1 again");
    assert!(
        tree(1).join("rust-toolchain.toml").exists(),
        "v1's tree stands in part"
    );
}

/// `./bench.sh --against` builds a cached tree only where it equals its commit by content and
/// names, its mark and its build apart, and a tree left as laid keeps its build. The archive
/// holds an owner and a group of its own, as git's does; the tree a name that begins with a dot,
/// one with a blank and a letter outside ASCII, and below the top a directory named `target` with
/// a file of the mark's name. A cached file is given another mode and time, and the tree still
/// stands as laid. A file edited at its size, a file edited to another size, a file removed, a
/// `build.rs` added, a file added below the top and an empty directory added, each with the mark
/// left as it stands, and a mark that names another commit, or is a pipe or a link to a file that
/// names the commit, each lay the tree again, whole, with its build gone and built anew. The
/// comparison leaves no file of its own. Rejects a script that takes a tree by its mark, one that
/// reads a mark that is no plain file, which waits on the pipe for ever, one that looks for the
/// archive's files alone, under which the added ones stay, one that reads an owner, a mode or a
/// time as a difference, or a size as none, one that passes over a name below the top that it
/// passes over at the top, or every name that begins with a dot, and one that reads the archive's
/// names as `tar` quotes them.
#[test]
fn bench_sh_builds_no_cached_tree_that_differs_from_its_commit() {
    use std::os::unix::fs::PermissionsExt;
    let owned = "tar -c --owner=$(($(id -u) + 1)) --group=$(($(id -g) + 1))";
    let bench = Bench::new(&ARCHIVING.replace("tar -c", owned));
    let (at, commit) = (&bench.at, "1".repeat(40));
    let tree = at.join("cache/bench").join(&commit);
    fs::create_dir_all(at.join("source/src/target")).expect("the commit's tree");
    fs::write(at.join("source/Cargo.toml"), "as committed\n").expect("a file");
    let apart = [
        ".gitignore",
        "src/lib.rs",
        "src/na\u{ef}ve name.rs",
        "src/target/.bench-laid",
    ];
    for name in apart {
        fs::write(at.join("source").join(name), "").expect(name);
    }
    fs::write(at.join("outside"), format!("{commit}\n")).expect("a file outside the tree");
    let (mark, build) = (tree.join(".bench-laid"), tree.join("target/kept"));
    let against = || {
        let (status, errors, calls) = bench.run(&["--against", "v1", "--runs", "1"]);
        let built = calls.starts_with("cargo bench") || calls.contains("\ncargo bench");
        (
            status,
            errors,
            built && calls.contains("\ncheck.sh cargo bench"),
        )
    };
    let passed = (Some(0), String::new(), true);
    assert_eq!(against(), passed, "the first comparison");
    fs::write(&build, "").expect("a file of the build");
    let laid = tree.join("Cargo.toml");
    fs::set_permissions(&laid, fs::Permissions::from_mode(0o600)).expect("another mode");
    set_time(&laid, 1_000);
    assert_eq!(against(), passed, "the tree as laid");
    assert!(build.exists(), "a tree left as laid was laid again");
    let mut faults = Vec::new();
    let spoils = [
        "edited",
        "resized",
        "removed",
        "added",
        "added below the top",
        "a directory added",
        "another's mark",
        "a pipe",
        "a link",
    ];
    for spoiled in spoils {
        fs::write(&build, "").expect("a file of the build");
        match spoiled {
            "edited" => fs::write(tree.join("Cargo.toml"), "as an edit !\n"),
            "resized" => fs::write(tree.join("Cargo.toml"), "as a longer edit\n"),
            "removed" => fs::remove_file(tree.join("src/lib.rs")),
            "added" => fs::write(tree.join("build.rs"), "fn main() {}\n"),
            "added below the top" => fs::write(tree.join("src/more.rs"), ""),
            "a directory added" => fs::create_dir(tree.join("docs")),
            "another's mark" => fs::write(&mark, format!("{}\n", "2".repeat(40))),
            _ => fs::remove_file(&mark),
        }
        .expect(spoiled);
        match spoiled {
            "a pipe" => {
                let made = std::process::Command::new("mkfifo").arg(&mark).status();
                assert!(made.is_ok_and(|status| status.success()), "the pipe");
            }
            "a link" => {
                std::os::unix::fs::symlink(at.join("outside"), &mark).expect("the link");
            }
            _ => {}
        }
        let ran = against();
        let committed = fs::read_to_string(tree.join("Cargo.toml")).unwrap_or_default();
        let whole = committed == "as committed\n"
            && tree.join("src/lib.rs").exists()
            && !tree.join("build.rs").exists()
            && !tree.join("src/more.rs").exists()
            && !tree.join("docs").exists()
            && fs::symlink_metadata(&mark).is_ok_and(|mark| mark.is_file());
        if ran != passed || build.exists() || !whole {
            faults.push(format!(
                "{spoiled}: {ran:?}, laid again: {}, whole: {whole}",
                !build.exists()
            ));
            // The next spoiled tree starts from one laid anew.
            fs::remove_dir_all(&tree).expect("the tree goes");
            assert_eq!(against(), passed, "a tree laid anew");
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
    let left = fs::read_dir(at.join("scratch")).expect("the scratch directory");
    assert_eq!(left.count(), 0, "a comparison left a file of its own");
}

/// `./bench.sh --against` takes no tree as its commit's by a comparison that did not end: with a
/// cached file edited at its size, a stand-in of `tar` that dies with no word in each comparison
/// leaves the command with a refusal and no build, where the tree behind the new laying cannot be
/// proved either. Rejects a script that reads no output of `tar` as no difference.
#[test]
fn bench_sh_takes_no_tree_by_a_comparison_that_did_not_end() {
    let bench = Bench::new(ARCHIVING);
    let (at, commit) = (&bench.at, "1".repeat(40));
    fs::create_dir(at.join("source")).expect("the commit's tree");
    fs::write(at.join("source/Cargo.toml"), "as committed\n").expect("a file");
    let against = || bench.run(&["--against", "v1", "--runs", "1"]);
    assert_eq!(against().0, Some(0), "the first comparison");
    let edited = at.join("cache/bench").join(&commit).join("Cargo.toml");
    fs::write(edited, "as an edit !\n").expect("the edit");
    let dying = "#!/bin/sh\ncase \" $* \" in *\" --compare \"*) kill -KILL $$ ;; esac\n\
                 PATH=${PATH#*:} exec tar \"$@\"\n";
    stand_in(&at.join("bin"), "tar", dying);
    let (status, errors, calls) = against();
    let refusal = format!("bench.sh: the tree of {commit} does not stand as its commit holds it\n");
    assert_eq!(status, Some(1), "{calls}");
    assert!(errors.ends_with(&refusal), "{errors}");
    assert!(!calls.contains("cargo"), "the tree was built: {calls}");
}

/// `./bench.sh --against` takes no tree as its commit's where the shell cannot hand `tar`'s words on:
/// the script's own `as_committed`, over a tree with one file edited at its size and 700 files of
/// another mode, whose lines pass the 64 KiB that a pipe holds, says that the tree differs where the
/// shell may write no file, as it says where it may. Rejects a filter whose status 1 means that no
/// line is left, which is the shell's own status where it cannot write the text for it.
#[test]
fn bench_sh_takes_no_tree_where_the_comparisons_words_cannot_be_handed_on() {
    let dir = TempDir::new();
    let (at, commit) = (dir.path(), "1".repeat(40));
    let tree = at.join("bench").join(&commit);
    fs::create_dir_all(&tree).expect("the tree");
    fs::write(tree.join("Cargo.toml"), "as committed\n").expect("a file");
    let script = common::tree().join("bench.sh");
    let run = format!(
        "set -euo pipefail; CACHE=$PWD MARK=.bench-laid; trap '' XFSZ\n\
         eval \"$(sed -n '/^as_committed() (/,/^)/p' \"$1\")\"\ncd bench/{commit}\n\
         for n in {{100..799}}; do : >\"a-name-of-ninety-bytes-and-more-{}$n\"; done\n\
         tar -cf ../../archive .; echo {commit} >.bench-laid\nchmod 600 a-name-*; cd ../..\n\
         as_committed {commit} \"$PWD/archive\" && echo equal\n\
         echo 'as an edit !' >bench/{commit}/Cargo.toml\n\
         as_committed {commit} \"$PWD/archive\" || echo differs\nulimit -f 0\n\
         as_committed {commit} \"$PWD/archive\" 2>/dev/null || echo differs, no file written\n",
        "x".repeat(60)
    );
    let mut bash = std::process::Command::new("bash");
    let bash = bash.args(["-c", &run, "bash"]).arg(script).current_dir(at);
    let ran = bash.output().expect("bash runs");
    let said = String::from_utf8_lossy(&ran.stdout);
    let errors = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(
        said, "equal\ndiffers\ndiffers, no file written\n",
        "{errors}"
    );
}

/// `./bench.sh --against` ended by a TERM while it lays a tree leaves no part of it in the cache: a
/// stand-in of `tar` sends the script the TERM ahead of the extraction, goes on for 0.3 s and records
/// its end, and the script removes the part behind that end, as the record of a stand-in of `rm`
/// tells, and ends at status 143. Rejects a script that the signal ends at once, whose removal runs
/// beside the extraction and leaves what that lays behind it.
#[test]
fn bench_sh_ended_while_it_lays_a_tree_leaves_no_part_of_it() {
    let bench = Bench::new(ARCHIVING);
    let at = &bench.at;
    fs::create_dir(at.join("source")).expect("the commit's tree");
    fs::write(at.join("source/Cargo.toml"), "").expect("a file of the tree");
    let ending = "#!/bin/sh\ncase \" $* \" in *\" -x \"*) kill -TERM $PPID; sleep 0.3 ;; esac\n\
                  PATH=${PATH#*:} tar \"$@\"\nstatus=$?\n\
                  echo \"tar ended $*\" >>\"$STAND_IN/calls\"\nexit $status\n";
    stand_in(&at.join("bin"), "tar", ending);
    let removing =
        "#!/bin/sh\necho \"rm $*\" >>\"$STAND_IN/calls\"\nPATH=${PATH#*:} exec rm \"$@\"\n";
    stand_in(&at.join("bin"), "rm", removing);
    let (status, errors, calls) = bench.run(&["--against", "v1", "--runs", "1"]);
    assert_eq!((status, errors.as_str()), (Some(143), ""), "{calls}");
    let place = |start: &str, holds: &str| {
        let found = |call: &str| call.starts_with(start) && call.contains(holds);
        calls.lines().position(found)
    };
    let laid = place("tar ended -x", "").expect("the extraction's end");
    let part = format!("/bench/{}.", "1".repeat(40));
    let removed = place("rm ", &part).expect("the part's removal");
    assert!(laid < removed, "{calls}");
    let left = fs::read_dir(at.join("cache/bench")).expect("the trees");
    assert_eq!(left.count(), 0, "a part of the tree stays");
}

/// `./bench.sh --against` lays and builds the base arm by its own options and none of the caller's
/// environment: an option of `tar` there that leaves a file out leaves none out of the tree, `git`
/// is asked for the commit with its replacement refs off and with no repository or work tree of
/// the caller's variables named to it, `tar` for its comparison in the C
/// locale, where the caller's environment names none, and a build directory of cargo's there
/// takes no part of the build, which stands in the tree and goes with it. Rejects a script that
/// hands `tar` the caller's options, under which the tree and the archive's names lack the file
/// alike, one that archives a commit's replacement under the commit's name, one that resolves the
/// revision in the repository that the caller's `GIT_DIR` names, whose commit of that name would
/// be laid and built as the base arm, one that reads
/// `tar`'s words in the caller's locale, and one that pins the target directory alone.
#[test]
fn bench_sh_lays_and_builds_a_tree_by_no_option_of_the_callers_environment() {
    let off = "\"archive \"*) [ \"$GIT_NO_REPLACE_OBJECTS\" = 1 ] || exit 3; tar";
    let own = "\"rev-parse --verify\") [ -z \"${GIT_DIR+set}${GIT_WORK_TREE+set}\" ] || exit 3; ";
    let git = ARCHIVING.replace("\"archive \"*) tar", off);
    let bench = Bench::new(&git.replace("\"rev-parse --verify\") ", own));
    let at = &bench.at;
    let asked = "#!/bin/sh\ncase \" $* \" in *\" --compare \"*)\n\
                 case ${LC_ALL:-} in C | POSIX) ;; *) exit 3 ;; esac ;;\nesac\n\
                 PATH=${PATH#*:} exec tar \"$@\"\n";
    stand_in(&at.join("bin"), "tar", asked);
    fs::create_dir(at.join("source")).expect("the commit's tree");
    for file in ["Cargo.toml", "build.rs"] {
        fs::write(at.join("source").join(file), "").expect("a file of the tree");
    }
    let elsewhere = at.join("elsewhere");
    let other = at.join("other");
    let set = [
        ("TAR_OPTIONS", Path::new("--exclude=build.rs")),
        ("CARGO_BUILD_BUILD_DIR", elsewhere.as_path()),
        ("LC_ALL", Path::new("")),
        ("GIT_DIR", other.as_path()),
        ("GIT_WORK_TREE", other.as_path()),
    ];
    let (status, errors, _) = bench.run_with(&["--against", "v1", "--runs", "1"], &set);
    assert_eq!((status, errors.as_str()), (Some(0), ""));
    let tree = at.join("cache/bench").join("1".repeat(40));
    assert!(tree.join("build.rs").exists(), "the tree lacks a file");
    assert!(tree.join("target/units").exists(), "the build's units");
    assert!(!elsewhere.exists(), "the build left the tree");
}

/// `./bench.sh --against` lays its commit's whole tree, whatever the caller's git configuration and
/// its `GIT_DIR` ask for, and lays no tree that lacks a path of its commit. The script's directory
/// is a repository of the host's git, in the stand-in's place. Its first commit, the base, holds
/// `benches/workload`, `build.rs`, a file whose name is `build.rs`, a line feed and `build.rs`,
/// and one under `benches` whose name begins with a line feed,
/// of one line each, and its head holds one path more. The caller's configuration, the file
/// `.gitconfig` of its home, names an attributes file of the one line `build.rs export-ignore`
/// and sets `core.autocrlf`, and the caller's `GIT_DIR` names another repository of two commits,
/// each with a workload. By hand: the tree under the base's id holds `build.rs` with its line
/// feed, and `check.sh` is handed that id. Then, with an empty cache, the clone's own attributes
/// file names the path of two lines. By hand: the script ends at 1 on the line that names that
/// file, ahead of the archive, hands nothing on and lays no tree. Then that file is a commit's
/// own `.gitattributes`, with a head behind it, and leaves the path out. By hand: the script
/// ends at 1 by that path, its line
/// feed written `?`, builds nothing, hands nothing on and leaves no tree under that commit's id.
/// Rejects a script whose `git archive` reads the caller's attributes file or converts line ends,
/// one that archives under the clone's own attributes file,
/// one that reads the revision in the caller's repository or lists another commit's paths, and
/// one that lays a tree which lacks a path, also where it reads the paths by lines, in which each
/// line of the path left out is another path's name.
#[test]
fn bench_sh_lays_a_tree_by_nothing_of_the_callers_git_configuration() {
    let bench = Bench::new("");
    let (at, tree, other) = (&bench.at, bench.at.join("tree"), bench.at.join("other"));
    fs::remove_file(at.join("bin/git")).expect("the stand-in of git goes");
    for name in ["tree/benches", "other/benches"] {
        fs::create_dir_all(at.join(name)).expect("a directory of a commit");
        fs::write(at.join(name).join("workload"), "a line\n").expect("a workload");
    }
    for name in ["build.rs", "build.rs\nbuild.rs", "benches/\nfed"] {
        fs::write(tree.join(name), "a line\n").expect("a file of a commit");
    }
    fs::write(at.join("attributes"), "build.rs export-ignore\n").expect("the attributes file");
    let git = |dir: &Path, words: &[&str]| {
        let mut git = std::process::Command::new("git");
        // No variable of a git around the run, as around a hook, names another repository.
        let git = git.current_dir(dir).env_clear().env("HOME", at);
        let git = git.env("PATH", std::env::var_os("PATH").expect("a PATH"));
        let git = git.env("GIT_CONFIG_NOSYSTEM", "1");
        let git = git.args(["-c", "user.name=t", "-c", "user.email=t"]);
        let output = git.args(words).output().expect("git runs");
        assert!(output.status.success(), "git {words:?}: {output:?}");
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    };
    for dir in [&other, &tree] {
        git(dir, &["init", "--quiet"]);
        git(dir, &["add", "--all"]);
        git(dir, &["commit", "--quiet", "-m", "a base"]);
        fs::write(dir.join("later"), "").expect("a path of the head alone");
        git(dir, &["add", "--all"]);
        git(dir, &["commit", "--quiet", "-m", "a head"]);
    }
    let text = |name: &str| at.join(name).to_str().expect("a path of text").to_owned();
    let (file, named, xdg) = (text(".gitconfig"), text("attributes"), at.join("xdg"));
    let set_to = |key: &str, value: &str| git(&tree, &["config", "--file", &file, key, value]);
    set_to("core.attributesFile", &named);
    set_to("core.autocrlf", "true");
    let (commit, theirs) = (git(&tree, &["rev-parse", "HEAD^1"]), other.join(".git"));
    // The caller's home and configuration directory, for a git of any age, and its global file.
    let set = [
        ("HOME", at.as_path()),
        ("XDG_CONFIG_HOME", xdg.as_path()),
        ("GIT_CONFIG_GLOBAL", Path::new(&file)),
        ("GIT_DIR", theirs.as_path()),
    ];
    let against = || bench.run_with(&["--against", "HEAD^1", "--runs", "1"], &set);
    let (status, errors, calls) = against();
    assert_eq!((status, errors.as_str()), (Some(0), ""));
    let laid = at.join("cache/bench").join(&commit);
    let held = fs::read_to_string(laid.join("build.rs")).ok();
    assert_eq!(held.as_deref(), Some("a line\n"), "the tree's file");
    assert!(calls.contains(&format!(" --base {commit} ")), "{calls}");
    fs::remove_dir_all(at.join("cache")).expect("the cache goes");
    fs::create_dir_all(tree.join(".git/info")).expect("the clone's directory");
    let own = "\"build.rs\\nbuild.rs\" export-ignore\n";
    fs::write(tree.join(".git/info/attributes"), own).expect("the clone's attributes file");
    let (status, errors, calls) = against();
    let named = "bench.sh: the clone's attributes file .git/info/attributes holds lines that git \
                 archive obeys, or is no plain file; no tree is laid under it\n";
    assert_eq!(
        (status, errors.as_str(), calls.as_str()),
        (Some(1), named, "")
    );
    assert!(!laid.exists(), "a tree stands under the commit's name");
    fs::rename(
        tree.join(".git/info/attributes"),
        tree.join(".gitattributes"),
    )
    .expect("moved");
    for message in ["its own attributes", "a head"] {
        git(&tree, &["add", "--all"]);
        git(
            &tree,
            &["commit", "--quiet", "--allow-empty", "-m", message],
        );
    }
    let commit = git(&tree, &["rev-parse", "HEAD^1"]);
    let (status, errors, calls) = against();
    let path = "is not the commit's at the path build.rs?build.rs";
    let refusal = format!("bench.sh: the tree of {commit} {path}\n");
    assert_eq!((status, errors, calls.as_str()), (Some(1), refusal, ""));
    let laid = at.join("cache/bench").join(&commit);
    assert!(!laid.exists(), "a tree stands under the commit's name");
}

/// `./bench.sh --against` refuses a clone whose attributes file is a symbolic link, whatever it
/// leads to: to no file, where git reads what comes to stand at its target, and to an empty plain
/// file. By hand: each ends at 1 on the line of a file that is no plain file, asks git for no
/// archive and lays no tree. Rejects a script that asks of the link's target whether it stands
/// and whether it holds a byte.
#[test]
fn bench_sh_refuses_a_clone_whose_attributes_file_is_a_link() {
    let bench = Bench::new(ARCHIVING);
    let at = &bench.at;
    fs::create_dir(at.join("source")).expect("the commit's tree");
    fs::write(at.join("source/Cargo.toml"), "").expect("a file of the tree");
    std::os::unix::fs::symlink("empty", at.join("attributes")).expect("a link to no file");
    let refusal = format!(
        "bench.sh: the clone's attributes file {}/attributes holds lines that git archive obeys, \
         or is no plain file; no tree is laid under it\n",
        at.display()
    );
    for target in ["no file", "an empty plain file"] {
        let (status, errors, calls) = bench.run(&["--against", "v1", "--runs", "1"]);
        assert_eq!(
            (status, errors.as_str()),
            (Some(1), refusal.as_str()),
            "{target}"
        );
        let laid = calls.contains(" archive ") || at.join("cache/bench").exists();
        assert!(!laid, "a link to {target}: {calls}");
        fs::write(at.join("empty"), "").expect("the link's target");
    }
}

/// `./bench.sh --against` asks what stands at the commit's name behind the laying its mark and its
/// commit once more: where a stand-in of `mv` leaves an unmarked directory there and fails, as a
/// move into a directory that came to stand meanwhile does, the command refuses it by the commit,
/// builds nothing, starts no stack and leaves no file of its own. Where the stand-in leaves the
/// whole tree there and fails, as a run beside this one that laid it first does, and moves the
/// unmarked directory aside as `mv` does, the command builds that tree and leaves none laid
/// aside. Rejects a script that takes any directory at the name as the tree a run beside it laid,
/// one that takes none, and one that leaves its own tree in the cache where another's stands.
#[test]
fn bench_sh_refuses_an_unmarked_directory_that_a_failed_move_leaves_at_the_name() {
    let bench = Bench::new(ARCHIVING);
    let (at, commit) = (&bench.at, "1".repeat(40));
    fs::create_dir(at.join("source")).expect("the commit's tree");
    fs::write(at.join("source/Cargo.toml"), "").expect("a file of the tree");
    let failing = "#!/bin/sh\nfor to; do :; done\nmkdir -- \"$to\"\nexit 1\n";
    stand_in(&at.join("bin"), "mv", failing);
    let (status, errors, calls) = bench.run(&["--against", "v1", "--runs", "1"]);
    let refusal = format!("bench.sh: the tree of {commit} does not stand as its commit holds it\n");
    assert_eq!((status, errors), (Some(1), refusal));
    assert!(!calls.contains("cargo"), "the directory was built: {calls}");
    let names = |dir: &str| {
        let entries = fs::read_dir(at.join(dir)).expect("a directory");
        let names = entries.map(|entry| entry.expect("an entry").file_name());
        names.collect::<Vec<_>>()
    };
    assert_eq!(names("cache/bench"), [commit.as_str()]);
    assert!(names("scratch").is_empty(), "the refusal left a file");
    let beside = "#!/bin/sh\nfor arg; do from=$to; to=$arg; done\n\
                  case $to in */.gone.*) PATH=${PATH#*:} exec mv \"$@\" ;; esac\n\
                  PATH=${PATH#*:} cp -a -- \"$from\" \"$to\"\nexit 1\n";
    stand_in(&at.join("bin"), "mv", beside);
    let (status, errors, calls) = bench.run(&["--against", "v1", "--runs", "1"]);
    assert_eq!((status, errors.as_str()), (Some(0), ""));
    assert!(calls.contains("\ncargo bench"), "no build: {calls}");
    assert_eq!(names("cache/bench"), [commit.as_str()]);
    assert!(names("scratch").is_empty(), "the comparison left a file");
}

/// `./bench.sh --against` holds what stands at the commit's name behind a failed move to the
/// commit's paths, as it holds its own part ahead of the move: a stand-in of `mv` leaves there the
/// marked tree less its `build.rs`, takes that path out of the archive, as a commit's own
/// attributes leave one out of an archive, and fails. By hand: the command ends at 1 on the line
/// of that path and builds nothing. Rejects a script that takes the tree of another run by its
/// comparison with the archive alone, which lacks the path as the tree does.
#[test]
fn bench_sh_takes_no_tree_at_the_name_that_lacks_a_path_of_its_commit() {
    let bench = Bench::new(ARCHIVING);
    let (at, commit) = (&bench.at, "1".repeat(40));
    fs::create_dir(at.join("source")).expect("the commit's tree");
    for file in ["Cargo.toml", "build.rs"] {
        fs::write(at.join("source").join(file), "").expect("a file of the tree");
    }
    let beside = "#!/bin/sh\nPATH=${PATH#*:}\ncase $4 in */.gone.*) exec mv \"$@\" ;; esac\n\
                  cp -a -- \"$3\" \"$4\" && rm -- \"$4/build.rs\" &&\n\
                  tar --delete -f \"$TMPDIR\"/tmp.* ./build.rs\nexit 1\n";
    stand_in(&at.join("bin"), "mv", beside);
    let (status, errors, calls) = bench.run(&["--against", "v1", "--runs", "1"]);
    let path = "is not the commit's at the path build.rs";
    let refusal = format!("bench.sh: the tree of {commit} {path}\n");
    assert_eq!((status, errors), (Some(1), refusal));
    assert!(!calls.contains("cargo"), "the tree was built: {calls}");
}

/// `./bench.sh --against` refuses a revision whose tree holds the path of the mark, as a file
/// or as a link: the mark would overwrite a file of the tree, which then differs from its
/// commit, or write through a link outside the tree. Each refusal names the revision and the
/// path, the second as any tracked link's does, leaves the link's target as it was, and leaves
/// nothing under `bench/` of the cache. Rejects a script that writes the mark over what the
/// revision holds at its path.
#[test]
fn bench_sh_refuses_a_revision_that_holds_the_path_of_the_mark() {
    let bench = Bench::new(ARCHIVING);
    let (at, trees) = (&bench.at, bench.at.join("cache/bench"));
    fs::create_dir(at.join("source")).expect("the commits' tree");
    fs::write(at.join("source/Cargo.toml"), "").expect("a file of the tree");
    fs::write(at.join("outside"), "as it was\n").expect("a file outside the tree");
    let mark = at.join("source/.bench-laid");
    fs::write(&mark, "a file of the commit\n").expect("a file at the mark's path");
    for (digit, what) in [(1u32, "holds the path"), (2, "tracks the symbolic link")] {
        if digit == 2 {
            fs::remove_file(&mark).expect("the file at the mark's path goes");
            std::os::unix::fs::symlink(at.join("outside"), &mark).expect("a link out");
        }
        let commit = digit.to_string().repeat(40);
        let (status, errors, _) = bench.run(&["--against", &format!("v{digit}"), "--runs", "1"]);
        let refusal = format!("bench.sh: the revision v{digit} ({commit}) {what} .bench-laid\n");
        assert_eq!((status, errors), (Some(1), refusal), "against v{digit}");
        let standing: Vec<_> = fs::read_dir(&trees).expect("the trees").collect();
        assert!(standing.is_empty(), "against v{digit}: {standing:?}");
    }
    let outside = fs::read_to_string(at.join("outside")).expect("the link's target");
    assert_eq!(
        outside, "as it was\n",
        "the mark was written through the link"
    );
}

/// `./bench.sh --against` refuses a revision whose tree holds the path `target`, as a directory
/// with a file or as a link: the base arm's build stands at that path, so the comparison of the
/// tree with its commit leaves the path out, and a link there would lead the build out of the
/// tree. By hand: each refusal names the revision and the path, the second as any tracked link's
/// does, nothing is built, nothing stands under `bench/` of the cache, and the link's target holds
/// no entry. Rejects a script that lays such a tree and then says that it does not stand as its
/// commit holds it, which it does.
#[test]
fn bench_sh_refuses_a_revision_that_holds_the_path_of_its_build() {
    let bench = Bench::new(ARCHIVING);
    let (at, trees) = (&bench.at, bench.at.join("cache/bench"));
    let build = at.join("source/target");
    fs::create_dir_all(&build).expect("the commits' tree");
    fs::write(at.join("source/Cargo.toml"), "").expect("a file of the tree");
    fs::write(build.join("keep"), "a file of the commit\n").expect("a file at the build's path");
    fs::create_dir(at.join("outside")).expect("a directory outside the tree");
    let what = [
        "holds the path target, where its build stands",
        "tracks the symbolic link target",
    ];
    for (digit, what) in (1u32..).zip(what) {
        if digit == 2 {
            fs::remove_dir_all(&build).expect("the directory at the build's path goes");
            std::os::unix::fs::symlink(at.join("outside"), &build).expect("a link out");
        }
        let commit = digit.to_string().repeat(40);
        let (status, errors, calls) =
            bench.run(&["--against", &format!("v{digit}"), "--runs", "1"]);
        let refusal = format!("bench.sh: the revision v{digit} ({commit}) {what}\n");
        assert_eq!((status, errors), (Some(1), refusal), "against v{digit}");
        assert!(!calls.contains("built in"), "against v{digit}: {calls}");
        let standing: Vec<_> = fs::read_dir(&trees).expect("the trees").collect();
        assert!(standing.is_empty(), "against v{digit}: {standing:?}");
    }
    let through = fs::read_dir(at.join("outside")).expect("the link's target");
    assert_eq!(through.count(), 0, "an entry was made through the link");
}

/// `./bench.sh --against` refuses a revision that tracks a symbolic link, since the build can read
/// through it, out of the commit. The commit of v1 holds two links that lead out of its tree,
/// `a link` and `b`; the commit of v2 holds one, ` -> x`, whose name starts with the arrow that
/// tar's listing sets ahead of a link's target. By hand: each refusal names the revision and its
/// first link alone, by its whole name, nothing is built, no stack is started, no tree is laid,
/// and the script leaves no file of its own. Rejects a script that lays and builds such a tree,
/// one that reads a link's path up to its first blank, and one that finds a revision's links by
/// their names as cut at the arrow, which takes v2 and builds it.
#[test]
fn bench_sh_refuses_a_revision_that_tracks_a_symbolic_link() {
    let bench = Bench::new(&ARCHIVING.replace("tar -c", "tar --sort=name -c"));
    let (at, source) = (&bench.at, bench.at.join("source"));
    fs::create_dir(&source).expect("the commit's tree");
    fs::write(source.join("Cargo.toml"), "").expect("a file of the tree");
    fs::write(at.join("outside"), "").expect("a file outside the tree");
    for (digit, links) in [(1u32, &["a link", "b"][..]), (2, &[" -> x"])] {
        for name in links {
            std::os::unix::fs::symlink("../outside", source.join(name)).expect("a link out");
        }
        let (revision, commit) = (format!("v{digit}"), digit.to_string().repeat(40));
        let (status, errors, calls) = bench.run(&["--against", &revision, "--runs", "1"]);
        let first = links[0];
        let refusal = format!(
            "bench.sh: the revision {revision} ({commit}) tracks the symbolic link {first}\n"
        );
        assert_eq!((status, errors), (Some(1), refusal), "{calls}");
        let started = calls.contains("cargo") || calls.contains("check.sh");
        assert!(
            !started,
            "against {revision}, a build or a stack was started: {calls}"
        );
        assert!(
            !at.join("cache/bench").exists(),
            "against {revision}, a tree was laid"
        );
        let left = fs::read_dir(at.join("scratch")).expect("the scratch");
        assert_eq!(
            left.count(),
            0,
            "against {revision}, the refusal left a file"
        );
        for name in links {
            fs::remove_file(source.join(name)).expect("the link goes");
        }
    }
}

/// `./bench.sh --against` reads the listing of `bench/` by whole names. A directory there whose
/// name holds a line break ahead of `0 ` and the 40 hex digits of v1's commit, as a listing by
/// lines reads a tree of v1 used at the epoch's start, is no commit's and stays, and the trees of
/// v1, v2 and v3 the rule keeps stay with it. Rejects a pruning that reads the listing by lines,
/// under which v1's tree goes.
#[test]
fn bench_sh_prunes_by_whole_names_that_hold_a_line_break() {
    let bench = Bench::new(ARCHIVING);
    let (at, trees) = (&bench.at, bench.at.join("cache/bench"));
    fs::create_dir(at.join("source")).expect("the commits' tree");
    fs::write(at.join("source/Cargo.toml"), "").expect("a file of the tree");
    let commit = |digit: u32| digit.to_string().repeat(40);
    let stray = format!("stray\n0 {}", commit(1));
    for digit in 1..=3 {
        let (status, errors, _) = bench.run(&["--against", &format!("v{digit}"), "--runs", "1"]);
        assert_eq!((status, errors.as_str()), (Some(0), ""), "against v{digit}");
        set_time(&trees.join(commit(digit)), 1_000 * u64::from(digit));
        if digit == 2 {
            fs::create_dir(trees.join(&stray)).expect("a name with a line break");
            set_time(&trees.join(&stray), 500);
        }
    }
    for name in [commit(1), commit(2), commit(3), stray] {
        assert!(trees.join(&name).is_dir(), "{name:?} was removed");
    }
}

/// Sets the modification time of the directory or the file `dir`, in seconds of the epoch.
fn set_time(dir: &Path, seconds: u64) {
    let at = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
    let dir = fs::File::open(dir).expect("the directory");
    dir.set_modified(at).expect("set the directory's time");
}

/// The list of rows in the section "The report" of `docs/PERFORMANCE.md` and the names that the
/// program can print are the same. Rejects a row added to the harness, or renamed there, with no
/// line in the list, also where another sentence of the definitions names it, and a name left in
/// the list that the program no longer prints.
#[test]
fn the_definitions_name_each_row_of_a_report() {
    let path = common::tree().join("docs/PERFORMANCE.md");
    let text = fs::read_to_string(path).expect("read the definitions");
    let mut sections = text.split("\n## ");
    let report = sections.find(|section| section.starts_with("The report\n"));
    // An item gives its rows' names, as code, ahead of its first colon.
    let items = report.expect("the report's section").split("\n- ").skip(1);
    let named = items.filter_map(|item| item.split(':').next());
    let listed: Vec<&str> = named
        .flat_map(|names| names.split('`').skip(1).step_by(2))
        .collect();
    let names = rules::names();
    let printed: Vec<&str> = names.iter().map(|(name, _)| name.as_str()).collect();
    let lacks = |held: &[&str], due: &[&str]| -> Vec<String> {
        let absent = due.iter().filter(|name| !held.contains(name));
        absent.map(|name| name.to_string()).collect()
    };
    let none: Vec<String> = Vec::new();
    assert_eq!(lacks(&listed, &printed), none, "rows that the list lacks");
    assert_eq!(lacks(&printed, &listed), none, "names of the list, no rows");
}

/// Each value that `docs/PERFORMANCE.md` states stands on the line that names it, as the
/// constant the program takes its default from, behind the colon; and the definitions' sentences
/// state the shipped request's two deadlines, the lead of `load`'s readings, the most that the
/// idle window's readings start late, how often the watch reads the clocks and the owner looks,
/// the workload's identifier a second time, the name and the content of the file that the harness
/// lays as an update's target, and the two commands that the worker starts the example's scripts
/// by. Rejects a constant, a shipped deadline or a command changed alone, and an identifier changed
/// in one of its two places.
#[test]
fn the_definitions_state_the_programs_defaults() {
    let path = common::tree().join("docs/PERFORMANCE.md");
    let text = fs::read_to_string(path).expect("read the definitions");
    let shipped = Request::read(&common::example("request.json")).expect("the shipped request");
    let (duty, deadline) = (shipped.duty_deadline_seconds(), shipped.deadline_seconds());
    let (lead, look) = (drive::LEAD.as_millis(), drive::CLOCK_LOOK.as_millis());
    let poll = drive::POLL.as_millis();
    let worker = drive::worker_command(Path::new("worker"), Path::new("work"), "a-run");
    let args: Vec<&str> = worker.get_args().filter_map(|arg| arg.to_str()).collect();
    let ["worker", "--apply", apply, "--verify", verify] = args[..] else {
        panic!("the worker's words are {args:?}");
    };
    // The definitions write the laid file's one line without the line feed that ends it.
    let (file, laid) = (drive::TARGET_FILE, drive::TARGET_TEXT.strip_suffix('\n'));
    let laid = laid.expect("a line feed ends the laid file");
    let words = text.split_whitespace().collect::<Vec<&str>>().join(" ");
    for sentence in [
        format!("(the shipped request's {duty} and {deadline} seconds)"),
        format!("in `load` from {lead} ms ahead of the first arrival"),
        format!("which must end within {lead} ms of the instruction's appearance"),
        format!("against the monotonic clock every {look} ms"),
        format!("with no wait for its next look each {poll} ms"),
        format!("The workload's identifier is `{}`.", rules::WORKLOAD),
        format!("with one file, `{file}`, whose content is the one line `{laid}`;"),
        format!("starts the example's applier and verifier as `{apply}` and `{verify}`:"),
    ] {
        assert!(words.contains(&sentence), "no sentence states {sentence}");
    }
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
        (
            "The bound on the clocks' drift",
            format!(
                "{} ms between two readings of the watch, {look} ms apart",
                rules::CLOCK_MS
            ),
        ),
        ("The grace", format!("{} seconds", rules::GRACE_SECONDS)),
        ("The files' tick", format!("{} ms", rules::TICK_MS)),
        ("The kill's bound", format!("{} ms", rules::KILL_MS)),
        ("The meter's bound", format!("{} ms", rules::METER_MS)),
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

/// The command that the definitions give, the indented lines at the head of their section "The
/// command", is the program's usage, word for word. Rejects a word of the command, as
/// `--examples-differ`, that the usage or the definitions name alone.
#[test]
fn the_definitions_command_is_the_programs_usage() {
    let path = common::tree().join("docs/PERFORMANCE.md");
    let text = fs::read_to_string(path).expect("read the definitions");
    let section = text.split("\n## The command\n").nth(1);
    let lines = section.expect("the command's section").lines();
    let command = lines
        .skip_while(|line| line.is_empty())
        .take_while(|line| line.starts_with("    "));
    let words: Vec<&str> = command.flat_map(str::split_whitespace).collect();
    assert_eq!(format!("usage: {}", words.join(" ")), program::USAGE);
}

/// A binary that Cargo reuses from another copy of the tree reads the tree named to the run. Each
/// case that reads the definitions, run with a tree named that holds `bench.sh` alone, fails on
/// reading them, and so do two that read `bench.sh` with an empty tree named. Rejects a case that
/// reads the tree its binary was built in, which passes over an edit of the tree under test.
#[test]
fn the_cases_read_the_tree_that_cargo_names_to_the_run() {
    let (script, empty) = (TempDir::new(), TempDir::new());
    let shipped = common::tree().join("bench.sh");
    fs::copy(shipped, script.path().join("bench.sh")).expect("copy bench.sh");
    let absent = empty.path().join("bench.sh");
    let absent = absent.to_str().expect("a path of text");
    let (definitions, copied) = ("read the definitions", "copy bench.sh");
    for (case, tree, due) in [
        (
            "bench_sh_keeps_the_trees_of_the_three_base_arms_used_last",
            &script,
            definitions,
        ),
        (
            "the_definitions_name_each_row_of_a_report",
            &script,
            definitions,
        ),
        (
            "the_definitions_state_the_programs_defaults",
            &script,
            definitions,
        ),
        (
            "the_definitions_command_is_the_programs_usage",
            &script,
            definitions,
        ),
        (
            "bench_sh_hands_the_workload_to_check_sh_and_refuses_a_revision_with_no_workload",
            &empty,
            copied,
        ),
        (
            "bench_sh_takes_no_tree_where_the_comparisons_words_cannot_be_handed_on",
            &empty,
            absent,
        ),
    ] {
        let exe = std::env::current_exe().expect("this binary");
        let ran = std::process::Command::new(exe)
            .args(["--exact", case])
            .env("CARGO_MANIFEST_DIR", tree.path())
            .output()
            .expect("the test binary runs");
        let printed = String::from_utf8_lossy(&ran.stdout);
        assert!(
            !ran.status.success() && printed.contains(due),
            "{case}: {printed}"
        );
    }
}

/// Where the caller gives no value the program runs the values the definitions state, and its
/// line names them: `load` 1 update a second over 60 seconds answered at 100 ms, 60 arrivals a
/// second apart; `recovery` 8 a second over 10 seconds answered at 1000 ms, 80 arrivals 125 ms
/// apart; `idle` over 60 seconds; each with the bound of 100 ms and the grace of 60 seconds. A
/// value the caller gives stands in their place. Rejects a scenario that takes another
/// scenario's default and a value the program holds beside its constant.
#[test]
fn the_program_runs_the_definitions_values_where_the_caller_gives_none() {
    let plan = |args: &[&str]| {
        let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        let options = program::parse(&args).expect("options");
        let (arrivals, seconds, parameters) = program::plan(&options).expect("a plan");
        let arrivals = arrivals.map(|a| (a.count, a.interval, a.window, a.answer));
        (arrivals, seconds, parameters)
    };
    let (s, ms) = (Duration::from_secs, Duration::from_millis);
    let named = |rate: f64, seconds: u64, answer_ms: u64| {
        json!({"rate": rate, "seconds": seconds, "answer_ms": answer_ms,
               "late_ms": 100, "grace_s": 60})
    };
    let load = (Some((60, s(1), s(60), ms(100))), 60, named(1.0, 60, 100));
    assert_eq!(plan(&[]), load);
    let recovery = (
        Some((80, ms(125), s(10), ms(1000))),
        10,
        named(8.0, 10, 1000),
    );
    assert_eq!(plan(&["--scenario", "recovery"]), recovery);
    let idle = (None, 60, json!({"seconds": 60, "grace_s": 60}));
    assert_eq!(plan(&["--scenario", "idle"]), idle);
    let given = (Some((6, ms(500), s(3), ms(1000))), 3, named(2.0, 3, 1000));
    let args = ["--scenario", "recovery", "--rate", "2", "--seconds", "3"];
    assert_eq!(plan(&args), given);
}

/// A plan can run only if its interval, start count and window end fit their respective limits.
/// At 1e-20 updates/s, the interval is 1e20 s, more than a duration holds. At 1e-11 updates/s, the
/// interval is 1e20 ns, above the 2^53 ns limit. At 5e9 updates/s, the interval is 0.2 ns. At 1e9
/// updates/s, a 5 s window requires 5,000,000,000 starts, above the limit of 4,294,967,295. At
/// 1.2e-7 updates/s, the interval is about 8.33e15 ns, below the 2^53 ns limit. At 1e9 updates/s, a
/// 4 s window requires 4,000,000,000 starts, below the schedule limit. At 1.5e9 updates/s the
/// interval is two thirds of a nanosecond, which rounds up to a whole one, a billion a second. At 1
/// update/s a window of 4,294,967,296 s requires one start more than the limit, and one of
/// 4,294,967,295 s as many as it. A window of 0 s and a rate of 0 or of no finite number are no
/// values of their options. A
/// window of the most seconds a duration holds ends past the clocks' range, a fault of the
/// schedule; one of 7 s starts the lead of 50 ms from now and ends 7 s behind its start, on the
/// monotonic clock and on the wall clock. A report of as many runs as the machine counts starts its
/// runs one by one, and ends
/// with the second, which gives no line; as many an arm are refused. Rejects a schedule that sends
/// under a rate its line does not name, one that panics over its window, a bound of the interval or
/// of the count that stands one off, a window whose end on the wall clock leaves the lead out, and
/// a run order laid whole ahead of the first run.
#[test]
fn a_plan_that_the_schedule_cannot_hold_is_refused_and_no_run_order_is_laid_whole() {
    let most = u64::MAX.to_string();
    let count = |rate: &str, seconds: &str| {
        let args = ["--rate", rate, "--seconds", seconds].map(String::from);
        let (arrivals, _, _) = program::plan(&program::parse(&args).expect("options"))?;
        Ok(arrivals.expect("the arrivals").count)
    };
    let refused = [
        ("0.00000000000000000001", most.as_str()),
        ("0.00000000001", "1"),
        // 9.09e15 ns, just above the limit.
        ("0.00000011", "1"),
        // At 3/2^26 updates/s, 3 starts are due, 22,369,621,333,333,334 ns apart. The `f64` quotient
        // is 22,369,621,333,333,332 ns, which places a fourth start inside the window.
        ("0.00000004470348358154297", "67108864"),
        // This plan requires 1,844,674,408 updates, and its window ends past the clocks' range.
        ("0.0000000001", most.as_str()),
        ("5000000000", "1"),
        ("1500000000", "1"),
        ("1000000000", "5"),
        ("1", "4294967296"),
    ];
    for (rate, seconds) in refused {
        let why = format!("{rate} a second over {seconds} seconds is no schedule the run can hold");
        assert_eq!(count(rate, seconds), Err(Fault(why)));
    }
    assert_eq!(count("0.00000012", "1"), Ok(1));
    assert_eq!(count("1000000000", "4"), Ok(4_000_000_000));
    assert_eq!(count("1", "4294967295"), Ok(4_294_967_295));
    for words in [["--seconds", "0"], ["--rate", "0"], ["--rate", "inf"]] {
        let refusal = format!("{} takes a value of its form, not {}", words[0], words[1]);
        assert_eq!(
            program::parse(&words.map(String::from)).err(),
            Some(refusal)
        );
    }
    let arrivals = drive::Arrivals {
        count: 1,
        interval: Duration::from_secs(1),
        window: Duration::from_secs(u64::MAX),
        answer: Duration::ZERO,
    };
    let past = format!("the arrival window of {most} seconds ends past the clocks' range");
    assert_eq!(drive::schedule(&arrivals).err(), Some(Fault(past)));
    let (seven, lead) = (Duration::from_secs(7), Duration::from_millis(50));
    #[rustfmt::skip]
    let held = drive::Arrivals { window: seven, ..arrivals };
    let (before, wall_before) = (std::time::Instant::now(), SystemTime::now());
    let (start, ends, window) = drive::schedule(&held).expect("a window of 7 seconds");
    let (after, wall_after) = (std::time::Instant::now(), SystemTime::now());
    assert!(before + lead <= start && start <= after + lead);
    let led = wall_before + lead <= window.start && window.start <= wall_after + lead;
    assert!(led, "the window starts at {:?}", window.start);
    assert_eq!(ends - start, seven);
    assert_eq!(window.end.duration_since(window.start).ok(), Some(seven));
    let dir = TempDir::new();
    let head = arm(&dir, "head", &[run_line(1.0, json!({}))]);
    let why = reported(&head, &["--runs", &most]).expect_err("a second run with no line");
    let second = format!("run 2 of {most} (head) gave no line: ");
    assert!(why.starts_with(&second), "{why}");
    let two = ["--runs", &most, "--base", "0abc", "--base-run", "base"];
    let why = reported(&head, &two).expect_err("twice as many runs");
    assert_eq!(
        why,
        format!("{most} runs an arm are past the command's count")
    );
}

/// The base arm's commit and its program are each named once: a second `--base` or `--base-run`
/// is refused by its name. Rejects a parser that keeps the last value, under which a `--base` of
/// the caller's behind `./bench.sh --against REVISION` names the base arm another commit.
#[test]
fn the_base_arm_is_named_once() {
    let given = ["--base", "a", "--base-run", "x"];
    for flag in ["--base", "--base-run"] {
        let args = [&given[..], &[flag, "b"]].concat();
        let args: Vec<String> = args.into_iter().map(String::from).collect();
        assert!(program::parse(&args[..4]).is_ok(), "each once");
        let refusal = program::parse(&args).err();
        assert_eq!(refusal, Some(format!("{flag} stands twice")));
    }
}

/// An argument that is no UTF-8 is refused in the program's words, where text passes as it
/// stands. Rejects `std::env::args`, which panics on it.
#[test]
fn an_argument_that_is_no_utf8_is_refused() {
    use std::os::unix::ffi::OsStringExt;
    let words = |last: &[u8]| {
        let args = [&b"--example"[..], last].map(|arg| OsString::from_vec(arg.to_vec()));
        program::words(args.into_iter())
    };
    assert_eq!(words(b"\xff"), Err("an argument is no UTF-8".into()));
    let given = ["--example", "\u{e9}"].map(String::from);
    assert_eq!(words("\u{e9}".as_bytes()), Ok(given.to_vec()));
}

/// Every plan that the command takes starts an update, since the send at the run's start stands
/// ahead of the end of every window of a second or more. Near the least rate that the schedule
/// holds, 1.2e-7 a second, some 96 days apart, a window of 1 s and one of 60 s hold one arrival, and
/// the moment behind it stands at or behind the window's end. At the greatest, a billion a second,
/// the interval is 1 ns, and a window of 1 s holds a billion arrivals. Rejects a plan that refuses a
/// window shorter than its interval as one with no arrival.
#[test]
fn every_window_that_the_command_takes_starts_an_update() {
    let planned = |rate: &str, seconds: &str| {
        let args = ["--rate", rate, "--seconds", seconds].map(String::from);
        let options = program::parse(&args).expect("options");
        let (arrivals, _, _) = program::plan(&options).expect("a plan");
        let arrivals = arrivals.expect("a load's arrivals");
        (arrivals.count, arrivals.interval, arrivals.window)
    };
    for (rate, seconds) in [("0.00000012", "1"), ("0.00000012", "60")] {
        let (count, interval, window) = planned(rate, seconds);
        assert_eq!(count, 1, "{rate} a second over {seconds} s");
        assert!(
            interval >= window,
            "{rate} a second: a moment at {interval:?}"
        );
    }
    let (count, interval, _) = planned("1000000000", "1");
    assert_eq!((count, interval), (1_000_000_000, Duration::from_nanos(1)));
}

/// `cargo bench` hands the program the word `--bench` behind the caller's words. An option that
/// stands last with no value is refused as one that takes a value, with that word behind it as
/// without; behind an option with its value, and alone, the word changes nothing. Rejects a
/// program that reads the word as the option's value, under which `./bench.sh --example` starts
/// its runs on an example's directory named `--bench`.
#[test]
fn an_option_with_no_value_is_refused_also_ahead_of_the_word_cargo_bench_adds() {
    // The parameters of the run the words ask for, or why the program refuses them.
    let asked = |args: &[&str]| {
        let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        program::parse(&args).map(|options| program::plan(&options).expect("a plan").2)
    };
    #[rustfmt::skip]
    let flags = ["--example", "--scenario", "--rate", "--seconds", "--runs", "--base", "--base-run"];
    for flag in flags {
        let refusal = Err(format!("{flag} takes a value"));
        assert_eq!(asked(&[flag]), refusal, "{flag} alone");
        assert_eq!(
            asked(&[flag, "--bench"]),
            refusal,
            "{flag} ahead of --bench"
        );
    }
    let given = asked(&["--rate", "2", "--seconds", "3"]);
    assert!(given.is_ok(), "{given:?}");
    assert_eq!(asked(&["--rate", "2", "--seconds", "3", "--bench"]), given);
    assert_eq!(asked(&["--bench"]), asked(&[]));
}

/// Held by each case on the stack, so they run one at a time: a driver's drop stops every child
/// of the test's process but its running workers, and a recovery lists them, so a case meets no
/// process that another's run left.
static ON_THE_STACK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The short form: 5 updates at once on one worker, through the harness's driver; every one
/// completes, with its one result and its line once in its target, and the run leaves no
/// process that works in its directory, no directory behind and no fault of its teardown. Rejects a
/// run that leaves its worker running or its directory standing, and one whose teardown names what
/// it could not stop or remove where nobody reads it.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the stack that ./check.sh starts"]
async fn five_updates_at_once_complete_with_their_lines_once() {
    let _one_at_a_time = ON_THE_STACK.lock().await;
    let base = Target::from_env()
        .unwrap_or_else(|e| panic!("{e}"))
        .namespace;
    let example = common::example("");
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
    // The kernel names a process's directory by its path without symbolic links, and marks a
    // removed one behind its path.
    let temporary = fs::canonicalize(std::env::temp_dir()).expect("the temporary directory");
    let dir = temporary.join(&namespace);
    let works_in_it = |pid: &u32| {
        let cwd = fs::read_link(format!("/proc/{pid}/cwd"));
        cwd.is_ok_and(|cwd| cwd.to_string_lossy().starts_with(&*dir.to_string_lossy()))
    };
    let mut left = meter::descendants(std::process::id()).expect("the processes");
    left.retain(works_in_it);
    assert_eq!(left, [0u32; 0], "processes of the run run on");
    assert!(!dir.exists(), "the run's directory stands");
    assert_eq!(drive::survivor(), None);
}

/// An idle run of 2 seconds on the stack has its line: its one update started and completed, its
/// two deadlines the window's 2 s behind the shipped request's 20 and 120 s, and the CPU time over
/// the window and the peak memory of each of the three groups, six figures, each a number and each
/// peak above 0. The owner's answer, the first signal of the update's history, goes no earlier than
/// 1.98 s behind the scheduling of the last activity ahead of it, the assignment that lays the
/// instruction: the window's 2 s from the instruction's appearance, less the files' tick of 20 ms,
/// by which a file's change time can stand ahead of the clock. A run that the host's stall made
/// invalid is no verdict and runs again, by [`judged`]. Rejects an idle driver that never ends its
/// hold of the owner, under which the update fails at its deadline, one that reads its groups to
/// no end, one whose window is shorter than its line names, and one that lays its update with the
/// example's deadlines. The line states the digest of the shipped example, whose copy holds its
/// entries as they stand: rejects a line of `idle` that states none.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_idle_run_reads_its_three_groups_over_its_window() {
    use temporalio_common::protos::temporal::api::enums::v1::EventType;
    let _one_at_a_time = ON_THE_STACK.lock().await;
    let stack = &meter::Stack::from_env().unwrap_or_else(|fault| panic!("{fault}"));
    let shipped = &common::example("");
    let idle = |namespace: String| async move {
        drive::idle(&namespace, shipped, 2, stack, json!({})).await
    };
    let (ran, namespace) =
        judged("idle", |fault| fault.ends_with("the run is invalid"), idle).await;
    let line = ran.unwrap_or_else(|fault| panic!("{fault}"));
    let line: Value = serde_json::from_str(&line).expect("the line is JSON");
    let counts = json!({"started": 1, "completed": 1, "failed": 0, "timed_out": 0});
    assert_eq!(line["counts"], counts);
    let laid = drive::example_digest(shipped).expect("the digest of the example");
    assert_eq!(line["example"], laid.as_str(), "{line}");
    let deadlines = json!({"duty_deadline_s": 22, "deadline_s": 122});
    assert_eq!(line["parameters"], deadlines);
    let figures = line["figures"].as_object().expect("the figures");
    assert_eq!(figures.len(), 6, "{line}");
    for group in ["worker", "server", "database"] {
        let figure = |name: &str| figures[&format!("{group}_{name}")].as_f64();
        assert!(figure("idle_cpu_s").is_some(), "{line}");
        assert!(figure("peak_mib").is_some_and(|mib| mib > 0.0), "{line}");
    }
    let mut target = Target::from_env().unwrap_or_else(|e| panic!("{e}"));
    target.namespace = namespace;
    let client = &target.connect().await.expect("a client");
    let answers = stamps(client, "idle", EventType::WorkflowExecutionSignaled).await;
    let answer = *answers.first().expect("the owner's answer");
    let scheduled = stamps(client, "idle", EventType::ActivityTaskScheduled).await;
    let assignment = scheduled.iter().rfind(|at| **at <= answer);
    let held = answer.duration_since(*assignment.expect("an activity ahead of the answer"));
    let held = held.expect("the answer behind it");
    assert!(
        held >= Duration::from_millis(1_980),
        "the answer went {held:?} behind the assignment's scheduling"
    );
}

/// The moments, on the server's clock, of the events of the type `kind` in the history of the
/// update `id`, in the history's order.
async fn stamps(
    client: &temporalio_client::Client,
    id: &str,
    kind: temporalio_common::protos::temporal::api::enums::v1::EventType,
) -> Vec<SystemTime> {
    use factory_runtime::workflow::TargetUpdate;
    let handle = client.get_workflow_handle::<TargetUpdate>(id);
    let options = temporalio_client::WorkflowFetchHistoryOptions::default();
    let events = handle.fetch_history(options).into_events().await;
    (events.expect("the update's history").iter())
        .filter(|event| event.event_type() == kind)
        .filter_map(|event| SystemTime::try_from(event.event_time?).ok())
        .collect()
}

/// A request that names no `owner` and `successor` ends the run with the fault that names its
/// update, the warm one laid first, and starts no update. Rejects a driver that starts it.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_request_that_names_no_pair_ends_the_run_and_starts_no_update() {
    use factory_runtime::workflow::TargetUpdate;
    use temporalio_client::{errors::WorkflowInteractionError as Error, WorkflowDescribeOptions};
    let _one_at_a_time = ON_THE_STACK.lock().await;
    let mut target = Target::from_env().unwrap_or_else(|e| panic!("{e}"));
    target.namespace = format!("{}-no-pair-{}", target.namespace, std::process::id());
    let (dir, shipped) = (TempDir::new(), common::example(""));
    let example = dir.path().join("example");
    drive::copy_example(&shipped, &example).expect("the copy");
    let text = fs::read_to_string(example.join("request.json")).expect("read");
    let mut request: Value = serde_json::from_str(&text).expect("the request is JSON");
    let fields = request.as_object_mut().expect("an object");
    assert!(fields.remove("owner").is_some() && fields.remove("successor").is_some());
    dir.write("example/request.json", &request.to_string());
    let zero = Duration::ZERO;
    #[rustfmt::skip]
    let arrivals = drive::Arrivals { count: 1, interval: zero, window: zero, answer: zero };
    let ran = drive::load(&target.namespace, &example, &arrivals, None, json!({})).await;
    let fault = ran.expect_err("a run of a request with no pair").0;
    assert_eq!(fault, "update warm: its request names no pair");
    let client = target.connect().await.expect("a client");
    let handle = client.get_workflow_handle::<TargetUpdate>("warm");
    let described = handle.describe(WorkflowDescribeOptions::default()).await;
    let not_found = matches!(described.err(), Some(Error::NotFound(_)));
    assert!(not_found, "an update started");
}

/// Where a file system stands mounted below the run's work directory, its drop leaves the file
/// under the mount and names a fault of the run. It runs in a user namespace with a mount
/// namespace of its own, passed over where the host refuses one. Rejects a removal across it.
#[test]
fn a_work_directory_with_a_mount_below_it_stays_and_is_a_fault_of_the_run() {
    use std::process::Command;
    let Ok(name) = std::env::var("FACTORY_RUNTIME_MOUNTED_WORKDIR") else {
        let name = format!("factory-runtime-mount-{}", std::process::id());
        let exe = std::env::current_exe().expect("this binary");
        let test = "a_work_directory_with_a_mount_below_it_stays_and_is_a_fault_of_the_run";
        let mut itself = Command::new("unshare");
        itself.args(["--user", "--map-root-user", "--mount"]);
        itself.arg(exe).args(["--exact", test]);
        itself.env("FACTORY_RUNTIME_MOUNTED_WORKDIR", &name);
        let ran = itself.output().expect("unshare");
        let _ = fs::remove_dir_all(std::env::temp_dir().join(name));
        let said = String::from_utf8_lossy(&ran.stderr);
        if said.starts_with("unshare: ") {
            return eprintln!("passed over, the host refuses it: {said}");
        }
        let out = String::from_utf8_lossy(&ran.stdout);
        return assert!(ran.status.success(), "{out}{said}");
    };
    let work = drive::Workdir::new(&name).expect("a work directory");
    let mounted = work.0.join("mounted");
    fs::create_dir(&mounted).expect("the mount point");
    let mut mount = Command::new("mount");
    let mount = mount.args(["-t", "tmpfs", "t"]).arg(&mounted).status();
    assert!(mount.expect("mount runs").success(), "the mount");
    fs::write(mounted.join("a-file"), "").expect("a file under the mount");
    drop(work);
    assert!(mounted.join("a-file").exists(), "it was removed");
    let fault = drive::survivor().unwrap_or_default();
    assert!(fault.contains("stays, since a file system"), "{fault:?}");
}

/// A work directory whose removal fails stays and is a fault of the run that names it: one that
/// holds a directory of mode 0555 with a file in it, which its owner cannot empty. It runs in a
/// process of its own, since the fault is the process's; root, whom no mode keeps from the removal,
/// passes it over. Behind the fault the cases' helper makes no run again and passes none: the fault
/// is the end of each, with the run's own ahead of it. Rejects a drop that passes the removal's
/// failure by, and a helper that makes a refused run again, or gives a line, over what a run left.
#[test]
fn a_work_directory_that_was_not_removed_is_a_fault_of_the_run() {
    use std::os::unix::fs::PermissionsExt;
    if rustix::process::geteuid().is_root() {
        return eprintln!("skipped: no mode keeps root from the removal");
    }
    if !alone("a_work_directory_that_was_not_removed_is_a_fault_of_the_run") {
        return;
    }
    let name = format!("factory-runtime-stays-{}", std::process::id());
    let work = drive::Workdir::new(&name).expect("a work directory");
    let (path, held) = (work.0.clone(), work.0.join("held"));
    let mode = |mode| fs::set_permissions(&held, fs::Permissions::from_mode(mode));
    fs::create_dir(&held).expect("a directory");
    fs::write(held.join("file"), "").expect("its file");
    mode(0o555).expect("a directory that takes no removal");
    drop(work);
    let fault = drive::survivor().unwrap_or_default();
    mode(0o755).expect("its mode again");
    fs::remove_dir_all(&path).expect("the test's own removal");
    let named = format!(
        "the work directory {} stays, since its removal failed: ",
        path.display()
    );
    assert!(fault.starts_with(&named), "{fault:?}");
    // Behind it no run of a case is made again and none passes: the fault is the end of each.
    let runtime = tokio::runtime::Builder::new_current_thread().build();
    let runtime = runtime.expect("a runtime");
    let (ran, made) = runtime.block_on(made_over(&[Err(REFUSED), Ok("a line")]));
    let both = format!("{REFUSED}; and a teardown of this process failed: {fault}");
    assert_eq!((ran, made), (Err(Fault(both)), 1));
    let (ran, made) = runtime.block_on(made_over(&[Ok("a line")]));
    let alone = format!("a teardown of this process failed: {fault}");
    assert_eq!((ran, made), (Err(Fault(alone)), 1));
}

/// The drop's reading of the list of mounts, over the lists of `common::mount_lists`, which run
/// on every host. Rejects a reading that takes every list as naming none, one that takes a sibling
/// whose name starts with the directory's as below it, one that compares the path unescaped, one
/// that takes a list with no line, or with a line whose mount point is missing or empty, as naming
/// none, under which the drop removes a directory whose mounts it did not read, and one that looks
/// below the root for a name of two slashes.
#[test]
fn the_drop_reads_a_list_of_mounts_as_naming_one_at_the_directory_or_below_it() {
    for (dir, list, named) in common::mount_lists("/run/work") {
        let read = drive::names_a_mount(Path::new(&dir), &list);
        assert_eq!(read.ok(), named, "{dir} in\n{list:?}");
    }
}

/// The end of a recovery by `run`, by [`judged`]: a run refused since its kill's two readings stand
/// past their bound, or since it calls itself invalid, each as on a busy host, is no verdict of a case.
async fn recovered<F>(tag: &str, run: impl Fn(String) -> F) -> (Result<String, Fault>, String)
where
    F: std::future::Future<Output = Result<String, Fault>>,
{
    let no_verdict =
        |fault: &str| fault.starts_with(APART) || fault.ends_with("the run is invalid");
    judged(tag, no_verdict, run).await
}

/// The most runs that [`judged`] makes where the kill's bound refused each, by the fault that
/// begins [`APART`]. On a host with few processors the signal wakes every thread of the killed
/// worker, the killer's thread can wait for its processor behind them, and the readings then stand
/// past their bound in run after run: three such runs in a row failed a case on a change that it
/// does not read.
const KILL_RUNS: u32 = 10;

/// The most runs that [`judged`] makes where another fault that is no verdict ended the last.
const INVALID_RUNS: u32 = 3;

/// The end of a run by `run`, which takes the run's namespace, and that namespace. A run with a
/// fault that `no_verdict` holds, one that a busy host gives, is no verdict of a case and runs again
/// in a namespace of its own: [`KILL_RUNS`] runs at the most where the kill's bound refused the
/// last, [`INVALID_RUNS`] where another fault ended it, all counted as one row. The last's end,
/// and any other, is the case's to judge. A teardown that failed in this process, which
/// [`drive::survivor`] holds, is the end in the run's place, so no later run passes over it.
async fn judged<F>(
    tag: &str,
    no_verdict: fn(&str) -> bool,
    run: impl Fn(String) -> F,
) -> (Result<String, Fault>, String)
where
    F: std::future::Future<Output = Result<String, Fault>>,
{
    let base = Target::from_env().unwrap_or_else(|e| panic!("{e}"));
    let base = format!("{}-{tag}-{}", base.namespace, std::process::id());
    made_again(&base, tag, no_verdict, run).await
}

/// [`judged`] in the namespaces that begin `base`.
async fn made_again<F>(
    base: &str,
    tag: &str,
    no_verdict: fn(&str) -> bool,
    run: impl Fn(String) -> F,
) -> (Result<String, Fault>, String)
where
    F: std::future::Future<Output = Result<String, Fault>>,
{
    let mut nth = 1;
    loop {
        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("a clock behind 1970")
            .as_nanos();
        let namespace = format!("{base}-{nanos}");
        let ran = run(namespace.clone()).await;
        if let Some(left) = drive::survivor() {
            let end = ran
                .err()
                .map_or(String::new(), |fault| format!("{fault}; and "));
            let end = format!("{end}a teardown of this process failed: {left}");
            return (Err(Fault(end)), namespace);
        }
        let Err(fault) = &ran else {
            return (ran, namespace);
        };
        let most = if fault.0.starts_with(APART) {
            KILL_RUNS
        } else {
            INVALID_RUNS
        };
        if nth >= most || !no_verdict(&fault.0) {
            return (ran, namespace);
        }
        eprintln!("{tag}: run {nth} is no verdict: {fault}");
        nth += 1;
    }
}

/// A fault of a kill whose readings stand past their bound, as [`drive::Worker::kill`] words it.
const REFUSED: &str = "the clocks' readings on either side of the kill stand 2ms apart, past the \
                       bound of 1ms; the run is invalid";

/// The end that [`made_again`] gives over `ends`, the ends of its runs in turn, each a line or a
/// fault, and how many runs it made. A run behind the last end given panics.
async fn made_over(ends: &[Result<&str, &str>]) -> (Result<String, Fault>, usize) {
    let made = std::cell::Cell::new(0);
    let run = |_: String| {
        let end = ends[made.get()];
        made.set(made.get() + 1);
        async move {
            end.map(str::to_owned)
                .map_err(|fault| Fault(fault.to_owned()))
        }
    };
    let invalid = |fault: &str| fault.ends_with("the run is invalid");
    let (ran, _) = made_again("base", "scripted", invalid, run).await;
    (ran, made.get())
}

/// A run that the kill's bound refused is made again up to ten runs, one that another bound made
/// invalid up to three, both in one row, and a line or a fault of another kind ends the row at
/// once. The counts are written out here, and a run more than the ends given would panic. Rejects a
/// helper that gives every invalid run the kill's ten, under which a fault that a regression
/// brings now and then passes on a later run, one that counts the two kinds apart, and one that
/// makes a run again behind a fault that is no bound's.
#[tokio::test]
async fn a_run_is_made_again_ten_times_behind_the_kills_bound_and_three_behind_another() {
    let late = "update u-1: accepted 101 ms behind its moment, past the bound of 100 ms; the run \
                is invalid";
    let left = "the killed worker left commands that it had started: processes [7]";
    assert!(REFUSED.starts_with(APART), "the kill's fault");
    let fault = |text: &str| Err(Fault(text.to_owned()));
    let line = || Ok("a line".to_owned());
    assert_eq!(made_over(&[Err(REFUSED); 10]).await, (fault(REFUSED), 10));
    let mut ends = [Err(REFUSED); 10];
    ends[9] = Ok("a line");
    assert_eq!(made_over(&ends).await, (line(), 10));
    assert_eq!(made_over(&[Err(late); 3]).await, (fault(late), 3));
    let mixed = [Err(REFUSED), Err(REFUSED), Err(REFUSED), Err(late)];
    assert_eq!(made_over(&mixed).await, (fault(late), 4));
    assert_eq!(
        made_over(&[Err(REFUSED), Err(left)]).await,
        (fault(left), 2)
    );
    assert_eq!(made_over(&[Ok("a line")]).await, (line(), 1));
}

/// One recovery on the stack by the definitions' values, on the example at `example`: the run's
/// line, and the moment of each update's answer on the server's clock, the signal its history
/// records, in the order of the arrivals.
async fn recovery_on_the_stack(tag: &str, example: &Path) -> (Value, Vec<SystemTime>) {
    use temporalio_common::protos::temporal::api::enums::v1::EventType;
    let mut target = Target::from_env().unwrap_or_else(|e| panic!("{e}"));
    let words = ["--scenario", "recovery"].map(String::from);
    let options = program::parse(&words).expect("the recovery's options");
    let (arrivals, _, parameters) = program::plan(&options).unwrap_or_else(|f| panic!("{f}"));
    let arrivals = &arrivals.expect("the recovery's arrivals");
    let run = |namespace: String| {
        let parameters = parameters.clone();
        async move { drive::recovery(&namespace, example, arrivals, parameters).await }
    };
    let (ran, namespace) = recovered(&format!("recovery-{tag}"), run).await;
    target.namespace = namespace;
    let line = ran.unwrap_or_else(|fault| panic!("{fault}"));
    let line: Value = serde_json::from_str(&line).expect("the line is JSON");
    let client = target.connect().await.expect("a client");
    let mut answers = Vec::new();
    for k in 1..=arrivals.count {
        let signals = EventType::WorkflowExecutionSignaled;
        let signaled = stamps(&client, &format!("u-{k}"), signals).await.pop();
        answers.push(signaled.expect("an answer in the update's history"));
    }
    (line, answers)
}

/// A copy in `dir` of the shipped example, whose applier runs `lines` at each call, with the
/// request's id in `id` and the change, empty in an install, in `change`, ahead of its work.
fn example_whose_applier_runs(dir: &TempDir, lines: &str) -> std::path::PathBuf {
    let example = dir.path().join("example");
    drive::copy_example(&common::example(""), &example).expect("the copy");
    let applier = fs::read_to_string(example.join("apply.sh")).expect("the applier");
    let install = "\nif [ -z \"$change\" ]; then\n";
    assert_eq!(applier.matches(install).count(), 1, "the install's branch");
    let applier = applier.replacen(install, &format!("\n{lines}{install}"), 1);
    fs::write(example.join("apply.sh"), applier).expect("the changed applier");
    example
}

/// The recovery's last result counts the recovery of the updates open at the kill, and not the
/// scripted owner's delay: the answers to the updates open at the kill, two or more, go within 0.1 s
/// of one another, and an applier that takes 1.6 s more for each application moves the last result
/// by half of that or more. The updates open at the kill are the ones answered last, as many as
/// the line counts. A neighbour's load only adds to a recovery's last result, so half the delay
/// stands above what such a load adds, and the shipped figure is the least of three recoveries at
/// the most: another is read while the move from the least so far is short, which gives the
/// verdict that all three give. Rejects, by the answers, a kill that falls inside the owner's delay
/// of the youngest open updates: their answers then go up to that delay behind the kill, apart from
/// one another as their arrivals are, and stand in the time. Rejects, by the move, a last result
/// that ends ahead of the open updates' applications, as at their first task or their answer.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the stack that ./check.sh starts"]
async fn the_recoverys_last_result_reads_the_recovery_and_not_the_owners_delay() {
    const SLOWED: f64 = 1.6;
    let _one_at_a_time = ON_THE_STACK.lock().await;
    let dir = TempDir::new();
    let slowed =
        &example_whose_applier_runs(&dir, &format!("[ -z \"$change\" ] || sleep {SLOWED}"));
    let shipped = &common::example("");
    // The last result of one recovery on `example`, whose answers behind the kill go at once.
    let last = |tag: &'static str, example| async move {
        let (line, mut answers) = recovery_on_the_stack(tag, example).await;
        let open = line["counts"]["open_at_kill"].as_u64().expect("the count") as usize;
        let figure = |name: &str| line["figures"][name].as_f64().expect("the figure");
        let (first, last) = (
            figure("recovery_first_task_s"),
            figure("recovery_last_result_s"),
        );
        assert!(open >= 2, "{tag}: {open} open at the kill has no spread");
        answers.sort();
        let behind = &answers[answers.len() - open..];
        let spread = behind[open - 1]
            .duration_since(behind[0])
            .expect("sorted")
            .as_secs_f64();
        eprintln!(
            "{tag}: {open} open at the kill, first task {first:.3} s, last result {last:.3} s, \
             the answers to the open updates over {spread:.3} s"
        );
        assert!(
            spread <= 0.1,
            "{tag}: the answers to the updates open at the kill went over {spread:.3} s, where \
             they are due together"
        );
        last
    };
    let slowed = last("slowed", slowed).await;
    let mut least = f64::INFINITY;
    for _ in 0..3 {
        least = least.min(last("shipped", shipped).await);
        if slowed - least >= SLOWED / 2.0 {
            return;
        }
    }
    panic!(
        "an applier {SLOWED} s slower moved the last result by {:.3} s",
        slowed - least
    );
}

/// What an applier leaves in its own group at its end, which the worker's runner then kills: an
/// ended child of the run's process, which no one reaps until the run's end.
const LEAVES: &str = "sleep 33 </dev/null >/dev/null 2>&1 &";

/// The run of the cases of what stands under the run at the kill: two updates at once, both open
/// in their assignment at it, so the warm update alone has had its applier run.
const TWO_OPEN: drive::Arrivals = drive::Arrivals {
    count: 2,
    interval: Duration::ZERO,
    window: Duration::from_secs(1),
    answer: Duration::from_secs(1),
};

/// Starts the update `other` on the worker of the run of `namespace`, once the run has one, from
/// a request in the run's directory, answers it, and gives the process id that its applier writes
/// to `other/pid`.
async fn another_update(namespace: &str) -> String {
    let mut target = Target::from_env().unwrap_or_else(|e| panic!("{e}"));
    target.namespace = namespace.to_owned();
    let stands = |path: std::path::PathBuf| async move {
        let deadline = std::time::Instant::now() + Duration::from_secs(60);
        while !path.exists() {
            let late = std::time::Instant::now() >= deadline;
            assert!(!late, "{} does not stand", path.display());
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        path
    };
    let run = std::env::temp_dir().join(namespace);
    stands(run.join("warm/request.json")).await;
    let other = run.join("other");
    let text = fs::read_to_string(common::example("request.json")).expect("read");
    let request = drive::laid_request(&text, "other", 0).expect("the request");
    fs::create_dir_all(other.join("dashboard")).expect("its target");
    fs::write(other.join("dashboard/dashboard.md"), "# Dashboard\n").expect("its dashboard");
    fs::write(other.join("request.json"), request).expect("its request");
    let request = Request::read(&other.join("request.json")).expect("its request reads");
    let name = request.pair().expect("its pair").owner.clone();
    let client = target.connect().await.expect("a client");
    let started = workflow::start(&client, request).await;
    started.expect("the other update starts");
    stands(other.join("assignments").join(&name).join("other.md")).await;
    let answered = workflow::answer(&client, "other", name, None, workflow::token()).await;
    answered.expect("the other update's answer goes");
    let pid = fs::read_to_string(stands(other.join("pid")).await);
    pid.expect("the applier's id").trim().to_owned()
}

/// A recovery whose killed worker left a command that it had started has no line, and the fault
/// names that command alone. On the stack, an update that is none of the run's, `other`, is on
/// the run's worker as well, so no history that the recovery reads tells of it: its applier
/// writes its process id and sleeps 33 s, and the warm update's applier waits for that id, so the
/// sleep stands from ahead of the arrivals to the run's end and the applier runs at the kill. The
/// warm update's applier has left an ended child under the run by then, which the fault does not
/// name. A command that a completed application left in a session of its own would not do: it is
/// the run's child from the application's end on, and so ahead of the kill. Rejects a recovery
/// that does not list what its killed worker left, which gives such a run its line, and one that
/// takes every child of the run for the killed worker's.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_recovery_whose_killed_worker_left_a_command_has_no_line() {
    let _one_at_a_time = ON_THE_STACK.lock().await;
    let dir = TempDir::new();
    let lines = format!(
        "case $id in\n\
         other) echo $$ >other/pid.new && mv other/pid.new other/pid && sleep 33 ;;\n\
         warm) until [ -e other/pid ]; do sleep 0.01; done ;;\n\
         esac\n{LEAVES}"
    );
    let example = &example_whose_applier_runs(&dir, &lines);
    // The run's end, and the process that the other update's applier runs as, none where the run
    // ended ahead of it.
    let command = std::cell::Cell::new(String::new());
    let run = |namespace: String| {
        let command = &command;
        async move {
            command.set(String::new());
            let run = drive::recovery(&namespace, example, &TWO_OPEN, json!({}));
            tokio::pin!(run);
            tokio::select! {
                ran = &mut run => ran,
                pid = another_update(&namespace) => {
                    command.set(pid);
                    run.await
                }
            }
        }
    };
    let (ran, _) = recovered("left", run).await;
    let fault = ran.expect_err("a recovery whose worker left a command").0;
    let left = "the killed worker left commands that it had started: processes";
    let command = command.into_inner();
    assert_eq!(fault, format!("{left} [{command}]"));
}

/// A recovery with no command on its worker at the kill has its line, though a completed
/// activity ahead of it left a child of the run's process: on the stack, each applier leaves a
/// `sleep 33` in its own group, which the worker's runner kills at the applier's end, so the warm
/// update's stands ended and not reaped at the kill. Rejects a recovery that takes every child of
/// the run for what its killed worker left, which refuses each run of such an example. Each applier
/// also lays a file in the run's copy of the example, and the line states the digest of the copy as
/// laid, with no such file: rejects a digest read again for the second worker, or at the line.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_recovery_whose_completed_activity_left_an_ended_child_has_its_line() {
    let _one_at_a_time = ON_THE_STACK.lock().await;
    let dir = TempDir::new();
    let lines = format!(": >example/ran\n{LEAVES}");
    let example = &example_whose_applier_runs(&dir, &lines);
    let laid = drive::example_digest(example).expect("the digest of the example");
    let run = |namespace: String| async move {
        drive::recovery(&namespace, example, &TWO_OPEN, json!({})).await
    };
    let (ran, _) = recovered("ended", run).await;
    let line = ran.unwrap_or_else(|fault| panic!("{fault}"));
    let line: Value = serde_json::from_str(&line).expect("the line is JSON");
    assert_eq!(line["counts"]["completed"], 2, "{line}");
    assert_eq!(line["counts"]["open_at_kill"], 2, "{line}");
    assert_eq!(line["example"], laid.as_str(), "{line}");
}

/// A run of `load` or of `idle` whose readings end over a process that a script left has no line,
/// and the fault names each such process: on the stack, an applier that leaves a `sleep 33` in its
/// own group, which the worker's runner kills at the applier's end, leaves an ended child of the
/// run's process for each application, the warm update's ahead of an idle window and the warm
/// update's and the one arrival's by the end of a load of one arrival. The shipped example, whose
/// scripts leave none, has its line with its readings in both. A run that a busy host makes invalid
/// is no verdict and runs again. Rejects a scenario that reads its window with no look at the run's
/// children, which gives the first two runs their lines.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_load_or_an_idle_run_over_a_process_that_a_script_left_has_no_line() {
    let _one_at_a_time = ON_THE_STACK.lock().await;
    let stack = &meter::Stack::from_env().unwrap_or_else(|fault| panic!("{fault}"));
    let dir = TempDir::new();
    let leaves = example_whose_applier_runs(&dir, LEAVES);
    let shipped = common::example("");
    let one = &drive::Arrivals {
        count: 1,
        interval: Duration::from_secs(1),
        window: Duration::from_secs(1),
        answer: Duration::from_millis(rules::LOAD_ANSWER_MS),
    };
    let invalid = |fault: &str| fault.ends_with("the run is invalid");
    for (tag, example, left) in [("left", &leaves, true), ("whole", &shipped, false)] {
        let load = |namespace: String| async move {
            drive::load(&namespace, example, one, Some(stack), json!({})).await
        };
        let idle = |namespace: String| async move {
            drive::idle(&namespace, example, 1, stack, json!({})).await
        };
        let (loaded, _) = judged(&format!("load-{tag}"), invalid, load).await;
        let (idled, _) = judged(&format!("idle-{tag}"), invalid, idle).await;
        // The run's end, the processes its fault is to name, and a figure its line is to hold.
        let runs = [
            (loaded, 2, "worker_cpu_ms"),
            (idled, 1, "worker_idle_cpu_s"),
        ];
        for (ran, processes, figure) in runs {
            if !left {
                let line = ran.unwrap_or_else(|fault| panic!("{fault}"));
                let line: Value = serde_json::from_str(&line).expect("the line is JSON");
                assert_eq!(line["counts"]["completed"], 1, "{line}");
                assert!(line["figures"][figure].is_number(), "{line}");
                continue;
            }
            let fault = ran.expect_err("a run over a process left behind").0;
            let what = "processes that no worker of the run holds stand at the window's end, left \
                        by a script or by a command stopped at its limit: processes [";
            let named = fault.strip_prefix(what);
            let named = named.and_then(|ids| ids.strip_suffix(']'));
            let named = named.unwrap_or_else(|| panic!("{fault}"));
            assert_eq!(named.split(", ").count(), processes, "{fault}");
        }
    }
}

/// A line of `load` that the driver makes states the digest of its copy of the example as laid,
/// and the worker's two parts. On the stack, one arrival runs on an example whose request is a link
/// to a file beside the example's directory, and whose applier starts a shell that takes 100 ms of
/// CPU time by its own reading of `/proc`. The line's digest is that of a directory that `cp` lays
/// with the link's file in the link's place, as the copy holds it, and not the example's own, in
/// which the link stands. The commands' time for the one completed update is 100 ms or more, here
/// held to 90, a tick left to the kernel's rounding, and with the worker's own it adds up to the
/// worker's. Rejects a driver that reads the digest of the example it was named, one that hands
/// the line the group's time as the worker's own, and one that hands it no time of the worker's own.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_load_line_of_the_driver_states_its_copys_digest_and_the_workers_parts() {
    let _one_at_a_time = ON_THE_STACK.lock().await;
    let stack = &meter::Stack::from_env().unwrap_or_else(|fault| panic!("{fault}"));
    let dir = TempDir::new();
    let burn = "sh -c 'while :; do read -r s </proc/self/stat; set -- ${s##*) }; \
                [ $((${12} + ${13})) -lt 10 ] || break; done'";
    let example = &example_whose_applier_runs(&dir, burn);
    let (request, beside) = (
        example.join("request.json"),
        dir.path().join("request.json"),
    );
    fs::rename(&request, beside).expect("the request beside the example");
    std::os::unix::fs::symlink("../request.json", request).expect("a link to the request");
    let laid = dir.path().join("laid");
    let copied = std::process::Command::new("cp")
        .arg("-RLp")
        .args([example, &laid])
        .status();
    assert!(
        copied.is_ok_and(|status| status.success()),
        "cp of the example"
    );
    let digest = |dir: &Path| drive::example_digest(dir).expect("a digest");
    assert_ne!(digest(&laid), digest(example), "the copy holds no link");
    let one = &drive::Arrivals {
        count: 1,
        interval: Duration::from_secs(1),
        window: Duration::from_secs(1),
        answer: Duration::from_millis(rules::LOAD_ANSWER_MS),
    };
    let load = |namespace: String| async move {
        drive::load(&namespace, example, one, Some(stack), json!({})).await
    };
    let invalid = |fault: &str| fault.ends_with("the run is invalid");
    let (ran, _) = judged("load-parts", invalid, load).await;
    let line = ran.unwrap_or_else(|fault| panic!("{fault}"));
    let line: Value = serde_json::from_str(&line).expect("the line is JSON");
    assert_eq!(line["counts"]["completed"], 1, "{line}");
    assert_eq!(line["example"], digest(&laid).as_str(), "{line}");
    let parts = ["worker", "worker_own", "worker_commands"];
    let read = parts.map(|part| line["figures"][format!("{part}_cpu_per_completion_ms")].as_f64());
    let [Some(all), Some(own), Some(commands)] = read else {
        panic!("a part of the worker's time has no value: {line}");
    };
    assert!(commands >= 90.0, "the commands took {commands} ms: {line}");
    assert!((own + commands - all).abs() < 1e-6, "{line}");
}
