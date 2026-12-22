//! The reader's check of a pinned release, `release/status.sh`, run on repositories that each case
//! makes: the status it ends at and its line `result:`, for a release that the table states as
//! current and for each fault that `docs/RELEASING.md` names under "The status". Each expected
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
/// A committer and an instant, for a commit whose name and date no line of the case holds.
const ANYONE: (&str, &str) = ("Anyone", "2026-12-05T09:00:00Z");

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
            .env("GIT_AUTHOR_NAME", name)
            .env("GIT_AUTHOR_EMAIL", "someone@example.invalid")
            .env("GIT_AUTHOR_DATE", at)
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

    /// Writes the record of a release as step 6 of "The cut" has it: made at the commit that stands,
    /// and landed by the next one, which the tag and the release's row then name, with the file
    /// `beside` changed in that one as well where it has a name.
    fn cut(&mut self, beside: &str) {
        self.record("local checks", &self.git(ANYONE, &["rev-parse", "HEAD"]));
        if !beside.is_empty() {
            self.write(beside, "A change.\n");
        }
        self.pin = self.land(ANYONE);
        self.git(ANYONE, &["tag", "-f", "-a", "v0.1.0", "-m", "v0.1.0"]);
        self.table(&[self.release("current", "-")], ANYONE);
    }

    /// Runs the check of the tree under test with `arguments` in `dir` of the repository, under
    /// each shell, holds each run to `status`, and returns what each printed on its two streams.
    fn runs(&self, dir: &str, arguments: &[&str], status: i32) -> Vec<(String, String)> {
        let dirs = std::env::var_os("PATH").expect("a PATH stands");
        let stands = |name: &str| std::env::split_paths(&dirs).any(|dir| dir.join(name).is_file());
        let mut printed = Vec::new();
        for (shell, options) in SHELLS.iter().filter(|(shell, _)| stands(shell)) {
            println!("under {shell}: {arguments:?}");
            let output = command(shell, &self.dir.path().join(dir))
                .args(*options)
                .arg(tree().join("release/status.sh"))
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
        printed
    }

    /// Holds the check's status and its last line for the pin and `kinds`, nothing on its standard
    /// error and the repository's directory unchanged, where `case` names what the case planted.
    fn holds(&self, case: &str, options: &[&str], kinds: &[&str], status: i32, result: &str) {
        println!("{case}");
        let arguments = [options, &["0.1.0", &self.pin], kinds].concat();
        for (output, errors) in self.runs("", &arguments, status) {
            assert_eq!(output.lines().last(), Some(result), "{case}: {output}");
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
/// 3 December two hours ahead of it is 23:15 on 2 December, and 22:00 on 31 December three hours
/// behind it is 01:00 on 1 January. The record landed by the merge, whose committer is not its
/// commit's. The check reads the view from a directory below the repository's top.
#[test]
fn a_current_release_prints_each_line_whole() {
    let world = World::new();
    let limits = [world.release("current", "issue 7, issue 12")];
    world.table(&limits, ("Tess Table", "2026-12-31T22:00:00-03:00"));
    world.write("docs/later.md", "A later change.\n");
    let (view, pin) = (world.land(ANYONE), &world.pin);
    let due = format!(
        "view: {view}, the commit at refs/remotes/origin/main, committed 2026-12-05T09:00:00Z by \
         Anyone\n\
         release: the tag v0.1.0 names the pinned commit {pin}\n\
         status: current; its limits stand in issue 7, issue 12; the table last changed \
         2027-01-01T01:00:00Z by Tess Table\n\
         local checks: release/evidence/v0.1.0/checks.md, on Linux aarch64; its run is no older \
         than its commit, 2026-12-02T04:30:05Z by Ada Author, and no younger than its landing, \
         2026-12-02T23:15:00Z by Lin Lander\n\
         {}\n",
        world.current()
    );
    for (output, _) in world.runs("docs", &["0.1.0", pin, "local checks"], 0) {
        assert_eq!(output, due);
    }
}

/// By hand: 23:59:59 on 6 December one hour behind UTC is 00:59:59 on 7 December.
#[test]
fn a_withdrawal_prints_its_issue_and_its_bound_whole() {
    let world = World::new();
    let by = ("Wim Warden", "2026-12-06T23:59:59-01:00");
    let record = format!("0.1.0\t{}\tlocal checks\twithdrawn\tissue 9", world.pin);
    world.table(&[world.release("withdrawn", "issue 7"), record], by);
    let bound = "no later than the table's last change, 2026-12-07T00:59:59Z by Wim Warden";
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
    let mut world = World::new();
    world.cut("");
    let current = world.current();
    world.holds("a record made below the pin", &[], &kinds, 0, &current);
}

#[test]
fn a_withdrawn_release_or_record_reads_withdrawn() {
    let world = World::new();
    let withdrawn = "result: withdrawn. It grants no use.";
    let record = format!("0.1.0\t{}\tlocal checks\twithdrawn\tissue 9", world.pin);
    world.table(&[world.release("current", "-"), record], ANYONE);
    world.holds("the record's row", &[], &["local checks"], 1, withdrawn);
    world.table(&[world.release("withdrawn", "issue 7")], ANYONE);
    world.holds("the release's row", &[], &[], 1, withdrawn);
    // Three faults of two words, in the order the lines come.
    let both = "result: withdrawn missing. It grants no use.";
    world.holds("two words", &[], &["rollback", "budgets"], 1, both);
}

#[test]
fn a_withdrawal_that_breaks_the_tables_form_reads_missing() {
    let world = World::new();
    let pin = &world.pin;
    let rows = [
        "0.1.0\tlocal checks\twithdrawn\tissue 9".to_owned(),
        format!("0.1.0\t{pin}\tLocal checks\twithdrawn\tissue 9"),
        format!("v0.1.0\t{pin}\tlocal checks\twithdrawn\tissue 9"),
    ];
    for row in rows {
        world.table(&[world.release("current", "-"), row.clone()], ANYONE);
        let missing = "result: missing. It grants no use.";
        world.holds(&row, &[], &["local checks"], 1, missing);
    }
}

/// Each case plants one fault on a world of its own.
#[test]
fn what_does_not_stand_reads_missing() {
    type Plant = fn(&World);
    let cases: [(&str, &[&str], Plant); 16] = [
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
        ("a state that is neither word", &[], |world| {
            world.table(&[world.release("yanked", "issue 7")], ANYONE);
        }),
        ("a record's row of four cells", &["local checks"], |world| {
            let row = format!("0.1.0\t{}\tlocal checks\twithdrawn", world.pin);
            world.table(&[world.release("current", "-"), row], ANYONE);
        }),
        ("a kind with no record", &["rollback"], |_| {}),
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
        ("a tag that is not annotated", &[], |world| {
            world.git(ANYONE, &["tag", "-d", "v0.1.0"]);
            world.git(ANYONE, &["tag", "v0.1.0", &world.pin]);
        }),
    ];
    for (case, kinds, plant) in cases {
        let world = World::new();
        plant(&world);
        let missing = "result: missing. It grants no use.";
        world.holds(case, &[], kinds, 1, missing);
    }
}

/// Each case plants one difference from the reader's pin or its target on a world of its own,
/// where `view` is the commit that landed the table, another one than the pin.
#[test]
fn what_differs_from_the_readers_pin_reads_mismatched() {
    type Plant = fn(&mut World, &str);
    let cases: [(&str, &[&str], &[&str], Plant); 8] = [
        (
            "a record made below a pin that changes another file",
            &[],
            &["local checks"],
            |world, _| world.cut("release/evidence/other.md"),
        ),
        (
            "a record made at no ancestor of the pin",
            &[],
            &["local checks"],
            |world, _| {
                // The branch's one commit differs from the pin by the release's records alone.
                world.record("local checks", &world.git(ANYONE, &["rev-parse", "record"]));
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
        ("two rows of the release", &[], &[], |world, _| {
            let row = world.release("current", "-");
            world.table(&[row.clone(), row], ANYONE);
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
    ];
    for (case, options, kinds, plant) in cases {
        let mut world = World::new();
        let view = world.git(ANYONE, &["rev-parse", "HEAD"]);
        plant(&mut world, &view);
        let mismatched = "result: mismatched. It grants no use.";
        world.holds(case, options, kinds, 1, mismatched);
    }
}

/// A call that names no pin or no view, or an option the check lacks or gives no value, prints one
/// line on its standard error and nothing else.
#[test]
fn a_call_that_runs_no_check_ends_at_status_2() {
    let world = World::new();
    let pin = world.pin.as_str();
    let calls: [&[&str]; 6] = [
        &[],
        &["0.1.0", &pin[..39]],
        &["v0.1.0", pin],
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
