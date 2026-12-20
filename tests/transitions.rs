//! The two functions of the update's record, walked with no stack, and the events of one task.
//!
//! Group 1, the walk: from an accepted request it delivers, at every record it reaches and at
//! every moment an engine can deliver it, each event that what the record keeps open lets reach
//! the update: an answer in the owner's, the successor's or a stranger's name, either end of each
//! open activity, and each open timer at or behind its due moment. Beside each record it keeps
//! [`Rules`], what the first increment's rules make of the events so far, read from the events
//! alone and never from the two functions, and it holds the rules behind every delivery. Each
//! other event leaves the record equal. Rejects a transition that takes any answer, one that
//! sets the request's deadline again at the handoff, and a function of what is open with no
//! deadline over the verification.
//!
//! Group 2, one task's events: the owner's answer in the task of the duty's timer counts for
//! nothing, and a stage's end in the task of the request's timer fails that stage. Rejects an
//! answer taken ahead of a due handoff and an end counted in the deadline's task.

use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use factory_runtime::update::record::{self, Deadline, Ended, Event, Open, Record};
use factory_runtime::update::{Request, RequestFile, Stage};

const OWNER: &str = "ada";
const SUCCESSOR: &str = "lin";
/// A name that is neither the owner's nor the successor's.
const STRANGER: &str = "noor";
/// The request's deadlines, in seconds from its acceptance.
const DUTY_SECONDS: u64 = 20;
const DEADLINE_SECONDS: u64 = 120;

/// The moment `seconds` behind the walk's acceptance.
fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_000_000 + seconds)
}

/// The moments an event can reach the update at: the acceptance and the two due moments. Every
/// rule turns on which of the three a moment has reached.
fn moments() -> [SystemTime; 3] {
    [at(0), at(DUTY_SECONDS), at(DEADLINE_SECONDS)]
}

/// The evidence a passed verification returns, and the one a failed last attempt reports.
fn evidence(name: &str) -> PathBuf {
    PathBuf::from(format!("/updates/runs/walk-1/verify/{name}/evidence.md"))
}

/// The walk's request, read by the one reader from a made-up file.
fn request() -> Request {
    let text = format!(
        r#"{{"version": 0, "id": "walk-1", "target": "dashboard", "change": "Add a row",
        "owner": "{OWNER}", "successor": "{SUCCESSOR}", "duty_deadline_seconds": {DUTY_SECONDS},
        "deadline_seconds": {DEADLINE_SECONDS}, "result": "result.json"}}"#
    );
    let carried = serde_json::json!({ "path": "/updates/request.json", "text": text });
    let file: RequestFile = serde_json::from_value(carried).expect("the carried form decodes");
    Request::parse(file).expect("the walk's request reads")
}

fn accepted() -> Record {
    Record::accept(request(), at(0))
}

fn answer(name: &str) -> Event {
    Event::Answer(name.to_owned())
}

fn laid(name: &str, ok: bool) -> Event {
    Event::Laid {
        name: name.to_owned(),
        ok,
    }
}

/// Every event of the walk.
fn alphabet() -> Vec<Event> {
    let mut events = vec![answer(OWNER), answer(SUCCESSOR), answer(STRANGER)];
    for name in [OWNER, SUCCESSOR] {
        events.extend([laid(name, true), laid(name, false)]);
    }
    events.extend([
        Event::Applied { ok: true },
        Event::Applied { ok: false },
        Event::Verified(Ok(evidence("passed"))),
        Event::Verified(Err(Some(evidence("failed")))),
        Event::Verified(Err(None)),
        Event::Replied { ok: true },
        Event::Replied { ok: false },
        Event::Due(Deadline::Duty),
        Event::Due(Deadline::Request),
    ]);
    events
}

