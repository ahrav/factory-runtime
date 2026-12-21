//! Groups 1 to 4 of the order of an update's syncs, on the recorder that stands in for the sync.
//! Each list is worked by hand from the order the activities hold to: a stage syncs its
//! evidence, then each directory from its attempt's up to the result's, and on up to the
//! deepest directory that stood where it created the result's; `assign` syncs each directory
//! from `assignments` up to the result's ahead of the publication, and `reply` the levels above
//! the result's directory that it created; the publication syncs, fresh, the staging file, then
//! (behind the link) its directory, and for an equal file that stands, that file, then its
//! directory.
//!
//! What these tests claim: that each sync was called, in that order, ahead of the function's
//! return, and that a failed sync fails the function. They claim nothing of the disk behind a
//! loss of power; no test cuts power.

use super::*;
use crate::update::recorder::{self, Call};
use crate::update::Outcome;
use std::os::unix::fs::MetadataExt;

/// A directory of its own under the system's temporary directory, removed on drop.
struct Fixture(PathBuf);

impl Fixture {
    fn new(name: &str) -> Fixture {
        let base = std::path::absolute(std::env::temp_dir()).unwrap();
        let dir = (0..)
            .map(|n| {
                base.join(format!(
                    "factory-runtime-order-{}-{name}-{n}",
                    std::process::id()
                ))
            })
            .find(|dir| match fs::create_dir(dir) {
                Ok(()) => true,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => false,
                Err(error) => panic!("create {}: {error}", dir.display()),
            })
            .unwrap();
        Fixture(dir)
    }

