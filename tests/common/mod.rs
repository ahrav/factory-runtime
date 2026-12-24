//! Support for the tests: temporary directories and the shipped example's files.
#![allow(dead_code, reason = "each test crate uses a part of it")]

use rustix::process::{kill_process, Pid, Signal};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub mod planned_job;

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

    /// The directory `name` for programs that a test lays and runs, made where it is missing. It
    /// stands under Cargo's directory for a test's files and not in this one, since the system's
    /// temporary directory can be on a mount that runs no file. It goes with this one.
    pub fn programs(&self, name: &str) -> PathBuf {
        let dir = self.of_cargo().join(name);
        fs::create_dir_all(&dir).expect("create a directory of programs");
        dir
    }

    fn of_cargo(&self) -> PathBuf {
        let own = self.0.file_name().expect("a directory of its own");
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(own)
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
        let _ = fs::remove_dir_all(self.of_cargo());
    }
}

/// When the process `pid` started, which a later process of its number does not share. A process that
/// ended and that its parent has not reaped has none.
pub fn start_of(pid: Pid) -> Option<String> {
    let stat = fs::read_to_string(format!("/proc/{}/stat", pid.as_raw_nonzero())).ok()?;
    let mut fields = stat.rsplit_once(')')?.1.split_whitespace();
    if fields.next()? == "Z" {
        return None;
    }
    fields.nth(18).map(str::to_owned)
}

/// Kills the process `pid` that started at `start`, or says that its number names it no longer.
pub fn kill_started(pid: Pid, start: &str) -> rustix::io::Result<()> {
    if start_of(pid).as_deref() == Some(start) {
        return kill_process(pid, Signal::KILL);
    }
    println!("the number {pid:?} no longer names that process: nothing sent");
    Ok(())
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

/// Lists of mounts written by hand in the form of the kernel's list of a process's mounts, whose
/// fifth field is the mount point, with a blank written `\040`, each with the directory below
/// `base` it is read for and whether it names a mount point there or below. `base` holds no byte
/// that the list escapes.
#[allow(dead_code)]
pub fn mount_lists(base: &str) -> [(String, String, bool); 6] {
    const ROOT_MOUNT: &str = "22 1 259:1 / / rw,relatime shared:1 - ext4 /dev/root rw\n";
    assert!(!base.contains([' ', '\t', '\n', '\\']), "{base}");
    let at = |point: &str| format!("{ROOT_MOUNT}36 22 0:40 / {base}/{point} rw - tmpfs t rw\n");
    let dir = format!("{base}/d");
    [
        (dir.clone(), at("d"), true),
        (dir.clone(), at("d/m"), true),
        (dir.clone(), at("dx"), false),
        (format!("{base}/a b"), at("a\\040b/m"), true),
        (format!("{base}/replay"), at("replay/target"), true),
        (dir, ROOT_MOUNT.to_owned(), false),
    ]
}
