//! A worker whose polls for activities the server refuses. The activities' worker rides a
//! refused poll out, so its run does not fail: in the first three cases the server takes the
//! polls again, and the worker runs what waits; in the fourth a signal stops it while they are
//! refused. The relay and the holds of `failed_room.rs` serve here, whose fourth case holds the
//! same of a worker that no update waits on; the made delays are that case's [`REFUSED`] and the
//! constants below.

use super::failed_room::{hold, of, relay, relayed, turn, REFUSED};
use super::record::read_out;
use super::signals::attempt;
use super::*;
use temporalio_client::WorkflowTerminateOptions;

/// How many updates the first case has wait at their application.
const ASKED: usize = 4;

/// How long the first case gives its updates to end once the polls are taken again: the client
/// library's 10 seconds between two tries of a poll, a fifth more by its spread, and 58 for the
/// applications, the reads and the replies.
const ENDED: Duration = Duration::from_secs(70);

/// How long a case gives the worker to end at its SIGTERM.
const STOPPED: Duration = Duration::from_secs(30);

/// What the worker says once, last, where a run of one of its workers failed.
const FAILED_RUN: &str = "factory-runtime: the worker stopped: ";

/// Holds that the worker `worker` of the case still runs and has said no line of a failed run,
/// then stops it by SIGTERM and holds that it ends at status 0.
async fn serves_and_stops(case: &Case, mut worker: Process, name: &str) {
    let ended = worker.child.try_wait().expect("look at the worker");
    let said = case.log(name);
    assert_eq!(ended, None, "the worker ended over refused polls: {said}");
    assert!(!said.contains(FAILED_RUN), "{said}");
    worker.terminate();
    let ended = worker.wait(Instant::now() + STOPPED).await;
    assert_eq!(ended.code(), Some(0), "{}", case.log(name));
}

/// A worker whose polls for activities the server refused takes no attempt that nothing runs,
/// once the server takes its polls again: it runs each attempt itself.
///
/// The worker, which reaches the server by a relay, lays the instructions of 4 updates for `bea`
/// and holds a laying for `ada` open. That laying's update is ended, so the engine has no further
/// attempt of it. The relay refuses the activities' connection for 80 seconds, past the 60
/// seconds in which the client library sends a refused poll again. The 4 updates are answered:
/// the rooms take each answer and schedule its application, which waits. The relay hands the
/// connection on again, and with no second worker each of the 4 updates completes, its applier
/// run: the worker took each application and ran it. The worker still runs, has said no line of
/// a failed run, and ends at status 0 at a SIGTERM.
///
/// Rejects a worker whose run of the activities fails over the refused polls and keeps a poll
/// behind that failure, as the build ahead of issue 247's repair did: its process stays behind
/// the open laying with no code that runs an activity, so no application is run, and one that
/// its poll takes once the server takes that poll again fails its update at `application` with
/// the effect `absent` and no applier run.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_failed_worker_of_the_activities_takes_no_attempt_once_its_polls_are_taken_again() {
    let id = "healed-link";
    let case = Case::without_worker(Some(&request(id, 100, 200)), None).await;
    let held = turn(&case, "ada");
    let (address, cut, heal) = relay();
    let worker = relayed(&case, "worker", address, "sh apply.sh");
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
    tokio::time::sleep(REFUSED).await;

    let apply = ActivityDefinition::name(&Activities::apply);
    let until = Instant::now() + Duration::from_secs(10);
    for asked in &asked {
        let answered = factory_runtime::workflow::answer(&case.client, asked, "bea".into(), None);
        answered.await.expect("answer in the owner's name");
        while attempt(&case, asked, apply).await != Some((1, false)) {
            assert!(Instant::now() < until, "no application of {asked} waits");
            tokio::time::sleep(POLL).await;
        }
    }
    heal();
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
        let ran = case.path(&format!("runs/{asked}/apply")).is_dir();
        ended.push((result.map(|result| (result.outcome, result.effect)), ran));
    }
    let completed = (Some((Outcome::Completed, None)), true);
    assert!(
        ended.iter().all(|end| *end == completed),
        "behind its refused polls the worker did not run each application that waited once its \
         polls were taken again: the updates stand as (outcome and effect where a result stands, \
         whether an applier ran) {ended:?}, and these are open: {open:?}; the worker said:\n{}",
        case.log("worker")
    );
    drop(held);
    serves_and_stops(&case, worker, "worker").await;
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
/// heartbeat timeout, so the read that decides waits for a poll. 80 seconds behind the cut the
/// relay hands the connection on again: the worker itself reads the target and carries the update
/// to `completed`, the change made once by one applier, and `request` ends at status 0. The
/// worker still runs, has said no line of a failed run, and ends at status 0 at a SIGTERM.
/// Rejects a worker whose run of the activities fails over the refused polls: no code of it runs
/// the read once the server takes its polls again, and the update stays open with no second
/// worker.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_cut_link_of_the_activities_over_an_open_application_loses_no_update() {
    let id = "cut-link";
    let case = Case::without_worker(Some(&request(id, 100, 200)), Some(GATED_APPLIER)).await;
    let (address, cut, heal) = relay();
    let worker = relayed(&case, "worker", address, "sh made-apply.sh");
    let (mut request, started, _) = case.request();
    let until = started + Duration::from_secs(60);
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    case.wait_for("applications.log", until).await;
    cut();
    let refused = Instant::now();
    tokio::time::sleep(LET_GO).await;
    case.dir.write("go-apply", "");
    tokio::time::sleep((refused + REFUSED).saturating_duration_since(Instant::now())).await;
    heal();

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
    serves_and_stops(&case, worker, "worker").await;
}

