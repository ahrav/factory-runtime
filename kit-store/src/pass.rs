//! One pass over a host's store: take what the channel has, bring each campaign to it, renew the
//! store's own program, remove what nothing needs, and report. A fault in one part leaves the
//! others to run, and each fault stays in the state with the time it began.

use crate::ahead::{self, Installed};
use crate::attach::{self, obstacles, Laid};
use crate::channel::{Miss, Parcel, Release, MAX_REPORT};
use crate::deployment::{self, bundle, Keep, Observation, PinnedRelease, Subscription};
use crate::diff::{self, Side};
use crate::direct;
use crate::durable::sha256;
use crate::earlier::Earlier;
use crate::facts::{self, Known};
use crate::files::{self, At, Res};
use crate::go;
use crate::head::{self, Force, Named, Recall, Row, Stopped};
use crate::host::{renew_own, retired, version, Config, Join, Top, HOST, SELF, VERSION};
use crate::lay::{self, Lay, Own};
use crate::rotate;
use crate::text::{parse_rfc3339, rfc3339};
use crate::trial::{Look, Trial, Verdict};
use crate::units;
use crate::words;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const FIRST_RETRY: Duration = Duration::from_secs(60);
const LAST_RETRY: Duration = Duration::from_secs(3600);
const REPORT_EVERY: Duration = Duration::from_secs(600);
/// How often a pass reads the whole tree of each release in use. A start that fell back asks at once.
const READ_EVERY: Duration = Duration::from_secs(600);
/// A lay that has waited this long for the campaign's moment is a fault that `fleet` names.
pub const PATIENCE: Duration = Duration::from_secs(24 * 3600);
/// So long a later release comes behind the revision with what `after` built. Its checks end in one pass as a rule.
const BUILT: Duration = Duration::from_secs(3600);
/// How long two passes may lie apart before the status calls the store silent.
const SILENT: Duration = Duration::from_secs(600);
/// A host with nothing new reports every ten minutes, so its last report can be that old.
pub const QUIET: Duration = Duration::from_secs(1200);

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct State {
    pub at: String,
    /// Each part that fails now, with the time of its first failure and its last reason.
    pub faults: BTreeMap<String, (String, String)>,
    /// The last removals, for a reader who asks where a release went.
    #[serde(default)]
    pub removed: Vec<String>,
    #[serde(default)]
    pub kept: BTreeMap<String, String>,
    /// The digest that the store's program runs from. A pass that it finished proves it.
    #[serde(default)]
    pub proven: Option<String>,
    /// True from the change of the store's program to the end of the pass that made it. A failure in
    /// that time is the earlier program's.
    #[serde(default)]
    pub changing: bool,
    /// Programs of the store that failed in use, each with the time and the count of its failures.
    #[serde(default)]
    pub failed: BTreeMap<String, (String, u32)>,
    #[serde(default)]
    pub reported: Option<(String, String)>,
    /// The last time that the trees in use were read whole.
    #[serde(default)]
    pub read_at: String,
    /// Each join whose own revision holds back a release of the channel, with the sentence on it.
    #[serde(default)]
    pub held: BTreeMap<String, String>,
    /// What the last look at such a release was of, so that no pass brings the same one again.
    #[serde(default)]
    pub judged: BTreeMap<String, (String, String)>,
    /// The last revision of each join that the channel has a copy of.
    #[serde(default)]
    pub sent: BTreeMap<String, String>,
    /// What each join ran ahead of the release on trial, by its digest. A stop brings that tree back.
    #[serde(default)]
    pub before: BTreeMap<String, String>,
    /// The release that `before` holds or is a revision of. An earlier build notes none, and there it counts for the one
    /// that stands.
    #[serde(default)]
    pub before_of: BTreeMap<String, u64>,
    /// For each join on trial, `ran` records the release number and the digest of the tree that the trial began with.
    #[serde(default)]
    pub ran: BTreeMap<String, (u64, String)>,
    /// Behind `before`: each release on trial that a join ran when a later one arrived, by its number. A stop of the later
    /// one brings that tree back. The first digest is of the tree as it was then, the second of the one that its trial
    /// began with.
    #[serde(default)]
    pub tried: BTreeMap<String, BTreeMap<u64, (String, String)>>,
    /// The stopped release that each join left last, and the number of the way back from it.
    #[serde(default)]
    pub left: BTreeMap<String, (u64, u64)>,
    /// The last release of each join whose archive gives no tree, with the time and the sentence on it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub broken: BTreeMap<String, (u64, String, String)>,
    /// The last way back of each join by a word of the campaign or a hand at the host.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub recalls: BTreeMap<String, Recall>,
    /// The word of the campaign that asked for the way back in `recalls`. A hand has none, and an earlier build noted none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub by: BTreeMap<String, By>,
    /// The last way back of each join that its campaign called off, while the campaign runs the same release.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub off: BTreeMap<String, Off>,
    /// The words of the campaign that asked for such a way back and were done, while their files are there: the name of the file, its line,
    /// and the time of the file at that pass, by the clock of its writer.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub asked: BTreeMap<String, BTreeSet<(String, String, String)>>,
    /// Where each word of `asked` led, by its join, its file and its line: the number of that release.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub led: BTreeMap<String, u64>,
    /// For each join that no longer has a stopped release, or never got it, the sentence on that stop.
    #[serde(default)]
    pub stops: BTreeMap<String, String>,
    /// The directory that a join's own program named in the last pass, where the store has not taken it in.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub moves: BTreeMap<String, PathBuf>,
    /// What this host saw of each release on trial. The newest of a join stands under `campaign/kit`, and each other one
    /// under that with `#` and its number.
    #[serde(default)]
    pub trials: BTreeMap<String, Trial>,
    /// `urgent` maps `campaign/kit` and a release number to the urgent release reason. Recording a reason drops the
    /// entries of that join with release numbers below the one in use.
    #[serde(default)]
    pub urgent: BTreeMap<String, BTreeMap<u64, String>>,
    #[serde(default)]
    pub holds_since: String,
    #[serde(default)]
    pub holds_seen: words::Sights,
    /// Each file of a harm whose way back is done, as `campaign/file`: the time of the file, and that of the pass which found the campaign back.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub harms: BTreeMap<String, (String, String)>,
    /// The direct release of each join that waits here for its activation.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub installed: BTreeMap<String, Installed>,
    /// What the last valid head says of each component here.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub known: BTreeMap<String, Known>,
    /// This pass entered a release.
    #[serde(skip)]
    pub entered: bool,
}

/// The file that asked for a way back. All behind `file` is as the state held it ahead of the first word that was not done. It goes back there with
/// the end of the word, and it is dropped once the way back is done.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct By {
    file: String,
    /// The way back that counted then, with the file that asked for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last: Option<(Recall, Option<String>)>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    asked: BTreeSet<(String, String, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    left: Option<(u64, u64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ran: Option<(u64, String)>,
}

/// A way back whose word no longer stood ahead of its lay. The number in the file `back` leads nowhere while this stands.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Off {
    /// The release that the campaign ran then.
    runs: u64,
    why: String,
}

impl State {
    /// The state of the last pass. One that does not read stops no pass: the pass begins anew and
    /// says so.
    pub fn of(top: &Top) -> State {
        files::optional(&top.at("state.json"))
            .and_then(|state| state.ok_or_else(String::new))
            .unwrap_or_else(|why: String| {
                let mut state = State::default();
                if !why.is_empty() {
                    state.note("last state", Err(why));
                }
                state
            })
    }

    /// Why RELEASE gave no tree here. A renewed join looks at it once more.
    pub fn broken(&self, join: &Join, release: u64) -> Option<&String> {
        let last = self.broken.get(&part_of(join));
        let last = last.filter(|(of, at, _)| *of == release && *at >= join.since);
        last.map(|(_, _, why)| why)
    }

    /// Whether the join PART ran the tree DIGEST ahead of a later release.
    pub fn ran_here(&self, part: &str, digest: &str) -> bool {
        let tried = self.tried.get(part).into_iter().flat_map(BTreeMap::values);
        let mut trees = tried.map(|(tree, _)| tree).chain(self.before.get(part));
        trees.any(|tree| tree == digest)
    }

    /// The trial of RELEASE in the join PART.
    pub fn trial(&self, part: &str, release: u64) -> Option<&Trial> {
        let own = self.trials.get(&format!("{part}#{release}"));
        let newest = self.trials.get(part).filter(|t| t.release == release);
        newest.or(own)
    }

    fn knows(&self, part: &str, release: u64) -> bool {
        let tried = self.tried.get(part);
        let tried = tried.is_some_and(|tried| tried.contains_key(&release));
        let asked = self.recalls.get(part);
        let asked = asked.is_some_and(|last| last.to.generation == release);
        tried || self.before.contains_key(part) || asked
    }

    fn note(&mut self, part: &str, result: Res<()>) {
        match result {
            Ok(()) => {
                self.faults.remove(part);
            }
            Err(why) => {
                let now = rfc3339(SystemTime::now());
                let since = self.faults.get(part).map_or(now, |f| f.0.clone());
                self.faults.insert(part.to_owned(), (since, why));
            }
        }
    }
}

/// A program of the store that failed its first pass can have met a passing trouble of the host.
const PROGRAM_RETRY: Duration = Duration::from_secs(1800);

/// The wait behind the n-th failed attempt at one release.
pub fn retry_after(attempts: u32) -> Duration {
    (FIRST_RETRY * 2u32.pow(attempts.saturating_sub(1).min(6))).min(LAST_RETRY)
}

// TRIED is the release that the pass would take now. What an earlier form of the join refused holds back nothing.
fn waits(join: &Join, seen: &Observation, tried: u64) -> bool {
    let failure = seen.failure.as_ref();
    failure
        .filter(|failure| failure.at >= join.since)
        .is_some_and(|failure| {
            // A pass that was killed says nothing on the release, so the next one tries at once. A release
            // that ends its pass every time waits like any other that fails.
            let again = failure.interrupted && failure.cuts() < deployment::INTERRUPTED_TRIES;
            // The first time that the checks run out of time is no word on the release either.
            let again = again || failure.slow == 1;
            failure.generation == tried
                && !again
                && !older(&failure.at, retry_after(failure.attempts))
        })
}

/// What this host lays nothing new of: the kit as a whole, or the one release of it that does harm and from which nothing leads back. OFF: the
/// campaign called the last way back off.
#[derive(Clone, Copy)]
struct Bar {
    kit: bool,
    harm: Option<u64>,
    off: bool,
}

/// Revisions of `from`’s base release always qualify. For other releases, a stop covering `to`’s base disqualifies `to`,
/// and `back` sets the minimum target generation when present. What BAR names qualifies only where `to == back`
/// among those targets, and with `bar.off` that one does not qualify either.
fn goes(top: &Top, key: &Subscription, bar: Bar, from: Option<u64>, to: u64) -> bool {
    let base = |generation| base_of(top, key, generation).ok();
    let from = from.and_then(base);
    let own = from.is_some() && from == base(to);
    let back = files::optional::<u64>(&back_file(top, key));
    // A stop leads to a release that ended its trial ahead of the stopped one, where none stood.
    let last = files::optional::<Stopped>(&stop_file(top, key));
    let way = !bar.off
        && back == Ok(Some(to))
        && last.is_ok_and(|last| last.is_none_or(|last| base(to) != Some(last.of)));
    own || way
        || !is_stopped(top, key, to)
            && match back {
                Ok(Some(back)) if to <= back => false,
                back => {
                    let harm = |n| base(to).is_none_or(|to| to == n);
                    back.is_ok() && !bar.kit && !bar.harm.is_some_and(harm)
                }
            }
}

fn back_file(top: &Top, key: &Subscription) -> PathBuf {
    top.checks(&key.campaign, &key.kit).join("back")
}

pub fn leads_back(top: &Top, key: &Subscription, generation: u64) -> bool {
    files::optional(&back_file(top, key)) == Ok(Some(generation))
}

/// The last number that is taken where the store was given GIVEN. A way back notes its own ahead of its publication, which a kill or a fault can end.
fn last_number(top: &Top, key: &Subscription, given: u64) -> Res<u64> {
    let back = files::optional::<u64>(&back_file(top, key))?;
    Ok(back.unwrap_or_default().max(given))
}

fn stop_file(top: &Top, key: &Subscription) -> PathBuf {
    top.checks(&key.campaign, &key.kit).join("stopped")
}

// The file keeps the last stop for a pass that reads no row of the kit. Such a pass names a file that does not read, and
// `goes` holds the release back. A row takes the place of both files.
fn note_stop(top: &Top, join: &Join, row: Option<&Row>) -> Res<()> {
    let key = key_of(join);
    let (file, back) = (stop_file(top, &key), back_file(top, &key));
    let last = files::optional::<Stopped>(&file);
    let led = files::optional::<u64>(&back);
    let Some(row) = row else {
        return last.and(led).map(|_| ());
    };
    if led.is_err() {
        files::remove(&back)?;
    }
    match row.stopped() {
        None => files::remove(&file),
        stopped if last == Ok(stopped.clone()) => Ok(()),
        stopped => files::save(&file, &stopped),
    }
}

fn is_stopped(top: &Top, key: &Subscription, generation: u64) -> bool {
    let stopped = files::optional::<Stopped>(&stop_file(top, key));
    match (stopped, base_of(top, key, generation)) {
        (Ok(None), _) => false,
        (Ok(Some(stopped)), Ok(base)) => stopped.covers(base),
        _ => true,
    }
}

/// GENERATION under the number of the release that it is or is a revision of. A person and a program of the campaign know
/// a release by the number that its publisher gave it, and a host that went back holds it under a later one.
pub fn told(top: &Top, key: &Subscription, generation: u64) -> u64 {
    let base = base_of(top, key, generation);
    base.map_or(generation, |base| base * STEP + generation % STEP)
}

