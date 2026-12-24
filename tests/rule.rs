//! The rule's stated worlds (group 3 of issue #91), each with its ruling written here by hand from
//! the ticket, the parent specification's D4 to D7 and their corrections: the transfers, the ask
//! and the retirements, and beside them spare, whether it stands behind the retirements, the
//! leaving leads, `waiting`, the bound and the
//! marks. No stack and no record: each world is the rule's inputs as a record would give them.
//!
//! Rejects a move of a duty that may not move, a move into room an unsettled move holds, a leaving
//! lead that stays leaving once spare breaks, the oldest duty moved where the newest waits, the
//! newest or the oldest taken by id ahead of acceptance, a successor tried last or first, the
//! factory's leads joined by name ahead of the moment first read, an ask sized on every waiting
//! duty, an ask past `leads_at_most`, a changed limit that binds only later, a leaving lead that
//! serves again on its own moves, a later asked lead that leaves on room no transfer can use, a
//! duty counted twice across its move, a duty moved twice with no outside event, a lead that a
//! lowered bound marks kept or dropped wrongly, a factory's lead joining past the bound read as a
//! lowering, a tie taken in the order of the listing, a retirement while another key's duty names
//! the lead, retirements with the first asked first, answered work that keeps an empty asked lead
//! for as long as it lasts, a `moving` duty or a duty whose move is unsettled read as work that
//! stays, equal acceptances placed in the order of their leads, a retirement while the moved duty
//! reads `moving`, the room of a leaving lead counted in the fit, an ask while a lead that only a
//! move names has room, and a lowering that counts toward the bound a lead of the factory's that
//! holds no duty a move leaves with it.
//!
//! The worlds of issue #138 state which lead spare that has lasted names. They reject the last
//! asked lead named while an empty one asked earlier could go, a duty moved or sent to the lead that
//! goes, a marked lead taken for spare's own, an earlier lead drained where the last asked one is
//! marked, spare that stands behind a retirement where it does not hold for the leads that
//! remain, an empty lead named that another key's duty or an unsettled move holds, an earlier lead
//! that has not answered passed over for a later one that a duty names, a place left out of the fit
//! at a lead of the factory's that only a move toward it names, a move read for that fit whose
//! duty's summary has passed it, and a place at a lead of the factory's whose last duty is moving
//! away left out of placement or of the ask's credit.
//!
//! The worlds of issue #143 state an ask that no answer meets in `ask_seconds`. They reject a lead
//! that has answered retired by its ask's age, an ask that lapses a second early, never or while it
//! is not laid, a lapsed lead's room still credited, its place given to an ask of the ruling that
//! retires it, a lapsed lead taken for spare's own, and an ask held to the shorter time of earlier
//! limits once a change has raised it.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use factory_runtime::allocation::{rule, Kept, Lead, Limit, Move, Ruling};
use factory_runtime::update::record::{Summary, WorkState};

const SCOPE: &str = "reports";
const RESPONSIBILITY: &str = "board";

/// The moment `seconds` into a stated world.
fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_800_000_000 + seconds)
}

/// The limits of a world where no ask lapses: `ask_seconds` is the greatest that a file takes.
fn limit(leads_at_most: u64, held_at_most: u64, spare_seconds: u64) -> Limit {
    Limit {
        leads_at_most,
        held_at_most,
        spare_seconds,
        ask_seconds: 3_153_600_000,
    }
}

/// An open duty `request`, accepted at `accepted` seconds, held by `holder` at `version`, that may
/// move: held, no answer counted and its own deadline unread.
fn duty(request: &str, accepted: u64, holder: &str, version: u64) -> Summary {
    Summary {
        request: request.to_owned(),
        number: 1,
        scope: SCOPE.to_owned(),
        responsibility: RESPONSIBILITY.to_owned(),
        accepted_at: at(accepted),
        closes_by: at(accepted + 3_600),
        holder: Some(holder.to_owned()),
        authority_version: version,
        cause: Some(
            if version == 1 {
                "acceptance"
            } else {
                "transfer"
            }
            .to_owned(),
        ),
        successor: Some("lin".to_owned()),
        state: "held".to_owned(),
        work_state: Some(WorkState::Idle),
        may_move: true,
    }
}

/// The same duty with an answer counted: held, `may_move` false.
fn answered(mut summary: Summary) -> Summary {
    summary.may_move = false;
    summary.work_state = Some(WorkState::Active);
    summary
}

fn named(name: &str, since: u64) -> Lead {
    Lead::Named {
        name: name.to_owned(),
        since: at(since),
    }
}

/// A lead whose ask was laid at 40 seconds, 60 behind a world's present unless the world moves it.
fn asked(number: u64, name: Option<&str>) -> Lead {
    Lead::Asked {
        number,
        laid: Some(at(40)),
        name: name.map(str::to_owned),
    }
}

fn moving(request: &str, from: &str, to: &str, expect: u64) -> Move {
    Move {
        request: request.to_owned(),
        from: from.to_owned(),
        to: to.to_owned(),
        expect,
    }
}

/// What the record kept: no spare moment, the bound last used and no mark.
fn kept(bound: u64) -> Kept {
    Kept {
        spare_since: None,
        bound: Some(bound),
        marked: Vec::new(),
    }
}

/// A stated world: the rule's inputs for one key at the moment `now`.
struct World {
    limit: Option<Limit>,
    leads: Vec<Lead>,
    duties: Vec<Summary>,
    moves: Vec<Move>,
    kept: Kept,
    others: Vec<String>,
    now: u64,
}

impl World {
    fn new(limit: Option<Limit>, leads: Vec<Lead>, duties: Vec<Summary>) -> World {
        let bound = limit.map(|l| l.leads_at_most);
        World {
            limit,
            leads,
            duties,
            moves: Vec::new(),
            kept: Kept {
                bound,
                ..Kept::default()
            },
            others: Vec::new(),
            now: 100,
        }
    }

    /// The ruling, which is the same with every list of the inputs given in reverse (P11).
    fn rule(&self) -> Ruling {
        let ruling = rule(
            self.limit.as_ref(),
            &self.leads,
            &self.duties,
            &self.moves,
            &self.kept,
            &self.others,
            at(self.now),
        );
        let listed = rule(
            self.limit.as_ref(),
            &reversed(&self.leads),
            &reversed(&self.duties),
            &reversed(&self.moves),
            &Kept {
                marked: reversed(&self.kept.marked),
                ..self.kept.clone()
            },
            &reversed(&self.others),
            at(self.now),
        );
        assert_eq!(
            listed, ruling,
            "the same inputs listed in reverse rule otherwise"
        );
        ruling
    }
}

fn reversed<T: Clone>(list: &[T]) -> Vec<T> {
    list.iter().rev().cloned().collect()
}

#[test]
fn a_duty_above_its_limit_that_may_not_move_stays_beside_room() {
    let leads = vec![named("ada", 1), asked(1, Some("nia"))];
    let duties = vec![
        answered(duty("d1", 1, "ada", 1)),
        answered(duty("d2", 2, "ada", 1)),
    ];
    let world = World::new(Some(limit(2, 1, 2)), leads, duties);
    // ada counts 2 duties against 1, and neither may move: no duty waits, though nia holds
    // nothing. Spare holds, since ada counts only work that ends there and nia's nothing fits,
    // but it starts at this task and has not lasted 2 seconds.
    let expected = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![],
        spare: true,
        spare_stands: true,
        leaving: vec![],
        waiting: Some(0),
        bound: Some(2),
        marked: vec![],
    };
    assert_eq!(world.rule(), expected);
}

#[test]
fn a_move_that_holds_the_only_room_leaves_the_newest_duty_waiting_and_asks() {
    let leads = vec![named("ada", 1), asked(1, Some("nia"))];
    let duties = vec![
        duty("d1", 1, "ada", 1),
        duty("d2", 2, "ada", 1),
        duty("d3", 3, "ada", 1),
    ];
    let mut world = World::new(Some(limit(3, 1, 2)), leads, duties);
    world.moves = vec![moving("d3", "ada", "nia", 1)];
    // d3 is on its way to nia: it counts there and off ada, so ada counts 2 against 1 and its
    // newest independent duty, d2, waits. nia's one place is d3's: d2 finds no target, and one
    // lead is asked for, inside 3 with 2 on record. Spare: ada counts 2.
    let expected = Ruling {
        transfers: vec![],
        ask: 1,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(1),
        bound: Some(3),
        marked: vec![],
    };
    assert_eq!(world.rule(), expected);
}

