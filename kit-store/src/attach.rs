//! Puts a campaign's programs behind the store and gives them back. Every change outside the store
//! is on record ahead of the act, so an interrupted one can be finished or undone.

use crate::durable::sha256;
use crate::files::{self, At, Res};
use crate::host::{keep, systemctl, unit_directory, Config, Join, Top};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{ErrorKind, Read};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

/// How long a launcher that has already begun may take to reach the campaign's own program.
const LAUNCHERS: Duration = Duration::from_secs(1);
/// The second line of each launcher begins with these words.
const MARK: &str = "# Laid by the kit store";

/// What a join changed outside the store.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Laid {
    pub join: Option<Join>,
    #[serde(default)]
    pub units: BTreeMap<String, Unit>,
    #[serde(default)]
    pub programs: BTreeMap<PathBuf, Program>,
    /// Each link with the target that it had ahead of the store.
    #[serde(default)]
    pub links: BTreeMap<PathBuf, Option<PathBuf>>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub joining: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unended: Option<Join>,
}

/// A unit's drop-in, and the command that the unit's own file held at that time.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Unit {
    file: PathBuf,
    text: String,
    command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    closed: Option<Closed>,
}

/// A launcher, and the campaign's own program that it starts otherwise.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Program {
    own: PathBuf,
    text: String,
    sum: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    closed: Option<Closed>,
}

/// It starts releases of the store alone. An earlier build passes over this and starts what the text says.
#[derive(Clone, Debug, Deserialize, Serialize)]
struct Closed {
    /// The text ahead of that, until the new one has taken its place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    before: Option<String>,
}

impl Laid {
    /// Whether some launcher starts releases of the store alone.
    pub fn is_closed(&self) -> bool {
        let units = self.units.values().map(|held| &held.closed);
        let mut all = units.chain(self.programs.values().map(|held| &held.closed));
        all.any(Option::is_some)
    }

    /// What this record holds beyond BEFORE.
    pub fn beyond(&self, before: &Laid) -> Laid {
        fn more<K: Ord + Clone, V: Clone>(
            all: &BTreeMap<K, V>,
            less: &BTreeMap<K, V>,
        ) -> BTreeMap<K, V> {
            all.iter()
                .filter(|(k, _)| !less.contains_key(k))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        }
        Laid {
            join: self.join.clone(),
            units: more(&self.units, &before.units),
            programs: more(&self.programs, &before.programs),
            links: more(&self.links, &before.links),
            ..Laid::default()
        }
    }

    pub fn unended(join: Option<&Join>) -> Laid {
        Laid {
            unended: join.cloned(),
            ..Laid::default()
        }
    }

    /// Each existing drop-in adopts its `after` record only when the file named by that record matches its text byte for byte.
    pub fn follow(&mut self, after: &Laid) -> Res<()> {
        for (unit, held) in &mut self.units {
            let Some(now) = after.units.get(unit) else {
                continue;
            };
            let text = look(&now.file, fs::read(&now.file))?;
            if text.is_some_and(|text| text == now.text.as_bytes()) {
                held.clone_from(now);
            }
        }
        Ok(())
    }
}

fn plain(value: &str, what: &str) -> Res<()> {
    let ok = !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-@".contains(c))
        && Path::new(value)
            .components()
            .all(|c| !matches!(c, Component::ParentDir));
    ok.then_some(())
        .ok_or_else(|| format!("{what} {value:?}: expected letters, digits and /._-@"))
}

/// The part of the command line that says who starts what.
fn call(top: &Top, join: &Join) -> String {
    format!(
        "{} run {} {} {}",
        top.program().display(),
        top.path().display(),
        join.campaign,
        join.kit
    )
}

fn sum(path: &Path) -> Res<String> {
    let file = fs::File::open(path).at(path.display())?;
    sha256(file).map(|(_, sum)| sum).at(path.display())
}

