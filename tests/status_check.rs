//! The reader's check of a pinned release, `release/status.sh`, run on repositories that each case
//! makes: the status it ends at and its line `result:`, for a release that the table states as
//! current and for each fault that `docs/RELEASING.md` names under "The status"; and the
//! maintainers' check of a change of the table, `release/withdrawals.sh`. Each expected
//! line is written by hand from the rules there and from the instants and committers that the case
//! gives its commits. Every check runs under `sh` and under each shell of another family that
//! stands on the `PATH`.

mod common;

use common::{tree, TempDir};
use std::fs;
use std::path::Path;
use std::process::Command;

const NAMES: &str = "version\tcommit\tsubject\tstate\tissues";
const RECORDS: &str = "kind\tversion\tcommit\tplatform\trecord";
/// The shells the check runs under, each with the arguments that make it read `sh`'s language.
const SHELLS: [(&str, &[&str]); 5] = [
    ("sh", &[]),
    ("zsh", &["--emulate", "sh"]),
    ("ksh", &[]),
    ("dash", &[]),
    ("busybox", &["sh"]),
];
/// A committer and an instant, for a commit that no case tells from another by its name and date.
const ANYONE: (&str, &str) = ("Anyone", "2026-12-05T09:00:00Z");
/// The author of every commit and its instant: neither is a committer's, and no line prints them.
const AUTHOR: (&str, &str) = ("Wren Writer", "2026-11-30T12:00:00Z");

/// `program` in `dir` with an environment of the `PATH` and of git's two configuration variables
/// alone, so that no setting of the caller, of its user or of the system reaches a case.
fn command(program: &str, dir: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .current_dir(dir)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").expect("a PATH stands"))
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null");
    command
}

/// A repository with one release, 0.1.0: an annotated tag at its first commit, the pin; and at
/// `refs/remotes/origin/main` a merge that landed the record of local checks, made at the pin on
/// Linux aarch64, and behind it the status table with the release's row, `current`.
struct World {
    dir: TempDir,
    pin: String,
}

impl World {
    fn new() -> Self {
        let mut world = World {
            dir: TempDir::new(),
            pin: String::new(),
        };
        world.git(ANYONE, &["init", "-q"]);
        world.git(ANYONE, &["symbolic-ref", "HEAD", "refs/heads/main"]);
        world.write("README.md", "The release.\n");
        world.pin = world.land(("Ada Author", "2026-12-01T23:30:05-05:00"));
        world.git(ANYONE, &["tag", "-a", "v0.1.0", "-m", "v0.1.0"]);
        world.git(ANYONE, &["checkout", "-q", "-b", "record"]);
        world.record("local checks", &world.pin);
        world.write("release/evidence/v0.1.0/checks.md", "A record.\n");
        world.land(("Bea Branch", "2026-12-02T08:00:00Z"));
        world.git(ANYONE, &["checkout", "-q", "main"]);
        let merge = ["merge", "-q", "--no-ff", "-m", "The record", "record"];
        world.git(("Lin Lander", "2026-12-03T01:15:00+02:00"), &merge);
        world.table(&[world.release("current", "-")], ANYONE);
        world
    }

    /// Runs git in the repository as one committer at one instant and returns what it printed.
    fn git(&self, (name, at): (&str, &str), arguments: &[&str]) -> String {
        let output = command("git", self.dir.path())
            .args(arguments)
            .env("GIT_AUTHOR_NAME", AUTHOR.0)
            .env("GIT_AUTHOR_EMAIL", "someone@example.invalid")
            .env("GIT_AUTHOR_DATE", AUTHOR.1)
            .env("GIT_COMMITTER_NAME", name)
            .env("GIT_COMMITTER_EMAIL", "someone@example.invalid")
            .env("GIT_COMMITTER_DATE", at)
            .output()
            .expect("git, a prerequisite in the README, runs");
        assert!(output.status.success(), "git {arguments:?}: {output:?}");
        let text = String::from_utf8(output.stdout).expect("git prints UTF-8");
        text.trim().to_owned()
    }

    fn write(&self, file: &str, text: &str) {
        let file = self.dir.path().join(file);
        fs::create_dir_all(file.parent().expect("a file has a directory")).expect("it is made");
        fs::write(file, text).expect("the file is written");
    }

    /// Commits the working tree, moves `refs/remotes/origin/main` to the commit and returns its id.
    fn land(&self, by: (&str, &str)) -> String {
        self.git(by, &["add", "-A"]);
        self.git(by, &["commit", "-q", "-m", "A change"]);
        self.git(by, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
        self.git(by, &["rev-parse", "HEAD"])
    }

    /// The release's row with its state and issues.
    fn release(&self, state: &str, issues: &str) -> String {
        format!("0.1.0\t{}\trelease\t{state}\t{issues}", self.pin)
    }

    /// Lands the status table of `rows` and returns the landing's id.
    fn table(&self, rows: &[String], by: (&str, &str)) -> String {
        self.write(
            "release/status.tsv",
            &format!("{NAMES}\n{}\n", rows.join("\n")),
        );
        self.land(by)
    }

    /// Each new world creates `checks.md` as the record for `local checks`.
    fn record(&self, kind: &str, commit: &str) {
        let row = format!("{kind}\t0.1.0\t{commit}\tLinux aarch64\tchecks.md");
        let text = format!("{RECORDS}\n{row}\n");
        self.write("release/evidence/v0.1.0/records.tsv", &text);
    }

    /// Takes HEAD for the pin: the tag and the release's row, which lands, name it.
    fn release_head(&mut self) {
        self.pin = self.git(ANYONE, &["rev-parse", "HEAD"]);
        self.git(ANYONE, &["tag", "-f", "-a", "v0.1.0", "-m", "v0.1.0"]);
        self.table(&[self.release("current", "-")], ANYONE);
    }

    /// Removes the object that `name` names from the repository, which holds each in its own file.
    fn lose(&self, name: &str) {
        let id = self.git(ANYONE, &["rev-parse", name]);
        let object = format!(".git/objects/{}/{}", &id[..2], &id[2..]);
        fs::remove_file(self.dir.path().join(object)).expect("the object is removed");
    }

    /// Has the store give the bytes of the object `other` under the id `named`: by its file, or,
    /// where `packed`, by its place in the index of the one pack that then holds each object. The
    /// index names 256 counts behind 8 bytes, and then each id in 20 bytes, each sum in 4 and each
    /// object's place in the pack in 4.
    fn plant(&self, named: &str, other: &str, packed: bool) {
        let store = self.dir.path().join(".git/objects");
        let (file, bytes) = if packed {
            self.git(ANYONE, &["repack", "-a", "-d", "-q"]);
            let packs = fs::read_dir(store.join("pack")).expect("the packs list");
            let mut files = packs.map(|entry| entry.expect("a pack's file").path());
            let index = files.find(|file| file.extension().is_some_and(|end| end == "idx"));
            let index = index.expect("the pack has its index");
            let mut bytes = fs::read(&index).expect("the index reads");
            let listed = self.git(
                ANYONE,
                &["cat-file", "--batch-check", "--batch-all-objects"],
            );
            let ids: Vec<&str> = listed.lines().map(|line| &line[..40]).collect();
            let place = |id| {
                let at = ids.iter().position(|listed| *listed == id);
                8 + 256 * 4 + ids.len() * (20 + 4) + at.expect("the pack holds it") * 4
            };
            let from = place(other);
            bytes.copy_within(from..from + 4, place(named));
            (index, bytes)
        } else {
            let file = |id: &str| store.join(&id[..2]).join(&id[2..]);
            (
                file(named),
                fs::read(file(other)).expect("the object reads"),
            )
        };
        fs::remove_file(&file).expect("git's own file is removed");
        fs::write(file, bytes).expect("the planted one is written");
    }

    /// [`World::script`] of the reader's check.
    fn runs(&self, dir: &str, arguments: &[&str], status: i32) -> Vec<(String, String)> {
        self.script("release/status.sh", dir, arguments, status)
    }

    /// Runs `script` of the tree under test with `arguments` in `dir` of the repository, under
    /// each shell, holds each run to `status`, and returns what each printed on its two streams.
    /// The caller's zone is nine hours ahead of UTC, and no instant of the check follows it. The
    /// caller also has git read each path by each of three other rules, and no path follows one.
    /// It names an empty file for `git config` to read alone, and the check still reads the clone's
    /// own configuration.
    /// It exports the names that the two scripts give a file's text or a part of it, and no program
    /// is handed that: the system bounds one string of an environment below the bound of a file. In
    /// one run of three the shell exports each name that the script sets as well.
    /// A run that has not ended at 60 seconds, as one that waits at a FIFO, ends at 124.
    fn script(
        &self,
        script: &str,
        dir: &str,
        arguments: &[&str],
        status: i32,
    ) -> Vec<(String, String)> {
        let dirs = std::env::var_os("PATH").expect("a PATH stands");
        let stands = |name: &str| std::env::split_paths(&dirs).any(|dir| dir.join(name).is_file());
        let shells = SHELLS.iter().filter(|(shell, _)| stands(shell));
        let paths = ["LITERAL", "GLOB", "ICASE"];
        let names = "text main table records record found failures issues limits state skip file \
                     stated_commit made_at made_on stated_failure";
        let mut printed = Vec::new();
        for ((shell, options), path) in shells.flat_map(|shell| paths.map(|path| (shell, path))) {
            println!("under {shell}, {path}: {arguments:?}");
            let output = command("timeout", &self.dir.path().join(dir))
                .env("TZ", "JST-9")
                .env("GIT_CONFIG", "/dev/null")
                .envs(names.split(' ').map(|name| (name, "exported")))
                .env(format!("GIT_{path}_PATHSPECS"), "1")
                .args(["-k", "1", "60", shell])
                .args(*options)
                .args((path == "ICASE").then_some("-a"))
                .arg(tree().join(script))
                .args(arguments)
                .output()
                .expect("the shell runs");
            assert_eq!(
                output.status.code(),
                Some(status),
                "{shell} {arguments:?}: {output:?}"
            );
            let text = |bytes| String::from_utf8(bytes).expect("the check prints UTF-8");
            printed.push((text(output.stdout), text(output.stderr)));
        }
        assert!(!printed.is_empty(), "no shell stands on the PATH");
        printed
    }

    /// Lands `main` as the table at `refs/remotes/origin/main`, and `head` as the one at a commit
    /// above it, HEAD.
    fn sides(&self, main: &str, head: &str) {
        self.write("release/status.tsv", main);
        let fetched = self.land(ANYONE);
        self.write("release/status.tsv", head);
        self.land(ANYONE);
        let fetch = ["update-ref", "refs/remotes/origin/main", &fetched];
        self.git(ANYONE, &fetch);
    }

    /// Holds the maintainers' check to status 2, no row and the one line `said` of the table at `side`.
    fn compares_none(&self, side: &str, said: &str) {
        let due = format!("withdrawals.sh: at {side}: {said}\n");
        for printed in self.script("release/withdrawals.sh", "release", &[], 2) {
            assert_eq!(printed, (String::new(), due.clone()), "{side}");
        }
    }

    /// [`World::doubled`] of the reader's check of the pin and its local checks at `view`.
    fn answering(&self, view: &str, double: [&str; 3]) -> (Option<i32>, String, String) {
        let call = ["--ref", view, "0.1.0", &self.pin, "local checks"];
        self.doubled("release/status.sh", &call, double)
    }

    /// Runs `script` of the tree under test with `arguments` under `sh`, with a program
    /// ahead of the host's that runs its answer at each call whose words hold what is asked and is the
    /// host's for each other, where `double` is the three. Returns its status and its two streams.
    fn doubled(
        &self,
        script: &str,
        arguments: &[&str],
        double: [&str; 3],
    ) -> (Option<i32>, String, String) {
        use std::os::unix::fs::PermissionsExt;
        let [program, asked, answer] = double;
        let programs = TempDir::new();
        let file = programs.path().join(program);
        let text = format!(
            "#!/bin/sh\nPATH=${{PATH#*:}}\ncase $* in *'{asked}'*) {answer} ;; esac\n\
             exec {program} \"$@\"\n"
        );
        fs::write(&file, text).expect("the program is written");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).expect("it may run");
        let dirs = std::env::var("PATH").expect("a PATH stands");
        let output = command("sh", self.dir.path())
            .env("PATH", format!("{}:{dirs}", programs.path().display()))
            .arg(tree().join(script))
            .args(arguments)
            .output()
            .expect("the shell runs");
        let text = |bytes| String::from_utf8(bytes).expect("the check prints UTF-8");
        let (printed, said) = (text(output.stdout), text(output.stderr));
        (output.status.code(), printed, said)
    }

