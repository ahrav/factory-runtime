//! The activities of the dashboard update: each touches files or runs a process, outside the
//! replayed workflow code.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use temporalio_macros::activities;
use temporalio_sdk::activities::{ActivityContext, ActivityError};
use temporalio_sdk::ApplicationFailure;

use super::ACTIVITY_TIMEOUT;
use crate::update::{
    applier_instruction, assignment_instruction, publish_once, run, verifier_instruction,
    FormatError, Outcome, Request, RunError, Stage, UpdateResult, ASSIGNMENTS,
};

/// The name of the application's directory under `runs/<id>/`. The runner numbers each run's
/// directory under it, `attempt-<n>`, so a retry and a run that is still alive never share one.
const APPLY: &str = "apply";
/// The name of the verification's directory under `runs/<id>/`, numbered as the application's.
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
        _ctx: ActivityContext,
        request: Request,
    ) -> Result<PathBuf, ActivityError> {
        admit(&request)?;
        let dir = stage_directory(&request, APPLY)?;
        run_stage(&self.apply, &applier_instruction(&request), &dir)
    }

    #[activity]
    pub fn verify(
        self: Arc<Self>,
        _ctx: ActivityContext,
        request: Request,
    ) -> Result<PathBuf, ActivityError> {
        admit(&request)?;
        let dir = stage_directory(&request, VERIFY)?;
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
/// `failure.evidence_written` is true. The command runs for `ACTIVITY_TIMEOUT` at most: the
/// runner stops it there, so the activity returns and frees its slot of the worker.
fn run_stage(command: &[String], instruction: &str, dir: &Path) -> Result<PathBuf, ActivityError> {
    match run(command, instruction, dir, ACTIVITY_TIMEOUT) {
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
        let laid = admit(&request)
            .map_err(ActivityError::from)
            .and_then(|()| owner_directory(directory(&request), "ada"))
            .and_then(|owner| Ok(lay(&owner.join("update-7.md"), "# Assignment\n")?));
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
        let made = admit(&request).and_then(|()| {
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
