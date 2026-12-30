//! A subscription chooses a complete release. Only a trusted factory adapter
//! can prove that the selected program performed all required operations.
pub mod bundle;
mod clean;
mod probe;
mod start;

use crate::durable::{replace, sync, Durable};
use crate::text::{check_id, parse_rfc3339, rfc3339};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Error, ErrorKind, Read};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub use clean::{clean, Keep, ASLEEP};
pub use start::{fell, last_start, leased, start, starts, BrokenPipe, Start};

const DEADLINE: Duration = Duration::from_secs(600);
/// The time that the checks of one release have where the caller names none.
pub const PROBE: Duration = Duration::from_secs(45);
const MAX_DOCUMENT: u64 = 64 * 1024;
// Each clock takes about 35 bytes of the kit's one publication record.
const MAX_CLOCKS: usize = 256;
// A reason holds a check's last lines and stays far below a record's bound.
const MAX_REASON: usize = 2048;
/// The tries of one release that may end their caller before the release waits like one that failed,
/// and gives way to a newer one that fits.
pub const INTERRUPTED_TRIES: u32 = 3;

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Subscription {
    pub campaign: String,
    pub kit: String,
}

fn require(ok: bool, why: &'static str) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::new(ErrorKind::InvalidData, why))
    }
}

fn name(value: &str) -> bool {
    value.len() <= 96 && check_id("name", value).is_ok()
}

impl Subscription {
    pub fn validate(&self) -> io::Result<()> {
        require(
            name(&self.campaign) && name(&self.kit),
            "invalid subscription",
        )
    }

    fn dir(&self, root: &Path) -> io::Result<PathBuf> {
        self.validate()?;
        trusted(root, false)?;
        let mut dir = root.to_owned();
        for component in ["subscriptions", &self.campaign, &self.kit] {
            dir.push(component);
            trusted(&dir, false)?;
        }
        Ok(dir)
    }
}

fn trusted(path: &Path, executable: bool) -> io::Result<()> {
    require(
        path.is_absolute()
            && fs::canonicalize(path)? == path
            && path
                .to_str()
                .is_some_and(|s| !s.chars().any(char::is_control)),
        "expected an absolute path without links",
    )?;
    let metadata = fs::symlink_metadata(path)?;
    let kind = if executable {
        metadata.is_file() && metadata.mode() & 0o100 != 0
    } else {
        metadata.is_dir()
    };
    require(
        kind && metadata.uid() == rustix::process::getuid().as_raw()
            && metadata.mode() & 0o022 == 0,
        "expected a trusted owner and mode",
    )
}

pub fn validate_worker(root: &Path, verify: &Path) -> io::Result<()> {
    trusted(root, false)?;
    trusted(verify, true)?;
    require(
        !verify.starts_with(root),
        "the verifier must be separate from the release store",
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    contract: String,
    checks: BTreeSet<String>,
}

/// The contract identifies the interface, configuration and state this release supports.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Release {
    kit: String,
    contract: String,
    generation: u64,
    digest: String,
    ready_at: String,
    checks: BTreeSet<String>,
}

impl Release {
    fn complete(&self) -> io::Result<()> {
        require(
            name(&self.kit)
                && name(&self.contract)
                && self.generation > 0
                && self.digest.len() == 64
                && self
                    .digest
                    .bytes()
                    .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
                && !self.checks.is_empty()
                && serde_json::to_vec(self)?.len() < MAX_DOCUMENT as usize / 5
                && self.checks.iter().all(|s| name(s))
                && parse_rfc3339(&self.ready_at).is_some(),
            "incomplete release",
        )
    }

    // Judged where a description enters the store alone. A clock set back later must not
    // make the records of a release that passed unreadable.
    fn enters(&self) -> io::Result<()> {
        self.complete()?;
        require(
            parse_rfc3339(&self.ready_at).is_some_and(|t| t <= SystemTime::now()),
            "the release's ready_at is ahead of this host's clock",
        )
    }

    fn follows(&self, previous: &Release) -> io::Result<()> {
        require(
            self == previous
                || (self.generation > previous.generation
                    && self.checks.is_superset(&previous.checks)),
            "stale, conflicting or incomplete generation",
        )
    }

    fn compatible(&self, key: &Subscription, policy: &Policy) -> io::Result<bool> {
        self.complete()?;
        require(
            self.kit == key.kit
                && name(&policy.contract)
                && !policy.checks.is_empty()
                && policy.checks.iter().all(|s| name(s)),
            "invalid subscription policy or kit",
        )?;
        Ok(self.contract == policy.contract && self.checks.is_superset(&policy.checks))
    }

