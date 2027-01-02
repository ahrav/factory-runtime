//! The channel carries signed releases from the publisher to every host. It is an S3 prefix or a
//! directory. A host asks for the newest release of its kits at each pass, so a host that was
//! away takes the newest one when it returns. Everyone who can write to the channel can put bytes
//! there. Only the holder of the private key can make a release that a host takes.

use crate::deployment::{self, bundle};
use crate::direct;
use crate::durable::sha256;
use crate::files::{self, At, Res};
use crate::head::{self, Head, Named, Plan, Row, Staged, ALL};
use crate::lay::OWN_READY;
use crate::looked::{self, Passed};
use crate::overtaken;
use crate::pass::QUIET;
use crate::text::{check_id, parse_rfc3339, rfc3339};
use crate::trees::{self, Trees};
use crate::urgent;
use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

/// A signed description is far below this, and everyone who writes to the channel can put more there.
pub const MAX_ENVELOPE: u64 = 64 * 1024;
/// The length of a host's report.
pub const MAX_REPORT: u64 = 256 * 1024;
/// How many objects of one place, and how many kits, a call reads. Everyone who writes to the channel can put more there.
const MOST: usize = 2000;
/// The channel uses these names for entries alongside its kits.
pub const PLACES: [&str; 6] = [
    looked::PLACE,
    direct::PLACE,
    "hosts",
    "keys",
    "revisions",
    "urgent",
];

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Channel {
    /// `s3://BUCKET/PREFIX` or an absolute directory.
    pub source: String,
    /// The words that `aws` gets ahead of each call, such as a profile.
    #[serde(default)]
    pub aws: Vec<String>,
    /// The publisher's public key in lowercase hexadecimal.
    pub key: String,
    /// The least serial of a head that a new host takes. Setup moves it to the store's own settings, since
    /// an earlier build reads no such field here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub least: Option<u64>,
    /// The file that names this channel at the publisher. The last whole report of each host lies beside it.
    #[serde(skip)]
    pub file: Option<PathBuf>,
    #[serde(skip)]
    pub records: Arc<Mutex<Records>>,
}

const FIELDS: [&str; 4] = ["source", "aws", "key", "least"];

/// The release as the store reads it.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct Release {
    pub kit: String,
    pub contract: String,
    pub generation: u64,
    pub digest: String,
    pub ready_at: String,
    pub checks: BTreeSet<String>,
    /// The fields of a later build. A release that is signed again keeps them.
    #[serde(flatten)]
    pub more: BTreeMap<String, Value>,
}

impl Release {
    pub fn same_shipment(&self, other: &Release) -> bool {
        self.carries(&other.digest, &other.contract, &other.checks)
    }

