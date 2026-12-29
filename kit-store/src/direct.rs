//! A direct release is the final release of one communication component. The channel's head names it by its manifest, and it enters no
//! trial. Each host installs it, and `activate` lets it stand. `docs/decisions/493-a-direct-release.md` has the rules.

use crate::back;
use crate::channel::{self, may_ship, Channel, Parcel, Release, When, MAX_ENVELOPE};
use crate::durable::sha256;
use crate::files::{self, At, Res};
use crate::head::{self, Head, Named, Row, Sealed, Seen};
use crate::host::SELF;
use crate::lay;
use crate::looked::{self, Passed};
use crate::text::{parse_rfc3339, rfc3339, shown};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path};
use std::time::{Duration, SystemTime};

/// The greatest manifest form that this build reads. A host reports it as `communication`.
pub const FORM: u64 = 1;
/// The place of the manifests in the channel.
pub const PLACE: &str = "communication";
/// A report that is older says nothing on the build that its host runs now.
const LASTS: Duration = Duration::from_secs(72 * 3600);
/// How long a release waits for its `activate`. Then it ends by itself, and each fence with it.
const WAITS: Duration = Duration::from_secs(24 * 3600);
/// The letters of the head that the reason of one fence takes at most.
const REASON: usize = 80;

/// The first and the last version of something that a release reads or hears.
pub type Range = [u64; 2];

