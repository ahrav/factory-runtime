//! What the update commands where its record stops naming a laying that is open (issue 260):
//! histories made by hand and run through the pinned SDK's replayer, with no engine. The commands
//! each history holds are worked by hand from part 4 of the contract: the laying is cancelled, the
//! next version's laying begins behind its end alone, and every other command is as it would be
//! with no laying open. What an engine does behind such a cancel, and the files, stand in
//! `tests/stack/cancelled_laying.rs`.

use std::time::{Duration, SystemTime};

use factory_runtime::workflow::{Activities, TargetUpdate};
use serde_json::{json, Value};
use temporalio_common::protos::temporal::api::common::v1::{
    ActivityType, Payload, Payloads, WorkflowType,
};
use temporalio_common::protos::temporal::api::enums::v1::EventType as Type;
use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;
use temporalio_common::protos::temporal::api::history::v1::*;
use temporalio_common::protos::temporal::api::sdk::v1::WorkflowTaskCompletedMetadata;
use temporalio_common::protos::temporal::api::taskqueue::v1::TaskQueue;
use temporalio_common::protos::temporal::api::update::v1::{Input, Meta, Request};
use temporalio_common::ActivityDefinition;
use temporalio_sdk::workflow_replayer::{WorkflowReplayer, WorkflowReplayerOptions};

/// A JSON value as the engine's one payload.
fn payloads(value: &Value) -> Option<Payloads> {
    let payload = Payload {
        metadata: [("encoding".to_owned(), b"json/plain".to_vec())].into(),
        data: value.to_string().into_bytes(),
        ..Default::default()
    };
    Some(Payloads {
        payloads: vec![payload],
    })
}

/// The history of an update of `ada`'s with the successor `lin`, its duty's deadline 30 seconds
/// and its own 60 behind the start, as an engine would write it.
#[derive(Clone)]
struct Told {
    events: Vec<HistoryEvent>,
    /// The seconds behind the start at which the next event stands.
    at: u64,
}

impl Told {
    /// The start.
    fn started() -> Told {
        Told::of(json!({}))
    }

    /// The start of a request that holds the fields of `more` as well.
    fn of(more: Value) -> Told {
        let mut text = json!({
            "version": 0, "id": "update-7", "scope": "reports", "responsibility": "board",
            "target": "board", "change": "Add a row", "owner": "ada", "successor": "lin",
            "duty_deadline_seconds": 30, "deadline_seconds": 60, "result": "result.json",
        });
        let fields = text.as_object_mut().expect("an object");
        fields.extend(more.as_object().expect("an object").clone());
        let started = WorkflowExecutionStartedEventAttributes {
            workflow_type: Some(WorkflowType {
                name: "TargetUpdate".to_owned(),
            }),
            workflow_id: "update-7".to_owned(),
            original_execution_run_id: "run".to_owned(),
            task_queue: Some(TaskQueue::default()),
            input: payloads(&json!({
                "path": "/updates/request.json", "text": text.to_string(),
            })),
            ..Default::default()
        };
        let mut told = Told {
            events: Vec::new(),
            at: 0,
        };
        let started = Attributes::WorkflowExecutionStartedEventAttributes(started);
        told.push(Type::WorkflowExecutionStarted, started);
        told
    }

    /// The start and a first task at 1 second, which starts both timers and lays for `ada`; with
    /// the laying's event.
    fn laying() -> (Told, i64) {
        let mut told = Told::started();
        told.task(1);
        told.timer("1", 59);
        told.timer("2", 29);
        let laying = told.schedule("1", Activities::assign);
        (told, laying)
    }

