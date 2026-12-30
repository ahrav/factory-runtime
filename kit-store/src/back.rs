//! The way back from a release that stands. `advance` notes in the channel what stood ahead of each release, and `way-back` notes it for
//! one that an earlier build of the publisher let stand. A `stop` leads the hosts there by that word. This module also settles what the
//! number of a `stop` means over several channels, and names each campaign that keeps a stopped release.

use crate::channel::{turn, Channel, Miss, Parcel, When};
use crate::direct;
use crate::files::Res;
use crate::head::{self, Back, Head, Named, Row, Sealed, Seen, STOOD};
use crate::late;
use crate::lay;
use crate::owed::Join;
use crate::pass::QUIET;
use crate::text::parse_rfc3339;
use crate::waits::{self, Kind};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::SystemTime;

/// How many earlier stops the word on a release keeps. Each one has a reason of at most 500 bytes, so they fit into a signed text.
const KEEPS: usize = 32;

/// The stop of a release, with the digest of its tree.
#[derive(Clone, Deserialize, Serialize)]
struct Ended {
    #[serde(flatten)]
    stop: Back,
    /// None: its record does not read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    digest: Option<String>,
}

impl Ended {
    /// STOP as the head has it, which names no tree.
    fn by(channel: &Channel, kit: &str, stop: &Back, scratch: &Path) -> Res<Ended> {
        let digest = match channel.tree_of(kit, stop.of, scratch) {
            Err(Miss::Road(why)) => return Err(why),
            digest => digest.ok().flatten(),
        };
        Ok(Ended {
            stop: stop.clone(),
            digest,
        })
    }

    /// Whether it says something of the release NAMED. What was shipped again behind a stop and then stood is sound.
    fn covers(&self, named: &Named) -> bool {
        self.digest.as_ref() == Some(&named.digest) && self.stop.of >= named.generation
    }
}

/// The stops of ROW since its release stands. The head keeps the last ones, and the record of each way back names the others without their reason.
pub fn stops_of(channel: &Channel, kit: &str, row: &Row, scratch: &Path) -> Res<Vec<Back>> {
    let mut all: Vec<_> = row.halts().cloned().collect();
    if !row.is_full() {
        return Ok(all);
    }
    for n in channel.beyond(kit, row.stands_at(), scratch)? {
        let parcel = match channel.told(kit, &format!("releases/{n}"), scratch) {
            Err(Miss::Road(why)) => return Err(why),
            parcel => parcel.ok().flatten(),
        };
        let Some((parcel, _)) = parcel else { continue };
        let of = again(&parcel.from).map(|(_, of)| of);
        if let Some(of) = of.filter(|of| all.iter().all(|stop| stop.of != *of)) {
            all.push(Back {
                generation: n,
                of,
                at: parcel.release.ready_at,
                why: "its reason is in the log of the publisher, since the head names the last stops alone".into(),
                beside: None,
            });
        }
    }
    Ok(all)
}

/// The stops that the words on the releases of STOPS keep. The head forgets each stop once a later release stands.
fn kept<'a>(
    channel: &Channel,
    kit: &str,
    stops: impl Iterator<Item = &'a Back>,
    scratch: &Path,
) -> Res<Vec<Ended>> {
    let mut all = Vec::new();
    for stop in stops.filter(|stop| stop.stood()) {
        let word = word(channel, kit, stop.of, scratch)?.0;
        all.extend(word.into_iter().flat_map(|word| word.stopped));
    }
    Ok(all)
}

/// What stood ahead of RELEASE.
#[derive(Deserialize, Serialize)]
struct Ahead {
    source: String,
    kit: String,
    release: u64,
    ahead: Named,
    /// The SHA-256 of the manifest of `ahead`, where that was a direct release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    manifest: Option<String>,
    /// The reason of the hand that wrote this word. `advance` gives none, and no hand replaces its word.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    why: Option<String>,
    /// The earlier releases that were stopped. The head forgets them when RELEASE stands. A campaign can still have one then, and no way
    /// back leads to the tree of one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    stopped: Vec<Ended>,
}

fn object(kit: &str, release: u64) -> String {
    format!("{kit}/stood/{release}.json")
}

/// The word on RELEASE, and how a write replaces what lies there. Text by another key, or on another release, is no word.
fn word(channel: &Channel, kit: &str, release: u64, scratch: &Path) -> Res<(Option<Ahead>, When)> {
    let name = object(kit, release);
    // The keeper of the channel repairs the object, so a road that says no names it.
    let named = |why: String| match why.contains(&name) {
        true => why,
        false => format!("{}/{name}: {why}", channel.source),
    };
    let read = channel
        .seen::<Ahead>(&name, &name, scratch)
        .map_err(named)?;
    let Some((ahead, version)) = read else {
        return Ok((None, When::Absent));
    };
    let own = |ahead: &Ahead| {
        let named = (&*ahead.source, &*ahead.kit, ahead.release);
        named == (&*channel.source, kit, release) && ahead.ahead.generation < release
    };
    Ok((ahead.ok().filter(own), When::Still(version)))
}

fn lay(channel: &Channel, key: &Path, ahead: &Ahead, over: When, scratch: &Path) -> Res<()> {
    let name = object(&ahead.kit, ahead.release);
    let file = scratch.join("ahead");
    channel.seal(key, ahead, &file)?;
    match channel.put(&file, &name, over)? {
        true => Ok(()),
        false => Err(format!(
            "another call changed {name} meanwhile. Run this one again"
        )),
    }
}

/// Notes for RELEASE, which stands from now on, what stood ahead of it by ROW. STOPS are those that the head forgets with that.
pub fn note(
    channel: &Channel,
    key: &Path,
    kit: &str,
    (release, row): (u64, &Row),
    stops: &[Back],
    scratch: &Path,
) -> Res<()> {
    let Some(last) = &row.stands else {
        return Ok(());
    };
    let own = stops
        .iter()
        .map(|stop| Ended::by(channel, kit, stop, scratch));
    let mut stopped = own.collect::<Res<Vec<_>>>()?;
    // What an earlier one of them had kept went with it.
    stopped.extend(kept(channel, kit, stops.iter(), scratch)?);
    let before = word(channel, kit, last.generation, scratch)?.0;
    stopped.extend(before.into_iter().flat_map(|word| word.stopped));
    stopped.sort_by_key(|ended| std::cmp::Reverse(ended.stop.of));
    stopped.dedup_by_key(|ended| ended.stop.of);
    stopped.truncate(KEEPS);
    let ahead = Ahead {
        source: channel.source.clone(),
        kit: kit.to_owned(),
        release,
        ahead: last.clone(),
        manifest: row.active().map(|sealed| sealed.manifest.clone()),
        why: None,
        stopped,
    };
    // A call that was cut off ahead of the head left one here.
    let over = channel.version(&object(kit, release), scratch)?;
    lay(channel, key, &ahead, over, scratch)
}

/// Where a `stop` leads.
pub struct Way {
    /// None: nothing that the channel knows of is a way back.
    pub to: Option<Named>,
    /// The SHA-256 of its manifest, where it was a direct release.
    pub manifest: Option<String>,
    /// What the call says of each earlier release that it passes over, and at the end why there is no way.
    pub said: Vec<String>,
    /// The release on that road whose word a hand can write: none is there, or a hand wrote it.
    gap: Option<u64>,
}

