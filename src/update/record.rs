//! The record of one update of a target, and the two functions over it: [`transition`] gives the
//! record behind one event at the task's time, and [`open`] names what a record keeps open.
//! Neither reads a clock, a file or an engine: the task's time is an argument. [`task`] applies
//! the events of one workflow task in their one written order, [`Record::read_out`] writes a
//! record whole as one JSON object, [`Record::read_in`] reads that text back into the record, and
//! [`safe_pause`] tells whether a record stands at a safe pause. [`Record::work_state`],
//! [`Record::may_move`] and [`Record::summary`] give what the allocation of the duty's namespace
//! reads of it, and read no clock, file or engine either.
//!
//! The rules are the parent specification's D2 to D6. A duty has an authority version, 1 at the
//! acceptance, and a holder; a transfer that expects the present version raises it by one and
//! names the holder, and the duty's deadline hands the duty to the successor by the same step,
//! once. A task reads in this order: the request's deadline and a handoff that is due, both by
//! the task's time, then the task's answers, its transfers, a cancel request, and last the ends of
//! what the record keeps open; an end of an action the record no longer names counts for nothing.
//! A cancel request is taken as the request's deadline: it fails the stage that is open, as that
//! deadline does, and changes nothing else. An
//! answer counts where the assignment is open, it is in the holder's name, and it names the
//! present version, or names none while that version is the first its name holds; any other
//! answer changes nothing beyond what the record keeps of the refused ones: the count of its
//! group and the group's last [`KEPT`] entries ([`Refused`]).
//!
//! The target admits by version (D4): a version a transfer or the handoff takes is installed at
//! the target by the applier's command ahead of anything else under it. Until that install has
//! returned the duty is moving: no instruction is laid, no answer counts and nothing else
//! starts under the version. A refusal at the target ends its entry `refused` and is never
//! retried; one under the present version fails its stage. An install whose attempts are spent
//! leaves the duty moving, with nothing started under its version, until the request's deadline
//! fails it, unless a transfer or the handoff takes a further version first.
//!
//! Each install, application and read of the verifier is one entry of the record, at most one engine
//! attempt, and the record counts them (D5): [`ATTEMPTS`] of each kind under a version, a read
//! counted behind the latest application. An entry ends once: `completed`, `refused` or
//! `failed` by the runner's report, or `unknown` where no report came, its bound passed, its
//! heartbeat missed, or the duty moved or ended while it was open, where the workflow cannot read
//! its report's details, and where its report tells no
//! end of its command's group: a run stopped at its limit or at its output's bound, or lost, and
//! an application whose
//! signal to that group was refused at its end, but for one that ended at status 3 with evidence,
//! which stays `refused`; a later end counts for
//! nothing. Behind an application that ended `failed` or `unknown`, the next action on the
//! target, once no install is due, is a read: one that states the change present completes the
//! update, one that states it absent alone lets a further application start, and an
//! inconclusive one is read again. Behind an install, an application or a read that ended
//! `failed`, the next entry of its kind opens at a due moment, [`WAITS`] behind that end, which
//! [`open`] names as a timer while no action is open; behind any other end it opens at once, and
//! so does the read behind a failed application. A further version or the result drops the
//! wait. An application of unknown end that no later version's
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
//! `instructions`, a failed one with the reason its end brought. An address that no end has
//! resolved at the deadline leaves no entry. A laying that the engine tries
//! to its bound ends in the task that reads that bound's deadline: the last error of its tries,
//! where the engine's end of them came ahead of that task or in it, gives the reason, else the
//! reason is that the deadline came ahead of its end. A cancel request over a laying lists it the
//! same way, by its own words.
//!
//! A record read in from a checkpoint is resumed by [`Record::resume`] (M3's D8): it gains one
//! application of unknown end, and the first task takes the next version once, the close's, the
//! handoff's or the resume's own for the same holder. The install and then a read that states
//! the change come ahead of all else, and a refusal of that install ends the duty with no result.
//! Until an install of that version has returned the record takes no further one: a transfer is
//! refused, a handoff waits, and the request's deadline, or a cancel request as that deadline,
//! ends the duty with no result once no install is open.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::de::{self, DeserializeOwned};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

pub(crate) use super::format::shown;
use super::format::{
    check_id, parse_rfc3339, refuse, rfc3339, Distinct, Fields, FormatError, MOMENT_FORM, VERSION,
};
use super::request::{APPLY, INSTALL, MAX_NAME_BYTES, VERIFY};
use super::{Effect, Holding, Request, RequestFile, Stage, Terms, UpdateResult};

/// How an update ended: the evidence of the verifier's read that completed it, or the failed
/// stage with what the result states of the target, which a failed assignment leaves out.
pub type Ended = Result<PathBuf, (Stage, Option<Stated>)>;

/// The authority version a duty takes at its acceptance.
const FIRST: u64 = 1;

/// A working value: how many attempts an install, an application and a read each take under
/// one version; a read counts behind the latest application.
pub const ATTEMPTS: usize = 3;

/// Working values: how long the next attempt of a kind waits behind the first of its kind that
/// ended `failed` by the runner's report, and behind the second, counted from that end.
pub const WAITS: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(2)];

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

impl Reading {
    /// Whether the evidence states the change absent, the one finding that a failed read gives.
    pub(crate) fn states_absent(&self) -> bool {
        self.found.as_deref() == Some("absent")
    }
}

impl Read {
    /// What the read states of the change: `present` where it passed and its evidence says so,
    /// `absent` where it failed and its evidence says so, and nothing where it is inconclusive:
    /// another status, no evidence, no such statement, or no report.
    fn states(&self) -> Option<&'static str> {
        match self {
            Read::Passed(read) if read.found.as_deref() == Some("present") => Some("present"),
            Read::Failed(Some(read)) if read.states_absent() => Some("absent"),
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
    /// The next attempt's on the target, behind one of its kind that ended `failed`.
    Attempt,
}

impl Deadline {
    /// The deadline's name as the read-out spells it.
    fn name(self) -> &'static str {
        match self {
            Deadline::Duty => "duty",
            Deadline::Request => "request",
            Deadline::Attempt => "attempt",
        }
    }
}

/// What reaches a record: an answer, a transfer, or the end of something it keeps open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// An answer in this name, naming this version where it names one; or, for an answer in
    /// nobody's name, the reason: it is no message of the present form, it repeats a field, or its
    /// name is longer than a holder's may be.
    Answer {
        name: Result<String, String>,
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
    /// A cancel request reached the update: the open stage fails as at the request's deadline,
    /// which waits, on a resumed duty, for the end of an install that is open. The driver hands
    /// it over in each task from the one it came in; a stage that fails takes it, once.
    Cancelled,
}

impl Event {
    /// The answer that the JSON text `input` carries: an object with a string `name` and, where
    /// it holds one, a whole-number `authority` answers in that name. The two known fields alone
    /// are read, so another field of any JSON value is passed over, repeated or not; an object
    /// that repeats a known one, one whose name holds more than `MAX_NAME_BYTES` bytes, which no
    /// holder's does, and any other input, is an answer in nobody's name.
    pub fn answer_of(input: &[u8]) -> Event {
        let read = || {
            let form = || {
                "the answer is no object with a string name and an optional whole-number authority"
                    .to_owned()
            };
            let object = serde_json::from_slice::<Distinct>(input);
            let Distinct { fields, repeated } = object.map_err(|_| form())?;
            let twice = |field: &str| repeated.iter().any(|name| name == field);
            if let Some(field) = ["name", "authority"].into_iter().find(|field| twice(field)) {
                return Err(format!("the answer repeats its {field}"));
            }
            let field = |name: &str| fields.get(name).map(|raw| raw.get());
            let name = field("name").and_then(|raw| serde_json::from_str::<String>(raw).ok());
            let authority = field("authority").map(serde_json::from_str::<u64>);
            let name = name.ok_or_else(form)?;
            let authority = authority.transpose().map_err(|_| form())?;
            match overlong(&name) {
                Some(long) => Err(format!("the answer gives {long}")),
                None => Ok((name, authority)),
            }
        };
        match read() {
            Ok((name, authority)) => Event::Answer {
                name: Ok(name),
                authority,
            },
            Err(nobody) => Event::Answer {
                name: Err(nobody),
                authority: None,
            },
        }
    }

    /// The place of an event among the events of one workflow task, which [`task`] applies in
    /// this order: the end of a laying that stands, ahead of the deadlines that the task's time
    /// reaches, so the record lists that instruction and the control is unchanged; then behind
    /// those deadlines the answers, the transfers, each in the order of its arrival, a cancel
    /// request, and the other ends of what the record keeps open. The workflow judges each answer
    /// and transfer in its handler, in the order the engine hands them over, and a cancel request
    /// and the ends behind them, which is this order where the engine hands a task's answers over
    /// ahead of its transfers.
    fn place(&self) -> u8 {
        match self {
            Event::Laid {
                ended: Laying::Laid,
                ..
            } => 0,
            Event::Answer { .. } => 1,
            Event::Transfer { .. } => 2,
            Event::Cancelled => 3,
            _ => 4,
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
    /// Timers alone are open: a moving duty whose install's attempts are spent, or a duty that
    /// waits for its next attempt on the target behind a failed one.
    Blocked,
}

/// What a duty tells the allocation of its namespace (D1 of the specification of scaling): its
/// request's id and address, its moments, its authority and its state, and the count of its
/// tells. It encodes for the engine as one JSON object, with no file, no version and no engine
/// name; a field that holds nothing is left out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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

/// A moment is read back in the one form it reads out in.
impl<'de> Deserialize<'de> for Moment {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        parse_rfc3339(&text).map(Moment).ok_or_else(|| {
            de::Error::custom(format!(
                "expected a time of the form {MOMENT_FORM}, found {text:?}"
            ))
        })
    }
}

/// A word of a record's entry, from a fixed list. The alias keeps serde from reading the field
/// as a borrow of the text, which a `&'static str` field would ask of every read-in.
type Word = &'static str;

/// Reads a string of a record's entry that is one of `names`.
fn one_of<'de, D: Deserializer<'de>>(deserializer: D, names: &[Word]) -> Result<Word, D::Error> {
    let text = String::deserialize(deserializer)?;
    let known = names.iter().find(|name| **name == text).copied();
    known.ok_or_else(|| de::Error::custom(format!("expected one of {names:?}, found {text:?}")))
}

fn cause<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Word, D::Error> {
    one_of(
        deserializer,
        &["accepted", "transfer", "deadline", "close", "resume"],
    )
}

fn verdict<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Word, D::Error> {
    one_of(deserializer, &["counted", "refused"])
}

fn kind<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Word, D::Error> {
    one_of(deserializer, &["install", "apply", "verify"])
}

fn outcome<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Word, D::Error> {
    one_of(
        deserializer,
        &["open", "completed", "failed", "refused", "unknown"],
    )
}

fn laying<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Word, D::Error> {
    one_of(deserializer, &["laid", "failed"])
}

fn found<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Word>, D::Error> {
    one_of(deserializer, &["present", "absent"]).map(Some)
}

/// An authority version: its holder, which the close's version leaves out, why the record took
/// it and when, and when its install returned; the first version takes no install.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Version {
    version: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    holder: Option<String>,
    #[serde(deserialize_with = "cause")]
    cause: Word,
    at: Moment,
    #[serde(skip_serializing_if = "Option::is_none")]
    installed_at: Option<Moment>,
}

/// The ending of a laying or of the resolution as an entry of `instructions`: `to`, `version`,
/// `file` and `at`, with `laid`, or `failed` and the reason, the error cut to
/// [`REASON_BYTES`]; a resolution's entry names no holder and no file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Instruction {
    #[serde(skip_serializing_if = "Option::is_none")]
    to: Option<String>,
    version: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<PathBuf>,
    at: Moment,
    #[serde(deserialize_with = "laying")]
    outcome: Word,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
}

/// A working value: the most bytes of the reason of a failed laying or resolution, cut at a
/// character's boundary.
pub const REASON_BYTES: usize = 1024;

/// `reason`, cut to [`REASON_BYTES`] at the last character's boundary that stands within them.
pub(super) fn cut(reason: &str) -> String {
    let mut end = reason.len().min(REASON_BYTES);
    while !reason.is_char_boundary(end) {
        end -= 1;
    }
    reason[..end].to_owned()
}

/// A laying that a task stopped naming ahead of its end: its name and version, the moment of
/// that task, what ended its tries where that task read it, the deadline that bounds them or a
/// cancel request, and the last error of
/// its tries where the engine ended them at that bound ahead of the task.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Unnamed {
    name: String,
    version: u64,
    at: SystemTime,
    overtaken: Option<&'static str>,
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

/// An answer the record read: its name and the version it named where it is in a name and named
/// one, when, and `counted`, or `refused` with the reason.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<u64>,
    at: Moment,
    #[serde(deserialize_with = "verdict")]
    verdict: Word,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
    /// Whether its name has a group of its own by [`Record::own`], which tells it for good. It is
    /// not read out: [`Record::read_in`] tells it again from the versions.
    #[serde(skip)]
    held: bool,
}

impl Answer {
    /// The group of a refused answer: its name's own where the name held the duty, else none,
    /// the group of all others.
    fn group(&self) -> Option<&str> {
        self.name.as_deref().filter(|_| self.held)
    }
}

/// A working value: how many refused answers of one group the record keeps, the last ones.
pub const KEPT: u64 = 3;

/// The count of the refused answers that the record read, by their groups: one for each name that
/// [`Record::own`] gives a group of its own, and one for all others. A count at its largest value,
/// from which a record read in can go on, means at least so many.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Refused {
    held: BTreeMap<String, u64>,
    others: u64,
}