    fn misfit(&self, policy: &Policy) -> Option<String> {
        if self.contract != policy.contract {
            let (made, wants) = (&self.contract, &policy.contract);
            return Some(format!(
                "it is made for contract {made}, and the campaign has {wants}"
            ));
        }
        let missing: Vec<_> = policy.checks.difference(&self.checks).cloned().collect();
        (!missing.is_empty()).then(|| format!("it lacks the checks {}", missing.join(", ")))
    }

    fn validate(&self, key: &Subscription, policy: &Policy) -> io::Result<()> {
        require(self.compatible(key, policy)?, "incompatible release")
    }
}

// A stored record can come from a later build that was taken back, so a field that this build does not
// know is no fault of it. A description from outside is held to the known fields.
#[derive(Deserialize, Serialize)]
struct Desired {
    release: Release,
    oldest: String,
    // A replacement must pass its exercise before calls can resume.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    incompatible: Option<u64>,
}

impl Desired {
    // A later policy may require checks absent from an older generation.
    // Validate history structurally, then judge its successor by today's policy.
    fn validate(&self, key: &Subscription) -> io::Result<()> {
        self.release.complete()?;
        require(self.release.kit == key.kit, "wrong kit in publication")?;
        require(
            parse_rfc3339(&self.oldest).is_some() && self.oldest <= self.release.ready_at,
            "incorrect publication clock",
        )
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
struct Selection {
    installed: Option<Release>,
    activated_at: Option<String>,
    exercised_at: Option<String>,
    active: Option<Release>,
    previous: Option<Release>,
    exercised: Option<Release>,
    failed: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    failure: Option<Failure>,
}

/// The last failed attempt at a release: when it began to fail, how often, and why.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Failure {
    pub generation: u64,
    pub since: String,
    pub at: String,
    pub attempts: u32,
    pub why: String,
    /// The attempt began and its end is on no record, since its caller ended first.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub interrupted: bool,
    /// How many attempts in a row ran out of time. The first one is no word on the release, and the next pass tries it again.
    #[serde(default, skip_serializing_if = "none")]
    pub slow: u32,
}

fn none(count: &u32) -> bool {
    *count == 0
}

// The last lines name the check and its error.
fn end_of(text: &str) -> String {
    let extra = text.chars().count().saturating_sub(MAX_REASON);
    text.chars().skip(extra).collect()
}

impl Selection {
    fn fail(&mut self, generation: u64, why: &str) {
        let now = rfc3339(SystemTime::now());
        let earlier = self.failure.take().filter(|f| f.generation == generation);
        let (since, attempts) = earlier.map_or((now.clone(), 0), |f| (f.since, f.attempts));
        self.failed = Some(generation);
        self.failure = Some(Failure {
            generation,
            since,
            at: now,
            attempts: attempts.saturating_add(1),
            why: end_of(why),
            interrupted: false,
            slow: 0,
        });
    }
}

/// A bounded report. Each generation belongs to this subscription.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Observation {
    pub subscription: Subscription,
    pub activated_at: Option<String>,
    pub exercised_at: Option<String>,
    pub desired: u64,

    pub installed: Option<u64>,
    pub active: Option<u64>,
    pub previous: Option<u64>,
    pub exercised: Option<u64>,
    pub exercised_digest: Option<String>,
    pub exercised_checks: BTreeSet<String>,
    pub failed: Option<u64>,
    /// Absent without a failure, so a build that lacks this field reads the rest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<Failure>,
    pub incompatible: Option<u64>,
    /// What the target lacks of the campaign's policy, where it does not fit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub misfit: Option<String>,
    /// No release that passed its exercise fits the policy, so no job can start.
    pub paused: bool,
    /// The target has gone ten minutes without passing. Jobs keep the last release that passed.
    pub overdue: bool,
    pub oldest: String,
}

fn read<T: DeserializeOwned>(path: &Path) -> io::Result<T> {
    require(
        path.symlink_metadata()?.is_file(),
        "expected a regular file",
    )?;
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_DOCUMENT + 1)
        .read_to_end(&mut bytes)?;
    require(
        bytes.len() as u64 <= MAX_DOCUMENT,
        "oversized deployment document",
    )?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn save(path: &Path, value: &impl Serialize) -> io::Result<()> {
    let body = serde_json::to_string(value)?;
    require(
        body.len() as u64 <= MAX_DOCUMENT,
        "oversized deployment document",
    )?;
    replace(path, &body, 0o600).map_err(Error::other)
}

