//! How the end of an action on the target reaches the record (the parent specification's D5):
//! `completed` and `refused` come from the runner's report alone, and an attempt that passed
//! its bound, was stopped at its command's limit or at its output's bound, was lost by the runner,
//! missed a heartbeat or never started ends `unknown`. Each case
//! takes the failure of an attempt through the SDK's own failure conversion, as the engine hands
//! it to the workflow, and reads it by the workflow's two readings, `acted` for an install or an
//! application and `read` for a read of the verifier. The expected ends are D5's, written here by
//! hand. The stack case of a delayed reply holds the same reading of a missed heartbeat on the
//! server's own failure.
//!
//! The cases of a refusing host (issue #126) run the runner, an applier or a verifier in a thread
//! under a filter of the kernel's that fails one system call of the runner: the look at the
//! leader (`waitid`), the wait that reads its status (`wait4`), the signal to its group (`kill`)
//! or the start of the limit's timer, a thread's start (`clone`). Each reads what the run returns
//! or what the workflow reads of its end; the expected values are the issue's decisions.

use super::*;
use crate::update::record::{self, Event, Open, Read, Record};
use crate::update::run;
use crate::workflow::{acted, read, why};
use rustix::process::{kill_process_group, waitid, Pid, Signal, WaitId, WaitIdOptions};
use std::time::{Instant, SystemTime};
use temporalio_common::data_converters::{
    ActivityExecutionDecodeHint, DataConverter, SerializationContextData,
};
use temporalio_common::error::{OutgoingActivityError, OutgoingError};
use temporalio_common::protos::temporal::api::enums::v1::TimeoutType;
use temporalio_common::protos::temporal::api::failure::v1::failure::FailureInfo;
use temporalio_common::protos::temporal::api::failure::v1::{
    ActivityFailureInfo, ApplicationFailureInfo, CanceledFailureInfo, Failure, TimeoutFailureInfo,
};
use temporalio_sdk::ActivityExecutionError;

/// The failure of an activity's one attempt as the workflow receives it: the engine's activity
/// failure over `cause`, which the engine cancelled where `cancelled` holds.
fn attempt(cause: Failure, cancelled: bool) -> ActivityExecutionError {
    let failure = Failure {
        message: "activity error".to_owned(),
        cause: Some(Box::new(cause)),
        failure_info: Some(FailureInfo::ActivityFailureInfo(
            ActivityFailureInfo::default(),
        )),
        ..Default::default()
    };
    let hint = ActivityExecutionDecodeHint::new(cancelled);
    DataConverter::default()
        .to_error(&SerializationContextData::None, failure, hint)
        .expect("the failure decodes")
}

/// The attempt's failure where the engine ended it with the failure `info`, with no report of
/// the activity's.
fn ended_by(info: FailureInfo) -> ActivityExecutionError {
    let cancelled = matches!(info, FailureInfo::CanceledFailureInfo(_));
    let cause = Failure {
        message: "the engine ended the attempt".to_owned(),
        failure_info: Some(info),
        ..Default::default()
    };
    attempt(cause, cancelled)
}

/// The attempt's failure where the engine ended it at its timeout of `kind`.
fn timed_out(kind: TimeoutType) -> ActivityExecutionError {
    ended_by(FailureInfo::TimeoutFailureInfo(TimeoutFailureInfo {
        timeout_type: kind as i32,
        last_heartbeat_details: None,
    }))
}

/// The attempt's failure where the activity itself ended with `error`.
pub(super) fn reported_by(error: ActivityError) -> ActivityExecutionError {
    let ActivityError::Application(failure) = error else {
        panic!("the activity ended with no application failure: {error:?}");
    };
    let outgoing = OutgoingError::Activity(OutgoingActivityError::Application(failure));
    let cause = DataConverter::default().to_failure(&SerializationContextData::None, outgoing);
    attempt(cause, false)
}

/// A directory of its own under the system's temporary directory, with a request of id
/// `update-7` read from a file in it.
fn request_in_a_directory(name: &str) -> (PathBuf, Request) {
    let base = std::path::absolute(std::env::temp_dir()).unwrap();
    let dir = base.join(format!(
        "factory-runtime-ends-{}-{name}",
        std::process::id()
    ));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("request.json");
    let text = r#"{"version": 0, "id": "update-7", "scope": "reports", "responsibility": "board",
        "target": "board", "change": "Add a row",
        "owner": "ada", "successor": "lin", "duty_deadline_seconds": 5,
        "deadline_seconds": 30, "result": "result.json"}"#;
    fs::write(&path, text).unwrap();
    (dir, Request::read(&path).unwrap())
}

/// An attempt that the engine ended with no report ends `unknown`, an install's, an
/// application's and a read's alike, for the reason its end gives: a missed heartbeat, a
/// passed bound from its start or from its schedule, no start, or, for an attempt the engine
/// cancelled, that the engine ended it. Rejects an end with no report that ends an entry
/// `failed`: behind such an application a read of absent would let a further one start while the
/// first can still write, and a duty that ends over such a read would not close.
#[test]
fn an_attempt_the_engine_ended_with_no_report_ends_unknown() {
    let cancelled = FailureInfo::CanceledFailureInfo(CanceledFailureInfo::default());
    let ends = [
        (TimeoutType::Heartbeat, "it missed its heartbeat"),
        (TimeoutType::StartToClose, "it passed its bound"),
        (TimeoutType::ScheduleToClose, "it passed its bound"),
        (TimeoutType::ScheduleToStart, "it never started"),
    ]
    .map(|(kind, reason)| {
        (
            format!("{kind:?}"),
            timed_out(kind),
            timed_out(kind),
            reason,
        )
    });
    let cancelled = (
        "cancelled".to_owned(),
        ended_by(cancelled.clone()),
        ended_by(cancelled),
        "the engine ended it with no report",
    );
    for (end, of_act, of_read, reason) in ends.into_iter().chain([cancelled]) {
        assert_eq!(
            acted(Err(of_act)),
            Acted::Unknown(reason.to_owned()),
            "{end}"
        );
        assert_eq!(
            read(Err(of_read)),
            Read::Unknown(reason.to_owned()),
            "{end}"
        );
    }
}

/// A run that the runner stops at its bound ends `unknown`, an applier's and a verifier's
/// alike: each command here sleeps 5 seconds under a bound of 1 second, and writes nothing.
/// Rejects a stopped run that ends `failed`, or that fails with nothing for the workflow to
/// read: a stopped applier can have changed the target in part.
#[test]
fn a_run_the_runner_stops_at_its_bound_ends_unknown() {
    let (dir, request) = request_in_a_directory("stopped");
    let command = ["sh", "-c", "sleep 5"].map(str::to_owned);
    let bound = Duration::from_secs(1);
    let (apply, verify) = ("# Apply\n", "# Verify\n");
    let applied = run_applier(&command, &request, APPLY, None, apply, bound);
    let verified = run_stage(&command, &request, VERIFY, None, verify, bound, reading);
    fs::remove_dir_all(&dir).unwrap();
    let stopped = "it was stopped at its bound";
    let applied = applied.expect_err("the applier ran past its bound");
    assert_eq!(
        acted(Err(reported_by(applied))),
        Acted::Unknown(stopped.to_owned())
    );
    let verified = verified.expect_err("the verifier ran past its bound");
    assert_eq!(
        read(Err(reported_by(verified))),
        Read::Unknown(stopped.to_owned())
    );
}

