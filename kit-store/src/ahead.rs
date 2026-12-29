//! A host installs a direct release ahead of its activation. The tree goes where the store keeps each release that it has got, and its checks
//! run there. No record names it as one to take, so what runs stays. An earlier build of the store cleans it away as each tree that nothing needs.

use crate::attach::Laid;
use crate::channel::Release;
use crate::deployment::{self, bundle, PROBE};
use crate::direct;
use crate::files::{self, At, Res};
use crate::head::{Force, Row, Sealed};
use crate::host::{Config, Join, Top};
use crate::pass::{self, State, STEP};
use crate::text::rfc3339;
use crate::words;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

/// A direct release at this host.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Installed {
    pub release: u64,
    pub digest: String,
    /// The SHA-256 of its manifest, as the head names it.
    pub manifest: String,
    /// The end of the last try.
    pub at: String,
    /// The tree is here and has passed the checks that the join and the release name.
    pub ready: bool,
    pub tries: u32,
    /// What keeps it from that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// The place of the tree DIGEST in the store of JOIN. `take` looks there ahead of the channel.
fn place(top: &Top, join: &Join, digest: &str) -> PathBuf {
    let store = top.store(&join.campaign, &join.kit);
    store.join("registry").join(&join.kit).join(digest)
}

/// Installs what the head names for JOIN, or lets go what it names no more. READ says that whole trees are read in this pass.
pub fn pass(
    top: &Top,
    config: &Config,
    (join, joining): (&Join, bool),
    force: &Force,
    read: bool,
    state: &mut State,
) {
    let part = pass::part_of(join);
    // Where no head reads, the last word stays.
    let Ok(head) = &force.head else { return };
    if force.hides(&join.kit) {
        return;
    }
    let row = head.as_ref().and_then(|head| head.kits.get(&join.kit));
    let Some(sealed) = row.and_then(Row::sealed) else {
        state.installed.remove(&part);
        return;
    };
    let release = &sealed.release;
    let last = state.installed.remove(&part);
    // Another manifest and a changed join begin anew.
    let last = last.filter(|last| last.manifest == sealed.manifest && last.at >= join.since);
    let mut now = last.unwrap_or_else(|| Installed {
        release: release.generation,
        digest: release.digest.clone(),
        manifest: sealed.manifest.clone(),
        ..Installed::default()
    });
    let tree = place(top, join, &release.digest);
    let here = match read {
        true => bundle::digest(&tree).is_ok_and(|digest| digest == release.digest),
        false => tree.is_dir(),
    };
    if now.ready && here && !joining {
        state.installed.insert(part, now);
        return;
    }
    now.ready = false;
    let frozen = head.as_ref().and_then(|head| head.frozen.as_ref());
    let frozen = frozen.filter(|_| force.holds(&join.kit));
    let waits = match frozen {
        _ if joining => Some("a `join` of this campaign has not ended".into()),
        Some(frozen) => Some(format!("the kit is {}", frozen.sentence())),
        None if force.holds(&join.kit) => Some("the kit is frozen".into()),
        None => words::holds(top, join, release.generation, false),
    };
    if waits.is_some() {
        now.why = waits;
    } else if now.tries == 0 || pass::older(&now.at, pass::retry_after(now.tries)) {
        now.tries = now.tries.saturating_add(1);
        now.why = install(top, config, join, sealed).err();
        now.ready = now.why.is_none();
        now.at = rfc3339(SystemTime::now());
    }
    state.installed.insert(part, now);
}

/// Gets the tree of SEALED and runs its checks there.
fn install(top: &Top, config: &Config, join: &Join, sealed: &Sealed) -> Res<()> {
    let (kit, scratch) = (&join.kit, top.scratch());
    let release = &sealed.release;
    let manifest = direct::manifest(&config.channel, kit, sealed, &scratch)?;
    let parcel = config.channel.numbered(kit, release, &scratch)?;
    if let Some(gone) = &parcel.withdrawn {
        return Err(format!("it was withdrawn at {}: {}", gone.at, gone.why));
    }
    if !(parcel.release).carries(&manifest.digest, &manifest.contract, &manifest.checks) {
        return Err("its record and its manifest say different things".into());
    }
    let store = top.store(&join.campaign, kit);
    let tree = place(top, join, &release.digest);
    if !bundle::digest(&tree).is_ok_and(|digest| digest == release.digest) {
        let sent = pass::arrived(top, config, join, &parcel).map_err(String::from)?;
        let registry = store.join("registry").join(kit);
        deployment::keep(&store, &registry, &sent, &release.digest).at("its tree")?;
        files::remove(&sent)?;
    }
    // The checks get the number that a lay of this release will have, and the runtime takes no field that it does not know.
    let tried = Release {
        generation: release.generation * STEP,
        more: BTreeMap::new(),
        ..parcel.release.clone()
    };
    let file = scratch.join(format!("{kit}.json"));
    files::save(&file, &tried)?;
    let key = pass::key_of(join);
    let verifier = top.verifier(&join.campaign, kit);
    let limit = join.check_seconds.map_or(PROBE, Duration::from_secs);
    deployment::try_out(&store, &verifier, &key, &file, &tree, limit).map_err(|why| why.to_string())
}

/// What the report says of each direct release here: its data, and a sentence.
pub fn rows(joins: &[Laid], state: &State) -> (Vec<Value>, Vec<String>) {
    let (mut rows, mut lines) = (Vec::new(), Vec::new());
    for join in joins.iter().flat_map(|laid| &laid.join) {
        let Some(own) = state.installed.get(&pass::part_of(join)) else {
            continue;
        };
        let (campaign, kit) = (&join.campaign, &join.kit);
        let mut row = serde_json::json!(own);
        row["campaign"] = campaign.as_str().into();
        row["kit"] = kit.as_str().into();
        rows.push(row);
        let n = own.release;
        lines.push(match &own.why {
            None => format!("{campaign} {kit}: release {n} is installed and not active. What runs stays until the publisher activates it"),
            Some(why) => format!("{campaign} {kit}: release {n} is not installed. What runs stays: {}", why.replace('\n', " | ")),
        });
    }
    (rows, lines)
}
