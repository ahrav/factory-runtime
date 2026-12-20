//! The files and the processes of one dashboard update: the versioned request and result files,
//! the two instructions rendered from a request, and the local process runner. The directories
//! this module works in are trusted as `docs/TRUST.md` states, and a failure that needs another
//! party inside them is outside this increment.

mod format;
mod instruction;
mod request;
mod result;
mod runner;

pub use format::FormatError;
pub use instruction::{applier_instruction, verifier_instruction};
pub use request::Request;
pub use result::{Outcome, Stage, UpdateResult};
pub use runner::{run, Failure, RunError};
