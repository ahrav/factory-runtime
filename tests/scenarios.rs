//! The five scenarios of the specification of scaling (issue #73), walked with no stack as one
//! walk over real duty records under scripted workers and controlled time, against the counts
//! the ticket (issue #105) states and each duty's own record.
//!
//! Each duty is a real record of the duty contract under its own `task`: a scripted worker in the
//! holder's name lays, answers one duty of a key at a time, applies and verifies, and a scripted
//! target admits a write under the version its last install named alone, so a session left
//! running behind a move writes nothing. A move taken is that record's own transfer at the
//! version the move expects, in a task of its own; the duty's tell is read ahead of the move's end
//! for one move and behind it for the next. A scripted adapter lays each instruction, which stands,
//! and answers each ask in the name the walk gives the lead. Each request names `ada` as owner and
//! `bo` as successor, a duty's deadline at 300 seconds and the request's at 900; the limits hold
//! `held_at_most` 2, `spare_seconds` 60 and `ask_seconds` 60, inside which each ask is answered, and
//! a task of the allocation runs every 15 seconds.
//!
//! At every record reached: each duty's own record names one holder, and the read-out's counts
//! equal a tally of the duties' own records, each duty once under the scope, the holder and the
//! word of the latest summary its record told that the allocation read; no target holds two
//! writes of one change; every timer the allocation names is due behind
//! the task's time and no later than the lapse of a laid ask that waits, and none for a span behind an
//! ask. The record read back from its carried form
//! reads out as the one that was never carried, and a task over either, with every later tell and
//! change, gives one record, so a turn of the allocation's history at any task changes nothing.
//! A move taken shows in the duty's own
//! record under the cause `transfer`, at the version above the one the move expected, and a move
//! refused leaves the duty's own record as it stood. At each retirement each duty's own record,
//! read behind the deadlines of the task's time, names the lead neither as holder nor as either
//! end of a move whose install has not returned (P7), and a retirement by spare comes at a task
//! where the walk's own reading of D5, over the summaries the allocation read, has held for a
//! whole span since its run began, and names the lead that spare names there: the key's last asked
//! lead that no summary read and no unsettled move names, or else its last asked lead. At each task
//! where that reading has held for a whole span, the lead it names reads leaving or retired (P8).
//! At each ask every serving lead of the key is full (P2) and
//! the key's leads stay inside `leads_at_most` (P3). No retirement follows an ask, nor an ask a
//! retirement, inside a stretch of a key with no outside event (P9); the scenarios hold it and do
//! not reach a world that breaks it, which the record's cases of point 27 hold. No duty misses
//! its own deadline that the limits allowed to be met: each duty's own record counts an answer by
//! the moment 300 seconds behind its acceptance, but the duties a scenario's script holds past it
//! and, at 10 times the demand, duties among the ten that waited.
//!
//! The walk fails where it counts no ask, no retirement by spare, none by a lowered bound, no
//! refused move, no unknown move, no quiet evaluation, no move over an application that an answer
//! of the move's task opened, or no move behind a spent handoff. Rejects a retirement ahead of a
//! transfer, a retirement on a spare moment, an ask while a lead has room, an ask past the bound,
//! a move taken under another cause than `transfer`, a refused move that changed its duty, a
//! count of the read-out that the duties' own records do not hold, a duty's own deadline missed
//! where the limits allowed it, a lead that spare names and that serves on behind a span that
//! lasted, an empty asked lead kept behind one that a duty still names, and a scenario that ends
//! otherwise than the ticket states.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use factory_runtime::allocation::record::{self as allocation, Ended, Event, Open, Record};
use factory_runtime::update::record::{self as duty, Acted, Read, Reading, Summary, WorkState};
use factory_runtime::update::{parse_rfc3339, Request, RequestFile};
use serde_json::Value;

/// The working values of the ticket: a task every 15 seconds, `spare_seconds` 60, `ask_seconds` 60,
/// `held_at_most` 2, a duty's deadline at 300 seconds and a request's at 900.
const TICK: u64 = 15;
const SPAN: u64 = 60;
const ASK: u64 = 60;
const HELD: u64 = 2;
const DUTY_DEADLINE: u64 = 300;
const DEADLINE: u64 = 900;
/// The lead the requests name, and the names the adapter gives the asked leads, by number.
const FACTORY: &str = "ada";
const SUCCESSOR: &str = "bo";
const NAMES: [&str; 8] = [
    "ash", "birch", "cedar", "dune", "elm", "fern", "gale", "heath",
];
const PATH: &str = "/factory/limits.json";

/// The moment `seconds` behind 2027-01-01T00:00:00Z.
fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_798_761_600 + seconds)
}

/// The seconds behind 2027-01-01T00:00:00Z of `moment`.
fn seconds(moment: SystemTime) -> u64 {
    let since = moment.duration_since(at(0)).expect("a moment of the walk");
    since.as_secs()
}

/// One scenario's script: its scopes, the duties each takes and when, its bound of leads, how
/// long an application runs, and what the script does beside the workers' own steps.
#[derive(Clone, Default)]
struct Script {
    name: &'static str,
    scopes: usize,
    /// Each duty of each scope by its moment of acceptance, in order.
    accepted: Vec<u64>,
    leads_at_most: u64,
    /// How long an application runs at the target.
    work: u64,
    /// The adapter names the first asked lead `bo`, the requests' successor.
    successor_asked: bool,
    /// The first attempt of the move of this duty reaches no duty, and ends unknown.
    unknown: Option<usize>,
    /// The driver starts the move of this duty no sooner than this moment.
    late: Option<(usize, u64)>,
    /// `ada` answers this duty at this moment beside the one it works, and the allocation reads
    /// the tell of that task one task late.
    early: Option<(usize, u64)>,
    /// The allocation reads the tell of a task at a duty's own deadline one task late.
    lag_deadline: bool,
    /// The lead of this number answers its ask at this moment, and not at its laying.
    late_answer: Option<(u64, u64)>,
    /// The lead of this number takes this long over an application.
    slow: Option<(u64, u64)>,
    /// At this moment a change gives `leads_at_most` this value.
    lower: Option<(u64, u64)>,
    /// The walk ends behind this moment.
    until: u64,
}

