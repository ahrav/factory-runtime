//! The activities of the dashboard update: each touches files or runs a process, outside the
//! replayed workflow code. An install, an application and a read heartbeat while their process
//! runs, make their attempt's files again where a refusal that time can cure met them ahead of
//! the start, and sync the data of the evidence file they name ahead of their end.

use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use temporalio_macros::activities;
use temporalio_sdk::activities::{ActivityContext, ActivityError};
use temporalio_sdk::ApplicationFailure;

use super::{ACTIVITY_TIMEOUT, HEARTBEAT_INTERVAL};
use crate::update::hold::{self, Hold};
use crate::update::record::{Acted, Ended, Reading};
use crate::update::{
    applier_instruction, assignment_instruction, deepest_standing, install_instruction,
    publish_once, replace, run, stated_authority, sync, sync_directory, verifier_instruction,
    Durable, FormatError, Holders, Holding, Request, RequestFile, RunError, UpdateResult, APPLY,
    INSTALL, VERIFY,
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
    /// The verifier's evidence, or the failed stage with what the result states of the target.
    pub(super) ended: Ended,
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
    /// change.
    #[activity]
    pub fn install(
        self: Arc<Self>,
        ctx: ActivityContext,
        input: Act,
    ) -> Result<PathBuf, ActivityError> {
        let request = admit(input.file)?;
        let instruction = install_instruction(&request, input.version);
        let gone = || ctx.is_cancelled();
        let bound = ctx
            .info()
            .deadline
            .map(|until| Bound { until, gone: &gone });
        heartbeating(&ctx, || {
            run_applier(
                &self.apply,
                &request,
                INSTALL,
                &instruction,
                ACTIVITY_TIMEOUT,
                bound,
            )
        })
    }

    /// Applies the change by the applier's command. Ahead of it the attempt takes the hold and
    /// looks at the result's path by [`take_path`], as the laying does.
    #[activity]
    pub fn apply(
        self: Arc<Self>,
        ctx: ActivityContext,
        input: Act,
    ) -> Result<PathBuf, ActivityError> {
        let request = admit(input.file)?;
        let tries = Tries::of(&ctx);
        let instruction = applier_instruction(&request, input.version);
        let gone = || ctx.is_cancelled();
        let bound = ctx
            .info()
            .deadline
            .map(|until| Bound { until, gone: &gone });
        let end = heartbeating(&ctx, || {
            take_path(&request, &tries)?;
            run_applier(
                &self.apply,
                &request,
                APPLY,
                &instruction,
                ACTIVITY_TIMEOUT,
                bound,
            )
        });
        tries.carry(&ctx, end)
    }

    /// Returns what the verifier's evidence states, which a failure carries as well where the
    /// evidence is a regular file whose syncs passed.
    #[activity]
    pub fn verify(
        self: Arc<Self>,
        ctx: ActivityContext,
        file: RequestFile,
    ) -> Result<Reading, ActivityError> {
        let request = admit(file)?;
        let instruction = verifier_instruction(&request);
        let gone = || ctx.is_cancelled();
        let bound = ctx
            .info()
            .deadline
            .map(|until| Bound { until, gone: &gone });
        heartbeating(&ctx, || {
            run_stage(
                &self.verify,
                &request,
                VERIFY,
                &instruction,
                ACTIVITY_TIMEOUT,
                bound,
                reading,
            )
        })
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
            Err(ActivityError::application(
                ApplicationFailure::non_retryable(ended),
            ))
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
    ActivityError::application(ApplicationFailure::non_retryable(ended))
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

/// Format-rule refusals and occupied publication paths are terminal, ending the activity at once
/// as an end that every attempt would meet. The activity marks I/O errors that time can cure, by
/// [`curable`], as retryable, which the engine tries again while its bound stands.
fn classified(error: FormatError) -> ActivityError {
    let again = match &error {
        FormatError::Io { source, .. } => curable(source),
        _ => false,
    };
    let failure = ApplicationFailure::builder(error.to_string())
        .non_retryable(!again)
        .build();
    ActivityError::application(failure)
}

/// Whether a system error is tried again, as time can cure it: every one but a name too long for
/// the file system.
fn curable(error: &std::io::Error) -> bool {
    error.kind() != std::io::ErrorKind::InvalidFilename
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

/// Syncs `evidence`, a regular file, then each directory from its own up to `stood`: a stage's end
/// that names evidence stands behind those syncs. Where the evidence path is a symbolic link it
/// returns a `FormatError::io` that names the path, and syncs nothing.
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
    sync(Durable::Directories {
        from: evidence.parent().unwrap_or(evidence),
        upto: stood,
    })
}

/// `run_stage` runs `command` for the stage at `runs/<id>/<stage>` beside the result of
/// `request`, and returns what `read` makes of the evidence; it includes that in the application
/// failure's details only when `failure.evidence_written` is true. Wherever the command wrote
/// evidence, it first syncs the evidence's content and then each directory from the attempt's up
/// to the result's directory, and on up to the deepest directory that stood when the call began:
/// a stage's end that names evidence stands behind those syncs. A sync that fails ends the call
/// with a retryable failure whose message names the path and that carries no evidence. A run
/// that wrote no evidence, ran to its limit or failed to run syncs nothing. The command runs in
/// the worker's working directory, and the stage's directory holds the attempt's files. The
/// limit `limit`, which the activities give as `ACTIVITY_TIMEOUT`, less the time that [`ridden`]
/// rode out ahead of the start, bounds the command alone: the runner stops it there. The syncs
/// behind the command have no bound of their own. `bound` is
/// the attempt's, which the activities take from the engine's context of the attempt.
///
/// The engine keeps a failure's message in the update's history, which every client of the
/// namespace can read. So the message of a run that failed holds the run's end, as
/// [`crate::update::Failure`] displays it, and the path of the attempt's `output.log`, and no
/// line of the command's output.
fn run_stage<T: Serialize + Send + Sync + 'static>(
    command: &[String],
    request: &Request,
    stage: &str,
    instruction: &str,
    limit: Duration,
    bound: Option<Bound<'_>>,
    read: impl Fn(PathBuf) -> T,
) -> Result<T, ActivityError> {
    match staged(command, request, stage, instruction, limit, bound)? {
        Ok(evidence) => Ok(read(evidence)),
        Err(RunError::Failed(failure)) => {
            let details = failure
                .evidence_written
                .then(|| read(failure.evidence.clone()));
            let message = format!("{failure}; its output stands in {}", failure.log.display());
            Err(ActivityError::application(
                ApplicationFailure::builder(message)
                    .maybe_details(details)
                    .build(),
            ))
        }
        Err(stopped @ RunError::Stopped { .. }) => Err(stopped_at_bound(stopped)),
        Err(error) => Err(error.into()),
    }
}

/// The failure of a run that the runner stopped at its limit: its details are [`Acted::Unknown`],
/// so an install, an application and a read stopped there end `unknown`.
fn stopped_at_bound(stopped: RunError) -> ActivityError {
    let ended = Acted::Unknown("it was stopped at its bound".to_owned());
    let failure = ApplicationFailure::builder(stopped.to_string()).details(ended);
    ActivityError::application(failure.build())
}

/// `run_applier` runs the applier's `command` for the stage as [`run_stage`] does, with the same
/// syncs of its evidence, and returns its evidence where it passed. A failure's details are the
/// run's [`Acted`]: a refusal at the target, status 3 with evidence, another failure with the
/// evidence it wrote, or a run the runner stopped at its limit, of unknown end.
fn run_applier(
    command: &[String],
    request: &Request,
    stage: &str,
    instruction: &str,
    limit: Duration,
    bound: Option<Bound<'_>>,
) -> Result<PathBuf, ActivityError> {
    let (message, ended) = match staged(command, request, stage, instruction, limit, bound)? {
        Ok(evidence) => return Ok(evidence),
        Err(RunError::Failed(failure)) => {
            let evidence = failure.evidence_written.then(|| failure.evidence.clone());
            let ended = match evidence {
                Some(evidence) if failure.status.code() == Some(REFUSED) => {
                    Acted::Refused(Some(evidence))
                }
                evidence => Acted::Failed(evidence),
            };
            let message = format!("{failure}; its output stands in {}", failure.log.display());
            (message, ended)
        }
        Err(stopped @ RunError::Stopped { .. }) => return Err(stopped_at_bound(stopped)),
        Err(error) => return Err(error.into()),
    };
    let refused = matches!(ended, Acted::Refused(_));
    Err(ActivityError::application(
        ApplicationFailure::builder(message)
            .details(ended)
            .non_retryable(refused)
            .build(),
    ))
}

/// Runs `command` for the stage and syncs the evidence it wrote, as [`run_stage`] states: the
/// evidence of a run that passed, or the failed run, whose evidence, where it wrote some, synced,
/// or the run the runner stopped at its limit, `limit`; its run comes by [`ridden`] within
/// `bound`.
/// A refusal of the applier whose syncs fail stays a refusal, not run again, with no evidence.
fn staged(
    command: &[String],
    request: &Request,
    stage: &str,
    instruction: &str,
    limit: Duration,
    bound: Option<Bound<'_>>,
) -> Result<Result<PathBuf, RunError>, ActivityError> {
    let dir = stage_directory(request, stage)?;
    let stood = deepest_standing(request.beside());
    match ridden(bound, limit, |left| run(command, instruction, &dir, left)) {
        Ok(evidence) => {
            sync_evidence(&evidence, &stood)?;
            Ok(Ok(evidence))
        }
        Err(RunError::Failed(failure)) => {
            let message = format!("{failure}; its output stands in {}", failure.log.display());
            if failure.evidence_written {
                if let Err(error) = sync_evidence(&failure.evidence, &stood) {
                    let refused =
                        matches!(stage, APPLY | INSTALL) && failure.status.code() == Some(REFUSED);
                    // The message keeps the run's own failure behind the sync's.
                    let message = format!("{error}; the run: {message}");
                    let failed = ApplicationFailure::builder(message)
                        .maybe_details(refused.then_some(Acted::Refused(None)))
                        .non_retryable(refused);
                    return Err(ActivityError::application(failed.build()));
                }
            }
            Ok(Err(RunError::Failed(failure)))
        }
        Err(stopped @ RunError::Stopped { .. }) => Ok(Err(stopped)),
        Err(error) => Err(error.into()),
    }
}

/// A working value: how long an action on the target waits between two makings of its attempt's
/// files, where no command started.
const MAKING_AGAIN: Duration = Duration::from_secs(1);

/// What holds an action's attempt for its riding-out: `until`, the attempt's bound, and `gone`,
/// whether the engine let the attempt go, as the answer to its heartbeat tells where its bound
/// passed or the update ended.
#[derive(Clone, Copy)]
struct Bound<'a> {
    until: SystemTime,
    gone: &'a dyn Fn() -> bool,
}