#[test]
fn a_leaving_lead_serves_again_where_spare_breaks_and_what_moved_stays_moved() {
    let leads = vec![named("ada", 1), asked(1, Some("nia"))];
    let duties = vec![duty("d1", 1, "ada", 1), duty("d2", 2, "nia", 2)];
    let mut world = World::new(Some(limit(3, 2, 0)), leads, duties);
    // ada counts 1 of 2 and nia's one duty fits ada's room: spare holds and, at a span of 0, has
    // lasted, so nia is leaving and d2 moves to ada. d2 still names nia, which does not retire.
    let leaving = Ruling {
        transfers: vec![moving("d2", "nia", "ada", 2)],
        ask: 0,
        retirements: vec![],
        spare: true,
        spare_stands: true,
        leaving: vec![1],
        waiting: Some(0),
        bound: Some(3),
        marked: vec![],
    };
    assert_eq!(world.rule(), leaving);

    // Ahead of d2's landing ada accepts d3 and d4: ada counts d1, d3, d4 and d2 on its way, 4
    // against 2, and spare breaks. nia serves again: d3, the older of ada's newest two, goes to
    // nia, whose room still counts d2 until its summary names ada; d4 finds no target, and the
    // place d2 frees at nia is credited, so no lead is asked for. d2 is not moved back.
    world.moves = vec![moving("d2", "nia", "ada", 2)];
    world
        .duties
        .extend([duty("d3", 3, "ada", 1), duty("d4", 4, "ada", 1)]);
    (world.kept.spare_since, world.now) = (Some(at(100)), 101);
    let serving = Ruling {
        transfers: vec![moving("d3", "ada", "nia", 1)],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(1),
        bound: Some(3),
        marked: vec![],
    };
    assert_eq!(world.rule(), serving);
}

#[test]
fn of_two_independent_duties_above_a_limit_the_newest_leaves_and_a_tie_goes_by_id() {
    let leads = vec![named("ada", 1), asked(1, Some("nia"))];
    let expected = Ruling {
        transfers: vec![moving("d2", "ada", "nia", 1)],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(0),
        bound: Some(2),
        marked: vec![],
    };
    // d1 was accepted after d2, though its id is the smaller: it is the newest, and it moves.
    let duties = vec![duty("d1", 2, "ada", 1), duty("d2", 1, "ada", 1)];
    let world = World::new(Some(limit(2, 1, 2)), leads.clone(), duties);
    let d1_moves = Ruling {
        transfers: vec![moving("d1", "ada", "nia", 1)],
        ..expected.clone()
    };
    assert_eq!(world.rule(), d1_moves);
    // Accepted at one moment, and listed either way, the duty of the greater id waits.
    for listing in [["d1", "d2"], ["d2", "d1"]] {
        let duties = listing.map(|id| duty(id, 1, "ada", 1)).to_vec();
        let world = World::new(Some(limit(2, 1, 2)), leads.clone(), duties);
        assert_eq!(world.rule(), expected, "listed as {listing:?}");
    }
}

#[test]
fn the_oldest_waiting_duty_takes_the_first_lead_with_room_its_successor_in_its_place() {
    let leads = vec![named("ada", 1), named("lin", 2), asked(1, Some("nia"))];
    let mut d4 = duty("d4", 4, "ada", 1);
    d4.successor = Some("nia".to_owned());
    let duties = vec![
        duty("d1", 1, "ada", 1),
        duty("d2", 2, "ada", 1),
        duty("d3", 3, "ada", 1),
        d4,
        duty("d5", 5, "lin", 2),
    ];
    let world = World::new(Some(limit(3, 2, 2)), leads, duties);
    // ada counts 4 against 2, and its newest two wait, d3 ahead of d4. In joining order ada, lin
    // (named later), nia: d3 takes lin, its own successor, which has room for one, and d4 then
    // takes nia, its successor, though nia is asked and last. Spare: ada counts 4.
    let expected = Ruling {
        transfers: vec![moving("d3", "ada", "lin", 1), moving("d4", "ada", "nia", 1)],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(0),
        bound: Some(3),
        marked: vec![],
    };
    assert_eq!(world.rule(), expected);
}

/// A key whose one lead, ada, holds `count` independent duties, `d1` up.
fn crowded(limit: Limit, count: u64) -> World {
    let duties = (1..=count)
        .map(|n| duty(&format!("d{n}"), n, "ada", 1))
        .collect();
    World::new(Some(limit), vec![named("ada", 1)], duties)
}

#[test]
fn two_unplaced_duties_at_two_a_lead_ask_for_one_lead() {
    // ada counts 4 against 2: d3 and d4 wait and find no other lead. Two duties at 2 a lead
    // need one lead, inside 3 with one on record.
    let expected = Ruling {
        transfers: vec![],
        ask: 1,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(2),
        bound: Some(3),
        marked: vec![],
    };
    assert_eq!(crowded(limit(3, 2, 2), 4).rule(), expected);
}

#[test]
fn an_ask_is_cut_by_leads_at_most() {
    // ada counts 3 against 1: d2 and d3 wait and need two leads, and 2 leaves room for one more.
    let expected = Ruling {
        transfers: vec![],
        ask: 1,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(2),
        bound: Some(2),
        marked: vec![],
    };
    assert_eq!(crowded(limit(2, 1, 2), 3).rule(), expected);
}

#[test]
fn a_changed_limit_binds_the_next_transfer_and_the_next_ask() {
    let leads = vec![named("ada", 1), asked(1, Some("nia"))];
    let duties = vec![duty("d1", 1, "ada", 1), duty("d2", 2, "ada", 1)];
    let mut world = World::new(Some(limit(2, 2, 2)), leads, duties);
    // Under `held_at_most` 2 ada counts 2: quiet. Spare holds, since nia's nothing fits, and it
    // starts at this task.
    let quiet = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![],
        spare: true,
        spare_stands: true,
        leaving: vec![],
        waiting: Some(0),
        bound: Some(2),
        marked: vec![],
    };
    assert_eq!(world.rule(), quiet);
    // Lowered to 1, the next evaluation moves d2 to nia, and spare breaks.
    world.limit = Some(limit(2, 1, 2));
    let moved = Ruling {
        transfers: vec![moving("d2", "ada", "nia", 1)],
        spare: false,
        spare_stands: false,
        ..quiet
    };
    assert_eq!(world.rule(), moved);

    // ada alone with 3 duties at 1 a lead: two leads are owed, and 3 asks for both.
    let asking = Ruling {
        transfers: vec![],
        ask: 2,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(2),
        bound: Some(3),
        marked: vec![],
    };
    let mut world = crowded(limit(3, 1, 2), 3);
    assert_eq!(world.rule(), asking);
    // Lowered to 2, the next evaluation asks for one, and no asked lead stands to mark.
    world.limit = Some(limit(2, 1, 2));
    let cut = Ruling {
        ask: 1,
        bound: Some(2),
        ..asking
    };
    assert_eq!(world.rule(), cut);
}

#[test]
fn a_leaving_lead_stays_leaving_over_its_own_moves_end_and_tell() {
    let leads = vec![named("ada", 1), asked(1, Some("nia"))];
    let duties = vec![duty("d1", 1, "ada", 1), duty("d2", 2, "nia", 2)];
    let mut world = World::new(Some(limit(2, 2, 2)), leads, duties);
    // Spare has held since 98: at 100 it has lasted 2 seconds, nia is leaving, and d2 moves to
    // ada, which has room for one.
    world.kept.spare_since = Some(at(98));
    let sent = Ruling {
        transfers: vec![moving("d2", "nia", "ada", 2)],
        ask: 0,
        retirements: vec![],
        spare: true,
        spare_stands: true,
        leaving: vec![1],
        waiting: Some(0),
        bound: Some(2),
        marked: vec![],
    };
    assert_eq!(world.rule(), sent);
    // The move's end is read and d2's tell is not: d2 counts at ada on its way, ada counts 2 of
    // 2, nia nothing, and spare still holds. nia stays leaving; the move names it, so it stays.
    (world.moves, world.now) = (vec![moving("d2", "nia", "ada", 2)], 101);
    let ended = Ruling {
        transfers: vec![],
        ..sent.clone()
    };
    assert_eq!(world.rule(), ended);
    // d2's tell reads `moving` at ada at version 3, its install not returned: the move stands
    // until it does and names nia as its source, so nia stays.
    world.duties[1] = in_move("d2", 2, "ada", 3);
    assert_eq!(world.rule(), ended);
    // d2's tell names ada, held at version 3, and the record settled the move: nothing names nia,
    // which retires.
    world.duties[1] = duty("d2", 2, "ada", 3);
    (world.moves, world.now) = (vec![], 102);
    let retired = Ruling {
        transfers: vec![],
        retirements: vec![1],
        spare_stands: false,
        ..sent
    };
    assert_eq!(world.rule(), retired);
}

#[test]
fn an_asked_lead_that_answers_behind_one_that_never_does_stays_on_room_no_transfer_uses() {
    let leads = vec![named("ada", 1), asked(1, None), asked(2, Some("nia"))];
    let duties = vec![duty("d1", 1, "ada", 1), duty("d2", 2, "nia", 2)];
    let world = World::new(Some(limit(3, 1, 0)), leads, duties);
    // nia, asked second, holds d2; ada, full at 1, is the one serving lead ahead of it, and lead 1
    // has not answered, so its room is no target: d2 does not fit, spare does not hold, and
    // neither asked lead leaves.
    let expected = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(0),
        bound: Some(3),
        marked: vec![],
    };
    assert_eq!(world.rule(), expected);
}