// A program of the system under another name reads the campaign's file as its input, so a launcher
// in that file's place would break the unit.
fn of_the_system(path: &Path) -> bool {
    let real = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    [path, &real].iter().any(|p| {
        ["/usr", "/bin", "/sbin", "/lib", "/lib64"]
            .iter()
            .any(|dir| p.starts_with(dir))
    })
}

/// The one command of a unit by its own files, without the store's drop-in.
fn command_of(unit: &str, but: &Path) -> Res<String> {
    let text = systemctl(&["cat", unit])?;
    // The manager can name the same file by a path with links.
    let real = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let but = real(but);
    let mut found: Vec<String> = Vec::new();
    let mut ours = false;
    for line in text.lines() {
        if let Some(file) = line.strip_prefix("# /") {
            ours = real(Path::new(&format!("/{file}"))) == but;
        }
        let Some(("ExecStart", value)) = line.split_once('=').map(|(k, v)| (k.trim(), v.trim()))
        else {
            continue;
        };
        if ours {
            continue;
        }
        if value.is_empty() {
            found.clear();
        } else {
            found.push(value.to_owned());
        }
    }
    match found.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err(format!("{unit}: it has no ExecStart")),
        more => Err(format!(
            "{unit}: it has {} commands, and the store takes a unit with one",
            more.len()
        )),
    }
}

fn drop_in(
    top: &Top,
    join: &Join,
    unit: &str,
    command: &str,
    (program, closed): (&str, bool),
) -> Res<String> {
    let (lenient, line) = match command.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", command),
    };
    let (own, words) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    plain(own, unit)?;
    if !own.starts_with('/') || words.ends_with('\\') {
        return Err(format!(
            "{unit}: its command does not start with a program's whole path on one line"
        ));
    }
    if of_the_system(Path::new(own)) {
        return Err(format!(
            "{unit}: it starts {own}, a program of the system. The store takes a unit that starts \
             a program of the campaign by its path"
        ));
    }
    // The program sees a closed pipe as the unit's setting has it.
    let ignores = systemctl(&["show", "-p", "IgnoreSIGPIPE", "--value", unit])?;
    let pipe = if ignores.trim() == "no" {
        ""
    } else {
        "--ignore-pipe "
    };
    let start = call(top, join).replacen(" run ", &format!(" run {pipe}"), 1);
    let line = match closed {
        true => format!("exec {start} {program} \"$$@\""),
        false => format!(
            "{} version >/dev/null 2>&1 && exec {start} --else {own} {program} \"$$@\"; \
             exec {own} \"$$@\"",
            top.program().display()
        ),
    };
    Ok(format!(
        "# Laid by the kit store at {}. Its command `leave` removes this file.\n[Service]\n\
         ExecStart=\nExecStart={lenient}/bin/sh -c '{line}' {own} {words}\n",
        top.path().display()
    ))
}

fn launcher(top: &Top, join: &Join, path: &Path, own: &Path, program: &str) -> String {
    let (path, own) = (path.display(), own.display());
    let start = call(top, join).replacen(" run ", " run $pipe ", 1);
    format!(
        "#!/bin/sh\n{MARK} at {}. Its command `leave` puts {own} back here.\n\
         pipe=\nwhile read -r name bits; do\n    [ \"$name\" = SigIgn: ] || continue\n    \
         case $bits in *[13579bdf]???) pipe=--ignore-pipe ;; esac\ndone </proc/$$/status\n\
         {} version >/dev/null 2>&1 && exec {start} --else {own} {program} \"$@\"\n\
         [ -x {own} ] && exec {own} \"$@\"\n\
         {{ read -r mark; read -r mark; }} 2>/dev/null <{path}\n\
         case $mark in \"{MARK}\"*) echo \"{own} is lost\" >&2; exit 127 ;; esac\n\
         exec {path} \"$@\"\n",
        top.path().display(),
        top.program().display()
    )
}

