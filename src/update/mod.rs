//! The files and the processes of one dashboard update: the versioned request and result files,
//! the two instructions rendered from a request, and the local process runner.

mod format;
mod instruction;
mod request;
mod result;
mod runner;

pub use format::FormatError;
pub use instruction::{applier_instruction, assignment_instruction, verifier_instruction};
pub use request::Request;
pub use result::{Outcome, Stage, UpdateResult};
pub(crate) use runner::{evidence_written, EVIDENCE};
pub use runner::{run, Failure, RunError};
