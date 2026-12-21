//! Every sync of the runtime: one helper, [`sync`], and the model it holds to.
//!
//! The model is the least that `fsync(2)` promises. A file's content is durable once that file
//! was synced, and a name once the directory that holds it was synced behind the name's creation.
//! A sync that returned 0 is taken as kept. A sync that fails ends its caller with an error that
//! names the path: the caller tries no later sync of that call, and the helper repeats no sync
//! in place.

use super::format::FormatError;
use std::fs::File;
use std::path::{Path, PathBuf};

/// What one call of [`sync`] makes durable.
pub(crate) enum Durable<'a> {
    /// The content of the file at `path`, through `handle` where the caller holds the handle that
    /// wrote or read it, else through a handle opened at `path`.
    File {
        path: &'a Path,
        handle: Option<&'a File>,
    },
    /// The names in each directory from `from` up to `upto`, both among them, in that order.
    /// `from` lies at or below `upto`.
    Directories { from: &'a Path, upto: &'a Path },
}

/// Syncs what `what` names, and stops at the first sync that fails with that sync's path.
pub(crate) fn sync(what: Durable<'_>) -> Result<(), FormatError> {
    match what {
        Durable::File { path, handle } => one(path, handle),
        Durable::Directories { from, upto } => {
            debug_assert!(
                from.starts_with(upto),
                "expected {from:?} at or below {upto:?}"
            );
            for dir in from.ancestors().take_while(|dir| dir.starts_with(upto)) {
                one(dir, None)?;
            }
            Ok(())
        }
    }
}

/// The deepest directory on the path to `dir`, `dir` among them, that stands now: an attempt
/// notes it at its start, and syncs each level up to it, so that the name of each directory it
/// creates on the way to `dir` is durable. The name of the directory noted is the caller's.
pub(crate) fn stood(dir: &Path) -> PathBuf {
    dir.ancestors()
        .find(|at| at.is_dir())
        .unwrap_or(Path::new("/"))
        .to_path_buf()
}

/// The runtime's one call of `sync_all`.
fn one(path: &Path, handle: Option<&File>) -> Result<(), FormatError> {
    #[cfg(test)]
    if let Some(error) = recorder::note(path) {
        return Err(FormatError::io(path, error));
    }
    match handle {
        Some(file) => file.sync_all(),
        None => File::open(path).and_then(|file| file.sync_all()),
    }
    .map_err(|error| FormatError::io(path, error))
}

/// The stand-in for the sync in the crate's own tests: set by a test for its thread, it notes
/// each call's path, with whether a name the test watches stands at the call, and fails the call
/// the test chooses in place of syncing it. A thread with no recorder syncs as the runtime does.
#[cfg(test)]
pub(crate) mod recorder {
    use std::cell::RefCell;
    use std::io;
    use std::path::{Path, PathBuf};

    /// One call of the helper: the path it syncs, and whether the watched name stood at it.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub(crate) struct Call {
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
    }

    /// Sets a new recorder for this thread. It fails the call of index `fail`, counted from 0,
    /// with `EIO`, and notes for each call whether `watched` stands, read with no link followed.
    pub(crate) fn start(fail: Option<usize>, watched: Option<&Path>) {
        let recorder = Recorder {
            calls: Vec::new(),
            fail,
            watched: watched.map(Path::to_path_buf),
        };
        RECORDER.with(|cell| *cell.borrow_mut() = Some(recorder));
    }

    /// Ends this thread's recorder and returns its calls in their order.
    pub(crate) fn take() -> Vec<Call> {
        RECORDER
            .with(|cell| cell.borrow_mut().take())
            .map(|recorder| recorder.calls)
            .unwrap_or_default()
    }

    /// Notes a call of the helper at `path`, and returns the error it is to fail with.
    pub(super) fn note(path: &Path) -> Option<io::Error> {
        RECORDER.with(|cell| {
            let mut cell = cell.borrow_mut();
            let recorder = cell.as_mut()?;
            let stands = recorder
                .watched
                .as_deref()
                .is_some_and(|name| name.symlink_metadata().is_ok());
            let index = recorder.calls.len();
            recorder.calls.push(Call {
                path: path.to_path_buf(),
                stands,
            });
            (recorder.fail == Some(index)).then(|| rustix::io::Errno::IO.into())
        })
    }
}