    /// Holds the check's status and its last line for the pin and `kinds`, nothing on its standard
    /// error and the repository's directory unchanged, where `case` names what the case planted.
    /// The last line names the word of each line `fault:` once, in the order of their first print,
    /// and `current` where none is. The check runs in the directory of the release's records.
    fn holds(&self, case: &str, options: &[&str], kinds: &[&str], status: i32, result: &str) {
        println!("{case}");
        let arguments = [options, &["0.1.0", &self.pin], kinds].concat();
        for (output, errors) in self.runs("release/evidence/v0.1.0", &arguments, status) {
            assert_eq!(output.lines().last(), Some(result), "{case}: {output}");
            let mut words: Vec<&str> = Vec::new();
            for fault in output
                .lines()
                .filter_map(|line| line.strip_prefix("fault: "))
            {
                let word = fault.split(':').next().unwrap_or(fault);
                if !words.contains(&word) {
                    words.push(word);
                }
            }
            if words.is_empty() {
                words.push("current");
            }
            let begins = format!("result: {}. ", words.join(" "));
            assert!(result.starts_with(&begins), "{case}: {output}");
            assert_eq!(errors, "", "{case}");
        }
        let changed = self.git(ANYONE, &["status", "--porcelain"]);
        assert_eq!(changed, "", "{case}: the check changes nothing");
    }

    /// The last line of a check that found no fault.
    fn current(&self) -> String {
        format!(
            "result: current. The project has not withdrawn v0.1.0 at {}, as this view shows it. \
             It grants no use.",
            self.pin
        )
    }
}

/// By hand: 23:30:05 on 1 December five hours behind UTC is 04:30:05 on 2 December, 01:15 on
/// 3 December two hours ahead of it is 23:15 on 2 December, 12:00 on 4 December nine hours ahead
/// of it is 03:00 on that day, and 22:00 on 31 December three hours behind it is 01:00 on
/// 1 January. The record of local checks landed by the merge, whose committer is not its
/// commit's; the record of recovery, made on another platform, landed later with its row, which
/// changed the table of records and not the first record's landing. The check reads the view
/// from a directory below the repository's top.
#[test]
fn a_current_release_prints_each_line_whole() {
    let world = World::new();
    let pin = &world.pin;
    let records = format!(
        "{RECORDS}\nlocal checks\t0.1.0\t{pin}\tLinux aarch64\tchecks.md\n\
         recovery\t0.1.0\t{pin}\tLinux x86_64\trecovery.md\n"
    );
    world.write("release/evidence/v0.1.0/records.tsv", &records);
    world.write("release/evidence/v0.1.0/recovery.md", "A record.\n");
    world.land(("Rae Recorder", "2026-12-04T12:00:00+09:00"));
    let limits = [world.release("current", "issue 7, issue 12")];
    world.table(&limits, ("Tess Table", "2026-12-31T22:00:00-03:00"));
    world.write("docs/later.md", "A later change.\n");
    let view = world.land(ANYONE);
    let due = format!(
        "view: {view}, the commit at refs/remotes/origin/main, committed 2026-12-05T09:00:00Z by \
         Anyone\n\
         release: the tag v0.1.0 names the pinned commit {pin}\n\
         status: current; its limits stand in issue 7, issue 12; the table last changed \
         2027-01-01T01:00:00Z by Tess Table\n\
         local checks: release/evidence/v0.1.0/checks.md, on Linux aarch64; by the dates its \
         commits state, its run is no older than its commit, 2026-12-02T04:30:05Z by Ada Author, \
         and no younger than its landing, \
         2026-12-02T23:15:00Z by Lin Lander\n\
         recovery: release/evidence/v0.1.0/recovery.md, on Linux x86_64; by the dates its \
         commits state, its run is no older than its commit, 2026-12-02T04:30:05Z by Ada Author, \
         and no younger than its landing, \
         2026-12-04T03:00:00Z by Rae Recorder\n\
         {}\n",
        world.current()
    );
    let kinds = ["0.1.0", pin, "local checks", "recovery"];
    for (output, _) in world.runs("docs", &kinds, 0) {
        assert_eq!(output, due);
    }
    // The reader's platform is held to the record of each kind: one was made on each of the two.
    let mismatched = "result: mismatched. It grants no use.";
    for platform in ["Linux aarch64", "Linux x86_64"] {
        let target = ["--platform", platform];
        world.holds(platform, &target, &kinds[2..], 1, mismatched);
    }
}

/// A release whose row names no issue. The view is the commit at another ref, and no `main` as
/// fetched stands in the clone.
#[test]
fn a_view_of_another_ref_prints_each_line_whole() {
    let world = World::new();
    let (view, pin) = (world.git(ANYONE, &["rev-parse", "HEAD"]), &world.pin);
    let (topic, main) = ("refs/remotes/origin/topic", "refs/remotes/origin/main");
    world.git(ANYONE, &["update-ref", topic, &view]);
    world.git(ANYONE, &["update-ref", "-d", main]);
    let due = format!(
        "view: {view}, the commit at {topic}, committed 2026-12-05T09:00:00Z by Anyone\n\
         release: the tag v0.1.0 names the pinned commit {pin}\n\
         status: current; the table last changed 2026-12-05T09:00:00Z by Anyone\n\
         local checks: release/evidence/v0.1.0/checks.md, on Linux aarch64; by the dates its \
         commits state, its run is no older than its commit, 2026-12-02T04:30:05Z by Ada Author, \
         and no younger than its landing, \
         2026-12-02T23:15:00Z by Lin Lander\n\
         {}\n",
        world.current()
    );
    let call = ["--ref", topic, "0.1.0", pin, "local checks"];
    for (output, _) in world.runs("", &call, 0) {
        assert_eq!(output, due);
    }
    // Git would take a tag that ends in the full name of the `main` that does not stand.
    world.git(ANYONE, &["tag", main]);
    world.runs("", &call[2..], 2);
}

/// The record's landing states an instant ahead of the one that the commit its row names states,
/// 04:30:05 on 2 December by hand: the line gives no window and the result stays `current`. A
/// landing at that same instant, by a committer whose name sorts ahead of the other's, gives one.
#[test]
fn a_landing_dated_ahead_of_its_records_commit_prints_no_window() {
    let world = World::new();
    let begins = "local checks: release/evidence/v0.1.0/checks.md, on Linux aarch64; ";
    let commit = "2026-12-02T04:30:05Z by Ada Author";
    let ahead = format!(
        "the dates its commits state bound no run: its landing, 2026-12-02T04:30:04Z by Zoe \
         Early, is dated ahead of its commit, {commit}"
    );
    let level = format!(
        "by the dates its commits state, its run is no older than its commit, {commit}, and no \
         younger than its landing, 2026-12-02T04:30:05Z by Abe Level"
    );
    for (by, due) in [
        (("Zoe Early", "2026-12-02T04:30:04Z"), ahead),
        (("Abe Level", "2026-12-02T04:30:05Z"), level),
    ] {
        world.write("release/evidence/v0.1.0/checks.md", by.0);
        world.land(by);
        for (output, _) in world.runs("", &["0.1.0", &world.pin, "local checks"], 0) {
            let line = output.lines().find(|line| line.starts_with(begins));
            assert_eq!(line, Some(format!("{begins}{due}").as_str()), "{output}");
            assert_eq!(output.lines().last(), Some(world.current().as_str()));
        }
    }
}

