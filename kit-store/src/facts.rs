//! What is known of a communication component at this host: which release the publisher has in force, which one lies here, which one the next
//! start gets, what each live process runs, and what work has ended on it. Each of these is an observation of its own.

use crate::attach::{self, Laid};
use crate::deployment::{self, Start};
use crate::direct;
use crate::files::{self, Res};
use crate::head::{Force, Head, Named, Row, Sealed};
use crate::host::{Config, Join, Top};
use crate::lay;
use crate::pass::{self, State, QUIET};
use crate::procs::{self, Table};
use crate::text::{parse_rfc3339, rfc3339, shown};
use crate::trial;
use crate::words;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The releases of a component whose words stay here. By these a host tells the build of a process.
const BRIEFS: usize = 32;
/// The most receipts that one look reads, the newest first.
const RECEIPTS: usize = 10_000;
/// How long the receipt of a process that is gone stays, for whoever asks what ran.
const GONE: Duration = Duration::from_secs(24 * 3600);
/// How far a time that this host wrote can lie ahead of its clock.
const SLACK: Duration = Duration::from_secs(60);

/// What the last valid head and its manifests say of a component here.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Known {
    serial: u64,
    /// When this host last read that head, and the end of its life.
    read: String,
    ends: String,
    active: Option<Named>,
    waits: Option<Sealed>,
    /// The manifests of these releases, by their numbers.
    briefs: BTreeMap<u64, Brief>,
    /// The last job of each unit that was seen to end, by the name of the unit. A job that runs now says nothing on that one.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    jobs: BTreeMap<String, Job>,
    /// Whether any process ever left a receipt that reads, in a place that these manifests name.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    receipt: bool,
}

/// A job of a unit that ended.
#[derive(Clone, Debug, Deserialize, Serialize)]
struct Job {
    /// The tree of its release.
    digest: String,
    /// Its start.
    at: String,
    result: String,
}

/// The part of a manifest that tells the processes of its release.
#[derive(Clone, Debug, Deserialize, Serialize)]
struct Brief {
    /// None: the release has no manifest of its own, and these are the words of the one whose way back it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    manifest: Option<String>,
    speaks: u64,
    hears: direct::Range,
    build: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    running: Option<direct::Running>,
}

impl Known {
    /// The releases here whose processes leave no receipt.
    fn uncounted(&self) -> Vec<u64> {
        let all = self
            .briefs
            .iter()
            .filter(|(_, brief)| brief.running.is_none());
        all.map(|(release, _)| *release).collect()
    }

    /// `release_of` returns the active release if its brief names `build`, and otherwise the highest generation that does.
    fn release_of(&self, build: &str) -> Option<u64> {
        let all = self.briefs.iter();
        let mut all = all.filter(|(_, brief)| brief.build == build);
        let active = self.active.as_ref().map(|active| active.generation);
        let own = all.clone().find(|(release, _)| Some(**release) == active);
        own.or_else(|| all.next_back()).map(|(release, _)| *release)
    }

    fn build(&self, release: Option<u64>) -> Option<String> {
        Some(self.briefs.get(&release?)?.build.clone())
    }

    /// Where the processes of the releases that are known here leave their receipts.
    fn places(&self) -> impl Iterator<Item = &direct::Running> {
        self.briefs
            .values()
            .filter_map(|brief| brief.running.as_ref())
    }
}

/// Notes what HEAD says of the component of JOIN. A kit that is no component has no such note.
pub fn note(top: &Top, config: &Config, join: &Join, force: &Force, state: &mut State) {
    let part = pass::part_of(join);
    // Where no head reads, the last word and its time stay.
    let Ok(Some(head)) = &force.head else { return };
    if force.hides(&join.kit) {
        return;
    }
    let last = state.known.remove(&part);
    let row = head.kits.get(&join.kit);
    if let Some(row) = row.filter(|row| row.direct.is_some()) {
        let known = seen(
            top,
            config,
            &join.kit,
            (head, row),
            last.unwrap_or_default(),
        );
        state.known.insert(part, known);
    }
}

