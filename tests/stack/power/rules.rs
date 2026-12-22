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
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use factory_runtime::update::{run, verifier_instruction, Outcome, Request, UpdateResult};

use super::states::{self, Publication, Replay, Tree};
use crate::common::example;

/// A working value: how long one run of the process runner may take while it judges a state.
const LIMIT: Duration = Duration::from_secs(60);

/// The runner's command that copies the evidence its first word names to the evidence it is
/// given, so that the runner's rule judges the copy.
const COPY: &str = "cat -- \"$0\" >\"$2\"";

/// The modes of a file and of a directory that a run of the judge creates in its own scratch,
/// for no request: its owner's alone.
const OWN: (u32, u32) = (0o600, 0o700);

/// The judge of one update's states: the update's directory, its request, a directory of the
/// judge's own outside the update's, and the shipped verifier.
pub struct Judge {
    root: PathBuf,
    request: Request,
    scratch: PathBuf,
    verifier: PathBuf,
}

/// The counts of the states, each state counted at each crash point that names it: those in
/// which a result stands, reads `completed` and names evidence, and those behind a publication;
/// and each broken rule with the crash point of its first broken state.
#[derive(Default)]
pub struct Judged {
    pub stands: usize,
    pub completed: usize,
    pub names_evidence: usize,
    pub behind_publication: usize,
    pub broken: BTreeMap<&'static str, usize>,
}

/// What one state, laid, says: three facts of its result, then whether each of the rules
/// `whole`, `evidence` and `target` holds.
#[derive(Clone, Copy)]
struct Read {
    stands: bool,
    completed: bool,
    names_evidence: bool,
    whole: bool,
    evidence: bool,
    target: bool,
}

impl Judge {
    /// The judge of the update whose request stands at `root`, read here alone, with `scratch`
    /// its own.
    pub fn new(root: PathBuf, scratch: PathBuf) -> Judge {
        let request = Request::read(&root.join("request.json")).expect("the request reads");
        let verifier = example("verify.sh");
        Judge {
            root,
            request,
            scratch,
            verifier,
        }
    }

    /// Replays `record` on the update's directory, with the runtime's publications of the
    /// request's names.
    pub fn replay(&self, record: &str, before: &Tree, after: &Tree) -> Result<Replay, String> {
        let root = self.root.to_str().expect("a UTF-8 path");
        states::replay(record, root, before, after, &self.names())
    }

    /// The names, relative to the update's directory, whose links publish: the result and the
    /// instructions of the owner and the successor.
    pub fn names(&self) -> Vec<String> {
        let request = &self.request;
        let pair = request.pair().expect("the request names its pair");
        let names = [
            request.result().to_path_buf(),
            request.instruction(&pair.owner),
            request.instruction(&pair.successor),
        ];
        let names = names.iter().map(|path| self.relative(path));
        names
            .collect::<Option<_>>()
            .expect("the request's names lie in its directory")
    }

    /// `path` relative to the update's directory: `None` outside it, and through a `..`, which
    /// can name a file outside the laid state.
    fn relative(&self, path: &Path) -> Option<String> {
        let rest = path.strip_prefix(&self.root).ok()?;
        if rest.components().any(|part| part == Component::ParentDir) {
            return None;
        }
        Some(rest.to_str()?.to_owned())
    }

    pub fn judge(&self, replay: &Replay) -> Judged {
        let (mut read, mut judged) = (vec![None; replay.states.len()], Judged::default());
        for (point, ids) in replay.points.iter().enumerate() {
            for &id in ids {
                let tree = &replay.states[id];
                let state: Read = *read[id].get_or_insert_with(|| self.read(tree));
                let behind = replay.published.iter().filter(|p| point >= p.from);
                let behind: Vec<_> = behind.collect();
                let kept = |p: &&Publication| {
                    tree.get(&p.name)
                        .is_some_and(|file| file.as_ref() == Some(&p.bytes))
                };
                let rules = [
                    ("whole", state.whole),
                    ("evidence", state.evidence),
                    ("target", state.target),
                    ("published", behind.iter().all(kept)),
                ];
                for (rule, _) in rules.into_iter().filter(|(_, held)| !held) {
                    judged.broken.entry(rule).or_insert(point);
                }
                judged.stands += usize::from(state.stands);
                judged.completed += usize::from(state.completed);
                judged.names_evidence += usize::from(state.names_evidence);
                judged.behind_publication += usize::from(!behind.is_empty());
            }
        }
        judged
    }

