//! One host's store: its directory, its units, and what each campaign gives it.

use crate::attach;
pub use crate::attach::Laid;
use crate::channel::Channel;
use crate::deployment::{Keep, Subscription};
use crate::durable::sha256;
use crate::files::{self, At, Res};
use crate::go::{self, Offer};
use crate::head::{self, Force};
use crate::lay;
use crate::search::Search;
use crate::text::rfc3339;
use crate::units;
use crate::words::{self, Pin};
use rustix::fs::CWD;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::ErrorKind;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

/// The store's own program is a kit of the host, under this name of a campaign.
pub const HOST: &str = "this-host";
pub const SELF: &str = "kit-store";
pub const VERSION: &str = "0.3.49";

/// What the store runs with. Setup writes it, and a change of the publisher's key moves the key in it. A field
/// of a later build is no fault of the record.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Config {
    pub host: String,
    pub channel: Channel,
    /// The least serial of a head that this host takes, from its setup.
    #[serde(default)]
    pub least: u64,
    /// How long an unneeded release stays, and how many of the newest stay beyond that.
    pub keep_hours: u64,
    pub keep: usize,
    /// Each revision of a campaign is a whole tree, so beyond this number the oldest unneeded one goes
    /// ahead of its time. It binds no join with links, and none that was left with links, for `keep_hours`
    /// behind that leave: the store sees no job that a link started.
    #[serde(default = "most")]
    pub most: usize,
    /// False in a made store that changes nothing of the login.
    pub units: bool,
    /// Where the records of a join that ended stay. None keeps none.
    #[serde(default)]
    pub archive: Option<PathBuf>,
}

fn most() -> usize {
    MOST
}
pub const MOST: usize = 8;

impl Config {
    pub fn keep(&self) -> Keep {
        Keep {
            after: Duration::from_secs(self.keep_hours * 3600),
            newest: self.keep,
            most: self.most,
        }
    }
}

/// One campaign's use of one kit, as its file states it.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Join {
    pub campaign: String,
    pub kit: String,
    pub contract: String,
    /// Each check the campaign asks of a release, with the campaign's own test for it, a path
    /// from this file. A release brings tests of its own as `.kit/checks/NAME`. A check passes
    /// where each test that stands passes, and one must stand.
    pub checks: BTreeMap<String, Option<PathBuf>>,
    /// A unit of the login, and the program of the release that it starts in place of its own.
    #[serde(default)]
    pub units: BTreeMap<String, String>,
    /// A program's absolute path, and the program of the release that starts in its place.
    #[serde(default)]
    pub programs: BTreeMap<PathBuf, String>,
    /// An absolute path that leads to the whole tree of the last release that passed.
    #[serde(default)]
    pub links: Vec<PathBuf>,
    /// A directory of the campaign that holds the release's files as its own, between its state.
    #[serde(default)]
    pub tree: Option<PathBuf>,
    /// The campaign's program that prints this directory, for one whose name changes. Each pass asks it, and `tree` is the
    /// directory that the store has taken in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tree_from: Option<PathBuf>,
    /// How long all checks of one release may take together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_seconds: Option<u64>,
    /// The campaign's test behind each lay in `tree`. Where it fails, the lay goes back.
    #[serde(default)]
    pub after: Option<PathBuf>,
    /// The campaign's test of whether a lay would cut something in hand now. Where it fails, the lay
    /// waits with the test's words as its reason, and the next pass asks again.
    #[serde(default)]
    pub ready: Option<PathBuf>,
    /// The campaign's changes in `tree` become its own revision once they have rested this long.
    #[serde(default)]
    pub revise_after_minutes: Option<u64>,
    /// Files of the release that follow from its others, such as a list of digests, and the campaign's
    /// program that writes them anew in a tree that joins a release with the campaign's own changes.
    #[serde(default)]
    pub renewed: BTreeSet<String>,
    #[serde(default)]
    pub renew: Option<PathBuf>,
    /// The campaign's program that counts the ordinary jobs which ended well on a release since SINCE. It
    /// judges a release on trial in place of the store's own count of starts.
    #[serde(default)]
    pub used: Option<PathBuf>,
    /// Setting `diff` requires `tree`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff: Option<PathBuf>,
    /// The file that lists the paths of `tree` which the store may open. Setting it requires `tree`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<PathBuf>,
    /// The paths in the file `open`, as the join read them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listed: Option<BTreeSet<String>>,
    /// The file that lists the files of `tree` whose sum a program of the campaign holds. Setting it requires `tree`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pins: Option<PathBuf>,
    /// The rows of the file `pins`, as the join read them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned: Option<Vec<Pin>>,
    /// The campaign's program that names what a lay of the release would end now: one line for each pass that somebody still needs, each
    /// gate and each run at work, and what it could not tell. The store asks it while a release waits. Setting it requires `tree`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends: Option<PathBuf>,
    /// Where the store looks for programs of the campaign that hold the sum of a file which a release changes. Setting it requires `tree`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<Search>,
    /// The campaign's go file, in which it names each release that may be laid now. Setting it requires `tree`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub go: Option<PathBuf>,
    /// How old a go file may be.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub go_minutes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer: Option<Offer>,
    /// The digest of this file with its scripts, and the time since which it reads so. What an earlier form refused is
    /// no word on a release any more.
    #[serde(default)]
    pub form: String,
    #[serde(default)]
    pub since: String,
}

/// The bounds of `check_seconds`. The unit of a pass ends after twenty minutes.
const CHECKS: std::ops::RangeInclusive<u64> = 1..=600;

const FIELDS: [&str; 24] = [
    "ends",
    "search",
    "pins",
    "tree_from",
    "check_seconds",
    "go",
    "go_minutes",
    "offer",
    "open",
    "diff",
    "used",
    "renewed",
    "renew",
    "ready",
    "revise_after_minutes",
    "campaign",
    "kit",
    "contract",
    "checks",
    "units",
    "programs",
    "links",
    "tree",
    "after",
];

