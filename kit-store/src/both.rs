//! What a tree that no channel has yet would meet at the campaigns that changed files of its kit.
//!
//! A host asks this ahead of each lay, and it says so there alone. The channel has each side of that question: the release that lies at a campaign, the
//! campaign's own revision of it, and the names of what changed behind that. So the publisher can hear it ahead of a ship. Nothing here refuses one.

use crate::channel::Channel;
use crate::files::{self, At, Res};
use crate::lay::{self, Tree};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// A campaign that has the kit, by the last report of its host.
struct Place<'a> {
    host: &'a str,
    campaign: &'a str,
    digest: &'a str,
    row: &'a Value,
}

struct Question<'a> {
    channel: &'a Channel,
    kit: &'a str,
    new: Tree,
    /// Each release that was read, by its number, with its digest.
    bases: BTreeMap<u64, (String, Tree)>,
    scratch: &'a Path,
}

/// The lines on TREE as the next release of KIT, and whether each campaign that has KIT was asked. TREE states that it holds the changes of the revisions HOLDS.
pub fn met(
    channel: &Channel,
    kit: &str,
    tree: &Path,
    holds: &BTreeSet<&str>,
    scratch: &Path,
) -> Res<(Vec<String>, bool)> {
    // A home can lie behind a link, and the digest of a tree is asked by a path without one.
    let scratch = &fs::canonicalize(scratch).at(scratch.display())?;
    let mut asked = Question {
        channel,
        kit,
        new: lay::whole(tree)?,
        bases: BTreeMap::new(),
        scratch,
    };
    let (mut said, mut whole) = (Vec::new(), true);
    let mut unread = |line: String| {
        whole = false;
        line
    };
    for (host, report) in channel.reports(scratch)? {
        let report = match report {
            Ok(report) if report["removed"].is_string() => continue,
            Ok(report) if report["directories"].is_array() => report,
            Ok(_) => {
                said.push(unread(format!(
                    "{host}: its report has no list of directories"
                )));
                continue;
            }
            Err(why) => {
                said.push(unread(format!("{host}: its report does not read: {why}")));
                continue;
            }
        };
        for row in report["directories"].as_array().into_iter().flatten() {
            if row["kit"] != kit {
                continue;
            }
            let (Some(campaign), Some(digest)) = (row["campaign"].as_str(), row["digest"].as_str())
            else {
                said.push(unread(format!(
                    "{host}: a row of its report on {kit} does not read"
                )));
                continue;
            };
            // Generation 0 is a campaign that has no release of the kit yet.
            if holds.contains(digest) || row["generation"] == 0 {
                continue;
            }
            let place = Place {
                host: &host,
                campaign,
                digest,
                row,
            };
            match asked.at(&place) {
                Ok(lines) => said.extend(lines),
                Err(why) => said.push(unread(format!(
                    "{campaign} on {host}: what it has does not read, so nothing says what this tree would meet there: {why}"
                ))),
            }
        }
    }
    Ok((said, whole))
}

impl Question<'_> {
    fn base(&mut self, release: u64) -> Res<()> {
        if self.bases.contains_key(&release) {
            return Ok(());
        }
        let object = format!("releases/{release}");
        let (parcel, _) = (self.channel.told(self.kit, &object, self.scratch)?)
            .ok_or_else(|| format!("the channel has no release {release} of {}", self.kit))?;
        let tree = self.channel.unpack(&parcel, self.scratch)?;
        let own = lay::whole(&tree)?;
        files::remove(&tree)?;
        self.bases.insert(release, (parcel.release.digest, own));
        Ok(())
    }

    fn revision(&self, place: &Place) -> Res<Tree> {
        let Place {
            host,
            campaign,
            digest,
            ..
        } = place;
        // Each host writes its own report, and these words become a part of a name in the channel.
        let plain = |word: &str| {
            let sound = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte);
            !word.is_empty() && !word.starts_with('.') && word.bytes().all(sound)
        };
        if ![host, campaign, digest].into_iter().all(|word| plain(word)) {
            return Err("its report names it in no plain word".into());
        }
        let name = format!("{campaign}.{}", self.kit);
        let tree = self.channel.revision(host, &name, digest, self.scratch)?;
        let own = lay::whole(&tree)?;
        files::remove(&tree)?;
        Ok(own)
    }

    fn at(&mut self, place: &Place) -> Res<Vec<String>> {
        let Place {
            host,
            campaign,
            digest,
            row,
        } = place;
        let release = row["release"].as_u64().ok_or("its release has no number")?;
        let later = (row["changed"].as_array()).ok_or("the names of what changed do not read")?;
        let later: BTreeSet<_> = later.iter().filter_map(Value::as_str).collect();
        self.base(release)?;
        let (first, _) = &self.bases[&release];
        if first == digest && later.is_empty() && lay::count(row, "changed") == 0 {
            return Ok(Vec::new());
        }
        let revision = match first == digest {
            true => None,
            false => Some(self.revision(place)?),
        };
        let (_, base) = &self.bases[&release];
        let own = revision.as_ref().unwrap_or(base);
        let renewed = row["renewed"].as_array();
        let renewed: Option<BTreeSet<String>> = renewed.map(|names| {
            let names = names.iter().filter_map(Value::as_str);
            names.map(str::to_owned).collect()
        });
        // A store of an earlier build does not say which files each lay writes anew.
        let doubt = match renewed {
            None => ". Its store does not say yet which files each lay writes anew, and one of those stops no lay here",
            Some(_) => "",
        };
        let renewed = renewed.unwrap_or_default();
        let (_, both) = lay::apart(own, base, &self.new, |_| false, &renewed);
        let mut said = Vec::new();
        if !both.is_empty() {
            said.push(format!(
                "{campaign} on {host}: it changed {} in its revision {}, and this tree has another form there, so no lay comes. The tree fits with the \
                 campaign's own form of each, or as one that holds that revision, by the name {digest}{doubt}",
                lay::list(&both),
                short(digest),
            ));
        }
        // The report has the names of these and not what stands there.
        let told: BTreeSet<_> = both.iter().map(String::as_str).collect();
        let meets = |path: &&str| {
            let (to, now) = (self.new.get(*path), own.get(*path));
            to != now && to != base.get(*path) && !told.contains(path)
        };
        let later: Vec<_> = later.iter().copied().filter(|path| meets(path)).collect();
        let (lists, files): (Vec<_>, Vec<_>) =
            (later.into_iter().map(str::to_owned)).partition(|path| renewed.contains(path));
        if !files.is_empty() {
            said.push(format!(
                "{campaign} on {host}: it changed {} behind what the channel has of it, and this tree changes it too. A lay comes only where both have the \
                 same bytes{doubt}",
                lay::list(&files),
            ));
        }
        if !lists.is_empty() {
            said.push(format!(
                "{campaign} on {host}: it changed {} by hand, which each lay writes anew, and this tree changes it too. The lay waits until its driver calls \
                 `kit-store revise {campaign} {}` there",
                lay::list(&lists),
                self.kit,
            ));
        }
        let cut = lay::count(row, "changed");
        let named = row["changed"].as_array().map_or(0, Vec::len);
        if cut > named {
            said.push(format!(
                "{campaign} on {host}: it changed {cut} files behind what the channel has of it, and its report has the names of {named}"
            ));
        }
        Ok(said)
    }
}

fn short(digest: &str) -> &str {
    digest.get(..12).unwrap_or(digest)
}
