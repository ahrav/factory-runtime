//! The project holds no Python. This check reads every file of the tree that git does not
//! ignore and fails on a Python file, a file of Python packaging, a script that starts under a
//! Python interpreter, and a line that calls one. Prose names the language with a capital
//! letter; the command word in small letters is what the check refuses.
//!
//! The tree is the one Cargo names to the running test, and a checkout is read only as git
//! lists it. The tests of the commit hook, `hooks/pre-commit`, run it on a scratch repository.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The two files that must name the command word to refuse it.
const RULE_FILES: [&str; 2] = ["tests/no_python.rs", "hooks/pre-commit"];

/// Whether the file name alone marks Python source or Python packaging.
fn name_is_python(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    const SUFFIXES: [&str; 5] = [".py", ".pyi", ".pyw", ".pyx", ".ipynb"];
    const NAMES: [&str; 6] = [
        "pyproject.toml",
        "setup.cfg",
        "Pipfile",
        "Pipfile.lock",
        "tox.ini",
        ".python-version",
    ];
    SUFFIXES.iter().any(|suffix| name.ends_with(suffix))
        || NAMES.contains(&name)
        || (name.starts_with("requirements") && name.ends_with(".txt"))
}

/// Whether the line holds the interpreter's command word: `python` with an optional version,
/// as a word of its own. A longer word that only contains it is another word.
fn line_calls_python(line: &str) -> bool {
    const WORD: &str = "python";
    let in_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut from = 0;
    while let Some(at) = line[from..].find(WORD) {
        let start = from + at;
        let end = start + WORD.len();
        let before = line[..start].chars().next_back();
        let version = line[end..].trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
        if !before.is_some_and(in_word) && !version.chars().next().is_some_and(in_word) {
            return true;
        }
        from = end;
    }
    false
}

/// The files to read, relative to `root`. A git checkout, a tree with a `.git` of its own, is
/// read as git lists it: the files git tracks or would add. A tree with none is walked: every
/// file outside `.git` and `target`. A checkout is never walked, since the walk reads the
/// files git ignores and would hide that git failed; and git is never asked of a tree with no
/// `.git`, since it would answer for a repository that stands above the tree.
fn files(root: &Path) -> Result<Vec<PathBuf>, String> {
    if !root.is_dir() {
        return Err(format!(
            "the tree {} is no directory; `cargo test` names the tree to the run",
            root.display()
        ));
    }
    if root.join(".git").symlink_metadata().is_err() {
        return Ok(walked(root));
    }
    listed_by_git(root).map_err(|error| {
        format!(
            "git could not list the files of the checkout {}: {error}",
            root.display()
        )
    })
}

/// `listed_by_git` returns tracked paths and non-ignored untracked paths relative to `root`.
/// A launch error or unsuccessful exit yields what git or the launch said.
fn listed_by_git(root: &Path) -> Result<Vec<PathBuf>, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .output()
        .map_err(|error| format!("git did not start: {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().into());
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .collect())
}

/// `walked` returns file paths relative to `root` and skips the top-level `.git` and `target`
/// directories.
fn walked(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![PathBuf::new()];
    while let Some(dir) = pending.pop() {
        let entries = fs::read_dir(root.join(&dir)).expect("a readable directory");
        for entry in entries {
            let entry = entry.expect("a readable entry");
            let path = dir.join(entry.file_name());
            let kind = entry.file_type().expect("an entry's type");
            if kind.is_dir() {
                if path != Path::new(".git") && path != Path::new("target") {
                    pending.push(path);
                }
            } else {
                found.push(path);
            }
        }
    }
    found
}

/// `findings` reads `files` relative to `root` and returns one line per rule violation.
fn findings(root: &Path, files: Vec<PathBuf>) -> Vec<String> {
    let mut found = Vec::new();
    for path in files {
        let shown = path.display();
        if name_is_python(&path) {
            found.push(format!("{shown}: a Python file"));
            continue;
        }
        if RULE_FILES.iter().any(|rule| path == Path::new(rule)) {
            continue;
        }
        // A file that is absent from the checkout or is not text holds no line to read.
        let Ok(text) = fs::read_to_string(root.join(&path)) else {
            continue;
        };
        for (index, line) in text.lines().enumerate() {
            if line_calls_python(line) {
                let what = if index == 0 && line.starts_with("#!") {
                    "starts under a Python interpreter"
                } else {
                    "calls a Python interpreter"
                };
                found.push(format!("{shown}:{}: {what}", index + 1));
            }
        }
    }
    found.sort();
    found
}

