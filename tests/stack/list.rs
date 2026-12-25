//! A history read as a list (docs/VERIFICATION.md, "Replay across two builds"). The reader makes
//! rows of a history's events, and [`list`], a pure function, makes the list of the rows: each
//! event's kind, an activity's type, a signal's name, and a timer's deadline in whole seconds, or
//! for the timer of a next attempt its wait.
//!
//! Where the engine's library replays a timer's start it checks neither the timer's id nor its
//! duration, so two timers started in the other order replay unseen. A timer is therefore read by
//! the deadline it serves: its start-to-fire time plus the started time of the workflow task whose
//! completion wrote it, less the first event's time. Two runs whose tasks start at other moments,
//! and whose start-to-fire times differ by as much, read one timer equal, and two timers started
//! in the other order read apart.
//!
//! The timer of a next install or a next read serves no such deadline: it starts in the task that
//! read the failed end before it, for one of the runtime's waits, counted from that
//! task's start: [`WAITS`], or, behind a third read with no finding and each later one, 4 seconds and
//! twice as long at each further place. The engine names a timer by a number alone, so its start-to-fire time tells it: a
//! timer of exactly such a wait reads as an attempt's, by that wait, wherever its deadline falls.
//! So a deadline's timer that a task starts exactly such a wait ahead of its deadline reads as an
//! attempt's too. Any other timer whose deadline is no whole number of seconds from the first event
//! fails the reading, a next application's among them, which starts behind the read between for
//! what is left of its wait.
//!
//! The list is the two-build case's measure of equal histories, so a change of [`Entry`] or of
//! [`list`] changes what that case compares; the plain tests of `rules` hold its rules.

use std::time::Duration;

use factory_runtime::update::record::WAITS;
use temporalio_common::protos::temporal::api::enums::v1::EventType;
use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;
use temporalio_common::protos::temporal::api::history::v1::HistoryEvent;

/// One event of a history, as far as its list reads it.
#[derive(Debug)]
pub struct Row {
    pub id: i64,
    pub kind: EventType,
    /// The event's time, counted from the epoch.
    pub time: Duration,
    /// What names the event: an activity's type, a signal's name, or a timer's id, which names
    /// the timer where its reading fails and nowhere in the list.
    pub name: String,
    /// A started timer's start-to-fire time.
    pub fire: Duration,
    /// The event this one stands behind: for a started timer the completion of the workflow task
    /// that wrote it, for a completed workflow task that task's start; else 0.
    pub behind: i64,
}

/// One entry of a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// An event that the list reads by its kind alone.
    Event(EventType),
    /// An activity's schedule, by the activity's type.
    Activity(String),
    /// A signal, by its name.
    Signal(String),
    /// A timer's start, by the deadline it serves in whole seconds from the first event.
    Timer(u64),
    /// The start of a next attempt's timer, by its wait in whole seconds.
    Attempt(u64),
}

/// The rows of `events`, in their order.
pub fn rows(events: &[HistoryEvent]) -> Vec<Row> {
    events.iter().map(row).collect()
}

fn row(event: &HistoryEvent) -> Row {
    let time = event.event_time.as_ref().expect("an event's time");
    let mut row = Row {
        id: event.event_id,
        kind: event.event_type(),
        time: duration(time.seconds, time.nanos),
        name: String::new(),
        fire: Duration::ZERO,
        behind: 0,
    };
    match &event.attributes {
        Some(Attributes::ActivityTaskScheduledEventAttributes(scheduled)) => {
            let kind = scheduled
                .activity_type
                .as_ref()
                .expect("an activity's type");
            row.name = kind.name.clone();
        }
        Some(Attributes::WorkflowExecutionSignaledEventAttributes(signaled)) => {
            row.name = signaled.signal_name.clone();
        }
        Some(Attributes::TimerStartedEventAttributes(started)) => {
            let fire = started.start_to_fire_timeout.as_ref();
            let fire = fire.expect("a timer's start-to-fire time");
            row.name = started.timer_id.clone();
            row.fire = duration(fire.seconds, fire.nanos);
            row.behind = started.workflow_task_completed_event_id;
        }
        Some(Attributes::WorkflowTaskCompletedEventAttributes(completed)) => {
            row.behind = completed.started_event_id;
        }
        _ => {}
    }
    row
}

/// A protobuf time or duration, which the engine writes at or above 0.
fn duration(seconds: i64, nanos: i32) -> Duration {
    Duration::new(seconds as u64, nanos as u32)
}

