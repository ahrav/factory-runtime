//! One pass over a host's store: take what the channel has, bring each campaign to it, renew the
//! store's own program, remove what nothing needs, and report. A fault in one part leaves the
//! others to run, and each fault stays in the state with the time it began.

use crate::channel::Parcel;
use crate::files::{self, At, Res};
use crate::host::{replaced, Config, Top, HOST, SELF};
use factory_runtime::deployment::{self, Observation, Subscription};
use factory_runtime::update::{parse_rfc3339, rfc3339};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const FIRST_RETRY: Duration = Duration::from_secs(60);
const LAST_RETRY: Duration = Duration::from_secs(3600);
const REPORT_EVERY: Duration = Duration::from_secs(600);
/// How often a pass reads the whole tree of each release in use. A start that fell back asks at once.
const READ_EVERY: Duration = Duration::from_secs(600);
/// How long two passes may lie apart before the status calls the store silent.
const SILENT: Duration = Duration::from_secs(600);

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct State {
    pub at: String,
    /// Each part that fails now, with the time of its first failure and its last reason.
    pub faults: BTreeMap<String, (String, String)>,
    /// The last removals, for a reader who asks where a release went.
    #[serde(default)]
    pub removed: Vec<String>,
    #[serde(default)]
    pub kept: BTreeMap<String, String>,
    /// The digest that the store's program runs from. A pass that it finished proves it.
    #[serde(default)]
    pub proven: Option<String>,
    /// Programs of the store that failed in use. Only another build replaces one.
    #[serde(default)]
    pub refused: BTreeSet<String>,
    #[serde(default)]
    pub reported: Option<(String, String)>,
    /// The last time that the trees in use were read whole.
    #[serde(default)]
    pub read_at: String,
}

impl State {
    pub fn of(top: &Top) -> Res<State> {
        Ok(files::optional(&top.at("state.json"))?.unwrap_or_default())
    }

    fn note(&mut self, part: &str, result: Res<()>) {
        match result {
            Ok(()) => {
                self.faults.remove(part);
            }
            Err(why) => {
                let now = rfc3339(SystemTime::now());
                let since = self.faults.get(part).map_or(now, |f| f.0.clone());
                self.faults.insert(part.to_owned(), (since, why));
            }
        }
    }
}

/// The wait behind the n-th failed attempt at one release.
fn retry_after(attempts: u32) -> Duration {
    (FIRST_RETRY * 2u32.pow(attempts.saturating_sub(1).min(6))).min(LAST_RETRY)
}

fn waits(seen: &Observation) -> bool {
    seen.failure.as_ref().is_some_and(|failure| {
        failure.generation == seen.desired
            && parse_rfc3339(&failure.at)
                .and_then(|at| at.elapsed().ok())
                .is_some_and(|since| since < retry_after(failure.attempts))
    })
}

fn take(top: &Top, config: &Config, kit: &str) -> Res<()> {
    let scratch = top.scratch();
    let Some(parcel) = config.channel.newest(kit, &scratch)? else {
        return Ok(());
    };
    let held = deployment::delivered(&top.store(), kit).at(kit)?;
    if held >= Some(parcel.release.generation) {
        return Ok(());
    }
    deliver(top, config, &parcel).map_err(|why| {
        format!(
            "release {} did not arrive: {why}",
            parcel.release.generation
        )
    })
}

fn deliver(top: &Top, config: &Config, parcel: &Parcel) -> Res<()> {
    let tree = config.channel.unpack(parcel, &top.scratch())?;
    let file = top.scratch().join(format!("{}.json", parcel.release.kit));
    files::save(&file, &parcel.release)?;
    let told = deployment::distribute(&top.store(), &tree, &file).at("store")?;
    files::remove(&tree)?;
    for (key, result) in told {
        // A release that does not fit one campaign is that campaign's state and no fault here.
        if let Err(error) = result {
            if error.to_string() != "incompatible release" {
                return Err(format!("{}: {error}", key.campaign));
            }
        }
    }
    Ok(())
}

/// The program of the store in the tree of a release of itself.
fn program_in(tree: &Path) -> PathBuf {
    tree.join(format!("bin/kit-store-{}", std::env::consts::ARCH))
}

fn digest_of(program: &Path) -> Option<String> {
    let to = fs::read_link(program).ok()?;
    let mut parts = to.components().rev();
    (parts.nth(2)?.as_os_str().to_str())
        .filter(|d| d.len() == 64)
        .map(str::to_owned)
}