/// The clone holds two views: `main` as fetched, which reads the release `withdrawn`, and the
/// commit below it, which reads it `current` and which a tag and a branch of the short name
/// `origin/main` name. A short `--ref` is the remote-tracking branch of that name, and one with no
/// such branch ends at status 2 and names the ref looked for, though a tag of the name stands.
#[test]
fn a_short_ref_is_read_as_the_remote_tracking_branch_alone() {
    let world = World::new();
    let view = world.table(&[world.release("withdrawn", "issue 7")], ANYONE);
    for name in ["origin/main", "v-next"] {
        world.git(ANYONE, &["tag", name, "HEAD~1"]);
        world.git(ANYONE, &["branch", name, "HEAD~1"]);
    }
    let first = format!(
        "view: {view}, the commit at refs/remotes/origin/main, committed 2026-12-05T09:00:00Z by \
         Anyone"
    );
    let call = ["--ref", "origin/main", "0.1.0", &world.pin];
    for (output, _) in world.runs("", &call, 1) {
        assert_eq!(output.lines().next(), Some(first.as_str()));
    }
    let due = "status.sh: no commit stands at refs/remotes/v-next in this directory's repository\n";
    for (output, errors) in world.runs("", &["--ref", "v-next", "0.1.0", &world.pin], 2) {
        assert_eq!((output.as_str(), errors.as_str()), ("", due));
    }
}

/// `main` as fetched reads the release and one record `withdrawn`, and the table at the change's
/// head is each of these: those rows in another order beside a current row that changed; the
/// release's row `current` again; that row with one digit more at its end; the record's row taken
/// out; and no table. Each withdrawn row that the head does not hold is printed as `main` holds it,
/// though the clone replaces that table by the head's. Where `main` as fetched does not stand, no
/// check runs, though a tag of its full name stands at a table that withdraws nothing.
#[test]
fn a_change_that_drops_a_withdrawn_row_prints_it_and_ends_above_0() {
    let world = World::new();
    let release = world.release("withdrawn", "issue 7");
    let record = format!("0.1.0\t{}\tlocal checks\twithdrawn\tissue 9", world.pin);
    let next = |issues| format!("0.2.0\t{}\trelease\tcurrent\t{issues}", "a".repeat(40));
    let main = world.table(&[release.clone(), record.clone(), next("-")], ANYONE);
    let holds = |rows: &[String], status: i32, due: &[&String]| {
        world.table(rows, ANYONE);
        world.git(ANYONE, &["update-ref", "refs/remotes/origin/main", &main]);
        let table = |at: &str| format!("{at}:release/status.tsv");
        world.git(ANYONE, &["replace", "-f", &table(&main), &table("HEAD")]);
        let due: String = due.iter().map(|row| format!("{row}\n")).collect();
        for printed in world.script("release/withdrawals.sh", "release", &[], status) {
            assert_eq!(printed, (due.clone(), String::new()), "{rows:?}");
        }
    };
    holds(&[record.clone(), next("issue 8"), release.clone()], 0, &[]);
    let current = world.release("current", "-");
    holds(&[current, record.clone()], 1, &[&release]);
    holds(&[format!("{release}1"), record.clone()], 1, &[&release]);
    holds(std::slice::from_ref(&release), 1, &[&record]);
    let silent = || {
        for (output, _) in world.script("release/withdrawals.sh", "release", &[], 2) {
            assert_eq!(output, "");
        }
    };
    let fetched = "refs/remotes/origin/main";
    world.git(ANYONE, &["tag", fetched, &format!("{main}~1")]);
    world.git(ANYONE, &["update-ref", "-d", fetched]);
    silent();
    world.git(ANYONE, &["update-ref", fetched, &main]);
    world.git(ANYONE, &["rm", "-q", "release/status.tsv"]);
    world.git(ANYONE, &["commit", "-q", "-m", "No table"]);
    silent();
}

/// The maintainers' check reads the table at each of its two commits as the reader's check reads one
/// ("The status" of `docs/RELEASING.md`). By hand: the head drops the withdrawn row that `main` as
/// fetched holds. A store that gives the head's table under the id of `main`'s, or `main`'s under the
/// id of the head's, hides that. The check ends at status 2 with one line of the side and prints no
/// row, where one that compares what the store gave ends at 0. Where the store lacks the object, a
/// check that takes no bytes for an empty table would end at 0 for `main`'s.
#[test]
fn a_store_of_other_bytes_hides_no_dropped_withdrawal() {
    for side in ["origin/main", "HEAD"] {
        let world = World::new();
        let row = |state, issues| format!("{NAMES}\n{}\n", world.release(state, issues));
        world.sides(&row("withdrawn", "issue 7"), &row("current", "issue 7"));
        let id = |at| world.git(ANYONE, &["rev-parse", &format!("{at}:release/status.tsv")]);
        let (named, other) = match side {
            "HEAD" => (id("HEAD"), id("origin/main")),
            _ => (id("origin/main"), id("HEAD")),
        };
        world.plant(&named, &other, false);
        world.compares_none(
            side,
            "this clone's store gives other bytes for release/status.tsv than the tree names",
        );
        world.lose(&named);
        world.compares_none(side, "release/status.tsv does not read as a file");
    }
}

/// The bound of a table, 1048576 bytes. By hand: both tables are filled up to it by rows of other
/// releases, and end in a withdrawn row that both hold and in the release's, which the head drops. The
/// check prints that one alone at status 1, where one that compares a part of each table prints none
/// or both, and one that hands a table to a program as one string of its environment starts none: the
/// system bounds such a string below that. One byte more at either side ends it at status 2 with one
/// line, where a check with no bound prints the row as before.
#[test]
fn a_table_above_the_bound_is_compared_with_none() {
    let world = World::new();
    let (bound, above) = (1_048_576, 1_048_577);
    let filled = |state, size: usize| {
        let row = format!("0.2.0\t{}\trelease\tcurrent\t-\n", "a".repeat(40));
        let kept = format!("0.1.0\t{}\tbudgets\twithdrawn\tissue 9", world.pin);
        let last = format!("\n{kept}\n{}\n", world.release(state, "issue 7"));
        let rows = format!("{NAMES}\n{}", row.repeat(size / row.len()));
        format!("{}{last}", &rows[..size - last.len()])
    };
    world.sides(&filled("withdrawn", bound), &filled("current", bound));
    let due = format!("{}\n", world.release("withdrawn", "issue 7"));
    for printed in world.script("release/withdrawals.sh", "release", &[], 1) {
        assert_eq!(printed, (due.clone(), String::new()));
    }
    let said =
        "release/status.tsv is of 1048577 bytes, and the check reads a file of at most 1048576";
    world.sides(&filled("withdrawn", above), &filled("current", bound));
    world.compares_none("origin/main", said);
    world.sides(&filled("withdrawn", bound), &filled("current", above));
    world.compares_none("HEAD", said);
}

/// A shell drops a NUL byte of what it captures. By hand: with one in its state, a row of the head's
/// table is not the withdrawn row that `main` holds, byte for byte, and `main`'s own row is none that
/// reads `withdrawn`; without the byte each is. The check ends at status 2 with one line of the side,
/// where one that compares what the shell kept ends at 0. Each other byte is text. By hand: a
/// withdrawn row of `main` that holds the byte above NUL, the last of ASCII and bytes above it, which
/// the head drops, is printed byte for byte at status 1, where a look that takes the bytes of ASCII
/// alone for text ends at 2.
#[test]
fn a_table_that_holds_a_nul_byte_is_compared_with_none() {
    let row = |world: &World, state| format!("{NAMES}\n{}\n", world.release(state, "issue 7"));
    for (side, main, head) in [
        ("origin/main", "with\0drawn", "withdrawn"),
        ("HEAD", "withdrawn", "with\0drawn"),
    ] {
        let world = World::new();
        world.sides(&row(&world, main), &row(&world, head));
        let said = "release/status.tsv holds a NUL byte, and the check reads text";
        world.compares_none(side, said);
    }
    let world = World::new();
    let bytes = world.release("withdrawn", "issue 7, \u{1}\u{7f}\u{80}\u{7ff}");
    world.sides(&format!("{NAMES}\n{bytes}\n"), &format!("{NAMES}\n"));
    for printed in world.script("release/withdrawals.sh", "release", &[], 1) {
        assert_eq!(printed, (format!("{bytes}\n"), String::new()));
    }
}

/// By hand: the head drops the withdrawn row that `main` as fetched holds, and what compares the two
/// tables gets the first three lines of the four alone. The check ends at status 2 with one line and
/// no row, where one that takes the end of its input for the tables' end reads no dropped row and
/// ends at 0. Several line ends behind the last row, and a table of no byte at either side, are whole
/// tables: a count that takes the file's bytes for the text's refuses them.
#[test]
fn a_comparison_of_a_part_of_the_tables_states_nothing() {
    let world = World::new();
    let row = world.release("withdrawn", "issue 7");
    let withdrawn = format!("{NAMES}\n{row}\n");
    let current = format!("{NAMES}\n{}\n", world.release("current", "-"));
    let script = "release/withdrawals.sh";
    world.sides(&withdrawn, &current);
    let cut = ["awk", "withdrawn", "head -n 3 | awk \"$@\"; exit"];
    let said = "withdrawals.sh: at the comparison: awk did not take the two tables whole\n";
    let end = (Some(2), String::new(), said.to_owned());
    assert_eq!(world.doubled(script, &[], cut), end);
    let ends = format!("{withdrawn}\n\n");
    let lost = format!("{row}\n");
    for (main, head, status, due) in [
        (ends.as_str(), "", 1, lost.as_str()),
        (withdrawn.as_str(), ends.as_str(), 0, ""),
        ("", ends.as_str(), 0, ""),
    ] {
        world.sides(main, head);
        for printed in world.script(script, "release", &[], status) {
            assert_eq!(
                printed,
                (due.to_owned(), String::new()),
                "{main:?}, {head:?}"
            );
        }
    }
}

/// Each side is a commit. By hand: a ref or a detached `HEAD` that holds the commit's tree, whose
/// table is the same, ends the check at status 2 with one line of the side, as one that does not
/// stand does, where one that hands git the name lists that tree and ends at 0.
#[test]
fn a_side_that_is_no_commit_is_compared_with_none() {
    let world = World::new();
    let tree = world.git(ANYONE, &["rev-parse", "HEAD^{tree}"]);
    let fetched = "refs/remotes/origin/main";
    let said = |at| format!("no commit stands at {at} in this directory's repository");
    world.git(ANYONE, &["update-ref", fetched, &tree]);
    world.compares_none("origin/main", &said(fetched));
    world.git(ANYONE, &["update-ref", "-d", fetched]);
    world.compares_none("origin/main", &said(fetched));
    world.git(ANYONE, &["update-ref", fetched, "HEAD"]);
    for head in [tree.as_str(), "ref: refs/heads/none"] {
        world.write(".git/HEAD", &format!("{head}\n"));
        world.compares_none("HEAD", &said("HEAD"));
    }
}

