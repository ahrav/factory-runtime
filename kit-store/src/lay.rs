//! Lays a release's files in a campaign's own directory, for a kit whose programs find their
//! campaign by the place they stand in. The campaign's state lies between those files and is never
//! touched. A file that the campaign has changed stays as it is; a release that changes the same
//! file waits, and the campaign keeps every file of the last one.
//!
//! A directory that holds no file at any depth is no state. It gives way to a release's file of its name,
//! whether an earlier release left it or the campaign made it. It stands aside under another name until the
//! release stands, so a lay that goes back brings the same directory back by one rename.

use crate::files::{self, At, Res};
use crate::host::{Join, Top};
use crate::pass::{named, STEP};
use factory_runtime::checkpoint::sha256;
use factory_runtime::update::{parse_rfc3339, rfc3339};
use rustix::process::{kill_process_group, waitid, Pid, Signal, WaitId, WaitIdOptions};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, Permissions};
use std::io::ErrorKind;
use std::os::unix::fs::{FileExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

/// What the release brings for the store itself. It is not laid.
const META: &str = ".kit/";
/// A release whose file of this name holds a campaign's name is that campaign's own directory as the
/// publisher read it. What differs there at its first lay is the campaign's later change.
const AS_STANDS: &str = ".kit/as-stands";
/// The words a status gives of a list of files.
const NAMED: usize = 5;
/// The time of a campaign's own test behind a lay, and of the one ahead of it.
const AFTER: Duration = Duration::from_secs(120);
const READY: Duration = Duration::from_secs(30);
/// The output of such a test, and the part of it that a reason can come from.
const SAID: u64 = 16 * 1024 * 1024;
const LAST: u64 = 16 * 1024;

/// A file's SHA-256 and whether it is a program.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct Entry(String, bool);

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Refusal {
    pub generation: u64,
    pub since: String,
    pub at: String,
    pub attempts: u32,
    pub why: String,
    /// The lay is sound and waits for a moment at which it cuts nothing.
    #[serde(default)]
    pub waits: bool,
}

/// How a lay ended.
pub enum Lay {
    Done,
    /// The campaign has something in hand, in its own words.
    Waits(String),
}

/// The release that a directory holds, and what the campaign changed in it.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Record {
    pub generation: u64,
    pub digest: String,
    files: BTreeMap<String, Entry>,
    /// Each file of the release that reads otherwise now. None: the file is gone or closed.
    #[serde(default)]
    pub changed: BTreeMap<String, Option<Entry>>,
    /// The time at which `changed` last became what it is.
    #[serde(default)]
    changed_at: String,
    #[serde(default)]
    pub refusal: Option<Refusal>,
    /// Where this is the campaign's own revision: each file that it changed in the release, as the
    /// release had it.
    #[serde(default)]
    own: BTreeMap<String, Option<Entry>>,
}

/// The acts of one lay, written ahead of the first of them. An interrupted one is undone whole.
#[derive(Deserialize, Serialize)]
struct Journal {
    digest: String,
    steps: Vec<Step>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Step {
    path: String,
    from: Option<Entry>,
    to: Option<Entry>,
    /// The permissions of `from`.
    #[serde(default)]
    mode: Option<u32>,
    /// A vacant directory gives way to the file.
    #[serde(default)]
    vacant: bool,
}

struct Places {
    record: PathBuf,
    journal: PathBuf,
    back: PathBuf,
}

fn places(top: &Top, join: &Join) -> Places {
    let base = top
        .at("lays")
        .join(format!("{}.{}", join.campaign, join.kit));
    let with = |end: &str| PathBuf::from(format!("{}{end}", base.display()));
    Places {
        record: with(".json"),
        journal: with(".journal"),
        back: with(".back"),
    }
}

pub fn record(top: &Top, join: &Join) -> Res<Option<Record>> {
    files::optional(&places(top, join).record)
}

/// The file at PATH below DIR. None: absent, closed to this login, or no regular file.
fn seen(dir: &Path, path: &str) -> Option<Entry> {
    let full = dir.join(path);
    let kind = full.symlink_metadata().ok()?;
    if !kind.is_file() {
        return None;
    }
    let (_, sum) = sha256(File::open(&full).ok()?).ok()?;
    // Any of the three bits makes a program, as in the digest of a tree.
    Some(Entry(sum, kind.permissions().mode() & 0o111 != 0))
}

fn walk(root: &Path, below: &str, found: &mut BTreeMap<String, Entry>) -> Res<()> {
    let dir = root.join(below);
    for entry in fs::read_dir(&dir).at(dir.display())? {
        let entry = entry.at(dir.display())?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| "a name is not UTF-8")?;
        let path = if below.is_empty() {
            name
        } else {
            format!("{below}/{name}")
        };
        if entry.file_type().at(&path)?.is_dir() {
            if format!("{path}/") != META {
                walk(root, &path, found)?;
            }
        } else {
            let file = seen(root, &path).ok_or_else(|| format!("{path}: it does not read"))?;
            found.insert(path, file);
        }
    }
    Ok(())
}