fn optional<T: DeserializeOwned>(path: &Path) -> io::Result<Option<T>> {
    match read(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        result => result.map(Some),
    }
}

fn lock(path: &Path) -> io::Result<File> {
    let handle = File::options()
        .append(true)
        .create(true)
        .mode(0o600)
        .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
        .open(path)?;
    require(handle.metadata()?.is_file(), "invalid lock")?;
    handle.lock()?;
    Ok(handle)
}

// Every subscription holds a policy, so an absent one is a fault. The kind NotFound is
// left to a subscription that has no release yet.
fn policy(dir: &Path) -> io::Result<Policy> {
    read(&dir.join("policy.json"))
        .map_err(|error| Error::new(ErrorKind::InvalidData, format!("policy.json: {error}")))
}

fn selection(dir: &Path) -> io::Result<Selection> {
    Ok(optional(&dir.join("selection.json"))?.unwrap_or_default())
}

impl Desired {
    fn next(
        release: Release,
        current: Option<Self>,
        local: &Selection,
        record: &Publications,
    ) -> Self {
        let mut oldest = release.ready_at.clone();
        let seen = current.as_ref().map_or(0, |v| v.release.generation);
        if let Some(last) = record.distributed.as_ref().filter(|v| seen < v.generation) {
            oldest = oldest.min(last.ready_at.clone());
            if let Some(at) = record.missed_at(seen) {
                oldest = oldest.min(at.clone());
            }
        }
        let mut incompatible = None;
        if let Some(previous) = current {
            if local.exercised.as_ref() != Some(&previous.release) {
                oldest = oldest.min(previous.oldest);
                incompatible = previous.incompatible;
            }
        }
        Self {
            release,
            oldest,
            incompatible,
        }
    }
}

// A publisher may have stopped between the store write and this subscriber.
// Pin and inspect must see the obligation even before a worker repairs the file.
fn desired(root: &Path, dir: &Path, key: &Subscription, local: &Selection) -> io::Result<Desired> {
    let record = publications(root, &key.kit)?;
    let mut current = optional::<Desired>(&dir.join("desired.json"))?;
    if let Some(seen) = &current {
        seen.validate(key)?;
    }
    if let Some(latest) = &record.distributed {
        require(
            current.is_some() || *local == Selection::default(),
            "missing previous publication",
        )?;
        if current
            .as_ref()
            .is_none_or(|v| v.release.generation <= latest.generation && &v.release != latest)
        {
            if let Some(seen) = &current {
                latest.follows(&seen.release)?;
            }
            current = Some(Desired::next(latest.clone(), current, local, &record));
        }
    }
    let mut target = current.ok_or_else(|| Error::new(ErrorKind::NotFound, "no release"))?;
    if !target.release.compatible(key, &policy(dir)?)? {
        target.incompatible = Some(target.release.generation);
    }
    Ok(target)
}

// The release that the whole store was last given, which a new subscriber takes as well.
#[derive(Default, Deserialize, Serialize)]
struct Publications {
    distributed: Option<Release>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    missed: BTreeMap<u64, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unreadable_before: Option<u64>,
}

impl Publications {
    fn missed_at(&self, seen: u64) -> Option<&String> {
        self.missed.get(&seen).or_else(|| {
            self.unreadable_before
                .filter(|before| seen < *before)
                .and_then(|_| self.missed.get(&0))
        })
    }
}

// All subscribers still on a given target missed the same subsequent
// distributions. Keep one earliest clock per such generation. Zero covers
// unreadable targets. A later scan retires clocks no subscriber still needs.
fn missed(root: &Path, record: &mut Publications) -> io::Result<()> {
    let mut overdue = BTreeMap::new();
    let mut unreadable_before = None;
    if let Some(last) = &record.distributed {
        for entry in fs::read_dir(root.join("subscriptions"))? {
            let Ok(campaign) = entry?.file_name().into_string() else {
                continue;
            };
            let key = Subscription {
                campaign,
                kit: last.kit.clone(),
            };
            let Ok(dir) = key.dir(root) else { continue };
            let seen = match read::<Desired>(&dir.join("desired.json")) {
                Ok(t) if t.validate(&key).is_ok() => t.release.generation,
                _ => {
                    unreadable_before = Some(last.generation);
                    continue;
                }
            };
            if seen < last.generation {
                let at = record.missed_at(seen).unwrap_or(&last.ready_at);
                overdue.insert(seen, at.min(&last.ready_at).clone());
            }
        }
        if overdue.len() > MAX_CLOCKS {
            // One earliest clock stands for them all, as for unreadable targets. A
            // record above its bound would keep the release from every subscriber.
            overdue.clear();
            unreadable_before = Some(last.generation);
        }
        if unreadable_before.is_some() {
            // The lost target could still owe any earlier missed release.
            // A caller already on last or newer cannot owe this clock.
            let at = record.missed.values().min().unwrap_or(&last.ready_at);
            overdue.insert(0, at.min(&last.ready_at).clone());
        }
    }
    record.missed = overdue;
    record.unreadable_before = unreadable_before;
    Ok(())
}

