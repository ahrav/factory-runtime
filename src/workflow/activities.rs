//! The activities of the dashboard update: each touches files or runs a process, outside the
//! replayed workflow code. Each changes nothing twice where Temporal retries it: an instruction
//! is laid again as the same file, the example's applier is idempotent by the request's id, the
//! verifier writes nothing to the target, and an equal result counts as written.
//!
//! A stage's process runs in a directory of its attempt's own, `runs/<id>/<stage>/<attempt>/`
//! beside the result file, as the process runner asks of a caller that bounds a run: a process
//! that outlives its attempt's timeout, which nothing stops, cannot write the evidence of the
//! next attempt.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use temporalio_macros::activities;
use temporalio_sdk::activities::{ActivityContext, ActivityError};

use crate::update::{
    applier_instruction, assignment_instruction, evidence_written, run, verifier_instruction,
    Outcome, Request, Stage, UpdateResult, EVIDENCE,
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
    /// The verifier's evidence, or the stage that failed.
    pub(super) ended: Result<PathBuf, Stage>,
}

impl Activities {
    /// The activities on the applier's and the verifier's commands, each a list of words that
    /// the process runner starts with no shell.
    pub fn new(apply: Vec<String>, verify: Vec<String>) -> Self {
        Activities { apply, verify }
    }
}

#[activities]
impl Activities {
    /// Lays the present owner's instruction as `assignments/<name>/<id>.md` beside the result
    /// file. Laying it completes nothing: an answer does.
    #[activity]
    pub async fn assign(_ctx: ActivityContext, input: Assignment) -> Result<(), ActivityError> {
        let request = &input.request;
        let path = directory(request)
            .join("assignments")
            .join(&input.name)
            .join(format!("{}.md", request.id()));
        Ok(lay(&path, &assignment_instruction(request, &input.name))?)
    }

    /// Runs the applier in its attempt's directory under `runs/<id>/apply/` and returns the path
    /// of its evidence.
    #[activity]
    pub async fn apply(
        self: Arc<Self>,
        ctx: ActivityContext,
        request: Request,
    ) -> Result<PathBuf, ActivityError> {
        let dir = stage_directory(&request, APPLY).join(ctx.info().attempt.to_string());
        run_stage(self.apply.clone(), applier_instruction(&request), dir).await
    }

    /// Runs the verifier in its attempt's directory under `runs/<id>/verify/` and returns the
    /// path of its evidence. The verifier's instruction holds nothing of the applier's evidence.
    #[activity]
    pub async fn verify(
        self: Arc<Self>,
        ctx: ActivityContext,
        request: Request,
    ) -> Result<PathBuf, ActivityError> {
        let dir = stage_directory(&request, VERIFY).join(ctx.info().attempt.to_string());
        run_stage(self.verify.clone(), verifier_instruction(&request), dir).await
    }

    /// Writes the one result: `completed` with the verifier's evidence behind a passed
    /// verification alone, else `failed` with its stage. A failed verification names the
    /// evidence of the last attempt where its verifier wrote its file, and none where it did not.
    #[activity]
    pub async fn reply(_ctx: ActivityContext, reply: Reply) -> Result<(), ActivityError> {
        let request = &reply.request;
        let (outcome, evidence) = match reply.ended {
            Ok(evidence) => (Outcome::Completed, Some(evidence)),
            Err(Stage::Verification) => (
                Outcome::Failed(Stage::Verification),
                latest_evidence(&stage_directory(request, VERIFY)),
            ),
            Err(stage) => (Outcome::Failed(stage), None),
        };
        // The result file names no answer where the assignment failed, and the writer refuses
        // one; an answer that counted as the deadline fired over the assignment goes unnamed.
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
        Ok(result.write(request.result())?)
    }
}

/// Runs `command` on `instruction` in `dir` on a thread of its own, since the process runner
/// blocks until the process ends.
async fn run_stage(
    command: Vec<String>,
    instruction: String,
    dir: PathBuf,
) -> Result<PathBuf, ActivityError> {
    Ok(tokio::task::spawn_blocking(move || run(&command, &instruction, &dir)).await??)
}

/// The directory that holds the result file.
fn directory(request: &Request) -> &Path {
    request.result().parent().unwrap_or(Path::new("/"))
}

/// The directory of a stage's attempts: `runs/<id>/<stage>/` beside the result file.
fn stage_directory(request: &Request, stage: &str) -> PathBuf {
    directory(request)
        .join("runs")
        .join(request.id())
        .join(stage)
}

/// The evidence of the highest-numbered attempt under `stage`, where its process wrote it by the
/// process runner's test of written evidence, and none where it did not: a file an earlier
/// attempt's process wrote late is no evidence of the stage's end.
fn latest_evidence(stage: &Path) -> Option<PathBuf> {
    let latest = fs::read_dir(stage)
        .ok()?
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse::<u32>().ok())
        .max()?;
    let evidence = stage.join(latest.to_string()).join(EVIDENCE);
    evidence_written(&evidence).then_some(evidence)
}

/// Writes `text` to `path` under a temporary name and renames it into place, so a reader sees a
/// whole instruction or none, and laying it again leaves the same file.
fn lay(path: &Path, text: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("md.tmp");
    fs::write(&temporary, text)?;
    fs::rename(&temporary, path)
}