/// What takes the place of a launcher from the first active release of a component on.
fn alone(top: &Top, join: &Join, own: &Path, program: &str) -> String {
    let start = call(top, join).replacen(" run ", " run $pipe ", 1);
    let (name, store) = (
        format!("{} of {}", join.kit, join.campaign),
        top.path().display(),
    );
    format!(
        "#!/bin/sh\n{MARK} at {store}. It starts a release of the store alone, since {name} exchanges messages with other hosts.\n\
         # {} is what the campaign had ahead of the store.\n\
         pipe=\nwhile read -r name bits; do\n    [ \"$name\" = SigIgn: ] || continue\n    \
         case $bits in *[13579bdf]???) pipe=--ignore-pipe ;; esac\ndone </proc/$$/status\n\
         {} version >/dev/null 2>&1 && exec {start} {program} \"$@\"\n\
         echo \"the store at {store} does not start, so {name} starts nothing\" >&2\nexit 127\n",
        own.display(),
        top.program().display()
    )
}

/// Lets each launcher of LAID start releases of the store alone. From the first active release of a component on, the program that the campaign
/// had ahead of the store speaks other messages than its peers. A launcher that somebody changed stays as it is, and `obstacles` names it.
pub fn close(top: &Top, config: &Config, laid: &mut Laid) -> Res<()> {
    let Some(join) = laid.join.clone() else {
        return Ok(());
    };
    let done = |closed: &Option<Closed>| {
        closed
            .as_ref()
            .is_some_and(|closed| closed.before.is_none())
    };
    let units = laid.units.values().all(|held| done(&held.closed));
    if units && laid.programs.values().all(|held| done(&held.closed)) {
        return Ok(());
    }
    let record = top.laid(&join.campaign, &join.kit);
    for (path, held) in laid
        .programs
        .iter_mut()
        .filter(|(_, held)| held.closed.is_none())
    {
        let program = join
            .programs
            .get(path)
            .ok_or("the join names no program for it")?;
        let text = alone(top, &join, &held.own, program);
        let before = Some(std::mem::replace(&mut held.text, text));
        held.closed = Some(Closed { before });
    }
    for (unit, held) in laid
        .units
        .iter_mut()
        .filter(|(_, held)| held.closed.is_none())
    {
        let program = join
            .units
            .get(unit)
            .ok_or("the join names no program for it")?;
        let text = drop_in(top, &join, unit, &held.command, (program, true))?;
        let before = Some(std::mem::replace(&mut held.text, text));
        held.closed = Some(Closed { before });
    }
    // An interrupted call finds both texts here, and goes on.
    files::save(&record, laid)?;
    let stands = |path: &Path, closed: &Option<Closed>| {
        let before = closed.as_ref().and_then(|closed| closed.before.as_ref());
        before.is_some_and(|before| fs::read_to_string(path).is_ok_and(|text| text == *before))
    };
    for (path, held) in laid
        .programs
        .iter()
        .filter(|(path, held)| stands(path, &held.closed))
    {
        let mode = path.metadata().at(path.display())?.permissions().mode() & 0o777;
        files::write(path, held.text.as_bytes(), mode)?;
    }
    for held in laid
        .units
        .values()
        .filter(|held| stands(&held.file, &held.closed))
    {
        files::write(&held.file, held.text.as_bytes(), 0o644)?;
    }
    if !units && config.units {
        systemctl(&["daemon-reload"])?;
    }
    let units = laid.units.values_mut().map(|held| &mut held.closed);
    let all = units.chain(laid.programs.values_mut().map(|held| &mut held.closed));
    all.flatten().for_each(|closed| closed.before = None);
    files::save(&record, laid)
}

