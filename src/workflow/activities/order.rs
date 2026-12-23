//! Groups 1 to 4 of the order of an update's syncs, on the recorder that stands in for the sync.
//! Each list is worked by hand from the order that ticket 42 states ("The order" and "Above the
//! result's directory"): a stage syncs its evidence, then each directory from its attempt's up
//! to the result's, and on up to the deepest directory that stood where it created the result's;
//! an install and an application sync their instruction, then those same directories, ahead of
//! their command's start as well (issue 190), and a verification does not;
//! `assign` syncs each directory from `assignments` up to the result's ahead of the publication,
//! and `reply` the levels above the result's directory that it created; the publication syncs,
//! fresh, the staging file, then (behind the link) its directory, and for an equal file that
//! stands, that file, then its directory. A file's sync goes through the handle that wrote or
//! read it where the function holds one: the publication's files and an attempt's instruction do,
//! shown as `<path> by handle`, and a stage's evidence, which its command wrote, does not.
//!
//! What these tests claim: that each sync was called, in that order, ahead of the function's
//! return, and that a failed sync fails the function. They claim nothing of the disk behind a
//! loss of power; no test cuts power. The eight assignment and reply sequences call the inner
//! writers directly; they do not check the activity order through the hold take and release.

use super::*;
use crate::update::recorder::{self, Call};
use crate::update::Outcome;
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
    recorder::start(fail, None);
    let read_behind = std::cell::Cell::new(None);
    let read = |evidence| {
        read_behind.set(Some(recorder::noted()));
        Ok(evidence)
    };
    let limit = ACTIVITY_TIMEOUT;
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
                // `details` reads the details the activity built as of no encoding, and reads
                // absent details as none.
                carries_evidence: !matches!(failure.details::<PathBuf>(), Ok(None)),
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

/// A stage's failure: its message, and whether its details carry the evidence.
#[derive(Debug)]
struct Failed {
    message: String,
    carries_evidence: bool,
}

/// The lists of one stage's case, with `apply` standing for the stage's name: a verification's
/// whole, and an install's and an application's behind their command.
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
    /// The syncs of `stage` by `list`, its evidence's: an install and an application sync ahead of
    /// their command's start the instruction, through the handle that wrote it, then the same
    /// directories.
    fn of(list: &[&str], stage: &str) -> Vec<String> {
        let behind: Vec<_> = list.iter().map(|path| path.replace(APPLY, stage)).collect();
        if stage == VERIFY {
            return behind;
        }
        let instruction = behind[0].replace("evidence.md", "instruction.md by handle");
        let ahead = [&[instruction][..], &behind[1..]].concat();
        [ahead, behind].concat()
    }

    /// How many syncs of `stage` by `list` stand ahead of its command's start.
    fn ahead(list: &[&str], stage: &str) -> usize {
        if stage == VERIFY {
            0
        } else {
            list.len()
        }
    }
}

/// Each stage, and the status its command ends at, of the lists' cases.
const STAGE_ENDS: [(&str, u8); 6] = [
    (INSTALL, 0),
    (INSTALL, 1),
    (APPLY, 0),
    (APPLY, 1),
    (VERIFY, 0),
    (VERIFY, 1),
];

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

