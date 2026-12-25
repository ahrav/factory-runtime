//! The activities of the update: each touches files or runs a process, outside the
//! replayed workflow code. An install, an application and a read heartbeat while their process
//! runs, make their attempt's files again where a refusal that time can cure met them ahead of
//! the start, and sync the data of the evidence file they name ahead of their end. A laying and a
//! reply heartbeat while they write.

use std::cell::Cell;
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use temporalio_macros::activities;
use temporalio_sdk::activities::{ActivityContext, ActivityError};
use temporalio_sdk::ApplicationFailure;

use super::{ACTIVITY_TIMEOUT, HEARTBEAT_INTERVAL};
use crate::lines;
use crate::update::hold::{self, Hold};
use crate::update::record::{unnameable, Acted, Ended, Reading};
use crate::update::standing;
use crate::update::{
    applier_instruction, assignment_instruction, deepest_standing, install_instruction,
    moved_notice, named, own_file, publish_once, replace, run_numbered, sync, sync_directory,
    sync_upward, verifier_instruction, Durable, Failure, FormatError, Holders, Holding, Own,
    Request, RequestFile, RunError, Terms, UpdateResult, APPLY, INSTALL, VERIFY,
};

/// The applier's status for a refusal at the target (the parent's D4).
const REFUSED: i32 = 3;
const UNSTOPPED: &str = "its group can run on behind an error of its run";

/// The `#[activities]` macro hands each plain `fn` activity of this file to
/// `tokio::task::spawn_blocking` by a path that names no crate, which resolves to this module
/// (issue 130); an `#[activities]` block in another module would need it in scope as well. The
/// runtime's pool for blocking work queues the work ahead of its thread's start, so a start that
/// the host refuses while no thread of the pool is alive fails the activity and leaves the work
/// to run once the pool next gets a thread. Here each activity's work runs on a thread of its
/// own, in the runtime's context of its hand-over as the pool's were: a start that fails leaves
/// nothing behind, and the activity fails with the start's error, which an install, an
/// application and a read end `failed` by, an attempt that the update counts as any other.
/// The worker's activity slots bound these threads, 100 by `ACTIVITY_SLOTS` of `main.rs`: an attempt that
/// the engine ended keeps its slot until its work returns. Where the macro names the crate, the
/// lint of dead code fails the checks on this unused function.
pub(super) mod tokio {
    pub mod task {
        use futures::channel::oneshot;
        use std::any::Any;
        use std::cell::Cell;
        use std::future::Future;
        use std::panic::{catch_unwind, AssertUnwindSafe};
        use std::{io, time::Instant};

        thread_local! {
            static HANDED: Cell<Option<Instant>> = const { Cell::new(None) };
        }

        /// The moment the work that this thread runs was handed to it, on an activity's thread.
        pub fn handed() -> Option<Instant> {
            HANDED.get()
        }

        pub fn spawn_blocking<R: Send + 'static>(
            work: impl FnOnce() -> R + Send + 'static,
        ) -> impl Future<Output = Result<R, io::Error>> {
            let (sent, received) = oneshot::channel();
            let (handed, runtime) = (Instant::now(), ::tokio::runtime::Handle::try_current());
            let started = std::thread::Builder::new()
                .name("activity".to_owned())
                .spawn(move || {
                    let _context = runtime.as_ref().map(::tokio::runtime::Handle::enter);
                    HANDED.set(Some(handed));
                    let done = catch_unwind(AssertUnwindSafe(work));
                    sent.send(done).map_err(drop)
                })
                .map(drop)
                .map_err(|e| {
                    let refused = format!("the worker could start no thread for the activity: {e}");
                    io::Error::new(e.kind(), refused)
                });
            async move {
                started?;
                match received.await {
                    Ok(Ok(done)) => Ok(done),
                    Ok(Err(panic)) => Err(io::Error::other(panicked(&*panic))),
                    Err(_) => Err(io::Error::other("the activity's thread gave no result")),
                }
            }
        }

        fn panicked(panic: &(dyn Any + Send)) -> String {
            let text = panic.downcast_ref::<&str>().copied();
            let text = text.or(panic.downcast_ref::<String>().map(String::as_str));
            let text = text.unwrap_or("no message");
            format!("the activity's work panicked: {text}")
        }
    }
}

/// The activities, with the two commands the worker runs them on and the holders file it read
/// at its start, behind the path it was given, where it was given one.
pub struct Activities {
    apply: Vec<String>,
    verify: Vec<String>,
    holders: Option<(PathBuf, Holders)>,
    /// Each install, application and read holds a clone from its begin to its end, by which
    /// [`Activities::begun`] counts them.
    begun: Arc<()>,
}

/// The input of [`Activities::assign`]: the request's file, the name of the duty's holder with
/// the authority version it holds, and the record's terms of the laying.
#[derive(Serialize, Deserialize)]
pub struct Assignment {
    pub(super) file: RequestFile,
    pub(super) name: String,
    pub(super) version: u64,
    pub(super) terms: Terms,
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
    /// it read, behind the path it was given.
    pub fn new(
        apply: Vec<String>,
        verify: Vec<String>,
        holders: Option<(PathBuf, Holders)>,
    ) -> Self {
        Activities {
            apply,
            verify,
            holders,
            begun: Arc::default(),
        }
    }

    /// How many installs, applications and reads have begun and not ended, at each call of what
    /// this returns.
    pub fn begun(&self) -> impl Fn() -> usize {
        let begun = Arc::downgrade(&self.begun);
        move || begun.strong_count().saturating_sub(1)
    }
}

/// The holding of the address of `scope` and `responsibility` by the worker's holders file, or the
/// reason of the resolution that found none: whether the worker was given a file, and which.
fn holding(
    holders: Option<&(PathBuf, Holders)>,
    scope: &str,
    responsibility: &str,
) -> Result<Holding, String> {
    let Some((file, holders)) = holders else {
        return Err(format!(
            "this worker was started with no holders file (--holders) and resolves no address: \
             scope {scope}, responsibility {responsibility}"
        ));
    };
    let found = holders.holding(scope, responsibility).cloned();
    found.ok_or_else(|| {
        format!(
            "the holders file {} names no holder of scope {scope} and responsibility \
             {responsibility}",
            file.display()
        )
    })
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
        ctx: ActivityContext,
        file: RequestFile,
    ) -> Result<Holding, ActivityError> {
        own_write(&ctx, "resolve", || {
            let request = Request::parse(file).map_err(classified)?;
            let (scope, responsibility) = (request.scope(), request.responsibility());
            holding(self.holders.as_ref(), scope, responsibility).map_err(|missing| {
                ActivityError::application(ApplicationFailure::non_retryable(missing))
            })
        })
    }

    /// Lays the instruction of the holder the record names: the owner, the successor, or another
    /// name a transfer took, by [`written`], and behind it the former holder's notice.
    #[activity]
    pub fn assign(ctx: ActivityContext, input: Assignment) -> Result<(), ActivityError> {
        own_write(&ctx, "lay", || {
            written(&ctx, input.file, |request| {
                assigned(request, &input.name, input.version, &input.terms)
            })
        })
    }

    /// Installs the version at the target by the applier's command, on an instruction with no
    /// change.
    #[activity]
    pub fn install(
        self: Arc<Self>,
        ctx: ActivityContext,
        input: Act,
    ) -> Result<PathBuf, ActivityError> {
        let _begun = Arc::clone(&self.begun);
        let request = admitted(&ctx, INSTALL, input.file)?;
        let instruction = install_instruction(&request, input.version);
        let gone = || ctx.is_cancelled();
        let bound = deadline(&ctx).map(|until| Bound { until, gone: &gone });
        heartbeating(&ctx, || {
            run_applier(
                &self.apply,
                &request,
                INSTALL,
                bound,
                &instruction,
                ACTIVITY_TIMEOUT,
            )
        })
    }

    /// Applies the change by the applier's command. Ahead of it the attempt takes the hold and
    /// looks at the result's path by [`taken`], which leaves the command its limit.
    #[activity]
    pub fn apply(
        self: Arc<Self>,
        ctx: ActivityContext,
        input: Act,
    ) -> Result<PathBuf, ActivityError> {
        let _begun = Arc::clone(&self.begun);
        let request = admitted(&ctx, APPLY, input.file)?;
        let instruction = applier_instruction(&request, input.version);
        let gone = || ctx.is_cancelled();
        let bound = deadline(&ctx).map(|until| Bound { until, gone: &gone });
        heartbeating(&ctx, || {
            let taken = taken(&request, bound);
            let number = Attempt::Directory(None, Head::Failed);
            let left = told(request.id(), APPLY, number, taken)?;
            run_applier(&self.apply, &request, APPLY, bound, &instruction, left)
        })
    }

    /// Returns what the verifier's evidence states, which a failure carries as well where the
    /// evidence is a regular file whose syncs passed.
    #[activity]
    pub fn verify(
        self: Arc<Self>,
        ctx: ActivityContext,
        file: RequestFile,
    ) -> Result<Reading, ActivityError> {
        let _begun = Arc::clone(&self.begun);
        let request = admitted(&ctx, VERIFY, file)?;
        let instruction = verifier_instruction(&request);
        let gone = || ctx.is_cancelled();
        let bound = deadline(&ctx).map(|until| Bound { until, gone: &gone });
        heartbeating(&ctx, || {
            let (command, stage) = (&self.verify, VERIFY);
            run_stage(
                command,
                &request,
                stage,
                bound,
                &instruction,
                ACTIVITY_TIMEOUT,
                reading,
            )
        })
    }

    /// Retries with the same `Reply` write the same result to the same path, by [`replying`], with its
    /// heartbeats counted from ahead of its look-ups, as [`written`] has it of a laying.
    #[activity]
    pub fn reply(ctx: ActivityContext, reply: Reply) -> Result<(), ActivityError> {
        own_write(&ctx, "reply", || heartbeating(&ctx, || replying(reply)))
    }
}

/// Admits `file` and runs `write`, a laying's steps, on its request, with its heartbeats counted
/// from ahead of the look-ups of its paths, which a slow file system can hold past the timeout.
fn written(
    ctx: &ActivityContext,
    file: RequestFile,
    write: impl FnOnce(&Request) -> Result<(), ActivityError>,
) -> Result<(), ActivityError> {
    heartbeating(ctx, || write(&admit(file).map_err(classified)?))
}

/// What an attempt that an activity's own code failed is numbered by in the worker's line.
enum Attempt {
    /// One of the workflow's own writes: the engine's attempt. A failure that the engine tries no
    /// more says so.
    Engine(u64),
    /// An action on the target, one engine attempt: the number of its attempt's directory, of the
    /// making that started its command or else of the last whose directory stands, or none; and
    /// what the line's head says of its end.
    Directory(Option<u64>, Head),
}

/// What the head of an action's line says of its end, as the record takes that end.
#[derive(Clone, Copy)]
enum Head {
    /// Every end that is neither of the two below.
    Failed,
    /// The target refused an install or an application, with evidence.
    Refused,
    /// A read that did not pass states the change absent in its evidence.
    Absent,
}

/// The clause that says a refusal at the target, `subject` being what the target refused.
pub fn refused_at_target(subject: &str) -> String {
    format!("{subject} was refused at the target")
}

/// Hands on `ended`, how the attempt of the activity `kind` for the request `id` ended, and has
/// the worker write one line where the activity's own code failed it. `kind` is the word of the
/// record's read-out, which names an action's directory under `runs/<id>` as well.
fn told<T>(
    id: &str,
    kind: &str,
    attempt: Attempt,
    ended: Result<T, ActivityError>,
) -> Result<T, ActivityError> {
    if let Err(error) = &ended {
        lines::say(&failed_line(id, kind, attempt, error));
    }
    ended
}

fn failed_line(id: &str, kind: &str, attempt: Attempt, error: &ActivityError) -> String {
    let (why, refused) = match error {
        ActivityError::Application(failure) => (failure.to_string(), failure.is_non_retryable()),
        // No activity of this file ends otherwise.
        other => (format!("{other:?}"), false),
    };
    let (number, end) = match attempt {
        Attempt::Engine(n) if refused => (format!(" at attempt {n}, tried no more"), ""),
        Attempt::Engine(n) | Attempt::Directory(Some(n), _) => (format!(" at attempt {n}"), ""),
        Attempt::Directory(None, _) => (String::new(), "; the attempt left no directory"),
    };
    let head = match attempt {
        Attempt::Directory(_, Head::Refused) => refused_at_target(&format!("{kind}{number}")),
        Attempt::Directory(_, Head::Absent) => format!("{kind}{number} found the change absent"),
        _ => format!("{kind} failed{number}"),
    };
    format!("request {id}: {head}: {why}{end}")
}

/// The id of the request whose update the attempt serves: the workflow's id.
fn served(ctx: &ActivityContext) -> &str {
    ctx.info().workflow_id.as_deref().unwrap_or_default()
}

/// Runs `work`, one attempt of the workflow's own write `kind`.
fn own_write<T>(
    ctx: &ActivityContext,
    kind: &str,
    work: impl FnOnce() -> Result<T, ActivityError>,
) -> Result<T, ActivityError> {
    told(
        served(ctx),
        kind,
        Attempt::Engine(ctx.info().attempt.into()),
        work(),
    )
}

/// The request that the action `kind` on the target is handed, by [`admit`].
fn admitted(
    ctx: &ActivityContext,
    kind: &str,
    file: RequestFile,
) -> Result<Request, ActivityError> {
    let request = admit(file).map_err(ActivityError::from);
    let number = Attempt::Directory(None, Head::Failed);
    told(served(ctx), kind, number, request)
}

/// The laying's steps for `name` at `version`: a name that no holder has, by [`unnameable`], which
/// would lead the instruction's path elsewhere, and a link at the instructions' directories each
/// end it at once; then it takes the hold and looks at the result's path by [`take_path`], lays
/// the instruction, and behind it puts the notice in the former holder's file. A notice that fails
/// is tried again with the whole laying, over an instruction that stands and can be answered. The
/// former holder's name takes no such look: the record names no holder that [`unnameable`] refuses.
fn assigned(
    request: &Request,
    name: &str,
    version: u64,
    terms: &Terms,
) -> Result<(), ActivityError> {
    if let Some(refused) = unnameable(name) {
        let refused = format!("the instruction's name: {refused}");
        return Err(ApplicationFailure::non_retryable(refused).into());
    }
    holder_directory(&request.instruction(name))?;
    take_path(request)?;
    lay_instruction(request, name, version, terms).map_err(classified)?;
    let former = terms.former.as_deref();
    former.map_or(Ok(()), |former| {
        give_notice(request, former, version, terms).map_err(classified)
    })
}

/// The whole work of a reply: it reads its request as [`admit`] does, but for one thing. The reply
/// writes nothing at the `target` and is tried again with no bound, so a failed lookup on the
/// `target`'s path, which would leave the update open with no result, is no refusal, by
/// [`Request::check_paths_of_a_reply`]. Then it makes the result and takes the steps of [`replied`].
fn replying(reply: Reply) -> Result<(), ActivityError> {
    let request = Request::parse(reply.file).map_err(classified)?;
    request.check_paths_of_a_reply().map_err(classified)?;
    let result = UpdateResult::of(request.id(), reply.answered_by, reply.ended);
    replied(&request, &result)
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
/// name is durable, then releases the hold where this take linked it or where the entry is this
/// request's own result, read as [`UpdateResult::read`] reads it, with no memory of an earlier
/// attempt; an equal hold beside another entry stays for the update's reply, which frees it.
fn take_path(request: &Request) -> Result<(), ActivityError> {
    holds_directory(request)?;
    match take_and_look(request)? {
        Some(linked) => {
            clear(request, linked).map_err(classified)?;
            Err(occupied(request, ""))
        }
        None => Ok(()),
    }
}

/// The take of [`take_path`], by [`hold::take`], and its look at the result's
/// path: none where nothing stands there, else whether this take linked the hold.
fn take_and_look(request: &Request) -> Result<Option<bool>, ActivityError> {
    let linked = hold::take(request).map_err(|error| match error {
        FormatError::Stands { .. } => held_by(request),
        error => classified(error),
    })?;
    Ok(looked(request)?.then_some(linked))
}

/// [`result_stands`] for a take, which a look that the system refuses fails as its other steps do.
fn looked(request: &Request) -> Result<bool, ActivityError> {
    result_stands(request).map_err(|e| classified(FormatError::io(request.result(), e)))
}

/// Why an attempt starts no command where [`result_stands`].
const RESULT_STOOD: &str = "an entry stood at the result's path";

/// Whether an entry stands at the result's path of `request`, looked up by name with no link
/// followed and with nothing of it read: a making that finds one starts no command of an install,
/// an application or a read, whoever laid it, since the update has replied or can write no result
/// there but one equal to that entry.
fn result_stands(request: &Request) -> std::io::Result<bool> {
    match fs::symlink_metadata(request.result()) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        entry => entry.map(|_| true),
    }
}

/// Working values: how many further times [`clear`] makes a release that the lock of `holds`
/// refused, and how long it waits ahead of each: a second in all.
const RELEASES_AGAIN: usize = 20;
const RELEASE_AGAIN: Duration = Duration::from_millis(50);

/// The steps of [`take_path`] behind an entry that stands at the result's path. A release that
/// finds the lock of `holds` held is made again, that release alone, up to `RELEASES_AGAIN`
/// times: where the update's reply has ended, no later try frees the hold. Another error of the
/// release ends it, since a second look behind a removal whose sync failed would find the path
/// free.
fn clear(request: &Request, linked: bool) -> Result<(), FormatError> {
    let path = request.result();
    sync_directory(path)?;
    if linked || UpdateResult::read(path).is_ok_and(|result| result.id == request.id()) {
        let mut released = hold::release(request);
        for _ in 0..RELEASES_AGAIN {
            if !released.as_ref().is_err_and(hold::turn_is_held) {
                break;
            }
            std::thread::sleep(RELEASE_AGAIN);
            released = hold::release(request);
        }
        return released;
    }
    Ok(())
}