/// The tree under test: the package's directory as Cargo names it to the running test. Cargo
/// reuses a test binary that was built from another copy of the tree, so the name compiled into
/// the binary can be that copy's; it serves only a run outside Cargo, which names no tree.
fn tree() -> PathBuf {
    std::env::var_os("CARGO_MANIFEST_DIR")
        .map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")), PathBuf::from)
}

#[test]
fn the_tree_holds_no_python() {
    let root = tree();
    let files = files(&root).unwrap_or_else(|error| panic!("{error}"));
    let found = findings(&root, files);
    assert!(
        found.is_empty(),
        "the project holds no Python; write it in Rust, or in shell for a short script:\n{}",
        found.join("\n")
    );
}

#[test]
fn a_python_name_is_refused_and_a_near_name_is_kept() {
    for name in [
        "tool.py",
        "deep/dir/stub.pyi",
        "notes.ipynb",
        "pyproject.toml",
        "requirements-dev.txt",
        ".python-version",
    ] {
        assert!(name_is_python(Path::new(name)), "{name} is refused");
    }
    for name in ["copy.rs", "happy", "notes.pyc.md", "requirements.md", "py"] {
        assert!(!name_is_python(Path::new(name)), "{name} is kept");
    }
}

#[test]
fn the_command_word_is_refused_and_a_longer_word_is_kept() {
    for line in [
        "#!/usr/bin/env python3",
        "python tool",
        "exec python3.12 -c 'print(1)'",
        "Command::new(\"python3\")",
        "run `python`.",
    ] {
        assert!(line_calls_python(line), "{line:?} is refused");
    }
    for line in [
        "The project holds no Python.",
        "a pythonic name",
        "cpython_abi",
        "python3x",
        "",
    ] {
        assert!(!line_calls_python(line), "{line:?} is kept");
    }
}

/// The name of a case's tree: a directory of the test's own under Cargo's test directory.
fn named(case: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("no-python-{}-{case}", std::process::id()))
}

/// Lays the case's tree with `files`, each a path and its text, and returns its directory.
/// `create_dir` refuses a name that stands, so no earlier tree is reused.
fn made(case: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = named(case);
    fs::create_dir(&root).expect("a directory of the test's own");
    lay(&root, files);
    root
}

/// Writes `files`, each a path and its text, under `root`.
fn lay(root: &Path, files: &[(&str, &str)]) {
    for (path, text) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().expect("a file's directory")).expect("a directory");
        fs::write(path, text).expect("a file");
    }
}

/// Holds `command`'s git to the repository of its own directory and to git's defaults: it
/// reads no configuration of the user or of the host, and none of the variables by which a
/// git around the test run, as around a hook, names its own repository and index.
fn alone(command: &mut Command) -> &mut Command {
    for name in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_COMMON_DIR",
    ] {
        command.env_remove(name);
    }
    command
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
}