#[test]
fn answered_work_alone_ahead_keeps_no_empty_asked_lead_and_no_ask_follows_its_retirement() {
    let duties = vec![
        answered(duty("d1", 1, "ada", 1)),
        answered(duty("d2", 2, "ada", 1)),
    ];
    let leads = vec![named("ada", 1), asked(1, None)];
    let mut world = World::new(Some(limit(2, 1, 0)), leads, duties);
    // ada counts 2 against 1, both answered: work that ends at ada. Lead 1 holds nothing: spare
    // holds, lasts at a span of 0, and lead 1 retires.
    let retired = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![1],
        spare: true,
        spare_stands: false,
        leaving: vec![1],
        waiting: Some(0),
        bound: Some(2),
        marked: vec![],
    };
    assert_eq!(world.rule(), retired);
    // Behind the retirement no duty waits, so no lead is asked for; nor when d1 closes.
    let quiet = Ruling {
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        ..retired
    };
    world.leads.pop();
    assert_eq!(world.rule(), quiet);
    world.duties.remove(0);
    assert_eq!(world.rule(), quiet);
}

#[test]
fn an_independent_duty_beside_answered_work_keeps_the_asked_lead_it_needs() {
    let duties = vec![answered(duty("d1", 1, "ada", 1)), duty("d2", 2, "ada", 1)];
    let leads = vec![named("ada", 1), asked(1, None)];
    let mut world = World::new(Some(limit(2, 1, 0)), leads, duties);
    // Spare's second condition, point 26 on issue #73: ada counts 2 against 1, and d2 commentlint: allow(JUDGE)
    // may still move, so spare does not hold and lead 1 neither leaves nor retires. d2 waits, and
    // the room of lead 1, which has not answered, is credited: no further ask, at this task or
    // over a stretch with no outside event.
    let expected = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(1),
        bound: Some(2),
        marked: vec![],
    };
    for now in [100, 102, 104] {
        world.now = now;
        assert_eq!(world.rule(), expected, "at {now}");
    }
}

/// The same duty as its summary reads while its install has not returned: named at `holder` at
/// `version`, `moving`, and `may_move` false.
fn in_move(request: &str, accepted: u64, holder: &str, version: u64) -> Summary {
    let mut summary = duty(request, accepted, holder, version);
    (summary.state, summary.may_move) = ("moving".to_owned(), false);
    summary.work_state = Some(WorkState::Active);
    summary
}

#[test]
fn a_moving_summary_held_by_its_target_counts_once_there() {
    let leads = vec![named("ada", 1), asked(1, Some("nia"))];
    let duties = vec![
        duty("d1", 1, "ada", 1),
        duty("d2", 2, "ada", 1),
        duty("d3", 3, "ada", 1),
        in_move("d4", 4, "nia", 2),
    ];
    let mut world = World::new(Some(limit(3, 2, 2)), leads, duties);
    world.moves = vec![moving("d4", "ada", "nia", 1)];
    // d4 names nia above the version its move expects: it counts at nia alone, and the move no
    // more. ada counts 3 against 2, and its newest independent duty, d3, takes nia's one place
    // left. Spare: ada counts 3.
    let expected = Ruling {
        transfers: vec![moving("d3", "ada", "nia", 1)],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(0),
        bound: Some(3),
        marked: vec![],
    };
    assert_eq!(world.rule(), expected);
}

#[test]
fn a_last_asked_lead_whose_told_duty_is_moving_ahead_does_not_fit_with_its_second() {
    let leads = vec![named("ada", 1), asked(1, Some("nia"))];
    let duties = vec![in_move("d1", 1, "ada", 3), duty("d2", 2, "nia", 2)];
    let mut world = World::new(Some(limit(2, 1, 0)), leads, duties);
    world.moves = vec![moving("d1", "nia", "ada", 2)];
    // d1 stands at ada, moving: ada counts 1 of 1 and has no room for d2, so spare does not
    // hold. No lead is above its limit: no ask, and no retirement.
    let expected = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(0),
        bound: Some(2),
        marked: vec![],
    };
    assert_eq!(world.rule(), expected);
}

#[test]
fn with_a_successor_on_the_record_no_duty_moves_twice_over_a_stretch() {
    let leads = vec![named("ada", 1), named("lin", 2), asked(1, Some("nia"))];
    let duties = vec![
        duty("d1", 1, "ada", 1),
        duty("d2", 2, "ada", 1),
        duty("d3", 3, "ada", 1),
        duty("d4", 4, "lin", 2),
    ];
    let mut world = World::new(Some(limit(3, 2, 2)), leads, duties);
    // ada counts 3 against 2; d3 waits and takes lin, its successor and the first lead with room.
    let sent = Ruling {
        transfers: vec![moving("d3", "ada", "lin", 1)],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(0),
        bound: Some(3),
        marked: vec![],
    };
    assert_eq!(world.rule(), sent);
    // The move's end, then d3's tell at lin with the move settled: ada and lin count 2 each and
    // nia nothing, so spare holds from 101 and nothing moves.
    let spare = Ruling {
        transfers: vec![],
        spare: true,
        spare_stands: true,
        ..sent.clone()
    };
    (world.moves, world.now) = (vec![moving("d3", "ada", "lin", 1)], 101);
    assert_eq!(world.rule(), spare);
    world.duties[2] = duty("d3", 3, "lin", 2);
    world.moves = vec![];
    assert_eq!(world.rule(), spare);
    // At 103 spare has lasted 2 seconds: nia, holding nothing, leaves and retires, and d3 does
    // not move again.
    (world.kept.spare_since, world.now) = (Some(at(101)), 103);
    let retired = Ruling {
        retirements: vec![1],
        spare_stands: false,
        leaving: vec![1],
        ..spare
    };
    assert_eq!(world.rule(), retired);
}

#[test]
fn a_lead_a_lowered_bound_makes_leave_waits_with_its_duty_where_no_lead_has_room() {
    let leads = vec![
        named("ada", 1),
        asked(1, Some("nia")),
        asked(2, Some("noor")),
    ];
    let duties = vec![
        duty("d1", 1, "ada", 1),
        duty("d2", 2, "nia", 2),
        duty("d3", 3, "noor", 2),
    ];
    let mut world = World::new(Some(limit(2, 1, 2)), leads, duties);
    world.kept = kept(3);
    // `leads_at_most` fell from 3 to 2: noor, third in joining order, is marked and leaving with
    // no span. Its d3 waits, and ada and nia are full: no transfer, and no ask while 3 leads stand
    // against 2. Spare: d3 does not fit the room ahead, which is none.
    let expected = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![2],
        waiting: Some(1),
        bound: Some(2),
        marked: vec![2],
    };
    assert_eq!(world.rule(), expected);
    // Lowered to 1, nia is marked too. It holds nothing here, and another key's duty names it, so
    // it stays; leaving, it is no target and its room is no serving lead's: d3 still waits, and
    // spare stays false.
    world.limit = Some(limit(1, 1, 2));
    world.duties.remove(1);
    world.others = vec!["nia".to_owned()];
    let both = Ruling {
        leaving: vec![1, 2],
        bound: Some(1),
        marked: vec![1, 2],
        ..expected
    };
    assert_eq!(world.rule(), both);
}

#[test]
fn a_factory_lead_that_joins_past_the_bound_makes_no_lead_leave_and_bars_the_ask() {
    let leads = vec![named("ada", 1), asked(1, Some("nia")), named("lin", 5)];
    let duties = vec![
        duty("d1", 1, "ada", 1),
        duty("d2", 2, "nia", 2),
        duty("d3", 3, "lin", 2),
        duty("d4", 4, "ada", 1),
    ];
    let world = World::new(Some(limit(2, 1, 2)), leads, duties);
    // lin, a holder that a handoff named, joins ahead of nia in joining order and takes the key
    // to 3 leads against 2, the bound the rule last used: no mark, so nia does not leave. ada
    // counts 2 against 1 and d4 waits beside no room; asks stay barred above the bound.
    let expected = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(1),
        bound: Some(2),
        marked: vec![],
    };
    assert_eq!(world.rule(), expected);
}

#[test]
fn a_lowered_bound_marks_the_last_asked_lead_through_a_break_in_spare_until_it_is_inside() {
    let leads = vec![
        named("ada", 1),
        asked(1, Some("nia")),
        asked(2, Some("noor")),
    ];
    let duties = vec![duty("d1", 1, "ada", 1), duty("d2", 2, "noor", 2)];
    let mut world = World::new(Some(limit(2, 2, 2)), leads, duties);
    world.kept = kept(3);
    // Lowered from 3 to 2: noor is marked and leaving with no span, and d2 goes to ada, the
    // first lead with room. Spare holds and starts at this task.
    let lowered = Ruling {
        transfers: vec![moving("d2", "noor", "ada", 2)],
        ask: 0,
        retirements: vec![],
        spare: true,
        spare_stands: true,
        leaving: vec![2],
        waiting: Some(0),
        bound: Some(2),
        marked: vec![2],
    };
    assert_eq!(world.rule(), lowered);
    // ada accepts d3 and d4 ahead of d2's landing and counts 4 against 2: spare breaks, and the
    // mark stands. ada's newest two go to nia; the move names noor, which stays.
    world.kept = Kept {
        spare_since: Some(at(100)),
        bound: Some(2),
        marked: vec![2],
    };
    world.moves = vec![moving("d2", "noor", "ada", 2)];
    world
        .duties
        .extend([duty("d3", 3, "ada", 1), duty("d4", 4, "ada", 1)]);
    world.now = 101;
    let broken = Ruling {
        transfers: vec![moving("d3", "ada", "nia", 1), moving("d4", "ada", "nia", 1)],
        spare: false,
        spare_stands: false,
        ..lowered.clone()
    };
    assert_eq!(world.rule(), broken);
    // With nia gone, noor stands second, inside the bound: the mark clears ahead of the ruling.
    let leads = vec![named("ada", 1), asked(2, Some("noor"))];
    let duties = vec![duty("d1", 1, "ada", 1), duty("d2", 2, "noor", 2)];
    let mut world = World::new(Some(limit(2, 2, 2)), leads, duties);
    world.kept.marked = vec![2];
    let inside = Ruling {
        transfers: vec![],
        leaving: vec![],
        marked: vec![],
        ..lowered
    };
    assert_eq!(world.rule(), inside);
}

