//! `kit-store stage`: brings the tree of a waiting candidate to the trusted runner's locked bucket.
//!
//! The tree comes from the inbox by its kit and digest. It is copied under that digest, packed by
//! the packer of every release and laid at `trees/KIT/DIGEST/tree.tar.zst`. An ask is the object
//! `asks/KIT/DIGEST/FORM` with one line, `KIT DIGEST FORM`. Each object is written once. The runner
//! takes the digest of what it unpacks, so the bucket's own word on a tree decides nothing.

use crate::channel::{self, Channel, When};
use crate::files::{self, At, Res};
use crate::gate::Candidate;
use serde::Deserialize;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// Where the bucket is, and the words that `aws` gets ahead of each call.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mail {
    source: String,
    #[serde(default)]
    aws: Vec<String>,
}

/// What an ask or a path names: the runner takes lowercase letters, digits and hyphens alone.
fn plain(word: &str) -> bool {
    word.len() <= 64
        && word.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && word
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// The tree of the candidate of KIT and DIGEST in INBOX that the gate has neither shipped nor refused.
fn waiting(inbox: &Path, kit: &str, digest: &str) -> Res<PathBuf> {
    for entry in files::entries(inbox)?.unwrap_or_default() {
        let name = entry.file_name().unwrap_or_default().to_string_lossy();
        if !name.starts_with(&format!("{kit}-")) || !name.ends_with(&format!("-{}", &digest[..12]))
        {
            continue;
        }
        let tree = entry.join("tree");
        if !tree.is_dir() {
            continue;
        }
        let candidate: Candidate = files::read(&entry.join("candidate.json"))?;
        let outcome: Option<serde_json::Value> = files::optional(&entry.join("outcome.json"))?;
        let waits = outcome.is_none_or(|outcome| outcome["outcome"] == "waits");
        if candidate.kit == kit && candidate.digest == digest && waits {
            return fs::canonicalize(&tree).at(tree.display());
        }
    }
    Err(format!(
        "{kit}: no candidate with the digest {digest} waits in {}",
        inbox.display()
    ))
}

/// Opens each directory of TREE to every login, since the runner plays as a login of its own.
fn open(tree: &Path) -> std::io::Result<()> {
    for entry in fs::read_dir(tree)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            open(&entry.path())?;
        }
    }
    fs::set_permissions(tree, fs::Permissions::from_mode(0o755))
}

