//! Lays a release's files in a campaign's own directory, for a kit whose programs find their
//! campaign by the place they stand in. The campaign's state lies between those files and is never
//! touched. A file that the campaign has changed stays as it is; a release that changes the same
//! file waits, and the campaign keeps every file of the last one.
//!
//! A directory that holds no file at any depth is no state. It gives way to a release's file of its name,
//! whether an earlier release left it or the campaign made it. It stands aside under another name until the
//! release stands. A lay that goes back renames it back where its name is free or an empty directory has it.
//! A file, a link or a directory with an entry in that name stays, and the one that stood aside is removed.
//!
//! The campaign's jobs go on during a lay and can put a link in the place of a file or a directory. The lay
//! and its way back follow none: such a link is an entry of the campaign and stays.

use crate::channel;
use crate::deployment::{PinnedRelease, Subscription};
use crate::durable::sha256;
use crate::earlier::Earlier;
use crate::files::{self, At, Res};
use crate::go::{self, Asks};
use crate::host::{Join, Top};
use crate::lapse::{self, Owes};
use crate::pass::{self, key_of, named, older, told, STEP};
use crate::procs;
use crate::search;
use crate::text::{parse_rfc3339, rfc3339};
use crate::waits;
use crate::words;
use rustix::fs::{
    fchmod, fstat, fsync, mkdirat, openat, renameat, statat, syncfs, unlinkat, AtFlags, Dir,
    FileType, Mode, OFlags, CWD,
};
use rustix::io::Errno;
use rustix::process::{kill_process_group, waitid, Pid, Signal, WaitId, WaitIdOptions};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::CString;
use std::fs::{self, File, Permissions, TryLockError};
use std::io::{ErrorKind, Read};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::fs::{FileExt, MetadataExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant, SystemTime};

/// What the release brings for the store itself. It is not laid.
pub const META: &str = ".kit/";
/// A release whose file of this name holds a campaign's name is that campaign's own directory as the
/// publisher read it. What differs there at its first lay is the campaign's later change.
const AS_STANDS: &str = ".kit/as-stands";
/// The release's own test of the moment. Each join with a `tree` asks it ahead of its own `ready`.
pub const OWN_READY: &str = ".kit/ready";
/// What the last line of that test opens with where its answer holds only under a lock. The path of the lock follows.
const HOLD: &str = "hold: ";
/// The words a status gives of a list of files.
pub const NAMED: usize = 5;
/// The record keeps the first 2,000 Unicode scalar values of `why`.
pub const REASON: usize = 2000;
/// The time of a campaign's own test behind a lay, and of the one ahead of it.
const AFTER: Duration = Duration::from_secs(120);
const READY: Duration = Duration::from_secs(30);
/// The last lines of a test that a reason keeps, and those of the program `ends`, whose answer stands for some minutes.
const LINES: usize = 10;
const ENDS: usize = 40;
const ENDS_EVERY: Duration = Duration::from_secs(300);
/// The output of such a test, and the part of it that a reason can come from.
const SAID: u64 = 16 * 1024 * 1024;
const LAST: u64 = 16 * 1024;

/// A file's SHA-256 and whether it is a program.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct Entry(pub String, pub bool);

/// The sum of a file that the campaign closed to others. The store does not open it.
const CLOSED: &str = "closed";

impl Entry {
    fn closed(&self) -> bool {
        self.0 == CLOSED
    }
}

fn closed(mode: u32) -> bool {
    mode & 0o004 == 0
}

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
    /// The campaign changed the same file. The publisher joins the two, and the release has no fault.
    #[serde(default)]
    pub both: bool,
    /// The patch of this release, where the join names a place for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff: Option<String>,
    /// Where the join names a go file: what this release asks for, until it is laid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asks: Option<Asks>,
    /// What the lay would end by the last look of the join's program `ends`: its time, and one line for each.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends: Option<(String, Vec<String>)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owes: Option<Owes>,
    /// A true `disk` flag attributes the failed lay to the host's disk.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disk: bool,
    /// The beginning of the campaign's present work, where that holds the lay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub busy: Option<String>,
}

impl Refusal {
    pub fn lapsed(&self) -> Option<&str> {
        let end = self.owes.as_ref()?.lapses.as_deref()?;
        lapse::over(end, &self.at, self.asks_for_a_word()).then_some(end)
    }

    pub fn asks_for_a_word(&self) -> bool {
        self.asks_for_go().is_some() || waits::for_a_line(&self.why)
    }

    pub fn asks_for_go(&self) -> Option<&Asks> {
        self.asks.as_ref().filter(|asks| !asks.given)
    }

    /// The fault of a lay that has waited too long for the campaign's moment.
    pub fn overdue(&self, top: &Top, key: &Subscription) -> String {
        let generation = told(top, key, self.generation);
        let (release, since) = (named(generation), &self.since);
        let why = &self.why;
        format!("{release} has waited for the campaign's moment since {since}: {why}")
    }
}

/// How a lay ended.
pub enum Lay {
    Done,
    /// The campaign has something in hand, in its own words.
    Waits(String),
    /// The campaign has not given its go.
    Asks(Asks),
    /// The campaign changed a file that the release changes as well.
    Both(String),
    Fails(String),
}

/// What the tree of a lay is to the campaign.
#[derive(Clone, Copy)]
pub enum Own {
    /// A release, or a revision of another release than the directory holds.
    No,
    /// A revision of the release that the directory holds, given by hand or made by an earlier build.
    Made,
    /// A revision that was copied from the directory.
    Copied,
    /// The release that a stop brings back.
    Back,
}

/// The release that a directory holds, and what the campaign changed in it.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Record {
    pub generation: u64,
    pub digest: String,
    files: BTreeMap<String, Entry>,
    /// What the release brings for the store itself. An earlier build kept no record of it.
    #[serde(default)]
    kit: Option<BTreeMap<String, Entry>>,
    /// Each file of the release that reads otherwise now. None: the file is gone.
    #[serde(default)]
    pub changed: BTreeMap<String, Option<Entry>>,
    /// Each file that the campaign has and its revision lacks, because the campaign brought it back behind the copy.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    beyond: BTreeSet<String>,
    /// Each file that was closed to others when a build ahead of 0.3.3 took it on a first lay. The store goes on reading
    /// these.
    #[serde(default)]
    closed: BTreeSet<String>,
    /// The time at which `changed` last became what it is.
    #[serde(default)]
    changed_at: String,
    #[serde(default)]
    pub refusal: Option<Refusal>,
    /// Where this is the campaign's own revision: each file that it changed in the release, as the
    /// release had it.
    #[serde(default)]
    own: BTreeMap<String, Option<Entry>>,
    /// The tree that a stop brings back next, by its digest, with what is the campaign's own in it.
    #[serde(default)]
    next: Option<(String, BTreeMap<String, Option<Entry>>)>,
    /// The same of the tree in use, where its files are not laid yet and `next` tells of a later tree.
    #[serde(default)]
    used: Option<(String, BTreeMap<String, Option<Entry>>)>,
    /// Each file that a lay brought although the join's list of open files lacks it. The campaign had none of that name.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    brought: BTreeSet<String>,
    /// Each file of the release that a lay brought to a place where none stood. Every other one stood there ahead of the
    /// kit, so it is the campaign's and no lay removes it. An earlier build noted none.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    made: BTreeSet<String>,
    /// Each file that stood there ahead of the kit and that a lay changed, as it was. Its bytes lie in `Places::was`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    was: BTreeMap<String, Entry>,
    /// The files that the last lay left to the campaign, since the release has them no more.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    let_go: Vec<String>,
    /// The directory that this record is of, where the campaign's own program names it, and how the store came to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    moved: Option<Moved>,
    /// The files of the release that the directory did not have as the release has them when the store took it in. They
    /// are the campaign's, and a later release is held against what the last one had.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    left_out: Tree,
    /// The files that `forget-paths` took out. The store opens, lays and removes none of them.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    forgotten: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub went: go::Used,
    /// The generation of the last lay that failed behind a go, its time and its reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    failed: Option<(u64, String, String)>,
    /// The files that `after` made anew behind the last lay and that no revision has yet, such as programs that it builds.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    built: BTreeSet<String>,
    /// When `built` was noted.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub built_at: String,
}

/// A directory that took the place of another.
#[derive(Clone, Debug, Deserialize, Serialize)]
struct Moved {
    from: PathBuf,
    to: PathBuf,
    at: String,
    /// No release was laid in it since.
    new: bool,
    /// The files of the former directory that a lay had changed. What they were ahead of the kit went with the move.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    former: Vec<String>,
}

/// The paths that the store may open in the campaign's directory: those of the join's list and those that a lay brought.
/// A join without a list opens all. A forgotten one is never among them.
pub struct Open<'a> {
    listed: Option<&'a BTreeSet<String>>,
    brought: &'a BTreeSet<String>,
    forgotten: &'a BTreeSet<String>,
}

impl<'a> Open<'a> {
    pub fn of(join: &'a Join, held: &'a Record) -> Open<'a> {
        Open {
            listed: join.listed.as_ref(),
            brought: &held.brought,
            forgotten: &held.forgotten,
        }
    }

    fn holds(&self, path: &str) -> bool {
        let listed = self.listed.is_none_or(|list| list.contains(path));
        !self.forgotten.contains(path) && (listed || self.brought.contains(path))
    }

    /// Whether PATH in DIR stands and may not be opened. A file in the place of a directory on the way to it counts as
    /// standing, and so does a forgotten one.
    pub fn shuts(&self, dir: &Path, path: &str) -> bool {
        !self.holds(path) && (self.forgotten.contains(path) || files::stands(&dir.join(path)))
    }
}

/// The directory that SCRIPT, the campaign's own program, prints as its last line.
pub fn live(script: &Path, scratch: &Path) -> Res<PathBuf> {
    let said = ask(
        script,
        scratch,
        (Path::new(""), 0, ""),
        None,
        scratch,
        READY,
    )?;
    let said =
        said.map_err(|why| format!("the program that names the directory ended with {why}"))?;
    let dir = PathBuf::from(said.lines().last().unwrap_or_default());
    let real = dir.is_absolute() && fs::canonicalize(&dir).is_ok_and(|real| real == dir);
    match real && dir.is_dir() {
        true => Ok(dir),
        false => Err(format!(
            "the program that names the directory said {:?}, and that is no directory without links",
            dir.display().to_string()
        )),
    }
}

/// Goes over to the directory TO, which holds the campaign's kit from now on. It writes the store's record alone: a file
/// that reads there as the release has it is the release's, and every other one is left out by its name. The former
/// directory keeps each of its files.
pub fn go_over(top: &Top, join: &Join, to: &Path) -> Res<()> {
    let places = places(top, join);
    if let Some(from) = &join.tree {
        undo(from, &places)?;
        sweep(top, join)?;
    }
    let Some(held) = files::optional::<Record>(&places.record)? else {
        return Ok(());
    };

    let bare = Record {
        forgotten: held.forgotten,
        ..Record::default()
    };
    let open = Open::of(join, &bare);
    let others = others(top, join)?;
    let (mut files, mut left_out) = (Tree::new(), Tree::new());

    let former = held
        .was
        .iter()
        .filter(|(path, was)| held.files.get(*path) != Some(*was));
    let former = former.map(|(path, _)| path.clone()).collect();
    for (path, entry) in held.files.into_iter().chain(held.left_out) {
        if !open.holds(&path) {
            continue;
        }
        let mine = !others.contains_key(&to.join(&path)) && real_parent(to, &path).is_ok();
        let now = theirs(CWD, &to.join(&path), false).filter(|_| mine);
        match now.as_ref() == Some(&entry) {
            true => files.insert(path, entry),
            false => left_out.insert(path, entry),
        };
    }
    let record = Record {
        own: held.own,
        generation: held.generation,
        digest: held.digest,
        kit: held.kit,
        next: held.next,
        used: held.used,
        went: held.went,
        moved: join.tree.clone().map(|from| Moved {
            from,
            to: to.to_owned(),
            at: rfc3339(SystemTime::now()),
            new: true,
            former,
        }),
        files,
        left_out,
        ..bare
    };
    files::save(&places.record, &record)?;
    // What a lay left beside the former files, and what they were ahead of the kit, has no use behind this.
    files::remove(&places.left)?;
    files::remove(&places.was)
}

/// The directory that the record of JOIN is of, where the store has gone over to it.
pub fn stands_at(top: &Top, join: &Join) -> Res<Option<PathBuf>> {
    Ok(record(top, join)?.and_then(|held| Some(held.moved?.to)))
}

/// Each file that another kit of this host has laid or taken in, by its whole path, with the name of its join.
fn others(top: &Top, join: &Join) -> Res<BTreeMap<PathBuf, String>> {
    let (joins, _) = top.joins()?;
    let mut all = BTreeMap::new();
    for other in joins.iter().flat_map(|laid| &laid.join) {
        let same = (&other.campaign, &other.kit) == (&join.campaign, &join.kit);
        let Some(dir) = other.tree.as_ref().filter(|_| !same) else {
            continue;
        };
        // A record that does not read is a fault of its own join.
        let held = files::optional::<Record>(&places(top, other).record);
        let held = held.ok().flatten().unwrap_or_default();
        // A move that was cut has its record ahead of its join.
        let dir = held.moved.as_ref().map_or(dir, |moved| &moved.to);
        let name = format!("{}/{}", other.campaign, other.kit);
        all.extend(
            held.files
                .into_keys()
                .map(|path| (dir.join(path), name.clone())),
        );
    }
    Ok(all)
}

/// Refuses TREE where the campaign has one of its files off its list of open files. The refusal says how many.
pub fn open_alone(join: &Join, held: &Record, tree: &Path) -> Res<()> {
    let Some(dir) = &join.tree else {
        return Ok(());
    };
    if join.listed.is_none() && held.forgotten.is_empty() {
        return Ok(());
    }
    // TREE can be the campaign's own directory, lie in it or hold it, so its names count ahead of any read.
    let (root, home) = (tree.canonicalize().at(tree.display())?, dir.canonicalize());
    let mut names = Vec::new();
    paths(tree, "", &mut names)?;
    if tree.join(META).is_dir() {
        paths(tree, META.trim_end_matches('/'), &mut names)?;
    }
    let open = Open::of(join, held);
    let source_is_shut = |path: &str| {
        let (Ok(home), path) = (&home, root.join(path)) else {
            return false;
        };
        let own = path.strip_prefix(home).ok().and_then(Path::to_str);
        own.is_some_and(|own| !open.holds(own))
    };
    let shut = |path: &&String| open.shuts(dir, path) || source_is_shut(path);
    match names.iter().filter(shut).count() {
        0 => Ok(()),
        off => Err(left_out(off)),
    }
}

fn left_out(off: usize) -> String {
    format!(
        "{off} of its files stand in the campaign and off its list of open files. The store opened none of them"
    )
}