    /// A request of id `update-7` whose result is `result`, read from a file in the fixture.
    fn request(&self, result: &str) -> Request {
        let path = self.0.join("request.json");
        let text = format!(
            r#"{{"version": 0, "id": "update-7", "target": "board", "change": "Add a row",
            "owner": "ada", "successor": "lin", "duty_deadline_seconds": 5,
            "deadline_seconds": 30, "result": "{result}"}}"#
        );
        fs::write(&path, text).unwrap();
        Request::read(&path).unwrap()
    }

    /// Each call's path relative to the fixture, `.` for the fixture itself, with a staging
    /// file's name shown as `<staging>`.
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
                match path.to_string_lossy() {
                    shown if shown.is_empty() => ".".to_owned(),
                    shown => shown.into_owned(),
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

/// The application's stage of `request`, run on `command` with the recorder failing call
/// `fail`: the calls, and the message of the error with whether it carries details.
fn stage(request: &Request, command: &[String], fail: Option<usize>) -> StageEnd {
    recorder::start(fail, None);
    let dir = request.runs().join(APPLY);
    let ended = run_stage(command, "# Apply\n", &dir, request.beside(), identity);
    let calls = recorder::take();
    let ended = ended.map_err(|error| match error {
        ActivityError::Application(failure) => (
            failure.source_error().to_string(),
            // Details the activity built read as no encoded payload, and absent ones as none.
            !matches!(failure.details::<PathBuf>(), Ok(None)),
        ),
        other => panic!("expected an application failure, found {other:?}"),
    });
    StageEnd { calls, ended }
}

struct StageEnd {
    calls: Vec<Call>,
    ended: Result<PathBuf, (String, bool)>,
}

/// The stage's list where the result's directory stands, and where the request names a result
/// in `x/y`, which does not stand, beside the fixture, which does; with each, the list of the
/// next attempt behind a failure at a directory, where the first attempt left every name standing
/// but the next attempt's own.
const STAGE_LISTS: [(&str, &[&str], &[&str]); 2] = [
    (
        "result.json",
        &[
            "runs/update-7/apply/attempt-1/evidence.md",
            "runs/update-7/apply/attempt-1",
            "runs/update-7/apply",
            "runs/update-7",
            "runs",
            ".",
        ],
        &[
            "runs/update-7/apply/attempt-2/evidence.md",
            "runs/update-7/apply/attempt-2",
            "runs/update-7/apply",
            "runs/update-7",
            "runs",
            ".",
        ],
    ),
    (
        "x/y/result.json",
        &[
            "x/y/runs/update-7/apply/attempt-1/evidence.md",
            "x/y/runs/update-7/apply/attempt-1",
            "x/y/runs/update-7/apply",
            "x/y/runs/update-7",
            "x/y/runs",
            "x/y",
            "x",
            ".",
        ],
        &[
            "x/y/runs/update-7/apply/attempt-2/evidence.md",
            "x/y/runs/update-7/apply/attempt-2",
            "x/y/runs/update-7/apply",
            "x/y/runs/update-7",
            "x/y/runs",
            "x/y",
        ],
    ),
];

/// Group 1, critical: at the stage's return, on success and on a failure that carries the
/// evidence, the evidence, the attempt's directory, the stage's, `runs/<id>`, `runs` and the
/// result's directory stand synced, in that order; where the stage created the result's
/// directory, each level above it up to the deepest that stood. A failure with no evidence syncs
/// nothing. Rejects the syncs in the reply alone, and a walk that ends below the result's
/// directory.
#[test]
fn a_stage_syncs_its_evidence_and_each_level_up_to_the_results_directory_ahead_of_its_end() {
    for (result, list, _) in STAGE_LISTS {
        for status in [0, 1] {
            let fixture = Fixture::new("stage");
            let request = fixture.request(result);
            let end = stage(&request, &writes_evidence(status), None);
            assert_eq!(fixture.paths(&end.calls), list, "{result}, status {status}");
            match (status, end.ended) {
                (0, Ok(evidence)) => assert!(evidence.ends_with("attempt-1/evidence.md")),
                (1, Err((_, details))) => assert!(details, "the failure carries the evidence"),
                (_, other) => panic!("{result}, status {status}: {other:?}"),
            }
        }
    }
    let fixture = Fixture::new("stage-none");
    let request = fixture.request("result.json");
    let script = "exit 1".to_owned();
    let end = stage(&request, &["sh".into(), "-c".into(), script], None);
    assert_eq!(
        end.calls,
        [],
        "a failure with no evidence certifies nothing"
    );
    assert!(matches!(end.ended, Err((_, false))), "{:?}", end.ended);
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
    for (result, list, second) in STAGE_LISTS {
        for status in [0, 1] {
            for k in 0..list.len() {
                let fixture = Fixture::new("stage-fail");
                let request = fixture.request(result);
                let end = stage(&request, &writes_evidence(status), Some(k));
                let case = format!("{result}, status {status}, call {k}");
                assert_eq!(fixture.paths(&end.calls), &list[..=k], "{case}");
                let named = format!("{}: ", end.calls[k].path.display());
                match end.ended {
                    Err((message, false)) => assert!(message.starts_with(&named), "{case}"),
                    other => panic!("{case}: {other:?}"),
                }
                if k == 0 {
                    continue;
                }
                let again = stage(&request, &writes_evidence(status), None);
                assert_eq!(fixture.paths(&again.calls), second, "{case}, again");
            }
        }
    }
}

/// A result of `update-7` with evidence; the reply does not read the evidence.
fn completed() -> UpdateResult {
    UpdateResult {
        id: "update-7".into(),
        outcome: Outcome::Completed,
        answered_by: Some("ada".into()),
        evidence: Some("/evidence.md".into()),
    }
}

/// One function and sequence of groups 2 to 4: the request's result, whether the function ran
/// once ahead, so that its file stands with equal bytes, the call and the name it publishes,
/// the list worked by hand with whether that name stood at each sync, and the list of a second
/// call behind a failure ahead of the link and behind one at the link's sync, the last.
struct Sequence {
    name: &'static str,
    result: &'static str,
    ahead: bool,
    call: fn(&Request) -> Result<(), FormatError>,
    published: fn(&Request) -> PathBuf,
    calls: &'static [(&'static str, bool)],
    again_unlinked: &'static [&'static str],
    again_linked: &'static [&'static str],
}

fn assign(request: &Request) -> Result<(), FormatError> {
    lay_instruction(request, "ada")
}

fn instruction(request: &Request) -> PathBuf {
    request.instruction("ada")
}

fn reply(request: &Request) -> Result<(), FormatError> {
    write_result(request, &completed())
}

fn result(request: &Request) -> PathBuf {
    request.result().to_path_buf()
}

const ASSIGN_FRESH: [&str; 4] = [
    "assignments",
    ".",
    "assignments/ada/<staging>",
    "assignments/ada",
];
const ASSIGN_EQUAL: [&str; 4] = [
    "assignments",
    ".",
    "assignments/ada/update-7.md",
    "assignments/ada",
];
const ASSIGN_BELOW: [&str; 4] = [
    "x/y/assignments",
    "x/y",
    "x/y/assignments/ada/<staging>",
    "x/y/assignments/ada",
];
const ASSIGN_BELOW_EQUAL: [&str; 4] = [
    "x/y/assignments",
    "x/y",
    "x/y/assignments/ada/update-7.md",
    "x/y/assignments/ada",
];