/// The way back from STANDS, which stands by ROW. It passes over each tree that a stop ended under any number, the tree of STANDS itself, and
/// one that the channel has no more.
pub fn ahead_of(
    channel: &Channel,
    kit: &str,
    (row, stands): (&Row, &Named),
    scratch: &Path,
) -> Res<Way> {
    let of = stands.generation;
    let stops = stops_of(channel, kit, row, scratch)?;
    let own = stops
        .iter()
        .map(|stop| Ended::by(channel, kit, stop, scratch));
    let mut ended = own.collect::<Res<Vec<_>>>()?;
    ended.extend(kept(channel, kit, stops.iter(), scratch)?);
    let mut said = Vec::new();
    let mut last = of;
    // The first release with `word.why.is_some()` takes precedence over the final `last` when reporting `gap`.
    let mut by_hand = None;
    loop {
        let Some(word) = word(channel, kit, last, scratch)?.0 else {
            said.push(format!(
                "Release {last} stood here, and the channel has no word by this key on what stood ahead of it"
            ));
            said.push(
                "`way-back` writes that word, and then this call leads each host back".into(),
            );
            return Ok(Way {
                to: None,
                manifest: None,
                said,
                gap: by_hand.or(Some(last)),
            });
        };
        let gap = word.why.is_some().then_some(last);
        by_hand = by_hand.or(gap);
        ended.extend(word.stopped);
        let (ahead, manifest) = (word.ahead, word.manifest);
        last = ahead.generation;
        if ahead.digest == stands.digest {
            said.push(format!(
                "Release {last} is passed over, since it has the tree of release {of}"
            ));
            continue;
        }
        if let Some(Ended { stop, .. }) = ended.iter().find(|ended| ended.covers(&ahead)) {
            let tree = match stop.of == last {
                true => String::new(),
                false => format!(", since it has the tree of release {}", stop.of),
            };
            said.push(format!(
                "Release {last} is passed over{tree}. {}",
                stop.sentence()
            ));
            continue;
        }
        let parcel = channel.numbered(kit, &ahead, scratch)?;
        if !has_tree(channel, kit, &parcel, scratch)? {
            said.push(format!(
                "Release {last} is passed over, since the channel has its tree no more"
            ));
            continue;
        }
        // It did harm behind its last stage once, and stood again since. Whoever reads this knows whether that harm can show again.
        let own = self::word(channel, kit, last, scratch)?.0;
        ended.extend(own.into_iter().flat_map(|word| word.stopped));
        let once = ended
            .iter()
            .find(|ended| ended.stop.stood() && ended.digest.as_ref() == Some(&ahead.digest));
        said.extend(once.map(|Ended { stop, .. }| {
            format!("Release {last} has the tree of release {}, was shipped behind the stop of that and stood. {}", stop.of, stop.sentence())
        }));
        let unread = ended.iter().filter(|ended| ended.digest.is_none());
        said.extend(unread.map(|Ended { stop, .. }| {
            format!(
                "Whether release {last} has the tree of release {} is not known, whose record does not read. {}",
                stop.of,
                stop.sentence()
            )
        }));
        return Ok(Way {
            to: Some(ahead),
            manifest,
            said,
            gap,
        });
    }
}

/// Why a `stop` of a release that comes to stand on ROW would lead past what stands there now. None: it would lead there.
pub fn bars(
    channel: &Channel,
    kit: &str,
    row: &Row,
    digest: &str,
    scratch: &Path,
) -> Res<Option<String>> {
    let Some(stands) = &row.stands else {
        return Ok(Some("nothing stands".into()));
    };
    if stands.digest == digest {
        return Ok(Some(format!(
            "it has the tree of release {}, which stands",
            stands.generation
        )));
    }
    let stops = stops_of(channel, kit, row, scratch)?;
    let own = stops
        .iter()
        .map(|stop| Ended::by(channel, kit, stop, scratch));
    let mut ended = own.collect::<Res<Vec<_>>>()?;
    ended.extend(kept(channel, kit, stops.iter(), scratch)?);
    let word = word(channel, kit, stands.generation, scratch)?.0;
    ended.extend(word.into_iter().flat_map(|word| word.stopped));
    if let Some(Ended { stop, .. }) = ended.iter().find(|ended| ended.covers(stands)) {
        let n = stands.generation;
        let way = ahead_of(channel, kit, (row, stands), scratch)?;
        let opens = match &way.to {
            Some(to) => format!(
                "What opens the way is a `stop` with the number {n}. It leads to release {}, and a `ship --direct` goes through behind it",
                to.generation
            ),
            None => format!(
                "What opens the way is a `stop` with the number {n}, once that leads to an earlier release: {}",
                way.said.join(". ")
            ),
        };
        return Ok(Some(format!(
            "a `stop` would lead past release {n}, which stands, since release {} has its tree. {}. {opens}",
            stop.of,
            stop.sentence()
        )));
    }
    let parcel = channel.numbered(kit, stands, scratch)?;
    Ok((!has_tree(channel, kit, &parcel, scratch)?).then(|| {
        format!(
            "the channel has no tree of release {} any more, which stands, so nothing leads back from this one",
            stands.generation
        )
    }))
}

pub fn has_tree(channel: &Channel, kit: &str, parcel: &Parcel, scratch: &Path) -> Res<bool> {
    let archive = format!("{kit}/archives/{}.tar.zst", parcel.archive);
    Ok(parcel.withdrawn.is_none() && channel.version(&archive, scratch)? != When::Absent)
}

/// Signs each word that leads back from what stands by ROW, or stood until a stop, with the new KEY, where the old key of the channel OLD signed
/// it. Each step stays there for a later `stop`, with the stops that it keeps. A call that was cut off goes on behind the words which it has signed.
/// The answer has each release on the way that was a direct one, whose manifest needs the same.
pub fn rekey(
    (old, new): (&Channel, &Channel),
    key: &Path,
    kit: &str,
    row: &Row,
    scratch: &Path,
) -> Res<Vec<Sealed>> {
    let (mut done, mut direct) = (BTreeSet::new(), Vec::new());
    let ended = row.halts().filter(|stop| stop.stood()).map(|stop| stop.of);
    for mut release in ended.chain([row.stands_at()]) {
        while done.insert(release) {
            let ahead = match word(new, kit, release, scratch)? {
                (Some(word), _) => word,
                (None, _) => {
                    let (Some(word), over) = word(old, kit, release, scratch)? else {
                        break;
                    };
                    lay(new, key, &word, over, scratch)?;
                    word
                }
            };
            release = ahead.ahead.generation;
            let own = ahead.manifest.map(|manifest| (ahead.ahead, manifest));
            direct.extend(own.map(|(release, manifest)| Sealed { release, manifest }));
        }
    }
    Ok(direct)
}

/// What a number is in one channel.
#[derive(Clone)]
struct Place {
    /// It stands, or stood until a `stop` with its number. Otherwise it is on trial or was.
    stands: bool,
    /// It waits for its `activate`, or waited until a `stop`. That is no trial.
    waits: bool,
    digest: Option<String>,
    /// The stop that ended it.
    ended: Option<SystemTime>,
}

