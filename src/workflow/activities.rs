//! The activities of the dashboard update: each touches files or runs a process, outside the
//! replayed workflow code. An install, an application and a read heartbeat while their process
//! runs, and sync the data of the evidence file they name ahead of their end.

use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};

use serde::{Deserialize, Serialize};
use temporalio_macros::activities;
use temporalio_sdk::activities::{ActivityContext, ActivityError};
use temporalio_sdk::ApplicationFailure;

use super::{ACTIVITY_TIMEOUT, HEARTBEAT_INTERVAL};
use crate::update::record::{Acted, Ended, Reading};
use crate::update::{
    applier_instruction, assignment_instruction, install_instruction, publish_once, replace, run,
    stated_authority, verifier_instruction, FormatError, Request, RequestFile, RunError,
    UpdateResult, APPLY, INSTALL, VERIFY,
};

/// The applier's status for a refusal at the target (the parent's D4).
const REFUSED: i32 = 3;

/// The activities, with the two commands the worker runs them on.
pub struct Activities {
    apply: Vec<String>,
    verify: Vec<String>,
}

/// The input of [`Activities::assign`]: the request's file, and the name of the duty's holder
/// with the authority version it holds.
#[derive(Serialize, Deserialize)]
pub struct Assignment {
    pub(super) file: RequestFile,
    pub(super) name: String,
    pub(super) version: u64,
}

/// The input of [`Activities::install`] and [`Activities::apply`]: the request's file and the
/// authority version the applier's instruction states.
#[derive(Serialize, Deserialize)]
pub struct Act {
    pub(super) file: RequestFile,
    pub(super) version: u64,
}

/// The input of [`Activities::reply`]: how the update ended.
#[derive(Serialize, Deserialize)]
pub struct Reply {
    pub(super) file: RequestFile,
    pub(super) answered_by: Option<String>,
    /// The verifier's evidence, or the failed stage with what the result states of the target.
    pub(super) ended: Ended,
}

impl Activities {
    /// The worker takes `apply` and `verify` as command argument vectors.
    pub fn new(apply: Vec<String>, verify: Vec<String>) -> Self {
        Activities { apply, verify }
    }
}

#[activities]
impl Activities {
    /// Lays the instruction of the holder the record names, the request's owner or successor or
    /// another name a transfer took.
    #[activity]
    pub fn assign(_ctx: ActivityContext, input: Assignment) -> Result<(), ActivityError> {
        let request = &admit(input.file)?;
        let path = request.instruction(&input.name);
        holder_directory(&path)?;
        let own = |version| assignment_instruction(request, &input.name, version);
        Ok(lay(&path, &own, input.version)?)
    }

    /// Installs the version at the target by the applier's command, on an instruction with no
    /// change.
    #[activity]
    pub fn install(
        self: Arc<Self>,
        ctx: ActivityContext,
        input: Act,
    ) -> Result<PathBuf, ActivityError> {
        let request = admit(input.file)?;
        let dir = stage_directory(&request, INSTALL)?;
        let instruction = install_instruction(&request, input.version);
        heartbeating(&ctx, || run_applier(&self.apply, &instruction, &dir))
    }

    #[activity]
    pub fn apply(
        self: Arc<Self>,
        ctx: ActivityContext,
        input: Act,
    ) -> Result<PathBuf, ActivityError> {
        let request = admit(input.file)?;
        let dir = stage_directory(&request, APPLY)?;
        let instruction = applier_instruction(&request, input.version);
        heartbeating(&ctx, || run_applier(&self.apply, &instruction, &dir))
    }

    /// Returns what the verifier's evidence states, which a failure carries as well where the
    /// verifier wrote evidence.
    #[activity]
    pub fn verify(
        self: Arc<Self>,
        ctx: ActivityContext,
        file: RequestFile,
    ) -> Result<Reading, ActivityError> {
        let request = admit(file)?;
        let dir = stage_directory(&request, VERIFY)?;
        let instruction = verifier_instruction(&request);
        heartbeating(&ctx, || {
            run_stage(&self.verify, &instruction, &dir, reading)
        })
    }

    /// Retries with the same `Reply` write the same result to the same path.
    #[activity]
    pub fn reply(_ctx: ActivityContext, reply: Reply) -> Result<(), ActivityError> {
        let request = &admit(reply.file)?;
        let result = UpdateResult::of(request.id(), reply.answered_by, reply.ended);
        if let Some(parent) = request.result().parent() {
            fs::create_dir_all(parent).map_err(|e| FormatError::io(parent, e))?;
        }
        Ok(result.write(request.result())?)
    }
}

