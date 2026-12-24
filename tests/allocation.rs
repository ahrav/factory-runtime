//! The allocation's record, with no stack: its change, its tells, its leads and moves, and its
//! read-out (D1 to D8 of the specification of scaling). Each expected record and text is written
//! here by hand from the ticket, and the tells are read in every order.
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
//! an open duty or a lead and no other. Rejects a count that differs from the tally, a text that
//! depends on the order of arrival, and a field that holds nothing.
//!
//! Group 4, leads and moves (issue #105's group 2): a duty moved twice, each move under its own
//! version; a tell read ahead of its move's end and behind it; the gate held while a moved duty's
//! summary reads `moving`; a move whose duty closes, passes its `closes_by` or is handed to
//! another holder, and one whose end is refused or read twice; L1's rejections and a number
//! never used twice, also across two keys and behind the carried form; repeated answers that
//! leave the
//! record equal; an end of a laying that the record does not wait for; a retired lead until its
//! retire laying ends; a lowered bound's mark across a stretch with no entry; a changed limit
//! that binds
//! the next ask and move; the one timer; the read-out of leads and what stands open against a
//! text written by hand; M1, the carried form read back equal with a move, a laying and the
//! timer open; the record's equality, member by member; a key at rest behind its duties' close;
//! and a task earlier than the last one.
//!
//! Group 5, what stands, is the duty's own tests, which this file leaves as they are.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use factory_runtime::allocation::record::{self, Ended, Event, Open, Record};
use factory_runtime::allocation::{lead_instruction, Limit, Move};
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

