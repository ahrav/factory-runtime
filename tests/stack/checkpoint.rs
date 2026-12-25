//! The resume on the stack (P6, P7 and P8 of the checkpoint's note): four duties exported at
//! an awaited answer from an installation of the case's own, which is then removed with its
//! databases, one of them with its working directory as well, and each resumed on a second one that
//! never saw them; a resume that no worker
//! answers, behind the request's deadline; a start that the update refuses by the engine's clock;
//! a duty's deadline that passes over the open install of a resume; and a transfer sent ahead of
//! the resumed duty's first task and again behind its install. Every expected value
//! comes from the checkpoint's files, the target's bytes, the version stored beside it, the
//! result as its reader reads it and the published rules.

use super::allocation::limits;
use super::export::export;
use super::installation::Installation;
use super::record::{laid, read_out};
use super::refusal::actions;
use super::stopped_holder::{counted, counts};
use super::transfer::{at_rest, owned, versions, AHEAD};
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
    stopped(case, id, accepted, until)
}

/// Runs the duty `id` to the pause behind a transfer over an open application, and exports it as
/// [`exported`] does: the owner answers, the applier waits ahead of its change, `transfer` moves
/// the duty to `kai`, `export` is asked until it passes, which is once the read behind the new
/// version's install stated the change absent and `kai`'s answer is awaited, and the late
/// application then goes on and is refused at the target. Its record names two instructions and the
/// evidence of that install and of that read.
async fn moved_over_an_application(mut case: Case, id: &'static str) -> Duty {
    case.start_worker();
    let (_, deadline) = case.deadlines();
    let (_request, started, _) = case.request();
    let until = started + deadline;
    let accepted = case.accepted(id, until).await;
    case.instruction(id, "ada", until).await;
    case.answer_as(id, "ada", 1, until).await;
    let late = format!("runs/{id}/apply/attempt-1");
    case.wait_for(&format!("{late}/instruction.md"), until)
        .await;
    let status = case.transfer(id, "kai", 1).wait(until).await;
    assert!(status.success(), "{status}: {}", case.said("kai"));
    while !export(&case, id, "set", until).await.0.success() {
        assert!(Instant::now() < until, "no safe pause in time");
        tokio::time::sleep(POLL).await;
    }
    case.dir.write("go", "");
    // The read behind the install failed first, over the absent change.
    case.reached(id, EventType::ActivityTaskFailed, 2, until)
        .await;
    let refused = fs::read_to_string(case.path(&format!("{late}/evidence.md")));
    let refused = refused.expect("the late application's evidence");
    assert!(
        refused.contains("\n- stated: 1\n- stored: 2\n"),
        "{refused}"
    );
    assert_eq!(case.dashboard(), DASHBOARD);
    let duty = stopped(case, id, accepted, until);
    for (at, to, version) in [(0, "ada", 1), (1, "kai", 2)] {
        let entry = &duty.set["instructions"][at];
        assert_eq!(
            (&entry["to"], &entry["outcome"]),
            (&to.into(), &"laid".into())
        );
        assert_eq!(entry["version"], version);
    }
    assert_eq!(duty.set["instructions"].as_array().map(Vec::len), Some(2));
    let named = ["install/attempt-1", "verify/attempt-1"];
    assert_eq!(evidence(&duty.set), attempts(&duty.case, id, &named));
    duty
}

/// The evidence that the actions of a read-out name, in their order.
fn evidence(out: &Value) -> Vec<PathBuf> {
    let actions = out["actions"].as_array().expect("the actions").iter();
    let named = actions.filter_map(|a| a["evidence"].as_str());
    named.map(PathBuf::from).collect()
}

/// The evidence of the attempts `named` of the request `id`, by hand.
fn attempts(case: &Case, id: &str, named: &[&str]) -> Vec<PathBuf> {
    let path = |attempt: &&str| case.path(&format!("runs/{id}/{attempt}/evidence.md"));
    named.iter().map(path).collect()
}

