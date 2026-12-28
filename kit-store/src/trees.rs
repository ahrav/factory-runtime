//! What the publisher has read of the numbered releases of a bucket: the tree of each one, by the version of its object. A release in
//! that version has that tree for good, so a look for another tree passes over it. The file lies beside the key and saves reads alone. A
//! release that it lacks or has in another version is read, and so is one with the tree that the look is for.

use crate::channel::Channel;
use crate::files;
use crate::head;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The version and the digest of each release of one kit.
pub type Trees = BTreeMap<u64, (String, String)>;

#[derive(Deserialize, Serialize)]
struct Kept {
    source: String,
    /// The public key that signed each of these releases.
    key: String,
    kits: BTreeMap<String, Trees>,
}

fn kept(channel: &Channel, key: &Path) -> Option<(PathBuf, Kept)> {
    channel.bucket()?;
    let file = head::beside(channel, key, "trees").ok()?;
    let own = |kept: &Kept| kept.source == channel.source && kept.key == channel.key;
    let kept = files::read(&file).ok().filter(own).unwrap_or_else(|| Kept {
        source: channel.source.clone(),
        key: channel.key.clone(),
        kits: BTreeMap::new(),
    });
    Some((file, kept))
}

pub fn of(channel: &Channel, key: &Path, kit: &str) -> Trees {
    let kept = kept(channel, key);
    kept.and_then(|(_, mut kept)| kept.kits.remove(kit))
        .unwrap_or_default()
}

/// Adds what a look has READ of KIT. A file that cannot be written costs the next look its reads, so it is no fault here.
pub fn keep(channel: &Channel, key: &Path, kit: &str, read: Trees) {
    let Some((file, mut kept)) = kept(channel, key) else {
        return;
    };
    let trees = kept.kits.entry(kit.to_owned()).or_default();
    let new = |(n, tree): (&u64, &(String, String))| trees.get(n) != Some(tree);
    if !read.iter().any(new) {
        return;
    }
    trees.extend(read);
    // A call that was killed leaves its unfinished copy.
    let name = file.file_name().unwrap_or_default().to_owned();
    files::clear(files::directory_of(&file), 0, &|of| name == *of);
    if let Ok(text) = serde_json::to_vec(&kept) {
        let _ = files::write(&file, &text, 0o600);
    }
}
