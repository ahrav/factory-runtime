//! `owed` compares a file of expected campaigns with the signed head and the hosts' reports, and gives each campaign and kit
//! one state. The comparison is read-only.

use crate::channel::{Channel, Parcel};
use crate::deployment::bundle;
use crate::files::{self, At, Res};
use crate::head::{self, Frozen, Head, Named, Row, Seen};
use crate::host::{HOST, SELF};
use crate::late;
use crate::lay;
use crate::pass::{moment, QUIET, STEP};
use crate::text::rfc3339;
use crate::trees::{self, Trees};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

/// How far the clock of another machine can be ahead.
const AHEAD: Duration = Duration::from_secs(300);

/// The contract and the checks of a tree come from the last release. The first tree gets them from its helper.
pub const FIRST: &str = "no release of this kit was shipped, so nothing here says its contract and its checks. Its helper knows them and \
                         hands this first tree in with `hand-in`, which needs no key, within a day of its approval. Behind that day the keeper of the channel \
                         starts an agent that does it, or the second keeper where that one is absent";

const FIELDS: &str = "HOST, CAMPAIGN, SINCE, KIT, APPROVED, APPROVED_AT and, for a campaign that has ended, WHEN AND WHY";

#[derive(Clone, Debug)]
pub struct Expected {
    pub host: String,
    pub campaign: String,
    pub since: Option<SystemTime>,
    pub kit: Option<String>,
    pub approved: Approved,
    pub approved_at: Option<SystemTime>,
    pub ended: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Approved {
    Newest,
    Tree {
        digest: String,
        at: Option<String>,
        /// The digest is the one of what stands at the path. Otherwise the file has it.
        read: bool,
    },
    Unread,
}

impl Approved {
    /// The tree that is approved, in whatever form the file names it. The empty one does not read.
    pub fn digest(&self) -> Option<&str> {
        match self {
            Approved::Newest => None,
            Approved::Tree { digest, .. } => Some(digest),
            Approved::Unread => Some(""),
        }
    }

