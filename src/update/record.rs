//! The record of one dashboard update, and the two functions over it: [`transition`] gives the
//! record behind one event at the task's time, and [`open`] names what a record keeps open.
//! Neither reads a clock, a file or an engine: the task's time is an argument. [`task`] applies
//! the events of one workflow task in their one written order, and [`Record::read_out`] writes a
//! record whole as one JSON object. [`Record::work_state`], [`Record::may_move`] and
//! [`Record::summary`] give what the allocation of the duty's namespace reads of it, and read no
//! clock, file or engine either.
//!
//! The rules are the parent specification's D2 and D3. A duty has an authority version, 1 at the
//! acceptance, and a holder; a transfer that expects the present version raises it by one and
//! names the holder, and the duty's deadline hands the duty to the successor by the same step,
//! once. A task reads in this order: the request's deadline and a handoff that is due, both by
//! the task's time, then the task's answers, its transfers, and last the ends of what the
//! record keeps open; an end of an action the record no longer names counts for nothing. An
//! answer counts where the assignment is open, it is in the holder's name, and it names the
//! present version, or names none while that version is the first its name holds; any other
//! answer changes nothing beyond its own entry. A stage fails where its activity fails or the
//! request's deadline comes over it; one result is fixed once, and one reply writes it.
//!
//! The target admits by version (the parent's D4): a version a transfer or the handoff takes is
//! installed at the target by the applier's command ahead of anything else under it. Until that
//! install has returned the duty is moving: no instruction is laid, no answer counts and nothing
//! else starts under the version, and an install's return makes the duty held under it where it
//! is still the record's version. An install, an application or a verification that is open
//! when the duty moves is left to run, its entry ends `unknown`, and its later end counts for
//! nothing; the duty's next holder is assigned anew. A refusal at the target ends its entry
//! `refused` and is never retried; one under the present version fails its stage. An install
//! whose attempts are spent leaves the duty moving, with nothing started under its version,
//! until the request's deadline fails it, unless a transfer or the handoff takes a further
//! version first.
//!
//! A request that names no pair is unassigned (D8): one activity resolves its address, no answer
//! or transfer counts until it returns, and its return takes the first version at that moment.
//! A resolution that finds no holder fails the assignment at once, and one that returns at or
//! behind the duty's deadline hands the duty to the successor in the same task.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize, Serializer};
use serde_json::value::RawValue;

use super::format::{check_id, rfc3339, VERSION};
use super::request::{APPLY, INSTALL, MAX_NAME_BYTES, VERIFY};
use super::{Holding, Request, RequestFile, Stage, UpdateResult};

/// How an update ended: the verifier's evidence, or the failed stage with the evidence that the
/// verifier's last attempt reported, where it reported one.
pub type Ended = Result<PathBuf, (Stage, Option<PathBuf>)>;

/// The authority version a duty takes at its acceptance.
const FIRST: u64 = 1;

/// How an install or an application ended, by the runner's report alone: status 0 with evidence,
/// a refusal at the target (status 3 with evidence), or any other end, with the evidence it
/// wrote where it wrote one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Acted {
    Completed(PathBuf),
    Refused(Option<PathBuf>),
    Failed(Option<PathBuf>),
}

impl Acted {
    /// The outcome of the action's entry, with its evidence.
    fn entry(&self) -> (&'static str, Option<PathBuf>) {
        match self {
            Acted::Completed(evidence) => ("completed", Some(evidence.clone())),
            Acted::Refused(evidence) => ("refused", evidence.clone()),
            Acted::Failed(evidence) => ("failed", evidence.clone()),
        }
    }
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
    /// The laying of this name's instruction under this version ended: it stands, or its
    /// attempts are spent.
    Laid {
        name: String,
        version: u64,
        ok: bool,
    },
    /// The install of this version ended.
    Installed { version: u64, ended: Acted },
    /// The application under this version ended.
    Applied { version: u64, ended: Acted },
    /// The verification under this version ended: it passed with what its evidence states, or
    /// its attempts are spent, with what the last one's evidence states where it wrote one.
    Verified {
        version: u64,
        ended: Result<Reading, Option<Reading>>,
    },
    /// The reply ended: the result is written, or the reply's attempts are spent.
    Replied { ok: bool },
    /// The timer of this deadline fired. It wakes the workflow and decides nothing: a deadline
    /// counts by the task's time.
    Due(Deadline),
    /// The resolution of the request's address ended: the holding it found, or none where the
    /// file names none or the resolution's attempts are spent.
    Resolved(Option<Holding>),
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
            Event::Laid { ok: true, .. } => 0,
            Event::Answer { .. } => 1,
            Event::Transfer { .. } => 2,
            _ => 3,
        }
    }
}

