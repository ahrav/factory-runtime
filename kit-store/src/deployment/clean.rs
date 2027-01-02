//! Removes the releases that nothing needs. A release stays while a record names it, while a
//! job that started from it runs, while any process of this account refers to its path, and for
//! a time behind the last of these. Where one record does not read, nothing goes.

use super::start::{free, lease};
use super::{attempts, optional, publications, selection, trusted, Desired, Release, Subscription};
use crate::durable::staging;
use rustix::fs::{renameat_with, RenameFlags, CWD};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, Permissions};
use std::io::{self, Error, ErrorKind};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, SystemTime};

const TRASH: &str = "trash";
/// The attempts of a subscription's checks that stay for a reader, each with a log of up to 16 MiB.
const ATTEMPTS: usize = 5;
/// An abandoned copy of an interrupted install.
const DEBRIS_AGE: Duration = Duration::from_secs(24 * 3600);

/// What one cleanup did. Each path is below the store.
#[derive(Debug, Default, Serialize)]
pub struct Cleaned {
    pub removed: Vec<String>,
    /// The releases that a record or the caller names, each with its reason.
    pub needed: BTreeMap<String, String>,
    /// The releases that no record names and that stay, each with its reason.
    pub kept: BTreeMap<String, String>,
}

pub(super) fn is_digest(name: &str) -> bool {
    name.len() == 64 && name.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

// The whole name that an install gives its unfinished copy: a dot, the digest, `.export-` and the
// three numbers of its process, its moment and its count.
fn is_staging(name: &str) -> bool {
    let parts = name
        .strip_prefix('.')
        .and_then(|n| n.split_once(".export-"));
    parts.is_some_and(|(digest, numbers)| {
        let number = |n: &str| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit());
        is_digest(digest) && numbers.split('-').count() == 3 && numbers.split('-').all(number)
    })
}

fn names(dir: &Path) -> io::Result<Vec<String>> {
    let entries = match fs::read_dir(dir) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    entries
        .map(|entry| {
            entry?
                .file_name()
                .into_string()
                .map_err(|_| Error::new(ErrorKind::InvalidData, "a name is not UTF-8"))
        })
        .collect()
}

/// `holds_trees` returns `true` if `root/trash` contains any entry, if `root/releases` or a directory of `root/registry` contains a digest-named
/// entry, or if listing one of these directories fails.
pub fn holds_trees(root: &Path) -> bool {
    let any = |dir: &str, is: &dyn Fn(&str) -> bool| {
        names(&root.join(dir)).map_or(true, |all| all.iter().any(|name| is(name)))
    };
    let of_kit = |kit: &str| any(&format!("registry/{kit}"), &is_digest);
    any("releases", &is_digest) || any(TRASH, &|_| true) || any("registry", &of_kit)
}

// Every digest that a record of the store names, with what it is there. The cleanup relies on the whole of this set,
// so one record that does not read is an error for all.
fn named(root: &Path) -> io::Result<BTreeMap<String, &'static str>> {
    let mut found = BTreeMap::new();
    let mut add = |release: Option<Release>, why| {
        release.map(|release| *found.entry(release.digest).or_insert(why))
    };
    for campaign in names(&root.join("subscriptions"))? {
        for kit in names(&root.join("subscriptions").join(&campaign))? {
            let key = Subscription {
                campaign: campaign.clone(),
                kit,
            };
            let blamed = |error: Error| {
                Error::new(
                    error.kind(),
                    format!("{}/{}: {error}", key.campaign, key.kit),
                )
            };
            let dir = key.dir(root).map_err(blamed)?;
            let old = attempts(&dir.join("checks")).map_err(blamed)?;
            for (_, attempt) in old.iter().rev().skip(ATTEMPTS) {
                remove_tree(attempt).map_err(blamed)?;
            }
            let local = selection(&dir).map_err(blamed)?;
            let target = optional::<Desired>(&dir.join("desired.json")).map_err(blamed)?;
            add(local.active, "it is in use");
            add(local.exercised, "it is in use");
            add(target.map(|t| t.release), "it came last");
            add(local.installed, "it came last");
            add(local.previous, "it was in use ahead of the present one");
        }
    }
    for name in names(root)? {
        let Some(kit) = name
            .strip_prefix("publication-")
            .and_then(|n| n.strip_suffix(".json"))
        else {
            continue;
        };
        let record = publications(root, kit)
            .map_err(|error| Error::new(error.kind(), format!("{name}: {error}")))?;
        add(record.distributed, "it came last");
    }
    Ok(found)
}

