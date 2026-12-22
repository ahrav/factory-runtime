//! The record's read-out as a file, and the times it holds. Every expectation is written by hand
//! here: the JSON texts of a record brought through a scripted course by the transition
//! function, and the moments as RFC 3339 text, worked from the calendar.
//!
//! Group 1, the file is whole: the read-out at the acceptance, with the application open, with
//! the reply open and closed, against a text written by hand, byte for byte. Rejects a field left
//! out, a field written as `null` or as an empty list, and fields in another order. Each
//! hand-written text of the application open and of the reply closed reads in as the record the
//! course built, equal in every field, the name whose answer counted behind a refused one and the
//! stages' ends among them. Rejects a read-in that takes the first answer for the counted one.
//!
//! Group 2, the times: the formatter against instants worked by hand, leap days, a century that
//! is no leap year, the first and the last day of each month, the last millisecond of a year and
//! a moment ahead of 1970 among them, and the reader of that form, which gives each whole
//! millisecond back and refuses another form or a date outside the calendar. Rejects wrong
//! calendar arithmetic either way.
//!
//! Group 3, the cap on the query's answer, counted in the bytes of the read-out as it travels.
//!
//! Group 4, the sizes: one quote-dense request at the reader's bound on its text, with fixed
//! paths, names and record state, against ceilings on its carried form and on its read-out at the
//! acceptance as a query's encoded answer. Rejects a format that grows either.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use factory_runtime::update::record::{self, Acted, Event, Read, Reading, Record};
use factory_runtime::update::{parse_rfc3339, rfc3339, Request, RequestFile};
use factory_runtime::workflow::capped;

/// The request's text, one line, as its file holds it.
const TEXT: &str = r#"{"version": 0, "id": "form-1", "scope": "reports", "responsibility": "board", "target": "board", "change": "Add a row", "owner": "ada", "successor": "lin", "duty_deadline_seconds": 20, "deadline_seconds": 120, "result": "result.json"}"#;

