//! `Kind` identifies what ends a trial wait in machine-readable reports. `of` infers it from a sentence.

use crate::lay;
use crate::pass::{last_line, moment, older};
use crate::text::{parse_rfc3339, rfc3339};
use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime};

/// `Ord` ranks the kinds by urgency, so `max` selects the wait of a release that needs attention first.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Deserialize, Serialize)]
#[serde(rename_all = "lowercase", from = "String")]
pub enum Kind {
    /// The clock, more uses, the next pass or the end of the campaign's present work.
    Time,
    /// The end of another release of the kit.
    Release,
    /// The campaign's driver, by a word, a pin or a go.
    Campaign,
    /// The publisher, by `lift`, `stop` or a later release.
    Publisher,
    Channel,
    Host,
    Unknown,
    /// The agent that holds the campaign, which repairs a conflict or a fault.
    Hand,
}

impl Kind {
    pub fn calm(self) -> bool {
        self <= Kind::Release
    }
}

pub fn of_fault(part: &str) -> Kind {
    match part.starts_with("channel for ") {
        true => Kind::Channel,
        false => Kind::Hand,
    }
}

pub fn begun(why: &str) -> Option<&str> {
    let (_, rest) = why.split_once(" since ")?;
    let at = rest.split([',', ' ']).next()?;
    let at = at.trim_end_matches(':');
    parse_rfc3339(at).map(|_| at)
}

/// `stale` considers a parsed end when it falls on or before `since + FAR`.
const FAR: Duration = Duration::from_secs(7 * 24 * 3600);

pub fn end(why: &str) -> Option<String> {
    let word = why.split_once(". It ends by itself then");
    if let Some((_, at)) = word.and_then(|(word, _)| word.rsplit_once(" until ")) {
        return parse_rfc3339(at).map(rfc3339);
    }
    let why = why.strip_prefix("its files wait: ").unwrap_or(why);
    let mut words = last_line(why)?.split_whitespace();
    let later = words.next() == Some("later");
    words.next().filter(|_| later).and_then(moment).map(rfc3339)
}

pub fn stale(since: &str, end: Option<&str>, bound: Duration) -> bool {
    let near = parse_rfc3339(since).map(|since| since + FAR);
    let end = end.and_then(parse_rfc3339);
    let end = end.filter(|end| near.is_some_and(|near| *end <= near));
    older(since, bound) && end.is_none_or(|end| end + bound <= SystemTime::now())
}

impl From<String> for Kind {
    fn from(word: String) -> Kind {
        match word.as_str() {
            "time" => Kind::Time,
            "release" => Kind::Release,
            "campaign" => Kind::Campaign,
            "publisher" => Kind::Publisher,
            "channel" => Kind::Channel,
            "host" => Kind::Host,
            "hand" => Kind::Hand,
            _ => Kind::Unknown,
        }
    }
}

/// `host` is `None` for a wait of the whole channel. Text output uses `said`; serialized reports use `why`.
#[derive(Clone, Debug, Serialize)]
pub struct Wait {
    host: Option<String>,
    pub kind: Kind,
    why: String,
    since: Option<String>,
    #[serde(skip)]
    pub said: String,
    #[serde(skip)]
    pub timed: bool,
    #[serde(skip)]
    pub later: Vec<(usize, u64)>,
    /// The campaign let the offer lapse, and no host that could prove the release is left.
    #[serde(skip)]
    pub lapsed: bool,
}

impl Wait {
    pub fn of(kind: Kind, why: String) -> Wait {
        Wait {
            host: None,
            kind,
            said: why.clone(),
            timed: false,
            why,
            since: None,
            later: Vec::new(),
            lapsed: false,
        }
    }

    pub fn at(host: &str, kind: Kind, why: &str) -> Wait {
        Wait {
            host: Some(host.to_owned()),
            ..Wait::of(kind, format!("{host}: {why}"))
        }
    }

    pub fn host(&self) -> Option<&str> {
        self.host.as_deref()
    }

    pub fn lapsed(self) -> Wait {
        let lapsed = true;
        Wait { lapsed, ..self }
    }

    pub fn since(self, since: Option<&str>) -> Wait {
        let since = since.map(str::to_owned);
        Wait { since, ..self }
    }
}