/// The number that this host gives RELEASE behind LAST: a thousand of its own, or one behind it where the tree is joined to
/// the campaign's changes.
fn next_number(release: u64, last: u64, joined: bool) -> u64 {
    match joined {
        false if release * STEP > last => release * STEP,
        false => (last / STEP + 1) * STEP,
        true => {
            let next = (release * STEP).max(last) + 1;
            next + u64::from(next.is_multiple_of(STEP))
        }
    }
}

/// Each host counts upward, so a revision of an earlier release can get a number behind a later release. `bases` maps
/// such a generation to the release that the campaign revised. One build kept the same map in the file `apart`, and
/// an entry of `bases` counts ahead of one there. Each entry stays, since the generation in use can be an old one.
pub fn bases(top: &Top, key: &Subscription) -> Res<BTreeMap<u64, u64>> {
    let place = top.checks(&key.campaign, &key.kit);
    let mut all: BTreeMap<u64, u64> = files::optional(&place.join("apart"))?.unwrap_or_default();
    all.extend(files::optional::<BTreeMap<u64, u64>>(&place.join("bases"))?.unwrap_or_default());
    Ok(all)
}

pub fn base_in(bases: &BTreeMap<u64, u64>, generation: u64) -> u64 {
    *bases.get(&generation).unwrap_or(&(generation / STEP))
}

/// The number of the release that GENERATION is, or is a revision of.
pub fn base_of(top: &Top, key: &Subscription, generation: u64) -> Res<u64> {
    Ok(base_in(&bases(top, key)?, generation))
}

// A call that ended ahead of its entry can have noted another release for the same generation.
fn note_base(top: &Top, key: &Subscription, generation: u64, release: u64) -> Res<()> {
    let mut all = bases(top, key)?;
    if base_in(&all, generation) == release {
        return Ok(());
    }
    all.insert(generation, release);
    files::save(&top.checks(&key.campaign, &key.kit).join("bases"), &all)
}

/// Returns the last nonblank line of the output in `exit status: STATUS: OUTPUT`, or of `why` where it starts with `keeps `. Any other
/// form yields `None`.
pub fn last_line(why: &str) -> Option<&str> {
    // The store says this of a word of the campaign that stands.
    let said = of_ready(why).or(Some(why).filter(|why| why.starts_with("keeps ")));
    said.and_then(last_of)
}

fn last_of(said: &str) -> Option<&str> {
    said.lines().rfind(|line| !line.trim().is_empty())
}

pub fn of_ready(why: &str) -> Option<&str> {
    let end = why.strip_prefix("exit status: ")?;
    Some(end.split_once(": ")?.1)
}

/// `overdue` reports whether a lay waiting since `since` is at fault. It interprets the last line of `why` as a status from `ready`:
/// `later DATE REASON` starts `PATIENCE` at `DATE`; `keeps REASON` and `never REASON` rule out the fault.
fn overdue(since: &str, why: &str) -> bool {
    let mut words = last_line(why).unwrap_or_default().split_whitespace();
    let from = match [words.next(), words.next(), words.next()] {
        [Some("keeps"), Some(_), _] => return false,
        _ if never(why) => return false,
        [Some("later"), Some(date), Some(_)] => moment(date),
        _ => None,
    };
    older(since, PATIENCE) && from.is_none_or(|from| from + PATIENCE <= SystemTime::now())
}

/// `never` recognizes a `never` status on the last nonblank line of `ready` output when at least one reason word follows. A record of
/// `lay::REASON` characters can end ahead of that line, so `why` has to be shorter.
pub fn never(why: &str) -> bool {
    let said = of_ready(why).filter(|_| why.chars().count() < lay::REASON);
    let last = said.and_then(last_of).unwrap_or_default();
    let mut words = last.split_whitespace();
    words.next() == Some("never") && words.next().is_some()
}

/// Reads a date in UTC that ends with its minutes, seconds or milliseconds.
pub fn moment(date: &str) -> Option<SystemTime> {
    let date = date.strip_suffix('Z')?;
    let ends = [":00.000Z", ".000Z", "Z"];
    ends.iter()
        .find_map(|end| parse_rfc3339(&format!("{date}{end}")))
}

// Keeps the campaign's directory at the release that passed.
fn furnish(
    top: &Top,
    config: &Config,
    join: &Join,
    seen: &Observation,
    tree: &Path,
    read: bool,
    bar: Bar,
) -> Res<()> {
    if join.tree.is_none() {
        return Ok(());
    }
    lay::sweep(top, join)?;
    let held = lay::record(top, join)?.unwrap_or_default();
    let (Some(generation), Some(digest)) = (seen.exercised, &seen.exercised_digest) else {
        return Ok(());
    };
    if read && held.generation > 0 {
        lay::look(top, join)?;
    }
    let (key, from) = (key_of(join), Some(held.generation));
    let goes = goes(top, &key, bar, from, generation);
    let off = bar.off && leads_back(top, &key, generation);
    if !goes && (off || is_stopped(top, &key, generation)) {
        lay::take_back_cut(top, join)?;
        return lay::waive(top, join);
    }
    let waits = held.refusal.as_ref().is_some_and(|refusal| {
        refusal.generation == generation
            && !refusal.waits
            // A lay that failed used the go up, so the next look asks for a new one.
            && refusal.asks.is_none()
            && refusal.at >= join.since
            && !older(&refusal.at, retry_after(refusal.attempts))
    });
    if waits || (held.generation == generation && held.refusal.is_none()) {
        return Ok(());
    }
    if !goes {
        return lay::take_back_cut(top, join);
    }
    // A release can wait for days, and its tree can change on disk in that time.
    let store = top.store(&join.campaign, &join.kit);
    deployment::repair(&store, &key).at("the release in use")?;
    let own = own(top, join, held.generation, generation);
    let shown = match own {
        Own::No | Own::Back => show(top, join, &held, (generation, digest), tree),
        _ => Ok(None),
    };
    // The patch is for readers, so a fault of it holds up no lay.
    let (diff, shown) = shown.map_or_else(|why| (None, Err(why)), |file| (file, Ok(())));
    let diff = diff.as_deref();
    let to = (generation, &**digest, tree);
    // A release that the campaign has moved past, as one that a stop brings back, needs no new word of it.
    let bases = bases(top, &key)?;
    let (release, has) = (
        base_in(&bases, generation),
        base_in(&bases, held.generation),
    );
    let mut earlier = Earlier::of(&config.channel, top, join, release);
    let asks = join.go.is_some() && matches!(own, Own::No | Own::Back) && release > has;
    let laid = lay::lay(
        top,
        join,
        to,
        own,
        diff,
        &mut earlier,
        asks.then_some(release),
    );
    let mut laid = laid.unwrap_or_else(Lay::Fails);
    if let Lay::Asks(asks) = &mut laid {
        let last = held.refusal.filter(|last| last.generation == generation);
        if last.is_none_or(|last| last.asks.is_none_or(|asks| asks.text.is_none())) {
            // The text stands in the same write as the wait, so no reader finds one without the other. Where the channel
            // does not answer, the next pass asks for it again.
            let object = format!("releases/{release}");
            let parcel = config.channel.parcel(&join.kit, &object, &top.scratch());
            asks.text = parcel.ok().flatten().map(|(parcel, _)| parcel.from);
        }
    }
    lay::refuse(top, join, generation, &laid, diff)?;
    lay::ends(top, join, generation, tree)?;
    match laid {
        Lay::Waits(why) => {
            let waiting = lay::record(top, join)?.and_then(|held| held.refusal);
            let late = |refusal: &lay::Refusal| {
                refusal.lapsed().is_none() && overdue(&refusal.since, &why)
            };
            match waiting.filter(late) {
                Some(refusal) => Err(refusal.overdue(top, &key)),
                None => shown,
            }
        }
        _ => shown,
    }
}

/// Whether the release of GENERATION came to JOIN by `ship --urgent`.
pub fn urgent(top: &Top, join: &Join, generation: u64) -> bool {
    let release = base_of(top, &key_of(join), generation).unwrap_or(generation / STEP);
    let known = State::of(top).urgent.remove(&part_of(join));
    known.is_some_and(|known| known.contains_key(&release))
}

/// Tells whether `revise` made `generation` of the release that the directory holds as generation `laid`. A record that does
/// not read gives `Own::No`.
fn own(top: &Top, join: &Join, laid: u64, generation: u64) -> Own {
    let same = bases(top, &key_of(join))
        .is_ok_and(|bases| base_in(&bases, laid) == base_in(&bases, generation));
    let back = files::optional(&back_file(top, &key_of(join)));
    match revisions(top, join).get(&generation).filter(|_| same) {
        Some(true) => Own::Copied,
        Some(false) if join.revise_after_minutes.is_some() => Own::Made,
        _ if back == Ok(Some(generation)) => Own::Back,
        _ => Own::No,
    }
}

fn revisions_file(top: &Top, join: &Join) -> PathBuf {
    top.checks(&join.campaign, &join.kit).join("revisions")
}

/// Each number that `revise` gave a revision that is not laid yet, with true for a copy of the directory. An earlier build
/// noted the last number alone. A file that does not read counts as empty.
fn revisions(top: &Top, join: &Join) -> BTreeMap<u64, bool> {
    let noted = files::optional(&revisions_file(top, join));
    let mut all: BTreeMap<u64, bool> = noted.ok().flatten().unwrap_or_default();
    if let Ok(Some(last)) = last_revised(top, join) {
        all.entry(last).or_insert(false);
    }
    all
}

/// `revise` writes the number of each revision to `spared` ahead of its entry.
fn last_revised(top: &Top, join: &Join) -> Res<Option<u64>> {
    let spared = top.checks(&join.campaign, &join.kit).join("spared");
    let revised: Option<(u64, BTreeSet<String>)> = files::optional(&spared)?;
    Ok(revised.map(|(last, _)| last))
}

/// A release of the channel takes the thousands of a store's generations, and a campaign's own
/// revisions of it take the numbers behind it.
pub const STEP: u64 = 1000;

/// The name of a generation: a release of the channel, or a campaign's own revision of one.
pub fn named(generation: u64) -> String {
    match (generation / STEP, generation % STEP) {
        (release, 0) => format!("release {release}"),
        (release, revision) => {
            format!("release {release} in this campaign's own revision {revision}")
        }
    }
}

/// Writes the patch from what the directory holds to the release in TREE and gives its path. A release that was held back
/// ahead of this pass keeps the patch of that time while its file stands, and takes a new one where the file is gone.
/// None: the join names no `diff`, or the directory holds no release or
/// this very tree.
fn show(
    top: &Top,
    join: &Join,
    held: &lay::Record,
    (generation, digest): (u64, &str),
    tree: &Path,
) -> Res<Option<String>> {
    if join.diff.is_none() || held.digest.is_empty() || held.digest == digest {
        return Ok(None);
    }
    let refusal = held.refusal.as_ref();
    let refusal = refusal.filter(|r| r.generation == generation && r.at >= join.since);
    let kept = refusal.and_then(|r| r.diff.clone());
    if let Some(file) = kept.filter(|file| Path::new(file).exists()) {
        return Ok(Some(file));
    }
    let store = top.store(&join.campaign, &join.kit);
    let key = key_of(join);
    let generation = told(top, &key, generation);
    let wrong = || format!("the patch of {}", named(generation));
    let from = Side {
        generation: told(top, &key, held.generation),
        digest: &held.digest,
        tree: &whole(&store, &join.kit, &held.digest).at(wrong())?,
    };
    let to = Side {
        generation,
        digest,
        tree,
    };
    diff::write(top, join, &from, &to).at(wrong()).map(Some)
}

type Newest = BTreeMap<String, Res<Option<Parcel>>>;

pub fn key_of(join: &Join) -> Subscription {
    Subscription {
        campaign: join.campaign.clone(),
        kit: join.kit.clone(),
    }
}

pub fn part_of(join: &Join) -> String {
    format!("{}/{}", join.campaign, join.kit)
}

/// What a join takes now. STOPPED is the number of the release on trial that this host leaves with it.
struct Wanted {
    parcel: Parcel,
    stopped: Option<u64>,
}

/// `in_use` returns the last passing generation and its digest. If `held.generation > 0` and the directory holds another release, `in_use` returns
/// the directory's release when a stop covers `generation` or `held.generation`, or the `back` file names `generation`.
fn in_use(top: &Top, join: &Join) -> Res<Option<(u64, String)>> {
    let key = key_of(join);
    let seen = observed(top, &key)?;
    let Some((generation, digest)) =
        seen.and_then(|seen| Some((seen.exercised?, seen.exercised_digest?)))
    else {
        return Ok(None);
    };
    if join.tree.is_some() {
        let held = lay::record(top, join)?.unwrap_or_default();
        let other = base_of(top, &key, held.generation)? != base_of(top, &key, generation)?;
        let stopped = |generation| is_stopped(top, &key, generation);
        let back = leads_back(top, &key, generation);
        let gone = back || stopped(generation) || stopped(held.generation);
        if held.generation > 0 && other && gone {
            return Ok(Some((held.generation, held.digest)));
        }
    }
    Ok(Some((generation, digest)))
}

/// Whether the checks of the generation TARGET have ended here.
fn ended(seen: Option<&Observation>, target: u64) -> bool {
    seen.is_some_and(|seen| {
        let failed = seen.failure.as_ref().filter(|failure| !failure.interrupted);
        let failed = failed.map(|failure| failure.generation);
        [seen.exercised, failed].contains(&Some(target))
    })
}

