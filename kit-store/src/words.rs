//! What a campaign says to the store in a file of its own: that nothing is laid now, that a release does harm and which one it wants back,
//! that a release may be laid now, and which of its own programs hold the sum of a file of a kit. The file lies in `words/CAMPAIGN/` of the
//! store, where `words` is a link of the host to the directory in which each campaign has its own. A person writes it, so each word is read
//! in any case and with other spaces. What can be meant as a word and does not read so holds each lay, and `status` names it.

use crate::files::{self, At, Res};
use crate::host::{Join, Top, HOST};
use crate::lay::regular;
use crate::text::rfc3339;
use rustix::fs::CWD;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs::Metadata;
use std::io::{ErrorKind, Read};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

const START: &str = "KIT-STORE-";
const AT_ONCE: &str = "AT-ONCE-";
const FREE: &str = "KIT-STORE-FREE";
const REST: &str = "KIT-STORE-REST";

/// Beginnings of a name that is no word and can be meant as one.
const LIKE: [&str; 5] = ["FREE", "REST", "PIN", "STOP", "WAIT"];

/// A file of this name holds each lay for some hours, by a line `hold-lay: WHY until HH:MM`.
const HOLD_LAY: &str = "HOLD-LAY";

/// The most of one file that is read. A longer one has no line for the store.
const LONGEST: u64 = 64 * 1024;

const DAY: u64 = 24 * 3600;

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
        if path.is_empty() || path.contains(char::is_whitespace) {
            let line: String = line.chars().take(80).collect();
            return Err(format!(
                "the row {line:?} of pins has no tab behind its path"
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
    /// `KIT-STORE-AT-ONCE-` with other words behind it. A person reads it, and it holds nothing.
    Call,
    Free,
    Rest,
    Pins,
}

impl Kind {
    /// What NAME says. None: it is no word for the store.
    fn of(name: &str) -> Option<Kind> {
        let name = folded(name, "-");
        if name == HOLD_LAY {
            return Some(Kind::Hold);
        }
        let rest = name.strip_prefix(START)?;
        let (rest, other) = match rest.strip_prefix(AT_ONCE) {
            Some(rest) => (rest, Some(Kind::Call)),
            None => (rest, None),
        };
        let end = rest.find(|c: char| !c.is_ascii_alphabetic());
        // The name of a hold counts for itself, so `HOLDS` holds too. What lets a lay go on is the whole word alone.
        match &rest[..end.unwrap_or(rest.len())] {
            word if word.starts_with("HARM") => Some(Kind::Harm),
            word if word.starts_with("HOLD") => Some(Kind::Hold),
            "FREE" => Some(Kind::Free),
            "REST" => Some(Kind::Rest),
            "PINS" => Some(Kind::Pins),
            word if LIKE.iter().any(|like| word.starts_with(like)) => Some(Kind::Unread),
            _ => other,
        }
    }

    fn holds(self) -> bool {
        matches!(self, Kind::Harm | Kind::Hold | Kind::Unread)
    }
}

/// TEXT in capitals, with BETWEEN in the place of each run of spaces and low lines.
fn folded(text: &str, between: &str) -> String {
    let parts = text.split(|c: char| c.is_whitespace() || c == '_');
    let parts: Vec<_> = parts.filter(|part| !part.is_empty()).collect();
    parts.join(between).to_ascii_uppercase()
}

/// What stands behind `START:` in LINE, where START can stand in a list, in bold or as code.
fn behind<'a>(line: &'a str, start: &str) -> Option<&'a str> {
    let marks = ['-', '*', '>', '#', '`', ' ', '\t'];
    let line = line.trim_start_matches(marks);
    let word = line.get(..start.len())?;
    let rest = &line[word.len()..];
    let rest = rest.trim_start_matches(marks).strip_prefix(':');
    rest.filter(|_| word.eq_ignore_ascii_case(start))
}