    /// Whether two lines of one campaign approve one tree. Two paths can part later, and so can a digest
    /// and what stands at its path, so they do not agree.
    fn agrees(&self, other: &Approved) -> bool {
        let place = |approved: &Approved| match approved {
            Approved::Tree { at, read, .. } => at.clone().map(|at| (at, *read)),
            _ => None,
        };
        let places = place(self).zip(place(other));
        self.digest() == other.digest() && places.is_none_or(|(one, two)| one == two)
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    Failed,
    Owed,
    NotEnrolled,
    Unknown,
    Waiting,
    OnItsWay,
    Current,
}

const STATES: [(State, &str); 7] = [
    (State::Failed, "failed"),
    (State::Owed, "owed"),
    (State::NotEnrolled, "not enrolled"),
    (State::Unknown, "unknown"),
    (State::Waiting, "waiting"),
    (State::OnItsWay, "on its way"),
    (State::Current, "current"),
];

impl State {
    fn word(self) -> &'static str {
        let named = STATES.iter().find(|(state, _)| *state == self);
        named.map_or("", |(_, word)| word)
    }
}

#[derive(Debug, Serialize)]
pub struct Line {
    pub state: State,
    pub host: String,
    pub campaign: String,
    pub kit: Option<String>,
    pub since: Option<String>,
    pub why: String,
    pub release: Option<u64>,
    pub approved: Option<String>,
    pub approved_at: Option<String>,
    pub tree: Option<String>,
}

#[derive(Debug, Default, Serialize)]
pub struct Owed {
    pub complete: bool,
    pub faults: Vec<String>,
    pub rows: Vec<Line>,
    pub ended: usize,
    #[serde(skip)]
    pub tied: BTreeSet<String>,
}

impl Owed {
    pub fn sentences(&self) -> Vec<String> {
        let mut said: Vec<_> = self.rows.iter().map(Line::sentence).collect();
        let count = |state| self.rows.iter().filter(|row| row.state == state).count();
        let counts = STATES.map(|(state, word)| format!("{} {word}", count(state)));
        said.push(format!(
            "{} rows: {}. {} have ended",
            self.rows.len(),
            counts.join(", "),
            self.ended
        ));
        said
    }
}

impl Line {
    fn sentence(&self) -> String {
        let since = self
            .since
            .as_deref()
            .map_or("for an unknown time".into(), |since| {
                let ago = moment(since).and_then(|at| at.elapsed().ok());
                let minutes = ago.map_or(0, |ago| ago.as_secs() / 60);
                format!("since {since}, {} h {} min", minutes / 60, minutes % 60)
            });
        format!(
            "{}: {} {} at {} {since}: {}",
            self.state.word(),
            self.campaign,
            self.kit.as_deref().unwrap_or("-"),
            self.host,
            self.why.replace('\n', " | ")
        )
    }
}

/// The file of expected campaigns as it reads.
#[derive(Debug, Default)]
pub struct Listed {
    pub rows: Vec<Expected>,
    pub faults: Vec<String>,
    /// A line gave no row, so the file can say more of any kit than ROWS.
    pub lost: bool,
}

pub fn expected(file: &Path) -> Listed {
    let name = file.display();
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(why) => {
            return Listed {
                faults: vec![format!("{name}: {why}")],
                lost: true,
                ..Listed::default()
            }
        }
    };
    let (mut rows, mut faults) = (Vec::<Expected>::new(), Vec::new());
    let mut lost = false;
    let mut trees = BTreeMap::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let mut fault = |why: String| faults.push(format!("{name} line {}: {why}", n + 1));
        let fields: Vec<_> = line.split('\t').map(str::trim).collect();
        let ([host, campaign, since, kit, approved, approved_at]
        | [host, campaign, since, kit, approved, approved_at, _]) = fields[..]
        else {
            fault(format!(
                "expected the fields {FIELDS}, with a tab between them"
            ));
            lost = true;
            continue;
        };
        if [host, campaign, kit].iter().any(|word| word.is_empty()) {
            fault("a host, a campaign or a kit has no name".into());
            lost = true;
            continue;
        }
        let kit = (kit != "-").then(|| kit.to_owned());
        let twice = rows.iter().position(|row: &Expected| {
            row.host == host && row.campaign == campaign && row.kit == kit
        });
        if twice.is_some() {
            fault(format!("{campaign} has this kit twice at {host}"));
        }
        let mut time = |text: &str| {
            let at = moment(text);
            if at.is_none() && text != "-" {
                fault(format!("{text:?} is no time such as 2026-12-26T20:45Z"));
            }
            at
        };
        let (since, approved_at) = (time(since), time(approved_at));
        let soon = SystemTime::now() + AHEAD;
        let ahead = approved_at.is_some_and(|at| at > soon);
        if ahead {
            fault("the approval lies in the future".into());
        }
        let ended = fields.get(6).is_some_and(|why| !["", "-"].contains(why));
        let approved = match approved {
            _ if ended => Approved::Newest,
            "-" => Approved::Newest,
            _ if ahead => Approved::Unread,
            place if place.starts_with('/') => {
                // A home can be a link, and a digest takes no path through one.
                let real = || bundle::digest(&fs::canonicalize(place)?);
                let read = || real().at(place);
                match trees.entry(place.to_owned()).or_insert_with(read) {
                    Ok(digest) => Approved::Tree {
                        digest: digest.clone(),
                        at: Some(place.to_owned()),
                        read: true,
                    },
                    Err(why) => {
                        fault(format!("the approved tree does not read: {why}"));
                        Approved::Unread
                    }
                }
            }
            other => {
                let (digest, place) = match other.split_once(':') {
                    Some((digest, place)) => (digest, Some(place)),
                    None => (other, None),
                };
                let whole = digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit());
                let wrong = match place {
                    None if !whole => Some("is no digest of a tree and no absolute path"),
                    Some(_) if !whole => {
                        Some("has no digest of 64 hexadecimal characters ahead of its colon")
                    }
                    Some(place) if !place.starts_with('/') => {
                        Some("has no absolute path behind its digest")
                    }
                    _ => None,
                };
                if let Some(why) = wrong {
                    fault(format!("{other:?} {why}"));
                    Approved::Unread
                } else {
                    Approved::Tree {
                        digest: digest.to_ascii_lowercase(),
                        at: place.map(str::to_owned),
                        read: false,
                    }
                }
            }
        };
        let row = Expected {
            host: host.to_owned(),
            campaign: campaign.to_owned(),
            since,
            kit,
            approved,
            approved_at,
            ended,
        };
        match twice {
            None => rows.push(row),
            // One word that a campaign runs outweighs one that it has ended.
            Some(at) if rows[at].ended => rows[at] = row,
            Some(_) if row.ended => {}
            // Which of the two words counts is not known.
            Some(at)
                if !rows[at].approved.agrees(&row.approved)
                    || rows[at].approved_at != row.approved_at =>
            {
                rows[at].approved = Approved::Unread;
                let both = rows[at].approved_at.zip(row.approved_at);
                rows[at].approved_at = both.map(|(one, other)| one.max(other));
            }
            // Both approve one tree, so the path of the one that has a path stays.
            Some(at) if matches!(rows[at].approved, Approved::Tree { at: None, .. }) => {
                rows[at] = row;
            }
            Some(_) => {}
        }
    }
    if rows.is_empty() && faults.is_empty() {
        faults.push(format!("{name}: it names no campaign"));
        lost = true;
    }
    Listed { rows, faults, lost }
}

type Word = (State, Option<String>, String);

fn word(state: State, since: Option<&str>, why: impl Into<String>) -> Word {
    let since = since.filter(|since| !since.is_empty());
    (state, since.map(str::to_owned), why.into())
}

/// `record` describes a failed check or lay.
fn of_failure(record: &Value) -> State {
    ended(record["disk"] == true)
}

