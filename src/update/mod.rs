//! The files and the processes of one dashboard update: the versioned request and result files,
//! the three instructions rendered from a request, the local process runner, and the record of an commentlint: allow(JUDGE)
//! update with its two functions.
//! The directories this module works in are trusted as `docs/TRUST.md` states, and a failure
//! that needs another party inside them is outside this increment.

mod format;
mod instruction;
pub mod record;
mod request;
mod result;
mod runner;

pub use format::{rfc3339, FormatError};
pub(crate) use instruction::stated_authority;
pub use instruction::{
    applier_instruction, assignment_instruction, install_instruction, verifier_instruction,
};
pub use request::{Request, RequestFile};
pub(crate) use request::{APPLY, INSTALL, VERIFY};
pub(crate) use result::{publish_once, replace};
pub use result::{Effect, Outcome, Stage, UpdateResult};
pub use runner::{run, Failure, RunError};
