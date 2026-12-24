//! A worker whose polls for activities the server refuses and then takes again. The activities'
//! worker rides a refused poll out, so its run does not fail, and it runs what waits once its
//! polls are taken again. The relay and the holds of `failed_room.rs` serve here; the made delays
//! are its [`REFUSED`] and the constants below.

use super::failed_room::{hold, of, relay, relayed, turn, REFUSED};
use super::signals::attempt;
use super::*;
use temporalio_client::WorkflowTerminateOptions;

/// How many updates the case of the waiting applications has wait at their application.
const ASKED: usize = 4;

/// How long that case gives its updates to end once the polls are taken again: the client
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
    let worker = relayed(&case, "worker", address);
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
