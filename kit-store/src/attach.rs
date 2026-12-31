//! Puts a campaign's programs behind the store and gives them back. Every change outside the store
//! is on record ahead of the act, so an interrupted one can be finished or undone.

use crate::durable::sha256;
use crate::files::{self, At, Res};
use crate::host::{systemctl, unit_directory, Config, Join, Top};
use rustix::io::Errno;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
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
    /// Empty: the campaign had none there, which a launcher of a component does without.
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

impl Program {
    /// Whether the launcher needs no program of the campaign.
    fn is_alone(&self) -> bool {
        self.closed.is_some() || self.sum.is_empty()
    }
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
        }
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
    let programs = laid.programs.iter();
    let programs = programs.map(|(path, held)| (path, &held.closed, &held.text));
    let drop_ins = laid.units.values();
    let drop_ins = drop_ins.map(|held| (&held.file, &held.closed, &held.text));
    for (path, closed, text) in programs.chain(drop_ins) {
        if let Some(before) = closed.as_ref().and_then(|closed| closed.before.as_ref()) {
            renew(path, before, text)?;
        }
    }
    if !units && config.units {
        systemctl(&["daemon-reload"])?;
    }
    let units = laid.units.values_mut().map(|held| &mut held.closed);
    let all = units.chain(laid.programs.values_mut().map(|held| &mut held.closed));
    all.flatten().for_each(|closed| closed.before = None);
    files::save(&record, laid)
}

/// `renew` replaces a regular file at `path` with `text` only if its contents match `before` and its version still matches the metadata observed before the
/// read.
fn renew(path: &Path, before: &str, text: &str) -> Res<()> {
    let seen = match path.symlink_metadata() {
        Err(why) if why.kind() == ErrorKind::NotFound => return Ok(()),
        seen => seen.at(path.display())?,
    };
    if !seen.is_file() || fs::read(path).at(path.display())? != before.as_bytes() {
        return Ok(());
    }
    let mode = seen.permissions().mode() & 0o777;
    files::swap_as(path, &files::version(&seen), text.as_bytes(), mode).map(|_| ())
}

/// Puts each of a join's programs behind the store, and finishes a join that was interrupted. ALONE says that the launchers of this kit start releases
/// of the store alone, and then `close` follows. A campaign needs no program of its own there.
pub fn attach(top: &Top, config: &Config, join: &Join, laid: &mut Laid, alone: bool) -> Res<()> {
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
        attach_program(top, join, (path, program), laid, (&record, alone))?;
    }
    for link in &join.links {
        if laid.links.contains_key(link) {
            continue;
        }
        let earlier = match link.symlink_metadata() {
            Ok(seen) if !seen.is_symlink() => {
                return Err(format!("{}: expected a link or nothing", link.display()))
            }
            Ok(_) => Some(fs::read_link(link).at(link.display())?),
            Err(why) if why.kind() == ErrorKind::NotFound => None,
            Err(why) => return Err(format!("{}: {why}", link.display())),
        };
        laid.links.insert(link.clone(), earlier);
        files::save(&record, laid)?;
    }
    Ok(())
}

/// The other name of the campaign's own program at PATH.
pub fn own(path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.own", path.display()))
}