/// Stops the worker of the duty `id`, exported to `set`, and reads the set's record.
fn stopped(mut case: Case, id: &'static str, accepted: SystemTime, until: Instant) -> Duty {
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

/// The shipped applier, which waits for the file `go`, 30 seconds at most, where its instruction
/// holds an item that begins with `item`.
fn held(item: &str) -> String {
    format!(
        "#!/bin/sh
i=0
while grep -q '^- {item}' \"$1\" && [ ! -e go ] && [ $i -lt 600 ]; do sleep 0.05; i=$((i + 1)); done
exec sh apply.sh \"$@\"
"
    )
}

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

/// The end of the duty of [`moved_over_an_application`], resumed on another installation behind the
/// loss of its working directory: `resume` lays no file and installs version 3, `kai`'s instruction
/// stands again under it, and `kai`'s answer completes the update inside the request's first
/// deadline, with the change once in the target. The request is read from the set, since its file is
/// gone. No attempt behind the resume took a path that the set's record names, the evidence of the
/// closed record names each path once, and the result's evidence is the last verification's. The set
/// reads whole behind it all.
async fn ends_with_no_path_taken_again(duty: &Duty) {
    let Duty {
        case, id, until, ..
    } = duty;
    let (id, until) = (*id, *until);
    let (status, _, said) = case.resume("resume", until).await;
    assert_eq!((status, said.as_str()), (Some(0), ""));
    let laid = case.instruction(id, "kai", until).await;
    assert!(laid.contains("\n- authority: 3\n"), "{laid}");
    case.answer_as(id, "kai", 3, until).await;
    let status = case.closed(id, until).await;
    assert_eq!(status, WorkflowExecutionStatus::Completed);
    let line = super::line(id);
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{line}\n"));
    let set = factory_runtime::checkpoint::check(&case.path("set")).expect("the set reads whole");
    let deadline = Duration::from_secs(set.request().deadline_seconds());
    assert!(case.written() < duty.accepted + deadline);

    let out = read_out(case, id, |out| out["state"] == "closed", until).await;
    keeps(&duty.set, &out);
    for path in evidence(&duty.set) {
        assert!(!path.exists(), "{} was taken again", path.display());
    }
    let course = [
        ("apply", 1, "unknown"),
        ("install", 2, "completed"),
        ("verify", 2, "failed"),
        ("apply", 2, "unknown"),
        ("install", 3, "completed"),
        ("verify", 3, "failed"),
        ("apply", 3, "completed"),
        ("verify", 3, "completed"),
    ];
    assert_eq!(actions(&out), course);
    let named = [
        "install/attempt-1",
        "verify/attempt-1",
        "install/attempt-2",
        "verify/attempt-2",
        "apply/attempt-1",
        "verify/attempt-3",
    ];
    let named = attempts(case, id, &named);
    assert_eq!(evidence(&out), named);
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("kai"));
    assert_eq!(result.evidence.as_ref(), named.last());
}

