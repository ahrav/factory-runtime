//! The release's manifest, `release/contract-release.json`, held to the tree that holds it: each
//! part it names stands, its contract version is the `version` of each request that its fixtures
//! take, and the lock file reads at its sum. The rules are what a release must hold, as
//! `docs/RELEASING.md` states them; the test reads the tree's own files alone and follows no
//! path out of the tree.

use serde_json::{Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const MANIFEST: &str = "release/contract-release.json";
/// The four parts, each a path in the tree.
const PARTS: [&str; 4] = [
    "contract",
    "fixtures",
    "reference_client",
    "conformance_tests",
];
/// The file whose sum pins the build.
const LOCK: &str = "Cargo.lock";
/// The requests that the readers take, under the directory that `fixtures` names.
const ACCEPTED: &str = "request/accepted";

/// The tree under test. The runtime `CARGO_MANIFEST_DIR` can select a test tree different from
/// the build tree. When the runtime variable is unset, `tree` uses the build-time value.
fn tree() -> PathBuf {
    std::env::var_os("CARGO_MANIFEST_DIR")
        .map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")), PathBuf::from)
        .canonicalize()
        .expect("the package's directory resolves")
}

/// The fault of a part's path, where it has one: a path that is not relative, or holds an empty
/// part or a part `.` or `..` anywhere, or resolves outside the tree, or names neither a regular
/// file nor a directory that holds one.
fn path_fault(tree: &Path, name: &str, value: &Value) -> Option<String> {
    let Some(path) = value.as_str() else {
        return Some(format!(
            "{name}: expected a path as a string, found {value}"
        ));
    };
    let plain = path
        .split('/')
        .all(|part| !part.is_empty() && part != "." && part != "..");
    if !plain {
        return Some(format!(
            "{name}: {path:?} is not a relative path of plain parts: no leading /, no empty part, \
             no part . or .."
        ));
    }
    let resolved = match tree.join(path).canonicalize() {
        Ok(resolved) => resolved,
        Err(error) => return Some(format!("{name}: {path} names nothing in the tree: {error}")),
    };
    if !resolved.starts_with(tree) {
        return Some(format!("{name}: {path} resolves outside the tree"));
    }
    let holds_a_file = fs::read_dir(&resolved).is_ok_and(|entries| {
        entries
            .filter_map(Result::ok)
            .any(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
    });
    (!resolved.is_file() && !holds_a_file)
        .then(|| format!("{name}: {path} is neither a file nor a directory that holds one"))
}

/// The members of `object` other than `names`, and the names that `object` lacks, each a fault.
fn member_faults(object: &Map<String, Value>, names: &[&str], at: &str) -> Vec<String> {
    let unknown = object
        .keys()
        .filter(|key| !names.contains(&key.as_str()))
        .map(|key| format!("{at}{key}: no member of the manifest"));
    let missing = names
        .iter()
        .filter(|name| !object.contains_key(**name))
        .map(|name| format!("{at}{name}: missing"));
    unknown.chain(missing).collect()
}

/// The `version` of each regular file of `dir`, as JSON writes it, and `none` for a file that
/// reads as no JSON object with a `version`. A link in `dir` is not followed.
fn versions(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| {
            fs::read_to_string(entry.path())
                .ok()
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                .and_then(|request| request.get("version").map(Value::to_string))
                .unwrap_or_else(|| "none".to_owned())
        })
        .collect()
}

/// The sum of the lock file in lower-case hex, as the program `sha256sum` prints it; the file is
/// named relative to the tree, so no character of the tree's own path reaches the output.
fn lock_sum(tree: &Path) -> String {
    let output = Command::new("sha256sum")
        .arg(LOCK)
        .current_dir(tree)
        .output()
        .expect("the program sha256sum, a prerequisite in the README, runs");
    assert!(output.status.success(), "sha256sum {LOCK}: {output:?}");
    let text = String::from_utf8(output.stdout).expect("sha256sum prints text");
    text.split_whitespace()
        .next()
        .expect("sha256sum prints a sum")
        .to_owned()
}

/// Whether `sum` is 64 lower-case hex digits.
fn is_sum(sum: &str) -> bool {
    sum.len() == 64 && sum.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Every fault of the manifest is listed, with the sum to write where the sum is the fault.
#[test]
fn the_manifest_names_parts_that_stand_and_the_lock_file_at_its_sum() {
    let tree = tree();
    // The sum comes first, so a manifest that does not parse still shows the sum to write.
    let sum = lock_sum(&tree);
    println!("the sum of {LOCK} to write in build.sha256: {sum}");
    let text = fs::read_to_string(tree.join(MANIFEST)).expect("the manifest reads");
    let manifest: Value = serde_json::from_str(&text).expect("the manifest is one JSON value");
    let manifest = manifest
        .as_object()
        .expect("the manifest is one JSON object");
    // The manifest's six members: the contract's version, the four parts and the pinned build.
    let members = [&["contract_version"][..], &PARTS, &["build"]].concat();
    let mut faults = member_faults(manifest, &members, "");

    let mut fixtures_stands = false;
    for part in PARTS {
        if let Some(value) = manifest.get(part) {
            let fault = path_fault(&tree, part, value);
            fixtures_stands |= part == "fixtures" && fault.is_none();
            faults.extend(fault);
        }
    }

    // The requests that the fixtures take are read only where their directory passed the rule
    // of a part, so no read leaves the tree.
    let accepted = manifest
        .get("fixtures")
        .and_then(Value::as_str)
        .filter(|_| fixtures_stands)
        .map(|fixtures| format!("{fixtures}/{ACCEPTED}"))
        .filter(|path| path_fault(&tree, "fixtures", &Value::String(path.clone())).is_none());
    let found = accepted.map_or_else(Vec::new, |path| versions(&tree.join(path)));
    match manifest.get("contract_version") {
        Some(Value::String(version))
            if !found.is_empty() && found.iter().all(|found| found == version) => {}
        version => faults.push(format!(
            "contract_version: {version:?} is not, as a string, the version of each request \
             under {ACCEPTED} of the directory that fixtures names, which read {found:?}"
        )),
    }

    match manifest.get("build").and_then(Value::as_object) {
        None => faults.push("build: expected an object of path and sha256".to_owned()),
        Some(build) => {
            faults.extend(member_faults(build, &["path", "sha256"], "build."));
            if build.get("path").and_then(Value::as_str) != Some(LOCK) {
                faults.push(format!("build.path: expected {LOCK:?}"));
            }
            match build.get("sha256").and_then(Value::as_str) {
                Some(written) if !is_sum(written) => faults.push(format!(
                    "build.sha256: {written:?} is not 64 lower-case hex digits; write {sum}"
                )),
                Some(written) if written != sum => faults.push(format!(
                    "build.sha256: {LOCK} reads at {sum}, where the manifest holds {written}; \
                     write {sum}"
                )),
                Some(_) => {}
                None => faults.push(format!("build.sha256: expected a string; write {sum}")),
            }
        }
    }

    assert!(
        faults.is_empty(),
        "{MANIFEST} breaks the rules of a release:\n{}",
        faults.join("\n")
    );
}

/// The package's version, as the first `version` line of the tree's `Cargo.toml` states it.
fn package_version(tree: &Path) -> String {
    let text = fs::read_to_string(tree.join("Cargo.toml")).expect("Cargo.toml reads");
    text.lines()
        .find_map(|line| line.strip_prefix("version = \"")?.strip_suffix('"'))
        .expect("Cargo.toml states the package's version")
        .to_owned()
}

/// The files that a release holds by path, as `docs/RELEASING.md` lists them under "What a
/// release holds", stand in the tree, the notes of the package's version among them: a cut that
/// moves the version and leaves its notes unwritten fails here.
#[test]
fn the_files_of_a_release_stand_with_the_notes_of_the_packages_version() {
    let tree = tree();
    let notes = format!("release/notes/v{}.md", package_version(&tree));
    let files = [
        "README.md",
        "docs/contract/v0.md",
        "docs/RELEASING.md",
        "docs/VERSIONS.md",
        "check.sh",
        MANIFEST,
        "LICENSE",
        notes.as_str(),
    ];
    let missing: Vec<&str> = files
        .into_iter()
        .filter(|file| {
            // A link is no file of the release: its entry is read, and the link is not followed.
            let entry = tree.join(file).symlink_metadata();
            !entry.is_ok_and(|entry| entry.is_file())
        })
        .collect();
    assert!(
        missing.is_empty(),
        "a release holds these files, which do not stand: {missing:?}"
    );
}