/// Group 1, critical: at the return of each stage, `install`, `apply` and `verify`, on success and
/// on a failure that carries the evidence, the evidence, the attempt's directory, the stage's,
/// `runs/<id>`, `runs` and the result's directory stand synced, in that order; where the stage
/// created the result's directory, each level above it up to the deepest that stood. The stage
/// reads its evidence, for its return and for a failure's details, behind the last of those
/// syncs. A failure with no evidence syncs nothing behind its command. Rejects the syncs in the
/// reply alone, a walk
/// that ends below the result's directory, and a reading taken ahead of the syncs.
///
/// When the evidence path names a symbolic link, the stage reports the path and fails before the
/// first sync behind its command for statuses 0 and 1.
///
/// An install's and an application's list begins with the instruction's syncs, a verification's
/// holds none of them.
#[test]
fn a_stage_syncs_its_evidence_and_each_level_up_to_the_results_directory_ahead_of_its_end() {
    for lists in &STAGE_LISTS {
        for (name, status) in STAGE_ENDS {
            let fixture = Fixture::new("stage");
            let request = fixture.request(lists.result);
            let end = stage(&request, name, &writes_evidence(status), None);
            let case = format!("{}, {name}, status {status}", lists.result);
            let first = StageLists::of(lists.first, name);
            assert_eq!(fixture.paths(&end.calls), first, "{case}");
            assert_eq!(end.read_behind, Some(first.len()), "{case}: the read");
            match (status, end.ended) {
                (0, Ok(evidence)) => assert!(evidence.ends_with("attempt-1/evidence.md")),
                (1, Err(failed)) => assert!(failed.carries_evidence, "{case}"),
                (_, other) => panic!("{case}: {other:?}"),
            }
        }
    }
    let fixture = Fixture::new("stage-none");
    let request = fixture.request("result.json");
    let script = "exit 1".to_owned();
    let end = stage(&request, APPLY, &["sh".into(), "-c".into(), script], None);
    let ahead = StageLists::ahead(STAGE_LISTS[0].first, APPLY);
    assert_eq!(
        end.calls.len(),
        ahead,
        "a failure with no evidence syncs nothing behind its command"
    );
    assert!(
        matches!(&end.ended, Err(failed) if !failed.carries_evidence),
        "{:?}",
        end.ended
    );
    for status in [0, 1] {
        let fixture = Fixture::new("stage-linked");
        let request = fixture.request("result.json");
        let end = stage(&request, APPLY, &links_evidence(status), None);
        let case = format!("linked evidence, status {status}");
        assert_eq!(
            end.calls.len(),
            ahead,
            "{case}: {:?}",
            fixture.paths(&end.calls)
        );
        let evidence = fixture.0.join("runs/update-7/apply/attempt-1/evidence.md");
        let named = format!("{}: expected a regular file", evidence.display());
        match end.ended {
            Err(failed) if !failed.carries_evidence => {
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
/// place and a failure that still reports its evidence. Where call k stands ahead of the
/// command's start, no command started and nothing of the attempt is left. Rejects an attempt
/// that a refused start leaves, which takes a number.
///
/// Group 4, for the stages: behind a failure at a directory the stage runs again, in its next
/// attempt's directory, and syncs every level up to the result's directory, where every name
/// but the new attempt's stood. Rejects a walk that syncs only what its attempt created. Where
/// the first attempt created the result's directory, the second finds it standing and syncs no
/// level above it, as the README states. Behind a failure ahead of the start the attempt's number
/// is free, and the next attempt takes it.
#[test]
fn a_failed_sync_fails_the_stage_and_its_next_attempt_syncs_every_level_again() {
    for lists in &STAGE_LISTS {
        for (name, status) in STAGE_ENDS {
            let first = StageLists::of(lists.first, name);
            let ahead = StageLists::ahead(lists.first, name);
            for k in 0..first.len() {
                let fixture = Fixture::new("stage-fail");
                let request = fixture.request(lists.result);
                let end = stage(&request, name, &writes_evidence(status), Some(k));
                let case = format!("{}, {name}, status {status}, call {k}", lists.result);
                assert_eq!(fixture.paths(&end.calls), &first[..=k], "{case}");
                let path = end.calls[k].path.display();
                let unstarted = k < ahead;
                let named = if unstarted {
                    format!("the run failed: {path}: ")
                } else {
                    format!("{path}: ")
                };
                match end.ended {
                    Err(failed) if !failed.carries_evidence => {
                        assert!(failed.message.starts_with(&named), "{case}");
                        assert!(failed.message.contains("the sync failed"), "{case}");
                        let run = "; the run: the process ended with";
                        let ran = !unstarted && status == 1;
                        assert_eq!(failed.message.contains(run), ran, "{case}");
                    }
                    other => panic!("{case}: {other:?}"),
                }
                let left = fs::read_dir(request.runs().join(name)).unwrap().count();
                assert_eq!(left, usize::from(!unstarted), "{case}: the attempts left");
                // The evidence's own sync; group 4 starts behind a directory's.
                if k == ahead {
                    continue;
                }
                let again = stage(&request, name, &writes_evidence(status), None);
                let mut second = StageLists::of(lists.again, name);
                if unstarted {
                    let numbered = second.iter().map(|p| p.replace("attempt-2", "attempt-1"));
                    second = numbered.collect();
                }
                assert_eq!(fixture.paths(&again.calls), second, "{case}, again");
            }
        }
    }
}

/// An install's and an application's command starts behind the last sync of its instruction
/// (issue 190): at that sync, and at the first, the instruction's own, the instruction stands with
/// its bytes, and a command that says at once
/// that it started has said nothing 0.2 seconds, the case's made delay, behind the last. Rejects a
/// runner that starts the command beside those syncs, over which a loss of power can leave a version
/// or a change at the target that no file of the duty states, and one that writes the bytes behind
/// their file's sync.
#[test]
fn an_acting_command_starts_behind_the_syncs_of_its_instruction() {
    for name in [INSTALL, APPLY] {
        let fixture = Fixture::new("start");
        let request = fixture.request("result.json");
        let started = fixture.0.join("started");
        let script = ": >\"$0\"; printf 'Done.\\n' >\"$2\"";
        let marker = started.to_str().unwrap();
        let command = ["sh", "-c", script, marker].map(str::to_owned);
        let instruction = request.runs().join(name).join("attempt-1/instruction.md");
        let seen = std::rc::Rc::new(std::cell::RefCell::new(None));
        let (note, watched) = (seen.clone(), started.clone());
        let written = std::rc::Rc::new(std::cell::RefCell::new(None));
        let (first, path) = (written.clone(), instruction.clone());
        recorder::start(None, None);
        recorder::at_next_call(move || *first.borrow_mut() = fs::read_to_string(path).ok());
        recorder::on(
            StageLists::ahead(STAGE_LISTS[0].first, name) - 1,
            move || {
                std::thread::sleep(Duration::from_millis(200));
                let laid = fs::read_to_string(&instruction).ok();
                *note.borrow_mut() = Some((laid, watched.exists()));
            },
        );
        let ended = run_applier(&command, &request, name, None, "# Act\n", ACTIVITY_TIMEOUT);
        recorder::take();
        assert!(ended.is_ok(), "{name}: {ended:?}");
        let laid = Some("# Act\n".to_owned());
        assert_eq!(
            *written.borrow(),
            laid,
            "{name}: at the instruction's own sync"
        );
        assert_eq!(*seen.borrow(), Some((laid, false)), "{name}");
        assert!(started.exists(), "{name}: the command ran");
    }
}

/// A sync ahead of the start that fails once is ridden out inside the attempt, whose allowance
/// stands 10 seconds on: the next making takes the same number, syncs its own instruction and every
/// directory again, up to the deepest that stood ahead of the first making, which made the
/// result's, and the command, which counts its starts outside the attempt, starts once.
/// Rejects a stage that ends at the failed sync, a next making that takes another number or whose
/// walk ends at what the first one made, and a runner that starts the command behind the failed sync
/// as well.
#[test]
fn a_failed_sync_ahead_of_the_start_is_made_again_inside_the_attempt() {
    let lists = &STAGE_LISTS[1];
    let last = StageLists::ahead(lists.first, APPLY) - 1;
    for (name, k) in [(INSTALL, 0), (INSTALL, last), (APPLY, 0), (APPLY, last)] {
        let fixture = Fixture::new("ridden");
        let request = fixture.request(lists.result);
        let starts = fixture.0.join("starts");
        let script = "echo started >>\"$0\"; printf 'Done.\\n' >\"$2\"";
        let command = ["sh", "-c", script, starts.to_str().unwrap()].map(str::to_owned);
        let until = Instant::now() + Duration::from_secs(10);
        let gone = || false;
        let bound = Some(Bound { until, gone: &gone });
        recorder::start(Some(k), None);
        let ended = run_applier(&command, &request, name, bound, "", ACTIVITY_TIMEOUT);
        let calls = fixture.paths(&recorder::take());
        let list = StageLists::of(lists.first, name);
        assert_eq!(calls, [&list[..=k], &list[..]].concat(), "{name}, call {k}");
        let evidence = request.runs().join(name).join("attempt-1/evidence.md");
        assert_eq!(ended.ok(), Some(evidence), "{name}, call {k}");
        assert_eq!(fs::read_to_string(&starts).unwrap(), "started\n", "{name}");
    }
}

/// An install or an application whose evidence or its directory fails its sync: a refusal, status
/// 3, is not run again, and a failure at 0 is (the second review round, C12). Rejects a retry.
/// The calls counted are those behind the command: ahead of its start nothing ran and no refusal
/// stands.
#[test]
fn a_refusal_whose_evidence_fails_its_sync_is_still_a_refusal() {
    let cases = [INSTALL, APPLY].map(|n| [(n, 0, 0), (n, 0, 1), (n, 3, 0), (n, 3, 1)]);
    for (name, status, k) in cases.concat() {
        let (fixture, case) = (Fixture::new("refusal"), format!("{name}, {status}, {k}"));
        let (command, request) = (writes_evidence(status), fixture.request("result.json"));
        let ahead = StageLists::ahead(STAGE_LISTS[0].first, name);
        recorder::start(Some(ahead + k), None);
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
    lay_instruction(request, "ada", 1)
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

const SEQUENCES: [Sequence; 8] = [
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
];

/// Runs `sequence` on a fixture of its own with the recorder failing call `fail`.
fn sequence_run(sequence: &Sequence, fail: Option<usize>) -> SequenceEnd {
    let fixture = Fixture::new("sequence");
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
/// synced through another handle than the one that wrote or read it, and a function that syncs
/// no level above a result's directory it created where that one level is the deepest that stood.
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
