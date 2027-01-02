//! The one way for bytes into a channel.
//!
//! `Channel::put` and `Channel::purge` ask here ahead of each write, and the raw writer behind them is private to `channel.rs`.
//! What an object may hold is read from the bytes that go up and not from what the caller says of them. A name that this list does not
//! know is refused.
//!
//! The list is asked where the channel is a live one, by its key or by its place. A build without the door writes nothing there but a
//! host's own report and a campaign's own revision, which no host takes a release from.

use crate::back;
use crate::channel::{self, Channel, Parcel};
use crate::deployment::bundle;
use crate::direct::{self, Manifest};
use crate::durable::sha256;
use crate::files::{self, At, Res};
use crate::head;
use crate::looked;
use crate::owner_rows::{active, Hold, WAIT};
use std::fs;
use std::path::Path;

/// The public halves of the keys of the live channels.
const LIVE_KEYS: [&str; 1] = ["835c377cd559b607ce84e85e46d04c3b546307b99ae3e6c800433cb9738010d3"];

/// The places of the live channels, each as the first 16 signs of the SHA-256 of its `source`.
const LIVE_PLACES: [&str; 2] = ["bda2f3f610a265ee", "f04c22cd6d3aa18f"];

/// The trees that stood in a signed head of a live channel ahead of the door, 2 January 2027, 04:21 UTC: PLACE, KIT, DIGEST. A stopped or
/// withdrawn one is left out. Such a tree was open to each host already, so a way back to it needs no proof.
const STOOD: &str = include_str!("stood.tsv");

fn place(source: &str) -> Res<String> {
    // A directory has more than one name where a link leads to it.
    let real = (source.starts_with('/'))
        .then(|| fs::canonicalize(source).ok())
        .flatten();
    let real = real.map_or_else(|| source.to_owned(), |path| path.display().to_string());
    let known = |text: &str| -> Res<String> {
        Ok(sha256(text.as_bytes()).at("the channel's place")?.1[..16].to_owned())
    };
    let (given, real) = (known(source)?, known(&real)?);
    Ok(if LIVE_PLACES.contains(&&*real) {
        real
    } else {
        given
    })
}

fn live_place(place: &str) -> bool {
    // The sum of `/made/live-place`, which the tests count as a live one.
    #[cfg(test)]
    if place == TEST_PLACE {
        return true;
    }
    LIVE_PLACES.contains(&place)
}

#[cfg(test)]
const TEST_PLACE: &str = "85e5f4b768e48ff2";

fn live_key(key: &str) -> bool {
    LIVE_KEYS.iter().any(|live| live.eq_ignore_ascii_case(key))
}

fn live(channel: &Channel) -> Res<bool> {
    #[cfg(test)]
    if made::is_live(&channel.source) {
        return Ok(true);
    }
    Ok(live_key(&channel.key) || live_place(&place(&channel.source)?))
}

/// Whether a write to CHANNEL needs a proof.
pub fn guards(channel: &Channel) -> Res<bool> {
    Ok(active() && live(channel)?)
}

/// Refuses the key with the public half KEY where it is a live one and this build asks for no proof.
pub fn may_sign(key: &str) -> Res<()> {
    match !active() && live_key(key) {
        true => Err("this build has no door, so it signs nothing for a live channel".into()),
        false => Ok(()),
    }
}

/// Whether the channel NAMED may get another key. A live one may not.
pub fn turns(named: &Channel) -> Res<()> {
    match live(named)? {
        true => Err(
            "a live channel keeps its key. A rotation needs a build that was read for it".into(),
        ),
        false => Ok(()),
    }
}

/// Whether the tree DIGEST of KIT stood in CHANNEL ahead of the door.
pub fn stood(channel: &Channel, kit: &str, digest: &str) -> Res<bool> {
    #[cfg(test)]
    if made::is_live(&channel.source) {
        return Ok((kit, digest) == made::STOOD);
    }
    let place = place(&channel.source)?;
    Ok(STOOD
        .lines()
        .any(|row| row.split('\t').eq([&*place, kit, digest])))
}

/// The proof of the trusted runner on this tree.
pub fn proof(channel: &Channel, kit: &str, digest: &str) -> Res<Option<Hold>> {
    if !guards(channel)? {
        return Ok(None);
    }
    let hold = Hold::open()?;
    hold.require(kit, digest)?;
    Ok(Some(hold))
}

/// The proof, or that the tree stood in CHANNEL ahead of the door.
pub fn known(channel: &Channel, kit: &str, digest: &str) -> Res<Option<Hold>> {
    if !guards(channel)? || stood(channel, kit, digest)? {
        return Ok(None);
    }
    proof(channel, kit, digest)
}

