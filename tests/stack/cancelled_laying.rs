//! A laying that the record stops naming while it is open (issue 260): the workflow cancels it, and
//! the next version's laying begins behind its end alone, so what a former holder's laying wrote
//! stands ahead of the look by which the next one leaves that holder a notice. Each case keeps the
//! former holder's laying open by the tree's own means, with no seam in the program: the holder's
//! directory of instructions takes no name, so each try fails and the engine waits for the next;
//! or the case holds the lock of that directory, under which one attempt stays in flight. The
//! commands alone, over histories made by hand, stand in `tests/cancelled_laying.rs`.

use super::driver::{count, history};
use super::killed_writes::waits_for_a_lock;
use super::record::read_out;
use super::refused_writes::{takes_a_name, Mode};
use super::signals::attempt;
use super::transfer::{owned, versions};
use super::*;

use serde_json::Value;

/// How long a case leaves an attempt in flight behind the new holder's install: past the heartbeat
/// timeout of 3 seconds, so an attempt that sent no heartbeat behind its cancel would have ended.
const IN_FLIGHT: Duration = Duration::from_secs(5);

/// The text at `name`'s path of instructions, where a file stands there.
fn laid_for(case: &Case, id: &str, name: &str) -> Option<String> {
    fs::read_to_string(case.path(&format!("assignments/{name}/{id}.md"))).ok()
}

/// Whether the read-out keeps a laying for `name` open.
fn lays_for(out: &Value, name: &str) -> bool {
    let mut open = out["open"].as_array().into_iter().flatten();
    open.any(|item| item["kind"] == "lay" && item["name"] == name)
}

impl Case {
    /// Takes the lock of `name`'s directory of instructions, which it makes where it is missing: a
    /// laying for `name` waits for it.
    fn turn_of(&self, name: &str) -> fs::File {
        let holder = self.path(&format!("assignments/{name}"));
        fs::create_dir_all(&holder).expect("make the holder's directory");
        let turn = fs::File::open(&holder).expect("open the holder's directory");
        turn.lock().expect("take the turn of its layings");
        turn
    }

    /// Waits until a laying of the case's worker waits for such a lock.
    async fn holds_a_laying(&self, until: Instant) {
        let worker = self.worker.as_ref().expect("a worker runs").child.id();
        while !waits_for_a_lock(&worker.to_string()) {
            assert!(Instant::now() < until, "no laying waits for its turn");
            tokio::time::sleep(POLL).await;
        }
    }

    /// Moves the duty to `to` from the version `expect`, and holds that the command ends at 0.
    async fn moves_to(&self, id: &str, to: &str, expect: u64, until: Instant) {
        let status = self.transfer(id, to, expect).wait(until).await;
        assert!(status.success(), "{}", self.said(to));
    }
}

/// The regression of issue 260: a transfer while the owner's failed laying waits for its next try.
/// The owner's directory refuses three tries, so the fourth is 4 seconds off; the duty goes to
/// `kai`, whose instruction is laid, and then the directory takes names again. Once no laying is
/// open at the engine the owner's path holds no file, and so at the update's end: the engine ended
/// the cancelled laying with no further try. Rejects a workflow that leaves the laying to the
/// engine, whose late try lays an instruction with the command that answers behind the look that
/// found the path empty.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_failed_laying_left_by_a_transfer_lays_nothing_behind_the_next_holders() {
    let id = "left-ahead-of-a-try";
    let mut case = Case::without_worker(Some(&request(id, 40, 80)), None).await;
    let owner = case.path("assignments/ada");
    fs::create_dir_all(&owner).expect("make the owner's directory");
    let closed = Mode::set(owner.clone(), 0o555);
    if takes_a_name(&owner) {
        eprintln!("the directory takes a name under mode 555 here: case passed over");
        return;
    }
    case.start_worker();
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    // The start's line and one line for each of the three failed tries.
    case.worker_log(4, until).await;
    case.moves_to(id, "kai", 1, until).await;
    let instruction = case.instruction(id, "kai", until).await;
    assert!(instruction.contains("- authority: 2\n"), "{instruction}");
    drop(closed);

    let assign = ActivityDefinition::name(&Activities::assign);
    while attempt(&case, id, assign).await.is_some() {
        assert!(Instant::now() < until, "a laying stayed open");
        tokio::time::sleep(POLL).await;
    }
    assert_eq!(laid_for(&case, id, "ada"), None, "a late try laid it");
    case.answer_as(id, "kai", 2, until).await;
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    assert_eq!(laid_for(&case, id, "ada"), None, "at the update's end");
    assert_eq!(case.result(id).answered_by.as_deref(), Some("kai"));
    let events = history(&case, id).await;
    let ended = [
        count(&events, EventType::ActivityTaskCancelRequested),
        count(&events, EventType::ActivityTaskCanceled),
    ];
    assert_eq!(ended, [1, 1], "the owner's laying was not cancelled once");
}

