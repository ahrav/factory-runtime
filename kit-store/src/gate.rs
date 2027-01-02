//! The gate: a helper hands a tree in, and one program with the key ships it. A candidate is a directory of the inbox, with its
//! tree, its description and, behind a pass, the outcome.

use crate::channel::{self, overtaken, Channel, Parcel, Shipment};
use crate::deployment::bundle;
use crate::files::{self, At, Res};
use crate::head::{self, Seen};
use crate::lay;
use crate::owed::{self, Approved, State};
use crate::pass::{copy, moment};
use crate::text::rfc3339;
use crate::waits::Kind;
use rustix::fs::{renameat_with, RenameFlags, CWD};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, TryLockError};
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const TREE: &str = "tree";
const CANDIDATE: &str = "candidate.json";
const OUTCOME: &str = "outcome.json";
/// The sum of the archive that a pass began to lay in a channel.
const SENT: &str = "sent";
const LOCK: &str = ".lock";
const PASS: &str = ".pass";
const COPY: &str = "candidate";
/// A finished candidate stays this long as a record.
const STAYS: Duration = Duration::from_secs(30 * 24 * 3600);
/// An owed tree that was refused is looked at again behind this time.
const AGAIN: Duration = Duration::from_secs(3600);
/// A longer wait is a fault of the pass, so that its caller learns of it. A freeze is somebody's word and is none.
const LONG: Duration = Duration::from_secs(3600);
/// A candidate that lacks its join for so long is refused, so a wrong name fails the pass for a day at most.
const UNJOINED: Duration = Duration::from_secs(24 * 3600);
const FROZEN: &str = "it is frozen";
/// `judge` prefixes `AHEAD` with the name of the earlier candidate held for the same kit.
const AHEAD: &str = " of the same kit is ahead of it";
pub const WITHIN: Duration = Duration::from_secs(120);

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Candidate {
    pub kit: String,
    pub contract: String,
    pub checks: BTreeSet<String>,
    pub from: String,
    #[serde(default)]
    pub holds: BTreeSet<String>,
    #[serde(default)]
    pub stages: Option<String>,
    #[serde(default)]
    pub uses: Option<u64>,
    #[serde(default)]
    pub rest: Option<u64>,
    /// The digest of the tree.
    pub digest: String,
    /// When it was handed in, or when an owed tree was approved.
    pub at: String,
    /// The gate took it from the file of expected campaigns.
    #[serde(default)]
    pub owed: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Word {
    Shipped,
    Waits,
    Refused,
}

#[derive(Debug, Deserialize, Serialize)]
struct Outcome {
    outcome: Word,
    why: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kind: Option<Kind>,
    /// The first pass with this outcome.
    since: String,
    /// The number of the release in each channel.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    releases: BTreeMap<String, u64>,
    /// When the gate last asked the check about this candidate, which still waits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    asked: Option<String>,
    /// When a pass first found that this candidate lacks a join. It stays through another wait in between.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unjoined: Option<String>,
}

type Verdict = Result<BTreeMap<String, u64>, (Word, String)>;

fn waits(why: impl Into<String>) -> (Word, String) {
    (Word::Waits, why.into())
}

fn kind_of(why: &str) -> Kind {
    let ahead = why.strip_suffix(AHEAD);
    match () {
        () if why.starts_with(FROZEN) => Kind::Publisher,
        () if ahead.is_some_and(|name| !name.contains(' ')) => Kind::Release,
        () if why.contains(" is not known: ") => Kind::Host,
        () => Kind::Unknown,
    }
}

fn refused(why: impl Into<String>) -> (Word, String) {
    (Word::Refused, why.into())
}

fn older(at: &str, than: Duration) -> bool {
    moment(at)
        .and_then(|at| at.elapsed().ok())
        .is_some_and(|age| age > than)
}

fn name_of(kit: &str, at: &str, digest: &str) -> String {
    let at: String = at.chars().filter(char::is_ascii_digit).collect();
    format!("{kit}-{at}-{}", &digest[..digest.len().min(12)])
}

/// Hands TREE in, each entry of which is open to every login.
pub fn hand_in(inbox: &Path, tree: &Path, candidate: Candidate) -> Res<PathBuf> {
    hand_in_as(inbox, tree, candidate, false)
}

/// Lays a copy of TREE in INBOX as a candidate. It stands there whole or not at all.
/// Its files are open to every login, so a tree with a closed one goes in with OPEN alone.
pub fn hand_in_as(inbox: &Path, tree: &Path, mut candidate: Candidate, open: bool) -> Res<PathBuf> {
    channel::admits(&candidate.kit, &candidate.contract, &candidate.checks)?;
    channel::fits(
        &candidate.kit,
        &candidate.contract,
        &candidate.checks,
        (&candidate.from, &candidate.holds),
    )?;
    files::directory(inbox)?;
    // A home can be a link, and a digest takes no path through one.
    let inbox = &fs::canonicalize(inbox).at(inbox.display())?;
    let given = tree.display().to_string();
    let tree = &fs::canonicalize(tree).at(&given)?;
    if inbox.starts_with(tree) {
        return Err(format!("{}: the inbox lies in the tree", inbox.display()));
    }
    let digest = bundle::digest(tree).at(tree.display())?;
    // `owe` approves a digest, and the path may hold a different tree.
    if candidate.owed && digest != candidate.digest {
        return Err(format!("{given}: it holds the tree {digest}"));
    }
    candidate.digest = digest;
    let new = inbox.join(format!(".hand-in.new-{}", std::process::id()));
    files::remove(&new)?;
    // Behind the digest, so that the modes of all that it covers are read here.
    if !open {
        channel::all_open(tree)?;
    }
    let laid = (|| {
        copy(tree, &new.join(TREE))?;
        if bundle::digest(&new.join(TREE)).at(tree.display())? != candidate.digest {
            return Err(format!("{}: it changed during the copy", tree.display()));
        }
        // A copy can take long, and a candidate that came meanwhile is the later one.
        if candidate.at.is_empty() {
            candidate.at = rfc3339(SystemTime::now());
        }
        files::save(&new.join(CANDIDATE), &candidate)?;
        let place = inbox.join(name_of(&candidate.kit, &candidate.at, &candidate.digest));
        if !candidate.owed && place.exists() {
            files::remove(&new)?;
            return Ok(place);
        }
        let dir = File::open(inbox).at(inbox.display())?;
        rustix::fs::syncfs(&dir).at(inbox.display())?;
        // An owed tree that is tried again changes places with its last try in one step, so a kill leaves a whole candidate.
        let how = match candidate.owed && files::stands(&place) {
            true => RenameFlags::EXCHANGE,
            false => RenameFlags::empty(),
        };
        renameat_with(CWD, &new, CWD, &place, how).at(place.display())?;
        dir.sync_all().at(inbox.display())?;
        files::remove(&new)?;
        Ok(place)
    })();
    if laid.is_err() {
        files::remove(&new)?;
    }
    laid
}

/// Removes the copy of a `hand-in` that was killed.
fn clear(inbox: &Path) -> Res<()> {
    for entry in fs::read_dir(inbox).at(inbox.display())?.flatten() {
        let name = entry.file_name();
        let writer = name.to_str().and_then(|n| n.strip_prefix(".hand-in.new-"));
        if writer.is_some_and(|writer| !Path::new("/proc").join(writer).exists()) {
            files::remove(&entry.path())?;
        }
    }
    Ok(())
}

struct Gate<'a> {
    /// The file of expected campaigns.
    expected: Option<&'a Path>,
    check: Option<&'a Check>,
    /// `unstarted` collects distinct reasons for check startup failures.
    unstarted: RefCell<BTreeSet<String>>,
    asked: Cell<bool>,
    /// The candidate waits for a join. `locked` says for how long it may.
    unjoined: Cell<bool>,
    /// An unplayed or failed owner test blocks this digest, not the next candidate.
    rows_pending: Cell<bool>,
    channels: &'a [Channel],
    seen: Vec<Res<Seen>>,
    key: &'a Path,
    scratch: &'a Path,
    approved: Option<Approvals>,
}

