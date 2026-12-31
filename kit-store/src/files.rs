//! Files of the store's directory: replaced whole, and synced ahead of the rename.

use rustix::fs::{renameat_with, RenameFlags, CWD};
use rustix::io::Errno;
use std::fs::{self, DirBuilder, File, Metadata};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::{symlink, DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

pub type Res<T> = Result<T, String>;

pub trait At<T> {
    /// Names the place of an error.
    fn at(self, place: impl std::fmt::Display) -> Res<T>;
}

impl<T, E: std::fmt::Display> At<T> for Result<T, E> {
    fn at(self, place: impl std::fmt::Display) -> Res<T> {
        self.map_err(|error| format!("{place}: {error}"))
    }
}

/// The directory of PATH, which is the working directory for a bare name.
pub fn directory_of(path: &Path) -> &Path {
    match path.parent() {
        Some(dir) if dir.as_os_str().is_empty() => Path::new("."),
        Some(dir) => dir,
        None => Path::new("/"),
    }
}

/// Whether an entry stands at PATH. A link whose target is gone is one, and a name that the store cannot look at counts
/// as one.
pub fn stands(path: &Path) -> bool {
    !matches!(path.symlink_metadata(), Err(error) if error.kind() == ErrorKind::NotFound)
}

/// `entries` returns paths from `dir` in name order, or `None` if `read_dir` returns `NotFound`. If reading any entry fails, it returns that error.
pub fn entries(dir: &Path) -> Res<Option<Vec<PathBuf>>> {
    let all = match fs::read_dir(dir) {
        Err(why) if why.kind() == ErrorKind::NotFound => return Ok(None),
        all => all.at(dir.display())?,
    };
    let all = all.map(|entry| Ok(entry.at(dir.display())?.path()));
    let mut all = all.collect::<Res<Vec<_>>>()?;
    all.sort();
    Ok(Some(all))
}

fn beside(path: &Path) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!(".{name}.new-{}", std::process::id()))
}

/// `writer` splits a name that `beside` makes into the file's name and the process number.
fn writer(name: &str) -> Option<(&str, u32)> {
    let (of, writer) = name.strip_prefix('.')?.rsplit_once(".new-")?;
    let number: u32 = writer.parse().ok()?;
    (number > 0 && writer == number.to_string()).then_some((of, number))
}

pub fn is_unfinished_copy(path: &Path, of: &str) -> bool {
    let name = path.file_name().and_then(|name| name.to_str());
    let name = name.and_then(writer).map(|(name, _)| name);
    name == Some(of) && path.symlink_metadata().is_ok_and(|seen| seen.is_file())
}

/// Removes from DIR, and DEPTH directories below it, each new file whose writer ended ahead of its rename. A writer that
/// still runs keeps its own. OF says whether the store writes a file of that name there.
pub fn clear(dir: &Path, depth: u32, of: &dyn Fn(&str) -> bool) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let (path, name) = (entry.path(), entry.file_name());
        if depth > 0 && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            clear(&path, depth - 1, of);
        }
        let writer = name.to_str().and_then(writer).filter(|(name, _)| of(name));
        // A container can give an earlier writer's process number to this process.
        let ended = |n| n == std::process::id() || !stands(Path::new(&format!("/proc/{n}")));
        if writer.is_some_and(|(_, writer)| ended(writer)) {
            let _ = fs::remove_file(path);
        }
    }
}

pub fn directory(path: &Path) -> Res<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .at(path.display())
}

pub fn write(path: &Path, bytes: &[u8], mode: u32) -> Res<()> {
    let new = beside(path);
    let written = (|| -> io::Result<()> {
        let _ = fs::remove_file(&new);
        let mut file = File::options()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&new)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        // The caller's umask takes no bit of the mode it asks for.
        file.set_permissions(fs::Permissions::from_mode(mode))?;
        // A program that is still open for writing cannot start.
        drop(file);
        fs::rename(&new, path)?;
        File::open(directory_of(path))?.sync_all()
    })();
    if written.is_err() {
        let _ = fs::remove_file(&new);
    }
    written.at(path.display())
}

