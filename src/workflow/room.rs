//! The room for the reply: how often a duty may move, so that the update's history still holds
//! what the update can open behind the last move, its one result among it.
//!
//! The engine ends an update whose history passes a bound of bytes or of events, with no reply,
//! and it takes a bound of updates. No activity's input carries the request's text, so the count
//! here is one for every request; the validator of `transfer`
//! refuses a move at it, by value and with no event. The refusal stands in the validator alone,
//! which runs on no replay: a history that holds more moves replays, and the record's own step
//! takes a move beyond the count.

use crate::update::record::Record;

/// The bytes at which the pinned server ends a history, its key `limit.historySize.error`.
const HISTORY_BYTES: usize = 52_428_800;
/// The events at which the pinned server ends a history, its key `limit.historyCount.error`.
const HISTORY_EVENTS: usize = 51_200;
/// The updates that the pinned server takes for one workflow, its key `history.maxTotalUpdates`.
const UPDATES: usize = 2_000;

/// A working value: the most bytes of one activity's input: a name, a version and the path of the
/// evidence that a reply names. An install's output is its evidence path as well, once a move,
/// which stands inside this too but under a very deep directory.
const INPUT: usize = 2_048;
/// Working values: what one move writes, the inputs of its install and of the laying behind it,
/// and the events of the two with their tasks and the transfer's own.
const MOVE_INPUTS: usize = 2;
const MOVE_EVENTS: usize = 20;
/// Working values: what stays free behind the last move, for the further installs, the
/// applications, the reads, the close and the reply that the update can still open, and for the
/// answers it takes and the request's own text.
const REST_INPUTS: usize = 20;
const REST_BYTES: usize = 1_048_576;
const REST_EVENTS: usize = 1_000;

/// The moves that a history holds beside the reserve, by its bounds of bytes and of events. An
/// application and the read behind it, two inputs as a move's are, open 16 events with the answer
/// ahead of them and their tasks, fewer than a move's, so where they count as a move the term of
/// the events holds for them too.
const HELD: usize = least(
    (HISTORY_BYTES - REST_BYTES - REST_INPUTS * INPUT) / (MOVE_INPUTS * INPUT),
    (HISTORY_EVENTS - REST_EVENTS) / MOVE_EVENTS,
);
/// The count of moves that a duty has: the least of the engine's bound of updates and of what its
/// bounds of bytes and of events hold.
pub const MOVES: usize = least(UPDATES, HELD);

const fn least(a: usize, b: usize) -> usize {
    if a < b {
        a
    } else {
        b
    }
}

/// Refuses a further move of `record`'s duty where the installs it opened reach the count, a move
/// whose install was tried again counting for each try, or where those installs, each at a move's
/// two inputs, and the applications and reads, each at one, reach the inputs of the moves that
/// the history holds: a holder that answers ahead of each move opens an application and a read
/// beside each install. The refusal names the limit that refused it, the cap of updates where both
/// did, with what the record opened, the version the duty stays at, what still moves it and what
/// remains, and asks for no repeat. The command escapes an apostrophe, so its words hold none.
pub fn room(record: &Record) -> Result<(), String> {
    let [installs, applications, reads] = record.opened_actions();
    let inputs = MOVE_INPUTS * installs + applications + reads;
    if installs < UPDATES && inputs < MOVE_INPUTS * HELD {
        return Ok(());
    }
    let limit = if installs >= UPDATES {
        format!("a duty has {UPDATES} moves, the updates that the engine takes of it")
    } else {
        format!(
            "a history holds {HELD} moves with room for the reply, two applications or reads \
             counted as one, inside the bounds of the engine, {HISTORY_BYTES} bytes and \
             {HISTORY_EVENTS} events"
        )
    };
    let onward = match record.handoff_due() {
        true => "the deadline of the duty alone still moves it, to the successor",
        false => "no deadline moves it on",
    };
    Err(format!(
        "no further move: {limit}, and the record opened {installs} installs, {applications} \
         applications and {reads} reads; \
         the duty stays at version {}, {onward}, and what remains is the answer of {} or the \
         deadline of the request",
        record.version(),
        record.holder().unwrap_or_default(),
    ))
}
