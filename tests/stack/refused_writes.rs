//! Writes that the file system refuses, as the worker's own user can make it refuse them: a case
//! takes a mode bit from a directory that the update writes in, ahead of the request or from the
//! answer on, for some seconds or for good, with no interposed call, no privilege and no made
//! delay but the refusal's own; and writes that the writer's own rule refuses, where the case
//! lays an entry at a publication's name behind the request's start; and two cases lower the
//! worker's own soft limit of open files to 0 for 4 seconds. Each case reads what
//! `request` says beside what the update left. The first increment's cases refuse no write: they
//! pass an application that ends for good at one refusal ahead of its applier's start, a reply
//! whose three attempts are spent inside three seconds, an engine's end of the tries at their
//! bound handed on as a failure, and a `request` that waits with no end.
//!
//! A case whose mode binds nothing, as for root, is passed over.

use super::driver::{count, history};
use super::effect::entries;
use super::record::read_out;
use super::*;

use rustix::process::{getrlimit, prlimit, Resource, Rlimit};
use std::os::unix::fs::PermissionsExt;
use temporalio_client::{WorkflowCancelOptions, WorkflowTerminateOptions};
use temporalio_common::protos::temporal::api::command::v1::{
    command, CancelWorkflowExecutionCommandAttributes, Command,
};
use temporalio_common::protos::temporal::api::enums::v1::CommandType;
use temporalio_common::protos::temporal::api::workflowservice::v1::{
    PollWorkflowTaskQueueRequest, RespondWorkflowTaskCompletedRequest,
};

/// A directory whose mode a case changed. Dropping it gives the directory back whole, so that
/// the case reads what the update left and its directory goes with it.
pub(super) struct Mode(PathBuf);

impl Mode {
    pub(super) fn set(path: PathBuf, mode: u32) -> Mode {
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).expect("set the mode");
        Mode(path)
    }

    /// Moves the directory to `mode` in one step, so that no other mode stands between.
    fn to(&self, mode: u32) {
        fs::set_permissions(&self.0, fs::Permissions::from_mode(mode)).expect("set the mode");
    }
}

impl Drop for Mode {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o700));
    }
}

/// Whether `dir` takes a new name; a file the probe made is removed.
pub(super) fn takes_a_name(dir: &Path) -> bool {
    let probe = dir.join("probe");
    let made = fs::File::create_new(&probe).is_ok();
    if made {
        fs::remove_file(&probe).expect("remove the probe");
    }
    made
}

/// What the process that wrote `log` in the case's directory said.
pub(super) fn said(case: &Case, log: &str) -> String {
    fs::read_to_string(case.path(log)).unwrap_or_else(|e| panic!("read {log}: {e}"))
}

/// What the process `name` of the case said: its standard output and then its standard error,
/// from the two logs that `Process::start` writes.
fn told_by(case: &Case, name: &str) -> String {
    said(case, &format!("{name}.out.log")) + &said(case, &format!("{name}.log"))
}

/// A made applier: it notes its start in `applications.log`, which the case lays ahead, and
/// then applies as the shipped applier does.
pub(super) const COUNTING_APPLIER: &str = "#!/bin/sh
echo started >> applications.log
exec sh apply.sh \"$1\" \"$2\"
";

/// The working values of the engine's spacing of tries, from `src/workflow/mod.rs`, and the
/// wait of `request` behind the request's deadline, from `src/main.rs`: the bounds of a case's
/// waits that ride them out.
const RETRY_CAP: Duration = Duration::from_secs(30);
const REPLY_MARGIN: Duration = Duration::from_secs(12);

/// The case of a request `id` with a counting applier, its log and the logs of `answer` laid
/// ahead, so that a closed directory refuses none of the case's own writes.
async fn counting(id: &str, duty: u64, deadline: u64) -> Case {
    let case = Case::new(Some(&request(id, duty, deadline)), Some(COUNTING_APPLIER)).await;
    case.dir.write("applications.log", "");
    for process in ["answer-ada", "answer-lin", "request"] {
        lay_logs(&case, process);
    }
    case
}

/// Lays the two logs of the process `name`, its standard error's and its standard output's, as
/// `Process::start` opens them, so that a process the case starts while its directory takes no
/// name finds them standing.
fn lay_logs(case: &Case, name: &str) {
    for log in [format!("{name}.log"), format!("{name}.out.log")] {
        case.dir.write(&log, "");
    }
}

/// When a case closes its directory: ahead of the request, to open it again that many seconds
/// behind the request's start; or from the owner's answer on, made where it does not stand, to
/// open it again that many seconds behind the answer.
#[derive(Clone, Copy)]
enum Closed {
    Ahead(u64),
    FromTheAnswer(u64),
}

/// The shape of groups 1 to 3: the directory `dir` of the case's, `.` for the result's own, takes
/// no new name (mode 555) as `closed` says, and then takes names again; the update ends
/// `completed` with one result, the change once in the target and one start of the applier, the
/// record holds one application and one read, each `completed`, and `request` ends at status 0.
/// `runs` stands ahead, as an earlier request leaves it. Rejects a stage that a refused write ends
/// early, and an action on the target that a refused making ends with no start, behind which the
/// record holds a further entry.
async fn completes_behind(id: &str, dir: &str, closed: Closed) {
    let case = counting(id, 20, 60).await;
    fs::create_dir(case.path("runs")).expect("make the runs directory");
    let (_, deadline) = case.deadlines();
    let path = case.path(dir);
    let close = || {
        fs::create_dir_all(&path).expect("make the directory");
        let mode = Mode::set(path.clone(), 0o555);
        (!takes_a_name(&path)).then_some(mode)
    };
    let mut ahead = None;
    if let Closed::Ahead(_) = closed {
        ahead = close();
        if ahead.is_none() {
            eprintln!("{dir} takes a name under mode 555 here: case passed over");
            return;
        }
    }
    let (request, started, _) = case.request();
    let until = started + deadline;
    if let Closed::Ahead(seconds) = closed {
        tokio::time::sleep_until((started + Duration::from_secs(seconds)).into()).await;
        drop(ahead.take());
    }
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    let answered = if let Closed::FromTheAnswer(seconds) = closed {
        let Some(mode) = close() else {
            eprintln!("{dir} takes a name under mode 555 here: case passed over");
            return;
        };
        let answered = case.answer(id, "ada", until).await;
        tokio::time::sleep(Duration::from_secs(seconds)).await;
        drop(mode);
        answered
    } else {
        case.answer(id, "ada", until).await
    };
    assert!(answered.success(), "answer ended with {answered}");
    completed_once(&case, id, request, until).await;
}