    fn push(&mut self, event_type: Type, attributes: Attributes) -> i64 {
        let event_id = self.events.len() as i64 + 1;
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000 + self.at);
        self.events.push(HistoryEvent {
            event_id,
            event_time: Some(time.into()),
            event_type: event_type as i32,
            attributes: Some(attributes),
            ..Default::default()
        });
        event_id
    }

    /// One workflow task, whole, `at` seconds behind the start.
    fn task(&mut self, at: u64) {
        self.at = at;
        let scheduled = Attributes::WorkflowTaskScheduledEventAttributes(Default::default());
        let scheduled_event_id = self.push(Type::WorkflowTaskScheduled, scheduled);
        let started = WorkflowTaskStartedEventAttributes {
            scheduled_event_id,
            ..Default::default()
        };
        let started = Attributes::WorkflowTaskStartedEventAttributes(started);
        let started_event_id = self.push(Type::WorkflowTaskStarted, started);
        // The flag by which the SDK keeps each task's own time on a replay.
        let completed = WorkflowTaskCompletedEventAttributes {
            scheduled_event_id,
            started_event_id,
            sdk_metadata: Some(WorkflowTaskCompletedMetadata {
                core_used_flags: vec![1, 5],
                ..Default::default()
            }),
            ..Default::default()
        };
        let completed = Attributes::WorkflowTaskCompletedEventAttributes(completed);
        self.push(Type::WorkflowTaskCompleted, completed);
    }

    fn timer(&mut self, id: &str, seconds: u64) -> i64 {
        let timer = TimerStartedEventAttributes {
            timer_id: id.to_owned(),
            start_to_fire_timeout: Duration::from_secs(seconds).try_into().ok(),
            ..Default::default()
        };
        let timer = Attributes::TimerStartedEventAttributes(timer);
        self.push(Type::TimerStarted, timer)
    }

    fn fired(&mut self, id: &str, started_event_id: i64) {
        let fired = TimerFiredEventAttributes {
            timer_id: id.to_owned(),
            started_event_id,
        };
        let fired = Attributes::TimerFiredEventAttributes(fired);
        self.push(Type::TimerFired, fired);
    }

    fn schedule<A: ActivityDefinition>(&mut self, id: &str, activity: A) -> i64 {
        let scheduled = ActivityTaskScheduledEventAttributes {
            activity_id: id.to_owned(),
            activity_type: Some(ActivityType {
                name: activity.name().to_owned(),
            }),
            ..Default::default()
        };
        let scheduled = Attributes::ActivityTaskScheduledEventAttributes(scheduled);
        self.push(Type::ActivityTaskScheduled, scheduled)
    }

    /// The start of the attempt that ends next, which the engine writes with that end.
    fn begun(&mut self, scheduled_event_id: i64) -> i64 {
        let started = ActivityTaskStartedEventAttributes {
            scheduled_event_id,
            attempt: 1,
            ..Default::default()
        };
        let started = Attributes::ActivityTaskStartedEventAttributes(started);
        self.push(Type::ActivityTaskStarted, started)
    }

    /// The activity's attempt completes with `result`.
    fn completed(&mut self, scheduled_event_id: i64, result: &Value) {
        let completed = ActivityTaskCompletedEventAttributes {
            started_event_id: self.begun(scheduled_event_id),
            scheduled_event_id,
            result: payloads(result),
            ..Default::default()
        };
        let completed = Attributes::ActivityTaskCompletedEventAttributes(completed);
        self.push(Type::ActivityTaskCompleted, completed);
    }

    /// The install or the application completes with its evidence.
    fn acted(&mut self, scheduled_event_id: i64) {
        self.completed(scheduled_event_id, &json!("/updates/evidence.md"));
    }

    /// The workflow's own command: the activity is to be cancelled.
    fn cancels(&mut self, scheduled_event_id: i64) {
        let asked = ActivityTaskCancelRequestedEventAttributes {
            scheduled_event_id,
            ..Default::default()
        };
        let asked = Attributes::ActivityTaskCancelRequestedEventAttributes(asked);
        self.push(Type::ActivityTaskCancelRequested, asked);
    }

    /// The workflow's own command: a tell to the namespace's allocation.
    fn tells(&mut self) {
        let tell = Default::default();
        let tell = Attributes::SignalExternalWorkflowExecutionInitiatedEventAttributes(tell);
        self.push(Type::SignalExternalWorkflowExecutionInitiated, tell);
    }

    /// The engine's end of an activity that was cancelled with no attempt of it running.
    fn canceled(&mut self, scheduled_event_id: i64) {
        let canceled = ActivityTaskCanceledEventAttributes {
            scheduled_event_id,
            ..Default::default()
        };
        let canceled = Attributes::ActivityTaskCanceledEventAttributes(canceled);
        self.push(Type::ActivityTaskCanceled, canceled);
    }

    /// The attempt of a cancelled activity fails, which the engine tries no more.
    fn failed(&mut self, scheduled_event_id: i64) {
        let failed = ActivityTaskFailedEventAttributes {
            started_event_id: self.begun(scheduled_event_id),
            scheduled_event_id,
            ..Default::default()
        };
        let failed = Attributes::ActivityTaskFailedEventAttributes(failed);
        self.push(Type::ActivityTaskFailed, failed);
    }

    /// The attempt of a cancelled activity passes a bound of its own, as where its worker died.
    fn timed_out(&mut self, scheduled_event_id: i64) {
        let timed_out = ActivityTaskTimedOutEventAttributes {
            started_event_id: self.begun(scheduled_event_id),
            scheduled_event_id,
            ..Default::default()
        };
        let timed_out = Attributes::ActivityTaskTimedOutEventAttributes(timed_out);
        self.push(Type::ActivityTaskTimedOut, timed_out);
    }

    /// An answer in the name `name`, ahead of the task that reads it.
    fn answered(&mut self, name: &str) {
        let signaled = WorkflowExecutionSignaledEventAttributes {
            signal_name: "answer".to_owned(),
            input: payloads(&json!({ "name": name })),
            ..Default::default()
        };
        let signaled = Attributes::WorkflowExecutionSignaledEventAttributes(signaled);
        self.push(Type::WorkflowExecutionSignaled, signaled);
    }

    /// A task at `at` that takes the transfer to `to` which expects `expect`.
    fn transferred(&mut self, at: u64, to: &str, expect: u64) {
        self.task(at);
        let id = format!("transfer-{expect}");
        let meta = Some(Meta {
            update_id: id.clone(),
            ..Default::default()
        });
        let request = Request {
            meta: meta.clone(),
            input: Some(Input {
                name: "transfer".to_owned(),
                args: payloads(&json!({ "to": to, "expect": expect, "token": id })),
                ..Default::default()
            }),
            ..Default::default()
        };
        let accepted = WorkflowExecutionUpdateAcceptedEventAttributes {
            protocol_instance_id: id.clone(),
            accepted_request_message_id: format!("{id}/request"),
            // The task's own scheduling, two events ahead of its completion.
            accepted_request_sequencing_event_id: self.events.len() as i64 - 2,
            accepted_request: Some(request),
        };
        let accepted = Attributes::WorkflowExecutionUpdateAcceptedEventAttributes(accepted);
        let accepted_event_id = self.push(Type::WorkflowExecutionUpdateAccepted, accepted);
        let completed = WorkflowExecutionUpdateCompletedEventAttributes {
            meta,
            accepted_event_id,
            ..Default::default()
        };
        let completed = Attributes::WorkflowExecutionUpdateCompletedEventAttributes(completed);
        self.push(Type::WorkflowExecutionUpdateCompleted, completed);
    }

    /// The workflow's own command in the task that read the reply's end: the update is complete.
    fn ends(&mut self) {
        let completed = Default::default();
        let completed = Attributes::WorkflowExecutionCompletedEventAttributes(completed);
        self.push(Type::WorkflowExecutionCompleted, completed);
    }

    /// Replays the history on this build: the replayer's refusal where a task gives another
    /// command than the events behind it hold.
    async fn replayed(&self) -> Result<(), String> {
        let mut options = WorkflowReplayerOptions::new().build();
        let registered = options.register_workflow::<TargetUpdate>();
        registered.expect("the workflow registers");
        let replayer = WorkflowReplayer::new(options).expect("the replayer starts");
        let history = History {
            events: self.events.clone(),
        };
        let replayed = replayer.replay_workflow(history.into()).await;
        replayed.map(|_| ()).map_err(|refused| refused.to_string())
    }

    async fn replays(&self) {
        if let Err(refused) = self.replayed().await {
            panic!("{refused}");
        }
    }

    async fn is_refused(&self) {
        let refused = self.replayed().await.expect_err("another course replayed");
        assert!(refused.contains("nondeterministic"), "{refused}");
    }
}