fn place(channel: &Channel, kit: &str, row: &Row, release: u64, scratch: &Path) -> Option<Place> {
    let live = |stands: bool, named: &Named| Place {
        stands,
        waits: false,
        digest: Some(named.digest.clone()),
        ended: None,
    };
    if let Some(staged) = row.trial(release) {
        return Some(live(false, &staged.release));
    }
    if let Some(sealed) = row.sealed().filter(|s| s.release.generation == release) {
        return Some(Place {
            waits: true,
            ..live(false, &sealed.release)
        });
    }
    if let Some(stands) = row.stands.as_ref().filter(|s| s.generation == release) {
        return Some(live(true, stands));
    }
    if !row.stops_at(release) || row.leads_by(release) {
        return None;
    }
    let stop = row.halts().find(|stop| stop.of == release);
    // The head names a stopped release by its number alone.
    let digest = channel.tree_of(kit, release, scratch).ok().flatten();
    let digest = digest.filter(|_| stop.is_some());
    let at = stop.map(|stop| &*stop.at).or(row.stopped_at(release));
    let stood = stop.is_some_and(Back::stood);
    // A trial has no manifest. So a call that was cut off behind this channel ends the active release of another one the next time.
    let direct = || channel.version(&direct::object(kit, release), scratch);
    Some(Place {
        stands: stood,
        waits: !stood && direct().is_ok_and(|at| at != When::Absent),
        digest,
        ended: Some(at.and_then(parse_rfc3339).unwrap_or(SystemTime::UNIX_EPOCH)),
    })
}

/// The place of RELEASE behind a stop that the head has forgotten, since a later release stands. The word on the way back from that one keeps it. A trial is absent
/// here, since the number can be that of a release that stands elsewhere by now.
fn forgotten(
    channel: &Channel,
    kit: &str,
    row: &Row,
    release: u64,
    scratch: &Path,
) -> Option<Place> {
    look(channel, kit, row, release, scratch).past
}

/// What CHANNEL says of RELEASE of KIT, in one look. Each answer of a call goes by it, so a read that is lost counts as lost in all of them.
struct Look<'a> {
    channel: &'a Channel,
    place: Option<Place>,
    /// Its place by the words on later releases, which keep the stops that the head has let go.
    past: Option<Place>,
    /// Why it is open whether the channel had one of the trees that go on elsewhere under this number. None: the words say that no `stop` ended it.
    open: Option<Open>,
}

/// What leaves a number open where the channel has no place with a tree for it.
enum Open {
    /// A word or the record does not read.
    Lost(String),
    /// The record names this tree, or there is none. The text says what no word says of it.
    Tree(Option<String>, String),
}

fn look<'a>(channel: &'a Channel, kit: &str, row: &Row, release: u64, scratch: &Path) -> Look<'a> {
    let place = place(channel, kit, row, release, scratch);
    let stands = row.stands_at();
    let own = word(channel, kit, stands, scratch).map(|(word, _)| word);
    let later = kept(channel, kit, row.halts(), scratch);
    let mut lost = own.as_ref().err().or(later.as_ref().err()).cloned();
    let none = matches!(own, Ok(None));
    let stops = joined(own.ok().flatten(), later.unwrap_or_default(), row);
    let stop = stops.get(&release);
    let tree = channel.tree_of(kit, release, scratch);
    // Only a direct release has a manifest. A read of it that is lost leaves open whether the number was one.
    let direct = stop.filter(|stop| !stop.stood());
    let direct = direct.map(|_| channel.version(&direct::object(kit, release), scratch));
    let waits = match direct.transpose() {
        Ok(at) => at.is_some_and(|at| at != When::Absent),
        Err(why) => {
            lost.get_or_insert(why);
            false
        }
    };
    let past = stop.and_then(|stop| {
        let stands = stop.stood();
        let digest = tree.as_ref().ok()?.clone()?;
        (waits || stands).then(|| Place {
            stands,
            waits,
            digest: Some(digest),
            ended: Some(parse_rfc3339(&stop.at).unwrap_or(SystemTime::UNIX_EPOCH)),
        })
    });
    let what = match (&place, stop) {
        (Some(place), _) if place.digest.is_some() => None,
        (Some(_), _) => Some("it had another tree there".to_owned()),
        // A word that was not given can keep a stop of the number.
        (None, _) if lost.is_some() => Some(String::new()),
        // The channel never had the number.
        (None, _) if stands < release => None,
        (None, _) if none => Some(format!(
            "it had another tree there, and no word says what was stopped ahead of release {stands}"
        )),
        // `past` says the rest, and a trial that a word keeps says nothing on other channels.
        (None, Some(_)) => Some(String::new()),
        (None, None) => None,
    };
    let open = what.and_then(|what| match (lost, tree) {
        (Some(why), _) if place.is_none() => Some(Open::Lost(why)),
        (_, Err(why)) => Some(Open::Lost(why.into())),
        (_, Ok(None)) => Some(Open::Tree(
            None,
            "it has no record of that one any more".into(),
        )),
        (_, Ok(tree)) => (!what.is_empty()).then_some(Open::Tree(tree, what)),
    });
    Look {
        channel,
        place,
        past,
        open,
    }
}

impl Look<'_> {
    /// Why nothing says that the channel had one of TREES under the number.
    fn another(&self, trees: &BTreeSet<&str>) -> Option<&str> {
        match self.open.as_ref()? {
            Open::Lost(why) | Open::Tree(None, why) => Some(why),
            Open::Tree(Some(tree), why) => (!trees.contains(&**tree)).then_some(why),
        }
    }
}

/// What the number of a `stop` means in all channels of the call. Each channel counts by itself, so the others find the release by its tree.
/// A number is that of a trial wherever one channel has or had a trial under it, so no such call ends a release that stands.
pub struct Meant {
    release: u64,
    stands: bool,
    tree: Option<String>,
    /// When a `stop` ended it, where it goes on in no channel. What was shipped since is another shipment, also of the same tree.
    ended: Option<SystemTime>,
    /// When the first `stop` ended it in some channel, whether it goes on in another one or not.
    first: Option<SystemTime>,
}

