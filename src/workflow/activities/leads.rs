//! The activities of the allocation: a duty's move, sent as the command `transfer` sends one, and
//! the laying of a lead's instruction.

use std::fs;
use std::future::Future;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures::future::BoxFuture;
use serde::{Deserialize, Serialize};
use temporalio_macros::activities;
use temporalio_sdk::activities::{ActivityContext, ActivityError};
use temporalio_sdk::ApplicationFailure;

use super::super::TRANSFER_TIMEOUT;
use super::{classified, heartbeating, tokio};
use crate::allocation::record::Ended;
use crate::allocation::Move;
use crate::lines;
use crate::update::{deepest_standing, publish_once, standing, sync, Durable, FormatError};

/// Sends the transfer of a move and reads its end.
type Transfer = dyn Fn(Move) -> BoxFuture<'static, Ended> + Send + Sync;

/// The activities of the allocation, with the worker's one way to send a transfer.
pub struct LeadActivities {
    transfer: Box<Transfer>,
}

/// The input of [`LeadActivities::lay`]: the instruction's file and its whole text, so a try by a
/// worker of another build lays the text that the first try had.
#[derive(Serialize, Deserialize)]
pub struct LeadInstruction {
    pub(in crate::workflow) file: PathBuf,
    pub(in crate::workflow) text: String,
}

impl LeadActivities {
    /// The binary hands in what its command `transfer` runs behind the connection, so that the
    /// command and a move read one call's end by one match.
    pub fn new(
        transfer: impl Fn(Move) -> BoxFuture<'static, Ended> + Send + Sync + 'static,
    ) -> Self {
        let transfer = Box::new(transfer);
        LeadActivities { transfer }
    }
}

#[activities]
impl LeadActivities {
    /// Sends the move's transfer and returns what [`reported`] gives for it, where the engine's end
    /// of the attempt is the cancellation that the SDK hands the activity.
    #[activity]
    pub async fn transfer(
        self: Arc<Self>,
        ctx: ActivityContext,
        change: Move,
    ) -> Result<Ended, ActivityError> {
        reported((self.transfer)(change), ctx.cancelled()).await
    }

    /// Lays a lead's instruction by [`laid`]. A system error is tried again, and an entry with
    /// other bytes at the instruction's name ends the laying, as [`classified`] has it, and so does
    /// the `retire.md` of an ask's lead; the worker says why an attempt failed.
    #[activity]
    pub fn lay(ctx: ActivityContext, input: LeadInstruction) -> Result<(), ActivityError> {
        heartbeating(&ctx, || laid(&input.file, &input.text)).map_err(|error| {
            let attempt = ctx.info().attempt;
            let retired = match &error {
                FormatError::Stands { path } if *path != input.file => "its lead is retired: ",
                _ => "",
            };
            lines::say(&format!(
                "a lead's instruction was not laid at attempt {attempt}: {retired}{error}"
            ));
            classified(error)
        })
    }
}

/// What an attempt reports of the transfer `sent`: its end, taken or refused. A move with no
/// outcome, also one whose sends and reads outlast the attempt's time, which are then dropped,
/// reports nothing: it waits for `let_go`, by which the SDK lets the attempt go some seconds behind
/// the engine's end of it at its timeout, so the allocation sends the move again no sooner than
/// that timeout.
async fn reported(
    sent: impl Future<Output = Ended>,
    let_go: impl Future<Output = ()>,
) -> Result<Ended, ActivityError> {
    let sent = ::tokio::time::timeout(TRANSFER_TIMEOUT, sent).await;
    match sent.unwrap_or(Ended::Unknown) {
        Ended::Unknown => {
            let_go.await;
            let none = ApplicationFailure::new("the move has no outcome");
            Err(ActivityError::application(none))
        }
        ended => Ok(ended),
    }
}