/// The end that the shape of groups 1 to 3 holds, behind the owner's answer: `request` ends at
/// status 0 by `until`, the update ends `completed` with one result, the change once in the
/// target and one start of the applier, and the record holds one application and one read, each
/// `completed`.
async fn completed_once(case: &Case, id: &str, mut request: Process, until: Instant) {
    let status = request.wait(until).await;

    let told = told_by(case, "request");
    assert!(
        status.success(),
        "request ended with {status} and said {told:?}"
    );
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let starts = said(case, "applications.log");
    assert_eq!(starts, "started\n", "the applier did not start once");
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Completed);
    let closed = read_out(case, id, |out| out["state"] == "closed", until).await;
    let ended: Vec<[String; 2]> = (entries(&closed).into_iter())
        .map(|[kind, outcome, _]| [kind, outcome])
        .collect();
    let once = [["apply", "completed"], ["verify", "completed"]];
    assert_eq!(ended, once.map(|e| e.map(str::to_owned)), "{closed}");
    // One line an attempt, not one a making (issue #156): behind its start's line the worker
    // says a failed try of the laying or of the reply, which the engine makes again, and nothing
    // of an action whose refused makings were ridden out inside its one attempt. Rejects a
    // worker that writes a line for each refused making.
    let lines = case.worker_log(1, until).await;
    let behind = lines.strip_prefix(&serves(case));
    let behind = behind.unwrap_or_else(|| panic!("the start's line: {lines}"));
    let tried_again = |line: &&str| {
        ["lay", "reply"].iter().any(|write| {
            line.starts_with(&format!(
                "factory-runtime: request {id}: {write} failed at attempt "
            ))
        })
    };
    let other: Vec<&str> = behind.lines().filter(|line| !tried_again(line)).collect();
    assert!(other.is_empty(), "{other:?}");
}

/// Group 1, the reply, critical: the result's directory takes no name from the answer on, for 5
/// seconds, with `runs` laid ahead as an earlier request leaves it, so the application and the
/// verification pass and the reply's staging file waits for the directory. At the base the
/// reply's three attempts are spent inside three seconds, and the update ends with no reply.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_result_directory_closed_for_5_seconds_from_the_answer_on_holds_no_stage_back() {
    completes_behind("closed-5", ".", Closed::FromTheAnswer(5)).await;
}

/// Group 1 for 12 seconds, past the engine's fourth try, 7 seconds behind the first.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_result_directory_closed_for_12_seconds_from_the_answer_on_holds_no_stage_back() {
    completes_behind("closed-12", ".", Closed::FromTheAnswer(12)).await;
}

/// Group 2, a laying: the owner's directory of instructions takes no name for the request's
/// first 5 seconds, and the laying stands inside the duty's deadline.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_instructions_directory_closed_for_5_seconds_holds_the_laying_back() {
    completes_behind("closed-owner", "assignments/ada", Closed::Ahead(5)).await;
}

/// Group 2, a verification ahead of its verifier's start: the verification's directory takes no
/// name for 5 seconds from the answer on, so no verifier starts until it does.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_verification_directory_closed_for_5_seconds_holds_the_verifier_back() {
    completes_behind(
        "closed-verify",
        "runs/closed-verify/verify",
        Closed::FromTheAnswer(5),
    )
    .await;
}

/// Group 3, one start, critical: `runs` beside the result, as an earlier request leaves it,
/// takes no name for 2 seconds behind the answer, so no application's directory is made and no
/// applier starts until it does; then the applier starts once.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_runs_directory_closed_for_2_seconds_behind_the_answer_starts_the_applier_once() {
    completes_behind("closed-runs", "runs", Closed::FromTheAnswer(2)).await;
}

/// Group 2, a laying refused to the duty's deadline: the owner's directory of instructions takes
/// no name for the whole update. The engine ends the laying's tries at the duty's deadline, the
/// timer of that deadline hands the duty on, the successor's instruction is laid, and the
/// successor's answer completes the update, and the record lists the owner's laying as failed
/// with its path and its reason (issue 154). Rejects the engine's end of the tries read as a
/// failure ahead of the duty's deadline, which fails the update at `assignment`, and a record
/// that leaves the failed laying out.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_owners_directory_closed_to_the_duty_deadline_hands_the_duty_to_the_successor() {
    let id = "closed-to-handoff";
    let case = counting(id, 6, 30).await;
    let owner = case.path("assignments/ada");
    fs::create_dir_all(&owner).expect("make the owner's directory");
    let _closed = Mode::set(owner.clone(), 0o555);
    if takes_a_name(&owner) {
        eprintln!("the directory takes a name under mode 555 here: case passed over");
        return;
    }
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.wait_for(&format!("assignments/lin/{id}.md"), until)
        .await;
    assert!(
        started.elapsed() >= duty,
        "the successor's instruction stood ahead of the duty's deadline"
    );
    // The successor's laying stands in the record ahead of its answer, so the two entries below
    // do not turn on which task takes the laying's end (review C33).
    let laid = |out: &serde_json::Value| {
        let entries = out["instructions"].as_array().into_iter().flatten();
        entries
            .into_iter()
            .any(|e| e["to"] == "lin" && e["outcome"] == "laid")
    };
    read_out(&case, id, laid, until).await;
    assert!(case.answer(id, "lin", until).await.success());
    let status = request.wait(until).await;

    let told = told_by(&case, "request");
    assert!(
        status.success(),
        "request ended with {status} and said {told:?}"
    );
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("lin"));
    assert_eq!(case.assignments(), [format!("lin/{id}.md")]);
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let entries = closed["instructions"].as_array().expect("instructions");
    let file = case.path(&format!("assignments/ada/{id}.md"));
    assert_eq!(entries.len(), 2, "{closed}");
    assert_eq!(entries[0]["to"], "ada");
    assert_eq!(entries[0]["file"], file.to_str().expect("a UTF-8 path"));
    assert_eq!(entries[0]["outcome"], "failed");
    let reason = entries[0]["reason"].as_str().expect("a reason");
    assert!(
        reason.contains(&*owner.to_string_lossy()) && reason.contains("os error 13"),
        "the reason {reason:?}"
    );
    assert_eq!(
        (&entries[1]["to"], &entries[1]["outcome"]),
        (&"lin".into(), &"laid".into())
    );
}