const SEQUENCES: [Sequence; 6] = [
    Sequence {
        name: "assign, fresh",
        result: "result.json",
        ahead: false,
        call: assign,
        published: instruction,
        calls: &[
            ("assignments", false),
            (".", false),
            ("assignments/ada/<staging>", false),
            ("assignments/ada", true),
        ],
        again_unlinked: &ASSIGN_FRESH,
        again_linked: &ASSIGN_EQUAL,
    },
    Sequence {
        name: "assign, the equal retry",
        result: "result.json",
        ahead: true,
        call: assign,
        published: instruction,
        calls: &[
            ("assignments", true),
            (".", true),
            ("assignments/ada/update-7.md", true),
            ("assignments/ada", true),
        ],
        again_unlinked: &ASSIGN_EQUAL,
        again_linked: &ASSIGN_EQUAL,
    },
    Sequence {
        name: "assign, the result's directory created",
        result: "x/y/result.json",
        ahead: false,
        call: assign,
        published: instruction,
        calls: &[
            ("x/y/assignments", false),
            ("x/y", false),
            ("x", false),
            (".", false),
            ("x/y/assignments/ada/<staging>", false),
            ("x/y/assignments/ada", true),
        ],
        again_unlinked: &ASSIGN_BELOW,
        again_linked: &ASSIGN_BELOW_EQUAL,
    },
    Sequence {
        name: "reply, fresh",
        result: "result.json",
        ahead: false,
        call: reply,
        published: result,
        calls: &[("<staging>", false), (".", true)],
        again_unlinked: &["<staging>", "."],
        again_linked: &["result.json", "."],
    },
    Sequence {
        name: "reply, the equal retry",
        result: "result.json",
        ahead: true,
        call: reply,
        published: result,
        calls: &[("result.json", true), (".", true)],
        again_unlinked: &["result.json", "."],
        again_linked: &["result.json", "."],
    },
    Sequence {
        name: "reply, the result's directory created",
        result: "x/y/result.json",
        ahead: false,
        call: reply,
        published: result,
        calls: &[
            ("x", false),
            (".", false),
            ("x/y/<staging>", false),
            ("x/y", true),
        ],
        again_unlinked: &["x/y/<staging>", "x/y"],
        again_linked: &["x/y/result.json", "x/y"],
    },
];

/// Runs `sequence` on a fixture of its own with the recorder failing call `fail`: the fixture,
/// the request, the end and the calls.
fn sequence_run(sequence: &Sequence, fail: Option<usize>) -> SequenceEnd {
    let fixture = Fixture::new("sequence");
    let request = fixture.request(sequence.result);
    if sequence.ahead {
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
/// the publication. Rejects a name synced behind its end, which reads `true` at its sync.
#[test]
fn assign_and_reply_sync_each_name_ahead_of_the_publication_that_needs_it() {
    for sequence in &SEQUENCES {
        let end = sequence_run(sequence, None);
        assert!(end.ended.is_ok(), "{}: {:?}", sequence.name, end.ended);
        let (paths, stood) = listed(sequence.calls);
        assert_eq!(end.fixture.paths(&end.calls), paths, "{}", sequence.name);
        assert_eq!(stands(&end.calls), stood, "{}", sequence.name);
        let after = end.published.symlink_metadata().unwrap().ino();
        if sequence.ahead {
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
            let stands = end
                .published
                .symlink_metadata()
                .ok()
                .map(|entry| entry.ino());
            if sequence.ahead {
                assert_eq!(stands, end.before, "{case}: the file that stood stays");
            } else {
                assert_eq!(stands.is_some(), k == last, "{case}: the name stands");
            }
            assert_eq!(staged(&end.published), 0, "{case}: no staging name stays");
            recorder::start(None, None);
            let again = (sequence.call)(&end.request);
            let calls = recorder::take();
            assert!(again.is_ok(), "{case}, again: {again:?}");
            let second = if stands.is_some() {
                sequence.again_linked
            } else {
                sequence.again_unlinked
            };
            assert_eq!(end.fixture.paths(&calls), second, "{case}, again");
        }
    }
}
