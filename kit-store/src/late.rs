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
    why.lines()
        .any(|line| line.contains("hold-lay") && line.as_bytes().windows(5).any(hour))
}

/// One line for each release that has waited too long in a directory of the host of REPORT, each with the start of its wait.
pub fn lays(report: &Value) -> Vec<(String, String)> {
    let rows = |name: &str| report[name].as_array().into_iter().flatten();
    let host = head::host_of(report);
    let line = |row: &Value| {
        let refusal = &row["refusal"];
        // A go that was given starts the wait for `ready`, and the campaign has waited since the release asked for it.
        let since = [&refusal["since"], &refusal["asks"]["since"]];
        let since = since.into_iter().filter_map(Value::as_str);
        let since = since.filter(|since| !since.is_empty()).min()?;
        let why = refusal["why"].as_str()?;
        if timed(why) || !older(since, LONG) {
            return None;
        }
        let generation = refusal["generation"].as_u64()?;
        // Behind a way back the count of the host is ahead of the publisher's number, which the other row has.
        let number = rows("campaigns").find(|other| {
            let key = &other["subscription"];
            key["campaign"] == row["campaign"]
                && key["kit"] == row["kit"]
                && other["desired"] == generation
        });
        let number = number.and_then(|other| other["release"].as_u64());
        let number = number.unwrap_or(generation / STEP);
        let (campaign, kit) = (row["campaign"].as_str()?, row["kit"].as_str()?);
        let why = why.replace('\n', " | ");
        let line = format!(
            "  FAULT of ours: {host}: {campaign}/{kit}: release {number} has waited since {since}: {why}"
        );
        Some((since.to_owned(), line))
    };
    rows("directories").filter_map(line).collect()
}