/// The list of `rows`, a whole history from its first event. A timer whose completed task and that
/// task's start are not each the one row of its id, ahead of the timer, or whose start-to-fire time
/// is none of a next attempt's ([`waits`]) and whose deadline is no whole number of seconds, each to
/// the nanosecond, fails the reading with the timer named.
pub fn list(rows: &[Row]) -> Result<Vec<Entry>, String> {
    let first = rows.first().map_or(Duration::ZERO, |row| row.time);
    rows.iter()
        .map(|row| {
            Ok(match row.kind {
                EventType::ActivityTaskScheduled => Entry::Activity(row.name.clone()),
                EventType::WorkflowExecutionSignaled => Entry::Signal(row.name.clone()),
                EventType::TimerStarted => started(rows, row, first)?,
                kind => Entry::Event(kind),
            })
        })
        .collect()
}

/// Whether `fire` is a wait for a next attempt: one of [`WAITS`], or 4, 8, 16 seconds and on.
fn waits(fire: Duration) -> bool {
    let seconds = fire.as_secs();
    let doubled = seconds >= 4 && seconds.is_power_of_two();
    WAITS.contains(&fire) || doubled && fire.subsec_nanos() == 0
}

/// The entry of the started timer `timer`: a next attempt's wait where its start-to-fire time is
/// one, else the deadline it serves, in whole seconds from `first`.
fn started(rows: &[Row], timer: &Row, first: Duration) -> Result<Entry, String> {
    let by_id = |id, kind| {
        let one = rows.iter().filter(|row| row.id == id).count() == 1;
        let mut ahead = rows.iter().take_while(|row| !std::ptr::eq(*row, timer));
        ahead.find(|row| one && row.id == id && row.kind == kind)
    };
    let task = by_id(timer.behind, EventType::WorkflowTaskCompleted)
        .and_then(|completed| by_id(completed.behind, EventType::WorkflowTaskStarted))
        .ok_or_else(|| {
            format!(
                "the timer {} of event {} stands behind no started workflow task",
                timer.name, timer.id
            )
        })?;
    if waits(timer.fire) {
        return Ok(Entry::Attempt(timer.fire.as_secs()));
    }
    let sum = timer.fire + task.time - first;
    if sum.subsec_nanos() == 0 {
        return Ok(Entry::Timer(sum.as_secs()));
    }
    Err(format!(
        "the timer {} of event {} serves a deadline of {sum:?}, no whole number of seconds, and \
         waits {:?}, none of an attempt's {WAITS:?} and 4 seconds or its doubles",
        timer.name, timer.id, timer.fire
    ))
}

/// The list's rules, on rows written by hand. Each history starts at a whole second, and its
/// first task starts the update's two timers as the workflow does, the request's of 120 seconds
/// and the duty's of 20, behind that task's start.
mod rules {
    use super::*;
    use EventType::*;

    fn event(id: i64, kind: EventType, millis: u64) -> Row {
        Row {
            id,
            kind,
            time: Duration::from_secs(1_700_000_000) + Duration::from_millis(millis),
            name: String::new(),
            fire: Duration::ZERO,
            behind: 0,
        }
    }

    /// A history whose first task starts `started` milliseconds behind the first event, and whose
    /// completion starts the timers `timers`, each an id and a start-to-fire time in
    /// milliseconds, and schedules `activity`.
    fn history(started: u64, timers: [(&str, u64); 2], activity: &str) -> Vec<Row> {
        let mut rows = vec![
            event(1, WorkflowExecutionStarted, 0),
            event(2, WorkflowTaskScheduled, 0),
            event(3, WorkflowTaskStarted, started),
            Row {
                behind: 3,
                ..event(4, WorkflowTaskCompleted, started + 10)
            },
        ];
        for (id, (name, fire)) in (5..).zip(timers) {
            rows.push(Row {
                name: name.to_owned(),
                fire: Duration::from_millis(fire),
                behind: 4,
                ..event(id, TimerStarted, started + 10)
            });
        }
        rows.push(Row {
            name: activity.to_owned(),
            ..event(7, ActivityTaskScheduled, started + 10)
        });
        rows
    }

    fn read(rows: &[Row]) -> Vec<Entry> {
        list(rows).unwrap_or_else(|e| panic!("{e}: {rows:#?}"))
    }

    /// Rejects a list that names a timer by its order, which reads the two equal.
    #[test]
    fn two_timers_started_in_the_other_order_read_apart() {
        let first = history(250, [("1", 119_750), ("2", 19_750)], "assign");
        let swapped = history(250, [("1", 19_750), ("2", 119_750)], "assign");
        let start = |entries: &[Entry]| entries[4..6].to_vec();
        assert_eq!(start(&read(&first)), [Entry::Timer(120), Entry::Timer(20)]);
        assert_eq!(
            start(&read(&swapped)),
            [Entry::Timer(20), Entry::Timer(120)]
        );
        assert_ne!(read(&first), read(&swapped));
    }

