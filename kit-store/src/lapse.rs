//! A release that waits for the campaign's own word lapses three days behind the first pass in which nothing but that word was lacking. The
//! campaign stays on what it has, and the wait holds no other host. The word still opens the release, and the next one asks anew.

use crate::lay::Lay;
use crate::text::{parse_rfc3339, rfc3339};
use crate::waits;
use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime};

pub const LASTS: Duration = Duration::from_secs(3 * 24 * 3600);

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Owes {
    pub since: String,
    /// None: the release came by `ship --urgent`, so its wait stands until the word comes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lapses: Option<String>,
}

pub fn past(end: &str) -> bool {
    parse_rfc3339(end).is_some_and(|end| end <= SystemTime::now())
}

impl Owes {
    /// What the campaign owes behind LAY. A pass in which the lay waits for something else ends the wait that LAST tells of, as one does whose
    /// go file nobody reads: the campaign can have written its word there. A wait that began without an end keeps none, also where the
    /// state that names the urgent releases was lost since.
    pub fn of(lay: &Lay, last: Option<&Owes>, urgent: bool) -> Option<Owes> {
        let owed = match lay {
            Lay::Asks(asks) => !asks.lacks.as_deref().is_some_and(waits::unread),
            Lay::Waits(why) => waits::for_a_line(why),
            _ => false,
        };
        let now = SystemTime::now();
        let since = last.map_or_else(|| rfc3339(now), |last| last.since.clone());
        let end = parse_rfc3339(&since).unwrap_or(now) + LASTS;
        let urgent = urgent || last.is_some_and(|last| last.lapses.is_none());
        owed.then(|| Owes {
            since,
            lapses: (!urgent).then(|| rfc3339(end)),
        })
    }

    /// The time at which the wait has lapsed.
    pub fn lapsed(&self) -> Option<&str> {
        self.lapses.as_deref().filter(|end| past(end))
    }
}
