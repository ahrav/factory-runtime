//! A trial that a later one of its kit has overtaken: each host of its stage runs the later release, so none gives a word on it before the later one
//! ends. `advance` ends such a trial, and the head loses its row. The signed record of the release then says which one came in its place, as the last
//! words of `from`. Each build reads that text and keeps it.

use crate::back;
use crate::channel::{Channel, Parcel, When};
use crate::files::Res;
use crate::head::{age, host_of, names, Frozen, Row, Seen, Staged, ALL};
use crate::lay;
use crate::owed::Join;
use crate::pass::QUIET;
use crate::trial::{Trial, Verdict};
use crate::waits::Kind;
use serde_json::Value;
use std::path::Path;

/// The number of the later release follows.
const ENDED: &str = "Its trial ended, since each of its hosts ran release ";

/// A trial that can end.
pub struct Over {
    /// The release that has overtaken it.
    later: u64,
    /// The record of its release, and the version of that.
    own: Parcel,
    version: String,
}

impl Over {
    /// What `advance` says of the end of STAGED.
    pub fn line(&self, staged: &Staged) -> String {
        format!(
            "ends its trial: release {} or a later one is in use at each host of it: {}. A `stop` of that one passes over this release",
            self.later,
            names(&staged.hosts)
        )
    }

    /// Notes the end in the record of the release. The head is in force by then, and no host goes by these words.
    pub fn note(mut self, channel: &Channel, key: &Path, scratch: &Path) -> Res<()> {
        let release = &self.own.release;
        let name = format!("{}/releases/{}.json", release.kit, release.generation);
        let from = self.own.from.trim_end_matches('.');
        let from = (!from.is_empty()).then(|| format!("{from}. "));
        self.own.from = format!("{}{ENDED}{}", from.unwrap_or_default(), self.later);
        let file = scratch.join("overtaken");
        let put = || channel.put(&file, &name, When::Still(self.version));
        let why = match channel.seal(key, &self.own, &file).and_then(|()| put()) {
            Ok(true) => return Ok(()),
            Ok(false) => "another call changed it meanwhile".to_owned(),
            Err(why) => why,
        };
        Err(format!(
            "{name} does not say that the trial ended behind release {}: {why}",
            self.later
        ))
    }
}

/// Whether the trial STAGED of ROW can end in CHANNEL, which is the one AT of ALL. None: a host can still need it, something is known against it or a
/// later one, or a `stop` of the later one leads to it and to nothing as good.
pub fn find(
    (channel, all, at): (&Channel, &[Res<Seen>], usize),
    (kit, row): (&str, &Row),
    staged: &Staged,
    frozen: Option<&Frozen>,
    scratch: &Path,
) -> Res<Option<Over>> {
    // The release that stands can do harm, and this one is the better way back then.
    let held = |frozen: &Frozen| frozen.covers(kit) || frozen.harms().any(|harm| harm.0 == kit);
    let Some(stands) = &row.stands else {
        return Ok(None);
    };
    if frozen.is_some_and(held) || tried_elsewhere(all, at, kit) {
        return Ok(None);
    }
    let later = all[at].as_ref().ok();
    let Some(later) = later.and_then(|seen| by(seen, (kit, row), staged)) else {
        return Ok(None);
    };
    let object = format!("releases/{}", staged.release.generation);
    let own = channel.parcel(kit, &object, scratch)?;
    // An urgent release cures what stands.
    let Some((own, version)) = own.filter(|(own, _)| own.urgent.is_none()) else {
        return Ok(None);
    };
    // A join can have moved to the contract of this release since. A host that never had what stands needs its archive.
    let stands = channel.numbered(kit, stands, scratch)?;
    if stands.release.contract != own.release.contract
        || !back::has_tree(channel, kit, &stands, scratch)?
    {
        return Ok(None);
    }
    // Where a later release holds what a campaign changed while it ran this one, the way back to this one alone keeps that change.
    let last = row
        .trials()
        .last()
        .map_or(0, |last| last.release.generation);
    for n in own.release.generation + 1..=last {
        let read = channel.parcel(kit, &format!("releases/{n}"), scratch)?;
        if read.is_some_and(|(parcel, _)| !parcel.holds.is_empty()) {
            return Ok(None);
        }
    }
    Ok(Some(Over {
        later,
        own,
        version,
    }))
}

/// Whether another channel than the one AT has a release of KIT on trial, or does not read. `judge` asks the hosts of each channel about one shipment, so an
/// end in this one would change the trial in the other.
fn tried_elsewhere(all: &[Res<Seen>], at: usize, kit: &str) -> bool {
    let tries = |seen: &Seen| {
        let row = seen.head.as_ref().and_then(|head| head.kits.get(kit));
        row.is_some_and(|row| row.trials().next().is_some())
    };
    let mut others = all.iter().enumerate().filter(|(n, _)| *n != at);
    others.any(|(_, seen)| seen.as_ref().map_or(true, tries))
}