// The head names what this host takes. Without one it is the channel's newest release.
fn wanted(
    top: &Top,
    config: &Config,
    join: &Join,
    force: &Force,
    newest: &mut Newest,
    state: &mut State,
    (target, ended): (u64, bool),
) -> Res<Option<Wanted>> {
    let (part, key) = (part_of(join), key_of(join));
    let base = base_of(top, &key, target)?;
    // While a revision of an earlier release awaits its checks, only a release behind that number takes its place.
    let least = match ended {
        true => 0,
        false => target / STEP,
    };
    let has = base.max(least);
    let Some(head) = force.head.as_ref().map_err(String::clone)? else {
        let found = newest
            .entry(join.kit.clone())
            .or_insert_with(|| config.channel.newest(&join.kit, &top.scratch()))
            .clone()?;
        state.held.remove(&part);
        let release = found.as_ref().map_or(0, |parcel| parcel.release.generation);
        if found.is_some() && has > release {
            return Err(format!(
                "the channel's newest is release {release}, behind {} here",
                named(told(top, &key, target))
            ));
        }
        let found = found.filter(|_| has < release);
        return Ok(found.map(|parcel| Wanted {
            parcel,
            stopped: None,
        }));
    };
    state.held.remove(&part);
    let Some(row) = head.kits.get(&join.kit) else {
        let why = match head.needs > head::FORM {
            true => format!(
                "The channel's head is for a later build of the store: it needs form {}, and this build reads {}. The \
                 store takes its own next release, and no other until then",
                head.needs,
                head::FORM
            ),
            false => "The channel's head names no release of this kit".into(),
        };
        state.held.insert(part, why);
        return Ok(None);
    };
    let failed = |release: u64| {
        let trial = state.trial(&part, release);
        trial.is_some_and(|trial| trial.verdict == Verdict::Failed)
    };
    // One that ran here can have failed since.
    let tried = state.tried.get(&part).into_iter();
    let tried = tried.flat_map(BTreeMap::keys).copied();
    let tried = tried.filter(|release| !failed(*release) && !row.halted(*release));
    let tried: BTreeSet<_> = tried.collect();
    let stood = |release: u64| tried.contains(&release);
    // Where none stood and none that is on trial ran here, the last one that ran ahead of FROM is what this host has.
    let last = |from: u64| -> Res<Option<Named>> {
        let Some(last) = tried.range(..from).next_back() else {
            return Ok(None);
        };
        let object = format!("releases/{last}");
        let parcel = config.channel.parcel(&join.kit, &object, &top.scratch())?;
        let parcel = parcel.filter(|(parcel, _)| parcel.withdrawn.is_none());
        Ok(parcel.map(|(parcel, _)| Named::of(&parcel.release)))
    };
    // The campaign's own way back says nothing on whether that release stood, so what ran ahead of it stays known.
    let chose = |state: &State, runs: u64| {
        let last = state.recalls.get(&part);
        last.is_some_and(|last| last.to.generation == runs && row.stands_at() == runs)
    };
    let left = state.left.get(&part).filter(|(_, by)| *by <= target);
    let left = left.map(|(release, _)| *release);
    let running = what_runs(top, join)?;
    let runs = running.as_ref().map(|(generation, _)| *generation);
    let runs = base_of(top, &key, runs.unwrap_or_default())?;
    if state.off.get(&part).is_some_and(|off| off.runs != runs) {
        state.off.remove(&part);
    }
    let recall = state.recalls.get(&part);
    if recall.is_some_and(|last| !pending(last, runs)) {
        if let Some(by) = state.by.get_mut(&part) {
            let file = std::mem::take(&mut by.file);
            *by = By {
                file,
                ..By::default()
            };
        }
    }
    // Behind a way back that was called off, no number up to its own is laid. So what runs here, or a later release, comes in anew.
    let off = state.off.contains_key(&part) && base != runs;
    let off = off && target <= last_number(top, &key, 0)?;
    let (has, least) = match off {
        true => (runs - 1, 0),
        false => (base, least),
    };
    let next = || row.wants(&config.host, has, least);
    let (stopped, release) = match leaves(top, join, row, left, (base, target, off), runs)? {
        // Where nothing stands behind a stopped release, a later one alone takes its place. The same where the stopped one
        // never came into use.
        Leaves::One(from) => match row
            .leads(from, stood)
            .map_or_else(|| last(from), |to| Ok(Some(to)))?
        {
            None => (None, next()),
            back => match next().filter(|next| next.generation > from && !row.stops_at(runs)) {
                None => (Some(from), back),
                next => (None, next),
            },
        },
        Leaves::Soon => (None, None),
        Leaves::None => (None, next()),
    };
    state.stops.remove(&part);
    if stopped.is_some() || release.is_none() {
        let left = left.filter(|left| *left > runs.min(base));
        let why = row.sentence(stopped.unwrap_or(base));
        let why = why.or_else(|| row.sentence(runs));
        let why = why.or_else(|| row.sentence(left?));
        let stays = stopped.is_none() && row.halted(runs) && row.stands_at() == 0;
        let stays = match stays {
            true => ". Nothing that ran here stands behind it, so this host keeps it until the next release",
            false => "",
        };
        let why = why.map(|why| (part.clone(), why + stays));
        state.held.extend(why.clone());
        state.stops.extend(why);
    }
    let Some(release) = release else {
        // No stop leads behind a release that stands, so the trees of the trials ahead of it have no use from here on. Where a later
        // one is here and waits for the campaign, its stop leads back by these.
        let ends = stopped.is_none() && running.is_some() && base == runs && !row.halted(runs);
        if ends && approved(top, join, row, runs)? && !chose(state, runs) {
            state.tried.remove(&part);
        }
        return Ok(None);
    };
    // The way back leads to what this host ran, so a freeze lets it pass.
    let asked = state.recalls.get(&part);
    let asked = asked.is_some_and(|last| last.to.generation == release.generation);
    let known = stopped.is_some() && state.knows(&part, release.generation);
    if !known && force.holds(&join.kit) {
        return Ok(None);
    }
    // This host can have run an earlier release than the one that stands. It goes back to that one, and takes the next like
    // any other.
    let ran = state.before_of.get(&part).filter(|_| stopped.is_some());
    let ran = ran.filter(|ran| **ran < release.generation && !stood(release.generation) && !asked);
    let object = ran.map(|ran| format!("releases/{ran}"));
    let object = object.and_then(|object| {
        config
            .channel
            .parcel(&join.kit, &object, &top.scratch())
            .ok()?
    });
    let object = object.filter(|(parcel, _)| parcel.withdrawn.is_none());
    let parcel = match object {
        Some((parcel, _)) => parcel,
        None => config
            .channel
            .numbered(&join.kit, &release, &top.scratch())?,
    };
    // Behind a way back that was called off, what runs here comes in again and ran ahead of nothing.
    let running = running.filter(|_| release.generation != runs);
    if let (None, Some((_, digest))) = (stopped, running) {
        if approved(top, join, row, runs)? && !chose(state, runs) {
            state.before.insert(part.clone(), digest);
            state.before_of.insert(part.clone(), runs);
            state.tried.remove(&part);
        } else if !row.halted(runs) {
            let began = state.ran.get(&part).filter(|(of, _)| *of == runs);
            let began = began.map_or_else(|| digest.clone(), |(_, began)| began.clone());
            let tried = state.tried.entry(part.clone()).or_default();
            tried.insert(runs, (digest, began));
        }
    }
    Ok(Some(Wanted { parcel, stopped }))
}

/// What the campaign runs: the generation whose files its directory holds, or the last one that passed where the kit lays
/// none, with its digest. A release that passed can still wait for the campaign.
pub fn what_runs(top: &Top, join: &Join) -> Res<Option<(u64, String)>> {
    Ok(match join.tree {
        Some(_) => {
            let held = lay::record(top, join)?.filter(|held| held.generation > 0);
            held.map(|held| (held.generation, held.digest))
        }
        None => observed(top, &key_of(join))?
            .and_then(|seen| Some((seen.exercised?, seen.exercised_digest?))),
    })
}

/// The number of the release that JOIN runs, or runs a revision of. 0: it runs none.
fn release_of(top: &Top, join: &Join) -> Res<u64> {
    let runs = what_runs(top, join)?.map_or(0, |(generation, _)| generation);
    base_of(top, &key_of(join), runs)
}

/// The way back of JOIN from FROM, which it runs, to RELEASE, or to the one that it ran ahead of that, as the campaign's word BY asks. ROW is the
/// channel's own.
fn recall(
    (top, config, join): (&Top, &Config, &Join),
    row: &Row,
    state: &State,
    (by, release): (&str, Option<u64>),
    from: u64,
) -> Res<Recall> {
    let part = part_of(join);
    let halt = |release: u64| row.halts().find(|stop| stop.of == release);
    let failed = |release: u64| {
        let trial = state.trial(&part, release);
        trial.is_some_and(|trial| trial.verdict == Verdict::Failed)
    };
    let sound = |n: &&u64| **n < from && halt(**n).is_none() && !failed(**n);
    let tried = state.tried.get(&part).into_iter().flat_map(BTreeMap::keys);
    let before = tried.filter(sound).max();
    let before = before.or(state.before_of.get(&part).filter(sound));
    let to = release.or(before.copied()).ok_or_else(|| {
        format!("nothing ran here ahead of release {from}, so name the release to go back to")
    })?;
    if to > from {
        return Err(format!(
            "release {to} is later than release {from}, which runs here"
        ));
    }
    if let Some(stop) = halt(to) {
        return Err(format!(
            "release {to} was stopped at {}: {}",
            stop.at, stop.why
        ));
    }
    let parcel = (config.channel).parcel(&join.kit, &format!("releases/{to}"), &top.scratch())?;
    let (parcel, _) = parcel.ok_or_else(|| format!("the channel has no release {to}"))?;
    let store = top.store(&join.campaign, &join.kit);
    if let Some(gone) = &parcel.withdrawn {
        if kept(&store, &join.kit, &parcel.release.digest).is_none() {
            return Err(format!(
                "release {to} was withdrawn at {}, and this host has no copy: {}",
                gone.at, gone.why
            ));
        }
    }
    let given = row.names().into_iter().map(|(n, _)| n).max();
    // A word that was written anew asks for the way back that is done.
    let last = state.recalls.get(&part);
    let last = last.filter(|last| last.to.generation == to && from == to);
    let of = given.unwrap_or_default().max(from);
    if last.is_none() && to == of {
        return Err(format!(
            "release {to} is the one that runs here, so name the release to go back to"
        ));
    }
    // It goes back all the same, and whoever asked for that hears what it costs.
    let apart = direct::beside(&config.channel, &join.kit, row, to, &top.scratch());
    let apart = apart.map_or(String::new(), |why| format!(". {why}"));
    Ok(Recall {
        why: format!("this campaign alone goes back to release {to}, by {by}{apart}"),
        at: rfc3339(SystemTime::now()),
        from: last.map_or(from, |last| last.from),
        of,
        to: Named::of(&parcel.release),
    })
}

/// The name in `State::led` of a word of the campaign: its join, its file and its line.
fn word_of(part: &str, file: &str, line: &str) -> String {
    format!("{part}\t{file}\t{line}")
}

/// Whether a campaign that runs RUNS has still to go back by LAST. It takes a release behind `of` only once that way back has ended.
fn pending(last: &Recall, runs: u64) -> bool {
    last.to.generation < runs && runs <= last.of
}

/// Ends the way back of JOIN where its word no longer stands and the campaign has still to go. True: the campaign has not, so the way back stays.
fn call_off(top: &Top, join: &Join, state: &mut State, asked: &words::Asked) -> Res<bool> {
    fn put<T>(all: &mut BTreeMap<String, T>, part: &str, was: Option<T>) {
        all.remove(part);
        all.extend(was.map(|was| (part.to_owned(), was)));
    }
    let part = part_of(join);
    let by = state.by.get(&part);
    let by = by.filter(|by| !asked.stands.contains(&by.file)).cloned();
    let (Some(by), Some(last)) = (by, state.recalls.get(&part)) else {
        return Ok(false);
    };
    let (runs, to) = (release_of(top, join)?, last.to.generation);
    if !pending(last, runs) {
        return Ok(true);
    }
    let name: String = by.file.chars().take(200).collect();
    let why = match asked.freed.filter(|_| asked.files.contains(&by.file)) {
        Some(at) => format!("a `KIT-STORE-FREE` of {} ended {name}", rfc3339(at)),
        None => format!("{name} is gone"),
    };
    let why = format!("the way back to release {to} is called off, since {why}");
    state.off.insert(part.clone(), Off { runs, why });
    // Each word that was not done asks anew where it stands.
    put(&mut state.asked, &part, Some(by.asked));
    put(&mut state.left, &part, by.left);
    // A later release can have noted its own trial since.
    if state.ran.get(&part).is_none_or(|(of, _)| *of <= runs) {
        put(&mut state.ran, &part, by.ran);
    }
    let (last, file) = by.last.unzip();
    let last_by = file.flatten().map(|file| By {
        file,
        ..By::default()
    });
    put(&mut state.recalls, &part, last);
    put(&mut state.by, &part, last_by);
    files::save(&top.at("state.json"), state)?;
    call_off(top, join, state, asked)
}

/// Notes that the word (FILE, LINE) of the campaign PART asked for NEXT while it runs RUNS. It takes the place of a word that was not done, and what
/// the state held ahead of that one stays noted.
fn accept(state: &mut State, part: &str, runs: u64, (file, line): (&str, &str), next: Recall) {
    let to = next.to.generation;
    state.led.insert(word_of(part, file, line), to);
    let last = state.recalls.insert(part.to_owned(), next);
    let mut by = match (last, state.by.remove(part)) {
        (Some(last), Some(by)) if pending(&last, runs) => by,
        (last, by) => By {
            file: String::new(),
            last: last.map(|last| (last, by.map(|by| by.file))),
            asked: state.asked.get(part).cloned().unwrap_or_default(),
            left: state.left.get(part).copied(),
            ran: state.ran.get(part).cloned(),
        },
    };
    by.asked.retain(|(of, said, _)| of != file || said != line);
    file.clone_into(&mut by.file);
    state.by.insert(part.to_owned(), by);
}

