//! A worker whose polls for activities the server refuses. The activities' worker rides a
//! refused poll out while it serves, so its run does not fail: in the first three cases the
//! server takes the polls again, and the worker runs what waits; in the fourth a signal stops it
//! while they are refused, and its run fails there. The relay and the holds of `failed_room.rs`
//! serve here, whose fourth case holds the same where the laying of a new update waits. No case
//! counts the seconds of the refusal: each waits by [`refused`] until the relay's count of the
//! refused polls for activities shows the refusal past the client library's 60 seconds. The made
//! delays are that file's [`SERVED_ON`] and [`PAUSED`] and the constants below.

use super::driver::history;
use super::failed_room::{hold, of, refused, relay, relayed, turn, PAUSED, SERVED_ON};
use super::record::read_out;
use super::signals::{attempt, completes_polls};
use super::*;
use temporalio_client::WorkflowTerminateOptions;

/// How many updates the first case has wait at their application.
const ASKED: usize = 4;

/// How long the first case gives its updates to end once the polls are taken again: the 10
/// seconds that the client library leaves behind a poll's last refusal before it sends that poll
/// again, which it spreads by nothing, or the poller's pause behind a poll that the client handed
/// on, at most 10 seconds with a spread of a fifth, so 12; and 58 for the applications, the reads
/// and the replies.
const ENDED: Duration = Duration::from_secs(70);

/// How long a case gives the worker to end at its SIGTERM.
const STOPPED: Duration = Duration::from_secs(30);

/// What the worker says once, last, where a run of one of its workers failed.
const FAILED_RUN: &str = "factory-runtime: the worker stopped: ";

/// Waits until [`PAUSED`] has passed behind `healed`, the moment at which the relay handed the
/// link on again, holds that the worker `worker` of the case still runs and has said no line of a
/// failed run, then stops it by SIGTERM and holds that it ends at status 0.
async fn serves_and_stops(case: &Case, mut worker: Process, name: &str, healed: Instant) {
    tokio::time::sleep_until((healed + PAUSED).into()).await;
    let ended = worker.child.try_wait().expect("look at the worker");
    let said = case.log(name);
    assert_eq!(ended, None, "the worker ended over refused polls: {said}");
    assert!(!said.contains(FAILED_RUN), "{said}");
    worker.terminate();
    let ended = worker.wait(Instant::now() + STOPPED).await;
    assert_eq!(ended.code(), Some(0), "{}", case.log(name));
}

/// The made applier of the first case: at its start an application, whose instruction states a
/// change, adds its request's id to `applications.log`, and then applies as the shipped applier
/// does; an install marks nothing.
const MARKING_APPLIER: &str = "#!/bin/sh
if grep -q '^- change: ' \"$1\"; then sed -n 's/^- request: //p' \"$1\" >> applications.log; fi
exec sh apply.sh \"$@\"
";

/// What the engine's history of the update `id` holds of its applications: how many it
/// scheduled, the attempt at which each started, how many completed and how many timed out.
async fn applications(case: &Case, id: &str) -> (usize, Vec<i32>, usize, usize) {
    let apply = ActivityDefinition::name(&Activities::apply);
    let events = history(case, id).await;
    let scheduled = events.iter().filter(|event| schedules(event, apply));
    let scheduled: Vec<i64> = scheduled.map(|event| event.event_id).collect();
    let (mut started, mut completed, mut timed_out) = (Vec::new(), 0, 0);
    for event in &events {
        match &event.attributes {
            Some(Attributes::ActivityTaskStartedEventAttributes(start))
                if scheduled.contains(&start.scheduled_event_id) =>
            {
                started.push(start.attempt);
            }
            Some(Attributes::ActivityTaskCompletedEventAttributes(end))
                if scheduled.contains(&end.scheduled_event_id) =>
            {
                completed += 1;
            }
            Some(Attributes::ActivityTaskTimedOutEventAttributes(end))
                if scheduled.contains(&end.scheduled_event_id) =>
            {
                timed_out += 1;
            }
            _ => {}
        }
    }
    (scheduled.len(), started, completed, timed_out)
}

