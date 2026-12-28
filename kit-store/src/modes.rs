//! What a campaign closed to others stays closed. The store asks the mode of a file and of each directory above it, and opens the file behind
//! that look alone.

use rustix::fs::{fstat, openat, FileType, Mode, OFlags, CWD};
use rustix::io::Errno;
use std::fs::File;
use std::io::{Error, ErrorKind, Result};
use std::os::fd::{AsFd, AsRawFd, OwnedFd};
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
pub fn read_by_all(mode: u32) -> bool {
    mode & 0o004 != 0
}

/// Whether others may list and enter a directory of MODE.
pub fn entered_by_all(mode: u32) -> bool {
    mode & 0o005 == 0o005
}

/// The regular file NAME in AT to read, where LETS lets its mode by. The mode and the text are of one file, whatever comes to stand at the name
/// meanwhile, and a file that LETS keeps back is never opened.
pub fn opened(
    at: impl AsFd,
    name: impl rustix::path::Arg,
    lets: impl Fn(u32) -> bool,
) -> Result<File> {
    let named = openat(at, name, NAME, Mode::empty())?;
    let mode = fstat(&named)?.st_mode;
    if FileType::from_raw_mode(mode) != FileType::RegularFile {
        return Err(Error::other("no regular file"));
    }
    if !lets(mode) {
        return Err(ErrorKind::PermissionDenied.into());
    }
    open(&named)
}

/// Opens the entry that `look` found to read. It is the one that was looked at, also where another one stands at its name by now.
pub fn open(named: &OwnedFd) -> Result<File> {
    let flags = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let own = format!("/proc/self/fd/{}", named.as_raw_fd());
    Ok(File::from(openat(CWD, own, flags, Mode::empty())?))
}

/// Where the look begins for PATH: at the home of this login, which most hosts close by its mode, or at the root.
pub fn begin(path: &Path) -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let real = home.as_ref().and_then(|home| home.canonicalize().ok());
    let homes = home.into_iter().chain(real);
    let mut homes = homes.filter(|home| home.parent().is_some() && path.starts_with(home));
    homes.next().unwrap_or_else(|| "/".into())
}

/// Looks at PATH, a file or a directory, by the names below FROM on the way to it. A link among them is shut too: it leads to a place that
/// nobody has looked at.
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
            (FileType::Directory, _) => entered_by_all(mode),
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
pub fn closed_by(mode: u32) -> String {
    format!("is closed to others (mode {:o})", mode & 0o777)
}

/// Whether a directory between DIR and PATH, a file below it, keeps others out. A join names DIR itself, so its own mode says nothing here.
pub fn behind(dir: &Path, path: &str) -> bool {
    let above = Path::new(path).ancestors().skip(1);
    let above = above.filter(|part| *part != Path::new(""));
    let mut seen = above.filter_map(|part| dir.join(part).metadata().ok());
    seen.any(|seen| !entered_by_all(seen.permissions().mode()))
}
