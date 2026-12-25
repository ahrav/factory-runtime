//! The channel carries signed releases from the publisher to every host. It is an S3 prefix or a
//! directory. A host asks for the newest release of its kits at each pass, so a host that was
//! away takes the newest one when it returns. Everyone who can write to the channel can put bytes
//! there. Only the holder of the private key can make a release that a host takes.

use crate::files::{self, At, Res};
use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519};
use factory_runtime::checkpoint::sha256;
use factory_runtime::deployment::{self, bundle};
use factory_runtime::update::{check_id, rfc3339};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::SystemTime;

/// A signed description is far below this, and everyone who writes to the channel can put more there.
const MAX_ENVELOPE: u64 = 64 * 1024;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Channel {
    /// `s3://BUCKET/PREFIX` or an absolute directory.
    pub source: String,
    /// The words that `aws` gets ahead of each call, such as a profile.
    #[serde(default)]
    pub aws: Vec<String>,
    /// The publisher's public key in lowercase hexadecimal.
    pub key: String,
}

/// The release as the store reads it.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    pub kit: String,
    pub contract: String,
    pub generation: u64,
    pub digest: String,
    pub ready_at: String,
    pub checks: BTreeSet<String>,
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
    /// The digests of the campaigns' own revisions whose changes this release holds.
    #[serde(default)]
    pub holds: BTreeSet<String>,
}

