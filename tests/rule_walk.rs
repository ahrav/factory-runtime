//! The rule (D4 to D7 of the specification of scaling, issue #73, as its comments correct them),
//! walked with no stack, against a checker written from the ticket, issue #91, and not from the
//! rule.
//!
//! Group 1, the walk: a world of two keys, four duties in all spread over the keys in every way
//! and each key has one factory-named lead and up to two
//! asked ones; each key starts from `leads_at_most` 2, `held_at_most` 1, and `spare_seconds` 2
//! in the first key and 0 in the second. Each duty keeps its own record apart from the summary
//! the allocation last read of it, so a tell lags. From every world it reaches, the walk delivers
//! each of: an acceptance in either key; a duty's answer or own deadline, which here both write
//! `may_move` false and change no holder, each key having one lead the factory named; a duty's
//! close; a duty's tell; a move's end taken, the transfer landing or refused by the record's
//! rule, with or without the duty's tell in the same task; a move's end withheld, unknown with
//! its update not landed; a lead's joining; a change that gives `held_at_most` 1 or 2,
//! `leads_at_most` 1 to 3 or `spare_seconds` 0 or 2, or removes an entry, once on a path; and
//! two seconds of time, the longest span. Behind each event one task evaluates the rule for each
//! key, and the world takes the rulings as the record would: each transfer a move, each ask that
//! many asked leads under the key's next numbers, each retirement off the record, and the spare
//! moment, the bound and the marks kept. The factory's lead of a key stands while a duty's summary
//! names it or an unsettled move names it as its target. The walk keeps one world for each state
//! it meets and goes 7 events deep, the least that reaches every floor.
//!
//! At every evaluation the checker, with its own count of each lead's duties, its own room, its
//! own moment of spare, kept by its own reading of D5 apart from the record's, and its own bound
//! and marks, gives the ask, spare, the leaving leads,
//! `waiting`, the placement and the retirements, and they equal the ruling's; and P1 to P12 of
//! the parent hold: P11 against every input listed in reverse, P12 as no transfer of a duty with
//! an unsettled move, P9 in each key over each stretch with no outside event in that key (a lead's
//! joining ends none), and
//! P7 against the whole world's duties and moves. Each key's names here are its own, so the gate's
//! reading of another key's names stands in the stated worlds of `tests/rule.rs` alone. No duty's
//! own record reads a lead past `held_at_most` by the rule's moves alone. The walk fails where
//! either key counts no transfer or no ask, and where it counts
//! no retirement by spare, none by spare behind a transfer off the leaving lead with
//! `spare_seconds` above 0, none by a lowered bound, none behind a removed entry, no refused move,
//! no unknown move or no quiet evaluation.
//!
//! Group 2, P10: from every world the walk reaches, a stretch of its own of ten evaluations, each
//! behind every move's end taken, every tell read, every asked lead joined and time past the
//! span, and nothing else. The last evaluation is quiet, every move has settled, and no two
//! transfers of the stretch name one duty.
//!
//! Group 3 (issue #138), the order of retirement: the same stretch from every start of one key with
//! the factory's lead and two asked ones that serve, each of the three holding 0 to `held_at_most`
//! duties, for a `held_at_most` of 1, 2 and 3. The test fails where a value counts no start whose
//! stretch retires for spare an asked lead ahead of the last asked one.
//!
//! Group 4 (issue #143), the lapse of an ask: a walk of its own of one key, from `leads_at_most` 3,
//! `held_at_most` 1, `spare_seconds` 2 and `ask_seconds` 2, over four duties, a change that gives
//! `held_at_most` 3 and 7 events, with group 2's stretch from every world it reaches. The end of an
//! ask's laying is an event of its own there, and each world keeps its moment, from which the checker
//! reads the lapse; an ask with no such end lapses never. P1,
//! P8 and P9 hold as the parent's comments reword them: a lapse brings a retirement with no spare
//! and ends P9's stretch ahead of its ruling, and the next one begins behind it. The walk fails
//! where it counts no retirement by a lapse, no ask in a lapse's own evaluation, none in the
//! evaluation behind one, or no lapse beside a retirement for spare. In every other walk of this file
//! no ask lapses.
//!
//! Rejects an ask while a holder has room, an ask past the budget, a move of a duty that may not
//! move or is moving, a target taken past its limit or leaving, a lead that leaves on the rule's
//! own move, a retirement at the first spare task, one ahead of the gate, the last asked lead named
//! for spare while an empty one asked earlier could go, an ask that stands on past its time or is
//! retired ahead of it or of its laying, a lapsed lead's room credited or its own place asked for beside it, a ruling
//! that takes an
//! order from its inputs' listing, a moment of spare kept for the leads that remain behind a
//! retirement where spare does not hold for them, and a record that keeps a moment of spare past a
//! task without spare or starts one there.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use factory_runtime::allocation::{rule, Kept, Lead, Limit, Move, Ruling};
use factory_runtime::update::record::{Summary, WorkState};

/// The two keys' scopes and responsibilities, and the lead the factory named in each.
const KEYS: [(&str, &str); 2] = [("reports", "board"), ("reports", "ledger")];
const FACTORY: [&str; 2] = ["ada", "lin"];
/// How many duties a walk accepts, over both keys.
const DUTIES: u8 = 4;
/// The limits each key starts from, as (`leads_at_most`, `held_at_most`, `spare_seconds`).
const STARTS: [(u64, u64, u64); 2] = [(2, 1, 2), (2, 1, 0)];
/// An `ask_seconds` that no path of a walk reaches: the longest takes 14 seconds, and a stretch
/// answers each ask.
const NEVER: u64 = 3_600;
/// The moment every world is set to stand at, so that worlds that differ only by when they stand
/// are one world.
const NOW: u64 = 1_000;

/// A lead of the walk: the factory's of a key, or an asked one by its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Who {
    Factory(u8),
    Asked(u32),
}

impl Who {
    fn name(self) -> String {
        match self {
            Who::Factory(key) => FACTORY[key as usize].to_owned(),
            Who::Asked(number) => format!("asked-{number}"),
        }
    }
}

/// The moment `seconds` of the walk's clock.
fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_700_000_000 + seconds)
}

fn limit((leads_at_most, held_at_most, spare_seconds): (u64, u64, u64), ask_seconds: u64) -> Limit {
    Limit {
        leads_at_most,
        held_at_most,
        spare_seconds,
        ask_seconds,
    }
}

/// A duty's record as its own workflow holds it, or as the allocation last read it by a tell.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Hold {
    holder: Who,
    version: u64,
    /// An answer counted, or a task read the duty's own deadline: `may_move` is false from then
    /// on, and in this walk neither changes anything else of the duty.
    stopped: bool,
    closed: bool,
}