fn trials(report: &Value, kit: &str) -> Vec<Trial> {
    let all: Vec<Trial> = serde_json::from_value(report["trials"].clone()).unwrap_or_default();
    all.into_iter().filter(|trial| trial.kit == kit).collect()
}

/// The last release on trial in ROW that each host of STAGED may take and has in use, or runs a still later one in its place.
fn by(seen: &Seen, (kit, row): (&str, &Row), staged: &Staged) -> Option<u64> {
    let own = staged.release.generation;
    let reports = || seen.reports.iter().flatten();
    let everyone = staged.hosts.contains(ALL);
    let asked = |host: &str, report: Option<&Value>| {
        let has = report.is_none_or(|report| seen.has(report, kit) != Some(false));
        staged.hosts.contains(host) || everyone && has
    };
    // `forget` and a removal take a host out of the count. One that comes back takes the later release.
    let gone = |host: &String| seen.removed.contains_key(host);
    // A host whose word does not read can still be on this release.
    let torn = |host: &String| {
        let report = reports().find(|report| host_of(report) == host);
        !gone(host) && asked(host, report.or_else(|| seen.last.get(host)))
    };
    let mut lost = seen.lost.keys().chain(seen.strange.keys());
    let words = reports().filter(|report| asked(host_of(report), Some(report)));
    let words: Vec<_> = words.collect();
    let silent = |host: &String| {
        let told = words.iter().any(|report| host_of(report) == host);
        host != ALL && !told && !gone(host)
    };
    let fails = |trial: &Trial| {
        let known = trial.release >= own && row.trial(trial.release).is_some();
        known && matches!(trial.verdict, Verdict::Failed | Verdict::Slow)
    };
    if words.is_empty()
        || lost.any(torn)
        || staged.hosts.iter().any(silent)
        || reports().any(|report| trials(report, kit).iter().any(fails))
    {
        return None;
    }
    let later = row.trials().rev();
    let mut later = later.take_while(|later| later.release.generation > own);
    let over = later.find(|later| {
        let takes = staged.hosts.iter().all(|host| later.lists(host));
        takes && (words.iter()).all(|report| runs(report, (kit, row), later.release.generation))
    });
    over.map(|later| later.release.generation)
}

/// Whether each campaign of REPORT with the kit has LEAST in use, or a later release that is on trial in ROW, and no change of its own. What a campaign
/// changed while it ran the earlier release can keep the files of the one that stands out, and only the way back to the earlier one is open then. A report
/// names no campaign beside a trial, and one campaign has one release in use, so the two counts are the same where each has one.
fn runs(report: &Value, (kit, row): (&str, &Row), least: u64) -> bool {
    let at = report["at"].as_str().unwrap_or_default();
    let used = trials(report, kit).into_iter().filter(|trial| {
        let sound = match trial.verdict {
            Verdict::Passed => true,
            // A wait for a hand, a host or a channel can be the first word of a fault.
            Verdict::Waits => trial.kind(at) <= Kind::Publisher,
            _ => false,
        };
        sound && trial.in_use() && trial.release >= least && row.trial(trial.release).is_some()
    });
    let campaigns = back::campaigns(report, kit);
    let changed = campaigns.iter().any(|campaign| {
        let join = Join::of(report, campaign, kit);
        join.own()
            || join
                .directory
                .is_some_and(|row| lay::count(row, "changed") > 0)
    });
    let fresh = age(report).is_some_and(|age| age < QUIET);
    fresh
        && !changed
        && !report["faults"]["joins"].is_array()
        && !campaigns.is_empty()
        && used.count() == campaigns.len()
}

/// The release that RELEASE overtook. It ran at the same hosts, so it can be the cause of what RELEASE did there. This reads one record at most: that of
/// the last release ahead of RELEASE which the head does not name.
pub fn beside(
    channel: &Channel,
    (kit, row): (&str, &Row),
    release: u64,
    scratch: &Path,
) -> Option<u64> {
    let named = |n: u64| {
        let mut stops = row.halts();
        row.trial(n).is_some() || stops.any(|stop| stop.of == n || stop.generation == n)
    };
    let last = (row.stands_at() + 1..release).rev().find(|n| !named(*n))?;
    let read = channel.parcel(kit, &format!("releases/{last}"), scratch);
    let (parcel, _) = read.ok()??;
    let later = parcel.from.rsplit_once(ENDED)?.1;
    (later.parse() == Ok(release)).then_some(last)
}
