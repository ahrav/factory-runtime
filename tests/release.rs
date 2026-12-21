//! The release's manifest, `release/contract-release.json`, held to the tree that holds it: each
//! part it names stands, its contract version is the shipped request's `version`, and the lock
//! file reads at its sum. The rules are what a release must hold, as `docs/RELEASING.md` states
//! them; the test reads the tree's own files alone and follows no path out of the tree.

use serde_json::{Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const MANIFEST: &str = "release/contract-release.json";
/// The manifest's members, in its order: the contract's version, then the four parts, then the
/// pinned build.
const PARTS: [&str; 4] = [
    "contract",
    "fixtures",
    "reference_client",
    "conformance_tests",
];
const BUILD: [&str; 2] = ["path", "sha256"];
/// The file whose sum pins the build.
const LOCK: &str = "Cargo.lock";

/// The tree's root, the package's directory, made whole by `canonicalize` so that a part's path
/// can be held inside it as the path resolves.
fn tree() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .canonicalize()
        .expect("the package's directory resolves")
}

/// The faults of a part's path: one that is not relative, or holds an empty part or a part `.`
/// or `..` anywhere, or that resolves outside the tree, or names neither a regular file nor a
/// directory that holds one.
fn path_faults(name: &str, value: &Value) -> Vec<String> {
    let Some(path) = value.as_str() else {
        return vec![format!(
            "{name}: expected a path as a string, found {value}"
        )];
    };
    let plain = path
        .split('/')
        .all(|part| !part.is_empty() && part != "." && part != "..");
    if !plain {
        return vec![format!(
            "{name}: {path:?} is not a relative path of plain parts: no leading /, no empty part, \
             no part . or .."
        )];
    }
    let tree = tree();
    let resolved = match tree.join(path).canonicalize() {
        Ok(resolved) => resolved,
        Err(error) => return vec![format!("{name}: {path} names nothing in the tree: {error}")],
    };
    if !resolved.starts_with(&tree) {
        return vec![format!("{name}: {path} resolves outside the tree")];
    }
    if resolved.is_file() || holds_a_file(&resolved) {
        Vec::new()
    } else {
        vec![format!(
            "{name}: {path} is neither a file nor a directory that holds one"
        )]
    }
}

/// Whether `dir` is a directory with a regular file directly in it.
fn holds_a_file(dir: &Path) -> bool {
    fs::read_dir(dir).is_ok_and(|entries| {
        entries
            .filter_map(Result::ok)
            .any(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
    })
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

/// The sum of `file` in lower-case hex, as the program `sha256sum` prints it.
fn sha256(file: &Path) -> String {
    let output = Command::new("sha256sum")
        .arg(file)
        .output()
        .expect("the program sha256sum, a prerequisite in the README, runs");
    assert!(
        output.status.success(),
        "sha256sum {}: {output:?}",
        file.display()
    );
    let text = String::from_utf8(output.stdout).expect("sha256sum prints text");
    text.split_whitespace()
        .next()
        .expect("sha256sum prints a sum")
        .to_owned()
}

/// Whether `sum` is 64 lower-case hex digits.
fn is_sum(sum: &str) -> bool {
    sum.len() == 64
        && sum
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The manifest of the tree: exactly its six members; each of the four parts a plain relative
/// path to a file, or to a directory that holds one, inside the tree; `contract_version` the
/// `version` of the shipped request that `fixtures` names; `build` the lock file with its sum,
/// 64 lower-case hex digits, which `sha256sum` prints for it. Every fault is listed, with the sum
/// to write where the sum is the fault.
#[test]
fn the_manifest_names_parts_that_stand_and_the_lock_file_at_its_sum() {
    let tree = tree();
    let text = fs::read_to_string(tree.join(MANIFEST)).expect("the manifest reads");
    let manifest: Value = serde_json::from_str(&text).expect("the manifest is one JSON value");
    let manifest = manifest
        .as_object()
        .expect("the manifest is one JSON object");
    let mut names = vec!["contract_version"];
    names.extend(PARTS);
    names.push("build");
    let mut faults = member_faults(manifest, &names, "");

    let mut readable = Vec::new();
    for part in PARTS {
        if let Some(value) = manifest.get(part) {
            let found = path_faults(part, value);
            if found.is_empty() {
                readable.push(part);
            }
            faults.extend(found);
        }
    }

    // The shipped request is read only where its path passed, so no read leaves the tree.
    let shipped = readable
        .contains(&"fixtures")
        .then(|| manifest.get("fixtures").and_then(Value::as_str))
        .flatten()
        .and_then(|path| fs::read_to_string(tree.join(path)).ok())
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|request| request.get("version").cloned());
    match (manifest.get("contract_version"), shipped) {
        (Some(Value::String(version)), Some(Value::Number(shipped)))
            if *version == shipped.to_string() => {}
        (_, None) => faults.push(
            "contract_version: no version read from a request at the path that fixtures names"
                .to_owned(),
        ),
        (version, Some(shipped)) => faults.push(format!(
            "contract_version: {version:?} is not the shipped request's version {shipped}, as a \
             string"
        )),
    }

    let lock = tree.join(LOCK);
    let sum = sha256(&lock);
    println!("the sum of {LOCK} to write in build.sha256: {sum}");
    match manifest.get("build").and_then(Value::as_object) {
        None => faults.push("build: expected an object of path and sha256".to_owned()),
        Some(build) => {
            faults.extend(member_faults(build, &BUILD, "build."));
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
