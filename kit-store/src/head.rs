//! The head of a channel is one signed text that says what is in force: for each kit the release that
//! stands, and the one on trial with the hosts that may take it. A host that has seen a head takes
//! nothing without a valid one. The publisher moves a release on once every host of its stage has used
//! it in ordinary work, and takes it back where one of them has not.

use crate::channel::{turn, Channel, Parcel, Release, When};
use crate::durable::sha256;
use crate::files::{self, At, Res};
use crate::host::{Config, Top, SELF};
use crate::text::{parse_rfc3339, rfc3339};
use crate::trial::{Trial, Verdict};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const HEAD: &str = "head.json";
/// A writer of the channel can hold a host on an old head for this long.
const LASTS: Duration = Duration::from_secs(72 * 3600);
/// How old a head is when the publisher signs it anew.
const RENEW: Duration = Duration::from_secs(3600);
/// The word of a stage for every host that has the kit.
pub const ALL: &str = "*";
/// The least ordinary uses at each host of a stage. The store's own are its passes.
const USES: u64 = 5;
const PASSES: u64 = 10;
/// `REST` sets the default rest of a trial in minutes.
const REST: u64 = 60;
/// The holder of a stolen key can sign a head of the greatest number, and none could follow it. So a change of a stolen key
/// counts no serial from here on.
pub const GREATEST: u64 = 1 << 62;

/// The time ahead of a head's end at which the fleet warns.
const SOON: Duration = Duration::from_secs(12 * 3600);

/// `FORM` is the greatest head form for which this build reads all kit rows.
pub const FORM: u64 = 1;

/// When `needs` exceeds `FORM`, `parsed` retains only kit rows keyed by `SELF` and sets `unknown` to `Some("needs")`.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Head {
    pub serial: u64,
    pub at: String,
    pub expires: String,
    pub source: String,
    pub kits: BTreeMap<String, Row>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frozen: Option<Frozen>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub needs: u64,
    #[serde(skip)]
    unknown: Option<String>,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

fn parsed(mut value: Value) -> Res<Head> {
    let needs = value.get("needs").and_then(Value::as_u64).unwrap_or(0);
    let kits = value.get_mut("kits").and_then(Value::as_object_mut);
    if let Some(kits) = kits.filter(|_| needs > FORM) {
        kits.retain(|kit, _| kit == SELF);
    }
    let mut head: Head = serde_json::from_value(value.clone()).at("the channel's head")?;
    head.unknown = match needs > FORM {
        true => Some("needs".into()),
        false => lost(&value, &serde_json::to_value(&head).at("head")?),
    };
    Ok(head)
}

/// `lost` follows matching object keys recursively and returns the name of the first non-null field missing from `read`.
fn lost(given: &Value, read: &Value) -> Option<String> {
    let mut fields = given.as_object()?.iter();
    fields.find_map(|(name, value)| match read.get(name) {
        Some(read) => lost(value, read),
        None => (!value.is_null()).then(|| name.clone()),
    })
}

fn known(head: Option<Head>) -> Res<Option<Head>> {
    match head.as_ref().and_then(|head| head.unknown.as_ref()) {
        Some(field) => Err(format!(
            "a later build of this program signed the channel's head, and this one does not know its field `{field}`. \
             Use the later one"
        )),
        None => Ok(head),
    }
}

impl Head {
    /// When the freeze covers `kit`, the refusal directs the publisher to `lift` the freeze and refreeze the other
    /// covered kits before shipping `kit`.
    pub fn refusal(&self, kit: &str) -> Option<String> {
        let frozen = self.frozen.as_ref().filter(|frozen| frozen.covers(kit))?;
        let all = frozen.kits.contains(ALL);
        let covered = self.kits.keys().filter(|_| all).chain(&frozen.kits);
        let others: BTreeSet<_> = covered
            .filter(|name| *name != kit && *name != ALL)
            .collect();
        let again: String = others.iter().map(|name| format!(" {name}")).collect();
        let again = match again.is_empty() {
            true => again,
            false => format!(", `freeze`{again} again"),
        };
        let frozen = frozen.sentence();
        Some(format!(
            "{frozen}. `lift` that first{again}, and then ship this one"
        ))
    }
}

/// The kits of which no host takes anything that it does not run already.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct Frozen {
    pub kits: BTreeSet<String>,
    pub at: String,
    pub why: String,
}

impl Frozen {
    pub fn covers(&self, kit: &str) -> bool {
        self.kits.contains(ALL) || self.kits.contains(kit)
    }