impl Hold {
    fn may_move(&self) -> bool {
        !self.stopped && !self.closed
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Duty {
    /// 1 to 4, in the order of acceptance; the request's id is `d<id>`.
    id: u8,
    key: u8,
    accepted: u64,
    own: Hold,
    told: Hold,
    /// An answer, a close or a deadline that no tell has read yet.
    unread: bool,
}

/// An unsettled move, and whether its update has reached the duty, landed or refused, so that no
/// more of it will.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Sent {
    duty: u8,
    from: Who,
    to: Who,
    expect: u64,
    done: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Asked {
    key: u8,
    number: u32,
    /// The moment of the task that read the ask's file laid, where one did.
    laid: Option<u64>,
    joined: bool,
    /// A ruling moved a duty off it while it was leaving for spare.
    emptied: bool,
}

/// What the record keeps of a key's last evaluation, and the same kept by the checker from its
/// own definitions.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
struct Memory {
    since: Option<u64>,
    bound: Option<u64>,
    marked: BTreeSet<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct World {
    now: u64,
    limits: [Option<(u64, u64, u64)>; 2],
    /// Every key's `ask_seconds`.
    ask_seconds: u64,
    /// The moment the record first read the factory's lead of each key, while it stands.
    factory: [Option<u64>; 2],
    asked: Vec<Asked>,
    duties: Vec<Duty>,
    accepted: [u8; 2],
    sent: Vec<Sent>,
    record: [Memory; 2],
    checker: [Memory; 2],
    /// For each key, whether an ask or a retirement stands since that key's last outside event.
    asked_since: [bool; 2],
    retired_since: [bool; 2],
    /// For each key, whether its last evaluation ruled a lapse.
    lapsed: [bool; 2],
    changes: u8,
}

impl World {
    fn start() -> World {
        World {
            now: NOW,
            limits: STARTS.map(Some),
            ask_seconds: NEVER,
            factory: [None; 2],
            asked: Vec::new(),
            duties: Vec::new(),
            accepted: [0; 2],
            sent: Vec::new(),
            record: Default::default(),
            checker: Default::default(),
            asked_since: [false; 2],
            retired_since: [false; 2],
            lapsed: [false; 2],
            changes: 0,
        }
    }

    fn key_of(&self, duty: u8) -> u8 {
        self.duties
            .iter()
            .find(|d| d.id == duty)
            .expect("a sent duty")
            .key
    }

    /// The key's leads on record in D6's joining order: the factory's, then the asked ones by
    /// number, as the walk keeps them.
    fn leads(&self, key: u8) -> Vec<Who> {
        let factory = self.factory[key as usize].map(|_| Who::Factory(key));
        let asked = self.asked.iter().filter(|a| a.key == key);
        factory
            .into_iter()
            .chain(asked.map(|a| Who::Asked(a.number)))
            .collect()
    }

    fn serves(&self, who: Who) -> bool {
        match who {
            Who::Factory(key) => self.factory[key as usize].is_some(),
            Who::Asked(number) => self.asked.iter().any(|a| a.number == number && a.joined),
        }
    }

    fn summary(&self, d: &Duty) -> Summary {
        let (scope, responsibility) = KEYS[d.key as usize];
        let cause = if d.told.version == 1 {
            "acceptance"
        } else {
            "transfer"
        };
        let work = if d.told.stopped {
            WorkState::Active
        } else {
            WorkState::Idle
        };
        Summary {
            request: format!("d{}", d.id),
            number: 1,
            scope: scope.to_owned(),
            responsibility: responsibility.to_owned(),
            accepted_at: at(d.accepted),
            closes_by: at(d.accepted + 3_600),
            holder: Some(d.told.holder.name()),
            authority_version: d.told.version,
            cause: Some(cause.to_owned()),
            successor: Some(FACTORY[d.key as usize].to_owned()),
            state: "held".to_owned(),
            work_state: Some(work),
            may_move: d.told.may_move(),
        }
    }

    /// The rule's inputs for `key`, each list in the walk's own order.
    fn inputs(&self, key: u8) -> Inputs {
        let rows = self
            .asked
            .iter()
            .filter(|a| a.key == key)
            .map(|a| Lead::Asked {
                number: u64::from(a.number),
                laid: a.laid.map(at),
                name: a.joined.then(|| Who::Asked(a.number).name()),
            });
        let factory = self.factory[key as usize].map(|since| Lead::Named {
            name: FACTORY[key as usize].to_owned(),
            since: at(since),
        });
        let duties = self.duties.iter().filter(|d| d.key == key);
        let moves = self.sent.iter().filter(|s| self.key_of(s.duty) == key);
        let other_duties = self.duties.iter().filter(|d| d.key != key);
        let other_moves = self.sent.iter().filter(|s| self.key_of(s.duty) != key);
        let memory = &self.record[key as usize];
        Inputs {
            limit: self.limits[key as usize].map(|entry| limit(entry, self.ask_seconds)),
            leads: factory.into_iter().chain(rows).collect(),
            duties: duties.map(|d| self.summary(d)).collect(),
            moves: (moves.map(|s| Move {
                request: format!("d{}", s.duty),
                from: s.from.name(),
                to: s.to.name(),
                expect: s.expect,
            }))
            .collect(),
            kept: Kept {
                spare_since: memory.since.map(at),
                bound: memory.bound,
                marked: memory.marked.iter().map(|&n| u64::from(n)).collect(),
            },
            others: (other_duties.map(|d| d.told.holder.name()))
                .chain(other_moves.flat_map(|s| [s.from.name(), s.to.name()]))
                .collect(),
        }
    }
}

/// What the rule and the checker read of one key at one evaluation: its limits, its leads, its
/// duties as the allocation last read them, its moves, what the record and the checker keep, the
/// names the other key holds, and the time. Equal readings give one evaluation.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Reading {
    key: u8,
    limits: Option<(u64, u64, u64)>,
    factory: Option<u64>,
    asked: Vec<(u32, Option<u64>, bool)>,
    duties: Vec<(u8, u64, Hold)>,
    moves: Vec<(u8, Who, Who, u64)>,
    record: Memory,
    checker: Memory,
    others: BTreeSet<Who>,
    now: u64,
}

/// Each reading met, with its ruling and the checker's reading of it.
type Readings = HashMap<Reading, (Ruling, Expected)>;

impl World {
    fn reading(&self, key: u8) -> Reading {
        let k = key as usize;
        let asked = self.asked.iter().filter(|a| a.key == key);
        let duties = self.duties.iter().filter(|d| d.key == key);
        let mine = |s: &&Sent| self.key_of(s.duty) == key;
        let other_duties = self.duties.iter().filter(|d| d.key != key);
        let other_moves = self.sent.iter().filter(|s| self.key_of(s.duty) != key);
        Reading {
            key,
            limits: self.limits[k],
            factory: self.factory[k],
            asked: asked.map(|a| (a.number, a.laid, a.joined)).collect(),
            duties: duties.map(|d| (d.id, d.accepted, d.told.clone())).collect(),
            moves: (self.sent.iter().filter(mine))
                .map(|s| (s.duty, s.from, s.to, s.expect))
                .collect(),
            record: self.record[k].clone(),
            checker: self.checker[k].clone(),
            others: (other_duties.map(|d| d.told.holder))
                .chain(other_moves.flat_map(|s| [s.from, s.to]))
                .collect(),
            now: self.now,
        }
    }
}

/// The rule's inputs for one key, but the task's time.
struct Inputs {
    limit: Option<Limit>,
    leads: Vec<Lead>,
    duties: Vec<Summary>,
    moves: Vec<Move>,
    kept: Kept,
    others: Vec<String>,
}

impl Inputs {
    fn rule(&self, now: u64) -> Ruling {
        let (leads, duties, moves) = (&self.leads, &self.duties, &self.moves);
        rule(
            self.limit.as_ref(),
            leads,
            duties,
            moves,
            &self.kept,
            &self.others,
            at(now),
        )
    }

    /// The same inputs, each list in reverse.
    fn reversed(&self) -> Inputs {
        fn reverse<T: Clone>(list: &[T]) -> Vec<T> {
            list.iter().rev().cloned().collect()
        }
        Inputs {
            limit: self.limit,
            leads: reverse(&self.leads),
            duties: reverse(&self.duties),
            moves: reverse(&self.moves),
            kept: Kept {
                marked: reverse(&self.kept.marked),
                ..self.kept.clone()
            },
            others: reverse(&self.others),
        }
    }
}

/// The walk's reading of a lead's name.
fn who(name: &str) -> Who {
    match name.strip_prefix("asked-") {
        Some(number) => Who::Asked(number.parse().expect("an asked lead's number")),
        None => Who::Factory(
            FACTORY
                .iter()
                .position(|f| *f == name)
                .expect("a factory's lead") as u8,
        ),
    }
}

/// What the checker makes of one key at one evaluation, from the ticket's sentences alone.
#[derive(Clone, Debug)]
struct Expected {
    spare: bool,
    /// Spare read as well over the leads that remain behind the retirements, each placed duty at its
    /// target.
    stands: bool,
    lasted: bool,
    leaving: BTreeSet<u32>,
    marks: BTreeSet<u32>,
    /// The asked leads whose ask has lapsed.
    lapsed: BTreeSet<u32>,
    bound: Option<u64>,
    waiting: Option<u64>,
    /// Each placed duty with its target, in the order of placement.
    placed: Vec<(u8, Who)>,
    /// The waiting duties that found no target.
    unplaced: Vec<u8>,
    ask: u64,
    /// The retirements, the last asked first.
    retire: Vec<u32>,
    /// P1's premise: no lead above `held_at_most`, the leads inside `leads_at_most` and spare
    /// not lasted.
    quiet: bool,
}

/// One key's duties at one evaluation, tallied by the ticket's counting: each duty once, at the
/// lead its summary names, or at its move's target while the summary names the move's source at
/// the version the move expects.
struct Tally<'a> {
    w: &'a World,
    key: u8,
    h: u64,
}

impl Tally<'_> {
    fn duties(&self) -> impl Iterator<Item = &Duty> {
        self.w.duties.iter().filter(move |d| d.key == self.key)
    }

