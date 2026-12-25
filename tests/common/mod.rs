//! Support for the tests: temporary directories and the shipped example's files.
#![allow(dead_code, reason = "each test crate uses a part of it")]

use rustix::process::{kill_process, Pid, Signal};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub mod planned_job;

/// A directory of its own under the system's temporary directory, removed when dropped. The process
/// id in its name picks a candidate alone: `create_dir` refuses a name that stands, there or at
/// its twin under Cargo's directory for a test's files, and the next number is taken.
pub struct TempDir(PathBuf);

static NEXT: AtomicU64 = AtomicU64::new(0);

impl TempDir {
    pub fn new() -> Self {
        // Named as it resolves, as the workload's harness names a run's directory.
        let base = fs::canonicalize(std::env::temp_dir()).expect("the temporary directory");
        // Cargo's directory is made ahead of the candidates, so its failure is no taken name.
        let twins = Path::new(env!("CARGO_TARGET_TMPDIR"));
        fs::create_dir_all(twins).expect("Cargo's directory for a test's files");
        loop {
            let name = format!(
                "factory-runtime-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let (path, twin) = (base.join(&name), twins.join(&name));
            // The twin's top is made here alone, so one that an earlier process of this id left,
            // with what it holds, is passed over with its name. Where both stand in one
            // directory the twin is the directory itself, and stands as made.
            let made = fs::create_dir(&path).and_then(|()| match fs::create_dir(&twin) {
                Err(error) if path.canonicalize().ok() != twin.canonicalize().ok() => {
                    let _ = fs::remove_dir(&path);
                    Err(error)
                }
                _ => Ok(()),
            });
            match made {
                Ok(()) => return TempDir(path),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => panic!("create {} with its twin: {error}", path.display()),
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

/// The fields of the process `pid`'s record in `/proc` behind its name, the state first, or `None`
/// where no process has that number. A read that fails otherwise says nothing of the process, so it
/// fails the case.
pub fn stat_of(pid: &str) -> Option<String> {
    let read = fs::read(format!("/proc/{pid}/stat"));
    // A process that ends between the open and the read gives ESRCH.
    let gone = |error: &std::io::Error| {
        error.kind() == ErrorKind::NotFound
            || error.raw_os_error() == Some(rustix::io::Errno::SRCH.raw_os_error())
    };
    let stat = match read {
        Err(error) if gone(&error) => return None,
        read => read.unwrap_or_else(|error| panic!("read the record of process {pid}: {error}")),
    };
    let stat = String::from_utf8_lossy(&stat);
    let (_, fields) = stat.rsplit_once(") ").expect("a name in brackets");
    Some(fields.to_owned())
}

/// When the process `pid` started, which a later process of its number does not share.
pub fn start_of(pid: Pid) -> Option<String> {
    let fields = stat_of(&pid.as_raw_nonzero().to_string())?;
    fields.split_whitespace().nth(19).map(str::to_owned)
}

/// Sends `signal` to the process `pid` that started at `start`, or says that its number names it
/// no longer. The number can still pass to another process between that look and the signal.
pub fn signal_started(pid: Pid, start: &str, signal: Signal) -> rustix::io::Result<()> {
    if start_of(pid).as_deref() == Some(start) {
        return kill_process(pid, signal);
    }
    println!("the number {pid:?} no longer names that process: nothing sent");
    Ok(())
}

/// The process that a script recorded in the text `named` as its number and its start, apart by a
/// blank, by the shell's words `"$$ $(cut -d' ' -f22 /proc/$$/stat)"`.
pub fn recorded(named: &str) -> (Pid, &str) {
    let (pid, start) = named.trim().split_once(' ').expect("a number and a start");
    let pid = pid.parse().ok().and_then(Pid::from_raw);
    (pid.expect("a number above 0"), start)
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
/// fifth field is the mount point, with a blank written `\040`, each with the directory
/// it is read for and whether it names a mount point there or below, or `None` where the list
/// does not read: one with no line, one whose line is cut ahead of its mount point, one whose
/// line is cut behind the blank that ends its fourth field, and one with two blanks there, whose
/// fifth field is empty. The last
/// is read for the root, with a mount below it and no line of the root. `base` holds no byte
/// that the list escapes.
#[allow(dead_code)]
pub fn mount_lists(base: &str) -> [(String, String, Option<bool>); 11] {
    const ROOT_MOUNT: &str = "22 1 259:1 / / rw,relatime shared:1 - ext4 /dev/root rw\n";
    assert!(!base.contains([' ', '\t', '\n', '\\']), "{base}");
    let below = |point: &str| format!("36 22 0:40 / {base}/{point} rw - tmpfs t rw\n");
    let at = |point: &str| format!("{ROOT_MOUNT}{}", below(point));
    let dir = format!("{base}/d");
    [
        (dir.clone(), at("d"), Some(true)),
        (dir.clone(), at("d/m"), Some(true)),
        (dir.clone(), at("dx"), Some(false)),
        (format!("{base}/a b"), at("a\\040b/m"), Some(true)),
        (format!("{base}/replay"), at("replay/target"), Some(true)),
        (dir.clone(), ROOT_MOUNT.to_owned(), Some(false)),
        (dir.clone(), String::new(), None),
        (dir.clone(), format!("{ROOT_MOUNT}36 22 0:40 /\n"), None),
        (dir.clone(), format!("{ROOT_MOUNT}36 22 0:40 / \n"), None),
        (
            dir,
            format!("{ROOT_MOUNT}36 22 0:40 /  {base}/d rw\n"),
            None,
        ),
        ("/".to_owned(), below("d"), Some(true)),
    ]
}
