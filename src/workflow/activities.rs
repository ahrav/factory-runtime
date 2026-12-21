//! The activities of the dashboard update: each touches files or runs a process, outside the
//! replayed workflow code.

use std::convert::identity;
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use temporalio_macros::activities;
use temporalio_sdk::activities::{ActivityContext, ActivityError};
use temporalio_sdk::ApplicationFailure;

use super::COMMAND_LIMIT;
use crate::update::hold::{self, Hold};
use crate::update::record::{Acted, Reading};
use crate::update::{
    applier_instruction, assignment_instruction, attempts, deepest_standing, install_instruction,
    publish_once, replace, run, stated_authority, sync, sync_directory, verifier_instruction,
    Attempt, Durable, FormatError, Holders, Holding, Request, RequestFile, RunError, Stage,
    UpdateResult, APPLY, INSTALL, STATUS, VERIFY,
};

/// The applier's status for a refusal at the target (the parent's D4).
const REFUSED: i32 = 3;

/// The activities, with the two commands the worker runs them on and the holders file it read
/// at its start, the default where it was given none.
pub struct Activities {
    apply: Vec<String>,
    verify: Vec<String>,
    holders: Holders,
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
    /// The verifier's evidence, or the failed stage with the evidence its final attempt reported.
    pub(super) ended: Result<PathBuf, (Stage, Option<PathBuf>)>,
}

impl Activities {
    /// The worker takes `apply` and `verify` as command argument vectors, and the holders file
    /// it read.
    pub fn new(apply: Vec<String>, verify: Vec<String>, holders: Holders) -> Self {
        Activities {
            apply,
            verify,
            holders,
        }
    }
}

#[activities]
impl Activities {
    /// Resolves the request's address to the holding that the worker's holders file names for
    /// it. Where the file names none, a worker given no file among them, or where the reader
    /// refuses the request, it fails with no further attempt: no holder can answer, and waiting
    /// changes nothing. It reads the request by the one reader and touches no file.
    #[activity]
    pub fn resolve(
        self: Arc<Self>,
        _ctx: ActivityContext,
        file: RequestFile,
    ) -> Result<Holding, ActivityError> {
        let request = Request::parse(file).map_err(classified)?;
        let (scope, responsibility) = (request.scope(), request.responsibility());
        let found = self.holders.holding(scope, responsibility).cloned();
        found.ok_or_else(|| {
            let missing = format!(
                "the worker's holders file names no holder of scope {scope} and responsibility \
                 {responsibility}"
            );
            ActivityError::application(ApplicationFailure::non_retryable(missing))
        })
    }

    /// Lays the instruction of the holder the record names: the owner, the successor, or another
    /// name a transfer took.
    #[activity]
    pub fn assign(ctx: ActivityContext, input: Assignment) -> Result<(), ActivityError> {
        let request = &admit(input.file).map_err(classified)?;
        let tries = Tries::of(&ctx);
        tries.carry(&ctx, assigned(request, &input.name, input.version, &tries))
    }

    /// Installs the version at the target by the applier's command, on an instruction with no
    /// change. An install that failed short of a refusal is tried again while its bound stands:
    /// one that runs twice stores one version.
    #[activity]
    pub fn install(
        self: Arc<Self>,
        _ctx: ActivityContext,
        input: Act,
    ) -> Result<PathBuf, ActivityError> {
        let request = admit(input.file).map_err(classified)?;
        let dir = stage_directory(&request, INSTALL)?;
        let instruction = install_instruction(&request, input.version);
        run_applier(&self.apply, &request, &dir, &instruction, true)
    }

    /// Starts the applier at most once across the attempts of one application, which its version
    /// names: an attempt that finds a log in a directory of the application under its version,
    /// behind an applier that started, also one whose worker died behind its start, starts
    /// nothing and ends at once. Ahead of it the attempt takes the hold and looks at the result's
    /// path by [`take_path`], as the laying does.
    #[activity]
    pub fn apply(
        self: Arc<Self>,
        ctx: ActivityContext,
        input: Act,
    ) -> Result<PathBuf, ActivityError> {
        let request = admit(input.file).map_err(classified)?;
        let tries = Tries::of(&ctx);
        let end = take_path(&request, &tries)
            .and_then(|()| application(&self.apply, &request, input.version));
        tries.carry(&ctx, end)
    }

    /// Returns what the verifier's evidence states, which a failure carries as well where the
    /// evidence is a regular file whose syncs passed. A verifier that wrote no evidence did not
    /// judge and is run again; behind `JUDGED` runs that wrote evidence and failed, no further
    /// verifier starts.
    #[activity]
    pub fn verify(
        self: Arc<Self>,
        _ctx: ActivityContext,
        file: RequestFile,
    ) -> Result<Reading, ActivityError> {
        let request = admit(file).map_err(classified)?;
        verification(&self.verify, &request)
    }

    /// Retries with the same `Reply` write the same result to the same path, by [`replied`].
    #[activity]
    pub fn reply(_ctx: ActivityContext, reply: Reply) -> Result<(), ActivityError> {
        let request = &admit(reply.file).map_err(classified)?;
        let result = UpdateResult::of(request.id(), reply.answered_by, reply.ended);
        replied(request, &result)
    }
}

/// The laying's steps for `name` at `version`: a link at the instructions' directories ends it
/// at once; then it takes the hold and looks at the result's path by [`take_path`], and lays the
/// instruction.
fn assigned(request: &Request, name: &str, version: u64, t: &Tries) -> Result<(), ActivityError> {
    holder_directory(&request.instruction(name))?;
    take_path(request, t)?;
    lay_instruction(request, name, version).map_err(classified)
}

/// What an attempt of a laying or an application knows across the attempts of its activity:
/// whether an earlier one's own take linked the hold, from its last heartbeat, which the engine
/// hands the attempt behind a failed one, and whether this one's take linked it, which it records.
#[derive(Default)]
struct Tries {
    linked: bool,
    kept: std::cell::Cell<bool>,
}

impl Tries {
    fn of(ctx: &ActivityContext) -> Tries {
        let linked = ctx.heartbeat_details().deserialize::<bool>().ok().flatten();
        Tries {
            linked: linked.unwrap_or(false),
            ..Tries::default()
        }
    }

    /// Records a hold that this attempt's take linked ahead of its failed `end`.
    fn carry<T>(
        &self,
        ctx: &ActivityContext,
        end: Result<T, ActivityError>,
    ) -> Result<T, ActivityError> {
        if end.is_err() && self.kept.get() {
            let _ = futures::executor::block_on(ctx.record_heartbeat(true));
        }
        end
    }
}

/// The reply's steps: it takes the hold by [`hold::take`], as the laying does, since an update
/// laid under an earlier build, one whose deadline was spent at its first task and one whose hold
/// an operator removed hold nothing until then; it does not end at an entry at the result's path
/// the way the laying does, since its own equal result there settles. Under another's hold it
/// writes nothing and ends at once, unless an equal result of its request stands at the path,
/// which it settles. Behind its result's publication, and behind an end at once at another entry
/// at the result's path, it removes its own hold; a write that is tried again leaves the hold
/// standing.
fn replied(request: &Request, result: &UpdateResult) -> Result<(), ActivityError> {
    holds_directory(request)?;
    match hold::take(request) {
        Ok(_) => {}
        Err(FormatError::Stands { .. }) => {
            return match result.settle_standing(request.result()) {
                Ok(true) => Ok(()),
                Ok(false) => Err(held_by(request)),
                Err(error) => Err(classified(error)),
            };
        }
        Err(error) => return Err(classified(error)),
    }
    let written = write_result(request, result);
    if matches!(written, Ok(()) | Err(FormatError::Stands { .. })) {
        hold::release(request).map_err(classified)?;
    }
    written.map_err(classified)
}