#[test]
fn a_duty_handed_back_to_its_moves_source_counts_there_and_nothing_moves_onto_it() {
    let leads = vec![named("ada", 1), asked(1, Some("nia"))];
    // d1 landed at nia at version 2, and its own deadline handed it back to ada, its successor,
    // at version 3, while the move still stands.
    let duties = vec![answered(duty("d1", 1, "ada", 3)), duty("d2", 2, "nia", 2)];
    let mut world = World::new(Some(limit(2, 1, 0)), leads, duties);
    world.moves = vec![moving("d1", "ada", "nia", 1)];
    // d1 names ada at a version the move does not expect: it counts at ada alone. ada and nia
    // count 1 each against 1: nothing moves. Spare: d2 does not fit ada's room, which is none.
    let expected = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(0),
        bound: Some(2),
        marked: vec![],
    };
    assert_eq!(world.rule(), expected);
    // The record settles the move, since d1 names another holder than nia above version 1: the
    // next task rules the same, with no outside event and no duty moved.
    world.moves = vec![];
    assert_eq!(world.rule(), expected);
}

#[test]
fn a_move_passed_by_a_handoff_holds_its_target_until_the_record_settles_it() {
    let leads = vec![named("ada", 1), named("lin", 2), asked(1, Some("nia"))];
    // d1 was on its way from ada to nia when its own deadline handed it to lin at version 2.
    let duties = vec![answered(duty("d1", 1, "lin", 2)), duty("d2", 2, "ada", 1)];
    let mut world = World::new(Some(limit(3, 1, 0)), leads, duties);
    world.moves = vec![moving("d1", "ada", "nia", 1)];
    // ada and lin count 1 each and nia nothing: spare holds and lasts, and nia is leaving; the
    // move names nia, so it stays.
    let held = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![],
        spare: true,
        spare_stands: true,
        leaving: vec![1],
        waiting: Some(0),
        bound: Some(3),
        marked: vec![],
    };
    assert_eq!(world.rule(), held);
    // Settled, the move names nia no more, and nia retires by the gate.
    world.moves = vec![];
    let retired = Ruling {
        retirements: vec![1],
        spare_stands: false,
        ..held
    };
    assert_eq!(world.rule(), retired);
}

#[test]
fn a_name_that_holds_another_keys_duty_does_not_retire_and_holds_room_in_this_key() {
    let leads = vec![named("ada", 1), asked(1, Some("sam"))];
    let mut world = World::new(Some(limit(2, 1, 0)), leads, vec![duty("d1", 1, "ada", 1)]);
    // sam, asked here, holds a duty of another key. Here it holds nothing: spare holds and
    // lasts, and sam is leaving, but the gate reads the other key's name and holds it.
    world.others = vec!["sam".to_owned()];
    let held = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![],
        spare: true,
        spare_stands: true,
        leaving: vec![1],
        waiting: Some(0),
        bound: Some(2),
        marked: vec![],
    };
    assert_eq!(world.rule(), held);
    // Once the other key's duty closes, sam retires.
    world.others = vec![];
    let retired = Ruling {
        retirements: vec![1],
        spare_stands: false,
        ..held.clone()
    };
    assert_eq!(world.rule(), retired);
    // `held_at_most` binds sam inside this key alone: ada's second duty moves to it.
    world.others = vec!["sam".to_owned()];
    world.duties.push(duty("d2", 2, "ada", 1));
    let moved = Ruling {
        transfers: vec![moving("d2", "ada", "sam", 1)],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        ..held
    };
    assert_eq!(world.rule(), moved);
}

#[test]
fn a_key_with_no_limit_gets_no_transfer_or_ask_and_its_asked_leads_retire_by_the_gate_alone() {
    let leads = vec![named("ada", 1), asked(1, None), asked(2, Some("nia"))];
    let duties = vec![
        duty("d1", 1, "ada", 1),
        duty("d2", 2, "nia", 2),
        duty("d3", 3, "ada", 1),
    ];
    let mut world = World::new(None, leads, duties);
    world.kept = kept(2);
    // The entry was removed: both asked leads leave, lead 1 retires at once, and nia, which d2
    // names, stays. When the key has no limit, an asked lead of the key preserves its last bound.
    let expected = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![1],
        spare: false,
        spare_stands: false,
        leaving: vec![1, 2],
        waiting: None,
        bound: Some(2),
        marked: vec![],
    };
    assert_eq!(world.rule(), expected);
    // Once d2 names ada, nia retires too, the last asked first.
    world.duties[1] = duty("d2", 2, "ada", 3);
    let both = Ruling {
        retirements: vec![2, 1],
        ..expected
    };
    assert_eq!(world.rule(), both);
}

#[test]
fn a_removed_and_restored_entry_keeps_the_bound_last_used_and_the_marks_across_the_gap() {
    let leads = vec![
        named("ada", 1),
        asked(1, Some("nia")),
        asked(2, Some("noor")),
    ];
    let duties = vec![
        answered(duty("d1", 1, "ada", 1)),
        answered(duty("d2", 2, "nia", 2)),
        answered(duty("d3", 3, "noor", 2)),
    ];
    // The kept mark stands for a lowering from 3 to 2 that marked noor, the holder of d3. The
    // entry is removed: both asked leads leave, d2 and d3 hold them, and the bound and the mark
    // carry over.
    let mut gap = World::new(None, leads.clone(), duties.clone());
    gap.kept = Kept {
        spare_since: None,
        bound: Some(2),
        marked: vec![2],
    };
    let removed = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![1, 2],
        waiting: None,
        bound: Some(2),
        marked: vec![2],
    };
    assert_eq!(gap.rule(), removed);
    // Restoring the entry at the retained bound of 2 preserves the mark on noor, the third lead
    // in joining order.
    let mut back = World::new(Some(limit(2, 1, 2)), leads, duties);
    back.kept = Kept {
        spare_since: None,
        bound: removed.bound,
        marked: removed.marked.clone(),
    };
    let restored = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![2],
        waiting: Some(0),
        bound: Some(2),
        marked: vec![2],
    };
    assert_eq!(back.rule(), restored);
    // Restoring the entry from the pre-removal bound and mark yields the same ruling.
    back.kept = gap.kept.clone();
    assert_eq!(back.rule(), restored);
    // Kept at 3 with no mark, the gap carries 3, and the return at 2 marks noor as a lowering.
    gap.kept = kept(3);
    let carried = gap.rule();
    back.kept = Kept {
        bound: carried.bound,
        marked: carried.marked,
        ..Kept::default()
    };
    assert_eq!(back.kept.bound, Some(3));
    assert_eq!(back.rule(), restored);
    back.kept = kept(3);
    assert_eq!(back.rule(), restored);
    // When the entry is absent and the key has neither asked leads nor open duties, the ruling
    // clears the retained bound.
    let empty = World {
        kept: kept(3),
        ..World::new(None, vec![], vec![])
    };
    assert_eq!(empty.rule().bound, None);
}

#[test]
fn a_factory_lead_whose_name_a_transfer_refuses_gives_no_room_to_placement_or_the_fit() {
    // The rule takes a holder's name of 201 bytes as it stands; the holders file's rules and a
    // request's refuse one above 200 bytes, and a transfer refuses it as a target.
    let long = "x".repeat(201);
    let leads = vec![named("ada", 1), named(&long, 2), named("lin", 3)];
    let duties = vec![
        duty("d1", 1, "ada", 1),
        duty("d2", 2, "ada", 1),
        duty("d3", 3, "ada", 1),
        duty("d4", 4, &long, 1),
        duty("d5", 5, "lin", 1),
    ];
    let mut world = World::new(Some(limit(3, 2, 2)), leads, duties);
    // ada counts 3 against 2: its newest, d3, goes to lin, the first lead a transfer can name.
    let to_lin = Ruling {
        transfers: vec![moving("d3", "ada", "lin", 1)],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(0),
        bound: Some(3),
        marked: vec![],
    };
    assert_eq!(world.rule(), to_lin);
    // After lin and d5 leave, d3 waits for a target a transfer can name, so the ruling asks for
    // one lead.
    world.leads.pop();
    world.duties.pop();
    let asks = Ruling {
        transfers: vec![],
        ask: 1,
        waiting: Some(1),
        ..to_lin.clone()
    };
    assert_eq!(world.rule(), asks);
    // ada is full, and only the long name has room for the asked lead nia's d6: spare is false.
    let leads = vec![named("ada", 1), named(&long, 2), asked(1, Some("nia"))];
    let duties = vec![
        duty("d1", 1, "ada", 1),
        duty("d2", 2, "ada", 1),
        duty("d4", 4, &long, 1),
        duty("d6", 6, "nia", 2),
    ];
    let fit = World::new(Some(limit(3, 2, 2)), leads, duties);
    let held = Ruling {
        transfers: vec![],
        ..to_lin
    };
    assert_eq!(fit.rule(), held);
}

