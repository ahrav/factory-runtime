//! The hold of a result's path: one file, `holds/<the result's file name>` beside the result,
//! whose one line is the id of the request whose update holds the path, and no name of the
//! engine's. An update takes it ahead of its laying, its application and its reply, by the
//! writer's once-only publication, so that of two takers one links. The update that owns the
//! hold removes it with [`release`]. The workflow's state stays the engine's: `request` reads the
//! hold and asks the engine whether the update that the hold names is open.

use super::durable::{deepest_standing, sync, Durable};
use super::format::{check_id, FormatError};
use super::request::{Request, MAX_NAME_BYTES};
use super::result::{publish_once, sync_directory};
use std::fs::{self, File};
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
        match fs::symlink_metadata(path) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Hold::Free,
            Ok(entry) if entry.is_file() => {}
            _ => return Hold::Unread,
        }
        let mut line = String::new();
        let read =
            File::open(path).and_then(|file| file.take(LINE_BYTES + 1).read_to_string(&mut line));
        match read {
            Err(error) if error.kind() == ErrorKind::NotFound => Hold::Free,
            Ok(bytes) if bytes as u64 <= LINE_BYTES => match line.strip_suffix('\n') {
                Some(id) if check_id("id", id).is_ok() => Hold::Of(id.to_owned()),
                _ => Hold::Unread,
            },
            _ => Hold::Unread,
        }
    }
}

/// Takes the hold of `request`'s result path for its id. Where the request's own line does not
/// stand there yet, it makes `holds` beside the result where it is missing and syncs each
/// directory from the result's up to the deepest that stood at the start, whether or not this
/// call made `holds`, so that behind every link of a hold the name `holds` is durable; it then
/// publishes the line by the writer's once-only publication: of two takers one links, and the
/// other reads what stands. `Ok(true)` where this call's link made the hold, and `Ok(false)`
/// where the hold already held a line equal to the request's line;
/// [`FormatError::Stands`] where another entry stands there, which stays.
pub(crate) fn take(request: &Request) -> Result<bool, FormatError> {
    let path = request.hold();
    let line = format!("{}\n", request.id());
    if Hold::read(&path) != Hold::Of(request.id().to_owned()) {
        let holds = path.parent().unwrap_or(Path::new("/"));
        let beside = request.beside();
        let stood = deepest_standing(beside);
        fs::create_dir_all(holds).map_err(|error| FormatError::io(holds, error))?;
        sync(Durable::Directories {
            from: beside,
            upto: &stood,
        })?;
    }
    publish_once(&path, &line, &|bytes| bytes == line.as_bytes())
}

/// Removes the hold of `request`'s result path where its line is the request's own, then syncs
/// the directory that held it; another entry, and a path that is free, stay as they are.
pub(crate) fn release(request: &Request) -> Result<(), FormatError> {
    let path = request.hold();
    if Hold::read(&path) != Hold::Of(request.id().to_owned()) {
        return Ok(());
    }
    match fs::remove_file(&path) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        removed => removed.map_err(|error| FormatError::io(&path, error)),
    }?;
    sync_directory(&path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::{Arc, Barrier};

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

    /// A request of the id `id` read from a file in `dir`, whose result is `result.json` there.
    fn request(dir: &Path, id: &str) -> Request {
        let file = dir.join(format!("{id}.json"));
        let text = format!(
            r#"{{"version": 0, "id": "{id}", "target": "board", "change": "Add a row",
            "owner": "ada", "successor": "lin", "duty_deadline_seconds": 5,
            "deadline_seconds": 30, "result": "result.json"}}"#
        );
        fs::write(&file, text).unwrap();
        Request::read(&file).unwrap()
    }

    /// Of two requests on one result path, the one that takes the hold first holds it, in each
    /// order: the second's take is refused and leaves the first's line, an equal take passes,
    /// and the release of the second leaves the first's hold. Rejects a take that settles any line
    /// that stands, and one that writes its line over another's.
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
            release(first).unwrap();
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

    /// A hold reads as the id of its one line; a line with no end, an id of another form, a
    /// directory and a line of an id of over 200 bytes read as no hold.
    #[test]
    fn a_hold_reads_as_one_id_and_its_end() {
        let dir = unit_dir("read");
        let read = |bytes: &str| {
            let path = dir.join("hold");
            fs::write(&path, bytes).unwrap();
            Hold::read(&path)
        };
        let long = format!("{}\n", "x".repeat(201));
        let read = ["update-7\n", "update-7", "../update-7\n", &long].map(read);
        let directory = Hold::read(&dir);
        let free = Hold::read(&dir.join("none"));
        fs::remove_dir_all(&dir).unwrap();
        let unread = [Hold::Unread, Hold::Unread, Hold::Unread];
        assert_eq!(read[0], Hold::Of("update-7".into()));
        assert_eq!(read[1..], unread);
        assert_eq!((directory, free), (Hold::Unread, Hold::Free));
    }
}
