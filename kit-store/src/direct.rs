//! A direct release is the final release of one communication component. The channel's head names it by its manifest, and it enters no
//! trial. Each host installs it, and `activate` lets it stand. `docs/decisions/493-a-direct-release.md` has the rules.

use crate::attach;
use crate::back;
use crate::channel::{self, may_ship, Channel, Parcel, Release, When, MAX_ENVELOPE};
use crate::durable::sha256;
use crate::facts;
use crate::files::{self, At, Res};
use crate::head::{self, Back, Head, Left, Named, Row, Sealed, Seen};
use crate::host::SELF;
use crate::lay;
use crate::looked::{self, Passed};
use crate::owed::Join;
use crate::text::{parse_rfc3339, rfc3339, shown};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The greatest manifest form that this build reads. A host reports it as `communication`.
pub const FORM: u64 = 1;
/// The place of the manifests in the channel.
pub const PLACE: &str = "communication";
/// A report that is older says nothing on the build that its host runs now.
const LASTS: Duration = Duration::from_secs(72 * 3600);
/// How long a release waits for its `activate`. Then it ends by itself, and each fence with it.
const WAITS: Duration = Duration::from_secs(24 * 3600);
/// How long an `activate` waits for a host that has not installed the release. From then on it goes without that one.
const PATIENCE: Duration = Duration::from_secs(3600);
/// The letters of the head that the reason of one fence takes at most.
const REASON: usize = 80;

/// The first and the last version of something that a release reads or hears.
pub type Range = [u64; 2];

fn within([first, last]: Range, version: u64) -> bool {
    first <= version && version <= last
}

fn span([first, last]: Range) -> String {
    format!("{first} to {last}")
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Forms {
    pub reads: Range,
    pub writes: u64,
}

/// The release that a `stop` leads back to, which is the one that stands at the call. The program fills its number and tree in. The first one has
/// no manifest of its own, so this is the one place that says which build it names and what it sends.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Way {
    #[serde(default)]
    pub release: u64,
    #[serde(default)]
    pub digest: String,
    pub speaks: u64,
    pub hears: Range,
    /// The forms of the stored state that it reads.
    pub reads: Range,
    /// What a running process of it reports as its build, and where that leaves word of itself.
    pub build: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running: Option<Running>,
}

impl Way {
    /// What it says of its release beside the number and the tree.
    fn words(&self) -> (u64, Range, Range, &str, Option<&Running>) {
        let running = self.running.as_ref();
        (self.speaks, self.hears, self.reads, &self.build, running)
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Targets {
    /// The SHA-256 of the inventory that named these hosts.
    pub inventory: String,
    /// The campaigns of each host, by the name that its store reports.
    pub hosts: BTreeMap<String, BTreeSet<String>>,
}

/// Where a running process leaves word of itself: a JSON file with `pid`, `start_ticks` and its build in the field `build`.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Running {
    /// The directory of these files, below the login's home.
    pub place: String,
    /// The name of the field that holds the build.
    pub build: String,
}

/// What the author says of a component. The rest of its manifest follows from the tree and the channel.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Said {
    /// The version of the messages that it sends, and those that it accepts.
    pub speaks: u64,
    pub hears: Range,
    /// The other components that it exchanges messages with.
    #[serde(default)]
    pub with: BTreeSet<String>,
    pub state: Forms,
    pub recovery: Way,
    /// The directory of the login in which its files lie, by the end of its path. Empty: a launcher starts them from the store.
    #[serde(default)]
    pub place: String,
    /// The units and programs of a campaign that start it, each by the end of its path.
    #[serde(default)]
    pub launchers: BTreeSet<String>,
    pub targets: Targets,
    /// The launchers outside the store, each with the SHA-256 that it has to have.
    #[serde(default)]
    pub sites: BTreeMap<String, String>,
    /// What a running process of this release reports as its build.
    pub build: String,
    /// For a component that no launcher of the store starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running: Option<Running>,
    /// The role that activates it or stops it.
    pub author: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct Manifest {
    pub form: u64,
    pub source: String,
    pub kit: String,
    pub release: u64,
    pub digest: String,
    pub contract: String,
    pub checks: BTreeSet<String>,
    pub files: BTreeSet<String>,
    #[serde(flatten)]
    pub said: Said,
}

fn sum(text: &str) -> Res<String> {
    sha256(text.as_bytes()).map(|(_, sum)| sum).at("manifest")
}

fn is_sum(text: &str) -> bool {
    let digit = |c: u8| matches!(c, b'0'..=b'9' | b'a'..=b'f');
    text.len() == 64 && text.bytes().all(digit)
}

impl Manifest {
    fn text(&self) -> Res<String> {
        serde_json::to_string(self).at("manifest")
    }

    /// Reads the TEXT of a manifest. A form or a field of a later build is an error.
    fn read(text: &str) -> Res<Manifest> {
        let value: Value = serde_json::from_str(text).at("manifest")?;
        let form = value["form"].as_u64().unwrap_or(0);
        if form == 0 || form > FORM {
            return Err(format!(
                "its manifest has the form {form}, and this build reads {FORM}"
            ));
        }
        let manifest: Manifest = serde_json::from_value(value.clone()).at("manifest")?;
        match serde_json::to_value(&manifest).at("manifest")? == value {
            true => Ok(manifest),
            false => Err("its manifest has a field that this build does not know".into()),
        }
    }

    /// What is wrong with it by itself, wherever it is read.
    fn sound(&self) -> Res<()> {
        let said = &self.said;
        let way = &said.recovery;
        let ranges = [said.hears, said.state.reads, way.hears, way.reads];
        if ranges.iter().any(|[first, last]| first > last) || said.speaks == 0 || way.speaks == 0 {
            return Err(
                "it speaks version 0, or a range of its manifest ends ahead of its start".into(),
            );
        }
        // Hosts take a release at different moments, and a `stop` brings the earlier one back to what this one has sent and written.
        let writes = said.state.writes;
        let why = if !within(said.state.reads, writes) {
            format!("it writes the state in form {writes} and does not read that")
        } else if !within(way.reads, writes) {
            format!(
                "it writes the state in form {writes}, and its way back, release {}, reads {}",
                way.release,
                span(way.reads)
            )
        } else if !within(way.hears, said.speaks) {
            format!(
                "it speaks version {}, and its way back, release {}, hears {}",
                said.speaks,
                way.release,
                span(way.hears)
            )
        } else if !within(said.hears, way.speaks) {
            format!(
                "it hears {}, and release {}, which stands, speaks version {}",
                span(said.hears),
                way.release,
                way.speaks
            )
        } else {
            String::new()
        };
        if !why.is_empty() {
            return Err(format!(
                "{why}. Ship a release first that takes both and still gives the earlier one"
            ));
        }
        let bare = |text: &String| text.trim().is_empty();
        if bare(&said.author) || bare(&said.build) || !is_sum(&said.targets.inventory) {
            return Err("its manifest names no author, no build or no inventory".into());
        }
        if bare(&way.build) {
            return Err("its `recovery` does not say which build that release names".into());
        }
        if said.build == way.build {
            return Err(alike(&said.build, way.release));
        }
        let places = [&said.running, &way.running].into_iter().flatten();
        let mut places = places.map(|running| Path::new(&running.place));
        let plain = |place: &Path| {
            // No shell reads this path, so `~` is no home here.
            let mut all = place.components();
            all.all(|part| matches!(part, Component::Normal(name) if !name.to_string_lossy().starts_with('~')))
        };
        if places.any(|place| place.as_os_str().is_empty() || !plain(place)) {
            return Err("the place of its receipts is no path below the login's home".into());
        }
        // Two spellings of one path would hide that two components have one file.
        let place = said.place.trim_end_matches('/');
        let mut paths = said.launchers.iter().map(String::as_str).chain([place]);
        let one = |path: &str| {
            let mut parts = path.strip_prefix('/').unwrap_or(path).split('/');
            path.is_empty() || parts.all(|part| !["", ".", ".."].contains(&part))
        };
        if let Some(path) = paths.find(|path| !one(path)) {
            return Err(format!(
                "it names the path {path}. Write it without empty parts, `.` and `..`"
            ));
        }
        if said.targets.hosts.is_empty() {
            return Err("its manifest names no target".into());
        }
        if let Some((site, _)) = said.sites.iter().find(|(_, sum)| !is_sum(sum)) {
            return Err(format!("the site {site} has no SHA-256"));
        }
        Ok(())
    }

    /// This release as a later one names it for its way back.
    fn way(&self) -> Way {
        Way {
            release: self.release,
            digest: self.digest.clone(),
            speaks: self.said.speaks,
            hears: self.said.hears,
            reads: self.said.state.reads,
            build: self.said.build.clone(),
            running: self.said.running.clone(),
        }
    }

