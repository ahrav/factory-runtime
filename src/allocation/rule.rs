//! The rule (D4 to D7 of the specification of scaling, issue #73, with the corrections its
//! comments state): from one key's limits, its leads, its open duties' summaries, its unsettled
//! moves, what the record keeps of the rule's last evaluation of the key, the names that other
//! keys' open duties and unsettled moves hold, and the task's time, which duty moves to which
//! lead, how many leads are asked for and which asked leads retire.
//!
//! [`rule`] reads no clock, file or engine, and takes no order from how its inputs are listed:
//! every order it uses ends in an id, a name or a number. A key is a scope and a responsibility,
//! and every input but `others` is the key's own. Keeping the spare moment, settling a move and
//! numbering a lead are the record's.
//!
//! Each duty counts once, at the lead its summary names. A move counts toward its target and off
//! its source while its duty's summary names the source at the version the move expects; at any
//! other version, or once the summary names another holder, the duty counts at that holder and
//! the move counts no more. As a move's target a lead's room still counts a duty that a move
//! takes off it, and the ask credits that place as it credits an asked lead's room.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use super::Limit;
use crate::update::record::{unnameable, Summary};

/// A lead of the key on the allocation's record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lead {
    /// A lead the factory named: a holder that a duty's summary named, from the moment the record
    /// first read it. It is never retired.
    Named { name: String, since: SystemTime },
    /// A lead the runtime asked for, by its number, with the time of the task that read its ask's
    /// file laid, from which its time to answer counts, none while no such end is read; and the
    /// name its counted answer gave, none while no answer of it has counted.
    Asked {
        number: u64,
        laid: Option<SystemTime>,
        name: Option<String>,
    },
}

impl Lead {
    /// The name the lead serves under, where it serves.
    fn name(&self) -> Option<&str> {
        match self {
            Lead::Named { name, .. } => Some(name),
            Lead::Asked { name, .. } => name.as_deref(),
        }
    }

    /// The lead's number, where the runtime asked for it.
    fn number(&self) -> Option<u64> {
        match self {
            Lead::Named { .. } => None,
            Lead::Asked { number, .. } => Some(*number),
        }
    }

    /// D6's joining order: the leads the factory named by the moment the record first read each,
    /// then by name, then the asked ones by number.
    fn joining(&self) -> (Option<u64>, Option<SystemTime>, &str) {
        match self {
            Lead::Named { name, since } => (None, Some(*since), name),
            Lead::Asked { number, .. } => (Some(*number), None, ""),
        }
    }
}

/// A move: the duty by its request's id, its source and its target, and the version its transfer
/// expects, the one the duty's summary held when the rule sent it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Move {
    pub request: String,
    pub from: String,
    pub to: String,
    pub expect: u64,
}

/// What the record keeps of the rule's last evaluation of a key: the moment of the first task of
/// the unbroken run of spare that stands, where one stands; the `leads_at_most` the rule last
/// used; and the asked leads, by number, it marked as leaving by a lowered bound.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kept {
    pub spare_since: Option<SystemTime>,
    pub bound: Option<u64>,
    pub marked: Vec<u64>,
}

/// One evaluation's ruling for a key: the transfers, the ask and the retirements, in that order,
/// and beside them what the record keeps of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ruling {
    /// The transfers, in the order the rule placed their duties.
    pub transfers: Vec<Move>,
    /// How many leads to ask for.
    pub ask: u64,
    /// The asked leads to retire, by number, the last asked first.
    pub retirements: Vec<u64>,
    /// Whether spare holds at this task.
    pub spare: bool,
    /// Whether spare holds at this task and still holds for the leads that remain behind
    /// `retirements`, with each duty of `transfers` counted at its target: only then does a moment
    /// of spare stand behind the task. The second reading keeps the task's marks: where a retirement
    /// clears one, a span can start one task late, at the next task.
    pub spare_stands: bool,
    /// The asked leads that are leaving, by number.
    pub leaving: Vec<u64>,
    /// D7's `waiting`, where the key has limits.
    pub waiting: Option<u64>,
    /// When the key has a limit, `bound` records its `leads_at_most`. When `limit` is `None`,
    /// `bound` retains `kept.bound` while the key has an asked lead or an open duty.
    pub bound: Option<u64>,
    /// `marked` lists the numbers of asked leads that a lowered bound marks as leaving. When
    /// `limit` is `None`, the asked leads retain their kept marks.
    pub marked: Vec<u64>,
}

