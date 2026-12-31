//! What a campaign says to the store in a file of its own: that nothing is laid now, that a release does harm and which one it wants back,
//! that a release may be laid now, and which of its own programs hold the sum of a file of a kit. The file lies in `words/CAMPAIGN/` of the
//! store, where `words` is a link of the host to the directory in which each campaign has its own. A person writes it, so each word is read
//! in any case and with other spaces. What can be meant as a word and does not read so holds each lay, and `status` names it.

use crate::files::{self, At, Res};
use crate::host::{Join, Top, HOST};
use crate::modes::{self, begin, look, open, Stands};
use crate::text::{parse_rfc3339, rfc3339};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::Metadata;
use std::io::{ErrorKind, Read};
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime};

const START: &str = "KIT-STORE-";
/// The field of `state.json` with the first look at each word.
const SEEN: &str = "holds_seen";
const AT_ONCE: &str = "AT-ONCE";
const FREE: &str = "KIT-STORE-FREE";
const REST: &str = "KIT-STORE-REST";

/// Beginnings of a name that is no word and can be meant as a hold.
const STOPS: [&str; 5] = ["STOP", "WAIT", "PAUSE", "HALT", "TIMED"];

/// A file of this name holds each lay until the minute in it, as `KIT-STORE-TIMED-UNTIL-2026-12-28T02:00Z`, and ends by itself.
const TIMED: &str = "TIMED";
const UNTIL: &str = "UNTIL";

/// Beginnings of a name that is no word and can be meant to let a lay go on.
const FREES: [&str; 3] = ["FREE", "REST", "PIN"];

/// Beginnings of a name that is no word, holds nothing, and can be meant for this hour. Each other name is a letter between hands.
const CALLS: [&str; 5] = ["NO", "DO-NOT", "DONT", "BACK", "GO-BACK"];

/// Words behind a kit and a release that can deny them or put them off.
const DENIES: [&str; 15] = [
    "if", "when", "once", "not", "no", "never", "none", "cannot", "without", "unless", "until",
    "before", "after", "except", "but",
];

/// The same in the name of a file, which has no sentence behind it.
const LATER: [&str; 6] = ["at", "from", "later", "tomorrow", "don", "dont"];

/// A file of this name holds each lay for some hours, by a line `hold-lay: WHY until HH:MM`.
const HOLD_LAY: &str = "HOLD-LAY";

/// A file with such a line can name the few files of the kit that its work reads. It then holds only a release that changes one.
const HOLD_FILES: &str = "HOLD-FILES";

/// An hour that lies so far ahead of the write of its line has passed, and is not meant for the next day.
const BEHIND: Duration = Duration::from_secs(3600);

/// The most of one file that is read. A longer one has no line for the store.
const LONGEST: u64 = 64 * 1024;

const DAY: u64 = 24 * 3600;

const HOLD_LASTS: Duration = Duration::from_secs(DAY);
const HOLD_LASTS_AT_MOST: Duration = Duration::from_secs(7 * DAY);
const OWNER_STOP: &str = "OWNER-STOP";

/// A file of the kit whose sum a program of the campaign holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pin {
    /// A path inside `tree`. With a slash at its end it stands for each file below that directory.
    pub path: String,
    pub program: String,
    /// What the program does where the file has another sum.
    pub does: String,
}

impl Pin {
    fn holds(&self, path: &str) -> bool {
        match self.path.ends_with('/') {
            true => path.starts_with(&self.path),
            false => path == self.path,
        }
    }
}

/// The rows of a file of pins: the path, the program and what it does, with a tab between them.
pub fn pins(text: &str) -> Res<Vec<Pin>> {
    let rows = text.lines().filter(|line| !line.trim().is_empty());
    let rows = rows.filter(|line| !line.starts_with('#'));
    let row = |line: &str| {
        let mut parts = line.split('\t').map(|part| part.trim().to_owned());
        let path = parts.next().unwrap_or_default();
        let or = |part: Option<String>, other: &str| {
            let part = part.filter(|part| !part.is_empty());
            part.unwrap_or_else(|| other.to_owned())
        };
        // Spaces in the place of a tab would make one long path that no release changes.
        if path.is_empty() || line.matches('\t').count() < 2 && path.contains(char::is_whitespace) {
            let line: String = line.chars().take(80).collect();
            return Err(format!(
                "the row {line:?} of pins wants a tab behind its path, and one more behind the program where the path has a space"
            ));
        }
        Ok(Pin {
            path: path.trim_start_matches("./").to_owned(),
            program: or(parts.next(), "a program of the campaign"),
            does: or(parts.next(), "it says nothing on another sum"),
        })
    };
    rows.map(row).collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Harm,
    Hold,
    /// It can be meant as a word and is none, so it holds.
    Unread,
    /// Another name that can be meant for this hour. The agent that drives the campaign reads it, and it holds nothing.
    Call,
    /// A hold whose hour has passed.
    Past,
    Free,
    Rest,
    Pins,
}

impl Kind {
    /// What NAME says. None: it is no word for the store.
    fn of(name: &str) -> Option<Kind> {
        // An editor writes its own file beside the one that it has open, with the time of now.
        if name.starts_with('.') || name.ends_with('~') {
            return None;
        }
        if hours(name) {
            return Some(Kind::Hold);
        }
        let name = plain(name);
        let short = name.strip_prefix(SHORT);
        let all = name.strip_prefix(START).or(short)?;
        // A call for a person can speak of a free disk, so behind it a hold alone is a word.
        let call = all.strip_prefix(AT_ONCE);
        let rest = call.unwrap_or(all).trim_start_matches('-');
        let end = rest.find(|c: char| !c.is_ascii_alphabetic());
        // The name of a hold counts for itself, so `HOLDS` holds too. What lets a lay go on is the whole word alone.
        let word = &rest[..end.unwrap_or(rest.len())];
        let put_off = rest.split(|c: char| !c.is_ascii_alphabetic());
        let put_off = put_off.map(str::to_ascii_lowercase);
        let put_off = put_off
            .into_iter()
            .any(|word| DENIES.contains(&&*word) || LATER.contains(&&*word));
        // An editor or a hand keeps a former word as `FREE.bak`, and nobody means that one now.
        let copy = COPIES.iter().any(|end| rest.ends_with(end));
        // `KIT-STORE-camp-HOLD` holds nothing, and its writer thinks that it does.
        let last = rest
            .rsplit('-')
            .take(2)
            .any(|word| ["HOLD", "HARM"].contains(&word));
        let starts = |all: &[&str]| all.iter().any(|start| word.starts_with(start));
        Some(match word {
            _ if starts(&["HARM"]) => Kind::Harm,
            _ if starts(&["HOLD"]) => Kind::Hold,
            TIMED if ends(&name).is_some() => Kind::Hold,
            _ if starts(&STOPS) => Kind::Unread,
            _ if call.is_some() => Kind::Call,
            // `FREE-not-yet` and `REST-after-the-grade` put off what they say.
            "FREE" | "REST" if put_off || copy || short.is_some() => Kind::Unread,
            "FREE" => Kind::Free,
            "REST" => Kind::Rest,
            "PINS" => Kind::Pins,
            _ if starts(&FREES) => Kind::Unread,
            // `NO` is a word and `NOTICE` is none of it.
            _ => {
                let whole = |more: &str| !more.starts_with(|c: char| c.is_ascii_alphanumeric());
                let mut calls = CALLS.iter().filter_map(|call| rest.strip_prefix(call));
                return (last || calls.any(whole)).then_some(Kind::Call);
            }
        })
    }

    fn holds(self) -> bool {
        matches!(self, Kind::Harm | Kind::Hold | Kind::Unread)
    }
}

/// NAME of a file in capitals, with one dash between its parts.
fn plain(name: &str) -> String {
    folded(&name.replace(['.', ':'], "-"), "-")
}

/// Whether NAME is a file that holds each lay for some hours.
fn hours(name: &str) -> bool {
    let name = plain(name);
    let more = name.strip_prefix(HOLD_LAY);
    more.is_some_and(|more| more.is_empty() || more.starts_with('-'))
}