    /// Where each of its files and launchers lies, as far as the manifest says it.
    fn places(&self) -> BTreeSet<String> {
        let place = self.said.place.trim_end_matches('/');
        let files = self.files.iter().filter(|_| !place.is_empty());
        let files = files.map(|path| format!("{place}/{path}"));
        files.chain(self.said.launchers.iter().cloned()).collect()
    }
}

fn alike(build: &str, release: u64) -> String {
    format!(
        "it names the build {build}, and so does release {release}. A process says by that name which release it runs, so each one has its own"
    )
}

/// The object that holds the manifest of RELEASE of KIT.
pub fn object(kit: &str, release: u64) -> String {
    format!("{PLACE}/{kit}/{release}.json")
}

/// The manifest that a head names as SEALED, under the signature of the channel's key.
pub fn manifest(channel: &Channel, kit: &str, sealed: &Sealed, scratch: &Path) -> Res<Manifest> {
    parsed(channel, kit, sealed, &text(channel, kit, sealed, scratch)?)
}

fn what(kit: &str, release: u64) -> String {
    format!("{kit}: the manifest of release {release}")
}

fn text(channel: &Channel, kit: &str, sealed: &Sealed, scratch: &Path) -> Res<String> {
    let n = sealed.release.generation;
    let what = what(kit, n);
    let text = channel.text(&object(kit, n), &what, scratch)?;
    let (text, _) = text.ok_or_else(|| format!("{what} is absent"))?;
    let text = text?;
    match sum(&text)? == sealed.manifest {
        true => Ok(text),
        false => Err(format!("{what} is another one than the head names")),
    }
}

/// The same for the publisher, who keeps each text beside the copy of the head. So a channel that lost it or does not answer holds up no `stop`.
pub fn kept(
    channel: &Channel,
    key: &Path,
    kit: &str,
    sealed: &Sealed,
    scratch: &Path,
) -> Res<Manifest> {
    match copy(channel, key, sealed)?.1 {
        Some(own) => parsed(channel, kit, sealed, &own),
        None => again(channel, key, kit, sealed, scratch),
    }
}

/// The file beside KEY for the text of the manifest SEALED, and that text where it is there.
fn copy(channel: &Channel, key: &Path, sealed: &Sealed) -> Res<(PathBuf, Option<String>)> {
    let file = head::beside(channel, key, "manifests")?.join(&sealed.manifest);
    let own = fs::read_to_string(&file).ok();
    let own = own.filter(|own| sum(own).is_ok_and(|sum| sum == sealed.manifest));
    Ok((file, own))
}

/// The same with the channel first. Where that has the text no more, this lays it there again, and where the publisher has no copy, this makes it.
fn again(
    channel: &Channel,
    key: &Path,
    kit: &str,
    sealed: &Sealed,
    scratch: &Path,
) -> Res<Manifest> {
    let (copy, own) = copy(channel, key, sealed)?;
    let text = match (text(channel, kit, sealed, scratch), own) {
        (Ok(text), Some(_)) => text,
        (Ok(text), None) => {
            // The next pass of `advance` tries it again.
            let _ = files::directory(files::directory_of(&copy))
                .and_then(|()| files::write(&copy, text.as_bytes(), 0o600));
            text
        }
        (Err(why), None) => return Err(why),
        (Err(_), Some(own)) => {
            let name = object(kit, sealed.release.generation);
            let file = scratch.join("again");
            let again = || channel.put(&file, &name, channel.version(&name, scratch)?);
            let _ = channel
                .seal_text(key, own.clone(), &file)
                .and_then(|()| again());
            own
        }
    };
    parsed(channel, kit, sealed, &text)
}

fn parsed(channel: &Channel, kit: &str, sealed: &Sealed, text: &str) -> Res<Manifest> {
    let release = &sealed.release;
    let what = what(kit, release.generation);
    let manifest = Manifest::read(text).at(&what)?;
    let of_it = (
        &manifest.source,
        &*manifest.kit,
        manifest.release,
        &manifest.digest,
    );
    if of_it != (&channel.source, kit, release.generation, &release.digest) {
        return Err(format!("{what} is for another release"));
    }
    manifest.sound().at(&what)?;
    Ok(manifest)
}

/// The manifest of release N of KIT that the publisher signed, where nothing names it by its sum.
fn numbered(channel: &Channel, kit: &str, n: u64, scratch: &Path) -> Res<Option<Manifest>> {
    let what = what(kit, n);
    let Some((text, _)) = channel.text(&object(kit, n), &what, scratch)? else {
        return Ok(None);
    };
    let own = |own: &Manifest| (&own.source, &*own.kit, own.release) == (&channel.source, kit, n);
    let manifest = text.and_then(|text| Manifest::read(&text)).ok();
    Ok(manifest.filter(own))
}

/// The most manifests that one look for a release reads.
const STEPS: usize = 32;

/// The manifests of KIT for CHANNEL whose text lies beside KEY, by their numbers.
fn copies(channel: &Channel, key: &Path, kit: &str) -> BTreeMap<u64, Manifest> {
    let place = head::beside(channel, key, "manifests");
    place.map_or_else(
        |_| BTreeMap::new(),
        |place| copies_in(&place, &channel.source, kit),
    )
}

/// The same for the channel at SOURCE, whose texts lie in PLACE. A number with two texts is absent here, since a call that was cut off can have left one of them.
pub fn copies_in(place: &Path, source: &str, kit: &str) -> BTreeMap<u64, Manifest> {
    let mut all = BTreeMap::<u64, Option<Manifest>>::new();
    let place = fs::read_dir(place);
    for file in place.into_iter().flatten().flatten() {
        let text = fs::read_to_string(file.path()).ok();
        let text = text.filter(|text| sum(text).is_ok_and(|sum| *sum == *file.file_name()));
        let own = text.and_then(|text| Manifest::read(&text).ok());
        let own = own.filter(|own| own.source == source && own.kit == kit);
        if let Some(own) = own {
            let two = all.contains_key(&own.release);
            all.insert(own.release, (!two).then_some(own));
        }
    }
    let own = |(n, own): (u64, Option<Manifest>)| Some((n, own?));
    all.into_iter().filter_map(own).collect()
}

/// What the releases WANTED of KIT send and hear: each one by its own manifest, and one without a manifest by the first one behind it, whose way back it was.
/// ROW names what the head knows. A release that is absent from the answer has no such word.
fn ways(
    (channel, key): (&Channel, Option<&Path>),
    kit: &str,
    row: &Row,
    wanted: &BTreeSet<u64>,
    scratch: &Path,
) -> Res<BTreeMap<u64, Way>> {
    let mut all = BTreeMap::new();
    let note = |all: &mut BTreeMap<u64, Way>, own: Manifest| {
        all.insert(own.release, own.way());
        let way = own.said.recovery;
        all.entry(way.release).or_insert(way);
    };
    for sealed in row.manifests() {
        let own = match key {
            Some(key) => kept(channel, key, kit, sealed, scratch),
            None => manifest(channel, kit, sealed, scratch),
        };
        own.into_iter().for_each(|own| note(&mut all, own));
    }
    let last = all.keys().next_back().copied().unwrap_or(u64::MAX);
    let wanted: Vec<_> = wanted
        .iter()
        .filter(|n| !all.contains_key(n))
        .copied()
        .collect();
    // The publisher's own copies come first, since a pass of `advance` asks this for each host that is behind.
    if let Some(key) = key.filter(|_| !wanted.is_empty()) {
        for own in copies(channel, key, kit).into_values() {
            note(&mut all, own);
        }
    }
    for n in wanted {
        for behind in (n..=last).take(STEPS) {
            if all.contains_key(&n) {
                break;
            }
            if let Some(own) = numbered(channel, kit, behind, scratch)? {
                note(&mut all, own);
                break;
            }
        }
    }
    Ok(all)
}

/// The hosts that go without a release, each with the reason.
pub type Fences = BTreeMap<String, String>;

/// Each word GIVEN behind the option NAME as `HOST WHY`, or as `HOST/CAMPAIGN WHY` for one campaign there.
pub fn fences(name: &str, given: &[&str]) -> Res<Fences> {
    let one = |text: &&str| {
        let (host, why) = text.trim().split_once(char::is_whitespace)?;
        let why: String = why.trim().chars().take(REASON).collect();
        (!why.is_empty()).then(|| (host.to_owned(), why))
    };
    let mut all = Fences::new();
    for text in given {
        let own = one(text);
        let (host, why) =
            own.ok_or_else(|| format!("{name} {text:?}: expected a host and the reason"))?;
        if all.contains_key(&host) {
            return Err(format!(
                "{name} {host}: it has two reasons. Put both into one"
            ));
        }
        all.insert(host, why);
    }
    Ok(all)
}

/// Refuses where one of the hosts in WANT has a reason that FENCED does not cover, and where a fence names another host. ASKS: no role has passed the
/// text yet. A host that is repaired behind that voids nothing.
fn covered(want: &Fences, known: &BTreeSet<&str>, fenced: &Fences, asks: bool) -> Res<()> {
    if let Some(host) = fenced.keys().find(|host| !known.contains(host.as_str())) {
        return Err(format!(
            "--fence {host}: it is no target and has no such kit"
        ));
    }
    let mut sound = fenced.keys().filter(|host| !want.contains_key(*host));
    if let Some(host) = sound.next().filter(|_| asks) {
        return Err(format!(
            "--fence {host}: the store there reads the manifest, so it installs the release and takes it, and a fence holds nothing. A file \
             KIT-STORE-HOLD of the campaign keeps what the campaign has"
        ));
    }
    let open = want.iter().filter(|(host, _)| !fenced.contains_key(*host));
    let open: Vec<_> = open.map(|(host, why)| format!("{host}: {why}")).collect();
    match open.is_empty() {
        true => Ok(()),
        false => Err(format!(
            "these hosts do not install it. Repair each one, or name it with the reason in --fence \"HOST WHY\": {}",
            open.join("; ")
        )),
    }
}

/// The hosts that MANIFEST is for: its targets and each other host that reports the kit.
fn hosts<'a>(manifest: &'a Manifest, seen: &'a Seen) -> BTreeSet<&'a str> {
    let targets = manifest.said.targets.hosts.keys().map(String::as_str);
    let has = |report: &&Value| seen.has(report, &manifest.kit) == Some(true);
    let reports = seen.reports.iter().flatten().chain(seen.before());
    targets
        .chain(reports.filter(has).map(head::host_of))
        .collect()
}

/// Why HOST installs no direct release, by the reports in SEEN. None: its store reads the manifest.
fn deaf_at(seen: &Seen, host: &str) -> Option<String> {
    if let Some(why) = seen.lost.get(host) {
        return Some(format!("its report does not read: {why}"));
    }
    let mut reports = seen.reports.iter().flatten();
    let Some(report) = reports.find(|report| head::host_of(report) == host) else {
        return Some("it has no report".into());
    };
    if report[PLACE].as_u64().unwrap_or(0) < FORM {
        let version = report["version"].as_str().unwrap_or("without a number");
        return Some(format!(
            "its store is the build {version}, which reads no manifest of form {FORM}"
        ));
    }
    let old = head::age(report).is_none_or(|age| age >= LASTS);
    let at = report["at"].as_str().unwrap_or_default();
    old.then(|| format!("its last report is of {at}"))
}

/// What a fence says to both roles. The host takes no word of it, and what its store does follows from its build.
fn fence(host: &str, why: &str) -> String {
    format!(
        "it goes without {}: {}. Nobody waits for that host. A store of the present build there installs the release at its next pass and takes it once it is \
         active. One of an earlier build takes it behind the `activate` alone, and until it is renewed its launchers start the campaign's own program where the \
         store starts none\n",
        shown(host),
        shown(why)
    )
}

/// A host whose store refuses a head with a field that it does not know, and with it every kit.
fn refuses(seen: &Seen) -> Option<&str> {
    let mut reports = seen.reports.iter().flatten().chain(seen.before());
    let young = |report: &Value| head::age(report).is_some_and(|age| age < LASTS);
    let found = reports
        .find(|report| !head::is_unknown(report) && report.get("form").is_none() && young(report));
    found.map(head::host_of)
}

/// A direct release as its author asks for it.
pub struct Asked<'a> {
    pub kit: &'a str,
    pub contract: &'a str,
    pub checks: BTreeSet<String>,
    pub tree: &'a Path,
    pub from: &'a str,
    pub said: Said,
    pub fenced: Fences,
    pub open: bool,
}

/// The number for the tree DIGEST of ASKED: the next free one, or the one that a call of the same tree took which was cut off.
fn number(stops: &Stops, row: &Row, asked: &Asked) -> Res<u64> {
    let Stops {
        channel,
        digest,
        scratch,
        ..
    } = *stops;
    let last = row.last().0.unwrap_or(0);
    let past = channel.beyond(asked.kit, last, scratch)?;
    for n in &past {
        let parcel = channel.parcel(asked.kit, &format!("releases/{n}"), scratch)?;
        let own = |parcel: &Parcel| {
            let same = (parcel.release).carries(digest, asked.contract, &asked.checks);
            same && parcel.withdrawn.is_none() && parcel.from == asked.from
        };
        let parcel = parcel.map(|(parcel, _)| parcel).filter(own);
        if let Some(parcel) = parcel {
            if !stops.has_ended(row, &parcel)? {
                return Ok(*n);
            }
        }
    }
    Ok(past.last().unwrap_or(&last) + 1)
}

/// The manifest of ASKED with the tree DIGEST under HEAD, once nothing that this call reads speaks against it.
fn drawn(stops: &Stops, head: &Head, asked: &Asked, release: Option<u64>) -> Res<Manifest> {
    let Stops {
        channel,
        key,
        kit,
        digest,
        scratch,
        ..
    } = *stops;
    if let Some(why) = head.refusal(kit, "ship") {
        return Err(why);
    }
    let row = head.kits.get(kit);
    let Some((row, stands)) = row.and_then(|row| row.stands.as_ref().map(|stands| (row, stands)))
    else {
        return Err("no release of it stands, and a direct release goes back to the one that stands. Ship the first one by --stages".into());
    };
    if let Some(trial) = row.trials().next() {
        return Err(format!(
            "release {} is on trial. `stop` it, or wait until it stands, since a direct release goes back to what stands",
            trial.release.generation
        ));
    }
    let release = match release {
        Some(release) => release,
        None => number(stops, row, asked)?,
    };
    let was = channel.numbered(kit, stands, scratch)?;
    if let Some(why) = early(stops, row)?.or(back::bars(channel, kit, row, digest, scratch)?) {
        return Err(why);
    }
    if was.release.contract != asked.contract {
        return Err(format!(
            "release {} has the contract {}, and a join of that takes no release of {}",
            stands.generation, was.release.contract, asked.contract
        ));
    }
    if let Some(lost) = was.release.checks.difference(&asked.checks).next() {
        return Err(format!(
            "release {} has the check {lost}, and each later one keeps it",
            stands.generation
        ));
    }
    if !asked.said.sites.is_empty() {
        return Err("it names `sites`, and nothing compares these with the files at a host yet. So a release goes without them".into());
    }
    let mut said = asked.said.clone();
    let given = said.recovery.release;
    if given != 0 && given != stands.generation {
        return Err(format!(
            "its recovery is release {given}, and release {} stands",
            stands.generation
        ));
    }
    if let Some(active) = row.active() {
        let own = kept(channel, key, kit, active, scratch)?.said;
        if !within(said.state.reads, own.state.writes) {
            return Err(format!(
                "release {} is active and writes the state in form {}, and this one reads {}",
                stands.generation,
                own.state.writes,
                span(said.state.reads)
            ));
        }
    }
    // A manifest has these words already, where a direct release is active or was.
    if let Some(was) = stands_by((channel, Some(key)), kit, row, scratch)?.map(|own| own.0) {
        if said.recovery.words() != was.words() {
            return Err(format!(
                "release {} stands, and by its manifest it speaks version {}, hears {}, reads the state in form {} and names the build {}{}. `recovery` says otherwise",
                stands.generation,
                was.speaks,
                span(was.hears),
                span(was.reads),
                was.build,
                match &was.running {
                    Some(running) => format!(", with its receipts in {}", running.place),
                    None => String::new(),
                }
            ));
        }
    }
    said.recovery.release = stands.generation;
    said.recovery.digest.clone_from(&stands.digest);
    let mut others = said.with.iter();
    if let Some(other) = others.find(|other| *other == kit || !head.kits.contains_key(*other)) {
        return Err(format!(
            "it names {other} in `with`, which is no other kit of this channel"
        ));
    }
    let mut files = Vec::new();
    lay::paths(asked.tree, "", &mut files)?;
    let manifest = Manifest {
        form: FORM,
        source: channel.source.clone(),
        kit: kit.to_owned(),
        release,
        digest: digest.to_owned(),
        contract: asked.contract.to_owned(),
        checks: asked.checks.clone(),
        files: files.into_iter().collect(),
        said,
    };
    manifest.sound()?;
    apart((channel, key), head, &manifest, scratch)?;
    match Channel::sealed_length(&manifest)? > MAX_ENVELOPE {
        true => Err(
            "its manifest is too long for a signed text. A component of fewer files has the room"
                .into(),
        ),
        false => Ok(manifest),
    }
}

/// What the release that stands by ROW sends and hears, and after it the same of the one that a `stop` leads to, as far as a manifest says it. None:
/// no direct release was active or waits.
fn stands_by(
    (channel, key): (&Channel, Option<&Path>),
    kit: &str,
    row: &Row,
    scratch: &Path,
) -> Res<Option<(Way, Option<Way>)>> {
    let read = |sealed: &Sealed| match key {
        Some(key) => kept(channel, key, kit, sealed, scratch),
        None => manifest(channel, kit, sealed, scratch),
    };
    if let Some(active) = row.active() {
        let own = read(active)?;
        return Ok(Some((own.way(), Some(own.said.recovery))));
    }
    // What stands is the way back of the one that waits, and of the one whose `stop` led there.
    let direct = row.direct.iter();
    let all = direct.flat_map(|direct| direct.by.iter().chain(&direct.installs));
    let mut all = all.filter_map(|sealed| Some(read(sealed).ok()?.said.recovery));
    let own = all.find(|way| way.release == row.stands_at());
    Ok(own.map(|way| (way, None)))
}

/// Refuses the name of a build that an earlier release has, one without a manifest among them, by the word of the one whose way back it was. It looks at the last
/// ones, since a process can live for days.
fn named_alone(at: (&Channel, &Path), own: &Manifest, scratch: &Path) -> Res<()> {
    let mut beside = copies(at.0, at.1, &own.kit);
    for n in (1..own.release).rev().take(STEPS) {
        let other = match beside.remove(&n) {
            Some(other) => Some(other),
            None => numbered(at.0, &own.kit, n, scratch)?,
        };
        let Some(other) = other else { continue };
        let way = &other.said.recovery;
        for (build, digest, release) in [
            (&other.said.build, &other.digest, n),
            (&way.build, &way.digest, way.release),
        ] {
            // The same tree shipped again is the same build.
            if *build == own.said.build && *digest != own.digest {
                return Err(alike(build, release));
            }
        }
    }
    Ok(())
}