/// The counts of [`Refused`] that the read-out states, each from its group's first dropped entry
/// on.
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Counts {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    held: Vec<Count>,
    #[serde(skip_serializing_if = "Option::is_none")]
    others: Option<u64>,
}

/// The count of the refused answers in the name of one that held the duty.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Count {
    name: String,
    count: u64,
}

impl Refused {
    /// The count of `group`, from 0 where none stands yet.
    fn of(&mut self, group: Option<&str>) -> &mut u64 {
        match group {
            Some(name) => self.held.entry(name.to_owned()).or_default(),
            None => &mut self.others,
        }
    }

    /// The counts that the read-out states, those above [`KEPT`], or none: the names in the order
    /// of the first of `versions` that names each as holder.
    fn stated(&self, versions: &[Version]) -> Option<Counts> {
        let mut stated = Counts {
            held: Vec::new(),
            others: Some(self.others).filter(|count| *count > KEPT),
        };
        for name in versions.iter().filter_map(|v| v.holder.as_ref()) {
            let count = self.held.get(name).filter(|count| **count > KEPT);
            let listed = stated.held.iter().any(|row| row.name == *name);
            if let (Some(&count), false) = (count, listed) {
                let name = name.clone();
                stated.held.push(Count { name, count });
            }
        }
        (stated.others.is_some() || !stated.held.is_empty()).then_some(stated)
    }
}

/// An install, an application or a read that the record opened. Its `outcome` reads `open`,
/// `completed`, `failed`, `refused`, or `unknown`,
/// with the `reason` its end is not known; `found` states what a read stated of the change and, on an
/// application, what the read behind it found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Action {
    number: usize,
    #[serde(deserialize_with = "kind")]
    kind: Word,
    #[serde(skip_serializing_if = "Option::is_none")]
    holder: Option<String>,
    version: u64,
    started_at: Moment,
    #[serde(skip_serializing_if = "Option::is_none")]
    ended_at: Option<Moment>,
    #[serde(deserialize_with = "outcome")]
    outcome: Word,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    evidence: Option<PathBuf>,
    #[serde(
        default,
        deserialize_with = "found",
        skip_serializing_if = "Option::is_none"
    )]
    found: Option<Word>,
    #[serde(skip_serializing_if = "Option::is_none")]
    revision: Option<String>,
}

impl Action {
    /// Whether this is the application that a resume entered for the installation it left. An
    /// install or a read that ends `unknown` with the same text is none.
    fn left(&self) -> bool {
        self.kind == "apply" && self.reason.as_deref() == Some(LEFT)
    }
}

/// The entries of one kind that a version counted up to a place of `actions`: their count, how
/// many of them ended `failed`, and the last one.
#[derive(Clone, Copy, Default)]
struct Attempts<'a> {
    count: usize,
    failed: usize,
    last: Option<&'a Action>,
}

/// Why an entry that was open ends `unknown` by the record's own step.
const MOVED: &str = "the duty moved while it was open";
const ENDED: &str = "the duty ended while it was open";
/// Why the application that a resume enters for the installation it left reads `unknown`: the
/// time between the export and the resume's install, in which that installation could apply.
const LEFT: &str = "the installation that the duty left may have run it";

/// The resume that started the workflow a record is driven by, as the record shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resumed {
    /// The authority version that the resume raised.
    pub version: u64,
    /// The resumed workflow's start time as the engine recorded it.
    pub started_at: SystemTime,
    /// Whether the first completed install after the resume carries `version`.
    pub installed: bool,
    /// The version of the first refused install after the resume, while none has completed.
    pub refused: Option<u64>,
}

