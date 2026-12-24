//! The read-back: each activity reads the request that its update was started with back from the
//! engine, from the one payload of the input of the first event of its own run: the request's
//! file or, for a duty that a resume took up, the record that carries it. The history holds
//! the request's text there once and in no activity's input, so what an activity acts on is what
//! the workflow's reader accepted, on every worker of the namespace, whatever the file at the
//! request's path holds by now.

use std::error::Error as _;
use std::time::{Duration, Instant};

use temporalio_client::grpc::WorkflowService;
use temporalio_client::request_extensions::RetryConfigForCall;
use temporalio_client::tonic::{Code, Request, Status};
use temporalio_client::{Client, RetryOptions};
use temporalio_common::protos::temporal::api::common::v1::WorkflowExecution;
use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;
use temporalio_common::protos::temporal::api::history::v1::HistoryEvent;
use temporalio_common::protos::temporal::api::workflowservice::v1::GetWorkflowExecutionHistoryRequest;
use temporalio_sdk::activities::{ActivityContext, ActivityError};
use temporalio_sdk::ApplicationFailure;

use crate::update::RequestFile;
use crate::workflow::{json_of, Input};

/// A working value: the longest that one call for the first event may take, so that a lost
/// connection leaves a long attempt time for a further call.
const CALL: Duration = Duration::from_secs(5);
/// A working value: how long the read-back waits between two calls.
const PAUSE: Duration = Duration::from_millis(200);

/// The request file of the update whose activity runs in `ctx`, read back by `client` up to
/// `until`, the attempt's latest start. An attempt whose calls have no answer by then fails as
/// one whose command did not start, with nothing made, and so does one that the engine refuses,
/// at once. A first event that carries no request file is the same at every attempt, so it ends the
/// activity.
pub(super) fn request_file(
    client: &Client,
    ctx: &ActivityContext,
    until: Instant,
) -> Result<RequestFile, ActivityError> {
    let unread = |why: String| {
        let message = format!("the update's request did not read back from the engine: {why}");
        ApplicationFailure::builder(message)
    };
    let info = ctx.info();
    let run = WorkflowExecution {
        workflow_id: info.workflow_id.clone().unwrap_or_default(),
        run_id: info.workflow_run_id.clone().unwrap_or_default(),
    };
    let first = answered(until, |within| {
        first_event(client, &info.namespace, &run, within)
    })
    .map_err(|why| ActivityError::application(unread(why).build()))?;
    carried(first)
        .map_err(|why| ActivityError::application(unread(why).non_retryable(true).build()))
}

/// What `call` answers, which is handed the longest it may take: `CALL`, or what is left up to
/// `until`. Where it has no answer, by an error of the transport or by its time, it is made
/// again `PAUSE` later while `until` stands; any other refusal ends the calls at once.
fn answered<T>(
    until: Instant,
    mut call: impl FnMut(Duration) -> Result<T, Status>,
) -> Result<T, String> {
    let left = || until.saturating_duration_since(Instant::now());
    let mut last = "no call was made".to_owned();
    while !left().is_zero() {
        match call(left().min(CALL)) {
            Ok(answer) => return Ok(answer),
            Err(status) if unanswered(&status) => last = status.to_string(),
            Err(status) => return Err(status.to_string()),
        }
        std::thread::sleep(left().min(PAUSE));
    }
    Err(format!(
        "no answer ahead of the attempt's latest start: {last}"
    ))
}

/// Whether `status` tells of no answer of the server: a connection that is lost or not made, or
/// a call out of its time. A status that the client made of a transport's error carries it as
/// its source, which no status of the server's has.
fn unanswered(status: &Status) -> bool {
    let code = matches!(
        status.code(),
        Code::Unavailable | Code::DeadlineExceeded | Code::Cancelled
    );
    code || status.source().is_some()
}