/// The publisher's own program, which `judge` asks about each candidate that would ship.
pub struct Check {
    pub program: PathBuf,
    pub within: Duration,
}

fn version(file: &Path) -> Option<String> {
    Some(files::version(&file.metadata().ok()?))
}

/// What the file of expected campaigns approves.
struct Approvals {
    /// The kit, the digest and the time of each tree. An empty digest is one that does not read, and an empty time an approval
    /// without a date.
    trees: BTreeSet<(String, String, String)>,
    /// The first line that does not read. It can approve one tree more.
    unread: Option<String>,
    /// That line names no kit for certain, so it can approve a tree of any kit.
    lost: bool,
    /// What the file was as it was read.
    version: Option<String>,
    /// Each path-only tree approval record includes the kit, path, digest, and time.
    places: BTreeSet<(String, String, String, String)>,
}

impl Approvals {
    fn of(file: &Path) -> (Approvals, owed::Listed) {
        let version = version(file);
        let listed = owed::expected(file);
        let rows = listed.rows.iter().filter(|row| !row.ended);
        let trees = rows.filter_map(|row| {
            let digest = row.approved.digest()?.to_owned();
            let at = row.approved_at.map(rfc3339).unwrap_or_default();
            Some((row.kit.clone()?, digest, at))
        });
        let rows = listed.rows.iter().filter(|row| !row.ended);
        let places = rows.filter_map(|row| match &row.approved {
            Approved::Tree {
                digest,
                at: Some(place),
                read: true,
            } => {
                let at = row.approved_at.map(rfc3339).unwrap_or_default();
                Some((row.kit.clone()?, place.clone(), digest.clone(), at))
            }
            _ => None,
        });
        let approvals = Approvals {
            trees: trees.collect(),
            places: places.collect(),
            unread: listed.faults.first().cloned(),
            lost: listed.lost,
            version,
        };
        (approvals, listed)
    }

    /// Why the owed tree CANDIDATE is not to ship by this file. The rule is that of `owed`, which picks none of two approved trees.
    fn against(&self, candidate: &Candidate) -> Option<(Word, String)> {
        if let Some(why) = self.unread.as_ref().filter(|_| self.lost) {
            return Some(waits(format!(
                "a line that can approve another tree does not read: {why}"
            )));
        }
        let Candidate {
            kit, digest, at, ..
        } = candidate;
        if !self
            .trees
            .contains(&(kit.clone(), digest.clone(), at.clone()))
        {
            return Some(match &self.unread {
                Some(why) => waits(format!("no line approves it, and one does not read: {why}")),
                None => {
                    refused("the file of expected campaigns does not approve this tree any more")
                }
            });
        }
        let mut others = self.trees.iter().filter(|(of, tree, when)| {
            of == kit && tree != digest && (when.is_empty() || when >= at)
        });
        let (_, tree, when) = others.next()?;
        Some(match tree.as_str() {
            "" => waits("another line approves a tree of this kit that does not read"),
            _ if when.is_empty() => {
                refused("another line approves another tree of this kit, and has no date")
            }
            _ => refused(
                "another line approves another tree of this kit, and not at an earlier time",
            ),
        })
    }
}