/// HEADS has the publisher's word on each of CHANNELS, or why there is none.
pub fn meant(
    channels: &[Channel],
    heads: &[Res<Head>],
    (kit, release): (&str, u64),
    scratch: &Path,
) -> Res<Meant> {
    let all = channels.iter().zip(heads).filter_map(|(channel, head)| {
        let row = head.as_ref().ok()?.kits.get(kit)?;
        Some(look(channel, kit, row, release, scratch))
    });
    let all: Vec<_> = all.collect();
    let rows = all.iter().filter_map(|look| {
        // The head names a release that it forgot by its number alone, once a later one was stopped too.
        let place = look.place.as_ref()?;
        (place.digest.is_some() || look.past.is_none()).then(|| place.clone())
    });
    let mut rows: Vec<_> = rows.collect();
    let live = all.iter().filter_map(|look| {
        let goes_on = look.place.as_ref().filter(|place| place.ended.is_none())?;
        Some((look.channel, goes_on.digest.as_deref()?))
    });
    let live: Vec<_> = live.collect();
    let trees: BTreeSet<_> = live.iter().map(|(_, tree)| *tree).collect();
    let mut open = all
        .iter()
        .filter_map(|look| Some((look.channel, look.another(&trees)?)));
    if let (Some((on, _)), Some((channel, why))) = (live.first(), open.next()) {
        let file = on
            .file
            .as_ref()
            .map_or_else(String::new, |file| format!(", {},", file.display()));
        return Err(format!(
            "{kit}: release {release} goes on in {}, and nothing says that {} had the same one under this number: {why}. So nothing is ended. Stop it in one channel at a time: \
             `stop` with the file of the channel alone where it goes on{file} ends it there",
            on.source, channel.source
        ));
    }
    // A stop that a head has forgotten says when its tree ended, and names that tree where no head has the number any more.
    let more = all.iter().filter_map(|look| {
        let knows = look
            .place
            .as_ref()
            .is_some_and(|place| place.digest.is_some());
        look.past.clone().filter(|_| !knows)
    });
    let more: Vec<_> = more.collect();
    let of =
        |rows: &[Place]| -> BTreeSet<_> { rows.iter().map(|place| place.digest.clone()).collect() };
    let trees = match rows.is_empty() {
        true => of(&more),
        false => of(&rows),
    };
    if trees.len() == 1 {
        if more.iter().any(|place| !trees.contains(&place.digest)) {
            return Err(format!("{kit}: release {release} was stopped in one channel, and another tree has that number in the other one, so nothing is ended. Stop it in one channel at a time"));
        }
        rows.extend(more);
    }
    let stands = rows.iter().any(|place| place.stands)
        && rows.iter().all(|place| place.stands || place.waits);
    let silent = channels.iter().zip(heads);
    let mut silent = silent.filter_map(|(channel, head)| Some((channel, head.as_ref().err()?)));
    if let (true, Some((channel, why))) = (stands, silent.next()) {
        return Err(format!(
            "{}: {why}. {kit} release {release} can be on trial there, so this call ends nothing that stands. Name the file of the \
             channel alone where it stands",
            channel.source
        ));
    }
    let mine: Vec<_> = rows
        .iter()
        .filter(|place| place.stands == stands || place.waits)
        .collect();
    let trees: BTreeSet<_> = mine
        .iter()
        .filter_map(|place| place.digest.clone())
        .collect();
    let live = mine.iter().any(|place| place.ended.is_none());
    // The head names a release that stood under this number until a `stop`, and the caller can mean that one.
    let stood = rows
        .iter()
        .filter(|place| place.stands && place.ended.is_some());
    let mut stood = stood.filter_map(|place| place.digest.as_ref());
    if trees.len() > 1 || (live && stood.any(|tree| !trees.contains(tree))) {
        // One of them can be stopped already, and the caller can mean that one or the other.
        let heads = channels.iter().zip(heads);
        let ended = heads.filter_map(|(channel, head)| {
            let stop = head.as_ref().ok()?.kits.get(kit)?.sentence(release)?;
            Some(format!(". In {}: {stop}", channel.source))
        });
        return Err(format!(
            "{kit}: each channel has another release under this number, so nothing is ended. Stop it in one channel at a time{}",
            ended.collect::<String>()
        ));
    }
    let first = mine.iter().filter_map(|place| place.ended).min();
    // One that goes on under this number and came behind an earlier stop of the tree is what the call means, with each other shipment that lives.
    let mut anew = false;
    for look in all.iter().filter(|_| first.is_some()) {
        if look
            .place
            .as_ref()
            .is_none_or(|place| place.ended.is_some())
        {
            continue;
        }
        let source = &look.channel.source;
        let own = look.channel.record(kit, release, scratch).map_err(|why| {
            format!(
                "{kit}: the record of release {release} in {source} does not read: {}. So nothing says whether it went out behind the `stop` in the other channel, and nothing is ended. \
                 Run this call again, or `stop` it with the file of {source} alone",
                String::from(why)
            )
        })?;
        let at = own.and_then(|own| parse_rfc3339(&own.ready_at));
        anew |= at.is_some_and(|at| first.is_some_and(|first| at > first));
    }
    let first = first.filter(|_| !anew);
    Ok(Meant {
        release,
        stands,
        tree: trees.into_iter().next(),
        first,
        ended: mine
            .iter()
            .filter_map(|place| place.ended)
            .max()
            .filter(|_| !live),
    })
}

impl Meant {
    /// The time that the `stop` of release OF in CHANNEL gets, which is that of the first call. None: now, also where OF was shipped behind that call.
    pub fn first(
        &self,
        channel: &Channel,
        kit: &str,
        of: u64,
        scratch: &Path,
    ) -> Option<SystemTime> {
        let first = self.first?;
        let own = channel.record(kit, of, scratch).ok()??;
        (parse_rfc3339(&own.ready_at)? <= first).then_some(first)
    }

    fn is(&self, channel: &Channel, kit: &str, named: &Named, scratch: &Path) -> Res<bool> {
        if Some(&named.digest) != self.tree.as_ref() {
            return Ok(false);
        }
        let Some(ended) = self.ended.or(self.first) else {
            return Ok(true);
        };
        let parcel = channel.numbered(kit, named, scratch)?;
        let shipped = parse_rfc3339(&parcel.release.ready_at);
        Ok(shipped.is_none_or(|shipped| shipped <= ended))
    }

    /// The release of ROW that the number means in CHANNEL.
    pub fn of(&self, channel: &Channel, kit: &str, row: &Row, scratch: &Path) -> Res<Option<u64>> {
        let given: Vec<_> = match self.stands {
            true => (row.stands.iter())
                .chain(row.sealed().map(|sealed| &sealed.release))
                .collect(),
            false => (row.trials().map(|staged| &staged.release))
                .chain(row.sealed().map(|sealed| &sealed.release))
                .collect(),
        };
        for named in given {
            if self.is(channel, kit, named, scratch)? {
                return Ok(Some(named.generation));
            }
        }
        Ok(None)
    }

    /// The release of ROW that has the tree and goes on as another shipment, with the way to end it.
    pub fn again(&self, channel: &Channel, kit: &str, row: &Row, scratch: &Path) -> Option<String> {
        let trials = row.trials().map(|staged| &staged.release);
        let waits = row.sealed().map(|sealed| &sealed.release);
        let mut live = trials.chain(waits).chain(&row.stands);
        let other = live.find(|named| {
            let same = Some(&named.digest) == self.tree.as_ref();
            same && !self.is(channel, kit, named, scratch).unwrap_or(true)
        })?;
        Some(format!(
            "release {} has the tree of release {} and came behind that one, so it is another shipment and goes on. `stop` with its own number ends it",
            other.generation, self.release
        ))
    }

    /// The release of ROW that the caller can have meant too and that goes on, with the way to end it.
    pub fn left(&self, channel: &Channel, kit: &str, row: &Row, scratch: &Path) -> Option<String> {
        let same = |named: &Named| self.is(channel, kit, named, scratch).unwrap_or(true);
        let n = self.release;
        if self.stands {
            let mut trials = row.trials().map(|staged| &staged.release);
            let trial = trials.find(|named| same(named))?.generation;
            return Some(format!(
                "release {trial} is on trial here with the tree of release {n}, which stood in another channel, so it goes on. `stop` with its own \
                 number ends it"
            ));
        }
        let stands = row.stands.as_ref()?;
        let m = stands.generation;
        let what = match m == n {
            true => format!("and the number {n} is that of a trial in another channel"),
            false if same(stands) => {
                format!("with the tree of release {n}, which was on trial in another channel")
            }
            false => return None,
        };
        // An earlier call can have ended the trial of that tree here.
        let ended = row.halts().any(|stop| {
            let own = channel.tree_of(kit, stop.of, scratch).ok().flatten();
            own.is_some() && own == self.tree
        });
        (!ended).then(|| {
            format!("release {m} stands here, {what}, so it goes on. `stop` with the file of this channel alone and the number {m} ends it")
        })
    }
}