/// A worker whose polls for activities the server refused takes no attempt that nothing runs,
/// once the server takes its polls again: it runs each attempt itself.
///
/// The worker, which reaches the server by a relay, lays the instructions of 4 updates for `bea`
/// and holds a laying for `ada` open. That laying's update is ended, so the engine has no further
/// attempt of it. The relay refuses each call of the activities' connection until its count shows
/// refusals across the 60 seconds in which the client library sends a refused poll again, and
/// one poll behind them ([`refused`]). The 4 updates are answered:
/// the rooms take each answer and schedule its application, which waits. The relay hands the
/// connection on again, and with no second worker each of the 4 updates completes, its applier
/// run: the worker took each application and ran it. No replacement did: the engine's history of
/// each update holds one application, scheduled once, started at its first attempt and completed,
/// and none that timed out, and the case's applier marked one start for each id. The worker
/// still runs, has said no line of
/// a failed run, and ends at status 0 at a SIGTERM.
///
/// Rejects a worker whose run of the activities fails over the refused polls and keeps a poll
/// behind that failure, as the build ahead of issue 247's repair did: its process stays behind
/// the open laying with no code that runs an activity, so no application is run, and one that
/// its poll takes once the server takes that poll again fails its update at `application` with
/// the effect `absent` and no applier run; and one that loses a waiting application to such a
/// poll and completes the update by a later attempt or a second application, whose directory
/// of runs stands as well.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_failed_worker_of_the_activities_takes_no_attempt_once_its_polls_are_taken_again() {
    let id = "healed-link";
    let case = Case::without_worker(Some(&request(id, 100, 200)), Some(MARKING_APPLIER)).await;
    let held = turn(&case, "ada");
    let (address, cut, heal, polls) = relay();
    let mut worker = relayed(&case, "worker", address);
    let until = Instant::now() + Duration::from_secs(40);
    let asked: Vec<String> = (0..ASKED).map(|n| format!("{id}-asked-{n}")).collect();
    for asked in &asked {
        let text = of("bea", asked)
            .replace("_seconds\": 100", "_seconds\": 300")
            .replace("_seconds\": 200", "_seconds\": 400");
        case.start_carried(asked, &text).await;
    }
    for asked in &asked {
        case.wait_for(&format!("assignments/bea/{asked}.md"), until)
            .await;
    }
    let kept = hold(&case, &format!("{id}-held"), &["ada"], until).await;
    let kept = case.client.get_workflow_handle::<TargetUpdate>(&kept[0]);
    let ended = kept.terminate(WorkflowTerminateOptions::default()).await;
    ended.expect("the server ends the held laying's update");
    cut();
    refused(&polls, &mut worker).await;

    let apply = ActivityDefinition::name(&Activities::apply);
    let until = Instant::now() + Duration::from_secs(10);
    for asked in &asked {
        let answered = factory_runtime::workflow::answer(
            &case.client,
            asked,
            "bea".into(),
            None,
            factory_runtime::workflow::token(),
        );
        answered.await.expect("answer in the owner's name");
        while attempt(&case, asked, apply).await != Some((1, false)) {
            assert!(Instant::now() < until, "no application of {asked} waits");
            tokio::time::sleep(POLL).await;
        }
    }
    let healed = heal();
    let until = Instant::now() + ENDED;
    let mut open: Vec<&String> = asked.iter().collect();
    while !open.is_empty() && Instant::now() < until {
        tokio::time::sleep(POLL).await;
        let mut still = Vec::new();
        for asked in open {
            if case.status(asked).await == WorkflowExecutionStatus::Running {
                still.push(asked);
            }
        }
        open = still;
    }
    let mut ended = Vec::new();
    for asked in &asked {
        let result = UpdateResult::read(&case.path(&format!("{asked}.json"))).ok();
        let result = result.map(|result| (result.outcome, result.effect));
        let ran = case.path(&format!("runs/{asked}/apply")).is_dir();
        ended.push((case.status(asked).await, result, ran));
    }
    let completed = (
        WorkflowExecutionStatus::Completed,
        Some((Outcome::Completed, None)),
        true,
    );
    assert!(
        ended.iter().all(|end| *end == completed),
        "behind its refused polls the worker did not run each application that waited once its \
         polls were taken again: the updates stand as (the engine's status, outcome and effect \
         where a result stands, whether an applier ran) {ended:?}; the worker said:\n{}",
        case.log("worker")
    );
    for asked in &asked {
        let seen = applications(&case, asked).await;
        let once = (1, vec![1], 1, 0);
        assert_eq!(
            seen, once,
            "{asked}: how many applications the engine scheduled, the attempt at which each \
             started, how many completed and how many timed out"
        );
    }
    let marks = fs::read_to_string(case.path("applications.log")).unwrap_or_default();
    let mut marks: Vec<&str> = marks.lines().collect();
    marks.sort_unstable();
    assert_eq!(marks, asked, "the ids whose applier marked its start");
    drop(held);
    serves_and_stops(&case, worker, "worker", healed).await;
}

