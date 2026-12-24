//! The record's members by key, kept beside them. Each change of a duty, a lead or a move changes
//! its own entries here and marks the keys to rule again, so a task walks what its events reached
//! and not every member. The view is
//! a function of the members and of what changed since the record was last read; no carried form
//! holds it, and a record read back makes it anew at its next task ([`View::of`]).

use std::collections::{BTreeMap, BTreeSet};
use std::time::SystemTime;

use super::{Key, Lead, Moving, Record, Ruled};
use crate::update::record::Summary;

/// How often each name stands; a name that stands nowhere has no entry.
type Counts = BTreeMap<String, u64>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct View {
    /// Whether the view holds the members: not in a record that is new or was just read back.
    pub made: bool,
    /// Each key with an open duty, a lead or an unsettled move.
    pub places: BTreeMap<Key, Place>,
    /// How often the open duties name each holder and the unsettled moves name each lead, over
    /// every key.
    pub names: Counts,
    /// The open duties by `closes_by`.
    pub closing: BTreeSet<(SystemTime, String)>,
    /// The count of each asked lead's entering, by its number.
    pub asked: BTreeMap<u64, u64>,
    /// Each duty's unsettled moves, by the counts of their entering.
    pub flights: BTreeMap<String, BTreeSet<u64>>,
    /// The duties whose summary was set or dropped since the record was last read.
    pub stirred: BTreeSet<String>,
    /// Each key with a name that a duty or a move of the key held and let go since then.
    pub left: BTreeSet<(Key, String)>,
    /// The keys to rule at the next evaluation, and whether that is every key.
    pub dirty: BTreeSet<Key>,
    pub all: bool,
    /// The kept ends of the spare spans, each with its key.
    pub spans: BTreeSet<(SystemTime, Key)>,
    /// The earliest lapse of each key with an ask that stands unanswered, with its key.
    pub lapses: BTreeSet<(SystemTime, Key)>,
    /// The keys of the asked leads, not retired, that serve under each name.
    pub serving: BTreeMap<String, BTreeSet<Key>>,
    /// The time of the last evaluation.
    pub last: Option<SystemTime>,
}

/// What the view holds of one key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Place {
    /// The open duties, and how many name each holder.
    pub duties: BTreeSet<String>,
    pub held: Counts,
    /// The unsettled moves, and how many go toward each name.
    pub moves: BTreeSet<u64>,
    pub toward: Counts,
    /// The leads, and how many that are not retired serve under each name.
    pub leads: BTreeSet<u64>,
    pub served: Counts,
    /// The key's moment in the view's `lapses`.
    pub lapse: Option<SystemTime>,
}

/// Puts `item` into `set` where it `stands`, and else takes it out.
fn put<T: Ord>(set: &mut BTreeSet<T>, item: T, stands: bool) {
    if stands {
        set.insert(item);
    } else {
        set.remove(&item);
    }
}

/// Counts one more of `name` where it `stands`, and else one fewer.
fn count(counts: &mut Counts, name: &str, stands: bool) {
    let was = counts.remove(name).unwrap_or(0);
    let is = if stands {
        was + 1
    } else {
        was.saturating_sub(1)
    };
    if is > 0 {
        counts.insert(name.to_owned(), is);
    }
}

impl View {
    /// The view of the members of `record`, with every duty stirred and every lead's and every
    /// move's name to be read, so that the next reading is a whole one, and every key marked.
    pub fn of(record: &Record) -> View {
        let mut view = View {
            made: true,
            all: true,
            ..View::default()
        };
        for duty in record.duties.values() {
            view.duty(duty, true);
        }
        for (&entry, moving) in &record.moves {
            view.moving(entry, moving, true);
            view.stirred.insert(moving.change.request.clone());
        }
        for (&entry, lead) in &record.leads {
            view.lead(entry, lead, true);
            view.left
                .extend(lead.name.clone().map(|name| (lead.key(), name)));
        }
        for (key, ruled) in &record.keys {
            view.spans.extend(ruled.due.map(|due| (due, key.clone())));
        }
        for key in view.places.keys().cloned().collect::<Vec<Key>>() {
            view.wait(&key, view.lapse(record, &key));
        }
        view
    }

    /// The earliest lapse of the asks of `key` that stand with no counted answer, by the limits of
    /// `record`.
    pub fn lapse(&self, record: &Record, key: &Key) -> Option<SystemTime> {
        let limit = record.requested()?.limit(&key.0, &key.1)?;
        let leads = self.places.get(key)?.leads.iter();
        let leads = leads.filter_map(|entry| record.leads.get(entry));
        let waits = leads.filter(|l| l.name.is_none() && l.retired_at.is_none());
        waits.filter_map(|l| limit.lapse(l.laid_at()?)).min()
    }

