//! The activities of the dashboard update: each touches files or runs a process, outside the
//! replayed workflow code. Each changes nothing twice where Temporal retries it: an instruction
//! is laid again as the same file, the example's applier is idempotent by the request's id, the
//! verifier writes nothing to the target, and an equal result counts as written.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use temporalio_macros::activities;
use temporalio_sdk::activities::{ActivityContext, ActivityError};

use crate::update::{
    applier_instruction, run, verifier_instruction, Outcome, Request, Stage, UpdateResult, EVIDENCE,
};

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
        let text = format!(
            "# Assignment\n\nYou own the dashboard update of request {id}. Answer once you take \
             the duty; the update goes on behind your answer.\n\n- request: {id}\n- change: \
             {change}\n\nThe answer:\n\n    factory-runtime answer --request {id} --as {name}\n",
            id = request.id(),
            change = request.change(),
            name = input.name,
        );
        Ok(lay(&path, &text)?)
    }

    /// Runs the applier in `runs/<id>/apply/` beside the result file and returns the path of its
    /// evidence.
    #[activity]
    pub async fn apply(
        self: Arc<Self>,
        _ctx: ActivityContext,
        request: Request,
    ) -> Result<PathBuf, ActivityError> {
        let instruction = applier_instruction(&request);
        run_stage(
            self.apply.clone(),
            instruction,
            stage_directory(&request, "apply"),
        )
        .await
    }

    /// Runs the verifier in `runs/<id>/verify/` beside the result file and returns the path of
    /// its evidence. The verifier's instruction holds nothing of the applier's evidence.
    #[activity]
    pub async fn verify(
        self: Arc<Self>,
        _ctx: ActivityContext,
        request: Request,
    ) -> Result<PathBuf, ActivityError> {
        let instruction = verifier_instruction(&request);
        run_stage(
            self.verify.clone(),
            instruction,
            stage_directory(&request, "verify"),
        )
        .await
    }

    /// Writes the one result: `completed` with the verifier's evidence behind a passed
    /// verification alone, else `failed` with its stage. A failed verification names the
    /// evidence where the verifier wrote its file.
    #[activity]
    pub async fn reply(_ctx: ActivityContext, reply: Reply) -> Result<(), ActivityError> {
        let request = &reply.request;
        let (outcome, evidence) = match reply.ended {
            Ok(evidence) => (Outcome::Completed, Some(evidence)),
            Err(Stage::Verification) => {
                let evidence = stage_directory(request, "verify").join(EVIDENCE);
                let written = evidence.is_file();
                (
                    Outcome::Failed(Stage::Verification),
                    written.then_some(evidence),
                )
            }
            Err(stage) => (Outcome::Failed(stage), None),
        };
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

/// The directory of a stage's run: `runs/<id>/<stage>/` beside the result file.
fn stage_directory(request: &Request, stage: &str) -> PathBuf {
    directory(request)
        .join("runs")
        .join(request.id())
        .join(stage)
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