/// The record of one update: the whole state of its control. It changes by [`transition`]
/// alone. Each moment in it other than `accepted_at` is the workflow's time at the task that
/// made the transition; the version of a request's pair takes `accepted_at`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// The accepted request, which carries its file as the workflow's input held it.
    request: Request,
    /// The start time of the duty's first workflow as the engine recorded it; both deadlines
    /// count from it.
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
    /// task read the deadline that bounds the laying's tries, or a cancel request, and no end came
    /// in it, the task lists the laying as failed at its own end.
    unnamed: Option<Unnamed>,
    /// The engine's end of the tries of the laying the record names, at the bound that the
    /// record names, with their last error: the task that reads that bound's deadline lists the
    /// laying with it.
    tried: Option<(String, u64, String)>,
    /// The entries of `actions` at the end of the last task, whose step started each of them: one
    /// behind them is of the task under way, and no driver has started it.
    driven: usize,
    /// The moment of the task whose step named the present holder's laying: the acceptance for a
    /// request's pair, the resolution's return for an address, or the return of the present
    /// version's install; a version under install names none, so a moving duty keeps the one
    /// before. Behind a resume it stays that return, though the laying is named from the task of
    /// the read that settles the resume's application.
    named_since: SystemTime,
    /// The stage that is open; none once the result is fixed.
    opened: Option<Opened>,
    /// Each stage that ended, with the moment it ended, in the order of the stages.
    ends: Vec<(Stage, SystemTime)>,
    /// The end of each laying and the failed resolution, in the order of those ends: a laying
    /// that laid its file or ended with none, and a resolution that found no holder. A laying
    /// whose end reaches the record behind the task that stopped naming it, which the workflow
    /// cancels, stands in no entry.
    instructions: Vec<Instruction>,
    /// Each answer that counted and the last [`KEPT`] refused ones of each group, in the order of
    /// their reading.
    answers: Vec<Answer>,
    /// How many answers of each group were refused.
    refused: Refused,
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
    /// names no pair is unassigned until its address resolves. It refuses by `deadline_seconds`
    /// an acceptance whose request's deadline, with the longest of [`WAITS`] behind it, is no
    /// moment that the system's time holds, so each deadline of a record and each due moment of a
    /// next attempt is one.
    pub fn accept(request: Request, accepted_at: SystemTime) -> Result<Record, FormatError> {
        let longest = WAITS.into_iter().max().unwrap_or_default();
        let last = Duration::from_secs(request.deadline_seconds()) + longest;
        if accepted_at.checked_add(last).is_none() {
            let problem = "expected a deadline that is a moment of the system's time";
            return Err(refuse("deadline_seconds", problem));
        }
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
            driven: 0,
            named_since: accepted_at,
            ends: Vec::new(),
            instructions: Vec::new(),
            answers: Vec::new(),
            refused: Refused::default(),
            actions: Vec::new(),
            result: None,
            replied: None,
        };
        if let Some(pair) = pair {
            record.hold(pair, accepted_at);
        }
        Ok(record)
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

    /// How the reply ended, once it did: whether it succeeded. A reply that failed does
    /// not say that no result stands: a try whose sync failed behind the result's link leaves the
    /// whole file at its path.
    pub fn replied(&self) -> Option<bool> {
        self.replied
    }

    /// The target's revision as the latest read that stated one read it; none ahead of the first.
    pub fn target_revision(&self) -> Option<&str> {
        let read = |a: &&Action| a.kind == "verify" && a.revision.is_some();
        let verified = self.actions.iter().rev().find(read);
        verified.and_then(|action| action.revision.as_deref())
    }

    /// The last moment the record shows it reached: the acceptance's, the latest of its entries',
    /// and the duty's deadline where an open, held assignment has read it, which raises no version
    /// where the successor holds the duty. A timer's due moment counts for nothing while the timer
    /// stands, and the moments the record does not state, such as a reply's end, are not shown.
    pub fn last_moment(&self) -> SystemTime {
        let versions = self.versions.iter().map(|v| v.at);
        let instructions = self.instructions.iter().map(|i| i.at);
        let answers = self.answers.iter().map(|a| a.at);
        let actions = (self.actions.iter()).flat_map(|a| [Some(a.started_at), a.ended_at]);
        let assigning = matches!(self.opened, Some(Opened::Assignment { .. }));
        let read = (assigning && self.holder.is_some() && self.duty_read)
            .then(|| Moment(self.due(Deadline::Duty)));
        let entries = versions
            .chain(instructions)
            .chain(answers)
            .chain(actions.flatten())
            .chain(read);
        entries.fold(self.accepted_at, |last, Moment(at)| last.max(at))
    }

    /// The files the record names, each path once as text, in the read-out's order: the file of
    /// each entry of `instructions` that reads `laid`, then the evidence of each entry of
    /// `actions` that states one. A failed entry's file, which the record saw no laying lay, can
    /// stand as another's, as that laying's own once it ran on, or not at all, and is none of them.
    pub fn files(&self) -> Vec<&Path> {
        let laid = self.instructions.iter().filter(|i| i.outcome == "laid");
        let instructions = laid.filter_map(|i| i.file.as_deref());
        let evidence = self.actions.iter().filter_map(|a| a.evidence.as_deref());
        let mut files: Vec<&Path> = Vec::new();
        for path in instructions.chain(evidence) {
            if !files
                .iter()
                .any(|named| named.as_os_str() == path.as_os_str())
            {
                files.push(path);
            }
        }
        files
    }

    /// An item that the record keeps open in words, as the read-out states it: its kind, then its
    /// deadline and due moment, its name, and the file or directory it writes.
    pub fn describe(&self, item: &Open) -> String {
        let opening = self.opening(item);
        let mut words = vec![opening.kind.to_owned()];
        words.extend(opening.deadline.map(|deadline| deadline.name().to_owned()));
        words.extend(opening.due.map(|due| rfc3339(due.0)));
        words.extend(opening.name);
        words.extend(opening.evidence.map(|path| path.display().to_string()));
        words.join(" ")
    }

    /// The record whose read-out is `text`, else a refusal (the parent's D3). It takes each entry
    /// in by the shape that writes it out, and rebuilds what the read-out leaves out from the
    /// read-out's own fields: the holder from the last entry of `versions`, none where no version
    /// stands or the close's stands, the open stage from `state` and the entries (the close at
    /// the stage the latest application left, the verification behind a passed application, the
    /// application behind the answer that counted under the present version, else the assignment
    /// with the instruction that stands for the holder under the present version), whether a
    /// task read the duty's deadline from the duty's timer in `open`, the name whose answer
    /// counted last from `answers`, and the result from the entries by the writer's own rules.
    /// It checks no derived field by itself: the record it builds must read out equal to `text`
    /// byte for byte, else `text` is refused with the line and the member where the two first
    /// differ. Beside that comparison it refuses a text that is not one JSON object of `version`
    /// 0, a member or an entry's field of another name, a word or a moment of another form, or a
    /// request its reader refuses, or one with the member `left_out`, whose lists are not whole,
    /// and it holds the entries to one another, each refusal by its
    /// field, as `docs/MIGRATION.md` states them one by one: `versions` to the first holding and
    /// then the next number by a transfer to a name that a transfer takes, by the duty's
    /// deadline to the successor, by a resume to the same holder, or, last, by the close with no
    /// holder, at moments that follow
    /// one another, with each later one's install's return between its step and the next; each
    /// instruction to a version its name held at its moment behind that return and to the
    /// request's file for that name, as text; each answer's name to a holder's bound; each group of
    /// refused answers to its last [`KEPT`], and its count to those; each counted
    /// answer to a version that stood at its
    /// moment behind that return, under the version it counts under, a later one under a later
    /// version; `state` to the close's version; the actions to those answers, to each other, one
    /// open at a time, to that line of versions, to their counts of attempts, to the installs'
    /// returns and to what each wrote and found, but for the application that a resume enters,
    /// which stands under no answer ahead of its version's install; and a held assignment's duty's
    /// timer to the
    /// versions and to the moments of its entries. A moment of the request's deadline's own
    /// millisecond reads in, since the form cannot tell it from one just ahead of a deadline
    /// that falls inside that millisecond.
    /// The result of a reply not yet written is rebuilt and never read out, so the comparison
    /// does not hold it.
    ///
    /// The rule has four limits. It cannot tell the read-out of one state from an edit that
    /// gives the read-out of another: the text of a pending reply with its one open item taken
    /// out is the text of a spent one. The moments of the stages' ends, which the read-out does
    /// not state, are filled where the entries' moments give them: the answer that counted, a
    /// passed or refused application's end, the end of an install that the target refused, which
    /// closes its stage, and the end of a verification that closed a duty behind a passed
    /// application; an end that a version, the request's deadline, a close or a failed laying
    /// made is left out. What one task alone
    /// reads is not stated either: the laying that the record stopped naming in its last task
    /// comes back as none, the moment that named the present laying as that of the last version
    /// whose step, the first's, or whose install, a later one's, returned, and, behind the
    /// assignment, the reading of the duty's deadline as
    /// whether a version by the deadline stands. And every moment comes back to the
    /// millisecond.
    pub fn read_in(text: &str) -> Result<Record, FormatError> {
        let mut fields = Fields::parse(text.as_bytes())?;
        if fields.take::<Value>("left_out")?.is_some() {
            let problem = "a checkpoint needs the whole record, and this read-out leaves out the \
                           oldest entries of its lists to stand under its cap";
            return Err(refuse("left_out", problem));
        }
        let request = Request::parse(fields.require("request")?)
            .map_err(|e| refuse("request", e.to_string()))?;
        let Moment(accepted_at) = fields.require("accepted_at")?;
        let state = fields.string("state")?;
        let versions: Vec<Version> = listed(&mut fields, "versions")?;
        let successor: Option<String> = fields.take("successor")?;
        // The first version is the holding's, by the one step that takes it: the request's pair
        // at the acceptance, or, for a request that names none, what the resolution of its
        // address returned, at that moment, under the pair's rules. A transfer, the duty's
        // deadline or the close makes each later version, which takes the next number.
        let mut record = Record::accept(request, accepted_at)?;
        let resolved = (record.request.pair(), versions.first(), successor);
        if let (None, Some(first), Some(successor)) = resolved {
            let (owner, at) = (first.holder.clone().unwrap_or_default(), first.at.0);
            let holding = Holding { owner, successor };
            holding.check().map_err(|e| match e.field() {
                Some("owner") => refuse("versions", format!("the first holder: {e}")),
                _ => e,
            })?;
            record.hold(holding, at);
        }
        let (duty, close) = (record.due(Deadline::Duty), record.due(Deadline::Request));
        // Each later version is another name's, at no moment ahead of the one before and none
        // behind the request's deadline, which ends the duty; the deadline's is the successor's,
        // at or behind the duty's deadline, and once; a transfer's is a name that a transfer
        // takes. The close's names nobody and stands last, at the moment the duty ended.
        let raised = |(n, (entry, before)): (usize, (&Version, &Version))| {
            let closing = entry.cause == "close";
            let moment = before.at.0 <= entry.at.0 && (closing || entry.at.0 <= close);
            let holder = match entry.holder {
                None => closing && n + 2 == versions.len(),
                // A resume alone keeps the holder.
                Some(_) => !closing && (entry.cause == "resume") == (entry.holder == before.holder),
            };
            let handed =
                entry.cause != "deadline" || record.successor == entry.holder && duty <= entry.at.0;
            let nameable = |name: &String| unnameable(name).is_none();
            let named = entry.cause != "transfer" || entry.holder.as_ref().is_some_and(nameable);
            entry.cause != "accepted"
                && named
                && before.version.checked_add(1) == Some(entry.version)
                && holder
                && moment
                && handed
        };
        // The first version takes no install; a later one's install returned, where it did, at
        // no moment ahead of the version's step, none behind the request's deadline but the
        // close's, and ahead of the next version's step, behind which its return counts for
        // nothing (issue 29).
        let installed = |(n, entry): (usize, &Version)| {
            let next = versions.get(n + 1).map(|next| next.at.0);
            entry.installed_at.is_none_or(|Moment(at)| {
                // The close waits for the return of a resume's install; the actions tell which.
                let bound = entry.cause == "close" || at <= close || next == Some(at);
                n > 0 && entry.at.0 <= at && bound && next.is_none_or(|next| at <= next)
            })
        };
        let mut later = versions.iter().skip(1).zip(&versions).enumerate();
        let first = versions.first();
        let taken = first.is_none_or(|first| accepted_at <= first.at.0 && first.at.0 <= close);
        let handoffs = versions.iter().filter(|v| v.cause == "deadline").count();
        if first != record.versions.first()
            || !taken
            || handoffs > 1
            || !later.all(raised)
            || !versions.iter().enumerate().all(installed)
        {
            let problem = "expected the first version of the request's pair at the acceptance, or \
                of its address's resolution beside the successor, then each next one by a \
                transfer to another name that a transfer takes or by the duty's deadline to the \
                successor, once and at or behind that deadline, each at no moment ahead of the one \
                before and none behind the request's deadline, or, last, the close's with no \
                holder, and an install's return on a later version alone, at or behind its step \
                and ahead of the next one's";
            return Err(refuse("versions", problem));
        }
        // The moment that named the present laying: the first version's step, or the return of
        // a later version's install, the close's aside; a version whose install has not returned
        // names none, so a moving duty keeps the one before.
        let named = |v: &Version| match v.version {
            FIRST => Some(v.at.0),
            _ if v.cause == "close" => None,
            _ => v.installed_at.map(|Moment(at)| at),
        };
        record.named_since = versions.iter().rev().find_map(named).unwrap_or(accepted_at);
        let last = versions.last();
        record.holder = last.and_then(|last| last.holder.clone());
        record.versions = versions;
        let version = record.version();
        let closer = record.versions.iter().find(|v| v.cause == "close");
        // The duty is closing from the close's step until the close's read or its install's end
        // fixes the result, and no other duty names the close's version.
        if (state == "closing") != (closer.is_some() && state != "closed") {
            let problem = "expected `closing` exactly where the close's version stands and the \
                duty is not closed";
            return Err(refuse("state", problem));
        }
        let open: Vec<Value> = listed(&mut fields, "open")?;
        let instructions: Vec<Instruction> = listed(&mut fields, "instructions")?;
        let mut answers: Vec<Answer> = listed(&mut fields, "answers")?;
        let counts: Counts = fields.take("refused")?.unwrap_or_default();
        let actions: Vec<Action> = listed(&mut fields, "actions")?;
        let written = fields.take::<Value>("result")?.is_some();
        // What the record derives and the comparison below holds to the record it builds.
        for derived in ["holder", "authority_version", "target_revision"] {
            fields.take::<Value>(derived)?;
        }
        fields.finish()?;
        // A version admits an instruction or an answer at a moment behind its install's return;
        // the first takes none.
        let admits = |v: &Version, at: SystemTime| {
            v.version == FIRST || v.installed_at.is_some_and(|Moment(i)| i <= at)
        };
        // The numbers of `versions` run from the first by one, so a version stands at the place
        // that its number gives, and a number outside the list finds none.
        let version_of = |number: u64| {
            let place = usize::try_from(number.checked_sub(FIRST)?).ok()?;
            record.versions.get(place)
        };
        // A version stood from its step to the next one's, so two stand at the moment of a step
        // that took the second, and three where one moment took two.
        let stood = |v: &Version, at: SystemTime| {
            v.at.0 <= at && version_of(v.version + 1).is_none_or(|next| at <= next.at.0)
        };
        // An instruction is laid for the holder of the version it states while that version
        // stands and its install has returned, so none stands for a name ahead of the step that
        // hands it the duty, and a laying that ends behind the next version's step is listed
        // nowhere.
        let unheld = |laid: &&Instruction| {
            let at = laid.at.0;
            let held = |v: &Version| v.holder == laid.to && stood(v, at) && admits(v, at);
            laid.to.is_some() && !version_of(laid.version).is_some_and(held)
        };
        if let Some(laid) = instructions.iter().find(unheld) {
            let problem = format!(
                "an instruction to {:?} under version {}, which that name did not hold at its \
                 moment with its install returned",
                laid.to.as_deref().unwrap_or_default(),
                laid.version
            );
            return Err(refuse("instructions", problem));
        }
        // A laying's entry names the request's file for its name, which the laying writes,
        // compared as text, as the checkpoint's paths are; a resolution's names neither, under
        // the first version of a request with no pair whose address no holder took.
        let misfiled = |laid: &&Instruction| match (&laid.to, &laid.file) {
            (Some(to), Some(file)) => {
                file.as_os_str() != record.request.instruction(to).as_os_str()
            }
            (None, None) => {
                let unresolved = record.request.pair().is_none() && record.versions.is_empty();
                laid.version != FIRST || laid.outcome != "failed" || !unresolved
            }
            _ => true,
        };
        if let Some(laid) = instructions.iter().find(misfiled) {
            let problem = match (&laid.to, &laid.file) {
                (Some(to), Some(file)) => format!(
                    "an instruction to {to:?} of the file {}, where the request's for that name \
                     is {}",
                    file.display(),
                    record.request.instruction(to).display()
                ),
                _ => format!(
                    "an entry to {:?} of the file {:?}, where a laying's names the request's \
                     file for its name and a resolution's, under version 1 of an unresolved \
                     address, neither",
                    laid.to, laid.file,
                ),
            };
            return Err(refuse("instructions", problem));
        }
        // A failed entry carries its reason, cut to its bound, and a laid one none.
        let unreasoned = |laid: &&Instruction| {
            let cut = laid
                .reason
                .as_deref()
                .is_some_and(|r| r.len() > REASON_BYTES);
            (laid.outcome == "failed") != laid.reason.is_some() || cut
        };
        if let Some(laid) = instructions.iter().find(unreasoned) {
            let problem = format!(
                "an entry {} with the reason {:?}, where a failed one holds a reason of at most \
                 {REASON_BYTES} bytes and a laid one none",
                laid.outcome, laid.reason
            );
            return Err(refuse("instructions", problem));
        }
        let kinds: Vec<&str> = open
            .iter()
            .filter_map(|item| item["kind"].as_str())
            .collect();
        // The record keeps no answer in a longer name than a holder's may be.
        let named = answers.iter().filter_map(|answer| answer.name.as_deref());
        if let Some(long) = named.filter_map(overlong).next() {
            return Err(refuse("answers", format!("an answer in {long}")));
        }
        // The first version that each name held: collected from the last one on, the first stays.
        let first_held: HashMap<&str, &Version> = (record.versions.iter().rev())
            .filter_map(|v| Some((v.holder.as_deref()?, v)))
            .collect();
        let first_of = |name: Option<&str>| first_held.get(name?).copied();
        // An answer's group is told by the step's own rule, which reads what the text prints. The
        // name's first version alone gives what each would: a text that the read-in takes holds no
        // later version at an earlier moment.
        let paired = record.request.pair().is_some();
        for answer in &mut answers {
            let name = answer.name.as_deref();
            let first = first_of(name).map_or(&[][..], std::slice::from_ref);
            answer.held = grouped(first, paired, name, answer.at);
        }
        // Each group lists its last refused answers, `KEPT` of them beside a count and else all.
        let mut refused = Refused::default();
        for answer in answers.iter().filter(|a| a.verdict == "refused") {
            *refused.of(answer.group()) += 1;
        }
        if refused.others > KEPT || refused.held.values().any(|count| *count > KEPT) {
            let problem = format!(
                "more than the last {KEPT} refused answers of one group, as a build ahead of their \
                 counts lists them: export the update again under this build"
            );
            return Err(refuse("answers", problem));
        }
        // A second count of a name finds the first in the place of its entries' number.
        let held = counts.held.iter().map(|row| (Some(&*row.name), row.count));
        let mut stated = held.chain(counts.others.map(|count| (None, count)));
        if stated.any(|(group, count)| std::mem::replace(refused.of(group), count) != KEPT) {
            let problem = format!(
                "expected each count once and beside the last {KEPT} refused answers of its group"
            );
            return Err(refuse("refused", problem));
        }
        let counted: Vec<&Answer> = answers.iter().filter(|a| a.verdict == "counted").collect();
        // The version an answer counts under: the one it names, or the first its name held.
        let effective = |answer: &Answer| {
            let first = first_of(answer.name.as_deref());
            answer.version.or(first.map(|v| v.version))
        };
        // An answer counts in the name of a version that stood at its moment with its install
        // returned, none behind the request's deadline, naming that version, or none where it is
        // the first its name holds. A later one counts only behind a version that gave the stage
        // back to the assignment, so the versions they count under rise; and the duty's deadline
        // hands the duty over ahead of each one behind that deadline's millisecond, which can
        // hold an answer ahead of the deadline, and ahead of one that no transfer between them
        // gave back to the assignment.
        let counts = |answer: &Answer| {
            let at = answer.at.0;
            let by = |v: &Version| {
                answer.name.is_some() && answer.name == v.holder && stood(v, at) && admits(v, at)
            };
            at <= close && effective(answer).and_then(version_of).is_some_and(by)
        };
        let handed_at = record.versions.iter().find(|v| v.cause == "deadline");
        // A duty of 0 seconds is due at the acceptance itself, so its deadline's millisecond
        // holds no moment ahead of it (the second read's second fault).
        let instant = record.request.duty_deadline_seconds() == 0;
        let late = |answer: &Answer| {
            handed_at.is_some_and(|v| {
                let ahead = effective(answer).is_some_and(|counted| counted < v.version);
                let behind = duty < answer.at.0 || instant && duty == answer.at.0;
                ahead && (behind || effective(answer) == Some(v.version - 1))
            })
        };
        let rising = counted
            .windows(2)
            .all(|pair| effective(pair[0]) < effective(pair[1]));
        if !rising || counted.iter().any(|answer| late(answer) || !counts(answer)) {
            let problem = "expected each counted answer in the name of a version that stood at \
                its moment with its install returned, naming that version or none where it is \
                the first its name holds, under a later version than the one before, behind the \
                duty's deadline's handoff where it reaches it, and none behind the request's \
                deadline";
            return Err(refuse("answers", problem));
        }
        // Each moment the entries state, each a task's, in their order; a resume's application
        // stands at its workflow's start, which no task read the deadlines at.
        let acted = (actions.iter())
            .filter(|a| !a.left())
            .flat_map(|a| [Some(a.started_at), a.ended_at]);
        let mut stated: Vec<SystemTime> = (record.versions.iter())
            .flat_map(|v| [Some(v.at), v.installed_at])
            .chain(acted)
            .flatten()
            .chain(instructions.iter().map(|i| i.at))
            .chain(answers.iter().map(|a| a.at))
            .map(|Moment(at)| at)
            .collect();
        stated.sort_unstable();
        // The duty's deadline hands the duty over in the first task at or behind it that finds
        // the duty held, so no task of a held duty stands behind that deadline's millisecond and
        // ahead of the handoff's; one of the handoff's own millisecond may stand ahead of it, but
        // no transfer ahead of it in the line of versions, whose task read the deadline first.
        // While the version a resume raised waits for its install's return, no deadline is read.
        // The mark alone tells that version here: its cause is held in the walk of the actions below.
        let held_from = record.versions.first().map_or(accepted_at, |v| v.at.0);
        let resumed: HashSet<u64> = (actions.iter().filter(|a| a.left()))
            .filter_map(|a| a.version.checked_add(1))
            .collect();
        let by_resume = |version: u64| resumed.contains(&version);
        // An install returned at or ahead of the next version's step, so of the versions taken
        // ahead of a moment the last one alone can wait at it.
        let waits = |at: SystemTime| {
            let taken = record.versions.partition_point(|v| v.at.0 < at);
            let last = taken.checked_sub(1).map(|place| &record.versions[place]);
            let within = |v: &Version| v.installed_at.is_some_and(|i| at < i.0);
            last.is_some_and(|v| within(v) && by_resume(v.version))
        };
        let read_ahead = |h: &Version| {
            let between =
                |&at: &SystemTime| held_from <= at && duty < at && at < h.at.0 && !waits(at);
            let moved = |v: &Version| v.version < h.version && v.cause == "transfer";
            let read = |v: &Version| moved(v) && duty < v.at.0;
            stated.iter().any(between) || record.versions.iter().any(read)
        };
        if handed_at.is_some_and(read_ahead) {
            let problem = "expected the duty's deadline's handoff in the first task at or behind \
                that deadline that found the duty held";
            return Err(refuse("versions", problem));
        }
        // The stage's rebuild reads the entries by the writer's rules, and the comparison below
        // holds `open` to it: a passed application opens the verification, which a later version
        // leaves open; the answer that counted under the present version opens the application,
        // which a later version gives back to the assignment; an instruction stands for the
        // holder under the present version once laid; and the close holds the stage the latest
        // application left.
        let latest_apply = actions.iter().rev().find(|a| a.kind == "apply");
        let checked = latest_apply.is_some_and(|a| a.outcome == "completed");
        let failed = match checked {
            true => Stage::Verification,
            false if counted.is_empty() => Stage::Assignment,
            false => Stage::Application,
        };
        let current = counted
            .last()
            .copied()
            .filter(|a| effective(a) == Some(version));
        let stands = |laid: &Instruction| {
            laid.to.is_some() && laid.to == record.holder && laid.outcome == "laid"
        };
        let opened = match (state.as_str(), current) {
            ("closed", _) => None,
            ("closing", _) => Some(Opened::Closing(failed)),
            _ if checked => Some(Opened::Verification),
            (_, Some(_)) => Some(Opened::Application),
            (_, None) => Some(Opened::Assignment {
                laid: instructions
                    .iter()
                    .any(|laid| stands(laid) && laid.version == version),
            }),
        };
        // A version other than the close's: an entry under it ends by its runner's report at no
        // moment behind the request's deadline, or with the duty.
        let running = |v: u64| closer.is_none_or(|c| v < c.version);
        let mut ends: Vec<(Stage, SystemTime)> = counted
            .iter()
            .map(|answer| (Stage::Assignment, answer.at.0))
            .collect();
        for (n, action) in actions.iter().enumerate() {
            // An action's end and its moment are written together, and an open one states none;
            // it ends at no moment ahead of its start, and none behind the request's deadline but
            // with the duty, at a resume, by an install of the version a resume raised or under the
            // close's version.
            let awaited = action.kind == "install" && by_resume(action.version);
            let apart = action.reason.as_deref() == Some(ENDED) || action.left() || awaited;
            let bounded = running(action.version) && !apart;
            let ends_late = action
                .ended_at
                .is_some_and(|Moment(at)| at < action.started_at.0 || bounded && close < at);
            if action.number != n + 1
                || (action.outcome == "open") == action.ended_at.is_some()
                || ends_late
            {
                let problem = format!(
                    "action {}: expected the number of its place, and an end moment with an \
                     ended outcome alone, at or behind its start and none behind the request's \
                     deadline but with the duty or under the close's version",
                    action.number
                );
                return Err(refuse("actions", problem));
            }
            // The result's reader holds the result's own evidence to the same rule.
            let relative = |path: &PathBuf| !path.is_absolute();
            if action.evidence.as_ref().is_some_and(relative) {
                let field = format!("actions[{n}].evidence");
                return Err(refuse(&field, "expected an absolute path"));
            }
            let stage = match (action.kind, action.outcome) {
                ("apply", "completed" | "refused") => Some(Stage::Application),
                ("verify", _) if checked && opened.is_none() && n + 1 == actions.len() => {
                    Some(Stage::Verification)
                }
                ("install", "refused") if running(action.version) => match checked {
                    true => Some(Stage::Verification),
                    false => Some(Stage::Assignment),
                },
                _ => None,
            };
            ends.extend(stage.zip(action.ended_at.map(|Moment(at)| at)));
        }
        ends.sort_by_key(|(_, at)| *at);
        // The answer that counted under each version.
        let answer_under: HashMap<u64, &Answer> = (counted.iter())
            .filter_map(|answer| Some((effective(answer)?, *answer)))
            .collect();
        // At the place of each version, the first return of an install from there on. A version's
        // install returns at or ahead of the next one's step, so no later return is an earlier
        // moment. An entry is fenced by a return under a version above its own, the first of which
        // stands at the place that the entry's own number gives.
        let mut fences: Vec<Option<Moment>> =
            record.versions.iter().map(|v| v.installed_at).collect();
        for place in (1..fences.len()).rev() {
            fences[place - 1] = fences[place - 1].or(fences[place]);
        }
        let fenced = |p: &Action, at: SystemTime| {
            let above = usize::try_from(p.version).ok().and_then(|n| fences.get(n));
            above.is_some_and(|fence| fence.is_some_and(|i| i.0 <= at))
        };
        // The last finding that a read behind each entry and ahead of the next application stated;
        // a later read that states none leaves it.
        let mut stated_behind: Vec<Option<Word>> = vec![None; actions.len()];
        let mut stated_last = None;
        for (n, action) in actions.iter().enumerate().rev() {
            stated_behind[n] = stated_last;
            stated_last = match action.kind {
                "apply" => None,
                "verify" => stated_last.or(action.found),
                _ => stated_last,
            };
        }
        let last_running = actions.iter().rposition(|a| running(a.version));
        // What the walk below keeps of the entries ahead of one: the latest application, and
        // the entries of each kind that each version counted, a read's behind that application
        // (D5), whose number their key holds.
        let mut latest: Option<&Action> = None;
        let mut attempts: HashMap<(Word, u64, usize), Attempts> = HashMap::new();
        // The actions follow the versions, the counted answers and each other by the writer's
        // rules (the second round's C9 and C10, and issues 29 and 30). One entry is open at a
        // time, so each opens at or behind the end of the one before, in its holder's name under
        // a version that stood at its start. Each later version's install opens at its step, and
        // a retry at the end of a failed one or one of unknown end; an application opens under
        // the answer that counted under its version, at that answer's moment as its first or
        // behind a read that found the change absent, and behind an application of failed or
        // unknown end only where a read found the change absent on it and, for one of unknown
        // end, a later version's install fences it; a read opens behind an application, at the
        // end of the entry before it, and the close's behind its install's return. A revision
        // stands on a read's evidence; `found` on a read states present on a pass and absent on a
        // failure, and an application's is the last that a read behind it stated.
        let follows = |n: usize| {
            let action = &actions[n];
            let start = action.started_at;
            let before = n.checked_sub(1).map(|p| &actions[p]);
            let after = before.is_none_or(|p| p.ended_at.is_some_and(|end| end.0 <= start.0));
            let prior = latest;
            if action.kind == "apply" {
                latest = Some(action);
            }
            let since = prior.filter(|_| action.kind == "verify");
            let key = (action.kind, action.version, since.map_or(0, |p| p.number));
            let tally = attempts.entry(key).or_default();
            let ahead = *tally;
            tally.count += 1;
            tally.failed += usize::from(action.outcome == "failed");
            tally.last = Some(action);
            // The writer's counts of attempts (D5): under each version at most `ATTEMPTS` installs,
            // the close's one, at most `ATTEMPTS` applications, and at most `ATTEMPTS` reads behind
            // the latest application, the close's read one of its own.
            let cap = if running(action.version) { ATTEMPTS } else { 1 };
            let spent = ahead.count >= cap;
            // The due moment of this entry, where the last of its kind that its version counted
            // ahead of it ended `failed`: that end and the wait of the count of such ends, as
            // the writer's `next_due` gives it (issue 135).
            let failed = |p: &&Action| p.outcome == "failed";
            let due = ahead.last.filter(failed).and_then(|last| {
                let wait = WAITS[ahead.failed.min(WAITS.len()) - 1];
                last.ended_at.map(|Moment(end)| end + wait)
            });
            // An entry opens at the later of two moments, the end of the one before it and, behind
            // a failed one of its kind, the first task at or behind its due moment. Where that end
            // is the later, as a read of absent behind an application's due moment is, its own task
            // opens the entry. Else no entry of a later millisecond than the due moment's stands
            // ahead of its start; one of the due moment's own millisecond may.
            let ended = before.and_then(|p| p.ended_at);
            let none_between = |due: SystemTime| {
                let behind = stated.partition_point(|at| *at <= due);
                stated.get(behind).is_none_or(|at| start.0 <= *at)
            };
            let on_time = ended.is_some_and(|Moment(end)| match due.filter(|due| end <= *due) {
                Some(due) => due <= start.0 && none_between(due),
                None => end == start.0,
            });
            let behind = |kind: &str, outcomes: &[&str]| {
                on_time
                    && before.is_some_and(|p| {
                        p.kind == kind
                            && p.version == action.version
                            && outcomes.contains(&p.outcome)
                    })
            };
            let first = ahead.count == 0;
            // The next version, found with no arithmetic past the form's greatest number; an
            // action under a version that `versions` does not give stood under none.
            let next = action.version.checked_add(1).and_then(version_of);
            let placed = match action.kind {
                "install" => version_of(action.version).is_some_and(|v| {
                    let retry = v.cause != "close" && behind("install", &["failed", "unknown"]);
                    v.version > FIRST
                        && v.holder == action.holder
                        && (first && v.at == start || !first && retry)
                }),
                // A resume's application is no attempt: it ends as it starts, and the install of
                // the version that its first task took, by a cause of `Record::reckon`, follows it.
                "apply" if action.left() => next.is_some_and(|raised| {
                    let follows = |p: &Action| p.kind == "install" && p.version == raised.version;
                    action.ended_at == Some(start)
                        && actions.get(n + 1).is_some_and(follows)
                        && matches!(raised.cause, "resume" | "deadline" | "close")
                }),
                "apply" => answer_under.get(&action.version).is_some_and(|a| {
                    let absent = behind("verify", &["failed"])
                        && before.is_some_and(|p| p.found == Some("absent"));
                    let read = prior.is_none_or(|p| {
                        p.outcome != "completed"
                            && (p.found == Some("absent") || p.left() && p.found.is_some())
                            && (p.outcome != "unknown" || fenced(p, start.0))
                    });
                    a.at.0 <= start.0
                        && action.holder == a.name
                        && (first && a.at == start || absent)
                        && read
                }),
                _ => match closer.filter(|c| c.version == action.version) {
                    Some(_) => behind("install", &["completed"]),
                    None => prior.is_some() && on_time,
                },
            };
            let under = |v: &Version| action.holder == v.holder && stood(v, start.0);
            let read =
                action.revision.is_none() || action.kind == "verify" && action.evidence.is_some();
            let blank = action.evidence.is_none() && action.revision.is_none();
            // An open action has written nothing yet and stands last under the present version;
            // one the next step ended `unknown` neither, nor one the duty's end left, and an
            // `unknown` end states its reason alone; a completed one names its evidence; a read
            // is never refused.
            let ended = match action.outcome {
                "open" => {
                    blank && action.found.is_none() && n + 1 == actions.len() && next.is_none()
                }
                "unknown" => match action.reason.as_deref() {
                    Some(MOVED) => {
                        next.is_some_and(|v| v.cause != "close" && Some(v.at) == action.ended_at)
                    }
                    Some(ENDED) => next.map_or(state == "closed" && prior.is_none(), |v| {
                        v.cause == "close" && Some(v.at) == action.ended_at
                    }),
                    reason => reason.is_some(),
                },
                "completed" => action.evidence.is_some(),
                "refused" => action.kind != "verify",
                _ => true,
            };
            let reasoned = (action.outcome == "unknown") == action.reason.is_some();
            let written = action.outcome != "unknown" || blank;
            let found = match (action.kind, action.found) {
                ("apply", found) => found == stated_behind[n],
                (_, None) => true,
                ("verify", Some("present")) => action.outcome == "completed",
                ("verify", Some(_)) => action.outcome == "failed" && action.evidence.is_some(),
                _ => false,
            };
            let ahead = action.outcome == "unknown"
                || (action.ended_at.zip(next)).is_none_or(|(end, next)| end.0 <= next.at.0);
            // An application that ended by its runner's report, or with no report, is read at
            // its end in the task that read it: the verification behind a pass, a read behind any
            // other end (E1).
            let exempt = match (action.kind, action.outcome) {
                ("apply", "completed" | "failed") => false,
                ("apply", "unknown") => {
                    matches!(action.reason.as_deref(), Some(MOVED | ENDED | LEFT))
                }
                _ => true,
            };
            let read_at_end = exempt
                || actions.get(n + 1).is_some_and(|p| {
                    p.kind == "verify"
                        && p.version == action.version
                        && Some(p.started_at) == action.ended_at
                });
            // A refusal at the target fails the duty, which only the close's entries follow; an
            // end under the close's version other than its install's return fixes the result.
            let refused = action.outcome == "refused" && running(action.version);
            let refusal = !refused || last_running == Some(n);
            let fixes = !running(action.version)
                && action.outcome != "open"
                && (action.kind, action.outcome) != ("install", "completed");
            let last = !fixes || state == "closed" && n + 1 == actions.len();
            placed
                && !spent
                && after
                && read
                && ended
                && reasoned
                && written
                && found
                && ahead
                && read_at_end
                && refusal
                && last
                && version_of(action.version).is_some_and(under)
        };
        // A later version's install opened at its step, and a version's install returned at the
        // end of its one completed install.
        let installs = || actions.iter().filter(|a| a.kind == "install");
        let started: HashSet<u64> = installs().map(|a| a.version).collect();
        let mut done: HashMap<u64, Vec<Option<Moment>>> = HashMap::new();
        for install in installs().filter(|a| a.outcome == "completed") {
            done.entry(install.version)
                .or_default()
                .push(install.ended_at);
        }
        let returns = record.versions.iter().all(|v| {
            // A cancel request in the task that took the version ended or closed the duty ahead of
            // the step that starts its install, so it has no entry.
            let ended = matches!(opened, None | Some(Opened::Closing(_)));
            let unstarted = v.cause != "close"
                && ended
                && record.versions.last().is_some_and(|last| last.at == v.at);
            let opened = v.version == FIRST || unstarted || started.contains(&v.version);
            opened
                && match done.get(&v.version).map_or(&[][..], Vec::as_slice) {
                    [] => v.installed_at.is_none(),
                    [end] => v.installed_at == *end,
                    _ => false,
                }
        });
        // A stage that runs keeps its entry open, the application's an application or a read,
        // the verification's a read or a later version's install, which may spend its attempts
        // and leave the duty moving; the assignment's is an install or a read where one is open;
        // the close keeps its own open; a closed duty keeps none. A stage that keeps none open
        // is held, once the record stands, to the wait for its next attempt.
        let open_entry = actions.iter().find(|a| a.outcome == "open");
        let keeps = match (&opened, open_entry) {
            (None, entry) => entry.is_none(),
            (Some(Opened::Closing(_)), entry) => entry.is_some_and(|a| !running(a.version)),
            (Some(Opened::Assignment { .. }), entry) => entry.is_none_or(|a| a.kind != "apply"),
            (Some(Opened::Application), entry) => entry.is_none_or(|a| a.kind != "install"),
            (Some(Opened::Verification), entry) => entry.is_none_or(|a| a.kind != "apply"),
        };
        let entries = "expected one action open at a time, an install at each later \
            version's step and its retries behind it, an application under each counted \
            answer, behind a read that found the change absent where one came before, a read \
            behind an application, each behind a failed one of its kind in the first task at \
            or behind its due moment, each in the holder's name under a version that stood at \
            its start, no more attempts than a version allows, the stage's entry open or its \
            next attempt awaited, and what each wrote and found as its end gives it";
        if !returns || !keeps || !(0..actions.len()).all(follows) {
            return Err(refuse("actions", entries));
        }
        // In a held assignment the duty's timer stays open until a task reads the duty's
        // deadline, which leaves the duty with the successor or with a later holder; an
        // unassigned duty leaves that deadline unread; behind the assignment it is read with no
        // handoff, and a stage that a later version gave back to the assignment may have read it
        // so; the handoff's version tells the rest. A task that states an entry behind the
        // deadline has read it, and a duty that no version by the deadline handed over was the
        // successor's at the deadline where that deadline was read, or a counted answer's stage
        // ran to it: a later version gave that stage back at or behind the deadline, and its task
        // read the deadline over the stage.
        let handed = record
            .versions
            .iter()
            .any(|entry| entry.cause == "deadline");
        let timed = open.iter().any(|item| item["deadline"] == "duty");
        let succeeds = |v: &Version| v.holder.is_some() && v.holder == record.successor;
        let passed = (record.versions.iter()).any(|v| stood(v, duty) && succeeds(v));
        let returned = counted.iter().any(|a| {
            let next = effective(a).and_then(|v| v.checked_add(1));
            next.and_then(version_of).is_some_and(|v| duty <= v.at.0)
        });
        let late = stated.iter().any(|at| duty < *at);
        let duty_read = match (&opened, &record.holder) {
            (Some(Opened::Assignment { .. }), Some(_))
                if timed && (handed || late && !unadmitted(&actions))
                    || !timed && !handed && !passed && !returned =>
            {
                let problem = "expected the duty's timer exactly until a task reads the duty's \
                    deadline, which leaves the duty with the successor or a later holder";
                return Err(refuse("open", problem));
            }
            (Some(Opened::Assignment { .. }), holder) => holder.is_some() && !timed,
            _ => handed,
        };
        // The result by the writer's rules: a failed assignment where no application started;
        // behind the close, what its read stated, or unread; else the read that completed the
        // update, a pass in the verification or one that states the change present, or the stage
        // the latest application left with what the read behind it stated. A read that states the
        // change present completes the update only where an answer stood at it. Behind a
        // resume's entry that is an answer of the checkpoint's set, which counted under a version
        // at or below the entry's: one behind the resume counts under the raised version or a
        // later one, behind the read that settled the entry, and the stage that it opened fails
        // where the duty ends ahead of its application.
        let answered = latest_apply.is_none_or(|a| {
            !a.left() || (counted.iter()).any(|c| effective(c).is_some_and(|v| v <= a.version))
        });
        let last = actions.last();
        let close_read = last.is_some_and(|a| a.kind == "verify" && a.found.is_some());
        let completing = |a: &&Action| {
            a.kind == "verify"
                && a.outcome == "completed"
                && (checked || a.found == Some("present") && answered)
        };
        let completed = last.filter(completing).and_then(|a| a.evidence.clone());
        let applied = latest_apply.is_some() && !counted.is_empty();
        let closed = closer.is_some();
        let replied = match (&opened, written) {
            (Some(_), _) => None,
            (None, true) => Some(true),
            (None, false) if kinds.contains(&"reply") => None,
            (None, false) => Some(false),
        };
        record.answered_by = counted.last().and_then(|answer| answer.name.clone());
        record.duty_read = duty_read;
        record.instructions = instructions;
        record.answers = answers;
        record.refused = refused;
        record.driven = actions.len();
        record.actions = actions;
        // The engine's end of the named laying's tries at their bound, which its entry of `open`
        // carries as its reason until a task stops naming it.
        let tried = open.iter().find(|item| item["kind"] == "lay");
        let reason = tried.and_then(|item| item["reason"].as_str());
        if reason.is_some_and(|reason| reason.len() > REASON_BYTES) {
            let problem =
                format!("expected the reason of an open laying in at most {REASON_BYTES} bytes");
            return Err(refuse("open", problem));
        }
        record.tried = (record.holder.clone())
            .zip(reason)
            .map(|(holder, reason)| (holder, record.version(), reason.to_owned()));
        let ended = match (applied, closed, completed) {
            (false, ..) => Err((Stage::Assignment, None)),
            (true, true, _) if close_read => Err((failed, Some(record.stated()))),
            (true, true, _) => Err((failed, Some(Stated::Unread))),
            (true, false, Some(evidence)) => Ok(evidence),
            (true, false, None) => Err((failed, Some(record.stated()))),
        };
        let stale = unadmitted(&record.actions);
        record.result = (opened.is_none() && !stale).then_some(ended);
        record.opened = opened;
        record.ends = ends;
        record.replied = replied.filter(|_| !stale);
        // A stage behind the assignment that keeps no entry open waits for its next attempt
        // behind a failed one, by the writer's own test, or, in the verification, moves to a
        // version whose install spent its attempts.
        let rests = match record.opened {
            Some(Opened::Application) => false,
            Some(Opened::Verification) => record.moving(),
            _ => true,
        };
        if record.open_entry().is_none() && !rests && record.wait().is_none() {
            return Err(refuse("actions", entries));
        }
        let out = record.read_out();
        if out != text {
            return Err(differ(&out, text));
        }
        Ok(record)
    }

    /// The record whole as one JSON object of `version` 0 in the order of the parent's table
    /// (D1), with a line's end behind it. A field that holds nothing is left out. The text is a
    /// function of the record alone, so two read-outs of one record are equal byte for byte.
    pub fn read_out(&self) -> String {
        self.read_out_behind([0; 4])
    }

    /// [`Record::read_out`] held to an answer of `cap` bytes, by [`encoded`]: the whole read-out
    /// where it holds no more. Else the lists `versions`, `instructions`, `answers` and `actions`
    /// leave out their oldest entries, one at a time from the list whose kept entries hold the
    /// most bytes, until the answer holds no more than `cap`; the member `left_out` names the
    /// count each of them left out, and every other member is whole. A list may keep no entry.
    /// Where the other members alone hold more, every entry is left out and the text is above
    /// `cap`. The text is a function of the record and `cap`.
    pub fn read_out_within(&self, cap: usize) -> String {
        /// The lists in the order of [`LeftOut`].
        const LISTS: [&str; 4] = ["versions", "instructions", "answers", "actions"];
        /// `left_out` adds 24 bytes to an answer for its opening and closing lines combined. Each
        /// positive count adds 13 bytes plus the length of the list's name and the count's digits.
        fn named(left: [usize; 4]) -> usize {
            let counts = LISTS.iter().zip(left).filter(|(_, count)| *count > 0);
            let line = |(list, count): (&&str, usize)| list.len() + count.to_string().len() + 13;
            24 + counts.map(line).sum::<usize>()
        }
        /// The bytes each entry of a list takes of an answer: its lines, each four spaces in, and
        /// the comma and the escaped line's end behind them.
        fn sizes<T: Serialize>(entries: &[T]) -> Vec<usize> {
            let size = |entry| {
                let text = serde_json::to_string_pretty(entry).unwrap_or_default();
                encoded(&text) - 2 + 4 * text.lines().count() + 3
            };
            entries.iter().map(size).collect()
        }
        let whole = self.read_out();
        let mut bytes = encoded(&whole);
        if bytes <= cap {
            return whole;
        }
        let entries = [
            sizes(&self.versions),
            sizes(&self.instructions),
            sizes(&self.answers),
            sizes(&self.actions),
        ];
        let mut held = entries.each_ref().map(|list| list.iter().sum::<usize>());
        let mut left = [0; 4];
        while bytes + named(left) > cap {
            let heaviest = (0..4).max_by_key(|n| held[*n]).unwrap_or_default();
            let Some(oldest) = entries[heaviest].get(left[heaviest]) else {
                break;
            };
            left[heaviest] += 1;
            held[heaviest] -= oldest;
            bytes -= oldest;
            if left[heaviest] == entries[heaviest].len() {
                // An emptied list also loses its opening and closing lines: 17 bytes plus its
                // name, less the comma that `sizes` counted for its last entry.
                bytes -= LISTS[heaviest].len() + 16;
            }
        }
        self.read_out_behind(left)
    }

    /// The read-out whose lists `versions`, `instructions`, `answers` and `actions` leave out
    /// their first entries, `left` of each in that order.
    fn read_out_behind(&self, left: [usize; 4]) -> String {
        let [versions, instructions, answers, actions] = left;
        let left_out = LeftOut {
            versions,
            instructions,
            answers,
            actions,
        };
        let out = ReadOut {
            version: VERSION,
            request: self.request.file(),
            accepted_at: Moment(self.accepted_at),
            state: self.state(),
            holder: self.holder.as_deref(),
            authority_version: self.version(),
            left_out: (left != [0; 4]).then_some(left_out),
            versions: &self.versions[versions..],
            successor: self.successor.as_deref(),
            target_revision: self.target_revision(),
            open: open(self).iter().map(|a| self.opening(a)).collect(),
            instructions: &self.instructions[instructions..],
            answers: &self.answers[answers..],
            refused: self.refused.stated(&self.versions),
            actions: &self.actions[actions..],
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
            reason: None,
        };
        let runs = |stage| Some(self.request.runs().join(stage));
        match action {
            Open::Timer { deadline, due } => Opening {
                deadline: Some(*deadline),
                due: Some(Moment(*due)),
                ..named("timer", None, None)
            },
            Open::Lay { name, version } => Opening {
                reason: self
                    .tried
                    .as_ref()
                    .filter(|(n, v, _)| n == name && v == version)
                    .map(|(.., reason)| reason.clone()),
                ..named("lay", Some(name), Some(self.request.instruction(name)))
            },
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
    /// install's attempts are spent keeps, and a duty that waits for its next attempt behind a
    /// failed one. A closed record has none, also while its reply is open.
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

    /// What the laying of the present holder's instruction takes from the record beside the name
    /// and the version. While the duty is unassigned, when the record names no laying, the
    /// successor is empty. A resume's version keeps the holder of the one ahead of it, and nobody
    /// is former there.
    pub fn terms(&self) -> Terms {
        let ahead = self.versions.iter().rev().nth(1);
        let former = ahead.and_then(|v| v.holder.clone());
        Terms {
            accepted_at: self.accepted_at,
            successor: self.successor.clone().unwrap_or_default(),
            answer_by: self.handoff_due(),
            former: former.filter(|name| self.holder.as_ref() != Some(name)),
        }
    }

    /// How many installs the record opened, how many applications and how many reads.
    pub fn opened_actions(&self) -> [usize; 3] {
        ["install", "apply", "verify"]
            .map(|kind| self.actions.iter().filter(|a| a.kind == kind).count())
    }

    /// Whether the present version's install spent its attempts, so that no answer counts.
    pub fn install_spent(&self) -> bool {
        self.next() == Some("install") && self.count("install") >= ATTEMPTS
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

    /// The record that a workflow started from this one at `start` drives (the parent's D8). It
    /// keeps every entry and gains one application of unknown end at `start`, under the holder
    /// and the version that stand; the first task that reads the deadlines then takes the next
    /// version ([`Record::reckon`]), also over one whose installs are spent. It refuses a record
    /// outside a safe pause, a closed one, one in the verification, whose stage the read-in could
    /// not tell behind the entry it gains, and a `start` ahead of [`Record::last_moment`].
    pub fn resume(mut self, start: SystemTime) -> Result<Record, String> {
        safe_pause(&self)?;
        if self.opened.is_none() {
            return Err("the duty is closed, and a resume starts nothing".to_owned());
        }
        if self.opened == Some(Opened::Verification) {
            let why = "the duty stands at the verification, and a resume takes a duty up at its \
                       assignment";
            return Err(why.to_owned());
        }
        self.reached(start)?;
        self.open_action("apply", start);
        self.leave_open(LEFT, start);
        self.driven = self.actions.len();
        Ok(self)
    }

    /// Refuses a moment `at` ahead of [`Record::last_moment`], naming both.
    pub fn reached(&self, at: SystemTime) -> Result<(), String> {
        let last = self.last_moment();
        if at < last {
            let (at, last) = (rfc3339(at), rfc3339(last));
            return Err(format!(
                "the moment {at} is ahead of {last}, the last moment it shows reached"
            ));
        }
        Ok(())
    }

    /// The latest resume that the record shows, where one started a workflow from it.
    pub fn resumed(&self) -> Option<Resumed> {
        let left = self.actions.iter().rev().find(|a| a.left())?;
        let version = left.version + 1;
        let mut installs = (self.actions[left.number..].iter()).filter(|a| a.kind == "install");
        let refused = installs.clone().find(|a| a.outcome == "refused");
        let returned = installs.find(|a| a.outcome == "completed");
        Some(Resumed {
            version,
            started_at: left.started_at.0,
            installed: returned.is_some_and(|a| a.version == version),
            refused: refused.filter(|_| returned.is_none()).map(|a| a.version),
        })
    }

    /// How a closed record ended, in words; none where a stage is open or the reply is.
    /// An unread effect is [`crate::checkpoint::next`]'s to name. Where no install behind a resume
    /// returned or was refused, nothing read the target since, and the words say so.
    pub fn ended(&self) -> Option<String> {
        let stale = self.resumed().filter(|_| self.opened.is_none());
        let unread = match &stale {
            Some(Resumed { refused: None, .. }) => {
                "; no read of the target stands behind the resume: read the target ahead of any \
                 further request"
            }
            _ => "",
        };
        let stale = stale.map(|r| match r.refused {
            Some(refused) => format!("the target refused version {refused}, which"),
            None => format!(
                "no install had returned by the request's deadline under version {}, which",
                r.version
            ),
        });
        match (&self.result, self.replied, stale) {
            (Some(Ok(_)), Some(true), _) => Some("completed".to_owned()),
            (Some(Err((stage, _))), Some(true), _) => Some(format!("failed at {}", stage.name())),
            (Some(_), Some(false), _) => {
                Some("the record holds no result, since the reply ended without one".to_owned())
            }
            (None, _, Some(why)) => Some(format!(
                "{why} the resume raised; the record holds no result, and none follows from this \
                 installation{unread}"
            )),
            _ => None,
        }
    }

    /// Whether the read that settles a resume's application of unknown end is owed: until it
    /// states the change present or absent, no instruction is laid and no answer counts.
    fn settling(&self) -> bool {
        self.latest_apply().is_some_and(Action::left) && self.read_due()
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
    /// behind it stated the change under the present version or under a later one than the
    /// application's, so a transfer or the handoff over its wait has the target read again.
    fn read_due(&self) -> bool {
        let uncertain = |a: &&Action| matches!(a.outcome, "failed" | "unknown");
        let Some(apply) = self.latest_apply().filter(uncertain) else {
            return false;
        };
        let fresh = |a: &&Action| a.version == self.version() || a.version > apply.version;
        self.statement().filter(fresh).is_none()
    }

    /// How many entries of `kind` the present version opened, a read counted behind the latest
    /// application.
    fn count(&self, kind: &str) -> usize {
        self.counted(kind).count()
    }

    /// The entries of `kind` that the present version opened, in order, a read's behind the
    /// latest application.
    fn counted<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a Action> + 'a {
        let version = self.version();
        let behind = match kind {
            "verify" => self.latest_apply().map_or(0, |a| a.number),
            _ => 0,
        };
        let ours = move |a: &&Action| a.kind == kind && a.version == version && a.number > behind;
        self.actions.iter().filter(ours)
    }

    /// The due moment of the next entry of `kind`, [`WAITS`] behind the latest one that counts
    /// where it ended `failed`, by the count of such ends; none where it opens at once.
    fn next_due(&self, kind: &str) -> Option<SystemTime> {
        let failed = |a: &&Action| a.outcome == "failed";
        let last = self.counted(kind).last().filter(failed)?;
        let wait = WAITS[self.counted(kind).filter(failed).count().min(WAITS.len()) - 1];
        Some(last.ended_at?.0 + wait)
    }

    /// The due moment of the next action on the target, while its attempts allow one.
    fn wait(&self) -> Option<SystemTime> {
        let kind = self.next().filter(|kind| self.count(kind) < ATTEMPTS)?;
        self.next_due(kind)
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

    /// The due moment of `deadline`: the acceptance plus the request's whole seconds; the next
    /// attempt's is that of its wait, or the acceptance where it waits for nothing.
    fn due(&self, deadline: Deadline) -> SystemTime {
        let seconds = match deadline {
            Deadline::Duty => self.request.duty_deadline_seconds(),
            Deadline::Request => self.request.deadline_seconds(),
            Deadline::Attempt => return self.wait().unwrap_or(self.accepted_at),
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

    /// Reads the deadlines that the task's time `at` reaches, in D2's order, and behind them takes
    /// the version that a resume owes, for the holder that stands by the cause `resume`, where
    /// neither deadline took one: a resume raises the version once. The deadlines: the request's
    /// deadline ends the duty, and the duty's, read once by the first task at or behind it
    /// that finds the duty assigned, hands the duty to the successor where that task finds the
    /// assignment open and another holder than the successor. So an application that a transfer
    /// behind the duty's deadline gives way to meets no handoff. A laying that the record names
    /// and whose bound `at` reaches stops being named here, and is kept as overtaken by that
    /// deadline. A second reading at the same time
    /// changes nothing.
    ///
    /// While no install of the version that a resume raised has returned, no deadline takes a
    /// further one: the duty's stays unread, and the request's, once no install is open, ends the
    /// duty with no result and no reply.
    ///
    /// Where the task holds a cancel request, `asked`, the request's deadline is read as reached
    /// at `at`, and a laying is kept as overtaken by the request.
    fn reckon(&mut self, at: SystemTime, asked: bool) {
        let laying = self
            .laying()
            .filter(|(.., deadline)| asked || at >= self.due(*deadline));
        let late = self.running() && (asked || at >= self.due(Deadline::Request));
        if unadmitted(&self.actions) {
            if late && self.open_entry().is_none() {
                self.fix(Err((Stage::Assignment, None)), at);
                self.result = None;
            }
            return;
        }
        if late {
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
        // The entry a resume adds stands last until its version's install opens behind it.
        let owed = self.raise_owed();
        if let (true, Some(holder)) = (owed, self.holder.clone()) {
            self.raise(holder, "resume", at);
        }
        if let (Some((name, version, deadline)), Some(unnamed)) = (laying, &mut self.unnamed) {
            if (&unnamed.name, unnamed.version, unnamed.at) == (&name, version, at) {
                unnamed.overtaken = Some(match deadline {
                    _ if asked => "a cancel request",
                    Deadline::Duty => "the duty's deadline",
                    _ => "the request's deadline",
                });
            }
        }
    }

    /// Takes out what the messages of the task under way opened for a stage that runs: no driver
    /// started it, so the target has seen none of it. Where that is the install of the version
    /// that a resume owes, the version goes with it, since a resumed duty takes one version until
    /// an install has returned: the one a cancel request brings is the close's.
    fn unstart(&mut self) {
        self.actions.truncate(self.driven);
        if let Some(left) = self.actions.last().filter(|a| a.left()) {
            self.versions.retain(|v| v.version <= left.version);
            self.holder = left.holder.clone();
        }
    }

    /// The laying that the record names, its name and version with the deadline that bounds its
    /// tries ([`Record::bound`]), where it names one.
    fn laying(&self) -> Option<(String, u64, Deadline)> {
        let laying = self.opened == Some(Opened::Assignment { laid: false })
            && !self.moving()
            && !self.settling();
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
        self.reckon(at, false);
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
        } else if unadmitted(&self.actions) {
            let last = self.actions.last().map(|a| (a.number, a.outcome));
            let (number, outcome) = last.unwrap_or_default();
            Some(format!(
                "the duty resumes at version {version} and takes no other until its install \
                 returns: action {number} (install) reads {outcome}"
            ))
        } else if expect != version {
            Some(format!(
                "expected version {expect}, the duty stands at version {version}"
            ))
        } else if Some(to) == self.holder.as_deref() {
            Some(format!("{to} holds the duty at version {version}"))
        } else {
            unnameable(to)
        }
    }

    /// Whether a refused answer in `name` at `at` is of its name's own group, by [`grouped`].
    fn own(&self, name: Option<&str>, at: Moment) -> bool {
        let paired = self.request.pair().is_some();
        grouped(&self.versions, paired, name, at)
    }

    /// Reads an answer in `name` that names `authority` at `at`, and keeps it with its verdict.
    /// It counts where D3 and D8 let it, and then makes the application due, which [`task`]
    /// opens in the driver's step behind the task's messages; any other answer is refused with
    /// its reason, counted in its group, whose earliest entry it drops where [`KEPT`] stand
    /// already, and changes nothing else.
    fn judge(&mut self, name: Result<&str, &str>, authority: Option<u64>, at: SystemTime) {
        let version = self.version();
        let first = |name: &str| {
            self.versions
                .iter()
                .find(|v| v.holder.as_deref() == Some(name))
        };
        let held = self.own(name.ok(), Moment(at));
        let reason = match (&self.opened, self.holder.as_deref(), name, authority) {
            (None | Some(Opened::Closing(_)), ..) => Some("the duty is closed".to_owned()),
            (_, _, Err(nobody), _) => Some(nobody.to_owned()),
            (Some(Opened::Assignment { .. }), None, ..) => {
                Some("the duty is unassigned".to_owned())
            }
            // Ahead of the install's reasons and of a resume's read: neither the return of an
            // install nor that read lets another's answer count.
            (Some(Opened::Assignment { .. }), Some(holder), Ok(name), _) if name != holder => {
                Some(format!("the duty is {holder}'s"))
            }
            (Some(Opened::Assignment { .. }), ..)
                if self.next().is_some()
                    && self.moving()
                    && self.count("install") >= ATTEMPTS
                    && !unadmitted(&self.actions) =>
            {
                Some(format!(
                    "the install of version {version} failed; a transfer, the handoff or the \
                     request's deadline moves the duty on"
                ))
            }
            (Some(Opened::Assignment { .. }), ..) if self.moving() => Some(format!(
                "the duty moves to version {version}, whose install has not returned"
            )),
            (Some(Opened::Assignment { .. }), ..) if self.settling() => Some(format!(
                "the duty resumes at version {version}, and no read has stated the target's change"
            )),
            (Some(Opened::Assignment { .. }), _, _, Some(named)) if named != version => {
                Some(format!(
                    "the answer names version {named}, and the duty stands at version {version}"
                ))
            }
            (Some(Opened::Assignment { .. }), _, Ok(name), None)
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
            self.answered_by = name.ok().map(str::to_owned);
            self.pass(Opened::Application, at);
        }
        let answer = Answer {
            name: name.ok().map(str::to_owned),
            version: authority,
            at: Moment(at),
            verdict: if reason.is_none() {
                "counted"
            } else {
                "refused"
            },
            reason,
            held,
        };
        if answer.verdict == "refused" {
            let count = self.refused.of(answer.group());
            *count = count.saturating_add(1);
            if *count > KEPT {
                let same = |a: &Answer| a.verdict == "refused" && a.group() == answer.group();
                if let Some(earliest) = self.answers.iter().position(same) {
                    self.answers.remove(earliest);
                }
            }
        }
        self.answers.push(answer);
    }

    /// Keeps the laying the record names, where it names one and a task ahead of `at` named it,
    /// as the one it stops naming at `at`, unless a step of the same task stopped naming another
    /// first: that one was named at the task's start, so the workflow started it.
    fn unname(&mut self, at: SystemTime) {
        let tried = self.tried.take();
        let earlier = matches!(&self.unnamed, Some(unnamed) if unnamed.at == at);
        let started = self.named_since < at && !self.moving() && !self.settling();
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
    /// than the successor holds the duty, which no resume's install holds back.
    pub fn handoff_due(&self) -> bool {
        matches!(self.opened, Some(Opened::Assignment { .. }))
            && !self.duty_read
            && !unadmitted(&self.actions)
            && self.holder != self.successor
    }

    /// A duty that moves to a version whose installs spent their attempts, in words: the holder
    /// and the version, the failed installs by number, and what moves it on, a transfer to
    /// another name or a deadline at its due moment. The duty's deadline moves it only where it
    /// hands the duty to another name, so elsewhere the request's is named.
    pub(crate) fn stalled(&self) -> String {
        let (holder, version) = (self.holder().unwrap_or_default(), self.version());
        let installs = self.actions.iter();
        let installs = installs.filter(|a| a.kind == "install" && a.version == version);
        let numbers: Vec<String> = installs.map(|a| a.number.to_string()).collect();
        let deadline = match self.handoff_due() {
            true => Deadline::Duty,
            false => Deadline::Request,
        };
        let (numbers, due) = (numbers.join(", "), rfc3339(self.due(deadline)));
        let deadline = deadline.name();
        format!(
            "moving to {holder} version {version}, whose install failed in actions {numbers} and \
             spent its attempts; a transfer to another name or the {deadline}'s deadline at {due} \
             moves it on"
        )
    }

    /// Whether the first task of a resumed duty has yet to raise its version.
    pub fn raise_owed(&self) -> bool {
        self.opened.is_some() && self.actions.last().is_some_and(Action::left)
    }

    /// What the record refuses at a transfer's door, ahead of the count of the duty's moves: every
    /// transfer while a resume owes its
    /// raise, since the handler would raise the version, open its install and refuse by value,
    /// which spends the update's id; `None` when `expect == self.version() + 1` and a handoff can
    /// still take that version; otherwise `self.refusal(to, expect)`.
    pub fn admission(&self, to: &str, expect: u64) -> Option<String> {
        if self.raise_owed() {
            return Some(format!(
                "the duty resumes from version {} and takes no transfer until its install returns",
                self.version()
            ));
        }
        let next = self.handoff_due() && expect == self.version() + 1;
        self.refusal(to, expect).filter(|_| !next)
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
    /// ends the duty; behind a failed one of its kind an action opens at [`Record::next_due`].
    fn advance(&mut self, at: SystemTime) {
        let Some(kind) = self.next() else {
            return;
        };
        let spent = self.count(kind) >= ATTEMPTS;
        if kind == "apply" && self.unfenced() || spent && kind != "install" {
            self.fail(at);
        } else if !spent && self.next_due(kind).is_none_or(|due| due <= at) {
            self.open_action(kind, at);
        }
    }

    /// The kind of the next action on the target where none is open and the duty runs, as
    /// [`Record::advance`] orders them.
    fn next(&self) -> Option<&'static str> {
        match &self.opened {
            _ if !self.running() || self.open_entry().is_some() => None,
            _ if self.moving() => Some("install"),
            _ if self.read_due() => Some("verify"),
            Some(Opened::Application) => Some("apply"),
            Some(Opened::Verification) => Some("verify"),
            _ => None,
        }
    }

    /// Whether an application ended `unknown` under a version that no returned install of a
    /// later version fences: its process can still write at the target, so no further
    /// application starts behind it, and no read behind it is final until the close fences it.
    fn unfenced(&self) -> bool {
        let fence = self.fence();
        let unknown = |a: &Action| a.kind == "apply" && a.outcome == "unknown";
        self.actions
            .iter()
            .any(|a| unknown(a) && fence <= a.version)
    }

    /// The greatest version whose install returned, or 0: it fences each entry of an earlier
    /// version and no other.
    fn fence(&self) -> u64 {
        let returned = self.versions.iter().rfind(|v| v.installed_at.is_some());
        returned.map_or(0, |v| v.version)
    }

    /// The entries that leave the target unsettled, from the last one to the first: each that is
    /// open, and each that ended `unknown` with something still owed on it, since no read behind it
    /// stated the change present or absent, or it is an application that no later version's install
    /// fences. A duty that fails over one closes, but for an assignment that fails with no
    /// application started ([`Record::fail`]).
    fn owed(&self) -> impl Iterator<Item = &Action> {
        let (fence, mut stated) = (self.fence(), false);
        self.actions.iter().rev().filter(move |e| {
            let owes = !stated || e.kind == "apply" && fence <= e.version;
            stated = stated || e.kind == "verify" && e.found.is_some();
            e.outcome == "open" || e.outcome == "unknown" && owes
        })
    }

    /// Ends the duty at `at` with a failure of the open stage, the application where one
    /// started under an open assignment, and the assignment where an answer that counted in this
    /// task made an application due that has not started. A failed assignment is the result at
    /// once. Else, where an application ended `unknown` with no fence above it, where an action is
    /// open, or where
    /// an install, an application or a read ended `unknown` with no read behind it that stated
    /// the change present or absent, the duty closes: the next version with no holder takes its
    /// install, and the close's read fixes the result (E2). Else the result states what the read
    /// behind the latest application stated, or unread: an earlier application of unknown end
    /// that an install fenced has a read of absent behind it, since a later application opens
    /// only behind one. A resume's application of unknown end closes as any other; where no answer
    /// counted it leaves the stage at the assignment, whose result states nothing of the target.
    fn fail(&mut self, at: SystemTime) {
        self.unname(at);
        let applied = self.latest_apply().is_some();
        let stage = match &self.opened {
            Some(Opened::Assignment { .. }) if applied && self.answered_by.is_some() => {
                Stage::Application
            }
            Some(Opened::Application) if !applied => Stage::Assignment,
            Some(opened) if self.running() => opened.stage(),
            _ => return,
        };
        let uncertain = self.owed().next().is_some();
        let assigning = stage == Stage::Assignment;
        if uncertain && (applied || !assigning) {
            self.pass(Opened::Closing(stage), at);
            self.leave_open(ENDED, at);
            self.take(None, "close", at);
        } else if assigning {
            self.fix(Err((stage, None)), at);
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

    /// Fixes the result of a closing duty at `at`, failed at its stage with `stated`, which a
    /// failed assignment leaves out.
    fn closed(&mut self, stated: Stated, at: SystemTime) {
        if let Some(Opened::Closing(stage)) = self.opened {
            let stated = (stage != Stage::Assignment).then_some(stated);
            self.fix(Err((stage, stated)), at);
        }
    }

    /// Reads the end of the install `number` at `at`: a return makes the duty held under its
    /// version, and opens the close's read in a close; a refusal fails the stage; any other end
    /// is retried while its attempts allow, and leaves a close unread.
    ///
    /// With no install behind a resume returned, a refusal, and any end but a return in a close, ends
    /// the duty with no result. A cancel request of this task, `asked`, that waited for this end is
    /// taken behind it as the request's deadline is.
    fn installed(&mut self, number: usize, ended: &Acted, at: SystemTime, asked: bool) {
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
            _ if unadmitted(&self.actions) && (closing || matches!(ended, Acted::Refused(_))) => {
                self.fix(Err((Stage::Assignment, None)), at);
                self.result = None;
            }
            _ if closing => self.closed(Stated::Unread, at),
            Acted::Refused(_) => self.fail(at),
            _ => {}
        }
        // The deadlines that waited for this install, ahead of a retry.
        self.reckon(at, asked);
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
    /// start, a further application behind one that states the change absent alone. Where no
    /// answer counted, as behind a resume from an unanswered assignment, a read that states the
    /// change present leaves the update at the assignment.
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
                if *opened == Opened::Verification
                    || found == Some("present") && self.answered_by.is_some() =>
            {
                self.fix(Ok(read.evidence.clone()), at)
            }
            _ => self.advance(at),
        }
    }
}

/// Whether the version that the latest resume in `actions` raised waits for its install's return.
/// Until one install has returned nothing shows that the target admits the resumed duty, and it
/// could admit a further version as equal where it would have refused this one.
fn unadmitted(actions: &[Action]) -> bool {
    let left = actions.iter().rposition(Action::left);
    let behind = left.map_or(&[][..], |left| &actions[left + 1..]);
    let returned = |a: &Action| a.kind == "install" && a.outcome == "completed";
    !behind.is_empty() && !behind.iter().any(returned)
}

/// A list of the read-out that holds nothing where it is left out.
fn listed<T: DeserializeOwned>(fields: &mut Fields, name: &str) -> Result<Vec<T>, FormatError> {
    Ok(fields.take(name)?.unwrap_or_default())
}

/// The name of the read-out's member that opens on `line`, which stands two spaces in.
fn member(line: &str) -> Option<&str> {
    let name = line.strip_prefix("  \"")?;
    name.split_once('"').map(|(name, _)| name)
}

/// The first place where `text` differs from `other`: its line, and the member of `text` that
/// holds that line where one does. A difference at the end of either text, or ahead of the first
/// member, names no member.
pub(crate) fn place<'a>(text: &'a str, other: &str) -> (usize, Option<&'a str>) {
    let first = other.bytes().zip(text.bytes()).position(|(a, b)| a != b);
    let at = first.unwrap_or(other.len().min(text.len()));
    let line = text.as_bytes()[..at]
        .iter()
        .filter(|b| **b == b'\n')
        .count()
        + 1;
    let named = text.lines().take(line).filter_map(member).last();
    (line, named.filter(|_| first.is_some()))
}

/// The refusal of `text`, which reads out as `out` once read in, by the [`place`] where they differ.
fn differ(out: &str, text: &str) -> FormatError {
    match place(text, out) {
        (line, Some(name)) => refuse(
            name,
            format!("the record read in reads out otherwise at line {line}"),
        ),
        (line, None) => FormatError::ReadOut { line },
    }
}

/// Why a transfer cannot give the duty to `to`, or none where it can: a name of more than
/// `MAX_NAME_BYTES` bytes, which becomes a directory of its instruction's path, or no id.
pub(crate) fn unnameable(to: &str) -> Option<String> {
    overlong(to).or_else(|| check_id("to", to).err().map(|refused| refused.to_string()))
}

/// Why `name` is longer than a holder's may be, or none where it is not: more than
/// `MAX_NAME_BYTES` bytes, 200.
pub fn overlong(name: &str) -> Option<String> {
    let bytes = name.len();
    (bytes > MAX_NAME_BYTES)
        .then(|| format!("a name of {bytes} bytes: expected at most {MAX_NAME_BYTES}"))
}

/// Whether a refused answer in `name` at `at` is of its name's own group, over the `versions` of a
/// record whose request names a pair where `paired`: a version that names it stands at an earlier
/// millisecond, or is the first of the request's pair, which stands ahead of every task. The rule
/// reads milliseconds, the form's own, so a reader of the read-out, which has no finer moment and no
/// order of two tasks in one, gives every answer the group that the step gave it, and no version
/// taken later changes it.
fn grouped(versions: &[Version], paired: bool, name: Option<&str>, at: Moment) -> bool {
    let millis = |Moment(at): Moment| {
        let since = at.duration_since(SystemTime::UNIX_EPOCH);
        since.map_or(0, |since| since.as_millis())
    };
    let ahead = |v: &Version| paired && v.version == FIRST || millis(v.at) < millis(at);
    let names = |v: &Version| v.holder.as_deref() == name;
    name.is_some() && versions.iter().any(|v| names(v) && ahead(v))
}

/// The read-out's object, in the order of D1's table, with [`LeftOut`] ahead of the lists.
#[derive(Serialize)]
struct ReadOut<'a> {
    version: u64,
    request: &'a RequestFile,
    accepted_at: Moment,
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    holder: Option<&'a str>,
    authority_version: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    left_out: Option<LeftOut>,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    refused: Option<Counts>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    actions: &'a [Action],
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<UpdateResult>,
}

/// How many entries, its oldest, each list of a read-out leaves out to stand under the cap on its
/// answer; a list that leaves out none is not named.
#[derive(Serialize)]
struct LeftOut {
    #[serde(skip_serializing_if = "none")]
    versions: usize,
    #[serde(skip_serializing_if = "none")]
    instructions: usize,
    #[serde(skip_serializing_if = "none")]
    answers: usize,
    #[serde(skip_serializing_if = "none")]
    actions: usize,
}

fn none(count: &usize) -> bool {
    *count == 0
}

/// How many bytes the read-out `text` holds as a query's answer carries it, one JSON string.
pub(crate) fn encoded(text: &str) -> usize {
    serde_json::to_string(text).map_or(usize::MAX, |answer| answer.len())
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

/// One answer in the workflow task that judged it, as the update's history tells it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    /// The name it answered in and the version it named, where it named one.
    pub name: String,
    pub version: Option<u64>,
    /// The task's time, which the entry of each answer that the task read states.
    pub at: SystemTime,
    /// The time of the last completed task ahead of that one that read an answer in that name and
    /// version, where one did. Where a read-out writes the two times as one moment, it does not tell
    /// the two tasks' entries apart.
    pub before: Option<SystemTime>,
    /// How many answers the task read, how many of them in that name and version, and how many of
    /// those ahead of it.
    pub read: usize,
    pub of: usize,
    pub ahead: usize,
}

/// The version that stands in a read-out, the last of its `versions`: its holder, nobody under the
/// close's, what the record took it by and when.
#[derive(Debug, PartialEq, Eq)]
pub struct LastVersion {
    pub holder: Option<String>,
    pub cause: &'static str,
    pub at: SystemTime,
}

/// What a read-out tells of one answer, by [`verdict_of`].
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Counted,
    /// Refused, for the reason that its entry states, with the version that stands where the answer's
    /// name holds an earlier one of the read-out. The reason says what the judging task found, and the
    /// version can be later than that task.
    Refused(String, Option<LastVersion>),
    /// Refused, and later refusals of its group dropped its entry: each count that the read-out
    /// states, by its group's name, or none for the group of all others.
    Dropped(Vec<(Option<String>, u64)>),
    /// An earlier task of the same moment read an equal answer, so that no entry of that moment is told
    /// as this answer's.
    Shared,
    /// The read-out left entries of `answers` out under its cap, and this answer's can be among them.
    LeftOut,
    /// No entry stands at the task's time, and none was dropped or left out that can be this one.
    Elsewhere,
    /// More entries stand at the task's time than answers that it read, and enough refused ones, of
    /// this answer's group where the read-out tells it, to have dropped this one's.
    Crowded,
}

/// The verdict of the answer `judged` by the read-out `text`, whose `version` is held to this
/// build's ahead of every other member. Beside the lists of answers it reads the versions and the
/// request alone, neither of which refuses the verdict by a fault. An entry names no signal, so the
/// answer's own is the one at its place among those of its name and version at its task's time, to
/// the millisecond. Where a completed task ahead of that one started in the same millisecond and read
/// an answer of that name and version, the two tasks' entries share that moment and nothing in the
/// read-out tells them apart, so no verdict is read, ahead of every look at the entries. The answer of
/// the earlier of two such tasks keeps its verdict while its entry stands, since that entry is the
/// first of the moment. A task's first such answer alone can count: a refused one changes nothing that
/// a second of the same words would meet otherwise. The record drops and the cap leaves out the
/// earliest entries, a counted one by the cap alone, so where fewer refused ones stand than the task
/// read, those of the last answers do. A read can show answers that came behind the task at its time,
/// judged behind its ends (issue 122): the own entry stays ahead of theirs, but for one that [`KEPT`]
/// or more refusals of its own group dropped. The group is told by [`grouped`]; where the read-out
/// does not tell it, as where its cap left versions out, every refused entry at that time counts.
/// Where the cap left answers out and none older than the task's time stands, the own entry can be
/// among those left out, and no entry that stands is taken for it. Where an older one stands, the
/// answers left out change nothing of the verdict.
pub fn verdict_of(text: &str, judged: &Sent) -> Result<Verdict, FormatError> {
    let mut fields = Fields::parse(text.as_bytes())?;
    let written = rfc3339(judged.at);
    let at_its_moment = |at: SystemTime| rfc3339(at) == written;
    if judged.before.is_some_and(at_its_moment) {
        return Ok(Verdict::Shared);
    }
    let left_out: BTreeMap<String, u64> = fields.take("left_out")?.unwrap_or_default();
    let answers: Vec<Answer> = listed(&mut fields, "answers")?;
    let refusals: Counts = fields.take("refused")?.unwrap_or_default();
    let same = |a: &&Answer| a.name.as_ref() == Some(&judged.name) && a.version == judged.version;
    let shown = || answers.iter().filter(|a| at_its_moment(a.at.0));
    // The oldest are left out first, so an older entry that stands shows those of this time whole.
    let older = |a: &Answer| a.at.0 < judged.at && !at_its_moment(a.at.0);
    if left_out.contains_key("answers") && !answers.iter().any(older) {
        return Ok(Verdict::LeftOut);
    }
    // Neither member's fault refuses the verdict: where the groups are not told, each reads as none.
    let versions: Option<Vec<Version>> = listed(&mut fields, "versions").ok();
    let whole = versions.as_ref();
    let whole = whole.filter(|_| !left_out.contains_key("versions"));
    let request = request_of(text).ok();
    let told = whole.zip(request.map(|request| request.pair().is_some()));
    let group = |name: Option<&str>| {
        let (versions, paired) = told.as_ref()?;
        let held = grouped(versions, *paired, name, Moment(judged.at));
        name.filter(|_| held).map(str::to_owned)
    };
    let own = group(Some(&judged.name));
    let refused = |a: &&Answer| a.verdict == "refused" && group(a.name.as_deref()) == own;
    if shown().count() > judged.read && shown().filter(refused).count() as u64 >= KEPT {
        return Ok(Verdict::Crowded);
    }
    let same = answers.iter().filter(same);
    let (own, others): (Vec<_>, Vec<_>) = same.partition(|a| at_its_moment(a.at.0));
    let counts = |a: &&Answer| a.verdict == "counted";
    let counted = own.first().is_some_and(counts);
    if counted && judged.ahead == 0 {
        return Ok(Verdict::Counted);
    }
    let first = usize::from(counted);
    let dropped = judged.of.saturating_sub(own.len());
    let place = judged.ahead.checked_sub(dropped).filter(|n| *n >= first);
    let entry = place.and_then(|n| own.get(n));
    if let Some(reason) = entry.and_then(|a| a.reason.clone()) {
        let stands = versions.as_deref().and_then(<[Version]>::split_last);
        let holds = |v: &Version| v.holder.as_ref() == Some(&judged.name);
        let former = |(_, earlier): &(_, &[Version])| earlier.iter().any(holds);
        let stands = stands.filter(former).map(|(version, _)| LastVersion {
            holder: version.holder.clone(),
            cause: version.cause,
            at: version.at.0,
        });
        return Ok(Verdict::Refused(reason, stands));
    }
    let held = refusals.held.into_iter();
    let held = held.map(|row| (Some(row.name), row.count));
    let others_count = refusals.others.map(|count| (None, count));
    let stated: Vec<_> = held.chain(others_count).collect();
    // A counted entry is never dropped, so one behind the task can be this answer's own. A count of
    // another name's group tells nothing of this answer, whose group is its name's or the others'.
    let later = |a: &&Answer| counts(a) && a.at.0 > judged.at;
    let own_group =
        |(name, _): &(Option<String>, u64)| name.as_ref().is_none_or(|name| *name == judged.name);
    if !stated.iter().any(own_group) || others.iter().any(later) {
        return Ok(Verdict::Elsewhere);
    }
    Ok(Verdict::Dropped(stated))
}

/// Returns the installation outcome for the resume that raised `version`.
pub fn raised(text: &str, version: u64) -> Option<Result<SystemTime, String>> {
    let read = Record::read_in(text).ok()?;
    let resumed = read.resumed().filter(|r| r.version == version)?;
    match read.ended().filter(|_| read.result.is_none()) {
        Some(line) => Some(Err(line)),
        None => resumed.installed.then_some(Ok(resumed.started_at)),
    }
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
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
}

/// The record behind `event`, which reached it in a task at the workflow's time `at`, read behind
/// the deadlines that `at` reaches; the end of a laying that stands is read ahead of them, which
/// lists its instruction and changes no control, and so is a cancel request, which ends the duty
/// as the request's deadline does, ahead of a handoff that is due, or, while an install of a
/// resumed duty is open that the deadline waits for, leaves the record equal. An answer is kept
/// with its verdict; a refused
/// one changes its group's count and the group's last [`KEPT`] entries, and nothing else. A
/// transfer that [`Record::refusal`] takes raises the version for its
/// holder, and a refused one changes nothing. The resolution's return takes its holding under
/// the first version, or fails the assignment where it found none; a pair that
/// `Holding::check` refuses is a resolution that found none. Any other event the record
/// does not wait for leaves it equal: the end of a laying of another name or version than the
/// one to lay, or one laid while the duty moves or owes a resume's settling read, the end of an
/// entry that is not open, a timer, a second reply's end.
pub fn transition(record: Record, event: &Event, at: SystemTime) -> Record {
    let mut record = step(record, event, at, false);
    record.reckon(at, false);
    record
}

/// [`transition`] ahead of its last reading of the deadlines, which [`task`] makes behind all the
/// task's events: so a cancel request in the task of a laying that stands meets no handoff between
/// the two. `asked` says that a cancel request stands ahead of `event` in the task.
fn step(mut record: Record, event: &Event, at: SystemTime, asked: bool) -> Record {
    let cancelled = *event == Event::Cancelled;
    // A duty that closes keeps its close's install, also where a message of this task read the
    // request's deadline and so opened it.
    if cancelled && record.running() {
        record.unstart();
    }
    if !matches!(
        event,
        Event::Laid {
            ended: Laying::Laid,
            ..
        }
    ) {
        record.reckon(at, asked || cancelled);
    }
    let opened = record.opened.clone();
    match (opened, event) {
        (_, Event::Answer { name, authority }) => {
            let name = name.as_deref().map_err(String::as_str);
            record.judge(name, *authority, at)
        }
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
            && !record.moving()
            && !record.settling() =>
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
                    record.tried = Some((name.clone(), *version, cut(reason)));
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
            // The engine carried the pair, so the record holds it to the holders' check itself.
            let checked = resolved.clone().and_then(|holding| {
                let refused = |e| format!("the address's pair: {e}");
                holding.check().map(|()| holding).map_err(refused)
            });
            match checked {
                Ok(holding) => {
                    record.hold(holding, at);
                    // The duty's deadline, which an unassigned duty leaves unread, is read now.
                    record.reckon(at, asked);
                }
                Err(reason) => {
                    record.instructions.push(Instruction {
                        to: None,
                        version: FIRST,
                        file: None,
                        at: Moment(at),
                        outcome: "failed",
                        reason: Some(cut(&reason)),
                    });
                    record.fail(at);
                }
            }
        }
        (_, Event::Installed { number, ended }) => record.installed(*number, ended, at, asked),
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
    record
}

/// What `record` keeps open, in the order a driver starts it: while a stage is open and the
/// duty does not close, the request's timer; in the assignment of an unassigned duty, the
/// resolution alone; in any other assignment, the duty's timer until a
/// task reads the duty's deadline; the open install, application or read, or the timer of the
/// next attempt where it waits behind a failed one; in the assignment of
/// a duty that is held, the holder's laying under the present version while its instruction
/// does not stand, and the awaited answer, neither of them while a resumed duty waits for the
/// read that settles the application it came with. A closing duty keeps its install or its read open
/// alone; once the result is fixed, the reply alone until it ends; then nothing. A timer names
/// a moment the task that named it has not reached, but for one that waits for the return of a
/// resume's install.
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
    open.extend(action.or(record.wait().map(|_| timer(Deadline::Attempt))));
    let waits = record.moving() || record.settling();
    if let (Opened::Assignment { laid }, false, Some(name)) = (opened, waits, &record.holder) {
        if !laid {
            let (name, version) = (name.clone(), record.version());
            open.push(Open::Lay { name, version });
        }
        open.push(Open::Answer);
    }
    open
}

/// Whether `record` stands at a safe pause (the parent's D4): it is not closing, what it keeps
/// open names its deadlines' timers and the awaited answer and nothing else, no action reads
/// `open`, and, while the duty is open, each action that reads `unknown` owes nothing by the
/// writer's own test, `Record::owed`, by which a duty that ends over it does not close: a read
/// behind it stated the change present or absent, and a later version's install fences it where it
/// is an application. A closed duty whose reply has ended, or that a resume ended with no reply,
/// owes nothing on an earlier attempt.
/// A safe pause's timers are the request's deadline and the duty's deadline alone. The timer of
/// a next attempt on the target is no deadline's: a record that keeps it open stands at no safe
/// pause, and the refusal names that timer, the attempt's kind and its due moment (issue 135).
/// A laying whose tries the engine ended at their bound is still named: its record stands at no
/// safe pause until a task reads the deadline that bounds them or stops naming it (issue 154).
/// An install that spent its attempts waits for nothing. The refusal names the close, with what its
/// install's end without a return leaves of this record, the first
/// other item the record keeps open, or the first action that reads `open` or owes.
pub fn safe_pause(record: &Record) -> Result<(), String> {
    if let Some(Opened::Closing(stage)) = &record.opened {
        let ends = match stage {
            _ if unadmitted(&record.actions) => "ends the duty with no result and no reply",
            Stage::Assignment => "fixes the failed assignment with nothing stated of the target",
            _ => "fixes `unread` with no read",
        };
        let stage = stage.name();
        return Err(format!(
            "the duty closes at the {stage}: its close's read fixes the result, or its close's \
             install ends without returning, which {ends}"
        ));
    }
    let open = open(record);
    let rests = |item: &Open| match item {
        Open::Timer { deadline, .. } => *deadline != Deadline::Attempt,
        item => matches!(item, Open::Answer),
    };
    if let Some(item) = open.iter().find(|item| !rests(item)) {
        let waits = match (item, record.next()) {
            (Open::Timer { .. }, Some(kind)) => format!(", the wait for its next {kind}"),
            _ => String::new(),
        };
        return Err(format!(
            "the record keeps open: {}{waits}",
            record.describe(item)
        ));
    }
    // The first such entry in the list's order is the last that the walk from its end gives.
    let unsettled = |a: &&Action| record.opened.is_some() || a.outcome == "open";
    if let Some(action) = record.owed().filter(unsettled).last() {
        let (number, kind, outcome) = (action.number, action.kind, action.outcome);
        let owes = match kind {
            _ if outcome == "open" => "",
            "apply" if record.fence() <= action.version => ": no later version's install fences it",
            _ => ": no read behind it stated the change present or absent",
        };
        return Err(format!("action {number} ({kind}) reads {outcome}{owes}"));
    }
    Ok(())
}

/// The record behind the events of one workflow task, which reached it together at the
/// workflow's time `at`: each event through [`transition`] in the order [`Event`] writes for one
/// task, with the deadlines that `at` reaches read behind a laying that stands and ahead of the
/// rest. So an answer or a stage's end in a task at or behind the request's deadline counts for
/// nothing, an answer in a task at or behind the duty's deadline meets the handoff, and an end
/// comes behind the answers and transfers. A laying that a step of the task stopped naming with no
/// end of it among the task's events is listed as failed where that step read the deadline that
/// bounds its tries, or a cancel request, which came ahead of its end, or where the engine had
/// ended its tries
/// ahead of that deadline, with their last error; an end behind it counts for nothing. Last, as the
/// driver's step that starts what the record
/// names, it opens the action that is due, so an entry stands only for an action the driver
/// starts, but where a later step of this task ends the entry first, as a further version does an
/// install's: such an entry ends `unknown` and is never started. A transfer or the duty's end in the
/// task of an answer that made an application due
/// finds no entry of it (panel finding C21).
///
/// The events reached the task from outside it: answers, transfers, and each end, once, of what
/// the record named ahead of the task. An end that names an entry which an earlier event of the
/// same batch opened is passed over, since nothing started that entry yet.
///
/// A cancel request is read as the request's deadline is from its place among the events on. So one
/// that waits for an open install of a resumed duty ends the duty in the task of that install's end,
/// ahead of the handoff, the read and the retry that the end would bring.
pub fn task(record: Record, mut events: Vec<Event>, at: SystemTime) -> Record {
    let entries = record.actions.len();
    events.retain(|event| match event {
        Event::Installed { number, .. }
        | Event::Applied { number, .. }
        | Event::Verified { number, .. } => *number <= entries,
        _ => true,
    });
    events.sort_by_key(Event::place);
    let (mut record, mut asked) = (record, false);
    for event in &events {
        record = step(record, event, at, asked);
        asked |= *event == Event::Cancelled;
    }
    record.reckon(at, asked);
    let ended = |u: &Unnamed| u.at == at && (u.overtaken.is_some() || u.tried.is_some());
    if let Some(unnamed) = record.unnamed.take_if(|u| ended(u)) {
        let by = unnamed.overtaken.unwrap_or("the request's deadline");
        let reason = format!("{by} came ahead of its end");
        let reason = unnamed.tried.clone().unwrap_or(reason);
        record.list(&unnamed.name, unnamed.version, Some(&reason), at);
    }
    record.advance(at);
    record.driven = record.actions.len();
    record
}