/// A release that stands or waits for its `activate` in one channel, although a `stop` ended its tree in another one, where it was no trial.
pub struct Half {
    /// The channel where it stands.
    pub at: usize,
    pub kit: String,
    pub release: u64,
    /// The stop in the other channel, as a sentence and as the reason alone.
    pub stopped: String,
    pub why: String,
    pub meant: Meant,
    /// None: a `stop` leads to an earlier release here. Otherwise why it leads to none.
    pub bars: Option<String>,
}

/// Each release of CHANNELS that a `stop` reached in one of them alone. A tree that was shipped behind that stop is another shipment.
pub fn half(
    channels: &[Channel],
    all: &[Res<Seen>],
    key: Option<&Path>,
    scratch: &Path,
) -> (Vec<Half>, Vec<String>) {
    let rows = |n: usize| {
        let head = all[n].as_ref().ok().and_then(|seen| seen.head.as_ref());
        head.into_iter().flat_map(|head| &head.kits)
    };
    let (mut found, mut faults) = (Vec::<Half>::new(), Vec::new());
    for (n, first) in channels.iter().enumerate() {
        for (kit, row) in rows(n) {
            let direct =
                |at: usize| rows(at).any(|(name, row)| name == kit && row.direct.is_some());
            let direct = (0..channels.len()).any(direct);
            // A head forgets a stop once a later release stands, and the word on the way back keeps it.
            let kept = if direct {
                past(first, kit, row, scratch)
            } else {
                BTreeMap::new()
            };
            let stops = row
                .halts()
                .chain(kept.values())
                .filter(|stop| direct || stop.stood());
            for stop in stops {
                // The head names a release that it forgot by its number alone, once a later one was stopped too.
                let place = place(first, kit, row, stop.of, scratch)
                    .filter(|place| place.digest.is_some())
                    .or_else(|| forgotten(first, kit, row, stop.of, scratch));
                // A trial that was stopped here says nothing on a release that stands elsewhere.
                let place = place.filter(|place| place.stands || place.waits);
                let Some((tree, ended)) =
                    place.and_then(|place| Some((place.digest?, place.ended)))
                else {
                    continue;
                };
                let meant = |tree: &str| Meant {
                    release: stop.of,
                    stands: true,
                    tree: Some(tree.to_owned()),
                    ended,
                    first: ended,
                };
                for (at, channel) in channels.iter().enumerate().filter(|(at, _)| *at != n) {
                    let row = rows(at).find(|(name, _)| *name == kit).map(|(_, row)| row);
                    let Some((row, stands)) = row.and_then(|row| Some((row, row.stands.as_ref()?)))
                    else {
                        continue;
                    };
                    let known = found.iter().any(|half| (half.at, &half.kit) == (at, kit));
                    let look = || -> Res<Option<Half>> {
                        let meant = meant(&tree);
                        let Some(release) =
                            meant.of(channel, kit, row, scratch)?.filter(|_| !known)
                        else {
                            return Ok(None);
                        };
                        // One that waits for its `activate` leads nobody back, so nothing bars its end.
                        let bars = if release == stands.generation {
                            let way = ahead_of(channel, kit, (row, stands), scratch)?;
                            match &way.to {
                                None => Some(way.said.join(". ")),
                                Some(to) => {
                                    let own = (&mut row.clone(), stands.generation);
                                    direct::ends((channel, key), kit, own, to, scratch).err()
                                }
                            }
                        } else {
                            None
                        };
                        Ok(Some(Half {
                            at,
                            kit: kit.clone(),
                            release,
                            stopped: format!("{}: {}", first.source, stop.sentence()),
                            why: stop.why.trim_start_matches(STOOD).to_owned(),
                            meant,
                            bars,
                        }))
                    };
                    match look() {
                        Ok(half) => found.extend(half),
                        Err(why) => faults.push(format!("{}: {kit}: {why}", channel.source)),
                    }
                }
            }
        }
    }
    (found, faults)
}

impl Half {
    /// What a reader of the channel has to know until it has ended.
    pub fn line(&self) -> String {
        let Half { kit, release, .. } = self;
        let end = match &self.bars {
            None => "The next `advance` ends it here too".to_owned(),
            Some(why) => format!(
                "{why}. So `advance` leaves it. `stop` with the file of this channel alone and the number {release} keeps it from each new host"
            ),
        };
        format!(
            "{kit} release {release} stands here, and a `stop` ended its tree in {}. {end}",
            self.stopped
        )
    }
}

/// A campaign that has a stopped release of KIT.
#[derive(Serialize)]
pub struct Stays {
    host: String,
    campaign: String,
    kit: String,
    release: u64,
    /// The stop, as a sentence.
    stopped: String,
    /// None: the host has not reported since the stop.
    why: Option<String>,
    /// Who ends it.
    kind: Kind,
    /// When the stop called the campaign back.
    since: String,
}

/// `kind` identifies who can resolve the condition keeping `join`'s campaign on its stopped release. `stands` names the rollback target's release
/// generation.
fn kind(join: &Join, kit: &str, stands: u64) -> Kind {
    let refusal = join.directory.map(|row| &row["refusal"]);
    let refusal = refusal.filter(|refusal| refusal["why"].is_string());
    let own = match refusal {
        Some(refusal) if refusal["both"] == true || refusal["waits"] != true => Kind::Hand,
        Some(refusal) => waits::of_lay(refusal["why"].as_str().unwrap_or_default()),
        None if join.earliest().is_some_and(|least| stands < least) => Kind::Publisher,
        None => match waits::of_lay(join.line.unwrap_or_default()) {
            Kind::Unknown => waits::of(join.line.unwrap_or_default()),
            kind => kind,
        },
    };
    late::holds(join.report, kit).map_or(own, |fault| fault.max(own))
}

/// Each campaign of REPORT with a join of KIT, whether it has a release or not.
pub fn campaigns<'a>(report: &'a Value, kit: &str) -> BTreeSet<&'a str> {
    let rows = |name: &str| report[name].as_array().into_iter().flatten();
    let own = rows("campaigns").map(|row| &row["subscription"]);
    let own = own.chain(rows("directories")).chain(rows("components"));
    let own = own.filter(|row| row["kit"] == kit);
    own.filter_map(|row| row["campaign"].as_str()).collect()
}

/// Each campaign of REPORT with KIT, and the release that it has.
pub fn joins<'a>(report: &'a Value, kit: &str) -> Vec<(String, u64, Join<'a>)> {
    let all = campaigns(report, kit).into_iter().filter_map(|campaign| {
        let join = Join::of(report, campaign, kit);
        let (release, _) = join.holds()?;
        Some((campaign.to_owned(), release, join))
    });
    all.collect()
}