// The program that runs this pass goes on to its end. The next pass runs the new one, and
// `previous` stands ready for the unit that starts where that pass fails.
fn renew(top: &Top, state: &mut State) -> Res<()> {
    let key = Subscription {
        campaign: HOST.into(),
        kit: SELF.into(),
    };
    let Some(seen) = observed(top, &key)? else {
        return Ok(());
    };
    let Some(digest) = seen.exercised_digest else {
        return Ok(());
    };
    let current = digest_of(&top.program());
    if state.refused.contains(&digest) {
        return Err(format!(
            "release {} of the store failed its first pass here; the previous program runs",
            seen.exercised.unwrap_or_default()
        ));
    }
    if current.as_ref() == Some(&digest) {
        return Ok(());
    }
    let tree = deployment::pin(&top.store(), &key).at("own release")?.tree;
    let program = program_in(&tree);
    if !program.is_file() {
        return Err(format!("{}: absent", program.display()));
    }
    let now = fs::read_link(top.program()).at("program")?;
    files::link(&now, &top.previous())?;
    state.proven = None;
    files::save(&top.at("state.json"), state)?;
    files::link(&program, &top.program())
}

/// The unit behind a failed pass calls this from the previous program. A program that has never
/// finished a pass is replaced by the one before it and is not taken again.
pub fn back(top: &Top) -> Res<String> {
    let _turn = top.turn()?;
    let mut state = State::of(top)?;
    let current = digest_of(&top.program());
    if state.proven.is_some() && state.proven == current {
        return Ok("the program has finished a pass before; it stays".into());
    }
    let previous = fs::read_link(top.previous()).at("previous")?;
    if let Some(digest) = current {
        state.refused.insert(digest);
    }
    let why = "a new program of the store failed its first pass; the previous one runs again";
    state.note("own program", Err(why.into()));
    files::save(&top.at("state.json"), &state)?;
    files::link(&previous, &top.program())?;
    Ok(why.into())
}

fn observed(top: &Top, key: &Subscription) -> Res<Option<Observation>> {
    let all = deployment::status(&top.store()).at("store")?;
    match all.into_iter().find(|(k, _)| k == key) {
        Some((_, Ok(seen))) => Ok(Some(seen)),
        Some((_, Err(error))) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(error.to_string())
        }
        _ => Ok(None),
    }
}

fn older(at: &str, than: Duration) -> bool {
    let since = parse_rfc3339(at).and_then(|at| at.elapsed().ok());
    since.is_none_or(|since| since >= than)
}

// Brings one campaign to its target, and its links to the release that passed.
fn advance(top: &Top, key: &Subscription, links: &[PathBuf], read: bool) -> Res<()> {
    let Some(seen) = observed(top, key)? else {
        return Ok(());
    };
    let fell = deployment::last_start(&top.store(), key)
        .is_ok_and(|last| last.is_some_and(|start| start.fallback.is_some()));
    if seen.exercised.is_some() && (read || fell) {
        deployment::repair(&top.store(), key).at("the release in use")?;
    }
    let current = seen.exercised == Some(seen.desired);
    if !current && !waits(&seen) && seen.misfit.is_none() {
        let verifier = top.verifier(&key.campaign, &key.kit);
        // The record holds the reason of a failed attempt, so it is no fault of the pass.
        let _ = deployment::reconcile(&top.store(), &verifier, key);
    }
    if links.is_empty() {
        return Ok(());
    }
    let Some(digest) = observed(top, key)?.and_then(|s| s.exercised_digest) else {
        return Ok(());
    };
    let tree = top.store().join("releases").join(digest);
    for link in links {
        match link.symlink_metadata() {
            Ok(seen) if !seen.is_symlink() => {
                return Err(format!("{}: expected a link", link.display()))
            }
            Ok(_) if fs::read_link(link).at(link.display())? == tree => {}
            _ => files::link(&tree, link)?,
        }
    }
    Ok(())
}

pub fn pass(top: &Top) -> Res<()> {
    let _turn = top.turn()?;
    let config = top.config()?;
    let mut state = State::of(top)?;
    let joins = top.joins()?;
    let kits: BTreeSet<_> = joins
        .iter()
        .flat_map(|laid| &laid.join)
        .map(|j| j.kit.clone())
        .collect();
    state.faults.retain(|part, _| {
        part.strip_prefix("channel: ")
            .is_none_or(|kit| kits.contains(kit))
    });
    for kit in &kits {
        state.note(&format!("channel: {kit}"), take(top, &config, kit));
    }
    let read = older(&state.read_at, READ_EVERY);
    if read {
        state.read_at = rfc3339(SystemTime::now());
    }
    for laid in &joins {
        let Some(join) = &laid.join else { continue };
        let key = Subscription {
            campaign: join.campaign.clone(),
            kit: join.kit.clone(),
        };
        let part = format!("{}/{}", key.campaign, key.kit);
        state.note(&part, advance(top, &key, &join.links, read));
    }
    let own = renew(top, &mut state);
    state.note("own program", own);
    let cleaned = deployment::clean(
        &top.store(),
        &[top.program(), top.previous()]
            .iter()
            .filter_map(|p| digest_of(p))
            .collect(),
        Duration::from_secs(config.keep_hours * 3600),
        config.keep,
    );
    match cleaned {
        Ok(cleaned) => {
            state.removed.extend(cleaned.removed);
            let extra = state.removed.len().saturating_sub(20);
            state.removed.drain(..extra);
            state.kept = cleaned.kept;
            state.note("cleanup", Ok(()));
        }
        Err(error) => state.note("cleanup", Err(format!("it removed nothing: {error}"))),
    }
    state.at = rfc3339(SystemTime::now());
    if running(top) {
        state.proven = digest_of(&top.program());
    }
    files::save(&top.at("state.json"), &state)?;
    let told = tell(top, &config, &mut state);
    state.note("report", told);
    files::save(&top.at("state.json"), &state)
}