/// Lays `text` at `file`, `leads/<k>/<name>` under the limits' `instructions`, once: a file that
/// stands with these bytes counts as laid. It makes each directory that does not stand, from the
/// top, and syncs the one above it behind each, so a try that ended left at most the name of the
/// deepest one that stands unsynced; it syncs the directory above that one first. The entries
/// take the modes that the worker's umask leaves.
///
/// A directory above the deepest one that the worker may not open is one it cannot sync, and is
/// passed over there, since a factory can lay `instructions` in such a one itself. The laying makes
/// none in such a one: it syncs the one above ahead of each making as well, and a refusal ends the
/// try. It takes none away, since another laying can have read it as standing, and where that one
/// went it makes no level above the one at hand again.
///
/// The layings of one lead, also those of two runs, take turns under a lock of `leads/<k>`, and an
/// ask that finds `retire.md` there in its turn is refused, so none comes behind its retirement.
fn laid(file: &Path, text: &str) -> Result<(), FormatError> {
    let own = file.parent().unwrap_or(Path::new("/"));
    let stood = deepest_standing(own);
    let synced = |dir: &Path| {
        let above = dir.parent().unwrap_or(dir);
        sync(Durable::Directories {
            from: above,
            upto: above,
        })
    };
    match synced(&stood) {
        Err(FormatError::Io { source, .. }) if source.kind() == ErrorKind::PermissionDenied => {}
        ended => ended?,
    }
    let missing: Vec<&Path> = own.ancestors().take_while(|dir| *dir != stood).collect();
    for dir in missing.into_iter().rev() {
        synced(dir)?;
        let made = fs::create_dir(dir);
        made.or_else(|e| dir.is_dir().then_some(()).ok_or(FormatError::io(dir, e)))?;
        synced(dir)?;
    }
    let turn = fs::File::open(own).and_then(|dir| dir.lock().map(|()| dir));
    let _turn = turn.map_err(|e| FormatError::io(own, e))?;
    let retire = own.join("retire.md");
    if file != retire {
        standing(&retire, &|_| false)?;
    }
    publish_once(file, text, 0o666, &|bytes| bytes == text.as_bytes()).map(drop)
}

#[cfg(test)]
mod tests {
    use super::super::order::Fixture;
    use super::*;
    use crate::update::recorder;
    use futures::future::{pending, ready};
    use futures::FutureExt;

    /// What an attempt reports, by hand from the issue of the moves (#111): a transfer that was
    /// taken or refused at once; one of unknown end nothing while the engine holds the attempt,
    /// and a failure once it lets the attempt go. Rejects an attempt that ends with its call where
    /// that brought no outcome: the record then names the move again at once, and it is sent again
    /// ahead of its attempt's 15 seconds, as often as its call fails.
    #[test]
    fn an_attempt_with_no_outcome_reports_nothing_until_the_engine_ends_it() {
        let runtime = ::tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .expect("a runtime");
        let _timers = runtime.enter();
        for ended in [Ended::Taken, Ended::Refused] {
            let told = reported(ready(ended), pending()).now_or_never();
            assert!(matches!(told, Some(Ok(told)) if told == ended), "{ended:?}");
        }
        let held = reported(ready(Ended::Unknown), pending()).now_or_never();
        assert!(
            held.is_none(),
            "an attempt of unknown end reported ahead of its end"
        );
        let let_go = reported(ready(Ended::Unknown), ready(())).now_or_never();
        assert!(matches!(let_go, Some(Err(_))), "the attempt did not fail");
    }

    /// The laying makes `instructions`, `leads` and `leads/<k>`, syncs the directory of each name
    /// that it made ahead of the file's name, and lays the text; the same text again counts as
    /// laid, as behind a turn, and another text is refused with the file as it stood. Rejects a
    /// laying that fails over its own file, one that replaces a file, and one whose directories a
    /// loss of power can take.
    #[test]
    fn an_instruction_is_laid_once_under_directories_that_the_laying_makes() {
        let top = &Fixture::new("leads").0;
        let file = top.join("for-leads/leads/1/ask.md");
        let read = || fs::read_to_string(&file).unwrap();
        recorder::start(None, Some(&file));
        laid(&file, "ask\n").unwrap();
        let ahead = recorder::take().into_iter().filter(|call| !call.stands);
        let synced: Vec<PathBuf> = ahead.map(|call| call.path).collect();
        let first = (read(), laid(&file, "ask\n").is_ok());
        let other = laid(&file, "another\n");
        let stood = read();
        assert_eq!(first, ("ask\n".to_owned(), true));
        assert!(
            matches!(other, Err(FormatError::Stands { .. })),
            "{other:?}"
        );
        assert_eq!(stood, "ask\n");
        for made in ["for-leads/leads", "for-leads", ""] {
            assert!(synced.contains(&top.join(made)), "{made}: {synced:?}");
        }
    }