/// D8's `rule` for one key: `limit` where the factory supplied one for the key, the key's `leads`
/// on record and not retired, the summaries of its open duties, its unsettled `moves`, what the
/// record `kept` of the last evaluation, the names that `others`, the other keys' open duties and
/// unsettled moves, hold, and the task's time `at`. As the record gives them, `held_at_most` is 1
/// or more (the limits' reader refuses 0), each lead's number and name stand once, each duty's
/// request once, and each holder a summary names and each lead a move names stands among `leads`:
/// a lead the factory named stands while an open duty of the key names it or an unsettled move of
/// the key names it as its target, and a refused or lost move holds it only until the move settles.
///
/// A key with no limit gets no transfer and no ask, and each lead asked for it is leaving. With a
/// limit, the rule first marks, where the bound fell below the one it last used, the asked leads
/// above the bound in joining order, and keeps a mark while its lead stays above the bound; toward
/// the bound a lead the factory named counts only where it holds an open duty that no unsettled
/// move takes off it, a move toward it counting nothing, and P6's "above a lowered `leads_at_most`"
/// is read by this count, while the ask's budget counts every lead of the key. An asked lead with
/// no name whose ask was laid `ask_seconds` or more behind `at` is leaving too: its ask has lapsed,
/// and one whose ask is not laid lapses at no task.
/// Spare holds where the key has an asked lead, each lead ahead of the last asked one counts at most
/// `held_at_most` duties or counts only work that stays where it stands (held, `may_move` false and
/// no move), and the last asked lead's duties fit the room of the serving leads ahead, where a lead
/// the factory named has room only while a duty of the key stays there or a move brings one. Once
/// it has lasted `spare_seconds` from `kept.spare_since`, or from `at` where none stands, one more
/// lead is leaving: of the asked leads that no mark and no lapse has leaving, the last asked one
/// that the retirement's gate, below, lets go on these inputs, and where it lets none go, the last
/// asked lead of all, or no lead where that one is leaving already. So duties move for spare only
/// where none of those leads can go at once.
/// A duty is independent where `may_move` holds and no move of it is unsettled.
/// Each lead's newest independent duties above `held_at_most`, and every independent duty of a
/// leaving lead, wait; the key's waiting duties go, oldest `accepted_at` first, then by id, each
/// to the first serving lead in joining order that is not leaving and has room. The ask is for
/// the leads the duties that found no target need, less the room of the asked leads that have not
/// answered and are not leaving and the places that moves free, inside `leads_at_most`. A leaving
/// lead retires where no open duty and no move of the key names it and `others` holds no name of
/// it, so one whose ask has lapsed retires in this ruling, and the budget counts it here still.
///
/// Placement and the fit count room only at valid transfer targets.
pub fn rule(
    limit: Option<&Limit>,
    leads: &[Lead],
    duties: &[Summary],
    moves: &[Move],
    kept: &Kept,
    others: &[String],
    at: SystemTime,
) -> Ruling {
    let mut order: Vec<&Lead> = leads.iter().collect();
    order.sort_by(|a, b| a.joining().cmp(&b.joining()));
    let asked: BTreeSet<u64> = order.iter().filter_map(|l| l.number()).collect();
    let holds = |d: &Summary, name: &str| d.holder.as_deref() == Some(name);
    // D6's gate: no open duty and no move names the lead, of this key or of another.
    let free = |number: &u64| {
        let lead = order.iter().find(|l| l.number() == Some(*number));
        lead.and_then(|l| l.name()).is_none_or(|name| {
            !duties.iter().any(|d| holds(d, name))
                && !moves.iter().any(|m| m.from == name || m.to == name)
                && !others.iter().any(|other| other == name)
        })
    };
    let Some(limit) = limit else {
        let stands = !asked.is_empty() || !duties.is_empty();
        return Ruling {
            retirements: asked.iter().rev().filter(|n| free(n)).copied().collect(),
            bound: kept.bound.filter(|_| stands),
            marked: asked
                .iter()
                .filter(|n| kept.marked.contains(n))
                .copied()
                .collect(),
            leaving: asked.into_iter().collect(),
            ..Ruling::default()
        };
    };
    let (h, bound) = (limit.held_at_most, limit.leads_at_most);
    let mut by_request: BTreeMap<&str, Vec<&Move>> = BTreeMap::new();
    for m in moves {
        by_request.entry(m.request.as_str()).or_default().push(m);
    }
    let unsettled = |d: &Summary| by_request.contains_key(d.request.as_str());
    // The target of the move that carries the duty, while its summary names the move's source at
    // the version the move expects.
    let flight = |d: &Summary| {
        let carries = |m: &&&Move| holds(d, &m.from) && m.expect == d.authority_version;
        let mine = by_request.get(d.request.as_str())?.iter();
        mine.filter(carries).map(|m| m.to.as_str()).min()
    };
    let count = |test: &dyn Fn(&Summary) -> bool| duties.iter().filter(|d| test(d)).count() as u64;
    // D4's count of the lead's duties, each duty once.
    let load = |name: &str| count(&|d| flight(d).map_or(holds(d, name), |to| to == name));
    // The lead's room as a move's target.
    let room = |name: &str| {
        let toward = count(&|d| flight(d) == Some(name));
        h.saturating_sub(count(&|d| holds(d, name)) + toward)
    };
    // The lead's work that stays where it stands: held, `may_move` false and no move.
    let staying = |name: &str| {
        count(&|d| holds(d, name) && d.state == "held" && !d.may_move && !unsettled(d))
    };

    // A lowered bound marks the asked leads above it, and a mark stands while its lead does.
    // Toward the bound a lead the factory named counts only where it holds an open duty that no
    // unsettled move takes off it.
    let counts = |l: &&&Lead| {
        let stays = |name: &str| duties.iter().any(|d| holds(d, name) && flight(d).is_none());
        l.number().is_some() || l.name().is_some_and(stays)
    };
    let above = |number: &u64| {
        let mut counted = order.iter().filter(counts);
        let place = counted.position(|l| l.number() == Some(*number));
        place.is_some_and(|place| place as u64 >= bound)
    };
    let mut marked: BTreeSet<u64> = kept.marked.iter().copied().collect();
    if kept.bound.is_some_and(|saved| bound < saved) {
        marked.extend(asked.iter().filter(|n| above(n)));
    }
    marked.retain(|n| above(n));
    let lapsed = order.iter().filter_map(|l| match l {
        Lead::Asked {
            number,
            laid: Some(laid),
            name: None,
        } => (limit.lapse(*laid).is_some_and(|due| at >= due)).then_some(*number),
        _ => None,
    });
    let mut leaving: BTreeSet<u64> = marked.iter().copied().chain(lapsed).collect();

    // D5's spare for the leads `order`, in joining order, with the duties of `sent` counted at
    // their targets.
    let spare_for = |order: &[&Lead], sent: &[Move]| {
        let sent = |test: &dyn Fn(&Move) -> bool| sent.iter().filter(|m| test(m)).count() as u64;
        let load = |name: &str| load(name) + sent(&|m| m.to == name) - sent(&|m| m.from == name);
        let Some(last) = order.iter().rposition(|l| l.number().is_some()) else {
            return false;
        };
        let ahead = &order[..last];
        // Point 26 of issue #73's comments states D5's second condition. commentlint: allow(JUDGE)
        // A lead ahead of the last asked lead satisfies D5's second condition if its D4 count is
        // at most `held_at_most` or every counted duty is `held` with `may_move` false and no
        // unsettled move.
        let within = |name: &str| load(name) <= h || load(name) == staying(name);
        let serving = |l: &&&Lead| l.number().is_none_or(|n| !marked.contains(&n));
        // Point 37: a lead the factory named leaves the record with its last duty, so its room
        // counts only where a duty stays there or a move brings one, as its D4 count reads.
        let stands = |l: &&&Lead| l.number().is_some() || l.name().is_some_and(|n| load(n) > 0);
        let fit = (ahead.iter().filter(serving).filter(stands))
            .filter_map(|l| l.name())
            .filter(|name| unnameable(name).is_none())
            .map(|name| h.saturating_sub(load(name)))
            .fold(0, u64::saturating_add);
        ahead.iter().filter_map(|l| l.name()).all(within)
            && order[last].name().map_or(0, load) <= fit
    };
    let spare = spare_for(&order, &[]);
    // A moment that the span takes past what a moment holds is one no task reaches.
    let lasted = spare
        && kept.spare_since.map_or(limit.spare_seconds == 0, |since| {
            let span = Duration::from_secs(limit.spare_seconds);
            since.checked_add(span).is_some_and(|due| at >= due)
        });
    if lasted {
        let candidate = |n: &&u64| !leaving.contains(n);
        let mut candidates = asked.iter().rev().filter(candidate);
        let named = candidates.find(|n| free(n));
        let named = named.or(asked.last().filter(candidate)).copied();
        leaving.extend(named);
    }
    let is_leaving = |l: &Lead| l.number().is_some_and(|n| leaving.contains(&n));

    let mut to_place: Vec<(&str, &Summary)> = Vec::new();
    for lead in &order {
        let Some(name) = lead.name() else { continue };
        let mut mine: Vec<&Summary> = (duties.iter())
            .filter(|d| holds(d, name) && d.may_move && !unsettled(d))
            .collect();
        mine.sort_by(|a, b| (b.accepted_at, &b.request).cmp(&(a.accepted_at, &a.request)));
        let over = match is_leaving(lead) {
            true => mine.len(),
            false => usize::try_from(load(name).saturating_sub(h)).unwrap_or(usize::MAX),
        };
        to_place.extend(mine.into_iter().take(over).map(|duty| (name, duty)));
    }
    to_place
        .sort_by(|(_, a), (_, b)| (a.accepted_at, &a.request).cmp(&(b.accepted_at, &b.request)));
    let targets: Vec<&str> = (order.iter().filter(|l| !is_leaving(l)))
        .filter_map(|l| l.name())
        .filter(|name| unnameable(name).is_none())
        .collect();
    // Each target's room, counted once; placement sets the transfers sent to it against it.
    let rooms: BTreeMap<&str, u64> = targets.iter().map(|&to| (to, room(to))).collect();
    let mut sent: BTreeMap<&str, u64> = BTreeMap::new();
    let mut transfers: Vec<Move> = Vec::new();
    let mut unplaced: u64 = 0;
    for (from, duty) in to_place {
        let fits = |to: &str| rooms[to] > sent.get(to).copied().unwrap_or(0);
        match targets.iter().find(|&&to| to != from && fits(to)) {
            Some(&to) => {
                *sent.entry(to).or_default() += 1;
                transfers.push(Move {
                    request: duty.request.clone(),
                    from: from.to_owned(),
                    to: to.to_owned(),
                    expect: duty.authority_version,
                });
            }
            None => unplaced += 1,
        }
    }

    let pending = order
        .iter()
        .filter(|l| l.name().is_none() && !is_leaving(l));
    // The room a target gains once the moves off it land, which still counts against it as a
    // target: the ask credits it as it credits the room of an asked lead that has not answered.
    let freed = (targets.iter())
        .map(|&name| h.saturating_sub(load(name)).saturating_sub(rooms[name]))
        .fold(0, u64::saturating_add);
    let credit = (pending.count() as u64)
        .saturating_mul(h)
        .saturating_add(freed);
    let short = unplaced.saturating_sub(credit);
    let budget = bound.saturating_sub(leads.len() as u64);
    let retirements: Vec<u64> = leaving.iter().rev().filter(|n| free(n)).copied().collect();
    let mut remain = order.clone();
    remain.retain(|l| l.number().is_none_or(|n| !retirements.contains(&n)));
    Ruling {
        spare_stands: spare && spare_for(&remain, &transfers),
        transfers,
        ask: short.div_ceil(h).min(budget),
        retirements,
        spare,
        leaving: leaving.iter().copied().collect(),
        waiting: Some(unplaced),
        bound: Some(bound),
        marked: marked.into_iter().collect(),
    }
}