/// Takes the hold of the request's result path, then looks at that path behind every take,
/// linked or equal: another's hold ends the activity at once with the holder named, and an entry
/// at the path ends it at once as well, since a holder that replied and released has left its
/// result there. Behind that entry it first syncs the result's directory, so that the entry's
/// name is durable, then releases only a hold that its own take linked, in this attempt or in an
/// earlier attempt of its activity ([`Tries`]); a take whose link stands notes it, also where the
/// sync behind that link failed.
fn take_path(request: &Request, tries: &Tries) -> Result<(), ActivityError> {
    holds_directory(request)?;
    let taken = hold::take_noting(request, &tries.kept);
    tries.kept.set(tries.kept.get() || tries.linked);
    taken.map_err(|error| match error {
        FormatError::Stands { .. } => held_by(request),
        error => classified(error),
    })?;
    let linked = tries.kept.get();
    let path = request.result();
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(classified(FormatError::io(path, error))),
        Ok(_) => {
            sync_directory(path).map_err(classified)?;
            if linked {
                hold::release(request).map_err(classified)?;
            }
            let ended = format!(
                "{}: an entry stands at the result's path, so this update lays, applies and \
                 writes nothing there",
                path.display()
            );
            Err(failed::<()>(ended, false, None))
        }
    }
}

/// The end at once of an activity under a hold that is not its request's, with its holder named.
fn held_by(request: &Request) -> ActivityError {
    let path = request.hold();
    let by = match Hold::read(&path) {
        Hold::Of(holder) => format!("request {holder} holds the result's path"),
        Hold::Free => "the hold of another request stood there".to_owned(),
        Hold::Unread => "an entry that is no hold of this request stands there".to_owned(),
    };
    let ended = format!(
        "{}: {by}, so this update lays, applies and writes nothing at that path",
        path.display()
    );
    failed::<()>(ended, false, None)
}

/// How many runs of the verifier whose directory holds evidence end the verification.
const JUDGED: usize = 3;

/// The failure of an activity with `message`, carrying `details` where given. With `again` the
/// engine tries the activity again while its bound stands; without, the failure ends it at once,
/// as one that every attempt would meet.
fn failed<T: Serialize + Send + Sync + 'static>(
    message: String,
    again: bool,
    details: Option<T>,
) -> ActivityError {
    let failure = ApplicationFailure::builder(message)
        .non_retryable(!again)
        .maybe_details(details)
        .build();
    ActivityError::application(failure)
}

/// Format-rule refusals and occupied publication paths are terminal. The activity marks I/O
/// errors other than `InvalidFilename` as retryable.
fn classified(error: FormatError) -> ActivityError {
    let again = match &error {
        FormatError::Io { source, .. } => source.kind() != std::io::ErrorKind::InvalidFilename,
        _ => false,
    };
    failed::<()>(error.to_string(), again, None)
}

/// The attempts that the runs in `dir` left; a failed read is a system error, tried again.
fn left(dir: &Path) -> Result<Vec<Attempt>, ActivityError> {
    attempts(dir).map_err(|e| classified(FormatError::io(dir, e)))
}

/// The application of `request` under `version` by `command`, once: a log that an attempt whose
/// instruction states `version`, or states none, left stands for a start of this application,
/// and one under another version for a start of that version's, which the duty moved behind.
fn application(
    command: &[String],
    request: &Request,
    version: u64,
) -> Result<PathBuf, ActivityError> {
    let dir = stage_directory(request, APPLY)?;
    for attempt in left(&dir)? {
        let Some(log) = &attempt.log else { continue };
        let stated = attempt.authority();
        let stated = stated.map_err(|e| classified(FormatError::io(&dir, e)))?;
        if stated.is_none_or(|n| n == version) {
            let started = format!(
                "{}: an applier started for this application already, so no second one starts",
                log.display()
            );
            return Err(failed::<()>(started, false, None));
        }
    }
    let instruction = applier_instruction(request, version);
    run_applier(command, request, &dir, &instruction, false)
}

/// The verification of `request` by `command`: a run that judged no, whose mark reads an exit
/// above 0 beside its evidence, counts, and the `JUDGED`th ends it, also where an earlier
/// attempt's worker died behind it. A run the runner stopped, and one that passed, count for
/// nothing, also where their evidence stands. The verifier's instruction states no version, so
/// the judged runs of a verification that the duty moved over count on in the next holder's.
/// No attempt directory of an earlier build, which
/// would hold evidence with no mark, can stand: within this milestone no update outlives the
/// build that started it, as the specification (issue 13) has it.
fn verification(command: &[String], request: &Request) -> Result<Reading, ActivityError> {
    let dir = stage_directory(request, VERIFY)?;
    let judged: Vec<PathBuf> = left(&dir)?
        .iter()
        .filter_map(|attempt| attempt.judged().transpose())
        .collect::<std::io::Result<_>>()
        .map_err(|e| classified(FormatError::io(&dir, e)))?;
    if let Some(last) = judged.last().filter(|_| judged.len() >= JUDGED) {
        let stood = deepest_standing(request.beside());
        sync_evidence(last, &stood).map_err(classified)?;
        let ended = format!("{} runs of the verifier judged already", judged.len());
        return Err(failed(ended, false, Some(reading(last.to_path_buf()))));
    }
    let instruction = verifier_instruction(request);
    let again = |no: bool| !no || judged.len() + 1 < JUDGED;
    run_stage(command, request, &dir, &instruction, reading).map_err(|run| run.failure(again))
}

/// Lays the instruction of `name` for `request`. Ahead of the publication it syncs each
/// directory from `assignments` up to the result's directory, whether or not this call created
/// it; where the result's directory did not stand at the start, it syncs on up to the deepest
/// directory that did. The publication then syncs the instruction's content and its directory.
/// `Ok` means that the instruction was visible and that each of those syncs returned 0 in this
/// call. The instruction states `version`, the authority version that `name` holds.
fn lay_instruction(request: &Request, name: &str, version: u64) -> Result<(), FormatError> {
    let stood = deepest_standing(request.beside());
    let path = request.instruction(name);
    let owner = path.parent().unwrap_or(Path::new("/"));
    fs::create_dir_all(owner).map_err(|e| FormatError::io(owner, e))?;
    let assignments = owner.parent().unwrap_or(owner);
    sync(Durable::Directories {
        from: assignments,
        upto: &stood,
    })?;
    let own = |version| assignment_instruction(request, name, version);
    lay(&path, &own, version)
}

/// Writes `result` for `request`. Where the result's directory did not stand at the start, it
/// syncs each level above it up to the deepest directory that did, then publishes; the
/// publication syncs the result's content and its directory. `Ok` means that the result was
/// visible and that each of those syncs returned 0 in this call.
fn write_result(request: &Request, result: &UpdateResult) -> Result<(), FormatError> {
    let beside = request.beside();
    let stood = deepest_standing(beside);
    fs::create_dir_all(beside).map_err(|e| FormatError::io(beside, e))?;
    if let Some(above) = beside.parent().filter(|_| stood != beside) {
        sync(Durable::Directories {
            from: above,
            upto: &stood,
        })?;
    }
    result.write(request.result())
}

