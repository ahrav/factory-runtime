//! A direct release is the final release of one communication component. Its manifest is a signed object of its own, which the
//! channel's head names by its SHA-256. `docs/decisions/493-a-direct-release.md` has the rules.

use crate::channel::{self, all_open, holds_key, Channel, Parcel, Release, When, MAX_ENVELOPE};
use crate::deployment::bundle;
use crate::durable::sha256;
use crate::files::{self, At, Res};
use crate::head::{self, Direct, Head, Named, Row, Sealed, Seen};
use crate::host::SELF;
use crate::lay;
use crate::text::{parse_rfc3339, rfc3339};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

/// The greatest manifest form that this build reads. A host reports it as `communication`.
pub const FORM: u64 = 1;
/// The place of the manifests in the channel.
pub const PLACE: &str = "communication";
/// A report that is older says nothing on the build that its host runs now.
const LASTS: Duration = Duration::from_secs(72 * 3600);
/// The letters of the head that the reason of one fence takes at most.
const REASON: usize = 80;

/// The first and the last version of something that a release reads or hears.
pub type Range = [u64; 2];

pub fn within(range: Range, version: u64) -> bool {
    range[0] <= version && version <= range[1]
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Forms {
    pub reads: Range,
    pub writes: u64,
}

/// The release that takes over at a stop, or the reason why there is none.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Recovery {
    Release(Way),
    None(Without),
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Way {
    pub release: u64,
    /// `manifest` fills it in from the record of that release.
    #[serde(default)]
    pub digest: String,
    pub speaks: u64,
    /// The forms of the stored state that it reads.
    pub reads: Range,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Without {
    pub none: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Targets {
    /// The SHA-256 of the inventory that named these hosts.
    pub inventory: String,
    /// The campaigns of each host, by the name that its store reports.
    pub hosts: BTreeMap<String, BTreeSet<String>>,
}

/// What the author says of a component. The rest of its manifest follows from the tree and the channel.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Said {
    /// The version of the messages that it sends, and those that it accepts.
    pub speaks: u64,
    pub hears: Range,
    /// The other components that it needs, each with the least version that it has to speak.
    #[serde(default)]
    pub with: BTreeMap<String, u64>,
    pub state: Forms,
    pub recovery: Recovery,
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
    pub author: String,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Verifies the proof.
    Proof,
    /// Tries to break the change.
    Break,
}

/// The result of one of the two roles.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Looked {
    pub role: Role,
    pub by: String,
    /// The SHA-256 of the text that this role looked at.
    pub of: String,
    pub passed: bool,
    pub ran: Vec<String>,
    /// The SHA-256 of what these commands printed.
    pub output: String,
    pub at: String,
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
    /// The two results name the SHA-256 of this manifest without this field.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub looked: Vec<Looked>,
}

fn sum(text: &str) -> Res<String> {
    sha256(text.as_bytes()).map(|(_, sum)| sum).at("manifest")
}

pub fn is_sum(text: &str) -> bool {
    let digit = |c: u8| matches!(c, b'0'..=b'9' | b'a'..=b'f');
    text.len() == 64 && text.bytes().all(digit)
}

/// Why LOOKED is no pass of the two roles on the text with the sum OF, which AUTHOR wrote.
pub fn passed(looked: &[Looked], of: &str, author: &str) -> Res<()> {
    let [proof, other] = [Role::Proof, Role::Break].map(|role| {
        let mut own = looked.iter().filter(|looked| looked.role == role);
        own.next().filter(|_| own.next().is_none())
    });
    let (Some(proof), Some(other)) = (proof, other) else {
        return Err("the two-role check needs one result of `proof` and one of `break`".into());
    };
    for one in [proof, other] {
        let name = format!("the result of {:?} by {}", one.role, one.by).to_lowercase();
        let why = if !one.passed {
            "says that the check failed".to_owned()
        } else if one.of != of {
            format!("is for the text {}, and this one is {of}", one.of)
        } else if one.by.trim().is_empty() || one.by == author {
            "is by the author, or names nobody".to_owned()
        } else if one.ran.iter().all(|ran| ran.trim().is_empty()) || !is_sum(&one.output) {
            "names no command that ran, or no SHA-256 of its output".to_owned()
        } else if parse_rfc3339(&one.at).is_none_or(|at| at > SystemTime::now()) {
            format!("has the time {}, which is none that has passed", one.at)
        } else {
            continue;
        };
        return Err(format!("{name} {why}"));
    }
    match proof.by == other.by {
        true => Err(format!("both results are by {}", proof.by)),
        false => Ok(()),
    }
}

impl Manifest {
    /// The text on which the two roles give their results.
    pub fn core(&self) -> Res<String> {
        let looked = Vec::new();
        let core = Manifest {
            looked,
            ..self.clone()
        };
        serde_json::to_string(&core).at("manifest")
    }

    /// Reads the TEXT of a manifest. A form or a field of a later build is an error.
    pub fn read(text: &str) -> Res<Manifest> {
        let value: Value = serde_json::from_str(text).at("manifest")?;
        let form = value["form"].as_u64().unwrap_or(0);
        if form == 0 || form > FORM {
            return Err(format!(
                "its manifest has the form {form}, and this build reads {FORM}"
            ));
        }
        let manifest: Manifest = serde_json::from_value(value.clone()).at("manifest")?;
        let again = serde_json::to_value(&manifest).at("manifest")?;
        match again == value {
            true => Ok(manifest),
            false => Err("its manifest has a field that this build does not know".into()),
        }
    }

    /// What is wrong with it by itself, wherever it is read.
    fn sound(&self) -> Res<()> {
        let said = &self.said;
        let ranges = [
            Some(said.hears),
            Some(said.state.reads),
            said.recovery.reads(),
        ];
        if ranges.iter().flatten().any(|[first, last]| first > last) {
            return Err("a range of its manifest ends ahead of its start".into());
        }
        if said.speaks == 0 || !within(said.state.reads, said.state.writes) {
            return Err("it speaks version 0, or it does not read the state that it writes".into());
        }
        let bare = |text: &String| text.trim().is_empty();
        if bare(&said.author) || bare(&said.build) || !is_sum(&said.targets.inventory) {
            return Err("its manifest names no author, no build or no inventory".into());
        }
        if said.targets.hosts.is_empty() {
            return Err("its manifest names no target".into());
        }
        if let Some((site, _)) = said.sites.iter().find(|(_, sum)| !is_sum(sum)) {
            return Err(format!("the site {site} has no SHA-256"));
        }
        match &said.recovery {
            Recovery::Release(way) if way.release >= self.release => {
                Err("its recovery is no earlier release".into())
            }
            Recovery::None(none) if none.none.trim().is_empty() => {
                Err("it has no recovery, and the reason is absent".into())
            }
            _ => Ok(()),
        }
    }
}

impl Recovery {
    fn reads(&self) -> Option<Range> {
        match self {
            Recovery::Release(way) => Some(way.reads),
            Recovery::None(_) => None,
        }
    }
}

/// The object that holds the manifest of RELEASE of KIT.
pub fn object(kit: &str, release: u64) -> String {
    format!("{PLACE}/{kit}/{release}.json")
}

/// The manifest that a head names as SEALED, once each of its signatures and both results hold.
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
    passed(
        &manifest.looked,
        &sum(&manifest.core()?)?,
        &manifest.said.author,
    )
    .at(&what)?;
    Ok(manifest)
}

