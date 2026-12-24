//! Groups 1 to 4 of the order of an update's syncs, on the recorder that stands in for the sync.
//! Each list is worked by hand from the order that ticket 42 states ("The order" and "Above the
//! result's directory"): a stage syncs its evidence, then each directory from its attempt's up
//! to the result's, and on up to the deepest directory that stood where it created the result's;
//! `assign` syncs each directory from `assignments` up to the result's ahead of the publication,
//! and `reply` the levels above the result's directory that it created; the publication syncs,
//! fresh, the staging file, then (behind the link) its directory, and for an equal file that
//! stands, that file, then its directory. A file's sync goes through the handle that wrote or
//! read it where the function holds one: the publication's files do, shown as `<path> by handle`,
//! and a stage's evidence, which its command wrote, does not.
//!
//! What these tests claim: that each sync was called, in that order, ahead of the function's
//! return, and that a failed sync fails the function. They claim nothing of the disk behind a
//! loss of power; no test cuts power. The eight assignment and reply sequences call the inner
//! writers directly; they do not check the activity order through the hold take and release.

use super::ends::reported_by;
use super::*;
use crate::update::recorder::{self, Call};
use crate::update::Outcome;
use serde_json::{json, Value};
use std::os::unix::fs::MetadataExt;

/// A directory of its own under the system's temporary directory, removed on drop: it is the first
/// of its names that this call creates.
pub(super) struct Fixture(pub(super) PathBuf);

impl Fixture {
    pub(super) fn new(name: &str) -> Fixture {
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let dir = (0..)
            .map(|n| base.join(format!("factory-runtime-order-{name}-{n}")))
            .find(|dir| match fs::create_dir(dir) {
                Ok(()) => true,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => false,
                Err(error) => panic!("create {}: {error}", dir.display()),
            })
            .unwrap();
        Fixture(dir)
    }