/// The end that NAME of a file for a timed set gives in plain form, with the time of the file for a name that has no date. `TIMED` is the word
/// of such a name, and one that has it further on keeps its own word.
fn ends(name: &str) -> Option<End> {
    let all = name.strip_prefix(START).or(name.strip_prefix(SHORT))?;
    let all = all
        .strip_prefix(AT_ONCE)
        .unwrap_or(all)
        .trim_start_matches('-');
    let rest = all.strip_prefix(TIMED)?.strip_prefix('-')?;
    let rest = rest.strip_prefix(UNTIL);
    let rest = rest.or_else(|| Some(name.split_once(&format!("-{UNTIL}-"))?.1))?;
    End::of(rest.trim_start_matches('-'), "-")
}

/// A minute in UTC, with its day or without one.
#[derive(Clone, Copy, Debug, PartialEq)]
struct End {
    /// Days since 1970.
    day: Option<u64>,
    /// Seconds of the day.
    second: u64,
}

impl End {
    /// `2026-12-28T02:00Z`, `20261228T0200Z`, `02:00 UTC`, `0200Z` and the like at the start of TEXT, where BETWEEN stands for a colon in a
    /// name. In a name more words can follow, and in a line none.
    fn of(text: &str, between: &str) -> Option<End> {
        let digits = |text: &str, most: usize| {
            let all = text.bytes().take(most);
            all.take_while(u8::is_ascii_digit).count()
        };
        let take = |text: &mut &str, n: usize| {
            let part = text.get(..n).filter(|part| digits(part, n) == n)?;
            *text = &text[n..];
            part.parse::<u64>().ok()
        };
        let mut rest = text;
        // A date has a year of four digits, and then two parts or one of four digits.
        let mut at = text;
        let date = (|| {
            let year = take(&mut at, 4)?;
            let dash = at.strip_prefix('-');
            at = dash.unwrap_or(at);
            let month = take(&mut at, 2)?;
            at = match dash {
                Some(_) => at.strip_prefix('-')?,
                None => at,
            };
            let day = take(&mut at, 2)?;
            at = at.strip_prefix(['T', ' ', '-'])?;
            // The reader of a whole time refuses a day that no month has.
            let whole = format!("{year:04}-{month:02}-{day:02}T00:00:00.000Z");
            let day = parse_rfc3339(&whole)?.duration_since(SystemTime::UNIX_EPOCH);
            Some(day.ok()?.as_secs() / DAY)
        })();
        if date.is_some() {
            rest = at.trim_start();
        }
        let hour = take(&mut rest, 2).filter(|hour| *hour < 24)?;
        let part = rest.strip_prefix([':', '.']);
        let part = part.or(rest.strip_prefix(between).filter(|_| between == "-"));
        // Four digits alone read as a time in a name, where a colon is unusual.
        if part.is_none() && between != "-" {
            return None;
        }
        rest = part.unwrap_or(rest);
        let minute = take(&mut rest, 2).filter(|minute| *minute < 60)?;
        let zone = |text: &str| {
            let more = text.trim_start_matches([' ', '-']);
            let zone = more.strip_prefix("UTC").or(more.strip_prefix('Z'));
            zone.map(str::len)
        };
        let seconds = (|| {
            let mut at = rest.strip_prefix([':', '.', '-'])?;
            take(&mut at, 2).filter(|second| *second < 60)?;
            (at.is_empty() || zone(at).is_some()).then_some(at)
        })();
        rest = seconds.unwrap_or(rest);
        let zone = zone(rest).map(|left| &rest[rest.len() - left..]);
        let named = zone.is_some();
        rest = zone.unwrap_or(rest);
        let done = match between {
            // More digits can be a part of the time that this reader does not know.
            "-" if !named && digits(rest.trim_start_matches('-'), 1) > 0 => false,
            "-" => !rest.starts_with(|c: char| c.is_ascii_alphanumeric()),
            _ => rest
                .trim_matches(['.', '`', '*', ' ', ')', '"', '\''])
                .is_empty(),
        };
        done.then_some(End {
            day: date,
            second: hour * 3600 + minute * 60,
        })
    }

    /// The minute itself, for a word that was written at WROTE: without a day it is the first such one from an hour ahead of that.
    fn at(self, wrote: SystemTime) -> Option<SystemTime> {
        let second =
            |time: SystemTime| Some(time.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_secs());
        let day = match self.day {
            Some(day) => day,
            None => {
                // Behind midnight that hour lies in the day before.
                let from = second(wrote)?.saturating_sub(BEHIND.as_secs());
                from / DAY + u64::from(self.second <= from % DAY)
            }
        };
        SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(day * DAY + self.second))
    }
}

/// TEXT in capitals, with BETWEEN in the place of each run of spaces, dashes and low lines.
fn folded(text: &str, between: &str) -> String {
    let parts = text.split(|c: char| c.is_whitespace() || c == '_' || c == '-');
    let parts: Vec<_> = parts.filter(|part| !part.is_empty()).collect();
    parts.join(between).to_ascii_uppercase()
}

/// What stands behind `START:` in LINE, where START can stand in a list, in quotes, in bold or as code.
fn behind<'a>(line: &'a str, start: &str) -> Option<&'a str> {
    // A line that lets a lay by can stand behind `#` as one that does not count.
    let mark = |c: char| " \t-*>`\"'.)".contains(c) || c == '#' && start != "rest";
    let line = line.trim_start_matches(|c: char| mark(c) || c.is_ascii_digit());
    let word = line.get(..start.len())?;
    let rest = &line[word.len()..];
    let rest = rest.trim_start_matches(mark).strip_prefix(':');
    rest.filter(|_| word.eq_ignore_ascii_case(start))
}

/// At most MOST signs of TEXT, since the host's report has a bound.
fn cut(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}

/// `KIT`, `KIT N`, `KIT release N` or `release N of KIT`. None: it does not read so. GOES: more words can stand behind a comma or a full stop,
/// where none of them denies the line or puts it off.
fn named(text: &str, goes: bool) -> Option<(String, Option<u64>)> {
    let ends = [", ", ". ", "; ", " ("].map(|end| text.find(end));
    let end = ends.into_iter().flatten().min().unwrap_or(text.len());
    let bare = |word: &str| {
        word.trim_matches(|c: char| "`*.,;\"'()".contains(c))
            .to_ascii_lowercase()
    };
    let words = |text: &str| {
        let words = text.split_whitespace().map(bare);
        words.filter(|word| !word.is_empty()).collect::<Vec<_>>()
    };
    let denies = |word: &String| {
        DENIES.contains(&&**word) || word.contains("n't") || word.contains("n\u{2019}t")
    };
    let (first, more) = (words(&text[..end]), words(&text[end..]));
    // Where no number stands ahead of it, one there can be the one that is meant.
    let number = |word: &String| word.parse::<u64>().is_ok();
    let number = |word| number(word) && !first.iter().any(number);
    let unclear = more.iter().any(|word| denies(word) || number(word));
    if unclear || !goes && !more.is_empty() {
        return None;
    }
    let words = first;
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let (kit, release) = match words[..] {
        [kit] => (kit, None),
        [kit, release] | [kit, "release", release] | ["release", release, "of", kit] => {
            (kit, Some(release.parse().ok()?))
        }
        _ => return None,
    };
    // A longer one is no name of a kit, and the host's report has a bound. A `rest:` lets one release by, so it names its number.
    (kit.len() <= 96 && (goes || release.is_some())).then(|| (kit.to_owned(), release))
}

struct Word {
    kind: Kind,
    name: String,
    at: SystemTime,
    path: PathBuf,
    /// Where the look at the modes begins, a directory above it.
    from: PathBuf,
    /// The store's own directory and the name of the campaign's directory in it, where links lead from there to the directory of `path`. That way
    /// has to stay the same. The file itself is never reached by a link.
    by: Option<(PathBuf, PathBuf)>,
    /// Whether the store knows its name by a listing alone. Then others have to be able to list its directory up to the read.
    listed: bool,
    since: SystemTime,
    /// When the campaign put it there, by the first pass that saw it. A file that is moved here keeps the time of its text.
    put: SystemTime,
    /// The pass that saw it first there. None: no pass has noted it yet, so it came in this one.
    seen: Option<SystemTime>,
    /// For a harm: the pass that found the campaign back at each release that the file asks for.
    back: Option<SystemTime>,
    /// What keeps the store from the text, by the modes. Nobody opens such a file.
    shut: Option<String>,
    meta: Metadata,
    /// The text, from the one read of the file. None in it: the store does not get the text.
    said: OnceCell<Option<String>>,
}

