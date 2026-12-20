//! The record of one dashboard update, and the two functions over it: [`transition`] gives the
//! record behind one event at the task's time, and [`open`] names what a record keeps open.
//! Neither reads a clock, a file or an engine: the task's time is an argument, and the
//! workflow is the driver that starts what [`open`] names and hands each answer and each end to
//! [`transition`]. [`task`] applies the events of one workflow task in their one written order.
//!
//! The rules are the first increment's: the first answer in the holder's name counts, and the
//! holder is the owner ahead of the duty's deadline and the successor from then on, by the
//! task's time; the duty's timer with no counted answer hands the instruction to the successor
//! and leaves the request's deadline as it stands; a stage fails where its activity fails or the
//! request's timer fires over it; one result is fixed once, and one reply writes it.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use super::{Request, Stage};

/// How an update ended: the verifier's evidence, or the failed stage with the evidence that the
/// verifier's last attempt reported, where it reported one.
pub type Ended = Result<PathBuf, (Stage, Option<PathBuf>)>;

/// The deadline a timer serves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deadline {
    /// The duty's: the owner's turn ends there.
    Duty,
    /// The request's: every stage ends there.
    Request,
}

/// What reaches a record: an answer, or the end of something it keeps open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// An answer in this name.
    Answer(String),
    /// The laying of this name's instruction ended: it stands, or its attempts are spent.
    Laid { name: String, ok: bool },
    /// The application ended: it passed, or its attempt failed.
    Applied { ok: bool },
    /// The verification ended: it passed with its evidence, or its attempts are spent, with the
    /// evidence the last one reported where it reported one.
    Verified(Result<PathBuf, Option<PathBuf>>),
    /// The reply ended: the result is written, or the reply's attempts are spent.
    Replied { ok: bool },
    /// The timer of this deadline fired.
    Due(Deadline),
}

impl Event {
    /// The place of an event among the events of one workflow task, which [`task`] applies in
    /// this order: the request's timer, the answers in the order of their arrival, the end of a
    /// laying, the duty's timer, then the ends of the application, the verification and the
    /// reply. It is the order in which the first increment's workflow polled its branches.
    fn place(&self) -> u8 {
        match self {
            Event::Due(Deadline::Request) => 0,
            Event::Answer(_) => 1,
            Event::Laid { .. } => 2,
            Event::Due(Deadline::Duty) => 3,
            Event::Applied { .. } => 4,
            Event::Verified(_) => 5,
            Event::Replied { .. } => 6,
        }
    }
}

/// What a record keeps open, which [`open`] names. A driver starts each once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Open {
    /// The timer of `deadline`, due at `due`.
    Timer {
        deadline: Deadline,
        due: SystemTime,
    },
    /// Lay the instruction of this name.
    Lay(String),
    /// An answer is awaited: the one in the name that [`Record::holder`] gives at the task's
    /// time. It starts nothing.
    Answer,
    Apply,
    Verify,
    /// Write the one result.
    Reply {
        answered_by: Option<String>,
        ended: Ended,
    },
}

/// The stage that is open, with what its state holds.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Opened {
    /// The instruction of `to` is the one to lay, and `laid` tells whether it stands.
    Assignment {
        to: String,
        laid: bool,
    },
    Application,
    Verification,
}

impl Opened {
    fn stage(&self) -> Stage {
        match self {
            Opened::Assignment { .. } => Stage::Assignment,
            Opened::Application => Stage::Application,
            Opened::Verification => Stage::Verification,
        }
    }
}

/// The record of one update: the whole state of its control. It changes by [`transition`]
/// alone. Each moment in it other than `accepted_at` is the workflow's time at the task that
/// made the transition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// The accepted request, which carries its file as the workflow's input held it.
    request: Request,
    /// The workflow's start time as the engine recorded it; both deadlines count from it.
    accepted_at: SystemTime,
    /// Whom the duty's deadline hands the duty to.
    successor: String,
    /// The name whose answer counted, once one did.
    answered_by: Option<String>,
    /// The stage that is open; none once the result is fixed.
    opened: Option<Opened>,
    /// Each stage that ended, with the moment it ended, in the order of the stages.
    ends: Vec<(Stage, SystemTime)>,
    /// The result, once it is fixed.
    result: Option<Ended>,
    /// How the reply ended, once it did.
    replied: Option<bool>,
}

impl Record {
    /// The record of `request` as the acceptance leaves it at `accepted_at`: the owner's turn,
    /// with nothing laid.
    pub fn accept(request: Request, accepted_at: SystemTime) -> Record {
        Record {
            successor: request.successor().to_owned(),
            opened: Some(Opened::Assignment {
                to: request.owner().to_owned(),
                laid: false,
            }),
            request,
            accepted_at,
            answered_by: None,
            ends: Vec::new(),
            result: None,
            replied: None,
        }
    }

    pub fn request(&self) -> &Request {
        &self.request
    }

    pub fn accepted_at(&self) -> SystemTime {
        self.accepted_at
    }

    pub fn answered_by(&self) -> Option<&str> {
        self.answered_by.as_deref()
    }

    /// The stage that is open; none once the result is fixed.
    pub fn stage(&self) -> Option<Stage> {
        self.opened.as_ref().map(Opened::stage)
    }