/// `heartbeating` runs `work` while a thread of its own records a heartbeat of the activity
/// every [`HEARTBEAT_INTERVAL`], from the start until `work` returns, so the engine sees the
/// attempt alive while its process runs and ends it where the worker stops or dies.
fn heartbeating<T>(ctx: &ActivityContext, work: impl FnOnce() -> T) -> T {
    let runtime = tokio::runtime::Handle::current();
    let (done, stop) = mpsc::channel::<()>();
    let ctx = ctx.clone();
    std::thread::scope(|scope| {
        scope.spawn(move || loop {
            let _ = runtime.block_on(ctx.record_heartbeat(()));
            if stop.recv_timeout(HEARTBEAT_INTERVAL) != Err(mpsc::RecvTimeoutError::Timeout) {
                return;
            }
        });
        let out = work();
        drop(done);
        out
    })
}

/// `durable` syncs the evidence file at `evidence` ahead of an end that names it.
fn durable(evidence: &Path) -> Result<(), ActivityError> {
    fs::File::open(evidence)
        .and_then(|file| file.sync_all())
        .map_err(|e| FormatError::io(evidence, e).into())
}

/// `run_synced` runs `command` on `instruction` in `dir` for `ACTIVITY_TIMEOUT` at most: the
/// runner stops it there, so the activity returns and frees its slot of the worker. It syncs
/// the evidence the run names, on a pass or on a failure that wrote it, ahead of the end.
fn run_synced(
    command: &[String],
    instruction: &str,
    dir: &Path,
) -> Result<Result<PathBuf, RunError>, ActivityError> {
    let ran = run(command, instruction, dir, ACTIVITY_TIMEOUT);
    match &ran {
        Ok(evidence) => durable(evidence)?,
        Err(RunError::Failed(failure)) if failure.evidence_written => durable(&failure.evidence)?,
        _ => {}
    }
    Ok(ran)
}

/// `run_applier` runs the applier's `command` on `instruction` by [`run_synced`], and returns
/// its evidence where it passed. A failure's details are the run's [`Acted`]: a refusal at the
/// target, status 3 with evidence, another failure with the evidence it wrote, or a run the
/// runner stopped at its limit, of unknown end.
fn run_applier(
    command: &[String],
    instruction: &str,
    dir: &Path,
) -> Result<PathBuf, ActivityError> {
    match run_synced(command, instruction, dir)? {
        Ok(evidence) => Ok(evidence),
        Err(RunError::Failed(failure)) => {
            let evidence = failure.evidence_written.then(|| failure.evidence.clone());
            let ended = match evidence {
                Some(evidence) if failure.status.code() == Some(REFUSED) => {
                    Acted::Refused(evidence)
                }
                evidence => Acted::Failed(evidence),
            };
            let message = RunError::Failed(failure).to_string();
            Err(ActivityError::application(
                ApplicationFailure::builder(message).details(ended).build(),
            ))
        }
        Err(stopped @ RunError::Stopped { .. }) => {
            let ended = Acted::Unknown("it was stopped at its bound".to_owned());
            let failure = ApplicationFailure::builder(stopped.to_string()).details(ended);
            Err(ActivityError::application(failure.build()))
        }
        Err(error) => Err(error.into()),
    }
}

/// `run_stage` runs `command` on `instruction` by [`run_synced`], and returns what `read` makes
/// of the evidence, which the application failure's details include only when
/// `failure.evidence_written` is true.
fn run_stage<T: Serialize + Send + Sync + 'static>(
    command: &[String],
    instruction: &str,
    dir: &Path,
    read: impl Fn(PathBuf) -> T,
) -> Result<T, ActivityError> {
    match run_synced(command, instruction, dir)? {
        Ok(evidence) => Ok(read(evidence)),
        Err(RunError::Failed(failure)) => {
            let details = failure
                .evidence_written
                .then(|| read(failure.evidence.clone()));
            let message = RunError::Failed(failure).to_string();
            Err(ActivityError::application(
                ApplicationFailure::builder(message)
                    .maybe_details(details)
                    .build(),
            ))
        }
        Err(error) => Err(error.into()),
    }
}

/// The most bytes of one line of the evidence that [`reading`] holds at a time: a line longer
/// than this states no item.
const ITEM_BYTES: u64 = 256;

