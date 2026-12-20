//! The activities of the dashboard update: each touches files or runs a process, outside the
//! replayed workflow code.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use temporalio_macros::activities;
use temporalio_sdk::activities::{ActivityContext, ActivityError};
use temporalio_sdk::ApplicationFailure;

use crate::update::record::{Found, Reading};
use crate::update::{
    applier_instruction, assignment_instruction, publish_once, run, verifier_instruction,
    FormatError, Request, RequestFile, RunError, Stage, UpdateResult, APPLY, ASSIGNMENTS, VERIFY,
};

/// The activities, with the two commands the worker runs them on.
pub struct Activities {
    apply: Vec<String>,
    verify: Vec<String>,
}

/// The input of [`Activities::assign`]: the request's file and the name of its present owner.
#[derive(Serialize, Deserialize)]
pub struct Assignment {
    pub(super) file: RequestFile,
    pub(super) name: String,
}

/// The input of [`Activities::reply`]: how the update ended.
#[derive(Serialize, Deserialize)]
pub struct Reply {
    pub(super) file: RequestFile,
    pub(super) answered_by: Option<String>,
    /// The verifier's evidence, or the failed stage with the evidence its final attempt reported.
    pub(super) ended: Result<PathBuf, (Stage, Option<PathBuf>)>,
}

impl Activities {
    /// The worker takes `apply` and `verify` as command argument vectors.
    pub fn new(apply: Vec<String>, verify: Vec<String>) -> Self {
        Activities { apply, verify }
    }
}

#[activities]
impl Activities {
    #[activity]
    pub fn assign(_ctx: ActivityContext, input: Assignment) -> Result<(), ActivityError> {
        let request = &admit(input.file)?;
        if input.name != request.owner() && input.name != request.successor() {
            let refused = format!("{} is neither the owner nor the successor", input.name);
            return Err(ActivityError::application(
                ApplicationFailure::non_retryable(refused),
            ));
        }
        owner_directory(directory(request), &input.name)?;
        let path = request.instruction(&input.name);
        Ok(lay(&path, &assignment_instruction(request, &input.name))?)
    }

    #[activity]
    pub fn apply(
        self: Arc<Self>,
        _ctx: ActivityContext,
        file: RequestFile,
    ) -> Result<PathBuf, ActivityError> {
        let request = admit(file)?;
        let dir = stage_directory(&request, APPLY)?;
        run_stage(
            &self.apply,
            &applier_instruction(&request),
            &dir,
            |evidence| evidence,
        )
    }

    /// Returns what the verifier's evidence states, which a failure carries as well where the
    /// verifier wrote evidence.
    #[activity]
    pub fn verify(
        self: Arc<Self>,
        _ctx: ActivityContext,
        file: RequestFile,
    ) -> Result<Reading, ActivityError> {
        let request = admit(file)?;
        let dir = stage_directory(&request, VERIFY)?;
        run_stage(&self.verify, &verifier_instruction(&request), &dir, reading)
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

/// `run_stage` returns what `read` makes of the evidence, and includes it in the application
/// failure's details only when `failure.evidence_written` is true.
fn run_stage<T: Serialize + Send + Sync + 'static>(
    command: &[String],
    instruction: &str,
    dir: &Path,
    read: impl Fn(PathBuf) -> T,
) -> Result<T, ActivityError> {
    match run(command, instruction, dir) {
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
    let found = match item("found").as_deref() {
        Some("present") => Some(Found::Present),
        Some("absent") => Some(Found::Absent),
        _ => None,
    };
    Reading {
        revision: item("revision"),
        found,
        evidence,
    }
}

fn directory(request: &Request) -> &Path {
    request.result().parent().unwrap_or(Path::new("/"))
}

/// Each activity reads the file it is handed by the one reader, [`Request::parse`], then holds
/// its paths to the runtime's directories by [`Request::check_paths`].
fn admit(file: RequestFile) -> Result<Request, FormatError> {
    let request = Request::parse(file)?;
    request.check_paths()?;
    Ok(request)
}

/// The activity reports a non-retryable failure if `beside/assignments` or
/// `beside/assignments/<name>` is a link.
fn owner_directory(beside: &Path, name: &str) -> Result<PathBuf, ActivityError> {
    let assignments = beside.join(ASSIGNMENTS);
    let owner = assignments.join(name);
    for dir in [&assignments, &owner] {
        refuse_link(dir)?;
    }
    Ok(owner)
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

/// `lay` publishes the instruction once, by the result writer's publication: an existing file at
/// `path` whose bytes match `text.as_bytes()` counts as laid, another entry stays and is refused,
/// a failed read of a file that stands there is reported by the read's error, and the file and
/// its directory are synced before `Ok(())`.
fn lay(path: &Path, text: &str) -> Result<(), FormatError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| FormatError::io(parent, e))?;
    }
    publish_once(path, text, &|bytes| bytes == text.as_bytes())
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
        assert_eq!(
            owner_directory(&dir, "ada").unwrap(),
            dir.join("assignments").join("ada")
        );
        std::os::unix::fs::symlink(dir.join("elsewhere"), dir.join("assignments")).unwrap();
        let refused = owner_directory(&dir, "ada").expect_err("a link at assignments");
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

        lay(&path, "# Assignment\n").unwrap();
        lay(&path, "# Assignment\n").unwrap();
        lay(&path, "# Another assignment\n").expect_err("other bytes stand at the name");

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
        lay(&linked, "another file\n").expect_err("a link stands at the name");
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
        let stands = lay(&held, "# Assignment\n").expect_err("a directory at the name");
        assert!(matches!(&stands, FormatError::Stands { .. }), "{stands:?}");

        let path = dir.join("update-8.md");
        fs::write(&path, "# Assignment\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        let readable = fs::read(&path).is_ok();
        let refused = lay(&path, "# Assignment\n");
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