    /// `lapse` takes the place of the moment that `key` kept in `lapses`, which marks nothing.
    pub fn wait(&mut self, key: &Key, lapse: Option<SystemTime>) {
        let Some(place) = self.places.get_mut(key) else {
            return;
        };
        if let Some(stood) = std::mem::replace(&mut place.lapse, lapse) {
            self.lapses.remove(&(stood, key.clone()));
        }
        self.lapses.extend(lapse.map(|lapse| (lapse, key.clone())));
    }

    /// Changes the entries of `key` by `change`, marks the key, and keeps no place that holds
    /// nothing.
    fn place(&mut self, key: Key, change: impl FnOnce(&mut Place)) {
        self.dirty.insert(key.clone());
        let mut place = self.places.remove(&key).unwrap_or_default();
        change(&mut place);
        if place != Place::default() {
            self.places.insert(key, place);
        }
    }

    /// What the record keeps of `key` turns from `stood` to `kept`, which marks the key.
    pub fn keep(&mut self, key: &Key, stood: &Ruled, kept: &Ruled) {
        if stood == kept {
            return;
        }
        for (ruled, stands) in [(stood, false), (kept, true)] {
            if let Some(end) = ruled.due {
                put(&mut self.spans, (end, key.clone()), stands);
            }
        }
        self.dirty.insert(key.clone());
    }

    /// Counts a duty or a move that holds `name`, and marks each key with an asked lead of that
    /// name where the first one comes or the last one goes.
    fn name(&mut self, name: &str, stands: bool) {
        let stood = self.names.contains_key(name);
        count(&mut self.names, name, stands);
        if stood != self.names.contains_key(name) {
            let keys = self.serving.get(name).into_iter().flatten();
            self.dirty.extend(keys.cloned());
        }
    }

    /// The entries of `duty`, whose summary enters the record where it `stands` and else leaves.
    pub fn duty(&mut self, duty: &Summary, stands: bool) {
        let (key, request) = (key_of(duty), &duty.request);
        self.stirred.insert(request.clone());
        put(&mut self.closing, (duty.closes_by, request.clone()), stands);
        if let Some(holder) = &duty.holder {
            self.name(holder, stands);
            if !stands {
                self.left.insert((key.clone(), holder.clone()));
            }
        }
        self.place(key, |place| {
            put(&mut place.duties, request.clone(), stands);
            if let Some(holder) = &duty.holder {
                count(&mut place.held, holder, stands);
            }
        });
    }

    /// `later` takes the place of `earlier`, the same duty's summary. The later holder's name counts
    /// once more meanwhile, so a name that both hold is neither let go nor taken, and marks no other
    /// key.
    pub fn retell(&mut self, earlier: &Summary, later: &Summary) {
        let holder = later.holder.as_deref();
        holder.inspect(|name| self.name(name, true));
        self.duty(earlier, false);
        self.duty(later, true);
        holder.inspect(|name| self.name(name, false));
    }

    /// The entries of `moving`, the `entry`th to enter, which enters the record where it `stands`
    /// and else settles.
    pub fn moving(&mut self, entry: u64, moving: &Moving, stands: bool) {
        let key = (moving.scope.clone(), moving.responsibility.clone());
        let change = &moving.change;
        for name in [&change.from, &change.to] {
            self.name(name, stands);
        }
        let mut flights = self.flights.remove(&change.request).unwrap_or_default();
        put(&mut flights, entry, stands);
        if !flights.is_empty() {
            self.flights.insert(change.request.clone(), flights);
        }
        if !stands {
            self.left.insert((key.clone(), change.to.clone()));
        }
        self.place(key, |place| {
            put(&mut place.moves, entry, stands);
            count(&mut place.toward, &change.to, stands);
        });
    }

    /// The entries of `lead` as it reads, the `entry`th to enter, which enters the record where
    /// it `stands` and else leaves. A lead that changes leaves as it read and enters as it reads.
    pub fn lead(&mut self, entry: u64, lead: &Lead, stands: bool) {
        if let Some(number) = lead.number {
            self.asked.remove(&number);
            if stands {
                self.asked.insert(number, entry);
            }
            if let (None, Some(name)) = (lead.retired_at, &lead.name) {
                let mut keys = self.serving.remove(name).unwrap_or_default();
                put(&mut keys, lead.key(), stands);
                if !keys.is_empty() {
                    self.serving.insert(name.clone(), keys);
                }
            }
        }
        self.place(lead.key(), |place| {
            put(&mut place.leads, entry, stands);
            if let (None, Some(name)) = (lead.retired_at, &lead.name) {
                count(&mut place.served, name, stands);
            }
        });
    }
}

/// The key of `duty`.
pub(super) fn key_of(duty: &Summary) -> Key {
    (duty.scope.clone(), duty.responsibility.clone())
}