/// One pass over INBOX. The first value has a line for each candidate that is not finished, and the second each input that did
/// not read and each wait that lasts too long.
pub fn pass(
    inbox: &Path,
    channels: &[Channel],
    key: &Path,
    expected: Option<&Path>,
    check: Option<&Check>,
) -> Res<(Vec<String>, Vec<String>)> {
    files::directory(inbox)?;
    let inbox = &fs::canonicalize(inbox).at(inbox.display())?;
    let lock = inbox.join(LOCK);
    let lock = File::create(&lock).at(lock.display())?;
    match lock.try_lock() {
        Err(TryLockError::WouldBlock) => {
            return Ok((vec!["another pass is at work".into()], Vec::new()))
        }
        taken => taken.at(inbox.display())?,
    }
    clear(inbox)?;
    // Each pass uses a fresh directory under `place` because a command can outlive the pass that started it.
    let place = inbox.join(PASS);
    let gone = files::remove(&place);
    if !place.symlink_metadata().is_ok_and(|seen| seen.is_dir()) {
        gone?;
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let scratch = place.join(now.at("the clock")?.as_nanos().to_string());
    files::directory(&scratch)?;
    let done = locked(inbox, channels, key, expected, check, &scratch);
    // An entry that stays there from an earlier pass keeps nothing of this one.
    let gone = files::remove(&scratch).and(files::remove(&place));
    let (said, mut faults) = done?;
    faults.extend(gone.err());
    Ok((said, faults))
}

/// `pass` calls this with the lock of INBOX held.
fn locked(
    inbox: &Path,
    channels: &[Channel],
    key: &Path,
    expected: Option<&Path>,
    check: Option<&Check>,
    scratch: &Path,
) -> Res<(Vec<String>, Vec<String>)> {
    let (mut said, mut faults) = (Vec::new(), Vec::new());
    let seen: Vec<_> = (channels.iter())
        .map(|channel| head::look_with(channel, key, scratch).at(&channel.source))
        .collect();
    faults.extend(seen.iter().filter_map(|seen| seen.as_ref().err().cloned()));
    for (channel, seen) in channels.iter().zip(&seen) {
        let Ok(seen) = seen else { continue };
        said.extend(seen.unread());
        faults.extend(head::keep(channel, seen));
    }
    let mut gate = Gate {
        expected,
        check,
        unstarted: RefCell::default(),
        asked: Cell::default(),
        unjoined: Cell::default(),
        rows_pending: Cell::default(),
        channels,
        seen,
        key,
        scratch,
        approved: None,
    };
    if let Some(file) = expected {
        gate.approved = Some(gate.owed(inbox, file, &mut faults));
    }
    let mut open = Vec::new();
    for entry in fs::read_dir(inbox).at(inbox.display())? {
        let dir = entry.at(inbox.display())?.path();
        let name = dir.file_name().unwrap_or_default().to_string_lossy();
        if name.starts_with('.') || !dir.is_dir() {
            continue;
        }
        let name = name.into_owned();
        let last = files::optional::<Outcome>(&dir.join(OUTCOME));
        if let Some(last) = last
            .as_ref()
            .ok()
            .and_then(Option::as_ref)
            .filter(|last| last.outcome != Word::Waits)
        {
            let done = match older(&last.since, STAYS) {
                true => files::remove(&dir),
                false if last.outcome == Word::Shipped => files::remove(&dir.join(TREE)),
                false => Ok(()),
            };
            faults.extend(done.err());
            let own = || {
                files::read::<Candidate>(&dir.join(CANDIDATE))
                    .is_ok_and(|own| gate.approves(&own) && !gate.runs(&own))
            };
            if last.outcome == Word::Refused && own() {
                // Nobody handed this tree in, so nobody reads its outcome.
                faults.push(format!(
                    "{name}: the approved tree was refused at {}: {}",
                    last.since, last.why
                ));
            }
            continue;
        }
        match files::read::<Candidate>(&dir.join(CANDIDATE)) {
            Ok(candidate) => open.push((candidate.at.clone(), name, dir, candidate, last)),
            Err(why) => faults.push(format!("{name}: {why}")),
        }
    }
    let mut late = BTreeMap::<String, String>::new();
    for (_, _, _, candidate, last) in &open {
        let last = last.as_ref().ok().and_then(Option::as_ref);
        if let Some(asked) = last.and_then(|last| last.asked.clone()) {
            let of = late.entry(candidate.kit.clone()).or_default();
            *of = asked.max(of.clone());
        }
    }
    open.sort_by_cached_key(|(at, name, _, own, _)| {
        (late.get(&own.kit).cloned(), at.clone(), name.clone())
    });
    let mut held = BTreeMap::new();
    for (_, name, dir, candidate, last) in open {
        let last = match last {
            Ok(last) => last,
            Err(why) => {
                // It can be the last word on this candidate, or that it waits. The later ones of its kit stay behind it.
                faults.push(why);
                held.entry(candidate.kit).or_insert(name);
                continue;
            }
        };
        let ahead = held.get(&candidate.kit);
        let queued = ahead.is_some();
        gate.unjoined.set(false);
        gate.rows_pending.set(false);
        let verdict = gate.judge(&name, &dir, &candidate, ahead);
        faults.extend(files::remove(&scratch.join(COPY)).err());
        let unjoined = gate.unjoined.get();
        let first = last.as_ref().and_then(|last| last.unjoined.clone());
        let first = first.or_else(|| unjoined.then(|| rfc3339(SystemTime::now())));
        let verdict = verdict.map_err(|(word, why)| match &first {
            Some(first) if unjoined && older(first, UNJOINED) => refused(format!(
                "{why}. It has waited for that join since {first}. Hand it in again behind the join"
            )),
            Some(_) if unjoined => (
                word,
                format!(
                    "{why}. Each pass looks again, and refuses it after a day without that join"
                ),
            ),
            _ => (word, why),
        });
        let verdict = gate.cleanse(&dir, &candidate, verdict);
        let verdict = verdict.map_err(|told| gate.advised(&name, &candidate, told));
        let (outcome, why, releases) = match verdict {
            Ok(releases) => (Word::Shipped, String::new(), releases),
            Err((outcome, why)) => (outcome, why, BTreeMap::new()),
        };
        // A wrong name can be what keeps this one, and a later candidate has the right one then.
        // A digest that has not passed the owner's test likewise need not reserve the kit.
        if outcome == Word::Waits && !unjoined && !gate.rows_pending.get() {
            held.entry(candidate.kit.clone()).or_insert(name.clone());
        }
        said.push(match outcome {
            Word::Shipped => {
                let all = releases.values().map(|n| format!("release {n}"));
                format!("{name}: shipped as {}", all.collect::<Vec<_>>().join(", "))
            }
            Word::Waits => format!("{name}: waits: {why}"),
            Word::Refused => format!("{name}: refused: {why}"),
        });
        let same = last.filter(|last| last.outcome == outcome);
        let since = same.as_ref().map(|last| last.since.clone());
        let since = since.unwrap_or_else(|| rfc3339(SystemTime::now()));
        if outcome == Word::Waits && !queued && !why.starts_with(FROZEN) && older(&since, LONG) {
            faults.push(format!("{name} has waited since {since}: {why}"));
        }
        let asked = gate.asked.take() && outcome == Word::Waits;
        let kind = (outcome == Word::Waits).then(|| kind_of(&why));
        if asked || same.is_none_or(|last| last.why != why || last.kind != kind) {
            let outcome = Outcome {
                outcome,
                why,
                kind,
                since,
                releases,
                asked: asked.then(|| rfc3339(SystemTime::now())),
                unjoined: first.filter(|_| outcome == Word::Waits),
            };
            if let Err(why) = files::save(&dir.join(OUTCOME), &outcome) {
                // The next pass ships the tree again where the release that has it does not carry this name.
                faults.push(why);
                continue;
            }
        }
        if outcome == Word::Shipped {
            faults.extend(files::remove(&dir.join(TREE)).err());
        }
    }
    faults.extend(gate.unstarted.into_inner());
    Ok((said, faults))
}

/// One channel in which a candidate is not shipped yet, with the last release of its kit there.
struct Left<'a> {
    channel: &'a Channel,
    frozen: Option<String>,
    last: Option<Box<Parcel>>,
}

