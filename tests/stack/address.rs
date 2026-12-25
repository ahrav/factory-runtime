//! The address of a request and the adapters' boundary on the stack (the parent specification's
//! D8): a request with no pair, resolved from the worker's holders file; a pair that the file
//! contradicts; an address that the file lacks; an address still unresolved at the request's
//! deadline. Each expectation comes from D8 and from what a
//! case reads in the record, the instruction files, the result, the target and the workflow's
//! history, and the names a scan looks for come from the case's own run as the client reports
//! it.

use super::driver::starts;
use super::record::read_out;
use super::transfer::{answers, owned, versions, Part};
use super::*;
use serde_json::Value;
use temporalio_common::protos::temporal::api::enums::v1::RetryState;

/// The pair of every request of the cases, as `request` writes it, which a request of its
/// address alone leaves out.
const PAIR: &str = "\"owner\": \"ada\", \"successor\": \"lin\", ";

/// The holders file of groups 3 and 4: the address of the cases' requests and another one.
const HOLDERS: &str = r#"{
  "version": 0,
  "holders": [
    { "scope": "reports", "responsibility": "weekly-board", "owner": "rue", "successor": "kai" },
    { "scope": "reports", "responsibility": "board", "owner": "noor", "successor": "sol" }
  ]
}
"#;

/// The worker's command on the shipped scripts and the holders file of the case's directory.
const WORKER: [&str; 7] = [
    "worker",
    "--apply",
    "sh apply.sh",
    "--verify",
    "sh verify.sh",
    "--holders",
    "holders.json",
];