impl Word {
    /// The file at PATH, whose modes count below FROM. None: it is gone, or its name is no word and OTHER does not say what it is.
    fn of(from: &Path, path: &Path, other: Option<Kind>) -> Res<Option<Word>> {
        let name = path.file_name().unwrap_or_default();
        let name = name.to_string_lossy().into_owned();
        let Some(kind) = Kind::of(&name).or(other) else {
            return Ok(None);
        };
        let meta = match path.symlink_metadata() {
            // The campaign can take the file away in this moment.
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            meta => meta.at(path.display())?,
        };
        Ok(Some(Word {
            kind,
            name,
            at: meta.modified().at(path.display())?,
            path: path.to_owned(),
            from: from.to_owned(),
            by: None,
            listed: false,
            since: SystemTime::UNIX_EPOCH,
            put: meta.modified().at(path.display())?.min(came(&meta)),
            seen: None,
            back: None,
            shut: match look(from, path) {
                Stands::Shut(why) => Some(why),
                _ => None,
            },
            meta,
            said: OnceCell::new(),
        }))
    }

    /// The text of an open file. Each question on this word gets the same one, whatever the campaign writes meanwhile.
    fn text(&self) -> Option<&str> {
        self.said.get_or_init(|| self.read()).as_deref()
    }

    /// Reads an open file. A closed one stays closed, and so does each file below a closed directory. The look comes ahead of the open.
    fn read(&self) -> Option<String> {
        if self.shut.is_some() || self.meta.len() > LONGEST {
            return None;
        }
        // The campaign can have closed it since the first look, or the list of names that it stands in.
        let dir = self.path.parent().filter(|_| self.listed);
        let listed = || dir.is_none_or(|dir| matches!(look(&self.from, dir), Stands::There(_)));
        let Stands::There(named) = look(&self.from, &self.path) else {
            return None;
        };
        if !listed() {
            return None;
        }
        let file = open(&named).ok()?;
        // It can lie below a closed directory by now, or behind one on the way of the links.
        let by = self.by.as_ref();
        let same = |(own, name): &(PathBuf, PathBuf)| {
            let now = modes::real_from(own, name).ok().flatten();
            now.is_some() && now.as_deref() == self.path.parent()
        };
        let stands =
            || by.is_none_or(same) && modes::leads_to(&self.from, &self.path, &named) && listed();
        if !stands() {
            return None;
        }
        // The time of the word and its text belong to one write.
        let meta = file.metadata().ok()?;
        let open = |meta: &Metadata| meta.permissions().mode() & 0o004 != 0;
        if !open(&meta) || meta.len() > LONGEST || meta.modified().ok()? != self.at {
            return None;
        }
        let mut text = Vec::new();
        (&file).take(LONGEST).read_to_end(&mut text).ok()?;
        // Its owner can close it and write to it behind that look. So each question is asked once more. The time of an entry moves by the tick of
        // the kernel, so it alone does not say that nothing changed.
        let now = file.metadata().ok()?;
        let changed = |meta: &Metadata| (meta.ctime(), meta.ctime_nsec(), meta.len());
        let same = open(&now) && changed(&now) == changed(&meta) && stands();
        same.then(|| String::from_utf8_lossy(&text).into_owned())
    }

    /// What each line `START: KIT N` of this file names, and each such line that does not read. One that does not read can be meant to take
    /// back the lines ahead of it, so they count no more.
    fn names(&self, start: &str) -> (Vec<(String, Option<u64>)>, Vec<String>) {
        let (mut read, mut lost) = (Vec::new(), Vec::new());
        let text = self.text().unwrap_or_default();
        let mut lines = text.lines().peekable();
        while let Some(line) = lines.next() {
            let next = lines.peek().map_or("", |next| next.trim());
            // The number, or all of it, can stand on the next line, where an editor broke this one.
            let number = next.trim_end_matches(['.', ',', ';', '`', '*']);
            let number = !number.is_empty() && number.bytes().all(|c| c.is_ascii_digit());
            let digits = |word: &str| word.starts_with(|c: char| c.is_ascii_digit());
            let whole = |text: &str| {
                let lacks = number && !text.split_whitespace().any(digits);
                match lacks || text.trim().is_empty() {
                    true => format!("{text} {next}"),
                    false => text.to_owned(),
                }
            };
            match behind(line, start).map(|text| named(&whole(text), start == "back")) {
                None => {}
                Some(Some(found)) => read.push(found),
                Some(None) => {
                    read.clear();
                    lost.push(cut(line.trim(), 120));
                }
            }
        }
        (read, lost)
    }

    /// What this file asks for the kits KITS, and each line that names none of them.
    fn asked(&self, kits: &[&str]) -> (Vec<(String, Option<u64>)>, Vec<String>) {
        let start = match self.kind {
            Kind::Harm => "back",
            Kind::Rest => "rest",
            _ => return (Vec::new(), Vec::new()),
        };
        let (read, mut lost) = self.names(start);
        let has = |kit: &str| kits.iter().any(|name| name.eq_ignore_ascii_case(kit));
        let (read, other): (Vec<_>, Vec<_>) = read.into_iter().partition(|(kit, _)| has(kit));
        lost.extend(other.into_iter().map(|(kit, release)| match release {
            Some(release) => format!("{start}: {kit} {release}"),
            None => format!("{start}: {kit}"),
        }));
        (read, lost)
    }

    fn hour(&self) -> Option<SystemTime> {
        if let Some(end) = ends(&plain(&self.name)) {
            return end.at(self.at);
        }
        end_of(&self.hold()?)?.at(self.at)
    }

    /// A hold that is moved to its place is as late as its arrival.
    fn counts(&self) -> SystemTime {
        self.at.max(self.put)
    }

    /// Whether this `FREE` or `REST` ends HOLD. The later text counts where both came in one go or this one came behind it. A hold that is moved
    /// to its place beside an earlier word counts from its arrival, whatever its text says.
    fn ends(&self, hold: &Word) -> bool {
        let later = |hold: SystemTime| match self.kind {
            Kind::Rest => self.at >= hold,
            _ => self.at > hold,
        };
        let behind = match (self.seen, hold.seen) {
            (None, _) => true,
            (Some(_), None) => false,
            (Some(own), Some(hold)) => own >= hold,
        };
        later(hold.at) && behind || later(hold.counts())
    }

    fn bound(&self) -> Option<SystemTime> {
        match Kind::of(&self.name) {
            Some(Kind::Harm) => return self.back.map(|back| back + HOLD_LASTS),
            Some(Kind::Hold | Kind::Unread) if plain(&self.name).contains(OWNER_STOP) => {
                return None
            }
            _ => {}
        }
        let wrote = self.put;
        let from = wrote.max(self.since);
        let lines = self.text().unwrap_or_default().lines();
        let line = lines.filter_map(|line| behind(line, UNTIL)).next_back();
        let end = line.and_then(|line| {
            let line = line.to_ascii_uppercase();
            let line = line.trim_start_matches([' ', '\t', '*', '`', '"', '\'']);
            End::of(line, ":")?.at(wrote)
        });
        let end = end.map_or(from + HOLD_LASTS, |end| end.min(from + HOLD_LASTS_AT_MOST));
        // The build before this one read no `until:` in such a file, so its writer could not know that the line ends the hold.
        Some(match wrote < self.since {
            true => end.max(from + HOLD_LASTS),
            false => end,
        })
    }

    /// Whether the end of the hold has come. The campaign can have written the file again since the look at its time, and that
    /// write renews the hold, so an ended one is looked at once more. A directory that others may list no more by now holds by itself.
    fn past(&self) -> bool {
        // The time of an entry moves by the tick of the kernel, so two writes inside one tick differ in the other parts alone.
        let of = |meta: &Metadata| {
            let changed = (meta.ctime(), meta.ctime_nsec());
            (meta.ino(), changed, meta.modified().ok(), meta.len())
        };
        let dir = self.path.parent().filter(|_| self.listed);
        self.until().is_some_and(|end| end <= SystemTime::now())
            && dir.is_none_or(|dir| !matches!(look(&self.from, dir), Stands::Shut(_)))
            && match self.path.symlink_metadata() {
                Ok(now) => of(&now) == of(&self.meta),
                Err(why) => why.kind() == ErrorKind::NotFound,
            }
    }

    fn until(&self) -> Option<SystemTime> {
        match self.hour().filter(|_| self.timed()) {
            None => self.bound(),
            // What the text adds to the name is not known, such as a later end.
            Some(hour) if self.text().is_none() => Some(self.bound()?.max(hour)),
            hour => hour,
        }
    }