/// Group 2 behind a transfer (issue 28): with the owner's instruction laid, a transfer to a third
/// name takes version 2, and the new holder's directory of instructions takes no name for 6
/// seconds from the transfer on. The update stays open with the new holder's laying open in the
/// record and no instruction of that name, and an attempt of its laying meets the closed
/// directory; once the directory takes names a later attempt lays the instruction of
/// version 2, and the new holder's answer under it completes the update, the applier
/// started once for the install of version 2, which the transfer takes (issue 29), and once for
/// the application. Rejects a laying of a transferred duty that a refused write ends early, which
/// fails the update at `assignment` ahead of the duty's deadline.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_new_holders_directory_closed_for_6_seconds_behind_a_transfer_holds_the_laying_back() {
    let id = "closed-behind-transfer";
    let case = counting(id, 20, 60).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    let holder = case.path("assignments/kai");
    fs::create_dir_all(&holder).expect("make the new holder's directory");
    let closed = Mode::set(holder.clone(), 0o555);
    if takes_a_name(&holder) {
        eprintln!("the directory takes a name under mode 555 here: case passed over");
        return;
    }
    let transferred = case.transfer(id, "kai", 1).wait(until).await;
    assert!(transferred.success(), "transfer ended with {transferred}");
    let opened = Instant::now() + Duration::from_secs(6);

    tokio::time::sleep_until(opened.into()).await;
    let held = read_out(&case, id, |out| out["holder"] == "kai", until).await;
    let laying = (held["open"].as_array().expect("what is open").iter())
        .any(|open| open["kind"] == "lay" && open["name"] == "kai");
    assert!(laying, "the new holder's laying is not open: {held}");
    assert_eq!(held["state"], "held", "{held}");
    assert!(held.get("result").is_none(), "{held}");
    let file = format!("assignments/kai/{id}.md");
    assert!(
        !case.path(&file).exists(),
        "{file} stood in a closed directory"
    );
    drop(closed);
    let instruction = case.instruction(id, "kai", until).await;
    assert!(instruction.contains("- authority: 2\n"), "{instruction}");
    case.answer_as(id, "kai", 2, until).await;
    let status = request.wait(until).await;
    // An attempt of the new holder's laying met the closed directory, and a later one laid it.
    let events = history(&case, id).await;
    let laying = events
        .iter()
        .filter(|e| schedules(e, ActivityDefinition::name(&Activities::assign)))
        .nth(1)
        .map(|e| e.event_id);
    let started = events.iter().find_map(|event| match &event.attributes {
        Some(Attributes::ActivityTaskStartedEventAttributes(started))
            if Some(started.scheduled_event_id) == laying =>
        {
            Some(started)
        }
        _ => None,
    });
    let started = started.expect("the new holder's laying started");
    let met = started
        .last_failure
        .as_ref()
        .map(|failure| &failure.message);
    assert!(started.attempt > 1, "{started:?}");
    assert!(
        met.is_some_and(|m| m.contains("assignments/kai")),
        "{started:?}"
    );
    // The worker said each refused try of the laying, one line a try with the engine's attempt,
    // and none of the try that laid it (issue #156). A staging name's end differs by the try.
    let lines = case.worker_log(started.attempt as usize, until).await;
    let refused = lines
        .strip_prefix(&serves(&case))
        .expect("the start's line");
    let refused: Vec<&str> = refused.lines().collect();
    assert_eq!(refused.len(), started.attempt as usize - 1, "{lines}");
    for (line, n) in refused.iter().zip(1..) {
        let start = format!(
            "factory-runtime: request {id}: lay failed at attempt {n}: {}/",
            holder.display()
        );
        assert!(line.starts_with(&start), "{line}");
        assert!(
            line.ends_with(": Permission denied (os error 13)"),
            "{line}"
        );
    }

    let told = told_by(&case, "request");
    assert!(
        status.success(),
        "request ended with {status} and said {told:?}"
    );
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("kai"));
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let starts = said(&case, "applications.log");
    assert_eq!(
        starts, "started\nstarted\n",
        "the applier did not start once for the install and once for the application"
    );
}

impl Case {
    /// Sets the soft limit of open files (`RLIMIT_NOFILE`) of the case's worker process alone:
    /// `Some(0)` lets it open no file and start no command, while the descriptors it holds, its
    /// connection among them, stay; `None` gives back the limit this process holds.
    fn worker_may_open(&self, soft: Option<u64>) {
        let own = getrlimit(Resource::Nofile);
        let worker = Pid::from_child(&self.worker.as_ref().expect("a worker").child);
        let limit = Rlimit {
            current: soft.or(own.current),
            maximum: own.maximum,
        };
        prlimit(Some(worker), Resource::Nofile, limit).expect("set the worker's limit");
    }
}

/// Group 3 at an install behind a transfer (an outside reader's case): the worker can open no
/// file from just ahead of the transfer, which the record takes, to 4 seconds behind it, the
/// case's one made delay. The duty's deadline stands 30 seconds behind the acceptance, so 20
/// seconds behind the request's start the duty is `kai`'s, the install of version 2 has returned
/// and `kai`'s instruction stands: the install rides out its refused making inside its one
/// attempt, and behind its return the holder's instruction is laid (the parent specification's
/// D4). Rejects an install that ends its attempt at the first refused making, whose attempts
/// the record spends inside the engine's first seconds, which leaves the duty `moving` with no
/// instruction for its holder until the duty's deadline hands it on.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_that_can_open_no_file_for_4_seconds_behind_a_transfer_holds_the_install_back() {
    let id = "no-descriptor-install";
    let case = counting(id, 30, 40).await;
    let (_request, started, _) = case.request();
    let until = started + Duration::from_secs(20);
    case.instruction(id, "ada", until).await;
    case.worker_may_open(Some(0));
    let transferred = case.transfer(id, "kai", 1).wait(until).await;
    assert!(
        transferred.success(),
        "transfer ended with {transferred}: {}",
        case.said("kai")
    );
    tokio::time::sleep(Duration::from_secs(4)).await;
    case.worker_may_open(None);

    let laid = case.path(&format!("assignments/kai/{id}.md"));
    while !laid.is_file() && Instant::now() < until {
        tokio::time::sleep(POLL).await;
    }
    let out = read_out(&case, id, |_| true, until + Duration::from_secs(5)).await;
    let installs: Vec<String> = (out["actions"].as_array().into_iter().flatten())
        .map(|a| {
            let text = |name: &str| a[name].as_str().unwrap_or("").to_owned();
            format!("{} {} {}", text("kind"), a["version"], text("outcome"))
        })
        .collect();
    assert_eq!(
        (
            out["state"].as_str(),
            out["holder"].as_str(),
            laid.is_file()
        ),
        (Some("held"), Some("kai"), true),
        "20 seconds behind the request's start and some 15 behind the fault's end, the record \
         reads its actions as {installs:?} and waits for {}",
        out["open"]
    );
}