/// What the verifier's evidence at `evidence` states: the value of its first list item
/// `- revision: <value>`, and of its first `- found: <value>` where that is `present` or
/// `absent`. The first line that begins with an item's name gives that item, and states none
/// where it is longer than `ITEM_BYTES` bytes or no UTF-8 text. It holds one such line at a
/// time, so the evidence's size is no bound on the worker's memory, and the value travels in one
/// payload. Evidence that cannot be read to its end states neither.
fn reading(evidence: PathBuf) -> Reading {
    let unread = |evidence| Reading {
        revision: None,
        found: None,
        evidence,
    };
    let Ok(file) = fs::File::open(&evidence) else {
        return unread(evidence);
    };
    // Each item as the first line that begins with its name gives it: `Some(None)` where that
    // line is too long, not UTF-8 text, or, for `found`, of another value.
    let (mut revision, mut found): (Option<Option<String>>, Option<Option<String>>) = (None, None);
    let mut lines = BufReader::new(file);
    let mut line = Vec::new();
    loop {
        line.clear();
        let read = (&mut lines)
            .take(ITEM_BYTES + 1)
            .read_until(b'\n', &mut line);
        match read {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => return unread(evidence),
        }
        let whole = line.len() as u64 <= ITEM_BYTES;
        if !whole && !line.ends_with(b"\n") && lines.skip_until(b'\n').is_err() {
            return unread(evidence);
        }
        let bytes = match line.strip_suffix(b"\n") {
            Some(ended) => ended.strip_suffix(b"\r").unwrap_or(ended),
            None => &line,
        };
        let text = std::str::from_utf8(bytes).ok().filter(|_| whole);
        for (prefix, item) in [("- revision: ", &mut revision), ("- found: ", &mut found)] {
            if item.is_none() && bytes.starts_with(prefix.as_bytes()) {
                *item = Some(text.and_then(|t| t.strip_prefix(prefix)).map(str::to_owned));
            }
        }
    }
    Reading {
        revision: revision.flatten(),
        found: found.flatten().filter(|f| f == "present" || f == "absent"),
        evidence,
    }
}

/// Each activity reads the file it is handed by the one reader, [`Request::parse`], then holds
/// its paths to the runtime's directories by [`Request::check_paths`].
fn admit(file: RequestFile) -> Result<Request, FormatError> {
    let request = Request::parse(file)?;
    request.check_paths()?;
    Ok(request)
}

/// The activity reports a non-retryable failure if the directory of the instruction file
/// `instruction`, `assignments/<name>`, or the `assignments` directory above it is a link.
fn holder_directory(instruction: &Path) -> Result<(), ActivityError> {
    let owner = instruction.parent().unwrap_or(Path::new("/"));
    for dir in [owner.parent().unwrap_or(owner), owner] {
        refuse_link(dir)?;
    }
    Ok(())
}

/// The activity reports a non-retryable failure if `dir`, read without following a link, is a
/// link.
fn refuse_link(dir: &Path) -> Result<(), ActivityError> {
    if fs::symlink_metadata(dir).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
        let refused = format!("{} is a link", dir.display());
        return Err(ActivityError::application(
            ApplicationFailure::non_retryable(refused),
        ));
    }
    Ok(())
}

/// The activity reports a non-retryable failure if `runs` beside the result is a link.
fn stage_directory(request: &Request, stage: &str) -> Result<PathBuf, ActivityError> {
    let runs = request.runs();
    refuse_link(runs.parent().unwrap_or(&runs))?;
    Ok(runs.join(stage))
}