/// Group 3, a request with no pair: the worker reads a holders file, and the request names its
/// address alone. While only a worker of workflow tasks runs, the resolution waits: the record
/// reads `unassigned` with the resolution alone open beside the request's timer, and an answer
/// in the file's holder's name is refused. Behind the resolution's return the instruction is
/// laid for the file's holder and no other under version 1, a transfer to a third name takes
/// version 2 with its instruction, and that name's answer completes the update. The request's
/// id is equal in the request, the record, both instructions and the result, and no file under
/// the case's directory, the read-outs among them, holds the case's namespace, the task queue's
/// name or the run id, save the namespace in a command's own log, which names the namespace its
/// caller set. Behind the update the case writes another holder for the address into the
/// worker's file, and a second request with no pair is still resolved to the holder the worker
/// read at its start. The resolution is tried with no count of attempts, in attempts of 5
/// seconds 1 second apart, a spacing that does not grow, to the request's due moment that the
/// record names.
/// Rejects a holder taken from a default, an answer counted while the duty
/// is unassigned, an engine name in a laid or read-out file, a worker that reads its file
/// again at a resolution, and a resolution with the engine's default spacing, a spacing that
/// doubles, or a count of attempts.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_request_with_no_pair_completes_under_the_holder_its_file_names() {
    let id = "address-alone";
    let mut case = Case::without_worker(Some(&request(id, 20, 30).replace(PAIR, "")), None).await;
    case.dir.write("holders.json", HOLDERS);
    let (_, deadline) = case.deadlines();
    let workflows = Part::start(&case.namespace, None);
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    case.accepted(id, until).await;
    case.reached(id, EventType::WorkflowTaskCompleted, 1, until)
        .await;

    let waiting = read_out(&case, id, |out| out["state"] == "unassigned", until).await;
    let kinds: Vec<&Value> = (waiting["open"].as_array().expect("what is open").iter())
        .map(|open| &open["kind"])
        .collect();
    assert_eq!(kinds, ["timer", "resolve"], "{waiting}");
    for field in ["holder", "versions", "successor", "instructions"] {
        assert!(waiting.get(field).is_none(), "{field}: {waiting}");
    }
    assert_eq!(
        case.answer_under(id, "noor", 1, until).await.code(),
        Some(1)
    );
    let refused = read_out(&case, id, |out| answers(out).len() == 1, until).await;
    assert_eq!(answers(&refused), [("noor".into(), "refused".into())]);
    assert_eq!(refused["answers"][0]["reason"], "the duty is unassigned");
    assert_eq!(refused["state"], "unassigned");
    drop(workflows);
    case.worker = Some(case.start("worker", &WORKER));

    let first = case.instruction(id, "noor", until).await;
    assert!(first.contains("- authority: 1\n"), "{first}");
    let laid = |out: &Value| out["holder"] == "noor" && out.get("instructions").is_some();
    let held = read_out(&case, id, laid, until).await;
    assert_eq!(versions(&held), owned(&[(1, "noor", "accepted")]));
    assert_eq!(held["successor"], "sol");
    let status = case.transfer(id, "kai", 1).wait(until).await;
    assert!(status.success(), "transfer ended with {status}");
    let second = case.instruction(id, "kai", until).await;
    assert!(second.contains("- authority: 2\n"), "{second}");
    case.answer_as(id, "kai", 2, until).await;
    let status = request.wait(until).await;

    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("kai"));
    assert_eq!(
        case.assignments(),
        [format!("kai/{id}.md"), format!("noor/{id}.md")]
    );
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let taken = owned(&[(1, "noor", "accepted"), (2, "kai", "transfer")]);
    assert_eq!(versions(&closed), taken);

    // The resolution's options, one place's: an attempt of 5 seconds with no heartbeat timeout, no
    // count of attempts, a
    // spacing of 1 second that does not grow, and tries that end at the request's due moment,
    // counted from the task that started it.
    let accepted = case.accepted(id, until).await;
    let since = |at: SystemTime| at.duration_since(SystemTime::UNIX_EPOCH).expect("a time");
    let events = case.history(id).await;
    let resolutions = starts(&events, ActivityDefinition::name(&Activities::resolve));
    let [resolution] = resolutions.as_slice() else {
        panic!("the resolution did not start once: {resolutions:?}");
    };
    let spacing = (
        Some(Duration::from_secs(1)),
        1.0,
        Some(Duration::from_secs(30)),
    );
    let waits = (resolution.attempt, resolution.heartbeat);
    let options = (waits, resolution.attempts, resolution.spacing);
    let asked = ((Some(Duration::from_secs(5)), None), 0, spacing);
    assert_eq!(options, asked, "{resolution:?}");
    let ends = resolution.bound.map(|bound| resolution.task_at + bound);
    assert_eq!(ends, Some(since(accepted + deadline)), "{resolution:?}");

    // The one id: the request's own, in the request, the record, both instructions and the
    // result.
    let text = closed["request"]["text"]
        .as_str()
        .expect("the request's text");
    let carried: Value = serde_json::from_str(text).expect("the request is JSON");
    assert_eq!(carried["id"], id);
    assert_eq!(closed["result"]["id"], id);
    for instruction in [&first, &second] {
        assert!(
            instruction.contains(&format!("- request: {id}\n")),
            "{instruction}"
        );
    }

    // The scan: every file under the case's directory, as bytes.
    let described = case
        .client
        .get_workflow_handle::<TargetUpdate>(id)
        .describe(WorkflowDescribeOptions::default())
        .await
        .expect("describe the workflow");
    let run_id = described.run_id().to_owned();
    let task_queue = described.task_queue().to_owned();
    let engine = [
        case.namespace.as_str(),
        task_queue.as_str(),
        run_id.as_str(),
    ];
    let mut dirs = vec![case.dir.path().to_path_buf()];
    let mut scanned = 0;
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(&dir).expect("list a directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            let bytes = fs::read(&path).expect("read a file");
            let text = String::from_utf8_lossy(&bytes);
            // A command's own lines name the namespace that its caller set, as the usage says, and
            // stand as logs at the top of the case's directory; a log under it, as a run's
            // output.log, is a file the update lays. The task queue's name and the run id stand in
            // no file.
            let logged = path.parent() == Some(case.dir.path())
                && path.extension().is_some_and(|ext| ext == "log");
            for name in engine {
                if logged && name == case.namespace {
                    continue;
                }
                assert!(!text.contains(name), "{} holds {name}", path.display());
            }
            scanned += 1;
        }
    }
    assert!(scanned > 10, "the scan read {scanned} files");
    for out in [&waiting, &refused, &held] {
        let text = out.to_string();
        for name in engine {
            assert!(!text.contains(name), "a read-out holds {name}: {text}");
        }
    }

    // The worker read its file once, at its start: a file that names another holder behind it
    // changes no resolution of that worker.
    case.dir
        .write("holders.json", &HOLDERS.replace("noor", "rue"));
    let later = "address-later";
    let text = super::request(later, 20, 30)
        .replace(PAIR, "")
        .replace("result.json", "later.json");
    case.start_carried(later, &text).await;
    case.reached(later, EventType::WorkflowTaskCompleted, 1, until)
        .await;
    let again = read_out(&case, later, |out| out.get("instructions").is_some(), until).await;
    assert_eq!(again["holder"], "noor", "{again}");
}

