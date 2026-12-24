//! One pass over a host's store: take what the channel has, bring each campaign to it, renew the
//! store's own program, remove what nothing needs, and report. A fault in one part leaves the
//! others to run, and each fault stays in the state with the time it began.

use crate::attach::{obstacles, Laid};
use crate::channel::{Parcel, Release};
use crate::files::{self, At, Res};
use crate::host::{retired, Config, Join, Top, HOST, SELF};
use crate::lay;
use factory_runtime::deployment::{self, bundle, Observation, Subscription};
use factory_runtime::update::{parse_rfc3339, rfc3339};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime};

const FIRST_RETRY: Duration = Duration::from_secs(60);
const LAST_RETRY: Duration = Duration::from_secs(3600);
const REPORT_EVERY: Duration = Duration::from_secs(600);
/// How often a pass reads the whole tree of each release in use. A start that fell back asks at once.
const READ_EVERY: Duration = Duration::from_secs(600);
/// How long two passes may lie apart before the status calls the store silent.
const SILENT: Duration = Duration::from_secs(600);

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
    /// The last revision of each join that the channel has a copy of.
    #[serde(default)]
    pub sent: BTreeMap<String, String>,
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
fn retry_after(attempts: u32) -> Duration {
    (FIRST_RETRY * 2u32.pow(attempts.saturating_sub(1).min(6))).min(LAST_RETRY)
}

fn waits(seen: &Observation) -> bool {
    seen.failure.as_ref().is_some_and(|failure| {
        // A pass that was killed says nothing on the release, so the next one tries at once. A release
        // that ends its pass every time waits like any other that fails.
        let again = failure.interrupted && failure.attempts < 3;
        failure.generation == seen.desired
            && !again
            && !older(&failure.at, retry_after(failure.attempts))
    })
}

