//! The ends of `record` and `transfer` over an update that the engine ended, one that ended by
//! its reply and an id that the namespace never held (issue 153, unit (a)). Every status and
//! every line is written here by hand from the ticket's table and its sentences; the engine's
//! close time is the one the case's own client reads from the engine.

use super::load::QUERY_WAIT;
use super::record::read_out;
use super::*;
use factory_runtime::update::rfc3339;
use serde_json::Value;
use temporalio_client::WorkflowTerminateOptions;

/// A made applier: an install, an instruction with no change, waits 4 seconds ahead of the
/// shipped applier, so the record reads `moving` for that long behind a transfer.
const SLOW_INSTALL: &str = "#!/bin/sh
grep -q '^- change: ' \"$1\" || sleep 4
exec sh apply.sh \"$@\"
";

/// Runs `record` of `id` once as the process `name` into `out`, and returns how it ended with
/// its standard output and its standard error.
async fn read(
    case: &Case,
    name: &str,
    id: &str,
    out: &str,
    until: Instant,
) -> (ExitStatus, Vec<u8>, String) {
    let args = ["record", "--request", id, "--out", out];
    let status = case.start(name, &args).wait(until).await;
    let stdout = fs::read(case.path(&format!("{name}.out.log"))).expect("read the standard output");
    (status, stdout, case.log(name))
}

/// The sentence of an update that the engine terminated, at the close time the engine holds.
async fn terminated(case: &Case, id: &str) -> String {
    let described = case
        .client
        .get_workflow_handle::<DashboardUpdate>(id)
        .describe(WorkflowDescribeOptions::default())
        .await
        .expect("describe the update");
    let at = described.close_time().expect("the engine's close time");
    format!(
        "the engine ended this update with no reply (terminated at {})",
        rfc3339(at)
    )
}

/// An update that the engine terminated while its assignment was open: `record` with a worker
/// writes the record, which still reads `held` with the answer open, and ends at 1 with how and
/// when the engine ended it; `--out -` writes the same bytes to standard output, with the same
/// line and status and no file named `-`; `transfer` ends at 1 with the same sentence; and with
/// the worker stopped `record` ends at 3 with nothing written and a line that says that a running
/// worker returns the record, and that the engine ended the update. Rejects an ended update read
/// out as open at status 0 (the ticket's plausible failure), a read with no worker told as a
/// settled refusal, and a line in the engine's words.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_update_that_the_engine_ended_reads_out_at_1_with_a_worker_and_at_3_with_none() {
    let id = "ended-by-engine";
    let mut case = Case::new(Some(&request(id, 30, 60)), None).await;
    let (_, deadline) = case.deadlines();
    let (_request, started, _) = case.request();
    let until = started + deadline;
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    let handle = case.client.get_workflow_handle::<DashboardUpdate>(id);
    handle
        .terminate(WorkflowTerminateOptions::default())
        .await
        .expect("terminate the update");
    assert_eq!(
        case.closed(id, until).await,
        WorkflowExecutionStatus::Terminated
    );
    let ended = terminated(&case, id).await;

    let (status, _, said) = read(&case, "record", id, "record.json", until).await;
    let file = fs::read(case.path("record.json")).expect("the record stands");
    assert_eq!(status.code(), Some(1), "{said}");
    let line = format!(
        "factory-runtime: request {id}: {ended}; the record at record.json is as its last task \
         left it, and nothing it names open is waited for\n"
    );
    assert_eq!(said, line);
    let out: Value = serde_json::from_slice(&file).expect("the record is one JSON object");
    assert_eq!(out["state"], "held", "{out}");

    let (status, stdout, said) = read(&case, "record-stdout", id, "-", until).await;
    assert_eq!(status.code(), Some(1), "{said}");
    assert_eq!(
        stdout, file,
        "the standard output holds other bytes than the file"
    );
    assert!(!case.path("-").exists(), "a file named - was written");
    let line = format!(
        "factory-runtime: request {id}: {ended}; the record on standard output is as its last \
         task left it, and nothing it names open is waited for\n"
    );
    assert_eq!(said, line);

    let status = case.transfer(id, "kai", 1).wait(until).await;
    assert_eq!(status.code(), Some(1), "{}", case.said("kai"));
    let line =
        format!("factory-runtime: request {id}: {ended}, and an ended update takes no transfer\n");
    assert_eq!(
        (case.out("transfer-kai"), case.log("transfer-kai")),
        (String::new(), line)
    );

    case.worker = None;
    let (status, stdout, said) = read(&case, "record-stopped", id, "stopped.json", until).await;
    assert_eq!(status.code(), Some(3), "{said}");
    assert!(stdout.is_empty() && !case.path("stopped.json").exists());
    let line = format!(
        "factory-runtime: request {id}: no worker gave the record in 15s; a running worker of \
         the namespace {} returns the record, of an ended update as well; {ended}\n",
        case.namespace
    );
    assert_eq!(said, line);
}