// A link on the way would lead a write out of the campaign's directory.
fn real_parent(dir: &Path, path: &str, create: bool) -> Res<()> {
    let mut at = dir.to_owned();
    let parts: Vec<_> = Path::new(path).components().collect();
    for part in &parts[..parts.len() - 1] {
        let Component::Normal(name) = part else {
            return Err(format!("{path}: unexpected path"));
        };
        at.push(name);
        match at.symlink_metadata() {
            Ok(kind) if kind.is_dir() => {}
            Ok(_) => {
                return Err(format!(
                    "{}: expected a directory; a release that makes one of a file needs an earlier \
                     release without that file",
                    at.display()
                ))
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {
                if create {
                    fs::create_dir(&at).at(at.display())?;
                }
            }
            Err(error) => return Err(format!("{}: {error}", at.display())),
        }
    }
    Ok(())
}

// The name holds the release, so it meets no file of the campaign.
fn stage_of(dir: &Path, path: &str, digest: &str) -> PathBuf {
    let full = dir.join(path);
    let name = full.file_name().unwrap_or_default().to_string_lossy();
    full.with_file_name(format!(
        ".{name}.kit-store-{}",
        &digest[..digest.len().min(12)]
    ))
}

// Where the directory stands that gives way to the file at PATH.
fn aside_of(dir: &Path, path: &str, digest: &str) -> PathBuf {
    let mut aside = stage_of(dir, path, digest).into_os_string();
    aside.push("-was");
    aside.into()
}

// The new file keeps the mode of the one it replaces, but for the bits that make it a program.
fn stage(
    from: &Path,
    dir: &Path,
    path: &str,
    program: bool,
    mode: Option<u32>,
    digest: &str,
) -> Res<PathBuf> {
    real_parent(dir, path, true)?;
    let mode = match mode {
        Some(mode) if (mode & 0o111 != 0) == program => mode,
        // Who may read the file may also start it, and nobody else gains anything.
        Some(mode) if program => mode | ((mode & 0o444) >> 2),
        Some(mode) => mode & !0o111,
        _ if program => 0o755,
        _ => 0o644,
    };
    let to = stage_of(dir, path, digest);
    // Nobody else reads the copy ahead of its own permissions.
    let mut out = File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&to)
        .at(to.display())?;
    let mut read = File::open(from).at(from.display())?;
    std::io::copy(&mut read, &mut out).at(to.display())?;
    out.set_permissions(Permissions::from_mode(mode))
        .at(to.display())?;
    out.sync_all().at(to.display())?;
    Ok(to)
}

/// Brings the names that STEPS change to the disk.
fn settle(dir: &Path, steps: &[Step]) -> Res<()> {
    let changed: BTreeSet<_> = steps
        .iter()
        .flat_map(|step| Path::new(&step.path).ancestors().skip(1))
        .map(|parent| dir.join(parent))
        .filter(|parent| parent.is_dir())
        .collect();
    for parent in changed {
        File::open(&parent)
            .and_then(|d| d.sync_all())
            .at(parent.display())?;
    }
    Ok(())
}