// The digests behind each `releases/` in a text of the kernel's. A sandbox can show the store at
// another path, so the search takes no prefix.
fn mentioned(text: &[u8], found: &mut BTreeSet<String>) {
    // The dot stands where the cleanup has just moved a tree aside.
    const MARK: &[u8] = b"releases/";
    for (at, _) in text
        .windows(MARK.len())
        .enumerate()
        .filter(|(_, w)| w.starts_with(b"releases") && matches!(w[8], b'/' | b'.'))
    {
        let digest = text.get(at + MARK.len()..at + MARK.len() + 64);
        if let Some(digest) = digest.and_then(|d| std::str::from_utf8(d).ok()) {
            if is_digest(digest) {
                found.insert(digest.to_owned());
            }
        }
    }
}

/// The words of a cleanup that a process kept from its look.
pub const ASLEEP: &str = "a process does not answer, so nobody knows which release it reads";

/// How long one process may keep the look at it waiting.
const ANSWER: Duration = Duration::from_secs(3);

/// The digests that a running process of this account refers to. None: one of them does not answer. Its command line, its environment and
/// its mapped files stand in its own memory, and the kernel gives them only once it holds the lock on that. A process that changes a large
/// part of its memory can keep it for a minute.
fn running() -> io::Result<Option<BTreeSet<String>>> {
    static ASLEEP_NOW: AtomicBool = AtomicBool::new(false);
    answered(&ASLEEP_NOW, ANSWER, |next| look(next))
}

/// What LOOK finds, which calls its argument ahead of each process. None: one of them has kept it for longer than ANSWER. A second look in
/// the same run would wait as long, so ASLEEP says so from then on. The thread that waits ends with this program.
fn answered(
    asleep: &AtomicBool,
    answer: Duration,
    look: impl FnOnce(&dyn Fn() -> bool) -> io::Result<BTreeSet<String>> + Send + 'static,
) -> io::Result<Option<BTreeSet<String>>> {
    if asleep.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let (tell, told) = mpsc::channel();
    let looks = move || {
        let each = tell.clone();
        let found = look(&|| each.send(None).is_ok());
        let _ = tell.send(Some(found));
    };
    thread::Builder::new().spawn(looks)?;
    loop {
        match told.recv_timeout(answer) {
            Ok(None) => {}
            Ok(Some(found)) => return found.map(Some),
            Err(_) => {
                asleep.store(true, Ordering::Relaxed);
                return Ok(None);
            }
        }
    }
}

/// The digests that a running process of this account refers to: by its program, its working
/// directory, an open or mapped file, a word of its command line or its environment. NEXT is called ahead of each process, and false ends it.
fn look(next: &dyn Fn() -> bool) -> io::Result<BTreeSet<String>> {
    let mut found = BTreeSet::new();
    let own = rustix::process::getuid().as_raw();
    // This process can run from a release that its caller names in `also`.
    let me = std::process::id().to_string();
    for entry in fs::read_dir("/proc")? {
        let process = entry?.path();
        let numbered = process
            .file_name()
            .is_some_and(|n| n.as_bytes().iter().all(u8::is_ascii_digit));
        if !numbered || process.ends_with(&me) || !process.metadata().is_ok_and(|m| m.uid() == own)
        {
            continue;
        }
        if !next() {
            break;
        }
        // A process that ends during the read, or that hides a file, gives what it can.
        for link in ["exe", "cwd", "root"] {
            if let Ok(to) = fs::read_link(process.join(link)) {
                mentioned(to.as_os_str().as_bytes(), &mut found);
            }
        }
        for open in fs::read_dir(process.join("fd")).into_iter().flatten() {
            if let Some(to) = open.ok().and_then(|o| fs::read_link(o.path()).ok()) {
                mentioned(to.as_os_str().as_bytes(), &mut found);
            }
        }
        for text in ["cmdline", "environ", "maps"] {
            if let Ok(bytes) = fs::read(process.join(text)) {
                mentioned(&bytes, &mut found);
            }
        }
    }
    Ok(found)
}

// The time since the cleanup first saw this copy unneeded. The mark's own time holds it.
fn unneeded_for(root: &Path, mark: &str) -> io::Result<Duration> {
    let file = lease(root, &format!("{mark}.left"))?;
    Ok(file
        .metadata()?
        .modified()?
        .elapsed()
        .unwrap_or(Duration::ZERO))
}

