//! The campaign's go: a file in which the campaign names the release that the store may lay now.

use crate::files::{At, Res};
use crate::head;
use crate::host::{Join, Laid, Top};
use crate::lay;
use crate::modes::{begin, look, names as names_in, open, Stands};
use crate::pass;
use crate::text::{parse_rfc3339, rfc3339};
use rustix::fs::{renameat_with, RenameFlags, CWD};
use rustix::io::Errno;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{ErrorKind, Read};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The start of the name that a used file gets. The name of a go file starts otherwise.
const USED: &str = "KIT-STORE-USED-";

/// The most bytes of a go file that the store reads.
const LONGEST: u64 = 1 << 16;

/// What a campaign has to do for a release of this kit, as its join says it.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    #[serde(default)]
    pub minutes: Option<u64>,
    /// What the driver does behind the lay.
    #[serde(default)]
    pub then: String,
}

/// A release that asks for the campaign's go.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Asks {
    /// The number of the release in the channel.
    pub release: u64,
    pub since: String,
    /// What a file that stands lacks.
    pub lacks: Option<String>,
    /// How many files the lay changes, and the directories that hold them.
    pub files: usize,
    pub places: Vec<String>,
    /// What the publisher wrote for this release. None: it was not read yet.
    pub text: Option<String>,
    /// How the last lay by a go ended.
    pub failed: Option<String>,
    /// The go was given, and the lay waits for `ready` alone.
    pub given: bool,
}

/// The mark of each go file that a join used and that still stands, with the release that it opened.
pub type Used = BTreeMap<String, u64>;

/// A go that opens one release.
pub struct Go {
    /// The file as it stood: its number and the time of its last write.
    pub mark: String,
}

struct Seen {
    path: PathBuf,
    /// What keeps the store from the text.
    shut: Option<String>,
    text: String,
    at: SystemTime,
    mark: String,
}

/// Whether the `go` of a join leads to PATH. A `*` at its end takes each file whose name starts so.
fn covers(go: &Path, path: &Path) -> bool {
    match go.to_str().and_then(|go| go.strip_suffix('*')) {
        Some(start) => {
            go.parent() == path.parent()
                && path.to_str().is_some_and(|path| path.starts_with(start))
        }
        None => go == path,
    }
}

/// The file that the campaign writes.
pub fn written(go: &Path) -> PathBuf {
    let go = go.to_string_lossy();
    PathBuf::from(go.strip_suffix('*').unwrap_or(&go))
}

/// Refuses a path that no go file can have.
pub fn check(go: &Path) -> Res<()> {
    let start = written(go);
    let start = start.to_str().filter(|start| !start.contains('*'));
    let name = start.and_then(|start| Some(start.rsplit_once('/')?.1));
    let own = |name: &str| !name.starts_with(USED) && !USED.starts_with(name);
    match go.is_absolute() && name.is_some_and(own) {
        true => Ok::<_, String>(()),
        false => Err(format!(
            "go: {}: expected the absolute path of a file, with a `*` at its end at most, and no name that a used \
             file gets, {USED}...",
            go.display()
        )),
    }?;
    // Two joins that read one file have to name it by one path.
    let dir = go.parent().unwrap_or(go);
    match fs::canonicalize(dir).at(dir.display())? == *dir {
        true => Ok(()),
        false => Err(format!(
            "go: {}: expected a directory without links",
            dir.display()
        )),
    }
}

/// The paths in the directory of GO, which others may list and enter. None: it does not stand. The error says what keeps the store out.
fn beside(go: &Path) -> Res<Option<Vec<PathBuf>>> {
    let dir = go.parent().unwrap_or(go);
    match look(&begin(dir), dir) {
        Stands::Gone => Ok(None),
        Stands::Shut(why) => Err(why),
        Stands::There(named) => {
            let all = names_in(&named).at(dir.display())?;
            Ok(Some(all.into_iter().map(|name| dir.join(name)).collect()))
        }
    }
}