    /// Rejects a list that compares start-to-fire times or names a timer by its id, either of
    /// which reads the two apart.
    #[test]
    fn a_timer_whose_task_starts_later_by_what_its_time_is_shorter_reads_equal() {
        let first = history(250, [("1", 119_750), ("2", 19_750)], "assign");
        let later = history(750, [("7", 119_250), ("8", 19_250)], "assign");
        let entries = [
            Entry::Event(WorkflowExecutionStarted),
            Entry::Event(WorkflowTaskScheduled),
            Entry::Event(WorkflowTaskStarted),
            Entry::Event(WorkflowTaskCompleted),
            Entry::Timer(120),
            Entry::Timer(20),
            Entry::Activity("assign".to_owned()),
        ];
        assert_eq!(read(&first), entries);
        assert_eq!(read(&later), entries);
    }

    /// Rejects a list that counts every timer from the first task's start, which reads this one
    /// 2.75 seconds short of its deadline and refuses it.
    #[test]
    fn a_timer_of_a_later_task_has_its_own_deadline() {
        let mut rows = history(250, [("1", 119_750), ("2", 19_750)], "assign");
        rows.extend([
            event(8, WorkflowTaskScheduled, 2_900),
            event(9, WorkflowTaskStarted, 3_000),
            Row {
                behind: 9,
                ..event(10, WorkflowTaskCompleted, 3_010)
            },
            Row {
                name: "3".to_owned(),
                fire: Duration::from_secs(17),
                behind: 10,
                ..event(11, TimerStarted, 3_010)
            },
        ]);
        assert_eq!(read(&rows).last(), Some(&Entry::Timer(20)));
    }

    /// The history above behind a failed end, which a task that starts `started` milliseconds
    /// behind the first event reads, and in which it starts a timer of `fire` milliseconds.
    fn failed(started: u64, fire: u64) -> Vec<Row> {
        let mut rows = history(250, [("1", 119_750), ("2", 19_750)], "install");
        rows.extend([
            event(8, ActivityTaskFailed, started - 50),
            event(9, WorkflowTaskStarted, started),
            Row {
                behind: 9,
                ..event(10, WorkflowTaskCompleted, started + 10)
            },
            Row {
                name: "3".to_owned(),
                fire: Duration::from_millis(fire),
                behind: 10,
                ..event(11, TimerStarted, started + 10)
            },
        ]);
        rows
    }

    /// A task that starts 3.25 seconds behind the first event starts a timer of 1 second. Rejects
    /// a list that reads it as a deadline's of 4 seconds, and one that leaves it out.
    #[test]
    fn a_timer_of_a_wait_off_a_whole_deadline_reads_as_an_attempts() {
        let behind = [
            Entry::Event(ActivityTaskFailed),
            Entry::Event(WorkflowTaskStarted),
            Entry::Event(WorkflowTaskCompleted),
            Entry::Attempt(1),
        ];
        assert_eq!(read(&failed(3_250, 1_000))[7..], behind);
    }

    /// A task that starts 3 seconds behind the first event, on that event's fraction of a second.
    /// Rejects a list that reads a timer whose deadline is a whole second as a deadline's, of 4 to
    /// 67 seconds here, whatever its wait.
    #[test]
    fn a_timer_of_a_wait_on_a_whole_deadline_reads_as_an_attempts() {
        for wait in [1, 2, 4, 8, 64] {
            let read = read(&failed(3_000, wait * 1_000));
            assert_eq!(read.last(), Some(&Entry::Attempt(wait)));
        }
    }

    /// Rejects a list that takes every timer off a whole deadline for an attempt's, which reads
    /// both, and one that takes each of whole seconds there for one, which reads that of 6.
    #[test]
    fn a_timer_of_no_wait_off_a_whole_deadline_is_refused() {
        for fire in [1_500, 6_000] {
            let refused = list(&failed(3_250, fire)).expect_err("a timer of no wait reads");
            assert!(refused.contains("the timer 3 of event 11"), "{refused}");
        }
    }

    /// Rejects a list that tells a wait to less than the nanosecond, to the millisecond say, which
    /// reads a timer one nanosecond off a wait as an attempt's.
    #[test]
    fn a_timer_one_nanosecond_off_a_wait_is_refused() {
        let nanosecond = Duration::from_nanos(1);
        for wait in [1, 2, 4].map(Duration::from_secs) {
            for off in [wait - nanosecond, wait + nanosecond] {
                let mut rows = failed(3_250, 0);
                rows[10].fire = off;
                let refused = list(&rows).expect_err("a timer off a wait reads");
                assert!(refused.contains("the timer 3 of event 11"), "{refused}");
            }
        }
    }