/// Puts COPY in the place of TREE in one step and leaves the replaced tree to the next cleanup.
pub(super) fn exchange(root: &Path, copy: &Path, tree: &Path) -> io::Result<()> {
    if tree.symlink_metadata().is_err() {
        fs::set_permissions(copy, Permissions::from_mode(0o700))?;
        fs::rename(copy, tree)?;
        return fs::set_permissions(tree, Permissions::from_mode(0o500));
    }
    for dir in [copy, tree] {
        fs::set_permissions(dir, Permissions::from_mode(0o700))?;
    }
    renameat_with(CWD, copy, CWD, tree, RenameFlags::EXCHANGE)?;
    fs::set_permissions(tree, Permissions::from_mode(0o500))?;
    set_aside(root, copy)
}

/// Moves a damaged copy out of the way. The next cleanup removes it.
pub(super) fn set_aside(root: &Path, tree: &Path) -> io::Result<()> {
    let trash = root.join(TRASH);
    // The name keeps the digest, by which the cleanup finds a job that still reads the tree.
    let digest = tree.file_name().unwrap_or_default().to_string_lossy();
    let name = format!("releases.{digest}");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&trash)?;
    fs::set_permissions(tree, Permissions::from_mode(0o700))?;
    let aside = staging(&trash.join(name)).map_err(Error::other)?;
    fs::rename(tree, aside)
}

fn remove_tree(path: &Path) -> io::Result<()> {
    if path.symlink_metadata()?.is_dir() {
        fs::set_permissions(path, Permissions::from_mode(0o700))?;
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                remove_tree(&entry.path())?;
            }
        }
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

/// How long the releases that nothing needs stay.
#[derive(Clone, Copy, Debug)]
pub struct Keep {
    pub after: Duration,
    pub newest: usize,
    pub most: usize,
}

/// Removes each release that no record, no job and no process needs and that nothing has needed
/// for `keep.after`. The newest `keep.newest` of those stay as well, and beyond `keep.most` of them the
/// oldest go ahead of their time. `also` holds digests that the caller needs, each with the reason. The caller runs one
/// cleanup at a time.
pub fn clean(root: &Path, also: &BTreeMap<String, String>, keep: Keep) -> io::Result<Cleaned> {
    clean_by(root, also, keep, &running)
}

type Running<'a> = &'a dyn Fn() -> io::Result<Option<BTreeSet<String>>>;

fn clean_by(
    root: &Path,
    also: &BTreeMap<String, String>,
    keep: Keep,
    running: Running,
) -> io::Result<Cleaned> {
    trusted(root, false)?;
    let mut done = Cleaned::default();
    let trash = root.join(TRASH);
    for name in names(&trash)? {
        // What an interrupted cleanup left, or a damaged tree that a job may still read.
        let mut digests = BTreeSet::new();
        mentioned(name.as_bytes(), &mut digests);
        let held = digests
            .iter()
            .any(|d| !matches!(free(root, d), Ok(Some(_))));
        let used = match held {
            true => None,
            false => running()?.map(|used| !used.is_disjoint(&digests)),
        };
        if used != Some(false) {
            let why = match held || used.is_some() {
                true => "a job still reads this replaced tree",
                false => ASLEEP,
            };
            done.kept.insert(format!("trash/{name}"), why.into());
            continue;
        }
        remove_tree(&trash.join(name))?;
    }
    let mut needed = also.clone();
    for (digest, why) in named(root)? {
        needed.entry(digest).or_insert_with(|| why.into());
    }
    let mut copies: Vec<(PathBuf, String)> = Vec::new();
    for digest in names(&root.join("releases"))? {
        copies.push((PathBuf::from("releases"), digest));
    }
    for kit in names(&root.join("registry"))? {
        for digest in names(&root.join("registry").join(&kit))? {
            copies.push((Path::new("registry").join(&kit), digest));
        }
    }
    looked(root, &needed, copies, keep, done, running)
}