/// The read-out with the application open: the owner's instruction laid at 1 s, a stranger's
/// answer refused at 1.5 s, the owner's counted at 2 s.
const APPLYING: &str = r#"{
  "version": 0,
  "request": {
    "path": "/updates/request.json",
    "text": "{\"version\": 0, \"id\": \"form-1\", \"scope\": \"reports\", \"responsibility\": \"board\", \"target\": \"board\", \"change\": \"Add a row\", \"owner\": \"ada\", \"successor\": \"lin\", \"duty_deadline_seconds\": 20, \"deadline_seconds\": 120, \"result\": \"result.json\"}"
  },
  "accepted_at": "2027-01-01T00:00:00.000Z",
  "state": "held",
  "holder": "ada",
  "authority_version": 1,
  "versions": [
    {
      "version": 1,
      "holder": "ada",
      "cause": "accepted",
      "at": "2027-01-01T00:00:00.000Z"
    }
  ],
  "successor": "lin",
  "open": [
    {
      "kind": "timer",
      "deadline": "request",
      "due": "2027-01-01T00:02:00.000Z"
    },
    {
      "kind": "apply",
      "evidence": "/updates/runs/form-1/apply"
    }
  ],
  "instructions": [
    {
      "to": "ada",
      "version": 1,
      "file": "/updates/assignments/ada/form-1.md",
      "at": "2027-01-01T00:00:01.000Z"
    }
  ],
  "answers": [
    {
      "name": "noor",
      "at": "2027-01-01T00:00:01.500Z",
      "verdict": "refused",
      "reason": "the duty is ada's"
    },
    {
      "name": "ada",
      "at": "2027-01-01T00:00:02.000Z",
      "verdict": "counted"
    }
  ],
  "actions": [
    {
      "number": 1,
      "kind": "apply",
      "holder": "ada",
      "version": 1,
      "started_at": "2027-01-01T00:00:02.000Z",
      "outcome": "open"
    }
  ]
}
"#;
/// The read-out behind the result: the application passed at 3 s, the verification at 4.25 s
/// with its revision, and the reply wrote the result at 5 s.
const CLOSED: &str = r#"{
  "version": 0,
  "request": {
    "path": "/updates/request.json",
    "text": "{\"version\": 0, \"id\": \"form-1\", \"scope\": \"reports\", \"responsibility\": \"board\", \"target\": \"board\", \"change\": \"Add a row\", \"owner\": \"ada\", \"successor\": \"lin\", \"duty_deadline_seconds\": 20, \"deadline_seconds\": 120, \"result\": \"result.json\"}"
  },
  "accepted_at": "2027-01-01T00:00:00.000Z",
  "state": "closed",
  "holder": "ada",
  "authority_version": 1,
  "versions": [
    {
      "version": 1,
      "holder": "ada",
      "cause": "accepted",
      "at": "2027-01-01T00:00:00.000Z"
    }
  ],
  "successor": "lin",
  "target_revision": "4f2c",
  "instructions": [
    {
      "to": "ada",
      "version": 1,
      "file": "/updates/assignments/ada/form-1.md",
      "at": "2027-01-01T00:00:01.000Z"
    }
  ],
  "answers": [
    {
      "name": "noor",
      "at": "2027-01-01T00:00:01.500Z",
      "verdict": "refused",
      "reason": "the duty is ada's"
    },
    {
      "name": "ada",
      "at": "2027-01-01T00:00:02.000Z",
      "verdict": "counted"
    }
  ],
  "actions": [
    {
      "number": 1,
      "kind": "apply",
      "holder": "ada",
      "version": 1,
      "started_at": "2027-01-01T00:00:02.000Z",
      "ended_at": "2027-01-01T00:00:03.000Z",
      "outcome": "completed",
      "evidence": "/updates/runs/form-1/apply/attempt-1/evidence.md",
      "found": "present"
    },
    {
      "number": 2,
      "kind": "verify",
      "holder": "ada",
      "version": 1,
      "started_at": "2027-01-01T00:00:03.000Z",
      "ended_at": "2027-01-01T00:00:04.250Z",
      "outcome": "completed",
      "evidence": "/updates/runs/form-1/verify/attempt-1/evidence.md",
      "found": "present",
      "revision": "4f2c"
    }
  ],
  "result": {
    "version": 0,
    "id": "form-1",
    "outcome": "completed",
    "answered_by": "ada",
    "evidence": "/updates/runs/form-1/verify/attempt-1/evidence.md",
    "live_adoption": "pending"
  }
}
"#;
/// What the read-out at the acceptance holds behind `successor`, where [`APPLYING`] holds its
/// own `open` and its lists: both timers, the laying and the awaited answer, and no list that
/// holds nothing.
const ACCEPTED_OPEN: &str = r#"  "open": [
    {
      "kind": "timer",
      "deadline": "request",
      "due": "2027-01-01T00:02:00.000Z"
    },
    {
      "kind": "timer",
      "deadline": "duty",
      "due": "2027-01-01T00:00:20.000Z"
    },
    {
      "kind": "lay",
      "name": "ada",
      "evidence": "/updates/assignments/ada/form-1.md"
    },
    {
      "kind": "answer",
      "name": "ada"
    }
  ]
}
"#;
/// What the read-out holds in the place of [`CLOSED`]'s `target_revision` while the reply is
/// open, behind the verification that passed at 4.25 s: the revision, then the open reply with
/// the result's file.
const REPLY_OPEN: &str = r#"  "target_revision": "4f2c",
  "open": [
    {
      "kind": "reply",
      "evidence": "/updates/result.json"
    }
  ],
"#;

/// The moment `millis` behind the course's acceptance, 2027-01-01T00:00:00.000Z: 20819 days of
/// 86400 seconds behind 1970-01-01, for 57 years of 365 days and 14 leap days.
fn at(millis: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(20_819 * 86_400) + Duration::from_millis(millis)
}