/// What one scenario counts, which its stated ends and the walk's floors read.
#[derive(Debug, Default)]
struct Counts {
    asked: u64,
    /// The transfers the record ruled, and each duty a move took, once.
    ruled: u64,
    moved: BTreeSet<String>,
    unknown: u64,
    /// Each duty whose move was refused where its own record took a version by its deadline above
    /// the version the move expected.
    refused_by_handoff: Vec<String>,
    refused: u64,
    /// The moves taken over an application that an answer opened, and behind a spent handoff.
    over_application: u64,
    behind_handoff: u64,
    by_spare: u64,
    /// The retirements by spare of a lead ahead of the key's last asked one.
    ahead: u64,
    by_bound: u64,
    /// The retirements of a lead that a move taken had left.
    behind_move: u64,
    /// The leads that stand beside none asked at the last asked lead's retirement.
    alone: Vec<String>,
    /// `waiting` at the first evaluation at which every asked lead serves, with the duties that
    /// may move and no move takes.
    first_served: Option<(u64, Vec<String>)>,
    /// The acceptances inside a run of spare that broke it, and those that left it whole.
    broke: u64,
    whole: u64,
    quiet: u64,
    /// The moves taken on a second attempt or later.
    resent: u64,
}

/// A duty of the walk: its own record, the summary it last told, and its scripted target: the
/// version the target's last install named and the writes it took; and each application the
/// target runs, by its entry's number, with its version and the moment it ends.
struct Duty {
    record: duty::Record,
    told: Option<Summary>,
    installed: u64,
    writes: u32,
    running: Vec<(usize, u64, u64)>,
}

struct Walk {
    script: Script,
    now: u64,
    alloc: Record,
    duties: BTreeMap<String, Duty>,
    /// The events for the allocation, each with the moment of the task that reads it.
    inbox: Vec<(u64, Event)>,
    /// Each open duty's latest summary among the tells the allocation's tasks have read, as the
    /// duty's own record told it.
    read: BTreeMap<String, Summary>,
    /// The moves started whose end the allocation has not read, by request and version.
    flight: BTreeSet<(String, u64)>,
    /// The moves taken whose install has not returned: the duty, the source, the target and the
    /// version the transfer took.
    transit: Vec<(String, String, String, u64)>,
    /// The attempts of each move, by request and expected version.
    attempts: BTreeMap<(String, u64), u64>,
    sent: u64,
    /// The walk's own moment of spare for each key.
    spare: BTreeMap<String, u64>,
    /// The asked leads met retired, by number, and the leads a taken move left.
    retired: BTreeSet<u64>,
    left: BTreeSet<String>,
    /// For each key, whether an ask and a retirement stand since its last outside event.
    stretch: BTreeMap<String, (bool, bool)>,
    /// The asked leads that wait with their asks laid, by number, each with the task that read its
    /// laying's end.
    asks: BTreeMap<u64, u64>,
    counts: Counts,
}

/// The scope of the `k`th campaign, the id of its `n`th duty, and the name of an asked lead.
fn scope(k: usize) -> String {
    format!("campaign-{:02}", k + 1)
}

fn id(k: usize, n: usize) -> String {
    format!("c{:02}-d{:02}", k + 1, n + 1)
}

/// The made-up request of the duty `id` of `scope`, `board`, owned by `ada` and handed at its
/// deadline to `bo`, read by the request's one reader.
fn request(id: &str, scope: &str) -> Request {
    let text = format!(
        r#"{{"version": 0, "id": "{id}", "scope": "{scope}", "responsibility": "board",
        "target": "dashboard", "change": "Add a row", "owner": "{FACTORY}",
        "successor": "{SUCCESSOR}", "duty_deadline_seconds": {DUTY_DEADLINE},
        "deadline_seconds": {DEADLINE}, "result": "result.json"}}"#
    );
    let carried = serde_json::json!({ "path": "/updates/request.json", "text": text });
    let carried: RequestFile = serde_json::from_value(carried).expect("the carried form decodes");
    Request::parse(carried).expect("the request reads")
}

/// The limits' file of `scopes` campaigns, each of `board` with `leads_at_most`, and the
/// ticket's `held_at_most`, `spare_seconds` and `ask_seconds`.
fn limits(scopes: usize, leads_at_most: u64) -> String {
    let entries: Vec<String> = (0..scopes)
        .map(|k| {
            let scope = scope(k);
            format!(
                r#"{{"scope": "{scope}", "responsibility": "board", "leads_at_most": {leads_at_most},
                "held_at_most": {HELD}, "spare_seconds": {SPAN}, "ask_seconds": {ASK}}}"#
            )
        })
        .collect();
    let entries = entries.join(", ");
    format!(r#"{{"version": 0, "instructions": "leads", "limits": [{entries}]}}"#)
}

fn evidence(kind: &str) -> PathBuf {
    PathBuf::from(format!("/updates/runs/{kind}/evidence.md"))
}

/// A reading of the verifier that states the change present or absent.
fn read(found: bool) -> Read {
    let reading = Reading {
        evidence: evidence("verify"),
        revision: Some("r1".to_owned()),
        found: Some(if found { "present" } else { "absent" }.to_owned()),
    };
    if found {
        Read::Passed(reading)
    } else {
        Read::Failed(Some(reading))
    }
}

impl Walk {
    /// The walk of `script`: the limits taken by a change at 0, and the record empty beside it.
    fn new(script: Script) -> Walk {
        let change = Event::Change {
            path: PATH.to_owned(),
            text: limits(script.scopes, script.leads_at_most),
            expect: 0,
        };
        Walk {
            script,
            now: 0,
            alloc: Record::default(),
            duties: BTreeMap::new(),
            inbox: vec![(0, change)],
            read: BTreeMap::new(),
            flight: BTreeSet::new(),
            transit: Vec::new(),
            attempts: BTreeMap::new(),
            sent: 0,
            spare: BTreeMap::new(),
            retired: BTreeSet::new(),
            left: BTreeSet::new(),
            stretch: BTreeMap::new(),
            asks: BTreeMap::new(),
            counts: Counts::default(),
        }
    }

    /// The name the adapter gives the asked lead of `number`: `bo` for the first where the
    /// script says so, and else the walk's own name of the number.
    fn name(&self, number: u64) -> String {
        let place = usize::try_from(number - 1).expect("a number");
        match self.script.successor_asked && number == 1 {
            true => SUCCESSOR.to_owned(),
            false => NAMES[place % NAMES.len()].to_owned(),
        }
    }