/// A transfer over the owner's laying while it waits for its next try: the task cancels the laying
/// and starts the install; the engine ends the laying at once, and the install's return lays for
/// the new holder. Rejects a driver that leaves the laying to the engine's next try, which commands
/// no cancel.
#[tokio::test]
async fn a_transfer_cancels_a_laying_that_waits_for_its_next_try() {
    let (mut told, laying) = Told::laying();
    told.transferred(5, "kai", 1);
    told.cancels(laying);
    let install = told.schedule("2", Activities::install);
    told.canceled(laying);
    told.task(6);
    told.acted(install);
    told.task(7);
    let next = told.schedule("3", Activities::assign);
    told.completed(next, &Value::Null);
    told.task(8);
    told.replays().await;
}

/// The same course of a duty whose request holds `tell`: the transfer's task sends the tell, then
/// cancels the laying, then starts the install, and the task of the install's return sends the
/// next tell ahead of the new holder's laying. Rejects a driver that commands the cancel ahead of
/// the tell, or starts the next laying ahead of either.
#[tokio::test]
async fn a_transfer_of_a_duty_that_tells_cancels_the_laying_behind_the_tell() {
    let mut told = Told::of(json!({ "tell": "allocation" }));
    told.task(1);
    told.timer("1", 59);
    told.timer("2", 29);
    let laying = told.schedule("1", Activities::assign);
    told.tells();
    told.transferred(5, "kai", 1);
    told.tells();
    told.cancels(laying);
    let install = told.schedule("2", Activities::install);
    told.canceled(laying);
    told.task(6);
    told.acted(install);
    told.task(7);
    told.tells();
    told.schedule("3", Activities::assign);
    told.replays().await;
}