// Whether this process is the store's current program.
fn running(top: &Top) -> bool {
    match (
        fs::canonicalize("/proc/self/exe"),
        fs::canonicalize(top.program()),
    ) {
        (Ok(me), Ok(program)) => me == program,
        _ => false,
    }
}

// A host reports each change at once, and every ten minutes that it lives.
fn tell(top: &Top, config: &Config, state: &mut State) -> Res<()> {
    let mut report = report(top, state)?;
    let shape = report["lines"].to_string();
    if let Some((at, last)) = &state.reported {
        if !older(at, REPORT_EVERY) && *last == shape {
            return Ok(());
        }
    }
    report["at"] = state.at.clone().into();
    let file = top.scratch().join("report.json");
    files::save(&file, &report)?;
    config.channel.report(&config.host, &file)?;
    state.reported = Some((state.at.clone(), shape));
    Ok(())
}

/// What one campaign runs of a kit and, where that is not the newest release, why.
fn line(key: &Subscription, seen: &Observation) -> String {
    let name = format!("{} {}", key.campaign, key.kit);
    let runs = match seen.exercised {
        Some(generation) if !seen.paused => format!("runs release {generation}"),
        Some(generation) => {
            format!("starts its own programs: release {generation} does not fit its policy")
        }
        None => "starts its own programs: no release has passed yet".into(),
    };
    if seen.exercised == Some(seen.desired) {
        return format!("{name}: {runs}, the newest");
    }
    let why = if let Some(misfit) = &seen.misfit {
        format!("release {} does not fit: {misfit}", seen.desired)
    } else if let Some(failure) = &seen.failure {
        let times = times(failure.attempts);
        format!(
            "release {} failed {times} since {}: {}",
            failure.generation,
            failure.since,
            failure.why.replace('\n', " | ")
        )
    } else {
        format!("release {} has arrived and takes its turn", seen.desired)
    };
    format!("{name}: {runs}. {why}")
}

fn times(attempts: u32) -> String {
    match attempts {
        1 => "once".into(),
        n => format!("{n} times"),
    }
}

/// The host's state as data, with one sentence for each campaign and each fault.
pub fn report(top: &Top, state: &State) -> Res<serde_json::Value> {
    let config = top.config()?;
    let mut lines = Vec::new();
    let mut rows = Vec::new();
    let program = digest_of(&top.program());
    for (key, seen) in deployment::status(&top.store()).at("store")? {
        match seen {
            Ok(seen) => {
                lines.push(line(&key, &seen));
                rows.push(serde_json::json!(seen));
            }
            Err(_) if key.campaign == HOST && program.is_none() => lines.push(
                "the store runs the program that setup laid: no release of it has arrived yet"
                    .into(),
            ),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => lines.push(format!(
                "{} {}: starts its own programs: no release has arrived yet",
                key.campaign, key.kit
            )),
            Err(error) => lines.push(format!(
                "{} {}: does not read: {error}",
                key.campaign, key.kit
            )),
        }
    }
    for laid in top.joins()? {
        for path in replaced(&laid) {
            let campaign = laid.join.as_ref().map_or("", |j| &j.campaign);
            lines.push(format!(
                "{campaign}: {path} was changed by hand, so the store no longer starts it"
            ));
        }
    }
    for (part, (since, why)) in &state.faults {
        lines.push(format!(
            "fault since {since} in {part}: {}",
            why.replace('\n', " | ")
        ));
    }
    Ok(serde_json::json!({
        "host": config.host,
        "program": program,
        "version": env!("CARGO_PKG_VERSION"),
        "lines": lines,
        "campaigns": rows,
        "faults": state.faults,
        "removed": state.removed,
        "kept": state.kept,
    }))
}

/// Whether the store's last pass is recent, in words for a person.
pub fn pulse(at: &str) -> String {
    match parse_rfc3339(at).and_then(|at| at.elapsed().ok()) {
        Some(since) if since < SILENT => format!("last pass {} s ago", since.as_secs()),
        Some(since) => format!("SILENT: last pass {} min ago", since.as_secs() / 60),
        None => "no pass yet".into(),
    }
}
