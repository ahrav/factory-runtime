//! The change of the publisher's key. The key that the hosts have vouches for its successor in one object of
//! the channel, `keys/OLD-PUBLIC-KEY.json`, which both keys sign. A host that finds it under its own key saves
//! the new one and takes nothing by the old one from then on. The holder of a stolen key can sign such an
//! object too, so there the hosts get the new key by `setup`, outside the channel.

use crate::back;
use crate::channel::{self, Channel, Miss, Parcel, When, MAX_ENVELOPE, PLACES};
use crate::direct;
use crate::durable::sha256;
use crate::files::{self, At, Res};
use crate::head::{self, Head, Named};
use crate::host::{Config, Top};
use crate::looked::{self, Passed};
use crate::pass::QUIET;
use crate::text::{rfc3339, shown};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

#[derive(Deserialize, Serialize)]
struct Rotation {
    source: String,
    old: String,
    new: String,
}

/// Each signature covers `body` byte for byte.
#[derive(Deserialize, Serialize)]
struct Envelope {
    body: String,
    old: String,
    new: String,
}

fn object(key: &str) -> String {
    format!("keys/{key}.json")
}

/// The first letters of a key, which tell a person one from the other.
pub fn short(key: &str) -> String {
    key.chars().take(12).collect()
}

/// The key that follows CHANNEL's own, as both of them signed it.
fn next(channel: &Channel, file: &Path) -> Res<String> {
    let what = format!("the change of the key {}", short(&channel.key));
    if file.metadata().at(&what)?.len() > MAX_ENVELOPE {
        return Err(format!("{what} does not read"));
    }
    let Envelope { body, old, new } =
        files::read(file).map_err(|_| format!("{what} does not read"))?;
    if !channel::verifies(&channel.key, &body, &old) {
        return Err(format!(
            "{what} is not signed by the key that it leads from"
        ));
    }
    let named: Rotation = serde_json::from_str(&body).at(&what)?;
    if !channel::verifies(&named.new, &body, &new) {
        return Err(format!("{what} is not signed by the key that it leads to"));
    }
    if named.source != channel.source {
        return Err(format!("{what} was signed for {}", named.source));
    }
    if named.old != channel.key {
        let old = short(&named.old);
        return Err(format!("{what} leads from another key, {old}"));
    }
    Ok(named.new)
}

/// `look` returns `Ok(None)` when the rotation object is absent. For a present object, `Seen` pairs the successor-key result with the object's
/// version and optional timestamp. An outer `Err` reports a channel read failure; an inner `Err` reports an invalid rotation object.
fn look(channel: &Channel, scratch: &Path) -> Res<Option<Seen>> {
    let file = scratch.join("rotation");
    let seen = channel.get_at(&object(&channel.key), &file, MAX_ENVELOPE)?;
    Ok(seen.map(|(version, at)| (next(channel, &file), version, at)))
}

type Seen = (Res<String>, String, Option<String>);

/// An error where the key of CHANNEL has a successor there. What it signs then, no host takes, and it would lie in
/// the place of what the successor signed.
pub fn stands(channel: &Channel, key: Option<&Path>, scratch: &Path) -> Res<()> {
    match look(channel, scratch)? {
        Some((Ok(new), _, at)) => Err(unfinished(channel, key, (&new, at))),
        _ => Ok(()),
    }
}

fn unfinished(channel: &Channel, key: Option<&Path>, (new, at): (&str, Option<String>)) -> String {
    let since = at.map_or(String::new(), |at| format!(" since {at}"));
    let quoted = |file: &Path| channel::in_shell(&file.to_string_lossy());
    let file = channel.file.as_deref();
    let file = file.map_or("CHANNEL.json".to_owned(), quoted);
    let (next, began) = match key.and_then(|key| successor(channel, key, new)) {
        Some((next, at)) => (quoted(&next), format!(" Its last try began at {at}.")),
        None => ("NEW-KEY".to_owned(), String::new()),
    };
    let key = key.map_or("KEY".to_owned(), quoted);
    format!(
        "the channel leads from this key to {}{since}, and {file} names the old one. No call with the old key signs there, a `stop` neither. Where the \
         `rotate` was cut off, the same call finishes it: `kit-store rotate {file} {key} {next}`, with the --gone and the --why that it had.{began} The \
         session that began it makes that call at once. Behind an hour the keeper of the channel makes it, or the second keeper where that one is \
         absent, and then starts the timers with the new key. Where the `rotate` has ended, this is an old copy of the file. Where the publisher \
         signed no such change, someone else holds the key",
        short(new)
    )
}