    /// A request of id `update-7` whose result is `result`, read from a file in the fixture.
    pub(super) fn request(&self, result: &str) -> Request {
        let path = self.0.join("request.json");
        let text = format!(
            r#"{{"version": 0, "id": "update-7", "scope": "reports", "responsibility": "board",
            "target": "board", "change": "Add a row",
            "owner": "ada", "successor": "lin", "duty_deadline_seconds": 5,
            "deadline_seconds": 30, "result": "{result}"}}"#
        );
        fs::write(&path, text).unwrap();
        Request::read(&path).unwrap()
    }

    /// Each call's path relative to the fixture, `.` for the fixture itself, with a staging
    /// file's name shown as `<staging>`, and ` by handle` behind the path of a call that went
    /// through a handle its caller held.
    fn paths(&self, calls: &[Call]) -> Vec<String> {
        calls
            .iter()
            .map(|call| {
                let path = call.path.strip_prefix(&self.0).unwrap_or(&call.path);
                let name = path.file_name().map(|name| name.to_string_lossy());
                let path = match name {
                    Some(name) if name.starts_with(".result-staging-") => {
                        path.with_file_name("<staging>")
                    }
                    _ => path.to_path_buf(),
                };
                let shown = match path.to_string_lossy() {
                    shown if shown.is_empty() => ".".to_owned(),
                    shown => shown.into_owned(),
                };
                if call.held {
                    format!("{shown} by handle")
                } else {
                    shown
                }
            })
            .collect()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The list's paths and whether the watched name stood at each.
fn listed(calls: &[(&str, bool)]) -> (Vec<String>, Vec<bool>) {
    calls.iter().map(|&(path, s)| (path.to_owned(), s)).unzip()
}

fn stands(calls: &[Call]) -> Vec<bool> {
    calls.iter().map(|call| call.stands).collect()
}

/// A command that writes evidence and ends at `status`; the runner hands it the instruction's
/// path and the evidence's as its first and second word.
fn writes_evidence(status: u8) -> Vec<String> {
    let script = format!("printf '# Evidence\\n\\nWritten.\\n' >\"$2\"; exit {status}");
    vec!["sh".into(), "-c".into(), script, "stage".into()]
}

/// The `report` directory places `r.md`'s directory entry outside the walk from the evidence's
/// directory.
fn links_evidence(status: u8) -> Vec<String> {
    let script = format!(
        "d=$(dirname \"$2\"); mkdir \"$d/report\"; \
         printf '# Evidence\\n\\nWritten.\\n' >\"$d/report/r.md\"; \
         ln -s report/r.md \"$2\"; exit {status}"
    );
    vec!["sh".into(), "-c".into(), script, "stage".into()]
}

/// The stage `stage` of `request`, run on `command` with the recorder failing call `fail`: the
/// calls, the end, and how many syncs stood noted when the stage read its evidence.
fn stage(request: &Request, stage: &str, command: &[String], fail: Option<usize>) -> StageEnd {
    stage_within(request, stage, command, fail, ACTIVITY_TIMEOUT)
}

/// [`stage`] under the command's limit `limit`.
fn stage_within(
    request: &Request,
    stage: &str,
    command: &[String],
    fail: Option<usize>,
    limit: Duration,
) -> StageEnd {
    recorder::start(fail, None);
    let read_behind = std::cell::Cell::new(None);
    let read = |evidence| {
        read_behind.set(Some(recorder::noted()));
        Ok(evidence)
    };
    let ended = run_stage(command, request, stage, None, "# Stage\n", limit, read);
    let calls = recorder::take();
    let ended = ended.map_err(|error| match error {
        ActivityError::Application(failure) => {
            assert!(
                !failure.is_non_retryable(),
                "the stage's rule decides a further attempt"
            );
            Failed {
                message: failure.source_error().to_string(),
                details: crate::workflow::reported(&reported_by(ActivityError::Application(
                    failure,
                ))),
            }
        }
        other => panic!("expected an application failure, found {other:?}"),
    });
    StageEnd {
        calls,
        ended,
        read_behind: read_behind.get(),
    }
}

struct StageEnd {
    calls: Vec<Call>,
    ended: Result<PathBuf, Failed>,
    /// How many syncs the recorder had noted when the stage read its evidence, for its return or
    /// for its failure's details; `None` where it read none.
    read_behind: Option<usize>,
}

/// A stage's failure: its message, and its details as the workflow receives them.
#[derive(Debug)]
struct Failed {
    message: String,
    details: Option<Value>,
}

/// The lists of one stage's case, with `apply` standing for the stage's name.
struct StageLists {
    /// The request's result.
    result: &'static str,
    /// The first attempt's syncs.
    first: &'static [&'static str],
    /// The next attempt's syncs behind a failure at a directory, where the first attempt left
    /// every name standing but the next attempt's own.
    again: &'static [&'static str],
}

impl StageLists {
    fn of(list: &[&str], stage: &str) -> Vec<String> {
        list.iter().map(|path| path.replace(APPLY, stage)).collect()
    }
}

/// A stage's lists where the result's directory stands, where the request names a result in
/// `x/y`, which does not stand, beside the fixture, which does, and where it names one in `x`,
/// so that the one level above the result's directory is the deepest that stood.
const STAGE_LISTS: [StageLists; 3] = [
    StageLists {
        result: "result.json",
        first: &[
            "runs/update-7/apply/attempt-1/evidence.md",
            "runs/update-7/apply/attempt-1",
            "runs/update-7/apply",
            "runs/update-7",
            "runs",
            ".",
        ],
        again: &[
            "runs/update-7/apply/attempt-2/evidence.md",
            "runs/update-7/apply/attempt-2",
            "runs/update-7/apply",
            "runs/update-7",
            "runs",
            ".",
        ],
    },
    StageLists {
        result: "x/y/result.json",
        first: &[
            "x/y/runs/update-7/apply/attempt-1/evidence.md",
            "x/y/runs/update-7/apply/attempt-1",
            "x/y/runs/update-7/apply",
            "x/y/runs/update-7",
            "x/y/runs",
            "x/y",
            "x",
            ".",
        ],
        again: &[
            "x/y/runs/update-7/apply/attempt-2/evidence.md",
            "x/y/runs/update-7/apply/attempt-2",
            "x/y/runs/update-7/apply",
            "x/y/runs/update-7",
            "x/y/runs",
            "x/y",
        ],
    },
    StageLists {
        result: "x/result.json",
        first: &[
            "x/runs/update-7/apply/attempt-1/evidence.md",
            "x/runs/update-7/apply/attempt-1",
            "x/runs/update-7/apply",
            "x/runs/update-7",
            "x/runs",
            "x",
            ".",
        ],
        again: &[
            "x/runs/update-7/apply/attempt-2/evidence.md",
            "x/runs/update-7/apply/attempt-2",
            "x/runs/update-7/apply",
            "x/runs/update-7",
            "x/runs",
            "x",
        ],
    },
];

