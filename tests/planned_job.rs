//! The example of a planned job, `examples/planned-job`: its applier and its verifier as two
//! processes of the runner, over a job whose driver and whose state are made programs. A made
//! driver counts its starts and runs until the case ends it or tells it that the plan is done.
//! Every expected word is written here by hand.

mod common;

use common::planned_job::Job;
use common::{signal_started, start_of};
use factory_runtime::update::{install_instruction, Failure, RunError};
use rustix::process::Signal;
use std::fs;
use std::time::Duration;

fn failed(run: Result<String, RunError>) -> (Option<i32>, String) {
    match run {
        Err(RunError::Failed(Failure {
            status, evidence, ..
        })) => {
            let text = fs::read_to_string(evidence).unwrap_or_default();
            (status.code(), text)
        }
        other => panic!("expected a failed run, found {other:?}"),
    }
}

/// The driver runs on behind the applier's end, at which the runner signals the applier's process
/// group, and a second application starts none beside it. Rejects a driver started in the
/// applier's own group, which that signal ends, and an applier that starts one at each run.
#[test]
fn an_application_starts_one_driver_that_outlives_the_applier() {
    let job = Job::new();
    let (status, evidence) = failed(job.verify());
    assert_eq!(status, Some(1));
    assert!(
        evidence.contains("- driver: none\n- plan: build\n"),
        "{evidence}"
    );
    assert!(evidence.ends_with("- found: absent\n"), "{evidence}");

    let applied = job.apply(1).expect("the applier passes");
    assert!(
        applied.contains("Started a driver") && applied.contains("`build`"),
        "{applied}"
    );
    job.wait("no driver started", || job.starts() == 1);
    let (pid, start) = job.driver();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(
        start_of(pid).as_ref(),
        Some(&start),
        "the driver ended with the applier"
    );

    let evidence = job.verify().expect("the verifier passes");
    assert!(
        evidence.contains("- driver: running\n- plan: build\n"),
        "{evidence}"
    );
    assert!(evidence.ends_with("- found: present\n"), "{evidence}");
    let again = job.apply(1).expect("the second application passes");
    assert!(again.contains("runs already"), "{again}");
    assert_eq!(job.starts(), 1);
}

/// A driver that a host lost leaves no mark that keeps the next one out: behind a SIGKILL the
/// verifier finds the change absent, and the next application starts a driver. Rejects a mark in a
/// file, such as a process id, that a killed driver leaves behind.
#[test]
fn a_killed_driver_reads_absent_and_the_next_application_starts_another() {
    let job = Job::new();
    job.apply(1).expect("the applier passes");
    job.wait("no driver started", || job.starts() == 1);
    let (pid, start) = job.driver();
    signal_started(pid, &start, Signal::KILL).expect("kill the driver");
    job.wait("the driver runs on", || Job::over(pid, &start));
    let (status, evidence) = failed(job.verify());
    assert_eq!(status, Some(1));
    assert!(evidence.ends_with("- found: absent\n"), "{evidence}");
    job.apply(1)
        .expect("the application behind the kill passes");
    job.wait("no second driver started", || job.starts() == 2);
}

/// A plan that has ended needs no driver: the application starts none, and the verifier passes and
/// says how it ended, so a factory tells a closed plan from one that holds recorded stops. Rejects
/// an applier that starts a driver for a closed plan, and evidence that reads both ends alike.
#[test]
fn a_plan_that_has_ended_gets_no_driver_and_its_end_stands_in_the_evidence() {
    for end in ["done", "stopped", "stuck", "wait"] {
        let job = Job::new();
        job.write("action", end);
        let applied = job.apply(1).expect("the applier passes");
        assert!(
            applied.contains(&format!("has ended with `{end}`")),
            "{applied}"
        );
        assert_eq!(job.starts(), 0, "{end}");
        let evidence = job.verify().expect("the verifier passes");
        let said = format!("- driver: none\n- plan: {end}\n");
        assert!(evidence.contains(&said), "{evidence}");
        assert!(evidence.ends_with("- found: present\n"), "{evidence}");
    }
}