fn successor(channel: &Channel, key: &Path, new: &str) -> Option<(PathBuf, String)> {
    let all = fs::read_dir(files::directory_of(key)).ok()?.flatten();
    let mut all = all.map(|entry| key.with_file_name(entry.file_name()));
    let file = all.find(|file| {
        let public = || channel::pair(file).map(|pair| channel::public(&pair));
        head::before(channel, file).contains(&channel.key) && public().as_deref() == Ok(new)
    })?;
    let note = head::beside(channel, &file, "before").ok()?;
    let at = note.metadata().and_then(|note| note.modified()).ok()?;
    Some((file, rfc3339(at)))
}

/// Follows the channel from the key in the store's config.json to the last one that it leads to, and saves each on
/// the way. The value is the reason why an object there was refused.
pub fn follow(top: &Top, config: &mut Config) -> Res<Option<String>> {
    let mut left = BTreeSet::new();
    loop {
        let new = match look(&config.channel, &top.scratch())? {
            None => return Ok(None),
            Some((Err(why), ..)) => return Ok(Some(why)),
            Some((Ok(new), ..)) => new,
        };
        left.insert(config.channel.key.clone());
        if left.contains(&new) {
            return Ok(Some(format!("the channel leads back to {}", short(&new))));
        }
        // A later build's field in the record stays.
        let file = top.at("config.json");
        let mut record: Value = files::read(&file)?;
        record["channel"]["key"] = new.as_str().into();
        files::save(&file, &record)?;
        config.channel.key = new;
    }
}

/// One channel with the file that names it, under the old key and under the new one.
struct Way {
    file: PathBuf,
    /// The old key has no file.
    lost: bool,
    named: Channel,
    old: Channel,
    new: Channel,
}

pub struct Wanted<'a> {
    pub files: Vec<&'a str>,
    /// None where the key is lost. The channel then says by the old public key what is in force.
    pub key: Option<&'a Path>,
    pub new: &'a Path,
    /// Nothing vouches for the old key, and what the channel shows by it counts for nothing.
    pub stolen: bool,
    /// The hosts that the publisher goes on without. That takes the check by two roles, and so does each host that `forget` took out of
    /// the count. A stolen key waits for no host.
    pub gone: BTreeSet<String>,
    pub why: &'a str,
    pub passed: Option<Passed>,
}

impl Wanted<'_> {
    /// Whether each host gets the new key by `setup`, since nothing in the channel leads to it.
    fn outside(&self) -> bool {
        self.stolen || self.key.is_none()
    }
}

