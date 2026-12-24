//! The room for the reply (issues 127 and 185): the count of moves a duty has, and the refusal at
//! it. Each count is worked by hand from the pinned server's bounds of 52,428,800 bytes, 51,200
//! events and 2,000 updates and from the reserve that issue 185 states; none comes from the code
//! under test.
//!
//! No activity's input carries the request's text, so each is taken at 2,048 bytes whatever the
//! request. A move takes two of them and the reserve is 31 and 1,048,576 bytes, so the bytes hold
//! `(51,380,224 - 63,488) / 4,096 = 12,528.5` moves, the events hold `50,200 / 20 = 2,510`, and
//! the updates hold 2,000, the least. No stack case reaches a count of 2,000: the plain cases of
//! the refusal at the count stand in its place.

use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use factory_runtime::update::record::{self, Acted, Event, Laying, Open, Read, Reading, Record};
use factory_runtime::update::{Request, RequestFile};
use factory_runtime::workflow::{door, room};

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
    Record::accept(request, at(0)).expect("the acceptance reads")
}

/// The text of a request at the reader's bound of 196,608 bytes, of quote characters, each `\"`
/// in the file, with one letter where a byte is left; its form in a history is twice its bytes.
fn quote_dense() -> String {
    let left = 196_608 - text("").len();
    let text = text(&("x".repeat(left % 2) + &r#"\""#.repeat(left / 2)));
    assert_eq!(text.len(), 196_608);
    text
}

/// The record of a small request, its duty moved `count` times.
fn moved_to(count: usize) -> Record {
    (0..count).fold(accepted(&text("x")), |record, _| moved(record))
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

/// `record` behind the end `ended` of the one action it keeps open, at one moment.
fn end(record: Record, ended: Acted) -> Record {
    let evidence = || Reading {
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
                ended: match &ended {
                    Acted::Failed(_) => Read::Failed(None),
                    _ => Read::Failed(Some(evidence())),
                },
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
        name: Ok(record.holder().expect("a holder").to_owned()),
        authority: Some(record.version()),
    };
    record::task(record, vec![answer], at(1))
}

/// A duty that tells weighs each move's three tells beside its inputs. A tell takes `T`, its
/// summary as it encodes, 325 bytes, the scope's letters and the version's digits, and 1,024
/// more, with 5 events; the reserve takes three for two of its 31 inputs. So the bytes leave
/// `(51,316,736 - 46.5 T) / (4,096 + 3 T)` moves, and the events `50,200 / (20 + 15)`.
///
/// - A scope of 7 letters: `T` is 1,360, so the bytes leave 6,268 and the events 1,434.3.
/// - One of 9,097: `T` is 10,450, so the bytes leave 50,830,811 / 35,446 = 1,434.04; one letter
///   more, with `T` 10,451, leaves 50,830,765 / 35,449 = 1,433.9, the least.
/// - One of 180,000, at two digits: `T` is 181,351, so 42,883,915 / 548,149 = 78.2.
///
/// Without the field no size of the request weighs, and the updates leave 2,000. Rejects a count
/// that knows no tell, one that weighs a tell by its bytes or by its events alone, a reserve
/// with no tells or of 20 inputs, an input of another size than 2,048 bytes, and tells or a
/// scope weighed where the request asks for no tell.
#[test]
fn a_duty_that_tells_has_the_moves_that_its_tells_leave() {
    let plain = "\"result.json\"}";
    let tells = "\"result.json\", \"tell\": \"allocation\"}";
    let table = [
        (7, plain, 2_000),
        (7, tells, 1_434),
        (9_097, tells, 1_434),
        (9_098, tells, 1_433),
        (180_000, plain, 2_000),
        (180_000, tells, 78),
    ];
    for (letters, end, count) in table {
        let scope = format!("\"{}\"", "s".repeat(letters));
        let text = text("x").replace("\"reports\"", &scope);
        let mut record = accepted(&text.replace(plain, end));
        for _ in 1..count {
            record = moved(record);
        }
        assert_eq!(room(&record), Ok(()), "{letters} letters, {end}");
        let record = moved(record);
        let stood = record.clone();
        let refused = door(&record, "zoe", record.version());
        let refused = refused.expect_err(&format!("{count} moves, {letters} letters, {end}"));
        assert!(refused.contains(&format!(" {count} moves")), "{refused}");
        assert_eq!(record, stood);
    }
}

/// A duty moves 2,000 times, under a small request as under one at the text's bound: at 1,999
/// moves a further one is taken, and at 2,000 it is refused with the count of the updates, what
/// the record opened, the version that stays, what still moves the duty and what remains, with
/// the record as it stood. The door gives that refusal to a move that expects the version and to
/// one that expects the version a due handoff would take, which below the count it leaves to the
/// handler, and to any other version it gives the record's own refusal, the version that
/// stands. The record's own step, which a replay runs, takes the 2,001st.
/// Rejects a count that shrinks with the request's text, which no input carries, a refusal in
/// the handler's step, which would change what a replayed history gives, a
/// count off by one, words that ask for the same command again, a door with no count or with
/// none on either of the two moves, a count judged ahead of the record, and a door that leaves
/// to the handler a later version than the next.
#[test]
fn a_move_is_refused_at_the_count_at_the_door_alone() {
    for text in [text("x"), quote_dense()] {
        let mut record = accepted(&text);
        for _ in 0..1_999 {
            record = moved(record);
        }
        assert_eq!(room(&record), Ok(()));
        for expect in [2_000, 2_001] {
            assert_eq!(door(&record, "zoe", expect), Ok(()));
        }
        let later = "expected version 2002, the duty stands at version 2000";
        assert_eq!(door(&record, "zoe", 2_002), Err(later.to_owned()));
        record = moved(record);
        let stood = record.clone();
        let refused = room(&record).expect_err("the count is reached");
        assert_eq!(
            refused,
            "no further move: a duty has 2000 moves, the updates that the engine takes of it, and \
             the record opened 2000 installs, 0 applications and 0 reads; the duty stays at \
             version 2001, the deadline of the duty alone still moves it, to the successor, and \
             what remains is the answer of ada or the deadline of the request"
        );
        for expect in [2_001, 2_002] {
            assert_eq!(door(&record, "zoe", expect), Err(refused.clone()));
        }
        let stale = "expected version 2000, the duty stands at version 2001";
        assert_eq!(door(&record, "zoe", 2_000), Err(stale.to_owned()));
        assert_eq!(record, stood);
        assert_eq!(moved(record).version(), 2_002);
    }
}

/// Behind the handoff no deadline moves the duty on, and the refusal says so, at the door as
/// well, where the next version is the record's to refuse, since no handoff is due. Rejects a
/// refusal that promises a handoff that was made, a count of the transfers alone, a door that
/// holds the count only while a handoff may be due, and one that leaves the next version to the
/// handler where none can be.
#[test]
fn the_refusal_behind_the_handoff_names_no_deadline_that_moves_the_duty() {
    let record = record::task(moved_to(1_999), Vec::new(), at(20));
    assert_eq!((record.version(), record.holder()), (2_001, Some("lin")));
    let refused = room(&record).expect_err("the handoff's install is the 2,000th");
    let words = "stays at version 2001, no deadline moves it on, and what remains is the answer \
                 of lin or";
    assert!(refused.contains(words), "{refused}");
    assert_eq!(door(&record, "zoe", 2_001), Err(refused));
    let next = "expected version 2002, the duty stands at version 2001";
    assert_eq!(door(&record, "zoe", 2_002), Err(next.to_owned()));
}

/// What the refusal promises is so. At the count the answer of the one who holds the duty still
/// counts and opens its application, and the deadline of the duty still hands the duty to the
/// successor: the record's own step reads no count. Over the open application the refusal names
/// that stage as what remains, where the answer has counted, and gives what the record opened
/// by its kind, one application and no read; over the verification behind it, that stage. The
/// read that finds the change then leaves the reply alone open, completed in that holder's name.
/// Rejects a count that the record's step reads for an answer or for the handoff, applications
/// given as reads, and a refusal that names as what remains an answer that has counted.
#[test]
fn at_the_count_the_answer_still_counts_and_the_deadline_still_hands_the_duty_on() {
    let record = returned(moved_to(2_000));
    assert!(room(&record).is_err());
    let answered = answered(record.clone());
    assert_eq!(answered.opened_actions(), [2_000, 1, 0]);
    let refused = room(&answered).expect_err("the count stands over the application");
    let words = "and the record opened 2000 installs, 1 applications and 0 reads; the duty stays \
                 at version 2001, no deadline moves it on, and what remains is the application \
                 that is open or the deadline of the request";
    assert!(refused.ends_with(words), "{refused}");
    let verifying = returned(answered);
    let refused = room(&verifying).expect_err("and over the verification");
    let words = "what remains is the verification that is open or the deadline of the request";
    assert!(refused.ends_with(words), "{refused}");
    let evidence = PathBuf::from("/updates/evidence.md");
    let found = Event::Verified {
        number: 2_002,
        ended: Read::Passed(Reading {
            evidence: evidence.clone(),
            revision: Some("r1".to_owned()),
            found: Some("present".to_owned()),
        }),
    };
    let closed = record::task(verifying, vec![found], at(1));
    let reply = Open::Reply {
        answered_by: Some("ada".to_owned()),
        ended: Ok(evidence),
    };
    assert_eq!(record::open(&closed), [reply]);
    let handed = record::task(record, Vec::new(), at(20));
    assert_eq!((handed.version(), handed.holder()), (2_002, Some("lin")));
}

/// At the count a version whose install spent its three tries takes no answer, and over a
/// verification reads nothing, so the refusal names the deadlines alone. Rejects one that names
/// an answer the record refuses, or a verification that cannot end.
#[test]
fn at_the_count_a_spent_install_leaves_the_deadlines_alone() {
    let accepted = accepted(&text("x"));
    let verifying = returned(answered(accepted.clone()));
    for mut record in [accepted, verifying] {
        for _ in 0..1_999 {
            record = moved(record);
        }
        for seconds in [2, 4, 6] {
            record = record::task(end(record, Acted::Failed(None)), Vec::new(), at(seconds));
        }
        let refused = room(&record).expect_err("2,001 installs reach the count");
        let words = "what remains is the deadline of the request alone, as the install of that \
                     version failed";
        assert!(refused.ends_with(words), "{refused}");
        assert_eq!(answered(record.clone()).stage(), record.stage());
    }
}

/// A move whose install was tried again counts for each try: 1,998 moves with the last install's
/// second try, 1 second behind its failure, are 1,999, and one move more reaches the count at
/// version 2,000. Rejects a count of the versions.
#[test]
fn a_further_try_of_an_install_counts_as_a_move() {
    let mut record = end(moved_to(1_998), Acted::Failed(None));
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
/// the applications and the reads are 5,016, one move more makes them 5,018, where a move is still
/// taken, also with one application more, at 5,019, and a second makes them 5,020, where the next
/// is refused, by the 2,510 and not by the 2,000 updates. Rejects a count of the
/// installs alone, under which such a duty passes the engine's 51,200 events, and an odd
/// application or read counted as a whole move.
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
    let odd = answered(returned(record.clone()));
    assert_eq!(odd.opened_actions(), [1_255, 1_255, 1_254]);
    assert_eq!(room(&odd), Ok(()));
    record = moved(record);
    let refused = room(&record).expect_err("the events are spent");
    let words = "no further move: a history holds 2510 moves with room for the reply, two \
                 applications or reads counted as one, inside the bounds of the engine, 52428800 \
                 bytes and 51200 events, and the record opened 1256 installs, 1254 applications \
                 and 1254 reads;";
    assert!(refused.starts_with(words), "{refused}");
}

/// Behind the last move the history still holds the reply on the record's longest course, under a
/// quote-dense request at the text's bound: that move goes over an open application, then nearly
/// every step takes its three tries. In the course `m` is a move that the door admits, `!` the
/// answer, `f` a failed end or a read with no finding, `r` a return or a read of the change absent,
/// `u` an end unknown and `.` the duty's deadline. Each action that the record names is one input
/// of at most 2,048 bytes, and so is, with no owner, the resolution's; the start's holds the file
/// beside: 4,031 inputs of 2,000 moves and 31.
/// Rejects a count that the last move's own course passes, and a course that takes more inputs
/// than the reserve of 31 holds.
#[test]
fn the_history_holds_the_reply_behind_the_last_move_on_the_longest_course() {
    let mut record = accepted(&quote_dense());
    let file = serde_json::to_string(record.request().file()).expect("two strings encode");
    let course = "mr".repeat(2_000 - 1) + "!mffrff.ffrffr!fffrfffruffrrf";
    let (mut inputs, mut seconds) = (record::open(&record), 5);
    for step in course.chars() {
        record = match step {
            'm' if room(&record).is_ok() => moved(record),
            '!' => answered(record),
            'f' => end(record, Acted::Failed(None)),
            'u' => end(record, Acted::Unknown("no report".into())),
            'r' => returned(record),
            '.' => record,
            _ => panic!("the door refuses move {}", record.version()),
        };
        seconds = if step == '.' { 20 } else { seconds };
        record = record::task(record, Vec::new(), at(seconds));
        let named = record::open(&record).into_iter();
        let new: Vec<_> = named.filter(|a| !inputs.contains(a)).collect();
        inputs.extend(new);
    }
    inputs.retain(|action| !matches!(action, Open::Timer { .. } | Open::Answer));
    assert!(matches!(inputs.last(), Some(Open::Reply { .. })));
    assert!((inputs.len() + 2) * 2_048 + file.len() < 52_428_800 - 1_048_576);
    assert_eq!(inputs.len() + 2, 4_000 + 31);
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

/// The refusal names the limit that refused it. The events hold 2,510 moves and the updates
/// 2,000: a holder that answered ahead of each of
/// 1,255 moves has 1,255 installs, applications and reads, twice 1,255 and 2,510 more, the 5,020
/// inputs of 2,510 moves, and its refusal says 2,510; a duty of 2,000 installs with none of the
/// others is refused by the updates and its refusal says 2,000, and so does the first duty's once
/// 745 moves more by the record's own step bring its installs to 2,000, where both limits refuse.
/// Rejects a line that gives the lesser of the two whichever refused, whose figure the opened
/// counts do not reach, and one that gives the moves of the events where the updates are spent.
#[test]
fn the_refusal_names_the_limit_that_refused_it() {
    let mut answering = accepted(&text("x"));
    for _ in 0..1_255 {
        assert_eq!(room(&answering), Ok(()));
        answering = returned(returned(moved(answered(answering))));
    }
    assert_eq!(answering.opened_actions(), [1_255, 1_255, 1_255]);
    let refused = room(&answering).expect_err("the events are spent");
    assert!(refused.contains("a history holds 2510 moves"), "{refused}");
    assert!(!refused.contains("2000"), "{refused}");
    for _ in 0..745 {
        answering = moved(answering);
    }
    let refused = room(&answering).expect_err("the updates are spent as well");
    let words = "no further move: a duty has 2000 moves, the updates that the engine takes of it, \
                 and the record opened 2000 installs, 1255 applications and 1255 reads;";
    assert!(refused.starts_with(words), "{refused}");
    let refused = room(&moved_to(2_000)).expect_err("the updates are spent");
    let words = "no further move: a duty has 2000 moves, the updates that the engine takes of it, \
                 and the record opened 2000 installs, 0 applications and 0 reads;";
    assert!(refused.starts_with(words), "{refused}");
}

/// The duty of a request that tells under a scope of 180,000 letters, which has 78 moves, moved
/// `count` times, each move behind the return of the one before and its laid instruction, then read
/// in from its read-out and resumed at one moment, ahead of the resumed workflow's first task.
fn resumed_behind(count: usize) -> Record {
    let scope = format!("\"{}\"", "s".repeat(180_000));
    let tells = "\"result.json\", \"tell\": \"allocation\"}";
    let text = text("x").replace("\"reports\"", &scope);
    let mut record = accepted(&text.replace("\"result.json\"}", tells));
    for _ in 0..count {
        record = returned(moved(record));
        let laid = Event::Laid {
            name: record.holder().expect("a holder").to_owned(),
            version: record.version(),
            ended: Laying::Laid,
        };
        record = record::task(record, vec![laid], at(1));
    }
    let set = Record::read_in(&record.read_out()).expect("the read-out reads in");
    set.resume(at(1)).expect("the set resumes")
}

/// The count over a duty that a resume took up is the whole record's: the installs of the
/// installation it left, the application of unknown end that the resume entered, and the resume's
/// own install and read. Behind 75 moves these are 76 installs, 1 application and 1 read, 154
/// inputs of the 156, and a move is taken; behind 76 they are 77, 1 and 1, 156, and it is refused
/// with that application in its line. A duty resumed at its count, 78 moves, reads the record's
/// own refusal ahead of the first task, by the version that stands and by the next. Rejects a
/// count of the resumed workflow's own history, 3 inputs, one that leaves out the resume's entry,
/// 155, a door that asks the count ahead of the record, and one that does not ask whether the
/// raise is owed.
#[test]
fn a_resumed_duty_is_counted_with_every_entry_its_record_holds() {
    let settling = |count| {
        let raised = record::task(resumed_behind(count), Vec::new(), at(1));
        returned(raised)
    };
    let record = settling(75);
    assert_eq!(record.opened_actions(), [76, 1, 1]);
    assert_eq!(door(&record, "zoe", 77), Ok(()));
    let record = settling(76);
    assert_eq!(record.opened_actions(), [77, 1, 1]);
    let refused = door(&record, "zoe", 78).expect_err("the count is reached");
    let words = "and the record opened 77 installs, 1 applications and 1 reads; the duty stays at \
                 version 78, the deadline of the duty alone still moves it, to the successor, and \
                 what remains is the answer of ada or the deadline of the request";
    assert!(refused.ends_with(words), "{refused}");
    let owed = resumed_behind(78);
    let line = "the duty resumes from version 79 and takes no transfer until its install returns";
    for expect in [79, 80] {
        assert_eq!(door(&owed, "zoe", expect), Err(line.to_owned()));
    }
}
