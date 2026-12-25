//! The loss that a failed worker of the activities leaves once the server takes its polls again.
//! The state is that of the fourth case of `failed_room.rs`, whose relay and holds serve here; the
//! made delays are that case's [`REFUSED`] and [`TAKEN_AGAIN`].

use super::failed_room::{hold, of, relay, relayed, turn, REFUSED};
use super::signals::attempt;
use super::*;
use temporalio_client::WorkflowTerminateOptions;

/// How many updates wait at their application.
const ASKED: usize = 4;

/// How long the case waits for the polls to be taken again: the 10 seconds between two tries of
/// the client library, and 2 more.
const TAKEN_AGAIN: Duration = Duration::from_secs(12);

/// How many times at most the case builds its state in one run.
const TRIES: usize = 3;

/// A failed worker of the activities takes no attempt that nothing runs, once the server takes its
/// polls again.
///
/// This does not hold, so the case is marked to panic. The loss: the client library still sends a
/// poll of the failed worker, the engine hands it an application that no code runs, and the update
/// fails at `application` with the effect `absent` and no applier run. Issue 247 tracks the repair,
/// which removes the mark, and the case then holds the repaired behavior.
///
/// The loss comes by a race of the client library's poll loop, in most tries and not in all: a poll
/// takes an application only where one still stands behind the worker's failed run. So the case
/// builds its state up to [`TRIES`] times, each with updates and workers of its own, and the first
/// try that shows the loss ends it. Where none does, it says so, prints the log of each try's first
/// worker and returns, which fails it while the mark stands.
///
/// In a try the worker, which reaches the server by a relay, lays the instructions of 4 updates for
/// `bea` and holds a laying for `ada` open. That laying's update is ended, so the engine has no
/// further attempt of it. The relay refuses the activities' connection for 80 seconds, so their
/// worker fails and the process stays behind its open laying. The 4 updates are answered, their
/// applications wait, and the relay hands the connection on again. 12 seconds on, the held laying
/// gets its turn, behind which the failed process ends, and a second worker runs each application
/// that still waits. The fourth case of `failed_room.rs` holds that end; here a process that serves
/// on, its polls recovered, holds the case as well.
///
/// Rejects a change that hides the loss by having the case panic for another reason: the expected
/// text opens the loss's own message, which is reached only where each update completed or was
/// lost as above, its application in the hands of a process that said its polls failed. A repaired
/// build never comes to that message, which fails the case while the mark stands.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
#[should_panic(expected = "behind the failed run of its activities' worker the process took")]
async fn a_failed_worker_of_the_activities_takes_no_attempt_once_its_polls_are_taken_again() {
    let id = "healed-link";
    let mut case = Case::without_worker(Some(&request(id, 100, 200)), None).await;
    for n in 1..=TRIES {
        try_for_the_loss(&mut case, &format!("{id}-{n}")).await;
    }
    println!(
        "none of {TRIES} tries lost an application: every update completed, with its applier run"
    );
}

/// One try of the case above, whose updates' ids open with `id`. It panics by the case's expected
/// text where an application was lost, and by another where an update ended in any other way than
/// completed. Else it prints the first worker's log, `<id>-first.log`, and ends both workers.
async fn try_for_the_loss(case: &mut Case, id: &str) {
    let first = format!("{id}-first");
    let held = turn(case, "ada");
    let (address, cut, heal) = relay();
    let mut worker = relayed(case, &first, address);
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
    let kept = hold(case, &format!("{id}-held"), &["ada"], until).await;
    let kept = case.client.get_workflow_handle::<TargetUpdate>(&kept[0]);
    let ended = kept.terminate(WorkflowTerminateOptions::default()).await;
    ended.expect("the server ends the held laying's update");
    cut();
    tokio::time::sleep(REFUSED).await;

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
        while attempt(case, asked, apply).await != Some((1, false)) {
            assert!(Instant::now() < until, "no application of {asked} waits");
            tokio::time::sleep(POLL).await;
        }
    }
    heal();
    tokio::time::sleep(TAKEN_AGAIN).await;
    let mut taken = Vec::new();
    for asked in &asked {
        let ran = case.path(&format!("runs/{asked}/apply")).is_dir();
        taken.push(attempt(case, asked, apply).await == Some((1, true)) && !ran);
    }
    let early = worker.child.try_wait().expect("look at the worker");
    assert_eq!(early, None, "the worker ended over its open laying");
    drop(held);

    case.start_worker();
    let until = Instant::now() + Duration::from_secs(120);
    let mut ended = Vec::new();
    for (asked, taken) in asked.iter().zip(taken) {
        case.closed(asked, until).await;
        let result = UpdateResult::read(&case.path(&format!("{asked}.json")));
        let result = result.expect("the update's result");
        let ran = case.path(&format!("runs/{asked}/apply")).is_dir();
        ended.push((taken, result.outcome, result.effect, ran));
    }
    let completed = |end: &_| matches!(end, (_, Outcome::Completed, None, true));
    let failed = Outcome::Failed(Stage::Application);
    let lost = (true, failed, Some(Effect::Absent), false);
    let said = "factory-runtime: the worker stopped: activity polling failed\n";
    let log = case.log(&first);
    let said = log.contains(said);
    assert!(
        ended
            .iter()
            .all(|end| completed(end) || said && *end == lost),
        "an update ended neither completed nor by the loss, as (whether the first process took \
         its application, outcome, effect, whether an applier ran): {ended:?}"
    );
    assert!(
        !ended.contains(&lost),
        "behind the failed run of its activities' worker the process took an application that it \
         did not run, and the updates ended as (whether it took the application, outcome, effect, \
         whether an applier ran): {ended:?}"
    );
    println!("no application was lost in the try {id}, whose first worker said:\n{log}");
    case.worker = None;
}