/// What a record keeps open, which [`open`] names. A driver starts each once.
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
    /// Install this version at the target.
    Install { version: u64 },
    /// Apply the change under this version.
    Apply { version: u64 },
    /// Verify the change under this version.
    Verify { version: u64 },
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
    /// Whether the duty may move: it is held, no answer counted and no task read its own
    /// deadline.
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

/// A moment of the record, which reads out as RFC 3339 in UTC to the millisecond.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Moment(SystemTime);

impl Serialize for Moment {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&rfc3339(self.0))
    }
}

/// An authority version: its holder, why the record took it and when, and when its install
/// returned; the first version takes no install.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct Version {
    version: u64,
    holder: String,
    cause: &'static str,
    at: Moment,
    #[serde(skip_serializing_if = "Option::is_none")]
    installed_at: Option<Moment>,
}

/// An instruction that stands: to whom, its version, its file, and when its laying ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct Instruction {
    to: String,
    version: u64,
    file: PathBuf,
    at: Moment,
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

/// An install, an application or a verification the record opened, which the driver starts as
/// one activity with the engine's retries inside it; its `outcome` reads `open`, `completed`,
/// `failed`, `refused`, or `unknown` where the duty moved while it was open.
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
    evidence: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    revision: Option<String>,
}

/// The record of one update: the whole state of its control. It changes by [`transition`]
/// alone. Each moment in it other than `accepted_at` is the workflow's time at the task that
/// made the transition; the version of a request's pair takes `accepted_at`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// The accepted request, which carries its file as the workflow's input held it.
    request: Request,
    /// The workflow's start time as the engine recorded it; both deadlines count from it.
    accepted_at: SystemTime,
    /// The duty's holder: the holder of the version that stands; none while the duty is
    /// unassigned.
    holder: Option<String>,
    /// Each authority version in the order the record took them; the last one stands.
    versions: Vec<Version>,
    /// Whom the duty's deadline hands the duty to; none while the duty is unassigned.
    successor: Option<String>,
    /// Whether the first task at or behind the duty's deadline over an open stage of an assigned
    /// duty has read it.
    duty_read: bool,
    /// The name whose answer counted, once one did.
    answered_by: Option<String>,
    /// The laying the record last stopped naming ahead of its end, with the moment of the task
    /// that stopped naming it: its end in that same task, which the workflow reads behind the
    /// task's messages, still lists its instruction, as a laying that stands is read first.
    unnamed: Option<(String, u64, SystemTime)>,
    /// The moment of the task whose step named the present holder's laying: the acceptance, or
    /// the return of the present version's install.
    named_since: SystemTime,
    /// The stage that is open; none once the result is fixed.
    opened: Option<Opened>,
    /// Each stage that ended, with the moment it ended, in the order of the stages.
    ends: Vec<(Stage, SystemTime)>,
    /// Each instruction that stands, in the order of the layings' ends. A laying whose end
    /// reaches the record behind the answer that counted in an earlier task, or behind the
    /// handoff, is left to run as an action the record no longer names, and stands in no entry.
    instructions: Vec<Instruction>,
    /// Each answer read, in the order of their reading.
    answers: Vec<Answer>,
    /// Each install, application and verification opened, in order.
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
            holder: holding.owner.clone(),
            cause: "accepted",
            at: Moment(at),
            installed_at: None,
        });
        self.holder = Some(holding.owner);
        self.successor = Some(holding.successor);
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

    /// Who holds the duty; none while it is unassigned.
    pub fn holder(&self) -> Option<&str> {
        self.holder.as_deref()
    }

    /// The stage that is open; none once the result is fixed.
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
        let verified = self.actions.iter().rev().find(|a| a.kind == "verify");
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
            Open::Install { .. } => named("install", None, Some(self.request.runs().join(INSTALL))),
            Open::Apply { .. } => named("apply", None, Some(self.request.runs().join(APPLY))),
            Open::Verify { .. } => named("verify", None, Some(self.request.runs().join(VERIFY))),
            Open::Reply { .. } => named("reply", None, Some(self.request.result().to_owned())),
        }
    }

    /// The record's state as its read-out names it: `closed` once the result is fixed, else
    /// `unassigned` while no one holds the duty, else `moving` while the install of the version
    /// that stands has not returned, else `held`.
    fn state(&self) -> &'static str {
        match (&self.opened, &self.holder) {
            (None, _) => "closed",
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
            // An install is an action on the target.
            Open::Install { .. } => Some(WorkState::Active),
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

    /// Whether the duty may move: it is held, no answer counted and no task read its own
    /// deadline. It is false while the duty is moving, until the install of its version returns,
    /// and from the task that reads that deadline on, whoever holds the duty then. A duty that a
    /// transfer took over an open application is assigned anew, so it may move again once it is
    /// held, where no task read its deadline.
    pub fn may_move(&self) -> bool {
        self.state() == "held" && self.answered_by.is_none() && !self.duty_read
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

    /// Whether the duty is moving: a transfer or the handoff took the present version, and its
    /// install has not returned.
    fn moving(&self) -> bool {
        let version = self.versions.last();
        version.is_some_and(|v| v.version > FIRST && v.installed_at.is_none())
    }

    /// The present version, where its install is open.
    fn installing(&self) -> Option<u64> {
        let version = self.version();
        let open = |a: &&Action| a.kind == "install" && a.outcome == "open" && a.version == version;
        self.actions.iter().find(open).map(|action| action.version)
    }

    /// The due moment of `deadline`: the acceptance plus the request's whole seconds.
    fn due(&self, deadline: Deadline) -> SystemTime {
        let seconds = match deadline {
            Deadline::Duty => self.request.duty_deadline_seconds(),
            Deadline::Request => self.request.deadline_seconds(),
        };
        self.accepted_at + Duration::from_secs(seconds)
    }

    /// Reads the deadlines that the task's time `at` reaches, in D2's order: the request's
    /// deadline ends the open stage, and the duty's, read once by the first task at or behind it
    /// that finds the duty assigned, hands the duty to the successor where that task finds the
    /// assignment open and another holder than the successor. So an application that a transfer
    /// behind the duty's deadline gives way to meets no handoff. A second reading at the same time
    /// changes nothing.
    fn reckon(&mut self, at: SystemTime) {
        if self.opened.is_some() && at >= self.due(Deadline::Request) {
            self.close(Err(None), at);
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
    }

    /// Takes the next version at `at` for `to` by `cause`, and opens its install. An install, an
    /// application or a verification that is open is left to run and its entry ends `unknown`; an
    /// open application or verification gives way to an assignment of `to`, and an open
    /// assignment waits for the instruction of `to`, so nothing of a former version closes the
    /// duty ahead of the new version's install (panel finding C11).
    fn raise(&mut self, to: String, cause: &'static str, at: SystemTime) {
        self.unname(at);
        for action in &mut self.actions {
            if action.outcome == "open" {
                action.ended_at = Some(Moment(at));
                action.outcome = "unknown";
            }
        }
        self.versions.push(Version {
            version: self.version() + 1,
            holder: to.clone(),
            cause,
            at: Moment(at),
            installed_at: None,
        });
        match self.opened {
            Some(Opened::Application | Opened::Verification) => {
                let stage = self.stage().expect("a stage is open");
                self.ends.push((stage, at));
                self.answered_by = None;
                self.opened = Some(Opened::Assignment { laid: false });
            }
            Some(Opened::Assignment { .. }) => {
                self.opened = Some(Opened::Assignment { laid: false })
            }
            None => {}
        }
        self.holder = Some(to);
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
    /// line, or none where it takes it. A transfer's validator reads the record as the earlier
    /// messages of its task left it, ahead of that task's deadlines; [`Record::transfer`] reads
    /// it again behind them.
    pub fn refusal(&self, to: &str, expect: u64) -> Option<String> {
        let version = self.version();
        if self.opened.is_none() {
            Some("the duty is closed".to_owned())
        } else if self.holder.is_none() {
            Some("the duty is unassigned".to_owned())
        } else if expect != version {
            Some(format!(
                "expected version {expect}, the duty stands at version {version}"
            ))
        } else if Some(to) == self.holder.as_deref() {
            Some(format!("{to} holds the duty at version {version}"))
        } else {
            target_refusal(to)
        }
    }

    /// Reads an answer in `name` that names `authority` at `at`, and keeps it with its verdict.
    /// It counts where D3 and D8 let it, and then opens the application; any other answer is
    /// refused with its reason and changes nothing else.
    fn judge(&mut self, name: Option<&str>, authority: Option<u64>, at: SystemTime) {
        let version = self.version();
        let first = |name: &str| self.versions.iter().find(|v| v.holder == name);
        let reason = match (&self.opened, self.holder.as_deref(), name, authority) {
            (None, ..) => Some("the duty is closed".to_owned()),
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
            self.answered_by = name.map(str::to_owned);
            self.pass(Opened::Application, "apply", at);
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
        let earlier = matches!(self.unnamed, Some((.., t)) if t == at);
        let started = self.named_since < at && !self.moving();
        let laying = self.opened == Some(Opened::Assignment { laid: false }) && !earlier && started;
        if let Some(holder) = self.holder.clone().filter(|_| laying) {
            self.unnamed = Some((holder, self.version(), at));
        }
    }

    /// Lists the instruction of `name` under `version`, whose laying ended at `at`.
    fn list(&mut self, name: &str, version: u64, at: SystemTime) {
        self.instructions.push(Instruction {
            file: self.request.instruction(name),
            to: name.to_owned(),
            version,
            at: Moment(at),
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

    /// Ends the open stage at `at` and opens `next`, with its action of `kind` under the holder.
    fn pass(&mut self, next: Opened, kind: &'static str, at: SystemTime) {
        self.unname(at);
        self.open_action(kind, at);
        if let Some(opened) = self.opened.replace(next) {
            self.ends.push((opened.stage(), at));
        }
    }

    /// Opens an action of `kind` at `at` under the holder and the present version.
    fn open_action(&mut self, kind: &'static str, at: SystemTime) {
        self.actions.push(Action {
            number: self.actions.len() + 1,
            kind,
            holder: self.holder.clone(),
            version: self.version(),
            started_at: Moment(at),
            ended_at: None,
            outcome: "open",
            evidence: None,
            revision: None,
        });
    }

    /// Ends the open action of `kind` at `at` with `outcome`, its evidence and its revision. At
    /// most one action of each kind is open: a raise ends every open action, and a stage opens
    /// one.
    fn end(
        &mut self,
        kind: &str,
        at: SystemTime,
        outcome: &'static str,
        evidence: Option<PathBuf>,
        revision: Option<String>,
    ) {
        let open = |a: &&mut Action| a.kind == kind && a.outcome == "open";
        if let Some(action) = self.actions.iter_mut().find(open) {
            action.ended_at = Some(Moment(at));
            action.outcome = outcome;
            action.evidence = evidence;
            action.revision = revision;
        }
    }

    /// Ends the open stage at `at` and fixes the result: the verifier's evidence, or the stage's
    /// failure with the evidence the verifier reported where it reported one.
    fn close(&mut self, ended: Result<PathBuf, Option<PathBuf>>, at: SystemTime) {
        self.unname(at);
        if let Some(opened) = self.opened.take() {
            let stage = opened.stage();
            self.ends.push((stage, at));
            self.result = Some(ended.map_err(|evidence| (stage, evidence)));
        }
    }
}

/// Every record uses the same target-name rules.
pub(crate) fn target_refusal(to: &str) -> Option<String> {
    if to.len() > MAX_NAME_BYTES {
        // The name becomes a directory of its instruction's path. commentlint: allow(JUDGE)
        Some(format!(
            "a name of {} bytes: expected at most {MAX_NAME_BYTES}",
            to.len()
        ))
    } else {
        check_id("to", to).err().map(|refused| refused.to_string())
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
/// one to lay, or one laid while the duty moves, the end of an install or an application under
/// a former version, the end of a stage that is not open, a timer, a second reply's end.
pub fn transition(mut record: Record, event: &Event, at: SystemTime) -> Record {
    if !matches!(event, Event::Laid { ok: true, .. }) {
        record.reckon(at);
    }
    let opened = record.opened.clone();
    match (opened, event) {
        (_, Event::Answer { name, authority }) => record.judge(name.as_deref(), *authority, at),
        (_, Event::Transfer { to, expect }) => {
            let _ = record.transfer(to, *expect, at);
        }
        (Some(Opened::Assignment { laid: false }), Event::Laid { name, version, ok })
            if Some(name) == record.holder.as_ref()
                && *version == record.version()
                && !record.moving() =>
        {
            if *ok {
                record.list(name, *version, at);
                record.opened = Some(Opened::Assignment { laid: true });
            } else {
                record.close(Err(None), at);
            }
        }
        (
            _,
            Event::Laid {
                name,
                version,
                ok: true,
            },
        ) if record.unnamed == Some((name.clone(), *version, at)) => {
            record.list(name, *version, at);
        }
        (Some(Opened::Assignment { .. }), Event::Resolved(resolved)) if record.holder.is_none() => {
            match resolved {
                Some(holding) => {
                    record.hold(holding.clone(), at);
                    // The duty's deadline, which an unassigned duty leaves unread, is read now.
                    record.reckon(at);
                }
                None => record.close(Err(None), at),
            }
        }
        (Some(_), Event::Installed { version, ended }) if record.installing() == Some(*version) => {
            let (outcome, evidence) = ended.entry();
            record.end("install", at, outcome, evidence, None);
            match ended {
                Acted::Completed(_) => {
                    if let Some(installed) = record.versions.last_mut() {
                        installed.installed_at = Some(Moment(at));
                    }
                    record.named_since = at;
                }
                Acted::Refused(_) => record.close(Err(None), at),
                Acted::Failed(_) => {}
            }
        }
        (Some(Opened::Application), Event::Applied { version, ended })
            if *version == record.version() =>
        {
            let (outcome, evidence) = ended.entry();
            record.end("apply", at, outcome, evidence, None);
            match ended {
                Acted::Completed(_) => record.pass(Opened::Verification, "verify", at),
                _ => record.close(Err(None), at),
            }
        }
        (Some(Opened::Verification), Event::Verified { version, ended })
            if *version == record.version() =>
        {
            let (evidence, revision) = match ended {
                Ok(read) | Err(Some(read)) => (Some(read.evidence.clone()), read.revision.clone()),
                Err(None) => (None, None),
            };
            let outcome = if ended.is_ok() { "completed" } else { "failed" };
            record.end("verify", at, outcome, evidence.clone(), revision);
            let ended = match evidence {
                Some(evidence) if ended.is_ok() => Ok(evidence),
                evidence => Err(evidence),
            };
            record.close(ended, at);
        }
        (None, Event::Replied { ok }) if record.result.is_some() && record.replied.is_none() => {
            record.replied = Some(*ok);
        }
        _ => {}
    }
    // A laying ends once: its end, whichever, leaves no laying the record stopped naming.
    if let Event::Laid { name, version, .. } = event {
        let ended = |(n, v, t): &(String, u64, SystemTime)| n == name && v == version && *t == at;
        if record.unnamed.as_ref().is_some_and(ended) {
            record.unnamed = None;
        }
    }
    record.reckon(at);
    record
}

/// What `record` keeps open, in the order a driver starts it: the request's timer while a stage
/// is open; in the assignment of an unassigned duty, the resolution alone; in any other
/// assignment, the duty's timer until a task reads the duty's deadline; the install of the
/// present version while it is open; in the assignment of a duty that is held, the holder's
/// laying under the present version while its instruction does not stand, and the awaited
/// answer; the application or the verification; once the result is fixed, the reply alone until
/// it ends; then nothing. A timer names a moment the task that named it has not reached.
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
    if matches!(opened, Opened::Assignment { .. }) && record.holder.is_some() && !record.duty_read {
        open.push(timer(Deadline::Duty));
    }
    if let Some(version) = record.installing() {
        open.push(Open::Install { version });
    }
    match (opened, &record.holder) {
        (Opened::Assignment { .. }, None) => open.push(Open::Resolve),
        (Opened::Assignment { .. }, Some(_)) if record.moving() => {}
        (Opened::Assignment { laid }, Some(holder)) => {
            if !laid {
                let (name, version) = (holder.clone(), record.version());
                open.push(Open::Lay { name, version });
            }
            open.push(Open::Answer);
        }
        (Opened::Application, _) => open.push(Open::Apply {
            version: record.version(),
        }),
        (Opened::Verification, _) => open.push(Open::Verify {
            version: record.version(),
        }),
    }
    open
}

/// The record behind the events of one workflow task, which reached it together at the
/// workflow's time `at`: each event through [`transition`] in the order [`Event`] writes for one
/// task, with the deadlines that `at` reaches read behind a laying that stands and ahead of the
/// rest. So an answer or a stage's end in a task at or behind the request's deadline counts for
/// nothing, an answer in a task at or behind the duty's deadline meets the handoff, and an end
/// comes behind the answers and transfers.
pub fn task(record: Record, mut events: Vec<Event>, at: SystemTime) -> Record {
    events.sort_by_key(Event::place);
    let mut record = (events.iter()).fold(record, |record, event| transition(record, event, at));
    record.reckon(at);
    record
}
