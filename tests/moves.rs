//! The room for the reply (issues 127 and 185): the count of moves a duty has, and the refusal at
//! it. The count is worked by hand from the pinned server's bounds of 52,428,800 bytes, 51,200
//! events and 2,000 updates and from the reserve that issue 185 states; it does not come from the
//! code under test.
//!
//! No activity's input carries the request's text, so each is taken at 2,048 bytes whatever the
//! request. A move takes two of them and the reserve is 20 and 1,048,576 bytes, so the bytes hold
//! `(51,380,224 - 40,960) / 4,096 = 12,533` moves, the events hold `50,200 / 20 = 2,510`, and the
//! updates hold 2,000, the least. No stack case reaches a count of 2,000: the plain case of the
//! refusal at the count stands in its place.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use factory_runtime::update::record::{self, Acted, Event, Open, Read, Reading, Record};
use factory_runtime::update::{Request, RequestFile};
use factory_runtime::workflow::{room, MOVES};

/// The text of a request whose file spells its change as `change`.
fn text(change: &str) -> String {
    format!(
        "{{\"version\": 0, \"id\": \"moves-1\", \"scope\": \"reports\", \
         \"responsibility\": \"board\", \"target\": \"board\", \"change\": \"{change}\", \
         \"owner\": \"ada\", \"successor\": \"lin\", \"duty_deadline_seconds\": 20, \
         \"deadline_seconds\": 120, \"result\": \"result.json\"}}"
    )
}

/// The record of a request of `text` at its acceptance.
fn accepted(text: &str) -> Record {
    let carried = serde_json::json!({ "path": "/updates/request.json", "text": text });
    let file: RequestFile = serde_json::from_value(carried).expect("the carried form decodes");
    let request = Request::parse(file).expect("the reader accepts the request");
    Record::accept(request, at(0))
}

/// The text of a request at the reader's bound of 196,608 bytes, of quote characters, whose form
/// in a history is twice its bytes.
fn quote_dense() -> String {
    let left = 196_608 - text("").len();
    let text = text(&("x".repeat(left % 2) + &r#"\""#.repeat(left / 2)));
    assert_eq!(text.len(), 196_608);
    text
}

fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_000_000 + seconds)
}

/// `record` moved once more, to the name that does not hold it, by the record's own step.
fn moved(mut record: Record) -> Record {
    let to = if record.holder() == Some("kai") {
        "ada"
    } else {
        "kai"
    };
    let taken = record.transfer(to, record.version(), at(1));
    assert_eq!(taken, Ok(()), "at version {}", record.version());
    record
}

/// `record` behind the end `ended` of the one action it keeps open, at one moment; a read states
/// the change absent.
fn end(record: Record, ended: Acted) -> Record {
    let absent = Reading {
        evidence: "/updates/evidence.md".into(),
        revision: None,
        found: Some("absent".to_owned()),
    };
    let event = record::open(&record)
        .into_iter()
        .find_map(|open| match open {
            Open::Install { number, .. } => Some(Event::Installed {
                number,
                ended: ended.clone(),
            }),
            Open::Apply { number, .. } => Some(Event::Applied {
                number,
                ended: ended.clone(),
            }),
            Open::Verify { number, .. } => Some(Event::Verified {
                number,
                ended: Read::Failed(Some(absent.clone())),
            }),
            _ => None,
        });
    record::task(record, vec![event.expect("an open action")], at(1))
}

fn returned(record: Record) -> Record {
    end(record, Acted::Completed("/updates/evidence.md".into()))
}

/// `record` behind the counted answer of its holder, with the application it opens.
fn answered(record: Record) -> Record {
    let answer = Event::Answer {
        name: record.holder().map(str::to_owned),
        authority: Some(record.version()),
    };
    record::task(record, vec![answer], at(1))
}

