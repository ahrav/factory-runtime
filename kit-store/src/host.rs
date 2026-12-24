//! One host's store: its directory, its units, and what each campaign gives it.

use crate::channel::Channel;
use crate::files::{self, At, Res};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The store's own program is a kit of the host, under this name of a campaign.
pub const HOST: &str = "this-host";
pub const SELF: &str = "kit-store";

/// What the store runs with. Setup writes it.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub host: String,
    pub channel: Channel,
    /// How long an unneeded release stays, and how many of the newest stay beyond that.
    pub keep_hours: u64,
    pub keep: usize,
    /// False in a made store that changes nothing of the login.
    pub units: bool,
}

/// One campaign's use of one kit, as its file states it. A relative path starts at that file.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Join {
    pub campaign: String,
    pub kit: String,
    pub contract: String,
    /// Each check the campaign asks of a release, with the campaign's own test for it. A release
    /// brings tests of its own as `.kit/checks/NAME`. A check passes where each test that stands
    /// passes, and one must stand.
    pub checks: BTreeMap<String, Option<PathBuf>>,
    /// A unit of the login, and the program of the release that it starts in place of its own.
    #[serde(default)]
    pub units: BTreeMap<String, String>,
    /// A program's path, and the program of the release that starts in its place.
    #[serde(default)]
    pub programs: BTreeMap<PathBuf, String>,
    /// A path that leads to the whole tree of the last release that passed.
    #[serde(default)]
    pub links: Vec<PathBuf>,
    /// A directory of the campaign that holds the release's files as its own, between its state.
    #[serde(default)]
    pub tree: Option<PathBuf>,
    /// The campaign's test behind each lay in `tree`. Where it fails, the lay goes back.
    #[serde(default)]
    pub after: Option<PathBuf>,
}

/// What a join changed outside the store, so leaving can undo it.
#[derive(Debug, Default, Deserialize, Serialize)]
pub struct Laid {
    pub join: Option<Join>,
    /// Each file laid, with its text.
    pub files: BTreeMap<PathBuf, String>,
    /// Each launcher's path, with the campaign's own program that it starts otherwise.
    pub own: BTreeMap<PathBuf, PathBuf>,
}

/// The directory of a store. Its last name is also the name of its units.
#[derive(Clone, Debug)]
pub struct Top(PathBuf);

impl Top {
    /// The place that campaign sandboxes of the current kits show read-only.
    pub fn default_path() -> Res<PathBuf> {
        let home = std::env::var_os("HOME").ok_or("HOME is unset")?;
        let home = fs::canonicalize(home).at("HOME")?;
        Ok(home.join(".local/share/systemd/kit-store"))
    }

