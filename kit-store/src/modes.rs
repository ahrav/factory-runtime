//! What a campaign closed to others stays closed. The store asks the mode of a file and of each directory above it, and opens the file behind
//! that look alone.

use rustix::fs::{fstat, openat, Dir, FileType, Mode, OFlags, CWD};
use rustix::io::Errno;
use std::ffi::OsString;
use std::fs::File;
use std::io::{Error, ErrorKind, Result};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

/// Names an entry and opens it for no read.
const NAME: OFlags = OFlags::PATH.union(OFlags::NOFOLLOW).union(OFlags::CLOEXEC);

/// What stands at a path of a campaign.
pub enum Stands {
    Gone,
    /// Which place on the way keeps the store out, and by what.
    Shut(String),
    /// The entry itself, named and opened for no read.
    There(OwnedFd),
}

/// Whether others may read a file of MODE.
fn read_by_all(mode: u32) -> bool {
    mode & 0o004 != 0
}

/// Whether others may go through a directory of MODE to a name that they know.
fn entered_by_all(mode: u32) -> bool {
    mode & 0o001 != 0
}

/// Whether others may list and enter a directory of MODE.
fn listed_by_all(mode: u32) -> bool {
    mode & 0o005 == 0o005
}

/// Opens the entry that `look` found to read. It is the one that was looked at, also where another one stands at its name by now.
pub fn open(named: &OwnedFd) -> Result<File> {
    let mode = fstat(named)?.st_mode;
    if FileType::from_raw_mode(mode) != FileType::RegularFile {
        return Err(Error::other("no regular file"));
    }
    let shut = || Error::from(ErrorKind::PermissionDenied);
    if !read_by_all(mode) {
        return Err(shut());
    }
    let flags = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let own = format!("/proc/self/fd/{}", named.as_raw_fd());
    let file = File::from(openat(CWD, own, flags, Mode::empty())?);
    // Its owner can close it between the two calls. Then nobody reads it.
    let still = read_by_all(fstat(&file)?.st_mode);
    still.then_some(file).ok_or_else(shut)
}

/// The names in the directory that `look` found. Its owner can close it between the look and this open. Then nobody lists it.
pub fn names(dir: &OwnedFd) -> Result<Vec<OsString>> {
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
    let open = openat(dir, ".", flags, Mode::empty())?;
    if !listed_by_all(fstat(&open)?.st_mode) {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let mut names = Vec::new();
    for entry in Dir::new(open)? {
        let name = entry?.file_name().to_bytes().to_owned();
        if !matches!(&name[..], b"." | b"..") {
            names.push(OsString::from_vec(name));
        }
    }
    Ok(names)
}

pub fn is_directory(named: &OwnedFd) -> Result<bool> {
    let mode = fstat(named)?.st_mode;
    Ok(FileType::from_raw_mode(mode) == FileType::Directory)
}

/// Whether PATH still leads to the entry NAMED, by a way that is open to others.
pub fn leads_to(from: &Path, path: &Path, named: &OwnedFd) -> bool {
    let id = |of: &OwnedFd| fstat(of).map(|stat| (stat.st_dev, stat.st_ino));
    matches!(look(from, path), Stands::There(now) if id(&now).is_ok_and(|now| id(named) == Ok(now)))
}

/// The home of this login by its two names, with and without links.
fn homes() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let home = home.filter(|home| home.parent().is_some());
    let real = home.as_ref().and_then(|home| home.canonicalize().ok());
    home.into_iter().chain(real).collect()
}

/// PATH, a link in OWN, without links, or None where nothing stands there. The error names a directory on the way that others may not enter, on
/// either side of a link. `look` asks whether they may list the last one. OWN is a directory of the store, so its own modes and those above it say nothing.
pub fn real_from(own: &Path, path: &Path) -> std::result::Result<Option<PathBuf>, String> {
    let own = own.canonicalize();
    let own = own.map_err(|why| format!("{} does not read: {why}", path.display()))?;
    let mut known = homes();
    known.push(own);
    within(path, &known)
}