    /// Runs the script's tasks every 15 seconds to its end, and returns what it counted.
    fn run(mut self) -> (Counts, Record, BTreeMap<String, Duty>) {
        while self.now <= self.script.until {
            let t = self.now;
            if let Some((when, bound)) = self.script.lower.filter(|&(when, _)| when == t) {
                let expect = self.alloc.allocation_version();
                let text = limits(self.script.scopes, bound);
                let path = PATH.to_owned();
                (self.inbox).push((when, Event::Change { path, text, expect }));
            }
            self.accept(t);
            self.work(t);
            self.drive(t);
            self.allocate(t);
            self.now += TICK;
        }
        (self.counts, self.alloc, self.duties)
    }

    /// Accepts each duty the script takes at `t`.
    fn accept(&mut self, t: u64) {
        for k in 0..self.script.scopes {
            for (n, &when) in self.script.accepted.iter().enumerate() {
                if when != t {
                    continue;
                }
                let id = id(k, n);
                let record = duty::Record::accept(request(&id, &scope(k)), at(t))
                    .expect("the acceptance reads");
                let duty = Duty {
                    record,
                    told: None,
                    installed: 1,
                    writes: 0,
                    running: Vec::new(),
                };
                self.duties.insert(id, duty);
            }
        }
    }

    /// Each open duty's task at `t` with its workers' steps: each laying ends standing, each
    /// install returns at once, each application writes at its end where its version is the one
    /// the target's last install named, each read states what the target holds, each reply is
    /// written, and each lead answers its oldest duty of a key where it works none of that key, as
    /// the records stood at the tick's start.
    fn work(&mut self, t: u64) {
        let mut busy: BTreeSet<(String, String)> = (self.duties.values())
            .filter(|d| d.record.result().is_none())
            .filter_map(|d| {
                let holder = d.record.holder()?;
                let working = d.record.answered_by() == Some(holder);
                working.then(|| (holder.to_owned(), d.record.request().scope().to_owned()))
            })
            .collect();
        let early = self.script.early.map(|(n, when)| (id(0, n), when));
        let ids: Vec<String> = self.duties.keys().cloned().collect();
        let mut waiting: Vec<(SystemTime, String)> = Vec::new();
        let mut events: BTreeMap<String, Vec<duty::Event>> = BTreeMap::new();
        let slow = self
            .script
            .slow
            .map(|(number, work)| (self.name(number), work));
        for id in &ids {
            let d = self.duties.get_mut(id).expect("a duty");
            if d.record.replied().is_some() {
                continue;
            }
            let holder = d.record.holder().map(str::to_owned);
            let work = match (&holder, &slow) {
                (Some(h), Some((slow, work))) if h == slow => *work,
                _ => self.script.work,
            };
            let mine = events.entry(id.clone()).or_default();
            let open = duty::open(&d.record);
            for item in &open {
                match item {
                    duty::Open::Lay { name, version } => mine.push(duty::Event::Laid {
                        name: name.clone(),
                        version: *version,
                        ended: duty::Laying::Laid,
                    }),
                    duty::Open::Install {
                        number, version, ..
                    } => {
                        d.installed = d.installed.max(*version);
                        let ended = Acted::Completed(evidence("install"));
                        mine.push(duty::Event::Installed {
                            number: *number,
                            ended,
                        });
                    }
                    duty::Open::Apply { number, version } => {
                        if !d.running.iter().any(|r| r.0 == *number) {
                            d.running.push((*number, *version, t + work));
                        }
                    }
                    duty::Open::Verify { number, .. } => mine.push(duty::Event::Verified {
                        number: *number,
                        ended: read(d.writes > 0),
                    }),
                    duty::Open::Reply { .. } => mine.push(duty::Event::Replied { ok: true }),
                    duty::Open::Answer => waiting.push((d.record.accepted_at(), id.clone())),
                    duty::Open::Timer { .. } | duty::Open::Resolve => {}
                }
            }
            // A session left running behind a move ends too: the target admits its write under
            // the version of its last install alone.
            let (done, running): (Vec<_>, Vec<_>) = d.running.iter().partition(|r| r.2 <= t);
            d.running = running;
            for (number, version, _) in done {
                d.writes += u32::from(version >= d.installed);
                let named = |item: &duty::Open| matches!(item, duty::Open::Apply { number: n, .. } if *n == number);
                if open.iter().any(named) {
                    let ended = Acted::Completed(evidence("apply"));
                    mine.push(duty::Event::Applied { number, ended });
                }
            }
            assert!(d.writes <= 1, "{id}: a change applied twice at its target");
        }
        waiting.sort();
        for (_, id) in waiting {
            let d = &self.duties[&id];
            let holder = d
                .record
                .holder()
                .expect("an answer awaited from the holder");
            let key = (holder.to_owned(), d.record.request().scope().to_owned());
            let first = early
                .as_ref()
                .is_some_and(|(n, when)| *n == id && *when == t);
            if first || busy.insert(key) {
                let (name, authority) = (Ok(holder.to_owned()), Some(d.record.version()));
                let answer = duty::Event::Answer { name, authority };
                events.entry(id).or_default().push(answer);
            }
        }
        for (id, events) in events {
            let early = early
                .as_ref()
                .is_some_and(|(n, when)| *n == id && *when == t);
            let accepted = seconds(self.duties[&id].record.accepted_at());
            let deadline = self.script.lag_deadline && t == accepted + DUTY_DEADLINE;
            let lag = early || deadline;
            self.step(&id, events, t, if lag { t + TICK } else { t });
        }
    }

    /// The task of `id` at `t` over `events`, and its tell where the task changed its summary,
    /// for the allocation's task at `read`.
    fn step(&mut self, id: &str, events: Vec<duty::Event>, t: u64, read: u64) {
        let d = self.duties.get_mut(id).expect("a duty");
        d.record = duty::task(d.record.clone(), events, at(t));
        let number = d.told.as_ref().map_or(1, |told| told.number + 1);
        let summary = d.record.summary(number);
        let same = |told: &Summary| {
            Summary {
                number,
                ..told.clone()
            } == summary
        };
        if !d.told.as_ref().is_some_and(same) {
            d.told = Some(summary.clone());
            self.inbox.push((read, Event::Tell(summary)));
        }
        let record = &d.record;
        let installed =
            |version: u64| record.version() > version || record.summary(0).state != "moving";
        self.transit
            .retain(|(request, .., version)| request != id || !installed(*version));
    }