/// The run of an action on the target that `run` makes, within `bound`, its attempt's.
/// Where no command started for a system error that time can cure, on the attempt's directory or
/// its files, or for want of a resource, the run is made again `MAKING_AGAIN` later, while the
/// making behind that one would still stand ahead of the bound's `until` and the engine holds the
/// attempt, so the last refusal reaches the engine a second ahead of the bound: no command
/// started, so nothing is repeated, the attempt's heartbeat goes on meanwhile, and no command
/// starts behind an attempt that the engine let go. Any other end, and the last such refusal, are
/// the stage's: an error that no further try changes, as a name too long for the file system or
/// a command that cannot start, ends the attempt at once with the runner's report. `run` takes
/// the command's limit, `limit` less the time ridden out, so a command that starts behind a
/// riding-out is stopped where the attempt's own 60 seconds end.
fn ridden(
    bound: Option<Bound<'_>>,
    limit: Duration,
    mut run: impl FnMut(Duration) -> Result<PathBuf, RunError>,
) -> Result<PathBuf, RunError> {
    let begun = std::time::Instant::now();
    loop {
        let ended = run(limit.saturating_sub(begun.elapsed()));
        let unstarted = match &ended {
            Err(RunError::Io(error)) => curable(error),
            Err(RunError::Unavailable(_)) => true,
            _ => false,
        };
        let next = SystemTime::now() + MAKING_AGAIN;
        let held = |bound: Bound| next + MAKING_AGAIN < bound.until && !(bound.gone)();
        if !unstarted || !bound.is_some_and(held) {
            return ended;
        }
        std::thread::sleep(MAKING_AGAIN);
        let woke = SystemTime::now();
        if bound.is_some_and(|bound| woke + MAKING_AGAIN >= bound.until || (bound.gone)()) {
            return ended;
        }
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
        Err(FormatError::Stands { .. }) if earlier_stands(path, &earlier)? => replace(path, &text),
        laid => laid.map(drop),
    }
}

