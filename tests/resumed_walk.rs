//! A seeded walk over the record's own functions behind a resume: from the owner's awaited answer
//! and from the safe pauses a course reaches, a duty is read out, read in and resumed, and then
//! driven by the driver's way, a task's messages through their handlers and its ends through
//! `record::task`, to further tasks, a cancel request, transfers, answers and further resumes.
//! Each record a task leaves is held to what `tests/transitions.rs` holds a record of its first
//! walk to: it reads in as itself, it keeps something open while its duty is open, and no
//! application starts behind one of unknown end that no returned install of a later version
//! fences.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use factory_runtime::update::record::{
    self, Acted, Event, Laying, Open, Read, Reading, Record, Stated,
};
use factory_runtime::update::{Holding, Request, RequestFile, Stage};
use factory_runtime::workflow::door;
use serde_json::Value;

const OWNER: &str = "ada";
const SUCCESSOR: &str = "lin";
const STRANGER: &str = "noor";
const NAMES: [&str; 3] = [OWNER, SUCCESSOR, STRANGER];
const DUTY_SECONDS: u64 = 20;
const DEADLINE_SECONDS: u64 = 120;

/// How many records the walks read in, and how many resumes they started.
static READ: AtomicU64 = AtomicU64::new(0);
static RESUMED: AtomicU64 = AtomicU64::new(0);

fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::new(1_000_000 + seconds, 250_000_000)
}

fn request() -> Request {
    shaped(0)
}

/// The walk's request in one of its shapes: the pair's, an address with no pair whose duty tells
/// the allocation, and the pair's with a duty of no seconds.
fn shaped(shape: u64) -> Request {
    let (pair, duty) = match shape % 3 {
        0 => (
            format!(r#""owner": "{OWNER}", "successor": "{SUCCESSOR}","#),
            DUTY_SECONDS,
        ),
        1 => (r#""tell": "allocation","#.to_owned(), DUTY_SECONDS),
        _ => (
            format!(r#""owner": "{OWNER}", "successor": "{SUCCESSOR}","#),
            0,
        ),
    };
    let text = format!(
        r#"{{"version": 0, "id": "walk-1", "scope": "reports", "responsibility": "board",
        "target": "dashboard", "change": "Add a row",
        {pair} "duty_deadline_seconds": {duty},
        "deadline_seconds": {DEADLINE_SECONDS}, "result": "result.json"}}"#
    );
    let carried = serde_json::json!({ "path": "/updates/request.json", "text": text });
    let file: RequestFile = serde_json::from_value(carried).expect("the carried form decodes");
    Request::parse(file).expect("the walk's request reads")
}

fn evidence(kind: &str, number: usize) -> PathBuf {
    PathBuf::from(format!(
        "/updates/runs/walk-1/{kind}/attempt-{number}/evidence.md"
    ))
}

/// A generator of the walk's choices: xorshift64*, seeded by the walk's number.
struct Choices(u64);

impl Choices {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() >> 33) as usize % bound
    }
}