/// Group 1, critical: at the return of each stage, `apply` and `verify`, on success and on a
/// failure that carries the evidence, the evidence, the attempt's directory, the stage's,
/// `runs/<id>`, `runs` and the result's directory stand synced, in that order; where the stage
/// created the result's directory, each level above it up to the deepest that stood. The stage
/// reads its evidence, for its return and for a failure's details, behind the last of those
/// syncs. A failed run's details are the path of its evidence. A run that wrote no evidence, at
/// status 0 or 1, one that the runner stopped behind evidence it wrote, whose details are the stop
/// in the place of the evidence, and one whose program does not stand sync nothing and read
/// nothing. Rejects the syncs in the reply alone, a walk that ends below the result's directory, a
/// reading taken ahead of the syncs, details of another value than the evidence's path, and syncs
/// behind every run that ended.
///
/// When the evidence path names a symbolic link, the stage reports the path and fails before the
/// first sync for statuses 0 and 1.
#[test]
fn a_stage_syncs_its_evidence_and_each_level_up_to_the_results_directory_ahead_of_its_end() {
    for lists in &STAGE_LISTS {
        for (name, status) in [(APPLY, 0), (APPLY, 1), (VERIFY, 0), (VERIFY, 1)] {
            let fixture = Fixture::new("stage");
            let request = fixture.request(lists.result);
            let end = stage(&request, name, &writes_evidence(status), None);
            let case = format!("{}, {name}, status {status}", lists.result);
            let first = StageLists::of(lists.first, name);
            assert_eq!(fixture.paths(&end.calls), first, "{case}");
            assert_eq!(end.read_behind, Some(first.len()), "{case}: the read");
            match (status, end.ended) {
                (0, Ok(evidence)) => assert!(evidence.ends_with("attempt-1/evidence.md")),
                (1, Err(failed)) => {
                    let evidence = request.runs().join(name).join("attempt-1/evidence.md");
                    assert_eq!(failed.details, Some(json!(evidence)), "{case}");
                }
                (_, other) => panic!("{case}: {other:?}"),
            }
        }
    }
    let sh = |script: &str| vec!["sh".to_owned(), "-c".into(), script.into(), "stage".into()];
    let stopped = json!(Acted::Unknown("it was stopped at its bound".to_owned()));
    let unsynced = [
        ("status 1", sh("exit 1"), None),
        ("status 0", sh("exit 0"), None),
        (
            "stopped",
            sh("echo Written. >\"$2\"; sleep 5"),
            Some(stopped),
        ),
        ("no program", vec!["/no-such-program".to_owned()], None),
    ];
    for (case, command, details) in unsynced {
        let fixture = Fixture::new("stage-none");
        let request = fixture.request("result.json");
        let end = stage_within(&request, VERIFY, &command, None, Duration::from_secs(1));
        assert!(end.calls.is_empty(), "{case}: a sync");
        assert_eq!(end.read_behind, None, "{case}: a read");
        let failed = end.ended.expect_err(case);
        assert_eq!(failed.details, details, "{case}: {}", failed.message);
    }
    for status in [0, 1] {
        let fixture = Fixture::new("stage-linked");
        let request = fixture.request("result.json");
        let end = stage(&request, APPLY, &links_evidence(status), None);
        let case = format!("linked evidence, status {status}");
        assert!(
            end.calls.is_empty(),
            "{case}: {:?}",
            fixture.paths(&end.calls)
        );
        let evidence = fixture.0.join("runs/update-7/apply/attempt-1/evidence.md");
        let named = format!("{}: expected a regular file", evidence.display());
        match end.ended {
            Err(failed) if failed.details.is_none() => {
                assert!(
                    failed.message.starts_with(&named),
                    "{case}: {}",
                    failed.message
                );
            }
            other => panic!("{case}: {other:?}"),
        }
    }
}

