//! What a campaign says to the store in a file of its own: that nothing is laid now, that a release does harm, that a release may be laid
//! now, and which of its own programs hold the sum of a file of a kit. The file lies in `words/CAMPAIGN/` of the store, where `words` is a
//! link of the host to the directory in which each campaign has its own. Without that link no campaign has a word here.

use crate::files::{At, Res};
use crate::host::{Join, Top};
use crate::lay::regular;
use crate::text::rfc3339;
use rustix::fs::CWD;
use serde::{Deserialize, Serialize};
use std::fs::Metadata;
use std::io::{ErrorKind, Read};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::SystemTime;

/// How the name of each file begins. A name counts for itself, so a campaign needs no form for the text of a hold.
const HARM: &str = "KIT-STORE-HARM";
const HOLDS: [&str; 2] = ["KIT-STORE-HOLD", "KIT-STORE-AT-ONCE-hold"];
const FREE: &str = "KIT-STORE-FREE";
const REST: &str = "KIT-STORE-REST";
const PINS: &str = "KIT-STORE-PINS";

/// The most of one file that is read. A longer one has no line for the store.
const LONGEST: u64 = 64 * 1024;

/// The mark of a release that goes back for one campaign: its first word is the campaign.
pub const BACK: &str = ".kit/back";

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
pub fn pins(text: &str) -> Vec<Pin> {
    let rows = text.lines().filter(|line| !line.trim().is_empty());
    let rows = rows.filter(|line| !line.starts_with('#'));
    let row = |line: &str| {
        let mut parts = line.split('\t').map(|part| part.trim().to_owned());
        let path = parts.next().unwrap_or_default();
        let or = |part: Option<String>, else_: &str| {
            part.filter(|part| !part.is_empty())
                .unwrap_or_else(|| else_.into())
        };
        Pin {
            path: path.trim_start_matches("./").to_owned(),
            program: or(parts.next(), "a program of the campaign"),
            does: or(parts.next(), "it says nothing on another sum"),
        }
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
    fn is(&self, start: &str) -> bool {
        self.name.starts_with(start)
    }

    fn holds(&self) -> bool {
        HOLDS.iter().any(|start| self.is(start))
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
            Some((kit, release.and_then(|word| word.parse().ok())))
        };
        text.lines().filter_map(line).collect()
    }
}

/// The words of CAMPAIGN, the latest last.
fn words(top: &Top, campaign: &str) -> Res<Vec<Word>> {
    let dir = top.at("words").join(campaign);
    let all = match dir.read_dir() {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        all => all.at(dir.display())?,
    };
    let mut found = Vec::new();
    for entry in all {
        let entry = entry.at(dir.display())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if ![HARM, FREE, REST, PINS]
            .iter()
            .chain(&HOLDS)
            .any(|start| name.starts_with(start))
        {
            continue;
        }
        // The campaign can take the file away in this moment.
        let Ok(meta) = entry.metadata() else { continue };
        found.push(Word {
            name,
            at: meta.modified().at(dir.display())?,
            path: entry.path(),
            meta,
        });
    }
    found.sort_by(|a, b| (a.at, &a.name).cmp(&(b.at, &b.name)));
    Ok(found)
}

/// The harm and the hold that stand: no later file of the campaign frees the lays.
fn standing(words: &[Word]) -> impl DoubleEndedIterator<Item = &Word> {
    let free = words.iter().rfind(|word| word.is(FREE)).map(|word| word.at);
    let all = words.iter().filter(|word| word.is(HARM) || word.holds());
    all.filter(move |word| free.is_none_or(|free| word.at >= free))
}

fn said(word: &Word) -> String {
    format!(
        "{} of {}",
        word.name.chars().take(200).collect::<String>(),
        rfc3339(word.at)
    )
}

/// Why the campaign of JOIN gets nothing laid now, by its own word. A join without `tree` takes no release then.
pub fn stops(top: &Top, campaign: &str) -> Option<String> {
    match words(top, campaign) {
        Err(why) => Some(format!("the campaign's words do not read: {why}")),
        Ok(words) => {
            let last = standing(&words).next_back()?;
            Some(format!("the campaign holds each lay by {}", said(last)))
        }
    }
}

