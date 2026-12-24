//! The hold of a result's path: one file, `holds/<the result's file name>` beside the result,
//! whose one line is the id of the request whose update holds the path, and no name of the
//! engine's. An update takes it ahead of its laying, its application and its reply, by the
//! writer's once-only publication, so that of two takers one links. The update that owns the
//! hold removes it with [`release`]. The workflow's state stays the engine's: `request` reads the
//! hold and asks the engine whether the update that the hold names is open.

use super::durable::sync_upward;
use super::format::{check_id, FormatError};
use super::request::{Request, MAX_NAME_BYTES};
use super::result::{publish_once, replace_in, sync_directory};
use std::fs::{self, File, TryLockError};
use std::io::{ErrorKind, Read};
use std::path::Path;

/// What stands at a hold's path.
#[derive(Debug, PartialEq, Eq)]
pub enum Hold {
    /// Nothing: the path is free.
    Free,
    /// The hold of the request of this id.
    Of(String),
    /// An entry that reads as no hold: no regular file, a file that cannot be read, or one whose
    /// bytes are no id and a line's end.
    Unread,
}

/// The most bytes of a hold: a line of an id of the most bytes a request's id holds, and its end.
/// [`Hold::read`] reads one more, so that a longer file reads as no hold.
const LINE_BYTES: u64 = MAX_NAME_BYTES as u64 + 1;

impl Hold {
    /// Reads the hold at `path`, with no link followed at the look and a bound on the read.
    pub fn read(path: &Path) -> Hold {
        Hold::look(path).unwrap_or(Hold::Unread)
    }

    /// [`Hold::read`], with a look or a read that the system fails handed on as the error it is.
    fn look(path: &Path) -> std::io::Result<Hold> {
        match fs::symlink_metadata(path) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Hold::Free),
            Ok(entry) if entry.is_file() => {}
            entry => return entry.map(|_| Hold::Unread),
        }
        let mut line = String::new();
        let read =
            File::open(path).and_then(|file| file.take(LINE_BYTES + 1).read_to_string(&mut line));
        Ok(match read {
            Err(error) if error.kind() == ErrorKind::NotFound => Hold::Free,
            // Bytes that are no text are no hold, and no failure of the system.
            Err(error) if error.kind() != ErrorKind::InvalidData => return Err(error),
            Ok(bytes) if bytes as u64 <= LINE_BYTES => match line.strip_suffix('\n') {
                Some(id) if check_id("id", id).is_ok() => Hold::Of(id.to_owned()),
                _ => Hold::Unread,
            },
            _ => Hold::Unread,
        })
    }
}

/// Takes the hold of `request`'s result path for its id. It makes `holds` beside the result where
/// it is missing and syncs the result's directory and each above it for as long as the worker can
/// make a name there, by [`sync_upward`], whatever stood ahead of the call and also where the
/// request's own line stands, so that behind every link of a hold the name `holds` is durable,
/// and with it each directory on the way that an earlier call or attempt made; it then
/// publishes the line by the writer's once-only publication: of two takers one links, and the
/// other reads what stands. `Ok(true)` where this call's link made the hold, and `Ok(false)`
/// where the hold already held a line equal to the request's line;
/// [`FormatError::Stands`] where another entry stands there, which stays.
/// The directories it makes take the request's directory mode, by [`Request::make`], which
/// refuses a mode short of owner `rwx` ahead of the first of them, and the hold its file mode, as
/// [`Request::modes_in`] gives them at each call.
/// Another request's id read there is that refusal ahead of every directory's making and sync.
pub(crate) fn take(request: &Request) -> Result<bool, FormatError> {
    let path = request.hold();
    let line = format!("{}\n", request.id());
    let holds = path.parent().unwrap_or(Path::new("/"));
    if matches!(Hold::read(&path), Hold::Of(id) if id != request.id()) {
        return Err(FormatError::stands(&path));
    }
    request.make(holds)?;
    sync_upward(request.beside())?;
    let (file, _) = request.modes_in(holds);
    publish_once(&path, &line, file, &|bytes| bytes == line.as_bytes())
}

