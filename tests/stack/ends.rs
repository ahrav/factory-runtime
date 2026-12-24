//! The ends of `record` and `transfer` over an update that the engine ended, one that ended by
//! its reply and an id that the namespace never held (issue 153, unit (a)), and a transfer's
//! outcomes: replayed, refused by value at a version, and sent again under its further id (unit
//! (b)). Every status and every line is written here by hand from the ticket's table and its
//! sentences; the engine's close time is the one the case's own client reads from the engine.

use super::load::{far_moved, holder, kept_answers, left_out, QUERY_WAIT};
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
        .get_workflow_handle::<TargetUpdate>(id)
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
    let handle = case.client.get_workflow_handle::<TargetUpdate>(id);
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
        "factory-runtime: request {id}: ended: {ended}; read the record at record.json: it is as \
         its last task left it, and nothing it names open is waited for\n"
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
        "factory-runtime: request {id}: ended: {ended}; read the record on standard output: it is \
         as its last task left it, and nothing it names open is waited for\n"
    );
    assert_eq!(said, line);

    let status = case.transfer(id, "kai", 1).wait(until).await;
    assert_eq!(status.code(), Some(1), "{}", case.said("kai"));
    let line = format!(
        "factory-runtime: request {id}: ended: {ended}, and the transfer moved nothing; read its \
         record, which a running worker of the namespace returns\n"
    );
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
    let handle = case.client.get_workflow_handle::<TargetUpdate>(id);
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
                "factory-runtime: request {id}: ended: {ended}; read the record at record.json: \
                 it is as its last task left it, and nothing it names open is waited for\n"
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
        "factory-runtime: request never-held: unknown: the namespace {} holds no update of this id, \
         and no record was written; hold the id and TEMPORAL_NAMESPACE against those that its \
         request started with\n",
        case.namespace
    );
    assert_eq!(said, line);
    assert!(stdout.is_empty() && !case.path("never.json").exists());
    let status = case.transfer("never-held", "kai", 1).wait(until).await;
    assert_eq!(status.code(), Some(1), "{}", case.said("kai"));
    let line = format!(
        "factory-runtime: request never-held: unknown: the namespace {} holds no update of this id, \
         and the transfer moved nothing; hold the id and TEMPORAL_NAMESPACE against those that \
         its request started with\n",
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
        "factory-runtime: request {id}: ended: the update has ended by its reply, and the transfer \
         moved nothing; read its result at the path its request named, or its record\n"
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
        "request {id}: version 2, moving to kai in the namespace {}; the record reads moving until \
         the install has returned, and then an instruction is laid for kai at \
         assignments/kai/{id}.md beside the result\n",
        case.namespace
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

/// Runs `transfer` of `id` to `to` expecting `expect` as the process `name`, and returns how it
/// ended with its standard output and its standard error.
async fn moved(
    case: &Case,
    name: &str,
    (id, to, expect): (&str, &str, u64),
    until: Instant,
) -> (Option<i32>, String, String) {
    let expect = expect.to_string();
    let args = ["transfer", "--request", id, "--to", to, "--expect", &expect];
    let status = case.start(name, &args).wait(until).await;
    (status.code(), case.out(name), case.log(name))
}

/// The update ids of the transfers that the update took, in the order of the history, each as
/// often as the history holds it accepted.
async fn taken_ids(case: &Case, id: &str) -> Vec<String> {
    let events = case.history(id).await;
    (events.iter())
        .filter_map(|event| match &event.attributes {
            Some(Attributes::WorkflowExecutionUpdateAcceptedEventAttributes(accepted)) => {
                Some(accepted.protocol_instance_id.clone())
            }
            _ => None,
        })
        .collect()
}

/// The same transfer twice, taken and then refused by value (issue 153, unit (b)): a transfer to
/// kai that expects version 1 is taken with its own line, and the same command again ends at 0
/// with the line of the first call's move in the past tense behind `replayed`. A transfer to rue
/// that expects version 3 while version 2 stands ahead of the duty's deadline passes the door,
/// which lets a transfer through that the due handoff's version would let stand, and the handler
/// refuses it by value at version 2; the same command again ends at 1 with that refusal behind
/// `replayed`, judged at version 2, below its 3, while the record still reads 2, so nothing is
/// sent again. Rejects a replayed outcome told as the call's own, and a refusal that names no
/// version. After the transfers to `lin` and `bob` advance the record to version 4, the retry for
/// `rue` polls the `further` id once, finds no outcome, and ends at 1 with the replayed refusal,
/// now `stale`, since the record stands past its version,
/// and the retry preserves the four transfer ids in their original order.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn the_same_transfer_twice_is_replayed_taken_and_refused() {
    let id = "transfer-twice";
    let case = Case::new(Some(&request(id, 60, 120)), None).await;
    let (_, deadline) = case.deadlines();
    let (_request, started, _) = case.request();
    let until = started + deadline;
    case.instruction(id, "ada", until).await;

    let taken = format!(
        "request {id}: version 2, moving to kai in the namespace {}; the record reads moving until \
         the install has returned, and then an instruction is laid for kai at \
         assignments/kai/{id}.md beside the result\n",
        case.namespace
    );
    let first = moved(&case, "kai-1", (id, "kai", 1), until).await;
    assert_eq!(first, (Some(0), taken, String::new()));
    let replayed = format!(
        "request {id}: replayed: version 2 went to kai in the namespace {} by an earlier call of \
         this transfer, and an instruction was due for kai at assignments/kai/{id}.md beside the \
         result once its install returned\n",
        case.namespace
    );
    let again = moved(&case, "kai-2", (id, "kai", 1), until).await;
    assert_eq!(again, (Some(0), replayed, String::new()));
    case.instruction(id, "kai", until).await;

    let refused = format!(
        "factory-runtime: request {id}: early: refused at version 2: expected version 3, the duty \
         stands at version 2; the same command again once the record reads version 3\n"
    );
    let first = moved(&case, "rue-1", (id, "rue", 3), until).await;
    assert_eq!(first, (Some(1), String::new(), refused));
    let replayed = format!(
        "factory-runtime: request {id}: early: replayed: an earlier call of this transfer was \
         refused at version 2, where the record said: expected version 3, the duty stands at \
         version 2; the same command again once the record reads version 3\n"
    );
    let again = moved(&case, "rue-2", (id, "rue", 3), until).await;
    assert_eq!(again, (Some(1), String::new(), replayed));
    let ids = ["transfer-1-kai", "transfer-3-rue"].map(String::from);
    assert_eq!(taken_ids(&case, id).await, ids);

    for (to, expect) in [("lin", 2), ("bob", 3)] {
        let taken = moved(&case, to, (id, to, expect), until).await;
        assert_eq!(taken.0, Some(0), "{taken:?}");
    }
    let behind = format!(
        "factory-runtime: request {id}: stale: replayed: an earlier call of this transfer was \
         refused at version 2, where the record said: expected version 3, the duty stands at \
         version 2; read the record and send the transfer at the version it reads\n"
    );
    let past = moved(&case, "rue-3", (id, "rue", 3), until).await;
    assert_eq!(past, (Some(1), String::new(), behind));
    let ids = [
        "transfer-1-kai",
        "transfer-3-rue",
        "transfer-2-lin",
        "transfer-3-bob",
    ];
    assert_eq!(taken_ids(&case, id).await, ids.map(String::from));
}