/// Group 3 at an application (an outside reader's case): the worker can open no file from just
/// ahead of the owner's answer to 4 seconds behind it, the case's one made delay, inside a duty
/// of 20 seconds and a request of 60. The application's attempt takes the hold of the result's
/// path ahead of its first making, and the take opens the hold and the result's directory. The
/// case holds the shape of [`completes_behind`]: the application rides out the want of a
/// descriptor inside its one attempt, as an install rides out its refused making (the parent
/// specification's D4), and the applier starts once. Rejects an application that ends its
/// attempt at its take with no applier started, which the record counts as one of the three and
/// behind which it holds a further entry; three such takes end the update at `application`.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_that_can_open_no_file_for_4_seconds_behind_the_answer_starts_the_applier_once() {
    let id = &format!("no-descriptor-application-{}", std::process::id());
    let case = counting(id, 20, 60).await;
    let (_, deadline) = case.deadlines();
    let (request, started, _) = case.request();
    let until = started + deadline;
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    case.worker_may_open(Some(0));
    let answered = case.answer(id, "ada", until).await;
    tokio::time::sleep(Duration::from_secs(4)).await;
    case.worker_may_open(None);
    assert!(answered.success(), "answer ended with {answered}");
    completed_once(&case, id, request, until).await;
}

/// Waits for the update's history to hold `activities` completed activities, and fails the case
/// where it does not at `until`.
async fn completed(case: &Case, id: &str, activities: usize, until: Instant) {
    while count(&history(case, id).await, EventType::ActivityTaskCompleted) < activities {
        assert!(
            Instant::now() < until,
            "{activities} activities did not end in time"
        );
        tokio::time::sleep(POLL).await;
    }
}

/// Leaves `result` at the case's result path as a reply does whose sync behind its link failed:
/// over the result's directory at mode 300, which takes the link and cannot be opened for its
/// sync. It waits for the worker's line of that refused open, by which the worker's own reply ends
/// in two courses. An attempt that comes to its take of the hold behind the change to mode 300 is
/// refused there, since the take syncs that directory first (issue 190), and writes nothing: the
/// result's own writer then writes `result` here. An attempt that took the hold ahead of the
/// change and comes to its write behind it links its result and fails at the sync behind the link:
/// that result, held equal to `result`, is the one left, and nothing is written here.
///
/// An attempt that begins under mode 300 leaves no result, which the second course would hide. So
/// there the reply's result stands aside, at `set-aside.json` beside its path, until a further
/// attempt has ended by that line and left none, and is then put back. No code of the worker looks
/// for that name: a reply opens the names that its request gives and those that the runtime makes
/// from them, and lists no directory.
async fn leave_unsynced(case: &Case, result: &UpdateResult, until: Instant) {
    let refused = "the open for the sync failed";
    let refusals = || case.log("worker").matches(refused).count();
    while refusals() == 0 {
        assert!(Instant::now() < until, "no reply was refused in time");
        tokio::time::sleep(POLL).await;
    }
    let path = case.path("result.json");
    if path.exists() {
        let standing = UpdateResult::read(&path).expect("the reply's result reads");
        assert_eq!(&standing, result, "a refused reply wrote another result");
        let aside = case.path("set-aside.json");
        fs::rename(&path, &aside).expect("set the reply's result aside");
        let said = refusals();
        while refusals() == said {
            assert!(
                Instant::now() < until,
                "no further reply was refused in time"
            );
            tokio::time::sleep(POLL).await;
        }
        assert!(
            !path.exists(),
            "a reply refused at its take wrote its result"
        );
        fs::rename(&aside, &path).expect("put the reply's result back");
        return;
    }
    let failed = result.write(&path).expect_err("a directory with no sync");
    assert!(failed.to_string().contains(refused), "{failed}");
}

/// Group 4, a sync that failed behind its link. The result's directory takes no name from the
/// answer on, with `runs` made ahead as an earlier request leaves it, so the stages pass and the
/// reply cannot stage its file; once the verification has ended, the directory takes names and
/// cannot be read, so the reply is refused at its take of the hold, or, where it took its hold
/// ahead of that change, writes the same result and fails at its sync; and the result that stands
/// there, `completed`, is one whose sync behind its link failed ([`leave_unsynced`]). A later
/// `request` of the file says that the update is open and where its
/// result stands, while the first one waits; with the directory readable the reply's next try
/// settles the equal result, and the first `request` ends at status 0. Rejects a reply that
/// reports the result written over a directory that it cannot sync, one that writes its result
/// ahead of the syncs of its take, and one that ends at such a refusal, behind which `request`
/// names no update that is open.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_result_whose_directory_cannot_be_read_stands_open_until_it_can() {
    let id = "unread-beside";
    let case = counting(id, 20, 60).await;
    fs::create_dir(case.path("runs")).expect("make the runs directory");
    lay_logs(&case, "request-later");
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    let mode = Mode::set(case.dir.path().to_path_buf(), 0o555);
    if takes_a_name(case.dir.path()) {
        eprintln!("the directory takes a name under mode 555 here: case passed over");
        return;
    }
    assert!(case.answer(id, "ada", until).await.success());
    completed(&case, id, 3, until).await;
    mode.to(0o300);
    if fs::read_dir(case.dir.path()).is_ok() {
        eprintln!("the directory reads under mode 300 here: case passed over");
        return;
    }
    let path = case.path("result.json");
    let result = UpdateResult {
        id: id.to_owned(),
        outcome: Outcome::Completed,
        answered_by: Some("ada".to_owned()),
        effect: None,
        evidence: Some(case.path(&format!("runs/{id}/verify/attempt-1/evidence.md"))),
    };
    leave_unsynced(&case, &result, until).await;
    let standing = UpdateResult::read(&path).expect("the result reads");
    assert_eq!(standing.outcome, Outcome::Completed);
    let file = case.path("request.json");
    let file = file.to_str().expect("a UTF-8 path");
    let later = case
        .start("request-later", &["request", file])
        .wait(until)
        .await;
    let first = request.child.try_wait().expect("look at request");
    drop(mode);
    let status = request.wait(until).await;

    let told = told_by(&case, "request-later");
    assert_eq!(later.code(), Some(3), "the later request said {told:?}");
    let stands = format!("open, and its result stands at {}", path.display());
    assert!(told.contains(&stands), "{told}");
    assert_eq!(first, None, "the first request ended ahead of the sync");
    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.result(id).outcome, Outcome::Completed);
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Completed);
}

