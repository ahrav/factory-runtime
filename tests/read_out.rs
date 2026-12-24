//! The record's read-out as a file, and the times it holds. Every expectation is written by hand
//! here or read by eye in the contract's fixtures: the JSON texts of a record brought through a
//! scripted course by the transition function, and the moments as RFC 3339 text, worked from the
//! calendar.
//!
//! Group 1, the read-out in the contract: each of the five fixtures under
//! `docs/contract/v0/record`, one read-out of each state, is byte for byte the read-out of its
//! scripted course, with no stack; and the tables of part 11 of `docs/contract/v0.md` hold the
//! read-outs of those five courses and of the courses that reach what the five do not: an awaited
//! answer with its laying, an open reply, the cause `deadline`, a wait for the next attempt, a
//! refusal at the target, spent
//! installs, two entries of one name, a laying behind the task that stopped naming it, a
//! resolution that found no holder, a laying that the engine ended at its bound, one that
//! failed for good, a read open ahead of a laying and an awaited answer, and a duty resumed from a
//! checkpoint, which alone writes the cause `resume`. Every
//! field name and every fixed word that a read-out holds stands in its list's table, in the
//! table's order, each open entry holds fields its kind's row names, each held by one entry of
//! that kind at least, and every field and every
//! fixed word a table names stands in one read-out at least. Rejects a fixture edited by hand, a
//! field added to the read-out and left out of the document, a table that names a field or a word
//! the read-out does not write, a field left out, written as `null` or as an empty list, and
//! fields in another order. Each `Word` table holds its field's words, the kinds of `open` stand
//! in the order of its `Kind` table, and the request's fields are its row's, in the row's order.
//! Each value has the JSON form that its row's `Type` states, and a field whose row's `Written`
//! reads `always` stands in every object of its list. Rejects a table that types a field as the
//! read-out does not write it, and one that states `always` of a field an entry leaves out.
//! The courses beside the fixtures exercise part 11's rules for an end's cause, an open reply,
//! the wait between two attempts, spent installs, the instructions, a read behind a due moment
//! and a read behind an application of unknown end.
//!
//! Group 2, the times: the formatter against instants worked by hand, leap days, a century that
//! is no leap year, the first and the last day of each month, the last millisecond of a year and
//! a moment ahead of 1970 among them, and the reader of that form, which gives each whole
//! millisecond back and refuses another form or a date outside the calendar. Rejects wrong
//! calendar arithmetic either way.
//!
//! Group 3, the cap on the query's answer, counted in the bytes of the read-out as it travels, and
//! the read-out held to it: a record above the cap reads out with the newest entries of its lists
//! and the count of those left out, against the whole read-out of the same record and lengths
//! counted by hand.
//!
//! Group 4, the sizes: one quote-dense request at the reader's bound on its text, with fixed
//! paths, names and record state, against ceilings on its carried form and on its read-out at the
//! acceptance as a query's encoded answer. Rejects a format that grows either.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use factory_runtime::update::record::{
    self, Acted, Deadline, Event, Laying, Read, Reading, Record,
};
use factory_runtime::update::{parse_rfc3339, rfc3339, Request, RequestFile};
use factory_runtime::workflow::capped;
use serde_json::Value;

/// The request's text, one line, as its file holds it.
const TEXT: &str = r#"{"version": 0, "id": "form-1", "scope": "reports", "responsibility": "board", "target": "board", "change": "Add a row", "owner": "ada", "successor": "lin", "duty_deadline_seconds": 20, "deadline_seconds": 120, "result": "result.json"}"#;
/// The same request with no pair, whose address a holders file resolves.
const UNPAIRED: &str = r#"{"version": 0, "id": "form-1", "scope": "reports", "responsibility": "board", "target": "board", "change": "Add a row", "duty_deadline_seconds": 20, "deadline_seconds": 120, "result": "result.json"}"#;

/// The moment `millis` behind the course's acceptance, 2027-01-01T00:00:00.000Z: 20819 days of
/// 86400 seconds behind 1970-01-01, for 57 years of 365 days and 14 leap days.
fn at(millis: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(20_819 * 86_400) + Duration::from_millis(millis)
}

/// The record of the request `text` as its acceptance at 0 s leaves it, its file at
/// `/updates/request.json`.
fn accept(text: &str) -> Record {
    let carried = serde_json::json!({ "path": "/updates/request.json", "text": text });
    let file: RequestFile = serde_json::from_value(carried).expect("the carried form decodes");
    Record::accept(Request::parse(file).expect("the request reads"), at(0))
        .expect("the acceptance reads")
}

/// `record` behind each event of `course`, each in a task of its own at its moment in
/// milliseconds behind the acceptance.
fn run(record: Record, course: &[(Event, u64)]) -> Record {
    course.iter().fold(record, |record, (event, millis)| {
        record::task(record, vec![event.clone()], at(*millis))
    })
}

/// The end of the laying of `name`'s instruction under `version`, with its file laid.
fn laid(name: &str, version: u64) -> Event {
    Event::Laid {
        name: name.to_owned(),
        version,
        ended: Laying::Laid,
    }
}

/// An answer in `name`, naming `authority` where given.
fn answer(name: &str, authority: Option<u64>) -> Event {
    Event::Answer {
        name: Ok(name.to_owned()),
        authority,
    }
}

/// A transfer to `to` that expects the version `expect`.
fn transfer(to: &str, expect: u64) -> Event {
    Event::Transfer {
        to: to.to_owned(),
        expect,
    }
}

/// The evidence of the attempt `attempt` of `stage`, beside the result.
fn evidence(stage: &str, attempt: u8) -> PathBuf {
    PathBuf::from(format!(
        "/updates/runs/form-1/{stage}/attempt-{attempt}/evidence.md"
    ))
}

/// The owner's instruction laid at 1 s, a stranger's answer refused at 1.5 s and the owner's
/// counted at 2 s: the application is open.
fn held() -> Record {
    let course = [
        (laid("ada", 1), 1000),
        (answer("noor", None), 1500),
        (answer("ada", None), 2000),
    ];
    run(accept(TEXT), &course)
}