/// The signature covers `body` byte for byte, so its text is kept as it was signed.
#[derive(Deserialize, Serialize)]
struct Envelope {
    body: String,
    signature: String,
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

/// Makes the publisher's key file at mode 0600 and returns the public half for the hosts.
pub fn make_key(path: &Path) -> Res<String> {
    if path.symlink_metadata().is_ok() {
        return Err(format!("{}: it exists already", path.display()));
    }
    let pair = Ed25519KeyPair::generate().at("key")?;
    let der = pair.to_pkcs8().at("key")?;
    files::write(path, der.as_ref(), 0o600)?;
    Ok(hex(pair.public_key().as_ref()))
}

fn sealed(key: &Path, parcel: &Parcel) -> Res<Vec<u8>> {
    let pair = Ed25519KeyPair::from_pkcs8(&fs::read(key).at(key.display())?).at(key.display())?;
    let body = serde_json::to_string(parcel).at("parcel")?;
    let signature = hex(pair.sign(body.as_bytes()).as_ref());
    serde_json::to_vec(&Envelope { body, signature }).at("parcel")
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
fn pack(tree: &Path, archive: &Path) -> Res<()> {
    run(Command::new("tar")
        .args(["--zstd", "--sort=name", "--owner=0", "--group=0"])
        .args(["--numeric-owner", "--mode=u+w", "--mtime=@0", "-cf"])
        .arg(archive)
        .arg("-C")
        .arg(tree)
        .arg("."))
    .map(|_| ())
}

/// What an object must be for a write of it to count.
enum When<'a> {
    Always,
    Absent,
    /// The version that a read named.
    Still(&'a str),
}

impl Channel {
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

    fn bucket(&self) -> Option<(&str, &str)> {
        let rest = self.source.strip_prefix("s3://")?;
        Some(rest.split_once('/').unwrap_or((rest, "")))
    }

    /// Copies the object NAME to the file TO, at most LIMIT bytes and one more of it. The answer names
    /// the version it read, and is None where the channel has no such object.
    fn get(&self, name: &str, to: &Path, limit: u64) -> Res<Option<String>> {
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
            let mut out = File::create(to).at(to.display())?;
            std::io::copy(&mut file.take(limit + 1), &mut out).at(to.display())?;
            return Ok(Some(String::new()));
        };
        let key = format!("{prefix}/{name}");
        let range = format!("bytes=0-{limit}");
        let to = to.to_string_lossy();
        let mut words = vec!["s3api", "get-object", "--bucket", bucket, "--key", &key];
        // The answer names the version, so its form is asked for and no profile decides it.
        words.extend(["--range", &range, "--output", "json", &to]);
        match self.aws(&words) {
            Ok(said) => {
                let said: serde_json::Value = serde_json::from_slice(&said).at(name)?;
                let tag = said["ETag"].as_str();
                Ok(Some(
                    tag.ok_or_else(|| format!("{name}: no version"))?.into(),
                ))
            }
            Err(why) if why.contains("NoSuchKey") => Ok(None),
            Err(why) => Err(why),
        }
    }

    /// Copies FROM to the object NAME, where WHEN holds. The answer is false where it does not, and
    /// the object then stays.
    fn put(&self, from: &Path, name: &str, when: When) -> Res<bool> {
        let Some((bucket, prefix)) = self.bucket() else {
            let to = Path::new(&self.source).join(name);
            fs::metadata(&self.source).at(&self.source)?;
            files::directory(to.parent().unwrap_or(Path::new("/")))?;
            // The call itself writes a directory, under the publisher's lock, so no version is asked.
            if matches!(when, When::Absent) && to.symlink_metadata().is_ok() {
                return Ok(false);
            }
            let bytes = fs::read(from).at(from.display())?;
            return files::write(&to, &bytes, 0o600).map(|()| true);
        };
        let key = format!("{prefix}/{name}");
        let from = from.to_string_lossy();
        let mut words = vec!["s3api", "put-object", "--bucket", bucket, "--key", &key];
        words.extend(["--body", &from]);
        match when {
            When::Always => {
                let to = format!("s3://{bucket}/{key}");
                return self
                    .aws(&["s3", "cp", &from, &to, "--only-show-errors"])
                    .map(|_| true);
            }
            When::Absent => words.extend(["--if-none-match", "*"]),
            When::Still(version) => words.extend(["--if-match", version]),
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

    /// The newest release of KIT, its signature checked. SCRATCH holds the download.
    pub fn newest(&self, kit: &str, scratch: &Path) -> Res<Option<Parcel>> {
        Ok(self.newest_version(kit, scratch)?.map(|(parcel, _)| parcel))
    }

    fn newest_version(&self, kit: &str, scratch: &Path) -> Res<Option<(Parcel, String)>> {
        let file = scratch.join(format!("{kit}.latest"));
        let Some(version) = self.get(&format!("{kit}/latest.json"), &file, MAX_ENVELOPE)? else {
            return Ok(None);
        };
        if file.metadata().at(file.display())?.len() > MAX_ENVELOPE {
            return Err(format!("{kit}: the newest release is no signed release"));
        }
        let envelope: Envelope = files::read(&file)?;
        let key = UnparsedPublicKey::new(&ED25519, unhex(&self.key)?);
        key.verify(envelope.body.as_bytes(), &unhex(&envelope.signature)?)
            .map_err(|_| format!("{kit}: the newest release is not signed by the publisher"))?;
        let parcel: Parcel = serde_json::from_str(&envelope.body).at(kit)?;
        if parcel.release.kit != kit {
            return Err(format!(
                "{kit}: the channel holds a release of another kit there"
            ));
        }
        if parcel.source != self.source {
            return Err(format!(
                "{kit}: the newest release was signed for {}",
                parcel.source
            ));
        }
        Ok(Some((parcel, version)))
    }

    /// Unpacks the parcel's tree below SCRATCH and returns its directory.
    pub fn unpack(&self, parcel: &Parcel, scratch: &Path) -> Res<PathBuf> {
        let kit = &parcel.release.kit;
        let file = scratch.join(format!("{kit}.archive"));
        let name = format!("{kit}/archives/{}.tar.zst", parcel.archive);
        if self.get(&name, &file, parcel.bytes)?.is_none() {
            return Err(format!(
                "{kit}: the channel lacks the archive of the newest release"
            ));
        }
        let (_, sum) = sha256(File::open(&file).at(file.display())?).at(file.display())?;
        if sum != parcel.archive {
            return Err(format!(
                "{kit}: the archive differs from the signed release"
            ));
        }
        let tree = scratch.join(format!("{kit}.tree"));
        files::remove(&tree)?;
        files::directory(&tree)?;
        run(Command::new("tar")
            .args(["--zstd", "--no-same-owner", "--preserve-permissions", "-xf"])
            .arg(&file)
            .arg("-C")
            .arg(&tree))?;
        fs::remove_file(&file).at(file.display())?;
        Ok(tree)
    }

    /// Ships TREE as the next generation of KIT. The same tree again ships nothing new.
    pub fn ship(&self, key: &Path, wanted: Shipment<'_>, scratch: &Path) -> Res<(Release, bool)> {
        let Shipment {
            kit,
            contract,
            checks,
            tree,
            from,
            holds,
        } = wanted;
        let pair =
            Ed25519KeyPair::from_pkcs8(&fs::read(key).at(key.display())?).at(key.display())?;
        // What a host would refuse ends here, ahead of the channel.
        for (value, what) in [(kit, "kit"), (contract, "contract")]
            .into_iter()
            .chain(checks.iter().map(|check| (check.as_str(), "check")))
        {
            check_id(what, value).at("ship")?;
            if value.len() > 96 {
                return Err(format!("ship: the {what} {value} has more than 96 letters"));
            }
        }
        if hex(pair.public_key().as_ref()) != self.key {
            return Err(format!(
                "{}: it is not the key whose public half the channel's file holds",
                key.display()
            ));
        }
        let inside = fs::canonicalize(key).at(key.display())?;
        if inside.starts_with(fs::canonicalize(tree).at(tree.display())?) {
            return Err(format!(
                "{}: the private key lies in the tree",
                key.display()
            ));
        }
        // One publisher ships at a time, on whichever host holds the key.
        let turn = File::open(key).at(key.display())?;
        turn.lock().at(key.display())?;
        let tree = &fs::canonicalize(tree).at(tree.display())?;
        let digest = bundle::digest(tree).at(tree.display())?;
        let (newest, version) = self.newest_version(kit, scratch)?.unzip();
        let last = newest.as_ref().map(|p| p.release.clone());
        if let (Some(last), Some(parcel)) = (&last, &newest) {
            let same = last.digest == digest && last.contract == contract && last.checks == checks;
            if same && holds.is_subset(&parcel.holds) {
                return Ok((last.clone(), false));
            }
            if let Some(lost) = last.checks.difference(&checks).next() {
                return Err(format!(
                    "{kit}: release {} has the check {lost}, and each later one must keep it",
                    last.generation
                ));
            }
        }
        let mut release = Release {
            kit: kit.to_owned(),
            contract: contract.to_owned(),
            generation: last.map_or(1, |l| l.generation + 1),
            digest,
            ready_at: rfc3339(SystemTime::now()),
            checks,
        };
        // Every host would refuse what its store does not take, and a later release keeps these checks. A host
        // counts in larger numbers than the channel.
        let mut widest = release.clone();
        widest.generation = u64::MAX;
        deployment::admits(&serde_json::to_vec(&widest).at(kit)?).map_err(|_| {
            format!("{kit}: no store takes this description; name fewer or shorter checks")
        })?;
        let archive = scratch.join(format!("{kit}.archive"));
        pack(tree, &archive)?;
        let (_, sum) = sha256(File::open(&archive).at("archive")?).at("archive")?;
        let bytes = archive.metadata().at("archive")?.len();
        self.put(
            &archive,
            &format!("{kit}/archives/{sum}.tar.zst"),
            When::Always,
        )?;
        fs::remove_file(&archive).at("archive")?;
        let file = scratch.join(format!("{kit}.latest"));
        loop {
            let parcel = Parcel {
                release: release.clone(),
                archive: sum.clone(),
                bytes,
                source: self.source.clone(),
                from: from.to_owned(),
                holds: holds.clone(),
            };
            let sealed = sealed(key, &parcel)?;
            if sealed.len() as u64 > MAX_ENVELOPE {
                return Err(format!(
                    "{kit}: its description is too long to ship; name fewer revisions"
                ));
            }
            files::write(&file, &sealed, 0o600)?;
            // A numbered object is made once and stays as the history. A number that an
            // interrupted call took is passed over.
            let numbered = format!("{kit}/releases/{}.json", release.generation);
            if self.put(&file, &numbered, When::Absent)? {
                break;
            }
            release.generation += 1;
        }
        // The write of an earlier call that was killed can still arrive. It finds another version here and
        // changes nothing.
        let still = version.as_deref().map_or(When::Absent, When::Still);
        let taken = self.put(&file, &format!("{kit}/latest.json"), still)?;
        // Read back what the hosts read, so a wrong key ends here and not on every host.
        match self.newest(kit, scratch)? {
            Some(seen) if seen.release == release => Ok((release, true)),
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

    /// Lays a host's own report, which is read by people and starts nothing.
    pub fn report(&self, host: &str, file: &Path) -> Res<()> {
        self.put(file, &format!("hosts/{host}.json"), When::Always)
            .map(|_| ())
    }

    /// Every host's last report.
    pub fn reports(&self, scratch: &Path) -> Res<Vec<Res<serde_json::Value>>> {
        let dir = match self.bucket() {
            None => Path::new(&self.source).join("hosts"),
            Some((bucket, prefix)) => {
                let to = scratch.join("hosts");
                files::remove(&to)?;
                files::directory(&to)?;
                let from = format!("s3://{bucket}/{prefix}/hosts/");
                self.aws(&[
                    "s3",
                    "cp",
                    "--recursive",
                    "--only-show-errors",
                    &from,
                    &to.to_string_lossy(),
                ])?;
                to
            }
        };
        if !dir.is_dir() {
            return Ok(Vec::new());
        }
        let mut paths: Vec<_> = fs::read_dir(&dir)
            .at(dir.display())?
            .flatten()
            .map(|e| e.path())
            .collect();
        paths.sort();
        // One report that does not read hides no other.
        Ok(paths.iter().map(|p| files::read(p)).collect())
    }
}

pub struct Shipment<'a> {
    pub kit: &'a str,
    pub contract: &'a str,
    pub checks: BTreeSet<String>,
    pub tree: &'a Path,
    pub from: &'a str,
    pub holds: BTreeSet<String>,
}