    /// The driver and the adapter at `t`, over what the record names open: each laying ends
    /// standing, the ask's answer in the name the walk gives its number, read in this task
    /// unless the script has it late; each move not in flight is sent as its duty's transfer in a
    /// task of its own, or its first attempt reaches no duty where the script says so, and its
    /// end and its duty's tell are read one in this task and the other in the next, in turn.
    fn drive(&mut self, t: u64) {
        for item in allocation::open(&self.alloc) {
            match item {
                Open::Lay { number, retire, .. } => {
                    (self.inbox).push((
                        t,
                        Event::Laid {
                            lead: number,
                            retire,
                            ok: true,
                        },
                    ));
                    if !retire {
                        let when = match self.script.late_answer {
                            Some((late, when)) if late == number => when,
                            _ => t,
                        };
                        let answer = Event::Answer {
                            lead: number,
                            name: self.name(number),
                        };
                        self.inbox.push((when, answer));
                    }
                }
                Open::Move(m) => {
                    let key = (m.request.clone(), m.expect);
                    let late = self
                        .script
                        .late
                        .is_some_and(|(n, when)| id(0, n) == m.request && t < when);
                    if late || !self.flight.insert(key.clone()) {
                        continue;
                    }
                    let attempt = self.attempts.entry(key).or_default();
                    *attempt += 1;
                    let again = *attempt > 1;
                    let ended = |ended| Event::Moved {
                        request: m.request.clone(),
                        expect: m.expect,
                        ended,
                    };
                    let lost = self.script.unknown.map(|n| id(0, n)) == Some(m.request.clone());
                    if lost && *attempt == 1 {
                        self.counts.unknown += 1;
                        self.inbox.push((t, ended(Ended::Unknown)));
                        continue;
                    }
                    let d = &self.duties[&m.request];
                    let record = &d.record;
                    let applying = duty::open(record)
                        .iter()
                        .any(|o| matches!(o, duty::Open::Apply { .. }));
                    let spent = !record.may_move()
                        && record.summary(0).state == "held"
                        && record.answered_by().is_none()
                        && t >= DUTY_DEADLINE + seconds(record.accepted_at());
                    let transfer = duty::Event::Transfer {
                        to: m.to.clone(),
                        expect: m.expect,
                    };
                    let (first, second) = match self.sent % 2 {
                        0 => (t, t + TICK),
                        _ => (t + TICK, t),
                    };
                    self.sent += 1;
                    // The duty's own record ahead of the transfer, behind the deadlines of `t`.
                    let stood = duty::task(record.clone(), vec![], at(t));
                    let stood = (stood.version(), stood.holder().map(str::to_owned));
                    self.step(&m.request, vec![transfer], t, first);
                    let record = &self.duties[&m.request].record;
                    let read: Value = serde_json::from_str(&record.read_out()).expect("JSON");
                    let taken =
                        record.version() == m.expect + 1 && record.holder() == Some(&m.to[..]);
                    if taken {
                        // The duty's own record took the move's version under the cause `transfer`.
                        let took = |v: &&Value| v["version"].as_u64() == Some(m.expect + 1);
                        let cause = list(&read, "versions")
                            .find(took)
                            .map(|v| text(&v["cause"]));
                        let cause = cause.as_deref();
                        assert_eq!(cause, Some("transfer"), "{}: the move's cause", m.request);
                        self.counts.resent += u64::from(again);
                        self.counts.moved.insert(m.request.clone());
                        self.left.insert(m.from.clone());
                        let moving = (
                            m.request.clone(),
                            m.from.clone(),
                            m.to.clone(),
                            m.expect + 1,
                        );
                        self.transit.push(moving);
                        if applying {
                            // The answer of the move's task opened the application, which the
                            // transfer ends unknown; the target's assignment follows the install.
                            let apply = read["actions"].as_array().into_iter().flatten();
                            let unknown = apply
                                .filter(|a| a["kind"] == "apply")
                                .any(|a| a["outcome"] == "unknown");
                            assert!(unknown, "{}: the application left open", m.request);
                            let install = |o: &duty::Open| matches!(o, duty::Open::Install { .. });
                            assert!(
                                duty::open(record).iter().any(install),
                                "{}: no install",
                                m.request
                            );
                            self.counts.over_application += 1;
                        }
                        self.counts.behind_handoff += u64::from(spent);
                    } else {
                        // A refused transfer leaves the duty's own record as it stood.
                        let stands = (record.version(), record.holder().map(str::to_owned));
                        let id = &m.request;
                        assert_eq!(stands, stood, "{id}: a refused transfer changed the duty");
                        let raised = |v: &Value| {
                            v["cause"] == "deadline" && v["version"].as_u64() > Some(m.expect)
                        };
                        if read["versions"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .any(raised)
                        {
                            self.counts.refused_by_handoff.push(m.request.clone());
                        }
                        self.counts.refused += 1;
                    }
                    let end = ended(if taken { Ended::Taken } else { Ended::Refused });
                    self.inbox.push((second, end));
                }
                Open::Timer { .. } => {}
            }
        }
    }

    /// The allocation's task at `t` over the events due, and the checks of every record reached.
    fn allocate(&mut self, t: u64) {
        let (due, later) = std::mem::take(&mut self.inbox)
            .into_iter()
            .partition(|(when, _)| *when <= t);
        self.inbox = later;
        let events: Vec<Event> = due.into_iter().map(|(_, event)| event).collect();
        for event in &events {
            if let Event::Moved {
                request, expect, ..
            } = event
            {
                self.flight.remove(&(request.clone(), *expect));
            }
        }
        // Each open duty's latest summary among the tells read, by its version and then its
        // number: a task's open tells, then its closes; none at or behind its `closes_by`.
        let tells = events.iter().filter_map(|event| match event {
            Event::Tell(summary) => Some(summary),
            _ => None,
        });
        let (open, closed): (Vec<_>, Vec<_>) = tells.partition(|s| s.work_state.is_some());
        for s in open {
            let order = |s: &Summary| (s.authority_version, s.number);
            let held = self.read.get(&s.request);
            if held.is_none_or(|held| order(held) < order(s)) {
                self.read.insert(s.request.clone(), s.clone());
            }
        }
        for s in closed {
            self.read.remove(&s.request);
        }
        self.read.retain(|_, s| s.closes_by > at(t));
        // The record as the task's events leave it, ahead of the rule: the inputs of D5. A task's
        // outside events end each key's stretch of P9: an acceptance, an answer or a deadline
        // that leaves a duty that could move unable to, a close, and a change.
        let outside = self.outside(&events);
        let pre = allocation::settle(self.alloc.clone(), events.clone(), at(t));
        let before = json(&pre);
        // The task over the record as a turn behind the last task carried it.
        let turned = self.alloc.carry().to_string();
        let turned = Record::carried(turned.as_bytes()).expect("the carried form reads");
        assert_eq!(turned.read_out(), self.alloc.read_out());
        let laid = events.iter().filter_map(|event| match event {
            Event::Laid { lead, retire, ok } => (*ok && !retire).then_some((*lead, t)),
            _ => None,
        });
        self.asks.extend(laid);
        let turned = allocation::task(turned, events.clone(), at(t));
        self.alloc = allocation::task(self.alloc.clone(), events, at(t));
        assert_eq!(
            turned, self.alloc,
            "{}: a turn ahead of {t}",
            self.script.name
        );
        let after = json(&self.alloc);
        let summaries: Vec<Summary> = pre.duties().cloned().collect();

        let numbers = |read: &Value| -> BTreeSet<u64> {
            list(read, "leads")
                .filter_map(|l| l["number"].as_u64())
                .collect()
        };
        let asked: Vec<u64> = numbers(&after)
            .difference(&numbers(&before))
            .copied()
            .collect();
        let moves = |read: &Value| -> BTreeSet<(String, u64)> {
            let moves = list(read, "open").filter(|o| o["kind"] == "move");
            moves
                .map(|o| {
                    (
                        o["request"].as_str().expect("an id").to_owned(),
                        o["expect"].as_u64().expect("a version"),
                    )
                })
                .collect()
        };
        let ruled = moves(&after).difference(&moves(&before)).count() as u64;
        let retiring: Vec<(u64, String, String)> = list(&after, "leads")
            .filter(|l| l["state"] == "retired")
            .filter_map(|l| Some((l["number"].as_u64()?, text(&l["name"]), text(&l["scope"]))))
            .filter(|(n, ..)| !self.retired.contains(n))
            .collect();
        self.counts.asked += asked.len() as u64;
        self.counts.ruled += ruled;
        if asked.is_empty() && ruled == 0 && retiring.is_empty() {
            self.counts.quiet += 1;
        }

        // Every timer is due behind the task and no later than the first lapse of a laid ask that
        // waits, and none for a span behind an ask. An ask's time counts from the task that read its
        // laying's end.
        let waits = list(&after, "leads").filter(|l| l["state"] == "asked");
        let waits: BTreeSet<u64> = waits.filter_map(|l| l["number"].as_u64()).collect();
        self.asks.retain(|number, _| waits.contains(number));
        let read: BTreeMap<u64, u64> = list(&after, "instructions")
            .filter_map(|i| Some((i["number"].as_u64()?, parse_rfc3339(&text(&i["at"]))?)))
            .filter_map(|(n, at)| waits.contains(&n).then_some((n, seconds(at))))
            .collect();
        let name = self.script.name;
        assert_eq!(read, self.asks, "{name}: the asks' layings at {t}");
        let lapse = self.asks.values().min().map(|laid| at(laid + ASK));
        let due = allocation::open(&self.alloc)
            .into_iter()
            .find_map(|item| match item {
                Open::Timer { due } => Some(due),
                _ => None,
            });
        assert!(
            due.is_none_or(|due| due > at(t)) && (lapse.is_none() || due <= lapse && due.is_some()),
            "{name}: a timer at {due:?} named at {t}, the first lapse at {lapse:?}"
        );
        let closes = self.alloc.duties().map(|d| d.closes_by).min();
        assert!(
            asked.is_empty() || due == closes.into_iter().chain(lapse).min(),
            "{name}: a span named behind an ask at {t}"
        );
        // Each duty's own record names one holder, and the read-out counts each duty once: its
        // counts equal a tally of the duties' own records, each under the scope, the holder and
        // the word of the latest summary its record told that the allocation read.
        for (id, d) in &self.duties {
            if d.record.result().is_none() {
                assert!(d.record.holder().is_some(), "{id}: no holder at {t}");
            }
        }
        type Tally = BTreeMap<(String, Option<String>), [u64; 4]>;
        let mut tally = Tally::new();
        for s in self.read.values() {
            let word = match s.work_state {
                Some(WorkState::Active) => 0,
                Some(WorkState::Queued) => 1,
                Some(WorkState::Idle) => 2,
                Some(WorkState::Blocked) => 3,
                None => continue,
            };
            tally
                .entry((s.scope.clone(), s.holder.clone()))
                .or_default()[word] += 1;
        }
        let counted: Tally = list(&after, "actual")
            .flat_map(|key| list(key, "holders").map(move |h| (key, h)))
            .map(|(key, h)| {
                let words = ["active", "queued", "idle", "blocked"];
                let counts = words.map(|w| h[w].as_u64().expect("a count"));
                let holder = h["holder"].as_str().map(str::to_owned);
                ((text(&key["scope"]), holder), counts)
            })
            .collect();
        assert_eq!(counted, tally, "{name}: the read-out's counts at {t}");

        let bound = match self.script.lower {
            Some((when, bound)) if t >= when => Some(bound),
            _ => None,
        };
        for k in 0..self.script.scopes {
            let key = scope(k);
            // Spare for the leads that remain as well, behind the ruling's transfers.
            let stands = spare(&before, &summaries, &key) && spare(&after, &summaries, &key);
            let spare = spare(&before, &summaries, &key);
            let stood = self.spare.get(&key).copied();
            let mine = |l: &&Value| l["scope"] == key.as_str();
            // Where the walk's own reading of D5 has held for a whole span, the lead it names leaves:
            // it serves on behind no span that lasted.
            let lasted = spare && stood.is_some_and(|m| t >= m + SPAN);
            let named = lasted.then(|| named(&before, &summaries, &key)).flatten();
            if lasted {
                let behind = list(&after, "leads").find(|l| l["number"].as_u64() == named);
                let state = behind.map(|l| text(&l["state"])).unwrap_or_default();
                assert!(
                    state == "leaving" || state == "retired",
                    "{name}: lead {named:?} reads {state} behind a span of spare at {t}"
                );
            }
            // At each ask every serving lead of the key is full, and the leads stay in the bound.
            if asked
                .iter()
                .any(|n| list(&after, "leads").any(|l| l["number"] == *n && mine(&l)))
            {
                let standing = list(&after, "leads")
                    .filter(mine)
                    .filter(|l| l["state"] != "retired");
                assert!(
                    standing.count() as u64 <= bound.unwrap_or(self.script.leads_at_most),
                    "{}: an ask past the bound",
                    self.script.name
                );
                for lead in list(&after, "leads")
                    .filter(mine)
                    .filter(|l| l["state"] == "serving")
                {
                    let room = room(&after, &summaries, &key, &text(&lead["name"]));
                    assert_eq!(room, 0, "{}: an ask beside room at {t}", self.script.name);
                }
            }
            for (number, lead, _) in retiring.iter().filter(|(.., s)| *s == key) {
                self.retire(*number, lead, t);
                if bound.is_some() {
                    // By the lowered bound's mark, with no span of spare behind it.
                    let lasted = stood.is_some_and(|m| t >= m + SPAN);
                    assert!(
                        !lasted,
                        "{}: lead {number} retired by spare",
                        self.script.name
                    );
                    self.counts.by_bound += 1;
                } else {
                    assert_eq!(
                        named,
                        Some(*number),
                        "{name}: the lead that spare names, against one retired at {t}"
                    );
                    self.counts.by_spare += 1;
                    let stands = |l: &Value| mine(&l) && l["state"] != "retired";
                    let later = |l: &Value| stands(l) && l["number"].as_u64() > Some(*number);
                    self.counts.ahead += u64::from(list(&after, "leads").any(later));
                }
            }
            let standing = list(&after, "leads")
                .filter(mine)
                .filter(|l| l["state"] != "retired");
            let standing: Vec<&Value> = standing.collect();
            if !retiring.is_empty() && !standing.iter().any(|l| l["number"].is_u64()) {
                self.counts.alone = standing.iter().map(|l| text(&l["name"])).collect();
            }
            // D5's moment, as the walk keeps it: none behind a task without spare or where spare does
            // not hold for the leads that remain, this task's behind an ask or a retirement, else the
            // one that stood.
            let asked_here = (asked.iter())
                .any(|n| list(&after, "leads").any(|l| l["number"] == *n && mine(&l)));
            let retired_here = retiring.iter().any(|(.., s)| *s == key);
            let again = asked_here || retired_here;
            // P9: no retirement follows an ask, nor an ask a retirement, inside one stretch.
            let stretch = self.stretch.entry(key.clone()).or_default();
            if outside.contains(&key) {
                *stretch = (false, false);
            }
            stretch.0 |= asked_here;
            stretch.1 |= retired_here;
            let name = self.script.name;
            assert!(
                *stretch != (true, true),
                "{name}: an ask and a retirement at {t}"
            );
            let next = match (stands, again) {
                (false, _) => None,
                (true, true) => Some(t),
                (true, false) => stood.or(Some(t)),
            };
            let accepted = t > 0 && self.script.accepted.contains(&t);
            if let (true, Some(m)) = (accepted && bound.is_none(), stood) {
                match next {
                    Some(n) if n == m => self.counts.whole += 1,
                    None => self.counts.broke += 1,
                    Some(_) => {}
                }
            }
            match next {
                Some(m) => self.spare.insert(key.clone(), m),
                None => self.spare.remove(&key),
            };
            // `waiting` at the first evaluation at which every asked lead serves.
            let leads: Vec<&Value> = list(&after, "leads")
                .filter(mine)
                .filter(|l| l["number"].is_u64())
                .collect();
            if self.counts.first_served.is_none()
                && !leads.is_empty()
                && leads.iter().all(|l| l["state"] == "serving")
            {
                let waiting = list(&after, "actual")
                    .find(mine)
                    .and_then(|a| a["waiting"].as_u64())
                    .expect("waiting");
                let taken = moves(&after);
                let free = (self.alloc.duties())
                    .filter(|d| d.may_move && !taken.iter().any(|(r, _)| *r == d.request))
                    .map(|d| d.request.clone());
                self.counts.first_served = Some((waiting, free.collect()));
            }
        }
    }

    /// The keys whose stretch of P9 an event of the task ends: every key behind a change, and the
    /// key of a duty whose tell is the first the allocation reads, closes it, or reads it unable
    /// to move where the allocation held it able to, by an answer or by its own deadline and not
    /// by a transfer.
    fn outside(&self, events: &[Event]) -> BTreeSet<String> {
        let mut keys = BTreeSet::new();
        for event in events {
            match event {
                Event::Change { .. } => keys.extend((0..self.script.scopes).map(scope)),
                Event::Tell(s) => {
                    let held = self.alloc.duties().find(|d| d.request == s.request);
                    let stops = |h: &Summary| {
                        let deadline = s.cause.as_deref() == Some("deadline");
                        h.may_move
                            && !s.may_move
                            && (s.authority_version == h.authority_version || deadline)
                    };
                    if held.is_none_or(|h| s.work_state.is_none() || stops(h)) {
                        keys.insert(s.scope.clone());
                    }
                }
                Event::Answer { .. } | Event::Laid { .. } | Event::Moved { .. } => {}
            }
        }
        keys
    }

    /// Checks the retirement of lead `number`, `lead`, at `t` by each duty's own record read
    /// behind the deadlines of the task's time: no open duty names it as holder, and no move taken
    /// whose install has not returned names it at either end.
    fn retire(&mut self, number: u64, lead: &str, t: u64) {
        self.retired.insert(number);
        for (id, d) in &self.duties {
            let read = duty::task(d.record.clone(), vec![], at(t));
            let open = read.result().is_none();
            assert!(
                !open || read.holder() != Some(lead),
                "{id} names {lead}, retired at {t}"
            );
        }
        let names = |(_, from, to, _): &&(String, String, String, u64)| from == lead || to == lead;
        let moving = self.transit.iter().find(names);
        assert!(
            moving.is_none(),
            "{lead} retired at {t} while {moving:?} moves"
        );
        self.counts.behind_move += u64::from(self.left.contains(lead));
    }
}

fn json(record: &Record) -> Value {
    serde_json::from_str(&record.read_out()).expect("the read-out is JSON")
}

fn list<'a>(read: &'a Value, field: &str) -> impl Iterator<Item = &'a Value> {
    read[field].as_array().into_iter().flatten()
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

