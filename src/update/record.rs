//! The record of one dashboard update, and the two functions over it: [`transition`] gives the
//! record behind one event at the task's time, and [`open`] names what a record keeps open.
//! Neither reads a clock, a file or an engine: the task's time is an argument. [`task`] applies
//! the events of one workflow task in their one written order, and [`Record::read_out`] writes a
//! record whole as one JSON object. [`Record::work_state`], [`Record::may_move`] and
//! [`Record::summary`] give what the allocation of the duty's namespace reads of it, and read no
//! clock, file or engine either.
//!
//! The rules are the parent specification's D2 to D6. A duty has an authority version, 1 at the
//! acceptance, and a holder; a transfer that expects the present version raises it by one and
//! names the holder, and the duty's deadline hands the duty to the successor by the same step,
//! once. A task reads in this order: the request's deadline and a handoff that is due, both by
//! the task's time, then the task's answers, its transfers, and last the ends of what the
//! record keeps open; an end of an action the record no longer names counts for nothing. An
//! answer counts where the assignment is open, it is in the holder's name, and it names the
//! present version, or names none while that version is the first its name holds; any other
//! answer changes nothing beyond its own entry.
//!
//! The target admits by version (D4): a version a transfer or the handoff takes is installed at
//! the target by the applier's command ahead of anything else under it. Until that install has
//! returned the duty is moving: no instruction is laid, no answer counts and nothing else
//! starts under the version. A refusal at the target ends its entry `refused` and is never
//! retried; one under the present version fails its stage. An install whose attempts are spent
//! leaves the duty moving, with nothing started under its version, until the request's deadline
//! fails it, unless a transfer or the handoff takes a further version first.
//!
//! Each install, application and read of the verifier is one entry of the record, one engine
//! attempt, and the record counts them (D5): [`ATTEMPTS`] of each kind under a version, a read
//! counted behind the latest application. An entry ends once: `completed`, `refused` or
//! `failed` by the runner's report, or `unknown` where no report came, its bound passed, its
//! heartbeat missed, or the duty moved or ended while it was open; a later end counts for
//! nothing. Behind an application that ended `failed` or `unknown`, the next action on the
//! target, once no install is due, is a read: one that states the change present completes the
//! update, one that states it absent alone lets a further application start, and an
//! inconclusive one is read again. An application of unknown end that no later version's
//! install fences can still write, so no further application starts behind it. A duty that
//! ends behind such an application, over an action that is open, or over an action of unknown
//! end with no read behind it that stated the change, is closing: the
//! next version with no holder, its install, then a read, each in one attempt, and the close's
//! read fixes the result. A result that failed at the application or the verification states
//! the effect the read gave, or `unread` (D6).
//!
//! A request that names no pair is unassigned (D8): one activity resolves its address, no answer
//! or transfer counts until it returns, and its return takes the first version at that moment.
//! A resolution that finds no holder fails the assignment at once, and one that returns at or
//! behind the duty's deadline hands the duty to the successor in the same task.
//!
//! The record says why a closed duty failed by its entries, with no field for a cause: each
//! laying that ended, its file laid or not, and a resolution that found no holder stand in
//! `instructions`, a failed one with the reason its end brought. A laying that the engine tries
//! to its bound ends in the task that reads that bound's deadline: the last error of its tries,
//! where the engine's end of them came ahead of that task or in it, gives the reason, else the
//! reason is that the deadline came ahead of its end.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize, Serializer};
use serde_json::value::RawValue;

use super::format::{check_id, rfc3339, VERSION};
use super::request::{APPLY, INSTALL, MAX_NAME_BYTES, VERIFY};
use super::{Effect, Holding, Request, RequestFile, Stage, UpdateResult};

/// How an update ended: the evidence of the verifier's read that completed it, or the failed
/// stage with what the result states of the target, which a failed assignment leaves out.
pub type Ended = Result<PathBuf, (Stage, Option<Stated>)>;

/// The authority version a duty takes at its acceptance.
const FIRST: u64 = 1;

/// A working value: how many attempts an install, an application and a read each take under
/// one version; a read counts behind the latest application.
pub const ATTEMPTS: usize = 3;

/// What a failed result states of the target: the change applied or absent, with the evidence
/// of the read that stated it, or unread.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stated {
    Applied(PathBuf),
    Absent(PathBuf),
    Unread,
}

impl Stated {
    /// The effect as a result file names it, with the evidence it names.
    pub fn split(self) -> (Effect, Option<PathBuf>) {
        match self {
            Stated::Applied(evidence) => (Effect::Applied, Some(evidence)),
            Stated::Absent(evidence) => (Effect::Absent, Some(evidence)),
            Stated::Unread => (Effect::Unread, None),
        }
    }
}

/// How an install or an application ended: by the runner's report, status 0 with evidence, a
/// refusal at the target (status 3 with evidence), or any other end, with the evidence it wrote
/// where it wrote one; or with no report of the runner, for the reason given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Acted {
    Completed(PathBuf),
    Refused(Option<PathBuf>),
    Failed(Option<PathBuf>),
    Unknown(String),
}

impl Acted {
    /// The outcome of the action's entry, with its evidence and the reason an end is unknown.
    fn entry(&self) -> (&'static str, Option<PathBuf>, Option<String>) {
        match self {
            Acted::Completed(evidence) => ("completed", Some(evidence.clone()), None),
            Acted::Refused(evidence) => ("refused", evidence.clone(), None),
            Acted::Failed(evidence) => ("failed", evidence.clone(), None),
            Acted::Unknown(reason) => ("unknown", None, Some(reason.clone())),
        }
    }
}

/// How a read of the verifier ended: it passed, with what its evidence states; it failed, with
/// what its evidence states where it wrote evidence; or no report of the runner came, for the
/// reason given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Read {
    Passed(Reading),
    Failed(Option<Reading>),
    Unknown(String),
}

/// What the verifier's evidence states: the target's revision, in a list item
/// `- revision: <value>`, and whether it found the request's change, in a list item
/// `- found: present` or `- found: absent`, where it states one of the two.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reading {
    pub evidence: PathBuf,
    pub revision: Option<String>,
    pub found: Option<String>,
}

impl Read {
    /// What the read states of the change: `present` where it passed and its evidence says so,
    /// `absent` where it failed and its evidence says so, and nothing where it is inconclusive:
    /// another status, no evidence, no such statement, or no report.
    fn states(&self) -> Option<&'static str> {
        match self {
            Read::Passed(read) if read.found.as_deref() == Some("present") => Some("present"),
            Read::Failed(Some(read)) if read.found.as_deref() == Some("absent") => Some("absent"),
            _ => None,
        }
    }
}

/// The deadline a timer serves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Deadline {
    /// The duty's: where the assignment is open there, the duty goes to the successor.
    Duty,
    /// The request's: every stage ends there.
    Request,
}

