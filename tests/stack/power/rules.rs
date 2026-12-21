//! The four rules of a loss of power, each judged at every crash point of a replay. Each distinct
//! state is laid at the update's own directory and read there by the runtime's own readers.
//!
//! - `whole`: a result that stands is one that `UpdateResult::read` accepts.
//! - `evidence`: the evidence that a result names stands and holds text by the process runner's
//!   rule, read by a run of a copy of it through the runner, since the rule is private.
//! - `target`: where a result reads `completed`, the shipped verifier, run by the process runner
//!   on the request's verifier instruction, passes on the state's target.
//! - `published`: the instruction of the owner or the successor, or the result, that the runtime
//!   published by a link stands with its bytes in every state from the crash point behind the
//!   first sync of its directory that follows the link, and at the record's end.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use factory_runtime::update::{run, verifier_instruction, Outcome, Request, UpdateResult};

use super::states::{Replay, Tree};

/// A working value: how long one run of the process runner may take while it judges a state.
const LIMIT: Duration = Duration::from_secs(60);

/// The runner's command that copies the evidence its first word names to the evidence it is
/// given.
const COPY: &str = "cat -- \"$0\" >\"$2\"";

/// The judge of one update's states: the update's directory, its request, a directory of the
/// judge's own outside the update's, and the shipped verifier.
pub struct Judge {
    pub root: PathBuf,
    pub request: Request,
    pub scratch: PathBuf,
    pub verifier: PathBuf,
}

/// The counts of the states, each state counted at each crash point that names it, and each
/// broken rule with the crash point of its first broken state.
#[derive(Default)]
pub struct Judged {
    pub stands: usize,
    pub completed: usize,
    pub evidence: usize,
    pub published: usize,
    pub broken: BTreeMap<&'static str, usize>,
}

/// What one state, laid, says to the rules that read it.
#[derive(Clone, Copy)]
struct Read {
    stands: bool,
    whole: bool,
    completed: bool,
    names_evidence: bool,
    evidence: bool,
    target: bool,
}

impl Judge {
    /// The names, relative to the update's directory, whose links publish: the result and the
    /// instructions of the owner and the successor.
    pub fn names(&self) -> Vec<String> {
        let request = &self.request;
        let names = [
            request.result().to_path_buf(),
            request.instruction(request.owner()),
            request.instruction(request.successor()),
        ];
        names
            .iter()
            .filter_map(|path| self.relative(path))
            .collect()
    }

    fn relative(&self, path: &Path) -> Option<String> {
        Some(path.strip_prefix(&self.root).ok()?.to_str()?.to_owned())
    }

    pub fn judge(&self, replay: &Replay) -> Judged {
        let (mut read, mut judged) = (vec![None; replay.states.len()], Judged::default());
        for (point, ids) in replay.points.iter().enumerate() {
            for &id in ids {
                let tree = &replay.states[id];
                let state: Read = *read[id].get_or_insert_with(|| self.read(tree));
                let publications = replay
                    .published
                    .iter()
                    .filter(|(_, _, from)| point >= *from);
                let publications: Vec<_> = publications.collect();
                let kept = |(name, bytes, _): &&(String, Vec<u8>, usize)| {
                    tree.get(name)
                        .is_some_and(|file| file.as_ref() == Some(bytes))
                };
                let rules = [
                    ("whole", state.whole),
                    ("evidence", state.evidence),
                    ("target", state.target),
                    ("published", publications.iter().all(kept)),
                ];
                for (rule, _) in rules.into_iter().filter(|(_, held)| !held) {
                    judged.broken.entry(rule).or_insert(point);
                }
                judged.stands += usize::from(state.stands);
                judged.completed += usize::from(state.completed);
                judged.evidence += usize::from(state.names_evidence);
                judged.published += usize::from(!publications.is_empty());
            }
        }
        judged
    }

