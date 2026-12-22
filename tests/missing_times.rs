//! A history whose start or whose workflow task carries no time, made by hand and run through the
//! pinned SDK's replayer: no engine takes part. The commands a history holds are worked by hand
//! from the contract: a deadline counts from the update's start time, so a start with no time
//! leaves no time to a deadline.

use factory_runtime::workflow::DashboardUpdate;
use serde_json::json;
use std::time::SystemTime;
use temporalio_common::protos::temporal::api::common::v1::WorkflowType;
use temporalio_common::protos::temporal::api::common::v1::{ActivityType, Payload, Payloads};
use temporalio_common::protos::temporal::api::enums::v1::EventType;
use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;
use temporalio_common::protos::temporal::api::history::v1::*;
use temporalio_common::protos::temporal::api::taskqueue::v1::TaskQueue;
use temporalio_sdk::workflow_replayer::{WorkflowReplayer, WorkflowReplayerOptions};

/// The update's first task over a request with 30 seconds to its duty's deadline and 60 to its
/// own, with the times of its start and of its task, and behind it, where `replied` holds, the
/// task's completion and the one command it gave, the reply's scheduling.
fn first_task(start: Option<SystemTime>, task: Option<SystemTime>, replied: bool) -> History {
    let text = json!({
        "version": 0, "id": "update-7", "scope": "reports", "responsibility": "board",
        "target": "board", "change": "Add a row", "owner": "ada", "successor": "lin",
        "duty_deadline_seconds": 30, "deadline_seconds": 60, "result": "result.json",
    });
    let carried = json!({ "path": "/updates/request.json", "text": text.to_string() });
    let input = Payload {
        metadata: [("encoding".to_owned(), b"json/plain".to_vec())].into(),
        data: carried.to_string().into_bytes(),
        ..Default::default()
    };
    let started = WorkflowExecutionStartedEventAttributes {
        workflow_type: Some(WorkflowType {
            name: "DashboardUpdate".to_owned(),
        }),
        workflow_id: "update-7".to_owned(),
        original_execution_run_id: "run".to_owned(),
        task_queue: Some(TaskQueue::default()),
        input: Some(Payloads {
            payloads: vec![input],
        }),
        ..Default::default()
    };
    let completed = WorkflowTaskCompletedEventAttributes {
        scheduled_event_id: 2,
        started_event_id: 3,
        ..Default::default()
    };
    let reply = ActivityTaskScheduledEventAttributes {
        activity_id: "1".to_owned(),
        activity_type: Some(ActivityType {
            name: "Activities::reply".to_owned(),
        }),
        workflow_task_completed_event_id: 4,
        ..Default::default()
    };
    let task_started = WorkflowTaskStartedEventAttributes {
        scheduled_event_id: 2,
        ..Default::default()
    };
    use EventType as Type;
    let mut events = vec![
        (
            Type::WorkflowExecutionStarted,
            start,
            Attributes::WorkflowExecutionStartedEventAttributes(started),
        ),
        (
            Type::WorkflowTaskScheduled,
            task,
            Attributes::WorkflowTaskScheduledEventAttributes(Default::default()),
        ),
        (
            Type::WorkflowTaskStarted,
            task,
            Attributes::WorkflowTaskStartedEventAttributes(task_started),
        ),
    ];
    if replied {
        events.push((
            Type::WorkflowTaskCompleted,
            task,
            Attributes::WorkflowTaskCompletedEventAttributes(completed),
        ));
        events.push((
            Type::ActivityTaskScheduled,
            task,
            Attributes::ActivityTaskScheduledEventAttributes(reply),
        ));
    }
    let events = (1..)
        .zip(events)
        .map(|(event_id, (event_type, at, attributes))| HistoryEvent {
            event_id,
            event_time: at.map(Into::into),
            event_type: event_type as i32,
            attributes: Some(attributes),
            ..Default::default()
        });
    History {
        events: events.collect(),
    }
}

/// Neither missing time grants a window (issue #33's round 2, C8). The SDK refuses a task whose
/// start carries no time ahead of the workflow's code. An update whose start carries no time ends
/// in its first task: that task's one command is the reply's, with no timer and no instruction
/// laid. The last history says that the replayer tells the two apart: with both times recorded
/// the task opens the duty, and the reply's command does not replay. Rejects an update that reads
/// a missing start as its task's time, whose deadlines then stand 30 and 60 seconds on.
#[tokio::test]
async fn a_task_or_a_start_with_no_time_grants_no_window() {
    let mut options = WorkflowReplayerOptions::new().build();
    let registered = options.register_workflow::<DashboardUpdate>();
    registered.expect("the workflow registers");
    let replayer = WorkflowReplayer::new(options).expect("the replayer starts");
    let replayed = |history: History| replayer.replay_workflow(history.into());
    let at = Some(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_800_000_000));

    let refused = replayed(first_task(at, None, false)).await;
    let refused = refused.expect_err("a task with no time").to_string();
    let words = "Workflow task started event must contain timestamp";
    assert!(refused.contains(words), "{refused}");

    let ended = replayed(first_task(None, at, true)).await;
    ended.expect("a start with no time gives the reply alone");

    let opened = replayed(first_task(at, at, true)).await;
    let opened = opened.expect_err("a start with its time opens the duty");
    assert!(opened.to_string().contains("nondeterministic"), "{opened}");
}