    pub fn new(path: &Path) -> Res<Top> {
        let text = path.to_string_lossy();
        let plain = |c: char| c.is_ascii_alphanumeric() || "/._-".contains(c);
        if !path.is_absolute() || path.file_name().is_none() || !text.chars().all(plain) {
            return Err(format!(
                "{text}: expected an absolute path of letters, digits, dots, dashes and underscores"
            ));
        }
        Ok(Top(path.to_owned()))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
    pub fn at(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
    /// The records and trees of one join. Each join has a store of its own, so a damaged record or
    /// a revision of one campaign reaches no other.
    pub fn store(&self, campaign: &str, kit: &str) -> PathBuf {
        self.at("store").join(format!("{campaign}.{kit}"))
    }
    pub fn program(&self) -> PathBuf {
        self.at("program")
    }
    pub fn previous(&self) -> PathBuf {
        self.at("previous")
    }
    pub fn scratch(&self) -> PathBuf {
        self.at("tmp")
    }
    pub fn checks(&self, campaign: &str, kit: &str) -> PathBuf {
        self.at("checks").join(campaign).join(kit)
    }
    pub fn verifier(&self, campaign: &str, kit: &str) -> PathBuf {
        self.checks(campaign, kit).join("verify")
    }
    pub fn subscription(&self, campaign: &str, kit: &str) -> PathBuf {
        self.store(campaign, kit)
            .join("subscriptions")
            .join(campaign)
            .join(kit)
    }
    pub fn laid(&self, campaign: &str, kit: &str) -> PathBuf {
        self.at("joins").join(format!("{campaign}.{kit}.json"))
    }
    pub fn config(&self) -> Res<Config> {
        files::read(&self.at("config.json"))
    }
    pub fn unit(&self) -> String {
        self.0.file_name().unwrap().to_string_lossy().into_owned()
    }

    /// Every join of the store.
    pub fn joins(&self) -> Res<Vec<Laid>> {
        let dir = self.at("joins");
        let mut paths: Vec<_> = fs::read_dir(&dir)
            .at(dir.display())?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .collect();
        paths.sort();
        paths.iter().map(|p| files::read(p)).collect()
    }

    /// One pass, one setup or one removal works on the store at a time.
    pub fn turn(&self) -> Res<File> {
        let path = self.at("pass.lock");
        let file = File::options()
            .append(true)
            .create(true)
            .open(&path)
            .at(path.display())?;
        file.lock().at(path.display())?;
        Ok(file)
    }
}

fn systemctl(words: &[&str]) -> Res<String> {
    let out = Command::new("systemctl")
        .arg("--user")
        .args(words)
        .stdin(Stdio::null())
        .output()
        .at("systemctl")?;
    if !out.status.success() {
        let said = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "systemctl --user {}: {}",
            words.join(" "),
            said.trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn unit_directory() -> Res<PathBuf> {
    let home = std::env::var_os("HOME").ok_or("HOME is unset")?;
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map_or_else(|| Path::new(&home).join(".config"), PathBuf::from);
    Ok(config.join("systemd/user"))
}

fn plain(value: &str, what: &str) -> Res<()> {
    let ok = !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-@".contains(c))
        && Path::new(value)
            .components()
            .all(|c| !matches!(c, std::path::Component::ParentDir));
    ok.then_some(())
        .ok_or_else(|| format!("{what} {value:?}: expected letters, digits and /._-@"))
}

// The shell starts the store's program where that program runs at all. The campaign's own
// program starts in every other case, so a damaged or missing store stops no job.
fn launcher(top: &Top, join: &Join, own: &Path, program: &str, dollar: &str) -> String {
    let (p, top) = (top.program(), top.path());
    let (p, top, own) = (p.display(), top.display(), own.display());
    let Join { campaign, kit, .. } = join;
    format!(
        "{p} version >/dev/null 2>&1 && exec {p} run {top} {campaign} {kit} --else {own} \
         {program} \"{dollar}@\"; exec {own} \"{dollar}@\""
    )
}

// The words behind the program stay as the unit has them, so systemd expands them as before.
fn command_of(unit: &str) -> Res<(String, PathBuf, String)> {
    let text = systemctl(&["cat", unit])?;
    let mut found = None;
    for line in text.lines() {
        if let Some(value) = line.trim_start().strip_prefix("ExecStart=") {
            found = (!value.trim().is_empty()).then(|| value.trim().to_owned());
        }
    }
    let line = found.ok_or_else(|| format!("{unit}: it has no ExecStart"))?;
    let (lenient, line) = match line.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", line.as_str()),
    };
    let (own, words) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let shell = matches!(
        Path::new(own).file_name().and_then(|n| n.to_str()),
        Some("sh" | "bash" | "env" | "dash")
    );
    plain(own, unit)?;
    if !own.starts_with('/') || shell || words.ends_with('\\') {
        return Err(format!(
            "{unit}: its command does not start with the program's own path on one line; name \
             that program under `programs`"
        ));
    }
    Ok((lenient.to_owned(), PathBuf::from(own), words.to_owned()))
}

/// Puts each of a join's programs behind the store. Everything it lays goes into `laid` ahead of
/// the act, so an interrupted join can be undone.
fn attach(top: &Top, config: &Config, join: &Join, laid: &mut Laid) -> Res<()> {
    let record = top.laid(&join.campaign, &join.kit);
    for (unit, program) in &join.units {
        if !config.units {
            return Err("this store changes no unit".into());
        }
        plain(unit, "unit")?;
        plain(program, "program")?;
        let dir = unit_directory()?.join(format!("{unit}.d"));
        let file = dir.join(format!("50-{}.conf", top.unit()));
        if laid.files.contains_key(&file) {
            continue;
        }
        let (lenient, own, words) = command_of(unit)?;
        let line = launcher(top, join, &own, program, "$$");
        let text = format!(
            "# Laid by the kit store. `{} leave` removes it.\n[Service]\nExecStart=\n\
             ExecStart={lenient}/bin/sh -c '{line}' {} {words}\n",
            top.program().display(),
            own.display()
        );
        laid.files.insert(file.clone(), text.clone());
        files::save(&record, laid)?;
        files::directory(&dir)?;
        files::write(&file, text.as_bytes(), 0o644)?;
    }
    for (path, program) in &join.programs {
        plain(&path.to_string_lossy(), "path")?;
        plain(program, "program")?;
        if laid.own.contains_key(path) {
            continue;
        }
        let mode = fs::symlink_metadata(path).at(path.display())?;
        if !mode.is_file() || mode.permissions().mode() & 0o111 == 0 {
            return Err(format!("{}: expected a program", path.display()));
        }
        let own = PathBuf::from(format!("{}.own", path.display()));
        let line = launcher(top, join, &own, program, "$");
        let text = format!(
            "#!/bin/sh\n# Laid by the kit store. `leave` puts {} back.\n{line}\n",
            own.display()
        );
        fs::hard_link(path, &own).at(own.display())?;
        laid.own.insert(path.clone(), own);
        laid.files.insert(path.clone(), text.clone());
        files::save(&record, laid)?;
        files::write(path, text.as_bytes(), 0o755)?;
    }
    if config.units && !join.units.is_empty() {
        systemctl(&["daemon-reload"])?;
    }
    Ok(())
}

/// Gives each program back to the campaign. A file that someone has replaced since stays as it
/// is and is named in the answer.
fn detach(config: &Config, laid: &Laid) -> Res<Vec<String>> {
    let mut left = Vec::new();
    let mut reload = false;
    for (path, text) in &laid.files {
        let own = laid.own.get(path);
        let seen = fs::read_to_string(path);
        if seen.as_ref().is_ok_and(|seen| seen != text) || (seen.is_err() && path.exists()) {
            if own.is_none_or(|own| !same(own, path)) {
                left.push(format!("{} was changed by hand and stays", path.display()));
            }
            if let Some(own) = own {
                if same(own, path) {
                    files::remove(own)?;
                }
            }
            continue;
        }
        match own {
            Some(own) if own.exists() => fs::rename(own, path).at(path.display())?,
            Some(own) => left.push(format!(
                "{} is gone, so {} stays",
                own.display(),
                path.display()
            )),
            None => {
                files::remove(path)?;
                if let Some(dir) = path.parent() {
                    let _ = fs::remove_dir(dir);
                }
                reload = true;
            }
        }
    }
    for link in laid.join.iter().flat_map(|j| &j.links) {
        if link.symlink_metadata().is_ok_and(|m| m.is_symlink()) {
            files::remove(link)?;
        }
    }
    if reload && config.units {
        systemctl(&["daemon-reload"])?;
    }
    Ok(left)
}

fn same(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (a.metadata(), b.metadata()) {
        (Ok(a), Ok(b)) => (a.dev(), a.ino()) == (b.dev(), b.ino()),
        _ => false,
    }
}

/// Each launcher that the campaign has replaced since the join.
pub fn replaced(laid: &Laid) -> Vec<String> {
    let differs =
        |path: &Path, text: &str| fs::read(path).map_or(true, |seen| seen != text.as_bytes());
    laid.files
        .iter()
        .filter(|(path, text)| differs(path, text))
        .map(|(path, _)| path.display().to_string())
        .collect()
}

fn subscribe(top: &Top, join: &Join, base: &Path) -> Res<()> {
    let checks = top.checks(&join.campaign, &join.kit);
    files::directory(&checks.join("own"))?;
    for (name, test) in &join.checks {
        plain(name, "check")?;
        if let Some(test) = test {
            let from = base.join(test);
            let text = fs::read(&from).at(from.display())?;
            files::write(&checks.join("own").join(name), &text, 0o700)?;
        }
    }
    if let Some(test) = &join.after {
        let from = base.join(test);
        let text = fs::read(&from).at(from.display())?;
        files::write(&checks.join("after"), &text, 0o700)?;
    }
    let verify = format!(
        "#!/bin/sh\nexec {} check {} \"$@\"\n",
        top.program().display(),
        top.path().display()
    );
    files::write(&checks.join("verify"), verify.as_bytes(), 0o700)?;
    let subscription = top.subscription(&join.campaign, &join.kit);
    files::directory(&subscription)?;
    files::directory(&top.store(&join.campaign, &join.kit).join("registry"))?;
    let names: BTreeSet<_> = join.checks.keys().collect();
    let policy = serde_json::json!({"contract": join.contract, "checks": names});
    files::write(
        &subscription.join("policy.json"),
        policy.to_string().as_bytes(),
        0o600,
    )
}

/// Enrolls one campaign. An error undoes what this call laid.
pub fn join(top: &Top, file: &Path) -> Res<Join> {
    let config = top.config()?;
    let join: Join = files::read(file)?;
    for (value, what) in [(&join.campaign, "campaign"), (&join.kit, "kit")] {
        factory_runtime::update::check_id(what, value).at(file.display())?;
    }
    if let Some(dir) = &join.tree {
        let real = fs::canonicalize(dir).at(dir.display())?;
        if real != *dir || !dir.is_dir() {
            return Err(format!(
                "{}: expected a directory without links",
                dir.display()
            ));
        }
    } else if join.after.is_some() {
        return Err("`after` tests a lay, and this join names no `tree`".into());
    }
    let record = top.laid(&join.campaign, &join.kit);
    let earlier: Option<Laid> = files::optional(&record)?;
    let again = earlier.is_some();
    let mut laid = earlier.unwrap_or_default();
    if let Some(before) = &laid.join {
        let gone = before.units.keys().any(|u| !join.units.contains_key(u))
            || before
                .programs
                .keys()
                .any(|p| !join.programs.contains_key(p))
            || before.links.iter().any(|l| !join.links.contains(l))
            || (before.tree.is_some() && before.tree != join.tree);
        let moved = before
            .units
            .iter()
            .any(|(u, p)| join.units.get(u) != Some(p))
            || before
                .programs
                .iter()
                .any(|(u, p)| join.programs.get(u) != Some(p));
        if gone || moved {
            return Err(format!(
                "{}/{}: this file starts other programs than the join that stands; leave first",
                join.campaign, join.kit
            ));
        }
    }
    laid.join = Some(join.clone());
    let done = files::save(&record, &laid)
        .and_then(|()| subscribe(top, &join, file.parent().unwrap_or(Path::new("."))))
        .and_then(|()| attach(top, &config, &join, &mut laid));
    if let Err(why) = done {
        if again {
            return Err(why);
        }
        let undone = leave(top, &join.campaign, &join.kit);
        return Err(match undone {
            Ok(_) => format!("{why}; nothing of the campaign changed"),
            Err(more) => format!("{why}; and the way back failed: {more}"),
        });
    }
    Ok(join)
}

/// Where the records of a join that ended stay.
fn archive(top: &Top) -> Res<PathBuf> {
    let home = std::env::var_os("HOME").ok_or("HOME is unset")?;
    let state = std::env::var_os("XDG_STATE_HOME")
        .map_or_else(|| Path::new(&home).join(".local/state"), PathBuf::from);
    Ok(state.join(top.unit()))
}

/// Ends one campaign's use of a kit. Its programs start from its own copies again.
pub fn leave(top: &Top, campaign: &str, kit: &str) -> Res<Vec<String>> {
    let config = top.config()?;
    let record = top.laid(campaign, kit);
    let laid: Laid = files::read(&record)?;
    let left = detach(&config, &laid)?;
    if let Some(join) = &laid.join {
        crate::lay::forget(top, join)?;
    }
    let subscription = top.subscription(campaign, kit);
    let stamp = factory_runtime::update::rfc3339(std::time::SystemTime::now());
    let kept = archive(top)?.join(format!("{campaign}.{kit}.{}", stamp.replace(':', "")));
    for name in ["uses.jsonl", "uses.1.jsonl", "selection.json"] {
        let from = subscription.join(name);
        if from.is_file() {
            files::directory(&kept)?;
            fs::copy(&from, kept.join(name)).at(from.display())?;
        }
    }
    files::remove(&subscription)?;
    retire(top, campaign, kit)?;
    files::remove(&top.checks(campaign, kit))?;
    let _ = fs::remove_dir(top.at("checks").join(campaign));
    files::remove(&record)?;
    Ok(left)
}

// The trees go once no job runs from them. A store that keeps one waits for the next cleanup.
fn retire(top: &Top, campaign: &str, kit: &str) -> Res<BTreeMap<String, String>> {
    let store = top.store(campaign, kit);
    if !store.exists() {
        return Ok(BTreeMap::new());
    }
    for entry in fs::read_dir(&store).at(store.display())?.flatten() {
        if entry
            .file_name()
            .to_string_lossy()
            .starts_with("publication-")
        {
            files::remove(&entry.path())?;
        }
    }
    files::directory(&store.join("subscriptions"))?;
    let zero = std::time::Duration::ZERO;
    let cleaned =
        factory_runtime::deployment::clean(&store, &BTreeSet::new(), zero, 0).at(store.display())?;
    if cleaned.kept.is_empty() {
        files::remove(&store)?;
    }
    Ok(cleaned.kept)
}

/// The stores that a join left behind while a job ran from them, with what keeps each release.
pub fn retired(top: &Top) -> Res<BTreeMap<String, String>> {
    let mut kept = BTreeMap::new();
    for entry in fs::read_dir(top.at("store")).at("store")?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some((campaign, kit)) = name.split_once('.') else {
            continue;
        };
        if !top.laid(campaign, kit).exists() {
            kept.extend(retire(top, campaign, kit)?);
        }
    }
    Ok(kept)
}

fn units(top: &Top) -> Vec<(String, String)> {
    let (name, top_path) = (top.unit(), top.path().display().to_string());
    let text = |kind: &str, body: String| (format!("{name}{kind}"), body);
    vec![
        text(
            ".service",
            format!(
                "[Unit]\nDescription=kit store: take the newest releases\n\
                 OnFailure={name}-back.service\n[Service]\nType=oneshot\nTimeoutStartSec=1200\n\
                 Nice=5\nEnvironment=PATH=/usr/local/bin:/usr/bin:/bin\n\
                 ExecStart={top_path}/program pass {top_path}\n"
            ),
        ),
        text(
            "-back.service",
            format!(
                "[Unit]\nDescription=kit store: return to its previous program\n\
                 ConditionPathExists={top_path}/previous\n[Service]\nType=oneshot\n\
                 ExecStart={top_path}/previous back {top_path}\n"
            ),
        ),
        text(
            ".timer",
            "[Unit]\nDescription=kit store: a pass each minute\n[Timer]\nOnActiveSec=1\n\
             OnBootSec=30\nOnUnitInactiveSec=60\nAccuracySec=1s\nRandomizedDelaySec=5\n\
             [Install]\nWantedBy=timers.target\n"
                .into(),
        ),
    ]
}

/// Lays the store of this host, or renews one that stands. It ends with its timer running.
pub fn setup(top: &Top, config: &Config) -> Res<()> {
    config.channel.check()?;
    for dir in ["store", "joins", "tmp", "bin", "checks"] {
        files::directory(&top.at(dir))?;
    }
    // An agent of a campaign may not change what other jobs start.
    for dir in ["", "store"] {
        let path = top.at(dir);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).at(path.display())?;
    }
    let canonical = fs::canonicalize(top.path()).at(top.path().display())?;
    if canonical != top.path() {
        return Err(format!(
            "{}: the path has a link in it; use {}",
            top.path().display(),
            canonical.display()
        ));
    }
    files::save(&top.at("config.json"), config)?;
    if fs::metadata(top.program()).is_err() {
        let me = fs::read("/proc/self/exe").at("the running program")?;
        let first = top.at("bin").join("kit-store-first");
        files::write(&first, &me, 0o700)?;
        files::link(&first, &top.program())?;
    }
    let own = Join {
        campaign: HOST.into(),
        kit: SELF.into(),
        contract: "v1".into(),
        checks: BTreeMap::from([("self-test".to_owned(), Some("self-test.sh".into()))]),
        units: BTreeMap::new(),
        programs: BTreeMap::new(),
        links: Vec::new(),
        tree: None,
        after: None,
    };
    let staged = top.scratch().join("own");
    files::directory(&staged)?;
    // The new program proves the whole cycle in a made store and reads this store's records.
    let test = format!(
        "#!/bin/sh\nset -e\np=\"$TREE/bin/kit-store-$(uname -m)\"\n\"$p\" self-test \"$PWD/made\"\n\
         \"$p\" status {} --json >/dev/null\n",
        top.path().display()
    );
    files::write(&staged.join("self-test.sh"), test.as_bytes(), 0o700)?;
    files::save(&staged.join("join.json"), &own)?;
    join(top, &staged.join("join.json"))?;
    if config.units {
        let dir = unit_directory()?;
        files::directory(&dir)?;
        for (name, text) in units(top) {
            files::write(&dir.join(name), text.as_bytes(), 0o644)?;
        }
        systemctl(&["daemon-reload"])?;
        systemctl(&["enable", "--now", &format!("{}.timer", top.unit())])?;
    }
    Ok(())
}

/// Removes the store. Every campaign starts its own programs again ahead of the first deletion.
/// A release that a job still runs from keeps the directory, and the same call later ends it.
pub fn remove(top: &Top) -> Res<Vec<String>> {
    let config = top.config()?;
    if config.units {
        let name = top.unit();
        for unit in [format!("{name}.timer"), format!("{name}.service")] {
            if unit_directory()?.join(&unit).exists() {
                let verb = if unit.ends_with("timer") {
                    "disable"
                } else {
                    "stop"
                };
                let now: &[&str] = if verb == "disable" { &["--now"] } else { &[] };
                let mut words = vec![verb];
                words.extend(now);
                words.push(&unit);
                systemctl(&words)?;
            }
        }
    }
    let turn = top.turn()?;
    let mut said = Vec::new();
    for laid in top.joins()? {
        if let Some(join) = laid.join {
            said.extend(leave(top, &join.campaign, &join.kit)?);
        }
    }
    if config.units {
        let dir = unit_directory()?;
        for (name, _) in units(top) {
            files::remove(&dir.join(name))?;
        }
        systemctl(&["daemon-reload"])?;
    }
    let kept = retired(top)?;
    if !kept.is_empty() {
        let kept: Vec<_> = kept.iter().map(|(r, why)| format!("{r}: {why}")).collect();
        return Err(format!(
            "every campaign starts its own programs again, and the directory stays for now: {}. \
             Run remove again when those jobs have ended",
            kept.join("; ")
        ));
    }
    drop(turn);
    files::remove(top.path())?;
    Ok(said)
}