    /// Lays `tree` at the update's directory and reads it by the four rules' readers.
    fn read(&self, tree: &Tree) -> Read {
        self.lay(tree);
        let path = self.request.result();
        let stands = path.symlink_metadata().is_ok();
        let read = UpdateResult::read(path);
        let whole = !stands || read.is_ok();
        let result = read.ok();
        let completed = result
            .as_ref()
            .is_some_and(|r| r.outcome == Outcome::Completed);
        let evidence = result.and_then(|result| result.evidence);
        Read {
            stands,
            whole,
            completed,
            names_evidence: evidence.is_some(),
            evidence: evidence.is_none_or(|path| self.holds_text(tree, &path)),
            target: !completed || self.passes(),
        }
    }

    fn lay(&self, tree: &Tree) {
        for entry in fs::read_dir(&self.root).expect("list the update's directory") {
            let path = entry.expect("an entry").path();
            let removed = match path.symlink_metadata().expect("an entry's type").is_dir() {
                true => fs::remove_dir_all(&path),
                false => fs::remove_file(&path),
            };
            removed.expect("clear the update's directory");
        }
        for (path, file) in tree {
            let at = self.root.join(path);
            match file {
                Some(bytes) => fs::write(at, bytes),
                None => fs::create_dir(at),
            }
            .expect("lay a state");
        }
    }

    /// Whether the evidence at `path` stands in `tree` and a run of a copy of it through the
    /// process runner passes.
    fn holds_text(&self, tree: &Tree, path: &Path) -> bool {
        let Some(Some(bytes)) = self.relative(path).and_then(|path| tree.get(&path)) else {
            return false;
        };
        let copy = self.scratch.join("evidence.md");
        fs::write(&copy, bytes).expect("copy the evidence");
        let command = [
            OsStr::new("sh"),
            OsStr::new("-c"),
            OsStr::new(COPY),
            copy.as_os_str(),
        ];
        run(&command, "", &self.scratch.join("runs"), LIMIT).is_ok()
    }

    /// Whether the shipped verifier passes on the state that is laid.
    fn passes(&self) -> bool {
        let command = [OsStr::new("sh"), self.verifier.as_os_str()];
        let instruction = verifier_instruction(&self.request);
        run(&command, &instruction, &self.scratch.join("runs"), LIMIT).is_ok()
    }
}

/// The counts and each broken rule, with the call behind which its first broken state stands.
pub fn report(replay: &Replay, judged: &Judged) -> String {
    let states: usize = replay.points.iter().map(Vec::len).sum();
    let mut text = format!(
        "{} crash points, {states} states, {} distinct: a result stands in {}, reads completed \
         in {}, names evidence in {}; {} stand behind a publication\n",
        replay.points.len(),
        replay.states.len(),
        judged.stands,
        judged.completed,
        judged.evidence,
        judged.published
    );
    for (rule, &point) in &judged.broken {
        let behind = match point {
            0 => "ahead of the first call".to_owned(),
            _ => format!("behind `{}`", replay.steps[point - 1]),
        };
        text.push_str(&format!("broken: {rule}, first {behind}\n"));
    }
    text
}

/// Group 4 of the ticket: for `whole`, `evidence` and `published`, a record written by hand that
/// breaks the rule and one that holds it. Rejects a rule that no state can break.
#[cfg(test)]
mod tests {
    use super::super::states::{replay, tree, Hand};
    use super::*;
    use crate::common::{example, TempDir};

    const REQUEST: &str = "{\"version\": 0, \"id\": \"rules\", \"target\": \"dashboard\", \
        \"change\": \"Add a row\", \"owner\": \"ada\", \"successor\": \"lin\", \
        \"duty_deadline_seconds\": 5, \"deadline_seconds\": 30, \"result\": \"result.json\"}\n";

    /// A result that names no evidence.
    const NOBODY: &str = "{\"version\": 0, \"id\": \"rules\", \"outcome\": \"failed\", \
        \"failed_stage\": \"assignment\", \"live_adoption\": \"pending\"}\n";

    const STAGING: &str = ".result-staging-1-0";

