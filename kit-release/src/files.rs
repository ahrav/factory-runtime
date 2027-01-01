//! Files that a later pass relies on: each one is synced ahead of the record that names it.

use crate::Res;
use rustix::fs::{renameat_with, RenameFlags, CWD};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

/// The mode of each directory and each program of a kit.
pub const KIT: u32 = 0o755;

fn at<T>(path: &Path, done: std::io::Result<T>) -> Res<T> {
    done.map_err(|e| format!("{}: {e}", path.display()))
}

/// Whether PATH is a file itself, so not a link or a pipe.
pub fn plain(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|seen| seen.is_file())
}

/// The SHA-256 of the file at PATH.
pub fn sum(path: &Path) -> Res<String> {
    if !plain(path) {
        return Err(format!("{} is no file", path.display()));
    }
    let file = at(path, File::open(path))?;
    let out = Command::new("sha256sum").stdin(file).output();
    let out = out.map_err(|e| format!("sha256sum: {e}"))?;
    let said = String::from_utf8_lossy(&out.stdout);
    match said.split(' ').next() {
        Some(sum) if out.status.success() && hex(sum, 64) => Ok(sum.to_owned()),
        _ => Err(format!("{}: its sum was not taken", path.display())),
    }
}

pub fn hex(text: &str, length: usize) -> bool {
    let digit = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    text.len() == length && text.bytes().all(digit)
}

/// Makes the file at PATH and its name outlive a loss of power.
pub fn keep(path: &Path) -> Res<()> {
    at(path, File::open(path).and_then(|file| file.sync_all()))?;
    let dir = path.parent().expect("a file has a directory");
    at(dir, File::open(dir).and_then(|dir| dir.sync_all()))
}

/// Makes the directory DIR below TOP. Each name on the way outlives a loss of power.
pub fn make_dirs(top: &Path, dir: &Path) -> Res<()> {
    at(dir, fs::create_dir_all(dir))?;
    for part in dir.ancestors().take_while(|part| part.starts_with(top)) {
        at(part, File::open(part).and_then(|part| part.sync_all()))?;
    }
    Ok(())
}

/// The same for a directory of a kit. The gates of the publisher read its mode, so it has one of its own under each mask of the caller. Whatever else has
/// its name goes first, a link too, so nothing outside the kit changes.
pub fn make_kit_dir(top: &Path, dir: &Path) -> Res<()> {
    if !fs::symlink_metadata(dir).is_ok_and(|seen| seen.is_dir()) {
        clear(dir)?;
        at(dir, fs::create_dir_all(dir))?;
    }
    at(
        dir,
        fs::set_permissions(dir, fs::Permissions::from_mode(KIT)),
    )?;
    make_dirs(top, dir)
}

/// Whether DIR is a directory of a kit as it has to be.
pub fn kit_dir(dir: &Path) -> bool {
    fs::symlink_metadata(dir)
        .is_ok_and(|seen| seen.is_dir() && seen.permissions().mode() & 0o7777 == KIT)
}

/// What stands in the directory DIR.
pub fn names(dir: &Path) -> Res<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    for entry in at(dir, fs::read_dir(dir))? {
        names.insert(at(dir, entry)?.file_name().to_string_lossy().into_owned());
    }
    Ok(names)
}

/// The processors of the programs in DIR.
pub fn processors(dir: &Path) -> Res<BTreeSet<String>> {
    let names = names(dir)?;
    let names = names
        .iter()
        .filter_map(|name| name.strip_prefix("kit-store-"));
    let names = names.filter(|name| !name.contains('.'));
    Ok(names.map(str::to_owned).collect())
}

/// Writes TEXT to PATH in one step.
pub fn write(path: &Path, text: &str) -> Res<()> {
    let next = path.with_extension("new");
    at(&next, fs::write(&next, text))?;
    at(&next, File::open(&next).and_then(|file| file.sync_all()))?;
    at(path, fs::rename(&next, path))?;
    keep(path)
}

/// Copies the program FROM to TO. The copy has to have SUM.
pub fn copy_program(from: &Path, to: &Path, sum_of_it: &str) -> Res<()> {
    let next = to.with_extension("new");
    at(from, fs::copy(from, &next))?;
    at(
        &next,
        fs::set_permissions(&next, fs::Permissions::from_mode(KIT)),
    )?;
    if sum(&next)? != sum_of_it {
        return Err(format!("{} has another sum than it had", from.display()));
    }
    at(to, fs::rename(&next, to))?;
    keep(to)
}

/// Gives the directory NEW the name DIR. Where one stands there it gets the name NEW, so a pass that is killed here leaves one of the two at DIR.
pub fn put(new: &Path, dir: &Path) -> Res<()> {
    // A link that leads nowhere stands there too.
    let how = match fs::symlink_metadata(dir).is_ok() {
        true => RenameFlags::EXCHANGE,
        false => RenameFlags::empty(),
    };
    at(
        dir,
        renameat_with(CWD, new, CWD, dir, how).map_err(Into::into),
    )?;
    let above = dir.parent().expect("a directory has one above it");
    at(above, File::open(above).and_then(|above| above.sync_all()))
}

/// Lets this login write to DIR and to each directory in it, so what stands there can be removed.
fn open_up(dir: &Path) -> std::io::Result<()> {
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            open_up(&entry.path())?;
        }
    }
    Ok(())
}

/// Removes PATH. It stays away behind a loss of power.
pub fn clear(path: &Path) -> Res<()> {
    let gone = match fs::symlink_metadata(path) {
        Ok(seen) if seen.is_dir() => open_up(path).and_then(|()| fs::remove_dir_all(path)),
        Ok(_) => fs::remove_file(path),
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => Err(e),
    };
    at(path, gone)?;
    let dir = path.parent().expect("a file has a directory");
    at(dir, File::open(dir).and_then(|dir| dir.sync_all()))
}
