//! What a factory supplies to spread its duties: the limits of each scope and responsibility,
//! read from one plain file; the rule that, from those limits and the record's leads, duties
//! and moves, rules which duty moves to which lead, whether a lead is asked for and which retires;
//! and the allocation's record, which holds the requested limits beside
//! the namespace's open duties.

mod instructions;
mod limits;
pub mod record;
mod rule;

pub use instructions::lead_instruction;
pub use limits::{Limit, Limits};
pub use rule::{rule, Kept, Lead, Move, Ruling};