/// The go files of this path that stand now, with the last one that was written first.
fn standing(go: &Path) -> Res<Vec<Seen>> {
    let all = beside(go)?.unwrap_or_default().into_iter();
    let mut seen: Vec<_> = all
        .filter(|path| covers(go, path))
        .filter_map(read)
        .collect();
    seen.sort_by_key(|seen| std::cmp::Reverse(seen.at));
    Ok(seen)
}

/// A file as it stands: its number, its length and the time of its last write.
fn mark(meta: &fs::Metadata) -> String {
    let (at, more) = (meta.mtime(), meta.mtime_nsec());
    format!("{} {} {at}.{more:09}", meta.ino(), meta.len())
}

fn read(path: PathBuf) -> Option<Seen> {
    let named = match look(&begin(&path), &path) {
        Stands::There(named) => Ok(named),
        Stands::Shut(shut) => Err(shut),
        Stands::Gone => return None,
    };
    if let Err(shut) = named {
        let meta = path.symlink_metadata().ok()?;
        return Some(Seen {
            at: meta.modified().ok()?,
            mark: mark(&meta),
            text: String::new(),
            shut: Some(shut),
            path,
        });
    }
    let mut file = open(&named.ok()?).ok()?;
    let meta = file.metadata().ok()?;
    let mut text = Vec::new();
    (&mut file).take(LONGEST + 1).read_to_end(&mut text).ok()?;
    // The next pass reads a file that the campaign writes at this moment.
    if mark(&file.metadata().ok()?) != mark(&meta) {
        return None;
    }
    // The end of a longer file would be a part of a line.
    if text.len() as u64 > LONGEST {
        text.clear();
    }
    let text = String::from_utf8_lossy(&text).into_owned();
    let mark = mark(&meta);
    let at = meta.modified().ok()?;
    Some(Seen {
        path,
        shut: None,
        text,
        at,
        mark,
    })
}

/// The joins of this store beside this one that read PATH.
fn others<'a>(joins: &'a [Laid], join: &'a Join, path: &'a Path) -> impl Iterator<Item = &'a Join> {
    let all = joins.iter().flat_map(|laid| &laid.join);
    let all = all.filter(|other| (&other.campaign, &other.kit) != (&join.campaign, &join.kit));
    all.filter(|other| other.go.as_ref().is_some_and(|go| covers(go, path)))
}

/// The go files that JOIN used, in words for a campaign that it leaves. They are the campaign's own.
pub fn stays(join: &Join) -> Option<String> {
    let dir = join.go.as_ref()?.parent()?;
    let start = format!("{USED}{}-release-", join.kit);
    let names = beside(join.go.as_ref()?).ok()??.into_iter();
    let names = names.filter_map(|path| Some(path.file_name()?.to_string_lossy().into_owned()));
    let mut names: Vec<_> = names.filter(|name| name.starts_with(&start)).collect();
    names.sort();
    let word = if names.len() == 1 {
        "go file stays"
    } else {
        "go files stay"
    };
    (!names.is_empty()).then(|| {
        format!(
            "{}: {} used {word} in {}: {}",
            join.campaign,
            names.len(),
            dir.display(),
            lay::list(&names)
        )
    })
}