/// Puts each of a join's programs behind the store, and finishes a join that was interrupted.
pub fn attach(top: &Top, config: &Config, join: &Join, laid: &mut Laid) -> Res<()> {
    let record = top.laid(&join.campaign, &join.kit);
    let mut reload = Vec::new();
    for (unit, program) in &join.units {
        if !config.units {
            return Err("this store changes no unit".into());
        }
        plain(unit, "unit")?;
        plain(program, "program")?;
        if !unit.ends_with(".service") {
            return Err(format!(
                "{unit}: expected the unit's whole name, with .service"
            ));
        }
        let dir = unit_directory()?.join(format!("{unit}.d"));
        let file = dir.join(format!("50-{}.conf", top.unit()));
        let command = command_of(unit, &file)?;
        let closed = laid.units.get(unit).and_then(|held| held.closed.clone());
        let text = drop_in(top, join, unit, &command, (program, closed.is_some()))?;
        let made = Unit {
            file: file.clone(),
            text: text.clone(),
            command,
            closed: closed.map(|_| Closed { before: None }),
        };
        laid.units.insert(unit.clone(), made);
        files::save(&record, laid)?;
        if fs::read_to_string(&file).ok().as_ref() != Some(&text) {
            files::directory(&dir)?;
            files::write(&file, text.as_bytes(), 0o644)?;
        }
        reload.push(unit);
    }
    if !reload.is_empty() {
        systemctl(&["daemon-reload"])?;
    }
    for unit in reload {
        // Another drop-in of the campaign can stand behind this one and win.
        let now = systemctl(&["show", "-p", "ExecStart", "--value", unit])?;
        if !now.contains(&format!(" {} {} ", join.campaign, join.kit)) {
            return Err(format!(
                "{unit}: another file of the unit sets its command behind the store's"
            ));
        }
    }
    for (path, program) in &join.programs {
        attach_program(top, join, path, program, laid, &record)?;
    }
    Ok(())
}

/// The caller saves the join and its prior link targets in one write because a pass redirects every link of a recorded join to a release.
pub fn note_links(top: &Top, join: &Join, laid: &mut Laid) -> Res<()> {
    let store = top.store(&join.campaign, &join.kit);
    let subscription = top.subscription(&join.campaign, &join.kit);
    let lost = laid.join.is_none() && files::stands(&subscription);
    for link in &join.links {
        if laid.links.contains_key(link) {
            continue;
        }
        let earlier = match link.symlink_metadata() {
            Ok(seen) if !seen.is_symlink() => {
                return Err(format!("{}: expected a link or nothing", link.display()))
            }
            Ok(_) => {
                let to = fs::read_link(link).at(link.display())?;
                if lost && to.starts_with(&store) {
                    return Err(format!(
                        "{}: it leads into this store, and the record of what it led to ahead of that is lost. Put it \
                         back by hand",
                        link.display()
                    ));
                }
                Some(to)
            }
            Err(why) if why.kind() == ErrorKind::NotFound => None,
            Err(why) => return Err(format!("{}: {why}", link.display())),
        };
        laid.links.insert(link.clone(), earlier);
    }
    Ok(())
}

pub fn can_attach(join: &Join, laid: &Laid) -> Res<()> {
    let mut new = join
        .programs
        .keys()
        .filter(|path| !laid.programs.contains_key(*path));
    new.try_for_each(|path| can_take(path))
}

fn can_take(path: &Path) -> Res<()> {
    let (seen, own) = (fs::symlink_metadata(path).at(path.display())?, own(path));
    if !seen.is_file() || seen.permissions().mode() & 0o111 == 0 {
        return Err(format!("{}: expected a program", path.display()));
    }
    if of_the_system(path) {
        return Err(format!("{}: a program of the system", path.display()));
    }
    match own.symlink_metadata() {
        Err(why) if why.kind() == ErrorKind::NotFound && is_launcher(path)? => Err(format!(
            "{}: a launcher of a store stands here, and {} is lost. Put the campaign's program back by hand",
            path.display(),
            own.display()
        )),
        Err(why) if why.kind() == ErrorKind::NotFound => Ok(()),
        Err(why) => Err(format!("{}: {why}", own.display())),
        Ok(_) => Err(format!(
            "{}: a file of this name stands already",
            own.display()
        )),
    }
}

/// The other name of the campaign's own program at PATH.
pub fn own(path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.own", path.display()))
}