    /// Lays `tree` at the update's directory and reads it by the four rules' readers.
    fn read(&self, tree: &Tree) -> Read {
        self.lay(tree);
        self.read_laid(tree)
    }

    /// Reads the state `tree` where it is laid. Whether a result stands is the state's own fact:
    /// a lookup would read its own failure as no result, which holds `whole`.
    fn read_laid(&self, tree: &Tree) -> Read {
        let path = self.request.result();
        let name = self.relative(path);
        let stands = name.is_some_and(|name| tree.contains_key(&name));
        let read = UpdateResult::read(path);
        let whole = !stands || read.is_ok();
        let result = read.ok();
        let completed = result
            .as_ref()
            .is_some_and(|r| r.outcome == Outcome::Completed);
        let evidence = result.and_then(|result| result.evidence);
        Read {
            stands,
            completed,
            names_evidence: evidence.is_some(),
            whole,
            evidence: evidence.is_none_or(|path| self.holds_text(&path)),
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

    /// Whether the evidence at `path` lies in the update's directory and a run of a copy of it
    /// from the laid state through the process runner passes: the copy fails where no file
    /// stands there. The copy reads the name that was checked, below the update's directory.
    fn holds_text(&self, path: &Path) -> bool {
        let Some(name) = self.relative(path) else {
            return false;
        };
        let laid = self.root.join(name);
        let command = [
            OsStr::new("sh"),
            OsStr::new("-c"),
            OsStr::new(COPY),
            laid.as_os_str(),
        ];
        run(&command, "", &self.scratch.join("runs"), LIMIT, OWN).is_ok()
    }

    /// Whether the shipped verifier passes on the state that is laid.
    fn passes(&self) -> bool {
        let command = [OsStr::new("sh"), self.verifier.as_os_str()];
        let instruction = verifier_instruction(&self.request);
        run(
            &command,
            &instruction,
            &self.scratch.join("runs"),
            LIMIT,
            OWN,
        )
        .is_ok()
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
        judged.names_evidence,
        judged.behind_publication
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

/// For each of the four rules, a record written by hand that breaks the rule and one that holds
/// it, with the crash point of each first broken state worked by hand. Rejects a rule that no
/// state can break.
mod tests {
    use super::super::states::{tree_of, Hand};
    use super::*;
    use crate::common::TempDir;

    /// A result that names no evidence.
    const NOBODY: &str = "{\"version\": 0, \"id\": \"rules\", \"outcome\": \"failed\", \
        \"failed_stage\": \"assignment\", \"live_adoption\": \"pending\"}\n";

    const STAGING: &str = ".result-staging-1-0";

    /// A judge of an update's directory that holds the request alone, with the case's directory
    /// and the tree of that request.
    fn judge() -> (TempDir, Judge, Tree) {
        let dir = TempDir::new();
        let out = dir.path().canonicalize().expect("the directory's path");
        let root = out.join("update");
        fs::create_dir(&root).expect("the update's directory");
        let request = crate::request("rules", 5, 30);
        fs::write(root.join("request.json"), &request).expect("the request");
        let judge = Judge::new(root, out.join("judge"));
        (dir, judge, tree_of(&[("request.json", Some(&*request))]))
    }

    /// The replay and the judging of the record that `hand` writes on an update's directory that
    /// holds the request alone ahead of it, with the directory behind it that `hand` gives beside
    /// the request.
    fn judged(hand: impl Fn(&str) -> (Hand, Tree)) -> (Replay, Judged) {
        let (_dir, judge, before) = judge();
        let (hand, mut after) = hand(judge.root.to_str().expect("a UTF-8 path"));
        after.extend(before.clone());
        let replayed = judge
            .replay(&hand.text, &before, &after)
            .expect("it replays");
        let judged = judge.judge(&replayed);
        (replayed, judged)
    }

    /// The broken rules of the record that `hand` writes, as [`judged`] reads it.
    fn broken(hand: impl Fn(&str) -> (Hand, Tree)) -> BTreeMap<&'static str, usize> {
        judged(hand).1.broken
    }

    /// The report of a result published by a staging file and a sync of its directory, worked by
    /// hand: 7 crash points name 4, 6, 8, 6, 8, 10 and 4 states, 46, of 5 distinct trees; a
    /// result stands in none of them ahead of its link and in 4, 5 and 4 from it on, 13; and the
    /// last 4 stand behind the publication. A result that names no evidence, one that names it
    /// and one that reads `completed` tell the three counts of a result apart, and the call
    /// behind the first broken state is the link, with the staging file's process id replaced.
    /// Rejects a count of every state or of another kind, a report of another call, and a
    /// staging name printed as it stands.
    #[test]
    fn the_report_counts_each_kind_of_state_and_names_the_first_broken_call() {
        let report = |result: &dyn Fn(&str) -> String| {
            let (replay, judged) = judged(|root: &str| {
                let result = result(root);
                let hand = Hand::new(root).publish(STAGING, "result.json", &result, true);
                (hand.sync(""), tree_of(&[("result.json", Some(&*result))]))
            });
            report(&replay, &judged)
        };
        let counts = |completed: usize, evidence: usize| {
            format!(
                "7 crash points, 46 states, 5 distinct: a result stands in 13, reads completed \
                 in {completed}, names evidence in {evidence}; 4 stand behind a publication\n"
            )
        };
        let link = "first behind `link .result-staging-<pid>-0 result.json`\n";
        assert_eq!(report(&|_| NOBODY.to_owned()), counts(0, 0));
        let evidence = |root: &str| format!("{root}/evidence.md");
        assert_eq!(
            report(&|root| failed_verification(&evidence(root))),
            format!("{}broken: evidence, {link}", counts(0, 13))
        );
        assert_eq!(
            report(&|root| completed(&evidence(root))),
            format!(
                "{}broken: evidence, {link}broken: target, {link}",
                counts(13, 13)
            )
        );
    }

    /// The malformed text is staged and synced ahead of its link, so the result never stands
    /// empty: `whole` breaks behind the link, op 4, on the text alone. Rejects a `whole` that
    /// asks only that the file holds bytes.
    #[test]
    fn whole_breaks_where_a_malformed_result_stands() {
        let malformed = |root: &str| {
            let hand = Hand::new(root).publish(STAGING, "result.json", "{}\n", true);
            (hand.sync(""), tree_of(&[("result.json", Some("{}\n"))]))
        };
        assert_eq!(broken(malformed), BTreeMap::from([("whole", 4)]));
        let staged = |root: &str| {
            let hand = Hand::new(root).publish(STAGING, "result.json", NOBODY, true);
            (hand.sync(""), tree_of(&[("result.json", Some(NOBODY))]))
        };
        assert!(broken(staged).is_empty());
    }

    /// A state that holds a result, read where no result is laid, breaks `whole`; laid, it holds
    /// it. Rejects a judge that looks the result up and reads a failed lookup as no result.
    #[test]
    fn whole_breaks_where_a_states_result_cannot_be_read() {
        let (_dir, judge, _) = judge();
        let state = tree_of(&[("result.json", Some(NOBODY))]);
        let unlaid = judge.read_laid(&state);
        assert!(unlaid.stands && !unlaid.whole);
        let laid = judge.read(&state);
        assert!(laid.stands && laid.whole);
    }

    /// The evidence's name is durable ahead of the result, so the breaking record leaves its
    /// content alone open.
    #[test]
    fn evidence_breaks_where_the_evidence_a_result_names_has_no_text() {
        let written = |synced: bool| {
            move |root: &str| {
                let result = failed_verification(&format!("{root}/evidence.md"));
                let hand = Hand::new(root)
                    .make("evidence.md")
                    .write("evidence.md", "# Evidence\n");
                let hand = if synced {
                    hand.sync("evidence.md")
                } else {
                    hand
                };
                let hand = hand.sync("").publish(STAGING, "result.json", &result, true);
                let files = [
                    ("evidence.md", Some("# Evidence\n")),
                    ("result.json", Some(&*result)),
                ];
                (hand.sync(""), tree_of(&files))
            }
        };
        // make, write, sync ., make, write, sync, link: the result stands behind op 7.
        assert_eq!(broken(written(false)), BTreeMap::from([("evidence", 7)]));
        assert!(broken(written(true)).is_empty());
    }

    /// The evidence's content is synced and its name is not, so the result's link, op 7, leaves
    /// a state with the result and without the evidence, which is laid behind a state that holds
    /// both. Rejects an `evidence` that asks for no file, and a judge that lays a state over the
    /// files of the state before it.
    #[test]
    fn evidence_breaks_where_the_evidence_a_result_names_does_not_stand() {
        let unnamed = |root: &str| {
            let result = failed_verification(&format!("{root}/evidence.md"));
            let hand = Hand::new(root)
                .make("evidence.md")
                .write("evidence.md", "# Evidence\n");
            let hand = hand.sync("evidence.md");
            let hand = hand.publish(STAGING, "result.json", &result, true);
            let files = [
                ("evidence.md", Some("# Evidence\n")),
                ("result.json", Some(&*result)),
            ];
            (hand.sync(""), tree_of(&files))
        };
        // make, write, sync, make, write, sync, link.
        assert_eq!(broken(unnamed), BTreeMap::from([("evidence", 7)]));
    }

    /// A result that names its evidence through a `..` out of the update's directory breaks
    /// `evidence` behind its link, op 4, though a file with text stands at that path: the judge
    /// reads the laid state alone. Rejects a judge that takes a path's spelling for its place.
    #[test]
    fn evidence_breaks_where_the_evidence_lies_outside_the_laid_state() {
        let outside = |root: &str| {
            let path = format!("{root}/../evidence.md");
            fs::write(&path, "# Evidence\n").expect("evidence outside the directory");
            let result = failed_verification(&path);
            let hand = Hand::new(root).publish(STAGING, "result.json", &result, true);
            (hand.sync(""), tree_of(&[("result.json", Some(&*result))]))
        };
        assert_eq!(broken(outside), BTreeMap::from([("evidence", 4)]));
    }

    /// A result that reads `completed` over a dashboard whose line was written and never synced
    /// breaks `target` behind the result's link, op 13: the shipped verifier, run on the laid
    /// state, reads a dashboard without the line. With the dashboard synced ahead of the result,
    /// no rule breaks. The evidence is durable in both, so `evidence` holds. Rejects a `target`
    /// that always holds.
    #[test]
    fn target_breaks_where_a_completed_result_stands_over_an_unsynced_dashboard() {
        let written = |synced: bool| {
            move |root: &str| {
                let dashboard = "dashboard/dashboard.md";
                let line = format!("- {} (request rules)\n", crate::CHANGE);
                let result = completed(&format!("{root}/evidence.md"));
                let hand = Hand::new(root).mkdir("dashboard").make(dashboard);
                let hand = hand.sync("dashboard").sync("").make("evidence.md");
                let hand = hand
                    .write("evidence.md", "# Evidence\n")
                    .sync("evidence.md");
                let hand = hand.sync("").write(dashboard, &line);
                let hand = if synced { hand.sync(dashboard) } else { hand };
                let hand = hand.publish(STAGING, "result.json", &result, true);
                let files = [
                    ("dashboard", None),
                    (dashboard, Some(&*line)),
                    ("evidence.md", Some("# Evidence\n")),
                    ("result.json", Some(&*result)),
                ];
                (hand.sync(""), tree_of(&files))
            }
        };
        // mkdir, make, sync, sync, make, write, sync, sync, write, make, write, sync, link.
        assert_eq!(broken(written(false)), BTreeMap::from([("target", 13)]));
        assert!(broken(written(true)).is_empty());
    }

    /// A result that reads `completed` and names the evidence at `evidence`.
    fn completed(evidence: &str) -> String {
        format!(
            "{{\"version\": 0, \"id\": \"rules\", \"outcome\": \"completed\", \
             \"answered_by\": \"ada\", \"evidence\": \"{evidence}\", \
             \"live_adoption\": \"pending\"}}\n"
        )
    }

    /// A result failed at its verification that names the evidence at `evidence`, where the
    /// verifier's read found the change absent.
    fn failed_verification(evidence: &str) -> String {
        format!(
            "{{\"version\": 0, \"id\": \"rules\", \"outcome\": \"failed\", \
             \"failed_stage\": \"verification\", \"answered_by\": \"ada\", \
             \"effect\": \"absent\", \"evidence\": \"{evidence}\", \"live_adoption\": \"pending\"}}\n"
        )
    }

    /// An instruction whose staging file was not synced breaks `published` behind its
    /// directory's sync, op 9, and one whose directory's sync is not recorded at the record's
    /// end, behind op 10; each record ends with one op more. An instruction that holds behind its
    /// directory's sync and at the record's end, and whose name is removed and linked again
    /// between them, breaks it behind the removal, op 12. Rejects a judge that reads a
    /// publication at its first crash point and at the record's end alone, and one that takes a
    /// publication's bytes as they were last synced at its link.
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
                let dirs = [("assignments", None), ("assignments/ada", None)];
                let files = [(name, Some("# Assignment\n")), ("later", Some(""))];
                (
                    hand.make("later"),
                    tree_of(&[&dirs[..], &files[..]].concat()),
                )
            }
        };
        assert_eq!(
            broken(laid(false, true)),
            BTreeMap::from([("published", 9)])
        );
        assert_eq!(
            broken(laid(true, false)),
            BTreeMap::from([("published", 10)])
        );
        assert!(broken(laid(true, true)).is_empty());
        let withdrawn = |root: &str| {
            let (name, kept) = ("assignments/ada/rules.md", "assignments/ada/kept");
            let hand = Hand::new(root)
                .mkdir("assignments")
                .mkdir("assignments/ada");
            let hand = hand.sync("assignments").sync("");
            let hand = hand.publish("assignments/ada/.s", name, "# Assignment\n", true);
            let hand = hand.sync("assignments/ada").link(name, kept).remove(name);
            let dirs = [("assignments", None), ("assignments/ada", None)];
            let files = [name, kept].map(|file| (file, Some("# Assignment\n")));
            (
                hand.link(kept, name).sync("assignments/ada"),
                tree_of(&[&dirs[..], &files[..]].concat()),
            )
        };
        // mkdir, mkdir, sync, sync, make, write, sync, link, remove, sync, link, remove.
        assert_eq!(broken(withdrawn), BTreeMap::from([("published", 12)]));
        // The bytes of a publication are its file's at the link, synced or not: synced behind
        // the link, through the published name, they stand in every state behind the
        // directory's sync.
        let late = |root: &str| {
            let name = "assignments/ada/rules.md";
            let hand = Hand::new(root)
                .mkdir("assignments")
                .mkdir("assignments/ada");
            let hand = hand.sync("assignments").sync("");
            let hand = hand.publish("assignments/ada/.s", name, "# Assignment\n", false);
            let dirs = [("assignments", None), ("assignments/ada", None)];
            let files = [(name, Some("# Assignment\n"))];
            (
                hand.sync(name).sync("assignments/ada"),
                tree_of(&[&dirs[..], &files[..]].concat()),
            )
        };
        assert!(broken(late).is_empty());
    }
}