fn seen(top: &Top, config: &Config, kit: &str, (head, row): (&Head, &Row), last: Known) -> Known {
    let mut known = Known {
        serial: head.serial,
        read: rfc3339(SystemTime::now()),
        ends: head.expires.clone(),
        active: row.stands.clone(),
        waits: row.sealed().cloned(),
        briefs: last.briefs,
        jobs: last.jobs,
        receipt: last.receipt,
    };
    let mut briefs = BTreeMap::new();
    for sealed in row.manifests() {
        let release = sealed.release.generation;
        let same = |brief: &&Brief| brief.manifest.as_ref() == Some(&sealed.manifest);
        // The words on its way back came with it, and each word stays below.
        if let Some(own) = known.briefs.get(&release).filter(same) {
            briefs.insert(release, own.clone());
            continue;
        }
        // One that does not read is the reason of the install that failed.
        let manifest = direct::manifest(&config.channel, kit, sealed, &top.scratch());
        if let Ok(direct::Manifest { said, .. }) = manifest {
            let way = said.recovery;
            let brief = Brief {
                manifest: Some(sealed.manifest.clone()),
                speaks: said.speaks,
                hears: said.hears,
                build: said.build,
                running: said.running,
            };
            briefs.insert(release, brief);
            briefs.entry(way.release).or_insert(Brief {
                manifest: None,
                speaks: way.speaks,
                hears: way.hears,
                build: way.build,
                running: way.running,
            });
        }
    }
    // A session can live through many releases, and its receipt has the name of its build alone.
    for (release, brief) in std::mem::take(&mut known.briefs) {
        briefs.entry(release).or_insert(brief);
    }
    // Briefs for `row.stands_at()` and every generation in `row.manifests()` survive pruning even when `briefs.len()` exceeds `BRIEFS`.
    let mut keeps: BTreeSet<_> = row.manifests().map(|own| own.release.generation).collect();
    keeps.insert(row.stands_at());
    let past = briefs.keys().filter(|release| !keeps.contains(release));
    let past: Vec<_> = past.copied().collect();
    let more = briefs.len().saturating_sub(BRIEFS);
    for release in past.iter().take(more) {
        briefs.remove(release);
    }
    known.briefs = briefs;
    known
}

/// How the word begins on receipts that do not read.
pub const BLIND: &str = "the receipts";
/// What stands ahead of the names of files among them that do not read. A process that was killed in its write leaves one, and only its removal ends that.
pub const REMOVE: &str = "Remove each once its process is gone: ";
/// The most receipts that do not read which one look names.
const NAMED: usize = 3;

/// One process of the component, and how this host knows of it.
#[derive(Serialize)]
struct Loaded {
    /// None: something holds this release, and no start and no receipt says which process that is.
    pid: Option<u32>,
    start_ticks: Option<u64>,
    at: String,
    /// None: it runs a build of no release that is known here, or the campaign's own program.
    release: Option<u64>,
    build: Option<String>,
    /// Why the campaign's own program started in the place of the release.
    own: Option<String>,
}

/// The processes of a component, why a place of receipts does not read, and which receipts in one that reads do not.
type Lives = (Vec<Loaded>, Vec<String>, Vec<String>);