/// Where the summary of `d` counts by the moves of the read-out `read`: at the target of its move
/// while the summary names the move's source at the version the move expects, else at its holder.
fn counts_at(read: &Value, d: &Summary) -> Option<String> {
    let carries = |o: &&Value| {
        o["kind"] == "move"
            && o["request"] == d.request.as_str()
            && d.holder.as_deref() == o["from"].as_str()
            && o["expect"].as_u64() == Some(d.authority_version)
    };
    let carried = list(read, "open").find(carries);
    carried.map_or(d.holder.clone(), |o| Some(text(&o["to"])))
}

/// The room of `lead` of `key` as a move's target: `held_at_most` less the duties its summaries
/// name and the moves on their way to it.
fn room(read: &Value, duties: &[Summary], key: &str, lead: &str) -> u64 {
    let mine = duties.iter().filter(|d| d.scope == key);
    let named = mine
        .clone()
        .filter(|d| d.holder.as_deref() == Some(lead))
        .count();
    let coming = mine.filter(|d| {
        d.holder.as_deref() != Some(lead) && counts_at(read, d).as_deref() == Some(lead)
    });
    HELD.saturating_sub((named + coming.count()) as u64)
}

/// D5's spare for `key`, as the walk reads it from the read-out's leads and moves and the
/// summaries the allocation holds ahead of the rule: the key has an asked lead; each lead ahead
/// of the last asked one counts at most `held_at_most` duties, or counts only duties that stay
/// where they stand (held, `may_move` false and no move); and the last asked lead's duties fit
/// the room of the serving leads ahead, where a lead the factory named has room only while a duty
/// counts there (point 37).
fn spare(read: &Value, duties: &[Summary], key: &str) -> bool {
    let leads: Vec<&Value> = list(read, "leads")
        .filter(|l| l["scope"] == key && l["state"] != "retired")
        .collect();
    let Some(last) = leads.iter().rposition(|l| l["number"].is_u64()) else {
        return false;
    };
    let mine = || duties.iter().filter(|d| d.scope == key);
    let count = |name: &str| {
        mine()
            .filter(|d| counts_at(read, d).as_deref() == Some(name))
            .count() as u64
    };
    let moved = |d: &Summary| {
        list(read, "open").any(|o| o["kind"] == "move" && o["request"] == d.request.as_str())
    };
    let staying = |name: &str| {
        let stays = |d: &&Summary| {
            d.holder.as_deref() == Some(name) && d.state == "held" && !d.may_move && !moved(d)
        };
        mine().filter(stays).count() as u64
    };
    let ahead = &leads[..last];
    let named = |l: &&&Value| l["name"].is_string();
    let within = ahead.iter().filter(named).all(|l| {
        let name = text(&l["name"]);
        count(&name) <= HELD || count(&name) == staying(&name)
    });
    let fit: u64 = (ahead
        .iter()
        .filter(named)
        .filter(|l| l["state"] != "leaving"))
    .map(|l| (l["number"].is_u64(), count(&text(&l["name"]))))
    .filter(|&(asked, held)| asked || held > 0)
    .map(|(_, held)| HELD.saturating_sub(held))
    .sum();
    within && leads[last]["name"].as_str().map_or(0, count) <= fit
}