impl Gate<'_> {
    /// Hands in each approved tree of FILE that is younger than the last release of its kit. The answer is what FILE approves.
    fn owed(&self, inbox: &Path, file: &Path, faults: &mut Vec<String>) -> Approvals {
        let (approvals, listed) = Approvals::of(file);
        let rows = listed.rows.iter().filter(|row| !row.ended);
        if listed.lost {
            // The lost line can approve another tree of any kit.
            faults.extend(listed.faults);
            return approvals;
        }
        let owed = owed::owed(self.channels, Some(self.key), &[], file, None, self.scratch);
        for why in owed.faults {
            // A channel that did not answer the look above does not answer here either.
            if !faults.iter().any(|fault| why.contains(fault.as_str())) {
                faults.push(why);
            }
        }
        faults.extend(owed.tied.iter().map(|kit| {
            format!(
                "{kit}: at least one row cannot establish that its tree is next because of another row. See the reasons in `owed`"
            )
        }));
        // A candidate that waits with the same tree is the one that ships it.
        let entries = fs::read_dir(inbox).into_iter().flatten().flatten();
        let open = entries.filter_map(|entry| {
            let dir = entry.path();
            let last = files::optional::<Outcome>(&dir.join(OUTCOME)).unwrap_or(None);
            let open = last.is_none_or(|last| last.outcome == Word::Waits);
            files::read::<Candidate>(&dir.join(CANDIDATE))
                .ok()
                .filter(|_| open)
        });
        let open: Vec<_> = open.collect();
        let mut kits = BTreeMap::<String, Vec<owed::Line>>::new();
        for line in owed.rows {
            if let (State::Owed, Some(kit)) = (line.state, line.kit.clone()) {
                kits.entry(kit).or_default().push(line);
            }
        }
        for (kit, lines) in kits {
            let Some(of) = lines.iter().find_map(|line| line.approved.as_ref()) else {
                continue;
            };
            if open.iter().any(|own| own.kit == kit && own.digest == *of) {
                continue;
            }
            // The first host has to have the kit, since each later stage waits for its word.
            let first = rows.clone().find(|row| {
                let mine =
                    |line: &owed::Line| line.host == row.host && line.campaign == row.campaign;
                row.kit.as_ref() == Some(&kit) && lines.iter().any(mine)
            });
            let first = first.map_or("", |row| row.host.as_str());
            // A row with unknown state can supply the only path whose tree matches the approved digest.
            let mine = rows.clone().filter(|row| row.kit.as_ref() == Some(&kit));
            let trees = mine.filter_map(|row| match &row.approved {
                Approved::Tree { digest, at, .. } if digest == of => at.as_ref(),
                _ => None,
            });
            let trees: BTreeSet<_> = trees.collect();
            let mut whys = BTreeSet::new();
            if trees.is_empty() {
                whys.insert("the file has its digest and no path".to_owned());
            }
            let done = trees.into_iter().any(|tree| {
                let owed = self.owe(inbox, (&kit, of, tree), &lines, first, &approvals);
                owed.map_err(|why| whys.insert(why)).is_ok()
            });
            faults.extend(
                whys.iter()
                    .filter(|_| !done)
                    .map(|why| format!("{kit}: its approved tree {of} is not shipped: {why}")),
            );
        }
        approvals
    }

    fn owe(
        &self,
        inbox: &Path,
        (kit, digest, tree): (&str, &str, &str),
        lines: &[owed::Line],
        first: &str,
        all: &Approvals,
    ) -> Res<()> {
        let tree = Path::new(tree);
        let at = lines
            .iter()
            .filter_map(|line| line.approved_at.clone())
            .max();
        let at = at.ok_or("the file does not date it")?;
        if at > rfc3339(SystemTime::now()) {
            // The clock that dated it is ahead. A release by hand before that time would read as an earlier one.
            return Ok(());
        }
        let last = self.channels.iter().zip(&self.seen).find_map(|(c, seen)| {
            let head = seen.as_ref().ok()?.head.as_ref()?;
            let last = head.kits.get(kit)?.last().0?;
            let object = format!("releases/{last}");
            Some(c.parcel(kit, &object, self.scratch).transpose()?.at(kit))
        });
        let last = last.ok_or(owed::FIRST)??;
        let candidate = Candidate {
            kit: kit.to_owned(),
            contract: last.0.release.contract,
            checks: last.0.release.checks,
            from: format!("the tree that was approved at {at}"),
            holds: BTreeSet::new(),
            stages: Some(format!("{first} / {}", head::ALL)),
            uses: None,
            rest: None,
            digest: digest.to_owned(),
            at,
            owed: true,
        };
        if let Some((_, why)) = all.against(&candidate) {
            // The file and its trees were read once ahead of this. A candidate of the later state would be refused by the earlier one.
            return Err(format!(
                "it changed during this look, and the next pass tries again: {why}"
            ));
        }
        let place = inbox.join(name_of(kit, &candidate.at, &candidate.digest));
        // It is owed again where a host of another channel joined, and a refusal can have lost its cause.
        let old = files::optional::<Outcome>(&place.join(OUTCOME))?;
        match old {
            Some(old) if old.outcome == Word::Shipped => {}
            Some(old) if old.outcome == Word::Refused && older(&old.since, AGAIN) => {}
            _ if place.join(CANDIDATE).exists() => return Ok(()),
            _ => {}
        }
        hand_in(inbox, tree, candidate).map(|_| ())
    }

    /// Whether CANDIDATE is an owed tree that the file of expected campaigns still approves.
    fn approves(&self, candidate: &Candidate) -> bool {
        candidate.owed
            && self
                .approved
                .as_ref()
                .is_some_and(|all| all.against(candidate).is_none())
    }

    /// Whether the tree of CANDIDATE stands or is on trial in each channel that has its kit.
    fn runs(&self, candidate: &Candidate) -> bool {
        let kit = &candidate.kit;
        let runs = |row: &head::Row| {
            let trials = row.trials().map(|staged| &staged.release);
            let mut named = trials.chain(&row.stands);
            named.any(|named| named.digest == candidate.digest)
        };
        let row = |seen: &Seen| seen.head.as_ref()?.kits.get(kit).map(runs);
        let all = self.chosen(kit);
        all.is_ok_and(|all| all.iter().all(|(_, seen)| row(seen) == Some(true)))
    }

    /// The channels of KIT. One that did not answer can be one of them.
    fn chosen(&self, kit: &str) -> Result<Vec<(&Channel, &Seen)>, (Word, String)> {
        let mut all = Vec::new();
        for (channel, seen) in self.channels.iter().zip(&self.seen) {
            all.push((channel, seen.as_ref().map_err(|why| waits(why.as_str()))?));
        }
        // The host can have the kit, and no whole report of it says so or denies it.
        let unknown = |seen: &Seen| {
            let mut lost = seen.lost.iter();
            let never = lost.find(|(host, _)| seen.last.get(*host).is_none_or(head::is_unknown));
            let mut reports = seen.reports.iter().flatten();
            let open = || {
                let report = reports.find(|report| seen.has(report, kit).is_none())?;
                let why = report["faults"]["joins"][1].as_str().unwrap_or_default();
                let host = head::host_of(report);
                Some(format!("a join at {host} does not read: {why}"))
            };
            never.map(|(_, why)| why.clone()).or_else(open)
        };
        let mut mine = Vec::new();
        for (channel, seen) in all {
            let named = seen
                .head
                .as_ref()
                .is_some_and(|head| head.kits.contains_key(kit));
            let mut reports = seen.reports.iter().flatten().chain(seen.before());
            let has = named || reports.any(|report| seen.has(report, kit) == Some(true));
            if has || self.had(channel, seen, kit).map_err(waits)? {
                mine.push((channel, seen));
            } else if let Some(why) = unknown(seen) {
                return Err(waits(format!(
                    "whether {} has this kit is not known: {why}",
                    channel.source
                )));
            }
        }
        if mine.is_empty() {
            let all = self.channels.iter().map(|channel| channel.source.as_str());
            return Err(self.lacks(format!(
                "who takes this kit is not known: no head names it, and no host has reported a join of it in {}",
                all.collect::<Vec<_>>().join(" or ")
            )));
        }
        Ok(mine)
    }

    /// The first release of a kit waits for the join of the host that it begins at. A later stage meets its host when it gets there.
    fn joined(&self, seen: &[&Seen], candidate: &Candidate) -> Result<(), (Word, String)> {
        let has = |host: &str| {
            seen.iter().any(|seen| {
                let mut reports = seen.reports.iter().flatten().chain(seen.before());
                reports
                    .any(|r| head::host_of(r) == host && seen.has(r, &candidate.kit) == Some(true))
            })
        };
        let stages = candidate.stages.as_deref().unwrap_or(head::ALL).split('/');
        let mut first = stages.take(1).flat_map(str::split_whitespace);
        match first.find(|host| *host != head::ALL && !has(host)) {
            None => Ok(()),
            Some(host) => Err(self.lacks(format!(
                "whether {host} takes this kit is not known: --stages begins there, and it has reported no join of the kit"
            ))),
        }
    }

    fn lacks(&self, why: String) -> (Word, String) {
        self.unjoined.set(true);
        waits(why)
    }

    /// Whether KIT is in CHANNEL, whose shown head lacks it. A write that failed leaves the kit in the publisher's copy alone, and a channel
    /// without a head can have lost it.
    fn had(&self, channel: &Channel, seen: &Seen, kit: &str) -> Res<bool> {
        let (head, _) = head::current(channel, self.key, self.scratch)?;
        let named = head.is_some_and(|head| head.kits.contains_key(kit));
        Ok(named || seen.head.is_none() && channel.newest(kit, self.scratch)?.is_some())
    }

    /// Ships CANDIDATE where nothing holds it, AHEAD being an earlier one of its kit that waits. A pass that was killed is done
    /// again: a release that carries the NAME of the candidate is its own.
    fn judge(
        &self,
        name: &str,
        dir: &Path,
        candidate: &Candidate,
        ahead: Option<&String>,
    ) -> Verdict {
        let kit = &candidate.kit;
        channel::admits(kit, &candidate.contract, &candidate.checks).map_err(refused)?;
        let chosen = self.chosen(kit)?;
        let (mut releases, mut left, mut stopped) = (BTreeMap::new(), Vec::new(), None);
        let mut done = Vec::new();
        for (channel, seen) in &chosen {
            match self.place(channel, seen, name, candidate)? {
                Place::Shipped(own, last, stop) => {
                    done.push((*channel, last));
                    releases.insert(channel.source.clone(), own);
                    stopped = stopped.or(stop);
                }
                Place::Left(place) => left.push(place),
            }
        }
        if left.is_empty() {
            return Ok(releases);
        }
        if let Some(why) = stopped {
            return Err(refused(format!("it was shipped in one channel, and {why}")));
        }
        if candidate.owed {
            let all = self.approved.as_ref().ok_or_else(|| {
                waits("this pass has no file of expected campaigns, so its approval is not known")
            })?;
            if let Some(why) = all.against(candidate) {
                return Err(why);
            }
        }
        if let Some(ahead) = ahead {
            return Err(waits(format!("{ahead}{AHEAD}")));
        }
        if let Some(why) = left.iter().find_map(|place| place.frozen.clone()) {
            return Err(waits(why));
        }
        let seen: Vec<_> = chosen.iter().map(|(_, seen)| *seen).collect();
        if releases.is_empty() && left.iter().all(|place| place.last.is_none()) {
            self.joined(&seen, candidate)?;
        }
        let tree = dir.join(TREE);
        let digest = bundle::digest(&tree).map_err(|why| {
            let bad = [
                ErrorKind::NotFound,
                ErrorKind::InvalidData,
                ErrorKind::PermissionDenied,
            ];
            let word = if bad.contains(&why.kind()) {
                Word::Refused
            } else {
                Word::Waits
            };
            (word, format!("its tree does not read: {why}"))
        })?;
        if digest != candidate.digest {
            let why = format!(
                "its tree has the digest {digest}, and it was handed in with {}",
                candidate.digest
            );
            return Err(refused(why));
        }
        // Do not copy/upload candidates until there is a proof. The signer takes
        // its own fresh hold after upload; this is not authorization to ship.
        let words = left
            .iter()
            .map(|place| crate::door::proof(place.channel, kit, &digest));
        if let Err(why) = words.collect::<Res<Vec<_>>>() {
            self.rows_pending.set(after_rows_failure(&releases));
            return Err(waits(partly(&releases, why)));
        }
        if channel::holds_key(&tree, self.key).map_err(waits)? {
            return Err(refused("a file of its tree is the private key"));
        }
        for place in &left {
            tested(&tree, candidate, place.last.as_deref())?;
        }
        opened(&seen, kit, &tree)?;
        // A word in any channel counts for all of them, so each is asked ahead of the first release.
        let last = |place: &Left| {
            place
                .last
                .as_ref()
                .map_or(0, |last| last.release.generation)
        };
        done.extend(left.iter().map(|place| (place.channel, last(place))));
        let mut beside = Vec::new();
        for (channel, last) in done {
            let of = (candidate.digest.as_str(), candidate.at.as_str());
            let known = channel.known(self.key, kit, of, last, self.scratch);
            let (known, word) = known.map_err(waits)?;
            // This one can have waited for its join while a call for a later tree was cut off ahead of the first head.
            let of = channel::Candidate {
                name,
                at: &candidate.at,
                digest: &candidate.digest,
            };
            let same = |r: &channel::Release| {
                r.carries(&candidate.digest, &candidate.contract, &candidate.checks)
            };
            let later = known.later(kit, of, same, self.scratch);
            if let Some(why) = later.map_err(waits)? {
                let why = format!("{why}. Hand it in again where it is still the right one");
                return Err(refused(partly(&releases, why)));
            }
            beside.push(known);
            if let Some(why) = word {
                return Err(refused(partly(&releases, why)));
            }
        }
        let channels: Vec<_> = chosen.iter().map(|(channel, _)| *channel).collect();
        let wanted = head::Wanted {
            stages: candidate.stages.as_deref(),
            urgent: None,
            uses: candidate.uses,
            rest: candidate.rest,
        };
        let plan = head::plan(&channels, &seen, kit, &wanted, self.scratch).map_err(refused)?;
        let own = self.copied(name, &tree, candidate).map_err(waits)?;
        let tree = own.join(TREE);
        // `calls` divides the `check.within` timeout budget into equal per-check limits.
        let calls = left.len() as u32 + 1;
        let asks = || match self.check {
            Some(check) => self.asks(check, &own, &candidate.digest, check.within / calls),
            None => Ok(()),
        };
        asks().map_err(|(word, why)| (word, partly(&releases, why)))?;
        let told = RefCell::new(None);
        let again = || {
            let (word, why) = asks().err()?;
            told.replace(Some((word, why.clone())));
            Some(why)
        };
        // The file and a tree that it names can change while an archive goes up. A `stop` waits meanwhile, so only the trees of
        // this kit are read again.
        let still = || {
            let (file, all) = self
                .expected
                .zip(self.approved.as_ref())
                .filter(|_| candidate.owed)?;
            let changed = || {
                let same = all.version.is_some() && version(file) == all.version;
                let why = "the file of expected campaigns changed, and the next pass reads it";
                (!same).then(|| why.to_owned())
            };
            if let Some(why) = changed() {
                return Some(why);
            }
            // An earlier approval of the kit gives way to this one, whatever stands at its path.
            let mut places = (all.places.iter())
                .filter(|(of, _, _, at)| of == kit && (at.is_empty() || *at >= candidate.at));
            let other = places.find_map(|(_, place, digest, _)| {
                let now = fs::canonicalize(place)
                    .at(place)
                    .and_then(|real| bundle::digest(&real).at(place));
                (now.as_ref() != Ok(digest)).then(|| {
                    format!("the approved tree {place} changed, and the next pass reads it")
                })
            });
            // The trees take a while, and a person can change the file meanwhile.
            other.or_else(changed)
        };
        for Left { channel, .. } in left {
            let wanted = Shipment {
                kit,
                contract: &candidate.contract,
                checks: candidate.checks.clone(),
                tree: &tree,
                // `hand_in` judged the tree, and each directory of a copy is closed.
                open: true,
                from: &candidate.from,
                holds: candidate.holds.clone(),
                candidate: Some(channel::Candidate {
                    name,
                    at: &candidate.at,
                    digest: &candidate.digest,
                }),
                note: Some(&dir.join(SENT)),
                beside: &beside,
                again: Some(&again),
                still: Some(&still),
            };
            // What the calls above can tell is settled, so a fault here can pass: the channel, the head's room, or a
            // word that came meanwhile.
            let shipped = channel.ship(self.key, wanted, &plan, self.scratch);
            let (release, _) = shipped.map_err(|why| match told.take() {
                Some((word, why)) => (word, partly(&releases, why)),
                None if crate::door::waits(&why) => {
                    self.rows_pending.set(after_rows_failure(&releases));
                    waits(partly(&releases, why))
                }
                None => waits(why),
            })?;
            releases.insert(channel.source.clone(), release.generation);
        }
        Ok(releases)
    }

    fn copied(&self, name: &str, tree: &Path, candidate: &Candidate) -> Res<PathBuf> {
        let own = self.scratch.join(COPY).join(name);
        copy(tree, &own.join(TREE))?;
        files::save(&own.join(CANDIDATE), candidate)?;
        Ok(own)
    }

    fn asks(
        &self,
        check: &Check,
        own: &Path,
        digest: &str,
        limit: Duration,
    ) -> Result<(), (Word, String)> {
        let place = self.scratch.join("asked");
        self.asked.set(true);
        files::remove(&place).map_err(waits)?;
        files::directory(&place).map_err(waits)?;
        let kept = ["HOME", "PATH"].map(|name| (name, std::env::var_os(name)));
        let kept = kept
            .into_iter()
            .filter_map(|(name, own)| Some((name, own?)));
        let mut command = Command::new(&check.program);
        command.arg(own).current_dir(&place).env_clear().envs(kept);
        command.env("TMPDIR", &place);
        let ended = lay::bounded(&mut command, &self.scratch.join("asked.log"), limit, 10);
        let (ended, said) = ended.map_err(|why| {
            self.unstarted.borrow_mut().insert(why.clone());
            waits(why)
        })?;
        let said = match said.as_str() {
            "" => said,
            _ => format!(": {said}"),
        };
        let program = check.program.display();
        Err(match ended {
            Ok(status) if status.success() => {
                let now = bundle::digest(&own.join(TREE)).at("its tree");
                if now.map_err(waits)? == digest {
                    return Ok(());
                }
                waits("its tree changed while it was checked")
            }
            Ok(status) if status.code() == Some(1) => {
                refused(format!("{program} refuses it{said}"))
            }
            Ok(status) => waits(format!("{program} ended with {status}{said}")),
            Err(why) => waits(format!("{program} has {why}{said}")),
        })
    }

    /// Takes the archive that a pass laid for CANDIDATE out of each channel that has no release with it. A `withdraw` from the
    /// time of the candidate on refuses it, and that waits until no archive of the tree is left. One that has shipped stays so.
    fn cleanse(&self, dir: &Path, candidate: &Candidate, verdict: Verdict) -> Verdict {
        let note = dir.join(SENT);
        let besides = match &verdict {
            Ok(_) => String::new(),
            Err((_, why)) => format!(". Besides, {why}"),
        };
        let archive = match fs::read_to_string(&note) {
            Ok(archive) => archive,
            Err(e) if e.kind() == ErrorKind::NotFound => return verdict,
            Err(e) => return Err(waits(format!("{}: {e}{besides}", note.display()))),
        };
        let of = (candidate.digest.as_str(), candidate.at.as_str());
        let checked = self.check.is_some() && verdict.is_err();
        let mut gone = None;
        // A word in one channel makes the delete in each of them certain, so they are asked once more behind it.
        for certain in [false, true] {
            if certain && gone.is_none() {
                break;
            }
            for channel in self.channels {
                let archive = (archive.as_str(), certain || checked);
                let seen = channel.cleanse(self.key, &candidate.kit, of, archive, self.scratch);
                let seen = seen.map_err(|other| {
                    waits(format!(
                        "its archive can still lie in {}: {other}{besides}",
                        channel.source
                    ))
                })?;
                gone = gone.or(seen);
            }
        }
        files::remove(&note).map_err(waits)?;
        verdict.map_err(|told| gone.map_or(told, refused))
    }

    fn advised(
        &self,
        name: &str,
        own: &Candidate,
        (word, mut why): (Word, String),
    ) -> (Word, String) {
        for channel in self.channels.iter().filter(|_| word == Word::Refused) {
            let source = &channel.source;
            why += &match self.left(channel, name, own) {
                Ok(None) => continue,
                Ok(Some(n)) => format!(
                    ". It is release {n} in {source}, and no head has named that. `withdraw` takes its archive out"
                ),
                Err(other) => format!(
                    ". It is not known whether {source} has a release of it that no head names: {other}"
                ),
            };
        }
        (word, why)
    }

    fn left(&self, channel: &Channel, name: &str, own: &Candidate) -> Res<Option<u64>> {
        let (head, _) = head::current(channel, self.key, self.scratch)?;
        let row = head.as_ref().and_then(|head| head.kits.get(&own.kit));
        let given = row.and_then(|row| row.last().0).unwrap_or_default();
        let past = channel.beyond(&own.kit, given, self.scratch)?;
        let last = past.last().copied().unwrap_or(given);
        let Some(n) = self.own(channel, name, own, last)?.0 else {
            return Ok(None);
        };
        let parcel = channel.parcel(&own.kit, &format!("releases/{n}"), self.scratch)?;
        let there = parcel.is_some_and(|(parcel, _)| parcel.withdrawn.is_none());
        let mut names = row.map(head::Row::names).unwrap_or_default().into_iter();
        let named = names.any(|(of, tree)| of == n || tree.as_ref() == Some(&own.digest));
        // An earlier number can have been in a head that the publisher replaced, and a host can have run it.
        Ok((there && !named && n > given).then_some(n))
    }

    /// Whether CHANNEL has a release of the candidate NAME. A stop or a later release there refuses it, and this looks for one at
    /// each pass, since the head forgets a stop once a later release stands.
    fn place<'a>(
        &self,
        channel: &'a Channel,
        seen: &Seen,
        name: &str,
        candidate: &Candidate,
    ) -> Result<Place<'a>, (Word, String)> {
        let Candidate {
            kit,
            at,
            digest,
            contract,
            checks,
            ..
        } = candidate;
        let source = &channel.source;
        let shown = seen.head.as_ref().ok_or_else(|| {
            waits(format!(
                "{source} shows no head. `advance` lays a lost one again, and `sign` makes the first"
            ))
        })?;
        let (head, _) = head::current(channel, self.key, self.scratch).map_err(waits)?;
        let head = head.ok_or_else(|| waits(format!("{source} has no head")))?;
        let row = head.kits.get(kit);
        let given = row.and_then(|row| row.last().0).unwrap_or_default();
        let (own, last) = self.own(channel, name, candidate, given).map_err(waits)?;
        let last = match row {
            Some(_) => last,
            None => channel.newest(kit, self.scratch).map_err(waits)?,
        };
        let of = channel::Candidate { name, at, digest };
        let same = |last: &channel::Release| last.carries(digest, contract, checks);
        let later = overtaken(row, last.as_ref(), of, same);
        let shown = shown.kits.get(kit).and_then(|row| row.last().0);
        if let Some(own) = own {
            let named = row.is_some_and(|row| row.names().iter().any(|(n, _)| *n == own));
            if own < given && !named {
                return Err(refused(format!(
                    "a pass that was cut off made release {own} of it. That can have gone out, and release {given} is the later one now. \
                     Hand it in again only where its tree is to follow release {given}"
                )));
            }
            if own == given && shown < Some(own) {
                // The publisher's copy of the head names it, and any later call lays that head.
                channel.show(self.key, self.scratch).map_err(waits)?;
            }
            return Ok(Place::Shipped(own, given, later));
        }
        if let Some(why) = later {
            return Err(refused(format!(
                "{why}. Hand it in again where it is still the right one"
            )));
        }
        // No wait of the gate makes a cure of that tree.
        if let Some(why) = head.harmful(kit, digest) {
            return Err(refused(why));
        }
        let frozen = head.freeze_of(kit);
        Ok(Place::Left(Left {
            channel,
            frozen: frozen.map(|frozen| format!("it is {}", frozen.over(kit))),
            last: last.map(Box::new),
        }))
    }

    /// The release that a killed pass made of the candidate NAME, and the last one up to GIVEN.
    fn own(
        &self,
        channel: &Channel,
        name: &str,
        candidate: &Candidate,
        given: u64,
    ) -> Res<(Option<u64>, Option<Parcel>)> {
        let mut last = None;
        for n in (1..=given).rev() {
            let object = format!("releases/{n}");
            let parcel = channel.parcel(&candidate.kit, &object, self.scratch)?;
            let parcel = parcel.map(|(parcel, _)| parcel);
            let early = parcel
                .as_ref()
                .is_some_and(|p| p.release.ready_at < candidate.at);
            let of = parcel.as_ref().and_then(|p| p.candidate.as_ref());
            let own = of.is_some_and(|of| of.name == name);
            if n == given {
                last = parcel;
            }
            if own {
                return Ok((Some(n), last));
            }
            if early {
                break;
            }
        }
        Ok((None, last))
    }
}