/// Git opens the clone's grafts file at its first read of a commit, and at a FIFO it waits. By hand:
/// with one there the check prints the row that the head drops, as it does without it, where one that
/// leaves the grafts to git is ended at the case's bound, at 124.
#[test]
fn a_fifo_at_the_grafts_path_holds_no_comparison_back() {
    let world = World::new();
    let row = |state| format!("{NAMES}\n{}\n", world.release(state, "issue 7"));
    world.sides(&row("withdrawn"), &row("current"));
    let grafts = world.dir.path().join(".git/info/grafts");
    fs::create_dir_all(grafts.parent().expect("it has a directory")).expect("it is made");
    let made = command("mkfifo", world.dir.path()).arg(&grafts).status();
    assert!(made.expect("the program runs").success());
    let due = format!("{}\n", world.release("withdrawn", "issue 7"));
    for printed in world.script("release/withdrawals.sh", "release", &[], 1) {
        assert_eq!(printed, (due.clone(), String::new()));
    }
}

/// The reader's check is one file that needs no other, so the maintainers' check holds a copy of its
/// `read_file`. The two are one text, with the six values that they rest on, each set once: a
/// repair of one alone fails here.
#[test]
fn the_two_scripts_read_a_table_by_one_text() {
    let [reader, copy] = ["release/status.sh", "release/withdrawals.sh"].map(|script| {
        let text = fs::read_to_string(tree().join(script)).expect("the script reads");
        let from: Vec<&str> = text.split("\nread_file() {").collect();
        assert_eq!(from.len(), 2, "{script} has one read_file");
        let (function, _) = from[1].split_once("\n}\n").expect("the function ends");
        let mut held = vec![function.to_owned()];
        for value in ["BOUND=", "LOW=", "LOW_END=", "HIGH=", "HIGH_END=", "TAB="] {
            let set: Vec<&str> = text.lines().filter(|line| line.contains(value)).collect();
            assert_eq!(set.len(), 1, "{script} sets {value} once");
            held.push(set[0].to_owned());
        }
        held
    });
    assert_eq!(reader, copy);
}

/// By hand: 23:59:59 on 6 December one hour behind UTC is 00:59:59 on 7 December. The view is a
/// later commit than the table's landing, and the clone's own branch and working tree stand at
/// the pin, where neither table nor record stands: the check reads the view alone.
#[test]
fn a_withdrawal_prints_its_issue_and_its_bound_whole() {
    let world = World::new();
    let by = ("Wim Warden", "2026-12-06T23:59:59-01:00");
    let record = format!("0.1.0\t{}\tlocal checks\twithdrawn\tissue 9", world.pin);
    world.table(&[world.release("withdrawn", "issue 7"), record], by);
    world.write("docs/later.md", "A later change.\n");
    world.land(ANYONE);
    world.git(ANYONE, &["reset", "-q", "--hard", &world.pin]);
    let bound = "by the date its commit states, no later than the table's last change, \
                 2026-12-07T00:59:59Z by Wim Warden";
    let due = [
        format!("fault: withdrawn: the release v0.1.0, by issue 7; {bound}"),
        format!("fault: withdrawn: the record of local checks of v0.1.0, by issue 9; {bound}"),
        "result: withdrawn. It grants no use.".to_owned(),
    ];
    for (output, _) in world.runs("", &["0.1.0", &world.pin, "local checks"], 1) {
        let found = |line: &&str| line.starts_with("fault: ") || line.starts_with("result: ");
        assert_eq!(output.lines().filter(found).collect::<Vec<_>>(), due);
    }
}

#[test]
fn a_release_with_nothing_against_it_reads_current() {
    let world = World::new();
    let (kinds, current) = (["local checks"], world.current());
    world.holds("nothing planted", &[], &kinds, 0, &current);
    let platform = ["--platform", "Linux aarch64"];
    world.holds("the reader's platform", &platform, &kinds, 0, &current);
    let record = format!("0.1.0\t{}\trecovery\twithdrawn\tissue 9", world.pin);
    world.table(&[world.release("current", "-"), record], ANYONE);
    world.holds("a kind not asked for", &[], &kinds, 0, &current);
    // The release's test takes a table of records whose lines end by CR and LF.
    let row = format!(
        "local checks\t0.1.0\t{}\tLinux aarch64\tchecks.md",
        world.pin
    );
    let records = format!("{RECORDS}\r\n{row}\r\n");
    world.write("release/evidence/v0.1.0/records.tsv", &records);
    world.land(ANYONE);
    world.holds("records in lines of CR and LF", &[], &kinds, 0, &current);
    // Each other kind's record is the file that "The records" of docs/RELEASING.md names for it.
    let files = [
        ("recovery", "recovery.md"),
        ("rollback", "rollback.md"),
        ("budgets", "budgets.md"),
        ("rollback rehearsal", "rehearsal.md"),
    ];
    for (kind, file) in files {
        let world = World::new();
        let row = format!("{kind}\t0.1.0\t{}\tLinux aarch64\t{file}", world.pin);
        let records = format!("{RECORDS}\n{row}\n");
        world.write("release/evidence/v0.1.0/records.tsv", &records);
        world.write(&format!("release/evidence/v0.1.0/{file}"), "A record.\n");
        world.land(ANYONE);
        world.holds(kind, &[], &[kind], 0, &world.current());
    }
}

#[test]
fn a_withdrawn_release_or_record_reads_withdrawn() {
    let world = World::new();
    let withdrawn = "result: withdrawn. It grants no use.";
    let record = format!("0.1.0\t{}\tlocal checks\twithdrawn\tissue 9", world.pin);
    world.table(&[world.release("current", "-"), record], ANYONE);
    world.holds("the record's row", &[], &["local checks"], 1, withdrawn);
    let other = "a".repeat(40);
    let record = format!("0.1.0\t{other}\tlocal checks\twithdrawn\tissue 9");
    world.table(&[world.release("current", "-"), record], ANYONE);
    let elsewhere = "result: missing mismatched withdrawn. It grants no use.";
    let kinds = ["local checks"];
    world.holds("the row at another commit", &[], &kinds, 1, elsewhere);
    // A record that does not stand keeps its withdrawal: two faults, in the order the lines come.
    let both = "result: withdrawn missing. It grants no use.";
    let record = format!("0.1.0\t{}\trollback\twithdrawn\tissue 9", world.pin);
    world.table(&[world.release("current", "-"), record], ANYONE);
    world.holds("the row of no record", &[], &["rollback"], 1, both);
    world.table(&[world.release("withdrawn", "issue 7")], ANYONE);
    world.holds("the release's row", &[], &[], 1, withdrawn);
    // Three faults of two words, in the order the lines come.
    world.holds("two words", &[], &["rollback", "budgets"], 1, both);
    // The table ahead of the withdrawal, in the clone as a replacement of the withdrawn one.
    let table = |at: &str| format!("{at}:release/status.tsv");
    world.git(ANYONE, &["replace", &table("HEAD"), &table("HEAD~1")]);
    world.holds("a replaced table", &[], &[], 1, withdrawn);
}

#[test]
fn a_withdrawal_that_breaks_the_tables_form_reads_missing() {
    let world = World::new();
    let pin = &world.pin;
    let other = "a".repeat(40);
    let second = format!("0.2.0\t{other}\trelease\tcurrent\t-\n0.2.0\t{pin}");
    let rows = [
        "0.1.0\tlocal checks\twithdrawn\tissue 9".to_owned(),
        format!("0.1.0\t{pin}\tLocal checks\twithdrawn\tissue 9"),
        format!("v0.1.0\t{pin}\tlocal checks\twithdrawn\tissue 9"),
        // A kind's row stands only to withdraw its record.
        format!("0.1.0\t{pin}\tlocal checks\tcurrent\t-"),
        format!("0.1.0\t{pin}\tlocal checks\twithdraw\tissue 9"),
        format!("{second}\tlocal checks\twithdrawn\tissue 9"),
        format!("v0.1.0\t{pin}\trelease\twithdrawn\tissue 7"),
        format!("0.2.0\t{}\trelease\twithdrawn\tissue 7", &pin[..39]),
        format!("0.2.0\t{other}\trelease\twithdraw\tissue 7"),
        format!("0.2.0\t{other}\trelease\twithdrawn\tissue 7\tmore"),
        format!("0.2.0\t{other}\trelease\twithdrawn\t"),
        format!("0.1.1\t{pin}\trelease\twithdrawn\tissue 7"),
    ];
    let missing = "result: missing. It grants no use.";
    for row in &rows {
        world.table(&[world.release("current", "-"), row.clone()], ANYONE);
        world.holds(row, &[], &[], 1, missing);
    }
    // A sound withdrawal beside a broken row is read still.
    let rows = [world.release("withdrawn", "issue 7"), rows[0].clone()];
    world.table(&rows, ANYONE);
    let both = "result: missing withdrawn. It grants no use.";
    world.holds("a withdrawn release beside a broken row", &[], &[], 1, both);
}