/// An update that the engine terminates while `record`, started with no worker running, waits for
/// its record: a worker starts behind the terminate. Both ends are right by the ticket's table,
/// and which one comes is the stack's, not the case's: whether the worker answers the waiting
/// query inside its 15 seconds. Where it does, `record` writes the record and ends at 1 with the
/// line of an update that the engine ended; where it does not, it writes no record and ends at
/// 3 with the line that says that the engine ended the update. Never status 0: rejects an update
/// that the engine ended read out as open, which a word of the engine asked ahead of the query's
/// end gives (the second reader's Z1). The order itself is held, with no stack, by
/// `the_engines_word_is_asked_once_the_query_has_ended` in `src/main.rs`.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_update_that_the_engine_ends_while_record_waits_reads_out_as_ended_and_never_open() {
    let id = "ended-while-read";
    let mut case = Case::new(Some(&request(id, 30, 60)), None).await;
    let (_, deadline) = case.deadlines();
    let (_request, started, _) = case.request();
    let until = started + deadline;
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    case.worker = None;
    let args = ["record", "--request", id, "--out", "record.json"];
    let mut reader = case.start("record", &args);
    tokio::time::sleep(QUERY_WAIT).await;
    let handle = case.client.get_workflow_handle::<DashboardUpdate>(id);
    handle
        .terminate(WorkflowTerminateOptions::default())
        .await
        .expect("terminate the update");
    assert_eq!(
        case.closed(id, until).await,
        WorkflowExecutionStatus::Terminated
    );
    case.start_worker();
    let status = reader.wait(until).await;
    let said = case.log("record");
    let ended = terminated(&case, id).await;
    let file = fs::read(case.path("record.json")).ok();
    match status.code() {
        Some(1) => {
            let line = format!(
                "factory-runtime: request {id}: {ended}; the record at record.json is as its last \
                 task left it, and nothing it names open is waited for\n"
            );
            assert_eq!(said, line);
            let file = file.expect("the record stands");
            let out: Value = serde_json::from_slice(&file).expect("the record is one JSON object");
            assert_eq!(out["state"], "held", "{out}");
        }
        Some(3) => {
            let line = format!(
                "factory-runtime: request {id}: no worker gave the record in 15s; a running \
                 worker of the namespace {} returns the record, of an ended update as well; \
                 {ended}\n",
                case.namespace
            );
            assert_eq!(said, line);
            assert_eq!(file, None, "a record was written with no record read");
        }
        other => panic!("record ended with {other:?} over an ended update: {said}"),
    }
}