    fn stands(&self) -> String {
        let Some(end) = self.until() else {
            return match Kind::of(&self.name) {
                Some(Kind::Harm) => {
                    " until a day after each way back that it asks for is done".into()
                }
                _ => " and has no hour, since the owner ended this campaign".into(),
            };
        };
        if Kind::of(&self.name) == Some(Kind::Harm) {
            let end = rfc3339(end);
            return format!(
                " until {}Z, a day after the way back that it asked for",
                &end[..16]
            );
        }
        let line = match self.text() {
            Some(_) => ", or with a line `until: YYYY-MM-DDTHH:MMZ` at most 7 days ahead",
            None => "",
        };
        let end = rfc3339(end);
        format!(
            " until {}Z, then it ends by itself; write the file again to renew it{line}",
            &end[..16]
        )
    }

    /// The last line `hold-lay: ...` of the file, from behind the colon on. An earlier one does not count for one that does not read.
    fn hold(&self) -> Option<String> {
        let text = self.text()?;
        let mut next = "";
        for line in text.lines().rev() {
            if let Some(last) = held_by(line) {
                // An editor can have broken the line at its `until`. Any other line behind it is one of its own.
                let both = format!("{last} {}", next.trim());
                let until = |text: &str| text.trim().to_ascii_uppercase();
                let at = until(last).ends_with(UNTIL) || until(next).starts_with(UNTIL);
                let broken = at && end_of(last).is_none() && end_of(&both).is_some();
                return Some(if broken { both } else { last.to_owned() });
            }
            next = line;
        }
        None
    }

    /// The files of the kit that this file names, for a hold that needs no other. Empty: it holds each release.
    fn files(&self) -> Vec<String> {
        let text = self.text().unwrap_or_default();
        let lines = text.lines().filter_map(|line| behind(line, HOLD_FILES));
        let names = lines.flat_map(str::split_whitespace);
        names
            .map(|name| {
                name.trim_matches(['`', ',', ';', '"'])
                    .trim_start_matches("./")
            })
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect()
    }

    fn timed(&self) -> bool {
        let named = hours(&self.name) || ends(&plain(&self.name)).is_some();
        named || self.by.is_none() && self.hold().is_some()
    }

    /// What the file says now, where its text or its date has a part in that.
    fn now(&self) -> Option<Kind> {
        // A date to come would free each hold of the time until then.
        let early = self.at > SystemTime::now() + Duration::from_secs(5);
        let kind = match self.kind {
            _ if self.timed() => match self.hour().and(self.text()) {
                Some(_) => Kind::Hold,
                None => Kind::Unread,
            },
            // One that nobody can read lets nothing by and frees nothing, and it can be meant as the other word.
            Kind::Free | Kind::Rest if early || self.text().is_none() => Kind::Unread,
            kind => kind,
        };
        Some(if kind.holds() && self.past() {
            Kind::Past
        } else {
            kind
        })
    }
}

/// PLACE from the root on. A program of a join can name it from the directory that it runs in, with a `..` for each step up from there. That way is
/// no place of a campaign: a join runs in its tree, which can be closed to others, and the kernel has to let this login through it. A `..` anywhere
/// else can lead past a closed directory or a link, so it is an error. None: the name is empty.
fn absolute(place: &Path) -> Res<Option<PathBuf>> {
    if place.as_os_str().is_empty() {
        return Ok(None);
    }
    let up = |part: &Component| matches!(part, Component::ParentDir | Component::CurDir);
    let mut below = place.components().skip_while(up);
    if below.clone().any(|part| part == Component::ParentDir) {
        let place = place.display();
        return Err(format!(
            "{place} has a `..` that is not at the head of a relative name{SHUT}"
        ));
    }
    let mut all = PathBuf::new();
    if place.is_relative() {
        all = std::env::current_dir().at("the directory of this call")?;
        for part in place.components().take_while(up) {
            if part == Component::ParentDir {
                let unread = |why| format!("{} does not read: {why}{SHUT}", all.display());
                modes::entered(&all).map_err(unread)?;
                all.pop();
            }
        }
    }
    all.extend(&mut below);
    Ok(Some(all))
}

/// The end behind the last `until` of LINE.
fn end_of(line: &str) -> Option<End> {
    let line = line.to_ascii_uppercase();
    let (_, end) = line.rsplit_once(UNTIL)?;
    End::of(end.trim_start(), ":")
}

/// The other form of `START`, which can hold and never frees.
const SHORT: &str = "KITSTORE-";

/// Why a file in a place of such words holds without a line that the store has read.
const UNSEEN: &str = "it is longer than 64 KiB or in the middle of a write, so nobody can say whether it holds a lay";

/// What follows from a place that keeps others out. The store opens nothing there.
const SHUT: &str = ", so nobody reads it and it holds each lay. A word of the campaign needs mode 644 and is no link. Others have to be \
                    able to enter each directory above it, and to list one that is asked for as a whole";

/// The ends of the name of a copy that a hand or an editor keeps.
const COPIES: [&str; 5] = ["-BAK", "-ORIG", "-SAVE", "-SWP", "-OLD"];

/// What stands behind `hold-lay:` in LINE. A program can write its own time ahead of it.
fn held_by(line: &str) -> Option<&str> {
    let mut rest = line;
    loop {
        if let Some(found) = behind(rest, HOLD_LAY) {
            return Some(found);
        }
        let (first, more) = rest.trim_start().split_once(char::is_whitespace)?;
        let time = first.starts_with(|c: char| c.is_ascii_digit() || c == '[');
        let time = time
            && first
                .chars()
                .all(|c| c.is_ascii_digit() || "-:.,TZ+/[]()".contains(c));
        if !time && first != "UTC" {
            return None;
        }
        rest = more;
    }
}

/// Whether a release changes a file that such a line names. One that names nothing which stands counts as changed.
pub type Changes<'a> = &'a dyn Fn(&str) -> bool;

/// Whether the line `hold-files: NAME` means the file PATH: `bin/tool` also stands for `bin/tool.MACHINE`, and a directory for each file
/// below it.
pub fn means(name: &str, path: &str) -> bool {
    let more = path.strip_prefix(name.trim_end_matches('/'));
    more.is_some_and(|more| more.is_empty() || more.starts_with(['.', '/']))
}

/// Why no lay comes now by PLACES: files in which a campaign or a run of it says so for some hours, and directories of such files. The
/// programs `ready` of the joins ask this through `kit-store holds`, so one reader takes each such word. A file whose text the store does not
/// get, since its mode closes it, it is too long or somebody writes it now, can hold such a line, so it holds. Without CHANGES a word that names
/// its files holds each release.
pub fn holding(
    places: &[&Path],
    changes: Option<Changes>,
    since: SystemTime,
) -> Res<Option<String>> {
    let (mut found, mut held) = (Vec::new(), Vec::new());
    for place in places {
        let name = place.as_os_str().as_bytes();
        let directory = name.ends_with(b"/") || name.ends_with(b"/.");
        // The caller reads the reason where it reads that of any other hold.
        let place = match absolute(place) {
            Err(why) => {
                held.push((None, why));
                continue;
            }
            Ok(None) => continue,
            Ok(Some(place)) => place,
        };
        let place = &place;
        let from = begin(place);
        let named = match look(&from, place) {
            Stands::Gone => continue,
            Stands::Shut(why) => {
                let own = !directory && why.starts_with(&format!("{} ", place.display()));
                let word = match own {
                    true => Word::of(&from, place, Some(Kind::Hold))?,
                    false => None,
                };
                match word.filter(|word| !word.meta.is_dir()) {
                    Some(word) => found.push(word),
                    None => held.push((None, format!("{why}{SHUT}"))),
                }
                continue;
            }
            Stands::There(named) => named,
        };
        if !modes::is_directory(&named).at(place.display())? {
            if directory {
                held.push((None, format!("{} is no directory{SHUT}", place.display())));
                continue;
            }
            found.extend(Word::of(&from, place, Some(Kind::Hold))?);
            continue;
        }
        let names = match modes::names(&named) {
            Err(why) => {
                let why = format!("{} does not read: {why}{SHUT}", place.display());
                held.push((None, why));
                continue;
            }
            Ok(names) => names,
        };
        for name in names {
            let path = place.join(name);
            // An editor writes its own file beside the one that it has open.
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if !name.starts_with('.') && !name.ends_with('~') {
                let word = Word::of(&from, &path, Some(Kind::Hold))?;
                found.extend(word.map(|word| Word {
                    listed: true,
                    ..word
                }));
            }
        }
    }
    for word in found {
        let word = Word { since, ..word };
        let own = Kind::of(&word.name).is_some_and(Kind::holds);
        if word.past() {
            continue;
        }
        let end = word.until();
        let holds = format!("{} holds each lay{}", cut(&word.name, 200), word.stands());
        if let Some(why) = word.shut.as_ref().filter(|_| !word.meta.is_dir()) {
            held.push((end, format!("{why}{SHUT}. {holds}")));
            continue;
        }
        if !word.meta.is_dir() && word.text().is_none() {
            let path = word.path.display();
            held.push((end, format!("{path}: {UNSEEN}. {holds}")));
            continue;
        }
        // A file of another name says it by its line alone, such as the record of a run in `var/timed`.
        if !own && word.hold().is_none() {
            continue;
        }
        let Some(kind) = word.now().filter(|kind| kind.holds()) else {
            continue;
        };
        let files = word.files();
        let spares = |changes: Changes| !files.iter().any(|name| changes(name));
        if !files.is_empty() && changes.is_some_and(spares) {
            continue;
        }
        held.push((end, sentence(&word, kind)));
    }
    // The one that ends last says how long the wait is, and one without an end comes ahead of it.
    held.sort_by_key(|(end, _)| (end.is_none(), *end));
    Ok(held.pop().map(|(_, said)| said))
}