/// A host disk failure leaves the release outcome undetermined, so `ended` returns `State::Waiting`.
fn ended(disk: bool) -> State {
    match disk {
        true => State::Waiting,
        false => State::Failed,
    }
}

fn rows<'a>(report: &'a Value, name: &str) -> impl Iterator<Item = &'a Value> {
    report[name].as_array().into_iter().flatten()
}

pub struct Join<'a> {
    pub report: &'a Value,
    campaign: Option<&'a Value>,
    pub directory: Option<&'a Value>,
    pub line: Option<&'a str>,
}

impl<'a> Join<'a> {
    pub fn of(report: &'a Value, campaign: &str, kit: &str) -> Join<'a> {
        let mine = |row: &Value| row["campaign"] == campaign && row["kit"] == kit;
        let start = format!("{campaign} {kit}: ");
        // The store's own join names itself in no other way until its first release arrives.
        let bare = |line: &&str| {
            campaign == HOST
                && kit == SELF
                && line.starts_with("the store runs the program that setup laid")
        };
        let mut lines = rows(report, "lines").filter_map(Value::as_str);
        Join {
            report,
            campaign: rows(report, "campaigns").find(|row| mine(&row["subscription"])),
            directory: rows(report, "directories").find(|row| mine(row)),
            line: lines.find_map(|line| line.strip_prefix(&start).or(Some(line).filter(bare))),
        }
    }

    fn stands(&self) -> bool {
        self.campaign.is_some() || self.directory.is_some() || self.line.is_some()
    }

    pub fn holds(&self) -> Option<(u64, &'a str)> {
        let (row, digest) = match (self.directory, self.campaign) {
            (Some(row), _) => (row, "digest"),
            (None, Some(row)) => (row, "exercised_digest"),
            (None, None) => return None,
        };
        let release = row["release"].as_u64().filter(|release| *release > 0)?;
        Some((release, row[digest].as_str()?))
    }

    /// Whether it had another release ahead of the present one.
    pub fn ran_before(&self) -> bool {
        self.before().is_some()
    }

    /// The release that it had ahead of the present one, by the number that its host counts from.
    pub fn before(&self) -> Option<u64> {
        Some(self.campaign?["previous"].as_u64()? / STEP)
    }

    /// Whether what it has is the campaign's own revision of the release.
    pub fn own(&self) -> bool {
        let number = |row: Option<&Value>, name: &str| row?[name].as_u64();
        let has = number(self.directory, "generation").or(number(self.campaign, "exercised"));
        has.is_some_and(|has| has % STEP != 0)
    }

    /// Whether it ran a revision of its own ahead of the present release, which can have taken that one in and name none.
    pub fn had_own(&self) -> bool {
        let before = self.campaign.and_then(|row| row["previous"].as_u64());
        before.is_some_and(|before| before % STEP != 0)
    }

    fn says(&self, words: &str) -> bool {
        self.line.is_some_and(|line| line.contains(words))
    }

    /// Whether the line says that release N failed, or the campaign's own revision of it.
    fn fails(&self, n: u64) -> bool {
        let own = format!("release {n} in this campaign's own revision ");
        let rest = self.line.and_then(|line| line.split_once(&own));
        let rest = rest.map(|(_, rest)| rest.trim_start_matches(|c: char| c.is_ascii_digit()));
        self.says(&format!("release {n} failed "))
            || rest.is_some_and(|r| r.starts_with(" failed "))
    }
}

struct Look<'a> {
    channels: &'a [Channel],
    seen: Vec<Res<Seen>>,
    /// Why the head of a channel is not the last word there.
    behind: Vec<Option<String>>,
    approvals: Vec<Expected>,
    unread: &'a [String],
    scratch: &'a Path,
    parcels: BTreeMap<(usize, String, u64), Res<Option<Parcel>>>,
    key: Option<&'a Path>,
    read: BTreeMap<(usize, String), Trees>,
    still: BTreeMap<(usize, String), Trees>,
    faults: BTreeSet<String>,
    tied: BTreeSet<String>,
}