    fn has_move(&self, d: &Duty) -> bool {
        self.w.sent.iter().any(|s| s.duty == d.id)
    }

    fn counts_at(&self, d: &Duty) -> Who {
        let carries = |s: &&Sent| s.from == d.told.holder && s.expect == d.told.version;
        let carried = self.w.sent.iter().filter(|s| s.duty == d.id).find(carries);
        carried.map_or(d.told.holder, |s| s.to)
    }

    fn tally(&self, test: impl Fn(&Duty) -> bool) -> u64 {
        self.duties().filter(|d| test(d)).count() as u64
    }

    fn count(&self, lead: Who) -> u64 {
        self.tally(|d| self.counts_at(d) == lead)
    }

    /// The room of a lead as a move's target: `held_at_most` less every duty its summary names
    /// and every move on its way to it.
    fn room(&self, lead: Who) -> u64 {
        let named = self.tally(|d| d.told.holder == lead);
        let coming = self.tally(|d| d.told.holder != lead && self.counts_at(d) == lead);
        self.h.saturating_sub(named + coming)
    }

    /// The lead's work that stays where it stands: held, `may_move` false and no move. Every
    /// summary of this walk reads `held`; a `moving` one stands in the stated worlds.
    fn staying(&self, lead: Who) -> u64 {
        self.tally(|d| d.told.holder == lead && !d.told.may_move() && !self.has_move(d))
    }
}

/// D6's gate over the whole world: no open duty of any key and no unsettled move names the lead.
fn gate(w: &World, lead: Who) -> bool {
    !w.duties.iter().any(|d| d.told.holder == lead)
        && !w.sent.iter().any(|s| s.from == lead || s.to == lead)
}