/// A driver that ends at once with work left fails the application at status 1, and one that ends
/// at once behind its plan's last step passes it with the end in the evidence. The applier's look
/// can fall into the moment in which such a driver still holds the lock, and then it states a
/// start; so each driver gets five applications for one look behind its end. Rejects an applier
/// that reads a start as a driver that runs, and one that fails a plan which its driver closed in
/// a moment.
#[test]
fn a_driver_that_ends_at_once_passes_only_with_a_plan_that_has_ended() {
    let started = "whose next step was `build`";
    let seen = |driver: &str, ended: &dyn Fn(&Job, Result<String, RunError>) -> bool| {
        (0..5).any(|_| {
            let job = Job::new();
            job.program("driver", driver);
            let applied = job.apply(1);
            let early = matches!(&applied, Ok(evidence) if evidence.contains(started));
            !early && ended(&job, applied)
        })
    };
    assert!(seen(
        "#!/bin/sh\necho no-agent-here\nexit 2\n",
        &|job, applied| {
            assert_eq!(failed(applied).0, Some(1));
            assert_eq!(job.read("driver.log"), "no-agent-here\n");
            true
        }
    ));
    assert!(seen("#!/bin/sh\n: >ended\n", &|_, applied| {
        let evidence = applied.expect("the applier passes");
        assert!(
            evidence.contains("which has ended with the plan at `done`"),
            "{evidence}"
        );
        true
    }));
}

/// A former holder's late application starts nothing: a version below the stored one ends at
/// status 3, the refusal, with both versions in its evidence. An install stores its version and
/// starts nothing. Rejects an applier that starts a driver for each version.
#[test]
fn an_application_under_an_older_version_is_refused_and_starts_nothing() {
    let job = Job::new();
    let installed = job.run("apply.sh", &install_instruction(&job.request, 2));
    assert!(installed
        .expect("the install passes")
        .contains("holds version 2"));
    assert_eq!(job.read("planned-job-1.authority"), "2\n");
    let (status, evidence) = failed(job.apply(1));
    assert_eq!(status, Some(3));
    assert!(
        evidence.contains("- stated: 1\n- stored: 2\n"),
        "{evidence}"
    );
    assert_eq!(job.starts(), 0);
}

/// The action is the first field of what the state prints, whatever a later field holds. Rejects a
/// reader that takes the word of another field, by which a plan with work left reads as ended.
#[test]
fn the_action_is_read_from_the_first_field_alone() {
    let job = Job::new();
    job.program(
        "state",
        "#!/bin/sh\necho '{ \"action\" : \"build\", \"details\": {\"action\": \"done\"}}'\n",
    );
    let (status, evidence) = failed(job.verify());
    assert_eq!(status, Some(1));
    assert!(evidence.contains("- plan: build\n"), "{evidence}");
    job.apply(1).expect("the applier passes");
    job.wait("no driver started", || job.starts() == 1);
}

/// A state that fails or names no action leaves the verifier with no finding, and the applier
/// starts nothing on it. Rejects a verifier that reads a plan it could not read as ended or as
/// absent.
#[test]
fn a_state_that_cannot_be_read_gives_no_finding_and_no_driver() {
    for state in [
        "#!/bin/sh\nexit 1\n",
        "#!/bin/sh\necho '{\"node\": \"parser\"}'\n",
        "#!/bin/sh\necho '{\"why\": \"made\", \"action\": \"done\"}'\n",
    ] {
        let job = Job::new();
        job.program("state", state);
        let (status, evidence) = failed(job.verify());
        assert_eq!(status, Some(1));
        assert!(!evidence.contains("- found:"), "{evidence}");
        assert_eq!(failed(job.apply(1)).0, Some(1));
        assert_eq!(job.starts(), 0);
    }
}
