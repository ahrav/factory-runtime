//! As many hung commands as the worker takes activities at once. Each of [`FULL`] updates has a
//! target of its own and its owner's answer, and the made applier hangs where it is to apply: a
//! third of them a sleep alone, a third a script that ignores SIGTERM beside its child, a third a
//! script that waits for a child of its group. The first case holds what the limit of an attempt
//! leaves of them, and the second what a stop of the worker leaves over them.
//!
//! The made delays and bounds of these cases: a command hangs for 90 seconds, half as long again
//! as its limit; two answers stand 50 milliseconds apart, which spreads the updates' ends; every
//! command hangs inside 40 seconds of the case's start; the commands' groups, and the second
//! case's worker, end inside [`SPARE`] of the limit of the last command's start; the second case's
//! signal comes 10 seconds behind that start; an update more is served inside 20 seconds; and the
//! updates end and are read inside 60 seconds of the stops, or of the second worker's start.

use std::collections::HashSet;

use super::effect::{entries, entry};
use super::failed_room::of;
use super::*;
use serde_json::{json, Value};

/// How many updates hang at once: the worker's activity slots.
const FULL: usize = 100;

/// An attempt's 60 seconds, the most that a command's limit is, and how long past them a case
/// waits for what the limit ends.
const LIMIT: Duration = Duration::from_secs(60);
const SPARE: Duration = Duration::from_secs(5);

/// The made applier. An install is the shipped applier's, and so is the application of an update
/// whose id ends `-served`. Any other application records its leader in `<id>.pid` and hangs for
/// 90 seconds, by the number that ends its id: as a sleep alone, as a shell that ignores SIGTERM
/// and waits for its sleep, or as a shell that waits for a sleep it started in its group.
const HUNG_APPLIER: &str = "#!/bin/sh
id=$(sed -n 's/^- request: //p' \"$1\")
if ! grep -q '^- change: ' \"$1\" || [ \"${id##*-}\" = served ]; then exec sh apply.sh \"$@\"; fi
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
    let sent = factory_runtime::workflow::answer(&case.client, id, "ada".into(), None);
    sent.await.expect("answer in the owner's name");
}

/// How many of the groups of `leaders` hold a process that runs, by one read of the processes'
/// records; one that has ended and waits for its parent's read does not run.
fn running(leaders: &[Pid]) -> usize {
    let group = |entry: std::io::Result<fs::DirEntry>| {
        let name = entry.expect("an entry of /proc").file_name();
        let stat = stat_of(name.to_str().filter(|name| name.parse::<u32>().is_ok())?)?;
        // The state, the parent, the group.
        let mut fields = stat.split(' ');
        (fields.next() != Some("Z")).then(|| fields.nth(1).map(str::to_owned))?
    };
    let processes = fs::read_dir("/proc").expect("list the processes");
    let groups: HashSet<String> = processes.filter_map(group).collect();
    let runs = |leader: &&Pid| groups.contains(&leader.as_raw_nonzero().to_string());
    leaders.iter().filter(runs).count()
}

/// [`FULL`] updates of a case whose applications hang at once: the case, the updates' ids, the
/// `request` of each of the first three, their commands' leaders, and the moments ahead of the
/// first answer and behind the last command's start.
type Hung = (Case, Vec<String>, Vec<Process>, Vec<Pid>, [Instant; 2]);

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
    let mut leaders = Vec::new();
    for id in &ids {
        let record = format!("{id}.pid");
        case.wait_for(&record, until).await;
        let leader = fs::read_to_string(case.path(&record)).expect("read the command's record");
        leaders.push(recorded(&leader).0);
    }
    let started = Instant::now();
    assert_eq!(running(&leaders), FULL, "the commands do not hang at once");
    (case, ids, requests, leaders, [answered, started])
}

/// What the update `id` left once it ended: its result's `outcome`, `failed_stage` and `effect`,
/// whether that result names the evidence of its record's last action, the record's state and
/// the cause of its second version; and the record's actions.
async fn left(case: &Case, id: &str, until: Instant) -> (Value, Vec<[String; 3]>) {
    case.closed(id, until).await;
    let result = fs::read_to_string(case.path(&format!("{id}.json"))).expect("read the result");
    let result: Value = serde_json::from_str(&result).expect("the result is JSON");
    let (status, record) = case.record(id, "record.json", until).await;
    assert!(status.success(), "record ended with {status}");
    let record = record.expect("the record's file stands");
    let record: Value = serde_json::from_slice(&record).expect("the record is one JSON object");
    let actions = entries(&record);
    let last = &record["actions"][actions.len().saturating_sub(1)];
    let [outcome, stage, effect] = ["outcome", "failed_stage", "effect"].map(|name| &result[name]);
    let named = last["evidence"] == result["evidence"];
    let cause = &record["versions"][1]["cause"];
    let told = json!([outcome, stage, effect, named, record["state"], cause]);
    (told, actions)
}

