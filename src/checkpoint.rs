//! A checkpoint of one duty: a directory of plain files that is read with no engine (the parent
//! specification's D1). `record.json` is the record's read-out byte for byte, `files/` holds a
//! copy of each file the record names, and `manifest.json` binds both by their lengths and their
//! SHA-256 digests. [`check`] holds a directory whole or refuses it, and [`next`] states the next
//! safe action of the record it holds.
//!
//! A checkpoint directory is the caller's to name, and is trusted as `docs/TRUST.md` states.
//! Its digests catch an accident and no party that can write the directory, and a checkpoint is
//! not signed.

use std::ffi::OsStr;
use std::fmt::Display;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;
use std::time::SystemTime;

use serde::Deserialize;

use crate::update::record::{self, shown, Event, Open, Record};
use crate::update::{refuse, rfc3339, Fields, FormatError};

/// The size of the pieces in which [`sha256`] reads.
const PIECE: usize = 64 * 1024;

/// The length of the bytes that `reader` gives, and their SHA-256 as 64 lower-case hex digits.
/// It reads them in pieces of a fixed size and holds one piece at a time, so its memory does not
/// grow with the length.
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
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    let digest = context.finish();
    let hex = digest.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    Ok((length, hex))
}

/// The length and the digest of `record.json`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Stated {
    bytes: u64,
    sha256: String,
}

/// The copy of one file the record names: the path as the record names it, and the copy's name
/// under `files/`, its length and its digest.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    path: String,
    copy: String,
    bytes: u64,
    sha256: String,
}

/// The manifest: one JSON object of `version` 0 with `record` and `files`, every field present
/// and none other.
struct Manifest {
    record: Stated,
    files: Vec<Entry>,
}

impl Manifest {
    fn parse(bytes: &[u8]) -> Result<Self, FormatError> {
        let mut fields = Fields::parse(bytes)?;
        let record: Stated = fields.require("record")?;
        let files: Vec<Entry> = fields.require("files")?;
        fields.finish()?;
        let one_name = |name: &str| !matches!(name, "" | "." | "..") && !name.contains(['/', '\0']);
        if let Some(entry) = files.iter().find(|entry| !one_name(&entry.copy)) {
            let problem = format!(
                "expected a copy that is one file name with no separator, found {:?}",
                entry.copy
            );
            return Err(refuse("files", problem));
        }
        Ok(Manifest { record, files })
    }
}

/// `path` and what is wrong with it, as one line: each control character of either shows escaped,
/// so a path's name and a file's text open no line in a refusal and reach no terminal as a control.
fn fault(path: &Path, problem: impl Display) -> String {
    shown(&format!("{}: {problem}", path.display()))
}

/// Refuses the bytes of `reader`, read from `path`, where their length or their digest is not
/// the `bytes` and the `stated` digest of the manifest.
fn held(path: &Path, reader: impl Read, bytes: u64, stated: &str) -> Result<(), String> {
    let (length, digest) = sha256(reader).map_err(|e| fault(path, e))?;
    if length != bytes {
        return Err(fault(
            path,
            format!("{length} bytes, where the manifest states {bytes}"),
        ));
    }
    if digest != stated {
        return Err(fault(
            path,
            "its SHA-256 is not the one the manifest states",
        ));
    }
    Ok(())
}

/// The length of the entry at `path`, whose kind is read with no link followed: a link, a named
/// pipe, a device, a socket or a directory is refused by name ahead of any open.
fn plain(path: &Path) -> Result<u64, String> {
    use std::os::unix::fs::FileTypeExt;
    let meta = fs::symlink_metadata(path).map_err(|e| fault(path, e))?;
    let kind = meta.file_type();
    let found = [
        (kind.is_symlink(), "a link"),
        (kind.is_fifo(), "a named pipe"),
        (kind.is_block_device() || kind.is_char_device(), "a device"),
        (kind.is_socket(), "a socket"),
        (kind.is_dir(), "a directory"),
    ];
    match found.iter().find(|(is, _)| *is) {
        Some((_, found)) => Err(fault(path, format!("expected a plain file, found {found}"))),
        None => Ok(meta.len()),
    }
}

/// The [`plain`] file at `path`, open where its length is the `bytes` the manifest states; the
/// read takes no more than `bytes` and one, so [`held`] refuses a file that grows under it.
fn bounded(path: &Path, bytes: u64) -> Result<io::Take<File>, String> {
    let length = plain(path)?;
    if length != bytes {
        let problem = format!("{length} bytes, where the manifest states {bytes}");
        return Err(fault(path, problem));
    }
    let file = File::open(path).map_err(|e| fault(path, e))?;
    Ok(file.take(bytes.saturating_add(1)))
}