fn undo(dir: &Path, places: &Places) -> Res<()> {
    let Some(journal) = files::optional::<Journal>(&places.journal)? else {
        return Ok(());
    };
    let held: Record = files::optional(&places.record)?.unwrap_or_default();
    if held.digest == journal.digest {
        return finish(dir, places, &journal);
    }
    let mut lost = Vec::new();
    for step in journal.steps.iter().rev() {
        let _ = fs::remove_file(stage_of(dir, &step.path, &journal.digest));
        let now = seen(dir, &step.path);
        if now == step.from {
            if now.is_none() {
                bring_back(dir, step, &journal.digest)?;
            }
            continue;
        }
        let full = dir.join(&step.path);
        if now != step.to && now.is_some() {
            // Someone changed the file behind the lay. Their file stays.
            bring_back(dir, step, &journal.digest)?;
            continue;
        }
        match &step.from {
            None => {
                files::remove(&full)?;
                bring_back(dir, step, &journal.digest)?;
            }
            Some(Entry(_, program)) => {
                let kept = places.back.join(&step.path);
                if !kept.is_file() {
                    lost.push(step.path.clone());
                    continue;
                }
                let staged = stage(&kept, dir, &step.path, *program, step.mode, &journal.digest)?;
                fs::rename(&staged, &full).at(full.display())?;
            }
        }
    }
    if !lost.is_empty() {
        return Err(format!("the way back lacks {}", list(&lost)));
    }
    // The way back stays until what it restored is on disk.
    settle(dir, &journal.steps)?;
    files::remove(&places.journal)?;
    files::remove(&places.back)
}

/// Brings the directory back that gave way to the file of STEP. An entry that has arrived in its place
/// stays there.
fn bring_back(dir: &Path, step: &Step, digest: &str) -> Res<()> {
    let aside = aside_of(dir, &step.path, digest);
    if !step.vacant || !aside.symlink_metadata().is_ok_and(|kind| kind.is_dir()) {
        return Ok(());
    }
    match fs::rename(&aside, dir.join(&step.path)) {
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::NotADirectory | ErrorKind::DirectoryNotEmpty
            ) =>
        {
            let _ = vacant(&aside, true);
            Ok(())
        }
        done => done.at(&step.path),
    }
}

/// Ends a lay whose record stands. The directories that gave way go, and then the way back.
fn finish(dir: &Path, places: &Places, journal: &Journal) -> Res<()> {
    for step in journal.steps.iter().filter(|step| step.vacant) {
        // A file that has arrived in one since the lay's last look stays there.
        let _ = vacant(&aside_of(dir, &step.path, &journal.digest), true);
    }
    files::remove(&places.journal)?;
    files::remove(&places.back)
}

pub fn list(paths: &[String]) -> String {
    let named = paths
        .iter()
        .take(NAMED)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    match paths.len().saturating_sub(NAMED) {
        0 => named,
        more => format!("{named} and {more} more"),
    }
}