/// A transfer over a laying whose attempt is in flight (condition 1 of the ruling): the install
/// returns while the attempt runs and nothing is laid for the new holder; the task of the
/// attempt's end, whichever of its three ends comes, lays for that holder. The same course with
/// the new holder's laying in the task of the install's return does not replay. Rejects a driver
/// that starts the next laying beside a cancelled one.
#[tokio::test]
async fn the_next_laying_begins_behind_the_end_of_a_cancelled_attempt_in_flight() {
    let (mut told, laying) = Told::laying();
    told.transferred(5, "kai", 1);
    told.cancels(laying);
    let install = told.schedule("2", Activities::install);
    told.acted(install);
    told.task(6);
    let mut beside = told.clone();

    let ends: [fn(&mut Told, i64); 3] = [
        |told, laying| told.completed(laying, &Value::Null),
        Told::failed,
        Told::timed_out,
    ];
    for end in ends {
        let mut told = told.clone();
        end(&mut told, laying);
        told.task(9);
        let next = told.schedule("3", Activities::assign);
        told.completed(next, &Value::Null);
        told.task(10);
        told.replays().await;
    }

    beside.schedule("3", Activities::assign);
    beside.completed(laying, &Value::Null);
    beside.task(9);
    beside.is_refused().await;
}

/// The duty's deadline while the next laying waits behind a cancelled one in flight. The successor
/// took version 2 by a transfer, so its laying is bound to the request's deadline, and a transfer
/// to `kai` came over that laying's attempt: `kai`'s laying waits. The duty's timer fires on time,
/// and its task ends the turn of `kai`, who was laid nothing: it starts the install of version 4.
/// The successor's laying under version 4 waits for the attempt of version 2 as `kai`'s did.
/// Rejects a driver that holds a deadline's timer or its task back behind the cancelled laying,
/// and one that started `kai`'s laying at the install's return, whose command stands ahead of the
/// install of version 4.
#[tokio::test]
async fn a_deadline_ends_the_turn_of_a_holder_whose_laying_waits_behind_a_cancelled_one() {
    let mut told = Told::started();
    told.task(1);
    told.timer("1", 59);
    let duty = told.timer("2", 29);
    let first = told.schedule("1", Activities::assign);
    told.completed(first, &Value::Null);
    told.task(2);
    told.transferred(3, "lin", 1);
    let install = told.schedule("2", Activities::install);
    told.acted(install);
    told.task(4);
    let laying = told.schedule("3", Activities::assign);
    told.transferred(20, "kai", 2);
    told.cancels(laying);
    let install = told.schedule("4", Activities::install);
    told.acted(install);
    told.task(21);
    told.at = 30;
    told.fired("2", duty);
    told.task(30);
    let install = told.schedule("5", Activities::install);
    told.acted(install);
    told.task(31);
    told.completed(laying, &Value::Null);
    told.task(40);
    let next = told.schedule("6", Activities::assign);
    told.completed(next, &Value::Null);
    told.task(41);
    told.replays().await;
}