/// Whether the campaign has given its go for RELEASE, which waits since SINCE. USED holds the mark of each file that this
/// join used. The error says what the file that stands lacks, or nothing where none stands.
pub fn given(
    top: &Top,
    join: &Join,
    release: u64,
    since: Option<&str>,
    used: &Used,
) -> Res<Result<Go, Option<String>>> {
    let Some(go) = &join.go else {
        return Ok(Err(None));
    };
    let (joins, unread) = top.joins()?;
    let since = since.and_then(parse_rfc3339);
    let mut lacks = None;
    let all = match standing(go) {
        Err(why) => return Ok(Err(Some(format!("{why}, so nobody reads a go in it")))),
        Ok(all) => all,
    };
    for seen in all {
        if used.contains_key(&seen.mark) {
            continue;
        }
        if let Some(shut) = seen.shut {
            lacks.get_or_insert(format!("{shut}, so nobody reads it"));
            continue;
        }
        let name = seen.path.file_name().unwrap_or_default();
        let name = name.to_string_lossy().into_owned();
        let old = join.go_minutes.filter(|minutes| {
            let old = seen.at.elapsed().unwrap_or_default();
            old > Duration::from_secs(minutes.saturating_mul(60))
        });
        // A join that does not read can be one of the others.
        let alone = unread.is_empty() && others(&joins, join, &seen.path).next().is_none();
        let line = names(&seen.text, &join.kit, release, alone);
        let named = line == Some(true) || line.is_some() && since.is_some_and(|at| at <= seen.at);
        match (named, old) {
            (true, None) => return Ok(Ok(Go { mark: seen.mark })),
            (true, Some(minutes)) => {
                lacks.get_or_insert(format!("{name} is older than {minutes} minutes"));
            }
            (false, _) => {
                lacks.get_or_insert(match line {
                    Some(_) => format!("{name} is older than the wait of this release"),
                    None => format!("{name} has no line `{} release {release}`", join.kit),
                });
            }
        }
    }
    Ok(Err(lacks))
}

/// True: a line names this release. False: a line says `all`. A line that names no kit counts where this join is ALONE.
fn names(text: &str, kit: &str, release: u64, alone: bool) -> Option<bool> {
    // A person writes it, in capitals and with other spaces too.
    let plain = |line: &str| {
        line.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_lowercase()
    };
    let bare = format!("release {release}");
    let whole = plain(&format!("{kit} {bare}"));
    let lines = || text.lines().map(plain);
    match lines().any(|line| line == whole || alone && line == bare) {
        true => Some(true),
        false => lines().any(|line| line == "all").then_some(false),
    }
}

/// Gives each go file that was used its other name, once no other join of this store waits for a word in it.
pub fn clear(top: &Top, joins: &[Laid]) -> Res<()> {
    for join in joins.iter().flat_map(|laid| &laid.join) {
        let Some(go) = &join.go else { continue };
        let went = lay::record(top, join)?.unwrap_or_default().went;
        if went.is_empty() {
            continue;
        }
        // What stands in a closed directory stays as it is.
        let Ok(all) = standing(go) else { continue };
        for seen in all {
            let Some(release) = went.get(&seen.mark) else {
                continue;
            };
            if !others(joins, join, &seen.path)
                .any(|other| seen.shut.is_some() || needs(top, other, &seen))
            {
                let at = rfc3339(SystemTime::now()).replace(['-', ':', '.'], "");
                put_by(&seen, &format!("{USED}{}-release-{release}-{at}", join.kit))?;
            }
        }
        // A mark goes once its file has gone.
        if let Some(stand) = marks(go) {
            let stand: Used = went
                .clone()
                .into_iter()
                .filter(|(mark, _)| stand.contains(mark))
                .collect();
            if stand != went {
                // Else a loss of power could bring the file back behind its mark.
                let dir = go.parent().unwrap_or(go);
                fs::File::open(dir)
                    .and_then(|dir| dir.sync_all())
                    .at(dir.display())?;
                lay::note_went(top, join, stand)?;
            }
        }
    }
    Ok(())
}

/// The mark of each go file of this path. None: one that stands cannot be looked at, so nothing says which are gone.
fn marks(go: &Path) -> Option<BTreeSet<String>> {
    // A directory that is away for now can come back with a file that was used.
    let all = beside(go).ok()??;
    let mut marks = BTreeSet::new();
    for path in all.iter().filter(|path| covers(go, path)) {
        match path.symlink_metadata() {
            Ok(meta) => _ = marks.insert(mark(&meta)),
            Err(why) if why.kind() == ErrorKind::NotFound => {}
            Err(_) => return None,
        }
    }
    Some(marks)
}

