//! What a tree that no channel has yet would meet at the campaigns that changed files of its kit.
//!
//! A host asks this ahead of each lay, and it says so there alone. The channel has each side of that question: the release that lies at a campaign, the
//! campaign's own revision of it, and the names of what changed behind that. So the publisher can hear it ahead of a ship. Nothing here refuses one.

use crate::channel::{self, Channel};
use crate::files::{self, At, Res};
use crate::head::{self, Head};
use crate::lay::{self, Tree};
use crate::pass::STEP;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// A campaign that has the kit, by the last report of its host.
struct Place<'a> {
    host: &'a str,
    campaign: &'a str,
    /// What its directory holds.
    laid: &'a Value,
    /// What has passed its checks there.
    passed: Option<&'a Value>,
}

struct Question<'a> {
    channel: &'a Channel,
    kit: &'a str,
    new: Tree,
    holds: &'a BTreeSet<&'a str>,
    head: Option<Head>,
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
    // Its name alone is asked here, and each release has a check.
    channel::admits(kit, "v1", &BTreeSet::from(["any".to_owned()]))?;
    // A home can lie behind a link, and the digest of a tree is asked by a path without one.
    let scratch = &fs::canonicalize(scratch).at(scratch.display())?;
    let mut asked = Question {
        channel,
        kit,
        new: lay::whole(tree)?,
        holds,
        head: head::read(channel, scratch)?.map(|(head, _)| head),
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
        let rows = |name: &str| report[name].as_array().into_iter().flatten();
        for laid in rows("directories").filter(|row| row["kit"] == kit) {
            // Generation 0 is a campaign that has no release of the kit yet.
            if laid["generation"] == 0 {
                continue;
            }
            let Some(campaign) = laid["campaign"].as_str() else {
                said.push(unread(format!(
                    "{host}: a row of its report on {kit} does not read"
                )));
                continue;
            };
            let place = Place {
                host: &host,
                campaign,
                laid,
                passed: rows("campaigns").find(|row| {
                    let own = &row["subscription"];
                    own["campaign"] == campaign && own["kit"] == kit
                }),
            };
            match asked.at(&place) {
                Ok(lines) => {
                    said.extend(lines.iter().map(|line| format!("{campaign} on {host}: {line}")));
                }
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

    /// The revision DIGEST of the campaign at PLACE, or None where the channel has none of that name.
    fn revision(&self, place: &Place, digest: &str) -> Res<Option<Tree>> {
        // Each host writes its own report, and these words become a part of a name in the channel.
        let plain = |word: &str| {
            let sound = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte);
            !word.is_empty() && !word.starts_with('.') && word.bytes().all(sound)
        };
        if ![place.host, place.campaign, digest].into_iter().all(plain) {
            return Err("its report names it in no plain word".into());
        }
        let name = format!("{}.{}", place.campaign, self.kit);
        let tree = self
            .channel
            .revision(place.host, &name, digest, self.scratch)?;
        tree.map(|tree| {
            let own = lay::whole(&tree)?;
            files::remove(&tree)?;
            Ok(own)
        })
        .transpose()
    }

    fn own(&self, place: &Place, digest: &str) -> Res<Tree> {
        self.revision(place, digest)?
            .ok_or_else(|| format!("the channel lacks its revision {}", short(digest)))
    }

    /// The revision that has passed its checks at PLACE and is not laid, with the number of its release. The host joins the next release with that one.
    fn ahead<'a>(&self, place: &Place<'a>) -> Res<Option<(u64, &'a str)>> {
        let Some(row) = place.passed else {
            return Ok(None);
        };
        let (Some(generation), Some(digest)) =
            (row["exercised"].as_u64(), row["exercised_digest"].as_str())
        else {
            return Ok(None);
        };
        let release = row["release"].as_u64().unwrap_or(generation / STEP);
        // Behind a stop of either one the directory counts.
        let row = self.head.as_ref().and_then(|head| head.kits.get(self.kit));
        let is_stopped = |n: Option<u64>| n.is_some_and(|n| row.is_some_and(|row| row.halted(n)));
        let laid = place.laid["digest"] == digest || generation % STEP == 0;
        let stopped = is_stopped(Some(release)) || is_stopped(place.laid["release"].as_u64());
        Ok((!laid && !stopped).then_some((release, digest)))
    }

    fn at(&mut self, place: &Place) -> Res<Vec<String>> {
        let row = place.laid;
        let digest = row["digest"].as_str().ok_or("its digest does not read")?;
        let release = row["release"].as_u64().ok_or("its release has no number")?;
        let names = |name: &str| {
            let names = row[name].as_array()?;
            let names = names.iter().map(|name| Some(name.as_str()?.to_owned()));
            names.collect::<Option<BTreeSet<String>>>()
        };
        let later = names("changed").ok_or("the names of what changed do not read")?;
        let (cut, ahead) = (lay::count(row, "changed"), self.ahead(place)?);
        self.base(release)?;
        let plain = self.bases[&release].0 == digest;
        let laid = match plain {
            true => None,
            false => Some(self.own(place, digest)?),
        };
        let (_, base) = &self.bases[&release];
        let laid = laid.as_ref().unwrap_or(base);
        let renewed = names("renewed");
        // An earlier store does not say it, nor does a report that has no room.
        let doubt = match renewed {
            None => ". Its report does not say which files each lay writes anew, and one of those stops no lay here",
            Some(_) => "",
        };
        let renewed = renewed.unwrap_or_default();
        let mut said = Vec::new();
        // What the host joins with this tree, and what the campaign changed in that.
        let (own, now) = match ahead {
            Some((_, own)) => (own, Some(self.own(place, own)?)),
            None => (digest, None),
        };
        let now = now.as_ref().unwrap_or(laid);
        let mut to = self.new.clone();
        let mut carried = false;
        if (ahead.is_some() || !plain) && !self.holds.contains(own) {
            let named = self.holds.iter();
            let named = named.filter_map(|digest| self.revision(place, digest).transpose());
            let named = named.collect::<Res<Vec<_>>>()?;
            // The host takes the one that is nearest to this tree.
            let nearest = named.iter().min_by_key(|base| {
                let paths: BTreeSet<_> = base.keys().chain(self.new.keys()).collect();
                let differ = |path: &&&String| base.get(**path) != self.new.get(**path);
                paths.iter().filter(differ).count()
            });
            match (nearest, ahead) {
                (None, _) if !self.holds.is_empty() => {
                    said.push(format!(
                        "it has its own revision {}, and this tree names revisions of others alone, so no lay comes. Name {own} too where the tree \
                         holds what this campaign changed",
                        short(own)
                    ));
                    return Ok(said);
                }
                (None, Some((waits, _))) => {
                    said.push(format!(
                        "release {waits} waits there with its own revision {} and is not laid, so this tree waits behind it. A `stop` of release {waits} \
                         ends that wait, where this tree holds all of it",
                        short(own)
                    ));
                    return Ok(said);
                }
                _ => {}
            }
            let (mine, both) =
                lay::apart(now, nearest.unwrap_or(base), &self.new, |_| false, &renewed);
            if !both.is_empty() {
                said.push(format!(
                    "it changed {} in its revision {}, and this tree has another form there, so no lay comes. The tree fits with the campaign's own \
                     form of each, or as one that holds that revision, by the name {own}{doubt}",
                    lay::list(&both),
                    short(own),
                ));
            }
            carried = !mine.is_empty();
            for (path, entry) in mine {
                match entry {
                    None => to.remove(path),
                    Some(entry) => to.insert(path.clone(), entry.clone()),
                };
            }
            to.retain(|path, _| !both.contains(path));
            let known = |path: &String| both.contains(path);
            to.extend(
                (laid.iter().filter(|(path, _)| known(path))).map(|(a, b)| (a.clone(), b.clone())),
            );
        }
        // A lay makes no directory of a file, and it takes no change of the campaign away that it did not judge.
        let ups = to.keys().filter(|path| !laid.contains_key(*path));
        let ups = ups.flat_map(|path| Path::new(path).ancestors().skip(1));
        let ups: BTreeSet<_> = ups.filter_map(Path::to_str).map(str::to_owned).collect();
        let ups = ups.into_iter();
        let ups: Vec<_> = ups
            .filter(|up| laid.contains_key(up) && !later.contains(up))
            .collect();
        if !ups.is_empty() {
            said.push(format!(
                "this tree makes a directory of {}, which is a file in release {release}, so no lay comes. It needs an earlier release without that file",
                lay::list(&ups)
            ));
        }
        let paths: BTreeSet<_> = laid.keys().chain(base.keys()).collect();
        let lost = |path: &&&String| {
            let (now, was, to) = (laid.get(**path), base.get(**path), to.get(**path));
            now != was
                && to == was
                && !later.contains(**path)
                && !(carried && renewed.contains(**path))
        };
        let lost: Vec<_> = paths
            .iter()
            .filter(lost)
            .map(|path| (*path).clone())
            .collect();
        if !lost.is_empty() {
            said.push(format!(
                "this tree takes away what it changed in {}, so no lay comes. A change goes only by the campaign's own hand",
                lay::list(&lost)
            ));
        }
        // The report has the names of these and not what stands there. A campaign's own program writes the lists anew behind each join.
        let meets = |path: &String| match renewed.contains(path) {
            true => carried || to.get(path) != laid.get(path),
            false => to.get(path) != laid.get(path),
        };
        let (lists, files): (Vec<_>, Vec<_>) =
            (later.into_iter().filter(meets)).partition(|path| renewed.contains(path));
        if !files.is_empty() {
            said.push(format!(
                "it changed {} behind what the channel has of it, and this tree changes it too. A lay comes only where both have the same bytes{doubt}",
                lay::list(&files),
            ));
        }
        if !lists.is_empty() {
            said.push(format!(
                "it changed {} by hand, which each lay writes anew. Where the lay has other bytes for it, it waits until its driver calls \
                 `kit-store revise {} {}` there",
                lay::list(&lists),
                place.campaign,
                self.kit,
            ));
        }
        let named = row["changed"].as_array().map_or(0, Vec::len);
        if cut > named {
            said.push(format!(
                "it changed {cut} files behind what the channel has of it, and its report has the names of {named}"
            ));
        }
        Ok(said)
    }
}

fn short(digest: &str) -> &str {
    digest.get(..12).unwrap_or(digest)
}