/// `KIT N`, `KIT release N`, `release N of KIT` or `KIT` alone. None: it does not read so, or a word in it denies it.
fn named(text: &str) -> Option<(String, Option<u64>)> {
    let bare = |word: &str| {
        word.trim_matches(['`', '*', '.', ',', ';', '"'])
            .to_ascii_lowercase()
    };
    let words: Vec<_> = text.split_whitespace().map(bare).collect();
    if words
        .iter()
        .any(|word| ["no", "not", "never", "none"].contains(&&**word))
    {
        return None;
    }
    let small = ["", "release", "to", "of", "kit", "the", "number"];
    let mut words = words.iter().filter(|word| !small.contains(&&***word));
    let number = |word: &String| word.parse::<u64>().ok();
    let (first, second) = (words.next()?, words.next());
    // A further number leaves open which one is meant.
    if words.any(|word| number(word).is_some()) {
        return None;
    }
    let (kit, release) = match (number(first), second, second.and_then(number)) {
        (None, None, _) => (first, None),
        (None, _, Some(release)) => (first, Some(release)),
        (Some(release), Some(kit), None) => (kit, Some(release)),
        _ => return None,
    };
    // A longer one is no name of a kit, and the host's report has a bound.
    (kit.len() <= 96).then(|| (kit.clone(), release))
}

struct Word {
    kind: Kind,
    name: String,
    at: SystemTime,
    path: PathBuf,
    meta: Metadata,
}

impl Word {
    /// The text of an open file. A closed one stays closed, and its name still counts.
    fn text(&self) -> Option<String> {
        if self.meta.permissions().mode() & 0o004 == 0 || self.meta.len() > LONGEST {
            return None;
        }
        let mut text = Vec::new();
        let file = regular(CWD, &self.path).ok()?;
        file.take(LONGEST).read_to_end(&mut text).ok()?;
        Some(String::from_utf8_lossy(&text).into_owned())
    }

    /// What each line `START: KIT N` of this file names, and each such line that does not read.
    fn names(&self, start: &str) -> (Vec<(String, Option<u64>)>, Vec<String>) {
        let (mut read, mut lost) = (Vec::new(), Vec::new());
        for line in self.text().unwrap_or_default().lines() {
            match behind(line, start).map(named) {
                None => {}
                Some(Some(found)) => read.push(found),
                Some(None) => lost.push(line.trim().chars().take(120).collect()),
            }
        }
        (read, lost)
    }

    /// The end of a hold for some hours, in UTC: the first such hour behind the last write of the file. None: no line reads.
    fn until(&self) -> Option<SystemTime> {
        let hour = |line: &str| {
            let line = folded(behind(line, HOLD_LAY)?, " ");
            let (_, hour) = line.rsplit_once("UNTIL ")?;
            let hour = hour.trim_end_matches(['.', '`', '*', ' ']);
            let hour = hour.strip_suffix("UTC").unwrap_or(hour).trim_end();
            let (hour, minute) = hour.strip_suffix('Z').unwrap_or(hour).split_once(':')?;
            let read = |text: &str, most: u64| {
                let number = text.parse::<u64>().ok().filter(|number| *number < most);
                number.filter(|_| text.len() == 2)
            };
            Some(read(hour, 24)? * 3600 + read(minute, 60)? * 60)
        };
        let second = self.text()?.lines().rev().find_map(hour)?;
        let wrote = self.at.duration_since(SystemTime::UNIX_EPOCH).ok()?;
        let day = wrote.as_secs() - wrote.as_secs() % DAY;
        let end = Duration::from_secs(day + second);
        let end = if end <= wrote {
            end + Duration::from_secs(DAY)
        } else {
            end
        };
        Some(SystemTime::UNIX_EPOCH + end)
    }

    /// What the file says now, where its text or its date has a part in that. None: its hour has passed, or it is for `ready` alone.
    fn now(&self) -> Option<Kind> {
        if folded(&self.name, "-") == HOLD_LAY {
            // Such a file can name the few files that it needs. `ready` knows what a release changes of them.
            let text = self.text().unwrap_or_default();
            if text
                .lines()
                .any(|line| behind(line, "hold-files").is_some())
            {
                return None;
            }
            return match self.until() {
                None => Some(Kind::Unread),
                Some(end) => (end > SystemTime::now()).then_some(Kind::Hold),
            };
        }
        // A date to come would free each hold of the time until then.
        let early = self.at > SystemTime::now() + Duration::from_secs(5);
        Some(match self.kind {
            Kind::Free | Kind::Rest if early => Kind::Unread,
            kind => kind,
        })
    }
}

