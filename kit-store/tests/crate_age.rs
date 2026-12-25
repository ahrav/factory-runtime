//! `.github/crate-age.sh` against a made repository and a made index of crates.io: which version
//! that enters `Cargo.lock` it admits, and which it refuses.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
mod common;
use common::TempDir;

const SCRIPT: &str = ".github/crate-age.sh";

fn git(dir: &Path, args: &[&str]) {
    let run = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(run.status.success(), "git {args:?}: {run:?}");
}

fn lock(crates: &[(&str, &str)]) -> String {
    crates
        .iter()
        .map(|(name, version)| {
            format!(
                "[[package]]\nname = \"{name}\"\nversion = \"{version}\"\nsource = \
                 \"registry+https://github.com/rust-lang/crates.io-index\"\n\n"
            )
        })
        .collect()
}

/// The time HOURS ago in the index's form, by the `date` that the script reads it with.
fn ago(hours: u64) -> String {
    let ago = format!("{hours} hours ago");
    let said = Command::new("date")
        .args(["-u", "-d", &ago, "+%Y-%m-%dT%H:%M:%SZ"])
        .output()
        .expect("date runs");
    String::from_utf8(said.stdout)
        .expect("a time")
        .trim()
        .to_owned()
}

struct World(TempDir);

impl World {
    /// A repository whose one commit holds `old 1.0.0`, and whose tree then holds AFTER.
    fn new(after: &[(&str, &str)]) -> Self {
        let dir = TempDir::new();
        let root = dir.path();
        fs::create_dir(root.join(".github")).expect(".github");
        fs::copy(common::tree().join(SCRIPT), root.join(SCRIPT)).expect("the script");
        fs::write(root.join(".github/young-crates"), "").expect("no exception");
        fs::write(root.join("Cargo.lock"), lock(&[("old", "1.0.0")])).expect("the lock file");
        git(root, &["init", "-q"]);
        git(root, &["add", "-A"]);
        git(root, &["commit", "-qm", "base"]);
        fs::write(root.join("Cargo.lock"), lock(after)).expect("the later lock file");
        World(dir)
    }

    fn published(&self, path: &str, version: &str, hours: Option<u64>) {
        let file = self.0.path().join("index").join(path);
        fs::create_dir_all(file.parent().expect("a directory")).expect("the index");
        let time = hours.map_or(String::new(), |h| format!(",\"pubtime\":\"{}\"", ago(h)));
        let lines = format!("{{\"vers\":\"0.0.1\"}}\n{{\"vers\":\"{version}\"{time}}}\n");
        fs::write(file, lines).expect("the crate's entry");
    }

    fn run(&self) -> (bool, String) {
        let index: PathBuf = self.0.path().join("index");
        let run = Command::new("bash")
            .args([SCRIPT, "HEAD"])
            .current_dir(self.0.path())
            .env("CRATE_INDEX", format!("file://{}", index.display()))
            .output()
            .expect("bash runs");
        let said = [run.stdout, run.stderr].concat();
        (run.status.success(), String::from_utf8_lossy(&said).into())
    }
}

#[test]
fn a_lock_file_with_no_new_version_asks_nothing() {
    let (passed, said) = World::new(&[("old", "1.0.0")]).run();
    assert!(passed && said.contains("no new version"), "{said}");
}

#[test]
fn a_version_is_refused_inside_the_wait_and_taken_behind_it() {
    for (hours, admitted) in [(1, false), (7 * 24 - 1, false), (7 * 24 + 1, true)] {
        let world = World::new(&[("old", "1.0.0"), ("fresh", "2.0.0")]);
        world.published("fr/es/fresh", "2.0.0", Some(hours));
        let (passed, said) = world.run();
        assert_eq!(passed, admitted, "{hours} hours: {said}");
        assert!(said.contains("fresh 2.0.0"), "{said}");
    }
}

#[test]
fn a_new_version_of_a_crate_that_stands_is_asked_for_as_well() {
    let world = World::new(&[("old", "1.0.1")]);
    world.published("3/o/old", "1.0.1", Some(2));
    let (passed, said) = world.run();
    assert!(!passed && said.contains("old 1.0.1"), "{said}");
}

#[test]
fn one_refused_version_fails_the_run_whatever_stands_behind_it() {
    let world = World::new(&[("aa", "1.0.0"), ("zz", "1.0.0")]);
    world.published("2/aa", "1.0.0", Some(1));
    world.published("2/zz", "1.0.0", Some(1000));
    let (passed, said) = world.run();
    assert!(
        !passed && said.contains("aa 1.0.0") && said.contains("zz 1.0.0"),
        "{said}"
    );
}

#[test]
fn a_version_with_no_time_or_no_entry_is_refused() {
    let world = World::new(&[("fresh", "2.0.0")]);
    assert!(!world.run().0, "the index lacks the crate");
    world.published("fr/es/fresh", "2.0.0", None);
    let (passed, said) = world.run();
    assert!(!passed && said.contains("no publication time"), "{said}");
}

#[test]
fn an_exception_admits_its_one_version_and_needs_a_reason() {
    let world = World::new(&[("fresh", "2.0.0")]);
    world.published("fr/es/fresh", "2.0.0", Some(1));
    for (line, admitted) in [
        ("fresh 2.0.0\n", false),
        ("fresh 1.9.0 another version\n", false),
        ("fresh 2.0.0 it closes an advisory\n", true),
    ] {
        fs::write(world.0.path().join(".github/young-crates"), line).expect("the exception");
        let (passed, said) = world.run();
        assert_eq!(passed, admitted, "{line}: {said}");
    }
}

/// Rejects a script that finds no new version in a spelling that cargo builds from.
#[test]
fn a_lock_file_in_another_spelling_is_refused() {
    let world = World::new(&[("old", "1.0.0")]);
    let file = world.0.path().join("Cargo.lock");
    let fresh = lock(&[("old", "1.0.0"), ("fresh", "2.0.0")]);
    for text in [
        fresh.replace("source = ", "  source = "),
        fresh.replace("source = ", "source="),
        fresh.replace('\n', "\r\n"),
    ] {
        fs::write(&file, &text).expect("the lock file");
        let (passed, said) = world.run();
        assert!(
            !passed && said.contains("not in the form"),
            "{said}: {text}"
        );
    }
}