/// How a stage's run did not pass, which each stage's activity hands the engine by its rule.
enum Unpassed<T> {
    /// No command started, for a system error on the runtime's own files or for want of a
    /// resource, or the wait for the command failed.
    Again(String),
    /// The command cannot start: it holds no word, or its program does not stand or may not be
    /// run.
    Unstartable(String),
    /// The command started and did not pass: it ran to its limit, it ended with a failure, or a
    /// sync behind it failed. `read` holds what its evidence states where it failed with
    /// evidence whose syncs passed, and `code` its exit code where it failed with evidence, also
    /// where a sync of that evidence failed.
    Started {
        message: String,
        read: Option<T>,
        code: Option<i32>,
    },
}

impl<T: Serialize + Send + Sync + 'static> Unpassed<T> {
    /// The activity's failure for this run: tried again where no command started for a system
    /// error or for want of a resource, ended at once where the command cannot start, and where
    /// it started and did not pass, tried again where `again` holds of whether the run judged
    /// no: it failed at an exit above 0 with evidence whose syncs passed.
    fn failure(self, again: impl FnOnce(bool) -> bool) -> ActivityError {
        match self {
            Unpassed::Again(message) => failed::<()>(message, true, None),
            Unpassed::Unstartable(message) => failed::<()>(message, false, None),
            Unpassed::Started {
                message,
                read,
                code,
            } => {
                let again = again(read.is_some() && code > Some(0));
                failed(message, again, read)
            }
        }
    }
}

/// Syncs `evidence`, a regular file, then the run's mark `status` beside it, then each directory
/// from its own up to `stood`: a stage's end that names evidence, and a count of judged runs,
/// stand behind those syncs. Where the evidence path is a symbolic link it returns a
/// `FormatError::io` that names the path, and syncs nothing.
fn sync_evidence(evidence: &Path, stood: &Path) -> Result<(), FormatError> {
    let entry = fs::symlink_metadata(evidence).map_err(|e| FormatError::io(evidence, e))?;
    if !entry.is_file() {
        let problem = "expected a regular file: the syncs reach no name behind a link";
        let linked = std::io::Error::new(std::io::ErrorKind::InvalidInput, problem);
        return Err(FormatError::io(evidence, linked));
    }
    sync(Durable::File {
        path: evidence,
        handle: None,
    })?;
    sync(Durable::File {
        path: &evidence.with_file_name(STATUS),
        handle: None,
    })?;
    sync(Durable::Directories {
        from: evidence.parent().unwrap_or(evidence),
        upto: stood,
    })
}

/// `run_stage` runs `command` for the stage in `dir`, under `runs/<id>/` beside the result of
/// `request`, and returns what `read` makes of the evidence, which a failure carries only where
/// `failure.evidence_written` is true. Wherever the command wrote evidence, it first syncs it by
/// [`sync_evidence`], up to the deepest directory that stood when the call began. A sync that
/// fails ends the call with a message that names the path and carries no evidence. A run that
/// wrote no evidence, ran to its limit or did not start syncs nothing. The command runs in the
/// worker's working directory, and the stage's directory holds the attempt's files. The limit,
/// `COMMAND_LIMIT`, bounds the command alone: the runner stops it there.
///
/// The engine keeps a failure's message in the update's history, which every client of the
/// namespace can read. So the message of a run that failed holds the run's end, as
/// [`crate::update::Failure`] displays it, and the path of the attempt's `output.log`, and no
/// line of the command's output.
fn run_stage<T>(
    command: &[String],
    request: &Request,
    dir: &Path,
    instruction: &str,
    read: impl Fn(PathBuf) -> T,
) -> Result<T, Unpassed<T>> {
    let stood = deepest_standing(request.beside());
    let unsynced = |message| Unpassed::Started {
        message,
        read: None,
        code: None,
    };
    match run(command, instruction, dir, COMMAND_LIMIT) {
        Ok(evidence) => match sync_evidence(&evidence, &stood) {
            Ok(()) => Ok(read(evidence)),
            Err(error) => Err(unsynced(error.to_string())),
        },
        Err(RunError::Failed(failure)) => {
            let message = format!("{failure}; its output stands in {}", failure.log.display());
            let code = failure.status.code().filter(|_| failure.evidence_written);
            if failure.evidence_written {
                if let Err(error) = sync_evidence(&failure.evidence, &stood) {
                    // The message keeps the run's own failure behind the sync's.
                    let message = format!("{error}; the run: {message}");
                    return Err(Unpassed::Started {
                        message,
                        read: None,
                        code,
                    });
                }
            }
            let read = failure
                .evidence_written
                .then(|| read(failure.evidence.clone()));
            Err(Unpassed::Started {
                message,
                read,
                code,
            })
        }
        Err(error) => Err(unpassed(error)),
    }
}

/// How a run that did not end with a status did not pass: it ran to its limit, it cannot start,
/// or no command started, or the wait for it failed.
fn unpassed<T>(error: RunError) -> Unpassed<T> {
    let message = error.to_string();
    match error {
        RunError::Stopped { .. } => Unpassed::Started {
            message,
            read: None,
            code: None,
        },
        RunError::Unstartable(_) => Unpassed::Unstartable(message),
        _ => Unpassed::Again(message),
    }
}

/// `run_applier` runs the applier's `command` in `dir` as [`run_stage`] does, with the same syncs
/// of its evidence, and returns its evidence where it passed. Where the command started and did
/// not pass, the failure's details are the run's [`Acted`], unless it is a failure with no
/// evidence, which no details read the same: a refusal at the target, status 3 with evidence,
/// also where a sync of that evidence failed, which ends the activity at once; or another
/// failure with the evidence it wrote, which is tried again where `again` holds, as an
/// install's is.
fn run_applier(
    command: &[String],
    request: &Request,
    dir: &Path,
    instruction: &str,
    again: bool,
) -> Result<PathBuf, ActivityError> {
    run_stage(command, request, dir, instruction, identity).map_err(|run| match run {
        Unpassed::Started {
            message,
            read,
            code,
        } => {
            let refused = code == Some(REFUSED);
            let ended = if refused {
                Acted::Refused(read)
            } else {
                Acted::Failed(read)
            };
            let details = Some(ended).filter(|ended| *ended != Acted::Failed(None));
            failed(message, again && !refused, details)
        }
        unstarted => unstarted.failure(|_| false),
    })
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

/// The activity reports a non-retryable failure if `holds` beside the result is a link.
fn holds_directory(request: &Request) -> Result<(), ActivityError> {
    let hold = request.hold();
    refuse_link(hold.parent().unwrap_or(&hold))
}

/// `lay` publishes `own(version)`, this request's instruction for this holder, once, by the
/// result writer's publication: an existing file at `path` with its bytes counts as laid and
/// stays; a regular file whose bytes are exactly `own(n)` for the lower version `n` it states is
/// replaced; every other entry, a file that states a higher version among them, stays and is
/// refused; a failed read of a file that stands there is reported by the read's error, and the
/// file and its directory are synced before `Ok(())`. The layings of one name take turns under a
/// lock of its directory, so a late laying of a lower version that read a lower one cannot
/// rename its file over a later version's. The directory of `path` must stand.
fn lay(path: &Path, own: &dyn Fn(u64) -> String, version: u64) -> Result<(), FormatError> {
    let parent = path.parent().unwrap_or(Path::new("/"));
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
        laid => laid.map(drop),
    }
}