    pub fn sentence(&self) -> String {
        format!(
            "frozen since {} for {}: {}",
            self.at,
            names(&self.kits),
            self.why
        )
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Named {
    pub generation: u64,
    pub digest: String,
}

impl Named {
    pub fn of(release: &Release) -> Named {
        Named {
            generation: release.generation,
            digest: release.digest.clone(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Row {
    /// The last release that passed its last stage. A new kit has none.
    pub stands: Option<Named>,
    #[serde(default)]
    pub staged: Option<Staged>,
    /// The way back from the last release that was stopped.
    #[serde(default)]
    pub back: Option<Back>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Staged {
    pub release: Named,
    /// The hosts of every stage so far.
    pub hosts: BTreeSet<String>,
    pub then: Vec<BTreeSet<String>>,
    pub since: String,
    pub uses: u64,
    /// The minutes for which the files of a join that counts no use stand without a fault.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Back {
    /// The release that stands, under a number above the stopped one.
    pub generation: u64,
    pub of: u64,
    pub at: String,
    pub why: String,
}

/// The releases that the last stop keeps back: each one above `above`, up to `of`.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct Stopped {
    above: u64,
    of: u64,
    at: String,
    why: String,
}

impl Stopped {
    pub fn covers(&self, release: u64) -> bool {
        self.above < release && release <= self.of
    }

    fn sentence(&self, has: u64) -> String {
        let Stopped { of, at, why, .. } = self;
        let earlier = match self.covers(has) && has < *of {
            true => format!("Release {has} gave way to release {of}. "),
            false => String::new(),
        };
        format!("{earlier}Release {of} was stopped at {at}: {why}")
    }
}

/// What a host takes now. BACK is the stopped release that it leaves.
pub struct Want {
    pub release: Named,
    pub back: Option<u64>,
}

impl Staged {
    pub fn lists(&self, host: &str) -> bool {
        self.hosts.contains(ALL) || self.hosts.contains(host)
    }
}

impl Row {
    pub fn stands_at(&self) -> u64 {
        self.stands.as_ref().map_or(0, |named| named.generation)
    }

    /// Whether RELEASE has passed its last stage, or is the way back from one that did not.
    pub fn stood(&self, release: u64) -> bool {
        let back = self.back.as_ref().map(|back| back.generation);
        release <= self.stands_at() || back == Some(release)
    }

    /// The last release that any host was given, and whether it was stopped.
    pub fn last(&self) -> (Option<u64>, bool) {
        match (&self.staged, &self.back) {
            (Some(staged), _) => (Some(staged.release.generation), false),
            (None, Some(back)) => (Some(back.of), true),
            _ => (self.stands.as_ref().map(|named| named.generation), false),
        }
    }

    /// Each release that a host or a later call reads by its number, with its tree where the head names that.
    pub fn names(&self) -> Vec<(u64, Option<String>)> {
        let stands = self.stands.as_ref().map(|named| named.digest.clone());
        let mut all: Vec<_> = (self.stands.iter())
            .chain(self.staged.iter().map(|staged| &staged.release))
            .map(|named| (named.generation, Some(named.digest.clone())))
            .collect();
        if let Some(back) = &self.back {
            all.push((back.of, None));
            if back.generation != back.of {
                all.push((back.generation, stands));
            }
        }
        all
    }

    /// What HOST takes, which has release HAS of this kit.
    pub fn wants(&self, host: &str, has: u64) -> Option<Want> {
        let staged = self.staged.as_ref().filter(|staged| staged.lists(host));
        let named = staged
            .map(|staged| &staged.release)
            .or(self.stands.as_ref());
        if let Some(named) = named.filter(|named| named.generation > has) {
            return Some(Want {
                release: named.clone(),
                back: None,
            });
        }
        let back = self.back.as_ref();
        let back = back.filter(|back| self.stands_at() < has && has < back.generation)?;
        Some(Want {
            release: Named {
                generation: back.generation,
                digest: self.stands.as_ref()?.digest.clone(),
            },
            back: Some(back.of),
        })
    }

    pub fn stopped(&self) -> Option<Stopped> {
        self.back.as_ref().map(|back| Stopped {
            above: self.stands_at(),
            of: back.of,
            at: back.at.clone(),
            why: back.why.clone(),
        })
    }

    /// Why a host with release HAS has another one than the head names for every host.
    pub fn sentence(&self, has: u64) -> Option<String> {
        let (back, stopped) = (self.back.as_ref()?, self.stopped()?);
        let known = stopped.covers(has) || (back.of..=back.generation).contains(&has);
        known.then(|| stopped.sentence(has))
    }
}

/// What is in force for this host at one pass.
pub struct Force {
    /// None: the channel has no head, and this host has seen none.
    pub head: Res<Option<Head>>,
    /// The freeze of the last valid head. It holds where no head reads now, so nobody lifts it by removing one.
    pub frozen: Option<Frozen>,
    /// The form that the last valid head needs.
    needs: u64,
}

impl Force {
    pub fn of(top: &Top, config: &Config) -> Force {
        let (mut verified, mut needs) = (None, None);
        let head = of(top, config, &mut verified, &mut needs);
        Force {
            head,
            frozen: verified.or_else(|| frozen(top)),
            needs: needs.unwrap_or_else(|| needed(top)),
        }
    }

    /// Whether the last valid head is for a later build, which alone reads its row of KIT.
    pub fn hides(&self, kit: &str) -> bool {
        self.needs > FORM && kit != SELF
    }

    /// Whether this host takes and lays nothing new of KIT.
    pub fn holds(&self, kit: &str) -> bool {
        self.hides(kit) || (self.frozen.as_ref()).is_some_and(|frozen| frozen.covers(kit))
    }
}

fn of(
    top: &Top,
    config: &Config,
    verified: &mut Option<Frozen>,
    needs: &mut Option<u64>,
) -> Res<Option<Head>> {
    let least = seen(top, config)?;
    let Some((head, _)) = read(&config.channel, &top.scratch())? else {
        return match least {
            0 => Ok(None),
            _ => Err(format!(
                "the channel has no head, and this host has seen its head {least}"
            )),
        };
    };
    if head.serial < least {
        return Err(format!(
            "the channel shows its head {}, and this host has seen its head {least}",
            head.serial
        ));
    }
    if parse_rfc3339(&head.expires).is_none_or(|end| end <= SystemTime::now()) {
        return Err(format!(
            "the channel's head {} ended at {}",
            head.serial, head.expires
        ));
    }
    // `verified` and `needs` hold for this pass even if a save below fails.
    verified.clone_from(&head.frozen);
    *needs = Some(head.needs);
    let last = (head.needs > FORM).then_some(head.needs);
    if last.is_some() && files::optional(&needs_at(top)) != Ok(last) {
        files::save(&needs_at(top), &head.needs)?;
    }
    let held = head.frozen.clone().map(|frozen| Held {
        serial: head.serial,
        frozen,
    });
    if held.is_some() && files::optional(&frozen_at(top)).as_ref() != Ok(&held) {
        files::save(&frozen_at(top), &held)?;
    }
    if files::optional(&seen_at(top)) != Ok(Some(head.serial)) {
        files::save(&seen_at(top), &head.serial)?;
    }
    if held.is_none() {
        files::remove(&frozen_at(top))?;
    }
    if last.is_none() {
        files::remove(&needs_at(top))?;
    }
    Ok(Some(head))
}

/// `serial` sets a lower bound on the head's serial even if the process stops before saving `seen_at`.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
struct Held {
    serial: u64,
    frozen: Frozen,
}

fn needs_at(top: &Top) -> PathBuf {
    top.at("joins").join("needs")
}

// A file that does not read counts as the word of a later build.
fn needed(top: &Top) -> u64 {
    files::optional(&needs_at(top)).map_or(u64::MAX, Option::unwrap_or_default)
}

fn frozen_at(top: &Top) -> PathBuf {
    top.at("joins").join("frozen")
}

pub fn frozen(top: &Top) -> Option<Frozen> {
    let held = files::optional::<Held>(&frozen_at(top));
    let held = held.map(|held| held.map(|held| held.frozen));
    held.unwrap_or_else(|why| {
        Some(Frozen {
            kits: BTreeSet::from([ALL.to_owned()]),
            at: "an unknown time".into(),
            why,
        })
    })
}

/// It stands beside the records of the joins, where an earlier build of the store reads only `.json` and
/// a removal takes it along.
fn seen_at(top: &Top) -> PathBuf {
    top.at("joins").join("head")
}

/// The greatest serial that this host has seen, or the least one that its setup gave.
pub fn seen(top: &Top, config: &Config) -> Res<u64> {
    let seen: Option<u64> = files::optional(&seen_at(top))?;
    let held = files::optional::<Held>(&frozen_at(top)).ok().flatten();
    let held = held.map_or(0, |held| held.serial);
    Ok(seen.unwrap_or(0).max(held).max(config.least))
}

pub fn read(channel: &Channel, scratch: &Path) -> Res<Option<(Head, String)>> {
    match shown(channel, scratch)? {
        Some((head, version)) => Ok(Some((head?, version))),
        None => Ok(None),
    }
}

/// The outer result reports retrieval errors. When the inner result is `Err`, `over` still uses the accompanying version
/// for `When::Still`.
fn shown(channel: &Channel, scratch: &Path) -> Res<Option<(Res<Head>, String)>> {
    let seen = channel.seen::<Value>(HEAD, "the channel's head", scratch)?;
    let of_this = |head: Head| match head.source == channel.source {
        true => Ok(head),
        false => Err(format!("the channel's head was signed for {}", head.source)),
    };
    Ok(seen.map(|(head, version)| (head.and_then(parsed).and_then(of_this), version)))
}

fn over(shown: &Option<(Res<Head>, String)>) -> When {
    let version = shown.as_ref().map(|(_, version)| version.clone());
    version.map_or(When::Absent, When::Still)
}

// If a channel writer restores an older head, the publisher uses its saved head as the signing baseline.
// Several channels can share the second name, so a head under it counts where its source is this channel.
fn copies_at(channel: &Channel, key: &Path) -> Res<[PathBuf; 2]> {
    let plain = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
    let name = key.file_name().unwrap_or_default().to_string_lossy();
    let shared: String = channel.source.chars().map(plain).collect();
    let (_, sum) = sha256(channel.source.as_bytes()).at(&channel.source)?;
    Ok(
        [format!("{name}.head.{sum}"), format!("{name}.head{shared}")]
            .map(|name| key.with_file_name(name)),
    )
}

/// The last head that the publisher signed for CHANNEL.
fn saved(channel: &Channel, key: &Path) -> Res<Option<Head>> {
    let [own, shared] = copies_at(channel, key)?;
    let read = |file| files::optional::<Value>(file)?.map(parsed).transpose();
    let head: Option<Head> = read(&own)?;
    if let Some(head) = head.as_ref().filter(|head| head.source != channel.source) {
        return Err(format!("{}: it is of {}", own.display(), head.source));
    }
    let shared = match read(&shared) {
        Err(why) if head.is_none() => return Err(why),
        shared => shared.ok().flatten(),
    };
    let shared = shared.filter(|head| head.source == channel.source);
    Ok(head
        .into_iter()
        .chain(shared)
        .max_by_key(|head| head.serial))
}

/// The last head that the publisher signed, and how a write of the next one replaces what the channel shows.
pub fn current(channel: &Channel, key: &Path, scratch: &Path) -> Res<(Option<Head>, When)> {
    let shown = shown(channel, scratch)?;
    crate::rotate::stands(channel, scratch)?;
    let own = saved(channel, key)?;
    let when = over(&shown);
    let shown = match shown {
        Some((Err(why), _)) if own.is_none() => return Err(why),
        shown => shown.and_then(|(head, _)| head.ok()),
    };
    let head = own.into_iter().chain(shown).max_by_key(|head| head.serial);
    Ok((known(head)?, when))
}

/// The head that goes over from the first of KEYS to the second, with the greatest serial that anyone has seen. LEAST is
/// what the hosts have reported of that. Where the first key is STOLEN, a head by it in the channel counts for its
/// serial alone, and the publisher's own copy says what is in force.
pub fn handed(
    keys: [(&Channel, &Path); 2],
    stolen: bool,
    least: u64,
    scratch: &Path,
) -> Res<(Option<Head>, When)> {
    let [(old, key), (new, new_key)] = keys;
    let (by_new, by_old) = (saved(new, new_key)?, saved(old, key)?);
    let mut seen = shown(new, scratch)?;
    let changed = !matches!(seen, Some((Err(_), _)));
    if !changed {
        seen = shown(old, scratch)?;
    }
    let over = over(&seen);
    let shown = match seen {
        Some((Err(why), _)) if by_new.is_none() && by_old.is_none() => return Err(why),
        seen => seen.and_then(|(head, _)| head.ok()),
    };
    let all = [by_new.clone(), by_old.clone(), shown.clone()];
    let serials = all.iter().flatten().map(|head| head.serial);
    let serials = serials.filter(|serial| *serial < GREATEST);
    let serial = serials.fold(least, u64::max);
    let newest = |heads: &[Option<Head>]| {
        let heads = heads.iter().flatten();
        heads.max_by_key(|head| head.serial).cloned()
    };
    let head = match stolen {
        false => newest(&all),
        true => {
            if !changed && shown.is_some() && by_new.is_none() && by_old.is_none() {
                return Err(format!(
                    "it shows a head, and no copy of the last one lies beside {}. Bring the copy there, or remove \
                     head.json from the channel where the publisher signed none",
                    key.display()
                ));
            }
            newest(&[by_new, shown.filter(|_| changed)]).or(by_old)
        }
    };
    let head = known(head)?.map(|head| Head { serial, ..head });
    Ok((head, over))
}

/// A call can save the publisher's copy of `head` and end before the channel shows it.
pub fn shows(channel: &Channel, head: &Head, scratch: &Path) -> bool {
    let shown = read(channel, scratch).ok().flatten();
    shown.is_some_and(|(shown, _)| shown.serial == head.serial)
}

/// Signs HEAD under the next serial and lays it in the channel. The publisher's copy goes first, so the next
/// call goes on from here where this one ends before the channel has it.
pub fn sign(channel: &Channel, key: &Path, head: &mut Head, over: When, scratch: &Path) -> Res<()> {
    let now = SystemTime::now();
    head.serial += 1;
    head.at = rfc3339(now);
    head.expires = rfc3339(now + LASTS);
    head.source.clone_from(&channel.source);
    let file = scratch.join("head.new");
    channel.seal(key, head, &file).at("head")?;
    files::save(&copies_at(channel, key)?[0], head)?;
    if !channel.put(&file, HEAD, over)? {
        return Err("another call changed the channel's head meanwhile. Run this one again".into());
    }
    Ok(())
}

/// Signs each channel's head, the first one among them. Each of KITS that it does not name yet stands at
/// its newest release from now on.
pub fn begin(channels: &[Channel], key: &Path, kits: &[&str], scratch: &Path) -> Res<Vec<String>> {
    let _turn = turn(key)?;
    let mut said = Vec::new();
    for channel in channels {
        let (head, over) = current(channel, key, scratch)?;
        let mut head = head.unwrap_or_default();
        for kit in kits
            .iter()
            .filter(|kit| !head.kits.contains_key(**kit))
            .collect::<Vec<_>>()
        {
            let newest = channel.newest(kit, scratch)?;
            let newest =
                newest.ok_or_else(|| format!("{}: no release of {kit}", channel.source))?;
            let stands = Named::of(&newest.release);
            channel.numbered(kit, &stands, scratch)?;
            let row = Row {
                stands: Some(stands),
                ..Row::default()
            };
            head.kits.insert((*kit).to_owned(), row);
        }
        sign(channel, key, &mut head, over, scratch)?;
        said.push(format!(
            "{}: head {} holds until {}",
            channel.source, head.serial, head.expires
        ));
    }
    Ok(said)
}

/// The hosts that take a release one stage behind the other.
#[derive(Default)]
pub struct Plan {
    pub stages: Vec<BTreeSet<String>>,
    pub uses: u64,
    pub rest: Option<u64>,
    pub urgent: Option<String>,
}

/// One channel as a call finds it.
struct Seen {
    head: Option<Head>,
    reports: Vec<Res<Value>>,
    /// `judge` uses these parcels to match releases across channels.
    parcels: BTreeMap<(String, u64), Parcel>,
    removed: BTreeSet<String>,
}

fn look(channel: &Channel, scratch: &Path) -> Res<Seen> {
    let mut reports = channel.reports(scratch)?;
    // A host whose store was removed takes nothing and holds no stage.
    let mut removed = BTreeSet::new();
    reports.retain(|report| {
        let gone = report.as_ref().ok();
        let gone = gone.filter(|report| report["removed"].is_string());
        removed.extend(gone.map(|report| host_of(report).to_owned()));
        gone.is_none()
    });
    let head = read(channel, scratch)?.map(|(head, _)| head);
    Ok(Seen {
        head,
        reports,
        parcels: BTreeMap::new(),
        removed,
    })
}

/// `look_at_all` reads the parcels of each kit that a channel shows on trial. `judge` compares the shipments of two channels by them.
fn look_at_all(channels: &[Channel], scratch: &Path) -> Vec<Res<Seen>> {
    let look = |channel| look(channel, scratch);
    let mut all: Vec<_> = channels.iter().map(look).collect();
    let heads = all.iter().flatten().filter_map(|seen| seen.head.as_ref());
    let staged = heads.flat_map(|head| &head.kits);
    let staged = staged.filter(|(_, row)| channels.len() > 1 && row.staged.is_some());
    let staged: BTreeSet<_> = staged.map(|(kit, _)| kit.clone()).collect();
    for (channel, seen) in channels.iter().zip(&mut all) {
        let Ok(seen) = seen else { continue };
        let kits = seen.head.iter().flat_map(|head| &head.kits);
        for (kit, row) in kits.filter(|(kit, _)| staged.contains(*kit)) {
            let staged = row.staged.as_ref().map(|staged| staged.release.generation);
            let stands = row.stands.as_ref().map(|named| named.generation);
            let stopped = row.back.as_ref().map(|back| back.of);
            for n in [staged, stands, stopped].into_iter().flatten() {
                let object = format!("releases/{n}");
                if let Ok(Some((parcel, _))) = channel.parcel(kit, &object, scratch) {
                    seen.parcels.insert((kit.clone(), n), parcel);
                }
            }
        }
    }
    all
}

fn host_of(report: &Value) -> &str {
    report["host"].as_str().unwrap_or_default()
}

fn has_kit(report: &Value, kit: &str) -> bool {
    let rows = |name: &str| report[name].as_array().into_iter().flatten();
    // An earlier build reports the kits by their releases alone.
    rows("kits").any(|name| name == kit)
        || rows("campaigns").any(|row| row["subscription"]["kit"] == kit)
}

/// A report younger than `LASTS` that omits `frozen` blocks an explicit `--rest` and defers the default.
fn knows_no_rest(report: &Value) -> bool {
    report.get("frozen").is_none() && age(report).is_some_and(|age| age < LASTS)
}

/// `default_rest` returns `REST` once each of `reports` reads and none blocks a rest.
fn default_rest(reports: &[Res<Value>]) -> Option<u64> {
    let knows = |report: &Res<Value>| report.as_ref().is_ok_and(|report| !knows_no_rest(report));
    reports.iter().all(knows).then_some(REST)
}

pub fn plan(
    channels: &[Channel],
    kit: &str,
    stages: Option<&str>,
    urgent: Option<&str>,
    uses: Option<u64>,
    rest: Option<u64>,
    scratch: &Path,
) -> Res<Plan> {
    let (mut reports, mut unread) = (Vec::new(), "");
    let mut without = Vec::new();
    let mut default = Some(REST);
    for channel in channels {
        let seen = look(channel, scratch)?;
        default = default.and(default_rest(&seen.reports));
        if seen.head.is_none() {
            without.push(channel.source.as_str());
        }
        for report in seen.reports {
            match report {
                Ok(report) => {
                    if report["faults"]["joins"].is_array() && !has_kit(&report, kit) {
                        unread = " and one where the record of a join does not read";
                    }
                    reports.push(report);
                }
                Err(_) => unread = " and one whose report does not read",
            }
        }
    }
    let known: BTreeSet<_> = reports.iter().map(host_of).collect();
    // One name in two channels belongs to two hosts, so `with` keeps duplicates.
    let with = reports.iter().filter(|r| has_kit(r, kit)).map(host_of);
    let mut with: Vec<_> = with.collect();
    with.sort_unstable();
    let several = with.len() > 1 || !unread.is_empty();
    let runs = format!("{kit} runs on {}{unread}", with.join(", "));
    let urgent = urgent.map(str::to_owned);
    if without.len() == channels.len() && stages.is_none() {
        for channel in channels.iter().filter(|_| several && urgent.is_none()) {
            if channel.newest(kit, scratch)?.is_some() {
                return Err(format!(
                    "{runs}, and {} has no head, so each of them would take this one at once. `sign` makes the \
                     head, or send it so and log it with --urgent \"WHY\"",
                    channel.source
                ));
            }
        }
        return Ok(Plan {
            urgent,
            ..Plan::default()
        });
    }
    if !without.is_empty() {
        return Err(format!(
            "{}: it has no head yet, and `sign` makes it",
            without.join(", ")
        ));
    }
    let named = stages.is_some();
    let mut stages: Vec<BTreeSet<String>> = (stages.unwrap_or(ALL).split('/'))
        .map(|stage| stage.split_whitespace().map(str::to_owned).collect())
        .collect();
    let strange = |host: &&String| *host != ALL && !known.contains(host.as_str());
    if let Some(host) = stages.iter().flatten().find(strange) {
        return Err(format!("--stages: no host {host} has reported here"));
    }
    if stages.iter().any(BTreeSet::is_empty) {
        return Err("--stages: a stage names no host".into());
    }
    if urgent.is_none() {
        let first = &mut stages[0];
        // The first stage names the sole host because `*` would also match hosts that join during the trial.
        if let (true, false, [host]) = (first.contains(ALL), several, &with[..]) {
            *first = BTreeSet::from([(*host).to_owned()]);
        }
        let hosts = with.iter().filter(|host| first.contains(**host)).count();
        if several && (first.len() != 1 || first.contains(ALL) || hosts > 1) {
            let what = match named {
                true => "Begin at one host",
                false => "Name its stages",
            };
            return Err(format!(
                "{runs}. {what}, such as --stages \"HOST / {ALL}\", or send it to every host at once and log it with \
                 --urgent \"WHY\""
            ));
        }
    }
    // A store that does not know a rest refuses the whole head, and with it every kit.
    let old = |report: &&Value| knows_no_rest(report);
    if let (Some(_), Some(old)) = (rest, reports.iter().find(old)) {
        let host = host_of(old);
        return Err(format!(
            "--rest: the store of {host} does not know it. Ship {SELF} there first"
        ));
    }
    let uses = uses.unwrap_or(if kit == SELF { PASSES } else { USES });
    Ok(Plan {
        stages,
        uses,
        rest: rest.or(default),
        urgent,
    })
}

enum Stage {
    Passed,
    Waits(Vec<String>),
    Failed(String),
}

pub fn age(report: &Value) -> Option<Duration> {
    parse_rfc3339(report["at"].as_str()?)?.elapsed().ok()
}

/// What the hosts of STAGED say of it, in every channel that has it on trial. ALL is each host with the kit whose
/// store reads a head and that has reported within the life of one.
/// `at` indexes the channel in `all` that supplied `staged`.
fn judge(all: &[Res<Seen>], at: usize, kit: &str, staged: &Staged) -> Stage {
    let everyone = staged.hosts.contains(ALL);
    let mut absent: BTreeSet<&str> = staged.hosts.iter().map(String::as_str).collect();
    absent.remove(ALL);
    let mut waits: Vec<_> = all
        .iter()
        .filter_map(|seen| seen.as_ref().err().cloned())
        .collect();
    let mut found = false;
    let own = staged.release.generation;
    let parcel = |n: usize, release: u64| {
        let seen = all[n].as_ref().ok()?;
        seen.parcels.get(&(kit.to_owned(), release))
    };
    for (n, seen) in all.iter().enumerate() {
        let Ok(seen) = seen else { continue };
        let row = seen.head.as_ref().and_then(|head| head.kits.get(kit));
        // Each channel counts its releases by itself, so two channels compare what they shipped.
        let same = |release: u64| match (parcel(at, own), parcel(n, release)) {
            _ if n == at => release == own,
            (Some(mine), Some(other)) => mine.release.same_shipment(&other.release),
            _ => false,
        };
        let here = row.and_then(|row| row.staged.as_ref());
        let here = here.filter(|here| same(here.release.generation));
        // A killed call can leave the trial ended in this channel and open in the others.
        if let Some(row) = row.filter(|_| here.is_none()) {
            let stopped = row.back.as_ref().filter(|back| back.at >= staged.since);
            if let Some(back) = stopped.filter(|back| same(back.of)) {
                return Stage::Failed(back.why.clone());
            }
            // An unread release can be the one on trial, and this channel has stopped it.
            if let Some(back) = stopped.filter(|back| n != at && parcel(n, back.of).is_none()) {
                let source = seen.head.as_ref().map_or("", |head| &head.source);
                waits.push(format!(
                    "{source}: its stopped release {} does not read",
                    back.of
                ));
            }
            if row.stands.as_ref().is_some_and(|s| same(s.generation)) {
                found = true;
                for report in seen.reports.iter().flatten() {
                    absent.remove(host_of(report));
                }
                continue;
            }
        }
        for report in &seen.reports {
            let report = match report {
                Ok(report) => report,
                Err(why) => {
                    if everyone {
                        waits.push(format!("a report does not read: {why}"));
                    }
                    continue;
                }
            };
            let (host, age) = (host_of(report), age(report));
            let reads = report.get("head").is_some();
            // An unreadable join record counts as a match for every kit because its kit is unknown.
            let unread = report["faults"]["joins"][1].as_str();
            let one_of_all = everyone
                && reads
                && (has_kit(report, kit) || unread.is_some())
                && age.is_some_and(|a| a < LASTS);
            if !absent.remove(host) && !one_of_all {
                continue;
            }
            found = true;
            let trials: Vec<Trial> =
                serde_json::from_value(report["trials"].clone()).unwrap_or_default();
            let release = here.map(|here| here.release.generation);
            let trials: Vec<_> = (trials.iter())
                .filter(|trial| trial.kit == kit && Some(trial.release) == release)
                .collect();
            if let Some(trial) = trials.iter().find(|t| t.verdict == Verdict::Failed) {
                return Stage::Failed(format!("{host}: {}", trial.why));
            }
            let open = trials.iter().find(|t| t.verdict == Verdict::Waits);
            if !reads {
                waits.push(format!(
                    "{host}: its store reads no head and takes no release on trial"
                ));
            } else if age.is_none_or(|age| age >= crate::pass::QUIET) {
                let at = report["at"].as_str().unwrap_or_default();
                waits.push(format!("{host}: no report since {at}"));
            } else if let Some(why) = unread {
                waits.push(format!("{host}: the record of a join does not read: {why}"));
            } else if trials.is_empty() {
                waits.push(format!("{host}: no word on this release yet"));
            } else if let Some(trial) = open {
                waits.push(format!("{host}: {}", trial.why));
            }
        }
    }
    let left = absent.len();
    absent.retain(|host| !all.iter().flatten().any(|s| s.removed.contains(*host)));
    let settled = absent.len() < left && !staged.then.is_empty() && !everyone;
    waits.extend(absent.iter().map(|host| format!("{host}: no report")));
    if !found && !settled && absent.is_empty() {
        waits.push(format!("no host with {kit} has reported"));
    }
    if waits.is_empty() {
        Stage::Passed
    } else {
        Stage::Waits(waits)
    }
}

pub fn names(hosts: &BTreeSet<String>) -> String {
    hosts
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Moves each release on whose stage has passed, takes back each that failed at a host, and signs a head anew once
/// it is an hour old. The publisher's timer calls it. The second value holds each channel that did not go.
pub fn advance(
    channels: &[Channel],
    key: &Path,
    scratch: &Path,
) -> Res<(Vec<String>, Vec<String>)> {
    let _turn = turn(key)?;
    let all = look_at_all(channels, scratch);
    let (mut said, mut faults) = (Vec::new(), Vec::new());
    for (at, channel) in channels.iter().enumerate() {
        let judged = |kit: &str, staged: &Staged| judge(&all, at, kit, staged);
        let seen = all[at].as_ref().ok();
        let rest = seen.and_then(|seen| default_rest(&seen.reports));
        if let Err(why) = step(channel, key, judged, rest, &mut said, &mut faults, scratch) {
            faults.push(format!("{}: {why}", channel.source));
        }
    }
    Ok((said, faults))
}

// A kit that cannot go on holds no other kit and no head.
fn step(
    channel: &Channel,
    key: &Path,
    judged: impl Fn(&str, &Staged) -> Stage,
    rest: Option<u64>,
    said: &mut Vec<String>,
    faults: &mut Vec<String>,
    scratch: &Path,
) -> Res<()> {
    let (head, over) = current(channel, key, scratch)?;
    let mut head = head.ok_or("it has no head yet, and `sign` makes it")?;
    let frozen = head.frozen.clone();
    let mut changed = false;
    for (kit, row) in &mut head.kits {
        if let Some(staged) = row.staged.as_mut().filter(|staged| staged.rest.is_none()) {
            staged.rest = rest;
            changed |= rest.is_some();
        }
        let Some(staged) = &row.staged else {
            continue;
        };
        let name = format!("{kit} release {}", staged.release.generation);
        let mut new = row.clone();
        let moved = match judged(kit, staged) {
            Stage::Waits(waits) => {
                let hosts = names(&staged.hosts);
                said.push(format!("{name} waits at {hosts}: {}", waits.join("; ")));
                continue;
            }
            Stage::Failed(why) => stop_row(channel, key, kit, &mut new, &why, scratch)
                .map(|()| format!("is stopped: {why}")),
            Stage::Passed => match frozen.as_ref().filter(|frozen| frozen.covers(kit)) {
                Some(frozen) => {
                    said.push(format!("{name} waits: it is {}", frozen.sentence()));
                    continue;
                }
                None => go_on(channel, kit, &mut new, scratch),
            },
        };
        match moved {
            Ok(word) => {
                said.push(format!("{name} {word}"));
                *row = new;
                changed = true;
            }
            Err(why) => faults.push(format!("{name}: {why}")),
        }
    }
    let old = parse_rfc3339(&head.at).and_then(|at| at.elapsed().ok());
    if changed || !shows(channel, &head, scratch) || old.is_none_or(|old| old >= RENEW) {
        sign(channel, key, &mut head, over, scratch)?;
        let (source, serial) = (&channel.source, head.serial);
        said.push(format!("{source}: head {serial} is signed"));
    }
    Ok(())
}

// Behind its last stage a release stands for every host. An earlier build of the store reads `latest.json` alone,
// so it meets no release on trial.
fn go_on(channel: &Channel, kit: &str, row: &mut Row, scratch: &Path) -> Res<String> {
    let Some(mut staged) = row.staged.take() else {
        return Ok("is on no trial".into());
    };
    if !staged.then.is_empty() {
        let next = staged.then.remove(0);
        let word = format!("goes on to {}", names(&next));
        staged.hosts.extend(next);
        staged.since = rfc3339(SystemTime::now());
        row.staged = Some(staged);
        return Ok(word);
    }
    channel.numbered(kit, &staged.release, scratch)?;
    let file = scratch.join(format!("{kit}.releases.{}.json", staged.release.generation));
    let latest = format!("{kit}/latest.json");
    // `channel.put` updates `latest` only if its version still matches `over`.
    let over = channel.version(&latest, scratch)?;
    if !channel.put(&file, &latest, over)? {
        return Err("another call changed the newest release meanwhile. Run this one again".into());
    }
    *row = Row {
        stands: Some(staged.release),
        ..Row::default()
    };
    Ok("stands".into())
}

/// Freezes KITS in each channel, or every kit where none is named, or lifts the freeze where WHY is None. One channel
/// that does not answer holds up no other. Its head stands beside the key, and the next `advance` lays it there.
pub fn freeze(
    channels: &[Channel],
    key: &Path,
    why: Option<&str>,
    kits: &[&str],
    scratch: &Path,
) -> Res<(Vec<String>, Vec<String>)> {
    let _turn = turn(key)?;
    let (mut said, mut faults) = (Vec::new(), Vec::new());
    for channel in channels {
        match freeze_one(channel, key, why, kits, scratch) {
            Ok(word) => said.push(format!("{}: {word}", channel.source)),
            Err(why) => faults.push(format!("{}: {why}", channel.source)),
        }
    }
    Ok((said, faults))
}

fn freeze_one(
    channel: &Channel,
    key: &Path,
    why: Option<&str>,
    kits: &[&str],
    scratch: &Path,
) -> Res<String> {
    // If `shown` fails and `saved` supplies a head, the freeze path returns the read error only after saving the
    // updated head with `head.serial` incremented.
    let (head, over) = match shown(channel, scratch) {
        Ok(_) => current(channel, key, scratch).map(|(head, over)| (head, Ok(over)))?,
        Err(why) => match saved(channel, key).and_then(known)? {
            None => return Err(why),
            head => (head, Err(why)),
        },
    };
    let mut head = head.ok_or("it has no head yet, and `sign` makes it")?;
    if let Some(kit) = kits.iter().find(|kit| !head.kits.contains_key(**kit)) {
        return Err(format!("its head names no kit {kit}"));
    }
    let word = match why {
        None => match head.frozen.take() {
            None if shows(channel, &head, scratch) => return Ok("no freeze stands".into()),
            None => "lifted".into(),
            Some(frozen) => format!("lifted, {}", frozen.sentence()),
        },
        Some(why) => {
            let named = match kits {
                [] => BTreeSet::from([ALL.to_owned()]),
                kits => kits.iter().map(|kit| (*kit).to_owned()).collect(),
            };
            // A second freeze takes nothing out of the first.
            let mut kits = head
                .frozen
                .take()
                .map_or(BTreeSet::new(), |frozen| frozen.kits);
            kits.extend(named);
            let frozen = Frozen {
                kits,
                at: rfc3339(SystemTime::now()),
                why: why.to_owned(),
            };
            let word = frozen.sentence();
            head.frozen = Some(frozen);
            word
        }
    };
    let over = match over {
        Ok(over) => over,
        Err(why) => {
            head.serial += 1;
            files::save(&copies_at(channel, key)?[0], &head)?;
            return Err(why);
        }
    };
    sign(channel, key, &mut head, over, scratch)?;
    Ok(word)
}

/// Forgets HOST, which reports no more, in each channel that holds a report of it.
pub fn forget(
    channels: &[Channel],
    key: &Path,
    host: &str,
    why: &str,
    scratch: &Path,
) -> Res<(Vec<String>, Vec<String>)> {
    if why.trim().is_empty() {
        return Err("forget: it needs the reason".into());
    }
    let _turn = turn(key)?;
    let (mut said, mut faults) = (Vec::new(), Vec::new());
    for channel in channels {
        match channel.forget(key, host, why, scratch) {
            Ok(word) => said.extend(word.map(|word| format!("{}: {word}", channel.source))),
            Err(why) => faults.push(format!("{}: {why}", channel.source)),
        }
    }
    if said.is_empty() && faults.is_empty() {
        return Err(format!("no host {host} has reported here"));
    }
    Ok((said, faults))
}

/// Takes the archive of RELEASE of KIT out of each channel that has that release.
pub fn withdraw(
    channels: &[Channel],
    key: &Path,
    (kit, release): (&str, u64),
    why: &str,
    scratch: &Path,
) -> Res<(Vec<String>, Vec<String>)> {
    if why.trim().is_empty() {
        return Err("withdraw: it needs the reason".into());
    }
    let _turn = turn(key)?;
    let (mut said, mut faults) = (Vec::new(), Vec::new());
    for channel in channels {
        match channel.withdraw(key, kit, release, why, scratch) {
            Ok(word) => said.extend(word.map(|word| format!("{}: {word}", channel.source))),
            Err(why) => faults.push(format!("{}: {why}", channel.source)),
        }
    }
    if said.is_empty() && faults.is_empty() {
        return Err(format!("{kit} has no release {release} here"));
    }
    Ok((said, faults))
}

/// Takes the release of KIT back that is on trial, by the publisher's own word.
pub fn stop(
    channels: &[Channel],
    key: &Path,
    kit: &str,
    why: &str,
    scratch: &Path,
) -> Res<(Vec<String>, Vec<String>)> {
    let _turn = turn(key)?;
    let (mut said, mut faults) = (Vec::new(), Vec::new());
    for channel in channels {
        match stop_one(channel, key, kit, why, scratch) {
            Ok(true) => said.push(format!("{}: {kit} is stopped", channel.source)),
            Ok(false) => {}
            Err(why) => faults.push(format!("{}: {why}", channel.source)),
        }
    }
    if said.is_empty() && faults.is_empty() {
        return Err(format!("no release of {kit} is on trial"));
    }
    Ok((said, faults))
}

fn stop_one(channel: &Channel, key: &Path, kit: &str, why: &str, scratch: &Path) -> Res<bool> {
    let (head, over) = current(channel, key, scratch)?;
    let mut head = head.unwrap_or_default();
    let Some(row) = head.kits.get_mut(kit).filter(|row| row.staged.is_some()) else {
        let stopped = head.kits.get(kit).is_some_and(|row| row.back.is_some());
        if !stopped || shows(channel, &head, scratch) {
            return Ok(false);
        }
        return sign(channel, key, &mut head, over, scratch).map(|()| true);
    };
    stop_row(channel, key, kit, row, why, scratch)?;
    sign(channel, key, &mut head, over, scratch)?;
    Ok(true)
}

// A host counts upward alone, so what stood gets a number above the stopped release. The hosts that took none of
// it stay where they are.
fn stop_row(
    channel: &Channel,
    key: &Path,
    kit: &str,
    row: &mut Row,
    why: &str,
    scratch: &Path,
) -> Res<()> {
    let Some(staged) = row.staged.take() else {
        return Ok(());
    };
    let of = staged.release.generation;
    let at = rfc3339(SystemTime::now());
    let mut generation = of;
    if let Some(stands) = &row.stands {
        let mut parcel = channel.numbered(kit, stands, scratch)?;
        parcel.release.generation = of + 1;
        parcel.release.ready_at.clone_from(&at);
        parcel.from = format!("release {} again, behind release {of}", stands.generation);
        parcel.urgent = None;
        channel.number(key, &mut parcel, scratch)?;
        generation = parcel.release.generation;
    }
    row.back = Some(Back {
        generation,
        of,
        at,
        why: why.chars().take(500).collect(),
    });
    Ok(())
}

/// What is in force in each channel and what each release on trial waits for, in sentences.
pub fn sentences(channels: &[Channel], scratch: &Path) -> Vec<String> {
    let all = look_at_all(channels, scratch);
    let mut said = Vec::new();
    for (at, (channel, seen)) in channels.iter().zip(&all).enumerate() {
        let source = &channel.source;
        let head = match seen.as_ref().map(|seen| &seen.head) {
            Err(why) => {
                said.push(format!("{source}: {why}"));
                continue;
            }
            Ok(None) => {
                said.push(format!(
                    "{source}: no head, so each release is every host's at once"
                ));
                continue;
            }
            Ok(Some(head)) => head,
        };
        let old = parse_rfc3339(&head.at).and_then(|at| at.elapsed().ok());
        let left = parse_rfc3339(&head.expires);
        let left = left.and_then(|end| end.duration_since(SystemTime::now()).ok());
        let hours = |time: Duration| time.as_secs() / 3600;
        let mut line = format!("{source}: head {} of {}", head.serial, head.at);
        line += &match left {
            None => format!(" ENDED at {}. No host takes a release", head.expires),
            Some(left) if left < SOON => {
                format!(
                    " ENDS IN {} HOURS. No host takes a release then",
                    hours(left)
                )
            }
            Some(_) => format!(" holds until {}", head.expires),
        };
        if let Some(old) = old.filter(|old| *old >= RENEW * 3) {
            line += &format!(". LATE: `advance` has not run for {} hours", hours(old));
        }
        said.push(line);
        if let Err(why) = known(Some(head.clone())) {
            said.push(format!("  {why}"));
        }
        if let Some(frozen) = &head.frozen {
            let sentence = frozen.sentence().replacen("frozen", "FROZEN", 1);
            said.push(format!("  {sentence}"));
        }
        for (kit, row) in &head.kits {
            if let Some(back) = &row.back {
                said.push(format!(
                    "  {kit} release {} was stopped at {}: {}",
                    back.of, back.at, back.why
                ));
            }
            let Some(staged) = &row.staged else { continue };
            let release = staged.release.generation;
            let then: Vec<_> = staged.then.iter().map(names).collect();
            let what = match judge(&all, at, kit, staged) {
                Stage::Passed => "it has passed there and goes on".to_owned(),
                Stage::Failed(why) => format!("it failed at {why}"),
                Stage::Waits(waits) => format!("it waits for {}", waits.join("; ")),
            };
            said.push(format!(
                "  {kit} release {release} is on trial at {} since {}, then at {}: {what}",
                names(&staged.hosts),
                staged.since,
                if then.is_empty() {
                    "none".into()
                } else {
                    then.join(" / ")
                }
            ));
        }
    }
    said
}
