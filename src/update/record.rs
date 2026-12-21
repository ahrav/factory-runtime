//! The record of one dashboard update, and the two functions over it: [`transition`] gives the
//! record behind one event at the task's time, and [`open`] names what a record keeps open.
//! Neither reads a clock, a file or an engine: the task's time is an argument. [`task`] applies
//! the events of one workflow task in their one written order, [`Record::read_out`] writes a
//! record whole as one JSON object, [`Record::read_in`] reads that text back into the record, and
//! [`safe_pause`] tells whether a record stands at a safe pause.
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
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::de::{self, DeserializeOwned};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::value::RawValue;
use serde_json::Value;

pub(crate) use super::format::shown;
use super::format::{
    check_id, parse_rfc3339, refuse, rfc3339, Fields, FormatError, MOMENT_FORM, VERSION,
};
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

impl Deadline {
    /// The deadline's name as the read-out spells it.
    fn name(self) -> &'static str {
        match self {
            Deadline::Duty => "duty",
            Deadline::Request => "request",
        }
    }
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
    one_of(deserializer, &["accepted", "transfer", "deadline"])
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

/// An authority version: its holder, why the record took it and when, and when its install
/// returned; the first version takes no install.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Version {
    version: u64,
    holder: String,
    #[serde(deserialize_with = "cause")]
    cause: Word,
    at: Moment,
    #[serde(skip_serializing_if = "Option::is_none")]
    installed_at: Option<Moment>,
}

/// An instruction that stands: to whom, its version, its file, and when its laying ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Instruction {
    to: String,
    version: u64,
    file: PathBuf,
    at: Moment,
}

/// An answer the record read: its name and the version it named where it names them, when, and
/// `counted`, or `refused` with the reason.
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
}