/// Refuses a manifest that names a file or a launcher of another component.
fn apart(
    (channel, key): (&Channel, &Path),
    head: &Head,
    own: &Manifest,
    scratch: &Path,
) -> Res<()> {
    let mine = own.places();
    for (kit, row) in head.kits.iter().filter(|(kit, _)| **kit != own.kit) {
        for sealed in row.sealed().into_iter().chain(row.active()) {
            let other = kept(channel, key, kit, sealed, scratch)?;
            if let Some(both) = mine.intersection(&other.places()).next() {
                return Err(format!(
                    "{both} belongs to release {} of {kit}. A file has one component",
                    other.release
                ));
            }
        }
    }
    Ok(())
}

/// Each `stop` that ended the tree DIGEST of KIT, by the publisher's copies of the heads beside KEY. So both roles read it for each channel that this machine signs.
fn stopped(key: &Path, kit: &str, digest: &str) -> String {
    let line = |(source, stop): (String, Back)| {
        format!(
            "a `stop` ended this very tree in {source}: {}\n",
            shown(&stop.sentence())
        )
    };
    stops_on(key, kit, digest).into_iter().map(line).collect()
}

fn stops_on(key: &Path, kit: &str, digest: &str) -> Vec<(String, Back)> {
    let mut all = Vec::new();
    for (head, manifests) in head::copies(key) {
        let halts = head.kits.get(kit).into_iter().flat_map(Row::halts).cloned();
        let halts: Vec<_> = halts.chain(head::dropped(&manifests, kit)).collect();
        if halts.is_empty() {
            continue;
        }
        let own = copies_in(&manifests, &head.source, kit);
        let ended = halts
            .into_iter()
            .filter(|stop| own.get(&stop.of).is_some_and(|own| own.digest == digest));
        all.extend(ended.map(|stop| (head.source.clone(), stop)));
    }
    all
}

/// The numbers of the row at the last look, and what `back::stops_on` gave there.
type Looked = (Vec<u64>, Vec<(Back, bool)>);

/// `Stops` searches `channel` first, then the sources returned by `stops_on(key, kit, digest)`.
struct Stops<'a> {
    channel: &'a Channel,
    key: &'a Path,
    kit: &'a str,
    digest: &'a str,
    scratch: &'a Path,
    own: RefCell<Option<Looked>>,
}

impl Stops<'_> {
    /// `from` returns the first `stop` whose parsed `at` is at or after `from`. It calls `back::stops_on` on the first lookup and whenever
    /// the standing release or the sequence of stopped releases changes.
    fn from(&self, row: &Row, from: SystemTime) -> Res<Option<(String, Back, bool)>> {
        let (channel, kit, digest) = (self.channel, self.kit, self.digest);
        let now: Vec<_> = [row.stands_at()]
            .into_iter()
            .chain(row.halts().map(|stop| stop.of))
            .collect();
        let mut own = self.own.borrow_mut();
        if own.as_ref().is_none_or(|(then, _)| *then != now) {
            let read = back::stops_on(channel, kit, row, digest, self.scratch)?;
            *own = Some((now, read));
        }
        let own = own.iter().flat_map(|(_, stops)| stops);
        let own = own.map(|(stop, known)| (channel.source.clone(), stop.clone(), *known));
        let copies = stops_on(self.key, kit, digest).into_iter();
        let mut all = own.chain(copies.map(|(source, stop)| (source, stop, true)));
        Ok(all.find(|(_, stop, _)| parse_rfc3339(&stop.at).is_some_and(|at| at >= from)))
    }

    /// A matching `stop` ends the parcel when its parsed `at` is at or after `parcel.release.ready_at`. If `ready_at` fails to parse, `has_ended`
    /// uses `SystemTime::UNIX_EPOCH` as the cutoff.
    fn has_ended(&self, row: &Row, parcel: &Parcel) -> Res<bool> {
        let from = parse_rfc3339(&parcel.release.ready_at).unwrap_or(SystemTime::UNIX_EPOCH);
        Ok(self.from(row, from)?.is_some())
    }
}

/// A matching `stop` blocks shipment when its parsed `at` timestamp is at or after the shipping machine's current time.
fn early(stops: &Stops, row: &Row) -> Res<Option<String>> {
    let now = SystemTime::now();
    let Some((source, stop, known)) = stops.from(row, now)? else {
        return Ok(None);
    };
    let what = match known {
        true => "this very tree".to_owned(),
        false => format!("release {}, whose tree nothing names any more,", stop.of),
    };
    Ok(Some(format!(
        "the `stop` of {what} in {source} has the time {}, and the clock of this machine is at {}. So that `stop` would end this release too. Compare the \
         clocks of the machines that sign, and ship it behind that time",
        stop.at,
        rfc3339(now)
    )))
}

/// The channels of KEY that have KIT and that a call over CHANNELS leaves out, by the publisher's copies of their heads, each with the end of its head.
fn left_out(channels: &[&Channel], key: &Path, kit: &str) -> BTreeMap<String, String> {
    let all = head::copies(key).into_iter().map(|(head, _)| head);
    let all = all.filter(|head| head.kits.contains_key(kit));
    let all = all.filter(|head| channels.iter().all(|channel| channel.source != head.source));
    all.map(|head| (head.source, head.expires)).collect()
}

/// Writes what the texts of a later call go by where CHANNEL shows a HEAD that another machine of this publisher signed: the manifest of each release that a
/// `stop` ended, which alone has its tree, and then that head beside KEY. A fault leaves the earlier copy, so the next pass tries it again.
pub fn learn(channel: &Channel, key: &Path, head: &Head, scratch: &Path) -> Res<()> {
    for (kit, row) in &head.kits {
        let has = copies(channel, key, kit);
        for stop in row.halts().filter(|stop| !has.contains_key(&stop.of)) {
            // A trial has none.
            let Some(own) = numbered(channel, kit, stop.of, scratch)? else {
                continue;
            };
            let text = own.text()?;
            let file = head::beside(channel, key, "manifests")?.join(sum(&text)?);
            files::directory(files::directory_of(&file))?;
            files::write(&file, text.as_bytes(), 0o600)?;
        }
    }
    head::copied(channel, key, head).map_or(Ok(()), Err)
}

/// What both roles look at: the release, what follows from its manifest, the hosts that go without it, and those of KNOWN that no target names.
fn act(manifest: &Manifest, asked: &Asked, known: &BTreeSet<&str>) -> Res<String> {
    let mut brief = serde_json::to_value(manifest).at("manifest")?;
    brief["files"] = manifest.files.len().into();
    let mut act = format!(
        "ship --direct {} release {}: each host with the kit installs it at its next pass, and none runs it ahead of `activate`\nthe tree {}\n",
        manifest.kit, manifest.release, manifest.digest
    );
    act += &format!(
        "the manifest {}, here with the number of its files: {brief}\n",
        sum(&manifest.text()?)?
    );
    for (host, why) in &asked.fenced {
        act += &fence(host, why);
    }
    let more = known.iter().filter(|host| {
        !manifest.said.targets.hosts.contains_key(**host) && !asked.fenced.contains_key(**host)
    });
    let more: Vec<_> = more.map(|host| shown(host)).collect();
    if !more.is_empty() {
        act += &format!(
            "these hosts have the kit and are no target of the manifest, and they install it too: {}\n",
            more.join(", ")
        );
    }
    if asked.open {
        act += "its files that are closed to other logins go with it\n";
    }
    Ok(act + &format!("for: {}\n", shown(asked.from)))
}

/// A call that is in force.
pub struct Done {
    pub said: Vec<String>,
    /// What it did not write behind that. The same call writes it.
    pub short: Option<String>,
}

/// Signs the release of ASKED and its manifest, and names both in the head. Each host with the kit installs it then.
pub fn ship(
    channel: &Channel,
    key: &Path,
    asked: Asked,
    passed: Option<&Passed>,
    scratch: &Path,
) -> Res<Done> {
    let kit = asked.kit;
    channel::admits(kit, asked.contract, &asked.checks)?;
    if kit == SELF {
        return Err(format!(
            "{SELF}: the store's own program goes through its stages, so that a broken reader finds its repair"
        ));
    }
    let begun = rfc3339(SystemTime::now());
    let source = &fs::canonicalize(asked.tree).at(asked.tree.display())?;
    let digest = &*may_ship(source, key, asked.open)?;
    let tree = &crate::owner_rows::pinned(source, digest, scratch)?;
    if crate::owner_rows::active() && channel::holds_key(tree, key)? {
        return Err("a file of the pinned tree is the private key".into());
    }
    let asked = Asked { tree, ..asked };
    let seen = head::look_with(channel, key, scratch)?;
    if let Some(host) = refuses(&seen) {
        return Err(format!(
            "{kit}: the store of {host} would refuse the whole head with a direct release in it. Ship {SELF} there first"
        ));
    }
    let own = |head: &Head| -> Option<(Sealed, String)> {
        let direct = head.kits.get(kit)?.direct.as_ref()?;
        let own = direct.installs.clone()?;
        let same = own.release.digest == digest && direct.fenced == asked.fenced;
        same.then(|| (own, direct.until.clone()))
    };
    let head = head::current(channel, key, scratch)?.0;
    let head = head.ok_or("the channel has no head yet, and `sign` makes it")?;
    let stops = &Stops {
        channel,
        key,
        kit,
        digest,
        scratch,
        own: RefCell::default(),
    };
    // The same call again finds its work done.
    if let Some((sealed, until)) = own(&head) {
        let again = Some(sealed.release.generation);
        let manifest = drawn(stops, &head, &asked, again).at(kit)?;
        if sum(&manifest.text()?)? == sealed.manifest {
            return Ok(Done {
                said: told(&manifest, &asked.fenced, &until),
                short: head::copied(channel, key, &head),
            });
        }
    }
    let manifest = drawn(stops, &head, &asked, None).at(kit)?;
    named_alone((channel, key), &manifest, scratch).at(kit)?;
    let known = hosts(&manifest, &seen);
    let below = known
        .iter()
        .filter_map(|host| Some(((*host).to_owned(), deaf_at(&seen, host)?)));
    covered(&below.collect(), &known, &asked.fenced, passed.is_none()).at(kit)?;
    let act = act(&manifest, &asked, &known)? + &stopped(key, kit, digest);
    let state = |head: &Head| head.kits.get(kit).map(|row| row.state(&channel.source));
    looked::takes(passed, &act, &[state(&head).unwrap_or_default()])?;

    let archive = scratch.join(format!("{kit}.sent"));
    channel::pack(tree, &archive)?;
    let (bytes, packed) = sha256(fs::File::open(&archive).at("archive")?).at("archive")?;
    let place = format!("{kit}/archives/{packed}.tar.zst");
    // A call that was cut off can have left the record of `manifest.release` with another archive of the same tree.
    let left = channel.parcel(kit, &format!("releases/{}", manifest.release), scratch)?;
    let left =
        left.filter(|(parcel, _)| parcel.release.digest == digest && parcel.archive != packed);
    let left = left.map(|(parcel, _)| {
        (
            format!("{kit}/archives/{}.tar.zst", parcel.archive),
            parcel.archive,
        )
    });
    let (place, packed) = match left {
        Some(left) if channel.version(&left.0, scratch)? != When::Absent => left,
        _ => {
            // The turn of the key is free while the archive goes up, so a `stop` and a `freeze` go through.
            channel.put(&archive, &place, When::Always)?;
            (place, packed)
        }
    };
    files::remove(&archive)?;
    let done = (|| {
        // A host can report another build while the archive uploads. Reading every report takes longer than the turn may last.
        let seen = head::look_with(channel, key, scratch)?;
        if let Some(host) = refuses(&seen) {
            return Err(format!("the store of {host} would refuse the whole head with a direct release in it. Ship {SELF} there first"));
        }
        let known = hosts(&manifest, &seen);
        let below = known.iter();
        let below = below.filter_map(|host| Some(((*host).to_owned(), deaf_at(&seen, host)?)));
        let fenced = asked.fenced.keys().map(String::as_str);
        let known = known.iter().copied().chain(fenced).collect();
        covered(&below.collect(), &known, &asked.fenced, false)?;
        let _turn = channel::turn(key)?;
        let (head, over) = head::current(channel, key, scratch)?;
        let mut head = head.ok_or("the channel has no head any more")?;
        looked::takes(passed, &act, &[state(&head).unwrap_or_default()])?;
        let again = Some(manifest.release);
        // The modes of the source are the author's word on disclosure. The checked copy is private by design.
        if may_ship(source, key, asked.open)? != digest
            || drawn(stops, &head, &asked, again)? != manifest
        {
            return Err("its tree or its channel changed behind the check by two roles".into());
        }
        if channel.version(&place, scratch)? == When::Absent {
            return Err("its archive went from the channel meanwhile. Run this again".into());
        }
        // The upload can restore an archive that a `withdraw` deleted since `begun`.
        let last = manifest.release - 1;
        if let Some(word) = channel.known(key, kit, (digest, &begun), last, scratch)?.1 {
            return Err(word);
        }
        let _rows = crate::door::proof(channel, kit, digest)?;
        let text = manifest.text()?;
        let sealed = Sealed {
            release: Named {
                generation: manifest.release,
                digest: digest.to_owned(),
            },
            manifest: sum(&text)?,
        };
        let until = rfc3339(SystemTime::now() + WAITS);
        let row = head.kits.entry(kit.to_owned()).or_default();
        row.direct = Some(head::Direct {
            installs: Some(sealed.clone()),
            until: until.clone(),
            fenced: asked.fenced.clone(),
            ..row.direct.take().unwrap_or_default()
        });
        head::room(&head)?;
        let file = scratch.join("manifest");
        channel.seal(key, &manifest, &file)?;
        let name = object(kit, manifest.release);
        let over_own = channel.version(&name, scratch)?;
        channel.put(&file, &name, over_own)?;
        kept(channel, key, kit, &sealed, scratch)?;
        let release = Release {
            kit: kit.to_owned(),
            contract: asked.contract.to_owned(),
            generation: manifest.release,
            digest: digest.to_owned(),
            ready_at: rfc3339(SystemTime::now()),
            checks: asked.checks.clone(),
            more: BTreeMap::new(),
        };
        let sent = (packed.clone(), bytes);
        let parcel = Parcel::of(release, sent, &channel.source, asked.from);
        channel.seal(key, &parcel, &file)?;
        let name = format!("{kit}/releases/{}.json", manifest.release);
        channel.put(&file, &name, When::Absent)?;
        // Another call can have taken the number in between, and a cut off one of the same tree has left the same record.
        let there = channel.numbered(kit, &sealed.release, scratch)?;
        let same = (there.release).carries(digest, asked.contract, &asked.checks);
        let same = same && there.archive == packed && there.from == asked.from;
        let row = head.kits.get(kit).cloned().unwrap_or_default();
        if !same || stops.has_ended(&row, &there)? || there.withdrawn.is_some() {
            return Err(format!(
                "another call took the number {} meanwhile. Run this one again",
                manifest.release
            ));
        }
        if let Some(passed) = passed {
            passed.lay(channel, key, scratch)?;
        }
        Ok(Done {
            short: head::sign_there(channel, key, &mut head, over, scratch)?,
            said: told(&manifest, &asked.fenced, &until),
        })
    })();
    done.map_err(|why: String| {
        let of = (digest, &*rfc3339(SystemTime::now()));
        match channel.cleanse(key, kit, of, (&packed, false), scratch) {
            Ok(_) => format!("{kit}: {why}"),
            Err(other) => {
                format!("{kit}: {why}. Its archive can still lie in the channel: {other}")
            }
        }
    })
}