/// Each event that `record` lets an engine deliver at the walk's moment `now` or behind it, with
/// the moment of its task: an answer at any moment, either end of each open activity, and each
/// open timer at its due moment or behind it.
fn deliveries_of(record: &Record, now: SystemTime) -> Vec<(Event, SystemTime)> {
    let from = |start: SystemTime| moments().into_iter().filter(move |t| *t >= start);
    let open = record::open(record);
    let mut ends = vec![answer(OWNER), answer(SUCCESSOR), answer(STRANGER)];
    let mut delivered = Vec::new();
    for action in &open {
        match action {
            Open::Lay(name) => ends.extend([laid(name, true), laid(name, false)]),
            Open::Apply => ends.extend([true, false].map(|ok| Event::Applied { ok })),
            Open::Verify => ends.extend([
                Event::Verified(Ok(evidence("passed"))),
                Event::Verified(Err(Some(evidence("failed")))),
                Event::Verified(Err(None)),
            ]),
            Open::Reply { .. } => ends.extend([true, false].map(|ok| Event::Replied { ok })),
            Open::Timer { deadline, due } => {
                let event = Event::Due(*deadline);
                delivered.extend(from(now.max(*due)).map(|t| (event.clone(), t)));
            }
            Open::Answer => {}
        }
    }
    for event in ends {
        delivered.extend(from(now).map(|t| (event.clone(), t)));
    }
    delivered
}

/// What the first increment's rules make of the events so far, read from the events alone.
#[derive(Clone, Debug, Default, PartialEq)]
struct Rules {
    /// The duty's timer reached the assignment ahead of a counted answer.
    handed: bool,
    /// The instruction of the present turn stands.
    laid: bool,
    /// The first answer in the holder's name at its task's time.
    counted: Option<String>,
    /// The application passed.
    applied: bool,
    /// The result, once a stage failed, the request's timer fired over a stage, or the
    /// verification ended.
    ended: Option<Ended>,
    /// How often a reply was opened, and whether one ended.
    replies: u8,
    replied: bool,
}

impl Rules {
    /// The stage the rules hold open.
    fn stage(&self) -> Option<Stage> {
        match (&self.ended, &self.counted, self.applied) {
            (Some(_), _, _) => None,
            (None, None, _) => Some(Stage::Assignment),
            (None, Some(_), false) => Some(Stage::Application),
            (None, Some(_), true) => Some(Stage::Verification),
        }
    }

    /// The duty's holder at `t`: the owner ahead of the duty's deadline, the successor from then.
    fn holder(t: SystemTime) -> &'static str {
        if t < at(DUTY_SECONDS) {
            OWNER
        } else {
            SUCCESSOR
        }
    }

    /// Whose instruction is the one to lay: the owner's, and behind the handoff the successor's.
    fn turn(&self) -> &'static str {
        if self.handed {
            SUCCESSOR
        } else {
            OWNER
        }
    }

    /// Whether an answer in `name` at `t` counts.
    fn counts(&self, name: &str, t: SystemTime) -> bool {
        self.stage() == Some(Stage::Assignment) && name == Rules::holder(t)
    }

    /// Reads one event that reached the update in a task at `t`.
    fn read(&mut self, event: &Event, t: SystemTime) {
        let Some(stage) = self.stage() else {
            self.replied |= self.ended.is_some() && matches!(event, Event::Replied { .. });
            return;
        };
        let fail = |evidence| Some(Err((stage, evidence)));
        match event {
            Event::Due(Deadline::Request) => self.ended = fail(None),
            Event::Answer(name) if self.counts(name, t) => self.counted = Some(name.clone()),
            Event::Laid { name, ok } if stage == Stage::Assignment => {
                if name == self.turn() && !self.laid {
                    self.laid = *ok;
                    self.ended = if *ok { None } else { fail(None) };
                }
            }
            Event::Due(Deadline::Duty) if stage == Stage::Assignment && !self.handed => {
                (self.handed, self.laid) = (true, false);
            }
            Event::Applied { ok } if stage == Stage::Application => {
                self.applied = *ok;
                self.ended = if *ok { None } else { fail(None) };
            }
            Event::Verified(ended) if stage == Stage::Verification => {
                self.ended = Some(ended.clone().map_err(|evidence| (stage, evidence)));
            }
            _ => {}
        }
    }
}