/// Puts each channel under the key NEW. The change of one that does not answer comes with the same call again. The
/// second value holds each fault.
pub fn rotate(wanted: &Wanted<'_>, scratch: &Path) -> Res<(Vec<String>, Vec<String>)> {
    let from = wanted.key.map(channel::pair).transpose()?;
    let to = channel::pair(wanted.new)?;
    let (old, new) = (from.as_ref().map(channel::public), channel::public(&to));
    if old.as_ref() == Some(&new) {
        return Err("both files hold the same key".into());
    }
    let (mut said, mut ways, mut faults) = (Vec::new(), Vec::new(), Vec::new());
    for file in &wanted.files {
        // The new key goes into the file itself, where the name is a link to it.
        let file = fs::canonicalize(file).at(file)?;
        let named = Channel::given(&file)?;
        named.check()?;
        let old = old.clone().unwrap_or_else(|| named.key.clone());
        if wanted.key.is_none() && old == new {
            said.push(format!("{} names the new key already", file.display()));
            // `advance` would lay its own head over one that came back since.
            if let Err(why) = head::read(&named, scratch) {
                faults.push(format!(
                    "{}: {why}. Where a later head by the old key came back, put the old public key into {} again and run the same \
                     call",
                    named.source,
                    file.display()
                ));
            }
            continue;
        }
        if named.key != old && named.key != new {
            return Err(format!(
                "{}: it names neither of the two keys",
                file.display()
            ));
        }
        let under = |key: &String| Channel {
            key: key.clone(),
            ..named.clone()
        };
        let (old, new) = (under(&old), under(&new));
        ways.push(Way {
            file,
            lost: wanted.key.is_none(),
            named,
            old,
            new,
        });
    }
    let _turns = (
        wanted.key.map(channel::turn).transpose()?,
        channel::turn(wanted.new)?,
    );
    let (mut open, mut held, mut lines) = (Vec::new(), Vec::new(), Vec::new());
    // Every channel that answers is asked ahead of the first write to any.
    for way in &ways {
        let source = &way.named.source;
        match ready(way, wanted, scratch) {
            Ok(Ready {
                least,
                seen,
                holds,
                notes,
                left,
                state,
            }) => {
                if !wanted.stolen && !(wanted.gone.is_empty() && left.is_empty()) {
                    let left = match left.is_empty() {
                        true => "no host that this channel knows".to_owned(),
                        false => left.join(", "),
                    };
                    lines.push(format!(
                        "{state}. From the key {}, without {left}",
                        way.old.key
                    ));
                }
                held.extend(holds.into_iter().map(|why| format!("{source}: {why}")));
                said.extend(notes.into_iter().map(|note| format!("{source}: {note}")));
                open.push((way, least, seen));
            }
            Err(why) => faults.push(format!("{source}: {why}")),
        }
    }
    if !held.is_empty() {
        return Err(format!("nothing is changed. {}", held.join("; ")));
    }
    if !lines.is_empty() {
        if wanted.why.trim().is_empty() {
            return Err(format!(
                "nothing is changed. The rotation goes on without a host, so it needs the reason in --why: {}",
                lines.join("; ")
            ));
        }
        let lost = if wanted.key.is_none() {
            ", since the present one is lost"
        } else {
            ""
        };
        let what = format!(
            "rotate to the key {new}{lost}\nfor: {}\n",
            shown(wanted.why)
        );
        looked::takes(wanted.passed.as_ref(), &what, &lines)?;
    }
    let body = |way: &Way, from| {
        let named = Rotation {
            source: way.named.source.clone(),
            old: way.old.key.clone(),
            new: way.new.key.clone(),
        };
        let body = serde_json::to_string(&named).at("rotation")?;
        let [old, new] = [from, &to].map(|pair| channel::signature(pair, &body));
        Ok::<_, String>(Envelope { body, old, new })
    };
    for (way, least, seen) in open {
        let source = &way.named.source;
        if let Some(passed) = wanted.passed.as_ref().filter(|_| !lines.is_empty()) {
            // The new key signs it, since the hosts and `fleet` read by that one behind this.
            if let Err(why) = passed.lay(&way.new, wanted.new, scratch) {
                faults.push(format!("{source}: {why}. Run the same call again"));
                continue;
            }
        }
        let from = from.as_ref().filter(|_| !wanted.stolen);
        let vouch = from.map(|from| body(way, from)).transpose()?;
        match change(way, wanted, vouch, (least, seen), scratch) {
            Ok((lines, missed)) => {
                said.extend(lines.into_iter().map(|line| format!("{source}: {line}")));
                faults.extend(missed.into_iter().map(|why| format!("{source}: {why}")));
            }
            Err(why) => faults.push(format!("{source}: {why}. Run the same call again")),
        }
    }
    Ok((said, faults))
}

struct Ready {
    /// The greatest serial that a host has reported.
    least: u64,
    /// With a lost key the head that was checked, and the version that its write replaces. A head that another writer lays into a
    /// bucket behind that fails the write.
    seen: Option<(Option<Head>, When)>,
    /// Why this channel cannot change its key now.
    holds: Vec<String>,
    notes: Vec<String>,
    /// The hosts that the change leaves behind, by --gone or by an earlier `forget`, each with how the channel shows it.
    left: Vec<String>,
    /// How the head reads that goes over to the new key.
    state: String,
}