/// The end at once of an activity behind an entry at the result's path, with `more` behind it.
fn occupied(request: &Request, more: &str) -> ActivityError {
    let ended = format!(
        "{}: an entry stands at the result's path, so this update lays, applies and writes \
         nothing there{more}",
        request.result().display()
    );
    ActivityError::application(ApplicationFailure::non_retryable(ended))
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
/// every [`HEARTBEAT_INTERVAL`] until `work` returns, the first one an interval behind the
/// hand-over of the attempt's work to its thread, which [`deadline`] counts from as well (off an
/// activity's thread, behind this call), or at once where more has passed, behind a thread that
/// started late or an admission that took long, at its own
/// start: the engine counts a heartbeat timeout from the attempt's start until it records a
/// heartbeat, so a heartbeat at the start would tell it nothing that the start has not told it,
/// at the price of one more write of the update's state to the engine's database. The engine so
/// sees the attempt alive while its process runs or its write is under way and ends it where the
/// worker stops or dies, and work that ends inside an interval of its hand-over sends none.
fn heartbeating<T>(ctx: &ActivityContext, work: impl FnOnce() -> T) -> T {
    let runtime = ::tokio::runtime::Handle::current();
    let (done, stop) = mpsc::channel::<()>();
    let ctx = ctx.clone();
    let handed = tokio::task::handed().unwrap_or_else(Instant::now);
    std::thread::scope(|scope| {
        scope.spawn(move || {
            let mut wait = HEARTBEAT_INTERVAL.saturating_sub(handed.elapsed());
            while stop.recv_timeout(wait) == Err(mpsc::RecvTimeoutError::Timeout) {
                let _ = runtime.block_on(ctx.record_heartbeat(()));
                wait = HEARTBEAT_INTERVAL;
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
/// directory from `assignments` up for as long as the worker can make a name there, by
/// [`sync_upward`], whether or not this call created
/// it. The publication then syncs the instruction's content and its directory.
/// `Ok` means that the instruction was visible and that each of those syncs returned 0 in this
/// call. The instruction states `version`, the authority version that `name` holds. The
/// directories it creates take the request's directory mode as one lookup ahead of their create
/// call reads it, and the instruction its file mode as a lookup behind the syncs and the wait
/// for the laying's turn, ahead of the publication, reads it.
/// An entry at the instruction's name that [`lay`] would refuse ends it ahead of every sync.
fn lay_instruction(
    request: &Request,
    name: &str,
    version: u64,
    terms: &Terms,
) -> Result<(), FormatError> {
    let path = request.instruction(name);
    let own = |bytes: &[u8]| own_file(request, name, terms, bytes);
    standing(&path, &|bytes| {
        own(bytes).is_some_and(|own| own == Own::Instruction(version) || own.version() < version)
    })?;
    let owner = path.parent().unwrap_or(Path::new("/"));
    request.make(owner)?;
    sync_upward(owner.parent().unwrap_or(owner))?;
    let text = assignment_instruction(request, name, version, terms);
    lay(&path, &text, version, &own, &|| request.modes_in(owner).0)
}

/// Puts the notice of `version`, whose instruction stands at another name, in the place of
/// `former`'s file, where [`own_file`] tells that file as this request's own instruction for
/// `former` under a lower version. Every other entry stays and gets no notice: another's file, the
/// request's own of this version or a later one, which a late laying meets where the duty came
/// back, a notice, a link, and a name that was laid nothing, one whose path the file system can
/// hold no file at among them. So the file is judged ahead of the turn, which a directory that
/// cannot be opened would refuse, and where it is none to replace or to sync, no turn is taken. It
/// is judged again in the turn of `former`'s layings, one of which can have run between the two;
/// the replacement is made there, at the bits a replaced instruction takes. A notice of this
/// version that stands, as behind a try whose last sync failed, has its directory synced again. A
/// file that cannot be read is an error in both places. It makes no walk of its own: [`assigned`]
/// calls it behind [`lay_instruction`], whose walk from `assignments` synced the directory that
/// holds the name of `former`'s.
fn give_notice(
    request: &Request,
    former: &str,
    version: u64,
    terms: &Terms,
) -> Result<(), FormatError> {
    let path = request.instruction(former);
    let owner = path.parent().unwrap_or(Path::new("/"));
    use std::io::ErrorKind::{InvalidFilename, NotADirectory, NotFound};
    match fs::symlink_metadata(&path) {
        Ok(entry) if entry.is_file() => {}
        Err(e) if !matches!(e.kind(), NotFound | NotADirectory | InvalidFilename) => {
            return Err(FormatError::io(&path, e));
        }
        _ => return Ok(()),
    }
    // The look above passes through a link at the name's directory.
    let entry = fs::symlink_metadata(owner).map_err(|e| FormatError::io(owner, e))?;
    if entry.is_symlink() {
        return Ok(());
    }
    // The request's own file that stands, where it is one to replace or to sync.
    let due = || {
        let found = Cell::new(None);
        let judged = standing(&path, &|bytes| {
            found.set(own_file(request, former, terms, bytes));
            found.get().is_some()
        });
        match judged {
            Err(error @ FormatError::Io { .. }) => Err(error),
            Ok(Some(_)) => Ok(found.get().filter(|own| match own {
                Own::Instruction(n) => *n < version,
                Own::Notice(n) => *n == version,
            })),
            _ => Ok(None),
        }
    };
    if due()?.is_none() {
        return Ok(());
    }
    let _turn = turn(owner)?;
    match due()? {
        Some(Own::Instruction(_)) => {
            let notice = moved_notice(request, former, version, terms);
            replace(&path, &notice, request.modes_in(owner).0)
        }
        Some(Own::Notice(_)) => sync_directory(&path),
        None => Ok(()),
    }
}

/// Writes `result` for `request`. Where the result's directory did not stand at the start, it
/// syncs each level above it up to the deepest directory that did, then publishes; the
/// publication syncs the result's content and its directory. `Ok` means that the result was
/// visible and that each of those syncs returned 0 in this call. The modes are looked up as
/// [`lay_instruction`] looks them up. These writers retain standalone directory setup; in an
/// activity the hold take has already established the result directory.
fn write_result(request: &Request, result: &UpdateResult) -> Result<(), FormatError> {
    let beside = request.beside();
    let stood = deepest_standing(beside);
    request.make(beside)?;
    if let Some(above) = beside.parent().filter(|_| stood != beside) {
        sync(Durable::Directories {
            from: above,
            upto: &stood,
        })?;
    }
    result.write_as(request.result(), request.modes().0)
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
/// `request`, and returns what `read` makes of the evidence, as [`stage_end`] states; it includes
/// that in the application
/// failure's details only when `failure.evidence_written` is true. Wherever the command wrote
/// evidence, it first syncs the evidence's content and then each directory from the attempt's up
/// to the result's directory, and on up to the deepest directory that stood when the call began:
/// a stage's end that names evidence stands behind those syncs. A sync that fails ends the call
/// with a retryable failure whose message names the path and that carries no evidence. A run
/// that wrote no evidence, was stopped or failed to run syncs nothing behind its command. An
/// install's and an application's command starts behind the syncs of its instruction, whose walk
/// goes up for as long as the worker can make a name, whatever stood when the call began, by
/// [`run_numbered`]: one that fails is a refused making, which
/// starts nothing. The command runs in
/// the worker's working directory, and the stage's directory holds the attempt's files. The
/// limit `limit`, which the activities give as `ACTIVITY_TIMEOUT`, less the time that [`ridden`]
/// rode out ahead of the start, holds for the command alone: the runner counts it from behind the
/// command's start and, where it ends, sends SIGKILL to the command's group. The syncs behind the
/// command, and those ahead of it, have no bound of their own.
///
/// The stage comes with `bound`, the moment by which its attempt's command must start, from
/// [`deadline`], and whether the engine let the attempt go: a call that begins at or behind that
/// moment fails its attempt with nothing made and no command started, since the engine has ended
/// that attempt and the update may have gone on behind it (issue 130). The check is made at the
/// call's start, and [`ridden`] makes it again ahead of each further making and behind each of
/// its waits. Behind that check, ahead of the first making and of each further one, the call looks
/// at the result's path by [`result_stands`], and an entry there ends the attempt with nothing
/// further made and no command started; a look that the system refuses is a refused making. Where
/// the attempt fails, the worker writes its line, as [`told`] has it.
///
/// The engine keeps a failure's message in the update's history, which every client of the
/// namespace can read. So the message of a run that failed holds the run's end, as
/// [`crate::update::Failure`] displays it, the path of the attempt's `output.log` and that of the
/// evidence that `read` took, and no line of the command's output.
fn run_stage<T: Finding + Serialize + Send + Sync + 'static>(
    command: &[String],
    request: &Request,
    stage: &str,
    bound: Option<Bound<'_>>,
    instruction: &str,
    limit: Duration,
    read: impl Fn(PathBuf) -> Result<T, FormatError>,
) -> Result<T, ActivityError> {
    let (mut stands, mut head) = (None, Head::Failed);
    let ended = staged(
        command,
        request,
        stage,
        bound,
        instruction,
        limit,
        &mut stands,
    )
    .and_then(|staged| stage_end(staged, read, &mut head));
    told(request.id(), stage, Attempt::Directory(stands, head), ended)
}

/// What a stage makes of its evidence, asked for the head of its attempt's line.
trait Finding {
    /// Whether the evidence of a run that did not pass states the change absent.
    fn absent(&self) -> bool;
}

impl Finding for Reading {
    fn absent(&self) -> bool {
        self.states_absent()
    }
}

/// The message of the run that failed as `failure`: its end, where its output stands and, with
/// `evidence`, where the evidence stands that the stage read or synced.
fn run_message(failure: &Failure, evidence: bool) -> String {
    let mut message = format!("{failure}; its output stands in {}", failure.log.display());
    if evidence {
        message += &format!(" and its evidence in {}", failure.evidence.display());
    }
    message
}

/// How a stage's run, `staged`, ends its activity: what `read` makes of the evidence of a run
/// that passed, or a failure that carries it where a failed run wrote some. Evidence that `read`
/// fails over is named by neither: the run that passed ends in that error, a failure that the
/// record reads as a failed attempt, and the failed run's message has the error ahead of it. It
/// leaves in `head` what the attempt's line says of a failed run whose evidence states `absent`.
fn stage_end<T: Finding + Serialize + Send + Sync + 'static>(
    staged: Result<PathBuf, RunError>,
    read: impl Fn(PathBuf) -> Result<T, FormatError>,
    head: &mut Head,
) -> Result<T, ActivityError> {
    match staged {
        Ok(evidence) => Ok(read(evidence)?),
        Err(RunError::Failed(failure)) => {
            let written = failure.evidence_written.then(|| failure.evidence.clone());
            let (message, details) = match written.map(read).transpose() {
                Ok(details) => (run_message(&failure, details.is_some()), details),
                Err(error) => {
                    let run = run_message(&failure, false);
                    (format!("{error}; the run: {run}"), None)
                }
            };
            if details.as_ref().is_some_and(T::absent) {
                *head = Head::Absent;
            }
            Err(ActivityError::application(
                ApplicationFailure::builder(message)
                    .maybe_details(details)
                    .build(),
            ))
        }
        Err(ended @ (RunError::Stopped { .. } | RunError::Overran { .. } | RunError::Lost(_))) => {
            Err(of_unknown_end(ended))
        }
        Err(error) => Err(error.into()),
    }
}

/// The failure of a run of unknown end: its details are [`Acted::Unknown`], with the reason, so an
/// install, an application and a read that ended so end `unknown`. The runner stopped it at its
/// limit or at its output's bound, or lost it, where its look at the command's end failed, the
/// limit's timer did not start, its signal at that stop was refused and the command then ended, or
/// its final wait for the process failed: what the command's group did and can still do to the
/// target is not known.
fn of_unknown_end(ended: RunError) -> ActivityError {
    let reason = match ended {
        RunError::Lost(_) => "the runner lost its command behind the start",
        RunError::Overran { .. } => "it was stopped at its output's bound",
        _ => "it was stopped at its bound",
    };
    let failure =
        ApplicationFailure::builder(ended.to_string()).details(Acted::Unknown(reason.to_owned()));
    ActivityError::application(failure.build())
}

/// `run_applier` runs the applier's `command` for the stage as [`run_stage`] does, with the same
/// syncs of its evidence, and returns its evidence where it passed. A failure's details are the
/// run's [`Acted`]: a refusal at the target, status 3 with evidence, another failure with the
/// evidence it wrote, or a run of unknown end: one the runner stopped at its limit or at its
/// output's bound or lost behind its start, or, but for that refusal, an application whose signal
/// at its command's end was refused. A failed attempt's line is written as there.
fn run_applier(
    command: &[String],
    request: &Request,
    stage: &str,
    bound: Option<Bound<'_>>,
    instruction: &str,
    limit: Duration,
) -> Result<PathBuf, ActivityError> {
    let (mut stands, mut head) = (None, Head::Failed);
    let ended = staged(
        command,
        request,
        stage,
        bound,
        instruction,
        limit,
        &mut stands,
    )
    .and_then(|staged| applier_end(stage, staged, &mut head));
    told(request.id(), stage, Attempt::Directory(stands, head), ended)
}

/// How the applier's run, `staged`, ends its activity, as [`run_applier`] states. It leaves in
/// `head` what the attempt's line says of a refusal at the target.
fn applier_end(
    stage: &str,
    staged: Result<PathBuf, RunError>,
    head: &mut Head,
) -> Result<PathBuf, ActivityError> {
    let (message, ended) = match staged {
        Ok(evidence) => return Ok(evidence),
        Err(RunError::Failed(failure)) => {
            let evidence = failure.evidence_written.then(|| failure.evidence.clone());
            let ended = match evidence {
                Some(evidence) if failure.status.code() == Some(REFUSED) => {
                    Acted::Refused(Some(evidence))
                }
                _ if failure.unkilled.is_some() && stage == APPLY => {
                    Acted::Unknown(UNSTOPPED.into())
                }
                evidence => Acted::Failed(evidence),
            };
            (run_message(&failure, failure.evidence_written), ended)
        }
        Err(ended @ (RunError::Stopped { .. } | RunError::Overran { .. } | RunError::Lost(_))) => {
            return Err(of_unknown_end(ended))
        }
        Err(error) => return Err(error.into()),
    };
    let refused = matches!(ended, Acted::Refused(_));
    if refused {
        *head = Head::Refused;
    }
    Err(ActivityError::application(
        ApplicationFailure::builder(message)
            .details(ended)
            .non_retryable(refused)
            .build(),
    ))
}

/// The moment by which the attempt's command must start, on the worker's monotonic clock: the
/// allowance that the engine gave the attempt, its deadline less its start as the engine stamped
/// both, counted from the work's hand-over to its thread. It reads no wall clock, so a worker
/// whose clock differs from the engine's ends no attempt early or late by that difference; the
/// time the task took to reach the worker is not counted. `None` where the engine gave no
/// deadline.
fn deadline(ctx: &ActivityContext) -> Option<Instant> {
    let info = ctx.info();
    let allowance = info.deadline?.duration_since(info.started_time?);
    tokio::task::handed()?.checked_add(allowance.unwrap_or_default())
}

/// Runs `command` for the stage and syncs the evidence it wrote, as [`run_stage`] states: the
/// evidence of a run that passed, or the failed run, whose evidence, where it wrote some, synced,
/// or the run the runner stopped at its limit, `limit`, or at its output's bound, or lost; its run
/// comes by [`ridden`] within `bound`, each making behind a look of its own at the stage's
/// directories, a failed look being a refused making, and at the modes that the request's file
/// gives then.
/// A refusal of the applier whose syncs fail stays a refusal, not run again, with no evidence.
/// It leaves in `stands` the number of the attempt's directory, as [`run_numbered`] does over the
/// makings.
fn staged(
    command: &[String],
    request: &Request,
    stage: &str,
    bound: Option<Bound<'_>>,
    instruction: &str,
    limit: Duration,
    stands: &mut Option<u64>,
) -> Result<Result<PathBuf, RunError>, ActivityError> {
    let ended = match bound {
        Some(bound) if bound.until <= Instant::now() => Some("the attempt's deadline passed"),
        Some(bound) if (bound.gone)() => Some("the engine let the attempt go"),
        _ => None,
    };
    let late = |ended: &str| {
        let late = format!("{ended} ahead of the {stage} command's start");
        ActivityError::application(ApplicationFailure::new(late))
    };
    if let Some(ended) = ended {
        return Err(late(ended));
    }
    let stood = deepest_standing(request.beside());
    let synced = matches!(stage, APPLY | INSTALL);
    match ridden(bound, limit, |left| {
        let entry = result_stands(request).map_err(|e| RunError::Io(named(request.result(), e)));
        if entry? {
            return Ok(Err(late(RESULT_STOOD)));
        }
        match stage_directory(request, stage).map_err(RunError::Io)? {
            Ok(dir) => {
                // Asked at each making, as the directory stands then.
                let modes = request.modes_in(&dir);
                run_numbered(command, instruction, &dir, left, modes, synced, stands).map(Ok)
            }
            Err(link) => Ok(Err(link)),
        }
    }) {
        Ok(made) => {
            let evidence = made?;
            sync_evidence(&evidence, &stood)?;
            Ok(Ok(evidence))
        }
        Err(RunError::Failed(failure)) => {
            if failure.evidence_written {
                if let Err(error) = sync_evidence(&failure.evidence, &stood) {
                    let refused =
                        matches!(stage, APPLY | INSTALL) && failure.status.code() == Some(REFUSED);
                    let unstopped = stage == APPLY && failure.unkilled.is_some();
                    let unknown = unstopped.then(|| Acted::Unknown(UNSTOPPED.into()));
                    // The message keeps the run's own failure behind the sync's.
                    let message = format!("{error}; the run: {}", run_message(&failure, false));
                    let failed = ApplicationFailure::builder(message)
                        .maybe_details(refused.then_some(Acted::Refused(None)).or(unknown))
                        .non_retryable(refused);
                    return Err(ActivityError::application(failed.build()));
                }
            }
            Ok(Err(RunError::Failed(failure)))
        }
        Err(ended @ (RunError::Stopped { .. } | RunError::Overran { .. } | RunError::Lost(_))) => {
            Ok(Err(ended))
        }
        Err(error) => Err(error.into()),
    }
}

/// A working value: how long an action on the target waits between two makings of its attempt's
/// files, where no command started.
const MAKING_AGAIN: Duration = Duration::from_secs(1);

/// What holds an action's attempt: `until`, the moment by which its command must start on the
/// worker's monotonic clock, the allowance that [`deadline`] gives, and `gone`, whether the engine
/// let the attempt go, as the answer to its heartbeat tells where its bound passed or the update
/// ended. The riding-out reads no other clock than the stage's entry. The last check stands ahead
/// of the making of the attempt's files, the syncs ahead of the start among it, so a making that
/// takes long can start its command behind
/// `until`.
#[derive(Clone, Copy)]
struct Bound<'a> {
    until: Instant,
    gone: &'a dyn Fn() -> bool,
}

/// The run of an action on the target that `run` makes, within `bound`, its attempt's.
/// Where no command started for a system error that time can cure, on the attempt's directory or
/// its files, or for want of a resource, the run is made again `MAKING_AGAIN` later, while the
/// making behind that one would still stand ahead of the allowance's `until` and the engine holds
/// the attempt, asked ahead of each further making and behind each sleep, so the last refusal
/// reaches the engine a second ahead of the allowance's end: no command
/// started, so nothing is repeated, the attempt's heartbeat goes on meanwhile, and no making
/// begins behind a check that finds the attempt let go. The engine's hold is the word that the last
/// heartbeat's answer brought, one heartbeat a second, so that word is about a second old, and
/// more where that answer is late; `run` itself looks for a result, by [`result_stands`]. Any
/// other end, and the last refusal,
/// are the stage's: an error that no further try changes, as a name too long for the file system or
/// a command that cannot start, ends the attempt at once with the runner's report. `run` takes
/// the command's limit, `limit` less the time ridden out: what is left of the attempt's 60 seconds
/// when this making starts. The runner counts it on its own timer from behind the command's start
/// and, where it ends, sends SIGKILL to the command's group.
fn ridden<T, E: Curable>(
    bound: Option<Bound<'_>>,
    limit: Duration,
    mut run: impl FnMut(Duration) -> Result<T, E>,
) -> Result<T, E> {
    let begun = std::time::Instant::now();
    loop {
        let ended = run(limit.saturating_sub(begun.elapsed()));
        let unstarted = ended.as_ref().is_err_and(E::curable);
        let next = Instant::now() + MAKING_AGAIN;
        let held = |bound: Bound| next + MAKING_AGAIN < bound.until && !(bound.gone)();
        if !unstarted || !bound.is_some_and(held) {
            return ended;
        }
        std::thread::sleep(MAKING_AGAIN);
        let woke = Instant::now();
        if bound.is_some_and(|bound| woke + MAKING_AGAIN >= bound.until || (bound.gone)()) {
            return ended;
        }
    }
}

/// An application's take of its hold, as [`take_path`] makes it, within `bound`, ridden out by
/// [`ridden`]: what it leaves of the attempt's 60 seconds to the command. A further try writes the
/// request's own line again by [`hold::renew`], so none counts the hold as made by a later sync
/// alone, and syncs each directory as the first does; ahead of that
/// it looks at the result's path, so a try that finds an entry there writes no line. Each try first
/// asks for a link at `holds`, through which nothing is taken or released; where the system refused
/// that look, the try took nothing, and the one behind it owes no line again. An entry seen
/// at the result's path ends the application, whatever meets the steps behind it.
fn taken(request: &Request, bound: Option<Bound<'_>>) -> Result<Duration, ActivityError> {
    let (begun, mut further, mut again) = (Instant::now(), false, false);
    let seen = ridden(bound, ACTIVITY_TIMEOUT, |_| {
        let further = std::mem::replace(&mut further, true);
        holds_directory(request)?;
        if further && looked(request)? {
            return Ok(Some(false));
        }
        if std::mem::replace(&mut again, true) {
            hold::renew(request).map_err(classified)?;
        }
        take_and_look(request)
    })?;
    if let Some(linked) = seen {
        let failed = clear(request, linked).err().map(|e| format!("; {e}"));
        return Err(occupied(request, &failed.unwrap_or_default()));
    }
    Ok(ACTIVITY_TIMEOUT.saturating_sub(begun.elapsed()))
}

/// An error of a step ahead of a command's start, and whether time can cure it.
trait Curable {
    fn curable(&self) -> bool;
}

impl Curable for RunError {
    fn curable(&self) -> bool {
        matches!(self, RunError::Io(e) if curable(e)) || matches!(self, RunError::Unavailable(_))
    }
}

impl Curable for ActivityError {
    fn curable(&self) -> bool {
        matches!(self, ActivityError::Application(failure) if !failure.is_non_retryable())
    }
}

/// The most bytes of one line of the evidence that [`reading`] holds at a time: a line longer
/// than this states no item.
const ITEM_BYTES: u64 = 256;

/// What the verifier's evidence at `evidence` states: the value of its first list item
/// `- revision: <value>`, and of its first `- found: <value>` where that is `present` or
/// `absent`. The first line that begins with an item's name gives that item, and states none
/// where it is longer than `ITEM_BYTES` bytes, no UTF-8 text, or white space alone behind the
/// name. It holds one such line at a time, so the evidence's size is no bound on the worker's
/// memory, and the value travels in one payload. Evidence that cannot be opened or read to its
/// end is an error that names its path.
fn reading(evidence: PathBuf) -> Result<Reading, FormatError> {
    let unread = |error| FormatError::io(&evidence, error);
    let file = fs::File::open(&evidence).map_err(unread)?;
    let (revision, found) = items(BufReader::new(file)).map_err(unread)?;
    Ok(Reading {
        revision,
        found,
        evidence,
    })
}

/// The revision and the finding that the evidence's bytes, `lines`, state, as [`reading`] says,
/// or the error of the first read of them that failed, behind whatever was read.
fn items(mut lines: impl BufRead) -> std::io::Result<(Option<String>, Option<String>)> {
    // Each item as the first line that begins with its name gives it: `Some(None)` where that
    // line is too long, not UTF-8 text, blank behind the name, or, for `found`, of another value.
    let (mut revision, mut found): (Option<Option<String>>, Option<Option<String>>) = (None, None);
    let mut line = Vec::new();
    loop {
        line.clear();
        let read = (&mut lines)
            .take(ITEM_BYTES + 1)
            .read_until(b'\n', &mut line);
        if read? == 0 {
            break;
        }
        let whole = line.len() as u64 <= ITEM_BYTES;
        if !whole && !line.ends_with(b"\n") {
            lines.skip_until(b'\n')?;
        }
        let bytes = match line.strip_suffix(b"\n") {
            Some(ended) => ended.strip_suffix(b"\r").unwrap_or(ended),
            None => &line,
        };
        let text = std::str::from_utf8(bytes).ok().filter(|_| whole);
        for (prefix, item) in [("- revision: ", &mut revision), ("- found: ", &mut found)] {
            if item.is_none() && bytes.starts_with(prefix.as_bytes()) {
                let stated = text.and_then(|t| t.strip_prefix(prefix));
                let stated = stated.filter(|value| !value.trim().is_empty());
                *item = Some(stated.map(str::to_owned));
            }
        }
    }
    let found = found.flatten();
    Ok((
        revision.flatten(),
        found.filter(|f| f == "present" || f == "absent"),
    ))
}

/// Each activity but the resolution of an address and the reply reads the file it is handed by the
/// one reader, [`Request::parse`], then holds its paths to the runtime's directories by
/// [`Request::check_paths`]; [`replying`] does the reply's.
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
/// link; where that look fails, the failure is [`classified`]'s.
fn refuse_link(dir: &Path) -> Result<(), ActivityError> {
    link_at(dir)
        .map_err(|e| classified(FormatError::io(dir, e)))?
        .map_or(Ok(()), Err)
}

/// The non-retryable failure of a `dir` that is a link, read without following it; `None` where
/// another entry or none stands there. Any other failed look is the system's error: it does not
/// tell that no link stands.
fn link_at(dir: &Path) -> std::io::Result<Option<ActivityError>> {
    match fs::symlink_metadata(dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
        Ok(entry) => Ok(entry.file_type().is_symlink().then(|| {
            let refused = format!("{} is a link", dir.display());
            ActivityError::application(ApplicationFailure::non_retryable(refused))
        })),
    }
}

/// The stage's directory `runs/<id>/<stage>` beside the result, or the failure of [`link_at`]
/// where it, `runs/<id>` or `runs` is a link. A failed look is its error, with the path.
fn stage_directory(
    request: &Request,
    stage: &str,
) -> std::io::Result<Result<PathBuf, ActivityError>> {
    let runs = request.runs();
    let dir = runs.join(stage);
    for each in [runs.parent().unwrap_or(&runs), &runs, &dir] {
        if let Some(link) = link_at(each).map_err(|e| named(each, e))? {
            return Ok(Err(link));
        }
    }
    Ok(Ok(dir))
}

/// The activity reports a non-retryable failure if `holds` beside the result is a link.
fn holds_directory(request: &Request) -> Result<(), ActivityError> {
    let hold = request.hold();
    refuse_link(hold.parent().unwrap_or(&hold))
}

/// `lay` publishes `text`, this request's instruction for this holder under `version`, once, by
/// the result writer's publication, over what `own` tells of a file that stands at `path`: the
/// instruction of the same version counts as laid and stays; the request's own file of a lower
/// version, an instruction or a notice, is replaced; every other entry, one of a higher version
/// among them, stays and is refused; a failed read of a file that stands there is reported by the
/// read's error, and the file and its directory are synced before `Ok(())`. The layings of one
/// name take turns, so a late laying of a lower version that read a lower one cannot rename its
/// file over a later version's. The directory of `path` must stand. The file this call creates is
/// created at the mode that `mode` gives once the laying holds its turn, and in
/// the place of a lower version's at the bits that [`replace`] takes from it and from that file.
fn lay(
    path: &Path,
    text: &str,
    version: u64,
    own: &dyn Fn(&[u8]) -> Option<Own>,
    mode: &dyn Fn() -> u32,
) -> Result<(), FormatError> {
    let _turn = turn(path.parent().unwrap_or(Path::new("/")))?;
    let mode = mode();
    let same = |bytes: &[u8]| own(bytes) == Some(Own::Instruction(version));
    let earlier = |bytes: &[u8]| own(bytes).is_some_and(|own| own.version() < version);
    match publish_once(path, text, mode, &same) {
        Err(FormatError::Stands { .. }) if earlier_stands(path, &earlier)? => {
            replace(path, text, mode)
        }
        laid => laid.map(drop),
    }
}

/// The turn of the writes under a name's directory `owner`: its lock, held until the handle goes.
fn turn(owner: &Path) -> Result<hold::Turn, FormatError> {
    let turn = fs::File::open(owner).and_then(|dir| dir.lock().map(|()| hold::Turn(dir)));
    turn.map_err(|e| FormatError::io(owner, e))
}

/// Whether the entry at `path`, which the publication found standing, is a regular file whose
/// bytes `earlier` takes as this request's earlier instruction, read no further than the
/// publication's own check reads one; a failed look or read is handed on as the system error it is.
fn earlier_stands(path: &Path, earlier: &dyn Fn(&[u8]) -> bool) -> Result<bool, FormatError> {
    match crate::update::standing(path, earlier) {
        Err(FormatError::Stands { .. }) => Ok(false),
        Ok(None) => Err(FormatError::io(path, std::io::ErrorKind::NotFound.into())),
        read => read.map(|_| true),
    }
}

#[cfg(test)]
mod ends;
#[cfg(test)]
mod order;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::{child, recorder, run, Stage};

    /// The terms of a made duty accepted at 2026-12-20T09:15:30.250Z, whose deadline still hands it
    /// to `lin`, with its former holder where one is given.
    pub(super) fn terms(former: Option<&str>) -> Terms {
        Terms {
            accepted_at: std::time::UNIX_EPOCH + Duration::from_millis(1_797_758_130_250),
            successor: "lin".into(),
            answer_by: true,
            former: former.map(str::to_owned),
        }
    }

    /// The writers and the instruction on [`terms`] with no former holder.
    fn assignment_instruction(request: &Request, name: &str, version: u64) -> String {
        super::assignment_instruction(request, name, version, &terms(None))
    }

    fn lay_instruction(request: &Request, name: &str, version: u64) -> Result<(), FormatError> {
        super::lay_instruction(request, name, version, &terms(None))
    }

    fn assigned(request: &Request, name: &str, version: u64) -> Result<(), ActivityError> {
        super::assigned(request, name, version, &terms(None))
    }

    /// [`super::lay`] of `text` as version 1's instruction, at the mode of a file for no request.
    fn lay(path: &Path, text: &str) -> Result<(), FormatError> {
        let own = |bytes: &[u8]| (bytes == text.as_bytes()).then_some(Own::Instruction(1));
        super::lay(path, text, 1, &own, &|| 0o600)
    }

    /// [`super::lay`] of the instruction of `ada` for `request`, at the mode `mode`.
    fn lay_at(request: &Request, version: u64, mode: u32) -> Result<(), FormatError> {
        let own = |bytes: &[u8]| own_file(request, "ada", &terms(None), bytes);
        let text = assignment_instruction(request, "ada", version);
        super::lay(&request.instruction("ada"), &text, version, &own, &|| mode)
    }

    fn lay_own(request: &Request, version: u64) -> Result<(), FormatError> {
        lay_at(request, version, 0o600)
    }

    #[test]
    fn an_assignments_directory_that_is_a_link_fails_the_instruction() {
        let dir =
            std::env::temp_dir().join(format!("factory-runtime-owner-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        fs::create_dir(dir.join("elsewhere")).unwrap();
        let instruction = dir.join("assignments").join("ada").join("update-7.md");
        holder_directory(&instruction).unwrap();
        std::os::unix::fs::symlink(dir.join("elsewhere"), dir.join("assignments")).unwrap();
        for link in ["a link", "a dangling link"] {
            let refused = holder_directory(&instruction).expect_err(link);
            assert!(format!("{refused:?}").contains("is a link"), "{refused:?}");
            // The second pass finds the link with nothing behind it, which `exists` and
            // `is_dir` read as no entry.
            let _ = fs::remove_dir(dir.join("elsewhere"));
        }
        fs::create_dir(dir.join("elsewhere")).unwrap();
        fs::remove_file(dir.join("assignments")).unwrap();
        fs::create_dir(dir.join("assignments")).unwrap();
        std::os::unix::fs::symlink(dir.join("elsewhere"), dir.join("assignments/ada")).unwrap();
        let refused = holder_directory(&instruction).expect_err("a link at the holder's name");
        let named = format!("{} is a link", dir.join("assignments/ada").display());
        assert!(format!("{refused:?}").contains(&named), "{refused:?}");
        fs::remove_dir_all(&dir).unwrap();
    }

    /// The verifier's items stand behind a line of a mebibyte; a revision whose line is
    /// `ITEM_BYTES` long with its end is kept, and one a byte longer is not. Rejects a reading
    /// that copies a revision of any length into the activity's value, which can pass the
    /// engine's payload limit (panel findings C8, C9), and a bound one byte off.
    #[test]
    fn reading_keeps_items_of_a_bounded_length_behind_a_long_line() {
        let fixture = order::Fixture::new("reading");
        let dir = &fixture.0;
        let reading = |path| reading(path).expect("the evidence reads");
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

    /// What the lines of small evidence state, each worked by hand from the contract's part 4: a
    /// line ends in LF or CRLF, or at the evidence's end; a line that is no UTF-8 text states
    /// nothing, and hides no item on another line; an item with no value, or with white space
    /// alone, states nothing, and no later line takes its place. Evidence that cannot be opened,
    /// or that opens and cannot be read, a directory here, is an error that names the path, and a
    /// read that fails once behind bytes it gave is that read's error: at the evidence's start,
    /// behind a whole line, and inside a line longer than an item's, which a reader of any file
    /// can meet and no file of a case holds.
    /// Rejects a carriage return kept in a value, which gives no finding, a blank revision given
    /// as a revision, a failed read given as evidence that states nothing, and a failed read
    /// inside a long line that is read on from as that line's end.
    #[test]
    fn reading_states_each_lines_item_and_fails_over_evidence_it_cannot_read() {
        /// A reader whose first read fails and whose later reads find its end.
        struct FailsOnce(bool);
        impl Read for FailsOnce {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                if std::mem::replace(&mut self.0, true) {
                    return Ok(0);
                }
                Err(std::io::Error::other("the device failed"))
            }
        }
        let fixture = order::Fixture::new("reading-lines");
        let path = fixture.0.join("evidence.md");
        let (r1, present) = (Some("r1"), Some("present"));
        let cases: [(&[u8], Option<&str>, Option<&str>); 6] = [
            (b"- revision: r1\r\n- found: present\r\n", r1, present),
            (b"- revision: r1\n- found: present", r1, present),
            (b"> \xff\n- revision: r1\n- found: present\n", r1, present),
            (b"- revision: \xff\n- found: present\n", None, present),
            (
                b"- revision: \n- found: present\n- revision: r1\n",
                None,
                present,
            ),
            (
                b"- revision: \t \r\n- found: \n- found: present\n",
                None,
                None,
            ),
        ];
        for (text, revision, found) in cases {
            let case = String::from_utf8_lossy(text);
            fs::write(&path, text).unwrap();
            let read = reading(path.clone()).expect(&case);
            assert_eq!(read.revision.as_deref(), revision, "{case}");
            assert_eq!(read.found.as_deref(), found, "{case}");
            assert_eq!(read.evidence, path, "{case}");
        }
        for unread in [fixture.0.join("gone.md"), fixture.0.clone()] {
            let error = reading(unread.clone()).expect_err("evidence that cannot be read");
            assert!(
                error.to_string().contains(unread.to_str().unwrap()),
                "{error}"
            );
        }
        let long = format!("- revision: {}", "r".repeat(300));
        for given in ["", "- revision: r1\n- found: present\n", &long] {
            let bytes = BufReader::new(given.as_bytes().chain(FailsOnce(false)));
            let error = items(bytes).expect_err(given);
            assert_eq!(error.to_string(), "the device failed", "{given}");
        }
    }

    /// The cases that keep the evidence's path alone read no finding in it.
    impl Finding for PathBuf {
        fn absent(&self) -> bool {
            false
        }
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
        // A 4096-byte path component ends the laying, an application's take and the reply at once,
        // also where the look for a link at `assignments` or `holds` is what meets it. Rejects a
        // failed look handed on as an error that is tried again whatever its kind.
        let dir = std::env::temp_dir().join(format!("factory-runtime-long-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let request = request_in(&dir, &format!("{}/result.json", "a".repeat(4096)));
        let ends = [
            lay_instruction(&request, "ada", 1).map_err(classified),
            assigned(&request, "ada", 1),
            taken(&request, None).map(drop),
            replied(&request, &completed()),
        ];
        fs::remove_dir_all(&dir).unwrap();
        let tried = ends.map(|end| handed(end.expect_err("a name too long")));
        assert_eq!(tried, [false; 4], "a name too long is tried again");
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
                        run_applier(&command, &request, APPLY, until, &instruction, limit);
                    applied.map(|_| ())
                }
                _ => {
                    let instruction = verifier_instruction(&request);
                    let read = reading;
                    let verified =
                        run_stage(&command, &request, VERIFY, until, &instruction, limit, read);
                    verified.map(|_| ())
                }
            };
            let made = fs::read_dir(request.runs().join(stage)).map_or(0, |d| d.count());
            // A row whose command ran syncs on the host's disk, at whatever speed that has.
            let quick = over == 0 || begun.elapsed() < MAKING_AGAIN;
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
    /// on. Its owner narrows the request's file from 600 to 400 ahead of the opening, so the third
    /// making's instruction and output log are at 400, by hand, at umask 022 in a child. Rejects
    /// an action that ends its attempt at the first refused making, as one whose command did not
    /// start, and modes looked up once ahead of the first making, 600 there (pull request 92,
    /// round C8). Passed over where the mode binds nothing, as for root.
    #[test]
    fn a_making_refused_twice_and_then_taken_starts_the_command_once_in_one_attempt() {
        use std::os::unix::fs::PermissionsExt;
        let name = "a_making_refused_twice_and_then_taken_starts_the_command_once_in_one_attempt";
        let Some(dir) = child::body(module_path!(), name) else {
            return;
        };
        let request = request_in(&dir, "result.json");
        let file = dir.join("request.json");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        let runs = dir.join("runs");
        fs::create_dir(&runs).unwrap();
        fs::set_permissions(&runs, fs::Permissions::from_mode(0o555)).unwrap();
        if fs::create_dir(runs.join("probe")).is_ok() {
            eprintln!("mode 555 binds nothing here: case passed over");
            return;
        }
        let opened = runs.clone();
        let opening = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            fs::set_permissions(&file, fs::Permissions::from_mode(0o400)).unwrap();
            fs::set_permissions(&opened, fs::Permissions::from_mode(0o755)).unwrap();
        });
        let until = held(10_000);
        let command = noted(&dir, 0);
        let applied = run_applier(&command, &request, APPLY, until, "", ACTIVITY_TIMEOUT);
        opening.join().unwrap();
        let made = fs::read_dir(request.runs().join(APPLY)).map_or(0, |d| d.count());
        let started = starts(&dir);
        let evidence = applied.expect("the run behind the third making");
        let modes = ["instruction.md", "output.log"].map(|name| {
            let made = fs::metadata(evidence.with_file_name(name)).unwrap();
            made.permissions().mode() & 0o7777
        });
        assert_eq!(modes, [0o400; 2], "the third making's files");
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
            run(&command, "", &stage, left, request.modes())
        });
        let started = starts(&dir);
        let mut tries = 0;
        let bound = held(2500);
        let spent: Result<(), _> = ridden(bound, ACTIVITY_TIMEOUT, |_| {
            tries += 1;
            Err(wanting())
        });
        let ahead = bound.unwrap().until.checked_duration_since(Instant::now());
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!((ran.is_ok(), refusals, started), (true, 0, 1));
        assert!(matches!(spent, Err(RunError::Unavailable(_))), "{spent:?}");
        assert_eq!(tries, 2, "the tries ahead of the bound");
        assert!(ahead.is_some_and(|a| a >= MAKING_AGAIN), "{ahead:?}");
        assert!(given <= ACTIVITY_TIMEOUT - 2 * MAKING_AGAIN, "{given:?}");
    }

    /// The allowance of an attempt `millis` milliseconds on, which the engine holds throughout.
    fn held(millis: u64) -> Option<Bound<'static>> {
        held_at(Instant::now() + Duration::from_millis(millis))
    }

    /// The allowance of an attempt that ends at `until`, which the engine holds throughout.
    fn held_at(until: Instant) -> Option<Bound<'static>> {
        fn held_on() -> bool {
            false
        }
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
        let until = Instant::now() + Duration::from_secs(10);
        let bound = Some(Bound {
            until,
            gone: &let_go,
        });
        let mut tries = 0;
        let ended: Result<(), _> = ridden(bound, ACTIVITY_TIMEOUT, |_| {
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
        let until = Instant::now() + Duration::from_millis(2500);
        let bound = Some(Bound { until, gone: &word });
        let mut tries = 0;
        let ended: Result<(), _> = ridden(bound, ACTIVITY_TIMEOUT, |_| {
            tries += 1;
            Err(RunError::Unavailable(std::io::Error::from_raw_os_error(11)))
        });
        assert!(matches!(ended, Err(RunError::Unavailable(_))), "{ended:?}");
        assert_eq!(tries, 1, "the makings behind the bound in the sleep");
    }

    /// A making refused until the attempt's allowance passes inside a sleep starts no command
    /// behind it: `runs` takes no name for 2.2 seconds, the allowance ends 2.5 seconds on by the
    /// worker's monotonic clock, and the worker, held 2 seconds where it first asks the engine,
    /// sleeps past the allowance ahead of its next making. The attempt ends with the refusal, and
    /// no applier starts. Rejects a riding that reads another clock than the allowance that the
    /// stage's entry checks, as the engine's deadline of the attempt on the wall clock, 10 seconds
    /// on, which makes the files again behind the allowance and starts the command there (the
    /// window's ruling C). Under the same allowance, not overrun, a making refused once is made a
    /// second time; rejects a riding-out that makes no run again (pull request 132's C2).
    #[test]
    fn a_making_refused_until_the_allowance_passes_in_a_sleep_starts_no_command() {
        use std::os::unix::fs::PermissionsExt;
        let named = format!("factory-runtime-allowance-{}", std::process::id());
        let dir = std::env::temp_dir().join(named);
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
            std::thread::sleep(Duration::from_millis(2200));
            fs::set_permissions(&opened, fs::Permissions::from_mode(0o755)).unwrap();
        });
        let asked = std::cell::Cell::new(false);
        let word = || {
            if !asked.replace(true) {
                std::thread::sleep(2 * MAKING_AGAIN);
            }
            false
        };
        let until = Instant::now() + Duration::from_millis(2500);
        let bound = Some(Bound { until, gone: &word });
        let command = noted(&dir, 0);
        let applied = run_applier(&command, &request, APPLY, bound, "", ACTIVITY_TIMEOUT);
        opening.join().unwrap();
        let made = fs::read_dir(request.runs().join(APPLY)).map_or(0, |d| d.count());
        let started = starts(&dir);
        fs::remove_dir_all(&dir).unwrap();
        assert!(applied.is_err(), "{applied:?}");
        assert_eq!(
            (started, made),
            (0, 0),
            "the starts and the attempts' directories"
        );
        let mut makings = 0;
        let ridden = ridden(held(2500), ACTIVITY_TIMEOUT, |_| {
            makings += 1;
            let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
            (makings > 1).then_some(()).ok_or(RunError::Io(denied))
        });
        assert_eq!((ridden.is_ok(), makings), (true, 2), "{ridden:?}");
    }

    #[test]
    fn a_runs_directory_that_is_a_link_fails_the_stage() {
        let dir = std::env::temp_dir().join(format!("factory-runtime-runs-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        fs::create_dir(dir.join("elsewhere")).unwrap();
        let request = request_in(&dir, "result.json");
        assert_eq!(
            stage_directory(&request, APPLY).unwrap().unwrap(),
            dir.join("runs").join("update-7").join(APPLY)
        );
        std::os::unix::fs::symlink(dir.join("elsewhere"), dir.join("runs")).unwrap();
        for link in ["a link", "a dangling link"] {
            let refused = stage_directory(&request, APPLY).unwrap();
            let refused = refused.expect_err(link);
            assert!(format!("{refused:?}").contains("is a link"), "{refused:?}");
            // As for the instructions' directory, the second pass finds nothing behind the link.
            let _ = fs::remove_dir(dir.join("elsewhere"));
        }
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

    /// A link at `runs/<id>`, and again one at the stage's directory `runs/<id>/apply`, each to
    /// an empty directory, fails the stage with the one line that names the link, written by
    /// hand, and the run's recursive create makes nothing behind it: no attempt, instruction or
    /// log stands there (the later round's C16). Rejects a refusal of the link at `runs` alone,
    /// whose run lays its attempt through either link.
    #[test]
    fn a_link_at_the_runs_of_the_request_or_of_the_stage_fails_the_stage_with_nothing_behind_it() {
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let dir = base.join(format!("factory-runtime-stage-link-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let request = request_in(&dir, "result.json");
        let command = ["sh", "-c", "echo evidence >\"$1\""].map(String::from);
        let places = ["runs/update-7", "runs/update-7/apply"];
        let ends = places.map(|place| {
            let (link, elsewhere) = (dir.join(place), dir.join("elsewhere"));
            fs::create_dir_all(link.parent().unwrap()).unwrap();
            fs::create_dir(&elsewhere).unwrap();
            std::os::unix::fs::symlink(&elsewhere, &link).unwrap();
            let (text, limit) = ("# Stage\n", ACTIVITY_TIMEOUT);
            let end = match run_stage(&command, &request, APPLY, None, text, limit, Ok) {
                Err(ActivityError::Application(failure)) => failure.source_error().to_string(),
                other => format!("{other:?}"),
            };
            let behind = fs::read_dir(&elsewhere).unwrap().count();
            fs::remove_dir_all(dir.join("runs")).unwrap();
            fs::remove_dir_all(&elsewhere).unwrap();
            (end, behind)
        });
        fs::remove_dir_all(&dir).unwrap();
        let expected = places.map(|place| (format!("{} is a link", dir.join(place).display()), 0));
        assert_eq!(ends, expected);
    }

    /// A link at the stage's name in a `runs/<id>` closed to search at the first look, and open 1.5
    /// seconds on, ends the stage with `<path> is a link`: the refused look is ridden out as a
    /// refused making is, and nothing stands behind the link. Rejects one look ahead of the
    /// riding-out that takes a failed look for no link, behind which the third making follows the
    /// link and starts the command there (the review round's finding C10). The refused look itself
    /// is an error that names the path, by [`stage_directory`]; [`link_at`], which reads
    /// `assignments` and `holds` as well, takes no failed look for no link.
    #[test]
    fn a_link_behind_a_look_that_is_refused_at_first_fails_the_stage_with_nothing_behind_it() {
        use std::os::unix::fs::PermissionsExt;
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let dir = base.join(format!("factory-runtime-late-look-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let request = request_in(&dir, "result.json");
        let (runs, elsewhere) = (request.runs(), dir.join("elsewhere"));
        let link = runs.join(APPLY);
        fs::create_dir_all(&runs).unwrap();
        fs::create_dir(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &link).unwrap();
        fs::set_permissions(&runs, fs::Permissions::from_mode(0o600)).unwrap();
        if fs::symlink_metadata(&link).is_ok() {
            fs::remove_dir_all(&dir).unwrap();
            eprintln!("mode 600 closes no directory to search here: case passed over");
            return;
        }
        let unseen = stage_directory(&request, APPLY).expect_err("a look that the system refuses");
        let named = format!("{}: ", link.display());
        assert!(unseen.to_string().starts_with(&named), "{unseen}");
        assert_eq!(unseen.kind(), std::io::ErrorKind::PermissionDenied);
        let opening = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            fs::set_permissions(&runs, fs::Permissions::from_mode(0o755)).unwrap();
        });
        let command = noted(&dir, 0);
        let until = held(10_000);
        let ended = run_applier(&command, &request, APPLY, until, "", ACTIVITY_TIMEOUT);
        opening.join().unwrap();
        let (started, behind) = (starts(&dir), fs::read_dir(&elsewhere).unwrap().count());
        fs::remove_dir_all(&dir).unwrap();
        let Err(ActivityError::Application(failure)) = ended else {
            panic!("{ended:?}, {started} started, {behind} behind the link");
        };
        let expected = format!("{} is a link", link.display());
        assert_eq!(failure.source_error().to_string(), expected);
        assert_eq!(
            (started, behind),
            (0, 0),
            "the starts and what stands there"
        );
    }

    /// The message of a failed run, which the engine keeps in the update's history, holds the
    /// run's end, the path of the attempt's `output.log` and that of evidence that was synced, and
    /// no line of the command's output, which stands in that log; behind an evidence sync that
    /// failed it holds the end and the log, with the sync's error and its path first. Each whole message is written by hand (issue #81).
    /// An action's stage and a verification word theirs in a function each, so each is held.
    /// Rejects a message that carries the runner's display with its last lines at any of these places,
    /// and one that names no log.
    #[test]
    fn a_failed_runs_message_names_its_end_and_its_log_and_no_line_of_its_output() {
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let dir = base.join(format!("factory-runtime-message-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let request = request_in(&dir, "result.json");
        // The second command leaves a link to its instruction as its evidence: that evidence
        // holds text, and its sync is refused. The third's evidence is synced.
        let scripts = [
            "echo a-line; exit 3",
            r#"echo a-line; ln -s "$0" "$1"; exit 3"#,
            r#"echo a-line; echo Done. >"$1"; exit 3"#,
        ];
        for stage in [APPLY, VERIFY] {
            let messages = scripts.map(|script| {
                let command = ["sh", "-c", script].map(String::from);
                let limit = ACTIVITY_TIMEOUT;
                let ended = match stage {
                    APPLY => run_applier(&command, &request, stage, None, "# Stage\n", limit),
                    _ => run_stage(&command, &request, stage, None, "# Stage\n", limit, Ok),
                };
                match ended {
                    Err(ActivityError::Application(failure)) => failure.source_error().to_string(),
                    other => panic!("expected an application failure, found {other:?}"),
                }
            });
            let attempts = [1, 2, 3].map(|n| request.runs().join(format!("{stage}/attempt-{n}")));
            let kept = attempts[2].join("evidence.md");
            let logs = attempts.clone().map(|attempt| attempt.join("output.log"));
            let printed = logs.clone().map(|log| fs::read_to_string(log).unwrap());
            let [first, second, third] =
                logs.map(|log| format!("; its output stands in {}", log.display()));
            let end = "the process ended with exit status: 3";
            let evidence = attempts[1].join("evidence.md");
            let sync = "expected a regular file: the syncs reach no name behind a link";
            let expected = [
                format!("{end} and wrote no evidence{first}"),
                format!("{}: {sync}; the run: {end}{second}", evidence.display()),
                format!("{end}{third} and its evidence in {}", kept.display()),
            ];
            assert_eq!(messages, expected);
            // The runner's own first lines stand ahead of the output, two of an application's and
            // one of a read's.
            let own = 1 + usize::from(stage == APPLY);
            let outputs = printed.iter().map(|log| log.splitn(own + 1, '\n').nth(own));
            assert_eq!(outputs.collect::<Vec<_>>(), [Some("a-line\n"); 3]);
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    /// The reason of a resolution that found no holder says whether the worker was given a holders
    /// file, and which, each text by hand from the contract's part 6; an address that the file
    /// names gives its holding. Rejects one text for both, under which a worker started without
    /// its file reads as one whose file lacks the address.
    #[test]
    fn a_failed_resolution_says_whether_the_worker_had_a_holders_file() {
        let text = r#"{"version": 0, "holders": [{"scope": "reports", "responsibility": "board",
            "owner": "noor", "successor": "rue"}]}"#;
        let read = Holders::parse(text.as_bytes()).unwrap();
        let given = (PathBuf::from("conf/holders.json"), read);
        let missing = |given, responsibility| holding(given, "reports", responsibility);
        assert_eq!(
            missing(None, "board").unwrap_err(),
            "this worker was started with no holders file (--holders) and resolves no address: \
             scope reports, responsibility board"
        );
        assert_eq!(
            missing(Some(&given), "monthly-board").unwrap_err(),
            "the holders file conf/holders.json names no holder of scope reports and \
             responsibility monthly-board"
        );
        assert_eq!(missing(Some(&given), "board").unwrap().owner, "noor");
    }

    /// The worker's line for a failed attempt, each written by hand (issue #156). A laying's
    /// system error carries the engine's attempt alone; an end that no retry cures, another file
    /// at the name or a name too long for the file system, says that it is tried no more. An
    /// action's carries its directory's number and no such word, also where the applier's refusal
    /// is final, or says that none stands. Rejects a name too long told as tried again, and an
    /// action whose line claims an end of the update's attempts, which the record counts.
    #[test]
    fn a_failed_attempts_line_names_its_number_and_whether_it_is_tried_again() {
        let path = Path::new("/r/assignments/ada");
        let of = |error: std::io::Error| classified(FormatError::io(path, error));
        let denied = of(std::io::Error::from_raw_os_error(13));
        let long = of(std::io::Error::from_raw_os_error(36));
        let refused = || ActivityError::application(ApplicationFailure::non_retryable("no"));
        let engine = |error| failed_line("update-7", "lay", Attempt::Engine(3), &error);
        let action = |n| {
            let number = Attempt::Directory(n, Head::Failed);
            failed_line("update-7", APPLY, number, &refused())
        };
        assert_eq!(
            engine(denied),
            "request update-7: lay failed at attempt 3: /r/assignments/ada: Permission denied (os \
             error 13)"
        );
        assert_eq!(
            engine(long),
            "request update-7: lay failed at attempt 3, tried no more: /r/assignments/ada: File \
             name too long (os error 36)"
        );
        assert_eq!(
            action(Some(2)),
            "request update-7: apply failed at attempt 2: no"
        );
        assert_eq!(
            action(None),
            "request update-7: apply failed: no; the attempt left no directory"
        );
    }

    /// The worker's line of an action as the worker prints it, by what the action's command left:
    /// a child runs each stage in turn with the worker's lines open, and its standard error is
    /// held whole to the lines written here by hand from the contract's part 6 (issue 296). A read
    /// at status 1 whose evidence states `absent` found the change absent; one that states
    /// `present` there, which the record takes as inconclusive, and one with no evidence failed.
    /// An install and an application at status 3 with evidence were refused at the target; one
    /// with none, one whose evidence, a link, cannot be synced and one at status 1 whose evidence
    /// states `absent` failed. A program that does not stand is named with its log, a limit of 100
    /// milliseconds stands to one decimal place, and a making refused by a file at the stage's
    /// name names that path. Four more ends read `failed`: a read whose evidence states `absent`
    /// and is gone
    /// when the stage reads it, a read whose evidence states no finding, an application at status 4
    /// with evidence, and one at status 1 with evidence whose group took no signal, which the record
    /// holds `unknown`. Rejects a finding or a refusal told as a failure, a head that says
    /// either where no evidence reads or is synced or where the record takes none, a finding for
    /// evidence that states nothing, a refusal at a status above 3 or for an unknown end, evidence
    /// that is not named, the system's words alone, and the duration's own form.
    #[test]
    fn an_actions_line_tells_a_finding_and_a_refusal_from_a_failure() {
        let absent = r#"echo '- found: absent' >"$1"; exit "#;
        let present = r#"echo '- found: present' >"$1"; exit "#;
        let unstated = r#"echo '- revision: r1' >"$1"; exit "#;
        let linked = r#"ln -s "$0" "$1"; exit "#;
        if let Some(dir) = child::root() {
            lines::open().expect("the thread of the lines");
            let request = request_in(&dir, "result.json");
            let shell = |script: &str, status: u8| {
                let script = format!("{script}{status}");
                vec!["sh".to_owned(), "-c".to_owned(), script]
            };
            let limit = ACTIVITY_TIMEOUT;
            // The evidence that passed the runner's check and its syncs is gone at the read.
            let gone = |evidence: PathBuf| {
                fs::remove_file(&evidence).unwrap();
                reading(evidence)
            };
            type Read = fn(PathBuf) -> Result<Reading, FormatError>;
            let reads: [(Vec<String>, Read); 5] = [
                (shell(absent, 1), reading),
                (shell(present, 1), reading),
                (shell("exit ", 1), reading),
                (shell(absent, 1), gone),
                (shell(unstated, 1), reading),
            ];
            for (command, read) in reads {
                let ended = run_stage(&command, &request, VERIFY, None, "", limit, read);
                assert!(ended.is_err(), "{ended:?}");
            }
            let act = |stage, command: Vec<String>, limit| {
                let ended = run_applier(&command, &request, stage, None, "# Act\n", limit);
                assert!(ended.is_err(), "{ended:?}");
            };
            act(INSTALL, shell(absent, 3), limit);
            act(APPLY, shell(absent, 3), limit);
            act(APPLY, shell("exit ", 3), limit);
            act(APPLY, shell(linked, 3), limit);
            act(APPLY, shell(absent, 1), limit);
            act(APPLY, vec!["/no/such/program".to_owned()], limit);
            act(
                APPLY,
                shell("sleep 5; exit ", 0),
                Duration::from_millis(100),
            );
            act(APPLY, shell(absent, 4), limit);
            ends::unsignalled(|| act(APPLY, shell(absent, 1), limit));
            fs::remove_dir_all(request.runs().join(INSTALL)).unwrap();
            fs::write(request.runs().join(INSTALL), "no directory\n").unwrap();
            act(INSTALL, shell(absent, 0), limit);
            lines::written(Duration::from_secs(10));
            return;
        }
        let dir = hold_dir("told");
        let name = "an_actions_line_tells_a_finding_and_a_refusal_from_a_failure";
        let ran = child::run(module_path!(), name, "022", &dir);
        fs::remove_dir_all(&dir).unwrap();
        assert!(child::ran_once(&ran), "{ran:?}");
        let runs = format!("{}/runs/update-7", dir.display());
        let expected = format!(
            "\
factory-runtime: request update-7: verify at attempt 1 found the change absent: the process ended \
with exit status: 1; its output stands in {runs}/verify/attempt-1/output.log and its evidence in \
{runs}/verify/attempt-1/evidence.md
factory-runtime: request update-7: verify failed at attempt 2: the process ended with exit \
status: 1; its output stands in {runs}/verify/attempt-2/output.log and its evidence in \
{runs}/verify/attempt-2/evidence.md
factory-runtime: request update-7: verify failed at attempt 3: the process ended with exit \
status: 1 and wrote no evidence; its output stands in {runs}/verify/attempt-3/output.log
factory-runtime: request update-7: verify failed at attempt 4: {runs}/verify/attempt-4/evidence.md: \
No such file or directory (os error 2); the run: the process ended with exit status: 1; its output \
stands in {runs}/verify/attempt-4/output.log
factory-runtime: request update-7: verify failed at attempt 5: the process ended with exit \
status: 1; its output stands in {runs}/verify/attempt-5/output.log and its evidence in \
{runs}/verify/attempt-5/evidence.md
factory-runtime: request update-7: install at attempt 1 was refused at the target: the process \
ended with exit status: 3; its output stands in {runs}/install/attempt-1/output.log and its \
evidence in {runs}/install/attempt-1/evidence.md
factory-runtime: request update-7: apply at attempt 1 was refused at the target: the process ended \
with exit status: 3; its output stands in {runs}/apply/attempt-1/output.log and its evidence in \
{runs}/apply/attempt-1/evidence.md
factory-runtime: request update-7: apply failed at attempt 2: the process ended with exit \
status: 3 and wrote no evidence; its output stands in {runs}/apply/attempt-2/output.log
factory-runtime: request update-7: apply failed at attempt 3: {runs}/apply/attempt-3/evidence.md: \
expected a regular file: the syncs reach no name behind a link; the run: the process ended with \
exit status: 3; its output stands in {runs}/apply/attempt-3/output.log
factory-runtime: request update-7: apply failed at attempt 4: the process ended with exit \
status: 1; its output stands in {runs}/apply/attempt-4/output.log and its evidence in \
{runs}/apply/attempt-4/evidence.md
factory-runtime: request update-7: apply failed at attempt 5: the program /no/such/program cannot \
start: No such file or directory (os error 2); its output stands in \
{runs}/apply/attempt-5/output.log
factory-runtime: request update-7: apply failed at attempt 6: the process ran past its limit of \
0.1 seconds and was stopped
factory-runtime: request update-7: apply failed at attempt 7: the process ended with exit \
status: 4; its output stands in {runs}/apply/attempt-7/output.log and its evidence in \
{runs}/apply/attempt-7/evidence.md
factory-runtime: request update-7: apply failed at attempt 8: the process ended with exit \
status: 1, and its group took no signal: Operation not permitted (os error 1); its output stands \
in {runs}/apply/attempt-8/output.log and its evidence in {runs}/apply/attempt-8/evidence.md
factory-runtime: request update-7: install failed: the run failed: {runs}/install: File exists (os \
error 17); the attempt left no directory
"
        );
        assert_eq!(String::from_utf8_lossy(&ran.stderr), expected);
    }

    /// The number that an action's line takes: of the directory that its command started in, one
    /// past an earlier attempt's 4, also where the program cannot start, which is made once though
    /// the attempt's bound stands 10 seconds on; none where the stage's
    /// directory cannot be made; and behind a making whose directory the runner took back, that of
    /// an earlier making whose directory stands. Rejects a count of the attempts, a number
    /// whose directory is gone, and a start that cannot be made, made again inside its attempt.
    #[test]
    fn an_action_is_numbered_by_the_directory_that_stands() {
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let dir = base.join(format!("factory-runtime-number-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let request = request_in(&dir, "result.json");
        fs::create_dir_all(request.runs().join("apply/attempt-4")).unwrap();
        fs::write(request.runs().join(INSTALL), "no directory\n").unwrap();
        let numbered = |command: Vec<String>, stage, bound| {
            let mut stands = None;
            let limit = ACTIVITY_TIMEOUT;
            let _ = staged(&command, &request, stage, bound, "", limit, &mut stands);
            stands
        };
        let failed = numbered(noted(&dir, 1), APPLY, None);
        let unstartable = numbered(vec!["/no/such/program".into()], APPLY, held(10_000));
        let unmade = numbered(noted(&dir, 0), INSTALL, None);
        // A stage whose attempt's directory fits the longest path and whose instruction does not.
        let mut long = dir.clone();
        let spare = 4095 - "/attempt-1/".len();
        while long.as_os_str().len() + 101 < spare {
            long.push("d".repeat(100));
        }
        long.push("d".repeat(spare - long.as_os_str().len() - 1));
        let mut stands = Some(2);
        let limit = ACTIVITY_TIMEOUT;
        let ended = run_numbered(
            &noted(&dir, 0),
            "",
            &long,
            limit,
            request.modes(),
            false,
            &mut stands,
        );
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!((failed, unstartable, unmade), (Some(5), Some(6), None));
        assert!(matches!(ended, Err(RunError::Io(_))), "{ended:?}");
        assert_eq!(stands, Some(2));
    }

    /// Tells this test binary, run again as a child, the stage's directory of a making under a
    /// limit of 0 processes.
    const NO_PROCESS: &str = "FACTORY_RUNTIME_TEST_NO_PROCESS";

    /// A making whose start the kernel refuses for want of a resource leaves no directory, so the
    /// number stays that of the earlier making whose directory stands, 2 here by hand. A child
    /// makes it, since the limit is the process's: with the soft limit of the user's processes at
    /// 0 the kernel refuses the command's start. Rejects a runner that keeps the number of the
    /// directory it removed, by which the worker's line names an attempt whose files are gone. A
    /// limit that binds nothing, as that of processes for root, is passed over.
    #[test]
    fn a_start_that_the_kernel_refuses_leaves_the_number_that_stood() {
        use rustix::process::{getrlimit, setrlimit, Resource, Rlimit};
        if let Some(stage) = std::env::var_os(NO_PROCESS) {
            let maximum = getrlimit(Resource::Nproc).maximum;
            let none = Some(0);
            let lowered = Rlimit {
                current: none,
                maximum,
            };
            setrlimit(Resource::Nproc, lowered).expect("lower the soft limit");
            let (mut stands, limit) = (Some(2), ACTIVITY_TIMEOUT);
            let command = ["sh", "-c", "printf '# Ran\\n' >\"$2\"", "stage"];
            let made = run_numbered(
                &command,
                "",
                Path::new(&stage),
                limit,
                (0o600, 0o700),
                false,
                &mut stands,
            );
            std::process::exit(match (made, stands) {
                (Err(RunError::Unavailable(_)), Some(2)) => 3,
                (Err(RunError::Unavailable(_)), _) => 4,
                (Ok(_), _) => 5,
                _ => 6,
            });
        }
        let fixture = order::Fixture::new("refused");
        let dir = &fixture.0;
        let name = "workflow::activities::tests::\
                    a_start_that_the_kernel_refuses_leaves_the_number_that_stood";
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name])
            .env(NO_PROCESS, dir.join("stage"))
            .output()
            .expect("run this test again as a child");
        let left = dir.join("stage/attempt-1").exists();
        if child.status.code() == Some(5) {
            eprintln!("a start passes under a limit of 0 processes here: passed over");
            return;
        }
        assert_eq!(child.status.code(), Some(3), "{child:?}");
        assert!(!left, "the refused making's directory stands");
    }

    /// A stage whose deadline has passed where its work begins, as one at the case's start has,
    /// starts no command and makes no directory of its runs, and its failure says so; one whose
    /// deadline lies ahead runs its command once (issue 130). The deadlines are made on the
    /// monotonic clock that the check reads. Rejects a check left out or made behind the
    /// command's start, and one that compares the wrong way.
    #[test]
    fn a_stage_that_begins_behind_its_attempts_deadline_starts_no_command() {
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let dir = base.join(format!("factory-runtime-deadline-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let request = request_in(&dir, "result.json");
        let ran = dir.join("ran").to_str().unwrap().to_owned();
        // The marker is the script's `$0`; the runner adds the instruction and the evidence.
        let script = "echo started >>\"$0\"; echo evidence >\"$2\"";
        let command = ["sh", "-c", script, &ran].map(String::from);
        let now = Instant::now();
        let limit = ACTIVITY_TIMEOUT;
        let stage = |by| run_stage(&command, &request, APPLY, held_at(by), "", limit, Ok);
        let late = match stage(now) {
            Err(ActivityError::Application(failure)) => failure.source_error().to_string(),
            other => panic!("expected an application failure, found {other:?}"),
        };
        let runs = dir.join("runs").exists();
        let ahead = stage(now + std::time::Duration::from_secs(60));
        let started = fs::read_to_string(&ran).unwrap_or_default();
        fs::remove_dir_all(&dir).unwrap();
        let expected = "the attempt's deadline passed ahead of the apply command's start";
        assert_eq!((late.as_str(), runs), (expected, false));
        assert!(ahead.is_ok(), "{ahead:?}");
        assert_eq!(started, "started\n");
    }

    /// An entry that stands at the result's path where a stage begins, an install, an application
    /// and a read in turn, starts no command and makes no directory, and the stage gives that
    /// reason, in a failure that the record reads `failed` with no evidence by the workflow's two
    /// readings of an attempt's end (the contract's part 11): the request's own result, another
    /// request's, a directory, and a link that leads nowhere, which stands by its name, each under
    /// an allowance that stands and with no deadline of the engine's. A stage
    /// whose first making is refused, by a file at the name of `runs` that goes where the
    /// riding-out first asks the engine ahead of its wait, makes its files again a second later:
    /// with a result laid in that moment no command of the install, the application or the read
    /// starts and each gives the same reason, and with none laid each starts its command once; nor
    /// does one start where the file goes and the result is laid one making later, ahead of the
    /// third. These nine run at one time, each in a directory of its own. The engine holds each
    /// attempt throughout. Rejects a look at the application alone, one at the entry alone, one
    /// ahead of a read's further makings alone, one that leaves the third making out, one that
    /// follows a link, one that reads the entry for a result
    /// or for its id, one that stands beside the engine's deadline alone, and an end that the
    /// record reads `unknown`.
    #[test]
    fn a_stage_starts_no_command_once_an_entry_stands_at_its_updates_result_path() {
        use crate::update::record::Read as Verified;
        use crate::workflow::{acted, read};
        fn stage(
            dir: &Path,
            request: &Request,
            name: &str,
            bound: Option<Bound<'_>>,
        ) -> Result<PathBuf, ActivityError> {
            let (command, limit) = (noted(dir, 0), ACTIVITY_TIMEOUT);
            match name {
                VERIFY => run_stage(&command, request, name, bound, "", limit, Ok),
                _ => run_applier(&command, request, name, bound, "", limit),
            }
        }
        // What the attempt left, taken away behind it: its reason, its starts, its directory, and
        // whether the record reads its end `failed` with no evidence.
        type Left = (String, usize, bool, bool);
        fn left(dir: &Path, name: &str, ended: Result<PathBuf, ActivityError>) -> Left {
            let (told, failed) = match ended {
                Err(ActivityError::Application(failure)) => {
                    let told = failure.source_error().to_string();
                    let ended = ends::reported_by(ActivityError::Application(failure));
                    let failed = match name {
                        VERIFY => read(Err(ended)) == Verified::Failed(None),
                        _ => acted(Err(ended)) == Acted::Failed(None),
                    };
                    (told, failed)
                }
                other => (format!("{other:?}"), false),
            };
            let runs = dir.join("runs");
            let found = (told, starts(dir), runs.exists(), failed);
            let _ = fs::remove_file(dir.join("starts"));
            let _ = fs::remove_dir_all(&runs);
            found
        }
        let dir = hold_dir("stage-replied");
        let request = request_in(&dir, "result.json");
        let stages = [INSTALL, APPLY, VERIFY];
        let mut entry = Vec::new();
        for kind in ["own", "another's", "directory", "link"] {
            let path = request.result();
            let other = UpdateResult {
                id: "update-9".into(),
                ..completed()
            };
            match kind {
                "own" => completed().write(path).unwrap(),
                "another's" => other.write(path).unwrap(),
                "directory" => fs::create_dir(path).unwrap(),
                _ => std::os::unix::fs::symlink("nowhere", path).unwrap(),
            }
            // Under an allowance that stands 10 seconds on, and with no deadline of the engine's.
            for bound in [held(10_000), None] {
                let ended = |name| left(&dir, name, stage(&dir, &request, name, bound));
                entry.extend(stages.map(ended));
            }
            match kind {
                "directory" => fs::remove_dir(path).unwrap(),
                _ => fs::remove_file(path).unwrap(),
            }
        }
        fs::remove_dir_all(&dir).unwrap();
        let row = |name: &'static str, replied: bool, refused: u32| {
            let dir = hold_dir(&format!("stage-ridden-{name}-{replied}-{refused}"));
            let request = request_in(&dir, "result.json");
            let runs = dir.join("runs");
            fs::write(&runs, "").unwrap();
            let asked = std::cell::Cell::new(0);
            // Asked at the entry, then ahead of each wait and behind it.
            let word = || {
                asked.set(asked.get() + 1);
                if asked.get() == 2 * refused {
                    fs::remove_file(&runs).unwrap();
                    if replied {
                        fs::write(request.result(), "a result\n").unwrap();
                    }
                }
                false
            };
            let until = Instant::now() + Duration::from_secs(10);
            let ended = stage(&dir, &request, name, Some(Bound { until, gone: &word }));
            let found = left(&dir, name, ended);
            fs::remove_dir_all(&dir).unwrap();
            found
        };
        // Whether a result is laid where `runs` opens, and how many refused makings lie ahead.
        let rows = [(true, 1), (false, 1), (true, 2)];
        let rows = stages.map(|name| rows.map(|(replied, refused)| (name, replied, refused)));
        let rode: Vec<Left> = std::thread::scope(|scope| {
            let rows = rows.as_flattened().iter();
            let rows: Vec<_> = rows
                .map(|&(name, replied, refused)| scope.spawn(move || row(name, replied, refused)))
                .collect();
            rows.into_iter().map(|row| row.join().unwrap()).collect()
        });
        let none = |name| {
            let reason = "an entry stood at the result's path ahead of the";
            (format!("{reason} {name} command's start"), 0, false, true)
        };
        let expected = stages.map(none);
        assert_eq!(entry, vec![expected; 8].concat());
        for (&(name, replied, refused), found) in rows.as_flattened().iter().zip(rode) {
            if replied {
                let behind = format!("{name} behind a result and {refused} refused");
                assert_eq!(found, none(name), "{behind}");
            } else {
                assert!(found.0.starts_with("Ok("), "{name}: {found:?}");
                assert_eq!((found.1, found.2), (1, true), "{name} with none laid");
            }
        }
    }

    /// Which end an attempt beside an entry at the result's path gives where another meets it as
    /// well. An attempt whose deadline has passed, and one that the engine let go, each says so
    /// and not that an entry stood, since the stage asks the allowance and the engine's word
    /// first; beside a link at `runs` the attempt says that an entry stood, since the look stands
    /// ahead of the question for a link. None starts the command. Rejects a look ahead of the
    /// allowance and of the engine's word, and one behind the question for a link.
    #[test]
    fn an_attempt_beside_an_entry_at_the_results_path_gives_the_reason_that_is_asked_first() {
        let dir = hold_dir("stage-reasons");
        let request = request_in(&dir, "result.json");
        completed().write(request.result()).unwrap();
        let (command, limit) = (noted(&dir, 0), ACTIVITY_TIMEOUT);
        let told = |bound: Option<Bound<'_>>| {
            let ended = run_applier(&command, &request, APPLY, bound, "", limit);
            match ended {
                Err(ActivityError::Application(failure)) => failure.source_error().to_string(),
                other => format!("{other:?}"),
            }
        };
        let passed = told(held_at(Instant::now()));
        let (until, let_go) = (Instant::now() + Duration::from_secs(10), || true);
        let gone = told(Some(Bound {
            until,
            gone: &let_go,
        }));
        std::os::unix::fs::symlink("elsewhere", dir.join("runs")).unwrap();
        let linked = told(held(10_000));
        let started = starts(&dir);
        fs::remove_dir_all(&dir).unwrap();
        let ahead = "ahead of the apply command's start";
        let expected = [
            format!("the attempt's deadline passed {ahead}"),
            format!("the engine let the attempt go {ahead}"),
            format!("an entry stood at the result's path {ahead}"),
        ];
        assert_eq!([passed, gone, linked], expected);
        assert_eq!(started, 0);
    }

    /// A look at the result's path that the system refuses is a refused making, which names that
    /// path: the result lies under a plain file. Under an allowance that leaves no time for a
    /// second making the read ends with that refusal and starts no verifier; under one that stands
    /// 10 seconds on, where the file gives way to a directory when the riding-out first asks the
    /// engine ahead of its wait, the read makes its files again a second later and starts the
    /// verifier once. Rejects a refused look taken for no entry, behind which the making is refused
    /// at another name, one taken for an entry, and one that ends the attempt.
    #[test]
    fn a_look_at_the_results_path_that_the_system_refuses_is_made_again_as_a_refused_making() {
        let dir = hold_dir("look-refused");
        let request = request_in(&dir, "x/result.json");
        let closed = dir.join("x");
        fs::write(&closed, "").unwrap();
        let (command, limit) = (noted(&dir, 0), ACTIVITY_TIMEOUT);
        let verify =
            |bound: Option<Bound<'_>>| run_stage(&command, &request, VERIFY, bound, "", limit, Ok);
        let refused = verify(held(1_500));
        let unstarted = starts(&dir);
        let asked = std::cell::Cell::new(0);
        // Asked at the entry, then ahead of the wait and behind it.
        let word = || {
            asked.set(asked.get() + 1);
            if asked.get() == 2 {
                fs::remove_file(&closed).unwrap();
                fs::create_dir(&closed).unwrap();
            }
            false
        };
        let until = Instant::now() + Duration::from_secs(10);
        let again = verify(Some(Bound { until, gone: &word }));
        let started = starts(&dir);
        fs::remove_dir_all(&dir).unwrap();
        let Err(ActivityError::Application(failure)) = refused else {
            panic!("{refused:?}, {unstarted} started");
        };
        let named = format!("the run failed: {}: ", request.result().display());
        let told = failure.source_error().to_string();
        assert!(told.starts_with(&named), "{told}");
        assert_eq!(unstarted, 0, "behind the refused look");
        assert!(again.is_ok(), "{again:?}");
        assert_eq!(started, 1, "behind the look that passed");
    }

    /// An activity's work runs on a thread of its own, which knows the moment of its hand-over
    /// and runs in the runtime's context it was handed over in, and gives back its value; a panic
    /// of the work reaches the awaiting side as a failure that names the panic's message. The
    /// waits for the value and the panic are bounded from outside, so a result that never comes
    /// fails the case. Rejects a hand-over to the runtime's pool, a work's panic that leaves the
    /// future pending, one reported with no message, and a thread with no runtime's context.
    #[test]
    fn an_activitys_work_runs_on_a_thread_of_its_own_and_its_panic_fails_the_activity() {
        fn within<R: Send + 'static>(
            work: impl FnOnce() -> R + Send + 'static,
        ) -> std::io::Result<R> {
            let (sent, received) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let done = futures::executor::block_on(super::tokio::task::spawn_blocking(work));
                sent.send(done)
            });
            let done = received.recv_timeout(std::time::Duration::from_secs(10));
            done.expect("the work's end in time")
        }
        let thread = || {
            let name = std::thread::current().name().map(str::to_owned);
            (name, super::tokio::task::handed().is_some())
        };
        assert_eq!(within(thread).unwrap(), (Some("activity".into()), true));
        let runtime = ::tokio::runtime::Runtime::new().unwrap();
        let entered = || ::tokio::runtime::Handle::try_current().is_ok();
        let entered = runtime.block_on(async { super::tokio::task::spawn_blocking(entered).await });
        assert!(entered.unwrap(), "no runtime's context");
        let panicked = within(|| -> u8 { panic!("a made panic") }).unwrap_err();
        let expected = "the activity's work panicked: a made panic";
        assert_eq!(panicked.to_string(), expected);
    }

    /// Each entry that a laying, a stage and a reply create for a request takes the request
    /// file's access bits, each row by hand at umask 022, in a child: a file at 640 gives files of
    /// 640 and directories of 750, one at 266, which its owner does not read, so that its open is
    /// refused and its bytes are not compared, gives 600 and 700 (a row passed over for a user whom
    /// no mode keeps from the file, whose open is not refused), one at 751 gives files of 640, with
    /// no execute bit, and directories of 751, one at 400 gives 400 under 700, one at 666 gives
    /// 644 and 755, and one that is gone at the creation, or whose path names a directory by then,
    /// gives 600 and 700; the modes handed to the create calls are the same, so none holds a bit
    /// that the umask masks. The evidence is the command's. The instruction is laid at
    /// version 1 and read, then laid at version 2, so the file the walk reads is the one created
    /// in the first's place. Rejects a writer left at the umask's mode, 644 and 755 at umask 022,
    /// the replacement of a lower version's instruction among them, a directory with no owner
    /// write for a request at 400, a mode that leaves the umask to the kernel, and the bits of an
    /// entry that is no regular file (issue #83); and a file of text with an execute bit, 751
    /// where 640, and execute bits dropped ahead of the directory's mode, 750 where 751 (issue
    /// #124, decision 4).
    #[test]
    fn each_entry_made_for_a_request_takes_the_request_files_access_bits() {
        use std::os::unix::fs::PermissionsExt;
        let Some(root) = child::body(
            module_path!(),
            "each_entry_made_for_a_request_takes_the_request_files_access_bits",
        ) else {
            return;
        };
        let dir = root.join("made");
        let command = ["sh", "-c", "echo evidence >\"$1\""].map(String::from);
        // A request file's mode, 0 for a file that is gone and 40755 for a directory in its
        // place, then its files' and directories'.
        let rows = [
            (0o640, 0o640, 0o750),
            (0o266, 0o600, 0o700),
            (0o751, 0o640, 0o751),
            (0o400, 0o400, 0o700),
            (0o666, 0o644, 0o755),
            (0, 0o600, 0o700),
            (0o40755, 0o600, 0o700),
        ];
        for (bits, files, dirs) in rows {
            fs::create_dir(&dir).unwrap();
            let request = request_in(&dir, "x/y/result.json");
            let file = dir.join("request.json");
            match bits {
                0 => fs::remove_file(&file).unwrap(),
                0o40755 => fs::remove_file(&file)
                    .and_then(|()| fs::create_dir(&file))
                    .unwrap(),
                bits => fs::set_permissions(&file, fs::Permissions::from_mode(bits)).unwrap(),
            }
            if bits == 0o266 {
                // A user whom no mode keeps from a file, root among them, opens it.
                let Err(denied) = fs::File::open(&file) else {
                    eprintln!(
                        "a file at 266 opens for this user, so no open is refused: row passed over"
                    );
                    fs::remove_dir_all(&dir).unwrap();
                    continue;
                };
                assert_eq!(
                    denied.kind(),
                    std::io::ErrorKind::PermissionDenied,
                    "266: the open"
                );
            }
            let handed = request.modes();
            // The reply comes first here, so that each of the three creates its own directories.
            let result = UpdateResult::of("update-7", Some("ada".into()), Ok("/e.md".into()));
            write_result(&request, &result).unwrap();
            lay_instruction(&request, "ada", 1).unwrap();
            let first = fs::metadata(request.instruction("ada")).unwrap();
            let first = first.permissions().mode() & 0o7777;
            lay_instruction(&request, "ada", 2).unwrap();
            let second = fs::read_to_string(request.instruction("ada")).unwrap();
            let (text, limit) = ("# Stage\n", ACTIVITY_TIMEOUT);
            // No stage starts beside an entry at the result's path.
            fs::rename(request.result(), request.beside().join("moved.json")).unwrap();
            run_stage(&command, &request, APPLY, None, text, limit, Ok).unwrap();
            let (mut made, mut left) = ([Vec::new(), Vec::new()], vec![dir.join("x")]);
            while let Some(path) = left.pop() {
                let entry = fs::metadata(&path).unwrap();
                if entry.is_dir() {
                    left.extend(fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
                }
                if !path.ends_with("evidence.md") {
                    // A directory can take a set-group-ID bit from the one above it.
                    let read = if entry.is_dir() { 0o777 } else { 0o7777 };
                    made[usize::from(entry.is_dir())].push(entry.permissions().mode() & read);
                }
            }
            fs::remove_dir_all(&dir).unwrap();
            assert_eq!(handed, (files, dirs), "{bits:o}: the modes handed");
            assert_eq!(made[0], [files; 4], "{bits:o}: the files");
            assert_eq!(first, files, "{bits:o}: the instruction at version 1");
            assert!(second.contains("- authority: 2\n"), "{bits:o}: {second}");
            assert_eq!(made[1], [dirs; 8], "{bits:o}: the directories");
        }
    }

    /// A request file that its owner narrows while a reply or a laying syncs its directories
    /// narrows the file that the write then creates: by hand, a request at 600 at the start and at
    /// 400 from the write's first sync on leaves a result and an instruction of 400, at umask 022
    /// in a child. Rejects a file mode looked up ahead of the syncs, 600 there (the panel's
    /// finding C8).
    #[test]
    fn a_request_narrowed_while_a_write_syncs_narrows_the_file_the_write_creates() {
        use std::os::unix::fs::PermissionsExt;
        let name = "a_request_narrowed_while_a_write_syncs_narrows_the_file_the_write_creates";
        let Some(dir) = child::body(module_path!(), name) else {
            return;
        };
        let request = request_in(&dir, "x/result.json");
        let result = UpdateResult::of("update-7", Some("ada".into()), Ok("/e.md".into()));
        let writes: [&dyn Fn() -> Result<(), FormatError>; 2] =
            [&|| write_result(&request, &result), &|| {
                lay_instruction(&request, "ada", 1)
            }];
        let made = [request.result().to_path_buf(), request.instruction("ada")];
        let modes = [0, 1].map(|n| {
            let file = dir.join("request.json");
            let at = move |bits| {
                fs::set_permissions(&file, fs::Permissions::from_mode(bits)).unwrap();
            };
            at(0o600);
            crate::update::recorder::at_next_call(move || at(0o400));
            writes[n]().unwrap();
            fs::metadata(&made[n]).unwrap().permissions().mode() & 0o777
        });
        assert_eq!(modes, [0o400; 2]);
    }

    /// A request file that its owner narrows while a laying waits for its turn narrows the
    /// instruction that the laying then creates: by hand, a request at 600 at the laying's start
    /// and at 400 from its wait on, under the lock of the instruction's directory that this test
    /// holds, leaves an instruction of 400, at umask 022 in a child. Rejects a file
    /// mode looked up ahead of the wait for the turn, 600 there, where the laying reaches its
    /// wait within the 200 ms that the test gives it.
    #[test]
    fn a_request_narrowed_while_a_laying_waits_its_turn_narrows_the_instruction() {
        use std::os::unix::fs::PermissionsExt;
        let name = "a_request_narrowed_while_a_laying_waits_its_turn_narrows_the_instruction";
        let Some(dir) = child::body(module_path!(), name) else {
            return;
        };
        let request = request_in(&dir, "x/result.json");
        let file = dir.join("request.json");
        let at = |bits| fs::set_permissions(&file, fs::Permissions::from_mode(bits)).unwrap();
        at(0o600);
        let path = request.instruction("ada");
        let holder = path.parent().unwrap();
        fs::create_dir_all(holder).unwrap();
        let turn = fs::File::open(holder).unwrap();
        turn.lock().unwrap();
        let laid = std::thread::scope(|scope| {
            let laying = scope.spawn(|| lay_instruction(&request, "ada", 1));
            std::thread::sleep(std::time::Duration::from_millis(200));
            at(0o400);
            turn.unlock().unwrap();
            laying.join().unwrap()
        });
        let mode = fs::metadata(&path).map(|made| made.permissions().mode() & 0o777);
        laid.unwrap();
        assert_eq!(mode.unwrap(), 0o400);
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
        let ActivityError::Application(refused) = laid.expect_err("a result through sub/..") else {
            panic!("the laying ended with no application failure")
        };
        let refused = refused.source_error().to_string();
        assert!(refused.starts_with("field `result`: "), "{refused}");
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
        let fixture = order::Fixture::new("ver");
        let request = fixture.request("result.json");
        let path = request.instruction("ada");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let own = |version| assignment_instruction(&request, "ada", version);
        let other = |version| own(version).replace("Add a row", "Remove a row");
        lay_own(&request, 1).unwrap();
        let back = lay_own(&request, 3).map(|()| fs::read_to_string(&path).unwrap());
        fs::write(&path, other(1)).unwrap();
        let lower = lay_own(&request, 3).map_err(|e| (e, fs::read_to_string(&path).unwrap()));
        fs::write(&path, other(5)).unwrap();
        let higher = lay_own(&request, 3).map_err(|e| (e, fs::read_to_string(&path).unwrap()));
        fs::write(&path, own(5)).unwrap();
        let later = lay_own(&request, 3).map_err(|e| (e, fs::read_to_string(&path).unwrap()));
        assert_eq!(back.unwrap(), own(3), "the owner's own earlier instruction");
        for (laid, kept) in [(lower, other(1)), (higher, other(5)), (later, own(5))] {
            let (refused, standing) = laid.expect_err("no earlier instruction of its own stands");
            assert!(matches!(refused, FormatError::Stands { .. }), "{refused:?}");
            assert_eq!(standing, kept);
        }
    }

    /// A later laying finds each file that this request laid for the name, whichever of a version's
    /// two forms the file has, and puts version 3 in its place: the instruction of version 1 with
    /// `answer by` and without it, and the notice of version 2. The instruction of version 3 in the
    /// form that this laying does not write counts as laid and stays. Every other file stays and
    /// ends the laying: each of those with one byte more, an instruction that states another
    /// successor or was counted from an acceptance a second later, a notice of version 2 of such an
    /// acceptance, which another request of the same id left, and the notice of version 3 and
    /// of version 4. The laying is at the terms of a deadline that a task has read. Rejects a
    /// laying that knows the form it writes alone, which fails a duty's return behind the
    /// deadline, one that reads the version or the items and not the bytes, and one that takes any
    /// notice for an earlier file.
    #[test]
    fn a_later_laying_replaces_either_form_of_its_own_earlier_file_and_no_other() {
        let dir = hold_dir("forms");
        let request = request_in(&dir, "result.json");
        let path = request.instruction("ada");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let form = |answer_by| Terms {
            answer_by,
            ..terms(None)
        };
        let text =
            |version, terms: &Terms| super::assignment_instruction(&request, "ada", version, terms);
        let notice = |version| moved_notice(&request, "ada", version, &terms(None));
        let later = Terms {
            accepted_at: terms(None).accepted_at + Duration::from_secs(1),
            ..form(true)
        };
        let other = Terms {
            successor: "lim".into(),
            ..form(true)
        };
        let own = [text(1, &form(true)), text(1, &form(false)), notice(2)];
        let equal = text(3, &form(true));
        let more = own.iter().chain([&equal]).map(|text| format!("{text}\n"));
        let others = [
            text(1, &later),
            text(1, &other),
            moved_notice(&request, "ada", 2, &later),
            notice(3),
            notice(4),
        ];
        let kept: Vec<String> = more.chain(others).collect();
        let laid = |standing: &String| {
            fs::write(&path, standing).unwrap();
            let laid = super::lay_instruction(&request, "ada", 3, &form(false));
            (laid, fs::read_to_string(&path).unwrap())
        };
        let replaced = own.each_ref().map(laid);
        let stood: Vec<_> = kept.iter().map(laid).collect();
        let counted = laid(&equal);
        let third = text(3, &form(false));
        fs::remove_dir_all(&dir).unwrap();
        assert_ne!(own[0], own[1]);
        for (laid, stands) in replaced {
            laid.unwrap();
            assert_eq!(stands, third);
        }
        counted.0.unwrap();
        assert_eq!(counted.1, equal);
        for ((laid, stands), kept) in stood.into_iter().zip(kept) {
            assert!(matches!(laid, Err(FormatError::Stands { .. })), "{kept}");
            assert_eq!(stands, kept);
        }
    }

    /// What [`own_file`] says of `ada`'s file with the bytes `change` makes of an earlier build's
    /// instruction of version 2, for "the update" and for "the dashboard update". The text is
    /// written here by hand from `2c316bbdd73d1a7ce9db05788886c29b60fdab47` and
    /// `3f76aac0da333d472a51c8ce2aa794cdf1bced16`.
    fn of_earlier_builds(tag: &str, change: fn(String) -> String) -> [Option<Own>; 2] {
        let dir = hold_dir(tag);
        let request = request_in(&dir, "result.json");
        let result = fs::canonicalize(&dir).unwrap().join("result.json");
        fs::remove_dir_all(&dir).unwrap();
        ["the update", "the dashboard update"].map(|owned| {
            let text = format!(
                "# Assignment\n\n\
                 You own {owned} of request update-7. Answer once you take the duty; the update \
                 goes on behind your answer.\n\n\
                 - request: update-7\n\
                 - change: Add a row\n\
                 - authority: 2\n\
                 - result: {}\n\n\
                 The answer:\n\n    \
                 factory-runtime answer --request update-7 --as ada --authority 2\n",
                result.display()
            );
            own_file(&request, "ada", &terms(None), change(text).as_bytes())
        })
    }

    /// An instruction that an earlier build of `main` laid, in either wording, is the request's own
    /// instruction at the version it states. Rejects a judgment that knows the present words alone,
    /// and one that knows one of the two wordings.
    #[test]
    fn an_earlier_builds_instruction_is_the_requests_own_at_its_version() {
        let own = Some(Own::Instruction(2));
        assert_eq!(of_earlier_builds("earlier", |text| text), [own, own]);
    }

    /// The same file with its last byte gone, with one byte more, or with one byte of its words
    /// changed is not the request's own, where the whole file is. Rejects a judgment that reads an
    /// earlier build's file by its items or its version and not by its bytes.
    #[test]
    fn an_earlier_builds_instruction_with_one_byte_changed_is_not_the_requests_own() {
        let own = Some(Own::Instruction(2));
        assert_eq!(of_earlier_builds("earlier-whole", |text| text), [own, own]);
        let changes: [fn(String) -> String; 3] = [
            |text| text[..text.len() - 1].to_owned(),
            |text| text + "\n",
            |text| text.replacen("Answer once", "answer once", 1),
        ];
        for change in changes {
            assert_eq!(of_earlier_builds("earlier-byte", change), [None, None]);
        }
    }

    /// The laying's look for an earlier instruction reads a standing file no further than the
    /// writer's own check of it does: a sparse file of 1 TiB whose head is this request's own
    /// instruction of a lower version ends the laying inside 10 seconds with the file named as
    /// another's, and stays. The laying runs in a child, whose peak of mapped memory it raises by
    /// less than 64 MiB. Rejects a look that reads the file to its end or reserves its length,
    /// and one that takes a longer file for the instruction it begins with (pull request 163,
    /// round 1's C1).
    #[test]
    fn a_laying_leaves_a_sparse_file_of_a_tebibyte_at_its_name_as_anothers() {
        if let Some(dir) = child::root() {
            let request = request_in(Path::new(&dir), "result.json");
            let path = request.instruction("ada");
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, assignment_instruction(&request, "ada", 1)).unwrap();
            let file = fs::File::options().write(true).open(&path).unwrap();
            file.set_len(1 << 40).unwrap();
            let peak = || {
                let status = fs::read_to_string("/proc/self/status").unwrap();
                let kib = status.split("VmPeak:").nth(1).unwrap();
                kib.split_whitespace().next().unwrap().parse::<u64>()
            };
            let (sender, receiver) = mpsc::channel();
            std::thread::spawn(move || {
                let ahead = peak().unwrap();
                let laid = lay_own(&request, 2);
                sender.send((laid, peak().unwrap() - ahead))
            });
            let (laid, grown) = receiver
                .recv_timeout(Duration::from_secs(10))
                .expect("the laying returns inside 10 seconds");
            assert!(matches!(laid, Err(FormatError::Stands { .. })), "{laid:?}");
            assert!(grown < 64 * 1024, "the peak grew by {grown} KiB");
            assert_eq!(file.metadata().unwrap().len(), 1 << 40, "it stays");
            return;
        }
        let dir = hold_dir("sparse-instruction");
        let name = "a_laying_leaves_a_sparse_file_of_a_tebibyte_at_its_name_as_anothers";
        let child = child::run(module_path!(), name, "022", &dir);
        fs::remove_dir_all(&dir).unwrap();
        assert!(child::ran_once(&child), "{child:?}");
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

    /// A duty goes from `ada` to `lin` under version 2 and back under version 3. Behind each raise
    /// the giver's file is the notice, written here by hand for the first: it names the request and
    /// version 2 in an item that is not `- authority: `, and holds no command that answers. The
    /// duty's return puts `ada`'s instruction in the notice's place. Then version 2's laying comes
    /// late: it is refused at once at `lin`'s notice of version 3, and its notice leaves `ada`'s
    /// instruction of version 3. Rejects a laying that leaves the former holder its command, one
    /// that takes a notice for another's file and so fails the duty's return, one that takes a
    /// notice of any version for an earlier file, and a notice over a later version's instruction,
    /// which takes the present holder's command away.
    #[test]
    fn a_laying_behind_a_raise_puts_a_notice_in_the_former_holders_file() {
        let dir = hold_dir("notice");
        let request = request_in(&dir, "result.json");
        let raised = |name: &str, version, former| {
            super::assigned(&request, name, version, &terms(Some(former)))
        };
        let files = || ["ada", "lin"].map(|n| fs::read_to_string(request.instruction(n)).unwrap());
        assigned(&request, "ada", 1).unwrap();
        raised("lin", 2, "ada").unwrap();
        let given = files();
        raised("ada", 3, "lin").unwrap();
        let back = files();
        let late = handed(raised("lin", 2, "ada").expect_err("a later version's notice"));
        give_notice(&request, "ada", 2, &terms(None)).unwrap();
        let behind = files();
        fs::remove_dir_all(&dir).unwrap();
        let notice = format!(
            "# Assignment moved on\n\nThe duty on the update of request update-7 moved on from ada, \
             so nothing is asked of you here and this file holds no command that answers.\n\n\
             - request: update-7\n- moved to version: 2\n- result: {}/result.json\n\
             - the update ends: 2026-12-20T09:16:00.250Z\n\nThe record \
             says who holds the duty now, under which version, and what the update waits for:\n\n    \
             factory-runtime record --request update-7 --out -\n\nThe command needs \
             `TEMPORAL_ADDRESS` and `TEMPORAL_NAMESPACE` of the installation whose worker laid this \
             file. This file is the runtime's: leave its bytes as laid and keep notes elsewhere. Where \
             an instruction is laid for ada again, it takes this file's place.\n",
            dir.display()
        );
        assert_eq!(given[0], notice);
        assert!(given[1].contains("\n- authority: 2\n"), "{}", given[1]);
        assert!(back[0].contains("\n- authority: 3\n"), "{}", back[0]);
        assert!(back[1].contains("\n- moved to version: 3\n"), "{}", back[1]);
        assert!(!late, "a late laying is not tried again");
        assert_eq!(behind, back);
    }

    /// What stands at the former holder's path and is not this request's own instruction for that
    /// name under a lower version stays byte for byte, and the new holder's laying passes over it:
    /// the instruction with one byte more, another change's, another holder's, the instruction of
    /// the version laid and of a higher one, an earlier notice, a link to an instruction, a
    /// directory that is a link, and a name that was laid nothing, where nothing is made, also where
    /// its directory cannot be opened or the file system takes no such name. Rejects a laying that
    /// such a path fails behind its own instruction, a
    /// notice judged by the stated version alone, one written through a link, one made where no
    /// instruction stood, and a laying that a former holder's own notes fail.
    #[test]
    fn a_notice_takes_the_place_of_the_requests_own_lower_instruction_alone() {
        use std::os::unix::fs::PermissionsExt;
        let dir = hold_dir("notice-alone");
        let request = request_in(&dir, "result.json");
        let own = |version| assignment_instruction(&request, "ada", version);
        let (path, kept) = (request.instruction("ada"), dir.join("kept.md"));
        let owner = path.parent().unwrap();
        fs::create_dir_all(owner).unwrap();
        let laid = || {
            let laid = super::assigned(&request, "lin", 2, &terms(Some("ada")));
            laid.map_err(|e| format!("{e:?}"))
        };
        let files = [
            ("a byte more", format!("{}\n", own(1))),
            ("another change", own(1).replace("Add a row", "Remove it")),
            (
                "another holder",
                super::assignment_instruction(&request, "kai", 1, &terms(None)),
            ),
            ("the version laid", own(2)),
            ("a higher version", own(3)),
            (
                "an earlier notice",
                moved_notice(&request, "ada", 1, &terms(None)),
            ),
        ];
        let stood = files.map(|(what, text)| {
            fs::write(&path, &text).unwrap();
            (what, laid(), fs::read_to_string(&path).unwrap() == text)
        });
        fs::remove_file(&path).unwrap();
        fs::write(&kept, own(1)).unwrap();
        std::os::unix::fs::symlink(&kept, &path).unwrap();
        let linked = (laid(), path.is_symlink());
        fs::remove_dir_all(owner).unwrap();
        fs::create_dir(dir.join("elsewhere")).unwrap();
        fs::write(dir.join("elsewhere/update-7.md"), own(1)).unwrap();
        std::os::unix::fs::symlink(dir.join("elsewhere"), owner).unwrap();
        let through = laid();
        let behind = [kept, dir.join("elsewhere/update-7.md")].map(fs::read_to_string);
        let links = owner.is_symlink();
        fs::remove_file(owner).unwrap();
        let nothing = laid();
        let made = owner.exists();
        fs::create_dir(owner).unwrap();
        fs::set_permissions(owner, fs::Permissions::from_mode(0o311)).unwrap();
        let closed = laid();
        fs::set_permissions(owner, fs::Permissions::from_mode(0o755)).unwrap();
        let long = "k".repeat(256);
        let unnamed = super::assigned(&request, "lin", 2, &terms(Some(&long)));
        let unnamed = unnamed.map_err(|e| format!("{e:?}"));
        let first = own(1);
        fs::remove_dir_all(&dir).unwrap();
        for (what, laid, kept) in stood {
            assert_eq!((laid, kept), (Ok(()), true), "{what}");
        }
        assert_eq!((linked, links), ((Ok(()), true), true));
        assert_eq!([through, nothing], [Ok(()), Ok(())]);
        assert_eq!([closed, unnamed], [Ok(()), Ok(())]);
        assert_eq!(behind.map(Result::unwrap), [first.clone(), first]);
        assert!(
            !made,
            "a directory was made for a name that was laid nothing"
        );
    }

    /// A former holder's directory that can be searched and not opened, at mode 311, with another's
    /// readable file at the name: the new holder's laying returns with its instruction laid, and
    /// the other file stands byte for byte with no notice. Rejects a judgment of the standing file
    /// that waits for the turn, whose open of the directory fails and has the laying tried again to
    /// its bound. Where the directory opens at that mode, as for root, that part is passed over.
    #[test]
    fn anothers_file_in_a_directory_that_cannot_be_opened_gets_no_notice_and_fails_nothing() {
        use std::os::unix::fs::PermissionsExt;
        let dir = hold_dir("notice-closed");
        let request = request_in(&dir, "result.json");
        let (path, other) = (request.instruction("ada"), "ada's own notes\n");
        let owner = path.parent().unwrap();
        fs::create_dir_all(owner).unwrap();
        fs::write(&path, other).unwrap();
        fs::set_permissions(owner, fs::Permissions::from_mode(0o311)).unwrap();
        let opens = fs::File::open(owner).is_ok();
        let laid = super::assigned(&request, "lin", 2, &terms(Some("ada")));
        let laid = laid.map_err(|e| format!("{e:?}"));
        fs::set_permissions(owner, fs::Permissions::from_mode(0o755)).unwrap();
        let instruction = fs::read_to_string(request.instruction("lin"));
        let stands = fs::read_to_string(&path).unwrap();
        let first = super::assignment_instruction(&request, "lin", 2, &terms(Some("ada")));
        fs::remove_dir_all(&dir).unwrap();
        if opens {
            eprintln!("the directory opens under mode 311 here: its refusal is passed over");
        }
        assert_eq!(laid, Ok(()));
        assert_eq!(instruction.unwrap(), first);
        assert_eq!(stands, other);
    }

    /// A notice whose last sync fails ends its laying as a system error, tried again, with the new
    /// holder's instruction already at its path; the next try finds the notice and syncs its
    /// directory again. The laying's other syncs are counted first, over a former holder that was
    /// laid nothing, so the failing call is the last of the notice's two. Rejects a notice whose
    /// failure is passed over, a further try that takes the standing notice for synced, and a
    /// notice ahead of the instruction, whose failure keeps the holder from its duty.
    #[test]
    fn a_notice_that_fails_is_tried_again_behind_the_instruction_that_stands() {
        let dir = hold_dir("notice-again");
        let request = request_in(&dir, "result.json");
        let laying = || super::assigned(&request, "lin", 2, &terms(Some("ada")));
        let (ada, lin) = (request.instruction("ada"), request.instruction("lin"));
        laying().unwrap();
        fs::remove_file(&lin).unwrap();
        assigned(&request, "ada", 1).unwrap();
        recorder::start(None, None);
        super::lay_instruction(&request, "lin", 2, &terms(None)).unwrap();
        let ahead = recorder::take().len();
        fs::remove_file(&lin).unwrap();
        // Behind the take's syncs: its walk, and the two of the hold that it finds standing. The
        // notice's file makes one ahead of its directory's.
        recorder::start(Some(3 + above().len() + ahead + 1), None);
        let failed = handed(laying().expect_err("the notice's directory did not sync"));
        let calls = recorder::take();
        let last = calls.last().map(|call| call.path.clone());
        let stands = lin.is_file();
        recorder::start(None, None);
        laying().unwrap();
        let again = recorder::take().last().map(|call| call.path.clone());
        let notice = fs::read_to_string(&ada).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        let owner = ada.parent().map(Path::to_path_buf);
        assert_eq!((failed, stands), (true, true));
        assert_eq!((&last, &again), (&owner, &owner));
        assert!(notice.contains("\n- moved to version: 2\n"), "{notice}");
    }

    /// A name that no holder has, `../x` and one of 201 bytes, ends its laying at once, not tried
    /// again, with nothing made beside the request's file; the name `ada` lays behind them. Rejects
    /// a laying that joins any text into its path, which lays `x/update-7.md` beside `assignments`
    /// (pull request 48, the third round's C16).
    #[test]
    fn a_name_that_no_holder_has_lays_nothing_and_is_not_tried_again() {
        let dir = hold_dir("no-holder");
        let request = request_in(&dir, "result.json");
        let made = || fs::read_dir(&dir).unwrap().count() - 1;
        let ends = ["../x", &"u".repeat(201)].map(|name| {
            let end = assigned(&request, name, 1);
            (end.map_err(handed), made())
        });
        let laid = assigned(&request, "ada", 1).is_ok() && request.instruction("ada").is_file();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(ends, [(Err(false), 0), (Err(false), 0)]);
        assert!(laid, "ada's instruction");
    }

    /// A conflicting instruction ends its laying at once also where the sync of `assignments`,
    /// ahead of the publication, fails: another change's instruction of this id stands at the
    /// name, the recorder fails that directory's sync, and the laying ends with the file named,
    /// not tried again, with that sync not called and the file as it was. A lower version of the
    /// request's own is no conflict: over it the same failed sync is the end, tried again.
    /// Rejects a laying that syncs first, which tries the sync again inside the holder's window
    /// and reads the conflict at the handoff alone (issue 144, round 1's C36), and a look that
    /// takes the request's own earlier instruction for a conflict.
    #[test]
    fn a_conflicting_instruction_ends_the_laying_ahead_of_a_directorys_failed_sync() {
        let dir = hold_dir("conflict-first");
        let request = request_in(&dir, "result.json");
        let (path, assignments) = (request.instruction("ada"), request.assignments());
        assigned(&request, "ada", 1).unwrap();
        let other = assignment_instruction(&request, "ada", 1).replace("Add a row", "Remove it");
        let lower = assignment_instruction(&request, "ada", 1);
        let ends = [(&other, 1), (&lower, 2)].map(|(standing, version)| {
            fs::write(&path, standing).unwrap();
            // Behind the take's syncs: its walk, and the two of the hold that it finds standing.
            recorder::start(Some(3 + above().len()), None);
            let end = assigned(&request, "ada", version).expect_err("no laying");
            let synced = recorder::take().iter().any(|c| c.path == assignments);
            let said = format!("{end:?}").contains("another file stands there already");
            let kept = fs::read_to_string(&path).unwrap() == *standing;
            (said, handed(end), synced, kept)
        });
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(ends[0], (true, false, false, true), "the conflict");
        assert_eq!(ends[1], (false, true, true, true), "the earlier version");
    }

    /// A laying that replaces a lower version's instruction gives the new one the bits that
    /// both the standing instruction and the handed mode hold, at umask 022 in a child, each row
    /// by hand (issue #124, decision 6): 600 under 644 is 600, which fails where the handed mode
    /// alone counts; 644 under 600 is 600, which rejects a repair that carries the standing
    /// file's mode over; and the crossed 640 under 604 is 600, which rejects the smaller of the
    /// two numbers, 604. A fourth row, 444 under 640, is 440: it keeps the group read bit that
    /// both hold and asks no owner write, which rejects a replacement that keeps owner bits alone.
    /// Each row holds the higher version's bytes at the path as well, so a
    /// standing file left as it was is no replacement.
    #[test]
    fn a_replaced_instruction_takes_the_bits_the_standing_one_and_the_handed_mode_both_hold() {
        use std::os::unix::fs::PermissionsExt;
        let rows = [
            (0o600, 0o644, 0o600),
            (0o644, 0o600, 0o600),
            (0o640, 0o604, 0o600),
            (0o444, 0o640, 0o440),
        ];
        if let Some(dir) = child::root() {
            let request = request_in(Path::new(&dir), "result.json");
            let own = |version| assignment_instruction(&request, "ada", version);
            let path = request.instruction("ada");
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            let found: Vec<String> = rows
                .iter()
                .map(|&(standing, handed, _)| {
                    fs::write(&path, own(1)).unwrap();
                    fs::set_permissions(&path, fs::Permissions::from_mode(standing)).unwrap();
                    lay_at(&request, 2, handed).unwrap();
                    let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o7777;
                    let laid = fs::read_to_string(&path).unwrap() == own(2);
                    fs::remove_file(&path).unwrap();
                    format!("{standing:o} under {handed:o}: {mode:o}, version 2: {laid}")
                })
                .collect();
            fs::write(Path::new(&dir).join("found"), found.join("\n")).unwrap();
            return;
        }
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let dir = base.join(format!("factory-runtime-replaced-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let name =
            "a_replaced_instruction_takes_the_bits_the_standing_one_and_the_handed_mode_both_hold";
        let child = child::run(module_path!(), name, "022", &dir);
        let found = fs::read_to_string(dir.join("found"));
        fs::remove_dir_all(&dir).unwrap();
        assert!(child::ran_once(&child), "{child:?}");
        let expected = rows.map(|(standing, handed, mode)| {
            format!("{standing:o} under {handed:o}: {mode:o}, version 2: true")
        });
        assert_eq!(found.unwrap(), expected.join("\n"));
    }

    /// A laying that replaces a lower version's instruction whose access list denies its group
    /// gives the new one no group bit, at umask 022 in a child, by hand: the standing instruction
    /// carries `user::rw-, user:<the caller>:r--, group::---, mask::r--, other::---`, so its mode
    /// reads 640, whose group bits are the list's mask and not the group's own entry; that entry
    /// `---` and the handed 640 hold no group bit in common, so the new instruction is 600.
    /// Rejects a replacement that takes the standing mode's group bits for the group's own,
    /// which lays the new instruction at 640 with no list: readable by the group that the list's
    /// own entry denied. Skipped where the file system keeps no access list.
    #[test]
    fn a_replaced_instruction_gives_its_group_no_bit_that_the_standing_list_denied_it() {
        use std::os::unix::fs::PermissionsExt;
        if let Some(dir) = child::root() {
            let request = request_in(Path::new(&dir), "result.json");
            let own = |version| assignment_instruction(&request, "ada", version);
            let path = request.instruction("ada");
            let mode = || fs::metadata(&path).unwrap().permissions().mode() & 0o7777;
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, own(1)).unwrap();
            // The attribute of the list above: its version, then each entry's tag and bits
            // with the id it names.
            let (user, r) = (rustix::process::getuid().as_raw(), 0x4_0000);
            let words = [2, 0x6_0001, !0, r | 2, user, 4, !0, r | 16, !0, 32, !0];
            let acl: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
            let none = rustix::fs::XattrFlags::empty();
            let found = match rustix::fs::setxattr(&path, "system.posix_acl_access", &acl, none) {
                Err(e) => format!("skipped: no ACL here: {e}"),
                Ok(()) => {
                    let standing = mode();
                    lay_at(&request, 2, 0o640).unwrap();
                    let laid = fs::read_to_string(&path).unwrap() == own(2);
                    format!("{standing:o} under 640: {:o}, version 2: {laid}", mode())
                }
            };
            fs::write(Path::new(&dir).join("found"), found).unwrap();
            return;
        }
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let dir = base.join(format!("factory-runtime-denied-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let name = "a_replaced_instruction_gives_its_group_no_bit_that_the_standing_list_denied_it";
        let child = child::run(module_path!(), name, "022", &dir);
        let found = fs::read_to_string(dir.join("found"));
        fs::remove_dir_all(&dir).unwrap();
        assert!(child::ran_once(&child), "{child:?}");
        let found = found.unwrap();
        if found.starts_with("skipped") {
            return eprintln!("acl: {found}");
        }
        assert_eq!(found, "640 under 640: 600, version 2: true");
    }

    /// A directory whose default ACL is `user::rwx, user:<the caller>:r-x, group::r-x, mask::r-x,
    /// other::---` gives each file made in it that list, so the request file and the instruction
    /// laid there read 640 by the directory's rule. At umask 022 in a child, by hand: the request
    /// lends 640 and 750 where its result's directory is to be made there, and the instruction is
    /// replaced at 640. It lends 600 and 700 beside a result in a directory with no default ACL, and
    /// in one that cannot be looked at. Once its own list, `group::---, mask::r--`, denies its
    /// group, it lends that mask there all the same, 640 and 750: the widening that docs/TRUST.md
    /// states. An instruction, a hold and an attempt under trees that hold no default ACL take 600
    /// and 700, though the result's directory holds one and its result takes 640, and an instruction
    /// takes 640 where its holder's directory alone does. A notice in that instruction's place
    /// takes 640 as well: the request file, whose entries `rw-` and `mask::r--` read 640, is lent as
    /// it reads there, and the instruction, made at 640 under a default mask of `r-x`, reads 640 too.
    /// The result's directory holds no default ACL, and asked in the place of the holder's it would
    /// lend the owner's 600 alone. A look that fails at a standing `runs`
    /// with none, below a directory that holds one, lends 600 and 700 of a listed file and of a
    /// plain one of 644. Rejects the owner's bits for each listed
    /// file, a look at the request file's own directory or at the result's for an entry made
    /// elsewhere, a failed look taken for a default ACL or for none, and one that asks the
    /// directory above. Skipped where no ACL is kept.
    #[test]
    fn a_listed_file_lends_its_mode_where_the_entry_s_directory_holds_a_default_acl() {
        use std::os::unix::fs::PermissionsExt;
        if let Some(dir) = child::root() {
            let (dir, user) = (Path::new(&dir), rustix::process::getuid().as_raw());
            for tree in [
                "plain/assignments/ada",
                "trees/assignments/ada",
                "trees/runs",
                "trees/holds",
            ] {
                fs::create_dir_all(dir.join(tree)).unwrap();
            }
            // An ACL's attribute: its version, then each entry's bits and tag, and the id it names.
            let list = |path: &Path, name: &str, [owner, named, group, mask]: [u32; 4]| {
                let tagged = [
                    (owner, 1, !0),
                    (named, 2, user),
                    (group, 4, !0),
                    (mask, 16, !0),
                ];
                let entries = tagged.into_iter().chain([(0, 32, !0)]);
                let words = entries.flat_map(|(bits, tag, id)| [bits * 0x1_0000 + tag, id]);
                let acl: Vec<u8> = [2]
                    .into_iter()
                    .chain(words)
                    .flat_map(u32::to_le_bytes)
                    .collect();
                rustix::fs::setxattr(path, name, &acl, rustix::fs::XattrFlags::empty())
            };
            let found = if let Err(e) = list(dir, "system.posix_acl_default", [7, 5, 5, 5]) {
                format!("skipped: no ACL here: {e}")
            } else {
                let lent = |(files, dirs): (u32, u32)| format!("{files:o} {dirs:o}");
                let at = |result: &str| lent(request_in(dir, result).modes());
                let [made, plain] = ["made/result.json", "plain/result.json"].map(at);
                let request = request_in(dir, "result.json");
                let own = |version| assignment_instruction(&request, "ada", version);
                let path = request.instruction("ada");
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                for version in [1, 2] {
                    lay_at(&request, version, 0o640).unwrap();
                }
                let laid = fs::metadata(&path).unwrap().permissions().mode() & 0o7777;
                // The second version's bytes stand, under a list that a plain file of 640 lacks.
                assert_eq!(fs::read_to_string(&path).unwrap(), own(2));
                rustix::fs::getxattr_query(&path, "system.posix_acl_access").unwrap();
                let text = fs::read_to_string(dir.join("request.json")).unwrap();
                let unasked = lent(crate::update::modes(
                    &dir.join("request.json"),
                    Some(&text),
                    &dir.join("none"),
                ));
                let file = dir.join("request.json");
                list(&file, "system.posix_acl_access", [6, 4, 0, 4]).unwrap();
                let denied = at("made/result.json");
                // Trees that stood ahead of a default ACL hold none, or one that is not the result's.
                let default = "system.posix_acl_default";
                list(&dir.join("trees"), default, [7, 5, 5, 5]).unwrap();
                list(&dir.join("plain/assignments/ada"), default, [7, 5, 5, 5]).unwrap();
                let read = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
                let request = request_in(dir, "plain/result.json");
                lay_instruction(&request, "ada", 1).unwrap();
                let shared = read(&request.instruction("ada"));
                super::assigned(&request, "lin", 2, &terms(Some("ada"))).unwrap();
                let given = fs::read_to_string(request.instruction("ada")).unwrap();
                assert_eq!(given, moved_notice(&request, "ada", 2, &terms(None)));
                let notice = read(&request.instruction("ada"));
                let request = request_in(dir, "trees/result.json");
                lay_instruction(&request, "ada", 1).unwrap();
                hold::take(&request).unwrap();
                let (run, limit) = (noted(dir, 0), Duration::from_secs(10));
                let ran = staged(&run, &request, APPLY, None, "", limit, &mut None).unwrap();
                let attempt = ran.unwrap().with_file_name("instruction.md");
                write_result(&request, &completed()).unwrap();
                let result = read(request.result());
                let under = [
                    request.instruction("ada"),
                    request.hold(),
                    request.runs(),
                    attempt,
                ];
                let under = under.map(|path| format!("{:o}", read(&path))).join(" ");
                // A look at `runs` fails while its parent, which holds a default ACL, gives no search.
                let set = |path: &Path, bits| {
                    fs::set_permissions(path, fs::Permissions::from_mode(bits)).unwrap();
                };
                let unlooked = || lent(request.modes_in(&dir.join("trees/runs")));
                set(&dir.join("trees"), 0o600);
                let listed = unlooked();
                rustix::fs::removexattr(&file, "system.posix_acl_access").unwrap();
                set(&file, 0o644);
                let unlooked = format!("{listed} {}", unlooked());
                set(&dir.join("trees"), 0o700);
                format!("{made}, {plain}, {laid:o}, {unasked}, {denied}, {shared:o} {notice:o}, {result:o} {under}, {unlooked}")
            };
            return fs::write(dir.join("found"), found).unwrap();
        }
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let dir = base.join(format!("factory-runtime-default-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let name = "a_listed_file_lends_its_mode_where_the_entry_s_directory_holds_a_default_acl";
        let child = child::run(module_path!(), name, "022", &dir);
        let found = fs::read_to_string(dir.join("found"));
        fs::remove_dir_all(&dir).unwrap();
        assert!(child::ran_once(&child), "{child:?}");
        let found = found.unwrap();
        if found.starts_with("skipped") {
            return eprintln!("acl: {found}");
        }
        let first = "640 750, 600 700, 640, 600 700, 640 750";
        // The look of root does not fail, and `runs` holds no default ACL: a plain file's bits stand.
        let root = rustix::process::geteuid().is_root();
        let unlooked = ["600 700 600 700", "600 700 644 755"][root as usize];
        assert_eq!(
            found,
            format!("{first}, 640 640, 640 600 600 700 600, {unlooked}")
        );
    }

    /// A notice takes the bits that both the request, as it lends them at the notice's making, and
    /// the file that it replaces hold, at umask 022 in a child, each row by hand. A request read at
    /// `/dev/stdin` lends no bits: over a former holder's instruction at 640 the new holder's
    /// instruction stands at 600 and the notice at 600. A request's file at 600 that is narrowed to
    /// 400 behind the instruction's laying, while the notice waits for its turn, leaves the
    /// instruction at 600 and the notice at 400. Rejects a notice made at the replaced file's bits
    /// alone, 640 and 600, and one made at the instruction's mode, 600 in the second row.
    #[test]
    fn a_notice_takes_the_bits_that_the_request_lends_at_its_making_and_its_file_both_hold() {
        use std::os::unix::fs::PermissionsExt;
        let name =
            "a_notice_takes_the_bits_that_the_request_lends_at_its_making_and_its_file_both_hold";
        let Some(dir) = child::body(module_path!(), name) else {
            return;
        };
        let set = |path: &Path, bits| {
            fs::set_permissions(path, fs::Permissions::from_mode(bits)).unwrap();
        };
        let laying = |request: &Request| {
            let laid = super::assigned(request, "lin", 2, &terms(Some("ada")));
            laid.map_err(|e| format!("{e:?}"))
        };
        let stand = |request: &Request| {
            let [lin, ada] = ["lin", "ada"].map(|name| request.instruction(name));
            let notice = fs::read_to_string(&ada).unwrap();
            assert_eq!(notice, moved_notice(request, "ada", 2, &terms(None)));
            [lin, ada].map(|path| {
                let bits = fs::metadata(path).unwrap().permissions().mode() & 0o7777;
                format!("{bits:o}")
            })
        };

        let [piped, narrowed] = ["piped", "narrowed"].map(|row| dir.join(row));
        fs::create_dir(&piped).unwrap();
        fs::create_dir(&narrowed).unwrap();
        // The child's standard input is the file `stdin`.
        request_in(&dir, piped.join("result.json").to_str().unwrap());
        fs::copy(dir.join("request.json"), dir.join("stdin")).unwrap();
        let request = Request::read(Path::new("/dev/stdin")).unwrap();
        let former = request.instruction("ada");
        fs::create_dir_all(former.parent().unwrap()).unwrap();
        fs::write(&former, assignment_instruction(&request, "ada", 1)).unwrap();
        set(&former, 0o640);
        assert_eq!(laying(&request), Ok(()));
        assert_eq!(stand(&request), ["600", "600"], "read at /dev/stdin");

        let request = request_in(&narrowed, "result.json");
        set(&narrowed.join("request.json"), 0o600);
        assigned(&request, "ada", 1).unwrap();
        let turn = fs::File::open(request.instruction("ada").parent().unwrap()).unwrap();
        turn.lock().unwrap();
        let laid = std::thread::scope(|scope| {
            let laying = scope.spawn(|| laying(&request));
            let lin = request.instruction("lin");
            // Bounded, so that the lock goes also where no instruction comes.
            for _ in 0..1000 {
                if lin.exists() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            set(&narrowed.join("request.json"), 0o400);
            turn.unlock().unwrap();
            laying.join().unwrap()
        });
        assert_eq!(laid, Ok(()));
        assert_eq!(stand(&request), ["600", "400"], "narrowed from 600 to 400");
    }

    /// Under umasks 0200, 0100 and 0400, each in a child, the reply, the laying and a stage each
    /// refuse the directory mode that the request at 600 gives, 500, 600 and 300, ahead of their
    /// first directory: the diagnostic names the directory, the mode, the owner bit it lacks and
    /// the thread's umask, each written by hand, and `x`, the first directory that is missing,
    /// does not stand (issue #124, decision 8). Beside it, where the directories stand, the
    /// laying and the reply create their files at the file mode, 400 and 600 by hand, with no
    /// refusal for the directory mode they leave unused; at 0400 that file mode, 200, lacks owner
    /// read and each is refused at its file's path. The reply's and the laying's steps as their
    /// activities run them, [`replied`] and [`assigned`], take the hold of the result's path
    /// first, and are refused at `x/y/holds`, the first directory that they would make. Rejects a
    /// refusal behind the first creation,
    /// which leaves `x` for the retry, as the bare `PermissionDenied` of a recursive creation
    /// does, a hold's among them; a check of the owner write bit alone, which passes 0100 and
    /// 0400; and a directory check that also runs where the directories stand.
    #[test]
    fn a_directory_mode_short_of_an_owner_bit_is_refused_ahead_of_the_first_directory() {
        use std::os::unix::fs::PermissionsExt;
        if let Some(root) = child::root() {
            let root = Path::new(&root);
            let [missing, standing] = ["missing", "standing"].map(|side| {
                let request = request_in(&root.join(side), "x/y/result.json");
                fs::set_permissions(
                    root.join(side).join("request.json"),
                    fs::Permissions::from_mode(0o600),
                )
                .unwrap();
                request
            });
            let result = UpdateResult::of("update-7", Some("ada".into()), Ok("/e.md".into()));
            let command = ["sh", "-c", "echo evidence >\"$1\""].map(String::from);
            let (text, limit) = ("# Stage\n", ACTIVITY_TIMEOUT);
            let stage = run_stage(&command, &missing, APPLY, None, text, limit, Ok);
            let step = |end: Result<(), ActivityError>| {
                end.map_err(|e| match e {
                    ActivityError::Application(failure) => failure.source_error().to_string(),
                    other => format!("{other:?}"),
                })
            };
            let mut found = vec![
                write_result(&missing, &result).map_err(|e| e.to_string()),
                lay_instruction(&missing, "ada", 1).map_err(|e| e.to_string()),
                step(stage.map(drop)),
                step(replied(&missing, &result)),
                step(assigned(&missing, "ada", 1)),
            ]
            .into_iter()
            .map(|end| end.err().unwrap_or_else(|| "no refusal".into()))
            .collect::<Vec<_>>();
            found.push(format!("x stands: {}", root.join("missing/x").exists()));
            let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o7777;
            let laid = lay_instruction(&standing, "ada", 1).map(|()| {
                let path = standing.instruction("ada");
                let own = fs::read(&path).unwrap()
                    == assignment_instruction(&standing, "ada", 1).as_bytes();
                format!("laid at {:o}, its own: {own}", mode(&path))
            });
            let replied = write_result(&standing, &result)
                .map(|()| format!("replied at {:o}", mode(standing.result())));
            found.extend([laid, replied].map(|end| end.unwrap_or_else(|e| e.to_string())));
            fs::write(root.join("found"), found.join("\n")).unwrap();
            // Its owner reads it: umask 0400 leaves a new file at 266.
            fs::set_permissions(root.join("found"), fs::Permissions::from_mode(0o600)).unwrap();
            return;
        }
        let name = "a_directory_mode_short_of_an_owner_bit_is_refused_ahead_of_the_first_directory";
        let rows = [
            ("0200", 0o500, 0o200),
            ("0100", 0o600, 0o100),
            ("0400", 0o300, 0o400),
        ];
        for (umask, dirs, lacks) in rows {
            let base = std::path::absolute(std::env::temp_dir()).unwrap();
            let root = base.join(format!(
                "factory-runtime-owner-bits-{}-{umask}",
                std::process::id()
            ));
            // The root is this case's own, made here; the request files stand ahead of the
            // child, which at umask 0400 could not read a file it made.
            fs::create_dir(&root).unwrap();
            for side in ["missing", "standing"] {
                fs::create_dir(root.join(side)).unwrap();
                fs::write(root.join(side).join("request.json"), "").unwrap();
            }
            fs::create_dir_all(root.join("standing/x/y/assignments/ada")).unwrap();
            let child = child::run(module_path!(), name, umask, &root);
            let found = fs::read_to_string(root.join("found"));
            fs::remove_dir_all(&root).unwrap();
            assert!(child::ran_once(&child), "{umask}: {child:?}");
            let refused = |place: &str, mode: u32, lacks: u32| {
                format!(
                    "{}: refused ahead of its creation: the mode {mode:04o} lacks the owner bits \
                     {lacks:04o} under the creating thread's umask {umask}",
                    root.join(place).display()
                )
            };
            let file = 0o600 & !u32::from_str_radix(umask, 8).unwrap();
            let standing = if file & 0o400 == 0 {
                [
                    refused("standing/x/y/assignments/ada/update-7.md", file, 0o400),
                    refused("standing/x/y/result.json", file, 0o400),
                ]
            } else {
                [
                    format!("laid at {file:o}, its own: true"),
                    format!("replied at {file:o}"),
                ]
            };
            let expected = [
                refused("missing/x/y", dirs, lacks),
                refused("missing/x/y/assignments/ada", dirs, lacks),
                format!(
                    "the run failed: {}",
                    refused("missing/x/y/runs/update-7/apply", dirs, lacks)
                ),
                refused("missing/x/y/holds", dirs, lacks),
                refused("missing/x/y/holds", dirs, lacks),
                "x stands: false".into(),
            ]
            .into_iter()
            .chain(standing)
            .collect::<Vec<_>>();
            assert_eq!(found.unwrap(), expected.join("\n"), "{umask}");
        }
    }

    /// Under umask 0400, in a child, with the result's directories standing and usable, a reply
    /// refuses the file mode 200 that the request at 600 gives ahead of its staging file: the
    /// diagnostic names the result's path, the mode, the owner read bit it lacks and the umask,
    /// written by hand, and no result and no staging entry stands; where an equal result that
    /// its owner reads stands already, the same reply settles it (issue #124, decision 8).
    /// Rejects a reply that publishes a result its owner cannot read, and a refusal of a file-only
    /// operation for its unused directory mode, 300, or of a settlement that creates nothing.
    #[test]
    fn a_file_mode_short_of_owner_read_is_refused_ahead_of_its_staging_file() {
        use std::os::unix::fs::PermissionsExt;
        let result = UpdateResult::of("update-7", Some("ada".into()), Ok("/e.md".into()));
        if let Some(dir) = child::root() {
            let dir = Path::new(&dir);
            let fresh = request_in(&dir.join("fresh"), "x/y/result.json");
            let equal = request_in(&dir.join("equal"), "x/y/result.json");
            let ends = [&fresh, &equal].map(|request| {
                let end = write_result(request, &result)
                    .map_or_else(|e| e.to_string(), |()| "written".into());
                let beside = request.result().parent().unwrap();
                let left = fs::read_dir(beside).unwrap().count();
                format!("{end}; entries: {left}")
            });
            fs::write(dir.join("found"), ends.join("\n")).unwrap();
            // Its owner reads it: umask 0400 leaves a new file at 266.
            fs::set_permissions(dir.join("found"), fs::Permissions::from_mode(0o600)).unwrap();
            return;
        }
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let dir = base.join(format!("factory-runtime-owner-read-{}", std::process::id()));
        // The root is this case's own, made here, and no tree that stood at its name.
        fs::create_dir(&dir).unwrap();
        for side in ["fresh", "equal"] {
            fs::create_dir_all(dir.join(side).join("x/y")).unwrap();
            let file = dir.join(side).join("request.json");
            fs::write(&file, "").unwrap();
            fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        }
        result.write(&dir.join("equal/x/y/result.json")).unwrap();
        let name = "a_file_mode_short_of_owner_read_is_refused_ahead_of_its_staging_file";
        let child = child::run(module_path!(), name, "0400", &dir);
        let found = fs::read_to_string(dir.join("found"));
        let path = dir.join("fresh/x/y/result.json");
        fs::remove_dir_all(&dir).unwrap();
        assert!(child::ran_once(&child), "{child:?}");
        let refused = format!(
            "{}: refused ahead of its creation: the mode 0200 lacks the owner bits 0400 \
             under the creating thread's umask 0400",
            path.display()
        );
        let expected = [
            format!("{refused}; entries: 0"),
            "written; entries: 1".into(),
        ];
        assert_eq!(found.unwrap(), expected.join("\n"));
    }

    /// The layings of one name take turns: while another holds the lock of the instruction's
    /// directory a laying waits and lays nothing, and it lays once that lock is released. Rejects
    /// a laying with no turn, whose late lower version can rename its file over a higher one
    /// that came to stand between its read and its publication.
    #[test]
    fn lay_waits_its_turn_under_the_lock_of_its_directory() {
        let fixture = order::Fixture::new("turn");
        let dir = &fixture.0;
        let path = dir.join("update-7.md");
        let turn = fs::File::open(dir).unwrap();
        turn.lock().unwrap();
        let laying = std::thread::spawn({
            let path = path.clone();
            move || lay(&path, "# Assignment\n")
        });
        std::thread::sleep(std::time::Duration::from_millis(200));
        let early = path.exists();
        turn.unlock().unwrap();
        let laid = laying.join().unwrap();
        let stands = fs::read_to_string(&path);
        assert!(!early, "the laying did not wait for its turn");
        laid.unwrap();
        assert_eq!(stands.unwrap(), "# Assignment\n");
    }

    /// A second handle of the open file that this process holds open at the directory `dir`, a
    /// turn's, as a child that another thread starts holds one until it runs its own program.
    fn second_handle(dir: &Path) -> std::os::fd::OwnedFd {
        use std::os::fd::BorrowedFd;
        let handles = fs::read_dir("/proc/self/fd").unwrap().flatten();
        let turn = handles
            .filter(|fd| fs::read_link(fd.path()).is_ok_and(|to| to == dir))
            .map(|fd| fd.file_name().to_str().unwrap().parse().unwrap())
            .next()
            .expect("the turn's handle");
        // SAFETY: the turn that a caller asks for ends on this thread, behind this call.
        let turn = unsafe { BorrowedFd::borrow_raw(turn) };
        turn.try_clone_to_owned().unwrap()
    }

    /// A laying ends its turn while a second handle of the turn's open file lives, as a child
    /// that another thread starts holds one until it runs its own program: behind a laying that
    /// links, one that replaces a lower version and one that is refused, the next taker's lock
    /// succeeds at once, and it is refused while a laying syncs its staged file. Rejects a turn
    /// that ends by its descriptor's close alone, whose lock stands for as long as the second
    /// handle lives, and one that ends ahead of the publication.
    #[test]
    fn a_laying_ends_its_turn_where_a_second_handle_of_it_lives() {
        let fixture = order::Fixture::new("second-handle");
        let dir = &fixture.0;
        let path = dir.join("update-7.md");
        let text = |n| format!("# Assignment\n\n- authority: {n}\n");
        let own = |bytes: &[u8]| {
            let version = [1, 2].into_iter().find(|n| bytes == text(*n).as_bytes());
            version.map(Own::Instruction)
        };
        let ends = [1, 2, 1].map(|version| {
            let second = std::cell::OnceCell::new();
            let held = std::rc::Rc::new(std::cell::OnceCell::new());
            let (at_sync, probed) = (held.clone(), dir.clone());
            recorder::at_next_call(move || {
                let refused = fs::File::open(probed).unwrap().try_lock().is_err();
                at_sync.set(refused).unwrap();
            });
            // The mode is asked for under the turn, so the laying's own handle is open here.
            let mode = || {
                second.set(second_handle(dir)).unwrap();
                0o600
            };
            let laid = super::lay(&path, &text(version), version, &own, &mode).is_ok();
            let probe = fs::File::open(dir).unwrap();
            let next = probe.try_lock().map_err(|e| e.to_string());
            probe.unlock().unwrap();
            assert!(second.get().is_some(), "no second handle was made");
            (laid, held.get().copied(), next)
        });
        let written = (true, Some(true), Ok(()));
        assert_eq!(ends, [written.clone(), written, (false, None, Ok(()))]);
    }

    /// A notice takes its turn among the layings of the former holder's name: while another holds
    /// the lock of that holder's directory, the instruction of version 1 stays at its path, and
    /// once the lock is released the notice of version 2 takes its place. Rejects a notice with no
    /// turn, which can rename its file over a higher version's instruction that came to stand
    /// between its read and its rename.
    #[test]
    fn a_notice_waits_its_turn_under_the_lock_of_the_former_holders_directory() {
        let dir = hold_dir("notice-turn");
        let request = request_in(&dir, "result.json");
        assigned(&request, "ada", 1).unwrap();
        let path = request.instruction("ada");
        let stands = || fs::read_to_string(&path).unwrap();
        let first = stands();
        let turn = fs::File::open(path.parent().unwrap()).unwrap();
        turn.lock().unwrap();
        let (early, given) = std::thread::scope(|scope| {
            let giving = scope.spawn(|| give_notice(&request, "ada", 2, &terms(None)));
            std::thread::sleep(std::time::Duration::from_millis(200));
            let early = stands();
            turn.unlock().unwrap();
            (early, giving.join().unwrap())
        });
        let notice = stands();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(early, first, "the notice did not wait for its turn");
        given.unwrap();
        assert!(notice.contains("\n- moved to version: 2\n"), "{notice}");
    }

    /// A notice ends its turn while a second handle of the turn's open file lives, as a laying
    /// does: behind the notice the next taker's lock succeeds at once, and it is refused while the
    /// notice syncs its staged file. Rejects a turn that ends by its descriptor's close alone, and
    /// one that ends ahead of the replacement.
    #[test]
    fn a_notice_ends_its_turn_where_a_second_handle_of_it_lives() {
        let dir = hold_dir("notice-second-handle");
        let request = request_in(&dir, "result.json");
        assigned(&request, "ada", 1).unwrap();
        let owner = request.instruction("ada").parent().unwrap().to_path_buf();
        let held = std::rc::Rc::new(std::cell::OnceCell::new());
        let (at_sync, probed) = (held.clone(), owner.clone());
        recorder::at_next_call(move || {
            let refused = fs::File::open(&probed).unwrap().try_lock().is_err();
            at_sync.set((refused, second_handle(&probed))).unwrap();
        });
        give_notice(&request, "ada", 2, &terms(None)).unwrap();
        let next = fs::File::open(&owner).unwrap().try_lock();
        let next = next.map_err(|e| e.to_string());
        fs::remove_dir_all(&dir).unwrap();
        let (refused, _second) = held.get().expect("the notice synced no staged file");
        assert_eq!((*refused, next), (true, Ok(())));
    }

    /// A regular file standing at the name that cannot be read is reported by the read's error,
    /// not as standing. A directory at the name is no regular file and stands, as the writer's
    /// publication has it.
    #[test]
    fn lay_reports_a_failed_read_of_a_standing_name() {
        use std::os::unix::fs::PermissionsExt;
        let fixture = order::Fixture::new("read");
        let dir = &fixture.0;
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

    use super::order::{above, completed};

    /// A directory of its own for a case of the hold, under the system's temporary directory, with
    /// each link on the way resolved, as a walk of syncs names its directories.
    fn hold_dir(name: &str) -> PathBuf {
        let base = std::env::temp_dir().canonicalize().unwrap();
        let dir = base.join(format!("factory-runtime-{name}-{}", std::process::id()));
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

    /// The reply writes nothing at the `target`, so no failed lookup on the target's path holds a
    /// result back. While `locked` gives no search right, the reply over the target `locked/board`
    /// writes its result, and `admit`, by which an install, an application and a read take their
    /// request, ends over the same file with the lookup's error, which names the target. A result in
    /// `locked/out` holds its reply, which is tried again and writes nothing, also where the target
    /// is that directory itself, so that both lookups fail at one path. A target in `runs` is refused
    /// to the reply for good. Rejects a reply that a directory it never writes in holds back with no
    /// bound (issue #286), an exception told by the path that the error names or made for every
    /// failed lookup, and a reply that checks no path. The part under the closed directory passes
    /// over itself for a user that searches every directory, as root.
    #[test]
    fn a_failed_lookup_on_the_target_holds_every_action_and_no_reply() {
        use std::io::ErrorKind::PermissionDenied;
        use std::os::unix::fs::PermissionsExt;
        let dir = hold_dir("reply-unseen");
        let locked = dir.join("locked");
        fs::create_dir(&locked).unwrap();
        let mode = |bits| fs::set_permissions(&locked, fs::Permissions::from_mode(bits)).unwrap();
        let of = |target: &str, result: &str| {
            let carried = serde_json::to_value(request_in(&dir, result).file()).unwrap();
            let text = carried["text"].as_str().unwrap();
            let target = format!(r#""target": "{target}""#);
            let text = text.replacen(r#""target": "board""#, &target, 1);
            fs::write(dir.join("request.json"), text).unwrap();
            Request::read(&dir.join("request.json")).unwrap()
        };
        let reply = |request: &Request| {
            let ended = replying(Reply {
                file: request.file().clone(),
                answered_by: Some("ada".into()),
                ended: Ok("/evidence.md".into()),
            });
            ended.map_err(handed)
        };
        let unseen = of("locked/board", "result.json");
        let both = of("locked/out", "locked/out/result.json");
        let inside = of("runs/x", "other.json");
        mode(0o600);
        let shut = fs::metadata(locked.join("board")).is_err_and(|e| e.kind() == PermissionDenied);
        let acted = admit(unseen.file().clone()).map(drop);
        let replies = [&unseen, &both].map(reply);
        mode(0o700);
        let refused = reply(&inside);
        let written = UpdateResult::read(unseen.result()).map_err(|e| e.to_string());
        let held_back = !both.result().exists();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(written, Ok(completed()), "{replies:?}");
        assert_eq!(refused, Err(false), "a target in runs");
        if !shut {
            return eprintln!("this user searches every directory: that part passed over");
        }
        assert_eq!(replies, [Ok(()), Err(true)]);
        assert!(held_back, "a result was written in the closed directory");
        assert!(
            matches!(&acted, Err(FormatError::Io { path, source })
                if *path == locked.join("board") && source.kind() == PermissionDenied),
            "{acted:?}"
        );
    }

    /// A reply whose release cannot read its own hold: the process may open no file, its soft
    /// `RLIMIT_NOFILE` at 0, from the sync of the result's directory behind the result's link on,
    /// so the read of the hold fails with `EMFILE`. Such a reply is tried again, with its hold
    /// standing, and the try behind it, with the limit given back, ends `Ok` with the hold gone.
    /// The limit is the process's, so the reply runs in a child. Rejects a release that takes a
    /// failed read of the hold for another's entry and ends `Ok`, behind which `request` starts no
    /// update at that path until an operator removes the file (an outside reader's case).
    #[test]
    fn a_reply_that_cannot_read_its_hold_at_the_release_is_tried_again_and_frees_it() {
        use rustix::process::{getrlimit, setrlimit, Resource, Rlimit};
        if let Some(dir) = child::root() {
            let dir = Path::new(&dir);
            let request = request_in(dir, "result.json");
            hold::take(&request).unwrap();
            let held = getrlimit(Resource::Nofile);
            recorder::start(None, None);
            // Behind the walk of the equal take, its two syncs of the hold and the one of the
            // staged result.
            let at = 4 + above().len();
            recorder::on(at, move || {
                let (current, maximum) = (Some(0), held.maximum);
                setrlimit(Resource::Nofile, Rlimit { current, maximum }).unwrap();
            });
            let ended = replied(&request, &completed());
            setrlimit(Resource::Nofile, held).unwrap();
            assert_eq!(recorder::take()[at].path, request.beside());
            let first = match ended {
                Ok(()) => "ended".to_owned(),
                Err(error) => format!("failed, tried again: {}", handed(error)),
            };
            let (written, standing) = (request.result().is_file(), Hold::read(&request.hold()));
            let again = replied(&request, &completed()).map_err(|e| format!("{e:?}"));
            let freed = Hold::read(&request.hold());
            let found = format!(
                "{first}; result: {written}; hold: {standing:?}\n{again:?}; hold: {freed:?}"
            );
            fs::write(dir.join("found"), found).unwrap();
            return;
        }
        let dir = hold_dir("reply-unread");
        let name = "a_reply_that_cannot_read_its_hold_at_the_release_is_tried_again_and_frees_it";
        let child = child::run(module_path!(), name, "022", &dir);
        let found = fs::read_to_string(dir.join("found"));
        fs::remove_dir_all(&dir).unwrap();
        assert!(child::ran_once(&child), "{child:?}");
        assert_eq!(
            found.unwrap(),
            "failed, tried again: true; result: true; hold: Of(\"update-7\")\nOk(()); hold: Free"
        );
    }

    /// A take that reads another request's id ends as held by that id ahead of any sync: the
    /// recorder fails the first sync, the laying's, the application's and the reply's takes each
    /// end at once with the holder named, and no sync was called. Rejects a take that makes and
    /// syncs its directories first, under which a directory's fault wins over the conflict that
    /// the take has read, and the activity is tried again (issue 147, C1).
    #[test]
    fn a_take_that_reads_another_requests_id_ends_as_held_ahead_of_any_sync() {
        let dir = hold_dir("held-first");
        let request = request_in(&dir, "result.json");
        fs::create_dir(dir.join("holds")).unwrap();
        fs::write(request.hold(), "update-9\n").unwrap();
        let takes: [&dyn Fn() -> Result<(), ActivityError>; 3] = [
            &|| assigned(&request, "ada", 1),
            &|| take_path(&request),
            &|| replied(&request, &completed()),
        ];
        let ends = takes.map(|take| {
            recorder::start(Some(0), None);
            let end = take().expect_err("another's hold");
            let syncs = recorder::take().len();
            let named = format!("{end:?}").contains("request update-9 holds the result's path");
            (named, handed(end), syncs)
        });
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(ends, [(true, false, 0); 3]);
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

    /// A laying's and an application's cleanup behind the request's own result, as where its update
    /// ended, over a lock of `holds` that another thread holds for 100 milliseconds: each ends at
    /// once at the entry, with its hold removed. A release that removed the hold and whose sync
    /// then failed is not made again there: that error ends the laying's attempt. Rejects a cleanup
    /// with one try, which leaves a hold that nothing frees, and one that makes any failed release
    /// again, whose second look finds the path free and passes the failed sync for done.
    #[test]
    fn a_cleanup_tries_its_release_again_where_the_lock_was_held_and_for_no_other_error() {
        let dir = hold_dir("cleanup");
        let request = request_in(&dir, "result.json");
        completed().write(request.result()).unwrap();
        fs::create_dir(dir.join("holds")).unwrap();
        let late: [&dyn Fn() -> Result<(), ActivityError>; 2] =
            [&|| take_path(&request), &|| taken(&request, None).map(drop)];
        let ends = late.map(|act| {
            let turn = fs::File::open(dir.join("holds")).unwrap();
            turn.lock().unwrap();
            let freeing = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(100));
                turn.unlock().unwrap();
            });
            let end = act().map_err(handed);
            freeing.join().unwrap();
            (end, Hold::read(&request.hold()))
        });
        let _ = fs::remove_file(request.hold());
        recorder::start(None, None);
        take_path(&request).expect_err("a result stands");
        let last = recorder::take().len() - 1;
        recorder::start(Some(last), None);
        let unsynced = take_path(&request).map_err(handed);
        let synced = recorder::take().len() - 1;
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(ends, [(Err(false), Hold::Free), (Err(false), Hold::Free)]);
        assert_eq!((unsynced, synced), (Err(true), last), "a failed sync");
    }

    /// The steps of an application's attempt, as [`Activities::apply`] runs them: the take and
    /// the look at the result's path, then the applier, inside `bound`.
    fn application_in(
        command: &[String],
        request: &Request,
        bound: Option<Bound<'_>>,
    ) -> Result<PathBuf, ActivityError> {
        let left = taken(request, bound)?;
        run_applier(command, request, APPLY, bound, "", left)
    }

    /// [`application_in`] with no bound of the engine's, under which no take is made again.
    fn application(command: &[String], request: &Request) -> Result<PathBuf, ActivityError> {
        application_in(command, request, None)
    }

    /// An application whose take fails at a sync rides that failure out inside its one attempt,
    /// under an allowance that stands 10 seconds on: the applier starts once, in the attempt's
    /// first directory, and behind the failed sync the take writes its line again, in a staged
    /// file whose content it syncs, both where its own link stood unsynced and where the laying's
    /// equal hold stood. Rejects an application that ends its attempt at the failed take (issue
    /// 147's landing, an outside reader's case), and one that takes the line that stands for made
    /// by a later sync that returns 0, which says nothing of what the failed one lost.
    #[test]
    fn an_application_rides_out_a_failed_sync_of_its_take_and_writes_its_line_again() {
        for standing in [false, true] {
            let dir = hold_dir(&format!("take-ridden-{standing}"));
            let request = request_in(&dir, "result.json");
            let holds = dir.join("holds");
            // The take's last sync, of `holds`: behind the walk's and that of the standing file
            // or of the staged line.
            let at = 2 + above().len();
            if standing {
                hold::take(&request).unwrap();
            }
            let command = noted(&dir, 0);
            recorder::start(Some(at), None);
            let applied = application_in(&command, &request, held(10_000));
            let mut calls = recorder::take();
            let again = calls.split_off(at + 1);
            assert_eq!(calls[at].path, holds);
            let staged = |call: &recorder::Call| {
                let name = call.path.file_name().unwrap_or_default().to_string_lossy();
                call.path.parent() == Some(&holds) && name.starts_with(".result-staging-")
            };
            let written = again.iter().filter(|call| staged(call)).count();
            let (stands, started) = (Hold::read(&request.hold()), starts(&dir));
            fs::remove_dir_all(&dir).unwrap();
            let evidence = applied.expect("the application behind its ridden take");
            assert!(
                evidence.ends_with("apply/attempt-1/evidence.md"),
                "{evidence:?}"
            );
            assert_eq!((started, written), (1, 1), "the starts and the lines again");
            assert_eq!(stands, Hold::Of("update-7".into()));
        }
    }

    /// What a take cannot cure by a further try ends the application at once, with no applier
    /// started, though its allowance stands 10 seconds on: another request's hold, and an entry
    /// at the result's path. Rejects a riding-out of every failed take, which holds such an end
    /// back until the allowance passes.
    #[test]
    fn an_application_ends_at_once_at_what_no_further_take_changes() {
        let dir = hold_dir("take-ended");
        let request = request_in(&dir, "result.json");
        let command = noted(&dir, 0);
        fs::create_dir(dir.join("holds")).unwrap();
        let begun = Instant::now();
        let ends = [request.hold(), request.result().to_path_buf()].map(|path| {
            fs::write(&path, "update-9\n").unwrap();
            let end = application_in(&command, &request, held(10_000));
            fs::remove_file(&path).unwrap();
            end.map_err(handed)
        });
        let quick = begun.elapsed() < MAKING_AGAIN;
        let started = starts(&dir);
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(ends, [Err(false), Err(false)]);
        assert_eq!((quick, started), (true, 0));
    }

    /// Five ends of an application's take behind a fault at its sync of index `at`, each with what
    /// the case does at that sync. An entry seen at the result's path ends the application though
    /// its sync failed and the entry went meanwhile; an attempt that the engine lets
    /// go inside its take starts nothing behind it; an entry that came to stand at the result's
    /// path and a link that came to stand at `holds`, each at the take's last sync, end the
    /// further try with nothing written behind it, the first with the request's equal hold left
    /// for the reply, since that try linked none; and where the take made `x/y`, a further try
    /// behind the failed sync of `x` syncs `x` again ahead of its link and the applier. Rejects one
    /// that forgets what its earlier try saw or made, one that asks the engine at waits alone,
    /// one that looks at the result's path behind its take alone, and one that frees an equal hold
    /// beside another's entry.
    #[test]
    fn a_further_take_keeps_what_the_first_one_saw_and_made() {
        let above = above().len();
        let cases = [
            ("occupied", "result.json", Some(3 + above), 0),
            ("let-go", "result.json", None, 0),
            ("replied", "result.json", Some(2 + above), 0),
            ("linked", "result.json", Some(2 + above), 0),
            ("above", "x/y/result.json", Some(1), 1),
        ];
        for (case, result, at, due) in cases {
            let dir = hold_dir(&format!("take-{case}"));
            let request = request_in(&dir, result);
            let command = noted(&dir, 0);
            if case != "above" {
                hold::take(&request).unwrap();
            }
            if case == "occupied" {
                fs::write(request.result(), "another entry\n").unwrap();
            }
            let gone = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let (root, letting) = (dir.clone(), gone.clone());
            recorder::start(at, None);
            recorder::on(at.unwrap_or(0), move || match case {
                "occupied" => fs::remove_file(root.join("result.json")).unwrap(),
                "let-go" => letting.store(true, std::sync::atomic::Ordering::SeqCst),
                "replied" => fs::write(root.join("result.json"), "a result\n").unwrap(),
                "linked" => {
                    fs::rename(root.join("holds"), root.join("elsewhere")).unwrap();
                    std::os::unix::fs::symlink("elsewhere", root.join("holds")).unwrap();
                }
                _ => {}
            });
            let let_go = || gone.load(std::sync::atomic::Ordering::SeqCst);
            let until = Instant::now() + Duration::from_secs(10);
            let bound = Some(Bound {
                until,
                gone: &let_go,
            });
            let ended = application_in(&command, &request, bound);
            let calls = recorder::take();
            let (started, hold) = (starts(&dir), Hold::read(&request.hold()));
            fs::remove_dir_all(&dir).unwrap();
            assert_eq!(started, due, "{case}: {ended:?}");
            let own = Hold::Of("update-7".into());
            assert!(case != "replied" || hold == own, "the equal hold: {hold:?}");
            let staged = |c: &recorder::Call| c.path.starts_with(dir.join("holds")) && c.held;
            let further = || calls.iter().skip(at.map_or(0, |at| at + 1));
            let written = further().filter(|c| staged(c)).count();
            let ends = matches!(case, "linked" | "replied");
            assert!(!ends || written == 0, "{case}: a line behind the entry");
            // The further try syncs `x/y`, `x` and the directory that stood ahead of its link.
            let at = |name: &str| further().position(|c| c.path == dir.join(name));
            let line = further().position(|c| c.held);
            let walk = ["x/y", "x", ""].map(at);
            let ahead = walk.iter().all(|at| at.is_some() && *at < line);
            assert!(case != "above" || ahead, "{walk:?} ahead of {line:?}");
        }
    }

    /// What a try behind a refused look at `holds` does, where that look met a plain file at the
    /// name of the result's directory, which goes where the riding-out first asks the engine. With
    /// the request's own hold standing and no result, the application starts once and the hold is
    /// the file it was, since the refused try took nothing. With `holds` a link, the request's own
    /// result at the path and its hold behind the link, the application ends at once with that
    /// link named and the hold behind it stays. With another entry at the path and no `holds`, it
    /// ends at once and makes none. Rejects a line written again behind a look alone, a release
    /// through a link, and a try behind a refused look that takes the hold with no look at the
    /// result's path.
    #[test]
    fn a_take_behind_a_refused_look_at_holds_renews_nothing_and_acts_through_no_link() {
        use std::os::unix::fs::MetadataExt;
        let rows = [
            ("held", None, 1),
            ("linked", Some("x/holds is a link"), 0),
            ("replied", Some("an entry stands at the result's path"), 0),
        ];
        for (row, refused, due) in rows {
            let dir = hold_dir(&format!("refused-look-{row}"));
            let request = request_in(&dir, "x/result.json");
            let (closed, ready) = (dir.join("x"), dir.join("ready"));
            fs::create_dir(&ready).unwrap();
            let kept = match row {
                "held" => ready.join("holds"),
                _ => dir.join("elsewhere"),
            };
            fs::create_dir(&kept).unwrap();
            fs::write(kept.join("result.json"), "update-7\n").unwrap();
            match row {
                "linked" => {
                    std::os::unix::fs::symlink(&kept, ready.join("holds")).unwrap();
                    completed().write(&ready.join("result.json")).unwrap();
                }
                "replied" => fs::write(ready.join("result.json"), "another entry\n").unwrap(),
                _ => {}
            }
            let held = fs::metadata(kept.join("result.json")).unwrap().ino();
            fs::write(&closed, "").unwrap();
            let word = || {
                if closed.is_file() {
                    fs::remove_file(&closed).unwrap();
                    fs::rename(&ready, &closed).unwrap();
                }
                false
            };
            let until = Instant::now() + Duration::from_secs(10);
            let bound = Some(Bound { until, gone: &word });
            let ended = application_in(&noted(&dir, 0), &request, bound);
            let kept = match row {
                "held" => closed.join("holds"),
                _ => kept,
            };
            let stays = fs::metadata(kept.join("result.json")).map(|entry| entry.ino());
            let (started, made) = (starts(&dir), closed.join("holds").exists());
            fs::remove_dir_all(&dir).unwrap();
            let told = format!("{ended:?}");
            assert_eq!(started, due, "{row}: {told}");
            assert_eq!(
                stays.ok(),
                Some(held),
                "{row}: the hold went or was written"
            );
            assert_eq!(made, row != "replied", "{row}: `holds` beside the result");
            match refused {
                None => assert!(ended.is_ok(), "{told}"),
                Some(refused) => {
                    assert!(told.contains(refused), "{told}");
                    assert!(!handed(ended.unwrap_err()), "{row}: tried again");
                }
            }
        }
    }

    /// A take ridden out for a second leaves the command that second less of its attempt's 60:
    /// the first sync fails once, and the take is made again 1 second later. Rejects a take that
    /// leaves the whole limit, by which the applier runs on past its attempt's bound.
    #[test]
    fn a_ridden_take_leaves_the_command_what_it_left_of_the_limit() {
        let dir = hold_dir("take-limit");
        let request = request_in(&dir, "result.json");
        recorder::start(Some(0), None);
        let left = taken(&request, held(10_000));
        recorder::take();
        fs::remove_dir_all(&dir).unwrap();
        let left = left.expect("the take made again");
        assert!(left <= ACTIVITY_TIMEOUT - MAKING_AGAIN, "{left:?}");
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
