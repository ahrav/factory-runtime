//! A checkpoint of one duty: a directory of plain files that is read with no engine (the parent
//! specification's D1). `record.json` is the record's read-out byte for byte, `files/` holds a
//! copy of each file the record names, and `manifest.json` binds both by their lengths and their
//! SHA-256 digests. [`check`] holds a directory whole or refuses it, and [`next`] states the next
//! safe action of the record it holds.
//!
//! A checkpoint directory is the caller's to name, and is trusted as `docs/TRUST.md` states:
//! the digests catch an accident and no party that can write the directory, and a checkpoint is
//! not signed.

use std::fmt::Display;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;
use std::time::SystemTime;

use aws_lc_rs::digest::{Context, SHA256};
use serde::Deserialize;

use crate::update::record::{self, Ended, Event, Open, Record};
use crate::update::{refuse, Fields, FormatError};

/// The size of the pieces in which [`sha256`] reads.
const PIECE: usize = 64 * 1024;

/// The length of the bytes that `reader` gives, and their SHA-256 as 64 lower-case hex digits.
/// It reads them in pieces of a fixed size and holds one piece at a time, so its memory does not
/// grow with the length.
pub fn sha256(mut reader: impl Read) -> io::Result<(u64, String)> {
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
        let digests = [("record", &record.sha256)];
        let digests = digests
            .into_iter()
            .chain(files.iter().map(|entry| ("files", &entry.sha256)));
        for (field, sha256) in digests {
            if sha256.len() != 64
                || !sha256
                    .bytes()
                    .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            {
                let problem =
                    format!("expected a sha256 of 64 lower-case hex digits, found {sha256:?}");
                return Err(refuse(field, problem));
            }
        }
        let copy = |name: &str| !matches!(name, "" | "." | "..") && !name.contains(['/', '\0']);
        if let Some(entry) = files.iter().find(|entry| !copy(&entry.copy)) {
            let problem = format!(
                "expected a copy that is one file name with no separator, found {:?}",
                entry.copy
            );
            return Err(refuse("files", problem));
        }
        Ok(Manifest { record, files })
    }
}

/// `path` and what is wrong with it, as one line.
fn at(path: &Path, problem: impl Display) -> String {
    format!("{}: {problem}", path.display())
}

/// Refuses the bytes of `reader`, read from `path`, where their length or their digest is not
/// the one the manifest states.
fn held(path: &Path, reader: impl Read, bytes: u64, sha256: &str) -> Result<(), String> {
    let (length, digest) = self::sha256(reader).map_err(|e| at(path, e))?;
    if length != bytes {
        return Err(at(
            path,
            format!("{length} bytes, where the manifest states {bytes}"),
        ));
    }
    if digest != sha256 {
        return Err(at(path, "its SHA-256 is not the one the manifest states"));
    }
    Ok(())
}

/// Holds the checkpoint at `dir` whole (the parent's D2) and returns the record it holds. In
/// this order: the manifest reads; `record.json` has the length and the digest the manifest
/// states and reads in as a record; the paths the record names are the manifest's, each once
/// and in the record's order; and each copy under `files/` has its entry's length and digest.
/// The refusal is one line that names the first file that fails.
pub fn check(dir: &Path) -> Result<Record, String> {
    let manifest_path = dir.join("manifest.json");
    let bytes = fs::read(&manifest_path).map_err(|e| at(&manifest_path, e))?;
    let manifest = Manifest::parse(&bytes).map_err(|e| at(&manifest_path, e))?;
    let record_path = dir.join("record.json");
    let bytes = fs::read(&record_path).map_err(|e| at(&record_path, e))?;
    let stated = &manifest.record;
    held(&record_path, &bytes[..], stated.bytes, &stated.sha256)?;
    let text = String::from_utf8(bytes).map_err(|e| at(&record_path, e))?;
    let record = Record::read_in(&text).map_err(|e| at(&record_path, e))?;
    let named = record.files();
    let listed: Vec<&Path> = manifest.files.iter().map(|e| Path::new(&e.path)).collect();
    if let Some(path) = named.iter().find(|path| !listed.contains(path)) {
        return Err(at(
            path,
            "the record names it, and no entry of the manifest gives it",
        ));
    }
    if let Some(path) = listed.iter().find(|path| !named.contains(path)) {
        let problem = format!(
            "an entry gives {}, which the record does not name",
            path.display()
        );
        return Err(at(&manifest_path, problem));
    }
    if named != listed {
        let problem = "the entries are not the record's paths once each in the record's order";
        return Err(at(&manifest_path, problem));
    }
    for entry in &manifest.files {
        let copy = dir.join("files").join(&entry.copy);
        let file = File::open(&copy).map_err(|e| at(&copy, e))?;
        held(&copy, file, entry.bytes, &entry.sha256)?;
    }
    Ok(record)
}

/// The lines that `next` prints for the checkpoint at `dir` at the moment `at` (the parent's
/// D6). It checks the set by [`check`] and refuses a record outside a safe pause by
/// [`record::safe_pause`]. It takes each deadline that is due at `at` by the transition
/// function, the request's first, as a driver takes a timer whose due moment its task's time has
/// reached. Then it states the first item the record keeps open that is no timer: `answer` with
/// the holder's name and the authority version, `lay` with the name and the instruction's file,
/// or `reply` with the result's path and the outcome; and `none` with the result's path where
/// nothing stays open. `none` speaks of the read-out: where the reply spent its attempts, the
/// read-out holds no result, and the line says so and nothing of the disk. The line `revision:`
/// gives the target's revision, or that none was read, and one line `open:` follows for each
/// item the record keeps open, in the order of [`record::open`].
pub fn next(dir: &Path, at: SystemTime) -> Result<String, String> {
    let refused = |problem: String| self::at(&dir.join("record.json"), problem);
    let mut record = check(dir)?;
    record::safe_pause(&record).map_err(refused)?;
    let due = |record: &Record| {
        record::open(record).iter().find_map(|item| match item {
            Open::Timer { deadline, due } if *due <= at => Some(*deadline),
            _ => None,
        })
    };
    while let Some(deadline) = due(&record) {
        record = record::transition(record, &Event::Due(deadline), at);
    }
    let open = record::open(&record);
    let result = record.request().result().display();
    let action = match open.iter().find(|item| !matches!(item, Open::Timer { .. })) {
        Some(item @ Open::Answer) => {
            let version = record.authority_version();
            format!("{} version {version}", record.describe(item))
        }
        Some(item @ Open::Lay(_)) => record.describe(item),
        Some(item @ Open::Reply { ended, .. }) => {
            format!("{} {}", record.describe(item), outcome(ended))
        }
        // No deadline opens an application, a verification or a laying of the owner's.
        Some(item) => {
            return Err(refused(format!(
                "the record keeps open: {}",
                record.describe(item)
            )))
        }
        None if record.replied() == Some(true) => format!("none {result}"),
        None => {
            format!("none {result}; the reply spent its attempts, and the record holds no result")
        }
    };
    let revision = record.target_revision().unwrap_or("none read");
    let mut lines = format!("next: {action}\nrevision: {revision}\n");
    for item in &open {
        lines.push_str(&format!("open: {}\n", record.describe(item)));
    }
    Ok(lines)
}

/// How an update ended, as `next` states it.
fn outcome(ended: &Ended) -> String {
    match ended {
        Ok(_) => "completed".to_owned(),
        Err((stage, _)) => format!("failed at {}", stage.name()),
    }
}
