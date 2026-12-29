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
use crate::procs::Table;
use crate::text::{parse_rfc3339, rfc3339};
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
    while briefs.len() > BRIEFS {
        briefs.pop_first();
    }
    known.briefs = briefs;
    known
}

/// How the word begins on receipts that do not read.
const BLIND: &str = "the receipts";

/// One process of the component, and how this host knows of it.
#[derive(Serialize)]
struct Loaded {
    pid: u32,
    start_ticks: u64,
    at: String,
    /// None: it runs a build of no release that is known here, or the campaign's own program.
    release: Option<u64>,
    build: Option<String>,
    /// Why the campaign's own program started in the place of the release.
    own: Option<String>,
}

/// The processes that the launchers of JOIN started, and those that left a receipt, with what kept receipts from being read.
fn loaded(
    top: &Top,
    join: &Join,
    known: &Known,
    table: &mut Table,
) -> Res<(Vec<Loaded>, Vec<String>)> {
    let (mut all, mut faults) = (Vec::new(), Vec::new());
    let key = pass::key_of(join);
    let store = top.store(&join.campaign, &join.kit);
    let starts =
        deployment::starts(&store, &key).map_err(|why| format!("the starts do not read: {why}"))?;
    let mut met = BTreeSet::new();
    for start in starts.into_iter().rev() {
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
            pid,
            start_ticks: ticks,
            at: start.at,
            release,
            build: release.and_then(|n| Some(known.briefs.get(&n)?.build.clone())),
            own: start.fallback,
        });
    }
    for running in known.places().collect::<BTreeSet<_>>() {
        match receipts(running, table) {
            Err(why) => faults.push(format!("{BLIND} in {} do not read: {why}", running.place)),
            Ok(rows) => all.extend(rows.into_iter().map(|(pid, own)| {
                let mut briefs = known.briefs.iter();
                let release = briefs.find(|(_, brief)| brief.build == own.build);
                Loaded {
                    pid,
                    start_ticks: own.ticks,
                    at: own.at,
                    release: release.map(|(release, _)| *release),
                    build: Some(own.build),
                    own: None,
                }
            })),
        }
    }
    all.sort_by_key(|row| row.pid);
    all.dedup_by_key(|row| (row.pid, row.start_ticks, row.release));
    Ok((all, faults))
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
    fn read(file: &Path, running: &direct::Running) -> Option<Receipt> {
        // One that is written now does not read, and counts at the next look.
        let row: Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
        Some(Receipt {
            pid: u32::try_from(row["pid"].as_u64()?).ok()?,
            ticks: row["start_ticks"].as_u64()?,
            build: row[&*running.build].as_str()?.to_owned(),
            at: row["at"].as_str().unwrap_or_default().to_owned(),
        })
    }
}

/// The files in the place of RUNNING with the time of each one's last write, the newest first.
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
        let at = name.metadata().ok().filter(fs::Metadata::is_file)?;
        Some((at.modified().ok()?, name.path()))
    };
    let mut all: Vec<_> = names.flatten().filter_map(file).collect();
    all.sort_by(|a, b| b.cmp(a));
    Ok(all)
}

/// Each receipt in the place of RUNNING whose process lives, with the number that this has here.
fn receipts(running: &direct::Running, table: &mut Table) -> Res<Vec<(u32, Receipt)>> {
    let files = left(running)?.into_iter().take(RECEIPTS);
    let own = files.filter_map(|(_, file)| Receipt::read(&file, running));
    let own = own.filter_map(|own| Some((table.find(own.pid, own.ticks)?, own)));
    Ok(own.collect())
}

/// Takes away the receipts of processes that are gone, for each component of this host. Many campaigns have one place, and this looks at it once. A place
/// that does not read stands in `unread` of each report.
pub fn sweep(state: &State) {
    let places: BTreeSet<_> = state.known.values().flat_map(Known::places).collect();
    for running in places {
        let _ = clear(running);
    }
}