/// Lays the tree, and behind it the ask for FORM. Each line says what the bucket has now.
pub fn stage(
    mail: Mail,
    key: &Path,
    inbox: &Path,
    (kit, digest): (&str, &str),
    form: Option<&str>,
    scratch: &Path,
) -> Res<Vec<String>> {
    let sum = digest.len() == 64
        && digest
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    if !plain(kit) || !sum || form.is_some_and(|form| !plain(form)) {
        return Err("expected a kit, a digest of 64 signs and a form, in lowercase".into());
    }
    let bucket = Channel {
        source: mail.source,
        aws: mail.aws,
        key: String::new(),
        least: None,
        file: None,
        records: Default::default(),
    };
    let scratch = &fs::canonicalize(scratch).at(scratch.display())?;
    let tree = waiting(inbox, kit, digest)?;
    // `hand-in` read the modes of the source, and each directory of its copy is closed, as the gate knows too.
    if channel::may_ship(&tree, key, true)? != digest {
        return Err(format!("{kit}: its tree is not the one that was handed in"));
    }
    // The directories of a candidate are closed, and the files have the modes that its hand gave them.
    let tree = crate::owner_rows::copied(&tree, digest, scratch)?;
    open(&tree).at(tree.display())?;
    let file = scratch.join("tree.tar.zst");
    channel::pack(&tree, &file)?;
    let mut said = Vec::new();
    let mut lay = |from: &Path, name: String| -> Res<()> {
        let new = bucket.put(from, &name, When::Absent)?;
        said.push(format!("{}: {name}", if new { "laid" } else { "stood" }));
        Ok(())
    };
    lay(&file, format!("trees/{kit}/{digest}/tree.tar.zst"))?;
    if let Some(form) = form {
        let ask = scratch.join("ask");
        files::write(&ask, format!("{kit} {digest} {form}\n").as_bytes(), 0o600)?;
        lay(&ask, format!("asks/{kit}/{digest}/{form}"))?;
    }
    Ok(said)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deployment::bundle;

    struct Made {
        top: PathBuf,
        digest: String,
    }

    impl Made {
        fn new(label: &str) -> Self {
            let top = fs::canonicalize(std::env::temp_dir())
                .unwrap()
                .join(format!("mail-{}-{label}", std::process::id()));
            let tree = top.join("tree");
            fs::create_dir_all(&tree).unwrap();
            fs::write(tree.join("README"), "made tree\n").unwrap();
            let digest = bundle::digest(&tree).unwrap();
            let place = top.join(format!("inbox/made-kit-1-{}", &digest[..12]));
            fs::create_dir_all(&place).unwrap();
            fs::rename(&tree, place.join("tree")).unwrap();
            fs::create_dir_all(top.join("bucket")).unwrap();
            fs::create_dir_all(top.join("scratch")).unwrap();
            fs::write(top.join("key"), "made private key").unwrap();
            let candidate = serde_json::json!({"kit": "made-kit", "contract": "v1",
                "checks": ["starts"], "from": "", "digest": digest, "at": "2027-01-02T05:00:00Z"});
            fs::write(place.join("candidate.json"), candidate.to_string()).unwrap();
            Self { top, digest }
        }
        fn place(&self) -> PathBuf {
            self.top
                .join(format!("inbox/made-kit-1-{}", &self.digest[..12]))
        }
        fn stage(&self, digest: &str, form: Option<&str>) -> Res<Vec<String>> {
            let mail = Mail {
                source: self.top.join("bucket").display().to_string(),
                aws: Vec::new(),
            };
            let (key, inbox) = (self.top.join("key"), self.top.join("inbox"));
            let scratch = self.top.join("scratch");
            files::remove(&scratch).unwrap();
            fs::create_dir(&scratch).unwrap();
            stage(mail, &key, &inbox, ("made-kit", digest), form, &scratch)
        }
        fn empty(&self) -> bool {
            fs::read_dir(self.top.join("bucket")).unwrap().count() == 0
        }
    }

    impl Drop for Made {
        fn drop(&mut self) {
            let _ = files::remove(&self.top);
        }
    }

    #[test]
    fn a_waiting_tree_and_its_ask_are_laid_once_and_unpack_to_the_same_digest() {
        let made = Made::new("whole");
        let digest = &made.digest;
        let said = made.stage(digest, Some("made-form")).unwrap();
        assert!(said.iter().all(|line| line.starts_with("laid: ")));
        let bucket = made.top.join("bucket");
        let out = made.top.join("out");
        fs::create_dir(&out).unwrap();
        let archive = bucket.join(format!("trees/made-kit/{digest}/tree.tar.zst"));
        let call = std::process::Command::new("tar")
            .args(["--zstd", "-xf"])
            .arg(archive)
            .arg("-C")
            .arg(&out)
            .status();
        assert!(call.unwrap().success());
        assert_eq!(&bundle::digest(&out).unwrap(), digest);
        channel::all_open(&out).unwrap();
        let ask = bucket.join(format!("asks/made-kit/{digest}/made-form"));
        let line = fs::read_to_string(ask).unwrap();
        assert_eq!(line, format!("made-kit {digest} made-form\n"));
        let again = made.stage(digest, Some("made-form")).unwrap();
        assert!(again.iter().all(|line| line.starts_with("stood: ")));
    }

    #[test]
    fn a_tree_that_changed_behind_its_hand_in_is_not_laid() {
        let made = Made::new("changed");
        fs::write(made.place().join("tree/README"), "other\n").unwrap();
        assert!(made.stage(&made.digest, None).is_err());
        assert!(made.empty());
    }

    #[test]
    fn a_refused_or_shipped_or_unknown_tree_is_not_laid() {
        let made = Made::new("refused");
        for word in ["refused", "shipped"] {
            let text = format!(r#"{{"outcome":"{word}","why":"x","since":"x"}}"#);
            fs::write(made.place().join("outcome.json"), text).unwrap();
            assert!(made.stage(&made.digest, None).is_err());
        }
        assert!(made.stage(&"a".repeat(64), None).is_err());
        assert!(made.stage(&made.digest[..12], None).is_err());
        assert!(made.stage(&made.digest, Some("../x")).is_err());
        assert!(made.empty());
        let text = r#"{"outcome":"waits","why":"x","since":"x"}"#;
        fs::write(made.place().join("outcome.json"), text).unwrap();
        assert!(made.stage(&made.digest, None).is_ok());
    }

    #[test]
    fn a_tree_with_the_private_key_is_not_laid() {
        let made = Made::new("key");
        fs::write(made.top.join("key"), "made tree\n").unwrap();
        assert!(made.stage(&made.digest, None).is_err());
        assert!(made.empty());
    }

    #[test]
    fn a_copy_that_the_hand_in_made_is_laid() {
        let made = Made::new("handed");
        let source = made.top.join("source");
        fs::create_dir(&source).unwrap();
        fs::write(source.join("README"), "handed in\n").unwrap();
        let inbox = made.top.join("inbox");
        let candidate: Candidate = files::read(&made.place().join("candidate.json")).unwrap();
        let place = crate::gate::hand_in_as(&inbox, &source, candidate, false).unwrap();
        let digest = bundle::digest(&place.join("tree")).unwrap();
        assert!(made.stage(&digest, None).is_ok());
    }
}