fn attach_program(
    top: &Top,
    join: &Join,
    path: &Path,
    program: &str,
    laid: &mut Laid,
    record: &Path,
) -> Res<()> {
    plain(&path.to_string_lossy(), "path")?;
    plain(program, "program")?;
    let own = own(path);
    if let Some(held) = laid.programs.get(path) {
        if gone(path, held) {
            let mode = held
                .own
                .metadata()
                .map_or(0o755, |own| own.permissions().mode());
            return files::write(path, held.text.as_bytes(), mode & 0o777);
        }
        // Where the program ahead of the store still stands, an earlier join did not finish. Else the
        // launcher stands, or the campaign has put another program there since.
        if !sum(path).is_ok_and(|now| now == held.sum) {
            return Ok(());
        }
        if own.exists() && !same(&own, path) {
            if sum(&own)? != held.sum {
                return Err(format!(
                    "{}: a file of this name stands already",
                    own.display()
                ));
            }
            files::remove(&own)?;
        }
    } else {
        can_take(path)?;
        let made = Program {
            text: launcher(top, join, path, &own, program),
            sum: sum(path)?,
            own: own.clone(),
            closed: None,
        };
        laid.programs.insert(path.to_owned(), made);
        files::save(record, laid)?;
    }
    let mode = path.metadata().at(path.display())?.permissions().mode() & 0o777;
    if !same(&own, path) {
        fs::hard_link(path, &own).at(own.display())?;
    }
    files::write(path, laid.programs[path].text.as_bytes(), mode)
}

fn gone(path: &Path, held: &Program) -> bool {
    held.closed.is_some() && !files::stands(path)
}

fn shut(top: &Top, held: &Unit) -> String {
    format!(
        "# The kit store at {} left this file. The unit's own command speaks other messages than its peers, so it does not start.\n\
         # Whoever takes this file away starts it again.\n[Service]\nExecStart=\n\
         ExecStart=/bin/sh -c 'echo \"{} keeps this unit from its own command\" >&2; exit 127'\n",
        top.path().display(),
        held.file.display()
    )
}

fn same(a: &Path, b: &Path) -> bool {
    match (a.metadata(), b.metadata()) {
        (Ok(a), Ok(b)) => (a.dev(), a.ino()) == (b.dev(), b.ino()),
        _ => false,
    }
}

/// Gives each program of LAID back to the campaign.
pub fn detach(top: &Top, config: &Config, laid: &Laid) -> Res<Vec<String>> {
    give_back(top, config, laid, None)
}

fn look<T>(path: &Path, seen: std::io::Result<T>) -> Res<Option<T>> {
    use ErrorKind::{InvalidInput, IsADirectory, NotADirectory, NotFound};
    match seen {
        Err(why) if [NotFound, NotADirectory, IsADirectory, InvalidInput].contains(&why.kind()) => {
            Ok(None)
        }
        seen => seen.at(path.display()).map(Some),
    }
}

/// An interrupted `close` can leave the program on disk matching `closed.before`.
fn ours(seen: &[u8], text: &str, closed: Option<&Closed>) -> bool {
    let before = closed.and_then(|closed| closed.before.as_ref());
    seen == text.as_bytes() || before.is_some_and(|before| seen == before.as_bytes())
}

fn launches(path: &Path, held: &Program) -> Res<bool> {
    let seen = look(path, fs::read(path))?;
    Ok(seen.is_some_and(|seen| ours(&seen, &held.text, held.closed.as_ref())))
}

pub fn can_give_back(laid: &Laid) -> Res<()> {
    for link in laid.links.keys() {
        look(link, fs::read_link(link))?;
    }
    for held in laid.units.values() {
        look(&held.file, fs::read(&held.file))?;
    }
    for (path, held) in &laid.programs {
        if launches(path, held)? && !held.own.exists() && held.closed.is_none() {
            return Err(format!(
                "{} is lost, so {} would start nothing without the store. Lay the campaign's \
                 program there, by name {}, and leave again",
                held.own.display(),
                path.display(),
                held.own.display()
            ));
        }
    }
    Ok(())
}