/// A limits' file of these keys, each with its three bounds and an `ask_seconds` of 3600, past every
/// duty's `closes_by`, so an ask lapses in no case but those that write another value over it.
fn file(entries: &[(&str, &str, u64, u64, u64)]) -> String {
    let entries: Vec<_> = (entries.iter())
        .map(|(scope, responsibility, leads, held, spare)| {
            format!(
                r#"{{"scope": "{scope}", "responsibility": "{responsibility}",
                "leads_at_most": {leads}, "held_at_most": {held}, "spare_seconds": {spare}, "ask_seconds": 3600}}"#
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
        ask_seconds: 3600,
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
    // `lin` is first read at the sixth task in both records, as a lead the factory named keeps it.
    let bare = read(&[change(&first(), 0), tell(&ada)]);
    let bare = record::task(bare, vec![tell(&lin)], at(6));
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
    let accepted = duty::Record::accept(request(id, paired), at(0)).expect("the acceptance reads");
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
        ended: duty::Laying::Laid,
    };
    let answer = duty::Event::Answer {
        name: Ok("ada".to_owned()),
        authority: None,
    };
    let transfer = duty::Event::Transfer {
        to: "lin".to_owned(),
        expect: 1,
    };
    // The transfer's install, failed until its attempts under the version are spent. Each next
    // attempt opens in the task of its wait's timer, a second behind the first failure and two
    // behind the second (issue 135), so the timer's task at 5 opens nothing.
    let failed = |number| duty::Event::Installed {
        number,
        ended: Acted::Failed(None),
    };
    let timer = duty::Event::Due(duty::Deadline::Attempt);
    let spent = [
        failed(1),
        timer.clone(),
        failed(2),
        timer.clone(),
        timer,
        failed(duty::ATTEMPTS),
    ];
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
            real("board-4", true, &moved_and_spent),
            ("reports", "board", Some("lin"), blocked),
        ),
        (
            real("board-3", true, &[laid, answer]),
            ("reports", "board", Some("ada"), active),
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
/// key and holder, the duty that names no holder first, beside each key's leads by state and its
/// `waiting`; the leads the factory named, each first read at 6 seconds; and what stands open: the
/// timer at the earliest `closes_by`, and the move of `board-2`, the newest of `ada`'s duties that
/// may move above `held_at_most`, to `lin`, which holds one.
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
        "spare_seconds": 0,
        "ask_seconds": 3600
      },
      {
        "scope": "reports",
        "responsibility": "board",
        "leads_at_most": 3,
        "held_at_most": 2,
        "spare_seconds": 600,
        "ask_seconds": 3600
      }
    ]
  },
  "actual": [
    {
      "scope": "billing",
      "responsibility": "ledger",
      "leads": {
        "asked": 0,
        "serving": 2,
        "leaving": 0,
        "retired": 0
      },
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
      ],
      "waiting": 0
    },
    {
      "scope": "reports",
      "responsibility": "board",
      "leads": {
        "asked": 0,
        "serving": 2,
        "leaving": 0,
        "retired": 0
      },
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
      ],
      "waiting": 0
    }
  ],
  "leads": [
    {
      "scope": "billing",
      "responsibility": "ledger",
      "name": "lin",
      "state": "serving",
      "since": "2027-01-01T00:00:06.000Z"
    },
    {
      "scope": "billing",
      "responsibility": "ledger",
      "name": "noor",
      "state": "serving",
      "since": "2027-01-01T00:00:06.000Z"
    },
    {
      "scope": "reports",
      "responsibility": "board",
      "name": "ada",
      "state": "serving",
      "since": "2027-01-01T00:00:06.000Z"
    },
    {
      "scope": "reports",
      "responsibility": "board",
      "name": "lin",
      "state": "serving",
      "since": "2027-01-01T00:00:06.000Z"
    }
  ],
  "open": [
    {
      "kind": "timer",
      "due": "2027-01-01T00:10:00.000Z"
    },
    {
      "kind": "move",
      "request": "board-2",
      "from": "ada",
      "to": "lin",
      "expect": 1,
      "outcome": "open"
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

/// Group 3: `actual` holds each key with an open duty or a lead and no other. A key that the
/// limits name with no open duty is left out, a duty of a key that the limits do not name is
/// counted, and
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
            "leads": {"asked": 0, "serving": 1, "leaving": 0, "retired": 0},
            "holders": [{"holder": "lin", "active": 0, "queued": 0, "idle": 1, "blocked": 0}],
        },
        {
            "scope": "reports",
            "responsibility": "board",
            "leads": {"asked": 0, "serving": 1, "leaving": 0, "retired": 0},
            "holders": [{"holder": "ada", "active": 1, "queued": 0, "idle": 0, "blocked": 0}],
            "waiting": 0,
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

/// A summary written by hand of a duty that may move: held by `holder` under `version`, idle, no
/// answer counted and its own deadline unread.
fn free(request: &str, version: u64, number: u64, holder: &str) -> Summary {
    let idle = Some(WorkState::Idle);
    Summary {
        may_move: true,
        ..told(request, version, number, Some(holder), idle)
    }
}

/// A summary written by hand of a duty that a transfer took to `holder` under `version`, whose
/// install has not returned.
fn moving(request: &str, version: u64, number: u64, holder: &str) -> Summary {
    let active = Some(WorkState::Active);
    Summary {
        state: "moving".to_owned(),
        ..told(request, version, number, Some(holder), active)
    }
}

fn answer(lead: u64, name: &str) -> Event {
    let name = name.to_owned();
    Event::Answer { lead, name }
}

fn laid(lead: u64, retire: bool) -> Event {
    Event::Laid {
        lead,
        retire,
        ok: true,
    }
}

fn moved(request: &str, expect: u64, ended: Ended) -> Event {
    let request = request.to_owned();
    Event::Moved {
        request,
        expect,
        ended,
    }
}

fn move_of(request: &str, from: &str, to: &str, expect: u64) -> Open {
    let (request, from, to) = (request.to_owned(), from.to_owned(), to.to_owned());
    Open::Move(Move {
        request,
        from,
        to,
        expect,
    })
}

/// The laying of lead `number`'s ask instruction, or its retire instruction, under `directory`.
fn lay_under(directory: &str, number: u64, retire: bool) -> Open {
    let name = if retire { "retire.md" } else { "ask.md" };
    Open::Lay {
        scope: "reports".to_owned(),
        responsibility: "board".to_owned(),
        number,
        retire,
        file: PathBuf::from(format!("{directory}/leads/{number}/{name}")),
    }
}

fn lay(number: u64, retire: bool) -> Open {
    lay_under(INSTRUCTIONS, number, retire)
}

/// The one timer at the duties' `closes_by`.
fn closing() -> Open {
    Open::Timer { due: at(CLOSES) }
}

fn read_out(record: &Record) -> serde_json::Value {
    serde_json::from_str(&record.read_out()).expect("the read-out is JSON")
}

/// Each lead of the read-out by its number, or its name where it has none, with its state.
fn leads(record: &Record) -> Vec<(String, String)> {
    let read = read_out(record);
    let leads = read["leads"].as_array().cloned().unwrap_or_default();
    let who = |l: &serde_json::Value| match l["number"].as_u64() {
        Some(number) => number.to_string(),
        None => l["name"].as_str().unwrap_or_default().to_owned(),
    };
    let state = |l: &serde_json::Value| l["state"].as_str().unwrap_or_default().to_owned();
    leads.iter().map(|l| (who(l), state(l))).collect()
}

fn states(leads: &[(&str, &str)]) -> Vec<(String, String)> {
    (leads.iter())
        .map(|(who, state)| (who.to_string(), state.to_string()))
        .collect()
}

/// Each unsettled move of the read-out by its duty, with how its transfer last ended.
fn moves(record: &Record) -> Vec<(String, String)> {
    let read = read_out(record);
    let open = read["open"].as_array().cloned().unwrap_or_default();
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_owned();
    (open.iter().filter(|o| o["kind"] == "move"))
        .map(|o| (text(&o["request"]), text(&o["outcome"])))
        .collect()
}

/// The world of the moved duty: limits of `held_at_most` 2, `leads_at_most` 3 and
/// `spare_seconds` 0; `ada` holds `a-1` and `a-2`, which may not move, and `x-1`, which may, one
/// above its bound with no lead that has room, so one lead is asked for at 1 second; at 2 seconds
/// it answers as `lin`, and `x-1` moves to it under version 1.
fn served() -> (Record, Record) {
    let limits = file(&[("reports", "board", 3, 2, 0)]);
    let (active, x) = (Some(WorkState::Active), free("x-1", 1, 1, "ada"));
    let (a1, a2) = (
        told("a-1", 1, 1, Some("ada"), active),
        told("a-2", 1, 1, Some("ada"), active),
    );
    let events = vec![change(&limits, 0), tell(&a1), tell(&a2), tell(&x)];
    let asked = record::task(Record::default(), events, at(1));
    let served = record::task(asked.clone(), vec![laid(1, false), answer(1, "lin")], at(2));
    (asked, served)
}

/// Group 4: a duty moved twice, each move under its own version. The ask comes where no lead has
/// room, names its laying and no timer for a span (point 22), and stands open: a task with no
/// event asks for no second lead. The timer is due at the earliest
/// `closes_by` (point 20). The move's end and its duty's tell, read in either order, leave one
/// record: the end alone settles nothing and names the move no more, and the tell that reads the
/// duty held at the target above the version settles it. When `a-1` closes, `ada` has room for
/// `lin`'s duty, spare holds and has lasted, and `x-1` moves back under version 2; while its
/// summary names `ada` and reads `moving` the move alone holds `lin`, and the tell that reads it
/// held retires `lin`, whose retire laying's end, standing or spent, takes it off the record.
/// Until that end the
/// retired lead stands for nothing: a duty of `ada` above its bound goes to no lead and brings
/// the ask of lead 2, whose answer under `lin`'s name counts for nothing, and `lin`, named by a
/// duty, enters as a lead the factory named. Rejects a
/// move kept past its tell, an end that settles a move, a second move under the first move's
/// version, a retirement while a moved duty reads `moving`, an ask repeated while one is open,
/// a retired lead given a duty or kept as the holder's entry, a retirement written at another
/// moment than its task's, and a name on two numbered leads.
#[test]
fn a_duty_moved_twice_moves_under_each_version() {
    let (asked, served) = served();
    assert_eq!(record::open(&asked), [closing(), lay(1, false)]);
    let idle = record::task(asked, vec![], at(2));
    assert_eq!(record::open(&idle), [closing(), lay(1, false)]);
    assert_eq!(
        record::open(&served),
        [closing(), move_of("x-1", "ada", "lin", 1)]
    );
    let x2 = free("x-1", 2, 2, "lin");
    let told_first = record::task(served.clone(), vec![tell(&x2)], at(3));
    let ahead = record::task(told_first, vec![moved("x-1", 1, Ended::Taken)], at(4));
    let ended = record::task(served, vec![moved("x-1", 1, Ended::Taken)], at(3));
    assert_eq!(record::open(&ended), [closing()]);
    assert_eq!(moves(&ended), [("x-1".to_owned(), "accepted".to_owned())]);
    carried(&ended);
    let behind = record::task(ended, vec![tell(&x2)], at(4));
    assert_eq!(ahead, behind);
    assert_eq!(moves(&behind), []);

    let a1 = told("a-1", 1, 2, Some("ada"), None);
    let back = record::task(behind, vec![tell(&a1)], at(5));
    assert_eq!(
        record::open(&back),
        [closing(), move_of("x-1", "lin", "ada", 2)]
    );
    assert_eq!(
        leads(&back),
        states(&[("ada", "serving"), ("1", "leaving")])
    );
    let events = vec![
        tell(&moving("x-1", 3, 3, "ada")),
        moved("x-1", 2, Ended::Taken),
    ];
    let landed = record::task(back, events, at(6));
    assert_eq!(record::open(&landed), [closing()]);
    assert_eq!(
        leads(&landed),
        states(&[("ada", "serving"), ("1", "leaving")])
    );
    let held = told("x-1", 3, 4, Some("ada"), Some(WorkState::Idle));
    let held = record::task(landed, vec![tell(&held)], at(7));
    assert_eq!(record::open(&held), [closing(), lay(1, true)]);
    assert_eq!(
        leads(&held),
        states(&[("ada", "serving"), ("1", "retired")])
    );
    carried(&held);
    let retired = &read_out(&held)["leads"][1]["retired_at"];
    assert_eq!(retired, "2027-01-01T00:00:07.000Z");
    let waits = record::task(held.clone(), vec![tell(&free("z-1", 1, 1, "ada"))], at(8));
    assert_eq!(
        record::open(&waits),
        [closing(), lay(1, true), lay(2, false)]
    );
    let under = record::transition(waits, &answer(2, "lin"), at(9));
    let one_name = [(1, "lin", "counted"), (2, "lin", "refused")];
    assert_eq!(answers(&under), verdicts(&one_name));
    let named = told("l-1", 1, 1, Some("lin"), Some(WorkState::Active));
    let named = record::task(held.clone(), vec![tell(&named)], at(8));
    let entered = [("ada", "serving"), ("lin", "serving"), ("1", "retired")];
    assert_eq!(leads(&named), states(&entered));
    let gone = record::task(held.clone(), vec![laid(1, true)], at(8));
    assert_eq!(leads(&gone), states(&[("ada", "serving")]));
    // A retire laying whose attempts are spent has ended too.
    let spent = Event::Laid {
        lead: 1,
        retire: true,
        ok: false,
    };
    assert_eq!(record::task(held, vec![spent], at(8)), gone);
}

/// Group 4: a move settles where its duty closes, where a task reaches the duty's `closes_by`,
/// and where its duty's tell names another holder than the target above the version the move
/// expects (point 13); an end that names no unsettled move leaves the record equal; a refused end
/// names the move no more and keeps it unsettled, with its room, until its duty's tell, and a
/// second end of a move whose end is read changes nothing; an unknown end
/// names the move open again, unless a change takes the key's entry away in the same task, behind
/// which no transfer of the key is named while the move stays unsettled (point 17). Rejects a move
/// that outlives its duty or a handoff, an unknown end read as refused, a refused end that gives
/// the move's room up so that the duty is sent again, an end read twice, and a move sent again
/// with no limits.
#[test]
fn a_move_settles_with_its_duty_and_an_unknown_end_names_it_again() {
    let (_, served) = served();
    let closed = told("x-1", 1, 2, Some("ada"), None);
    assert_eq!(
        moves(&record::task(served.clone(), vec![tell(&closed)], at(3))),
        []
    );
    assert_eq!(moves(&record::task(served.clone(), vec![], at(CLOSES))), []);
    // A handoff to another holder than the target settles it, also while that install runs.
    let handed = moving("x-1", 2, 2, "bo");
    assert_eq!(
        moves(&record::task(served.clone(), vec![tell(&handed)], at(3))),
        []
    );
    let other = moved("x-1", 2, Ended::Taken);
    assert_eq!(record::transition(served.clone(), &other, at(3)), served);
    let refused = record::task(served.clone(), vec![moved("x-1", 1, Ended::Refused)], at(3));
    assert_eq!(record::open(&refused), [closing()]);
    assert_eq!(moves(&refused), [("x-1".to_owned(), "refused".to_owned())]);
    for again in [Ended::Taken, Ended::Unknown] {
        let again = moved("x-1", 1, again);
        assert_eq!(record::transition(refused.clone(), &again, at(4)), refused);
    }
    // The handoff that refused it, read behind the end, settles the move.
    let handed = told("x-1", 2, 2, Some("bo"), Some(WorkState::Active));
    assert_eq!(
        moves(&record::task(refused, vec![tell(&handed)], at(4))),
        []
    );

    let unknown = record::task(served.clone(), vec![moved("x-1", 1, Ended::Unknown)], at(3));
    carried(&unknown);
    assert_eq!(
        record::open(&unknown),
        [closing(), move_of("x-1", "ada", "lin", 1)]
    );
    assert_eq!(moves(&unknown), [("x-1".to_owned(), "unknown".to_owned())]);
    let events = vec![change(&file(&[]), 1), moved("x-1", 1, Ended::Unknown)];
    let removed = record::task(served, events, at(3));
    assert_eq!(record::open(&removed), [closing()]);
    assert_eq!(moves(&removed), [("x-1".to_owned(), "unknown".to_owned())]);
}

/// Each answer of the read-out: its lead's number, its name and its verdict.
fn answers(record: &Record) -> Vec<(u64, String, String)> {
    let read = read_out(record);
    let answers = read["answers"].as_array().cloned().unwrap_or_default();
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_owned();
    (answers.iter())
        .map(|a| {
            (
                a["number"].as_u64().unwrap_or(0),
                text(&a["name"]),
                text(&a["verdict"]),
            )
        })
        .collect()
}

fn verdicts(answers: &[(u64, &str, &str)]) -> Vec<(u64, String, String)> {
    (answers.iter())
        .map(|(n, name, verdict)| (*n, name.to_string(), verdict.to_string()))
        .collect()
}

/// The world of two asks: limits of `held_at_most` 1, `leads_at_most` 3 and `spare_seconds` 0;
/// `ada` holds `a-1`, which may not move, and `x-1` and `y-1`, which may, two above its bound with
/// no lead that has room, so at 1 second two leads are asked for, numbered 1 and 2.
fn two_asked() -> Record {
    let limits = file(&[("reports", "board", 3, 1, 0)]);
    let a1 = told("a-1", 1, 1, Some("ada"), Some(WorkState::Active));
    let (x, y) = (free("x-1", 1, 1, "ada"), free("y-1", 1, 1, "ada"));
    let events = vec![change(&limits, 0), tell(&a1), tell(&x), tell(&y)];
    record::task(Record::default(), events, at(1))
}

/// Group 4, L1: an answer under a name another lead stands under, under a name no transfer's
/// target takes, or of a number no lead holds counts for nothing, and two numbered leads answer
/// under one name once. A repeat of a counted answer keeps it as the latest refused one, and a
/// second repeat, in a later task, leaves the record as the first left it (G2). Behind a change
/// that takes the
/// key's entry away from another directory, the asked lead that nothing names retires, its retire
/// instruction under the directory of its ask (point 19); its answer counts for nothing while its
/// retire laying is owed; its laying's end takes it off the
/// record, its answer then changes nothing, and the next ask takes the number 3, its files under
/// the directory of the change that gave the entry back, also behind the
/// carried form of the record that the highest-numbered lead has left (M1). Rejects a number
/// made from the leads on record, on the record or read back from its carried form, a retired
/// lead served again by its answer, a name on
/// two leads, a record that grows or changes with repeated answers, and a ruling's retirements
/// taken one a task.
#[test]
fn an_answer_counts_once_under_a_number_used_once() {
    let asked = two_asked();
    assert_eq!(
        record::open(&asked),
        [closing(), lay(1, false), lay(2, false)]
    );
    // A change that takes the key's entry away retires both asked leads, which nothing names, in
    // its own task.
    let none = record::task(asked.clone(), vec![change(&file(&[]), 1)], at(2));
    let both = [("ada", "serving"), ("1", "retired"), ("2", "retired")];
    assert_eq!(leads(&none), states(&both));
    let answered = |record: &Record, lead, name| {
        record::transition(record.clone(), &answer(lead, name), at(2))
    };
    let refused = answered(&asked, 1, "ada");
    assert_eq!(answers(&refused), verdicts(&[(1, "ada", "refused")]));
    let all_asked = states(&[("ada", "serving"), ("1", "asked"), ("2", "asked")]);
    assert_eq!(leads(&refused), all_asked);
    let spaced = answered(&asked, 1, "a b");
    assert_eq!(answers(&spaced), verdicts(&[(1, "a b", "refused")]));
    assert_eq!(answered(&asked, 3, "lin"), asked);
    let lin = answered(&asked, 1, "lin");
    let both = answered(&lin, 2, "lin");
    let counted = verdicts(&[(1, "lin", "counted"), (2, "lin", "refused")]);
    assert_eq!(answers(&both), counted);
    let once = answered(&both, 1, "lin");
    let repeated = [
        (1, "lin", "counted"),
        (1, "lin", "refused"),
        (2, "lin", "refused"),
    ];
    assert_eq!(answers(&once), verdicts(&repeated));
    let later = record::transition(once.clone(), &answer(1, "lin"), at(3));
    assert_eq!(later, once);

    let events = vec![laid(1, false), laid(2, false), answer(1, "lin")];
    let served = record::task(asked, events, at(2));
    let away = change_at("/other/limits.json", &file(&[]), 1);
    let removed = record::task(served, vec![away], at(3));
    assert_eq!(record::open(&removed), [closing(), lay(2, true)]);
    let leaving = [("ada", "serving"), ("1", "leaving")];
    assert_eq!(
        leads(&removed),
        states(&[leaving[0], leaving[1], ("2", "retired")])
    );
    carried(&removed);
    let by_state = serde_json::json!({"asked": 0, "serving": 1, "leaving": 1, "retired": 1});
    assert_eq!(read_out(&removed)["actual"][0]["leads"], by_state);
    let late = record::transition(removed.clone(), &answer(2, "noor"), at(4));
    let late_refused = [(1, "lin", "counted"), (2, "noor", "refused")];
    assert_eq!(answers(&late), verdicts(&late_refused));
    let gone = record::task(removed, vec![laid(2, true)], at(4));
    assert_eq!(leads(&gone), states(&leaving));
    carried(&gone);
    assert_eq!(
        record::transition(gone.clone(), &answer(2, "noor"), at(5)),
        gone
    );
    let back = change_at(
        "/other/limits.json",
        &file(&[("reports", "board", 3, 1, 0)]),
        2,
    );
    let back = record::task(gone, vec![back], at(5));
    let x = move_of("x-1", "ada", "lin", 1);
    let third = lay_under("/other/leads", 3, false);
    assert_eq!(record::open(&back), [closing(), third, x]);
}

/// The world of two leads that serve: [`two_asked`], lead 1 answering as `lin` and lead 2 as
/// `noor`, `x-1` moved to `lin` and `y-1` to `noor`, each move settled by its duty's tell, which
/// reads it held there with an answer counted.
fn two_serving() -> Record {
    let events = vec![
        laid(1, false),
        laid(2, false),
        answer(1, "lin"),
        answer(2, "noor"),
    ];
    let served = record::task(two_asked(), events, at(2));
    let active = Some(WorkState::Active);
    let x = told("x-1", 2, 2, Some("lin"), active);
    let y = told("y-1", 2, 2, Some("noor"), active);
    record::task(served, vec![tell(&x), tell(&y)], at(3))
}

/// Group 4, points 18 and 28: a change that takes the key's entry away and one that gives it back
/// with `leads_at_most` lowered to 2, read by one task or by two, mark the same lead, the last
/// asked above the bound, `ada` counting by the duty it holds; and the mark stands while a change
/// takes the entry away again and another gives it back, one change a task. Rejects a mark that
/// the engine's batching decides, and a mark dropped across a stretch with no entry.
#[test]
fn a_lowered_bound_marks_one_lead_across_a_stretch_with_no_entry() {
    let serving = two_serving();
    let all = states(&[("ada", "serving"), ("1", "serving"), ("2", "serving")]);
    assert_eq!(leads(&serving), all);
    let (none, two) = (file(&[]), file(&[("reports", "board", 2, 1, 0)]));
    let events = vec![change(&none, 1), change(&two, 2)];
    let one_task = record::task(serving.clone(), events, at(4));
    carried(&one_task);
    let removed = record::task(serving, vec![change(&none, 1)], at(4));
    let away = states(&[("ada", "serving"), ("1", "leaving"), ("2", "leaving")]);
    assert_eq!(leads(&removed), away);
    let two_tasks = record::task(removed, vec![change(&two, 2)], at(5));
    let marked = states(&[("ada", "serving"), ("1", "serving"), ("2", "leaving")]);
    assert_eq!(leads(&one_task), marked);
    assert_eq!(leads(&two_tasks), marked);
    let gone = record::task(one_task, vec![change(&none, 3)], at(6));
    let again = record::task(gone, vec![change(&two, 4)], at(7));
    assert_eq!(leads(&again), marked);
}

/// Group 4, capability 1: a changed limit binds the next ask and move. Under `held_at_most` 2
/// `ada`'s two duties rule nothing; lowered to 1 with `leads_at_most` 1 one waits and no lead is
/// asked for, the budget being spent; `leads_at_most` 2 asks for one, and its answer moves the
/// duty there. Rejects a limit read from an earlier version.
#[test]
fn a_changed_limit_binds_the_next_ask_and_move() {
    let a1 = told("a-1", 1, 1, Some("ada"), Some(WorkState::Active));
    let limits = |leads, held| file(&[("reports", "board", leads, held, 0)]);
    let events = vec![
        change(&limits(3, 2), 0),
        tell(&a1),
        tell(&free("x-1", 1, 1, "ada")),
    ];
    let held = record::task(Record::default(), events, at(1));
    assert_eq!(record::open(&held), [closing()]);
    let one = record::task(held, vec![change(&limits(1, 1), 1)], at(2));
    assert_eq!(record::open(&one), [closing()]);
    assert_eq!(read_out(&one)["actual"][0]["waiting"], 1);
    let two = record::task(one, vec![change(&limits(2, 1), 2)], at(3));
    assert_eq!(record::open(&two), [closing(), lay(1, false)]);
    let served = record::task(two, vec![laid(1, false), answer(1, "lin")], at(4));
    assert_eq!(
        record::open(&served),
        [closing(), move_of("x-1", "ada", "lin", 1)]
    );
}

/// Group 4, points 20 to 22: the one timer is due at the earliest `closes_by` behind an ask that
/// breaks spare; at the end of the spare span while the span runs, that end being earlier; at
/// `closes_by` again once the span has lasted, while the leaving lead's duty, which may not move,
/// holds it; and behind the key's last retirement no span is named. Rejects a timer for a span
/// behind an ask, a timer due at or before its task, and a spare moment kept behind the last
/// retirement.
#[test]
fn the_one_timer_is_due_at_a_span_s_end_or_the_earliest_closes_by() {
    let limits = file(&[("reports", "board", 3, 2, 60)]);
    let active = Some(WorkState::Active);
    let (a1, a2) = (
        told("a-1", 1, 1, Some("ada"), active),
        told("a-2", 1, 1, Some("ada"), active),
    );
    let events = vec![
        change(&limits, 0),
        tell(&a1),
        tell(&a2),
        tell(&free("x-1", 1, 1, "ada")),
    ];
    let asked = record::task(Record::default(), events, at(1));
    assert_eq!(record::open(&asked), [closing(), lay(1, false)]);
    let served = record::task(asked, vec![laid(1, false), answer(1, "lin")], at(2));
    let x = told("x-1", 2, 2, Some("lin"), active);
    let held = record::task(served, vec![tell(&x)], at(3));
    assert_eq!(record::open(&held), [closing()]);
    let closed = told("a-1", 1, 2, Some("ada"), None);
    let spare = record::task(held, vec![tell(&closed)], at(4));
    carried(&spare);
    let span = Open::Timer { due: at(64) };
    assert_eq!(record::open(&spare), std::slice::from_ref(&span));
    let running = record::task(spare, vec![], at(30));
    assert_eq!(record::open(&running), std::slice::from_ref(&span));
    // One second ahead of the span's end the lead still serves.
    let ahead = record::task(running, vec![], at(63));
    assert_eq!(record::open(&ahead), [span]);
    assert_eq!(
        leads(&ahead),
        states(&[("ada", "serving"), ("1", "serving")])
    );
    let lasted = record::task(ahead, vec![], at(64));
    assert_eq!(record::open(&lasted), [closing()]);
    assert_eq!(
        leads(&lasted),
        states(&[("ada", "serving"), ("1", "leaving")])
    );
    let x = told("x-1", 2, 3, Some("lin"), None);
    let retired = record::task(lasted, vec![tell(&x)], at(80));
    assert_eq!(record::open(&retired), [closing(), lay(1, true)]);
}

/// Group 4, D5 at a task earlier than the last: a span of 60 seconds that starts at 4 ends at 64,
/// where the last asked lead is leaving, though `lin`'s duty keeps it from retiring. A task at 65
/// changes nothing; one at 63, ahead of the span's end, reads the lead serving and the timer due
/// at 64 again. Rejects a key left unruled because no event reached it, where the task's time
/// fell back behind the end that its last ruling read.
#[test]
fn a_lead_serves_again_at_a_task_earlier_than_its_span_s_end() {
    let limits = file(&[("reports", "board", 3, 2, 60)]);
    let (_, served) = served();
    let events = vec![
        change(&limits, 1),
        tell(&told("x-1", 2, 2, Some("lin"), Some(WorkState::Active))),
        tell(&told("a-1", 1, 2, Some("ada"), None)),
    ];
    let spare = record::task(served, events, at(4));
    assert_eq!(record::open(&spare), [Open::Timer { due: at(64) }]);
    let serving = states(&[("ada", "serving"), ("1", "serving")]);
    let leaving = states(&[("ada", "serving"), ("1", "leaving")]);
    let lasted = record::task(spare, vec![], at(64));
    assert_eq!(leads(&lasted), leaving);
    let stands = record::task(lasted.clone(), vec![], at(65));
    assert_eq!(stands, lasted);
    let earlier = record::task(stands, vec![], at(63));
    assert_eq!(leads(&earlier), serving);
    assert_eq!(record::open(&earlier), [Open::Timer { due: at(64) }]);
}

/// Group 4, D5's moment behind a retirement that is not the key's last (`held_at_most` 2, a span
/// of 60 seconds). `ada` and lead 1 hold two duties each and lead 2 none from 10 seconds on, so
/// spare holds from there and lead 2 retires at 70. Behind it lead 1's two duties fit no room at
/// `ada`: spare holds no more, no moment stands and the timer is due at `closes_by`. The next task,
/// at 130, reads lead 1's duties closed: spare starts there, and lead 1 retires at 190. Where lead
/// 1's duties closed ahead of 70, spare holds behind lead 2's retirement: the moment starts again
/// at 70, and lead 1 retires a whole span behind it, at 130. Rejects a moment kept for the leads
/// that remain where spare does not hold for them, which retires lead 1 at 130 in the first course,
/// and one dropped where it does.
#[test]
fn a_retirement_starts_the_span_again_only_where_spare_holds_for_the_leads_that_remain() {
    let limits = file(&[("reports", "board", 3, 2, 60)]);
    let active = Some(WorkState::Active);
    let work = |request, holder, number| told(request, 2, number, Some(holder), active);
    let end = |request, holder| tell(&told(request, 2, 3, Some(holder), None));
    let held = ["a-1", "a-2"].map(|a| tell(&told(a, 1, 1, Some("ada"), active)));
    let free = ["x-1", "x-2", "x-3"].map(|x| tell(&free(x, 1, 1, "ada")));
    let events = [vec![change(&limits, 0)], held.to_vec(), free.to_vec()].concat();
    let asked = record::task(Record::default(), events, at(1));
    let events = [1, 2].map(|k| laid(k, false)).to_vec();
    let events = [events, vec![answer(1, "lin"), answer(2, "noor")]].concat();
    let served = record::task(asked, events, at(2));
    let landed = [("x-1", "lin"), ("x-2", "lin"), ("x-3", "noor")];
    let landed = landed.map(|(x, lead)| tell(&work(x, lead, 2))).to_vec();
    let full = record::task(served, landed, at(3));
    let spare = record::task(full, vec![end("x-3", "noor")], at(10));
    let span = |due| Open::Timer { due: at(due) };
    assert_eq!(record::open(&spare), [span(70)]);
    let both = states(&[("ada", "serving"), ("1", "serving"), ("2", "retired")]);
    let one = states(&[("ada", "serving"), ("1", "serving")]);
    let gone = states(&[("ada", "serving"), ("1", "retired")]);
    let closed = vec![end("x-1", "lin"), end("x-2", "lin")];

    let retired = record::task(spare.clone(), vec![], at(70));
    assert_eq!(leads(&retired), both);
    assert_eq!(record::open(&retired), [closing(), lay(2, true)]);
    let events = [vec![laid(2, true)], closed.clone()].concat();
    let starts = record::task(retired, events, at(130));
    assert_eq!(leads(&starts), one);
    assert_eq!(record::open(&starts), [span(190)]);
    assert_eq!(leads(&record::task(starts, vec![], at(190))), gone);

    let empty = record::task(spare, closed, at(20));
    let retired = record::task(empty, vec![], at(70));
    assert_eq!(leads(&retired), both);
    assert_eq!(record::open(&retired), [span(130), lay(2, true)]);
    let ahead = record::task(retired, vec![laid(2, true)], at(129));
    assert_eq!(leads(&ahead), one);
    assert_eq!(leads(&record::task(ahead, vec![], at(130))), gone);
}

/// Group 4, D5's moment behind a retirement whose ruling also moves a duty (`held_at_most` 1, a span
/// of 60 seconds). `ada` and leads 1 to 4 hold one duty each. One task, at 10 seconds, reads lead
/// 1's and lead 4's duties closed and `leads_at_most` lowered to 2, which marks leads 2 to 4: lead 4
/// retires, and `x-2` moves off lead 2 into the one free place, at lead 1. Lead 3's duty, which may
/// not move, then fits nowhere, so no moment stands. The next task, at 70, reads `x-2` closed: spare
/// starts there and lead 1, which no bound marks, serves on. Rejects a moment kept on room that the
/// ruling's own transfer takes, which retires lead 1 at 70.
#[test]
fn a_retirement_beside_a_transfer_starts_no_span_on_the_room_the_transfer_takes() {
    let limits = |leads| file(&[("reports", "board", leads, 1, 60)]);
    let active = Some(WorkState::Active);
    let names = ["lin", "noor", "pim", "rue"];
    let duties = ["x-1", "x-2", "x-3", "x-4"];
    let mut events = vec![change(&limits(5), 0)];
    events.push(tell(&told("a-1", 1, 1, Some("ada"), active)));
    events.extend(duties.map(|x| tell(&free(x, 1, 1, "ada"))));
    let asked = record::task(Record::default(), events, at(1));
    let answers = (1..)
        .zip(names)
        .flat_map(|(k, n)| [laid(k, false), answer(k, n)]);
    let served = record::task(asked, answers.collect(), at(2));
    let mut landed: Vec<Event> = (duties.iter().zip(names))
        .map(|(x, lead)| tell(&free(x, 2, 2, lead)))
        .collect();
    landed.push(tell(&told("x-3", 2, 3, Some("pim"), active)));
    let full = record::task(served, landed, at(3));
    let end = |x, lead| tell(&told(x, 2, 9, Some(lead), None));
    let events = vec![change(&limits(2), 1), end("x-1", "lin"), end("x-4", "rue")];
    let lowered = record::task(full, events, at(10));
    let open = [closing(), lay(4, true), move_of("x-2", "noor", "lin", 2)];
    assert_eq!(record::open(&lowered), open);
    let events = vec![laid(4, true), end("x-2", "noor")];
    let starts = record::task(lowered, events, at(70));
    let expected = [
        ("ada", "serving"),
        ("1", "serving"),
        ("2", "retired"),
        ("3", "leaving"),
    ];
    assert_eq!(leads(&starts), states(&expected));
}

/// Group 4, D8: a span's end that does not fit a moment names no timer. Lead 1 serves, and one task
/// with no event drops every duty, so no `closes_by` stands and spare holds from that task on: at
/// 600 seconds the timer is due a span of 60 seconds later, and at the greatest whole second the
/// clock holds nothing is open. Rejects a span's end added unchecked, which panics there.
#[test]
fn a_span_s_end_that_does_not_fit_a_moment_names_no_timer() {
    let limits = file(&[("reports", "board", 3, 1, 60)]);
    let a1 = told("a-1", 1, 1, Some("ada"), Some(WorkState::Active));
    let x = free("x-1", 1, 1, "ada");
    let events = vec![change(&limits, 0), tell(&a1), tell(&x)];
    let asked = record::task(Record::default(), events, at(1));
    let served = record::task(asked, vec![laid(1, false), answer(1, "lin")], at(2));
    let spare = record::task(served.clone(), vec![], at(CLOSES));
    assert_eq!(record::open(&spare), [Open::Timer { due: at(660) }]);
    let greatest = UNIX_EPOCH + Duration::from_secs(i64::MAX.unsigned_abs());
    assert_eq!(greatest.checked_add(Duration::from_secs(60)), None);
    let far = record::task(served, vec![], greatest);
    assert_eq!(record::open(&far), []);
}

/// The world of the read-out: [`two_asked`], then at 2 seconds lead 1's laying ends standing and
/// it answers as `lin`, lead 2 answers as `ada`, a name another lead stands under, and `x-1` moves
/// to `lin`, while lead 2's laying is owed.
fn read_world() -> Record {
    let events = vec![laid(1, false), answer(1, "lin"), answer(2, "ada")];
    record::task(two_asked(), events, at(2))
}

/// The read-out of [`read_world`], written by hand: the key's leads by state, `ada`'s three
/// duties, one of them waiting with lead 2's room credited; `ada` as the factory named it, lead 1
/// serving as `lin` and lead 2 asked; lead 1's ask instruction; each lead's answer; and the timer,
/// lead 2's laying and the move of `x-1`.
const READ_WORLD: &str = r#"{
  "version": 0,
  "allocation_version": 1,
  "versions": [
    {
      "version": 1,
      "at": "2027-01-01T00:00:01.000Z"
    }
  ],
  "requested": {
    "instructions": "/factory/leads",
    "limits": [
      {
        "scope": "reports",
        "responsibility": "board",
        "leads_at_most": 3,
        "held_at_most": 1,
        "spare_seconds": 0,
        "ask_seconds": 3600
      }
    ]
  },
  "actual": [
    {
      "scope": "reports",
      "responsibility": "board",
      "leads": {
        "asked": 1,
        "serving": 2,
        "leaving": 0,
        "retired": 0
      },
      "holders": [
        {
          "holder": "ada",
          "active": 1,
          "queued": 0,
          "idle": 2,
          "blocked": 0
        }
      ],
      "waiting": 1
    }
  ],
  "leads": [
    {
      "scope": "reports",
      "responsibility": "board",
      "name": "ada",
      "state": "serving",
      "since": "2027-01-01T00:00:01.000Z"
    },
    {
      "number": 1,
      "scope": "reports",
      "responsibility": "board",
      "name": "lin",
      "state": "serving",
      "since": "2027-01-01T00:00:01.000Z",
      "answered_at": "2027-01-01T00:00:02.000Z"
    },
    {
      "number": 2,
      "scope": "reports",
      "responsibility": "board",
      "state": "asked",
      "since": "2027-01-01T00:00:01.000Z"
    }
  ],
  "instructions": [
    {
      "number": 1,
      "file": "/factory/leads/leads/1/ask.md",
      "at": "2027-01-01T00:00:02.000Z"
    }
  ],
  "answers": [
    {
      "number": 1,
      "name": "lin",
      "verdict": "counted",
      "at": "2027-01-01T00:00:02.000Z"
    },
    {
      "number": 2,
      "name": "ada",
      "verdict": "refused",
      "reason": "another lead serves as ada"
    }
  ],
  "open": [
    {
      "kind": "timer",
      "due": "2027-01-01T00:10:00.000Z"
    },
    {
      "kind": "lay",
      "number": 2,
      "file": "/factory/leads/leads/2/ask.md"
    },
    {
      "kind": "move",
      "request": "x-1",
      "from": "ada",
      "to": "lin",
      "expect": 1,
      "outcome": "open"
    }
  ]
}
"#;

/// Group 4, capabilities 4 and 5: the read-out of leads, answers, an instruction and what stands
/// open reads as [`READ_WORLD`] byte for byte; each move and each open item of a duty names it by
/// its request's id, and a laying names its lead by number. Rejects a field of D7's table left
/// out, a lead's state other than the record's, and a list in another order.
#[test]
fn the_read_out_holds_the_leads_answers_and_what_stands_open() {
    assert_eq!(read_world().read_out(), READ_WORLD);
}

/// Group 4, M1: the record with a move, a laying and the timer open encodes whole as one value
/// and reads back equal, with the same open items and the same read-out; so do the record of
/// [`served`], one whose spare span runs and one that keeps a lowered bound's mark, and, in their
/// own cases, a record whose move's end is read as taken or unknown, one that holds a retired
/// lead and one that the highest-numbered lead has left. Rejects a
/// carried form that drops a lead, a move, a move's end, a retirement, the counter of numbers, a
/// kept evaluation, a spare moment, a mark or the limits.
#[test]
fn the_carried_form_reads_back_equal() {
    for record in [read_world(), served().1, two_serving()] {
        carried(&record);
    }
}

/// The carried form of [`read_world`], a file of the tree.
const CARRIED: &str = include_str!("allocation/carried-v0.json");

/// Group 4, M1: the carried form of version 0, held by a file of the tree: it reads into the
/// record whose read-out is [`READ_WORLD`], and that record carries as the same JSON value. The
/// same record under version 1, one with no version, one whose limits' text the reader refuses,
/// one with a member that the form does not hold and a text that is no JSON are refused, the
/// first by its version. Rejects a form changed
/// under its version, under which a run carried by one build would read otherwise in another, and
/// a later form read as this one, or read with what it adds dropped.
#[test]
fn the_carried_form_of_version_0_is_the_file_of_the_tree() {
    let back = Record::carried(CARRIED.as_bytes()).expect("the file reads");
    assert_eq!(back.read_out(), READ_WORLD);
    let written: serde_json::Value = serde_json::from_str(CARRIED).expect("the file is JSON");
    assert_eq!(read_world().carry(), written);

    let refused = |text: &str| Record::carried(text.as_bytes()).expect_err("a refusal");
    let later = CARRIED.replacen("\"version\": 0", "\"version\": 1", 1);
    let named = "expected a carried record of version 0, found version 1";
    assert_eq!(refused(&later), named);
    refused(&CARRIED.replacen("\"version\": 0, ", "", 1));
    refused(&CARRIED.replacen("leads_at_most", "leads", 1));
    refused("no carried form");
    // Each object of the form, by its place, with a member more, as a later build could write.
    for place in [
        "",
        "/record",
        "/record/requested",
        "/record/duties/a-1",
        "/record/leads/0",
        "/record/moves/0",
        "/record/moves/0/change",
        "/record/keys/0/1",
        "/record/keys/0/1/kept",
    ] {
        let mut more = written.clone();
        let object = more.pointer_mut(place).expect("an object of the form");
        object["more"] = 1.into();
        let refusal = refused(&more.to_string());
        assert!(
            refusal.contains("unknown field `more`"),
            "{place}: {refusal}"
        );
    }
}

/// Group 4: two records that differ in one member alone are unequal, for each member that the
/// carried form names: the world of the read-out read back from its form, against the same form
/// with that member as the empty record has it. The members are those that the form's own reader
/// lists, so one that the form gains later fails the case until the world holds it. Rejects an
/// equality, written by hand, that leaves a member out, also where it compares the view.
#[test]
fn records_that_differ_in_one_member_are_unequal() {
    let (form, empty) = (read_world().carry(), Record::default().carry());
    let read = |form: &serde_json::Value| Record::carried(form.to_string().as_bytes());
    let world = read(&form).expect("the form reads");
    let mut more = form.clone();
    more["record"]["more"] = 1.into();
    let refusal = read(&more).expect_err("a refusal");
    let (_, listed) = refusal.split_once("expected one of").expect("the members");
    let listed: BTreeSet<&str> = listed.split('`').skip(1).step_by(2).collect();
    let members = form["record"].as_object().expect("the members by name");
    assert_eq!(
        members.keys().map(String::as_str).collect::<BTreeSet<_>>(),
        listed
    );
    for (member, value) in members {
        let other = &empty["record"][member];
        assert_ne!(value, other, "the world holds nothing under {member}");
        let mut changed = form.clone();
        changed["record"][member] = other.clone();
        let changed = read(&changed).expect("the form reads");
        assert_ne!(changed, world, "{member}");
    }
}

/// Point 13 at a leaving lead, the course of the README's part on a retirement: `lin`, leaving,
/// has its duty taken by a move that landed at `ada` under version 3, whose install runs, so the
/// unsettled move keeps the lead. The duty's own deadline then hands it to `bo` under version 4,
/// whose install runs as well: the move settles there, and the lead retires with neither install
/// returned. Rejects a text that has each retirement wait for the installs, and a change of the
/// clause that no case would show.
#[test]
fn a_handoff_ahead_of_the_moves_install_lets_the_leaving_lead_retire() {
    let (_, served) = served();
    let closed = told("a-1", 1, 2, Some("ada"), None);
    let events = vec![tell(&free("x-1", 2, 2, "lin")), tell(&closed)];
    let leaving = record::task(served, events, at(3));
    let landed = record::task(leaving, vec![tell(&moving("x-1", 3, 3, "ada"))], at(4));
    let by_hand = [("ada", "serving"), ("1", "leaving")];
    assert_eq!(leads(&landed), states(&by_hand));
    assert_eq!(moves(&landed).len(), 1);
    let handed = record::task(landed, vec![tell(&moving("x-1", 4, 4, "bo"))], at(5));
    let by_hand = [("ada", "serving"), ("bo", "serving"), ("1", "retired")];
    assert_eq!(leads(&handed), states(&by_hand));
    assert_eq!(record::open(&handed), [closing(), lay(1, true)]);
}

/// Issue #111, a tell whose state and work state disagree, which a duty's workflow of another build
/// could send: it is passed over. `lin`, leaving, has its last duty taken by a move that landed at
/// `ada` under version 3, whose install runs, so that move alone holds the lead. A later tell of the
/// duty in an open state with no work state, the member missing or `null`, or in the state `closed`
/// with one, leaves the duty's summary, its move and the lead as they stood, and no retirement is
/// laid. Rejects a tell read as a close by its missing work state alone, which forgets the move and
/// retires the lead ahead of the install, a check of one of the two members alone, and a check
/// that passes over a closing duty's own tell.
#[test]
fn a_tell_whose_state_and_work_state_disagree_changes_nothing() {
    let (_, served) = served();
    let closed = told("a-1", 1, 2, Some("ada"), None);
    let events = vec![tell(&free("x-1", 2, 2, "lin")), tell(&closed)];
    let leaving = record::task(served, events, at(3));
    let install = moving("x-1", 3, 3, "ada");
    let events = vec![tell(&install), moved("x-1", 2, Ended::Taken)];
    let landed = record::task(leaving, events, at(4));
    let active = told("a-2", 1, 1, Some("ada"), Some(WorkState::Active));
    let stands = |record: &Record, told: &str| {
        assert_eq!(record::open(record), [closing()], "{told}");
        let by_hand = [("ada", "serving"), ("1", "leaving")];
        assert_eq!(leads(record), states(&by_hand), "{told}");
        let by_hand = [("x-1".to_owned(), "accepted".to_owned())];
        assert_eq!(moves(record), by_hand, "{told}");
        let by_hand = [active.clone(), install.clone()];
        assert_eq!(duties(record), by_hand, "{told}");
    };
    stands(&landed, "the move landed");

    let null = serde_json::Value::Null;
    for (state, work_state) in [
        ("moving", None),
        ("moving", Some(null.clone())),
        ("held", Some(null.clone())),
        ("unassigned", Some(null.clone())),
        ("closing", Some(null)),
        ("closed", Some("active".into())),
    ] {
        let told = moving("x-1", 3, 4, "ada");
        let mut told = serde_json::to_value(told).expect("a summary encodes");
        let members = told.as_object_mut().expect("an object");
        members.insert("state".to_owned(), state.into());
        members.remove("work_state");
        members.extend(work_state.map(|word| ("work_state".to_owned(), word)));
        let text = told.to_string();
        let odd = Event::Tell(serde_json::from_value(told).expect("a summary"));
        stands(&record::task(landed.clone(), vec![odd], at(5)), &text);
    }
    // A close's own tell, whose install is an open action, agrees and is taken.
    let close = Summary {
        state: "closing".to_owned(),
        holder: None,
        ..moving("x-1", 4, 4, "ada")
    };
    let closes = record::task(landed, vec![tell(&close)], at(5));
    assert_eq!(duties(&closes), [active, close]);
}

/// Issue #111, the two instructions of a lead against texts written by hand, the files
/// `tests/allocation/ask.md` and `retire.md` of lead 1 of `reports` and `board`, and the same
/// texts for lead 12 of another key. The retirement states a fact of the key and names no command.
/// Rejects an ask whose command names another lead than the ask, and an instruction that leaves
/// its key out.
#[test]
fn the_two_instructions_of_a_lead_state_its_key_and_its_number() {
    let by_hand = [
        (include_str!("allocation/ask.md"), false),
        (include_str!("allocation/retire.md"), true),
    ];
    for (text, retire) in by_hand {
        assert_eq!(lead_instruction("reports", "board", 1, retire), text);
        let other = text.replace('1', "12").replace("reports", "s-3");
        let other = other.replace("board", "r-4");
        assert_eq!(lead_instruction("s-3", "r-4", 12, retire), other);
    }
}

/// The record read back from its carried form equals it, with the same open items and read-out.
fn carried(record: &Record) {
    let carried = record.carry().to_string();
    let back = Record::carried(carried.as_bytes()).expect("the carried form reads");
    assert_eq!(&back, record);
    assert_eq!(record::open(&back), record::open(record));
    assert_eq!(back.read_out(), record.read_out());
}

/// Group 4: the same events of one task read in two orders leave one record. A tell hands `d-1`
/// off `lin`, `lin`'s only duty, and another names `lin` holder of `d-3`: `lin` keeps the moment
/// the record first read it, so `b-4`, which may move off `bo`, goes to the same lead, and the
/// read-out lists the leads in joining order: `bo` and `lin`, first read at 1 second, by name,
/// then `ada`, first read at 2. Rejects a
/// lead the factory named taken off and entered again between two tells of one task, and leads
/// listed by name ahead of the moment the record first read each.
#[test]
fn the_tells_of_one_task_name_one_record_in_either_order() {
    let active = Some(WorkState::Active);
    let held = |request: &str, version, holder| told(request, version, 1, Some(holder), active);
    let limits = file(&[("reports", "board", 9, 3, 0)]);
    let mut first = vec![change(&limits, 0), tell(&held("d-1", 1, "lin"))];
    first.extend(["b-1", "b-2", "b-3"].map(|b| tell(&held(b, 1, "bo"))));
    let base = record::task(Record::default(), first, at(1));
    let base = record::task(base, vec![tell(&held("d-2", 1, "ada"))], at(2));
    let (handed, named) = (tell(&held("d-1", 2, "ada")), tell(&held("d-3", 1, "lin")));
    let b4 = tell(&free("b-4", 1, 1, "bo"));
    let one = record::task(
        base.clone(),
        vec![handed.clone(), named.clone(), b4.clone()],
        at(3),
    );
    let other = record::task(base, vec![named, handed, b4], at(3));
    assert_eq!(one, other);
    let joined = [("bo", "serving"), ("lin", "serving"), ("ada", "serving")];
    assert_eq!(leads(&one), states(&joined));
    assert_eq!(moves(&one), [("b-4".to_owned(), "open".to_owned())]);
    assert_eq!(
        record::open(&one),
        [closing(), move_of("b-4", "bo", "lin", 1)]
    );
}

/// Group 4: a holder that a tell of a task names stands as a lead ahead of an answer of the same
/// task in its name, whatever their order in the task's list, so the answer is refused. Rejects a
/// task that judges its answers ahead of its tells, or reads the record once for the whole task.
#[test]
fn a_tell_s_holder_stands_ahead_of_an_answer_of_its_task() {
    let noor = Summary {
        responsibility: "ledger".to_owned(),
        ..told("n-1", 1, 1, Some("noor"), Some(WorkState::Active))
    };
    let record = record::task(two_asked(), vec![answer(1, "noor"), tell(&noor)], at(2));
    assert_eq!(answers(&record), verdicts(&[(1, "noor", "refused")]));
}

/// At `closes_by`, `lin`'s sole duty expires before `transition` judges the answer.
#[test]
fn an_answer_at_a_closes_by_reads_alike_through_transition_and_a_task() {
    let lin = Summary {
        responsibility: "ledger".to_owned(),
        ..told("l-1", 1, 1, Some("lin"), Some(WorkState::Active))
    };
    let named = record::task(two_asked(), vec![tell(&lin)], at(2));
    let one = record::transition(named.clone(), &answer(1, "lin"), at(CLOSES));
    assert_eq!(answers(&one), verdicts(&[(1, "lin", "counted")]));
    let in_task = record::task(named.clone(), vec![answer(1, "lin")], at(CLOSES));
    assert_eq!(answers(&in_task), answers(&one));
    assert_eq!(
        one,
        record::settle(named, vec![answer(1, "lin")], at(CLOSES))
    );
}

/// Group 4: a key whose open duties name no holder holds no lead, and its `actual` entry leaves
/// the leads out. Rejects a count of leads written as four zeros.
#[test]
fn a_key_with_no_lead_leaves_its_leads_out() {
    let unassigned = told("u-1", 1, 1, None, Some(WorkState::Queued));
    let record = record::task(Record::default(), vec![tell(&unassigned)], at(1));
    assert!(read_out(&record)["actual"][0]["leads"].is_null());
    assert_eq!(read_out(&record)["actual"][0]["holders"][0]["queued"], 1);
}

/// Group 4, point 27: a lead the factory named stands while a move of its key names it as its
/// target. `lin`'s own duty closes while `x-1` moves toward it, and `ada`'s new duty `z-1` goes to
/// `lin`'s one place; no lead is asked for. Rejects a lead taken off the record under a move
/// toward it, behind which an ask and a retirement follow with no outside event.
#[test]
fn a_lead_the_factory_named_stands_while_a_move_names_it() {
    let limits = file(&[("reports", "board", 3, 2, 0)]);
    let active = Some(WorkState::Active);
    let mut events = vec![
        change(&limits, 0),
        tell(&told("l-1", 1, 1, Some("lin"), active)),
    ];
    events.extend(["a-1", "a-2"].map(|a| tell(&told(a, 1, 1, Some("ada"), active))));
    events.push(tell(&free("x-1", 1, 1, "ada")));
    let moving = record::task(Record::default(), events, at(1));
    assert_eq!(
        record::open(&moving),
        [closing(), move_of("x-1", "ada", "lin", 1)]
    );
    let closed = tell(&told("l-1", 1, 2, Some("lin"), None));
    let events = vec![closed, tell(&free("z-1", 1, 1, "ada"))];
    let after = record::task(moving, events, at(2));
    assert_eq!(
        leads(&after),
        states(&[("ada", "serving"), ("lin", "serving")])
    );
    let both = [
        closing(),
        move_of("x-1", "ada", "lin", 1),
        move_of("z-1", "ada", "lin", 1),
    ];
    assert_eq!(record::open(&after), both);
}

/// Group 4, point 28: toward a lowered `leads_at_most` a lead the factory named counts only
/// where it holds an open duty that no unsettled move takes off it. `bo` holds `b-1` and takes
/// `z-1` off `ada`; when `b-1` closes, `bo` stands by the move toward it alone, and a change
/// that lowers the bound from 3 to 2 marks no lead: `ada` and lead 1 count, and lead 1 serves
/// on. Rejects a lead that stands by a move alone counted toward the bound, under which the
/// asked lead leaves with no span.
#[test]
fn a_lead_that_stands_by_a_move_alone_counts_nothing_toward_a_lowered_bound() {
    let limits = |leads| file(&[("reports", "board", leads, 2, 600)]);
    let active = Some(WorkState::Active);
    let mut events = vec![change(&limits(3), 0), tell(&free("x-1", 1, 1, "ada"))];
    events.extend(["a-1", "a-2"].map(|a| tell(&told(a, 1, 1, Some("ada"), active))));
    let asked = record::task(Record::default(), events, at(1));
    let served = record::task(asked, vec![laid(1, false), answer(1, "lin")], at(2));
    let events = vec![
        tell(&told("x-1", 2, 2, Some("lin"), active)),
        tell(&told("b-1", 1, 1, Some("bo"), active)),
    ];
    let three = record::task(served, events, at(3));
    let toward = record::task(three, vec![tell(&free("z-1", 1, 1, "ada"))], at(4));
    assert_eq!(
        record::open(&toward),
        [closing(), move_of("z-1", "ada", "bo", 1)]
    );
    let closed = told("b-1", 1, 2, Some("bo"), None);
    let lowered = record::task(toward, vec![tell(&closed), change(&limits(2), 1)], at(5));
    let all = [("ada", "serving"), ("bo", "serving"), ("1", "serving")];
    assert_eq!(leads(&lowered), states(&all));
}

/// Group 4, point 37 of issue #73's comments: spare's fit counts no room at a lead of the factory's
/// whose last duty a move takes off it (`held_at_most` 1, `leads_at_most` 3, a span of 0). `x-1`
/// has landed at lead 1, `lin`, and `y-1` still moves from `ada` to lead 2, `noor`. One task reads
/// `a-1` and `x-1` closed and `z-1` accepted at `noor`: `ada` goes once `y-1` lands, so only
/// `lin`'s one place stands ahead of `noor`'s two duties, spare does not hold, and `z-1` goes to
/// `lin`.
/// The next task reads `y-1` held at `noor`: no lead is asked for and none retires (P9). Rejects
/// `lin` retired on the place at `ada`, behind which `noor`'s second duty asks for lead 3.
#[test]
fn a_place_that_goes_with_the_factory_s_lead_lets_no_lead_retire_for_spare() {
    let limits = file(&[("reports", "board", 3, 1, 0)]);
    let duties = ["a-1", "x-1", "y-1"].map(|d| tell(&free(d, 1, 1, "ada")));
    let events = [vec![change(&limits, 0)], duties.to_vec()].concat();
    let asked = record::task(Record::default(), events, at(1));
    let answers = [(1, "lin"), (2, "noor")];
    let answers = answers.map(|(k, name)| [laid(k, false), answer(k, name)]);
    let served = record::task(asked, answers.concat(), at(2));
    let landed = record::task(served, vec![tell(&free("x-1", 2, 2, "lin"))], at(3));
    let y = move_of("y-1", "ada", "noor", 1);
    assert_eq!(record::open(&landed), [closing(), y.clone()]);

    let events = vec![
        tell(&told("a-1", 1, 2, Some("ada"), None)),
        tell(&told("x-1", 2, 3, Some("lin"), None)),
        tell(&free("z-1", 1, 1, "noor")),
    ];
    let accepted = record::task(landed, events, at(4));
    let all = states(&[("ada", "serving"), ("1", "serving"), ("2", "serving")]);
    assert_eq!(leads(&accepted), all);
    assert_eq!(read_out(&accepted)["actual"][0]["waiting"], 0);
    let z = move_of("z-1", "noor", "lin", 1);
    assert_eq!(record::open(&accepted), [closing(), y, z.clone()]);

    let events = vec![tell(&free("y-1", 2, 2, "noor"))];
    let gone = record::task(accepted, events, at(5));
    let both = states(&[("1", "serving"), ("2", "serving")]);
    assert_eq!(leads(&gone), both);
    assert_eq!(record::open(&gone), [closing(), z]);
}

/// Group 4, point 23: as a move's target a lead's room still counts a duty that an unsettled
/// move takes off it, and the ask credits that place. `x-1` moves off `ada` to lead 1, `noor`,
/// and `a-1` closes, so `ada` counts one duty and still holds two; of `lin`'s two duties above
/// its bound, `l-3` goes to `noor`'s one place and `l-4` waits, with no transfer to `ada` and no
/// ask inside the bound of 4. Rejects a duty sent into a place that a move has not yet freed,
/// and an ask for a lead beside that place.
#[test]
fn a_place_that_a_move_frees_takes_no_duty_until_the_move_settles() {
    let limits = file(&[("reports", "board", 4, 2, 600)]);
    let active = Some(WorkState::Active);
    let held = |request: &str, holder| tell(&told(request, 1, 1, Some(holder), active));
    let mut events = vec![change(&limits, 0), tell(&free("x-1", 1, 1, "ada"))];
    events.extend(["a-1", "a-2"].map(|a| held(a, "ada")));
    events.extend(["l-1", "l-2"].map(|l| held(l, "lin")));
    let asked = record::task(Record::default(), events, at(1));
    let served = record::task(asked, vec![laid(1, false), answer(1, "noor")], at(2));
    let off = move_of("x-1", "ada", "noor", 1);
    assert_eq!(record::open(&served), [closing(), off.clone()]);
    let events = vec![
        tell(&told("a-1", 1, 2, Some("ada"), None)),
        tell(&free("l-3", 1, 1, "lin")),
        tell(&free("l-4", 1, 1, "lin")),
    ];
    let waits = record::task(served, events, at(3));
    let placed = move_of("l-3", "lin", "noor", 1);
    assert_eq!(record::open(&waits), [closing(), off, placed]);
    assert_eq!(read_out(&waits)["actual"][0]["waiting"], 1);
}

/// Group 4, point 8: a lead asked for one key answers under a name on no lead; then a duty of
/// another key names that name as its holder. Behind its own key's last duty the lead leaves but
/// does not retire while the other key's duty names it, nor while an unsettled move of the other
/// key alone names it, as its target or as its source; and an answer under a name that a lead of
/// the other key stands under counts for nothing. Rejects the other keys' names, their duties'
/// or their moves', left out of the gate, a key left unruled where another key lets its lead's name
/// go, and an answer's name judged against its own key alone.
#[test]
fn a_lead_retires_by_the_names_of_every_key() {
    let (_, served) = served();
    let x = told("x-1", 2, 2, Some("lin"), Some(WorkState::Active));
    let other = Summary {
        responsibility: "ledger".to_owned(),
        ..told("g-1", 1, 1, Some("lin"), Some(WorkState::Active))
    };
    let named = record::task(served.clone(), vec![tell(&x), tell(&other)], at(3));
    let closed = told("x-1", 2, 3, Some("lin"), None);
    let left = record::task(named, vec![tell(&closed)], at(4));
    let leaving = states(&[("ada", "serving"), ("1", "leaving"), ("lin", "serving")]);
    assert_eq!(leads(&left), leaving);
    assert_eq!(record::open(&left), [closing()]);

    // A task with no event changes nothing. Then `g-1` closes, at a task that brings `board` no
    // event, and lead 1 retires there; so it does in a record read back from its carried form ahead
    // of both tasks.
    let form = left.carry().to_string();
    let back = Record::carried(form.as_bytes()).expect("the carried form reads");
    let gone = Summary {
        responsibility: "ledger".to_owned(),
        ..told("g-1", 1, 2, Some("lin"), None)
    };
    for record in [left.clone(), back] {
        let rested = record::task(record, vec![], at(5));
        assert_eq!(rested, left);
        let retired = record::task(rested, vec![tell(&gone)], at(6));
        let expected = states(&[("ada", "serving"), ("1", "retired")]);
        assert_eq!(leads(&retired), expected);
        assert_eq!(record::open(&retired), [closing(), lay(1, true)]);
    }

    // `ledger` gains limits; `noor`'s third duty there moves toward `lin`, which holds `g-1`.
    // When `g-1` and `x-1` close, the move alone names `lin`.
    let two = file(&[
        ("reports", "board", 3, 2, 0),
        ("reports", "ledger", 3, 2, 0),
    ]);
    let ledger = |summary: Summary| Summary {
        responsibility: "ledger".to_owned(),
        ..summary
    };
    let active = Some(WorkState::Active);
    let mut events = vec![change(&two, 1), tell(&x), tell(&other)];
    events.extend(["n-1", "n-2"].map(|n| tell(&ledger(told(n, 1, 1, Some("noor"), active)))));
    events.push(tell(&ledger(free("n-3", 1, 1, "noor"))));
    let toward_lin = record::task(served.clone(), events, at(3));
    let toward = move_of("n-3", "noor", "lin", 1);
    assert_eq!(record::open(&toward_lin), [closing(), toward.clone()]);
    let closes = vec![
        tell(&closed),
        tell(&ledger(told("g-1", 1, 2, Some("lin"), None))),
    ];
    let left = record::task(toward_lin, closes, at(4));
    let held = [
        ("ada", "serving"),
        ("1", "leaving"),
        ("lin", "serving"),
        ("noor", "serving"),
    ];
    assert_eq!(leads(&left), states(&held));
    assert_eq!(record::open(&left), [closing(), toward]);
    // Behind a task with no event the move settles by `n-3`'s close, and lead 1 retires there.
    let settles = tell(&ledger(told("n-3", 1, 2, Some("noor"), None)));
    let rested = record::task(left, vec![], at(5));
    let retired = record::task(rested, vec![settles], at(6));
    let held = [("ada", "serving"), ("1", "retired"), ("noor", "serving")];
    assert_eq!(leads(&retired), states(&held));

    // The other way round: `g-3` moves off `lin` to `noor`. When `x-1`, `g-1` and `g-2` close and
    // `g-3` reads moving under `noor`, that move's source alone names `lin`.
    let mut events = vec![change(&two, 1), tell(&x)];
    events.extend(["g-1", "g-2"].map(|g| tell(&ledger(told(g, 1, 1, Some("lin"), active)))));
    events.push(tell(&ledger(free("g-3", 1, 1, "lin"))));
    events.push(tell(&ledger(told("n-1", 1, 1, Some("noor"), active))));
    let moved = record::task(served, events, at(3));
    let off = move_of("g-3", "lin", "noor", 1);
    assert_eq!(record::open(&moved), [closing(), off.clone()]);
    let mut closes = vec![tell(&closed), tell(&ledger(moving("g-3", 2, 2, "noor")))];
    closes.extend(["g-1", "g-2"].map(|g| tell(&ledger(told(g, 1, 2, Some("lin"), None)))));
    let left = record::task(moved, closes, at(4));
    let held = [("ada", "serving"), ("1", "leaving"), ("noor", "serving")];
    assert_eq!(leads(&left), states(&held));
    assert_eq!(record::open(&left), [closing(), off]);

    let asked = two_asked();
    let noor = Summary {
        responsibility: "ledger".to_owned(),
        ..told("g-1", 1, 1, Some("noor"), Some(WorkState::Active))
    };
    let named = record::task(asked, vec![tell(&noor)], at(2));
    let refused = record::task(named, vec![answer(1, "noor")], at(3));
    assert_eq!(answers(&refused), verdicts(&[(1, "noor", "refused")]));
}

/// Group 4, point 18 and G2: a key that lost its entry, its last open duty and its leads leaves
/// nothing on the record. A record that held `board` under limits with a duty of `ada`, and then
/// read a change without the key and the duty's close, equals one whose limits never named the
/// key and that read no duty. Rejects a kept `leads_at_most` that outlives the key's last duty
/// and lead, and a kept evaluation of a key that is evaluated no more.
#[test]
fn a_key_that_lost_its_entry_its_duties_and_its_leads_leaves_nothing() {
    let ledger = ("reports", "ledger", 2, 1, 0);
    let (both, one) = (
        file(&[("reports", "board", 3, 2, 0), ledger]),
        file(&[ledger]),
    );
    let bare = record::task(Record::default(), vec![change(&one, 0)], at(1));
    let bare = record::task(bare, vec![change(&one, 1)], at(3));
    let open = told("a-1", 1, 1, Some("ada"), Some(WorkState::Active));
    let closed = told("a-1", 1, 2, Some("ada"), None);
    let full = record::task(
        Record::default(),
        vec![change(&both, 0), tell(&open)],
        at(1),
    );
    let full = record::task(full, vec![change(&one, 1), tell(&closed)], at(3));
    assert_eq!(full, bare);
}

/// Group 4, D6: an ask whose laying's attempts are spent stays `asked` and counts in the budget:
/// its laying is named no more, no instruction of it stands, and no further lead is asked for
/// where a third duty waits and the two asked leads' room is one short of it, the three leads
/// standing at `leads_at_most`. Rejects a spent ask dropped, laid again or asked for again, and a
/// budget over the serving leads alone.
#[test]
fn a_spent_ask_stays_asked() {
    let spent = Event::Laid {
        lead: 1,
        retire: false,
        ok: false,
    };
    let record = record::task(two_asked(), vec![spent], at(2));
    let record = record::task(record, vec![tell(&free("z-1", 1, 1, "ada"))], at(3));
    assert_eq!(record::open(&record), [closing(), lay(2, false)]);
    let asked = states(&[("ada", "serving"), ("1", "asked"), ("2", "asked")]);
    assert_eq!(leads(&record), asked);
    assert!(read_out(&record)["instructions"].is_null());
}

/// The limits of `board` with `held_at_most` 2, a span of 60 seconds and `ask_seconds`.
fn asks_in(ask_seconds: u64) -> String {
    let text = file(&[("reports", "board", 5, 2, 60)]);
    text.replace("3600", &ask_seconds.to_string())
}

/// Issue #143's group 4, "5 times demand" with the fourth ask never answered. `ada` takes ten duties
/// that may move, and four leads are asked for at 1 second under 5. The task at 2 seconds reads the
/// ends of their layings; leads 1 to 3 answer and take two each, and lead 4 does not, its ask laid or
/// its laying's attempts spent: `ada` holds four and two wait.
fn unanswered(laid_4: bool) -> Record {
    let duties: Vec<String> = (1..=10).map(|n| format!("c-{n:02}")).collect();
    let mut events = vec![change(&asks_in(60), 0)];
    events.extend(duties.iter().map(|d| tell(&free(d, 1, 1, "ada"))));
    let asked = record::task(Record::default(), events, at(1));
    let names = ["nia", "noor", "pim"];
    let served = (1..).zip(names).map(|(lead, name)| answer(lead, name));
    let mut events: Vec<Event> = served
        .chain((1..=3).map(|lead| laid(lead, false)))
        .collect();
    events.push(Event::Laid {
        lead: 4,
        retire: false,
        ok: laid_4,
    });
    let served = record::task(asked, events, at(2));
    let landed = duties[2..8].iter().zip(names.iter().flat_map(|n| [n, n]));
    let landed = landed.map(|(d, name)| tell(&free(d, 2, 2, name)));
    record::task(served, landed.collect(), at(3))
}

/// The leads of [`unanswered`]'s world as the read-out states them, `fourth` behind leads 1 to 3.
fn with_fourth(fourth: &[(&str, &str)]) -> Vec<(String, String)> {
    let served = ["1", "2", "3"].map(|lead| (lead, "serving"));
    states(&[&[("ada", "serving")], &served[..], fourth].concat())
}

/// Issue #143's group 4, task by task. The timer is due 60 seconds behind the end of the ask's laying,
/// ahead of every `closes_by`. Its task, at 62, retires lead 4, asks for no lead, the five having filled
/// the bound, and names the laying of `retire.md`; the one that reads that laying's end takes lead 4 off
/// and asks for lead 5, whose own lapse is the timer's once its ask is laid; and the one that reads lead
/// 5's answer moves `ada`'s two newest duties to it. An answer of lead 4 behind its retirement is its
/// latest refused one and changes nothing else, and behind the end of that laying it changes nothing at
/// all. An answer that the task at 62 reads counts, and no ask lapses there; a change that lowers
/// `ask_seconds` to 30 at 40 seconds lapses the ask in its own task, and one at 20 brings the timer to
/// 32. Rejects an ask that keeps its place for as long as duties wait, a time that counts from the task
/// that asked, a timer due at or behind the task that names it or past the lapse, a lapse ruled ahead
/// of the task's answers, a further lead in the retired one's place or under its number, a late answer
/// that serves, an ask held to the `ask_seconds` that stood when it was ruled, a budget that counts the
/// retired lead until its `retire.md` is laid, a refused answer that keeps its ask from lapsing, in
/// the rule or in the timer, and a timer that names a lapse only while a duty waits.
#[test]
fn an_ask_that_no_one_answers_lapses_and_the_next_one_takes_its_duties() {
    let due = |record: &Record| match record::open(record)[0] {
        Open::Timer { due } => due,
        _ => panic!("no timer stands first"),
    };
    let world = unanswered(true);
    carried(&world);
    assert_eq!(leads(&world), with_fourth(&[("4", "asked")]));
    assert_eq!(read_out(&world)["actual"][0]["waiting"], 2);
    assert_eq!(due(&world), at(62));
    let ahead = record::task(world.clone(), vec![], at(61));
    assert_eq!(ahead, world);

    let lapsed = record::task(world.clone(), vec![], at(62));
    carried(&lapsed);
    assert_eq!(leads(&lapsed), with_fourth(&[("4", "retired")]));
    assert_eq!(read_out(&lapsed)["actual"][0]["waiting"], 2);
    assert_eq!(record::open(&lapsed), [closing(), lay(4, true)]);
    let late = record::transition(lapsed.clone(), &answer(4, "rue"), at(62));
    let refused = [(1, "nia"), (2, "noor"), (3, "pim")].map(|(n, name)| (n, name, "counted"));
    let refused = [&refused[..], &[(4, "rue", "refused")]].concat();
    assert_eq!(answers(&late), verdicts(&refused));
    assert_eq!(leads(&late), leads(&lapsed));
    assert_eq!(record::open(&late), record::open(&lapsed));
    // The next task asks, whatever brings it: here one with no event, `retire.md`'s laying still open.
    let unbidden = record::task(lapsed.clone(), vec![], at(63));
    let fifth = [("4", "retired"), ("5", "asked")];
    assert_eq!(leads(&unbidden), with_fourth(&fifth));
    let layings = [closing(), lay(4, true), lay(5, false)];
    assert_eq!(record::open(&unbidden), layings);

    let next = record::task(lapsed, vec![laid(4, true)], at(63));
    carried(&next);
    assert_eq!(leads(&next), with_fourth(&[("5", "asked")]));
    assert_eq!(record::open(&next), [closing(), lay(5, false)]);
    let later = record::transition(next.clone(), &answer(4, "rue"), at(63));
    assert_eq!(later, next);
    let next = record::task(next, vec![laid(5, false)], at(64));
    assert_eq!(record::open(&next), [Open::Timer { due: at(124) }]);
    let served = record::task(next, vec![answer(5, "rue")], at(65));
    let newest = ["c-09", "c-10"].map(|d| move_of(d, "ada", "rue", 1));
    let open = [&[closing()], &newest[..]].concat();
    assert_eq!(record::open(&served), open);

    let counts = record::task(world.clone(), vec![answer(4, "rue")], at(62));
    assert_eq!(leads(&counts), with_fourth(&[("4", "serving")]));
    assert_eq!(record::open(&counts), open);
    // An answer that D6 refuses is no counted answer: under `nia`'s name, which lead 1 serves under,
    // lead 4 stays asked, the timer stays due at 62, and its task retires lead 4.
    let unheard = record::task(world.clone(), vec![answer(4, "nia")], at(10));
    let refused = [&refused[..3], &[(4, "nia", "refused")]].concat();
    assert_eq!(answers(&unheard), verdicts(&refused));
    assert_eq!(due(&unheard), at(62));
    let unheard = record::task(unheard, vec![], at(62));
    assert_eq!(leads(&unheard), with_fourth(&[("4", "retired")]));
    // The lapse is the timer's also where no duty waits: two of `ada`'s four close at 10 seconds, spare
    // holds from there until 70, and the timer stays due at 62, whose task retires lead 4.
    let closed = ["c-09", "c-10"].map(|d| tell(&told(d, 1, 2, Some("ada"), None)));
    let idle = record::task(world.clone(), closed.to_vec(), at(10));
    assert_eq!(read_out(&idle)["actual"][0]["waiting"], 0);
    assert_eq!(due(&idle), at(62));
    let idle = record::task(idle, vec![], at(62));
    assert_eq!(leads(&idle), with_fourth(&[("4", "retired")]));

    let lowered = |seconds| record::task(world.clone(), vec![change(&asks_in(30), 1)], at(seconds));
    assert_eq!(leads(&lowered(40)), with_fourth(&[("4", "retired")]));
    assert_eq!(leads(&lowered(20)), with_fourth(&[("4", "asked")]));
    assert_eq!(due(&lowered(20)), at(32));
}

/// An ask whose laying ended with its attempts spent has no file, so no time of it began: its lead
/// stays `asked` far past `ask_seconds`, with no timer of its own. The other causes end it: its answer
/// counts, and a bound lowered to 4 retires it. Rejects a lapse counted from the ask, or from the end
/// of a laying that laid nothing.
#[test]
fn a_spent_ask_has_no_time_to_lapse() {
    let spent = unanswered(false);
    assert_eq!(leads(&spent), with_fourth(&[("4", "asked")]));
    assert_eq!(record::open(&spent), [closing()]);
    assert_eq!(record::task(spent.clone(), vec![], at(599)), spent);
    let counts = record::task(spent.clone(), vec![answer(4, "rue")], at(599));
    assert_eq!(leads(&counts), with_fourth(&[("4", "serving")]));
    let four = asks_in(60).replace("\"leads_at_most\": 5", "\"leads_at_most\": 4");
    let lowered = record::task(spent, vec![change(&four, 1)], at(599));
    assert_eq!(leads(&lowered), with_fourth(&[("4", "retired")]));
}

/// Ten duties that may move at `ada`, under 5 leads of 2 duties each and `ask_seconds`: 8 wait, and the
/// task at 1 second asks for the 4 leads that the bound leaves beside `ada`.
fn four_asked(ask_seconds: u64) -> Record {
    let mut events = vec![change(&asks_in(ask_seconds), 0)];
    events.extend((1..=10).map(|n| tell(&free(&format!("c-{n:02}"), 1, 1, "ada"))));
    record::task(Record::default(), events, at(1))
}

/// The directory of the instructions refuses every write for 400 seconds, over which `ask_seconds`, 1,
/// passes 399 times: no laying ends. At every task the record holds `ada` and the 4 leads asked for,
/// each `asked` and none retired, 4 open layings and no more, 8 waiting duties, and a read-out of one
/// size. Rejects an ask that lapses while its file was never laid, whose lead's retirement is one more
/// laying that does not end and frees a place for one more ask, with no bound.
#[test]
fn a_directory_that_refuses_every_write_holds_the_leads_inside_the_bound() {
    let asked = ["1", "2", "3", "4"].map(|lead| (lead, "asked"));
    let asked = states(&[&[("ada", "serving")], &asked[..]].concat());
    let layings = [1, 2, 3, 4].map(|lead| lay(lead, false));
    let open = [&[closing()], &layings[..]].concat();
    let mut record = four_asked(1);
    let size = record.read_out().len();
    for seconds in 2..=400 {
        record = record::task(record, vec![], at(seconds));
        assert_eq!(leads(&record), asked, "at {seconds}");
        assert_eq!(record::open(&record), open, "at {seconds}");
        assert_eq!(read_out(&record)["actual"][0]["waiting"], 8);
        assert_eq!(record.read_out().len(), size, "at {seconds}");
    }
}

/// A laying whose tries fail for 128 seconds and then succeed: the record reads nothing of it until the
/// task at 130, and the lead has its whole 60 seconds from there. Rejects a time that counts from the
/// ask, under which the lead retires at 61, or in the task that reads its file laid.
#[test]
fn a_laying_that_fails_and_then_succeeds_starts_the_time_at_its_success() {
    let fails = record::task(four_asked(60), vec![], at(129));
    assert_eq!(fails, four_asked(60));
    let stands = record::task(fails, vec![laid(1, false)], at(130));
    carried(&stands);
    assert_eq!(record::open(&stands)[0], Open::Timer { due: at(190) });
    assert_eq!(record::task(stands.clone(), vec![], at(189)), stands);
    let lapsed = record::task(stands, vec![], at(190));
    let state = [("ada", "serving"), ("1", "retired"), ("2", "asked")];
    let state = [&state[..], &[("3", "asked"), ("4", "asked")]].concat();
    assert_eq!(leads(&lapsed), states(&state));
}

/// Two unanswered asks of one key, laid 10 seconds apart, in either order of their numbers. The timer
/// is due at the first lapse, also while the other ask is not laid; there that lead alone retires, and
/// the timer is due at the other's. Rejects a lapse that retires every unanswered ask of the key, and a
/// timer that reads the first waiting lead alone.
#[test]
fn each_of_two_unanswered_asks_lapses_at_its_own_time() {
    let limits = file(&[("reports", "board", 3, 1, 0)]).replace("3600", "60");
    let timer = |seconds| Open::Timer { due: at(seconds) };
    for (first, second) in [(1, 2), (2, 1)] {
        let events = vec![change(&limits, 1), laid(first, false)];
        let one = record::task(two_asked(), events, at(2));
        assert_eq!(record::open(&one), [timer(62), lay(second, false)]);
        let both = record::task(one, vec![laid(second, false)], at(12));
        assert_eq!(record::open(&both), [timer(62)]);
        let lapsed = record::task(both, vec![], at(62));
        assert_eq!(record::open(&lapsed), [timer(72), lay(first, true)]);
        let state = |lead| if lead == first { "retired" } else { "asked" };
        let by_hand = [("ada", "serving"), ("1", state(1)), ("2", state(2))];
        assert_eq!(leads(&lapsed), states(&by_hand));
    }
}

/// Two keys whose entries differ in `ask_seconds` alone, 90 for `board` and 30 for `ledger`, each with
/// one unanswered ask laid at 2 seconds. The timer is due at 32, where `ledger`'s lead alone retires,
/// and then at 92, where `board`'s does. Rejects a lapse or a timer that reads another entry's
/// `ask_seconds` than the key's own, the file's first entry's among them.
#[test]
fn each_key_s_ask_lapses_by_its_own_entry_s_ask_seconds() {
    let limits = file(&[
        ("reports", "board", 3, 1, 0),
        ("reports", "ledger", 3, 1, 0),
    ]);
    let limits = limits.replacen("3600", "90", 1).replacen("3600", "30", 1);
    let ledger = |summary: Summary| Summary {
        responsibility: "ledger".to_owned(),
        ..summary
    };
    let active = Some(WorkState::Active);
    let events = vec![
        change(&limits, 0),
        tell(&told("a-1", 1, 1, Some("ada"), active)),
        tell(&free("x-1", 1, 1, "ada")),
        tell(&ledger(told("n-1", 1, 1, Some("noor"), active))),
        tell(&ledger(free("y-1", 1, 1, "noor"))),
    ];
    let asked = record::task(Record::default(), events, at(1));
    let of = |key: &str| numbers(&asked).into_iter().find(|(k, _)| k == key);
    let (board, ledger) = (of("board").unwrap().1, of("ledger").unwrap().1);
    let state = |record: &Record, lead: u64| {
        let found = leads(record).into_iter().find(|l| l.0 == lead.to_string());
        found.map(|(_, state)| state)
    };
    let both = vec![laid(board, false), laid(ledger, false)];
    let both = record::task(asked, both, at(2));
    assert_eq!(record::open(&both), [Open::Timer { due: at(32) }]);
    let first = record::task(both, vec![], at(32));
    assert_eq!(state(&first, ledger).as_deref(), Some("retired"));
    assert_eq!(state(&first, board).as_deref(), Some("asked"));
    assert_eq!(record::open(&first)[0], Open::Timer { due: at(92) });
    let second = record::task(first, vec![], at(92));
    assert_eq!(state(&second, board).as_deref(), Some("retired"));
}

/// Group 4: an end of a laying that the record does not wait for changes nothing and fails no
/// task: of a number no lead holds, of the retire instruction of a lead that is not retired, and
/// a second end of an ask's laying that stands. Rejects a lead taken off the record ahead of its
/// retirement, a standing ask turned spent or laid at another moment, and a task that fails.
#[test]
fn an_end_of_a_laying_that_the_record_does_not_wait_for_changes_nothing() {
    let asked = two_asked();
    for end in [laid(3, false), laid(3, true), laid(1, true)] {
        assert_eq!(record::transition(asked.clone(), &end, at(2)), asked);
    }
    let stands = record::transition(asked, &laid(1, false), at(2));
    let spent = Event::Laid {
        lead: 1,
        retire: false,
        ok: false,
    };
    for end in [laid(1, false), spent] {
        assert_eq!(record::transition(stands.clone(), &end, at(3)), stands);
    }
}

/// Each asked lead of the read-out: its key's responsibility and its number.
fn numbers(record: &Record) -> Vec<(String, u64)> {
    let read = read_out(record);
    let leads = read["leads"].as_array().cloned().unwrap_or_default();
    let numbered = |l: &serde_json::Value| {
        let responsibility = l["responsibility"].as_str()?.to_owned();
        Some((responsibility, l["number"].as_u64()?))
    };
    leads.iter().filter_map(numbered).collect()
}

/// Group 4, L1: one counter numbers the asked leads of every key. `board` and `ledger` each ask
/// for a lead in one task, which take 1 and 2, one each, and `board` asks for another in the
/// next, which takes 3.
/// Rejects a counter kept by key, under which two keys' leads take one number and an answer or
/// a laying's end names two leads.
#[test]
fn the_leads_of_two_keys_take_their_numbers_from_one_counter() {
    let limits = file(&[
        ("reports", "board", 3, 1, 0),
        ("reports", "ledger", 3, 1, 0),
    ]);
    let ledger = |summary: Summary| Summary {
        responsibility: "ledger".to_owned(),
        ..summary
    };
    let active = Some(WorkState::Active);
    let events = vec![
        change(&limits, 0),
        tell(&told("a-1", 1, 1, Some("ada"), active)),
        tell(&free("x-1", 1, 1, "ada")),
        tell(&ledger(told("n-1", 1, 1, Some("noor"), active))),
        tell(&ledger(free("y-1", 1, 1, "noor"))),
    ];
    let asked = record::task(Record::default(), events, at(1));
    let mut two: Vec<u64> = numbers(&asked).into_iter().map(|(_, n)| n).collect();
    two.sort_unstable();
    assert_eq!(two, [1, 2]);
    let more = record::task(asked, vec![tell(&free("z-1", 1, 1, "ada"))], at(2));
    let three = numbers(&more);
    assert_eq!(three.len(), 3, "{three:?}");
    assert!(three.contains(&("board".to_owned(), 3)), "{three:?}");
    assert_eq!(numbers(&more), three);
}

/// Group 4, D6: a lead the factory named stands by the open duties of its own key. When `lin`'s
/// one duty of `board` closes, `lin` leaves that key, though a duty of `ledger` still names it:
/// the read-out holds the one lead and the one key. Rejects a lead kept in a key by another key's
/// duty, a count of leads that no duty's record holds.
#[test]
fn a_lead_the_factory_named_leaves_its_key_with_its_last_duty_there() {
    let active = Some(WorkState::Active);
    let ledger = Summary {
        responsibility: "ledger".to_owned(),
        ..told("g-1", 1, 1, Some("lin"), active)
    };
    let events = vec![tell(&told("l-1", 1, 1, Some("lin"), active)), tell(&ledger)];
    let both = record::task(Record::default(), events, at(1));
    let closed = told("l-1", 1, 2, Some("lin"), None);
    let left = record::task(both, vec![tell(&closed)], at(2));
    let read = read_out(&left);
    let keys = |field: &str| -> Vec<String> {
        let entries = read[field].as_array().cloned().unwrap_or_default();
        let responsibility =
            |e: &serde_json::Value| e["responsibility"].as_str().map(str::to_owned);
        entries.iter().filter_map(responsibility).collect()
    };
    assert_eq!(keys("leads"), ["ledger"]);
    assert_eq!(keys("actual"), ["ledger"]);
}

/// Group 4, a key at rest: a key whose duties have closed stands on the record as one that held
/// none. Under limits of one lead with one duty, `ada` holds two duties that may move, so one
/// waits. Both close in one task, and the record behind it equals the one that took the same
/// change and read two tasks with no event at the same moments. Rejects a key passed over because
/// it holds no duty and no lead, while the record keeps a count of duties that no longer stand.
#[test]
fn a_key_whose_duties_closed_rests_as_one_that_held_none() {
    let limits = file(&[("reports", "board", 1, 1, 600)]);
    let limited = record::task(Record::default(), vec![change(&limits, 0)], at(1));
    let (one, two) = (free("a-1", 1, 1, "ada"), free("a-2", 1, 1, "ada"));
    let held = record::task(limited.clone(), vec![tell(&one), tell(&two)], at(2));
    assert_eq!(read_out(&held)["actual"][0]["waiting"], 1);
    let closes = ["a-1", "a-2"].map(|duty| tell(&told(duty, 1, 2, Some("ada"), None)));
    let closed = record::task(held, closes.to_vec(), at(3));
    let never = record::task(record::task(limited, vec![], at(2)), vec![], at(3));
    assert_eq!(closed, never);
}
