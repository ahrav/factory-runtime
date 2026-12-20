//! The files and the processes of one dashboard update: the versioned request and result files,
//! the three instructions rendered from a request, and the local process runner. commentlint: allow(JUDGE)

mod format;
mod instruction;
mod request;
mod result;
mod runner;

pub use format::FormatError;
pub use instruction::{applier_instruction, assignment_instruction, verifier_instruction};
pub use request::Request;
pub(crate) use request::ASSIGNMENTS;
pub(crate) use result::{create_temporary, sync_directory};
pub use result::{Outcome, Stage, UpdateResult};
pub use runner::{run, Failure, RunError};