/// Lets the release OF end in ROW, whose `stop` leads to TO, and notes what it can have left at a host. An error says why TO is no way back: its
/// manifest names another one, or TO does not understand what a release left that was stopped since TO stood. The answer is what a reader has to know.
/// Who has no KEY of the publisher reads the manifest in the channel alone.
pub fn ends(
    (channel, key): (&Channel, Option<&Path>),
    kit: &str,
    (row, of): (&mut Row, u64),
    to: &Named,
    scratch: &Path,
) -> Res<Option<String>> {
    let active = row.active().cloned();
    let Some(direct) = &mut row.direct else {
        return Ok(None);
    };
    let to = to.generation;
    if let Some(lost) = direct.left.lost.filter(|lost| to < *lost) {
        return Err(format!(
            "The manifest of release {lost} did not read as that one was stopped, so nothing says whether release {to} reads what it left"
        ));
    }
    let Some(active) = active else {
        return match direct.left.wrote.is_empty() {
            true => Ok(None),
            false => Err(format!(
                "Release {of} has no manifest, so nothing says whether release {to} reads what a later release wrote, which was stopped"
            )),
        };
    };
    let own = match key {
        Some(key) => kept(channel, key, kit, &active, scratch),
        None => manifest(channel, kit, &active, scratch),
    };
    let own = match own {
        Ok(own) => own.said,
        Err(why) if !direct.left.sent.is_empty() || !direct.left.wrote.is_empty() => {
            return Err(format!("{why}. So nothing says whether release {to} reads what an earlier release left, which was stopped"))
        }
        // The pair was compared at the activation, and a `stop` waits for no file.
        Err(why) => {
            direct.left.lost = Some(of);
            return Ok(Some(format!(
                "{why}. So no record has what release {of} sent and wrote, and a `stop` of release {to} freezes the kit"
            )));
        }
    };
    let way = own.recovery;
    if way.release != to {
        return Err(format!(
            "The manifest of release {of} has release {} as its way back, and says nothing of release {to}",
            way.release
        ));
    }
    let mut left = direct.left.clone();
    left.sent.insert(own.speaks);
    left.wrote.insert(own.state.writes);
    if let Some(form) = left.wrote.iter().find(|form| !within(way.reads, **form)) {
        return Err(format!(
            "A host can have state in form {form} of a release that was stopped, and release {to} reads {}",
            span(way.reads)
        ));
    }
    if let Some(version) = left
        .sent
        .iter()
        .find(|version| !within(way.hears, **version))
    {
        return Err(format!(
            "A message of version {version} can lie at a host from a release that was stopped, and release {to} hears {}",
            span(way.hears)
        ));
    }
    direct.left = left;
    Ok(None)
}

/// One release of a component as another one meets it.
struct Speaker {
    who: String,
    speaks: u64,
    hears: Range,
}

impl Speaker {
    /// Why this one and OTHER do not understand each other.
    fn deaf_to(&self, other: &Speaker) -> Option<String> {
        let one = |to: &Speaker, from: &Speaker| {
            (!within(to.hears, from.speaks)).then(|| {
                format!(
                    "{} hears {}, and {} speaks version {}",
                    to.who,
                    span(to.hears),
                    from.who,
                    from.speaks
                )
            })
        };
        one(self, other).or_else(|| one(other, self))
    }
}

impl Speaker {
    fn of(kit: &str, way: &Way) -> Speaker {
        Speaker {
            who: format!("{kit} release {}", way.release),
            speaks: way.speaks,
            hears: way.hears,
        }
    }
}

/// What stands of the component KIT under HEAD, and what a `stop` of that leads to.
fn stands_of(
    at: (&Channel, Option<&Path>),
    head: &Head,
    kit: &str,
    scratch: &Path,
) -> Res<Vec<Speaker>> {
    let row = head.kits.get(kit);
    let own = row
        .map(|row| stands_by(at, kit, row, scratch))
        .transpose()?;
    let (stands, back) = own.flatten().ok_or_else(|| {
        format!(
            "nothing says which messages {kit} reads, since no direct release of it is installed or active. Its author ships one first"
        )
    })?;
    let all = [stands].into_iter().chain(back);
    Ok(all.map(|way| Speaker::of(kit, &way)).collect())
}

/// The other components under HEAD whose manifest names KIT in `with`. One that KIT does not name exchanges messages with it all the same.
fn callers(
    (channel, key): (&Channel, Option<&Path>),
    head: &Head,
    kit: &str,
    scratch: &Path,
) -> Res<BTreeSet<String>> {
    let mut all = BTreeSet::new();
    for (other, row) in head.kits.iter().filter(|(other, _)| *other != kit) {
        for sealed in row.manifests() {
            let own = match key {
                Some(key) => kept(channel, key, other, sealed, scratch),
                None => manifest(channel, other, sealed, scratch),
            };
            if own?.said.with.contains(kit) {
                all.insert(other.clone());
            }
        }
    }
    Ok(all)
}

/// The other components under HEAD that a release of KIT exchanges messages with: those of WITH, and each one that names it.
fn peers(
    at: (&Channel, Option<&Path>),
    head: &Head,
    (kit, with): (&str, &BTreeSet<String>),
    scratch: &Path,
) -> Res<BTreeSet<String>> {
    let mut all = callers(at, head, kit, scratch).at(&at.0.source)?;
    all.extend(with.iter().cloned());
    Ok(all)
}

/// Whether no host of SEEN has KIT any more. So nobody hears or sends there.
fn nobody(seen: &Seen, kit: &str) -> bool {
    let mut reports = seen.reports.iter().flatten().chain(seen.before());
    let mut marks = seen.forgotten(false);
    !reports.any(|report| seen.has(report, kit) != Some(false))
        && !marks.any(|mark| head::had(mark, kit) != Some(false))
}

/// When the host's removal mark contains a `forgotten` string, the host's next report ends the wait. Otherwise, `clock` supplies the deadline for `who`.
fn ends_by(seen: &Seen, host: &str, began: &str, who: (&str, &str)) -> String {
    let mark = seen.removed.get(host);
    match mark.and_then(|mark| mark["forgotten"].as_str()) {
        Some(why) => format!(
            "The publisher forgot {}: {}. Its next report ends this, and `forget` with --gone where it is gone for good",
            shown(host),
            shown(why)
        ),
        None => clock(began, who),
    }
}

fn gone(seen: &Seen, kit: &str) -> BTreeSet<String> {
    let marks = seen.forgotten(true);
    let marks = marks.filter(|mark| head::had(mark, kit) != Some(false));
    let why = |mark: &Value| shown(mark["forgotten"].as_str().unwrap_or_default());
    marks
        .map(|mark| format!("{GONE}{}: {}", shown(head::host_of(mark)), why(mark)))
        .collect()
}

/// One that OURS can leave without hearing, since no report proves that the two hear each other: a host, or a campaign there, and what is not proved. No text here
/// has a time or a count that changes by itself, so a party that stays the same reads the same.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Party {
    host: String,
    /// None: the host as a whole.
    campaign: Option<String>,
    why: String,
    /// The files that whoever keeps the host removes to end it. Their names change from one look to the next, so no text for both roles has them.
    files: Option<String>,
}

impl Party {
    fn name(&self) -> String {
        match &self.campaign {
            Some(campaign) => format!("{}/{campaign}", self.host),
            None => self.host.clone(),
        }
    }

    fn line(&self) -> String {
        shown(&format!("{}: {}", self.name(), self.why))
    }

    /// What is not proved, with the act that ends it where a file is the cause.
    fn whole(&self) -> String {
        let files = self.files.as_ref();
        let act = files.map(|files| format!(". {}{files}", facts::REMOVE));
        self.why.clone() + &act.unwrap_or_default()
    }

    /// The reason of the author who leaves it behind, by its name and by that of its host.
    fn left(&self, behind: &Fences) -> Option<String> {
        let own = self.campaign.is_some().then(|| self.name());
        let all = own.iter().chain([&self.host]);
        let all: Vec<_> = all.filter_map(|name| behind.get(name)).cloned().collect();
        (!all.is_empty()).then(|| all.join(". Of its host: "))
    }
}

/// Who ends what PARTIES have at one campaign: TAKES, where a release is missing or LATE says so, and whoever keeps the host, where a file does not read.
fn hands(takes: &str, parties: &[Party], late: bool) -> (String, &'static str) {
    let files = parties.iter().any(|party| party.files.is_some());
    let takes = (late || parties.iter().any(|party| party.files.is_none())).then_some(takes);
    match (takes, files) {
        (None, _) => ("Whoever keeps that host removes these files".into(), SEES),
        (Some(takes), false) => (takes.into(), HANDS),
        (Some(takes), true) => (
            format!("{takes}, and whoever keeps that host removes these files"),
            BOTH,
        ),
    }
}

/// What REPORT says of the component KIT for CAMPAIGN.
fn component<'a>(report: &'a Value, campaign: &str, kit: &str) -> &'a Value {
    let mut rows = report["components"].as_array().into_iter().flatten();
    let row = rows.find(|row| row["campaign"] == *campaign && row["kit"] == *kit);
    row.unwrap_or(&Value::Null)
}

/// Each release that REPORT counts among the live processes of ROW. None: one that no release there has. Err: the report does not say it.
fn lives(row: &Value) -> Result<Vec<Option<u64>>, ()> {
    let all = row["loaded"].as_object().ok_or(())?;
    let all = all.iter().filter(|(_, count)| count.as_u64() != Some(0));
    Ok(all.map(|(release, _)| release.parse().ok()).collect())
}

/// What is not proved of CAMPAIGN by REPORT, each fact by itself: that what it starts, and each process of it, hears OURS, and that OURS hears them. OURS has the
/// number OWN.
fn unproved(
    (report, campaign, kit): (&Value, &str, &str),
    (ours, own): (&Speaker, Option<u64>),
    ways: &BTreeMap<u64, Way>,
) -> Vec<(String, Option<String>)> {
    let (join, row) = (
        Join::of(report, campaign, kit),
        component(report, campaign, kit),
    );
    let deaf = |n: u64| {
        let way = ways.get(&n).filter(|_| Some(n) != own);
        match way {
            Some(way) => ours.deaf_to(&Speaker::of(kit, way)),
            None if Some(n) == own => None,
            None => Some("no manifest says which messages it sends and hears".into()),
        }
    };
    let mut all = Vec::new();
    match join.holds() {
        Some((n, _)) => all.extend(deaf(n).map(|why| format!("it has {kit} release {n}: {why}"))),
        None if join.directory.is_some() => all.push(format!(
            "it has no release of {kit}, and it goes on with its own files, of which nothing says what they hear"
        )),
        None if row["closed"] == true => all.push(format!(
            "it has no release of {kit}, and it starts nothing, since its launchers are closed"
        )),
        None => all.push(format!(
            "it has no release of {kit}. It starts its own program until its first pass behind an activation, and nothing from then on"
        )),
    }
    let changed = join.directory.and_then(|row| row["changed"].as_array());
    let changed = changed.into_iter().flatten().filter_map(Value::as_str);
    let changed = changed.collect::<Vec<_>>().join(", ");
    if !changed.is_empty() {
        all.push(format!(
            "it has changed {changed}, and nothing says what that hears"
        ));
    } else if join.own() {
        all.push("it has a revision of its own, and nothing says what that hears".into());
    }
    let launchers = row["launchers"].as_array().into_iter().flatten();
    let launchers = launchers.filter_map(Value::as_str);
    all.extend(
        launchers
            .filter(|why| why.contains(attach::NOT_OURS))
            .map(str::to_owned),
    );
    let mut files = None;
    match lives(row) {
        Ok(lives) => all.extend(lives.into_iter().filter_map(|release| match release {
            Some(n) => Some(format!("a process of release {n} lives there: {}", deaf(n)?)),
            None => Some("a process of no release that is known there lives, and nothing says what it hears".into()),
        })),
        Err(()) => {
            // The names of the files behind it change from one look to the next.
            let unread = row["unread"].as_array().into_iter().flatten().filter_map(Value::as_str);
            let unread = unread.filter(|why| why.starts_with(facts::BLIND)).collect::<Vec<_>>();
            let why = unread.first().and_then(|why| why.split(": ").next());
            let why = why.map_or(String::new(), |why| format!(", since {}", shown(why)));
            let named = unread.iter().filter_map(|why| Some(shown(why.split_once(facts::REMOVE)?.1)));
            let named = named.collect::<Vec<_>>().join("; ");
            let why = format!("its report does not say which processes live there{why}");
            files = Some((why, (!named.is_empty()).then_some(named)));
        }
    }
    let all = all.into_iter().map(|why| (why, None));
    all.chain(files).collect()
}