#[test]
fn a_lead_a_lowered_bound_marks_retires_at_the_first_ruling_whatever_the_span() {
    let world = {
        let leads = vec![named("ada", 1), asked(1, None)];
        let mut world = World::new(Some(limit(1, 1, 2)), leads, vec![duty("d1", 1, "ada", 1)]);
        world.kept = kept(2);
        world
    };
    // Lowered from 2 to 1, lead 1 is marked and passes the gate: it retires in this ruling,
    // though spare, which holds, starts here and its span is 2 seconds.
    let expected = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![1],
        spare: true,
        spare_stands: false,
        leaving: vec![1],
        waiting: Some(0),
        bound: Some(1),
        marked: vec![1],
    };
    assert_eq!(world.rule(), expected);
    // Lowered from 3 to 1 over two asked leads, neither answered: both are marked and pass the
    // gate, and both retire in this ruling, the last asked first.
    let leads = vec![named("ada", 1), asked(1, None), asked(2, None)];
    let mut world = World::new(Some(limit(1, 1, 2)), leads, vec![duty("d1", 1, "ada", 1)]);
    world.kept = kept(3);
    let both = Ruling {
        retirements: vec![2, 1],
        leaving: vec![1, 2],
        marked: vec![1, 2],
        ..expected
    };
    assert_eq!(world.rule(), both);
}

#[test]
fn a_retirement_by_spare_waits_for_its_span_from_the_first_spare_task() {
    let leads = vec![named("ada", 1), asked(1, Some("nia"))];
    let mut world = World::new(Some(limit(2, 2, 2)), leads, vec![duty("d1", 1, "ada", 1)]);
    let waiting = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![],
        spare: true,
        spare_stands: true,
        leaving: vec![],
        waiting: Some(0),
        bound: Some(2),
        marked: vec![],
    };
    // The first spare task, and one second behind a spare moment at 99: not lasted.
    assert_eq!(world.rule(), waiting);
    world.kept.spare_since = Some(at(99));
    assert_eq!(world.rule(), waiting);
    // Two seconds behind it, nia is leaving and, holding nothing, retires.
    world.now = 101;
    let retired = Ruling {
        retirements: vec![1],
        spare_stands: false,
        leaving: vec![1],
        ..waiting.clone()
    };
    assert_eq!(world.rule(), retired);
    // A span that takes the moment past what a moment holds is one no task reaches: 100 years,
    // the longest the limits' file takes, from the latest moment there is.
    let late = UNIX_EPOCH + Duration::from_secs(i64::MAX as u64);
    world.kept.spare_since = Some(late);
    world.limit = Some(limit(2, 2, 3_153_600_000));
    let rule_late = rule(
        world.limit.as_ref(),
        &world.leads,
        &world.duties,
        &world.moves,
        &world.kept,
        &world.others,
        late,
    );
    assert_eq!(rule_late, waiting);
}

#[test]
fn the_largest_limits_a_file_takes_count_rooms_and_credits_without_overflow() {
    let leads = vec![
        named("ada", 1),
        asked(1, None),
        asked(2, None),
        asked(3, Some("nia")),
        asked(4, Some("noor")),
    ];
    let duties = vec![duty("d1", 1, "ada", 1), duty("d2", 2, "noor", 2)];
    let world = World::new(Some(limit(u64::MAX, u64::MAX, 0)), leads, duties);
    // The room ahead of noor, ada's and nia's, passes what a count holds and still fits noor's
    // one duty: spare holds and lasts. The gate lets leads 1, 2 and 3 go, and nia, the last asked
    // of them, retires, while d2 stays at noor and still fits. The credit of two asked leads that
    // have not answered passes what a count holds too, and no lead is asked for.
    let expected = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![3],
        spare: true,
        spare_stands: true,
        leaving: vec![3],
        waiting: Some(0),
        bound: Some(u64::MAX),
        marked: vec![],
    };
    assert_eq!(world.rule(), expected);
}

#[test]
fn spare_retires_the_last_asked_lead_the_gate_lets_go_and_moves_no_duty() {
    let leads = vec![
        named("ada", 1),
        asked(1, Some("nia")),
        asked(2, Some("noor")),
        asked(3, Some("pim")),
    ];
    let duties = vec![duty("d1", 1, "ada", 1), answered(duty("d2", 2, "pim", 2))];
    let world = World::new(Some(limit(4, 2, 0)), leads, duties);
    // pim's one duty fits the room ahead: spare holds and, at a span of 0, has lasted. A duty names
    // pim, and nothing names nia or noor: noor, the last asked of the two, retires. Behind it pim's
    // duty still fits.
    let expected = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![2],
        spare: true,
        spare_stands: true,
        leaving: vec![2],
        waiting: Some(0),
        bound: Some(4),
        marked: vec![],
    };
    assert_eq!(world.rule(), expected);

    // noor's one duty may move and fits ada's room, and it stays: nia, whom nothing names, retires.
    // Behind nia noor's duty still fits at ada.
    let leads = vec![
        named("ada", 1),
        asked(1, Some("nia")),
        asked(2, Some("noor")),
    ];
    let duties = vec![duty("d1", 1, "ada", 1), duty("d2", 2, "noor", 2)];
    let world = World::new(Some(limit(3, 2, 0)), leads, duties);
    let expected = Ruling {
        retirements: vec![1],
        leaving: vec![1],
        bound: Some(3),
        ..expected
    };
    assert_eq!(world.rule(), expected);

    // The same where lead 1 has not answered: it has no name, so nothing names it, and the gate
    // lets it go ahead of noor, whose duty stays. Its room was no part of the fit.
    let leads = vec![named("ada", 1), asked(1, None), asked(2, Some("noor"))];
    let duties = vec![duty("d1", 1, "ada", 1), duty("d2", 2, "noor", 2)];
    let world = World::new(Some(limit(3, 2, 0)), leads, duties);
    assert_eq!(world.rule(), expected);
}

/// A key whose last asked lead, pim, holds d3, and whose earlier two, nia and noor, hold no duty of
/// it; ada holds d1. A span of 0, `held_at_most` 2.
fn two_empty_leads_ahead() -> World {
    let leads = vec![
        named("ada", 1),
        asked(1, Some("nia")),
        asked(2, Some("noor")),
        asked(3, Some("pim")),
    ];
    let duties = vec![duty("d1", 1, "ada", 1), duty("d3", 3, "pim", 2)];
    World::new(Some(limit(4, 2, 0)), leads, duties)
}

/// The ruling there where another key's duty or an unsettled move names noor. pim's d3 fits nia's
/// two places: spare holds and has lasted. The gate holds pim and noor and lets nia go, whom
/// nothing names: nia retires, and d3 stays at pim. Behind nia d3 still fits, at ada or at noor.
fn nia_goes() -> Ruling {
    Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![1],
        spare: true,
        spare_stands: true,
        leaving: vec![1],
        waiting: Some(0),
        bound: Some(4),
        marked: vec![],
    }
}

#[test]
fn spare_names_no_empty_lead_that_another_keys_duty_names() {
    let mut world = two_empty_leads_ahead();
    world.others = vec!["noor".to_owned()];
    assert_eq!(world.rule(), nia_goes());
}

#[test]
fn spare_names_no_empty_lead_that_an_unsettled_move_names() {
    // d2 left noor for ada, where its install has not returned: the move names noor as its source,
    // and noor counts nothing.
    let mut left = two_empty_leads_ahead();
    left.duties.push(in_move("d2", 2, "ada", 3));
    left.moves = vec![moving("d2", "noor", "ada", 2)];
    assert_eq!(left.rule(), nia_goes());
    // d2 is on its way from ada to noor, which no summary names yet.
    let mut coming = two_empty_leads_ahead();
    coming.duties.push(duty("d2", 2, "ada", 1));
    coming.moves = vec![moving("d2", "ada", "noor", 1)];
    assert_eq!(coming.rule(), nia_goes());
}

#[test]
fn the_place_beside_a_move_to_a_factory_lead_with_no_duty_counts_for_the_fit() {
    let leads = vec![named("ada", 1), named("lin", 2), asked(1, Some("nia"))];
    let duties = vec![
        duty("d1", 1, "ada", 1),
        duty("d2", 2, "ada", 1),
        duty("d3", 3, "ada", 1),
        duty("d4", 4, "nia", 2),
    ];
    let mut world = World::new(Some(limit(3, 2, 0)), leads, duties);
    world.moves = vec![moving("d3", "ada", "lin", 1)];
    // ada counts d1 and d2, 2 of 2. lin holds no duty, and d3's move names it as its target: by
    // point 37 it stands behind that move's end, so its one place beside d3's counts, and nia's d4
    // fits there. Spare holds and has lasted; d4 names nia, the one asked lead, which leaves, and
    // d4 goes to lin. Behind that nia counts nothing, which fits.
    let expected = Ruling {
        transfers: vec![moving("d4", "nia", "lin", 2)],
        ask: 0,
        retirements: vec![],
        spare: true,
        spare_stands: true,
        leaving: vec![1],
        waiting: Some(0),
        bound: Some(3),
        marked: vec![],
    };
    assert_eq!(world.rule(), expected);
}