/// A refusal that stays, and its second sending (issue 153, unit (b); the failing case of a
/// transfer refused ahead of its version, brought in as it stood and carried on). A transfer to
/// kai that expects version 2 is refused at version 1, ahead of the duty's deadline; a transfer
/// to bob that expects version 1 is taken, so version 2 stands with bob. With no worker serving,
/// the first command again meets its refusal replayed and reads the record once, which no worker
/// answers: it ends at 1 with the replayed refusal and sends nothing more. With a worker again,
/// two such commands at once each meet the replayed refusal judged at version 1 below their 2;
/// the one that reads version 2 standing says so and sends the transfer under the further id,
/// and version 3 goes to kai once: one of the two prints that move as its own, and the other
/// prints the same move with the `replayed` prefix. If the other command reads version 2, it
/// sends the transfer under the further id; if it reads version 3, it polls that id. A third
/// command prints the version 3 move with the `replayed` prefix and exits with status 0. The
/// history contains exactly three transfer ids. Rejects a refusal that stays
/// once a transfer made its version stand, a second sending with no read of the record, a
/// further id spent where the read got no answer, and a second accepted transfer of one version
/// (the parent's A1).
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_refusal_ahead_of_its_version_is_sent_again_once_under_its_further_id() {
    let id = "transfer-again";
    let mut case = Case::new(Some(&request(id, 60, 120)), None).await;
    let (_, deadline) = case.deadlines();
    let (_request, started, _) = case.request();
    let until = started + deadline;
    case.instruction(id, "ada", until).await;

    let early = format!(
        "factory-runtime: request {id}: early: refused at version 1: expected version 2, the duty \
         stands at version 1; the same command again once the record reads version 2\n"
    );
    let first = moved(&case, "kai-1", (id, "kai", 2), until).await;
    assert_eq!(first, (Some(1), String::new(), early));
    let bob = moved(&case, "bob", (id, "bob", 1), until).await;
    assert_eq!(bob.0, Some(0), "{bob:?}");
    case.instruction(id, "bob", until).await;

    let replayed = format!(
        "factory-runtime: request {id}: early: replayed: an earlier call of this transfer was \
         refused at version 1, where the record said: expected version 2, the duty stands at \
         version 1; the same command again once the record reads version 2\n"
    );
    case.worker = None;
    let unread = moved(&case, "kai-2", (id, "kai", 2), until).await;
    assert_eq!(unread, (Some(1), String::new(), replayed));

    case.start_worker();
    let sent = |name: &str| {
        let args = ["transfer", "--request", id, "--to", "kai", "--expect", "2"];
        case.start(name, &args)
    };
    let (mut a, mut b) = (sent("kai-a"), sent("kai-b"));
    let ended = [a.wait(until).await.code(), b.wait(until).await.code()];
    let again = format!(
        "factory-runtime: request {id}: the first refusal of this transfer was judged at version \
         1, while the version 2 it expects stands; it is sent again, once, under its further id\n"
    );
    let own = format!(
        "request {id}: version 3, moving to kai in the namespace {}; the record reads moving until \
         the install has returned, and then an instruction is laid for kai at \
         assignments/kai/{id}.md beside the result\n",
        case.namespace
    );
    let theirs = format!(
        "request {id}: replayed: version 3 went to kai in the namespace {} by an earlier call of \
         this transfer, and an instruction was due for kai at assignments/kai/{id}.md beside the \
         result once its install returned\n",
        case.namespace
    );
    let said = |name: &str| (case.out(name), case.log(name));
    let saids = [said("kai-a"), said("kai-b")];
    let mine = (0..2)
        .filter(|&n| saids[n] == (own.clone(), again.clone()))
        .collect::<Vec<_>>();
    assert_eq!(
        mine.len(),
        1,
        "one call moves the duty as its own: {saids:?}"
    );
    let other = 1 - mine[0];
    assert_eq!(ended[mine[0]], Some(0));
    let sent = (Some(0), (theirs.clone(), again.clone()));
    let polled = (Some(0), (theirs.clone(), String::new()));
    let told = (ended[other], saids[other].clone());
    assert!(told == sent || told == polled, "the other call: {told:?}");

    let third = moved(&case, "kai-3", (id, "kai", 2), until).await;
    assert_eq!(third, (Some(0), theirs, String::new()));
    let out = read_out(&case, id, |out| out["holder"] == "kai", until).await;
    let moves = [
        (1, "ada", "accepted"),
        (2, "bob", "transfer"),
        (3, "kai", "transfer"),
    ];
    assert_eq!(
        super::transfer::versions(&out),
        super::transfer::owned(&moves)
    );
    let ids = ["transfer-2-kai", "transfer-1-bob", "transfer-again-2-kai"].map(String::from);
    assert_eq!(taken_ids(&case, id).await, ids);
}