/// Whether `event` is the end of `action`.
fn ends(event: &Event, action: &Open) -> bool {
    match (event, action) {
        (Event::Laid { name, .. }, Open::Lay(to)) => name == to,
        (Event::Due(fired), Open::Timer { deadline, .. }) => fired == deadline,
        (Event::Applied { .. }, Open::Apply)
        | (Event::Verified(_), Open::Verify)
        | (Event::Replied { .. }, Open::Reply { .. }) => true,
        _ => false,
    }
}

fn timer(deadline: Deadline) -> Open {
    let seconds = match deadline {
        Deadline::Duty => DUTY_SECONDS,
        Deadline::Request => DEADLINE_SECONDS,
    };
    Open::Timer {
        deadline,
        due: at(seconds),
    }
}

/// A measure that every event that changes a record must raise: the stage, then the handoff,
/// then the laying.
fn rank(record: &Record) -> (u8, bool, bool) {
    let open = record::open(record);
    let phase = match (record.stage(), record.replied()) {
        (Some(Stage::Assignment), _) => 0,
        (Some(Stage::Application), _) => 1,
        (Some(Stage::Verification), _) => 2,
        (None, None) => 3,
        (None, Some(_)) => 4,
    };
    let handed = phase == 0 && !open.contains(&timer(Deadline::Duty));
    let laid = phase == 0 && !open.iter().any(|action| matches!(action, Open::Lay(_)));
    (phase, handed, laid)
}

/// Holds the rules of group 1 over one delivery: `before`, with the rules `was` up to it, took
/// `event` in a task at `t` and gave `after`, with the rules `rules` up to it.
fn hold(
    before: &Record,
    was: &Rules,
    (event, t): (&Event, SystemTime),
    after: &Record,
    rules: &Rules,
) -> Result<(), &'static str> {
    let open = record::open(after);
    let opens = |action: &Open| open.contains(action);
    if let Event::Answer(name) = event {
        if !was.counts(name, t) && after != before {
            return Err("P8: an answer that is not the holder's first changed the record");
        }
    }
    if after.answered_by() != rules.counted.as_deref() {
        return Err("P8: the answer that counted is not the holder's first");
    }
    if *event == Event::Due(Deadline::Duty) && was.stage() == Some(Stage::Assignment) {
        let lay = Open::Lay(SUCCESSOR.to_owned());
        if !was.handed && !(opens(&lay) && !opens(&timer(Deadline::Duty))) {
            return Err("P7: the duty's deadline did not hand the instruction to the successor");
        }
    }
    if after.accepted_at() != at(0) || after.request() != before.request() {
        return Err("P9: an event moved the acceptance or the request");
    }
    for action in &open {
        if let Open::Timer { deadline, .. } = action {
            if *action != timer(*deadline) {
                return Err("P9: an event moved a due moment");
            }
        }
    }
    if after.stage() != rules.stage() || after.stage().is_some() != opens(&timer(Deadline::Request))
    {
        return Err("P9: a stage is open where the request's deadline does not stand over it");
    }
    if before.result().is_some() && after.result() != before.result() {
        return Err("P6: a fixed result changed");
    }
    match after.result() {
        Some(Ok(_)) if !matches!(rules.ended, Some(Ok(_))) => {
            return Err("P6: completed with no passed verification");
        }
        Some(Err((stage, _))) if before.result().is_none() && Some(*stage) != was.stage() => {
            return Err("P6: the result names another stage than the one that was open");
        }
        ended if ended != rules.ended.as_ref() => {
            return Err("P6: the result is not the one the rules fix");
        }
        _ => {}
    }
    let reply = open
        .iter()
        .find(|action| matches!(action, Open::Reply { .. }));
    let replying = rules.ended.is_some() && !rules.replied;
    if rules.replies > 1 || reply.is_some() != replying || open.len() > 1 && replying {
        return Err("P6: no reply alone, or a second one, is open over the fixed result");
    }
    if let Some(Open::Reply { answered_by, ended }) = reply {
        if answered_by.as_deref() != rules.counted.as_deref() || Some(ended) != rules.ended.as_ref()
        {
            return Err("P6: the reply carries another result than the one fixed");
        }
    }
    match rules.stage() {
        Some(Stage::Assignment) => {
            let lay = Open::Lay(rules.turn().to_owned());
            if !opens(&Open::Answer) || opens(&lay) == rules.laid {
                return Err("P7: the turn's answer or instruction is not open");
            }
            if opens(&timer(Deadline::Duty)) == rules.handed {
                return Err("P7: the duty's timer is open exactly while the owner's turn is not");
            }
        }
        Some(Stage::Application) if !opens(&Open::Apply) => {
            return Err("P6: an answer counted and no application is open");
        }
        Some(Stage::Verification) if !opens(&Open::Verify) => {
            return Err("P6: the application passed and no verification is open");
        }
        _ => {}
    }
    if opens(&Open::Apply) && rules.counted.is_none() || opens(&Open::Verify) && !rules.applied {
        return Err("P8: a stage is open with no answer that counted or no passed application");
    }
    if record::open(before)
        .iter()
        .any(|action| ends(event, action))
        && open.iter().any(|action| ends(event, action))
    {
        return Err("the end of an action left the action open");
    }
    if after != before && rank(after) <= rank(before) {
        return Err("an event moved the update backwards");
    }
    Ok(())
}