/// Names one written file. Each write of this module makes a new one.
pub fn version(seen: &Metadata) -> String {
    format!("{}.{}.{}", seen.ino(), seen.mtime(), seen.mtime_nsec())
}

/// Puts BYTES in the place of the file PATH where that is still the version SEEN. The answer is false where it is not, and
/// the later file then stands there again. The two files change places in one step, so another writer's file that arrives
/// behind the caller's read is found here and not lost.
pub fn swap(path: &Path, seen: &str, bytes: &[u8]) -> Res<bool> {
    swap_as(path, seen, bytes, 0o600)
}

pub fn swap_as(path: &Path, seen: &str, bytes: &[u8], mode: u32) -> Res<bool> {
    let other = beside(path).with_extension("swap");
    write(&other, bytes, mode)?;
    if let Err(error) = renameat_with(CWD, &other, CWD, path, RenameFlags::EXCHANGE) {
        let _ = fs::remove_file(&other);
        return Err(error).at(path.display());
    }
    let same = (other.symlink_metadata()).is_ok_and(|stood| version(&stood) == seen);
    let done = match same {
        true => fs::remove_file(&other),
        false => fs::rename(&other, path),
    };
    let synced = done.and_then(|()| File::open(directory_of(path))?.sync_all());
    synced.at(path.display()).map(|()| same)
}

/// `rename` syncs the destination directory to persist the new name.
pub fn rename(from: &Path, to: &Path) -> Res<()> {
    fs::rename(from, to).at(from.display())?;
    match File::open(directory_of(to)) {
        // Mode 0300 allows the rename and forbids the open.
        Err(why) if why.kind() == ErrorKind::PermissionDenied => Ok(()),
        dir => dir.and_then(|dir| dir.sync_all()).at(to.display()),
    }
}

/// Points LINK at TO in one step: a reader sees the earlier target or this one.
pub fn link(to: &Path, link: &Path) -> Res<()> {
    let new = beside(link);
    let _ = fs::remove_file(&new);
    symlink(to, &new).at(new.display())?;
    fs::rename(&new, link).at(link.display())
}

pub fn read<T: serde::de::DeserializeOwned>(path: &Path) -> Res<T> {
    let text = fs::read(path).at(path.display())?;
    serde_json::from_slice(&text).at(path.display())
}

/// The value in PATH, or none where no file stands there.
pub fn optional<T: serde::de::DeserializeOwned>(path: &Path) -> Res<Option<T>> {
    match path.symlink_metadata() {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        _ => read(path).map(Some),
    }
}

pub fn save(path: &Path, value: &impl serde::Serialize) -> Res<()> {
    let text = serde_json::to_vec_pretty(value).at(path.display())?;
    write(path, &text, 0o600)
}

pub const OF_DISK: [Errno; 4] = [Errno::NOSPC, Errno::DQUOT, Errno::ROFS, Errno::IO];

pub fn disk_error(why: &str) -> Option<Errno> {
    let mut errors = OF_DISK.into_iter();
    errors.find(|error| why.ends_with(&error.to_string()))
}

pub fn of_disk(why: &str) -> bool {
    disk_error(why).is_some()
}

pub fn seen(path: &Path) -> Res<Option<Metadata>> {
    match path.metadata() {
        Err(why) if of_disk(&why.to_string()) => Err(format!("{}: {why}", path.display())),
        seen => Ok(seen.ok()),
    }
}

/// A program can print the error of another machine, and that text reads like an error of this disk. `of_program` appends
/// `, in the words of the program` to such a `why`, so `of_disk` is true for errors of the store alone.
pub fn of_program(why: String) -> String {
    match of_disk(&why) {
        true => format!("{why}, in the words of the program"),
        false => why,
    }
}

/// Removes a tree that holds sealed directories. An absent one is no error.
pub fn remove(path: &Path) -> Res<()> {
    let kind = match path.symlink_metadata() {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        seen => seen.at(path.display())?,
    };
    if !kind.is_dir() {
        return fs::remove_file(path).at(path.display());
    }
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).at(path.display())?;
    for entry in fs::read_dir(path).at(path.display())? {
        remove(&entry.at(path.display())?.path())?;
    }
    fs::remove_dir(path).at(path.display())
}
