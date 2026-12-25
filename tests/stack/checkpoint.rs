//! The resume on the stack (P6, P7 and P8 of the checkpoint's note): three duties exported at
//! the awaited answer from an installation of the case's own, which is then removed with its
//! databases, and each resumed on a second one that never saw them; a resume that no worker
//! answers, behind the request's deadline; a start that the update refuses by the engine's clock;
//! a duty's deadline that passes over the open install of a resume; a transfer sent ahead of
//! the resumed duty's first task and again behind its install; and two duties whose working
//! directory a carry damaged between the two installations, the owner's instruction cut short and
//! the hold of the result's path left empty, each refused ahead of its start; and a duty that a
//! transfer moved behind its export, refused by the cut instruction of the transfer's install.
//! Every expected value
//! comes from the checkpoint's files, the target's bytes, the version stored beside it, the
//! result as its reader reads it and the published rules.

use super::allocation::limits;
use super::export::export;
use super::installation::Installation;
use super::record::{laid, read_out};
use super::refusal::actions;
use super::stopped_holder::{counted, counts};
use super::transfer::{owned, versions, AHEAD};
use super::*;
use factory_runtime::update::record::{transition, Event, Laying, Record, Summary};
use factory_runtime::update::{applier_instruction, install_instruction, rfc3339};
use factory_runtime::workflow::{self, ALLOCATION_ID};
use serde_json::Value;
use temporalio_client::errors::WorkflowStartError;

/// One duty of the first case: its case, its request's start and acceptance, the moment of its
/// deadline, and the record of its checkpoint at `set`.
pub(super) struct Duty {
    pub(super) case: Case,
    id: &'static str,
    pub(super) accepted: SystemTime,
    pub(super) until: Instant,
    set: Value,
}

/// Runs the duty `id` on the case's server until the owner's answer is awaited, exports it to
/// `set`, and stops its worker and its `request`.
pub(super) async fn exported(mut case: Case, id: &'static str) -> Duty {
    case.start_worker();
    let (_, deadline) = case.deadlines();
    let (_request, started, _) = case.request();
    let until = started + deadline;
    let accepted = case.accepted(id, until).await;
    read_out(&case, id, |out| laid(out, "ada"), until).await;
    let (status, printed) = export(&case, id, "set", until).await;
    assert!(status.success(), "export ended with {status}: {printed}");
    case.worker = None;
    let set = fs::read(case.path("set/record.json")).expect("read the set's record");
    Duty {
        case,
        id,
        accepted,
        until,
        set: serde_json::from_slice(&set).expect("the record is JSON"),
    }
}

impl Case {
    /// Runs `resume` on `set`, and returns its status with its standard output and its standard
    /// error.
    async fn resume(&self, name: &str, until: Instant) -> (Option<i32>, String, String) {
        let args = ["resume", "--from", "set"];
        let status = self.start(name, &args).wait(until).await;
        (status.code(), self.out(name), self.log(name))
    }

    /// Runs the shipped applier on `instruction` in the case's directory, as an applier of the
    /// installation that was left runs it, and returns its status.
    fn apply(&self, instruction: &str) -> Option<i32> {
        self.dir.write("by-hand.md", instruction);
        let mut applier = Command::new("sh");
        applier.args(["apply.sh", "by-hand.md", "by-hand-evidence.md"]);
        let status = applier.current_dir(self.dir.path()).status();
        status.expect("run the applier").code()
    }

    fn read_request(&self) -> Request {
        Request::read(&self.path("request.json")).expect("the request reads")
    }

    /// Waits until the owner's instruction states version 2.
    async fn laid_anew(&self, id: &str, until: Instant) {
        while !(self.instruction(id, "ada", until).await).contains("\n- authority: 2\n") {
            assert!(
                Instant::now() < until,
                "no instruction under version 2 in time"
            );
            tokio::time::sleep(POLL).await;
        }
    }
}

