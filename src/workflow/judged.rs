//! The workflow task that judged an answer, by the answer's signal in the update's history.

use std::cell::Cell;
use std::time::SystemTime;

use futures::{Stream, StreamExt};
use temporalio_client::errors::WorkflowInteractionError;
use temporalio_client::{Client, WorkflowFetchHistoryOptions};
use temporalio_common::protos::temporal::api::enums::v1::EventType;
use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;
use temporalio_common::protos::temporal::api::history::v1::HistoryEvent;
use temporalio_common::SignalDefinition;

use super::{json_of, TargetUpdate};
use crate::update::record::{Event, Sent};

/// Reads the history of the update `id` until it holds the answer sent under the signal request
/// `request` and a completed workflow task behind it, and returns that answer in that task. It
/// waits for further events with no bound of its own, and returns none where the history shows that
/// answer and the update's close with no such task between them; a history that ends otherwise is an
/// error. It sets `seen` once it read the answer, so that a caller that gives up the wait knows that
/// the server took it. It reads the run that stands.
pub async fn judged(
    client: &Client,
    id: &str,
    request: &str,
    seen: &Cell<bool>,
) -> Result<Option<Sent>, WorkflowInteractionError> {
    let options = WorkflowFetchHistoryOptions::builder()
        .wait_new_event(true)
        .build();
    let handle = client.get_workflow_handle::<TargetUpdate>(id);
    judged_by(handle.fetch_history(options), request, seen).await
}

/// [`judged`] over the events that `read` gives.
async fn judged_by(
    mut read: impl Stream<Item = Result<HistoryEvent, WorkflowInteractionError>> + Unpin,
    request: &str,
    seen: &Cell<bool>,
) -> Result<Option<Sent>, WorkflowInteractionError> {
    let mut events = Vec::new();
    while let Some(event) = read.next().await {
        let event = event?;
        let sent = seen.get() || signal(&event).is_some_and(|(of, _)| of == request);
        seen.set(sent);
        let kind = event.event_type();
        let closed = event.is_final_wf_execution_event();
        events.push(event);
        if sent && kind == EventType::WorkflowTaskCompleted {
            if let Some(judged) = judged_in(&events, request) {
                return Ok(Some(judged));
            }
        }
        if sent && closed {
            return Ok(None);
        }
    }
    let ended = "the history ended with neither a task behind the answer nor the update's close";
    Err(WorkflowInteractionError::Other(ended.into()))
}

/// The request id of the answer's signal that `event` is, and the answer as its handler reads it.
fn signal(event: &HistoryEvent) -> Option<(&str, Event)> {
    let Some(Attributes::WorkflowExecutionSignaledEventAttributes(signal)) = &event.attributes
    else {
        return None;
    };
    if signal.signal_name != TargetUpdate::answer.name() {
        return None;
    }
    let data = match signal.input.as_ref()?.payloads.as_slice() {
        [payload] => json_of(payload),
        _ => None,
    };
    let answer = Event::answer_of(data.unwrap_or_default());
    Some((&signal.request_id, answer))
}

