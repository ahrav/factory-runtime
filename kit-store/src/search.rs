//! Which program of a campaign holds the sum of a file that a release changes. A campaign can name such files itself (`pins` and
//! `KIT-STORE-PINS`). Until it has, the store looks: it reads the campaign's own open programs for the first signs of each old sum.

use crate::files::Res;
use crate::modes::{self, entered_by_all, read_by_all, NAME};
use rustix::fs::{fstat, openat, statat, AtFlags, Dir, FileType, Mode, OFlags};
use rustix::io::Errno;
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::io::{ErrorKind, Read};
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// How many signs of a sum a program holds at the least. A list often has the first 12 or 16 alone.
pub const SIGNS: usize = 12;

/// The first signs of the sum of an empty file.
pub const EMPTY: &str = "e3b0c44298fc";

/// How long one look may take. A larger campaign is looked at as far as that goes, and the answer says so.
const MOST: Duration = Duration::from_secs(120);

/// A longer file is data and no program.
const LONGEST: u64 = 1024 * 1024;

/// A program that nobody has changed for so long was for a single use and is over, by what the campaigns had on 27 December 2026.
const AGE: Duration = Duration::from_secs(14 * 24 * 3600);

/// The ends of the names of programs, and of lists of sums.
const ENDS: [&str; 17] = [
    "bash", "zsh", "awk", "jq", "sh", "py", "pl", "mjs", "js", "ts", "rs", "rb", "sums", "sha256",
    "service", "toml", "timer",
];

/// Directories of other people's programs, of copies and of records. None is a program at work.
const PASSED: [&str; 14] = [
    "node_modules",
    "target",
    ".git",
    "worktrees",
    "records",
    "receipts",
    "evidence",
    "reports",
    "drafts",
    "before",
    "former",
    "old",
    "raw",
    "out",
];

/// Names that every campaign closes, whatever their mode says: those of the block `open-search`, by which each session outside a campaign
/// searches, and a few more.
const CLOSED: [&str; 40] = [
    "held",
    "custody",
    "secrets",
    "credentials",
    "holdout",
    "kit-held",
    "metrics/held",
    "var/aws",
    "var/closed",
    "var/custody",
    "var/gh",
    "var/guard",
    "var/secrets",
    ".aws",
    ".ssh",
    ".gnupg",
    ".docker",
    ".kube",
    ".env*",
    "*.env",
    ".git-credentials",
    ".htpasswd",
    ".netrc",
    ".npmrc",
    ".pgpass",
    ".pypirc",
    "*.key",
    "*.p12",
    "*.pem",
    "*.pfx",
    "credentials.json",
    "id_dsa",
    "id_ecdsa",
    "id_ecdsa_sk",
    "id_ed25519",
    "id_ed25519_sk",
    "id_rsa",
    "secrets.yaml",
    "secrets.yml",
    "token.txt",
];

/// Where the look goes, as the join names it.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Search {
    /// The directories of the campaign's own programs.
    pub places: Vec<PathBuf>,
    /// Names below them that the campaign closes and that no mode shows: a file, or a directory with all that lies in it. `*` stands for any
    /// signs of one name, and `run/held` closes each place in which the two stand one behind the other.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub closed: Vec<String>,
}

impl Search {
    pub fn check(&self) -> Res<()> {
        if let Some(place) = self.places.iter().find(|place| !place.is_absolute()) {
            return Err(format!(
                "search: {}: expected an absolute path",
                place.display()
            ));
        }
        if let Some(row) = self
            .closed
            .iter()
            .find(|row| row.trim_matches('/').is_empty())
        {
            return Err(format!(
                "search: {row:?}: expected the name of a closed file or directory"
            ));
        }
        Ok(())
    }

    /// Whether the campaign closes the entry at PATH.
    fn closes(&self, path: &Path) -> bool {
        let names: Vec<_> = path.iter().map(|name| name.to_string_lossy()).collect();
        let own = self.closed.iter().map(String::as_str);
        own.chain(CLOSED).any(|row| {
            let row: Vec<_> = row.trim_matches('/').split('/').collect();
            let last = names
                .len()
                .checked_sub(row.len())
                .map(|from| &names[from..]);
            last.is_some_and(|last| last.iter().zip(&row).all(|(name, form)| fits(form, name)))
        })
    }
}