/// The asked lead of `key` that spare names once it has lasted, as the walk reads it from the
/// read-out ahead of the rule and the summaries the allocation holds: the last asked one that no
/// open duty and no unsettled move names, or else the last asked one. Where a lowered bound marks
/// that lead, it leaves by its mark.
fn named(read: &Value, duties: &[Summary], key: &str) -> Option<u64> {
    let free = |l: &&&Value| {
        let ends =
            |o: &Value| o["kind"] == "move" && (o["from"] == l["name"] || o["to"] == l["name"]);
        let holds = |d: &Summary| d.holder.is_some() && d.holder.as_deref() == l["name"].as_str();
        !duties.iter().any(holds) && !list(read, "open").any(ends)
    };
    let asked: Vec<&Value> = list(read, "leads")
        .filter(|l| l["scope"] == key && l["number"].is_u64() && l["state"] != "retired")
        .collect();
    let last = asked.iter().rfind(free).or(asked.last());
    last.and_then(|l| l["number"].as_u64())
}

/// A scenario of `scopes` campaigns of `duties` duties each, all accepted at 0, under
/// `leads_at_most`, whose applications run a minute, walked over twice the spare span.
fn script(name: &'static str, scopes: usize, duties: usize, leads_at_most: u64) -> Script {
    Script {
        name,
        scopes,
        accepted: vec![0; duties],
        leads_at_most,
        work: 60,
        until: 2 * SPAN,
        ..Script::default()
    }
}