/// Behind [`held`], the application passed at 3 s and the verification at 4.25 s with its
/// revision: the reply is open.
fn replying() -> Record {
    let read = Reading {
        evidence: evidence("verify", 1),
        revision: Some("4f2c".to_owned()),
        found: Some("present".to_owned()),
    };
    let applied = Acted::Completed(evidence("apply", 1));
    let course = [
        (
            Event::Applied {
                number: 1,
                ended: applied,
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
    ];
    run(held(), &course)
}

/// Behind [`replying`], the reply wrote the result at 5 s.
fn closed() -> Record {
    run(replying(), &[(Event::Replied { ok: true }, 5000)])
}

/// The owner's instruction laid at 1 s, then a transfer to the successor at 3 s: version 2
/// waits for its install.
fn moving() -> Record {
    run(
        accept(TEXT),
        &[(laid("ada", 1), 1000), (transfer("lin", 1), 3000)],
    )
}

/// Behind [`held`], the request's deadline at 120 s over the open application, which the record
/// ends `unknown`: the close takes version 2 with no holder, its install returns at 121 s, and the
/// close's read is open.
fn closing() -> Record {
    let installed = Acted::Completed(evidence("install", 1));
    let course = [
        (Event::Due(Deadline::Request), 120_000),
        (
            Event::Installed {
                number: 2,
                ended: installed,
            },
            121_000,
        ),
    ];
    run(held(), &course)
}

/// The five fixtures by name, each the state of its read-out, with the record of its course.
fn fixtures() -> [(&'static str, Record); 5] {
    [
        ("unassigned", accept(UNPAIRED)),
        ("held", held()),
        ("moving", moving()),
        ("closing", closing()),
        ("closed", closed()),
    ]
}

/// The owner's instruction laid at 1 s and no answer; the task at the duty's deadline, 20 s,
/// hands the duty to the successor under version 2, whose answer at 21 s that names it is
/// refused while its install has not returned.
fn handed_on() -> Record {
    let course = [
        (laid("ada", 1), 1000),
        (Event::Due(Deadline::Duty), 20_000),
        (answer("lin", Some(2)), 21_000),
    ];
    run(accept(TEXT), &course)
}

/// Behind [`held`], the application failed at 3 s with evidence, and the read behind it at 3.5 s
/// found the change absent: the second application waits for 4 s, 1 second behind the first's
/// failed end.
fn waiting() -> Record {
    let absent = Reading {
        evidence: evidence("verify", 1),
        revision: None,
        found: Some("absent".to_owned()),
    };
    let course = [
        (
            Event::Applied {
                number: 1,
                ended: Acted::Failed(Some(evidence("apply", 1))),
            },
            3000,
        ),
        (
            Event::Verified {
                number: 2,
                ended: Read::Failed(Some(absent)),
            },
            3500,
        ),
    ];
    run(held(), &course)
}

/// Behind [`waiting`], the timer of the wait opened the second application at 4 s, the target
/// refused it at 4.5 s, and the reply wrote the result at 5 s.
fn refused() -> Record {
    let course = [
        (Event::Due(Deadline::Attempt), 4000),
        (
            Event::Applied {
                number: 3,
                ended: Acted::Refused(Some(evidence("apply", 2))),
            },
            4500,
        ),
        (Event::Replied { ok: true }, 5000),
    ];
    run(waiting(), &course)
}

/// Behind [`moving`], the first `count` installs of version 2 failed, of the three it allows: the
/// first at 4 s; the second, opened at 5 s, 1 second behind that end, at 6 s; and the third,
/// opened at 8 s, 2 seconds behind the second's end, at 9 s.
fn failed_installs(count: usize) -> Record {
    let failed = |number: usize| Event::Installed {
        number,
        ended: Acted::Failed(Some(evidence("install", number as u8))),
    };
    let course = [
        (failed(1), 4000),
        (Event::Due(Deadline::Attempt), 5000),
        (failed(2), 6000),
        (Event::Due(Deadline::Attempt), 8000),
        (failed(3), 9000),
    ];
    run(moving(), &course[..2 * count - 1])
}

/// The owner's instruction laid at 1 s; a transfer to the successor at 2 s, whose install
/// returned at 3 s and whose instruction was laid at 4 s; a transfer back to the owner at 5 s,
/// whose install returned at 6 s and whose instruction was laid at 7 s.
fn returned() -> Record {
    let installed = |number: usize| Event::Installed {
        number,
        ended: Acted::Completed(evidence("install", number as u8)),
    };
    let course = [
        (laid("ada", 1), 1000),
        (transfer("lin", 1), 2000),
        (installed(1), 3000),
        (laid("lin", 2), 4000),
        (transfer("ada", 2), 5000),
        (installed(2), 6000),
        (laid("ada", 3), 7000),
    ];
    run(accept(TEXT), &course)
}

/// The request's deadline at 120 s ends the assignment ahead of the laying's end, which comes at
/// 121 s: the task at 120 s, which read the deadline that bounds the laying, lists it as failed.
fn late() -> Record {
    let course = [
        (Event::Due(Deadline::Request), 120_000),
        (laid("ada", 1), 121_000),
    ];
    run(accept(TEXT), &course)
}

/// The reason of a laying that the instruction's directory refused, as its last try's error.
const REFUSED: &str = "/updates/assignments/ada: Permission denied (os error 13)";

/// The end of the owner's laying under version 1 with no file laid, for good, for `reason`.
fn unlaid(reason: &str) -> Event {
    Event::Laid {
        name: "ada".to_owned(),
        version: 1,
        ended: Laying::Failed(reason.to_owned()),
    }
}

/// The engine's end of the owner's laying under version 1 at the bound of its tries, with
/// [`REFUSED`] as the last try's error.
fn outlasted() -> Event {
    Event::Laid {
        name: "ada".to_owned(),
        version: 1,
        ended: Laying::Outlasted(REFUSED.to_owned()),
    }
}

/// The resolution of the unpaired request's address found no holder at 5 s.
fn unresolved() -> Record {
    let reason =
        "the worker's holders file names no holder of scope reports and responsibility board";
    run(
        accept(UNPAIRED),
        &[(Event::Resolved(Err(reason.to_owned())), 5000)],
    )
}

/// The engine ended the owner's laying's tries at 15 s, where the next try would have fallen
/// behind their bound, the duty's deadline; the task at that deadline lists it with the last
/// try's error.
fn overtaken() -> Record {
    let course = [(outlasted(), 15_000), (Event::Due(Deadline::Duty), 20_000)];
    run(accept(TEXT), &course)
}

/// The owner's laying failed for good at 1 s, refused by the instruction's directory.
fn failed() -> Record {
    run(accept(TEXT), &[(unlaid(REFUSED), 1000)])
}

/// The open application of [`held`] ends `unknown` at 3 s, and the read at 4 s finds the change
/// present.
fn unreported() -> Record {
    let present = Reading {
        evidence: evidence("verify", 1),
        revision: None,
        found: Some("present".to_owned()),
    };
    let ended = Acted::Unknown("it missed its heartbeat".to_owned());
    let course = [
        (Event::Applied { number: 1, ended }, 3000),
        (
            Event::Verified {
                number: 2,
                ended: Read::Passed(present),
            },
            4000,
        ),
    ];
    run(held(), &course)
}

/// Behind [`held`], a transfer to the successor at 3 s over the open application, which ends
/// `unknown`: the install of version 2 returned at 4 s, and the read that the application owes is
/// open under the running duty, whose assignment waits for the successor's laying and answer.
fn reading() -> Record {
    let installed = Event::Installed {
        number: 2,
        ended: Acted::Completed(evidence("install", 1)),
    };
    run(held(), &[(transfer("lin", 1), 3000), (installed, 4000)])
}

/// The owner's instruction laid at 1 s and the answer awaited, resumed by a workflow that starts at
/// 19 s and whose first task at 19.5 s raises version 2: its install is open behind the task at the
/// duty's deadline, 20 s.
fn resumed() -> Record {
    let awaited = run(accept(TEXT), &[(laid("ada", 1), 1000)]);
    let started = awaited.resume(at(19_000)).expect("a safe pause");
    let first = record::task(started, Vec::new(), at(19_500));
    run(first, &[(Event::Due(Deadline::Duty), 20_000)])
}

/// The read-out of `record` as a JSON value.
fn value(record: &Record) -> Value {
    serde_json::from_str(&record.read_out()).expect("a read-out is JSON")
}

/// The fixtures' directory and the contract's document, beside the package.
const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/contract/v0/record");
const CONTRACT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/contract/v0.md");

#[test]
fn each_fixture_is_the_read_out_of_its_course_byte_for_byte() {
    let mut names: Vec<String> = fs::read_dir(FIXTURES)
        .expect("the fixtures' directory reads")
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    let mut expected: Vec<String> = fixtures().map(|(name, _)| format!("{name}.json")).into();
    expected.sort();
    assert_eq!(
        names, expected,
        "the directory holds the five fixtures alone"
    );
    for (name, record) in fixtures() {
        let path = Path::new(FIXTURES).join(format!("{name}.json"));
        let fixture = fs::read_to_string(&path).expect("the fixture reads");
        assert_eq!(record.read_out(), fixture, "{name}: the course's read-out");
        let read = Record::read_in(&fixture).expect("the fixture reads in");
        // The closing record's stages' ends hold the close's own, which no read-out shows.
        if name != "closing" {
            assert_eq!(
                read, record,
                "{name}: the read-in rebuilds the record whole"
            );
        }
        assert_eq!(
            read.read_out(),
            fixture,
            "{name}: read in, it reads out alike"
        );
        assert_eq!(
            value(&record)["state"],
            name,
            "{name}: one read-out of each state"
        );
    }
    // The request a read-out carries reads to the result beside the carried path, with no file
    // and no working directory read; a read-out that carries no such request is refused, one with
    // no `request` by that field's name.
    let closed = closed().read_out();
    let carried = record::request_of(&closed).expect("the read-out carries its request");
    assert_eq!(carried.result().to_str(), Some("/updates/result.json"));
    let other = closed.replace("\\\"version\\\": 0", "\\\"version\\\": 1");
    assert!(record::request_of(&other).is_err());
    let without = record::request_of("{}").unwrap_err().to_string();
    assert!(without.contains("`request`"), "{without}");
}

/// Names with backquoted words, as [`part_tables`] reads them: a `Field` or a `Kind` row with
/// its words, or a whole `Word` table under its heading's list. Both keep the document's order.
type Table = Vec<(String, Vec<String>)>;

/// The words between backquotes in `text`.
fn quoted(text: &str) -> Vec<String> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// [`part_tables`] reads tables from the contract section whose heading begins `## <number>. `.
/// The first map holds each `Field` table by the list that its `### ` heading names between
/// backquotes, with the empty string as the key of the top-level object's table. The second
/// holds the rows of the `Kind` table, each kind with the fields its second column names. The
/// third holds each `Word` table, its heading's list with the words of its first column. The
/// fourth holds the `Type` and the `Written` cells of each `Field` row, by its list and field.
fn part_tables(number: u8) -> (BTreeMap<String, Table>, Table, Table, Columns) {
    let document = fs::read_to_string(CONTRACT).expect("the contract's document reads");
    let heading = format!("\n## {number}. ");
    let (_, part) = document.split_once(&heading).expect("the part stands");
    let part = part.split("\n## ").next().unwrap_or_default();
    let (mut fields, mut kinds, mut words) = (BTreeMap::<_, Table>::new(), Vec::new(), Vec::new());
    let (mut list, mut header) = (String::new(), "");
    let mut columns = Columns::new();
    for line in part.lines() {
        let cells: Vec<&str> = line.trim_matches('|').split(" | ").map(str::trim).collect();
        if let Some(title) = line.strip_prefix("### ") {
            list = quoted(title).into_iter().next().unwrap_or_default();
        } else if !line.starts_with('|') {
            header = "";
        } else if header.is_empty() {
            header = cells[0];
            if header == "Word" {
                words.push((list.clone(), Vec::new()));
            }
        } else if let Some(name) = quoted(cells[0])
            .first()
            .filter(|_| cells[0].starts_with('`'))
        {
            let values = quoted(cells.last().unwrap());
            match header {
                "Field" => {
                    let cells = (cells[1].to_owned(), cells[2].to_owned());
                    columns.insert((list.clone(), name.clone()), cells);
                    let table = fields.entry(list.clone()).or_default();
                    table.push((name.clone(), values));
                }
                "Kind" => kinds.push((name.clone(), quoted(cells[1]))),
                "Word" => words.last_mut().unwrap().1.push(name.clone()),
                _ => {}
            }
        }
    }
    (fields, kinds, words, columns)
}

/// The `Type` and the `Written` cells of each `Field` row, by its list and its field.
type Columns = BTreeMap<(String, String), (String, String)>;

/// The objects of the read-out `out` by list: the top-level object under the empty name, then
/// the counts of the entries left out, where it holds them, and each entry of each list.
fn objects(out: &Value) -> Vec<(&'static str, &Value)> {
    let mut objects = vec![("", out)];
    objects.extend(out.get("left_out").map(|counts| ("left_out", counts)));
    for list in ["versions", "instructions", "answers", "actions", "open"] {
        let entries = out[list].as_array().map(Vec::as_slice).unwrap_or_default();
        objects.extend(entries.iter().map(|entry| (list, entry)));
    }
    objects
}

/// One string for each field of `out` whose value has another JSON form than its row's `Type`
/// states, a moment being a string of the read-out's one form of a time, and for each object
/// that leaves out a field whose row's `Written` reads `always`.
fn misformed(out: &Value, columns: &Columns) -> Vec<String> {
    let mut faults = Vec::new();
    for (list, object) in objects(out) {
        let rows = columns.iter().filter(|((of, _), _)| of == list);
        for ((_, field), (form, written)) in rows {
            let value = object.get(field);
            let formed = match (value, form.as_str()) {
                (None, _) => written != "always",
                (Some(value), "whole number") => value.is_u64(),
                (Some(value), "string") => value.is_string(),
                (Some(value), "moment") => value.as_str().and_then(parse_rfc3339).is_some(),
                (Some(value), "list") => value.is_array(),
                (Some(value), "object") => value.is_object(),
                (Some(_), _) => false,
            };
            if !formed {
                faults.push(format!(
                    "{list}.{field}: {value:?}, where its row reads {form}, written {written}"
                ));
            }
        }
    }
    faults
}

/// The fields of fixed words, by list, the object's under the empty name.
const WORDS: [(&str, &str); 10] = [
    ("", "version"),
    ("", "state"),
    ("versions", "cause"),
    ("instructions", "outcome"),
    ("answers", "verdict"),
    ("actions", "kind"),
    ("actions", "outcome"),
    ("actions", "found"),
    ("open", "kind"),
    ("open", "deadline"),
];

/// `WORD_TABLES` pairs each `Word` table with its `(list, field)` entry from [`WORDS`] in
/// document order.
const WORD_TABLES: [(&str, &str); 7] = [
    ("", "state"),
    ("versions", "cause"),
    ("instructions", "outcome"),
    ("answers", "verdict"),
    ("actions", "kind"),
    ("actions", "outcome"),
    ("actions", "found"),
];

/// The fields of each object of the read-out `text`, in the order the text holds them, by its
/// list, with the empty string for the top-level object. The read-out indents the top-level
/// fields by two spaces and the fields inside `request` or `result` by four. Each list entry
/// opens with a brace at four spaces, and its fields start at six.
fn orders(text: &str) -> Vec<(String, Vec<String>)> {
    let mut objects = vec![(String::new(), Vec::new())];
    for line in text.lines() {
        let indent = line.len() - line.trim_start().len();
        let key = line
            .trim_start()
            .strip_prefix('"')
            .and_then(|rest| rest.split_once("\":"));
        match (indent, key) {
            (2, Some((key, rest))) => {
                objects[0].1.push(key.to_owned());
                if rest.trim() == "{" {
                    objects.push((key.to_owned(), Vec::new()));
                }
            }
            (4, None) if line.trim() == "{" => {
                let list = objects[0].1.last().cloned().unwrap_or_default();
                objects.push((list, Vec::new()));
            }
            (4 | 6, Some((key, _))) => objects.last_mut().unwrap().1.push(key.to_owned()),
            _ => {}
        }
    }
    objects
}

/// `unlisted` returns one string per table violation in `text`, and records each list's fields
/// and their fixed words in `held`. Each object's fields stand in its table in the table's
/// order, and each fixed word in its field's row. The `request` fields match the `request` row
/// exactly, including order. Each open entry holds fields its kind's row names, each of which
/// some entry of that kind holds, and the
/// entries follow the `Kind` table's order. The `deadline` row orders the timers: `request`, then
/// `duty`, then `attempt`. The result's fields stand in part 3's table.
fn unlisted(
    text: &str,
    tables: &BTreeMap<String, Table>,
    kinds: &Table,
    held: &mut BTreeSet<(String, String, String)>,
) -> Vec<String> {
    let out: &Value = &serde_json::from_str(text).expect("a read-out is JSON");
    let mut faults = Vec::new();
    let row = |list: &str, name: &str| {
        let table = tables.get(list).map(Vec::as_slice).unwrap_or_default();
        let found = table.iter().find(|(field, _)| field == name);
        found.map(|(_, words)| words.clone()).unwrap_or_default()
    };
    let written = orders(text);
    for (list, fields) in &written {
        let table = tables.get(list).map(Vec::as_slice).unwrap_or_default();
        let place = |field: &String| table.iter().position(|(name, _)| name == field);
        let places: Vec<_> = fields.iter().filter_map(place).collect();
        if places.windows(2).any(|pair| pair[0] >= pair[1]) {
            faults.push(format!(
                "{list}: fields {fields:?} out of the table's order"
            ));
        }
    }
    let request = written.iter().find(|(list, _)| list == "request");
    if request.map(|(_, fields)| fields) != Some(&row("", "request")) {
        faults.push(format!(
            "request: {request:?}, and its row is {:?}",
            row("", "request")
        ));
    }
    let deadlines = row("open", "deadline");
    let rank = |entry: &Value| {
        let kind = kinds
            .iter()
            .position(|(kind, _)| entry["kind"] == kind.as_str());
        let deadline = deadlines
            .iter()
            .position(|d| entry["deadline"] == d.as_str());
        (kind, deadline)
    };
    let open = out["open"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let ranks: Vec<_> = open.iter().map(rank).collect();
    if ranks.windows(2).any(|pair| pair[0] >= pair[1]) {
        faults.push(format!(
            "open: {:?} out of the `Kind` table's order",
            open_kinds(out)
        ));
    }
    for (list, object) in objects(out) {
        let table = tables.get(list).map(Vec::as_slice).unwrap_or_default();
        for (field, value) in object.as_object().expect("an entry is an object") {
            let Some(place) = table.iter().position(|(name, _)| name == field) else {
                faults.push(format!("{list}.{field}: in no table"));
                continue;
            };
            held.insert((list.to_owned(), field.clone(), String::new()));
            let word = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            if WORDS.contains(&(list, field.as_str())) {
                if !table[place].1.contains(&word) {
                    faults.push(format!("{list}.{field} = {word}: in no row"));
                }
                held.insert((list.to_owned(), field.clone(), word));
            }
        }
        if list == "open" {
            let kind = kinds
                .iter()
                .find(|(kind, _)| object["kind"] == kind.as_str());
            let named: Option<BTreeSet<String>> =
                kind.map(|(_, fields)| fields.iter().cloned().collect());
            let fields: BTreeSet<String> = object.as_object().unwrap().keys().cloned().collect();
            let carried: BTreeSet<String> = fields.into_iter().filter(|f| f != "kind").collect();
            let kind = object["kind"].as_str().unwrap_or_default();
            held.extend(
                carried
                    .iter()
                    .map(|f| (format!("open {kind}"), f.clone(), String::new())),
            );
            if !named.is_some_and(|named| carried.is_subset(&named)) {
                faults.push(format!("open {}: its fields {carried:?}", object["kind"]));
            }
        }
    }
    let result = part_tables(3).0.remove("").unwrap_or_default();
    let result: Vec<String> = result.into_iter().map(|(field, _)| field).collect();
    let fields = out["result"].as_object().into_iter().flat_map(|o| o.keys());
    for name in fields.filter(|name| !result.contains(*name)) {
        faults.push(format!("result.{name}: in no table"));
    }
    faults
}

/// The courses beside the fixtures, each named by what it reaches that the five do not.
fn courses() -> [(&'static str, Record); 15] {
    [
        ("an awaited answer with its laying", accept(TEXT)),
        ("an open reply", replying()),
        ("the cause deadline", handed_on()),
        ("a wait for the next attempt", waiting()),
        ("a refusal at the target", refused()),
        ("spent installs", failed_installs(3)),
        ("two entries of one name", returned()),
        ("a laying behind the task that stopped naming it", late()),
        ("a resolution that found no holder", unresolved()),
        ("a laying that the engine ended at its bound", overtaken()),
        ("a laying that failed for good", failed()),
        (
            "a laying whose tries ended ahead of its bound",
            run(accept(TEXT), &[(outlasted(), 15_000)]),
        ),
        ("a read behind an application of unknown end", unreported()),
        ("a read ahead of a laying and an awaited answer", reading()),
        ("a duty resumed from a checkpoint", resumed()),
    ]
}

#[test]
fn each_name_and_word_of_a_read_out_stands_in_its_table() {
    let (tables, kinds, words, columns) = part_tables(11);
    let mut held = BTreeSet::new();
    for (name, record) in fixtures().into_iter().chain(courses()) {
        let faults = unlisted(&record.read_out(), &tables, &kinds, &mut held);
        assert!(faults.is_empty(), "{name}: {faults:#?}");
        let faults = misformed(&value(&record), &columns);
        assert!(faults.is_empty(), "{name}: {faults:#?}");
    }
    // At cap 0, `left_out` reports each list's full entry count.
    let whole = answered(&closed().read_out());
    for cap in [0, whole - 1] {
        let trimmed = closed().read_out_within(cap);
        let faults = unlisted(&trimmed, &tables, &kinds, &mut held);
        assert!(faults.is_empty(), "a cap of {cap}: {faults:#?}");
        let trimmed: Value = serde_json::from_str(&trimmed).unwrap();
        assert_eq!(trimmed.get("versions").is_some(), cap > 0, "a cap of {cap}");
        let faults = misformed(&trimmed, &columns);
        assert!(faults.is_empty(), "a cap of {cap}: {faults:#?}");
    }
    // Every field and every fixed word of the tables stands in a read-out.
    let mut named = BTreeSet::new();
    for (kind, fields) in &kinds {
        named.extend(
            fields
                .iter()
                .map(|f| (format!("open {kind}"), f.clone(), String::new())),
        );
    }
    for (list, table) in &tables {
        for (field, words) in table {
            named.insert((list.clone(), field.clone(), String::new()));
            if WORDS.contains(&(list.as_str(), field.as_str())) {
                named.extend(
                    words
                        .iter()
                        .map(|w| (list.clone(), field.clone(), w.clone())),
                );
            }
        }
    }
    let unwritten: Vec<_> = named.difference(&held).collect();
    assert!(
        unwritten.is_empty(),
        "named and written by no course: {unwritten:#?}"
    );
    assert_eq!(
        tables.len(),
        7,
        "a table for the object, for the counts left out and for each list"
    );
    assert!(
        kinds.len() == 8,
        "a row for each kind of open entry: {kinds:?}"
    );
    let lists: Vec<&str> = words.iter().map(|(list, _)| list.as_str()).collect();
    assert_eq!(
        lists,
        WORD_TABLES.map(|(list, _)| list),
        "the `Word` tables"
    );
    for ((list, field), (_, table)) in WORD_TABLES.iter().zip(&words) {
        let row = tables[*list]
            .iter()
            .find(|(name, _)| name == field)
            .unwrap();
        let row: BTreeSet<_> = row.1.iter().collect();
        assert_eq!(table.iter().collect::<BTreeSet<_>>(), row, "{list}.{field}");
    }
}

/// The kinds that the read-out's `open` names, in its order.
fn open_kinds(out: &Value) -> Vec<&str> {
    let open = out["open"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    open.iter()
        .map(|entry| entry["kind"].as_str().unwrap())
        .collect()
}

/// Each sentence of part 11 that a fixture does not show, by the course that reaches it.
#[test]
fn the_courses_hold_the_sentences_of_the_part() {
    // `state` reads `closed` while `open` names `reply`; `result` is written once the reply is.
    let replying = value(&replying());
    assert_eq!(
        (&replying["state"], open_kinds(&replying)),
        (&"closed".into(), vec!["reply"])
    );
    assert_eq!(replying["open"][0]["evidence"], "/updates/result.json");
    assert!(replying.get("result").is_none() && value(&closed()).get("result").is_some());

    // A cause tells the handoff from a transfer, and an outcome a failed command from a
    // refusal at the target, whose result reads `unread` with no evidence.
    let cause = |out: &Value| out["versions"][1]["cause"].clone();
    assert_eq!(
        (cause(&value(&handed_on())), cause(&value(&moving()))),
        ("deadline".into(), "transfer".into())
    );
    let refused = value(&refused());
    let outcome = |n: usize| refused["actions"][n]["outcome"].as_str().unwrap();
    assert_eq!(
        (outcome(0), outcome(1), outcome(2)),
        ("failed", "failed", "refused")
    );
    let attempt = evidence("apply", 2);
    assert_eq!(refused["actions"][2]["evidence"], attempt.to_str().unwrap());
    assert_eq!(refused["result"]["effect"], "unread");
    assert!(refused["result"].get("evidence").is_none());

    // Behind a failed end `open` names the wait for the next attempt of its kind as the timer
    // `attempt`, last of the timers, with no action open: the application's due 1 second behind
    // its end at 3 s and not behind the read's at 3.5 s, the second install's 1 second behind 4 s
    // and the third's 2 seconds behind 6 s. The timer leaves with the entry it opens.
    let timers = |record: &Record| -> Vec<(String, String)> {
        let out = value(record);
        let open = out["open"].as_array().unwrap();
        let word = |entry: &Value, field: &str| entry[field].as_str().unwrap().to_owned();
        open.iter()
            .map(|e| (word(e, "deadline"), word(e, "due")))
            .collect()
    };
    let timer = |deadline: &str, time: &str| {
        let due = format!("2027-01-01T00:{time}.000Z");
        (deadline.to_owned(), due)
    };
    let (request, duty) = (timer("request", "02:00"), timer("duty", "00:20"));
    let behind_the_application = [request.clone(), timer("attempt", "00:04")];
    assert_eq!(timers(&waiting()), behind_the_application);
    for (count, due) in [(1, "00:05"), (2, "00:08")] {
        let waits = [request.clone(), duty.clone(), timer("attempt", due)];
        let installs = failed_installs(count);
        assert_eq!(timers(&installs), waits);
        assert_eq!(value(&installs)["state"], "moving");
    }

    // A `moving` duty with neither an `install` nor the timer `attempt` in `open` has spent its
    // installs, and waits for a transfer, the handoff, by the duty's timer, or the request's
    // deadline.
    assert_eq!(timers(&failed_installs(3)), [request, duty]);
    let spent = value(&failed_installs(3));
    assert_eq!(
        (&spent["state"], open_kinds(&spent)),
        (&"moving".into(), vec!["timer", "timer"])
    );
    let actions = spent["actions"].as_array().unwrap();
    assert!(
        actions.len() == 3
            && actions
                .iter()
                .all(|a| a["kind"] == "install" && a["outcome"] == "failed")
    );

    // Two entries of one name share one file, the later version last; a laying that ends behind
    // the task that stopped naming it, here the request's deadline, leaves no entry of its end,
    // and that task, which read the deadline bounding the laying, lists it as failed.
    let returned = value(&returned());
    let entries = returned["instructions"].as_array().unwrap();
    let of = |n: usize| {
        (
            entries[n]["to"].clone(),
            entries[n]["version"].clone(),
            entries[n]["file"].clone(),
        )
    };
    let file = "/updates/assignments/ada/form-1.md";
    assert_eq!(entries.len(), 3);
    assert_eq!(
        (of(0), of(2)),
        (
            ("ada".into(), 1.into(), file.into()),
            ("ada".into(), 3.into(), file.into())
        )
    );
    let late = value(&late());
    let entries = late["instructions"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let reason = "the duty's deadline came ahead of its end";
    assert!(entries.len() == 1 && entries[0]["reason"] == reason && late["state"] == "closed");
    assert_eq!(
        entries[0]["at"], "2027-01-01T00:02:00.000Z",
        "no entry of the end at 121 s"
    );

    // `open` keeps the order of its table: the timers, then the read, the laying and the answer.
    let (due, runs) = ("2027-01-01T00:02:00.000Z", "/updates/runs/form-1/verify");
    let expected = serde_json::json!([
        { "kind": "timer", "deadline": "request", "due": due },
        { "kind": "timer", "deadline": "duty", "due": "2027-01-01T00:00:20.000Z" },
        { "kind": "verify", "evidence": runs },
        { "kind": "lay", "name": "lin", "evidence": "/updates/assignments/lin/form-1.md" },
        { "kind": "answer", "name": "lin" },
    ]);
    assert_eq!(value(&reading())["open"], expected);
    // That read finds the change present at 5 s and ends the duty, so its task stops naming the
    // laying, whose end at 6 s leaves no entry beside the owner's of 1 s.
    let present = Read::Passed(Reading {
        evidence: evidence("verify", 1),
        revision: None,
        found: Some("present".to_owned()),
    });
    let ended = Event::Verified {
        number: 3,
        ended: present,
    };
    let ended = value(&run(reading(), &[(ended, 5000), (laid("lin", 2), 6000)]));
    let entries = ended["instructions"].as_array().unwrap();
    assert!(ended["state"] == "closed" && entries.len() == 1 && entries[0]["to"] == "ada");

    // The duty's timer leaves `open` once an answer counted or a task read the duty's
    // deadline. A read-out names what the last task left: behind the laying at 1 s it names the
    // owner and the duty's timer due at 20 s, also for a read behind that moment, until the task
    // that reads the deadline hands the duty on.
    let laid = value(&run(accept(TEXT), &[(laid("ada", 1), 1000)]));
    assert_eq!(
        (&laid["holder"], &laid["open"][1]["deadline"]),
        (&"ada".into(), &"duty".into())
    );
    assert_eq!(laid["open"][1]["due"], "2027-01-01T00:00:20.000Z");
    let duty = |out: &Value| open_kinds(out).iter().filter(|k| **k == "timer").count();
    assert_eq!(
        (
            duty(&laid),
            duty(&value(&held())),
            duty(&value(&handed_on()))
        ),
        (2, 1, 1)
    );
    assert_eq!(value(&handed_on())["holder"], "lin");

    // A resumed duty keeps the first acceptance, enters one application that ends as it starts, at
    // its workflow's start, and names the duty's timer behind its due moment while the install
    // behind the resume is open, with no laying and no answer.
    let resumed = value(&resumed());
    assert_eq!(resumed["accepted_at"], "2027-01-01T00:00:00.000Z");
    assert_eq!(cause(&resumed), "resume");
    let entered = &resumed["actions"][0];
    let start = Value::from("2027-01-01T00:00:19.000Z");
    let moments = (&entered["started_at"], &entered["ended_at"]);
    assert_eq!(
        (moments, &entered["outcome"]),
        ((&start, &start), &"unknown".into())
    );
    assert_eq!(
        (&resumed["state"], open_kinds(&resumed)),
        (&"moving".into(), vec!["timer", "timer", "install"])
    );
    assert_eq!(resumed["open"][1]["due"], "2027-01-01T00:00:20.000Z");

    let unreported = value(&unreported());
    let apply = &unreported["actions"][0];
    assert_eq!(
        (&apply["outcome"], &apply["found"]),
        (&"unknown".into(), &"present".into())
    );
    assert!(apply.get("reason").is_some());
}

/// The entries of `instructions` of `record`, each as `(to, file, outcome, reason)`, a field it
/// leaves out as `null`.
fn entries(record: &Record) -> Vec<[Value; 4]> {
    let out = value(record);
    let entries = out["instructions"].as_array().cloned().unwrap_or_default();
    let field = |entry: &Value, name: &str| entry.get(name).cloned().unwrap_or(Value::Null);
    let entry = |e: &Value| ["to", "file", "outcome", "reason"].map(|name| field(e, name));
    entries.iter().map(entry).collect()
}

/// A closed duty's record says why it failed, by entries of `instructions`, in two pairs of
/// courses whose read-outs are equal where the engine's end of a laying at its bound and a
/// resolution that found no holder leave no entry: a resolution with no holder against an
/// address unresolved at the request's deadline, and a laying whose tries the engine ended at
/// their bound, the duty's deadline, ahead of it or in its task, with its last try's error,
/// against a first task behind that deadline. Ahead of the deadline that end fails nothing, its
/// error stands as the laying's `reason` in `open`, and the record read in from that read-out
/// lists the laying as the record it was read from does; a task that stops naming such a laying,
/// by a transfer or an answer, lists it in that task or a later one. A reason is cut at its bound,
/// in an entry of a laying or of the resolution and in `open`. The resolution's entry and the
/// entry of a laying that failed for good are held whole, with the version and the moment of the
/// task that took the end.
/// Rejects a failed laying or resolution left out of the record, a reason left out, an end at the
/// bound that fails the update ahead of the deadline, a kept error the read-out does not carry,
/// an uncut reason, and an entry under another version or moment than its end's.
#[test]
fn a_closed_duty_says_why_it_failed_by_its_entries() {
    let resolution =
        "the worker's holders file names no holder of scope reports and responsibility board";
    let unresolved_at_deadline = run(
        accept(UNPAIRED),
        &[(Event::Due(Deadline::Request), 120_000)],
    );
    let ended = Value::from("failed");
    // The resolution's entry whole: version 1 and the moment of the task that took its end,
    // with no holder and no file.
    assert_eq!(
        value(&unresolved())["instructions"],
        serde_json::json!([{ "version": 1, "at": "2027-01-01T00:00:05.000Z",
            "outcome": "failed", "reason": resolution }])
    );
    assert_eq!(entries(&unresolved_at_deadline), Vec::<[Value; 4]>::new());
    assert_eq!(value(&unresolved_at_deadline)["state"], "closed");
    assert_eq!(value(&unresolved())["state"], "closed");

    let file = Value::from("/updates/assignments/ada/form-1.md");
    let first_behind = run(accept(TEXT), &[(Event::Due(Deadline::Duty), 20_000)]);
    let came = "the duty's deadline came ahead of its end";
    let laying = |reason: &str| ["ada".into(), file.clone(), ended.clone(), reason.into()];
    assert_eq!(entries(&overtaken()), [laying(REFUSED)]);
    assert_eq!(entries(&first_behind), [laying(came)]);
    // The engine's end in the deadline's own task reads the same.
    let at_the_bound = run(accept(TEXT), &[(outlasted(), 20_000)]);
    assert_eq!(entries(&at_the_bound), [laying(REFUSED)]);
    // Ahead of the deadline the engine's end at the bound fails nothing: the laying stays named,
    // with no attempt, and the deadline hands the duty on to the successor.
    let ahead = value(&run(accept(TEXT), &[(outlasted(), 15_000)]));
    assert_eq!(ahead["state"], "held");
    assert!(ahead.get("instructions").is_none() && ahead["open"][2]["kind"] == "lay");
    assert_eq!(ahead["open"][2]["reason"], REFUSED);
    // The read-out holds the kept error: the record read in from it lists the laying at the
    // duty's deadline with that error, as the record it was read from does.
    let kept = run(accept(TEXT), &[(outlasted(), 15_000)]);
    let read = Record::read_in(&kept.read_out()).expect("the kept error reads in");
    assert_eq!(read, kept, "the read-in rebuilds the kept error");
    let deadline = [(Event::Due(Deadline::Duty), 20_000)];
    assert_eq!(entries(&run(read, &deadline)), [laying(REFUSED)]);
    assert_eq!(value(&overtaken())["holder"], "lin");
    for stop in [transfer("lin", 1), answer("ada", None)] {
        let later = run(
            accept(TEXT),
            &[(outlasted(), 15_000), (stop.clone(), 17_000)],
        );
        let together = record::task(accept(TEXT), vec![outlasted(), stop], at(15_000));
        assert_eq!(entries(&later), [laying(REFUSED)]);
        assert_eq!(entries(&together), [laying(REFUSED)]);
    }
    // A later end of the overtaken laying counts for nothing.
    let again = run(first_behind, &[(outlasted(), 21_000)]);
    assert_eq!(entries(&again), [laying(came)]);
    // The laying that failed for good fails the update at once, with its entry, whole: its
    // version and the moment of the task that took its end.
    assert_eq!(
        value(&failed())["instructions"],
        serde_json::json!([{ "to": "ada", "version": 1, "file": file,
            "at": "2027-01-01T00:00:01.000Z", "outcome": "failed", "reason": REFUSED }])
    );
    assert_eq!(value(&failed())["state"], "closed");

    // The reason's bound, 1,024 bytes, cut at a character's boundary: an `é` that would end at
    // byte 1,025 is left out whole. It holds of a laying's entry, of a resolution's and of the
    // reason that `open` shows for a laying whose tries the engine ended.
    let long = "x".repeat(2000);
    let straddling = format!("{}é tail", "x".repeat(1023));
    for (reason, kept) in [(long.as_str(), 1024), (straddling.as_str(), 1023)] {
        let kept = Value::from("x".repeat(kept));
        let laying = run(accept(TEXT), &[(unlaid(reason), 1000)]);
        let resolved = Event::Resolved(Err(reason.to_owned()));
        let resolution = run(accept(UNPAIRED), &[(resolved, 1000)]);
        let tried = Event::Laid {
            name: "ada".to_owned(),
            version: 1,
            ended: Laying::Outlasted(reason.to_owned()),
        };
        let tried = value(&run(accept(TEXT), &[(tried, 1000)]));
        let cut = [
            &entries(&laying)[0][3],
            &entries(&resolution)[0][3],
            &tried["open"][2]["reason"],
        ];
        assert_eq!(cut, [&kept; 3], "a reason of {} bytes", reason.len());
    }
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
    let read_out = Record::accept(request, at(0))
        .expect("the acceptance reads")
        .read_out();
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

/// The cap on a read-out's answer.
const CAP: usize = 1_048_576;

/// The bytes of the read-out `text` as the query's answer, counted by hand: two quotes around it,
/// and a quote, a backslash and a line's end as two bytes each.
fn answered(text: &str) -> usize {
    2 + text.len() + text.matches(['"', '\\', '\n']).count()
}

/// The lists that a read-out leaves entries out of, in the table's order.
const LISTS: [&str; 4] = ["versions", "instructions", "answers", "actions"];

/// Holds the read-out `text` under a cap to the whole read-out of its record: each list equals the
/// last entries of the whole list, in their order, and its count in `left_out`, none where it is
/// whole, is the rest; every other member equals the whole's, and `left_out` alone is added.
/// Returns the counts in the order of [`LISTS`].
fn holds_the_newest(text: &str, whole: &str) -> [usize; 4] {
    let [mut read, mut whole]: [Value; 2] =
        [text, whole].map(|text| serde_json::from_str(text).expect("a read-out is JSON"));
    let counts = read["left_out"].take();
    read.as_object_mut().unwrap().remove("left_out");
    let left = LISTS.map(|list| {
        let [kept, all] = [&mut read, &mut whole].map(|out| {
            let list = out.as_object_mut().unwrap().remove(list);
            list.map_or_else(Vec::new, |list| list.as_array().unwrap().clone())
        });
        let left = counts.get(list).map_or(0, |n| n.as_u64().unwrap() as usize);
        assert_ne!(counts.get(list), Some(&0.into()), "{list}: a count of none");
        assert_eq!(left + kept.len(), all.len(), "{list}");
        assert!(kept[..] == all[left..], "{list}: not its newest entries");
        left
    });
    assert_eq!(read, whole, "the members beside the lists");
    left
}

/// The small request of [`TEXT`] moved `moves` times between its two names, three tasks a move:
/// the transfer, the return of its install and the laying of the new holder's instruction.
fn moved(moves: u64) -> Record {
    let start = run(accept(TEXT), &[(laid("ada", 1), 1)]);
    (1..=moves).fold(start, |record, n| {
        let to = if n % 2 == 1 { "lin" } else { "ada" };
        let installed = Event::Installed {
            number: n as usize,
            ended: Acted::Completed(PathBuf::from(format!(
                "/updates/runs/form-1/install/attempt-{n}/evidence.md"
            ))),
        };
        let tasks = [transfer(to, n), installed, laid(to, n + 1)];
        let course: Vec<_> = tasks.into_iter().zip(3 * n..).collect();
        run(record, &course)
    })
}

/// A duty moved 2,000 times, as often as the pinned server takes a transfer of one update, reads
/// out under the cap: its whole read-out passes the cap, and the one held to it keeps the newest
/// entries of its lists with their counts. By hand the whole lists hold 2,001 versions and
/// instructions, the first's and one a move, no answer and 2,000 installs. The read-out leaves
/// out no more than it must: what it holds stands within 1,024 bytes of the cap, more than the
/// largest entry and the counts take. Two reads are equal, and the duty at 200 moves reads out
/// whole. The cap is held to the byte at counts of three digits, which the lists leave out at
/// the cap, and of four, at half of it: over four steps from each, a cap of the answer's own
/// bytes gives the same read-out and a cap one byte lower leaves out one entry more. Rejects a
/// trimming that drops a
/// newest entry, a count of what was kept, one that
/// empties a list where room is left, a refusal of such a record (issue 127), and a count's
/// digits measured short, under which such a read-out can stand above the cap.
#[test]
fn a_duty_moved_2000_times_reads_out_with_its_newest_entries_and_the_counts_left_out() {
    let record = moved(2000);
    let whole = record.read_out();
    assert!(answered(&whole) > CAP);
    let lists: Value = serde_json::from_str(&whole).unwrap();
    let lengths = LISTS.map(|list| lists[list].as_array().map_or(0, Vec::len));
    assert_eq!(lengths, [2001, 2001, 0, 2000]);
    let read = record.read_out_within(CAP);
    let bytes = answered(&read);
    assert!(CAP - 1024 < bytes && bytes <= CAP, "{bytes} bytes");
    assert_eq!(capped(read.clone()).as_ref(), Ok(&read));
    let left = holds_the_newest(&read, &whole);
    for (list, (left, whole)) in LISTS.iter().zip(left.into_iter().zip(lengths)) {
        let both = whole == 0 || 0 < left && left < whole;
        assert!(both, "{list}: {left} of {whole} left out");
    }
    assert_eq!(record.read_out_within(CAP), read);
    for (cap, least) in [(CAP, 100), (CAP / 2, 1000)] {
        let mut at = record.read_out_within(cap);
        let left = holds_the_newest(&at, &whole);
        let digits = [left[0], left[1], left[3]].map(|count| (least..10 * least).contains(&count));
        assert_eq!(digits, [true; 3], "{left:?}");
        let gone = left.iter().sum::<usize>();
        for further in 1..=4 {
            let bytes = answered(&at);
            assert_eq!(record.read_out_within(bytes), at, "{further} further");
            at = record.read_out_within(bytes - 1);
            assert!(answered(&at) < bytes, "{further} further");
            let counts = holds_the_newest(&at, &whole);
            assert_eq!(counts.iter().sum::<usize>(), gone + further, "{counts:?}");
        }
    }
    let short = moved(200);
    assert_eq!(short.read_out_within(CAP), short.read_out());
}

/// The duty moved twice, behind `count` further answers, each refused and in a name of 200 quote
/// characters. By hand each takes 957 bytes of the query's answer: four for each quote of its
/// name, and 157 for the rest of its six lines.
fn crowded(count: usize) -> Record {
    let refused = (answer(&"\"".repeat(200), None), 60);
    run(moved(2), &vec![refused; count])
}

/// The list that makes a read-out long is the one that leaves entries out: behind a duty moved
/// twice, 1,600 refused answers take 1,531,200 bytes of the query's answer. By hand the read-out
/// holds 2,800 bytes with no answer, the list's own two lines take 23 and `left_out` with a count
/// of three digits 47, which leaves 1,045,706 bytes under the cap: 1,092 answers of 957 bytes
/// stand there, and the 508 oldest are left out; the versions, the instructions and the installs
/// stay whole. A smaller cap, of the 2,800 bytes and the 45 of `left_out` with a count of one
/// digit, has no room for one answer beside the other members, so the list keeps none and is left
/// out. Rejects an equal count taken from each list, and a list that always keeps its newest entry,
/// for which another list then gives up its own.
#[test]
fn answers_that_make_a_read_out_long_leave_out_answers_alone() {
    let record = crowded(1_600);
    let read = record.read_out_within(CAP);
    assert!(answered(&read) <= CAP);
    assert_eq!(holds_the_newest(&read, &record.read_out()), [0, 0, 508, 0]);
    let record = crowded(1);
    let read = record.read_out_within(2_845);
    assert!(answered(&read) <= 2_845);
    assert_eq!(holds_the_newest(&read, &record.read_out()), [0, 0, 1, 0]);
}

/// The cap measures the encoded answer. At `answered(&read)` bytes, `read_out_within` returns
/// `read` unchanged, and at one byte less it leaves out one more entry, from the whole read-out
/// down to one that keeps none. [`closed`] holds 6 entries. `moved(12)` holds 38: 13 versions, 13
/// instructions and 12 installs, so each count passes from 9 to 10. [`resumed`] holds 5: two
/// versions, one instruction, the application that the resume enters and its install. At a cap of
/// 100 bytes the request alone exceeds the cap: `read_out_within` leaves out every entry, and the
/// query refuses the text.
#[test]
fn a_read_out_is_whole_up_to_its_cap_and_leaves_entries_out_above_it() {
    for (record, entries) in [(moved(12), 38), (closed(), 6), (resumed(), 5)] {
        let whole = record.read_out();
        let mut read = whole.clone();
        for left in 0..entries {
            let bytes = answered(&read);
            assert_eq!(record.read_out_within(bytes), read, "{left} left out");
            read = record.read_out_within(bytes - 1);
            assert!(answered(&read) < bytes, "behind {left} left out");
            let counts = holds_the_newest(&read, &whole);
            assert_eq!(counts.iter().sum::<usize>(), left + 1, "{counts:?}");
        }
    }
    let record = closed();
    let whole = record.read_out();
    // One version, one instruction, two answers, an application and a read.
    let least = record.read_out_within(100);
    assert_eq!(holds_the_newest(&least, &whole), [1, 1, 2, 2]);
    assert!(answered(&least) > 100);
}

/// A read-out that leaves entries out is no checkpoint: the read-in refuses it by `left_out`,
/// ahead of the lists that would not hold together, and says that a checkpoint needs the whole
/// record, whichever lists left entries out: the versions, the instructions and the installs of
/// the duty moved 2,000 times, the answers alone behind 1,600 of them, and all four
/// of a closed duty held to 100 bytes. Rejects a refusal by the first version or an unknown
/// field, which names no cause, and a read-in that asks `left_out` for one list alone, which
/// reads a text that left out another's entries on as a checkpoint's.
#[test]
fn the_read_in_refuses_a_read_out_that_leaves_entries_out() {
    let records = [
        (moved(2000), CAP, [true, true, false, true]),
        (crowded(1_600), CAP, [false, false, true, false]),
        (closed(), 100, [true; 4]),
    ];
    for (record, cap, lists) in records {
        let text = record.read_out_within(cap);
        let left = holds_the_newest(&text, &record.read_out());
        assert_eq!(left.map(|count| count > 0), lists);
        let refused = Record::read_in(&text).unwrap_err();
        assert_eq!(refused.field(), Some("left_out"), "{lists:?}");
        let said = refused.to_string();
        assert!(
            said.contains("a checkpoint needs the whole record"),
            "{said}"
        );
    }
}

/// Group 3, the answer's cap of 1,048,576 bytes, each size worked by hand: a text travels as a
/// JSON string, between two quotes, a quote character and an `é` as two bytes each. At the cap
/// the answer is the text; one byte above, the query's refusal with both figures. Rejects no cap
/// and a cap on the text's bytes or characters: quotes and `é` hold half the cap of those.
#[test]
fn an_answer_at_the_cap_is_given_and_one_encoded_byte_above_it_is_refused() {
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