fn attach_program(
    top: &Top,
    join: &Join,
    (path, program): (&Path, &str),
    laid: &mut Laid,
    (record, alone): (&Path, bool),
) -> Res<()> {
    plain(&path.to_string_lossy(), "path")?;
    plain(program, "program")?;
    let own = own(path);
    let none = !files::stands(path);
    let bare = |held: &Program| none && held.sum.is_empty();
    if let Some(held) = laid.programs.get(path).filter(|held| !bare(held)) {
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
    } else if none && alone && !files::stands(&own) {
        let made = Program {
            text: launcher(top, join, path, &own, program),
            sum: String::new(),
            own,
            closed: None,
        };
        laid.programs.insert(path.to_owned(), made);
        files::save(record, laid)?;
        return files::write(path, laid.programs[path].text.as_bytes(), 0o755);
    } else if let Some(mark) = left_over(top, join, path) {
        // The record of an earlier store at this place is lost, and its launcher and the campaign's own program are not.
        let bare = !files::stands(&own);
        if bare && !alone {
            return Err(format!(
                "{}: it is a launcher of an earlier store here, and the campaign's own program is not beside it. Put that there first",
                path.display()
            ));
        }
        let made = Program {
            text: launcher(top, join, path, &own, program),
            sum: match bare {
                true => String::new(),
                false => sum(&own)?,
            },
            own,
            closed: None,
        };
        laid.programs.insert(path.to_owned(), made);
        files::save(record, laid)?;
        return files::write(path, laid.programs[path].text.as_bytes(), mark);
    } else {
        let seen = fs::symlink_metadata(path).at(path.display())?;
        if !seen.is_file() || seen.permissions().mode() & 0o111 == 0 {
            return Err(format!("{}: expected a program", path.display()));
        }
        if of_the_system(path) {
            return Err(format!("{}: a program of the system", path.display()));
        }
        if own.symlink_metadata().is_ok() {
            return Err(format!(
                "{}: a file of this name stands already",
                own.display()
            ));
        }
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

/// The mode of the file at PATH where it is a launcher that a store at this place made for the campaign and the kit of JOIN.
fn left_over(top: &Top, join: &Join, path: &Path) -> Option<u32> {
    let seen = fs::symlink_metadata(path)
        .ok()
        .filter(|seen| seen.is_file())?;
    let text = fs::read_to_string(path).ok()?;
    let mark = format!("#!/bin/sh\n{MARK} at {}. ", top.path().display());
    let start = call(top, join).replacen(" run ", " run $pipe ", 1);
    (text.starts_with(&mark) && text.contains(&format!("exec {start} ")))
        .then(|| seen.permissions().mode() & 0o777)
}

fn same(a: &Path, b: &Path) -> bool {
    match (a.metadata(), b.metadata()) {
        (Ok(a), Ok(b)) => (a.dev(), a.ino()) == (b.dev(), b.ino()),
        _ => false,
    }
}

/// What SEEN finds at PATH. A look that fails is made once more. None: PATH has nothing of the kind that SEEN looks for. Any other error is no answer.
pub fn look<T>(path: &Path, seen: impl Fn() -> std::io::Result<T>) -> Res<Option<T>> {
    use Errno as E;
    let none = |why: &std::io::Error| {
        let number = Errno::from_io_error(why);
        // This kind is EINVAL, and also a name with a NUL, which has no number of the system.
        why.kind() == ErrorKind::InvalidInput
            || matches!(
                number,
                Some(E::NOENT | E::NOTDIR | E::LOOP | E::NAMETOOLONG)
            )
    };
    match seen().or_else(|_| seen()) {
        Err(why) if none(&why) => Ok(None),
        seen => seen.at(path.display()).map(Some),
    }
}

/// Whether PATH leads to a regular file with the bytes of TEXT. One of another length is not read.
fn reads(path: &Path, text: &str) -> Res<bool> {
    let seen = look(path, || path.metadata())?;
    if !seen.is_some_and(|seen| seen.is_file() && seen.len() == text.len() as u64) {
        return Ok(false);
    }
    let now = look(path, || fs::read(path))?;
    Ok(now.is_some_and(|now| now == text.as_bytes()))
}

/// Whether something other than TEXT stands at FILE.
fn differs(file: &Path, text: &str) -> Res<bool> {
    let stands = look(file, || file.symlink_metadata())?.is_some();
    Ok(stands && !reads(file, text)?)
}

/// Gives each program of LAID back to the campaign.
pub fn detach(top: &Top, config: &Config, laid: &Laid) -> Res<Vec<String>> {
    give_back(top, config, laid, None)
}

/// Gives each program back. It changes nothing where one of the campaign's own programs is lost.
/// A file that someone has replaced since stays as it is and is named in the answer, and KEPT
/// takes the campaign's earlier program.
pub fn give_back(top: &Top, config: &Config, laid: &Laid, kept: Option<&Path>) -> Res<Vec<String>> {
    // Each place is looked at here, so one that does not read ends the call ahead of its first change. What becomes of a place is decided by the
    // look right ahead of its own change.
    for link in laid.links.keys() {
        look(link, || fs::read_link(link))?;
    }
    for held in laid.units.values() {
        differs(&held.file, &held.text)?;
    }
    for (path, held) in &laid.programs {
        let own = &held.own;
        let lost = || look(own, || own.metadata()).map(|seen| seen.is_none());
        if reads(path, &held.text)? && lost()? && !held.is_alone() {
            return Err(format!(
                "{} is lost, so {} would start nothing without the store. Lay the campaign's \
                 program there, by name {}, and leave again",
                held.own.display(),
                path.display(),
                held.own.display()
            ));
        }
    }
    let mut said = Vec::new();
    for held in laid.units.values() {
        if differs(&held.file, &held.text)? {
            said.push(format!(
                "{} was changed by hand and stays",
                held.file.display()
            ));
            continue;
        }
        if held.closed.is_some() {
            let file = held.file.display();
            let text = format!(
                "# The kit store at {} left this file. The unit's own command speaks other messages than its peers, so it does not start.\n\
                 # Whoever takes this file away starts it again.\n[Service]\nExecStart=\n\
                 ExecStart=/bin/sh -c 'echo \"{file} keeps this unit from its own command\" >&2; exit 127'\n",
                top.path().display()
            );
            files::write(&held.file, text.as_bytes(), 0o644)?;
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
    let mut behind = Vec::new();
    for (path, held) in &laid.programs {
        let stands = look(&held.own, || held.own.metadata())?.is_some();
        let launcher = reads(path, &held.text)?;
        let name = Path::new("programs").join(path.strip_prefix("/").unwrap_or(path));
        let aside = |dir: &Path| crate::host::archive(top, dir, &held.own, &name);
        if launcher && held.is_alone() {
            // The campaign's program stays with its records, or beside the place where it was.
            let to = kept.filter(|_| stands).map(aside).transpose()?;
            behind.extend(to.is_some().then_some(&held.own));
            files::remove(path)?;
            said.push(match held.sum.is_empty() {
                true => format!(
                    "{} is gone, and the campaign had no program there ahead of the store",
                    path.display()
                ),
                false => format!(
                    "{} is gone, since the campaign's own program speaks other messages than its peers. That one is {}",
                    path.display(),
                    to.as_deref().unwrap_or(&held.own).display()
                ),
            });
        } else if launcher {
            // The program is back ahead of the removal of its other name, which a launcher that
            // has begun still starts.
            // The link is refused where a file of this name stands.
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let new = path.with_file_name(format!(".{name}.kit-store-{}", std::process::id()));
            fs::hard_link(&held.own, &new).at(new.display())?;
            fs::rename(&new, path).at(path.display())?;
            behind.push(&held.own);
        } else if look(path, || path.symlink_metadata())?.is_some_and(|seen| seen.is_symlink()) {
            // `give_back` keeps `held.own` because the campaign's symlink can resolve to it.
            said.push(format!("{} was changed by hand and stays", path.display()));
            said.extend(stands.then(|| {
                format!(
                    "the program it had ahead of the store is {}",
                    held.own.display()
                )
            }));
        } else if same(&held.own, path)
            || sum(path).is_ok_and(|now| now == held.sum)
                && !sum(&held.own).is_ok_and(|own| own != held.sum)
        {
            behind.push(&held.own);
        } else {
            said.push(format!("{} was changed by hand and stays", path.display()));
            if let Some(to) = kept.filter(|_| stands).map(aside).transpose()? {
                said.push(format!(
                    "the program it had ahead of the store is {}",
                    to.display()
                ));
                behind.push(&held.own);
            }
        }
    }
    if !behind.is_empty() {
        std::thread::sleep(LAUNCHERS);
    }
    for own in behind {
        files::remove(own)?;
    }
    for (link, earlier) in &laid.links {
        let Some(now) = look(link, || fs::read_link(link))? else {
            continue;
        };
        if !now.starts_with(top.path()) {
            if earlier.as_ref() != Some(&now) {
                said.push(format!("{} was changed by hand and stays", link.display()));
            }
            continue;
        }
        match earlier {
            Some(to) => files::link(to, link)?,
            None => files::remove(link)?,
        }
    }
    Ok(said)
}

/// The place of a campaign's program whose other name OWN is gone, since the campaign has left. A
/// launcher that stands there would only lead back here.
pub fn given_back(own: &Path) -> Option<PathBuf> {
    let path = PathBuf::from(own.to_str()?.strip_suffix(".own")?);
    let launcher = fs::read(&path)
        .ok()?
        .starts_with(format!("#!/bin/sh\n{MARK}").as_bytes());
    (!own.exists() && !launcher).then_some(path)
}

/// The words on a way in that a hand changed. What starts there is no release of the store.
pub const NOT_OURS: &str = "so the store no longer starts";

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
                "{} was changed by hand, {NOT_OURS} {unit}",
                held.file.display()
            )),
        }
    }
    for (path, held) in &laid.programs {
        if fs::read(path).map_or(true, |seen| seen != held.text.as_bytes()) {
            said.push(format!(
                "{} was changed by hand, {NOT_OURS} it",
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
