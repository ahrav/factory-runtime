//! The example of a planned job, `examples/planned-job`, on the stack: the duty to keep a plan's
//! driver running, over a job whose driver and whose state are made programs. Every expected
//! word is written here by hand.

use super::common::planned_job::Job;
use super::*;

/// A request on the job, in the form of the shipped one, with an id and a result of its own.
fn ask(case: &Case, job: &Job, id: &str) -> String {
    let text = format!(
        "{{\"version\": 0, \"id\": \"{id}\", \"scope\": \"jobs\", \"responsibility\": \"plan-driver\", \
         \"target\": \"{}\", \"change\": \"The driver of the plan runs, or the plan has ended\", \
         \"owner\": \"ada\", \"successor\": \"lin\", \"duty_deadline_seconds\": 2, \
         \"deadline_seconds\": 60, \"result\": \"{id}/result.json\"}}\n",
        job.job.display()
    );
    fs::create_dir(case.path(id)).expect("create the result's directory");
    let name = format!("{id}.json");
    fs::write(case.path(&name), text).expect("write the request");
    name
}

/// Asks for the job under `id`, answers as `holder` once its instruction stands, and returns the
/// verifier's evidence of the completed update.
async fn kept(case: &Case, job: &Job, id: &str, holder: &str) -> String {
    let file = ask(case, job, id);
    let until = Instant::now() + Duration::from_secs(60);
    let mut request = case.start(&format!("request-{id}"), &["request", &file]);
    let laid = format!("{id}/assignments/{holder}/{id}.md");
    case.wait_for(&laid, until).await;
    let version = if holder == "ada" { "1" } else { "2" };
    let args = [
        "answer",
        "--request",
        id,
        "--as",
        holder,
        "--authority",
        version,
    ];
    let answered = case.start(&format!("answer-{id}"), &args).wait(until).await;
    assert!(answered.success(), "answer ended with {answered}");
    let status = request.wait(until).await;
    assert!(
        status.success(),
        "request ended with {status}: {}",
        case.log("worker")
    );
    let result = UpdateResult::read(&case.path(&format!("{id}/result.json"))).expect("the result");
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some(holder));
    fs::read_to_string(result.evidence.expect("the evidence's path")).expect("read the evidence")
}

/// A plan's driver through three updates of one duty. The owner is silent, so the successor
/// starts the driver, which runs on behind the update and behind the worker's end. A second
/// update finds it at work and starts none. Behind the plan's end a third starts none and reads
/// `done`. Rejects an example whose driver ends with the worker, one that starts a driver for each
/// update, and evidence by which a factory cannot tell a plan at work from one that is closed.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_plans_driver_is_kept_through_a_silent_owner_and_the_workers_end() {
    let job = Job::new();
    let shipped = |name: &str| {
        let path = common::tree().join("examples/planned-job").join(name);
        format!("#!/bin/sh\nexec sh '{}' \"$@\"\n", path.display())
    };
    let first = request("planned-job", 2, 60);
    let mut case = Case::without_worker(Some(&first), Some(&shipped("apply.sh"))).await;
    fs::write(case.path("verify.sh"), shipped("verify.sh")).expect("write the verifier");
    case.start_worker();

    let evidence = kept(&case, &job, "job-1", "lin").await;
    assert!(
        evidence.contains("- driver: running\n- plan: build\n"),
        "{evidence}"
    );
    assert_eq!(job.starts(), 1);
    let (pid, start) = job.driver();

    let mut worker = case.worker.take().expect("the case's worker");
    worker.terminate();
    let until = Instant::now() + Duration::from_secs(30);
    let ended = worker.wait(until).await;
    assert!(ended.success(), "the worker ended with {ended}");
    assert_eq!(
        common::start_of(pid).as_ref(),
        Some(&start),
        "the driver ended with the worker"
    );
    case.start_worker();
    let evidence = kept(&case, &job, "job-2", "ada").await;
    assert!(evidence.contains("- driver: running\n"), "{evidence}");
    assert_eq!(job.starts(), 1);

    job.write("finish", "");
    job.wait("the driver runs on", || Job::over(pid, &start));
    let evidence = kept(&case, &job, "job-3", "ada").await;
    assert!(
        evidence.contains("- driver: none\n- plan: done\n"),
        "{evidence}"
    );
    assert_eq!(job.starts(), 1);
}
