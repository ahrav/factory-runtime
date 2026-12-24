//! The room for the reply (issues 127 and 185): the count of moves a duty has under a request,
//! and the refusal at it. Each count is worked by hand from the pinned server's bounds of
//! 52,428,800 bytes, 51,200 events and 2,000 updates and from the reserve that issue 185 states;
//! none comes from the code under test.
//!
//! With `A` the bytes of the request's file as it encodes and 2,048 more, a move takes two `A`
//! and the reserve is 31 `A` and 1,048,576 bytes, so the bytes leave
//! `(51,380,224 - 31 A) / (2 A)` moves, and the events leave `50,200 / 20 = 2,510`.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use factory_runtime::update::record::{self, Acted, Event, Laying, Open, Read, Reading, Record};
use factory_runtime::update::{Request, RequestFile};
use factory_runtime::workflow::{door, moves, room};

/// The bytes of a path of 64 bytes, a plain one.
const PATH: &str = "/updates/of/the/reports/board/in/a/directory/of/its/own/req.json";

/// The text of a request whose file spells its change as `change`.
fn text(change: &str) -> String {
    format!(
        "{{\"version\": 0, \"id\": \"moves-1\", \"scope\": \"reports\", \
         \"responsibility\": \"board\", \"target\": \"board\", \"change\": \"{change}\", \
         \"owner\": \"ada\", \"successor\": \"lin\", \"duty_deadline_seconds\": 20, \
         \"deadline_seconds\": 120, \"result\": \"result.json\"}}"
    )
}

/// The request of that text, as its file at [`PATH`] carries it.
fn request(text: &str) -> Request {
    let carried = serde_json::json!({ "path": PATH, "text": text });
    let file: RequestFile = serde_json::from_value(carried).expect("the carried form decodes");
    Request::parse(file).expect("the reader accepts the request")
}

/// The most quote characters, each `\"` in the file, that a text of `bytes` bytes holds, 196,608
/// at the reader's bound, with one letter where a byte is left.
fn dense(bytes: usize) -> Request {
    let left = bytes - text("").len();
    let change = "x".repeat(left % 2) + &r#"\""#.repeat(left / 2);
    let text = text(&change);
    assert_eq!(text.len(), bytes);
    request(&text)
}

/// Such a request of 180,000 bytes, whose file encodes to 359,897: with `A` 361,945 the bytes
/// leave 40,159,929 / 723,890 = 55.5 moves.
fn quote_dense() -> Request {
    dense(180_000)
}