/// What reaches a record: an answer, a transfer, or the end of something it keeps open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// An answer in this name, naming this version where it names one; an answer that is no
    /// message of the present form is in nobody's name.
    Answer {
        name: Option<String>,
        authority: Option<u64>,
    },
    /// A transfer of the duty to `to` that expects the version `expect`.
    Transfer { to: String, expect: u64 },
    /// The laying of this name's instruction under this version ended as `ended` says.
    Laid {
        name: String,
        version: u64,
        ended: Laying,
    },
    /// The install of the entry `number` ended.
    Installed { number: usize, ended: Acted },
    /// The application of the entry `number` ended.
    Applied { number: usize, ended: Acted },
    /// The read of the entry `number` ended.
    Verified { number: usize, ended: Read },
    /// The reply ended: the result is written, or the reply failed for good.
    Replied { ok: bool },
    /// The timer of this deadline fired. It wakes the workflow and decides nothing: a deadline
    /// counts by the task's time.
    Due(Deadline),
    /// The resolution of the request's address ended: the holding it found, or the reason it
    /// found none and is tried no more: the file names none, or the reader refused the request.
    Resolved(Result<Holding, String>),
}

impl Event {
    /// The answer that the JSON text `input` carries: an object with a string `name` and, where
    /// it holds one, a whole-number `authority` answers in that name. The two known fields alone
    /// are read, so another field of any JSON value is passed over; any other input is an answer
    /// in nobody's name.
    pub fn answer_of(input: &[u8]) -> Event {
        type Fields = BTreeMap<String, Box<RawValue>>;
        let fields = serde_json::from_slice::<Fields>(input).unwrap_or_default();
        let field = |key: &str| {
            let raw = fields.get(key)?;
            Some(serde_json::from_str::<serde_json::Value>(raw.get()).ok())
        };
        let authority = field("authority").map(|value| value.as_ref().and_then(|v| v.as_u64()));
        let name = field("name").flatten();
        let name = name.as_ref().and_then(|name| name.as_str());
        let name = name.filter(|_| authority != Some(None)).map(str::to_owned);
        let authority = authority.flatten().filter(|_| name.is_some());
        Event::Answer { name, authority }
    }

    /// The place of an event among the events of one workflow task, which [`task`] applies in
    /// this order: the end of a laying that stands, ahead of the deadlines that the task's time
    /// reaches, so the record lists that instruction and the control is unchanged; then behind
    /// those deadlines the answers, the transfers, each in the order of its arrival, and the other
    /// ends of what the record keeps open. The workflow judges each answer and transfer in its
    /// handler, in the order the engine hands them over, and the ends behind them, which is this
    /// order where the engine hands a task's answers over ahead of its transfers.
    fn place(&self) -> u8 {
        match self {
            Event::Laid {
                ended: Laying::Laid,
                ..
            } => 0,
            Event::Answer { .. } => 1,
            Event::Transfer { .. } => 2,
            _ => 3,
        }
    }
}

/// What a record keeps open, which [`open`] names. A driver starts each once: an install, an
/// application and a read name their entry's number, so each attempt is one of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Open {
    /// The timer of `deadline`, due at `due`.
    Timer { deadline: Deadline, due: SystemTime },
    /// Lay the instruction of this name under this version.
    Lay { name: String, version: u64 },
    /// An answer is awaited: the one in the holder's name. It starts nothing.
    Answer,
    /// Resolve the request's address to its holder and successor.
    Resolve,
    /// Install this version at the target; a close's install runs inside the close's bound.
    Install {
        number: usize,
        version: u64,
        closing: bool,
    },
    /// Apply the change under this version.
    Apply { number: usize, version: u64 },
    /// Read the target by the verifier, under this version; a close's read runs inside the
    /// close's bound.
    Verify {
        number: usize,
        version: u64,
        closing: bool,
    },
    /// Write the one result.
    Reply {
        answered_by: Option<String>,
        ended: Ended,
    },
}

/// The state of the work of an open duty (D7 of the specification of scaling): what the record
/// awaits first, in this order, which is also the order of the variants: [`Record::work_state`]
/// takes the least. A closed record has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkState {
    /// An action on the target is open: the install, the application or the verification.
    Active,
    /// The runtime's own step toward the holder is owed: a laying, or the resolution of the
    /// address ahead of any holder.
    Queued,
    /// The holder's answer is awaited under an instruction that stands.
    Idle,
    /// Timers alone are open: a moving duty whose install's attempts are spent.
    Blocked,
}

/// What a duty tells the allocation of its namespace (D1 of the specification of scaling): its
/// request's id and address, its moments, its authority and its state, and the count of its
/// tells. It encodes for the engine as one JSON object, with no file, no version and no engine
/// name; a field that holds nothing is left out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    /// The request's id.
    pub request: String,
    /// The count of this duty's tells, which the workflow that sends them keeps.
    pub number: u64,
    /// The request's scope and responsibility, its address.
    pub scope: String,
    pub responsibility: String,
    /// The acceptance, from which both deadlines count.
    pub accepted_at: SystemTime,
    /// The request's deadline as a moment.
    pub closes_by: SystemTime,
    /// Who holds the duty; none while it is unassigned.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub holder: Option<String>,
    /// The authority version that stands; 1 while the duty is unassigned.
    pub authority_version: u64,
    /// Why the record took the version that stands; none while the duty is unassigned.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
    /// Whom the duty's deadline hands the duty to; none while the duty is unassigned.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub successor: Option<String>,
    /// The record's state as its read-out names it.
    pub state: String,
    /// The state of the duty's work; none where the record is closed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work_state: Option<WorkState>,
    /// Whether the duty may move: it is held, no answer counted in its present assignment and no
    /// task read its own deadline.
    pub may_move: bool,
}

/// The stage that is open, with what its state holds.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Opened {
    /// The holder's instruction under the present version is the one to lay, and `laid` tells
    /// whether it stands.
    Assignment {
        laid: bool,
    },
    Application,
    Verification,
    /// The duty ended at this stage behind an application of unknown end that no install fences,
    /// over an action open, or over an action of unknown end with no read behind it that stated
    /// the change: the close installs the next version, which no name holds, then reads, and the
    /// read fixes the result.
    Closing(Stage),
}

impl Opened {
    fn stage(&self) -> Stage {
        match self {
            Opened::Assignment { .. } => Stage::Assignment,
            Opened::Application => Stage::Application,
            Opened::Verification => Stage::Verification,
            Opened::Closing(stage) => *stage,
        }
    }
}

/// A moment of the record, which reads out as RFC 3339 in UTC to the millisecond.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Moment(SystemTime);

impl Serialize for Moment {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&rfc3339(self.0))
    }
}

/// An authority version: its holder, which the close's version leaves out, why the record took
/// it and when, and when its install returned; the first version takes no install.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct Version {
    version: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    holder: Option<String>,
    cause: &'static str,
    at: Moment,
    #[serde(skip_serializing_if = "Option::is_none")]
    installed_at: Option<Moment>,
}

/// The ending of a laying or of the resolution as an entry of `instructions`: `to`, `version`,
/// `file` and `at`, with `laid`, or `failed` and the reason, the error cut to
/// [`REASON_BYTES`]; a resolution's entry names no holder and no file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct Instruction {
    #[serde(skip_serializing_if = "Option::is_none")]
    to: Option<String>,
    version: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<PathBuf>,
    at: Moment,
    outcome: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
}