fn publication_lock(root: &Path, kit: &str) -> io::Result<File> {
    lock(&root.join(format!("publication-{kit}.lock")))
}

fn publications(root: &Path, kit: &str) -> io::Result<Publications> {
    let path = root.join(format!("publication-{kit}.json"));
    let record = optional::<Publications>(&path)?.unwrap_or_default();
    if let Some(release) = &record.distributed {
        release.complete()?;
        require(release.kit == kit, "wrong kit in publication")?;
    }
    Ok(record)
}

// Hold the kit lock until each attempted subscriber write finishes. Save
// the release first so a retry or a subscriber scan repairs partial delivery.
fn record(root: &Path, release: &Release) -> io::Result<Publications> {
    let mut record = publications(root, &release.kit)?;
    if record.distributed.as_ref() == Some(release) {
        return Ok(record);
    }
    if let Some(previous) = &record.distributed {
        release.follows(previous)?;
    }
    missed(root, &mut record)?;
    record.distributed = Some(release.clone());
    save(
        &root.join(format!("publication-{}.json", release.kit)),
        &record,
    )?;
    Ok(record)
}

fn reconcile_target(
    root: &Path,
    dir: &Path,
    key: &Subscription,
    local: &Selection,
) -> io::Result<Desired> {
    let _writer = publication_lock(root, &key.kit)?;
    let target = desired(root, dir, key, local)?;
    let path = dir.join("desired.json");
    if optional::<Desired>(&path)?.is_none_or(|v| v.release != target.release) {
        save(&path, &target)?;
    }
    Ok(target)
}

/// Names `release`, which the store's `record` holds, as the target of one subscription. It waits for
/// no installation under way, and a clock that runs goes on. Every release covers the earlier checks.
fn publish(
    root: &Path,
    key: &Subscription,
    release: Release,
    record: &Publications,
) -> io::Result<bool> {
    let dir = key.dir(root)?;
    let policy = policy(&dir)?;
    let compatible = release.compatible(key, &policy)?;
    let path = dir.join("desired.json");
    let local = selection(&dir)?;
    let current = optional::<Desired>(&path)?;
    if let Some(previous) = &current {
        previous.validate(key)?;
        release.follows(&previous.release)?;
        if release == previous.release {
            return Ok(compatible && previous.incompatible != Some(release.generation));
        }
    } else {
        require(
            local == Selection::default(),
            "missing previous publication",
        )?;
    }

    let mut target = Desired::next(release, current, &local, record);
    if !compatible {
        target.incompatible = Some(target.release.generation);
    }
    save(&path, &target)?;
    Ok(compatible)
}

/// Whether a store takes a release with this description, for a publisher ahead of its publication.
pub fn admits(description: &[u8]) -> io::Result<()> {
    serde_json::from_slice::<Release>(description)?.complete()
}

/// The release last delivered to the whole store. Each later one keeps its checks.
#[derive(Clone, Debug, Default)]
pub struct Delivered {
    pub generation: u64,
    pub digest: String,
    pub checks: BTreeSet<String>,
}

pub fn delivered(root: &Path, kit: &str) -> io::Result<Option<Delivered>> {
    require(name(kit), "invalid kit name")?;
    let last = publications(root, kit)?.distributed;
    Ok(last.map(|r| Delivered {
        generation: r.generation,
        digest: r.digest,
        checks: r.checks,
    }))
}

