//! The gate: a helper hands a tree in, and one program with the key ships it. A candidate is a directory of the inbox, with its
//! tree, its description and, behind a pass, the outcome.

use crate::channel::{self, overtaken, Channel, Parcel, Shipment};
use crate::deployment::bundle;
use crate::files::{self, At, Res};
use crate::head::{self, Seen};
use crate::lay;
use crate::owed::{self, State};
use crate::pass::{copy, moment};
use crate::text::rfc3339;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, TryLockError};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const TREE: &str = "tree";
const CANDIDATE: &str = "candidate.json";
const OUTCOME: &str = "outcome.json";
const LOCK: &str = ".lock";
/// A finished candidate stays this long as a record.
const STAYS: Duration = Duration::from_secs(30 * 24 * 3600);
/// An owed tree that was refused is looked at again behind this time.
const AGAIN: Duration = Duration::from_secs(3600);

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
    /// The first pass with this outcome.
    since: String,
    /// The number of the release in each channel.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    releases: BTreeMap<String, u64>,
}

type Verdict = Result<BTreeMap<String, u64>, (Word, String)>;

fn waits(why: impl Into<String>) -> (Word, String) {
    (Word::Waits, why.into())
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

/// Lays a copy of TREE in INBOX as a candidate. It stands there whole or not at all.
pub fn hand_in(inbox: &Path, tree: &Path, mut candidate: Candidate) -> Res<PathBuf> {
    channel::named(&candidate.kit, &candidate.contract, &candidate.checks)?;
    files::directory(inbox)?;
    candidate.digest = bundle::digest(tree).at(tree.display())?;
    let place = inbox.join(name_of(&candidate.kit, &candidate.at, &candidate.digest));
    if place.exists() {
        return Ok(place);
    }
    let new = inbox.join(format!(".hand-in.new-{}", std::process::id()));
    files::remove(&new)?;
    let laid = (|| {
        copy(tree, &new.join(TREE))?;
        if bundle::digest(&new.join(TREE)).at(tree.display())? != candidate.digest {
            return Err(format!("{}: it changed during the copy", tree.display()));
        }
        files::save(&new.join(CANDIDATE), &candidate)?;
        let dir = File::open(inbox).at(inbox.display())?;
        rustix::fs::syncfs(&dir).at(inbox.display())?;
        fs::rename(&new, &place).at(place.display())?;
        dir.sync_all().at(inbox.display())
    })();
    if laid.is_err() {
        files::remove(&new)?;
    }
    laid.map(|()| place)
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
    channels: &'a [Channel],
    seen: Vec<Seen>,
    key: &'a Path,
    scratch: &'a Path,
}

/// One pass over INBOX. The first value has a line for each candidate that is not finished, and the second each input that did
/// not read.
pub fn pass(
    inbox: &Path,
    channels: &[Channel],
    key: &Path,
    expected: Option<&Path>,
    scratch: &Path,
) -> Res<(Vec<String>, Vec<String>)> {
    let (mut said, mut faults) = (Vec::new(), Vec::new());
    files::directory(inbox)?;
    let lock = inbox.join(LOCK);
    let lock = File::create(&lock).at(lock.display())?;
    match lock.try_lock() {
        Err(TryLockError::WouldBlock) => {
            return Ok((vec!["another pass is at work".into()], faults))
        }
        taken => taken.at(inbox.display())?,
    }
    clear(inbox)?;
    let seen: Res<Vec<_>> = (channels.iter())
        .map(|channel| head::look(channel, scratch).at(&channel.source))
        .collect();
    let gate = Gate {
        channels,
        seen: seen?,
        key,
        scratch,
    };
    if let Some(file) = expected {
        gate.owed(inbox, file, &mut said, &mut faults);
    }
    let mut open = Vec::new();
    for entry in fs::read_dir(inbox).at(inbox.display())? {
        let dir = entry.at(inbox.display())?.path();
        let name = dir.file_name().unwrap_or_default().to_string_lossy();
        if name.starts_with('.') || !dir.is_dir() {
            continue;
        }
        let name = name.into_owned();
        let last = files::optional::<Outcome>(&dir.join(OUTCOME)).unwrap_or(None);
        if let Some(last) = last.as_ref().filter(|last| last.outcome != Word::Waits) {
            let done = match older(&last.since, STAYS) {
                true => files::remove(&dir),
                false if last.outcome == Word::Shipped => files::remove(&dir.join(TREE)),
                false => Ok(()),
            };
            faults.extend(done.err());
            continue;
        }
        match files::read::<Candidate>(&dir.join(CANDIDATE)) {
            Ok(candidate) => open.push((candidate.at.clone(), name, dir, candidate, last)),
            Err(why) => faults.push(format!("{name}: {why}")),
        }
    }
    open.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    let mut held = BTreeMap::new();
    for (_, name, dir, candidate, last) in open {
        let verdict = match held.get(&candidate.kit) {
            Some(ahead) => Err(waits(format!("{ahead} of the same kit is ahead of it"))),
            None => gate.judge(&name, &dir, &candidate),
        };
        let (outcome, why, releases) = match verdict {
            Ok(releases) => (Word::Shipped, String::new(), releases),
            Err((outcome, why)) => (outcome, why, BTreeMap::new()),
        };
        if outcome == Word::Waits {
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
        if same.as_ref().is_none_or(|last| last.why != why) {
            let since = same.map_or_else(|| rfc3339(SystemTime::now()), |last| last.since);
            let outcome = Outcome {
                outcome,
                why,
                since,
                releases,
            };
            files::save(&dir.join(OUTCOME), &outcome)?;
        }
        if outcome == Word::Shipped {
            files::remove(&dir.join(TREE))?;
        }
    }
    Ok((said, faults))
}

impl Gate<'_> {
    /// Hands in each approved tree of FILE that is younger than the last release of its kit.
    fn owed(&self, inbox: &Path, file: &Path, said: &mut Vec<String>, faults: &mut Vec<String>) {
        let (rows, unread) = owed::expected(file);
        if !unread.is_empty() {
            // A row that does not read can approve another tree of the same kit.
            faults.extend(unread);
            return;
        }
        let owed = owed::owed(self.channels, file, None, self.scratch);
        faults.extend(owed.faults);
        let mut kits = BTreeMap::<String, Vec<owed::Line>>::new();
        for line in owed.rows {
            if let (State::Owed, Some(kit)) = (line.state, line.kit.clone()) {
                kits.entry(kit).or_default().push(line);
            }
        }
        for (kit, lines) in kits {
            let mine = rows.iter().filter(|row| !row.ended);
            let mut mine = mine.filter(|row| row.kit.as_ref() == Some(&kit));
            let first = mine.next().map_or("", |row| row.host.as_str());
            if let Err(why) = self.owe(inbox, &kit, &lines, first) {
                said.push(format!("{kit}: its approved tree is not handed in: {why}"));
            }
        }
    }

    fn owe(&self, inbox: &Path, kit: &str, lines: &[owed::Line], first: &str) -> Res<()> {
        let trees: BTreeSet<_> = lines.iter().map(|line| &line.approved).collect();
        if trees.len() > 1 {
            return Err(format!("the file approves {} trees of it", trees.len()));
        }
        let tree = lines.iter().find_map(|line| line.tree.as_ref());
        let tree = Path::new(tree.ok_or("the file has its digest and no path")?);
        let at = lines
            .iter()
            .filter_map(|line| line.approved_at.clone())
            .max();
        let at = at.ok_or("the file does not date it")?;
        let last = self.channels.iter().zip(&self.seen).find_map(|(c, seen)| {
            let last = seen.head.as_ref()?.kits.get(kit)?.last().0?;
            let object = format!("releases/{last}");
            Some(c.parcel(kit, &object, self.scratch).transpose()?.at(kit))
        });
        let last =
            last.ok_or("no release of it was shipped, so hand the first one in by a call")??;
        let digest = bundle::digest(tree).at(tree.display())?;
        let outcome = inbox.join(name_of(kit, &at, &digest)).join(OUTCOME);
        let old = files::optional::<Outcome>(&outcome).unwrap_or(None);
        if old.is_some_and(|old| old.outcome == Word::Refused && older(&old.since, AGAIN)) {
            files::remove(&outcome)?;
        }
        let candidate = Candidate {
            kit: kit.to_owned(),
            contract: last.0.release.contract,
            checks: last.0.release.checks,
            from: format!("the tree that was approved at {at}"),
            holds: BTreeSet::new(),
            stages: Some(format!("{first} / {}", head::ALL)),
            uses: None,
            rest: None,
            digest,
            at,
        };
        hand_in(inbox, tree, candidate).map(|_| ())
    }

    /// Ships CANDIDATE where nothing holds it. A pass that was killed is done again: a release that carries the NAME of the
    /// candidate is its own.
    fn judge(&self, name: &str, dir: &Path, candidate: &Candidate) -> Verdict {
        let Candidate { kit, at, .. } = candidate;
        channel::named(kit, &candidate.contract, &candidate.checks).map_err(refused)?;
        let has = |seen: &Seen| {
            let named = seen.head.as_ref().is_some_and(|h| h.kits.contains_key(kit));
            named || seen.reports.iter().flatten().any(|r| head::has_kit(r, kit))
        };
        let mut chosen: Vec<_> = (0..self.seen.len())
            .filter(|n| has(&self.seen[*n]))
            .collect();
        if chosen.is_empty() && self.seen.len() == 1 {
            chosen.push(0);
        }
        if chosen.is_empty() {
            let why = "no head names this kit and no host has it, so the channel is not known. `sign` it in one";
            return Err(refused(why));
        }
        let (mut releases, mut left) = (BTreeMap::new(), Vec::new());
        for n in &chosen {
            let channel = &self.channels[*n];
            let (head, _) = head::current(channel, self.key, self.scratch).map_err(waits)?;
            let head = head.ok_or_else(|| waits(format!("{} has no head", channel.source)))?;
            let row = head.kits.get(kit);
            let given = row.and_then(|row| row.last().0).unwrap_or_default();
            let (own, last) = self.own(channel, name, candidate, given).map_err(waits)?;
            let shown = self.seen[*n].head.as_ref();
            let shown = shown.and_then(|h| h.kits.get(kit)?.last().0);
            if let Some(own) = own.filter(|own| shown >= Some(*own) || *own < given) {
                releases.insert(channel.source.clone(), own);
                continue;
            }
            if let Some(frozen) = head.frozen.as_ref().filter(|frozen| frozen.covers(kit)) {
                return Err(waits(format!("it is {}", frozen.sentence())));
            }
            if let Some(why) = overtaken(row, last.as_ref(), at) {
                return Err(refused(format!(
                    "{why}. Hand it in again where it is still the right one"
                )));
            }
            left.push((channel, last));
        }
        if left.is_empty() {
            return Ok(releases);
        }
        let tree = dir.join(TREE);
        let digest = bundle::digest(&tree).at("its tree").map_err(refused)?;
        if digest != candidate.digest {
            let why = format!(
                "its tree has the digest {digest}, and it was handed in with {}",
                candidate.digest
            );
            return Err(refused(why));
        }
        for (_, last) in &left {
            tested(&tree, candidate, last.as_ref()).map_err(refused)?;
        }
        let seen: Vec<_> = chosen.iter().map(|n| &self.seen[*n]).collect();
        opened(&seen, kit, &tree)?;
        let channels: Vec<_> = chosen.iter().map(|n| &self.channels[*n]).collect();
        let wanted = head::Wanted {
            stages: candidate.stages.as_deref(),
            urgent: None,
            uses: candidate.uses,
            rest: candidate.rest,
        };
        let plan = head::plan(&channels, &seen, kit, &wanted, self.scratch).map_err(refused)?;
        for (channel, _) in left {
            let wanted = Shipment {
                kit,
                contract: &candidate.contract,
                checks: candidate.checks.clone(),
                tree: &tree,
                from: &candidate.from,
                holds: candidate.holds.clone(),
                candidate: Some(channel::Candidate { name, at }),
            };
            // What the calls above can tell is settled, so a fault here can pass: the channel, the head's room, or a
            // word that came meanwhile.
            let shipped = channel.ship(self.key, wanted, &plan, self.scratch);
            let (release, _) = shipped.map_err(waits)?;
            releases.insert(channel.source.clone(), release.generation);
        }
        Ok(releases)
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
            let own = parcel
                .as_ref()
                .is_some_and(|p| p.candidate.as_deref() == Some(name));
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

/// Refuses a tree that lacks a program for one of its checks. A check that the LAST release has too can be the campaign's own.
fn tested(tree: &Path, candidate: &Candidate, last: Option<&Parcel>) -> Res<()> {
    let before = last.map(|last| &last.release.checks);
    if let Some(lost) = before.and_then(|b| b.difference(&candidate.checks).next()) {
        return Err(format!(
            "it leaves out the check {lost}, which each later release must keep"
        ));
    }
    for check in &candidate.checks {
        let program = tree.join(".kit/checks").join(check).metadata();
        let program = program.is_ok_and(|p| p.is_file() && p.permissions().mode() & 0o100 != 0);
        if !program && before.is_none_or(|before| !before.contains(check)) {
            return Err(format!(
                "it has no program .kit/checks/{check}, and no earlier release has this check"
            ));
        }
    }
    Ok(())
}

/// Refuses a tree with a file that a campaign has not opened to the store, by the last report of each host.
fn opened(seen: &[&Seen], kit: &str, tree: &Path) -> Result<(), (Word, String)> {
    let mut paths = Vec::new();
    lay::paths(tree, "", &mut paths).map_err(refused)?;
    for report in seen.iter().flat_map(|seen| &seen.reports) {
        let unknown = |why: &str| {
            waits(format!(
                "which files its campaigns opened is not known: {why}"
            ))
        };
        let report = report.as_ref().map_err(|why| unknown(why))?;
        let host = head::host_of(report);
        if let Some(why) = report["faults"]["joins"][1].as_str() {
            return Err(unknown(&format!(
                "the record of a join at {host} does not read: {why}"
            )));
        }
        let rows = report["directories"].as_array().into_iter().flatten();
        for row in rows.filter(|row| row["kit"] == kit) {
            let campaign = row["campaign"].as_str().unwrap_or_default();
            let start = format!("{campaign} {kit}: ");
            let mut lines = report["lines"].as_array().into_iter().flatten();
            let forgot = lines.any(|line| {
                let line = line.as_str().and_then(|line| line.strip_prefix(&start));
                line.is_some_and(|line| line.contains("`forget-paths` took out"))
            });
            let shut: Vec<_> = match &row["opens"] {
                Value::Null if row["open"].is_null() && !forgot => continue,
                Value::Null => {
                    let version = report["version"].as_str().unwrap_or("an earlier build");
                    return Err(refused(format!(
                        "the store of {host} does not report which files {campaign} opened. It runs {version}, and \
                         0.3.12 reports them for a list of up to {} files",
                        lay::MARKED
                    )));
                }
                opens => (paths.iter())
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