    /// Whether this is a release of the tree DIGEST under the same words.
    pub fn carries(&self, digest: &str, contract: &str, checks: &BTreeSet<String>) -> bool {
        self.digest == digest && self.contract == contract && self.checks == *checks
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Parcel {
    pub release: Release,
    /// The SHA-256 of the archive that holds the tree.
    pub archive: String,
    /// The archive's length, which bounds what a host reads of it.
    pub bytes: u64,
    /// The channel that this release was signed for. Another channel of the same key refuses it.
    pub source: String,
    /// Where the tree was built from, in the publisher's words.
    #[serde(default)]
    pub from: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub urgent: Option<String>,
    /// The digests of the campaigns' own revisions whose changes this release holds.
    #[serde(default)]
    pub holds: BTreeSet<String>,
    /// The publisher took the archive out of the channel, at this time and for this reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withdrawn: Option<Withdrawn>,
    /// The candidate that the gate shipped as this release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidate: Option<Handed>,
    #[serde(flatten)]
    more: BTreeMap<String, Value>,
}

impl Parcel {
    /// The record of RELEASE, whose archive has this sum and length.
    pub fn of(
        release: Release,
        (archive, bytes): (String, u64),
        source: &str,
        from: &str,
    ) -> Parcel {
        Parcel {
            release,
            archive,
            bytes,
            source: source.to_owned(),
            from: from.to_owned(),
            urgent: None,
            holds: BTreeSet::new(),
            withdrawn: None,
            candidate: None,
            more: BTreeMap::new(),
        }
    }

    /// Whether this is release N of KIT in CHANNEL. A writer of the channel can lay each signed release under each number.
    fn stands_at(&self, channel: &Channel, kit: &str, n: u64) -> bool {
        let own = &self.release;
        self.source == channel.source && own.kit == kit && own.generation == n
    }
}

/// A candidate by its name in the inbox, and when it was handed in or approved.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Handed {
    pub name: String,
    pub at: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Withdrawn {
    pub at: String,
    pub why: String,
}

/// What a withdrawal takes out of one channel.
pub struct Withdrawal {
    archive: String,
    gone: Withdrawn,
    /// Each record with that archive, by its object and the version that was read.
    records: Vec<(String, Parcel, String)>,
    said: String,
    /// How the channel reads, where a head can have named one of these releases. That one takes the check by two roles.
    pub line: Option<String>,
}

/// The signature covers `body` byte for byte, so its text is kept as it was signed.
#[derive(Deserialize, Serialize)]
struct Envelope {
    body: String,
    signature: String,
    /// The public key of the signer. Nothing signs this name, so it counts only where the signature is by that key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<String>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Res<Vec<u8>> {
    let pair = |at: usize| text.get(at..at + 2);
    (0..text.len())
        .step_by(2)
        .map(|at| {
            pair(at)
                .and_then(|p| u8::from_str_radix(p, 16).ok())
                .ok_or_else(|| "expected hexadecimal text".to_owned())
        })
        .collect()
}

/// The key pair in the file KEY.
pub fn pair(key: &Path) -> Res<Ed25519KeyPair> {
    Ed25519KeyPair::from_pkcs8(&fs::read(key).at(key.display())?).at(key.display())
}

/// The public half of PAIR as a channel names it.
pub fn public(pair: &Ed25519KeyPair) -> String {
    hex(pair.public_key().as_ref())
}

pub fn signature(pair: &Ed25519KeyPair, body: &str) -> String {
    hex(pair.sign(body.as_bytes()).as_ref())
}

/// Whether SIGNATURE is the one of the public key KEY over BODY.
pub fn verifies(key: &str, body: &str, signature: &str) -> bool {
    let (Ok(key), Ok(signature)) = (unhex(key), unhex(signature)) else {
        return false;
    };
    let key = UnparsedPublicKey::new(&ED25519, key);
    key.verify(body.as_bytes(), &signature).is_ok()
}

/// Makes the publisher's key file at mode 0600 and returns the public half for the hosts.
pub fn make_key(path: &Path) -> Res<String> {
    if path.symlink_metadata().is_ok() {
        return Err(format!("{}: it exists already", path.display()));
    }
    let pair = Ed25519KeyPair::generate().at("key")?;
    let der = pair.to_pkcs8().at("key")?;
    files::write(path, der.as_ref(), 0o600)?;
    Ok(public(&pair))
}

/// One publisher works at a time, on whichever host holds the key.
pub fn turn(key: &Path) -> Res<File> {
    let turn = File::open(key).at(key.display())?;
    turn.lock().at(key.display())?;
    Ok(turn)
}

fn run(command: &mut Command) -> Res<Vec<u8>> {
    let program = command.get_program().to_string_lossy().into_owned();
    let out = command.stdin(Stdio::null()).output().at(&program)?;
    if out.status.success() {
        return Ok(out.stdout);
    }
    let said = String::from_utf8_lossy(&out.stderr);
    let last: Vec<_> = said.lines().filter(|l| !l.trim().is_empty()).collect();
    let last = last[last.len().saturating_sub(3)..].join(" ");
    Err(format!(
        "{program} ended with {}: {}",
        out.status,
        last.trim()
    ))
}

// The same tree gives the same archive.
pub fn pack(tree: &Path, archive: &Path) -> Res<()> {
    run(Command::new("tar")
        .args(["--zstd", "--sort=name", "--owner=0", "--group=0"])
        .args(["--numeric-owner", "--mode=u+w", "--mtime=@0", "-cf"])
        .arg(archive)
        .arg("-C")
        .arg(tree)
        .arg("."))
    .map(|_| ())
}

/// Whether FILE itself is at fault where `tar` does not unpack it. A full disk or a host without `zstd` gives the same status, so
/// `tar` has to fail at its list too, and to list an archive that was made here. One that lists counts as sound: `pack` reads a
/// directory, which has no two entries that exclude each other, and a doubt stops no release.
fn broken(file: &Path, scratch: &Path) -> bool {
    let lists = |file: &Path| run(Command::new("tar").args(["--zstd", "-tf"]).arg(file)).is_ok();
    if lists(file) {
        return false;
    }
    // No file of a kit has this place: each has the kit's name and an ending.
    let own = scratch.join("control");
    let (tree, archive) = (own.join("tree"), own.join("archive"));
    let made = files::directory(&tree)
        .and_then(|()| files::write(&tree.join("a"), b"a", 0o600))
        .and_then(|()| pack(&tree, &archive));
    made.is_ok() && lists(&archive) && !lists(file)
}

/// Each record that a call has read, by its kit and number.
type Records = BTreeMap<(String, u64), Result<Stood, Miss>>;

/// What the record of a release says for good.
#[derive(Clone, Debug)]
pub struct Stood {
    pub digest: String,
    pub ready_at: String,
    /// `advance` wrote that a later one has overtaken its trial.
    pub overtaken: bool,
}

/// Why a release or its tree did not arrive.
#[derive(Clone, Debug)]
pub enum Miss {
    /// The channel gave the object, and it is not what it has to be: a release that this key did not sign, or an archive with another
    /// tree than the release names. Every later read gives the same.
    Release(String),
    /// The channel, the way to it or this host. The next pass tries again.
    Road(String),
}

impl From<String> for Miss {
    fn from(why: String) -> Miss {
        Miss::Road(why)
    }
}

impl From<Miss> for String {
    fn from(miss: Miss) -> String {
        let (Miss::Release(why) | Miss::Road(why)) = miss;
        why
    }
}

/// What an object must be for a write of it to count.
#[derive(PartialEq)]
pub enum When {
    Always,
    Absent,
    /// The version that a read named.
    Still(String),
}

impl When {
    /// A write over what SEEN read. The late write of an earlier call that was killed finds another version
    /// then and changes nothing. What does not read is no object of the publisher's and gives way.
    pub fn over<T>(seen: &Res<Option<(T, String)>>) -> When {
        match seen {
            Ok(None) => When::Absent,
            Ok(Some((_, version))) => When::Still(version.clone()),
            Err(_) => When::Always,
        }
    }
}

impl Channel {
    pub fn given(file: &Path) -> Res<Channel> {
        let value: serde_json::Value = files::read(file)?;
        let strange = |name: &&String| !FIELDS.contains(&name.as_str());
        if let Some(name) = value.as_object().and_then(|all| all.keys().find(strange)) {
            return Err(format!("{}: unknown field {name}", file.display()));
        }
        let channel: Channel = serde_json::from_value(value).at(file.display())?;
        Ok(Channel {
            file: Some(file.to_owned()),
            ..channel
        })
    }

    pub fn check(&self) -> Res<()> {
        let place = self.source.starts_with("s3://") || self.source.starts_with('/');
        if !place || self.source.ends_with('/') {
            return Err(format!(
                "{}: expected s3://BUCKET/PREFIX or an absolute directory",
                self.source
            ));
        }
        if unhex(&self.key)?.len() != 32 {
            return Err("the public key is not 64 hexadecimal digits".into());
        }
        Ok(())
    }

    fn aws(&self, words: &[&str]) -> Res<Vec<u8>> {
        let mut command = Command::new("aws");
        command
            .args(&self.aws)
            .args(["--cli-connect-timeout", "10", "--cli-read-timeout", "60"])
            .args(words);
        run(&mut command)
    }

    pub fn bucket(&self) -> Option<(&str, &str)> {
        let rest = self.source.strip_prefix("s3://")?;
        Some(rest.split_once('/').unwrap_or((rest, "")))
    }

    /// Copies the object NAME to the file TO, at most LIMIT bytes and one more of it. The answer names
    /// the version it read, and is None where the channel has no such object.
    pub fn get(&self, name: &str, to: &Path, limit: u64) -> Res<Option<String>> {
        let seen = self.get_at(name, to, limit)?;
        Ok(seen.map(|(version, _)| version))
    }

    /// `get_at` pairs the version from `get` with the object's modification time in `YYYY-MM-DDTHH:MM:SS.mmmZ` form, or `None` if the time is
    /// unavailable or unrecognized.
    pub fn get_at(
        &self,
        name: &str,
        to: &Path,
        limit: u64,
    ) -> Res<Option<(String, Option<String>)>> {
        let Some((bucket, prefix)) = self.bucket() else {
            let from = Path::new(&self.source).join(name);
            let file = match File::open(&from) {
                Ok(file) => file,
                // An absent channel is a fault. An absent object in it is an answer.
                Err(e) if e.kind() == ErrorKind::NotFound && Path::new(&self.source).is_dir() => {
                    return Ok(None)
                }
                Err(e) => return Err(format!("{}: {e}", from.display())),
            };
            let seen = file.metadata().at(from.display())?;
            let mut out = File::create(to).at(to.display())?;
            std::io::copy(&mut file.take(limit + 1), &mut out).at(to.display())?;
            return Ok(Some((
                files::version(&seen),
                seen.modified().ok().map(rfc3339),
            )));
        };
        let key = format!("{prefix}/{name}");
        let range = format!("bytes=0-{limit}");
        let to = to.to_string_lossy();
        let mut words = vec!["s3api", "get-object", "--bucket", bucket, "--key", &key];
        // The answer names the version, so its form is asked for and no profile decides it.
        words.extend(["--range", &range, "--output", "json", &to]);
        let said = match self.aws(&words) {
            Err(why) if why.contains("NoSuchKey") => return Ok(None),
            // S3 returns `InvalidRange` for range requests on empty objects, so `head-object` supplies the `ETag`.
            Err(why) if why.contains("InvalidRange") => {
                File::create(Path::new(&*to)).at(&to)?;
                let words = ["s3api", "head-object", "--bucket", bucket, "--key", &key];
                self.aws(&[&words[..], &["--output", "json"]].concat())?
            }
            said => said?,
        };
        let said: serde_json::Value = serde_json::from_slice(&said).at(name)?;
        let tag = said["ETag"].as_str();
        let tag = tag.ok_or_else(|| format!("{name}: no version"))?;
        let at = said["LastModified"].as_str();
        let at = at.and_then(|at| at.strip_suffix("+00:00"));
        let at = at.map(|at| format!("{at}.000Z"));
        let at = at.filter(|at| parse_rfc3339(at).is_some());
        Ok(Some((tag.into(), at)))
    }

    /// Copies FROM to the object NAME, where WHEN holds. The answer is false where it does not, and
    /// the object then stays.
    pub fn put(&self, from: &Path, name: &str, when: When) -> Res<bool> {
        let Some((bucket, prefix)) = self.bucket() else {
            let to = Path::new(&self.source).join(name);
            fs::metadata(&self.source).at(&self.source)?;
            files::directory(to.parent().unwrap_or(Path::new("/")))?;
            // The publisher's lock keeps every other writer off its own files, so no version is asked there. A host
            // writes its report at any time.
            if matches!(when, When::Absent) && to.symlink_metadata().is_ok() {
                return Ok(false);
            }
            let bytes = fs::read(from).at(from.display())?;
            if let (When::Still(seen), true) = (&when, name.starts_with("hosts/")) {
                return files::swap(&to, seen, &bytes);
            }
            return files::write(&to, &bytes, 0o600).map(|()| true);
        };
        let key = format!("{prefix}/{name}");
        let from = from.to_string_lossy();
        let mut words = vec!["s3api", "put-object", "--bucket", bucket, "--key", &key];
        words.extend(["--body", &from]);
        let version;
        match when {
            When::Always => {
                let to = format!("s3://{bucket}/{key}");
                return self
                    .aws(&["s3", "cp", &from, &to, "--only-show-errors"])
                    .map(|_| true);
            }
            When::Absent => words.extend(["--if-none-match", "*"]),
            When::Still(seen) => {
                version = seen;
                words.extend(["--if-match", &version]);
            }
        }
        match self.aws(&words) {
            Ok(_) => Ok(true),
            Err(why)
                if ["PreconditionFailed", "ConditionalRequestConflict"]
                    .iter()
                    .any(|w| why.contains(w)) =>
            {
                Ok(false)
            }
            Err(why) => Err(why),
        }
    }

    pub fn version(&self, name: &str, scratch: &Path) -> Res<When> {
        let seen = self.get(name, &scratch.join("seen"), 0)?;
        Ok(seen.map_or(When::Absent, When::Still))
    }

    fn pair(&self, key: &Path) -> Res<Ed25519KeyPair> {
        let pair = pair(key)?;
        if public(&pair) != self.key {
            return Err(format!(
                "{}: it is not the key whose public half the channel's file holds",
                key.display()
            ));
        }
        Ok(pair)
    }

    /// Signs VALUE with the key in the file KEY and writes it to TO.
    pub fn seal(&self, key: &Path, value: &impl Serialize, to: &Path) -> Res<()> {
        let body = serde_json::to_string(value).at("description")?;
        self.seal_text(key, body, to)
    }

    /// Signs the text in the signed file AT again with the key in the file KEY, byte for byte.
    pub fn seal_again(&self, key: &Path, at: &Path) -> Res<()> {
        let envelope: Envelope = files::read(at)?;
        self.seal_text(key, envelope.body, at)
    }

    /// Signs the text BODY as it is.
    pub fn seal_text(&self, key: &Path, body: String, to: &Path) -> Res<()> {
        let mut envelope = Envelope {
            signature: signature(&self.pair(key)?, &body),
            body,
            key: Some(self.key.clone()),
        };
        let mut sealed = serde_json::to_vec(&envelope).at("description")?;
        if sealed.len() as u64 > MAX_ENVELOPE {
            // The text has the room ahead of the name.
            envelope.key = None;
            sealed = serde_json::to_vec(&envelope).at("description")?;
        }
        if sealed.len() as u64 > MAX_ENVELOPE {
            return Err("its description is too long to ship; name fewer revisions".into());
        }
        files::write(to, &sealed, 0o600)
    }

    /// The bytes that VALUE takes in the channel once it is signed, where the name of the key gives way.
    pub fn sealed_length(value: &impl Serialize) -> Res<u64> {
        let body = serde_json::to_string(value).at("description")?;
        let signature = "0".repeat(128);
        let envelope = Envelope {
            body,
            signature,
            key: None,
        };
        let sealed = serde_json::to_vec(&envelope).at("description")?;
        Ok(sealed.len() as u64)
    }

    /// The signed text in the object NAME with the version that was read. WHAT names it in an error.
    pub fn signed<T: DeserializeOwned>(
        &self,
        name: &str,
        what: &str,
        scratch: &Path,
    ) -> Res<Option<(T, String)>> {
        match self.seen(name, what, scratch)? {
            Some((value, version)) => Ok(Some((value?, version))),
            None => Ok(None),
        }
    }

    /// The outer result reports retrieval errors. The inner result preserves the version even when `opened` fails.
    pub fn seen<T: DeserializeOwned>(
        &self,
        name: &str,
        what: &str,
        scratch: &Path,
    ) -> Res<Option<(Res<T>, String)>> {
        let file = scratch.join(name.replace('/', "."));
        let version = self.get(name, &file, MAX_ENVELOPE)?;
        Ok(version.map(|version| (self.opened(&file, what), version)))
    }

    /// The signed text of the object NAME byte for byte, with its version, for a reader that knows its sum.
    pub fn text(
        &self,
        name: &str,
        what: &str,
        scratch: &Path,
    ) -> Res<Option<(Res<String>, String)>> {
        let file = scratch.join(name.replace('/', "."));
        let version = self.get(name, &file, MAX_ENVELOPE)?;
        Ok(version.map(|version| (self.signed_text(&file, what), version)))
    }

    fn opened<T: DeserializeOwned>(&self, file: &Path, what: &str) -> Res<T> {
        serde_json::from_str(&self.signed_text(file, what)?).at(what)
    }

    fn signed_text(&self, file: &Path, what: &str) -> Res<String> {
        if file.metadata().at(file.display())?.len() > MAX_ENVELOPE {
            return Err(format!("{what} is no signed release"));
        }
        let envelope: Envelope = files::read(file)?;
        if !verifies(&self.key, &envelope.body, &envelope.signature) {
            return Err(format!("{what} is not signed by the publisher"));
        }
        Ok(envelope.body)
    }

    /// Another key than this channel's that signed the text which the last read of the object NAME left in SCRATCH, for this channel.
    pub fn other_signer(&self, name: &str, scratch: &Path) -> Option<String> {
        let envelope: Envelope = files::read(&scratch.join(name.replace('/', "."))).ok()?;
        let by = |key: &str| verifies(key, &envelope.body, &envelope.signature);
        let key = envelope
            .key
            .as_ref()
            .filter(|key| !by(&self.key) && by(key))?;
        let body: Value = serde_json::from_str(&envelope.body).ok()?;
        (body["source"] == *self.source).then(|| key.clone())
    }

    /// The newest release of KIT, its signature checked. SCRATCH holds the download.
    pub fn newest(&self, kit: &str, scratch: &Path) -> Res<Option<Parcel>> {
        let seen = self.parcel(kit, "latest", scratch)?;
        Ok(seen.map(|(parcel, _)| parcel))
    }

    /// The release that the head names.
    pub fn numbered(&self, kit: &str, named: &Named, scratch: &Path) -> Res<Parcel> {
        let object = format!("releases/{}", named.generation);
        match self.parcel(kit, &object, scratch)? {
            Some((parcel, _)) if parcel.release.digest == named.digest => Ok(parcel),
            _ => Err(format!(
                "{kit}: the channel lacks release {} as its head names it",
                named.generation
            )),
        }
    }

    pub fn parcel(&self, kit: &str, object: &str, scratch: &Path) -> Res<Option<(Parcel, String)>> {
        Ok(self.told(kit, object, scratch)?)
    }

    /// The record of release N of KIT, read once by a call. A read that failed fails for each later question of the same call, so two of them get one answer.
    pub fn record(&self, kit: &str, n: u64, scratch: &Path) -> Result<Option<Stood>, Miss> {
        let at = (kit.to_owned(), n);
        let records = || self.records.lock().unwrap_or_else(PoisonError::into_inner);
        let known = records().get(&at).cloned();
        if let Some(known) = known {
            return known.map(Some);
        }
        let name = format!("{kit}/releases/{n}.json");
        let read = match self.told(kit, &format!("releases/{n}"), scratch) {
            Ok(None) => return Ok(None),
            Ok(Some((parcel, _))) => Ok(Stood {
                overtaken: overtaken::noted(&parcel.from).is_some(),
                digest: parcel.release.digest,
                ready_at: parcel.release.ready_at,
            }),
            Err(Miss::Road(why)) if !why.contains(&name) => {
                Err(Miss::Road(format!("{}/{name}: {why}", self.source)))
            }
            Err(why) => Err(why),
        };
        records().insert(at, read.clone());
        read.map(Some)
    }

    pub fn tree_of(&self, kit: &str, n: u64, scratch: &Path) -> Result<Option<String>, Miss> {
        let own = self.record(kit, n, scratch)?;
        Ok(own.map(|own| own.digest))
    }

    /// OBJECT of KIT, as `parcel` gives it. The error tells a wrong object from a channel that did not answer.
    pub fn told(
        &self,
        kit: &str,
        object: &str,
        scratch: &Path,
    ) -> Result<Option<(Parcel, String)>, Miss> {
        let what = match object {
            "latest" => format!("{kit}: the newest release"),
            _ => format!("{kit}: {object}"),
        };
        let seen = self.seen::<Parcel>(&format!("{kit}/{object}.json"), &what, scratch)?;
        let Some((parcel, version)) = seen else {
            return Ok(None);
        };
        let parcel = parcel.map_err(Miss::Release)?;
        if parcel.release.kit != kit {
            return Err(Miss::Release(format!(
                "{kit}: the channel holds a release of another kit there"
            )));
        }
        if parcel.source != self.source {
            return Err(Miss::Release(format!(
                "{what} was signed for {}",
                parcel.source
            )));
        }
        // A writer of the channel can lay another signed release under this number.
        let holds = parcel.release.generation.to_string();
        let named = object.strip_prefix("releases/");
        if let Some(named) = named.filter(|named| *named != holds) {
            return Err(Miss::Release(format!(
                "{kit}: the channel lacks release {named} as its head names it: \
                 releases/{named} holds release {holds}"
            )));
        }
        Ok(Some((parcel, version)))
    }

    /// Signs PARCEL and lays it under the next free number. The answer is the signed file.
    pub fn number(&self, key: &Path, parcel: &mut Parcel, scratch: &Path) -> Res<PathBuf> {
        let kit = parcel.release.kit.clone();
        let file = scratch.join("numbered");
        loop {
            self.seal(key, parcel, &file).at(&kit)?;
            // A numbered object is made once and stays as the history. A number that an
            // interrupted call took is passed over.
            let numbered = format!("{kit}/releases/{}.json", parcel.release.generation);
            if self.put(&file, &numbered, When::Absent)? {
                return Ok(file);
            }
            parcel.release.generation += 1;
        }
    }

    /// Unpacks the parcel's tree below SCRATCH and returns its directory.
    pub fn unpack(&self, parcel: &Parcel, scratch: &Path) -> Result<PathBuf, Miss> {
        self.fetch(parcel, scratch)?.ok_or_else(|| {
            let kit = &parcel.release.kit;
            Miss::Road(format!(
                "{kit}: the channel lacks the archive of the newest release"
            ))
        })
    }

    /// The same, or None where the channel lacks the archive.
    pub fn fetch(&self, parcel: &Parcel, scratch: &Path) -> Result<Option<PathBuf>, Miss> {
        let kit = &parcel.release.kit;
        let file = scratch.join(format!("{kit}.archive"));
        let name = format!("{kit}/archives/{}.tar.zst", parcel.archive);
        if self.get(&name, &file, parcel.bytes)?.is_none() {
            return Ok(None);
        }
        let (_, sum) = sha256(File::open(&file).at(file.display())?).at(file.display())?;
        if sum != parcel.archive {
            return Err(Miss::Road(format!(
                "{kit}: the archive differs from the signed release"
            )));
        }
        let tree = scratch.join(format!("{kit}.{}.tree", parcel.release.generation));
        files::remove(&tree)?;
        files::directory(&tree)?;
        let unpacked = run(Command::new("tar")
            .args(["--zstd", "--no-same-owner", "--preserve-permissions", "-xf"])
            .arg(&file)
            .arg("-C")
            .arg(&tree));
        unpacked.map_err(|why| match broken(&file, scratch) {
            true => Miss::Release(format!("its archive does not unpack: {why}")),
            false => Miss::Road(why),
        })?;
        match bundle::digest(&tree) {
            Ok(digest) if digest == parcel.release.digest => {}
            Err(why) if why.kind() != ErrorKind::InvalidData => {
                return Err(Miss::Road(format!("{}: {why}", tree.display())));
            }
            other => {
                let why = other.map_or_else(
                    |why| format!("which no store takes: {why}"),
                    |digest| format!("with the digest {digest}"),
                );
                return Err(Miss::Release(format!(
                    "its archive holds another tree, {why}"
                )));
            }
        }
        fs::remove_file(&file).at(file.display())?;
        Ok(Some(tree))
    }

    /// Ships TREE as the next generation of KIT. The same tree again ships nothing new.
    /// Where a head is in force the release goes on trial at the first stage of PLAN. Without one it is every
    /// host's at once.
    pub fn ship(
        &self,
        key: &Path,
        wanted: Shipment<'_>,
        plan: &Plan,
        scratch: &Path,
    ) -> Res<(Release, String)> {
        let (kit, tree) = (wanted.kit, wanted.tree);
        // What a host would refuse ends here, ahead of the channel.
        admits(kit, wanted.contract, &wanted.checks)?;
        self.pair(key)?;
        let tree = &fs::canonicalize(tree).at(tree.display())?;
        let wanted = Shipment { tree, ..wanted };
        let digest = may_ship(tree, key, wanted.open)?;
        if wanted.candidate.is_some_and(|of| of.digest != digest) {
            return Err(format!("{kit}: its tree changed while it was checked"));
        }
        if plan.urgent.is_some() != plan.check.is_some() {
            return Err(format!(
                "{kit}: an urgent release, and no other, takes the check by two roles"
            ));
        }
        if plan
            .check
            .as_ref()
            .is_some_and(|check| check.tree != digest)
        {
            return Err(format!(
                "{kit}: its tree changed behind the check by two roles"
            ));
        }
        let since = match wanted.candidate {
            Some(of) => of.at.to_owned(),
            None => rfc3339(SystemTime::now()),
        };
        let last = match self.enter(key, &wanted, &digest, None, plan, scratch)? {
            Entered::Done(release, word) | Entered::Stood(release, word) => {
                return Ok((release, word))
            }
            Entered::Send(last) => last,
        };
        let file = scratch.join(format!("{kit}.sent"));
        pack(tree, &file)?;
        let (_, archive) = sha256(File::open(&file).at("archive")?).at("archive")?;
        if let Some(note) = wanted.note {
            files::write(note, archive.as_bytes(), 0o600)?;
        }
        let shipped = self.send(
            key,
            &wanted,
            (&digest, &since),
            (&file, &archive),
            last,
            plan,
            scratch,
        );
        // A pass of the gate ships many kits from one place.
        files::remove(&file)?;
        shipped.map_err(|why| {
            if wanted.note.is_some() {
                return why;
            }
            match self.cleanse(key, kit, (&digest, &since), (&archive, false), scratch) {
                Ok(Some(word)) => format!("{kit}: {word}"),
                Ok(None) => why,
                Err(other) => format!("{why}. Its archive can still lie in the channel: {other}"),
            }
        })
    }

    /// Lays the archive in FILE and signs its release behind that. LAST is the last release so far.
    #[allow(clippy::too_many_arguments)]
    fn send(
        &self,
        key: &Path,
        wanted: &Shipment<'_>,
        (digest, since): (&str, &str),
        (file, archive): (&Path, &str),
        mut last: u64,
        plan: &Plan,
        scratch: &Path,
    ) -> Res<(Release, String)> {
        let kit = wanted.kit;
        let bytes = file.metadata().at("archive")?.len();
        // A `withdraw` can take the archive away ahead of the signature, so it goes up again then.
        for _ in 0..3 {
            let (known, word) = self.known(key, kit, (digest, since), last, scratch)?;
            if let Some(word) = word {
                return Err(format!("{kit}: {word}"));
            }
            let name = format!("{kit}/archives/{archive}.tar.zst");
            self.put(file, &name, When::Always)?;
            if let Some(why) = wanted.again.and_then(|again| again()) {
                return Err(format!("{kit}: {why}"));
            }
            let sent = Sent {
                archive: archive.to_owned(),
                bytes,
                known,
                since: since.to_owned(),
            };
            match self.enter(key, wanted, digest, Some(sent), plan, scratch)? {
                Entered::Done(release, word) => return Ok((release, word)),
                Entered::Stood(release, word) => {
                    // Another call shipped the tree meanwhile. Its archive can differ in a mode, and then nothing reads this one. The
                    // gate has a note of it and removes it itself.
                    if wanted.note.is_none() {
                        let _ = self.cleanse(key, kit, (digest, since), (archive, false), scratch);
                    }
                    return Ok((release, word));
                }
                Entered::Send(now) => last = now,
            }
        }
        Err(format!(
            "{kit}: the archive of this tree went from the channel again and again"
        ))
    }

    /// Each of the releases OF that has the tree DIGEST. With KEY a release is passed over where a listing shows it in the version that an
    /// earlier look read with another tree. Without KEY each one is read.
    fn twins(
        &self,
        key: Option<&Path>,
        kit: &str,
        digest: &str,
        of: impl IntoIterator<Item = u64>,
        scratch: &Path,
    ) -> Res<Vec<Parcel>> {
        let mut of: Vec<_> = of.into_iter().collect();
        if let Some(key) = key {
            let still = self.still(kit, digest, trees::of(self, key, kit), &of);
            of.retain(|n| {
                let read = still.get(n).is_none_or(|(_, tree)| tree == digest);
                if !read {
                    // An earlier look of this pass can have left another version of it, which would answer for its signer.
                    let _ = fs::remove_file(scratch.join(format!("{kit}.releases.{n}.json")));
                }
                read
            });
        }
        let one = |n: &u64| {
            let name = format!("{kit}/releases/{n}.json");
            // No host takes a record that the present key has not signed.
            let seen = self.seen::<Parcel>(&name, &name, scratch)?;
            Ok(seen.and_then(|(parcel, version)| Some((*n, version, parcel.ok()?))))
        };
        let read = eight(&of, one);
        if let Some(key) = key {
            // A record that stands in the place of another one is read at each look.
            let own = |(n, _, parcel): &&(u64, String, Parcel)| parcel.stands_at(self, kit, *n);
            let own = read.iter().flatten().flatten().filter(own);
            let tree = |(n, version, parcel): &(u64, String, Parcel)| {
                (*n, (version.clone(), parcel.release.digest.clone()))
            };
            trees::keep(self, key, kit, own.map(tree).collect());
        }
        let mut twins = Vec::new();
        for read in read {
            twins.extend(read?.map(|(_, _, parcel)| parcel));
        }
        twins.retain(|twin| twin.release.digest == digest);
        Ok(twins)
    }

    /// Those of KNOWN whose version stands in the channel now, by one listing. A listing takes a call for each thousand releases. So the
    /// answer is empty where it would save a look for DIGEST at the releases OF no more calls than that, and also where it fails.
    pub fn still(&self, kit: &str, digest: &str, mut known: Trees, of: &[u64]) -> Trees {
        let other = |n: &&u64| known.get(n).is_some_and(|(_, tree)| tree != digest);
        let saves = of.iter().filter(other).count() > of.len() / 1000 + 1;
        let Some((bucket, prefix)) = self.bucket().filter(|_| saves) else {
            return Trees::new();
        };
        let below = format!("{prefix}/{kit}/releases/");
        let shown = self.listing(bucket, &["--prefix", &below], "Contents", of.len() + MOST);
        let shown = shown.unwrap_or_default();
        let version = |object: &Value| {
            let name = object["Key"].as_str()?.strip_prefix(&below)?;
            Some((name.to_owned(), object["ETag"].as_str()?.to_owned()))
        };
        let shown: BTreeMap<_, _> = shown.iter().filter_map(version).collect();
        known.retain(|n, (version, _)| shown.get(&format!("{n}.json")) == Some(version));
        known
    }

    /// Ends with a fault where another publisher signed one of the releases OF, which the last read left in SCRATCH. `rotate` signs the releases
    /// that the head names first and the head last, so for a while they alone show that this machine was replaced. Earlier ones can stay under a
    /// stolen key for good.
    fn all_mine(
        &self,
        key: &Path,
        kit: &str,
        of: impl IntoIterator<Item = u64>,
        scratch: &Path,
    ) -> Res<()> {
        let replaced = head::before(self, key);
        for n in of {
            let other = self.other_signer(&format!("{kit}/releases/{n}.json"), scratch);
            if let Some(other) = other.filter(|other| !replaced.contains(other)) {
                return Err(format!(
                    "the key {} signed release {n} of {kit}, so another publisher works in this channel, and this call deletes no archive",
                    crate::rotate::short(&other)
                ));
            }
        }
        Ok(())
    }

    /// Lays the publisher's copy of the head where the channel does not show it.
    pub fn show(&self, key: &Path, scratch: &Path) -> Res<()> {
        let _turn = turn(key)?;
        let (head, over) = head::current(self, key, scratch)?;
        match head.filter(|head| !head::shows(self, head, scratch)) {
            Some(mut head) => head::sign(self, key, &mut head, over, scratch),
            None => Ok(()),
        }
    }

    /// The numbers behind LAST that have a release. A call that was cut off ahead of the head leaves one.
    pub fn beyond(&self, kit: &str, last: u64, scratch: &Path) -> Res<Vec<u64>> {
        let mut past = Vec::new();
        for n in last + 1.. {
            let name = format!("{kit}/releases/{n}.json");
            if matches!(self.version(&name, scratch)?, When::Absent) {
                break;
            }
            past.push(n);
        }
        Ok(past)
    }

    /// The releases that have the tree DIGEST, where LAST is the last one, and the word of a `withdraw` from SINCE on.
    pub fn known(
        &self,
        key: &Path,
        kit: &str,
        (digest, since): (&str, &str),
        last: u64,
        scratch: &Path,
    ) -> Res<(Known<'_>, Option<String>)> {
        let past = self.beyond(kit, last, scratch)?;
        let all = (1..=last).chain(past.iter().copied());
        let twins = self.twins(Some(key), kit, digest, all, scratch)?;
        let word = withdrawn(&twins, since);
        let twins = twins.iter().map(|twin| twin.release.generation).collect();
        Ok((
            Known {
                channel: self,
                last,
                twins,
                past,
            },
            word,
        ))
    }

    /// Takes ARCHIVE of the tree DIGEST out of the channel, which a call that failed can have laid there, where no release has it
    /// in use. The answer is the word of a `withdraw` from SINCE on, and then each archive of that tree is gone. CERTAIN says
    /// that a delete which fails is an error, also without such a word here.
    pub fn cleanse(
        &self,
        key: &Path,
        kit: &str,
        (digest, since): (&str, &str),
        (archive, certain): (&str, bool),
        scratch: &Path,
    ) -> Res<Option<String>> {
        let (head, _) = head::current(self, key, scratch)?;
        let row = head.as_ref().and_then(|head| head.kits.get(kit));
        let latest = self.seen::<Parcel>(&format!("{kit}/latest.json"), kit, scratch)?;
        let latest = latest.and_then(|(parcel, _)| Some(parcel.ok()?.release.generation));
        let last = row
            .and_then(|row| row.last().0)
            .max(latest)
            .unwrap_or_default();
        let named = row.into_iter().flat_map(|row| {
            let trials = row.trials().map(|staged| &staged.release);
            row.stands
                .iter()
                .chain(trials)
                .chain(row.sealed().map(|sealed| &sealed.release))
                .map(|named| named.generation)
        });
        let named: Vec<_> = named.collect();
        let mut own = self.twins(Some(key), kit, digest, 1..=last, scratch)?;
        self.all_mine(key, kit, named.iter().copied(), scratch)?;
        // The reads above take long and hold up no `stop`. What can have changed since is read again.
        let _turn = turn(key)?;
        // A change of the key signs each release anew, and this key then finds none in use.
        head::current(self, key, scratch)?;
        let mut again: Vec<_> = own.iter().map(|twin| twin.release.generation).collect();
        again.extend(self.beyond(kit, last, scratch)?);
        own = self.twins(None, kit, digest, again.iter().copied(), scratch)?;
        self.all_mine(key, kit, named.into_iter().chain(again), scratch)?;
        let word = withdrawn(&own, since);
        let used: BTreeSet<_> = (own.iter())
            .filter(|twin| twin.withdrawn.is_none())
            .map(|twin| twin.archive.as_str())
            .collect();
        let named = own.iter().filter(|_| word.is_some());
        let named = named.map(|twin| twin.archive.as_str()).chain([archive]);
        for sum in named.collect::<BTreeSet<_>>().difference(&used) {
            let gone = self.purge(&format!("{kit}/archives/{sum}.tar.zst"));
            // Without a withdrawal it is an object that nothing reads.
            if word.is_some() || certain {
                gone?;
            }
        }
        Ok(word)
    }

    /// Ships the tree of WANTED with its archive SENT. Without an archive the answer asks for it. A stop, a freeze and an `advance`
    /// have their turn meanwhile, so each call reads the head again.
    fn enter(
        &self,
        key: &Path,
        wanted: &Shipment<'_>,
        digest: &str,
        sent: Option<Sent<'_>>,
        plan: &Plan,
        scratch: &Path,
    ) -> Res<Entered> {
        let (kit, contract, checks) = (wanted.kit, wanted.contract, &wanted.checks);
        let holds = &wanted.holds;
        let _turn = turn(key)?;
        let (mut head, over) = head::current(self, key, scratch)?;
        if let Some(why) = direct::refusal(self, head.as_ref(), kit, scratch)? {
            return Err(why);
        }
        // Where the head names the kit, its newest release is of no concern here.
        let latest = match head.as_ref().is_some_and(|h| h.kits.contains_key(kit)) {
            true => Ok(None),
            false => self.parcel(kit, "latest", scratch),
        };
        let when = When::over(&latest);
        let latest = latest?.map(|(parcel, _)| parcel);
        let frozen = head.as_ref().and_then(|head| {
            head.harmful(kit, digest)
                .or_else(|| head.refusal(kit, "ship"))
        });
        let named = head.as_ref().is_none_or(|h| h.kits.contains_key(kit));
        let row = head.as_mut().map(|head| {
            // A kit that the head does not name yet stands at its newest release.
            let stands = latest.as_ref().map(|p| Named::of(&p.release));
            let row = head.kits.entry(kit.to_owned()).or_default();
            row.stands = row.stands.take().or(stands);
            row
        });
        if row.is_some() == plan.stages.is_empty() {
            return Err(format!(
                "{kit}: the channel's head changed meanwhile, or the channel lost it and `advance` lays it again. \
                 Ship this one behind that"
            ));
        }
        if let Some(why) = frozen {
            return Err(format!("{kit}: {why}"));
        }
        let latest_of = latest.as_ref().map(|parcel| Named::of(&parcel.release));
        // The last one that any host was given, a stopped one among them.
        let (given, stopped) = row.as_ref().map_or((None, false), |row| row.last());
        let read = |n: u64| -> Res<Option<Parcel>> {
            let seen = self.parcel(kit, &format!("releases/{n}"), scratch)?;
            Ok(seen.map(|(parcel, _)| parcel))
        };
        let newest = match given {
            Some(n) => read(n)?,
            None => latest,
        };
        if let Some(why) = wanted.candidate.and_then(|of| {
            overtaken(row.as_deref(), newest.as_ref(), of, |last| {
                last.carries(digest, contract, checks)
            })
        }) {
            return Err(format!("{kit}: {why}"));
        }
        let first = given.filter(|_| row.as_ref().is_some_and(|row| row.stands.is_none()));
        let trap = first.map_or(String::new(), |n| {
            let trials = row.iter().flat_map(|row| row.trials());
            match trials.last().map(|staged| staged.release.generation) {
                Some(n) => format!(
                    " (release {n} has not stood yet, so a stop of this release leads back to it where it runs, and \
                     nowhere at another host)"
                ),
                None => format!(
                    " (release {n} has not stood yet, so a stop of this release leads back to what a host ran ahead of \
                     it, and nowhere at another host)"
                ),
            }
        });
        let last = newest.as_ref().map(|p| p.release.clone());
        // The one on trial can be earlier than the last one that was stopped.
        let staged = row.as_ref().and_then(|row| row.staged.clone());
        let same = match staged.as_ref().filter(|_| stopped) {
            Some(staged) => read(staged.release.generation)?,
            None => newest.filter(|_| !stopped),
        };
        if let Some(parcel) = &same {
            let last = &parcel.release;
            let some = staged.as_ref();
            let some = some.is_some_and(|staged| !staged.hosts.contains(ALL));
            let widens = plan.urgent.is_some() && some;
            let same = last.carries(digest, contract, checks) && parcel.withdrawn.is_none();
            if same && !widens && holds.is_subset(&parcel.holds) {
                let word = match &staged {
                    Some(staged) => format!("already on trial at {}", head::names(&staged.hosts)),
                    None => "already the newest".into(),
                };
                // A host takes a kit only where the signed head names it.
                let shown = |head: &Head| named && head::shows(self, head, scratch);
                if let Some(head) = head.as_mut().filter(|head| !shown(head)) {
                    if !named {
                        head::room(head).at(kit)?;
                    }
                    head::sign(self, key, head, over, scratch)?;
                }
                return Ok(Entered::Stood(last.clone(), word));
            }
        }
        // A stop, a trial or a release that stands since the two roles looked makes their results void.
        if let Some(check) = &plan.check {
            let known = Row {
                stands: latest_of,
                ..Row::default()
            };
            let line = row.as_deref().unwrap_or(&known).state(&self.source);
            check.passed.covers(&check.act, &line).at(kit)?;
        }
        if let Some(last) = &last {
            if let Some(lost) = last.checks.difference(checks).next() {
                return Err(format!(
                    "{kit}: release {} has the check {lost}, and each later one must keep it. Where nothing is to be \
                     asked by that name any more, keep {lost} among the checks and give the tree a program \
                     .kit/checks/{lost} that ends at 0",
                    last.generation
                ));
            }
        }
        let release = Release {
            kit: kit.to_owned(),
            contract: contract.to_owned(),
            // A host counts upward alone, also where the channel has lost the last one.
            generation: last.map(|l| l.generation).max(given).map_or(1, |n| n + 1),
            digest: digest.to_owned(),
            ready_at: rfc3339(SystemTime::now()),
            checks: checks.clone(),
            more: BTreeMap::new(),
        };
        // Every host would refuse what its store does not take, and a later release keeps these checks. A host
        // counts in larger numbers than the channel.
        let mut widest = release.clone();
        widest.generation = u64::MAX;
        admitted(&widest)?;
        let staged = |release: &Release| {
            let (hosts, then) = plan.stages.split_first()?;
            Some(Staged {
                release: Named::of(release),
                hosts: hosts.clone(),
                then: then.to_vec(),
                since: release.ready_at.clone(),
                uses: plan.uses,
                rest: plan.rest,
            })
        };
        if let (Some(mut full), Some(staged)) = (head.clone(), staged(&widest)) {
            full.kits.entry(kit.to_owned()).or_default().enter(staged);
            head::room(&full).at(kit)?;
        }
        let last = release.generation - 1;
        let Some(sent) = sent else {
            return Ok(Entered::Send(last));
        };
        // One turn covers each channel of the key, so no other call of the publisher comes between this and the signature.
        if let Some(word) = sent.known.word(wanted, (digest, &sent.since), scratch)? {
            return Err(format!("{kit}: {word}"));
        }
        for known in wanted
            .beside
            .iter()
            .filter(|known| known.channel.source != self.source)
        {
            if let Some(why) = known.against(key, wanted, (digest, &sent.since), scratch)? {
                return Err(format!("{kit}: {why}"));
            }
        }
        if let Some(why) = wanted.still.and_then(|still| still()) {
            return Err(format!("{kit}: {why}"));
        }
        if sent.known.last != last {
            return Err(format!(
                "{kit}: release {last} was shipped while this one went up. Ship it again where it is still the right one"
            ));
        }
        let archive = format!("{kit}/archives/{}.tar.zst", sent.archive);
        if matches!(self.version(&archive, scratch)?, When::Absent) {
            return Ok(Entered::Send(last));
        }
        let mut parcel = Parcel {
            release,
            archive: sent.archive,
            bytes: sent.bytes,
            source: self.source.clone(),
            from: wanted.from.to_owned(),
            urgent: plan.urgent.clone(),
            holds: holds.clone(),
            withdrawn: None,
            candidate: wanted.candidate.map(|of| Handed {
                name: of.name.to_owned(),
                at: of.at.to_owned(),
            }),
            more: BTreeMap::new(),
        };
        let file = self.number(key, &mut parcel, scratch)?;
        let release = parcel.release;
        if let (Some(why), Some(check)) = (&plan.urgent, &plan.check) {
            let name = check.passed.lay(self, key, scratch).at(kit)?;
            urgent::log(self, key, &release, (why, &name), scratch)?;
        }
        if let (Some(head), Some(staged)) = (&mut head, staged(&release)) {
            let word = format!("on trial at {}{trap}", head::names(&staged.hosts));
            head.kits.entry(kit.to_owned()).or_default().enter(staged);
            head::sign(self, key, head, over, scratch)?;
            return Ok(Entered::Done(release, word));
        }
        let taken = self.put(&file, &format!("{kit}/latest.json"), when)?;
        // Read back what the hosts read, so a wrong key ends here and not on every host.
        match self.newest(kit, scratch)? {
            Some(seen) if seen.release == release => Ok(Entered::Done(release, "shipped".into())),
            _ if !taken => Err(format!(
                "{kit}: another call changed the newest release meanwhile. Ship this one again"
            )),
            _ => Err(format!(
                "{kit}: the channel does not show this release as its newest"
            )),
        }
    }

    /// Lays a campaign's own revision for the publisher. No host takes it from there.
    pub fn send_revision(
        &self,
        host: &str,
        name: &str,
        digest: &str,
        tree: &Path,
        scratch: &Path,
    ) -> Res<()> {
        let archive = scratch.join("revision.archive");
        pack(tree, &archive)?;
        let sent = self.put(
            &archive,
            &format!("revisions/{host}.{name}/{digest}.tar.zst"),
            When::Always,
        );
        fs::remove_file(&archive).at("archive")?;
        sent.map(|_| ())
    }

    /// What a withdrawal of RELEASE takes out of this channel. It writes nothing. None: the channel has no such release.
    pub fn withdrawal(
        &self,
        key: &Path,
        kit: &str,
        release: u64,
        why: &str,
        scratch: &Path,
    ) -> Res<Option<Withdrawal>> {
        // A second call can find all that it would sign done, and it still deletes.
        self.pair(key)?;
        // The publisher's own copy of the head can be a later one than the channel shows.
        let (head, _) = head::current(self, key, scratch)?;
        let object = format!("releases/{release}");
        let Some((parcel, version)) = self.parcel(kit, &object, scratch)? else {
            return Ok(None);
        };
        let latest = self.parcel(kit, "latest", scratch)?;
        let row = head.as_ref().and_then(|head| head.kits.get(kit));
        let archive_of = |named: &Named| self.numbered(kit, named, scratch).map(|p| p.archive);
        for staged in row.iter().flat_map(|row| row.trials()) {
            if archive_of(&staged.release)? == parcel.archive {
                return Err(format!(
                    "{kit}: release {} is on trial with this archive. `stop` it first",
                    staged.release.generation
                ));
            }
        }
        if let Some(sealed) = row.and_then(Row::sealed) {
            if archive_of(&sealed.release)? == parcel.archive {
                return Err(format!(
                    "{kit}: release {} has this archive, and each host installs it. `stop` it first",
                    sealed.release.generation
                ));
            }
        }
        let current = match row.map(|row| row.stands.as_ref()) {
            Some(stands) => stands.map(archive_of).transpose()?,
            None => latest.as_ref().map(|(parcel, _)| parcel.archive.clone()),
        };
        let mut said = format!("{kit}: release {release} is withdrawn");
        if current.as_ref() == Some(&parcel.archive) {
            said += ". It is what the hosts take now, so one that lacks it takes nothing until a later release stands";
        }
        let gone = Withdrawn {
            at: rfc3339(SystemTime::now()),
            why: why.chars().take(500).collect(),
        };
        // A stop signs an earlier release again, and a tree can ship under another contract. Each such release has this
        // archive too.
        let sum = parcel.archive.clone();
        let mut records = vec![(object, parcel, version)];
        let last = latest
            .as_ref()
            .map_or(0, |(parcel, _)| parcel.release.generation);
        for n in (1..).filter(|n| *n != release) {
            let object = format!("releases/{n}");
            let what = format!("{kit}: {object}");
            let seen = self.seen::<Parcel>(&format!("{kit}/{object}.json"), &what, scratch)?;
            match seen
                .map(|(parcel, version)| parcel.map(|parcel| (parcel, version)))
                .transpose()
            {
                Ok(Some((parcel, version)))
                    if parcel.archive == sum && parcel.release.generation == n =>
                {
                    if parcel.withdrawn.is_none() {
                        said += &format!(". Release {n} has the same archive and is withdrawn too");
                    }
                    records.push((object, parcel, version));
                }
                Ok(None) if n > last.max(release) => break,
                Ok(_) => {}
                // No host takes a record that the present key has not signed.
                Err(why) => said += &format!(". {why}"),
            }
        }
        // The numbers in a head go up, so a release behind the last one that this head gives was in none. A channel without a head gives each
        // release to its hosts at once.
        let known = Row {
            stands: latest
                .as_ref()
                .map(|(parcel, _)| Named::of(&parcel.release)),
            ..Row::default()
        };
        let row = row.unwrap_or(&known);
        let given = row.names().into_iter().map(|(n, _)| n).max();
        let given = given.filter(|_| head.is_some());
        // A call that was cut off marked some of them. The text names those too, so that its results hold for the rest. Where each one is
        // marked, both roles have passed it and the archive alone is left.
        let open = (records.iter()).any(|(_, parcel, _)| parcel.withdrawn.is_none());
        let named = records.iter().map(|(_, parcel, _)| parcel);
        let named = named.filter(|parcel| {
            let n = parcel.release.generation;
            open && (head.is_none() || given.is_some_and(|given| n <= given))
        });
        let mut named: Vec<_> = named.map(|parcel| parcel.release.generation).collect();
        named.sort_unstable();
        let named: Vec<_> = named.iter().map(u64::to_string).collect();
        let line = (!named.is_empty()).then(|| {
            let (state, named) = (row.state(&self.source), named.join(", release "));
            format!("{state}. A head can have named release {named}, and its tree is gone for good then")
        });
        // A host of a channel without a head reads the newest release alone.
        let latest = latest.filter(|(parcel, _)| parcel.archive == sum);
        records.extend(latest.map(|(parcel, version)| ("latest".to_owned(), parcel, version)));
        Ok(Some(Withdrawal {
            archive: format!("{kit}/archives/{sum}.tar.zst"),
            gone,
            records,
            said,
            line,
        }))
    }

    /// Signs the reason into each record of WITHDRAWAL and then takes its archive out of the channel. A call that was cut off in between
    /// is run again.
    pub fn withdraw(
        &self,
        key: &Path,
        kit: &str,
        withdrawal: Withdrawal,
        passed: Option<&Passed>,
        scratch: &Path,
    ) -> Res<String> {
        let Withdrawal {
            archive,
            gone,
            records,
            said,
            line,
        } = withdrawal;
        if let Some(passed) = passed.filter(|_| line.is_some()) {
            passed.lay(self, key, scratch)?;
        }
        for (object, mut parcel, version) in records.into_iter().rev() {
            if parcel.withdrawn.is_some() {
                continue;
            }
            parcel.withdrawn = Some(gone.clone());
            let file = scratch.join("withdrawn");
            self.seal(key, &parcel, &file).at(kit)?;
            if !self.put(&file, &format!("{kit}/{object}.json"), When::Still(version))? {
                return Err(format!("{kit}: {object} has changed meanwhile"));
            }
        }
        self.purge(&archive)?;
        Ok(said)
    }

    /// Deletes the object NAME, in a bucket each version of it as well.
    fn purge(&self, name: &str) -> Res<()> {
        let Some((bucket, prefix)) = self.bucket() else {
            let place = Path::new(&self.source).join(name);
            // A write that was cut off ahead of its rename left the bytes under a name of its own.
            let own = |of: &str| place.file_name().is_some_and(|name| name == of);
            files::clear(files::directory_of(&place), 0, &own);
            return files::remove(&place);
        };
        let key = format!("{prefix}/{name}");
        let versions = || -> Res<Vec<String>> {
            let mut words = vec!["s3api", "list-object-versions", "--bucket", bucket];
            words.extend(["--prefix", &key, "--output", "json"]);
            let said = self.aws(&words)?;
            // A prefix without any version can give no text at all.
            let said: Value = match said.trim_ascii() {
                [] => Value::Null,
                said => serde_json::from_slice(said).at(name)?,
            };
            let all = ["Versions", "DeleteMarkers"].map(|kind| said[kind].as_array().cloned());
            let all = all.into_iter().flatten().flatten();
            let own = all.filter(|version| version["Key"] == *key);
            Ok(own
                .filter_map(|version| version["VersionId"].as_str().map(str::to_owned))
                .collect())
        };
        for version in versions()? {
            let mut words = vec!["s3api", "delete-object", "--bucket", bucket, "--key", &key];
            words.extend(["--version-id", &version]);
            self.aws(&words)?;
        }
        match versions()?.len() {
            0 => Ok(()),
            left => Err(format!("{name}: {left} versions of it are still there")),
        }
    }

    /// Lays a host's own report, which is read by people and starts nothing.
    pub fn report(&self, host: &str, file: &Path) -> Res<()> {
        self.put(file, &format!("hosts/{host}.json"), When::Always)
            .map(|_| ())
    }

    /// `forget` replaces the latest report for `host` with a removal mark that retains the last known joins. Setting `gone` marks the
    /// removal as permanent. `Ok(None)` indicates a missing host report.
    pub fn forget(
        &self,
        key: &Path,
        (host, gone): (&str, bool),
        why: &str,
        scratch: &Path,
    ) -> Res<Option<String>> {
        self.pair(key)?;
        let name = format!("{host}.json");
        if !self.names("hosts", "")?.contains(&name) {
            return Ok(None);
        }
        let (object, file) = (format!("hosts/{name}"), scratch.join("forget.json"));
        let Some(version) = self.get(&object, &file, MAX_REPORT)? else {
            return Ok(None);
        };
        let last: serde_json::Value = files::read(&file).unwrap_or_default();
        let more = gone && last["gone"] != true && last["forgotten"].is_string();
        if let Some(at) = last["removed"].as_str().filter(|_| !more) {
            return Ok(Some(format!("{host} is gone since {at}")));
        }
        let recent = |at: &&str| {
            // A host whose clock is ahead writes a time that is still to come.
            let apart = |at: SystemTime| at.elapsed().unwrap_or_else(|ahead| ahead.duration());
            parse_rfc3339(at).is_some_and(|at| apart(at) < QUIET)
        };
        if let Some(at) = last["at"].as_str().filter(|at| !more && recent(at)) {
            return Err(format!(
                "{host} still reports, last at {at}. `remove` its store there, or call again once no report came for \
                 {} minutes",
                QUIET.as_secs() / 60
            ));
        }
        let now = rfc3339(SystemTime::now());
        let mut mark =
            serde_json::json!({"host": host, "at": now, "removed": now, "forgotten": why});
        // Upgrading a `forgotten` mark preserves the original report time (`last`) and joins (`joins`).
        if more {
            for name in ["last", "joins"] {
                mark[name] = last[name].clone();
            }
        } else {
            let kept = self.last(host).unwrap_or_default();
            let joins = head::joins_of(&last).or_else(|| head::joins_of(&kept));
            mark["last"] = last["at"].clone();
            mark["joins"] = serde_json::json!(joins);
        }
        if gone {
            mark["gone"] = true.into();
        }
        files::save(&file, &mark)?;
        match self.put(&file, &object, When::Still(version))? {
            true if gone => Ok(Some(format!("{host} counts as gone for good"))),
            true => Ok(Some(format!("{host} is forgotten"))),
            false => Err(format!("{host} has reported meanwhile")),
        }
    }

    pub fn names(&self, place: &str, after: &str) -> Res<Vec<String>> {
        let mut names = self.listed(place, after)?;
        if names.len() > MOST {
            return Err(format!(
                "the channel has more than {MOST} objects under {place}/"
            ));
        }
        names.sort();
        Ok(names)
    }

    fn listed(&self, place: &str, after: &str) -> Res<Vec<String>> {
        let Some((bucket, prefix)) = self.bucket() else {
            let dir = Path::new(&self.source).join(place);
            let mut names = Vec::new();
            for name in entries(&dir, Path::new(&self.source))? {
                let name = name?.file_name().to_string_lossy().into_owned();
                // A writer that was killed leaves its unfinished copy here under another ending.
                if name.ends_with(".json") && name.as_str() > after {
                    names.push(name);
                }
            }
            return Ok(names);
        };
        let below = format!("{prefix}/{place}/");
        let start = format!("{below}{after}");
        let mut words = vec!["--prefix", &below];
        if !after.is_empty() {
            words.extend(["--start-after", &start]);
        }
        let all = self.listing(bucket, &words, "Contents", MOST)?;
        let name = |object: &Value| {
            let name = object["Key"].as_str()?.strip_prefix(&below)?;
            // A place can have an object of its own name, which is no report.
            (!name.is_empty()).then(|| name.to_owned())
        };
        Ok(all.iter().filter_map(name).collect())
    }

    fn listing(&self, bucket: &str, words: &[&str], kind: &str, most: usize) -> Res<Vec<Value>> {
        let (mut rows, mut token) = (Vec::new(), None::<String>);
        loop {
            let mut call = vec!["s3api", "list-objects-v2", "--bucket", bucket];
            call.extend(words);
            call.extend(["--no-paginate", "--output", "json"]);
            if let Some(token) = &token {
                call.extend(["--continuation-token", token]);
            }
            let what = || format!("the listing of {}", words.join(" "));
            let said: Value = serde_json::from_slice(&self.aws(&call)?).at(what())?;
            let count = |kind: &str| said[kind].as_array().map_or(0, Vec::len) as u64;
            let whole = said["KeyCount"] == count("Contents") + count("CommonPrefixes");
            let next = said["NextContinuationToken"].as_str().map(str::to_owned);
            rows.extend(said[kind].as_array().into_iter().flatten().cloned());
            if rows.len() > most {
                return Err(format!("{} has more than {most} rows", what()));
            }
            match (said["IsTruncated"].as_bool(), next) {
                (Some(false), _) if whole => return Ok(rows),
                (Some(true), Some(next)) if whole && token.as_ref() != Some(&next) => {
                    token = Some(next);
                }
                _ => return Err(format!("{} broke off", what())),
            }
        }
    }

    /// The places below the channel that can hold a kit.
    pub fn kits(&self) -> Res<BTreeSet<String>> {
        let named = |name: &String| check_id("kit", name).is_ok();
        let kits: BTreeSet<_> = match self.bucket() {
            None => {
                let source = Path::new(&self.source);
                let all = entries(source, source)?.collect::<Res<Vec<_>>>()?;
                let all = all.iter().filter(|entry| entry.path().is_dir());
                let all = all.map(|entry| entry.file_name().to_string_lossy().into_owned());
                all.filter(named).collect()
            }
            Some((bucket, prefix)) => {
                let below = format!("{prefix}/");
                let words = ["--prefix", &below, "--delimiter", "/"];
                let all = self.listing(bucket, &words, "CommonPrefixes", MOST)?;
                let name = |place: &Value| {
                    let name = place["Prefix"].as_str()?.strip_prefix(&below)?;
                    Some(name.trim_end_matches('/').to_owned())
                };
                all.iter().filter_map(name).filter(named).collect()
            }
        };
        if kits.len() > MOST {
            return Err(format!("the channel has more than {MOST} places of a kit"));
        }
        Ok(kits)
    }

    /// The file with the last whole report of HOST, which is the name of an object of the channel.
    fn kept(&self, host: &str) -> Option<PathBuf> {
        let file = self.file.as_ref()?;
        let name = file.file_name()?.to_string_lossy();
        let plain = !host.is_empty() && !host.contains('/') && !host.starts_with('.');
        plain.then(|| file.with_file_name(format!("{name}.reports/{host}.json")))
    }

    /// The last whole report of HOST that `keep` laid. One that does not read, or that is of another host, says no more than none.
    pub fn last(&self, host: &str) -> Option<Value> {
        let last: Option<Value> = files::optional(&self.kept(host)?).ok().flatten();
        last.filter(|last| head::host_of(last) == host)
    }

    /// Whether HOST has a copy here, one that does not read too.
    pub fn copied(&self, host: &str) -> bool {
        self.kept(host)
            .is_some_and(|file| file.symlink_metadata().is_ok())
    }

    /// Keeps REPORT as the last whole one of HOST. The caller has the turn of `keeping`.
    pub fn keep(&self, host: &str, report: &Value) -> Res<()> {
        self.kept(host)
            .map_or(Ok(()), |file| files::save(&file, report))
    }

    /// The turn of the kept reports. None: this channel has no file of its own.
    pub fn keeping(&self) -> Res<Option<File>> {
        let Some(all) = self.kept("all") else {
            return Ok(None);
        };
        let dir = files::directory_of(&all);
        files::directory(dir)?;
        let turn = File::options()
            .append(true)
            .create(true)
            .open(dir.join(".turn"))
            .at(dir.display())?;
        turn.lock().at(dir.display())?;
        Ok(Some(turn))
    }

    /// Whether each host of an earlier look has its copy, so that one without a copy is new.
    pub fn has_all(&self) -> bool {
        self.kept("all")
            .is_some_and(|file| file.with_file_name(".began").exists())
    }

    /// Each host with a copy here, and the time from which on every look leaves one. None: nothing tells which hosts an earlier look read.
    pub fn copies(&self) -> Option<(Vec<String>, SystemTime)> {
        let began = self.kept("all")?.with_file_name(".began");
        // A head says a time to the millisecond, and the call that made this file can have written one in the same.
        let since = parse_rfc3339(&rfc3339(began.metadata().ok()?.modified().ok()?))?;
        let all = fs::read_dir(files::directory_of(&began)).ok()?;
        let names = all.map(|file| Some(file.ok()?.file_name().to_string_lossy().into_owned()));
        let names = names.collect::<Option<Vec<_>>>()?;
        let hosts = names.iter().filter_map(|name| name.strip_suffix(".json"));
        Some((hosts.map(str::to_owned).collect(), since))
    }

    pub fn keeps_all(&self) -> Res<()> {
        match self.kept("all") {
            Some(file) if !self.has_all() => files::save(&file.with_file_name(".began"), &true),
            _ => Ok(()),
        }
    }

    /// Every host's last report behind its name. Each host can write there, so their number and the length of each are bounded.
    pub fn reports(&self, scratch: &Path) -> Res<Vec<(String, Res<Value>)>> {
        let names = self.names("hosts", "")?;
        let names: Vec<_> = names.into_iter().enumerate().collect();
        let one = |(at, name): &(usize, String)| {
            // The name is the writer's, so no file here has it.
            let file = scratch.join(format!("report-{at}"));
            let object = format!("hosts/{name}");
            self.get(&object, &file, MAX_REPORT)
                .map_err(|why| format!("{object}: {why}"))?
                .ok_or_else(|| format!("{object}: it is gone"))?;
            if file.metadata().at(&object)?.len() > MAX_REPORT {
                return Err(format!(
                    "{object}: a report has at most {} KiB",
                    MAX_REPORT / 1024
                ));
            }
            files::read(&file).map_err(|why| format!("{object}: {why}"))
        };
        // One report that does not read hides no other.
        let read = eight(&names, one);
        let host = |name: String| {
            name.strip_suffix(".json")
                .map(str::to_owned)
                .unwrap_or(name)
        };
        let names = names.into_iter().map(|(_, name)| host(name));
        Ok(names.zip(read).collect())
    }
}

/// Reads each of ALL by ONE, eight at a time, and keeps their order.
fn eight<T: Sync, U: Send>(all: &[T], one: impl Fn(&T) -> Res<U> + Sync) -> Vec<Res<U>> {
    let one = &one;
    let mut read = Vec::new();
    for some in all.chunks(8) {
        read.extend(std::thread::scope(|scope| {
            let started: Vec<_> = some
                .iter()
                .map(|each| scope.spawn(move || one(each)))
                .collect();
            let ended = |_| Err("an object was not read to its end".to_owned());
            let read = started
                .into_iter()
                .map(|one| one.join().unwrap_or_else(ended));
            read.collect::<Vec<_>>()
        }));
    }
    read
}

fn entries(dir: &Path, channel: &Path) -> Res<impl Iterator<Item = Res<fs::DirEntry>>> {
    let all = match fs::read_dir(dir) {
        Err(e) if e.kind() == ErrorKind::NotFound && channel.is_dir() => None,
        all => Some(all.at(dir.display())?),
    };
    let place = dir.display().to_string();
    Ok(all.into_iter().flatten().map(move |entry| entry.at(&place)))
}

pub struct Shipment<'a> {
    pub kit: &'a str,
    pub contract: &'a str,
    pub checks: BTreeSet<String>,
    pub tree: &'a Path,
    /// Whether an entry that is closed to other logins ships too.
    pub open: bool,
    pub from: &'a str,
    pub holds: BTreeSet<String>,
    pub candidate: Option<Candidate<'a>>,
    /// Where the sum of the archive is noted ahead of its upload. The caller then calls `cleanse` behind a fault.
    pub note: Option<&'a Path>,
    /// The other channels that the same tree goes to. A `withdraw` in one of them counts here too.
    pub beside: &'a [Known<'a>],
    /// After each successful `put`, `ship` calls `again` if present. If `again` returns `Some(reason)`, `ship` returns an error
    /// containing `reason`.
    pub again: Option<&'a dyn Fn() -> Option<String>>,
    /// Why the tree is not to ship any more, asked ahead of the signature.
    pub still: Option<&'a dyn Fn() -> Option<String>>,
}