/// A made applier: an application, whose instruction states a change, records its start and
/// waits for the file `go-apply`, 50 seconds at most, ahead of the shipped applier; an install
/// runs at once.
const GATED_APPLIER: &str = "#!/bin/sh
n=0
if grep -q '^- change: ' \"$1\"; then
    echo started >> applications.log
    while [ ! -e go-apply ] && [ $n -lt 500 ]; do sleep 0.1; n=$((n + 1)); done
fi
exec sh apply.sh \"$@\"
";

/// How long behind the cut of the link the second case lets the held applier go.
const LET_GO: Duration = Duration::from_secs(8);

/// The link of the activities' worker is cut over an open application, and the update is not
/// lost. The case holds the application's applier; a relay ends the connection of the activities'
/// worker and refuses each call on it. 8 seconds behind the cut the applier goes on and changes
/// the target; the worker's report of it is refused, and the engine ends the attempt at its
/// heartbeat timeout, so the read that decides waits for a poll, untaken once the relay's count
/// shows the refusal past the client library's 60 seconds ([`refused`]). Then the
/// relay hands the connection on again: the worker itself reads the target and carries the update
/// to `completed`, the change made once by one applier, and `request` ends at status 0; the
/// record reads the application `unknown`, by its missed heartbeat, and the read as having found
/// the change. The
/// worker still runs, has said no line of a failed run, and ends at status 0 at a SIGTERM.
/// Rejects a worker whose run of the activities fails over the refused polls: no code of it runs
/// the read once the server takes its polls again, and the update stays open with no second
/// worker; and a second application behind the lost report.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_cut_link_of_the_activities_over_an_open_application_loses_no_update() {
    let id = "cut-link";
    let case = Case::without_worker(Some(&request(id, 100, 200)), Some(GATED_APPLIER)).await;
    let (address, cut, heal, polls) = relay();
    let mut worker = relayed(&case, "worker", address);
    let (mut request, started, _) = case.request();
    let until = started + Duration::from_secs(60);
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    case.wait_for("applications.log", until).await;
    cut();
    tokio::time::sleep(LET_GO).await;
    case.dir.write("go-apply", "");
    refused(&polls, &mut worker).await;
    // The application's report was refused: the engine ended its attempt, and the read waits.
    let verify = ActivityDefinition::name(&Activities::verify);
    assert_eq!(attempt(&case, id, verify).await, Some((1, false)));
    let healed = heal();

    let status = request.wait(started + Duration::from_secs(215)).await;
    println!("{id}: the worker said: {}", case.log("worker"));
    println!(
        "{id}: request ended with {status} and said: {}",
        case.log("request")
    );
    let result = UpdateResult::read(&case.path("result.json")).ok();
    let outcome = result.as_ref().map(|result| &result.outcome);
    assert_eq!(outcome, Some(&Outcome::Completed), "{result:?}");
    assert_eq!(status.code(), Some(0));
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let appliers = fs::read_to_string(case.path("applications.log")).unwrap_or_default();
    assert_eq!(appliers, "started\n");
    let until = Instant::now() + Duration::from_secs(30);
    let out = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let (applied, read) = (&out["actions"][0], &out["actions"][1]);
    assert_eq!(applied["kind"], "apply", "{}", out["actions"]);
    assert_eq!(applied["outcome"], "unknown", "{}", out["actions"]);
    assert_eq!(applied["reason"], "it missed its heartbeat");
    assert_eq!(read["kind"], "verify", "{}", out["actions"]);
    assert_eq!(read["found"], "present", "{}", out["actions"]);
    serves_and_stops(&case, worker, "worker", healed).await;
}