/// Holds the checkpoint at `dir` whole (the parent's D2) and returns the record it holds. In
/// this order: the manifest reads; `record.json` has the length and the digest the manifest
/// states and reads in as a record; the paths the record names are the manifest's, each once
/// and in the record's order, compared as text; and each copy under `files/` has its entry's
/// length and digest. The refusal is one line that names the first file that fails.
/// Each file it reads is plain, and a length the manifest states is compared ahead of its read.
pub fn check(dir: &Path) -> Result<Record, String> {
    let manifest_path = dir.join("manifest.json");
    plain(&manifest_path)?;
    let bytes = fs::read(&manifest_path).map_err(|e| fault(&manifest_path, e))?;
    let manifest = Manifest::parse(&bytes).map_err(|e| fault(&manifest_path, e))?;
    let record_path = dir.join("record.json");
    let mut bytes = Vec::new();
    let read = bounded(&record_path, manifest.record.bytes)?.read_to_end(&mut bytes);
    read.map_err(|e| fault(&record_path, e))?;
    let stated = &manifest.record;
    held(&record_path, &bytes[..], stated.bytes, &stated.sha256)?;
    let text = String::from_utf8(bytes).map_err(|e| fault(&record_path, e))?;
    let record = Record::read_in(&text).map_err(|e| fault(&record_path, e))?;
    let files = record.files();
    // One comparison of paths, as text: one file under two spellings would pass by one entry.
    let spelled = files.iter().enumerate().find_map(|(n, a)| {
        let other = files[..n].iter().find(|b| *b == a)?;
        Some((other.display(), a.display()))
    });
    if let Some((a, b)) = spelled {
        let problem = format!("it names one file under two spellings, {a} and {b}");
        return Err(fault(&record_path, problem));
    }
    let named: Vec<&OsStr> = files.into_iter().map(Path::as_os_str).collect();
    let listed: Vec<&OsStr> = manifest.files.iter().map(|e| OsStr::new(&e.path)).collect();
    if let Some(path) = named.iter().find(|path| !listed.contains(path)) {
        let problem = "the record names it, and no entry of the manifest gives it";
        return Err(fault(Path::new(path), problem));
    }
    if let Some(path) = listed.iter().find(|path| !named.contains(path)) {
        let problem = format!(
            "an entry gives {}, which the record does not name",
            Path::new(path).display()
        );
        return Err(fault(&manifest_path, problem));
    }
    if named != listed {
        let problem = "the entries are not the record's paths once each in the record's order";
        return Err(fault(&manifest_path, problem));
    }
    for entry in &manifest.files {
        let copy = dir.join("files").join(&entry.copy);
        let file = bounded(&copy, entry.bytes)?;
        held(&copy, file, entry.bytes, &entry.sha256)?;
    }
    Ok(record)
}

/// The lines that `next` prints for the checkpoint at `dir` at the moment that `at` gives (the
/// parent's D6). It checks the set by [`check`] and refuses a record outside a safe pause by
/// [`record::safe_pause`]; only then does it read `at`, so a deadline that falls due during the
/// check counts, and it refuses a moment ahead of [`Record::last_moment`], naming both. It
/// takes each deadline that is due at `at` by the transition
/// function, the request's first, as a driver takes a timer whose due moment its task's time has
/// reached. Then it states the first item the record keeps open that is no timer: `answer` with
/// the holder's name and the authority version, `lay` with the name, the instruction's file and
/// the authority version it is laid under, `install` with the holder, the install's directory and
/// the version a due handoff took (issue 29),
/// or `reply` with the result's path and the failed stage; and `none` with the result's path
/// where nothing stays open. It refuses an open duty that keeps nothing but timers open. `none`
/// speaks of the read-out: where the reply spent its attempts,
/// the read-out holds no result, and the line says so and nothing of the disk. The line
/// `revision:` gives the target's revision, or that none was read, and one line `open:` follows
/// for each item the record keeps open, in the order of [`record::open`]. The record's texts in
/// these lines show each control character escaped, so a revision or a path opens no line.
pub fn next(dir: &Path, at: impl FnOnce() -> SystemTime) -> Result<String, String> {
    let refused = |problem: String| fault(&dir.join("record.json"), problem);
    let mut record = check(dir)?;
    record::safe_pause(&record).map_err(refused)?;
    let at = at();
    // `next` answers from the record as it stands, and not as it stood at an earlier moment.
    let last = record.last_moment();
    if at < last {
        let (at, last) = (rfc3339(at), rfc3339(last));
        let problem =
            format!("the moment {at} is ahead of {last}, the last moment it shows reached");
        return Err(refused(problem));
    }
    let due = |record: &Record| {
        record::open(record).iter().find_map(|item| match item {
            Open::Timer { deadline, due } if *due <= at => Some(*deadline),
            _ => None,
        })
    };
    // Each due deadline's transition takes its timer out of what the record keeps open.
    while let Some(deadline) = due(&record) {
        record = record::transition(record, &Event::Due(deadline), at);
    }
    let open = record::open(&record);
    let result = record.request().result().display();
    let action = match open.iter().find(|item| !matches!(item, Open::Timer { .. })) {
        Some(item @ (Open::Answer | Open::Lay { .. })) => {
            let version = record.version();
            format!("{} version {version}", record.describe(item))
        }
        // The install's line names the holder of the version it installs, as `lay` names the
        // name it lays for.
        Some(item @ Open::Install { version, .. }) => {
            let holder = record.holder().unwrap_or_default();
            let words = record.describe(item);
            let dir = words.strip_prefix("install ").unwrap_or(&words);
            format!("install {holder} {dir} version {version}")
        }
        Some(
            item @ Open::Reply {
                ended: Err((stage, _)),
                ..
            },
        ) => format!("{} failed at {}", record.describe(item), stage.name()),
        // No deadline opens an application, a verification or a completed reply.
        Some(item) => {
            return Err(refused(format!(
                "the record keeps open: {}",
                record.describe(item)
            )))
        }
        // An open duty that keeps nothing but its timers open moves to a version whose install
        // spent its attempts (issue 29): no line of D6 states it, and `none` would read as closed.
        None if record.stage().is_some() => {
            let version = record.version();
            return Err(refused(format!(
                "the duty moves to version {version}, whose install has not returned, and keeps \
                 open nothing but its timers"
            )));
        }
        None if record.replied() == Some(true) => format!("none {result}"),
        None => {
            format!("none {result}; the reply spent its attempts, and the record holds no result")
        }
    };
    let revision = shown(record.target_revision().unwrap_or("none read"));
    let mut lines = format!("next: {}\nrevision: {revision}\n", shown(&action));
    for item in &open {
        lines.push_str(&format!("open: {}\n", shown(&record.describe(item))));
    }
    Ok(lines)
}