/// A tree that the gate ships. AT is when it was handed in or approved.
#[derive(Clone, Copy)]
pub struct Candidate<'a> {
    pub name: &'a str,
    pub at: &'a str,
    /// `ship` returns an error if the tree's computed digest differs from `digest`.
    pub digest: &'a str,
}

/// The releases TWINS of one tree in CHANNEL, where LAST was the last one.
pub struct Known<'a> {
    channel: &'a Channel,
    last: u64,
    twins: Vec<u64>,
    /// The releases behind LAST. No head names them yet.
    past: Vec<u64>,
}

impl Known<'_> {
    /// Why the tree of WANTED is not to ship, by a second look at these and at each later release: the word of a `withdraw` from SINCE on, or
    /// a first release of a later tree that was cut off meanwhile.
    fn word(
        &self,
        wanted: &Shipment<'_>,
        (digest, since): (&str, &str),
        scratch: &Path,
    ) -> Res<Option<String>> {
        let kit = wanted.kit;
        let past = self.channel.beyond(kit, self.last, scratch)?;
        let of: BTreeSet<_> = self.twins.iter().chain(&past).copied().collect();
        let gone = withdrawn(&self.channel.twins(None, kit, digest, of, scratch)?, since);
        match wanted.candidate.filter(|_| gone.is_none()) {
            Some(of) => {
                let same = |last: &Release| last.carries(digest, wanted.contract, &wanted.checks);
                self.behind(&past, kit, of, same, scratch)
            }
            None => Ok(gone),
        }
    }

    /// Why a candidate for the first release of KIT is behind the last release that lay there at this look.
    pub fn later(
        &self,
        kit: &str,
        of: Candidate<'_>,
        same: impl Fn(&Release) -> bool,
        scratch: &Path,
    ) -> Res<Option<String>> {
        self.behind(&self.past, kit, of, same, scratch)
    }

    /// The same for the releases PAST, which no head names. A call that was cut off ahead of the head leaves one.
    fn behind(
        &self,
        past: &[u64],
        kit: &str,
        of: Candidate<'_>,
        same: impl Fn(&Release) -> bool,
        scratch: &Path,
    ) -> Res<Option<String>> {
        // The first release alone can wait for a join while a later tree passes it. Each other one goes by the head.
        for n in past.iter().rev().filter(|_| self.last == 0) {
            match self.channel.told(kit, &format!("releases/{n}"), scratch) {
                Ok(Some((parcel, _))) => return Ok(overtaken(None, Some(&parcel), of, same)),
                // No host takes a record that does not read, so it is nobody's word.
                Ok(None) | Err(Miss::Release(_)) => {}
                Err(miss) => return Err(miss.into()),
            }
        }
        Ok(None)
    }

    /// Why the candidate of WANTED is not to go to any channel now: a withdrawal, a stop, a later release or a freeze in this one.
    fn against(
        &self,
        key: &Path,
        wanted: &Shipment<'_>,
        (digest, since): (&str, &str),
        scratch: &Path,
    ) -> Res<Option<String>> {
        let kit = wanted.kit;
        if let Some(word) = self.word(wanted, (digest, since), scratch)? {
            return Ok(Some(word));
        }
        let (head, _) = head::current(self.channel, key, scratch)?;
        let row = head.as_ref().and_then(|head| head.kits.get(kit));
        let newest = match row.and_then(|row| row.last().0) {
            Some(n) => self
                .channel
                .parcel(kit, &format!("releases/{n}"), scratch)?,
            None => self.channel.parcel(kit, "latest", scratch)?,
        };
        let newest = newest.map(|(parcel, _)| parcel);
        let same = |last: &Release| last.carries(digest, wanted.contract, &wanted.checks);
        let later = wanted
            .candidate
            .and_then(|of| overtaken(row, newest.as_ref(), of, same));
        let frozen = || {
            let head = head.as_ref()?;
            head.harmful(kit, digest)
                .or_else(|| head.refusal(kit, "ship"))
        };
        let why = later.or_else(frozen);
        Ok(why.map(|why| format!("{}: {why}", self.channel.source)))
    }
}