/// Gives the file SEEN the name NAME, with a number behind it where that name stands. A file that the campaign wrote anew
/// since keeps its own.
fn put_by(seen: &Seen, name: &str) -> Res<()> {
    let alone = |from: &Path, to: &Path| renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE);
    let mut to = seen.path.with_file_name(name);
    let mut more = 1;
    while let Err(why) = alone(&seen.path, &to) {
        if why == Errno::NOENT {
            return Ok(());
        }
        if why != Errno::EXIST || more == 100 {
            return Err(why).at(seen.path.display());
        }
        more += 1;
        to.set_file_name(format!("{name}-{more}"));
    }
    if to
        .symlink_metadata()
        .is_ok_and(|meta| mark(&meta) != seen.mark)
    {
        // A still later one can stand there by now, and that one counts.
        let _ = alone(&to, &seen.path);
    }
    Ok(())
}

/// Whether SEEN holds a word for a release that OTHER has not laid.
fn needs(top: &Top, other: &Join, seen: &Seen) -> bool {
    let Ok(held) = lay::record(top, other) else {
        return true;
    };
    let held = held.unwrap_or_default();
    if held.went.contains_key(&seen.mark) {
        return false;
    }
    let asks = held
        .refusal
        .as_ref()
        .and_then(|refusal| refusal.asks.as_ref());
    if let Some(asks) = asks {
        let since = parse_rfc3339(&asks.since).is_some_and(|at| at <= seen.at);
        match names(&seen.text, &other.kit, asks.release, false) {
            Some(true) => return true,
            Some(false) if since => return true,
            _ => {}
        }
    }
    // The line can stand ahead of its release.
    let start = format!("{} release ", other.kit);
    let mut lines = seen
        .text
        .lines()
        .filter_map(|line| line.trim().strip_prefix(&start));
    let laid = pass::base_of(top, &pass::key_of(other), held.generation);
    let laid = laid.unwrap_or(held.generation / pass::STEP);
    lines.any(|number| number.parse::<u64>().is_ok_and(|number| number > laid))
}

/// Whether JOIN asks CAMPAIGN. A kit of the whole host asks the campaign whose directory holds its go file.
fn is_of(join: &Join, campaign: &str) -> bool {
    let dir = join.go.as_ref().and_then(|go| go.parent()?.file_name());
    join.campaign == campaign || dir.is_some_and(|dir| dir == campaign)
}

/// PATH as one word of a shell.
fn word(path: &Path) -> String {
    let path = path.to_string_lossy();
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-".contains(c);
    match path.chars().all(plain) {
        true => path.into_owned(),
        false => format!("'{}'", path.replace('\'', "'\\''")),
    }
}

/// One line for each release that waits for the go of CAMPAIGN, or of any campaign of this host.
pub fn offers(top: &Top, campaign: Option<&str>) -> Res<Vec<String>> {
    let (joins, unread) = top.joins()?;
    let (mut said, mut stopped) = (Vec::new(), Vec::new());
    let stops = pass::State::of(top).stops;
    let joins = joins.iter().flat_map(|laid| &laid.join);
    for join in joins.filter(|join| campaign.is_none_or(|campaign| is_of(join, campaign))) {
        let (Some(go), Some(held)) = (&join.go, lay::record(top, join)?) else {
            continue;
        };
        if let Some(why) = stops.get(&pass::part_of(join)) {
            let now = match pass::told(top, &pass::key_of(join), held.generation) {
                0 => "its own files".to_owned(),
                now => pass::named(now),
            };
            let (campaign, kit) = (&join.campaign, &join.kit);
            stopped.push(format!(
                "{campaign}: {kit}: {why}. The campaign has {now}, and nothing is asked of it"
            ));
        }
        let Some(asks) = held
            .refusal
            .as_ref()
            .and_then(|refusal| refusal.asks_for_go())
        else {
            continue;
        };
        let stands = pass::told(top, &pass::key_of(join), held.generation);
        said.push(line(join, go, asks, stands));
    }
    let of = campaign.map_or("a campaign on this host".to_owned(), str::to_owned);
    let count = match said.len() {
        0 => format!("No release waits for the go of {of}"),
        1 => format!("1 release waits for the go of {of}. Leaving it changes nothing"),
        more => format!("{more} releases wait for the go of {of}. Leaving them changes nothing"),
    };
    said.insert(0, count);
    said.extend(stopped);
    if let Some(frozen) = head::frozen(top) {
        said.push(format!(
            "The channel is {}. A go opens such a kit behind the freeze",
            frozen.sentence()
        ));
    }
    let unread = unread
        .iter()
        .map(|why| format!("A join does not read: {why}"));
    said.extend(unread);
    Ok(said)
}

