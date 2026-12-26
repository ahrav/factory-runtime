//! Files that outlive a loss of power: the syncs of the deployment records, the replacement of a file in
//! one step, the name of an unfinished copy, and the sum of a file's bytes.
//!
//! A file's content is durable once that file was synced, and a name once the directory that holds
//! it was synced behind the name's creation. A sync that fails ends its caller with the path named.

use crate::text::named;
use rustix::fs::{open, Mode, OFlags};
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, Error, ErrorKind, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// The most bytes that a file's name takes.
const NAME_BYTES: usize = 255;
/// How many bytes [`sha256`] holds at a time.
const PIECE: usize = 64 * 1024;

/// What one call of [`sync`] makes durable.
pub enum Durable<'a> {
    /// The content of the file at `path`, through `handle` where the caller holds the handle that
    /// wrote or read it, else through a handle opened at `path`.
    File {
        path: &'a Path,
        handle: Option<&'a File>,
    },
    /// The names in each directory from `from` up to `upto`, both among them, in that order.
    /// A `from` that does not lie at or below `upto`, as spelled, is refused with no sync.
    Directories { from: &'a Path, upto: &'a Path },
}

/// Syncs what `what` names, and stops at the first sync that fails with that sync's path.
pub fn sync(what: Durable<'_>) -> io::Result<()> {
    match what {
        Durable::File { path, handle } => sync_one(path, handle),
        Durable::Directories { from, upto } => {
            if !from.starts_with(upto) {
                let problem = format!("expected a directory at or below {}", upto.display());
                return Err(named(from, Error::new(ErrorKind::InvalidInput, problem)));
            }
            from.ancestors()
                .take_while(|dir| dir.starts_with(upto))
                .try_for_each(|dir| sync_one(dir, None))
        }
    }
}

/// The call of `sync_all` for the deployment records; in the crate's tests the recorder stands in for it.
fn sync_one(path: &Path, handle: Option<&File>) -> io::Result<()> {
    let failed = |what: &str, error: Error| {
        let failed = Error::new(error.kind(), format!("the {what} failed: {error}"));
        named(path, failed)
    };
    let opened;
    let file = match handle {
        Some(file) => file,
        None => {
            opened = File::open(path).map_err(|error| failed("open for the sync", error))?;
            &opened
        }
    };
    #[cfg(test)]
    if let Some(error) = recorder::note(path) {
        return Err(failed("sync", error));
    }
    file.sync_all().map_err(|error| failed("sync", error))
}

/// Puts `text` at `path` in the place of the regular file that stands there or of none: staged and
/// synced beside `path`, renamed into place, and the directory synced ahead of `Ok`. The new file
/// takes the bits that both `mode` and the standing file hold. An entry of another kind stays, and
/// the call fails.
pub fn replace(path: &Path, text: &str, mode: u32) -> io::Result<()> {
    let look = OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let standing = open(path, look, Mode::empty())
        .map_err(Error::from)
        .and_then(|held| File::from(held).metadata());
    let mode = match standing {
        Ok(entry) if entry.is_file() => entry.mode() & mode,
        Ok(_) => {
            let other = "another file stands there already and stays";
            return Err(named(path, Error::new(ErrorKind::AlreadyExists, other)));
        }
        Err(error) if error.kind() == ErrorKind::NotFound => mode,
        Err(error) => return Err(named(path, error)),
    };
    if mode & 0o400 == 0 {
        let closed = format!("the mode {mode:04o} lets its owner read nothing");
        let denied = Error::new(ErrorKind::PermissionDenied, closed);
        return Err(named(path, denied));
    }
    let staged = staging(path)?;
    let written = (|| {
        let mut new = File::options();
        let mut file = new.write(true).create_new(true).mode(mode).open(&staged)?;
        file.write_all(text.as_bytes())?;
        Ok(file)
    })()
    .map_err(|error| named(&staged, error))
    .and_then(|file| {
        sync(Durable::File {
            path: &staged,
            handle: Some(&file),
        })
    })
    .and_then(|()| fs::rename(&staged, path).map_err(|error| named(path, error)));
    if let Err(error) = written {
        let _ = fs::remove_file(&staged);
        return Err(error);
    }
    let directory = path.parent().unwrap_or(Path::new("/"));
    sync(Durable::Directories {
        from: directory,
        upto: directory,
    })
}