/// One end of `item`, an item that the record named at the end of the task before.
fn end_of(item: &Open, choices: &mut Choices) -> Option<Event> {
    let acted = |kind: &str, number: usize, choices: &mut Choices| match choices.below(5) {
        0 | 1 => Acted::Completed(evidence(kind, number)),
        2 => Acted::Refused(Some(evidence(kind, number))),
        3 => Acted::Failed(None),
        _ => Acted::Unknown("it missed its heartbeat".to_owned()),
    };
    match item {
        Open::Timer { .. } | Open::Answer => None,
        Open::Resolve => Some(Event::Resolved(match choices.below(5) {
            0 => Err("the holders file names no holder of the address".to_owned()),
            1 => Ok(Holding {
                owner: SUCCESSOR.to_owned(),
                successor: STRANGER.to_owned(),
            }),
            _ => Ok(Holding {
                owner: OWNER.to_owned(),
                successor: SUCCESSOR.to_owned(),
            }),
        })),
        Open::Lay { name, version } => Some(Event::Laid {
            name: name.clone(),
            version: *version,
            ended: match choices.below(6) {
                0..=3 => Laying::Laid,
                4 => Laying::Failed("the instruction's directory refused its name".to_owned()),
                _ => Laying::Outlasted("refused to the bound".to_owned()),
            },
        }),
        Open::Install { number, .. } => Some(Event::Installed {
            number: *number,
            ended: acted("install", *number, choices),
        }),
        Open::Apply { number, .. } => Some(Event::Applied {
            number: *number,
            ended: acted("apply", *number, choices),
        }),
        Open::Verify { number, .. } => {
            let reading = |found: Option<&str>| Reading {
                evidence: evidence("verify", *number),
                revision: Some(format!("revision-{number}")),
                found: found.map(str::to_owned),
            };
            let ended = match choices.below(6) {
                0 => Read::Passed(reading(Some("present"))),
                1 => Read::Passed(reading(None)),
                2 | 3 => Read::Failed(Some(reading(Some("absent")))),
                4 => Read::Failed(None),
                _ => Read::Unknown("it missed its heartbeat".to_owned()),
            };
            Some(Event::Verified {
                number: *number,
                ended,
            })
        }
        Open::Reply { .. } => Some(Event::Replied {
            ok: choices.below(8) != 0,
        }),
    }
}

/// What a record read in must share with the record that wrote the text.
fn derived(r: &Record, whole: bool) -> impl PartialEq + std::fmt::Debug {
    // A result whose reply is open is read out nowhere: `whole` takes it in.
    let open = record::open(r).into_iter();
    let open: Vec<Open> = open
        .filter(|item| whole || !matches!(item, Open::Reply { .. }))
        .collect();
    (
        (r.holder().map(str::to_owned), r.version(), r.handoff_due()),
        r.terms(),
        r.answered_by().map(str::to_owned),
        r.result()
            .filter(|_| whole || r.replied().is_some())
            .cloned(),
        r.replied(),
        r.summary(1),
        open,
        record::safe_pause(r),
    )
}

/// The duty as the walk drives it: its record as the last task left it, that task's moment,
/// whether a cancel request reached its workflow, and the steps that led here.
struct Duty {
    record: Record,
    now: SystemTime,
    cancelled: bool,
    resumes: usize,
    trace: Vec<String>,
    /// The first record whose pending result read in as another, with its steps.
    pending: std::cell::RefCell<Option<String>>,
}

