use crate::lay::{Lay, Refusal};
use crate::pass;
use crate::text::{parse_rfc3339, rfc3339};
use crate::waits::{self, Kind};
use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime};

pub const LASTS: Duration = Duration::from_secs(3 * 24 * 3600);

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Owes {
    pub since: String,
    /// When the previous wait omits `lapses`, `Owes::of` starts a qualifying wait at the current time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lapses: Option<String>,
}

pub fn past(end: &str) -> bool {
    parse_rfc3339(end).is_some_and(|end| end <= SystemTime::now())
}

/// A wait for the campaign's own word ends at `end`. Other waits end when `end` has passed and the last look (`at`) occurred at or after `end`.
pub fn over(end: &str, at: &str, word: bool) -> bool {
    past(end) && (word || at >= end)
}

fn asks_for_a_word(lay: &Lay) -> bool {
    match lay {
        Lay::Asks(asks) => !asks.lacks.as_deref().is_some_and(waits::unread),
        Lay::Waits(why) => waits::for_a_line(why),
        _ => false,
    }
}

fn stands(lay: &Lay, since: &str, busy: bool) -> bool {
    match lay {
        Lay::Both(_) => true,
        // An unread campaign word may already contain a refusal.
        Lay::Waits(why) if waits::unread(why) => false,
        Lay::Waits(why) if why.starts_with("keeps the campaign's word: ") => false,
        Lay::Waits(why) => match waits::of_lay(why) {
            Kind::Time => busy && pass::overdue(since, why),
            kind => kind != Kind::Hand,
        },
        _ => false,
    }
}

impl Owes {
    pub fn of(lay: &Lay, last: Option<&Refusal>, since: &str, own: bool) -> Option<Owes> {
        let word = asks_for_a_word(lay);
        let last = last.filter(|last| last.asks_for_a_word() == word);
        let busy = last.is_some_and(|last| waits::of_lay(&last.why) == Kind::Time);
        if !word && (own || !stands(lay, since, busy)) {
            return None;
        }
        let last = last.and_then(|last| last.owes.as_ref());
        let last = last.filter(|last| last.lapses.is_some());
        let now = SystemTime::now();
        let since = last.map_or_else(|| rfc3339(now), |last| last.since.clone());
        let end = parse_rfc3339(&since).unwrap_or(now) + LASTS;
        let lapses = Some(rfc3339(end));
        Some(Owes { since, lapses })
    }
}