/// The failed assignment result is visible, its sync failed ([`leave_unsynced`]), while the first
/// `request` is still running.
/// The later `request` reports the open update under the failed request's `id`.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_failed_result_over_an_open_update_names_no_further_update() {
    let id = "failed-unsynced";
    let case = counting(id, 2, 4).await;
    fs::create_dir(case.path("runs")).expect("make the runs directory");
    lay_logs(&case, "request-later");
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline + REPLY_MARGIN;

    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    let mode = Mode::set(case.dir.path().to_path_buf(), 0o300);
    if fs::read_dir(case.dir.path()).is_ok() {
        eprintln!("the directory reads under mode 300 here: case passed over");
        return;
    }
    let result = UpdateResult {
        id: id.to_owned(),
        outcome: Outcome::Failed(Stage::Assignment),
        answered_by: None,
        effect: None,
        evidence: None,
    };
    leave_unsynced(&case, &result, until).await;
    let file = case.path("request.json");
    let file = file.to_str().expect("a UTF-8 path");
    let later = case
        .start("request-later", &["request", file])
        .wait(until)
        .await;
    let first = request.child.try_wait().expect("look at request");
    drop(mode);
    let status = request.wait(until).await;

    let told = told_by(&case, "request-later");
    assert_eq!(later.code(), Some(3), "the later request said {told:?}");
    let path = case.path("result.json");
    let refused = format!(
        "factory-runtime: {0}: a file stands at the result's path: the result of request {id}, \
         which failed at assignment; the update of this id is open, and its result stands at {0}\n",
        path.display()
    );
    assert_eq!(told, refused);
    assert_eq!(first, None, "the first request ended ahead of the sync");
    assert_eq!(status.code(), Some(1), "request ended with {status}");
    assert_eq!(case.result(id).outcome, Outcome::Failed(Stage::Assignment));
}

/// Another request's result, as its writer leaves it.
const OTHER_RESULT: &str = r#"{"version": 0, "id": "another-update", "outcome": "completed",
  "answered_by": "ada", "evidence": "/evidence.md", "live_adoption": "pending"}
"#;

/// The end of the line of a `request` whose update ended with no reply.
fn unreplied(id: &str) -> String {
    format!(
        "a result need not stand there, and `factory-runtime record --request {id} --out <file>` \
         shows what the update did\n"
    )
}

/// An update that a client of the server terminates, with no worker to take it, ends with no
/// reply: the `request` that waits for it ends at status 3, and says that nothing stands at the
/// result's path, how the engine ended the update, and the record. Rejects a line that leaves the
/// end unsaid, which reads as a reply that is still to come.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_terminated_update_ends_its_request_with_how_the_engine_ended_it() {
    let id = "terminated-update";
    let case = Case::without_worker(Some(&request(id, 20, 60)), None).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    case.accepted(id, until).await;
    let handle = case.client.get_workflow_handle::<TargetUpdate>(id);
    let ended = handle.terminate(WorkflowTerminateOptions::default()).await;
    ended.expect("the server ends the update");
    let status = request.wait(until).await;

    let told = told_by(&case, "request");
    assert_eq!(status.code(), Some(3), "request said {told:?}");
    let ended = format!(
        "factory-runtime: request {id}: ended with no result: nothing stands at {}; the engine \
         ended this update with no reply (terminated); {}",
        case.path("result.json").display(),
        unreplied(id)
    );
    assert_eq!(told, waits(&case, id) + &ended);
}

/// An update that a worker ends as cancelled behind a client's cancel request, as a worker of a
/// build ahead of issue 185 does over an open activity: this build's worker takes such a request
/// as the request's deadline (`tests/stack/cancel.rs`), so the case answers the update's one task
/// itself. The update ends with no reply, and the line says so.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_cancelled_update_ends_its_request_with_how_the_engine_ended_it() {
    let id = "cancelled-update";
    let case = Case::without_worker(Some(&request(id, 20, 60)), None).await;
    let (mut request, started, _) = case.request();
    let until = started + Duration::from_secs(15);
    case.accepted(id, until).await;
    let handle = case.client.get_workflow_handle::<TargetUpdate>(id);
    let asked = handle.cancel(WorkflowCancelOptions::default()).await;
    asked.expect("the server takes the cancel request");
    let mut engine = case.client.clone();
    let poll = PollWorkflowTaskQueueRequest {
        namespace: case.namespace.clone(),
        task_queue: Some(TASK_QUEUE.to_owned().into()),
        ..Default::default()
    };
    let task = engine.poll_workflow_task_queue(tonic::Request::new(poll));
    let task = task.await.expect("the update's task").into_inner();
    let cancelled = Command {
        command_type: CommandType::CancelWorkflowExecution.into(),
        attributes: Some(
            command::Attributes::CancelWorkflowExecutionCommandAttributes(
                CancelWorkflowExecutionCommandAttributes::default(),
            ),
        ),
        ..Default::default()
    };
    let end = RespondWorkflowTaskCompletedRequest {
        namespace: case.namespace.clone(),
        task_token: task.task_token,
        commands: vec![cancelled],
        ..Default::default()
    };
    let ended = engine.respond_workflow_task_completed(tonic::Request::new(end));
    ended.await.expect("the server ends the update");
    let status = request.wait(until).await;

    let told = told_by(&case, "request");
    assert_eq!(status.code(), Some(3), "request said {told:?}");
    let ended = "the engine ended this update with no reply (cancelled); ".to_owned();
    assert!(told.ends_with(&(ended + &unreplied(id))), "{told}");
}