/// A run that the runner stops at its output's bound ends `unknown`, an applier's and a
/// verifier's alike, as one stopped at its limit does and for a reason of its own: each command
/// prints one byte more than the bound of 16,777,216 and then sleeps. Rejects such a stop that
/// ends `failed`, behind which a read of absent would start a further application.
#[test]
fn a_run_stopped_at_its_outputs_bound_ends_unknown() {
    let (dir, request) = request_in_a_directory("overran");
    let script = "head -c 16777217 /dev/zero; sleep 20";
    let command = ["sh", "-c", script].map(str::to_owned);
    let (apply, verify) = ("# Apply\n", "# Verify\n");
    let limit = Duration::from_secs(10);
    let applied = run_applier(&command, &request, APPLY, None, apply, limit);
    let verified = run_stage(&command, &request, VERIFY, None, verify, limit, reading);
    fs::remove_dir_all(&dir).unwrap();
    let stopped = "it was stopped at its output's bound";
    let applied = applied.expect_err("the applier's output passed its bound");
    assert_eq!(
        acted(Err(reported_by(applied))),
        Acted::Unknown(stopped.to_owned())
    );
    let verified = verified.expect_err("the verifier's output passed its bound");
    assert_eq!(
        read(Err(reported_by(verified))),
        Read::Unknown(stopped.to_owned())
    );
}

/// A run that the runner lost behind its start, where its look at the command's end failed, the
/// limit's timer did not start, its signal at the limit was refused and the command then ended, or
/// the wait for its process failed, ends `unknown`, an install's and an application's by the
/// applier's end and a read's by the stage's end alike, for the reason that names the loss, and so
/// where the loss comes through the stage's own function, `staged`, from a run whose look at its
/// command's end is refused (`waitid`, here with EPERM; issue 144, pull request 140's C34): what
/// its command's group did and can still do to the target is not known, so behind such an
/// application no further one may start. Rejects a
/// lost run handed on with no details, which the record reads `failed`, behind which a read
/// that finds the change absent starts a further application while the lost group writes (the
/// window's ruling H), and a stage that hands a loss on ahead of the two ends.
#[test]
fn a_run_the_runner_lost_ends_unknown() {
    let lost = || RunError::Lost(std::io::Error::from_raw_os_error(10));
    let reason = "the runner lost its command behind the start";
    for stage in [INSTALL, APPLY] {
        let applied =
            applier_end(stage, Err(lost()), &mut Head::Failed).expect_err("a lost application");
        assert_eq!(
            acted(Err(reported_by(applied))),
            Acted::Unknown(reason.to_owned())
        );
    }
    let read_by = stage_end(Err(lost()), reading, &mut Head::Failed).expect_err("a lost read");
    assert_eq!(
        read(Err(reported_by(read_by))),
        Read::Unknown(reason.to_owned())
    );
    let (dir, request) = request_in_a_directory("lost");
    let (command, limit) = (["true".to_owned()], ACTIVITY_TIMEOUT);
    let (applied, verified) = refusing(&[(calls::WAITID, EPERM)], false, || {
        let applied = run_applier(&command, &request, APPLY, None, "", limit);
        let verified = run_stage(&command, &request, VERIFY, None, "", limit, reading);
        (applied, verified)
    });
    fs::remove_dir_all(&dir).unwrap();
    let applied = acted(applied.map_err(reported_by));
    assert_eq!(applied, Acted::Unknown(reason.to_owned()));
    let verified = read(verified.map_err(reported_by));
    assert_eq!(verified, Read::Unknown(reason.to_owned()));
}

/// An attempt whose failure carries a report that does not decode ends not known, an install's
/// or an application's and a read's alike, with the reason that the report could not be read:
/// here a number, and for a read also a report of another kind, an application's failure. A
/// failure with no details stays a failed end, and a verifier's reading that states `absent`
/// stays that reading. Rejects a report that was not read taken for none, behind which the
/// record counts the attempt `failed` and lets a further application start beside the first
/// (issue 144, pull request 140's C35).
#[test]
fn a_report_that_does_not_decode_ends_unknown_and_no_report_stays_a_failure() {
    let details = |details: Option<Acted>, number: Option<u32>| {
        let failure = ApplicationFailure::builder("the attempt failed");
        let failure = match number {
            Some(number) => failure.details(number).build(),
            None => failure.maybe_details(details).build(),
        };
        reported_by(ActivityError::application(failure))
    };
    let unread = "its report could not be read".to_owned();
    let number = || details(None, Some(7));
    assert_eq!(acted(Err(number())), Acted::Unknown(unread.clone()));
    let other = details(Some(Acted::Failed(None)), None);
    for ended in [number(), other] {
        assert_eq!(read(Err(ended)), Read::Unknown(unread.clone()));
    }
    assert_eq!(acted(Err(details(None, None))), Acted::Failed(None));
    assert_eq!(read(Err(details(None, None))), Read::Failed(None));
    let absent = Reading {
        revision: None,
        found: Some("absent".to_owned()),
        evidence: PathBuf::from("/evidence.md"),
    };
    let failure = ApplicationFailure::builder("the read failed").details(absent.clone());
    let stated = reported_by(ActivityError::application(failure.build()));
    assert_eq!(read(Err(stated)), Read::Failed(Some(absent)));
}