/// The shipped applier, whose install under version 2 waits for the file `go`, 30 seconds at most.
const HELD_INSTALL: &str = "#!/bin/sh
i=0
while grep -q '^- authority: 2$' \"$1\" && [ ! -e go ] && [ $i -lt 600 ]; do sleep 0.05; i=$((i + 1)); done
exec sh apply.sh \"$@\"
";

/// The tells that the case's allocation has taken, in the order of its history: each one's duty,
/// number, authority version and state.
async fn taken(case: &Case) -> Vec<(String, u64, u64, String)> {
    let events = case.history(ALLOCATION_ID).await;
    let tells = events.iter().filter_map(|event| match &event.attributes {
        Some(Attributes::WorkflowExecutionSignaledEventAttributes(sent))
            if sent.signal_name == "tell" =>
        {
            let data = &sent.input.as_ref()?.payloads.first()?.data;
            let told: Summary = serde_json::from_slice(data).expect("a summary");
            Some((
                told.request,
                told.number,
                told.authority_version,
                told.state,
            ))
        }
        _ => None,
    });
    tells.collect()
}

/// The record's fields and entries that a resumed duty keeps from its checkpoint.
#[track_caller]
fn keeps(set: &Value, out: &Value) {
    for field in ["request", "accepted_at", "successor"] {
        assert_eq!(out[field], set[field], "{field}");
    }
    for field in ["versions", "instructions"] {
        let kept = set[field].as_array().expect("entries").as_slice();
        let entries = out[field].as_array().expect("entries");
        assert_eq!(&entries[..kept.len()], kept, "{field}");
    }
}