/// The words of CAMPAIGN that hold each lay by REPORT.
pub fn words_of(report: &Value, campaign: &str) -> Vec<String> {
    let words = report["words"].as_array().into_iter().flatten();
    let words = words.filter(|word| word["campaign"] == *campaign && word["holds"] == true);
    let said = words.map(|word| {
        format!(
            "the campaign's own word holds each lay: {}",
            word["file"].as_str().unwrap_or("a file")
        )
    });
    said.collect()
}

pub fn silent(report: &Value) -> Option<String> {
    let quiet = head::age(report).is_none_or(|age| age >= QUIET);
    let at = report["at"].as_str().unwrap_or("no known time");
    quiet.then(|| format!("no report since {at}"))
}

/// What the report of its host says on why the campaign keeps the release that STOPPED is about.
pub fn reason(join: &Join, campaign: &str, kit: &str, stopped: &str) -> String {
    let fault = join.report["faults"][format!("{campaign}/{kit}")][1].as_str();
    let refusal = join
        .directory
        .and_then(|row| row["refusal"]["why"].as_str());
    let mut said: Vec<_> = fault
        .into_iter()
        .chain(refusal)
        .map(str::to_owned)
        .collect();
    if said.is_empty() {
        let line = join.line.unwrap_or("its report gives no reason");
        said.push(match stopped.is_empty() {
            true => line.to_owned(),
            false => line.replace(&format!(". {stopped}"), ""),
        });
    }
    said.dedup();
    said.join(". ").replace("\n", " | ")
}

/// Each stop that the words on what stands by ROW, and on what was stopped behind that, keep. A word that does not read says nothing.
pub fn past(channel: &Channel, kit: &str, row: &Row, scratch: &Path) -> BTreeMap<u64, Back> {
    let own = word(channel, kit, row.stands_at(), scratch).ok();
    let own = own.and_then(|(word, _)| word);
    let later = kept(channel, kit, row.halts(), scratch).unwrap_or_default();
    joined(own, later, row)
}

fn joined(own: Option<Ahead>, later: Vec<Ended>, row: &Row) -> BTreeMap<u64, Back> {
    let own = own.into_iter().flat_map(|word| word.stopped);
    let all = own.chain(later).map(|ended| ended.stop);
    // What the head still names reads there.
    let all = all.chain(row.halts().cloned());
    all.map(|stop| (stop.of, stop)).collect()
}

/// `counted` supplements current reports with prior reports when a host's report or a join record is unreadable. A `Some` in the second tuple field identifies the
/// read failure that prompted the fallback.
fn counted(seen: &Seen) -> Vec<(&Value, Option<String>)> {
    let reports = || seen.reports.iter().flatten();
    let mut all: Vec<_> = reports().map(|report| (report, None)).collect();
    let lacks = reports().filter(|report| report["faults"]["joins"].is_array());
    let lacks = lacks.filter_map(|report| seen.last.get(head::host_of(report)));
    let lacks = lacks.filter(|last| !last["removed"].is_string());
    let why = "a record of a join there does not read";
    all.extend(lacks.map(|last| (last, Some(why.to_owned()))));
    all.extend(seen.before().map(|last| {
        let why = seen.lost.get(head::host_of(last));
        (
            last,
            why.map(|why| format!("its report does not read: {why}")),
        )
    }));
    all
}

fn has_now(seen: &Seen, last: &Value, campaign: &str, kit: &str) -> bool {
    let host = head::host_of(last);
    let mut present = seen.reports.iter().flatten();
    let present = present.find(|report| head::host_of(report) == host);
    present.is_some_and(|report| campaigns(report, kit).contains(campaign))
}

/// Each stop that ended the tree DIGEST, and each one with a time ahead of this clock whose tree nothing names any more. The word says whether the tree is known.
pub fn stops_on(
    channel: &Channel,
    kit: &str,
    row: &Row,
    digest: &str,
    scratch: &Path,
) -> Res<Vec<(Back, bool)>> {
    let own = word(channel, kit, row.stands_at(), scratch)?.0;
    let later = kept(channel, kit, row.halts(), scratch)?;
    // A word names the tree of each stop that it keeps, so an old record that does not read holds up no later release.
    let named = own.iter().flat_map(|word| &word.stopped).chain(&later);
    let named = named.filter_map(|ended| Some((ended.stop.of, ended.digest.clone()?)));
    let named: BTreeMap<_, _> = named.collect();
    let now = SystemTime::now();
    let mut all = Vec::new();
    for stop in joined(own, later, row).into_values() {
        let own = match named.get(&stop.of) {
            Some(tree) => Some(tree.clone()),
            None => match channel.tree_of(kit, stop.of, scratch) {
                Err(Miss::Road(why)) => {
                    return Err(format!(
                        "{why}. Release {} of {kit} was stopped, and nothing else says which tree it had. So no tree goes out until the keeper of the channel has \
                         repaired that record",
                        stop.of
                    ))
                }
                own => own.ok().flatten(),
            },
        };
        // A stop whose tree nobody can name any more can be one of this tree, and by its time it would end what goes out now.
        let ahead = || own.is_none() && parse_rfc3339(&stop.at).is_some_and(|at| at > now);
        if own.as_deref() == Some(digest) || ahead() {
            all.push((stop, own.is_some()));
        }
    }
    Ok(all)
}

/// Each campaign that still has a stopped release, as the hosts of SEEN report.
pub fn stays(channel: &Channel, seen: &Seen, scratch: &Path) -> Vec<Stays> {
    let mut all = Vec::new();
    let Some(head) = &seen.head else { return all };
    let reports = counted(seen);
    for (kit, row) in &head.kits {
        let stands = row.stands_at();
        let halted =
            |release: u64| release > stands && row.stops_at(release) && !row.leads_by(release);
        let has = || {
            reports.iter().flat_map(|(report, lost)| {
                let all = joins(report, kit).into_iter();
                let all = all.filter(|(campaign, _, _)| {
                    lost.is_none() || !has_now(seen, report, campaign, kit)
                });
                all.map(move |join| (*report, lost, join))
                    .collect::<Vec<_>>()
            })
        };
        // The head forgets a stop once a later release stands. The word on that one keeps it, also where that one was stopped since.
        let past = match has().any(|(_, _, (_, release, _))| release < stands || halted(release)) {
            true => past(channel, kit, row, scratch),
            false => BTreeMap::new(),
        };
        for (report, lost, (campaign, release, join)) in has() {
            let own = halted(release);
            let stop = match past.get(&release).filter(|_| release < stands || own) {
                Some(stop) => Some((&*stop.at, stop.sentence())),
                None if own => row.stopped_at(release).zip(row.sentence(release)),
                None => None,
            };
            let Some((at, stopped)) = stop else { continue };
            let since =
                parse_rfc3339(report["at"].as_str().unwrap_or_default()) > parse_rfc3339(at);
            let why = lost.clone().or_else(|| silent(report));
            let (why, kind) = match why {
                None if since => {
                    let why = reason(&join, &campaign, kit, &stopped);
                    (Some(why), kind(&join, kit, stands))
                }
                None => (None, Kind::Time),
                why => (why, Kind::Host),
            };
            all.push(Stays {
                kind,
                since: at.to_owned(),
                host: head::host_of(report).to_owned(),
                campaign,
                kit: kit.clone(),
                release,
                stopped,
                why,
            });
        }
    }
    all
}