/// Whether NAME has the form FORM, in which `*` stands for any signs.
fn fits(form: &str, name: &str) -> bool {
    match form.split_once('*') {
        None => form == name,
        Some((start, more)) => name.strip_prefix(start).is_some_and(|name| {
            let mut ends = name.char_indices().map(|(at, _)| at).chain([name.len()]);
            ends.any(|at| fits(more, &name[at..]))
        }),
    }
}

/// What one look found, and of which question. A release that waits asks the same one at each pass.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Found {
    pub sums: BTreeMap<String, String>,
    /// Where the look went. A join that is set up with other places gets a look of its own.
    pub search: Option<Search>,
    pub at: String,
    /// Each hit: the program with its line, and the file of the kit.
    pub hits: Vec<(String, String)>,
    /// The look ended ahead of the last file.
    pub cut: bool,
}

struct Look<'a> {
    /// The first signs of each old sum, with the file of the kit.
    sums: &'a BTreeMap<String, String>,
    /// The files of the kit itself. A release brings those that hold sums of each other.
    kit: &'a BTreeSet<PathBuf>,
    search: &'a Search,
    /// The place as the join names it, and without links. A closed name can stand in either.
    place: (&'a Path, PathBuf),
    until: Instant,
    now: SystemTime,
    found: Found,
    open: &'a dyn Fn(&Path) -> Option<(PathBuf, OwnedFd)>,
    /// How many directories took the place of one that was being read.
    changed: u32,
    /// The place of the join leads elsewhere by now, so it is read anew.
    again: bool,
}

/// Reads the open programs in the places of SEARCH. SUMS has the first `SIGNS` of the old sum of each file that the release changes, with
/// its path. A place that does not read, or that a directory above it closes to others, leaves the look unfinished. OPEN gives the name of a place
/// without links and the place itself, as `modes::place` does.
pub fn look(
    search: &Search,
    sums: BTreeMap<String, String>,
    kit: &BTreeSet<PathBuf>,
    now: String,
    open: impl Fn(&Path) -> Option<(PathBuf, OwnedFd)>,
) -> Found {
    let mut look = Look {
        sums: &sums,
        kit,
        search,
        place: (Path::new(""), PathBuf::new()),
        until: Instant::now() + MOST,
        now: SystemTime::now(),
        found: Found::default(),
        open: &open,
        changed: 0,
        again: false,
    };
    for place in search.places.iter().filter(|_| !sums.is_empty()) {
        loop {
            // The files of the kit are known by their place without links.
            let Some((real, named)) = open(place) else {
                look.found.cut = true;
                break;
            };
            let mut above = place.ancestors().chain(real.ancestors());
            if above.any(|dir| search.closes(dir)) {
                look.found.cut = true;
                break;
            }
            look.place = (place, real.clone());
            look.walk(&named, &real);
            if !std::mem::take(&mut look.again) {
                break;
            }
        }
    }
    let found = look.found;
    Found {
        sums,
        search: Some(search.clone()),
        at: now,
        ..found
    }
}

