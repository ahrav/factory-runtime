//! What a campaign says to the store in a file of its own: that nothing is laid now, that a release does harm and which one it wants back,
//! that a release may be laid now, and which of its own programs hold the sum of a file of a kit. The file lies in `words/CAMPAIGN/` of the
//! store, where `words` is a link of the host to the directory in which each campaign has its own.

use crate::files::{self, At, Res};
use crate::host::{Join, Top, HOST};
use crate::lay::regular;
use crate::text::rfc3339;
use rustix::fs::CWD;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs::Metadata;
use std::io::{ErrorKind, Read};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

/// How the name of each file begins. A name counts for itself, so a campaign needs no form for the text of a hold.
const START: &str = "KIT-STORE-";
const HARM: &str = "KIT-STORE-HARM";
const HOLDS: [&str; 2] = ["KIT-STORE-HOLD", "KIT-STORE-AT-ONCE-hold"];
const FREE: &str = "KIT-STORE-FREE";
const REST: &str = "KIT-STORE-REST";
const PINS: &str = "KIT-STORE-PINS";

/// The most of one file that is read. A longer one has no line for the store.
const LONGEST: u64 = 64 * 1024;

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

struct Word {
    name: String,
    at: SystemTime,
    path: PathBuf,
    meta: Metadata,
}

impl Word {
    /// A word that lets a lay go on needs the end of the name or a mark behind START, so `KIT-STORE-FREEZE` frees nothing.
    fn is(&self, start: &str) -> bool {
        let rest = self.name.strip_prefix(start);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(['-', '.', '_']))
    }

    fn harms(&self) -> bool {
        self.starts(HARM)
    }

    fn holds(&self) -> bool {
        HOLDS.iter().any(|start| self.starts(start))
    }

    fn starts(&self, start: &str) -> bool {
        let name = self.name.get(..start.len());
        name.is_some_and(|name| name.eq_ignore_ascii_case(start))
    }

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

    /// Each `KIT N` that a line `START KIT N` of this file names. Without a number, or with another word there, N is None.
    fn names(&self, start: &str) -> Vec<(String, Option<u64>)> {
        let text = self.text().unwrap_or_default();
        let line = |line: &str| {
            let line = line.trim().trim_start_matches(['-', '*', ' ', '`']);
            let mut words = line.strip_prefix(start)?.split_whitespace();
            let kit = words.next()?.trim_matches(['`', '*', '.', ',']).to_owned();
            let release = words
                .next()
                .map(|word| word.trim_matches(['`', '*', '.', ',']));
            // A longer one is no name of a kit, and the host's report has a bound.
            (kit.len() <= 96).then_some(())?;
            Some((kit, release.and_then(|word| word.parse().ok())))
        };
        text.lines().filter_map(line).collect()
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
        if !name
            .get(..START.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(START))
        {
            continue;
        }
        let meta = match entry.metadata() {
            // The campaign can take the file away in this moment.
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            meta => meta.at(entry.path().display())?,
        };
        let word = Word {
            name,
            at: meta.modified().at(dir.display())?,
            path: entry.path(),
            meta,
        };
        let frees = word.is(FREE) || word.is(REST);
        // A date to come would free each hold of the time until then.
        let early = word.at > SystemTime::now() + Duration::from_secs(5);
        if word.harms() || word.holds() || word.is(PINS) || frees && !early {
            found.push(word);
        }
    }
    found.sort_by(|a, b| (a.at, &a.name).cmp(&(b.at, &b.name)));
    Ok(Some(found))
}

fn freed(words: &[Word]) -> Option<&Word> {
    words.iter().rfind(|word| word.is(FREE))
}

/// The harm and the hold that stand: no later file of the campaign frees the lays.
fn standing(words: &[Word]) -> impl DoubleEndedIterator<Item = &Word> {
    let free = freed(words).map(|word| word.at);
    let all = words.iter().filter(|word| word.harms() || word.holds());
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
    words.iter().rfind(|word| {
        let names = |(kit, n)| kit == join.kit && n == Some(release);
        word.is(REST) && word.names("rest:").into_iter().any(names)
    })
}

fn held(words: &[Word], join: &Join, release: u64, back: bool) -> Option<String> {
    let last = standing(words).next_back()?;
    let rests = rest(words, join, release).is_some_and(|rest| rest.at >= last.at);
    if rests || back && last.harms() {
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
    for word in words.iter().filter(|word| word.is(PINS)) {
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
    /// The name of the file with the kit and the number, so another edit of it asks for nothing new.
    pub word: String,
    /// The name of the file and its time.
    pub said: String,
    pub release: Option<u64>,
}

/// What the last harm that stands asks with a line `back: KIT N` or `back: KIT` for this kit.
pub fn asks(top: &Top, join: &Join) -> Res<Option<Ask>> {
    let words = words(top, &join.campaign)?.unwrap_or_default();
    let ask = |word: &Word| {
        let mut all = word.names("back:").into_iter();
        let (_, release) = all.find(|(kit, _)| *kit == join.kit)?;
        let number = release.map_or(String::new(), |n| format!(" {n}"));
        Some(Ask {
            word: format!("{} back: {}{number}", word.name, join.kit),
            said: said(word),
            release,
        })
    };
    let mut harms = standing(&words).rev().filter(|word| word.harms());
    Ok(harms.find_map(ask))
}

/// The words of CAMPAIGN that stand, for its publisher, and a sentence on each. None: the campaign has no place for a word here.
pub fn rows(top: &Top, campaign: &str) -> Option<Vec<(Value, String)>> {
    let words = match words(top, campaign) {
        Ok(words) => words?,
        Err(why) => {
            let line = format!("{campaign}: its words do not read, so nothing is laid: {why}");
            return Some(vec![(json!({"campaign": campaign, "unread": why}), line)]);
        }
    };
    let row = |word: &Word| {
        let back = word.names("back:").into_iter().filter(|_| word.harms());
        let back = back
            .take(4)
            .map(|(kit, release)| json!({"kit": kit, "release": release}));
        let row = json!({
            "campaign": campaign,
            "file": word.name.chars().take(250).collect::<String>(),
            "at": rfc3339(word.at),
            "harm": word.harms(),
            "closed": word.text().is_none(),
            "back": back.collect::<Vec<_>>(),
        });
        let line = format!(
            "{campaign}: its file {} holds each lay of this campaign",
            said(word)
        );
        (row, line)
    };
    let mut all: Vec<_> = standing(&words).rev().take(8).map(row).collect();
    // A hold that came to this name behind the word that ends it was perhaps meant to stand.
    if let Some(free) = freed(&words) {
        let late = |word: &&Word| {
            let since = free.at.duration_since(SystemTime::UNIX_EPOCH);
            let since = since.map_or(0, |since| since.as_secs());
            (word.harms() || word.holds())
                && word.at < free.at
                && u64::try_from(word.meta.ctime()).is_ok_and(|at| at > since)
        };
        all.extend(words.iter().filter(late).take(8).map(|word| {
            let line = format!(
                "{campaign}: its file {} holds nothing, since {} is later by its date",
                said(word),
                said(free)
            );
            (
                json!({"campaign": campaign, "file": word.name, "ended": true}),
                line,
            )
        }));
    }
    Some(all)
}