/// Each duty of a scenario that runs to its end completed inside its request's deadline with its
/// change written once at its target, and no asked lead stands on the record.
fn ended(name: &str, alloc: &Record, duties: &BTreeMap<String, Duty>) {
    for (id, d) in duties {
        assert!(
            matches!(d.record.result(), Some(Ok(_))),
            "{name}: {id} did not complete"
        );
        assert_eq!(d.record.replied(), Some(true), "{name}: {id}");
        assert_eq!(d.writes, 1, "{name}: {id}'s change at its target");
    }
    let read = json(alloc);
    assert!(
        !list(&read, "leads").any(|l| l["number"].is_u64()),
        "{name}: an asked lead stands"
    );
}

fn ids(range: std::ops::Range<usize>) -> Vec<String> {
    range.map(|n| id(0, n)).collect()
}

/// The duties that missed their own deadline, of those whose deadline the walk reached by
/// `until`: each duty's own record, read for an answer that counted at or ahead of the moment
/// `DUTY_DEADLINE` seconds behind its acceptance.
fn late(duties: &BTreeMap<String, Duty>, until: u64) -> Vec<String> {
    let missed = |d: &Duty| {
        let due = seconds(d.record.accepted_at()) + DUTY_DEADLINE;
        let read: Value = serde_json::from_str(&d.record.read_out()).expect("JSON");
        let in_time = |a: &Value| {
            let answered = a["at"].as_str().and_then(parse_rfc3339);
            a["verdict"] == "counted" && answered.is_some_and(|moment| moment <= at(due))
        };
        due <= until && !list(&read, "answers").any(in_time)
    };
    let late = duties.iter().filter(|(_, d)| missed(d));
    late.map(|(id, _)| id.clone()).collect()
}

/// No duty's own record holds a version under the cause `deadline`, for a scenario whose limits
/// allow every duty's deadline to be met: a duty that moved behind a counted answer waits for its
/// new holder's, which its own deadline bounds too.
fn none_handed_at_a_deadline(name: &str, duties: &BTreeMap<String, Duty>) {
    for (id, d) in duties {
        let read: Value = serde_json::from_str(&d.record.read_out()).expect("JSON");
        let handed = list(&read, "versions").any(|v| v["cause"] == "deadline");
        assert!(!handed, "{name}: {id} handed on at its own deadline");
    }
}