impl Look<'_> {
    /// Whether the campaign closes the entry at PATH, by the name of its place in the join or by its name without links.
    fn closed(&self, path: &Path) -> bool {
        let (given, real) = &self.place;
        let given = path.strip_prefix(real).map(|below| given.join(below));
        self.search.closes(path) || given.is_ok_and(|path| self.search.closes(&path))
    }

    /// Whether the name of the place in the join leads to another open directory than at the beginning.
    fn moved(&self) -> bool {
        (self.open)(self.place.0).is_some_and(|(real, _)| real != self.place.1)
    }

    /// Reads what lies in AT, the directory DIR. Each entry is named in the directory that was looked at, whatever comes to stand at its path.
    fn walk(&mut self, at: &OwnedFd, dir: &Path) {
        // What others may not list and enter stays closed, with all that lies in it. A place of the join that is closed so was not looked at.
        if !fstat(at).is_ok_and(|stat| entered_by_all(stat.st_mode)) {
            self.found.cut |= dir == self.place.1;
            return;
        }
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
        let entries = match openat(at, ".", flags, Mode::empty()).and_then(Dir::new) {
            Ok(entries) => entries,
            // One that is gone by now holds no program.
            Err(error) => {
                self.found.cut |= error != Errno::NOENT;
                return;
            }
        };
        for entry in entries {
            let (Ok(entry), false) = (entry, Instant::now() > self.until) else {
                self.found.cut = true;
                return;
            };
            let own = OsStr::from_bytes(entry.file_name().to_bytes());
            if own == "." || own == ".." {
                continue;
            }
            let (path, name) = (dir.join(own), own.to_string_lossy());
            let look = || statat(at, own, AtFlags::SYMLINK_NOFOLLOW);
            // Some file systems say no kind in the list of names.
            let kind = match entry.file_type() {
                FileType::Unknown => look().map(|stat| FileType::from_raw_mode(stat.st_mode)),
                kind => Ok(kind),
            };
            if kind == Ok(FileType::Directory) {
                if !PASSED.contains(&&*name) && !self.closed(&path) {
                    match openat(at, own, NAME | OFlags::DIRECTORY, Mode::empty()) {
                        Ok(below) => {
                            self.walk(&below, &path);
                            if self.again {
                                return;
                            }
                        }
                        Err(error) => self.found.cut |= error != Errno::NOENT,
                    }
                }
                continue;
            }
            // A place can hold millions of files, so the name decides ahead of each look at one. A name without an end can be a program.
            let end = name.rsplit_once('.').map(|(_, end)| end);
            let ends = end.is_some_and(|end| ENDS.contains(&end));
            if !ends && end.is_some() || self.closed(&path) {
                continue;
            }
            let Ok(stat) = look() else { continue };
            let mode = stat.st_mode;
            let part = Duration::from_nanos(stat.st_mtime_nsec);
            let whole = Duration::from_secs(u64::try_from(stat.st_mtime).unwrap_or_default());
            let written = SystemTime::UNIX_EPOCH + whole + part;
            let old = self.now.duration_since(written).is_ok_and(|age| age > AGE);
            let file = FileType::from_raw_mode(mode) == FileType::RegularFile;
            let short = u64::try_from(stat.st_size).is_ok_and(|size| size <= LONGEST);
            let program = file && short && (ends || mode & 0o001 != 0);
            if program && read_by_all(mode) && !old && !self.kit.contains(&path) {
                // The campaign can have moved the directory into a closed one since the look at it.
                let same = |(place, now): &(PathBuf, OwnedFd)| {
                    let id = |of: &OwnedFd| fstat(of).map(|stat| (stat.st_dev, stat.st_ino));
                    place == dir && id(now).is_ok_and(|now| id(at) == Ok(now))
                };
                // By the name that the join gives the place, so that the way to a link in it is asked too.
                let (given, real) = &self.place;
                let below = dir.strip_prefix(real).unwrap_or(Path::new(""));
                match (self.open)(&given.join(below)) {
                    Some(now) if same(&now) => self.read(at, own, &path),
                    // Another open directory has its place, or the place of the join leads elsewhere. That one is read from its beginning.
                    Some((place, now)) if self.changed < 8 => {
                        self.changed += 1;
                        if place == dir {
                            return self.walk(&now, dir);
                        }
                        self.again = true;
                        return;
                    }
                    // The new place can lack this directory.
                    None if self.changed < 8 && self.moved() => {
                        self.changed += 1;
                        self.again = true;
                        return;
                    }
                    _ => self.found.cut = true,
                }
            }
        }
    }

    fn read(&mut self, at: &OwnedFd, name: &OsStr, path: &Path) {
        let mut bytes = Vec::new();
        // The name can lead to another file by now, and one that is closed stays so.
        let shut = Cell::new(false);
        let file = modes::opened(at, name, |mode| {
            shut.set(!read_by_all(mode));
            !shut.get()
        });
        let read = match file {
            Err(_) if shut.get() => return,
            Ok(file) => file.take(LONGEST).read_to_end(&mut bytes).map(|_| ()),
            Err(error) => Err(error),
        };
        // One that is gone by now is no program. Any other that does not read can hold a sum.
        if let Err(error) = read {
            self.found.cut |= error.kind() != ErrorKind::NotFound;
            return;
        }
        if bytes.contains(&0) {
            return;
        }
        for (n, line) in bytes.split(|byte| *byte == b'\n').enumerate() {
            let hex = |byte: &u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
            let runs = line
                .split(|byte| !hex(byte))
                .filter(|run| run.len() >= SIGNS);
            for run in runs {
                let start = String::from_utf8_lossy(&run[..SIGNS]).into_owned();
                if let Some(of) = self.sums.get(&start) {
                    let hit = (format!("{}:{}", path.display(), n + 1), of.clone());
                    if self.found.hits.len() < 40 && !self.found.hits.contains(&hit) {
                        self.found.hits.push(hit);
                    }
                }
            }
        }
    }
}

