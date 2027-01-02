//! A commit names the model that wrote it. The publisher reads that line ahead of each release, so the hook that writes it runs here on a
//! scratch repository.

use std::path::{Path, PathBuf};
use std::process::Command;

fn tree() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

struct Repository(PathBuf);

impl Repository {
    fn new(case: &str) -> Self {
        let top = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("author-{case}"));
        let _ = std::fs::remove_dir_all(&top);
        std::fs::create_dir_all(&top).unwrap();
        let made = Repository(top);
        assert!(made.git(None, &["init", "-q", "-b", "main"]).0);
        made
    }

    /// Git with the hooks of this tree, and MODEL as the session's word.
    fn git(&self, model: Option<&str>, words: &[&str]) -> (bool, String) {
        let mut git = Command::new("git");
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("GIT_") {
                git.env_remove(name);
            }
        }
        git.env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_EDITOR", "true")
            .env_remove("PI_MODEL");
        if let Some(model) = model {
            git.env("PI_MODEL", model);
        }
        git.args(["-c", "user.name=a", "-c", "user.email=a@b", "-c"]);
        git.arg(format!("core.hooksPath={}", tree().join("hooks").display()));
        let out = git.args(words).current_dir(&self.0).output().unwrap();
        (out.status.success(), String::from_utf8(out.stdout).unwrap())
    }

    fn commit(&self, model: Option<&str>, file: &str, text: &str) {
        std::fs::write(self.0.join(file), text).unwrap();
        assert!(self.git(None, &["add", "-A"]).0);
        assert!(self.git(model, &["commit", "-q", "-m", text]).0);
    }

    /// The values of `Written-by` in the last commit.
    fn names(&self) -> Vec<String> {
        let form = "--format=%(trailers:key=Written-by,valueonly)";
        let (_, told) = self.git(None, &["log", "-1", form]);
        let told = told.lines().filter(|line| !line.is_empty());
        told.map(str::to_owned).collect()
    }
}

/// What a commit with TEXT says.
fn names(case: &str, model: Option<&str>, text: &str) -> Vec<String> {
    let made = Repository::new(case);
    made.commit(model, "one", text);
    made.names()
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

/// Rejects a hook that names the session which only moves a commit.
#[test]
fn a_rebase_and_a_cherry_pick_name_nobody() {
    let made = Repository::new("moved");
    made.commit(None, "first", "first");
    assert!(made.git(None, &["checkout", "-q", "-b", "side"]).0);
    made.commit(None, "two", "two");
    made.commit(Some("other.model-2"), "three", "three");
    assert!(made.git(None, &["checkout", "-q", "main"]).0);
    made.commit(None, "four", "four");
    let session = Some("maker.model-1");
    assert!(made.git(session, &["cherry-pick", "side~1"]).0);
    assert!(made.names().is_empty());
    assert!(made.git(None, &["reset", "-q", "--hard", "HEAD~1"]).0);
    assert!(made.git(session, &["rebase", "-q", "main", "side"]).0);
    assert_eq!(made.names(), ["other.model-2"]);
    assert!(made.git(None, &["reset", "-q", "--hard", "HEAD~1"]).0);
    assert!(made.names().is_empty());
}

/// Rejects a hook that takes the one who solved a conflict for the author.
#[test]
fn a_rebase_behind_a_conflict_names_nobody() {
    let made = Repository::new("conflict");
    made.commit(None, "one", "first");
    assert!(made.git(None, &["checkout", "-q", "-b", "side"]).0);
    made.commit(None, "one", "two");
    assert!(made.git(None, &["checkout", "-q", "main"]).0);
    made.commit(None, "one", "three");
    let session = Some("maker.model-1");
    assert!(!made.git(session, &["rebase", "-q", "main", "side"]).0);
    std::fs::write(made.0.join("one"), "both").unwrap();
    assert!(made.git(None, &["add", "-A"]).0);
    assert!(made.git(session, &["rebase", "--continue"]).0);
    assert!(made.names().is_empty());
}

/// The one who amends wrote a part of it, and nobody knows who wrote the rest.
#[test]
fn an_amend_keeps_what_the_commit_says() {
    let made = Repository::new("amend");
    let amend = ["commit", "-q", "--amend", "--no-edit", "--allow-empty"];
    made.commit(None, "one", "one");
    assert!(made.git(Some("maker.model-1"), &amend).0);
    assert!(made.names().is_empty());
    made.commit(Some("other.model-2"), "two", "two");
    assert!(made.git(Some("maker.model-1"), &amend).0);
    assert_eq!(made.names(), ["other.model-2"]);
    let anew = ["commit", "-q", "--amend", "--allow-empty", "-m", "again"];
    assert!(made.git(Some("maker.model-1"), &anew).0);
    assert!(made.names().is_empty());
}

/// Rejects a hook that puts its line ahead of a divider, where git reads no trailer.
#[test]
fn a_message_with_a_divider_has_its_line_at_the_end() {
    let text = "one\n\nabove\n\n---\n\nbelow";
    assert_eq!(
        names("divider", Some("maker.model-1"), text),
        ["maker.model-1"]
    );
}

/// A merge that stopped at a conflict has the text of two authors, and the one who ends it writes his name by hand.
#[test]
fn a_merge_that_a_hand_ends_names_nobody_by_itself() {
    let made = Repository::new("merge");
    made.commit(None, "one", "first");
    assert!(made.git(None, &["checkout", "-q", "-b", "side"]).0);
    made.commit(None, "one", "two");
    assert!(made.git(None, &["checkout", "-q", "main"]).0);
    made.commit(None, "one", "three");
    assert!(!made.git(Some("maker.model-1"), &["merge", "-q", "side"]).0);
    made.commit(Some("maker.model-1"), "one", "both");
    assert!(made.names().is_empty());
}

/// Rejects a hook that takes the words of a message for those of the call, or its first line for a comment.
#[test]
fn a_message_can_speak_of_an_amend_or_begin_with_a_number() {
    for (case, text) in [("word", "say what --amend does"), ("number", "#475: one")] {
        assert_eq!(names(case, Some("maker.model-1"), text), ["maker.model-1"]);
    }
}

#[test]
fn a_squash_names_nobody_by_itself() {
    let made = Repository::new("squash");
    made.commit(None, "first", "first");
    assert!(made.git(None, &["checkout", "-q", "-b", "side"]).0);
    made.commit(None, "two", "two");
    assert!(made.git(None, &["checkout", "-q", "main"]).0);
    let session = Some("maker.model-1");
    assert!(made.git(session, &["merge", "-q", "--squash", "side"]).0);
    assert!(made.git(session, &["commit", "-q", "-m", "all"]).0);
    assert!(made.names().is_empty());
}

#[test]
fn a_commit_without_a_message_is_refused_as_before() {
    let made = Repository::new("empty");
    std::fs::write(made.0.join("one"), "1").unwrap();
    assert!(made.git(None, &["add", "-A"]).0);
    assert!(
        !made
            .git(Some("maker.model-1"), &["commit", "-q", "-m", ""])
            .0
    );
    // The editor of these tests leaves the message as it is.
    for words in [&["commit", "-q"][..], &["commit", "-q", "-v"]] {
        assert!(!made.git(Some("maker.model-1"), words).0);
    }
    let strips = ["commit", "-q", "--cleanup=strip", "-m", "# one"];
    assert!(!made.git(Some("maker.model-1"), &strips).0);
    assert!(made.git(None, &["config", "commit.cleanup", "strip"]).0);
    let strips = ["commit", "-q", "-m", "# one"];
    assert!(!made.git(Some("maker.model-1"), &strips).0);
}
