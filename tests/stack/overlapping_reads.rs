//! Reads of one long update that overlap, beside another update of the same worker (issue #155).
//! The case stands against the README's first outcome and its paragraph on the worker: a workflow task
//! that the server hands the worker is served in its time, so the shipped example completes
//! behind its owner's answer also while the records of another update are read.

use super::*;

/// How many times the long update's duty moves ahead of the reads: an update of some 3,000
/// events.
const MOVES: u64 = 205;

/// How many readers read the long update's record, each sending its next read as soon as one
/// returns, in the part with more readers than the worker has rooms.
const READERS: usize = 10;

/// How many in the part with fewer readers than rooms.
const FEWER: usize = 3;

/// How long behind the readers' start the shipped example starts.
const BEHIND: Duration = Duration::from_secs(5);

/// One update's duty moves 205 times, each move behind the new holder's instruction, and is then
/// read in two parts, each beside a copy of the shipped example. Beside ten readers no workflow
/// task of the example times out by its duty's deadline, whatever its end: while more reads
/// overlap than the worker has rooms, the server can hand a room that frees another read ahead of
/// such a task, whose duty's and request's deadlines run on. This part rejects a worker that keeps
/// the other update's tasks in its hands while it serves the reads. Beside three readers the
/// example completes as well; this part alone is no sure rejection of that worker.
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
    let _open = beside(&case, id, READERS, "dashboard-update-2").await;
    beside(&case, id, FEWER, "dashboard-update-1").await;
}

/// Reads `id` by `count` readers beside a copy of the shipped example, started 5 seconds behind
/// them in the directory it returns and answered by its owner once the instruction stands. A read
/// ends at status 0 or counts as one that waited, at the record's line of its call timeout.
async fn beside(case: &Case, id: &str, count: usize, example_id: &str) -> TempDir {
    let shipped = TempDir::new();
    let text = fs::read_to_string(example("request.json")).expect("read the shipped request");
    let file = shipped.write(
        "request.json",
        &text.replace("dashboard-update-1", example_id),
    );
    fs::create_dir(shipped.path().join("dashboard")).expect("create the target");
    shipped.write("dashboard/dashboard.md", "# Dashboard\n");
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
    let mut readers: Vec<Process> = (0..count).map(read).collect();
    let (mut reads, mut example, mut answer, mut until) = (0, None, None, None);
    let mut waited = 0;
    let timeout = format!(
        "request {id}: no worker gave the record in 15s; a running worker of the namespace {} \
         returns the record, of an ended update as well\n",
        case.namespace
    );
    loop {
        for (k, reader) in readers.iter_mut().enumerate() {
            if let Some(status) = reader.child.try_wait().expect("look at a read") {
                let said = case.log(&format!("read-{k}"));
                let late = status.code() == Some(3) && said.ends_with(&timeout);
                assert!(late || status.success(), "a read: {status}:\n{said}");
                *if late { &mut waited } else { &mut reads } += 1;
                fs::remove_file(case.path(&format!("read-{k}.log"))).expect("remove a log");
                *reader = read(k);
            }
        }
        if example.is_none() && reading.elapsed() >= BEHIND {
            let args = ["request", file.to_str().expect("a UTF-8 path")];
            example = Some(shipped_start("request", &args));
            let shipped = Request::read(&file).expect("the shipped request reads");
            let whole = shipped.deadline_seconds() * u64::from(count == FEWER);
            let bound = whole + shipped.duty_deadline_seconds();
            until = Some(Instant::now() + Duration::from_secs(bound));
        }
        if answer.is_none() && instruction.is_file() {
            let args = ["answer", "--request", example_id, "--as", "ada"];
            answer = Some(shipped_start("answer", &args));
        }
        let ended = (example.as_mut()).map(|e: &mut Process| e.child.try_wait());
        let status = ended.transpose().expect("look at the example").flatten();
        if status.is_some() || until.is_some_and(|until| Instant::now() >= until) {
            readers.clear();
            let history = case.history(example_id).await;
            let timed_out = (history.iter())
                .filter(|e| e.event_type() == EventType::WorkflowTaskTimedOut)
                .count();
            let said = log(shipped.path(), "request");
            let end = status.map_or("no end in time".to_owned(), |s| s.to_string());
            println!("{count} readers: {end}; {reads} reads at status 0, {waited} waited");
            assert!(
                timed_out == 0 && (count > FEWER || status.is_some_and(|s| s.success())),
                "the example ended with {end} and {timed_out} workflow tasks timed out, beside \
                 {count} readers, {reads} reads at status 0, {waited} waited; it said:\n{said}"
            );
            if count > FEWER {
                return shipped;
            }
            assert_eq!(
                UpdateResult::read(&shipped.path().join("result.json"))
                    .expect("the example's result")
                    .outcome,
                Outcome::Completed
            );
            assert!(reads > 0, "no read ended at status 0, {waited} waited");
            return shipped;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