/// The processes that the launchers of JOIN started, those that hold a release which such a start took, and those that left a receipt, with what kept
/// receipts from being read. OWN is the tree that the next start gets.
fn loaded(
    top: &Top,
    join: &Join,
    known: &Known,
    own: Option<&str>,
    table: &mut Table,
) -> Res<Lives> {
    let (mut all, mut faults, mut torn) = (Vec::new(), Vec::new(), Vec::new());
    let key = pass::key_of(join);
    let store = top.store(&join.campaign, &join.kit);
    let starts =
        deployment::starts(&store, &key).map_err(|why| format!("the starts do not read: {why}"))?;
    let mut met = BTreeSet::new();
    for start in starts.iter().rev() {
        let Some((pid, ticks)) = start.lives(table) else {
            continue;
        };
        if !met.insert(pid) {
            continue;
        }
        let release = start.generation.filter(|_| start.fallback.is_none());
        let release = release
            .map(|own| pass::base_of(top, &key, own))
            .transpose()?;
        all.push(Loaded {
            pid: Some(pid),
            start_ticks: Some(ticks),
            at: start.at.clone(),
            release,
            build: known.build(release),
            own: start.fallback.clone(),
        });
    }
    // A start can end and leave a child at work, which holds the release as long as it lives.
    let held =
        deployment::leased(&store, own).map_err(|why| format!("the leases do not read: {why}"))?;
    for digest in held {
        let mut last = starts.iter().rev().filter(|start| start.fallback.is_none());
        let start = last.find(|start| start.digest.as_ref() == Some(&digest));
        let release = start.and_then(|start| pass::base_of(top, &key, start.generation?).ok());
        if release.is_none() || !all.iter().any(|row| row.release == release) {
            all.push(Loaded {
                pid: None,
                start_ticks: None,
                at: start.map_or_else(String::new, |start| start.at.clone()),
                release,
                build: known.build(release),
                own: None,
            });
        }
    }
    for running in known.places().collect::<BTreeSet<_>>() {
        match receipts(running, table) {
            Err(why) => faults.push(format!("{BLIND} in {} do not read: {why}", running.place)),
            Ok((rows, blind, older)) => {
                torn.extend((older > 0).then(|| {
                    format!("{BLIND} in {} do not read: {older} files are older than the {RECEIPTS} newest ones, which one look reads", running.place)
                }));
                all.extend(rows.into_iter().map(|(pid, own)| Loaded {
                    pid: Some(pid),
                    start_ticks: Some(own.ticks),
                    at: own.at,
                    release: known.release_of(&own.build),
                    build: Some(own.build),
                    own: None,
                }));
                let named = blind.iter().take(NAMED).cloned().collect::<Vec<_>>();
                let named = named.join("; ");
                let place = &running.place;
                torn.extend((!blind.is_empty()).then(|| {
                    format!(
                        "{BLIND} in {place} do not read: {} of them. {REMOVE}{named}",
                        blind.len()
                    )
                }));
            }
        }
    }
    all.sort_by_key(|row| row.pid);
    all.dedup_by_key(|row| (row.pid, row.start_ticks, row.release));
    Ok((all, faults, torn))
}

/// What a process left in the place of RUNNING at its start.
struct Receipt {
    /// Its number, which is the one in its box for a session in one.
    pid: u32,
    ticks: u64,
    build: String,
    at: String,
}

impl Receipt {
    /// None: the file is gone since the listing.
    fn read(file: &Path, running: &direct::Running) -> Res<Option<Receipt>> {
        let text = match fs::read(file) {
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            text => text.map_err(|why| why.to_string())?,
        };
        let row: Value = serde_json::from_slice(&text).map_err(|_| "it is no whole JSON")?;
        let lacks = |name: &str| format!("it has no `{name}`");
        let pid = row["pid"].as_u64().and_then(|pid| u32::try_from(pid).ok());
        let (ticks, build) = (row["start_ticks"].as_u64(), row[&*running.build].as_str());
        Ok(Some(Receipt {
            pid: pid.ok_or_else(|| lacks("pid"))?,
            ticks: ticks.ok_or_else(|| lacks("start_ticks"))?,
            build: build.ok_or_else(|| lacks(&running.build))?.to_owned(),
            at: row["at"].as_str().unwrap_or_default().to_owned(),
        }))
    }
}

/// The files in the place of RUNNING with the time of each one's last write, the newest first. A name that begins with a dot is none of them: a writer has it
/// there until the receipt is whole.
fn left(running: &direct::Running) -> Res<Vec<(SystemTime, PathBuf)>> {
    let home = std::env::var_os("HOME").ok_or("HOME is unset")?;
    let place = Path::new(&home).join(&running.place);
    let names = match fs::read_dir(&place) {
        // No process has left one yet.
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        names => names.map_err(|why| why.to_string())?,
    };
    // A pipe there would hold this look for good.
    let file = |name: fs::DirEntry| {
        let whole = !name.file_name().to_string_lossy().starts_with('.');
        let at = name.metadata().ok().filter(|own| whole && own.is_file())?;
        Some((at.modified().ok()?, name.path()))
    };
    let mut all: Vec<_> = names.flatten().filter_map(file).collect();
    all.sort_by(|a, b| b.cmp(a));
    Ok(all)
}