#[test]
fn the_read_out_holds_every_field_that_holds_something_in_the_tables_order() {
    let carried = serde_json::json!({ "path": "/updates/request.json", "text": TEXT });
    let file: RequestFile = serde_json::from_value(carried).expect("the carried form decodes");
    let request = Request::parse(file).expect("the request reads");
    let laid = Event::Laid {
        name: "ada".to_owned(),
        version: 1,
        ok: true,
    };
    let answer = |name: &str| Event::Answer {
        name: Some(name.to_owned()),
        authority: None,
    };
    let course = [(laid, 1000), (answer("noor"), 1500), (answer("ada"), 2000)];
    let step = |record, (event, millis): &(Event, u64)| {
        record::task(record, vec![event.clone()], at(*millis))
    };
    let accepted = Record::accept(request, at(0));
    let (head, _) = APPLYING
        .split_once("  \"open\": [")
        .expect("the open of APPLYING");
    assert_eq!(accepted.read_out(), format!("{head}{ACCEPTED_OPEN}"));
    let applying = course.iter().fold(accepted, step);
    assert_eq!(applying.read_out(), APPLYING);
    let read = Record::read_in(APPLYING).expect("the read-out reads in");
    assert_eq!(read, applying, "the read-in rebuilds the record whole");

    let read = Reading {
        evidence: "/updates/runs/form-1/verify/attempt-1/evidence.md".into(),
        revision: Some("4f2c".to_owned()),
        found: Some("present".to_owned()),
    };
    let course = [
        (
            Event::Applied {
                number: 1,
                ended: Acted::Completed("/updates/runs/form-1/apply/attempt-1/evidence.md".into()),
            },
            3000,
        ),
        (
            Event::Verified {
                number: 2,
                ended: Read::Passed(read),
            },
            4250,
        ),
        (Event::Replied { ok: true }, 5000),
    ];
    // While the reply is open the read-out is CLOSED with no result, and with the open reply
    // behind the revision.
    let replying = course[..2].iter().fold(applying, step);
    let (head, _) = CLOSED
        .split_once(",\n  \"result\": {")
        .expect("the result of CLOSED");
    let head = head.replace("  \"target_revision\": \"4f2c\",\n", REPLY_OPEN);
    assert_eq!(replying.read_out(), format!("{head}\n}}\n"));
    let closed = step(replying, &course[2]);
    assert_eq!(closed.read_out(), CLOSED);
    let read = Record::read_in(CLOSED).expect("the read-out reads in");
    assert_eq!(read, closed, "the read-in rebuilds the record whole");
    // The request a read-out carries reads to the result beside the carried path, with no file
    // and no working directory read; a read-out that carries no such request is refused.
    let carried = record::request_of(CLOSED).expect("the read-out carries its request");
    assert_eq!(carried.result().to_str(), Some("/updates/result.json"));
    let other = CLOSED.replace("\\\"version\\\": 0", "\\\"version\\\": 1");
    assert!(record::request_of("{}").is_err() && record::request_of(&other).is_err());
}