// Keeps the campaign's directory at the release that passed.
fn furnish(top: &Top, join: &Join, seen: &Observation, tree: &Path, read: bool) -> Res<()> {
    if join.tree.is_none() {
        return Ok(());
    }
    let held = lay::record(top, join)?.unwrap_or_default();
    let (Some(generation), Some(digest)) = (seen.exercised, &seen.exercised_digest) else {
        return Ok(());
    };
    if read && held.generation > 0 {
        lay::look(top, join)?;
    }
    let waits = held.refusal.as_ref().is_some_and(|refusal| {
        refusal.generation == generation && !older(&refusal.at, retry_after(refusal.attempts))
    });
    if waits || (held.generation == generation && held.refusal.is_none()) {
        return Ok(());
    }
    lay::lay(top, join, tree, generation, digest)
        .or_else(|why| lay::refuse(top, join, generation, &why))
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

// Keep one signed offer for this kit until the pass has visited its last
// subscriber. Fetch its archive only when a subscription needs the release.
struct Offer {
    parcel: Res<Option<Parcel>>,
    tree: Option<Res<PathBuf>>,
}

fn key_of(join: &Join) -> Subscription {
    Subscription {
        campaign: join.campaign.clone(),
        kit: join.kit.clone(),
    }
}

fn part_of(join: &Join) -> String {
    format!("{}/{}", join.campaign, join.kit)
}

// A release that leaves out a campaign's own revision would take its repairs away, so it enters only
// where its publisher states that it holds them.
fn take(top: &Top, config: &Config, join: &Join, offer: &mut Offer, state: &mut State) -> Res<()> {
    let found = offer.parcel.as_ref().map_err(Clone::clone)?;
    let part = part_of(join);
    state.held.remove(&part);
    let Some(parcel) = found else {
        return Ok(());
    };
    let release = parcel.release.generation;
    let store = top.store(&join.campaign, &join.kit);
    let target = deployment::delivered(&store, &join.kit).at(&join.kit)?;
    if let Some((target, _)) = target {
        if target / STEP > release {
            return Err(format!(
                "the channel's newest is release {release}, behind {} here",
                named(target)
            ));
        }
        if target >= release * STEP {
            return Ok(());
        }
    }
    if let Some(seen) = observed(top, &key_of(join))? {
        let running = seen
            .exercised_digest
            .as_ref()
            .filter(|_| seen.exercised.is_some_and(|g| g % STEP != 0));
        // A local edit can arrive just before a channel release or be
        // interrupted during its check. Let it finish and reach the publisher.
        // A rejected edit does not block a newer release.
        let pending = (seen.desired % STEP != 0
            && seen.misfit.is_none()
            && (seen.failed != Some(seen.desired) || seen.active == Some(seen.desired)))
        .then_some(&seen.desired_digest);
        if let Some(digest) = running
            .into_iter()
            .chain(pending)
            .find(|d| !parcel.holds.contains(*d))
        {
            let short = &digest[..digest.len().min(12)];
            state.held.insert(
                part,
                format!(
                    "Release {release} waits: it does not state that it holds this campaign's own \
                     revision {short}"
                ),
            );
            return Ok(());
        }
    }
    let tree = offer
        .tree
        .get_or_insert_with(|| {
            config
                .channel
                .unpack(parcel, &top.scratch())
                .at(format!("release {release} did not arrive"))
        })
        .as_ref()
        .map_err(Clone::clone)?;
    let mut description = parcel.release.clone();
    description.generation = release * STEP;
    enter(top, join, tree, &description)
}

fn enter(top: &Top, join: &Join, tree: &Path, description: &Release) -> Res<()> {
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
    let key = key_of(join);
    let store = top.store(&join.campaign, &join.kit);
    let seen = observed(top, &key)?.ok_or("no release has arrived to revise")?;
    let base = deployment::pin(&store, &key).at("the release in use")?;
    let made = top.scratch().join("revision");
    files::remove(&made)?;
    let tree = match tree {
        Some(tree) => tree,
        None => {
            copy(&base.tree, &made)?;
            let changed = lay::changed(top, join, &made)?;
            if changed.is_empty() {
                return Err("the campaign has changed no file of the release".into());
            }
            for path in lay::gone(top, join)? {
                files::remove(&made.join(path))?;
            }
            &made
        }
    };
    let digest = bundle::digest(tree).at(tree.display())?;
    if digest == base.digest {
        return Ok(format!(
            "{} holds exactly this tree already",
            named(base.generation)
        ));
    }
    if seen.desired_digest == digest {
        return Ok(format!(
            "{} holds this tree and has not passed",
            named(seen.desired)
        ));
    }
    let last = deployment::delivered(&store, &join.kit).at("store")?;
    let (last, kept) = last.unwrap_or_default();
    let generation = last.max(seen.desired).max(base.generation) + 1;
    if generation % STEP == 0 {
        return Err("this release has had 999 revisions".into());
    }
    let mut checks = seen.exercised_checks;
    checks.extend(kept);
    checks.extend(join.checks.keys().cloned());
    let description = Release {
        kit: join.kit.clone(),
        contract: join.contract.clone(),
        generation,
        digest,
        ready_at: rfc3339(SystemTime::now()),
        checks,
    };
    enter(top, join, tree, &description)?;
    files::remove(&made)?;
    Ok(format!("{} takes its checks now", named(generation)))
}

// The copy is the caller's to change, so its files and directories are writable again.
fn copy(from: &Path, to: &Path) -> Res<()> {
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
            let mode = if mode & 0o100 != 0 { 0o755 } else { 0o644 };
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
    let tree = top
        .store(&join.campaign, &join.kit)
        .join("releases")
        .join(&digest);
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

// The program that runs this pass goes on to its end. The next pass runs the new one, and
// `previous` stands ready for the unit that starts where that pass fails.
fn renew(top: &Top, state: &mut State) -> Res<()> {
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
    if current.as_ref() == Some(&digest) {
        return Ok(());
    }
    if let Some((at, times)) = state.failed.get(&digest) {
        let wait = PROGRAM_RETRY * 2u32.pow(times.saturating_sub(1).min(5));
        if !older(at, wait) {
            return Err(format!(
                "{} of the store failed its first pass here at {at}; the previous program runs, \
                 and the next try comes {} min behind that",
                named(seen.exercised.unwrap_or_default()),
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

fn observed(top: &Top, key: &Subscription) -> Res<Option<Observation>> {
    match deployment::subscription_status(&top.store(&key.campaign, &key.kit), key) {
        Ok(seen) => Ok(Some(seen)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

fn older(at: &str, than: Duration) -> bool {
    let since = parse_rfc3339(at).and_then(|at| at.elapsed().ok());
    since.is_none_or(|since| since >= than)
}

// Only this subscription's records and checked release change here.
fn advance(top: &Top, key: &Subscription, read: bool) -> Res<Option<Observation>> {
    let Some(mut seen) = observed(top, key)? else {
        return Ok(None);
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
    // The first call may finish a prior exercise interrupted by a crash.
    // Take its successor now, without spinning on a failing release or a
    // publisher that keeps advancing the target.
    for _ in 0..2 {
        if seen.exercised == Some(seen.desired) || waits(&seen) || seen.misfit.is_some() {
            break;
        }
        let interrupted =
            seen.active != seen.exercised && seen.active.is_some_and(|n| n < seen.desired);
        let verifier = top.verifier(&key.campaign, &key.kit);
        seen = match deployment::reconcile(&store, &verifier, key) {
            Ok(done) => done,
            Err(error) => match observed(top, key)? {
                Some(after) if after.failure.is_some() && after.failure != seen.failure => after,
                _ => return Err(error.to_string()),
            },
        };
        if !interrupted {
            break;
        }
    }
    if let Some(why) = damaged {
        return Err(why);
    }
    Ok(Some(seen))
}

// Keep campaign directory edits, link changes and revision uploads on the pass thread.
fn apply(top: &Top, join: &Join, seen: Option<Observation>, read: bool) -> Res<()> {
    let Some(seen) = seen else {
        return Ok(());
    };
    let store = top.store(&join.campaign, &join.kit);
    let Some(digest) = &seen.exercised_digest else {
        return Ok(());
    };
    let tree = store.join("releases").join(digest);
    furnish(top, join, &seen, &tree, read)?;
    // A refused lay waits for the publisher, and a revision made then would hold half of it.
    let whole = lay::record(top, join)?.is_some_and(|held| held.refusal.is_none());
    if let (true, true, Some(minutes)) = (read, whole, join.revise_after_minutes) {
        if lay::rested(top, join, Duration::from_secs(minutes * 60))? {
            revise(top, join, None)?;
        }
    }
    for link in &join.links {
        match link.symlink_metadata() {
            Ok(seen) if !seen.is_symlink() => {
                return Err(format!("{}: expected a link", link.display()))
            }
            Ok(_) if fs::read_link(link).at(link.display())? == tree => {}
            _ => files::link(&tree, link)?,
        }
    }
    Ok(())
}

// Each verifier may run for 45 seconds. Limit simultaneous checks on a
// host and apply each completed result without waiting for a slower peer.
fn check_campaigns(
    top: &Top,
    group: &[Laid],
    read: bool,
    mut finish: impl FnMut(&Join, Res<Option<Observation>>),
) {
    const CHECKERS: usize = 4;
    let pending = Mutex::new(group.iter().filter_map(|laid| laid.join.as_ref()));
    let next = || {
        let join = pending.lock().unwrap().next()?;
        Some((join, advance(top, &key_of(join), read)))
    };
    if group.len() > 1 {
        thread::scope(|scope| {
            let (send, done) = mpsc::channel();
            for _ in 0..CHECKERS.min(group.len()) {
                let sender = send.clone();
                let take = &next;
                let worker = thread::Builder::new().spawn_scoped(scope, move || {
                    while let Some(result) = take() {
                        if sender.send(result).is_err() {
                            break;
                        }
                    }
                });
                if worker.is_err() {
                    break;
                }
            }
            drop(send);
            for (join, result) in done {
                finish(join, result);
            }
        });
    }
    // One campaign, or the host could not start any check thread.
    while let Some((join, result)) = next() {
        finish(join, result);
    }
}

// One store whose record does not read keeps its own trees and stops no other store's cleanup.
fn tidy(top: &Top, config: &Config, joins: &[Laid], state: &mut State) -> Res<()> {
    let after = Duration::from_secs(config.keep_hours * 3600);
    let mut faults = Vec::new();
    state.kept.clear();
    for join in joins.iter().flat_map(|laid| &laid.join) {
        let programs = [top.program(), top.previous()];
        let own = programs.iter().filter_map(|p| digest_of(p)).collect();
        let store = top.store(&join.campaign, &join.kit);
        match deployment::clean(&store, &own, after, config.keep) {
            Ok(cleaned) => {
                state.removed.extend(cleaned.removed);
                state.kept.extend(cleaned.kept);
            }
            Err(error) => faults.push(format!("it stopped ahead of the next removal: {error}")),
        }
    }
    state.kept.extend(retired(top)?);
    let extra = state.removed.len().saturating_sub(20);
    state.removed.drain(..extra);
    if faults.is_empty() {
        Ok(())
    } else {
        Err(faults.join("; "))
    }
}

pub fn pass(top: &Top) -> Res<()> {
    let _turn = top.turn()?;
    let config = top.config()?;
    let mut state = State::of(top);
    if !state.at.is_empty() {
        state.faults.remove("last state");
    }
    state.changing = false;
    let me = running(top).then(|| digest_of(&top.program())).flatten();
    top.sweep()?;
    let (joins, unread) = top.joins()?;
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
    state.held.retain(|part, _| parts.contains(part));
    state.sent.retain(|part, _| parts.contains(part));
    let mut by_kit = BTreeMap::new();
    for join in joins.iter().flat_map(|laid| &laid.join) {
        by_kit.entry(&join.kit).or_insert_with(Vec::new).push(join);
    }
    let read = older(&state.read_at, READ_EVERY);
    if read {
        state.read_at = rfc3339(SystemTime::now());
    }
    let mut unpack_cleanup = Ok(());
    for (kit, group) in by_kit {
        let mut offer = Offer {
            parcel: config.channel.newest(kit, &top.scratch()),
            tree: None,
        };
        for join in &group {
            let part = part_of(join);
            let took = take(top, &config, join, &mut offer, &mut state);
            state.note(&format!("channel for {part}"), took);
        }
        if let Some(Ok(tree)) = offer.tree {
            unpack_cleanup = unpack_cleanup.and(files::remove(&tree));
        }
    }
    check_campaigns(top, &joins, read, |join, result| {
        let part = part_of(join);
        state.note(&part, result.and_then(|seen| apply(top, join, seen, read)));
        let sent = send(top, &config, join, &mut state);
        state.note(&format!("revision of {part}"), sent);
    });
    let own = renew(top, &mut state);
    state.note("own program", own);
    let cleaned = tidy(top, &config, &joins, &mut state);
    state.note("cleanup", cleaned.and(unpack_cleanup));
    state.at = rfc3339(SystemTime::now());
    state.changing = false;
    // A program that cannot serve its own renewal has proved nothing.
    let own = format!("{HOST}/{SELF}");
    let well = !state.faults.contains_key(&own)
        && !state.faults.contains_key(&format!("channel for {own}"));
    if me.is_some() && well {
        if let Some(digest) = &me {
            state.failed.remove(digest);
        }
        state.proven = me;
    }
    files::save(&top.at("state.json"), &state)?;
    let told = tell(top, &config, &mut state);
    state.note("report", told);
    files::save(&top.at("state.json"), &state)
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

// A host reports each change at once, and every ten minutes that it lives.
fn tell(top: &Top, config: &Config, state: &mut State) -> Res<()> {
    let mut report = report(top, state)?;
    let shape = report["lines"].to_string();
    if let Some((at, last)) = &state.reported {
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

/// What one campaign runs of a kit and, where that is not the newest release, why.
fn line(key: &Subscription, seen: &Observation, last: Option<&str>) -> String {
    let name = format!("{} {}", key.campaign, key.kit);
    let runs = match seen.exercised {
        Some(generation) if !seen.paused => format!("runs {}", named(generation)),
        Some(generation) => {
            format!(
                "starts its own programs: {} does not fit its policy",
                named(generation)
            )
        }
        None => "starts its own programs: no release has passed yet".into(),
    };
    if seen.exercised == Some(seen.desired) && !seen.paused {
        let fell = last.map_or(String::new(), |why| {
            format!(". But the last start took the campaign's own program: {why}")
        });
        return format!("{name}: {runs}, the newest{fell}");
    }
    let why = if let Some(misfit) = &seen.misfit {
        format!("{} does not fit: {misfit}", named(seen.desired))
    } else if let Some(failure) = seen
        .failure
        .as_ref()
        .filter(|f| f.generation == seen.desired)
    {
        let times = times(failure.attempts);
        format!(
            "{} failed {times} since {}: {}",
            named(failure.generation),
            failure.since,
            failure.why.replace('\n', " | ")
        )
    } else if seen.failed == Some(seen.desired) {
        format!("{} failed, reason unavailable", named(seen.desired))
    } else {
        format!("{} has arrived and takes its turn", named(seen.desired))
    };
    format!("{name}: {runs}. {why}")
}

fn times(attempts: u32) -> String {
    match attempts {
        1 => "once".into(),
        n => format!("{n} times"),
    }
}

/// The host's state as data, with one sentence for each campaign and each fault.
pub fn report(top: &Top, state: &State) -> Res<serde_json::Value> {
    let config = top.config()?;
    let mut lines = Vec::new();
    let mut rows = Vec::new();
    let program = digest_of(&top.program());
    let mut all = Vec::new();
    let (joins, _) = top.joins()?;
    for join in joins.iter().flat_map(|laid| &laid.join) {
        let store = top.store(&join.campaign, &join.kit);
        all.extend(deployment::status(&store).at(store.display())?);
    }
    for (key, seen) in all {
        match seen {
            Ok(seen) => {
                let held = state.held.get(&format!("{}/{}", key.campaign, key.kit));
                let held = held.map_or(String::new(), |why| format!(". {why}"));
                let store = top.store(&key.campaign, &key.kit);
                let last = deployment::last_start(&store, &key).ok().flatten();
                let last = last.and_then(|start| start.fallback);
                lines.push(line(&key, &seen, last.as_deref()) + &held);
                rows.push(serde_json::json!(seen));
            }
            Err(_) if key.campaign == HOST && program.is_none() => lines.push(
                "the store runs the program that setup laid: no release of it has arrived yet"
                    .into(),
            ),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => lines.push(format!(
                "{} {}: starts its own programs: no release has arrived yet",
                key.campaign, key.kit
            )),
            Err(error) => lines.push(format!(
                "{} {}: does not read: {error}",
                key.campaign, key.kit
            )),
        }
    }
    for laid in &joins {
        if let Some(said) = laid.join.as_ref().and_then(|j| lay::sentence(top, j)) {
            let campaign = laid.join.as_ref().map_or("", |j| &j.campaign);
            lines.push(format!("{campaign}: {said}"));
        }
        for why in obstacles(laid) {
            let campaign = laid.join.as_ref().map_or("", |j| &j.campaign);
            lines.push(format!("{campaign}: {why}"));
        }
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
        "version": env!("CARGO_PKG_VERSION"),
        "lines": lines,
        "campaigns": rows,
        "faults": state.faults,
        "removed": state.removed,
        "kept": state.kept,
    }))
}

/// Whether the store's last pass is recent, in words for a person.
pub fn pulse(at: &str) -> String {
    match parse_rfc3339(at).and_then(|at| at.elapsed().ok()) {
        Some(since) if since < SILENT => format!("last pass {} s ago", since.as_secs()),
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
        let said = match observed(top, &key) {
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
