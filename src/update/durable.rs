//! Every sync of the runtime: one helper, [`sync`], and the model it holds to.
//!
//! The model is the least that `fsync(2)` promises. A file's content is durable once that file
//! was synced, and a name once the directory that holds it was synced behind the name's creation.
//! A sync that returned 0 is taken as kept. A sync that fails ends its caller with an error that
//! names the path: the caller tries no later sync of that call, and the helper repeats no sync
//! in place. The standard library's `sync_all`, which the helper calls, repeats in place a sync
//! that a signal interrupted (`EINTR`), and only that one.

use super::format::FormatError;
use rustix::fs::{accessat, Access, AtFlags, CWD};
use rustix::io::Errno;
use std::fmt;
use std::fs::File;
use std::io::{self, ErrorKind};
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
    /// A `from` that does not lie at or below `upto`, as spelled, is refused with no sync.
    Directories { from: &'a Path, upto: &'a Path },
}

/// Syncs what `what` names, and stops at the first sync that fails with that sync's path.
pub(crate) fn sync(what: Durable<'_>) -> Result<(), FormatError> {
    match what {
        Durable::File { path, handle } => sync_one(path, handle),
        Durable::Directories { from, upto } => {
            if !from.starts_with(upto) {
                let problem = format!("expected a directory at or below {}", upto.display());
                let refused = io::Error::new(ErrorKind::InvalidInput, problem);
                return Err(FormatError::io(from, refused));
            }
            for dir in from.ancestors().take_while(|dir| dir.starts_with(upto)) {
                sync_one(dir, None)?;
            }
            Ok(())
        }
    }
}

/// Where [`sync_upward`] ended: `top`, the topmost directory it synced, and `barred`, the one above
/// it, in which the worker can make no name; none where `top` is the path's root. It displays as
/// the attempt's log states it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Walked {
    pub top: PathBuf,
    pub barred: Option<PathBuf>,
}

impl fmt::Display for Walked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let top = self.top.display();
        match &self.barred {
            Some(barred) => write!(
                f,
                "{top}; {} takes no name from the worker",
                barred.display()
            ),
            None => write!(f, "{top}, the path's root"),
        }
    }
}

/// Syncs the directory `from`, which holds a name the caller relies on, then each directory above
/// it for as long as the worker can make a name in that directory: whatever stood ahead of the
/// call, a name that the runtime made lies in such a directory, so the walk also makes durable what
/// an earlier call or attempt left unsynced. The names above where it ends are another party's. It
/// goes up from the directory that `from` leads to, with each link and `..` resolved, since the
/// words of a path can name a directory that does not lie above. It stops at the first sync that
/// fails, an open that is refused among them, with that sync's path.
pub(crate) fn sync_upward(from: &Path) -> Result<Walked, FormatError> {
    let from = &from
        .canonicalize()
        .map_err(|error| FormatError::io(from, error))?;
    let mut top = from.as_path();
    loop {
        sync_one(top, None)?;
        match top.parent() {
            Some(above) if takes_a_name(above) => top = above,
            barred => {
                return Ok(Walked {
                    top: top.to_path_buf(),
                    barred: barred.map(Path::to_path_buf),
                })
            }
        }
    }
}

/// Whether the worker can make a name in `dir`, by the kernel's own check of the worker's effective
/// ids and capabilities for a write and a search there. It can make none where the kernel refuses
/// that by the directory's permissions (`EACCES`), a read-only file system (`EROFS`) or the
/// directory's immutable attribute (`EPERM`). Any other error is no answer, and so is an `EPERM`
/// behind which the bare question whether `dir` stands gets no answer either: a filter of system
/// calls gives `EPERM` to a call it does not know. `dir` then counts as one that takes a name, so
/// its sync is made or fails, and is never passed over.
fn takes_a_name(dir: &Path) -> bool {
    answered_as_taking(|what| accessat(CWD, dir, what, AtFlags::EACCESS))
}

/// [`takes_a_name`] by the kernel's answers to the questions that `asked` puts to it.
fn answered_as_taking(asked: impl Fn(Access) -> Result<(), Errno>) -> bool {
    match asked(Access::WRITE_OK | Access::EXEC_OK) {
        Err(Errno::ACCESS | Errno::ROFS) => false,
        Err(Errno::PERM) => !matches!(asked(Access::EXISTS), Ok(()) | Err(Errno::NOENT)),
        _ => true,
    }
}