    /// The two layings of one lead in each order, as two runs of the allocation can bring them: an
    /// ask ahead of its retirement is laid and so is the retirement, and an ask behind it is refused
    /// by the standing `retire.md` and lays no file. Two layings meet at the lock of the lead's
    /// directory: each waits while another holds it, and an ask whose lead's `retire.md` came to
    /// stand meanwhile lays nothing. Rejects an ask laid behind a retirement, a laying with no turn,
    /// and a look for `retire.md` ahead of the turn.
    #[test]
    fn an_ask_is_not_laid_behind_its_leads_retirement() {
        let top = &Fixture::new("lead-order").0;
        let of = |lead: u8, name: &str| top.join(format!("leads/{lead}/{name}"));
        for (lead, names) in [(1, ["ask.md", "retire.md"]), (2, ["retire.md", "ask.md"])] {
            let ends = names.map(|name| laid(&of(lead, name), "text\n").is_ok());
            assert_eq!(ends, [true, lead == 1], "{names:?}");
        }
        for (lead, name) in [(3, "ask.md"), (4, "retire.md")] {
            let (file, retire) = (of(lead, name), of(lead, "retire.md"));
            fs::create_dir(file.parent().unwrap()).unwrap();
            let turn = fs::File::open(file.parent().unwrap()).unwrap();
            turn.lock().unwrap();
            let laying = std::thread::spawn(move || laid(&file, "text\n"));
            std::thread::sleep(std::time::Duration::from_millis(200));
            assert!(!laying.is_finished(), "{name} did not wait for its turn");
            fs::write(&retire, "text\n").unwrap();
            turn.unlock().unwrap();
            match laying.join().unwrap() {
                Ok(()) => assert_eq!(name, "retire.md"),
                Err(FormatError::Stands { path }) => assert_eq!((name, path), ("ask.md", retire)),
                Err(other) => panic!("{name}: {other}"),
            }
        }
        let laid = [1, 2, 3].map(|lead| of(lead, "ask.md").exists());
        assert_eq!(laid, [true, false, false]);
    }

    /// An `instructions` that the factory laid in a directory that the worker may enter and not
    /// list takes the instruction. Rejects a laying that fails at every try since it cannot open
    /// that directory for a sync, though it made no name in it. With no `instructions` there the
    /// try ends with the refusal, and the directory's time of change stands at the 0 set ahead of
    /// it. Rejects a laying that makes a name there and takes it away, or is killed ahead of that.
    #[test]
    fn an_instruction_is_laid_below_a_directory_that_cannot_be_opened() {
        use std::os::unix::fs::PermissionsExt;
        let top = &Fixture::new("lead-closed").0;
        fs::create_dir(top.join("for-leads")).unwrap();
        let mode = |mode| fs::set_permissions(top, fs::Permissions::from_mode(mode)).unwrap();
        let zero = std::time::UNIX_EPOCH;
        fs::File::open(top).unwrap().set_modified(zero).unwrap();
        mode(0o311);
        let opens = fs::File::open(top).is_ok();
        let ends = ["for-leads", "none"].map(|at| laid(&top.join(at).join("leads/1/ask.md"), ""));
        mode(0o755);
        if opens {
            return eprintln!("a directory at mode 311 opens for this user: case passed over");
        }
        let [Ok(()), Err(FormatError::Io { path, source })] = &ends else {
            panic!("{ends:?}")
        };
        assert_eq!((path, source.kind()), (top, ErrorKind::PermissionDenied));
        assert_eq!(fs::metadata(top).unwrap().modified().unwrap(), zero);
    }

