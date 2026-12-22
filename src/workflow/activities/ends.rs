//! How the end of an action on the target reaches the record (the parent specification's D5):
//! `completed` and `refused` come from the runner's report alone, and an attempt that passed
//! its bound or was stopped at it, was lost by the runner, missed a heartbeat or never started
//! ends `unknown`. Each case
//! takes the failure of an attempt through the SDK's own failure conversion, as the engine hands
//! it to the workflow, and reads it by the workflow's two readings, `acted` for an install or an
//! application and `read` for a read of the verifier. The expected ends are D5's, written here by
//! hand. The stack case of a delayed reply holds the same reading of a missed heartbeat on the
//! server's own failure.

use super::*;
use crate::update::record::Read;
use crate::workflow::{acted, read, why};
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
fn reported_by(error: ActivityError) -> ActivityExecutionError {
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

/// A run that the runner lost behind its start, where the limit's timer did not start or the
/// wait for its process failed, ends `unknown`, an install's and an application's by the
/// applier's end and a read's by the stage's end alike, for the reason that names the loss: its
/// command can still write, so behind such an application no further one may start. Rejects a
/// lost run handed on with no details, which the record reads `failed`, behind which a read
/// that finds the change absent starts a further application while the lost command writes (the
/// window's ruling H).
#[test]
fn a_run_the_runner_lost_ends_unknown() {
    let lost = || RunError::Lost(std::io::Error::from_raw_os_error(10));
    let reason = "the runner lost its command behind the start";
    let applied = applier_end(Err(lost())).expect_err("a lost application");
    assert_eq!(
        acted(Err(reported_by(applied))),
        Acted::Unknown(reason.to_owned())
    );
    let read_by = stage_end(Err(lost()), reading).expect_err("a lost read");
    assert_eq!(
        read(Err(reported_by(read_by))),
        Read::Unknown(reason.to_owned())
    );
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
