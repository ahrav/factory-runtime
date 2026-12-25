//! A checkpoint of one duty: a directory of plain files that is read with no engine (the parent
//! specification's D1). `record.json` is the record's read-out byte for byte, `files/` holds a
//! copy of each file the record names, and `manifest.json` binds both by their lengths and their
//! SHA-256 digests. [`check`] holds a directory whole or refuses it, [`next`] states the next
//! safe action of the record it holds, and [`export`] writes one at a safe pause (D5).
//!
//! A checkpoint directory is the caller's to name, and is trusted as `docs/TRUST.md` states.
//! Its digests catch an accident and no party that can write the directory, and a checkpoint is
//! not signed.

use std::cell::Cell;
use std::ffi::{OsStr, OsString};
use std::fmt::Display;
use std::fs::{self, File};
use std::io::ErrorKind::{NotADirectory, NotFound};
use std::io::{self, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::update::hold::Hold;
use crate::update::record::{self, shown, Event, Open, Record};
use crate::update::{
    check_id, own_file, refuse, rfc3339, standing, stated_authority, sync, Durable, Fields,
    FormatError, Own, Request, APPLY, INSTALL, INSTRUCTION, VERSION,
};

/// The size of the pieces in which [`sha256`] reads.
const PIECE: usize = 64 * 1024;

/// The most bytes of an instruction that [`behind`] reads: the bound up to which the writer in
/// `update/result.rs` takes a standing file as its own, so every instruction it laid passes.
const INSTRUCTION_BYTES: u64 = 256 * 1024;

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
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stated {
    bytes: u64,
    sha256: String,
}

/// The copy of one file the record names: the path as the record names it, and the copy's name
/// under `files/`, its length and its digest.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    path: String,
    copy: String,
    bytes: u64,
    sha256: String,
}

/// The manifest: one JSON object of `version` 0 with `record` and `files`, every field present
/// and none other.
#[derive(Serialize)]
struct Manifest {
    version: u64,
    record: Stated,
    files: Vec<Entry>,
}

impl Manifest {
    fn parse(bytes: &[u8]) -> Result<Self, FormatError> {
        let mut fields = Fields::parse(bytes)?;
        let record: Stated = fields.require("record")?;
        let entries = fields.entries("files")?;
        fields.finish()?;
        digest(&record.sha256).map_err(|e| e.within("record"))?;
        let mut files: Vec<Entry> = Vec::new();
        for (place, fields) in entries {
            files.push(Entry::parse(fields, &files).map_err(|e| e.within(&place))?);
        }
        Ok(Manifest {
            version: VERSION,
            record,
            files,
        })
    }
}

impl Entry {
    /// The entry that `fields` holds, each field by its rule, behind the entries `earlier`.
    fn parse(mut fields: Fields, earlier: &[Entry]) -> Result<Self, FormatError> {
        let (path, copy) = (fields.string("path")?, fields.string("copy")?);
        let bytes = fields.require::<serde_json::Value>("bytes")?;
        let whole = format!("expected a whole number, found {bytes}");
        let bytes = bytes.as_u64().ok_or_else(|| refuse("bytes", whole))?;
        let sha256 = fields.string("sha256")?;
        fields.finish()?;
        if matches!(copy.as_str(), "" | "." | "..") || copy.contains(['/', '\0']) {
            let problem =
                format!("expected a copy that is one file name with no separator, found {copy:?}");
            return Err(refuse("copy", problem));
        }
        if let Some(n) = earlier.iter().position(|entry| entry.copy == copy) {
            let problem =
                format!("expected a copy of its own, found {copy:?}, which files[{n}] names");
            return Err(refuse("copy", problem));
        }
        digest(&sha256)?;
        Ok(Entry {
            path,
            copy,
            bytes,
            sha256,
        })
    }
}

/// Refuses a `sha256` that is not 64 lower-case hex digits, the one form the manifest states.
fn digest(stated: &str) -> Result<(), FormatError> {
    let hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
    if stated.len() != 64 || !stated.bytes().all(hex) {
        let problem = format!("expected 64 digits of 0-9a-f, found {stated:?}");
        return Err(refuse("sha256", problem));
    }
    Ok(())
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

/// Refuses a `dir` that is no checkpoint at all, by the directory the caller named and not by a
/// file inside it: no entry stands at `dir`, it is no directory, or it holds no entry
/// `manifest.json`, which each set that `export` writes holds. Any other fault of the manifest
/// is left to [`plain`] and the reads behind it, which name the manifest.
fn no_set(dir: &Path, manifest: &Path) -> Result<(), String> {
    let wrote = "`export` writes a set at the directory that its --to names";
    // Below a file no entry can stand, and the lookup says so by another kind.
    let absent = |e: &io::Error| matches!(e.kind(), NotFound | NotADirectory);
    match fs::metadata(dir) {
        Err(e) if absent(&e) => Err(fault(
            dir,
            format!("no directory stands there, so it is no checkpoint; {wrote}"),
        )),
        Ok(entry) if !entry.is_dir() => Err(fault(
            dir,
            format!("it is no directory, so it is no checkpoint; {wrote}"),
        )),
        Ok(_) if fs::symlink_metadata(manifest).is_err_and(|e| absent(&e)) => Err(fault(
            dir,
            format!("it holds no manifest.json, so it is no checkpoint; {wrote}"),
        )),
        _ => Ok(()),
    }
}

/// Holds the checkpoint at `dir` whole (the parent's D2) and returns the record it holds. In
/// this order: the manifest reads; `record.json` has the length and the digest the manifest
/// states and reads in as a record; the paths the record names are the manifest's, each once
/// and in the record's order, compared as text; `files`, where it stands, is a directory that is no
/// link; and each copy under it has its entry's length and digest. The refusal is one line that
/// names the first file that fails.
/// Each file it reads is plain, and a length the manifest states is compared ahead of its read.
pub fn check(dir: &Path) -> Result<Record, String> {
    let manifest_path = dir.join("manifest.json");
    no_set(dir, &manifest_path)?;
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
            "an entry gives {}, which is no instruction's file and no evidence of the record",
            Path::new(path).display()
        );
        return Err(fault(&manifest_path, problem));
    }
    let differs = (listed.iter().enumerate()).find(|(n, path)| named.get(*n) != Some(*path));
    if let Some((n, path)) = differs {
        let given = Path::new(path).display();
        let problem = match listed[..n].iter().position(|earlier| earlier == path) {
            Some(m) => format!("entry files[{n}] gives {given}, which files[{m}] gives already"),
            None => format!(
                "entry files[{n}] gives {given}, where the record names {} at that place",
                Path::new(named[n]).display()
            ),
        };
        return Err(fault(&manifest_path, problem));
    }
    let copies = dir.join("files");
    // One that does not stand is refused by its first copy; a set that names no file needs none.
    if copies.symlink_metadata().is_ok_and(|meta| !meta.is_dir()) {
        return Err(fault(&copies, "expected a directory that is no link"));
    }
    for entry in &manifest.files {
        let copy = copies.join(&entry.copy);
        let file = bounded(&copy, entry.bytes)?;
        held(&copy, file, entry.bytes, &entry.sha256)?;
    }
    Ok(record)
}

