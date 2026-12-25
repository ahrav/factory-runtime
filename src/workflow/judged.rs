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
    use crate::update::{rfc3339, Holding, Request, RequestFile};
    use crate::workflow::json_payload;
    use std::collections::{BTreeMap, HashSet};
    use std::fmt;
    use std::mem::{discriminant, Discriminant};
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
    #[derive(Clone, Copy)]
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

    /// The record of the update of a request whose text holds `pair`, as the acceptance leaves it.
    fn accepted(pair: &str) -> Record {
        let text = format!(
            r#"{{"version": 0, "id": "u-1", "scope": "reports", "responsibility": "board",
                "target": "board", "change": "Add a row", {pair} "duty_deadline_seconds": 60,
                "deadline_seconds": 120, "result": "result.json"}}"#
        );
        let file = RequestFile::new("/r/request.json".into(), text);
        Record::accept(Request::parse(file).unwrap(), at(0)).unwrap()
    }

    /// The record of an update of ada's and lin's, whose task at the event `number` read `answers`,
    /// by the record's own steps, read out.
    fn read_out(number: i64, answers: &[&str]) -> (Record, String) {
        let record = accepted(r#""owner": "ada", "successor": "lin","#);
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

    /// The answers that the courses of [`every_course_gives_the_records_own_verdict_or_none`] are made
    /// of: ada, who holds the duty at the acceptance, kai, to whom it moves, and a stranger, each with
    /// no version and under 1, 2 and 3.
    const WORDS: [&str; 12] = [
        r#"{"name":"ada"}"#,
        r#"{"name":"ada","authority":1}"#,
        r#"{"name":"ada","authority":2}"#,
        r#"{"name":"ada","authority":3}"#,
        r#"{"name":"kai"}"#,
        r#"{"name":"kai","authority":1}"#,
        r#"{"name":"kai","authority":2}"#,
        r#"{"name":"kai","authority":3}"#,
        r#"{"name":"rue"}"#,
        r#"{"name":"rue","authority":1}"#,
        r#"{"name":"rue","authority":2}"#,
        r#"{"name":"rue","authority":3}"#,
    ];

    /// When a course's task starts: so many microseconds behind the last one, or at the duty's
    /// deadline. `Joined` is two tasks that the update takes as one, two seconds behind the last one,
    /// as one that began under a build ahead of issue 236 can: the first started a second earlier,
    /// read the first answer alone and left no command. `Shown` is no task: a read hands the answers
    /// and the end that reached the update behind its last task to the workflow at that task's time
    /// (issue 122).
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Start {
        Behind(u64),
        Deadline,
        Joined,
        Shown,
    }

    /// What a course's task takes beside its answers: nothing; the end of the action that is open or
    /// of the address's resolution; a transfer to the one of ada and kai who does not hold the duty;
    /// and, in the tasks ahead of the first answer alone, the end of the laying, a cancel request, and
    /// the start of the workflow that resumes the duty.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Taken {
        Nothing,
        Return,
        Transfer,
        Laid,
        Cancel,
        Resume,
    }
    use Start::{Behind, Deadline, Joined, Shown};
    use Taken::{Cancel, Laid, Nothing, Resume, Return, Transfer};

    /// One task of a course: its start, its answers, each an `x` or a `y` for one of the course's two
    /// words, and what it takes beside them.
    type Play = (Start, &'static str, Taken);

    /// Each play of one of `starts`, one of `answers` and one of `taken`.
    fn plays(starts: &[Start], answers: &[&'static str], taken: &[Taken]) -> Vec<Play> {
        let mut plays = Vec::new();
        for start in starts {
            for answers in answers {
                plays.extend(taken.iter().map(|taken| (*start, *answers, *taken)));
            }
        }
        plays
    }

    const SECOND: Duration = Duration::from_secs(1);

    /// The request id of a course's answer `n` is the first `n + 1` of these letters.
    const IDS: &str = "abcdefghijklmnopqrstuvwxyz";

    /// An answer of a course: its place in [`WORDS`]; the number of its task; itself in that task by
    /// the made history, or none where a read alone showed it; its entry as the record's step wrote
    /// it; and whether its name has a group of its own, by the rule of the contract's part 11: a
    /// version that names it stands at an earlier millisecond, or is the first of the request's pair.
    #[derive(Clone)]
    struct Judged {
        word: usize,
        task: usize,
        sent: Option<Sent>,
        entry: serde_json::Value,
        held: bool,
    }

    /// A course: the record behind its tasks and the last one's time; the made history, with the place
    /// and the time of each task's start; the plays, each with its time, and the two words; and the
    /// answers in the order of their judging, with the places of those whose entries stand.
    #[derive(Clone)]
    struct Course {
        record: Record,
        time: SystemTime,
        made: Vec<Made>,
        starts: Vec<(usize, SystemTime)>,
        plays: Vec<(SystemTime, Play)>,
        words: [usize; 2],
        answers: Vec<Judged>,
        kept: Vec<usize>,
    }

    fn read(text: &str) -> serde_json::Value {
        serde_json::from_str(text).unwrap()
    }

    impl Judged {
        /// The moment of its entry.
        fn at(&self) -> &str {
            self.entry["at"].as_str().unwrap()
        }

        /// The start of its task, by the history, as an entry states it.
        fn started(&self) -> Option<String> {
            self.sent.as_ref().map(|sent| rfc3339(sent.at))
        }

        /// The record's reason, where it was refused.
        fn reason(&self) -> Option<&str> {
            self.entry["reason"].as_str()
        }

        /// Whether it was refused, and in the group of `other`: its name's own, or that of all others.
        fn refused_beside(&self, other: &Judged) -> bool {
            let group = |answer: &Judged| answer.held.then_some(answer.word / 4);
            self.reason().is_some() && group(self) == group(other)
        }

        /// Whether `told` is the record's verdict of it, with the record's reason.
        fn is(&self, told: &Verdict) -> bool {
            match told {
                Verdict::Counted => self.reason().is_none(),
                Verdict::Refused(reason, _) => self.reason() == Some(reason),
                _ => false,
            }
        }
    }

    impl Course {
        /// The course of a request with `pair`, behind a task for each of `taken`, a second apart.
        fn of(pair: &str, taken: &[Taken]) -> Course {
            let start = Course {
                record: accepted(pair),
                time: at(0),
                made: Vec::new(),
                starts: Vec::new(),
                plays: Vec::new(),
                words: [0; 2],
                answers: Vec::new(),
                kept: Vec::new(),
            };
            let then = |course: Course, taken: &Taken| course.then((Behind(1_000_000), "", *taken));
            taken.iter().try_fold(start, then).expect("such a task")
        }

        /// The event that `taken` stands for, or none where the record waits for no such event.
        fn event(&self, taken: Taken) -> Option<Event> {
            use record::{Acted, Laying, Open, Read, Reading};
            if taken == Transfer {
                let kais = self.record.holder() == Some("kai");
                let to = if kais { "ada" } else { "kai" }.to_owned();
                let expect = self.record.version();
                let taken = self.record.refusal(&to, expect).is_none();
                return taken.then_some(Event::Transfer { to, expect });
            }
            let evidence = || "/r/evidence.md".into();
            let event = |open| match (taken, open) {
                (Cancel, _) => Some(Event::Cancelled),
                (Laid, Open::Lay { name, version }) => {
                    let ended = Laying::Laid;
                    let laid = Event::Laid {
                        name,
                        version,
                        ended,
                    };
                    Some(laid)
                }
                (Return, Open::Install { number, .. }) => Some(installed(number)),
                (Return, Open::Apply { number, .. }) => {
                    let ended = Acted::Completed(evidence());
                    Some(Event::Applied { number, ended })
                }
                (Return, Open::Verify { number, .. }) => {
                    let ended = Read::Passed(Reading {
                        evidence: evidence(),
                        revision: None,
                        found: Some("present".to_owned()),
                    });
                    Some(Event::Verified { number, ended })
                }
                (Return, Open::Resolve) => Some(Event::Resolved(Ok(Holding {
                    owner: "ada".to_owned(),
                    successor: "kai".to_owned(),
                }))),
                _ => None,
            };
            record::open(&self.record).into_iter().find_map(event)
        }

        /// The course with `play` behind it, or none where the update takes no such task. The record
        /// takes the task whole, by [`record::task`]. The record's own verdict of each answer is the
        /// last entry behind [`record::transition`] of that answer, one at a time from the record ahead
        /// of the task, so the second of two equal answers has one of its own and no choice of
        /// [`verdict_of`] is in it. Both ways leave the same entries, which is asserted.
        fn then(&self, play: Play) -> Option<Course> {
            let (start, answers, taken) = play;
            let mut next = self.clone();
            next.time = match start {
                Behind(micros) => self.time + Duration::from_micros(micros),
                Deadline => Some(at(60)).filter(|due| *due > self.time)?,
                Joined => self.time + 2 * SECOND,
                // A transfer is an update of the engine, which reaches a workflow in a task alone.
                Shown if taken == Transfer => return None,
                Shown => self.time,
            };
            next.plays.push((next.time, play));
            let mut events = Vec::new();
            match taken {
                Nothing => {}
                Resume => {
                    next.record = next.record.resume(next.time).unwrap();
                    (next.made, next.starts) = (Vec::new(), Vec::new());
                }
                _ => events.push(self.event(taken)?),
            }
            let word = |letter| self.words[usize::from(letter == b'y')];
            let words: Vec<usize> = answers.bytes().map(word).collect();
            let answer = |word: &usize| Event::answer_of(WORDS[*word].as_bytes());
            if start == Joined {
                let alone = vec![answer(words.first()?)];
                let alone = record::task(self.record.clone(), alone, next.time - SECOND);
                if record::open(&alone) != record::open(&self.record) {
                    return None;
                }
            }
            let mut stepped = next.record.clone();
            for (n, word) in words.iter().enumerate() {
                stepped = record::transition(stepped, &answer(word), next.time);
                let second = start == Joined && n > 0;
                let task = 2 * self.plays.len() + usize::from(second);
                next.enter(*word, task, &read(&stepped.read_out()));
            }
            events.splice(0..0, words.iter().map(answer));
            next.record = record::task(next.record, events, next.time);
            assert!(next.stands_in(&read(&next.record.read_out())), "{next}");
            next.tell(start, &words);
            Some(next)
        }

        /// Enters the answer `word` of the task `task`, which the record just judged, by `shown`, the
        /// read-out behind that step. Where the step dropped an entry, it was the earliest refused one
        /// of the answer's group: the entries that stand are held to that.
        fn enter(&mut self, word: usize, task: usize, shown: &serde_json::Value) {
            let entries = shown["answers"].as_array().unwrap();
            let entry = entries.last().unwrap().clone();
            let paired = self.record.request().pair().is_some();
            let ahead = |version: &serde_json::Value| {
                paired && version["version"] == 1 || version["at"].as_str() < entry["at"].as_str()
            };
            let mut versions = shown["versions"].as_array().into_iter().flatten();
            let held = versions.any(|version| version["holder"] == entry["name"] && ahead(version));
            let own = Judged {
                word,
                task,
                sent: None,
                entry,
                held,
            };
            if entries.len() == self.kept.len() {
                let beside = |n: &usize| self.answers[*n].refused_beside(&own);
                self.kept.remove(self.kept.iter().position(beside).unwrap());
            }
            self.kept.push(self.answers.len());
            self.answers.push(own);
            assert!(self.stands_in(shown), "{self}");
        }

        /// Whether the entries of `shown`, a read-out, are those of the answers kept.
        fn stands_in(&self, shown: &serde_json::Value) -> bool {
            let kept = self.kept.iter().map(|n| &self.answers[*n].entry);
            kept.eq(shown["answers"].as_array().into_iter().flatten())
        }

        /// Writes the task that read the last answers, `words`, into the history, and reads each of them
        /// in it by [`judged_in`]. Where the task starts within a millisecond of the last one, its
        /// answers reached the server ahead of that one's end.
        fn tell(&mut self, start: Start, words: &[usize]) {
            if start == Shown {
                return;
            }
            let first = self.answers.len() - words.len();
            let answer = |(n, word): (usize, &usize)| Answer(&IDS[..=n], WORDS[*word]);
            let mut signals: Vec<Made> = (first..).zip(words).map(answer).collect();
            if start == Joined {
                let behind = signals.split_off(1);
                self.write(signals, 0, self.time - SECOND);
                signals = behind;
            }
            let close = matches!(start, Behind(..=1_000)) && !self.made.is_empty();
            self.write(signals, usize::from(close), self.time);
            let mut events = history(&self.made);
            for (n, time) in &self.starts {
                events[*n].event_time = Some((*time).into());
            }
            for (n, answer) in self.answers.iter_mut().enumerate().skip(first) {
                answer.sent = Some(judged_in(&events, &IDS[..=n]).unwrap());
            }
        }

        /// Writes a completed task that started at `time` behind the history, and the signals of its
        /// answers ahead of the last `ahead` events.
        fn write(&mut self, signals: Vec<Made>, ahead: usize, time: SystemTime) {
            let place = self.made.len() - ahead;
            self.made.splice(place..place, signals);
            let started = self.made.len() + 1;
            self.starts.push((started, time));
            let ended = Completed(i64::try_from(started).unwrap() + 1);
            self.made.extend([Scheduled, Started, ended]);
        }
    }

    /// A course in lines by which a reader makes it again: each task's moment and its time behind the
    /// acceptance, how it starts, its answers and what it takes beside them.
    impl fmt::Display for Course {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            for (time, (start, answers, taken)) in &self.plays {
                let since = time.duration_since(at(0)).unwrap();
                write!(f, "\n  {} (+{since:?}, {start:?})", rfc3339(*time))?;
                for letter in answers.bytes() {
                    let word = self.words[usize::from(letter == b'y')];
                    write!(f, " {}", WORDS[word])?;
                }
                write!(f, " {taken:?}")?;
            }
            Ok(())
        }
    }

    /// The states whose verdict the walk leaves out, each of one condition of [`left_out`]. In each the
    /// command reads the entry of an equal answer that stands at its own answer's moment. The first two
    /// are the limits that the decision's file states, and they stand. The other two are defects of
    /// [`verdict_of`] at the commit that this case came with: the walk met them, the maintainers hold
    /// them, and the repair of one takes its state out here.
    const EIGHT_MET: &str =
        "limit: eight or more answers met inside the task and the read behind it";
    const LATER_COUNTED: &str = "limit: an equal answer of a later task of the millisecond counted";
    const DROPPED_HIDES: &str = "defect: an entry that the group dropped hides an answer behind it";
    const JOINED_EQUAL: &str = "defect: a task taken with the next one read an equal answer";

    /// The state by which the walk leaves out the verdict `told` of the answer `n` of `course`, where
    /// it is in one. In the first three an answer of the same words was judged behind the task at its
    /// moment. [`EIGHT_MET`]: eight or more answers were judged at that moment by the task and behind
    /// it. [`LATER_COUNTED`]: a later completed task of the millisecond counted the equal answer, and
    /// later refusals of the group dropped the own entry. [`DROPPED_HIDES`] is the rest, with fewer than
    /// eight: the entry of the answer, or of an equal one of its task, was dropped, and the later one
    /// stands in its place, so its verdict is told, or the places shift by it. In [`JOINED_EQUAL`] an
    /// earlier task read the equal answer, which the history puts at another millisecond and the record
    /// took at this one, and its entry stands: `stand` is the places of the answers whose entries the
    /// read-out holds.
    fn left_out(
        course: &Course,
        stand: &[usize],
        n: usize,
        told: &Verdict,
    ) -> Option<&'static str> {
        let own = &course.answers[n];
        let moment = own.started()?;
        let shifts = matches!(told, Verdict::Dropped(_) | Verdict::Elsewhere);
        let answers = || course.answers.iter().enumerate();
        let equal = |other: &Judged| other.word == own.word && other.at() == moment;
        let reads = |other: &Judged| equal(other) && (shifts || other.is(told));
        let behind = |other: &Judged| other.task > own.task && other.at() == moment;
        let dropped = |n: usize| !course.kept.contains(&n);
        let met = answers().filter(|(_, other)| other.task == own.task || behind(other));
        let gone = |(n, other): (usize, &Judged)| {
            other.task == own.task && other.word == own.word && dropped(n)
        };
        let joined = |(n, other): (usize, &Judged)| {
            let elsewhere = other.started().is_some_and(|start| start != moment);
            other.task < own.task && reads(other) && elsewhere && stand.contains(&n)
        };
        let later = answers().find(|(_, other)| behind(other) && reads(other));
        match later {
            Some(_) if met.count() >= 8 => Some(EIGHT_MET),
            Some((_, later)) if dropped(n) && *told == Verdict::Counted && later.sent.is_some() => {
                Some(LATER_COUNTED)
            }
            Some(_) if answers().any(gone) => Some(DROPPED_HIDES),
            _ => answers().any(joined).then_some(JOINED_EQUAL),
        }
    }

    /// What the walk met: how many courses, reads of a record and verdicts, which kinds of verdict, and
    /// how many verdicts it left out by each state.
    #[derive(Default)]
    struct Met {
        courses: usize,
        reads: usize,
        verdicts: usize,
        kinds: HashSet<Discriminant<Verdict>>,
        left_out: BTreeMap<&'static str, usize>,
        turns: [usize; 4],
    }

    impl Met {
        /// Walks the courses that `course` begins: with each play of the first of `levels` behind it,
        /// and from each of those on by the rest. A level is its plays and a number that thins them:
        /// every so many-th play is taken, from one play further on than behind the course before. A
        /// course is read behind its last play, and the courses that it begins behind theirs, so an
        /// answer is read behind its own task and behind each later one.
        fn walk(&mut self, course: &Course, levels: &[(Vec<Play>, usize)]) {
            let Some(((plays, thin), further)) = levels.split_first() else {
                return;
            };
            let turn = &mut self.turns[further.len()];
            *turn += 1;
            for play in plays.iter().skip(*turn % thin).step_by(*thin) {
                if let Some(next) = course.then(*play) {
                    self.read(&next);
                    if play.0 != Shown {
                        self.walk(&next, further);
                    }
                }
            }
        }

        /// Reads the record of `course` whole and, of every eleventh course, under each cap by which it
        /// leaves further entries out, where those of `answers` or of `versions` are among them.
        fn read(&mut self, course: &Course) {
            self.courses += 1;
            let mut text = course.record.read_out();
            self.hold(course, &text);
            while self.courses.is_multiple_of(11) {
                let cap = record::encoded(&text) - 1;
                text = course.record.read_out_within(cap);
                if record::encoded(&text) > cap {
                    break;
                }
                let left = &read(&text)["left_out"];
                if left["answers"].is_u64() || left["versions"].is_u64() {
                    self.hold(course, &text);
                }
            }
        }

        /// Holds what `verdict_of` tells by the read-out `text` of each answer that a task of `course`
        /// judged to the record's own verdict: it is that one, or one that says that none is told, and
        /// that only where the course is in the state that the decision's file names for it. In such a
        /// state no other verdict is left out.
        fn hold(&mut self, course: &Course, text: &str) {
            self.reads += 1;
            let shown = read(text);
            let left = |list: &str| shown["left_out"][list].as_u64().unwrap_or(0);
            let without = usize::try_from(left("answers")).unwrap();
            let stand = course.kept[without..].iter().map(|n| &course.answers[*n]);
            let stand: Vec<&Judged> = stand.collect();
            for (n, own) in course.answers.iter().enumerate() {
                let (Some(sent), Some(moment)) = (&own.sent, own.started()) else {
                    continue;
                };
                let told = verdict_of(text, sent).unwrap();
                let equal = || course.answers.iter().filter(|a| a.word == own.word);
                // An earlier task of its millisecond read an equal answer.
                let shared = equal()
                    .filter(|a| a.task < own.task)
                    .any(|a| a.started().as_deref() == Some(&*moment));
                // The cap left answers out, and none that stands is older than its task.
                let left_unread = without > 0 && stand.iter().all(|a| *a.at() >= *moment);
                // More answers stand at its moment than its task read, and three refused ones of its
                // group are among them, or of any group where the cap left versions out.
                let there = || stand.iter().filter(|a| *a.at() == *moment);
                let beside = course.answers.iter().filter(|a| a.task == own.task);
                let refused = there().filter(|a| {
                    a.refused_beside(own) || left("versions") > 0 && a.reason().is_some()
                });
                let crowded = there().count() > beside.count() && refused.count() >= 3;
                // The update took the task with the next one, so the entry states another moment.
                let elsewhere = own.at() != moment;
                let dropped = !course.kept.contains(&n);
                let holds = match &told {
                    Verdict::Counted | Verdict::Refused(..) => own.is(&told),
                    // It was refused, its entry is gone or elsewhere, and a count that can be its
                    // group's stands.
                    Verdict::Dropped(counts) => {
                        let name = &own.entry["name"];
                        let mut names = counts.iter().map(|(name, _)| name.as_deref());
                        let counted = names.any(|of| of.is_none_or(|of| *name == *of));
                        own.reason().is_some() && (dropped || elsewhere) && counted
                    }
                    Verdict::Shared => shared,
                    Verdict::LeftOut => left_unread,
                    Verdict::Crowded => crowded,
                    // The entry is elsewhere; or it is gone, and an equal answer that counted behind the
                    // task could be it in an update that took the two tasks as one.
                    Verdict::Elsewhere => {
                        let mut later = equal().filter(|a| *a.at() > *moment);
                        elsewhere || dropped && later.any(|a| a.reason().is_none())
                    }
                };
                self.verdicts += 1;
                self.kinds.insert(discriminant(&told));
                if holds {
                    continue;
                }
                let state = left_out(course, &course.kept[without..], n, &told);
                let state = state.filter(|_| !(shared || left_unread || crowded));
                let state = state.unwrap_or_else(|| {
                    panic!(
                        "the answer {n}, from 0, {}: the record holds {}, and the verdict told is \
                         {told:?}, of {sent:?} in the read-out behind the last line, which left out \
                         {}, of the course{course}",
                        WORDS[own.word], own.entry, shown["left_out"]
                    )
                });
                *self.left_out.entry(state).or_default() += 1;
            }
        }
    }

    /// Over walked courses of answers, `verdict_of` tells each answer the verdict that the record gave
    /// it, or that it tells none, and none only in a state that the decision's file names
    /// ([`Met::hold`]). A course is the tasks of one update, each with its start, its answers and what
    /// else it takes; the record's own steps make the read-outs, and [`judged_in`] the answers' places
    /// from a made history of the same tasks. The record's verdict is its own entry's at the step that
    /// judged the answer ([`Course::then`]). The first alphabet is small and walked whole; the second
    /// holds each word, start and end beside each other and is thinned by constant strides. So each run
    /// walks the same courses. Every eleventh record is read under its caps as well.
    ///
    /// It rejects each of the builds that a hand-written case let pass: no end at 3 where refusals that
    /// came behind the task at its time can have pushed the own entry out, and that end by refusals of
    /// another group; another group's count taken for the proof that the entry was pushed out; the own
    /// entry looked for in what a cap left, and no verdict under a cap where an older entry stands; and
    /// an equal answer of an earlier task of the millisecond read as the own one. It also rejects a
    /// build that tells no verdict anywhere. It leaves out what [`left_out`] names, and holds that each
    /// of those states is met, so a repair takes its state out.
    #[test]
    fn every_course_gives_the_records_own_verdict_or_none() {
        const PAIR: &str = r#""owner": "ada", "successor": "kai","#;
        const APART: Start = Behind(1_000_000);
        let mut met = Met::default();

        let small = [
            plays(&[APART, Joined], &["x", "xxxx", "xyyy"], &[Nothing, Return]),
            plays(
                &[Behind(500), Shown, APART],
                &["x", "yyy", "yyyx"],
                &[Nothing, Return],
            ),
            plays(&[Behind(500), APART], &["x", "yyy"], &[Nothing]),
        ];
        let small = small.map(|plays| (plays, 1));
        for (ahead, words) in [
            (&[][..], [1, 0]),
            (&[], [1, 4]),
            (&[Transfer], [4, 5]),
            (&[Transfer], [4, 0]),
            (&[Transfer, Return, Transfer], [3, 0]),
            (&[Transfer, Return, Transfer], [3, 4]),
        ] {
            let mut course = Course::of(PAIR, ahead);
            course.words = words;
            met.walk(&course, &small);
        }
        let whole = met.courses;

        let any = [Nothing, Return, Transfer];
        let first = [APART, Behind(500), Deadline, Joined];
        let first = plays(&first, &["x", "xx", "yx", "xxxx", "yyyx", "xyyy"], &any);
        let starts = [
            APART,
            Behind(1_000),
            Behind(500),
            Behind(600),
            Shown,
            Joined,
            Deadline,
        ];
        let further = plays(
            &starts,
            &["x", "y", "xx", "xy", "yyy", "yyyx", "xxxx"],
            &any,
        );
        let wide = [
            (first, 83),
            (further.clone(), 71),
            (further.clone(), 101),
            (further, 101),
        ];
        for (pair, ahead) in [
            (PAIR, &[][..]),
            (PAIR, &[Transfer]),
            (PAIR, &[Transfer, Return]),
            (PAIR, &[Transfer, Return, Transfer]),
            (PAIR, &[Transfer, Return, Transfer, Return]),
            (PAIR, &[Laid, Resume]),
            (PAIR, &[Laid, Resume, Return]),
            (PAIR, &[Laid, Resume, Return, Return]),
            (PAIR, &[Cancel]),
            ("", &[]),
            ("", &[Return]),
        ] {
            let mut course = Course::of(pair, ahead);
            for x in 0..WORDS.len() {
                // Another version in the same name, the same in the next name, and another in the last.
                for y in [
                    x / 4 * 4 + (x + 1) % 4,
                    (x + 4) % 12,
                    (x + 8) / 4 % 3 * 4 + (x + 1) % 4,
                ] {
                    course.words = [x, y];
                    met.walk(&course, &wide);
                }
            }
        }
        println!(
            "{} courses, {whole} of them of the alphabet walked whole; {} reads, {} verdicts; left out: \
             {:?}",
            met.courses, met.reads, met.verdicts, met.left_out
        );
        assert_eq!(met.kinds.len(), 7, "a kind of verdict that no course gives");
        let states = [EIGHT_MET, LATER_COUNTED, DROPPED_HIDES, JOINED_EQUAL];
        let unmet = states
            .iter()
            .find(|state| !met.left_out.contains_key(*state));
        assert_eq!(unmet, None, "a state that no course is in");
    }
}