/// The deepest directory on the path to `dir`, an absolute path, `dir` among them, that stands
/// now: a stage and a reply note it at their start and sync what they end on up to it, so that the
/// name of each directory they create on the way to `dir` is durable. What stood by then rests on
/// the walks of [`sync_upward`] that the update made ahead of them.
pub(crate) fn deepest_standing(dir: &Path) -> PathBuf {
    dir.ancestors()
        .find(|at| at.is_dir())
        .unwrap_or(Path::new("/"))
        .to_path_buf()
}

/// The runtime's one call of `sync_all`; in the crate's tests the recorder stands in for it. A
/// failed open of `path`, where the caller holds no handle, says that the open failed, and a
/// failed sync that the sync failed.
fn sync_one(path: &Path, handle: Option<&File>) -> Result<(), FormatError> {
    let synced = |file: &File| {
        #[cfg(test)]
        if let Some(error) = recorder::note(path, handle.is_some()) {
            return Err(error);
        }
        file.sync_all()
    };
    let failed = |what: &str, error: io::Error| {
        let failed = io::Error::new(error.kind(), format!("the {what} failed: {error}"));
        FormatError::io(path, failed)
    };
    let opened;
    let file = match handle {
        Some(file) => file,
        None => {
            opened = File::open(path).map_err(|error| failed("open for the sync", error))?;
            &opened
        }
    };
    synced(file).map_err(|error| failed("sync", error))
}

/// The stand-in for the sync in the crate's own tests: set by a test for its thread, it notes
/// each call's path, with whether the caller handed its own handle and whether a name the test
/// watches stands at the call, and fails the call the test chooses in place of syncing it. A
/// thread with no recorder syncs as the runtime does.
#[cfg(test)]
pub(crate) mod recorder {
    use std::cell::RefCell;
    use std::io;
    use std::path::{Path, PathBuf};

    /// One call of the helper: the path it syncs, whether the caller handed the handle that
    /// wrote or read the file, and whether the watched name stood at it.
    pub(crate) struct Call {
        pub path: PathBuf,
        pub held: bool,
        pub stands: bool,
    }

    struct Recorder {
        calls: Vec<Call>,
        fail: Option<usize>,
        watched: Option<PathBuf>,
        hook: Option<(usize, Box<dyn FnOnce()>)>,
    }

    thread_local! {
        static RECORDER: RefCell<Option<Recorder>> = const { RefCell::new(None) };
        static HOOK: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
    }

    /// Runs `hook` once on this thread, at the helper's next call and ahead of its sync.
    pub(crate) fn at_next_call(hook: impl FnOnce() + 'static) {
        HOOK.with(|cell| *cell.borrow_mut() = Some(Box::new(hook)));
    }

    /// Sets a new recorder for this thread. It fails the call of index `fail`, counted from 0,
    /// with `EIO`, and notes for each call whether `watched` stands, read with no link followed.
    pub(crate) fn start(fail: Option<usize>, watched: Option<&Path>) {
        let recorder = Recorder {
            calls: Vec::new(),
            fail,
            watched: watched.map(Path::to_path_buf),
            hook: None,
        };
        RECORDER.with(|cell| *cell.borrow_mut() = Some(recorder));
    }

    /// Runs `hook` at the call of index `at` of this thread's recorder, ahead of that call's
    /// end, so that a case places steps of its own between two steps of the code it calls.
    pub(crate) fn on(at: usize, hook: impl FnOnce() + 'static) {
        RECORDER.with(|cell| {
            if let Some(recorder) = cell.borrow_mut().as_mut() {
                recorder.hook = Some((at, Box::new(hook)));
            }
        });
    }

    /// Ends this thread's recorder and returns its calls in their order.
    pub(crate) fn take() -> Vec<Call> {
        RECORDER
            .with(|cell| cell.borrow_mut().take())
            .map(|recorder| recorder.calls)
            .unwrap_or_default()
    }

    /// How many calls this thread's recorder has noted so far; 0 with no recorder.
    pub(crate) fn noted() -> usize {
        RECORDER.with(|cell| cell.borrow().as_ref().map_or(0, |r| r.calls.len()))
    }