fn within([first, last]: Range, version: u64) -> bool {
    first <= version && version <= last
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Forms {
    pub reads: Range,
    pub writes: u64,
}

/// The release that a `stop` leads back to, which is the one that stands at the call. The program fills its number and tree in.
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
        let reads = |[first, last]: Range| format!("{first} to {last}");
        let writes = said.state.writes;
        let why = if !within(said.state.reads, writes) {
            format!("it writes the state in form {writes} and does not read that")
        } else if !within(way.reads, writes) {
            format!(
                "it writes the state in form {writes}, and its way back, release {}, reads {}",
                way.release,
                reads(way.reads)
            )
        } else if !within(way.hears, said.speaks) {
            format!(
                "it speaks version {}, and its way back, release {}, hears {}",
                said.speaks,
                way.release,
                reads(way.hears)
            )
        } else if !within(said.hears, way.speaks) {
            format!(
                "it hears {}, and release {}, which stands, speaks version {}",
                reads(said.hears),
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
        let place = said
            .running
            .as_ref()
            .map(|running| Path::new(&running.place));
        let plain = |place: &Path| {
            place
                .components()
                .all(|part| matches!(part, Component::Normal(_)))
        };
        if place.is_some_and(|place| place.as_os_str().is_empty() || !plain(place)) {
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

    /// Where each of its files and launchers lies, as far as the manifest says it.
    fn places(&self) -> BTreeSet<String> {
        let place = self.said.place.trim_end_matches('/');
        let files = self.files.iter().filter(|_| !place.is_empty());
        let files = files.map(|path| format!("{place}/{path}"));
        files.chain(self.said.launchers.iter().cloned()).collect()
    }
}

/// The object that holds the manifest of RELEASE of KIT.
pub fn object(kit: &str, release: u64) -> String {
    format!("{PLACE}/{kit}/{release}.json")
}

/// The manifest that a head names as SEALED, under the signature of the channel's key.
pub fn manifest(channel: &Channel, kit: &str, sealed: &Sealed, scratch: &Path) -> Res<Manifest> {
    let release = &sealed.release;
    let what = format!("{kit}: the manifest of release {}", release.generation);
    let text = channel.text(&object(kit, release.generation), &what, scratch)?;
    let (text, _) = text.ok_or_else(|| format!("{what} is absent"))?;
    let text = text?;
    if sum(&text)? != sealed.manifest {
        return Err(format!("{what} is another one than the head names"));
    }
    let manifest = Manifest::read(&text).at(&what)?;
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

/// The hosts that go without a release, each with the reason.
pub type Fences = BTreeMap<String, String>;

/// Each fence as `HOST WHY`.
pub fn fences(given: &[&str]) -> Res<Fences> {
    let one = |text: &&str| {
        let (host, why) = text.trim().split_once(char::is_whitespace)?;
        let why: String = why.trim().chars().take(REASON).collect();
        (!why.is_empty()).then(|| (host.to_owned(), why))
    };
    let all = given.iter().map(|text| {
        one(text).ok_or_else(|| format!("--fence {text:?}: expected a host and the reason"))
    });
    all.collect()
}

/// Refuses where one of the hosts in WANT has a reason that FENCED does not cover, and where a fence names another host.
fn covered(want: &Fences, known: &BTreeSet<&str>, fenced: &Fences) -> Res<()> {
    if let Some(host) = fenced.keys().find(|host| !known.contains(host.as_str())) {
        return Err(format!(
            "--fence {host}: it is no target and has no such kit"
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
    channel: &Channel,
    head: &Head,
    asked: &Asked,
    (digest, release): (&str, Option<u64>),
    scratch: &Path,
) -> Res<Manifest> {
    let kit = asked.kit;
    if let Some(why) = head.refusal(kit) {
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
    if !back::has_tree(channel, kit, &was, scratch)? {
        return Err(format!("the channel has no tree of release {} any more, which stands, so nothing leads back from this one", stands.generation));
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
    apart(channel, head, &manifest, scratch)?;
    match Channel::sealed_length(&manifest)? > MAX_ENVELOPE {
        true => Err(
            "its manifest is too long for a signed text. A component of fewer files has the room"
                .into(),
        ),
        false => Ok(manifest),
    }
}

/// Refuses a manifest that names a file or a launcher of another component.
fn apart(channel: &Channel, head: &Head, own: &Manifest, scratch: &Path) -> Res<()> {
    let mine = own.places();
    for (kit, row) in head.kits.iter().filter(|(kit, _)| **kit != own.kit) {
        if let Some(sealed) = row.sealed() {
            let other = manifest(channel, kit, sealed, scratch)?;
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

/// What both roles look at: the release, what follows from its manifest, and the hosts that go without it.
fn act(manifest: &Manifest, asked: &Asked) -> Res<String> {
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
        act += &format!("it goes without {}: {}\n", shown(host), shown(why));
    }
    if asked.open {
        act += "its files that are closed to other logins go with it\n";
    }
    Ok(act + &format!("for: {}\n", shown(asked.from)))
}

/// Signs the release of ASKED and its manifest, and names both in the head. Each host with the kit installs it then.
pub fn ship(
    channel: &Channel,
    key: &Path,
    asked: Asked,
    passed: Option<&Passed>,
    scratch: &Path,
) -> Res<Vec<String>> {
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
        let manifest = drawn(channel, &head, &asked, (digest, again), scratch).at(kit)?;
        if sum(&manifest.text()?)? == sealed.manifest {
            return Ok(told(&manifest, &asked.fenced, &until));
        }
    }
    let manifest = drawn(channel, &head, &asked, (digest, None), scratch).at(kit)?;
    let known = hosts(&manifest, &seen);
    let below = known
        .iter()
        .filter_map(|host| Some(((*host).to_owned(), deaf_at(&seen, host)?)));
    covered(&below.collect(), &known, &asked.fenced).at(kit)?;
    let act = act(&manifest, &asked)?;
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
            || drawn(channel, &head, &asked, (digest, again), scratch)? != manifest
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
            more: BTreeMap::new(),
        });
        head::room(&head)?;
        let file = scratch.join("manifest");
        channel.seal(key, &manifest, &file)?;
        let name = object(kit, manifest.release);
        let over_own = channel.version(&name, scratch)?;
        channel.put(&file, &name, over_own)?;
        self::manifest(channel, kit, &sealed, scratch)?;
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
        head::sign_there(channel, key, &mut head, over, scratch)?;
        Ok(told(&manifest, &asked.fenced, &until))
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
/// what still waits, who ends it and when it ends by itself. The first value says whether ROW is another one now.
pub fn pass(kit: &str, row: &mut Row, seen: Option<&Seen>) -> (bool, Vec<String>) {
    let Some(direct) = &mut row.direct else {
        return (false, Vec::new());
    };
    let over = |until: &str| parse_rfc3339(until).is_none_or(|until| until <= SystemTime::now());
    let mut said = Vec::new();
    let Some(sealed) = &direct.installs else {
        return (false, said);
    };
    let n = sealed.release.generation;
    if over(&direct.until) {
        said.push(format!(
            "{kit} release {n} has ended, since nobody activated it by {}. Each host removes its copy, and nothing that runs changes. Its author \
             ships it again",
            direct.until
        ));
        *direct = head::Direct::default();
        return (true, said);
    }
    let shipped = parse_rfc3339(&direct.until).and_then(|until| until.checked_sub(WAITS));
    let there = seen.map(|seen| ready(seen, kit, sealed, &direct.fenced, shipped));
    let There { at, soon, other } = there.unwrap_or_default();
    let list = |hosts: BTreeSet<&str>| hosts.into_iter().collect::<Vec<_>>().join(", ");
    let at = match at.is_empty() {
        true => "at no host yet".to_owned(),
        false => format!("at {}", list(at)),
    };
    said.push(format!(
        "{kit} release {n} is installed {at} and not active. Its author calls `activate` or `stop`, and without that it ends by itself at {}",
        direct.until
    ));
    if !soon.is_empty() {
        said.push(format!(
            "{kit} release {n}: no report since its `ship` from {}",
            list(soon)
        ));
    }
    let other = other.iter();
    said.extend(other.map(|(host, why)| {
        format!("{kit} release {n} is not installed at {host}: {why}. Whoever keeps that host looks first")
    }));
    let before = direct.fenced.len();
    direct.fenced.retain(|host, why| {
        let stays = seen.is_none_or(|seen| deaf_at(seen, host).is_some());
        if !stays {
            said.push(format!(
                "{kit}: {host} reads the manifest now, so it installs release {n} too"
            ));
        } else {
            said.push(format!(
                "{kit} goes without {host}: {why}. Whoever keeps that host repairs it, and it installs the release by itself then"
            ));
        }
        stays
    });
    (direct.fenced.len() != before, said)
}

/// Why KIT takes no release by stages, by the urgent road or by the gate.
pub fn refusal(head: Option<&Head>, kit: &str) -> Option<String> {
    let row = head?.kits.get(kit)?;
    row.direct.is_some().then(|| {
        format!("{kit} is a communication component. Each of its releases is final and goes by `ship --direct`")
    })
}