/// The transfer retry must succeed even when the whole record passes the read-out's cap, where
/// `record` gives it with entries left out. The duty moved 300 times ahead of the update's start,
/// which raised version 302, and 299 names answer four times each. By hand the whole read-out
/// takes 1,078,727 bytes and 605 times the length of the case's directory: 1,986 for the request,
/// whose change holds 500 letters, and the members beside the lists, with a count of three digits
/// in `left_out`, 119,254 for the versions, 179,216 for the instructions, 534,635 for the answers,
/// 79,581 for their counts and 164,055 for the actions. So some 100 of the 897 answers go, and up
/// to a directory of 350 bytes the answers stay the longest list.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_refusal_ahead_of_its_version_is_sent_again_beside_a_record_above_the_cap() {
    let (id, moves) = ("transfer-again-large", 300);
    let text = request(id, 60, 120).replace(CHANGE, &"x".repeat(500));
    let case = Case::new(Some(&text), None).await;
    let (duty, deadline) = case.deadlines();
    let started = far_moved(&case, moves).await;
    let until = started + deadline;
    case.instruction(id, &holder(moves), until).await;
    kept_answers(&case, id, moves, until).await;
    let args = ["record", "--request", id, "--out", "-"];
    let read = case.start("record", &args).wait(until).await;
    assert_eq!(read.code(), Some(0), "the read-out above the cap");
    let read = fs::read_to_string(case.path("record.out.log")).expect("the read-out");
    let read: serde_json::Value = serde_json::from_str(&read).expect("one JSON object");
    let left = left_out(&case, 1_078_727, 605);
    assert_eq!(read["left_out"], serde_json::json!({ "answers": left }));

    let early = format!(
        "factory-runtime: request {id}: early: refused at version 302: expected version 303, the \
         duty stands at version 302; the same command again once the record reads version 303\n"
    );
    let first = moved(&case, "kai-1", (id, "kai", 303), until).await;
    assert_eq!(first, (Some(1), String::new(), early));
    let bob = moved(&case, "bob", (id, "bob", 302), until).await;
    assert_eq!(bob.0, Some(0), "{bob:?}");
    case.instruction(id, "bob", until).await;
    let again = moved(&case, "kai-2", (id, "kai", 303), until).await;
    assert!(
        started.elapsed() < duty,
        "the transfers went out behind the duty's deadline"
    );
    let notice = format!(
        "factory-runtime: request {id}: the first refusal of this transfer was judged at version \
         302, while the version 303 it expects stands; it is sent again, once, under its further \
         id\n"
    );
    let own = format!(
        "request {id}: version 304, moving to kai in the namespace {}; the record reads moving \
         until the install has returned, and then an instruction is laid for kai at \
         assignments/kai/{id}.md beside the result\n",
        case.namespace
    );
    assert_eq!(again, (Some(0), own, notice));
}