/// The row of a join that went back by a word of its own, while no later release than those of that time stands. The way back that stands goes
/// on where a new word cannot be done, and the second value says why.
fn recalled(
    top: &Top,
    config: &Config,
    join: &Join,
    row: Option<&Row>,
    state: &mut State,
) -> (Option<Row>, Res<()>) {
    let part = part_of(join);
    let mut was_done = false;
    let asked = words::asks(top, join).and_then(|asked| {
        let Some(asked) = asked else { return Ok(()) };
        was_done = call_off(top, join, state, &asked)?;
        // A word that was done is known by the name of its file and its line for as long as that file is there. One that was written again
        // behind a word that freed it asks anew.
        let done = state.asked.entry(part.clone()).or_default();
        done.retain(|(file, _, _)| asked.files.contains(file));
        let Some(ask) = asked.last else {
            return Ok(());
        };
        done.retain(|(file, line, at)| {
            let freed = asked.freed.zip(parse_rfc3339(at));
            let anew = freed.is_some_and(|(freed, at)| at < freed && freed < ask.at);
            !(anew && *file == ask.file && *line == ask.line)
        });
        if done
            .iter()
            .any(|(file, line, _)| *file == ask.file && *line == ask.line)
        {
            return Ok(());
        }
        let row =
            row.ok_or("the channel's head does not read, or it names no release of this kit")?;
        let runs = release_of(top, join)?;
        let asks = (&*ask.said, ask.release);
        let last = recall((top, config, join), row, state, asks, runs)?;
        accept(state, &part, runs, (&ask.file, &ask.line), last);
        was_done = false;
        state.asked.entry(part.clone()).or_default().insert((
            ask.file,
            ask.line,
            // The time of the file and not that of this host's clock, which can be another one. The text has whole milliseconds.
            rfc3339(ask.at + Duration::from_millis(1)),
        ));
        files::save(&top.at("state.json"), state)
    });
    let last = state.recalls.get(&part).zip(row);
    let last =
        last.filter(|(last, row)| last.to.generation < last.of && row.stands_at() <= last.of);
    let own = last.map(|(last, row)| {
        let mut last = last.clone();
        if was_done {
            last.why += ". That word no longer stands, and this way back was done, so a later release is needed";
        }
        row.recalled(&last)
    });
    (own, asked)
}

/// The way back of a join ends with it.
pub fn left(top: &Top, campaign: &str, kit: &str) -> Res<()> {
    let (mut state, part) = (State::of(top), format!("{campaign}/{kit}"));
    let recall = state.recalls.remove(&part).is_some();
    let asked = state.asked.remove(&part);
    let asked = asked.is_some_and(|asked| !asked.is_empty());
    // Clearing rollback history keeps a rejoin of the same campaign and kit before the next pass from inheriting the previous join's
    // rollback target.
    let history = [
        state.before.remove(&part).is_some(),
        state.before_of.remove(&part).is_some(),
        state.tried.remove(&part).is_some(),
        state.ran.remove(&part).is_some(),
        state.left.remove(&part).is_some(),
        state.by.remove(&part).is_some(),
    ];
    let save = || files::save(&top.at("state.json"), &state);
    if recall || asked {
        return save();
    }
    if history.contains(&true) {
        let _ = save();
    }
    Ok(())
}

/// Takes the campaign of JOIN back to RELEASE by a hand at the host. The next pass does it.
pub fn go_back(top: &Top, join: &Join, release: Option<u64>, why: &str) -> Res<String> {
    if join.campaign == HOST {
        return Err("the store's own program goes back by `stop`, or by the release before it shipped again".into());
    }
    let config = top.config()?;
    let force = Force::of(top, &config);
    let head = force.head?;
    let row = head.as_ref().and_then(|head| head.kits.get(&join.kit));
    let row = row.ok_or("the channel's head names no release of this kit")?;
    let mut state = State::of(top);
    let why: String = why.chars().take(300).collect();
    let by = format!("a hand at {}: {why}", rfc3339(SystemTime::now()));
    let runs = release_of(top, join)?;
    let last = recall((top, &config, join), row, &state, (&by, release), runs)?;
    let said = format!(
        "{} goes back from release {} to release {}",
        part_of(join),
        last.from,
        last.to.generation
    );
    state.recalls.insert(part_of(join), last);
    state.by.remove(&part_of(join));
    files::save(&top.at("state.json"), &state)?;
    Ok(said)
}

/// What a join leaves because it was stopped.
enum Leaves {
    None,
    /// This release.
    One(u64),
    /// The way back is under way.
    Soon,
}

/// The stopped release that JOIN has to leave. BASE is the one that it took last, as the generation TARGET. The campaign can
/// still run an earlier one, RUNS, while BASE waits for it. LEFT is the one that it left last. OFF: TARGET is a way back that was called off.
fn leaves(
    top: &Top,
    join: &Join,
    row: &Row,
    left: Option<u64>,
    (base, target, off): (u64, u64, bool),
    runs: u64,
) -> Res<Leaves> {
    if row.stops_at(base) {
        return Ok(Leaves::One(base));
    }
    if off && runs > base && row.stops_at(runs) {
        return Ok(Leaves::One(runs));
    }
    // A way back that a word of the campaign keeps from its checks comes ahead of each later release, also where that one stands by now.
    let back = !off && leads_back(top, &key_of(join), target);
    if back
        && !ended(observed(top, &key_of(join))?.as_ref(), target)
        && words::holds(top, join, base, false).is_some()
    {
        return Ok(Leaves::Soon);
    }
    // The same for one that has passed its checks and waits for its lay.
    let back = back && runs > base;
    if join.tree.is_none() || !(back || row.stops_at(runs)) {
        return Ok(Leaves::None);
    }
    let seen = observed(top, &key_of(join))?;
    let passed = seen.is_some_and(|seen| seen.exercised == Some(target));
    let refusal = lay::record(top, join)?.and_then(|held| held.refusal);
    let open = passed && refusal.is_none_or(|refusal| refusal.waits && !never(&refusal.why));
    Ok(match runs < base {
        // The way back comes once. Where it failed, the later release is what remains.
        true if left != Some(runs) => Leaves::One(runs),
        false if open => Leaves::Soon,
        _ => Leaves::None,
    })
}

/// `approved` accepts a base release that stood or that the last stop on this host led to.
fn approved(top: &Top, join: &Join, row: &Row, base: u64) -> Res<bool> {
    let key = key_of(join);
    let back: Option<u64> = files::optional(&back_file(top, &key))?;
    let back = back.map(|back| base_of(top, &key, back)).transpose()?;
    let open = row.trial(base).is_some() || row.stops_at(base);
    Ok(row.stood(base) || back == Some(base) && !open)
}

/// `retry` removes the incompatible mark from the target of `join` when that release fits now and this pass would deliver it, as shipped, as a later release
/// than the last one that passed.
fn retry(
    top: &Top,
    config: &Config,
    join: &Join,
    force: &Force,
    newest: &mut Newest,
    state: &State,
    seen: Option<Observation>,
) -> Res<()> {
    let fits =
        |seen: &Observation| seen.incompatible == Some(seen.desired) && seen.misfit.is_none();
    let Some(seen) = seen.filter(fits) else {
        return Ok(());
    };
    let key = key_of(join);
    let base = base_of(top, &key, seen.desired)?;
    let back = files::optional(&back_file(top, &key))? == Some(seen.desired);
    let waits = words::holds(top, join, base, false).is_some();
    if back || waits || behind_built(top, join)?.is_some() {
        return Ok(());
    }
    let last = (seen.exercised.unwrap_or_default(), true);
    let found = wanted(top, config, join, force, newest, &mut state.clone(), last)?;
    let Some(Wanted {
        parcel,
        stopped: None,
    }) = found
    else {
        return Ok(());
    };
    let holds = |(generation, digest): &(u64, String)| {
        generation % STEP == 0 || parcel.holds.contains(digest)
    };
    if parcel.release.generation != base || !in_use(top, join)?.iter().all(holds) {
        return Ok(());
    }
    let release = Release {
        generation: seen.desired,
        more: BTreeMap::new(),
        ..parcel.release
    };
    let store = top.store(&join.campaign, &join.kit);
    deployment::unmark(&store, &key, serde_json::json!(release)).at("the refused release")
}

// A release that leaves out a campaign's own revision would take its repairs away, so it enters only
// where its publisher states that it holds them.
fn take(
    top: &Top,
    config: &Config,
    join: &Join,
    force: &Force,
    newest: &mut Newest,
    state: &mut State,
) -> Res<()> {
    let store = top.store(&join.campaign, &join.kit);
    let target = deployment::delivered(&store, &join.kit).at(&join.kit)?;
    let target = target.unwrap_or_default();
    let seen = observed(top, &key_of(join))?;
    let last = (target.generation, ended(seen.as_ref(), target.generation));
    let found = wanted(top, config, join, force, newest, state, last)?;
    let Some(Wanted { parcel, stopped }) = found else {
        return retry(top, config, join, force, newest, state, seen);
    };
    let part = part_of(join);
    let release = parcel.release.generation;
    // A later release is joined with what the campaign has, so it comes behind the revision that holds what `after` built.
    if let (None, Some(waits)) = (stopped, behind_built(top, join)?) {
        let why = format!("Release {release} comes behind this campaign's own revision with what its `after` built{waits}");
        state.held.insert(part, why);
        return Ok(());
    }
    let tried = state.tried.get(&part).cloned().unwrap_or_default();
    let again = stopped.and_then(|_| tried.get(&release)).cloned();
    let of = state.before_of.get(&part);
    let before = stopped.and_then(|_| match &again {
        Some((tree, _)) => Some(tree),
        None => (state.before.get(&part)).filter(|_| of.is_none_or(|of| *of == release)),
    });
    let used = in_use(top, join)?;
    let runs = used
        .as_ref()
        .map(|(generation, _)| base_of(top, &key_of(join), *generation));
    // Behind a way back that was called off, the release that runs here comes in again as the campaign has it.
    let stays = stopped.is_none() && runs.transpose()? == Some(release);
    let revised = (used.as_ref()).is_some_and(|(generation, _)| stays && generation % STEP != 0);
    let own = used.as_ref().filter(|_| stays).map(|(_, digest)| digest);
    let before = own.or(before).cloned();
    let ran = state.ran.get(&part).filter(|_| before.is_some());
    let ran = ran.filter(|(release, _)| Some(*release) == stopped);
    let ran = ran.map(|(_, began)| began);
    let ran = ran.or_else(|| tried.get(&stopped?).map(|(_, began)| began));
    let ran = ran.and_then(|digest| kept(&store, &join.kit, digest));
    let mut own = None;
    if let Some((generation, digest)) = used {
        let held =
            before.as_ref() == Some(&digest) || stopped.is_none() && parcel.holds.contains(&digest);
        if generation % STEP != 0 && !held {
            // All that the join is judged by. Where one of them changes, the release is judged anew.
            let laid = lay::record(top, join)?.is_some_and(|held| held.digest == digest);
            let by = (&parcel.archive, &digest, &parcel.holds, &join.form, laid);
            let look = serde_json::to_string(&by).at("the last judgement")?;
            if let Some((last, why)) = state.judged.get(&part) {
                if *last == look {
                    state.held.insert(part, why.clone());
                    return Ok(());
                }
            }
            own = Some((generation, digest, look));
        }
    }
    let arrived = |parcel: &Parcel| arrived(top, config, join, parcel);
    let late = |miss: Miss, release: u64| {
        format!("release {release} did not arrive: {}", String::from(miss))
    };
    if let Some(gone) = &parcel.withdrawn {
        if kept(&store, &join.kit, &parcel.release.digest).is_none() {
            let why = format!(
                "Release {release} was withdrawn at {}: {}. This host does not have it, so it waits for a later one",
                gone.at, gone.why
            );
            state.held.insert(part, why);
            return Ok(());
        }
    }
    if let Some(why) = state.broken(join, release).cloned() {
        state.held.insert(part, why);
        return Ok(());
    }
    let sent = match arrived(&parcel) {
        Err(Miss::Release(why)) => {
            let why = format!(
                "Release {release} is broken: {why}. Every host gets the same bytes, so this one keeps what it has"
            );
            let last = (release, rfc3339(SystemTime::now()), why.clone());
            state.broken.insert(part.clone(), last);
            state.held.insert(part, why);
            return Ok(());
        }
        sent => sent.map_err(|miss| late(miss, release))?,
    };
    state.broken.remove(&part);
    // The join changes this tree in its place.
    let brought = lay::whole(&sent)?;
    let before = before.filter(|digest| *digest != parcel.release.digest);
    let mut joined = before.is_some();
    let tree = match before {
        None => sent.clone(),
        // The stopped release can hold changes of the campaign that the release ahead of it lacks, so this
        // host goes back to the very tree that it ran.
        Some(digest) => {
            let tree = top.scratch().join("before");
            copy(&store.join("releases").join(&digest), &tree)?;
            if bundle::digest(&tree).at(tree.display())? != digest {
                return Err("the tree that ran here has changed".into());
            }
            tree
        }
    };
    let mut description = parcel.release.clone();
    if let Some((generation, digest, look)) = own {
        let merged = match stopped {
            None => carried(top, join, &parcel, &tree, &digest)?,
            // What the campaign changed since the release that it runs stays. A later one can have been stopped while it waited.
            Some(stopped) => {
                let of = base_of(top, &key_of(join), generation)?;
                let began = tried.get(&of).map(|(_, began)| began);
                let ran = match of == stopped {
                    true => ran,
                    false => began.and_then(|digest| kept(&store, &join.kit, digest)),
                };
                let base = match ran {
                    Some(tree) => tree,
                    None => {
                        let object = format!("releases/{of}");
                        let of = config.channel.parcel(&join.kit, &object, &top.scratch())?;
                        let (of, _) = of.ok_or("the channel lacks the stopped release")?;
                        arrived(&of).map_err(|miss| late(miss, of.release.generation))?
                    }
                };
                let now = whole(&store, &join.kit, &digest)?;
                let merged = lay::carry(top, join, &tree, &now, &[base])?;
                merged.map_err(|both| format!("and both changed {}", lay::list(&both)))
            }
        };
        joined |= merged == Ok(true);
        if let Err(why) = merged {
            let short = &digest[..digest.len().min(12)];
            let mut why = format!(
                "Release {release} waits: it does not state that it holds this campaign's own \
                 revision {short}, {why}"
            );
            if join.diff.is_some() {
                let from = Side {
                    generation: told(top, &key_of(join), generation),
                    digest: &digest,
                    tree: &whole(&store, &join.kit, &digest)?,
                };
                let to = Side {
                    generation: release * STEP,
                    digest: &description.digest,
                    tree: &tree,
                };
                match diff::write(top, join, &from, &to) {
                    Ok(file) => why += &format!(". What it changes stands in {file}"),
                    Err(fault) => {
                        state.held.insert(part, why);
                        return Err(format!("the patch of release {release}: {fault}"));
                    }
                }
            }
            state.judged.insert(part.clone(), (look, why.clone()));
            state.held.insert(part, why);
            return Ok(());
        }
    }
    if joined {
        // The joined tree is the campaign's own revision of the new release.
        description.digest = bundle::digest(&tree).at(tree.display())?;
    }
    // A revision that has the very tree of its release stays one.
    let own = revised || description.digest != parcel.release.digest;
    let last = last_number(top, &key_of(join), target.generation)?;
    description.generation = next_number(release, last, own);
    note_base(top, &key_of(join), description.generation, release)?;
    if joined || stopped.is_some() || description.generation % STEP != 0 {
        let used = in_use(top, join)?.map(|(_, digest)| digest);
        lay::note(
            top,
            join,
            used.as_deref(),
            &brought,
            &tree,
            &description.digest,
        )?;
    }
    if stopped.is_some() {
        // A store takes no release with fewer checks. The verifier passes one that has no test here now.
        description.checks.extend(target.checks);
        files::save(&back_file(top, &key_of(join)), &description.generation)?;
    }
    state.judged.remove(&part);
    if let Some(why) = &parcel.urgent {
        let has = match in_use(top, join)? {
            Some((generation, _)) => base_of(top, &key_of(join), generation)?,
            None => 0,
        };
        let known = state.urgent.entry(part.clone()).or_default();
        known.retain(|release, _| *release >= has);
        known.insert(release, why.clone());
        files::save(&top.at("state.json"), state)?;
    }
    if let Some(from) = stopped {
        let way = (from, description.generation);
        state.left.insert(part.clone(), way);
        // Its trial goes on from the tree that it began with.
        let began = again.map(|(_, began)| (release, began));
        state.ran.extend(began.map(|began| (part.clone(), began)));
        files::save(&top.at("state.json"), state)?;
    } else if !stays && (state.before.contains_key(&part) || state.tried.contains_key(&part)) {
        let mut ran = (release, description.digest.clone());
        if let (Some((last, began)), Some((generation, digest))) =
            (state.ran.get(&part), in_use(top, join)?)
        {
            // A continuing trial keeps its original baseline even when the release number changes.
            let base = base_of(top, &key_of(join), generation)?;
            let same = digest == ran.1 && state.before.get(&part) != Some(&digest);
            if same && [base, release].contains(last) {
                ran.1.clone_from(began);
            }
        }
        state.ran.insert(part, ran);
        // Saving here preserves `before` and `ran` if the pass is killed during the checks.
        files::save(&top.at("state.json"), state)?;
    }
    let told = enter(top, join, &tree, &description);
    state.entered |= told.is_ok();
    if stopped.is_some() && told.is_ok() {
        // The number in `back` is that of another way back now.
        state.off.remove(&part_of(join));
    }
    files::remove(&tree)?;
    told
}