enum Place<'a> {
    /// The number of its release there, that of the last one, and a later word there that keeps it out of the other channels.
    Shipped(u64, u64, Option<String>),
    Left(Left<'a>),
}

fn partly(releases: &BTreeMap<String, u64>, why: String) -> String {
    match releases.is_empty() {
        true => why,
        false => format!("it was shipped in one channel, and {why}"),
    }
}

/// Refuses a tree that lacks a program for one of its checks. A check that the LAST release has too can be the campaign's own.
fn tested(tree: &Path, candidate: &Candidate, last: Option<&Parcel>) -> Result<(), (Word, String)> {
    let before = last.map(|last| &last.release.checks);
    if let Some(lost) = before.and_then(|b| b.difference(&candidate.checks).next()) {
        return Err(refused(format!(
            "it leaves out the check {lost}, which each later release must keep, also behind a stopped one. Where \
             nothing is to be asked by that name any more, keep {lost} among the checks and give the tree a program \
             .kit/checks/{lost} that ends at 0"
        )));
    }
    let new = |check: &&String| before.is_none_or(|before| !before.contains(*check));
    for check in candidate.checks.iter().filter(new) {
        let program = files::seen(&tree.join(".kit/checks").join(check)).map_err(waits)?;
        if !program.is_some_and(|p| p.is_file() && p.permissions().mode() & 0o100 != 0) {
            return Err(refused(format!(
                "it has no program .kit/checks/{check}, and no earlier release has this check"
            )));
        }
    }
    Ok(())
}