pub const NO_HOUR: &str = "its hour does not read";

/// Why WORD holds a lay, for the last line of a `ready`: with `later` and the end ahead of it, where it has one.
fn sentence(word: &Word, kind: Kind) -> String {
    let (name, said) = (cut(&word.name, 200), word.hold().unwrap_or_default());
    let said = cut(said.trim(), 200);
    match (kind, word.until()) {
        (Kind::Hold, Some(end)) if word.timed() => {
            let end = rfc3339(end);
            format!("later {}Z hold-lay: {name} until {}Z: {said}", &end[..16], &end[..16])
                .trim_end_matches([':', ' '])
                .to_owned()
        }
        (Kind::Unread, _) => format!(
            "keeps {name}: {NO_HOUR}, so it holds each lay{}. It wants a line `hold-lay: WHY until HH:MM` in UTC, with a date \
             ahead of the hour where it is a later day: {said}",
            word.stands()
        ),
        _ => format!("keeps {name} holds each lay{}", word.stands()),
    }
}

/// `since` caps a valid RFC 3339 `holds_since` at the current time. A state read error or a missing or invalid field yields the current time.
pub fn since(top: &Top) -> SystemTime {
    let now = SystemTime::now();
    let state = match files::optional::<Value>(&top.at("state.json")) {
        Ok(None) => return SystemTime::UNIX_EPOCH,
        state => state.ok().flatten(),
    };
    let since = state.and_then(|state| parse_rfc3339(state["holds_since"].as_str()?));
    since.map_or(now, |since| since.min(now))
}

/// When the entry of META last changed, which a write, a move and a change of the mode do.
fn came(meta: &Metadata) -> SystemTime {
    let part = |part: i64| u64::try_from(part).unwrap_or_default();
    let (seconds, nanos) = (part(meta.ctime()), part(meta.ctime_nsec()));
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds) + Duration::from_nanos(nanos)
}

/// The first look at one text of a campaign's file. A later change of the mode renews no hold by this.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Sight {
    /// The time of the text.
    wrote: String,
    /// The file itself, and its length. Another file or text that takes its place under the same time has come anew.
    node: u64,
    #[serde(default)]
    bytes: u64,
    /// When the file came to its place.
    put: String,
    /// The pass that saw it first.
    #[serde(default)]
    seen: String,
}

/// By the campaign and the name of the file.
pub type Sights = BTreeMap<String, Sight>;

/// None: a build that noted none wrote the state, so the time of the text counts as it did there.
fn sights(top: &Top) -> Option<Sights> {
    match files::optional::<Value>(&top.at("state.json")) {
        Ok(Some(mut state)) => serde_json::from_value(state.get_mut(SEEN)?.take()).ok(),
        _ => Some(Sights::new()),
    }
}

/// What the last pass noted, with each file of CAMPAIGNS that stands now. The words of a campaign that do not read now stay as they were. Unless
/// WHOLE, another campaign can be here too, and what is known of one that CAMPAIGNS does not name stays.
pub fn seen<'a>(top: &Top, campaigns: impl Iterator<Item = &'a str>, whole: bool) -> Sights {
    let now = SystemTime::now();
    let last = sights(top).unwrap_or_default();
    let mut all = Sights::new();
    let campaigns: BTreeSet<_> = campaigns.collect();
    if !whole {
        let of = |name: &str| {
            name.split('/')
                .next()
                .is_some_and(|own| campaigns.contains(own))
        };
        let others = last.iter().filter(|(name, _)| !of(name));
        all.extend(others.map(|(name, sight)| (name.clone(), sight.clone())));
    }
    for campaign in campaigns {
        let key = |name: &str| format!("{campaign}/{name}");
        match words(top, campaign) {
            Ok(words) => all.extend(words.into_iter().flatten().map(|word| {
                let sight = Sight {
                    wrote: rfc3339(word.at),
                    node: word.meta.ino(),
                    bytes: word.meta.len(),
                    put: rfc3339(word.put),
                    seen: rfc3339(word.seen.unwrap_or(now)),
                };
                (key(&word.name), sight)
            })),
            Err(_) => {
                let own = last.iter().filter(|(name, _)| name.starts_with(&key("")));
                all.extend(own.map(|(name, sight)| (name.clone(), sight.clone())));
            }
        }
    }
    all
}

/// Why the words of a campaign are not known.
enum Lost {
    /// The campaign keeps others out of its directory. That is its own choice, and it holds each lay.
    Shut(String),
    Unread(String),
}

impl From<String> for Lost {
    fn from(why: String) -> Self {
        Lost::Unread(why)
    }
}

/// The words of CAMPAIGN, the latest last. None: this host has no place for them, or the campaign has none there.
fn words(top: &Top, campaign: &str) -> Res<Option<Vec<Word>>> {
    all_of(top, campaign).map_err(|lost| match lost {
        Lost::Shut(why) | Lost::Unread(why) => why,
    })
}

fn all_of(top: &Top, campaign: &str) -> Result<Option<Vec<Word>>, Lost> {
    // The campaign can lead its link to another directory during the look. The words of that one count.
    for _ in 0..3 {
        let (seen, all) = listed(top, campaign)?;
        let same = match (way(top, campaign)?, &seen) {
            (Some((from, dir)), Some((was, named))) => {
                dir == *was && modes::leads_to(&from, &dir, named)
            }
            (now, was) => now.is_none() && was.is_none(),
        };
        if same {
            return Ok(all);
        }
    }
    Err(format!("the directory of {campaign} changes with each look").into())
}

/// Where the look at the campaign's directory begins, and that directory without links.
fn way(top: &Top, campaign: &str) -> Result<Option<(PathBuf, PathBuf)>, Lost> {
    let place = top.at("words");
    // The store's own program is no campaign.
    if campaign == HOST || !files::stands(&place) {
        return Ok(None);
    }
    if !place.is_dir() {
        return Err(format!("{}: it leads to no directory", place.display()).into());
    }
    // The place is a link of the host's owner, and the campaign's directory in it can be one too. Each directory on the way has to let others in.
    let shut = |why: String| Lost::Shut(format!("{why}{SHUT}"));
    let own = place.parent().unwrap_or(&place);
    let Some(dir) = modes::real_from(own, &place.join(campaign)).map_err(shut)? else {
        return Ok(None);
    };
    // From here on each look goes the whole way anew, so a directory that takes the place of another one is asked too.
    let own = own.canonicalize().at(own.display())?;
    let from = match dir.starts_with(&own) {
        true => own,
        false => begin(&dir),
    };
    Ok(Some((from, dir)))
}

/// The campaign's directory without links with its entry, and the words in it.
type Listed = (Option<(PathBuf, OwnedFd)>, Option<Vec<Word>>);