/// Group 5, an end no retry cures, behind a result that came to stand: behind the request's
/// start, which found no result, the case lays another request's result at the path. The
/// application looks at the path behind its take of the hold and ends at once with no applier
/// started, the reply ends at once at that result and removes its own hold, and the result stays
/// as it stands; `request` ends at status 3 and names that request's id, the reply's own cause and
/// the record; the update fails marked
/// as one that no retry runs again, with the reply's failure as its cause. The worker says its one
/// application in one line with no number, each of the 4 reads behind it up to the request's deadline
/// of 12 seconds, which start no verifier
/// beside that entry (issue #295), in one as well, and the reply in one, tried no more (issue
/// #156). Rejects the other
/// id's result tried again, behind which the reply rides out the request's deadline and the
/// line of `request` names no reply that failed, an update failed as the reply's failure,
/// which a caller's retry policy runs again whole (the later round), and an application whose
/// refusal ahead of its command the worker does not say.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn another_requests_result_at_the_path_ends_the_reply_at_once() {
    let id = "other-result";
    let case = counting(id, 10, 12).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline + Duration::from_secs(15);

    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    case.dir.write("result.json", OTHER_RESULT);
    assert!(case.answer(id, "ada", until).await.success());
    let status = request.wait(until).await;

    let told = told_by(&case, "request");
    assert_eq!(status.code(), Some(3), "request said {told:?}");
    let path = case.path("result.json");
    let path = path.display();
    let ended = format!(
        "factory-runtime: request {id}: ended with no result of its own: {path} is the result of \
         request another-update; the engine ended this update with no reply (its reply's attempts \
         failed: {path}: another file stands there already and stays); {}",
        unreplied(id)
    );
    assert_eq!(told, waits(&case, id) + &ended);
    assert_eq!(
        fs::read_to_string(case.path("result.json")).unwrap(),
        OTHER_RESULT
    );
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Failed);
    assert_eq!(said(&case, "applications.log"), "", "an applier started");
    // Its start, the application, the reads behind it, which leave no further one, and the reply.
    let lines = case.worker_log(1 + 1 + 4 + 1, until).await;
    let applied = format!(
        "factory-runtime: request {id}: apply failed: {path}: an entry stands at the result's \
         path, so this update lays, applies and writes nothing there; the attempt left no \
         directory\n"
    );
    assert_eq!(lines.matches(&applied).count(), 1, "{lines}");
    let read = format!(
        "factory-runtime: request {id}: verify failed: an entry stood at the result's path ahead of \
         the verify command's start; the attempt left no directory\n"
    );
    assert_eq!(lines.matches(&read).count(), 4, "{lines}");
    let replied = format!(
        "factory-runtime: request {id}: reply failed at attempt 1, tried no more: {path}: another \
         file stands there already and stays\n"
    );
    assert!(lines.ends_with(&replied), "{lines}");
    let failure = history(&case, id)
        .await
        .into_iter()
        .find_map(|event| match event.attributes {
            Some(Attributes::WorkflowExecutionFailedEventAttributes(failed)) => failed.failure,
            _ => None,
        });
    let failure = failure.expect("the history holds the failure");
    let flag = match &failure.failure_info {
        Some(FailureInfo::ApplicationFailureInfo(info)) => Some(info.non_retryable),
        _ => None,
    };
    assert_eq!(flag, Some(true), "{failure:?}");
    let cause = failure
        .cause
        .as_ref()
        .and_then(|cause| cause.failure_info.as_ref());
    assert!(
        matches!(cause, Some(FailureInfo::ActivityFailureInfo(_))),
        "{failure:?}"
    );
}

/// Group 5, an end no retry cures, at a laying: behind the request's start, with no worker yet,
/// the case lays other bytes at the owner's instruction's name. The laying ends at once, the
/// update fails at `assignment` with no applier started, and the bytes stay; the worker says the
/// refusal in one line, tried no more (issue #156). Rejects a conflicting
/// entry tried again to the duty's deadline.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn other_bytes_at_an_instructions_name_fail_the_assignment_at_once() {
    const OTHER: &str = "# Another instruction\n";
    let id = "other-instruction";
    let mut case = Case::without_worker(Some(&request(id, 20, 60)), None).await;
    let (duty, _) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + duty;

    case.accepted(id, until).await;
    fs::create_dir_all(case.path("assignments/ada")).expect("make the owner's directory");
    let instruction = case.dir.write(&format!("assignments/ada/{id}.md"), OTHER);
    case.start_worker();
    let status = request.wait(until).await;

    let told = told_by(&case, "request");
    assert_eq!(status.code(), Some(1), "request said {told:?}");
    assert!(told.contains("failed at assignment"), "{told}");
    assert_eq!(case.result(id).outcome, Outcome::Failed(Stage::Assignment));
    assert_eq!(fs::read_to_string(&instruction).unwrap(), OTHER);
    let refused = format!(
        "factory-runtime: request {id}: lay failed at attempt 1, tried no more: {}: another file \
         stands there already and stays\n",
        instruction.display()
    );
    assert_eq!(case.worker_log(2, until).await, serves(&case) + &refused);
    assert!(
        !case.path("runs").exists(),
        "a stage behind the assignment ran"
    );
    assert_eq!(case.dashboard(), DASHBOARD);
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let path = instruction.to_str().expect("a UTF-8 path");
    let entries = closed["instructions"].as_array().expect("instructions");
    assert_eq!(entries.len(), 1, "{closed}");
    let entry = |field: &str| entries[0][field].clone();
    assert_eq!(
        [entry("to"), entry("file"), entry("outcome")],
        ["ada", path, "failed"].map(serde_json::Value::from)
    );
    let reason = entries[0]["reason"].as_str().expect("a reason");
    assert!(
        reason.contains(path) && reason.contains("another file stands there"),
        "the reason {reason:?}"
    );
}

/// Group 6, the end of `request`: the result's directory takes no name from ahead of the request
/// past its deadline of 3 seconds, so nothing is laid, the stage ends at the request's deadline,
/// and the reply waits for the directory. `request` ends at status 3 inside the deadline and its
/// 12 seconds, says that the update's end was not seen inside its wait and names the result's
/// path; with the directory open
/// again, the reply's next try writes the result, which reads `failed` at `assignment`, and a
/// second `request` of the file starts nothing and says so. With the result and the runs of the
/// id then removed, as a caller who clears the path to ask again leaves them (the install of the
/// handoff's version, left to run behind the update's close, makes its files inside its attempt
/// once the directory opens), nothing stands at the result's path and no
/// runs of the id stand, and a third `request` of the file starts nothing by the engine's word
/// alone and says that the update of its id has ended. No line of any of them holds the engine's
/// words. By the engine's spacing the case takes near 19 seconds. Rejects a `request` that waits
/// for its reply with no end, and one that starts the update of an id again once its first
/// update has closed, which runs the change a second time.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn request_ends_at_status_3_over_an_update_that_is_open_and_names_its_result() {
    let id = "open-at-the-end";
    let case = counting(id, 1, 3).await;
    lay_logs(&case, "request-again");
    let (_, deadline) = case.deadlines();
    let closed = Mode::set(case.dir.path().to_path_buf(), 0o555);
    if takes_a_name(case.dir.path()) {
        eprintln!("the directory takes a name under mode 555 here: case passed over");
        return;
    }
    let (mut request, started, _) = case.request();
    // `request` counts its wait from ahead of its start of the update, so it ends by the
    // acceptance, the request's deadline and its margin; the second is the wait's own poll's.
    let accepted = case.accepted(id, started + deadline).await;
    let ends = accepted + deadline + REPLY_MARGIN;
    let left = ends.duration_since(SystemTime::now()).unwrap_or_default();
    let status = request
        .wait(Instant::now() + left + Duration::from_secs(1))
        .await;
    let ended = started.elapsed();
    drop(closed);
    let path = case.path("result.json");
    let until = started + deadline + REPLY_MARGIN + RETRY_CAP;
    case.wait_for("result.json", until).await;
    let closed = case.closed(id, until).await;
    let file = case.path("request.json");
    let file = file.to_str().expect("a UTF-8 path");
    let again = case
        .start("request-again", &["request", file])
        .wait(until)
        .await;

    let told = told_by(&case, "request");
    assert_eq!(status.code(), Some(3), "request said {told:?}");
    assert!(
        ended >= deadline + REPLY_MARGIN,
        "request ended {ended:?} behind its start"
    );
    let open = format!(
        "started, and it may still be running: its end was not seen inside its wait of 15 \
         seconds; its result will stand at {}",
        path.display()
    );
    assert!(told.contains(&open), "{told}");
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Failed(Stage::Assignment));
    assert_eq!(closed, WorkflowExecutionStatus::Completed);
    let told_again = told_by(&case, "request-again");
    assert_eq!(
        again.code(),
        Some(3),
        "the second request said {told_again:?}"
    );
    let ended = format!(
        "{}: a file stands at the result's path: the result of request {id}, which failed at \
         assignment",
        path.display()
    );
    assert!(told_again.contains(&ended), "{told_again}");
    fs::remove_file(&path).expect("remove the result");
    let runs = case.path(&format!("runs/{id}"));
    if runs.exists() {
        fs::remove_dir_all(&runs).expect("remove the runs of the id");
    }
    let third = case
        .start("request-third", &["request", file])
        .wait(until)
        .await;
    let told_third = told_by(&case, "request-third");
    assert_eq!(
        third.code(),
        Some(3),
        "the third request said {told_third:?}"
    );
    let held = format!(
        "request {id} did not start: the namespace {} holds an update of this id that has ended, \
         and an id serves one update",
        case.namespace
    );
    assert!(told_third.contains(&held), "{told_third}");
    assert!(!path.exists(), "a second update of the id wrote a result");
    let lines = told.lines().chain(told_again.lines());
    for line in lines.chain(told_third.lines()) {
        assert!(
            !line.contains("Workflow") && !line.contains("Activity"),
            "{line}"
        );
    }
    assert!(
        !case.path("assignments").exists(),
        "an instruction was laid"
    );
}

