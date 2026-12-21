//! The record's read-out as a file, and the times it holds. Every expectation is written by hand
//! here: the JSON texts of a record brought through a scripted course by the transition
//! function, and the moments as RFC 3339 text, worked from the calendar.
//!
//! Group 1, the file is whole: the read-out with the application open and closed, against a
//! text written by hand, byte for byte. Rejects a field left out, a field written as `null`,
//! and fields in another order. Each hand-written text reads in as the record the course built,
//! equal in every field, the name whose answer counted behind a refused one and the stages' ends
//! among them. Rejects a read-in that takes the first answer for the counted one.
//!
//! Group 2, the times: the formatter against instants worked by hand, leap days, a century that
//! is no leap year, the last millisecond of a year and a moment ahead of 1970 among them, and
//! the reader of that form, which gives each whole millisecond back and refuses another form or
//! a date outside the calendar. Rejects wrong calendar arithmetic either way.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use factory_runtime::update::record::{self, Event, Reading, Record};
use factory_runtime::update::{parse_rfc3339, rfc3339, Request, RequestFile};

/// The request's text, one line, as its file holds it.
const TEXT: &str = r#"{"version": 0, "id": "form-1", "target": "board", "change": "Add a row", "owner": "ada", "successor": "lin", "duty_deadline_seconds": 20, "deadline_seconds": 120, "result": "result.json"}"#;

/// The read-out with the application open: the owner's instruction laid at 1 s, a stranger's
/// answer refused at 1.5 s, the owner's counted at 2 s.
const APPLYING: &str = r#"{
  "version": 0,
  "request": {
    "path": "/updates/request.json",
    "text": "{\"version\": 0, \"id\": \"form-1\", \"target\": \"board\", \"change\": \"Add a row\", \"owner\": \"ada\", \"successor\": \"lin\", \"duty_deadline_seconds\": 20, \"deadline_seconds\": 120, \"result\": \"result.json\"}"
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
    "text": "{\"version\": 0, \"id\": \"form-1\", \"target\": \"board\", \"change\": \"Add a row\", \"owner\": \"ada\", \"successor\": \"lin\", \"duty_deadline_seconds\": 20, \"deadline_seconds\": 120, \"result\": \"result.json\"}"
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
      "evidence": "/updates/runs/form-1/apply/attempt-1/evidence.md"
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
        ok: true,
    };
    let course = [
        (laid, 1000),
        (Event::Answer("noor".to_owned()), 1500),
        (Event::Answer("ada".to_owned()), 2000),
    ];
    let step =
        |record, (event, millis): &(Event, u64)| record::transition(record, event, at(*millis));
    let applying = course.iter().fold(Record::accept(request, at(0)), step);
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
            Event::Applied(Ok("/updates/runs/form-1/apply/attempt-1/evidence.md".into())),
            3000,
        ),
        (Event::Verified(Ok(read)), 4250),
        (Event::Replied { ok: true }, 5000),
    ];
    let closed = course.iter().fold(applying, step);
    assert_eq!(closed.read_out(), CLOSED);
    let read = Record::read_in(CLOSED).expect("the read-out reads in");
    assert_eq!(read, closed, "the read-in rebuilds the record whole");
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
}