/// A second sending that the update refuses at its door (issue 153, unit (b)). A transfer to kai
/// that expects version 2 is refused by value at version 1, ahead of the duty's deadline; a
/// transfer to kai that expects version 1 is taken, so version 2 stands with kai. The first
/// command again meets its refusal replayed, judged at version 1 below its 2, reads version 2
/// standing, says that it sends again, and sends under the further id, which the update refuses
/// at its door, since kai holds the duty at that version: the call ends at 1 with that reason
/// behind its notice, with nothing to do by the record read behind it, and the history holds the
/// two transfers that passed the door and no
/// third. Rejects a refused second sending that ends with the first refusal's line, which names
/// a version that no longer stands, and a second sending that the record takes for the holder.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_second_sending_that_the_door_refuses_ends_with_its_own_reason() {
    let id = "transfer-again-refused";
    let case = Case::new(Some(&request(id, 60, 120)), None).await;
    let (duty, deadline) = case.deadlines();
    let (_request, started, _) = case.request();
    let until = started + deadline;
    case.instruction(id, "ada", until).await;

    let early = format!(
        "factory-runtime: request {id}: early: refused at version 1: expected version 2, the duty \
         stands at version 1; the same command again once the record reads version 2\n"
    );
    let first = moved(&case, "kai-1", (id, "kai", 2), until).await;
    assert_eq!(first, (Some(1), String::new(), early));
    let taken = moved(&case, "kai-2", (id, "kai", 1), until).await;
    assert_eq!(taken.0, Some(0), "{taken:?}");
    case.instruction(id, "kai", until).await;
    let again = moved(&case, "kai-3", (id, "kai", 2), until).await;
    assert!(
        started.elapsed() < duty,
        "the transfers went out behind the duty's deadline"
    );
    let refused = format!(
        "factory-runtime: request {id}: the first refusal of this transfer was judged at version \
         1, while the version 2 it expects stands; it is sent again, once, under its further id\n\
         factory-runtime: request {id}: same: kai holds the duty at version 2; nothing is to do\n"
    );
    assert_eq!(again, (Some(1), String::new(), refused));
    let ids = ["transfer-2-kai", "transfer-1-kai"].map(String::from);
    assert_eq!(taken_ids(&case, id).await, ids);
}

