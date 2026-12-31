//! The releases that wait too long. A store finds the moment of each lay by itself, so a wait of more than an hour is the
//! publisher's to end. `fleet` names each one, and only a timed run of the campaign keeps it out.

use crate::head;
use crate::lapse;
use crate::pass::{older, PATIENCE, QUIET, STEP};
use crate::waits::{self, Kind};
use crate::words;
use serde::Serialize;
use serde_json::Value;
use std::time::Duration;

/// How long a release may wait.
pub const LONG: Duration = Duration::from_secs(60 * 60);

/// Whether a timed run of the campaign holds the lay: one line of WHY has the word `hold-lay` and the hour at which the
/// run ends, as `HH:MM`. A hold without an end counts as any other wait.
pub fn timed(why: &str) -> bool {
    let hour = |at: &[u8]| {
        let digits = [0, 1, 3, 4].iter().all(|n| at[*n].is_ascii_digit());
        digits && at[2] == b':'
    };
    let holds = |line: &str| {
        line.to_ascii_lowercase().contains("hold-lay")
            && !line.contains(words::NO_HOUR)
            && !waits::unread(line)
    };
    why.lines()
        .any(|line| holds(line) && line.as_bytes().windows(5).any(hour))
}

/// The start of the wait in ROW, a directory of a report.
pub fn since(row: &Value) -> Option<&str> {
    let refusal = &row["refusal"];
    // A go that was given starts the wait for `ready`, and the campaign has waited since the release asked for it.
    let since = [&refusal["since"], &refusal["asks"]["since"]];
    let since = since.into_iter().filter_map(Value::as_str);
    since.filter(|since| !since.is_empty()).min()
}

/// The number of the release that waits in ROW, a directory of REPORT.
pub fn release(report: &Value, row: &Value) -> Option<u64> {
    let generation = row["refusal"]["generation"].as_u64()?;
    // Behind a way back the count of the host is ahead of the publisher's number, which the other row has.
    let mut rows = report["campaigns"].as_array().into_iter().flatten();
    let number = rows.find(|other| {
        let key = &other["subscription"];
        key["campaign"] == row["campaign"]
            && key["kit"] == row["kit"]
            && other["desired"] == generation
    });
    let number = number.and_then(|other| other["release"].as_u64());
    Some(number.unwrap_or(generation / STEP))
}

/// A `Lay` identifies a directory wait older than `LONG`.
#[derive(Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct Lay {
    since: String,
    host: String,
    campaign: String,
    kit: String,
    release: u64,
    why: String,
    /// What the campaign owes, and the time at which that wait lapses. None: the wait is ours to end.
    #[serde(skip_serializing_if = "Option::is_none")]
    owed: Option<String>,
    /// The host's recorded deadline for the wait.
    #[serde(skip_serializing_if = "Option::is_none")]
    until: Option<String>,
}

impl Lay {
    pub fn line(&self) -> String {
        let Lay {
            since,
            host,
            campaign,
            kit,
            release,
            why,
            owed,
            until,
        } = self;
        let (word, ends) = match (owed, until) {
            (Some(ends), _) => ("WAITS for the campaign's word", format!(", {ends}")),
            (_, Some(end)) => ("FAULT of ours", format!(", until {end} at the latest")),
            _ => ("FAULT of ours", String::new()),
        };
        format!("  {word}: {host}: {campaign}/{kit}: release {release} has waited since {since}{ends}: {why}")
    }
}

fn directories(report: &Value) -> impl Iterator<Item = &Value> {
    report["directories"].as_array().into_iter().flatten()
}

/// What ends the wait of ROW where the campaign owes the word on it. A store of an earlier build says no end.
fn owed(row: &Value) -> Option<String> {
    let refusal = &row["refusal"];
    let asks = &refusal["asks"];
    let goes = asks.is_object() && asks["given"] != true;
    let why = refusal["why"].as_str().unwrap_or_default();
    // Nobody at the campaign can end a wait for a file that the store cannot read.
    let shut = goes && asks["lacks"].as_str().is_some_and(waits::unread);
    let owed = goes || waits::for_a_line(why);
    (owed && !shut && refusal["waits"] == true).then(|| {
        let end = refusal["owes"]["lapses"].as_str();
        end.map_or("with no end known".to_owned(), |end| {
            format!("until {end} at the latest")
        })
    })
}