/// The release for which a call makes a manifest, or which it ships.
pub struct Asked<'a> {
    pub kit: &'a str,
    pub contract: &'a str,
    pub checks: BTreeSet<String>,
    pub tree: &'a Path,
}

/// The manifest of ASKED: what its author SAID, and what follows from the tree and from the channel under HEAD.
fn drawn(
    channel: &Channel,
    head: &Head,
    asked: &Asked,
    (said, release): (Said, u64),
    scratch: &Path,
) -> Res<Manifest> {
    let Asked {
        kit,
        contract,
        checks,
        tree,
    } = asked;
    channel::admits(kit, contract, checks)?;
    if *kit == SELF {
        return Err(format!(
            "{SELF}: the store's own program goes through its stages, so that a broken reader finds its repair"
        ));
    }
    let mut files = Vec::new();
    lay::paths(tree, "", &mut files)?;
    let mut manifest = Manifest {
        form: FORM,
        source: channel.source.clone(),
        kit: (*kit).to_owned(),
        release,
        digest: bundle::digest(tree).at(tree.display())?,
        contract: (*contract).to_owned(),
        checks: checks.clone(),
        files: files.into_iter().collect(),
        said,
        looked: Vec::new(),
    };
    manifest.sound().at(kit)?;
    if let Recovery::Release(way) = &mut manifest.said.recovery {
        let object = format!("releases/{}", way.release);
        let back = channel.parcel(kit, &object, scratch)?;
        let (back, _) = back.ok_or_else(|| format!("{kit}: the channel lacks {object}"))?;
        if let Some(gone) = back.withdrawn {
            return Err(format!(
                "{kit}: its recovery, release {}, was withdrawn at {}: {}",
                way.release, gone.at, gone.why
            ));
        }
        way.digest = back.release.digest;
    }
    if let Some(row) = head.kits.get(*kit) {
        let last = row.stands.is_some() || row.direct.is_some();
        if last && matches!(manifest.said.recovery, Recovery::None(_)) {
            return Err(format!(
                "{kit}: an earlier release stands, so the manifest names it as the recovery with the forms that it reads"
            ));
        }
    }
    apart(channel, head, &manifest, scratch)?;
    let looked = |role| Looked {
        role,
        by: "0".repeat(200),
        of: "0".repeat(64),
        passed: true,
        ran: vec!["0".repeat(4000)],
        output: "0".repeat(64),
        at: rfc3339(SystemTime::now()),
    };
    let full = Manifest {
        looked: vec![looked(Role::Proof), looked(Role::Break)],
        ..manifest.clone()
    };
    match Channel::sealed_length(&full)? > MAX_ENVELOPE {
        true => Err(format!(
            "{kit}: its manifest is too long for a signed text. A component of fewer files has the room"
        )),
        false => Ok(manifest),
    }
}