/// Runs git with `args` in the scratch `repository` and fails the test where git fails.
fn git(repository: &Path, args: &[&str]) {
    let output = alone(Command::new("git").current_dir(repository).args(args))
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Runs the tree's commit hook where git runs it, at the top of `repository`'s work tree, and
/// returns its status and the lines of its error stream.
fn hook(repository: &Path) -> (Option<i32>, Vec<String>) {
    let output = alone(Command::new(tree().join("hooks/pre-commit")).current_dir(repository))
        .output()
        .expect("the hook runs");
    let lines = String::from_utf8_lossy(&output.stderr)
        .lines()
        .map(String::from)
        .collect();
    (output.status.code(), lines)
}

/// Runs `the_tree_holds_no_python` alone in a second process of this test binary, with `root`
/// named as Cargo names the tree to a running test. Returns whether the test passed, and what
/// the process printed.
fn checked(root: &Path) -> (bool, String) {
    let output = Command::new(std::env::current_exe().expect("the test binary's path"))
        .args(["--exact", "the_tree_holds_no_python"])
        .env("CARGO_MANIFEST_DIR", root)
        .output()
        .expect("the test binary runs");
    let mut printed = String::from_utf8_lossy(&output.stdout).into_owned();
    printed.push_str(&String::from_utf8_lossy(&output.stderr));
    (output.status.success(), printed)
}

#[test]
fn a_made_tree_with_python_gives_one_line_for_each_breach() {
    let root = made(
        "breaches",
        &[
            ("tools/count.py", "print(1)\n"),
            ("run.sh", "#!/bin/sh\npython3 tools/count\n"),
            ("start", "#!/usr/bin/env python3\n"),
            ("kept.sh", "#!/bin/sh\necho done\n"),
        ],
    );
    let found = findings(&root, walked(&root));
    fs::remove_dir_all(&root).expect("the directory removed");
    assert_eq!(
        found,
        [
            "run.sh:2: calls a Python interpreter",
            "start:1: starts under a Python interpreter",
            "tools/count.py: a Python file",
        ]
    );
}

/// Cargo reuses a test binary that was built from another copy of the tree, so the tree named
/// at the build is not the tree under test. The breach stands only in the tree named to the run.
#[test]
fn the_tree_read_is_the_one_cargo_names_at_run_time() {
    let root = made("named", &[("run.sh", "#!/bin/sh\npython3 tools/count\n")]);
    let (passed, printed) = checked(&root);
    fs::remove_dir_all(&root).expect("the directory removed");
    assert!(!passed, "the check read another tree:\n{printed}");
    assert!(
        printed.contains("run.sh:2: calls a Python interpreter"),
        "{printed}"
    );
}

/// The tree's `.git` names no repository, so git refuses to list it and looks no further up.
/// A walk in its place would read another set of files and hide that git failed.
#[test]
fn a_checkout_that_git_cannot_list_fails_the_check_and_is_not_walked() {
    let root = made(
        "unlisted",
        &[
            (".git", "gitdir: nowhere\n"),
            ("kept.sh", "#!/bin/sh\necho done\n"),
        ],
    );
    let (passed, printed) = checked(&root);
    fs::remove_dir_all(&root).expect("the directory removed");
    assert!(!passed, "the check passed on a walk:\n{printed}");
    assert!(
        printed.contains("git could not list the files of the checkout"),
        "{printed}"
    );
}

#[test]
fn a_tree_that_does_not_stand_fails_the_check_with_the_tree_named() {
    let root = named("absent");
    let (passed, printed) = checked(&root);
    assert!(!passed, "the check passed with no tree to read:\n{printed}");
    assert!(
        printed.contains(&format!("{} is no directory", root.display())),
        "{printed}"
    );
}

/// The hook reads the staged names from git. In its plain listing git puts a name with a
/// letter outside ASCII, or with a double quote, between quotes, which hides the name's end;
/// two of the names here are of that kind.
#[test]
fn the_hook_refuses_each_staged_python_name_and_passes_the_others() {
    let kept = [
        ("kept.sh", "#!/bin/sh\necho done\n"),
        ("notes/py", "prose\n"),
        ("requirements.md", "prose\n"),
    ];
    let refused = [
        ("na\u{ef}ve.py", "print(1)\n"),
        ("we\"ird.py", "print(1)\n"),
        ("tools/count.py", "print(1)\n"),
        ("deep/requirements-dev.txt", "\n"),
        ("pyproject.toml", "\n"),
    ];
    let repository = made("hook", &kept);
    git(&repository, &["init", "--quiet"]);
    git(&repository, &["add", "--all"]);
    let passed = hook(&repository);
    lay(&repository, &refused);
    git(&repository, &["add", "--all"]);
    let (status, lines) = hook(&repository);
    fs::remove_dir_all(&repository).expect("the directory removed");

    assert_eq!(passed, (Some(0), Vec::new()), "no Python name is staged");
    assert_eq!(status, Some(1), "{lines:?}");
    assert!(lines[0].starts_with("pre-commit: "), "{lines:?}");
    let mut listed: Vec<&str> = lines[1..].iter().map(String::as_str).collect();
    listed.sort_unstable();
    let mut expected: Vec<&str> = refused.iter().map(|(name, _)| *name).collect();
    expected.sort_unstable();
    assert_eq!(listed, expected);
}