/// The owner's answer over its own open laying: in a later task it cancels the laying and starts
/// the application. In the first task, where the laying and the application start together, the
/// laying is commanded and not cancelled: the next task cancels it, where it is still open.
/// Rejects a driver that cancels a laying in the task that starts it, whose history holds no
/// laying, and one that never cancels such a laying.
#[tokio::test]
async fn an_answer_cancels_the_open_laying_and_not_in_the_task_that_starts_it() {
    let (mut told, laying) = Told::laying();
    told.answered("ada");
    told.task(5);
    told.cancels(laying);
    let apply = told.schedule("2", Activities::apply);
    told.acted(apply);
    told.task(6);
    told.schedule("3", Activities::verify);
    told.completed(laying, &Value::Null);
    told.task(7);
    told.replays().await;

    let mut told = Told::started();
    told.answered("ada");
    told.task(1);
    told.timer("1", 59);
    told.timer("2", 29);
    let laying = told.schedule("1", Activities::assign);
    let apply = told.schedule("2", Activities::apply);
    told.acted(apply);
    told.task(5);
    told.cancels(laying);
    told.schedule("3", Activities::verify);
    told.completed(laying, &Value::Null);
    told.task(6);
    told.replays().await;
}

/// A cancel request of the update over the owner's open laying, taken as the request's deadline
/// (part 6 of the contract): the task that reads it cancels the laying and starts the reply, and
/// the update completes behind the reply. It is so with the laying's attempt in flight to the end,
/// and with the laying ended by the engine at once, ahead of the reply's end, a task that commands
/// nothing. Rejects a reply or an end of the update that waits for the attempt, a driver that
/// leaves such a laying to its tries, and a request that reaches the laying by its token, which
/// ends the update as cancelled with no reply.
#[tokio::test]
async fn a_cancel_request_ends_the_update_with_no_wait_for_the_layings_attempt() {
    let (mut told, laying) = Told::laying();
    let asked = Default::default();
    let asked = Attributes::WorkflowExecutionCancelRequestedEventAttributes(asked);
    told.push(Type::WorkflowExecutionCancelRequested, asked);
    told.task(5);
    told.cancels(laying);
    let reply = told.schedule("2", Activities::reply);
    let mut waiting = told.clone();
    told.completed(reply, &Value::Null);
    told.task(6);
    told.ends();
    told.replays().await;

    waiting.canceled(laying);
    waiting.task(6);
    waiting.completed(reply, &Value::Null);
    waiting.task(7);
    waiting.ends();
    waiting.replays().await;
}

/// The next task cancels a laying that the first task left uncancelled also where that task changes
/// nothing that the record names: it reads the owner's second answer, which is refused, while the
/// application runs. Rejects a driver whose wait such a task does not end, which cancels at the
/// application's end alone and leaves the laying to its tries until then.
#[tokio::test]
async fn a_refused_answer_behind_the_first_task_cancels_the_laying_it_left() {
    let mut told = Told::started();
    told.answered("ada");
    told.task(1);
    told.timer("1", 59);
    told.timer("2", 29);
    let laying = told.schedule("1", Activities::assign);
    let apply = told.schedule("2", Activities::apply);
    told.answered("ada");
    told.task(2);
    told.cancels(laying);
    told.canceled(laying);
    told.task(3);
    told.acted(apply);
    told.task(5);
    told.schedule("3", Activities::verify);
    told.replays().await;
}