/// A node of the walk: a record, the moment its last event reached it, and the rules up to it,
/// with the node and the delivery it was first reached by.
type Node = (
    Record,
    SystemTime,
    Rules,
    Option<(usize, Event, SystemTime)>,
);

/// What a walk that held every rule covered.
struct Report {
    nodes: usize,
    deliveries: usize,
    /// The orders of deliveries from the accepted request to a node that takes no further step.
    orders: u128,
    /// Each result the walk fixed.
    results: Vec<Ended>,
}

/// The deliveries from the accepted request to the node `at`, then `last`.
fn trace(nodes: &[Node], mut at: usize, last: String) -> String {
    let mut steps = vec![last];
    while let Some((from, event, t)) = &nodes[at].3 {
        let seconds = t.duration_since(self::at(0)).unwrap_or_default().as_secs();
        steps.push(format!("{event:?} at {seconds} s"));
        at = *from;
    }
    steps.reverse();
    steps.join(", ")
}

/// Walks every order of deliveries from the accepted request and holds the rules at each one.
fn walk() -> Result<Report, String> {
    let mut nodes: Vec<Node> = vec![(accepted(), at(0), Rules::default(), None)];
    let mut onward: Vec<Vec<usize>> = vec![Vec::new()];
    let (mut deliveries, mut next) = (0, 0);
    while next < nodes.len() {
        let (record, now, was, _) = nodes[next].clone();
        let delivered = deliveries_of(&record, now);
        for event in alphabet() {
            let after = record::transition(record.clone(), &event, now);
            if !delivered.iter().any(|(known, _)| *known == event) && after != record {
                let broken = "an event the record does not wait for changed it".to_owned();
                return Err(trace(&nodes, next, format!("{broken}: {event:?}")));
            }
        }
        for (event, t) in delivered {
            deliveries += 1;
            let after = record::transition(record.clone(), &event, t);
            let mut rules = was.clone();
            rules.read(&event, t);
            let replies = |record: &Record| {
                let open = record::open(record);
                open.iter()
                    .any(|action| matches!(action, Open::Reply { .. }))
            };
            rules.replies += u8::from(!replies(&record) && replies(&after));
            if let Err(rule) = hold(&record, &was, (&event, t), &after, &rules) {
                let seconds = t.duration_since(at(0)).unwrap_or_default().as_secs();
                return Err(trace(
                    &nodes,
                    next,
                    format!("{event:?} at {seconds} s: {rule}"),
                ));
            }
            if after == record && rules == was && t == now {
                continue;
            }
            let known = nodes
                .iter()
                .position(|(r, m, s, _)| *r == after && *m == t && *s == rules);
            let to = known.unwrap_or_else(|| {
                nodes.push((after, t, rules, Some((next, event, t))));
                onward.push(Vec::new());
                nodes.len() - 1
            });
            onward[next].push(to);
        }
        next += 1;
    }
    let mut results: Vec<Ended> = Vec::new();
    for (record, ..) in &nodes {
        if let Some(ended) = record.result().filter(|ended| !results.contains(ended)) {
            results.push(ended.clone());
        }
    }
    let mut counted = vec![None; nodes.len()];
    Ok(Report {
        nodes: nodes.len(),
        deliveries,
        orders: orders(&onward, 0, &mut counted),
        results,
    })
}

