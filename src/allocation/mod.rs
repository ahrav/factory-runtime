//! What a factory supplies to spread its duties: the limits of each scope and responsibility,
//! read from one plain file, and the allocation's record, which holds the requested limits beside
//! the namespace's open duties.

mod limits;
pub mod record;

pub use limits::{Limit, Limits};