// Reads alone. The reports are unsigned, so this keeps the publisher from an oversight, and from no liar.
fn ready(way: &Way, wanted: &Wanted<'_>, scratch: &Path) -> Res<Ready> {
    let (mut holds, mut notes) = (Vec::new(), Vec::new());
    if let Some((Ok(_), ..)) = look(&way.new, scratch)? {
        holds
            .push("it has left the new key once already. Make another with `kit-store key`".into());
    }
    let mut leads = String::new();
    if let Some((Ok(next), ..)) = look(&way.old, scratch)? {
        let other = short(&next);
        if next != way.new.key && wanted.key.is_none() {
            leads = format!(
                ". The channel leads from this key to {other}, so take the channel's file from a host that is on that one. \
                 Where that change was never finished or is not yours, remove {} from the channel and run the same call again",
                object(&way.old.key)
            );
        }
        if next != way.new.key && wanted.outside() {
            notes.push(format!(
                "it leads each host that still has the old key to {other}, by an object that the old key signed"
            ));
        } else if next != way.new.key {
            holds.push(format!(
                "it leads from the old key to {other} already, so go on from that one"
            ));
        }
    }
    let (mut least, mut seen_by, mut left) = (0, BTreeMap::new(), Vec::new());
    for (host, report) in way.named.reports(scratch)? {
        let report = match report {
            Ok(report) => report,
            Err(why) => {
                match wanted.gone.contains(&host) {
                    true => left.push(format!("{} (its report does not read)", shown(&host))),
                    false if wanted.stolen => {}
                    false => holds.push(format!("a report does not read: {why}")),
                }
                continue;
            }
        };
        if report["removed"].is_string() {
            // A host that removed its store says so itself. The publisher said this for another one.
            let why = report["forgotten"].as_str();
            left.extend(why.map(|why| format!("{} (`forget`: {})", shown(&host), shown(why))));
            continue;
        }
        let host = report["host"].as_str().unwrap_or_default();
        if wanted.outside() {
            match report["head"].as_u64().unwrap_or(0) {
                seen if seen < head::GREATEST => {
                    if wanted.gone.contains(host) {
                        left.push(format!("{} (it has seen the head {seen})", shown(host)));
                    }
                    least = least.max(seen);
                    seen_by.insert(host.to_owned(), seen);
                }
                seen => notes.push(format!(
                    "{host} says that it has seen the head {seen}, and none can follow that. Remove its store and \
                     set it up anew"
                )),
            }
        } else if wanted.gone.contains(host) {
            let why = waits(&report).map_or("it would follow the change".into(), |(why, _)| why);
            left.push(format!("{} ({})", shown(host), shown(&why)));
        } else if let Some((why, cure)) = waits(&report) {
            let cure = cure.map_or(String::new(), |cure| {
                format!(
                    ". {cure}, or name it in --gone where it does not come back, which takes the check by two roles"
                )
            });
            holds.push(format!("{host}: {why}{cure}"));
        }
    }
    let (old, new) = ((&way.old, wanted.key), (&way.new, wanted.new));
    let (head, over) =
        head::handed(old, new, wanted.stolen, least, scratch).map_err(|why| why + &leads)?;
    if wanted.key.is_none() {
        holds.extend(behind(way, wanted, &seen_by, scratch)?);
        holds.extend(head::apart(&way.old, &way.new, wanted.new, scratch)?);
        if matches!(over, When::Absent) && !leads.is_empty() {
            holds.push(format!("it shows no head{leads}"));
        }
    }
    for place in PLACES {
        let named = head.as_ref().map(|head| head.kits.contains_key(place));
        // When `wanted.stolen` is true and a head exists, only entries in `head.kits` can trigger a reserved-name hold.
        if wanted.stolen && named == Some(false) {
            continue;
        }
        let mut found = named == Some(true);
        for channel in [&way.old, &way.new] {
            let object = format!("{place}/latest.json");
            let seen = channel.seen::<Parcel>(&object, &object, scratch)?;
            let parcel = seen.and_then(|(parcel, _)| parcel.ok());
            found |= parcel.is_some_and(|p| p.release.kit == place && p.source == channel.source);
        }
        if found {
            holds.push(format!(
                "it holds a release of a kit named {place}, and the channel keeps its own objects under {place}/. \
                 A rotation cannot carry that kit over"
            ));
        }
    }
    if !holds.is_empty() {
        notes.clear();
    }
    let state = Head::state(head.as_ref(), &way.named.source);
    Ok(Ready {
        least,
        seen: wanted.key.is_none().then_some((head, over)),
        holds,
        notes,
        left,
        state,
    })
}

