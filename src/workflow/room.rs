//! The room for the reply: how often a duty may move, so that the update's history still holds
//! what the update can open behind the last move, its one result among it.
//!
//! The engine ends an update whose history passes a bound of bytes or of events, with no reply,
//! and it takes a bound of updates. Every activity's input carries the request's file, so each
//! move, an install and the laying behind it, writes that file twice. The count here is worked
//! from those bounds and from the bytes of the file as it encodes; the validator of `transfer`
//! refuses a move at it, by value and with no event. The refusal stands in the validator alone,
//! which runs on no replay: a history that holds more moves replays, and the record's own step
//! takes a move beyond the count.

use crate::update::record::{Record, ATTEMPTS};
use crate::update::Stage;

/// The bytes at which the pinned server ends a history, its key `limit.historySize.error`.
const HISTORY_BYTES: usize = 52_428_800;
/// The events at which the pinned server ends a history, its key `limit.historyCount.error`.
const HISTORY_EVENTS: usize = 51_200;
/// The updates that the pinned server takes for one workflow, its key `history.maxTotalUpdates`.
const UPDATES: usize = 2_000;

/// A working value: the most bytes of an activity's input beside the request's file as it
/// encodes: a name, a version and a laying's terms, which hold two names more, or the path of the
/// evidence that a reply names.
const BESIDE_FILE: usize = 2_048;
/// Working values: what one move writes, the inputs of its install and of the laying behind it,
/// and the events of the two with their tasks and the transfer's own.
const MOVE_INPUTS: usize = 2;
const MOVE_EVENTS: usize = 20;
/// What stays free behind the last move. The inputs are those of the record's longest course:
/// the last move's install and the handoff's, each with its tries and its laying; under each of
/// the two versions the reads behind an application that the move left unknown; the applications
/// of the last version with the reads behind each; the close's install and read and the reply;
/// and the start's, the resolution's and the first laying's, which no move counts, less the one
/// by which the last move stands below the count. The bytes, for the answers that the update
/// takes among others, and the events are working values.
const REST_INPUTS: usize =
    2 * (ATTEMPTS + 1) + 2 * ATTEMPTS + ATTEMPTS * (1 + ATTEMPTS) + 3 + 3 - 1;
const REST_BYTES: usize = 1_048_576;
const REST_EVENTS: usize = 1_000;
/// Working values: what a duty that tells the allocation writes beside, at most three tells a
/// move, at the move and at the ends of its install and of its laying, each its summary with
/// [`BESIDE_TELL`] bytes and five events, the signal, its outcome and the task that brings; and
/// for each input of the reserve half of a move's tells.
const MOVE_TELLS: usize = 3;
const TELL_EVENTS: usize = 5;
const BESIDE_TELL: usize = 1_024;

/// The moves of a duty that tells nothing, whose request's file encodes to `encoded` bytes: the
/// least of the engine's bound of updates and of what its bounds of bytes and of events hold.
pub fn moves(encoded: usize) -> usize {
    UPDATES.min(held(encoded, None))
}

/// The moves that a history holds beside the reserve, by its bounds of bytes and of events. An
/// application and the read behind it, two inputs as a move's are, open 16 events with the answer
/// ahead of them and their tasks, fewer than a move's, so where they count as a move the term of
/// the events holds for them too. A duty that tells writes `told` bytes with each of its tells.
fn held(encoded: usize, told: Option<usize>) -> usize {
    let input = encoded + BESIDE_FILE;
    let tells = MOVE_TELLS * told.unwrap_or(0);
    let rest = REST_INPUTS * input + REST_INPUTS * tells / MOVE_INPUTS;
    let bytes = (HISTORY_BYTES - REST_BYTES).saturating_sub(rest);
    let events = HISTORY_EVENTS - REST_EVENTS;
    let each = MOVE_EVENTS + told.map_or(0, |_| MOVE_TELLS * TELL_EVENTS);
    (bytes / (MOVE_INPUTS * input + tells)).min(events / each)
}

/// The door of `transfer`, its validator's whole judgement: refuses a transfer to `to` that
/// expects `expect` as `record` refuses it, except one that expects the version a due handoff
/// would take, and of the rest each one that [`room`] refuses, that exception's among them. So a
/// caller with a stale version reads the version, also at the count.
pub fn door(record: &Record, to: &str, expect: u64) -> Result<(), String> {
    // A handoff that may be due at this task's time, which the validator cannot read, can
    // still make the expected version stand; the handler judges such a transfer.
    let behind_handoff = record.handoff_due() && expect == record.version() + 1;
    match record.refusal(to, expect) {
        Some(refused) if !behind_handoff => Err(refused),
        _ => room(record),
    }
}

/// Refuses a further move of `record`'s duty where the installs it opened reach the count, a move
/// whose install was tried again counting for each try, or where those installs, each at a move's
/// two inputs, and the applications and reads, each at one, reach the inputs of the moves that
/// the history holds: a holder that answers ahead of each move opens an application and a read
/// beside each install. The refusal names the limit that refused it, the cap of updates where both
/// did, with what the record opened, the version the duty stays at, what still moves it and what
/// remains, the answer, the stage it opened or the request's deadline alone, and asks for no repeat.
/// The command escapes an apostrophe, so its words hold none.
pub fn room(record: &Record) -> Result<(), String> {
    let file = serde_json::to_string(record.request().file()).expect("two strings encode");
    let told = || serde_json::to_string(&record.summary(0)).expect("a summary encodes");
    let told = (record.request().tells()).then(|| told().len() + BESIDE_TELL);
    let held = held(file.len(), told);
    let [installs, applications, reads] = record.opened_actions();
    let inputs = MOVE_INPUTS * installs + applications + reads;
    if installs < UPDATES && inputs < MOVE_INPUTS * held {
        return Ok(());
    }
    let limit = if installs >= UPDATES {
        format!("a duty has {UPDATES} moves, the updates that the engine takes of it")
    } else {
        format!(
            "under this request a history holds {held} moves with room for the reply, two \
             applications or reads counted as one, inside the bounds of the engine, \
             {HISTORY_BYTES} bytes and {HISTORY_EVENTS} events"
        )
    };
    let onward = match record.handoff_due() {
        true => "the deadline of the duty alone still moves it, to the successor",
        false => "no deadline moves it on",
    };
    let remains = match record.stage() {
        Some(stage @ (Stage::Application | Stage::Verification)) => {
            format!("the {} that is open", stage.name())
        }
        _ => format!("the answer of {}", record.holder().unwrap_or_default()),
    };
    let remains = match record.install_spent() {
        true => "the deadline of the request alone, as the install of that version failed".into(),
        false => format!("{remains} or the deadline of the request"),
    };
    Err(format!(
        "no further move: {limit}, and the record opened {installs} installs, {applications} \
         applications and {reads} reads; \
         the duty stays at version {}, {onward}, and what remains is {remains}",
        record.version(),
    ))
}