// Completes the record of a revision that an earlier build laid. `revise` notes the number of each revision in `spared`
// ahead of its entry, so a later number is that of a release joined to the campaign's changes. A release can also be the
// very revision that it names. Of any other the origin is unknown, and the cleanup can have taken the release's tree.
fn complete(top: &Top, config: &Config, join: &Join) -> Res<()> {
    let held = lay::record(top, join)?;
    let Some(held) = held.filter(lay::Record::earlier) else {
        return Ok(());
    };
    let store = top.store(&join.campaign, &join.kit);
    let object = format!("releases/{}", held.generation / STEP);
    let sent = config.channel.parcel(&join.kit, &object, &top.scratch())?;
    let (sent, _) = sent.ok_or_else(|| format!("{}: the channel lacks {object}", join.kit))?;
    let joined = last_revised(top, join)?.is_some_and(|last| last < held.generation)
        || sent.holds.contains(&sent.release.digest);
    let release = arrived(top, config, join, &sent)?;
    let tree = whole(&store, &join.kit, &held.digest)?;
    lay::complete(top, join, &release, joined, &tree)?;
    files::remove(&release)
}

/// The tree of PARCEL below the scratch place. A copy of it that this host has comes ahead of the channel, which can have
/// that release no more.
pub fn arrived(top: &Top, config: &Config, join: &Join, parcel: &Parcel) -> Result<PathBuf, Miss> {
    let store = top.store(&join.campaign, &join.kit);
    let Some(tree) = kept(&store, &join.kit, &parcel.release.digest) else {
        return config.channel.unpack(parcel, &top.scratch());
    };
    let own = top.scratch().join("arrived");
    let own = own.join(parcel.release.generation.to_string());
    files::remove(&own)?;
    copy(&tree, &own)?;
    Ok(own)
}

fn kept(store: &Path, kit: &str, digest: &str) -> Option<PathBuf> {
    let places = [store.join("releases"), store.join("registry").join(kit)];
    let mut trees = places.into_iter().map(|place| place.join(digest));
    trees.find(|tree| bundle::digest(tree).is_ok_and(|now| now == digest))
}

// A changed byte in a tree would count as a change of the campaign.
fn whole(store: &Path, kit: &str, digest: &str) -> Res<PathBuf> {
    let short = &digest[..digest.len().min(12)];
    kept(store, kit, digest)
        .ok_or_else(|| format!("{kit}: no copy of the tree {short} here is as it was"))
}

// Brings the campaign's own revision DIGEST forward into TREE, or says why it cannot.
fn carried(
    top: &Top,
    join: &Join,
    parcel: &Parcel,
    tree: &Path,
    digest: &str,
) -> Res<Result<bool, String>> {
    let store = top.store(&join.campaign, &join.kit);
    let before = parcel.holds.iter();
    let before = before.filter_map(|held| kept(&store, &join.kit, held));
    let before: Vec<_> = before.collect();
    if before.is_empty() && !parcel.holds.is_empty() {
        return Ok(Err(
            "and the revision that it names stands here no more".into()
        ));
    }
    // The record of the lay says what the campaign changed in the release.
    let laid = lay::record(top, join)?.is_some_and(|held| held.digest == digest);
    if before.is_empty() && !laid {
        return Ok(Err("which stands in no directory of the campaign".into()));
    }
    let now = whole(&store, &join.kit, digest)?;
    let joined = lay::carry(top, join, tree, &now, &before)?;
    Ok(joined.map_err(|both| format!("and both changed {}", lay::list(&both))))
}

fn enter(top: &Top, join: &Join, tree: &Path, description: &Release) -> Res<()> {
    // The runtime takes no description with a field that it does not know.
    let description = &Release {
        more: BTreeMap::new(),
        ..description.clone()
    };
    let file = top.scratch().join(format!("{}.json", join.kit));
    files::save(&file, description)?;
    let store = top.store(&join.campaign, &join.kit);
    let told = deployment::distribute(&store, tree, &file).at("store")?;
    for (key, result) in told {
        // A release that does not fit the campaign is that campaign's state and no fault here.
        if let Err(error) = result {
            if error.to_string() != "incompatible release" {
                return Err(format!("{}: {error}", key.campaign));
            }
        }
    }
    Ok(())
}

/// Makes TREE the campaign's own revision of the release it runs. Without TREE the revision is that
/// release with the files that the campaign has changed in its directory. It passes the same checks
/// as a release, and the campaign stays on the last good one where it fails them.
pub fn revise(top: &Top, join: &Join, tree: Option<&Path>) -> Res<String> {
    revise_with(top, join, tree, None)
}

/// ALONE: the revision takes these changed files and leaves each other one as changed.
fn revise_with(
    top: &Top,
    join: &Join,
    tree: Option<&Path>,
    alone: Option<&BTreeSet<String>>,
) -> Res<String> {
    complete(top, &top.config()?, join)?;
    let key = key_of(join);
    let store = top.store(&join.campaign, &join.kit);
    let seen = observed(top, &key)?.ok_or("no release has arrived to revise")?;
    let mut base = deployment::pin(&store, &key).at("the release in use")?;
    // Two releases can share one tree, so the digest alone does not tell which of them the directory holds.
    if let Some((generation, digest)) = in_use(top, join)?.filter(|(n, _)| *n != base.generation) {
        base = PinnedRelease {
            tree: whole(&store, &join.kit, &digest)?,
            generation,
            digest,
        };
    }
    let held = lay::record(top, join)?.unwrap_or_default();
    // A tree in use whose files are not laid has files that the directory lacks.
    let copied = tree.is_none() && held.digest == base.digest;
    let made = top.scratch().join("revision");
    files::remove(&made)?;
    let tree = match tree {
        Some(tree) => {
            // A revision goes to the channel, and this tree can hold what the campaign closed.
            lay::open_alone(join, &held, tree)?;
            tree
        }
        None => {
            copy(&base.tree, &made)?;
            let changed = lay::changed(top, join, &made, false, alone)?;
            if changed.is_empty() {
                return Err("the campaign has changed no file of the release".into());
            }
            let gone = lay::gone(top, join)?.into_iter();
            for path in gone.filter(|path| alone.is_none_or(|alone| alone.contains(path))) {
                files::remove(&made.join(path))?;
            }
            &made
        }
    };
    let digest = bundle::digest(tree).at(tree.display())?;
    if digest == base.digest {
        return Ok(format!(
            "{} holds exactly this tree already",
            named(told(top, &key, base.generation))
        ));
    }
    let last = deployment::delivered(&store, &join.kit).at("store")?;
    let last = last.unwrap_or_default();
    if last.digest == digest {
        return Ok(format!(
            "{} holds this tree and has not passed",
            named(told(top, &key, last.generation))
        ));
    }
    let given = last.generation.max(seen.desired).max(base.generation);
    let generation = last_number(top, &key, given)? + 1;
    if generation % STEP == 0 {
        return Err("this release has had 999 revisions".into());
    }
    let mut checks = seen.exercised_checks;
    checks.extend(last.checks);
    checks.extend(join.checks.keys().cloned());
    let tests = base.tree.join(".kit/checks");
    let tested = |name: &String| join.checks.contains_key(name) || tests.join(name).is_file();
    let spared: BTreeSet<_> = checks.iter().filter(|name| !tested(name)).collect();
    let place = top.checks(&join.campaign, &join.kit).join("spared");
    let mut revisions = revisions(top, join);
    files::save(&place, &(generation, spared))?;
    revisions.retain(|revision, _| *revision > held.generation);
    // A call that ended ahead of its entry can have noted this number for another tree.
    revisions.insert(generation, copied);
    files::save(&revisions_file(top, join), &revisions)?;
    let release = base_of(top, &key, base.generation)?;
    note_base(top, &key, generation, release)?;
    let description = Release {
        kit: join.kit.clone(),
        contract: join.contract.clone(),
        generation,
        digest,
        ready_at: rfc3339(SystemTime::now()),
        checks,
        more: BTreeMap::new(),
    };
    lay::revised(top, join, &base, tree, &description.digest)?;
    enter(top, join, tree, &description)?;
    files::remove(&made)?;
    let generation = told(top, &key, generation);
    Ok(format!("{} takes its checks now", named(generation)))
}

// The copy is the caller's to change, so its files and directories are writable again.
pub fn copy(from: &Path, to: &Path) -> Res<()> {
    use std::os::unix::fs::PermissionsExt;
    files::directory(to)?;
    for entry in fs::read_dir(from).at(from.display())? {
        let entry = entry.at(from.display())?;
        let target = to.join(entry.file_name());
        if entry.file_type().at("tree")?.is_dir() {
            copy(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target).at(target.display())?;
            let mode = entry.metadata().at("tree")?.permissions().mode();
            // The digest of a tree counts each of the three bits.
            let mode = if mode & 0o111 != 0 { 0o755 } else { 0o644 };
            fs::set_permissions(&target, fs::Permissions::from_mode(mode)).at(target.display())?;
        }
    }
    Ok(())
}

// The publisher finds each revision in the channel, so a campaign's repair reaches the kit.
fn send(top: &Top, config: &Config, join: &Join, state: &mut State) -> Res<()> {
    let Some(seen) = observed(top, &key_of(join))? else {
        return Ok(());
    };
    let (Some(generation), Some(digest)) = (seen.exercised, seen.exercised_digest) else {
        return Ok(());
    };
    let part = part_of(join);
    if generation % STEP == 0 || state.sent.get(&part) == Some(&digest) {
        return Ok(());
    }
    let store = top.store(&join.campaign, &join.kit);
    let tree = whole(&store, &join.kit, &digest)?;
    let name = format!("{}.{}", join.campaign, join.kit);
    config
        .channel
        .send_revision(&config.host, &name, &digest, &tree, &top.scratch())?;
    state.sent.insert(part, digest);
    Ok(())
}

/// The program of the store in the tree of a release of itself.
fn program_in(tree: &Path) -> PathBuf {
    tree.join(format!("bin/kit-store-{}", std::env::consts::ARCH))
}

fn digest_of(program: &Path) -> Option<String> {
    let to = fs::read_link(program).ok()?;
    let mut parts = to.components().rev();
    (parts.nth(2)?.as_os_str().to_str())
        .filter(|d| d.len() == 64)
        .map(str::to_owned)
}

/// `earlier` returns true when `setup` installed the store program and the program in release `digest` reports a lower
/// version than the installed program.
pub fn earlier(top: &Top, digest: &str) -> bool {
    let tree = top.store(HOST, SELF).join("releases").join(digest);
    digest_of(&top.program()).is_none() && version(&program_in(&tree)) < version(&top.program())
}