// With the key the publisher's own copy of the head is lost. A host that has seen a later head than the channel shows can know a
// stop or a freeze that would end here.
fn behind(
    way: &Way,
    wanted: &Wanted<'_>,
    seen_by: &BTreeMap<String, u64>,
    scratch: &Path,
) -> Res<Option<String>> {
    let shown = [&way.new, &way.old].map(|channel| head::read(channel, scratch));
    let shown = shown.into_iter().flatten().flatten();
    let shown = shown.map(|(head, _)| head.serial).max().unwrap_or(0);
    let later = seen_by
        .iter()
        .filter(|(host, seen)| **seen > shown && !wanted.gone.contains(*host));
    let later: Vec<_> = later
        .map(|(host, seen)| format!("{host} has seen {seen}"))
        .collect();
    let what = match shown {
        0 => "it shows no head that a key of these signed".to_owned(),
        shown => format!("it shows the head {shown}"),
    };
    Ok((!later.is_empty()).then(|| {
        format!(
            "{what}, and {}. A stop or a freeze can be missing. Bring the later head back from an earlier version of \
             head.json, or name each of these hosts in --gone with the reason in --why. To go on without it takes the check by two roles",
            later.join(", ")
        )
    }))
}

// Why the host of REPORT would not follow the change of the key, and what cures that.
fn waits(report: &Value) -> Option<(String, Option<&'static str>)> {
    if head::age(report).is_none_or(|age| age >= QUIET) {
        let at = report["at"].as_str().unwrap_or_default();
        return Some((format!("no report since {at}"), Some("Bring it back")));
    }
    if !report["key"].is_string() {
        let why = "its store is an earlier build, which would take nothing behind the change";
        return Some((why.into(), Some("Ship kit-store there")));
    }
    let why = report["faults"]["key"][1].as_str()?;
    Some((format!("it cannot look for a new key: {why}"), None))
}

// The object goes first, so a channel that refuses it keeps everything as it was. A host that comes between it and
// the head waits for the head. The file goes last. Each step finds what an earlier call did.
fn change(
    way: &Way,
    wanted: &Wanted<'_>,
    vouch: Option<Envelope>,
    (least, checked): (u64, Option<(Option<Head>, When)>),
    scratch: &Path,
) -> Res<(Vec<String>, Vec<String>)> {
    let (mut said, mut faults) = (Vec::new(), Vec::new());
    head::takes_over(&way.new, wanted.new, &way.old.key, wanted.key)?;
    let (mut head, over) = match checked {
        Some(checked) => checked,
        None => {
            let (old, new) = ((&way.old, wanted.key), (&way.new, wanted.new));
            head::handed(old, new, wanted.stolen, least, scratch)?
        }
    };
    let mut kits = way.named.kits()?;
    kits.retain(|kit| !PLACES.contains(&kit.as_str()));
    if let Some(vouch) = vouch {
        let seen = look(&way.old, scratch)?;
        if !matches!(seen, Some((Ok(_), ..))) {
            let file = scratch.join("rotation.new");
            files::save(&file, &vouch)?;
            let when = match seen {
                None => When::Absent,
                Some((_, version, _)) => When::Still(version),
            };
            lay(&way.new, &file, &object(&way.old.key), when)?;
        }
        let (old, new) = (short(&way.old.key), short(&way.new.key));
        said.push(format!("it leads from the key {old} to {new}"));
    }
    let named = head.iter().flat_map(|head| head.kits.keys().cloned());
    let kits: BTreeSet<_> = kits.into_iter().chain(named).collect();
    let mut past = Vec::new();
    for kit in &kits {
        let row = head.as_ref().and_then(|head| head.kits.get(kit));
        // A release that no head names has nobody's word but the stolen key's.
        if wanted.stolen && head.is_some() && row.is_none() {
            said.push(format!(
                "{kit}: the head does not name it, so it stays under the old key. Remove its latest.json ahead of its \
                 next ship"
            ));
            continue;
        }
        // The holder of a stolen key can have signed the words on the way back too.
        if let Some(row) = row.filter(|_| !wanted.stolen) {
            let both = (&way.old, &way.new);
            match back::rekey(both, wanted.new, kit, row, scratch) {
                Ok(direct) => {
                    for sealed in &direct {
                        let what = format!(
                            "{kit}: the manifest of release {}",
                            sealed.release.generation
                        );
                        let done = vouched(way, wanted.new, kit, sealed, scratch);
                        faults.extend(done.err().map(|why| format!("{what}: {why}")));
                    }
                }
                Err(why) => faults.push(why),
            }
        }
        match again(way, wanted.new, kit, row, &mut said, &mut faults, scratch) {
            Ok(newest) => past.push((kit, newest)),
            Err(Miss::Release(why)) if wanted.key.is_none() && row.is_none() => {
                said.push(format!(
                    "{why}. The head does not name the kit, so it stays as it is"
                ));
            }
            Err(why) => faults.push(why.into()),
        }
    }
    if let Some(head) = &mut head {
        head::sign(&way.new, wanted.new, head, over, scratch)?;
        said.push(format!("head {} is signed with the new key", head.serial));
        if wanted.key.is_none() && head.kits.is_empty() {
            said.push(
                "it showed no head, so this one names no kit. Name each one with `sign`. Its newest release is in force then, also \
                 one that was stopped"
                    .into(),
            );
        }
        if let Some(frozen) = &head.frozen {
            said.push(format!("it stays {}", frozen.sentence()));
        }
    } else if wanted.key.is_none() && way.new.version(head::HEAD, scratch)? != When::Absent {
        faults.push("another call laid a head there meanwhile".into());
    }
    // A stolen key can have signed an earlier release too, so there each stays as it is.
    if !wanted.stolen {
        for (kit, newest) in past {
            let (line, left) = history(way, wanted.new, kit, newest, scratch);
            said.extend(line);
            faults.extend(left.filter(|_| wanted.key.is_none()));
        }
    }
    // The file goes last. Without the old key it alone tells the same call where to go on.
    if wanted.key.is_none() && !faults.is_empty() {
        faults.push(format!(
            "the change is not whole, and {} still names the old key. Run the same call again. Where the fault stays, put the new \
             public key {} into that file to go on without what the fault names",
            way.file.display(),
            way.new.key
        ));
        return Ok((said, faults));
    }
    if way.named.key != way.new.key {
        let mode = way.file.metadata().at(way.file.display())?.permissions();
        let text = serde_json::to_vec_pretty(&way.new).at("channel")?;
        files::write(&way.file, &text, mode.mode() & 0o777)?;
    }
    said.push(format!("{} names the new key", way.file.display()));
    Ok((said, faults))
}