/// Three duties leave one installation for another. `moved`: the resume's read states the change
/// absent, the owner's instruction stands anew under version 2, the shipped applier under the
/// checkpoint's version is refused with the dashboard left as it was, and the owner's answer
/// under version 2 completes the update inside the first acceptance's deadline with the change
/// once; a second resume finds the result. `behind`: the shipped applier makes the change behind
/// the export, the resume's read finds it, the update stands at the assignment, and the owner's
/// answer under version 2 completes it with the change once; a second resume meanwhile is refused
/// by the first one's install and the instruction laid behind it. `stale`: the target stores version 3 ahead of the resume, which ends at status 1 with
/// a closed record, no result and no instruction anew. Its request holds `tell`, and an allocation
/// stands on the second installation: while the install is open, that allocation has taken the
/// duty's tell number 1 at version 2 and counts the duty under its holder; behind the refusal it
/// has taken the closing tell, number 2, and counts no duty, long ahead of the request's deadline.
/// Rejects a closing tell sent in the task that ends the duty, which the engine drops, tells
/// numbered on from those of the installation that was left, a resume that keeps the version,
/// one that counts the deadlines from its own start, in the record's acceptance or in its timers
/// alone, one that applies with no read, one that
/// names a holder who never answered, and a stale one that writes a result.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn three_duties_move_between_two_installations() {
    let _turn = super::installation::turn().await;
    let mut cases = Vec::new();
    for id in ["moved", "behind"] {
        cases.push((
            Case::without_worker(Some(&request(id, 60, 120)), None).await,
            id,
        ));
    }
    let telling = request("stale", 60, 120).replacen('{', "{\"tell\": \"allocation\", ", 1);
    cases.push((
        Case::without_worker(Some(&telling), Some(HELD_INSTALL)).await,
        "stale",
    ));
    let left = Installation::start().await;
    let mut duties = Vec::new();
    for (mut case, id) in cases {
        case.move_to(&left.address).await;
        duties.push(exported(case, id).await);
    }
    let [moved, behind, stale] = &mut duties[..] else {
        panic!("three duties");
    };
    let change = applier_instruction(&behind.case.read_request(), 1);
    assert_eq!(behind.case.apply(&change), Some(0));
    drop(left);
    let raise = install_instruction(&stale.case.read_request(), 3);
    assert_eq!(stale.case.apply(&raise), Some(0));

    let fresh = Installation::start().await;
    for duty in [&mut *moved, &mut *behind, &mut *stale] {
        duty.case.move_to(&fresh.address).await;
        duty.case.start_worker();
    }

    let Duty { case, id, .. } = &*moved;
    let (status, printed, said) = case.resume("resume", moved.until).await;
    assert_eq!((status, said.as_str()), (Some(0), ""));
    let at = rfc3339(case.accepted(id, moved.until).await);
    let line = format!("request {id}: resumed at {at}; version 2 is installed\n");
    assert_eq!(printed, line);
    case.laid_anew(id, moved.until).await;
    let late = applier_instruction(&case.read_request(), 1);
    assert_eq!(case.apply(&late), Some(3), "the checkpoint's version");
    assert_eq!(case.dashboard(), DASHBOARD);
    assert_eq!(case.stored(id).as_deref(), Some("2\n"));
    case.answer_as(id, "ada", 2, moved.until).await;
    let status = case.closed(id, moved.until).await;
    assert_eq!(status, WorkflowExecutionStatus::Completed);
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("ada"));
    assert_eq!(
        case.dashboard(),
        format!("{DASHBOARD}{}\n", super::line(id))
    );
    let (_, deadline) = case.deadlines();
    assert!(case.written() < moved.accepted + deadline);
    let out = read_out(case, id, |out| out["state"] == "closed", moved.until).await;
    keeps(&moved.set, &out);
    let raised = &out["versions"][1];
    assert_eq!(
        (&raised["holder"], &raised["cause"]),
        (&"ada".into(), &"resume".into())
    );
    let course = [
        ("apply", 1, "unknown"),
        ("install", 2, "completed"),
        ("verify", 2, "failed"),
        ("apply", 2, "completed"),
        ("verify", 2, "completed"),
    ];
    assert_eq!(actions(&out), course);
    let (status, printed, said) = case.resume("again", moved.until).await;
    let stands = case.path("result.json").display().to_string();
    let line = format!(
        "factory-runtime: {stands}: an entry stands at the result's path, and the checkpoint \
         holds no result\n"
    );
    assert_eq!((status, printed.as_str(), said), (Some(1), "", line));

    let Duty { case, id, .. } = &*behind;
    let (status, _, said) = case.resume("resume", behind.until).await;
    assert_eq!((status, said.as_str()), (Some(0), ""));
    case.laid_anew(id, behind.until).await;
    let settled = |out: &Value| {
        let instructions = out["instructions"].as_array().map_or(0, Vec::len);
        instructions == 2
    };
    let out = read_out(case, id, settled, behind.until).await;
    let read = &out["actions"][2];
    assert_eq!(
        (&read["kind"], &read["found"]),
        (&"verify".into(), &"present".into())
    );
    assert_eq!(out["state"], "held");
    // The deadlines' timers stand at the checkpoint's own due moments, beside the awaited answer.
    assert_eq!(out["open"], behind.set["open"]);
    assert_eq!(actions(&out).len(), 3, "an action behind the read: {out}");
    assert!(!case.path("result.json").exists());
    let (status, printed, said) = case.resume("again", behind.until).await;
    assert_eq!((status, printed.as_str()), (Some(1), ""));
    let files = [
        (
            format!("assignments/ada/{id}.md"),
            " 2, for the holder ada,",
        ),
        (format!("runs/{id}/install/attempt-1/instruction.md"), " 2,"),
    ];
    assert_eq!(said.lines().count(), files.len(), "{said}");
    for (line, (file, states)) in said.lines().zip(files) {
        let file = case.path(&file).display().to_string();
        let start = format!("factory-runtime: {file}: it states authority version{states} above");
        assert!(line.starts_with(&start), "{said}");
    }
    case.answer_as(id, "ada", 2, behind.until).await;
    case.closed(id, behind.until).await;
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("ada"));
    assert_eq!(
        case.dashboard(),
        format!("{DASHBOARD}{}\n", super::line(id))
    );
    keeps(
        &behind.set,
        &read_out(case, id, |_| true, behind.until).await,
    );

    let Duty { case, id, .. } = &*stale;
    case.dir.write("limits.json", &limits("first", (2, 4, 60)));
    let (status, said) = case
        .allocated("allocate", "limits.json", 0, stale.until)
        .await;
    assert_eq!(status, 0, "{said}");
    let mut resume = case.start("resume", &["resume", "--from", "set"]);
    case.accepted(id, stale.until).await;
    case.told(id, stale.until, |_| true).await;
    let first = (id.to_string(), 1, 2, "moving".to_owned());
    let out = case.read_out("moving", stale.until).await;
    assert_eq!(counted(&out), counts(&[("ada", "active", 1)]));
    assert_eq!(taken(case).await, std::slice::from_ref(&first));
    case.dir.write("go", "");
    let status = resume.wait(stale.until).await.code();
    let (printed, said) = (case.out("resume"), case.log("resume"));
    let line = format!(
        "factory-runtime: request {id}: the target refused version 2, which the resume raised; \
         the record holds no result, and none follows from this installation\n"
    );
    assert_eq!((status, printed.as_str(), said), (Some(1), "", line));
    case.closed(id, stale.until).await;
    let out = case.read_out("ended", stale.until).await;
    let out: Value = serde_json::from_str(&out).expect("the read-out is one JSON object");
    assert_eq!(out["actual"], Value::Null, "the duty counts behind its end");
    let last = (id.to_string(), 2, 2, "closed".to_owned());
    assert_eq!(taken(case).await, [first, last]);
    let out = read_out(case, id, |_| true, stale.until).await;
    assert_eq!(
        (&out["state"], &out["result"]),
        (&"closed".into(), &Value::Null)
    );
    let course = [("apply", 1, "unknown"), ("install", 2, "refused")];
    assert_eq!(actions(&out), course);
    assert!(!case.path("result.json").exists());
    assert_eq!(case.stored(id).as_deref(), Some("3\n"));
    assert_eq!(case.dashboard(), DASHBOARD);
    let laid = case.instruction(id, "ada", stale.until).await;
    assert!(laid.contains("\n- authority: 1\n"), "{laid}");
}