/// The acts of one lay, written ahead of the first of them. An interrupted one is undone whole.
#[derive(Deserialize, Serialize)]
struct Journal {
    digest: String,
    /// The number that the record has once this lay is done. A release can have the tree of the one before it. An earlier build
    /// names none.
    #[serde(default)]
    generation: Option<u64>,
    /// The copies are being made beside their places, and no place has changed yet. An earlier build never says so.
    #[serde(default)]
    staging: bool,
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
    /// Whether the store may read the file closed. The journal of an earlier build says it by `mode` alone.
    #[serde(default)]
    known: Option<bool>,
    /// A vacant directory gives way to the file.
    #[serde(default)]
    vacant: bool,
    /// `cleared` records directory paths and their original permission modes, with parents before children.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    cleared: Vec<(String, u32)>,
}

impl Record {
    /// How many files of the release the directory did not have when the store took it in, with no release laid since.
    pub fn lacks(&self) -> usize {
        self.left_out.len()
    }

    /// An earlier build laid this revision, and its record of what is the campaign's own can lack something: what the
    /// campaign took back of a release that it was joined to, and what it changed while a newer release was refused.
    pub fn earlier(&self) -> bool {
        self.kit.is_none() && !self.generation.is_multiple_of(STEP)
    }
}

impl Step {
    /// Whether the campaign's file was closed to others ahead of the lay.
    fn known(&self) -> bool {
        self.known.unwrap_or(self.mode.is_some_and(closed))
    }
}

struct Places {
    record: PathBuf,
    journal: PathBuf,
    back: PathBuf,
    left: PathBuf,
    lists: PathBuf,
    /// The files that stood in the campaign ahead of the kit, where a lay changed them.
    was: PathBuf,
}

impl Places {
    fn was_of(&self, path: &str, sum: &str) -> Res<PathBuf> {
        let (_, name) = sha256(format!("{path}\0{sum}").as_bytes()).at(path)?;
        Ok(self.was.join(name))
    }

    fn was_before_0_3_10(&self, path: &str) -> Res<PathBuf> {
        let (_, name) = sha256(path.as_bytes()).at(path)?;
        Ok(self.was.join(name))
    }

    /// Gives the copy of PATH the name under which 0.3.9 looks for it too, for a store that goes back to that build.
    fn link_for_0_3_9(&self, path: &str, was: &Entry) -> Res<()> {
        let (copy, name) = (self.was_of(path, &was.0)?, self.was_before_0_3_10(path)?);
        let inode = |path: &Path| path.symlink_metadata().ok().map(|seen| seen.ino());
        if inode(&copy).is_some_and(|of| inode(&name) != Some(of)) {
            files::remove(&name)?;
            fs::hard_link(&copy, &name).at(name.display())?;
        }
        Ok(())
    }

    fn former(&self, path: &str, was: &Entry) -> Res<Option<(PathBuf, Option<u32>)>> {
        for copy in [self.was_of(path, &was.0)?, self.was_before_0_3_10(path)?] {
            let now = crate::attach::look(&copy, || regular(CWD, &copy).and_then(entry))?;
            if now.is_some_and(|now| now.0 == was.0) {
                let mode = copy.metadata().at(path)?.permissions().mode() & 0o7777;
                return Ok(Some((copy, (!closed(mode)).then_some(mode))));
            }
        }
        Ok(None)
    }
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
        left: with(".left"),
        lists: with(".earlier"),
        was: with(".was"),
    }
}

/// Where the lists of the kit's earlier releases stand until the first lay is done.
pub fn lists(top: &Top, join: &Join) -> PathBuf {
    places(top, join).lists
}

pub fn record(top: &Top, join: &Join) -> Res<Option<Record>> {
    let mut held: Option<Record> = files::optional(&places(top, join).record)?;
    if let Some(held) = &mut held {
        // A name that was noted ahead of the list is shown no more.
        let mut changed = std::mem::take(&mut held.changed);
        let open = Open::of(join, held);
        changed.retain(|path, _| open.holds(path));
        held.changed = changed;
    }
    Ok(held)
}

/// Whether the fault WHY of the join PART, `CAMPAIGN/KIT`, is its lay's wait for the campaign's moment.
pub fn waits_by_choice(top: &Top, part: &str, why: &str) -> bool {
    let record = format!("{}.json", part.replacen('/', ".", 1));
    let held = files::optional::<Record>(&top.at("lays").join(record));
    let refusal = held.ok().flatten().and_then(|held| held.refusal);
    let (campaign, kit) = part.split_once('/').unwrap_or_default();
    let key = Subscription {
        campaign: campaign.to_owned(),
        kit: kit.to_owned(),
    };
    refusal.is_some_and(|refusal| refusal.waits && refusal.overdue(top, &key) == why)
}

/// A regular file to read. A link and any other entry is an error, and no open waits for a writer.
pub fn regular(at: impl AsFd, name: impl rustix::path::Arg) -> std::io::Result<File> {
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let file = File::from(openat(at, name, flags, Mode::empty())?);
    match file.metadata()?.is_file() {
        true => Ok(file),
        false => Err(std::io::Error::other("no regular file")),
    }
}

/// Makes the directory NAME in AT for every login to read, whatever the umask of this call. A release names no mode
/// of a directory, as it names none of a file.
pub fn new_directory(at: impl AsFd, name: impl rustix::path::Arg + Copy) -> Result<(), Errno> {
    let mode = Mode::from_raw_mode(0o755);
    mkdirat(&at, name, mode)?;
    let dir = openat(at, name, FOLDER, Mode::empty())?;
    // What the directory above hands on, such as its group, stays.
    fchmod(&dir, Mode::from_raw_mode(fstat(&dir)?.st_mode) | mode)
}

/// The campaign's file NAME in AT to read. One that is closed to others is an error, unless KNOWN says that it was so
/// ahead of the lay. The name can lead to another file by the time of the open, so the open file is asked again.
fn open_to_read(
    at: impl AsFd,
    name: impl rustix::path::Arg + Copy,
    known: bool,
) -> std::io::Result<File> {
    let refused = |mode| closed(mode) && !known;
    if !refused(statat(&at, name, AtFlags::SYMLINK_NOFOLLOW)?.st_mode) {
        let file = regular(at, name)?;
        if !refused(file.metadata()?.permissions().mode()) {
            return Ok(file);
        }
    }
    Err(ErrorKind::PermissionDenied.into())
}

/// The file NAME in AT. None: absent, closed to this login, or no regular file.
fn seen(at: impl AsFd, name: impl rustix::path::Arg) -> Option<Entry> {
    regular(at, name).and_then(entry).ok()
}

fn entry(file: File) -> std::io::Result<Entry> {
    let mode = file.metadata()?.permissions().mode();
    let (_, sum) = sha256(file)?;
    // Any of the three bits makes a program, as in the digest of a tree.
    Ok(Entry(sum, mode & 0o111 != 0))
}

/// The campaign's file NAME in AT. One that is closed to others is opened only where KNOWN says that it was so ahead
/// of the lay. None: absent, or no regular file.
fn theirs(at: impl AsFd, name: impl rustix::path::Arg + Copy, known: bool) -> Option<Entry> {
    let mode = statat(&at, name, AtFlags::SYMLINK_NOFOLLOW).ok()?.st_mode;
    if FileType::from_raw_mode(mode) != FileType::RegularFile {
        return None;
    }
    let read = open_to_read(at, name, known).and_then(entry).ok();
    Some(read.unwrap_or_else(|| Entry(CLOSED.into(), mode & 0o111 != 0)))
}

const FOLDER: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

fn inner(dir: &OwnedFd) -> Result<Vec<CString>, Errno> {
    let mut names = Vec::new();
    for entry in Dir::read_from(dir)? {
        let name = entry?.file_name().to_owned();
        if !matches!(name.to_bytes(), b"." | b"..") {
            names.push(name);
        }
    }
    Ok(names)
}

/// Ends well where NAME in AT is a directory that holds no file at any depth. A link in it is an entry like
/// a file.
fn vacant(at: impl AsFd, name: impl rustix::path::Arg) -> Result<(), Errno> {
    let dir = openat(at, name, FOLDER, Mode::empty())?;
    for name in inner(&dir)? {
        vacant(&dir, name.as_c_str())?;
    }
    Ok(())
}

/// Removes the vacant directory NAME in AT, the inner ones first. One that holds a file stays as it is, with
/// its permissions.
fn clear(at: impl AsFd, name: impl rustix::path::Arg + Copy) -> Result<(), Errno> {
    vacant(&at, name)?;
    remove(at, name)
}

fn remove(at: impl AsFd, name: impl rustix::path::Arg + Copy) -> Result<(), Errno> {
    let dir = openat(&at, name, FOLDER, Mode::empty())?;
    let mode = Mode::from_raw_mode(fstat(&dir)?.st_mode);
    // No entry leaves a directory that is closed to writing.
    fchmod(&dir, mode | Mode::RWXU)?;
    let gone = inner(&dir).and_then(|names| {
        for name in names {
            remove(&dir, name.as_c_str())?;
        }
        unlinkat(at, name, AtFlags::REMOVEDIR)
    });
    if gone.is_err() {
        // A file has arrived since the look, and the directory is the campaign's again.
        fchmod(&dir, mode)?;
    }
    gone
}

/// Opens the directory PATH below DIR to name entries in it. No link on the way is followed, from the root
/// on: a join names the real path of its directory, so a link there has come since.
fn enter(dir: &Path, path: &Path, make: bool) -> Result<OwnedFd, Errno> {
    let flags = OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC;
    let mut at = openat(CWD, "/", flags, Mode::empty())?;
    let above = dir.strip_prefix("/").map_err(|_| Errno::INVAL)?;
    let names = above.iter().map(|name| (name, false));
    for (name, make) in names.chain(path.iter().map(|name| (name, make))) {
        let next = || openat(&at, name, flags | OFlags::NOFOLLOW, Mode::empty());
        let found = match next() {
            Err(Errno::NOENT) if make => {
                new_directory(&at, name)?;
                next()?
            }
            found => found?,
        };
        at = found;
    }
    Ok(at)
}

/// A name in the campaign's directory. The directory that holds it is open, so each act stays in it, whatever
/// comes to stand on the way there.
struct Spot<'a> {
    held: OwnedFd,
    name: &'a str,
}

impl<'a> Spot<'a> {
    fn of(dir: &Path, path: &'a str, make: bool) -> Result<Spot<'a>, Errno> {
        let (parent, name) = path.rsplit_once('/').unwrap_or(("", path));
        enter(dir, Path::new(parent), make).map(|held| Spot { held, name })
    }

    fn seen(&self, known: bool) -> Option<Entry> {
        theirs(&self.held, self.name, known)
    }

    /// The type and the permissions of the entry NAME beside this one. A link has its own.
    fn mode(&self, name: &str) -> Result<u32, Errno> {
        statat(&self.held, name, AtFlags::SYMLINK_NOFOLLOW).map(|stat| stat.st_mode)
    }

    fn kind(&self, name: &str) -> Result<FileType, Errno> {
        self.mode(name).map(FileType::from_raw_mode)
    }

    fn bytes(&self, known: bool) -> std::io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        open_to_read(&self.held, self.name, known)?.read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    fn rename(&self, from: &str, to: &str) -> Result<(), Errno> {
        renameat(&self.held, from, &self.held, to)
    }

    fn remove(&self, name: &str) -> Result<(), Errno> {
        unlinkat(&self.held, name, AtFlags::empty())
    }
}

/// The files of a tree by their paths.
pub type Tree = BTreeMap<String, Entry>;

/// The files of a tree with those that it brings for the store itself.
pub fn whole(root: &Path) -> Res<Tree> {
    let mut found = kit(root)?;
    walk(root, "", &mut found)?;
    Ok(found)
}

/// What a tree brings for the store itself, its checks among it.
fn kit(root: &Path) -> Res<Tree> {
    let mut found = BTreeMap::new();
    let name = META.trim_end_matches('/');
    if root.join(name).is_dir() {
        walk(root, name, &mut found)?;
    }
    Ok(found)
}

fn walk(root: &Path, below: &str, found: &mut BTreeMap<String, Entry>) -> Res<()> {
    let mut names = Vec::new();
    paths(root, below, &mut names)?;
    for path in names {
        let file =
            seen(CWD, root.join(&path)).ok_or_else(|| format!("{path}: it does not read"))?;
        found.insert(path, file);
    }
    Ok(())
}

/// The path of each file of the tree ROOT in BELOW. It opens none of them.
pub fn paths(root: &Path, below: &str, found: &mut Vec<String>) -> Res<()> {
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
                paths(root, &path, found)?;
            }
        } else {
            found.push(path);
        }
    }
    Ok(())
}

// Names what has the place of a directory on the way to PATH.
fn real_parent(dir: &Path, path: &str) -> Res<()> {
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
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(format!("{}: {error}", at.display())),
        }
    }
    Ok(())
}

// The name of the new file at PATH until it takes its place. It holds the release, so it meets no file of
// the campaign.
fn staged(path: &str, digest: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or_default();
    format!(".{name}.kit-store-{}", &digest[..digest.len().min(12)])
}

// The name of the directory that gives way to the file at PATH.
fn aside(path: &str, digest: &str) -> String {
    staged(path, digest) + ASIDE
}

const ASIDE: &str = "-was";

// The new file keeps the mode of the one it replaces, but for the bits that make it a program.
fn stage(
    from: &Path,
    spot: &Spot,
    to: &str,
    program: bool,
    mode: Option<u32>,
) -> std::io::Result<()> {
    let mode = match mode {
        Some(mode) if (mode & 0o111 != 0) == program => mode,
        // Who may read the file may also start it, and nobody else gains anything.
        Some(mode) if program => mode | ((mode & 0o444) >> 2),
        Some(mode) => mode & !0o111,
        _ if program => 0o755,
        _ => 0o644,
    };
    let mut from = File::open(from)?;
    // Nobody else reads the copy ahead of its own permissions.
    let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC;
    let mut out = File::from(openat(&spot.held, to, flags, Mode::RUSR | Mode::WUSR)?);
    std::io::copy(&mut from, &mut out)?;
    out.set_permissions(Permissions::from_mode(mode))?;
    out.sync_all()
}

/// Brings the names that STEPS change to the disk.
fn settle(dir: &Path, steps: &[Step]) -> Res<()> {
    sync_beside(dir, steps.iter().map(|step| &step.path))
}

/// Brings the directories of PATHS, and those on the way to them, to the disk.
fn sync_beside<'a>(dir: &Path, paths: impl Iterator<Item = &'a String>) -> Res<()> {
    let changed: BTreeSet<_> = paths
        .flat_map(|path| Path::new(path).ancestors().skip(1))
        .collect();
    for parent in changed {
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
        let synced = enter(dir, parent, false).and_then(|held| {
            match openat(held, ".", flags, Mode::empty()) {
                // The owner may name a file in it and may not read it, so its file system is synced whole.
                Err(Errno::ACCESS) => openat(CWD, dir, flags, Mode::empty()).and_then(syncfs),
                held => held.and_then(fsync),
            }
        });
        match synced {
            // Where the directory is gone or another entry has its place, no name of the lay is left.
            Err(Errno::NOENT | Errno::NOTDIR) => {}
            synced => synced.at(dir.join(parent).display())?,
        }
    }
    Ok(())
}