// The program that runs this pass goes on to its end. The next pass runs the new one, and
// `previous` stands ready for the unit that starts where that pass fails.
fn renew(top: &Top, config: &Config, state: &mut State, bar: Bar) -> Res<()> {
    let key = Subscription {
        campaign: HOST.into(),
        kit: SELF.into(),
    };
    let Some(seen) = observed(top, &key)? else {
        return Ok(());
    };
    let Some(digest) = seen.exercised_digest else {
        return Ok(());
    };
    let current = digest_of(&top.program());
    let generation = seen.exercised.unwrap_or_default();
    if current.as_ref() == Some(&digest)
        || !goes(top, &key, bar, None, generation)
        || earlier(top, &digest)
    {
        return Ok(());
    }
    if let Some((at, times)) = state.failed.get(&digest) {
        let wait = PROGRAM_RETRY * 2u32.pow(times.saturating_sub(1).min(5));
        if !older(at, wait) {
            return Err(format!(
                "release {} of the store failed its first pass here at {at}; the previous program runs, \
                 and the next try comes {} min behind that",
                base_of(top, &key, generation)?,
                wait.as_secs() / 60
            ));
        }
    }
    let tree = deployment::pin(&top.store(HOST, SELF), &key)
        .at("own release")?
        .tree;
    let program = program_in(&tree);
    if !program.is_file() {
        return Err(format!("{}: absent", program.display()));
    }
    let now = fs::read_link(top.program()).at("program")?;
    if config.units && !units::renews(&program) {
        units::renew(top, false)?;
    }
    files::link(&now, &top.previous())?;
    (state.proven, state.changing) = (None, true);
    files::save(&top.at("state.json"), state)?;
    files::link(&program, &top.program())
}

/// The unit behind a failed pass calls this from the previous program. It repairs a program whose
/// bytes have changed. A program that has never finished a pass is replaced by the
/// one before it, and tried again after a wait. Any other failure is no fault of the program.
pub fn back(top: &Top) -> Res<String> {
    let _turn = top.turn()?;
    let mut state = State::of(top);
    let Some(digest) = digest_of(&top.program()) else {
        return Ok("the program that setup laid runs; nothing stands behind it".into());
    };
    let key = Subscription {
        campaign: HOST.into(),
        kit: SELF.into(),
    };
    let repaired = deployment::repair(&top.store(HOST, SELF), &key);
    if matches!(repaired, Ok(true)) {
        return Ok("the program's bytes had changed; it stands as released again".into());
    }
    if repaired.is_ok() && state.changing {
        state.changing = false;
        files::save(&top.at("state.json"), &state)?;
        return Ok("the pass that laid a new program failed; the new one has its try".into());
    }
    if repaired.is_ok() && state.proven.as_ref() == Some(&digest) {
        return Ok("the program did not cause this failure; it stays".into());
    }
    let previous = fs::read_link(top.previous()).at("previous")?;
    let times = state.failed.get(&digest).map_or(0, |(_, times)| *times);
    state.failed.insert(
        digest,
        (rfc3339(SystemTime::now()), times.saturating_add(1)),
    );
    let why = "a new program of the store failed its first pass; the previous one runs again";
    state.note("own program", Err(why.into()));
    files::save(&top.at("state.json"), &state)?;
    files::link(&previous, &top.program())?;
    Ok(why.into())
}

/// `undo` attempts recovery for every join and returns all failures together.
pub fn undo(top: &Top) -> Res<()> {
    let _turn = top.turn()?;
    let (joins, _) = top.joins()?;
    let joins = joins.iter().flat_map(|laid| &laid.join);
    let stuck: Vec<_> = joins
        .filter_map(|join| lay::take_back_cut(top, join).err())
        .collect();
    match stuck.is_empty() {
        true => Ok(()),
        false => Err(stuck.join("; ")),
    }
}

type Seen = Vec<(Subscription, std::io::Result<Observation>)>;

fn all_seen(top: &Top, key: &Subscription) -> Res<Seen> {
    deployment::status(&top.store(&key.campaign, &key.kit)).at("store")
}

fn of_key(all: Seen, key: &Subscription) -> Res<Option<Observation>> {
    match all.into_iter().find(|(k, _)| k == key) {
        Some((_, Ok(seen))) => Ok(Some(seen)),
        Some((_, Err(error))) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(error.to_string())
        }
        _ => Ok(None),
    }
}

/// What the records say of KEY. A subscription that is not listed counts as none here.
pub fn listed(top: &Top, key: &Subscription) -> Res<Option<Observation>> {
    all_seen(top, key).and_then(|all| of_key(all, key))
}

/// `observed` returns the observation for `key`, or `None` if the subscription is absent. If listing `key.campaign` yields `NotFound`,
/// `observed` retries the store scan once. It propagates other errors listing `key.campaign`.
pub fn observed(top: &Top, key: &Subscription) -> Res<Option<Observation>> {
    let absent = |error: &std::io::Error| error.kind() == std::io::ErrorKind::NotFound;
    let unlisted = |all: &Seen| {
        let mut all = all.iter();
        let own = all.find(|(k, _)| k.campaign == key.campaign && k.kit.is_empty());
        let error = own.and_then(|(_, seen)| seen.as_ref().err())?;
        Some((absent(error), error.to_string()))
    };
    let mut all = all_seen(top, key)?;
    if unlisted(&all).is_some_and(|(absent, _)| absent) {
        all = all_seen(top, key)?;
    }
    match unlisted(&all) {
        Some((false, why)) => Err(format!("subscriptions/{}: {why}", key.campaign)),
        _ => of_key(all, key),
    }
}

pub fn older(at: &str, than: Duration) -> bool {
    let since = parse_rfc3339(at).and_then(|at| at.elapsed().ok());
    since.is_none_or(|since| since >= than)
}

// Brings one campaign to its target. What `after` built behind the lay has its checks in the same pass, so no later release is
// joined with the programs of before. They run once: a revision that does not end here waits for the next pass.
fn advance(
    top: &Top,
    config: &Config,
    join: &Join,
    read: bool,
    bar: Bar,
    state: &State,
) -> Res<()> {
    if bring(top, config, join, read, bar, state)? {
        bring(top, config, join, false, bar, state)?;
    }
    Ok(())
}

// One step to the target, with the campaign's links to the release that passed. True: a revision with what `after` built waits for
// its checks.
fn bring(
    top: &Top,
    config: &Config,
    join: &Join,
    read: bool,
    bar: Bar,
    state: &State,
) -> Res<bool> {
    let key = &key_of(join);
    let Some(seen) = observed(top, key)? else {
        return Ok(false);
    };
    let store = top.store(&key.campaign, &key.kit);
    let fell = deployment::last_start(&store, key)
        .is_ok_and(|last| last.is_some_and(|start| start.fallback.is_some()));
    let damaged = if seen.exercised.is_some() && (read || fell) {
        deployment::repair(&store, key)
            .at("the release in use")
            .err()
    } else {
        None
    };
    let current = seen.exercised == Some(seen.desired);
    // A newest release that does not fit is never taken. An exercise that a kill cut is still repeated
    // under it, behind the waits of its own tries.
    let cut =
        (seen.active).filter(|active| seen.misfit.is_some() && Some(*active) != seen.exercised);
    let due = !current && (seen.misfit.is_none() || cut.is_some());
    // The word of the campaign comes ahead of the checks too, which can take their time and its host's.
    let base = base_of(top, key, seen.desired)?;
    let back = leads_back(top, key, seen.desired);
    let word = words::holds(top, join, base, back).filter(|_| due);
    if due && word.is_none() {
        let verifier = top.verifier(&key.campaign, &key.kit);
        let from = in_use(top, join)?.map(|(generation, _)| generation);
        let runs = from.map(|from| base_of(top, key, from)).transpose()?;
        let held = |to| {
            let release = base_of(top, key, to).ok();
            let barred = bar.kit || bar.harm.is_some_and(|n| release.is_none_or(|to| to == n));
            let known = |to| runs == Some(to) || state.knows(&part_of(join), to);
            leads_back(top, key, to) && barred && !release.is_some_and(known)
        };
        let may = |to| goes(top, key, bar, from, to) && !held(to) && !waits(join, &seen, to);
        // Only a changed, non-interrupted failure record supersedes the `reconcile` error.
        let limit = join
            .check_seconds
            .map_or(deployment::PROBE, Duration::from_secs);
        let word = (&*join.since, limit);
        if let Err(error) = deployment::reconcile(&store, &verifier, key, word, may) {
            let now = observed(top, key)?.and_then(|now| now.failure);
            if now == seen.failure || now.is_none_or(|failure| failure.interrupted) {
                return Err(error.to_string());
            }
        }
    }
    if let Some(why) = damaged {
        return Err(why);
    }
    let Some(seen) = observed(top, key)? else {
        return Ok(false);
    };
    // What passed ahead of the word and is not laid yet, such as the way back, goes on by its own rules.
    let laid = lay::record(top, join)?.map_or(0, |held| held.generation);
    let word = word.filter(|_| join.tree.is_some() && laid == seen.exercised.unwrap_or_default());
    if let Some(why) = &word {
        lay::take_back_cut(top, join)?;
        lay::refuse(top, join, seen.desired, &Lay::Waits(why.clone()), None)?;
        if let Some(tree) = deployment::awaited(&store, key) {
            lay::ends(top, join, seen.desired, &tree)?;
        }
    }
    let Some(digest) = &seen.exercised_digest else {
        return Ok(false);
    };
    let tree = store.join("releases").join(digest);
    if word.is_none() {
        furnish(top, config, join, &seen, &tree, read, bar)?;
    }
    // A refused lay waits for the publisher, and a revision made then would hold half of it.
    let whole = lay::record(top, join)?.is_some_and(|held| held.refusal.is_none());
    let waits = whole && take_in(top, join)?;
    let rests = read && whole && !waits;
    if let Some(minutes) = join.revise_after_minutes.filter(|_| rests) {
        if lay::rested(top, join, Duration::from_secs(minutes * 60))? {
            revise(top, join, None)?;
        }
    }
    for link in &join.links {
        // A failed look is made once more, since `files::link` replaces what stands there.
        let look = || link.symlink_metadata();
        match look().or_else(|_| look()) {
            Ok(seen) if !seen.is_symlink() => {
                return Err(format!("{}: expected a link", link.display()))
            }
            Ok(_) if fs::read_link(link).at(link.display())? == tree => {}
            Err(why) if why.kind() != ErrorKind::NotFound => {
                return Err(format!("{}: {why}", link.display()))
            }
            _ => files::link(&tree, link)?,
        }
    }
    Ok(waits)
}

/// Why a later release comes behind the revision with what `after` built. A stop of the release that lies here, a failed lay and the
/// time `BUILT` each end that, so no fault of a revision holds a release for good.
fn behind_built(top: &Top, join: &Join) -> Res<Option<String>> {
    let key = key_of(join);
    let held = lay::record(top, join)?.unwrap_or_default();
    if lay::built(join, &held).is_none() || is_stopped(top, &key, held.generation) {
        return Ok(None);
    }
    let Some(refusal) = &held.refusal else {
        return Ok((!older(&held.built_at, BUILT)).then(String::new));
    };
    let same = base_of(top, &key, refusal.generation)? == base_of(top, &key, held.generation)?;
    Ok((refusal.waits && same).then(|| format!(", and that one waits: {}", refusal.why)))
}

/// Makes what `after` built behind the last lay a revision, and says whether one waits for its checks. The files are read as they
/// stand, and any other change of the campaign goes on resting.
fn take_in(top: &Top, join: &Join) -> Res<bool> {
    let key = key_of(join);
    let held = lay::record(top, join)?.unwrap_or_default();
    let Some(built) = lay::built(join, &held) else {
        return Ok(false);
    };
    lay::look(top, join)?;
    let changed = lay::record(top, join)?.unwrap_or_default().changed;
    let differs = built.iter().any(|path| changed.contains_key(path));
    // Nothing is entered over the way back from a stopped release, and a file that changes in each pass ends with the hour.
    let goes = differs && !is_stopped(top, &key, held.generation) && !older(&held.built_at, BUILT);
    if goes {
        revise_with(top, join, None, Some(built))?;
    }
    let seen = observed(top, &key)?.filter(|_| goes);
    let waits = seen.is_some_and(|seen| {
        let failed = seen
            .failure
            .filter(|failure| failure.generation == seen.desired);
        // A revision that ended so many passes gives way to a later release, like one that failed.
        let failed = failed.is_some_and(|failure| {
            !failure.interrupted || failure.cuts() >= deployment::INTERRUPTED_TRIES
        });
        seen.exercised != Some(seen.desired) && !failed
    });
    if !waits {
        lay::taken_in(top, join)?;
    }
    Ok(waits)
}