/// Group 3, critical, for the stages: where call k fails, for each k of the list, on success and
/// on a failure that wrote evidence, the stage ends with an error that names call k's path and
/// carries no evidence, and the list ends at k. Rejects a dropped error, a sync repeated in
/// place and a failure that still reports its evidence.
///
/// Group 4, for the stages: behind a failure at a directory the stage runs again, in its next
/// attempt's directory, and syncs every level up to the result's directory, where every name
/// but the new attempt's stood. Rejects a walk that syncs only what its attempt created. Where
/// the first attempt created the result's directory, the second finds it standing and syncs no
/// level above it, as the README states.
#[test]
fn a_failed_sync_fails_the_stage_and_its_next_attempt_syncs_every_level_again() {
    for lists in &STAGE_LISTS {
        for (name, status) in [(APPLY, 0), (APPLY, 1), (VERIFY, 0), (VERIFY, 1)] {
            let first = StageLists::of(lists.first, name);
            for k in 0..first.len() {
                let fixture = Fixture::new("stage-fail");
                let request = fixture.request(lists.result);
                let end = stage(&request, name, &writes_evidence(status), Some(k));
                let case = format!("{}, {name}, status {status}, call {k}", lists.result);
                assert_eq!(fixture.paths(&end.calls), &first[..=k], "{case}");
                let named = format!("{}: ", end.calls[k].path.display());
                match end.ended {
                    Err(failed) if failed.details.is_none() => {
                        assert!(failed.message.starts_with(&named), "{case}");
                        assert!(failed.message.contains("the sync failed"), "{case}");
                        let run = "; the run: the process ended with";
                        assert_eq!(failed.message.contains(run), status == 1, "{case}");
                    }
                    other => panic!("{case}: {other:?}"),
                }
                // Call 0 is the evidence's sync; group 4 starts behind a directory's.
                if k == 0 {
                    continue;
                }
                let again = stage(&request, name, &writes_evidence(status), None);
                let second = StageLists::of(lists.again, name);
                assert_eq!(fixture.paths(&again.calls), second, "{case}, again");
            }
        }
    }
}

/// An install or an application whose evidence or its directory fails its sync: a refusal, status
/// 3, is not run again, and a failure at 0 is (the second review round, C12). Rejects a retry.
#[test]
fn a_refusal_whose_evidence_fails_its_sync_is_still_a_refusal() {
    let cases = [INSTALL, APPLY].map(|n| [(n, 0, 0), (n, 0, 1), (n, 3, 0), (n, 3, 1)]);
    for (name, status, k) in cases.concat() {
        let (fixture, case) = (Fixture::new("refusal"), format!("{name}, {status}, {k}"));
        let (command, request) = (writes_evidence(status), fixture.request("result.json"));
        recorder::start(Some(k), None);
        let ended = run_applier(&command, &request, name, None, "", ACTIVITY_TIMEOUT);
        recorder::take();
        let Err(ActivityError::Application(failed)) = ended else {
            panic!("{case}")
        };
        assert_eq!(failed.is_non_retryable(), status == 3, "{case}");
        assert_eq!(failed.details::<Acted>().is_err(), status == 3, "{case}");
    }
}

/// A refusal at the target is status 3 with evidence (the parent's D4): an install or an
/// application that ends at 3 and wrote evidence is not run again, and one that ends at 3 and
/// wrote none is an ordinary failure, which the engine may run again. Rejects a refusal read
/// from the status alone.
#[test]
fn status_3_is_a_refusal_only_with_evidence() {
    for (name, written) in [INSTALL, APPLY].map(|n| [(n, true), (n, false)]).concat() {
        let (fixture, case) = (Fixture::new("status-3"), format!("{name}, {written}"));
        let request = fixture.request("result.json");
        let silent = vec!["sh".into(), "-c".into(), "exit 3".into()];
        let command = if written { writes_evidence(3) } else { silent };
        let Err(ActivityError::Application(failed)) =
            run_applier(&command, &request, name, None, "", ACTIVITY_TIMEOUT)
        else {
            panic!("{case}")
        };
        assert_eq!(failed.is_non_retryable(), written, "{case}");
    }
}