/// Group 4, a pair that the file contradicts: the request names its pair, and the worker's
/// holders file names another pair for its address. The request's owner holds the duty under
/// version 1 at the acceptance, no resolution is scheduled, and the owner's instruction alone is
/// laid; the owner's answer completes the update. Rejects a file that overrides the request.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_pair_the_request_names_stands_over_the_file() {
    let id = "address-paired";
    let mut case = Case::without_worker(Some(&request(id, 20, 30)), None).await;
    case.dir.write("holders.json", HOLDERS);
    case.worker = Some(case.start("worker", &WORKER));
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.instruction(id, "ada", until).await;
    let held = read_out(&case, id, |out| out.get("instructions").is_some(), until).await;
    assert_eq!(held["holder"], "ada");
    assert_eq!(held["successor"], "lin");
    assert_eq!(versions(&held), owned(&[(1, "ada", "accepted")]));
    case.answer_as(id, "ada", 1, until).await;
    let status = request.wait(until).await;

    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.result(id).answered_by.as_deref(), Some("ada"));
    assert_eq!(case.assignments(), [format!("ada/{id}.md")]);
    let resolve = ActivityDefinition::name(&Activities::resolve).to_owned();
    let events = case.history(id).await;
    assert!(
        !events.iter().any(|event| schedules(event, &resolve)),
        "a resolution was scheduled for a request that names its pair"
    );
}

/// Group 5, an address that the file lacks: the request names its address alone, which no entry
/// of the worker's holders file names. An answer sent ahead of the worker's start is recorded
/// `refused`, no instruction is laid, and the update fails at its assignment well inside both
/// deadlines, behind a resolution that the engine records as one it tries no more. The standard
/// error of `request` names the directory of the instructions, with no owner's name it cannot
/// know, and the failure's cause. Rejects a duty that waits to its deadline for a holder nobody
/// names, a holder taken from a default, a resolution tried again for a holder that no attempt
/// can find, and a line of `request` that names an owner the request leaves to its address.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_address_the_file_lacks_fails_the_assignment_at_once() {
    let id = "address-unknown";
    let text = request(id, 20, 30)
        .replace(PAIR, "")
        .replace(r#""board""#, r#""monthly-board""#);
    let mut case = Case::without_worker(Some(&text), None).await;
    case.dir.write("holders.json", HOLDERS);
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    let accepted = case.accepted(id, until).await;

    case.send_answer(id, "noor", Some(1)).await;
    case.worker = Some(case.start("worker", &WORKER));
    let status = request.wait(until).await;

    assert!(!status.success(), "request ended with {status}");
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Failed(Stage::Assignment));
    assert_eq!(result.answered_by, None);
    assert!(
        case.written() < accepted + duty,
        "the failure waited for the duty's deadline"
    );
    assert!(
        !case.path("assignments").exists(),
        "an instruction was laid"
    );
    assert_eq!(case.dashboard(), DASHBOARD);
    let assignments = case.path("assignments");
    let said = format!(
        "factory-runtime: request {id} started; it waits for its reply from a worker of the \
         namespace {}, and where the owner's instruction is laid, it stands under {}, in the \
         directory of the owner that a worker resolves for the request's address; the owner \
         answers {}\
         factory-runtime: request {id}: ended: no application started under a counted answer of a \
         holder that a worker resolved for the request's address inside the request's \
         deadlines, no holder was resolved for it, or an \
         instruction was not laid; an instruction that was laid stands under {}\n",
        case.namespace,
        assignments.display(),
        deadlines(&case, "the successor"),
        assignments.display()
    );
    assert_eq!(case.log("request"), said);
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    assert_eq!(answers(&closed), [("noor".into(), "refused".into())]);
    assert_eq!(closed["answers"][0]["reason"], "the duty is unassigned");
    assert!(closed.get("versions").is_none(), "{closed}");
    // Issue 154: the resolution that found no holder stands in `instructions` with its reason,
    // under version 1, with no holder and no file.
    let entry = serde_json::json!({
        "version": 1,
        "at": closed["instructions"][0]["at"],
        "outcome": "failed",
        "reason": "the holders file holders.json names no holder of scope reports and \
                   responsibility monthly-board",
    });
    assert_eq!(
        closed["instructions"],
        serde_json::json!([entry]),
        "{closed}"
    );
    assert!(closed["instructions"][0]["at"].is_string());
    let events = case.history(id).await;
    let tried_no_more = |event: &HistoryEvent| {
        matches!(
            &event.attributes,
            Some(Attributes::ActivityTaskFailedEventAttributes(failed))
                if failed.retry_state() == RetryState::NonRetryableFailure
        )
    };
    assert!(
        events.iter().any(tried_no_more),
        "the resolution that found no holder was left to be tried again"
    );
    // The worker says that resolution in one line, as the write it is and tried no more (issue
    // #156), by hand from the address that the case's request names and from the file that its
    // worker was given, which the line of its start names as well. Rejects a failed resolution
    // that the worker does not say, or says as a laying's, and one that names no file.
    let resolved = format!(
        "factory-runtime: request {id}: resolve failed at attempt 1, tried no more: the holders \
         file holders.json names no holder of scope reports and responsibility monthly-board\n"
    );
    let held = ", and resolves an address by the holders file holders.json\n";
    let said = serves(&case).replace(UNHELD, held) + &resolved;
    assert_eq!(case.worker_log(2, until).await, said);
}