impl Look<'_> {
    fn parcel(&mut self, at: usize, kit: &str, release: u64) -> Res<Option<Parcel>> {
        let key = (at, kit.to_owned(), release);
        if !self.parcels.contains_key(&key) {
            let object = format!("releases/{release}");
            let read = self.channels[at].parcel(kit, &object, self.scratch);
            if let Ok(Some((parcel, version))) = &read {
                let trees = self.read.entry((at, kit.to_owned())).or_default();
                trees.insert(release, (version.clone(), parcel.release.digest.clone()));
            }
            let parcel = read.map(|seen| seen.map(|(parcel, _)| parcel));
            self.faults.extend(parcel.clone().err());
            self.parcels.insert(key.clone(), parcel);
        }
        self.parcels[&key].clone()
    }

    /// The releases of KIT up to LAST that an earlier look read with another tree than DIGEST, each in the version that stands there now.
    fn others(&mut self, at: usize, kit: &str, digest: &str, last: u64) -> BTreeSet<u64> {
        let place = (at, kit.to_owned());
        if !self.still.contains_key(&place) {
            let (channel, key) = (&self.channels[at], self.key);
            let known = key.map_or_else(Trees::new, |key| trees::of(channel, key, kit));
            // The look ends at the approved tree, and each release is read once.
            let mut same = known.iter().rev().filter(|(_, (_, tree))| tree == digest);
            let first = same.next().map_or(1, |(n, _)| n + 1);
            let unread = |n: &u64| !self.parcels.contains_key(&(at, kit.to_owned(), *n));
            let of: Vec<_> = (first..=last).filter(unread).collect();
            let still = channel.still(kit, digest, known, &of);
            if still.is_empty() {
                return BTreeSet::new();
            }
            self.still.insert(place.clone(), still);
        }
        let others = self.still[&place].iter();
        let others = others.filter(|(_, (_, tree))| tree != digest);
        others.map(|(n, _)| *n).collect()
    }

    /// The channels in which HOST has reported or was removed, the one that says most of the join first. The second value of each
    /// is whether a store with the join reports there now.
    fn places(&self, host: &str, campaign: &str, kit: &str) -> Vec<(usize, bool)> {
        let mut all = Vec::new();
        for (at, seen) in self.seen.iter().enumerate() {
            let Ok(seen) = seen else { continue };
            let mut reports = seen.reports.iter().flatten();
            let report = reports.find(|report| head::host_of(report) == host);
            if report.is_none() && !seen.removed.contains_key(host) {
                continue;
            }
            let joined = report.is_some_and(|report| Join::of(report, campaign, kit).stands());
            let fresh = report.and_then(head::age).is_some_and(|age| age < QUIET);
            let has = seen.head.as_ref().is_some_and(|h| h.kits.contains_key(kit));
            let has = report.is_some() && has;
            all.push(((joined && fresh, joined, has), at));
        }
        all.sort_by_key(|(says, at)| (std::cmp::Reverse(*says), *at));
        all.into_iter().map(|(says, at)| (at, says.0)).collect()
    }

    fn judge(&mut self, row: &Expected, kit: &str) -> (Word, Option<u64>) {
        let begun = row.since.map(rfc3339);
        let begun = begun.as_deref();
        let alone = |word| (word, None);
        if matches!(row.approved, Approved::Unread) {
            let why = "what the file approves does not read";
            return alone(word(State::Unknown, begun, why));
        }
        let places = self.places(&row.host, &row.campaign, kit);
        if places.iter().filter(|(_, joined)| *joined).count() > 1 {
            let why = "stores of two channels report this join under this host's name";
            return alone(word(State::Unknown, begun, why));
        }
        let Some(&(at, _)) = places.first() else {
            let files = self.unread.iter().cloned();
            let mut unread = files.chain(self.seen.iter().filter_map(|seen| {
                match seen {
                    Err(why) => Some(why.clone()),
                    Ok(seen) => seen
                        .reports
                        .iter()
                        .find_map(|report| report.as_ref().err().cloned()),
                }
            }));
            let why = unread.next().map_or_else(
                || "no report of this host stands in the channel".into(),
                |why| format!("no report of this host was read, and one does not read: {why}"),
            );
            return alone(word(State::Unknown, begun, why));
        };
        let Ok(seen) = &self.seen[at] else {
            return alone(word(State::Unknown, begun, "the channel does not read"));
        };
        let mut reports = seen.reports.iter().flatten();
        let Some(report) = reports
            .find(|report| head::host_of(report) == row.host)
            .cloned()
        else {
            let gone = &seen.removed[&row.host];
            let why = match gone["forgotten"].as_str() {
                Some(why) => format!("the publisher forgot this host: {why}"),
                None => "the store of this host was removed".into(),
            };
            return alone(word(State::NotEnrolled, gone["removed"].as_str(), why));
        };
        let last = report["at"].as_str();
        if head::age(&report).is_none_or(|age| age >= QUIET) {
            let why = format!("its last report is of {}", last.unwrap_or("no time"));
            return alone(word(State::Unknown, last, why));
        }
        let join = Join::of(&report, &row.campaign, kit);
        if !join.stands() {
            let unread = &report["faults"]["joins"];
            if let Some(why) = unread[1].as_str() {
                let why = format!("the record of a join does not read there: {why}");
                return alone(word(State::Unknown, unread[0].as_str(), why));
            }
            let why = "the host's store has no join of it";
            return alone(word(State::NotEnrolled, begun, why));
        }
        let Some(head) = seen.head.clone() else {
            self.faults
                .insert(format!("{}: it has no head", self.channels[at].source));
            return alone(word(State::Unknown, begun, "the channel has no head"));
        };
        if let Some(why) = &self.behind[at] {
            return alone(word(State::Unknown, begun, why.as_str()));
        }
        let approved_at = row.approved_at.map(rfc3339);
        let Some(named) = head.kits.get(kit) else {
            let since = approved_at.as_deref().or(begun);
            // A release in another channel says its contract and its checks, and the gate takes them from there.
            let mut heads = self.seen.iter().flatten().flat_map(|seen| &seen.head);
            let first = !heads.any(|head| head.kits.contains_key(kit));
            return alone(match self.unshipped(at, &head, row, kit) {
                Some(why) => word(State::Unknown, since, why),
                None if first => word(State::Owed, since, FIRST),
                None => word(
                    State::Owed,
                    since,
                    "no release of this kit was shipped in the channel of this host",
                ),
            });
        };
        let target = match self.target(at, row, kit, named) {
            Ok(target) => target,
            Err(word) => return alone(word),
        };
        let release = target.generation;
        let mut word = self.compare(at, &join, row, (kit, named), &target, head.frozen.as_ref());
        word.1 = word.1.or(begun.map(str::to_owned));
        (word, Some(release))
    }

    /// Why a kit that HEAD does not name is not known to be owed.
    fn unshipped(&mut self, at: usize, head: &Head, row: &Expected, kit: &str) -> Option<String> {
        if let Some(why) = head.unread() {
            return Some(why);
        }
        if matches!(row.approved, Approved::Newest) {
            return Some(
                "no release of this kit was shipped, and the file approves no tree".into(),
            );
        }
        match self.channels[at].newest(kit, self.scratch) {
            Err(why) => {
                self.faults.insert(why.clone());
                Some(why)
            }
            Ok(Some(parcel)) => Some(format!(
                "the head does not name this kit, and release {} of it lies in the channel. `sign` names it",
                parcel.release.generation
            )),
            Ok(None) => {
                let undated = "no release of this kit was shipped, and the file does not date the approved tree";
                let undated = row.approved_at.is_none().then(|| undated.to_owned());
                self.hidden(at, kit, 1)
                    .or_else(|| self.rival(row, kit))
                    .or(undated)
            }
        }
    }

    /// Release N, which the head does not name. A call that was cut off between the release and the head leaves one.
    fn hidden(&mut self, at: usize, kit: &str, n: u64) -> Option<String> {
        match self.parcel(at, kit, n) {
            Ok(None) => None,
            Ok(Some(_)) => Some(format!(
                "release {n} lies in the channel, and the head does not name it"
            )),
            Err(why) => Some(why),
        }
    }

    /// Another row of the file that approves a tree of KIT which can be the later one.
    fn rival(&mut self, row: &Expected, kit: &str) -> Option<String> {
        let Approved::Tree { digest, .. } = &row.approved else {
            return None;
        };
        let other = self.approvals.iter().find(|other| {
            let same = matches!(&other.approved, Approved::Tree { digest: of, .. } if of == digest);
            let none = matches!(other.approved, Approved::Newest);
            let earlier = other.approved_at.is_some() && other.approved_at < row.approved_at;
            other.kit.as_deref() == Some(kit) && !same && !none && !earlier
        })?;
        self.tied.insert(kit.to_owned());
        let dated = row.approved_at.is_some() && other.approved_at.is_some();
        let known = dated && matches!(other.approved, Approved::Tree { .. });
        let what = match known {
            true => "approves another tree of this kit, and not at an earlier time",
            false => "can approve another tree of this kit at the same or a later time",
        };
        Some(format!(
            "the row of {} at {} {what}",
            other.campaign, other.host
        ))
    }

    fn target(&mut self, at: usize, row: &Expected, kit: &str, named: &Row) -> Result<Named, Word> {
        let force = named.trials().rev().map(|staged| &staged.release);
        let mut force = force.chain(&named.stands);
        let last = named.last().0.unwrap_or_default();
        let stopped = |release: u64| {
            let why = named.sentence(release).unwrap_or_default();
            word(State::Failed, named.stopped_at(release), why)
        };
        let Approved::Tree { digest, .. } = &row.approved else {
            return force.next().cloned().ok_or_else(|| stopped(last));
        };
        if let Some(named) = force.find(|named| named.digest == *digest) {
            return Ok(named.clone());
        }
        let others = self.others(at, kit, digest, last);
        for release in (1..=last).rev().filter(|n| !others.contains(n)) {
            let parcel = self.parcel(at, kit, release).ok().flatten();
            let Some(parcel) = parcel else {
                let why = format!(
                    "the channel does not show release {release}, which can have the approved tree"
                );
                let approved = row.approved_at.map(rfc3339);
                return Err(word(State::Unknown, approved.as_deref(), why));
            };
            if parcel.release.digest != *digest {
                continue;
            }
            if named.stops_at(release) {
                return Err(stopped(release));
            }
            let why = format!(
                "the file approves the tree of release {release}, and release {last} was shipped later"
            );
            return Err(word(State::Unknown, Some(&parcel.release.ready_at), why));
        }
        let signed = named.back.as_ref().map_or(0, |back| back.generation);
        let next = last.max(signed) + 1;
        let hidden = self.hidden(at, kit, next);
        let head = self.seen[at]
            .as_ref()
            .ok()
            .and_then(|seen| seen.head.as_ref());
        let mut doubt = hidden.or_else(|| head.and_then(Head::unread));
        // The way back is signed as a release of its own, later than the stopped one.
        let newest = self.parcel(at, kit, last.max(signed)).ok().flatten();
        let last = last.max(signed);
        let shipped = newest.map(|parcel| parcel.release.ready_at);
        let approved = row.approved_at.map(rfc3339);
        let later = shipped.is_some() && approved > shipped;
        if later && doubt.is_none() {
            doubt = self.rival(row, kit);
        }
        let (state, since, why) = match (&approved, &shipped) {
            (_, Some(shipped)) if doubt.is_some() => {
                let since = approved.as_ref().filter(|_| later);
                (
                    State::Unknown,
                    since.or(Some(shipped)),
                    doubt.unwrap_or_default(),
                )
            }
            (Some(approved), Some(shipped)) if later => {
                let why = format!(
                    "the approved tree is not shipped. Release {last} of {shipped} is the last one"
                );
                (State::Owed, Some(approved), why)
            }
            (Some(approved), Some(shipped)) => {
                let why = format!(
                    "no release has the approved tree. The file dates it {approved}, no later than the shipment of release {last} at \
                     {shipped}"
                );
                (State::Unknown, Some(shipped), why)
            }
            (None, Some(_)) => {
                let why = "no release has the approved tree, and the file does not date it";
                (State::Unknown, shipped.as_ref(), why.into())
            }
            (_, None) => {
                let why = format!("the channel does not show release {last} of this kit");
                (State::Unknown, approved.as_ref(), why)
            }
        };
        Err(word(state, since.map(String::as_str), why))
    }

    fn compare(
        &mut self,
        at: usize,
        join: &Join,
        row: &Expected,
        (kit, named): (&str, &Row),
        target: &Named,
        frozen: Option<&Frozen>,
    ) -> Word {
        let n = target.generation;
        let trial = named.trial(n);
        // A trial in the report names no campaign, and its line does.
        let start = format!(
            "{}/{kit}: release {n} failed its trial here: ",
            row.campaign
        );
        let mut lines = rows(join.report, "lines").filter_map(Value::as_str);
        if let Some(why) = lines.find_map(|line| line.strip_prefix(&start)) {
            let mut trials = rows(join.report, "trials");
            let mine = trials.find(|t| t["kit"] == kit && t["release"] == n && t["why"] == why);
            let since = mine.and_then(|trial| trial["at"].as_str());
            let why = format!("release {n} failed its trial there: {why}");
            return word(State::Failed, since, why);
        }
        let holds = join.holds();
        let digest_of = |release: u64| {
            let mut names = named.names().into_iter();
            names.find_map(|(named, digest)| digest.filter(|_| named == release))
        };
        let same = |(release, digest): (u64, &str)| {
            release == n
                || digest == target.digest
                || digest_of(release).as_ref() == Some(&target.digest)
        };
        let since = join.campaign.and_then(|row| row["exercised_at"].as_str());
        if join.directory.is_none() && join.says(" has passed its checks") {
            let why = "the record of its files does not read there";
            return word(State::Unknown, since, why);
        }
        if holds.is_some_and(same) {
            // The approved files are in use, and what the campaign made of them did not pass.
            let own = join.campaign.filter(|row| {
                let failed = &row["failure"]["generation"];
                failed.is_u64() && *failed == row["desired"] && join.fails(n)
            });
            if let Some(row) = own {
                let why = row["failure"]["why"].as_str().unwrap_or_default();
                let why = format!(
                    "release {n} is in use, and the campaign's own revision of it failed: {why}"
                );
                let failure = &row["failure"];
                return word(of_failure(failure), failure["since"].as_str(), why);
            }
            // A build can pass its checks and fail its first pass. The program before it runs then.
            let runs = &join.report["program"];
            let own = kit == SELF && row.campaign == HOST;
            if own && holds.is_some_and(|(_, digest)| *runs != digest) {
                let fault = &join.report["faults"]["own program"];
                if let Some(why) = fault[1].as_str() {
                    return word(State::Failed, fault[0].as_str(), why);
                }
                let why = match join.says("runs the program that setup laid") {
                    true => join.line.unwrap_or_default().to_owned(),
                    false => format!(
                        "release {n} passed its checks there, and the store runs another program"
                    ),
                };
                return word(State::Unknown, since, why);
            }
            let paused = join.campaign.is_some_and(|row| row["paused"] == true);
            let own = paused || join.says("the last start took the campaign's own program");
            if join.directory.is_none() && own {
                return word(State::Failed, since, join.line.unwrap_or_default());
            }
            let out = join.directory.map_or(0, |row| lay::count(row, "left_out"));
            if out > 0 {
                let why = format!(
                    "release {n} lacks {out} of its files in the campaign's new directory, and the next release lays them"
                );
                return word(State::Waiting, since, why);
            }
            let place = if trial.is_some() {
                "is on trial"
            } else {
                "stands"
            };
            let own = match join.directory.map_or(0, |row| lay::count(row, "changed")) {
                0 => String::new(),
                changed => format!(", with {changed} files changed by the campaign"),
            };
            // A later release that was stopped is work for its author, and the campaign lacks nothing.
            let stopped = named.halts().map(|stop| stop.of).filter(|of| *of > n);
            let stopped = stopped.max().and_then(|of| named.sentence(of));
            let stopped = stopped.map_or(String::new(), |why| format!(". {why}"));
            let why = format!("release {n} {place}{own}{stopped}");
            return word(State::Current, since, why);
        }
        let shipped = self
            .parcel(at, kit, n)
            .ok()
            .flatten()
            .map(|parcel| parcel.release.ready_at);
        let shipped = shipped.as_deref();
        if let Some((later, _)) = holds.filter(|(release, _)| *release > n) {
            let said = join.line.filter(|line| !line.is_empty());
            let said = said.map_or_else(String::new, |line| format!(". Its host says: {line}"));
            let why = format!(
                "the campaign runs release {later}, which was shipped behind the approved release {n}{said}"
            );
            return word(State::Unknown, shipped, why);
        }
        let line = join.line.unwrap_or_default();
        if join.fails(n) {
            let failure = join.campaign.map(|row| &row["failure"]);
            let since = failure.and_then(|failure| failure["since"].as_str());
            let state = failure.map_or(State::Failed, of_failure);
            return word(state, since.or(shipped), line);
        }
        if join.says(&format!("release {n} does not fit")) {
            return word(State::Failed, shipped, line);
        }
        // The campaign went back behind this release by a word of its own.
        let left = &join.report["recalls"][format!("{}/{kit}", row.campaign)];
        let between = |of: u64, to: u64| to < n && n <= of;
        let numbers = left["of"].as_u64().zip(left["to"]["generation"].as_u64());
        if numbers.is_some_and(|(of, to)| between(of, to)) {
            let why = left["why"].as_str().unwrap_or_default();
            return word(State::Waiting, left["at"].as_str(), why.to_owned());
        }
        // A join without `tree` has no row that waits.
        let mut words = rows(join.report, "words");
        let holds = |word: &&Value| word["campaign"] == row.campaign && (word["holds"] == true);
        if let Some(own) = words.find(holds).filter(|_| join.directory.is_none()) {
            let file = own["file"].as_str().unwrap_or("a file that does not read");
            let why = format!("the campaign's own word holds it: {file}");
            return word(State::Waiting, own["at"].as_str(), why);
        }
        let refusal = join.directory.map(|row| (row, &row["refusal"]));
        let refusal = refusal.filter(|(row, _)| late::release(join.report, row) == Some(n));
        if let Some((row, refusal)) = refusal {
            let since = late::since(row);
            let why = refusal["why"].as_str().unwrap_or_default();
            return match (refusal["waits"] == true, refusal["both"] == true) {
                (true, _) => word(State::Waiting, since, why),
                (_, true) => word(State::Failed, since, format!("conflict: {why}")),
                _ => word(
                    of_failure(refusal),
                    since,
                    format!("its files were not laid: {why}"),
                ),
            };
        }
        if join.says(&format!("Release {n} waits: ")) {
            return word(State::Failed, shipped, format!("conflict: {line}"));
        }
        if join.says(&format!("Release {n} was withdrawn")) {
            return word(State::Failed, shipped, line);
        }
        let part = format!("{}/{kit}", row.campaign);
        for name in ["", "channel for ", "stop of "].map(|name| format!("{name}{part}")) {
            let fault = &join.report["faults"][&name];
            if let Some(why) = fault[1].as_str() {
                let state = ended(files::of_disk(why));
                return word(state, fault[0].as_str(), format!("{name}: {why}"));
            }
        }
        if let Some(frozen) = frozen.filter(|frozen| frozen.covers(kit)) {
            let why = format!("it is {}", frozen.over(kit));
            return word(State::Waiting, Some(&frozen.at), why);
        }
        if let Some(frozen) = frozen.filter(|frozen| frozen.harms().any(|harm| harm == (kit, n))) {
            let why = format!("release {n} does harm, and this host takes the next one");
            return word(State::Waiting, Some(&frozen.at), why);
        }
        let why = match trial {
            Some(staged) if !staged.lists(&row.host) => format!(
                "release {n} is on trial at {} since {}, and this host comes at a later stage",
                match staged.hosts.len() {
                    ..=5 => head::names(&staged.hosts),
                    many => format!("{many} hosts"),
                },
                staged.since
            ),
            _ => format!("release {n} is this host's to take: {line}"),
        };
        word(State::OnItsWay, shipped, why)
    }
}

