//! Groups 1 to 4 of the order of an update's syncs, on the recorder that stands in for the sync.
//! Each list is worked by hand from the order that ticket 42 states ("The order" and "Above the
//! result's directory"): a stage syncs its evidence, then each directory from its attempt's up
//! to the result's, and on up to the deepest directory that stood where it created the result's;
//! an install and an application sync their instruction ahead of their command's start as well
//! (issue 190), then each directory from their attempt's up for as long as the worker can make a
//! name there, whatever stood ahead of them, and a verification does not;
//! `assign` syncs each directory from `assignments` up by that same rule ahead of the publication,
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

use super::ends::reported_by;
use super::*;
use crate::update::recorder::{self, Call};
use crate::update::Outcome;
use serde_json::{json, Value};
use std::io::ErrorKind::{PermissionDenied, ReadOnlyFilesystem};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::sync::OnceLock;

/// In a list, the directories of [`above`], which a walk that goes on past the fixture syncs.
const ABOVE: &str = "<above the fixture>";

/// Whether this process makes a directory in `dir`, which it removes again: whether `dir` takes a
/// name, by the act itself and by no word of the code under test.
fn takes(dir: &Path) -> bool {
    let own = dir.join(format!("factory-runtime-above-{}", std::process::id()));
    match fs::create_dir(&own) {
        Ok(()) => fs::remove_dir(&own).map(|()| true).unwrap(),
        Err(error) => {
            let refused = matches!(error.kind(), PermissionDenied | ReadOnlyFilesystem);
            assert!(refused, "create {}: {error}", own.display());
            false
        }
    }
}

/// The directories above a case's own that a walk syncs, from the system's temporary directory up,
/// for as long as each [`takes`] a name, so that the lists hold for any user and any place of it.
pub(super) fn above() -> &'static [PathBuf] {
    static FOUND: OnceLock<Vec<PathBuf>> = OnceLock::new();
    FOUND.get_or_init(|| {
        let base = std::env::temp_dir().canonicalize().unwrap();
        let dirs = base.ancestors().take_while(|dir| takes(dir));
        dirs.map(Path::to_path_buf).collect()
    })
}

/// `list` with [`ABOVE`] as the directories it stands for.
fn whole(list: &[&str]) -> Vec<String> {
    let each = |path: &&str| match *path {
        ABOVE => above().iter().map(|d| d.display().to_string()).collect(),
        path => vec![path.to_owned()],
    };
    list.iter().flat_map(each).collect()
}

/// A directory of its own under the system's temporary directory, removed on drop: it is the first
/// of its names that this call creates.
pub(super) struct Fixture(pub(super) PathBuf);

impl Fixture {
    pub(super) fn new(name: &str) -> Fixture {
        let base = std::env::temp_dir().canonicalize().unwrap();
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
    let each = |&(path, stood): &(&str, bool)| whole(&[path]).into_iter().map(move |p| (p, stood));
    calls.iter().flat_map(each).unzip()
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

/// The lists of one stage's case, with `apply` standing for the stage's name: a verification's
/// whole, and an install's and an application's behind their command.
struct StageLists {
    /// The request's result.
    result: &'static str,
    /// The first attempt's syncs, up to the fixture, the deepest directory that stood.
    first: &'static [&'static str],
    /// The next attempt's syncs behind a failure at a directory, where the first attempt left
    /// every name standing but the next attempt's own.
    again: &'static [&'static str],
}

impl StageLists {
    /// The syncs of the first attempt of `stage`, or, where `again`, of the next: an install and an
    /// application sync ahead of their command's start the instruction, through the handle that
    /// wrote it, then the attempt's directory and each above it, up to the fixture and past it, in
    /// the first attempt and in the next alike.
    fn of(&self, stage: &str, again: bool) -> Vec<String> {
        let named = |list: &[&str]| -> Vec<_> {
            let paths = list.iter().map(|path| path.replace(APPLY, stage));
            paths.collect()
        };
        let behind = named(if again { self.again } else { self.first });
        if stage == VERIFY {
            return behind;
        }
        let instruction = behind[0].replace("evidence.md", "instruction.md by handle");
        let own = [instruction, behind[1].clone()];
        [
            &own[..],
            &named(&self.first[2..]),
            &whole(&[ABOVE]),
            &behind,
        ]
        .concat()
    }