/// A resume on a namespace with no worker ends at status 3 at its call timeout, which the usage
/// states as 15 seconds, and says that `record` settles it; a second resume, with nothing of the
/// first in the duty's trees yet, finds the id held, and names the result's path of the request
/// that the first resume's record carries. The request's deadline has passed by
/// then, so the worker that starts behind it closes the duty: the record takes version 2 with no
/// holder, installs it and reads, and the result fails at the assignment in no name, with no
/// deadline armed anew. Rejects a wait past the timeout, one that reads as a refusal, a late
/// duty that awaits an answer, and a second resume that names the path under a condition, as for
/// an update whose start the server does not show. The export's case runs it beside its own wait
/// of 15 seconds, so the two take one place among the stack cases and not two.
pub(super) async fn a_resume_with_no_worker_ends_at_3_and_record_settles_a_late_duty() {
    let id = "late-resume";
    let case = Case::without_worker(Some(&request(id, 12, 14)), None).await;
    let mut late = exported(case, id).await;
    late.case.namespace = support::namespace("late-resume-fresh");
    late.case.move_to(&address()).await;
    let until = Instant::now() + Duration::from_secs(40);
    let (status, printed, said) = late.case.resume("resume", until).await;
    let line = format!(
        "factory-runtime: request {id}: no outcome in 15s; record settles it once a worker \
         answers\n"
    );
    assert_eq!((status, printed.as_str(), said), (Some(3), "", line));
    let (status, printed, said) = late.case.resume("again", until).await;
    let held = format!(
        "factory-runtime: request {id} did not start: the namespace {} holds an open update of \
         this id, and an id serves one update; its result will stand at {}, the result's path \
         that its own request named\n",
        late.case.namespace,
        late.case.path("result.json").display()
    );
    assert_eq!((status, printed.as_str(), said), (Some(1), "", held));
    late.case.start_worker();
    let closed = |out: &Value| out["result"].is_object();
    let out = read_out(&late.case, id, closed, until).await;
    keeps(&late.set, &out);
    let close = &out["versions"][1];
    assert_eq!(
        (&close["cause"], &close["holder"]),
        (&"close".into(), &Value::Null)
    );
    let course = [
        ("apply", 1, "unknown"),
        ("install", 2, "completed"),
        ("verify", 2, "failed"),
    ];
    assert_eq!(actions(&out), course);
    let result = late.case.result(id);
    assert_eq!(result.outcome, Outcome::Failed(Stage::Assignment));
    assert_eq!((result.answered_by, result.effect), (None, None));
}

