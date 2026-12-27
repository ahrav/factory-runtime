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
const AT_ONCE: &str = "AT-ONCE";
const FREE: &str = "KIT-STORE-FREE";
const REST: &str = "KIT-STORE-REST";

/// Beginnings of a name that is no word and can be meant as a hold.
const STOPS: [&str; 4] = ["STOP", "WAIT", "PAUSE", "HALT"];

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
        if path.is_empty() || line.matches('\t').count() < 2 && path.contains(char::is_whitespace) {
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
    /// Another name that can be meant for this hour. A person reads it, and it holds nothing.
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
        let short = name.strip_prefix("KITSTORE-");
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
        let starts = |all: &[&str]| all.iter().any(|start| word.starts_with(start));
        Some(match word {
            _ if starts(&["HARM"]) => Kind::Harm,
            _ if starts(&["HOLD"]) => Kind::Hold,
            _ if starts(&STOPS) => Kind::Unread,
            _ if call.is_some() => Kind::Call,
            // `FREE-not-yet` and `REST-after-the-grade` put off what they say.
            "FREE" | "REST" if put_off || short.is_some() => Kind::Unread,
            "FREE" => Kind::Free,
            "REST" => Kind::Rest,
            "PINS" => Kind::Pins,
            _ if starts(&FREES) => Kind::Unread,
            // `NO` is a word and `NOTICE` is none of it.
            _ => {
                let whole = |more: &str| !more.starts_with(|c: char| c.is_ascii_alphanumeric());
                let mut calls = CALLS.iter().filter_map(|call| rest.strip_prefix(call));
                return calls.any(whole).then_some(Kind::Call);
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
    meta: Metadata,
}

impl Word {
    /// The text of an open file. A closed one stays closed, and its name still counts. The name can lead to another file by the time of the
    /// open, so the open file is asked again.
    fn text(&self) -> Option<String> {
        let open =
            |meta: &Metadata| meta.permissions().mode() & 0o004 != 0 && meta.len() <= LONGEST;
        let file = regular(CWD, &self.path).ok().filter(|_| open(&self.meta))?;
        let file = Some(file).filter(|file| {
            // The time of the word and its text belong to one write.
            let same = |meta: &Metadata| meta.modified().is_ok_and(|at| at == self.at);
            file.metadata().is_ok_and(|meta| open(&meta) && same(&meta))
        })?;
        let mut text = Vec::new();
        file.take(LONGEST).read_to_end(&mut text).ok()?;
        Some(String::from_utf8_lossy(&text).into_owned())
    }

    /// What each line `START: KIT N` of this file names, and each such line that does not read. One that does not read can be meant to take
    /// back the lines ahead of it, so they count no more.
    fn names(&self, start: &str) -> (Vec<(String, Option<u64>)>, Vec<String>) {
        let (mut read, mut lost) = (Vec::new(), Vec::new());
        for line in self.text().unwrap_or_default().lines() {
            match behind(line, start).map(|text| named(text, start == "back")) {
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

    /// The end of a hold for some hours, in UTC: the first such hour behind the last write of the file. None: no line reads.
    fn until(&self) -> Option<SystemTime> {
        let hour = |line: &str| {
            let line = folded(line, " ");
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
        // The last such line counts, so one that does not read is not passed over for an earlier one.
        let text = self.text()?;
        let last = text.lines().rev().find_map(|line| behind(line, HOLD_LAY))?;
        let second = hour(last)?;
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
        if hours(&self.name) {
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
                Some(end) if end > SystemTime::now() => Some(Kind::Hold),
                Some(_) => Some(Kind::Past),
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

/// The latest word that names RELEASE with a line `rest: KIT N`. One with a line that does not read lets nothing by.
fn rest<'a>(words: &'a [Word], join: &Join, release: u64) -> Option<&'a Word> {
    let names = |(kit, n): &(String, _)| kit.eq_ignore_ascii_case(&join.kit) && *n == Some(release);
    let rests = |word: &&Word| {
        let (read, lost) = word.names("rest");
        word.kind == Kind::Rest && lost.is_empty() && read.iter().any(names)
    };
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
    /// The time of the last word that frees.
    pub freed: Option<SystemTime>,
}

pub fn asks(top: &Top, join: &Join) -> Res<Asked> {
    let words = words(top, &join.campaign)?.unwrap_or_default();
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
    Ok(Asked {
        last,
        files: all.map(|word| word.name.clone()).collect(),
        freed: freed(&words).map(|word| word.at),
    })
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
            "closed": word.text().is_none(),
            "back": back.collect::<Vec<_>>(),
            "lost": &lost[..lost.len().min(4)],
        });
        let holds = "holds each lay of this campaign";
        let what = match word.kind {
            Kind::Unread => {
                format!("reads as no word of the store and can be meant as one, so it {holds}")
            }
            Kind::Call => {
                "is no word of the store. It holds no lay, and a person has to read it".into()
            }
            Kind::Past => "holds nothing, since its hour has passed".into(),
            Kind::Rest if named.is_empty() => "names no release, so it lets nothing by".into(),
            Kind::Rest if !word.names("rest").1.is_empty() => "lets nothing by".into(),
            Kind::Rest => "lets a release by".into(),
            Kind::Harm if named.is_empty() => format!("{holds}, and asks for no release"),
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
            _ => match word.until().filter(|_| hours(&word.name)) {
                Some(end) => format!("{holds} until {}", rfc3339(end)),
                None => holds.into(),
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
    // What a person has to read, and a line that lets nothing by.
    let new = |word: &&Word| {
        // A file can come with an older date, and its place there is new.
        let came = u64::try_from(word.meta.ctime()).unwrap_or_default();
        let came = SystemTime::UNIX_EPOCH + Duration::from_secs(came);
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