fn checker(w: &World, key: u8) -> Expected {
    let leads = w.leads(key);
    let number = |l: &Who| match l {
        Who::Asked(n) => Some(*n),
        Who::Factory(_) => None,
    };
    let asked: Vec<u32> = leads.iter().filter_map(number).collect();
    let memory = &w.checker[key as usize];
    let Some((bound, h, span)) = w.limits[key as usize] else {
        // When the key has no limit, an asked lead or an open duty of the key preserves its last
        // bound, and each asked lead its mark.
        let stands = !asked.is_empty() || w.duties.iter().any(|d| d.key == key);
        return Expected {
            spare: false,
            stands: false,
            lasted: false,
            leaving: asked.iter().copied().collect(),
            marks: (memory.marked.iter().copied())
                .filter(|n| asked.contains(n))
                .collect(),
            lapsed: BTreeSet::new(),
            bound: memory.bound.filter(|_| stands),
            waiting: None,
            placed: Vec::new(),
            unplaced: Vec::new(),
            ask: 0,
            retire: asked
                .iter()
                .rev()
                .copied()
                .filter(|&n| gate(w, Who::Asked(n)))
                .collect(),
            quiet: false,
        };
    };
    let t = Tally { w, key, h };
    // Toward a lowered bound a lead the factory named counts only where it holds an open duty that
    // no unsettled move takes off it; a move toward it counts nothing. P6's "above a lowered
    // `leads_at_most`" is read by this count.
    let stays = |l: Who| t.tally(|d| d.told.holder == l && t.counts_at(d) == l) > 0;
    let counted = |l: &&Who| number(l).is_some() || stays(**l);
    let above = |n: u32| {
        let mut inside = leads.iter().filter(counted);
        (inside.position(|l| *l == Who::Asked(n))).is_some_and(|i| i as u64 >= bound)
    };
    let mut marks = memory.marked.clone();
    if memory.bound.is_some_and(|saved| bound < saved) {
        marks.extend(asked.iter().copied().filter(|&n| above(n)));
    }
    marks.retain(|&n| above(n));

    // D5's spare over `leads`, each duty of `placed` counted at its target.
    let spare_of = |leads: &[Who], placed: &[(u8, Who)]| {
        let at = |d: &Duty| {
            let sent = placed.iter().find(|p| p.0 == d.id);
            sent.map_or(t.counts_at(d), |p| p.1)
        };
        let count = |l: Who| t.tally(|d| at(d) == l);
        // Point 37: room at a lead the factory named counts only where a duty stays there that no
        // such move takes off, or a move that counts toward it names it as its target.
        let stays = |l: Who| t.duties().any(|d| d.told.holder == l && at(d) == l);
        let comes = |l: Who| t.duties().any(|d| d.told.holder != l && at(d) == l);
        let stands = |l: Who| number(&l).is_some() || stays(l) || comes(l);
        let Some(i) = leads.iter().rposition(|l| number(l).is_some()) else {
            return false;
        };
        let ahead = &leads[..i];
        let crowded = ahead
            .iter()
            .any(|&l| count(l) > h && count(l) != t.staying(l));
        let open: u64 = (ahead.iter())
            .filter(|&&l| w.serves(l) && !number(&l).is_some_and(|n| marks.contains(&n)))
            .filter(|&&l| stands(l))
            .map(|&l| h.saturating_sub(count(l)))
            .sum();
        !crowded && count(leads[i]) <= open
    };
    let spare = spare_of(&leads, &[]);
    let lasted = spare
        && memory
            .since
            .map_or(span == 0, |since| w.now - since >= span);
    let late = |a: &Asked| a.laid.is_some_and(|laid| w.now - laid >= w.ask_seconds);
    let waits = |a: &&Asked| a.key == key && !a.joined && late(a);
    let lapsed: BTreeSet<u32> = w.asked.iter().filter(waits).map(|a| a.number).collect();
    let mut leaving: BTreeSet<u32> = marks.union(&lapsed).copied().collect();
    // Behind a span of spare one more lead leaves: of the asked leads that do not leave already, by a
    // mark or a lapse, the last asked one that the gate lets go on these inputs; where it lets none
    // go, the last asked lead of all, or none where that lead leaves already.
    if lasted {
        let stays = |n: &u32| !marks.contains(n) && !lapsed.contains(n);
        let goes = |n: &u32| stays(n) && gate(w, Who::Asked(*n));
        let first = asked.iter().copied().filter(goes).max();
        leaving.extend(first.or(asked.iter().copied().max().filter(stays)));
    }
    let away = |l: Who| number(&l).is_some_and(|n| leaving.contains(&n));

    let mut waiting: Vec<&Duty> = Vec::new();
    for &lead in leads.iter().filter(|&&l| w.serves(l)) {
        let mut free: Vec<&Duty> = (t.duties())
            .filter(|d| d.told.holder == lead && d.told.may_move() && !t.has_move(d))
            .collect();
        free.sort_by_key(|d| std::cmp::Reverse((d.accepted, d.id)));
        let over = if away(lead) {
            free.len()
        } else {
            t.count(lead).saturating_sub(h) as usize
        };
        waiting.extend(free.into_iter().take(over));
    }
    waiting.sort_by_key(|d| (d.accepted, d.id));
    let mut placed: Vec<(u8, Who)> = Vec::new();
    let mut unplaced = Vec::new();
    for d in waiting {
        let taken = |l: Who| placed.iter().filter(|p| p.1 == l).count() as u64;
        let fits =
            |&&l: &&Who| w.serves(l) && !away(l) && l != d.told.holder && t.room(l) > taken(l);
        match leads.iter().find(fits) {
            Some(&l) => placed.push((d.id, l)),
            None => unplaced.push(d.id),
        }
    }
    let unanswered = leads.iter().filter(|&&l| !w.serves(l) && !away(l)).count() as u64;
    let freed: u64 = (leads.iter().filter(|&&l| w.serves(l) && !away(l)))
        .map(|&l| h.saturating_sub(t.count(l)) - t.room(l))
        .sum();
    let short = (unplaced.len() as u64).saturating_sub(unanswered * h + freed);
    let retire: Vec<u32> = (leaving.iter().rev().copied())
        .filter(|&n| gate(w, Who::Asked(n)))
        .collect();
    let stays = |l: &Who| !number(l).is_some_and(|n| retire.contains(&n));
    let remain: Vec<Who> = leads.iter().copied().filter(stays).collect();
    Expected {
        spare,
        stands: spare && spare_of(&remain, &placed),
        lasted,
        bound: Some(bound),
        waiting: Some(unplaced.len() as u64),
        ask: short
            .div_ceil(h)
            .min(bound.saturating_sub(leads.len() as u64)),
        retire,
        quiet: leads.iter().all(|&l| t.count(l) <= h) && leads.len() as u64 <= bound && !lasted,
        leaving,
        marks,
        lapsed,
        placed,
        unplaced,
    }
}

/// What the walk counts over every evaluation, each a floor that fails at 0.
#[derive(Debug, Default)]
struct Floors {
    transfers: [u64; 2],
    asks: [u64; 2],
    by_spare: u64,
    /// Retirements by spare of a lead that a transfer emptied, with `spare_seconds` above 0.
    by_spare_behind_transfer: u64,
    /// Retirements by spare of an asked lead ahead of the key's last asked one.
    by_spare_ahead: u64,
    by_lowered_bound: u64,
    by_removed_entry: u64,
    by_lapse: u64,
    /// The lapses' evaluations that ask, those behind them that do, and those that retire a lead for
    /// spare too.
    asks_in_a_lapse: u64,
    asks_behind_a_lapse: u64,
    lapses_beside_spare: u64,
    refused: u64,
    unknown: u64,
    quiet: u64,
    evaluations: u64,
}

fn number(request: &str) -> u8 {
    request
        .strip_prefix('d')
        .and_then(|n| n.parse().ok())
        .expect("a walk's request id")
}