/// Whether a file of the time AT that does not read can be the receipt of a process that lives. One that is written now reads at the next look, and no process
/// of an earlier boot lives.
fn can_live(at: SystemTime, boot: Option<SystemTime>) -> bool {
    let whole = match at.elapsed() {
        Ok(age) => age >= SLACK,
        Err(ahead) => ahead.duration() > SLACK,
    };
    whole && boot.is_none_or(|boot| at + SLACK >= boot)
}

/// `Receipts` groups live processes' `(pid, receipt)` pairs, diagnostics for unusable receipt files, and the count of files older than the newest `RECEIPTS`.
type Receipts = (Vec<(u32, Receipt)>, Vec<String>, usize);

/// What the place of RUNNING says of the processes that live.
fn receipts(running: &direct::Running, table: &mut Table) -> Res<Receipts> {
    let (mut all, mut blind) = (Vec::new(), Vec::new());
    let boot = procs::began();
    let files = left(running)?;
    let older = files.len().saturating_sub(RECEIPTS);
    for (at, file) in files.into_iter().take(RECEIPTS) {
        match Receipt::read(&file, running) {
            Ok(own) => {
                all.extend(own.and_then(|own| Some((table.find(own.pid, own.ticks)?, own))));
            }
            Err(why) if can_live(at, boot) => {
                let name = file.file_name().unwrap_or_default().to_string_lossy();
                blind.push(format!("{}: {why}", shown(&name)));
            }
            Err(_) => {}
        }
    }
    Ok((all, blind, older))
}

/// Takes away the receipts of processes that are gone, for each component of this host, and notes whether a process ever left one. Many campaigns have one
/// place, and this looks at it once. A place that does not read stands in `unread` of each report.
pub fn sweep(state: &mut State) {
    let places: BTreeSet<_> = state.known.values().flat_map(Known::places).collect();
    let read = places
        .into_iter()
        .filter(|running| clear(running).unwrap_or(false));
    let read: BTreeSet<_> = read.cloned().collect();
    for known in state.known.values_mut() {
        known.receipt = known.receipt || known.places().any(|running| read.contains(running));
    }
}

/// Takes away each receipt in the place of RUNNING that is a day old and whose process is gone, so the look at the newest ones meets each process
/// that lives. A file that is no receipt stays. The answer says whether one of them read.
fn clear(running: &direct::Running) -> Res<bool> {
    let old = |at: &SystemTime| at.elapsed().is_ok_and(|age| age >= GONE);
    let mut table = Table::default();
    let all = left(running)?;
    let one = |(_, file): &(SystemTime, PathBuf)| {
        Receipt::read(file, running).is_ok_and(|own| own.is_some())
    };
    let read = all.iter().any(one);
    for (_, file) in all.into_iter().filter(|(at, _)| old(at)) {
        let own = Receipt::read(&file, running).ok().flatten();
        if own.is_some_and(|own| table.find(own.pid, own.ticks).is_none()) {
            files::remove(&file)?;
        }
    }
    Ok(read)
}

/// The release that the next start of a join gets.
#[derive(Clone)]
struct Selected {
    release: u64,
    generation: u64,
    digest: String,
    /// Since when. None: nothing here says it.
    at: Option<String>,
}

fn selected(top: &Top, join: &Join) -> Res<Option<Selected>> {
    let key = pass::key_of(join);
    let Some((generation, digest)) = pass::what_runs(top, join)? else {
        return Ok(None);
    };
    let release = pass::base_of(top, &key, generation)?;
    // If a pass selects a release between the two reads, `at` can reflect that release's `exercised_at`.
    let at = pass::observed(top, &key)?.and_then(|seen| seen.exercised_at);
    Ok(Some(Selected {
        release,
        generation,
        digest,
        at,
    }))
}