/// `set_aside` reports that the changed launcher at `path` stays. When `kept` is `Some(dir)` and `held.own` exists, it copies
/// `held.own` under `dir/programs`, preserving `path` relative to `/`.
fn set_aside(
    top: &Top,
    kept: Option<&Path>,
    (path, held): (&Path, &Program),
    said: &mut Vec<String>,
) -> Res<Option<PathBuf>> {
    said.push(format!("{} was changed by hand and stays", path.display()));
    let to = archive(top, kept, (path, held))?;
    said.extend(
        to.as_ref()
            .map(|to| format!("the program it had ahead of the store is {}", to.display())),
    );
    Ok(to)
}

fn archive(
    top: &Top,
    kept: Option<&Path>,
    (path, held): (&Path, &Program),
) -> Res<Option<PathBuf>> {
    let Some(dir) = kept.filter(|_| held.own.exists()) else {
        return Ok(None);
    };
    let to = dir
        .join("programs")
        .join(path.strip_prefix("/").unwrap_or(path));
    keep(top, dir)?;
    files::directory(files::directory_of(&to))?;
    fs::copy(&held.own, &to).at(to.display())?;
    Ok(Some(to))
}

/// Gives each program back. It changes nothing where one of the campaign's own programs is lost.
/// A file that someone has replaced since stays as it is and is named in the answer, and KEPT
/// takes the campaign's earlier program.
pub fn give_back(top: &Top, config: &Config, laid: &Laid, kept: Option<&Path>) -> Res<Vec<String>> {
    can_give_back(laid)?;
    let own = |place: &Path, held: &Program| -> Res<bool> {
        let seen = look(place, fs::File::open(place).and_then(sha256))?;
        Ok(seen.is_some_and(|(_, now)| now == held.sum))
    };
    let (mut said, mut behind) = (Vec::new(), Vec::new());
    let mut changed = BTreeMap::new();
    for (path, held) in &laid.programs {
        let known = gone(path, held) || launches(path, held)? || same(&held.own, path);
        if !(known || own(path, held)?) {
            changed.insert(path, set_aside(top, kept, (path, held), &mut said)?);
        }
    }
    for held in laid.units.values() {
        let seen = look(&held.file, fs::read(&held.file))?;
        let shut = held.closed.as_ref().map(|_| shut(top, held));
        let ours = seen.is_some_and(|seen| {
            let last = shut.as_ref().is_some_and(|text| seen == text.as_bytes());
            last || ours(&seen, &held.text, held.closed.as_ref())
        });
        if !ours && files::stands(&held.file) {
            said.push(format!(
                "{} was changed by hand and stays",
                held.file.display()
            ));
            continue;
        }
        if let Some(text) = shut {
            files::write(&held.file, text.as_bytes(), 0o644)?;
            let file = held.file.display();
            said.push(format!("{file} stays and starts nothing, since the unit's own command speaks other messages than its peers"));
            continue;
        }
        files::remove(&held.file)?;
        if let Some(dir) = held.file.parent() {
            let _ = fs::remove_dir(dir);
        }
    }
    if config.units && !laid.units.is_empty() {
        systemctl(&["daemon-reload"])?;
    }
    for (path, held) in &laid.programs {
        if gone(path, held) || held.closed.is_some() && launches(path, held)? {
            // The campaign's program stays with its records, or beside the place where it was.
            let to = archive(top, kept, (path, held))?;
            files::remove(path)?;
            behind.extend(to.as_ref().map(|_| &held.own));
            let own = to.or_else(|| held.own.exists().then(|| held.own.clone()));
            let own = own.map_or(String::new(), |own| {
                format!(". That one is {}", own.display())
            });
            said.push(format!(
                "{} is gone, since the campaign's own program speaks other messages than its peers{own}",
                path.display()
            ));
        } else if launches(path, held)? {
            // The program is back ahead of the removal of its other name, which a launcher that
            // has begun still starts.
            // The link is refused where a file of this name stands.
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let new = path.with_file_name(format!(".{name}.kit-store-{}", std::process::id()));
            fs::hard_link(&held.own, &new).at(new.display())?;
            fs::rename(&new, path).at(path.display())?;
            behind.push(&held.own);
        } else if same(&held.own, path) || own(path, held)? && own(&held.own, held)? {
            behind.push(&held.own);
        } else if own(path, held)? {
            let stays = files::stands(&held.own).then(|| {
                format!(
                    "{} reads otherwise than the program that the store took and stays",
                    held.own.display()
                )
            });
            said.extend(stays);
        } else if !changed.contains_key(path) {
            changed.insert(path, set_aside(top, kept, (path, held), &mut said)?);
        }
    }
    let aside = changed
        .into_iter()
        .filter_map(|(path, to)| Some((path, to?)));
    let aside: Vec<_> = aside.collect();
    if !(behind.is_empty() && aside.is_empty()) {
        std::thread::sleep(LAUNCHERS);
    }
    for (path, to) in aside {
        // The campaign can modify `own` after the first copy.
        let own = &laid.programs[path].own;
        files::remove(&to)?;
        fs::copy(own, &to).at(to.display())?;
        files::remove(own)?;
    }
    for own in behind {
        files::remove(own)?;
    }
    for (link, earlier) in &laid.links {
        let Some(now) = look(link, fs::read_link(link))? else {
            continue;
        };
        if earlier.as_ref() == Some(&now) {
            continue;
        }
        if !now.starts_with(top.path()) {
            said.push(format!("{} was changed by hand and stays", link.display()));
            continue;
        }
        match earlier {
            Some(to) => files::link(to, link)?,
            None => files::remove(link)?,
        }
    }
    let places = laid.programs.keys().chain(laid.links.keys());
    let dirs: BTreeSet<_> = places.map(|path| files::directory_of(path)).collect();
    for dir in dirs {
        look(dir, fs::File::open(dir).and_then(|dir| dir.sync_all()))?;
    }
    Ok(said)
}