/// The lines that `next` prints for the checkpoint at `dir` at the moment that `at` gives (the
/// parent's D6). It checks the set by [`check`] and refuses a record outside a safe pause by
/// [`record::safe_pause`], with the way on, since no moment changes that refusal; only then does
/// it read `at`, so a deadline that falls due during the check counts, and it refuses a moment
/// ahead of [`Record::last_moment`], naming both. It takes each deadline that is due at `at` by the
/// transition function, the request's first, as a driver takes a timer whose due moment its task's
/// time has reached. Then it states the first item the record keeps open that is no timer:
/// `answer` with the holder's name and the authority version, `lay` with the name, the
/// instruction's file and
/// the authority version it is laid under, `install` with the holder, the install's directory and
/// the version a due handoff took (issue 29),
/// or `reply` with the result's path and the failed stage; `moving` with the failed installs and
/// what moves the duty on, where an open duty keeps nothing but timers open; and `none` with how
/// the duty ended and the result's path where nothing stays open. `none`
/// speaks of the read-out: where the reply ended with no result,
/// the read-out holds none, and the line says so, with no cause and nothing of the disk; where the
/// target refused the version that a resume raised, or no install behind a resume had returned by
/// the request's deadline, the read-out holds none either, and the line says which in the words of
/// [`Record::ended`]. Where the
/// duty failed with its effect unread, the line says so and that the target is read ahead of any
/// further request. The line
/// `revision:` gives the target's revision, or that none was read, and one line `open:` follows
/// for each item the record keeps open, in the order of [`record::open`]. The record's texts in
/// these lines show each control character escaped, so a revision or a path opens no line.
/// A first line `request:` gives the request's id. `at` is the caller's `--at`; where it is none,
/// `clock` gives the moment, read behind the check, and a refusal of the moment says whose it is.
pub fn next(
    dir: &Path,
    at: Option<SystemTime>,
    clock: impl FnOnce() -> SystemTime,
) -> Result<String, String> {
    let refused = |problem: String| fault(&dir.join("record.json"), problem);
    let mut record = check(dir)?;
    record::safe_pause(&record).map_err(|problem| {
        refused(format!(
            "{problem}; no --at changes this, and the way on is a new record from the installation \
             once the open item has ended"
        ))
    })?;
    let way = ": give --at a moment at or behind it, or set the clock";
    let (whose, way) = at.map_or(("this host's clock", way), |_| ("--at", ""));
    let at = at.unwrap_or_else(clock);
    // `next` answers from the record as it stands, and not as it stood at an earlier moment.
    let last = record.last_moment();
    if at < last {
        let (at, last) = (rfc3339(at), rfc3339(last));
        let problem = format!(
            "the moment {at} of {whose} is ahead of {last}, the last moment the record shows \
             reached{way}"
        );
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
    let ended = match record.result() {
        Some(Err((stage, _))) => format!("failed at {}", stage.name()),
        _ => "completed".to_owned(),
    };
    let why = || record.ended().unwrap_or_default();
    let unread = match record.result() {
        Some(Err((_, Some(record::Stated::Unread)))) => {
            "; the effect is unread, which says nothing of the target: read the target ahead of \
             any further request"
        }
        _ => "",
    };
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
        // An open duty that keeps nothing but its timers open moves to a version whose installs
        // spent their attempts, and `none` would read as closed.
        None if record.stage().is_some() => record.stalled(),
        None if record.replied() == Some(true) => format!("none {ended} {result}{unread}"),
        None if record.result().is_some() => format!("none {ended} {result}; {}{unread}", why()),
        None => format!("none {result}; {}", why()),
    };
    let revision = shown(record.target_revision().unwrap_or("none read"));
    let (id, action) = (shown(record.request().id()), shown(&action));
    let mut lines = format!("request: {id}\nnext: {action}\nrevision: {revision}\n");
    for item in &open {
        lines.push_str(&format!("open: {}\n", shown(&record.describe(item))));
    }
    Ok(lines)
}

/// The record of the checkpoint at `dir` that a resume starts from or, where it is closed, ends
/// with (the parent's D7). It checks the set by [`check`], and refuses in this order a record
/// outside a safe pause, an open one that [`Record::resume`] refuses, an open one whose request's
/// paths [`Request::check_paths`] refuses here,
/// as the laying would with the id spent,
/// one with no result where an entry stands at the result's path, since the set is behind that
/// result, an open one that [`behind`] gives lines for, a higher version beside it or an attempt's
/// instruction that is not whole, and last an open one over which a look of the worker behind the
/// start would end the update, by [`worker_looks`]. It reads the directory, looks up the request's
/// paths, and reads the duty's own trees, the present holder's instruction and the hold.
pub fn resumable(dir: &Path) -> Result<Record, String> {
    let refused = |problem: String| fault(&dir.join("record.json"), problem);
    let record = check(dir)?;
    record::safe_pause(&record).map_err(refused)?;
    if record.stage().is_some() {
        // The refusals of a resume that hold at any start, ahead of a start that spends the id.
        let resumed = record.clone().resume(record.last_moment());
        resumed.map_err(refused)?;
        let paths = record.request().check_paths();
        paths.map_err(|e| refused(e.to_string()))?;
    }
    let result = record.request().result();
    match result.symlink_metadata() {
        Ok(_) if record.replied() != Some(true) => {
            let problem =
                "an entry stands at the result's path, and the checkpoint holds no result";
            return Err(fault(result, problem));
        }
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(fault(result, e)),
        _ => {}
    }
    if record.stage().is_some() {
        let lines = behind(&record)?;
        if !lines.is_empty() {
            return Err(lines.join("\n"));
        }
        // Behind the result and the trees, so a file that a raise rewrote is told as the raise.
        worker_looks(&record)?;
    }
    Ok(record)
}

/// The two looks that the worker makes behind a resume's start, made ahead of it for the open
/// `record`, with nothing written; each refusal is one line that names the file, and a look that
/// the system fails is its error. The file at the present holder's instruction is judged as the
/// laying of the version that the resume raises judges it, by [`standing`] over [`own_file`]:
/// nothing there, the request's own instruction of that version, and its own file of a lower one,
/// an instruction or a notice, pass, and every other entry is refused: the request's own file of
/// a higher version as a sign that the set can be behind, and any other as one that a laying would
/// fail over. The hold of the result's path is read as the take reads it, by [`Hold::read`]: nothing
/// there and the request's own line pass, and another request's line and an entry that is no hold
/// are refused. A link at `assignments`, at the holder's directory or at `holds` is refused as
/// the laying and the take refuse it.
fn worker_looks(record: &Record) -> Result<(), String> {
    let (request, stands) = (record.request(), record.version());
    // The laying and the take each refuse for good a link at a directory of their file.
    let linked = |dir: &Path| match fs::symlink_metadata(dir) {
        Ok(entry) if entry.is_symlink() => {
            let problem = "it is a link, which the worker behind a resume refuses for good";
            Err(fault(dir, problem))
        }
        _ => Ok(()),
    };
    if let Some(name) = record.holder() {
        let (path, terms) = (request.instruction(name), record.terms());
        let owner = path.parent().unwrap_or(&path);
        linked(owner.parent().unwrap_or(owner))?;
        linked(owner)?;
        let found = Cell::new(None);
        let taken = |bytes: &[u8]| {
            found.set(own_file(request, name, &terms, bytes));
            let own = found.get();
            own.is_some_and(|own| own == Own::Instruction(stands + 1) || own.version() <= stands)
        };
        match standing(&path, &taken) {
            Ok(_) => {}
            Err(FormatError::Stands { .. }) => {
                let problem = match found.get() {
                    Some(own) => format!(
                        "it is the request's own file of version {}, above the set's {stands}, \
                         as a raise behind the export leaves it; the set can be behind",
                        own.version()
                    ),
                    None => format!(
                        "it is not the request's own file for the holder {name} under version \
                         {stands} or a lower one, whole as the runtime laid it; a laying for \
                         {name} behind a resume would fail for good over it"
                    ),
                };
                return Err(fault(&path, problem));
            }
            Err(e) => return Err(shown(&e.to_string())),
        }
    }
    let hold = request.hold();
    linked(hold.parent().unwrap_or(&hold))?;
    let problem = match Hold::read(&hold) {
        Hold::Of(id) if id != request.id() => format!("request {id} holds the result's path"),
        Hold::Unread => "an entry that is no hold of this request stands there".to_owned(),
        _ => return Ok(()),
    };
    let ends = "the resumed update would lay, apply and write nothing over it";
    Err(fault(&hold, format!("{problem}; {ends}")))
}

/// Whether `text` ends as each instruction that the runtime lays for an attempt does, in this
/// build and in the releases ahead of it: with a line feed behind its one line `- authority: <n>`,
/// the last item of its list. No proper prefix of such a text does, since no other line of it
/// begins as that item and each value of the list is one line.
fn whole_attempt(text: &str) -> bool {
    let item = |line: &&str| line.starts_with("- authority: ");
    let last = |body: &str| body.rsplit('\n').next().and_then(stated_authority);
    text.strip_suffix('\n').and_then(last).is_some() && text.lines().filter(item).count() == 1
}