/// The same for a login with these HOMES. A home and what lies above it say nothing by their modes.
fn within(path: &Path, homes: &[PathBuf]) -> std::result::Result<Option<PathBuf>, String> {
    let steps = |path: &Path| {
        let names = path.components().rev();
        let names =
            names.filter(|part| matches!(part, Component::Normal(_) | Component::ParentDir));
        names
            .map(|part| part.as_os_str().to_owned())
            .collect::<Vec<_>>()
    };
    let (mut to_go, mut at, mut links) = (steps(path), PathBuf::from("/"), 0);
    while let Some(name) = to_go.pop() {
        if name == ".." {
            match entered(&at) {
                Err(why) if why.kind() == ErrorKind::NotFound => return Ok(None),
                entered => {
                    entered.map_err(|why| format!("{} does not read: {why}", at.display()))?
                }
            }
            at.pop();
            continue;
        }
        let next = at.join(&name);
        let unread = |why: Error| format!("{} does not read: {why}", next.display());
        let seen = match next.symlink_metadata() {
            Err(why) if why.kind() == ErrorKind::NotFound => return Ok(None),
            seen => seen.map_err(unread)?,
        };
        if seen.is_symlink() {
            links += 1;
            if links > 40 {
                return Err(format!("{} leads through too many links", path.display()));
            }
            let to = next.read_link().map_err(unread)?;
            if to.is_absolute() {
                at = "/".into();
            }
            to_go.extend(steps(&to));
            continue;
        }
        let mode = seen.permissions().mode();
        let own = homes.iter().any(|home| home.starts_with(&next));
        if seen.is_dir() && !own && !entered_by_all(mode) {
            return Err(format!("{} {}", next.display(), closed_by(mode)));
        }
        at = next;
    }
    Ok(Some(at))
}

/// Whether this login can go through DIR, as the kernel does it for a `..` behind it: a file there, or a directory that bars it, is an error.
pub fn entered(dir: &Path) -> Result<()> {
    dir.join(".").metadata().map(|_| ())
}

/// What closes DIR to others, so that they cannot enter it. The home of this login and what lies above it say nothing by their modes.
pub fn shuts(dir: &Path) -> Result<Option<String>> {
    let mode = dir.metadata()?.permissions().mode();
    let own = homes().iter().any(|home| home.starts_with(dir));
    let shut = !own && !entered_by_all(mode);
    Ok(shut.then(|| format!("{} {}", dir.display(), closed_by(mode))))
}

/// Where the look begins for PATH: at the home of this login, which most hosts close by its mode, or at the root.
pub fn begin(path: &Path) -> PathBuf {
    let mut homes = homes().into_iter();
    let home = homes.find(|home| path.starts_with(home));
    home.unwrap_or_else(|| "/".into())
}

/// Looks at PATH, a file or a directory, by the names below FROM on the way to it. A directory on the way has to let others enter, and PATH
/// itself has to let them list it too. A link among them is shut: it leads to a place that nobody has looked at.
pub fn look(from: &Path, path: &Path) -> Stands {
    let shut = |at: &Path, why: String| Stands::Shut(format!("{} {why}", at.display()));
    let unread = |at: &Path, why: Errno| shut(at, format!("does not read: {why}"));
    let Ok(below) = path.strip_prefix(from) else {
        return shut(path, format!("does not lie below {}", from.display()));
    };
    let first = OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC;
    let mut at: OwnedFd = match openat(CWD, from, first, Mode::empty()) {
        Err(Errno::NOENT) => return Stands::Gone,
        Err(why) => return unread(from, why),
        Ok(at) => at,
    };
    let mut seen = from.to_owned();
    let mut parts = below.components().peekable();
    while let Some(part) = parts.next() {
        let Component::Normal(name) = part else {
            return shut(path, "is no plain path".into());
        };
        seen.push(name);
        let next = match openat(&at, name, NAME, Mode::empty()) {
            Err(Errno::NOENT) => return Stands::Gone,
            Err(why) => return unread(&seen, why),
            Ok(next) => next,
        };
        let mode = match fstat(&next) {
            Err(why) => return unread(&seen, why),
            Ok(stat) => stat.st_mode,
        };
        let lets = match (FileType::from_raw_mode(mode), parts.peek().is_none()) {
            (FileType::Symlink, _) => return shut(&seen, "is a link".into()),
            (FileType::Directory, false) => entered_by_all(mode),
            (FileType::Directory, true) => listed_by_all(mode),
            (FileType::RegularFile, true) => read_by_all(mode),
            (_, true) => return shut(&seen, "is no regular file".into()),
            (_, false) => return shut(&seen, "is no directory".into()),
        };
        if !lets {
            return shut(&seen, closed_by(mode));
        }
        at = next;
    }
    Stands::There(at)
}

/// How a sentence names a place that its MODE closes.
fn closed_by(mode: u32) -> String {
    format!("is closed to others (mode {:o})", mode & 0o777)
}