/// A new name beside `to` for an unfinished copy of it: a dot, as much of the name of `to` as fits,
/// `.export-`, and the process, the moment in nanoseconds and a count. `deployment::clean` knows an
/// abandoned copy by that form.
pub fn staging(to: &Path) -> io::Result<PathBuf> {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    // `file_name` reads `foo` from `foo/` and `foo/.` as well.
    let spelled = |name: &&OsStr| to.as_os_str().as_bytes().ends_with(name.as_bytes());
    let name = to.file_name().filter(spelled).ok_or_else(|| {
        let problem = "the path ends in no name for a copy";
        named(to, Error::new(ErrorKind::InvalidInput, problem))
    })?;
    let moment = SystemTime::now().duration_since(UNIX_EPOCH);
    let nanoseconds = moment.map_or(0, |since| since.as_nanos());
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let suffix = format!(".export-{}-{nanoseconds}-{count}", std::process::id());
    let room = NAME_BYTES - 1 - suffix.len();
    let end = name
        .to_str()
        .map_or(name.len().min(room), |name| name.floor_char_boundary(room));
    let mut staged = OsString::from(".");
    staged.push(OsStr::from_bytes(&name.as_bytes()[..end]));
    staged.push(suffix);
    Ok(to.with_file_name(staged))
}

