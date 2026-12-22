//! The allocation's record, with no stack: its change, its tells and its read-out (D1, D3 and D7
//! of the specification of scaling). Each expected record and text is written here by hand from
//! the ticket, and the tells are read in every order.
//!
//! Group 1, the change: from an empty record a change that expects 0 takes version 1 with its
//! limits and one entry of `versions`; of two changes that expect one version, in one task or in
//! two, the first read is taken; a change that expects another version, or whose text the
//! limits' reader refuses, changes nothing; the earlier limits sent again take a higher version;
//! a change leaves every summary as it stood. Rejects two changes that expect one version both
//! raising it, a version that falls, and a change that moves a duty.
//!
//! Group 2, the tells: each order of three tells of one duty leaves the summary of the greatest
//! `authority_version`, then `number`, and one read twice counts once; a closed summary drops its
//! duty; a task at or behind a duty's `closes_by` drops it with no tell, and a tell read behind
//! the closing one stands until that task. Rejects the last tell read winning, a tell read twice
//! counted twice, an overdue or closed duty counted, and a record that grows with closed duties,
//! repeated tells or refused changes.
//!
//! Group 3, the read-out: a record of two keys and three holders, with duties under each of the
//! four words, reads as a text written by hand; its counts are a tally, written by hand, of the
//! told summaries, most of them made from real records of a duty; `actual` holds each key with
//! an open duty and no other. Rejects a count that differs from the tally, a text that depends
//! on the order of arrival, and a field that holds nothing.
//!
//! Group 4, what stands, is the duty's own tests, which this file leaves as they are.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use factory_runtime::allocation::record::{self, Event, Record};
use factory_runtime::allocation::Limit;
use factory_runtime::update::record::{self as duty, Acted, Summary, WorkState};
use factory_runtime::update::{Request, RequestFile};

/// The limits' file's path; its `instructions`, `leads`, read against its directory.
const PATH: &str = "/factory/limits.json";
const INSTRUCTIONS: &str = "/factory/leads";
/// The duties' acceptance is at 0 and their `closes_by` at this many seconds behind it.
const CLOSES: u64 = 600;

/// The moment `seconds` behind 2027-01-01T00:00:00Z.
fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_798_761_600 + seconds)
}

/// A limits' file of these keys, each with its three bounds.
fn file(entries: &[(&str, &str, u64, u64, u64)]) -> String {
    let entries: Vec<_> = (entries.iter())
        .map(|(scope, responsibility, leads, held, spare)| {
            format!(
                r#"{{"scope": "{scope}", "responsibility": "{responsibility}",
                "leads_at_most": {leads}, "held_at_most": {held}, "spare_seconds": {spare}}}"#
            )
        })
        .collect();
    let entries = entries.join(", ");
    format!(r#"{{"version": 0, "instructions": "leads", "limits": [{entries}]}}"#)
}

/// The first of the two files of group 1, of the one key `reports`, `board`.
fn first() -> String {
    file(&[("reports", "board", 3, 2, 600)])
}

/// The second file of group 1, of the same key with other bounds.
fn second() -> String {
    file(&[("reports", "board", 5, 4, 60)])
}

/// The first file with another `version`, which the reader refuses.
fn refused() -> String {
    first().replacen("\"version\": 0", "\"version\": 1", 1)
}

fn change(text: &str, expect: u64) -> Event {
    change_at(PATH, text, expect)
}

fn change_at(path: &str, text: &str, expect: u64) -> Event {
    Event::Change {
        path: path.to_owned(),
        text: text.to_owned(),
        expect,
    }
}

/// The key `reports`, `board` with these bounds, as group 1 writes the standing limits by hand.
fn standing(leads_at_most: u64, held_at_most: u64, spare_seconds: u64) -> Vec<(String, Limit)> {
    let limit = Limit {
        leads_at_most,
        held_at_most,
        spare_seconds,
    };
    vec![("reports/board".to_owned(), limit)]
}

/// The record's standing limits, each key as `<scope>/<responsibility>`, with the directory.
fn limits_of(record: &Record) -> Option<(String, Vec<(String, Limit)>)> {
    let limits = record.requested()?;
    let entries = limits.entries();
    let entries = entries
        .map(|((scope, responsibility), limit)| (format!("{scope}/{responsibility}"), *limit));
    let directory = limits.instructions().to_str()?.to_owned();
    Some((directory, entries.collect()))
}

