//! As many hung commands as the worker takes activities at once. Each of [`FULL`] updates has a
//! target of its own and its owner's answer, and the made applier hangs where it is to apply: 34
//! of them as a sleep alone, 33 as a script that ignores SIGTERM beside its child, 33 as a script
//! that waits for a child of its group. The first case holds what the limit of an attempt leaves
//! of them, and the second what a stop of the worker leaves over them.
//!
//! The made delays and bounds of these cases. A command sleeps for 90 seconds, and the worker
//! stops it at its limit, 60 seconds at the most. A sleep of 50 milliseconds follows each answer,
//! which spreads the updates' ends. Every command records its start inside 40 seconds of its
//! worker's start. [`LOOK`] behind the moment ahead of the first answer every command still runs:
//! 5 seconds short of the earliest limit and, in the second case, 5 behind its signal at the
//! least, which comes 10 seconds behind the last record. Each group has ended inside [`SPARE`]
//! of 60 seconds from its own record, and the second case's worker inside [`SPARE`] of 60
//! seconds from the last one. An update more is served inside 20 seconds. The updates end inside
//! 60 seconds of the stops, or of the second worker's start, and each record is read inside 30
//! seconds of its own.

use std::collections::HashSet;

use super::effect::{entries, entry};
use super::failed_room::{of, FULL};
use super::*;
use serde_json::Value;

/// An attempt's 60 seconds, the most that a command's limit is; how long past them a case waits
/// for what the limit ends; and how long behind the moment ahead of the first answer a case
/// looks at the commands, which leaves the take of a hold 5 seconds of the first limit.
const LIMIT: Duration = Duration::from_secs(60);
const SPARE: Duration = Duration::from_secs(5);
const LOOK: Duration = Duration::from_secs(55);