/// Each case plants one fault on a world of its own.
#[test]
fn what_does_not_stand_reads_missing() {
    type Plant = fn(&World);
    let cases: [(&str, &[&str], Plant); 23] = [
        ("no table", &[], |world| {
            let table = world.dir.path().join("release/status.tsv");
            fs::remove_file(table).expect("the table is removed");
            world.land(ANYONE);
        }),
        ("a first line that is not the names", &[], |world| {
            let row = world.release("current", "-");
            let names = "version\tcommit\tsubject\tstate\tcause";
            world.write("release/status.tsv", &format!("{names}\n{row}\n"));
            world.land(ANYONE);
        }),
        ("a first line of the names and one more", &[], |world| {
            let row = world.release("current", "-");
            world.write("release/status.tsv", &format!("{NAMES}\tday\n{row}\n"));
            world.land(ANYONE);
        }),
        ("no row", &[], |world| {
            let row = format!("0.2.0\t{}\trelease\tcurrent\t-", world.pin);
            world.table(&[row], ANYONE);
        }),
        ("a row of four cells", &[], |world| {
            let row = format!("0.1.0\t{}\trelease\tcurrent", world.pin);
            world.table(&[row], ANYONE);
        }),
        ("a row of six cells", &[], |world| {
            world.table(&[world.release("current", "-\tmore")], ANYONE);
        }),
        ("an empty cell", &[], |world| {
            world.table(&[world.release("current", "")], ANYONE);
        }),
        ("a last cell of a carriage return alone", &[], |world| {
            world.table(&[world.release("current", "\r")], ANYONE);
        }),
        ("a last cell of two carriage returns", &[], |world| {
            world.table(&[world.release("current", "\r\r")], ANYONE);
        }),
        ("a state that is neither word", &[], |world| {
            world.table(&[world.release("yanked", "issue 7")], ANYONE);
        }),
        ("a record's row of four cells", &["local checks"], |world| {
            let row = format!("0.1.0\t{}\tlocal checks\twithdrawn", world.pin);
            world.table(&[world.release("current", "-"), row], ANYONE);
        }),
        ("a kind with no record", &["rollback"], |_| {}),
        ("a record of another version", &["local checks"], |world| {
            let pin = &world.pin;
            let row = format!("local checks\t0.2.0\t{pin}\tLinux aarch64\tchecks.md");
            let records = format!("{RECORDS}\n{row}\n");
            world.write("release/evidence/v0.1.0/records.tsv", &records);
            world.land(ANYONE);
        }),
        ("another kind's record", &["recovery"], |world| {
            world.record("recovery", &world.pin);
            world.land(ANYONE);
        }),
        (
            "a commit's cell that git reads as an option",
            &["local checks"],
            |world| {
                world.record("local checks", "--output=planted");
                world.land(ANYONE);
            },
        ),
        ("an empty cell of a record", &["local checks"], |world| {
            world.record("local checks", &format!("{}\t", world.pin));
            world.land(ANYONE);
        }),
        ("a record's file", &["local checks"], |world| {
            let record = world.dir.path().join("release/evidence/v0.1.0/checks.md");
            fs::remove_file(record).expect("the record is removed");
            world.land(ANYONE);
        }),
        (
            "a record whose text the clone lacks",
            &["local checks"],
            |world| {
                world.lose("HEAD:release/evidence/v0.1.0/checks.md");
            },
        ),
        ("a link in the record's place", &["local checks"], |world| {
            let record = world.dir.path().join("release/evidence/v0.1.0/checks.md");
            fs::remove_file(&record).expect("the record is removed");
            std::os::unix::fs::symlink("none.md", record).expect("the link is made");
            world.land(ANYONE);
        }),
        ("a commit the clone lacks", &["local checks"], |world| {
            world.record("local checks", &"c".repeat(40));
            world.land(ANYONE);
        }),
        ("a tag's id for a commit", &["local checks"], |world| {
            world.record("local checks", &world.git(ANYONE, &["rev-parse", "v0.1.0"]));
            world.land(ANYONE);
        }),
        ("a tag that is not annotated", &[], |world| {
            world.git(ANYONE, &["tag", "-d", "v0.1.0"]);
            world.git(ANYONE, &["tag", "v0.1.0", &world.pin]);
        }),
        ("a tag that ends in the tag's full name", &[], |world| {
            world.git(ANYONE, &["tag", "-d", "v0.1.0"]);
            let tag = ["tag", "-a", "refs/tags/v0.1.0", "-m", "v0.1.0", &world.pin];
            world.git(ANYONE, &tag);
        }),
    ];
    for (case, kinds, plant) in cases {
        let world = World::new();
        plant(&world);
        let missing = "result: missing. It grants no use.";
        world.holds(case, &[], kinds, 1, missing);
    }
    // The text of a table that stands, as the target of a link in its place, which git stores as
    // the entry's text, or with one part of it changed.
    let records = "release/evidence/v0.1.0/records.tsv";
    for (table, from, to) in [
        ("release/status.tsv", "", ""),
        (records, "", ""),
        (records, "platform", "target"),
        (records, "Linux aarch64", ""),
        (records, "checks.md", "checks.md\tmore"),
    ] {
        let world = World::new();
        let file = world.dir.path().join(table);
        let text = fs::read_to_string(&file).expect("the table reads");
        fs::remove_file(&file).expect("the table is removed");
        match from {
            "" => std::os::unix::fs::symlink(text, file).expect("the link is made"),
            _ => world.write(table, &text.replace(from, to)),
        }
        world.land(ANYONE);
        let missing = "result: missing. It grants no use.";
        world.holds(table, &[], &["local checks"], 1, missing);
    }
}

/// Each case plants one difference from the reader's pin or its target on a world of its own,
/// where `view` is the commit that landed the table, another one than the pin. A record counts
/// as the release's "where its row's commit is that commit, and by nothing else" ("The status" of
/// `docs/RELEASING.md`): not by a tree that is the pin's, as the head that a cut's merge landed has.
#[test]
fn what_differs_from_the_readers_pin_reads_mismatched() {
    type Plant = fn(&mut World, &str);
    let cases: [(&str, &[&str], &[&str], Plant); 9] = [
        (
            "a record made at the commit below the pin, which changes the release's records alone",
            &[],
            &["local checks"],
            |world, view| {
                world.record("local checks", view);
                world.write("release/evidence/v0.1.0/checks.md", "Another record.\n");
                world.land(ANYONE);
                world.release_head();
            },
        ),
        (
            "a record made at the head that the pin merged, whose tree is the pin's",
            &[],
            &["local checks"],
            |world, _| {
                world.git(ANYONE, &["checkout", "-q", "-b", "topic"]);
                world.write("docs/topic.md", "A change.\n");
                let head = world.land(ANYONE);
                world.git(ANYONE, &["checkout", "-q", "main"]);
                let merge = ["merge", "-q", "--no-ff", "-m", "The cut", "topic"];
                world.git(ANYONE, &merge);
                let trees = world.git(ANYONE, &["rev-parse", "HEAD^{tree}", "topic^{tree}"]);
                assert_eq!(trees.lines().next(), trees.lines().last(), "one tree");
                world.release_head();
                world.record("local checks", &head);
                world.land(ANYONE);
            },
        ),
        ("another pinned commit", &[], &[], |world, _| {
            world.pin = "a".repeat(40);
        }),
        ("a tag at another commit", &[], &[], |world, view| {
            world.git(ANYONE, &["tag", "-d", "v0.1.0"]);
            world.git(ANYONE, &["tag", "-a", "v0.1.0", "-m", "Moved", view]);
        }),
        ("a row at another commit", &[], &[], |world, view| {
            let row = format!("0.1.0\t{view}\trelease\tcurrent\t-");
            world.table(&[row], ANYONE);
        }),
        ("two rows of the release", &[], &[], |world, view| {
            let row = world.release("current", "-");
            world.table(&[row.replace(&world.pin, view), row], ANYONE);
        }),
        (
            "a record made at another commit",
            &[],
            &["local checks"],
            |world, view| {
                world.record("local checks", view);
                world.land(ANYONE);
            },
        ),
        (
            "another platform",
            &["--platform", "Linux x86_64"],
            &["local checks"],
            |_, _| {},
        ),
        (
            "a platform that the record's begins with",
            &["--platform", "Linux"],
            &["local checks"],
            |_, _| {},
        ),
    ];
    for (case, options, kinds, plant) in cases {
        let mut world = World::new();
        let view = world.git(ANYONE, &["rev-parse", "HEAD"]);
        plant(&mut world, &view);
        let mismatched = "result: mismatched. It grants no use.";
        world.holds(case, options, kinds, 1, mismatched);
    }
}

/// A record in the form of "The records" of `docs/RELEASING.md` whose section `Commands` holds
/// `commands`, behind a run that quotes another record's table in a fence of four, which no line in
/// it closes, and ahead of a table of another run: neither of the two is the record's own, and each
/// states a command at status 1.
fn stating(commands: &str) -> String {
    let other = "| Command | Status | Counts |\n|---|---|---|\n| `other` | 1 | |";
    format!(
        "# The local checks\n\n## Release\n\n0.1.0\n\n\
         ## Run\n\nOne run. The platform: Linux aarch64.\n\n\
         ````\n```\n## Commands\n{other}\n~~~~\n````\n\n\
         ## Commands\n\n{commands}\n\n## Run it again\n\nThe same commands.\n\n\
         ## What this record does not show\n\n{other}\n"
    )
}

/// "A record of a run that failed is a true record, and a reader takes it as the kind's failure"
/// ("The records" of `docs/RELEASING.md`). By hand: each row under `Commands` whose status is not
/// 0 gives one line `fault: failed` with the kind, the command and the cell, whether the cell is a
/// number or not, and the check ends at status 1. A record that states no such row, or that holds
/// no table with a status, reads `current`, and so does each record where no kind is asked for,
/// since the check then opens none. A line ends by LF, or by CR and LF as one of the tables may.
#[test]
fn a_record_that_states_a_failed_command_reads_failed_for_its_kind() {
    let world = World::new();
    let head = "| Command | Status | Counts |\n|---|---|---|";
    let failed = "| `./check.sh` | 1 | plain tests: 246 passed, 1 failed, 52 ignored |";
    let one = "`./check.sh` at status 1";
    let odd = "`./check.sh` with a status that is no bare number:";
    let two =
        format!("{head}\n| `cargo build` | 0 | |\n{failed}\n| `sum`, as the line has it | 127 | |");
    let cases: [(String, &[&str]); 13] = [
        (two, &[one, "`sum`, as the line has it at status 127"]),
        (
            format!("{head}\n| `./check.sh` | 0 each | |"),
            &[&format!("{odd} 0 each")],
        ),
        (
            format!("{head}\n| `./check.sh` | | |"),
            &[&format!("{odd} ")],
        ),
        // A line of a fenced block is no heading, and the section goes on behind it; a line that
        // closes its code itself opens no block.
        (
            format!("```ran``` once:\n\n```\n## The run\n```\n\n{head}\n{failed}"),
            &[one],
        ),
        // A fence of the other character, and one with a word behind it, close no block.
        (
            format!("~~~ sh\n```\n~~~ sh\n~~~\n\n{head}\n{failed}"),
            &[one],
        ),
        // The value of a bare number counts and not its digits: 00 is 0, and 01 is not.
        (
            format!("{head}\n| `cargo build` | 00 | |\n| `./check.sh` | 01 | |"),
            &["`./check.sh` at status 01"],
        ),
        // A row of a fenced block is a row: the record's one table may stand in one.
        (format!("```text\n{head}\n{failed}\n\n```"), &[one]),
        // The line behind the table's names is a command where it is no rule.
        (format!("| Command | Status | Counts |\n{failed}"), &[one]),
        // A status that stands outside the table is the reader's to read.
        (
            format!("{head}\n| `./check.sh` |\t0\t| |\n\nIts subject:\n\n| `other` | 1 | |"),
            &[],
        ),
        // Nor does a status 0 there make up for a failure in the table.
        (
            format!("{head}\n| `./check.sh` | 101 | |\n\nOver another base:\n\n| `other` | 0 | |"),
            &["`./check.sh` at status 101"],
        ),
        // Nor does a whole table of another section whose one command is at status 0.
        (
            format!("{head}\n| `./check.sh` | 101 | |\n\n## Its base\n\n{head}\n| `other` | 0 | |"),
            &["`./check.sh` at status 101"],
        ),
        (
            "| Command | Seconds |\n|---|---|\n| `./check.sh` | 1 |".to_owned(),
            &[],
        ),
        ("- `./check.sh`: status 1.".to_owned(), &[]),
    ];
    let ends = ["\n", "\r\n"].into_iter();
    for (end, (commands, stated)) in ends.flat_map(|end| cases.iter().map(move |case| (end, case)))
    {
        let text = stating(commands).replace('\n', end);
        world.write("release/evidence/v0.1.0/checks.md", &text);
        world.land(ANYONE);
        world.holds(commands, &[], &[], 0, &world.current());
        let (status, last) = match stated.len() {
            0 => (0, world.current()),
            _ => (1, "result: failed. It grants no use.".to_owned()),
        };
        let fault = |row| format!("fault: failed: the record of local checks states {row}");
        let due: Vec<String> = stated.iter().map(fault).collect();
        let asked = ["0.1.0", world.pin.as_str(), "local checks"];
        for (output, _) in world.runs("", &asked, status) {
            let found = output.lines().filter(|line| line.starts_with("fault: "));
            assert_eq!(found.collect::<Vec<_>>(), due, "{commands}");
            assert_eq!(output.lines().last(), Some(last.as_str()), "{commands}");
        }
    }
}

