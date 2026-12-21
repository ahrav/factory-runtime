//! What a factory supplies to spread its duties: the limits of each scope and responsibility,
//! read from one plain file. No command reads the file yet; the allocation's record and its rule
//! are the parent specification's later units.

mod limits;

pub use limits::{Limit, Limits};