/// The five scenarios, with `held_at_most` 2, as scopes, duties and `leads_at_most`, each as the
/// ticket states its end. One campaign (1, 2, 3) and 20 more (21, 2 each, 3 each): no ask and no
/// move over twice the spare span. 5 times the demand (1, 10, 5): 4 leads asked for, 8 duties
/// moved, one move's first attempt unknown and the move sent again, one move over an application
/// that an answer of its task opened, and every duty completed, each inside its own deadline. 10
/// times the demand (1, 20, 5): 4
/// asked and no fifth, `waiting` 10 at the first evaluation at which the four serve, the ten
/// accepted last waiting, one move refused behind its duty's handoff, every duty completed, and
/// no own deadline missed among the ten accepted first.
/// Back to one (1, 10 then 2, 5): the fourth lead answers late and works slowly, so behind the
/// span its duty that may move moves (at 210 seconds); the third, empty once its duty ends, is
/// retired ahead of it (at 255), and the fourth behind the end of its last duty (at 375); four
/// spans, each ahead of a retirement by spare, until `ada` alone stands; a new duty inside a span
/// that leaves spare whole
/// keeps its moment (at 285 and at 480 seconds), and two at 300 seconds that break it start the
/// span again. Back to one with `leads_at_most`
/// lowered to 1 at 150 seconds: the four asked leads retire behind the gate with no span, the
/// first, which the adapter names `bo`, the requests' successor, behind a move of a duty whose
/// handoff its deadline spent while `bo` held it. Over the whole walk each of the eight floors
/// counts above 0.
#[test]
fn the_five_scenarios_end_as_the_ticket_states() {
    let quiet = [
        script("one campaign", 1, 2, 3),
        script("20 more campaigns", 21, 2, 3),
    ];
    let five = Script {
        unknown: Some(4),
        early: Some((2, 15)),
        until: DEADLINE,
        ..script("5 times the demand", 1, 10, 5)
    };
    let ten = Script {
        late: Some((19, DUTY_DEADLINE)),
        until: DEADLINE,
        ..script("10 times the demand", 1, 20, 5)
    };
    let mut back = Script {
        late_answer: Some((4, 60)),
        slow: Some((4, 180)),
        until: 2 * DEADLINE,
        ..script("back to one", 1, 10, 5)
    };
    back.accepted.extend([285, 300, 300, 480]);
    let mut lowered = Script {
        lower: Some((150, 1)),
        successor_asked: true,
        slow: Some((1, 225)),
        lag_deadline: true,
        until: DEADLINE,
        ..script("back to one, lowered", 1, 10, 5)
    };
    lowered.accepted.extend([150, 195]);

    let mut all = Vec::new();
    for script in quiet {
        let name = script.name;
        let (counts, _, duties) = Walk::new(script).run();
        none_handed_at_a_deadline(name, &duties);
        assert_eq!((counts.asked, counts.ruled), (0, 0), "{name}");
        assert_eq!(counts.quiet, 2 * SPAN / TICK + 1, "{name}");
        all.push(counts);
    }

    let (counts, alloc, duties) = Walk::new(five).run();
    ended("5 times", &alloc, &duties);
    none_handed_at_a_deadline("5 times", &duties);
    assert_eq!(
        late(&duties, DEADLINE),
        [""; 0],
        "5 times: a deadline missed"
    );
    assert_eq!(counts.asked, 4);
    assert_eq!(counts.moved, ids(2..10).into_iter().collect());
    assert_eq!((counts.unknown, counts.resent, counts.refused), (1, 1, 0));
    assert_eq!(counts.ruled, 8);
    assert_eq!(counts.over_application, 1);
    all.push(counts);

    let (counts, alloc, duties) = Walk::new(ten).run();
    ended("10 times", &alloc, &duties);
    // The ten accepted first found room at the first evaluation, so the limits allowed their
    // deadlines; of the ten that waited, the one whose move the driver held to its deadline
    // missed it.
    let missed = late(&duties, DEADLINE);
    let waited = ids(10..20);
    assert!(missed.iter().all(|id| waited.contains(id)), "{missed:?}");
    assert!(missed.contains(&id(0, 19)), "{missed:?}");
    assert_eq!(counts.asked, 4);
    // `ada` works the first and keeps the second within its bound; the ten accepted last wait.
    let free = [vec![id(0, 1)], ids(10..20)].concat();
    assert_eq!(counts.first_served, Some((10, free)));
    assert_eq!(counts.refused_by_handoff, [id(0, 19)]);
    assert_eq!(counts.refused, 1);
    all.push(counts);

    let (counts, alloc, duties) = Walk::new(back).run();
    ended("back to one", &alloc, &duties);
    none_handed_at_a_deadline("back to one", &duties);
    assert_eq!(
        late(&duties, 2 * DEADLINE),
        [""; 0],
        "back to one: a deadline missed"
    );
    assert_eq!((counts.by_spare, counts.by_bound), (4, 0));
    assert_eq!(counts.ahead, 1, "{counts:?}");
    assert!(counts.behind_move > 0, "{counts:?}");
    assert_eq!((counts.whole, counts.broke), (2, 1), "{counts:?}");
    assert_eq!(counts.alone, [FACTORY]);
    all.push(counts);

    let (counts, alloc, duties) = Walk::new(lowered).run();
    ended("back to one, lowered", &alloc, &duties);
    // `bo`, the first asked lead, takes the third and fourth duties and works the third for 225
    // seconds, so the fourth alone passes its own deadline with no answer.
    assert_eq!(late(&duties, DEADLINE), [id(0, 3)]);
    assert_eq!((counts.by_spare, counts.by_bound), (0, 4));
    assert_eq!(counts.behind_handoff, 1);
    all.push(counts);

    let sum = |count: fn(&Counts) -> u64| all.iter().map(count).sum::<u64>();
    let floors = [
        ("ask", sum(|c| c.asked)),
        ("retirement by spare", sum(|c| c.by_spare)),
        ("retirement by a lowered bound", sum(|c| c.by_bound)),
        ("refused move", sum(|c| c.refused)),
        ("unknown move", sum(|c| c.unknown)),
        ("quiet evaluation", sum(|c| c.quiet)),
        ("move over an application", sum(|c| c.over_application)),
        ("move behind a spent handoff", sum(|c| c.behind_handoff)),
    ];
    eprintln!("the scenarios: {floors:?}");
    for (floor, count) in floors {
        assert!(count > 0, "the walk counts no {floor}");
    }
}