    /// How many syncs of `stage` stand ahead of its command's start.
    fn ahead(&self, stage: &str) -> usize {
        if stage == VERIFY {
            0
        } else {
            self.first.len() + above().len()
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
/// syncs. A failed run's details are the path of its evidence. A run that wrote no evidence, at
/// status 0 or 1, one that the runner stopped behind evidence it wrote, whose details are the stop
/// in the place of the evidence, and one whose program does not stand sync nothing behind their
/// command and read nothing. Rejects the syncs in the reply alone, a walk that ends below the
/// result's directory, a reading taken ahead of the syncs, details of another value than the
/// evidence's path, and syncs behind every run that ended.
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
            let first = lists.of(name, false);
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
    for name in [VERIFY, APPLY] {
        let ahead = STAGE_LISTS[0].ahead(name);
        for (case, command, details) in unsynced.clone() {
            let fixture = Fixture::new("stage-none");
            let request = fixture.request("result.json");
            let end = stage_within(&request, name, &command, None, Duration::from_secs(1));
            let case = format!("{name}, {case}");
            assert_eq!(end.calls.len(), ahead, "{case}: a sync behind the command");
            assert_eq!(end.read_behind, None, "{case}: a read");
            let failed = end.ended.expect_err(&case);
            assert_eq!(failed.details, details, "{case}: {}", failed.message);
        }
    }
    let ahead = STAGE_LISTS[0].ahead(APPLY);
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
/// place and a failure that still reports its evidence. Where call k stands ahead of the
/// command's start, no command started and nothing of the attempt is left. Rejects an attempt
/// that a refused start leaves, which takes a number.
///
/// Group 4, for the stages: behind a failure at a directory the stage runs again, in its next
/// attempt's directory, and syncs every level up to the result's directory, where every name
/// but the new attempt's stood. Rejects a walk that syncs only what its attempt created. Where
/// the first attempt created the result's directory, the second finds it standing: ahead of an
/// install's and an application's start it syncs each level above it all the same, and behind the
/// command none. Behind a failure ahead of the start the attempt's number
/// is free, and the next attempt takes it.
#[test]
fn a_failed_sync_fails_the_stage_and_its_next_attempt_syncs_every_level_again() {
    for lists in &STAGE_LISTS {
        for (name, status) in STAGE_ENDS {
            let first = lists.of(name, false);
            let ahead = lists.ahead(name);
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
                    Err(failed) if failed.details.is_none() => {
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
                let mut second = lists.of(name, true);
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
/// that it started has said nothing 0.2 seconds, the case's made delay, behind the last. The
/// instruction's own sync goes through the handle that wrote it: the runner hands its handle, and
/// the one handle of the file that this process holds there is open for writing alone. Rejects a
/// runner that starts the command beside those syncs, over which a loss of power can leave a version
/// or a change at the target that no file of the duty states, one that writes the bytes behind
/// their file's sync, and one that opens the file again for it, through which a write that failed
/// ahead of that open need not be told.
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
        recorder::at_next_call(move || {
            let modes = access_modes(&path);
            *first.borrow_mut() = Some((fs::read_to_string(path).ok(), modes));
        });
        recorder::on(STAGE_LISTS[0].ahead(name) - 1, move || {
            std::thread::sleep(Duration::from_millis(200));
            let laid = fs::read_to_string(&instruction).ok();
            *note.borrow_mut() = Some((laid, watched.exists()));
        });
        let ended = run_applier(&command, &request, name, None, "# Act\n", ACTIVITY_TIMEOUT);
        let calls = recorder::take();
        assert!(ended.is_ok(), "{name}: {ended:?}");
        assert!(calls[0].held, "{name}: the runner handed no handle");
        let laid = Some("# Act\n".to_owned());
        assert_eq!(
            *written.borrow(),
            Some((laid.clone(), vec![1])),
            "{name}: at the instruction's own sync"
        );
        assert_eq!(*seen.borrow(), Some((laid, false)), "{name}");
        assert!(started.exists(), "{name}: the command ran");
    }
}

/// The access mode of each handle of `path` that this process holds: 0 for reading, 1 for writing
/// and 2 for both, the last digit of the octal flags that `/proc/self/fdinfo` gives.
fn access_modes(path: &Path) -> Vec<u32> {
    let handles = fs::read_dir("/proc/self/fd").unwrap().flatten();
    let own = handles.filter(|fd| fs::read_link(fd.path()).is_ok_and(|to| to == path));
    let mode = |fd: fs::DirEntry| {
        let info = Path::new("/proc/self/fdinfo").join(fd.file_name());
        let info = fs::read_to_string(info).unwrap();
        let flags = info.lines().find_map(|line| line.strip_prefix("flags:"));
        u32::from_str_radix(flags.unwrap().trim(), 8).unwrap() & 3
    };
    own.map(mode).collect()
}

/// A sync ahead of the start that fails once is ridden out inside the attempt, whose allowance
/// stands 10 seconds on: the next making comes a second later, takes the same number, syncs its own
/// instruction and every directory again, and the command, which counts its starts outside the
/// attempt, starts once. Where the allowance stands 1.5 seconds on, so that a making a second later
/// would have no second left of it, none comes, no command starts and the stage ends at the failed
/// sync.
/// Rejects a stage that ends at the failed sync whatever its allowance, a next making that takes
/// another number or whose walk ends at what the first one made, a runner that starts the command
/// behind the failed sync as well, and one that makes the attempt again at once or with no look at
/// the allowance.
#[test]
fn a_failed_sync_ahead_of_the_start_is_made_again_inside_the_attempt() {
    let lists = &STAGE_LISTS[1];
    let last = lists.ahead(APPLY) - 1;
    for (name, k) in [(INSTALL, 0), (INSTALL, last), (APPLY, 0), (APPLY, last)] {
        let fixture = Fixture::new("ridden");
        let request = fixture.request(lists.result);
        let starts = fixture.0.join("starts");
        let script = "echo started >>\"$0\"; printf 'Done.\\n' >\"$2\"";
        let command = ["sh", "-c", script, starts.to_str().unwrap()].map(str::to_owned);
        let gone = || false;
        let act = |fixture: &Fixture, allowance| {
            let request = fixture.request(lists.result);
            let until = Instant::now() + Duration::from_millis(allowance);
            let bound = Some(Bound {
                starts_by: until,
                until,
                gone: &gone,
            });
            recorder::start(Some(k), None);
            let ended = run_applier(&command, &request, name, bound, "", ACTIVITY_TIMEOUT);
            (ended, fixture.paths(&recorder::take()))
        };
        let begun = Instant::now();
        let (ended, calls) = act(&fixture, 10_000);
        let waited = begun.elapsed();
        let list = lists.of(name, false);
        assert_eq!(calls, [&list[..=k], &list[..]].concat(), "{name}, call {k}");
        let evidence = request.runs().join(name).join("attempt-1/evidence.md");
        assert_eq!(ended.ok(), Some(evidence), "{name}, call {k}");
        assert!(waited >= Duration::from_secs(1), "{name}, {k}: {waited:?}");
        let (ended, calls) = act(&Fixture::new("spent"), 1_500);
        assert_eq!(calls, list[..=k], "{name}, call {k}: the allowance spent");
        let ended = format!("{:?}", ended.expect_err("a failed sync"));
        assert!(ended.contains("the sync failed"), "{name}, {k}: {ended}");
        assert_eq!(fs::read_to_string(&starts).unwrap(), "started\n", "{name}");
    }
}

/// The syncs ahead of the command's start, of `stage`'s run on `request` inside `bound` with the
/// recorder failing call `fail`: the list up to the first sync at which the attempt's evidence,
/// which the command alone writes, stands.
fn syncs_ahead(
    (fixture, request): (&Fixture, &Request),
    stage: &str,
    attempt: u8,
    bound: Option<Bound<'_>>,
    fail: Option<usize>,
) -> (Result<PathBuf, ActivityError>, Vec<String>) {
    let evidence = format!("{stage}/attempt-{attempt}/evidence.md");
    recorder::start(fail, Some(&request.runs().join(evidence)));
    let command = writes_evidence(0);
    let ended = run_applier(&command, request, stage, bound, "", ACTIVITY_TIMEOUT);
    let mut calls = recorder::take();
    calls.truncate(calls.iter().take_while(|call| !call.stands).count());
    (ended, fixture.paths(&calls))
}

/// The syncs that stand ahead of `stage`'s start in `attempt` where `beside` lists the directories
/// that take a name, from the result's up: worked by hand from the rule.
fn start_list(stage: &str, attempt: u8, beside: &[&str]) -> Vec<String> {
    let runs = format!("{}/runs", beside[0]);
    let of = format!("{runs}/update-7/{stage}/attempt-{attempt}");
    let own = [
        format!("{of}/instruction.md by handle"),
        of,
        format!("{runs}/update-7/{stage}"),
        format!("{runs}/update-7"),
        runs,
    ];
    [&own[..], &whole(beside)].concat()
}

/// The parent of the result's directory, whose sync fails behind the create of both, is synced
/// ahead of the command's start by the further making inside the attempt, and again by a later
/// attempt, which finds each directory standing. Rejects a walk that ends at the deepest
/// directory that stood ahead of its own call: the later attempt's then ends at `x/y`, and a
/// loss of power takes `x/y` with the instruction behind a command that changed the target.
#[test]
fn a_parent_whose_sync_failed_is_synced_by_the_further_making_and_by_a_later_attempt() {
    for name in [INSTALL, APPLY] {
        let fixture = Fixture::new("parent-failed");
        let request = fixture.request("x/y/result.json");
        let (until, gone) = (Instant::now() + Duration::from_secs(10), || false);
        let bound = Some(Bound {
            starts_by: until,
            until,
            gone: &gone,
        });
        let list = start_list(name, 1, &["x/y", "x", ".", ABOVE]);
        let parent = list.iter().position(|path| path == "x").unwrap();
        let of = (&fixture, &request);
        let (ended, calls) = syncs_ahead(of, name, 1, bound, Some(parent));
        assert!(ended.is_ok(), "{name}: {ended:?}");
        assert_eq!(calls, [&list[..=parent], &list].concat(), "{name}");
        let (ended, calls) = syncs_ahead(of, name, 2, None, None);
        assert!(ended.is_ok(), "{name}, later: {ended:?}");
        let list = start_list(name, 2, &["x/y", "x", ".", ABOVE]);
        assert_eq!(calls, list, "{name}, later");
    }
}

/// A result's directory that stands with its parent unsynced, as a worker killed behind the create
/// leaves it, here made by the case: the start of an install and of an application, a take of the
/// hold, where it links and where its line stands, and a laying each sync the parent and what is
/// above it, ahead of the start, of the link and of the instruction. Rejects a walk that takes a
/// directory that stands for one whose name is durable.
#[test]
fn a_parent_left_unsynced_by_a_killed_worker_is_synced_by_each_start_take_and_laying() {
    let walk = ["x/y", "x", ".", ABOVE];
    for name in [INSTALL, APPLY] {
        let fixture = Fixture::new("parent-killed");
        let request = fixture.request("x/y/result.json");
        fs::create_dir_all(request.beside()).unwrap();
        let (ended, calls) = syncs_ahead((&fixture, &request), name, 1, None, None);
        assert!(ended.is_ok(), "{name}: {ended:?}");
        assert_eq!(calls, start_list(name, 1, &walk), "{name}");
    }
    let fixture = Fixture::new("parent-taken");
    let request = fixture.request("x/y/result.json");
    fs::create_dir_all(request.beside()).unwrap();
    let hold = "x/y/holds/result.json by handle";
    let staged = "x/y/holds/<staging> by handle";
    for (linked, line) in [(true, staged), (false, hold)] {
        recorder::start(None, None);
        assert_eq!(hold::take(&request).ok(), Some(linked));
        let calls = fixture.paths(&recorder::take());
        let list = [&whole(&walk)[..], &whole(&[line, "x/y/holds"])].concat();
        assert_eq!(calls, list, "a take that links: {linked}");
    }
    recorder::start(None, None);
    assign(&request).unwrap();
    let calls = fixture.paths(&recorder::take());
    assert_eq!(calls, whole(&ASSIGN_CREATED_AGAIN), "a laying");
}

/// Sets `dir` to `mode` until it is dropped, so that the fixture around it can be removed.
struct Mode(PathBuf);

impl Mode {
    fn new(dir: PathBuf, mode: u32) -> Mode {
        fs::set_permissions(&dir, fs::Permissions::from_mode(mode)).unwrap();
        Mode(dir)
    }
}

impl Drop for Mode {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o700));
    }
}

/// The walk ends at the first directory above the result's that takes no name from the worker, here
/// `closed` at mode 500: it syncs `closed/open/x` and `closed/open`, neither `closed` nor the
/// fixture above it, which takes one, and the attempt's log says so in its second line, which a
/// failed run's output does not hold. Rejects a walk that ends at the result's directory, one that
/// passes `closed` over and goes on, and a log with no word of the end. Passed over where this
/// process makes a name there all the same, as root does.
#[test]
fn the_walk_ends_at_a_directory_that_takes_no_name_and_the_log_says_where() {
    for name in [INSTALL, APPLY] {
        let fixture = Fixture::new("closed");
        let request = fixture.request("closed/open/x/result.json");
        fs::create_dir_all(request.beside()).unwrap();
        let closed = Mode::new(fixture.0.join("closed"), 0o500);
        if takes(&closed.0) {
            eprintln!("a directory at mode 500 takes a name from this user: case passed over");
            return;
        }
        let of = (&fixture, &request);
        let (ended, calls) = syncs_ahead(of, name, 1, None, None);
        let list = start_list(name, 1, &["closed/open/x", "closed/open"]);
        assert_eq!(calls, list, "{name}");
        let evidence = ended.unwrap_or_else(|error| panic!("{name}: {error:?}"));
        let log = fs::read_to_string(evidence.with_file_name("output.log")).unwrap();
        let line = format!(
            "the runner: synced the instruction and each directory up to {0}/open; {0} takes no \
             name from the worker",
            closed.0.display()
        );
        assert_eq!(log.lines().skip(1).collect::<Vec<_>>(), [line], "{name}");
        let stage = request.runs().join(name);
        let modes = request.modes_in(&stage);
        let command = ["sh", "-c", "echo said; exit 1"];
        let failed = run_numbered(
            &command,
            "",
            &stage,
            ACTIVITY_TIMEOUT,
            modes,
            true,
            &mut None,
        );
        let Err(RunError::Failed(failure)) = failed else {
            panic!("{name}: {failed:?}")
        };
        assert_eq!(failure.output, "said", "{name}");
    }
}

/// The walk goes up by the directories themselves and not by the words of the path: where the
/// request names its result through `closed/..` or through a link in `closed`, a directory that
/// takes no name and does not lie above the result's, a take syncs `x`, the fixture that holds it
/// and what is above. Rejects a walk over the path as it is spelled, which meets `closed` there and
/// ends with the parent of what the runtime made unsynced. Passed over as the case above is.
#[test]
fn the_walk_goes_up_by_the_directories_and_not_by_the_words_of_the_path() {
    for result in ["closed/../x/result.json", "closed/link/result.json"] {
        let fixture = Fixture::new("words");
        let request = fixture.request(result);
        for dir in ["closed", "x"] {
            fs::create_dir(fixture.0.join(dir)).unwrap();
        }
        std::os::unix::fs::symlink("../x", fixture.0.join("closed/link")).unwrap();
        let closed = Mode::new(fixture.0.join("closed"), 0o500);
        if takes(&closed.0) {
            eprintln!("a directory at mode 500 takes a name from this user: case passed over");
            return;
        }
        recorder::start(None, None);
        hold::take(&request).unwrap();
        let calls = fixture.paths(&recorder::take());
        let walk = whole(&["x", ".", ABOVE]);
        assert_eq!(calls[..walk.len()], walk, "{result}");
    }
}

/// A directory above the result's that takes a name from the worker and cannot be opened, here
/// `blind` at mode 300, refuses the start: the stage ends with that directory and the failed open
/// named, no command started, and nothing of the attempt is left. A take of the hold and a laying
/// below it are refused by the same words, with no hold and no instruction there, whole or staged.
/// Rejects a walk that ends below such a directory, or passes it over, and starts the command,
/// links the hold or lays the instruction, though a name that the runtime made can lie in it with
/// no sync. Passed over where this process opens it all the same, as root does.
#[test]
fn a_directory_that_takes_a_name_and_cannot_be_opened_refuses_the_start() {
    for name in [INSTALL, APPLY] {
        let fixture = Fixture::new("blind");
        let request = fixture.request("blind/x/result.json");
        fs::create_dir_all(request.beside()).unwrap();
        let blind = Mode::new(fixture.0.join("blind"), 0o300);
        if fs::File::open(&blind.0).is_ok() {
            eprintln!("a directory at mode 300 opens for this user: case passed over");
            return;
        }
        let (ended, calls) = syncs_ahead((&fixture, &request), name, 1, None, None);
        assert_eq!(calls, start_list(name, 1, &["blind/x"]), "{name}");
        let ended = format!("{:?}", ended.expect_err("a directory with no sync"));
        let refused = format!("{}: the open for the sync failed", blind.0.display());
        assert!(ended.contains(&refused), "{name}: {ended}");
        let left = fs::read_dir(request.runs().join(name)).unwrap().count();
        assert_eq!(left, 0, "{name}: the attempts left");
    }
    let take: fn(&Request) -> Result<(), FormatError> = |request| hold::take(request).map(drop);
    let laid = ["blind/x/assignments", "blind/x"];
    for (name, call, list, made) in [
        ("a take", take, &laid[1..], "blind/x/holds"),
        ("a laying", assign, &laid[..], "blind/x/assignments/ada"),
    ] {
        let fixture = Fixture::new("blind");
        let request = fixture.request("blind/x/result.json");
        fs::create_dir_all(request.beside()).unwrap();
        let blind = Mode::new(fixture.0.join("blind"), 0o300);
        recorder::start(None, None);
        let ended = call(&request);
        assert_eq!(fixture.paths(&recorder::take()), list, "{name}");
        let ended = ended.expect_err("a directory with no sync").to_string();
        let refused = format!("{}: the open for the sync failed", blind.0.display());
        assert!(ended.starts_with(&refused), "{name}: {ended}");
        let left = fs::read_dir(fixture.0.join(made)).unwrap().count();
        assert_eq!(left, 0, "{name}: the entries published");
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
        let ahead = STAGE_LISTS[0].ahead(name);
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

const ASSIGN_FRESH: [&str; 5] = [
    "assignments",
    ".",
    ABOVE,
    "assignments/ada/<staging> by handle",
    "assignments/ada",
];
const ASSIGN_EQUAL: [&str; 5] = [
    "assignments",
    ".",
    ABOVE,
    "assignments/ada/update-7.md by handle",
    "assignments/ada",
];
const ASSIGN_CREATED_AGAIN: [&str; 7] = [
    "x/y/assignments",
    "x/y",
    "x",
    ".",
    ABOVE,
    "x/y/assignments/ada/<staging> by handle",
    "x/y/assignments/ada",
];
const ASSIGN_CREATED_AGAIN_EQUAL: [&str; 7] = [
    "x/y/assignments",
    "x/y",
    "x",
    ".",
    ABOVE,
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
            (ABOVE, false),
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
            (ABOVE, true),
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
            (ABOVE, false),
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
            (ABOVE, false),
            ("x/assignments/ada/<staging> by handle", false),
            ("x/assignments/ada", true),
        ],
        again_unlinked: &[
            "x/assignments",
            "x",
            ".",
            ABOVE,
            "x/assignments/ada/<staging> by handle",
            "x/assignments/ada",
        ],
        again_linked: &[
            "x/assignments",
            "x",
            ".",
            ABOVE,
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
    // `sub` stands, so `sub/..` is a directory that stands. The laying's walk goes by the
    // directories that the path leads to, and every other sync by the path as the request spells
    // it.
    Sequence {
        name: "assign, through a `..`",
        result: "sub/../result.json",
        equal_standing: false,
        call: assign,
        published: instruction_path,
        calls: &[
            ("assignments", false),
            (".", false),
            (ABOVE, false),
            ("sub/../assignments/ada/<staging> by handle", false),
            ("sub/../assignments/ada", true),
        ],
        again_unlinked: &[
            "assignments",
            ".",
            ABOVE,
            "sub/../assignments/ada/<staging> by handle",
            "sub/../assignments/ada",
        ],
        again_linked: &[
            "assignments",
            ".",
            ABOVE,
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
/// and a laying's walk by the words of a path that holds a `..` in place of the directories.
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
/// standing: `assign` syncs each level above it all the same, and `reply`, ahead of whose writing
/// the activity's take of the hold syncs them, none.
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
            assert_eq!(end.fixture.paths(&calls), whole(second), "{case}, again");
        }
    }
}