/// Takes away each receipt in the place of RUNNING that is a day old and whose process is gone, so the look at the newest ones meets each process
/// that lives. A file that is no receipt stays.
fn clear(running: &direct::Running) -> Res<()> {
    let old = |at: &SystemTime| at.elapsed().is_ok_and(|age| age >= GONE);
    let mut table = Table::default();
    for (_, file) in left(running)?.into_iter().filter(|(at, _)| old(at)) {
        let own = Receipt::read(&file, running);
        if own.is_some_and(|own| table.find(own.pid, own.ticks).is_none()) {
            files::remove(&file)?;
        }
    }
    Ok(())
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
    let Some((generation, digest)) = pass::what_runs(top, join)? else {
        return Ok(None);
    };
    let key = pass::key_of(join);
    let release = pass::base_of(top, &key, generation)?;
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
) -> (Value, Vec<String>) {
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
    let next = own.clone().map(|own| match own {
        Some(own) => json!({"release": own.release, "digest": own.digest, "at": own.at}),
        None => Value::Null,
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
        here.push(json!({"release": release, "digest": digest, "ready": true, "at": at}));
    }
    here.extend(state.installed.get(&part).map(|own| json!(own)));
    let processes = loaded(top, join, &known, table);
    let (processes, faults) = match processes {
        Ok((rows, faults)) => (Ok(json!(rows)), faults),
        Err(why) => (Err(why), Vec::new()),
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
    let row = json!({
        "campaign": join.campaign,
        "kit": join.kit,
        "published": {"active": known.active.as_ref().map(named), "waits": known.waits.as_ref().map(|own| named(&own.release))},
        "installed": here,
        "selected": read(next),
        "loaded": read(processes),
        "used": read(work),
        "ended": ended,
        "holds": holds,
        "changed": lay::row(top, join).map(|row| row["changed"].clone()),
        "changed_at": state.read_at,
        "closed": laid.is_closed(),
        "launchers": attach::obstacles(laid),
        "head": {"serial": known.serial, "read": known.read, "ends": known.ends},
    });
    unread.extend(faults);
    (row, unread)
}

/// Whether the next start of KIT for CAMPAIGN gets the active release, and whether the process PID runs it, with each fact. The status is 0 for a
/// yes, 1 for a no and 2 where a fact that decides is not known.
pub fn effective(top: &Top, campaign: &str, kit: &str, pid: Option<u32>) -> Res<(u8, Value)> {
    let laid: Laid = files::read(&top.laid(campaign, kit))?;
    let join = laid.join.as_ref().ok_or("the join did not finish")?;
    let state = State::of(top);
    let (mut row, unread) = facts(
        (top, &top.config()?),
        &laid,
        join,
        &state,
        &mut Table::default(),
    );
    let (mut no, mut open) = (Vec::new(), unread);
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
            None if selected.is_null() => no.push(format!(
                "no release is selected, and release {active} is active"
            )),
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
    let launchers = row["launchers"].as_array().into_iter().flatten();
    no.extend(launchers.filter_map(|why| Some(why.as_str()?.to_owned())));
    if let Some(pid) = pid {
        let rows = row["loaded"].as_array().into_iter().flatten();
        let mut own: Vec<_> = rows.filter(|row| row["pid"] == pid).collect();
        // A process can have a start and a receipt, and one that names no release says nothing against the other.
        own.sort_by_key(|row| row["release"].is_null());
        match (own.first(), active) {
            (None, _) => open.push(format!("this store has no word on process {pid}")),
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
        let (mut row, unread) = facts((top, config), laid, join, state, &mut table);
        let mut count = BTreeMap::<String, u64>::new();
        for process in row["loaded"].as_array().into_iter().flatten() {
            let release = process["release"].as_u64();
            let name = release.map_or("other".into(), |release| release.to_string());
            *count.entry(name).or_default() += 1;
        }
        // Receipts that do not read can be of any process.
        row["loaded"] =
            match row["loaded"].is_array() && !unread.iter().any(|why| why.starts_with(BLIND)) {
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
