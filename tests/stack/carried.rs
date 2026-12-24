//! An update's workflow run that a later build started from a carried record (issue 292), started
//! here by the case's own client. The words of the refusal and each command's line and status are
//! written by hand from the ticket; the input, the failed task and the status are the engine's.

use super::allocation::{complete_first_task, within};
use super::export::export;
use super::replay::failed_task;
use super::turn::payload;
use super::*;
use temporalio_client::UntypedWorkflow;
use temporalio_common::data_converters::RawValue;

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

/// The words of the first failed task of the workflow run `id`, which stands open behind it with
/// the payloads that it was started from.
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
    let Some(Attributes::WorkflowExecutionStartedEventAttributes(start)) = &events[0].attributes
    else {
        panic!("the history opens with no start");
    };
    let kept = start.input.as_ref().expect("the run's input");
    assert_eq!(kept.payloads, input.payloads, "{id}");
    failed
}

/// Runs `record` of `id`, and holds that it ends at 3 with the refusal's line and writes nothing.
async fn refuses_the_read(case: &Case, name: &str, id: &str, until: Instant) {
    let args = ["record", "--request", id, "--out", "record.json"];
    let status = case.start(name, &args).wait(until).await;
    let line = format!("factory-runtime: request {id}: {REFUSAL}\n");
    assert_eq!((status.code(), case.log(name)), (Some(3), line));
    assert!(case.out(name).is_empty() && !case.path("record.json").exists());
}

/// Has the case's worker, which still runs, carry the case's own request to its result, and holds
/// that it wrote its first line alone: no try of a refused task writes on its standard error, where
/// a full pipe would hold the thread of every room.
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
}

/// A workflow run with no completed task. Its first task fails with the refusal's words, and behind
/// the third try of it, from which on the engine refuses a query at once, `record` and `export` end
/// once each with the refusal's line, at 3 and at 1, and `transfer` ends at 3 with its line of the
/// server's word. A workflow run of an object with one of a request's two fields, and one of two
/// payloads, fail their tasks by the reader's own words and stand open as well. The worker that
/// failed the tasks then carries another update to its result. Rejects a build that fails the
/// workflow, one that takes the bytes for a request or for a resume's record, whose member the
/// input holds as well, a `record` that keeps its line of no worker, and a reader that takes each
/// input it does not know for a carried record.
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
    for (id, input, why) in [
        ("one-field", no_form, "field `text`: missing"),
        ("two-payloads", two, "it is not one JSON payload"),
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
    refuses_the_read(&case, "record", id, until).await;
    let (status, line) = export(&case, id, "checkpoint", until).await;
    let refused = format!("factory-runtime: request {id}: {REFUSAL}\n");
    assert_eq!((status.code(), line), (Some(1), refused));
    assert!(!case.path("checkpoint").exists());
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
/// carries another update to its result. Rejects a build whose construction of the workflow fails,
/// whose worker the first such query ends, and a `record` that ends at 1 as behind each other
/// refusal of the update's.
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
        refuses_the_read(&case, name, id, until).await;
    }
    let status = within(until, case.status(id)).await;
    assert_eq!(status, WorkflowExecutionStatus::Running);
    serves_on(&mut case, own, until).await;
}