/// A summary written by hand: the duty `request` of the key `reports`, `board`, under `version`,
/// as its `number`th tell, with this holder and work state; a closed one where the work state is
/// none.
fn told(
    request: &str,
    version: u64,
    number: u64,
    holder: Option<&str>,
    work_state: Option<WorkState>,
) -> Summary {
    Summary {
        request: request.to_owned(),
        number,
        scope: "reports".to_owned(),
        responsibility: "board".to_owned(),
        accepted_at: at(0),
        closes_by: at(CLOSES),
        holder: holder.map(str::to_owned),
        authority_version: version,
        cause: Some(if version == 1 { "accepted" } else { "transfer" }.to_owned()),
        successor: Some("lin".to_owned()),
        state: if work_state.is_some() {
            "held"
        } else {
            "closed"
        }
        .to_owned(),
        work_state,
        may_move: false,
    }
}

fn tell(summary: &Summary) -> Event {
    Event::Tell(summary.clone())
}

/// The record behind `events`, each in a task of its own, the `k`th at `at(k + 1)`.
fn read(events: &[Event]) -> Record {
    let tasks = events.iter().zip(1..);
    tasks.fold(Record::default(), |record, (event, k)| {
        record::task(record, vec![event.clone()], at(k))
    })
}

fn duties(record: &Record) -> Vec<Summary> {
    record.duties().cloned().collect()
}

/// Group 1: an empty record stands at version 0 with no limits, no version and no duty, and a
/// change that expects 0 takes version 1 at its task's moment, with the file's limits.
#[test]
fn a_change_that_expects_the_standing_version_takes_the_next_one() {
    let empty = Record::default();
    assert_eq!(empty.allocation_version(), 0);
    assert_eq!(empty.versions(), &[]);
    assert_eq!(limits_of(&empty), None);
    assert_eq!(duties(&empty), []);

    let changed = record::transition(empty, &change(&first(), 0), at(5));
    assert_eq!(changed.allocation_version(), 1);
    assert_eq!(changed.versions(), &[(1, at(5))]);
    let limits = (INSTRUCTIONS.to_owned(), standing(3, 2, 600));
    assert_eq!(limits_of(&changed), Some(limits));
    assert_eq!(duties(&changed), []);
}

/// Group 1: of two changes with different limits that expect one version, the first read is
/// taken and the second changes nothing, in one task in either order and in two tasks. Rejects a
/// change taken with no compare, and the last change of a task winning.
#[test]
fn of_two_changes_that_expect_one_version_the_first_read_is_taken() {
    let (a, b) = (change(&first(), 0), change(&second(), 0));
    for (events, limits) in [
        (vec![a.clone(), b.clone()], standing(3, 2, 600)),
        (vec![b.clone(), a.clone()], standing(5, 4, 60)),
    ] {
        let taken = record::task(Record::default(), events, at(5));
        assert_eq!(taken.allocation_version(), 1);
        assert_eq!(taken.versions(), &[(1, at(5))]);
        assert_eq!(limits_of(&taken), Some((INSTRUCTIONS.to_owned(), limits)));
    }
    let once = read(std::slice::from_ref(&a));
    assert_eq!(read(&[a, b]), once);
    assert_eq!(once.versions(), &[(1, at(1))]);
}

/// Group 1: a change that expects a lower or a higher version than the standing one, and one
/// whose text or path the limits' reader refuses, leave the record equal, also an empty one.
#[test]
fn a_change_that_expects_another_version_or_is_refused_changes_nothing() {
    let at_two = read(&[change(&first(), 0), change(&second(), 1)]);
    assert_eq!(at_two.allocation_version(), 2);
    let twice = file(&[
        ("reports", "board", 1, 1, 0),
        ("reports", "board", 5, 4, 60),
    ]);
    for event in [
        change(&first(), 0),
        change(&first(), 1),
        change(&first(), 3),
        change(&first(), u64::MAX),
        change(&refused(), 2),
        change(&twice, 2),
        change("", 2),
        change_at("limits.json", &first(), 2),
    ] {
        assert_eq!(record::transition(at_two.clone(), &event, at(9)), at_two);
    }
    for event in [change(&first(), 1), change(&refused(), 0)] {
        let empty = Record::default();
        assert_eq!(record::transition(empty, &event, at(9)), Record::default());
    }
}