/// The refusal of its start that the update behind `handle` gives, awaited for 30 seconds: a start
/// that the update takes, or one that leaves `resume`'s wait with nothing to read, fails the case
/// and does not hold it.
async fn refused_start(handle: &workflow::Started) -> String {
    let wait = workflow::raised(handle, 2, POLL);
    match tokio::time::timeout(Duration::from_secs(30), wait).await {
        Ok(Err(refused)) => refused,
        other => panic!("the update did not refuse its start: {other:?}"),
    }
}

/// A record whose last moment stands an hour ahead of the engine's clock fails the workflow it
/// starts, with both moments named, no activity scheduled and nothing laid, and the failed start
/// spends the id: a second start from the record is refused as an id that ran. The same record
/// under another id than its request's fails by the field `id`, with no activity either. Rejects a
/// start that the engine's clock does not bound, whose raise would read out as a record that no
/// reader takes in, a start from a record that allows an id that ran before, and one that takes a
/// record under any id.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_start_ahead_of_the_sets_last_moment_fails_the_update() {
    let id = "early-start";
    let case = Case::new(Some(&request(id, 20, 60)), None).await;
    let until = Instant::now() + Duration::from_secs(30);
    let accepted = SystemTime::now() + Duration::from_secs(3600);
    let laid = Event::Laid {
        name: "ada".to_owned(),
        version: 1,
        ended: Laying::Laid,
    };
    let record = Record::accept(case.read_request(), accepted).expect("the acceptance reads");
    let record = transition(record, &laid, accepted);
    let handle = workflow::resume(&case.client, &record)
        .await
        .expect("the server takes the update");
    let line = format!(
        "the update refused its start: the moment {} is ahead of {}, the last moment it shows \
         reached",
        rfc3339(case.accepted(id, until).await),
        rfc3339(accepted)
    );
    assert_eq!(refused_start(&handle).await, line);
    let status = case.closed(id, until).await;
    assert_eq!(status, WorkflowExecutionStatus::Failed);
    let again = workflow::resume(&case.client, &record).await.err();
    let ran = matches!(again, Some(WorkflowStartError::AlreadyStarted { .. }));
    assert!(ran, "a second start of the id: {again:?}");

    let other = "early-start-under-another-id";
    let options = WorkflowStartOptions::new(TASK_QUEUE, other).build();
    let input = workflow::record_input(&record.read_out());
    let started = case
        .client
        .start_workflow(TargetUpdate::run, input, options);
    let handle = started.await.expect("the server takes the update");
    let line = "the update refused its start: field `id`: expected the id the update was started \
        under";
    assert_eq!(refused_start(&handle).await, line);
    let status = case.closed(other, until).await;
    assert_eq!(status, WorkflowExecutionStatus::Failed);
    for id in [id, other] {
        let scheduled = (case.history(id).await.iter())
            .filter(|event| event.event_type() == EventType::ActivityTaskScheduled)
            .count();
        assert_eq!(scheduled, 0, "{id}");
    }
    assert!(!case.path("assignments").exists() && !case.path("runs").exists());
}