// Signs each release of KIT ahead of NEWEST anew, with which a host that joins late compares its files. One that neither
// key signed stays as it is and is named. The second value is the first that another call can still sign.
fn history(
    way: &Way,
    key: &Path,
    kit: &str,
    newest: u64,
    scratch: &Path,
) -> (Option<String>, Option<String>) {
    let (mut signed, mut left, mut open) = (0, Vec::new(), None);
    // A call that was cut off can have left one behind the newest, and a `withdraw` can have marked it.
    let past = way.new.beyond(kit, newest, scratch).unwrap_or_else(|why| {
        open = Some(why.clone());
        left.push(why);
        Vec::new()
    });
    for n in (1..newest).chain(past) {
        let object = format!("releases/{n}");
        match sign(way, key, kit, &object, None, scratch) {
            Ok(parcel) => signed += u64::from(parcel.is_some()),
            Err(Miss::Release(why)) => left.push(why),
            Err(Miss::Road(why)) => {
                open.get_or_insert_with(|| why.clone());
                left.push(why);
            }
        }
    }
    let said = format!("{kit}: {signed} earlier releases are under the new key");
    let line = match left.first() {
        None if signed == 0 => None,
        None => Some(said),
        Some(why) => Some(format!("{said}, and {} not: {why}", left.len())),
    };
    (line, open)
}

fn lay(channel: &Channel, file: &Path, name: &str, when: When) -> Res<()> {
    match channel.put(file, name, when)? {
        true => Ok(()),
        false => Err(format!("another call changed {name} meanwhile")),
    }
}

