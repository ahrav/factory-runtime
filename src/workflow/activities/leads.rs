//! The activities of the allocation: a duty's move, sent as the command `transfer` sends one, and
//! the laying of a lead's instruction.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures::future::BoxFuture;
use serde::{Deserialize, Serialize};
use temporalio_macros::activities;
use temporalio_sdk::activities::{ActivityContext, ActivityError};
use temporalio_sdk::ApplicationFailure;

use super::{classified, heartbeating, tokio};
use crate::allocation::record::Ended;
use crate::allocation::Move;
use crate::lines;
use crate::update::{deepest_standing, publish_once, sync, Durable, FormatError};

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
    /// Sends the move's transfer and returns its end, taken or refused. A move with no outcome
    /// reports nothing: it waits until the SDK lets the attempt go, some seconds behind the
    /// engine's end of it at its timeout, so the allocation sends the move again no sooner than
    /// that timeout.
    #[activity]
    pub async fn transfer(
        self: Arc<Self>,
        ctx: ActivityContext,
        change: Move,
    ) -> Result<Ended, ActivityError> {
        match (self.transfer)(change).await {
            Ended::Unknown => {
                ctx.cancelled().await;
                let none = ApplicationFailure::new("the move has no outcome");
                Err(ActivityError::application(none))
            }
            ended => Ok(ended),
        }
    }

    /// Lays a lead's instruction by [`laid`]. A system error is tried again, and an entry with
    /// other bytes at the instruction's name ends the laying, as [`classified`] has it; the
    /// worker says why an attempt failed.
    #[activity]
    pub fn lay(ctx: ActivityContext, input: LeadInstruction) -> Result<(), ActivityError> {
        heartbeating(&ctx, || laid(&input.file, &input.text)).map_err(|error| {
            let attempt = ctx.info().attempt;
            lines::say(&format!(
                "a lead's instruction was not laid at attempt {attempt}: {error}"
            ));
            classified(error)
        })
    }
}

/// Lays `text` at `file`, `leads/<k>/<name>` under the limits' `instructions`, once: a file that
/// stands with these bytes counts as laid. It makes the directories that do not stand and, ahead
/// of the publication, syncs each from `leads` up to `instructions`, and on up to the deepest
/// that stood. The entries take the modes that the worker's umask leaves.
fn laid(file: &Path, text: &str) -> Result<(), FormatError> {
    let above = |levels| file.ancestors().nth(levels).unwrap_or(Path::new("/"));
    let (own, leads, instructions) = (above(1), above(2), above(3));
    let stood = deepest_standing(instructions);
    fs::create_dir_all(own).map_err(|e| FormatError::io(own, e))?;
    sync(Durable::Directories {
        from: leads,
        upto: &stood,
    })?;
    publish_once(file, text, 0o666, &|bytes| bytes == text.as_bytes()).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::recorder;

    /// The laying makes `instructions`, `leads` and `leads/<k>`, syncs the directory of each name
    /// that it made ahead of the file's name, and lays the text; the same text again counts as
    /// laid, as behind a turn, and another text is refused with the file as it stood. Rejects a
    /// laying that fails over its own file, one that replaces a file, and one whose directories a
    /// loss of power can take.
    #[test]
    fn an_instruction_is_laid_once_under_directories_that_the_laying_makes() {
        let top =
            std::env::temp_dir().join(format!("factory-runtime-leads-{}", std::process::id()));
        fs::create_dir(&top).unwrap();
        let file = top.join("for-leads/leads/1/ask.md");
        let read = || fs::read_to_string(&file).unwrap();
        recorder::start(None, Some(&file));
        laid(&file, "ask\n").unwrap();
        let ahead = recorder::take().into_iter().filter(|call| !call.stands);
        let synced: Vec<PathBuf> = ahead.map(|call| call.path).collect();
        let first = (read(), laid(&file, "ask\n").is_ok());
        let other = laid(&file, "another\n");
        let stood = read();
        fs::remove_dir_all(&top).unwrap();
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
}