/// One attempt of the owner's laying in flight at the transfer. The install of version 2 returns
/// and the record keeps `kai`'s laying open, and for [`IN_FLIGHT`] nothing is laid at `kai`'s path,
/// since the attempt runs on behind its cancel. Released, the attempt lays the owner's instruction,
/// `kai`'s is laid behind it, and the notice of version 2 takes the place of the owner's: at the
/// update's end the owner's file holds no command that answers. The record lists `kai`'s laying
/// alone. Rejects a next laying that begins beside the attempt, whose look at the owner's path
/// comes ahead of the attempt's write and leaves the owner its command, a cancel whose attempt the
/// engine gives up while it runs, and a record that lists the cancelled laying's end.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_laying_in_flight_at_a_transfer_is_replaced_by_the_notice_behind_it() {
    let id = "left-in-flight";
    let mut case = Case::without_worker(Some(&request(id, 40, 80)), None).await;
    let turn = case.turn_of("ada");
    case.start_worker();
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    case.holds_a_laying(until).await;
    case.moves_to(id, "kai", 1, until).await;
    let held = |out: &Value| out["state"] == "held" && out["holder"] == "kai";
    read_out(&case, id, held, until).await;
    tokio::time::sleep(IN_FLIGHT).await;
    let waits = read_out(&case, id, held, until).await;
    assert!(lays_for(&waits, "kai"), "{waits}");
    assert_eq!(laid_for(&case, id, "kai"), None, "laid beside the attempt");
    assert_eq!(laid_for(&case, id, "ada"), None);
    drop(turn);

    let laid = |out: &Value| held(out) && !lays_for(out, "kai");
    let out = read_out(&case, id, laid, until).await;
    let entries = out["instructions"].as_array().expect("the instructions");
    let [entry] = entries.as_slice() else {
        panic!("another laying is listed: {out}");
    };
    assert_eq!(
        (&entry["to"], &entry["outcome"]),
        (&"kai".into(), &"laid".into())
    );
    let instruction = case.instruction(id, "kai", until).await;
    assert!(instruction.contains("- authority: 2\n"), "{instruction}");
    case.answer_as(id, "kai", 2, until).await;
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    let owners = laid_for(&case, id, "ada").expect("the attempt laid the owner's file");
    assert!(owners.contains("\n- moved to version: 2\n"), "{owners}");
    assert!(!owners.contains("factory-runtime answer"), "{owners}");
}

/// The duty's deadline while a laying waits behind a cancelled one in flight. The successor takes
/// version 2 by a transfer, so the request's deadline bounds its laying, and an attempt of that
/// laying is in flight when a transfer hands the duty to `kai`: `kai`'s laying waits. The duty's
/// deadline comes on time all the same: it ends the turn of `kai`, whose laying the record lists as
/// failed by that deadline, and hands the duty to the successor under version 4 while the attempt
/// still runs. Behind the attempt the successor's instruction of version 4 takes the place of the
/// one the attempt laid, its answer completes the update, and nothing was laid for `kai`. Rejects
/// a workflow that waits for the cancelled laying ahead of a deadline, and one that lays for `kai`
/// beside the attempt.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_deadline_comes_on_time_while_a_laying_waits_behind_a_cancelled_one() {
    let id = "deadline-behind-left";
    let case = Case::new(Some(&request(id, 20, 80)), None).await;
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    case.instruction(id, "ada", until).await;
    let turn = case.turn_of("lin");
    case.moves_to(id, "lin", 1, until).await;
    case.holds_a_laying(until).await;
    case.moves_to(id, "kai", 2, until).await;
    let waits = |out: &Value| out["state"] == "held" && lays_for(out, "kai");
    read_out(&case, id, waits, started + duty).await;

    let handed = |out: &Value| out["authority_version"] == 4 && lays_for(out, "lin");
    let out = read_out(&case, id, handed, until).await;
    let taken = [
        (1, "ada", "accepted"),
        (2, "lin", "transfer"),
        (3, "kai", "transfer"),
        (4, "lin", "deadline"),
    ];
    assert_eq!(versions(&out), owned(&taken));
    let entries = out["instructions"].as_array().expect("the instructions");
    let last = entries.last().expect("an entry");
    assert_eq!(
        (
            &last["to"],
            &last["version"],
            &last["outcome"],
            &last["reason"]
        ),
        (
            &"kai".into(),
            &3.into(),
            &"failed".into(),
            &"the duty's deadline came ahead of its end".into()
        ),
        "{out}"
    );
    let worker = case.worker.as_ref().expect("a worker runs").child.id();
    assert!(waits_for_a_lock(&worker.to_string()), "the attempt ended");
    assert_eq!(laid_for(&case, id, "lin"), None);
    drop(turn);

    let laid = |out: &Value| out["authority_version"] == 4 && !lays_for(out, "lin");
    read_out(&case, id, laid, until).await;
    let instruction = laid_for(&case, id, "lin").expect("the successor's instruction");
    assert!(instruction.contains("- authority: 4\n"), "{instruction}");
    case.answer_as(id, "lin", 4, until).await;
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    assert_eq!(laid_for(&case, id, "kai"), None, "laid beside the attempt");
}