/// The words of CAMPAIGN, the latest last. None: this host has no place for them, or the campaign has none there.
fn words(top: &Top, campaign: &str) -> Res<Option<Vec<Word>>> {
    let place = top.at("words");
    // The store's own program is no campaign.
    if campaign == HOST || !files::stands(&place) {
        return Ok(None);
    }
    if !place.is_dir() {
        return Err(format!("{}: it leads to no directory", place.display()));
    }
    let dir = place.join(campaign);
    let all = match dir.read_dir() {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        all => all.at(dir.display())?,
    };
    let mut found = Vec::new();
    for entry in all {
        let entry = entry.at(dir.display())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(kind) = Kind::of(&name) else {
            continue;
        };
        let meta = match entry.metadata() {
            // The campaign can take the file away in this moment.
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            meta => meta.at(entry.path().display())?,
        };
        let mut word = Word {
            kind,
            name,
            at: meta.modified().at(dir.display())?,
            path: entry.path(),
            meta,
        };
        if let Some(kind) = word.now() {
            word.kind = kind;
            found.push(word);
        }
    }
    found.sort_by(|a, b| (a.at, &a.name).cmp(&(b.at, &b.name)));
    Ok(Some(found))
}

fn freed(words: &[Word]) -> Option<&Word> {
    words.iter().rfind(|word| word.kind == Kind::Free)
}

/// What holds each lay now: no later file of the campaign frees them.
fn standing(words: &[Word]) -> impl DoubleEndedIterator<Item = &Word> {
    let free = freed(words).map(|word| word.at);
    let all = words.iter().filter(|word| word.kind.holds());
    all.filter(move |word| free.is_none_or(|free| word.at >= free))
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
        Ok(words) => held(&words?, join, release, back),
    }
}

/// The latest word that names RELEASE with a line `rest: KIT N`.
fn rest<'a>(words: &'a [Word], join: &Join, release: u64) -> Option<&'a Word> {
    let names = |(kit, n): &(String, _)| kit.eq_ignore_ascii_case(&join.kit) && *n == Some(release);
    let rests = |word: &&Word| word.kind == Kind::Rest && word.names("rest").0.iter().any(names);
    words.iter().rev().find(rests)
}

fn held(words: &[Word], join: &Join, release: u64, back: bool) -> Option<String> {
    let last = standing(words).next_back()?;
    let rests = rest(words, join, release).is_some_and(|rest| rest.at >= last.at);
    if rests || back && last.kind == Kind::Harm {
        return None;
    }
    Some(format!(
        "keeps the campaign's word: {} holds each lay. It ends with a file {FREE}-..., or for this release with a line `rest: {} {release}` \
         in a file {REST}-...",
        said(last),
        join.kit
    ))
}

/// Why JOIN gets no lay that changes PATHS now: the campaign's word, or a program of the campaign that holds the sum of one of them.
pub fn keeps(
    top: &Top,
    join: &Join,
    (release, back): (u64, bool),
    paths: &[&str],
) -> Option<String> {
    let unread = |why| Some(format!("the campaign's words do not read: {why}"));
    waits(top, join, (release, back), paths).unwrap_or_else(unread)
}