/// An archive that went up, and what the channel had of its tree then.
struct Sent<'a> {
    archive: String,
    bytes: u64,
    known: Known<'a>,
    since: String,
}

/// The word on one of TWINS that was withdrawn from SINCE on.
fn withdrawn(twins: &[Parcel], since: &str) -> Option<String> {
    let mut words = twins.iter().filter_map(|twin| {
        let gone = twin
            .withdrawn
            .as_ref()
            .filter(|gone| gone.at.as_str() >= since)?;
        let n = twin.release.generation;
        Some(format!(
            "release {n} has this tree and was withdrawn at {}: {}",
            gone.at, gone.why
        ))
    });
    words.next_back()
}

enum Entered {
    Done(Release, String),
    /// The release has the tree already.
    Stood(Release, String),
    /// The archive has to go up. The number is that of the last release.
    Send(u64),
}

/// Refuses a TREE with an entry that is closed to other logins. Each host lays a release open to every login, so a closed mode is the
/// publisher's word that the entry stays here. The mode of TREE itself is no such word: the call names it, and `mktemp -d` closes it.
pub fn all_open(tree: &Path) -> Res<()> {
    shut(tree).at(tree.display())?.map_or(Ok(()), Err)
}

pub fn shut(tree: &Path) -> std::io::Result<Option<String>> {
    let mut shut = Vec::new();
    match closed(tree, "", &mut shut) {
        Err(why) if why.kind() == ErrorKind::PermissionDenied => {
            return Ok(Some(format!("{}: {why}", tree.display())));
        }
        done => done?,
    }
    if shut.is_empty() {
        return Ok(None);
    }
    shut.sort();
    Ok(Some(format!(
        "{0}: {1} of its entries are closed to other logins: {2}. Each host lays a release open to every login, so take out what must \
         stay here. `chmod -R o+rX {3}` opens the rest, as a tree that was made at umask 077 needs. `ship` and `hand-in` take the tree as \
         it is with --open-closed-files",
        tree.display(),
        shut.len(),
        crate::lay::list(&shut),
        in_shell(&tree.to_string_lossy())
    )))
}