/// The same in sentences.
pub fn sentences(all: &[Stays]) -> Vec<String> {
    let mut said = Vec::new();
    let mut open = BTreeMap::<_, BTreeSet<_>>::new();
    for Stays {
        host,
        campaign,
        kit,
        release,
        stopped,
        why,
        ..
    } in all
    {
        match why {
            Some(why) => said.push(format!("{host}: {campaign}/{kit} keeps release {release}. {stopped}. It stays there: {why}")),
            None => drop(open.entry((kit, release)).or_default().insert(host.clone())),
        }
    }
    said.extend(open.into_iter().map(|((kit, release), hosts)| {
        format!("{kit} release {release} is stopped, and these hosts had it at their last report ahead of the stop: {}", head::names(&hosts))
    }));
    said
}

/// The files that the campaign of ROW, a directory of a report, changed. A report without room has their number alone.
fn changed(row: &Value) -> Option<String> {
    let names = row["changed"].as_array().into_iter().flatten();
    let names: Vec<_> = names.filter_map(Value::as_str).map(str::to_owned).collect();
    match lay::count(row, "changed") {
        0 => None,
        all if names.is_empty() => Some(format!("it changed {all} files")),
        _ => Some(format!("it changed {}", lay::list(&names))),
    }
}

/// The campaigns that will keep release OF of KIT, by what is known at its stop. BACK is the release that they are led to.
pub fn will_stay(
    channel: &Channel,
    (kit, of): (&str, u64),
    back: Option<&Named>,
    scratch: &Path,
) -> Vec<String> {
    let seen = match head::look(channel, scratch) {
        Ok(seen) => seen,
        Err(why) => {
            return vec![format!(
                "the reports of the hosts do not read, so no host is named here: {why}"
            )]
        }
    };
    let contract = |release: u64| {
        let parcel = channel
            .parcel(kit, &format!("releases/{release}"), scratch)
            .ok()??
            .0;
        Some(parcel.release.contract)
    };
    let frozen = seen.head.as_ref().and_then(|head| head.frozen.as_ref());
    let frozen = frozen.is_some_and(|frozen| frozen.covers(kit));
    let row = seen.head.as_ref().and_then(|head| head.kits.get(kit));
    let past = row.map(|row| past(channel, kit, row, scratch));
    let past = past.unwrap_or_default();
    let digest = |release: u64| {
        let parcel = channel.parcel(kit, &format!("releases/{release}"), scratch);
        let parcel = parcel.ok()??.0;
        (parcel.withdrawn.is_none()).then_some(parcel.release.digest)
    };
    let contracts = back.and_then(|back| contract(of).zip(contract(back.generation)));
    let mut said = Vec::new();
    for (report, lost) in counted(&seen) {
        for (campaign, _, join) in joins(report, kit).into_iter().filter(|(campaign, has, _)| {
            *has == of && (lost.is_none() || !has_now(&seen, report, campaign, kit))
        }) {
            let mut why: Vec<String> = lost.clone().into_iter().collect();
            why.extend(silent(report).filter(|_| lost.is_none()));
            if report.get("head").is_none() {
                why.push("its store reads no head".into());
            }
            if let (Some((has, to)), Some(back)) =
                (contracts.as_ref().filter(|(has, to)| has != to), back)
            {
                why.push(format!(
                    "release {} has the contract {to}, and its join has {has}",
                    back.generation
                ));
            }
            // Under a freeze a host goes back to what it ran, and this one ran nothing else.
            if let Some(back) = back.filter(|_| frozen && !join.ran_before()) {
                why.push(format!(
                    "it ran no earlier release, and the kit is frozen. At that host `kit-store go-back {campaign} {kit} {} WHY` leads it back at once",
                    back.generation
                ));
            }
            let least = join.earliest();
            let bars = back
                .zip(least)
                .filter(|(back, least)| back.generation < *least);
            if let Some((back, least)) = bars {
                why.push(format!(
                    "the way back leads to release {}, and it goes back to none ahead of release {least}, by `earliest` in its join",
                    back.generation
                ));
            }
            why.extend(words_of(report, &campaign));
            let own = join
                .own()
                .then(|| format!("it has a revision of its own of release {of}"));
            let own = own.or(join.directory.and_then(changed));
            if let Some((own, back)) = own.zip(back) {
                why.push(format!("{own}, and it stays where it changed a file that release {} has with another text", back.generation));
            }
            // The host prefers what this campaign ran ahead of the stopped release, and takes what is in force behind that.
            let before = join.before().filter(|before| *before < of);
            let before = before.filter(|before| least.is_none_or(|least| least <= *before));
            let own = back.zip(before).filter(|(back, before)| {
                *before < back.generation
                    && digest(*before).is_some_and(|digest| digest != back.digest)
            });
            if let Some((back, before)) = own {
                let stop = past.get(&before);
                let stop = stop.map_or(String::new(), |stop| format!(". {}", stop.sentence()));
                said.push(format!(
                    "{}: {campaign}/{kit} goes back to release {before} first, which it ran ahead of release {of}{stop}. It takes release {} behind \
                     that, and a freeze keeps it there",
                    head::host_of(report),
                    back.generation
                ));
            }
            if !why.is_empty() {
                said.push(format!(
                    "{}: {campaign}/{kit} can stay with release {of}: {}",
                    head::host_of(report),
                    why.join("; ")
                ));
            }
        }
    }
    said
}

/// How many earlier releases `way-back` shows for a kit.
const SHOWS: usize = 5;

/// An earlier release of a kit than the one that stands.
struct Earlier {
    parcel: Parcel,
    /// The release with this tree that a stop ended, under this number or a later one.
    stopped: Option<u64>,
    /// The stopped release behind which it was signed again, which a release that stood is alone.
    led: Option<u64>,
}

impl Earlier {
    /// Why no `stop` may lead there, or None.
    fn bars(
        &self,
        channel: &Channel,
        kit: &str,
        stands: &Named,
        scratch: &Path,
    ) -> Res<Option<String>> {
        let own = self.parcel.release.generation;
        Ok(if let Some(n) = self.stopped {
            Some(match n == own {
                true => "it was stopped".into(),
                false => format!("it has the tree of release {n}, which was stopped"),
            })
        } else if self.parcel.release.digest == stands.digest {
            Some(format!("it has the tree of release {}", stands.generation))
        } else if !has_tree(channel, kit, &self.parcel, scratch)? {
            Some("the channel has its tree no more".into())
        } else {
            None
        })
    }
}

/// The release under which a `stop` signed what stood again, and the stopped one: `release N again, behind release M`.
fn again(from: &str) -> Option<(u64, u64)> {
    let (release, behind) = from
        .strip_prefix("release ")?
        .split_once(" again, behind release ")?;
    Some((release.parse().ok()?, behind.parse().ok()?))
}

