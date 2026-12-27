//! The releases that wait too long. A store finds the moment of each lay by itself, so a wait of more than an hour is the
//! publisher's to end. `fleet` names each one, and only a timed run of the campaign keeps it out.

use crate::head;
use crate::pass::{older, STEP};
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

/// One line for each release that has waited too long in a directory of the host of REPORT, each with the start of its wait.
pub fn lays(report: &Value) -> Vec<(String, String)> {
    let rows = |name: &str| report[name].as_array().into_iter().flatten();
    let host = head::host_of(report);
    let line = |row: &Value| {
        let refusal = &row["refusal"];
        let since = since(row)?;
        let why = refusal["why"].as_str()?;
        // The campaign's own word and its pins hold a lay for as long as the campaign wants.
        if timed(why) || why.starts_with("keeps the campaign's ") || !older(since, LONG) {
            return None;
        }
        let number = release(report, row)?;
        let (campaign, kit) = (row["campaign"].as_str()?, row["kit"].as_str()?);
        let why = why.replace('\n', " | ");
        let line = format!(
            "  FAULT of ours: {host}: {campaign}/{kit}: release {number} has waited since {since}: {why}"
        );
        Some((since.to_owned(), line))
    };
    rows("directories").filter_map(line).collect()
}