/// A working value: the most bytes of the reason of a failed laying or resolution, cut at a
/// character's boundary.
pub const REASON_BYTES: usize = 1024;

/// `reason`, cut to [`REASON_BYTES`] at the last character's boundary that stands within them.
fn cut(reason: &str) -> String {
    let mut end = reason.len().min(REASON_BYTES);
    while !reason.is_char_boundary(end) {
        end -= 1;
    }
    reason[..end].to_owned()
}

/// A laying that a task stopped naming ahead of its end: its name and version, the moment of
/// that task, the deadline that bounds its tries where that task read it, and the last error of
/// its tries where the engine ended them at that bound ahead of the task.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Unnamed {
    name: String,
    version: u64,
    at: SystemTime,
    overtaken: Option<Deadline>,
    tried: Option<String>,
}

/// How a laying ended: its file laid; or no file laid, with the last error of its tries, which
/// ended for good, or which the engine ended at the bound that the record names
/// ([`Record::bound`]), where that bound's deadline, and not the laying, ends the holder's turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Laying {
    Laid,
    Failed(String),
    Outlasted(String),
}

impl Laying {
    /// The reason of an end with no file laid.
    fn reason(&self) -> Option<&str> {
        match self {
            Laying::Laid => None,
            Laying::Failed(reason) | Laying::Outlasted(reason) => Some(reason),
        }
    }
}

/// An answer the record read: its name and the version it named where it names them, when, and
/// `counted`, or `refused` with the reason.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct Answer {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<u64>,
    at: Moment,
    verdict: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
}

/// An install, an application or a read the record opened, which the driver starts as one
/// engine attempt. Its `outcome` reads `open`, `completed`, `failed`, `refused`, or `unknown`,
/// with the `reason` no report came; `found` states what a read stated of the change and, on an
/// application, what the read behind it found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct Action {
    number: usize,
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    holder: Option<String>,
    version: u64,
    started_at: Moment,
    #[serde(skip_serializing_if = "Option::is_none")]
    ended_at: Option<Moment>,
    outcome: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    evidence: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    found: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    revision: Option<String>,
}

/// Why an entry that was open ends `unknown` by the record's own step.
const MOVED: &str = "the duty moved while it was open";
const ENDED: &str = "the duty ended while it was open";

/// The record of one update: the whole state of its control. It changes by [`transition`]
/// alone. Each moment in it other than `accepted_at` is the workflow's time at the task that
/// made the transition; the version of a request's pair takes `accepted_at`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// The accepted request, which carries its file as the workflow's input held it.
    request: Request,
    /// The workflow's start time as the engine recorded it; both deadlines count from it.
    accepted_at: SystemTime,
    /// The duty's holder: the holder of the version that stands; none under the close's, and
    /// none while the duty is unassigned.
    holder: Option<String>,
    /// Each authority version in the order the record took them; the last one stands.
    versions: Vec<Version>,
    /// Whom the duty's deadline hands the duty to; none while the duty is unassigned.
    successor: Option<String>,
    /// Whether the first task at or behind the duty's deadline over an open stage of an assigned
    /// duty has read it.
    duty_read: bool,
    /// The name whose answer counted last, once one did.
    answered_by: Option<String>,
    /// The laying the record last stopped naming ahead of its end, with the moment of the task
    /// that stopped naming it: its end in that same task, which the workflow reads behind the
    /// task's messages, still lists its entry, as a laying that stands is read first. Where that
    /// task read the deadline that bounds the laying's tries and no end came in it, the task lists
    /// the laying as failed at its own end.
    unnamed: Option<Unnamed>,
    /// The engine's end of the tries of the laying the record names, at the bound that the
    /// record names, with their last error: the task that reads that bound's deadline lists the
    /// laying with it.
    tried: Option<(String, u64, String)>,
    /// The moment of the task whose step named the present holder's laying: the acceptance, or
    /// the return of the present version's install.
    named_since: SystemTime,
    /// The stage that is open; none once the result is fixed.
    opened: Option<Opened>,
    /// Each stage that ended, with the moment it ended, in the order of the stages.
    ends: Vec<(Stage, SystemTime)>,
    /// The end of each laying and the failed resolution, in the order of those ends: a laying
    /// that laid its file or ended with none, and a resolution that found no holder. A laying
    /// whose end reaches the record behind the task that stopped naming it is left to run as an
    /// action the record no longer names, and stands in no entry.
    instructions: Vec<Instruction>,
    /// Each answer read, in the order of their reading.
    answers: Vec<Answer>,
    /// Each install, application and read opened, in order; at most one is open at a time.
    actions: Vec<Action>,
    /// The result, once it is fixed.
    result: Option<Ended>,
    /// How the reply ended, once it did.
    replied: Option<bool>,
}

impl Record {
    /// The record of `request` as the acceptance leaves it at `accepted_at`: the owner of the
    /// request's pair holds the duty under the first version, with nothing laid; a request that
    /// names no pair is unassigned until its address resolves.
    pub fn accept(request: Request, accepted_at: SystemTime) -> Record {
        let pair = request.pair().cloned();
        let mut record = Record {
            holder: None,
            versions: Vec::new(),
            successor: None,
            duty_read: false,
            opened: Some(Opened::Assignment { laid: false }),
            request,
            accepted_at,
            answered_by: None,
            unnamed: None,
            tried: None,
            named_since: accepted_at,
            ends: Vec::new(),
            instructions: Vec::new(),
            answers: Vec::new(),
            actions: Vec::new(),
            result: None,
            replied: None,
        };
        if let Some(pair) = pair {
            record.hold(pair, accepted_at);
        }
        record
    }

    /// Takes `holding` at `at` as the first version's holder and the successor: the request's
    /// pair at the acceptance, or the resolution's return.
    fn hold(&mut self, holding: Holding, at: SystemTime) {
        self.versions.push(Version {
            version: FIRST,
            holder: Some(holding.owner.clone()),
            cause: "accepted",
            at: Moment(at),
            installed_at: None,
        });
        self.holder = Some(holding.owner);
        self.successor = Some(holding.successor);
        self.named_since = at;
    }

    pub fn request(&self) -> &Request {
        &self.request
    }

    pub fn accepted_at(&self) -> SystemTime {
        self.accepted_at
    }

    /// The name whose answer counted last, once one did.
    pub fn answered_by(&self) -> Option<&str> {
        self.answered_by.as_deref()
    }

    /// Who holds the duty; nobody under the close's version, and none while it is unassigned.
    pub fn holder(&self) -> Option<&str> {
        self.holder.as_deref()
    }

    /// The stage that is open, or at which a closing duty ended; none once the result is fixed.
    pub fn stage(&self) -> Option<Stage> {
        self.opened.as_ref().map(Opened::stage)
    }

    /// Each stage that ended, with the moment of the task that ended it.
    pub fn ends(&self) -> &[(Stage, SystemTime)] {
        &self.ends
    }