/// What work has ended on the selected release, and how a job of it failed, by the count of a trial: the login keeps the end of a unit's last start
/// alone, so of each unit that one counts, and it has to end well. None: nobody has seen any, or nothing counts it. The second value says whether a start of it has
/// ended by a launcher, which leaves no word on how.
fn used(
    (top, config): (&Top, &Config),
    join: &Join,
    own: &Selected,
    jobs: &BTreeMap<String, Job>,
    table: &mut Table,
) -> Res<(Option<Value>, bool)> {
    let Selected {
        release,
        generation,
        digest,
        at,
    } = own;
    let Some(since) = at else {
        return Ok((None, false));
    };
    let store = top.store(&join.campaign, &join.kit);
    if join.used.is_some() {
        let tree = store.join("releases").join(digest);
        let said = match lay::used(top, join, &tree, *generation, since)? {
            Ok(said) => said,
            Err(why) => {
                let used = json!({"release": release, "count": 0, "since": since, "failed": why});
                return Ok((Some(used), false));
            }
        };
        let last = said.lines().last().unwrap_or_default().trim();
        let count: u64 = last
            .parse()
            .map_err(|_| format!("`used` printed no count: {last}"))?;
        let used = json!({"release": release, "count": count, "since": since});
        return Ok(((count > 0).then_some(used), false));
    }
    if join.tree.is_some() {
        return Ok((None, false));
    }
    let key = pass::key_of(join);
    let mut starts =
        deployment::starts(&store, &key).map_err(|why| format!("the starts do not read: {why}"))?;
    began(&mut starts);
    starts.retain(|start| {
        let own =
            start.fallback.is_none() && start.at >= *since && start.digest.as_ref() == Some(digest);
        own && start.lives(table).is_none()
    });
    let mut jobs = jobs.clone();
    jobs.extend(ended(config, join, &starts)?);
    jobs.retain(|_, job| job.digest == *digest && job.at >= *since);
    starts.retain(|start| join.units.values().all(|program| *program != start.program));
    let (well, failed): (Vec<_>, Vec<_>) =
        jobs.iter().partition(|(_, job)| job.result == "success");
    let ended = !starts.is_empty();
    if jobs.is_empty() {
        return Ok((None, ended));
    }
    let last = well.iter().map(|(_, job)| &job.at).max();
    let count = well.len();
    let mut used = json!({"release": release, "count": count, "since": since, "at": last});
    let line = |(unit, job): &(&String, &Job)| {
        let Job { at, result, .. } = job;
        format!("{unit} ended with the result {result}, by its start of {at}")
    };
    let failed: Vec<_> = failed.iter().map(line).collect();
    if !failed.is_empty() {
        used["failed"] = failed.join("; ").into();
    }
    Ok((Some(used), ended))
}

/// `began` removes each release start whose `pid`, `start_ticks` and `boot` match those of a start with a `fallback`.
fn began(starts: &mut Vec<Start>) {
    let process = |start: &Start| Some((start.pid, start.start_ticks?, start.boot.clone()?));
    let fell = starts.iter().filter(|start| start.fallback.is_some());
    let fell: BTreeSet<_> = fell.filter_map(process).collect();
    starts.retain(|start| {
        start.fallback.is_some() || process(start).is_none_or(|own| !fell.contains(&own))
    });
}

/// The last job of each unit of JOIN that has ended, by its start among STARTS.
fn ended(config: &Config, join: &Join, starts: &[Start]) -> Res<BTreeMap<String, Job>> {
    let last = trial::last_runs(config, join)?;
    let job = |start: &Start| {
        let (unit, result) = last.get(&start.pid.to_string())?;
        let job = Job {
            digest: start.digest.clone()?,
            at: start.at.clone(),
            result: result.clone(),
        };
        Some((unit.clone(), job))
    };
    Ok(starts.iter().filter_map(job).collect())
}

/// Notes the last job of each unit that ended by now, for each component of JOINS. What does not read stands in `unread` of the report.
pub fn remember(top: &Top, config: &Config, joins: &[Laid], state: &mut State) {
    let mut table = Table::default();
    let joins = joins.iter().filter_map(|laid| laid.join.as_ref());
    for join in joins.filter(|join| config.units && !join.units.is_empty()) {
        let Some(known) = state.known.get_mut(&pass::part_of(join)) else {
            continue;
        };
        let store = top.store(&join.campaign, &join.kit);
        let Ok(mut starts) = deployment::starts(&store, &pass::key_of(join)) else {
            continue;
        };
        began(&mut starts);
        starts.retain(|start| start.lives(&mut table).is_none());
        let ended = ended(config, join, &starts).unwrap_or_default();
        known.jobs.extend(ended);
        known.jobs.retain(|unit, _| join.units.contains_key(unit));
    }
}

