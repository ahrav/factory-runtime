//! An update's workflow run that a later build started from a carried record (issue 292), started
//! here by the case's own client. The words of the refusal and each command's line and status are
//! written by hand from the ticket; the input, the failed task and the status are the engine's.

use super::allocation::{complete_first_task, first_answers_alone, within};
use super::export::export;
use super::replay::failed_task;
use super::turn::payload;
use super::*;
use temporalio_client::UntypedWorkflow;
use temporalio_common::data_converters::RawValue;
use temporalio_common::protos::temporal::api::common::v1::Payload;

/// The bound of each case, which holds its three tries of a task and the deadline of its request.
const BOUND: Duration = Duration::from_secs(90);

/// The refusal's words, in the failed task and in the commands' line.
const REFUSAL: &str = "a later build started this update's run from a carried record, which this \
                       build does not read; a worker of that build carries it on";

/// A later build's input, with members that this build does not know.
const CARRIED: &str = r#"{"carried":{"version":7,"entries":[]},"record":"a text"}"#;

/// Starts the workflow run `id` of an update from `input`, by the name of its type alone.
async fn start(case: &Case, id: &str, input: RawValue, until: Instant) {
    let options = WorkflowStartOptions::new(TASK_QUEUE, id).build();
    let kind = UntypedWorkflow::new("TargetUpdate");
    let started = case.client.start_workflow(kind, input, options);
    within(until, started).await.expect("start the run");
}

/// The payloads that the workflow run of `events` was started from, which its first event holds.
fn started_from(events: &[HistoryEvent]) -> &[Payload] {
    let Some(Attributes::WorkflowExecutionStartedEventAttributes(start)) = &events[0].attributes
    else {
        panic!("the history opens with no start");
    };
    &start.input.as_ref().expect("the run's input").payloads
}

/// The words of the first failed task of the workflow run `id`, which stands open behind it with
/// the payloads that it was started from. That task is the workflow run's first: the three events
/// of it stand next behind the start, so no task completed ahead of it and this build commanded
/// nothing, a timer ahead of the refusal among it.
async fn failed(case: &Case, id: &str, input: &RawValue, until: Instant) -> String {
    let (failed, events) = loop {
        let events = within(until, case.history(id)).await;
        let status = within(until, case.status(id)).await;
        assert_eq!(status, WorkflowExecutionStatus::Running, "{id}");
        if let Some(failed) = failed_task(&events) {
            break (failed, events);
        }
        tokio::time::sleep(POLL).await;
    };
    assert_eq!(started_from(&events), input.payloads, "{id}");
    let kinds = events.iter().take(4).map(HistoryEvent::event_type);
    let first = [
        EventType::WorkflowExecutionStarted,
        EventType::WorkflowTaskScheduled,
        EventType::WorkflowTaskStarted,
        EventType::WorkflowTaskFailed,
    ];
    assert_eq!(kinds.collect::<Vec<_>>(), first, "{id}");
    failed
}

/// Starts `record` of `id` as the process `name`.
fn record(case: &Case, name: &str, id: &str) -> Process {
    case.start(name, &["record", "--request", id, "--out", "record.json"])
}

/// Holds that `read`, the `record` of `id` that runs as `name`, ends at 3 with the refusal's line
/// and writes nothing.
async fn refuses_the_read(case: &Case, name: &str, id: &str, mut read: Process, until: Instant) {
    let status = read.wait(until).await;
    let line = format!("factory-runtime: request {id}: {REFUSAL}\n");
    assert_eq!((status.code(), case.log(name)), (Some(3), line));
    assert!(case.out(name).is_empty() && !case.path("record.json").exists());
}

/// Runs `export` of `id`, and holds that it ends at 1 with the refusal's line and lays nothing.
async fn refuses_the_export(case: &Case, id: &str, until: Instant) {
    let (status, line) = export(case, id, "checkpoint", until).await;
    let refused = format!("factory-runtime: request {id}: {REFUSAL}\n");
    assert_eq!((status.code(), line), (Some(1), refused));
    assert!(!case.path("checkpoint").exists());
}