/// Whether the entry at `path`, which the publication found standing, is a regular file whose
/// bytes `earlier` takes as this request's earlier instruction; a failed look or read is handed
/// on as the system error it is.
fn earlier_stands(path: &Path, earlier: &dyn Fn(&[u8]) -> bool) -> Result<bool, FormatError> {
    let io = |error| FormatError::io(path, error);
    Ok(fs::symlink_metadata(path).map_err(io)?.is_file() && earlier(&fs::read(path).map_err(io)?))
}

#[cfg(test)]
mod ends;
#[cfg(test)]
mod order;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::{recorder, Stage};
    use std::convert::identity;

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
        // Lines copied from the target as the verifier's instruction asks (the second round's C4).
        let copied = "> - found: absent (request update-7)\n> - revision: r0 (request update-7)\n";
        let path = dir.join("evidence.md");
        fs::write(
            &path,
            format!("# Verification\n\n> {long}\n{copied}\n- revision: r1\n- found: present\n"),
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

    /// How an activity's failure reaches the engine: whether a later attempt is to come.
    fn handed(error: ActivityError) -> bool {
        match error {
            ActivityError::Application(failure) => !failure.is_non_retryable(),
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
        let tried: Vec<bool> = kinds.into_iter().map(|e| handed(classified(e))).collect();
        assert_eq!(tried, [false, false, true]);
        // The test expects a 4096-byte path component to trigger a terminal `lay_instruction`
        // error.
        let dir = std::env::temp_dir().join(format!("factory-runtime-long-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let request = request_in(&dir, &format!("{}/result.json", "a".repeat(4096)));
        let laid = lay_instruction(&request, "ada", 1).expect_err("a name too long");
        fs::remove_dir_all(&dir).unwrap();
        assert!(!handed(classified(laid)), "a name too long is tried again");
    }

    /// A result's directory at the boundary of the longest path that the runner derives under a
    /// stage, `runs/<id>/<stage>/attempt-1/instruction.md`, which no laying and no check of the
    /// request's meets: at 4,095 bytes the stage's command runs, and a byte more ends the stage's
    /// one attempt with the runner's report, no start and no second making, though its bound
    /// stands 10 seconds on: inside a second, with no attempt's directory, which the runner removes
    /// behind the refused write of its instruction. Rejects a name too long made again while the
    /// attempt's bound stands (the ruling on pull request 67, B.3).
    #[test]
    fn a_name_too_long_for_a_runs_own_path_is_not_made_again() {
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let base = base.join(format!("factory-runtime-path-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let mut ends = Vec::new();
        for (stage, over) in [(APPLY, 0), (APPLY, 1), (VERIFY, 0), (VERIFY, 1)] {
            let dir = base.join(format!("{stage}-{over}"));
            let tail = format!("/runs/update-7/{stage}/attempt-1/instruction.md").len();
            let (mut beside, mut need) = (dir.clone(), 4095 + over - tail - dir.as_os_str().len());
            while need > 201 {
                beside.push("d".repeat(100));
                need -= 101;
            }
            beside.push("d".repeat(need - 1));
            fs::create_dir_all(&beside).unwrap();
            let request = request_in(&dir, beside.join("result.json").to_str().unwrap());
            let (command, limit) = (noted(&dir, 0), ACTIVITY_TIMEOUT);
            let until = held(10_000);
            let begun = std::time::Instant::now();
            let ran = match stage {
                APPLY => {
                    let instruction = applier_instruction(&request, 1);
                    let applied =
                        run_applier(&command, &request, APPLY, &instruction, limit, until);
                    applied.map(|_| ())
                }
                _ => {
                    let instruction = verifier_instruction(&request);
                    let read = reading;
                    let verified =
                        run_stage(&command, &request, VERIFY, &instruction, limit, until, read);
                    verified.map(|_| ())
                }
            };
            let made = fs::read_dir(request.runs().join(stage)).map_or(0, |d| d.count());
            let quick = begun.elapsed() < MAKING_AGAIN;
            ends.push((ran.is_ok(), starts(&dir), made, quick));
        }
        fs::remove_dir_all(&base).unwrap();
        let ran = (true, 1, 1, true);
        let refused = (false, 0, 0, true);
        assert_eq!(ends, [ran, refused, ran, refused]);
    }

    /// A making of an attempt's files that the file system refuses twice and then takes starts the
    /// command once, in the one call of the stage that the attempt makes: `runs` takes no name
    /// until 1.5 seconds behind the call, so the makings 1 second apart meet it closed twice, and
    /// the third makes the attempt and starts the applier ahead of the attempt's bound, 10 seconds
    /// on. Rejects an action that ends its attempt at the first refused making, as one whose
    /// command did not start. Passed over where the mode binds nothing, as for root.
    #[test]
    fn a_making_refused_twice_and_then_taken_starts_the_command_once_in_one_attempt() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("factory-runtime-ride-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let request = request_in(&dir, "result.json");
        let runs = dir.join("runs");
        fs::create_dir(&runs).unwrap();
        fs::set_permissions(&runs, fs::Permissions::from_mode(0o555)).unwrap();
        if fs::create_dir(runs.join("probe")).is_ok() {
            fs::remove_dir_all(&dir).unwrap();
            eprintln!("mode 555 binds nothing here: case passed over");
            return;
        }
        let opened = runs.clone();
        let opening = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            fs::set_permissions(&opened, fs::Permissions::from_mode(0o755)).unwrap();
        });
        let until = held(10_000);
        let command = noted(&dir, 0);
        let applied = run_applier(&command, &request, APPLY, "", ACTIVITY_TIMEOUT, until);
        opening.join().unwrap();
        let made = fs::read_dir(request.runs().join(APPLY)).map_or(0, |d| d.count());
        let started = starts(&dir);
        fs::remove_dir_all(&dir).unwrap();
        let evidence = applied.expect("the run behind the third making");
        assert!(
            evidence.ends_with("apply/attempt-1/evidence.md"),
            "{evidence:?}"
        );
        assert_eq!(
            (started, made),
            (1, 1),
            "the starts and the attempts' directories"
        );
    }

    /// A start that the system refuses for want of a resource is tried again 1 second later while
    /// the attempt's bound stands, and the run behind two refusals starts the command once; one
    /// that every try meets ends the attempt with the last refusal a second ahead of its bound,
    /// 2.5 seconds on: tried twice. Rejects such a refusal that ends the attempt at once, and one
    /// made in the last second ahead of the attempt's bound, whose report can reach the engine
    /// behind it, which then ends the attempt with no report (the lane's review, finding 2). The
    /// command behind the two refusals has its limit less the 2 seconds ridden out; rejects a
    /// command that keeps its whole 60 seconds behind them, past its attempt's (finding 3). The
    /// refusals are made here; `tests/start_refused.rs` holds the runner's.
    #[test]
    fn a_start_refused_for_want_of_a_resource_is_tried_again() {
        let dir = std::env::temp_dir().join(format!("factory-runtime-want-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let request = request_in(&dir, "result.json");
        let stage = request.runs().join(VERIFY);
        let command = noted(&dir, 0);
        let wanting = || RunError::Unavailable(std::io::Error::from_raw_os_error(11));
        let mut refusals = 2;
        let mut given = ACTIVITY_TIMEOUT;
        let ran = ridden(held(10_000), ACTIVITY_TIMEOUT, |left| {
            if refusals > 0 {
                refusals -= 1;
                return Err(wanting());
            }
            given = left;
            run(&command, "", &stage, left)
        });
        let started = starts(&dir);
        let mut tries = 0;
        let bound = held(2500);
        let spent = ridden(bound, ACTIVITY_TIMEOUT, |_| {
            tries += 1;
            Err(wanting())
        });
        let ahead = bound.unwrap().until.duration_since(SystemTime::now());
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!((ran.is_ok(), refusals, started), (true, 0, 1));
        assert!(matches!(spent, Err(RunError::Unavailable(_))), "{spent:?}");
        assert_eq!(tries, 2, "the tries ahead of the bound");
        assert!(
            ahead.as_ref().is_ok_and(|a| *a >= MAKING_AGAIN),
            "{ahead:?}"
        );
        assert!(given <= ACTIVITY_TIMEOUT - 2 * MAKING_AGAIN, "{given:?}");
    }

    /// The bound of an attempt `millis` milliseconds on, which the engine holds throughout.
    fn held(millis: u64) -> Option<Bound<'static>> {
        fn held_on() -> bool {
            false
        }
        let until = SystemTime::now() + Duration::from_millis(millis);
        Some(Bound {
            until,
            gone: &held_on,
        })
    }

    /// A making refused once the engine let the attempt go, as the answer to its heartbeat tells
    /// where the update ended, is made no more: the attempt ends with that refusal at once though
    /// its bound stands 10 seconds on, so no command starts behind an attempt that the record no
    /// longer names. Rejects a riding that reads the bound alone, which makes the files again until
    /// the bound and can start the command behind the update's end. Nor is one made behind a sleep
    /// that its worker, held 2 seconds where it first asks the engine, overran past a bound 2.5
    /// seconds on while no word of the engine came; rejects a riding that asks the engine alone
    /// behind its sleep (the hosted reviewer's thread on the riding-out's sleep).
    #[test]
    fn a_making_is_made_no_more_once_the_engine_lets_its_attempt_go() {
        let gone = std::cell::Cell::new(false);
        let let_go = || gone.get();
        let until = SystemTime::now() + Duration::from_secs(10);
        let bound = Some(Bound {
            until,
            gone: &let_go,
        });
        let mut tries = 0;
        let ended = ridden(bound, ACTIVITY_TIMEOUT, |_| {
            tries += 1;
            gone.set(true);
            Err(RunError::Unavailable(std::io::Error::from_raw_os_error(11)))
        });
        assert!(matches!(ended, Err(RunError::Unavailable(_))), "{ended:?}");
        assert_eq!(tries, 1, "the makings behind the attempt's end");
        let asked = std::cell::Cell::new(false);
        let word = || {
            if !asked.replace(true) {
                std::thread::sleep(2 * MAKING_AGAIN);
            }
            false
        };
        let until = SystemTime::now() + Duration::from_millis(2500);
        let bound = Some(Bound { until, gone: &word });
        let mut tries = 0;
        let ended = ridden(bound, ACTIVITY_TIMEOUT, |_| {
            tries += 1;
            Err(RunError::Unavailable(std::io::Error::from_raw_os_error(11)))
        });
        assert!(matches!(ended, Err(RunError::Unavailable(_))), "{ended:?}");
        assert_eq!(tries, 1, "the makings behind the bound in the sleep");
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
            let limit = ACTIVITY_TIMEOUT;
            match run_stage(
                &command,
                &request,
                APPLY,
                "# Stage\n",
                limit,
                None,
                identity,
            ) {
                Err(ActivityError::Application(failure)) => failure.source_error().to_string(),
                other => panic!("expected an application failure, found {other:?}"),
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
        let (message, again) = (format!("{refused:?}"), handed(refused));
        let unwritten = result.exists();
        fs::write(&result, "a result of another update\n").unwrap();
        let other = replied(&request, &completed()).map_err(handed);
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
            !handed(other),
            "an entry at the result's path is tried again"
        );
        assert!(
            !left,
            "a hold of its own stands behind an end at another entry"
        );
        assert!(
            handed(refused.expect_err("a failed sync of the result")),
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
        let held_again = handed(assigned(&request, "ada", 1).expect_err("another's hold"));
        let laid_held = dir.join("assignments").exists();
        fs::remove_file(request.hold()).unwrap();
        fs::write(request.result(), "a result of another update\n").unwrap();
        let behind_again = handed(assigned(&request, "ada", 1).expect_err("a result stands"));
        let laid_behind = dir.join("assignments").exists();
        let left = request.hold().exists();
        fs::write(request.hold(), "update-7\n").unwrap();
        let found_again = handed(assigned(&request, "ada", 1).expect_err("a result stands"));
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
    /// stands, and the next attempt, handed nothing, finds the request's own result at the path
    /// and frees the hold (the check's new finding). Rejects a release ahead of the sync, under
    /// which a loss of power can keep the hold's removal and lose the result's name, and a next
    /// attempt that keeps an equal hold beside its own request's result, which nothing frees.
    #[test]
    fn a_laying_behind_a_result_keeps_its_hold_where_the_sync_fails_and_its_next_try_frees_it() {
        let dir = hold_dir("laying-sync");
        let request = request_in(&dir, "result.json");
        completed().write(request.result()).unwrap();
        recorder::start(None, Some(&request.hold()));
        assigned(&request, "ada", 1).expect_err("a result stands");
        let behind = recorder::take()
            .iter()
            .position(|call| call.path == request.beside() && call.stands);
        let index = behind.expect("a sync of the result's directory behind the link");
        recorder::start(Some(index), Some(&request.hold()));
        let again = handed(assigned(&request, "ada", 1).expect_err("a fault"));
        recorder::take();
        let held = Hold::read(&request.hold());
        assigned(&request, "ada", 1).expect_err("a result stands");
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
    /// is tried again, and leaves its hold; a take that fails ahead of its link leaves none. The
    /// next attempt, handed nothing, finds the request's own result at the path and frees the
    /// hold (the hosted reviewer's thread, the lane's review's finding 2). Rejects a next attempt
    /// that frees only a hold its own take linked, under which the hold stays for good.
    #[test]
    fn a_take_whose_sync_behind_its_link_fails_leaves_its_hold_to_the_next_attempt() {
        let dir = hold_dir("take-sync");
        let request = request_in(&dir, "result.json");
        let (hold, holds) = (request.hold(), dir.join("holds"));
        recorder::start(None, Some(&hold));
        hold::take(&request).unwrap();
        let calls = recorder::take();
        let behind = calls.iter().position(|c| c.path == holds && c.stands);
        let ahead = calls.iter().position(|c| c.held);
        hold::release(&request).unwrap();
        let ends = [ahead, behind].map(|at| {
            recorder::start(Some(at.expect("a sync of the take")), None);
            let again = take_path(&request).map_err(handed);
            recorder::take();
            (again, Hold::read(&hold))
        });
        completed().write(request.result()).unwrap();
        take_path(&request).expect_err("a result stands");
        let freed = Hold::read(&hold);
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(ends[0], (Err(true), Hold::Free), "ahead of the link");
        let linked = (Err(true), Hold::Of("update-7".into()));
        assert_eq!(ends[1], linked, "a failed sync behind the link");
        assert_eq!(freed, Hold::Free, "the next attempt kept the hold");
    }

    /// The steps of an application's attempt, as [`Activities::apply`] runs them: the take and
    /// the look at the result's path, then the applier, with no bound of the engine's.
    fn application(command: &[String], request: &Request) -> Result<PathBuf, ActivityError> {
        take_path(request)?;
        let instruction = applier_instruction(request, 1);
        run_applier(
            command,
            request,
            APPLY,
            &instruction,
            ACTIVITY_TIMEOUT,
            None,
        )
    }

    /// An application whose take linked the hold and failed at the sync of `holds` behind it
    /// starts no applier and leaves its hold; the application that the record opens behind it, a
    /// new activity handed nothing, finds the request's own result at the path, ends at once with
    /// no applier started and frees the hold. Rejects an application that frees only a hold its
    /// own take linked, under which the hold stays behind the update for good.
    #[test]
    fn an_application_behind_a_failed_take_leaves_the_hold_to_the_next_application() {
        let dir = hold_dir("apply-take");
        let request = request_in(&dir, "result.json");
        let command = noted(&dir, 0);
        recorder::start(None, Some(&request.hold()));
        hold::take(&request).unwrap();
        let behind = recorder::take()
            .iter()
            .position(|c| c.path == dir.join("holds") && c.stands);
        hold::release(&request).unwrap();
        recorder::start(Some(behind.expect("a sync behind the link")), None);
        let first = application(&command, &request).map(drop).map_err(handed);
        recorder::take();
        let held = Hold::read(&request.hold());
        completed().write(request.result()).unwrap();
        let next = application(&command, &request).map(drop).map_err(handed);
        let (freed, started) = (Hold::read(&request.hold()), starts(&dir));
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(first, Err(true), "the failed take");
        assert_eq!(
            held,
            Hold::Of("update-7".into()),
            "the first application's hold"
        );
        assert_eq!(next, Err(false), "the next application did not end at once");
        assert_eq!(started, 0, "an applier started");
        assert_eq!(freed, Hold::Free, "the next application kept the hold");
    }

    /// An equal hold beside another request's result at the path stays where a take finds it,
    /// a laying's and an application's alike, for the update's reply, which ends at once at that
    /// result and frees it. Rejects a take that frees an equal hold beside any result that reads,
    /// another request's among them.
    #[test]
    fn an_equal_hold_beside_another_requests_result_stays_for_the_reply() {
        let dir = hold_dir("beside-another");
        let request = request_in(&dir, "result.json");
        hold::take(&request).unwrap();
        let other = UpdateResult {
            id: "update-8".into(),
            ..completed()
        };
        other.write(request.result()).unwrap();
        let ends = [assigned(&request, "ada", 1), take_path(&request)].map(|end| {
            let end = end.map_err(handed);
            (end, Hold::read(&request.hold()))
        });
        let replied = replied(&request, &completed()).map_err(handed);
        let (freed, stayed) = (
            Hold::read(&request.hold()),
            UpdateResult::read(request.result()),
        );
        fs::remove_dir_all(&dir).unwrap();
        for end in ends {
            assert_eq!(
                end,
                (Err(false), Hold::Of("update-7".into())),
                "a take freed it"
            );
        }
        assert_eq!(replied, Err(false), "the reply did not end at once");
        assert_eq!(freed, Hold::Free, "the reply kept the hold");
        assert_eq!(
            stayed.map(|result| result.id).ok(),
            Some("update-8".to_owned())
        );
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
            let ended = stage().map_err(handed);
            let third = take_path(&c).map_err(handed);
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

    /// A second read of a valid lower-version instruction that fails, where the duty came back
    /// to its holder, is handed on as the system error it is and tried again, not as a refusal
    /// of a file that stands, which ends the laying at once (the later round).
    #[test]
    fn a_failed_second_read_of_an_earlier_instruction_is_tried_again() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("factory-runtime-back-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let request = request_in(&dir, "result.json");
        let earlier = assignment_instruction(&request, "ada", 1);
        let path = dir.join("update-7.md");
        fs::write(&path, &earlier).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        let read = earlier_stands(&path, &|bytes| bytes == earlier.as_bytes());
        let readable = fs::read(&path).is_ok();
        fs::remove_dir_all(&dir).unwrap();
        if readable {
            eprintln!("the file reads under mode 000 here, so no read can fail: case passed over");
            return;
        }
        let read = classified(read.expect_err("a failed read"));
        assert!(handed(read), "a failed read ends the laying");
    }
}