/// The facts on JOIN by STATE.
fn facts(
    (top, config): (&Top, &Config),
    laid: &Laid,
    join: &Join,
    state: &State,
    table: &mut Table,
) -> (Value, Vec<String>, Vec<String>) {
    let part = pass::part_of(join);
    let known = state.known.get(&part).cloned().unwrap_or_default();
    // A fact that did not read is unknown, and no other fact takes its place.
    let mut unread = Vec::new();
    let mut read = |fact: Res<Value>| {
        fact.unwrap_or_else(|why| {
            unread.push(why);
            "unknown".into()
        })
    };
    let brief = |release: u64| known.briefs.get(&release);
    let named = |release: &Named| {
        let brief = brief(release.generation);
        json!({"release": release.generation, "digest": release.digest,
            "manifest": brief.map(|brief| &brief.manifest), "speaks": brief.map(|brief| brief.speaks),
            "hears": brief.map(|brief| brief.hears), "build": brief.map(|brief| &brief.build)})
    };
    let own = selected(top, join);
    let store = top.store(&join.campaign, &join.kit);
    let pinned = || deployment::pin(&store, &pass::key_of(join)).err();
    let starts = join.tree.is_none() && matches!(own, Ok(Some(_)));
    let refused = starts.then(pinned).flatten().map(|why| why.to_string());
    let next = own.clone().map(|own| match own {
        Some(own) if refused.is_none() => {
            json!({"release": own.release, "digest": own.digest, "at": own.at})
        }
        _ => Value::Null,
    });
    let mut ended = Value::Null;
    let work = match &own {
        Ok(Some(own)) => used((top, config), join, own, &known.jobs, table).map(|(used, end)| {
            ended = end.then_some(own.release).into();
            used.unwrap_or_else(|| "unknown".into())
        }),
        _ => Ok("unknown".into()),
    };
    // What is selected has passed its checks here. What waits says so itself.
    let mut here = Vec::new();
    if let Ok(Some(Selected {
        release,
        digest,
        at,
        ..
    })) = &own
    {
        let mut own =
            json!({"release": release, "digest": digest, "ready": refused.is_none(), "at": at});
        if let Some(why) = &refused {
            own["why"] = why.as_str().into();
        }
        here.push(own);
    }
    here.extend(state.installed.get(&part).map(|own| json!(own)));
    let next_tree = own.as_ref().ok().and_then(Option::as_ref);
    let next_tree = next_tree.map(|own| &*own.digest);
    let processes = loaded(top, join, &known, next_tree, table);
    let (processes, faults, torn) = match processes {
        Ok((rows, faults, torn)) => (Ok(json!(rows)), faults, torn),
        Err(why) => (Err(why), Vec::new(), Vec::new()),
    };
    let wanted = known.active.as_ref().map_or(0, |active| active.generation);
    let word = words::holds(top, join, wanted, false);
    let refusal =
        lay::row(top, join).and_then(|row| Some(row["refusal"]["why"].as_str()?.to_owned()));
    let fault = |name: &String| state.faults.get(name).map(|(_, why)| why.clone());
    let faults_of = [part.clone(), format!("channel for {part}")]
        .iter()
        .filter_map(fault)
        .collect::<Vec<_>>();
    let holds: BTreeSet<_> = (word.into_iter())
        .chain(refusal)
        .chain(state.held.get(&part).cloned())
        .chain(faults_of)
        .collect();
    let mut aside = Vec::new();
    let used = work.unwrap_or_else(|why| {
        aside.push(why);
        "unknown".into()
    });
    let row = json!({
        "campaign": join.campaign,
        "kit": join.kit,
        "published": {"active": known.active.as_ref().map(named), "waits": known.waits.as_ref().map(|own| named(&own.release))},
        "installed": here,
        "selected": read(next),
        "loaded": read(processes),
        "used": used,
        "refused": refused,
        "ended": ended,
        "receipt": known.receipt,
        "torn": torn,
        "uncounted": join.tree.as_ref().map(|_| known.uncounted()),
        "holds": holds,
        "changed": lay::row(top, join).map(|row| row["changed"].clone()),
        "changed_at": state.read_at,
        "closed": laid.is_closed(),
        "launchers": attach::obstacles(laid),
        "head": {"serial": known.serial, "read": known.read, "ends": known.ends},
    });
    // For a tree with `own == Ok(None)`, a subscription check can add an error to `unread` while preserving `row`.
    if join.tree.is_some() && matches!(own, Ok(None)) {
        unread.extend(pass::observed(top, &pass::key_of(join)).err());
    }
    (row, unread, aside.into_iter().chain(faults).collect())
}