fn listed(top: &Top, campaign: &str) -> Result<Listed, Lost> {
    let Some((from, dir)) = way(top, campaign)? else {
        return Ok((None, None));
    };
    let named = match look(&from, &dir) {
        Stands::Gone => return Ok((None, None)),
        Stands::Shut(why) => return Err(Lost::Shut(format!("{why}{SHUT}"))),
        Stands::There(named) => named,
    };
    // The campaign can put a file there. That is its own doing and no fault of the host.
    if !modes::is_directory(&named).at(dir.display())? {
        return Err(Lost::Shut(format!(
            "{} is no directory{SHUT}",
            dir.display()
        )));
    }
    let all = modes::names(&named).map_err(|why| match why.kind() {
        // The campaign bars its owner or everybody. That is its own doing too.
        ErrorKind::PermissionDenied => {
            Lost::Shut(format!("{} does not read: {why}{SHUT}", dir.display()))
        }
        _ => Lost::Unread(format!("{}: {why}", dir.display())),
    })?;
    let place = top.at("words");
    let own = place.parent().unwrap_or(&place).to_owned();
    let by = (own, place.join(campaign));
    let (since, sights, mut found) = (since(top), sights(top), Vec::new());
    let state = files::optional::<Value>(&top.at("state.json"))
        .ok()
        .flatten()
        .unwrap_or_default();
    let harms = &state["harms"];
    for name in all {
        let path = dir.join(name);
        let Some(mut word) = Word::of(&from, &path, None)? else {
            continue;
        };
        word.by = Some(by.clone());
        word.listed = true;
        word.since = since;
        if let Some(sights) = &sights {
            let sight = sights.get(&format!("{campaign}/{}", word.name));
            let sight = sight.filter(|sight| {
                let file = (word.meta.ino(), word.meta.len());
                (sight.node, sight.bytes) == file && sight.wrote == rfc3339(word.at)
            });
            word.seen = sight.and_then(|sight| {
                // A build that noted no pass has the arrival alone.
                parse_rfc3339(&sight.seen).or_else(|| parse_rfc3339(&sight.put))
            });
            let put = sight.and_then(|sight| parse_rfc3339(&sight.put));
            word.put = put
                .unwrap_or_else(|| came(&word.meta))
                .min(SystemTime::now());
        }
        let back = &harms[format!("{campaign}/{}", word.name)];
        let same = back[0].as_str().is_some_and(|at| at == rfc3339(word.at));
        word.back = back[1].as_str().filter(|_| same).and_then(parse_rfc3339);
        if let Some(kind) = word.now() {
            word.kind = kind;
            found.push(word);
        }
    }
    found.sort_by(|a, b| (a.at, &a.name).cmp(&(b.at, &b.name)));
    Ok((Some((dir, named)), Some(found)))
}

/// The latest word that ends the holds ahead of it.
fn freed(words: &[Word]) -> Option<&Word> {
    words.iter().rfind(|word| word.kind == Kind::Free)
}

/// The word that ends HOLD, whichever release waits.
fn ended<'a>(words: &'a [Word], hold: &Word) -> Option<&'a Word> {
    let mut all = words.iter().filter(|word| word.kind == Kind::Free);
    all.rfind(|free| free.ends(hold))
}

/// What holds each lay now: no later file of the campaign frees them.
fn standing(words: &[Word]) -> impl DoubleEndedIterator<Item = &Word> {
    let all = words.iter().filter(|word| word.kind.holds());
    all.filter(|word| ended(words, word).is_none())
}

fn said(word: &Word) -> String {
    format!(
        "{} of {}",
        word.name.chars().take(200).collect::<String>(),
        rfc3339(word.at)
    )
}

/// Why RELEASE is not laid now, by the campaign's own word. BACK: it is the way back of a stop. The reason begins with `keeps`, since the
/// campaign's own word makes the wait no fault. A word that does not read holds too, and the next pass looks again.
pub fn holds(top: &Top, join: &Join, release: u64, back: bool) -> Option<String> {
    match words(top, &join.campaign) {
        Err(why) => Some(format!("the campaign's words do not read: {why}")),
        // Nobody has compared the release yet, so a word that names its files waits for the look ahead of the lay.
        Ok(words) => {
            let later: Changes = &|_| false;
            held(
                &words?,
                join,
                release,
                back,
                join.tree.as_ref().map(|_| later),
            )
        }
    }
}

/// Any standing word can hold RELEASE. A matching `rest` clears words at or before `rest.at`; only timed `Kind::Hold` words are exempt
/// among the remaining words.
pub fn stays(top: &Top, join: &Join, release: u64) -> bool {
    let words = words(top, &join.campaign).ok().flatten();
    let words = words.unwrap_or_default();
    let rests = rests(&words, join, release);
    let mut all = standing(&words).filter(|word| !rests.clone().any(|rest| rest.ends(word)));
    all.any(|word| !word.timed() || word.kind != Kind::Hold)
}

/// `rests` yields matching `rest: KIT N` words newest first. A malformed `rest` line leaves standing words in effect.
fn rests<'a>(
    words: &'a [Word],
    join: &'a Join,
    release: u64,
) -> impl Iterator<Item = &'a Word> + Clone {
    let names =
        move |(kit, n): &(String, _)| kit.eq_ignore_ascii_case(&join.kit) && *n == Some(release);
    let rests = move |word: &&Word| {
        let (read, lost) = word.names("rest");
        word.kind == Kind::Rest && lost.is_empty() && read.iter().any(names)
    };
    words.iter().rev().filter(rests)
}

fn rest<'a>(words: &'a [Word], join: &'a Join, release: u64) -> Option<&'a Word> {
    rests(words, join, release).next()
}

fn held(
    words: &[Word],
    join: &Join,
    release: u64,
    back: bool,
    changes: Option<Changes>,
) -> Option<String> {
    let needs = |word: &&Word| {
        let files = word.files();
        !word.timed() || files.is_empty() || {
            changes.is_none_or(|changes| files.iter().any(|name| changes(name)))
        }
    };
    let rests = rests(words, join, release);
    let last = standing(words)
        .filter(needs)
        .filter(|word| !rests.clone().any(|rest| rest.ends(word)))
        .max_by_key(|word| word.counts())?;
    if back && last.kind == Kind::Harm {
        return None;
    }
    let way = format!(
        "with a file {FREE}-..., or for this release with a line `rest: {} {release}` in a file {REST}-...",
        join.kit
    );
    let ends = match (last.until(), last.kind) {
        (Some(end), Kind::Hold) if last.timed() => {
            format!(
                " until {}. It ends by itself then, or sooner {way}",
                rfc3339(end)
            )
        }
        (Some(_), _) => format!("{}. It ends sooner {way}", last.stands()),
        (None, Kind::Harm) => format!(
            ". It ends {way}. By itself it ends a day after the way back, which a line `back: KIT N` in it asks for"
        ),
        (None, _) => last.stands(),
    };
    let shut = last.shut.as_ref();
    let shut = shut.map_or(String::new(), |why| format!(" ({why}, so nobody reads it)"));
    Some(format!(
        "keeps the campaign's word: {}{shut} holds each lay{ends}",
        said(last)
    ))
}

/// Whether the campaign has said itself which files its programs hold the sum of. The join can say it, and a file `KIT-STORE-PINS`, also
/// one without a row.
pub fn pinned(top: &Top, join: &Join) -> bool {
    let words = words(top, &join.campaign).ok().flatten();
    let own = words.iter().flatten().any(|word| word.kind == Kind::Pins);
    own || join.pinned.is_some()
}

/// The file in which the campaign lets RELEASE be laid now. A join's `ready` gets it, and reads no such file by itself.
pub fn rested(top: &Top, join: &Join, release: u64) -> Option<PathBuf> {
    let words = words(top, &join.campaign).ok()??;
    rest(&words, join, release).map(|word| word.path.clone())
}

/// Why JOIN gets no lay that changes PATHS now: the campaign's word, or a program of the campaign that holds the sum of one of them.
pub fn keeps(
    top: &Top,
    join: &Join,
    (release, back): (u64, bool),
    paths: &[&str],
    changes: Changes,
) -> Option<String> {
    let unread = |why| Some(format!("the campaign's words do not read: {why}"));
    waits(top, join, (release, back), paths, changes).unwrap_or_else(unread)
}