/// Refuses a manifest that names a file or a launcher of another component.
fn apart(channel: &Channel, head: &Head, own: &Manifest, scratch: &Path) -> Res<()> {
    let places = |manifest: &Manifest| -> BTreeSet<String> {
        let place = manifest.said.place.trim_end_matches('/').to_owned();
        let files = manifest.files.iter().filter(|_| !place.is_empty());
        let files = files.map(|path| format!("{place}/{path}"));
        files
            .chain(manifest.said.launchers.iter().cloned())
            .collect()
    };
    let mine = places(own);
    for (kit, row) in head.kits.iter().filter(|(kit, _)| **kit != own.kit) {
        for sealed in row.direct.iter().flat_map(Direct::sealed) {
            let other = manifest(channel, kit, sealed, scratch)?;
            if let Some(both) = mine.intersection(&places(&other)).next() {
                return Err(format!(
                    "{}: {both} belongs to release {} of {kit}. A file has one component",
                    own.kit, other.release
                ));
            }
        }
    }
    Ok(())
}

/// The next free number of KIT, and the numbers behind the last one that a call took which was cut off.
fn free(channel: &Channel, row: Option<&Row>, kit: &str, scratch: &Path) -> Res<(u64, Vec<u64>)> {
    let last = match row.and_then(|row| row.last().0) {
        Some(last) => last,
        None => {
            let newest = channel.newest(kit, scratch)?;
            newest.map_or(0, |parcel| parcel.release.generation)
        }
    };
    let past = channel.beyond(kit, last, scratch)?;
    Ok((past.last().unwrap_or(&last) + 1, past))
}

/// The text for the two roles: the manifest of ASKED by the DRAFT of its author, as `ship --direct` would sign it now.
pub fn draft(channel: &Channel, asked: &Asked, draft: &Path, scratch: &Path) -> Res<String> {
    let said: Said = files::read(draft)?;
    let head = head::read(channel, scratch)?.map(|(head, _)| head);
    let head = head.ok_or("the channel has no head yet, and `sign` makes it")?;
    let (release, _) = free(channel, head.kits.get(asked.kit), asked.kit, scratch)?;
    drawn(channel, &head, asked, (said, release), scratch)?.core()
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
pub fn covered(
    want: &BTreeMap<String, String>,
    known: &BTreeSet<&str>,
    fenced: &Fences,
) -> Res<()> {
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
            "these hosts are not ready. Repair each one, or name it with the reason in --fence \"HOST WHY\": {}",
            open.join("; ")
        )),
    }
}

/// The hosts that MANIFEST is for: its targets and each other host that reports the kit.
pub fn hosts<'a>(manifest: &'a Manifest, seen: &'a Seen) -> BTreeSet<&'a str> {
    let targets = manifest.said.targets.hosts.keys().map(String::as_str);
    let has = |report: &&Value| seen.has(report, &manifest.kit) == Some(true);
    let reports = seen.reports.iter().flatten().chain(seen.before());
    targets
        .chain(reports.filter(has).map(head::host_of))
        .collect()
}