    pub fn result(&self) -> Option<&Ended> {
        self.result.as_ref()
    }

    /// How the reply ended, once it did: whether the result is written.
    pub fn replied(&self) -> Option<bool> {
        self.replied
    }

    /// The record whole as one JSON object of `version` 0 in the order of the parent's table
    /// (D1), with a line's end behind it. A field that holds nothing is left out. The text is a
    /// function of the record alone, so two read-outs of one record are equal byte for byte.
    pub fn read_out(&self) -> String {
        let read = |a: &&Action| a.kind == "verify" && a.revision.is_some();
        let verified = self.actions.iter().rev().find(read);
        let out = ReadOut {
            version: VERSION,
            request: self.request.file(),
            accepted_at: Moment(self.accepted_at),
            state: self.state(),
            holder: self.holder.as_deref(),
            authority_version: self.version(),
            versions: &self.versions,
            successor: self.successor.as_deref(),
            target_revision: verified.and_then(|action| action.revision.as_deref()),
            open: open(self).iter().map(|a| self.opening(a)).collect(),
            instructions: &self.instructions,
            answers: &self.answers,
            actions: &self.actions,
            result: match (&self.result, self.replied) {
                (Some(ended), Some(true)) => {
                    let answered_by = self.answered_by.clone();
                    Some(UpdateResult::of(
                        self.request.id(),
                        answered_by,
                        ended.clone(),
                    ))
                }
                _ => None,
            },
        };
        // Every path and string of a record is UTF-8 text: the request's paths come from its
        // file's text and its path, and each evidence path from an activity's JSON value.
        let mut text = serde_json::to_string_pretty(&out).expect("the record reads as UTF-8 text");
        text.push('\n');
        text
    }

    /// An open action as the read-out states it, with the file or directory it writes.
    fn opening(&self, action: &Open) -> Opening {
        let named = |kind, name: Option<&str>, evidence| Opening {
            kind,
            deadline: None,
            due: None,
            name: name.map(str::to_owned),
            evidence,
        };
        let runs = |stage| Some(self.request.runs().join(stage));
        match action {
            Open::Timer { deadline, due } => Opening {
                deadline: Some(*deadline),
                due: Some(Moment(*due)),
                ..named("timer", None, None)
            },
            Open::Lay { name, .. } => {
                named("lay", Some(name), Some(self.request.instruction(name)))
            }
            Open::Answer => named("answer", self.holder.as_deref(), None),
            Open::Resolve => named("resolve", None, None),
            Open::Install { .. } => named("install", None, runs(INSTALL)),
            Open::Apply { .. } => named("apply", None, runs(APPLY)),
            Open::Verify { .. } => named("verify", None, runs(VERIFY)),
            Open::Reply { .. } => named("reply", None, Some(self.request.result().to_owned())),
        }
    }

