//! The activities of the dashboard update: each touches files or runs a process, outside the
//! replayed workflow code. An install, an application and a read heartbeat while their process
//! runs, and sync the evidence they return ahead of their end, so the record enters an end that
//! the disk holds.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};

use serde::{Deserialize, Serialize};
use temporalio_macros::activities;
use temporalio_sdk::activities::{ActivityContext, ActivityError};
use temporalio_sdk::ApplicationFailure;

use super::HEARTBEAT_INTERVAL;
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
        let text = assignment_instruction(request, &input.name, input.version);
        Ok(lay(&path, &text, input.version)?)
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

/// `run_applier` runs the applier's `command` on `instruction` and returns its evidence where it
/// passed.
/// A failure's details are the run's [`Acted`]: a refusal at the target, status 3 with evidence,
/// or another failure with the evidence it wrote. Evidence it names is synced first.
fn run_applier(
    command: &[String],
    instruction: &str,
    dir: &Path,
) -> Result<PathBuf, ActivityError> {
    match run(command, instruction, dir) {
        Ok(evidence) => durable(&evidence).map(|()| evidence),
        Err(RunError::Failed(failure)) => {
            let evidence = failure.evidence_written.then(|| failure.evidence.clone());
            if let Some(evidence) = &evidence {
                durable(evidence)?;
            }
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
        Err(error) => Err(error.into()),
    }
}

/// `run_stage` returns what `read` makes of the evidence, and includes it in the application
/// failure's details only when `failure.evidence_written` is true. Evidence it names is synced
/// first.
fn run_stage<T: Serialize + Send + Sync + 'static>(
    command: &[String],
    instruction: &str,
    dir: &Path,
    read: impl Fn(PathBuf) -> T,
) -> Result<T, ActivityError> {
    match run(command, instruction, dir) {
        Ok(evidence) => durable(&evidence).map(|()| read(evidence)),
        Err(RunError::Failed(failure)) => {
            if failure.evidence_written {
                durable(&failure.evidence)?;
            }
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

/// What the verifier's evidence at `evidence` states: the value of its first list item
/// `- revision: <value>`, and of its first `- found: <value>` where that is `present` or
/// `absent`. Evidence that cannot be read states neither.
fn reading(evidence: PathBuf) -> Reading {
    let text = fs::read_to_string(&evidence).unwrap_or_default();
    let item = |name: &str| {
        let prefix = format!("- {name}: ");
        text.lines()
            .find_map(|line| line.strip_prefix(&prefix).map(str::to_owned))
    };
    let found = item("found").filter(|found| found == "present" || found == "absent");
    Reading {
        revision: item("revision"),
        found,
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

/// `lay` publishes the instruction of `version` once, by the result writer's publication: an
/// existing file at `path` whose bytes match `text.as_bytes()`, or that states a higher version,
/// counts as laid and stays; a regular file that states a lower version is replaced; another
/// entry stays and is refused; a failed read of a file that stands there is reported by the
/// read's error, and the file and its directory are synced before `Ok(())`. The layings of one
/// name take turns under a lock of its directory, so a late laying of a lower version that read
/// a lower one cannot rename its file over a later version's.
fn lay(path: &Path, text: &str, version: u64) -> Result<(), FormatError> {
    let parent = path.parent().unwrap_or(Path::new("/"));
    fs::create_dir_all(parent).map_err(|e| FormatError::io(parent, e))?;
    let turn = fs::File::open(parent).and_then(|dir| dir.lock().map(|()| dir));
    let _turn = turn.map_err(|e| FormatError::io(parent, e))?;
    let stated = |bytes: &[u8]| stated_authority(&String::from_utf8_lossy(bytes));
    let same =
        |bytes: &[u8]| bytes == text.as_bytes() || stated(bytes).is_some_and(|n| n > version);
    match publish_once(path, text, &same) {
        Err(FormatError::Stands { .. })
            if fs::symlink_metadata(path).is_ok_and(|entry| entry.is_file())
                && fs::read(path)
                    .is_ok_and(|bytes| stated(&bytes).is_some_and(|n| n < version)) =>
        {
            replace(path, text)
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

        lay(&path, "# Assignment\n", 1).unwrap();
        lay(&path, "# Assignment\n", 1).unwrap();
        lay(&path, "# Another assignment\n", 1).expect_err("other bytes stand at the name");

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
        lay(&linked, "another file\n", 1).expect_err("a link stands at the name");
        assert!(linked.symlink_metadata().unwrap().file_type().is_symlink());
        assert_eq!(fs::read_to_string(&sentinel).unwrap(), "another file\n");
        fs::remove_dir_all(&dir).unwrap();
    }

    /// An activity reads the text it is handed: beside a valid request file on disk, a handed
    /// text whose owner is no id is refused by `owner`. Rejects an `admit` that reads the file
    /// at the handed path again.
    #[test]
    fn an_activity_reads_the_text_it_is_handed() {
        let dir =
            std::env::temp_dir().join(format!("factory-runtime-admit-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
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
        let refused = admit(handed(&text.replace(r#""mira""#, r#""../mira""#)));
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(read.unwrap(), "mira");
        let refused = refused.expect_err("an owner that is no id");
        assert_eq!(refused.field(), Some("owner"), "{refused}");
    }

    /// A standing instruction of a higher version stays and counts as laid, and one of a lower
    /// version is replaced. Rejects a laying that refuses the next version's instruction, and a
    /// late one that writes an earlier version over a later one.
    #[test]
    fn lay_keeps_a_higher_version_and_replaces_a_lower_one() {
        let dir = std::env::temp_dir().join(format!("factory-runtime-ver-{}", std::process::id()));
        let path = dir.join("assignments").join("ada").join("update-7.md");
        let text = |version| format!("# Assignment\n\n- authority: {version}\n");
        lay(&path, &text(2), 2).unwrap();
        lay(&path, &text(1), 1).unwrap();
        let kept = fs::read_to_string(&path).unwrap();
        lay(&path, &text(3), 3).unwrap();
        let replaced = fs::read_to_string(&path).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!((kept, replaced), (text(2), text(3)));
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
        let stands = lay(&held, "# Assignment\n", 1).expect_err("a directory at the name");
        assert!(matches!(&stands, FormatError::Stands { .. }), "{stands:?}");

        let path = dir.join("update-8.md");
        fs::write(&path, "# Assignment\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        let readable = fs::read(&path).is_ok();
        let refused = lay(&path, "# Assignment\n", 1);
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