/// A read whose evidence cannot be read ends as a failed attempt that states nothing, behind the
/// verifier's pass (status 0) and behind its failure (status 1) alike: the evidence passed the
/// runner's check and its syncs, and is gone once the stage reads it. The message names its path.
/// Where it stands, the failure's details decode as the reading. A failed run's message ends with
/// its own failure, the status and the log, and behind them the evidence where that reads.
/// Rejects a pass over evidence
/// that the worker did not read, which completes the update behind a completed application,
/// details of another form, over which an `absent` allows no further application, and a failed
/// run that ends by the read's error alone, which names neither its status nor its log.
#[test]
fn a_read_whose_evidence_cannot_be_read_ends_failed_with_no_items() {
    let gone = |evidence: PathBuf| {
        fs::remove_file(&evidence).unwrap();
        reading(evidence)
    };
    let script = "printf -- '- revision: r1\\n- found: absent\\n' >\"$2\"; exit ";
    for (status, stands) in [(0, false), (1, false), (1, true)] {
        let fixture = order::Fixture::new("unread");
        let request = fixture.request("result.json");
        let command = ["sh", "-c", &format!("{script}{status}"), "verify"].map(str::to_owned);
        let read_by = if stands { reading } else { gone };
        let (text, limit) = ("# Verify\n", ACTIVITY_TIMEOUT);
        let ended = run_stage(&command, &request, VERIFY, None, text, limit, read_by);
        let failed = reported_by(ended.expect_err("the read failed"));
        let evidence = request.runs().join(VERIFY).join("attempt-1/evidence.md");
        let names = why(&failed).starts_with(evidence.to_str().unwrap());
        assert_eq!(names, !stands, "{status}: {}", why(&failed));
        let log = evidence.with_file_name("output.log");
        let own = "the process ended with exit status: 1; its output stands in";
        let mut own = format!("{own} {}", log.display());
        if stands {
            own += &format!(" and its evidence in {}", evidence.display());
        }
        let keeps = why(&failed).ends_with(&own);
        assert_eq!(keeps, status == 1, "{status}: {}", why(&failed));
        let stated = stands.then(|| Reading {
            revision: Some("r1".to_owned()),
            found: Some("absent".to_owned()),
            evidence,
        });
        assert_eq!(read(Err(failed)), Read::Failed(stated), "{status}");
    }
}

/// At the bound, a laying's reason is the application failure's message under the timeout, or the
/// timeout's message when the application failure's message is empty.
#[test]
fn a_laying_ended_at_its_bound_gives_the_reason_of_its_last_try() {
    let refused = "/updates/assignments/ada: Permission denied (os error 13)";
    for (own, expected) in [(refused, refused), ("", "activity ScheduleToClose timeout")] {
        let application = Failure {
            message: own.to_owned(),
            failure_info: Some(FailureInfo::ApplicationFailureInfo(
                ApplicationFailureInfo::default(),
            )),
            ..Default::default()
        };
        let timeout = Failure {
            message: "activity ScheduleToClose timeout".to_owned(),
            cause: Some(Box::new(application)),
            failure_info: Some(FailureInfo::TimeoutFailureInfo(TimeoutFailureInfo {
                timeout_type: TimeoutType::ScheduleToClose as i32,
                last_heartbeat_details: None,
            })),
            ..Default::default()
        };
        assert_eq!(why(&attempt(timeout, false)), expected, "{own:?}");
    }
}

/// The numbers of the system calls that the cases of a refusing host refuse or make, and the
/// architecture the kernel's filter checks them under.
#[cfg(target_arch = "aarch64")]
mod calls {
    pub const ARCH: u32 = 0xC000_00B7;
    pub const WAITID: u32 = 95;
    pub const WAIT4: u32 = 260;
    pub const KILL: u32 = 129;
    pub const CLONE: u32 = 220;
    pub const UNLINK: u32 = 35;
    pub const MKDIR: u32 = 34;
    pub const GETDENTS64: u32 = 61;
    pub const WRITE: u32 = 64;
    pub const CLONE3: u32 = 435;
    pub const SECCOMP: i64 = 277;
}
#[cfg(target_arch = "x86_64")]
mod calls {
    pub const ARCH: u32 = 0xC000_003E;
    pub const WAITID: u32 = 247;
    pub const WAIT4: u32 = 61;
    pub const KILL: u32 = 62;
    pub const CLONE: u32 = 56;
    pub const UNLINK: u32 = 87;
    pub const MKDIR: u32 = 83;
    pub const GETDENTS64: u32 = 217;
    pub const WRITE: u32 = 1;
    pub const CLONE3: u32 = 435;
    pub const SECCOMP: i64 = 317;
}

/// The errors the filter returns: a refusal, no child, no resource, no access, a bad argument, no
/// call.
const EPERM: u32 = 1;
const ECHILD: u32 = 10;
const EAGAIN: u32 = 11;
const EACCES: u32 = 13;
const EINVAL: u32 = 22;
const ENOSYS: u32 = 38;

/// One instruction of a program of the kernel's packet filter, as seccomp reads it.
#[repr(C)]
struct Instruction {
    code: u16,
    jt: u8,
    jf: u8,
    k: u32,
}

#[repr(C)]
struct Program {
    len: u16,
    filter: *const Instruction,
}

extern "C" {
    fn prctl(option: i32, ...) -> i32;
}

/// Runs `work` in a thread of its own under a filter of the kernel's (seccomp) that fails each
/// call of `refused` with its error and, with `threads`, each start of a thread with EAGAIN: a
/// host that refuses a system call of the runner, as a sandbox or a service's policy does. The
/// filter holds for that thread and for each thread and process it starts, and for no other.
fn refusing<T: Send>(refused: &[(u32, u32)], threads: bool, work: impl FnOnce() -> T + Send) -> T {
    let op = |code, jt, jf, k| Instruction { code, jt, jf, k };
    let (load, equal, set, ret) = (0x20, 0x15, 0x45, 0x06);
    let (allow, errno) = (0x7fff_0000, 0x0005_0000);
    let mut filter = vec![
        op(load, 0, 0, 4),
        op(equal, 1, 0, calls::ARCH),
        op(ret, 0, 0, allow),
        op(load, 0, 0, 0),
    ];
    for &(call, error) in refused {
        filter.extend([op(equal, 0, 1, call), op(ret, 0, 0, errno | error)]);
    }
    if threads {
        // clone3 hands its flags behind a pointer that the filter cannot read: refused as
        // missing, it gives way to clone, whose flags name a thread's start.
        filter.extend([
            op(equal, 0, 1, calls::CLONE3),
            op(ret, 0, 0, errno | ENOSYS),
            op(equal, 0, 3, calls::CLONE),
            op(load, 0, 0, 16),
            op(set, 0, 1, 0x0001_0000),
            op(ret, 0, 0, errno | EAGAIN),
        ]);
    }
    filter.push(op(ret, 0, 0, allow));
    std::thread::scope(|scope| {
        let refusing = scope.spawn(move || {
            let program = Program {
                len: u16::try_from(filter.len()).expect("a short program"),
                filter: filter.as_ptr(),
            };
            // SAFETY: the first call takes plain words; the second reads `program` and the
            // instructions it points at, which stand until the thread's end.
            let taken = unsafe {
                prctl(38, 1u64, 0u64, 0u64, 0u64) == 0
                    && prctl(22, 2u64, &program as *const Program as u64) == 0
            };
            assert!(taken, "no filter: {}", std::io::Error::last_os_error());
            work()
        });
        refusing.join().expect("the refusing thread ends")
    })
}

/// Runs `work` on a host that refuses the runner's signal to a command's group (`kill` with
/// EPERM), as [`refusing`] does, for a case of another file.
pub(super) fn unsignalled<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    refusing(&[(calls::KILL, EPERM)], false, work)
}

