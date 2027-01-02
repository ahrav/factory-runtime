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

pub fn works(why: &str) -> bool {
    waits::of_lay(why) == Kind::Time && !why.starts_with("keeps the campaign's word: ")
}

fn stands(lay: &Lay, busy: Option<&str>) -> bool {
    match lay {
        Lay::Both(_) => true,
        // An unread campaign word may already contain a refusal.
        Lay::Waits(why) if waits::unread(why) => false,
        Lay::Waits(why) if why.starts_with("keeps the campaign's word: ") => false,
        Lay::Waits(why) => match waits::of_lay(why) {
            Kind::Time => busy.is_some_and(|since| pass::overdue(since, why)),
            kind => kind != Kind::Hand,
        },
        _ => false,
    }
}

impl Owes {
    pub fn of(lay: &Lay, last: Option<&Refusal>, busy: Option<&str>, own: bool) -> Option<Owes> {
        let word = asks_for_a_word(lay);
        let last = last.filter(|last| last.asks_for_a_word() == word);
        let last = last.and_then(|last| last.owes.as_ref());
        let last = last.filter(|last| !word || last.lapses.is_some());
        let stands = word || stands(lay, busy);
        let paused = busy.is_some() && last.is_some();
        if !word && own || !stands && !paused {
            return None;
        }
        let now = SystemTime::now();
        let since = last.map_or_else(|| rfc3339(now), |last| last.since.clone());
        let end = match busy {
            Some(_) => last.and_then(|last| parse_rfc3339(last.lapses.as_ref()?)),
            None => parse_rfc3339(&since).map(|since| since + LASTS),
        };
        let lapses = stands.then(|| rfc3339(end.unwrap_or(now + LASTS)));
        Some(Owes { since, lapses })
    }
}