/// A duty moves 2,000 times, under a small request as under one at the text's bound: at 1,999
/// moves a further one is taken, and at 2,000 it is refused with the count of the updates, what
/// the record opened, the version that stays, what still moves the duty and what remains,
/// with the record as it stood. The record's own step, which a replay runs, takes the 2,001st.
/// Rejects a count that shrinks with the request's text, which no input carries, a refusal in the
/// handler's step, which would change what a replayed history gives, a count off by one, and words
/// that ask for the same command again.
#[test]
fn a_move_is_refused_at_the_count_at_the_door_alone() {
    assert_eq!(MOVES, 2_000);
    for text in [text("x"), quote_dense()] {
        let mut record = accepted(&text);
        for _ in 0..1_999 {
            record = moved(record);
        }
        assert_eq!(room(&record), Ok(()));
        record = moved(record);
        let stood = record.clone();
        let refused = room(&record).expect_err("the count is reached");
        assert_eq!(
            refused,
            "no further move: a duty has 2000 moves, the updates that the engine takes of it, \
             and the record opened 2000 installs, 0 \
             applications and 0 reads; the duty stays at version 2001, the deadline of the duty \
             alone still moves it, to the successor, and what remains is the answer of ada or the \
             deadline of the request"
        );
        assert_eq!(record, stood);
        assert_eq!(moved(record).version(), 2_002);
    }
}

/// Behind the handoff no deadline moves the duty on, and the refusal says so. Rejects a refusal
/// that promises a handoff that was made, and a count of the transfers alone.
#[test]
fn the_refusal_behind_the_handoff_names_no_deadline_that_moves_the_duty() {
    let mut record = accepted(&text("x"));
    for _ in 0..1_999 {
        record = moved(record);
    }
    let record = record::task(record, Vec::new(), at(20));
    assert_eq!((record.version(), record.holder()), (2_001, Some("lin")));
    let refused = room(&record).expect_err("the handoff's install is the 2,000th");
    let words =
        "stays at version 2001, no deadline moves it on, and what remains is the answer of \
                 lin or";
    assert!(refused.contains(words), "{refused}");
}

/// A move whose install was tried again counts for each try: 1,998 moves with the last install's
/// second try, 1 second behind its failure, are 1,999, and one move more reaches the count at
/// version 2,000. Rejects a count of the versions.
#[test]
fn a_further_try_of_an_install_counts_as_a_move() {
    let mut record = accepted(&text("x"));
    for _ in 0..1_998 {
        record = moved(record);
    }
    record = end(record, Acted::Failed(None));
    record = record::task(record, Vec::new(), at(2));
    assert_eq!(record.opened_actions(), [1_999, 0, 0]);
    assert_eq!(room(&record), Ok(()));
    record = moved(record);
    assert_eq!(record.version(), 2_000);
    assert!(room(&record).is_err());
}

/// A holder that answers ahead of each move has an application open at the move, whose end is
/// then unknown, so a read stands behind the next install: with the laying four activities a
/// move. The events hold 2,510 moves, 5,020 activities: at 1,254 such moves twice the installs,
/// the applications and the reads are 5,016, one move more makes them 5,018 and a second 5,020,
/// where the next is refused, by the 2,510 and not by the 2,000 updates. Rejects a count of the
/// installs alone, under which such a duty passes the engine's 51,200 events, and a line that
/// gives the lesser of the two limits whichever refused.
#[test]
fn a_holder_that_answers_ahead_of_each_move_spends_the_events_in_fewer_moves() {
    let mut record = accepted(&text("x"));
    for _ in 0..1_254 {
        record = returned(returned(moved(answered(record))));
    }
    assert_eq!(record.opened_actions(), [1_254, 1_254, 1_254]);
    assert_eq!(room(&record), Ok(()));
    record = moved(record);
    assert_eq!(room(&record), Ok(()));
    record = moved(record);
    let refused = room(&record).expect_err("the events are spent");
    let words = "no further move: a history holds 2510 moves with room for the reply, two \
                 applications or reads counted as one, inside the bounds of the engine, 52428800 \
                 bytes and 51200 events, and the record opened 1256 installs, 1254 applications \
                 and 1254 reads;";
    assert!(refused.starts_with(words), "{refused}");
}

/// The engine's bound of 2,000 updates holds the installs alone: an application and a read beside
/// 1,999 moves leave the next one. Rejects a bound of updates that counts what is no update.
#[test]
fn the_bound_of_updates_counts_the_installs_alone() {
    let mut record = end(answered(accepted(&text("x"))), Acted::Failed(None));
    for _ in 0..1_999 {
        record = moved(record);
    }
    assert_eq!(record.opened_actions(), [1_999, 1, 1]);
    assert_eq!(room(&record), Ok(()));
    assert!(room(&moved(record)).is_err());
}