    /// The record's state as its read-out names it: `closed` once the result is fixed, else
    /// `closing` while the close installs its version and reads, else `unassigned` while no one
    /// holds the duty, else `moving` while the install of the version that stands has not
    /// returned, else `held`.
    fn state(&self) -> &'static str {
        match (&self.opened, &self.holder) {
            (None, _) => "closed",
            (Some(Opened::Closing(_)), _) => "closing",
            (Some(_), None) => "unassigned",
            (Some(_), Some(_)) if self.moving() => "moving",
            (Some(_), Some(_)) => "held",
        }
    }

    /// The state of the duty's work (D7 of the specification of scaling), the first that holds of
    /// what [`open`] names: an install, an application or a verification, [`WorkState::Active`];
    /// a laying or the resolution, [`WorkState::Queued`]; the holder's answer,
    /// [`WorkState::Idle`]; timers alone, [`WorkState::Blocked`], which a moving duty whose
    /// install's attempts are spent keeps. A closed record has none, also while its reply is open.
    /// Each kind of open item has its arm, so a kind added later builds only with its own.
    pub fn work_state(&self) -> Option<WorkState> {
        let word = |item: &Open| match item {
            // An install is an action on the target, a close's among them.
            Open::Install { .. } => Some(WorkState::Active),
            // A close's read is a read as well.
            Open::Apply { .. } | Open::Verify { .. } => Some(WorkState::Active),
            Open::Lay { .. } | Open::Resolve => Some(WorkState::Queued),
            Open::Answer => Some(WorkState::Idle),
            Open::Timer { .. } => Some(WorkState::Blocked),
            // A reply stands open on a closed record alone.
            Open::Reply { .. } => None,
        };
        // A closed record has none.
        self.opened.as_ref()?;
        open(self).iter().filter_map(word).min()
    }

    /// Whether the duty may move: it is held, no answer counted in its present assignment and no
    /// task read its own deadline. It is false while the duty is moving, until the install of its
    /// version returns, while it closes, and from the task that reads that deadline on, whoever
    /// holds the duty then. A duty that a transfer took over an open application is assigned
    /// anew, so it may move again once it is held, where no task read its deadline; the answer
    /// that counted ahead of the transfer stays named for the result.
    pub fn may_move(&self) -> bool {
        let assigning = matches!(self.opened, Some(Opened::Assignment { .. }));
        self.state() == "held" && assigning && !self.duty_read
    }

    /// The summary the duty tells the allocation, as its `number`th tell: the request's id and
    /// address, the acceptance and the request's deadline, the holder, the version that stands
    /// with its cause, the successor, the state, the work state and [`Record::may_move`]. It
    /// reads the record alone.
    pub fn summary(&self, number: u64) -> Summary {
        Summary {
            request: self.request.id().to_owned(),
            number,
            scope: self.request.scope().to_owned(),
            responsibility: self.request.responsibility().to_owned(),
            accepted_at: self.accepted_at,
            closes_by: self.due(Deadline::Request),
            holder: self.holder.clone(),
            authority_version: self.version(),
            cause: self.versions.last().map(|v| v.cause.to_owned()),
            successor: self.successor.clone(),
            state: self.state().to_owned(),
            work_state: self.work_state(),
            may_move: self.may_move(),
        }
    }

    /// The authority version that stands: the last one the record took.
    pub fn version(&self) -> u64 {
        self.versions.last().map_or(FIRST, |v| v.version)
    }

    /// The due moment that bounds the engine's tries of `action`, an action of the workflow's
    /// own that the record keeps open: the duty's deadline for a laying while that deadline
    /// would hand the duty to the successor ([`Record::handoff_due`]), the request's for any
    /// other laying and for the resolution. The reply, whose equal retry counts as written, the
    /// actions on the target, each one attempt under bounds of its own, the timers and the
    /// answer have none.
    pub fn bound(&self, action: &Open) -> Option<SystemTime> {
        match action {
            Open::Lay { .. } if self.handoff_due() => Some(self.due(Deadline::Duty)),
            Open::Lay { .. } | Open::Resolve => Some(self.due(Deadline::Request)),
            Open::Install { .. }
            | Open::Apply { .. }
            | Open::Verify { .. }
            | Open::Timer { .. }
            | Open::Answer
            | Open::Reply { .. } => None,
        }
    }

    /// Whether the present version waits for its install: a transfer, the handoff or the close
    /// took it, and its install has not returned.
    fn moving(&self) -> bool {
        let version = self.versions.last();
        version.is_some_and(|v| v.version > FIRST && v.installed_at.is_none())
    }

    /// The entry that is open, where one is.
    fn open_entry(&self) -> Option<&Action> {
        self.actions.iter().find(|a| a.outcome == "open")
    }

    /// The latest application, where one started.
    fn latest_apply(&self) -> Option<&Action> {
        self.actions.iter().rev().find(|a| a.kind == "apply")
    }

    /// The latest read behind the latest application that stated the change present or
    /// absent. A read opens only once no other action is open, so each read behind an
    /// application's entry started behind its end.
    fn statement(&self) -> Option<&Action> {
        let behind = self.latest_apply()?.number;
        let after = self.actions.iter().rev().take_while(|a| a.number > behind);
        after
            .filter(|a| a.kind == "verify")
            .find(|a| a.found.is_some())
    }

    /// Whether a read is due: the latest application ended `failed` or `unknown`, and no read
    /// behind it stated the change.
    fn read_due(&self) -> bool {
        let uncertain = |a: &Action| matches!(a.outcome, "failed" | "unknown");
        self.latest_apply().is_some_and(uncertain) && self.statement().is_none()
    }

    /// How many entries of `kind` the present version opened, a read counted behind the latest
    /// application.
    fn count(&self, kind: &str) -> usize {
        let version = self.version();
        let behind = match kind {
            "verify" => self.latest_apply().map_or(0, |a| a.number),
            _ => 0,
        };
        let counted = |a: &&Action| a.kind == kind && a.version == version && a.number > behind;
        self.actions.iter().filter(counted).count()
    }

    /// What the result states of the target: the effect that the read behind the latest
    /// application stated, with its evidence, or unread.
    fn stated(&self) -> Stated {
        let read = self.statement();
        match read.map(|a| (a.found, a.evidence.clone())) {
            Some((Some("present"), Some(evidence))) => Stated::Applied(evidence),
            Some((Some("absent"), Some(evidence))) => Stated::Absent(evidence),
            _ => Stated::Unread,
        }
    }

    /// The due moment of `deadline`: the acceptance plus the request's whole seconds.
    fn due(&self, deadline: Deadline) -> SystemTime {
        let seconds = match deadline {
            Deadline::Duty => self.request.duty_deadline_seconds(),
            Deadline::Request => self.request.deadline_seconds(),
        };
        self.accepted_at + Duration::from_secs(seconds)
    }

    /// Whether a stage is open and the duty is not closing.
    fn running(&self) -> bool {
        matches!(
            self.opened,
            Some(Opened::Assignment { .. } | Opened::Application | Opened::Verification)
        )
    }

    /// Reads the deadlines that the task's time `at` reaches, in D2's order: the request's
    /// deadline ends the duty, and the duty's, read once by the first task at or behind it
    /// that finds the duty assigned, hands the duty to the successor where that task finds the
    /// assignment open and another holder than the successor. So an application that a transfer
    /// behind the duty's deadline gives way to meets no handoff. A laying that the record names
    /// and whose bound `at` reaches stops being named here, and is kept as overtaken by that
    /// deadline. A second reading at the same time
    /// changes nothing.
    fn reckon(&mut self, at: SystemTime) {
        let laying = self
            .laying()
            .filter(|(.., deadline)| at >= self.due(*deadline));
        if self.running() && at >= self.due(Deadline::Request) {
            self.fail(at);
        }
        if let (Some(holder), Some(successor)) = (&self.holder, &self.successor) {
            if self.opened.is_some() && !self.duty_read && at >= self.due(Deadline::Duty) {
                self.duty_read = true;
                let assigning = matches!(self.opened, Some(Opened::Assignment { .. }));
                if assigning && holder != successor {
                    self.raise(successor.clone(), "deadline", at);
                }
            }
        }
        if let (Some((name, version, deadline)), Some(unnamed)) = (laying, &mut self.unnamed) {
            if (&unnamed.name, unnamed.version, unnamed.at) == (&name, version, at) {
                unnamed.overtaken = Some(deadline);
            }
        }
    }

    /// The laying that the record names, its name and version with the deadline that bounds its
    /// tries ([`Record::bound`]), where it names one.
    fn laying(&self) -> Option<(String, u64, Deadline)> {
        let laying = self.opened == Some(Opened::Assignment { laid: false }) && !self.moving();
        let deadline = if self.handoff_due() {
            Deadline::Duty
        } else {
            Deadline::Request
        };
        let holder = self.holder.clone().filter(|_| laying)?;
        Some((holder, self.version(), deadline))
    }

    /// Takes the next version at `at` for `to` by `cause`, with its install open: an open
    /// application gives way to an assignment of `to`, an open assignment waits for the
    /// instruction of `to`, and an open verification reads again once the install returned.
    fn raise(&mut self, to: String, cause: &'static str, at: SystemTime) {
        self.unname(at);
        match self.opened {
            Some(Opened::Application) => self.pass(Opened::Assignment { laid: false }, at),
            Some(Opened::Assignment { .. }) => {
                self.opened = Some(Opened::Assignment { laid: false })
            }
            _ => {}
        }
        self.take(Some(to), cause, at);
    }

    /// Ends the open stage at `at` and opens `next`.
    fn pass(&mut self, next: Opened, at: SystemTime) {
        if let Some(opened) = self.opened.replace(next) {
            self.ends.push((opened.stage(), at));
        }
    }

    /// Takes the next version at `at` for `holder`, nobody for the close's, by `cause`, and opens
    /// its install. An entry that is open is left to run, and ends `unknown`.
    fn take(&mut self, holder: Option<String>, cause: &'static str, at: SystemTime) {
        self.leave_open(MOVED, at);
        self.versions.push(Version {
            version: self.version() + 1,
            holder: holder.clone(),
            cause,
            at: Moment(at),
            installed_at: None,
        });
        self.holder = holder;
        self.open_action("install", at);
    }

    /// Judges a transfer to `to` that expects `expect` in a task at `at`, behind the deadlines
    /// `at` reaches: it raises the version for `to` in the same step, or refuses with the reason
    /// [`Record::refusal`] gives and changes nothing.
    pub fn transfer(&mut self, to: &str, expect: u64, at: SystemTime) -> Result<(), String> {
        self.reckon(at);
        match self.refusal(to, expect) {
            Some(refused) => Err(refused),
            None => {
                self.raise(to.to_owned(), "transfer", at);
                Ok(())
            }
        }
    }

    /// Why the record as it stands refuses a transfer to `to` that expects `expect`, in one
    /// line, or none where it takes it: a closing duty is closed. A transfer's validator reads
    /// the record as the earlier messages of its task left it, ahead of that task's deadlines;
    /// [`Record::transfer`] reads it again behind them.
    pub fn refusal(&self, to: &str, expect: u64) -> Option<String> {
        let version = self.version();
        if !self.running() {
            Some("the duty is closed".to_owned())
        } else if self.holder.is_none() {
            Some("the duty is unassigned".to_owned())
        } else if expect != version {
            Some(format!(
                "expected version {expect}, the duty stands at version {version}"
            ))
        } else if Some(to) == self.holder.as_deref() {
            Some(format!("{to} holds the duty at version {version}"))
        } else if to.len() > MAX_NAME_BYTES {
            // The name becomes a directory of its instruction's path.
            Some(format!(
                "a name of {} bytes: expected at most {MAX_NAME_BYTES}",
                to.len()
            ))
        } else {
            check_id("to", to).err().map(|refused| refused.to_string())
        }
    }

    /// Reads an answer in `name` that names `authority` at `at`, and keeps it with its verdict.
    /// It counts where D3 and D8 let it, and then makes the application due, which [`task`]
    /// opens in the driver's step behind the task's messages; any other answer is refused with
    /// its reason and changes nothing else.
    fn judge(&mut self, name: Option<&str>, authority: Option<u64>, at: SystemTime) {
        let version = self.version();
        let first = |name: &str| {
            self.versions
                .iter()
                .find(|v| v.holder.as_deref() == Some(name))
        };
        let reason = match (&self.opened, self.holder.as_deref(), name, authority) {
            (None | Some(Opened::Closing(_)), ..) => Some("the duty is closed".to_owned()),
            (_, _, None, _) => Some(
                "the answer is no object with a string name and an optional whole-number authority"
                    .to_owned(),
            ),
            (Some(Opened::Assignment { .. }), None, ..) => {
                Some("the duty is unassigned".to_owned())
            }
            (Some(Opened::Assignment { .. }), _, Some(_), _) if self.moving() => Some(format!(
                "the duty moves to version {version}, whose install has not returned"
            )),
            (Some(Opened::Assignment { .. }), Some(holder), Some(name), _) if name != holder => {
                Some(format!("the duty is {holder}'s"))
            }
            (Some(Opened::Assignment { .. }), _, _, Some(named)) if named != version => {
                Some(format!(
                    "the answer names version {named}, and the duty stands at version {version}"
                ))
            }
            (Some(Opened::Assignment { .. }), _, Some(name), None)
                if first(name).is_some_and(|v| v.version != version) =>
            {
                Some(format!(
                    "the answer names no version, and {name} held the duty ahead of version \
                     {version}"
                ))
            }
            (Some(Opened::Assignment { .. }), ..) => None,
            (Some(_), ..) => Some("an answer counted already".to_owned()),
        };
        if reason.is_none() {
            self.unname(at);
            self.answered_by = name.map(str::to_owned);
            self.pass(Opened::Application, at);
        }
        self.answers.push(Answer {
            name: name.map(str::to_owned),
            version: authority,
            at: Moment(at),
            verdict: if reason.is_none() {
                "counted"
            } else {
                "refused"
            },
            reason,
        });
    }

    /// Keeps the laying the record names, where it names one and a task ahead of `at` named it,
    /// as the one it stops naming at `at`, unless a step of the same task stopped naming another
    /// first: that one was named at the task's start, so the workflow started it.
    fn unname(&mut self, at: SystemTime) {
        let tried = self.tried.take();
        let earlier = matches!(&self.unnamed, Some(unnamed) if unnamed.at == at);
        let started = self.named_since < at && !self.moving();
        let laying = self.opened == Some(Opened::Assignment { laid: false });
        if let (true, false, true, Some(holder)) = (laying, earlier, started, &self.holder) {
            let version = self.version();
            let own = |(name, v, _): &(String, u64, String)| name == holder && *v == version;
            self.unnamed = Some(Unnamed {
                name: holder.clone(),
                version,
                at,
                overtaken: None,
                tried: tried.filter(own).map(|(.., reason)| reason),
            });
        }
    }

    /// Lists the laying of `name`'s instruction under `version`, which ended at `at`: its file
    /// laid, or not, for `reason`.
    fn list(&mut self, name: &str, version: u64, reason: Option<&str>, at: SystemTime) {
        self.instructions.push(Instruction {
            file: Some(self.request.instruction(name)),
            to: Some(name.to_owned()),
            version,
            at: Moment(at),
            outcome: if reason.is_none() { "laid" } else { "failed" },
            reason: reason.map(cut),
        });
    }

    /// Whether a task at or behind the duty's deadline would hand the duty to the successor
    /// ahead of its messages: the assignment is open, no task read that deadline, and another
    /// than the successor holds the duty.
    pub fn handoff_due(&self) -> bool {
        matches!(self.opened, Some(Opened::Assignment { .. }))
            && !self.duty_read
            && self.holder != self.successor
    }

    /// Opens an entry of `kind` at `at` under the holder and the present version.
    fn open_action(&mut self, kind: &'static str, at: SystemTime) {
        self.actions.push(Action {
            number: self.actions.len() + 1,
            kind,
            holder: self.holder.clone(),
            version: self.version(),
            started_at: Moment(at),
            ended_at: None,
            outcome: "open",
            reason: None,
            evidence: None,
            found: None,
            revision: None,
        });
    }

    /// Ends at `at` the entry `number` of `kind` where it is open, and returns it for its end;
    /// none where it ended already or is another, so its end counts for nothing.
    fn ending(&mut self, number: usize, kind: &str, at: SystemTime) -> Option<&mut Action> {
        let open = |a: &&mut Action| a.number == number && a.kind == kind && a.outcome == "open";
        let action = self.actions.iter_mut().find(open)?;
        action.ended_at = Some(Moment(at));
        Some(action)
    }

    /// Ends each open entry at `at` as `unknown`, for `reason`: its process is left to run.
    fn leave_open(&mut self, reason: &str, at: SystemTime) {
        for action in &mut self.actions {
            if action.outcome == "open" {
                action.ended_at = Some(Moment(at));
                action.outcome = "unknown";
                action.reason = Some(reason.to_owned());
            }
        }
    }

    /// Opens the next action on the target at `at` where none is open and the duty runs: the
    /// install of the present version while it is due; else a read where one is due behind the
    /// latest application; else in the application an application, and in the verification a
    /// read. An action whose attempts under the version are spent opens no more: a spent install
    /// leaves the duty moving to the request's deadline (D4), and a spent application or read
    /// ends the duty.
    fn advance(&mut self, at: SystemTime) {
        let kind = match &self.opened {
            _ if !self.running() || self.open_entry().is_some() => return,
            _ if self.moving() => "install",
            _ if self.read_due() => "verify",
            Some(Opened::Application) if self.unfenced() => return self.fail(at),
            Some(Opened::Application) => "apply",
            Some(Opened::Verification) => "verify",
            _ => return,
        };
        if self.count(kind) < ATTEMPTS {
            self.open_action(kind, at);
        } else if kind != "install" {
            self.fail(at);
        }
    }

    /// Whether an application ended `unknown` under a version that no returned install of a
    /// later version fences: its process can still write at the target, so no further
    /// application starts behind it, and no read behind it is final until the close fences it.
    fn unfenced(&self) -> bool {
        let fenced = |a: &Action| {
            let later = |v: &Version| v.version > a.version && v.installed_at.is_some();
            self.versions.iter().any(later)
        };
        let unknown = |a: &&Action| a.kind == "apply" && a.outcome == "unknown";
        self.actions.iter().filter(unknown).any(|a| !fenced(a))
    }

    /// Ends the duty at `at` with a failure of the open stage, the application where one
    /// started under an open assignment. A failed assignment is the result at once. Else, where
    /// an application ended `unknown` with no fence above it, where an action is open, or where
    /// an install, an application or a read ended `unknown` with no read behind it that stated
    /// the change present or absent, the duty closes: the next version with no holder takes its
    /// install, and the close's read fixes the result (E2). Else the result states what the read
    /// behind the latest application stated, or unread: an earlier application of unknown end
    /// that an install fenced has a read of absent behind it, since a later application opens
    /// only behind one.
    fn fail(&mut self, at: SystemTime) {
        self.unname(at);
        let stage = match &self.opened {
            Some(Opened::Assignment { .. }) if self.latest_apply().is_some() => Stage::Application,
            Some(opened) if self.running() => opened.stage(),
            _ => return,
        };
        let stated = |e: &Action| {
            let read = |a: &&Action| a.kind == "verify" && a.number > e.number;
            self.actions.iter().filter(read).any(|a| a.found.is_some())
        };
        let unread = |e: &Action| e.outcome == "unknown" && !stated(e);
        let uncertain = self.open_entry().is_some() || self.actions.iter().any(unread);
        if stage == Stage::Assignment {
            self.fix(Err((stage, None)), at);
        } else if self.unfenced() || uncertain {
            self.pass(Opened::Closing(stage), at);
            self.leave_open(ENDED, at);
            self.take(None, "close", at);
        } else {
            let stated = self.stated();
            self.fix(Err((stage, Some(stated))), at);
        }
    }

    /// Fixes the result at `at` and ends the stage that is open, where the duty was not closing;
    /// an entry still open ends `unknown`.
    fn fix(&mut self, ended: Ended, at: SystemTime) {
        self.unname(at);
        if let Some(opened) = self.opened.take() {
            if !matches!(opened, Opened::Closing(_)) {
                self.ends.push((opened.stage(), at));
            }
            self.leave_open(ENDED, at);
            self.result = Some(ended);
        }
    }

    /// Fixes the result of a closing duty at `at`, failed at its stage with `stated`.
    fn closed(&mut self, stated: Stated, at: SystemTime) {
        if let Some(Opened::Closing(stage)) = self.opened {
            self.fix(Err((stage, Some(stated))), at);
        }
    }

    /// Reads the end of the install `number` at `at`: a return makes the duty held under its
    /// version, and opens the close's read in a close; a refusal fails the stage; any other end
    /// is retried while its attempts allow, and leaves a close unread.
    fn installed(&mut self, number: usize, ended: &Acted, at: SystemTime) {
        let Some(entry) = self.ending(number, "install", at) else {
            return;
        };
        (entry.outcome, entry.evidence, entry.reason) = ended.entry();
        let version = entry.version;
        let closing = matches!(self.opened, Some(Opened::Closing(_)));
        match ended {
            Acted::Completed(_) => {
                let installed = self.versions.iter_mut().find(|v| v.version == version);
                if let Some(installed) = installed {
                    installed.installed_at = Some(Moment(at));
                }
                if closing {
                    self.open_action("verify", at);
                } else {
                    self.named_since = at;
                }
            }
            _ if closing => self.closed(Stated::Unread, at),
            Acted::Refused(_) => self.fail(at),
            _ => {}
        }
        self.advance(at);
    }

    /// Reads the end of the application `number` at `at`: a pass opens the verification, a
    /// refusal fails the stage, and any other end leaves a read due (E1).
    fn applied(&mut self, number: usize, ended: &Acted, at: SystemTime) {
        let Some(entry) = self.ending(number, "apply", at) else {
            return;
        };
        (entry.outcome, entry.evidence, entry.reason) = ended.entry();
        match ended {
            Acted::Completed(_) => self.pass(Opened::Verification, at),
            Acted::Refused(_) => self.fail(at),
            _ => {}
        }
        self.advance(at);
    }

    /// Reads the end of the read `number` at `at`, and enters what it stated on the latest
    /// application. A close's read fixes the result. A passed verification, or a read that
    /// states the change present, completes the update; any other read lets the next action
    /// start, a further application behind one that states the change absent alone.
    fn verified(&mut self, number: usize, ended: &Read, at: SystemTime) {
        let found = ended.states();
        let Some(entry) = self.ending(number, "verify", at) else {
            return;
        };
        let (outcome, read, reason) = match ended {
            Read::Passed(read) => ("completed", Some(read), None),
            Read::Failed(read) => ("failed", read.as_ref(), None),
            Read::Unknown(reason) => ("unknown", None, Some(reason.clone())),
        };
        (entry.outcome, entry.reason, entry.found) = (outcome, reason, found);
        entry.evidence = read.map(|read| read.evidence.clone());
        entry.revision = read.and_then(|read| read.revision.clone());
        let applied = self.actions.iter_mut().rev().find(|a| a.kind == "apply");
        if let Some(applied) = applied.filter(|_| found.is_some()) {
            applied.found = found;
        }
        match (&self.opened, ended) {
            (Some(Opened::Closing(_)), _) => {
                // The close's read alone is final: one ahead of the fence can be stale.
                let stated = match (found, read) {
                    (Some("present"), Some(read)) => Stated::Applied(read.evidence.clone()),
                    (Some("absent"), Some(read)) => Stated::Absent(read.evidence.clone()),
                    _ => Stated::Unread,
                };
                self.closed(stated, at)
            }
            (Some(opened), Read::Passed(read))
                if *opened == Opened::Verification || found == Some("present") =>
            {
                self.fix(Ok(read.evidence.clone()), at)
            }
            _ => self.advance(at),
        }
    }
}