/// Why the head of a channel does not say what is in force: it has ended, or a host has seen a later one.
fn late(seen: &Seen) -> Option<String> {
    let head = seen.head.as_ref()?;
    if moment(&head.expires).is_none_or(|end| end <= SystemTime::now()) {
        return Some(format!(
            "the head {} ended at {}",
            head.serial, head.expires
        ));
    }
    let reports = seen.reports.iter().flatten();
    let mut later = reports.filter_map(|r| Some((head::host_of(r), r["head"].as_u64()?)));
    let (host, serial) = later.find(|(_, n)| (head.serial + 1..head::GREATEST).contains(n))?;
    Some(format!(
        "it shows the head {}, and {host} has seen {serial}",
        head.serial
    ))
}

/// UNREAD names each channel whose own file does not read. A host that only such a channel has is then unknown.
/// With KEY the look uses what the publisher has read of the releases before, and adds to it.
pub fn owed(
    channels: &[Channel],
    key: Option<&Path>,
    unread: &[String],
    file: &Path,
    before: Option<&Path>,
    scratch: &Path,
) -> Owed {
    let Listed {
        rows: mut all,
        mut faults,
        ..
    } = expected(file);
    faults.extend_from_slice(unread);
    let mut lost = Vec::new();
    if let Some(before) = before {
        let Listed {
            rows: earlier,
            faults: unread,
            ..
        } = expected(before);
        faults.extend(unread);
        // A campaign can move, so a row at a host that the earlier file lacks takes the place of the lost one.
        let old: BTreeSet<_> = (earlier.iter())
            .map(|row| (&row.campaign, &row.host, &row.kit))
            .collect();
        // A row that has got the name of its kit was there before.
        let new = |row: &&Expected| {
            let was = |kit| old.contains(&(&row.campaign, &row.host, kit));
            !was(&row.kit) && !was(&None)
        };
        let mut moved: Vec<_> = all.iter().filter(new).collect();
        for last in earlier.iter().filter(|last| !last.ended) {
            let same = |row: &Expected| {
                row.campaign == last.campaign && (row.kit == last.kit || last.kit.is_none())
            };
            if all.iter().any(|row| row.host == last.host && same(row)) {
                continue;
            }
            match moved.iter().position(|row| same(row)) {
                Some(at) => drop(moved.remove(at)),
                None => lost.push(last.clone()),
            }
        }
    }
    let count = all.len();
    all.retain(|row| !row.ended);
    let ended = count - all.len();
    let seen: Vec<_> = channels
        .iter()
        .map(|channel| head::look(channel, scratch))
        .collect();
    for (channel, seen) in channels.iter().zip(&seen) {
        let source = &channel.source;
        match seen {
            Err(why) => faults.push(format!("{source}: {why}")),
            Ok(seen) => {
                let unread = seen
                    .reports
                    .iter()
                    .filter_map(|report| report.as_ref().err());
                faults.extend(unread.map(|why| format!("{source}: {why}")));
                faults.extend(seen.head.as_ref().and_then(|head| head.unread()));
            }
        }
    }
    let behind: Vec<_> = seen
        .iter()
        .map(|seen| seen.as_ref().ok().and_then(late))
        .collect();
    for (channel, why) in channels.iter().zip(&behind) {
        faults.extend(why.iter().map(|why| format!("{}: {why}", channel.source)));
    }
    let mut look = Look {
        channels,
        seen,
        behind,
        approvals: all.clone(),
        unread,
        scratch,
        parcels: BTreeMap::new(),
        key,
        read: BTreeMap::new(),
        still: BTreeMap::new(),
        faults: BTreeSet::new(),
        tied: BTreeSet::new(),
    };
    let line = |row: Expected, (word, release): (Word, Option<u64>)| {
        let (state, since, why) = word;
        let approved_at = row.approved_at.map(rfc3339);
        let (approved, tree) = match row.approved {
            Approved::Tree { digest, at, .. } => (Some(digest), at),
            _ => (None, None),
        };
        Line {
            state,
            host: row.host,
            campaign: row.campaign,
            kit: row.kit,
            since,
            why,
            release,
            approved,
            approved_at,
            tree,
        }
    };
    let mut lines = Vec::new();
    for row in all {
        let judged = match &row.kit {
            Some(kit) => look.judge(&row, kit),
            None => {
                let since = row.since.map(rfc3339);
                let why = "the file names no kit of it yet";
                (word(State::NotEnrolled, since.as_deref(), why), None)
            }
        };
        lines.push(line(row, judged));
    }
    for row in lost {
        let kit = row.kit.as_deref().unwrap_or("-");
        let why = "the file has lost this row and does not say that the campaign has ended";
        faults.push(format!("{} {kit}: {why}", row.campaign));
        let since = row.since.map(rfc3339);
        lines.push(line(
            row,
            (word(State::Unknown, since.as_deref(), why), None),
        ));
    }
    lines.sort_by(|a, b| {
        let key = |line: &Line| (line.state, line.campaign.clone(), line.kit.clone());
        key(a).cmp(&key(b))
    });
    faults.extend(look.faults);
    for ((at, kit), read) in look.read {
        if let Some(key) = key {
            trees::keep(&channels[at], key, &kit, read);
        }
    }
    Owed {
        complete: faults.is_empty(),
        faults,
        rows: lines,
        ended,
        tied: look.tied,
    }
}