/// The `ready` of a join with a go. It refuses each lay of a build that does not look at the go file.
const GO_ALONE: &str = "#!/bin/sh
[ -n \"${KIT_STORE_READS_GO-}\" ] || { echo 'keeps waiting: this build of the store reads no go file'; exit 1; }
";
/// The end of that script where the campaign has a `ready` too.
const THEN_OWN: &str = "exec \"$(dirname \"$0\")/ready-own\"\n";

/// A join's file with the text of each test it names, read ahead of any change.
struct Asked {
    join: Join,
    tests: BTreeMap<String, Vec<u8>>,
    after: Option<Vec<u8>>,
    ready: Option<Vec<u8>>,
    renew: Option<Vec<u8>>,
    used: Option<Vec<u8>>,
    live: Option<Vec<u8>>,
    ends: Option<Vec<u8>>,
}

impl Asked {
    fn form(&self) -> Res<String> {
        let scripts = (&self.after, &self.ready, &self.renew, &self.used);
        let mut text = serde_json::to_vec(&(&self.join, &self.tests, scripts)).at("join")?;
        // A join without this program keeps the digest that an earlier build gave it.
        text.extend(self.live.iter().flatten());
        text.extend(self.ends.iter().flatten());
        sha256(&text[..]).map(|(_, sum)| sum).at("join")
    }

    fn read(file: &Path, scratch: &Path) -> Res<Asked> {
        let value: serde_json::Value = files::read(file)?;
        let known = |name: &&String| !FIELDS.contains(&name.as_str());
        if let Some(name) = value.as_object().and_then(|o| o.keys().find(known)) {
            return Err(format!("{}: unknown field {name}", file.display()));
        }
        let mut join: Join = serde_json::from_value(value).at(file.display())?;
        for (value, what) in [
            (&join.campaign, "campaign"),
            (&join.kit, "kit"),
            (&join.contract, "contract"),
        ] {
            crate::text::check_id(what, value).at(file.display())?;
        }
        // The records of a release take shorter names than the check above.
        for kit in [&join.kit, &join.contract]
            .into_iter()
            .chain(join.checks.keys())
        {
            let key = Subscription {
                campaign: join.campaign.clone(),
                kit: kit.clone(),
            };
            key.validate().map_err(|_| {
                format!(
                    "{}: {kit}: a name has at most 96 characters",
                    file.display()
                )
            })?;
        }
        if join.checks.is_empty() {
            return Err(format!("{}: a join needs a check", file.display()));
        }
        for program in join.units.values().chain(join.programs.values()) {
            let mut parts = Path::new(program).components();
            if program.is_empty() || !parts.all(|part| matches!(part, Component::Normal(_))) {
                return Err(format!("{program:?}: expected a path inside the release"));
            }
        }
        if let Some(path) = join
            .programs
            .keys()
            .find(|p| join.programs.contains_key(&attach::own(p)))
        {
            return Err(format!(
                "{}: the join names this path too, where the campaign's own program {} goes",
                attach::own(path).display(),
                path.display()
            ));
        }
        if join.check_seconds.is_some_and(|n| !CHECKS.contains(&n)) {
            return Err(format!(
                "`check_seconds`: expected {} to {}",
                CHECKS.start(),
                CHECKS.end()
            ));
        }
        let base = file.parent().unwrap_or(Path::new("."));
        let read = |path: &PathBuf| fs::read(base.join(path)).at(base.join(path).display());
        let live = join.tree_from.as_ref().map(read).transpose()?;
        if let Some(text) = &live {
            if join.tree.is_some() {
                return Err("a join has a `tree` or a `tree_from`, and not both".into());
            }
            let script = scratch.join("live");
            files::write(&script, text, 0o700)?;
            join.tree = Some(crate::lay::live(&script, scratch)?);
        }
        let paths = join.programs.keys().chain(&join.links);
        for path in paths.chain(&join.tree).chain(&join.diff) {
            if !path.is_absolute() {
                return Err(format!("{}: expected an absolute path", path.display()));
            }
        }
        if let Some(dir) = &join.tree {
            // The files of a release can wait where its programs do not, and a job would then start a new
            // program between old files.
            if !(join.units.is_empty() && join.programs.is_empty() && join.links.is_empty()) {
                return Err(format!(
                    "{}: a join lays files in `tree`, or it starts programs of the release; name two kits \
                     for both",
                    file.display()
                ));
            }
            // The join makes the directory of a new kit where the one above it stands.
            for dir in [dir].into_iter().chain(&join.diff) {
                let there = match dir.symlink_metadata() {
                    Err(_) => dir.parent().unwrap_or(dir),
                    Ok(_) => dir,
                };
                let real = fs::canonicalize(there).at(there.display())?;
                if real != *there || !there.is_dir() {
                    return Err(format!(
                        "{}: expected a directory without links",
                        there.display()
                    ));
                }
            }
        } else if join.after.is_some()
            || join.ready.is_some()
            || join.revise_after_minutes.is_some()
            || join.renew.is_some()
            || join.diff.is_some()
            || join.open.is_some()
            || join.pins.is_some()
            || join.ends.is_some()
            || join.search.is_some()
            || join.go.is_some()
        {
            return Err(
                "`ready`, `after`, `renew`, `revise_after_minutes`, `diff`, `open`, `pins`, `ends`, `search` and `go` need \
                 a `tree`"
                    .into(),
            );
        }
        if let Some(search) = &join.search {
            search.check()?;
        }
        match &join.go {
            Some(path) => go::check(path)?,
            None if join.go_minutes.is_some() || join.offer.is_some() => {
                return Err("`go_minutes` and `offer` need a `go`".into());
            }
            None => {}
        }
        if join.renew.is_some() == join.renewed.is_empty() {
            return Err("`renew` and `renewed` stand together".into());
        }
        let mut tests = BTreeMap::new();
        for (name, test) in &join.checks {
            crate::text::check_id("check", name).at(file.display())?;
            if let Some(test) = test {
                tests.insert(name.clone(), read(test)?);
            }
        }
        let after = join.after.as_ref().map(read).transpose()?;
        let ready = join.ready.as_ref().map(read).transpose()?;
        let renew = join.renew.as_ref().map(read).transpose()?;
        let used = join.used.as_ref().map(read).transpose()?;
        let ends = join.ends.as_ref().map(read).transpose()?;
        let open = join.open.as_ref().map(read).transpose()?;
        join.listed = open.map(|text| listed(&text)).transpose()?;
        let pins = join.pins.as_ref().map(read).transpose()?;
        let pins = pins.map(|text| words::pins(&String::from_utf8_lossy(&text)));
        join.pinned = pins.transpose()?;
        // A build ahead of 0.3.5 knows no go and asks `ready` alone.
        if join.go.is_some() {
            join.ready.get_or_insert("go".into());
        }
        Ok(Asked {
            join,
            tests,
            after,
            ready,
            renew,
            used,
            live,
            ends,
        })
    }
}

/// The paths of an `open` file. A line that can name no file of a release is an error, since its file would stay closed.
pub fn listed(text: &[u8]) -> Res<BTreeSet<String>> {
    let text = std::str::from_utf8(text).at("open")?;
    let one = |line: &str| {
        let parts = Path::new(line).components();
        let plain = parts
            .clone()
            .all(|part| matches!(part, Component::Normal(_)));
        match plain && parts.collect::<PathBuf>().as_os_str() == line {
            true => Ok(line.to_owned()),
            false => Err(format!("open: {line:?}: expected a path inside `tree`")),
        }
    };
    let lines = text.lines().filter(|line| !line.is_empty());
    lines.map(one).collect()
}

/// The directory of a store. Its last name is also the name of its units.
#[derive(Clone, Debug)]
pub struct Top(PathBuf);

/// `UNFINISHED` holds the settings in place of `config.json` while `setup` makes a new store and while `delete` removes one.
const UNFINISHED: &str = ".config.json";

/// `OWN` lists the store-owned directory entries.
const OWN: [&str; 12] = [
    "store",
    "joins",
    "lays",
    "tmp",
    "checks",
    "state.json",
    "previous",
    "bin",
    "program",
    "config.json",
    UNFINISHED,
    "pass.lock",
];

impl Top {
    /// The place that campaign sandboxes of the current kits show read-only.
    pub fn default_path() -> Res<PathBuf> {
        let home = std::env::var_os("HOME").ok_or("HOME is unset")?;
        let home = fs::canonicalize(home).at("HOME")?;
        Ok(home.join(".local/share/systemd/kit-store"))
    }

    /// The store at PATH. Its records name the place without a link, so one on the way is followed here.
    pub fn new(path: &Path) -> Res<Top> {
        let real = path.ancestors().find_map(|dir| {
            let real = fs::canonicalize(dir).ok()?;
            match path.strip_prefix(dir).ok()? {
                rest if rest.as_os_str().is_empty() => Some(real),
                rest => Some(real.join(rest)),
            }
        });
        let path = &real
            .filter(|_| path.is_absolute())
            .unwrap_or(path.to_owned());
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
    /// This process's own place for its working files. A child of a killed pass can still write in
    /// that pass's place.
    pub fn scratch(&self) -> PathBuf {
        self.at("tmp").join(format!("work-{}", std::process::id()))
    }

    /// Makes the place anew and removes what ended passes left. The caller holds the turn.
    pub fn sweep(&self) -> Res<()> {
        let tmp = self.at("tmp");
        if tmp.is_symlink() {
            files::remove(&tmp)?;
        }
        if !tmp.is_dir() {
            files::directory(&tmp)?;
        }
        for entry in fs::read_dir(&tmp).at("tmp")?.flatten() {
            let _ = files::remove(&entry.path());
        }
        self.clear();
        for (place, depth) in [("joins", 0), ("lays", 0), ("checks", 3)] {
            files::clear(&self.at(place), depth, &|_| true);
        }
        files::directory(&self.scratch())
    }

    /// `empty_scratch` preserves the existing scratch directory.
    pub fn empty_scratch(&self) -> Res<()> {
        let all = files::entries(&self.scratch())?.ok_or("it is gone")?;
        all.iter().try_for_each(|entry| files::remove(entry))
    }

    /// The store's directory can hold a file of another hand, and that one stays whatever its name is.
    fn clear(&self) {
        files::clear(self.path(), 0, &|name| OWN.contains(&name));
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

    /// Every join of the store, and the reason of each record that does not read.
    pub fn joins(&self) -> Res<(Vec<Laid>, Vec<String>)> {
        let dir = self.at("joins");
        let lacks = || format!("{}: No such file or directory", dir.display());
        let mut paths = files::entries(&dir)?.ok_or_else(lacks)?;
        paths.retain(|p| p.extension().is_some_and(|e| e == "json"));
        let (mut good, mut bad) = (Vec::new(), Vec::new());
        for path in paths {
            // A read of a pipe waits for its writer.
            if path.metadata().is_ok_and(|seen| !seen.is_file()) {
                bad.push(format!("{}: it is no file", path.display()));
                continue;
            }
            match files::read::<Laid>(&path) {
                Ok(laid) => good.push(laid),
                Err(why) => bad.push(why),
            }
        }
        Ok((good, bad))
    }

    /// `lost` reports retained releases for each subscribed `(campaign, kit)` pair whose laid record is missing.
    pub fn lost(&self) -> Res<Vec<String>> {
        let all = self.unrecorded()?.into_iter();
        let lost = all.filter(|(campaign, kit)| self.subscription(campaign, kit).is_dir());
        let lost = lost.map(|(campaign, kit)| {
            let by = match (&*campaign, &*kit) == (HOST, SELF) {
                true => "`setup`",
                false => "A `join` with that campaign's file",
            };
            format!(
                "{} is gone, so the releases of {campaign}/{kit} stay. {by} lays it again",
                self.laid(&campaign, &kit).display()
            )
        });
        Ok(lost.collect())
    }

    fn stores(&self) -> Res<Vec<(String, String)>> {
        let all = files::entries(&self.at("store"))?.unwrap_or_default();
        let all = all.into_iter().filter_map(|path| {
            let (campaign, kit) = path.file_name()?.to_str()?.split_once('.')?;
            Some((campaign.to_owned(), kit.to_owned()))
        });
        Ok(all.collect())
    }

    fn unrecorded(&self) -> Res<Vec<(String, String)>> {
        let mut all = self.stores()?;
        all.retain(|(campaign, kit)| !files::stands(&self.laid(campaign, kit)));
        Ok(all)
    }

    /// One pass, one setup or one removal works on the store at a time.
    pub fn turn(&self) -> Res<File> {
        let path = self.at("pass.lock");
        loop {
            let file = File::options()
                .append(true)
                .create(true)
                .open(&path)
                .at(path.display())?;
            file.lock().at(path.display())?;
            // A removal ahead of this turn takes the file along, and the lock on it guards nothing.
            let held = file.metadata().at(path.display())?;
            if path
                .metadata()
                .is_ok_and(|now| (now.dev(), now.ino()) == (held.dev(), held.ino()))
            {
                return Ok(file);
            }
        }
    }
}

pub fn systemctl(words: &[&str]) -> Res<String> {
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

pub fn unit_directory() -> Res<PathBuf> {
    let home = std::env::var_os("HOME").ok_or("HOME is unset")?;
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map_or_else(|| Path::new(&home).join(".config"), PathBuf::from);
    Ok(config.join("systemd/user"))
}

fn subscribe(top: &Top, asked: &Asked) -> Res<()> {
    let join = &asked.join;
    let checks = top.checks(&join.campaign, &join.kit);
    // The tests change as a whole, so one that the join no longer names is gone.
    let (own, new) = (checks.join("own"), checks.join("own.new"));
    files::remove(&new)?;
    files::directory(&new)?;
    for (name, text) in &asked.tests {
        files::write(&new.join(name), text, 0o700)?;
    }
    files::remove(&own)?;
    fs::rename(&new, &own).at(own.display())?;
    let own = checks.join("ready-own");
    let ready = match (&join.go, &asked.ready) {
        (Some(_), Some(text)) => {
            // It stands ahead of the script that starts it.
            files::write(&own, text, 0o700)?;
            Some([GO_ALONE, THEN_OWN].concat().into_bytes())
        }
        (Some(_), None) => Some(GO_ALONE.into()),
        (None, text) => text.clone(),
    };
    for (name, text) in [
        ("after", &asked.after),
        ("ready", &ready),
        ("renew", &asked.renew),
        ("used", &asked.used),
        ("live", &asked.live),
        ("ends", &asked.ends),
    ] {
        if let Some(text) = text {
            files::write(&checks.join(name), text, 0o700)?;
        }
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

/// Gives the store that stands the join of FILE, or renews that one, and says whose it is. A pass or a call to systemd can end a hold of another
/// campaign or bring it a release, so this does neither.
pub fn enroll(top: &Top, file: &Path) -> Res<String> {
    let scratch = top.scratch();
    files::directory(&scratch)?;
    let whole = Asked::read(file, &scratch)?;
    let asked = &whole.join;
    let name = format!("{}/{}", asked.campaign, asked.kit);
    if !asked.units.is_empty() {
        return Err(format!(
            "{name} has a unit, which needs systemd. `join` enrolls it, with a pass over each campaign of this host"
        ));
    }
    // The head says whether the campaign's own program may start beside a release of the store.
    if let (false, Err(why)) = (
        asked.programs.is_empty(),
        Force::of(top, &top.config()?).head,
    ) {
        return Err(format!(
            "{name}: {why}. So nothing says whether {} is an active component, and nothing of this campaign changed. The same call goes through once a head reads",
            asked.kit
        ));
    }
    enter(top, whole)?;
    Ok(name)
}

/// Enrolls one campaign, or renews its join. An error undoes what this call laid. The caller holds
/// the store's turn.
pub fn join(top: &Top, file: &Path) -> Res<Join> {
    let scratch = top.scratch();
    files::directory(&scratch)?;
    enter(top, Asked::read(file, &scratch)?)
}

fn enter(top: &Top, mut asked: Asked) -> Res<Join> {
    let config = top.config()?;
    let record = top.laid(&asked.join.campaign, &asked.join.kit);
    let before: Option<Laid> = files::optional(&record)?;
    // The pass goes over to another directory, by its own steps.
    let stands = before
        .as_ref()
        .and_then(|laid| laid.join.as_ref()?.tree.clone());
    if let (Some(dir), true) = (stands, asked.join.tree_from.is_some()) {
        asked.join.tree = Some(dir);
    }
    let form = asked.form()?;
    let stood = before.as_ref().and_then(|laid| laid.join.as_ref());
    asked.join.since = match stood.filter(|join| join.form == form) {
        Some(join) => join.since.clone(),
        None => rfc3339(SystemTime::now()),
    };
    asked.join.form = form;
    let join = &asked.join;
    let mut laid = before.clone().unwrap_or_default();
    if let Some(earlier) = &laid.join {
        let lost =
            |a: &BTreeMap<_, _>, b: &BTreeMap<_, _>| a.iter().any(|(k, v)| b.get(k) != Some(v));
        let moved = lost(&earlier.units, &join.units)
            || earlier
                .programs
                .iter()
                .any(|(k, v)| join.programs.get(k) != Some(v))
            || earlier.links.iter().any(|l| !join.links.contains(l))
            || (earlier.tree.is_some() && earlier.tree != join.tree);
        if moved {
            return Err(format!(
                "{}/{}: this file starts other programs than the join that stands; leave first",
                join.campaign, join.kit
            ));
        }
    }
    apart(top, join)?;
    laid.join = Some(join.clone());
    // Where the channel does not answer, the first pass that reads its head closes them.
    let alone = !join.programs.is_empty() || !join.units.is_empty();
    let alone = alone && Force::of(top, &config).is_closed(&join.kit);
    let done = files::save(&record, &laid)
        .and_then(|()| attach::attach(top, &config, join, &mut laid, alone))
        .and_then(|()| match alone {
            true => attach::close(top, &config, &mut laid),
            false => Ok(()),
        })
        .and_then(|()| subscribe(top, &asked))
        .and_then(|()| match join.tree.as_ref().filter(|dir| !dir.exists()) {
            Some(dir) => crate::lay::new_directory(CWD, dir.as_path()).at(dir.display()),
            None => Ok(()),
        });
    let Err(why) = done else {
        return Ok(asked.join);
    };
    let undone = match &before {
        None => leave(top, &join.campaign, &join.kit).map(|_| ()),
        Some(before) => attach::detach(top, &config, &laid.beyond(before))
            .and_then(|_| files::save(&record, before)),
    };
    let name = format!("{}/{}", join.campaign, join.kit);
    Err(match (undone, before) {
        (Ok(()), None) => format!("{name}: {why}; nothing of this campaign changed"),
        (Ok(()), Some(_)) => format!("{name}: {why}; the join that stood goes on"),
        (Err(more), _) => format!("{name}: {why}; and the way back failed: {more}"),
    })
}

// Two joins on one place would each write over the other's way in, and the first to leave would take
// the second one's.
fn apart(top: &Top, join: &Join) -> Res<()> {
    let (joins, _) = top.joins()?;
    for laid in &joins {
        let Some(other) = &laid.join else { continue };
        if (&other.campaign, &other.kit) == (&join.campaign, &join.kit) {
            continue;
        }
        let units = join.units.keys().find(|u| laid.units.contains_key(*u));
        let taken = |path: &&PathBuf| {
            let held = |p: &PathBuf| laid.programs.contains_key(p);
            held(path)
                || held(&attach::own(path))
                || laid.programs.keys().any(|p| attach::own(p) == **path)
        };
        let programs = join.programs.keys().find(taken);
        let links = join.links.iter().find(|l| laid.links.contains_key(*l));
        let paths = programs.or(links).map(|p| p.display().to_string());
        if let Some(shared) = units.cloned().or(paths) {
            return Err(format!(
                "{}/{}: {shared} belongs to the join of {}/{}; nothing of this campaign changed",
                join.campaign, join.kit, other.campaign, other.kit
            ));
        }
    }
    Ok(())
}

/// Ends one campaign's use of a kit. Its programs start from its own copies again. The caller holds
/// the store's turn.
pub fn leave(top: &Top, campaign: &str, kit: &str) -> Res<Vec<String>> {
    let config = top.config()?;
    let record = top.laid(campaign, kit);
    if !record.exists() {
        return Err(format!("{campaign} has no join with {kit} here"));
    }
    let laid: Laid = files::read(&record)?;
    let kept = config.archive.as_ref().map(|dir| {
        let stamp = rfc3339(SystemTime::now());
        dir.join(format!("{campaign}.{kit}.{}", stamp.replace(':', "")))
    });
    let mut said = attach::give_back(top, &config, &laid, kept.as_deref())?;
    let subscription = top.subscription(campaign, kit);
    if let Some(kept) = &kept {
        for name in RECORDS {
            let from = subscription.join(name);
            let seen = attach::look(&from, || from.metadata())?;
            if seen.is_some_and(|seen| seen.is_file()) {
                archive(top, kept, &from, Path::new(name))?;
            }
        }
    }
    if let Some(join) = &laid.join {
        said.extend(crate::lay::stays(top, join));
        said.extend(crate::go::stays(join));
        if let Some(kept) = &kept {
            let (copied, lost) = crate::lay::hand_back(top, join, kept)?;
            said.extend((!lost.is_empty()).then(|| {
                format!(
                    "{campaign}: the store keeps no former text of these, which the campaign closed or has off its list: {}",
                    lost.join(", ")
                )
            }));
            said.extend((copied > 0).then(|| {
                format!(
                    "{campaign}: {copied} files of its own read otherwise than ahead of the kit. Their former text lies in {}",
                    kept.join(FORMER).display()
                )
            }));
        }
        let left = crate::lay::forget(top, join)?;
        said.extend(
            left.iter()
                .map(|name| format!("{name} stays: its directory is closed")),
        );
    }
    let store = top.store(campaign, kit);
    if !laid.links.is_empty() && files::stands(&store) {
        files::write(&store.join(LINKED), b"", 0o600)?;
    }
    files::remove(&subscription)?;
    files::remove(&top.checks(campaign, kit))?;
    let _ = fs::remove_dir(top.at("checks").join(campaign));
    files::remove(&record)?;
    retire(top, campaign, kit, config.keep())?;
    Ok(said)
}

/// The mark of a store whose join had links. An interpreter that a job started on a link's path leaves
/// no trace of the release, so the trees stay for the configured time.
const LINKED: &str = "linked";

/// Whether the mark stands in STORE and is younger than AFTER. A join that stands again without the links
/// does not take it away: a job that a link started may still read a tree there. Only an absent mark says
/// that no link stood, so one that does not read keeps the trees.
pub fn linked(store: &Path, after: Duration) -> bool {
    let mark = store.join(LINKED);
    let seen = mark.symlink_metadata().ok().filter(fs::Metadata::is_file);
    match seen.and_then(|seen| seen.modified().ok()) {
        Some(at) => at.elapsed().unwrap_or_default() < after,
        None => files::stands(&mark),
    }
}

/// What a store without a join keeps beyond the trees in use.
const NOTHING: Keep = Keep {
    after: Duration::ZERO,
    newest: 0,
    most: 0,
};

// The trees go once no job runs from them. A store that keeps one waits for the next cleanup.
fn retire(top: &Top, campaign: &str, kit: &str, linked: Keep) -> Res<BTreeMap<String, String>> {
    let store = top.store(campaign, kit);
    if !store.exists() {
        return Ok(BTreeMap::new());
    }
    // `retire` returns an error if `store` is missing on both listing attempts.
    let listed = || -> Res<Vec<PathBuf>> {
        let all = fs::read_dir(&store).at(store.display())?;
        let all = all.map(|entry| Ok(entry.at(store.display())?.path()));
        all.collect()
    };
    let entries = listed().or_else(|_| listed())?;
    let published = |path: &&PathBuf| {
        let name = path.file_name().unwrap_or_default();
        name.to_string_lossy().starts_with("publication-")
    };
    for path in entries.iter().filter(published) {
        files::remove(path)?;
    }
    // Clearing the existing `subscriptions` directory in place avoids allocating a replacement when the disk is full.
    let records = store.join("subscriptions");
    files::directory(&records)?;
    let left = files::entries(&records).or_else(|_| files::entries(&records))?;
    for path in left.unwrap_or_default() {
        files::remove(&path)?;
    }
    let keep = if files::stands(&store.join(LINKED)) {
        // None stays beyond its time, since no later release follows. None goes ahead of it, since a
        // job that a link started may still read there.
        Keep {
            newest: 0,
            most: usize::MAX,
            ..linked
        }
    } else {
        NOTHING
    };
    let cleaned = crate::deployment::clean(&store, &BTreeMap::new(), keep).at(store.display())?;
    let mut kept = cleaned.kept;
    if kept.is_empty() {
        for dir in ["releases", "trash"] {
            let place = store.join(dir);
            let trees = files::entries(&place).or_else(|_| files::entries(&place));
            let trees = match trees {
                Ok(trees) => trees.unwrap_or_default(),
                Err(why) => {
                    kept.insert(dir.to_owned(), why);
                    continue;
                }
            };
            let names = trees.iter().filter_map(|tree| tree.file_name()?.to_str());
            let names = names.filter(|name| dir == "trash" || crate::deployment::is_digest(name));
            let why = "the cleanup did not find it, and the next one looks again";
            kept.extend(names.map(|name| (format!("{dir}/{name}"), why.to_owned())));
        }
    }
    if kept.is_empty() {
        files::remove(&store)?;
    }
    Ok(kept)
}

/// What each `leave` kept in a directory of its own below the records of the store, beside the name of that store.
const RECORDS: [&str; 3] = ["uses.jsonl", "uses.1.jsonl", "selection.json"];
const OWNER: &str = "of";
pub const FORMER: &str = "former";

/// `archive` records the owning store's path in `kept.join(OWNER)` before copying `from`.
pub fn archive(top: &Top, kept: &Path, from: &Path, name: &Path) -> Res<PathBuf> {
    files::directory(kept)?;
    let (mark, me) = (kept.join(OWNER), top.path().display().to_string());
    if !fs::read(&mark).is_ok_and(|text| text == me.as_bytes()) {
        files::write(&mark, me.as_bytes(), 0o600)?;
    }
    let to = kept.join(name);
    files::directory(files::directory_of(&to))?;
    fs::copy(from, &to).at(to.display())?;
    Ok(to)
}

/// Removes the records that each `leave` of this store kept below DIR. Another store with the same last name has its own there. The
/// answer names what stays: what is the campaigns', which is the former text of a file of theirs or a program that changed by hand,
/// and the records of an earlier build, which name no store.
fn end_records(top: &Top, dir: &Path) -> Res<Vec<String>> {
    let entries = |dir: &Path| files::entries(dir).map(Option::unwrap_or_default);
    let me = top.path().display().to_string();
    let (mut stays, mut unknown) = (Vec::new(), 0);
    for left in entries(dir)?.into_iter().filter(|left| left.is_dir()) {
        match fs::read_to_string(left.join(OWNER)) {
            Ok(of) if of == me => {}
            Ok(_) => continue,
            Err(_) => {
                unknown += usize::from(RECORDS.iter().any(|name| left.join(name).exists()));
                continue;
            }
        }
        for name in RECORDS.iter().chain([&OWNER]) {
            files::remove(&left.join(name))?;
        }
        // A directory with something else in it stays.
        if fs::remove_dir(&left).is_err() {
            stays.extend(entries(&left)?);
        }
    }
    let _ = fs::remove_dir(dir);
    let stays: Vec<_> = stays
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    let mut said = Vec::new();
    said.extend((!stays.is_empty()).then(|| {
        format!(
            "the campaigns' own files from ahead of the kit stay in {}. The store reads them no more, so move or delete them \
             as you like",
            stays.join(" and in ")
        )
    }));
    said.extend((unknown > 0).then(|| {
        format!(
            "{unknown} records of a build before 0.3.12 stay in {}. They do not say which store they are of, so delete them by \
             hand where no other store on this host needs them",
            dir.display()
        )
    }));
    Ok(said)
}

/// `Left` reports retained releases, subscription metadata errors, and cleanup errors for unrecorded stores.
#[derive(Default)]
pub struct Left {
    pub kept: BTreeMap<String, String>,
    pub unseen: BTreeMap<String, String>,
    pub faults: Vec<String>,
}

/// The stores that a join left behind while a job ran from them, with what keeps each release. LINKED
/// is the time for a join that had links.
pub fn retired(top: &Top, linked: Keep) -> Res<Left> {
    let mut all = Left::default();
    for (campaign, kit) in top.unrecorded()? {
        let subscription = top.subscription(&campaign, &kit);
        match subscription.metadata() {
            Ok(seen) if seen.is_dir() => continue,
            Err(why) if !matches!(why.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                let why = format!("{}: {why}", subscription.display());
                all.unseen.insert(format!("{campaign}/{kit}"), why);
                continue;
            }
            _ => {}
        }
        match retire(top, &campaign, &kit, linked) {
            Ok(left) => {
                let left = left.into_iter();
                let left = left.map(|(tree, why)| (format!("{campaign}/{kit} {tree}"), why));
                all.kept.extend(left);
            }
            Err(why) => all.faults.push(why),
        }
    }
    Ok(all)
}

fn numbers(version: &str) -> [u64; 3] {
    let mut parts = version.trim().split('.');
    [(); 3].map(|()| parts.next().and_then(|n| n.parse().ok()).unwrap_or(0))
}

/// A successful `program version` yields three numbers from stdout; missing or invalid components count as zero. A
/// command error or unsuccessful exit yields `None`.
pub fn version(program: &Path) -> Option<[u64; 3]> {
    let mut asked = Command::new(program);
    let out = asked.arg("version").stdin(Stdio::null()).output().ok()?;
    let said = String::from_utf8_lossy(&out.stdout);
    out.status.success().then(|| numbers(&said))
}

/// `blind` returns `Ok(true)` when the installed program’s `serial` command exits with status 1 and `head::read` returns
/// `Ok(Some(_))` for the same channel.
fn blind(top: &Top, config: &Config) -> Res<bool> {
    let file = top.scratch().join("channel.json");
    files::save(&file, &config.channel)?;
    let mut asked = Command::new(top.program());
    let asked = asked.arg("serial").arg(&file).stdin(Stdio::null()).output();
    let fails = asked.is_ok_and(|out| out.status.code() == Some(1));
    let read = head::read(&config.channel, &top.scratch());
    Ok(fails && read.is_ok_and(|head| head.is_some()))
}

/// Lays the store of this host, or renews one that stands, and enrolls each campaign of JOINS. It
/// ends with the timer running.
pub fn setup(
    top: &Top,
    mut config: Config,
    name: Option<String>,
    joins: &[&str],
) -> Res<Vec<String>> {
    config.channel.check()?;
    // A directory with other contents is someone's own, and it gets no lock file either. Another setup at
    // work makes its lock first, so what it has laid by then is judged behind that lock.
    let others = || {
        let Ok(all) = fs::read_dir(top.path()) else {
            return (Vec::new(), false);
        };
        let (read, failed): (Vec<_>, Vec<_>) = all.partition(Result::is_ok);
        let names = read.into_iter().flatten().map(|e| e.file_name());
        let names = names.map(|name| name.to_string_lossy().into_owned());
        let names: Vec<_> = names.filter(|name| name != "pass.lock").collect();
        (names, failed.is_empty())
    };
    let foreign = |name: String| {
        Err(format!(
            "{}: it is no store and holds {name}; name another place",
            top.path().display()
        ))
    };
    if let Some(name) = others().0.into_iter().next() {
        if !top.at("pass.lock").exists() && !top.at("config.json").exists() {
            return foreign(name);
        }
    }
    files::directory(top.path())?;
    let _turn = top.turn()?;
    let standing: Option<Config> = files::optional(&top.at("config.json"))?;
    let last = standing.as_ref().map(|config| config.host.clone());
    if let Some(name) = name.or(last) {
        config.host = name;
    }
    let config = &config;
    let (cut, (others, listed)) = (unfinished(top)?, others());
    let mark = cut || standing.is_none() && listed;
    let copy = |name: &str| files::is_unfinished_copy(&top.at(name), UNFINISHED);
    let other = others.into_iter().find(|name| !copy(name));
    if let (None, false, Some(name)) = (&standing, cut, other) {
        return foreign(name);
    }
    if let Some(stands) = standing {
        let (now, next) = (stands.channel.source, &config.channel.source);
        if now != *next {
            return Err(format!(
                "the store that stands takes its releases from {now}, and {next} has numbers of its own; remove it first"
            ));
        }
        if stands.units != config.units {
            return Err(
                "the store that stands has the other choice on units; remove it first".into(),
            );
        }
    }
    if let Some(name) = units::strange(top)?.filter(|_| config.units) {
        return Err(format!(
            "{name}: a unit of this name stands and is not the store's"
        ));
    }
    if mark {
        let owner = fs::Permissions::from_mode(0o700);
        fs::set_permissions(top.path(), owner).at(top.path().display())?;
        if cut {
            empty(top)?;
        }
        files::save(&top.at(UNFINISHED), config)?;
    }
    for name in ["store", "joins", "bin", "checks", "lays"] {
        files::directory(&top.at(name))?;
    }
    top.sweep()?;
    // An agent of a campaign may not change what other jobs start.
    for name in ["", "store"] {
        let path = top.at(name);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).at(path.display())?;
    }

    if !mark {
        files::save(&top.at("config.json"), config)?;
    }
    let stands = version(&top.program());
    let later = Some(numbers(VERSION)) > stands;
    if stands.is_none() || (later && blind(top, config)?) {
        let me = fs::read("/proc/self/exe").at("the running program")?;
        let first = top.at("bin").join("kit-store-first");
        files::write(&first, &me, 0o700)?;
        files::link(&first, &top.program())?;
    }
    if mark {
        files::rename(&top.at(UNFINISHED), &top.at("config.json"))?;
    }
    enroll_self(top)?;
    if config.units {
        units::lay(top, &top.program())?;
        systemctl(&["enable", &format!("{}.timer", top.unit())])?;
        // A second start of an active timer keeps its schedule.
        systemctl(&["start", &format!("{}.timer", top.unit())])?;
    }
    let mut enrolled = Vec::new();
    for file in joins {
        let joined = join(top, Path::new(file)).map_err(|why| match enrolled.len() {
            0 => format!("{why}. The store stands with no campaign of this call"),
            _ => format!("{why}. Enrolled ahead of it: {}", enrolled.join(", ")),
        })?;
        enrolled.push(format!("{}/{}", joined.campaign, joined.kit));
    }
    Ok(enrolled)
}

fn examination(top: &Top) -> String {
    format!(
        "#!/bin/sh\np=\"$TREE/bin/kit-store-$(uname -m)\"\n\"$p\" self-test \"$PWD/made\" || exit\n\
         {program} self-test \"$PWD/tried\" \"$p\" || [ $? = 2 ] || exit 1\n\
         now=$({program} records {top})\nnew=$(\"$p\" records {top}) || exit\n\
         [ \"$now\" = \"$new\" ] || {{ echo \"it reads this host's records as: $new\"; \
         echo \"and the program in use as: $now\"; exit 1; }}\n",
        program = top.program().display(),
        top = top.path().display()
    )
}

pub fn renew_own(top: &Top, config: &Config) -> Res<()> {
    let stands = top.checks(HOST, SELF).join("own/self-test");
    if fs::read_to_string(stands).ok() != Some(examination(top)) {
        enroll_self(top)?;
    }
    match config.units {
        true => units::renew(top, true),
        false => Ok(()),
    }
}

fn enroll_self(top: &Top) -> Res<()> {
    let staged = top.scratch().join("own");
    files::remove(&staged)?;
    files::directory(&staged)?;
    let test = examination(top);
    files::write(&staged.join("self-test.sh"), test.as_bytes(), 0o700)?;
    let own = serde_json::json!({"campaign": HOST, "kit": SELF, "contract": "v1",
        "checks": {"self-test": "self-test.sh"}});
    files::save(&staged.join("join.json"), &own)?;
    join(top, &staged.join("join.json"))?;
    files::remove(&staged)
}

// A host may write its own report and no more, so this one takes the place of the last.
fn part(top: &Top, config: &Config) -> Res<()> {
    let now = rfc3339(SystemTime::now());
    let file = top.at("tmp").join("removed.json");
    files::directory(&top.at("tmp"))?;
    let report = serde_json::json!({"host": config.host, "at": now, "removed": now});
    files::save(&file, &report)?;
    config.channel.report(&config.host, &file)
}

/// Removes the store. Every campaign starts its own programs again ahead of the first deletion.
/// A release that a job still runs from keeps the directory, and the same call later ends it. The answer is what the call
/// did and left, and what holds it up.
pub fn remove(top: &Top) -> Res<(Vec<String>, Option<String>)> {
    if unfinished(top)? {
        let _turn = top.turn()?;
        if unfinished(top)? {
            return Ok((vec![delete(top)?], None));
        }
    }
    let config = top.config()?;
    if config.units {
        let name = top.unit();
        let dir = unit_directory()?;
        if dir.join(format!("{name}.timer")).exists() {
            systemctl(&["disable", "--now", &format!("{name}.timer")])?;
        }
        if dir.join(format!("{name}.service")).exists() {
            systemctl(&["stop", &format!("{name}.service")])?;
        }
    }
    let _turn = top.turn()?;
    let mut said = Vec::new();
    // The trees of the store's own releases go ahead of its directory, so a later call starts from this copy.
    let first = top.at("bin").join("kit-store-first");
    if !fs::read_link(top.program()).is_ok_and(|to| to == first) {
        let me = fs::read("/proc/self/exe").at("the running program")?;
        files::write(&first, &me, 0o700)?;
        files::link(&first, &top.program())?;
    }
    // One campaign that cannot leave holds back no other.
    let (joins, mut faults) = top.joins()?;
    faults.extend(top.lost()?);
    let own = |join: &Join| (&*join.campaign, &*join.kit) == (HOST, SELF);
    let mut joins: Vec<_> = joins.iter().flat_map(|laid| &laid.join).collect();
    // A store that stays needs its own join.
    joins.sort_by_key(|join| own(join));
    for join in joins {
        if own(join) && !faults.is_empty() {
            break;
        }
        match leave(top, &join.campaign, &join.kit) {
            Ok(lines) => said.extend(lines),
            Err(why) => faults.push(format!("{}/{}: {why}", join.campaign, join.kit)),
        }
    }
    if !faults.is_empty() {
        let faults = faults.join("; ");
        let why = format!("the store stays, since a campaign could not leave: {faults}");
        return Ok((said, Some(why)));
    }
    if config.units {
        let dir = unit_directory()?;
        for name in units::names(top) {
            files::remove(&dir.join(name))?;
        }
        systemctl(&["daemon-reload"])?;
    }
    // No pass follows, so the host's last report says that. A channel that does not answer keeps no store.
    if let Err(why) = part(top, &config) {
        said.push(format!(
            "its report stays in the channel, where `forget` takes it out: {why}"
        ));
    }
    let left = match retired(top, NOTHING) {
        Err(why) => return Ok((said, Some(why))),
        Ok(left) => left,
    };
    let kept = left.kept.iter().map(|(r, why)| format!("{r}: {why}"));
    let kept = kept.collect::<Vec<_>>().join("; ");
    let unread: Vec<_> = left.unseen.into_values().chain(left.faults).collect();
    let unread = unread.join("; ");
    let place = top.path().display();
    let jobs = "A job reads its programs from there until it ends, and `remove` ends no job. Run remove again when those \
                jobs have ended";
    let why = match (unread.is_empty(), kept.is_empty()) {
        (true, true) => None,
        (true, false) => Some(format!(
            "every campaign starts its own programs again, and the directory {place} stays for now: {kept}. {jobs}"
        )),
        (false, true) => Some(format!(
            "{unread}. The directory {place} stays. Run remove again"
        )),
        (false, false) => Some(format!(
            "{unread}. The directory {place} stays, also for this: {kept}. {jobs}"
        )),
    };
    if why.is_some() {
        return Ok((said, why));
    }
    let left = top.stores().map(|all| {
        all.into_iter().find_map(|(campaign, kit)| {
            let store = top.store(&campaign, &kit);
            let seen = match store.metadata() {
                Ok(_) => "still stands".to_owned(),
                Err(why) if why.kind() == ErrorKind::NotFound => return None,
                Err(why) if why.kind() == ErrorKind::NotADirectory => return None,
                Err(why) => format!("does not read: {why}"),
            };
            Some(format!(
                "{} {seen}, so {} stays. Run remove again, behind `leave {campaign} {kit}` where {} stands",
                store.display(),
                top.path().display(),
                top.laid(&campaign, &kit).display()
            ))
        })
    });
    match left {
        Ok(None) => {}
        Ok(Some(why)) | Err(why) => return Ok((said, Some(why))),
    }
    // Ahead of the store's own directory, whose settings name this one.
    if let Some(records) = &config.archive {
        said.extend(end_records(top, records)?);
    }
    files::remove(&top.at(UNFINISHED))?;
    files::rename(&top.at("config.json"), &top.at(UNFINISHED))?;
    said.push(delete(top)?);
    Ok((said, None))
}

/// `unfinished` recognizes a store left midway through `setup` or `delete`. A recorded join disqualifies the store.
fn unfinished(top: &Top) -> Res<bool> {
    let marked = !files::stands(&top.at("config.json"))
        && top.at("pass.lock").is_file()
        && top.at(UNFINISHED).is_file()
        && files::read::<Config>(&top.at(UNFINISHED)).is_ok();
    if !marked || !files::stands(&top.at("joins")) {
        return Ok(marked);
    }
    let (joins, unread) = top.joins()?;
    Ok(unread.is_empty() && joins.iter().all(|laid| laid.join.is_none()))
}

fn empty(top: &Top) -> Res<()> {
    for name in OWN {
        if ![UNFINISHED, "pass.lock"].contains(&name) {
            files::remove(&top.at(name))?;
        }
    }
    Ok(())
}

fn delete(top: &Top) -> Res<String> {
    empty(top)?;
    if top.at("words").is_symlink() {
        files::remove(&top.at("words"))?;
    }
    top.clear();
    for name in [UNFINISHED, "pass.lock"] {
        files::remove(&top.at(name))?;
    }
    let place = top.path().display();
    let Err(why) = fs::remove_dir(top.path()) else {
        return Ok(format!("{place} is removed"));
    };
    let left = fs::read_dir(top.path()).into_iter().flatten().flatten();
    let left = left.map(|entry| entry.file_name().to_string_lossy().into_owned());
    let mut left: Vec<_> = left.collect();
    left.sort();
    Ok(match left.is_empty() {
        true => format!("the store is removed, and its directory {place} stays: {why}"),
        false => format!(
            "the store is removed, and {place} holds other files, which stay: {}",
            lay::list(&left)
        ),
    })
}