    /// The broken rules of the record that `hand` writes on an update's directory that holds the
    /// request alone ahead of it, with the directory behind it that `hand` gives beside the
    /// request.
    fn broken(hand: impl Fn(&str) -> (Hand, Tree)) -> Vec<&'static str> {
        let dir = TempDir::new();
        let out = dir.path().canonicalize().expect("the directory's path");
        let (root, scratch) = (out.join("update"), out.join("judge"));
        fs::create_dir(&root)
            .and_then(|()| fs::create_dir(&scratch))
            .expect("directories");
        fs::write(root.join("request.json"), REQUEST).expect("the request");
        let request = Request::read(&root.join("request.json")).expect("the request reads");
        let name = root.to_str().expect("a UTF-8 path").to_owned();
        let verifier = example("verify.sh");
        let judge = Judge {
            root,
            request,
            scratch,
            verifier,
        };
        let before = tree(&[("request.json", Some(REQUEST))]);
        let (hand, mut after) = hand(&name);
        after.extend(before.clone());
        let replayed = replay(&hand.text, &name, &before, &after, &judge.names());
        let judged = judge.judge(&replayed.expect("it replays"));
        judged.broken.into_keys().collect()
    }

    #[test]
    fn whole_breaks_where_a_malformed_result_stands() {
        let malformed = |root: &str| {
            let hand = Hand::new(root)
                .make("result.json")
                .write("result.json", "{}\n");
            (
                hand.sync("result.json").sync(""),
                tree(&[("result.json", Some("{}\n"))]),
            )
        };
        assert_eq!(broken(malformed), ["whole"]);
        let staged = |root: &str| {
            let hand = Hand::new(root).publish(STAGING, "result.json", NOBODY, true);
            (hand.sync(""), tree(&[("result.json", Some(NOBODY))]))
        };
        assert!(broken(staged).is_empty());
    }

    #[test]
    fn evidence_breaks_where_the_evidence_a_result_names_has_no_text() {
        let written = |synced: bool| {
            move |root: &str| {
                let result = NOBODY.replace("assignment", "verification").replace(
                    ", \"live",
                    &format!(
                        ", \"answered_by\": \"ada\", \"evidence\": \"{root}/evidence.md\", \"live"
                    ),
                );
                let hand = Hand::new(root)
                    .make("evidence.md")
                    .write("evidence.md", "# Evidence\n");
                let hand = if synced {
                    hand.sync("evidence.md").sync("")
                } else {
                    hand
                };
                let hand = hand.publish(STAGING, "result.json", &result, true).sync("");
                let files = [
                    ("evidence.md", Some("# Evidence\n")),
                    ("result.json", Some(&*result)),
                ];
                (hand, tree(&files))
            }
        };
        assert_eq!(broken(written(false)), ["evidence"]);
        assert!(broken(written(true)).is_empty());
    }

    /// An instruction whose staging file was not synced, and one whose directory's sync is not
    /// recorded, break `published`, behind that sync and at the record's end.
    #[test]
    fn published_breaks_where_a_published_name_or_its_bytes_can_be_lost() {
        let laid = |synced: bool, dir_synced: bool| {
            move |root: &str| {
                let name = "assignments/ada/rules.md";
                let hand = Hand::new(root)
                    .mkdir("assignments")
                    .mkdir("assignments/ada");
                let hand = hand.sync("assignments").sync("");
                let hand = hand.publish("assignments/ada/.s", name, "# Assignment\n", synced);
                let hand = if dir_synced {
                    hand.sync("assignments/ada")
                } else {
                    hand
                };
                let files = [
                    ("assignments", None),
                    ("assignments/ada", None),
                    (name, Some("# Assignment\n")),
                ];
                (hand, tree(&files))
            }
        };
        assert_eq!(broken(laid(false, true)), ["published"]);
        assert_eq!(broken(laid(true, false)), ["published"]);
        assert!(broken(laid(true, true)).is_empty());
    }
}
