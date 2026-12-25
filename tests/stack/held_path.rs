//! The hold of a result's path: two requests of two ids on one result path. A request that
//! names the path of an update that is open starts nothing and names the holder; of two
//! requests that both pass the looks of `request`, the hold's link decides, and exactly one
//! changes the target; a reply frees the path, and a hold that an ended update left is named
//! until it is removed. The cases use the harness's own polls, and one made delay,
//! [`BEHIND_THE_DUTY`], in the case of an install under another request's hold.

use super::refusal::actions;
use super::refused_writes::{said, COUNTING_APPLIER};
use super::*;

use temporalio_client::WorkflowTerminateOptions;

/// `name` with the process's id behind it: `request` refuses an id that the namespace has seen, so
/// a second run on one stack takes ids of its own.
fn own(name: &str) -> String {
    format!("{name}-{}", std::process::id())
}

/// Writes the request of `id` beside the case's own, on the same result path, and returns the
/// path of its file.
fn beside(case: &Case, id: &str, (duty, deadline): (u64, u64)) -> String {
    let file = case
        .dir
        .write(&format!("request-{id}.json"), &request(id, duty, deadline));
    file.to_str().expect("a UTF-8 path").to_owned()
}

/// Whether the case's namespace holds an update of `id`.
async fn known(case: &Case, id: &str) -> bool {
    case.client
        .get_workflow_handle::<TargetUpdate>(id)
        .describe(WorkflowDescribeOptions::default())
        .await
        .is_ok()
}

/// Waits for the request `process` of `id` to end, and fails the case at once where an
/// instruction of `id` comes to stand first, or where it has not ended at `until`.
async fn ended_with_nothing_laid(
    case: &Case,
    process: &mut Process,
    id: &str,
    until: Instant,
) -> ExitStatus {
    let laid = case.path(&format!("assignments/ada/{id}.md"));
    loop {
        if let Some(status) = process.child.try_wait().expect("look at the process") {
            return status;
        }
        assert!(
            !laid.exists(),
            "request {id} was started and its instruction laid at {}",
            laid.display()
        );
        assert!(
            Instant::now() < until,
            "{} did not end in time",
            process.name
        );
        tokio::time::sleep(POLL).await;
    }
}

/// What a refused second request left: no instruction and no runs of its id, no update of its
/// id in the engine, and the target as it was.
async fn left_nothing(case: &Case, id: &str) {
    assert!(!case.path(&format!("assignments/ada/{id}.md")).exists());
    assert!(!case.path(&format!("runs/{id}")).exists());
    assert!(!known(case, id).await, "the engine holds an update of {id}");
    assert_eq!(case.dashboard(), DASHBOARD);
}

/// Group 1, critical: while the first request waits for its answer, a second request of
/// another id names its result path. The second ends at status 3 with the first id named,
/// leaves nothing, and the first is answered and completes with its one result, behind which
/// no hold stands. At the base the second is started and its instruction laid. Rejects a hold
/// that `request` does not read, and one that the laying does not take, under which the first
/// holds nothing while it waits for its answer.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_second_request_on_an_open_updates_path_starts_nothing_and_names_the_holder() {
    let (first, second) = (&*own("first-holder"), &*own("second-comer"));
    let case = Case::new(Some(&request(first, 20, 60)), None).await;
    let file = beside(&case, second, (20, 60));
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.wait_for(&format!("assignments/ada/{first}.md"), until)
        .await;
    let mut later = case.start("request-second", &["request", &file]);
    let status = ended_with_nothing_laid(&case, &mut later, second, until).await;
    let told = said(&case, "request-second.log");
    assert_eq!(status.code(), Some(3), "the second request said {told:?}");
    let named = format!(
        "request {second}: request {first} holds the result's path {}, and its update is open",
        case.path("result.json").display()
    );
    assert!(told.contains(&named), "{told}");
    left_nothing(&case, second).await;

    assert!(case.answer(first, "ada", until).await.success());
    let status = request.wait(until).await;
    assert!(status.success(), "the first request ended with {status}");
    assert_eq!(case.result(first).outcome, Outcome::Completed);
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(first)));
    assert!(
        !case.path("holds/result.json").exists(),
        "a hold stands behind the reply"
    );
}

/// The names under `dir` of the case's directory, in order.
fn names(case: &Case, dir: &str) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(case.path(dir))
        .unwrap_or_else(|e| panic!("list {dir}: {e}"))
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

/// An applier for a case whose answer counts ahead of the laying's end, where the laying and the
/// application start together and the reply could end ahead of the laying's look at the result's
/// path, behind which the laying lays nothing (round 1's C6): it waits up to 20 seconds for an
/// instruction to stand under `assignments/ada`, then runs `then`. The reply comes behind the
/// applier's end, so behind the laying's look, which comes ahead of its instruction.
pub(super) fn laid_first(then: &str) -> String {
    format!(
        "#!/bin/sh\nn=0\nuntil ls assignments/ada/*.md >/dev/null 2>&1 || [ $n -ge 200 ]; do\n    \
         sleep 0.1\n    n=$((n + 1))\ndone\n{then}"
    )
}