/// The made applier. An install is the shipped applier's, and so is the application of an update
/// whose id ends `-served`. Any other application adds a line to `<id>.starts`, records its
/// leader in `<id>.pid` and sleeps for 90 seconds, by the number that ends its id: as a sleep
/// alone, as a shell that ignores SIGTERM and waits for its sleep, or as a shell that waits for
/// a sleep it started in its group.
const HUNG_APPLIER: &str = "#!/bin/sh
id=$(sed -n 's/^- request: //p' \"$1\")
if ! grep -q '^- change: ' \"$1\" || [ \"${id##*-}\" = served ]; then exec sh apply.sh \"$@\"; fi
echo started >> \"$id.starts\"
echo \"$$ $(cut -d' ' -f22 /proc/$$/stat)\" > \"$id.new\" && mv \"$id.new\" \"$id.pid\"
case $((${id##*-} % 3)) in
0) exec sleep 90 ;;
1) trap '' TERM; sleep 90 ;;
*) sleep 90 & wait $! ;;
esac
";

/// Lays the target of the update `id`, a directory of its name, and returns its request's text.
fn own(case: &Case, id: &str) -> String {
    fs::create_dir(case.path(id)).expect("make the target");
    case.dir.write(&format!("{id}/dashboard.md"), DASHBOARD);
    of("ada", id).replace("\"dashboard\"", &format!("\"{id}\""))
}

/// Starts `request` on a file of the update `id`, by [`own`].
fn requested(case: &Case, id: &str) -> Process {
    let file = format!("{id}.request");
    case.dir.write(&file, &own(case, id));
    case.start(&format!("request-{id}"), &["request", &file])
}

/// Waits for the owner's instruction of the update `id` and answers it.
async fn answer(case: &Case, id: &str, until: Instant) {
    let instruction = format!("assignments/ada/{id}.md");
    case.wait_for(&instruction, until).await;
    case.send_answer(id, "ada", None).await;
}

/// A hung command: its leader and the time of its record.
type Command = (Pid, SystemTime);

/// Those of `commands` whose group holds a process that runs, by one read of the processes'
/// records.
fn running(commands: &[Command]) -> Vec<&Command> {
    let groups: HashSet<String> = signals::running().into_iter().map(|run| run.1).collect();
    let runs = |command: &&Command| groups.contains(&command.0.as_raw_nonzero().to_string());
    commands.iter().filter(runs).collect()
}

/// Waits until no group of `commands` runs, and fails the case where one runs [`SPARE`] past
/// the 60 seconds of its own record: a command that no one stops sleeps on behind them.
async fn stopped(commands: &[Command]) {
    loop {
        let run = running(commands);
        if run.is_empty() {
            return;
        }
        let due = SystemTime::now() - LIMIT - SPARE;
        let (run, late) = (run.len(), run.iter().filter(|run| run.1 < due).count());
        assert_eq!(
            late, 0,
            "{run} of {FULL} groups run, {late} past their limit"
        );
        tokio::time::sleep(POLL).await;
    }
}

/// [`FULL`] updates of a case whose applications hang at once: the case, the updates' ids, the
/// `request` of each of the first three, their commands, and the moments ahead of the first
/// answer and behind the last record.
type Hung = (Case, Vec<String>, Vec<Process>, Vec<Command>, [Instant; 2]);

/// Starts the updates `<id>-<n>` on one worker of the made applier, three by `request` and the
/// others by the case's client, has each owner answer, and returns once every command hangs.
async fn hung(id: &str) -> Hung {
    let case = Case::new(Some(&request(id, 100, 200)), Some(HUNG_APPLIER)).await;
    let until = Instant::now() + Duration::from_secs(40);
    let ids: Vec<String> = (0..FULL).map(|n| format!("{id}-{n}")).collect();
    let requests = ids[..3].iter().map(|id| requested(&case, id)).collect();
    for id in &ids[3..] {
        case.start_carried(id, &own(&case, id)).await;
    }
    let answered = Instant::now();
    for id in &ids {
        answer(&case, id, until).await;
        tokio::time::sleep(POLL / 2).await;
    }
    let mut commands = Vec::new();
    for id in &ids {
        let record = format!("{id}.pid");
        case.wait_for(&record, until).await;
        let record = case.path(&record);
        let leader = fs::read_to_string(&record).expect("read the command's record");
        let written = fs::metadata(&record).and_then(|record| record.modified());
        commands.push((recorded(&leader).0, written.expect("the record's time")));
    }
    let started = Instant::now();
    let run = running(&commands).len();
    assert_eq!(run, FULL, "the commands do not hang at once");
    (case, ids, requests, commands, [answered, started])
}

/// What the update `id` left once it ended: its result, which names its id, and its record,
/// read into a file of its own inside 30 seconds and held to its request; its applier started
/// one application.
async fn left(case: &Case, id: &str) -> (UpdateResult, Value) {
    let result = UpdateResult::read(&case.path(&format!("{id}.json"))).expect("read the result");
    assert_eq!(result.id, id, "another update's result");
    let until = Instant::now() + Duration::from_secs(30);
    let (status, record) = case.record(id, &format!("{id}.record"), until).await;
    assert!(status.success(), "record ended with {status}");
    let record = record.expect("the record's file stands");
    let record: Value = serde_json::from_slice(&record).expect("the record is one JSON object");
    let text = record["request"]["text"].as_str();
    let own = text.is_some_and(|text| text.contains(&format!("\"{id}\"")));
    assert!(own, "another update's record: {record}");
    let starts = fs::read_to_string(case.path(&format!("{id}.starts"))).unwrap_or_default();
    assert_eq!(
        starts, "started\n",
        "{id}: the applier started other than once"
    );
    (result, record)
}

/// Whether an update that left `result` and `record` ended as the README states behind an
/// application stopped at its limit: `failed` at `application`, closed under a second version
/// of cause `close`, with one application, which ended `unknown`; and with `effect` `absent` and
/// the evidence of the record's last action, a read that found the change absent, or `unread`
/// with no evidence where that last action, the close's install or its read, found nothing,
/// left no evidence and ended `unknown`, as one that the engine ended at its 5 seconds, or
/// `failed`, as one that began behind them and so started no command. Rejects an `unread`
/// behind a step that found the change absent or present or left evidence, behind any other
/// end of a step, and one whose result names evidence.
fn closed((result, record): &(UpdateResult, Value)) -> bool {
    let actions = entries(record);
    let applications = actions.iter().filter(|action| action[0] == "apply");
    let applied: Vec<&str> = applications.map(|action| action[1].as_str()).collect();
    let last = record["actions"]
        .as_array()
        .and_then(|actions| actions.last());
    let evidence = last.and_then(|last| last["evidence"].as_str());
    let read = match (result.effect, actions.last()) {
        (Some(Effect::Absent), Some(read)) => {
            let named = result.evidence.is_some() && result.evidence == evidence.map(PathBuf::from);
            named && read[..] == ["verify", "failed", "absent"]
        }
        (Some(Effect::Unread), Some(open)) => {
            let step = matches!(open[0].as_str(), "install" | "verify");
            let ended = matches!(open[1].as_str(), "unknown" | "failed");
            let bare = open[2].is_empty() && evidence.is_none() && result.evidence.is_none();
            step && ended && bare
        }
        _ => false,
    };
    let failed = result.outcome == Outcome::Failed(Stage::Application);
    let close = record["state"] == "closed" && record["versions"][1]["cause"] == "close";
    failed && close && read && applied == ["unknown"]
}

/// Waits until `until` for the end of each update of `ids` and of each of `requests`, at status
/// 1, and returns what each update left, each of which ended as [`closed`] has it.
async fn ended(
    case: &Case,
    ids: &[String],
    requests: Vec<Process>,
    until: Instant,
) -> Vec<(UpdateResult, Value)> {
    for id in ids {
        case.closed(id, until).await;
    }
    for mut request in requests {
        let status = request.wait(until).await;
        assert_eq!(status.code(), Some(1), "request ended with {status}");
    }
    let mut ended = Vec::new();
    for id in ids {
        ended.push(left(case, id).await);
    }
    let other: Vec<_> = ended.iter().filter(|left| !closed(left)).collect();
    assert!(other.is_empty(), "these updates ended otherwise: {other:?}");
    ended
}

/// As many applications as the worker takes activities at once hang past their limit. [`LOOK`]
/// behind the moment ahead of the first answer every command still runs. Each is stopped at its
/// attempt's limit with its group: no process of a group runs [`SPARE`] past the 60 seconds of
/// its command's own record. The worker then serves an update more, which completes. Each
/// stopped application ends `unknown`; the read behind it finds the change absent, so the update
/// closes: it installs version 2, which no name holds, reads the target and replies `failed` at
/// `application` with `effect` `absent` and the evidence of the close's read, and each `request`
/// ends at status 1. The close's install and read each have 5 seconds, so beside the other
/// cases a result may state `unread`; more than half of the closes read their target. Rejects a
/// runner that stops the command at its limit and leaves its group, under which the sleeps of
/// 66 groups run on, and one that counts the commands' limits one behind another, so that the
/// last waits a hundred limits: 99 groups then run past their limit.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn as_many_hung_applications_as_the_worker_takes_are_each_stopped_at_the_limit() {
    let id = "hung-full";
    let (case, ids, requests, commands, [answered, _]) = hung(id).await;
    tokio::time::sleep_until((answered + LOOK).into()).await;
    let run = running(&commands).len();
    assert_eq!(run, FULL, "a command ended ahead of its limit");
    stopped(&commands).await;

    let served = format!("{id}-served");
    let until = Instant::now() + Duration::from_secs(20);
    let mut request = requested(&case, &served);
    answer(&case, &served, until).await;
    let status = request.wait(until).await;
    assert!(status.success(), "{served} ended with {status}");

    let until = Instant::now() + Duration::from_secs(60);
    let ended = ended(&case, &ids, requests, until).await;
    let read = [
        entry("apply", "unknown", "absent"),
        entry("verify", "failed", "absent"),
        entry("install", "completed", ""),
        entry("verify", "failed", "absent"),
    ];
    let read = ended.iter().filter(|left| entries(&left.1) == read).count();
    assert!(read > FULL / 2, "{read} of {FULL} closes read their target");
}

