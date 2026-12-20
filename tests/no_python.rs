//! The project holds no Python. This check reads every file of the tree that git does not
//! ignore and fails on a Python file, a file of Python packaging, a script that starts under a
//! Python interpreter, and a line that calls one. Prose names the language with a capital
//! letter; the command word in small letters is what the check refuses.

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

/// The files to read, relative to `root`: those git tracks or would add, or every file outside
/// `.git` and `target` where `root` is no git checkout.
fn files(root: &Path) -> Vec<PathBuf> {
    listed_by_git(root).unwrap_or_else(|| walked(root))
}

/// `listed_by_git` returns tracked paths and non-ignored untracked paths relative to `root`.
/// A launch error or unsuccessful exit yields `None`.
fn listed_by_git(root: &Path) -> Option<Vec<PathBuf>> {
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
        .ok()
        .filter(|output| output.status.success())?;
    Some(
        String::from_utf8_lossy(&output.stdout)
            .split('\0')
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
            .collect(),
    )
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

#[test]
fn the_tree_holds_no_python() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let found = findings(root, files(root));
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

#[test]
fn a_made_tree_with_python_gives_one_line_for_each_breach() {
    let root =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("no-python-{}", std::process::id()));
    fs::create_dir(&root).expect("a directory of the test's own");
    fs::create_dir(root.join("tools")).expect("a directory");
    fs::write(root.join("tools/count.py"), "print(1)\n").expect("a file");
    fs::write(root.join("run.sh"), "#!/bin/sh\npython3 tools/count\n").expect("a file");
    fs::write(root.join("start"), "#!/usr/bin/env python3\n").expect("a file");
    fs::write(root.join("kept.sh"), "#!/bin/sh\necho done\n").expect("a file");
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