// The look at each listed copy, and the removals. A name can be gone since its listing.
fn looked(
    root: &Path,
    needed: &BTreeMap<String, String>,
    copies: Vec<(PathBuf, String)>,
    keep: Keep,
    mut done: Cleaned,
    running: Running,
) -> io::Result<Cleaned> {
    let trash = root.join(TRASH);
    let mut due = Vec::new();
    for (place, digest) in copies {
        let shown = place.join(&digest).to_string_lossy().into_owned();
        let mark = shown.replace('/', ".");
        if !is_digest(&digest) {
            // Any other name, a file and a link stay in place. A copy that its install has finished
            // since the listing is gone under this name, and is passed over.
            if !is_staging(&digest) {
                continue;
            }
            let seen = match root.join(&place).join(&digest).symlink_metadata() {
                Err(error) if error.kind() == ErrorKind::NotFound => continue,
                seen => seen?,
            };
            let old = seen.modified()?.elapsed().unwrap_or_default() > DEBRIS_AGE;
            if seen.is_dir() && old {
                remove_tree(&root.join(&place).join(&digest))?;
                done.removed.push(shown);
            }
        } else if let Some(why) = needed.get(&digest) {
            // The publisher's copy of a release that is installed here has the same reason.
            if place == Path::new("releases") || !root.join("releases").join(&digest).is_dir() {
                done.needed.insert(shown, why.clone());
            }
            let left = root.join("leases").join(format!("{mark}.left"));
            match fs::remove_file(left) {
                Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
                _ => {}
            }
        } else {
            due.push((unneeded_for(root, &mark)?, place, digest, shown, mark));
        }
    }
    due.sort();
    let mut spared = 0;
    let mut in_use = None;
    for (idle, place, digest, shown, mark) in due {
        let path = root.join(&place).join(&digest);
        // The held lock keeps a new start from taking the release during its removal.
        let mut held = None;
        if place == Path::new("releases") {
            let lock = free(root, &digest)?;
            let why = if lock.is_none() {
                Some("a job that started from it runs")
            } else {
                if in_use.is_none() {
                    in_use = Some(running()?);
                }
                match in_use.iter().flatten().next() {
                    None => Some(ASLEEP),
                    Some(used) => used.contains(&digest).then_some("a process refers to it"),
                }
            };
            if why == Some(ASLEEP) {
                // Nobody has seen it in use, so its time runs on.
                done.kept.insert(shown, ASLEEP.into());
                continue;
            }
            if let Some(why) = why {
                // Its time counts from the end of its last use.
                lease(root, &format!("{mark}.left"))?.set_modified(SystemTime::now())?;
                done.kept.insert(shown, why.into());
                continue;
            }
            held = lock;
        }
        // The installed copy serves every later need of the publisher's copy.
        let doubled =
            place != Path::new("releases") && root.join("releases").join(&digest).is_dir();
        spared += usize::from(!doubled);
        if !doubled && spared <= keep.newest {
            done.kept
                .insert(shown, format!("one of the last {} unneeded", keep.newest));
            continue;
        }
        if !doubled && idle < keep.after && spared <= keep.most {
            let left = (keep.after - idle).as_secs().div_ceil(3600);
            done.kept.insert(
                shown,
                format!("unneeded for less than its time; {left} h left"),
            );
            continue;
        }
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&trash)?;
        let aside = trash.join(&mark);
        // A sealed directory takes another parent only while its owner may write it.
        fs::set_permissions(&path, Permissions::from_mode(0o700))?;
        fs::rename(&path, &aside)?;
        // A process that took the path between the first look and the rename gets it back.
        let why = match held.is_some().then(running).transpose()? {
            Some(None) => Some(ASLEEP),
            Some(Some(used)) => used.contains(&digest).then_some("a process refers to it"),
            None => None,
        };
        if let Some(why) = why {
            fs::rename(&aside, &path)?;
            fs::set_permissions(&path, Permissions::from_mode(0o500))?;
            done.kept.insert(shown, why.into());
            continue;
        }
        remove_tree(&aside)?;
        let _ = fs::remove_file(root.join("leases").join(format!("{mark}.left")));
        if held.is_some() {
            // The registry's copy shares the digest, and jobs hold the lease of the release alone.
            let _ = fs::remove_file(root.join("leases").join(digest));
        }
        done.removed.push(shown);
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_that_is_gone_behind_its_listing_ends_no_cleanup() {
        let root = staging(&std::env::temp_dir().canonicalize().unwrap().join("clean")).unwrap();
        let releases = root.join("releases");
        // Two unfinished copies of an install, each more than a day old.
        let copies = [(); 2].map(|()| staging(&releases.join("5".repeat(64))).unwrap());
        for copy in &copies {
            fs::create_dir_all(copy).unwrap();
            let old = SystemTime::now() - 2 * DEBRIS_AGE;
            fs::File::open(copy).unwrap().set_modified(old).unwrap();
        }
        let listed = names(&releases).unwrap();
        assert_eq!(listed.len(), 2);
        // The install of the first ends behind the listing: its name is gone ahead of the look.
        fs::remove_dir(&copies[0]).unwrap();
        let listed = listed.into_iter().map(|name| ("releases".into(), name));
        let keep = Keep {
            after: Duration::ZERO,
            newest: 0,
            most: 0,
        };
        let (none, done) = (BTreeMap::new(), Cleaned::default());
        let done = looked(&root, &none, listed.collect(), keep, done, &running).unwrap();
        assert_eq!(done.removed.len(), 1);
        assert!(!copies[1].exists());
        fs::remove_dir_all(root).unwrap();
    }

    /// Rejects a look at the processes of the host that waits for each of them without end, one that takes a slow host for such a process,
    /// and one that waits once more in the same run.
    #[test]
    fn a_process_that_does_not_answer_ends_the_look() {
        static ASLEEP_HERE: AtomicBool = AtomicBool::new(false);
        let answer = Duration::from_millis(300);
        let found = answered(&ASLEEP_HERE, answer, |next| {
            for _ in 0..6 {
                next();
                thread::sleep(Duration::from_millis(100));
            }
            Ok(BTreeSet::from(["found".to_owned()]))
        });
        assert_eq!(found.unwrap().unwrap().len(), 1);
        let begun = std::time::Instant::now();
        for _ in 0..3 {
            let found = answered(&ASLEEP_HERE, answer, |next| {
                next();
                thread::sleep(Duration::from_secs(20));
                Ok(BTreeSet::new())
            });
            assert!(found.unwrap().is_none());
        }
        assert!(begun.elapsed() < 3 * answer);
    }

    /// Rejects a cleanup that removes a release as unneeded where it has not seen each process.
    #[test]
    fn a_cleanup_removes_nothing_that_an_unseen_process_can_read() {
        let root = staging(&std::env::temp_dir().canonicalize().unwrap().join("clean")).unwrap();
        for name in ["releases", "trash", "registry", "leases"] {
            fs::create_dir_all(root.join(name)).unwrap();
        }
        fs::set_permissions(&root, Permissions::from_mode(0o700)).unwrap();
        let tree = root.join("releases").join("7".repeat(64));
        let left = root
            .join("trash")
            .join(format!("releases.{}", "8".repeat(64)));
        for dir in [&tree, &left] {
            fs::create_dir_all(dir).unwrap();
        }
        let keep = Keep {
            after: Duration::ZERO,
            newest: 0,
            most: 0,
        };
        let none = BTreeMap::new();
        let done = clean_by(&root, &none, keep, &|| Ok(None)).unwrap();
        assert_eq!(done.kept.values().filter(|why| *why == ASLEEP).count(), 2);
        assert!(tree.exists() && left.exists() && done.removed.is_empty());
        // A process can take a path between the look and the rename, and then not answer.
        let renamed = std::cell::Cell::new(false);
        let once = || {
            renamed.set(!tree.exists());
            Ok((!renamed.get()).then(BTreeSet::new))
        };
        // A program that another test starts in this moment holds the lock of an earlier call until its own start.
        for _ in 0..100 {
            let done = clean_by(&root, &none, keep, &once).unwrap();
            assert!(tree.exists());
            if renamed.get() {
                let kept = done.kept.get(&format!("releases/{}", "7".repeat(64)));
                assert_eq!(kept.map(String::as_str), Some(ASLEEP));
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(renamed.get());
        fs::create_dir_all(&left).unwrap();
        for _ in 0..100 {
            clean_by(&root, &none, keep, &|| Ok(Some(BTreeSet::new()))).unwrap();
            if !tree.exists() && !left.exists() {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!((tree.exists(), left.exists()), (false, false));
        fs::remove_dir_all(root).unwrap();
    }

    /// Rejects a look that passes over a replaced tree or a directory that fails to list, and one that an unfinished copy holds up.
    #[test]
    fn a_store_holds_a_tree_unless_each_of_its_directories_says_otherwise() {
        let root = staging(&std::env::temp_dir().canonicalize().unwrap().join("clean")).unwrap();
        fs::create_dir_all(&root).unwrap();
        assert!(!holds_trees(&root));
        let digest = "5".repeat(64);
        for dir in ["releases", "registry/tool"] {
            let copy = staging(&root.join(dir).join(&digest)).unwrap();
            fs::create_dir_all(copy).unwrap();
        }
        assert!(!holds_trees(&root));
        for tree in [
            format!("releases/{digest}"),
            format!("trash/releases.{digest}"),
            format!("registry/tool/{digest}"),
        ] {
            fs::create_dir_all(root.join(&tree)).unwrap();
            assert!(holds_trees(&root), "{tree}");
            fs::remove_dir(root.join(&tree)).unwrap();
        }
        for dir in ["releases", "trash", "registry/tool", "registry"] {
            fs::set_permissions(root.join(dir), Permissions::from_mode(0o0)).unwrap();
            assert!(holds_trees(&root), "{dir}");
            fs::set_permissions(root.join(dir), Permissions::from_mode(0o700)).unwrap();
        }
        fs::remove_dir_all(root).unwrap();
    }
}