/// Holds the ruling of `key` against the checker's reading `e` and the parent's properties.
fn check(w: &World, key: u8, inputs: &Inputs, ruling: &Ruling, e: &Expected) {
    let context = || format!("key {key}, ruling {ruling:#?}\nexpected {e:#?}\nin {w:#?}");
    assert_eq!(inputs.reversed().rule(w.now), *ruling, "P11: {}", context());
    let numbers = |set: &BTreeSet<u32>| set.iter().map(|&n| u64::from(n)).collect::<Vec<_>>();
    let placed: Vec<(u8, Who)> = (ruling.transfers.iter())
        .map(|m| (number(&m.request), who(&m.to)))
        .collect();
    let retire: Vec<u64> = e.retire.iter().map(|&n| u64::from(n)).collect();
    let ruled = (
        (ruling.spare, ruling.spare_stands),
        &ruling.leaving,
        ruling.waiting,
        ruling.ask,
        &ruling.retirements,
    );
    let spare = (e.spare, e.stands);
    let expected = (spare, &numbers(&e.leaving), e.waiting, e.ask, &retire);
    assert_eq!(
        ruled,
        expected,
        "spare, leaving, waiting, ask, retirements: {}",
        context()
    );
    assert_eq!(
        (placed, ruling.bound),
        (e.placed.clone(), e.bound),
        "placed: {}",
        context()
    );
    assert_eq!(ruling.marked, numbers(&e.marks), "marks: {}", context());
    let by_lapse = numbers(&e.lapsed);
    let quiet = ruling.transfers.is_empty() && ruling.ask == 0;
    let quiet = quiet && ruling.retirements.iter().all(|n| by_lapse.contains(n));
    assert!(!e.quiet || quiet, "P1: {}", context());
    let leads = w.leads(key);
    let Some((bound, h, _)) = w.limits[key as usize] else {
        assert!(
            ruling.transfers.is_empty() && ruling.ask == 0,
            "P6: {}",
            context()
        );
        return;
    };
    let t = Tally { w, key, h };
    let away = |l: Who| matches!(l, Who::Asked(n) if e.leaving.contains(&n));
    let sent_to = |l: Who| ruling.transfers.iter().filter(|m| who(&m.to) == l).count() as u64;
    let sent_off = |l: Who| {
        ruling
            .transfers
            .iter()
            .filter(|m| who(&m.from) == l)
            .count() as u64
    };
    for id in &e.unplaced {
        let holder = w
            .duties
            .iter()
            .find(|d| d.id == *id)
            .expect("a waiting duty")
            .told
            .holder;
        let open = |&l: &Who| w.serves(l) && !away(l) && l != holder && t.room(l) > sent_to(l);
        assert!(!leads.iter().any(open), "P2, room unused: {}", context());
    }
    let most = (e.unplaced.len() as u64).div_ceil(h);
    assert!(ruling.ask <= most, "P2, the ask: {}", context());
    assert!(
        ruling.ask == 0 || leads.len() as u64 + ruling.ask <= bound,
        "P3: {}",
        context()
    );
    for m in &ruling.transfers {
        let d = (w.duties.iter())
            .find(|d| d.id == number(&m.request))
            .expect("a moved duty");
        let (from, to) = (who(&m.from), who(&m.to));
        assert!(
            d.key == key && d.told.may_move() && m.expect == d.told.version,
            "P4: {}",
            context()
        );
        assert!(
            from == d.told.holder && to != from && leads.contains(&to),
            "P4: {}",
            context()
        );
        assert!(!t.has_move(d), "P12, a moving duty moved: {}", context());
        assert!(
            w.serves(to) && !away(to) && t.room(to) >= sent_to(to),
            "P5: {}",
            context()
        );
        assert!(
            away(from) || t.count(from) - sent_off(from) >= h,
            "P5, under: {}",
            context()
        );
    }
    // P8 of a key with limits: a retirement that no mark and no lapse brings stands where spare holds
    // and has lasted, and names the last asked of the leads that neither has leaving and that the gate
    // lets go. The last asked lead that leaves where the gate lets none go retires once it is one of
    // those.
    let stays = |n: &u32| !e.marks.contains(n) && !e.lapsed.contains(n);
    let goes = |l: &&Who| matches!(l, Who::Asked(n) if stays(n)) && gate(w, **l);
    let named = leads.iter().filter(goes).max();
    for &n in &ruling.retirements {
        let n = u32::try_from(n).expect("a walk's lead number");
        assert!(
            leads.contains(&Who::Asked(n)) && gate(w, Who::Asked(n)),
            "P7: {}",
            context()
        );
        let for_spare = stays(&n);
        let ruled = e.spare && e.lasted && named == Some(&Who::Asked(n));
        assert!(!for_spare || ruled, "P8: {}", context());
    }
}

#[derive(Clone, Copy, Debug)]
enum Event {
    Accept(u8),
    /// An answer counts, or a task reads the duty's own deadline: in this walk the two write
    /// `may_move` false alike and change nothing else, so they are one event.
    Stop(u8),
    Close(u8),
    Tell(u8),
    /// The move's update reaches the duty, and its end is read: taken, or refused. An end that
    /// is unknown behind an update that landed leaves the same world.
    Land(usize),
    /// The same, with the duty's tell read in the same task.
    LandTold(usize),
    /// An open move's end is unknown and its update has not landed; which move's it is changes
    /// nothing of the world.
    Withhold,
    Join(u32),
    /// The end of an ask's laying is read, its file laid.
    Lay(u32),
    /// A change sets one of a key's three limits, by its place in the entry, to a value.
    Change(u8, usize, u64),
    Remove(u8),
    Time,
}

/// `depth` caps events per path. Limit changes and entry removals share the `changes` budget. A walk
/// accepts duties in its first `keys` keys, and a change gives one of `values` to the limit of its
/// place in the entry, or takes the entry away where the walk `removes` one.
#[derive(Clone, Copy, Debug)]
struct Bounds {
    depth: usize,
    changes: u8,
    keys: u8,
    values: [&'static [u64]; 3],
    removes: bool,
}

impl World {
    fn events(&self, bounds: Bounds) -> Vec<Event> {
        let mut events = Vec::new();
        if self.accepted.iter().sum::<u8>() < DUTIES {
            events.extend((0..bounds.keys).map(Event::Accept));
        }
        for d in self.duties.iter().filter(|d| !d.own.closed) {
            if !d.own.stopped {
                events.push(Event::Stop(d.id));
            }
            events.push(Event::Close(d.id));
        }
        for d in self.duties.iter().filter(|d| d.own != d.told || d.unread) {
            events.push(Event::Tell(d.id));
        }
        for (i, _) in self.sent.iter().enumerate().filter(|(_, s)| !s.done) {
            events.extend([Event::Land(i), Event::LandTold(i)]);
        }
        if self.sent.iter().any(|s| !s.done) {
            events.push(Event::Withhold);
        }
        let unjoined = self.asked.iter().filter(|a| !a.joined);
        events.extend(unjoined.clone().map(|a| Event::Join(a.number)));
        // Where no ask lapses, the end of its laying rules nothing.
        let owed = unjoined.filter(|a| a.laid.is_none() && self.ask_seconds < NEVER);
        events.extend(owed.map(|a| Event::Lay(a.number)));
        for key in 0..2u8 {
            let Some(entry) = self.limits[key as usize].filter(|_| self.changes < bounds.changes)
            else {
                continue;
            };
            let now = [entry.0, entry.1, entry.2];
            for (place, choices) in bounds.values.iter().enumerate() {
                let other = choices.iter().filter(|&&v| v != now[place]);
                events.extend(other.map(|&v| Event::Change(key, place, v)));
            }
            if bounds.removes {
                events.push(Event::Remove(key));
            }
        }
        events.push(Event::Time);
        events
    }

    fn duty(&mut self, id: u8) -> &mut Duty {
        self.duties
            .iter_mut()
            .find(|d| d.id == id)
            .expect("a duty of the walk")
    }

    /// The move `i`'s update at the duty's own record, by `Record::refusal`'s rule: refused where
    /// the duty is closed, where the move expects another version, or where its target holds
    /// the duty.
    fn land(&mut self, i: usize) -> bool {
        let s = self.sent[i].clone();
        let own = &self.duty(s.duty).own;
        if own.closed || own.version != s.expect || own.holder == s.to {
            return false;
        }
        let own = &mut self.duty(s.duty).own;
        own.holder = s.to;
        own.version += 1;
        true
    }