/// A transfer beside refused polls of the activities' worker, whose rooms serve on: the rooms
/// take the transfer, so `transfer` ends at status 0 and the record reads the duty as moving to
/// the new holder at version 2, and the version's install waits for a poll, the target storing
/// no version. Until a poll takes it, the duty has no holder whose answer counts: the owner's
/// and the new holder's are refused. Once the relay hands the connection on again, the worker
/// itself installs the version, which the target stores ahead of the new holder's answer, lays
/// that holder's instruction and completes the update by that answer; it still runs, has said no
/// line of a failed run, and ends at status 0 at a SIGTERM. Rejects a worker whose run of the
/// activities fails over the refused polls: its process ends at status 1, and no code of it runs
/// the install; and an answer that counts while the version's install waits untaken.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_transfer_beside_refused_polls_of_the_activities_waits_for_their_return() {
    let id = "moving-duty";
    let case = Case::without_worker(Some(&request(id, 300, 400)), None).await;
    let (address, cut, heal, polls) = relay();
    let mut worker = relayed(&case, "worker", address);
    let until = Instant::now() + Duration::from_secs(30);
    let moved = format!("{id}-moved");
    let text = request(&moved, 300, 400)
        .replace("\"ada\"", "\"bea\"")
        .replace("result.json", &format!("{moved}.json"));
    case.start_carried(&moved, &text).await;
    case.wait_for(&format!("assignments/bea/{moved}.md"), until)
        .await;
    cut();
    refused(&polls, &mut worker).await;

    let until = Instant::now() + Duration::from_secs(30);
    let status = case.transfer(&moved, "noor", 1).wait(until).await;
    println!(
        "{id}: transfer ended with {status} and said: {}",
        case.said("noor")
    );
    assert_eq!(status.code(), Some(0), "{}", case.said("noor"));
    let install = ActivityDefinition::name(&Activities::install);
    while attempt(&case, &moved, install).await.is_none() {
        assert!(Instant::now() < until, "no install waits for a worker");
        tokio::time::sleep(POLL).await;
    }
    assert_eq!(case.answer(&moved, "bea", until).await.code(), Some(1));
    let early = case.answer_under(&moved, "noor", 2, until).await;
    assert_eq!(early.code(), Some(1), "{}", case.log("answer-noor"));
    let out = read_out(
        &case,
        &moved,
        |out| out["answers"].as_array().is_some_and(|a| a.len() == 2),
        until,
    )
    .await;
    println!(
        "{id}: with the install waiting, the record reads the state {}, the holder {}, the \
         version {} and the answers {}",
        out["state"], out["holder"], out["authority_version"], out["answers"]
    );
    assert_eq!(attempt(&case, &moved, install).await, Some((1, false)));
    assert_eq!(out["state"], "moving", "{out}");
    assert_eq!(out["holder"], "noor", "{out}");
    assert_eq!(out["authority_version"], 2, "{out}");
    assert_eq!(case.stored(&moved), None, "a version stands at the target");
    let refused = |n: usize| out["answers"][n]["verdict"] == "refused";
    assert!(refused(0) && refused(1), "{}", out["answers"]);

    let healed = heal();
    let until = Instant::now() + Duration::from_secs(60);
    case.wait_for(&format!("assignments/noor/{moved}.md"), until)
        .await;
    // Ahead of the new holder's answer, whose application stores the version as well.
    assert_eq!(case.stored(&moved).as_deref(), Some("2\n"));
    case.answer_as(&moved, "noor", 2, until).await;
    let closed = case.closed(&moved, until).await;
    assert_eq!(closed, WorkflowExecutionStatus::Completed);
    let result = UpdateResult::read(&case.path(&format!("{moved}.json"))).expect("the result");
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("noor"));
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(&moved)));
    serves_and_stops(&case, worker, "worker", healed).await;
}