/// The kernel's answer to a call that the filter hands to a supervisor (`SECCOMP_RET_USER_NOTIF`),
/// the call that sets that filter and returns the supervisor's descriptor, and the two requests
/// of that descriptor: the next call held, and the answer to it.
const NOTIFY: u32 = 0x7fc0_0000;
const NEW_LISTENER: u64 = 1 << 3;
const RECEIVE: u64 = 0xC050_2100;
const ANSWER: u64 = 0xC018_2101;
/// The answer that lets the held call go on to the kernel.
const GO_ON: u32 = 1;

/// A held call as the kernel hands it to the supervisor, and the supervisor's answer to it.
#[repr(C)]
#[derive(Default)]
struct Held {
    id: u64,
    pid: u32,
    flags: u32,
    data: [u64; 8],
}
#[repr(C)]
struct Answer {
    id: u64,
    value: i64,
    error: i32,
    flags: u32,
}
#[repr(C)]
struct Polled {
    fd: i32,
    events: i16,
    returned: i16,
}

extern "C" {
    fn syscall(number: i64, ...) -> i64;
    fn ioctl(fd: i32, request: u64, ...) -> i32;
    fn poll(fds: *mut Polled, count: u64, timeout: i32) -> i32;
    fn close(fd: i32) -> i32;
}

/// `work` runs in a dedicated thread under a seccomp filter that hands each `call` to a
/// supervisor thread outside the filter. The supervisor waits `delay`, then lets the call go on
/// for the first `taken` calls and refuses each later one with EPERM. The filter also holds for
/// each thread and process that `work` starts.
///
/// A signal, that of another test's child among them, can interrupt a held call. The kernel then
/// refuses the reply to it with ENOENT and, where the caller lives on, makes the call again: the
/// supervisor answers the next held call with no second wait.
///
/// The case ends inside `bound`, and no wait of it is longer. Any other reply that the kernel does
/// not take ends the supervisor, whose close of its descriptor lets every held call go on, and
/// fails the case with the reply's error; a panic of `work` ends the supervisor ahead of its
/// hand-on; a `work` that has not returned by `bound` fails the case and is left to its thread.
fn refusing_after<T: Send + 'static>(
    call: u32,
    delay: Duration,
    taken: usize,
    bound: Duration,
    work: impl FnOnce() -> T + Send + 'static,
) -> T {
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    use std::sync::{mpsc, Arc};
    enum End<T> {
        Worked(std::thread::Result<T>),
        Unanswered(std::io::Error),
    }
    let op = |code, jt, jf, k| Instruction { code, jt, jf, k };
    let (load, equal, ret, allow) = (0x20, 0x15, 0x06, 0x7fff_0000);
    let filter = [
        op(load, 0, 0, 4),
        op(equal, 1, 0, calls::ARCH),
        op(ret, 0, 0, allow),
        op(load, 0, 0, 0),
        op(equal, 0, 1, call),
        op(ret, 0, 0, NOTIFY),
        op(ret, 0, 0, allow),
    ];
    let deadline = Instant::now() + bound;
    let done = Arc::new(AtomicBool::new(false));
    let (send, listener) = mpsc::channel::<i32>();
    let (ended, ends) = mpsc::channel();
    let (unanswered, closed) = (ended.clone(), mpsc::channel::<()>());
    let (supervised, watched) = (Arc::clone(&done), closed.0);
    std::thread::spawn(move || {
        let _closed = watched;
        let Ok(fd) = listener.recv() else { return };
        let mut answered = 0;
        let mut wait = delay;
        while !supervised.load(SeqCst) {
            let mut polled = Polled {
                fd,
                events: 1,
                returned: 0,
            };
            // SAFETY: `poll` reads and writes the one entry at the pointer.
            if unsafe { poll(&mut polled, 1, 100) } < 1 || polled.returned & 1 == 0 {
                continue;
            }
            let mut held = Held::default();
            // SAFETY: the kernel writes a held call into `held`, of the size the request names.
            if unsafe { ioctl(fd, RECEIVE, &mut held as *mut Held) } != 0 {
                continue;
            }
            std::thread::sleep(std::mem::replace(&mut wait, delay));
            let refused = answered >= taken;
            let answer = Answer {
                id: held.id,
                value: 0,
                error: if refused { -(EPERM as i32) } else { 0 },
                flags: if refused { 0 } else { GO_ON },
            };
            // SAFETY: the kernel reads `answer`, of the size the request names.
            if unsafe { ioctl(fd, ANSWER, &answer as *const Answer) } != 0 {
                let error = std::io::Error::last_os_error();
                // ENOENT: a signal interrupted the call, which can come again as a new held one.
                if error.kind() == std::io::ErrorKind::NotFound {
                    wait = Duration::ZERO;
                    continue;
                }
                let _ = unanswered.send(End::Unanswered(error));
                break;
            }
            answered += 1;
        }
        // SAFETY: the descriptor is this thread's alone, and nothing reads it behind this. Its
        // close lets each call that the filter still holds go on, refused with ENOSYS.
        unsafe { close(fd) };
    });
    std::thread::spawn(move || {
        let worked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let program = Program {
                len: u16::try_from(filter.len()).expect("a short program"),
                filter: filter.as_ptr(),
            };
            // SAFETY: the first call takes plain words; the second reads `program` and the
            // instructions it points at, which stand until the thread's end.
            let fd = unsafe {
                assert_eq!(prctl(38, 1u64, 0u64, 0u64, 0u64), 0, "no new privileges");
                syscall(
                    calls::SECCOMP,
                    1u64,
                    NEW_LISTENER,
                    &program as *const Program,
                )
            };
            let fd = i32::try_from(fd).expect("a descriptor");
            assert!(fd >= 0, "no filter: {}", std::io::Error::last_os_error());
            send.send(fd).expect("the supervisor waits");
            work()
        }));
        let _ = ended.send(End::Worked(worked));
    });
    // The supervisor ends inside one poll of 100 ms behind `done`, so the wait for the work
    // leaves 250 ms of the bound to the wait for the supervisor.
    let end = ends.recv_timeout(bound.saturating_sub(Duration::from_millis(250)));
    done.store(true, SeqCst);
    let left = deadline.saturating_duration_since(Instant::now());
    let supervisor = closed.1.recv_timeout(left);
    assert!(
        supervisor == Err(mpsc::RecvTimeoutError::Disconnected),
        "the supervisor did not end inside the case's bound of {bound:?}"
    );
    match end {
        Ok(End::Worked(Ok(worked))) => worked,
        Ok(End::Worked(Err(panic))) => std::panic::resume_unwind(panic),
        Ok(End::Unanswered(error)) => panic!("the kernel took no reply to a held call: {error}"),
        Err(_) => panic!("the work did not end inside the case's bound of {bound:?}"),
    }
}