    /// Delivers `event`, and names the key an outside event came in, which ends P9's stretch in
    /// that key alone.
    fn deliver(&mut self, event: Event, floors: &mut Floors) -> Option<u8> {
        let key = match event {
            Event::Accept(key) | Event::Change(key, ..) | Event::Remove(key) => Some(key),
            Event::Stop(id) | Event::Close(id) | Event::Tell(id) => Some(self.key_of(id)),
            _ => None,
        };
        match event {
            Event::Accept(key) => {
                let id = self.accepted.iter().sum::<u8>() + 1;
                self.accepted[key as usize] += 1;
                let (holder, version, stopped, closed) = (Who::Factory(key), 1, false, false);
                let own = Hold {
                    holder,
                    version,
                    stopped,
                    closed,
                };
                let (accepted, told, unread) = (self.now, own.clone(), false);
                self.duties.push(Duty {
                    id,
                    key,
                    accepted,
                    own,
                    told,
                    unread,
                });
            }
            Event::Stop(id) => (self.duty(id).own.stopped, self.duty(id).unread) = (true, true),
            Event::Close(id) => (self.duty(id).own.closed, self.duty(id).unread) = (true, true),
            Event::Tell(id) => {
                let duty = self.duty(id);
                let outside = std::mem::take(&mut duty.unread);
                duty.told = duty.own.clone();
                self.duties.retain(|d| !d.told.closed);
                return key.filter(|_| outside);
            }
            Event::Land(i) | Event::LandTold(i) => {
                let taken = self.land(i);
                self.sent[i].done = true;
                floors.refused += u64::from(!taken);
                if let Event::LandTold(_) = event {
                    return self.deliver(Event::Tell(self.sent[i].duty), floors);
                }
                return None;
            }
            Event::Withhold => {
                floors.unknown += 1;
                return None;
            }
            Event::Join(number) => {
                let lead = self.asked.iter_mut().find(|a| a.number == number);
                lead.expect("an asked lead").joined = true;
                // A lead's joining answers an ask from within: P10's stretch holds it, so it ends
                // no stretch of P9 either.
                return None;
            }
            Event::Lay(number) => {
                let lead = self.asked.iter_mut().find(|a| a.number == number);
                lead.expect("an asked lead").laid = Some(self.now);
                return None;
            }
            Event::Change(key, place, value) => {
                let entry = self.limits[key as usize]
                    .as_mut()
                    .expect("a key with limits");
                *[&mut entry.0, &mut entry.1, &mut entry.2][place] = value;
                self.changes += 1;
            }
            Event::Remove(key) => {
                self.limits[key as usize] = None;
                self.changes += 1;
            }
            Event::Time => {
                self.now += 2;
                return None;
            }
        }
        key
    }

    /// Ends P9's stretch in the key an outside event came in, and in no other key.
    fn end_stretch(&mut self, key: Option<u8>) {
        if let Some(k) = key.map(usize::from) {
            (self.asked_since[k], self.retired_since[k]) = (false, false);
        }
    }

    /// One workflow task behind its events: the record settles the moves its summaries pass and
    /// enters or drops the factory's lead of each key, which stands while a duty's summary names
    /// it or an unsettled move names it as its target; the rule is
    /// evaluated for each key and checked, once for each reading of the key that differs in
    /// what the rule and the checker read; the record takes the rulings.
    fn task(&mut self, floors: &mut Floors, read: &mut Readings) -> [Ruling; 2] {
        let duties = &self.duties;
        let passed = |s: &Sent| {
            duties
                .iter()
                .find(|d| d.id == s.duty)
                .is_none_or(|d| d.told.version > s.expect)
        };
        self.sent.retain(|s| !passed(s));
        for key in 0..2u8 {
            let lead = Who::Factory(key);
            let named = self.duties.iter().any(|d| d.told.holder == lead)
                || self.sent.iter().any(|s| s.to == lead);
            let stood = self.factory[key as usize];
            self.factory[key as usize] = named.then(|| stood.unwrap_or(self.now));
        }
        let rulings = [0u8, 1].map(|key| {
            let reading = self.reading(key);
            let (ruling, e) = (read.entry(reading).or_insert_with(|| {
                let inputs = self.inputs(key);
                let ruling = inputs.rule(self.now);
                let e = checker(self, key);
                check(self, key, &inputs, &ruling, &e);
                (ruling, e)
            }))
            .clone();
            floors.evaluations += 1;
            floors.quiet += u64::from(e.quiet);
            (ruling, e)
        });
        for (key, (ruling, e)) in rulings.iter().enumerate() {
            self.take(key as u8, ruling, e, floors);
        }
        rulings.map(|(ruling, _)| ruling)
    }

    /// The record takes one key's ruling: each transfer a move, each ask a lead under the next
    /// number, each retirement off the record, and the spare moment, the bound and the marks
    /// kept, as the checker keeps its own. Holds P9: in one key, over a stretch with no outside
    /// event and no lapse of an ask, no retirement follows an ask and no ask a retirement.
    fn take(&mut self, key: u8, ruling: &Ruling, e: &Expected, floors: &mut Floors) {
        let k = key as usize;
        let lapses = !e.lapsed.is_empty();
        self.end_stretch(lapses.then_some(key));
        let stretch = (self.asked_since[k], self.retired_since[k]);
        let retires = !ruling.retirements.is_empty();
        assert!(
            !(stretch.0 && retires),
            "P9, an ask then a retirement: {ruling:#?} in {self:#?}"
        );
        assert!(
            !(stretch.1 && ruling.ask > 0),
            "P9, a retirement then an ask: {ruling:#?} in {self:#?}"
        );
        for m in &ruling.transfers {
            let (from, to) = (who(&m.from), who(&m.to));
            if let Who::Asked(n) = from {
                let emptied = e.leaving.contains(&n) && !e.marks.contains(&n);
                let lead = self
                    .asked
                    .iter_mut()
                    .find(|a| a.number == n)
                    .expect("a source");
                lead.emptied |= emptied;
            }
            let (duty, expect, done) = (number(&m.request), m.expect, false);
            self.sent.push(Sent {
                duty,
                from,
                to,
                expect,
                done,
            });
            // No duty's own record reads the target past `held_at_most` by the rule's moves alone:
            // the duties whose own records name it and the moves on their way there fit.
            let held = self.limits[k].expect("a key with limits").1;
            let at_target = |d: &&Duty| !d.own.closed && d.own.holder == to;
            let coming = |s: &&Sent| s.to == to && !s.done;
            let reach = self.duties.iter().filter(at_target).count()
                + self.sent.iter().filter(coming).count();
            assert!(
                reach as u64 <= held,
                "a move takes {to:?} past its limit: {self:#?}"
            );
        }
        floors.transfers[k] += ruling.transfers.len() as u64;
        floors.asks[k] += u64::from(ruling.ask > 0);
        floors.asks_in_a_lapse += u64::from(ruling.ask > 0 && lapses);
        floors.asks_behind_a_lapse += u64::from(ruling.ask > 0 && self.lapsed[k]);
        self.lapsed[k] = lapses;
        for _ in 0..ruling.ask {
            let numbers = self.asked.iter().filter(|a| a.key == key).map(|a| a.number);
            let number = numbers.max().unwrap_or(10 * u32::from(key)) + 1;
            let (joined, emptied, laid) = (false, false, None);
            self.asked.push(Asked {
                key,
                number,
                laid,
                joined,
                emptied,
            });
        }
        for &n in &ruling.retirements {
            let place = self.asked.iter().position(|a| u64::from(a.number) == n);
            let lead = self.asked.remove(place.expect("a retired lead"));
            let later = |a: &Asked| a.key == key && a.number > lead.number;
            match self.limits[k] {
                None => floors.by_removed_entry += 1,
                Some(_) if e.marks.contains(&lead.number) => floors.by_lowered_bound += 1,
                Some(_) if e.lapsed.contains(&lead.number) => floors.by_lapse += 1,
                Some((_, _, span)) => {
                    floors.by_spare += 1;
                    floors.lapses_beside_spare += u64::from(lapses);
                    floors.by_spare_behind_transfer += u64::from(lead.emptied && span > 0);
                    floors.by_spare_ahead += u64::from(self.asked.iter().any(later));
                }
            }
        }
        // The record keeps D5's moment from the ruling: none behind a task without spare or where
        // spare does not hold for the leads that remain, this task's behind an ask or a retirement
        // where it does, and else the one that stood.
        let starts = ruling.ask > 0 || retires;
        let now = self.now;
        let marked = ruling
            .marked
            .iter()
            .map(|&n| u32::try_from(n).expect("a number"))
            .collect();
        let record = &mut self.record[k];
        record.since = match (ruling.spare_stands, starts) {
            (false, _) => None,
            (true, true) => Some(now),
            (true, false) => record.since.or(Some(now)),
        };
        (record.bound, record.marked) = (ruling.bound, marked);
        // The checker keeps its own from its own reading, in D5's words: the moment of the first
        // task of the unbroken run of spare, which its own ask or retirement starts again, and which
        // ends where spare does not hold for the leads that remain behind its retirements.
        let checker = &mut self.checker[k];
        let again = e.ask > 0 || !e.retire.is_empty();
        let stood = checker.since.filter(|_| !again);
        checker.since = e.stands.then(|| stood.unwrap_or(now));
        (checker.bound, checker.marked) = (e.bound, e.marks.clone());
        self.asked_since[k] |= ruling.ask > 0;
        self.retired_since[k] |= retires;
        self.end_stretch(lapses.then_some(key));
    }

