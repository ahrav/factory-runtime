//! A direct release is the final release of one communication component. The channel's head names it by its manifest, and it enters no
//! trial. Each host installs it, and `activate` lets it stand. `docs/decisions/493-a-direct-release.md` has the rules.

use crate::back;
use crate::channel::{self, may_ship, Channel, Parcel, Release, When, MAX_ENVELOPE};
use crate::durable::sha256;
use crate::files::{self, At, Res};
use crate::head::{self, Head, Left, Named, Row, Sealed, Seen};
use crate::host::SELF;
use crate::lay;
use crate::looked::{self, Passed};
use crate::owed::Join;
use crate::text::{parse_rfc3339, rfc3339, shown};
use serde::{Deserialize, Serialize};
use serde_json::Value;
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
            place
                .components()
                .all(|part| matches!(part, Component::Normal(_)))
        };
        if places.any(|place| place.as_os_str().is_empty() || !plain(place)) {
            return Err("the place of its receipts is no path below the login's home".into());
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

/// The most manifests that one look for an earlier release reads.
const STEPS: usize = 32;

/// What the releases WANTED of KIT send and hear: each one by its own manifest, and one without a manifest by the one whose way back it was. ROW names
/// where that begins. A release that is absent from the answer has no such word.
fn ways(
    (channel, key): (&Channel, Option<&Path>),
    kit: &str,
    row: &Row,
    wanted: &BTreeSet<u64>,
    scratch: &Path,
) -> Res<BTreeMap<u64, Way>> {
    let mut all = BTreeMap::new();
    let mut note = |own: Manifest| {
        all.insert(own.release, own.way());
        let way = own.said.recovery;
        all.entry(way.release).or_insert(way);
        all.keys().next().copied()
    };
    let mut least = None;
    for sealed in row.manifests() {
        let own = match key {
            Some(key) => kept(channel, key, kit, sealed, scratch),
            None => manifest(channel, kit, sealed, scratch),
        };
        least = own.ok().map_or(least, &mut note);
    }
    for n in wanted {
        if let Some(own) = numbered(channel, kit, *n, scratch)? {
            least = note(own);
        }
    }
    for _ in 0..STEPS {
        let Some(n) = least.filter(|least| wanted.iter().any(|n| n < least)) else {
            break;
        };
        match numbered(channel, kit, n, scratch)? {
            Some(own) => least = note(own),
            None => break,
        }
    }
    Ok(all)
}

/// The hosts that go without a release, each with the reason.
pub type Fences = BTreeMap<String, String>;

/// Each word GIVEN behind the option NAME as `HOST WHY`.
pub fn fences(name: &str, given: &[&str]) -> Res<Fences> {
    let one = |text: &&str| {
        let (host, why) = text.trim().split_once(char::is_whitespace)?;
        let why: String = why.trim().chars().take(REASON).collect();
        (!why.is_empty()).then(|| (host.to_owned(), why))
    };
    let all = given.iter().map(|text| {
        one(text).ok_or_else(|| format!("{name} {text:?}: expected a host and the reason"))
    });
    all.collect()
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
        "it goes without {}: {}. A store of an earlier build there installs nothing ahead. It takes the release at its next pass behind the \
         `activate`, and until that store is renewed its launchers start the campaign's own program where the store starts none\n",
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
fn number(channel: &Channel, row: &Row, asked: &Asked, digest: &str, scratch: &Path) -> Res<u64> {
    let last = row.last().0.unwrap_or(0);
    let past = channel.beyond(asked.kit, last, scratch)?;
    for n in &past {
        let parcel = channel.parcel(asked.kit, &format!("releases/{n}"), scratch)?;
        let own = |parcel: &Parcel| {
            let same = (parcel.release).carries(digest, asked.contract, &asked.checks);
            same && parcel.withdrawn.is_none() && parcel.from == asked.from
        };
        if parcel.is_some_and(|(parcel, _)| own(&parcel)) {
            return Ok(*n);
        }
    }
    Ok(past.last().unwrap_or(&last) + 1)
}

/// The manifest of ASKED with the tree DIGEST under HEAD, once nothing that this call reads speaks against it.
fn drawn(
    (channel, key): (&Channel, &Path),
    head: &Head,
    asked: &Asked,
    (digest, release): (&str, Option<u64>),
    scratch: &Path,
) -> Res<Manifest> {
    let kit = asked.kit;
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
        None => number(channel, row, asked, digest, scratch)?,
    };
    let was = channel.numbered(kit, stands, scratch)?;
    if let Some(why) = back::bars(channel, kit, row, digest, scratch)? {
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

/// Refuses the name of a build that an earlier release has. It looks at the last ones, since a process can live for days.
fn named_alone(channel: &Channel, own: &Manifest, scratch: &Path) -> Res<()> {
    for n in (1..own.release).rev().take(STEPS) {
        let other = numbered(channel, &own.kit, n, scratch)?;
        // The same tree shipped again is the same build.
        let other = other.filter(|other| other.digest != own.digest);
        if other.is_some_and(|other| other.said.build == own.said.build) {
            return Err(alike(&own.said.build, n));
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
    let tree = &fs::canonicalize(asked.tree).at(asked.tree.display())?;
    let asked = Asked { tree, ..asked };
    let digest = &*may_ship(tree, key, asked.open)?;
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
    // The same call again finds its work done.
    if let Some((sealed, until)) = own(&head) {
        let again = Some(sealed.release.generation);
        let manifest = drawn((channel, key), &head, &asked, (digest, again), scratch).at(kit)?;
        if sum(&manifest.text()?)? == sealed.manifest {
            return Ok(Done {
                said: told(&manifest, &asked.fenced, &until),
                short: head::copied(channel, key, &head),
            });
        }
    }
    let manifest = drawn((channel, key), &head, &asked, (digest, None), scratch).at(kit)?;
    named_alone(channel, &manifest, scratch).at(kit)?;
    let known = hosts(&manifest, &seen);
    let below = known
        .iter()
        .filter_map(|host| Some(((*host).to_owned(), deaf_at(&seen, host)?)));
    covered(&below.collect(), &known, &asked.fenced, passed.is_none()).at(kit)?;
    let act = act(&manifest, &asked, &known)?;
    let state = |head: &Head| head.kits.get(kit).map(|row| row.state(&channel.source));
    looked::takes(passed, &act, &[state(&head).unwrap_or_default()])?;

    let archive = scratch.join(format!("{kit}.sent"));
    channel::pack(tree, &archive)?;
    let (bytes, packed) = sha256(fs::File::open(&archive).at("archive")?).at("archive")?;
    let place = format!("{kit}/archives/{packed}.tar.zst");
    // The turn of the key is free while the archive goes up, so a `stop` and a `freeze` go through.
    channel.put(&archive, &place, When::Always)?;
    files::remove(&archive)?;
    let done = (|| {
        let _turn = channel::turn(key)?;
        let (head, over) = head::current(channel, key, scratch)?;
        let mut head = head.ok_or("the channel has no head any more")?;
        looked::takes(passed, &act, &[state(&head).unwrap_or_default()])?;
        let again = Some(manifest.release);
        if may_ship(tree, key, asked.open)? != digest
            || drawn((channel, key), &head, &asked, (digest, again), scratch)? != manifest
        {
            return Err("its tree or its channel changed behind the check by two roles".into());
        }
        if channel.version(&place, scratch)? == When::Absent {
            return Err("its archive went from the channel meanwhile. Run this again".into());
        }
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
        channel.numbered(kit, &sealed.release, scratch)?;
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

/// Why the campaigns of each host and OURS do not understand each other, by the release of KIT that each one has in the reports of SEEN. A campaign with
/// the release BUT is none of them.
fn deaf(
    seen: &Seen,
    kit: &str,
    (ours, but): (&Speaker, Option<u64>),
    ways: &BTreeMap<u64, Way>,
) -> BTreeMap<String, BTreeSet<String>> {
    let mut all = BTreeMap::<_, BTreeSet<_>>::new();
    for report in seen.reports.iter().flatten().chain(seen.before()) {
        for (campaign, release, _) in back::joins(report, kit) {
            let why = unheard(kit, release, ours, ways).filter(|_| Some(release) != but);
            let why = why.map(|why| format!("{campaign} has {kit} release {release}: {why}"));
            all.entry(head::host_of(report).to_owned())
                .or_default()
                .extend(why);
        }
    }
    all.retain(|_, why| !why.is_empty());
    all
}

/// Why release N of KIT and OURS do not understand each other, by WAYS.
fn unheard(kit: &str, n: u64, ours: &Speaker, ways: &BTreeMap<u64, Way>) -> Option<String> {
    match ways.get(&n) {
        Some(way) => ours.deaf_to(&Speaker::of(kit, way)),
        None => Some("no manifest says which messages it sends and hears".into()),
    }
}

/// The releases of KIT that the hosts of SEEN have.
fn held(seen: &Seen, kit: &str) -> BTreeSet<u64> {
    let reports = seen.reports.iter().flatten().chain(seen.before());
    let joins = reports.flat_map(|report| back::joins(report, kit));
    joins.map(|(_, release, _)| release).collect()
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
                "{why}{place}. Both stand, so messages between the two are lost until the author of one ships a cure, or a `stop` takes the other back too"
            ));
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
    let why = unheard(kit, to, &ours, &ways).filter(|_| to != active)?;
    let own = manifest(channel, kit, row.active()?, scratch).ok()?;
    let way = own.said.recovery.release;
    Some(format!(
        "Release {to} and release {active}, which is active, do not understand each other: {why}. So this campaign loses the messages of the others \
         until it takes a release again. Release {way} is the way back that release {active} names"
    ))
}

/// Where an `activate` looks.
struct Place<'a> {
    channel: &'a Channel,
    others: &'a [Channel],
    key: &'a Path,
    /// What the hosts of each channel report, `channel` first.
    seen: &'a [Seen],
    /// The hosts that a release leaves behind, each with the reason.
    behind: &'a Fences,
    /// No role has passed the text yet.
    asks: bool,
}

/// The release N of KIT that waits for its activation under HEAD, with its manifest and what both roles look at, once nothing speaks against it.
fn due(
    place: &Place,
    head: &Head,
    (kit, n, why): (&str, u64, &str),
    scratch: &Path,
) -> Res<(Sealed, Manifest, String)> {
    let &Place {
        channel,
        others,
        key,
        seen,
        behind,
        asks,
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
    if let Some(lost) = left.lost {
        act += &format!("the manifest of release {lost} did not read as that one was stopped, so nothing says what it sent and wrote and what of that lies at a host\n");
    }
    let direct = row.direct.clone().unwrap_or_default();
    let There { at, failed, .. } = ready(&seen[0], kit, sealed, &direct.fenced, shipped(&direct));
    let names = failed.iter().map(|host| shown(host)).collect::<Vec<_>>();
    let names = names.join(", ");
    if failed.len() >= at.len().max(1) {
        return Err(format!(
            "the checks of release {n} FAILED at {} of the {} hosts that tried it, which are half of them or more: {names}. `stop` it and ship a cure, or \
             repair these hosts. `fleet` has the reason of each",
            failed.len(),
            failed.len() + at.len()
        ));
    }
    if !failed.is_empty() {
        act += &format!("its checks FAILED at {names}, and each of these hosts stays with what it has. `fleet` has the reasons\n");
    }
    act += &format!(
        "it goes to {}, and it is compared with what stands there and with what each campaign has\n",
        channel.source
    );
    let with = |channel: &Channel, head: &Head| -> Res<BTreeSet<String>> {
        let mut all = callers((channel, Some(key)), head, kit, scratch).at(&channel.source)?;
        all.extend(own.said.with.iter().cloned());
        Ok(all)
    };
    let all = with(channel, head)?;
    let mut meets: Vec<_> = all
        .into_iter()
        .map(|other| (channel, &seen[0], head.clone(), other))
        .collect();
    for (other, seen) in others.iter().zip(&seen[1..]) {
        act += &format!(
            "it is compared with what stands in {} too, and with what each campaign has there\n",
            other.source
        );
        let head = head::current(other, key, scratch).at(&other.source)?.0;
        let Some(head) = head else { continue };
        let all = with(other, &head)?.into_iter().chain([kit.to_owned()]);
        let all = all.filter(|kit| head.kits.contains_key(kit));
        meets.extend(all.map(|kit| (other, seen, head.clone(), kit)));
    }
    let mine = Speaker::of(kit, &own.way());
    let at = (channel, Some(key));
    let ways = |at, kit: &str, row: Option<&Row>, seen| match row {
        Some(row) => ways(at, kit, row, &held(seen, kit), scratch),
        None => Ok(BTreeMap::new()),
    };
    let mut open = deaf(
        &seen[0],
        kit,
        (&mine, Some(n)),
        &ways(at, kit, Some(row), &seen[0])?,
    );
    for (channel, seen, head, other) in meets {
        let at = (channel, Some(key));
        let theirs = ways(at, &other, head.kits.get(&other), seen).at(&channel.source)?;
        for (host, why) in deaf(seen, &other, (&mine, None), &theirs) {
            open.entry(host).or_default().extend(why);
        }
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
    if let Some(host) = behind.keys().find(|host| asks && !open.contains_key(*host)) {
        return Err(format!(
            "--behind {host}: no campaign there has a release that does not understand this one"
        ));
    }
    open.retain(|host, _| !behind.contains_key(host));
    if !open.is_empty() {
        let line = |(host, why): (&String, &BTreeSet<String>)| {
            let why: Vec<_> = why.iter().map(String::as_str).collect();
            format!("{host}: {}", why.join("; "))
        };
        let open: Vec<_> = open.iter().map(line).collect();
        return Err(format!(
            "these campaigns would lose messages from release {n} on. Let each take the release that stands first, or name its host with the reason in \
             --behind \"HOST WHY\": {}",
            open.join(". ")
        ));
    }
    for (host, why) in behind {
        act += &format!(
            "it leaves {} behind, where a campaign has a release that does not understand this one, so it loses messages until it takes a later one: {}\n",
            shown(host),
            shown(why)
        );
    }
    for (host, why) in &direct.fenced {
        act += &fence(host, why);
    }
    act += &format!("for: {}\n", shown(why));
    Ok((sealed.clone(), own, act))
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
    if let Some((named, line)) = done(&head) {
        let _turn = channel::turn(key)?;
        let short = head::copied(channel, key, &head);
        return Ok(Done {
            said: vec![line],
            short: short.or_else(|| newest(channel, kit, &named, scratch).err()),
        });
    }
    let look = |channel: &Channel| head::look_with(channel, key, scratch).at(&channel.source);
    let seen = channels.iter().map(look).collect::<Res<Vec<_>>>()?;
    let place = Place {
        channel,
        others,
        key,
        seen: &seen,
        behind,
        asks: passed.is_none(),
    };
    let (sealed, own, act) = due(&place, &head, (kit, n, why), scratch).at(kit)?;
    let direct = head
        .kits
        .get(kit)
        .and_then(|row| row.direct.clone())
        .unwrap_or_default();
    let hosts = below(&seen[0], (&sealed, &own), &direct).at(kit)?;
    let asks = looked::takes(passed, &act, &[state(&head)]);
    asks.map_err(|why| format!("{why}. {}", hosts.join(". ")))?;

    let _turn = channel::turn(key)?;
    let (head, over) = head::current(channel, key, scratch)?;
    let mut head = head.ok_or("the channel has no head any more")?;
    let (sealed, _, act) = due(&place, &head, (kit, n, why), scratch).at(kit)?;
    looked::takes(passed, &act, &[state(&head)])?;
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
            // A `stop` of this one leads behind that release, and both roles have read that nothing says what it left.
            lost: left.lost.filter(|lost| was < *lost),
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
        let late: Vec<_> = late
            .map(|row| {
                let part = |name: &str| row[name].as_str().unwrap_or("no reason given");
                format!("{}: {}", part("campaign"), part("why").replace('\n', " | "))
            })
            .collect();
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
    let watched = match (active, seen) {
        (Some(n), Some(seen)) => watched((channel, key), (kit, n), row, seen, scratch),
        _ => Vec::new(),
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
                    true => format!("Its time ended at {}, and the keeper of the channel names its hand", direct.until),
                }
            ),
            (true, false) => format!(
                "{kit} goes without {host}: {why}. Whoever keeps that host repairs it by {}, and it gets the release by itself then. Behind that \
                 time the keeper of the channel acts",
                direct.until
            ),
            (true, true) => format!(
                "{kit} goes without {host}, whose time ended at {}: {why}. The keeper of the channel calls `forget` for a host that is gone, and \
                 names its hand for one that reports. No release waits for it",
                direct.until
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

/// How far the active release N of KIT is by ROW, for whoever watches its activation. Behind its first day this names what is open alone.
fn watched(
    at: (&Channel, Option<&Path>),
    (kit, n): (&str, u64),
    row: &Row,
    seen: &Seen,
    scratch: &Path,
) -> Vec<String> {
    let direct = &row.direct.clone().unwrap_or_default();
    let since = parse_rfc3339(&direct.since);
    let mut others = held(seen, kit);
    others.remove(&n);
    // Most hosts have the active release, and then no manifest is read here but that one.
    let ways = match others.is_empty() {
        true => Ok(BTreeMap::new()),
        false => {
            others.insert(n);
            ways(at, kit, row, &others, scratch)
        }
    };
    let end = since.map_or_else(
        || "a time that is not known".into(),
        |since| rfc3339(since + WAITS),
    );
    let mute = |release: u64| {
        let all = ways.as_ref().ok()?;
        let why = unheard(kit, release, &Speaker::of(kit, all.get(&n)?), all)?;
        Some(format!(
            ". It does not hear the others, or they do not hear it, since release {n} came into force at {}: {why}. Whoever holds that campaign \
             lets it take the release by {end}, and behind that time the keeper of the channel names its hand",
            direct.since
        ))
    };
    let (mut has, mut runs, mut works) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    let (mut soon, mut behind) = (BTreeSet::new(), Vec::new());
    for report in seen.reports.iter().flatten() {
        let host = head::host_of(report);
        let fenced = direct.fenced.contains_key(host);
        let at = at_of(report);
        for (campaign, release, join) in back::joins(report, kit) {
            let mute = mute(release).filter(|_| release != n);
            let why = match (back::silent(report), release == n) {
                (None, true) => {
                    has.insert(host);
                    continue;
                }
                // The line on its fence names it.
                _ if fenced && mute.is_none() => continue,
                (None, false) if at <= since => {
                    soon.insert(host);
                    continue;
                }
                (None, false) => {
                    let mut why = back::words_of(report, &campaign);
                    why.push(back::reason(&join, &campaign, kit, ""));
                    why.join(". ")
                }
                (Some(why), true) => format!("it is the last word of this host: {why}"),
                (Some(why), false) => why,
            };
            let mute = mute.unwrap_or_default();
            behind.push(format!("{kit} release {n} is active, and {host} has release {release} for {campaign}: {why}{mute}"));
        }
        let rows = report["components"].as_array().into_iter().flatten();
        for row in rows.filter(|row| row["kit"] == kit) {
            if row["loaded"][n.to_string()]
                .as_u64()
                .is_some_and(|count| count > 0)
            {
                runs.insert(host);
            }
            let campaign = row["campaign"].as_str().unwrap_or("a campaign");
            if row["used"]["release"] == n {
                if row["used"]["count"].as_u64().is_some_and(|count| count > 0) {
                    works.insert(host);
                }
                behind.extend(row["used"]["failed"].as_str().map(|why| {
                    format!("{kit} release {n} is active, and its work FAILED at {host} for {campaign}: {why}. Its author looks first, and a `stop` with its number leads back")
                }));
            }
            // One that never had a release is in none of the rows above.
            if row["selected"].is_null() && !fenced {
                match at_of(report) <= since {
                    true => drop(soon.insert(host)),
                    false => {
                        let mut why = back::words_of(report, campaign);
                        why.push(back::reason(
                            &Join::of(report, campaign, kit),
                            campaign,
                            kit,
                            "",
                        ));
                        let why = why.join(". ");
                        behind.push(format!("{kit} release {n} is active, and {host} has no release of it for {campaign}, so that one starts nothing: {why}"));
                    }
                }
            }
            let changed = row["launchers"].as_array().into_iter().flatten();
            behind.extend(changed.filter_map(Value::as_str).map(|why| {
                format!("{kit} release {n} is active, and at {host} for {campaign}: {why}")
            }));
        }
    }
    let manifest = row.active().map(|sealed| match at.1 {
        Some(key) => kept(at.0, key, kit, sealed, scratch),
        None => manifest(at.0, kit, sealed, scratch),
    });
    // The line on the manifest says it where that does not read.
    let targets = manifest.and_then(Res::ok).map(|own| own.said.targets.hosts);
    for (host, campaigns) in targets.iter().flatten() {
        if direct.fenced.contains_key(host) {
            continue;
        }
        let mut reports = seen.reports.iter().flatten();
        let Some(report) = reports.find(|report| head::host_of(report) == host) else {
            let why = seen.lost.get(host).cloned();
            let why = why.unwrap_or_else(|| "it has no report".into());
            behind.push(format!("{kit} release {n} is active, and {host}, which is a target, says nothing of it: {why}"));
            continue;
        };
        let rows = report["components"].as_array().into_iter().flatten();
        let rows = rows.filter(|row| row["kit"] == kit);
        let mut known: BTreeSet<_> = rows.filter_map(|row| row["campaign"].as_str()).collect();
        let joins = back::joins(report, kit);
        known.extend(joins.iter().map(|(campaign, _, _)| campaign.as_str()));
        let lost = campaigns.iter().filter(|own| !known.contains(own.as_str()));
        let lost: Vec<_> = lost.map(String::as_str).collect();
        if !lost.is_empty() {
            behind.push(format!(
                "{kit} release {n} is active, and {host}, which is a target, has no join of {kit} for {}. What starts there is no release of the store. \
                 Whoever keeps that host enrolls it, or the next release names other targets",
                lost.join(", ")
            ));
        }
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
        "{kit} release {n} is active since {}. The next start gets it at {}. A live process runs it at {}. Work has ended on it at {}",
        direct.since,
        count(&has),
        count(&runs),
        count(&works)
    )];
    if !soon.is_empty() {
        said.push(format!(
            "{kit} release {n}: no report since its `activate` from {}",
            list(soon)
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