/// The answer sent under the signal request `request` in the task that judged it, where `events`, a
/// history, holds both. A task reads the signals ahead of its start, so that task is the first
/// completed one that started behind the signal: a signal behind a task's start is the next one's,
/// and a task that failed or timed out judged nothing. Of the completed tasks ahead of it that read an
/// equal answer it gives the last one's start: the engine's clock is never stepped back while the
/// update is open, so where any of them started in the judging task's millisecond, that one did.
fn judged_in(events: &[HistoryEvent], request: &str) -> Option<Sent> {
    let answers = || {
        let answer = |event: &'_ HistoryEvent| Some((event.event_id, signal(event)?.1));
        events.iter().filter_map(answer)
    };
    let sent = |event: &&HistoryEvent| signal(event).is_some_and(|(of, _)| of == request);
    let sent = events.iter().find(sent)?;
    let own = signal(sent)?.1;
    let Event::Answer {
        name: Ok(name),
        authority,
    } = &own
    else {
        return None;
    };
    let sent = sent.event_id;
    let starts = || {
        events.iter().filter_map(|event| match &event.attributes {
            Some(Attributes::WorkflowTaskCompletedEventAttributes(task)) => {
                Some(task.started_event_id)
            }
            _ => None,
        })
    };
    let start = starts().find(|start| *start > sent)?;
    let earlier = starts().filter(|start| *start < sent).max().unwrap_or(0);
    let started = |start: i64| {
        let event = events.iter().rfind(|event| event.event_id == start)?;
        SystemTime::try_from(event.event_time?).ok()
    };
    let read = |(n, _): &(i64, Event)| (earlier..start).contains(n);
    let same: Vec<i64> = answers()
        .filter(|answer| read(answer) && answer.1 == own)
        .map(|(n, _)| n)
        .collect();
    let mut equal = answers().filter(|(n, answer)| *n < earlier && *answer == own);
    let before = match equal.next_back() {
        Some((last, _)) => Some(starts().find(|start| *start > last).and_then(started)?),
        None => None,
    };
    Some(Sent {
        name: name.clone(),
        version: *authority,
        at: started(start)?,
        before,
        read: answers().filter(read).count(),
        of: same.len(),
        ahead: same.iter().filter(|n| **n < sent).count(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::record::{self, verdict_of, LastVersion, Record, Verdict};
    use crate::update::{Request, RequestFile};
    use crate::workflow::json_payload;
    use std::time::{Duration, UNIX_EPOCH};
    use temporalio_common::protos::temporal::api::common::v1::Payloads;
    use temporalio_common::protos::temporal::api::history::v1::{
        WorkflowExecutionSignaledEventAttributes, WorkflowTaskCompletedEventAttributes,
        WorkflowTaskFailedEventAttributes, WorkflowTaskScheduledEventAttributes,
        WorkflowTaskStartedEventAttributes,
    };

    /// An event of a made history: a task scheduled, started, completed or failed, each end by the
    /// number of its start, an answer's signal by its request id and its JSON text, and the engine's
    /// end of the update.
    enum Made {
        Scheduled,
        Started,
        Completed(i64),
        Failed(i64),
        Answer(&'static str, &'static str),
        Terminated,
    }
    use Made::*;

    /// The moment of the event `number` of a made history: the number in seconds behind
    /// 2026-12-21T10:00:00, and 123,456,789 nanoseconds, which an entry states as 123 milliseconds.
    fn at(number: i64) -> SystemTime {
        let since = 1_797_847_200 + u64::try_from(number).unwrap();
        UNIX_EPOCH + Duration::new(since, 123_456_789)
    }

    /// The history of `made`, numbered from 1.
    fn history(made: &[Made]) -> Vec<HistoryEvent> {
        let event = |(n, made): (i64, &Made)| {
            let kind = match made {
                Scheduled => EventType::WorkflowTaskScheduled,
                Started => EventType::WorkflowTaskStarted,
                Completed(_) => EventType::WorkflowTaskCompleted,
                Failed(_) => EventType::WorkflowTaskFailed,
                Answer(..) => EventType::WorkflowExecutionSignaled,
                Terminated => EventType::WorkflowExecutionTerminated,
            };
            let attributes = match made {
                Scheduled => Attributes::WorkflowTaskScheduledEventAttributes(
                    WorkflowTaskScheduledEventAttributes::default(),
                ),
                Started => Attributes::WorkflowTaskStartedEventAttributes(
                    WorkflowTaskStartedEventAttributes::default(),
                ),
                Completed(started_event_id) => Attributes::WorkflowTaskCompletedEventAttributes(
                    WorkflowTaskCompletedEventAttributes {
                        started_event_id: *started_event_id,
                        ..Default::default()
                    },
                ),
                Failed(started_event_id) => Attributes::WorkflowTaskFailedEventAttributes(
                    WorkflowTaskFailedEventAttributes {
                        started_event_id: *started_event_id,
                        ..Default::default()
                    },
                ),
                Answer(request, text) => Attributes::WorkflowExecutionSignaledEventAttributes(
                    WorkflowExecutionSignaledEventAttributes {
                        signal_name: "answer".to_owned(),
                        request_id: (*request).to_owned(),
                        input: Some(Payloads {
                            payloads: vec![json_payload(text.as_bytes().to_vec())],
                        }),
                        ..Default::default()
                    },
                ),
                Terminated => {
                    Attributes::WorkflowExecutionTerminatedEventAttributes(Default::default())
                }
            };
            HistoryEvent {
                event_id: n,
                event_type: kind as i32,
                event_time: Some(at(n).into()),
                attributes: Some(attributes),
                ..Default::default()
            }
        };
        (1..).zip(made).map(event).collect()
    }

    const ADA: &str = r#"{"name":"ada"}"#;

    /// An answer is found in the first completed task that started behind its signal, at that
    /// task's start: behind a completed task; behind a task's start, which the next task judges;
    /// and behind a task that failed, which judged nothing. Ahead of that task's end none is found.
    /// Rejects a command that reads the record as soon as the signal stands, the end of a task that
    /// started ahead of the signal taken for its judgement, and the time of another event.
    #[test]
    fn an_answer_is_judged_by_the_first_completed_task_that_started_behind_its_signal() {
        let judged = |at| {
            Some(Sent {
                name: "ada".to_owned(),
                version: None,
                at,
                before: None,
                read: 1,
                of: 1,
                ahead: 0,
            })
        };
        let behind = [
            Scheduled,
            Started,
            Completed(2),
            Answer("own", ADA),
            Scheduled,
            Started,
            Completed(6),
        ];
        let events = history(&behind);
        assert_eq!(judged_in(&events, "own"), judged(at(6)));
        assert_eq!(judged_in(&events[..6], "own"), None);
        assert_eq!(judged_in(&events, "other"), None);

        let started = [
            Scheduled,
            Started,
            Answer("own", ADA),
            Completed(2),
            Scheduled,
            Started,
            Completed(6),
        ];
        let events = history(&started);
        assert_eq!(judged_in(&events[..4], "own"), None);
        assert_eq!(judged_in(&events, "own"), judged(at(6)));

        let failed = [
            Scheduled,
            Answer("own", ADA),
            Started,
            Failed(3),
            Scheduled,
            Started,
            Completed(6),
        ];
        let events = history(&failed);
        assert_eq!(judged_in(&events[..5], "own"), None);
        assert_eq!(judged_in(&events, "own"), judged(at(6)));
    }

    /// The record of an update of ada's and lin's, whose task at the event `number` read `answers`,
    /// by the record's own steps, read out.
    fn read_out(number: i64, answers: &[&str]) -> (Record, String) {
        let text = r#"{"version": 0, "id": "u-1", "scope": "reports", "responsibility": "board",
            "target": "board", "change": "Add a row", "owner": "ada", "successor": "lin",
            "duty_deadline_seconds": 60, "deadline_seconds": 120, "result": "result.json"}"#;
        let file = RequestFile::new("/r/request.json".into(), text.into());
        let record = Record::accept(Request::parse(file).unwrap(), at(0)).unwrap();
        let answers = answers.iter().map(|text| Event::answer_of(text.as_bytes()));
        let record = record::task(record, answers.collect(), at(number));
        let text = record.read_out();
        (record, text)
    }

    /// The read of a made history: it ends at the judging task and asks for no event behind it; it
    /// tells of a close with no such task only where the history shows the own answer ahead of it; and
    /// a history that ends with neither is an error.
    /// Rejects "it counted for nothing" of an answer that a later task can still read,
    /// and of one that the history does not show. The mark that the answer was read stands where the
    /// history shows it alone, by which a call that was lost tells an answer that the server took.
    #[tokio::test]
    async fn a_history_that_ends_with_no_close_behind_the_answer_tells_of_no_end() {
        let read = async |made: &[Made], request: &str| {
            let events = futures::stream::iter(history(made).into_iter().map(Ok));
            let seen = Cell::new(false);
            let read = judged_by(events, request, &seen).await;
            assert_eq!(seen.get(), request == "own");
            read
        };
        let closed = [Scheduled, Started, Answer("own", ADA), Terminated];
        assert_eq!(read(&closed, "own").await.unwrap(), None);
        assert!(read(&closed, "other").await.is_err());
        assert!(read(&closed[..3], "own").await.is_err());
        let judged = [Answer("own", ADA), Scheduled, Started, Completed(3)];
        let events = history(&judged).into_iter().map(Ok);
        let waits = futures::stream::iter(events).chain(futures::stream::pending());
        let found = judged_by(waits, "own", &Cell::new(false)).await.unwrap();
        assert_eq!(found.map(|sent| sent.at), Some(at(3)));
    }

    /// Answers of equal bytes in one task are told apart by their place: the first counted, and
    /// each later one was refused for the first, beside another name's answer ahead of them and an
    /// equal one in the task before. The record keeps the last three refused, so the second of five
    /// is told as pushed out. Rejects a command that takes another answer's entry for its own.
    #[test]
    fn equal_answers_in_one_task_have_each_its_own_verdict() {
        const LIN: &str = r#"{"name":"lin"}"#;
        let events = history(&[
            Scheduled,
            Answer("earlier", ADA),
            Started,
            Completed(3),
            Answer("lin", LIN),
            Answer("first", ADA),
            Scheduled,
            Answer("second", ADA),
            Answer("third", ADA),
            Answer("fourth", ADA),
            Answer("fifth", ADA),
            Started,
            Completed(12),
        ]);
        let (_, text) = read_out(12, &[LIN, ADA, ADA, ADA, ADA, ADA]);
        let told = |request| {
            let judged = judged_in(&events, request).unwrap();
            assert_eq!((judged.at, judged.read), (at(12), 6), "{request}");
            verdict_of(&text, &judged).unwrap()
        };
        let refused = |reason: &str| Verdict::Refused(reason.to_owned(), None);
        assert_eq!(told("lin"), refused("the duty is ada's"));
        assert_eq!(told("first"), Verdict::Counted);
        let dropped = Verdict::Dropped(vec![(Some("ada".to_owned()), 4)]);
        assert_eq!(told("second"), dropped);
        for later in ["third", "fourth", "fifth"] {
            assert_eq!(told(later), refused("an answer counted already"), "{later}");
        }
    }

    /// A read that reaches the worker behind the task can show a later answer of the same words at
    /// the task's time, judged behind that task's ends (issue 122). The own entry stays the first; once
    /// three further refusals came the same way they have dropped it, and the verdict is told as
    /// unknown. Rejects an answer that was refused read as counted by a later one's entry.
    #[test]
    fn a_later_equal_answer_shown_at_the_tasks_time_is_not_the_own_one() {
        let (record, _) = read_out(2, &[]);
        let mut moved = record;
        moved.transfer("kai", 1, at(3)).unwrap();
        let answer = || Event::answer_of(br#"{"name":"kai"}"#);
        let ended = record::Acted::Completed("/r/evidence.md".into());
        let installed = Event::Installed { number: 1, ended };
        let read = record::task(moved, vec![answer(), installed], at(6));
        let read = record::task(read, vec![answer()], at(6));
        let judged = Sent {
            name: "kai".to_owned(),
            version: None,
            at: at(6),
            before: None,
            read: 1,
            of: 1,
            ahead: 0,
        };
        let moves = "the duty moves to version 2, whose install has not returned";
        let own = Verdict::Refused(moves.to_owned(), None);
        assert_eq!(verdict_of(&read.read_out(), &judged).unwrap(), own);
        assert!(read.read_out().contains("\"counted\""));
        let crowded = record::task(read, vec![answer(), answer(), answer()], at(6));
        let text = crowded.read_out();
        assert!(!text.contains(moves), "the own entry is dropped: {text}");
        assert_eq!(verdict_of(&text, &judged).unwrap(), Verdict::Crowded);
    }

    /// The record of ada's and lin's update whose duty moved to kai and is moving back to ada under
    /// version 3, whose install is open.
    fn moving_back_to_ada() -> Record {
        let (mut record, _) = read_out(1, &[]);
        record.transfer("kai", 1, at(2)).unwrap();
        let mut record = record::task(record, vec![installed(1)], at(3));
        record.transfer("ada", 2, at(4)).unwrap();
        record
    }

    /// The version that stands in [`moving_back_to_ada`], beside a refusal of ada's, who held the first,
    /// with its moment as the read-out writes it, to the millisecond.
    fn adas_again() -> Option<LastVersion> {
        Some(LastVersion {
            holder: Some("ada".to_owned()),
            cause: "transfer",
            at: at(4) - Duration::from_nanos(456_789),
        })
    }

    /// The return of the install of the entry `number`.
    fn installed(number: usize) -> Event {
        let ended = record::Acted::Completed("/r/evidence.md".into());
        Event::Installed { number, ended }
    }

    /// An answer in the name `name` that names version 3.
    fn under_3(name: &str) -> Event {
        Event::Answer {
            name: Ok(name.to_owned()),
            authority: Some(3),
        }
    }

    /// The verdict by `text` of the answer [`under_3`] in `name`, the one that the task at 6 read.
    fn told_at_6(text: &str, name: &str) -> Verdict {
        let judged = Sent {
            name: name.to_owned(),
            version: Some(3),
            at: at(6),
            before: None,
            read: 1,
            of: 1,
            ahead: 0,
        };
        verdict_of(text, &judged).unwrap()
    }

    /// Behind a task that read one answer, three refused ones at its time leave the verdict unknown
    /// where they are of its own group alone. Ada holds the duty again behind kai, so a counted answer
    /// of hers stays counted beside three of kai's and beside three of names that never held it; one
    /// of such a name is pushed out by three others'. A read-out that does not tell the groups, its
    /// cap having left versions out, its versions in a later build's word or its request in no form,
    /// still gives a verdict, and there each refused entry counts. This case and the one ahead of it
    /// reject three wrong builds: refused entries counted in every group, which fails the first two
    /// rows; those of the answer's name and version alone, which fails the third; and no such count,
    /// which fails the third and the case ahead.
    #[test]
    fn only_refusals_of_the_answers_own_group_can_have_pushed_it_out() {
        let record = record::task(moving_back_to_ada(), vec![installed(2)], at(5));
        let shown = |own: &str, behind: [&str; 3]| {
            let read = record::task(record.clone(), vec![under_3(own)], at(6));
            record::task(read, behind.map(under_3).to_vec(), at(6)).read_out()
        };
        for (own, behind, expected) in [
            ("ada", ["kai", "kai", "kai"], Verdict::Counted),
            ("ada", ["rue", "sol", "tia"], Verdict::Counted),
            ("rue", ["sol", "tia", "uma"], Verdict::Crowded),
        ] {
            let told = told_at_6(&shown(own, behind), own);
            assert_eq!(told, expected, "{own}'s, with {behind:?} behind it");
        }
        let text = shown("ada", ["kai", "kai", "kai"]);
        for (member, other) in [
            (
                "\"versions\": [",
                "\"left_out\": {\"versions\": 1}, \"versions\": [",
            ),
            ("\"cause\": \"accepted\"", "\"cause\": \"later\""),
            ("\"request\": {", "\"request\": {\"later\": 0,"),
        ] {
            let untold = text.replacen(member, other, 1);
            assert_ne!(untold, text);
            assert_eq!(told_at_6(&untold, "ada"), Verdict::Crowded, "{other}");
        }
    }

    /// A cap leaves out the oldest entries of `answers`, so those of the task's time stand whole only
    /// behind an older one. The task refused ada's answer, and three of kai's and one of hers of the
    /// same words, which counted, came behind it at its time: with one to four of the five left out,
    /// the own entry is among those and the verdict is told as left out. With one entry of an earlier
    /// task left out and one standing, the verdict is the whole read-out's, also that of an answer
    /// that counted with nothing behind it, and of one whose entry three refusals of a later task
    /// dropped, the fourth refused of ada's group. Rejects four wrong builds: the own entry looked for in
    /// what stands, which reads the later one as counted with two to four left out; an end only where
    /// more entries stand than the task read, which reads it so with four; no verdict from any
    /// read-out that left answers out, which fails the last three; and none from one in which the own
    /// entry does not stand, which fails the last.
    #[test]
    fn a_read_out_that_can_have_left_the_own_entry_out_gives_no_verdict() {
        let capped = |record: &Record, left: u64| {
            let within = |cap| record.read_out_within(cap);
            let leaves = |text: &String| {
                let read: serde_json::Value = serde_json::from_str(text).unwrap();
                read["left_out"]["answers"] == left
            };
            let caps = (0..2 * record.read_out().len()).rev();
            caps.map(within).find(leaves).expect("such a cap")
        };
        let refused_then_counted = |record| {
            let read = record::task(record, vec![under_3("ada"), installed(2)], at(6));
            let behind = ["kai", "kai", "kai", "ada"].map(under_3).to_vec();
            record::task(read, behind, at(6))
        };
        let moves = "the duty moves to version 3, whose install has not returned";
        let refused = || Verdict::Refused(moves.to_owned(), adas_again());
        let shown = refused_then_counted(moving_back_to_ada());
        assert_eq!(told_at_6(&shown.read_out(), "ada"), refused());
        let left = [1, 2, 3, 4];
        let told = left.map(|left| told_at_6(&capped(&shown, left), "ada"));
        assert_eq!(told, left.map(|_| Verdict::LeftOut), "{left:?} left out");

        let earlier = ["rue", "sol"].map(under_3).to_vec();
        let record = record::task(moving_back_to_ada(), earlier, at(5));
        let shown = refused_then_counted(record.clone());
        assert_eq!(told_at_6(&capped(&shown, 1), "ada"), refused());
        let returned = record::task(record.clone(), vec![installed(2)], at(5));
        let shown = record::task(returned, vec![under_3("ada")], at(6));
        assert_eq!(told_at_6(&capped(&shown, 1), "ada"), Verdict::Counted);

        let read = record::task(record, vec![under_3("ada")], at(6));
        let shown = record::task(read, ["ada"; 3].map(under_3).to_vec(), at(7));
        let dropped = || Verdict::Dropped(vec![(Some("ada".to_owned()), 4)]);
        assert_eq!(told_at_6(&shown.read_out(), "ada"), dropped());
        assert_eq!(told_at_6(&capped(&shown, 1), "ada"), dropped());
    }

    /// Two completed tasks of one update each read an answer, the first ada's at its start and the
    /// second one a made while behind it. Where both starts stand in one millisecond and the first read
    /// an answer of the later one's name and version, no verdict is read of the later one: neither
    /// `counted` where the first task counted its answer and the second refused the equal one, nor the
    /// refusal where an install returned to the first task and let the later one count. Rejects the head as it stood ahead of
    /// this rule, which takes the first task's entry for the later answer's in both. The earlier answer
    /// keeps its verdict in both, which rejects no verdict for whatever shares a moment. The others
    /// are told by their entries. Starts 600 microseconds and one millisecond apart, each across a
    /// millisecond's end, reject two starts held apart by a distance, or by the second. An answer of
    /// another name, one of ada's under a version and none at all in the first task reject a look at the
    /// tasks' times alone, and the second of them one at the names alone as well.
    #[test]
    fn an_equal_answer_of_an_earlier_task_of_the_same_millisecond_leaves_no_verdict() {
        const KAI: &str = r#"{"name":"kai"}"#;
        const UNDER_1: &str = r#"{"name":"ada","authority":1}"#;
        const UNDER_3: &str = r#"{"name":"ada","authority":3}"#;
        let refused = |reason: &str| Verdict::Refused(reason.to_owned(), None);
        let already = || refused("an answer counted already");
        let moves = || {
            let moves = "the duty moves to version 3, whose install has not returned";
            Verdict::Refused(moves.to_owned(), adas_again())
        };
        let (held, _) = read_out(1, &[]);
        let back = moving_back_to_ada();
        let start = at(6);
        let told = |record: &Record, first: Option<&'static str>, ends, own, apart| {
            let behind = start + Duration::from_micros(apart);
            let made = [
                first.map_or(Scheduled, |text| Answer("earlier", text)),
                Started,
                Completed(2),
                Answer("later", own),
                Started,
                Completed(5),
            ];
            let mut events = history(&made);
            events[1].event_time = Some(start.into());
            events[4].event_time = Some(behind.into());
            let read = |text: &str| Event::answer_of(text.as_bytes());
            let first = first.map(read).into_iter().chain(ends).collect();
            let record = record::task(record.clone(), first, start);
            let text = record::task(record, vec![read(own)], behind).read_out();
            let of = |events, request| {
                let judged = judged_in(events, request)?;
                Some(verdict_of(&text, &judged).unwrap())
            };
            (of(&events[..3], "earlier"), of(&events, "later").unwrap())
        };
        let counted = || Some(Verdict::Counted);
        let two = |apart| told(&held, Some(ADA), None, ADA, apart);
        assert_eq!(two(500), (counted(), Verdict::Shared));
        assert_eq!(two(600), (counted(), already()));
        assert_eq!(two(1000), (counted(), already()));
        let mirror = |apart| told(&back, Some(UNDER_3), Some(installed(2)), UNDER_3, apart);
        assert_eq!(mirror(500), (Some(moves()), Verdict::Shared));
        assert_eq!(mirror(600), (Some(moves()), Verdict::Counted));
        assert_eq!(mirror(1000), (Some(moves()), Verdict::Counted));

        let another = told(&held, Some(KAI), None, ADA, 500);
        let kais = Some(refused("the duty is ada's"));
        assert_eq!(another, (kais, Verdict::Counted));
        let under_1 = told(&held, Some(UNDER_1), None, ADA, 500);
        assert_eq!(under_1, (counted(), already()));
        assert_eq!(told(&held, None, None, ADA, 500), (None, Verdict::Counted));
    }
}