/// Each path that a lay changed with a name beside it that a closed directory kept back.
type Left = BTreeSet<(String, String)>;

/// Removes NAME, which a lay made beside a file: a copy, or a directory that gave way. Such a directory with a file in
/// it is the campaign's and stays. One that cannot be looked into is an error, since nothing says whose it is.
fn discard(spot: &Spot, name: &str) -> Result<(), Errno> {
    let removed = match name.ends_with(ASIDE) {
        true => clear(&spot.held, name),
        false => spot.remove(name),
    };
    let gone = || matches!(spot.kind(name), Err(Errno::NOENT | Errno::NAMETOOLONG));
    match removed {
        // An entry of the other type has the name, or a file lies in the directory.
        Err(Errno::ISDIR | Errno::NOTDIR) => Ok(()),
        Err(_) if gone() => Ok(()),
        removed => removed,
    }
}

/// Tries again each name that a lay left.
pub fn sweep(top: &Top, join: &Join) -> Res<()> {
    match &join.tree {
        Some(dir) => tidy(dir, &places(top, join)),
        None => Ok(()),
    }
}

fn tidy(dir: &Path, places: &Places) -> Res<()> {
    let Some(left) = files::optional::<Left>(&places.left)? else {
        return Ok(());
    };
    let stays = |(path, name): &&(String, String)| match Spot::of(dir, path, false) {
        Err(Errno::NOENT | Errno::NOTDIR) => !dir.is_dir(),
        spot => spot.and_then(|spot| discard(&spot, name)).is_err(),
    };
    let still: Left = left.iter().filter(stays).cloned().collect();
    if still == left {
        return Ok(());
    }
    // A name that a loss of power brings back must still be noted.
    sync_beside(dir, left.iter().map(|(path, _)| path))?;
    match still.is_empty() {
        true => files::remove(&places.left),
        false => files::save(&places.left, &still),
    }
}

fn keep(places: &Places, new: Left) -> Res<()> {
    if new.is_empty() {
        return Ok(());
    }
    let mut all: Left = files::optional(&places.left)?.unwrap_or_default();
    all.extend(new);
    files::save(&places.left, &all)
}

fn left(places: &Places) -> Res<Vec<String>> {
    let left: Left = files::optional(&places.left)?.unwrap_or_default();
    let beside = |(path, name): &(String, String)| Path::new(path).with_file_name(name);
    let shown = left.iter().map(beside);
    Ok(shown.map(|path| path.display().to_string()).collect())
}

fn undo(dir: &Path, places: &Places) -> Res<()> {
    let Some(journal) = files::optional::<Journal>(&places.journal)? else {
        return Ok(());
    };
    let held: Record = files::optional(&places.record)?.unwrap_or_default();
    let done = journal.generation.is_none_or(|n| n == held.generation);
    if done && held.digest == journal.digest {
        return finish(dir, places, &journal);
    }
    let (mut stuck, mut left) = (Vec::new(), Left::new());
    for step in journal.steps.iter().rev() {
        if let Err(why) = take_back(dir, places, step, &journal, &mut left) {
            stuck.push(why);
        }
    }
    if !stuck.is_empty() {
        return Err(format!("the way back waits for {}", list(&stuck)));
    }
    // The way back stays until what it restored is on disk.
    settle(dir, &journal.steps)?;
    keep(places, left)?;
    files::remove(&places.journal)?;
    files::remove(&places.back)?;
    tidy(dir, places)
}

/// Takes one step of a lay back. A way back that was cut off does it again and goes on from what stands.
fn take_back(
    dir: &Path,
    places: &Places,
    step: &Step,
    journal: &Journal,
    left: &mut Left,
) -> Res<()> {
    let (path, digest) = (&step.path, &journal.digest);
    let spot = match Spot::of(dir, path, step.from.is_some()) {
        // The new file went with its directory, or a link has that directory's place.
        Err(Errno::NOENT | Errno::NOTDIR) if step.from.is_none() => return Ok(()),
        spot => spot.at(path)?,
    };
    let (staged, aside) = (staged(path, digest), aside(path, digest));
    let Some(Entry(_, program)) = &step.from else {
        // The lay renames its copy to the place. While the copy stands, or none was renamed yet, the file in the place
        // is the campaign's and stays unopened. The copy shows this to a second way back, so it goes behind the journal.
        let laid = !journal.staging && spot.kind(&staged) == Err(Errno::NOENT);
        if !laid {
            left.insert((path.clone(), staged));
        } else if step.to.is_some() && spot.seen(step.known()) == step.to {
            spot.remove(spot.name).at(path)?;
        }
        if step.vacant && spot.kind(&aside) == Ok(FileType::Directory) {
            match spot.rename(&aside, spot.name) {
                // What has arrived in its place is the campaign's and stays.
                Err(Errno::NOTDIR | Errno::NOTEMPTY | Errno::EXIST) => {
                    if discard(&spot, &aside).is_err() {
                        left.insert((path.clone(), aside));
                    }
                }
                done => done.at(path)?,
            }
        }
        return refill(dir, &step.cleared).at(path);
    };
    if discard(&spot, &staged).is_err() {
        left.insert((path.clone(), staged.clone()));
    }
    let now = spot.seen(step.known());
    let theirs = match (&now, spot.kind(spot.name)) {
        (Some(_), _) => now != step.to,
        (None, Err(Errno::NOENT)) => false,
        (None, kind) => kind.at(path)? != FileType::RegularFile,
    };
    // A step can change the permissions alone.
    let moded = step.from == step.to && other(step.mode, spot.mode(spot.name).ok());
    // Someone changed the file behind the lay, or put another entry there. That stays.
    if theirs || (now == step.from && !moded) {
        return Ok(());
    }
    let kept = places.back.join(path);
    if !kept.is_file() {
        return Err(format!("{path}, which it lacks"));
    }
    stage(&kept, &spot, &staged, *program, step.mode).at(path)?;
    spot.rename(&staged, spot.name).at(path)
}

/// `refill` restores child modes before parent modes so restrictive parent permissions cannot block access to children.
fn refill(dir: &Path, cleared: &[(String, u32)]) -> Result<(), Errno> {
    for (path, _) in cleared {
        let made =
            Spot::of(dir, path, false).and_then(|spot| mkdirat(&spot.held, spot.name, Mode::RWXU));
        match made {
            Err(Errno::EXIST | Errno::NOENT | Errno::NOTDIR) => {}
            made => made?,
        }
    }
    for (path, mode) in cleared.iter().rev() {
        let held = Spot::of(dir, path, false)
            .and_then(|spot| openat(&spot.held, spot.name, FOLDER, Mode::empty()));
        match held {
            Err(Errno::NOENT | Errno::NOTDIR) => {}
            held => {
                let held = held?;
                fchmod(&held, Mode::from_bits_truncate(*mode as _))?;
                fsync(&held)?;
            }
        }
    }
    Ok(())
}

/// Ends a lay whose record stands. The directories that gave way go, and then the way back.
fn finish(dir: &Path, places: &Places, journal: &Journal) -> Res<()> {
    let mut left = Left::new();
    for step in journal.steps.iter().filter(|step| step.vacant) {
        let aside = aside(&step.path, &journal.digest);
        match Spot::of(dir, &step.path, false).and_then(|spot| discard(&spot, &aside)) {
            Ok(()) | Err(Errno::NOENT | Errno::NOTDIR) => {}
            Err(_) => {
                left.insert((step.path.clone(), aside));
            }
        }
    }
    keep(places, left)?;
    files::remove(&places.lists)?;
    files::remove(&places.journal)?;
    files::remove(&places.back)
}