#[test]
fn the_fit_reads_a_move_at_a_factory_lead_only_while_its_duty_names_the_source_at_its_version() {
    // d1 landed at nia at version 2, and its own deadline handed it back to ada at version 3,
    // while its move from ada still stands.
    let leads = vec![named("ada", 1), asked(1, Some("nia"))];
    let duties = vec![answered(duty("d1", 1, "ada", 3)), duty("d2", 2, "nia", 2)];
    let mut world = World::new(Some(limit(2, 2, 0)), leads, duties);
    world.moves = vec![moving("d1", "ada", "nia", 1)];
    // The move expects version 1 and d1 names ada at 3: it takes d1 off ada no more, so by point
    // 37 a duty stays at ada and the place beside it counts. nia's d2 fits there: spare holds and
    // has lasted. d2 and the move name nia, the one asked lead, which leaves, and d2 goes to ada.
    let expected = Ruling {
        transfers: vec![moving("d2", "nia", "ada", 2)],
        ask: 0,
        retirements: vec![],
        spare: true,
        spare_stands: true,
        leaving: vec![1],
        waiting: Some(0),
        bound: Some(2),
        marked: vec![],
    };
    assert_eq!(world.rule(), expected);

    // d1 was on its way from ada to lin when another transfer took it to nia at version 2, where
    // its answer counted. No summary names lin, and the move that names it as its target counts
    // toward it no more: lin stands on the record until the move settles, and by point 37 its one
    // place is no part of the fit. ada is full, so d1 fits nowhere and spare does not hold.
    let leads = vec![named("ada", 1), named("lin", 2), asked(1, Some("nia"))];
    let duties = vec![duty("d2", 2, "ada", 1), answered(duty("d1", 1, "nia", 2))];
    let mut world = World::new(Some(limit(3, 1, 0)), leads, duties);
    world.moves = vec![moving("d1", "ada", "lin", 1)];
    let expected = Ruling {
        transfers: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        bound: Some(3),
        ..expected
    };
    assert_eq!(world.rule(), expected);
}

#[test]
fn the_places_at_a_factory_lead_whose_last_duty_moves_away_count_for_placement_and_the_ask() {
    let leads = vec![named("ada", 1), named("lin", 2), asked(1, Some("nia"))];
    let duties = vec![
        duty("d1", 1, "ada", 1),
        duty("d2", 2, "lin", 1),
        duty("d3", 3, "lin", 1),
        duty("d4", 4, "lin", 1),
    ];
    let mut world = World::new(Some(limit(4, 2, 0)), leads, duties);
    world.moves = vec![moving("d1", "ada", "nia", 1)];
    // d1, ada's last duty, is on its way to nia: ada counts nothing, and by point 37 its room is no
    // part of spare's fit. Placement and the ask's credit do not read that predicate. lin counts 3
    // against 2, and its newest, d4, takes ada's free place, ahead of nia's. Spare: lin counts 3.
    let expected = Ruling {
        transfers: vec![moving("d4", "lin", "ada", 1)],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(0),
        bound: Some(4),
        marked: vec![],
    };
    assert_eq!(world.rule(), expected);

    // At `held_at_most` 1 and with no d4, lin counts 2 against 1 and d3 waits: ada's one place is
    // d1's until the move lands, and nia's is the move's. The ask credits the place that d1 is
    // leaving, so no lead is asked for, though the budget has one.
    world.limit = Some(limit(4, 1, 0));
    world.duties.pop();
    let expected = Ruling {
        transfers: vec![],
        waiting: Some(1),
        ..expected
    };
    assert_eq!(world.rule(), expected);
}

/// A key whose `leads_at_most` fell from 3 to 2, which marks noor, lead 2: ada holds a duty, so
/// two leads stand ahead of noor. A span of 0, `held_at_most` 2.
fn lowered_to_two(duties: Vec<Summary>) -> World {
    let leads = vec![
        named("ada", 1),
        asked(1, Some("nia")),
        asked(2, Some("noor")),
    ];
    let mut world = World::new(Some(limit(2, 2, 0)), leads, duties);
    world.kept = kept(3);
    world
}

#[test]
fn a_marked_lead_retires_by_its_mark_beside_the_one_spare_names() {
    let mut duties = vec![
        duty("d1", 1, "ada", 1),
        duty("d2", 2, "ada", 1),
        duty("d3", 3, "noor", 2),
    ];
    // noor's one duty fits nia's room, so spare holds and has lasted. noor is marked and no
    // candidate; nia is, and nothing names nia: it retires and takes no duty. d3 waits, since ada
    // is full and nia leaves, and the budget of 2 with 3 leads on record bars the ask. Behind nia
    // d3 fits nowhere, so no moment of spare stands.
    let expected = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![1],
        spare: true,
        spare_stands: false,
        leaving: vec![1, 2],
        waiting: Some(1),
        bound: Some(2),
        marked: vec![2],
    };
    assert_eq!(lowered_to_two(duties.clone()).rule(), expected);

    // With no duty at noor both go in one ruling, noor by its mark and nia for spare, and no asked
    // lead is left for spare to hold for.
    duties.pop();
    let expected = Ruling {
        retirements: vec![2, 1],
        waiting: Some(0),
        ..expected
    };
    assert_eq!(lowered_to_two(duties).rule(), expected);
}

#[test]
fn spare_names_no_lead_where_the_last_asked_one_is_marked_and_the_gate_holds_the_others() {
    let duties = vec![
        duty("d1", 1, "ada", 1),
        duty("d2", 2, "nia", 2),
        duty("d3", 3, "nia", 2),
    ];
    // noor holds nothing, which fits: spare holds and has lasted. Two duties name nia, the one
    // candidate, and noor, the last asked lead, is marked: noor retires by its mark, and nia serves
    // on with both duties, though ada has room for one. Behind noor nia is the last asked lead, and
    // its two duties do not fit that room.
    let expected = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![2],
        spare: true,
        spare_stands: false,
        leaving: vec![2],
        waiting: Some(0),
        bound: Some(2),
        marked: vec![2],
    };
    assert_eq!(lowered_to_two(duties).rule(), expected);
}

#[test]
fn a_successor_later_in_joining_order_is_tried_in_its_place_not_first() {
    let leads = vec![named("ada", 1), named("lin", 2), asked(1, Some("nia"))];
    let mut d3 = duty("d3", 3, "ada", 1);
    d3.successor = Some("nia".to_owned());
    let duties = vec![
        duty("d1", 1, "ada", 1),
        duty("d2", 2, "ada", 1),
        d3,
        duty("d4", 4, "lin", 2),
    ];
    let world = World::new(Some(limit(3, 2, 2)), leads, duties);
    // d3 waits; its successor nia has room for two, but lin, ahead of it in joining order, has
    // room for one and takes d3. Spare: ada counts 3 against 2.
    let expected = Ruling {
        transfers: vec![moving("d3", "ada", "lin", 1)],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(0),
        bound: Some(3),
        marked: vec![],
    };
    assert_eq!(world.rule(), expected);
}

#[test]
fn the_leads_the_factory_named_join_by_the_moment_first_read_not_by_name() {
    let leads = vec![named("lin", 1), named("ada", 2), asked(1, Some("nia"))];
    let duties = vec![
        duty("d1", 1, "lin", 1),
        duty("d2", 2, "ada", 1),
        duty("d3", 3, "nia", 2),
        duty("d4", 4, "nia", 2),
        duty("d5", 5, "nia", 2),
    ];
    let world = World::new(Some(limit(3, 2, 2)), leads, duties);
    // nia counts 3 against 2 and its newest, d5, waits. lin was read first, so it stands ahead of
    // ada in joining order, and both have room for one: d5 takes lin. Spare: nia's 3 duties do
    // not fit the 2 places ahead.
    let expected = Ruling {
        transfers: vec![moving("d5", "nia", "lin", 2)],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(0),
        bound: Some(3),
        marked: vec![],
    };
    assert_eq!(world.rule(), expected);
}