/// One line for each instruction in the duty's two trees beside its result that states an
/// authority version above the record's, in the order of the paths: the holders' under
/// `assignments/`, and the attempts' of the installs and the applications under `runs/<id>/`. A
/// line gives the file, both versions, the file's last writing beside the record's acceptance
/// and, for a holder's, the name. It says what the files hold, and not who holds the duty or that
/// a transfer completed: a file can be an earlier duty's of the same id, or a resume's own. It can
/// be another id's where the directory folds case: its item `- request: ` tells it, and it is
/// passed over. A tree or a holder's file that does not stand is passed over, and one that
/// [`instruction`] does not read is the error. An attempt's instruction that is not whole, by
/// [`whole_attempt`], gives a line as well, whatever number stands in it: a copy cut short states
/// a lower version than the file was laid under, or none. So does one that does not stand while
/// its attempt's directory does, as a carry that ended ahead of the file leaves it. A holder's
/// file that states no version is passed over. The pass over another id's file stands ahead of
/// the line of a file that is not whole. In such a file the item counts where a line feed ends its
/// line, so a copy cut inside an id names none: where the item reads and names another id, the
/// file is another duty's and is passed over, and where it does not read or names this id, the
/// file gives its line.
/// Other requests can share the holders' tree, so the scan reads the whole listing and keeps
/// nothing of it but these lines.
pub fn behind(record: &Record) -> Result<Vec<String>, String> {
    let (request, stands) = (record.request(), record.version());
    let mut lines = Vec::new();
    let mut trees = vec![(request.assignments(), true)];
    trees.extend([INSTALL, APPLY].map(|stage| (request.runs().join(stage), false)));
    for (tree, holders) in trees {
        let entries = match fs::read_dir(&tree) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(fault(&tree, e)),
        };
        let mut stated_above = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| fault(&tree, e))?;
            let file = match holders {
                true => entry.path().join(format!("{}.md", request.id())),
                false => entry.path().join(INSTRUCTION),
            };
            let (text, written) = match instruction(&file) {
                Ok(read) => read,
                Err(e) if e.kind() == NotFound && !holders && entry.path().is_dir() => {
                    let problem = "it does not stand, while its attempt's directory does; the \
                                   version that the attempt was made under is not read, so the \
                                   set can be behind";
                    stated_above.push((entry.file_name(), fault(&file, problem)));
                    continue;
                }
                Err(e) if matches!(e.kind(), NotFound | NotADirectory) => continue,
                Err(e) => return Err(fault(&file, e)),
            };
            let text = String::from_utf8_lossy(&text);
            let whole = holders || whole_attempt(&text);
            let read = match whole {
                true => &*text,
                false => text.rsplit_once('\n').map_or("", |(ended, _)| ended),
            };
            let item = read
                .lines()
                .find_map(|line| line.strip_prefix("- request: "));
            if item.is_some_and(|id| id != request.id() && check_id("request", id).is_ok()) {
                continue;
            }
            if !whole {
                let problem = "it does not end with its one line `- authority: <n>` and a line \
                               feed, as each instruction that the runtime lays for an attempt \
                               does; the version it was laid under is not read from it, so the \
                               set can be behind";
                stated_above.push((entry.file_name(), fault(&file, problem)));
                continue;
            }
            let Some(stated) = stated_authority(&text).filter(|stated| *stated > stands) else {
                continue;
            };
            let (written, accepted) = (rfc3339(written), rfc3339(record.accepted_at()));
            let holder = match holders {
                true => format!(", for the holder {}", entry.file_name().display()),
                false => String::new(),
            };
            let problem = format!(
                "it states authority version {stated}{holder}, above the set's {stands}; it was \
                 last written at {written}, and the set's accepted_at is {accepted}"
            );
            stated_above.push((entry.file_name(), fault(&file, problem)));
        }
        stated_above.sort();
        lines.extend(stated_above.into_iter().map(|(_, line)| line));
    }
    Ok(lines)
}

/// The text of the instruction `path` and the moment of its last writing, both by one handle of
/// [`opened`]. An entry that is no plain file is refused, a directory by the read's own error, and
/// so is a file longer than [`INSTRUCTION_BYTES`], of which it reads one byte more and no further.
fn instruction(path: &Path) -> io::Result<(Vec<u8>, SystemTime)> {
    let file = opened(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() && !meta.is_dir() {
        return Err(io::Error::other("expected a plain file"));
    }
    let mut text = Vec::new();
    file.take(INSTRUCTION_BYTES + 1).read_to_end(&mut text)?;
    if text.len() as u64 > INSTRUCTION_BYTES {
        let problem = format!("expected at most {INSTRUCTION_BYTES} bytes, found more");
        return Err(io::Error::other(problem));
    }
    Ok((text, meta.modified()?))
}

/// A point of [`export`] at which a case stops it as a kill there would, leaving what stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Point {
    /// Behind `record.json` and every copy, and ahead of the manifest.
    Copied,
    /// Behind the check and the second read, just ahead of the rename.
    Renaming,
    /// Just behind the rename.
    Renamed,
}

/// How a step of [`export`] behind the staging directory's creation ended other than with the
/// set durable at its place.
enum Halt {
    /// A refusal or a failed step ahead of the rename: the staging directory is removed.
    Failed(String),
    /// A failed step behind the rename: the set stands at its place, the staging name is given up,
    /// and nothing is removed.
    Published(String),
    /// A stop at a point: what stands stays as it is.
    Stopped(Point),
}

impl Halt {
    /// Whether the export removes its staging directory behind this halt: behind a failure ahead
    /// of the rename alone.
    fn removes_staging(&self) -> bool {
        matches!(self, Halt::Failed(_))
    }
}

impl From<String> for Halt {
    fn from(problem: String) -> Halt {
        Halt::Failed(problem)
    }
}

/// The exports this process has named a staging directory for.
static EXPORTS: AtomicU64 = AtomicU64::new(0);

/// A staging name beside `to`, new for each call: `.<name>.export-<pid>-<nanoseconds>-<n>`, the
/// process's id, the moment of the call and the count of calls of the process before it, with
/// `<name>` cut to its first bytes where the whole would pass 255 bytes.
pub fn staging(to: &Path) -> Result<PathBuf, String> {
    // `to` must end in its literal file name: `file_name` reads `foo` from `foo/` and `foo/.`.
    let spelled = |name: &&OsStr| {
        let name = name.as_encoded_bytes();
        to.as_os_str().as_encoded_bytes().ends_with(name)
    };
    let name = to
        .file_name()
        .filter(spelled)
        .ok_or_else(|| fault(to, "the path ends in no name the export can create"))?;
    let moment = SystemTime::now().duration_since(UNIX_EPOCH);
    let nanoseconds = moment.map_or(0, |since| since.as_nanos());
    let count = EXPORTS.fetch_add(1, Ordering::Relaxed);
    let suffix = format!(".export-{}-{nanoseconds}-{count}", std::process::id());
    let mut staged = OsString::from(".");
    staged.push(cut(name, 255 - 1 - suffix.len()));
    staged.push(suffix);
    Ok(to.with_file_name(staged))
}

/// Whether `name` has the form of the names that [`staging`] gives, in any ASCII letter case, since
/// a directory can fold it.
fn stages(name: &OsStr) -> bool {
    let name = name.to_string_lossy().to_ascii_lowercase();
    let suffix = name
        .strip_prefix('.')
        .and_then(|n| n.rsplit_once(".export-"));
    let number = |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    suffix.is_some_and(|(_, n)| n.split('-').count() == 3 && n.split('-').all(number))
}

/// The first bytes of `name`, `room` at most; of a UTF-8 name whole characters alone.
pub fn cut(name: &OsStr, room: usize) -> &OsStr {
    let text = name.to_str();
    let end = text.map_or(name.len().min(room), |t| t.floor_char_boundary(room));
    OsStr::from_bytes(&name.as_bytes()[..end])
}

/// `to` resolved against the working directory once, at an export's start, so every later path
/// is derived from one place; an absolute `to` stays and asks for no working directory, and the
/// spelling is kept (second round, C15).
pub fn resolved(to: &Path) -> Result<PathBuf, String> {
    if to.is_absolute() {
        return Ok(to.to_owned());
    }
    let here = std::env::current_dir().map_err(|e| format!("the working directory: {e}"))?;
    Ok(here.join(to))
}

/// The absolute `path` below its parent as that one resolves now, its last name joined as given and
/// not resolved; `path` itself where no parent `stood`, for [`apart`] alone, which refuses it.
fn bound(path: &Path, stood: bool) -> Result<PathBuf, String> {
    let above = path.parent().unwrap_or(path);
    match above.canonicalize() {
        Ok(dir) => Ok(dir.join(path.file_name().unwrap_or("..".as_ref()))),
        Err(_) if !stood => Ok(path.to_owned()),
        Err(e) => Err(fault(above, format!("it does not resolve to a path: {e}"))),
    }
}