    pub fn result(&self) -> Option<&Ended> {
        self.result.as_ref()
    }

    /// How the reply ended, once it did: whether the result is written.
    pub fn replied(&self) -> Option<bool> {
        self.replied
    }

    /// The due moment of `deadline`: the acceptance plus the request's whole seconds.
    pub fn due(&self, deadline: Deadline) -> SystemTime {
        let seconds = match deadline {
            Deadline::Duty => self.request.duty_deadline_seconds(),
            Deadline::Request => self.request.deadline_seconds(),
        };
        self.accepted_at + Duration::from_secs(seconds)
    }

    /// The duty's holder at the task's time `at`: the owner ahead of the duty's deadline, the
    /// successor from then on.
    pub fn holder(&self, at: SystemTime) -> &str {
        if at < self.due(Deadline::Duty) {
            self.request.owner()
        } else {
            &self.successor
        }
    }

    /// Ends the open stage at `at` and opens `next`.
    fn pass(&mut self, next: Opened, at: SystemTime) {
        if let Some(opened) = self.opened.replace(next) {
            self.ends.push((opened.stage(), at));
        }
    }

    /// Ends the open stage at `at` and fixes the result `ended`.
    fn close(&mut self, ended: Ended, at: SystemTime) {
        if let Some(opened) = self.opened.take() {
            self.ends.push((opened.stage(), at));
            self.result = Some(ended);
        }
    }

    /// Fails the open stage at `at`, with the verifier's `evidence` where it reported one.
    fn fail(&mut self, evidence: Option<PathBuf>, at: SystemTime) {
        if let Some(stage) = self.stage() {
            self.close(Err((stage, evidence)), at);
        }
    }
}

/// The record behind `event`, which reached it in a task at the workflow's time `at`. An event
/// the record does not wait for leaves it equal: an answer in another name than the holder's or
/// behind the one that counted, the end of a laying of another name than the one to lay, the end
/// of a stage that is not open, a timer whose deadline nothing waits for, a second reply's end.
pub fn transition(mut record: Record, event: &Event, at: SystemTime) -> Record {
    let opened = record.opened.clone();
    match (opened, event) {
        (Some(Opened::Assignment { .. }), Event::Answer(name)) if name == record.holder(at) => {
            record.answered_by = Some(name.clone());
            record.pass(Opened::Application, at);
        }
        (Some(Opened::Assignment { to, laid: false }), Event::Laid { name, ok }) if *name == to => {
            if *ok {
                record.opened = Some(Opened::Assignment { to, laid: true });
            } else {
                record.fail(None, at);
            }
        }
        (Some(Opened::Assignment { to, .. }), Event::Due(Deadline::Duty))
            if to != record.successor =>
        {
            let to = record.successor.clone();
            record.opened = Some(Opened::Assignment { to, laid: false });
        }
        (Some(Opened::Application), Event::Applied { ok: true }) => {
            record.pass(Opened::Verification, at);
        }
        (Some(Opened::Application), Event::Applied { ok: false }) => record.fail(None, at),
        (Some(Opened::Verification), Event::Verified(Ok(evidence))) => {
            record.close(Ok(evidence.clone()), at);
        }
        (Some(Opened::Verification), Event::Verified(Err(evidence))) => {
            record.fail(evidence.clone(), at);
        }
        (Some(_), Event::Due(Deadline::Request)) => record.fail(None, at),
        (None, Event::Replied { ok }) if record.result.is_some() && record.replied.is_none() => {
            record.replied = Some(*ok);
        }
        _ => {}
    }
    record
}

/// What `record` keeps open, in the order a driver starts it: the request's timer while a stage
/// is open, the duty's timer while the owner's instruction is the one to lay, the laying while
/// the instruction does not stand, the awaited answer, the stage's activity; once the result is
/// fixed, the reply alone until it ends; then nothing.
pub fn open(record: &Record) -> Vec<Open> {
    let Some(opened) = &record.opened else {
        return match (&record.result, record.replied) {
            (Some(ended), None) => vec![Open::Reply {
                answered_by: record.answered_by.clone(),
                ended: ended.clone(),
            }],
            _ => Vec::new(),
        };
    };
    let timer = |deadline| Open::Timer {
        deadline,
        due: record.due(deadline),
    };
    let mut open = vec![timer(Deadline::Request)];
    match opened {
        Opened::Assignment { to, laid } => {
            if *to != record.successor {
                open.push(timer(Deadline::Duty));
            }
            if !laid {
                open.push(Open::Lay(to.clone()));
            }
            open.push(Open::Answer);
        }
        Opened::Application => open.push(Open::Apply),
        Opened::Verification => open.push(Open::Verify),
    }
    open
}

/// The record behind the events of one workflow task, which reached it together at the
/// workflow's time `at`: each goes through [`transition`] in the order [`Event`] writes for one
/// task, so an answer or a stage's end in the task of the request's timer counts for nothing,
/// and an answer comes ahead of the end of its instruction's laying and of the duty's timer.
pub fn task(record: Record, mut events: Vec<Event>, at: SystemTime) -> Record {
    events.sort_by_key(Event::place);
    events
        .iter()
        .fold(record, |record, event| transition(record, event, at))
}