/// Group 1: the earlier limits sent again under the standing version take a higher version, and
/// so do the standing limits themselves sent again; `versions` keeps each number with its task's
/// moment. Rejects a rollback that lowers the version, and a change that takes no version where
/// its limits equal the standing ones.
#[test]
fn the_earlier_limits_sent_again_take_a_higher_version() {
    let back = read(&[
        change(&first(), 0),
        change(&second(), 1),
        change(&first(), 2),
    ]);
    assert_eq!(back.allocation_version(), 3);
    assert_eq!(back.versions(), &[(1, at(1)), (2, at(2)), (3, at(3))]);
    let limits = (INSTRUCTIONS.to_owned(), standing(3, 2, 600));
    assert_eq!(limits_of(&back), Some(limits.clone()));

    let again = record::task(back, vec![change(&first(), 3)], at(4));
    assert_eq!(
        again.versions(),
        &[(1, at(1)), (2, at(2)), (3, at(3)), (4, at(4))]
    );
    assert_eq!(limits_of(&again), Some(limits));
}

/// Group 1: a change, taken or refused, leaves every summary as it stood, also a taken one whose
/// limits name no key of the duties. Rejects a change that moves or drops a duty in its own
/// step.
#[test]
fn a_change_leaves_every_summary_as_it_stood() {
    let ada = told("board-1", 1, 2, Some("ada"), Some(WorkState::Idle));
    let lin = Summary {
        scope: "billing".to_owned(),
        responsibility: "ledger".to_owned(),
        ..told("ledger-1", 2, 1, Some("lin"), Some(WorkState::Blocked))
    };
    let held = read(&[tell(&ada), tell(&lin)]);
    for (event, version) in [
        (change(&first(), 0), 1),
        (change(&file(&[]), 0), 1),
        (change(&first(), 4), 0),
    ] {
        let changed = record::task(held.clone(), vec![event], at(9));
        assert_eq!(changed.allocation_version(), version);
        assert_eq!(duties(&changed), [ada.clone(), lin.clone()]);
    }
}

/// The six orders of three things.
const ORDERS: [[usize; 3]; 6] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 0, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
];

/// Group 2: three tells of one duty, read in each of their six orders, each in a task of its own
/// and all in one task, and again with each tell read twice, leave the summary of the greatest
/// `authority_version`, then `number`: of two under one version the greater number wins, and a
/// greater version wins over a greater number. Rejects the last tell read winning, a tell read
/// twice counted twice, and an order by `number` alone or by `authority_version` alone.
#[test]
fn each_order_of_three_tells_leaves_the_greatest_version_then_number() {
    let tells = [
        told("board-1", 1, 1, Some("ada"), Some(WorkState::Queued)),
        told("board-1", 2, 2, Some("lin"), Some(WorkState::Queued)),
        told("board-1", 2, 3, Some("lin"), Some(WorkState::Idle)),
    ];
    for order in ORDERS {
        let once: Vec<_> = order.iter().map(|&k| tell(&tells[k])).collect();
        let twice: Vec<_> = once.iter().flat_map(|e| [e.clone(), e.clone()]).collect();
        for events in [once, twice] {
            let apart = read(&events);
            assert_eq!(duties(&apart), [tells[2].clone()]);
            let together = record::task(Record::default(), events, at(1));
            assert_eq!(duties(&together), [tells[2].clone()]);
        }
    }
    let by_number = told("board-1", 1, 3, Some("ada"), Some(WorkState::Idle));
    let by_version = told("board-1", 2, 2, Some("lin"), Some(WorkState::Queued));
    for events in [
        [tell(&by_number), tell(&by_version)],
        [tell(&by_version), tell(&by_number)],
    ] {
        assert_eq!(duties(&read(&events)), vec![by_version.clone()]);
    }
}

/// Group 2: a closed summary drops its duty, also one numbered below the open summary it reads
/// behind and one of a lower `authority_version`, and leaves every other duty as it stood.
/// Rejects a closed duty counted, and a close judged by the tells' order, by `number` or by
/// `authority_version`.
#[test]
fn a_closed_summary_drops_its_duty() {
    let open = told("board-1", 2, 2, Some("ada"), Some(WorkState::Idle));
    let other = told("board-2", 1, 1, Some("ada"), Some(WorkState::Queued));
    for (version, number) in [(2, 3), (2, 1), (1, 3)] {
        let closed = told("board-1", version, number, Some("ada"), None);
        let record = read(&[tell(&open), tell(&other), tell(&closed)]);
        assert_eq!(duties(&record), vec![other.clone()]);
        let at_once = record::task(Record::default(), vec![tell(&open), tell(&closed)], at(1));
        assert_eq!(at_once, Record::default());
    }
}