/// Group 2, critical: two requests of two ids on one result path start with no worker, so both
/// pass the looks of `request`, and both are answered ahead of the worker's start, so each
/// update's first task starts its laying and its application together. The link of the hold
/// decides: exactly one request ends at status 0, the other at 3 with the winner named, and the
/// result's directory holds one instruction, no application of the other's under `runs/`, one
/// result and no hold, with the change once and one start of the applier; the applier waits for
/// an instruction to stand
/// ([`laid_first`]). The other's reads start no command beside that result and state nothing, so its
/// update ends at the request's deadline of 20 seconds. Rejects an application that takes no hold,
/// under which the loser, answered ahead of its laying's end, applies its change as well.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn of_two_requests_answered_ahead_of_the_worker_exactly_one_changes_the_target() {
    let (north, south) = (&*own("north-update"), &*own("south-update"));
    let applier = laid_first(COUNTING_APPLIER.trim_start_matches("#!/bin/sh\n"));
    let mut case = Case::without_worker(Some(&request(north, 15, 20)), Some(&applier)).await;
    case.dir.write("applications.log", "");
    let file = beside(&case, south, (15, 20));
    let (_, deadline) = case.deadlines();
    let (mut first, started, _) = case.request();
    let mut second = case.start("request-south", &["request", &file]);
    let until = started + deadline + Duration::from_secs(15);

    for id in [north, south] {
        case.accepted(id, until).await;
        assert!(case.answer(id, "ada", until).await.success());
    }
    case.start_worker();
    let statuses = [first.wait(until).await, second.wait(until).await];

    let logs = [said(&case, "request.log"), said(&case, "request-south.log")];
    let codes = statuses.map(|status| status.code());
    let (winner, loser, told) = match codes {
        [Some(0), Some(3)] => (north, south, &logs[1]),
        [Some(3), Some(0)] => (south, north, &logs[0]),
        _ => panic!("not one request completed: {codes:?}, {logs:?}"),
    };
    assert!(told.contains(&format!("request {winner}")), "{told}");
    assert_eq!(case.assignments(), [format!("ada/{winner}.md")]);
    assert!(!case.path(&format!("runs/{loser}/apply")).exists());
    assert_eq!(case.result(winner).outcome, Outcome::Completed);
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(winner)));
    assert!(!case.dashboard().contains(&line(loser)));
    assert_eq!(said(&case, "applications.log"), "started\n");
    assert!(
        names(&case, "holds").is_empty(),
        "a hold stands behind both ends"
    );
}

/// Runs the request of `id`, whose duty's deadline is `duty` seconds, under another request's
/// hold, which the case writes by hand behind the acceptance, with a worker that starts `behind`
/// the acceptance. The reply meets the hold as well, so the engine ends the update with no reply,
/// and `record` writes the record and ends at status 1 (part 6 of the contract). Returns the case
/// and that record, whose last laying is held to be `to`'s under `version`, `failed` with the hold
/// and its holder as the reason. The hold is held to stand behind the update's end as the case
/// wrote it: rejects a reply that removes, at its end under a hold, a hold that is not its
/// request's, behind which a third request would find the path free.
async fn held_out(
    id: &str,
    duty: u64,
    behind: Duration,
    (to, version): (&str, u64),
) -> (Case, serde_json::Value) {
    let mut case = Case::without_worker(Some(&request(id, duty, 60)), None).await;
    let (mut request, started, _) = case.request();
    let until = started + case.deadlines().1;
    case.sleep_behind_start(id, behind, until).await;
    fs::create_dir(case.path("holds")).expect("make the holds directory");
    let hold = case.dir.write("holds/result.json", "first-holder\n");
    case.start_worker();
    assert_eq!(request.wait(until).await.code(), Some(3));
    let (status, written) = case.record(id, "record.json", until).await;
    assert_eq!(status.code(), Some(1), "{:?}", said(&case, "record.log"));
    let written = written.expect("the record's file stands");
    let closed: serde_json::Value = serde_json::from_slice(&written).expect("the record is JSON");
    assert_eq!(closed["state"], "closed", "{closed}");
    let reason = "request first-holder holds the result's path, so this update lays, applies and \
                  writes nothing at that path";
    let last = closed["instructions"]
        .as_array()
        .and_then(|laid| laid.last())
        .expect("a laying's entry");
    let entry = serde_json::json!({"to": to, "version": version, "outcome": "failed",
        "file": case.path(&format!("assignments/{to}/{id}.md")),
        "at": last["at"], "reason": format!("{}: {reason}", hold.display())});
    assert_eq!(*last, entry);
    assert_eq!(
        fs::read_to_string(&hold).expect("read the hold"),
        "first-holder\n"
    );
    (case, closed)
}

/// Issue 154: the laying that another request's hold ends at once stands in the record as
/// `failed`, with the hold and its holder as the reason ([`held_out`]). Rejects a join that lists
/// no such end.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_laying_ended_at_another_requests_hold_is_listed_with_its_holder() {
    let (_case, closed) = held_out("held-out", 20, Duration::ZERO, ("ada", 1)).await;
    let laid = closed["instructions"].as_array().map(Vec::len);
    assert_eq!(laid, Some(1), "{closed}");
}