/// The place of `to`, a file or a set that a command is to write, as [`bound`] now; refused where
/// it lies in a directory of a [`staging`] name, which that name's export renames or removes.
pub fn outside_staging(to: &Path) -> Result<PathBuf, String> {
    let to = &resolved(to)?;
    let at = bound(to, to.parent().is_some_and(Path::exists))?;
    let mut above = at.ancestors().skip(1).filter_map(Path::file_name);
    if let Some(name) = above.find(|name| stages(name)) {
        let problem = format!(
            "it lies in {}, an export's staging directory, which that export renames or removes; \
             choose another directory",
            name.display()
        );
        return Err(fault(to, problem));
    }
    Ok(at)
}

/// Refuses a `path` that the duty of `request` needs: its result, by [`Request::is_result`], and a
/// place in a tree that the runtime writes beside it, by [`Request::in_trees`], as `record --out`
/// refuses them; so it does where either cannot tell, and names the directory above `path` where
/// neither can since that one did not stand at the export's entry, by `stood`. It
/// compares `at`, the path as [`bound`] there, and its lines show `path`.
fn apart(request: &Request, at: &Path, path: &Path, stood: bool) -> Result<(), String> {
    let id = request.id();
    let absent = "no directory stood there at the export's entry, and the export creates none";
    let needed = |place: &str| {
        let way = "no set was written; choose another directory";
        Err(fault(path, format!("it {place} of request {id}; {way}")))
    };
    match (request.is_result(at)).and_then(|result| Ok((result, request.in_trees(at)?))) {
        Ok((false, false)) if stood => Ok(()),
        Ok((false, false)) => Err(fault(path.parent().unwrap_or(path), absent)),
        Ok((true, _)) => needed("is the result"),
        Ok(_) => needed("lies in a directory the runtime writes beside the result"),
        Err(e) => Err(match path.parent() {
            Some(above) if !stood => fault(above, absent),
            _ => fault(
                path,
                format!(
                    "not compared with the paths the runtime writes for request {id}: {e}; no \
                     set was written"
                ),
            ),
        }),
    }
}

/// Writes the checkpoint of the record that `read` gives at `to` (the parent's D5), in this
/// order. It binds the parents of `to` and `staging` once, at its entry, as they resolve then, each
/// last name joined as given: no callback that enters another directory or changes a link moves a
/// later step. It does not hold against a directory, or a name in it, being renamed or replaced
/// between two steps. It refuses a `to` that lies in a directory of a [`staging`] name, since the
/// export that staged there removes it with all it holds where it fails. It refuses a `staging` that
/// is no other name beside `to` or has no name of the form that [`staging`] gives, since it removes
/// that directory where it fails, and a `to` that
/// stands, whatever it
/// is, and leaves it as it is. It takes the record by `read`, reads it in, and refuses it outside a
/// safe pause by [`record::safe_pause`], with the open item or entry named, and a `to` or a
/// `staging` that is the request's result or lies in a tree the runtime writes beside it. It
/// creates `staging`, and fails where that name stands;
/// there it writes `record.json` with the read-out's bytes and, under
/// `files/`, a copy of each file of [`Record::files`], named by its place in that list from 1, a
/// hyphen and the path's file name; then the manifest. It checks the set by [`check`], takes the
/// record a second time, and refuses where the two read-outs differ byte for byte, with the first
/// place where they do. Then it
/// renames `staging` to `to`. The two directories, `record.json` and the manifest are created at
/// the modes that the request file lends in the directory above `to`, by `Request::modes_in`.
/// Each copy takes its file's access bits and group by [`carry`].
/// An entry whose bits, read back ahead of its content, are wider than those is refused.
///
/// Each file is synced as it is written, `files/` and `staging` ahead of the manifest, `staging`
/// again ahead of the rename, and the directory of `to`, opened ahead of the rename, behind it.
/// A refusal or a failed step removes the staging directory it created, and names it where it
/// does not go; a failed sync behind the rename leaves the set at `to` and says so. `stop`
/// returns true at a [`Point`] to end the export there and leave what stands, as a kill would.
/// The export reads a record and copies files: it changes nothing in the duty it read, and
/// nothing locks a file between the two reads.
pub async fn export(
    to: &Path,
    staging: &Path,
    mut read: impl AsyncFnMut() -> Result<String, String>,
    mut stop: impl FnMut(Point) -> bool,
) -> Result<(), String> {
    let (to, staging) = (&resolved(to)?, &resolved(staging)?);
    let stood = to.parent().is_some_and(Path::exists);
    let (at, staged) = (&outside_staging(to)?, &bound(staging, stood)?);
    // One directory holds both, so the one sync behind the rename keeps both names.
    if staged == at || staged.parent() != at.parent() || staging.file_name().is_none() {
        let problem = "expected the staging directory under another name beside the destination";
        return Err(fault(staging, problem));
    }
    if !staging.file_name().is_some_and(stages) {
        let problem = "expected a staging name of the form \
                       `.<name>.export-<pid>-<nanoseconds>-<n>`, since a failed export removes it";
        return Err(fault(staging, problem));
    }
    match at.symlink_metadata() {
        Ok(_) => {
            return Err(fault(
                to,
                "an entry stands there, and the export writes none over it",
            ))
        }
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(fault(to, e)),
        Err(_) => {}
    }
    let text = read().await?;
    let record =
        Record::read_in(&text).map_err(|e| format!("the record as read does not read in: {e}"))?;
    // The open item's path is the request's text: its control characters show escaped.
    record::safe_pause(&record).map_err(|problem| shown(&format!("no safe pause: {problem}")))?;
    apart(record.request(), at, to, stood)?;
    apart(record.request(), staged, staging, stood)?;
    let bits = record.request().modes_in(&at.with_file_name("."));
    let made = fs::DirBuilder::new().mode(bits.1).create(staged);
    made.map_err(|e| fault(staging, e))?;
    match stage_and_rename((at, to), staged, &text, &record, bits, &mut read, &mut stop).await {
        Ok(()) => Ok(()),
        Err(halt) => {
            let removes = halt.removes_staging();
            let problem = match halt {
                Halt::Stopped(point) => format!("stopped at {point:?}"),
                Halt::Failed(problem) | Halt::Published(problem) => problem,
            };
            // The steps name what they do in `staged`; the line shows it below `staging`, as given.
            let [by, given] = [staged, staging].map(|path| shown(&path.display().to_string()));
            let problem = problem.replace(&by, &given);
            match removes.then(|| fs::remove_dir_all(staged)) {
                Some(Err(e)) if e.kind() != io::ErrorKind::NotFound => {
                    let left = fault(staging, format!("not removed: {e}"));
                    Err(format!("{problem}; {left}"))
                }
                _ => Err(problem),
            }
        }
    }
}