// Signs anew each release of KIT that a host, or a later call of the publisher, still reads: those that its row in the
// head names, or the newest one where the head names none. The answer is the greatest of their numbers, and `history`
// signs the releases ahead of it.
fn again(
    way: &Way,
    key: &Path,
    kit: &str,
    row: Option<&head::Row>,
    said: &mut Vec<String>,
    faults: &mut Vec<String>,
    scratch: &Path,
) -> Result<u64, Miss> {
    let mut one = |object: &str, digest: Option<&str>| {
        let parcel = sign(way, key, kit, object, digest, scratch)?;
        if let Some(Parcel { release, from, .. }) = &parcel {
            let (n, digest) = (release.generation, &release.digest);
            said.push(format!("{kit} {object}: release {n}, {digest}, {from:?}"));
        }
        Ok::<_, Miss>(parcel)
    };
    let named = match row {
        Some(row) => row.names(),
        None => {
            let newest = one("latest", None)?.map(|parcel| parcel.release);
            let newest = newest.map(|release| (release.generation, Some(release.digest)));
            newest.into_iter().collect()
        }
    };
    let most = named.iter().map(|(n, _)| *n).max().unwrap_or(0);
    for (n, digest) in named {
        match one(&format!("releases/{n}"), digest.as_deref()) {
            // A later call can find it back, and with the lost key this is the call that signs it.
            Ok(None) if way.lost => faults.push(format!(
                "{kit}: the channel lacks releases/{n}.json. Bring it back, or copy the kit's latest.json there where that holds release {n}"
            )),
            Ok(_) => {}
            Err(why) => faults.push(why.into()),
        }
    }
    let direct = row.into_iter().flat_map(head::Row::manifests);
    for sealed in direct {
        let n = sealed.release.generation;
        let what = format!("{kit}: the manifest of release {n}");
        match vouched(way, key, kit, sealed, scratch) {
            Ok(()) => said.push(format!("{what} is under the new key")),
            Err(why) => faults.push(format!("{what}: {why}")),
        }
    }
    if let Some(stands) = row.and_then(|row| row.stands.as_ref()) {
        newest(way, kit, stands, scratch)?;
    }
    Ok(most)
}

/// Signs the manifest that the head names as SEALED with the new key, its text byte for byte. The sum in the head tells the publisher's own
/// text from each other one that the old key signed.
fn vouched(way: &Way, key: &Path, kit: &str, sealed: &head::Sealed, scratch: &Path) -> Res<()> {
    let name = direct::object(kit, sealed.release.generation);
    let read = |channel: &Channel| -> Res<Option<String>> {
        let Some((text, version)) = channel.text(&name, &name, scratch)? else {
            return Err("it is absent".into());
        };
        let (_, sum) = sha256(text?.as_bytes()).at(&name)?;
        Ok((sum == sealed.manifest).then_some(version))
    };
    if let Ok(Some(_)) = read(&way.new) {
        return Ok(());
    }
    let version = read(&way.old)?.ok_or("it is another one than the head names")?;
    let file = scratch.join(name.replace('/', "."));
    way.new.seal_again(key, &file)?;
    lay(&way.new, &file, &name, When::Still(version))
}

// The release that stands is the newest one for a build that reads no head.
fn newest(way: &Way, kit: &str, stands: &Named, scratch: &Path) -> Res<()> {
    let latest = format!("{kit}/latest.json");
    if let Ok(Some((seen, _))) = way.new.parcel(kit, "latest", scratch) {
        if seen.release.digest == stands.digest {
            return Ok(());
        }
    }
    way.new.numbered(kit, stands, scratch)?;
    let file = scratch.join(format!("{kit}.releases.{}.json", stands.generation));
    let when = way.new.version(&latest, scratch)?;
    lay(&way.new, &file, &latest, when)
}

/// Signs OBJECT of KIT with the new key where the old one signed it, its text byte for byte. DIGEST is the tree that it
/// has to hold. The error says whether a later call can do it.
fn sign(
    way: &Way,
    key: &Path,
    kit: &str,
    object: &str,
    digest: Option<&str>,
    scratch: &Path,
) -> Result<Option<Parcel>, Miss> {
    let (seen, by_old) = match way.new.told(kit, object, scratch) {
        Ok(seen) => (seen, false),
        Err(first) => match (way.old.told(kit, object, scratch), first) {
            (Ok(seen), _) => (seen, true),
            // The new key can have signed it, since nobody has read it as that.
            (Err(Miss::Release(_)), Miss::Road(first)) => return Err(Miss::Road(first)),
            (Err(why), _) => return Err(why),
        },
    };
    let Some((parcel, version)) = seen else {
        return Ok(None);
    };
    if digest.is_some_and(|digest| digest != parcel.release.digest) {
        return Err(Miss::Road(format!(
            "{kit}: {object} holds another tree than the publisher's head names, so it is not signed"
        )));
    }
    if by_old {
        let file = scratch.join(format!("{kit}.{}.json", object.replace('/', ".")));
        way.new.seal_again(key, &file)?;
        let name = format!("{kit}/{object}.json");
        lay(&way.new, &file, &name, When::Still(version))?;
    }
    Ok(Some(parcel))
}