/// A result of the request's own id, padded with spaces past the 64 KiB that `request` reads of
/// an entry at the result's path (`RESULT_BYTES` in `src/update/result.rs`, whose plain case is
/// `request_tells_how_the_update_of_its_id_ended_where_its_result_stands` in
/// `tests/command.rs`): behind an update that completed, a later `request` of the file gets the
/// plain refusal of the files, and its look at the update that the server holds reads the entry
/// through the same bound, so it adds that the update ended with no result of its own and why.
/// Rejects a look that reads the entry whole, which reads the padded file as the update's own
/// result and adds nothing to the refusal.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_later_request_reads_a_result_past_its_bound_as_no_result() {
    let id = "past-the-bound";
    let case = counting(id, 20, 60).await;
    lay_logs(&case, "request-later");
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    let path = case.path("result.json");
    let written = fs::read_to_string(&path).expect("read the result");
    // Trailing spaces keep the JSON valid and bring the file to one byte past 64 KiB.
    let past = format!("{written}{}", " ".repeat(64 * 1024 + 1 - written.len()));
    fs::write(&path, &past).expect("pad the result");
    let file = case.path("request.json");
    let file = file.to_str().expect("a UTF-8 path");
    let later = case
        .start("request-later", &["request", file])
        .wait(until)
        .await;

    let told = told_by(&case, "request-later");
    assert_eq!(later.code(), Some(3), "the later request said {told:?}");
    let refused = format!(
        "{}: a file stands at the result's path, and the runtime replaces no result",
        path.display()
    );
    assert!(told.contains(&refused), "{told}");
    let added = format!(
        "; the update of this id ended with no result of its own: the entry at {} reads as no \
         result: it holds more than 65536 bytes",
        path.display()
    );
    assert!(told.contains(&added), "{told}");
    assert_eq!(fs::read_to_string(&path).expect("read the entry"), past);
}

/// A making behind its update's end: once an entry stands at an update's result path, no
/// application of it starts its command. `runs` beside the result takes no name from ahead of the
/// request on, so the application's one attempt makes its files again each second and starts no
/// applier; the request's deadline, 8 seconds, closes the update, whose close's install is refused
/// as well, with `failed` at `application` and the effect `unread`, and `request` ends at status 1.
/// In that moment `runs` takes names again. No applier starts then or in the three seconds behind
/// it, and the target is unchanged. The owner answers half a second behind the request's start, so
/// that the application's makings fall some half second off the reply, and the first of them that
/// finds `runs` open has an engine's word from ahead of the update's end. Rejects a riding-out that
/// asks the engine's word alone, which starts the applier behind a result that states `failed`.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_runs_directory_that_opens_as_request_ends_starts_no_applier_behind_the_updates_end() {
    let id = "opened-at-the-end";
    let case = counting(id, 4, 8).await;
    let runs = case.path("runs");
    fs::create_dir(&runs).expect("make the runs directory");
    let closed = Mode::set(runs.clone(), 0o555);
    if takes_a_name(&runs) {
        eprintln!("runs takes a name under mode 555 here: case passed over");
        return;
    }
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline + REPLY_MARGIN;
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    tokio::time::sleep_until((started + Duration::from_millis(500)).into()).await;
    assert!(case.answer(id, "ada", until).await.success());
    let status = request.wait(until).await;
    closed.to(0o755);

    let told = told_by(&case, "request");
    assert_eq!(status.code(), Some(1), "request said {told:?}");
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Completed);
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Failed(Stage::Application));
    assert_eq!(result.effect, Some(Effect::Unread), "{told}");
    assert_eq!(said(&case, "applications.log"), "", "ahead of the end");
    // Three makings' time behind the update's end: the attempt's allowance stands 45 seconds on.
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(
        said(&case, "applications.log"),
        "",
        "an applier started behind the update's end, and the target reads {:?}",
        case.dashboard()
    );
    assert_eq!(case.dashboard(), DASHBOARD);
}

/// Starts `request` of the case's file as the process `name` in a further namespace, with no
/// worker there yet, and returns both once the server took its start.
async fn request_beside(case: &Case, id: &str, name: &str, until: Instant) -> (Process, String) {
    let namespace = support::namespace(&format!("{id}-{name}"));
    support::client(&namespace).await;
    let file = case.path("request.json");
    let args = ["request", file.to_str().expect("a UTF-8 path")];
    let head = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));
    let process = Process::start(head, name, case.dir.path(), &namespace, &args);
    while !case.log(name).contains(" started; ") {
        assert!(Instant::now() < until, "the start of {name} was not taken");
        tokio::time::sleep(POLL).await;
    }
    (process, namespace)
}

/// Starts a worker of the further `namespace` in the case's directory.
fn worker_beside(case: &Case, namespace: &str) -> Process {
    let head = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));
    let args = [
        "worker",
        "--apply",
        "sh apply.sh",
        "--verify",
        "sh verify.sh",
    ];
    Process::start(head, "worker-beside", case.dir.path(), namespace, &args)
}