/// A turn at a directory: the handle that holds its lock, which the end of the value gives up on
/// every path. The lock belongs to the open file, and a child that another thread starts holds a
/// copy of each descriptor until it runs its own program, so a close alone can leave the lock
/// standing: the turn unlocks ahead of the close. As with the close, a failure of the unlock is
/// dropped.
pub(crate) struct Turn(pub(crate) File);

impl Drop for Turn {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// The turn at `path`, `request`'s hold, where its line is the request's own: the lock of `holds`,
/// under which a renewal and a release each look and act, so that neither acts on the hold of a
/// later request, which links its own only once the path is free. A look that fails is an error,
/// and so is a lock that another holds or whose call fails: the call does not wait, since the
/// activity's thread holds one of the worker's slots and no timeout would end the wait.
fn own_turn(request: &Request, path: &Path) -> Result<Option<Turn>, FormatError> {
    let io = |error| FormatError::io(path, error);
    let own = || Hold::look(path).map(|held| held == Hold::Of(request.id().to_owned()));
    if !own().map_err(io)? {
        return Ok(None);
    }
    let holds = File::open(path.parent().unwrap_or(Path::new("/"))).map_err(io)?;
    holds.try_lock().map_err(|error| match error {
        TryLockError::Error(error) => io(error),
        held => io(std::io::Error::new(ErrorKind::WouldBlock, held)),
    })?;
    let turn = Turn(holds);
    Ok(own().map_err(io)?.then_some(turn))
}

/// Whether `error` is the refusal of [`own_turn`] by a lock that another holds, and no other error
/// of a renewal or a release: behind it the call acted on nothing.
pub(crate) fn turn_is_held(error: &FormatError) -> bool {
    let held = |source: &std::io::Error| source.get_ref().is_some_and(|e| e.is::<TryLockError>());
    matches!(error, FormatError::Io { source, .. } if held(source))
}

/// Writes the line of `request`'s hold again where its own stands, in a staged file renamed over
/// it, and syncs both: a sync behind one that failed says nothing of what that one lost. The
/// staged file's sync comes ahead of the turn, so it refuses no release; a hold that went by then
/// is an error that time can cure, so that the try behind it takes what stands, and so is a lock
/// that another holds. Behind each the staged file goes, and what stands at the path stays.
pub(crate) fn renew(request: &Request) -> Result<(), FormatError> {
    let path = request.hold();
    let fail = |error| FormatError::io(&path, error);
    if Hold::look(&path).map_err(fail)? != Hold::Of(request.id().to_owned()) {
        return Ok(());
    }
    let line = format!("{}\n", request.id());
    let holds = path.parent().unwrap_or(Path::new("/"));
    replace_in(&path, &line, request.modes_in(holds).0, || {
        let went = || fail(std::io::Error::new(ErrorKind::NotFound, "the hold went"));
        own_turn(request, &path)?.ok_or_else(went)
    })
}

/// Removes the hold of `request`'s result path where its line is the request's own, then syncs
/// the directory that held it; another entry, and a path that is free, stay as they are.
/// A look at the hold that the system fails is its error, and so is a lock of `holds` that another
/// holds, with nothing removed, so no reply ends over its own hold.
pub(crate) fn release(request: &Request) -> Result<(), FormatError> {
    let path = request.hold();
    let Some(turn) = own_turn(request, &path)? else {
        return Ok(());
    };
    match fs::remove_file(&path) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        removed => removed.map_err(|error| FormatError::io(&path, error)),
    }?;
    drop(turn);
    sync_directory(&path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::{child, recorder};
    use std::path::PathBuf;
    use std::sync::{Arc, Barrier};
    use std::time::{Duration, Instant};

    /// A new directory of its own under the system's temporary directory.
    fn unit_dir(name: &str) -> PathBuf {
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        (0..)
            .map(|n| {
                base.join(format!(
                    "factory-runtime-hold-{}-{name}-{n}",
                    std::process::id()
                ))
            })
            .find(|dir| match fs::create_dir(dir) {
                Ok(()) => true,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => false,
                Err(error) => panic!("create {}: {error}", dir.display()),
            })
            .unwrap()
    }

    /// A request of the id `id` read from a file in a directory of its own under `dir`, whose
    /// result is `result.json` in `dir`: the requests of two ids name one result's path from two
    /// directories.
    fn request(dir: &Path, id: &str) -> Request {
        let file = dir.join(id).join("request.json");
        fs::create_dir(dir.join(id)).unwrap();
        let text = format!(
            r#"{{"version": 0, "id": "{id}", "scope": "reports", "responsibility": "board",
            "target": "board", "change": "Add a row",
            "owner": "ada", "successor": "lin", "duty_deadline_seconds": 5,
            "deadline_seconds": 30, "result": "../result.json"}}"#
        );
        fs::write(&file, text).unwrap();
        Request::read(&file).unwrap()
    }

    /// Of two requests on one result path, the one that takes the hold first holds it, in each
    /// order: the second's take is refused and leaves the first's line, an equal take passes,
    /// and the release of the second leaves the first's hold. Rejects a take that settles any line
    /// that stands, one that writes its line over another's, and a hold laid beside the request's
    /// file, under which two files in two directories that name one result's path take two holds.
    #[test]
    fn a_take_by_one_line_then_another_refuses_the_second_in_both_orders() {
        let dir = unit_dir("order");
        let (north, south) = (request(&dir, "update-north"), request(&dir, "update-south"));
        let mut ends = Vec::new();
        for (first, second) in [(&north, &south), (&south, &north)] {
            let taken = take(first).map_err(|e| e.to_string());
            let refused = take(second);
            let again = take(first).map_err(|e| e.to_string());
            release(second).unwrap();
            let stands = Hold::read(&first.hold());
            // The turn ends with the last descriptor of its lock, and a child that another test
            // starts holds a copy of each until it runs its program: a refusal by a held turn
            // alone is tried again, for about a second, as the worker does.
            let until = Instant::now() + Duration::from_secs(1);
            let mut released = release(first);
            while released.as_ref().is_err_and(turn_is_held) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(1));
                released = release(first);
            }
            released.unwrap();
            let freed = Hold::read(&first.hold());
            ends.push((taken, refused, again, stands, freed));
        }
        fs::remove_dir_all(&dir).unwrap();
        for ((taken, refused, again, stands, freed), first) in
            ends.into_iter().zip(["update-north", "update-south"])
        {
            assert_eq!((taken, again), (Ok(true), Ok(false)));
            assert!(
                matches!(refused, Err(FormatError::Stands { .. })),
                "{refused:?}"
            );
            assert_eq!(stands, Hold::Of(first.to_owned()));
            assert_eq!(freed, Hold::Free);
        }
    }

    /// 16 threads of 16 ids, released together by a barrier, take one name: exactly one links
    /// and holds it, and the other 15 are refused. Rejects a take that writes its line in place,
    /// under which more than one passes.
    #[test]
    fn sixteen_takers_released_together_link_one_name() {
        let dir = unit_dir("sixteen");
        let barrier = Arc::new(Barrier::new(16));
        let takers: Vec<_> = (0..16)
            .map(|n| {
                let (barrier, request) = (barrier.clone(), request(&dir, &format!("taker-{n}")));
                std::thread::spawn(move || {
                    barrier.wait();
                    take(&request).map(|linked| (linked, request.id().to_owned()))
                })
            })
            .collect();
        let (mut linked, mut refused) = (Vec::new(), 0);
        for taker in takers {
            match taker.join().unwrap() {
                Ok((true, id)) => linked.push(id),
                Ok((false, id)) => panic!("{id} passed with no link of its own"),
                Err(FormatError::Stands { .. }) => refused += 1,
                Err(other) => panic!("a taker failed for another cause: {other}"),
            }
        }
        let stands = Hold::read(&dir.join("holds/result.json"));
        fs::remove_dir_all(&dir).unwrap();
        let [winner] = linked.as_slice() else {
            panic!("not one taker linked: {linked:?}");
        };
        assert_eq!(refused, 15);
        assert_eq!(stands, Hold::Of(winner.clone()));
    }

    /// The syncs around a hold: a take syncs the result's directory ahead of its link, also where
    /// `holds` stands already, as behind a release, and where that sync fails it links nothing;
    /// it syncs the hold's content through the handle that wrote it, ahead of the link, as the
    /// once-only publication does; a release syncs `holds` behind its removal. Rejects a take
    /// that syncs no directory, one that passes the sync over where `holds` stands, behind which
    /// the name `holds` is not durable under a hold that is linked, one that writes its line in
    /// place at the hold's name, and a release with no sync.
    #[test]
    fn a_take_syncs_the_results_directory_ahead_of_its_link_and_a_release_behind_its_removal() {
        let dir = unit_dir("syncs");
        let request = request(&dir, "update-7");
        let (hold, beside) = (request.hold(), dir.canonicalize().unwrap());
        recorder::start(None, Some(&hold));
        let taken = take(&request).map_err(|e| e.to_string());
        let calls = recorder::take();
        let ahead = calls
            .iter()
            .position(|call| call.path == beside && !call.stands);
        let staged = calls.iter().any(|call| call.held && !call.stands);
        recorder::start(None, Some(&hold));
        release(&request).unwrap();
        let freed = recorder::take();
        recorder::start(ahead, Some(&hold));
        let failed = take(&request);
        recorder::take();
        let unlinked = Hold::read(&hold);
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(taken, Ok(true));
        assert!(
            ahead.is_some(),
            "no sync of the result's directory ahead of the link"
        );
        assert!(
            staged,
            "no sync of the hold's content through its writer's handle ahead of the link"
        );
        let holds = hold.parent().unwrap();
        assert!(
            freed.iter().any(|call| call.path == holds && !call.stands),
            "no sync of holds behind the hold's removal"
        );
        assert!(
            matches!(&failed, Err(FormatError::Io { path, .. }) if *path == beside),
            "a take where holds stands passed the sync of the result's directory over: {failed:?}"
        );
        assert_eq!(
            unlinked,
            Hold::Free,
            "a hold was linked behind a failed sync"
        );
    }

    /// A renewal of A's line leaves what came to stand behind its look: at the sync of its staged
    /// line another thread releases A's hold, as A's reply does, and in the second row takes the
    /// path for B. The renewal holds neither back at that sync and fails, the free path stays
    /// free and B's line stands, also behind a renewal that finds it; a hold that cannot be read
    /// is the renewal's error. Rejects a rename over whatever stands by then, a sync under the
    /// lock, at which a reply's release fails, a renewal that frees A's taker to link its hold
    /// anew, and a failed read taken for no hold of A's.
    #[test]
    fn a_renewal_leaves_a_later_requests_hold_and_fails_where_it_cannot_read_its_own() {
        use std::os::unix::fs::PermissionsExt;
        for taken in [false, true] {
            let dir = unit_dir("renewal");
            let (north, south) = (request(&dir, "update-north"), request(&dir, "update-south"));
            take(&north).unwrap();
            let (freed, later) = (north.clone(), south.clone());
            let (sent, moving) = std::sync::mpsc::channel();
            recorder::start(None, None);
            recorder::on(0, move || {
                let moved = std::thread::spawn(move || {
                    release(&freed).unwrap();
                    taken.then(|| take(&later).unwrap());
                });
                std::thread::sleep(std::time::Duration::from_millis(200));
                sent.send((moved.is_finished(), moved)).unwrap();
            });
            let renewed = renew(&north);
            recorder::take();
            let (ahead, moved) = moving.recv().unwrap();
            moved.join().unwrap();
            let stands = Hold::read(&north.hold());
            let staged = fs::read_dir(dir.join("holds")).unwrap().count();
            let mut unread = true;
            if taken {
                renew(&north).unwrap();
                fs::set_permissions(south.hold(), fs::Permissions::from_mode(0o000)).unwrap();
                unread = fs::read(south.hold()).is_ok() || renew(&south).is_err();
            }
            fs::remove_dir_all(&dir).unwrap();
            let due = match taken {
                true => Hold::Of("update-south".to_owned()),
                false => Hold::Free,
            };
            assert_eq!((stands, staged), (due, usize::from(taken)));
            assert!(ahead, "a release waited for the renewal's sync");
            assert!(renewed.is_err(), "a renewal of a hold that went passed");
            assert!(unread, "a failed read passed for none");
        }
    }

    /// While another holds the lock of `holds`, a release and a renewal each end at once with an
    /// error of the hold's path that says the lock is held, and act on nothing: the hold stays
    /// the file it was, with no staged one beside it. Rejects a call that waits for the lock,
    /// which would keep its activity's slot, one that acts without it, and a refusal told as a
    /// release that was made, behind which a reply ends over its hold.
    #[test]
    fn a_release_and_a_renewal_fail_at_once_where_the_lock_is_held() {
        use std::os::unix::fs::MetadataExt;
        for act in [release, renew] {
            let dir = unit_dir("held");
            let north = request(&dir, "update-north");
            take(&north).unwrap();
            let held = north.hold();
            let stood = fs::metadata(&held).unwrap().ino();
            let turn = File::open(dir.join("holds")).unwrap();
            turn.lock().unwrap();
            let (sent, ended) = std::sync::mpsc::channel();
            let acting = std::thread::spawn(move || sent.send(act(&north)).unwrap());
            // A call that waits is let go behind this wait, so that the case ends.
            let ended = ended.recv_timeout(std::time::Duration::from_secs(10));
            turn.unlock().unwrap();
            acting.join().unwrap();
            let stands = (Hold::read(&held), fs::metadata(&held).map(|m| m.ino()).ok());
            let beside = fs::read_dir(dir.join("holds")).unwrap().count();
            fs::remove_dir_all(&dir).unwrap();
            let refused = ended.expect("it waited for the lock");
            assert!(
                matches!(&refused, Err(FormatError::Io { path, source })
                    if *path == held && source.kind() == ErrorKind::WouldBlock)
                    && refused.as_ref().is_err_and(turn_is_held),
                "{refused:?}"
            );
            assert_eq!(stands, (Hold::Of("update-north".to_owned()), Some(stood)));
            assert_eq!(beside, 1, "a staged file stayed");
        }
    }

    /// The turn of a release and of a renewal ends while a second handle of its open file lives,
    /// as a child that another thread starts holds one until it runs its own program: the release
    /// behind it takes the lock at once and frees the hold. Rejects a turn that ends by its
    /// descriptor's close alone, whose lock stands for as long as the second handle lives.
    #[test]
    fn a_turn_ends_where_a_second_handle_of_it_lives() {
        let dir = unit_dir("second-handle");
        let north = request(&dir, "update-north");
        take(&north).unwrap();
        let turn = own_turn(&north, &north.hold()).unwrap().unwrap();
        let second = turn.0.try_clone().unwrap();
        let held = release(&north);
        drop(turn);
        let released = release(&north).map_err(|e| e.to_string());
        let stands = Hold::read(&north.hold());
        drop(second);
        fs::remove_dir_all(&dir).unwrap();
        assert!(
            held.is_err_and(|e| turn_is_held(&e)),
            "the turn held nothing"
        );
        assert_eq!((released, stands), (Ok(()), Hold::Free));
    }

    /// A's releases, then A's renewals, race a thread that hands the path from A to B and back,
    /// over and over: it frees A's hold under the lock and links B's once the path is free, as a
    /// release and a later take do, waits a varied moment between the two links, and finds B's
    /// line each time it frees B's. Rejects a call with no second look under the lock, whose first
    /// look saw A's line and which then removes B's hold or writes A's line over it.
    #[test]
    fn a_release_and_a_renewal_act_on_what_stands_behind_the_lock() {
        use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
        // Each act with the sync behind its removal or its rename, which the recorder fails in
        // place of making it, and how often it runs.
        type Act = fn(&Request) -> Result<(), FormatError>;
        for (act, last, times) in [(release as Act, 0, 60_000), (renew as Act, 1, 1_000)] {
            let dir = unit_dir("turn");
            let (north, held) = (request(&dir, "update-north"), dir.join("holds/result.json"));
            let [a, b] = ["update-north", "update-south"].map(|id| {
                let line = dir.join(format!("{id}.line"));
                fs::write(&line, format!("{id}\n")).unwrap();
                line
            });
            fs::create_dir(dir.join("holds")).unwrap();
            let done = AtomicBool::new(false);
            let (handed, lost) = std::thread::scope(|scope| {
                let hands = scope.spawn(|| {
                    let holds = File::open(dir.join("holds")).unwrap();
                    let free = || {
                        holds.lock().unwrap();
                        let stood = Hold::read(&held);
                        let _ = fs::remove_file(&held);
                        holds.unlock().unwrap();
                        stood
                    };
                    let (mut handed, mut lost) = (0, 0);
                    while !done.load(SeqCst) {
                        let mut stood = fs::hard_link(&a, &held).is_ok();
                        (0..handed % 16 * 100).for_each(|_| std::hint::spin_loop());
                        free();
                        stood &= fs::hard_link(&b, &held).is_ok();
                        stood &= free() == Hold::Of("update-south".to_owned());
                        handed += 1;
                        lost += usize::from(!stood);
                    }
                    (handed, lost)
                });
                for _ in 0..times {
                    recorder::start(Some(last), None);
                    let _ = act(&north);
                    recorder::take();
                }
                done.store(true, SeqCst);
                hands.join().unwrap()
            });
            fs::remove_dir_all(&dir).unwrap();
            assert_eq!(lost, 0, "of {handed} holds of B's, this many were lost");
        }
    }

    /// A hold reads as the id of its one line, also an id of the 200 bytes that a request's id
    /// may hold; a line with no end, an id of another form, two lines, a directory, a name under
    /// a regular file and a line of an id of over 200 bytes read as no hold. Rejects a bound one
    /// byte short, under which the hold of the longest id reads as no hold, so that its own
    /// update's reply leaves it standing, a first line read as the hold whatever follows it, and
    /// a failed lookup read as a free path, under which `request` starts an update where a
    /// regular file stands at `holds`.
    #[test]
    fn a_hold_reads_as_one_id_and_its_end() {
        let dir = unit_dir("read");
        let read = |bytes: &str| {
            let path = dir.join("hold");
            fs::write(&path, bytes).unwrap();
            Hold::read(&path)
        };
        let (longest, long) = ("x".repeat(200), format!("{}\n", "x".repeat(201)));
        let most = read(&format!("{longest}\n"));
        let lines = [
            "update-7\n",
            "update-7",
            "../update-7\n",
            "update-7\nupdate-8\n",
            &long,
        ];
        let read = lines.map(read);
        let directory = Hold::read(&dir);
        let under = Hold::read(&dir.join("hold/result.json"));
        let free = Hold::read(&dir.join("none"));
        fs::remove_dir_all(&dir).unwrap();
        let unread = [Hold::Unread, Hold::Unread, Hold::Unread, Hold::Unread];
        assert_eq!(read[0], Hold::Of("update-7".into()));
        assert_eq!(most, Hold::Of(longest));
        assert_eq!(read[1..], unread);
        assert_eq!(
            (directory, under, free),
            (Hold::Unread, Hold::Unread, Hold::Free)
        );
    }

    /// Under umasks 0200, 0100 and 0400, each in a child of its own, a take refuses the directory
    /// mode that the request at 600 gives, 500, 600 and 300, ahead of the first directory it would
    /// make, once where the result's directory `x/y` is missing and once where it stands: the
    /// diagnostic names `holds`, the mode, the owner bit it lacks and the thread's umask, each
    /// written by hand, and neither `x` nor `holds` comes to stand (issue #124, decision 8). Where
    /// `holds` stands, the take makes no directory and links its hold; at 0400 the hold's own file
    /// mode, 200, is refused at its path. Rejects a create with no check, which leaves a directory
    /// the worker cannot use and ends with the bare `PermissionDenied`; a check of the result's
    /// directory alone, which makes `holds` where that directory stands; and a check that also
    /// runs where `holds` stands.
    #[test]
    fn a_take_refuses_a_directory_mode_short_of_an_owner_bit_ahead_of_its_first_directory() {
        use std::os::unix::fs::PermissionsExt;
        let sides = ["missing", "standing", "held"];
        let owners = || fs::Permissions::from_mode(0o600);
        if let Some(root) = child::root() {
            let root = Path::new(&root);
            let found = sides.map(|side| {
                let request = Request::read(&root.join(side).join("request.json")).unwrap();
                let end = take(&request).map_or_else(|e| e.to_string(), |new| format!("{new}"));
                let stands = ["x", "x/y/holds"].map(|dir| root.join(side).join(dir).exists());
                format!("{end}; x and holds stand: {stands:?}")
            });
            fs::write(root.join("found"), found.join("\n")).unwrap();
            // Its owner reads it: umask 0400 leaves a new file at 266.
            fs::set_permissions(root.join("found"), owners()).unwrap();
            return;
        }
        let name =
            "a_take_refuses_a_directory_mode_short_of_an_owner_bit_ahead_of_its_first_directory";
        for (umask, dirs, lacks) in [
            ("0200", "0500", "0200"),
            ("0100", "0600", "0100"),
            ("0400", "0300", "0400"),
        ] {
            let root = unit_dir("owner-bits");
            // The request files stand ahead of the child, which at umask 0400 could not read a
            // file it made.
            for side in sides {
                request(&root, side);
                let file = root.join(side).join("request.json");
                let text = fs::read_to_string(&file).unwrap();
                fs::write(&file, text.replace("../result.json", "x/y/result.json")).unwrap();
                fs::set_permissions(&file, owners()).unwrap();
            }
            fs::create_dir_all(root.join("standing/x/y")).unwrap();
            fs::create_dir_all(root.join("held/x/y/holds")).unwrap();
            let child = child::run(module_path!(), name, umask, &root);
            let found = fs::read_to_string(root.join("found"));
            fs::remove_dir_all(&root).unwrap();
            assert!(child::ran_once(&child), "{umask}: {child:?}");
            let refused = |place: &str, mode: &str, lacks: &str| {
                format!(
                    "{}: refused ahead of its creation: the mode {mode} lacks the owner bits \
                     {lacks} under the creating thread's umask {umask}",
                    root.join(place).display()
                )
            };
            let held = match umask {
                "0400" => refused("held/x/y/holds/result.json", "0200", "0400"),
                _ => "true".into(),
            };
            let expected = [
                refused("missing/x/y/holds", dirs, lacks) + "; x and holds stand: [false, false]",
                refused("standing/x/y/holds", dirs, lacks) + "; x and holds stand: [true, false]",
                held + "; x and holds stand: [true, true]",
            ];
            assert_eq!(found.unwrap(), expected.join("\n"), "{umask}");
        }
    }
}