/// Why each host of MANIFEST that lacks a reader of its form lacks one, by the reports in SEEN.
fn below(manifest: &Manifest, seen: &Seen) -> BTreeMap<String, String> {
    let why = |host: &str| {
        if let Some(why) = seen.lost.get(host) {
            return Some(format!("its report does not read: {why}"));
        }
        let mut reports = seen.reports.iter().flatten();
        let Some(report) = reports.find(|report| head::host_of(report) == host) else {
            return Some("it has no report".into());
        };
        let version = report["version"].as_str().unwrap_or("without a number");
        let reads = report[PLACE].as_u64().unwrap_or(0);
        if reads < manifest.form {
            return Some(format!(
                "its store is the build {version}, which reads no manifest of form {}",
                manifest.form
            ));
        }
        let at = report["at"].as_str().unwrap_or_default();
        let old = head::age(report).is_none_or(|age| age >= LASTS);
        old.then(|| format!("its last report is of {at}"))
    };
    let hosts = hosts(manifest, seen).into_iter();
    hosts
        .filter_map(|host| Some((host.to_owned(), why(host)?)))
        .collect()
}

/// A host whose store refuses a head with a field that it does not know, and with it every kit.
fn deaf(seen: &Seen) -> Option<&str> {
    let mut reports = seen.reports.iter().flatten().chain(seen.before());
    let young = |report: &Value| head::age(report).is_some_and(|age| age < LASTS);
    let deaf = reports
        .find(|report| !head::is_unknown(report) && report.get("form").is_none() && young(report));
    deaf.map(head::host_of)
}

pub struct Shipped<'a> {
    pub asked: Asked<'a>,
    /// The file that `manifest` made, on which both results were given.
    pub manifest: &'a Path,
    pub looked: Vec<Looked>,
    pub from: &'a str,
    pub fenced: Fences,
    pub open: bool,
}

/// Signs the manifest and the release of WANTED and names both in the head. Each host with the kit installs it then, and it takes no work.
pub fn ship(channel: &Channel, key: &Path, wanted: Shipped, scratch: &Path) -> Res<String> {
    let kit = wanted.asked.kit;
    let tree = &fs::canonicalize(wanted.asked.tree).at(wanted.asked.tree.display())?;
    let asked = Asked {
        tree,
        ..wanted.asked
    };
    if holds_key(tree, key)? {
        return Err(format!(
            "{}: a file of the tree is the private key",
            tree.display()
        ));
    }
    if !wanted.open {
        all_open(tree)?;
    }
    let text = fs::read_to_string(wanted.manifest).at(wanted.manifest.display())?;
    let given = Manifest::read(&text).at(wanted.manifest.display())?;
    if !given.looked.is_empty() || given.core()? != text {
        return Err(format!(
            "{}: it is no text that `manifest` wrote. The results come by --looked",
            wanted.manifest.display()
        ));
    }
    passed(&wanted.looked, &sum(&text)?, &given.said.author).at(kit)?;
    let seen = head::look_with(channel, key, scratch)?;
    if let Some(host) = deaf(&seen) {
        return Err(format!(
            "{kit}: the store of {host} would refuse the whole head with a direct release in it. Ship {SELF} there first"
        ));
    }
    let known = hosts(&given, &seen);
    covered(&below(&given, &seen), &known, &wanted.fenced).at(kit)?;
    let full = Manifest {
        looked: wanted.looked,
        ..given.clone()
    };
    let sealed = Sealed {
        release: Named {
            generation: given.release,
            digest: given.digest.clone(),
        },
        manifest: sum(&serde_json::to_string(&full).at("manifest")?)?,
    };
    let mut said = format!(
        "{kit} release {} is final. Each host with the kit installs it, and `activate` gives it work: {}",
        given.release, given.digest
    );
    for (host, why) in &wanted.fenced {
        said += &format!("\n{kit} goes without {host}: {why}");
    }
    // A call that ended behind the publisher's own copy of the head has done all but the last step.
    let (head, _) = head::current(channel, key, scratch)?;
    let row = head.and_then(|mut head| head.kits.remove(kit));
    if let Some(direct) = row.and_then(|row| row.direct) {
        if direct.installs.as_ref() == Some(&sealed) && direct.fenced == wanted.fenced {
            channel.show(key, scratch)?;
            return Ok(said);
        }
    }
    let archive = scratch.join(format!("{kit}.sent"));
    channel::pack(tree, &archive)?;
    let (bytes, packed) = sha256(fs::File::open(&archive).at("archive")?).at("archive")?;
    let place = format!("{kit}/archives/{packed}.tar.zst");
    // The turn of the key is free while the archive goes up, so a `stop` and a `freeze` go through.
    judged(channel, key, &asked, &given, scratch)?;
    channel.put(&archive, &place, When::Always)?;
    files::remove(&archive)?;
    let done = (|| {
        let _turn = channel::turn(key)?;
        let (mut head, over) = judged(channel, key, &asked, &given, scratch)?;
        if channel.version(&place, scratch)? == When::Absent {
            return Err(format!(
                "{kit}: its archive went from the channel meanwhile. Run this again"
            ));
        }
        let row = head.kits.entry(kit.to_owned()).or_default();
        let direct = row.direct.get_or_insert_default();
        direct.installs = Some(sealed.clone());
        direct.fenced.clone_from(&wanted.fenced);
        head::room(&head).at(kit)?;
        let file = scratch.join("manifest");
        channel.seal(key, &full, &file)?;
        let name = object(kit, given.release);
        // A call that was cut off can have laid the same text there.
        let over_own = match channel.text(&name, &name, scratch)? {
            None => When::Absent,
            Some((_, version)) => When::Still(version),
        };
        channel.put(&file, &name, over_own)?;
        manifest(channel, kit, &sealed, scratch)?;
        let release = Release {
            kit: kit.to_owned(),
            contract: given.contract.clone(),
            generation: given.release,
            digest: given.digest.clone(),
            ready_at: rfc3339(SystemTime::now()),
            checks: given.checks.clone(),
            more: BTreeMap::new(),
        };
        let parcel = Parcel::of(
            release,
            (packed.clone(), bytes),
            &channel.source,
            wanted.from,
        );
        channel.seal(key, &parcel, &file)?;
        let name = format!("{kit}/releases/{}.json", given.release);
        channel.put(&file, &name, When::Absent)?;
        // Another call can have taken the number in between, and a cut off one of the same tree has left the same record.
        channel.numbered(kit, &sealed.release, scratch)?;
        head::sign(channel, key, &mut head, over, scratch)
    })();
    done.map_err(|why| {
        let of = (&*given.digest, &*rfc3339(SystemTime::now()));
        match channel.cleanse(key, kit, of, (&packed, false), scratch) {
            Ok(_) => why,
            Err(other) => format!("{why}. Its archive can still lie in the channel: {other}"),
        }
    })?;
    Ok(said)
}

