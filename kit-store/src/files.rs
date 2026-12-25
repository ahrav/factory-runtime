//! Files of the store's directory: replaced whole, and synced ahead of the rename.

use std::fs::{self, DirBuilder, File};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::{symlink, DirBuilderExt, OpenOptionsExt, PermissionsExt};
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

fn beside(path: &Path) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!(".{name}.new-{}", std::process::id()))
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