/// The read-out's object, in the order of D1's table.
#[derive(Serialize)]
struct ReadOut<'a> {
    version: u64,
    request: &'a RequestFile,
    accepted_at: Moment,
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    holder: Option<&'a str>,
    authority_version: u64,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    versions: &'a [Version],
    #[serde(skip_serializing_if = "Option::is_none")]
    successor: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    target_revision: Option<&'a str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    open: Vec<Opening>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    instructions: &'a [Instruction],
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    answers: &'a [Answer],
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    actions: &'a [Action],
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<UpdateResult>,
}

/// The request that the read-out `text` carries in its field `request`, by the request's one
/// reader. The read-out's other fields are passed over.
pub fn request_of(text: &str) -> Result<Request, super::FormatError> {
    #[derive(Deserialize)]
    struct Carried {
        request: RequestFile,
    }
    let carried: Carried = serde_json::from_str(text).map_err(super::FormatError::Json)?;
    Request::parse(carried.request)
}

/// An open action as the read-out states it.
#[derive(Serialize)]
struct Opening {
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    deadline: Option<Deadline>,
    #[serde(skip_serializing_if = "Option::is_none")]
    due: Option<Moment>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    evidence: Option<PathBuf>,
}

/// The record behind `event`, which reached it in a task at the workflow's time `at`, read behind
/// the deadlines that `at` reaches; the end of a laying that stands is read ahead of them, which
/// lists its instruction and changes no control. An answer is kept with its verdict; a refused
/// one changes nothing else. A transfer that [`Record::refusal`] takes raises the version for its
/// holder, and a refused one changes nothing. The resolution's return takes its holding under
/// the first version, or fails the assignment where it found none. Any other event the record
/// does not wait for leaves it equal: the end of a laying of another name or version than the
/// one to lay, or one laid while the duty moves, the end of an entry that is not open, a timer,
/// a second reply's end.
pub fn transition(mut record: Record, event: &Event, at: SystemTime) -> Record {
    if !matches!(
        event,
        Event::Laid {
            ended: Laying::Laid,
            ..
        }
    ) {
        record.reckon(at);
    }
    let opened = record.opened.clone();
    match (opened, event) {
        (_, Event::Answer { name, authority }) => record.judge(name.as_deref(), *authority, at),
        (_, Event::Transfer { to, expect }) => {
            let _ = record.transfer(to, *expect, at);
        }
        (
            Some(Opened::Assignment { laid: false }),
            Event::Laid {
                name,
                version,
                ended,
            },
        ) if record.holder.as_deref() == Some(name)
            && *version == record.version()
            && !record.moving() =>
        {
            match ended {
                Laying::Laid => {
                    record.list(name, *version, None, at);
                    record.opened = Some(Opened::Assignment { laid: true });
                }
                Laying::Failed(reason) => {
                    record.list(name, *version, Some(reason), at);
                    record.fail(at);
                }
                // The bound's deadline ends the holder's turn, and its task lists the laying.
                Laying::Outlasted(reason) => {
                    record.tried = Some((name.clone(), *version, reason.clone()));
                }
            }
        }
        (
            _,
            Event::Laid {
                name,
                version,
                ended,
            },
        ) if record.unnamed.as_ref().is_some_and(|unnamed| {
            (&unnamed.name, unnamed.version, unnamed.at) == (name, *version, at)
        }) =>
        {
            record.list(name, *version, ended.reason(), at);
        }
        (Some(Opened::Assignment { .. }), Event::Resolved(resolved)) if record.holder.is_none() => {
            match resolved {
                Ok(holding) => {
                    record.hold(holding.clone(), at);
                    // The duty's deadline, which an unassigned duty leaves unread, is read now.
                    record.reckon(at);
                }
                Err(reason) => {
                    record.instructions.push(Instruction {
                        to: None,
                        version: FIRST,
                        file: None,
                        at: Moment(at),
                        outcome: "failed",
                        reason: Some(cut(reason)),
                    });
                    record.fail(at);
                }
            }
        }
        (_, Event::Installed { number, ended }) => record.installed(*number, ended, at),
        (_, Event::Applied { number, ended }) => record.applied(*number, ended, at),
        (_, Event::Verified { number, ended }) => record.verified(*number, ended, at),
        (None, Event::Replied { ok }) if record.result.is_some() && record.replied.is_none() => {
            record.replied = Some(*ok);
        }
        _ => {}
    }
    // A laying ends once: its end, whichever, leaves no laying the record stopped naming.
    if let Event::Laid { name, version, .. } = event {
        let ended = |u: &Unnamed| (&u.name, u.version, u.at) == (name, *version, at);
        if record.unnamed.as_ref().is_some_and(ended) {
            record.unnamed = None;
        }
    }
    record.reckon(at);
    record
}