/// Runs a test of the campaign in its directory. The return is how a failed one ended, with its last
/// words. A test that does not start is an error.
fn ask(
    script: &Path,
    dir: &Path,
    (tree, generation): (&Path, u64),
    scratch: &Path,
    limit: Duration,
) -> Res<Option<String>> {
    let log = scratch.join("asked.log");
    let out = File::create(&log).at(log.display())?;
    let mut child = Command::new(script)
        .current_dir(dir)
        .env("GENERATION", generation.to_string())
        .env("TREE", tree)
        .stdin(Stdio::null())
        .stdout(out.try_clone().at("log")?)
        .stderr(out)
        .process_group(0)
        .spawn()
        .at(script.display())?;
    let until = Instant::now() + limit;
    let group = Pid::from_child(&child);
    let look = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
    let stopped = loop {
        if waitid(WaitId::Pid(group), look)
            .at(script.display())?
            .is_some()
        {
            break None;
        }
        if log.metadata().is_ok_and(|seen| seen.len() > SAID) {
            break Some(format!("more than {} MiB of output", SAID / 1024 / 1024));
        }
        if Instant::now() > until {
            break Some(format!("no end within {} s", limit.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    // Nothing that the test started may go on behind its end, where it could write over a way back. The
    // unread end of the test keeps the group's number its own until here.
    let _ = kill_process_group(group, Signal::KILL);
    let ended = child.wait().at(script.display())?;
    let status = stopped.unwrap_or_else(|| ended.to_string());
    if status == "exit status: 0" {
        return Ok(None);
    }
    let said = tail(&log).unwrap_or_default();
    let said = String::from_utf8_lossy(&said);
    let last: Vec<_> = said.lines().collect();
    let last = last[last.len().saturating_sub(10)..].join("\n");
    Ok(Some(format!("{status}: {last}")))
}

fn tail(path: &Path) -> std::io::Result<Vec<u8>> {
    let file = File::open(path)?;
    let from = file.metadata()?.len().saturating_sub(LAST);
    let mut bytes = vec![0; LAST as usize];
    let read = file.read_at(&mut bytes, from)?;
    bytes.truncate(read);
    Ok(bytes)
}

/// Reads the laid files again and notes what the campaign has changed. The answer says whether
/// that differs from the last look.
pub fn look(top: &Top, join: &Join) -> Res<bool> {
    let Some(dir) = &join.tree else {
        return Ok(false);
    };
    let places = places(top, join);
    undo(dir, &places)?;
    let Some(mut held) = files::optional::<Record>(&places.record)? else {
        return Ok(false);
    };
    let changed = changes(dir, &held.files);
    // A record of an earlier build can hold a change and no time. Its rest begins now.
    let timed = changed.is_empty() || parse_rfc3339(&held.changed_at).is_some();
    if changed == held.changed && timed {
        return Ok(false);
    }
    held.changed = changed;
    held.changed_at = rfc3339(SystemTime::now());
    files::save(&places.record, &held)?;
    Ok(true)
}

fn changes(dir: &Path, files: &BTreeMap<String, Entry>) -> BTreeMap<String, Option<Entry>> {
    files
        .iter()
        .filter_map(|(path, entry)| {
            let now = seen(dir, path);
            (now.as_ref() != Some(entry)).then(|| (path.clone(), now))
        })
        .collect()
}

/// Ends well where PATH is a directory that holds no file at any depth. With GOES it is removed, the inner
/// ones first.
fn vacant(path: &Path, goes: bool) -> std::io::Result<()> {
    if !path.symlink_metadata()?.is_dir() {
        return Err(ErrorKind::NotADirectory.into());
    }
    if goes {
        // No entry leaves a directory that is closed to writing.
        fs::set_permissions(path, Permissions::from_mode(0o700))?;
    }
    for entry in fs::read_dir(path)? {
        vacant(&entry?.path(), goes)?;
    }
    if goes {
        fs::remove_dir(path)?;
    }
    Ok(())
}

// Whether TO is the file as it was BEFORE the campaign's change that NOW holds.
fn back(before: Option<&Entry>, to: Option<&Entry>, now: Option<&Entry>) -> bool {
    let text = |entry: Option<&Entry>| entry.map(|e| e.0.clone());
    before == to || (text(before) == text(to) && text(before) != text(now))
}

/// Brings the campaign's directory to the release in TREE. It lays every file of the release or
/// none. The campaign's own test, where the join names one, runs behind the lay, and its failure
/// takes the lay back.
pub fn lay(top: &Top, join: &Join, tree: &Path, generation: u64, digest: &str) -> Res<Lay> {
    let Some(dir) = &join.tree else {
        return Ok(Lay::Done);
    };
    let places = places(top, join);
    files::directory(&top.at("lays"))?;
    undo(dir, &places)?;
    let held: Record = files::optional(&places.record)?.unwrap_or_default();
    if held.digest == digest {
        if held.generation != generation || held.refusal.is_some() {
            let held = Record {
                generation,
                refusal: None,
                ..held
            };
            files::save(&places.record, &held)?;
        }
        return Ok(Lay::Done);
    }
    let mut new = BTreeMap::new();
    walk(tree, "", &mut new)?;
    let mut steps = Vec::new();
    let mut kept = BTreeMap::new();
    let (mut both, mut dropped) = (Vec::new(), Vec::new());
    let as_stands = held.digest.is_empty()
        && fs::read_to_string(tree.join(AS_STANDS)).is_ok_and(|name| name.trim() == join.campaign);
    let paths: BTreeSet<_> = held.files.keys().chain(new.keys()).collect();
    for path in paths {
        let (old, to) = (held.files.get(path), new.get(path));
        real_parent(dir, path, false)?;
        let now = seen(dir, path);
        let place = dir.join(path);
        let vacant = to.is_some() && vacant(&place, false).is_ok();
        let stands = !vacant && place.symlink_metadata().is_ok();
        if now.as_ref() == to && (to.is_some() || !stands) {
            continue;
        }
        if as_stands {
            kept.insert(path.clone(), now);
        } else if now.as_ref() == old && (old.is_some() || !stands) {
            if held
                .own
                .get(path)
                .is_some_and(|before| back(before.as_ref(), to, now.as_ref()))
            {
                dropped.push(path.clone());
            }
            let mode = place.symlink_metadata();
            steps.push(Step {
                vacant,
                path: path.clone(),
                mode: now
                    .as_ref()
                    .and(mode.ok())
                    .map(|m| m.permissions().mode() & 0o777),
                from: now,
                to: to.cloned(),
            });
        } else if to == old {
            // The campaign changed it and this release does not.
            kept.insert(path.clone(), now);
        } else {
            both.push(path.clone());
        }
    }
    if !both.is_empty() {
        return Err(format!(
            "the campaign and this release both changed {}",
            list(&both)
        ));
    }
    // The publisher's word lets a release follow a revision. A file that is again as it was ahead of
    // the campaign's change shows that the word is wrong.
    if !dropped.is_empty() {
        return Err(format!(
            "this release states that it holds the campaign's revision, and it takes the campaign's \
             change away from {}. A change goes only by the campaign's own hand",
            list(&dropped)
        ));
    }
    for step in &steps {
        let mut needed = vec![stage_of(dir, &step.path, digest)];
        needed.extend(step.vacant.then(|| aside_of(dir, &step.path, digest)));
        if let Some(taken) = needed.iter().find(|name| name.symlink_metadata().is_ok()) {
            return Err(format!(
                "{}: a file of the campaign has the name that the lay needs",
                taken.display()
            ));
        }
    }
    let checks = top.checks(&join.campaign, &join.kit);
    if join.ready.is_some() && !steps.is_empty() {
        let ready = checks.join("ready");
        if let Some(why) = ask(&ready, dir, (tree, generation), &top.scratch(), READY)? {
            return Ok(Lay::Waits(why));
        }
    }
    files::remove(&places.back)?;
    for step in steps.iter().filter(|s| s.from.is_some()) {
        let to = places.back.join(&step.path);
        files::directory(to.parent().unwrap_or(&places.back))?;
        let bytes = fs::read(dir.join(&step.path)).at(&step.path)?;
        files::write(&to, &bytes, 0o600)?;
    }
    let journal = Journal {
        digest: digest.to_owned(),
        steps: steps.clone(),
    };
    files::save(&places.journal, &journal)?;
    let laid = (|| {
        for step in &steps {
            if let Some(Entry(_, program)) = &step.to {
                stage(
                    &tree.join(&step.path),
                    dir,
                    &step.path,
                    *program,
                    step.mode,
                    digest,
                )?;
            }
        }
        // Every copy stands beside its place now, so the change itself is one run of renames. The
        // programs come last.
        let mut order: Vec<_> = steps.iter().collect();
        order.sort_by_key(|s| s.to.as_ref().is_some_and(|e| e.1));
        for step in order {
            let full = dir.join(&step.path);
            // An edit that arrived since the first look is the campaign's, and the lay goes back.
            if seen(dir, &step.path) != step.from {
                return Err(format!("{} changed during the lay", step.path));
            }
            match step.to {
                Some(_) => {
                    if step.vacant {
                        fs::rename(&full, aside_of(dir, &step.path, digest)).at(full.display())?;
                    }
                    fs::rename(stage_of(dir, &step.path, digest), &full).at(full.display())?
                }
                None => files::remove(&full)?,
            }
        }
        // The record may say that the release stands only once its names are on disk.
        settle(dir, &steps)?;
        if join.after.is_some() && !steps.is_empty() {
            let after = checks.join("after");
            if let Some(why) = ask(&after, dir, (tree, generation), &top.scratch(), AFTER)? {
                return Err(format!(
                    "the campaign's test behind the lay ended with {why}"
                ));
            }
        }
        // A job can go on in a directory that gave way. The file it wrote there takes the lay back.
        for step in steps.iter().filter(|step| step.vacant) {
            if vacant(&aside_of(dir, &step.path, digest), false).is_err() {
                return Err(format!("a file has arrived in {}", step.path));
            }
        }
        Ok(())
    })();
    if let Err(why) = laid {
        undo(dir, &places)?;
        return Err(why);
    }
    // A change that this release leaves as it was goes on resting.
    let changed_at = if kept == held.changed {
        held.changed_at
    } else {
        rfc3339(SystemTime::now())
    };
    let mut own = BTreeMap::new();
    if !generation.is_multiple_of(STEP) {
        own = held.own;
        // Between two releases the other changes are the release's and not the campaign's.
        if held.generation / STEP == generation / STEP {
            for path in held.files.keys().chain(new.keys()) {
                let before = held.files.get(path);
                if before != new.get(path) {
                    own.entry(path.clone()).or_insert(before.cloned());
                }
            }
        }
        own.retain(|path, before| before.as_ref() != new.get(path));
    }
    let record = Record {
        generation,
        digest: digest.to_owned(),
        files: new,
        changed: kept,
        changed_at,
        refusal: None,
        own,
    };
    files::save(&places.record, &record)?;
    finish(dir, &places, &journal)?;
    Ok(Lay::Done)
}

/// Joins into TREE, a release, the changes of the campaign's own revision that stands at NOW and that
/// the release does not state that it holds. BEFORE are the trees of the earlier revisions that it
/// does. Path by path, a file that the campaign changed and the release left as it was stays the
/// campaign's. The answer is whether TREE changed, or the files that both changed.
pub fn carry(
    top: &Top,
    join: &Join,
    tree: &Path,
    now: &Path,
    before: &[PathBuf],
) -> Res<Result<bool, Vec<String>>> {
    let read = |root: &Path| {
        let mut found = BTreeMap::new();
        walk(root, "", &mut found).map(|()| found)
    };
    let (new, own) = (read(tree)?, read(now)?);
    let differ = |base: &BTreeMap<String, Entry>| {
        let paths: BTreeSet<_> = base.keys().chain(new.keys()).collect();
        paths
            .into_iter()
            .filter(|path| base.get(*path) != new.get(*path))
            .count()
    };
    let mut bases = before
        .iter()
        .map(|root| read(root))
        .collect::<Res<Vec<_>>>()?;
    // The release was made from the one that it is nearest to.
    bases.sort_by_key(differ);
    let base = match bases.into_iter().next() {
        Some(base) => base,
        // It names none, so it was made from the release that the revision is of.
        None => {
            let mut base = own.clone();
            let held = record(top, join)?.unwrap_or_default();
            for (path, entry) in held.own {
                match entry {
                    Some(entry) => base.insert(path, entry),
                    None => base.remove(&path),
                };
            }
            base
        }
    };
    let paths: BTreeSet<_> = own.keys().chain(base.keys()).collect();
    let (mut mine, mut both) = (Vec::new(), Vec::new());
    for path in paths {
        let (now, was, to) = (own.get(path), base.get(path), new.get(path));
        if now == was || now == to {
            continue;
        }
        if to == was {
            mine.push((path, now));
        } else if !join.renewed.contains(path) {
            both.push(path.clone());
        }
    }
    if !both.is_empty() {
        return Ok(Err(both));
    }
    if mine.is_empty() {
        return Ok(Ok(false));
    }
    for (path, entry) in mine {
        let to = tree.join(path);
        match entry {
            None => files::remove(&to)?,
            Some(Entry(_, program)) => {
                files::directory(to.parent().unwrap_or(tree))?;
                let bytes = fs::read(now.join(path)).at(path)?;
                files::write(&to, &bytes, if *program { 0o755 } else { 0o644 })?;
            }
        }
    }
    if join.renew.is_some() {
        let renew = top.checks(&join.campaign, &join.kit).join("renew");
        if let Some(why) = ask(&renew, tree, (now, 0), &top.scratch(), AFTER)? {
            return Err(format!("the campaign's `renew` ended with {why}"));
        }
    }
    Ok(Ok(true))
}

/// Notes a lay that did not happen, with its first time and its count.
pub fn refuse(top: &Top, join: &Join, generation: u64, why: &str, waits: bool) -> Res<()> {
    let places = places(top, join);
    let mut held: Record = files::optional(&places.record)?.unwrap_or_default();
    let now = rfc3339(SystemTime::now());
    let earlier = held
        .refusal
        .take()
        .filter(|r| r.generation == generation && r.waits == waits);
    let (since, attempts) = earlier.map_or((now.clone(), 0), |r| (r.since, r.attempts));
    held.refusal = Some(Refusal {
        generation,
        since,
        at: now,
        attempts: attempts.saturating_add(1),
        why: why.chars().take(2000).collect(),
        waits,
    });
    files::save(&places.record, &held)
}

/// Copies each file that the campaign has changed to TO, for the publisher's next release, and
/// returns the paths. A file that the campaign removed is in the answer alone.
pub fn changed(top: &Top, join: &Join, to: &Path) -> Res<Vec<String>> {
    let dir = join.tree.as_ref().ok_or("this kit lays no files")?;
    look(top, join)?;
    let held = record(top, join)?.unwrap_or_default();
    for (path, now) in &held.changed {
        if let Some(Entry(_, program)) = now {
            let target = to.join(path);
            fs::create_dir_all(target.parent().unwrap_or(to)).at(to.display())?;
            let bytes = fs::read(dir.join(path)).at(path)?;
            files::write(&target, &bytes, if *program { 0o755 } else { 0o644 })?;
        }
    }
    Ok(held.changed.into_keys().collect())
}

/// Whether the campaign has changed a file, and each changed one has read the same for AGE. A job that
/// writes the same bytes anew changes nothing.
pub fn rested(top: &Top, join: &Join, age: Duration) -> Res<bool> {
    let held = record(top, join)?.unwrap_or_default();
    let since = parse_rfc3339(&held.changed_at).and_then(|at| at.elapsed().ok());
    Ok(!held.changed.is_empty() && since.is_some_and(|since| since >= age))
}

/// The files of the release that the campaign has removed.
pub fn gone(top: &Top, join: &Join) -> Res<Vec<String>> {
    let held = record(top, join)?.unwrap_or_default();
    let gone = held.changed.into_iter().filter(|(_, now)| now.is_none());
    Ok(gone.map(|(path, _)| path).collect())
}

/// Forgets the lay. The files stay as they are and are the campaign's own from then on.
pub fn forget(top: &Top, join: &Join) -> Res<()> {
    let places = places(top, join);
    if let Some(dir) = &join.tree {
        undo(dir, &places)?;
    }
    files::remove(&places.record)
}

/// What the directory holds, as data. `refusal` with `waits` true is a lay that waits for its moment.
pub fn row(top: &Top, join: &Join) -> Option<serde_json::Value> {
    join.tree.as_ref()?;
    let held = record(top, join).ok()?.unwrap_or_default();
    let changed: Vec<_> = held.changed.keys().collect();
    Some(
        serde_json::json!({"campaign": join.campaign, "kit": join.kit,
        "generation": held.generation, "digest": held.digest, "changed": changed,
        "refusal": held.refusal}),
    )
}

/// One sentence on what the directory holds, or nothing where the kit lays no files.
pub fn sentence(top: &Top, join: &Join) -> Option<String> {
    let dir = join.tree.as_ref()?;
    let held = match record(top, join) {
        Ok(held) => held.unwrap_or_default(),
        Err(why) => return Some(format!("the record of its files does not read: {why}")),
    };
    let mut said = match held.generation {
        0 => format!("{} holds the campaign's own files", dir.display()),
        generation => format!("{} holds {}", dir.display(), named(generation)),
    };
    let changed: Vec<_> = held.changed.keys().cloned().collect();
    if !changed.is_empty() {
        said += &format!(
            ", with {} changed by the campaign: {}",
            changed.len(),
            list(&changed)
        );
    }
    if let Some(refusal) = held.refusal {
        said += &format!(
            ". The files of {} {} since {}: {}",
            named(refusal.generation),
            if refusal.waits {
                "wait for a moment that cuts nothing,"
            } else {
                "were not laid"
            },
            refusal.since,
            refusal.why.replace('\n', " | ")
        );
    }
    Some(said)
}