/// Runs the shell's `script` by the runner in `dir` under `limit`, through a link to the shell
/// named `name` in `dir`, from a thread that takes the same name: the kernel keeps that name as
/// the leader's from its start, ahead of its exec and behind it. The instruction's path is the
/// script's `$1` and the evidence's its `$2`.
fn run_in(dir: &Path, name: &str, script: &str, limit: Duration) -> Result<PathBuf, RunError> {
    let shell = dir.join(name);
    std::os::unix::fs::symlink("/bin/sh", &shell).expect("link the shell");
    let named = std::ffi::CString::new(name).expect("a name with no zero byte");
    // SAFETY: PR_SET_NAME reads the string at the pointer, which stands until the call returns.
    assert_eq!(unsafe { prctl(15, named.as_ptr()) }, 0, "name the thread");
    let command = [
        shell.as_os_str(),
        "-c".as_ref(),
        script.as_ref(),
        "run".as_ref(),
    ];
    run(&command, "# Run\n", dir, limit, (0o600, 0o700))
}

/// The id of the child of the case's process whose name is `name`, the leader of the case's
/// run, which the run left unread or running.
fn leader(name: &str) -> Pid {
    let own = rustix::process::getpid().as_raw_nonzero().to_string();
    let named = |entry: fs::DirEntry| {
        let stat = fs::read_to_string(entry.path().join("stat")).ok()?;
        let (id, rest) = stat.split_once(" (")?;
        let (comm, fields) = rest.rsplit_once(") ")?;
        let parent = fields.split(' ').nth(1)?;
        (comm == name && parent == own)
            .then(|| id.parse().ok())
            .flatten()
    };
    let found = fs::read_dir("/proc").expect("list the processes");
    let id = found.filter_map(|entry| named(entry.ok()?)).next();
    Pid::from_raw(id.expect("the leader stands")).expect("an id above 0")
}