/// What `record` keeps open, in the order a driver starts it: while a stage is open and the
/// duty does not close, the request's timer; in the assignment of an unassigned duty, the
/// resolution alone; in any other assignment, the duty's timer until a
/// task reads the duty's deadline; the open install, application or read; in the assignment of
/// a duty that is held, the holder's laying under the present version while its instruction
/// does not stand, and the awaited answer. A closing duty keeps its install or its read open
/// alone; once the result is fixed, the reply alone until it ends; then nothing. A timer names
/// a moment the task that named it has not reached.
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
    let closing = matches!(opened, Opened::Closing(_));
    let action = record.open_entry().map(|a| {
        let (number, version) = (a.number, a.version);
        match a.kind {
            "install" => Open::Install {
                number,
                version,
                closing,
            },
            "apply" => Open::Apply { number, version },
            _ => Open::Verify {
                number,
                version,
                closing,
            },
        }
    });
    if closing {
        return action.into_iter().collect();
    }
    let timer = |deadline| Open::Timer {
        deadline,
        due: record.due(deadline),
    };
    let mut open = vec![timer(Deadline::Request)];
    if matches!(opened, Opened::Assignment { .. }) && record.holder.is_some() && !record.duty_read {
        open.push(timer(Deadline::Duty));
    }
    if matches!(opened, Opened::Assignment { .. }) && record.holder.is_none() {
        open.push(Open::Resolve);
    }
    open.extend(action);
    if let (Opened::Assignment { laid }, false, Some(name)) =
        (opened, record.moving(), &record.holder)
    {
        if !laid {
            let (name, version) = (name.clone(), record.version());
            open.push(Open::Lay { name, version });
        }
        open.push(Open::Answer);
    }
    open
}