fn texts(all: &Value) -> Vec<String> {
    let all = all.as_array().into_iter().flatten();
    all.filter_map(|text| Some(text.as_str()?.to_owned()))
        .collect()
}

/// Whether one of LINES says that receipts do not read. Nothing says then which processes live, since these can be of any one.
fn is_blind(lines: &[String]) -> bool {
    lines.iter().any(|why| why.starts_with(BLIND))
}

/// Whether the next start of KIT for CAMPAIGN gets the active release, and whether the process PID runs it, with each fact. The status is 0 for a
/// yes, 1 for a no and 2 where a fact that decides is not known.
pub fn effective(top: &Top, campaign: &str, kit: &str, pid: Option<u32>) -> Res<(u8, Value)> {
    let laid: Laid = files::read(&top.laid(campaign, kit))?;
    let join = laid.join.as_ref().ok_or("the join did not finish")?;
    let state = State::of(top);
    let (mut row, unread, aside) = facts(
        (top, &top.config()?),
        &laid,
        join,
        &state,
        &mut Table::default(),
    );
    let (mut no, mut open) = (Vec::new(), unread);
    let decides = |why: &String| pid.is_some() && why.starts_with(BLIND);
    let (blind, mut aside): (Vec<_>, Vec<_>) = aside.into_iter().partition(decides);
    open.extend(blind);
    let active = row["published"]["active"]["release"].as_u64();
    let selected = &row["selected"];
    let past = |at: &Value, time: Duration| {
        let at = at.as_str().and_then(parse_rfc3339);
        at.is_none_or(|at| at + time <= SystemTime::now())
    };
    let ahead = |at: &Value| {
        let at = at.as_str().and_then(parse_rfc3339);
        at.is_some_and(|at| at > SystemTime::now() + SLACK)
    };
    match active {
        None => open.push(format!(
            "{kit} is no component here by any head that this host has read"
        )),
        // A stop or an activation can have come since.
        Some(_) if past(&row["head"]["read"], QUIET) => open.push(format!(
            "this host has read no head since {}",
            row["head"]["read"].as_str().unwrap_or("its setup")
        )),
        // The clock of this host went back since, so nothing says how old that word is.
        Some(_) if ahead(&row["head"]["read"]) => open.push(format!(
            "this host read its last head at {}, which is ahead of its clock",
            row["head"]["read"].as_str().unwrap_or_default()
        )),
        Some(_) if past(&row["head"]["ends"], Duration::ZERO) => {
            open.push("the last head that this host read has ended".into())
        }
        Some(active) => match selected["release"].as_u64() {
            Some(own) if own != active => no.push(format!(
                "release {own} is selected, and release {active} is active"
            )),
            None if selected.is_null() => no.push(match row["refused"].as_str() {
                Some(why) => {
                    format!("no launcher starts a release, and release {active} is active: {why}")
                }
                None => format!("no release is selected, and release {active} is active"),
            }),
            _ => {}
        },
    }
    // The release is in force beside each of these, so none is a reason to give no work.
    let changed = row["changed"].as_array().into_iter().flatten();
    let changed = changed.filter_map(Value::as_str);
    let at = row["changed_at"].as_str().unwrap_or_default();
    let mut beside: Vec<_> = changed
        .map(|path| format!("{path} was changed here by the look of {at}, and each lay keeps that"))
        .collect();
    if row["used"]["release"].as_u64() == active {
        beside.extend(row["used"]["failed"].as_str().map(|why| {
            format!(
                "the last work on release {} failed here: {why}",
                active.unwrap_or_default()
            )
        }));
    }
    // Such a file can be of another process, and it says nothing on the next start.
    beside.extend(texts(&row["torn"]));
    beside.append(&mut aside);
    let launchers = row["launchers"].as_array().into_iter().flatten();
    no.extend(launchers.filter_map(|why| Some(why.as_str()?.to_owned())));
    if let Some(pid) = pid {
        let rows = row["loaded"].as_array().into_iter().flatten();
        let mut own: Vec<_> = rows.filter(|row| row["pid"] == pid).collect();
        // A process can have a start and a receipt, and one that names no release says nothing against the other.
        own.sort_by_key(|row| row["release"].is_null());
        match (own.first(), active) {
            (None, _) => {
                open.push(format!("this store has no word on process {pid}"));
            }
            (Some(row), Some(active)) => match (row["release"].as_u64(), row["own"].as_str()) {
                (Some(own), _) if own == active => {}
                (Some(own), _) => no.push(format!(
                    "process {pid} runs release {own}, and release {active} is active"
                )),
                (None, Some(why)) => no.push(format!(
                    "process {pid} runs the campaign's own program: {why}"
                )),
                (None, None) => no.push(format!(
                    "process {pid} runs the build {}, which no release here has",
                    row["build"].as_str().unwrap_or("of no name")
                )),
            },
            (Some(_), None) => {}
        }
    }
    // Whoever reads this list alone would take a process behind such a file for one that is gone.
    if is_blind(&open) || is_blind(&beside) {
        row["loaded"] = "unknown".into();
    }
    let status = match (no.is_empty(), open.is_empty()) {
        (false, _) => 1,
        (true, false) => 2,
        (true, true) => 0,
    };
    row["answer"] = ["yes", "no", "unknown"][usize::from(status)].into();
    row["why"] = no.into_iter().chain(open).collect();
    row["beside"] = beside.into();
    Ok((status, row))
}