/// Group 4: the request of [`TEXT`] with a change of one `x` and 98,191 quote characters, each
/// spelled `\"` in the file, is a text of 196,608 bytes, the reader's bound. Each form that carries
/// the text escapes it again: the serialized `RequestFile` spells each of those quotes in four
/// bytes, and the read-out as a query's answer, a string as JSON, in eight. The ceilings are the
/// sizes measured at the bound, 393,070 and 786,757 bytes; the second is 261,819 bytes under
/// 1 MiB, the cap on that answer. They are this fixture's sizes, no maxima of requests.
#[test]
fn a_quote_dense_request_at_the_bound_stays_inside_its_measured_ceilings() {
    let text = TEXT.replace("Add a row", &format!("x{}", r#"\""#.repeat(98_191)));
    let carried = serde_json::json!({ "path": "/updates/request.json", "text": text });
    let file: RequestFile = serde_json::from_value(carried).expect("the carried form decodes");
    let input = serde_json::to_vec(&file).expect("the carried form encodes");
    let request = Request::parse(file).expect("the reader accepts a text at its bound");
    let read_out = Record::accept(request, at(0)).read_out();
    let answer = serde_json::to_vec(&read_out).expect("a string encodes");
    assert_eq!(text.len(), 196_608);
    assert!(
        input.len() <= 393_070 && answer.len() <= 786_757,
        "the serialized RequestFile is {} bytes and the encoded answer {} bytes",
        input.len(),
        answer.len()
    );
}

#[test]
fn a_moment_reads_as_rfc_3339_in_utc_to_the_millisecond() {
    let at = |seconds: u64, millis: u64| {
        UNIX_EPOCH + Duration::from_secs(seconds) + Duration::from_millis(millis)
    };
    // Each count of seconds is the day's count from 1970-01-01 times 86400, plus the time of
    // day: 2000-02-29 is day 11016, 2024-02-29 day 19782, 2024-08-01 day 19936, 2027-01-01 day
    // 20819, and 2100-03-01 day 47541, behind a 28 February, since 2100 is no leap year.
    let moments = [
        (UNIX_EPOCH, "1970-01-01T00:00:00.000Z"),
        (
            UNIX_EPOCH + Duration::from_nanos(999_999),
            "1970-01-01T00:00:00.000Z",
        ),
        (
            UNIX_EPOCH - Duration::from_millis(1),
            "1969-12-31T23:59:59.999Z",
        ),
        (at(951_782_400, 0), "2000-02-29T00:00:00.000Z"),
        (at(1_709_164_800 + 45_296, 789), "2024-02-29T12:34:56.789Z"),
        (at(1_722_470_399, 999), "2024-07-31T23:59:59.999Z"),
        (at(1_722_470_400, 0), "2024-08-01T00:00:00.000Z"),
        (at(1_798_761_599, 999), "2026-12-31T23:59:59.999Z"),
        (at(1_798_761_600, 0), "2027-01-01T00:00:00.000Z"),
        (at(4_107_542_399, 0), "2100-02-28T23:59:59.000Z"),
        (at(4_107_542_400, 0), "2100-03-01T00:00:00.000Z"),
    ];
    for (moment, text) in moments {
        assert_eq!(rfc3339(moment), text);
        let sub_milli = moment
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos() % 1_000_000);
        if sub_milli == 0 {
            assert_eq!(parse_rfc3339(text), Some(moment), "{text}");
        }
    }
    let other = [
        "2027-01-01T00:00:00Z",
        "2027-01-01T00:00:00.000+00:00",
        "2027-01-01 00:00:00.000Z",
        "2100-02-29T00:00:00.000Z",
        "2027-13-01T00:00:00.000Z",
        "2027-01-01T24:00:00.000Z",
    ];
    for text in other {
        assert_eq!(parse_rfc3339(text), None, "{text}");
    }
    // Each month of 2027, which is no leap year, by the count of days ahead of it in the year
    // and by its length: its first day's first second and its last day's last.
    let months = [
        (0, 31),
        (31, 28),
        (59, 31),
        (90, 30),
        (120, 31),
        (151, 30),
        (181, 31),
        (212, 31),
        (243, 30),
        (273, 31),
        (304, 30),
        (334, 31),
    ];
    for (month, (ahead, length)) in (1..).zip(months) {
        let first = at((20_819 + ahead) * 86_400, 0);
        let last = first + Duration::from_secs(length * 86_400 - 1);
        assert_eq!(rfc3339(first), format!("2027-{month:02}-01T00:00:00.000Z"));
        assert_eq!(
            rfc3339(last),
            format!("2027-{month:02}-{length}T23:59:59.000Z")
        );
    }
}

/// Group 3, the answer's cap of 1,048,576 bytes, each size worked by hand: a text travels as a
/// JSON string, between two quotes, a quote character and an `é` as two bytes each. At the cap
/// the answer is the text; one byte above, the query's refusal with both figures. Rejects no cap
/// and a cap on the text's bytes or characters: quotes and `é` hold half the cap of those.
#[test]
fn an_answer_at_the_cap_is_given_and_one_encoded_byte_above_it_is_refused() {
    const CAP: usize = 1_048_576;
    let texts = [
        ("x".repeat(CAP - 2), CAP),
        ("x".repeat(CAP - 1), CAP + 1),
        ("\"".repeat(CAP / 2 - 1), CAP),
        ("\"".repeat(CAP / 2 - 1) + "x", CAP + 1),
        ("é".repeat(CAP / 2 - 1), CAP),
        ("é".repeat(CAP / 2 - 1) + "x", CAP + 1),
    ];
    for (text, bytes) in texts {
        let refusal = format!(
            "the record's encoded answer holds {bytes} bytes, above the cap of {CAP} bytes"
        );
        let (given, refused) = (capped(text.clone()), bytes > CAP);
        let expected = if refused { Err(refusal) } else { Ok(text) };
        assert!(given == expected, "at {bytes} bytes: {:?}", given.err());
    }
}