/// The length and the SHA-256 of what `reader` gives, in lowercase hexadecimal.
pub fn sha256(mut reader: impl Read) -> io::Result<(u64, String)> {
    use aws_lc_rs::digest::{Context, SHA256};
    let mut context = Context::new(&SHA256);
    let mut piece = vec![0; PIECE];
    let mut length = 0;
    loop {
        match reader.read(&mut piece) {
            Ok(0) => break,
            Ok(n) => {
                context.update(&piece[..n]);
                length += n as u64;
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    let digest = context.finish();
    let hex = digest.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    Ok((length, hex))
}

/// The stand-in for the sync in the crate's tests. A test sets it for its thread: it notes each
/// synced path, with whether a name that the test watches stands at the call, and fails the call of
/// a chosen index.
#[cfg(test)]
pub mod recorder {
    use std::cell::RefCell;
    use std::io;
    use std::path::{Path, PathBuf};

    pub struct Call {
        pub path: PathBuf,
        pub stands: bool,
    }

    struct Recorder {
        calls: Vec<Call>,
        fail: Option<usize>,
        watched: Option<PathBuf>,
    }

    thread_local! {
        static RECORDER: RefCell<Option<Recorder>> = const { RefCell::new(None) };
        static HOOK: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
    }

    /// Runs `hook` once on this thread, at the next sync and ahead of it.
    pub fn at_next_call(hook: impl FnOnce() + 'static) {
        HOOK.with(|cell| *cell.borrow_mut() = Some(Box::new(hook)));
    }

    /// Sets a new recorder, which fails the call of index `fail`, counted from 0, with `EIO`.
    pub fn start(fail: Option<usize>, watched: Option<&Path>) {
        let recorder = Recorder {
            calls: Vec::new(),
            fail,
            watched: watched.map(Path::to_path_buf),
        };
        RECORDER.with(|cell| *cell.borrow_mut() = Some(recorder));
    }

    /// Ends this thread's recorder and returns its calls in their order.
    pub fn take() -> Vec<Call> {
        let recorder = RECORDER.with(|cell| cell.borrow_mut().take());
        recorder.map_or(Vec::new(), |recorder| recorder.calls)
    }

    pub(super) fn note(path: &Path) -> Option<io::Error> {
        if let Some(hook) = HOOK.with(|cell| cell.borrow_mut().take()) {
            hook();
        }
        RECORDER.with(|cell| {
            let mut cell = cell.borrow_mut();
            let recorder = cell.as_mut()?;
            let watched = recorder.watched.as_deref();
            let stands = watched.is_some_and(|name| name.symlink_metadata().is_ok());
            recorder.calls.push(Call {
                path: path.to_path_buf(),
                stands,
            });
            let failed = recorder.fail == Some(recorder.calls.len() - 1);
            failed.then(|| rustix::io::Errno::IO.into())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn scratch(name: &str) -> PathBuf {
        let dir = staging(&std::env::temp_dir().join(name)).unwrap();
        fs::create_dir(&dir).unwrap();
        dir
    }

    /// Rejects a walk that syncs nothing and returns `Ok`.
    #[test]
    fn a_walk_from_outside_its_top_is_refused_with_no_sync() {
        recorder::start(None, None);
        let (from, upto) = (Path::new("/a/b"), Path::new("/c"));
        let refused = sync(Durable::Directories { from, upto }).unwrap_err();
        assert!(recorder::take().is_empty(), "no sync was tried");
        assert!(refused.to_string().starts_with("/a/b: "), "{refused}");
    }

    /// The file is synced ahead of its rename and the directory behind it, a standing file's
    /// closed bits stay closed, and an entry of another kind stays with nothing left beside it.
    #[test]
    fn a_replacement_is_durable_and_leaves_an_entry_of_another_kind() {
        let dir = scratch("replace");
        let path = dir.join("record.json");
        recorder::start(None, Some(&path));
        replace(&path, "one", 0o600).unwrap();
        let calls = recorder::take();
        let stood: Vec<bool> = calls.iter().map(|call| call.stands).collect();
        assert_eq!(stood, [false, true]);
        assert_eq!(calls[1].path, dir);

        fs::set_permissions(&path, fs::Permissions::from_mode(0o440)).unwrap();
        replace(&path, "two", 0o600).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "two");
        assert_eq!(fs::metadata(&path).unwrap().mode() & 0o777, 0o400);

        recorder::start(Some(0), None);
        let failed = replace(&path, "three", 0o600).unwrap_err();
        recorder::take();
        assert!(failed.to_string().contains("the sync failed"), "{failed}");
        assert_eq!(fs::read_to_string(&path).unwrap(), "two");

        let (link, held) = (dir.join("link"), dir.join("held"));
        std::os::unix::fs::symlink(&path, &link).unwrap();
        fs::create_dir(&held).unwrap();
        for other in [&link, &held] {
            assert!(replace(other, "no", 0o600).is_err());
        }
        assert!(link.is_symlink() && held.is_dir());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 3, "no copy stays");
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Two copies of one name differ, a long name is cut at a character, and a path that ends in no
    /// name of its own gets none.
    #[test]
    fn the_name_of_a_copy_is_new_and_fits() {
        let to = Path::new("/a/b");
        assert_ne!(staging(to).unwrap(), staging(to).unwrap());
        let long = Path::new("/a").join("é".repeat(200));
        let name = staging(&long).unwrap();
        let name = name.file_name().unwrap().to_str().unwrap();
        assert!(name.len() <= NAME_BYTES && name.starts_with(".é"), "{name}");
        for none in ["/a/b/", "/a/b/.", "/"] {
            assert!(staging(Path::new(none)).is_err(), "{none}");
        }
    }

    /// The published vectors of the empty text and of `abc`.
    #[test]
    fn a_sum_is_the_published_one() {
        let of = |text: &str| sha256(text.as_bytes()).unwrap();
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(of(""), (0, empty.into()));
        assert_eq!(of("abc"), (3, abc.into()));
    }
}