fn waits(
    top: &Top,
    join: &Join,
    (release, back): (u64, bool),
    paths: &[&str],
    changes: Changes,
) -> Res<Option<String>> {
    let words = words(top, &join.campaign)?.unwrap_or_default();
    let why = held(&words, join, release, back, Some(changes));
    if why.is_some() || back || rest(&words, join, release).is_some() {
        return Ok(why);
    }
    let mut all = join.pinned.clone().unwrap_or_default();
    for word in words.iter().filter(|word| word.kind == Kind::Pins) {
        let text = word.text();
        let text =
            text.ok_or_else(|| format!("{}: it is closed, or longer than 64 KiB", word.name))?;
        all.extend(pins(text).map_err(|why| format!("{}: {why}", word.name))?);
    }
    let held = all.iter().filter_map(|pin| {
        let path = paths.iter().find(|path| pin.holds(path)).copied();
        // A list that follows from the other files changes with each of them.
        let follows = || join.renewed.iter().find(|path| pin.holds(path));
        let path = path.or_else(|| follows().map(String::as_str))?;
        let [path, program, does] = [path, &pin.program, &pin.does].map(|text| cut(text, 200));
        Some(format!("{path}, by {program}: {does}"))
    });
    let held: Vec<_> = held.collect();
    if held.is_empty() {
        return Ok(None);
    }
    let more = match held.len().saturating_sub(5) {
        0 => String::new(),
        more => format!("; and {more} more"),
    };
    Ok(Some(format!(
        "keeps the campaign's pins: it changes a file whose sum a program of the campaign holds: {}{more}. It waits for a line \
         `rest: {} {release}` of the campaign in a file {REST}-...",
        held[..held.len().min(5)].join("; "),
        join.kit
    )))
}

/// The release that a campaign wants back.
pub struct Ask {
    pub file: String,
    /// The kit with the number, so another edit of the file asks for nothing new.
    pub line: String,
    pub at: SystemTime,
    /// The name of the file and its time.
    pub said: String,
    pub release: Option<u64>,
}

/// What the files of a campaign with a harm ask for one kit.
pub struct Asked {
    /// The last one that stands and has a line `back: KIT N` or `back: KIT`.
    pub last: Option<Ask>,
    /// The name of each such file, also of one that a later word freed.
    pub files: BTreeSet<String>,
    /// The name of each one that no later word freed.
    pub stands: BTreeSet<String>,
    /// The time of the last word that frees.
    pub freed: Option<SystemTime>,
}

/// None: the campaign closed the directory of its words. It asks for nothing then, what it asked for before stays, and its lays wait.
pub fn asks(top: &Top, join: &Join) -> Res<Option<Asked>> {
    let words = match all_of(top, &join.campaign) {
        Err(Lost::Shut(_)) => return Ok(None),
        Err(Lost::Unread(why)) => return Err(why),
        Ok(words) => words.unwrap_or_default(),
    };
    let ask = |word: &Word| {
        // The last line counts, so one that a person adds below another is read.
        let mut all = word.names("back").0.into_iter();
        let (_, release) = all.rfind(|(kit, _)| kit.eq_ignore_ascii_case(&join.kit))?;
        let number = release.map_or(String::new(), |n| format!(" {n}"));
        Some(Ask {
            file: word.name.clone(),
            line: format!("{}{number}", join.kit),
            at: word.at,
            said: said(word),
            release,
        })
    };
    let mut harms = standing(&words)
        .rev()
        .filter(|word| word.kind == Kind::Harm);
    let last = harms.find_map(ask);
    let all = words.iter().filter(|word| word.kind == Kind::Harm);
    let stands = standing(&words).filter(|word| word.kind == Kind::Harm);
    Ok(Some(Asked {
        last,
        files: all.map(|word| word.name.clone()).collect(),
        stands: stands.map(|word| word.name.clone()).collect(),
        freed: freed(&words).map(|word| word.at),
    }))
}

/// A file of a harm, for `State::harms`.
pub struct Harm {
    pub file: String,
    pub at: String,
    /// The last line `back:` for each kit: the kit, and the line as `Ask` has it. Empty: one does not read, or none is there.
    pub back: Vec<(String, String)>,
}

pub fn harms(top: &Top, campaign: &str) -> Res<Vec<Harm>> {
    let words = match all_of(top, campaign) {
        Err(Lost::Shut(_)) => return Ok(Vec::new()),
        Err(Lost::Unread(why)) => return Err(why),
        Ok(words) => words.unwrap_or_default(),
    };
    let harms = words
        .iter()
        .filter(|word| Kind::of(&word.name) == Some(Kind::Harm));
    let harm = |word: &Word| {
        let (named, lost) = word.names("back");
        let mut back = BTreeMap::new();
        for (kit, release) in named.into_iter().filter(|_| lost.is_empty()) {
            let number = release.map_or(String::new(), |n| format!(" {n}"));
            back.insert(
                kit.to_ascii_lowercase(),
                (kit.clone(), format!("{kit}{number}")),
            );
        }
        Harm {
            file: word.name.clone(),
            at: rfc3339(word.at),
            back: back.into_values().collect(),
        }
    };
    Ok(harms.map(harm).collect())
}