/// A result of `update-7` with evidence; the reply does not read the evidence.
pub(super) fn completed() -> UpdateResult {
    UpdateResult {
        id: "update-7".into(),
        outcome: Outcome::Completed,
        answered_by: Some("ada".into()),
        effect: None,
        evidence: Some("/evidence.md".into()),
    }
}

/// One function and sequence of groups 2 to 4.
struct Sequence {
    name: &'static str,
    /// The request's result.
    result: &'static str,
    /// Whether the function ran once ahead, so that its file stands with equal bytes.
    equal_standing: bool,
    call: fn(&Request) -> Result<(), FormatError>,
    /// The name the function publishes, which the recorder watches.
    published: fn(&Request) -> PathBuf,
    /// The list worked by hand, with whether the published name stood at each sync.
    calls: &'static [(&'static str, bool)],
    /// A second call's list behind a failure ahead of the link; empty where the file stood.
    again_unlinked: &'static [&'static str],
    /// A second call's list behind a failure at the sync behind the link, the last.
    again_linked: &'static [&'static str],
}

fn assign(request: &Request) -> Result<(), FormatError> {
    lay_instruction(request, "ada", 1, &super::tests::terms(None))
}

fn instruction_path(request: &Request) -> PathBuf {
    request.instruction("ada")
}

fn reply(request: &Request) -> Result<(), FormatError> {
    write_result(request, &completed())
}

fn result_path(request: &Request) -> PathBuf {
    request.result().to_path_buf()
}

const ASSIGN_FRESH: [&str; 4] = [
    "assignments",
    ".",
    "assignments/ada/<staging> by handle",
    "assignments/ada",
];
const ASSIGN_EQUAL: [&str; 4] = [
    "assignments",
    ".",
    "assignments/ada/update-7.md by handle",
    "assignments/ada",
];
const ASSIGN_CREATED_AGAIN: [&str; 4] = [
    "x/y/assignments",
    "x/y",
    "x/y/assignments/ada/<staging> by handle",
    "x/y/assignments/ada",
];
const ASSIGN_CREATED_AGAIN_EQUAL: [&str; 4] = [
    "x/y/assignments",
    "x/y",
    "x/y/assignments/ada/update-7.md by handle",
    "x/y/assignments/ada",
];