/// The steps of [`export`] in the staging directory it created: the copies, the manifest, the
/// check and the second read, the rename and the sync behind it.
async fn stage_and_rename(
    (at, to): (&Path, &Path),
    staging: &Path,
    text: &str,
    record: &Record,
    (mode, dirs): (u32, u32),
    read: &mut impl AsyncFnMut() -> Result<String, String>,
    stop: &mut impl FnMut(Point) -> bool,
) -> Result<(), Halt> {
    let mut stop_at = |point| {
        if stop(point) {
            return Err(Halt::Stopped(point));
        }
        Ok(())
    };
    granted(staging, dirs, fs::metadata(staging))?;
    durable(&staging.join("record.json"), text.as_bytes(), mode)?;
    let files = staging.join("files");
    let made = fs::DirBuilder::new().mode(dirs).create(&files);
    made.map_err(|e| fault(&files, e))?;
    granted(&files, dirs, fs::metadata(&files))?;
    let mut entries = Vec::new();
    for (place, path) in record.files().into_iter().enumerate() {
        let name = path.file_name().map(OsStr::to_string_lossy);
        let name = name.ok_or_else(|| fault(path, "the record names no file there"))?;
        let copy = format!("{}-{name}", place + 1);
        let unread = |e| fault(path, format!("the record names it, and {e}"));
        let source = source(path).map_err(|e| unread(Copying::unread(e)))?;
        let target = files.join(&copy);
        // The copy is created owner-only and given its file's bits and group ahead of its first byte.
        let mut file = created(&target, 0o600)?;
        let asked = carry(&file, &source).map_err(|e| fault(&target, e))?;
        let read = file.metadata().map_err(|e| fault(&target, e))?.mode();
        #[cfg(test)]
        let read = tests::reading(&file).unwrap_or(read);
        within(&target, asked, read)?;
        let copying = Copying {
            source,
            target: &target,
            copy: &mut file,
        };
        let (length, digest) = sha256(copying).map_err(unread)?;
        kept(&target, &file)?;
        entries.push(Entry {
            path: path.to_string_lossy().into_owned(),
            copy,
            bytes: length,
            sha256: digest,
        });
    }
    synced(&files)?;
    synced(staging)?;
    stop_at(Point::Copied)?;
    let (length, digest) = sha256(text.as_bytes()).expect("a text reads");
    let manifest = Manifest {
        version: VERSION,
        record: Stated {
            bytes: length,
            sha256: digest,
        },
        files: entries,
    };
    let written = serde_json::to_string_pretty(&manifest).expect("a manifest serializes") + "\n";
    durable(&staging.join("manifest.json"), written.as_bytes(), mode)?;
    check(staging)?;
    let again = read().await?;
    if again != text {
        let (line, first) = record::place(text, &again);
        // A field that one read-out lacks is named by the other's member at that line.
        let place = match (first, record::place(&again, text).1) {
            (Some(first), Some(second)) if first != second => {
                format!(", `{first}` in the first and `{second}` in the second")
            }
            (Some(member), _) | (_, Some(member)) => format!(", in `{member}`"),
            _ => String::new(),
        };
        let problem = "the record changed between the export's two reads; the set is refused; the \
                       read-outs first differ at line";
        return Err(Halt::Failed(shown(&format!("{problem} {line}{place}"))));
    }
    synced(staging)?;
    // `to` is absolute, and its name does not stand, so it is no root.
    let parent = to.parent().unwrap_or(Path::new("/"));
    let opened = File::open(at.parent().unwrap_or(parent)).map_err(|e| fault(parent, e))?;
    stop_at(Point::Renaming)?;
    publish(staging, at, to)?;
    stop_at(Point::Renamed)?;
    let (path, handle) = (parent, Some(&opened));
    sync(Durable::File { path, handle }).map_err(|e| unsynced(to, e))
}

/// The halt behind a failed sync `e` of the directory of `to`, behind the rename: the set stands
/// at `to`, and the line says so.
fn unsynced(to: &Path, e: impl Display) -> Halt {
    let problem = format!("the set stands whole, and the sync of its name failed: {e}");
    Halt::Published(fault(to, problem))
}

/// A reader of `source` that writes each piece it gives to `copy`, the file `target`, as well.
/// Its errors keep their kind and say which side failed.
struct Copying<'a> {
    source: File,
    target: &'a Path,
    copy: &'a mut File,
}

impl Copying<'_> {
    /// The error `e` of the source, as one that says it does not read.
    fn unread(e: io::Error) -> io::Error {
        io::Error::new(e.kind(), format!("it does not read: {e}"))
    }
}

impl Read for Copying<'_> {
    fn read(&mut self, piece: &mut [u8]) -> io::Result<usize> {
        let length = self.source.read(piece).map_err(Copying::unread)?;
        self.copy.write_all(&piece[..length]).map_err(|e| {
            let problem = format!("its copy {} does not write: {e}", self.target.display());
            io::Error::new(e.kind(), problem)
        })?;
        Ok(length)
    }
}

/// Gives `file` the access bits of `kept`, and its group where the caller may give it; where the
/// group stays another, that group has no more access than others have. Set-ID and sticky bits
/// are left off, as is an ACL; where [`extended`] tells one, `file` takes the owner's bits alone.
/// All three are read from the one file that `kept` holds open, whatever has replaced its name.
/// An ACL that `file` took from its directory's default ACL is taken off ahead of the bits, which
/// would be its mask and open its named entries. Returns the access bits it gave `file`.
pub fn carry(file: &File, kept: &File) -> io::Result<u32> {
    let (list, kept) = (extended(kept)?, kept.metadata()?);
    if file.metadata()?.gid() != kept.gid() {
        let _ = std::os::unix::fs::fchown(file, None, Some(kept.gid()));
    }
    let carried = file.metadata()?.gid() == kept.gid();
    let bits = access(kept.mode(), carried, list);
    match rustix::fs::fremovexattr(file, "system.posix_acl_access") {
        Ok(()) | Err(rustix::io::Errno::NODATA | rustix::io::Errno::NOTSUP) => {}
        Err(e) => return Err(e.into()),
    }
    file.set_permissions(fs::Permissions::from_mode(bits))
        .map(|()| bits)
}

/// Refuses the copy `target` whose mode `read` holds a bit outside `asked`; a narrower one stands.
fn within(target: &Path, asked: u32, read: u32) -> Result<(), String> {
    let wider = "the file system gave the copy wider access bits than the export asked for";
    if read & 0o7777 & !asked != 0 {
        return Err(fault(target, wider));
    }
    Ok(())
}

/// Refuses the new entry `path`, whose `meta` is read back ahead of its content, where group or
/// others hold a read or write bit outside `mode`, or a directory's search bit, as a file system
/// that keeps no access bits can grant it. A search bit opens each entry of a known name, whose own
/// bits can admit the reader; a file's execute bit opens no content.
fn granted(path: &Path, mode: u32, meta: io::Result<fs::Metadata>) -> Result<(), String> {
    let meta = meta.map_err(|e| fault(path, e))?;
    let read = meta.mode();
    #[cfg(test)]
    let read = read
        | if tests::wider(path, &meta) {
            tests::BIT.get()
        } else {
            0
        };
    let wider = "the file system gave the entry wider access bits than the export asked for";
    let held = if meta.is_dir() { 0o077 } else { 0o066 };
    if read & held & !mode != 0 {
        return Err(fault(path, wider));
    }
    Ok(())
}

/// Whether the open `file` carries an extended access ACL; a file system that keeps none gives
/// `false`. `/proc` answers for a handle opened with no right to read as well; where it does not
/// stand no ACL can be asked for, and this gives `true`, since one can have denied a reader.
fn extended(file: &File) -> io::Result<bool> {
    #[cfg(not(test))]
    let proc = "/proc";
    #[cfg(test)]
    let proc = tests::PROC.get();
    let open = format!("{proc}/self/fd/{}", std::os::fd::AsRawFd::as_raw_fd(file));
    match rustix::fs::getxattr_query(open, "system.posix_acl_access") {
        Err(rustix::io::Errno::NODATA | rustix::io::Errno::NOTSUP) => Ok(false),
        Err(rustix::io::Errno::NOENT) => Ok(true),
        held => held.map(|_| true).map_err(io::Error::from),
    }
}

/// The access bits that `file` lends an entry made in the directory `dir`: its mode's where `dir`
/// holds a default ACL, whose mask the kernel makes of the bits a create call hands; elsewhere its
/// owner's alone where [`extended`] tells an ACL or fails. A failed look at `dir` lends those as
/// well; a file system that keeps no ACL is no failure.
pub(crate) fn lent(file: &File, dir: &Path) -> io::Result<u32> {
    let listed = match rustix::fs::getxattr_query(dir, "system.posix_acl_default") {
        Ok(_) => false,
        Err(rustix::io::Errno::NODATA | rustix::io::Errno::NOTSUP) => {
            extended(file).unwrap_or(true)
        }
        Err(_) => true,
    };
    Ok(access(file.metadata()?.mode(), true, listed))
}

/// The bits of `mode`: the owner's if `extended`, else the group held to others' unless `carried`.
pub fn access(mode: u32, carried: bool, extended: bool) -> u32 {
    let bits = mode & 0o777;
    if extended {
        bits & 0o700
    } else if carried {
        bits
    } else {
        bits & (!0o070 | bits << 3)
    }
}

/// Opens `path` to read, with no wait on a writer and no link followed.
fn opened(path: &Path) -> io::Result<File> {
    use rustix::fs::{Mode, OFlags};
    let look = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    Ok(File::from(rustix::fs::open(path, look, Mode::empty())?))
}

/// The file `path` that a record names, by [`opened`]; refuses what the handle shows to be no
/// plain file.
fn source(path: &Path) -> io::Result<File> {
    let file = opened(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("expected a plain file"));
    }
    Ok(file)
}

/// Creates the file `path` for writing with the access bits `mode` less the umask, or as a
/// default ACL of the directory above decides in the umask's place where one stands, and fails
/// where the path already exists.
fn created(path: &Path, mode: u32) -> Result<File, String> {
    File::options()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(path)
        .map_err(|e| fault(path, e))
}