/// `lay` publishes `own(version)`, this request's instruction for this holder, once, by the
/// result writer's publication: an existing file at `path` with its bytes counts as laid and
/// stays; a regular file whose bytes are exactly `own(n)` for the lower version `n` it states is
/// replaced; every other entry, a file that states a higher version among them, stays and is
/// refused; a failed read of a file that stands there is reported by the read's error, and the
/// file and its directory are synced before `Ok(())`. The layings of one name take turns under a
/// lock of its directory, so a late laying of a lower version that read a lower one cannot
/// rename its file over a later version's.
fn lay(path: &Path, own: &dyn Fn(u64) -> String, version: u64) -> Result<(), FormatError> {
    let parent = path.parent().unwrap_or(Path::new("/"));
    fs::create_dir_all(parent).map_err(|e| FormatError::io(parent, e))?;
    let turn = fs::File::open(parent).and_then(|dir| dir.lock().map(|()| dir));
    let _turn = turn.map_err(|e| FormatError::io(parent, e))?;
    let text = own(version);
    // The earlier instruction of this request for this holder: its exact bytes at the version it
    // states, a lower one. Another request's file of the same id, or any other file, is not.
    let earlier = |bytes: &[u8]| {
        let stated = stated_authority(&String::from_utf8_lossy(bytes));
        stated.is_some_and(|n| n < version && bytes == own(n).as_bytes())
    };
    match publish_once(path, &text, &|bytes| bytes == text.as_bytes()) {
        Err(FormatError::Stands { .. })
            if fs::symlink_metadata(path).is_ok_and(|entry| entry.is_file())
                && fs::read(path).is_ok_and(|bytes| earlier(&bytes)) =>
        {
            replace(path, &text)
        }
        laid => laid,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_assignments_directory_that_is_a_link_fails_the_instruction() {
        let dir =
            std::env::temp_dir().join(format!("factory-runtime-owner-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        fs::create_dir(dir.join("elsewhere")).unwrap();
        let instruction = dir.join("assignments").join("ada").join("update-7.md");
        holder_directory(&instruction).unwrap();
        std::os::unix::fs::symlink(dir.join("elsewhere"), dir.join("assignments")).unwrap();
        let refused = holder_directory(&instruction).expect_err("a link at assignments");
        assert!(format!("{refused:?}").contains("is a link"), "{refused:?}");
        fs::remove_dir_all(&dir).unwrap();
    }

    /// The verifier's items stand behind a line of a mebibyte; a revision whose line is
    /// `ITEM_BYTES` long with its end is kept, and one a byte longer is not. Rejects a reading
    /// that copies a revision of any length into the activity's value, which can pass the
    /// engine's payload limit (panel findings C8, C9), and a bound one byte off.
    #[test]
    fn reading_keeps_items_of_a_bounded_length_behind_a_long_line() {
        let dir =
            std::env::temp_dir().join(format!("factory-runtime-reading-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let long = "x".repeat(1 << 20);
        let path = dir.join("evidence.md");
        fs::write(
            &path,
            format!("# Verification\n\n> {long}\n\n- revision: r1\n- found: present\n"),
        )
        .unwrap();
        let read = reading(path.clone());
        // The item's name is 12 bytes and the line's end one: 243 more make a line of 256.
        let [exact, over] = [243, 244].map(|length| {
            let path = dir.join(format!("revision-{length}.md"));
            let items = format!("- revision: {}\n- found: absent\n", "r".repeat(length));
            fs::write(&path, items).unwrap();
            reading(path)
        });
        let first = dir.join("first.md");
        let items = "- revision: r1\n- found: unknown\n- revision: r2\n- found: present\n";
        fs::write(&first, format!("- revision: {}\n{items}", "r".repeat(300))).unwrap();
        let first = reading(first);
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(read.revision.as_deref(), Some("r1"));
        assert_eq!(read.found.as_deref(), Some("present"));
        assert_eq!(exact.revision, Some("r".repeat(243)));
        assert_eq!(over.revision, None);
        assert_eq!(over.found.as_deref(), Some("absent"));
        assert_eq!(
            (first.revision, first.found),
            (None, None),
            "a later item replaced the first"
        );
    }

    /// A request read from a file in `dir` whose `result` is spelled `result`.
    fn request_in(dir: &Path, result: &str) -> Request {
        let file = dir.join("request.json");
        let text = format!(
            r#"{{"version": 0, "id": "update-7", "target": "board", "change": "Add a row",
            "owner": "ada", "successor": "lin", "duty_deadline_seconds": 5,
            "deadline_seconds": 30, "result": "{result}"}}"#
        );
        fs::write(&file, text).unwrap();
        Request::read(&file).unwrap()
    }

    #[test]
    fn a_runs_directory_that_is_a_link_fails_the_stage() {
        let dir = std::env::temp_dir().join(format!("factory-runtime-runs-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        fs::create_dir(dir.join("elsewhere")).unwrap();
        let request = request_in(&dir, "result.json");
        assert_eq!(
            stage_directory(&request, APPLY).unwrap(),
            dir.join("runs").join("update-7").join(APPLY)
        );
        std::os::unix::fs::symlink(dir.join("elsewhere"), dir.join("runs")).unwrap();
        let refused = stage_directory(&request, APPLY).expect_err("a link at runs");
        assert!(format!("{refused:?}").contains("is a link"), "{refused:?}");
        fs::remove_dir_all(&dir).unwrap();
    }

    /// The instruction's path read as `<dir>/sub/../assignments` names nothing while `sub` does
    /// not stand, so its link goes unseen until the instruction's write makes `sub`, and the write
    /// then goes through the link. The request is refused ahead of the instruction instead.
    #[test]
    fn a_result_through_a_directory_that_does_not_stand_lays_no_instruction_through_a_link() {
        let dir =
            std::env::temp_dir().join(format!("factory-runtime-through-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        fs::create_dir(dir.join("elsewhere")).unwrap();
        std::os::unix::fs::symlink(dir.join("elsewhere"), dir.join("assignments")).unwrap();
        let request = request_in(&dir, "sub/../result.json");
        let laid = admit(request.file().clone())
            .map_err(ActivityError::from)
            .and_then(|_| {
                let path = request.instruction("ada");
                holder_directory(&path)?;
                Ok(lay(&path, &|_| "# Assignment\n".into(), 1)?)
            });
        let through = dir.join("elsewhere").join("ada").exists();
        let made = dir.join("sub").exists();
        fs::remove_dir_all(&dir).unwrap();
        assert!(
            !through,
            "the instruction was laid through the link: {laid:?}"
        );
        assert!(!made, "a directory sub was made");
        let refused = laid.expect_err("a result through sub/..");
        assert!(format!("{refused:?}").contains("result"), "{refused:?}");
    }

    /// The reply makes the result's directory as the path is spelled: through `sub/..` that makes
    /// `sub`, which no write fills. The request is refused ahead of it, and no `sub` stands.
    #[test]
    fn a_result_through_a_directory_that_does_not_stand_leaves_no_directory_behind() {
        let dir =
            std::env::temp_dir().join(format!("factory-runtime-behind-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let request = request_in(&dir, "sub/../result.json");
        let made = admit(request.file().clone()).and_then(|_| {
            let parent = request.result().parent().unwrap();
            fs::create_dir_all(parent).map_err(|e| FormatError::io(parent, e))
        });
        let left = dir.join("sub").exists();
        fs::remove_dir_all(&dir).unwrap();
        assert!(!left, "an empty directory sub was left behind: {made:?}");
        let refused = made.expect_err("a result through sub/..");
        assert_eq!(refused.field(), Some("result"), "{refused}");
    }

    /// When `<id>.md.tmp` is a symlink, `lay` preserves the target's contents.
    #[test]
    fn lay_leaves_a_link_at_a_fixed_temporary_name_alone() {
        let dir = std::env::temp_dir().join(format!("factory-runtime-lay-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let owner = dir.join("assignments").join("ada");
        fs::create_dir_all(&owner).unwrap();
        let sentinel = dir.join("sentinel.md");
        fs::write(&sentinel, "another file\n").unwrap();
        std::os::unix::fs::symlink(&sentinel, owner.join("update-7.md.tmp")).unwrap();
        let path = owner.join("update-7.md");

        lay(&path, &|_| "# Assignment\n".into(), 1).unwrap();
        lay(&path, &|_| "# Assignment\n".into(), 1).unwrap();
        lay(&path, &|_| "# Another assignment\n".into(), 1)
            .expect_err("other bytes stand at the name");

        assert_eq!(fs::read_to_string(&sentinel).unwrap(), "another file\n");
        assert!(path.symlink_metadata().unwrap().file_type().is_file());
        assert_eq!(fs::read_to_string(&path).unwrap(), "# Assignment\n");
        let mut names: Vec<String> = fs::read_dir(&owner)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["update-7.md", "update-7.md.tmp"]);

        // A link at the instruction's own name stays and is refused, also where the file behind
        // it holds the instruction's bytes: the publication lays regular files alone.
        let linked = owner.join("update-8.md");
        std::os::unix::fs::symlink(&sentinel, &linked).unwrap();
        lay(&linked, &|_| "another file\n".into(), 1).expect_err("a link stands at the name");
        assert!(linked.symlink_metadata().unwrap().file_type().is_symlink());
        assert_eq!(fs::read_to_string(&sentinel).unwrap(), "another file\n");
        fs::remove_dir_all(&dir).unwrap();
    }

    /// An activity reads the text it is handed, then holds its paths by `check_paths`: beside a
    /// valid request file on disk, a handed text whose owner is no id is refused by `owner`, and
    /// one whose result takes the name of the runtime's directory `runs`, which the reader
    /// accepts, by `result`. Rejects an `admit` that reads the file at the handed path again, and
    /// one that leaves `check_paths` out.
    #[test]
    fn an_activity_reads_the_text_it_is_handed() {
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let dir = (0..)
            .map(|n| base.join(format!("factory-runtime-admit-{}-{n}", std::process::id())))
            .find(|dir| match fs::create_dir(dir) {
                Ok(()) => true,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => false,
                Err(error) => panic!("create {}: {error}", dir.display()),
            })
            .unwrap();
        let path = dir.join("request.json");
        let text = r#"{"version": 0, "id": "update-7", "target": "board", "change": "Add a row",
            "owner": "mira", "successor": "tomas", "duty_deadline_seconds": 5,
            "deadline_seconds": 30, "result": "result.json"}"#;
        fs::write(&path, text).unwrap();
        let handed = |text: &str| -> RequestFile {
            let carried = serde_json::json!({ "path": path.to_str().unwrap(), "text": text });
            serde_json::from_value(carried).unwrap()
        };
        let read = admit(handed(text)).map(|request| request.owner().to_owned());
        let owner = admit(handed(&text.replace(r#""mira""#, r#""../mira""#)));
        let runs = text.replace(r#""result.json""#, r#""runs""#);
        let named = Request::parse(handed(&runs)).map(|_| ());
        let result = admit(handed(&runs));
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(read.unwrap(), "mira");
        for (refused, field) in [(owner, "owner"), (result, "result")] {
            let refused = refused.expect_err(field);
            assert_eq!(refused.field(), Some(field), "{refused}");
        }
        assert!(named.is_ok(), "the reader accepts a result named runs");
    }

    /// A standing instruction is replaced only where its bytes are this request's own for this
    /// holder at the lower version they state: the owner's own, laid before the duty went to
    /// another holder and back, is replaced; another request's of the same id that states a
    /// lower version, and a file that states a higher one, stay and the laying is refused (panel
    /// finding C22), which fails the assignment where the record is still at this version, as
    /// `tests/transitions.rs` holds for a laying that fails. Rejects the base's laying, which
    /// judged a standing file by its stated version alone, and one that keeps every lower file.
    #[test]
    fn lay_replaces_its_own_earlier_instruction_alone() {
        let dir = std::env::temp_dir().join(format!("factory-runtime-ver-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let request = request_in(&dir, "result.json");
        let path = request.instruction("ada");
        let own = |version| assignment_instruction(&request, "ada", version);
        let other = |version| own(version).replace("Add a row", "Remove a row");
        lay(&path, &own, 1).unwrap();
        let back = lay(&path, &own, 3).map(|()| fs::read_to_string(&path).unwrap());
        fs::write(&path, other(1)).unwrap();
        let lower = lay(&path, &own, 3).map_err(|e| (e, fs::read_to_string(&path).unwrap()));
        fs::write(&path, other(5)).unwrap();
        let higher = lay(&path, &own, 3).map_err(|e| (e, fs::read_to_string(&path).unwrap()));
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(back.unwrap(), own(3), "the owner's own earlier instruction");
        for (laid, kept) in [(lower, other(1)), (higher, other(5))] {
            let (refused, standing) = laid.expect_err("another request's instruction stands");
            assert!(matches!(refused, FormatError::Stands { .. }), "{refused:?}");
            assert_eq!(standing, kept);
        }
    }

    /// A regular file standing at the name that cannot be read is reported by the read's error,
    /// not as standing. A directory at the name is no regular file and stands, as the writer's
    /// publication has it.
    #[test]
    fn lay_reports_a_failed_read_of_a_standing_name() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("factory-runtime-read-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let held = dir.join("update-9.md");
        fs::create_dir(&held).unwrap();
        let stands =
            lay(&held, &|_| "# Assignment\n".into(), 1).expect_err("a directory at the name");
        assert!(matches!(&stands, FormatError::Stands { .. }), "{stands:?}");

        let path = dir.join("update-8.md");
        fs::write(&path, "# Assignment\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        let readable = fs::read(&path).is_ok();
        let refused = lay(&path, &|_| "# Assignment\n".into(), 1);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        if readable {
            eprintln!("the file reads under mode 000 here, so no read can fail: case passed over");
            return;
        }
        let refused = refused.expect_err("an unreadable file at the name");
        assert!(
            matches!(&refused, FormatError::Io { path: at, .. } if *at == path),
            "{refused:?}"
        );
    }
}