const SEQUENCES: [Sequence; 10] = [
    Sequence {
        name: "assign, fresh",
        result: "result.json",
        equal_standing: false,
        call: assign,
        published: instruction_path,
        calls: &[
            ("assignments", false),
            (".", false),
            ("assignments/ada/<staging> by handle", false),
            ("assignments/ada", true),
        ],
        again_unlinked: &ASSIGN_FRESH,
        again_linked: &ASSIGN_EQUAL,
    },
    Sequence {
        name: "assign, the equal retry",
        result: "result.json",
        equal_standing: true,
        call: assign,
        published: instruction_path,
        calls: &[
            ("assignments", true),
            (".", true),
            ("assignments/ada/update-7.md by handle", true),
            ("assignments/ada", true),
        ],
        again_unlinked: &[],
        again_linked: &ASSIGN_EQUAL,
    },
    Sequence {
        name: "assign, the result's directory created",
        result: "x/y/result.json",
        equal_standing: false,
        call: assign,
        published: instruction_path,
        calls: &[
            ("x/y/assignments", false),
            ("x/y", false),
            ("x", false),
            (".", false),
            ("x/y/assignments/ada/<staging> by handle", false),
            ("x/y/assignments/ada", true),
        ],
        again_unlinked: &ASSIGN_CREATED_AGAIN,
        again_linked: &ASSIGN_CREATED_AGAIN_EQUAL,
    },
    Sequence {
        name: "assign, the result's directory alone created",
        result: "x/result.json",
        equal_standing: false,
        call: assign,
        published: instruction_path,
        calls: &[
            ("x/assignments", false),
            ("x", false),
            (".", false),
            ("x/assignments/ada/<staging> by handle", false),
            ("x/assignments/ada", true),
        ],
        again_unlinked: &[
            "x/assignments",
            "x",
            "x/assignments/ada/<staging> by handle",
            "x/assignments/ada",
        ],
        again_linked: &[
            "x/assignments",
            "x",
            "x/assignments/ada/update-7.md by handle",
            "x/assignments/ada",
        ],
    },
    Sequence {
        name: "reply, fresh",
        result: "result.json",
        equal_standing: false,
        call: reply,
        published: result_path,
        calls: &[("<staging> by handle", false), (".", true)],
        again_unlinked: &["<staging> by handle", "."],
        again_linked: &["result.json by handle", "."],
    },
    Sequence {
        name: "reply, the equal retry",
        result: "result.json",
        equal_standing: true,
        call: reply,
        published: result_path,
        calls: &[("result.json by handle", true), (".", true)],
        again_unlinked: &[],
        again_linked: &["result.json by handle", "."],
    },
    Sequence {
        name: "reply, the result's directory created",
        result: "x/y/result.json",
        equal_standing: false,
        call: reply,
        published: result_path,
        calls: &[
            ("x", false),
            (".", false),
            ("x/y/<staging> by handle", false),
            ("x/y", true),
        ],
        again_unlinked: &["x/y/<staging> by handle", "x/y"],
        again_linked: &["x/y/result.json by handle", "x/y"],
    },
    Sequence {
        name: "reply, the result's directory alone created",
        result: "x/result.json",
        equal_standing: false,
        call: reply,
        published: result_path,
        calls: &[(".", false), ("x/<staging> by handle", false), ("x", true)],
        again_unlinked: &["x/<staging> by handle", "x"],
        again_linked: &["x/result.json by handle", "x"],
    },
    // `sub` stands, so `sub/..` is a directory that stands, and each walk goes by the path as the
    // request spells it.
    Sequence {
        name: "assign, through a `..`",
        result: "sub/../result.json",
        equal_standing: false,
        call: assign,
        published: instruction_path,
        calls: &[
            ("sub/../assignments", false),
            ("sub/..", false),
            ("sub/../assignments/ada/<staging> by handle", false),
            ("sub/../assignments/ada", true),
        ],
        again_unlinked: &[
            "sub/../assignments",
            "sub/..",
            "sub/../assignments/ada/<staging> by handle",
            "sub/../assignments/ada",
        ],
        again_linked: &[
            "sub/../assignments",
            "sub/..",
            "sub/../assignments/ada/update-7.md by handle",
            "sub/../assignments/ada",
        ],
    },
    Sequence {
        name: "reply, through a `..`",
        result: "sub/../result.json",
        equal_standing: false,
        call: reply,
        published: result_path,
        calls: &[("sub/../<staging> by handle", false), ("sub/..", true)],
        again_unlinked: &["sub/../<staging> by handle", "sub/.."],
        again_linked: &["sub/../result.json by handle", "sub/.."],
    },
];

/// Runs `sequence` on a fixture of its own with the recorder failing call `fail`.
fn sequence_run(sequence: &Sequence, fail: Option<usize>) -> SequenceEnd {
    let fixture = Fixture::new("sequence");
    fs::create_dir(fixture.0.join("sub")).unwrap();
    let request = fixture.request(sequence.result);
    if sequence.equal_standing {
        (sequence.call)(&request).unwrap();
    }
    let published = (sequence.published)(&request);
    let before = published.symlink_metadata().ok().map(|entry| entry.ino());
    recorder::start(fail, Some(&published));
    let ended = (sequence.call)(&request);
    let calls = recorder::take();
    SequenceEnd {
        fixture,
        request,
        ended,
        calls,
        before,
        published,
    }
}