/// A request whose file encodes to `encoded` bytes, counted by hand: the object of the file
/// takes 21 bytes around its two strings, the path 64, and the text its own bytes and one more
/// for each of its quotes; letters for the change fill the rest.
fn encoding_to(encoded: usize) -> Request {
    let short = text("");
    let filled = 21 + PATH.len() + short.len() + short.matches('"').count();
    let request = request(&text(&"x".repeat(encoded - filled)));
    let file = serde_json::to_string(request.file()).expect("two strings encode");
    assert_eq!(file.len(), encoded);
    request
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

/// The table, at each size and at both sides of the step where the bytes take over from the
/// updates. Rejects a count of the text's own bytes where its form is twice as large, a reserve
/// left out, a move counted as one input, and no bound of updates.
#[test]
fn the_count_of_moves_is_the_one_worked_by_hand() {
    let table = [
        // A 2,048: 51,316,736 / 4,096 = 12,528, above the bound of updates.
        (0, 2_000),
        // A 12,746: 50,985,098 / 25,492 = 2,000.04.
        (10_698, 2_000),
        // A 12,747: 50,985,067 / 25,494 = 1,999.9.
        (10_699, 1_999),
        // A 18,432: 50,808,832 / 36,864 = 1,378.3.
        (16_384, 1_378),
        // A 67,584: 49,285,120 / 135,168 = 364.6.
        (65_536, 364),
        // A 198,656: 45,221,888 / 397,312 = 113.8.
        (196_608, 113),
        // A 395,264: 39,127,040 / 790,528 = 49.5, a text that encodes to twice its bytes whole.
        (393_216, 49),
    ];
    for (encoded, count) in table {
        assert_eq!(moves(encoded), count, "at {encoded} bytes");
    }
}

/// A duty that tells weighs each move's three tells beside its inputs. A tell takes `T`, its
/// summary as it encodes, 327 bytes and the scope's letters, and 1,024 more, with 5 events; the
/// reserve takes three for two of its 31 inputs. So the bytes leave
/// `(51,380,224 - 31 A - 46.5 T) / (2 A + 3 T)` moves, and the events `50,200 / (20 + 15)`.
///
/// - A scope of 7 letters, with the field: `A` 2,424 and `T` 1,358, so the bytes leave 5,743 and
///   the events 1,434.3. Without it `A` is 2,398 and the updates leave 2,000.
/// - One of 180,000, with it: `A` 182,417 and `T` 181,351, so 37,292,476 / 908,887 = 41.03.
///   Without it `A` is 182,391, so 45,726,103 / 364,782 = 125.4.
///
/// Rejects a count that knows no tell, one that weighs a tell by its bytes or by its events
/// alone, a reserve with no tells (50 moves), and tells weighed where the request asks for none.
#[test]
fn a_duty_that_tells_has_the_moves_that_its_tells_leave() {
    let plain = "\"result.json\"}";
    let tells = "\"result.json\", \"tell\": \"allocation\"}";
    let table = [
        (7, plain, 2_000),
        (7, tells, 1_434),
        (180_000, plain, 125),
        (180_000, tells, 41),
    ];
    for (letters, end, count) in table {
        let scope = format!("\"{}\"", "s".repeat(letters));
        let text = text("x").replace("\"reports\"", &scope);
        let request = request(&text.replace(plain, end));
        let mut record = Record::accept(request, at(0)).expect("the acceptance reads");
        for _ in 1..count {
            record = moved(record);
        }
        assert_eq!(room(&record), Ok(()), "{letters} letters, {end}");
        let refused = room(&moved(record));
        let refused = refused.expect_err(&format!("{count} moves, {letters} letters, {end}"));
        assert!(refused.contains(&format!(" {count} moves")), "{refused}");
    }
}

/// The size that the door reads is the file's as it encodes, to the byte: its path, its text
/// with each quote escaped, and the object around the two. By the table the bytes hold 2,000
/// moves at 10,698 bytes and 1,999 at 10,699, so a duty of 1,999 moves has one more under a file
/// of the first size and none under one of the second. Rejects a size that leaves out the path,
/// the escapes, the object's own bytes or the 2,048 beside the file.
#[test]
fn the_size_is_the_files_as_it_encodes_to_the_byte() {
    for (encoded, left) in [(10_698, true), (10_699, false)] {
        let mut record = Record::accept(encoding_to(encoded), at(0)).expect("the acceptance reads");
        for _ in 0..1_999 {
            record = moved(record);
        }
        assert_eq!(room(&record).is_ok(), left, "at {encoded} bytes");
    }
}

/// A duty under a quote-dense request of 180,000 bytes moves 55 times: at 54 moves a further
/// one is taken, and at 55 it is refused with the count, the engine's bounds, what the record
/// opened, the version that stays, what still moves the duty and what remains, with the record as
/// it stood. The door gives that refusal to a move that expects the version and to one that
/// expects the version a due handoff would take, which below the count it leaves to the
/// handler, and to any other version it gives the record's own refusal, the version that
/// stands. The record's own step, which a replay runs, takes the 56th.
/// Rejects a refusal in the handler's step, which would change what a replayed history gives, a
/// count off by one, words that ask for the same command again, a door with no count or with
/// none on either of the two moves, a count judged ahead of the record, and a door that leaves
/// to the handler a later version than the next.
#[test]
fn a_move_is_refused_at_the_count_at_the_door_alone() {
    let mut record = Record::accept(quote_dense(), at(0)).expect("the acceptance reads");
    for _ in 0..54 {
        record = moved(record);
    }
    assert_eq!(room(&record), Ok(()));
    for expect in [55, 56] {
        assert_eq!(door(&record, "zoe", expect), Ok(()));
    }
    let later = "expected version 57, the duty stands at version 55";
    assert_eq!(door(&record, "zoe", 57), Err(later.to_owned()));
    record = moved(record);
    let stood = record.clone();
    let refused = room(&record).expect_err("the count is reached");
    assert_eq!(
        refused,
        "no further move: under this request a history holds 55 moves with room for the reply, two \
         applications or reads counted as one, inside the bounds of the engine, 52428800 bytes \
         and 51200 events, and the record opened 55 installs, \
         0 applications and 0 reads; the duty stays at version 56, the deadline of the duty alone \
         still moves it, to the successor, and what remains is the answer of kai or the deadline \
         of the request"
    );
    for expect in [56, 57] {
        assert_eq!(door(&record, "zoe", expect), Err(refused.clone()));
    }
    let stale = "expected version 55, the duty stands at version 56";
    assert_eq!(door(&record, "zoe", 55), Err(stale.to_owned()));
    assert_eq!(record, stood);
    assert_eq!(moved(record).version(), 57);
}

/// Behind the handoff no deadline moves the duty on, and the refusal says so, at the door as
/// well, where the next version is the record's to refuse, since no handoff is due. Rejects a
/// refusal that promises a handoff that was made, a count of the transfers alone, a door that
/// holds the count only while a handoff may be due, and one that leaves the next version to the
/// handler where none can be.
#[test]
fn the_refusal_behind_the_handoff_names_no_deadline_that_moves_the_duty() {
    let mut record = Record::accept(quote_dense(), at(0)).expect("the acceptance reads");
    for _ in 0..54 {
        record = moved(record);
    }
    let record = record::task(record, Vec::new(), at(20));
    assert_eq!((record.version(), record.holder()), (56, Some("lin")));
    let refused = room(&record).expect_err("the handoff's install is the 55th");
    let words = "stays at version 56, no deadline moves it on, and what remains is the answer of \
                 lin or";
    assert!(refused.contains(words), "{refused}");
    assert_eq!(door(&record, "zoe", 56), Err(refused));
    let next = "expected version 57, the duty stands at version 56";
    assert_eq!(door(&record, "zoe", 57), Err(next.to_owned()));
}

/// What the refusal promises is so. At the count the answer of the one who holds the duty still
/// counts and opens its application, and the deadline of the duty still hands the duty to the
/// successor: the record's own step reads no count. Over the open application the refusal names
/// that stage as what remains, where the answer has counted, and gives what the record opened
/// by its kind, one application and no read; over the verification behind it, that stage.
/// Rejects a count that the record's step reads for an answer or for the handoff, applications
/// given as reads, and a refusal that names as what remains an answer that has counted.
#[test]
fn at_the_count_the_answer_still_counts_and_the_deadline_still_hands_the_duty_on() {
    let mut record = Record::accept(quote_dense(), at(0)).expect("the acceptance reads");
    for _ in 0..55 {
        record = moved(record);
    }
    let record = returned(record);
    assert!(room(&record).is_err());
    let answered = answered(record.clone());
    assert_eq!(answered.opened_actions(), [55, 1, 0]);
    let refused = room(&answered).expect_err("the count stands over the application");
    let words = "and the record opened 55 installs, 1 applications and 0 reads; the duty stays at \
                 version 56, no deadline moves it on, and what remains is the application that \
                 is open or the deadline of the request";
    assert!(refused.ends_with(words), "{refused}");
    let refused = room(&returned(answered)).expect_err("and over the verification");
    let words = "what remains is the verification that is open or the deadline of the request";
    assert!(refused.ends_with(words), "{refused}");
    let handed = record::task(record, Vec::new(), at(20));
    assert_eq!((handed.version(), handed.holder()), (57, Some("lin")));
}

/// At the count a version whose install spent its three tries takes no answer, and over a
/// verification reads nothing, so the refusal names the deadlines alone. Rejects one that names
/// an answer the record refuses, or a verification that cannot end.
#[test]
fn at_the_count_a_spent_install_leaves_the_deadlines_alone() {
    let accepted = Record::accept(quote_dense(), at(0)).expect("the acceptance reads");
    let verifying = returned(answered(accepted.clone()));
    for mut record in [accepted, verifying] {
        for _ in 0..54 {
            record = moved(record);
        }
        for seconds in [2, 4, 6] {
            record = record::task(end(record, Acted::Failed(None)), Vec::new(), at(seconds));
        }
        let refused = room(&record).expect_err("56 installs reach the count");
        let words = "what remains is the deadline of the request alone, as the install of that \
                     version failed";
        assert!(refused.ends_with(words), "{refused}");
        assert_eq!(answered(record.clone()).stage(), record.stage());
    }
}

/// A move whose install was tried again counts for each try: 53 moves with the last install's
/// second try, 1 second behind its failure, are 54, and one move more reaches the count at
/// version 55. Rejects a count of the versions.
#[test]
fn a_further_try_of_an_install_counts_as_a_move() {
    let mut record = Record::accept(quote_dense(), at(0)).expect("the acceptance reads");
    for _ in 0..53 {
        record = moved(record);
    }
    record = end(record, Acted::Failed(None));
    record = record::task(record, Vec::new(), at(2));
    assert_eq!(record.opened_actions(), [54, 0, 0]);
    assert_eq!(room(&record), Ok(()));
    record = moved(record);
    assert_eq!(record.version(), 55);
    assert!(room(&record).is_err());
}

/// A holder that answers ahead of each move has an application open at the move, whose end is
/// then unknown, so a read stands behind the next install: four inputs a move, the ones of the
/// install, the laying, the read and the application. Under the count of 55, 110 inputs, the
/// 28th move is taken at twice 27 installs, 27 applications and 27 reads, 108, and the 29th is
/// refused at 110; with one application more, at 109, a move is still taken. Rejects a count of
/// the installs alone, which takes a move that the history cannot hold, and an odd application
/// or read counted as a whole move.
#[test]
fn a_holder_that_answers_ahead_of_each_move_spends_the_count_in_half_the_moves() {
    let mut record = Record::accept(quote_dense(), at(0)).expect("the acceptance reads");
    for _ in 0..27 {
        record = returned(returned(moved(answered(record))));
    }
    assert_eq!(record.opened_actions(), [27, 27, 27]);
    assert_eq!(room(&record), Ok(()));
    let odd = answered(record.clone());
    assert_eq!(odd.opened_actions(), [27, 28, 27]);
    assert_eq!(room(&odd), Ok(()));
    record = moved(record);
    assert_eq!(record.opened_actions(), [28, 27, 27]);
    let refused = room(&record).expect_err("the inputs are spent");
    let words = "a history holds 55 moves with room for the reply, two applications or reads \
                 counted as one,";
    assert!(refused.contains(words), "{refused}");
    let opened = "the record opened 28 installs, 27 applications and 27 reads;";
    assert!(refused.contains(opened), "{refused}");
}

/// Behind the last move the history still holds the reply on the record's longest course, under a
/// quote-dense request at the text's bound: that move goes over an open application, then nearly
/// every step takes its three tries. In the course `m` is a move that the door admits, `!` the
/// answer, `f` a failed end or a read with no finding, `r` a return or a read of the change absent,
/// `u` an end unknown and `.` the duty's deadline. Each action that the record names is one input
/// of the file, and so are the start's and, with no owner, the resolution's: 98 of 49 moves and 31.
/// Rejects the reserve of 20, whose count of 55 leads to 141 inputs, above the bound.
#[test]
fn the_history_holds_the_reply_behind_the_last_move_on_the_longest_course() {
    let mut record = Record::accept(dense(196_608), at(0)).expect("the acceptance reads");
    let file = serde_json::to_string(record.request().file()).expect("two strings encode");
    let course = "mr".repeat(moves(file.len()) - 1) + "!mffrff.ffrffr!fffrfffruffrrf";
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
    assert!((inputs.len() + 2) * file.len() < 52_428_800 - 1_048_576);
    assert_eq!(inputs.len() + 2, 98 + 31);
}

/// Under a small request the engine's bound of 2,000 updates holds the installs alone: an
/// application and a read beside 1,999 moves leave the next one. Rejects a bound of updates
/// that counts what is no update.
#[test]
fn the_bound_of_updates_counts_the_installs_alone() {
    let mut record =
        answered(Record::accept(request(&text("x")), at(0)).expect("the acceptance reads"));
    record = end(record, Acted::Failed(None));
    for _ in 0..1_999 {
        record = moved(record);
    }
    assert_eq!(record.opened_actions(), [1_999, 1, 1]);
    assert_eq!(room(&record), Ok(()));
    assert!(room(&moved(record)).is_err());
}

/// The refusal names the limit that refused it. The request encodes to under 8,125 bytes, where
/// the events hold 2,510 moves and the updates 2,000: a holder that answered ahead of each of
/// 1,255 moves has 1,255 installs, applications and reads, twice 1,255 and 2,510 more, the 5,020
/// inputs of 2,510 moves, and its refusal says 2,510; a duty of 2,000 installs with none of the
/// others is refused by the updates and its refusal says 2,000, and so does the first duty's once
/// 745 moves more by the record's own step bring its installs to 2,000, where both limits refuse.
/// Rejects a line that gives the lesser of the two whichever refused, whose figure the opened
/// counts do not reach, and one that gives the moves of the events where the updates are spent.
#[test]
fn the_refusal_names_the_limit_that_refused_it() {
    let accepted = || Record::accept(request(&text("x")), at(0)).expect("the acceptance reads");
    let mut answering = accepted();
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
    let mut moving = accepted();
    for _ in 0..2_000 {
        moving = moved(moving);
    }
    let refused = room(&moving).expect_err("the updates are spent");
    let words = "no further move: a duty has 2000 moves, the updates that the engine takes of it, \
                 and the record opened 2000 installs, 0 applications and 0 reads;";
    assert!(refused.starts_with(words), "{refused}");
}

/// The duty of the quote-dense request moved `count` times, each move behind the return of the
/// one before and its laid instruction, then read in from its read-out and resumed at one moment,
/// ahead of the resumed workflow's first task.
fn resumed_behind(count: usize) -> Record {
    let mut record = Record::accept(quote_dense(), at(0)).expect("the acceptance reads");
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
/// own install and read. Behind 52 moves these are 53 installs, 1 application and 1 read, 108
/// inputs of the 110, and a move is taken; behind 53 they are 54, 1 and 1, 110, and it is refused
/// with that application in its line. A duty resumed at its count, 55 moves, reads the record's
/// own refusal ahead of the first task, by the version that stands and by the next. Rejects a
/// count of the resumed workflow's own history, 3 inputs, one that leaves out the resume's entry,
/// 109, a door that asks the count ahead of the record, and one that does not ask whether the
/// raise is owed.
#[test]
fn a_resumed_duty_is_counted_with_every_entry_its_record_holds() {
    let settling = |count| {
        let raised = record::task(resumed_behind(count), Vec::new(), at(1));
        returned(raised)
    };
    let record = settling(52);
    assert_eq!(record.opened_actions(), [53, 1, 1]);
    assert_eq!(door(&record, "zoe", 54), Ok(()));
    let record = settling(53);
    assert_eq!(record.opened_actions(), [54, 1, 1]);
    let refused = door(&record, "zoe", 55).expect_err("the count is reached");
    let words = "and the record opened 54 installs, 1 applications and 1 reads; the duty stays at \
                 version 55, the deadline of the duty alone still moves it, to the successor, and \
                 what remains is the answer of kai or the deadline of the request";
    assert!(refused.ends_with(words), "{refused}");
    let owed = resumed_behind(55);
    let line = "the duty resumes from version 56 and takes no transfer until its install returns";
    for expect in [56, 57] {
        assert_eq!(door(&owed, "zoe", expect), Err(line.to_owned()));
    }
}