/// A worker given no holders file, beside one that its operator did not name to it: the request
/// with no pair fails at its assignment ahead of the duty's deadline with nothing laid, and the
/// worker says at its start that it was given none and behind the resolution that it was started
/// with none. Rejects the reason of a file that lacks the address.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_given_no_holders_file_fails_a_request_with_no_pair() {
    let id = "address-no-file";
    let mut case = Case::without_worker(Some(&request(id, 20, 30).replace(PAIR, "")), None).await;
    case.dir.write("holders.json", HOLDERS);
    case.start_worker();
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let accepted = case.accepted(id, started + deadline).await;
    let status = request.wait(started + deadline).await;

    assert!(!status.success(), "request ended with {status}");
    assert_eq!(case.result(id).outcome, Outcome::Failed(Stage::Assignment));
    assert!(
        case.written() < accepted + duty,
        "the failure waited for the duty's deadline"
    );
    assert!(
        !case.path("assignments").exists(),
        "an instruction was laid"
    );
    let resolved = format!(
        "factory-runtime: request {id}: resolve failed at attempt 1, tried no more: this worker \
         was started with no holders file (--holders) and resolves no address: scope reports, \
         responsibility board\n"
    );
    let said = serves(&case) + &resolved;
    assert_eq!(case.worker_log(2, started + deadline).await, said);
}

#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_resolution_whose_worker_was_lost_is_taken_again_inside_the_duty_deadline() {
    lost_resolutions("address-lost", (20, 30), 1).await;
}

/// Three attempts of the resolution lost in turn: the next worker, with the file, resolves the
/// address inside the duty's deadline. Rejects a cap of three attempts on the resolution.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn three_resolutions_lost_in_turn_leave_the_update_to_the_next_worker() {
    lost_resolutions("address-lost-thrice", (40, 60), 3).await;
}

/// Four attempts of the resolution lost in turn (issue 120), the fourth taken near 18 seconds
/// behind the acceptance, and the worker with the file polls from then: a fifth attempt reaches
/// it ahead of the request's deadline of 34 seconds. Rejects a spacing of the resolution's tries
/// that doubles, under which the fourth attempt is taken 22 seconds behind the acceptance and the
/// engine ends the resolution 27 seconds behind it, where the next interval of 8 seconds would
/// pass the request's deadline, so no attempt reaches the worker.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn four_resolutions_lost_in_turn_leave_the_update_to_the_next_worker_inside_the_deadline() {
    lost_resolutions("address-lost-four", (33, 34), 4).await;
}