struct SequenceEnd {
    fixture: Fixture,
    request: Request,
    ended: Result<(), FormatError>,
    calls: Vec<Call>,
    /// The inode of the file that stood at the published name ahead of the call.
    before: Option<u64>,
    published: PathBuf,
}

/// How many staging names stand beside `path`.
fn staged(path: &Path) -> usize {
    fs::read_dir(path.parent().unwrap())
        .unwrap()
        .filter(|entry| {
            let name = entry.as_ref().unwrap().file_name();
            name.to_string_lossy().starts_with(".result-staging-")
        })
        .count()
}

/// Group 2, for `assign` and `reply`: each sync noted with whether the published name stands.
/// Fresh, `assignments` and the result's directory are synced ahead of the instruction's link;
/// the equal retry starts with the file standing, syncs it and its directory, and makes no
/// link; a result in a directory that does not stand has each level above it synced ahead of
/// the publication, also where the result's directory alone is created and its parent is the one
/// level above. Rejects a name synced behind its end, which reads `true` at its sync, a file
/// synced through another handle than the one that wrote or read it, a function that syncs
/// no level above a result's directory it created where that one level is the deepest that stood,
/// and a top of the walk resolved past a `..` that the walk's own path still spells.
#[test]
fn assign_and_reply_sync_each_name_ahead_of_the_publication_that_needs_it() {
    for sequence in &SEQUENCES {
        let end = sequence_run(sequence, None);
        assert!(end.ended.is_ok(), "{}: {:?}", sequence.name, end.ended);
        let (paths, stood_at_each) = listed(sequence.calls);
        assert_eq!(end.fixture.paths(&end.calls), paths, "{}", sequence.name);
        assert_eq!(stands(&end.calls), stood_at_each, "{}", sequence.name);
        let after = end.published.symlink_metadata().unwrap().ino();
        if sequence.equal_standing {
            assert_eq!(end.before, Some(after), "{}: no new link", sequence.name);
        }
        assert_eq!(
            staged(&end.published),
            0,
            "{}: no staging name stays",
            sequence.name
        );
    }
}

/// Group 3, critical, for `assign` and `reply`: where call k fails, for each k of each
/// sequence, the function ends with an error that names call k's path, and the list ends at k.
/// On an empty destination with one writer the published name stands only where k is the sync
/// behind its link; a file that stood ahead of the call stays as it was. Rejects a dropped error
/// and a sync repeated in place.
///
/// Group 4, for `assign` and `reply`: behind that failure the function runs again and syncs
/// every level up to the result's directory, also those that stood, by the fresh sequence where
/// no link was made and by the equal retry's where it was. Rejects a walk that syncs only what
/// its call created. Where the first call created the result's directory, the second finds it
/// standing and syncs no level above it, as the README states.
#[test]
fn a_failed_sync_fails_assign_and_reply_and_a_second_call_syncs_every_level_again() {
    for sequence in &SEQUENCES {
        let (paths, _) = listed(sequence.calls);
        let last = paths.len() - 1;
        for k in 0..=last {
            let end = sequence_run(sequence, Some(k));
            let case = format!("{}, call {k}", sequence.name);
            assert_eq!(end.fixture.paths(&end.calls), &paths[..=k], "{case}");
            match &end.ended {
                Err(FormatError::Io { path, .. }) => assert_eq!(*path, end.calls[k].path, "{case}"),
                other => panic!("{case}: {other:?}"),
            }
            let after = end
                .published
                .symlink_metadata()
                .ok()
                .map(|entry| entry.ino());
            if sequence.equal_standing {
                assert_eq!(after, end.before, "{case}: the file that stood stays");
            } else {
                assert_eq!(after.is_some(), k == last, "{case}: the name stands");
            }
            assert_eq!(staged(&end.published), 0, "{case}: no staging name stays");
            recorder::start(None, None);
            let again = (sequence.call)(&end.request);
            let calls = recorder::take();
            assert!(again.is_ok(), "{case}, again: {again:?}");
            let second = if after.is_some() {
                sequence.again_linked
            } else {
                sequence.again_unlinked
            };
            assert_eq!(end.fixture.paths(&calls), second, "{case}, again");
        }
    }
}