/// The shipped applier, whose install under version 2 waits 7 seconds ahead of its store.
pub(super) const SLOW_INSTALL: &str = "#!/bin/sh
! grep -q '^- authority: 2$' \"$1\" || sleep 7
exec sh apply.sh \"$@\"
";

/// The driver's part of a deadline that waits for a resume's install: the duty's deadline, 4
/// seconds behind the acceptance, passes over the open install of version 2, which stays open for
/// 3 seconds more. The task that reads the install's return hands the duty to the successor under
/// version 3, the end that
/// `the_duty_deadlines_handoff_waits_for_the_return_of_an_install_behind_the_resume` names for
/// the record. Six tasks bring the duty to the successor's instruction, the first and one for
/// each end: the timer's, the two installs', the read's and the laying's; one more is left to
/// the engine. Rejects a driver that arms a timer anew for the held deadline, which the engine
/// fires once a second, and one whose wait ends on it again and again.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_resumes_install_outlasts_the_duty_deadline_and_the_driver_does_not_spin() {
    let id = "held-deadline";
    let case = Case::without_worker(Some(&request(id, 4, 60)), Some(SLOW_INSTALL)).await;
    let duty = exported(case, id).await;
    let (mut case, until) = (duty.case, duty.until);
    case.namespace = support::namespace("held-deadline-fresh");
    case.move_to(&address()).await;
    case.start_worker();
    let (status, _, said) = case.resume("resume", until).await;
    assert_eq!((status, said.as_str()), (Some(0), ""));
    let out = read_out(&case, id, |out| laid(out, "lin"), until).await;
    let (raised, handed) = (&out["versions"][1], &out["versions"][2]);
    let due = Value::from(rfc3339(duty.accepted + Duration::from_secs(4)));
    assert!(raised["at"].as_str() < due.as_str(), "{out}");
    assert!(due.as_str() < raised["installed_at"].as_str(), "{out}");
    assert_eq!(handed["at"], raised["installed_at"]);
    let raises = [&raised["cause"], &handed["cause"], &handed["holder"]];
    assert_eq!(raises, ["resume", "deadline", "lin"]);
    let former = fs::read_to_string(case.path(&format!("assignments/ada/{id}.md")));
    let former = former.expect("the former holder's file");
    assert!(former.contains("\n- moved to version: 3\n"), "{former}");
    let course = [
        ("apply", 1, "unknown"),
        ("install", 2, "completed"),
        ("install", 3, "completed"),
        ("verify", 3, "failed"),
    ];
    assert_eq!(actions(&out), course);
    let history = super::driver::history(&case, id).await;
    let tasks = super::driver::count(&history, EventType::WorkflowTaskCompleted);
    eprintln!("{tasks} workflow tasks");
    assert!(tasks <= 7, "{tasks} workflow tasks");
}

/// A transfer that waits for the resumed duty's first task is rejected ahead of its acceptance,
/// so the same command, which sends the same update id, is taken once the resume's install has
/// returned. Rejects a door that lets the transfer through to a handler that refuses it by
/// value: the server then answers the second command with the first one's refusal.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_transfer_that_a_resumes_first_task_rejects_is_taken_when_it_is_sent_again() {
    let id = "resumed-transfer";
    let case = Case::without_worker(Some(&request(id, 60, 120)), None).await;
    let duty = exported(case, id).await;
    let (mut case, until) = (duty.case, duty.until);
    case.namespace = support::namespace("resumed-transfer-fresh");
    case.move_to(&address()).await;
    let mut resume = case.start("resume", &["resume", "--from", "set"]);
    case.accepted(id, until).await;
    let mut early = case.transfer(id, "kai", 2);
    tokio::time::sleep(AHEAD).await;
    case.start_worker();
    assert_eq!(early.wait(until).await.code(), Some(1));
    let first = case.said("kai");
    assert!(resume.wait(until).await.success());
    let again = case.transfer(id, "kai", 2).wait(until).await;
    assert!(again.success(), "{}", case.said("kai"));
    let line = format!(
        "factory-runtime: request {id}: early: the duty resumes from version 1 and takes no \
         transfer until its install returns; the same command again once that install has \
         returned\n"
    );
    assert_eq!(first, line);
    let out = read_out(&case, id, |out| laid(out, "kai"), until).await;
    let taken = [
        (1, "ada", "accepted"),
        (2, "ada", "resume"),
        (3, "kai", "transfer"),
    ];
    assert_eq!(versions(&out), owned(&taken));
}