/// A call of each of the six classes over one update, and one over an id that the namespace never
/// held, each at status 1 with its word and its next step by hand from the ticket (unit (c)): a
/// transfer ahead of the version that stands, one behind it, one to the holder that stands, a
/// `record` at the result and a transfer to a name that no holder has; behind the update's end an
/// answer and a transfer, and an answer to the id never held. Rejects a line that a script cannot
/// sort by its first word, and a word made of another class's refusal.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_call_of_each_class_ends_at_1_with_its_word_and_its_next_step() {
    let id = "six-words";
    let case = Case::new(Some(&request(id, 30, 60)), None).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    case.instruction(id, "ada", until).await;
    let refused = |line: &str| {
        let line = format!("factory-runtime: request {line}\n");
        (Some(1), String::new(), line)
    };
    let answer = async |name: &str, id: &str| {
        let args = ["answer", "--request", id, "--as", "kai", "--authority", "2"];
        let status = case.start(name, &args).wait(until).await;
        (status.code(), case.out(name), case.log(name))
    };

    let early = moved(&case, "early", (id, "rue", 3), until).await;
    let line = "six-words: early: expected version 3, the duty stands at version 1; the same \
                command again once the record reads version 3";
    assert_eq!(early, refused(line));
    let taken = moved(&case, "taken", (id, "kai", 1), until).await;
    assert_eq!(taken.0, Some(0), "{taken:?}");
    case.instruction(id, "kai", until).await;
    let stale = moved(&case, "stale", (id, "rue", 1), until).await;
    let line = "six-words: stale: expected version 1, the duty stands at version 2; read the \
                record and send the transfer at the version it reads";
    assert_eq!(stale, refused(line));
    let same = moved(&case, "same", (id, "kai", 2), until).await;
    let line = "six-words: same: kai holds the duty at version 2; nothing is to do";
    assert_eq!(same, refused(line));
    let invalid = moved(&case, "invalid", (id, "a b", 2), until).await;
    let line = "six-words: invalid: field `to`: expected ASCII letters, digits, - and _ alone, \
                found \\\"a b\\\"; the same command again is refused alike";
    assert_eq!(invalid, refused(line));
    let (status, stdout, said) = read(&case, "at-result", id, "result.json", until).await;
    let line = "six-words: invalid: result.json: --out names its result, and no record was \
                written; choose a separate output file";
    assert_eq!((status.code(), String::new(), said), refused(line));
    assert!(stdout.is_empty() && !case.path("result.json").exists());

    let counted = answer("counted", id).await;
    assert_eq!(counted.0, Some(0), "{counted:?}");
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    let line = "six-words: ended: the update has ended by its reply, and no answer was delivered; \
                read its result at the path its request named, or its record";
    assert_eq!(answer("ended", id).await, refused(line));
    let line = "six-words: ended: the update has ended by its reply, and the transfer moved \
                nothing; read its result at the path its request named, or its record";
    let ended = moved(&case, "ended-transfer", (id, "rue", 2), until).await;
    assert_eq!(ended, refused(line));
    let line = format!(
        "never-held: unknown: the namespace {} holds no update of this id, and no answer was \
         delivered; hold the id and TEMPORAL_NAMESPACE against those that its request started \
         with",
        case.namespace
    );
    assert_eq!(answer("unknown", "never-held").await, refused(&line));
}

/// The failing case of a refusal that stays, brought in as an outside seat wrote it at commit
/// 76653cb7e7224355882a0caf5fe875ec0de555ce, its words unchanged; the case above carries it on.
/// A transfer to `kai` that expects version 2 is sent while version 1 stands, ahead of the
/// duty's deadline, and is refused; a transfer to `bob` that expects version 1 is taken, so
/// version 2 stands with `bob`. The first command again then expects the standing version and
/// names another than its holder, which by the README's sentence on `transfer` ("hands the duty
/// to `--to` where it stands at the version `--expect` names") is taken: version 3 with `kai`.
/// Rejects a refusal that stays its update id's outcome once another transfer, and not the
/// handoff alone, has made the expected version stand, with a line that names a version the
/// record no longer stands at.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_transfer_refused_ahead_of_its_version_is_taken_once_a_transfer_made_it_stand() {
    use super::transfer::{owned, versions};

    let id = "transfer-ahead";
    let case = Case::new(Some(&request(id, 30, 60)), None).await;
    let (duty, deadline) = case.deadlines();
    let (_request, started, _) = case.request();
    let until = started + deadline;
    case.instruction(id, "ada", until).await;

    let early = case.transfer(id, "kai", 2).wait(until).await;
    assert_eq!(early.code(), Some(1), "the transfer ahead of its version");
    let moved = case.transfer(id, "bob", 1).wait(until).await;
    assert!(moved.success(), "the transfer to bob ended with {moved}");
    let again = case.transfer(id, "kai", 2).wait(until).await;
    assert!(
        started.elapsed() < duty,
        "the transfers went out behind the duty's deadline"
    );

    let said = fs::read_to_string(case.path("transfer-kai.log")).expect("read the log");
    let out = read_out(&case, id, |_| true, until).await;
    assert!(
        again.success(),
        "the transfer to kai that expects the standing version ended with {again}, and the \
         command said, at its two runs:\n{said}while the record stands at version {} with {}",
        out["authority_version"],
        out["holder"]
    );
    let moved = [
        (1, "ada", "accepted"),
        (2, "bob", "transfer"),
        (3, "kai", "transfer"),
    ];
    assert_eq!(versions(&out), owned(&moved));
}
