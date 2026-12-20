//! The activities of the dashboard update: each touches files or runs a process, outside the
//! replayed workflow code.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use temporalio_macros::activities;
use temporalio_sdk::activities::{ActivityContext, ActivityError};
use temporalio_sdk::ApplicationFailure;

use crate::update::{
    applier_instruction, assignment_instruction, create_temporary, run, sync_directory,
    verifier_instruction, FormatError, Outcome, Request, RunError, Stage, UpdateResult,
    ASSIGNMENTS,
};

/// The name of the application's directory under `runs/<id>/`.
const APPLY: &str = "apply";
/// The name of the verification's directory under `runs/<id>/`.
const VERIFY: &str = "verify";

/// The activities, with the two commands the worker runs them on.
pub struct Activities {
    apply: Vec<String>,
    verify: Vec<String>,
}

/// The input of [`Activities::assign`]: the request and the name of its present owner.
#[derive(Serialize, Deserialize)]
pub struct Assignment {
    pub(super) request: Request,
    pub(super) name: String,
}

/// The input of [`Activities::reply`]: how the update ended.
#[derive(Serialize, Deserialize)]
pub struct Reply {
    pub(super) request: Request,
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
        let request = &input.request;
        admit(request)?;
        if input.name != request.owner() && input.name != request.successor() {
            let refused = format!("{} is neither the owner nor the successor", input.name);
            return Err(ActivityError::application(
                ApplicationFailure::non_retryable(refused),
            ));
        }
        let path =
            owner_directory(directory(request), &input.name)?.join(format!("{}.md", request.id()));
        Ok(lay(&path, &assignment_instruction(request, &input.name))?)
    }

    #[activity]
    pub fn apply(
        self: Arc<Self>,
        ctx: ActivityContext,
        request: Request,
    ) -> Result<PathBuf, ActivityError> {
        admit(&request)?;
        let dir = stage_directory(&request, APPLY).join(ctx.info().attempt.to_string());
        run_stage(&self.apply, &applier_instruction(&request), &dir)
    }

    #[activity]
    pub fn verify(
        self: Arc<Self>,
        ctx: ActivityContext,
        request: Request,
    ) -> Result<PathBuf, ActivityError> {
        admit(&request)?;
        let dir = stage_directory(&request, VERIFY).join(ctx.info().attempt.to_string());
        run_stage(&self.verify, &verifier_instruction(&request), &dir)
    }

    /// Retries with the same `Reply` write the same result to the same path.
    #[activity]
    pub fn reply(_ctx: ActivityContext, reply: Reply) -> Result<(), ActivityError> {
        let request = &reply.request;
        admit(request)?;
        let (outcome, evidence) = match reply.ended {
            Ok(evidence) => (Outcome::Completed, Some(evidence)),
            Err((stage, evidence)) => (Outcome::Failed(stage), evidence),
        };
        // Assignment failure requires `answered_by` to be `None`.
        let answered_by = match outcome {
            Outcome::Failed(Stage::Assignment) => None,
            _ => reply.answered_by,
        };
        let result = UpdateResult {
            id: request.id().to_owned(),
            outcome,
            answered_by,
            evidence,
        };
        if let Some(parent) = request.result().parent() {
            fs::create_dir_all(parent).map_err(|e| FormatError::io(parent, e))?;
        }
        Ok(result.write(request.result())?)
    }
}

/// `run_stage` includes the evidence path in application failure details only when
/// `failure.evidence_written` is true.
fn run_stage(command: &[String], instruction: &str, dir: &Path) -> Result<PathBuf, ActivityError> {
    match run(command, instruction, dir) {
        Ok(evidence) => Ok(evidence),
        Err(RunError::Failed(failure)) => {
            let evidence = failure.evidence_written.then(|| failure.evidence.clone());
            let message = RunError::Failed(failure).to_string();
            Err(ActivityError::application(
                ApplicationFailure::builder(message)
                    .maybe_details(evidence)
                    .build(),
            ))
        }
        Err(error) => Err(error.into()),
    }
}

fn directory(request: &Request) -> &Path {
    request.result().parent().unwrap_or(Path::new("/"))
}

fn admit(request: &Request) -> Result<(), FormatError> {
    request.check()?;
    request.check_paths()
}

/// The activity reports a non-retryable failure if `beside/assignments` or
/// `beside/assignments/<name>` is a link.
fn owner_directory(beside: &Path, name: &str) -> Result<PathBuf, ActivityError> {
    let assignments = beside.join(ASSIGNMENTS);
    let owner = assignments.join(name);
    for dir in [&assignments, &owner] {
        if fs::symlink_metadata(dir).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
            let refused = format!("{} is a link", dir.display());
            return Err(ActivityError::application(
                ApplicationFailure::non_retryable(refused),
            ));
        }
    }
    Ok(owner)
}

fn stage_directory(request: &Request, stage: &str) -> PathBuf {
    request.runs().join(stage)
}

/// `lay` preserves an existing file at `path` and returns `Ok(())` if its bytes match
/// `text.as_bytes()`. It reports a failed read of that file, and a temporary name it could not
/// remove.
fn lay(path: &Path, text: &str) -> Result<(), FormatError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| FormatError::io(parent, e))?;
    }
    let temporary = create_temporary(path, text)?;
    let linked = fs::hard_link(&temporary, path);
    let removed = fs::remove_file(&temporary).map_err(|e| FormatError::io(&temporary, e));
    match linked {
        Ok(()) => removed.and_then(|()| sync_directory(path)),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => match fs::read(path) {
            Ok(bytes) if bytes == text.as_bytes() => removed,
            Ok(_) => Err(FormatError::stands(path)),
            Err(e) => Err(FormatError::io(path, e)),
        },
        Err(e) => Err(FormatError::io(path, e)),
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
        fs::remove_dir_all(&dir).unwrap();
    }

    /// A standing name that cannot be read is reported by the read's error, not as standing.
    #[test]
    fn lay_reports_a_failed_read_of_a_standing_name() {
        let dir = std::env::temp_dir().join(format!("factory-runtime-read-{}", std::process::id()));
        let path = dir.join("update-8.md");
        fs::create_dir_all(&path).unwrap();

        let refused = lay(&path, "# Assignment\n").expect_err("a directory at the name");

        assert!(
            matches!(&refused, FormatError::Io { path: at, .. } if *at == path),
            "{refused:?}"
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}