/// Seal one build and publish to each local subscriber. Return failures per
/// subscription so a bad policy cannot prevent other campaigns from updating.
pub fn distribute(
    root: &Path,
    tree: &Path,
    file: &Path,
) -> io::Result<Vec<(Subscription, io::Result<()>)>> {
    trusted(root, false)?;
    let release: Release = read(file)?;
    release.enters()?;
    // The registry can hold this digest already. The caller still means the tree it names.
    require(
        bundle::digest(tree)? == release.digest,
        "bundle digest mismatch",
    )?;
    let subscriptions = root.join("subscriptions");
    trusted(&subscriptions, false)?;
    let registry = root.join("registry").join(&release.kit);
    keep(root, &registry, tree, &release.digest)?;
    let _writer = publication_lock(root, &release.kit)?;
    let published = record(root, &release)?;
    let mut outcomes = Vec::new();
    for entry in fs::read_dir(subscriptions)? {
        let entry = entry?;
        let campaign = entry
            .file_name()
            .into_string()
            .map_err(|_| Error::other("invalid campaign name"))?;
        let key = Subscription {
            campaign,
            kit: release.kit.clone(),
        };
        let result = (|| {
            key.validate()?;
            trusted(&entry.path(), false)?;
            match entry.path().join(&release.kit).symlink_metadata() {
                Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
                Err(e) => return Err(e),
                Ok(_) => {}
            }
            require(
                publish(root, &key, release.clone(), &published)?,
                "incompatible release",
            )?;
            Ok(true)
        })();
        if !matches!(result, Ok(false)) {
            outcomes.push((key, result.map(|_| ())));
        }
    }
    require(!outcomes.is_empty(), "no subscriptions for this kit")?;
    Ok(outcomes)
}

fn report(
    key: &Subscription,
    policy: &Policy,
    target: &Desired,
    local: &Selection,
) -> io::Result<Observation> {
    let fits = |release: &Release| release.compatible(key, policy);
    let number = |r: &Option<Release>| r.as_ref().map(|r| r.generation);
    let oldest = parse_rfc3339(&target.oldest).ok_or_else(|| Error::other("missing clock"))?;
    let late = oldest.elapsed().unwrap_or_default() >= DEADLINE;
    let current = local.active.as_ref() == Some(&target.release);
    if let Some(active) = &local.active {
        require(
            active.generation < target.release.generation || current,
            "active release conflicts with the target",
        )?;
    }
    let incompatible = target
        .incompatible
        .filter(|g| local.exercised.as_ref().is_none_or(|r| r.generation <= *g));
    Ok(Observation {
        subscription: key.clone(),
        activated_at: local.activated_at.clone(),
        exercised_at: local.exercised_at.clone(),
        desired: target.release.generation,

        installed: number(&local.installed),
        active: number(&local.active),
        previous: number(&local.previous),
        exercised: number(&local.exercised),
        exercised_digest: local.exercised.as_ref().map(|r| r.digest.clone()),
        exercised_checks: local
            .exercised
            .as_ref()
            .map(|r| r.checks.clone())
            .unwrap_or_default(),
        failed: local.failed,
        failure: local.failure.clone(),
        incompatible,
        misfit: target.release.misfit(policy),
        paused: !local.exercised.as_ref().map_or(Ok(false), fits)?,
        overdue: late && local.exercised.as_ref() != Some(&target.release),
        oldest: target.oldest.clone(),
    })
}

// Reads the records alone and hashes no tree.
fn survey(root: &Path, key: &Subscription) -> io::Result<(PathBuf, Selection, Observation)> {
    let dir = key.dir(root)?;
    let local = selection(&dir)?;
    let target = desired(root, &dir, key, &local)?;
    let observation = report(key, &policy(&dir)?, &target, &local)?;
    Ok((dir, local, observation))
}

pub fn inspect(root: &Path, key: &Subscription) -> io::Result<Observation> {
    let (dir, local, observation) = survey(root, key)?;
    if !observation.paused {
        verify_selection(root, &dir, key, local.exercised.as_ref())?;
    }
    Ok(observation)
}

/// Every subscription of the store by its records, in the order of their names. A
/// subscription that does not read keeps its own error beside the others.
pub fn status(root: &Path) -> io::Result<Vec<(Subscription, io::Result<Observation>)>> {
    trusted(root, false)?;
    let names = |dir: &Path| -> io::Result<Vec<String>> {
        let mut names = fs::read_dir(dir)?
            .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
            .collect::<io::Result<Vec<_>>>()?;
        names.sort_unstable();
        Ok(names)
    };
    let subscriptions = root.join("subscriptions");
    let mut all = Vec::new();
    for campaign in names(&subscriptions)? {
        let kits = match names(&subscriptions.join(&campaign)) {
            Ok(kits) => kits,
            Err(error) => {
                let kit = String::new();
                all.push((Subscription { campaign, kit }, Err(error)));
                continue;
            }
        };
        for kit in kits {
            let key = Subscription {
                campaign: campaign.clone(),
                kit,
            };
            let seen = survey(root, &key).map(|(_, _, observation)| observation);
            all.push((key, seen));
        }
    }
    Ok(all)
}