impl Duty {
    /// Holds the record to the walk's rules, each refusal with the steps that led to it.
    fn held(&self) -> Result<(), String> {
        let record = &self.record;
        let text = record.read_out();
        let fault = |what: String| format!("{what}\nsteps:\n{}\n{text}", self.trace.join("\n"));
        READ.fetch_add(1, Ordering::Relaxed);
        let read = match Record::read_in(&text) {
            Ok(read) => read,
            Err(e) => return Err(fault(format!("READ-IN REFUSED: {e}"))),
        };
        if read.read_out() != text {
            return Err(fault("READS OUT OTHERWISE".to_owned()));
        }
        if derived(&read, false) != derived(record, false) {
            let (a, b) = (derived(&read, false), derived(record, false));
            return Err(fault(format!(
                "DERIVED DIFFER:\nread in {a:?}\nwritten {b:?}"
            )));
        }
        if derived(&read, true) != derived(record, true) {
            let (a, b) = (read.result().cloned(), record.result().cloned());
            let line = format!("PENDING RESULT: read in {a:?}, written {b:?}");
            self.pending.borrow_mut().get_or_insert_with(|| fault(line));
        }
        let open = record::open(record);
        let waits = match (record.stage(), record.result(), record.replied()) {
            (Some(_), ..) => !open.is_empty(),
            (None, Some(_), None) => matches!(open.as_slice(), [Open::Reply { .. }]),
            (None, ..) => open.is_empty(),
        };
        if !waits {
            return Err(fault(format!("KEEPS OPEN {open:?}")));
        }
        let out: Value = serde_json::from_str(&text).expect("one JSON object");
        let actions = out["actions"].as_array().cloned().unwrap_or_default();
        let versions = out["versions"].as_array().cloned().unwrap_or_default();
        for (i, first) in actions.iter().enumerate() {
            if first["kind"] != "apply" || first["outcome"] != "unknown" {
                continue;
            }
            for later in actions[i + 1..].iter().filter(|a| a["kind"] == "apply") {
                let fence = |v: &Value| {
                    v["version"].as_u64() > first["version"].as_u64()
                        && v["version"].as_u64() <= later["version"].as_u64()
                        && v.get("installed_at").is_some()
                };
                if !versions.iter().any(fence) {
                    return Err(fault(format!(
                        "APPLIED BEHIND AN UNFENCED UNKNOWN: {} then {}",
                        first["number"], later["number"]
                    )));
                }
            }
        }
        if matches!(record.result(), Some(Ok(_))) && record.answered_by().is_none() {
            return Err(fault("COMPLETED WITH NO ANSWER".to_owned()));
        }
        // A resume of the record as written and of the record as read in go one way.
        if record::safe_pause(record).is_ok() && record.stage().is_some() {
            let (a, b) = (
                record.clone().resume(self.now),
                read.clone().resume(self.now),
            );
            let first = |r: Result<Record, String>, t: SystemTime| {
                r.map(|r| record::task(r, Vec::new(), t).read_out())
            };
            for t in [self.now, at(DUTY_SECONDS), at(DEADLINE_SECONDS)] {
                if t >= self.now && first(a.clone(), t) != first(b.clone(), t) {
                    return Err(fault(format!("RESUMES OTHERWISE at {t:?}")));
                }
            }
        }
        Ok(())
    }

    /// One task of the walk, or a resume from the record's read-out where it stands at a safe
    /// pause.
    fn step(&mut self, choices: &mut Choices) -> Result<(), String> {
        let second = Duration::from_secs(1);
        let now = match choices.below(8) {
            0..=3 => self.now,
            4 => self.now + Duration::from_millis(1),
            5 => self.now + second,
            6 => self.now + 2 * second,
            _ => [at(DUTY_SECONDS), at(DEADLINE_SECONDS)]
                .into_iter()
                .find(|due| *due > self.now)
                .unwrap_or(self.now + second),
        };
        let paused = record::safe_pause(&self.record).is_ok() && self.record.stage().is_some();
        if paused && self.resumes < 3 && choices.below(6) == 0 {
            let text = self.record.read_out();
            let read = Record::read_in(&text).map_err(|e| format!("a pause: {e}\n{text}"))?;
            if let Ok(resumed) = read.resume(now) {
                self.trace.push(format!("RESUME at {now:?}"));
                (self.record, self.now, self.cancelled) = (resumed, now, false);
                self.resumes += 1;
                RESUMED.fetch_add(1, Ordering::Relaxed);
                let first = match choices.below(3) {
                    0 => now,
                    1 => now + second,
                    _ => now + Duration::from_millis(1),
                };
                return self.task(first, choices);
            }
        }
        self.task(now, choices)
    }

    /// One task at `now`: its messages through their handlers, then its ends and the cancel
    /// request through the driver's step.
    fn task(&mut self, now: SystemTime, choices: &mut Choices) -> Result<(), String> {
        let named = record::open(&self.record);
        let mut record = self.record.clone();
        let mut said = vec![format!("TASK at {now:?}")];
        for _ in 0..choices.below(4).saturating_sub(1) {
            let version = record.version();
            let name = NAMES[choices.below(3)];
            if choices.below(2) == 0 {
                let authority = match choices.below(4) {
                    0 => None,
                    1 => Some(version.saturating_sub(1)),
                    _ => Some(version),
                };
                let name = match choices.below(6) {
                    0 => Err("no answer of the form".to_owned()),
                    1 | 2 => Ok(record.holder().unwrap_or(name).to_owned()),
                    _ => Ok(name.to_owned()),
                };
                let event = Event::Answer { name, authority };
                said.push(format!("  {event:?}"));
                record = record::transition(record, &event, now);
            } else {
                let expect = version + u64::from(choices.below(5) == 0);
                match door(&record, name, expect) {
                    Err(refused) => {
                        said.push(format!("  transfer {name} {expect}: door: {refused}"))
                    }
                    Ok(()) => {
                        let taken = record.transfer(name, expect, now);
                        said.push(format!("  transfer {name} {expect}: {taken:?}"));
                    }
                }
            }
        }
        if !self.cancelled && choices.below(12) == 0 {
            self.cancelled = true;
        }
        let mut events: Vec<Event> = Vec::new();
        events.extend(self.cancelled.then_some(Event::Cancelled));
        for item in &named {
            if choices.below(3) != 0 {
                events.extend(end_of(item, choices));
            }
        }
        said.push(format!("  ends {events:?}"));
        self.record = record::task(record, events, now);
        self.now = now;
        self.trace.extend(said);
        self.held()
    }
}

