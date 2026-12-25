//! The change of the publisher's key. The key that the hosts have vouches for its successor in one object of
//! the channel, `keys/OLD-PUBLIC-KEY.json`, which both keys sign. A host that finds it under its own key saves
//! the new one and takes nothing by the old one from then on. The holder of a stolen key can sign such an
//! object too, so there the hosts get the new key by `setup`, outside the channel.

use crate::channel::{self, Channel, MAX_ENVELOPE};
use crate::files::{self, At, Res};
use crate::host::{Config, Top};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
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

/// What the channel says on the successor of its key, with the version that was read. The outer error is a
/// channel that does not answer, the inner one an object that counts for nothing.
fn look(channel: &Channel, scratch: &Path) -> Res<Option<(Res<String>, String)>> {
    let file = scratch.join("rotation");
    let version = channel.get(&object(&channel.key), &file, MAX_ENVELOPE)?;
    Ok(version.map(|version| (next(channel, &file), version)))
}

/// Follows the channel from the key in the store's config.json to the last one that it leads to, and saves each on
/// the way. The value is the reason why an object there was refused.
pub fn follow(top: &Top, config: &mut Config) -> Res<Option<String>> {
    let mut left = BTreeSet::new();
    loop {
        let new = match look(&config.channel, &top.scratch())? {
            None => return Ok(None),
            Some((Err(why), _)) => return Ok(Some(why)),
            Some((Ok(new), _)) => new,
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