/// Each party of KIT that OURS can leave behind by the hosts of SEEN, those of TARGETS among them. A host that is silent counts, whatever it had, since nothing
/// says what it has now.
fn parties(
    seen: &Seen,
    kit: &str,
    ours: (&Speaker, Option<u64>),
    ways: &BTreeMap<u64, Way>,
    targets: &BTreeMap<String, BTreeSet<String>>,
) -> BTreeSet<Party> {
    let mut all = BTreeSet::new();
    let mut add = |host: &str, campaign: Option<&str>, why: String| {
        let (host, campaign) = (host.to_owned(), campaign.map(str::to_owned));
        all.insert(Party {
            host,
            campaign,
            why,
            files: None,
        });
    };
    let (mut known, mut open) = (BTreeSet::new(), Vec::new());
    let reports = seen.reports.iter().flatten().chain(seen.before());
    for report in reports.filter(|report| !head::is_unknown(report)) {
        let host = head::host_of(report);
        known.insert(host);
        let silent = back::silent(report).filter(|_| !seen.lost.contains_key(host));
        if let Some(why) = silent {
            add(
                host,
                None,
                format!("{why}, so nothing says what it has now"),
            );
        }
        let own = back::campaigns(report, kit);
        // It can be the one of a further campaign, and the last whole report says whether the host has the kit.
        if report["faults"]["joins"].is_array() && seen.has(report, kit) != Some(false) {
            add(
                host,
                None,
                "a record of a join there does not read, so nothing says which campaigns it has"
                    .into(),
            );
        }
        if own.is_empty() && head::has_kit(report, kit) {
            add(
                host,
                None,
                format!("it has a join of {kit}, and its report says nothing on the campaign"),
            );
        }
        for campaign in &own {
            let all = unproved((report, campaign, kit), ours, ways).into_iter();
            open.extend(all.map(|(why, files)| Party {
                host: host.to_owned(),
                campaign: Some((*campaign).to_owned()),
                why,
                files,
            }));
        }
        for campaign in targets.get(host).into_iter().flatten() {
            if !own.contains(campaign.as_str()) {
                add(host, Some(campaign), format!("it is a target and has no join of {kit}, so what starts there is no release of the store"));
            }
        }
    }
    for host in seen.lost.keys() {
        add(
            host,
            None,
            "its report does not read, so nothing says what it has now".into(),
        );
    }
    for mark in seen.forgotten(false) {
        let host = head::host_of(mark);
        if head::had(mark, kit) == Some(false) && !targets.contains_key(host) {
            continue;
        }
        known.insert(host);
        // A removal mark records past holdings; the forgotten host's current holdings remain unknown.
        let why = match mark["last"].as_str() {
            Some(at) => format!("no report since {at}, so nothing says what it has now"),
            None => format!(
                "the publisher forgot it at {}, so nothing says what it has now",
                mark["removed"].as_str().unwrap_or("no known time")
            ),
        };
        add(host, None, why);
    }
    for host in targets.keys() {
        if !known.contains(host.as_str()) && !seen.lost.contains_key(host) {
            add(host, None, "it is a target and has no report".into());
        }
    }
    all.extend(open);
    all
}

/// The releases of KIT that the hosts of SEEN have or run.
fn held(seen: &Seen, kit: &str) -> BTreeSet<u64> {
    let mut all = BTreeSet::new();
    for report in seen.reports.iter().flatten().chain(seen.before()) {
        for campaign in back::campaigns(report, kit) {
            all.extend(Join::of(report, campaign, kit).holds().map(|(n, _)| n));
            let lives = lives(component(report, campaign, kit));
            all.extend(lives.into_iter().flatten().flatten());
        }
    }
    all
}

/// The rows of KIT in the reports of SEEN, each with its host.
fn components<'a>(seen: &'a Seen, kit: &'a str) -> impl Iterator<Item = (&'a str, &'a Value)> {
    let reports = seen.reports.iter().flatten().chain(seen.before());
    reports.flat_map(move |report| {
        let rows = report["components"].as_array().into_iter().flatten();
        let rows = rows.filter(move |row| row["kit"] == *kit);
        rows.map(move |row| (head::host_of(report), row))
    })
}

/// The word on KIT where some host has it as files that no launcher starts and some release of it leaves no receipts: one of the last ones that a host
/// knows, OWN, which is the one that goes out or is active, or the way back of that. A session of an earlier release lives through each later one.
fn uncounted(seen: &Seen, kit: &str, own: Option<&Manifest>) -> Option<String> {
    let reports = seen.reports.iter().flatten().chain(seen.before());
    let mut joins = reports.flat_map(|report| {
        let own = back::campaigns(report, kit).into_iter();
        own.map(move |campaign| Join::of(report, campaign, kit))
    });
    if !joins.any(|join| join.directory.is_some()) {
        return None;
    }
    let rows = components(seen, kit).flat_map(|(_, row)| row["uncounted"].as_array());
    let mut all: BTreeSet<_> = rows.flatten().filter_map(Value::as_u64).collect();
    if let Some(Manifest { release, said, .. }) = own {
        let way = &said.recovery;
        all.extend(said.running.is_none().then_some(*release));
        all.extend(way.running.is_none().then_some(way.release));
    }
    let all: Vec<_> = all.iter().map(u64::to_string).collect();
    (!all.is_empty()).then(|| {
        format!(
            "nothing counts the processes of {kit} release {}, since these leave no receipts. So one of them can live at each host unseen",
            all.join(", ")
        )
    })
}

/// What a report counts as a process of OWN, and at how many hosts of SEEN a receipt was ever read. A process that began another way is in no report, so this is
/// the one word on it. Where both roles passed a line with fewer hosts, that one stands.
fn counted(seen: &Seen, own: &Manifest, passed: Option<&Passed>) -> String {
    let kit = &*own.kit;
    let line = format!("a report counts each process of {kit} that a launcher of the store started, and each release that a child of one still holds");
    let Some(running) = &own.said.running else {
        return format!("{line}. A process that began another way is in no report\n");
    };
    let mark = format!(
        "{line}, and each receipt in {} with `{}`. A process that leaves none there, as a session from ahead of its join, is in no report. A receipt was ever \
         read at ",
        running.place, running.build
    );
    let has = components(seen, kit).filter(|(_, row)| row["receipt"] == true);
    let has: BTreeSet<_> = has.map(|(host, _)| host).collect();
    let all: BTreeSet<_> = components(seen, kit).map(|(host, _)| host).collect();
    let was = looked::line(passed, &mark).filter(|line| {
        let was = line[mark.len()..].split(' ').next();
        was.and_then(|was| was.parse().ok())
            .is_some_and(|was: usize| was <= has.len())
    });
    let now = format!("{mark}{} of {} hosts", has.len(), all.len());
    was.map_or(now, str::to_owned) + "\n"
}

/// Each pair of releases that stand in HEADS and do not understand each other. A `stop` waits for no other component, so it can leave such a pair, and
/// two channels take a release one behind the other.
pub fn pairs(heads: &[(&Channel, &Head)], scratch: &Path) -> Vec<String> {
    let mut all = Vec::new();
    for (at, (channel, head)) in heads.iter().enumerate() {
        for (kit, row) in head.kits.iter().filter(|(_, row)| row.is_closed()) {
            let own = stands_by((channel, None), kit, row, scratch);
            all.extend(own.ok().flatten().map(|(own, _)| (at, kit, own)));
        }
    }
    let with = |at: usize, kit: &str, other: &str| {
        let (channel, head) = heads[at];
        let names = callers((channel, None), head, other, scratch);
        names.is_ok_and(|names| names.contains(kit))
    };
    let mut said = Vec::new();
    for (nth, (at, kit, own)) in all.iter().enumerate() {
        for (there, other, theirs) in &all[nth + 1..] {
            let why = Speaker::of(kit, own).deaf_to(&Speaker::of(other, theirs));
            let Some(why) = why else { continue };
            // This reads the manifest of each component, and most pairs understand each other.
            let meets = || match kit == other {
                true => at != there,
                false => with(*at, kit, other) || with(*there, other, kit),
            };
            if !meets() {
                continue;
            }
            let place = match at == there {
                true => String::new(),
                false => format!(
                    ", in {} and {}",
                    heads[*at].0.source, heads[*there].0.source
                ),
            };
            said.push(format!(
                "{why}{place}. Both stand, so messages between the two are lost until the author of one ships a cure, or a `stop` takes the other back too. {}",
                clock(&since_of(&heads[*at].1.kits[*kit]).max(since_of(&heads[*there].1.kits[*other])), ("The two authors end it", SEES))
            ));
        }
    }
    said
}

/// Each party of another component or of another channel of which no report proves that it and what stands of a component hear each other. The text of an
/// `activate` names the same ones, and the line on a component itself names those of its own channel.
pub fn met(
    channels: &[Channel],
    all: &[Res<Seen>],
    key: Option<&Path>,
    scratch: &Path,
) -> Vec<String> {
    let read = channels.iter().zip(all);
    let read = read.filter_map(|(channel, seen)| {
        let seen = seen.as_ref().ok()?;
        Some((channel, seen, seen.head.as_ref()?))
    });
    let read: Vec<_> = read.collect();
    let mut said = Vec::new();
    for (here, (channel, _, head)) in read.iter().enumerate() {
        for (kit, row) in head.kits.iter().filter(|(_, row)| row.is_closed()) {
            let own = stands_by((channel, key), kit, row, scratch);
            let Some((own, _)) = own.ok().flatten() else {
                continue;
            };
            let ours = Speaker::of(kit, &own);
            let manifest = row.active().map(|sealed| match key {
                Some(key) => kept(channel, key, kit, sealed, scratch),
                None => manifest(channel, kit, sealed, scratch),
            });
            let with = manifest.and_then(Res::ok).map(|own| own.said.with);
            let with = with.unwrap_or_default();
            let is = match row.active() {
                Some(_) => format!("{kit} release {} is active", own.release),
                None => format!("{kit} release {} stands again", own.release),
            };
            let began = since_of(row);
            for (there, (other, seen, head)) in read.iter().enumerate() {
                let at = (*other, key);
                let mut names = peers(at, head, (kit, &with), scratch).unwrap_or_default();
                names.extend((there != here).then(|| kit.clone()));
                for name in names.iter().filter(|name| !nobody(seen, name)) {
                    let Some(row) = head.kits.get(name) else {
                        continue;
                    };
                    let theirs = ways(at, name, row, &held(seen, name), scratch);
                    let none = BTreeMap::new();
                    let open = parties(
                        seen,
                        name,
                        (&ours, None),
                        &theirs.unwrap_or_default(),
                        &none,
                    );
                    let mut each = BTreeMap::<_, Vec<_>>::new();
                    for party in open {
                        each.entry(party.name()).or_default().push(party);
                    }
                    said.extend(each.into_iter().map(|(party, open)| {
                        let why: Vec<_> = open.iter().map(Party::whole).collect();
                        let (who, act) = hands("Whoever holds that campaign lets it take the release that stands there", &open, false);
                        format!(
                            "{}: {is}, and no report proves that it and {name} at {} in {} hear each other since {began}: {}. {}",
                            channel.source,
                            shown(&party),
                            other.source,
                            shown(&why.join(". ")),
                            ends_by(seen, &open[0].host, &began, (&who, act))
                        )
                    }));
                }
            }
        }
    }
    said
}

/// Why a campaign that goes back to release TO of KIT does not understand the others, by ROW. None: it does, or no direct release is active.
pub fn beside(channel: &Channel, kit: &str, row: &Row, to: u64, scratch: &Path) -> Option<String> {
    let active = row.active()?.release.generation;
    let ways = ways(
        (channel, None),
        kit,
        row,
        &BTreeSet::from([to, active]),
        scratch,
    )
    .ok()?;
    let ours = Speaker::of(kit, ways.get(&active)?);
    let why = match ways.get(&to).filter(|_| to != active) {
        Some(way) => ours.deaf_to(&Speaker::of(kit, way))?,
        None if to == active => return None,
        None => "no manifest says which messages it sends and hears".into(),
    };
    let own = manifest(channel, kit, row.active()?, scratch).ok()?;
    let way = own.said.recovery.release;
    Some(format!(
        "Release {to} and release {active}, which is active, do not understand each other: {why}. So this campaign loses the messages of the others \
         until it takes a release again. Release {way} is the way back that release {active} names"
    ))
}

/// How each line begins that names who goes without a release.
const FAILED: &str = "its checks FAILED at ";
const GONE: &str = "it counts as gone for good, so nobody asks what it hears: ";
const LEFT: &str = "it leaves behind ";
/// What stands ahead of such a line that the last activation did not have.
const NEW: &str = "new since the last activation: ";
/// What stands between a party and the word of the author on it.
const SAYS: &str = ". Its author says: ";

/// What each such line of ACT, the text on release N of KIT, says of who goes without it. The number and the reason of the author change with each release.
fn without_of(act: &str, kit: &str, n: &str) -> BTreeSet<String> {
    let lines = act
        .lines()
        .map(|line| line.strip_prefix(NEW).unwrap_or(line));
    let lines = lines.filter(|line| line.starts_with(FAILED) || line.starts_with(LEFT));
    let own = lines.map(|line| line.split(SAYS).next().unwrap_or(line));
    own.map(|line| line.replace(&format!("{kit} release {n} "), ""))
        .collect()
}

