//! What is known of a communication component at this host: which release the publisher has in force, which one lies here, which one the next
//! start gets, what each live process runs, and what work has ended on it. Each of these is an observation of its own.

use crate::attach::{self, Laid};
use crate::deployment;
use crate::direct;
use crate::files::{self, Res};
use crate::head::{Force, Head, Named, Row, Sealed};
use crate::host::{Config, Join, Top};
use crate::lay;
use crate::pass::{self, State, QUIET};
use crate::text::{parse_rfc3339, rfc3339};
use crate::words;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The most receipts that one look reads.
const RECEIPTS: usize = 10_000;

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
}

/// The part of a manifest that tells the processes of its release.
#[derive(Clone, Debug, Deserialize, Serialize)]
struct Brief {
    manifest: String,
    speaks: u64,
    hears: direct::Range,
    build: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    running: Option<direct::Running>,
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
    };
    let named = [
        row.stands_at(),
        known.waits.as_ref().map_or(0, |own| own.release.generation),
    ];
    known.briefs.retain(|release, _| named.contains(release));
    for sealed in row.sealed().into_iter().chain(row.active()) {
        let release = sealed.release.generation;
        if known
            .briefs
            .get(&release)
            .is_some_and(|brief| brief.manifest == sealed.manifest)
        {
            continue;
        }
        // One that does not read is the reason of the install that failed.
        let manifest = direct::manifest(&config.channel, kit, sealed, &top.scratch());
        if let Ok(direct::Manifest { said, .. }) = manifest {
            let brief = Brief {
                manifest: sealed.manifest.clone(),
                speaks: said.speaks,
                hears: said.hears,
                build: said.build,
                running: said.running,
            };
            known.briefs.insert(release, brief);
        }
    }
    known
}

/// A process that lives, by the number that this host has for it.
struct Live {
    ticks: u64,
    began: SystemTime,
}

fn live(pid: u32) -> Option<Live> {
    let text = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let (_, rest) = text.rsplit_once(") ")?;
    let ticks: u64 = rest.split(' ').nth(19)?.parse().ok()?;
    let all = fs::read_to_string("/proc/stat").ok()?;
    let boot = all.lines().find_map(|line| line.strip_prefix("btime "))?;
    let second = rustix::param::clock_ticks_per_second().max(1);
    let since = Duration::from_millis(ticks.saturating_mul(1000) / second);
    let began = UNIX_EPOCH + Duration::from_secs(boot.trim().parse().ok()?) + since;
    // One that has ended and waits for its parent runs nothing.
    (!rest.starts_with(['Z', 'X'])).then_some(Live { ticks, began })
}

/// The number that a process has in the innermost of its namespaces, by the TEXT of its status. None: it has one number alone.
fn inner(text: &str) -> Option<u32> {
    let line = text.lines().find_map(|line| line.strip_prefix("NSpid:"))?;
    let mut all = line.split_whitespace();
    all.next()?;
    all.next_back()?.parse().ok()
}

/// The numbers at this host of the processes in a box of their own, by the number that each has there and its start.
fn boxed() -> BTreeMap<(u32, u64), u32> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let name = entry.file_name();
        let Some(pid) = name.to_str().and_then(|name| name.parse().ok()) else {
            continue;
        };
        let status = fs::read_to_string(entry.path().join("status"));
        let own = status.ok().and_then(|text| inner(&text));
        if let Some((own, live)) = own.and_then(|own| Some((own, live(pid)?))) {
            found.insert((own, live.ticks), pid);
        }
    }
    found
}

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
fn loaded(top: &Top, join: &Join, known: &Known) -> Res<(Vec<Loaded>, Vec<String>)> {
    let (mut all, mut faults) = (Vec::new(), Vec::new());
    let key = pass::key_of(join);
    let store = top.store(&join.campaign, &join.kit);
    let starts =
        deployment::starts(&store, &key).map_err(|why| format!("the starts do not read: {why}"))?;
    let mut met = BTreeSet::new();
    for start in starts
        .into_iter()
        .rev()
        .filter(|start| met.insert(start.pid))
    {
        let slack = Duration::from_secs(2);
        let same =
            |live: &Live| parse_rfc3339(&start.at).is_some_and(|at| live.began <= at + slack);
        let Some(live) = live(start.pid).filter(same) else {
            continue;
        };
        let release = start.generation.filter(|_| start.fallback.is_none());
        let release = release
            .map(|own| pass::base_of(top, &key, own))
            .transpose()?;
        all.push(Loaded {
            pid: start.pid,
            start_ticks: live.ticks,
            at: start.at,
            release,
            build: release.and_then(|n| Some(known.briefs.get(&n)?.build.clone())),
            own: start.fallback,
        });
    }
    let places: BTreeSet<_> = known
        .briefs
        .values()
        .filter_map(|brief| brief.running.as_ref())
        .collect();
    for running in places {
        match receipts(running) {
            Err(why) => faults.push(format!(
                "the receipts in {} do not read: {why}",
                running.place
            )),
            Ok(rows) => all.extend(rows.into_iter().map(|(pid, ticks, build, at)| {
                let mut briefs = known.briefs.iter();
                let own = briefs.find(|(_, brief)| brief.build == build);
                Loaded {
                    pid,
                    start_ticks: ticks,
                    at,
                    release: own.map(|(release, _)| *release),
                    build: Some(build),
                    own: None,
                }
            })),
        }
    }
    all.sort_by_key(|row| row.pid);
    all.dedup_by_key(|row| (row.pid, row.start_ticks, row.release));
    Ok((all, faults))
}

