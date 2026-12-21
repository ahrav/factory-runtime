//! Support for the tests: temporary directories and the shipped example's files.
#![allow(dead_code, reason = "each test crate uses a part of it")]

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// A directory of its own under the system's temporary directory, removed when dropped.
pub struct TempDir(PathBuf);

static NEXT: AtomicU64 = AtomicU64::new(0);

impl TempDir {
    pub fn new() -> Self {
        let base =
            std::path::absolute(std::env::temp_dir()).expect("an absolute temporary directory");
        loop {
            let name = format!(
                "factory-runtime-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let path = base.join(name);
            match fs::create_dir(&path) {
                Ok(()) => return TempDir(path),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => panic!("create {}: {error}", path.display()),
            }
        }
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Writes `text` to `name` in the directory and returns its path.
    pub fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, text).expect("write a file in the temporary directory");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The tree under test: the package's directory as Cargo names it to the running test. Cargo
/// reuses a test binary that was built from another copy of the tree, so the name compiled into
/// the binary can be that copy's; it serves only a run outside Cargo, which names no tree.
pub fn tree() -> PathBuf {
    std::env::var_os("CARGO_MANIFEST_DIR")
        .map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")), PathBuf::from)
}

/// The path of a file of the shipped example.
pub fn example(name: &str) -> PathBuf {
    tree().join("examples/dashboard-update").join(name)
}