#[derive(Serialize)]
pub struct PinnedRelease {
    pub tree: PathBuf,
    pub generation: u64,
    pub digest: String,
}

/// Take the generation and path of the last release that passed its exercise, even if
/// a later generation reuses the tree. A newer release that is late, incompatible,
/// failed or under its exercise leaves this answer as it is.
pub fn pin(root: &Path, key: &Subscription) -> io::Result<PinnedRelease> {
    let (dir, local, observation) = survey(root, key)?;
    require(
        !observation.paused,
        "no release that passed its exercise fits the policy",
    )?;
    verify_selection(root, &dir, key, local.exercised.as_ref())
}

// An earlier cleanup or a change on disk can leave a copy that no install accepts.
fn discard_damaged(root: &Path, place: &Path, digest: &str) -> io::Result<()> {
    let tree = place.join(digest);
    if tree.symlink_metadata().is_ok() && bundle::verify(&tree, digest).is_err() {
        clean::set_aside(root, &tree)?;
    }
    Ok(())
}

/// Restores the sealed tree of the release in use from the store's other copy where a byte or a
/// mode of it has changed. Until then each start falls back to the campaign's own program.
pub fn repair(root: &Path, key: &Subscription) -> io::Result<bool> {
    let dir = key.dir(root)?;
    let _writer = lock(&dir.join("installation.lock"))?;
    let Some(release) = selection(&dir)?.exercised else {
        return Ok(false);
    };
    let cache = root.join("releases");
    let tree = cache.join(&release.digest);
    if bundle::verify(&tree, &release.digest).is_ok() {
        return Ok(false);
    }
    let source = root.join("registry").join(&key.kit).join(&release.digest);
    if bundle::digest(&source)? != release.digest {
        return Err(Error::other(
            "both copies of the release in use have changed",
        ));
    }
    // The new copy stands ahead of the exchange, so a job that reads the tree finds one at each moment.
    let fresh = root.join("fresh");
    discard_damaged(root, &fresh, &release.digest)?;
    let copy = bundle::prepare(&source, &fresh, &release.digest)?;
    clean::exchange(root, &copy, &tree)?;
    Ok(true)
}