/// Four duties leave one installation for another. `moved`: the resume's read states the change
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
/// `recovered`: its request's file, instructions and attempts are removed with the installation,
/// and it ends as [`ends_with_no_path_taken_again`] has it.
/// Rejects a closing tell sent in the task that ends the duty, which the engine drops, tells
/// numbered on from those of the installation that was left, a resume that keeps the version,
/// one that counts the deadlines from its own start, in the record's acceptance or in its timers
/// alone, one that applies with no read, one that
/// names a holder who never answered, a stale one that writes a result, and an attempt behind a
/// resume that is numbered from the disk alone, which takes an earlier entry's path.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn four_duties_move_between_two_installations() {
    let mut cases = Vec::new();
    for id in ["moved", "behind"] {
        cases.push((
            Case::without_worker(Some(&request(id, 60, 120)), None).await,
            id,
        ));
    }
    let telling = request("stale", 60, 120).replacen('{', "{\"tell\": \"allocation\", ", 1);
    cases.push((
        Case::without_worker(Some(&telling), Some(&held("authority: 2$"))).await,
        "stale",
    ));
    let (text, applier) = (request("recovered", 60, 120), held("change: "));
    let mut recovered = Case::without_worker(Some(&text), Some(&applier)).await;
    let left = Installation::start().await;
    let mut duties = Vec::new();
    for (mut case, id) in cases {
        case.move_to(&left.address).await;
        duties.push(exported(case, id).await);
    }
    recovered.move_to(&left.address).await;
    duties.push(moved_over_an_application(recovered, "recovered").await);
    let [moved, behind, stale, recovered] = &mut duties[..] else {
        panic!("four duties");
    };
    let change = applier_instruction(&behind.case.read_request(), 1);
    assert_eq!(behind.case.apply(&change), Some(0));
    drop(left);
    for tree in ["assignments", "runs"] {
        fs::remove_dir_all(recovered.case.path(tree)).expect("remove the tree");
    }
    fs::remove_file(recovered.case.path("request.json")).expect("remove the request");
    let raise = install_instruction(&stale.case.read_request(), 3);
    assert_eq!(stale.case.apply(&raise), Some(0));

    let fresh = Installation::start().await;
    for duty in [&mut *moved, &mut *behind, &mut *stale, &mut *recovered] {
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

    ends_with_no_path_taken_again(recovered).await;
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
    let input = Input::Record(record.read_out());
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
        "factory-runtime: request {id}: the duty resumes from version 1 and takes no transfer \
         until its install returns\n"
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

/// How one arm of the comparison goes on from the pause of [`moved_over_an_application`].
#[derive(Clone, Copy, PartialEq, Debug)]
enum Arm {
    /// The working directory is lost, and `resume` lays what it needs again.
    Rebuilt,
    /// The working directory is lost, and each copy of the checked set is laid at its path first.
    Restored,
    /// The installation is lost and the working directory stands.
    Standing,
    /// Nothing is lost: the duty goes on, behind one export at its pause.
    Exported,
    /// Nothing is lost and nothing is exported.
    Plain,
}

/// What one run of an arm gave.
#[derive(Default)]
struct Measured {
    /// Milliseconds from the start of the recovery, or from the pause, to the verified result, with
    /// what the case itself asks in between left out.
    verified: f64,
    /// Of these, the milliseconds of the restore or of the export.
    copying: f64,
    /// The bytes of the checkpoint: of its record and manifest, and of its copies.
    set: [u64; 2],
    /// The actions on the target behind the pause: installs, reads and applications.
    actions: [usize; 3],
    /// Whether an export passes at the resumed duty's first safe pause, with what it said else.
    exports: Option<Result<(), String>>,
}

/// Lays each copy of the set, checked by the reader's check, at the path that the record names.
fn restore(case: &Case) {
    let set = case.path("set");
    factory_runtime::checkpoint::check(&set).expect("the set reads whole");
    let manifest = fs::read(set.join("manifest.json")).expect("the manifest");
    let manifest: Value = serde_json::from_slice(&manifest).expect("JSON");
    for entry in manifest["files"].as_array().expect("the entries") {
        let path = Path::new(entry["path"].as_str().expect("a path"));
        fs::create_dir_all(path.parent().expect("a parent")).expect("its directory");
        let copy = set
            .join("files")
            .join(entry["copy"].as_str().expect("a copy"));
        fs::copy(copy, path).expect("lay the copy");
        fs::File::open(path)
            .and_then(|file| file.sync_all())
            .expect("sync the copy");
    }
}

/// The bytes of the plain files in `dir`.
fn bytes(dir: &Path) -> u64 {
    let entries = fs::read_dir(dir).expect("list the set");
    let entries = entries.map(|entry| entry.expect("an entry").metadata().expect("its look"));
    entries
        .filter(|look| look.is_file())
        .map(|look| look.len())
        .sum()
}

fn millis(from: Instant) -> f64 {
    from.elapsed().as_secs_f64() * 1000.0
}

/// Waits for the file at `path`, looking each 2 milliseconds.
async fn stands(path: &Path, until: Instant) {
    while !path.exists() {
        assert!(Instant::now() < until, "no {} in time", path.display());
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
}

/// Runs a command of the case to its end, looking each 2 milliseconds, and returns its status with
/// its standard error.
async fn quick(case: &Case, name: &str, args: &[&str], until: Instant) -> (Option<i32>, String) {
    let mut process = case.start(name, args);
    loop {
        if let Some(status) = process.child.try_wait().expect("look at the process") {
            return (status.code(), case.log(name));
        }
        assert!(Instant::now() < until, "{name} did not end in time");
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
}

/// The answer of `kai` under `version` to the written result: milliseconds.
async fn answered(case: &Case, id: &str, version: u64, until: Instant) -> f64 {
    let from = Instant::now();
    let version = version.to_string();
    let args = [
        "answer",
        "--request",
        id,
        "--as",
        "kai",
        "--authority",
        &version,
    ];
    assert_eq!(quick(case, "answer-kai", &args, until).await.0, Some(0));
    stands(&case.path("result.json"), until).await;
    millis(from)
}

/// The run of a recovered arm from the pause's set, on the installation that `case` moved to.
async fn recovers(duty: &Duty, arm: Arm) -> Measured {
    let Duty {
        case, id, until, ..
    } = duty;
    let (id, until) = (*id, *until);
    let mut measured = Measured::default();
    let from = Instant::now();
    if arm == Arm::Restored {
        restore(case);
        measured.copying = millis(from);
    }
    let args = ["resume", "--from", "set"];
    let (status, said) = quick(case, "resume", &args, until).await;
    assert_eq!((status, said.as_str()), (Some(0), ""));
    let laid = case.path(&format!("assignments/kai/{id}.md"));
    let anew = || fs::read_to_string(&laid).is_ok_and(|text| text.contains("\n- authority: 3\n"));
    while !anew() {
        assert!(
            Instant::now() < until,
            "no instruction under version 3 in time"
        );
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    measured.verified = millis(from);
    // The first safe pause: the answer is awaited and nothing else is open.
    read_out(
        case,
        id,
        |out| at_rest(out) && out["state"] == "held",
        until,
    )
    .await;
    let (status, printed) = export(case, id, "again", until).await;
    let base = case.dir.path().display().to_string();
    let passed = status.success().then_some(());
    measured.exports =
        Some(passed.ok_or_else(|| printed.replace(&base, "<dir>").trim().to_owned()));
    measured.verified += answered(case, id, 3, until).await;
    measured
}

/// The run of an uninterrupted arm to its verified end, from its pause on.
async fn goes_on(case: &mut Case, id: &'static str, arm: Arm) -> (Measured, SystemTime, Instant) {
    case.start_worker();
    let (_, deadline) = case.deadlines();
    let (_request, started, _) = case.request();
    let until = started + deadline;
    let accepted = case.accepted(id, until).await;
    case.instruction(id, "ada", until).await;
    case.answer_as(id, "ada", 1, until).await;
    case.wait_for(&format!("runs/{id}/apply/attempt-1/instruction.md"), until)
        .await;
    assert!(case.transfer(id, "kai", 1).wait(until).await.success());
    case.instruction(id, "kai", until).await;
    case.dir.write("go", "");
    case.reached(id, EventType::ActivityTaskFailed, 2, until)
        .await;
    read_out(
        case,
        id,
        |out| at_rest(out) && out["state"] == "held",
        until,
    )
    .await;
    let mut measured = Measured::default();
    let from = Instant::now();
    if arm == Arm::Exported {
        let args = ["export", "--request", id, "--to", "set"];
        let (status, said) = quick(case, "export-set", &args, until).await;
        assert_eq!((status, said.as_str()), (Some(0), ""));
        measured.copying = millis(from);
    }
    measured.verified = millis(from) + answered(case, id, 2, until).await;
    (measured, accepted, until)
}

/// What every arm is held to: the update completed inside the first deadline in the name of `kai`,
/// the change stands once, the result's evidence is the last read's own, no evidence that an entry
/// ahead of the pause names was written behind it, and the set reads whole.
async fn holds(case: &Case, id: &str, accepted: SystemTime, until: Instant, m: &mut Measured) {
    assert_eq!(
        case.closed(id, until).await,
        WorkflowExecutionStatus::Completed
    );
    let line = super::line(id);
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{line}\n"));
    assert!(case.written() < accepted + Duration::from_secs(120));
    let out = read_out(case, id, |out| out["state"] == "closed", until).await;
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("kai"));
    let named = evidence(&out);
    assert_eq!(result.evidence.as_ref(), named.last());
    let distinct: std::collections::BTreeSet<_> = named.iter().collect();
    assert_eq!(distinct.len(), named.len(), "a path taken twice: {named:?}");
    let behind = &actions(&out)[3..];
    let of = |kind| {
        behind
            .iter()
            .filter(|a| a.0 == kind && a.2 != "unknown")
            .count()
    };
    m.actions = [of("install"), of("verify"), of("apply")];
    let set = case.path("set");
    if set.exists() {
        factory_runtime::checkpoint::check(&set).expect("the set reads whole");
        m.set = [bytes(&set), bytes(&set.join("files"))];
    }
}

/// The comparison of issue 189, kept outside the tree: five runs of five courses from one pause,
/// each run on one pair of installations, the order of the courses turned by one from run to run.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn the_arms_of_a_recovery_compared() {
    const ARMS: [(Arm, &str); 5] = [
        (Arm::Rebuilt, "rebuilt"),
        (Arm::Restored, "restored"),
        (Arm::Standing, "standing"),
        (Arm::Exported, "exported"),
        (Arm::Plain, "plain"),
    ];
    const WARMED: &str = "warmed";
    let mut runs: Vec<(Arm, Measured)> = Vec::new();
    for run in 0..5 {
        let mut arms = ARMS.to_vec();
        arms.rotate_left(run);
        // The first duty that a fresh installation takes pays for its start, so one of no arm
        // goes ahead of the measured ones.
        arms.insert(0, (Arm::Standing, WARMED));
        let left = Installation::start().await;
        let mut duties = Vec::new();
        for (arm, id) in arms {
            let (text, applier) = (request(id, 60, 120), held("change: "));
            let mut case = Case::without_worker(Some(&text), Some(&applier)).await;
            case.move_to(&left.address).await;
            if matches!(arm, Arm::Exported | Arm::Plain) {
                let (mut measured, accepted, until) = goes_on(&mut case, id, arm).await;
                holds(&case, id, accepted, until, &mut measured).await;
                runs.push((arm, measured));
            } else {
                duties.push((arm, moved_over_an_application(case, id).await));
            }
        }
        drop(left);
        let fresh = Installation::start().await;
        for (arm, mut duty) in duties {
            if arm != Arm::Standing {
                for tree in ["assignments", "runs"] {
                    fs::remove_dir_all(duty.case.path(tree)).expect("remove the tree");
                }
                fs::remove_file(duty.case.path("request.json")).expect("remove the request");
            }
            duty.case.move_to(&fresh.address).await;
            duty.case.start_worker();
            let mut measured = recovers(&duty, arm).await;
            holds(
                &duty.case,
                duty.id,
                duty.accepted,
                duty.until,
                &mut measured,
            )
            .await;
            if duty.id != WARMED {
                runs.push((arm, measured));
            }
        }
    }
    let spread = |mut of: Vec<f64>| {
        of.sort_by(f64::total_cmp);
        format!(
            "{:.0} / {:.0} / {:.0}",
            of[0],
            of[of.len() / 2],
            of[of.len() - 1]
        )
    };
    println!("| arm | verified | ms to the verified end | ms of the restore or the export | bytes of record and manifest | bytes of the copies | installs, reads, applications behind the pause | export at the first safe pause |");
    for (arm, name) in ARMS {
        let of: Vec<&Measured> = runs
            .iter()
            .filter(|(a, _)| *a == arm)
            .map(|(_, m)| m)
            .collect();
        let each = |value: &dyn Fn(&Measured) -> f64| spread(of.iter().map(|m| value(m)).collect());
        let mut said: Vec<String> = (of.iter())
            .filter_map(|m| m.exports.as_ref())
            .map(|e| {
                e.as_ref()
                    .map_or_else(|refused| refused.clone(), |()| "passes".to_owned())
            })
            .collect();
        said.sort();
        said.dedup();
        let mut counts: Vec<_> = of.iter().map(|m| m.actions).collect();
        counts.sort();
        counts.dedup();
        println!(
            "| {name} | {} of 5 | {} | {} | {} | {} | {counts:?} | {said:?} |",
            of.len(),
            each(&|m| m.verified),
            each(&|m| m.copying),
            each(&|m| m.set[0] as f64),
            each(&|m| m.set[1] as f64),
        );
    }
}