/// The process, its start, its build and the time of each receipt in the place of RUNNING whose process lives. A session in a box writes the
/// number that it has there.
fn receipts(running: &direct::Running) -> Res<Vec<(u32, u64, String, String)>> {
    let home = std::env::var_os("HOME").ok_or("HOME is unset")?;
    let place = Path::new(&home).join(&running.place);
    let names = match fs::read_dir(&place) {
        // No process has left one yet.
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        names => names.map_err(|why| why.to_string())?,
    };
    let (mut found, mut inside) = (Vec::new(), None);
    for name in names.flatten().take(RECEIPTS) {
        // One that is written now does not read, and counts at the next look.
        let text = fs::read(name.path()).unwrap_or_default();
        let Ok(row) = serde_json::from_slice::<Value>(&text) else {
            continue;
        };
        let number = |name: &str| row[name].as_u64();
        let own = number("pid").and_then(|pid| u32::try_from(pid).ok());
        let Some((pid, ticks, build)) =
            own.and_then(|pid| Some((pid, number("start_ticks")?, row[&*running.build].as_str()?)))
        else {
            continue;
        };
        let here = live(pid).filter(|live| live.ticks == ticks).map(|_| pid);
        let here = here.or_else(|| inside.get_or_insert_with(boxed).get(&(pid, ticks)).copied());
        let at = row["at"].as_str().unwrap_or_default().to_owned();
        found.extend(here.map(|pid| (pid, ticks, build.to_owned(), at)));
    }
    Ok(found)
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

/// What work has ended on the selected release. None: nobody has seen any, or nothing counts it.
fn used(top: &Top, join: &Join, own: &Selected) -> Res<Option<Value>> {
    let Selected {
        release,
        generation,
        digest,
        at,
    } = own;
    let Some(since) = at else { return Ok(None) };
    let store = top.store(&join.campaign, &join.kit);
    if join.used.is_some() {
        let tree = store.join("releases").join(digest);
        let said = lay::used(top, join, &tree, *generation, since)??;
        let last = said.lines().last().unwrap_or_default().trim();
        let count: u64 = last
            .parse()
            .map_err(|_| format!("`used` printed no count: {last}"))?;
        return Ok((count > 0).then(|| json!({"release": release, "count": count, "since": since})));
    }
    if join.tree.is_some() {
        return Ok(None);
    }
    let key = pass::key_of(join);
    let mut starts =
        deployment::starts(&store, &key).map_err(|why| format!("the starts do not read: {why}"))?;
    starts.retain(|start| {
        let own =
            start.fallback.is_none() && start.at >= *since && start.digest.as_ref() == Some(digest);
        own && live(start.pid).is_none()
    });
    let last = starts.last().map(|start| start.at.clone());
    Ok(last.map(|at| json!({"release": release, "count": starts.len(), "since": since, "at": at})))
}

/// The facts on JOIN by STATE.
fn facts(top: &Top, laid: &Laid, join: &Join, state: &State) -> (Value, Vec<String>) {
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
    let work = match &own {
        Ok(Some(own)) => used(top, join, own).map(|used| used.unwrap_or_else(|| "unknown".into())),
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
    let processes = loaded(top, join, &known);
    let (processes, faults) = match processes {
        Ok((rows, faults)) => (Ok(json!(rows)), faults),
        Err(why) => (Err(why), Vec::new()),
    };
    let wanted = known.active.as_ref().map_or(0, |active| active.generation);
    let word = words::holds(top, join, wanted, false);
    let refusal =
        lay::row(top, join).and_then(|row| Some(row["refusal"]["why"].as_str()?.to_owned()));
    let fault = |name: &String| state.faults.get(name).map(|(_, why)| why.clone());
    let faults_of = ["", "channel for ", "join of "].map(|of| format!("{of}{part}"));
    let faults_of = faults_of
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
        "holds": holds,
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
    let (mut row, unread) = facts(top, &laid, join, &state);
    let (mut no, mut open) = (Vec::new(), unread);
    let active = row["published"]["active"]["release"].as_u64();
    let selected = &row["selected"];
    let past = |at: &Value, time: Duration| {
        let at = at.as_str().and_then(parse_rfc3339);
        at.is_none_or(|at| at + time <= SystemTime::now())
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
    Ok((status, row))
}

/// The facts on each component of JOINS, for the report of this host. It counts the processes of each release.
pub fn rows(top: &Top, joins: &[Laid], state: &State) -> Vec<Value> {
    let joins = joins
        .iter()
        .filter_map(|laid| Some((laid, laid.join.as_ref()?)));
    let joins = joins.filter(|(_, join)| state.known.contains_key(&pass::part_of(join)));
    let row = |(laid, join): (&Laid, &Join)| {
        let (mut row, unread) = facts(top, laid, join, state);
        let mut count = BTreeMap::<String, u64>::new();
        for process in row["loaded"].as_array().into_iter().flatten() {
            let release = process["release"].as_u64();
            let name = release.map_or("other".into(), |release| release.to_string());
            *count.entry(name).or_default() += 1;
        }
        if row["loaded"].is_array() {
            row["loaded"] = json!(count);
        }
        row["unread"] = unread.into();
        row
    };
    joins.map(row).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rejects the number that a session has in its box as one of this host, and a process of no box that counts as one in a box.
    #[test]
    fn a_process_in_a_box_has_its_last_number_there() {
        assert_eq!(
            inner("Name:\tpi\nNSpid:\t4711\t31\t7\nThreads:\t1\n"),
            Some(7)
        );
        assert_eq!(inner("Name:\tpi\nNSpid:\t4711\nThreads:\t1\n"), None);
        assert_eq!(inner("Name:\tpi\n"), None);
    }
}