/// Has the case's worker, which still runs, carry the case's own request to its result, and holds
/// that it wrote its first line alone: no try of a refused task writes on its standard error, where
/// a full pipe would hold the thread of every room. The update that `request` started holds, as its
/// one payload, the request's file as one JSON text of its two members, written here by the
/// grammar's rule for a string: a backslash ahead of each quote and each backslash, and `\n` for a
/// line's end, which are all that the path and the text hold of what a string escapes.
async fn serves_on(case: &mut Case, id: &str, until: Instant) {
    let (mut request, ..) = case.request();
    case.instruction(id, "ada", until).await;
    case.answer_as(id, "ada", 1, until).await;
    let ended = request.wait(until).await;
    assert!(ended.success(), "request: {}", case.log("request"));
    assert_eq!(case.result(id).outcome, Outcome::Completed);
    let worker = case.worker.as_mut().expect("the worker");
    let ended = worker.child.try_wait().expect("look at the worker");
    assert!(ended.is_none(), "the worker ended: {ended:?}");
    assert_eq!(case.log("worker"), serves(case));
    let string = |text: &str| {
        let text = text.replace('\\', r"\\").replace('"', r#"\""#);
        text.replace('\n', r"\n")
    };
    let path = case.path("request.json");
    let text = fs::read_to_string(&path).expect("read the request's file");
    let path = string(path.to_str().expect("a UTF-8 path"));
    let file = format!(r#"{{"path":"{path}","text":"{}"}}"#, string(&text));
    let events = within(until, case.history(id)).await;
    assert_eq!(started_from(&events), payload(file).payloads);
}

/// A workflow run with no completed task. Its first task fails with the refusal's words, and behind
/// the third try of it, from which on the engine refuses a query at once, `record` and `export` end
/// once each with the refusal's line, at 3 and at 1, and `transfer` ends at 3 with its line of the
/// server's word. A workflow run of an object with one of a request's two fields, one of two
/// payloads, and one of a request's whole object under another encoding than a JSON text's, fail
/// their tasks by the reader's own words and stand open as well. The worker that
/// failed the tasks then carries another update to its result. Rejects a build that fails the
/// workflow, one that takes the bytes for a request or for a resume's record, whose member the
/// input holds as well, a `record` that keeps its line of no worker, a reader that takes each
/// input it does not know for a carried record, a construction that reads a payload's data
/// whatever its encoding, a refusal behind a timer, and a start that hands the engine other bytes
/// than the request's file as the one encoder writes it.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_run_from_a_carried_record_waits_whole_beside_updates_that_go_on() {
    let own = "beside-carried";
    let mut case = Case::new(Some(&request(own, 40, 60)), None).await;
    let until = Instant::now() + BOUND;
    let id = "carried-run";
    let input = payload(CARRIED.to_owned());
    start(&case, id, input.clone(), until).await;
    let words = failed(&case, id, &input, until).await;
    let refusal = format!("UNHANDLED_FAILURE: {REFUSAL}");
    assert!(words.ends_with(&refusal), "{words}");

    let no_form = payload(r#"{"path":"/updates/request.json"}"#.to_owned());
    let two = RawValue::new(vec![no_form.payloads[0].clone(); 2]);
    let mut bare = payload(r#"{"path":"/updates/request.json","text":"{}"}"#.to_owned());
    let binary = ("encoding".to_owned(), b"binary/plain".to_vec());
    bare.payloads[0].metadata = [binary].into();
    for (id, input, why) in [
        ("one-field", no_form, "field `text`: missing"),
        ("two-payloads", two, "it is not one JSON payload"),
        ("other-encoding", bare, "it is not one JSON payload"),
    ] {
        start(&case, id, input.clone(), until).await;
        let words = failed(&case, id, &input, until).await;
        let refusal =
            format!("UNHANDLED_FAILURE: the input of the update's run does not read: {why}");
        assert!(words.ends_with(&refusal), "{words}");
    }

    while case.pending(id, until).await.attempt < 3 {
        tokio::time::sleep(POLL).await;
    }
    refuses_the_read(&case, "record", id, record(&case, "record", id), until).await;
    refuses_the_export(&case, id, until).await;
    let status = case.transfer(id, "kai", 1).wait(until).await;
    let line = format!(
        "factory-runtime: request {id}: the transfer has no outcome: the server at {} answered: \
         Unable to perform workflow execution update due to Workflow Task in failed state.; the \
         same command again returns its outcome, and record shows the version only where it was \
         taken\n",
        address()
    );
    assert_eq!((status.code(), case.said("kai")), (Some(3), line));
    serves_on(&mut case, own, until).await;
}

/// A workflow run whose first task a worker of the later build has completed, for which the case's
/// own client stands: from there on the engine hands a query to this build's worker. `record` ends
/// twice with the refusal's line at 3, the workflow run stands open, and the worker goes on and
/// carries another update to its result. Behind that worker's end no answer comes in the 15
/// seconds of a query: `record` and `export`, started at once, each take the workflow run's first
/// event behind that time and end with the refusal's line, at 3 and at 1, and a `record` of a
/// workflow run of no form beside them ends at 3 with its line of no worker. Rejects a build whose
/// construction of the workflow fails,
/// whose worker the first such query ends, a `record` that ends at 1 as behind each other
/// refusal of the update's, a `record` or an `export` that asks for the first event only behind a
/// refused query or leaves it nothing of its bound behind a query that took its whole time, and a
/// command that tells each input it does not read as a carried record.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_read_of_a_run_from_a_carried_record_ends_no_worker() {
    let own = "beside-read-carried";
    let mut case = Case::without_worker(Some(&request(own, 40, 60)), None).await;
    let until = Instant::now() + BOUND;
    let id = "carried-run-read";
    start(&case, id, payload(CARRIED.to_owned()), until).await;
    within(until, complete_first_task(&case, TASK_QUEUE)).await;
    case.start_worker();
    for name in ["record-first", "record-second"] {
        refuses_the_read(&case, name, id, record(&case, name, id), until).await;
    }
    let status = within(until, case.status(id)).await;
    assert_eq!(status, WorkflowExecutionStatus::Running);
    serves_on(&mut case, own, until).await;

    case.worker = None;
    let no_form = "no-form-read";
    let one_field = payload(r#"{"path":"/updates/request.json"}"#.to_owned());
    start(&case, no_form, one_field, until).await;
    let unserved = record(&case, "record-unserved", id);
    let args = ["record", "--request", no_form, "--out", "no-form.json"];
    let mut other = case.start("record-no-form", &args);
    refuses_the_export(&case, id, until).await;
    refuses_the_read(&case, "record-unserved", id, unserved, until).await;
    let status = other.wait(until).await;
    let line = format!(
        "factory-runtime: request {no_form}: no worker gave the record in 15s; a running worker \
         of the namespace {} returns the record, of an ended update as well\n",
        case.namespace
    );
    assert_eq!((status.code(), case.log("record-no-form")), (Some(3), line));
    assert!(!case.path("no-form.json").exists());
}

/// A server that answers a command's connection and its question for the namespace and nothing
/// behind them, for which a relay to the stack's server stands: the query of a carried workflow
/// run, the question for how it stands and the further one for its first event get no answer.
/// With no word of what the workflow run started from, `record` ends at 3 with its line of no
/// worker and `export` at 1 with its own, and neither writes. Both, started at once, have ended
/// inside 35 seconds: the 30 that `record` has for its calls and that the query and the further
/// question of `export` have between them, and 5 for a process's own start and end. Rejects a
/// further question with no bound of its own, and one whose bound is counted anew behind the calls
/// ahead of it or is twice its 15 seconds, each of which holds a command past that time.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_first_event_that_the_server_does_not_give_holds_no_command_past_its_bound() {
    let mut case = Case::without_worker(Some(&request("beside-unanswered", 40, 60)), None).await;
    let until = Instant::now() + BOUND;
    let id = "carried-run-unanswered";
    start(&case, id, payload(CARRIED.to_owned()), until).await;
    let started = Instant::now();
    case.server = Some(first_answers_alone(2, false).to_string());
    let mut read = record(&case, "record", id);
    case.server = Some(first_answers_alone(2, false).to_string());
    let (status, line) = export(&case, id, "checkpoint", until).await;
    let unanswered = format!("factory-runtime: no worker gave the record of request {id} in 15s\n");
    assert_eq!((status.code(), line), (Some(1), unanswered));
    let status = read.wait(until).await;
    let took = started.elapsed();
    let unanswered = format!(
        "factory-runtime: request {id}: no worker gave the record in 15s; a running worker of the \
         namespace {} returns the record, of an ended update as well\n",
        case.namespace
    );
    assert_eq!((status.code(), case.log("record")), (Some(3), unanswered));
    assert!(took < Duration::from_secs(35), "{took:?}");
    assert!(!case.path("record.json").exists() && !case.path("checkpoint").exists());
}