/// What a lay is, as far as a word of the campaign lets it by.
pub struct Goes<'a> {
    pub release: u64,
    /// It brings back what the campaign had ahead of a stopped release, or it is made to do so for this campaign.
    pub back: bool,
    /// The way back of a stop alone.
    pub stop: bool,
    /// The paths that it writes or takes out.
    pub paths: Vec<&'a str>,
}

/// Why JOIN gets this lay not now. A word that does not read holds it too, and the next pass looks again.
pub fn keeps(top: &Top, join: &Join, goes: &Goes) -> Option<String> {
    let unread = |why| Some(format!("the campaign's words do not read: {why}"));
    waits(top, join, goes).unwrap_or_else(unread)
}

/// The reason begins with `keeps`, since the campaign's own word makes the wait no fault.
fn waits(top: &Top, join: &Join, goes: &Goes) -> Res<Option<String>> {
    let words = words(top, &join.campaign)?;
    let last = standing(&words).next_back();
    let rest = words.iter().rfind(|word| {
        let names = |(kit, release)| kit == join.kit && release == Some(goes.release);
        word.is(REST) && word.names("rest:").into_iter().any(names)
    });
    if rest.is_some_and(|rest| last.is_none_or(|last| rest.at >= last.at)) {
        return Ok(None);
    }
    let harm = last.is_some_and(|last| last.is(HARM));
    if let Some(last) = last.filter(|_| !(harm && goes.back)) {
        return Ok(Some(format!(
            "keeps the campaign's word: {} holds each lay. It ends with a file {FREE}-..., or for this release with a line `rest: {} {}` in \
             a file {REST}-...",
            said(last),
            join.kit,
            goes.release
        )));
    }
    if goes.stop || harm && goes.back {
        return Ok(None);
    }
    let mut all = join.pinned.clone().unwrap_or_default();
    for word in words.iter().filter(|word| word.is(PINS)) {
        let text = word.text();
        let text =
            text.ok_or_else(|| format!("{}: it is closed, or longer than 64 KiB", word.name))?;
        all.extend(pins(&text));
    }
    // A list that follows from the other files changes with each of them.
    let follows = |pin: &Pin| join.renewed.contains(&pin.path);
    let held = all.iter().filter_map(|pin| {
        let path = goes.paths.iter().find(|path| pin.holds(path)).copied();
        let path = path.or_else(|| follows(pin).then_some(&*pin.path))?;
        Some(format!("{path}, by {}: {}", pin.program, pin.does))
    });
    let held: Vec<_> = held.collect();
    if held.is_empty() {
        return Ok(None);
    }
    let more = held.len().saturating_sub(5);
    let more = match more {
        0 => String::new(),
        more => format!("; and {more} more"),
    };
    Ok(Some(format!(
        "keeps the campaign's pins: it changes a file whose sum a program of the campaign holds: {}{more}. It waits for a line `rest: {} {}` \
         of the campaign in a file {REST}-...",
        held[..held.len().min(5)].join("; "),
        join.kit,
        goes.release
    )))
}

/// The words of CAMPAIGN that stand, for its publisher.
pub fn rows(top: &Top, campaign: &str) -> Vec<serde_json::Value> {
    let words = match words(top, campaign) {
        Ok(words) => words,
        Err(why) => return vec![serde_json::json!({"campaign": campaign, "unread": why})],
    };
    let last = standing(&words).rev().take(8);
    let row = |word: &Word| {
        let back = word.names("back:").into_iter().filter(|_| word.is(HARM));
        let back = back
            .take(4)
            .map(|(kit, release)| serde_json::json!({"kit": kit, "release": release}));
        serde_json::json!({
            "campaign": campaign,
            "file": word.name.chars().take(250).collect::<String>(),
            "at": rfc3339(word.at),
            "harm": word.is(HARM),
            "back": back.collect::<Vec<_>>(),
        })
    };
    last.map(row).collect()
}