/// What a name in a channel holds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Kind<'a> {
    /// A host's own report, or a campaign's own revision for the publisher.
    Word,
    /// A signed note of an act, which opens no release.
    Note,
    /// Leads each host to another key.
    Key,
    Head,
    /// `latest` or `releases/N` of a kit.
    Record(&'a str),
    /// What stood ahead of a release, which a `stop` leads back to.
    Before(&'a str),
    Manifest(&'a str),
    Archive(&'a str),
}

fn kind(name: &str) -> Option<Kind<'_>> {
    let parts: Vec<_> = name.split('/').collect();
    if parts.iter().any(|part| matches!(*part, "" | "." | "..")) {
        return None;
    }
    let number = |file: &str| {
        let n = file.strip_suffix(".json");
        n.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    let json = |file: &str| file.ends_with(".json");
    let packed = |file: &str| file.ends_with(".tar.zst");
    let kit = |kit: &str| !channel::PLACES.contains(&kit);
    Some(match parts[..] {
        [head::HEAD] => Kind::Head,
        ["hosts", file] if json(file) => Kind::Word,
        ["revisions", _, file] if packed(file) => Kind::Word,
        ["urgent" | looked::PLACE, _] => Kind::Note,
        ["keys", file] if json(file) => Kind::Key,
        [direct::PLACE, kit, file] if number(file) => Kind::Manifest(kit),
        [of, "latest.json"] if kit(of) => Kind::Record(of),
        [of, "releases", file] if kit(of) && number(file) => Kind::Record(of),
        [of, "stood", file] if kit(of) && number(file) => Kind::Before(of),
        [of, "archives", file] if kit(of) && packed(file) => Kind::Archive(of),
        _ => return None,
    })
}

/// The digest of the tree in the archive FILE.
fn unpacked(file: &Path) -> Res<String> {
    let own = files::directory_of(file).join("door-unpacked");
    files::remove(&own)?;
    files::directory(&own)?;
    let digest =
        channel::unpack_to(file, &own).and_then(|()| bundle::digest(&own).at("the archive"));
    files::remove(&own)?;
    digest
}

/// Asks for the word that the object NAME with the bytes of FROM needs in CHANNEL. The caller keeps the answer until the write is done.
pub fn enters(channel: &Channel, from: &Path, name: &str) -> Res<Option<Hold>> {
    if !live(channel)? {
        return Ok(None);
    }
    let kind = kind(name).ok_or_else(|| format!("{name}: the door knows no such object"))?;
    if kind == Kind::Word {
        return Ok(None);
    }
    if !active() {
        return Err(format!(
            "{name}: this build has no door, so it writes nothing to a live channel"
        ));
    }
    let other = |of: &str| Err(format!("{name}: it holds the record of {of}"));
    match kind {
        Kind::Word | Kind::Note => Ok(None),
        Kind::Key => Err(format!(
            "{name}: a live channel keeps its key. A rotation needs a build that was read for it"
        )),
        Kind::Head => head::proved(
            channel,
            &channel.opened(from, name)?,
            files::directory_of(from),
        ),
        Kind::Record(kit) => {
            let parcel: Parcel = channel.opened(from, name)?;
            if parcel.release.kit != kit || parcel.source != channel.source {
                return other(&parcel.release.kit);
            }
            // The mark of a withdrawal takes a tree away from each host. It counts on the very record that lies there.
            if parcel.withdrawn.is_some() {
                let object = name.trim_start_matches(kit).trim_matches('/');
                let object = object.trim_end_matches(".json");
                let scratch = files::directory_of(from).join("door-there");
                files::directory(&scratch)?;
                let there = channel.parcel(kit, object, &scratch)?;
                let same = there.is_some_and(|(there, _)| {
                    there.release == parcel.release && there.archive == parcel.archive
                });
                if same {
                    return Ok(None);
                }
            }
            known(channel, kit, &parcel.release.digest)
        }
        Kind::Before(kit) => {
            let (of, digest) = back::leads(channel, from, name)?;
            if of != kit {
                return other(&of);
            }
            known(channel, kit, &digest)
        }
        Kind::Manifest(kit) => {
            let manifest: Manifest = channel.opened(from, name)?;
            if manifest.kit != kit || manifest.source != channel.source {
                return other(&manifest.kit);
            }
            known(channel, kit, &manifest.digest)
        }
        Kind::Archive(kit) => known(channel, kit, &unpacked(from)?),
    }
}

/// Whether the object NAME may go from CHANNEL. An archive alone is ever taken out.
pub fn leaves(channel: &Channel, name: &str) -> Res<()> {
    match !live(channel)? || active() && matches!(kind(name), Some(Kind::Archive(_))) {
        true => Ok(()),
        false => Err(format!("{name}: it stays in a live channel")),
    }
}

/// Whether WHY says that a proof is missing, and nothing else went wrong.
pub fn waits(why: &str) -> bool {
    why.contains(WAIT)
}

/// A made channel that counts as a live one, in a directory of its own.
#[cfg(test)]
pub mod made {
    use super::*;
    use crate::channel::{make_key, Release};
    use std::cell::RefCell;
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    /// The one tree that stood ahead of the door in each made channel, and one that nobody proved.
    pub const STOOD: (&str, &str) = (KIT, FORMER);
    pub const KIT: &str = "made-kit";
    pub const FORMER: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    pub const OTHER: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    thread_local! {
        static LIVE: RefCell<BTreeSet<String>> = const { RefCell::new(BTreeSet::new()) };
    }

    pub fn is_live(source: &str) -> bool {
        LIVE.with(|all| all.borrow().contains(source))
    }

    pub struct Bench {
        pub top: PathBuf,
        pub channel: Channel,
        pub key: PathBuf,
        pub scratch: PathBuf,
    }

    impl Bench {
        pub fn new(label: &str) -> Self {
            let top = fs::canonicalize(std::env::temp_dir())
                .unwrap()
                .join(format!("door-{}-{label}", std::process::id()));
            for dir in ["channel", "scratch", "keys"] {
                fs::create_dir_all(top.join(dir)).unwrap();
            }
            let key = top.join("keys/one.key");
            let source = top.join("channel").display().to_string();
            let channel = Channel {
                source: source.clone(),
                aws: Vec::new(),
                key: make_key(&key).unwrap(),
                least: None,
                file: None,
                records: Default::default(),
            };
            LIVE.with(|all| all.borrow_mut().insert(source));
            let scratch = top.join("scratch");
            Self {
                top,
                channel,
                key,
                scratch,
            }
        }
        /// Lays VALUE under NAME, signed, as if it had been there ahead of the door.
        pub fn lay(&self, name: &str, value: &impl serde::Serialize) {
            let file = self.sealed(value);
            let to = self.top.join("channel").join(name);
            fs::create_dir_all(to.parent().unwrap()).unwrap();
            fs::copy(file, to).unwrap();
        }
        pub fn sealed(&self, value: &impl serde::Serialize) -> PathBuf {
            let file = self.scratch.join("made-object");
            self.channel.seal(&self.key, value, &file).unwrap();
            file
        }
        pub fn parcel(&self, n: u64, digest: &str) -> Parcel {
            let release = Release {
                kit: KIT.into(),
                contract: "v1".into(),
                generation: n,
                digest: digest.into(),
                ready_at: "2027-01-01T00:00:00Z".into(),
                checks: BTreeSet::from(["starts".to_owned()]),
                more: Default::default(),
            };
            Parcel::of(release, ("c".repeat(64), 1), &self.channel.source, "")
        }
        pub fn release(&self, n: u64, digest: &str) {
            self.lay(&format!("{KIT}/releases/{n}.json"), &self.parcel(n, digest));
        }
        pub fn bytes(&self, name: &str) -> Option<Vec<u8>> {
            fs::read(self.top.join("channel").join(name)).ok()
        }
        /// Each file of the channel with its bytes.
        pub fn all(&self) -> Vec<(PathBuf, Vec<u8>)> {
            fn walk(dir: &Path, all: &mut Vec<(PathBuf, Vec<u8>)>) {
                for entry in fs::read_dir(dir).unwrap() {
                    let path = entry.unwrap().path();
                    match path.is_dir() {
                        true => walk(&path, all),
                        false => all.push((path.clone(), fs::read(&path).unwrap())),
                    }
                }
            }
            let mut all = Vec::new();
            walk(&self.top.join("channel"), &mut all);
            all.sort();
            all
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            LIVE.with(|all| all.borrow_mut().remove(&self.channel.source));
            let _ = files::remove(&self.top);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::made::{Bench, FORMER, KIT, OTHER};
    use super::*;
    use crate::channel::When;
    use serde_json::json;
    use std::path::PathBuf;

    /// An archive of a made tree, and its digest.
    fn archive(bench: &Bench) -> PathBuf {
        let tree = bench.top.join("tree");
        fs::create_dir_all(&tree).unwrap();
        fs::write(tree.join("README"), "made tree").unwrap();
        let file = bench.scratch.join("made-archive");
        channel::pack(&tree, &file).unwrap();
        file
    }

    /// Each object that leads a host to a tree, with the bytes for DIGEST.
    fn objects(bench: &Bench, digest: &str) -> Vec<(String, serde_json::Value)> {
        let source = &bench.channel.source;
        let parcel = serde_json::to_value(bench.parcel(3, digest)).unwrap();
        let named = json!({"generation": 3, "digest": digest});
        let head = json!({"source": source, "serial": 1, "at": "", "expires": "", "kits": {KIT: {"stands": named}}});
        vec![
            (format!("{KIT}/latest.json"), parcel.clone()),
            (format!("{KIT}/releases/3.json"), parcel),
            (
                format!("{KIT}/stood/4.json"),
                json!({"source": source, "kit": KIT, "release": 4, "ahead": named}),
            ),
            (
                direct::object(KIT, 3),
                direct::made_manifest(source, KIT, 3, digest),
            ),
            (head::HEAD.to_owned(), head),
        ]
    }

    #[test]
    fn no_object_leads_a_host_to_a_tree_without_a_word() {
        let bench = Bench::new("objects");
        for (name, value) in objects(&bench, OTHER) {
            let file = bench.sealed(&value);
            let why = bench.channel.put(&file, &name, When::Always).unwrap_err();
            assert_eq!(waits(&why), active(), "{name}: {why}");
            assert!(bench.bytes(&name).is_none(), "{name}");
        }
        let name = format!("{KIT}/archives/{}.tar.zst", "c".repeat(64));
        let why = bench
            .channel
            .put(&archive(&bench), &name, When::Always)
            .unwrap_err();
        assert_eq!(waits(&why), active(), "{why}");
        assert!(bench.all().is_empty());
    }

    #[test]
    fn a_tree_that_stood_goes_up_again_by_the_enforced_build_alone() {
        let bench = Bench::new("stood");
        for (name, value) in objects(&bench, FORMER) {
            // A head without an older one opens its tree anew, so it needs the proof itself.
            let goes = active() && name != head::HEAD;
            let file = bench.sealed(&value);
            let done = bench.channel.put(&file, &name, When::Always);
            assert_eq!(done.is_ok(), goes, "{name}: {done:?}");
            assert_eq!(bench.bytes(&name).is_some(), goes, "{name}");
        }
    }

    #[test]
    fn what_the_bytes_say_counts_and_not_the_name() {
        let bench = Bench::new("bytes");
        let file = bench.sealed(&bench.parcel(3, FORMER));
        for name in ["other-kit/latest.json", "other-kit/releases/3.json"] {
            assert!(bench.channel.put(&file, name, When::Always).is_err());
        }
        // A record of another kit with a tree that stood here under this name.
        let mut parcel = bench.parcel(3, FORMER);
        parcel.release.kit = "other-kit".into();
        let other = bench.scratch.join("other-record");
        fs::copy(bench.sealed(&parcel), &other).unwrap();
        let name = format!("{KIT}/latest.json");
        assert!(bench.channel.put(&other, &name, When::Always).is_err());
        // An object of another signer, and one that no signer saw.
        let (key, text) = (bench.top.join("keys/two.key"), bench.scratch.join("text"));
        let public = channel::make_key(&key).unwrap();
        let second = Channel {
            key: public,
            ..bench.channel.clone()
        };
        let strange = bench.scratch.join("strange");
        second
            .seal(&key, &bench.parcel(3, FORMER), &strange)
            .unwrap();
        fs::write(&text, "{}").unwrap();
        for file in [&strange, &text] {
            let done = bench
                .channel
                .put(file, &format!("{KIT}/latest.json"), When::Always);
            assert!(done.is_err());
        }
        assert!(bench.all().is_empty());
    }

    /// The mark of a withdrawal goes on the record that lies there, and opens no other tree.
    #[test]
    fn a_withdrawal_marks_the_record_that_is_there() {
        let bench = Bench::new("withdrawn");
        bench.release(3, OTHER);
        let withdrawn = |digest: &str| {
            let mut value = serde_json::to_value(bench.parcel(3, digest)).unwrap();
            value["withdrawn"] = json!({"at": "", "why": "made"});
            bench.sealed(&value)
        };
        let name = format!("{KIT}/releases/3.json");
        let strange = withdrawn(&"d".repeat(64));
        assert!(bench.channel.put(&strange, &name, When::Always).is_err());
        let latest = format!("{KIT}/latest.json");
        assert!(bench
            .channel
            .put(&withdrawn(OTHER), &latest, When::Always)
            .is_err());
        let done = bench.channel.put(&withdrawn(OTHER), &name, When::Always);
        assert_eq!(done.is_ok(), active(), "{done:?}");
    }

    #[test]
    fn a_name_that_the_door_does_not_know_is_refused() {
        let bench = Bench::new("names");
        let file = bench.sealed(&bench.parcel(3, FORMER));
        for name in [
            "new.json",
            "made-kit/newest.json",
            "made-kit/releases/x.json",
            "hosts/../made-kit/latest.json",
            "made-kit//latest.json",
            "keys/a.json",
            "hosts/latest.json/x",
            "communication/made-kit/latest.json",
        ] {
            assert!(
                bench.channel.put(&file, name, When::Always).is_err(),
                "{name}"
            );
        }
        assert!(bench.all().is_empty());
        bench.channel.report("made", &file).unwrap();
        assert!(bench.bytes("hosts/made.json").is_some());
    }

    #[test]
    fn a_live_channel_is_known_by_its_place_under_any_key() {
        let bench = Bench::new("place");
        assert!(live(&bench.channel).unwrap());
        let key = LIVE_KEYS[0].to_uppercase();
        let by_key = Channel {
            source: "/made/other".into(),
            key,
            ..bench.channel.clone()
        };
        assert!(live(&by_key).unwrap());
        assert_eq!(may_sign(LIVE_KEYS[0]).is_ok(), active());
        let by_place = Channel {
            source: "/made/live-place".into(),
            ..bench.channel.clone()
        };
        assert!(live(&by_place).unwrap());
        let none = Channel {
            source: "/made/other".into(),
            ..bench.channel.clone()
        };
        assert!(!live(&none).unwrap());
    }

    #[test]
    fn the_list_of_what_stood_is_whole_and_bound_to_its_channel() {
        for row in STOOD.lines() {
            let [place, _, digest] = row.split('\t').collect::<Vec<_>>()[..] else {
                panic!("{row}");
            };
            assert!(LIVE_PLACES.contains(&place) && digest.len() == 64, "{row}");
        }
        assert!(LIVE_PLACES.iter().all(|place| STOOD.contains(place)));
    }

    /// The raw writers are private to `channel.rs`. This finds one that is added beside them.
    #[test]
    fn every_writer_of_a_channel_goes_through_the_door() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut verbs = Vec::new();
        let dirs = [src.clone(), src.join("deployment")];
        let entries = dirs.iter().flat_map(|dir| fs::read_dir(dir).unwrap());
        for entry in entries {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|end| end != "rs") || path.ends_with("door.rs") {
                continue;
            }
            let file = path.file_name().unwrap().to_string_lossy().into_owned();
            let text = fs::read_to_string(&path).unwrap();
            let text = text.split("#[cfg(test)]\nmod ").next().unwrap();
            for line in text
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"))
            {
                for word in [
                    "Command::new(\"aws",
                    "\"s3api\", \"",
                    "\"s3\", \"",
                    "source).join(",
                ] {
                    for (at, _) in line.match_indices(word) {
                        let rest: String = line[at + word.len()..]
                            .chars()
                            .take_while(|c| *c != '"' && *c != ')')
                            .collect();
                        verbs.push(format!("{file} {word}{rest}"));
                    }
                }
            }
        }
        verbs.sort();
        let mut wanted = [
            "channel.rs Command::new(\"aws",
            "channel.rs \"s3\", \"cp",
            "channel.rs \"s3api\", \"delete-object",
            "channel.rs \"s3api\", \"get-object",
            "channel.rs \"s3api\", \"head-object",
            "channel.rs \"s3api\", \"list-object-versions",
            "channel.rs \"s3api\", \"list-objects-v2",
            "channel.rs \"s3api\", \"put-object",
            "channel.rs source).join(name",
            "channel.rs source).join(name",
            "channel.rs source).join(name",
            "channel.rs source).join(place",
        ];
        wanted.sort();
        assert_eq!(
            verbs
                .iter()
                .map(|v| v.trim_end_matches(';').trim_end())
                .collect::<Vec<_>>(),
            wanted
        );
        let channel = fs::read_to_string(src.join("channel.rs")).unwrap();
        assert_eq!(channel.matches("self.write_raw(").count(), 1);
        assert_eq!(channel.matches("self.purge_raw(").count(), 1);
    }
}