/// The same of the last release of KIT ahead of N that both roles let `activate` in CHANNEL. None: the last 30 days have no such text.
fn last(channel: &Channel, kit: &str, n: u64, scratch: &Path) -> Option<BTreeSet<String>> {
    let what = format!("activate {kit} release ");
    let act = looked::last(channel, &what, &format!("{what}{n}:"), scratch)?;
    let was = act[what.len()..].split(':').next()?;
    Some(without_of(&act, kit, was))
}

/// Where an `activate` looks.
struct Place<'a> {
    channel: &'a Channel,
    others: &'a [Channel],
    key: &'a Path,
    /// What the hosts of each channel report, `channel` first.
    seen: &'a [Seen],
    /// The hosts and campaigns that a release leaves behind, each with the reason.
    behind: &'a Fences,
    /// None: no role has passed the text yet.
    passed: Option<&'a Passed>,
    /// Who went without the release ahead of this one, by the text of that.
    last: Option<BTreeSet<String>>,
}

/// The release N of KIT that waits for its activation under HEAD, with its manifest and what both roles look at, once nothing speaks against it. The last value is the
/// refusal where a party is not proved.
fn due(
    place: &Place,
    head: &Head,
    (kit, n, why): (&str, u64, &str),
    scratch: &Path,
) -> Res<(Sealed, Manifest, String, Option<String>)> {
    let &Place {
        channel,
        others,
        key,
        seen,
        behind,
        passed,
        ref last,
    } = place;
    if let Some(why) = head.refusal(kit, "activate") {
        return Err(why);
    }
    let row = head.kits.get(kit).ok_or("the head does not name it")?;
    let Some(sealed) = row.sealed().filter(|sealed| sealed.release.generation == n) else {
        let stop = row
            .sentence(n)
            .map_or(String::new(), |stop| format!(". {stop}"));
        return Err(format!("release {n} waits for no activation{stop}"));
    };
    let until = row.direct.as_ref().map_or("", |direct| &direct.until);
    if over(until) {
        return Err(format!(
            "the time of release {n} ended at {until}. Ship it again"
        ));
    }
    let own = kept(channel, key, kit, sealed, scratch)?;
    let way = &own.said.recovery;
    if row
        .stands
        .as_ref()
        .map(|stands| (stands.generation, &stands.digest))
        != Some((way.release, &way.digest))
    {
        return Err(format!(
            "release {} stands no more, and it is the way back of release {n}. Ship it again",
            way.release
        ));
    }
    if let Some(why) = back::bars(channel, kit, row, &own.digest, scratch)? {
        return Err(why);
    }
    let named: Vec<_> = [channel].into_iter().chain(others).collect();
    let (out, ended): (BTreeMap<_, _>, BTreeMap<_, _>) = left_out(&named, key, kit)
        .into_iter()
        .partition(|(_, end)| !over(end));
    if let Some(source) = out.keys().next() {
        return Err(format!(
            "{source} has {kit} too, and this call leaves it out. Name the file of each channel with it, this one first: {}",
            out.keys().cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    let parcel = channel.numbered(kit, &sealed.release, scratch)?;
    if !back::has_tree(channel, kit, &parcel, scratch)? {
        return Err(format!(
            "the channel has the tree of release {n} no more, so a new host would get none"
        ));
    }
    apart((channel, key), head, &own, scratch)?;
    let mut act = format!(
        "activate {kit} release {n}: each host that has installed it lets it stand at its next pass, with no first host and no trial\nthe tree {}\n\
         the manifest {}: it speaks version {}, hears {}, and writes the state in form {}\n\
         the way back is release {}, which speaks version {}, hears {} and reads the state in form {}\n",
        own.digest,
        sealed.manifest,
        own.said.speaks,
        span(own.said.hears),
        own.said.state.writes,
        way.release,
        way.speaks,
        span(way.hears),
        span(way.reads)
    );
    let harm = head.frozen.as_ref();
    if harm.is_some_and(|frozen| frozen.stop_of(kit, row.stands_at()).is_some()) {
        act += &format!(
            "release {} does harm, so no `stop` of this one leads there for all that: it freezes the kit until a further cure\n",
            row.stands_at()
        );
    }
    act += &stopped(key, kit, &own.digest);
    for (source, end) in ended {
        act += &format!("it is not compared with {source}, which has {kit} too and whose head ended at {end}, so no host there takes a release\n");
    }
    act += "both roles run this pair on made hosts, with its way back ahead of the activation, right behind it, and behind the first new write\n";
    let left = row
        .direct
        .as_ref()
        .map(|direct| direct.left.clone())
        .unwrap_or_default();
    for form in left
        .wrote
        .iter()
        .filter(|form| !within(own.said.state.reads, **form))
    {
        act += &format!("a host can have state in form {form} of a release that was stopped, and this one does not read it\n");
    }
    for version in left
        .sent
        .iter()
        .filter(|version| !within(own.said.hears, **version))
    {
        act += &format!("a message of version {version} can lie at a host from a release that was stopped, and this one does not hear it\n");
    }
    if let Some(lost) = left.lost.filter(|lost| row.stands_at() < *lost) {
        act += &format!("the manifest of release {lost} did not read as that one was stopped, so nothing says what it sent and wrote and what of that lies at a host\n");
    }
    let direct = row.direct.clone().unwrap_or_default();
    let There { at, failed, .. } = ready(&seen[0], kit, sealed, &direct.fenced, shipped(&direct));
    if failed.len() >= at.len().max(1) {
        let names: Vec<_> = failed.iter().map(|host| shown(host)).collect();
        return Err(format!(
            "the checks of release {n} FAILED at {} of the {} hosts that tried it, which are half of them or more: {}. `stop` it and ship a cure, or \
             repair these hosts. Where one cannot pass them, a file KIT-STORE-HOLD of its campaign keeps what that one has, and it is none of these from \
             the next pass on. `fleet` has the reason of each",
            failed.len(),
            failed.len() + at.len(),
            names.join(", ")
        ));
    }
    // Each of these is one line, and one that is gone voids no look.
    let mut without: Vec<_> = failed
        .iter()
        .map(|host| {
            format!(
                "{FAILED}{}, so it does not take the release. `fleet` has the reason",
                shown(host)
            )
        })
        .collect();
    act += &format!(
        "it goes to {}, and it is compared with what stands there and with what each campaign has\n",
        channel.source
    );
    let with = &own.said.with;
    let mut meets = Vec::new();
    let mut lost = gone(&seen[0], kit);
    for other in peers((channel, Some(key)), head, (kit, with), scratch)? {
        lost.extend(gone(&seen[0], &other));
        match nobody(&seen[0], &other) {
            true => act += &format!("no host has {other} any more, so nobody is met there\n"),
            false => meets.push((channel, &seen[0], head.clone(), other)),
        }
    }
    for (other, seen) in others.iter().zip(&seen[1..]) {
        act += &format!(
            "it is compared with what stands in {} too, and with what each campaign has there\n",
            other.source
        );
        let head = head::current(other, key, scratch).at(&other.source)?.0;
        let Some(head) = head else {
            // When a headless channel contains a checked kit, the caller cannot determine which messages its hosts hear.
            for kit in with.iter().map(String::as_str).chain([kit]) {
                if other.newest(kit, scratch).at(&other.source)?.is_some() {
                    return Err(format!(
                        "{} has {kit} and no head, so nothing says which messages it hears there. `sign` makes the head",
                        other.source
                    ));
                }
            }
            continue;
        };
        let all = peers((other, Some(key)), &head, (kit, with), scratch)?;
        let all = all.into_iter().chain([kit.to_owned()]);
        let all: Vec<_> = all.filter(|kit| head.kits.contains_key(kit)).collect();
        lost.extend(all.iter().flat_map(|kit| gone(seen, kit)));
        let all = all.into_iter().filter(|kit| !nobody(seen, kit));
        meets.extend(all.map(|kit| (other, seen, head.clone(), kit)));
    }
    let mine = Speaker::of(kit, &own.way());
    let at = (channel, Some(key));
    let ways = |at, kit: &str, row: Option<&Row>, seen| match row {
        Some(row) => ways(at, kit, row, &held(seen, kit), scratch),
        None => Ok(BTreeMap::new()),
    };
    let own_ways = ways(at, kit, Some(row), &seen[0])?;
    let mut open = parties(
        &seen[0],
        kit,
        (&mine, Some(n)),
        &own_ways,
        &own.said.targets.hosts,
    );
    let mut unseen = BTreeSet::new();
    for (channel, seen, head, other) in meets {
        unseen.extend(
            uncounted(seen, &other, None).map(|why| format!("in {}: {why}\n", channel.source)),
        );
        let at = (channel, Some(key));
        let theirs = ways(at, &other, head.kits.get(&other), seen).at(&channel.source)?;
        open.extend(parties(
            seen,
            &other,
            (&mine, None),
            &theirs,
            &BTreeMap::new(),
        ));
        let mut all = Vec::new();
        for theirs in stands_of(at, &head, &other, scratch).at(&channel.source)? {
            for ours in [&mine, &Speaker::of(kit, way)] {
                if let Some(why) = ours.deaf_to(&theirs) {
                    let more = match others.is_empty() {
                        true => "",
                        false => {
                            ". With more than one channel a new version of the messages takes three releases: one that hears both versions and \
                             sends the earlier one is active in each channel, a second one like it comes behind it, so that a `stop` leads to \
                             one that hears both, and then the one that sends the new version"
                        }
                    };
                    return Err(format!(
                        "{}: {why}. Activate a release first that takes both{more}",
                        channel.source
                    ));
                }
            }
            all.push(format!(
                "{}, which speaks version {} and hears {}",
                theirs.who,
                theirs.speaks,
                span(theirs.hears)
            ));
        }
        act += &format!("it meets {} in {}\n", all.join(", and "), channel.source);
    }
    let mut idle = behind.keys().filter(|name| {
        !open
            .iter()
            .any(|party| party.name() == **name || party.host == **name)
    });
    if let Some(name) = idle.next().filter(|_| passed.is_none()) {
        return Err(format!(
            "--behind {name}: each report proves that it hears this release"
        ));
    }
    let (left, open): (Vec<_>, Vec<_>) =
        open.iter().partition(|party| party.left(behind).is_some());
    let open = open
        .into_iter()
        .map(|party| shown(&format!("{}: {}", party.name(), party.whole())));
    let open: Vec<_> = open.collect();
    let open = (!open.is_empty()).then(|| {
        format!(
            "{kit}: no report proves that these hear release {n}, so it would leave them behind. Let each take the release that stands first, or name it with the \
             reason in --behind \"HOST WHY\" or --behind \"HOST/CAMPAIGN WHY\": {}",
            open.join(" | ")
        )
    });
    without.extend(left.into_iter().map(|party| {
        let why = party.left(behind).unwrap_or_default();
        format!("{LEFT}{}{SAYS}{}", party.line(), shown(&why))
    }));
    match last {
        None if without.is_empty() && looked::line(passed, "no text of an earlier ").is_none() => {}
        None => act += &format!("no text of an earlier `activate` of {kit} is from the last 30 days, so no line says what is new since that\n"),
        Some(last) => {
            for line in &mut without {
                if without_of(line, kit, &n.to_string()).is_disjoint(last) {
                    line.insert_str(0, NEW);
                }
            }
        }
    }
    act += &looked::still(passed, &[FAILED, LEFT, NEW], without);
    act += &looked::still(passed, &[GONE], lost.into_iter().collect());
    act += &uncounted(&seen[0], kit, Some(&own)).map_or(String::new(), |line| line + "\n");
    act.extend(unseen);
    act += &counted(&seen[0], &own, passed);
    for (host, why) in &direct.fenced {
        act += &fence(host, why);
    }
    act += &format!("for: {}\n", shown(why));
    Ok((sealed.clone(), own, act, open))
}

/// The hosts that go without the release of OWN for now, each with the reason, and in words for each campaign whether a lay goes through now. An
/// error names those that have not installed it within PATIENCE.
fn below(
    seen: &Seen,
    (sealed, own): (&Sealed, &Manifest),
    direct: &head::Direct,
) -> Res<Vec<String>> {
    let (kit, n) = (&*own.kit, own.release);
    let There {
        at, soon, other, ..
    } = ready(seen, kit, sealed, &direct.fenced, shipped(direct));
    let known = hosts(own, seen);
    let lacks = known
        .iter()
        .filter(|host| !at.contains(**host) && !direct.fenced.contains_key(**host));
    let why = |host: &str| {
        let own = other.get(host).cloned();
        let own = own.or_else(|| {
            soon.contains(host)
                .then(|| "no report since the `ship`".into())
        });
        own.or_else(|| deaf_at(seen, host))
            .unwrap_or_else(|| "it does not have the kit".into())
    };
    let lacks: Vec<_> = lacks.map(|host| format!("{host}: {}", why(host))).collect();
    let end = shipped(direct).map(|at| at + PATIENCE);
    if at.is_empty() || !lacks.is_empty() && end.is_none_or(|end| end > SystemTime::now()) {
        let from = match at.is_empty() {
            true => "Once one host has it, an `activate` goes through".to_owned(),
            false => format!(
                "From {} on an `activate` goes through without them",
                end.map_or_else(|| "no known time".into(), rfc3339)
            ),
        };
        return Err(format!(
            "release {n} is not installed at {} of {} hosts. {from}. {}",
            lacks.len(),
            known.len(),
            lacks.join("; ")
        ));
    }
    let mut said: Vec<_> = lacks
        .iter()
        .map(|why| format!("{kit} release {n} goes on without {why}"))
        .collect();
    let (mut takes, mut waits) = (Vec::new(), Vec::new());
    for report in seen
        .reports
        .iter()
        .flatten()
        .filter(|report| at.contains(head::host_of(report)))
    {
        for (campaign, _, _) in back::joins(report, kit) {
            let own = format!("{}/{campaign}", head::host_of(report));
            let mut why: Vec<_> = back::words_of(report, &campaign);
            why.extend(back::silent(report));
            match why.is_empty() {
                true => takes.push(own),
                false => waits.push(format!(
                    "{own} does not take release {n} now: {}",
                    why.join("; ")
                )),
            }
        }
    }
    let takes = match takes.is_empty() {
        true => "no campaign".into(),
        false => takes.join(", "),
    };
    said.push(format!("by its last report nothing holds a lay at {takes}"));
    said.extend(waits);
    Ok(said)
}

/// Lets the release N of KIT stand that each host has installed. A `stop` with its number leads back. The first of CHANNELS gets that, and the
/// release has to understand what stands in each other one. It leaves the hosts BEHIND, whose campaigns do not understand it.
pub fn activate(
    channels: &[Channel],
    key: &Path,
    (kit, n, why): (&str, u64, &str),
    behind: &Fences,
    passed: Option<&Passed>,
    scratch: &Path,
) -> Res<Done> {
    if why.trim().is_empty() {
        return Err("activate: it needs the reason".into());
    }
    let [channel, others @ ..] = channels else {
        return Err("activate: it needs a channel".into());
    };
    let state = |head: &Head| {
        let row = head.kits.get(kit);
        row.map(|row| row.state(&channel.source))
            .unwrap_or_default()
    };
    let done = |head: &Head| {
        let row = head.kits.get(kit)?;
        let active = row
            .active()
            .filter(|active| active.release.generation == n)?;
        let since = row.direct.as_ref().map_or("", |direct| &direct.since);
        Some((
            active.release.clone(),
            format!("{kit} release {n} is active since {since}"),
        ))
    };
    let head = head::current(channel, key, scratch)?.0;
    let head = head.ok_or("the channel has no head yet, and `sign` makes it")?;
    // The same call again finds its work done, but for the last writes of one that was cut off.
    if done(&head).is_some() {
        let _turn = channel::turn(key)?;
        let head = head::current(channel, key, scratch)?.0.unwrap_or_default();
        let (named, line) = done(&head).ok_or_else(|| {
            format!("{kit}: another call ended release {n} meanwhile. `fleet` says what stands")
        })?;
        let short = head::copied(channel, key, &head);
        return Ok(Done {
            said: vec![line],
            short: short.or_else(|| newest(channel, kit, &named, scratch).err()),
        });
    }
    let look = |channel: &Channel| head::look_with(channel, key, scratch).at(&channel.source);
    let looks: Vec<_> = channels.iter().map(look).collect();
    let (half, _) = back::half(channels, &looks, Some(key), scratch);
    let seen = looks.into_iter().collect::<Res<Vec<_>>>()?;
    // Behind a later release the head here names that `stop` no more.
    if let Some(half) = half
        .iter()
        .find(|half| half.kit == kit && (half.at > 0 || half.bars.is_none()))
    {
        let source = &channels[half.at].source;
        let end = match &half.bars {
            None => "That comes ahead of this activation, by the same `stop` with each file or by `advance`".to_owned(),
            Some(_) => format!(
                "Neither that `stop` nor `advance` ends it there, since nothing leads back. So that channel gets the cure first: `lift` with its file and the \
                 name {kit}, `ship --direct` there, and `activate` with its file ahead of the others. This call goes through behind that"
            ),
        };
        return Err(format!("{source}: {}. {end}", half.line()));
    }
    let place = Place {
        channel,
        others,
        key,
        seen: &seen,
        behind,
        passed,
        last: last(channel, kit, n, scratch),
    };
    let (sealed, own, act, open) = due(&place, &head, (kit, n, why), scratch).at(kit)?;
    let direct = head
        .kits
        .get(kit)
        .and_then(|row| row.direct.clone())
        .unwrap_or_default();
    let hosts = below(&seen[0], (&sealed, &own), &direct).at(kit)?;
    open.map_or(Ok(()), Err)?;
    let asks = looked::takes(passed, &act, &[state(&head)]);
    asks.map_err(|why| format!("{why}. {}", hosts.join(". ")))?;

    let _turn = channel::turn(key)?;
    let (head, over) = head::current(channel, key, scratch)?;
    let mut head = head.ok_or("the channel has no head any more")?;
    let (sealed, _, act, open) = due(&place, &head, (kit, n, why), scratch).at(kit)?;
    open.map_or(Ok(()), Err)?;
    looked::takes(passed, &act, &[state(&head)])?;
    let _rows = crate::door::proof(channel, kit, &sealed.release.digest)?;
    if let Some(passed) = passed {
        passed.lay(channel, key, scratch)?;
    }
    let row = head.kits.get_mut(kit).ok_or("the head does not name it")?;
    let harm = head.frozen.as_ref();
    let was = row.stands_at();
    let harm = harm.and_then(|frozen| frozen.stop_of(kit, was));
    let named = (sealed.release.clone(), harm);
    head::stand(channel, key, kit, row, named, scratch).at(kit)?;
    let now = SystemTime::now();
    let left = row
        .direct
        .as_ref()
        .map(|direct| direct.left.clone())
        .unwrap_or_default();
    row.direct = Some(head::Direct {
        installs: None,
        active: Some(sealed.clone()),
        by: None,
        since: rfc3339(now),
        left: Left {
            // A later `stop` can still lead past that release.
            lost: left.lost,
            sent: left
                .sent
                .into_iter()
                .filter(|version| within(own.said.hears, *version))
                .collect(),
            wrote: left
                .wrote
                .into_iter()
                .filter(|form| within(own.said.state.reads, *form))
                .collect(),
        },
        // Each fence has a day from now on.
        until: rfc3339(now + WAITS),
        ..row.direct.take().unwrap_or_default()
    });
    head::room(&head)?;
    let short = head::sign_there(channel, key, &mut head, over, scratch)?;
    let short = short.or_else(|| newest(channel, kit, &sealed.release, scratch).err());
    let mut said = vec![format!(
        "{kit} release {n} is active. Each host takes it at its next pass. `stop` with its number leads back to release {}. Look at `fleet` in \
         15 minutes, in one hour and in 24 hours",
        own.said.recovery.release
    )];
    said.extend(hosts);
    Ok(Done { said, short })
}

/// What stands is the newest release for a reader of no head, and comes behind the head, so that no failed call is in force there.
fn newest(channel: &Channel, kit: &str, named: &Named, scratch: &Path) -> Res<()> {
    let latest = format!("{kit}/latest.json");
    let last = channel.parcel(kit, "latest", scratch)?;
    if last.is_some_and(|(parcel, _)| Named::of(&parcel.release).generation == named.generation) {
        return Ok(());
    }
    channel.numbered(kit, named, scratch)?;
    let file = scratch.join(format!("{kit}.releases.{}.json", named.generation));
    let over = channel.version(&latest, scratch)?;
    match channel.put(&file, &latest, over)? {
        true => Ok(()),
        false => {
            Err("another call changed the newest release meanwhile. Run this one again".into())
        }
    }
}

fn told(manifest: &Manifest, fenced: &Fences, until: &str) -> Vec<String> {
    let Manifest {
        kit,
        release,
        digest,
        ..
    } = manifest;
    let mut said = vec![format!(
        "{kit} release {release} is final: {digest}. Each host with the kit installs it at its next pass, and none runs it ahead of `activate`. \
         Without that it ends by itself at {until}"
    )];
    said.extend(
        fenced
            .iter()
            .map(|(host, why)| format!("{kit} goes without {host}: {why}")),
    );
    said
}

/// Where a direct release is by the reports of the hosts. A fenced host is in none of these.
#[derive(Default)]
struct There<'a> {
    /// It is installed for each campaign with the kit.
    at: BTreeSet<&'a str>,
    /// No report since the `ship`.
    soon: BTreeSet<&'a str>,
    /// Why it is not installed.
    other: BTreeMap<&'a str, String>,
    /// The hosts of those where its checks failed.
    failed: BTreeSet<&'a str>,
}

/// What the hosts of KIT say of SEALED, which goes without those of FENCED and was shipped at SHIPPED.
fn ready<'a>(
    seen: &'a Seen,
    kit: &str,
    sealed: &Sealed,
    fenced: &Fences,
    shipped: Option<SystemTime>,
) -> There<'a> {
    let mut there = There::default();
    let reports = seen.reports.iter().flatten();
    for report in reports.filter(|report| head::has_kit(report, kit)) {
        let host = head::host_of(report);
        if fenced.contains_key(host) {
            continue;
        }
        let rows = report["installed"].as_array().into_iter().flatten();
        let own = rows.filter(|row| row["kit"] == kit && row["manifest"] == *sealed.manifest);
        let own: Vec<_> = own.collect();
        if own.iter().any(|row| row["failed"] == true) {
            there.failed.insert(host);
        }
        let late = own.iter().filter(|row| row["ready"] != true);
        let mut late: Vec<_> = late
            .map(|row| {
                let part = |name: &str| row[name].as_str().unwrap_or("no reason given");
                format!("{}: {}", part("campaign"), part("why").replace('\n', " | "))
            })
            .collect();
        let has = |campaign: &str| own.iter().any(|row| row["campaign"] == *campaign);
        let lacks = back::campaigns(report, kit).into_iter();
        let lacks = lacks.filter(|campaign| !has(campaign));
        late.extend(lacks.map(|campaign| format!("{campaign}: its report says nothing of it")));
        match (own.is_empty(), late.is_empty()) {
            (true, _) => {
                let when = report["at"].as_str().unwrap_or("no known time");
                match parse_rfc3339(when) <= shipped {
                    true => drop(there.soon.insert(host)),
                    false => {
                        let why = format!("its report of {when} says nothing of it");
                        there.other.insert(host, why);
                    }
                }
            }
            (_, true) => drop(there.at.insert(host)),
            _ => drop(there.other.insert(host, late.join("; "))),
        }
    }
    there
}

