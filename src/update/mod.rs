//! The files and the processes of one update of a target: the versioned request and result files,
//! the holders file, the three instructions rendered from a request, the hold of a result's path,
//! the local process runner, and the record of an update with its two functions.
//! The directories this module works in are trusted as `docs/TRUST.md` states, and a failure
//! that needs another party inside them is outside this increment.

#[cfg(test)]
pub(crate) mod child;
mod durable;
mod format;
pub mod hold;
mod holders;
mod instruction;
pub mod record;
mod request;
mod result;
mod runner;

#[cfg(test)]
pub(crate) use durable::recorder;
pub(crate) use durable::{deepest_standing, sync, sync_upward, Durable};
pub use format::{check_id, named, parse_rfc3339, rfc3339, shown, FormatError, MOMENT_FORM};
pub(crate) use format::{holds_string, refuse, Fields, VERSION};
pub use holders::{Holders, Holding};
pub(crate) use instruction::stated_authority;
pub use instruction::{
    applier_instruction, assignment_instruction, install_instruction, moved_notice, own_file,
    verifier_instruction, Own, Terms,
};
pub use request::{modes, read_text, umask, Request, RequestFile};
pub(crate) use request::{usable, APPLY, INSTALL, MAX_DEADLINE_SECONDS, VERIFY};
pub use result::{names_a_file, staging_name};
pub(crate) use result::{publish_once, replace, standing, sync_directory};
pub use result::{Effect, Outcome, Stage, UpdateResult, RESULT_BYTES};
pub use runner::{run, unstartable, Failure, RunError};
pub(crate) use runner::{run_numbered, ADDRESS_VAR, INSTRUCTION, NAMESPACE_VAR};