/// Group 2: a task at or behind a duty's `closes_by` drops it with no tell read and leaves a duty
/// that closes later as it stood; a tell read in such a task does not stand, and a change read at
/// such a moment drops the duty beside the version it takes; a task a millisecond ahead of it
/// keeps it. Rejects an overdue duty counted, one overdue duty that drops another, and a
/// transition that drops the told duty alone.
#[test]
fn a_task_at_a_duty_closes_by_drops_it_with_no_tell() {
    let open = told("board-1", 1, 1, Some("ada"), Some(WorkState::Idle));
    let later = Summary {
        closes_by: at(CLOSES + 2),
        ..told("board-2", 1, 1, Some("lin"), Some(WorkState::Queued))
    };
    let held = read(&[tell(&open), tell(&later)]);
    let ahead = at(CLOSES) - Duration::from_millis(1);
    assert_eq!(
        duties(&record::task(held.clone(), vec![], ahead)),
        [open.clone(), later.clone()]
    );
    for overdue in [at(CLOSES), at(CLOSES + 1)] {
        let dropped = record::task(held.clone(), vec![], overdue);
        assert_eq!(duties(&dropped), vec![later.clone()]);
        let late = record::task(Record::default(), vec![tell(&open)], overdue);
        assert_eq!(late, Record::default());
        let one = record::transition(Record::default(), &tell(&open), overdue);
        assert_eq!(one, Record::default());
        let changed = record::transition(held.clone(), &change(&first(), 0), overdue);
        assert_eq!(changed.versions(), &[(1, overdue)]);
        assert_eq!(duties(&changed), vec![later.clone()]);
    }
}

/// Group 2: an earlier tell read behind its duty's closing one stands, as a close keeps no
/// numbers, until the first task at or behind the duty's `closes_by`, and no longer. Rejects a
/// duty that a late tell keeps past its deadline.
#[test]
fn a_tell_read_behind_the_closing_one_stands_until_closes_by() {
    let early = told("board-1", 1, 1, Some("ada"), Some(WorkState::Queued));
    let later = told("board-1", 1, 2, Some("ada"), Some(WorkState::Idle));
    let closed = told("board-1", 1, 3, Some("ada"), None);
    let behind = read(&[tell(&later), tell(&closed), tell(&early)]);
    assert_eq!(duties(&behind), [early]);
    let ahead = at(CLOSES) - Duration::from_millis(1);
    assert_eq!(record::task(behind.clone(), vec![], ahead), behind);
    assert_eq!(record::task(behind, vec![], at(CLOSES)), Record::default());
}

/// Group 2: inside one task a duty's close applies behind that duty's open tells, whatever their
/// order in the task's list: a task that lists the close ahead of an earlier open tell ends with
/// no duty of that id, as the opposite order does, and leaves another duty as it stood. Rejects a
/// task that applies tells in arrival order, where the closed duty is counted until `closes_by`.
#[test]
fn inside_one_task_a_close_applies_behind_its_duty_s_open_tells() {
    let early = told("board-1", 1, 1, Some("ada"), Some(WorkState::Queued));
    let later = told("board-1", 1, 2, Some("ada"), Some(WorkState::Idle));
    let closed = told("board-1", 1, 3, Some("ada"), None);
    let other = told("board-2", 1, 1, Some("lin"), Some(WorkState::Active));
    let held = read(&[tell(&later), tell(&other)]);
    for events in [[&closed, &early], [&early, &closed]] {
        let events = events.into_iter().map(tell).collect();
        let record = record::task(held.clone(), events, at(3));
        assert_eq!(duties(&record), vec![other.clone()]);
    }
}

/// Group 2: a record that read closed duties, tells repeated while their duty stood open and
/// refused changes equals one that never read them. Rejects a record that grows with them.
#[test]
fn closed_duties_repeated_tells_and_refused_changes_leave_nothing() {
    let ada = told("board-1", 1, 1, Some("ada"), Some(WorkState::Queued));
    let lin = told("board-2", 2, 4, Some("lin"), Some(WorkState::Active));
    let gone = told("board-3", 1, 1, Some("ada"), Some(WorkState::Idle));
    let closed = told("board-3", 1, 2, Some("ada"), None);
    let bare = read(&[change(&first(), 0), tell(&ada), tell(&lin)]);
    let full = read(&[
        change(&first(), 0),
        tell(&ada),
        tell(&gone),
        tell(&ada),
        change(&second(), 0),
        tell(&lin),
        tell(&closed),
        change(&refused(), 1),
        tell(&lin),
    ]);
    assert_eq!(full, bare);
}