/// Ends the direct release of ROW that nobody activated in its time, and each fence whose host reads a manifest by SEEN now. The answers name
/// what still waits, who ends it and when it ends by itself. The first value says whether ROW is another one now. With the KEY of the publisher a
/// manifest that the channel has no more goes there again.
pub fn pass(
    (channel, key): (&Channel, Option<&Path>),
    kit: &str,
    row: &mut Row,
    seen: Option<&Seen>,
    scratch: &Path,
) -> (bool, Vec<String>) {
    let mut said = Vec::new();
    let copies = key.into_iter().flat_map(|key| {
        let read = move |sealed| again(channel, key, kit, sealed, scratch).err();
        row.manifests().filter_map(read)
    });
    said.extend(copies.map(|why| {
        format!(
            "{why}, and no copy of it lies beside the key. No direct release goes out beside it. The machine that shipped it has a copy, and its \
             `advance` lays that again. Without one its author calls `stop` with its number and ships it again"
        )
    }));
    let active = row.active().map(|active| active.release.generation);
    let watched = match seen.filter(|_| row.is_closed()) {
        Some(seen) => watched((channel, key), kit, row, seen, scratch),
        None => Vec::new(),
    };
    let Some(direct) = &mut row.direct else {
        return (false, Vec::new());
    };
    let mut changed = false;
    let waits = direct
        .installs
        .as_ref()
        .map(|sealed| sealed.release.generation);
    if let Some(n) = waits.filter(|_| over(&direct.until)) {
        said.push(format!(
            "{kit} release {n} has ended, since nobody activated it by {}. Each host removes its copy, and nothing that runs changes. Its author \
             ships it again",
            direct.until
        ));
        changed = true;
        match std::mem::take(direct).settled() {
            Some(rest) => *direct = rest,
            None => {
                row.direct = None;
                return (true, said);
            }
        }
    }
    if let Some(sealed) = &direct.installs {
        said.extend(waiting(kit, direct, sealed, seen));
    }
    said.extend(watched);
    let Some(n) = direct
        .installs
        .as_ref()
        .map(|own| own.release.generation)
        .or(active)
    else {
        return (changed, said);
    };
    let late = over(&direct.until);
    let before = direct.fenced.len();
    // A store of an earlier build installs nothing ahead. It takes the release once that stands.
    let has = |host: &str| {
        let (Some(seen), Some(n)) = (seen, active) else {
            return false;
        };
        let mut reports = seen.reports.iter().flatten();
        let report = reports.find(|report| head::host_of(report) == host);
        report.is_some_and(|report| {
            let mut joins = back::joins(report, kit).into_iter().peekable();
            joins.peek().is_some() && joins.all(|(_, release, _)| release == n)
        })
    };
    direct.fenced.retain(|host, why| {
        let stays = seen.is_none_or(|seen| deaf_at(seen, host).is_some());
        said.push(match (stays, late) {
            (false, _) => format!("{kit}: {host} reads the manifest now, so its fence ends and it gets release {n} as each other host"),
            _ if has(host) => format!(
                "{kit}: {host} has release {n} by a store that reads no manifest, whose launcher still starts the campaign's own program where the \
                 store starts none: {why}. {}",
                match late {
                    false => format!("Whoever keeps that host renews its store by {}, and its fence ends then", direct.until),
                    true => format!("Whoever keeps that host renews its store. The time for that ended at {}, so {}", direct.until, takes(&direct.until, SEES)),
                }
            ),
            (true, false) => format!(
                "{kit} goes without {host}: {why}. Whoever keeps that host repairs it by {}, and it gets the release by itself then. Behind that \
                 time {}",
                direct.until,
                takes(&direct.until, SEES)
            ),
            (true, true) => format!(
                "{kit} goes without {host}, whose time ended at {}: {why}. Whoever keeps that host repairs it, and it gets the release by itself then. The \
                 time for that is over, so {}, or calls `forget` for a host that is gone. No release waits for it",
                direct.until,
                takes(&direct.until, SEES)
            ),
        });
        stays
    });
    (changed || direct.fenced.len() != before, said)
}

fn at_of(report: &Value) -> Option<SystemTime> {
    parse_rfc3339(report["at"].as_str()?)
}

fn over(until: &str) -> bool {
    parse_rfc3339(until).is_none_or(|until| until <= SystemTime::now())
}

fn list<'a>(hosts: impl IntoIterator<Item = &'a str>) -> String {
    hosts.into_iter().collect::<Vec<_>>().join(", ")
}