#[cfg(test)]
mod order;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::recorder;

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
            r#"{{"version": 0, "id": "update-7", "scope": "reports", "responsibility": "board",
            "target": "board", "change": "Add a row",
            "owner": "ada", "successor": "lin", "duty_deadline_seconds": 5,
            "deadline_seconds": 30, "result": "{result}"}}"#
        );
        fs::write(&file, text).unwrap();
        Request::read(&file).unwrap()
    }

    /// How an activity's failure reaches the engine: whether a later attempt is to come, and
    /// whether it carries details, which the engine alone decodes: `details` reads the details
    /// the activity built as of no encoding, and absent details as none.
    fn handed(error: ActivityError) -> (bool, bool) {
        match error {
            ActivityError::Application(failure) => {
                let carries = !matches!(failure.details::<Reading>(), Ok(None));
                (!failure.is_non_retryable(), carries)
            }
            other => panic!("expected an application failure, found {other:?}"),
        }
    }

    /// A command that notes each start in `starts` beside the stage, writes evidence and ends at
    /// `status`.
    fn noted(dir: &Path, status: u8) -> Vec<String> {
        let starts = dir.join("starts");
        let script = format!(
            "echo started >>'{}'; printf '# Evidence\\n\\n- found: absent\\n' >\"$2\"; exit {status}",
            starts.display()
        );
        vec!["sh".into(), "-c".into(), script, "stage".into()]
    }

    fn starts(dir: &Path) -> usize {
        fs::read_to_string(dir.join("starts")).map_or(0, |s| s.lines().count())
    }

    /// One start of an applier for an application: over a directory of the application that
    /// holds an attempt's log, an attempt starts no command and ends at once, also where that
    /// attempt wrote no evidence, as behind a worker that died behind the start; an applier that
    /// started and failed ends at once; and behind a log whose instruction states a former
    /// version, the application under the next version starts, once (the refusal at the target,
    /// issue 29). Rejects an application that runs again with no look at the log, which
    /// can apply the change twice, one whose failure is tried again, one start for a whole
    /// update, which starts no applier for the duty's next holder, and a look that passes every
    /// log whose instruction states a version.
    #[test]
    fn an_application_whose_directory_holds_a_log_starts_no_applier() {
        let dir = std::env::temp_dir().join(format!("factory-runtime-once-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let request = request_in(&dir, "result.json");
        let failed = application(&noted(&dir, 1), &request, 1).expect_err("an applier at 1");
        let (again, _) = handed(failed);
        let first = starts(&dir);
        let stage = request.runs().join(APPLY);
        fs::remove_dir_all(stage.join("attempt-1")).unwrap();
        fs::create_dir_all(stage.join("attempt-2")).unwrap();
        fs::write(stage.join("attempt-2/output.log"), "").unwrap();
        let refused = application(&noted(&dir, 0), &request, 1).expect_err("a log stands");
        let message = format!("{refused:?}");
        let (refused_again, _) = handed(refused);
        let later = starts(&dir);
        // The duty moved: the log is a start of the application under version 1, and the next
        // holder's application under version 2 starts once.
        let former = "# Apply the change\n\n- authority: 1\n";
        fs::write(stage.join("attempt-2/instruction.md"), former).unwrap();
        let moved = application(&noted(&dir, 0), &request, 2);
        let second = application(&noted(&dir, 0), &request, 2).expect_err("a log under 2");
        let (moved_starts, second_again) = (starts(&dir), handed(second).0);
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            (first, again),
            (1, false),
            "a failed applier is tried again"
        );
        assert!(!refused_again, "an attempt behind a log is tried again");
        assert!(message.contains("attempt-2/output.log"), "{message}");
        assert_eq!(later, 1, "a second applier started");
        let evidence = moved.expect("the application under the next version");
        assert!(evidence.ends_with("apply/attempt-3/evidence.md"));
        assert_eq!(
            (moved_starts, second_again),
            (2, false),
            "an application starts once under each version"
        );
    }

    /// The verification's counts: a verifier that ended with no evidence did not judge and is
    /// tried again with nothing carried; a judged no is tried again with its reading until the
    /// third, which ends it at once; over three judged attempts no verifier starts, and the end
    /// carries a reading, behind the syncs of the last judged run's evidence and mark, the
    /// fourth attempt's here. Rejects a count of runs in place of judged ones, a fourth run, a
    /// verifier with no evidence that ends the verification, and an end over three judged noes
    /// with another run's evidence than the last's, or with that evidence unsynced.
    #[test]
    fn a_verifier_is_run_again_until_three_runs_judged_no() {
        let dir =
            std::env::temp_dir().join(format!("factory-runtime-judged-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let request = request_in(&dir, "result.json");
        let silent = vec!["sh".into(), "-c".into(), "exit 1".into()];
        let unjudged = handed(verification(&silent, &request).expect_err("no evidence"));
        let judged: Vec<(bool, bool)> = (0..3)
            .map(|_| handed(verification(&noted(&dir, 1), &request).expect_err("a no")))
            .collect();
        let ran = starts(&dir);
        recorder::start(None, None);
        let over = handed(verification(&noted(&dir, 0), &request).expect_err("three noes"));
        let synced: Vec<PathBuf> = recorder::take().into_iter().map(|c| c.path).collect();
        let later = starts(&dir);
        let last = request.runs().join("verify/attempt-4");
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(unjudged, (true, false));
        assert_eq!(judged, [(true, true), (true, true), (false, true)]);
        assert_eq!(
            (ran, later),
            (3, 3),
            "a verifier started over three judged noes"
        );
        assert_eq!(over, (false, true));
        let first = [last.join("evidence.md"), last.join("status")];
        assert_eq!(synced.get(..2), Some(&first[..]), "{synced:?}");
    }

    /// Only a judgement counts among the three: behind two judged noes, a run that passed and
    /// whose evidence's sync failed, a verifier that a signal ended behind its evidence, a run
    /// the runner stopped behind its evidence, and a passed run whose worker died behind its
    /// exit 0 each leave the next attempt to run, and it passes. The first two run here and are
    /// tried again; the last two are laid by hand as the stopped run and the dead worker leave
    /// them: evidence and a log, and for the passed run its status 0. Rejects a count of the
    /// directories that hold evidence, which ends the verification `failed` over a verifier that
    /// passed (the pre-PR gate's finding on the count of judged runs), and a count of every
    /// failed run that left evidence, which ends it over a verifier that was killed.
    #[test]
    fn a_run_that_judged_nothing_or_yes_is_no_judged_run() {
        enum Third {
            Unsynced,
            Killed,
            Laid(Option<&'static str>),
        }
        let dir = std::env::temp_dir().join(format!("factory-runtime-mark-{}", std::process::id()));
        let thirds = [
            Third::Unsynced,
            Third::Killed,
            Third::Laid(None),
            Third::Laid(Some("0\n")),
        ];
        let mut ends = Vec::new();
        for (n, third) in thirds.into_iter().enumerate() {
            let dir = dir.join(n.to_string());
            fs::create_dir_all(&dir).unwrap();
            let request = request_in(&dir, "result.json");
            for _ in 0..2 {
                verification(&noted(&dir, 1), &request).expect_err("a no");
            }
            match third {
                Third::Unsynced => {
                    recorder::start(Some(0), None);
                    let unsynced = verification(&noted(&dir, 0), &request);
                    recorder::take();
                    ends.push(handed(unsynced.expect_err("a failed sync")).0);
                }
                Third::Killed => {
                    let mut command = noted(&dir, 0);
                    command[2] = command[2].replace("exit 0", "kill -KILL $$");
                    let killed = verification(&command, &request);
                    ends.push(handed(killed.expect_err("a signal's end")).0);
                }
                Third::Laid(mark) => {
                    let attempt = request.runs().join("verify/attempt-3");
                    fs::create_dir_all(&attempt).unwrap();
                    fs::write(attempt.join("evidence.md"), "# Evidence\n").unwrap();
                    fs::write(attempt.join("output.log"), "").unwrap();
                    if let Some(status) = mark {
                        fs::write(attempt.join("status"), status).unwrap();
                    }
                }
            }
            ends.push(verification(&noted(&dir, 0), &request).is_ok());
        }
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(ends, [true; 6], "tried again, then passed");
    }

    /// If the runner cannot read a judged run's `status` or `evidence.md`, the judged-run count
    /// remains unknown. The runner returns a retryable error with an empty handoff and leaves
    /// the verifier's start count unchanged.
    #[test]
    fn a_judged_run_that_cannot_be_read_holds_the_verifier_back() {
        use std::os::unix::fs::PermissionsExt;
        let closed = |path: &Path| {
            fs::set_permissions(path, fs::Permissions::from_mode(0o000)).unwrap();
            fs::File::open(path).is_err()
        };
        let dir =
            std::env::temp_dir().join(format!("factory-runtime-unread-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("probe"), "").unwrap();
        if !closed(&dir.join("probe")) {
            fs::remove_dir_all(&dir).unwrap();
            eprintln!("mode 000 binds nothing here: case passed over");
            return;
        }
        let mut ends = Vec::new();
        for (n, unread) in ["status", "evidence.md"].into_iter().enumerate() {
            let dir = dir.join(n.to_string());
            fs::create_dir(&dir).unwrap();
            let request = request_in(&dir, "result.json");
            verification(&noted(&dir, 1), &request).expect_err("a no");
            closed(&request.runs().join("verify/attempt-1").join(unread));
            let held = verification(&noted(&dir, 0), &request).expect_err("an unread run");
            ends.push((handed(held), starts(&dir)));
        }
        // When the failed applier's `evidence.md` is unreadable, `application` returns a
        // non-retryable error with an empty handoff and leaves the applier's start count at 1.
        let applied = dir.join("apply");
        fs::create_dir(&applied).unwrap();
        let request = request_in(&applied, "result.json");
        application(&noted(&applied, 1), &request, 1).expect_err("a failed applier");
        closed(&request.runs().join("apply/attempt-1/evidence.md"));
        let ended = application(&noted(&applied, 0), &request, 1).expect_err("a log stands");
        ends.push((handed(ended), starts(&applied)));
        // A log that cannot be looked at, in an attempt's directory that cannot be searched, is
        // no proof that nothing started: `application` returns a retryable error and starts
        // nothing. Rejects a look that takes such a log for none, behind which a second applier
        // starts.
        let attempt = request.runs().join("apply/attempt-1");
        closed(&attempt);
        let unseen = application(&noted(&applied, 0), &request, 1);
        fs::set_permissions(&attempt, fs::Permissions::from_mode(0o700)).unwrap();
        ends.push((handed(unseen.expect_err("a log unseen")), starts(&applied)));
        fs::remove_dir_all(&dir).unwrap();
        let expected = [
            ((true, false), 1),
            ((true, false), 1),
            ((false, false), 1),
            ((true, false), 1),
        ];
        assert_eq!(ends, expected);
    }

    /// A publication's two kinds of error and the reader's refusal: an entry that stands and a
    /// refused field end at once, a system error is tried again. Rejects an end that no retry
    /// cures tried again until its bound (issue 36's row C4).
    #[test]
    fn a_refusal_ends_at_once_and_a_system_error_is_tried_again() {
        let path = Path::new("/results/result.json");
        let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        let field = FormatError::Field {
            field: "owner".into(),
            problem: "expected an id".into(),
        };
        let kinds = [
            FormatError::stands(path),
            field,
            FormatError::io(path, denied),
        ];
        let tried: Vec<bool> = kinds.into_iter().map(|e| handed(classified(e)).0).collect();
        assert_eq!(tried, [false, false, true]);
        // The test expects a 4096-byte path component to trigger a terminal `lay_instruction`
        // error.
        let dir = std::env::temp_dir().join(format!("factory-runtime-long-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let request = request_in(&dir, &format!("{}/result.json", "a".repeat(4096)));
        let laid = lay_instruction(&request, "ada", 1).expect_err("a name too long");
        fs::remove_dir_all(&dir).unwrap();
        assert!(
            !handed(classified(laid)).0,
            "a name too long is tried again"
        );
    }

    /// A run that never started: a program that does not stand ends the application and the
    /// verification at once, with its reason in the attempt's log, and a start refused for want of
    /// a resource, a system error ahead of the start and a verifier stopped at its limit are tried
    /// again, while an applier stopped at its limit ends at once. Rejects a verifier that does not
    /// stand tried until the deadline, and a refusal for want of a resource ended at once.
    #[test]
    fn a_run_that_never_started_is_tried_again_unless_it_cannot_start() {
        let dir =
            std::env::temp_dir().join(format!("factory-runtime-start-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let request = request_in(&dir, "result.json");
        let missing = vec![dir.join("no-such-program").to_str().unwrap().to_owned()];
        let applied = handed(application(&missing, &request, 1).expect_err("no program"));
        let verified = handed(verification(&missing, &request).expect_err("no program"));
        let log = fs::read_to_string(request.runs().join("verify/attempt-1/output.log"));
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!((applied, verified), ((false, false), (false, false)));
        assert!(log.unwrap().starts_with("the runner did not start "));
        let busy = || std::io::Error::from(std::io::ErrorKind::WouldBlock);
        let stopped = || RunError::Stopped {
            limit: std::time::Duration::from_secs(60),
        };
        let tried = |error, started_again| {
            let failure = unpassed::<()>(error).failure(|_| started_again);
            handed(failure).0
        };
        assert!(tried(RunError::Unavailable(busy()), false));
        assert!(tried(RunError::Io(busy()), false));
        assert!(!tried(RunError::Unstartable(busy()), true));
        assert!(tried(stopped(), true), "a stopped verifier");
        assert!(!tried(stopped(), false), "a stopped applier");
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

    /// A link at `holds` beside the result ends the take of a laying or an application and the
    /// reply at once, and nothing is laid through it. Rejects an activity that follows the link.
    #[test]
    fn a_holds_directory_that_is_a_link_ends_the_take_and_the_reply() {
        let dir = hold_dir("holds-link");
        fs::create_dir(dir.join("elsewhere")).unwrap();
        let request = request_in(&dir, "result.json");
        std::os::unix::fs::symlink(dir.join("elsewhere"), dir.join("holds")).unwrap();
        let ends = [take_path(&request), replied(&request, &completed())];
        let laid = fs::read_dir(dir.join("elsewhere")).unwrap().count();
        fs::remove_dir_all(&dir).unwrap();
        for end in ends {
            let refused = format!("{:?}", end.expect_err("a link at holds"));
            assert!(refused.contains("is a link"), "{refused}");
        }
        assert_eq!(laid, 0, "an activity laid a file through the link");
    }

    /// The message of a failed run, which the engine keeps in the update's history, holds the
    /// run's end and the path of the attempt's `output.log`, and no line of the command's output,
    /// which stands in that log; behind an evidence sync that failed it holds the same, with the
    /// sync's error and its path first. Each expected text is written by hand (issue #81).
    /// Rejects a message that carries the runner's display with its last lines at either place,
    /// and one that names no log.
    #[test]
    fn a_failed_runs_message_names_its_end_and_its_log_and_no_line_of_its_output() {
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let dir = base.join(format!("factory-runtime-message-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let request = request_in(&dir, "result.json");
        // The second command leaves a link to its instruction as its evidence: that evidence
        // holds text, and its sync is refused.
        let scripts = [
            "echo a-line; exit 3",
            r#"echo a-line; ln -s "$0" "$1"; exit 3"#,
        ];
        let messages = scripts.map(|script| {
            let command = ["sh", "-c", script].map(String::from);
            let stage = stage_directory(&request, APPLY).unwrap();
            match run_stage(&command, &request, &stage, "# Stage\n", identity) {
                Err(Unpassed::Started { message, .. }) => message,
                _ => panic!("expected a run that started and did not pass"),
            }
        });
        let attempts = [1, 2].map(|n| dir.join(format!("runs/update-7/apply/attempt-{n}")));
        let logs = attempts.clone().map(|attempt| attempt.join("output.log"));
        let printed = logs.clone().map(|log| fs::read_to_string(log).unwrap());
        fs::remove_dir_all(&dir).unwrap();
        let [first, second] = logs.map(|log| format!("; its output stands in {}", log.display()));
        let end = "the process ended with exit status: 3";
        assert_eq!(messages[0], format!("{end} and wrote no evidence{first}"));
        let evidence = attempts[1].join("evidence.md");
        let sync = format!("{}: expected a regular file", evidence.display());
        assert!(messages[1].starts_with(&sync), "{}", messages[1]);
        let run = format!("; the run: {end}{second}");
        assert!(messages[1].ends_with(&run), "{}", messages[1]);
        assert_eq!(printed, ["a-line\n", "a-line\n"]);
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
                Ok(lay_instruction(&request, "ada", 1)?)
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
        let text = r#"{"version": 0, "id": "update-7", "scope": "reports", "responsibility": "board",
            "target": "board", "change": "Add a row",
            "owner": "mira", "successor": "tomas", "duty_deadline_seconds": 5,
            "deadline_seconds": 30, "result": "result.json"}"#;
        fs::write(&path, text).unwrap();
        let handed = |text: &str| -> RequestFile {
            let carried = serde_json::json!({ "path": path.to_str().unwrap(), "text": text });
            serde_json::from_value(carried).unwrap()
        };
        let read = admit(handed(text)).map(|request| request.pair().map(|p| p.owner.clone()));
        let owner = admit(handed(&text.replace(r#""mira""#, r#""../mira""#)));
        let runs = text.replace(r#""result.json""#, r#""runs""#);
        let named = Request::parse(handed(&runs)).map(|_| ());
        let result = admit(handed(&runs));
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(read.unwrap().as_deref(), Some("mira"));
        for (refused, field) in [(owner, "owner"), (result, "result")] {
            let refused = refused.expect_err(field);
            assert_eq!(refused.field(), Some(field), "{refused}");
        }
        assert!(named.is_ok(), "the reader accepts a result named runs");
    }

    /// A standing instruction is replaced only where its bytes are this request's own for this
    /// holder at the lower version they state: the owner's own, laid before the duty went to
    /// another holder and back, is replaced; another request's of the same id that states a
    /// lower version, a file that states a higher one, and the request's own of a higher version,
    /// which a late laying of a lower one meets, stay and the laying is refused (panel
    /// finding C22), which fails the assignment where the record is still at this version, as
    /// `tests/transitions.rs` holds for a laying that fails. Rejects the base's laying, which
    /// judged a standing file by its stated version alone, one that keeps every lower file, and
    /// one that replaces its own instruction of any other version.
    #[test]
    fn lay_replaces_its_own_earlier_instruction_alone() {
        let dir = std::env::temp_dir().join(format!("factory-runtime-ver-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let request = request_in(&dir, "result.json");
        let path = request.instruction("ada");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let own = |version| assignment_instruction(&request, "ada", version);
        let other = |version| own(version).replace("Add a row", "Remove a row");
        lay(&path, &own, 1).unwrap();
        let back = lay(&path, &own, 3).map(|()| fs::read_to_string(&path).unwrap());
        fs::write(&path, other(1)).unwrap();
        let lower = lay(&path, &own, 3).map_err(|e| (e, fs::read_to_string(&path).unwrap()));
        fs::write(&path, other(5)).unwrap();
        let higher = lay(&path, &own, 3).map_err(|e| (e, fs::read_to_string(&path).unwrap()));
        fs::write(&path, own(5)).unwrap();
        let later = lay(&path, &own, 3).map_err(|e| (e, fs::read_to_string(&path).unwrap()));
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(back.unwrap(), own(3), "the owner's own earlier instruction");
        for (laid, kept) in [(lower, other(1)), (higher, other(5)), (later, own(5))] {
            let (refused, standing) = laid.expect_err("no earlier instruction of its own stands");
            assert!(matches!(refused, FormatError::Stands { .. }), "{refused:?}");
            assert_eq!(standing, kept);
        }
    }

    /// The instruction names its result's path (the judges' repair of pull request 48's C15): of
    /// two requests of one id, change and holder at two results of one directory, the second's
    /// instruction stands, and the first's laying behind a transfer away and back is refused and
    /// leaves it. Rejects an instruction that names no result, which the first's laying replaces.
    #[test]
    fn a_laying_behind_a_transfer_back_leaves_another_results_instruction() {
        let dir = hold_dir("two-results");
        let first = request_in(&dir, "first.json");
        let second = request_in(&dir, "second.json");
        lay_instruction(&second, "ada", 1).unwrap();
        let laid = fs::read_to_string(second.instruction("ada")).unwrap();
        lay_instruction(&first, "lin", 2).unwrap();
        let back = lay_instruction(&first, "ada", 3);
        let stands = fs::read_to_string(first.instruction("ada")).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert!(matches!(back, Err(FormatError::Stands { .. })), "{back:?}");
        assert_eq!(stands, laid, "the second's instruction went");
    }

    /// The layings of one name take turns: while another holds the lock of the instruction's
    /// directory a laying waits and lays nothing, and it lays once that lock is released. Rejects
    /// a laying with no turn, whose late lower version can rename its file over a higher one
    /// that came to stand between its read and its publication.
    #[test]
    fn lay_waits_its_turn_under_the_lock_of_its_directory() {
        let dir = std::env::temp_dir().join(format!("factory-runtime-turn-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("update-7.md");
        let turn = fs::File::open(&dir).unwrap();
        turn.lock().unwrap();
        let laying = std::thread::spawn({
            let path = path.clone();
            move || lay(&path, &|_| "# Assignment\n".into(), 1)
        });
        std::thread::sleep(std::time::Duration::from_millis(200));
        let early = path.exists();
        turn.unlock().unwrap();
        let laid = laying.join().unwrap();
        let stands = fs::read_to_string(&path);
        fs::remove_dir_all(&dir).unwrap();
        assert!(!early, "the laying did not wait for its turn");
        laid.unwrap();
        assert_eq!(stands.unwrap(), "# Assignment\n");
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

    use super::order::completed;

    /// A directory of its own for a case of the hold, under the system's temporary directory.
    fn hold_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("factory-runtime-{name}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        dir
    }

    /// The reply under another's hold, group 4: with nothing at the result's path it writes
    /// nothing and ends at once with the holder named; with another entry standing there it ends
    /// at once and leaves the entry; with its own equal result standing there it settles it; the
    /// other's hold stays each time. A reply that held nothing, as that of an update that never
    /// laid and failed at its assignment, takes the hold, writes its result and frees the path.
    /// Rejects a reply that writes under another's hold, one that settles any file at the path as
    /// its own result, behind which an update ends as replied over another's result, one that
    /// checks the hold and does not take it, under which an update that never laid loses its
    /// result, and one that frees the path behind a completed result alone, under which a failed
    /// update's reply leaves it held.
    #[test]
    fn a_reply_writes_under_its_own_hold_alone_and_frees_it() {
        let dir = hold_dir("reply-held");
        let request = request_in(&dir, "result.json");
        let (hold, result) = (request.hold(), request.result().to_path_buf());
        fs::create_dir(hold.parent().unwrap()).unwrap();
        fs::write(&hold, "update-9\n").unwrap();
        let refused = replied(&request, &completed()).expect_err("another's hold");
        let (message, again) = (format!("{refused:?}"), handed(refused).0);
        let unwritten = result.exists();
        fs::write(&result, "a result of another update\n").unwrap();
        let other = replied(&request, &completed()).map_err(|error| handed(error).0);
        let stayed = fs::read_to_string(&result).unwrap();
        fs::remove_file(&result).unwrap();
        completed().write(&result).unwrap();
        let settled = replied(&request, &completed()).map_err(|e| format!("{e:?}"));
        let kept = fs::read_to_string(&hold).unwrap();
        fs::remove_file(&hold).unwrap();
        fs::remove_file(&result).unwrap();
        let failed = UpdateResult::of("update-7", None, Err((Stage::Assignment, None)));
        let unheld = replied(&request, &failed).map_err(|e| format!("{e:?}"));
        let written = UpdateResult::read(&result).map_err(|e| e.to_string());
        let standing = hold.exists();
        fs::remove_dir_all(&dir).unwrap();
        assert!(!again, "a reply under another's hold is tried again");
        assert!(
            message.contains("request update-9 holds the result's path"),
            "{message}"
        );
        assert!(!unwritten, "a result was written under another's hold");
        assert_eq!(
            other,
            Err(false),
            "another entry at the path under another's hold did not end the reply at once"
        );
        assert_eq!(stayed, "a result of another update\n");
        assert_eq!(settled, Ok(()), "its own equal result did not settle");
        assert_eq!(kept, "update-9\n");
        assert_eq!(unheld, Ok(()), "a reply that held nothing wrote no result");
        assert_eq!(written, Ok(failed));
        assert!(!standing, "the reply left its hold");
    }

    /// The order of the result's link and the release: a reply's attempt whose write fails, at
    /// the sync of the result's content ahead of its link, which the recorder fails for every
    /// user, leaves its hold and no result, and the attempt behind it writes the result and
    /// removes the hold; behind a reply that ends at once at another entry at the result's path,
    /// no hold of its own stands. Rejects a release ahead of the result's link.
    #[test]
    fn a_reply_frees_its_hold_behind_its_result_and_keeps_it_while_the_write_is_tried_again() {
        let dir = hold_dir("reply-order");
        let request = request_in(&dir, "result.json");
        hold::take(&request).unwrap();
        recorder::start(None, None);
        replied(&request, &completed()).unwrap();
        let beside = Some(request.beside());
        let staged = recorder::take()
            .iter()
            .position(|c| c.held && c.path.parent() == beside);
        fs::remove_file(request.result()).unwrap();
        hold::take(&request).unwrap();
        recorder::start(Some(staged.expect("no sync of the result's content")), None);
        let refused = replied(&request, &completed());
        recorder::take();
        let (held, unlinked) = (Hold::read(&request.hold()), !request.result().exists());
        let opened = replied(&request, &completed()).map_err(|e| format!("{e:?}"));
        let (written, standing) = (request.result().is_file(), request.hold().exists());
        fs::write(request.result(), "another entry\n").unwrap();
        let other = replied(&request, &completed()).expect_err("another entry stands");
        let left = request.hold().exists();
        fs::remove_dir_all(&dir).unwrap();
        assert!(
            !handed(other).0,
            "an entry at the result's path is tried again"
        );
        assert!(
            !left,
            "a hold of its own stands behind an end at another entry"
        );
        assert!(
            handed(refused.expect_err("a failed sync of the result")).0,
            "not tried again"
        );
        assert!(unlinked, "a result stands behind its failed sync");
        assert_eq!(
            held,
            Hold::Of("update-7".into()),
            "the hold went ahead of the result"
        );
        assert_eq!(opened, Ok(()));
        assert!(
            written && !standing,
            "result {written}, hold standing {standing}"
        );
    }

    /// A laying under another's hold, and one that finds an entry at the result's path behind
    /// its take, end at once and lay nothing, and the second leaves no hold that it took. Rejects
    /// a laying with no take, one with no look at the result's path, under which a request whose
    /// holder replied lays its instruction, and one that keeps a hold it linked behind its own
    /// update's reply, which no later reply removes.
    /// When the result path exists, `take_path` releases only the hold it created.
    #[test]
    fn a_laying_under_another_hold_or_behind_a_result_lays_nothing() {
        let dir = hold_dir("laying-held");
        let request = request_in(&dir, "result.json");
        fs::create_dir(dir.join("holds")).unwrap();
        fs::write(request.hold(), "update-9\n").unwrap();
        let held_again = handed(assigned(&request, "ada", 1).expect_err("another's hold")).0;
        let laid_held = dir.join("assignments").exists();
        fs::remove_file(request.hold()).unwrap();
        fs::write(request.result(), "a result of another update\n").unwrap();
        let behind_again = handed(assigned(&request, "ada", 1).expect_err("a result stands")).0;
        let laid_behind = dir.join("assignments").exists();
        let left = request.hold().exists();
        fs::write(request.hold(), "update-7\n").unwrap();
        let found_again = handed(assigned(&request, "ada", 1).expect_err("a result stands")).0;
        let found = Hold::read(&request.hold());
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            (held_again, behind_again, found_again),
            (false, false, false),
            "a laying is tried again"
        );
        assert!(!laid_held, "an instruction was laid under another's hold");
        assert!(!laid_behind, "an instruction was laid behind a result");
        assert!(!left, "the laying left the hold it took behind a result");
        assert_eq!(
            found,
            Hold::Of("update-7".into()),
            "the laying released a hold that its take found"
        );
    }

    /// A laying that finds an entry at the result's path syncs the result's directory ahead of
    /// its release of the hold: where that sync fails, the laying is tried again and the hold
    /// stands, and the next attempt, handed the note as the engine hands it the heartbeat, frees
    /// it (the check's new finding). Rejects a release ahead of the sync, under which a loss of
    /// power can keep the hold's removal and lose the result's name, and a next attempt that
    /// keeps an equal hold that its earlier attempt linked.
    #[test]
    fn a_laying_behind_a_result_keeps_its_hold_where_the_sync_fails_and_its_next_try_frees_it() {
        use crate::update::recorder;
        let dir = hold_dir("laying-sync");
        let request = request_in(&dir, "result.json");
        fs::write(request.result(), "a result of another update\n").unwrap();
        recorder::start(None, Some(&request.hold()));
        assigned(&request, "ada", 1).expect_err("a result stands");
        let behind = recorder::take()
            .iter()
            .position(|call| call.path == request.beside() && call.stands);
        let index = behind.expect("a sync of the result's directory behind the link");
        recorder::start(Some(index), Some(&request.hold()));
        let t = Tries::default();
        let again = handed(super::assigned(&request, "ada", 1, &t).expect_err("a fault")).0;
        recorder::take();
        let held = Hold::read(&request.hold());
        let next = Tries {
            linked: t.kept.get(),
            ..t
        };
        super::assigned(&request, "ada", 1, &next).expect_err("a result stands");
        let freed = Hold::read(&request.hold());
        fs::remove_dir_all(&dir).unwrap();
        assert!(
            again,
            "a failed sync of the result's directory ends the laying"
        );
        assert_eq!(
            held,
            Hold::Of("update-7".into()),
            "the hold went ahead of the sync"
        );
        assert_eq!(freed, Hold::Free, "the next attempt kept the hold");
    }

    /// A take whose link stands and whose sync of `holds` behind it fails ends its attempt, which
    /// is tried again, and notes the hold as its own, so that the next attempt, handed the note
    /// as the engine hands it the heartbeat, frees the hold at an entry at the result's path (the
    /// hosted reviewer's thread, the lane's review's finding 2); a take that fails ahead of its
    /// link notes nothing. Rejects a take that tells its link only behind that sync, under which
    /// the next attempt reads the equal hold as not its own and the hold stays for good.
    #[test]
    fn a_take_whose_sync_behind_its_link_fails_notes_its_hold_for_the_next_attempt() {
        let dir = hold_dir("take-sync");
        let request = request_in(&dir, "result.json");
        let (hold, holds) = (request.hold(), dir.join("holds"));
        recorder::start(None, Some(&hold));
        hold::take(&request).unwrap();
        let calls = recorder::take();
        let behind = calls.iter().position(|c| c.path == holds && c.stands);
        let ahead = calls.iter().position(|c| c.held);
        hold::release(&request).unwrap();
        let notes = [ahead, behind].map(|at| {
            recorder::start(Some(at.expect("a sync of the take")), None);
            let t = Tries::default();
            let again = super::take_path(&request, &t).map_err(|e| handed(e).0);
            recorder::take();
            (again, t.kept.get(), Hold::read(&hold))
        });
        fs::write(request.result(), "a result of another update\n").unwrap();
        let next = Tries {
            linked: notes[1].1,
            ..Tries::default()
        };
        super::take_path(&request, &next).expect_err("a result stands");
        let freed = Hold::read(&hold);
        fs::remove_dir_all(&dir).unwrap();
        let linked = (Err(true), true, Hold::Of("update-7".into()));
        assert_eq!(
            notes[0],
            (Err(true), false, Hold::Free),
            "ahead of the link"
        );
        assert_eq!(notes[1], linked, "a failed sync behind the link");
        assert_eq!(freed, Hold::Free, "the next attempt kept the hold");
    }

    /// The laying and the take of an attempt with no earlier attempt behind it.
    fn assigned(request: &Request, name: &str, version: u64) -> Result<(), ActivityError> {
        super::assigned(request, name, version, &Tries::default())
    }

    fn take_path(request: &Request) -> Result<(), ActivityError> {
        super::take_path(request, &Tries::default())
    }

    /// A request of `id` from a file of its own in `dir`, with the text of `dir/request.json`,
    /// which [`request_in`] wrote: its result is the same path.
    fn request_of(dir: &Path, id: &str) -> Request {
        let file = dir.join(format!("{id}.json"));
        let text = fs::read_to_string(dir.join("request.json")).unwrap();
        fs::write(&file, text.replace("update-7", id)).unwrap();
        Request::read(&file).unwrap()
    }

    /// Another request's hold behind A's late stages (the check's line on C4): behind A's reply,
    /// A's laying runs late and links a fresh hold; at its sync behind its look, held by the
    /// recorder, A's reply runs again as behind a lost completion and releases it, the result
    /// moves away, and B takes the path. Then A's application runs late and A's reply again. Each
    /// ends at once, B's hold stands behind each, and C's take is refused. Rejects a release of a
    /// hold that names another id, and a take that counts another id's line as its own.
    #[test]
    fn a_late_stage_and_a_reply_run_again_leave_a_later_requests_hold() {
        let dir = hold_dir("late-stages");
        let a = request_in(&dir, "result.json");
        let (b, c) = (request_of(&dir, "update-8"), request_of(&dir, "update-9"));
        replied(&a, &completed()).unwrap();
        recorder::start(None, Some(&a.hold()));
        assigned(&a, "ada", 1).expect_err("a result stands");
        let behind = recorder::take()
            .iter()
            .position(|c| c.path == a.beside() && c.stands);
        let (again, moved, later) = (a.clone(), dir.join("moved.json"), b.clone());
        recorder::start(None, None);
        recorder::on(behind.expect("a sync behind the look"), move || {
            replied(&again, &completed()).unwrap();
            fs::rename(again.result(), moved).unwrap();
            assigned(&later, "ada", 1).unwrap();
        });
        let late: [&dyn Fn() -> Result<(), ActivityError>; 3] =
            [&|| assigned(&a, "ada", 1), &|| take_path(&a), &|| {
                replied(&a, &completed())
            }];
        let ends = late.map(|stage| {
            let ended = stage().map_err(|e| handed(e).0);
            let third = take_path(&c).map_err(|e| handed(e).0);
            (ended, Hold::read(&b.hold()), third)
        });
        recorder::take();
        fs::remove_dir_all(&dir).unwrap();
        for (ended, stands, third) in ends {
            assert_eq!(ended, Err(false), "a late stage of A did not end at once");
            assert_eq!(stands, Hold::Of("update-8".into()), "B's hold went");
            assert_eq!(third, Err(false), "C's take passed beside B's hold");
        }
    }

    /// A's late laying with no later request: behind A's reply and the move of its result, it
    /// takes a fresh hold, finds the path free and lays its instruction, and its hold stands:
    /// the README's limit of a laying that runs behind its update's reply. `request` names such
    /// a file with the step that removes it: `held_path`'s group 3 case on the stack.
    #[test]
    fn a_late_laying_behind_a_moved_result_leaves_its_own_hold() {
        let dir = hold_dir("late-laying");
        let a = request_in(&dir, "result.json");
        replied(&a, &completed()).unwrap();
        fs::rename(a.result(), dir.join("moved.json")).unwrap();
        let late = assigned(&a, "ada", 1).map_err(|e| format!("{e:?}"));
        let (stands, laid) = (Hold::read(&a.hold()), a.instruction("ada").is_file());
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(late, Ok(()));
        assert_eq!(stands, Hold::Of("update-7".into()));
        assert!(laid, "the late laying laid no instruction");
    }
}