/// Refuses a tree with a file that a campaign has not opened to the store, by the last report of each host. Where that one does not read,
/// the last whole one says which campaigns the host has. A list can have changed since then, so a campaign that has one there waits.
fn opened(seen: &[&Seen], kit: &str, tree: &Path) -> Result<(), (Word, String)> {
    let mut paths = Vec::new();
    lay::paths(tree, "", &mut paths).map_err(waits)?;
    let unknown = |why: &str| {
        waits(format!(
            "which files its campaigns opened is not known: {why}. Repair that report, or `forget` its host"
        ))
    };
    // Each report, and behind the last whole one of a host what does not read there now, with the report that has the rest.
    let mut reports = Vec::new();
    for seen in seen {
        for report in seen.reports.iter().flatten() {
            reports.push((report, None));
            if let Some(why) = report["faults"]["joins"][1].as_str() {
                let host = head::host_of(report);
                let why = format!("the record of a join at {host} does not read: {why}");
                let last = seen.last.get(host).ok_or_else(|| unknown(&why))?;
                reports.push((last, Some((why, report))));
            }
        }
        for last in seen.before() {
            let why = &seen.lost[head::host_of(last)];
            reports.push((last, Some((why.clone(), &Value::Null))));
        }
    }
    for (report, gone) in reports {
        let host = head::host_of(report);
        if let Some((why, _)) = gone.as_ref().filter(|_| head::is_unknown(report)) {
            return Err(unknown(why));
        }
        let has_row = |report: &Value, campaign: &str| {
            let mut rows = report["directories"].as_array().into_iter().flatten();
            rows.any(|row| row["kit"] == kit && row["campaign"] == campaign)
        };
        // A row of the present report counts ahead of the kept one.
        let present = |campaign: &str| gone.as_ref().is_some_and(|(_, now)| has_row(now, campaign));
        // The line of a directory names its campaign alone.
        let told = |campaign: &str, words: &str| {
            let start = format!("{campaign}: ");
            let mut lines = report["lines"].as_array().into_iter().flatten();
            lines.any(|line| {
                let line = line.as_str().and_then(|line| line.strip_prefix(&start));
                line.is_some_and(|line| line.contains(words))
            })
        };
        let joins = report["campaigns"].as_array().into_iter().flatten();
        let joins = joins.map(|row| &row["subscription"]);
        for join in joins.filter(|join| join["kit"] == kit) {
            let campaign = join["campaign"].as_str().unwrap_or_default();
            // The word can be on another kit of the campaign, and this one has its row then.
            let row = has_row(report, campaign) || present(campaign);
            if !row && told(campaign, "the record of its files does not read") {
                return Err(unknown(&format!(
                    "the record of the files of {campaign} at {host} does not read"
                )));
            }
        }
        let rows = report["directories"].as_array().into_iter().flatten();
        for row in rows.filter(|row| row["kit"] == kit) {
            let campaign = row["campaign"].as_str().unwrap_or_default();
            if present(campaign) {
                continue;
            }
            let forgot = told(campaign, "`forget-paths` took out");
            // A build from 0.3.13 on says `all` for a join without a list. Where it says nothing, its marks had no room.
            let shut: Vec<_> = match row.get("opens") {
                None if row["open"].is_null() && !forgot => continue,
                Some(opens) if gone.is_some() && opens == "all" => continue,
                _ if gone.is_some() => {
                    let (why, at) = (gone.map(|(why, _)| why), report["at"].as_str());
                    return Err(unknown(&format!(
                        "{}, and what {campaign} opened at {host} stands in the report of {} alone",
                        why.unwrap_or_default(),
                        at.unwrap_or("no known time")
                    )));
                }
                None | Some(Value::Null) => {
                    let version = report["version"].as_str().unwrap_or("an earlier build");
                    return Err(refused(format!(
                        "the store of {host} does not report which files {campaign} opened. It runs {version}, and \
                         0.3.13 reports them for lists of up to {} files at a host",
                        lay::MARKED
                    )));
                }
                Some(opens) => (paths.iter())
                    .filter(|path| !lay::opens_to(opens, path))
                    .collect(),
            };
            if !shut.is_empty() {
                let named: Vec<_> = shut.iter().take(5).map(|path| path.as_str()).collect();
                let more = match shut.len() - named.len() {
                    0 => String::new(),
                    more => format!(" and {more} more"),
                };
                return Err(refused(format!(
                    "{campaign} at {host} has not opened {}{more} to the store. Where one stands there, the release would \
                     take it in. Put on its list of open files what the store may have, and `join` again",
                    named.join(", ")
                )));
            }
        }
    }
    Ok(())
}