/// The first event of `run` in `namespace`, by one call for one page of one
/// event that takes no longer than `within`. The client library would try the call again by its own
/// rule, a refusal of the server among what it tries again, for up to 10 seconds, so that `within`
/// passed ahead of the server's word; this call has no such tries, and [`answered`] alone makes
/// one again.
fn first_event(
    client: &Client,
    namespace: &str,
    run: &WorkflowExecution,
    within: Duration,
) -> Result<Option<HistoryEvent>, Status> {
    let mut client = client.clone();
    let mut request = Request::new(GetWorkflowExecutionHistoryRequest {
        namespace: namespace.to_owned(),
        execution: Some(run.clone()),
        maximum_page_size: 1,
        ..Default::default()
    });
    let once = RetryConfigForCall(RetryOptions::no_retries());
    request.extensions_mut().insert(once);
    let page = tokio::runtime::Handle::current().block_on(async {
        let call = client.get_workflow_execution_history(request);
        let ended = tokio::time::timeout(within, call).await;
        ended.map_err(|_| Status::deadline_exceeded(format!("no answer in {within:?}")))?
    })?;
    let history = page.into_inner().history.unwrap_or_default();
    Ok(history.events.into_iter().next())
}

/// The request file that `first`, the first event of a run, carries: its input's one payload,
/// plain JSON in either form of a start, read by [`Input::file`].
fn carried(first: Option<HistoryEvent>) -> Result<RequestFile, String> {
    let Some(Attributes::WorkflowExecutionStartedEventAttributes(started)) =
        first.and_then(|event| event.attributes)
    else {
        return Err("the first event is no start".to_owned());
    };
    let payloads = started.input.unwrap_or_default().payloads;
    let [payload] = payloads.as_slice() else {
        return Err(format!("the start holds {} payloads", payloads.len()));
    };
    let json = json_of(payload).ok_or("the start's payload is no plain JSON")?;
    Input::file(json).map_err(|e| format!("the start's payload: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::record::{self, Event, Record};
    use crate::update::Request as UpdateRequest;
    use futures::future::BoxFuture;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::UNIX_EPOCH;
    use temporalio_client::callback_based::{
        CallbackBasedGrpcService, GrpcRequest, GrpcSuccessResponse,
    };
    use temporalio_client::{ClientOptions, Connection, ConnectionOptions, Url};
    use temporalio_common::protos::temporal::api::common::v1::{Payload, Payloads};
    use temporalio_common::protos::temporal::api::history::v1::WorkflowExecutionStartedEventAttributes;

    /// A first event whose input holds `payloads`, each an encoding and its data.
    fn start(payloads: &[(&str, &str)]) -> Option<HistoryEvent> {
        let payload = |(encoding, data): &(&str, &str)| Payload {
            metadata: [("encoding".to_owned(), encoding.as_bytes().to_vec())].into(),
            data: data.as_bytes().to_vec(),
            ..Default::default()
        };
        let started = WorkflowExecutionStartedEventAttributes {
            input: Some(Payloads {
                payloads: payloads.iter().map(payload).collect(),
            }),
            ..Default::default()
        };
        Some(HistoryEvent {
            event_id: 1,
            attributes: Some(Attributes::WorkflowExecutionStartedEventAttributes(started)),
            ..Default::default()
        })
    }

    /// A first event written by hand gives the file that its one payload carries, and each other
    /// first event is refused by what it lacks. Rejects a read of the first of several payloads,
    /// and one that takes a payload of another encoding for the file.
    #[test]
    fn a_first_event_gives_the_file_of_its_one_payload() {
        let file = r#"{"path":"/updates/request.json","text":"{\"version\": 0}\n"}"#;
        let read = carried(start(&[("json/plain", file)])).expect("the file decodes");
        let written = serde_json::to_string(&read).expect("the file encodes");
        assert_eq!(written, file);
        let plain = ("json/plain", file);
        for (event, lacks) in [
            (None, "the first event is no start"),
            (Some(HistoryEvent::default()), "the first event is no start"),
            (start(&[]), "the start holds 0 payloads"),
            (start(&[plain, plain]), "the start holds 2 payloads"),
            (
                start(&[("binary/null", "")]),
                "the start's payload is no plain JSON",
            ),
            (
                start(&[("json/plain", r#"{"path":"/updates/request.json"}"#)]),
                "the start's payload: field `text`: missing",
            ),
        ] {
            let refused = carried(event).expect_err(lacks);
            assert!(refused.starts_with(lacks), "{refused}");
        }
    }

    /// The first event of a resumed duty's run, the object with the one field `record`, gives the
    /// file of the request that the record carries, byte for byte the file written here by hand,
    /// also where the record counts four refused answers beside the last three;
    /// and a record that does not read in is refused by what it lacks, a read-out that leaves its
    /// oldest entries out among them, as the start refuses it. Rejects a read-back that
    /// takes a start from a request's file alone, under which every activity of a resumed duty
    /// fails, one whose reader of a record knows no counts, under which those of a duty with such
    /// answers fail, and one that reads a record's `version` and `request` alone, which gives the
    /// request of a record that the start refuses.
    #[test]
    fn a_resumed_dutys_first_event_gives_the_file_that_its_record_carries() {
        let text = r#"{\"version\": 0, \"id\": \"an-id\", \"scope\": \"reports\", \"responsibility\": \"board\", \"target\": \"board\", \"change\": \"Add a row\", \"owner\": \"ada\", \"successor\": \"lin\", \"duty_deadline_seconds\": 5, \"deadline_seconds\": 30, \"result\": \"result.json\"}\n"#;
        let file = format!(r#"{{"path":"/updates/request.json","text":"{text}"}}"#);
        let request = UpdateRequest::parse(serde_json::from_str(&file).expect("the file decodes"));
        let accepted = Record::accept(request.expect("the request reads"), UNIX_EPOCH);
        let accepted = accepted.expect("the acceptance reads");
        let resumed = |record: String| serde_json::json!({ "record": record }).to_string();
        let stranger = Event::Answer {
            name: Ok("noor".to_owned()),
            authority: None,
        };
        let at = UNIX_EPOCH + Duration::from_secs(1);
        let counted = record::task(accepted.clone(), vec![stranger; 4], at).read_out();
        assert!(counted.contains(r#""others": 4"#), "{counted}");
        for whole in [accepted.read_out(), counted].map(resumed) {
            let read = carried(start(&[("json/plain", &whole)])).expect("the record reads in");
            let written = serde_json::to_string(&read).expect("the file encodes");
            assert_eq!(written, file);
        }
        let refused = carried(start(&[("json/plain", r#"{"record":"{}"}"#)]));
        let lacks = "the start's payload: field `version`: missing";
        assert_eq!(refused.expect_err("no record"), lacks);
        let trimmed = resumed(accepted.read_out_within(0));
        let refused = carried(start(&[("json/plain", &trimmed)])).expect_err("entries left out");
        let lacks = "the start's payload: field `left_out`: a checkpoint needs the whole record";
        assert!(refused.starts_with(lacks), "{refused}");
    }

    /// Two calls with no answer are followed by a third, whose answer stands; a refusal of the
    /// server ends the calls at once; and calls that have no answer end at the latest start,
    /// each handed no more time than is left, with none made where none is left. Rejects one
    /// call alone, a refusal tried again, and calls that go on behind the latest start.
    #[test]
    fn a_call_with_no_answer_is_made_again_up_to_the_latest_start() {
        let mut calls = 0;
        let later = Instant::now() + Duration::from_secs(30);
        let lost = || Status::unavailable("the frontend is gone");
        let third = answered(later, |_| {
            calls += 1;
            if calls < 3 {
                Err(lost())
            } else {
                Ok(calls)
            }
        });
        assert_eq!(third, Ok(3));
        let mut calls = 0;
        let refused = answered::<()>(later, |_| {
            calls += 1;
            Err(Status::not_found("no such run"))
        });
        assert!(refused.is_err_and(|why| why.contains("no such run")));
        assert_eq!(calls, 1);
        let (until, mut calls) = (Instant::now() + Duration::from_millis(500), 0);
        let ended = answered::<()>(until, |within| {
            assert!(within <= Duration::from_millis(500), "handed {within:?}");
            calls += 1;
            Err(lost())
        });
        assert!(
            Instant::now() >= until,
            "it ended ahead of the latest start"
        );
        assert!(ended.is_err_and(|why| why.contains("the frontend is gone")));
        assert!((2..=3).contains(&calls), "{calls} calls in 500 ms");
        let none = answered(Instant::now(), |_| -> Result<(), Status> {
            panic!("a call behind the latest start")
        });
        assert!(none.is_err());
    }

    /// A refusal of the server ends the read-back at its one call, with the server's words, for
    /// each code that the client library would try again by its own rule; and a server that is
    /// unavailable once is asked again by the read-back's own loop. The server is one callback in
    /// the place of the network, which counts the calls it gets. Rejects a call that keeps the
    /// library's tries, under which a refusal is asked again up to the latest start and is given
    /// as no answer.
    #[test]
    fn a_servers_refusal_ends_the_read_back_at_its_first_call() {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        let _entered = runtime.enter();
        let asked = |code: Code, refusals: usize| {
            let calls = Arc::new(AtomicUsize::new(0));
            let counted = calls.clone();
            let callback = move |call: GrpcRequest| -> BoxFuture<'static, _> {
                let answer = match call.rpc.as_str() {
                    "GetWorkflowExecutionHistory" => {
                        match counted.fetch_add(1, Ordering::SeqCst) < refusals {
                            true => Err(Status::new(code, "refused by hand")),
                            false => Ok(GrpcSuccessResponse {
                                headers: Default::default(),
                                proto: Vec::new(),
                            }),
                        }
                    }
                    _ => Err(Status::unimplemented("unknown method")),
                };
                Box::pin(std::future::ready(answer))
            };
            let url: Url = "http://localhost:7233".parse().expect("a URL");
            let options = ConnectionOptions::new(url)
                .service_override(CallbackBasedGrpcService {
                    callback: Arc::new(callback),
                })
                .dns_load_balancing(None)
                .build();
            let connection = runtime.block_on(Connection::connect(options));
            let client = Client::new(
                connection.expect("a connection"),
                ClientOptions::new("n").build(),
            );
            let client = client.expect("a client");
            let until = Instant::now() + Duration::from_secs(2);
            let run = WorkflowExecution::default();
            let ended = answered(until, |within| first_event(&client, "n", &run, within));
            (ended, calls.load(Ordering::SeqCst))
        };
        for code in [
            Code::ResourceExhausted,
            Code::Internal,
            Code::Unknown,
            Code::Aborted,
            Code::OutOfRange,
            Code::DataLoss,
        ] {
            let (ended, calls) = asked(code, usize::MAX);
            let why = ended.expect_err("the server refused");
            assert!(why.contains("refused by hand"), "{code:?}: {why}");
            assert!(!why.contains("no answer"), "{code:?}: {why}");
            assert_eq!(calls, 1, "{code:?}");
        }
        assert_eq!(asked(Code::Unavailable, 1), (Ok(None), 2));
    }

    /// A transport's error is no answer whatever its code, and a server's word of the same code
    /// is one. Rejects a retry by the code alone, which tries a refusal again or gives up on a
    /// connection that broke midway.
    #[test]
    fn a_transports_error_is_no_answer_and_a_servers_refusal_is_one() {
        let broken = std::io::Error::from(std::io::ErrorKind::ConnectionReset);
        assert!(unanswered(&Status::from_error(broken.into())));
        assert!(unanswered(&Status::unavailable("no connection")));
        assert!(unanswered(&Status::deadline_exceeded("no answer in 5s")));
        for answer in [
            Status::unknown("the server's own"),
            Status::not_found("no such run"),
            Status::permission_denied("no"),
            Status::resource_exhausted("busy"),
        ] {
            assert!(!unanswered(&answer), "{answer}");
        }
    }
}