    /// A timer whose completed task the rows do not hold: the failed end's id stands in the
    /// task's place. Rejects a list that tells an attempt's timer ahead of its look for the task
    /// that wrote it, which reads the first, and one that then takes the latest started task
    /// ahead of the timer, which reads the second as the duty's deadline.
    #[test]
    fn a_timer_behind_no_started_task_is_refused() {
        for fire in [1_000, 16_750] {
            let mut rows = failed(3_250, fire);
            rows[10].behind = 8;
            let refused = list(&rows).expect_err("a timer behind no task reads");
            let named = "the timer 3 of event 11 stands behind no started workflow task";
            assert!(refused.contains(named), "{refused}");
        }
    }

    /// The start of a timer's task, or that task's completion, in a second row as well, or behind
    /// the timer alone. Rejects a list that takes the first row of an id wherever it stands.
    #[test]
    fn a_timer_behind_a_doubled_or_a_later_row_is_refused() {
        for (at, doubled) in [(8, true), (9, true), (8, false), (9, false)] {
            let mut rows = failed(3_250, 1_000);
            rows.push(Row {
                name: String::new(),
                ..rows[at]
            });
            if !doubled {
                rows.remove(at);
            }
            let refused = list(&rows).expect_err("a timer behind such a row reads");
            let named = "the timer 3 of event 11 stands behind no started workflow task";
            assert!(refused.contains(named), "{refused}");
        }
    }

    #[test]
    fn another_activity_type_reads_apart() {
        let assign = history(250, [("1", 119_750), ("2", 19_750)], "assign");
        let apply = history(250, [("1", 119_750), ("2", 19_750)], "apply");
        assert_ne!(read(&assign), read(&apply));
    }

    /// Rejects a reader that loses an activity's type, a signal's name, a timer's start-to-fire
    /// time or the task behind it, which the tests on rows alone pass.
    #[test]
    fn the_reader_keeps_what_the_list_reads() {
        use std::time::UNIX_EPOCH;
        use temporalio_common::protos::temporal::api::common::v1::ActivityType;
        use temporalio_common::protos::temporal::api::history::v1::{
            ActivityTaskScheduledEventAttributes, TimerStartedEventAttributes,
            WorkflowExecutionSignaledEventAttributes, WorkflowTaskCompletedEventAttributes,
        };
        let event = |id, kind: EventType, millis, attributes| {
            let at =
                UNIX_EPOCH + Duration::from_secs(1_700_000_000) + Duration::from_millis(millis);
            HistoryEvent {
                event_id: id,
                event_type: kind as i32,
                event_time: Some(at.into()),
                attributes,
                ..Default::default()
            }
        };
        let fire = Duration::from_millis(119_750)
            .try_into()
            .expect("a duration");
        let events = [
            event(1, WorkflowExecutionStarted, 0, None),
            event(2, WorkflowTaskStarted, 250, None),
            event(
                3,
                WorkflowTaskCompleted,
                260,
                Some(Attributes::WorkflowTaskCompletedEventAttributes(
                    WorkflowTaskCompletedEventAttributes {
                        started_event_id: 2,
                        ..Default::default()
                    },
                )),
            ),
            event(
                4,
                TimerStarted,
                260,
                Some(Attributes::TimerStartedEventAttributes(
                    TimerStartedEventAttributes {
                        timer_id: "1".to_owned(),
                        start_to_fire_timeout: Some(fire),
                        workflow_task_completed_event_id: 3,
                    },
                )),
            ),
            event(
                5,
                ActivityTaskScheduled,
                260,
                Some(Attributes::ActivityTaskScheduledEventAttributes(
                    ActivityTaskScheduledEventAttributes {
                        activity_type: Some(ActivityType {
                            name: "assign".to_owned(),
                        }),
                        ..Default::default()
                    },
                )),
            ),
            event(
                6,
                WorkflowExecutionSignaled,
                900,
                Some(Attributes::WorkflowExecutionSignaledEventAttributes(
                    WorkflowExecutionSignaledEventAttributes {
                        signal_name: "answer".to_owned(),
                        ..Default::default()
                    },
                )),
            ),
        ];
        assert_eq!(
            read(&rows(&events)),
            [
                Entry::Event(WorkflowExecutionStarted),
                Entry::Event(WorkflowTaskStarted),
                Entry::Event(WorkflowTaskCompleted),
                Entry::Timer(120),
                Entry::Activity("assign".to_owned()),
                Entry::Signal("answer".to_owned()),
            ]
        );
    }

    /// Rejects a list that rounds a deadline to its seconds.
    #[test]
    fn a_deadline_one_nanosecond_off_a_whole_second_is_refused() {
        let nanosecond = Duration::from_nanos(1);
        let fire = Duration::from_millis(119_750);
        for off in [fire - nanosecond, fire + nanosecond] {
            let mut rows = history(250, [("1", 119_750), ("2", 19_750)], "assign");
            rows[4].fire = off;
            let refused = list(&rows).expect_err("a deadline off a whole second reads");
            assert!(refused.contains("the timer 1 of event 5"), "{refused}");
        }
    }
}