// One store whose record does not read keeps its own trees and stops no other store's cleanup.
fn tidy(top: &Top, config: &Config, joins: &[Laid], state: &mut State) -> Res<()> {
    let keep = config.keep();
    let mut faults = Vec::new();
    state.kept.clear();
    for join in joins.iter().flat_map(|laid| &laid.join) {
        let laid = match lay::record(top, join) {
            Ok(laid) => laid,
            Err(why) => {
                faults.push(format!("it removes nothing of {}: {why}", part_of(join)));
                continue;
            }
        };
        let mut own = BTreeMap::new();
        let mut add = |digest: Option<String>, why: &str| {
            digest.map(|digest| own.entry(digest).or_insert_with(|| why.to_owned()).len())
        };
        let part = part_of(join);
        // Where this does not read, the cleanup removes nothing either.
        let used = in_use(top, join).ok().flatten();
        add(used.map(|(_, digest)| digest), "it is in use");
        add(
            laid.map(|held| held.digest),
            "the campaign's directory holds it",
        );
        let own_program =
            |link: PathBuf| digest_of(&link).filter(|_| part == format!("{HOST}/{SELF}"));
        add(own_program(top.program()), "the store runs from it");
        for (release, (tree, began)) in state.tried.get(&part).into_iter().flatten() {
            let why = format!("release {release} ran here on trial, and a stop of a later one can lead back to it");
            add(Some(tree.clone()), &why);
            add(Some(began.clone()), &why);
        }
        add(
            (state.installed.get(&part)).map(|own| own.digest.clone()),
            "it is installed and waits for its activation",
        );
        add(
            state.before.get(&part).cloned(),
            "it is what ran here ahead of the last trials",
        );
        add(
            state.ran.get(&part).map(|(_, digest)| digest.clone()),
            "the last trial began with it",
        );
        let ran = state.by.get(&part).and_then(|by| by.ran.as_ref());
        add(
            ran.map(|(_, digest)| digest.clone()),
            "the trial that goes on where a way back is called off began with it",
        );
        add(
            own_program(top.previous()),
            "the store goes back to it where its program fails",
        );
        let store = top.store(&join.campaign, &join.kit);
        // The store cannot see each job that a link started, so none of these trees goes ahead of its time.
        // The same holds for a join that was left with links and stands again without them, for the
        // configured time behind that leave.
        let most = if join.links.is_empty() && !crate::host::linked(&store, keep.after) {
            keep.most
        } else {
            usize::MAX
        };
        match deployment::clean(&store, &own, Keep { most, ..keep }) {
            Ok(cleaned) => {
                state.removed.extend(cleaned.removed);
                let kept = cleaned.needed.into_iter().chain(cleaned.kept);
                let kept = kept.map(|(tree, why)| (format!("{part} {tree}"), why));
                state.kept.extend(kept);
            }
            Err(error) => faults.push(format!("it stopped ahead of the next removal: {error}")),
        }
    }
    let kept = top.lost().and_then(|lost| {
        faults.extend(lost);
        retired(top, keep)
    });
    match kept {
        Ok(left) => {
            state.kept.extend(left.kept);
            let unseen = left.unseen.into_iter();
            let unseen = unseen.map(|(part, why)| (format!("{part} all"), why));
            state.kept.extend(unseen);
            faults.extend(left.faults);
        }
        Err(why) => faults.push(why),
    }
    let extra = state.removed.len().saturating_sub(20);
    state.removed.drain(..extra);
    if faults.is_empty() {
        Ok(())
    } else {
        Err(faults.join("; "))
    }
}

/// `State::harms` behind this pass. A harm counts from the first pass in which each kit that it names is back at the release that its word led
/// to, or at an earlier one, as another word can lead there. It stays noted for as long as the campaign does not write the file again.
fn harms(top: &Top, joins: &[Laid], state: &State) -> Res<BTreeMap<String, (String, String)>> {
    let joins: Vec<_> = joins.iter().flat_map(|laid| &laid.join).collect();
    let campaigns: BTreeSet<_> = joins.iter().map(|join| &*join.campaign).collect();
    let back = |campaign: &str, file: &str, (kit, line): &(String, String)| -> Res<bool> {
        let mut joins = joins.iter();
        let join =
            joins.find(|join| join.campaign == campaign && join.kit.eq_ignore_ascii_case(kit));
        let Some(join) = join else { return Ok(false) };
        let line = line.replacen(kit, &join.kit, 1);
        let asked = state.asked.get(&part_of(join)).into_iter().flatten();
        let asked = asked
            .into_iter()
            .any(|(of, done, _)| of == file && *done == line);
        let Some(last) = state.recalls.get(&part_of(join)).filter(|_| asked) else {
            return Ok(false);
        };
        let runs = what_runs(top, join)?.map_or(0, |(generation, _)| generation);
        let runs = base_of(top, &key_of(join), runs)?;
        let led = state.led.get(&word_of(&part_of(join), file, &line));
        // An earlier build did not note where a word led, and there the last way back counts for each of them.
        Ok(led.map_or(runs == last.to.generation, |led| runs <= *led))
    };
    let mut all = BTreeMap::new();
    for campaign in campaigns.into_iter().filter(|campaign| *campaign != HOST) {
        for harm in words::harms(top, campaign)? {
            let name = format!("{campaign}/{}", harm.file);
            let last = state.harms.get(&name).filter(|(at, _)| *at == harm.at);
            let mut lines = harm.back.iter();
            let done = last.is_some()
                || !harm.back.is_empty()
                    && lines.try_fold(true, |done, line| {
                        Ok::<_, String>(done && back(campaign, &harm.file, line)?)
                    })?;
            if done {
                let since =
                    last.map_or_else(|| rfc3339(SystemTime::now()), |(_, since)| since.clone());
                all.insert(name, (harm.at, since));
            }
        }
    }
    Ok(all)
}

pub fn pass(top: &Top) -> Res<()> {
    one(top, false)
}

/// `pass_anew` resends the host report and campaign revisions even when they are unchanged.
pub fn pass_anew(top: &Top) -> Res<()> {
    one(top, true)
}

fn one(top: &Top, anew: bool) -> Res<()> {
    let _turn = top.turn()?;
    let mut config = top.config()?;
    let mut state = State::of(top);
    if anew {
        state.reported = None;
        state.sent.clear();
    }
    state.holds_since = rfc3339(words::since(top));
    if !state.at.is_empty() {
        state.faults.remove("last state");
    }
    state.changing = false;
    let me = running(top).then(|| digest_of(&top.program())).flatten();
    top.sweep()?;
    let (mut joins, unread) = top.joins()?;
    // A record that does not read can be the only join of its campaign.
    let campaigns = joins
        .iter()
        .filter_map(|laid| Some(&*laid.join.as_ref()?.campaign));
    state.holds_seen = words::seen(top, campaigns, unread.is_empty());
    state.note(
        "joins",
        if unread.is_empty() {
            Ok(())
        } else {
            Err(unread.join("; "))
        },
    );
    let parts: BTreeSet<_> = joins.iter().flat_map(|l| &l.join).map(part_of).collect();
    state.faults.retain(|part, _| {
        !part.contains('/') || parts.contains(part.rsplit(' ').next().unwrap_or(part))
    });
    // A part missing from `parts` keeps its `sent`, `judged`, `before`, and `trials` entries while its laid file exists.
    let stands = |part: &String| {
        let names = part.split_once('/');
        names.is_some_and(|(campaign, kit)| files::stands(&top.laid(campaign, kit)))
    };
    state.held.retain(|part, _| parts.contains(part));
    state.sent.retain(|part, _| stands(part));
    state.judged.retain(|part, _| stands(part));
    state.before.retain(|part, _| stands(part));
    state.before_of.retain(|part, _| stands(part));
    state.ran.retain(|part, _| stands(part));
    state.tried.retain(|part, _| stands(part));
    state.left.retain(|part, _| stands(part));
    state.stops.retain(|part, _| stands(part));
    state.moves.retain(|part, _| stands(part));
    state.broken.retain(|part, _| stands(part));
    state.recalls.retain(|part, _| stands(part));
    state.off.retain(|part, _| stands(part));
    state.by.retain(|part, _| stands(part));
    state.asked.retain(|part, _| stands(part));
    // A word goes from both at once.
    let asked = &state.asked;
    state.led.retain(|word, _| {
        let mut parts = word.splitn(3, '\t');
        let [part, file, line] = [(); 3].map(|()| parts.next().unwrap_or_default());
        let mut done = asked.get(part).into_iter().flatten();
        done.any(|(of, said, _)| of == file && said == line)
    });
    state.urgent.retain(|part, _| stands(part));
    state.installed.retain(|part, _| stands(part));
    state.known.retain(|part, _| stands(part));
    // The key comes ahead of all that it signs, whether the head verifies or not.
    let (looked, refused) = match rotate::follow(top, &mut config) {
        Ok(refused) => (Ok(()), refused),
        Err(why) => (Err(why), None),
    };
    state.note("key", looked);
    state.note("rotation", refused.map_or(Ok(()), Err));
    let force = Force::of(top, &config);
    let mut newest = Newest::new();
    let head = force.head.as_ref().ok().and_then(Option::as_ref);
    // A stop that is not kept reads as none in this pass, so its join gets nothing new laid.
    let mut unkept = BTreeSet::new();
    let mut own_rows = BTreeMap::new();
    for join in joins.iter().flat_map(|laid| &laid.join) {
        let row = head.and_then(|head| head.kits.get(&join.kit));
        let (own, asked) = recalled(top, &config, join, row, &mut state);
        own_rows.extend(own.map(|own| (part_of(join), own)));
        state.note(&format!("way back of {}", part_of(join)), asked);
        let row = own_rows.get(&part_of(join)).or(row);
        let kept = note_stop(top, join, row).map_err(|why| {
            unkept.insert(part_of(join));
            format!("{why}. This host lays nothing new of the kit until the stop is kept")
        });
        state.note(&format!("stop of {}", part_of(join)), kept);
    }
    let read = older(&state.read_at, READ_EVERY);
    if read {
        state.read_at = rfc3339(SystemTime::now());
    }
    for laid in &mut joins {
        let Some(part) = laid.join.as_ref().map(part_of) else {
            continue;
        };
        // The store lays nothing in the former directory and nothing in the new one until it has taken that in.
        match follow(top, laid, &mut state) {
            Ok(true) => state.note(&format!("directory of {part}"), Ok(())),
            other => {
                state.note(&format!("directory of {part}"), other.map(|_| ()));
                continue;
            }
        }
        let Some(join) = &laid.join else { continue };
        facts::note(top, &config, join, &force, &mut state);
        let own = own_rows.remove(&part).map(|row| force.with(&join.kit, row));
        let force = own.as_ref().unwrap_or(&force);
        let took = complete(top, &config, join)
            .and_then(|()| take(top, &config, join, force, &mut newest, &mut state));
        state.note(&format!("channel for {part}"), took);
        let bar = Bar {
            kit: force.holds(&join.kit) || unkept.contains(&part),
            harm: force.harm(&join.kit),
            off: state.off.contains_key(&part),
        };
        let came = advance(top, &config, join, read, bar, &state);
        state.note(&part, came);
        // Behind the lay of what stands, which can be the release that waited here until now.
        ahead::pass(top, &config, join, force, read, &mut state);
        let closed = force.is_closed(&join.kit);
        let runs = what_runs(top, join).ok().flatten();
        let runs = runs.and_then(|(own, _)| base_of(top, &key_of(join), own).ok());
        // The files of a harm come here as those of each other release. They are laid nowhere, and the campaign hears why.
        let store = top.store(&join.campaign, &join.kit);
        let last = deployment::delivered(&store, &join.kit).ok().flatten();
        let last = last.and_then(|last| base_of(top, &key_of(join), last.generation).ok());
        if let Some(harm) = bar.harm.filter(|n| last == Some(*n) && runs != last) {
            let why = format!("Release {harm} does harm and nothing leads back from it, so this host takes a later one");
            state.held.entry(part.clone()).or_insert(why);
        }
        // Also at a campaign that has no release yet: what it had ahead of the store speaks other messages than its peers.
        if closed {
            state.note(
                &format!("launchers of {part}"),
                attach::close(top, &config, laid),
            );
        }
        let Some(join) = &laid.join else { continue };
        let sent = send(top, &config, join, &mut state);
        state.note(&format!("revision of {part}"), sent);
    }
    // A partial delivery can fill the disk; clearing scratch frees space for `state.json`.
    state.note("working directory", top.empty_scratch());
    match harms(top, &joins, &state) {
        Ok(harms) => {
            state.harms = harms;
            state.note("harms", Ok(()));
        }
        why => state.note("harms", why.map(|_| ())),
    }
    facts::sweep(&mut state);
    facts::remember(top, &config, &joins, &mut state);
    // A join that does not read can still wait for a word in one of these files.
    if unread.is_empty() {
        state.note("go", go::clear(top, &joins));
    }
    let bar = Bar {
        kit: force.holds(SELF) || unkept.contains(&format!("{HOST}/{SELF}")),
        harm: force.harm(SELF),
        off: false,
    };
    let own = renew(top, &config, &mut state, bar);
    state.note("own program", own);
    let cleaned = tidy(top, &config, &joins, &mut state);
    state.note("cleanup", cleaned);
    state.at = rfc3339(SystemTime::now());
    state.changing = false;
    // A program that cannot serve its own renewal has proved nothing.
    let own = format!("{HOST}/{SELF}");
    let well = !state.faults.contains_key(&own)
        && !state.faults.contains_key(&format!("channel for {own}"));
    if let Some(digest) = me.as_ref().filter(|_| well) {
        state.failed.remove(digest);
        state.proven.clone_from(&me);
    }
    // Where no head reads, or only a later build reads the row of a kit, the last word stays.
    if let Ok(head) = &force.head {
        let rows = head.as_ref().map(|head| &head.kits);
        let look = Look {
            top,
            config: &config,
            state: &state,
            me: me.as_ref(),
        };
        let joins = joins.iter().flat_map(|laid| &laid.join);
        let joins: Vec<_> = joins.filter(|join| !force.hides(&join.kit)).collect();
        let judged: BTreeSet<_> = joins.iter().map(|join| part_of(join)).collect();
        let mut trials = Vec::new();
        for join in joins {
            let staged = rows.and_then(|rows| rows.get(&join.kit));
            let staged = staged.into_iter().flat_map(|row| row.trials().rev());
            let staged = staged.filter(|staged| staged.lists(&config.host));
            for (at, staged) in staged.enumerate() {
                let mut name = part_of(join);
                if at > 0 {
                    name += &format!("#{}", staged.release.generation);
                }
                trials.push((name, look.at(join, staged)));
            }
        }
        (state.trials).retain(|name, _| {
            let part = name.split('#').next().unwrap_or_default().to_owned();
            stands(&part) && !judged.contains(&part)
        });
        state.trials.extend(trials);
    }
    files::save(&top.at("state.json"), &state)?;
    let stays = me.is_some() && digest_of(&top.program()) == me;
    if stays && well {
        state.note("own units", renew_own(top, &config));
    }
    let last = state.faults.remove("report");
    let told = tell(top, &config, &mut state, last.is_some());
    if told.is_err() {
        state
            .faults
            .extend(last.map(|last| ("report".into(), last)));
    }
    state.note("report", told);
    files::save(&top.at("state.json"), &state)
}

