//! A commit names the model that wrote it. The publisher reads that line ahead of each release, so the hook that writes it runs here on a
//! scratch repository.

use std::path::{Path, PathBuf};
use std::process::Command;

fn tree() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The values of `Written-by` in the message of a commit that git made from TEXT, with MODEL as the session's word.
fn names(case: &str, model: Option<&str>, text: &str) -> Vec<String> {
    let top = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("author-{case}"));
    let _ = std::fs::remove_dir_all(&top);
    std::fs::create_dir_all(&top).unwrap();
    let git = |words: &[&str]| {
        let mut git = Command::new("git");
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("GIT_") {
                git.env_remove(name);
            }
        }
        git.env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env_remove("PI_MODEL");
        if let Some(model) = model {
            git.env("PI_MODEL", model);
        }
        git.args(["-c", "user.name=a", "-c", "user.email=a@b", "-c"]);
        git.arg(format!("core.hooksPath={}", tree().join("hooks").display()));
        let out = git.args(words).current_dir(&top).output().unwrap();
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    git(&["init", "-q"]);
    git(&["commit", "-q", "--allow-empty", "-m", text]);
    let told = git(&["log", "-1", "--format=%(trailers:key=Written-by,valueonly)"]);
    let told = told.lines().filter(|line| !line.is_empty());
    told.map(str::to_owned).collect()
}

#[test]
fn a_commit_names_the_model_of_its_session() {
    assert_eq!(
        names("plain", Some("maker.model-1"), "one"),
        ["maker.model-1"]
    );
}

/// Rejects a hook that writes the name of the session over the one that the author gave.
#[test]
fn a_name_that_the_author_gave_stays() {
    let text = "one\n\nWritten-by: other.model-2";
    assert_eq!(
        names("given", Some("maker.model-1"), text),
        ["other.model-2"]
    );
}

#[test]
fn a_commit_outside_a_session_names_nobody() {
    assert!(names("none", None, "one").is_empty());
}