/// Whether a failed owner-rows test marks the candidate as waiting for its receipt.
/// The second form marks every failure, also behind a partial ship, so that the kit is
/// not held by the queue for a digest that nobody has played (Ergo's high).
fn after_rows_failure<K>(releases: &BTreeMap<K, u64>) -> bool {
    let _ = releases;
    true
}

#[cfg(test)]
mod rows_pending_cases {
    use super::after_rows_failure;
    use std::collections::BTreeMap;

    // A candidate that shipped in one channel and waits in another still has `releases`
    // left over. Ergo's high: the first cure set `rows_pending` only where that map was
    // empty, so a red or missing receipt held the kit behind a partial ship. The second
    // form sets it behind every owner-rows failure.
    //
    // `first` is the first form, `rows_pending.set(releases.is_empty())`: it marks the
    // wait only where nothing shipped. `cured` is the second, `set(true)`.
    #[test]
    fn a_rows_wait_does_not_hold_the_kit_behind_a_partial_ship() {
        // `releases` is the map of channels that this candidate has already shipped in;
        // a partial ship leaves it nonempty. The first form returned `releases.is_empty()`,
        // so a partial ship lost the mark and the queue held the kit for a digest that
        // nobody has played. The cure marks every owner-rows failure.
        let partial: BTreeMap<&str, u64> = BTreeMap::from([("one", 1)]);
        let empty: BTreeMap<&str, u64> = BTreeMap::new();
        let first = |releases: &BTreeMap<&str, u64>| releases.is_empty();
        assert!(first(&empty), "the first form marks an empty ship");
        assert!(!first(&partial), "a partial ship loses the mark: the high");
        assert!(after_rows_failure(&empty), "the cure marks an empty ship");
        assert!(
            after_rows_failure(&partial),
            "the cure marks a partial ship too"
        );
    }
}