/// A read of a record's table that fails is no read that found every command at status 0, a read of
/// the table of records that fails names no record, whatever it printed ahead of its end, a read of
/// an instant that fails or gives nothing dates nothing, whatever it printed, and an
/// answer of git that is no `false` is none that the clone is full: git older than 2.15 prints the
/// question back. By hand: the first two calls read `missing`, and each other one runs no check. Of
/// the two reads of an instant, the view's is the check's first and ends it with nothing printed, and
/// the first landing's is the table's, behind the line of the release's tag.
#[test]
fn a_read_that_fails_does_not_read_current() {
    let world = World::new();
    let view = world.git(ANYONE, &["rev-parse", "refs/remotes/origin/main"]);
    let unread = "status.sh: the history that this clone holds does not read, and does not date";
    let undated = format!("{unread} the view, {view}\n");
    let unlanded = format!("{unread} the landing of release/status.tsv\n");
    let tagged = format!(
        "release: the tag v0.1.0 names the pinned commit {}",
        world.pin
    );
    let shallow =
        "status.sh: git does not say whether this clone is shallow, and git from 2.15 on \
                   does\n";
    let partial = "status.sh: git does not say whether this clone is partial\n";
    let missing = "result: missing. It grants no use.";
    let records = format!("{view}:release/evidence/v0.1.0/records.tsv");
    let read = format!("blob {}", world.git(ANYONE, &["rev-parse", &records]));
    for (program, asked, answer, status, last, errors) in [
        ("awk", "## Commands", "exit 2", 1, Some(missing), ""),
        // The whole table of records is printed ahead of the failure.
        (
            "git",
            read.as_str(),
            "git \"$@\"; exit 1",
            1,
            Some(missing),
            "",
        ),
        ("git", "is-shallow", "echo $2; exit", 2, None, shallow),
        ("git", "is-shallow", "exit", 2, None, shallow),
        ("git", "is-shallow", "echo false; exit 1", 2, None, shallow),
        ("git", "partialclonefilter", "exit 128", 2, None, partial),
        ("git", "s.partialclone", "exit 128", 2, None, partial),
        // The view's instant is printed whole ahead of the failure.
        (
            "git",
            "rev-list",
            "git \"$@\"; exit 1",
            2,
            None,
            undated.as_str(),
        ),
        // No landing is printed, and git ends at 0.
        (
            "git",
            "--first-parent",
            "exit 0",
            2,
            Some(tagged.as_str()),
            unlanded.as_str(),
        ),
    ] {
        let (code, printed, said) = world.answering("origin/main", [program, asked, answer]);
        let found = (code, printed.lines().last(), said.as_str());
        assert_eq!(found, (Some(status), last, errors), "{program}: {answer}");
    }
}

/// Another process deletes each ref of the clone right behind the check's look at it, where a tag
/// that ends in the ref's full name stands at another commit: `main` as fetched at the table's
/// landing, whose tag stands ahead of the table, and the release's tag at the pin, whose tag stands
/// at `main`. By hand: the check reads the two commits that it found, and reads `current`. One that
/// looks a ref up again reads the tag of that ending, and no table or another release.
#[test]
fn a_ref_deleted_behind_its_one_look_is_read_as_it_was_found() {
    let world = World::new();
    let main = "refs/remotes/origin/main";
    let view = world.git(ANYONE, &["rev-parse", main]);
    world.git(ANYONE, &["tag", main, "HEAD~1"]);
    let tag = ["tag", "-a", "refs/tags/v0.1.0", "-m", "v0.1.0", &view];
    world.git(ANYONE, &tag);
    let deletes =
        "git \"$@\"; found=$?; for ref; do :; done; git update-ref -d \"$ref\"; exit $found";
    let (status, printed, said) = world.answering(main, ["git", "show-ref", deletes]);
    assert_eq!((status, said.as_str()), (Some(0), ""), "{printed}");
    assert!(printed.starts_with(&format!("view: {view}, ")), "{printed}");
    assert_eq!(printed.lines().last(), Some(world.current().as_str()));
    let left = world.git(
        ANYONE,
        &[
            "for-each-ref",
            "--format=%(refname)",
            main,
            "refs/tags/v0.1.0",
        ],
    );
    assert_eq!(left, "", "the two refs are deleted");
    // A view at the release's own tag, where no table stands: its one look serves the tag as well.
    let world = World::new();
    let (status, printed, _) = world.answering("refs/tags/v0.1.0", ["git", "show-ref", deletes]);
    let release = format!(
        "release: the tag v0.1.0 names the pinned commit {}",
        world.pin
    );
    assert_eq!(printed.lines().nth(1), Some(release.as_str()), "{printed}");
    assert_eq!(status, Some(1), "{printed}");
}

/// A clone that lacks one object of its history: the check ends at status 2 at the first instant
/// or listing that it cannot read, with one line that names it and no `result:`
/// ("The status" of `docs/RELEASING.md`). By hand, on a world that reads `current` ahead of the
/// loss: git reads a commit's instant with its parents, a landing by the tree of each commit of the
/// view's first-parent line beside its parent's, down to the commit that changed the file, and a file
/// of the view by the view's own trees, the table of records by one that the status table's reads
/// do not open. Each line on the standard output is one that the world printed ahead of the loss,
/// whole and in its place: none is begun with an instant that did not read.
#[test]
fn a_history_that_does_not_read_ends_at_status_2() {
    let checks = "date the landing of release/evidence/v0.1.0/checks.md";
    for (lost, unread) in [
        ("HEAD~1", "date the view, <view>"),
        ("HEAD^{tree}", "list release/status.tsv"),
        ("HEAD~1^{tree}", "date the landing of release/status.tsv"),
        (
            "HEAD:release/evidence",
            "list release/evidence/v0.1.0/records.tsv",
        ),
        ("v0.1.0^{tree}", checks),
        (
            "v0.1.0^2",
            "date the commit that the record of local checks names, <pin>",
        ),
    ] {
        let mut world = World::new();
        if lost == "v0.1.0^2" {
            world.git(ANYONE, &["checkout", "-q", "-b", "topic"]);
            world.write("docs/topic.md", "A change.\n");
            world.land(ANYONE);
            world.git(ANYONE, &["checkout", "-q", "main"]);
            let merge = ["merge", "-q", "--no-ff", "-m", "The pin", "topic"];
            world.git(ANYONE, &merge);
            world.release_head();
            world.record("local checks", &world.pin);
            world.write("release/evidence/v0.1.0/checks.md", "The pin's record.\n");
            world.land(ANYONE);
        }
        world.holds(lost, &[], &["local checks"], 0, &world.current());
        let asked = ["0.1.0", world.pin.as_str(), "local checks"];
        let sound = world.runs("", &asked, 0);
        let view = world.git(ANYONE, &["rev-parse", "HEAD"]);
        let unread = unread.replace("<view>", &view);
        let unread = unread.replace("<pin>", &world.pin);
        let due = format!(
            "status.sh: the history that this clone holds does not read, and does not \
             {unread}\n"
        );
        world.lose(lost);
        let unread = world.runs("", &asked, 2);
        for ((output, errors), (whole, _)) in unread.into_iter().zip(sound) {
            assert!(!output.contains("result:"), "{lost}: {output}");
            assert!(whole.starts_with(&output), "{lost}: {output}");
            assert_eq!(errors, due, "{lost}: {output}");
        }
    }
}

/// A commit that states no date: git reads each at status 0, and gives no date for a committer's
/// line with no time or no zone and the first second of 1970 for a time past its range. By hand: the
/// view is such a commit over the sound world's tree, and the check ends at status 2 and names it.
/// The same commit dated one second behind that first second reads, with its instant: the form of
/// the commit ends no check, and the one second alone is refused.
#[test]
fn a_commit_with_no_date_ends_at_status_2() {
    let world = World::new();
    let tree = world.git(ANYONE, &["rev-parse", "HEAD^{tree}"]);
    let parent = world.git(ANYONE, &["rev-parse", "HEAD"]);
    for date in [
        "",
        " 1700000000",
        " 99999999999999999999999 +0000",
        " 1 +0000",
    ] {
        let who = "Una Undated <someone@example.invalid>";
        let text = format!(
            "tree {tree}\nparent {parent}\nauthor {who} 1700000000 +0000\ncommitter {who}{date}\n\nA\n"
        );
        world.write(".git/undated", &text);
        let write = [
            "hash-object",
            "-t",
            "commit",
            "-w",
            "--literally",
            ".git/undated",
        ];
        let view = world.git(ANYONE, &write);
        world.git(ANYONE, &["update-ref", "refs/remotes/origin/main", &view]);
        if date == " 1 +0000" {
            let first = format!(
                "view: {view}, the commit at refs/remotes/origin/main, committed \
                 1970-01-01T00:00:01Z by Una Undated"
            );
            for (output, errors) in world.runs("", &["0.1.0", &world.pin], 0) {
                let found = (output.lines().next(), errors.as_str());
                assert_eq!(found, (Some(first.as_str()), ""), "{date:?}");
            }
            continue;
        }
        let due = format!(
            "status.sh: the history that this clone holds does not read, and does not date the \
             view, {view}\n"
        );
        for printed in world.runs("", &["0.1.0", &world.pin], 2) {
            assert_eq!(printed, (String::new(), due.clone()), "{date:?}");
        }
    }
}