fn lay(report: &Value, row: &Value) -> Option<Lay> {
    let since = since(row)?;
    let why = row["refusal"]["why"].as_str()?;
    let owed = owed(row);
    let long = owed.as_ref().map_or(LONG, |_| PATIENCE);
    let end = row["refusal"]["owes"]["lapses"].as_str();
    let at = row["refusal"]["at"].as_str().unwrap_or_default();
    let lapsed = end.is_some_and(|end| lapse::over(end, at, owed.is_some()));
    let until = end.filter(|end| owed.is_none() && !lapse::past(end));
    let until = until.map(str::to_owned);
    // The campaign's own word names its own end.
    let own = why.starts_with("keeps the campaign's word: ");
    let timed = timed(why) && row["refusal"]["disk"] != true;
    if timed || own || lapsed || !older(since, long) {
        return None;
    }
    Some(Lay {
        since: since.to_owned(),
        host: head::host_of(report).to_owned(),
        campaign: row["campaign"].as_str()?.to_owned(),
        kit: row["kit"].as_str()?.to_owned(),
        release: release(report, row)?,
        why: why.replace('\n', " | "),
        owed,
        until,
    })
}

pub fn lays(report: &Value) -> Vec<Lay> {
    directories(report)
        .filter_map(|row| lay(report, row))
        .collect()
}

pub fn holds(report: &Value, kit: &str) -> Option<Kind> {
    let ours = |part: &str| part.rsplit_once('/').is_none_or(|(_, own)| own == kit);
    let faults = report["faults"].as_object().into_iter().flatten();
    let faults = faults.filter(|(part, _)| ours(part));
    faults.map(|(part, _)| waits::of_fault(part)).max()
}

fn kind(report: &Value, row: &Value, lay: &Lay, frozen: bool) -> Kind {
    let refusal = &row["refusal"];
    let (waits, both) = (refusal["waits"] == true, refusal["both"] == true);
    let asks = refusal["asks"].is_object() && refusal["asks"]["given"] != true;
    let why = refusal["why"].as_str().unwrap_or_default();
    let kind = match () {
        () if refusal["disk"] == true => Kind::Host,
        () if both || !waits => Kind::Hand,
        () if asks && shut_go(report, &lay.kit, lay.release) => Kind::Hand,
        () if asks => Kind::Campaign,
        () => waits::of_lay(why),
    };
    match holds(report, &lay.kit) {
        _ if !kind.calm() => kind,
        Some(other) => other,
        None if head::age(report).is_none_or(|age| age >= QUIET) => Kind::Host,
        None if frozen => Kind::Publisher,
        None if waits::stale(&lay.since, waits::end(why).as_deref(), PATIENCE) => Kind::Unknown,
        None => kind,
    }
}

pub fn rows(report: &Value, frozen: impl Fn(&str, u64) -> bool) -> Vec<Value> {
    let row = |row: &Value| {
        let lay = lay(report, row).filter(|lay| lay.owed.is_none())?;
        let kind = kind(report, row, &lay, frozen(&lay.kit, lay.release));
        let mut row = serde_json::json!(lay);
        row["kind"] = serde_json::json!(kind);
        Some(row)
    };
    directories(report).filter_map(row).collect()
}

pub fn shut_go(report: &Value, kit: &str, number: u64) -> bool {
    directories(report).any(|row| {
        let asks = &row["refusal"]["asks"];
        let lacks = asks["lacks"].as_str().filter(|_| asks["given"] != true);
        row["kit"] == kit
            && release(report, row) == Some(number)
            && lacks.is_some_and(waits::unread)
    })
}