fn line(join: &Join, go: &Path, asks: &Asks, held: u64) -> String {
    let (kit, release) = (&join.kit, asks.release);
    let mut said = format!("{}: {kit} release {release}", join.campaign);
    match asks.text.as_deref().map(str::trim) {
        // The channel did not answer. Each pass asks for it again.
        None => said += ": the publisher's text has not been read yet",
        Some("") => said += ": the publisher wrote no text",
        Some(text) => said += &format!(": {}", text.trim_end_matches('.')),
    }
    let files = if asks.files == 1 { "file" } else { "files" };
    said += &format!(
        ". It changes {} {files} in {}",
        asks.files,
        lay::list(&asks.places)
    );
    let offer = join.offer.clone().unwrap_or_default();
    if let Some(minutes) = offer.minutes {
        said += &format!(". It takes {minutes} minutes");
    }
    if !offer.then.trim().is_empty() {
        said += &format!(". Behind it: {}", offer.then.trim().trim_end_matches('.'));
    }
    if let Some(why) = &asks.failed {
        said += &format!(
            ". Its last lay here did not end well: {}",
            why.replace('\n', " | ")
        );
    }
    let stands = match held {
        0 => "the campaign's own files".to_owned(),
        held => pass::named(held),
    };
    // A file of its own takes no word of another file along. Where the join allows one name alone, the new word stands for
    // the whole file.
    let mut file = written(go);
    if file != *go {
        let start = file.display();
        let dash = if start.to_string().ends_with('-') {
            ""
        } else {
            "-"
        };
        file = format!("{start}{dash}{kit}-{release}").into();
    }
    said + &format!(
        ". Go: (umask 022; echo '{kit} release {release}' > {}). Way back: {stands}",
        word(&file)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The campaign writes its file anew behind the store's look. Rejects a store that puts the new word by unread, and one
    /// that writes over a used file.
    #[test]
    fn a_go_file_that_was_written_anew_keeps_its_name() {
        let dir = std::env::temp_dir().join(format!("kit-store-go-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("GO");
        fs::write(&path, "a release 1").unwrap();
        let seen = read(path.clone()).unwrap();
        fs::write(dir.join("new"), "a release 2").unwrap();
        fs::rename(dir.join("new"), &path).unwrap();
        put_by(&seen, "USED").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "a release 2");
        assert!(!dir.join("USED").exists());
        put_by(&read(path.clone()).unwrap(), "USED").unwrap();
        fs::write(&path, "a release 3").unwrap();
        put_by(&read(path.clone()).unwrap(), "USED").unwrap();
        for (name, text) in [("USED", "a release 2"), ("USED-2", "a release 3")] {
            assert_eq!(fs::read_to_string(dir.join(name)).unwrap(), text);
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_path_is_one_word_of_a_shell() {
        assert_eq!(word(Path::new("/a/GO")), "/a/GO");
        assert_eq!(word(Path::new("/a b/it's")), "'/a b/it'\\''s'");
    }
}