/// The name of a file in a sentence, where NOW is what the campaign has of it.
fn named_as(path: &str, now: Option<&Entry>) -> String {
    match now.is_some_and(Entry::closed) {
        true => format!("{path} (closed)"),
        false => path.to_owned(),
    }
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

/// Whether the kit has a file NAME, or one that it stands for, in the working directory or in the release `TREE`. A name with another part than
/// plain ones, such as a whole path, `..`, an inner `.` or two slashes in a row, is none that a release could name, so it stands nowhere.
pub fn stands_here(name: &str) -> bool {
    let mut parts = name.trim_end_matches('/').split('/');
    if parts.any(|part| matches!(part, "" | "." | "..")) {
        return false;
    }
    let tree = std::env::var_os("TREE").map(PathBuf::from);
    [Some(PathBuf::from(".")), tree]
        .iter()
        .flatten()
        .any(|dir| {
            let path = dir.join(name);
            let beside = path.parent().map(fs::read_dir);
            let mut beside = beside.into_iter().flatten().flatten().flatten();
            let own = path.file_name().unwrap_or_default().to_string_lossy();
            beside.any(|entry| words::means(&own, &entry.file_name().to_string_lossy()))
        })
}

/// Runs a test of the campaign in its directory. The return is its last words, and with them how a failed one
/// ended. A test that does not start is an error.
fn ask(
    script: &Path,
    dir: &Path,
    (tree, generation, since): (&Path, u64, &str),
    diff: Option<&str>,
    scratch: &Path,
    limit: Duration,
) -> Res<Result<String, String>> {
    let most = (scratch, limit, LINES);
    let said = ask_with(script, dir, (tree, generation, since), diff, most, &[])?;
    Ok(said.map_err(files::of_program))
}

/// The same with more words in the environment of the test. KIT_STORE is the program of this store, for a test that asks it something.
fn ask_with(
    script: &Path,
    dir: &Path,
    (tree, generation, since): (&Path, u64, &str),
    diff: Option<&str>,
    (scratch, limit, lines): (&Path, Duration, usize),
    more: &[(&str, &Path)],
) -> Res<Result<String, String>> {
    // A failed lookup reads as an absent file, so a second one follows.
    let patch = diff.filter(|file| (0..2).any(|_| Path::new(file).is_file()));
    // A file that the script makes in its working directory is the campaign's. This place goes behind it.
    let own = scratch.join("asked");
    files::remove(&own)?;
    files::directory(&own)?;
    let (ended, last) = bounded(
        Command::new(script)
            .current_dir(dir)
            .env("GENERATION", generation.to_string())
            .env("TREE", tree)
            .env("SINCE", since)
            .env("KIT_STORE_READS_GO", "1")
            .env_remove("DIFF")
            .envs(patch.map(|file| ("DIFF", file)))
            .env_remove("CHANGES")
            .env_remove("REST")
            .envs(more.iter().copied())
            .env("TMPDIR", &own),
        &scratch.join("asked.log"),
        limit,
        lines,
    )?;
    files::remove(&own)?;
    Ok(match ended {
        Ok(status) if status.success() => Ok(last),
        Ok(status) => Err(format!("{status}: {last}")),
        Err(why) => Err(format!("{why}: {last}")),
    })
}

/// The lock at PATH, a file or a directory, held alone. The other word says why not.
fn held_alone(path: &Path) -> Res<Result<File, String>> {
    let shown = path.display();
    // Without NONBLOCK the open of a pipe would wait for its other end.
    let flags = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let file = File::from(openat(CWD, path, flags, Mode::empty()).at(&shown)?);
    let kind = file.metadata().at(&shown)?;
    if !kind.is_file() && !kind.is_dir() {
        return Err(format!("{shown}: no file and no directory, so no lock"));
    }
    match file.try_lock() {
        Ok(()) => Ok(Ok(file)),
        Err(TryLockError::WouldBlock) => Ok(Err(format!("another program holds {shown}"))),
        Err(TryLockError::Error(fault)) => Err(format!("{shown}: {fault}")),
    }
}

/// `bounded` redirects stdout and stderr to `log`. When it observes the child's exit, or that elapsed time exceeds `limit`, it
/// attempts to send SIGKILL to the child's process group. It returns the exit status or the stop reason, along with up to the
/// last LINES lines of the output. A failed spawn is an error.
pub fn bounded(
    command: &mut Command,
    log: &Path,
    limit: Duration,
    lines: usize,
) -> Res<(Result<ExitStatus, String>, String)> {
    let program = PathBuf::from(command.get_program());
    let out = File::create(log).at(log.display())?;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(out.try_clone().at("log")?)
        .stderr(out)
        .process_group(0)
        .spawn()
        .at(program.display())?;
    let begun = Instant::now();
    let group = Pid::from_child(&child);
    let look = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
    let stopped = loop {
        if waitid(WaitId::Pid(group), look)
            .at(program.display())?
            .is_some()
        {
            break None;
        }
        if log.metadata().is_ok_and(|seen| seen.len() > SAID) {
            break Some(format!("more than {} MiB of output", SAID / 1024 / 1024));
        }
        if begun.elapsed() > limit {
            break Some(format!("no end within {} s", limit.as_secs_f64()));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    // Nothing that the test started may go on behind its end, where it could write over a way back. The
    // unread end of the test keeps the group's number its own until here.
    let _ = kill_process_group(group, Signal::KILL);
    let ended = child.wait().at(program.display())?;
    let said = tail(log).unwrap_or_default();
    let said = String::from_utf8_lossy(&said);
    // The first line of a longer output can be the end of a line.
    let cut = log.metadata().is_ok_and(|seen| seen.len() > LAST);
    let said = format!("{}{said}", if cut { "..." } else { "" });
    let last: Vec<_> = said.trim_end().lines().collect();
    let last = last[last.len().saturating_sub(lines)..].join("\n");
    Ok((stopped.map_or(Ok(ended), Err), last))
}

fn tail(path: &Path) -> std::io::Result<Vec<u8>> {
    let file = File::open(path)?;
    let from = file.metadata()?.len().saturating_sub(LAST);
    let mut bytes = vec![0; LAST as usize];
    let read = file.read_at(&mut bytes, from)?;
    bytes.truncate(read);
    Ok(bytes)
}

/// Takes a lay back that a kill cut off. No other one does it where none may follow.
pub fn take_back_cut(top: &Top, join: &Join) -> Res<()> {
    match &join.tree {
        Some(dir) => undo(dir, &places(top, join)),
        None => Ok(()),
    }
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
    drop_withheld(&places, &mut held)?;
    let changed = changes(dir, &held, &Open::of(join, &held));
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

fn changes(dir: &Path, held: &Record, open: &Open) -> BTreeMap<String, Option<Entry>> {
    let files = held.files.iter().filter(|(path, _)| open.holds(path));
    let beyond = held.beyond.iter().filter(|path| open.holds(path));
    let differs = |(path, entry): (&String, &Entry)| {
        let now = theirs(CWD, &dir.join(path), held.closed.contains(path));
        (now.as_ref() != Some(entry)).then(|| (path.clone(), now))
    };
    let mut changed: BTreeMap<_, _> = files.filter_map(differs).collect();
    changed.extend(beyond.filter_map(|path| {
        let now = theirs(CWD, &dir.join(path), held.closed.contains(path))?;
        Some((path.clone(), Some(now)))
    }));
    changed
}

// Whether TO is the file as it was BEFORE the campaign's change that NOW holds.
fn back(before: Option<&Entry>, to: Option<&Entry>, now: Option<&Entry>) -> bool {
    let text = |entry: Option<&Entry>| entry.map(|e| e.0.clone());
    before == to || (text(before) == text(to) && text(before) != text(now))
}

/// Brings the campaign's directory to the release in TREE. It lays every file of the release or
/// none. The campaign's own test, where the join names one, runs behind the lay, and its failure
/// takes the lay back. The lay of `Own::Copied` writes no file, and that of `Own::Made` writes none when the campaign has
/// changed one of its files. Each file that differs from TREE then counts as changed by the campaign.
pub fn lay(
    top: &Top,
    join: &Join,
    (generation, digest, tree): (u64, &str, &Path),
    own: Own,
    diff: Option<&str>,
    earlier: &mut Earlier,
    asks: Option<u64>,
) -> Res<Lay> {
    let Some(dir) = &join.tree else {
        return Ok(Lay::Done);
    };
    let places = places(top, join);
    let number = told(top, &key_of(join), generation);
    files::directory(&top.at("lays"))?;
    undo(dir, &places)?;
    let mut held: Record = files::optional(&places.record)?.unwrap_or_default();
    let noted = held.next.take_if(|(next, _)| next == digest);
    let noted = noted.or(held.used.take_if(|(used, _)| used == digest));
    // A later release with the same tree still brings what the campaign's new directory lacks.
    if held.digest == digest && held.left_out.is_empty() {
        // A release that joins to the very tree that stands still changes what the campaign's own is.
        if held.generation != generation || held.refusal.is_some() || noted.is_some() {
            let own = noted.map_or(held.own, |(_, own)| own);
            let held = Record {
                generation,
                refusal: None,
                own,
                ..held
            };
            files::save(&places.record, &held)?;
        }
        return Ok(Lay::Done);
    }
    let mut new = BTreeMap::new();
    walk(tree, "", &mut new)?;
    let mut steps = Vec::new();
    let mut taken = BTreeSet::new();
    let mut kept = BTreeMap::new();
    let (mut both, mut dropped) = (BTreeMap::new(), Vec::new());
    let first = held.digest.is_empty();
    let as_stands = first
        && fs::read_to_string(tree.join(AS_STANDS)).is_ok_and(|name| name.trim() == join.campaign);
    let open = Open::of(join, &held);
    let mut off = 0;
    let (mut let_go, mut restored) = (Vec::new(), BTreeMap::new());
    let mut former_modes = BTreeMap::new();
    let (others, mut clash) = (others(top, join)?, BTreeMap::<_, Vec<_>>::new());
    let mut still_out = Tree::new();
    let paths = held.files.keys().chain(new.keys()).chain(&held.beyond);
    for path in paths.collect::<BTreeSet<_>>() {
        let (old, to) = (held.files.get(path), new.get(path));
        let may_read = open.holds(path);
        let mut shut = || off += usize::from(to.is_some() && matches!(own, Own::No));
        if open.shuts(dir, path) {
            shut();
            continue;
        }
        // One of two kits has a file. The other one lays it neither anew nor otherwise, and takes none away.
        let holder = others.get(&dir.join(path));
        if let Some(holder) =
            holder.filter(|_| to.is_some() && to != old && !matches!(own, Own::Copied))
        {
            clash.entry(holder).or_default().push(path.clone());
            continue;
        }
        // A revision of the campaign writes nothing and takes no file from the other kit.
        if let (Some(_), Own::Copied, None, Some(to)) = (holder, &own, old, to) {
            still_out.insert(path.clone(), to.clone());
            continue;
        }
        // The release has it no more, and it stood here ahead of the kit. It is the campaign's again, as it reads now.
        let theirs = holder.is_some() || !held.made.contains(path);
        let theirs = theirs && old.is_some() && to.is_none();
        let theirs = theirs && !matches!(own, Own::Copied);
        let edited = held.own.contains_key(path);
        let was = held.was.get(path);
        let was = was.filter(|_| theirs && !edited && holder.is_none());
        if theirs && was.is_none() {
            let_go.extend(files::stands(&dir.join(path)).then(|| path.clone()));
            continue;
        }
        let strict = matches!(own, Own::No | Own::Back) && (old.is_some() || to.is_some());
        if strict {
            match real_parent(dir, path) {
                // A link of the campaign has the place of one of its directories.
                Err(_) if !may_read => {
                    shut();
                    continue;
                }
                // The stopped release lacks it, so what the campaign has on the way to it stays.
                Err(_) if matches!(own, Own::Back) && old.is_none() => {
                    kept.insert(path.clone(), None);
                    continue;
                }
                parent => parent?,
            }
        }
        let mut blocked = false;
        let spot = match Spot::of(dir, path, false) {
            Err(Errno::NOENT) => None,
            Err(Errno::NOTDIR) if !strict => {
                blocked = true;
                None
            }
            spot => Some(spot.at(path)?),
        };
        let spot = spot.as_ref();
        let known = held.closed.contains(path);
        // The mode comes ahead of the read, so a file that is closed from here on is not one of these.
        let mode = spot.and_then(|spot| spot.mode(spot.name).ok());
        // A file off the list that has arrived since the look above. One that comes later still holds the lay's rename up.
        if mode.is_some() && !may_read {
            shut();
            continue;
        }
        let known = known && mode.is_some_and(closed);
        let now = spot.filter(|_| may_read);
        let now = now.and_then(|spot| spot.seen(known));
        if known && now.is_some() {
            taken.insert(path.clone());
        }
        let vacant = to.is_some() && spot.is_some_and(|spot| vacant(&spot.held, spot.name).is_ok());
        let stands = mode.is_some() && !vacant;
        if let Some(was) = was {
            let_go.extend(stands.then(|| path.clone()));
            // A lay had changed it. Where the campaign did not since, it gets its former bytes back.
            let copy = places.former(path, was)?.filter(|_| now.as_ref() == old);
            let had = copy.as_ref().and_then(|(_, had)| first_mode(*had, mode));
            if let Some((copy, _)) = copy.filter(|_| now.as_ref() != Some(was) || other(had, mode))
            {
                restored.insert(path.clone(), copy);
                former_modes.extend(had.map(|had| (path.clone(), had)));
                steps.push(Step {
                    vacant: false,
                    path: path.clone(),
                    mode: mode.map(|mode| mode & 0o7777),
                    known: Some(known),
                    from: now,
                    to: Some(was.clone()),
                    cleared: Vec::new(),
                });
            }
            continue;
        }
        let as_it_stood = held
            .was
            .get(path)
            .filter(|was| to == Some(was) && now.as_ref() == old);
        let had = as_it_stood
            .map(|was| places.former(path, was))
            .transpose()?;
        let had = had.flatten().and_then(|(_, had)| first_mode(had, mode));
        if now.as_ref() == to && (to.is_some() || !stands) && !other(had, mode) {
            continue;
        }
        former_modes.extend(had.map(|had| (path.clone(), had)));
        // On the first lay a file of an earlier release is the kit's, whoever laid it. No release has a closed one. The
        // same holds for one that a new directory of the campaign had in such a form.
        let last = held.left_out.get(path);
        let mut kits = || {
            let now = now.as_ref();
            let now = now.filter(|now| (first || last.is_some()) && !now.closed());
            now.is_some_and(|now| earlier.holds(path, now))
        };
        // A list that `renew` made of the others goes back with them.
        let follows = matches!(own, Own::Back) && join.renewed.contains(path);
        let before = held.own.get(path).filter(|_| !follows);
        // `carry` let the file by for the text that the campaign had set by hand, and the campaign has its own change there again.
        let again = matches!(own, Own::Back) && before.is_some();
        if as_stands {
            kept.insert(path.clone(), now);
        } else if again && now.as_ref() == old {
            both.insert(path.clone(), now);
        } else if now.as_ref() == old && (old.is_some() || !stands) && !blocked || kits() {
            if before.is_some_and(|before| back(before.as_ref(), to, now.as_ref())) {
                dropped.push(path.clone());
            }
            steps.push(Step {
                vacant,
                path: path.clone(),
                mode: now.as_ref().and(mode).map(|mode| mode & 0o7777),
                known: Some(known),
                from: now,
                to: to.cloned(),
                cleared: Vec::new(),
            });
        } else if to == old
            || last.is_some() && to == last
            || matches!(own, Own::Back) && old.is_none()
        {
            // The campaign changed it and this release does not. A file that the stopped release lacks holds up no way back.
            kept.insert(path.clone(), now);
        } else {
            both.insert(path.clone(), now);
        }
    }
    if off > 0 {
        return Err(left_out(off));
    }
    if let Some((other, paths)) = clash.first_key_value() {
        return Err(format!(
            "{}/{} and {other} would both lay {} in {}. A file has one kit, so nothing of this release was laid. Take these \
             paths out of one of the two",
            join.campaign,
            join.kit,
            list(paths),
            dir.display()
        ));
    }
    let record_alone = match own {
        Own::No | Own::Back => false,
        Own::Made => !both.is_empty(),
        Own::Copied => true,
    };
    if record_alone {
        kept.append(&mut both);
        kept.extend(steps.drain(..).map(|step| (step.path, step.from)));
        dropped.clear();
        // What the campaign's new directory had otherwise is no change of the campaign's, and no revision makes it one.
        for path in held.left_out.keys() {
            if let Some(entry) = new.get(path).filter(|_| kept.remove(path).is_some()) {
                still_out.insert(path.clone(), entry.clone());
            }
        }
    }
    if !both.is_empty() {
        let named = both.iter().map(|(path, now)| named_as(path, now.as_ref()));
        let named = list(&named.collect::<Vec<_>>());
        let mut why = format!("the campaign and this release both changed {named}");
        if first && number / STEP > 1 {
            why += ". On a first lay a file that an earlier release in the channel has too counts as the kit's, and \
                    none that was compared has these. The way out: move them away, or put an earlier release's file \
                    in their place. The next try, within the hour, then lays this release";
            if let Some(unread) = earlier.unread() {
                why += &format!(". Not compared yet: {unread}");
            }
        }
        if first && both.values().flatten().any(Entry::closed) {
            why += ". The store reads no closed file, so it compares one only once it is open to others";
        }
        let derived = both.keys().all(|path| join.renewed.contains(path));
        if !first && derived && matches!(own, Own::No) {
            why += &format!(
                ", which is written from the other files. `kit-store revise {} {}` ends this wait, by the campaign and once its files are at rest: this release \
                 then comes with the campaign's own {named}, and its checks read that",
                join.campaign, join.kit
            );
        }
        return Ok(Lay::Both(why));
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
        let mut needed = vec![staged(&step.path, digest)];
        needed.extend(step.vacant.then(|| aside(&step.path, digest)));
        let mut needed = needed
            .iter()
            .map(|name| dir.join(&step.path).with_file_name(name));
        if let Some(taken) = needed.find(|name| name.symlink_metadata().is_ok()) {
            return Err(format!(
                "{}: a file of the campaign has the name that the lay needs",
                taken.display()
            ));
        }
    }
    let mut went = None;
    if let Some(release) = asks.filter(|_| !steps.is_empty()) {
        let before = held.refusal.as_ref().filter(|r| r.generation == generation);
        let since = before.and_then(|refusal| Some(&*refusal.asks.as_ref()?.since));
        match go::given(top, join, release, since, &held.went)? {
            Ok(go) => went = Some((go.mark, release)),
            Err(lacks) => {
                let places = steps.iter().map(|step| match step.path.rsplit_once('/') {
                    Some((place, _)) => place.to_owned(),
                    None => "the directory itself".to_owned(),
                });
                let places: BTreeSet<_> = places.collect();
                return Ok(Lay::Asks(Asks {
                    release,
                    lacks,
                    files: steps.len(),
                    places: places.into_iter().collect(),
                    ..Asks::default()
                }));
            }
        }
    }
    let checks = top.checks(&join.campaign, &join.kit);
    // The campaign's own word comes ahead of every test, and once more behind the test that can take its time.
    let word = (number / STEP, matches!(own, Own::Back));
    let paths: Vec<_> = steps.iter().map(|step| &*step.path).collect();
    // A name that no file has, neither here nor in the release, counts as changed: nobody knows what it stands for.
    let known: BTreeSet<_> = held.files.keys().chain(new.keys()).collect();
    let changes = |name: &str| {
        paths.iter().any(|path| words::means(name, path))
            || !known.iter().any(|path| words::means(name, path))
    };
    let said = || match steps.is_empty() {
        true => None,
        false => words::keeps(top, join, word, &paths, &changes),
    };
    if let Some(why) = said() {
        return Ok(Lay::Waits(why));
    }
    // The lock that the release's own test names. It is held up to the end of this lay, a way back included.
    let mut hold = None;
    let mut ready = || -> Res<Option<String>> {
        if steps.is_empty() {
            return Ok(None);
        }
        // An earlier `ship` let such a release through. A way back leads to what stood here, so none is refused for it.
        if let Some(why) = channel::lacks_its_test(tree).filter(|_| !matches!(own, Own::Back)) {
            return Ok(Some(why));
        }
        let brought = tree.join(OWN_READY);
        let brought = files::seen(&brought)?.map(|_| brought);
        let joined = join.ready.as_ref().map(|_| checks.join("ready"));
        let tests: Vec<_> = brought.iter().cloned().chain(joined).collect();
        if tests.is_empty() {
            return Ok(None);
        }
        let changed = top.scratch().join("changes");
        files::write(&changed, (paths.join("\n") + "\n").as_bytes(), 0o600)?;
        let (program, rest) = (top.program(), words::rested(top, join, number / STEP));
        let own = top.at("");
        let mut more = vec![
            ("KIT_STORE", &*program),
            ("KIT_STORE_TOP", &*own),
            ("CHANGES", &*changed),
            ("CAMPAIGN", Path::new(&join.campaign)),
            ("KIT_STORE_KIT", Path::new(&join.kit)),
        ];
        more.extend(rest.as_deref().map(|file| ("REST", file)));
        let to = (tree, number, "");
        let most = (&*top.scratch(), READY, LINES);
        for test in &tests {
            let ask = || ask_with(test, dir, to, diff, most, &more);
            let named = |said: &str| {
                let lock = said.lines().last()?.strip_prefix(HOLD)?;
                (Some(test) == brought.as_ref()).then(|| dir.join(lock))
            };
            let mut said = match ask()? {
                Err(why) => return Ok(Some(why)),
                Ok(said) => said,
            };
            if let Some(lock) = named(&said).filter(|_| hold.is_none()) {
                let file = match held_alone(&lock)? {
                    Err(why) => return Ok(Some(why)),
                    Ok(file) => file,
                };
                // A rename puts another file in the place of the one that is held. The name of the lock can lead to that file by a link or by `..`.
                let one = |kind: &fs::Metadata| (kind.dev(), kind.ino());
                let held = one(&file.metadata().at(lock.display())?);
                for step in &steps {
                    if files::seen(&dir.join(&step.path))?.is_some_and(|kind| one(&kind) == held) {
                        return Ok(Some(format!(
                            "the release's own test names the lock {}, and this release changes that file",
                            lock.display()
                        )));
                    }
                }
                hold = Some((lock, file));
                // What the test saw can have changed ahead of the lock.
                said = match ask()? {
                    Err(why) => return Ok(Some(why)),
                    Ok(said) => said,
                };
            }
            if let (Some(lock), Some((held, _))) = (named(&said), &hold) {
                if lock != *held {
                    let (lock, held) = (lock.display(), held.display());
                    return Ok(Some(format!(
                        "the release's own test names the lock {lock} now, and {held} ahead of it"
                    )));
                }
            }
        }
        Ok(said())
    };
    if let Some(why) = ready()? {
        return Ok(Lay::Waits(why));
    }
    if matches!(own, Own::No | Own::Made) && !steps.is_empty() {
        let old = steps.iter().filter_map(|step| {
            let from = step.from.as_ref().filter(|from| from.0.len() == 64)?;
            Some((from.0[..search::SIGNS].to_owned(), step.path.clone()))
        });
        // A program with the sum of an empty file asks whether something is empty, and means no file of the kit.
        let old = old.filter(|(sum, _)| sum != search::EMPTY);
        let real = dir.canonicalize().at(dir.display())?;
        let kit: BTreeSet<_> = known.iter().map(|path| real.join(path)).collect();
        let (why, looked) = holders(top, join, number / STEP, old.collect(), &kit)?;
        // The look can take its time, and the moment that `ready` found can be over.
        let why = match why.is_none() && looked {
            true => ready()?.or_else(said),
            false => why,
        };
        if let Some(why) = why {
            return Ok(Lay::Waits(why));
        }
    }
    files::remove(&places.back)?;
    for step in steps.iter().filter(|s| s.from.is_some()) {
        let to = places.back.join(&step.path);
        files::directory(to.parent().unwrap_or(&places.back))?;
        let spot = Spot::of(dir, &step.path, false).at(&step.path)?;
        let bytes = match spot.bytes(step.known()) {
            // The campaign closed the file since the first look. The next one names it.
            Err(error) if error.kind() == ErrorKind::PermissionDenied => {
                return Ok(Lay::Waits(format!("{} changed during the lay", step.path)));
            }
            bytes => bytes.at(&step.path)?,
        };
        files::write(&to, &bytes, 0o600)?;
        let keeps = !held.was.contains_key(&step.path) || held.own.contains_key(&step.path);
        if let (true, Some(from)) = (keeps && !held.made.contains(&step.path), &step.from) {
            files::directory(&places.was)?;
            let copy = places.was_of(&step.path, &from.0)?;
            // The copy carries the permissions of the file, and the store has to read it again.
            files::write(&copy, &bytes, step.mode.unwrap_or(0o600) | 0o400)?;
        }
    }
    let mut journal = Journal {
        digest: digest.to_owned(),
        generation: Some(generation),
        staging: true,
        steps: steps.clone(),
    };
    files::save(&places.journal, &journal)?;
    let mut ahead = None;
    let laid = (|| -> Res<Option<String>> {
        for step in &steps {
            if let Some(Entry(_, program)) = &step.to {
                let path = &step.path;
                let from = restored.get(path).cloned();
                let from = from.unwrap_or_else(|| tree.join(path));
                let mode = former_modes.get(path).copied();
                let mode = mode.or(step.mode.map(|mode| mode & 0o777));
                let spot = match Spot::of(dir, path, true) {
                    Err(_) if !open.holds(path) => return Ok(Some(left_out(1))),
                    spot => spot.at(path)?,
                };
                stage(&from, &spot, &staged(path, digest), *program, mode).at(path)?;
            }
        }
        // A way back takes a missing copy for a file that was laid, so each name stands on the disk ahead of this word.
        settle(dir, &steps)?;
        journal.staging = false;
        files::save(&places.journal, &journal)?;
        // Every copy stands beside its place now, so the change itself is one run of renames. The
        // programs come last.
        let mut order: Vec<_> = steps.iter().collect();
        order.sort_by_key(|s| s.to.as_ref().is_some_and(|e| e.1));
        for step in order {
            let path = &step.path;
            let spot = Spot::of(dir, path, false).at(path)?;
            let as_seen = match &step.from {
                None if step.vacant => vacant(&spot.held, spot.name).is_ok(),
                None => spot.kind(spot.name) == Err(Errno::NOENT),
                from => spot.seen(step.known()) == *from,
            };
            // What has arrived since the first look is the campaign's, and the lay goes back. It says nothing on
            // the release, so the next pass tries again.
            if !as_seen {
                return Ok(Some(match open.holds(path) {
                    true => format!("{path} changed during the lay"),
                    false => left_out(1),
                }));
            }
            if step.vacant {
                spot.rename(spot.name, &aside(path, digest)).at(path)?;
            }
            match step.to {
                Some(_) => spot.rename(&staged(path, digest), spot.name).at(path)?,
                None => spot.remove(spot.name).at(path)?,
            }
        }
        // The record may say that the release stands only once its names are on disk.
        settle(dir, &steps)?;
        if join.after.is_some() && !steps.is_empty() {
            // The store may read what it has just laid, and else the files of the join's list alone.
            let wrote: BTreeSet<_> = steps.iter().map(|step| &step.path).collect();
            let paths = new.keys().chain(kept.keys());
            let paths = paths.filter(|path| wrote.contains(path) || open.holds(path));
            let look = |path: &String| theirs(CWD, &dir.join(path), taken.contains(path));
            let looks = paths.map(|path| (path.clone(), look(path)));
            ahead = Some(looks.collect::<BTreeMap<_, _>>());
            let after = checks.join("after");
            if let Err(why) = ask(&after, dir, (tree, number, ""), diff, &top.scratch(), AFTER)? {
                return Err(format!(
                    "the campaign's test behind the lay ended with {why}"
                ));
            }
        }
        // A job can go on in a directory that gave way. The file it wrote there takes the lay back.
        for step in steps.iter().filter(|step| step.vacant) {
            let path = &step.path;
            let left =
                Spot::of(dir, path, false).and_then(|spot| vacant(&spot.held, aside(path, digest)));
            if left.is_err() {
                return Ok(Some(format!("a file has arrived in {path}")));
            }
        }
        Ok(None)
    })();
    if !matches!(laid, Ok(None)) {
        // A go is for one lay. One that the campaign's own change stopped has not been laid. The way back can fail, so this
        // word stands ahead of it.
        let failed = laid.as_ref().err().filter(|why| !files::of_disk(why));
        if let (Some(why), Some(went)) = (failed, went) {
            held.went.extend([went]);
            held.failed = Some((generation, rfc3339(SystemTime::now()), why.clone()));
            files::save(&places.record, &held)?;
        }
        undo(dir, &places)?;
        return laid.map(|why| Lay::Waits(why.unwrap_or_default()));
    }
    // A change that this release leaves as it was goes on resting.
    let changed_at = if kept == held.changed {
        held.changed_at
    } else {
        rfc3339(SystemTime::now())
    };
    let edited: BTreeSet<_> = held.own.keys().cloned().collect();
    let (kit, mut own) = (kit(tree)?, BTreeMap::new());
    if !generation.is_multiple_of(STEP) {
        own = held.own;
        // Between two releases the other changes are the release's and not the campaign's.
        if held.generation / STEP == generation / STEP {
            let kits = held.kit.as_ref().map(|was| (was, &kit));
            for (was, now) in kits.into_iter().chain([(&held.files, &new)]) {
                for path in was.keys().chain(now.keys()) {
                    let before = was.get(path);
                    if before != now.get(path) {
                        own.entry(path.clone()).or_insert(before.cloned());
                    }
                }
            }
        }
        own.retain(|path, before| before.as_ref() != new.get(path).or(kit.get(path)));
    }
    // This build notes each revision ahead of its entry, so an earlier one entered this.
    let earlier = noted.is_none() && !generation.is_multiple_of(STEP);
    if let Some((_, noted)) = noted {
        own = noted;
    }
    let beyond = kept.iter().filter(|(_, now)| now.is_some());
    let beyond = beyond.map(|(path, _)| path);
    let beyond: BTreeSet<_> = beyond.filter(|path| !new.contains_key(*path)).collect();
    let unlisted = |path: &&String| join.listed.as_ref().is_some_and(|l| !l.contains(*path));
    // The campaign can bring back a file of an earlier release that this one lacks. A lay that changes the record alone
    // brings none.
    let before = held.brought.iter();
    let before = before.filter(|path| new.contains_key(*path) || beyond.contains(path));
    let laid = steps.iter().filter(|step| step.to.is_some());
    let brought = before.chain(laid.map(|step| &step.path)).filter(unlisted);
    let gone = held.was.clone();
    let (mut made, mut was) = (held.made, held.was);
    for step in &steps {
        match &step.from {
            None => made.extend([step.path.clone()]),
            Some(_) if made.contains(&step.path) => {}
            Some(from) if !was.contains_key(&step.path) || edited.contains(&step.path) => {
                was.insert(step.path.clone(), from.clone());
            }
            Some(_) => {}
        }
    }
    made.retain(|path| new.contains_key(path));
    // A release that has the campaign's own text leaves the file as it stood.
    let stepped: BTreeSet<_> = steps.iter().map(|step| &step.path).collect();
    let taken_in =
        |path: &String| edited.contains(path) && !own.contains_key(path) && !stepped.contains(path);
    was.retain(|path, _| (new.contains_key(path) && !taken_in(path)) || beyond.contains(path));
    let gone = gone
        .into_iter()
        .filter(|(path, last)| was.get(path).is_none_or(|was| was.0 != last.0));
    let gone: Vec<_> = gone.collect();
    let mut used = held.went;
    used.extend(went);
    let brought = brought.cloned().collect();
    new.retain(|path, _| !still_out.contains_key(path));
    let mut record = Record {
        moved: held.moved.map(|moved| Moved {
            new: false,
            ..moved
        }),
        left_out: still_out,
        made,
        was,
        let_go,
        forgotten: held.forgotten,
        brought,
        beyond: beyond.into_iter().cloned().collect(),
        generation,
        digest: digest.to_owned(),
        files: new,
        closed: taken,
        kit: (!earlier).then_some(kit),
        changed: kept,
        changed_at,
        refusal: None,
        own,
        next: None,
        used: None,
        went: used,
        failed: None,
        built: BTreeSet::new(),
        built_at: String::new(),
    };
    if let Some(ahead) = ahead {
        let now = self::changes(dir, &record, &Open::of(join, &record));
        let made = now.iter().filter(|(path, now)| {
            ahead.get(*path) != Some(*now) && !now.as_ref().is_some_and(Entry::closed)
        });
        let made: BTreeMap<_, _> = made
            .map(|(path, now)| (path.clone(), now.clone()))
            .collect();
        if !made.is_empty() {
            record.changed_at = rfc3339(SystemTime::now());
            if join.revise_after_minutes.is_some() {
                record.built = made.keys().cloned().collect();
                record.built_at.clone_from(&record.changed_at);
            }
            record.changed = now;
        }
    }
    files::save(&places.record, &record)?;
    for (path, last) in gone {
        files::remove(&places.was_of(&path, &last.0)?)?;
        files::remove(&places.was_before_0_3_10(&path)?)?;
    }
    for (path, was) in &record.was {
        places.link_for_0_3_9(path, was)?;
    }
    finish(dir, &places, &journal)?;
    Ok(Lay::Done)
}

/// Why RELEASE waits for a program of the campaign that holds one of SUMS, and whether this call looked for it. A campaign that has named
/// such files itself, and a release that it lets by, need no look.
fn holders(
    top: &Top,
    join: &Join,
    release: u64,
    sums: BTreeMap<String, String>,
    kit: &BTreeSet<PathBuf>,
) -> Res<(Option<String>, bool)> {
    let search = match &join.search {
        Some(search) if !words::pinned(top, join) && !sums.is_empty() => search,
        _ => return Ok((None, false)),
    };
    if words::rested(top, join, release).is_some() {
        return Ok((None, false));
    }
    let file = top.checks(&join.campaign, &join.kit).join("searched");
    let last = files::optional::<search::Found>(&file).unwrap_or_default();
    let same = |last: &search::Found| last.sums == sums && last.search.as_ref() == Some(search);
    let last = last.filter(|last| same(last) && !older(&last.at, search::STANDS));
    let looked = last.is_none();
    let found = last.unwrap_or_else(|| search::look(search, sums, kit, rfc3339(SystemTime::now())));
    if looked {
        files::save(&file, &found)?;
    }
    Ok((found.why(&join.kit, release), looked))
}

/// Asks the join's program `ends` what a lay of TREE would end now, for a release that waits, and keeps its answer beside the reason of the
/// wait. It holds up no lay: where it fails, the answer says so.
pub fn ends(top: &Top, join: &Join, generation: u64, tree: &Path) -> Res<()> {
    let (Some(dir), Some(_)) = (&join.tree, &join.ends) else {
        return Ok(());
    };
    let places = places(top, join);
    let Some(mut held) = files::optional::<Record>(&places.record)? else {
        return Ok(());
    };
    let waits = |refusal: &&mut Refusal| refusal.generation == generation && refusal.waits;
    let Some(refusal) = held.refusal.as_mut().filter(waits) else {
        return Ok(());
    };
    let last = refusal.ends.as_ref();
    if last.is_some_and(|(at, _)| *at >= join.since && !older(at, ENDS_EVERY)) {
        return Ok(());
    }
    let program = top.checks(&join.campaign, &join.kit).join("ends");
    let to = (tree, told(top, &key_of(join), generation), "");
    let (store, most) = (top.program(), (&*top.scratch(), READY, ENDS));
    let own = top.at("");
    let more = [("KIT_STORE", &*store), ("KIT_STORE_TOP", &*own)];
    let said = ask_with(&program, dir, to, None, most, &more);
    let said = said.and_then(|said| said).unwrap_or_else(|why| {
        format!(
            "what the lay would end is not known: {}",
            why.replace('\n', " | ")
        )
    });
    let mut left = 2000;
    let lines = said.lines().filter(|line| !line.trim().is_empty());
    let lines = lines.map(|line| line.chars().take(300).collect::<String>());
    let lines = lines.take_while(|line| {
        left -= line.len() as i64;
        left > 0
    });
    refusal.ends = Some((rfc3339(SystemTime::now()), lines.collect()));
    files::save(&places.record, &held)
}

/// The permissions that a file gets back with its former bytes: those that it HAD, unless the campaign has changed who may
/// read or write it since. A lay changes the bits of a program alone.
fn first_mode(had: Option<u32>, now: Option<u32>) -> Option<u32> {
    // The copy always has the read permission of its owner.
    let others = |mode: u32| (mode | 0o400) & 0o666;
    had.filter(|had| now.is_some_and(|now| others(now) == others(*had)))
}

fn other(had: Option<u32>, now: Option<u32>) -> bool {
    had.is_some_and(|had| now.is_some_and(|now| now & 0o7777 != had))
}

/// Notes what of TREE, a joined tree or one that a stop brings back, is the campaign's own beside RELEASE. Its
/// lay takes that over, so a later release is held to what this one brought. The note of the tree IN_USE stays.
pub fn note(
    top: &Top,
    join: &Join,
    in_use: Option<&str>,
    release: &Tree,
    tree: &Path,
    digest: &str,
) -> Res<()> {
    let places = places(top, join);
    let Some(mut held) = files::optional::<Record>(&places.record)? else {
        return Ok(());
    };
    let last = held.next.take();
    if last
        .as_ref()
        .is_some_and(|(next, _)| Some(next.as_str()) == in_use)
    {
        held.used = last;
    }
    held.next = Some((digest.to_owned(), beside(release, &whole(tree)?)));
    files::save(&places.record, &held)
}

/// Each file that NOW has otherwise than the release WAS, as the release had it.
fn beside(was: &Tree, now: &Tree) -> BTreeMap<String, Option<Entry>> {
    let paths: BTreeSet<_> = was.keys().chain(now.keys()).collect();
    (paths.into_iter())
        .filter(|path| was.get(*path) != now.get(*path))
        .map(|path| (path.clone(), was.get(path).cloned()))
        .collect()
}

/// The release under the campaign's tree, by what the campaign changed in it.
fn origin(mut tree: Tree, own: BTreeMap<String, Option<Entry>>) -> Tree {
    for (path, before) in own {
        match before {
            Some(entry) => tree.insert(path, entry),
            None => tree.remove(&path),
        };
    }
    tree
}

/// Notes what of TREE, a revision that the campaign made of the tree BASE, is its own. The number of the revision does
/// not say what it was made of: a newer release can have been refused in between.
pub fn revised(top: &Top, join: &Join, base: &PinnedRelease, tree: &Path, digest: &str) -> Res<()> {
    let held = record(top, join)?.unwrap_or_default();
    let of_base = |note: &(String, _)| note.0 == base.digest;
    let mut from = whole(&base.tree)?;
    let own = if let Some((_, own)) = held.next.filter(of_base) {
        own
    } else if held.digest == base.digest {
        held.own
    } else if let Some((_, own)) = held.used.filter(of_base) {
        own
    } else if base.generation.is_multiple_of(STEP) {
        BTreeMap::new()
    } else {
        // An earlier build lost the note of this revision. All that it has beside the files that are laid counts as the
        // campaign's own, so a later release that changes one of them waits.
        from = held.files;
        from.extend(held.kit.map_or_else(|| kit(&base.tree), Ok)?);
        held.own
    };
    note(
        top,
        join,
        Some(&base.digest),
        &origin(from, own),
        tree,
        digest,
    )
}

/// Completes the record of a revision TREE that an earlier build laid, by the RELEASE that its number names. Where the
/// two were joined, what differs is the campaign's own. Where the revision was made of another release, nobody knows
/// whose each difference is, so a later release that has one of them waits for its publisher.
pub fn complete(top: &Top, join: &Join, release: &Path, joined: bool, tree: &Path) -> Res<()> {
    let places = places(top, join);
    let Some(mut held) = files::optional::<Record>(&places.record)? else {
        return Ok(());
    };
    let mut apart = beside(&whole(release)?, &whole(tree)?);
    let laid = apart.iter().filter(|(path, _)| !path.starts_with(META));
    if !joined && !laid.eq(&held.own) {
        for before in apart.values_mut() {
            *before = Some(Entry("unknown".into(), false));
        }
    }
    held.own = apart;
    held.kit = Some(kit(tree)?);
    files::save(&places.record, &held)
}

/// Joins into TREE, a release, the changes of the campaign's own revision that stands at NOW and that
/// the release does not state that it holds. BEFORE are the trees of the earlier revisions that it
/// does. Path by path, a file that the campaign changed and the release left as it was stays the
/// campaign's. The answer is whether TREE changed, or the files that both changed.
///
/// PASSED is for a way back to TREE: the trees that each trial between TREE and NOW began and ended with, the last one first. BEFORE is
/// what the trial of NOW began with, and that one holds the campaign's changes of those trials already.
pub fn carry(
    top: &Top,
    join: &Join,
    tree: &Path,
    now: &Path,
    before: &[PathBuf],
    passed: Option<&[(PathBuf, PathBuf)]>,
) -> Res<Result<bool, Vec<String>>> {
    let (new, mut own) = (whole(tree)?, whole(now)?);
    let mut held = record(top, join)?.unwrap_or_default();
    let open = Open::of(join, &held);
    let shut = |path: &str| join.tree.as_ref().is_some_and(|dir| open.shuts(dir, path));
    let differ = |base: &BTreeMap<String, Entry>| {
        let paths: BTreeSet<_> = base.keys().chain(new.keys()).collect();
        paths
            .into_iter()
            .filter(|path| base.get(*path) != new.get(*path))
            .count()
    };
    let mut bases = before
        .iter()
        .map(|root| whole(root))
        .collect::<Res<Vec<_>>>()?;
    // The release was made from the one that it is nearest to.
    bases.sort_by_key(differ);
    let mut base = match bases.into_iter().next() {
        Some(base) => base,
        // It names none, so it was made from the release that the revision is of.
        None => origin(own.clone(), held.own.clone()),
    };
    // Each file counts as the campaign left it last, and is held against what stood there ahead of its first change. A change that a later release
    // of these wrote over goes along where TREE has the text that it was made in, and holds nothing up where it has another one.
    let (mut lasts, mut goes, mut out) = (BTreeMap::new(), BTreeSet::new(), BTreeSet::new());
    let (first, mut next) = (base.clone(), base.clone());
    for (began, left) in passed.into_iter().flatten() {
        let (was, had) = (whole(began)?, whole(left)?);
        let mut changed = beside(&was, &had);
        // Where the change in hand was made from the text that TREE has, no earlier one counts.
        changed.retain(|path, _| base.get(path) != new.get(path) && !join.renewed.contains(path));
        for (path, was) in &changed {
            // The last trial that changed the file alone has its text, and only where a release took that in and nobody changed it since.
            let (now, then) = (own.get(path), next.get(path));
            let stands = now != first.get(path) || now == was.as_ref();
            // A release that has the text from ahead of the change is laid once the campaign took its change out. What a later one has is no text of
            // the campaign.
            if !stands && then == was.as_ref() && !lasts.contains_key(path) {
                out.insert(path.clone());
            }
            let last = (!stands).then(|| (had.get(path).cloned(), left));
            lasts.entry(path.clone()).or_insert(last);
        }
        changed.retain(|path, was| {
            let fits = base.get(path) == next.get(path) || new.get(path) == was.as_ref();
            fits && !out.contains(path)
        });
        next = was;
        goes.extend(changed.keys().cloned());
        base = origin(base, changed);
    }
    let lasts = lasts.into_iter().filter(|(path, _)| goes.contains(path));
    let lasts: BTreeMap<_, _> = lasts
        .filter_map(|(path, last)| Some((path, last?)))
        .collect();
    own = origin(
        own,
        lasts
            .iter()
            .map(|(path, (text, _))| (path.clone(), text.clone()))
            .collect(),
    );
    if passed.is_some() {
        // No trial here tells when the campaign changed these, so the text of the release that the directory holds counts.
        let mut untold = held.own.clone();
        untold.retain(|path, _| own.get(path) == base.get(path) && !join.renewed.contains(path));
        base = origin(base, untold);
    }
    // The campaign set the file to the text of TREE by its own hand, so the lay of this way back leaves it as it stands.
    let by_hand = |path: &String| {
        let (now, to) = (held.changed.get(path), new.get(path));
        let absent = || (join.tree.as_ref()).is_some_and(|dir| !files::stands(&dir.join(path)));
        passed.is_some() && now.is_some_and(|now| now.as_ref() == to && (to.is_some() || absent()))
    };
    let paths: BTreeSet<_> = own.keys().chain(base.keys()).collect();
    let (mut mine, mut both, mut given) = (Vec::new(), Vec::new(), BTreeMap::new());
    for path in paths {
        let (now, was, to) = (own.get(path), base.get(path), new.get(path));
        if now == was || now == to || shut(path) {
            continue;
        }
        // The lay lets go what stood in the campaign ahead of the kit, with the campaign's change in it.
        let laid = join.tree.is_some() && held.files.contains_key(path);
        if laid && to.is_none() && was.is_some() && !held.made.contains(path) {
            continue;
        }
        if by_hand(path) {
            given.insert(path.clone(), was.cloned());
        } else if to == was {
            mine.push((path, now));
        } else if !join.renewed.contains(path) {
            both.push(path.clone());
        }
    }
    let mut joined: BTreeSet<_> = new.keys().map(String::as_str).collect();
    for (path, entry) in &mine {
        match entry {
            None => joined.remove(path.as_str()),
            Some(_) => joined.insert(path),
        };
    }
    // One of the two has a file where the other has files below that name.
    let above = joined
        .iter()
        .flat_map(|path| Path::new(path).ancestors().skip(1));
    let files = above
        .filter_map(Path::to_str)
        .filter(|name| joined.contains(name));
    both.extend(files.map(str::to_owned));
    both.sort();
    both.dedup();
    if !both.is_empty() {
        return Ok(Err(both));
    }
    if !given.is_empty() {
        // The lay can come hours later. Where the campaign has taken its change up again by then, the lay knows it by this.
        given.append(&mut held.own);
        held.own = given;
        files::save(&places(top, join).record, &held)?;
    }
    if mine.is_empty() {
        return Ok(Ok(false));
    }
    // What the campaign removed goes first, and a file can then take the place of the directory it was in.
    mine.sort_by_key(|(_, entry)| entry.is_some());
    for (path, entry) in mine {
        let to = tree.join(path);
        match entry {
            None => files::remove(&to)?,
            Some(Entry(_, program)) => {
                if to.is_dir() {
                    clear(CWD, &to).at(path)?;
                }
                files::directory(to.parent().unwrap_or(tree))?;
                let from = lasts.get(path).map_or(now, |(_, left)| left);
                let bytes = fs::read(from.join(path)).at(path)?;
                files::write(&to, &bytes, if *program { 0o755 } else { 0o644 })?;
            }
        }
    }
    if join.renew.is_some() {
        let renew = top.checks(&join.campaign, &join.kit).join("renew");
        if let Err(why) = ask(&renew, tree, (now, 0, ""), None, &top.scratch(), AFTER)? {
            return Err(format!("the campaign's `renew` ended with {why}"));
        }
    }
    Ok(Ok(true))
}

/// The campaign's own count of the jobs that ended well since SINCE on the release in use, in the words of its
/// program `used`, or how that program ended.
pub fn used(
    top: &Top,
    join: &Join,
    tree: &Path,
    generation: u64,
    since: &str,
) -> Res<Result<String, String>> {
    let used = top.checks(&join.campaign, &join.kit).join("used");
    let scratch = top.scratch();
    let dir = join.tree.as_deref().unwrap_or(&scratch);
    let number = told(top, &key_of(join), generation);
    ask(&used, dir, (tree, number, since), None, &scratch, READY)
}

pub enum Shown {
    Text,
    Name,
    Count,
}

/// `held` indicates whether the campaign's release contains `path`.
pub fn shown(open: &Open, dir: &Path, path: &str, held: bool) -> Shown {
    if open.shuts(dir, path) {
        return Shown::Count;
    }
    let open = match dir.join(path).symlink_metadata() {
        Err(error) => matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory),
        Ok(seen) => held && !(seen.is_file() && closed(seen.permissions().mode())),
    };
    match (open, held) {
        (true, _) => Shown::Text,
        (_, true) => Shown::Name,
        _ => Shown::Count,
    }
}

pub fn unlaid(tree: &Path) -> Res<Vec<String>> {
    let mut names: Vec<_> = kit(tree)?.into_keys().collect();
    names.retain(|name| ![AS_STANDS, OWN_READY].contains(&name.as_str()));
    Ok(names)
}

pub fn hand(from: &Path, place: &Path, name: &str) -> Res<()> {
    let (above, last) = (place.parent(), place.file_name());
    let (Some(above), Some(last)) = (above, last.and_then(|last| last.to_str())) else {
        return Err(format!("{}: unexpected path", place.display()));
    };
    let path = format!("{last}/{name}");
    let new = staged(name, "diff");
    let spot = Spot::of(above, &path, true).at(place.display())?;
    let _ = spot.remove(&new);
    stage(from, &spot, &new, false, None).at(place.display())?;
    spot.rename(&new, name).at(place.display())
}

pub fn waive(top: &Top, join: &Join) -> Res<()> {
    let places = places(top, join);
    let Some(mut held) = files::optional::<Record>(&places.record)? else {
        return Ok(());
    };
    held.refusal = None;
    files::save(&places.record, &held)
}

/// Notes a lay that did not happen, with its first time and its count.
pub fn refuse(top: &Top, join: &Join, generation: u64, lay: &Lay, diff: Option<&str>) -> Res<()> {
    let asked;
    let (why, waits, both) = match lay {
        Lay::Done => return Ok(()),
        Lay::Asks(asks) => {
            asked = format!("release {} waits for the campaign's go", asks.release);
            (&asked, true, false)
        }
        Lay::Waits(why) => (why, true, false),
        Lay::Both(why) => (why, false, true),
        Lay::Fails(why) => (why, false, false),
    };
    let places = places(top, join);
    let mut held: Record = files::optional(&places.record)?.unwrap_or_default();
    let now = rfc3339(SystemTime::now());
    let earlier = held.refusal.take().filter(|r| r.generation == generation);
    let before = earlier.as_ref().and_then(|refusal| refusal.asks.clone());
    let ends = earlier.as_ref().filter(|_| waits);
    let ends = ends.and_then(|refusal| refusal.ends.clone());
    // What failed under an earlier form of the join is no word on this one.
    let failed = held.failed.as_ref();
    let failed = failed.filter(|(of, at, _)| *of == generation && *at >= join.since);
    let failed = failed.map(|(_, _, why)| why.chars().take(2000).collect());
    let asks = match lay {
        Lay::Asks(asks) => {
            let before = before.unwrap_or_default();
            let since = Some(before.since).filter(|since| !since.is_empty());
            Some(Asks {
                since: since.unwrap_or_else(|| now.clone()),
                text: before.text.or(asks.text.clone()),
                failed,
                ..asks.clone()
            })
        }
        _ => before.map(|asks| Asks {
            given: true,
            ..asks
        }),
    };
    let given = |asks: &Option<Asks>| asks.as_ref().is_some_and(|asks| asks.given);
    let last = earlier.clone();
    let earlier = earlier.filter(|r| r.waits == waits && given(&r.asks) == given(&asks));
    // A new join is tried anew, and the first hour of the wait stays.
    let (since, attempts) = earlier.map_or((now.clone(), 0), |r| {
        let tried = if r.at >= join.since { r.attempts } else { 0 };
        (r.since, tried)
    });
    let key = key_of(join);
    let release = |generation| told(top, &key, generation) / STEP;
    let own =
        pass::leads_back(top, &key, generation) || release(held.generation) == release(generation);
    let job = last.as_ref().filter(|last| lapse::works(&last.why));
    let job = job.map(|last| last.busy.as_ref().unwrap_or(&last.since));
    let busy = (waits && lapse::works(why)).then(|| job.unwrap_or(&now).clone());
    let owes = Owes::of(lay, last.as_ref(), busy.as_deref(), own);
    held.refusal = Some(Refusal {
        generation,
        since,
        at: now,
        attempts: attempts.saturating_add(1),
        why: why.chars().take(REASON).collect(),
        waits,
        both,
        diff: diff.map(str::to_owned),
        asks,
        ends,
        owes,
        disk: !waits && !both && files::of_disk(why),
        busy,
    });
    files::save(&places.record, &held)
}

/// Takes PATHS out of what the directory holds. It writes the store's record alone, and from the next pass on the store
/// opens none of these files. A release that still has one of them is refused.
pub fn forget_paths(top: &Top, join: &Join, paths: BTreeSet<String>) -> Res<usize> {
    let places = places(top, join);
    if files::stands(&places.journal) {
        return Err("a lay did not end. Run `pass`, and then this again".into());
    }
    let held = files::optional::<Record>(&places.record)?;
    let mut held = held.ok_or("no release of this kit was laid here")?;
    let named = |path: &&String| {
        held.files.contains_key(*path)
            || held.beyond.contains(*path)
            || held.left_out.contains_key(*path)
            || held.forgotten.contains(*path)
    };
    let unknown = paths.iter().filter(|path| !named(path)).count();
    if unknown > 0 {
        return Err(format!(
            "{unknown} of these paths are no files of the release that the directory holds, so nothing was taken out"
        ));
    }
    held.changed.retain(|path, _| !paths.contains(path));
    held.left_out.retain(|path, _| !paths.contains(path));
    held.forgotten.extend(paths);
    files::save(&places.record, &held)?;
    drop_withheld(&places, &mut held)?;
    Ok(held.forgotten.len())
}

/// Deletes the store's own copy of the former text of each path that was taken out. The record names the copy until it is gone, so
/// the next look ends what a kill cut, and what `forget-paths` of an earlier build left.
fn drop_withheld(places: &Places, held: &mut Record) -> Res<()> {
    if !held.was.keys().any(|path| held.forgotten.contains(path)) {
        return Ok(());
    }
    for (path, was) in held
        .was
        .iter()
        .filter(|(path, _)| held.forgotten.contains(*path))
    {
        files::remove(&places.was_of(path, &was.0)?)?;
        files::remove(&places.was_before_0_3_10(path)?)?;
    }
    held.was.retain(|path, _| !held.forgotten.contains(path));
    files::save(&places.record, held)
}

pub fn note_went(top: &Top, join: &Join, went: go::Used) -> Res<()> {
    let places = places(top, join);
    let mut held: Record = files::optional(&places.record)?.unwrap_or_default();
    held.went = went;
    files::save(&places.record, &held)
}

/// Copies each file that the campaign has changed to TO, for the publisher's next release, and
/// returns the paths. A file that the campaign removed or closed to others is in the answer alone.
pub fn changed(
    top: &Top,
    join: &Join,
    to: &Path,
    left_out: bool,
    alone: Option<&BTreeSet<String>>,
) -> Res<Vec<String>> {
    let dir = join.tree.as_ref().ok_or("this kit lays no files")?;
    look(top, join)?;
    let mut held = record(top, join)?.unwrap_or_default();
    // The publisher joins a release with these too. No revision takes one, since it can be an earlier form of the kit's.
    let open = Open::of(join, &held);
    let more = held.left_out.keys();
    let more = more.filter(|path| left_out && open.holds(path));
    let more = more.filter_map(|path| {
        let now = theirs(CWD, &dir.join(path), false)?;
        Some((path.clone(), Some(now)))
    });
    let more: Vec<_> = more.collect();
    held.changed.extend(more);
    held.changed
        .retain(|path, _| alone.is_none_or(|alone| alone.contains(path)));
    for (path, now) in &held.changed {
        if let Some(Entry(_, program)) = now.as_ref().filter(|now| !now.closed()) {
            let target = to.join(path);
            fs::create_dir_all(target.parent().unwrap_or(to)).at(to.display())?;
            let spot = Spot::of(dir, path, false).at(path)?;
            let bytes = spot.bytes(held.closed.contains(path)).at(path)?;
            files::write(&target, &bytes, if *program { 0o755 } else { 0o644 })?;
        }
    }
    Ok(held.changed.into_keys().collect())
}

/// Whether the campaign has changed a file that the store may read, and each changed one has read the same for
/// AGE. A job that writes the same bytes anew changes nothing.
pub fn rested(top: &Top, join: &Join, age: Duration) -> Res<bool> {
    let held = record(top, join)?.unwrap_or_default();
    let since = parse_rfc3339(&held.changed_at).and_then(|at| at.elapsed().ok());
    let mut read = held.changed.values();
    let read = read.any(|now| !now.as_ref().is_some_and(Entry::closed));
    // A campaign that has ended takes its directory along, and that is no revision of the kit.
    let there = join.tree.as_ref().is_some_and(|dir| files::stands(dir));
    Ok(there && read && since.is_some_and(|since| since >= age))
}

/// Notes that a revision with the files that `after` made has ended its checks, or that none of them differs any more.
pub fn taken_in(top: &Top, join: &Join) -> Res<()> {
    let places = places(top, join);
    let Some(mut held) = files::optional::<Record>(&places.record)? else {
        return Ok(());
    };
    held.built.clear();
    held.built_at.clear();
    files::save(&places.record, &held)
}

/// What `after` made behind the last lay, by HELD, and no revision has yet. None where the join makes no revision by itself, or
/// where its directory is gone.
pub fn built<'a>(join: &Join, held: &'a Record) -> Option<&'a BTreeSet<String>> {
    let there = join.tree.as_ref().is_some_and(|dir| files::stands(dir));
    let waits = there && join.revise_after_minutes.is_some() && !held.built.is_empty();
    waits.then_some(&held.built)
}

/// The files of the release that the campaign has removed.
pub fn gone(top: &Top, join: &Join) -> Res<Vec<String>> {
    let held = record(top, join)?.unwrap_or_default();
    let gone = held.changed.into_iter().filter(|(_, now)| now.is_none());
    Ok(gone.map(|(path, _)| path).collect())
}

/// What a campaign keeps of the kit behind the end of its join, in words.
pub fn stays(top: &Top, join: &Join) -> Option<String> {
    let dir = join.tree.as_ref()?;
    let held = record(top, join).ok()??;
    (!held.files.is_empty()).then(|| {
        format!(
            "{}: the files of {} stay in {} at {}: {}",
            join.campaign,
            join.kit,
            dir.display(),
            named(told(top, &key_of(join), held.generation)),
            held.files.len()
        )
    })
}

/// Whether PATH in DIR, or a directory on the way to it, is closed to others. DIR itself does not count: the join gives it to the
/// store by its name, and where the login's files are its own alone each tree reads so.
fn withheld(dir: &Path, path: &str) -> bool {
    let parts = Path::new(path)
        .ancestors()
        .filter(|part| *part != Path::new(""));
    let mut modes = parts.filter_map(|part| dir.join(part).symlink_metadata().ok());
    modes.any(|seen| closed(seen.permissions().mode()))
}

/// Copies the former bytes of each file of the campaign that reads otherwise now below KEPT, and none of a file that the campaign
/// has off its list, had taken out, or closed. The answer says how many, and which of those had another text that is lost here.
pub fn hand_back(top: &Top, join: &Join, kept: &Path) -> Res<(usize, Vec<String>)> {
    let (places, Some(dir)) = (places(top, join), &join.tree) else {
        return Ok((0, Vec::new()));
    };
    undo(dir, &places)?;
    let held = files::optional::<Record>(&places.record)?.unwrap_or_default();
    let open = Open::of(join, &held);
    let changed = changes(dir, &held, &open);
    let (mut copied, mut lost) = (0, Vec::new());
    for (path, was) in &held.was {
        if !open.holds(path) || withheld(dir, path) {
            lost.extend((held.files.get(path) != Some(was)).then(|| path.clone()));
            continue;
        }
        let same = !changed.contains_key(path) && held.files.get(path) == Some(was);
        if let Some((copy, _)) = places.former(path, was)?.filter(|_| !same) {
            let name = Path::new(crate::host::FORMER).join(path);
            crate::host::archive(top, kept, &copy, &name)?;
            copied += 1;
        }
    }
    Ok((copied, lost))
}

/// Forgets the lay. The files stay as they are and are the campaign's own from then on. The answer names what a closed
/// directory kept back.
pub fn forget(top: &Top, join: &Join) -> Res<Vec<String>> {
    let places = places(top, join);
    if let Some(dir) = &join.tree {
        undo(dir, &places)?;
        sweep(top, join)?;
    }
    let left = left(&places)?;
    files::remove(&places.left)?;
    files::remove(&places.lists)?;
    files::remove(&places.was)?;
    files::remove(&places.record)?;
    Ok(left)
}

/// A list with more names than this is not reported.
pub const MARKED: usize = 4000;

/// Eight digits of the sum of PATH stand for it in a report, which every reader of the channel reads.
fn mark(path: &str) -> String {
    let sum = sha256(path.as_bytes()).map(|(_, sum)| sum);
    sum.unwrap_or_default().chars().take(8).collect()
}

/// The paths that the store may open, for the publisher: `all` for a join without a list, the marks in one text otherwise.
fn opens(join: &Join, held: &Record) -> serde_json::Value {
    let marks = |paths: &BTreeSet<&String>| paths.iter().map(|path| mark(path)).collect::<String>();
    let but = held.forgotten.iter().collect::<BTreeSet<_>>();
    let Some(listed) = &join.listed else {
        return match but.len() {
            0 => "all".into(),
            1..=MARKED => serde_json::json!({ "but": marks(&but) }),
            _ => serde_json::Value::Null,
        };
    };
    let open: BTreeSet<_> = listed
        .union(&held.brought)
        .filter(|path| !but.contains(path))
        .collect();
    match open.len() {
        ..=MARKED => serde_json::json!({ "only": marks(&open) }),
        _ => serde_json::Value::Null,
    }
}

/// Where a report is long, a line keeps this many bytes and a list this many names.
const LINE: usize = 4096;
const NAMES: usize = 100;

/// Cuts long lines and lists of REPORT, with the count of each list in `cut`. The host's own `status` has them whole.
fn shorten(report: &mut serde_json::Value) {
    for line in report["lines"].as_array_mut().into_iter().flatten() {
        if let Some(text) = line.as_str().filter(|text| text.len() > LINE) {
            let end = (0..=LINE).rev().find(|at| text.is_char_boundary(*at));
            *line = format!(
                "{} ... `status` at the host has the rest",
                &text[..end.unwrap_or(0)]
            )
            .into();
        }
    }
    for row in report["directories"].as_array_mut().into_iter().flatten() {
        for list in ["changed", "left_out", "former"] {
            let count = row[list].as_array().map_or(0, Vec::len);
            if count > NAMES {
                row["cut"][list] = count.into();
                row[list]
                    .as_array_mut()
                    .into_iter()
                    .for_each(|list| list.truncate(NAMES));
            }
        }
    }
}

/// How many names the list NAME of ROW had at the host.
pub fn count(row: &serde_json::Value, name: &str) -> usize {
    let cut = row["cut"][name].as_u64().map(|count| count as usize);
    cut.unwrap_or_else(|| row[name].as_array().map_or(0, Vec::len))
}

/// Shortens REPORT and leaves marks out of it where the whole would take more than LIMIT bytes.
pub fn bound(report: &mut serde_json::Value, limit: u64) -> Res<()> {
    let rows = report["directories"].as_array_mut().into_iter().flatten();
    let marks: Vec<_> = rows.map(|row| row["opens"].take()).collect();
    // The time of the report comes later, and each row has a few bytes of form.
    let form = 4096 + 256 * marks.len();
    let length = |report: &serde_json::Value| {
        let text = serde_json::to_vec_pretty(report).at("report")?;
        Ok::<_, String>(text.len() + form)
    };
    let mut taken = length(report)?;
    if taken > limit as usize {
        shorten(report);
        taken = length(report)?;
    }
    let sizes: Vec<_> = marks.iter().map(|marks| marks.to_string().len()).collect();
    let fits = |taken: usize| {
        let mut left = (limit as usize).saturating_sub(taken);
        let mut fits = 0;
        for size in &sizes {
            if let Some(rest) = left.checked_sub(*size) {
                (left, fits) = (rest, fits + 1);
            }
        }
        fits
    };
    // When the report fits, additional `marks` take priority over `kind`, `begun`, and `moved`.
    let mut bare = report.clone();
    let trials = bare["trials"].as_array_mut().into_iter().flatten();
    for trial in trials.filter_map(serde_json::Value::as_object_mut) {
        for name in ["kind", "begun", "moved", "until"] {
            trial.remove(name);
        }
    }
    let short = length(&bare)?;
    if taken > limit as usize || fits(short) > fits(taken) {
        (*report, taken) = (bare, short);
    }
    let mut left = (limit as usize).saturating_sub(taken);
    let rows = report["directories"].as_array_mut().into_iter().flatten();
    for (row, marks) in rows.zip(marks) {
        if let Some(rest) = left.checked_sub(marks.to_string().len()) {
            left = rest;
            row["opens"] = marks;
        }
    }
    Ok(())
}

/// Whether OPENS, as a report has it, holds PATH.
pub fn opens_to(opens: &serde_json::Value, path: &str) -> bool {
    let mark = mark(path);
    let holds = |marks: &serde_json::Value| {
        let marks = marks.as_str().unwrap_or_default().as_bytes();
        marks.chunks(8).any(|of| of == mark.as_bytes())
    };
    match (opens["only"].is_string(), opens["but"].is_string()) {
        (true, _) => holds(&opens["only"]),
        (_, true) => !holds(&opens["but"]),
        _ => opens == "all",
    }
}

/// A file of the kit of which processes still run a former form.
#[derive(Debug, Serialize)]
pub struct Former {
    path: String,
    processes: usize,
    /// The start of the first of them.
    since: String,
}

/// A file of the release as it lies in the campaign's directory.
struct Lies {
    file: File,
    place: (u64, u64),
    bytes: u64,
    sum: Option<Option<String>>,
}

impl Lies {
    /// None: the store may not open it, or it is gone.
    fn of(dir: &Path, path: &str, known: bool) -> Option<Lies> {
        let spot = Spot::of(dir, path, false).ok()?;
        let file = open_to_read(&spot.held, spot.name, known).ok()?;
        let meta = file.metadata().ok()?;
        Some(Lies {
            place: (meta.dev(), meta.ino()),
            bytes: meta.len(),
            sum: None,
            file,
        })
    }
}

/// The files of the release whose bytes differ from what a process of this login started from them. A unit that reads
/// active does not show which program it runs. A file can get a new place with the same bytes, so the bytes decide: by
/// their number, and by their sum where that is the same. The sum of every program at each pass could be gigabytes to read.
/// A program that cannot be compared gives no row. None: no release is laid, or the record does not read.
pub fn former(top: &Top, join: &Join) -> Option<Vec<Former>> {
    let dir = fs::canonicalize(join.tree.as_ref()?).ok()?;
    let held = record(top, join).ok()??;
    let open = Open::of(join, &held);
    let (mut sums, mut now) = (BTreeMap::new(), BTreeMap::new());
    let mut found = BTreeMap::<String, (usize, SystemTime)>::new();
    for (pid, file) in procs::nameless() {
        let path = file.strip_prefix(&dir).ok().and_then(Path::to_str);
        let Some(path) = path.filter(|path| held.files.contains_key(*path) && open.holds(path))
        else {
            continue;
        };
        let known = held.closed.contains(path);
        let program = format!("/proc/{pid}/exe");
        let (Some(live), Ok(meta)) = (procs::live(pid), fs::metadata(&program)) else {
            continue;
        };
        if closed(meta.mode()) && !known {
            continue;
        }
        let lies = now
            .entry(path.to_owned())
            .or_insert_with(|| Lies::of(&dir, path, known));
        let Some(lies) = lies else {
            continue;
        };
        let place = (meta.dev(), meta.ino());
        let differs = if place == lies.place {
            false
        } else if meta.len() != lies.bytes {
            true
        } else {
            let runs = sums
                .entry(place)
                .or_insert_with(|| sum_of(&File::open(&program).ok()?));
            let lie = lies.sum.get_or_insert_with(|| sum_of(&lies.file));
            runs.is_some() && lie.is_some() && runs != lie
        };
        // The number can be another process's by now, and an `exec` gives the same process another program.
        let still = procs::live(pid).is_some_and(|again| again.ticks == live.ticks)
            && procs::nameless_program(pid).as_ref() == Some(&file);
        if differs && still {
            let row = found.entry(path.to_owned()).or_insert((0, live.began));
            *row = (row.0 + 1, row.1.min(live.began));
        }
    }
    let rows = found.into_iter().map(|(path, (processes, since))| Former {
        path,
        processes,
        since: rfc3339(since - beyond_minute(since)),
    });
    Some(rows.collect())
}

fn sum_of(file: &File) -> Option<String> {
    sha256(file).ok().map(|(_, sum)| sum)
}

/// What AT has beyond its full minute. The begin of the boot by the clock moves by a second now and then, and a report goes
/// out anew for each changed line.
fn beyond_minute(at: SystemTime) -> Duration {
    let since = at
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    Duration::from_nanos((since.as_nanos() % 60_000_000_000) as u64)
}

/// The sentence on FORMER, or nothing where no process runs a former form.
pub fn former_said(former: &[Former]) -> Option<String> {
    let rows: Vec<_> = former
        .iter()
        .map(|row| format!("{} in {} since {}", row.path, row.processes, row.since))
        .collect();
    (!rows.is_empty()).then(|| {
        format!(
            "processes still run a former form of a file of the kit, and each one keeps it until it starts anew: {}",
            rows.join(", ")
        )
    })
}

/// What the directory holds, as data. `refusal` with `waits` true is a lay that waits for its moment.
pub fn row(top: &Top, join: &Join) -> Option<serde_json::Value> {
    join.tree.as_ref()?;
    let held = record(top, join).ok()?.unwrap_or_default();
    let changed: Vec<_> = held.changed.keys().collect();
    let release = told(top, &key_of(join), held.generation) / STEP;
    // Null says that the list does not read.
    let left = left(&places(top, join)).ok();
    let open = join.listed.as_ref().map(|list| list.len());
    let opens = opens(join, &held);
    Some(
        serde_json::json!({"campaign": join.campaign, "kit": join.kit,
        "generation": held.generation, "release": release, "digest": held.digest, "changed": changed,
        "refusal": held.refusal, "left": left, "open": open,
        "opens": opens, "let_go": held.let_go,
        "left_out": held.left_out.keys().collect::<Vec<_>>()}),
    )
}

/// One sentence on what the directory holds, or nothing where the kit lays no files.
pub fn sentence(top: &Top, join: &Join) -> Option<String> {
    let dir = join.tree.as_ref()?;
    let held = match record(top, join) {
        Ok(held) => held.unwrap_or_default(),
        Err(why) => return Some(format!("the record of its files does not read: {why}")),
    };
    let named = |generation| named(told(top, &key_of(join), generation));
    let mut said = match held.generation {
        0 => format!("{} holds the campaign's own files", dir.display()),
        generation => format!("{} holds {}", dir.display(), named(generation)),
    };
    if let Some(list) = &join.listed {
        said += &format!(", under a list of {} open files", list.len());
        let open = Open::of(join, &held);
        match held.files.keys().filter(|p| open.shuts(dir, p)).count() {
            0 => {}
            off => {
                said +=
                    &format!(". {off} of the release's files stand off the list and stay unopened")
            }
        }
    }
    if let Some(moved) = held.moved.as_ref().filter(|moved| moved.new) {
        said += &format!(
            ". The campaign went on to it from {}, and the store took it in at {} with {} files as the release has them. \
             The former one keeps all of its files",
            moved.from.display(),
            moved.at,
            held.files.len()
        );
        if !moved.former.is_empty() {
            said += &format!(
                " as they read now. What these were ahead of the kit is gone: {}",
                moved.former.join(", ")
            );
        }
    }
    if !held.left_out.is_empty() {
        let names: Vec<_> = held.left_out.keys().cloned().collect();
        said += &format!(
            ". Left out, as they read otherwise there: {}",
            names.join(", ")
        );
    }
    if !held.forgotten.is_empty() {
        said += &format!(
            ", without {} that `forget-paths` took out",
            held.forgotten.len()
        );
    }
    if !held.let_go.is_empty() {
        said += &format!(
            ". It has {} no more, which stood here ahead of the kit or came by an earlier build of the store, so they \
             stay: {}",
            held.let_go.len(),
            list(&held.let_go)
        );
    }
    let changed = held.changed.iter();
    let changed: Vec<_> = changed
        .map(|(path, now)| named_as(path, now.as_ref()))
        .collect();
    if !changed.is_empty() {
        said += &format!(
            ", with {} changed by the campaign: {}",
            changed.len(),
            list(&changed)
        );
    }
    let owes = held
        .refusal
        .as_ref()
        .and_then(|refusal| refusal.owes.clone());
    let lapsed = held.refusal.as_ref().and_then(Refusal::lapsed);
    if let (Some(at), Some(refusal)) = (lapsed, &held.refusal) {
        let why = refusal.why.replace('\n', " | ");
        let (nobody, end) = match refusal.asks_for_a_word() {
            true => ("no word of the campaign came", "Its own word"),
            false => ("nobody ended its wait", "The end of that wait"),
        };
        let opens = match (refusal.asks_for_go(), &join.go) {
            (Some(asks), Some(go)) => format!(
                "A line `{} release {}` in {} still opens it",
                join.kit,
                asks.release,
                go::written(go).display()
            ),
            _ => format!("{end} still opens it: {why}"),
        };
        said += &format!(
            ". {} {} lapsed at {at}, since {nobody} in three days. The campaign stays on what it \
             has, and the next release asks anew. {opens}",
            join.kit,
            named(told(top, &key_of(join), refusal.generation))
        );
    } else if let Some((asks, go)) = held
        .refusal
        .as_ref()
        .and_then(Refusal::asks_for_go)
        .zip(join.go.as_ref())
    {
        let since: String = asks.since.replace('T', " ").chars().take(16).collect();
        said += &format!(
            ". {} release {} waits for the campaign's go in {} since {since} UTC",
            join.kit,
            asks.release,
            go::written(go).display()
        );
        if let Some(lacks) = &asks.lacks {
            said += &format!(": {lacks}");
        }
        if let Some(end) = owes.as_ref().and_then(|owes| owes.lapses.as_ref()) {
            said += &format!(". It lapses at {end}");
        }
        if let Some(why) = &asks.failed {
            said += &format!(
                ". Its last lay here did not end well: {}",
                why.replace('\n', " | ")
            );
        }
        if let Some(file) = held.refusal.and_then(|refusal| refusal.diff) {
            said += &format!(". What it changes stands in {file}");
        }
    } else if let Some(refusal) = held.refusal {
        said += &format!(
            ". The files of {} {} since {}: {}",
            named(refusal.generation),
            if pass::never(&refusal.why) {
                "are refused by the campaign for good,"
            } else if refusal.waits {
                "wait for a moment that cuts nothing,"
            } else {
                "were not laid"
            },
            refusal.since,
            refusal.why.replace('\n', " | ")
        );
        let asked = pass::of_ready(&refusal.why).is_some() && !pass::never(&refusal.why);
        if refusal.waits && asked && pass::leads_back(top, &key_of(join), refusal.generation) {
            said += ". This way back comes ahead of each later release until `ready` lets it by or ends with `never REASON`";
        }
        if let Some(end) = owes.and_then(|owes| owes.lapses) {
            said += &match lapse::past(&end) {
                true => format!(". It lapses with the next look, since its time ended at {end}"),
                false => format!(". It lapses at {end}"),
            };
        }
        if let Some(file) = refusal.diff {
            said += &format!(". What it changes stands in {file}");
        }
        if let Some((at, ends)) = refusal.ends {
            let ends = match ends.is_empty() {
                true => "nothing".into(),
                false => ends.join("; "),
            };
            said += &format!(". A lay at {at} would have ended: {ends}");
        }
    }
    let searched = top.checks(&join.campaign, &join.kit).join("searched");
    let searched = files::optional::<search::Found>(&searched).unwrap_or_default();
    if searched.is_some_and(|found| found.cut && join.search.is_some()) {
        said += ". The last look for programs that hold an old sum did not reach each program of the campaign";
    }
    match left(&places(top, join)) {
        Ok(left) if left.is_empty() => {}
        Ok(left) => {
            let left = list(&left);
            said += &format!(". A closed directory keeps what a lay could not remove: {left}");
        }
        Err(why) => said += &format!(". What a lay left does not read: {why}"),
    }
    Some(said)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rejects a report that the publisher cannot read because many programs run on in a former form.
    #[test]
    fn a_long_list_of_former_programs_is_cut_and_keeps_its_count() {
        let row = |n| Former {
            path: format!("bin/{n}{}", "p".repeat(200)),
            processes: 1,
            since: "2026-12-28T00:00:00.000Z".into(),
        };
        let rows: Vec<_> = (0..2000).map(row).collect();
        let mut report = serde_json::json!({"lines": [former_said(&rows)], "trials": [], "directories": [{"opens": "all", "former": rows}]});
        bound(&mut report, 256 * 1024).unwrap();
        let bytes = serde_json::to_vec_pretty(&report).unwrap().len();
        assert!(bytes < 256 * 1024, "{bytes}");
        let row = &report["directories"][0];
        assert_eq!(row["former"].as_array().unwrap().len(), NAMES);
        assert_eq!(count(row, "former"), 2000);
    }

    #[test]
    fn a_report_past_its_bound_gives_up_the_kinds_and_keeps_the_sentences() {
        let begun = "2026-12-28T00:00:00.000Z";
        let trial = serde_json::json!({"why": "a reason", "kind": "time", "begun": begun, "moved": [3, begun]});
        let marks = serde_json::json!("m".repeat(20_000));
        let made = |opens: &serde_json::Value| serde_json::json!({"trials": vec![&trial; 100], "directories": [{"opens": opens}]});
        let bare = serde_json::to_vec_pretty(&made(&serde_json::Value::Null)).unwrap();
        let bare = bare.len() + 4096 + 256;
        let bounded = |limit: usize| {
            let mut report = made(&marks);
            bound(&mut report, limit as u64).unwrap();
            let trials = report["trials"].as_array().unwrap();
            assert!(trials.iter().all(|trial| trial["why"] == "a reason"));
            let kinds = trials.iter().filter(|trial| trial.get("kind").is_some());
            let moved = trials.iter().filter(|trial| trial.get("moved").is_some());
            let kinds = [kinds.count(), moved.count()];
            (kinds, report["directories"][0]["opens"] == marks)
        };
        let list = marks.to_string().len();
        assert_eq!(bounded(bare + list), ([100, 100], true));
        assert_eq!(bounded(bare + list - 1), ([0, 0], true));
        assert_eq!(bounded(bare), ([100, 100], false));
        assert_eq!(bounded(bare - 1), ([0, 0], false));
    }

    /// A `ship` from before the rule let such a release through, and the store of today ships none that a case could lay.
    #[test]
    fn a_kit_that_names_its_oldest_plugins_is_laid_by_its_test_alone() {
        let base =
            crate::durable::staging(&std::env::temp_dir().canonicalize().unwrap().join("lay-by"))
                .unwrap();
        let top = Top::new(&base.join("store")).unwrap();
        for place in [top.scratch(), top.at("joins")] {
            fs::create_dir_all(place).unwrap();
        }
        let (dir, tree) = (base.join("kit"), base.join("tree"));
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir_all(tree.join(".kit")).unwrap();
        fs::write(tree.join("LEAD.md"), "read this\n").unwrap();
        fs::write(tree.join("oldest-plugins.tsv"), "a\t1.0.0\n").unwrap();
        let join = serde_json::json!({"campaign": "whole", "kit": "camp", "contract": "v1", "checks": {}, "tree": dir});
        let join: Join = serde_json::from_value(join).unwrap();
        let channel = serde_json::json!({"key": "0".repeat(64), "source": base.join("channel")});
        fs::write(base.join("channel.json"), channel.to_string()).unwrap();
        let channel = channel::Channel::given(&base.join("channel.json")).unwrap();
        let laid = |own: Own| {
            let mut earlier = Earlier::of(&channel, &top, &join, 1);
            lay(
                &top,
                &join,
                (STEP, "d", &tree),
                own,
                None,
                &mut earlier,
                None,
            )
            .unwrap()
        };
        let waits = |lay: Lay| matches!(lay, Lay::Waits(why) if why.contains("no program .kit/ready asks for them"));
        let ready = tree.join(".kit/ready");
        assert!(waits(laid(Own::No)) && !dir.join("LEAD.md").exists());
        fs::write(&ready, "#!/bin/sh\n").unwrap();
        fs::set_permissions(&ready, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(waits(laid(Own::No)) && !dir.join("LEAD.md").exists());
        fs::set_permissions(&ready, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(matches!(laid(Own::No), Lay::Done) && dir.join("LEAD.md").exists());
        // A way back leads to what stood here.
        fs::remove_file(&ready).unwrap();
        fs::write(tree.join("LEAD.md"), "read that\n").unwrap();
        let back = (2 * STEP, "e", &*tree);
        let mut earlier = Earlier::of(&channel, &top, &join, 2);
        assert!(matches!(
            lay(&top, &join, back, Own::Back, None, &mut earlier, None).unwrap(),
            Lay::Done
        ));
        fs::remove_dir_all(base).unwrap();
    }
}
