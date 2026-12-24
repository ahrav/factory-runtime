//! The request's text in an update's history (issue 185): it stands there once, in the update's
//! own first event, and each activity reads it back from the engine. The expectations come from
//! the contract's sentence that the submitted text alone drives the update, and from the inputs
//! written here by hand.

use super::*;

/// The bytes of the case's request: its fields, and blanks ahead of its closing brace, which no
/// carried form escapes, so each copy of the text holds these bytes and a few more.
const TEXT: usize = 100_000;

/// A duty moved twice under a request of 100,000 bytes, whose file names another change from the
/// moment the owner's instruction stands: both moves' instructions, the application, the read and
/// the result follow the submitted text; the inputs of the two installs, the three layings, the
/// application, the read and the reply are the ones written here, none of them of 1,024 bytes;
/// and the history weighs less than two of the text, where its first event alone holds one.
/// Rejects an input that carries the text, under which this history holds it nine times, and an
/// activity that reads the file at the request's path, which lays and applies the other change.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_moved_updates_history_holds_the_requests_text_once_and_each_activity_acts_on_it() {
    let id = "text-once";
    let short = request(id, 60, 120);
    let blanks = " ".repeat(TEXT - short.len());
    let text = short.replacen("}\n", &format!("{blanks}}}\n"), 1);
    assert_eq!(text.len(), TEXT);
    let case = Case::new(Some(&text), None).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    case.instruction(id, "ada", until).await;
    let other = "Show nothing of this week";
    case.dir.write("request.json", &text.replace(CHANGE, other));
    for (to, expect) in [("bo", 1), ("cy", 2)] {
        let status = case.transfer(id, to, expect).wait(until).await;
        assert!(status.success(), "the transfer to {to} ended with {status}");
        let instruction = case.instruction(id, to, until).await;
        let version = format!("- authority: {}\n", expect + 1);
        assert!(instruction.contains(&version), "{instruction}");
        let change = format!("- change: {CHANGE}\n");
        assert!(instruction.contains(&change), "{instruction}");
    }
    case.answer_as(id, "cy", 3, until).await;
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));

    let history = case.history(id).await;
    let accepted = history[0].event_time.as_ref().expect("an event's time");
    let (seconds, nanos) = (accepted.seconds, accepted.nanos);
    // The duty's successor is `lin` throughout, and no task has read its deadline.
    let laying = |name: &str, version: u64, former: &str| {
        format!(
            "{{\"name\":\"{name}\",\"version\":{version},\"terms\":{{\"accepted_at\":\
             {{\"secs_since_epoch\":{seconds},\"nanos_since_epoch\":{nanos}}},\
             \"successor\":\"lin\",\"answer_by\":true,\"former\":{former}}}}}"
        )
    };
    let mut inputs: Vec<(String, String)> = Vec::new();
    for event in history {
        if let Some(Attributes::ActivityTaskScheduledEventAttributes(scheduled)) = event.attributes
        {
            let kind = scheduled.activity_type.expect("the activity's type").name;
            let payloads = scheduled.input.expect("the activity's input").payloads;
            let bytes = payloads.into_iter().flat_map(|payload| payload.data);
            let input = String::from_utf8(bytes.collect()).expect("an input of UTF-8 text");
            assert!(input.len() < 1_024, "{kind}: {} bytes", input.len());
            inputs.push((kind, input));
        }
    }
    let evidence = case.path(&format!("runs/{id}/verify/attempt-1/evidence.md"));
    let reply = serde_json::json!({ "answered_by": "cy", "ended": { "Ok": evidence } });
    let [assign, install, apply, verify, replies] = [
        ActivityDefinition::name(&Activities::assign),
        ActivityDefinition::name(&Activities::install),
        ActivityDefinition::name(&Activities::apply),
        ActivityDefinition::name(&Activities::verify),
        ActivityDefinition::name(&Activities::reply),
    ];
    let expected = [
        (assign, laying("ada", 1, "null")),
        (install, r#"{"version":2}"#.to_owned()),
        (assign, laying("bo", 2, "\"ada\"")),
        (install, r#"{"version":3}"#.to_owned()),
        (assign, laying("cy", 3, "\"bo\"")),
        (apply, r#"{"version":3}"#.to_owned()),
        (verify, String::new()),
        (replies, reply.to_string()),
    ];
    let expected = expected.map(|(kind, input)| (kind.to_owned(), input));
    assert_eq!(inputs, expected);
    let handle = case.client.get_workflow_handle::<TargetUpdate>(id);
    let described = handle.describe(WorkflowDescribeOptions::default()).await;
    let described = described.expect("describe the workflow").raw_description;
    let info = described
        .workflow_execution_info
        .expect("the update's info");
    let weight = info.history_size_bytes as usize;
    assert!(
        (TEXT..2 * TEXT).contains(&weight),
        "the history weighs {weight} bytes under a text of {TEXT}"
    );
}