/// WORD as a shell reads it back, for a command that somebody pastes.
pub fn in_shell(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

/// Each file below DIR that others may not read, and each directory that they may not read or enter.
fn closed(dir: &Path, below: &str, shut: &mut Vec<String>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let (seen, name) = (entry.metadata()?, entry.file_name());
        let mut name = format!("{below}{}", name.to_string_lossy());
        let mut needs = 0o004;
        if seen.is_dir() {
            (name, needs) = (name + "/", 0o005);
            match closed(&entry.path(), &name, shut) {
                // On `PermissionDenied`, `name` represents the entire subtree in `shut`.
                Err(why) if why.kind() == ErrorKind::PermissionDenied => {
                    shut.push(name);
                    continue;
                }
                done => done?,
            }
        }
        if seen.permissions().mode() & needs != needs {
            shut.push(name);
        }
    }
    Ok(())
}

/// What a kit's own list of the oldest plugins is called. The test `.kit/ready` of its tree reads it, and the store does not.
const OLDEST: &str = "oldest-plugins.tsv";

/// Why no host may lay TREE beside the plugins that it has: TREE names the oldest ones that it works with, and no program of it asks for them.
pub fn lacks_its_test(tree: &Path) -> Option<String> {
    let asks = tree.join(OWN_READY).metadata();
    let is_program = asks.is_ok_and(|test| test.is_file() && test.mode() & 0o111 != 0);
    (files::stands(&tree.join(OLDEST)) && !is_program)
        .then(|| format!("{OLDEST} names the plugins that the kit needs, and no program {OWN_READY} asks for them"))
}

