//! The files and the processes of one dashboard update: the versioned request and result files,
//! the holders file, the three instructions rendered from a request, the local process runner, commentlint: allow(JUDGE)
//! and the record of an update with its two functions.
//! The directories this module works in are trusted as `docs/TRUST.md` states, and a failure
//! that needs another party inside them is outside this increment.

mod format;
mod holders;
mod instruction;
pub mod record;
mod request;
mod result;
mod runner;

pub use format::{rfc3339, FormatError};
pub use holders::{Holders, Holding};
pub(crate) use instruction::stated_authority;
pub use instruction::{applier_instruction, assignment_instruction, verifier_instruction};
pub use request::{Request, RequestFile};
pub(crate) use request::{APPLY, VERIFY};
pub(crate) use result::{publish_once, replace};
pub use result::{Outcome, Stage, UpdateResult};
pub use runner::{run, Failure, RunError};