/// An id that the namespace never held: `record` ends at 1 inside 5 seconds with nothing
/// written and `transfer` at 1, each saying so in the runtime's words. An update that ended by
/// its reply: `transfer` ends at 1 and says that it ended by its reply. Rejects a read of an id
/// never held that waits out the call timeout, and a line in the engine's words.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_id_never_held_and_an_update_ended_by_its_reply_move_nothing() {
    let id = "ended-by-reply";
    let case = Case::new(Some(&request(id, 30, 60)), None).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    let asked = Instant::now();
    let (status, stdout, said) = read(&case, "record", "never-held", "never.json", until).await;
    assert!(
        asked.elapsed() < Duration::from_secs(5),
        "the read took {:?}",
        asked.elapsed()
    );
    assert_eq!(status.code(), Some(1), "{said}");
    let line = format!(
        "factory-runtime: no record of request never-held: the namespace {} holds no update of \
         this id\n",
        case.namespace
    );
    assert_eq!(said, line);
    assert!(stdout.is_empty() && !case.path("never.json").exists());
    let status = case.transfer("never-held", "kai", 1).wait(until).await;
    assert_eq!(status.code(), Some(1), "{}", case.said("kai"));
    let line = format!(
        "factory-runtime: request never-held: the namespace {} holds no update of this id, and \
         the transfer moved nothing\n",
        case.namespace
    );
    assert_eq!(case.said("kai"), line);

    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    assert!(case.answer(id, "ada", until).await.success());
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    let status = case.transfer(id, "lin", 1).wait(until).await;
    assert_eq!(status.code(), Some(1), "{}", case.said("lin"));
    let line = format!(
        "factory-runtime: request {id}: the update has ended by its reply, and an ended update \
         takes no transfer: its result stands at the result's path its request named\n"
    );
    assert_eq!(case.said("lin"), line);
}

/// A transfer whose install takes 4 seconds: its taken line names version 2, `moving` and the
/// path of the new holder's instruction beside the result, while `record` reads `moving` with
/// the install open; the instruction then stands at that path, and a record read to standard
/// output once the duty is at rest holds the bytes of one read into a file. Rejects a taken line
/// that names the holder as holding a duty whose install has not returned.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn the_taken_line_stands_while_the_record_reads_moving() {
    let id = "taken-moving";
    let case = Case::new(Some(&request(id, 30, 60)), Some(SLOW_INSTALL)).await;
    let (_, deadline) = case.deadlines();
    let (_request, started, _) = case.request();
    let until = started + deadline;
    case.instruction(id, "ada", until).await;

    let status = case.transfer(id, "kai", 1).wait(until).await;
    assert!(status.success(), "{}", case.said("kai"));
    let line = format!(
        "request {id}: version 2, moving to kai; the record reads moving until the install has \
         returned, and then kai's instruction stands at assignments/kai/{id}.md beside the \
         result, where the assignment is open\n"
    );
    assert_eq!(
        (case.out("transfer-kai"), case.log("transfer-kai")),
        (line, String::new())
    );
    let (status, bytes) = case.record(id, "moving.json", until).await;
    assert!(status.success(), "record ended with {status}");
    let out: Value = serde_json::from_slice(&bytes.expect("the record stands")).expect("JSON");
    assert_eq!(
        (&out["state"], &out["authority_version"]),
        (&"moving".into(), &2.into())
    );
    let open = out["open"].as_array().expect("the open entries");
    assert!(open.iter().any(|entry| entry["kind"] == "install"), "{out}");

    case.instruction(id, "kai", until).await;
    let rest = |out: &Value| out["state"] == "held" && out["holder"] == "kai";
    read_out(&case, id, rest, until).await;
    for n in 0.. {
        let events = case.history(id).await.len();
        let name = format!("stdout-{n}");
        let (status, stdout, said) = read(&case, &name, id, "-", until).await;
        assert!(status.success(), "{said}");
        let (status, file) = case.record(id, &format!("file-{n}.json"), until).await;
        assert!(status.success(), "record ended with {status}");
        if case.history(id).await.len() == events {
            assert_eq!(Some(stdout), file, "the standard output holds other bytes");
            assert!(!case.path("-").exists(), "a file named - was written");
            break;
        }
        assert!(Instant::now() < until, "the duty did not come to rest");
    }
}