/// Takes `lost` attempts of `resolve` in turn and leaves each, as a lost worker, then starts the
/// worker with the file; the file's holder's instruction is laid and the holder's answer counts.
async fn lost_resolutions(id: &str, (duty, deadline): (u64, u64), lost: usize) {
    let text = request(id, duty, deadline).replace(PAIR, "");
    let mut case = Case::without_worker(Some(&text), None).await;
    case.dir.write("holders.json", HOLDERS);
    let (duty, deadline) = case.deadlines();
    let _workflows = Part::start(&case.namespace, None);
    let (mut request, started, at) = case.request();
    let accepted = case.accepted(id, started + deadline).await;
    let from = started + accepted.duration_since(at).unwrap_or_default();
    let (duty_due, until) = (from + duty, from + deadline);

    for _ in 0..lost {
        lose_a_resolution(&case, duty_due).await;
    }
    case.worker = Some(case.start("worker", &WORKER));

    let file = format!("assignments/noor/{id}.md");
    while !case.path(&file).is_file() {
        let said = fs::read_to_string(case.path("request.out.log")).unwrap_or_default();
        let said = said.split(';').next().unwrap();
        assert!(!said.contains(": failed at"), "{said}");
        assert!(Instant::now() < duty_due, "{file} is not there in time");
        tokio::time::sleep(POLL).await;
    }
    let first = fs::read_to_string(case.path(&file)).expect("read the instruction");
    assert!(first.contains("- authority: 1\n"), "{first}");
    case.answer_as(id, "noor", 1, until).await;
    let status = request.wait(until).await;

    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.result(id).answered_by.as_deref(), Some("noor"));
    assert_eq!(case.assignments(), [format!("noor/{id}.md")]);
}

/// Takes one attempt of `resolve` by `until` and leaves it, as a lost worker does.
async fn lose_a_resolution(case: &Case, until: Instant) {
    use temporalio_client::{grpc::WorkflowService, tonic};
    use temporalio_common::protos::temporal::api::enums::v1::TaskQueueKind;
    use temporalio_common::protos::temporal::api::taskqueue::v1::TaskQueue;
    use temporalio_common::protos::temporal::api::workflowservice::v1::PollActivityTaskQueueRequest;

    let poll = PollActivityTaskQueueRequest {
        namespace: case.namespace.clone(),
        task_queue: Some(TaskQueue {
            name: TASK_QUEUE.to_owned(),
            kind: TaskQueueKind::Normal as i32,
            ..Default::default()
        }),
        identity: "a worker lost while it resolves".to_owned(),
        ..Default::default()
    };
    let mut client = case.client.clone();
    let polled = client.poll_activity_task_queue(tonic::Request::new(poll));
    let taken = tokio::time::timeout_at(until.into(), polled)
        .await
        .expect("the server hands out an attempt in time")
        .expect("the server hands out the attempt")
        .into_inner();
    let kind = taken.activity_type.map(|kind| kind.name);
    let resolve = ActivityDefinition::name(&Activities::resolve);
    assert_eq!(kind.as_deref(), Some(resolve), "the attempt taken");
}

/// Issue 154, an address still unresolved at the request's deadline: a worker of workflow tasks
/// alone runs, and the one attempt of the resolution is taken at the acceptance and left, as a
/// lost worker. Its 5 seconds end inside the request's sixth second, and the engine ends the
/// resolution's tries there, since the next attempt, 1 second on, would start behind their bound,
/// the request's deadline of 6 seconds. The driver holds that end back, so the task that reads
/// the request's deadline closes the duty, and its record holds no entry of `instructions`.
/// Rejects a driver that hands the engine's end of the resolution's tries to the record, which
/// lists it as a resolution that found no holder, ahead of the deadline.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_address_unresolved_at_the_request_deadline_leaves_no_entry() {
    let id = "address-unresolved";
    let text = request(id, 5, 6).replace(PAIR, "");
    let case = Case::without_worker(Some(&text), None).await;
    let _workflows = Part::start(&case.namespace, None);
    let (_request, started, _) = case.request();
    let deadline = case.deadlines().1;
    case.accepted(id, started + deadline).await;
    lose_a_resolution(&case, started + deadline).await;
    let until = started + deadline * 3;
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    assert!(closed.get("instructions").is_none(), "{closed}");
    let history = case.history(id).await;
    let ended = |event: &HistoryEvent| {
        matches!(
            &event.attributes,
            Some(Attributes::ActivityTaskTimedOutEventAttributes(timed_out))
                if timed_out.retry_state() == RetryState::Timeout
        )
    };
    assert!(history.iter().any(ended), "the engine ended no tries");
}