/// Creates the file `path` at `mode` with `bytes` and syncs it, refusing a name that stands.
fn durable(path: &Path, bytes: &[u8], mode: u32) -> Result<(), String> {
    let mut file = created(path, mode)?;
    granted(path, mode, file.metadata())?;
    file.write_all(bytes).map_err(|e| fault(path, e))?;
    kept(path, &file)
}

/// Syncs the file `path` through `file`, the handle that wrote it.
fn kept(path: &Path, file: &File) -> Result<(), String> {
    let handle = Some(file);
    sync(Durable::File { path, handle }).map_err(|e| shown(&e.to_string()))
}

/// Renames `staging` to `at`, the bound `to`, and replaces nothing: an entry that stands there, an
/// empty directory among them, ends it with `to` named, and both stay as they were. Where the file
/// system refuses the flag, the error is named, and no rename that replaces follows.
fn publish(staging: &Path, at: &Path, to: &Path) -> Result<(), String> {
    use rustix::fs::{renameat_with, RenameFlags, CWD};
    renameat_with(CWD, staging, CWD, at, RenameFlags::NOREPLACE)
        .map_err(|e| fault(to, io::Error::from(e)))
}

/// Syncs the directory `dir`, so the names in it stand behind a crash.
fn synced(dir: &Path) -> Result<(), String> {
    let (from, upto) = (dir, dir);
    sync(Durable::Directories { from, upto }).map_err(|e| shown(&e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::record::{Acted, Deadline, Laying};
    use crate::update::{recorder, Request};
    use std::cell::{Cell, RefCell};
    use std::time::Duration;

    const EIO: &str = ": the sync failed: Input/output error (os error 5)";

    thread_local! {
        /// A mode that stands in for a copy's own as the export reads it back on this thread.
        static READING: Cell<Option<u32>> = const { Cell::new(None) };
        /// A handle of the copy whose mode was read in [`READING`]'s place.
        static HELD: RefCell<Option<File>> = const { RefCell::new(None) };
        /// The last name of an entry of the set's own that reads as others' on this thread.
        static WIDER: Cell<Option<&str>> = const { Cell::new(None) };
        /// The bit of others' that such an entry reads.
        pub(super) static BIT: Cell<u32> = const { Cell::new(0o004) };
        /// Where the lookup of an ACL on this thread finds `/proc`.
        pub(super) static PROC: Cell<&str> = const { Cell::new("/proc") };
    }

    /// The mode a test laid for this thread in place of the mode read from `copy`, which is held.
    pub(super) fn reading(copy: &File) -> Option<u32> {
        let mode = READING.get()?;
        HELD.set(Some(copy.try_clone().unwrap()));
        Some(mode)
    }
    /// Whether a test has the file system grant others the entry `path`, which is empty by then.
    pub(super) fn wider(path: &Path, meta: &fs::Metadata) -> bool {
        let wider = WIDER.get().is_some_and(|name| path.ends_with(name));
        let empty = || fs::read_dir(path).map_or(meta.len() == 0, |mut held| held.next().is_none());
        assert!(!wider || empty(), "{} holds content", path.display());
        wider
    }

    /// The read-out of a record at a safe pause that names three files, laid in `work`: `ada`'s
    /// instruction, `lin`'s behind the duty's deadline, and the evidence of the install of the
    /// version the handoff took.
    fn laid(work: &Path) -> String {
        let text = r#"{"version": 0, "id": "form-1", "scope": "reports", "responsibility": "board",
            "target": "board", "change": "Add a row",
            "owner": "ada", "successor": "lin", "duty_deadline_seconds": 20,
            "deadline_seconds": 120, "result": "result.json"}"#;
        let carried = serde_json::json!({ "path": work.join("request.json"), "text": text });
        let request = Request::parse(serde_json::from_value(carried).unwrap()).unwrap();
        let at = |seconds| UNIX_EPOCH + Duration::from_secs(seconds);
        let laid = |name: &str, version| Event::Laid {
            name: name.to_owned(),
            version,
            ended: Laying::Laid,
        };
        let duty = Event::Due(Deadline::Duty);
        // The handoff at the duty's deadline takes version 2, whose install, the record's first
        // entry, ends ahead of the laying of `lin`'s instruction under it.
        let installed = Event::Installed {
            number: 1,
            ended: Acted::Completed(work.join("runs/form-1/install/attempt-1/evidence.md")),
        };
        let course = [
            (laid("ada", 1), 1),
            (duty, 20),
            (installed, 20),
            (laid("lin", 2), 21),
        ];
        let step = |record, (event, s): &(Event, u64)| record::transition(record, event, at(*s));
        let record = course.iter().fold(
            Record::accept(request, at(0)).expect("the acceptance reads"),
            step,
        );
        for file in record.files() {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "An instruction.\n").unwrap();
        }
        record.read_out()
    }

    /// The export of the record [`laid`] gives to `set` in a new directory `work`, run on a thread
    /// of its own whose recorder fails the call `fail` and watches the name `watched` in `work`;
    /// `stop` is handed each point and the staging name. Returns `work`, the export's end, each
    /// call's path within `work`, behind `held ` where the caller held its handle, and for each
    /// call `1` where `watched` stood, else `0`.
    fn recorded(
        tag: &str,
        fail: Option<usize>,
        watched: &str,
        mut stop: impl FnMut(Point, &Path) -> bool + Send + 'static,
    ) -> (PathBuf, Result<(), String>, Vec<String>, String) {
        let id = std::process::id();
        let work = std::env::temp_dir().join(format!("factory-runtime-syncs-{id}-{tag}"));
        fs::create_dir(&work).unwrap();
        let work = work.canonicalize().unwrap();
        let (to, staging) = (work.join("set"), work.join(".set.export-1-2-3"));
        let (text, watched) = (laid(&work), work.join(watched));
        let ran = std::thread::spawn(move || {
            recorder::start(fail, Some(&watched));
            let read = async || Ok::<_, String>(text.clone());
            let export = export(&to, &staging, read, |point| stop(point, &staging));
            (futures::executor::block_on(export), recorder::take())
        });
        let (ended, calls) = ran.join().unwrap();
        let path = |call: &recorder::Call| call.path.strip_prefix(&work).unwrap().to_owned();
        let held = calls
            .iter()
            .map(|c| format!("{}{}", ["", "held "][c.held as usize], path(c).display()));
        let stood = calls.iter().map(|c| ["0", "1"][c.stands as usize]);
        (work.clone(), ended, held.collect(), stood.collect())
    }

    /// For a record that names three files the export syncs `record.json` and each copy through the
    /// handle that wrote it, `files/` and the staging directory, each with no manifest standing;
    /// the manifest and the staging directory again, with it standing; and the directory of
    /// `<dir>` last, through the handle opened ahead of the rename, with `<dir>` standing at that
    /// call and at no call ahead of it. Rejects a sync moved across the manifest or the rename, a
    /// file synced by a handle of its own, and a sync left out.
    #[test]
    fn the_export_syncs_its_copies_then_its_directories_then_the_manifest_then_its_name() {
        let watched = ".set.export-1-2-3/manifest.json";
        let (work, ended, manifest, before) = recorded("manifest", None, watched, |_, _| false);
        let (again, named_ended, named, behind) = recorded("name", None, "set", |_, _| false);
        fs::remove_dir_all(work).unwrap();
        fs::remove_dir_all(again).unwrap();
        assert_eq!((ended, named_ended), (Ok(()), Ok(())));
        let order = [
            "held .set.export-1-2-3/record.json",
            "held .set.export-1-2-3/files/1-form-1.md",
            "held .set.export-1-2-3/files/2-form-1.md",
            "held .set.export-1-2-3/files/3-evidence.md",
            ".set.export-1-2-3/files",
            ".set.export-1-2-3",
            "held .set.export-1-2-3/manifest.json",
            ".set.export-1-2-3",
            "held ",
        ];
        assert_eq!([manifest, named], [order, order]);
        assert_eq!([before, behind], ["000000110", "000000001"]);
    }

    /// A failed sync of the staging directory ahead of the rename ends the export with its line
    /// and no later sync, nothing at `<dir>`, and the staging directory gone. Rejects an export
    /// that goes on behind the failure or leaves its staging directory.
    #[test]
    fn a_sync_that_fails_ahead_of_the_rename_leaves_nothing() {
        let (work, ended, calls, _) = recorded("ahead", Some(7), "set", |_, _| false);
        let staging = work.join(".set.export-1-2-3");
        let left = [work.join("set").exists(), staging.exists()];
        fs::remove_dir_all(&work).unwrap();
        assert_eq!(ended, Err(format!("{}{EIO}", staging.display())));
        assert_eq!((calls.len(), left), (8, [false, false]));
    }

    /// A failed sync of a file, of a directory and behind the rename each end the export with one line
    /// that shows the line feed in the paths escaped, below the link they were given through. Rejects
    /// a line that prints the staging path as it stands and one that shows the path as bound.
    #[test]
    fn a_failed_sync_s_line_shows_the_staging_path_escaped() {
        let id = std::process::id();
        let work = std::env::temp_dir().join(format!("factory-runtime-feed-{id}"));
        fs::create_dir(&work).unwrap();
        let link = work.join("link");
        std::os::unix::fs::symlink(&work, &link).unwrap();
        let (to, staging) = (link.join("a\nset"), link.join(".a\nset.export-1-2-3"));
        let text = laid(&work);
        let failed = [0, 4, 8].map(|fail| {
            recorder::start(Some(fail), None);
            let read = async || Ok::<_, String>(text.clone());
            let ended = futures::executor::block_on(export(&to, &staging, read, |_| false));
            recorder::take();
            ended
        });
        fs::remove_dir_all(&work).unwrap();
        let line = |name| {
            Err(format!(
                "{}/.a\\nset.export-1-2-3/{name}{EIO}",
                link.display()
            ))
        };
        let behind = "the set stands whole, and the sync of its name failed";
        let behind = Err(format!("{0}/a\\nset: {behind}: {0}{EIO}", link.display()));
        assert_eq!(failed, [line("record.json"), line("files"), behind]);
    }

    /// A failed sync of the directory of `<dir>` behind the rename ends the export with the line
    /// that the set stands whole, the set at `<dir>` is whole, and a directory laid at the staging
    /// name behind the rename still stands at the end (round 1's C5; the second review's C4 and
    /// C5). Rejects a removal by the staging name behind a published set.
    #[test]
    fn a_sync_that_fails_behind_the_rename_leaves_the_set_whole() {
        let lay =
            |point, staging: &Path| point == Point::Renamed && fs::create_dir(staging).is_err();
        let (work, ended, calls, _) = recorded("behind", Some(8), "set", lay);
        let (to, staging) = (work.join("set"), work.join(".set.export-1-2-3"));
        let (whole, laid) = (check(&to).map(|_| ()), staging.is_dir());
        fs::remove_dir_all(&work).unwrap();
        let failed = format!("{}{EIO}", work.display());
        let line = format!("the set stands whole, and the sync of its name failed: {failed}");
        assert_eq!(ended, Err(fault(&to, line)));
        assert_eq!((calls.len(), whole, laid), (9, Ok(()), true));
    }

    /// A copy asked for 0600 is refused by its path where its mode reads 0644, and stands where it
    /// reads 0400, narrower. Rejects a check left out and one that asks the two to be equal.
    #[test]
    fn a_copy_whose_bits_read_wider_than_asked_is_refused_and_a_narrower_one_stands() {
        let wider = "the file system gave the copy wider access bits than the export asked for";
        let copy = Path::new("files/1-form-1.md");
        assert_eq!(
            within(copy, 0o600, 0o644),
            Err(format!("files/1-form-1.md: {wider}"))
        );
        assert_eq!(within(copy, 0o600, 0o400), Ok(()));
    }

    /// With the copies' files of 0600 and a copy's mode read back as 0644 behind `carry`, the
    /// export refuses its first copy by its path, no byte of its file written to it, the staging
    /// directory gone and no `<dir>` standing. Rejects a copy loop that reads no bits back, or
    /// reads them behind the copy's bytes.
    #[test]
    fn an_export_refuses_a_copy_read_wider_than_asked_ahead_of_its_first_byte() {
        let id = std::process::id();
        let work = std::env::temp_dir().join(format!("factory-runtime-wider-{id}"));
        fs::create_dir(&work).unwrap();
        let (to, staging) = (work.join("set"), work.join(".set.export-1-2-3"));
        let text = laid(&work);
        for file in Record::read_in(&text).unwrap().files() {
            fs::set_permissions(file, fs::Permissions::from_mode(0o600)).unwrap();
        }
        READING.set(Some(0o100644));
        let read = async || Ok::<_, String>(text.clone());
        let ended = futures::executor::block_on(export(&to, &staging, read, |_| false));
        READING.set(None);
        let written = HELD.take().map(|copy| copy.metadata().unwrap().len());
        let left = [to.exists(), staging.exists()];
        fs::remove_dir_all(&work).unwrap();
        let copy = staging.join("files/1-form-1.md");
        let line = "the file system gave the copy wider access bits than the export asked for";
        assert_eq!(ended, Err(fault(&copy, line)));
        assert_eq!((written, left), (Some(0), [false, false]));
    }

    /// Where the file system grants the staging directory, `files/`, `record.json` or the manifest
    /// others' read bit that the export did not ask for, or a directory of the two others' search bit
    /// alone, each stood in for in turn, the
    /// export refuses that entry by its path while it is empty, and leaves no set and no staging
    /// directory. Rejects an entry whose bits are not read back, or only behind its content.
    #[test]
    fn an_export_refuses_an_entry_of_its_own_read_wider_than_asked_while_it_is_empty() {
        let id = std::process::id();
        let work = std::env::temp_dir().join(format!("factory-runtime-granted-{id}"));
        fs::create_dir(&work).unwrap();
        let (to, staging, text) = (
            work.join("set"),
            work.join(".set.export-1-2-3"),
            laid(&work),
        );
        let end = |name| {
            WIDER.set(Some(name));
            let read = async || Ok::<_, String>(text.clone());
            let ended = futures::executor::block_on(export(&to, &staging, read, |_| false));
            WIDER.set(None);
            (ended.unwrap_err(), to.exists() || staging.exists())
        };
        let ends = [".set.export-1-2-3", "files", "record.json", "manifest.json"].map(end);
        BIT.set(0o001);
        let search = [".set.export-1-2-3", "files"].map(end);
        fs::remove_dir_all(&work).unwrap();
        let line = "the file system gave the entry wider access bits than the export asked for";
        let refused = |entry: PathBuf| (fault(&entry, line), false);
        let of = |name| refused(staging.join(name));
        let own = [of("files"), of("record.json"), of("manifest.json")];
        assert_eq!(
            (&ends[0], &ends[1..]),
            (&refused(staging.clone()), &own[..])
        );
        assert_eq!(search, [refused(staging.clone()), of("files")]);
    }

    /// A copy of a file of 0640 gets 0600 where its group stays another, and 0640 carried, by hand
    /// (second round, C1); no run here makes a directory of a second group.
    #[test]
    fn a_copy_gives_another_group_no_more_than_others() {
        assert_eq!(access(0o640, false, false), 0o600);
        assert_eq!(access(0o640, true, false), 0o640);
    }

    /// A file of 0660 that carries an extended ACL gives its copy 0600, and with none 0660 where
    /// its group is carried, by hand. Rejects a copy whose group takes the ACL's mask.
    #[test]
    fn an_acl_s_mask_gives_the_copy_s_group_no_more_than_others() {
        assert_eq!(access(0o660, true, true), 0o600);
        assert_eq!(access(0o660, true, false), 0o660);
    }

    /// A file of 0644 whose ACL denies a user it names gives its copy 0600, by hand: ahead of the
    /// copy's first byte, where a mode read back as 0644 ends the export, and in the set of a next
    /// export. Rejects a copy that keeps the others' bits, by which that user would read it.
    #[test]
    fn a_copy_of_a_file_with_an_acl_takes_its_owner_s_bits_alone() {
        let work = std::env::temp_dir().join(format!("factory-runtime-acl-{}", std::process::id()));
        fs::create_dir(&work).unwrap();
        let (to, staging, text) = (
            work.join("set"),
            work.join(".set.export-1-2-3"),
            laid(&work),
        );
        // The attribute of `user::rw-, user:<the caller>:---, group::r--, mask::r--, other::r--`.
        let (user, r) = (rustix::process::getuid().as_raw(), 0x4_0000);
        let words = [2, 0x6_0001, !0, 2, user, r | 4, !0, r | 16, !0, r | 32, !0];
        let acl: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        let file = work.join("assignments/ada/form-1.md");
        let none = rustix::fs::XattrFlags::empty();
        if let Err(e) = rustix::fs::setxattr(&file, "system.posix_acl_access", &acl, none) {
            fs::remove_dir_all(&work).unwrap();
            return writeln!(io::stderr(), "acl: skipped: no ACL here: {e}").unwrap();
        }
        let read = async || Ok::<_, String>(text.clone());
        let run = || futures::executor::block_on(export(&to, &staging, read, |_| false));
        READING.set(Some(0o100644));
        let refused = run().is_err();
        READING.set(None);
        let staged = HELD.take().unwrap().metadata().unwrap();
        let (exported, copy) = (run(), fs::metadata(to.join("files/1-form-1.md")).unwrap());
        let modes = [fs::metadata(&file).unwrap(), staged.clone(), copy].map(|m| m.mode() & 0o777);
        fs::remove_dir_all(&work).unwrap();
        assert_eq!(modes.map(|mode| format!("{mode:o}")), ["644", "600", "600"]);
        assert_eq!((staged.len(), refused, exported), (0, true, Ok(())));
    }

    /// Where no `/proc` is mounted, which the lookup's path stands in for, a file's ACL cannot be
    /// asked for, and the file lends its owner's bits alone: 0600 of 0644 and 0700 of 0755, by hand,
    /// though it carries none. Rejects the others' bits kept, which an ACL could have denied.
    #[test]
    fn a_file_whose_acl_cannot_be_asked_for_lends_its_owner_s_bits_alone() {
        let id = std::process::id();
        let work = std::env::temp_dir().join(format!("factory-runtime-unasked-{id}"));
        fs::create_dir(&work).unwrap();
        let [kept, file] = ["kept", "file"].map(|name| File::create(work.join(name)).unwrap());
        PROC.set("/no-proc");
        let lent = [0o644, 0o755].map(|bits| {
            kept.set_permissions(fs::Permissions::from_mode(bits))
                .unwrap();
            let asked = carry(&file, &kept).unwrap();
            format!("{asked:o} {:o}", file.metadata().unwrap().mode())
        });
        PROC.set("/proc");
        fs::remove_dir_all(&work).unwrap();
        assert_eq!(lent, ["600 100600", "700 100700"]);
    }

    /// A request file of 644 whose ACL cannot be asked for, as with no `/proc` or an error of the
    /// lookup, lends 600 and 700, and a replacement of an instruction of 644, handed 644, takes
    /// 600, by hand. Rejects either lending the group's and others' bits that an ACL could deny.
    #[test]
    fn a_request_and_an_instruction_whose_acl_cannot_be_asked_for_lend_their_owner_s_bits() {
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let work = base.join(format!("factory-runtime-unlisted-{}", std::process::id()));
        fs::create_dir(&work).unwrap();
        let file = work.join("file");
        let lent = ["/no-proc", "/dev/null"].map(|proc| {
            fs::write(&file, "{}\n").unwrap();
            fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
            PROC.set(proc);
            let (files, dirs) = crate::update::modes(&file, Some("{}\n"), &work);
            crate::update::replace(&file, "new\n", 0o644).unwrap();
            PROC.set("/proc");
            let mode = fs::metadata(&file).unwrap().mode();
            format!("{files:o} {dirs:o} {mode:o}")
        });
        fs::remove_dir_all(&work).unwrap();
        assert_eq!(lent, ["600 700 100600"; 2]);
    }

    /// The set's directory, its `files/`, `record.json` and the manifest take what the request
    /// file lends, at umask 022 in a child, by hand: 700 and 600 where none stands at its path or
    /// one of 600 does, 750 and 640 for one of 640. Rejects entries at the umask's 755 and 644,
    /// and ones that are the owner's alone whatever the request file's bits.
    #[test]
    fn a_set_s_own_entries_take_the_bits_that_the_request_file_lends() {
        const CHILD: &str = "FACTORY_RUNTIME_SET_MODES";
        let Some(work) = std::env::var_os(CHILD).map(PathBuf::from) else {
            let id = std::process::id();
            let work = std::env::temp_dir().join(format!("factory-runtime-lent-{id}"));
            fs::create_dir(&work).unwrap();
            let child = std::process::Command::new("sh")
                .args(["-c", r#"umask 022 && exec "$@""#, "sh"])
                .arg(std::env::current_exe().unwrap())
                .args(["--exact", "checkpoint::tests::a_set_s_own_entries_take_the_bits_that_the_request_file_lends"])
                .env(CHILD, &work)
                .output();
            fs::remove_dir_all(&work).unwrap();
            let printed = String::from_utf8(child.unwrap().stdout).unwrap();
            return assert!(printed.contains("1 passed"), "{printed}");
        };
        let (text, request) = (laid(&work), work.join("request.json"));
        let record: serde_json::Value = serde_json::from_str(&text).unwrap();
        let lent = [0, 0o600, 0o640].map(|bits| {
            if bits != 0 {
                fs::write(&request, record["request"]["text"].as_str().unwrap()).unwrap();
                fs::set_permissions(&request, fs::Permissions::from_mode(bits)).unwrap();
            }
            let (to, staging) = (
                work.join(format!("set-{bits:o}")),
                work.join(".set.export-1-2-3"),
            );
            let read = async || Ok::<_, String>(text.clone());
            futures::executor::block_on(export(&to, &staging, read, |_| false)).unwrap();
            ["", "files", "record.json", "manifest.json"]
                .map(|name| format!("{:o}", fs::metadata(to.join(name)).unwrap().mode() & 0o777))
        });
        let alone = ["700", "700", "600", "600"];
        assert_eq!(lent, [alone, alone, ["750", "750", "640", "640"]]);
    }

    /// A relative destination is the working directory's, spelled as given, and an absolute one
    /// stays (second round, C15).
    #[test]
    fn a_destination_is_resolved_against_the_working_directory() {
        let here = std::env::current_dir().unwrap().display().to_string();
        let given = resolved(Path::new("a/set/.")).unwrap().into_os_string();
        assert_eq!(given, OsString::from(here + "/a/set/."));
        assert_eq!(resolved(Path::new("/set")), Ok(PathBuf::from("/set")));
    }

    /// The halt of a failed sync behind the rename asks no removal of the staging name the rename
    /// gave up and says in its line that the set stands, a stop asks no removal, and each failure
    /// ahead of the rename asks one (round 1's C5, with W4). Rejects a cleanup by the staging name
    /// behind a published set, a line that leaves a published set unsaid, and `unsynced`
    /// returning a failure ahead of the rename; the run that fails that sync is
    /// `a_sync_that_fails_behind_the_rename_leaves_the_set_whole`.
    #[test]
    fn only_a_failure_ahead_of_the_rename_removes_the_staging_directory() {
        let ahead = Halt::from("a file the record names does not read".to_owned());
        let behind = unsynced(Path::new("set"), io::Error::other("no sync"));
        assert!(ahead.removes_staging());
        assert!(!behind.removes_staging());
        assert!(!Halt::Stopped(Point::Renamed).removes_staging());
        let line = "set: the set stands whole, and the sync of its name failed: no sync";
        assert!(matches!(behind, Halt::Published(said) if said == line));
    }

    /// An empty directory that stands at `to` at the rename is refused with `to` named, and it and
    /// the staged set stay as they were; with nothing there the set takes its place (round 1's C3,
    /// with W3). Rejects a rename that replaces an empty directory.
    #[test]
    fn the_rename_replaces_no_empty_directory() {
        let dir =
            std::env::temp_dir().join(format!("factory-runtime-publish-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let (staging, to) = (dir.join(".set.export"), dir.join("set"));
        fs::create_dir(&staging).unwrap();
        fs::write(staging.join("record.json"), "{}\n").unwrap();
        fs::create_dir(&to).unwrap();
        let refused = publish(&staging, &to, &to);
        let kept = (
            fs::read_dir(&to).unwrap().count(),
            fs::read_to_string(staging.join("record.json")).ok(),
        );
        fs::remove_dir(&to).unwrap();
        let published = publish(&staging, &to, &to);
        let placed = fs::read_to_string(to.join("record.json")).ok();
        let left = staging.exists();
        fs::remove_dir_all(&dir).unwrap();
        let line = format!("{}: File exists (os error 17)", to.display());
        assert_eq!(refused, Err(line));
        assert_eq!(kept, (0, Some("{}\n".to_owned())));
        assert_eq!(
            (published, placed, left),
            (Ok(()), Some("{}\n".to_owned()), false)
        );
    }
}