/// What stands behind the `resume` of a duty whose working directory a carry damaged, by the
/// commands and the files alone: the resume's status and its two streams, how the update of the
/// id ended on the second installation, `none` where it holds none, the result file's text, and
/// the version that the target stores.
#[derive(Debug)]
#[allow(dead_code)] // read by the failure's line alone
struct Carried {
    status: Option<i32>,
    printed: String,
    said: String,
    update: String,
    result: Option<String>,
    stored: Option<String>,
}

/// Exports the duty `id` at the owner's awaited answer on one installation, removes that
/// installation, lets `damage` change one file of the duty's working directory as a carry
/// between two hosts that was cut short leaves it, and resumes the set on a second installation
/// with a worker; `damage` returns that file. The case holds the resume to a refusal by that
/// file: status 1 with one line that names it and nothing on the output, no update of the id on
/// the second installation, no result, and no version stored at the target, as at the export: the
/// first version has no install.
async fn resumed_over(id: &'static str, damage: impl FnOnce(&Case) -> PathBuf) {
    let _turn = super::installation::turn().await;
    let mut case = Case::without_worker(Some(&request(id, 60, 120)), None).await;
    let left = Installation::start().await;
    case.move_to(&left.address).await;
    let mut duty = exported(case, id).await;
    assert_eq!(
        duty.case.stored(id),
        None,
        "an install ran ahead of the export"
    );
    drop(left);
    let file = damage(&duty.case);
    let fresh = Installation::start().await;
    duty.case.move_to(&fresh.address).await;
    duty.case.start_worker();
    let Duty { case, until, .. } = &duty;
    let (status, printed, said) = case.resume("resume", *until).await;
    let handle = case.client.get_workflow_handle::<TargetUpdate>(id);
    let update = loop {
        match handle.describe(WorkflowDescribeOptions::default()).await {
            Err(_) => break "none".to_owned(),
            Ok(described) if described.status() != WorkflowExecutionStatus::Running => {
                break format!("{:?}", described.status());
            }
            Ok(_) if Instant::now() >= *until => break "open at the request's deadline".into(),
            Ok(_) => tokio::time::sleep(POLL).await,
        }
    };
    let carried = Carried {
        status,
        update,
        result: fs::read_to_string(case.path("result.json")).ok(),
        stored: case.stored(id),
        printed,
        said,
    };
    let named = format!("factory-runtime: {}: ", file.display());
    let refused = carried.status == Some(1)
        && carried.printed.is_empty()
        && carried.said.starts_with(&named)
        && carried.said.lines().count() == 1;
    let untouched =
        carried.update == "none" && carried.result.is_none() && carried.stored.is_none();
    assert!(refused && untouched, "{}: {carried:?}", file.display());
}

/// A duty whose owner's instruction the carry cut to half its length: the set, carried whole,
/// holds the instruction's copy under its digest, and `resume` refuses by the file at the
/// instruction's path, with nothing started and the id free. Rejects a resume that starts the
/// update over that file: it ends at status 0 with `version 2 is installed`, the laying behind
/// its read fails for good over the file, and the update ends `failed` at `assignment` with the
/// target at version 2 and the holder never asked.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_resume_refuses_a_duty_whose_instruction_the_carry_cut_short() {
    resumed_over("cut", |case| {
        let file = case.path("assignments/ada/cut.md");
        let whole = fs::read(&file).expect("the owner's instruction stands");
        fs::write(&file, &whole[..whole.len() / 2]).expect("cut the instruction");
        file
    })
    .await;
}

