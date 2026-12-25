//! A duty moved to its count of moves (issues 127 and 185): the update still ends with its reply.
//! The count is worked by hand in `tests/moves.rs`; the history is read from the server.

use super::record::read_out;
use super::transfer::at_rest;
use super::*;

/// The holders that the case moves the duty between; neither is the request's successor, so the
/// duty's deadline would still hand the duty on.
const HOLDERS: [&str; 2] = ["kai", "noor"];

impl Case {
    /// The events and the bytes of the history of the update `id`, as the server counts them.
    async fn weight(&self, id: &str) -> (i64, i64) {
        let handle = self.client.get_workflow_handle::<TargetUpdate>(id);
        let described = handle.describe(WorkflowDescribeOptions::default()).await;
        let described = described.expect("describe the workflow");
        let info = described.raw_description.workflow_execution_info.as_ref();
        let info = info.expect("the workflow's info");
        (info.history_length, info.history_size_bytes)
    }
}

/// A quote-dense request at the text's bound encodes to some 393,000 bytes, so its duty has 49
/// moves, which the case makes one behind another. The 50th is refused at status 1 with the count
/// and leaves no event, and so is one that expects the version a due handoff would take, which
/// the handler would judge; one that expects a stale version reads the version that stands, as
/// below the count. Then the holder's answer completes the update, with its result and
/// the change once. Rejects no count, under which the engine ends the update some moves later
/// with no reply (issue 127), a refusal by the handler, whose outcome stands in the history,
/// a transfer ahead of a due handoff that passes the count by, and a count judged ahead of the
/// record.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_duty_moved_to_its_count_is_refused_one_move_more_and_ends_with_its_reply() {
    let id = "moved-to-count";
    let text = quote_dense(&request(id, 1_200, 1_800));
    let case = Case::new(Some(&text), None).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    case.instruction(id, "ada", until).await;
    for version in 1..=49 {
        let to = HOLDERS[version % 2];
        let status = case.transfer(id, to, version as u64).wait(until).await;
        assert!(status.success(), "move {version}: {}", case.said(to));
    }
    let holder = HOLDERS[49 % 2];
    let laid = read_out(&case, id, at_rest, until).await;
    assert_eq!(laid["authority_version"], 50);
    let weight = case.weight(id).await;
    for expect in [50, 51] {
        let mut more = case.transfer(id, "zoe", expect);
        assert_eq!(more.wait(until).await.code(), Some(1));
    }
    let refused = format!(
        "factory-runtime: request {id}: invalid: no further move: under this request a history \
         holds 49 moves with room for the reply, two applications or reads counted as one, inside \
         the bounds of the engine, 52428800 bytes and 51200 events, and \
         the record opened 49 installs, 0 applications and 0 reads; the duty stays at version \
         50, the deadline of the duty alone still moves it, to the successor, and what remains \
         is the answer of {holder} or the deadline of the request; the same command again is \
         refused alike\n"
    );
    assert_eq!(case.log("transfer-zoe"), refused.repeat(2));
    let mut stale = case.transfer(id, "mia", 49);
    assert_eq!(stale.wait(until).await.code(), Some(1));
    let stands = format!(
        "factory-runtime: request {id}: stale: expected version 49, the duty stands at version 50; \
         read the record and send the transfer at the version it reads\n"
    );
    assert_eq!(case.log("transfer-mia"), stands);
    assert_eq!(case.weight(id).await, weight, "a refusal left an event");
    case.answer_as(id, holder, 50, until).await;
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Completed);
    let result = case.result(id);
    let ended = (result.outcome, result.answered_by.as_deref());
    assert_eq!(ended, (Outcome::Completed, Some(holder)));
    let marker = format!(" (request {id})");
    assert_eq!(case.dashboard().matches(&marker).count(), 1);
    let ended = case.weight(id).await;
    println!("{id}: events and bytes at the count {weight:?}, at the end {ended:?}");
}