#[test]
fn the_key_s_waiting_duties_are_placed_oldest_accepted_first_whatever_their_ids() {
    let leads = vec![named("ada", 1), named("lin", 2), asked(1, Some("nia"))];
    let duties = vec![
        duty("d3", 1, "ada", 1),
        duty("d2", 3, "ada", 1),
        duty("d4", 2, "lin", 2),
        duty("d1", 4, "lin", 2),
    ];
    let world = World::new(Some(limit(3, 1, 2)), leads, duties);
    // ada and lin count 2 against 1 each: ada's newest, d2 (accepted at 3), and lin's, d1
    // (accepted at 4), wait. d2 is the older and takes nia's one place; d1 finds none. No ask
    // with 3 leads against 3. Spare: ada counts 2.
    let expected = Ruling {
        transfers: vec![moving("d2", "ada", "nia", 1)],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(1),
        bound: Some(3),
        marked: vec![],
    };
    assert_eq!(world.rule(), expected);
    // Accepted at one moment, lin's newest, d1, goes ahead of ada's, d2, by its id, though lin
    // joins behind ada: d1 takes nia's place and d2 finds none.
    let leads = vec![named("ada", 1), named("lin", 2), asked(1, Some("nia"))];
    let duties = vec![
        duty("d3", 1, "ada", 1),
        duty("d2", 3, "ada", 1),
        duty("d4", 2, "lin", 2),
        duty("d1", 3, "lin", 2),
    ];
    let world = World::new(Some(limit(3, 1, 2)), leads, duties);
    let by_id = Ruling {
        transfers: vec![moving("d1", "lin", "nia", 2)],
        ..expected
    };
    assert_eq!(world.rule(), by_id);
}

#[test]
fn a_moving_duty_with_no_move_of_the_allocation_is_no_work_that_stays_ahead() {
    let leads = vec![named("ada", 1), asked(1, Some("nia"))];
    // d2's own deadline handed it to ada, its successor, whose install has not returned: it reads
    // `moving` at ada, and no move of the allocation names it.
    let mut d2 = in_move("d2", 2, "ada", 2);
    (d2.cause, d2.successor) = (Some("deadline".to_owned()), Some("ada".to_owned()));
    let duties = vec![answered(duty("d1", 1, "ada", 1)), d2];
    let world = World::new(Some(limit(2, 1, 0)), leads, duties);
    // ada counts 2 against 1, and d2 is not `held`: not all ada counts stays there, so spare does
    // not hold and nia, empty, neither leaves nor retires. Neither duty may move.
    let expected = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(0),
        bound: Some(2),
        marked: vec![],
    };
    assert_eq!(world.rule(), expected);
}

#[test]
fn answered_work_whose_move_is_unsettled_is_no_work_that_stays_ahead() {
    let leads = vec![named("ada", 1), asked(1, Some("nia"))];
    // d1 landed at nia, and its own deadline handed it back to ada at version 3; its move stands
    // until the record settles it. d2 has answered.
    let duties = vec![
        answered(duty("d1", 1, "ada", 3)),
        answered(duty("d2", 2, "ada", 1)),
    ];
    let mut world = World::new(Some(limit(2, 1, 0)), leads, duties);
    world.moves = vec![moving("d1", "ada", "nia", 1)];
    // ada counts 2 against 1, and a move of d1 is unsettled: not all that ada counts stays there,
    // so spare does not hold and nia neither leaves nor retires.
    let unsettled = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(0),
        bound: Some(2),
        marked: vec![],
    };
    assert_eq!(world.rule(), unsettled);
    // Settled, all that ada counts stays there: spare holds and lasts at a span of 0, and nia,
    // which holds nothing, retires.
    world.moves = vec![];
    let settled = Ruling {
        retirements: vec![1],
        spare: true,
        spare_stands: false,
        leaving: vec![1],
        ..unsettled
    };
    assert_eq!(world.rule(), settled);
}

#[test]
fn a_lead_of_the_factory_that_only_a_move_names_stands_and_takes_the_next_duty() {
    let leads = vec![named("ada", 1), named("lin", 2)];
    let duties = vec![
        duty("d1", 1, "ada", 1),
        duty("d2", 2, "ada", 1),
        duty("d3", 3, "ada", 1),
        duty("d4", 4, "lin", 1),
    ];
    let mut world = World::new(Some(limit(3, 2, 0)), leads, duties);
    let quiet = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(0),
        bound: Some(3),
        marked: vec![],
    };
    // ada counts 3 against 2, and its newest, d3, takes lin's one place. No lead is asked for, so
    // spare does not hold.
    let first = Ruling {
        transfers: vec![moving("d3", "ada", "lin", 1)],
        ..quiet.clone()
    };
    assert_eq!(world.rule(), first);
    // d4 closes and ada accepts d5 while d3 is on its way. No summary names lin and the move
    // does, so lin stands: it holds nothing, and one of its two places is d3's. ada counts d1, d2
    // and d5, and d5 takes lin's other place: no lead is asked for.
    world.moves = vec![moving("d3", "ada", "lin", 1)];
    world.duties[3] = duty("d5", 5, "ada", 1);
    world.now = 101;
    let second = Ruling {
        transfers: vec![moving("d5", "ada", "lin", 1)],
        ..quiet.clone()
    };
    assert_eq!(world.rule(), second);
    // d3's move ends and its tell is read, then d5's: ada and lin count 2 each at both tasks.
    // Nothing moves, no lead was asked for and none retires.
    world.duties[2] = duty("d3", 3, "lin", 2);
    world.moves = vec![moving("d5", "ada", "lin", 1)];
    world.now = 102;
    assert_eq!(world.rule(), quiet);
    world.duties[3] = duty("d5", 5, "lin", 2);
    world.moves = vec![];
    world.now = 103;
    assert_eq!(world.rule(), quiet);
}

#[test]
fn a_move_that_lands_late_at_a_lead_only_it_names_moves_no_duty_twice() {
    // lin's last held duty has closed, and d4's move to it has no outcome yet: only the move names
    // lin, which stands with one place beside d4's.
    let leads = vec![named("ada", 1), named("lin", 2)];
    let duties = vec![
        duty("d1", 1, "ada", 1),
        duty("d2", 2, "ada", 1),
        duty("d4", 4, "ada", 1),
        duty("d5", 5, "ada", 1),
    ];
    let mut world = World::new(Some(limit(3, 2, 2)), leads, duties);
    world.moves = vec![moving("d4", "ada", "lin", 1)];
    let quiet = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(0),
        bound: Some(3),
        marked: vec![],
    };
    // ada counts d1, d2 and d5, 3 against 2: d5 waits and takes lin's place. No lead is asked for.
    let sent = Ruling {
        transfers: vec![moving("d5", "ada", "lin", 1)],
        ..quiet.clone()
    };
    assert_eq!(world.rule(), sent);
    // d5's move ends and its tell is read, and d4's is lost once more: lin counts d5 and d4 on its
    // way, ada d1 and d2, and nothing moves.
    world.duties[3] = duty("d5", 5, "lin", 2);
    world.now = 101;
    assert_eq!(world.rule(), quiet);
    // 15 seconds on d4's move lands and its tell is read: ada and lin hold 2 each, and d5, moved
    // once, stays where it is.
    world.duties[2] = duty("d4", 4, "lin", 2);
    world.moves = vec![];
    world.now = 116;
    assert_eq!(world.rule(), quiet);
}

/// The key at the task that reads `leads_at_most` lowered from 3 to 2, with `held_at_most` 1 and a
/// span of 2 seconds: ada holds d2 alone, on its way to nia, asked first; d3's own deadline handed
/// it to nia, and it may not move; lead 2 has not answered.
fn lowered_beside_a_reserved_target() -> World {
    let leads = vec![named("ada", 1), asked(1, Some("nia")), asked(2, None)];
    let duties = vec![duty("d2", 2, "ada", 1), answered(duty("d3", 3, "nia", 2))];
    let mut world = World::new(Some(limit(2, 1, 2)), leads, duties);
    world.moves = vec![moving("d2", "ada", "nia", 1)];
    world.kept = kept(3);
    world
}

/// The ruling at that task. ada holds no duty that no move takes off it, so it does not count
/// toward the bound: nia stands first and lead 2 second, inside 2, and no lead is marked. nia
/// counts d3 and d2 on its way, 2 against 1, and d2 is no work that stays: spare does not hold.
/// Nothing waits, and three leads stand against 2, which the ask's budget counts whole.
fn no_mark() -> Ruling {
    Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(0),
        bound: Some(2),
        marked: vec![],
    }
}

#[test]
fn a_lowering_marks_no_lead_where_the_factory_s_lead_holds_only_a_duty_on_its_way() {
    let mut world = lowered_beside_a_reserved_target();
    assert_eq!(world.rule(), no_mark());
    // d2 lands at nia and its tell is read; no duty and no move names ada, which leaves the
    // record. nia counts 2 against 1: d2 waits and finds no serving target, and the room of lead
    // 2, asked for and kept, is credited, so no lead is asked for behind the lowering.
    world.leads.remove(0);
    world.duties[0] = duty("d2", 2, "nia", 2);
    (world.moves, world.kept, world.now) = (vec![], kept(2), 101);
    let landed = Ruling {
        waiting: Some(1),
        ..no_mark()
    };
    assert_eq!(world.rule(), landed);
}