/// The releases of KIT ahead of the one that stands by ROW, the last one first, down to LEAST. A release that a `stop` signed again is the
/// earlier one, and it is left out under its later number.
fn earlier(
    channel: &Channel,
    kit: &str,
    row: &Row,
    least: impl Fn(&BTreeMap<u64, Earlier>) -> bool,
    scratch: &Path,
) -> Res<BTreeMap<u64, Earlier>> {
    let stands = row.stands_at();
    let (mut led, mut all) = (BTreeMap::new(), BTreeMap::new());
    // The numbers that a stop ended, and behind each look the trees of those.
    let mut stopped: BTreeSet<_> = past(channel, kit, row, scratch).into_keys().collect();
    let mut ended = BTreeMap::new();
    let later = channel.beyond(kit, stands, scratch)?;
    for n in later.into_iter().rev().chain((1..=stands).rev()) {
        let Some((parcel, _)) = channel.parcel(kit, &format!("releases/{n}"), scratch)? else {
            continue;
        };
        let was = again(&parcel.from);
        // The record that a stop leaves has a later number than the release that it ended, so that one is known by now.
        if stopped.contains(&n) {
            ended.entry(parcel.release.digest.clone()).or_insert(n);
        }
        if let Some((of, behind)) = was {
            stopped.insert(behind);
            led.entry(of).or_insert(behind);
        }
        if n < stands && was.is_none() {
            let stop = match stopped.contains(&n) {
                true => Some(n),
                false => ended.get(&parcel.release.digest).copied(),
            };
            all.insert(
                n,
                Earlier {
                    parcel,
                    stopped: stop,
                    led: led.get(&n).copied(),
                },
            );
            if least(&all) {
                break;
            }
        }
    }
    Ok(all)
}

/// For each kit whose standing release has no word: the releases ahead of it, with what the channel knows of each.
pub fn lacking(channels: &[Channel], scratch: &Path) -> Res<(Vec<String>, Vec<String>)> {
    let (mut said, mut faults) = (Vec::new(), Vec::new());
    for channel in channels {
        let source = &channel.source;
        let Some((head, _)) = head::read(channel, scratch)? else {
            faults.push(format!("{source}: it has no head"));
            continue;
        };
        for (kit, row) in &head.kits {
            let Some(stands) = &row.stands else { continue };
            let n = stands.generation;
            // Only a stopped release can lead a `stop` past the word on what stands, and each other kit costs one read.
            let look = || -> Res<Option<u64>> {
                let Some(word) = word(channel, kit, n, scratch)?.0 else {
                    return Ok(Some(n));
                };
                let past = word.stopped.iter().any(|ended| ended.covers(&word.ahead));
                if !past && row.halts().next().is_none() {
                    return Ok(None);
                }
                let way = ahead_of(channel, kit, (row, stands), scratch)?;
                Ok(way.gap.filter(|_| way.to.is_none()))
            };
            let last = match look() {
                Ok(Some(last)) => last,
                Ok(None) => continue,
                Err(why) => {
                    faults.push(format!("{source}: {why}"));
                    continue;
                }
            };
            let shown = |all: &BTreeMap<u64, Earlier>| all.len() >= SHOWS;
            let all = match earlier(channel, kit, row, shown, scratch) {
                Ok(all) => all,
                Err(why) => {
                    faults.push(format!("{source}: {why}"));
                    continue;
                }
            };
            if all.is_empty() {
                said.push(format!(
                    "{source}: {kit} release {n} stands, and it is the first one of the kit"
                ));
                continue;
            }
            let of = match last == n {
                true => "it".to_owned(),
                false => format!("release {last}, which a `stop` passes over"),
            };
            said.push(format!("{source}: {kit} release {n} stands, and the channel has no word on what stood ahead of {of}"));
            for (m, one) in all.iter().rev() {
                let what = match (one.bars(channel, kit, stands, scratch)?, one.led) {
                    (Some(why), _) => format!("no `stop` leads there: {why}"),
                    (None, Some(behind)) => {
                        format!("it stood, since it was signed again behind release {behind}")
                    }
                    (None, None) => {
                        "no stop of it is on record. Whether it stood, the log of `advance` says"
                            .into()
                    }
                };
                let Parcel { release, from, .. } = &one.parcel;
                said.push(format!(
                    "  release {m} of {}, contract {}, {from:?}: {what}",
                    release.ready_at, release.contract
                ));
            }
        }
    }
    Ok((said, faults))
}

/// Notes for each of PAIRS, a kit with a release of CHANNEL, that the release stood ahead of the one that stands. WHY is what the caller knows
/// that by. It writes nothing where one of them cannot be.
pub fn lead(
    channel: &Channel,
    key: &Path,
    why: &str,
    pairs: &[(&str, u64)],
    scratch: &Path,
) -> Res<Vec<String>> {
    if why.trim().is_empty() {
        return Err("way-back: it needs the reason, which says how you know that each of these releases stood".into());
    }
    let _turn = turn(key)?;
    let head = head::current(channel, key, scratch)?.0.unwrap_or_default();
    let (mut all, mut said, mut faults) = (Vec::new(), Vec::new(), Vec::new());
    for (kit, to) in pairs {
        match led(channel, &head, (kit, *to), why, scratch) {
            Ok((ahead, over, line)) => {
                all.push((ahead, over));
                said.push(format!("{}: {line}", channel.source));
            }
            Err(why) => faults.push(format!("{kit}: {why}")),
        }
    }
    if !faults.is_empty() {
        return Err(format!("nothing is changed. {}", faults.join("; ")));
    }
    for (ahead, over) in all {
        lay(channel, key, &ahead, over, scratch)?;
    }
    Ok(said)
}

fn led(
    channel: &Channel,
    head: &Head,
    (kit, to): (&str, u64),
    why: &str,
    scratch: &Path,
) -> Res<(Ahead, When, String)> {
    let row = head.kits.get(kit).ok_or("no release of it stands")?;
    let stands = row.stands.as_ref().ok_or("no release of it stands")?;
    let n = stands.generation;
    let way = ahead_of(channel, kit, (row, stands), scratch)?;
    let last = way.gap.ok_or_else(|| {
        let there = way.to.as_ref().map_or(0, |named| named.generation);
        format!("the channel says already that release {there} stood ahead of release {n}")
    })?;
    let over = word(channel, kit, last, scratch)?.1;
    if to >= last {
        return Err(format!(
            "release {last} {}, so an earlier one stood ahead of it",
            match last == n {
                true => "stands",
                false => "stood",
            }
        ));
    }
    let all = earlier(
        channel,
        kit,
        row,
        |all| all.keys().next().is_some_and(|last| *last <= to),
        scratch,
    )?;
    let Some(one) = all.get(&to) else {
        return Err(format!("release {to} is no release of its own here. `way-back` with the channel alone names them"));
    };
    if let Some(bars) = one.bars(channel, kit, stands, scratch)? {
        return Err(format!("no `stop` leads to release {to}: {bars}"));
    }
    let mut line = format!("{kit}: a `stop` of release {n} leads to release {to}");
    line += &match one.led {
        Some(behind) => format!(", which stood: it was signed again behind release {behind}"),
        None => ". The channel has no record that it stood, so that rests on your reason".into(),
    };
    let release = &one.parcel.release;
    let contract = channel.numbered(kit, stands, scratch)?.release.contract;
    if contract != release.contract {
        line += &format!(". It has the contract {}, and release {n} has {contract}, so a join of {contract} stays with release {n}", release.contract);
    }
    let ahead = Ahead {
        source: channel.source.clone(),
        kit: kit.to_owned(),
        release: last,
        ahead: Named::of(release),
        manifest: None,
        why: Some(why.to_owned()),
        stopped: Vec::new(),
    };
    Ok((ahead, over, line))
}