/// Asks the program of a join whose directory changes its name. True: the files of the join lie where it says. A new
/// directory counts once two passes in a row were given it, since the campaign can be at work on its own pointer.
fn follow(top: &Top, laid: &mut Laid, state: &mut State) -> Res<bool> {
    let Some(join) = &mut laid.join else {
        return Ok(true);
    };
    let part = part_of(join);
    let last = state.moves.remove(&part);
    // A kill between the two writes of a move leaves the join at the former directory, whose files are let go already.
    if let Some(at) = lay::stands_at(top, join)?.filter(|at| join.tree.as_ref() != Some(at)) {
        join.tree = Some(at);
        files::save(&top.laid(&join.campaign, &join.kit), laid)?;
        return follow(top, laid, state);
    }
    if join.tree_from.is_none() {
        return Ok(true);
    }
    // No lay ends what a kill cut where the campaign has gone on or its program fails.
    lay::take_back_cut(top, join)?;
    let to = lay::live(
        &top.checks(&join.campaign, &join.kit).join("live"),
        &top.scratch(),
    )
    .map_err(|why| format!("{why}. Nothing is laid until it names one"))?;
    if join.tree.as_ref() == Some(&to) {
        return Ok(true);
    }
    if last.as_ref() != Some(&to) {
        let why = format!(
            "Its directory is {} now. The store takes it in at the next pass and lays nothing until then",
            to.display()
        );
        state.held.insert(part.clone(), why);
        state.moves.insert(part, to);
        return Ok(false);
    }
    lay::go_over(top, join, &to)?;
    join.tree = Some(to);
    files::save(&top.laid(&join.campaign, &join.kit), laid)?;
    Ok(true)
}

// Whether this process is the store's current program.
fn running(top: &Top) -> bool {
    match (
        fs::canonicalize("/proc/self/exe"),
        fs::canonicalize(top.program()),
    ) {
        (Ok(me), Ok(program)) => me == program,
        _ => false,
    }
}

/// The host reports changes immediately and repeats an unchanged report after `REPORT_EVERY`. When `again` is true, the host sends the
/// report regardless of its age or shape.
fn tell(top: &Top, config: &Config, state: &mut State, again: bool) -> Res<()> {
    let mut report = report(top, state)?;
    // `let_go` can name every file of a kit and `kept` each tree of the host, and a publisher reads at most 256 KiB of a report.
    report.as_object_mut().map(|report| report.remove("kept"));
    for row in report["directories"].as_array_mut().into_iter().flatten() {
        row.as_object_mut().map(|row| row.remove("let_go"));
    }
    lay::bound(&mut report, MAX_REPORT)?;
    // A line has the length of a list of open files alone, and the gate reads which ones they are.
    let rows = report["directories"].as_array().into_iter().flatten();
    let opens: String = rows.map(|row| row["opens"].to_string()).collect();
    let (_, opens) = sha256(opens.as_bytes()).at("report")?;
    let shape = format!("{} {} {opens}", report["lines"], report["key"]);
    if let Some((at, last)) = state.reported.as_ref().filter(|_| !again) {
        if !older(at, REPORT_EVERY) && *last == shape {
            return Ok(());
        }
    }
    report["at"] = state.at.clone().into();
    let file = top.scratch().join("report.json");
    files::save(&file, &report)?;
    config.channel.report(&config.host, &file)?;
    state.reported = Some((state.at.clone(), shape));
    Ok(())
}

/// What a campaign without a release that fits starts.
fn starts(closed: bool) -> &'static str {
    match closed {
        true => "starts nothing",
        false => "starts its own programs",
    }
}

/// What one campaign runs of a kit and, where that is not the newest release, why.
/// Where a kit is laid as files alone, the sentence on its directory says what the campaign runs. A launcher that is CLOSED starts releases of the store alone.
fn line(
    top: &Top,
    key: &Subscription,
    seen: &Observation,
    last: Option<&str>,
    (files_alone, closed): (bool, bool),
) -> String {
    let named = |generation| named(told(top, key, generation));
    let name = format!("{} {}", key.campaign, key.kit);
    let runs = match seen.exercised {
        Some(generation) if !seen.paused && files_alone => {
            format!("{} has passed its checks", named(generation))
        }
        Some(generation) if !seen.paused => format!("runs {}", named(generation)),
        Some(generation) => {
            format!(
                "{}: {} does not fit its policy",
                starts(closed),
                named(generation)
            )
        }
        None => format!("{}: no release has passed yet", starts(closed)),
    };
    if seen.exercised == Some(seen.desired) && !seen.paused {
        let fell = last.map_or(String::new(), |why| {
            format!(". But {}", deployment::fell("the last start", why))
        });
        return format!("{name}: {runs}, the newest{fell}");
    }
    let refused = seen.misfit.is_none() && seen.incompatible == Some(seen.desired);
    let waits = refused.then(|| {
        format!(
            "This delivery of {} did not fit the join when it arrived and is still marked incompatible",
            named(seen.desired)
        )
    });
    let why = if let Some(misfit) = &seen.misfit {
        format!("{} does not fit: {misfit}", named(seen.desired))
    } else if let Some(failure) = seen.failure.as_ref().filter(|f| f.interrupted) {
        format!(
            "{} began its checks at {}, and no end is on record (try {})",
            named(failure.generation),
            failure.at,
            failure.attempts
        )
    } else if let Some(failure) = &seen.failure {
        let times = times(failure.attempts);
        format!(
            "{} failed {times} since {}: {}",
            named(failure.generation),
            failure.since,
            failure.why.replace('\n', " | ")
        )
    } else if let Some(waits) = waits {
        return format!("{name}: {runs}. {waits}");
    } else {
        format!("{} has arrived and takes its turn", named(seen.desired))
    };
    let waits = waits.map_or(String::new(), |waits| format!(". {waits}"));
    format!("{name}: {runs}. {why}{waits}")
}

fn times(attempts: u32) -> String {
    match attempts {
        1 => "once".into(),
        n => format!("{n} times"),
    }
}

fn unlaid(top: &Top, join: &Join) -> Option<String> {
    join.tree.as_ref()?;
    let (generation, digest) = in_use(top, join).ok()??;
    let store = top.store(&join.campaign, &join.kit);
    let names = lay::unlaid(&store.join("releases").join(digest)).ok()?;
    (!names.is_empty()).then(|| {
        format!(
            "{}: the store alone keeps {} of {}. No lay takes what lies below .kit/",
            join.campaign,
            lay::list(&names),
            named(told(top, &key_of(join), generation))
        )
    })
}

/// The host's state as data, with one sentence for each campaign and each fault.
pub fn report(top: &Top, state: &State) -> Res<serde_json::Value> {
    let config = top.config()?;
    let mut lines = Vec::new();
    let (mut rows, mut directories) = (Vec::new(), Vec::new());
    let program = digest_of(&top.program());
    let (joins, _) = top.joins()?;
    let files_alone = |key: &Subscription| {
        let mut joins = joins.iter().flat_map(|laid| &laid.join);
        let join = joins.find(|j| j.campaign == key.campaign && j.kit == key.kit);
        join.is_some_and(|j| j.tree.is_some())
    };
    let closed = |key: &Subscription| {
        let own = |laid: &&Laid| {
            (laid.join.as_ref()).is_some_and(|j| j.campaign == key.campaign && j.kit == key.kit)
        };
        joins.iter().find(own).is_some_and(Laid::is_closed)
    };
    let mut all = Vec::new();
    let mut kits = BTreeSet::new();
    for join in joins.iter().flat_map(|laid| &laid.join) {
        kits.insert(&join.kit);
        let store = top.store(&join.campaign, &join.kit);
        all.extend(deployment::status(&store).at(store.display())?);
    }
    for (key, seen) in all {
        let held = state.held.get(&format!("{}/{}", key.campaign, key.kit));
        let mut held = held.map_or(String::new(), |why| format!(". {why}"));
        match seen {
            Ok(seen) => {
                let known = state.urgent.get(&format!("{}/{}", key.campaign, key.kit));
                let exercised = seen.exercised.unwrap_or_default();
                // A record that does not read is a fault of the join's own pass, and the rest of the report stands.
                let release = base_of(top, &key, exercised).unwrap_or(exercised / STEP);
                if let Some(why) = known.and_then(|known| known.get(&release)) {
                    held += &format!(". Release {release} came by the urgent road: {why}");
                }
                let store = top.store(&key.campaign, &key.kit);
                let last = deployment::last_start(&store, &key).ok().flatten();
                let last = last.and_then(|start| start.fallback);
                let said = line(
                    top,
                    &key,
                    &seen,
                    last.as_deref(),
                    (files_alone(&key), closed(&key)),
                );
                let digest = seen.exercised_digest.as_deref();
                let own = digest.filter(|digest| key.campaign == HOST && earlier(top, digest));
                let said = match own {
                    Some(_) => format!(
                        "{HOST} {SELF}: runs the program that setup laid, version {}. {} is an earlier build, so \
                         a later one takes its place",
                        VERSION,
                        named(told(top, &key, exercised))
                    ),
                    None => said,
                };
                lines.push(said + &held);
                let mut row = serde_json::json!(seen);
                // `exercised` counts for this host alone.
                row["release"] = release.into();
                rows.push(row);
            }
            Err(_) if key.campaign == HOST && program.is_none() => lines.push(
                "the store runs the program that setup laid: no release of it has arrived yet"
                    .into(),
            ),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => lines.push(format!(
                "{} {}: {}: no release has arrived yet{held}",
                key.campaign,
                key.kit,
                starts(closed(&key))
            )),
            Err(error) => lines.push(format!(
                "{} {}: does not read: {error}",
                key.campaign, key.kit
            )),
        }
    }
    for laid in &joins {
        directories.extend(laid.join.as_ref().and_then(|j| lay::row(top, j)));
        if let Some(said) = laid.join.as_ref().and_then(|j| lay::sentence(top, j)) {
            let campaign = laid.join.as_ref().map_or("", |j| &j.campaign);
            lines.push(format!("{campaign}: {said}"));
        }
        if let Some(said) = laid.join.as_ref().and_then(|j| unlaid(top, j)) {
            lines.push(said);
        }
        for why in obstacles(laid) {
            let campaign = laid.join.as_ref().map_or("", |j| &j.campaign);
            lines.push(format!("{campaign}: {why}"));
        }
    }
    let mut campaigns = BTreeMap::<_, Vec<_>>::new();
    for join in joins.iter().flat_map(|laid| &laid.join) {
        campaigns
            .entry(&join.campaign)
            .or_default()
            .push(&*join.kit);
    }
    let (mut said, mut mute) = (Vec::new(), Vec::new());
    for (campaign, kits) in campaigns
        .into_iter()
        .filter(|(campaign, _)| *campaign != HOST)
    {
        let Some(rows) = words::rows(top, campaign, &kits) else {
            mute.push(campaign.clone());
            continue;
        };
        for (row, line) in rows {
            said.push(row);
            lines.push(line);
        }
    }
    let (installed, own) = ahead::rows(&joins, state);
    lines.extend(own);
    let (components, own) = facts::rows(top, &config, &joins, state);
    lines.extend(own);
    let frozen = head::frozen(top);
    if let Some(frozen) = &frozen {
        lines.push(format!("the channel is {}", frozen.sentence()));
    }
    let off = state.off.iter();
    lines.extend(off.map(|(part, off)| format!("{part}: {}", off.why)));
    for (name, trial) in &state.trials {
        let part = name.split('#').next().unwrap_or_default();
        let word = match trial.verdict {
            Verdict::Waits => "is on trial here",
            Verdict::Failed => "failed its trial here",
            Verdict::Passed => "passed its trial here",
            Verdict::Slow => "stays out of use here",
            Verdict::Lapsed => "waits here for no one any more",
        };
        lines.push(format!(
            "{part}: release {} {word}: {}",
            trial.release, trial.why
        ));
    }
    if config.units {
        lines.extend(units::left(top));
    }
    for (part, (since, why)) in &state.faults {
        lines.push(format!(
            "fault since {since} in {part}: {}",
            why.replace('\n', " | ")
        ));
    }
    Ok(serde_json::json!({
        "host": config.host,
        "program": program,
        "key": config.channel.key,
        "version": VERSION,
        "form": head::FORM,
        "communication": direct::FORM,
        "installed": installed,
        "components": components,
        "lines": lines,
        "campaigns": rows,
        "kits": kits,
        "head": head::seen(top, &config).ok(),
        "frozen": frozen,
        "trials": state.trials.values().collect::<Vec<_>>(),
        "directories": directories,
        "faults": state.faults,
        "words": said,
        // The campaigns that have no place for a word here.
        "mute": mute,
        "recalls": state.recalls,
        "removed": state.removed,
        "kept": state.kept,
    }))
}

/// Whether the store's last pass is recent, in words for a person.
pub fn pulse(at: &str, reported: bool) -> String {
    let silent = if reported { QUIET } else { SILENT };
    match parse_rfc3339(at).and_then(|at| at.elapsed().ok()) {
        Some(since) if since < silent => format!("last pass {} s ago", since.as_secs()),
        Some(since) => format!("SILENT: last pass {} min ago", since.as_secs() / 60),
        None if parse_rfc3339(at).is_some() => {
            format!("last pass at {at}, which is ahead of this clock")
        }
        None => "no pass yet".into(),
    }
}

/// What this build reads in each record of the store, one line a join. A new build of the store has
/// to give the same lines as the one in use ahead of its first pass, so their form does not change.
pub fn records(top: &Top) -> Res<String> {
    let (joins, unread) = top.joins()?;
    let mut lines: Vec<_> = unread.iter().map(|_| "a join: unread".to_owned()).collect();
    for join in joins.iter().flat_map(|laid| &laid.join) {
        let key = key_of(join);
        let said = match listed(top, &key) {
            Ok(None) => "no release".to_owned(),
            Ok(Some(seen)) => format!(
                "release {} digest {}",
                seen.exercised.unwrap_or(0),
                seen.exercised_digest.as_deref().unwrap_or("none")
            ),
            Err(_) => "unread".to_owned(),
        };
        lines.push(format!("{} {}: {said}", key.campaign, key.kit));
    }
    Ok(lines.join("\n"))
}