/// The three files of a sound world that the check of its local checks opens.
const OPENED: [&str; 3] = [
    "release/status.tsv",
    "release/evidence/v0.1.0/records.tsv",
    "release/evidence/v0.1.0/checks.md",
];

/// Where the clone's store gives other bytes under an object's id than the ones that hash to it,
/// git prints them at status 0. By hand: each case puts the bytes of another blob under the id of
/// one of the three files, in the object's own file or in a pack, or there a tag of that blob, which
/// git follows to the same bytes by a size that is the tag's, and the check ends at status 2
/// with one line that names the file ("The status" of `docs/RELEASING.md`). The other bytes are the
/// file's own with one line's end more, by which each file reads as before: no fault of theirs ends
/// the check, and one that hashes what a shell's variable kept of them sees no change.
#[test]
fn an_object_of_other_bytes_than_its_id_names_ends_at_status_2() {
    let ways = ["file", "pack", "tag"];
    for (file, way) in OPENED.iter().flat_map(|file| ways.map(|way| (file, way))) {
        let world = World::new();
        let sound = fs::read_to_string(world.dir.path().join(file)).expect("the file reads");
        world.write("other", &format!("{sound}\n"));
        world.land(ANYONE);
        world.holds(file, &[], &["local checks"], 0, &world.current());
        let id = |name: &str| world.git(ANYONE, &["rev-parse", name]);
        world.git(ANYONE, &["tag", "-a", "other", "-m", "A", "HEAD:other"]);
        let other = id(if way == "tag" { "other" } else { "HEAD:other" });
        let named = id(&format!("HEAD:{file}"));
        world.plant(&named, &other, way == "pack");
        let given = command("git", world.dir.path())
            .args(["cat-file", "blob", &named])
            .output()
            .expect("git runs");
        let (code, bytes) = (given.status.code(), given.stdout);
        let planted = format!("{sound}\n").into_bytes();
        assert_eq!((code, bytes, given.stderr), (Some(0), planted, Vec::new()));
        let due = format!(
            "status.sh: this clone's store gives other bytes for {file} than the tree names\n"
        );
        for (output, errors) in world.runs("", &["0.1.0", &world.pin, "local checks"], 2) {
            assert!(!output.contains("result:"), "{file}, {way}: {output}");
            assert_eq!(errors, due, "{file}, {way}: {output}");
        }
    }
}

/// The bound of "The status" of `docs/RELEASING.md`, 1048576 bytes: a record that prose fills up to
/// the bound reads as before, and each of the three files at one byte more ends the check at status
/// 2 with one line of the file, its size and the bound. It ends there ahead of the read: no call of
/// git names the file by its path or its id but to ask its size.
#[test]
fn a_file_above_the_bound_ends_at_status_2_and_is_not_read() {
    for file in OPENED {
        let world = World::new();
        let sound = fs::read_to_string(world.dir.path().join(file)).expect("the file reads");
        let filled =
            |size| (sound.clone() + &"A line of prose.\n".repeat(size / 16))[..size].to_owned();
        // Whether git is called for the file's contents, by its path at the view or by its id.
        let mark = world.dir.path().join(".git/read");
        let marks = format!("case $* in *' -s '*) ;; *) : >'{}' ;; esac", mark.display());
        let read = || {
            let path = format!(":{file}");
            let id = world.git(ANYONE, &["rev-parse", &format!("HEAD{path}")]);
            let ends =
                [path, id].map(|name| world.answering("origin/main", ["git", &name, &marks]));
            (ends.map(|(status, _, said)| (status, said)), mark.exists())
        };
        if file.ends_with(".md") {
            world.write(file, &filled(1_048_576));
            world.land(ANYONE);
            world.holds(file, &[], &["local checks"], 0, &world.current());
            assert!(read().1, "the mark shows a read");
            fs::remove_file(&mark).expect("the mark is removed");
        }
        world.write(file, &filled(1_048_577));
        world.land(ANYONE);
        let due = format!(
            "status.sh: {file} is of 1048577 bytes, and the check reads a file of at most 1048576\n"
        );
        for (output, errors) in world.runs("", &["0.1.0", &world.pin, "local checks"], 2) {
            assert!(!output.contains("result:"), "{file}: {output}");
            assert_eq!(errors, due, "{file}: {output}");
        }
        let end = (Some(2), due);
        assert_eq!(read(), ([end.clone(), end], false), "{file}");
    }
}

/// A cell of a row is a part of a file, up to the file's bound, and the system bounds one string of
/// an environment at 131072 bytes on Linux. By hand, for a cell of 200000 bytes in the place of a
/// row's issues, of a record's platform, commit and file: the first two state no fault, the others
/// name no commit and no record of the kind, and the check of the next kind goes on. No program is
/// handed the cell, though the caller exports each name that holds it.
#[test]
fn a_long_cell_of_a_row_keeps_no_program_from_its_start() {
    let long = "7".repeat(200_000);
    let world = World::new();
    let (pin, current) = (world.pin.as_str(), world.current());
    world.table(&[world.release("current", &long)], ANYONE);
    world.holds("issues", &[], &["local checks"], 0, &current);
    let sound = format!("local checks\t0.1.0\t{pin}\tLinux aarch64\tchecks.md");
    let platform = sound.replace("Linux aarch64", &long);
    let commit = sound.replace(pin, &long);
    let file = format!("recovery\t0.1.0\t{pin}\tLinux aarch64\t{long}\n{sound}");
    let kinds = ["recovery", "local checks"];
    let missing = "result: missing. It grants no use.";
    for (case, rows, kinds, status, result) in [
        ("platform", platform, &kinds[1..], 0, current.as_str()),
        ("commit", commit, &kinds[1..], 1, missing),
        ("file", file, &kinds[..], 1, missing),
    ] {
        let records = format!("{RECORDS}\n{rows}\n");
        world.write("release/evidence/v0.1.0/records.tsv", &records);
        world.land(ANYONE);
        world.holds(case, &[], kinds, status, result);
    }
}

/// A shell drops a NUL byte of what it captures, and what is left can be a line that the file does
/// not hold. By hand: a NUL and three backquotes are no fence in the record, so the heading
/// `Commands` behind them stands, with `./check.sh` at status 1 under it; without the byte they
/// open a block in which no heading counts, and the failure goes unseen. The check ends at status 2
/// with one line that names the file, for the record and for each table that ends in a NUL with no
/// line's end behind it.
#[test]
fn a_file_that_holds_a_nul_byte_ends_at_status_2() {
    let failed = stating("| Command | Status |\n|---|---|\n| `./check.sh` | 1 |");
    let hidden = failed.replace("## Commands\n\n", "\0```\n\n## Commands\n\n");
    for file in OPENED {
        let world = World::new();
        let sound = fs::read_to_string(world.dir.path().join(file)).expect("the file reads");
        let text = match file.ends_with(".md") {
            true => hidden.clone(),
            false => format!("{}\0", sound.trim_end()),
        };
        world.write(file, &text);
        world.land(ANYONE);
        let due = format!("status.sh: {file} holds a NUL byte, and the check reads text\n");
        for (output, errors) in world.runs("", &["0.1.0", &world.pin, "local checks"], 2) {
            assert!(!output.contains("result:"), "{file}: {output}");
            assert_eq!(errors, due, "{file}: {output}");
        }
    }
}

/// In a shallow clone the history ends at the commits that were fetched, and the commit at its end
/// reads as the one that last changed each file. "The check prints the table's landing, the commit
/// on `main`'s first-parent line that last changed the table" ("The status" of
/// `docs/RELEASING.md`), so no check runs there, whether the clone holds every landing or not. By
/// hand: the table landed by the view and the record by the merge below it, so a clone of depth 1
/// lacks the record's landing, which a check that walks what it holds reads as the view's, and one
/// of depth 2 holds both.
#[test]
fn a_shallow_clone_runs_no_check() {
    let world = World::new();
    let source = format!("file://{}", world.dir.path().display());
    let kinds = ["0.1.0", world.pin.as_str(), "local checks"];
    for depth in ["1", "2"] {
        let shallow = World {
            dir: TempDir::new(),
            pin: world.pin.clone(),
        };
        shallow.git(ANYONE, &["clone", "-q", "--depth", depth, &source, "."]);
        let tag = ["fetch", "-q", "--depth", "1", "origin", "tag", "v0.1.0"];
        shallow.git(ANYONE, &tag);
        let due = "status.sh: this clone is shallow, and the check reads a full one: \
                   git fetch --unshallow\n";
        for (output, errors) in shallow.runs("", &kinds, 2) {
            assert_eq!((output.as_str(), errors.as_str()), ("", due), "{depth}");
        }
        shallow.git(ANYONE, &["fetch", "-q", "--unshallow"]);
        shallow.holds(depth, &[], &kinds[2..], 0, &world.current());
    }
}

