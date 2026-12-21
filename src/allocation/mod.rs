//! What a factory supplies to spread its duties: the limits of each scope and responsibility,
//! read from one plain file; and the rule that, from those limits and the record's leads, duties
//! and moves, rules which duty moves to which lead, whether a lead is asked for and which retires.

mod limits;
mod rule;

pub use limits::{Limit, Limits};
pub use rule::{rule, Kept, Lead, Move, Ruling};