pub fn said(waits: &[Wait]) -> Vec<String> {
    waits.iter().map(|wait| wait.said.clone()).collect()
}

/// `of_lay` uses these diagnostic phrases to give `Kind::Hand` precedence over `Kind::Campaign` and `Kind::Time`.
pub fn unread(text: &str) -> bool {
    text.contains(", so nobody reads ")
        || text.contains(", so nobody can say whether it holds a lay")
}

/// Whether a line `rest: KIT N` of the campaign is all that the lay waits for.
pub fn for_a_line(why: &str) -> bool {
    why.starts_with("keeps the campaign's pins: ")
        || why.starts_with("a program of the campaign holds the sum of a file ")
}

pub fn of_lay(why: &str) -> Kind {
    if why.starts_with("exit status: ") {
        if why.chars().count() >= lay::REASON {
            return Kind::Unknown;
        }
        let last = last_line(why).unwrap_or_default();
        let mut words = last.split_whitespace();
        let keeps = words.next() == Some("keeps") && words.next().is_some();
        return match keeps {
            _ if unread(last) => Kind::Hand,
            true => Kind::Campaign,
            false => Kind::Time,
        };
    }
    let starts = |start: &str| why.starts_with(start);
    if starts("keeps the campaign's word: ") {
        return match why.contains(". It ends by itself then") {
            _ if unread(why) => Kind::Hand,
            true => Kind::Time,
            false => Kind::Campaign,
        };
    }
    if for_a_line(why) || starts("release ") && why.ends_with(" waits for the campaign's go") {
        return Kind::Campaign;
    }
    if starts("the campaign and this release both changed ")
        || starts("the campaign's words do not read: ")
    {
        return Kind::Hand;
    }
    match starts("a file has arrived in ") || why.ends_with(" changed during the lay") {
        true => Kind::Time,
        false => Kind::Unknown,
    }
}

fn behind_number<'a>(text: &'a str, start: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(start)?;
    let more = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    (more.len() < rest.len()).then_some(more)
}

pub fn of(why: &str) -> Kind {
    if let Some(lay) = why.strip_prefix("its files wait: ") {
        return match lay.starts_with("exit status: ") {
            true => Kind::Unknown,
            false => of_lay(lay),
        };
    }
    let fault = why.strip_prefix("a fault since ");
    if let Some((at, _)) = fault.and_then(|fault| fault.split_once(": ")) {
        return of_fault(at.split_once(" in ").map_or(at, |(_, part)| part));
    }
    let own = "this host runs the program that its setup laid, ";
    let starts = [
        ("its files stand since ", Kind::Time),
        ("it has entered no release since ", Kind::Time),
        ("the campaign has gone on to another directory", Kind::Time),
        ("a later release is in use here, ", Kind::Release),
        (own, Kind::Publisher),
        ("its join names no program `used` ", Kind::Publisher),
        ("`used` printed no count: ", Kind::Hand),
    ];
    let back = "this campaign alone goes back to release ";
    let lacks = " of its files are left out of the directory ";
    let both = " waits: it does not state that it holds ";
    let behind = " comes behind this campaign's own revision with what its `after` built";
    let refused = " comes behind the way back to release ";
    let numbered = [
        (back, ", by ", Kind::Publisher),
        ("Release ", " was withdrawn at ", Kind::Publisher),
        ("", lacks, Kind::Publisher),
        ("release ", " did not arrive: ", Kind::Channel),
        ("Release ", both, Kind::Hand),
        ("Release ", behind, Kind::Time),
        ("Release ", refused, Kind::Campaign),
    ];
    let starts = starts.iter().filter(|(start, _)| why.starts_with(start));
    let starts = starts.map(|(_, kind)| *kind);
    let numbered = numbered.iter().filter(|(start, more, _)| {
        behind_number(why, start).is_some_and(|rest| rest.starts_with(more))
    });
    let numbered = numbered.map(|(_, _, kind)| *kind);
    let count = behind_number(why, "").and_then(|rest| behind_number(rest, " of "));
    let count =
        count.filter(|rest| rest.starts_with(" uses since ") || rest.starts_with(" passes since "));
    let mut found = starts.chain(numbered).chain(count.map(|_| Kind::Time));
    found.next().unwrap_or(Kind::Unknown)
}