    /// Notes a call of the helper at `path`, `held` where the caller handed its handle, runs the
    /// hook set for the next call and then the one set for its index, and returns the error it is
    /// to fail with.
    pub(super) fn note(path: &Path, held: bool) -> Option<io::Error> {
        if let Some(hook) = HOOK.with(|cell| cell.borrow_mut().take()) {
            hook();
        }
        let (failed, hook) = RECORDER.with(|cell| {
            let mut cell = cell.borrow_mut();
            let recorder = cell.as_mut()?;
            let stands = recorder
                .watched
                .as_deref()
                .is_some_and(|name| name.symlink_metadata().is_ok());
            let index = recorder.calls.len();
            recorder.calls.push(Call {
                path: path.to_path_buf(),
                held,
                stands,
            });
            let hook = recorder.hook.take_if(|(at, _)| *at == index);
            Some((recorder.fail == Some(index), hook))
        })?;
        if let Some((_, hook)) = hook {
            hook();
        }
        failed.then(|| rustix::io::Errno::IO.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A walk whose `from` lies outside `upto` is refused, with `from` named and no sync tried.
    /// Rejects a walk that syncs nothing and returns `Ok`.
    #[test]
    fn a_walk_from_outside_its_top_is_refused_with_no_sync() {
        recorder::start(None, None);
        let (from, upto) = (Path::new("/a/b"), Path::new("/c"));
        let refused = sync(Durable::Directories { from, upto });
        assert!(recorder::take().is_empty(), "no sync was tried");
        assert!(
            matches!(&refused, Err(FormatError::Io { path, .. }) if path == from),
            "{refused:?}"
        );
    }

    /// A walk from the root syncs it and ends there, and the two ends of a walk read as the
    /// attempt's log states them, each written by hand. Rejects a walk that looks above the root.
    #[test]
    fn a_walk_ends_at_the_paths_root_and_says_so() {
        recorder::start(None, None);
        let walked = sync_upward(Path::new("/")).unwrap();
        assert_eq!(recorder::take().len(), 1);
        assert_eq!(walked.to_string(), "/, the path's root");
        let (top, barred) = ("/a/b".into(), Some("/a".into()));
        let barred = Walked { top, barred }.to_string();
        assert_eq!(barred, "/a/b; /a takes no name from the worker");
    }

    /// The kernel's two answers, the second to whether the directory stands, and what they say, each
    /// worked by hand from the rule: "no" by `EACCES`, by `EROFS`, and by an `EPERM` behind which
    /// that second question is answered, by "it stands" or by "it does not". Rejects a walk that
    /// ends below a directory for which no answer came: one that reads every `EPERM` as "no", and
    /// one that reads a second question that failed by another error as answered.
    #[test]
    fn a_directory_takes_no_name_only_where_the_kernel_answers_so() {
        let (stands, gone) = (Ok(()), Err(Errno::NOENT));
        let perm = Err(Errno::PERM);
        let cases = [
            (Ok(()), stands, true),
            (Err(Errno::ACCESS), stands, false),
            (Err(Errno::ROFS), stands, false),
            (perm, stands, false),
            (perm, gone, false),
            (perm, perm, true),
            (perm, Err(Errno::IO), true),
            (perm, Err(Errno::ACCESS), true),
            (perm, Err(Errno::NOTDIR), true),
            (Err(Errno::IO), stands, true),
        ];
        for (first, second, takes) in cases {
            let asked = |what| {
                if what == Access::EXISTS {
                    second
                } else {
                    first
                }
            };
            assert_eq!(answered_as_taking(asked), takes, "{first:?}, {second:?}");
        }
    }

    /// With no recorder on the thread the helper asks the kernel. Linux, the README's platform,
    /// refuses a sync of `/dev/null` with `EINVAL`, since that device has no sync of its own: the
    /// helper ends with an error that names the path, through a handle its caller holds and
    /// through one it opens. Rejects a helper that makes no sync call and one that drops the
    /// call's error; the order tests' own syncs are the calls that pass. What this claims: that
    /// the call is made and its failure kept; nothing of the disk behind a loss of power.
    #[test]
    fn a_sync_that_the_kernel_refuses_fails_with_its_path() {
        let null = Path::new("/dev/null");
        let held = File::open(null).unwrap();
        for handle in [None, Some(&held)] {
            let refused = sync(Durable::File { path: null, handle });
            let Err(FormatError::Io { path, source }) = &refused else {
                panic!("a handle held: {}: {refused:?}", handle.is_some());
            };
            assert_eq!(path, null);
            assert_eq!(source.kind(), ErrorKind::InvalidInput, "{source}");
            assert!(source.to_string().starts_with("the sync failed: "));
        }
    }

    /// A directory of its own under the system's temporary directory, made by a call that fails
    /// where the name stands, so that no case writes through a name another party laid (the
    /// panel's C33).
    fn own_dir(name: &str) -> PathBuf {
        for n in 0u64.. {
            let dir = std::env::temp_dir().join(format!(
                "factory-runtime-durable-{}-{name}-{n}",
                std::process::id()
            ));
            match std::fs::create_dir(&dir) {
                Ok(()) => return dir,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => panic!("create {}: {error}", dir.display()),
            }
        }
        unreachable!("a free name")
    }

    /// The helper syncs through the handle its caller holds: a handle of `/dev/null`, which the
    /// kernel refuses to sync, with a regular file's path fails and names that path, and a
    /// regular file's handle with the path `/dev/null` passes. Rejects a helper that opens the
    /// path again in place of the handle it was given (issue #70, C7 and Y3).
    #[test]
    fn a_sync_goes_through_the_handle_the_caller_holds() {
        let dir = own_dir("handle");
        let (null, file) = (Path::new("/dev/null"), dir.join("file"));
        std::fs::write(&file, "text\n").unwrap();
        let held = File::open(null).unwrap();
        let refused = sync(Durable::File {
            path: &file,
            handle: Some(&held),
        });
        let synced = sync(Durable::File {
            path: null,
            handle: Some(&File::open(&file).unwrap()),
        });
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(
            matches!(&refused, Err(FormatError::Io { path, .. }) if *path == file),
            "{refused:?}"
        );
        assert!(synced.is_ok(), "{synced:?}");
    }

    /// A sync of a path that does not stand, with no handle held, fails at the open, and the
    /// error says so and names the path. Rejects an error that names a failed open as a failed
    /// sync (issue #70, Y2).
    #[test]
    fn a_sync_of_a_path_that_does_not_stand_names_the_open() {
        let dir = own_dir("missing");
        let missing = dir.join("missing/file");
        let failed = sync(Durable::File {
            path: &missing,
            handle: None,
        });
        std::fs::remove_dir(&dir).unwrap();
        let Err(FormatError::Io { path, source }) = &failed else {
            panic!("{failed:?}");
        };
        assert_eq!(path, &missing);
        assert_eq!(source.kind(), ErrorKind::NotFound, "{source}");
        assert!(
            source
                .to_string()
                .starts_with("the open for the sync failed: "),
            "{source}"
        );
    }

    /// Every sync of the runtime goes through this helper: the tree's `src/` names `sync_all`
    /// once outside comments and texts, in this module's one call, and names no `sync_data` and
    /// no system call of the sync, `fsync`, `fdatasync` or `syncfs`. Rejects a second call
    /// anywhere in `src/`, also one made through the function's name handed on as a value, which
    /// this helper's recorder and its order tests would not see (issue #70, C20).
    #[test]
    fn one_call_of_sync_all_stands_under_src() {
        /// Whether `line` names `word` as code: not at the end of a text, and not as the head of
        /// a longer name, as this test's own name holds it.
        fn names(line: &str, word: &str) -> bool {
            let ends = |c: char| c == '"' || c == '_' || c.is_ascii_alphanumeric();
            let mut places = line.match_indices(word);
            places.any(|(at, _)| !line[at + word.len()..].starts_with(ends))
        }
        fn walk(dir: &Path, found: &mut Vec<(PathBuf, String)>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, found);
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    let code = text.lines().filter(|line| !line.trim().starts_with("//"));
                    for line in code {
                        let calls = ["sync_all", "sync_data", "fsync", "fdatasync", "syncfs"];
                        if calls.iter().any(|call| names(line, call)) {
                            found.push((path.clone(), line.trim().to_owned()));
                        }
                    }
                }
            }
        }
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = Vec::new();
        walk(&src, &mut found);
        let here = src.join("update/durable.rs");
        assert_eq!(found, [(here, format!("file.{}()", "sync_all"))]);
    }
}