/// As many applications as the worker takes activities at once hang past their limit. Fifty
/// seconds behind the first answer every command still runs. Each is stopped at its attempt's
/// limit with its group: inside [`SPARE`] of 60 seconds from the last start no process of any
/// group runs. The worker then serves an update more, which completes. Each stopped application
/// ends `unknown`; the read behind it finds the change absent, so the update closes: it installs
/// version 2, which no name holds, reads the target and replies `failed` at `application` with
/// `effect` `absent` and the evidence of the close's read, and each `request` ends at status 1.
/// Rejects a runner that stops the command at its limit and leaves its group, under which the
/// sleeps of 66 groups run on, and one that counts the commands' limits one behind another, so
/// that the last waits a hundred limits: 99 groups then run past the limit of the last start.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn as_many_hung_applications_as_the_worker_takes_are_each_stopped_at_the_limit() {
    let id = "hung-full";
    let (case, ids, requests, leaders, [answered, started]) = hung(id).await;
    let stopped = started + LIMIT + SPARE;
    tokio::time::sleep_until((answered + Duration::from_secs(50)).into()).await;
    let mut run = running(&leaders);
    assert_eq!(run, FULL, "a command ended ahead of its limit");
    while run > 0 {
        let late = Instant::now() >= stopped;
        assert!(!late, "{run} of {FULL} groups run {SPARE:?} past the limit");
        tokio::time::sleep(POLL).await;
        run = running(&leaders);
    }

    let served = format!("{id}-served");
    let until = Instant::now() + Duration::from_secs(20);
    let mut request = requested(&case, &served);
    answer(&case, &served, until).await;
    let status = request.wait(until).await;
    assert!(status.success(), "{served} ended with {status}");

    let until = stopped + Duration::from_secs(60);
    let closed = json!(["failed", "application", "absent", true, "closed", "close"]);
    let read = [
        entry("apply", "unknown", "absent"),
        entry("verify", "failed", "absent"),
        entry("install", "completed", ""),
        entry("verify", "failed", "absent"),
    ];
    let mut other = Vec::new();
    for id in &ids {
        let (told, actions) = left(&case, id, until).await;
        if told != closed || actions != read {
            other.push((id, told, actions));
        }
    }
    assert!(other.is_empty(), "these updates ended otherwise: {other:?}");
    for mut request in requests {
        let status = request.wait(until).await;
        assert_eq!(status.code(), Some(1), "request ended with {status}");
    }
}

/// SIGTERM reaches the worker 10 seconds into as many hung applications as it takes activities
/// at once. It says at once that it stops, waits for every command, each of which it stops at
/// its limit, and ends at status 0 with no process of any command's group left, 45 seconds
/// behind the signal at the earliest and inside [`SPARE`] of 60 seconds from the last start;
/// behind the line of its stop it wrote one line for each stopped application, the line of its
/// end, and no other. A second worker then reads each target, closes each update and replies
/// `failed` at `application`: no second application started, no target changed, and each
/// `request` ends at status 1. The close's install and read each have 5 seconds, so a result
/// may state `unread`. Rejects a worker that ends a grace behind its signal over the commands
/// it runs, which then run on with no limit, and one that stops its commands at the signal.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_stopped_over_as_many_hung_applications_ends_behind_their_limit() {
    let (mut case, ids, requests, leaders, [_, started]) = hung("stopped-full").await;
    tokio::time::sleep_until((started + Duration::from_secs(10)).into()).await;
    let mut worker = case.worker.take().expect("the case's worker");
    worker.terminate();
    let signalled = Instant::now();
    let ended = worker.wait(started + LIMIT + SPARE).await;
    let (waited, run) = (signalled.elapsed(), running(&leaders));
    assert!(ended.success(), "the worker ended with {ended}");
    assert_eq!(run, 0, "the worker ended over commands whose groups run");
    let early = waited < Duration::from_secs(45);
    assert!(!early, "the worker ended {waited:?} behind its signal");
    let said = case.log("worker");
    let stops = format!("{}{STOPS}", serves(&case));
    let framed = said.starts_with(&stops) && said.ends_with(HAS_ENDED);
    assert!(framed, "{said}");
    let stopped = |id: &&String| {
        let line = format!("factory-runtime: request {id}: apply failed at attempt 1: ");
        said.lines().skip(2).any(|said| said.starts_with(&line))
    };
    let told = ids.iter().filter(stopped).count();
    assert_eq!([said.lines().count() - 3, told], [FULL, FULL], "{said}");

    drop(worker);
    case.start_worker();
    let until = Instant::now() + Duration::from_secs(60);
    let mut other = Vec::new();
    for id in &ids {
        let (told, actions) = left(&case, id, until).await;
        let ends = told[0] == "failed" && told[1] == "application" && told[2] != "applied";
        let once = actions.iter().filter(|action| action[0] == "apply").count() == 1;
        let target = fs::read_to_string(case.path(&format!("{id}/dashboard.md")));
        let kept = target.ok().as_deref() == Some(DASHBOARD);
        if !ends || !once || actions[0][1] != "unknown" || !kept {
            other.push((id, told, actions));
        }
    }
    assert!(other.is_empty(), "these updates ended otherwise: {other:?}");
    for mut request in requests {
        let status = request.wait(until).await;
        assert_eq!(status.code(), Some(1), "request ended with {status}");
    }
}
