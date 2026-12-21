//! These tests isolate step 1 of `./check.sh` to verify pin validation against
//! `docs/VERSIONS.md`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[allow(dead_code)]
mod common;

const STEP_2: &str = "# 2. The three checks.";
const FILES: [&str; 4] = [
    "check.sh",
    "rust-toolchain.toml",
    "Cargo.lock",
    "docs/VERSIONS.md",
];

/// Builds the case's copy of the files in a new directory under Cargo's per-package test
/// directory. `create_dir` fails on a directory that stands, so no earlier one is reused.
fn copy(case: &str) -> PathBuf {
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("pins-{}-{case}", std::process::id()));
    fs::create_dir(&dir).expect("a new directory for the copy");
    fs::create_dir(dir.join("docs")).expect("the copy's docs directory");
    let tree = common::tree();
    for file in FILES {
        fs::copy(tree.join(file), dir.join(file)).expect("the copy of a file");
    }
    let script = fs::read_to_string(dir.join("check.sh")).expect("check.sh");
    let end = script.find(STEP_2).expect("check.sh has its step 2");
    fs::write(dir.join("check.sh"), &script[..end]).expect("the copy of check.sh");
    dir
}

fn moved(dir: &Path, file: &str, from: &str, to: &str) {
    let text = fs::read_to_string(dir.join(file)).expect("a copied file");
    assert!(text.contains(from), "{file} holds {from}");
    fs::write(dir.join(file), text.replacen(from, to, 1)).expect("the moved pin");
}

fn step_1(dir: &Path, rustc: Option<&Path>) -> (Option<i32>, String) {
    let mut command = Command::new("bash");
    command.arg(dir.join("check.sh")).env_remove("RUSTC");
    if let Some(rustc) = rustc {
        command.env("RUSTC", rustc);
    }
    let output = command.output().expect("bash runs");
    let _ = fs::remove_dir_all(dir);
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stderr).into(),
    )
}

#[test]
fn the_unmoved_pins_pass_step_1() {
    let (status, stderr) = step_1(&copy("unmoved"), None);
    assert_eq!(status, Some(0), "{stderr}");
}

#[test]
fn each_moved_pin_fails_step_1_with_the_pin_named() {
    let arm64 = "d6888a596f677a4b73bdba975a696c3f94a83d8254e5f92b0d760d5c3d9b5715";
    let amd64 = "ea538f63d02a457e00780411768fd0eedaef4077b8c232db2293c7ce6b8250d4";
    let sdk = "name = \"temporalio-sdk\"\nversion = \"1.4.0\"";
    let client = "name = \"temporalio-client\"\nversion = \"1.4.0\"";
    let cases: [(&str, &str, &str, String, &str); 9] = [
        (
            "toolchain",
            "rust-toolchain.toml",
            "\"1.99.0\"",
            "\"1.99.1\"".into(),
            "the pin `rust 1.99.1` is not in",
        ),
        (
            "server",
            "check.sh",
            "TEMPORAL_VERSION=1.32.4",
            "TEMPORAL_VERSION=1.32.5".into(),
            "the pin `temporal-server 1.32.5` is not in",
        ),
        (
            "postgres-prefix",
            "check.sh",
            "POSTGRES_MAJOR=17",
            "POSTGRES_MAJOR=1".into(),
            "the pin `postgresql 1` is not in",
        ),
        (
            "amd64-sum",
            "check.sh",
            &format!("AMD64={amd64}"),
            format!("AMD64={arm64}"),
            "the pin linux_amd64 `d6888a59",
        ),
        (
            "arm64-sum",
            "check.sh",
            &format!("ARM64={arm64}"),
            format!("ARM64={amd64}"),
            "the pin linux_arm64 `ea538f63",
        ),
        (
            "sdk",
            "Cargo.lock",
            sdk,
            sdk.replace("1.4.0", "1.4.1"),
            "the pin `temporalio-sdk 1.4.1` is not in",
        ),
        (
            "client",
            "Cargo.lock",
            client,
            client.replace("1.4.0", "1.4.1"),
            "the pin `temporalio-client 1.4.1` is not in",
        ),
        (
            "sdk-twice",
            "Cargo.lock",
            sdk,
            format!("{}\n\n[[package]]\n{sdk}", sdk.replace("1.4.0", "1.5.0")),
            "Cargo.lock holds temporalio-sdk at no version or at several: 1.5.0 1.4.0",
        ),
        (
            "two-channels",
            "rust-toolchain.toml",
            "channel = \"1.99.0\"",
            "channel = \"1.99.0\"\nchannel = \"1.98.0\"".into(),
            "rust-toolchain.toml names no channel, or several",
        ),
    ];
    for (case, file, from, to, named) in cases {
        let dir = copy(case);
        moved(&dir, file, from, &to);
        let (status, stderr) = step_1(&dir, None);
        assert_eq!(status, Some(1), "{case}: {stderr}");
        assert!(
            stderr.contains(named),
            "{case} names no {named:?}: {stderr}"
        );
    }
}

#[test]
fn a_toolchain_in_use_at_another_version_fails_step_1() {
    let dir = copy("rustc");
    let rustc = dir.join("rustc");
    fs::write(
        &rustc,
        "#!/bin/sh\necho 'rustc 1.99.1 (0000000 2026-01-01)'\n",
    )
    .expect("the stub");
    let chmod = Command::new("chmod")
        .arg("+x")
        .arg(&rustc)
        .status()
        .expect("chmod runs");
    assert!(chmod.success());
    let (status, stderr) = step_1(&dir, Some(&rustc));
    assert_eq!(status, Some(1), "{stderr}");
    assert!(
        stderr.contains("the toolchain in use is rustc 1.99.1"),
        "{stderr}"
    );
}