/// The same duty with the hold of its result's path left empty by the carry, as a copy that
/// made the name and wrote no byte leaves it. Rejects a resume that does not look at the hold:
/// it ends at status 0 with `version 2 is installed`, the laying and the reply each end at once
/// over the hold, and the engine ends the update with no result and no reply.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_resume_refuses_a_duty_whose_hold_the_carry_left_empty() {
    resumed_over("unheld", |case| {
        let file = case.path("holds/result.json");
        assert_eq!(fs::read(&file).expect("the hold stands"), b"unheld\n");
        fs::write(&file, "").expect("empty the hold");
        file
    })
    .await;
}

/// A duty that a transfer moved behind its export, in the window that stays open between the
/// export and the stop of the workers: the first installation gave it to `kai` under version 2,
/// and that version's install was open when the worker was stopped, so its instruction was the
/// one file to state the version. The carry cut that file to half its length. `resume` refuses by
/// the file, with nothing started. Rejects a resume that reads the version from whatever bytes
/// stand: it takes the set, raises a version 2 of its own under the owner, which the target
/// admits, and lays the owner's instruction anew, so the duty that the first installation gave
/// to `kai` is the owner's again, under the number of the transfer's own version.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_resume_refuses_a_duty_whose_transfers_instruction_the_carry_cut_short() {
    let _turn = super::installation::turn().await;
    let id = "moved-on";
    let held = Some(HELD_INSTALL);
    let mut case = Case::without_worker(Some(&request(id, 60, 120)), held).await;
    let left = Installation::start().await;
    case.move_to(&left.address).await;
    let mut duty = exported(case, id).await;
    let until = duty.until;
    duty.case.start_worker();
    let _transfer = duty.case.transfer(id, "kai", 1);
    let file = format!("runs/{id}/install/attempt-1/instruction.md");
    duty.case.wait_for(&file, until).await;
    let moved = |out: &Value| out["holder"] == "kai" && out["authority_version"] == 2;
    let out = read_out(&duty.case, id, moved, until).await;
    let first = format!("{:?}", versions(&out));
    duty.case.worker = None;
    drop(left);
    let file = duty.case.path(&file);
    let whole = fs::read(&file).expect("the install's instruction stands");
    assert!(whole.ends_with(b"\n- authority: 2\n"), "the transfer's own");
    fs::write(&file, &whole[..whole.len() / 2]).expect("cut the instruction");
    assert_eq!(
        duty.case.stored(id),
        None,
        "the held install reached the target"
    );
    // The second installation's install is under version 2 as well, and is not held.
    duty.case.dir.write("go", "");
    let fresh = Installation::start().await;
    duty.case.move_to(&fresh.address).await;
    duty.case.start_worker();
    let case = &duty.case;
    let (status, printed, said) = case.resume("resume", until).await;
    let handle = case.client.get_workflow_handle::<TargetUpdate>(id);
    let started = handle.describe(WorkflowDescribeOptions::default()).await;
    let second = match started {
        Err(_) => "none".to_owned(),
        Ok(_) => {
            let laid = |out: &Value| out["instructions"].as_array().map_or(0, Vec::len) == 2;
            let out = read_out(case, id, laid, until).await;
            format!("{:?}, the holder {}", versions(&out), out["holder"])
        }
    };
    let named = format!("factory-runtime: {}: ", file.display());
    let refused = status == Some(1) && printed.is_empty() && said.starts_with(&named);
    let untouched = second == "none" && case.stored(id).is_none();
    assert!(
        refused && said.lines().count() == 1 && untouched,
        "the first installation's versions: {first}; resume ended at {status:?} with {printed:?} \
         and {said:?}; the second installation's versions: {second}; the target stores {:?}",
        case.stored(id)
    );
}