fn waits(
    top: &Top,
    join: &Join,
    (release, back): (u64, bool),
    paths: &[&str],
) -> Res<Option<String>> {
    let words = words(top, &join.campaign)?.unwrap_or_default();
    let why = held(&words, join, release, back);
    if why.is_some() || back || rest(&words, join, release).is_some() {
        return Ok(why);
    }
    let mut all = join.pinned.clone().unwrap_or_default();
    for word in words.iter().filter(|word| word.kind == Kind::Pins) {
        let text = word.text();
        let text =
            text.ok_or_else(|| format!("{}: it is closed, or longer than 64 KiB", word.name))?;
        all.extend(pins(&text).map_err(|why| format!("{}: {why}", word.name))?);
    }
    let held = all.iter().filter_map(|pin| {
        let path = paths.iter().find(|path| pin.holds(path)).copied();
        // A list that follows from the other files changes with each of them.
        let follows = || join.renewed.iter().find(|path| pin.holds(path));
        let path = path.or_else(|| follows().map(String::as_str))?;
        Some(format!("{path}, by {}: {}", pin.program, pin.does))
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
    /// The name of the file, and the kit with the number, so another edit of it asks for nothing new.
    pub word: (String, String),
    /// The name of the file and its time.
    pub said: String,
    pub release: Option<u64>,
}

/// What the last harm that stands asks with a line `back: KIT N` or `back: KIT` for this kit, and the name of each harm that stands.
pub fn asks(top: &Top, join: &Join) -> Res<(Option<Ask>, BTreeSet<String>)> {
    let words = words(top, &join.campaign)?.unwrap_or_default();
    let ask = |word: &Word| {
        let mut all = word.names("back").0.into_iter();
        let (_, release) = all.find(|(kit, _)| kit.eq_ignore_ascii_case(&join.kit))?;
        let number = release.map_or(String::new(), |n| format!(" {n}"));
        Some(Ask {
            word: (word.name.clone(), format!("{}{number}", join.kit)),
            said: said(word),
            release,
        })
    };
    let harms = || {
        standing(&words)
            .rev()
            .filter(|word| word.kind == Kind::Harm)
    };
    let names = harms().map(|word| word.name.clone()).collect();
    let last = harms().find_map(ask);
    Ok((last, names))
}

/// The words of CAMPAIGN that its publisher has to know, and a sentence on each. None: the campaign has no place for a word here.
pub fn rows(top: &Top, campaign: &str) -> Option<Vec<(Value, String)>> {
    let words = match words(top, campaign) {
        Ok(words) => words?,
        Err(why) => {
            let line = format!("{campaign}: its words do not read, so nothing is laid: {why}");
            let row = json!({"campaign": campaign, "holds": true, "why": why});
            return Some(vec![(row, line)]);
        }
    };
    let row = |word: &Word| {
        let (named, lost) = match word.kind {
            Kind::Harm => word.names("back"),
            Kind::Rest => word.names("rest"),
            _ => (Vec::new(), Vec::new()),
        };
        let back = named.iter().filter(|_| word.kind == Kind::Harm).take(4);
        let back = back.map(|(kit, release)| json!({"kit": kit, "release": release}));
        let row = json!({
            "campaign": campaign,
            "file": word.name.chars().take(250).collect::<String>(),
            "at": rfc3339(word.at),
            "holds": word.kind.holds(),
            "harm": word.kind == Kind::Harm,
            "unread": word.kind == Kind::Unread,
            "closed": word.text().is_none(),
            "back": back.collect::<Vec<_>>(),
            "lost": &lost[..lost.len().min(4)],
        });
        let what = match word.kind {
            Kind::Unread => {
                "reads as no word of the store and can be meant as one, so it holds each lay of this campaign"
            }
            Kind::Call => "asks for a person, and it holds no lay",
            Kind::Rest => "lets a release by",
            _ => "holds each lay of this campaign",
        };
        let lost = lost.first().map_or(String::new(), |line| {
            format!(
                ". Its line `{line}` does not read as KIT and RELEASE, and nothing was done by it"
            )
        });
        (
            row,
            format!("{campaign}: its file {} {what}{lost}", said(word)),
        )
    };
    let mut all: Vec<_> = standing(&words).rev().take(8).map(row).collect();
    // What a person has to read, and a line that lets nothing by.
    let new = |word: &&Word| {
        let calls = match word.kind {
            Kind::Rest => !word.names("rest").1.is_empty(),
            kind => kind == Kind::Call,
        };
        calls && word.at.elapsed().is_ok_and(|age| age.as_secs() < DAY)
    };
    all.extend(words.iter().rev().filter(new).take(8).map(row));
    // A hold that came to this name behind the word that ends it was perhaps meant to stand.
    if let Some(free) = freed(&words) {
        let late = |word: &&Word| {
            let since = free.at.duration_since(SystemTime::UNIX_EPOCH);
            let since = since.map_or(0, |since| since.as_secs());
            word.kind.holds()
                && word.at < free.at
                && u64::try_from(word.meta.ctime()).is_ok_and(|at| at > since)
        };
        all.extend(words.iter().filter(late).take(8).map(|word| {
            let line = format!(
                "{campaign}: its file {} holds nothing, since {} is later by its date",
                said(word),
                said(free)
            );
            let row =
                json!({"campaign": campaign, "file": word.name, "holds": false, "ended": true});
            (row, line)
        }));
    }
    Some(all)
}