/// The digest of TREE, a path without a link, where it holds neither the key nor, unless OPEN says so, an entry that is closed to other logins. A tree
/// with a list of the oldest plugins and no test that asks for them would go in at each host, so it does not ship.
pub fn may_ship(tree: &Path, key: &Path, open: bool) -> Res<String> {
    if fs::canonicalize(key).at(key.display())?.starts_with(tree) {
        return Err(format!(
            "{}: the private key lies in the tree",
            key.display()
        ));
    }
    if holds_key(tree, key)? {
        return Err(format!(
            "{}: a file of the tree is the private key",
            tree.display()
        ));
    }
    if let Some(why) = lacks_its_test(tree) {
        return Err(format!(
            "{}: {why}, so no host lays it. Put the test that the kit's source has for it there",
            tree.display()
        ));
    }
    let digest = bundle::digest(tree).at(tree.display())?;
    if !open {
        all_open(tree)?;
    }
    Ok(digest)
}

/// Whether a file of TREE is the private KEY.
pub fn holds_key(tree: &Path, key: &Path) -> Res<bool> {
    holds(tree, &fs::read(key).at(key.display())?).at(tree.display())
}

/// Whether a file of TREE has these BYTES.
fn holds(tree: &Path, bytes: &[u8]) -> std::io::Result<bool> {
    for entry in fs::read_dir(tree)? {
        let entry = entry?;
        let (path, kind) = (entry.path(), entry.metadata()?);
        let same = kind.is_file() && kind.len() == bytes.len() as u64 && fs::read(&path)? == bytes;
        if same || kind.is_dir() && holds(&path, bytes)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Refuses a description that no store takes. A later release keeps its checks.
fn admitted(release: &Release) -> Res<()> {
    let kit = &release.kit;
    deployment::admits(&serde_json::to_vec(release).at(kit)?).map_err(|_| {
        format!("{kit}: no store takes this description; name fewer or shorter checks")
    })
}

/// Why the candidate OF is behind the times: a stop of its kit came later, or a release by hand or of a later candidate. NEWEST is
/// the last release that a host was given.
pub fn overtaken(
    row: Option<&head::Row>,
    newest: Option<&Parcel>,
    of: Candidate<'_>,
    same: impl Fn(&Release) -> bool,
) -> Option<String> {
    let stop = row.and_then(|row| row.halts().find(|stop| stop.at.as_str() >= of.at));
    if let Some(stop) = stop {
        return Some(format!(
            "release {} was stopped at {}, behind this candidate of {}: {}",
            stop.of, stop.at, of.at, stop.why
        ));
    }
    let last = newest?;
    let n = last.release.generation;
    match &last.candidate {
        // The same release by hand is no other word, and the candidate can still lack another channel.
        None if same(&last.release) => None,
        None if last.release.ready_at.as_str() >= of.at => Some(format!(
            "release {n} was shipped by hand at {}, behind this candidate of {}",
            last.release.ready_at, of.at
        )),
        Some(other) if other.name != of.name && other.at.as_str() >= of.at => Some(format!(
            "release {n} is the candidate {} of {}, which is not earlier than this one of {}",
            other.name, other.at, of.at
        )),
        _ => None,
    }
}

/// Refuses a release whose record would be longer than a signed one can be, with a withdrawal in it.
pub fn fits(
    kit: &str,
    contract: &str,
    checks: &BTreeSet<String>,
    (from, holds): (&str, &BTreeSet<String>),
) -> Res<()> {
    let at = rfc3339(SystemTime::now());
    let widest = Parcel {
        release: widest(kit, contract, checks),
        archive: "0".repeat(64),
        bytes: u64::MAX,
        source: "0".repeat(1024),
        from: from.to_owned(),
        urgent: None,
        holds: holds.clone(),
        withdrawn: Some(Withdrawn {
            at: at.clone(),
            why: "\u{1}".repeat(500),
        }),
        candidate: Some(Handed {
            name: "0".repeat(256),
            at,
        }),
        more: BTreeMap::new(),
    };
    match Channel::sealed_length(&widest)? > MAX_ENVELOPE {
        true => Err(format!(
            "{kit}: FROM, the DIRs and the checks are too long for the record of a release"
        )),
        false => Ok(()),
    }
}

/// Refuses a name or a description that no host takes.
pub fn admits(kit: &str, contract: &str, checks: &BTreeSet<String>) -> Res<()> {
    for (value, what) in [(kit, "kit"), (contract, "contract")]
        .into_iter()
        .chain(checks.iter().map(|check| (check.as_str(), "check")))
    {
        check_id(what, value).at("ship")?;
        if value.len() > 96 {
            return Err(format!("ship: the {what} {value} has more than 96 letters"));
        }
    }
    if PLACES.contains(&kit) {
        return Err(format!(
            "ship: the channel keeps its own objects under {kit}/, so the kit needs another name"
        ));
    }
    admitted(&widest(kit, contract, checks))
}

/// A host counts in larger numbers than the channel.
fn widest(kit: &str, contract: &str, checks: &BTreeSet<String>) -> Release {
    Release {
        kit: kit.to_owned(),
        contract: contract.to_owned(),
        generation: u64::MAX,
        digest: "0".repeat(64),
        ready_at: rfc3339(SystemTime::now()),
        checks: checks.clone(),
        more: BTreeMap::new(),
    }
}