#[test]
fn a_refused_move_behind_a_lowering_leaves_the_key_above_the_bound_until_spare_lasts() {
    let mut world = lowered_beside_a_reserved_target();
    assert_eq!(world.rule(), no_mark());
    // d2's move is refused and the record settles it: d2 stays at ada, and three leads stand
    // against 2. The bound kept is 2, so no lowering is read and no lead is marked; asks stay
    // barred. ada and nia count 1 of 1 each and lead 2 nothing: spare holds from this task.
    (world.moves, world.kept, world.now) = (vec![], kept(2), 101);
    let above = Ruling {
        spare: true,
        spare_stands: true,
        ..no_mark()
    };
    assert_eq!(world.rule(), above);
    // Two seconds on spare has lasted: lead 2 leaves by spare alone and, never answered, retires.
    // Behind it nia is the last asked lead, and its duty fits no room at ada.
    (world.kept.spare_since, world.now) = (Some(at(101)), 103);
    let retired = Ruling {
        retirements: vec![2],
        spare_stands: false,
        leaving: vec![2],
        ..above
    };
    assert_eq!(world.rule(), retired);
}

#[test]
fn a_lowering_counts_no_lead_of_the_factory_that_only_a_move_names() {
    // ada holds d1, d2 and d3, and d3 is on its way to lin, whose last held duty has closed: only
    // the move names lin. Lead 1 has not answered.
    let leads = vec![named("ada", 1), named("lin", 2), asked(1, None)];
    let duties = vec![
        duty("d1", 1, "ada", 1),
        duty("d2", 2, "ada", 1),
        duty("d3", 3, "ada", 1),
    ];
    let mut world = World::new(Some(limit(2, 2, 2)), leads, duties);
    world.moves = vec![moving("d3", "ada", "lin", 1)];
    world.kept = kept(3);
    // `leads_at_most` fell from 3 to 2. ada holds d1 and d2, which no move takes off it, and
    // counts; lin holds no duty, and the move toward it counts nothing: lead 1 stands second,
    // inside 2, and is not marked. ada counts 2 of 2 and lin 1 of 2, and lead 1's nothing fits:
    // spare holds from this task.
    let lowered = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![],
        spare: true,
        spare_stands: true,
        leaving: vec![],
        waiting: Some(0),
        bound: Some(2),
        marked: vec![],
    };
    assert_eq!(world.rule(), lowered);
    // A mark kept from an earlier task is read by the same count: lead 1 stands second, inside 2,
    // and the mark clears ahead of the ruling.
    world.kept = Kept {
        marked: vec![1],
        ..kept(2)
    };
    assert_eq!(world.rule(), lowered);
    // The move is refused and the record settles it: nothing names lin, which leaves the record.
    // ada counts 3 against 2: d3 waits and finds no serving target, and the room of lead 1, which
    // was not marked, is credited: no ask follows the refusal. Spare: ada counts 3.
    world.leads.remove(1);
    world.moves = vec![];
    world.kept = Kept {
        spare_since: Some(at(100)),
        ..kept(2)
    };
    world.now = 101;
    let refused = Ruling {
        spare: false,
        spare_stands: false,
        waiting: Some(1),
        ..lowered
    };
    assert_eq!(world.rule(), refused);
}

/// The limits of issue #143's stated worlds: 2 duties a lead, a span of 60 seconds and 60 for an ask.
fn sixty(leads_at_most: u64) -> Option<Limit> {
    let ask_seconds = 60;
    Some(Limit {
        ask_seconds,
        ..limit(leads_at_most, 2, 60)
    })
}

#[test]
fn an_ask_that_no_answer_meets_in_its_time_retires_and_one_more_follows_where_a_place_is_free() {
    let served = [(1, "nia"), (2, "noor"), (3, "pim")];
    let mut leads = vec![named("ada", 1)];
    leads.extend(served.map(|(number, name)| asked(number, Some(name))));
    leads.push(asked(4, None));
    let mut duties: Vec<Summary> = (1..=4)
        .map(|n| duty(&format!("d{n}"), n, "ada", 1))
        .collect();
    let two = |(k, name)| [k, k + 4].map(|n| duty(&format!("e{n}"), n, name, 2));
    duties.extend(served.into_iter().flat_map(two));
    let mut world = World::new(sixty(5), leads, duties);
    // ada counts 4 against 2, its d3 and d4 wait, and leads 1 to 3 are full. Lead 4's ask was laid 60
    // seconds back: its two places are credited no more, and it retires. The five leads handed in
    // fill 5, so nothing is asked for here. Leads 1 to 3, whose asks were laid at that moment too,
    // have answered.
    let lapsed = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![4],
        spare: false,
        spare_stands: false,
        leaving: vec![4],
        waiting: Some(2),
        bound: Some(5),
        marked: vec![],
    };
    assert_eq!(world.rule(), lapsed);
    // Under 6 a place is free beside the five, and the two duties ask for one lead in this ruling.
    (world.limit, world.kept) = (sixty(6), kept(6));
    let asks = Ruling {
        ask: 1,
        bound: Some(6),
        ..lapsed
    };
    assert_eq!(world.rule(), asks);
    // One second earlier lead 4 is still asked, and its room holds both.
    world.now = 99;
    let waits = Ruling {
        ask: 0,
        retirements: vec![],
        leaving: vec![],
        ..asks
    };
    assert_eq!(world.rule(), waits);
    // An ask whose 60 seconds pass the greatest moment that the clock holds lapses at no task.
    world.now = i64::MAX.unsigned_abs() - 1_800_000_000;
    let Lead::Asked { laid, .. } = &mut world.leads[4] else {
        panic!("lead 4 is an asked one");
    };
    *laid = Some(at(world.now));
    assert_eq!(world.rule(), waits);
    // An ask that is not laid lapses at no task, however late: its lead's room still holds both.
    world.leads[4] = Lead::Asked {
        number: 4,
        laid: None,
        name: None,
    };
    assert_eq!(world.rule(), waits);
}

#[test]
fn a_lead_whose_ask_lapsed_is_no_candidate_of_spare() {
    let leads = vec![named("ada", 1), asked(1, Some("nia")), asked(2, None)];
    let mut world = World::new(sixty(3), leads, vec![duty("d1", 1, "ada", 1)]);
    world.kept.spare_since = Some(at(40));
    // Spare has lasted 60 seconds, and lead 2's ask was laid 60 back. Lead 2 retires by its lapse,
    // and spare names the last asked of the others that the gate lets go, nia: both go, the last
    // asked first. ada alone remains, so spare stands for none.
    let both = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![2, 1],
        spare: true,
        spare_stands: false,
        leaving: vec![1, 2],
        waiting: Some(0),
        bound: Some(3),
        marked: vec![],
    };
    assert_eq!(world.rule(), both);
    // nia holds two duties: the gate lets it not go, and the last asked lead leaves already, so spare
    // names no lead. Neither duty moves to ada's one place, and lead 2 alone retires. Spare does
    // not hold for ada and nia, whose two duties do not fit that place.
    let held = [duty("d2", 2, "nia", 2), duty("d3", 3, "nia", 2)];
    world.duties.extend(held);
    let one = Ruling {
        retirements: vec![2],
        leaving: vec![2],
        ..both
    };
    assert_eq!(world.rule(), one);
}

#[test]
fn an_ask_lapses_where_no_duty_of_its_key_is_left() {
    // The duties that lead 1 was asked for have closed, and the factory's lead left the record with
    // the last of them. Lead 1's ask was laid 60 seconds back, so it retires by its lapse. Spare
    // holds, the last asked lead counting no duty with no lead ahead, and has lasted no span; behind
    // the retirement no asked lead remains, so it stands for none.
    let mut world = World::new(sixty(3), vec![asked(1, None)], vec![]);
    let lapsed = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![1],
        spare: true,
        spare_stands: false,
        leaving: vec![1],
        waiting: Some(0),
        bound: Some(3),
        marked: vec![],
    };
    assert_eq!(world.rule(), lapsed);
    // One second earlier lead 1 is still asked, and spare stands for it.
    world.now = 99;
    let waits = Ruling {
        retirements: vec![],
        spare_stands: true,
        leaving: vec![],
        ..lapsed
    };
    assert_eq!(world.rule(), waits);
}

#[test]
fn a_raised_ask_seconds_gives_a_standing_ask_the_longer_time() {
    let duties = [1, 2, 3].map(|n| duty(&format!("d{n}"), n, "ada", 1));
    let leads = vec![named("ada", 1), asked(1, None)];
    let mut world = World::new(sixty(3), leads, duties.to_vec());
    // ada counts 3 against 2 and its d3 waits. Lead 1's ask was laid at 40, so under 60 seconds it is
    // still asked at 99, and its room holds d3.
    world.now = 99;
    let waits = Ruling {
        transfers: vec![],
        ask: 0,
        retirements: vec![],
        spare: false,
        spare_stands: false,
        leaving: vec![],
        waiting: Some(1),
        bound: Some(3),
        marked: vec![],
    };
    assert_eq!(world.rule(), waits);
    // A change raises the time to 90 seconds. At 100, where the 60 end, and at 129 nothing changes.
    world.limit = sixty(3).map(|limit| Limit {
        ask_seconds: 90,
        ..limit
    });
    for now in [100, 129] {
        world.now = now;
        assert_eq!(world.rule(), waits, "at {now}");
    }
    // At 130 the 90 end: lead 1 retires, and d3 asks for one lead in the place free under 3.
    world.now = 130;
    let lapsed = Ruling {
        ask: 1,
        retirements: vec![1],
        leaving: vec![1],
        ..waits
    };
    assert_eq!(world.rule(), lapsed);
}