/// Where the release SEALED of KIT is that waits for its activation by DIRECT.
fn waiting(kit: &str, direct: &head::Direct, sealed: &Sealed, seen: Option<&Seen>) -> Vec<String> {
    let n = sealed.release.generation;
    let there = seen.map(|seen| ready(seen, kit, sealed, &direct.fenced, shipped(direct)));
    let There {
        at,
        soon,
        other,
        failed,
    } = there.unwrap_or_default();
    let at = match at.is_empty() {
        true => "at no host yet".to_owned(),
        false => format!("at {}", list(at)),
    };
    let mut said = vec![format!(
        "{kit} release {n} is installed {at} and not active. Its author calls `activate` or `stop`, and without that it ends by itself at {}",
        direct.until
    )];
    if !soon.is_empty() {
        said.push(format!(
            "{kit} release {n}: no report since its `ship` from {}",
            list(soon)
        ));
    }
    said.extend(other.iter().map(|(host, why)| {
        let failed = match failed.contains(host) {
            true => ", since its checks FAILED there",
            false => "",
        };
        format!("{kit} release {n} is not installed at {host}{failed}: {why}. Whoever keeps that host looks first")
    }));
    said
}

/// When what DIRECT installs was shipped.
fn shipped(direct: &head::Direct) -> Option<SystemTime> {
    parse_rfc3339(&direct.until)?.checked_sub(WAITS)
}

/// Until when WHO ends what has stood since SINCE, and who acts behind that.
fn clock(since: &str, (who, act): (&str, &str)) -> String {
    let end = parse_rfc3339(since).map(|since| since + WAITS);
    let time = end.map_or_else(|| "a time that is not known".into(), rfc3339);
    let next = takes(&time, act);
    match end.is_some_and(|end| end > SystemTime::now()) {
        true => format!("{who} by {time}, and behind that time {next}"),
        false => format!("{who}. The time for that ended at {time}, so {next}"),
    }
}

/// The message names the keeper responsible after `end`, that keeper's deadline and the `act`.
fn takes(end: &str, act: &str) -> String {
    let (role, by) = check(end);
    format!("{role} acts {by}: it {act}")
}

const SEES: &str = "sees to this itself or by an agent that it starts with this line";
const HANDS: &str =
    "hands this line to the agent that holds that campaign, or starts one, and that agent decides";
const BOTH: &str = "removes these files, and hands this line to the agent that holds that campaign, or starts one, and that agent decides on the release";

/// `check` returns the keeper and the deadline of the next check. The keepers alternate at 24-hour intervals measured from `since`, starting with the
/// keeper of the channel. If `since` fails RFC 3339 parsing, `check` returns the keeper of the channel and `"now"`.
fn check(since: &str) -> (&'static str, String) {
    let since = parse_rfc3339(since);
    let days = since.and_then(|since| since.elapsed().ok());
    let days = days.map_or(0, |time| time.as_secs() / WAITS.as_secs());
    let role = match days % 2 {
        0 => "the keeper of the channel",
        _ => "the second keeper",
    };
    let next = since.map(|since| since + Duration::from_secs((days + 1) * WAITS.as_secs()));
    let by = next.map_or("now".to_owned(), |next| format!("by {}", rfc3339(next)));
    (role, by)
}

/// When what stands by ROW came into force: by its `activate`, or by the last `stop`.
fn since_of(row: &Row) -> String {
    let direct = row.direct.as_ref();
    direct.map_or_else(String::new, |direct| direct.since.clone())
}

/// Where the component KIT stands by ROW, for whoever watches an activation or a `stop`: who has the active release, and each party of which no report proves that
/// it hears what stands. Behind the first day of a release this names what is open alone.
fn watched(
    at: (&Channel, Option<&Path>),
    kit: &str,
    row: &Row,
    seen: &Seen,
    scratch: &Path,
) -> Vec<String> {
    let direct = &row.direct.clone().unwrap_or_default();
    let (n, active, began) = (row.stands_at(), row.active(), since_of(row));
    let since = parse_rfc3339(&began);
    let mut wanted = held(seen, kit);
    wanted.insert(n);
    let ways = ways(at, kit, row, &wanted, scratch).unwrap_or_default();
    let manifest = active.map(|sealed| match at.1 {
        Some(key) => kept(at.0, key, kit, sealed, scratch),
        None => manifest(at.0, kit, sealed, scratch),
    });
    // The line on the manifest says it where that does not read.
    let own = manifest.and_then(Res::ok);
    let none = BTreeMap::new();
    let targets = own.as_ref().map_or(&none, |own| &own.said.targets.hosts);
    let open = ways.get(&n).map(|way| Speaker::of(kit, way));
    let open = open.map(|ours| parties(seen, kit, (&ours, Some(n)), &ways, targets));
    let mut open = open.unwrap_or_default();
    let is = match active {
        Some(_) => format!("{kit} release {n} is active"),
        None => format!("{kit} release {n} stands again"),
    };
    let (mut has, mut runs, mut works, mut ends) = (
        BTreeSet::new(),
        BTreeSet::new(),
        BTreeSet::new(),
        BTreeSet::new(),
    );
    let (mut soon, mut behind) = (BTreeSet::new(), Vec::new());
    for report in seen.reports.iter().flatten() {
        let host = head::host_of(report);
        let fenced = direct.fenced.contains_key(host);
        let quiet = back::silent(report);
        // Its last word is from ahead of this, and it has the time of one report.
        let early = quiet.is_none() && at_of(report) <= since;
        for campaign in back::campaigns(report, kit) {
            let mut mine = Vec::new();
            open.retain(|party| {
                let own = party.host == host && party.campaign.as_deref() == Some(campaign);
                mine.extend(own.then(|| party.clone()));
                !own
            });
            let why: Vec<_> = mine.iter().map(Party::whole).collect();
            let join = Join::of(report, campaign, kit);
            let release = join.holds().map(|(release, _)| release);
            let row = component(report, campaign, kit);
            if release == Some(n) && quiet.is_none() && !row["refused"].is_string() {
                has.insert(host);
            }
            if lives(row).is_ok_and(|lives| lives.contains(&Some(n))) {
                runs.insert(host);
            }
            if row["used"]["release"] == n {
                works.extend((row["used"]["count"].as_u64() > Some(0)).then_some(host));
                behind.extend(row["used"]["failed"].as_str().map(|why| {
                    format!("{is}, and its work FAILED at {host} for {campaign}: {why}. {}, and a `stop` with its number leads back", clock(&began, ("Its author looks first", SEES)))
                }));
            }
            ends.extend((row["ended"] == n).then_some(host));
            if early && why.is_empty() {
                soon.insert(host);
                continue;
            }
            // Behind a `stop` the lines on that name whoever has not gone back yet.
            let late = release.is_some_and(|release| release != n) && active.is_some() && !fenced;
            if late || !why.is_empty() {
                let has = match release {
                    Some(release) if release != n => {
                        format!("{host} has release {release} for {campaign}")
                    }
                    Some(_) => format!("{host} has it for {campaign}"),
                    None => format!("{host} has no release of it for {campaign}"),
                };
                let mut stays = back::words_of(report, campaign);
                match (&quiet, release == Some(n)) {
                    (Some(why), _) => stays.push(why.clone()),
                    (None, true) => {}
                    (None, false) => stays.push(back::reason(&join, campaign, kit, "")),
                }
                let mut line = format!("{is}, and {has}");
                if !stays.is_empty() {
                    line += &format!(": {}", stays.join(". "));
                }
                if !why.is_empty() {
                    line += &format!(
                        ". No report proves that it hears the others since {began}: {}",
                        why.join(". ")
                    );
                }
                let takes = "Whoever holds that campaign lets it take the release";
                let (who, act) = hands(takes, &mine, late);
                behind.push(format!("{line}. {}", clock(&began, (&who, act))));
            }
            let launchers = row["launchers"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str);
            let launchers = launchers.filter(|why| !why.contains(attach::NOT_OURS));
            behind.extend(launchers.map(|why| {
                format!(
                    "{is}, and at {host} for {campaign}: {why}. {}",
                    clock(&began, ("Whoever keeps that host mends it", SEES))
                )
            }));
        }
    }
    // The line on its fence names a host that goes without.
    behind.extend(
        open.iter()
            .filter(|party| !direct.fenced.contains_key(&party.host))
            .map(|party| {
                let end = ends_by(
                    seen,
                    &party.host,
                    &began,
                    ("Whoever keeps that host mends it", SEES),
                );
                format!("{is}, and {}. {end}", party.line())
            }),
    );
    // No act ends this ahead of its time, so it has no hour and calls nobody.
    behind.extend(uncounted(seen, kit, own.as_ref()).map(|why| {
        format!("{is}, and {why}. This goes once the last {STEPS} releases here all leave receipts")
    }));
    if active.is_none() {
        return behind;
    }
    let young = since.is_some_and(|since| since + WAITS > SystemTime::now());
    if !young && soon.is_empty() && behind.is_empty() {
        return Vec::new();
    }
    let count = |hosts: &BTreeSet<&str>| match hosts.is_empty() {
        true => "no host".to_owned(),
        false => list(hosts.iter().copied()),
    };
    let mut said = vec![format!(
        "{is} since {}. The next start gets it at {}. A live process runs it at {}. Work has ended on it at {}",
        direct.since,
        count(&has),
        count(&runs),
        count(&works)
    )];
    if young && !ends.is_empty() {
        let who = clock(&began, ("The program `used` of a join counts the work that ended well, and where there is none its author looks at one start", SEES));
        said.push(format!(
            "{is}, and a start has ended at {}, and nobody knows how. {who}",
            list(ends)
        ));
    }
    if !soon.is_empty() {
        said.push(format!(
            "{is}: no report since its `activate` from {}. {}",
            list(soon),
            clock(&began, ("Whoever keeps that host looks there", SEES))
        ));
    }
    said.extend(behind);
    said
}

/// Why KIT takes no release by stages, by the urgent road or by the gate. A head that came behind a lost one does not name it, and its newest release says
/// what it is.
pub fn refusal(
    channel: &Channel,
    head: Option<&Head>,
    kit: &str,
    scratch: &Path,
) -> Res<Option<String>> {
    let Some(head) = head else { return Ok(None) };
    let (is, more) = match head.kits.get(kit) {
        Some(row) => (row.direct.is_some(), String::new()),
        None => {
            let newest = channel.newest(kit, scratch)?;
            let stands = newest.map(|parcel| Named::of(&parcel.release));
            let own = stands.map(|stands| found(channel, kit, &stands, scratch));
            let more = format!(", once `sign` with the name {kit} has put it into the head again");
            (own.transpose()?.flatten().is_some(), more)
        }
    };
    Ok(is.then(|| {
        format!("{kit} is a communication component. Each of its releases is final and goes by `ship --direct`{more}")
    }))
}

/// What a head has beside STANDS, the newest release of KIT, where that is an active direct one. It is for a head that comes behind a lost one.
pub fn found(
    channel: &Channel,
    kit: &str,
    stands: &Named,
    scratch: &Path,
) -> Res<Option<head::Direct>> {
    let own = numbered(channel, kit, stands.generation, scratch)?;
    let own = own.filter(|own| own.digest == stands.digest);
    let direct = |own: Manifest| {
        Ok(head::Direct {
            active: Some(Sealed {
                release: stands.clone(),
                manifest: sum(&own.text()?)?,
            }),
            since: rfc3339(SystemTime::now()),
            ..head::Direct::default()
        })
    };
    own.map(direct).transpose()
}

/// A manifest as the door reads it.
#[cfg(test)]
pub fn made_manifest(source: &str, kit: &str, release: u64, digest: &str) -> serde_json::Value {
    let range: Range = [1, 1];
    let forms = Forms {
        reads: range,
        writes: 1,
    };
    let recovery = Way {
        release: 1,
        digest: String::new(),
        speaks: 1,
        hears: range,
        reads: range,
        build: "made".into(),
        running: None,
    };
    let said = Said {
        speaks: 1,
        hears: range,
        with: BTreeSet::new(),
        state: forms,
        recovery,
        place: String::new(),
        launchers: BTreeSet::new(),
        targets: Targets::default(),
        sites: BTreeMap::new(),
        build: "made".into(),
        running: None,
        author: "made".into(),
    };
    let manifest = Manifest {
        form: 1,
        source: source.into(),
        kit: kit.into(),
        release,
        digest: digest.into(),
        contract: "v1".into(),
        checks: BTreeSet::new(),
        files: BTreeSet::new(),
        said,
    };
    serde_json::to_value(manifest).unwrap()
}

#[cfg(test)]
mod door_cases {
    use super::*;
    use crate::door::made;

    /// The two repairs of a direct release leave the channel as it was where nobody proved the tree.
    #[test]
    fn a_repair_writes_only_what_stood_ahead_of_the_door() {
        for (label, digest, goes) in [
            ("new", made::OTHER, false),
            ("former", made::FORMER, crate::owner_rows::active()),
        ] {
            let bench = made::Bench::new(&format!("repair-{label}"));
            let (channel, key, scratch) = (&bench.channel, &bench.key, &bench.scratch);
            bench.release(3, digest);
            let named = Named {
                generation: 3,
                digest: digest.into(),
            };
            let was = bench.all();
            assert_eq!(
                newest(channel, made::KIT, &named, scratch).is_ok(),
                goes,
                "{label}"
            );
            assert_eq!(bench.all() != was, goes, "latest, {label}");

            let was = bench.all();
            let text = made_manifest(&channel.source, made::KIT, 3, digest).to_string();
            let sealed = Sealed {
                release: named,
                manifest: sum(&text).unwrap(),
            };
            let copy = copy(channel, key, &sealed).unwrap().0;
            files::directory(files::directory_of(&copy)).unwrap();
            files::write(&copy, text.as_bytes(), 0o600).unwrap();
            let _ = again(channel, key, made::KIT, &sealed, scratch);
            assert_eq!(bench.all() != was, goes, "manifest, {label}");
        }
    }
}
