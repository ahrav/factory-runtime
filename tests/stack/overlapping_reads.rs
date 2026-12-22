//! Reads of one long update that overlap, beside another update of the same worker (issue #155).
//! The case stands against the README's first outcome and its paragraph on the worker: a workflow task
//! that the server hands the worker is served in its time, so the shipped example completes
//! behind its owner's answer also while the records of another update are read.

use super::*;

/// How many times the long update's duty moves ahead of the reads: an update of some 3,000
/// events.
const MOVES: u64 = 205;

/// How many readers read the long update's record, each sending its next read as soon as one
/// returns, until the shipped example ends.
const READERS: usize = 10;

/// How long behind the readers' start the shipped example starts.
const BEHIND: Duration = Duration::from_secs(5);

/// One update's duty moves 205 times, each move behind the new holder's instruction; ten readers
/// then read its record in a loop, each read at status 0, until a copy of the shipped example,
/// started 5 seconds behind them with its shipped deadlines in a directory of its own and answered
/// by its owner as soon as the instruction stands, ends. The example completes, and its history
/// holds no workflow task that timed out. Rejects a worker that keeps the other update's tasks
/// in its hands while it serves the reads: those tasks time out, and the task that reads the
/// owner's answer comes behind the duty's deadline.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn overlapping_reads_of_a_moved_duty_leave_another_update_its_tasks() {
    let id = "moved-duty";
    let case = Case::new(Some(&request(id, 1_800, 3_600)), None).await;
    let (duty, _) = case.deadlines();
    let (_moved, started, _) = case.request();
    let far = started + duty;
    case.instruction(id, "ada", far).await;
    for version in 1..=MOVES {
        let to = format!("h{version}");
        let status = case.transfer(id, &to, version).wait(far).await;
        assert!(status.success(), "move {version}: {}", case.said(&to));
        case.instruction(id, &to, far).await;
    }
    let events = case.history(id).await.len();

    let shipped = TempDir::new();
    let file = shipped.write(
        "request.json",
        &fs::read_to_string(example("request.json")).expect("read the shipped request"),
    );
    fs::create_dir(shipped.path().join("dashboard")).expect("create the target");
    shipped.write("dashboard/dashboard.md", "# Dashboard\n");
    let example_id = "dashboard-update-1";
    let instruction = shipped
        .path()
        .join(format!("assignments/ada/{example_id}.md"));
    let head = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));
    let shipped_start = |name: &str, args: &[&str]| {
        Process::start(head, name, shipped.path(), &case.namespace, args)
    };
    let read = |k: usize| {
        let out = format!("read-{k}.json");
        case.start(
            &format!("read-{k}"),
            &["record", "--request", id, "--out", &out],
        )
    };

    let reading = Instant::now();
    let mut readers: Vec<Process> = (0..READERS).map(read).collect();
    let (mut reads, mut example, mut answer, mut until) = (0, None, None, None);
    loop {
        for (k, reader) in readers.iter_mut().enumerate() {
            if let Some(status) = reader.child.try_wait().expect("look at a read") {
                let said = case.log(&format!("read-{k}"));
                assert!(status.success(), "a read ended with {status}:\n{said}");
                reads += 1;
                *reader = read(k);
            }
        }
        if example.is_none() && reading.elapsed() >= BEHIND {
            let args = ["request", file.to_str().expect("a UTF-8 path")];
            example = Some(shipped_start("request", &args));
            let shipped = Request::read(&file).expect("the shipped request reads");
            let bound = shipped.deadline_seconds() + shipped.duty_deadline_seconds();
            until = Some(Instant::now() + Duration::from_secs(bound));
        }
        if answer.is_none() && instruction.is_file() {
            let args = ["answer", "--request", example_id, "--as", "ada"];
            answer = Some(shipped_start("answer", &args));
        }
        let ended = (example.as_mut()).map(|e: &mut Process| e.child.try_wait());
        if let Some(status) = ended.transpose().expect("look at the example").flatten() {
            for (k, reader) in readers.iter_mut().enumerate() {
                let ended = reader.child.try_wait().expect("look at a read");
                let said = case.log(&format!("read-{k}"));
                assert!(ended.is_none_or(|s| s.success()), "a read failed:\n{said}");
            }
            readers.clear();
            let history = case.history(example_id).await;
            let timed_out = (history.iter())
                .filter(|e| e.event_type() == EventType::WorkflowTaskTimedOut)
                .count();
            let said = log(shipped.path(), "request");
            assert!(
                status.success() && timed_out == 0,
                "the example ended with {status} and {timed_out} workflow tasks timed out, \
                 beside {reads} reads of an update of {events} events; it said:\n{said}"
            );
            assert_eq!(
                UpdateResult::read(&shipped.path().join("result.json"))
                    .expect("the example's result")
                    .outcome,
                Outcome::Completed
            );
            return;
        }
        let left = until.is_none_or(|until| Instant::now() < until);
        assert!(left, "the example did not end in time");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