/// The head over which the release of GIVEN goes, once nothing that this call reads now speaks against it.
fn judged(
    channel: &Channel,
    key: &Path,
    asked: &Asked,
    given: &Manifest,
    scratch: &Path,
) -> Res<(Head, When)> {
    let kit = asked.kit;
    let (head, over) = head::current(channel, key, scratch)?;
    let head = head.ok_or("the channel has no head yet, and `sign` makes it")?;
    if let Some(why) = head.refusal(kit) {
        return Err(format!("{kit}: {why}"));
    }
    let row = head.kits.get(kit);
    let (next, past) = free(channel, row, kit, scratch)?;
    let named = row.is_some_and(|row| row.names().iter().any(|(n, _)| *n == given.release));
    let own = |n: u64| -> Res<bool> {
        let parcel = channel.parcel(kit, &format!("releases/{n}"), scratch)?;
        let same = |(parcel, _): (Parcel, String)| {
            let release = &parcel.release;
            parcel.withdrawn.is_none()
                && release.carries(&given.digest, &given.contract, &given.checks)
        };
        Ok(parcel.is_some_and(same))
    };
    let cut = past.contains(&given.release) && own(given.release)?;
    if named || given.release != next && !cut {
        return Err(format!(
            "{kit}: the manifest is for release {}, and the next one is release {next}. Make it anew with `manifest`, and ask \
             both roles again",
            given.release
        ));
    }
    let last = row.and_then(|row| row.last().0);
    let last = last.map(|n| channel.parcel(kit, &format!("releases/{n}"), scratch));
    if let Some((last, _)) = last.transpose()?.flatten() {
        if let Some(lost) = last.release.checks.difference(&given.checks).next() {
            return Err(format!(
                "{kit}: release {} has the check {lost}, and each later one keeps it",
                last.release.generation
            ));
        }
    }
    let now = drawn(
        channel,
        &head,
        asked,
        (given.said.clone(), given.release),
        scratch,
    )?;
    match now == *given {
        true => Ok((head, over)),
        false => Err(format!(
            "{kit}: the tree, the checks or the recovery are others than in the manifest. Make it anew with `manifest`, and ask \
             both roles again"
        )),
    }
}

/// Why KIT takes no release by stages, by the urgent road or by the gate.
pub fn refusal(head: Option<&Head>, kit: &str) -> Option<String> {
    let row = head?.kits.get(kit)?;
    row.direct.is_some().then(|| {
        format!("{kit} is a communication component. Each of its releases is final and goes by `ship --direct`")
    })
}