/// A transfer beside refused polls of the activities' worker, whose rooms serve on: the rooms
/// take the transfer, so `transfer` ends at status 0 and the record reads the duty as moving, and
/// the version's install waits for a poll. Until one takes it, the duty has no holder whose
/// answer counts: the owner's and the new holder's are refused. Once the relay hands the
/// connection on again, the worker itself installs the version, lays the new holder's instruction
/// and completes the update by that holder's answer; it still runs, has said no line of a failed
/// run, and ends at status 0 at a SIGTERM. Rejects a worker whose run of the activities fails
/// over the refused polls: its process ends at status 1, and no code of it runs the install.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_transfer_beside_refused_polls_of_the_activities_waits_for_their_return() {
    let id = "moving-duty";
    let case = Case::without_worker(Some(&request(id, 300, 400)), None).await;
    let (address, cut, heal) = relay();
    let worker = relayed(&case, "worker", address, "sh apply.sh");
    let until = Instant::now() + Duration::from_secs(30);
    let moved = format!("{id}-moved");
    let text = request(&moved, 300, 400)
        .replace("\"ada\"", "\"bea\"")
        .replace("result.json", &format!("{moved}.json"));
    case.start_carried(&moved, &text).await;
    case.wait_for(&format!("assignments/bea/{moved}.md"), until)
        .await;
    cut();
    tokio::time::sleep(REFUSED).await;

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
    assert!(case.answer(&moved, "bea", until).await.success());
    case.answer_as(&moved, "noor", 2, until).await;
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
    let refused = |n: usize| out["answers"][n]["verdict"] == "refused";
    assert!(refused(0) && refused(1), "{}", out["answers"]);

    heal();
    let until = Instant::now() + Duration::from_secs(60);
    case.wait_for(&format!("assignments/noor/{moved}.md"), until)
        .await;
    case.answer_as(&moved, "noor", 2, until).await;
    let closed = case.closed(&moved, until).await;
    assert_eq!(closed, WorkflowExecutionStatus::Completed);
    let result = UpdateResult::read(&case.path(&format!("{moved}.json"))).expect("the result");
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("noor"));
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(&moved)));
    serves_and_stops(&case, worker, "worker").await;
}

/// How long behind the cut of the link the fourth case sends its signal.
const SIGNALLED: Duration = Duration::from_secs(3);

/// How long the fourth case gives a stopped worker whose polls are refused to end: the 60
/// seconds for which the client library sends a refused poll again, the 10 between two of its
/// tries, and 10 more.
const STOPPED_REFUSED: Duration = Duration::from_secs(80);

/// A stop while the polls for activities are refused ends the worker, at status 1 with the line
/// of the failed polls. The relay ends the connection of the activities' worker and refuses each
/// call on it; 3 seconds on a SIGTERM reaches the worker, which says that it stops. The client
/// library then hands the worker the error of a refused poll once each poll in its hands has
/// ended, inside 80 seconds, and the worker's last line is that of the failed polls. Rejects a
/// stopped worker that keeps a refused poll for as long as the server refuses, which a stop
/// would not end, and one that ends at status 0 with no line of polls that no server took.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_stop_while_the_polls_for_activities_are_refused_ends_the_worker_with_their_line() {
    let id = "stopped-refused";
    let case = Case::without_worker(Some(&request(id, 100, 200)), None).await;
    let (address, cut, _) = relay();
    let mut worker = relayed(&case, "worker", address, "sh apply.sh");
    let (_request, started, _) = case.request();
    let until = started + Duration::from_secs(60);
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    cut();
    tokio::time::sleep(SIGNALLED).await;
    worker.terminate();
    let ended = worker.wait(Instant::now() + STOPPED_REFUSED).await;
    let said = case.log("worker");
    assert_eq!(ended.code(), Some(1), "{said}");
    let lines = format!("{STOPS}{FAILED_RUN}activity polling failed\n");
    assert!(said.ends_with(&lines), "{said}");
}