/// The made-up request of the duty `id` of `reports`, `board`, read by the request's one reader;
/// it names the pair of `ada` and `lin` where `paired`, and else no pair.
fn request(id: &str, paired: bool) -> Request {
    let pair = if paired {
        r#""owner": "ada", "successor": "lin","#
    } else {
        ""
    };
    let text = format!(
        r#"{{"version": 0, "id": "{id}", "scope": "reports", "responsibility": "board",
        "target": "dashboard", "change": "Add a row", {pair} "duty_deadline_seconds": 300,
        "deadline_seconds": {CLOSES}, "result": "result.json"}}"#
    );
    let carried = serde_json::json!({ "path": "/updates/request.json", "text": text });
    let carried: RequestFile = serde_json::from_value(carried).expect("the carried form decodes");
    Request::parse(carried).expect("the request reads")
}

/// The first summary of the real record of a duty accepted at 0 and behind `events`, each in a
/// task of its own at 1 and on.
fn real(id: &str, paired: bool, events: &[duty::Event]) -> Summary {
    let accepted = duty::Record::accept(request(id, paired), at(0));
    let tasks = events.iter().zip(1..);
    let record = tasks.fold(accepted, |record, (event, k)| {
        duty::task(record, vec![event.clone()], at(k))
    });
    record.summary(1)
}

/// What a told summary of group 3 reads, as written by hand: its scope, responsibility, holder
/// and word.
type Reads = (&'static str, &'static str, Option<&'static str>, WorkState);

/// The told summaries of group 3, with the key, the holder and the word each reads, as written
/// by hand: six from real records of the duty, of `reports`, `board`, two of them naming no
/// holder, and four scripted, of `billing`, `ledger`. For each two of the four words some
/// holder's counts under them differ, so a word counted under another shows in the text.
fn group_3() -> Vec<(Summary, Reads)> {
    let laid = duty::Event::Laid {
        name: "ada".to_owned(),
        version: 1,
        ok: true,
    };
    let answer = duty::Event::Answer {
        name: Some("ada".to_owned()),
        authority: None,
    };
    let transfer = duty::Event::Transfer {
        to: "lin".to_owned(),
        expect: 1,
    };
    // The transfer's install, failed until its attempts under the version are spent.
    let spent = (1..=duty::ATTEMPTS).map(|number| duty::Event::Installed {
        number,
        ended: Acted::Failed(None),
    });
    let moved_and_spent: Vec<_> = std::iter::once(transfer).chain(spent).collect();
    let ledger = |summary: Summary| Summary {
        scope: "billing".to_owned(),
        responsibility: "ledger".to_owned(),
        ..summary
    };
    let (active, queued) = (WorkState::Active, WorkState::Queued);
    let (idle, blocked) = (WorkState::Idle, WorkState::Blocked);
    vec![
        (
            real("board-1", true, &[]),
            ("reports", "board", Some("ada"), queued),
        ),
        (
            real("board-2", true, std::slice::from_ref(&laid)),
            ("reports", "board", Some("ada"), idle),
        ),
        (
            real("board-3", true, &[laid, answer]),
            ("reports", "board", Some("ada"), active),
        ),
        (
            real("board-4", true, &moved_and_spent),
            ("reports", "board", Some("lin"), blocked),
        ),
        (
            real("board-5", false, &[]),
            ("reports", "board", None, queued),
        ),
        (
            real("board-8", false, &[]),
            ("reports", "board", None, queued),
        ),
        (
            ledger(told("ledger-1", 1, 3, Some("noor"), Some(active))),
            ("billing", "ledger", Some("noor"), active),
        ),
        (
            ledger(told("ledger-2", 1, 2, Some("noor"), Some(idle))),
            ("billing", "ledger", Some("noor"), idle),
        ),
        (
            ledger(told("ledger-3", 1, 1, Some("lin"), Some(queued))),
            ("billing", "ledger", Some("lin"), queued),
        ),
        (
            ledger(told("ledger-4", 1, 1, Some("noor"), Some(active))),
            ("billing", "ledger", Some("noor"), active),
        ),
    ]
}

/// The read-out of group 3's record, written by hand: version 2 with its two moments, the
/// standing limits of the two keys by scope, and the tally of the told summaries of group 3 by
/// key and holder, the duty that names no holder first.
const GROUP_3: &str = r#"{
  "version": 0,
  "allocation_version": 2,
  "versions": [
    {
      "version": 1,
      "at": "2027-01-01T00:00:05.000Z"
    },
    {
      "version": 2,
      "at": "2027-01-01T00:00:06.000Z"
    }
  ],
  "requested": {
    "instructions": "/factory/leads",
    "limits": [
      {
        "scope": "billing",
        "responsibility": "ledger",
        "leads_at_most": 2,
        "held_at_most": 1,
        "spare_seconds": 0
      },
      {
        "scope": "reports",
        "responsibility": "board",
        "leads_at_most": 3,
        "held_at_most": 2,
        "spare_seconds": 600
      }
    ]
  },
  "actual": [
    {
      "scope": "billing",
      "responsibility": "ledger",
      "holders": [
        {
          "holder": "lin",
          "active": 0,
          "queued": 1,
          "idle": 0,
          "blocked": 0
        },
        {
          "holder": "noor",
          "active": 2,
          "queued": 0,
          "idle": 1,
          "blocked": 0
        }
      ]
    },
    {
      "scope": "reports",
      "responsibility": "board",
      "holders": [
        {
          "active": 0,
          "queued": 2,
          "idle": 0,
          "blocked": 0
        },
        {
          "holder": "ada",
          "active": 1,
          "queued": 1,
          "idle": 1,
          "blocked": 0
        },
        {
          "holder": "lin",
          "active": 0,
          "queued": 0,
          "idle": 0,
          "blocked": 1
        }
      ]
    }
  ]
}
"#;