    /// The same world with its numbers, moments and versions renamed in their order, so that two
    /// worlds the rule cannot tell apart are one: each key's asked leads numbered in their order
    /// from 1 and 11, so that each key's numbers stand apart from the other key's, the present
    /// moment at [`NOW`], each acceptance at its duty's id, which is its place in the order of
    /// acceptance, a spare moment kept no further back than 2 seconds, the longest span, and each
    /// duty's versions from 1.
    fn canonical(mut self) -> World {
        let live: Vec<(u8, u32)> = self.asked.iter().map(|a| (a.key, a.number)).collect();
        let renumber = |n: u32| {
            let (key, _) = *live.iter().find(|(_, m)| *m == n)?;
            let place = live.iter().filter(|(k, m)| *k == key && *m <= n).count() as u32;
            Some(10 * u32::from(key) + place)
        };
        let rename = |w: Who| match w {
            Who::Asked(n) => Who::Asked(renumber(n).expect("a lead on record")),
            factory => factory,
        };
        for a in &mut self.asked {
            a.number = renumber(a.number).expect("a lead on record");
            // An answered ask's age rules nothing; else an age past `ask_seconds` rules as that one.
            let laid = a.laid.filter(|_| !a.joined);
            a.laid = laid.map(|laid| NOW - (self.now - laid).min(self.ask_seconds));
        }
        for d in &mut self.duties {
            (d.own.holder, d.told.holder) = (rename(d.own.holder), rename(d.told.holder));
        }
        for s in &mut self.sent {
            (s.from, s.to) = (rename(s.from), rename(s.to));
        }
        let now = self.now;
        for memory in self.record.iter_mut().chain(self.checker.iter_mut()) {
            memory.marked = memory.marked.iter().filter_map(|&n| renumber(n)).collect();
            // Every span of the walk is 0 or 2 seconds, so a moment 2 seconds back or more rules
            // as one 2 seconds back.
            memory.since = memory.since.map(|since| NOW - (now - since).min(2));
        }
        for d in &mut self.duties {
            // The ids stand in the order of acceptance, so a duty's place in that order is its id.
            d.accepted = u64::from(d.id);
            let expects = self
                .sent
                .iter()
                .filter(|s| s.duty == d.id)
                .map(|s| s.expect);
            let base = expects
                .chain([d.own.version, d.told.version])
                .min()
                .unwrap_or(1)
                - 1;
            (d.own.version, d.told.version) = (d.own.version - base, d.told.version - base);
            for s in self.sent.iter_mut().filter(|s| s.duty == d.id) {
                s.expect -= base;
            }
        }
        // Each key has one lead the factory named, so its moment orders no lead.
        self.factory = self.factory.map(|since| since.map(|_| 0));
        self.now = NOW;
        self
    }
}

/// A seven-event path reaches the retirement by spare after a transfer empties the leaving lead
/// and its `spare_seconds` interval elapses.
const BOUNDS: Bounds = Bounds {
    depth: 7,
    changes: 1,
    keys: 2,
    values: [&[1, 2, 3], &[1, 2], &[0, 2]],
    removes: true,
};

/// Every world the walk reached, with what it counted and how long it took.
struct Walk {
    worlds: Vec<World>,
    floors: Floors,
    elapsed: Duration,
}

/// The walk of the two keys, once for the tests that read it.
fn walk() -> &'static Walk {
    static WALK: std::sync::OnceLock<Walk> = std::sync::OnceLock::new();
    WALK.get_or_init(|| explore(World::start(), BOUNDS))
}

/// Every world that a path of `bounds` reaches from `first`.
fn explore(first: World, bounds: Bounds) -> Walk {
    let started = Instant::now();
    let (mut floors, mut read) = (Floors::default(), Readings::new());
    let mut seen: HashSet<World> = HashSet::from([first.clone()]);
    // The worlds a task has been evaluated on: a second delivery that leaves one of them is the same
    // task again.
    let mut tasked: HashSet<World> = HashSet::new();
    let mut worlds = vec![first];
    let mut frontier = 0..worlds.len();
    for _ in 0..bounds.depth {
        let mut reached = Vec::new();
        for w in &worlds[frontier.clone()] {
            for event in w.events(bounds) {
                let mut next = w.clone();
                let key = next.deliver(event, &mut floors);
                next.end_stretch(key);
                let mut next = next.canonical();
                if !tasked.insert(next.clone()) {
                    continue;
                }
                next.task(&mut floors, &mut read);
                let next = next.canonical();
                if seen.insert(next.clone()) {
                    reached.push(next);
                }
            }
        }
        frontier = worlds.len()..worlds.len() + reached.len();
        worlds.extend(reached);
    }
    let elapsed = started.elapsed();
    Walk {
        worlds,
        floors,
        elapsed,
    }
}

