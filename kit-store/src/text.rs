//! Texts of the store's records: a moment in RFC 3339, the rule of a name, and the forms in which an
//! error or a line of a file is shown.

use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The system's `error` at `path`, of its kind, with the path ahead of its words.
pub fn named(path: &Path, error: io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}

/// `text` with each control character escaped, so that a text from a file opens no line in what
/// prints it and reaches no terminal as a control; any other character stands as it is.
pub fn shown(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_control() {
            out.extend(c.escape_default());
        } else {
            out.push(c);
        }
    }
    out
}

/// The moment `at` as RFC 3339 in UTC to the millisecond, `YYYY-MM-DDTHH:MM:SS.mmmZ`, by the
/// arithmetic of the proleptic Gregorian calendar: a fraction of a millisecond is dropped, and a
/// moment ahead of 1970 counts back from it.
pub fn rfc3339(at: SystemTime) -> String {
    let nanos = match at.duration_since(UNIX_EPOCH) {
        Ok(since) => since.as_nanos() as i128,
        Err(ahead) => -(ahead.duration().as_nanos() as i128),
    };
    let millis = nanos.div_euclid(1_000_000);
    let (days, of_day) = (millis.div_euclid(86_400_000), millis.rem_euclid(86_400_000));
    // The civil date of a day count, in years that begin on 1 March, so a leap day ends a year,
    // and in eras of 400 years of 146097 days each.
    let shifted = days + 719_468;
    let (era, of_era) = (shifted.div_euclid(146_097), shifted.rem_euclid(146_097));
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let day_of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = era * 400 + year_of_era + i128::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        of_day / 3_600_000,
        of_day / 60_000 % 60,
        of_day / 1000 % 60,
        of_day % 1000
    )
}

/// The moment that `text` gives in the one form [`rfc3339`] writes, `YYYY-MM-DDTHH:MM:SS.mmmZ`,
/// or `None` for any other text: an offset in place of `Z`, a fraction of another length, or a
/// date or a time outside the calendar, which [`rfc3339`] would write otherwise.
pub fn parse_rfc3339(text: &str) -> Option<SystemTime> {
    let form = b"0000-00-00T00:00:00.000Z";
    let shaped = text.len() == form.len()
        && text.bytes().zip(form).all(|(c, f)| match f {
            b'0' => c.is_ascii_digit(),
            f => c == *f,
        });
    if !shaped {
        return None;
    }
    let n = |from: usize, to: usize| text[from..to].parse::<i128>().unwrap_or_default();
    let (year, month, day) = (n(0, 4), n(5, 7), n(8, 10));
    let of_day = ((n(11, 13) * 60 + n(14, 16)) * 60 + n(17, 19)) * 1000 + n(20, 23);
    // The day count of a civil date, in years that begin on 1 March: the inverse of `rfc3339`'s.
    let shifted = year - i128::from(month <= 2);
    let (era, year_of_era) = (shifted.div_euclid(400), shifted.rem_euclid(400));
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let days = era * 146_097 + year_of_era * 365 + year_of_era / 4 - year_of_era / 100
        + day_of_year
        - 719_468;
    let millis = days * 86_400_000 + of_day;
    let since = Duration::from_millis(u64::try_from(millis.unsigned_abs()).ok()?);
    let at = if millis < 0 {
        UNIX_EPOCH.checked_sub(since)?
    } else {
        UNIX_EPOCH.checked_add(since)?
    };
    (rfc3339(at) == text).then_some(at)
}

/// The rule of a name: ASCII letters, digits, `-` and `_`, one at least. The refusal names the
/// value's `field` and shows its first 64 characters.
pub fn check_id(field: &str, value: &str) -> Result<(), String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if !value.is_empty() && value.chars().all(plain) {
        return Ok(());
    }
    let mut chars = value.chars();
    let head: String = chars.by_ref().take(64).collect();
    let more = if chars.next().is_some() { "..." } else { "" };
    Err(format!(
        "field `{field}`: expected ASCII letters, digits, - and _ alone, found \"{}{more}\"",
        head.escape_debug()
    ))
}