/// The place of a campaign's program whose other name OWN is gone, since the campaign has left. A
/// launcher that stands there would only lead back here.
pub fn given_back(own: &Path) -> Option<PathBuf> {
    let path = PathBuf::from(own.to_str()?.strip_suffix(".own")?);
    let launcher = is_launcher(&path).ok()?;
    (!own.exists() && path.exists() && !launcher).then_some(path)
}

fn is_launcher(path: &Path) -> Res<bool> {
    let start = format!("#!/bin/sh\n{MARK}");
    let mut text = Vec::new();
    let seen = fs::File::open(path);
    let seen = seen.and_then(|file| file.take(start.len() as u64).read_to_end(&mut text));
    Ok(look(path, seen)?.is_some() && text == start.as_bytes())
}

/// What stands in the way of the store's starts now, in sentences for a status.
pub fn obstacles(laid: &Laid) -> Vec<String> {
    let mut said = Vec::new();
    for (unit, held) in &laid.units {
        match fs::read_to_string(&held.file) {
            Ok(text) if text == held.text => {
                let now = command_of(unit, &held.file);
                if now.is_ok_and(|now| now != held.command) {
                    said.push(format!(
                        "{unit} has another command since the join; join again to take it"
                    ));
                }
            }
            _ => said.push(format!(
                "{} was changed by hand, so the store no longer starts {unit}",
                held.file.display()
            )),
        }
    }
    for (path, held) in &laid.programs {
        if fs::read(path).map_or(true, |seen| seen != held.text.as_bytes()) {
            said.push(format!(
                "{} was changed by hand, so the store no longer starts it",
                path.display()
            ));
        } else if !held.own.exists() && held.closed.is_none() {
            said.push(format!(
                "{} is lost, so nothing starts where the store cannot",
                held.own.display()
            ));
        }
    }
    said
}