#[test]
fn the_rule_holds_p1_to_p12_and_the_checker_s_rulings_over_every_order_of_the_world() {
    let walk = walk();
    let f = &walk.floors;
    eprintln!(
        "the walk: {} worlds, {} evaluations, {:?}; {f:?}",
        walk.worlds.len(),
        f.evaluations,
        walk.elapsed
    );
    for key in 0..2 {
        assert!(
            f.transfers[key] > 0 && f.asks[key] > 0,
            "key {key} counts no transfer or no ask"
        );
    }
    let named = [
        (f.by_spare, "retirement by spare"),
        (
            f.by_spare_behind_transfer,
            "retirement by spare behind a transfer off the leaving lead, over a span",
        ),
        (f.by_lowered_bound, "retirement by a lowered bound"),
        (f.by_removed_entry, "retirement behind a removed entry"),
        (f.refused, "refused move"),
        (f.unknown, "unknown move"),
        (f.quiet, "quiet evaluation"),
    ];
    for (count, floor) in named {
        assert!(count > 0, "the walk counts no {floor}");
    }
}

/// One evaluation of a stretch of its own: behind every move's end taken, every tell read, every
/// asked lead joined and time past the longest span. It gives the world behind it, the duties
/// its transfers name and whether it was quiet.
fn settle(w: &World, floors: &mut Floors, read: &mut Readings) -> (World, Vec<String>, bool) {
    let mut w = w.clone();
    for i in 0..w.sent.len() {
        if !w.sent[i].done {
            w.deliver(Event::Land(i), floors);
        }
    }
    let ids: Vec<u8> = w.duties.iter().map(|d| d.id).collect();
    for id in ids {
        let key = w.deliver(Event::Tell(id), floors);
        w.end_stretch(key);
    }
    let unjoined = w.asked.iter().filter(|a| !a.joined).map(|a| a.number);
    for number in unjoined.collect::<Vec<_>>() {
        w.deliver(Event::Join(number), floors);
    }
    w.now += 3;
    let rulings = w.task(floors, read);
    let moved = rulings
        .iter()
        .flat_map(|r| &r.transfers)
        .map(|m| m.request.clone());
    let quiet = |r: &Ruling| r.transfers.is_empty() && r.ask == 0 && r.retirements.is_empty();
    (w.canonical(), moved.collect(), rulings.iter().all(quiet))
}

/// Each world's evaluation of a stretch, once: many stretches meet in one world.
type Steps = HashMap<World, (World, Vec<String>, bool)>;

/// Walks the stretch of ten evaluations from `start`: the last one is quiet, every move has
/// settled, and no two transfers name one duty.
fn stretch(start: &World, steps: &mut Steps, floors: &mut Floors, read: &mut Readings) {
    let mut w = start.clone();
    let mut moved: Vec<String> = Vec::new();
    let mut quiet = false;
    for _ in 0..10 {
        let step = match steps.get(&w) {
            Some(step) => step.clone(),
            None => {
                let step = settle(&w, floors, read);
                steps.insert(w, step.clone());
                step
            }
        };
        for request in &step.1 {
            assert!(
                !moved.contains(request),
                "a stretch moves {request} twice from {start:#?}"
            );
            moved.push(request.clone());
        }
        (w, quiet) = (step.0, step.2);
    }
    assert!(
        quiet,
        "the stretch's last evaluation is not quiet from {start:#?}"
    );
    assert!(
        w.sent.is_empty(),
        "a move outlives the stretch from {start:#?}"
    );
}

#[test]
fn from_every_world_a_stretch_of_its_own_ends_quiet_with_every_move_settled() {
    let (mut floors, mut read, mut steps) = (Floors::default(), Readings::new(), Steps::new());
    for start in &walk().worlds {
        stretch(start, &mut steps, &mut floors, &mut read);
    }
}

#[test]
fn an_ask_lapses_over_every_order_of_a_world_of_one_key() {
    let started = Instant::now();
    let first = World {
        limits: [Some((3, 1, 2)), None],
        ask_seconds: 2,
        ..World::start()
    };
    let bounds = Bounds {
        depth: 7,
        changes: 1,
        keys: 1,
        values: [&[], &[3], &[]],
        removes: false,
    };
    let walk = explore(first, bounds);
    let f = &walk.floors;
    let named = [
        (f.by_lapse, "retirement by a lapse"),
        (f.asks_in_a_lapse, "ask in a lapse's own evaluation"),
        (
            f.asks_behind_a_lapse,
            "ask in the evaluation behind a lapse",
        ),
        (f.lapses_beside_spare, "lapse beside a retirement for spare"),
    ];
    for (count, floor) in named {
        assert!(count > 0, "the lapse's walk counts no {floor}");
    }
    let (mut floors, mut read, mut steps) = (Floors::default(), Readings::new(), Steps::new());
    for start in &walk.worlds {
        stretch(start, &mut steps, &mut floors, &mut read);
    }
    eprintln!(
        "the lapse's walk: {} worlds in {:?}, with their stretches {:?}; {f:?}",
        walk.worlds.len(),
        walk.elapsed,
        started.elapsed()
    );
}

/// Every start of the first key with the factory's lead and two asked ones that serve, under
/// `leads_at_most` 3 and a span of 2 seconds, where each of the three holds 0 to `held_at_most`
/// duties and each duty may move or not.
fn seeds(held_at_most: u64) -> Vec<World> {
    let loads: Vec<Vec<bool>> = (0..=held_at_most)
        .flat_map(|held| (0..1u8 << held).map(move |free| (held, free)))
        .map(|(held, free)| (0..held).map(|place| free >> place & 1 == 1).collect())
        .collect();
    let seed = |held: [&Vec<bool>; 3]| {
        let mut w = World::start();
        w.limits[0] = Some((3, held_at_most, 2));
        w.asked = Vec::from([1, 2].map(|number| Asked {
            key: 0,
            number,
            laid: None,
            joined: true,
            emptied: false,
        }));
        let leads = [Who::Factory(0), Who::Asked(1), Who::Asked(2)];
        let duties = leads
            .into_iter()
            .zip(held)
            .flat_map(|(l, free)| free.iter().map(move |f| (l, f)));
        for (id, (holder, free)) in (1..).zip(duties) {
            let own = Hold {
                holder,
                version: 1,
                stopped: !free,
                closed: false,
            };
            w.duties.push(Duty {
                id,
                key: 0,
                accepted: u64::from(id),
                told: own.clone(),
                own,
                unread: false,
            });
        }
        w
    };
    let mut seeds = Vec::new();
    for ada in &loads {
        for first in &loads {
            seeds.extend(loads.iter().map(|second| seed([ada, first, second])));
        }
    }
    seeds
}

#[test]
fn from_every_seed_spare_retires_the_last_asked_lead_the_gate_lets_go() {
    for held_at_most in 1..=3 {
        let started = Instant::now();
        let (mut floors, mut read) = (Floors::default(), Readings::new());
        let seeds = seeds(held_at_most);
        // The seeds whose stretch retires for spare an asked lead ahead of the last asked one.
        let mut ahead = 0;
        for seed in &seeds {
            let stood = floors.by_spare_ahead;
            stretch(seed, &mut Steps::new(), &mut floors, &mut read);
            ahead += u64::from(floors.by_spare_ahead > stood);
        }
        eprintln!(
            "held_at_most {held_at_most}: {} seeds, {ahead} retire a lead ahead, {:?}; {floors:?}",
            seeds.len(),
            started.elapsed()
        );
        assert!(
            ahead > 0,
            "no seed at held_at_most {held_at_most} retires a lead ahead of the last asked one"
        );
    }
}