/// The facts on each component of JOINS, for the report of this host, with a line for each one whose work failed. It counts the processes of each
/// release.
pub fn rows(
    top: &Top,
    config: &Config,
    joins: &[Laid],
    state: &State,
) -> (Vec<Value>, Vec<String>) {
    let joins = joins
        .iter()
        .filter_map(|laid| Some((laid, laid.join.as_ref()?)));
    let joins = joins.filter(|(_, join)| state.known.contains_key(&pass::part_of(join)));
    let mut table = Table::default();
    let row = |(laid, join): (&Laid, &Join)| {
        let (mut row, mut unread, aside) = facts((top, config), laid, join, state, &mut table);
        unread.extend(aside);
        let mut count = BTreeMap::<String, u64>::new();
        for process in row["loaded"].as_array().into_iter().flatten() {
            let release = process["release"].as_u64();
            let name = release.map_or("other".into(), |release| release.to_string());
            *count.entry(name).or_default() += 1;
        }
        // Receipts that do not read can be of any process.
        let torn = row.as_object_mut().and_then(|row| row.remove("torn"));
        unread.extend(texts(&torn.unwrap_or_default()));
        row["loaded"] = match row["loaded"].is_array() && !is_blind(&unread) {
            true => json!(count),
            false => "unknown".into(),
        };
        row["changed"] = row["changed"].as_array().map(Vec::len).into();
        row["unread"] = unread.into();
        row
    };
    let rows: Vec<_> = joins.map(row).collect();
    let line = |row: &Value| {
        let part = |name: &str| row[name].as_str().unwrap_or_default().to_owned();
        let (used, why) = (&row["used"], row["used"]["failed"].as_str()?);
        Some(format!(
            "{} {}: the last work on release {} FAILED: {why}",
            part("campaign"),
            part("kit"),
            used["release"]
        ))
    };
    let lines = rows.iter().filter_map(line).collect();
    (rows, lines)
}