impl Found {
    /// Why the release waits for these programs, or None where no one holds a sum.
    pub fn why(&self, kit: &str, release: u64) -> Option<String> {
        let mut by = BTreeMap::<&str, BTreeSet<&str>>::new();
        for (program, file) in &self.hits {
            by.entry(file).or_default().insert(program);
        }
        if by.is_empty() {
            return None;
        }
        let some = by.iter().take(5).map(|(file, programs)| {
            let programs: Vec<_> = programs.iter().take(3).copied().collect();
            format!("{file}, by {}", programs.join(" and "))
        });
        let some: Vec<_> = some.collect();
        let more = match by.len() - some.len() {
            0 => String::new(),
            more => format!("; and {more} more"),
        };
        Some(format!(
            "a program of the campaign holds the sum of a file that this release changes: {}{more}. It waits for a line `rest: {kit} \
             {release}` of the campaign in a file KIT-STORE-REST-..., or for its own list KIT-STORE-PINS.tsv, which takes the place of this look",
            some.join("; ")
        ))
    }
}

/// How long the answer of one look stands for a release that waits.
pub const STANDS: Duration = Duration::from_secs(1800);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::durable::staging;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    /// Rejects a look that opens a closed file, one that takes the kit's own list for a program of the campaign, and one that misses a sum
    /// which a program has in a short form.
    #[test]
    fn a_look_finds_the_open_programs_of_the_campaign_alone() {
        let base = std::env::temp_dir().canonicalize().unwrap();
        let root = staging(&base.join("search")).unwrap();
        fs::create_dir_all(&root).unwrap();
        let sum = "7292e232fe11ed09589d9f60ba2e2e3ab7be3f74179d1cd950e44077b44f85be";
        let lay = |name: &str, text: &str, mode: u32| {
            let path = root.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
            path
        };
        let own = lay("kit/list.sums", sum, 0o644);
        lay(
            "tools/order.sh",
            &format!("a\n[ {} = $now ]\n", &sum[..16]),
            0o644,
        );
        lay("tools/set", &format!("x={sum}\n"), 0o755);
        lay("tools/notes.md", sum, 0o644);
        lay("tools/shut.sh", sum, 0o640);
        lay("held/one.sh", sum, 0o644);
        lay("tools/pins.env", sum, 0o755);
        lay("tools/.env-prod.sh", sum, 0o755);
        lay("tools/.envs/prod.sh", sum, 0o755);
        fs::set_permissions(root.join("tools/.envs"), fs::Permissions::from_mode(0o755)).unwrap();
        // The names that `open-search` closes below a place that a link leads to.
        lay("run/gh/hosts.sh", sum, 0o644);
        fs::set_permissions(root.join("run/gh"), fs::Permissions::from_mode(0o755)).unwrap();
        lay("run/harness/avif/check.py", sum, 0o644);
        lay("run/shut-7/a.sh", sum, 0o644);
        lay("node_modules/one.js", sum, 0o644);
        lay("tools/short.sh", &sum[..10], 0o644);
        lay("tools/part.sh", &sum[2..40], 0o644);
        lay("private/one.sh", sum, 0o644);
        let old = lay("tools/old.sh", sum, 0o644);
        let long_ago = SystemTime::now() - 2 * AGE;
        fs::File::options()
            .append(true)
            .open(old)
            .unwrap()
            .set_modified(long_ago)
            .unwrap();
        for dir in [
            "",
            "tools",
            "kit",
            "run",
            "run/harness",
            "run/harness/avif",
            "run/shut-7",
            "held",
        ] {
            fs::set_permissions(root.join(dir), fs::Permissions::from_mode(0o755)).unwrap();
        }
        fs::set_permissions(root.join("private"), fs::Permissions::from_mode(0o700)).unwrap();
        let sums = BTreeMap::from([(sum[..SIGNS].to_owned(), "lander.py".to_owned())]);
        let kit = BTreeSet::from([own]);
        let search = Search {
            places: vec![root.clone()],
            closed: ["harness/*/check.py", "run/shut-*/", "run/gh"]
                .map(str::to_owned)
                .to_vec(),
        };
        search.check().unwrap();
        // The directory of this test stands for the home of a login.
        let homes = [root.clone()];
        let open = |place: &Path| {
            let real = modes::within(place, &homes).ok()??;
            match modes::look(&homes[0], &real) {
                modes::Stands::There(named) => Some((real, named)),
                _ => None,
            }
        };
        let found = look(&search, sums.clone(), &kit, String::new(), open);
        let mut hits: Vec<_> = found.hits.iter().map(|(at, _)| at.as_str()).collect();
        hits.sort_unstable();
        let at = |name: &str| root.join(name).display().to_string();
        assert_eq!(hits, [at("tools/order.sh:2"), at("tools/set:1")]);
        assert!(!found.cut);
        let why = found.why("tod", 3).unwrap();
        assert!(
            why.contains("lander.py, by ") && why.contains("`rest: tod 3`"),
            "{why}"
        );
        let gone = Search {
            places: vec![root.join("absent")],
            closed: Vec::new(),
        };
        fs::create_dir(root.join("private/in")).unwrap();
        let wide = fs::Permissions::from_mode(0o755);
        fs::set_permissions(root.join("private/in"), wide).unwrap();
        let names = ["held", "tools/set", "private", "private/in"];
        let [shut, file, private, below] = names.map(|place| Search {
            places: vec![root.join(place)],
            closed: Vec::new(),
        });
        for place in [gone, shut, file, private, below] {
            let found = look(&place, sums.clone(), &kit, String::new(), open);
            assert!(found.cut && found.hits.is_empty(), "{place:?}");
        }
        // A program that its mode opens and that does not read.
        lay("odd/tool.sh", sum, 0o004);
        fs::set_permissions(root.join("odd"), fs::Permissions::from_mode(0o755)).unwrap();
        let odd = Search {
            places: vec![root.join("odd")],
            closed: Vec::new(),
        };
        assert!(look(&odd, sums.clone(), &kit, String::new(), open).cut);
        // The place itself can be the first part of a closed name, by the name that the join gives it or by the one behind a link.
        let link = root.join("var");
        std::os::unix::fs::symlink(root.join("run"), &link).unwrap();
        for (place, closed) in [
            ("run", "run/shut-*"),
            ("var", "run/shut-*"),
            ("var", "var/shut-*"),
        ] {
            let own = [
                closed,
                "harness/*/check.py",
                if place == "run" { "run/gh" } else { "none" },
            ];
            let search = Search {
                places: vec![root.join(place)],
                closed: own.map(str::to_owned).to_vec(),
            };
            let found = look(&search, sums.clone(), &kit, String::new(), open);
            assert!(
                !found.cut && found.hits.is_empty(),
                "{place}, {closed}: {found:?}"
            );
        }
        // The campaign leads the link elsewhere during the look. What it leads to now is read, and the look is whole. The new place can lack the
        // directory that was being read.
        lay("next/tool.sh", sum, 0o644);
        lay("deep/in/tool.sh", sum, 0o644);
        for dir in ["next", "deep", "deep/in"] {
            fs::set_permissions(root.join(dir), fs::Permissions::from_mode(0o755)).unwrap();
        }
        for former in ["tools", "deep"] {
            let (moved, asked) = (root.join(format!("moved-{former}")), Cell::new(0));
            std::os::unix::fs::symlink(root.join(former), &moved).unwrap();
            let turning = |place: &Path| {
                asked.set(asked.get() + 1);
                if asked.get() == 2 {
                    fs::remove_file(&moved).unwrap();
                    std::os::unix::fs::symlink(root.join("next"), &moved).unwrap();
                }
                open(place)
            };
            let search = Search {
                places: vec![moved.clone()],
                closed: Vec::new(),
            };
            let found = look(&search, sums.clone(), &kit, String::new(), turning);
            assert!(!found.cut && asked.get() > 2, "{former}: {found:?}");
            assert_eq!(found.hits[0].0, at("next/tool.sh:1"));
        }
        fs::remove_dir_all(root).unwrap();
    }
}