fn verify_selection(
    root: &Path,
    dir: &Path,
    key: &Subscription,
    release: Option<&Release>,
) -> io::Result<PinnedRelease> {
    let release = release.ok_or_else(|| Error::other("no exercised release"))?;
    release.validate(key, &policy(dir)?)?;
    let tree = root.join("releases").join(&release.digest);
    bundle::verify(&tree, &release.digest)?;
    Ok(PinnedRelease {
        tree,
        generation: release.generation,
        digest: release.digest.clone(),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proof {
    subscription: Subscription,
    generation: u64,
    loaded: String,
    passed: BTreeSet<String>,
}

/// The numbered directories of the checks, the newest last.
fn attempts(checks: &Path) -> io::Result<Vec<(u64, PathBuf)>> {
    let entries = match fs::read_dir(checks) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut found = Vec::new();
    for entry in entries {
        let path = entry?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if let Some(n) = name.strip_prefix("attempt-").and_then(|n| n.parse().ok()) {
            found.push((n, path));
        }
    }
    found.sort_unstable();
    Ok(found)
}

fn request(tree: &Path, key: &Subscription, release: &Release) -> String {
    let request = serde_json::json!({
        "subscription": key,
        "generation": release.generation,
        "tree": tree,
        "checks": release.checks,
        "purpose": "exercise",
    });
    request.to_string()
}

fn passed(
    dir: &Path,
    tree: &Path,
    key: &Subscription,
    release: &Release,
    evidence: Result<PathBuf, probe::Failed>,
) -> io::Result<()> {
    let evidence = evidence.map_err(|failed| {
        let kind = match failed.slow {
            true => ErrorKind::TimedOut,
            false => ErrorKind::Other,
        };
        Error::new(kind, format!("kit exercise failed: {}", failed.why))
    })?;
    let proof: Proof = read(&evidence)?;
    bundle::verify(tree, &release.digest)?;
    sync(Durable::File {
        path: &evidence,
        handle: None,
    })
    .map_err(Error::other)?;
    sync(Durable::Directories {
        from: evidence.parent().unwrap(),
        upto: dir,
    })
    .map_err(Error::other)?;
    require(
        proof.subscription == *key
            && proof.generation == release.generation
            && proof.loaded == release.digest
            && proof.passed == release.checks,
        "kit exercise did not cover this selection",
    )
}

/// The publisher's tree of the release that this subscription takes next, also ahead of its checks.
pub fn awaited(root: &Path, key: &Subscription) -> Option<PathBuf> {
    let dir = key.dir(root).ok()?;
    let next: Desired = optional(&dir.join("desired.json")).ok()??;
    let tree = root.join("registry").join(&key.kit);
    let tree = tree.join(&next.release.digest);
    tree.is_dir().then_some(tree)
}

fn exercise(
    dir: &Path,
    tree: &Path,
    verify: &Path,
    key: &Subscription,
    release: &Release,
    limit: Duration,
) -> io::Result<()> {
    let request = request(tree, key, release);
    let evidence = probe::run(verify, &request, &dir.join("checks"), limit);
    passed(dir, tree, key, release, evidence)
}

/// Keeps a verified copy of TREE in CACHE under the name DIGEST. A damaged one there gives way.
pub fn keep(root: &Path, cache: &Path, tree: &Path, digest: &str) -> io::Result<()> {
    discard_damaged(root, cache, digest)?;
    bundle::prepare(tree, cache, digest).map(|_| ())
}

/// Runs the checks of the release in FILE in TREE for a subscription that goes on with what it has. No record of it changes. A release that is made for
/// other campaigns is `Unsupported`, and none of its checks ran then.
pub fn try_out(
    root: &Path,
    verify: &Path,
    key: &Subscription,
    file: &Path,
    tree: &Path,
    limit: Duration,
) -> io::Result<()> {
    validate_worker(root, verify)?;
    let release: Release = read(file)?;
    release.enters()?;
    let dir = key.dir(root)?;
    let _writer = lock(&dir.join("installation.lock"))?;
    if let Some(why) = release.misfit(&policy(&dir)?) {
        return Err(Error::new(ErrorKind::Unsupported, why));
    }
    release.validate(key, &policy(&dir)?)?;
    exercise(&dir, tree, verify, key, &release, limit)
}

/// One serialized pass. Publications use a different lock, so the current activation can finish
/// while newer generations arrive. The pass exercises and activates a release only if `may(release.generation)` returns true. The count of
/// failed attempts begins anew behind `since`, the time at which the caller last changed what a release has to pass.
/// `limit` holds for all checks of one release together.
pub fn reconcile(
    root: &Path,
    verify: &Path,
    key: &Subscription,
    word: (&str, Duration),
    may: impl Fn(u64) -> bool,
) -> io::Result<Observation> {
    match begin(root, verify, key, word, Exercise::Alone, may)? {
        Step::Still(seen) => Ok(*seen),
        Step::Runs(begun) => begun.end(),
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Exercise {
    Beside,
    Alone,
}

pub enum Step {
    Still(Box<Observation>),
    Runs(Box<Begun>),
}

pub struct Begun {
    root: PathBuf,
    dir: PathBuf,
    tree: PathBuf,
    key: Subscription,
    release: Release,
    run: Result<probe::Run, probe::Failed>,
    how: Exercise,
    before: Selection,
    local: Selection,
    _writer: File,
}

/// `begin` returns `Step::Still` with the observation or `Step::Runs` after attempting to start the verifier. Call `Begun::end` on the latter to
/// finish reconciliation.
pub fn begin(
    root: &Path,
    verify: &Path,
    key: &Subscription,
    (since, limit): (&str, Duration),
    how: Exercise,
    may: impl Fn(u64) -> bool,
) -> io::Result<Step> {
    validate_worker(root, verify)?;
    let dir = key.dir(root)?;
    let writer = lock(&dir.join("installation.lock"))?;
    let still = |seen| Ok(Step::Still(Box::new(seen)));
    let path = dir.join("selection.json");
    let mut local = selection(&dir)?;
    local.failure = local.failure.filter(|f| f.at.as_str() >= since);
    let target = reconcile_target(root, &dir, key, &local)?;
    let mut resumed = local.active != local.exercised;
    let mut release = if resumed {
        local
            .active
            .clone()
            .ok_or_else(|| Error::other("missing selection"))?
    } else {
        target.release.clone()
    };
    require(
        release.generation <= target.release.generation
            && (release.generation != target.release.generation || release == target.release)
            && local
                .exercised
                .as_ref()
                .is_none_or(|old| old.generation < release.generation || old == &release),
        "selection and target do not agree",
    )?;
    let policy = policy(&dir)?;
    let interrupted = local.failure.as_ref().is_some_and(|f| {
        f.interrupted && f.generation == release.generation && f.attempts >= INTERRUPTED_TRIES
    });
    let spent = resumed
        && release.generation < target.release.generation
        && target.incompatible != Some(target.release.generation)
        && may(target.release.generation)
        && (interrupted || !may(release.generation));
    let forbidden = resumed && !release.compatible(key, &policy)?;
    if forbidden || spent {
        // Policy changed while the exercise was interrupted, or the exercise has ended its caller
        // that often while a newer release fits. Roll back before trying its successor.
        if forbidden {
            local.fail(release.generation, "the policy changed during its exercise");
        }
        local.active.clone_from(&local.exercised);
        local.activated_at = None;
        save(&path, &local)?;
        resumed = false;
        release.clone_from(&target.release);
    }
    if !resumed {
        if target.incompatible == Some(target.release.generation) {
            return still(report(key, &policy, &target, &local)?);
        }
        release.validate(key, &policy)?;
    }
    let settled = local.exercised.as_ref() == Some(&release);
    if !settled && !may(release.generation) {
        return still(report(key, &policy, &target, &local)?);
    }

    let cache = root.join("releases");
    // An idle pass comes every scan for each subscription. Each pin hashes the tree
    // ahead of a job, so the idle pass looks only for its presence.
    if settled && cache.join(&release.digest).is_dir() {
        return still(report(key, &policy, &target, &local)?);
    }
    let source = root.join("registry").join(&key.kit).join(&release.digest);
    if !settled {
        discard_damaged(root, &cache, &release.digest)?;
    }
    let prepared = bundle::prepare(&source, &cache, &release.digest)
        .and_then(|tree| start::lease(root, &release.digest).map(|_| tree));
    let tree = match prepared {
        Ok(tree) => tree,
        // Each pin checks the tree of a settled release itself, and its record holds.
        Err(error) if settled || how == Exercise::Beside => return Err(error),
        Err(error) => {
            local.fail(release.generation, &error.to_string());
            if resumed {
                local.active.clone_from(&local.exercised);
                local.activated_at = None;
            }
            save(&path, &local)?;
            return Err(error);
        }
    };
    if settled {
        return still(report(key, &policy, &target, &local)?);
    }
    let before = local.clone();
    if !resumed {
        local.installed = Some(release.clone());
        save(&path, &local)?;
        local.active = Some(release.clone());
        local.activated_at = Some(rfc3339(SystemTime::now()));
        save(&path, &local)?;
    }
    // A crash while the probe runs leaves an unconfirmed selection. The
    // next pass retries it first if policy still permits it. The record counts the attempt ahead
    // of it, so an exercise that ends its own caller is no free retry.
    local.fail(
        release.generation,
        "its exercise has begun and has not ended",
    );
    if let Some(failure) = &mut local.failure {
        failure.interrupted = true;
    }
    save(&path, &local)?;
    let request = request(&tree, key, &release);
    let run = probe::start(verify, &request, &dir.join("checks"), limit);
    Ok(Step::Runs(Box::new(Begun {
        root: root.to_owned(),
        dir,
        tree,
        key: key.clone(),
        release,
        run,
        how,
        before,
        local,
        _writer: writer,
    })))
}

impl Begun {
    pub fn end(self) -> io::Result<Observation> {
        let (path, key, release) = (self.dir.join("selection.json"), &self.key, self.release);
        let (before, mut local) = (self.before, self.local);
        let evidence = self.run.and_then(probe::end);
        if let Err(error) = passed(&self.dir, &self.tree, key, &release, evidence) {
            if self.how == Exercise::Beside {
                save(&path, &before)?;
                return Err(error);
            }
            local.active.clone_from(&local.exercised);
            local.activated_at = None;
            let before = before.failure;
            let slow = before
                .as_ref()
                .filter(|f| f.generation == release.generation);
            let slow = slow.map_or(0, |failure| failure.slow);
            local.failure = before;
            local.fail(release.generation, &error.to_string());
            if let (Some(failure), ErrorKind::TimedOut) = (&mut local.failure, error.kind()) {
                failure.slow = slow.saturating_add(1);
            }
            save(&path, &local)?;
            return Err(error);
        }
        if local.exercised.as_ref() != Some(&release) {
            local.previous = local.exercised.take();
        }
        local.exercised = Some(release);
        local.exercised_at = Some(rfc3339(SystemTime::now()));
        local.failed = None;
        local.failure = None;
        save(&path, &local)?;
        inspect(&self.root, key)
    }
}

#[cfg(test)]
mod tests;
