//! The releases that wait too long. A store finds the moment of each lay by itself, so a wait of more than an hour is the
//! publisher's to end. `fleet` names each one, and only a timed run of the campaign keeps it out.

use crate::head;
use crate::pass::{older, STEP};
use crate::waits::{self, Kind};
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
    let holds = |line: &str| line.to_ascii_lowercase().contains("hold-lay");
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

/// A `Lay` identifies a directory wait that requires publisher action.
#[derive(Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct Lay {
    since: String,
    host: String,
    campaign: String,
    kit: String,
    release: u64,
    why: String,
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
        } = self;
        format!("  FAULT of ours: {host}: {campaign}/{kit}: release {release} has waited since {since}: {why}")
    }
}

fn directories(report: &Value) -> impl Iterator<Item = &Value> {
    report["directories"].as_array().into_iter().flatten()
}

pub fn lays(report: &Value) -> Vec<Lay> {
    let lay = |row: &Value| {
        let since = since(row)?;
        let why = row["refusal"]["why"].as_str()?;
        // The campaign's own word and its pins hold a lay for as long as the campaign wants.
        if timed(why) || why.starts_with("keeps the campaign's ") || !older(since, LONG) {
            return None;
        }
        Some(Lay {
            since: since.to_owned(),
            host: head::host_of(report).to_owned(),
            campaign: row["campaign"].as_str()?.to_owned(),
            kit: row["kit"].as_str()?.to_owned(),
            release: release(report, row)?,
            why: why.replace('\n', " | "),
        })
    };
    directories(report).filter_map(lay).collect()
}

pub fn holds(report: &Value, kit: &str, release: u64) -> Option<Kind> {
    let ours = |part: &str| part.rsplit_once('/').is_none_or(|(_, own)| own == kit);
    let faults = report["faults"].as_object().into_iter().flatten();
    let faults = faults.filter(|(part, _)| ours(part));
    let faults = faults.map(|(part, _)| waits::of_fault(part));
    let late = lays(report).into_iter();
    let late = late.filter(|lay| lay.kit == kit && lay.release == release);
    faults.chain(late.map(|_| Kind::Publisher)).max()
}

pub fn rows(report: &Value) -> Vec<Value> {
    let row = |lay: Lay| {
        let kind = holds(report, &lay.kit, lay.release);
        let mut row = serde_json::json!(lay);
        row["kind"] = serde_json::json!(kind);
        row
    };
    lays(report).into_iter().map(row).collect()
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