/// Serves and answers the case's own request, whose reply has let the path's hold go at its end.
async fn completes_first(case: &mut Case, id: &str, request: &mut Process, until: Instant) {
    case.start_worker();
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    let status = request.wait(until).await;
    assert!(status.success(), "the first request ended with {status}");
}

/// A worker killed on the update's last task, behind the reply (issue 219). No answer comes, so
/// the update fails at `assignment` at its deadline of 3 seconds. `strace` holds the first worker's
/// reply for 7 seconds behind its result's publication; a second comes to poll and is held by
/// SIGSTOP; the first takes SIGTERM, so it ends its polls and then its reply, and the second is
/// killed over the last task. A third serves from there on, and the task's timeout of 10 seconds
/// passes the end of `request`'s wait of 15. Rejects a `request` that ends at status 3 beside its
/// own published result.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_killed_on_the_last_task_leaves_request_its_results_status() {
    let id = "killed-on-the-last-task";
    let mut case = Case::without_worker(Some(&request(id, 1, 3)), None).await;
    case.start_held("/^unlink", Some(&case.path("holds/result.json")), "7s");
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline + REPLY_MARGIN;
    case.wait_for("result.json", until).await;
    let first = case.worker.take().expect("the first worker");
    let worker = super::power::worker(&first);
    case.start_worker();
    // A made delay behind the second worker's line, which it writes ahead of its first poll.
    case.worker_log(2, until).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    let second = case.worker.take().expect("the second worker");
    second.signal(Signal::STOP);
    super::power::end(first, worker).await;
    let handed = |events: &[HistoryEvent]| {
        count(events, EventType::WorkflowTaskStarted)
            > count(events, EventType::WorkflowTaskCompleted)
    };
    while !handed(&history(&case, id).await) {
        assert!(Instant::now() < until, "the last task was not handed out");
        tokio::time::sleep(POLL).await;
    }
    drop(second);
    case.start_worker();
    let status = request.wait(until + Duration::from_secs(2)).await;
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Running);

    let told = told_by(&case, "request");
    assert_eq!(status.code(), Some(1), "request said {told:?}");
    assert_eq!(case.result(id).outcome, Outcome::Failed(Stage::Assignment));
    let line = format!(
        "{id}: ended: failed at assignment; read the result {}\n",
        case.path("result.json").display()
    );
    assert_eq!(case.out("request"), format!("request {line}"));
    let unclosed = format!(
        "\nfactory-runtime: request {id}: ended: the engine had not closed the update inside the \
         wait of 15 seconds; its reply has completed there, so the status is its result's, and \
         `factory-runtime record --request {id} --out <file>` shows how it stands\n"
    );
    assert!(told.ends_with(&unclosed), "{told}");
    let closed = case.closed(id, until + Duration::from_secs(10)).await;
    assert_eq!(closed, WorkflowExecutionStatus::Completed);
    let events = history(&case, id).await;
    assert_eq!(count(&events, EventType::WorkflowTaskTimedOut), 1);
}

/// Two `request`s of one file in two namespaces, so two updates of one `id` and one path (issue
/// 219): the first completes, and `holds`, closed behind it, takes no name, so the second's reply
/// is still tried when its wait ends beside the first's result. The second ends at status 3 and
/// does not take that result as its run's. Rejects a line or a status that takes it.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_result_of_another_namespaces_update_is_not_taken_at_the_waits_end() {
    let id = "two-namespaces";
    let mut case = Case::without_worker(Some(&request(id, 6, 8)), None).await;
    let (_, deadline) = case.deadlines();
    let until = Instant::now() + deadline + REPLY_MARGIN;
    let (mut beside, namespace) = request_beside(&case, id, "beside", until).await;
    let (mut request, ..) = case.request();
    completes_first(&mut case, id, &mut request, until).await;
    let holds = case.path("holds");
    let _closed = Mode::set(holds.clone(), 0o555);
    if takes_a_name(&holds) {
        eprintln!("the directory takes a name under mode 555 here: case passed over");
        return;
    }
    let _worker = worker_beside(&case, &namespace);
    let status = beside.wait(until + Duration::from_secs(2)).await;

    let told = told_by(&case, "beside");
    assert_eq!(status.code(), Some(3), "request said {told:?}");
    let tried = case.log("worker-beside");
    assert!(
        tried.contains(": reply failed at attempt "),
        "no reply was tried: {tried}"
    );
    let line = format!(
        "request {id}: started, and it may still be running: its end was not seen inside its wait \
         of 20 seconds; a result of this id stands at {}, and no completed reply of this update \
         was read at the engine, so it is not taken as this run's; `factory-runtime record \
         --request {id} --out <file>` shows how it stands\n",
        case.path("result.json").display()
    );
    assert_eq!(case.out("beside"), line);
}

/// The same pair behind an end that the engine reads as failed, seen inside the wait (issue 219):
/// beside the first's `completed` result, the second's reply, whose own reads `failed`, ends at
/// once, and a third update, which no worker takes, is terminated. Each `request` ends at status 3.
/// Rejects a `request` that ends at status 0 there, by another update's result.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn no_result_is_taken_behind_an_end_that_the_engine_reads_as_failed() {
    let id = "failed-end";
    let mut case = Case::without_worker(Some(&request(id, 20, 60)), None).await;
    let (_, deadline) = case.deadlines();
    let until = Instant::now() + deadline;
    let (mut beside, namespace) = request_beside(&case, id, "beside", until).await;
    let (mut stopped, unserved) = request_beside(&case, id, "stopped", until).await;
    let (mut request, ..) = case.request();
    completes_first(&mut case, id, &mut request, until).await;
    let _worker = worker_beside(&case, &namespace);
    let client = support::client(&unserved).await;
    let handle = client.get_workflow_handle::<TargetUpdate>(id);
    let ended = handle.terminate(WorkflowTerminateOptions::default()).await;
    ended.expect("the server ends the update");
    let statuses = [beside.wait(until).await, stopped.wait(until).await];

    let path = case.path("result.json");
    let path = path.display();
    let unequal =
        format!("its reply's attempts failed: {path}: another file stands there already and stays");
    for (name, status, how) in [
        ("beside", statuses[0], unequal.as_str()),
        ("stopped", statuses[1], "terminated"),
    ] {
        let told = told_by(&case, name);
        assert_eq!(status.code(), Some(3), "{name} said {told:?}");
        let line = format!(
            "\nfactory-runtime: request {id}: ended, and the result of this id at {path} is not \
             taken as this run's; the engine ended this update with no reply ({how}); {}",
            unreplied(id)
        );
        assert!(told.ends_with(&line), "{told}");
        assert_eq!(case.out(name), "");
    }
}