/// The record behind the events of one workflow task, which reached it together at the
/// workflow's time `at`: each event through [`transition`] in the order [`Event`] writes for one
/// task, with the deadlines that `at` reaches read behind a laying that stands and ahead of the
/// rest. So an answer or a stage's end in a task at or behind the request's deadline counts for
/// nothing, an answer in a task at or behind the duty's deadline meets the handoff, and an end
/// comes behind the answers and transfers. A laying whose bound `at` reached, with no end of it
/// among the task's events, is listed as failed: the deadline came ahead of its end, and an end
/// behind it counts for nothing. Last, as the driver's step that starts what the record
/// names, it opens the action that is due, so an entry stands only for an action the driver
/// starts: a transfer or the duty's end in the task of an answer that made an application due
/// finds no entry of it (panel finding C21).
pub fn task(record: Record, mut events: Vec<Event>, at: SystemTime) -> Record {
    events.sort_by_key(Event::place);
    let mut record = (events.iter()).fold(record, |record, event| transition(record, event, at));
    record.reckon(at);
    let ended = |u: &Unnamed| u.at == at && (u.overtaken.is_some() || u.tried.is_some());
    if let Some(unnamed) = record.unnamed.take_if(|u| ended(u)) {
        let deadline = match unnamed.overtaken {
            Some(Deadline::Duty) => "duty's",
            _ => "request's",
        };
        let reason = format!("the {deadline} deadline came ahead of its end");
        let reason = unnamed.tried.clone().unwrap_or(reason);
        record.list(&unnamed.name, unnamed.version, Some(&reason), at);
    }
    record.advance(at);
    record
}