/// SIGTERM reaches the worker 10 seconds into as many hung applications as it takes activities
/// at once. [`LOOK`] behind the moment ahead of the first answer the worker has not ended, it
/// has said that it stops and no line more, and every command still runs. Each group ends at
/// its own limit as in the first case, and the worker ends at status 0 inside [`SPARE`] of 60
/// seconds from the last record; behind the line of its stop it wrote one line for each stopped
/// application, the line of its end, and no other. A second worker then reads each target,
/// closes each update and replies as in the first case, with no second start of an applier, and
/// each `request` ends at status 1. Its 100 closes start at once, so any of them may state
/// `unread`. Rejects a worker that ends a grace behind its signal over the commands it runs,
/// which then run on with no limit, and one that stops its commands at the signal.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_stopped_over_as_many_hung_applications_ends_behind_their_limit() {
    let (mut case, ids, requests, commands, [answered, started]) = hung("stopped-full").await;
    tokio::time::sleep_until((started + Duration::from_secs(10)).into()).await;
    let mut worker = case.worker.take().expect("the case's worker");
    worker.terminate();
    tokio::time::sleep_until((answered + LOOK).into()).await;
    let waits = worker
        .child
        .try_wait()
        .expect("look at the worker")
        .is_none();
    assert!(waits, "the worker ended ahead of its commands' limit");
    let stops = format!("{}{STOPS}", serves(&case));
    assert_eq!(case.log("worker"), stops, "the worker's lines at its stop");
    let run = running(&commands).len();
    assert_eq!(run, FULL, "a command ended ahead of its limit");
    stopped(&commands).await;
    let exit = worker.wait(started + LIMIT + SPARE).await;
    assert!(exit.success(), "the worker ended with {exit}");
    let said = case.log("worker");
    let lines = said
        .strip_prefix(&stops)
        .and_then(|said| said.strip_suffix(HAS_ENDED));
    let lines = lines
        .filter(|lines| lines.ends_with('\n'))
        .unwrap_or_default();
    let stopped = |id: &&String| {
        let line = format!("factory-runtime: request {id}: apply failed at attempt 1: ");
        lines.lines().any(|said| said.starts_with(&line))
    };
    let told = ids.iter().filter(stopped).count();
    assert_eq!([lines.lines().count(), told], [FULL, FULL], "{said}");

    drop(worker);
    case.start_worker();
    let until = Instant::now() + Duration::from_secs(60);
    ended(&case, &ids, requests, until).await;
}