    /// A try behind a worker that was killed between making a directory and the sync of its name:
    /// `for-leads/leads` stands as that try left it, and the laying syncs `for-leads`, which holds
    /// the name of the deepest directory that stood, ahead of the file's name. Rejects a laying
    /// that takes each directory that stands for one whose name is safe and syncs from the first
    /// one it makes, so a loss of power takes `leads` with the instruction that was laid in it.
    #[test]
    fn a_try_syncs_the_name_of_the_deepest_directory_that_stood() {
        let top = &Fixture::new("lead-stood").0;
        fs::create_dir_all(top.join("for-leads/leads")).unwrap();
        let file = top.join("for-leads/leads/1/ask.md");
        recorder::start(None, Some(&file));
        let first = laid(&file, "ask\n");
        let ahead = recorder::take().into_iter().filter(|call| !call.stands);
        let synced: Vec<PathBuf> = ahead.map(|call| call.path).collect();
        first.unwrap();
        assert!(synced.contains(&top.join("for-leads")), "{synced:?}");
    }

    /// A try whose sync fails, each one in turn, and then a try that passes: each directory that
    /// holds a name which either try made was synced by one of them. Rejects a second try that
    /// takes a directory which the first one made and did not sync for one that stood, as one that
    /// reads the deepest standing directory and syncs up to it does. The failed try leaves what it
    /// made, counted by hand from the two syncs around each making. Rejects one that takes it away.
    #[test]
    fn a_second_try_syncs_the_names_that_a_failed_one_left() {
        for failed in 0.. {
            let top = &Fixture::new("lead-again").0;
            let file = top.join("for-leads/leads/1/ask.md");
            recorder::start(Some(failed), None);
            let first = laid(&file, "ask\n");
            let made = file.ancestors().skip(1).take(3);
            let left = made.filter(|dir| dir.is_dir()).count();
            assert_eq!(left, *[0, 0, 1, 1, 2, 2].get(failed).unwrap_or(&3));
            let mut synced = recorder::take();
            synced.truncate(failed);
            recorder::start(None, Some(&file));
            let second = laid(&file, "ask\n");
            let own = file.parent().unwrap();
            let ahead = |call: &recorder::Call| !call.stands || call.path == own;
            synced.extend(recorder::take().into_iter().filter(ahead));
            second.unwrap();
            for holds in ["", "for-leads", "for-leads/leads", "for-leads/leads/1"] {
                let holds = top.join(holds);
                let of = synced.iter().any(|call| call.path == holds);
                assert!(of, "{} behind a failed sync {failed}", holds.display());
            }
            if first.is_ok() {
                assert!(failed > 3, "{failed} syncs");
                return;
            }
        }
    }

    /// Another laying makes `for-leads` ahead of this one's making, or it goes behind that, each at
    /// a sync of the directory above the next making. The one that came is taken, and stays where
    /// the sync behind it fails; behind the one that went the try ends. Rejects a laying that fails
    /// over a directory that came or takes it away, one that syncs only behind a making, and one
    /// that makes the levels above again, the topmost with no sync of its name.
    #[test]
    fn a_directory_that_comes_is_taken_and_one_that_goes_is_not_made_again() {
        for (at, fail) in [(1, None), (1, Some(2)), (3, None)] {
            let top = &Fixture::new("lead-comes").0;
            let (other, comes) = (top.join("for-leads"), at == 1);
            recorder::start(fail, Some(&other));
            let dir = other.clone();
            let change = [fs::remove_dir, fs::create_dir][usize::from(comes)];
            recorder::on(at, move || change(dir).unwrap());
            let end = laid(&other.join("leads/1/ask.md"), "ask\n");
            let mut calls = recorder::take();
            calls.retain(|call| call.path == *top);
            assert!(calls.iter().map(|call| call.stands).eq([false, true]));
            assert_eq!(end.is_ok(), comes && fail.is_none(), "{end:?}");
            assert_eq!(other.is_dir(), comes);
        }
    }
}