/// An install, an application or a verification the record opened, which the driver starts as
/// one activity with the engine's retries inside it; its `outcome` reads `open`, `completed`,
/// `failed`, `refused`, or `unknown` where the duty moved while it was open.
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

    /// The target's revision as the latest verification read it; none ahead of the first.
    pub fn target_revision(&self) -> Option<&str> {
        verification(&self.actions).and_then(|action| action.revision.as_deref())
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
    /// each entry of `instructions`, then the evidence of each entry of `actions` that states one.
    pub fn files(&self) -> Vec<&Path> {
        let instructions = self.instructions.iter().map(|i| i.file.as_path());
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
    /// stands, the open stage from
    /// `state` and the entries (the answer that counted under the present version, the last
    /// action under it, and the instruction that stands for the holder under the present
    /// version), whether a task read the duty's deadline from the duty's timer in `open`, the name
    /// whose answer counted under the present version from `answers`, and the result from that
    /// answer and the verification under the present version.
    /// It checks no derived field by itself: the record it builds must read out equal to `text`
    /// byte for byte, else `text` is refused with the line and the member where the two first
    /// differ. Beside that comparison it refuses a text that is not one JSON object of `version`
    /// 0, a member or an entry's field of another name, a word or a moment of another form, or a
    /// request its reader refuses, and it holds the entries to one another, each refusal by its
    /// field, as `docs/MIGRATION.md` states them one by one: `versions` to the first holding and
    /// then the next number by a transfer to a name that a transfer takes or by the duty's
    /// deadline to the successor, at moments that follow one another, with each later one's
    /// install's return between its step and the next; each instruction to a version its name
    /// held at its moment behind that return and to the request's file for that name, as text;
    /// each counted answer to a version that stood at its moment behind that return, under the
    /// version it counts under, a later one under a later version; the actions to those answers,
    /// to each other, to that line of versions, to the installs' returns and to what each wrote;
    /// and
    /// a held assignment's duty's timer to the versions and to the moments of its entries. A moment
    /// of the request's deadline's own millisecond reads in, since the form cannot tell it from one
    /// just ahead of a deadline that falls inside that millisecond.
    /// The result of a reply not yet written is rebuilt and never read out, so the comparison
    /// does not hold it.
    ///
    /// The rule has four limits. It cannot tell the read-out of one state from an edit that
    /// gives the read-out of another: the text of a pending reply with its one open item taken
    /// out is the text of a spent one. The moments of the stages' ends, which the read-out does
    /// not state, are filled where the entries' moments give them: the answer that counted, each
    /// application's and verification's end, and the end of an install that the target refused,
    /// which closes the assignment; an end that the request's deadline or a failed laying made is
    /// left out. What one task alone reads is not stated either: the laying that the record stopped
    /// naming in its last task comes back as none, the moment that named the present laying as
    /// the last version's step or its install's return, and, behind the assignment, the reading
    /// of the duty's deadline as whether a version by the deadline stands. And every moment comes
    /// back to the millisecond.
    pub fn read_in(text: &str) -> Result<Record, FormatError> {
        let mut fields = Fields::parse(text.as_bytes())?;
        let request = Request::parse(fields.require("request")?)
            .map_err(|e| refuse("request", e.to_string()))?;
        let Moment(accepted_at) = fields.require("accepted_at")?;
        let state = fields.string("state")?;
        let versions: Vec<Version> = listed(&mut fields, "versions")?;
        let successor: Option<String> = fields.take("successor")?;
        // The first version is the holding's, by the one step that takes it: the request's pair
        // at the acceptance, or, for a request that names none, what the resolution of its
        // address returned, at that moment, under the pair's rules. A transfer or the duty's
        // deadline makes each later version, which takes the next number.
        let mut record = Record::accept(request, accepted_at);
        let resolved = (record.request.pair(), versions.first(), successor);
        if let (None, Some(first), Some(successor)) = resolved {
            let (owner, at) = (first.holder.clone(), first.at.0);
            let holding = Holding { owner, successor };
            holding.check().map_err(|e| match e.field() {
                Some("owner") => refuse("versions", format!("the first holder: {e}")),
                _ => e,
            })?;
            record.hold(holding, at);
        }
        let (duty, close) = (record.due(Deadline::Duty), record.due(Deadline::Request));
        // Each later version is another name's, at no moment ahead of the one before and none behind
        // the request's deadline, which closes the duty; the deadline's is the successor's, at or
        // behind the duty's deadline, and once; a transfer's is a name that a transfer takes.
        let raised = |(entry, before): (&Version, &Version)| {
            let moment = before.at.0 <= entry.at.0 && entry.at.0 <= close;
            let handed = entry.cause != "deadline"
                || record.successor.as_ref() == Some(&entry.holder) && duty <= entry.at.0;
            let named = entry.cause != "transfer" || unnameable(&entry.holder).is_none();
            entry.cause != "accepted"
                && named
                && before.version.checked_add(1) == Some(entry.version)
                && entry.holder != before.holder
                && moment
                && handed
        };
        // The first version takes no install; a later one's install returned, where it did, at
        // no moment ahead of the version's step, none behind the request's deadline, and ahead of
        // the next version's step, behind which its return counts for nothing (issue 29).
        let installed = |(n, entry): (usize, &Version)| {
            let next = versions.get(n + 1).map(|next| next.at.0);
            entry.installed_at.is_none_or(|Moment(at)| {
                n > 0 && entry.at.0 <= at && at <= close && next.is_none_or(|next| at <= next)
            })
        };
        let mut later = versions.iter().skip(1).zip(&versions);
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
                before and none behind the request's deadline, and an install's return on a later \
                version alone, at or behind its step and ahead of the next one's";
            return Err(refuse("versions", problem));
        }
        // The moment that named the present laying: the first version's step, or the return of
        // a later version's install.
        let last = versions.last();
        record.named_since =
            last.map_or(accepted_at, |last| last.installed_at.unwrap_or(last.at).0);
        record.holder = last.map(|last| last.holder.clone());
        record.versions = versions;
        let version = record.version();
        let open: Vec<Value> = listed(&mut fields, "open")?;
        let instructions: Vec<Instruction> = listed(&mut fields, "instructions")?;
        let answers: Vec<Answer> = listed(&mut fields, "answers")?;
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
        // An instruction is laid for the holder of the version it states while that version
        // stands and its install has returned, so none stands for a name ahead of the step that
        // hands it the duty, and a laying that ends behind the next version's step is listed
        // nowhere.
        let unheld = |laid: &&Instruction| {
            let held = |v: &Version| {
                v.version == laid.version && v.holder == laid.to && admits(v, laid.at.0)
            };
            !stood(&record.versions, laid.at.0).any(held)
        };
        if let Some(laid) = instructions.iter().find(unheld) {
            let problem = format!(
                "an instruction to {:?} under version {}, which that name did not hold at its \
                 moment with its install returned",
                laid.to, laid.version
            );
            return Err(refuse("instructions", problem));
        }
        // An instruction's file is the request's for its name, which the laying writes, compared as
        // text, as the checkpoint's paths are.
        let misfiled = |laid: &&Instruction| {
            laid.file.as_os_str() != record.request.instruction(&laid.to).as_os_str()
        };
        if let Some(laid) = instructions.iter().find(misfiled) {
            let problem = format!(
                "an instruction to {:?} of the file {}, where the request's for that name is {}",
                laid.to,
                laid.file.display(),
                record.request.instruction(&laid.to).display()
            );
            return Err(refuse("instructions", problem));
        }
        let kinds: Vec<&str> = open
            .iter()
            .filter_map(|item| item["kind"].as_str())
            .collect();
        let counted: Vec<&Answer> = answers.iter().filter(|a| a.verdict == "counted").collect();
        // An answer counts in the name of a version that stood at its moment with its install
        // returned, none behind the request's deadline, naming that version, or none where it is
        // the first its name holds. A later one counts only behind a version that gave the stage
        // back to the assignment, so the versions they count under rise; and the duty's deadline
        // hands the duty over ahead of each one behind that deadline's millisecond, which can
        // hold an answer ahead of the deadline, and ahead of one that no transfer between them
        // gave back to the assignment.
        let first_held = |name: &str| record.versions.iter().find(|v| v.holder == name);
        // The version an answer counts under: the one it names, or the first its name held.
        let effective = |answer: &Answer| {
            let first = answer.name.as_deref().and_then(first_held);
            answer.version.or(first.map(|v| v.version))
        };
        let counts = |answer: &Answer| {
            let by = |v: &Version| {
                answer.name.as_ref() == Some(&v.holder)
                    && effective(answer) == Some(v.version)
                    && admits(v, answer.at.0)
            };
            answer.at.0 <= close && stood(&record.versions, answer.at.0).any(by)
        };
        let handed_at = record.versions.iter().find(|v| v.cause == "deadline");
        let late = |answer: &Answer| {
            handed_at.is_some_and(|v| {
                let ahead = effective(answer).is_some_and(|counted| counted < v.version);
                ahead && (duty < answer.at.0 || effective(answer) == Some(v.version - 1))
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
        // Each moment the entries state, each a task's.
        let acted = actions
            .iter()
            .flat_map(|a| [Some(a.started_at), a.ended_at]);
        let stated: Vec<SystemTime> = (record.versions.iter())
            .flat_map(|v| [Some(v.at), v.installed_at])
            .chain(acted)
            .flatten()
            .chain(instructions.iter().map(|i| i.at))
            .chain(answers.iter().map(|a| a.at))
            .map(|Moment(at)| at)
            .collect();
        // The duty's deadline hands the duty over in the first task at or behind it that finds
        // the duty held, so no task of a held duty stands behind that deadline's millisecond and
        // ahead of the handoff's; one of the handoff's own millisecond may stand ahead of it.
        let held_from = record.versions.first().map_or(accepted_at, |v| v.at.0);
        let read_ahead = |h: &Version| {
            let between = |&at: &SystemTime| held_from <= at && duty < at && at < h.at.0;
            stated.iter().any(between)
        };
        if handed_at.is_some_and(read_ahead) {
            let problem = "expected the duty's deadline's handoff in the first task at or behind \
                that deadline that found the duty held";
            return Err(refuse("versions", problem));
        }
        // The stage's rebuild reads the entries, and the comparison below holds `open` to it: an
        // instruction stands for the holder under the present version once laid, and the answer
        // that counted under the present version opens the application, which its verification
        // follows; a later version gives the stage back to the assignment.
        let current = counted
            .iter()
            .copied()
            .find(|a| effective(a) == Some(version));
        let stands = |laid: &Instruction| Some(&laid.to) == record.holder.as_ref();
        let last_of = |kind: &str| {
            let under = |a: &&Action| a.kind == kind && a.version == version;
            actions.iter().rev().find(under)
        };
        let opened = match (state.as_str(), current) {
            ("closed", _) => None,
            (_, Some(_)) if last_of("verify").is_some() => Some(Opened::Verification),
            (_, Some(_)) => Some(Opened::Application),
            (_, None) => Some(Opened::Assignment {
                laid: instructions
                    .iter()
                    .any(|laid| stands(laid) && laid.version == version),
            }),
        };
        let mut ends: Vec<(Stage, SystemTime)> = counted
            .iter()
            .map(|answer| (Stage::Assignment, answer.at.0))
            .collect();
        for (n, action) in actions.iter().enumerate() {
            // An action's end and its moment are written together, and an open one states none;
            // it ends at no moment ahead of its start, and none behind the request's deadline.
            let ends_late = action
                .ended_at
                .is_some_and(|Moment(at)| at < action.started_at.0 || close < at);
            if action.number != n + 1
                || (action.outcome == "open") == action.ended_at.is_some()
                || ends_late
            {
                let problem = format!(
                    "action {}: expected the number of its place, and an end moment with an \
                     ended outcome alone, at or behind its start and none behind the request's \
                     deadline",
                    action.number
                );
                return Err(refuse("actions", problem));
            }
            let stage = match action.kind {
                "apply" => Some(Stage::Application),
                "verify" => Some(Stage::Verification),
                "install" if action.outcome == "refused" => Some(Stage::Assignment),
                _ => None,
            };
            ends.extend(stage.zip(action.ended_at.map(|Moment(at)| at)));
        }
        ends.sort_by_key(|(_, at)| *at);
        // The actions follow the versions, the counted answers and each other (the second round's
        // C9 and C10, and issue 29): each later version's install opens at its step in its
        // holder's name, an application at a counted answer's moment in its name, a verification
        // at a passed application's end, each under a version that stood at its start, in the
        // order they opened, and a revision stands on a verification beside the evidence that
        // gives it. The next version's step ends each one still open `unknown`, an end the
        // record read came ahead of it, and one that closes the duty is its last action. A
        // deadline closes a duty over an open action and ends none.
        let version_of = |v: u64| record.versions.iter().find(|entry| entry.version == v);
        let follows = |(n, action): (usize, &Action)| {
            let start = action.started_at.0;
            let placed = match action.kind {
                "install" => version_of(action.version).is_some_and(|v| {
                    v.version > FIRST
                        && v.at == action.started_at
                        && action.holder.as_ref() == Some(&v.holder)
                }),
                "apply" => counted.iter().any(|a| {
                    a.at == action.started_at
                        && action.holder == a.name
                        && Some(action.version) == effective(a)
                }),
                _ => actions[..n].iter().any(|p| {
                    p.kind == "apply"
                        && p.outcome == "completed"
                        && p.ended_at == Some(action.started_at)
                        && p.version == action.version
                        && p.holder == action.holder
                }),
            };
            let under = |v: &Version| {
                action.holder.as_ref() == Some(&v.holder) && action.version == v.version
            };
            let read =
                action.revision.is_none() || action.kind == "verify" && action.evidence.is_some();
            // The next version, found with no arithmetic past the form's greatest number; an
            // action under a version that `versions` does not give stood under none.
            let raise = (action.version.checked_add(1).and_then(version_of)).map(|next| next.at);
            let blank = action.evidence.is_none() && action.revision.is_none();
            // An open action has written nothing yet, one the next step ended `unknown` neither,
            // and a completed one names its evidence; a verification is never refused.
            let ended = match action.outcome {
                "open" => blank && raise.is_none(),
                "unknown" => blank && raise.is_some() && action.ended_at == raise,
                "completed" => action.evidence.is_some(),
                "refused" => action.kind != "verify",
                _ => true,
            };
            let ahead = action.outcome == "unknown"
                || (action.ended_at.zip(raise)).is_none_or(|(end, raise)| end.0 <= raise.0);
            let closes = matches!(
                (action.kind, action.outcome),
                ("install", "refused")
                    | ("apply", "refused" | "failed")
                    | ("verify", "completed" | "failed")
            );
            let last = !closes || state == "closed" && n + 1 == actions.len() && raise.is_none();
            // A version's install returned where its entry completed, at that entry's end.
            let returned = action.kind != "install"
                || version_of(action.version).is_some_and(|v| match action.outcome {
                    "completed" => v.installed_at == action.ended_at,
                    _ => v.installed_at.is_none(),
                });
            placed
                && read
                && ended
                && ahead
                && last
                && returned
                && stood(&record.versions, start).any(under)
        };
        let of = |kind: &'static str| actions.iter().filter(move |a| a.kind == kind);
        let installs: Vec<u64> = of("install").map(|a| a.version).collect();
        let raises: Vec<u64> = record.versions.iter().skip(1).map(|v| v.version).collect();
        // Each counted answer has its own application, the two keyed alike: the version, the
        // name and the moment;
        let applied: Vec<_> = (of("apply"))
            .map(|a| (Some(a.version), a.holder.as_ref(), a.started_at))
            .collect();
        let answered: Vec<_> = (counted.iter())
            .map(|a| (effective(a), a.name.as_ref(), a.at))
            .collect();
        // and each passed application its own verification, at its end.
        let passes: Vec<_> = (of("apply").filter(|a| a.outcome == "completed"))
            .map(|a| (a.version, a.holder.as_ref(), a.ended_at))
            .collect();
        let verifies: Vec<_> = (of("verify"))
            .map(|a| (a.version, a.holder.as_ref(), Some(a.started_at)))
            .collect();
        let paired = installs == raises && applied == answered && verifies == passes;
        let ordered = actions
            .windows(2)
            .all(|pair| pair[0].started_at.0 <= pair[1].started_at.0);
        // A stage that stands open runs its last action.
        let running = match &opened {
            Some(Opened::Application) => last_of("apply").is_some_and(|a| a.outcome == "open"),
            Some(Opened::Verification) => last_of("verify").is_some_and(|a| a.outcome == "open"),
            _ => true,
        };
        if !paired || !ordered || !running || !actions.iter().enumerate().all(follows) {
            let problem = "expected an install at each later version's step in its holder's \
                name, an application in each counted answer's name at its moment, and behind a \
                passed one alone a verification, each under a version that stood at its start, \
                in the order they opened, with a revision on a verification's evidence alone";
            return Err(refuse("actions", problem));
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
        let succeeds = |entry: &Version| Some(&entry.holder) == record.successor.as_ref();
        let passed = stood(&record.versions, duty).any(succeeds);
        let returned = counted.iter().any(|a| {
            let next = effective(a).and_then(|v| v.checked_add(1));
            next.and_then(version_of).is_some_and(|v| duty <= v.at.0)
        });
        let late = stated.iter().any(|at| duty < *at);
        let duty_read = match (&opened, &record.holder) {
            (Some(Opened::Assignment { .. }), Some(_))
                if timed && (handed || late) || !timed && !handed && !passed && !returned =>
            {
                let problem = "expected the duty's timer exactly until a task reads the duty's \
                    deadline, which leaves the duty with the successor or a later holder";
                return Err(refuse("open", problem));
            }
            (Some(Opened::Assignment { .. }), holder) => holder.is_some() && !timed,
            _ => handed,
        };
        let ended = match (current, last_of("verify")) {
            (None, _) => Err((Stage::Assignment, None)),
            (Some(_), None) => Err((Stage::Application, None)),
            (Some(_), Some(action)) => match (action.outcome, &action.evidence) {
                ("completed", Some(evidence)) => Ok(evidence.clone()),
                ("failed", evidence) => Err((Stage::Verification, evidence.clone())),
                _ => Err((Stage::Verification, None)),
            },
        };
        let replied = match (&opened, written) {
            (Some(_), _) => None,
            (None, true) => Some(true),
            (None, false) if kinds.contains(&"reply") => None,
            (None, false) => Some(false),
        };
        record.answered_by = current.and_then(|answer| answer.name.clone());
        record.result = opened.is_none().then_some(ended);
        record.duty_read = duty_read;
        record.opened = opened;
        record.ends = ends;
        record.instructions = instructions;
        record.answers = answers;
        record.actions = actions;
        record.replied = replied;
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
        let out = ReadOut {
            version: VERSION,
            request: self.request.file(),
            accepted_at: Moment(self.accepted_at),
            state: match (&self.opened, &self.holder) {
                (None, _) => "closed",
                (Some(_), None) => "unassigned",
                (Some(_), Some(_)) if self.moving() => "moving",
                (Some(_), Some(_)) => "held",
            },
            holder: self.holder.as_deref(),
            authority_version: self.version(),
            versions: &self.versions,
            successor: self.successor.as_deref(),
            target_revision: self.target_revision(),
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
            unnameable(to)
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

/// A list of the read-out that holds nothing where it is left out.
fn listed<T: DeserializeOwned>(fields: &mut Fields, name: &str) -> Result<Vec<T>, FormatError> {
    Ok(fields.take(name)?.unwrap_or_default())
}

/// The name of the read-out's member that opens on `line`, which stands two spaces in.
fn member(line: &str) -> Option<&str> {
    let name = line.strip_prefix("  \"")?;
    name.split_once('"').map(|(name, _)| name)
}

/// The refusal of `text`, which reads out as `out` once read in: the line of the first byte
/// where the two differ, with the member of `text` that holds that line where one does. A
/// difference at the end of either text, or ahead of the first member, names no member.
fn differ(out: &str, text: &str) -> FormatError {
    let first = out.bytes().zip(text.bytes()).position(|(a, b)| a != b);
    let at = first.unwrap_or(out.len().min(text.len()));
    let line = text.as_bytes()[..at]
        .iter()
        .filter(|b| **b == b'\n')
        .count()
        + 1;
    let named = text.lines().take(line).filter_map(member).last();
    match named.filter(|_| first.is_some()) {
        Some(name) => refuse(
            name,
            format!("the record read in reads out otherwise at line {line}"),
        ),
        None => FormatError::ReadOut { line },
    }
}

/// The last verification among `actions`: the one whose reading the record states.
fn verification(actions: &[Action]) -> Option<&Action> {
    actions.iter().rev().find(|action| action.kind == "verify")
}

/// Why a transfer cannot give the duty to `to`, or none where it can: a name of more than
/// `MAX_NAME_BYTES` bytes, which becomes a directory of its instruction's path, or no id.
fn unnameable(to: &str) -> Option<String> {
    if to.len() > MAX_NAME_BYTES {
        let bytes = to.len();
        Some(format!(
            "a name of {bytes} bytes: expected at most {MAX_NAME_BYTES}"
        ))
    } else {
        check_id("to", to).err().map(|refused| refused.to_string())
    }
}

/// The versions that stood at `at`: each one taken at or ahead of it whose next one, where it has
/// one, was taken at or behind it. Two stand at the moment of a step that took the second.
fn stood(versions: &[Version], at: SystemTime) -> impl Iterator<Item = &Version> {
    let standing = move |(n, v): &(usize, &Version)| {
        v.at.0 <= at && versions.get(n + 1).is_none_or(|next| at <= next.at.0)
    };
    versions.iter().enumerate().filter(standing).map(|(_, v)| v)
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

/// Whether `record` stands at a safe pause (the parent's D4): what it keeps open names timers and
/// the awaited answer and nothing else, and no action reads `open` or `unknown`. D4 passes an
/// `unknown` end behind a later read of its effect, and no read of that kind stands at this base
/// (issue 30 brings it), so every `unknown` end blocks. The refusal names the first other item it
/// keeps open, or the first action that reads `open` or `unknown`.
pub fn safe_pause(record: &Record) -> Result<(), String> {
    let open = open(record);
    let blocks = |item: &&Open| !matches!(item, Open::Timer { .. } | Open::Answer);
    if let Some(item) = open.iter().find(blocks) {
        return Err(format!("the record keeps open: {}", record.describe(item)));
    }
    let unsettled = |a: &&Action| a.outcome == "open" || a.outcome == "unknown";
    if let Some(action) = record.actions.iter().find(unsettled) {
        let (number, kind, outcome) = (action.number, action.kind, action.outcome);
        return Err(format!("action {number} ({kind}) reads {outcome}"));
    }
    Ok(())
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