/// How long the fourth case gives its stopped worker to end: a refused poll that the client
/// library still sends again at the signal is handed on at its first refusal later than 60
/// seconds behind its first, which comes 10 seconds behind the last one inside them, so inside
/// 70 seconds of the signal; and 10 more. It bounds this case alone: a stopped
/// worker also waits for the commands it runs, of which this one runs none.
const STOPPED_REFUSED: Duration = Duration::from_secs(80);

/// A stop while the polls for activities are refused ends the worker at status 1 with the line
/// of the failed polls, on a server with the key `frontend.enableCancelWorkerPollsOnShutdown`,
/// which the case reads of its namespace. The relay ends the connection of the activities' worker
/// and refuses each call on it. Once its count shows refusals across the 60 seconds in which the
/// client library sends a refused poll again, and one poll behind them ([`refused`]), and 5
/// seconds on, the worker still runs and has added nothing to its standard output or its
/// standard error since the instruction was laid, and a SIGTERM reaches it: it says that it stops,
/// the client library hands it the error of the first refused poll that ends, and its last line
/// is that of the failed polls, inside 80 seconds of the signal. Rejects a worker whose run
/// fails over the refused polls ahead of any signal, which has ended inside those 5 seconds with
/// no line of a
/// stop; a stopped worker that keeps a refused poll for as long as the server refuses, which a
/// stop would not end; one that ends at status 0 with no line of polls that no server took; and
/// a serving worker that says a line of the refusal, its own or the library's.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_stop_while_the_polls_for_activities_are_refused_ends_the_worker_with_their_line() {
    let id = "stopped-refused";
    let case = Case::without_worker(Some(&request(id, 100, 200)), None).await;
    assert!(
        completes_polls(&case).await,
        "the namespace does not report worker_poll_complete_on_shutdown, the server's key \
         frontend.enableCancelWorkerPollsOnShutdown, under which this end holds"
    );
    let (address, cut, _, polls) = relay();
    let mut worker = relayed(&case, "worker", address);
    let (_request, started, _) = case.request();
    let until = started + Duration::from_secs(60);
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    let streams = || (case.out("worker"), case.log("worker"));
    let served = streams();
    cut();
    refused(&polls, &mut worker).await;
    tokio::time::sleep(SERVED_ON).await;
    let ended = worker.child.try_wait().expect("look at the worker");
    let said = case.log("worker");
    assert_eq!(ended, None, "the worker ended over refused polls: {said}");
    let added = "the worker's two streams ahead of the refusal and ahead of the signal";
    assert_eq!(streams(), served, "{added}");
    worker.terminate();
    let ended = worker.wait(Instant::now() + STOPPED_REFUSED).await;
    let said = case.log("worker");
    assert_eq!(ended.code(), Some(1), "{said}");
    let lines = format!("{STOPS_IDLE}{FAILED_RUN}activity polling failed\n");
    assert!(said.ends_with(&lines), "{said}");
}