/// In a partial clone git fetches each object that it reads and the clone lacks, and writes it there;
/// with the remote out of reach, a table that stands at the view reads as `missing`. By hand: no
/// check runs in one, whether the remote's own key or the older one of the repository names what
/// promises its objects, one line says why, and the clone gains no object. A full clone reads.
/// A filter that leaves commits out can leave out the one that the view's ref names, and the first
/// read of the ref would fetch it. The ref is written as a file, since git would fetch the commit to
/// name it. By hand: the line and the objects are those of any other partial clone, also where the
/// remote's own key reads false and its filter is left, by which git still fetches.
/// A remote's name can hold a blank and end in the word `true`: by its key's value alone the full
/// clone reads where that is false, and no check runs where it is true.
/// Where one remote's key holds no boolean, git gives none of these keys, and no check runs in the
/// partial clone or in the full one: one line says that git does not tell.
#[test]
fn a_partial_clone_runs_no_check() {
    let world = World::new();
    world.git(ANYONE, &["config", "uploadpack.allowFilter", "true"]);
    let source = format!("file://{}", world.dir.path().display());
    let clone = |options: &[&str]| {
        let (dir, pin) = (TempDir::new(), world.pin.clone());
        let clone = World { dir, pin };
        let call = [&["clone", "-q"], options, &[&source, "."]].concat();
        clone.git(ANYONE, &call);
        clone
    };
    let partial = clone(&["--no-checkout", "--filter=blob:none"]);
    let objects = || partial.git(ANYONE, &["count-objects", "-v"]);
    let (held, kinds) = (objects(), ["0.1.0", &world.pin, "local checks"]);
    let due = "status.sh: this clone is partial, and the check reads a full one\n";
    let untold = "status.sh: git does not say whether this clone is partial\n";
    for (key, value) in [
        ("remote.origin.url", source.as_str()),
        ("remote.other.promisor", "word"),
        ("remote.other.promisor", "false"),
        ("extensions.partialclone", "origin"),
        ("remote.origin.promisor", "false"),
        ("remote.origin.url", "none"),
    ] {
        let due = if value == "word" { untold } else { due };
        partial.git(ANYONE, &["config", key, value]);
        for (output, errors) in partial.runs("", &kinds, 2) {
            assert_eq!((output.as_str(), errors.as_str()), ("", due), "{key}");
        }
        assert_eq!(objects(), held, "{key}: the clone gains no object");
    }
    let promised = clone(&["--no-checkout", "--filter=object:type=blob"]);
    let view = world.git(ANYONE, &["rev-parse", "HEAD~1"]);
    promised.write(".git/refs/remotes/origin/main", &format!("{view}\n"));
    let objects = || promised.git(ANYONE, &["count-objects", "-v"]);
    let held = objects();
    for url in ["none", &source] {
        promised.git(ANYONE, &["config", "remote.origin.url", url]);
        for (output, errors) in promised.runs("", &kinds, 2) {
            assert_eq!((output.as_str(), errors.as_str()), ("", due), "{url}");
        }
        assert_eq!(objects(), held, "{url}: the clone gains no object");
    }
    promised.git(ANYONE, &["config", "remote.origin.promisor", "false"]);
    for printed in promised.runs("", &kinds, 2) {
        assert_eq!(printed, (String::new(), due.to_owned()), "the filter alone");
    }
    assert_eq!(objects(), held, "the filter alone: no object is gained");
    promised.git(ANYONE, &["cat-file", "-e", &view]);
    assert_ne!(objects(), held, "a read of the view's commit fetches it");
    let full = clone(&[]);
    full.holds("a full clone", &[], &kinds[2..], 0, &world.current());
    let named = "remote.mirror true.promisor";
    full.git(ANYONE, &["config", named, "false"]);
    full.holds(named, &[], &kinds[2..], 0, &world.current());
    full.git(ANYONE, &["config", named, "true"]);
    for printed in full.runs("", &kinds, 2) {
        assert_eq!(printed, (String::new(), due.to_owned()), "{named}");
    }
    full.git(ANYONE, &["config", "remote.other.promisor", "word"]);
    for printed in full.runs("", &kinds, 2) {
        assert_eq!(printed, (String::new(), untold.to_owned()), "a full clone");
    }
}

/// A graft gives a commit other parents than its own, and git walks them: with the view grafted to
/// no parent, the view reads as the landing of the record, which the merge below it landed. By hand:
/// no check runs where the clone's grafts file holds a line, one line says why, and an empty file
/// grafts nothing.
#[test]
fn a_grafted_history_runs_no_check() {
    let world = World::new();
    let kinds = ["0.1.0", world.pin.as_str(), "local checks"];
    let view = world.git(ANYONE, &["rev-parse", "HEAD"]);
    world.write(".git/info/grafts", &format!("{view}\n"));
    let due = "status.sh: .git/info/grafts holds a line, and the check reads no grafted history\n";
    for (output, errors) in world.runs("", &kinds, 2) {
        assert_eq!((output.as_str(), errors.as_str()), ("", due));
    }
    world.write(".git/info/grafts", "");
    world.holds("no graft", &[], &kinds[2..], 0, &world.current());
}

/// Git opens what stands at the grafts file's path at its first read of a commit, and waits for a
/// writer at a FIFO. By hand: no check runs where the entry is no regular file, and one line names
/// it, for a FIFO and for a directory.
#[test]
fn a_grafts_entry_that_is_no_regular_file_runs_no_check() {
    let world = World::new();
    let kinds = ["0.1.0", world.pin.as_str(), "local checks"];
    let grafts = world.dir.path().join(".git/info/grafts");
    fs::create_dir_all(grafts.parent().expect("it has a directory")).expect("it is made");
    let due = "status.sh: .git/info/grafts is no regular file, and the check opens nothing there\n";
    for (make, unmake) in [("mkfifo", "rm"), ("mkdir", "rmdir")] {
        let run = |program: &str| command(program, world.dir.path()).arg(&grafts).status();
        assert!(run(make).expect("the program runs").success(), "{make}");
        for (output, errors) in world.runs("", &kinds, 2) {
            assert_eq!((output.as_str(), errors.as_str()), ("", due), "{make}");
        }
        assert!(run(unmake).expect("the program runs").success(), "{unmake}");
    }
    world.holds("no entry", &[], &kinds[2..], 0, &world.current());
}

/// Each `<kind>` of a call names a record that the repository writes, one of the five kinds of
/// "The records" in `docs/RELEASING.md`, and a fault reads `missing` for what does not stand at
/// the view. A word that is none of the five names nothing that could stand there: a record's
/// file name without its ending, a kind in another letter case, the first word of a kind of two,
/// two kinds in one word, and a kind that `docs/ADOPTION.md` gives to the factory, or to this
/// repository with no record yet. It is a fault of the call and not of the release. A check that
/// looks the word up among the rows prints the line of a record that was taken out, at status 1.
#[test]
fn a_word_that_is_no_kind_of_the_records_runs_no_check() {
    let world = World::new();
    let pin = world.pin.as_str();
    for (word, named) in [
        ("checks", "checks"),
        ("Local checks", "Local checks"),
        ("local", "local"),
        (
            "recovery=recovery.md\nrollback",
            "recovery=recovery.md rollback",
        ),
        ("observation", "observation"),
        ("*", "*"),
        (
            "target compatibility",
            "target compatibility, of which this repository writes no record yet",
        ),
    ] {
        let due = format!(
            "status.sh: the kinds of the check are local checks, recovery, rollback, budgets, \
             rollback rehearsal, and not {named}\n"
        );
        for (output, errors) in world.runs("", &["0.1.0", pin, "local checks", word], 2) {
            assert_eq!((output.as_str(), &errors), ("", &due), "{word}");
        }
    }
}

/// "At status 2 no check ran to its end, and one line on the standard error says why" ("The status"
/// of `docs/RELEASING.md`). A release is written `v0.1.0` in its tag, its notes and its records'
/// directory, and a commit is often written short, by its tag or in upper case: a call that gives
/// one of these for the pin runs no check, and the line that says why names the form due and what
/// was given. A line that repeats the call's form names neither.
#[test]
fn a_pin_of_another_form_is_named_in_the_line_that_says_why() {
    let world = World::new();
    let pin = world.pin.as_str();
    let version = "the version is the release's number with no v ahead of it, as 0.1.0";
    let commit = "the commit is its full id of 40 lower-case hex digits";
    let calls = [
        (["v0.1.0", pin], version, "v0.1.0"),
        (["0.1.0", &pin[..12]], commit, &pin[..12]),
        (["0.1.0", "v0.1.0"], commit, "v0.1.0"),
        (["0.1.0", &pin.to_uppercase()], commit, &pin.to_uppercase()),
    ];
    for (call, form, given) in calls {
        let due = format!("status.sh: {form}, and not {given}\n");
        for (output, errors) in world.runs("", &call, 2) {
            assert_eq!((output.as_str(), &errors), ("", &due), "{call:?}");
        }
    }
}

/// `--platform` with no kind says that it held the target to nothing, and changes neither another
/// line nor the status: a reader who left the kinds out would take `current` for its target's. With
/// a kind, the kind's own record is held to the target and no such line stands.
#[test]
fn a_target_with_no_kind_is_said_to_be_compared_with_no_record() {
    let world = World::new();
    let target = ["--platform", "Linux x86_64", "0.1.0", world.pin.as_str()];
    let line = "platform: Linux x86_64, compared with no record: no kind is asked for\n";
    for (state, status) in [("current", 0), ("withdrawn", 1)] {
        world.table(&[world.release(state, "issue 7")], ANYONE);
        let without = world.runs("", &target[2..], status);
        for ((output, errors), (other, _)) in world.runs("", &target, status).iter().zip(&without) {
            assert_eq!(output.matches(line).count(), 1, "{state}: {output}");
            let last = output.replace(&format!("{line}result: "), "result: ");
            assert_eq!(&last, other, "{state}");
            assert_eq!(errors, "", "{state}");
        }
        for (output, _) in world.runs("", &[&target[..], &["local checks"]].concat(), 1) {
            assert!(!output.contains("platform: "), "{state}: {output}");
        }
    }
}

/// A call that names no pin or no view, or an option the check lacks or gives no value, prints one
/// line on its standard error and nothing else.
#[test]
fn a_call_that_runs_no_check_ends_at_status_2() {
    let world = World::new();
    let pin = world.pin.as_str();
    let long = format!("{pin}0");
    let calls: [&[&str]; 6] = [
        &[],
        &["0.1.0", &pin[..39]],
        &["0.1.0", &long],
        &["--ref", "refs/remotes/origin/none", "0.1.0", pin],
        &["--within", "3", "0.1.0", pin],
        &["--platform", "", "0.1.0", pin, "local checks"],
    ];
    for call in calls {
        for (output, errors) in world.runs("", call, 2) {
            assert_eq!(output, "", "{call:?}");
            assert_eq!(errors.lines().count(), 1, "{call:?}: {errors}");
        }
    }
}