/// Whether `leader` has ended inside 5 seconds: it ran to its end, or a signal ended it, and its
/// status waits to be read or was read. Its state is the field behind the command's name.
fn ended(leader: Pid) -> bool {
    let stat = format!("/proc/{}/stat", leader.as_raw_nonzero());
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        let state = fs::read_to_string(&stat).ok();
        let state = state
            .as_deref()
            .and_then(|s| s.rsplit_once(") "))
            .map(|(_, s)| &s[..1]);
        if matches!(state, None | Some("Z")) {
            return true;
        }
        if Instant::now() > until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Ends the group of `leader` where it runs and reads the leader's status, out of the refusing
/// thread.
fn reap(leader: Pid) {
    let _ = kill_process_group(leader, Signal::KILL);
    let _ = waitid(WaitId::Pid(leader), WaitIdOptions::EXITED);
}

/// The I/O error that a run returned behind its command's start, or the case's failure with what
/// it returned.
fn unstopped(ran: Result<PathBuf, RunError>) -> std::io::Error {
    match ran {
        Err(RunError::Lost(error)) => error,
        other => panic!("the run returned {other:?}, not an I/O error behind its start"),
    }
}

/// Decision 1 of issue #126: where the runner's look at the leader fails by another error than
/// no child (`waitid` refused here with EPERM) while the leader lives, the runner kills the
/// group ahead of its wait for the leader and returns the look's error, also where that wait
/// fails as well (`wait4` refused here with EINVAL). The leader sleeps 30 seconds under a limit
/// of 60: it ends in time by the runner's signal alone. Rejects a runner that skips the signal on
/// a failed look, whose wait then has no bound, and one whose wait's error replaces the look's.
#[test]
fn a_failed_look_kills_the_group_ahead_of_the_wait_and_returns_the_looks_error() {
    let (dir, _) = request_in_a_directory("look");
    let script = "sleep 30; true";
    let refused = [(calls::WAITID, EPERM), (calls::WAIT4, EINVAL)];
    let ran = refusing(&refused, false, || {
        run_in(&dir, "look", script, ACTIVITY_TIMEOUT)
    });
    let leader = leader("look");
    let killed = ended(leader);
    reap(leader);
    fs::remove_dir_all(&dir).unwrap();
    let error = unstopped(ran);
    assert!(killed, "the leader runs on behind the failed look");
    assert_eq!(
        error.kind(),
        std::io::ErrorKind::PermissionDenied,
        "the run returned another error than the look's: {error}"
    );
}

/// Decision 1 of issue #126: where the look finds no child (`waitid` refused here with ECHILD),
/// the runner sends no signal in answer to it, since the leader's id can name a later group: the
/// leader's shell sleeps a second and writes its end, and the run returns the look's error. This
/// case passes on the code ahead of the change; it rejects a repair that kills the group behind
/// every failed look.
#[test]
fn a_look_that_finds_no_child_signals_no_group() {
    let (dir, _) = request_in_a_directory("no-child");
    let end = dir.join("end");
    let script = format!("sleep 1; echo ended > '{}'", end.display());
    let ran = refusing(&[(calls::WAITID, ECHILD)], false, || {
        run_in(&dir, "no-child", &script, ACTIVITY_TIMEOUT)
    });
    let ended = fs::read_to_string(&end);
    fs::remove_dir_all(&dir).unwrap();
    unstopped(ran);
    assert_eq!(
        ended.ok().as_deref(),
        Some("ended\n"),
        "the group was signalled"
    );
}

/// A run that the runner lost behind its command's start is made once: under an allowance that
/// stands 5 seconds on, with the attempt held throughout, [`ridden`] hands on the loss of its
/// first making, whose look at the leader is refused (`waitid`, here with EPERM), since that
/// command started and its group can still write. Rejects a runner whose wait's error leaves
/// `run` as [`RunError::Io`], which `ridden` reads as a run that started no command and makes
/// again a second later, so the applier starts again beside its first group.
#[test]
fn a_run_lost_behind_its_start_is_made_once() {
    let (dir, _) = request_in_a_directory("lost-once");
    let until = Instant::now() + Duration::from_secs(5);
    let mut makings = 0;
    let ran = refusing(&[(calls::WAITID, EPERM)], false, || {
        let gone = || false;
        let bound = Some(Bound { until, gone: &gone });
        ridden(bound, ACTIVITY_TIMEOUT, |left| {
            makings += 1;
            run_in(&dir, &format!("lost-{makings}"), "true", left)
        })
    });
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!(makings, 1, "the makings of a run whose command started");
    let error = unstopped(ran);
    assert_eq!(
        error.kind(),
        std::io::ErrorKind::PermissionDenied,
        "{error}"
    );
}

/// A start that the host refuses for want of a resource (`clone` refused here with EAGAIN) ends
/// as such a refusal also where the runner cannot remove the attempt's output log (its removal
/// refused with EACCES), and the riding-out makes the run again inside the same attempt: the
/// second making, with no filter, starts the command, and the application ends `completed`. The
/// log that stays holds, behind the runner's first line, the one line of the program and the
/// reason, whose number the C library
/// gives. Rejects a runner that reads the refusal as a command that cannot start, behind which
/// the attempt ends `failed` with no command run (issue 144, round 1's C21).
#[test]
fn a_start_refused_for_want_of_a_resource_whose_log_stays_is_made_again() {
    let (dir, _) = request_in_a_directory("log-stays");
    let refused = [
        (calls::CLONE3, ENOSYS),
        (calls::CLONE, EAGAIN),
        (calls::UNLINK, EACCES),
    ];
    let until = Instant::now() + Duration::from_secs(10);
    let gone = || false;
    let (mut makings, mut first) = (0, None);
    let bound = Some(Bound { until, gone: &gone });
    let ran = ridden(bound, ACTIVITY_TIMEOUT, |left| {
        makings += 1;
        let name = format!("log-{makings}");
        let making = || run_in(&dir, &name, "echo done > \"$2\"", left);
        if makings > 1 {
            return making();
        }
        let ended = refusing(&refused, false, making);
        first = Some(format!("{ended:?}"));
        ended
    });
    let log = fs::read_to_string(dir.join("attempt-1/output.log"));
    fs::remove_dir_all(&dir).unwrap();
    let first = first.expect("a first making");
    assert!(first.starts_with("Err(Unavailable("), "{first}");
    assert_eq!(makings, 2, "the makings inside the attempt");
    let ended = acted(applier_end(APPLY, ran, &mut Head::Failed).map_err(reported_by));
    assert_eq!(ended, Acted::Completed(dir.join("attempt-2/evidence.md")));
    let log = log.expect("the log that could not go");
    let line = format!("the runner did not start {}: ", dir.join("log-1").display());
    let (own, log) = log.split_once('\n').expect("the runner's first line");
    assert!(own.starts_with("the runner: "), "{own}");
    assert!(log.starts_with(&line) && log.lines().count() == 1, "{log}");
}

/// A making of an attempt's files that the system refuses names the path that the step met and
/// keeps the error's kind (issue 296), each message by hand: over a stage's directory that does
/// not stand, two levels below the first that does not, that first one, by a refused creation and
/// by a plain file at its name, whose kind is another; where the creation gets partway, a first
/// directory made and the name of the next too long for the file system, that next one, with the
/// kind of a making that is not made again; over one that stands, that directory where
/// the read for the attempts' numbers is refused, the attempt's directory where its creation is,
/// the instruction where its write is, and the log where either of the runner's two lines is. The
/// kernel refuses the call here (`mkdir`, `getdents64`, `write`). Over a directory whose highest
/// attempt holds the last number, 18,446,744,073,709,551,615, the runner's own refusal names that
/// directory. The creations of the two files
/// are `an_entry_the_runner_did_not_make_stands_behind_its_refused_making` (`tests/processes.rs`).
/// Rejects the system's words alone, the stage's directory named where one above it could not be
/// made, a directory named that the creation made, an error rebuilt with another kind, and the
/// runner's refusal with no path.
#[test]
fn a_refused_making_names_its_path_and_keeps_the_errors_kind() {
    use std::io::ErrorKind::{InvalidFilename, NotADirectory, Other, PermissionDenied};
    let (dir, _) = request_in_a_directory("making");
    let (stands, file) = (dir.join("stands"), dir.join("file"));
    let partway = format!("partway/{}", "d".repeat(300));
    fs::create_dir(&stands).unwrap();
    fs::write(&file, "").unwrap();
    fs::create_dir_all(dir.join("full/attempt-18446744073709551615")).unwrap();
    let make = |stage: &Path| {
        let (limit, modes) = (ACTIVITY_TIMEOUT, (0o600, 0o700));
        run_numbered(&["true"], "# Stage\n", stage, limit, modes, true, &mut None)
    };
    let refused = |call, stage: &Path| refusing(&[(call, EACCES)], false, || make(stage));
    let later = |call, taken| {
        let (stage, bound) = (stands.clone(), Duration::from_secs(30));
        refusing_after(call, Duration::ZERO, taken, bound, move || make(&stage))
    };
    let (denied, unpermitted) = (
        "Permission denied (os error 13)",
        "Operation not permitted (os error 1)",
    );
    let rows = [
        (
            refused(calls::MKDIR, &dir.join("missing/runs/apply")),
            ("missing", denied, PermissionDenied),
        ),
        (
            make(&file.join("runs/apply")),
            ("file", "Not a directory (os error 20)", NotADirectory),
        ),
        (
            make(&dir.join(&partway).join("apply")),
            (
                partway.as_str(),
                "File name too long (os error 36)",
                InvalidFilename,
            ),
        ),
        (
            refused(calls::GETDENTS64, &stands),
            ("stands", denied, PermissionDenied),
        ),
        (
            later(calls::MKDIR, 1),
            ("stands/attempt-1", unpermitted, PermissionDenied),
        ),
        (
            later(calls::WRITE, 0),
            (
                "stands/attempt-1/instruction.md",
                unpermitted,
                PermissionDenied,
            ),
        ),
        (
            later(calls::WRITE, 1),
            ("stands/attempt-1/output.log", unpermitted, PermissionDenied),
        ),
        (
            later(calls::WRITE, 2),
            ("stands/attempt-1/output.log", unpermitted, PermissionDenied),
        ),
        (
            make(&dir.join("full")),
            (
                "full",
                "no attempt number stands past the highest in the directory",
                Other,
            ),
        ),
    ];
    fs::remove_dir_all(&dir).unwrap();
    for (made, (path, words, kind)) in rows {
        let error = made.expect_err(path);
        let told = format!("the run failed: {}: {words}", dir.join(path).display());
        assert_eq!(error.to_string(), told);
        assert!(
            matches!(&error, RunError::Io(e) if e.kind() == kind),
            "{error:?}"
        );
    }
}

/// Decision 2 of issue #126, at the leader's end: where the runner's signal to the group behind
/// the leader's own end is refused (`kill` refused here with EPERM), the run fails and names the
/// signal's error, also where its command ended at 0 with evidence, which it then does not name.
/// An application ends there `unknown` (the issue's second addition: its group can still write),
/// unless it ended at 3 with evidence, a refusal at the target, which stays `refused`, not run
/// again, with the signal's error in its message, and with no evidence where its evidence, a link,
/// fails its sync; status 3 with no evidence is no refusal. A read
/// fails, and names the evidence of a command that did not end at 0, where that evidence reads as
/// text and its syncs pass, and none of one that ended at 0.
/// Rejects a refused signal read as a sent one, a refusal that loses its outcome or the signal's
/// error, a read at 0 that names its evidence, and a failure at 0 whose message says that the
/// command wrote no evidence, which the runner did not read.
#[test]
fn a_refused_signal_at_the_leaders_end_fails_the_run() {
    let refused = [(calls::KILL, EPERM)];
    let (dir, _) = request_in_a_directory("refused-at-end");
    let ran = refusing(&refused, false, || {
        run_in(&dir, "at-end", "echo done > \"$2\"", ACTIVITY_TIMEOUT)
    });
    fs::remove_dir_all(&dir).unwrap();
    let Err(RunError::Failed(failure)) = ran else {
        panic!("the run returned {ran:?}, not a failure")
    };
    assert!(failure.status.success(), "{failure:?}");
    assert!(!failure.evidence_written, "an exit at 0 named its evidence");
    // The round's finding C2: the runner did not read the evidence, which the command wrote.
    let shown = failure.to_string();
    assert!(!shown.contains("wrote no evidence"), "{shown}");
    let error = failure.unkilled.expect("the run names the signal's error");
    assert_eq!(
        error.kind(),
        std::io::ErrorKind::PermissionDenied,
        "{error}"
    );

    let evidence = |status: u8, item: &str| {
        let script = format!("printf -- '- found: {item}\\n' > \"$2\"; exit {status}");
        vec!["sh".to_owned(), "-c".to_owned(), script, "stage".to_owned()]
    };
    let silent = ["sh", "-c", "exit 3"].map(str::to_owned).to_vec();
    let linked = "echo done > \"$2.text\"; ln -s \"$2.text\" \"$2\"; exit 3";
    let linked = ["sh", "-c", linked, "stage"].map(str::to_owned).to_vec();
    let cases = [
        ("passed", evidence(0, "present")),
        ("refused", evidence(3, "absent")),
        ("linked", linked),
    ];
    for (name, command) in cases.into_iter().chain([("silent", silent)]) {
        let (dir, request) = request_in_a_directory(&format!("applied-{name}"));
        let applied = refusing(&refused, false, || {
            run_applier(
                &command,
                &request,
                APPLY,
                None,
                "# Apply\n",
                ACTIVITY_TIMEOUT,
            )
        });
        fs::remove_dir_all(&dir).unwrap();
        let Err(ActivityError::Application(failure)) = applied else {
            panic!("{name}: the application ended with {applied:?}")
        };
        let message = failure.source_error().to_string();
        let non_retryable = failure.is_non_retryable();
        let ended = acted(Err(reported_by(ActivityError::Application(failure))));
        let written = request
            .runs()
            .join(APPLY)
            .join("attempt-1")
            .join("evidence.md");
        if name == "refused" {
            assert_eq!(ended, Acted::Refused(Some(written)), "{name}");
            assert!(non_retryable, "{name}: the refusal is run again");
            assert!(message.contains("os error 1"), "{name}: {message}");
        } else if name == "linked" {
            assert_eq!(ended, Acted::Refused(None), "{name}");
            assert!(non_retryable, "{name}: the refusal is run again");
        } else {
            assert!(matches!(ended, Acted::Unknown(_)), "{name}: {ended:?}");
        }
    }

    for (status, item) in [(0, "present"), (1, "absent")] {
        let (dir, request) = request_in_a_directory(&format!("read-{status}"));
        let command = evidence(status, item);
        let verified = refusing(&refused, false, || {
            run_stage(
                &command,
                &request,
                VERIFY,
                None,
                "# Verify\n",
                ACTIVITY_TIMEOUT,
                reading,
            )
        });
        fs::remove_dir_all(&dir).unwrap();
        let verified = verified.expect_err("the read's signal was refused");
        let written = request
            .runs()
            .join(VERIFY)
            .join("attempt-1")
            .join("evidence.md");
        let named = (status != 0).then(|| Reading {
            revision: None,
            found: Some(item.to_owned()),
            evidence: written,
        });
        assert_eq!(
            read(Err(reported_by(verified))),
            Read::Failed(named),
            "{status}"
        );
    }
}

/// The round's finding C43: behind a refused signal at the leader's end (`kill` refused here
/// with EPERM), the command wrote a line to its output, put a FIFO in the place of `output.log`
/// and ended at 1. The run returns inside 10 seconds, and the failure's tail holds the line
/// written to the file the runner created. Rejects a runner that opens `output.log` by its name
/// again for the tail, whose open of the FIFO waits for a writer that never comes.
#[test]
fn a_fifo_at_the_outputs_name_blocks_no_read_of_its_tail() {
    let (dir, _) = request_in_a_directory("fifo-at-output");
    let script = "echo written; log=\"${2%/*}/output.log\"; rm \"$log\"; mkfifo \"$log\"; exit 1";
    let (send, returned) = std::sync::mpsc::channel();
    let running = dir.clone();
    std::thread::spawn(move || {
        let ran = refusing(&[(calls::KILL, EPERM)], false, || {
            run_in(&running, "fifo", script, ACTIVITY_TIMEOUT)
        });
        let _ = send.send(ran);
    });
    let ran = returned.recv_timeout(Duration::from_secs(10));
    fs::remove_dir_all(&dir).unwrap();
    let ran = ran.expect("the run returned inside 10 seconds");
    let Err(RunError::Failed(failure)) = ran else {
        panic!("the run returned {ran:?}, not a failure")
    };
    assert!(failure.unkilled.is_some(), "{failure:?}");
    assert_eq!(failure.output, "written", "{failure:?}");
}

/// Decision 2 of issue #126, at the limit: where the timer's signal to the group is refused, the
/// command that ends by itself behind the limit (a sleep of 2 seconds under a limit of 1) ends
/// the run as an I/O error, not as one stopped at its limit. Rejects a refused signal at the
/// limit read as a sent one.
#[test]
fn a_refused_signal_at_the_limit_is_no_stop() {
    let (dir, _) = request_in_a_directory("refused-at-limit");
    let ran = refusing(&[(calls::KILL, EPERM)], false, || {
        run_in(&dir, "at-limit", "sleep 2", Duration::from_secs(1))
    });
    fs::remove_dir_all(&dir).unwrap();
    let error = unstopped(ran);
    assert_eq!(
        error.kind(),
        std::io::ErrorKind::PermissionDenied,
        "{error}"
    );
}

/// The round's finding C3: where the host takes the timer's signal at the limit (the first `kill`
/// let through) and refuses the signal at the leader's end behind it (the second refused with
/// EPERM), the run is the one stopped at its limit, and the runner judges none of its files: the
/// command wrote evidence of a read of absent ahead of its sleep of 30 seconds under a limit of 1.
/// Rejects a runner whose refusal at the leader's end hides the stop that the host took, which
/// then fails the run and names that evidence. The case ends inside its bound of 10 seconds.
#[test]
fn a_stop_that_the_host_took_stays_the_stop_behind_a_refused_signal_at_the_end() {
    let (dir, _) = request_in_a_directory("stop-then-refused");
    let script = "printf -- '- found: absent\\n' > \"$2\"; sleep 30";
    let running = dir.clone();
    let (now, bound) = (Duration::ZERO, Duration::from_secs(10));
    let ran = refusing_after(calls::KILL, now, 1, bound, move || {
        run_in(&running, "stop-refused", script, Duration::from_secs(1))
    });
    fs::remove_dir_all(&dir).unwrap();
    assert!(
        matches!(ran, Err(RunError::Stopped { .. })),
        "the run returned {ran:?}, not the stop at its limit"
    );
}

/// The leader's exit status takes precedence when the runner observes a log larger than
/// 16,777,216 bytes after the leader exits.
#[test]
fn a_command_that_ended_ahead_of_the_look_at_its_log_keeps_its_end() {
    let (dir, _) = request_in_a_directory("ended-ahead");
    let script = "(sleep 0.2; head -c 16777217 /dev/zero) & echo done > \"$2\"";
    let running = dir.clone();
    let (waitid_delay, bound) = (Duration::from_secs(1), Duration::from_secs(10));
    let ran = refusing_after(calls::WAITID, waitid_delay, usize::MAX, bound, move || {
        run_in(&running, "ended-ahead", script, ACTIVITY_TIMEOUT)
    });
    let printed = fs::metadata(dir.join("attempt-1/output.log")).map(|log| log.len());
    fs::remove_dir_all(&dir).unwrap();
    let printed = printed.expect("the log stands");
    assert!(printed > 16_777_216, "the log held {printed} bytes");
    let evidence = ran.expect("the command ended at 0 with evidence");
    assert!(evidence.ends_with("attempt-1/evidence.md"), "{evidence:?}");
}

/// Decision 1 of issue #126, where the limit's timer does not start (a thread's start refused
/// here with EAGAIN): the runner sends SIGKILL to the group ahead of its wait for the leader, drops
/// that signal's result and returns the start's error, also where the wait fails (`wait4` refused
/// with EINVAL) and where the signal is refused as well (`kill` refused with EPERM). Rejects a
/// runner whose wait's error
/// replaces the start's.
#[test]
fn a_timer_that_does_not_start_leaves_its_error_first() {
    let waits = [(calls::WAIT4, EINVAL)];
    let both = [(calls::WAIT4, EINVAL), (calls::KILL, EPERM)];
    for (case, refused) in [("killed", &waits[..]), ("unkilled", &both[..])] {
        let (dir, _) = request_in_a_directory(&format!("no-timer-{case}"));
        let name = format!("timer-{case}");
        let script = "sleep 30; true";
        let ran = refusing(refused, true, || {
            run_in(&dir, &name, script, ACTIVITY_TIMEOUT)
        });
        let leader = leader(&name);
        let killed = case == "unkilled" || ended(leader);
        reap(leader);
        fs::remove_dir_all(&dir).unwrap();
        let error = unstopped(ran);
        assert!(killed, "{case}: the leader runs on with no timer");
        assert_eq!(
            error.kind(),
            std::io::ErrorKind::WouldBlock,
            "{case}: {error}"
        );
    }
}

/// The issue's second addition, on three courses: an application whose run met an I/O error
/// behind its command's start (the look at the leader refused here with EPERM), one whose leader
/// ended above 0 behind which the signal to its group was refused (`kill` refused with EPERM),
/// and the same with its evidence a link, whose sync then fails (the round's finding C1), each
/// ends `unknown`, since its group can have gone on writing; the record's rule then opens no
/// further application behind a read that states the change absent, and the duty closes, while a
/// later version's install fences it and lets one start under that version. The expected ends are
/// the record's rule as the module of [`crate::update::record`] states it. Rejects such an
/// application ended `failed`, behind which the read of absent opens a second application beside
/// the first group.
#[test]
fn an_application_with_an_error_behind_its_start_ends_unknown_and_holds_back_another() {
    let courses = [
        ("look", (calls::WAITID, EPERM), "echo done > \"$2\""),
        (
            "leader-end",
            (calls::KILL, EPERM),
            "echo done > \"$2\"; exit 1",
        ),
        (
            "synced",
            (calls::KILL, EPERM),
            "echo done > \"$2.text\"; ln -s \"$2.text\" \"$2\"; exit 1",
        ),
    ];
    for (course, refused, script) in courses {
        let (dir, request) = request_in_a_directory(&format!("{course}-at-apply"));
        let command = ["sh", "-c", script, "stage"].map(str::to_owned);
        let applied = refusing(&[refused], false, || {
            run_applier(
                &command,
                &request,
                APPLY,
                None,
                "# Apply\n",
                ACTIVITY_TIMEOUT,
            )
        });
        fs::remove_dir_all(&dir).unwrap();
        let ended = acted(Err(reported_by(applied.expect_err("the run failed"))));
        assert!(matches!(ended, Acted::Unknown(_)), "{course}: {ended:?}");
        holds_back_another(request, ended, course);
    }
}

/// Behind the owner's application 1 of `request` under version 1, which ended `ended`, a read of
/// absent opens no further application, and behind a transfer to the successor whose install of
/// version 2 returned, a read of absent and the successor's answer open application 5 under it.
fn holds_back_another(request: Request, ended: Acted, course: &str) {
    let at = |millis: u64| SystemTime::UNIX_EPOCH + Duration::from_millis(1_000_000_000 + millis);
    let answer = |name: &str, authority| Event::Answer {
        name: Ok(name.to_owned()),
        authority,
    };
    let absent = |number| Event::Verified {
        number,
        ended: Read::Failed(Some(Reading {
            revision: None,
            found: Some("absent".to_owned()),
            evidence: PathBuf::from("evidence.md"),
        })),
    };
    let applies = |record: &Record| {
        let opened = record::open(record);
        let apply = |action: &Open| matches!(action, Open::Apply { .. });
        opened
            .iter()
            .filter(|a| apply(a))
            .cloned()
            .collect::<Vec<_>>()
    };
    let applying = record::task(
        Record::accept(request, at(0)).expect("the acceptance reads"),
        vec![answer("ada", None)],
        at(0),
    );
    let lost = record::transition(applying, &Event::Applied { number: 1, ended }, at(1));
    let unfenced = record::transition(lost.clone(), &absent(2), at(2));
    assert_eq!(
        applies(&unfenced),
        [],
        "{course}: an application behind one that can still write"
    );
    let transfer = Event::Transfer {
        to: "lin".to_owned(),
        expect: 1,
    };
    let moved = record::task(lost, vec![transfer], at(2));
    let fence = Event::Installed {
        number: 3,
        ended: Acted::Completed(PathBuf::from("installed.md")),
    };
    let fenced = record::transition(moved, &fence, at(3));
    let read = record::transition(fenced, &absent(4), at(4));
    let answered = record::task(read, vec![answer("lin", Some(2))], at(5));
    let further = Open::Apply {
        number: 5,
        version: 2,
    };
    assert_eq!(
        applies(&answered),
        [further],
        "{course}: no application behind the fence"
    );
}