/// Group 3: a record of two keys and three holders, with duties under each of the four words and
/// two that name no holder, reads as [`GROUP_3`] byte for byte, beside a closed duty and an
/// overdue one that it does not count; the tells read in another order, or each in a task of its
/// own, give the same text, and two read-outs of one record are equal. Rejects a count that is
/// not the tally, a word marked present rather than counted, `active` and `idle` counted one
/// under the other, an entry for each duty that names no holder, the limits of an earlier
/// version, and a text that depends on arrival.
#[test]
fn the_read_out_holds_the_requested_limits_beside_the_tally() {
    let told_3 = group_3();
    for (summary, (scope, responsibility, holder, word)) in &told_3 {
        let reads = (
            &summary.scope[..],
            &summary.responsibility[..],
            summary.holder.as_deref(),
        );
        assert_eq!(
            reads,
            (*scope, *responsibility, *holder),
            "{}",
            summary.request
        );
        assert_eq!(summary.work_state, Some(*word), "{}", summary.request);
    }
    let two = file(&[
        ("reports", "board", 3, 2, 600),
        ("billing", "ledger", 2, 1, 0),
    ]);
    let opened = told("board-6", 1, 1, Some("ada"), Some(WorkState::Active));
    let closed = told("board-6", 1, 2, Some("ada"), None);
    let overdue = Summary {
        closes_by: at(4),
        ..told("board-7", 1, 1, Some("lin"), Some(WorkState::Idle))
    };
    let tells: Vec<_> = told_3.iter().map(|(summary, _)| tell(summary)).collect();
    let base = record::task(Record::default(), vec![change(&first(), 0)], at(5));

    let mut events = vec![tell(&opened), change(&two, 1), tell(&overdue)];
    events.extend(tells.iter().cloned());
    events.push(tell(&closed));
    let record = record::task(base.clone(), events, at(6));
    assert_eq!(record.read_out(), GROUP_3);
    assert_eq!(record.read_out(), record.read_out());

    let mut reversed = tells.clone();
    reversed.reverse();
    reversed.push(change(&two, 1));
    let reversed = record::task(base.clone(), reversed, at(6));
    assert_eq!(reversed.read_out(), GROUP_3);
    let apart = (std::iter::once(change(&two, 1)).chain(tells)).fold(base, |record, event| {
        record::task(record, vec![event], at(6))
    });
    assert_eq!(apart.read_out(), GROUP_3);
}