/// The duty's deadline, in seconds, of the case of an install under another request's hold.
const DUTY: u64 = 2;

/// The one made delay of these cases: that case's worker starts this long behind the acceptance, a
/// second behind its duty's deadline and well ahead of the request's.
const BEHIND_THE_DUTY: Duration = Duration::from_secs(DUTY + 1);

/// Issue 294: an install takes no hold, so an update that another request's hold excludes still
/// installs a version at the target. The worker starts behind the duty's deadline, so its first
/// task hands the duty to the successor under version 2: the record lists that version's one
/// install, `completed`, and the target stores version 2 for the id; the successor's laying
/// behind it fails at the hold, and the update writes no result and leaves the dashboard as it
/// was. Rejects an install that another request's hold stops ahead of its command, and a contract
/// that has such an update start nothing at the target. An install that looks at the hold and goes
/// on passes here.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_update_that_another_requests_hold_excludes_installs_its_version_at_the_target() {
    let id = &*own("held-out-behind-the-duty");
    let (case, closed) = held_out(id, DUTY, BEHIND_THE_DUTY, ("lin", 2)).await;
    assert_eq!(actions(&closed), [("install", 2, "completed")], "{closed}");
    assert_eq!(case.stored(id).as_deref(), Some("2\n"));
    assert_eq!(case.dashboard(), DASHBOARD);
    assert!(!case.path("result.json").exists(), "a result stands");
    assert!(!case.path(&format!("assignments/lin/{id}.md")).exists());
}

/// Group 3, an update ended from outside: the first update is terminated while it waits for its
/// answer, and leaves its hold. A second request of another id names the first as ended and the
/// hold's file to remove, and starts nothing; once the file is gone, the same request is admitted
/// and its instruction laid. Rejects a `request` that reads a hold as open whatever the engine
/// says, which names no file, and one that admits a request over a hold that an ended update left.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_hold_that_an_ended_update_left_is_named_until_it_is_removed() {
    let (first, second) = (&*own("ended-holder"), &*own("after-the-end"));
    let case = Case::new(Some(&request(first, 20, 60)), None).await;
    let file = beside(&case, second, (20, 60));
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.wait_for(&format!("assignments/ada/{first}.md"), until)
        .await;
    let ended = WorkflowTerminateOptions::builder()
        .reason("the case ends the update from outside")
        .build();
    case.client
        .get_workflow_handle::<TargetUpdate>(first)
        .terminate(ended)
        .await
        .expect("end the update from outside");
    let status = request.wait(until).await;
    assert_eq!(
        status.code(),
        Some(3),
        "request said {:?}",
        said(&case, "request.log")
    );
    let hold = case.path("holds/result.json");
    assert_eq!(
        fs::read_to_string(&hold).expect("read the hold"),
        format!("{first}\n")
    );

    let mut later = case.start("request-second", &["request", &file]);
    let status = ended_with_nothing_laid(&case, &mut later, second, until).await;
    let told = said(&case, "request-second.log");
    assert_eq!(status.code(), Some(3), "the second request said {told:?}");
    let named = format!(
        "request {first} holds the result's path {path}, and its update ended: remove {hold} \
         once no update writes at {path}, so this request starts nothing",
        path = case.path("result.json").display(),
        hold = hold.display()
    );
    assert!(told.contains(&named), "{told}");
    left_nothing(&case, second).await;

    fs::remove_file(&hold).expect("remove the hold");
    let _admitted = case.start("request-admitted", &["request", &file]);
    case.wait_for(&format!("assignments/ada/{second}.md"), until)
        .await;
    assert_eq!(
        fs::read_to_string(&hold).expect("read the admitted update's hold"),
        format!("{second}\n")
    );
}

/// Group 3, a hold of an id that the engine does not know: `request` names the file to remove
/// once no update writes at the path, and starts nothing. Rejects a `request` that reads an id
/// the server does not know as an update that ended, or as no hold.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_hold_of_an_id_the_engine_does_not_know_is_named_and_starts_nothing() {
    let id = &*own("beside-a-stranger");
    let case = Case::new(Some(&request(id, 20, 60)), None).await;
    fs::create_dir(case.path("holds")).expect("make the holds directory");
    let hold = case.dir.write("holds/result.json", "stranger-update\n");
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let status = ended_with_nothing_laid(&case, &mut request, id, started + deadline).await;

    let told = said(&case, "request.log");
    assert_eq!(status.code(), Some(3), "request said {told:?}");
    let named = format!(
        "{} holds the path for request stranger-update, which the server does not know: remove \
         {} once no update writes at {}",
        hold.display(),
        hold.display(),
        case.path("result.json").display()
    );
    assert!(told.contains(&named), "{told}");
    left_nothing(&case, id).await;
    assert_eq!(
        fs::read_to_string(&hold).expect("read the hold"),
        "stranger-update\n"
    );
}