/// The words of CAMPAIGN that its publisher has to know, and a sentence on each. KITS are those of the campaign at this host. None: the
/// campaign has no place for a word here.
pub fn rows(top: &Top, campaign: &str, kits: &[&str]) -> Option<Vec<(Value, String)>> {
    let words = match words(top, campaign) {
        Ok(words) => words?,
        Err(why) => {
            let line = format!("{campaign}: its words do not read, so nothing is laid: {why}");
            let row = json!({"campaign": campaign, "holds": true, "why": why});
            return Some(vec![(row, line)]);
        }
    };
    let row = |word: &Word| {
        let (named, lost) = word.asked(kits);
        let back = named.iter().filter(|_| word.kind == Kind::Harm).take(4);
        let back = back.map(|(kit, release)| json!({"kit": kit, "release": release}));
        let row = json!({
            "campaign": campaign,
            "file": word.name.chars().take(250).collect::<String>(),
            "at": rfc3339(word.at),
            "holds": word.kind.holds(),
            "harm": word.kind == Kind::Harm,
            "unread": word.kind == Kind::Unread,
            "until": word.until().filter(|_| word.kind.holds() || word.kind == Kind::Past).map(rfc3339),
            "closed": word.text().is_none(),
            "back": back.collect::<Vec<_>>(),
            "lost": &lost[..lost.len().min(4)],
        });
        let holds = format!("holds each lay of this campaign{}", word.stands());
        let what = match word.kind {
            Kind::Unread if word.shut.is_some() => {
                let why = word.shut.as_deref().unwrap_or_default();
                format!("can let a release by or hold it, and nobody reads it, since {why}. So it {holds}")
            }
            Kind::Unread => {
                format!("reads as no word of the store and can be meant as one, so it {holds}")
            }
            Kind::Call => {
                "is no word of the store. It holds no lay, and the campaign's driver reads it"
                    .into()
            }
            Kind::Past if Kind::of(&word.name) == Some(Kind::Harm) => {
                "holds nothing, since the campaign went back a day ago as it asked".into()
            }
            Kind::Past => "holds nothing, since its hour has passed".into(),
            Kind::Rest if named.is_empty() => "names no release, so it lets nothing by".into(),
            Kind::Rest if !word.names("rest").1.is_empty() => "lets nothing by".into(),
            Kind::Rest => "lets a release by".into(),
            Kind::Harm if named.is_empty() => {
                format!("{holds}, and asks for no release, so it has no end of its own")
            }
            Kind::Harm => {
                let all = named.iter().take(4).map(|(kit, release)| match release {
                    Some(release) => format!("{kit} {release}"),
                    None => format!("{kit} as it was before"),
                });
                format!(
                    "{holds}, and asks for {}",
                    all.collect::<Vec<_>>().join(", ")
                )
            }
            _ => match word.until().filter(|_| word.timed()) {
                Some(end) => {
                    let (end, files) = (rfc3339(end), word.files());
                    match files.is_empty() {
                        true => format!("holds each lay of this campaign until {end}"),
                        false => format!(
                            "holds each lay that changes {} until {end}",
                            cut(&files.join(", "), 200)
                        ),
                    }
                }
                None => holds,
            },
        };
        let lost = lost.first().map_or(String::new(), |line| {
            format!(
                ". Its line `{line}` does not read as a kit of this campaign and a release, and nothing was done by it"
            )
        });
        (
            row,
            format!("{campaign}: its file {} {what}{lost}", said(word)),
        )
    };
    let mut all: Vec<_> = standing(&words).rev().take(8).map(row).collect();
    // What the driver of the campaign reads, and a line that lets nothing by.
    let new = |word: &&Word| {
        // A file can come with an older date, and its place there is new.
        let ended = word.until().filter(|_| word.kind == Kind::Past);
        let came = ended.map_or(came(&word.meta), |ended| ended.max(came(&word.meta)));
        let calls = match word.kind {
            Kind::Rest => {
                let (named, lost) = word.asked(kits);
                named.is_empty() || !lost.is_empty()
            }
            kind => matches!(kind, Kind::Call | Kind::Past),
        };
        calls && came.elapsed().is_ok_and(|age| age.as_secs() < DAY)
    };
    all.extend(words.iter().rev().filter(new).take(8).map(row));
    // A hold that came to this name behind the word that ends it was perhaps meant to stand.
    let late = |word: &&Word| {
        let free = ended(&words, word).filter(|_| word.kind.holds())?;
        let since = free.at.duration_since(SystemTime::UNIX_EPOCH);
        let since = since.map_or(0, |since| since.as_secs());
        let came = u64::try_from(word.meta.ctime()).is_ok_and(|at| at > since);
        came.then_some(free)
    };
    let late = words.iter().filter_map(|word| Some((word, late(&word)?)));
    all.extend(late.take(8).map(|(word, free)| {
        let line = format!(
            "{campaign}: its file {} holds nothing, since {} is later by its date",
            said(word),
            said(free)
        );
        let row = json!({"campaign": campaign, "file": word.name, "holds": false, "ended": true});
        (row, line)
    }));
    Some(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::durable::staging;
    use std::fs;

    /// The campaign's directory is another one by the time of the read, with a link of the same name back to the file of the first look. Rejects a
    /// reader that follows that link, and one that reads a file which the campaign's name does not lead to any more.
    #[test]
    fn a_word_is_read_by_the_name_of_its_directory_and_by_no_link_in_it() {
        let base = staging(&std::env::temp_dir().join("word-by")).unwrap();
        fs::create_dir(&base).unwrap();
        let base = base.canonicalize().unwrap();
        for dir in ["first", "second"] {
            fs::create_dir(base.join(dir)).unwrap();
            fs::set_permissions(base.join(dir), fs::Permissions::from_mode(0o755)).unwrap();
        }
        let file = base.join("first/KIT-STORE-HARM");
        fs::write(&file, "back: camp 1\n").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        let link = base.join("words");
        std::os::unix::fs::symlink(base.join("first"), &link).unwrap();
        let word = || {
            let mut word = Word::of(&base, &file, None).unwrap().unwrap();
            word.by = Some((base.clone(), link.clone()));
            word
        };
        assert_eq!(word().text(), Some("back: camp 1\n"));
        let late = word();
        std::os::unix::fs::symlink(&file, base.join("second/KIT-STORE-HARM")).unwrap();
        fs::remove_file(&link).unwrap();
        std::os::unix::fs::symlink(base.join("second"), &link).unwrap();
        assert_eq!(late.text(), None);
        fs::remove_dir_all(base).unwrap();
    }

    /// Rejects a word that is read by a name which others could list at the first look and not at the read. One that its reader knows by itself
    /// needs no list.
    #[test]
    fn a_word_that_a_list_named_is_read_while_others_may_list_it() {
        let base = staging(&std::env::temp_dir().join("word-listed")).unwrap();
        fs::create_dir_all(base.join("timed")).unwrap();
        let (base, mode) = (base.canonicalize().unwrap(), fs::Permissions::from_mode);
        for dir in [base.clone(), base.join("timed")] {
            fs::set_permissions(dir, mode(0o755)).unwrap();
        }
        let file = base.join("timed/record");
        fs::write(&file, "hold-lay: a set\n").unwrap();
        fs::set_permissions(&file, mode(0o644)).unwrap();
        let word = |listed| {
            let word = Word::of(&base, &file, Some(Kind::Hold));
            Word {
                listed,
                ..word.unwrap().unwrap()
            }
        };
        let (known, listed, early) = (word(false), word(true), word(true));
        assert!(early.text().is_some());
        fs::set_permissions(base.join("timed"), mode(0o711)).unwrap();
        assert_eq!(listed.text(), None);
        assert!(known.text().is_some());
        fs::set_permissions(base.join("timed"), mode(0o700)).unwrap();
        assert_eq!(word(false).text(), None);
        fs::remove_dir_all(base).unwrap();
    }

    /// Rejects a word that reads its file for each question. A campaign that writes the file between two of them would then get no answer to
    /// the second, and its hold would count as a file without one.
    #[test]
    fn a_word_keeps_the_text_that_it_read_first() {
        let base = std::env::temp_dir().canonicalize().unwrap();
        let file = staging(&base.join("word")).unwrap();
        fs::write(&file, "hold-lay: a grade until 23:59\n").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        let word = Word::of(&base, &file, Some(Kind::Hold));
        let word = word.unwrap().unwrap();
        assert!(word.text().is_some());
        fs::write(&file, "").unwrap();
        let later = SystemTime::now() + Duration::from_secs(60);
        let open = fs::File::options().append(true).open(&file).unwrap();
        open.set_modified(later).unwrap();
        assert_eq!(word.hold().as_deref(), Some(" a grade until 23:59"));
        fs::remove_file(file).unwrap();
    }

    /// Rejects a hold that counts as ended by the time of its first look, where the campaign wrote its file again behind that look.
    #[test]
    fn a_hold_that_is_renewed_behind_the_look_at_its_time_has_not_ended() {
        let base = staging(&std::env::temp_dir().join("word-renewed")).unwrap();
        fs::create_dir(&base).unwrap();
        let base = base.canonicalize().unwrap();
        fs::set_permissions(&base, fs::Permissions::from_mode(0o755)).unwrap();
        // The look at the modes asks nothing of the directory that it begins at, so the file lies one below it.
        let dir = base.join("said");
        fs::create_dir(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        let (file, other) = (dir.join("KIT-STORE-HOLD"), dir.join("new"));
        let write = |path: &Path, body: &str, days: u64| {
            fs::write(path, body).unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o644)).unwrap();
            let open = fs::File::options().append(true).open(path).unwrap();
            let wrote = SystemTime::now() - Duration::from_secs(days * DAY);
            open.set_modified(wrote).unwrap();
        };
        let word = || Word::of(&base, &file, None).unwrap().unwrap();
        for read_first in [false, true] {
            write(&file, "a doubt\n", 2);
            assert_eq!(word().now(), Some(Kind::Past));
            let early = word();
            assert!(!read_first || early.text().is_some());
            write(&file, "a doubt\n", 0);
            assert_eq!(early.now(), Some(Kind::Hold));
            write(&file, "a doubt\n", 2);
            let early = word();
            assert!(!read_first || early.text().is_some());
            write(&other, "a doubt\n", 2);
            fs::rename(&other, &file).unwrap();
            assert_eq!(early.now(), Some(Kind::Hold));
        }
        for (listed, kind) in [(true, Kind::Hold), (false, Kind::Past)] {
            let early = Word { listed, ..word() };
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o711)).unwrap();
            assert_eq!(early.now(), Some(kind));
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let gone = word();
        fs::remove_file(&file).unwrap();
        assert_eq!(gone.now(), Some(Kind::Past));
        fs::remove_dir_all(base).unwrap();
    }

    /// Rejects an hour that passed ahead of midnight and is taken for the next one behind it, so that its hold lasts a day more.
    #[test]
    fn an_hour_is_the_first_one_from_an_hour_ahead_of_its_word() {
        let minute = |day: u64, hour: u64, minute: u64| (day * 24 + hour) * 60 + minute;
        let time = |minutes: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(minutes * 60);
        for (wrote, (hour, past), ends) in [
            (minute(7, 0, 7), (23, 37), minute(6, 23, 37)),
            (minute(7, 0, 7), (23, 7), minute(7, 23, 7)),
            (minute(7, 0, 7), (0, 37), minute(7, 0, 37)),
            (minute(7, 15, 0), (14, 30), minute(7, 14, 30)),
            (minute(7, 15, 0), (14, 0), minute(8, 14, 0)),
            (minute(7, 23, 50), (0, 20), minute(8, 0, 20)),
            // An archive can date each of its files at the start of 1970.
            (0, (2, 0), minute(0, 2, 0)),
        ] {
            let end = End {
                day: None,
                second: minute(0, hour, past) * 60,
            };
            assert_eq!(
                end.at(time(wrote)),
                Some(time(ends)),
                "{wrote} {hour}:{past}"
            );
        }
    }
}