/// Group 3: `actual` holds each key with an open duty and no other. A key that the limits name
/// with no open duty is left out, a duty of a key that the limits do not name is counted, and
/// the keys of one scope stand by responsibility, whatever their duties' ids. Rejects `actual`
/// listed from the limits' keys, a duty left uncounted where its key has no limits, and the keys
/// of one scope in another order than by responsibility.
#[test]
fn actual_holds_each_key_with_an_open_duty_by_scope_then_responsibility() {
    let limits = file(&[
        ("reports", "board", 3, 2, 600),
        ("billing", "ledger", 2, 1, 0),
    ]);
    let board = told("board-1", 1, 1, Some("ada"), Some(WorkState::Active));
    let audit = Summary {
        responsibility: "audit".to_owned(),
        ..told("check-1", 1, 1, Some("lin"), Some(WorkState::Idle))
    };
    let events = vec![tell(&board), tell(&audit), change(&limits, 0)];
    let record = record::task(Record::default(), events, at(5));
    let read: serde_json::Value =
        serde_json::from_str(&record.read_out()).expect("the read-out is JSON");
    let actual = serde_json::json!([
        {
            "scope": "reports",
            "responsibility": "audit",
            "holders": [{"holder": "lin", "active": 0, "queued": 0, "idle": 1, "blocked": 0}],
        },
        {
            "scope": "reports",
            "responsibility": "board",
            "holders": [{"holder": "ada", "active": 1, "queued": 0, "idle": 0, "blocked": 0}],
        },
    ]);
    assert_eq!(read["actual"], actual);
}

/// Group 3: an empty record's text holds `version` and `allocation_version` 0 alone, and a
/// record of an empty list of limits and no duty holds the directory and no `limits` or
/// `actual`. Rejects a field that holds nothing written out.
#[test]
fn a_field_that_holds_nothing_is_left_out() {
    let empty = "{\n  \"version\": 0,\n  \"allocation_version\": 0\n}\n";
    assert_eq!(Record::default().read_out(), empty);
    let no_limits = record::transition(Record::default(), &change(&file(&[]), 0), at(5));
    let text = r#"{
  "version": 0,
  "allocation_version": 1,
  "versions": [
    {
      "version": 1,
      "at": "2027-01-01T00:00:05.000Z"
    }
  ],
  "requested": {
    "instructions": "/factory/leads"
  }
}
"#;
    assert_eq!(no_limits.read_out(), text);
}

/// Group 3: what `allocate` reads back from a read-out, by `read_back`: the standing version and
/// whether its limits are a file's. A record that took a file of two keys reads at version 1 with
/// the limits of that file, also as the file is written with its entries in the other order and
/// its directory as `./leads`, and with other limits of the same keys, of another directory or of
/// an empty list as other ones; an empty record reads at version 0 with no limits; a text that is
/// no read-out reads as none. Rejects a compare of the file's text, which takes the reordered file
/// for other limits, and one of the entries alone, which takes another directory for the same
/// limits.
#[test]
fn a_read_out_states_its_version_and_whether_its_limits_are_a_file_s() {
    let two = [
        ("reports", "board", 3, 2, 600),
        ("reports", "audit", 1, 1, 0),
    ];
    let took = record::transition(Record::default(), &change(&file(&two), 0), at(5));
    let text = took.read_out();
    let same = file(&[two[1], two[0]]).replacen("\"leads\"", "\"./leads\"", 1);
    let other = file(&[("reports", "board", 3, 2, 60), two[1]]);
    let elsewhere = file(&two).replacen("\"leads\"", "\"others\"", 1);
    let read = |file: &str| {
        let limits =
            factory_runtime::allocation::Limits::parse(PATH, file).expect("the file reads");
        (
            record::read_back(&text, &limits),
            record::read_back(&Record::default().read_out(), &limits),
        )
    };
    assert_eq!(read(&same), (Some((1, true)), Some((0, false))));
    for file in [other, elsewhere, file(&[])] {
        assert_eq!(read(&file), (Some((1, false)), Some((0, false))), "{file}");
    }
    let limits = factory_runtime::allocation::Limits::parse(PATH, &file(&two)).expect("reads");
    for no_read_out in ["", "{}", "[1]", "{\"allocation_version\": \"1\"}"] {
        assert_eq!(
            record::read_back(no_read_out, &limits),
            None,
            "{no_read_out}"
        );
    }
}
