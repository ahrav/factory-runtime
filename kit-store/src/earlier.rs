//! The files of a kit's earlier releases, for a host that takes the kit for the first time. Another hand can have laid
//! those files there, and they are the kit's and no change of the campaign.
//!
//! The signed record of a release holds one digest of its whole tree. The digests of the single files come from its
//! archive, which the channel checks against that record.

use crate::channel::{Channel, Miss};
use crate::files::{self, Res};
use crate::host::{Join, Top};
use crate::lay::{self, Entry, Tree};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub struct Earlier<'a> {
    channel: &'a Channel,
    kit: &'a str,
    /// The release that is laid. Each one with a lower number is an earlier one.
    release: u64,
    scratch: PathBuf,
    /// The files of each archive that was read, one list for each, until the first lay stands. A file of the campaign's
    /// own is compared again at each try, and each archive is read once.
    lists: PathBuf,
    read: BTreeMap<u64, Res<Option<Tree>>>,
}

impl<'a> Earlier<'a> {
    pub fn of(channel: &'a Channel, top: &Top, join: &'a Join, release: u64) -> Earlier<'a> {
        Earlier {
            channel,
            kit: &join.kit,
            release,
            scratch: top.scratch(),
            lists: lay::lists(top, join),
            read: BTreeMap::new(),
        }
    }

    /// Whether an earlier release has the file PATH with these bytes, as a program or not. The newest is asked first.
    pub fn holds(&mut self, path: &str, now: &Entry) -> bool {
        (1..self.release).rev().any(|n| {
            if !self.read.contains_key(&n) {
                self.read.insert(n, self.list(n));
            }
            matches!(&self.read[&n], Ok(Some(tree)) if tree.get(path) == Some(now))
        })
    }

    /// The releases whose files do not read now, with the reason of the first.
    pub fn unread(&self) -> Option<String> {
        let mut faults = (self.read.iter()).filter_map(|(n, seen)| Some((n, seen.as_ref().err()?)));
        let (first, why) = faults.next()?;
        let more = match faults.count() {
            0 => String::new(),
            more => format!(" and {more} more"),
        };
        Some(format!("release {first}{more} does not read now: {why}"))
    }

    /// None: the channel has no release of the number N, or its archive was taken out.
    fn list(&self, n: u64) -> Res<Option<Tree>> {
        let file = self.lists.join(format!("{n}.json"));
        // Another key can stand here because the last one was stolen, and then that one has no word on a release.
        let of = (self.channel.source.clone(), self.channel.key.clone());
        let kept: Option<((String, String), Tree)> = files::optional(&file).ok().flatten();
        if let Some((_, tree)) = kept.filter(|(kept, _)| *kept == of) {
            return Ok(Some(tree));
        }
        let object = format!("releases/{n}");
        let Some((parcel, _)) = self.channel.parcel(self.kit, &object, &self.scratch)? else {
            return Ok(None);
        };
        let sent = match self.channel.fetch(&parcel, &self.scratch) {
            // A release that gives no tree was laid at no host.
            Ok(None) | Err(Miss::Release(_)) => return Ok(None),
            sent => sent?,
        };
        let Some(sent) = sent else { return Ok(None) };
        let tree = lay::whole(&sent)?;
        files::remove(&sent)?;
        files::directory(&self.lists)?;
        files::save(&file, &(of, &tree))?;
        Ok(Some(tree))
    }
}