/// The orders from the node `at` to a node that takes no further step. Every step raises a
/// record's rank, the rules or the moment, so the steps form no cycle.
fn orders(onward: &[Vec<usize>], at: usize, counted: &mut Vec<Option<u128>>) -> u128 {
    if let Some(known) = counted[at] {
        return known;
    }
    let mut total = 0;
    for &next in &onward[at] {
        total += orders(onward, next, counted);
    }
    let total = total.max(1);
    counted[at] = Some(total);
    total
}

/// Group 1: every order of deliveries holds the rules, and the walk reaches each end the rules
/// name, so no rule holds for want of a record that reaches it.
#[test]
fn every_order_of_events_holds_the_rules() {
    let report = walk().unwrap_or_else(|broken| panic!("{broken}"));
    eprintln!(
        "the walk: {} nodes, {} deliveries, {} orders",
        report.nodes, report.deliveries, report.orders
    );
    let mut ends: Vec<Ended> = vec![
        Ok(evidence("passed")),
        Err((Stage::Assignment, None)),
        Err((Stage::Application, None)),
        Err((Stage::Verification, None)),
        Err((Stage::Verification, Some(evidence("failed")))),
    ];
    let mut reached = report.results;
    let key = |ended: &Ended| format!("{ended:?}");
    ends.sort_by_key(key);
    reached.sort_by_key(key);
    assert_eq!(reached, ends);
}

/// Group 2: the owner's answer in the task of the duty's timer counts for nothing, and the
/// successor's in that task counts. Rejects an answer taken ahead of a due handoff.
#[test]
fn the_owners_answer_in_the_task_of_the_duty_timer_counts_for_nothing() {
    let task = |events| record::task(accepted(), events, at(DUTY_SECONDS));
    let owner = task(vec![answer(OWNER), Event::Due(Deadline::Duty)]);
    assert_eq!(owner.answered_by(), None);
    assert_eq!(owner.stage(), Some(Stage::Assignment));
    assert!(record::open(&owner).contains(&Open::Lay(SUCCESSOR.to_owned())));
    let successor = task(vec![Event::Due(Deadline::Duty), answer(SUCCESSOR)]);
    assert_eq!(successor.answered_by(), Some(SUCCESSOR));
    assert!(record::open(&successor).contains(&Open::Apply));
}

/// Group 2: a stage's end, or the holder's answer, in the task of the request's timer fails the
/// stage that was open; an answer comes ahead of the end of its instruction's laying. Rejects an
/// end counted in the deadline's task.
#[test]
fn a_stages_end_in_the_task_of_the_request_timer_fails_that_stage() {
    let due = Event::Due(Deadline::Request);
    let task = |record, end| record::task(record, vec![end, due.clone()], at(DEADLINE_SECONDS));
    let failed = |stage| Some(Err((stage, None)));

    let assigned = task(accepted(), answer(SUCCESSOR));
    assert_eq!(assigned.result().cloned(), failed(Stage::Assignment));
    assert_eq!(assigned.answered_by(), None);
    let applying = record::transition(accepted(), &answer(OWNER), at(0));
    let applied = task(applying.clone(), Event::Applied { ok: true });
    assert_eq!(applied.result().cloned(), failed(Stage::Application));
    let verifying = record::transition(applying, &Event::Applied { ok: true }, at(0));
    let verified = task(verifying, Event::Verified(Ok(evidence("passed"))));
    assert_eq!(verified.result().cloned(), failed(Stage::Verification));

    let answered = record::task(accepted(), vec![laid(OWNER, false), answer(OWNER)], at(0));
    assert_eq!(answered.answered_by(), Some(OWNER));
    assert_eq!(answered.result(), None);
}
