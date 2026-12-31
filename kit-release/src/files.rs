//! Files that a later pass relies on: each one is synced ahead of the record that names it.

use crate::Res;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

fn at<T>(path: &Path, done: std::io::Result<T>) -> Res<T> {
    done.map_err(|e| format!("{}: {e}", path.display()))
}

/// The SHA-256 of the file at PATH.
pub fn sum(path: &Path) -> Res<String> {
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

/// Writes TEXT to PATH in one step.
pub fn write(path: &Path, text: &str) -> Res<()> {
    let next = path.with_extension("new");
    at(&next, fs::write(&next, text))?;
    at(&next, File::open(&next).and_then(|file| file.sync_all()))?;
    at(path, fs::rename(&next, path))?;
    keep(path)
}

/// Copies the program FROM to TO, whose directory it makes. The copy has to have SUM.
pub fn copy_program(from: &Path, to: &Path, sum_of_it: &str) -> Res<()> {
    let dir = to.parent().expect("a file has a directory");
    at(dir, fs::create_dir_all(dir))?;
    let next = to.with_extension("new");
    at(from, fs::copy(from, &next))?;
    at(
        &next,
        fs::set_permissions(&next, fs::Permissions::from_mode(0o755)),
    )?;
    if sum(&next)? != sum_of_it {
        return Err(format!("{} has another sum than it had", from.display()));
    }
    at(to, fs::rename(&next, to))?;
    keep(to)
}

pub fn clear(path: &Path) -> Res<()> {
    let gone = match fs::symlink_metadata(path) {
        Ok(seen) if seen.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    };
    at(path, gone)
}