fn walk(seed: u64, steps: usize) -> Result<(), String> {
    let mut choices = Choices(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let record = Record::accept(shaped(seed), at(0)).expect("the acceptance reads");
    let mut duty = Duty {
        record: record::task(record, Vec::new(), at(0)),
        now: at(0),
        cancelled: false,
        resumes: 0,
        trace: vec![format!("seed {seed}")],
        pending: Default::default(),
    };
    for _ in 0..steps {
        if duty.record.stage().is_none() && record::open(&duty.record).is_empty() {
            break;
        }
        if let Err(fault) = duty.step(&mut choices) {
            // Such a walk met the record of the fault ahead of it, while its reply was open.
            let open = duty.pending.take().map(|_| "BEHIND A PENDING RESULT, ");
            return Err(format!("{}{fault}", open.unwrap_or_default()));
        }
    }
    duty.pending.take().map_or(Ok(()), Err)
}

/// The smallest course the walk found, by hand: a duty resumed from its owner's awaited answer,
/// whose resume's read finds the change present; no answer had counted, so the duty stands at the
/// assignment. The owner's answer then counts in the task of a cancel request, which fails the
/// stage with no application started: by the record's own step the application, on a duty that a
/// resume took up, with the change read applied (D6). The closed record reads in with that result
/// where its reply is written, and so does the same record where the reply ended with no result
/// and while it is open. Rejects a read-in that takes the resume's read for the read that
/// completed the update, though the answer counted behind it, and one that rebuilds the writer's
/// result only where the read-out states it. The course runs twice: with each task at a moment of
/// its own, and with every task behind the resume at the resume's moment, which rejects a read-in
/// that tells by their moments whether the answer stood at the read.
#[test]
fn a_resumed_duty_that_a_cancel_request_ends_in_its_answers_task_reads_in() {
    ended_in_its_answers_task(&at);
    ended_in_its_answers_task(&|seconds| at(seconds.min(2)));
}

fn ended_in_its_answers_task(at: &dyn Fn(u64) -> SystemTime) {
    let accepted = Record::accept(request(), at(0)).expect("the acceptance reads");
    let laid = Event::Laid {
        name: OWNER.to_owned(),
        version: 1,
        ended: Laying::Laid,
    };
    let awaited = record::task(accepted, vec![laid], at(1));
    let set = Record::read_in(&awaited.read_out()).expect("the set reads in");
    let resumed = set
        .resume(at(2))
        .expect("the awaited answer is a safe pause");
    let raised = record::task(resumed, Vec::new(), at(2));
    let returned = Event::Installed {
        number: 2,
        ended: Acted::Completed(evidence("install", 2)),
    };
    let reading = record::task(raised, vec![returned], at(3));
    let present = Reading {
        evidence: evidence("verify", 3),
        revision: Some("revision-3".to_owned()),
        found: Some("present".to_owned()),
    };
    let found = Event::Verified {
        number: 3,
        ended: Read::Passed(present),
    };
    let settled = record::task(reading, vec![found], at(4));
    assert_eq!(settled.stage(), Some(Stage::Assignment));
    // The driver's way: the answer through its handler, then the task's step with the request.
    let answer = Event::Answer {
        name: Ok(OWNER.to_owned()),
        authority: Some(2),
    };
    let answered = record::transition(settled, &answer, at(5));
    assert_eq!(answered.answered_by(), Some(OWNER));
    let ended = record::task(answered, vec![Event::Cancelled], at(5));
    let applied = Stated::Applied(evidence("verify", 3));
    let failed = Err((Stage::Application, Some(applied)));
    assert_eq!(ended.result(), Some(&failed));
    let replied = vec![Event::Cancelled, Event::Replied { ok: true }];
    let closed = record::task(ended.clone(), replied, at(6));
    assert_eq!(record::safe_pause(&closed), Ok(()));
    let text = closed.read_out();
    let read = Record::read_in(&text);
    let read = read.unwrap_or_else(|e| panic!("the closed record does not read in: {e}\n{text}"));
    assert_eq!((read.result(), read.replied()), (Some(&failed), Some(true)));
    // The same record while its reply is open, and where its reply ended with no result.
    let unwritten = vec![Event::Cancelled, Event::Replied { ok: false }];
    let unwritten = record::task(ended.clone(), unwritten, at(6));
    for (sibling, replied) in [(ended, None), (unwritten, Some(false))] {
        let read = Record::read_in(&sibling.read_out()).expect("the sibling reads in");
        assert_eq!((read.result(), read.replied()), (Some(&failed), replied));
    }
}

/// Walks the duty from each seed, on every core, and prints how many walks broke a rule, by the
/// first line of each fault, and the shortest fault with its seed.
/// On a read-in that takes a resume's read for the read that completed the update, as the one at
/// 42fef8325d0f674e4f0d6903eba6d71809e4ce2b, each walk that breaks a rule holds the course of the
/// case above. `WALK_SEEDS` gives the count of seeds and `WALK_FIRST` the first one.
#[test]
fn a_duty_behind_a_resume_reads_in_as_itself_and_keeps_its_rules() {
    let seeds: u64 = std::env::var("WALK_SEEDS").map_or(160_000, |n| n.parse().expect("a count"));
    let first: u64 = std::env::var("WALK_FIRST").map_or(0, |n| n.parse().expect("a seed"));
    let threads = std::thread::available_parallelism().map_or(4, usize::from) as u64;
    let handles: Vec<_> = (0..threads)
        .map(|part| {
            std::thread::spawn(move || {
                let mut faults = Vec::new();
                for seed in (first..first + seeds).filter(|seed| seed % threads == part) {
                    if let Err(fault) = walk(seed, 60) {
                        faults.push((seed, fault));
                    }
                }
                faults
            })
        })
        .collect();
    let mut faults: Vec<(u64, String)> = Vec::new();
    for handle in handles {
        faults.extend(handle.join().expect("a walk panicked"));
    }
    faults.sort_by_key(|(seed, fault)| (fault.len(), *seed));
    let mut kinds: std::collections::BTreeMap<String, usize> = Default::default();
    for (_, fault) in &faults {
        let head = fault.lines().next().unwrap_or_default();
        let head = head.split(" at line ").next().unwrap_or_default();
        let cancelled = fault.contains("Cancelled");
        let resumes = fault.matches("RESUME at").count();
        let found = ["present", "absent"].map(|f| fault.contains(&format!("found: Some(\"{f}\")")));
        let head = format!("{head} | cancel request {cancelled} | resumes {resumes} | read present, absent {found:?}");
        let head: String = head.chars().take(200).collect();
        *kinds.entry(head).or_default() += 1;
    }
    let (read, resumed) = (
        READ.load(Ordering::Relaxed),
        RESUMED.load(Ordering::Relaxed),
    );
    eprintln!("{seeds} walks read {read} records in and resumed {resumed} of them");
    eprintln!("{} of {seeds} walks broke a rule: {kinds:#?}", faults.len());
    if let Some((seed, fault)) = faults.first() {
        panic!("seed {seed}: {fault}");
    }
}
