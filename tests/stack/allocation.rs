//! The allocation's two commands on the stack: two competing changes on a worker started last,
//! an allocation that no worker answers, one that ended, and one beside a worker of an earlier
//! build; and a failed run. Each case has a directory and a
//! namespace of its own; the first two are a `Case` with no request, since the allocation needs no
//! duty and a change moves none, and the others start duties, which start no allocation. Every
//! expectation comes from the commands' statuses and printed lines, the read-out's file and its
//! mode, texts written here by hand and the allocation's history as the client reads it.

use super::replay::EARLIER;
use super::transfer::time_of;
use super::*;
use factory_runtime::update::rfc3339;
use factory_runtime::workflow::{send_change, Allocation, Change, ALLOCATION_ID, ALLOCATION_QUEUE};
use std::os::unix::fs::MetadataExt;
use temporalio_client::{UntypedQuery, UntypedWorkflow, WorkflowQueryOptions};
use temporalio_client::{WorkflowCancelOptions, WorkflowSignalOptions, WorkflowTerminateOptions};
use temporalio_common::data_converters::RawValue;
use temporalio_common::protos::temporal::api::common::v1::Payload;
use temporalio_common::protos::temporal::api::workflowservice::v1 as service;

/// The bound of each case, the stack case's bound of the specification of scaling (R9).
const BOUND: Duration = Duration::from_secs(30);

/// The line of a change whose 15 seconds were spent with no outcome.
const NO_OUTCOME: &str = "factory-runtime: no outcome in 15s; allocation says whether a worker \
                          answers, and the same command again settles it once one does\n";

/// The line of either command in a namespace that the server does not hold.
const NO_NAMESPACE: &str = "factory-runtime: the server holds no namespace of the name \
                            TEMPORAL_NAMESPACE holds, and the runtime creates none: register it on \
                            the server, or name one the server holds\n";

/// The line of `allocation` where no worker answers.
const NO_WORKER: &str = "factory-runtime: no worker gave the allocation in 15s\n";

/// A limits' file of one key, `reports` and `board`, with its three numbers, and the directory of
/// its instructions, `leads-<name>`.
pub(super) fn limits(name: &str, (leads, held, spare): (u64, u64, u64)) -> String {
    format!(
        "{{\"version\": 0, \"instructions\": \"leads-{name}\", \"limits\": [{{\"scope\": \
         \"reports\", \"responsibility\": \"board\", \"leads_at_most\": {leads}, \
         \"held_at_most\": {held}, \"spare_seconds\": {spare}}}]}}\n"
    )
}

/// The read-out of an allocation that took one change at each moment of `at`, in their order,
/// and holds the limits of the file `name` with its three numbers, beside an empty actual: D7's
/// form, written by hand.
fn read_out(
    dir: &Path,
    at: &[String],
    name: &str,
    (leads, held, spare): (u64, u64, u64),
) -> String {
    let instructions = dir.join(format!("leads-{name}"));
    let instructions = instructions.to_str().expect("a UTF-8 path");
    let version = |(n, at): (usize, &String)| {
        format!(
            "    {{\n      \"version\": {},\n      \"at\": \"{at}\"\n    }}",
            n + 1
        )
    };
    let versions: Vec<String> = at.iter().enumerate().map(version).collect();
    format!(
        r#"{{
  "version": 0,
  "allocation_version": {},
  "versions": [
{}
  ],
  "requested": {{
    "instructions": "{instructions}",
    "limits": [
      {{
        "scope": "reports",
        "responsibility": "board",
        "leads_at_most": {leads},
        "held_at_most": {held},
        "spare_seconds": {spare}
      }}
    ]
  }}
}}
"#,
        at.len(),
        versions.join(",\n")
    )
}

/// The end of a client's `call`, which the case fails where it has not come at `until`.
pub(super) async fn within<T>(until: Instant, call: impl std::future::Future<Output = T>) -> T {
    let ended = tokio::time::timeout_at(until.into(), call).await;
    ended.unwrap_or_else(|_| panic!("a call of the client did not end in time"))
}

/// The address of a relay to the stack's server that takes one connection and hands on what the
/// client sends, and of the server's frames those of the connection and of its first `calls` calls
/// alone, so the client connects and no later call of it is answered; where `refuses`, the second
/// one, the question for the namespace, is answered by the status CANCELLED.
pub(super) fn first_answers_alone(calls: u32, refuses: bool) -> std::net::SocketAddr {
    use std::io::{copy, Read, Write};
    let server = factory_runtime::connection::Target::from_env().expect("the server's variables");
    let relay = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = relay.local_addr().expect("the relay's address");
    std::thread::spawn(move || {
        let (mut client, _) = relay.accept().expect("the client's connection");
        let mut server = std::net::TcpStream::connect(server.address).expect("the server");
        let ends = (client.try_clone(), server.try_clone());
        let (mut from, mut to) = (ends.0.expect("the client"), ends.1.expect("the server"));
        std::thread::spawn(move || copy(&mut from, &mut to));
        // A frame of HTTP/2: 3 bytes of its length, its type and flags, 4 of its stream, its body.
        let mut head = [0; 9];
        while server.read_exact(&mut head).is_ok() {
            let mut frame = head.to_vec();
            let body = u32::from_be_bytes([0, head[0], head[1], head[2]]);
            let _ = (&mut server).take(body.into()).read_to_end(&mut frame);
            // The headers that end the call's stream become `:status: 200` and `grpc-status: 1`.
            let ends = refuses && head[3..] == [1, 5, 0, 0, 0, 3];
            if ends {
                frame = [b"\0\0\x10", &head[3..], b"\x88\0\x0bgrpc-status\x011"].concat();
            }
            // A client's calls take the odd streams in turn, and stream 0 is the connection's.
            let stream = u32::from_be_bytes([head[5], head[6], head[7], head[8]]);
            if (ends || stream < 2 * calls) && client.write_all(&frame).is_err() {
                return;
            }
        }
    });
    address
}

/// The path that a change's signal carries, where `event` is one.
fn signalled(event: &HistoryEvent) -> Option<String> {
    let Some(Attributes::WorkflowExecutionSignaledEventAttributes(signal)) = &event.attributes
    else {
        return None;
    };
    let payload = signal.input.as_ref()?.payloads.first()?;
    let change: serde_json::Value = serde_json::from_slice(&payload.data).ok()?;
    Some(change["path"].as_str()?.to_owned())
}

/// Whether `event` is a workflow task's start.
fn started(event: &HistoryEvent) -> bool {
    event.event_type() == EventType::WorkflowTaskStarted
}

impl Case {
    /// A case of the allocation: a directory and a namespace of its own, no request and no
    /// worker. Its worker's applier, `true`, runs for no duty.
    pub(super) async fn allocating(name: &str) -> Case {
        let namespace = support::namespace(name);
        let client = support::client(&namespace).await;
        Case {
            worker: None,
            dir: TempDir::new(),
            namespace,
            client,
            applier: "true",
            server: None,
        }
    }

    /// Starts `allocate` on the file `name`, named as it stands in the case's directory, where the
    /// command runs, that expects `expect`; its lines go to `<log>.out.log` and `<log>.log`.
    fn allocate(&self, log: &str, name: &str, expect: u64) -> Process {
        let expect = expect.to_string();
        self.start(log, &["allocate", "--file", name, "--expect", &expect])
    }

    /// Runs `allocate` to its end, and returns its status and its lines, as `printed` reads them.
    pub(super) async fn allocated(
        &self,
        log: &str,
        name: &str,
        expect: u64,
        until: Instant,
    ) -> (i32, String) {
        let status = self.allocate(log, name, expect).wait(until).await;
        self.printed(log, status)
    }

    /// Runs `allocation --out out.json` to its end, and returns what `allocated` does.
    pub(super) async fn allocation(&self, log: &str, until: Instant) -> (i32, String) {
        let mut process = self.start(log, &["allocation", "--out", "out.json"]);
        self.printed(log, process.wait(until).await)
    }

    /// The status of the case's process `name`, which ended at `status`, with its lines: those of
    /// its standard output at status 0 and of its standard error at any other. The case fails
    /// where the other stream holds a byte.
    fn printed(&self, name: &str, status: ExitStatus) -> (i32, String) {
        let (mut lines, mut other) = (self.out(name), self.log(name));
        if !status.success() {
            std::mem::swap(&mut lines, &mut other);
        }
        assert_eq!(other, "", "{name} ended at {status}, on the other stream");
        (status.code().expect("a status"), lines)
    }

    /// Runs `allocation --out out.json`, which the case fails where it does not end at 0, and
    /// returns the text of the file it wrote.
    pub(super) async fn read_out(&self, log: &str, until: Instant) -> String {
        let (status, printed) = self.allocation(log, until).await;
        assert_eq!(status, 0, "{printed}");
        fs::read_to_string(self.path("out.json")).expect("read the read-out")
    }

    /// Waits until the worker has completed a task of the allocation, which the case fails where
    /// none is at `until`, and returns the paths of the changes that stand in the history ahead of
    /// its first started task, in the history's order, with that task's time.
    async fn first_task(&self, until: Instant) -> (Vec<String>, String) {
        let completed = |e: &HistoryEvent| e.event_type() == EventType::WorkflowTaskCompleted;
        let events = loop {
            let events = within(until, self.history(ALLOCATION_ID)).await;
            if events.iter().any(completed) {
                break events;
            }
            assert!(Instant::now() < until, "the worker took no task in time");
            tokio::time::sleep(POLL).await;
        };
        let first = (events.iter().position(started)).expect("a started task");
        let ahead = events[..first].iter().filter_map(signalled).collect();
        (ahead, rfc3339(time_of(&events[first])))
    }

    /// The time of the last task that the allocation's history holds started.
    async fn last_task(&self, until: Instant) -> String {
        let events = within(until, self.history(ALLOCATION_ID)).await;
        let last = events.iter().rfind(|e| started(e)).expect("a started task");
        rfc3339(time_of(last))
    }

    /// Holds that no line that the allocation's commands printed and no other file at the top of
    /// the case's directory, where those commands write, holds the allocation's id, the namespace
    /// or either task queue's name. The lines of the worker and of `request` are left out: each says
    /// at its start which namespace it serves or waits in. So are the taken lines of `answer` and
    /// `transfer`, on their standard output: each names the namespace that took the call.
    pub(super) fn names_none(&self) {
        let others =
            ["worker", "request"].map(|name| [format!("{name}.log"), format!("{name}.out.log")]);
        for entry in fs::read_dir(self.dir.path()).expect("list the case's directory") {
            let path = entry.expect("an entry").path();
            let name = path.file_name().and_then(|name| name.to_str());
            let taken = name.is_some_and(|name| {
                (name.starts_with("answer-") || name.starts_with("transfer-"))
                    && name.ends_with(".out.log")
            });
            if path.is_dir() || taken || others.iter().flatten().any(|other| name == Some(other)) {
                continue;
            }
            let text = fs::read_to_string(&path).expect("read a file of the case");
            for name in [ALLOCATION_ID, &self.namespace, TASK_QUEUE, ALLOCATION_QUEUE] {
                assert!(
                    !text.contains(name),
                    "{} holds {name}: {text}",
                    path.display()
                );
            }
        }
    }
}

/// Case 1 of ticket 102, two competing changes on a worker started last. Ahead of the first change
/// `allocation` ends at 1 and writes nothing, and a change that expects version 1 ends at 1 with
/// the allocation at version 0. In a namespace that the server does not hold, `allocation` and a
/// change that expects version 0 or 1 each end at 1 with the one line that names the variable and
/// not the namespace, and nothing is written. With no worker, a change
/// that expects version 0 ends at 3 with the line of its 15 seconds, and a second one with other
/// limits, which a client sends with no read ahead, waits beside it. The worker starts, and one task judges both, as the
/// history shows: both signals stand ahead of its start, the case's arrangement, without which
/// it fails. The first in the history sent again ends at 0 at version 1, and the other sent
/// again at 1; the read-out equals the text written by hand of the first one's limits at version
/// 1, taken at that task's time, beside an empty actual, in a new file of mode 600; a further
/// change that expects 1, with the other's limits, ends at 0 at version 2, and the read-out then
/// equals the text by hand of the other's limits at version 2, taken at that change's own task's
/// time, behind version 1 at its time; that file sent again expecting 0 ends at 1. Each change's
/// file is named as it stands in the command's working directory, and the history's signal holds
/// its absolute path. No printed line and no file holds the allocation's id, the namespace or the
/// task queue's name.
/// Rejects two competing changes both reported at 0, as a record that takes a change whatever
/// version it expects gives; no allocation read as no outcome; an end at 0 on the limits alone,
/// with the version left out; a namespace the server does not hold read as one with no allocation,
/// as an allocation at version 0 or as no outcome, and a line that names it; and a line on the
/// other stream.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn of_two_changes_that_expect_version_0_one_stands_and_the_other_is_refused() {
    let mut case = Case::allocating("two-changes").await;
    let until = Instant::now() + BOUND;
    let numbers = [("first", (2, 2, 60)), ("second", (3, 1, 30))];
    for (name, held) in numbers {
        case.dir.write(&format!("{name}.json"), &limits(name, held));
    }
    let none = "factory-runtime: no allocation stands\n";
    assert_eq!(
        case.allocation("allocation-ahead", until).await,
        (1, none.into())
    );
    let unheld = support::namespace("no-such-namespace");
    let change = |expect| ["allocate", "--file", "first.json", "--expect", expect];
    let forms: [(&str, &[&str]); 3] = [
        ("allocation-unheld", &["allocation", "--out", "out.json"]),
        ("first-unheld-0", &change("0")),
        ("first-unheld-1", &change("1")),
    ];
    for (log, args) in forms {
        let head = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));
        let mut process = Process::start(head, log, case.dir.path(), &unheld, args);
        let ended = case.printed(log, process.wait(until).await);
        assert_eq!(ended, (1, NO_NAMESPACE.into()), "{log}");
    }
    assert!(!case.path("out.json").exists());
    let at_0 = "factory-runtime: expected version 1, the allocation stands at version 0\n";
    let ahead = case.allocated("first-1", "first.json", 1, until).await;
    assert_eq!(ahead, (1, at_0.into()));

    let ended = case.allocated("first-0", "first.json", 0, until).await;
    assert_eq!(ended, (3, NO_OUTCOME.into()));
    let path = case.path("second.json");
    let change = Change {
        path: path.to_str().expect("a UTF-8 path").to_owned(),
        text: limits(numbers[1].0, numbers[1].1),
        expect: 0,
    };
    let sent = within(until, send_change(&case.client, &change)).await;
    assert_eq!(sent, Ok(()));

    case.start_worker();
    let (ahead, at) = case.first_task(until).await;
    let paths = numbers.map(|(name, _)| {
        let path = case.path(&format!("{name}.json"));
        path.to_str().expect("a UTF-8 path").to_owned()
    });
    let other_order = [paths[1].clone(), paths[0].clone()];
    assert!(
        ahead == paths || ahead == other_order,
        "both changes do not stand ahead of the first task: {ahead:?}"
    );
    let (won, lost) = if ahead[0] == paths[0] {
        (numbers[0], numbers[1])
    } else {
        (numbers[1], numbers[0])
    };
    let (won_file, lost_file) = (format!("{}.json", won.0), format!("{}.json", lost.0));

    let again = case.allocated("won-again", &won_file, 0, until).await;
    assert_eq!(again, (0, "allocation: version 1\n".into()));
    let refused = "factory-runtime: expected version 0, the allocation stands at version 1\n";
    let again = case.allocated("lost-again", &lost_file, 0, until).await;
    assert_eq!(again, (1, refused.into()));

    let written = case.read_out("allocation-behind", until).await;
    let mut at = vec![at];
    assert_eq!(written, read_out(case.dir.path(), &at, won.0, won.1));
    let mode = fs::metadata(case.path("out.json")).expect("the read-out's file");
    assert_eq!(format!("{:o}", mode.mode() & 0o777), "600", "the new file");

    let rollback = case.allocated("rollback", &lost_file, 1, until).await;
    assert_eq!(rollback, (0, "allocation: version 2\n".into()));
    at.push(case.last_task(until).await);
    let written = case.read_out("allocation-rollback", until).await;
    assert_eq!(written, read_out(case.dir.path(), &at, lost.0, lost.1));
    let refused = "factory-runtime: expected version 0, the allocation stands at version 2\n";
    let behind = case.allocated("lost-behind", &lost_file, 0, until).await;
    assert_eq!(behind, (1, refused.into()));
    case.names_none();
}

/// An allocation that no worker answers: a first change starts it with no worker, and
/// `allocation` ends at 1 behind its 15 seconds with the line of no worker and writes nothing;
/// beside it, `allocate` at a listener that takes the connection and answers nothing ends at 3
/// with the line of no outcome inside 20 seconds, its 15 and 5 for the process's own start and
/// end, and so does `allocation`, at 1 with the line of no worker, behind a relay that hands on the
/// server's answer to the connection's first call and none to the question for the namespace; where
/// that is refused, both end with that cause and the history holds no change of that `allocate`.
/// A second change, which expects version 1, then waits beside the first, both ahead of the
/// first task, as the history shows; the worker, started last, judges both in that one task, and
/// the read-out equals the text written by hand of the second one's limits at version 2, both
/// versions taken at that task's time. Rejects an `allocation` whose read has no bound, one that
/// writes where no read-out came, a question for the namespace outside `allocation`'s 15 seconds,
/// which then ends at 45, a failed question passed over, a connection outside `allocate`'s 15, which
/// the client's own deadline of 30 seconds then bounds, a task that applies the first of its
/// changes alone, and one that applies them in another order than the history's, under which the
/// second finds version 0.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_allocation_that_no_worker_answers_writes_no_read_out() {
    let mut case = Case::allocating("unanswered-allocation").await;
    let until = Instant::now() + BOUND;
    let numbers = [("first", (2, 2, 60)), ("second", (3, 1, 30))];
    let changes = [0, 1].map(|expect| {
        let (name, held) = numbers[expect];
        let text = limits(name, held);
        let path = case.dir.write(&format!("{name}.json"), &text);
        Change {
            path: path.to_str().expect("a UTF-8 path").to_owned(),
            text,
            expect: expect as u64,
        }
    });
    let sent = within(until, send_change(&case.client, &changes[0])).await;
    assert_eq!(sent, Ok(()));
    let silent = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = silent.local_addr().expect("the listener's address");
    let at = |address: std::net::SocketAddr, args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_factory-runtime"))
            .args(args)
            .current_dir(case.dir.path())
            .env("TEMPORAL_ADDRESS", address.to_string())
            .env("TEMPORAL_NAMESPACE", &case.namespace)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("start the command at the address")
    };
    let change = ["allocate", "--file", "first.json", "--expect", "0"];
    let unheard = at(address, &change);
    let read = ["allocation", "--out", "out.json"];
    let unconfirmed = at(first_answers_alone(1, false), &read);
    let [sent, asked] = [&change[..], &read].map(|args| at(first_answers_alone(1, true), args));
    let started = Instant::now();
    let read = case.allocation("allocation", until).await;
    assert_eq!(read, (1, NO_WORKER.into()));
    assert!(!case.path("out.json").exists());
    let why = "the question for the namespace failed: The operation was cancelled";
    let unsent = format!(
        "factory-runtime: the change has no outcome: {why}; the same command again or allocation \
         settles it\n"
    );
    let unread = format!("factory-runtime: {why}\n");
    let silent = [(unheard, 3, NO_OUTCOME), (unconfirmed, 1, NO_WORKER)];
    let refused = [(sent, 3, &*unsent), (asked, 1, &*unread)];
    for (process, code, line) in silent.into_iter().chain(refused) {
        let ended = process.wait_with_output().expect("wait for the command");
        let printed = [&ended.stdout, &ended.stderr].map(|text| String::from_utf8_lossy(text));
        assert_eq!(
            (ended.status.code(), printed),
            (Some(code), ["".into(), line.into()])
        );
    }
    let took = started.elapsed();
    assert!(
        took < Duration::from_secs(20) && !case.path("out.json").exists(),
        "{took:?}"
    );

    let sent = within(until, send_change(&case.client, &changes[1])).await;
    assert_eq!(sent, Ok(()));
    case.start_worker();
    let (ahead, at) = case.first_task(until).await;
    assert_eq!(ahead, changes.map(|change| change.path));
    let written = case.read_out("allocation-behind", until).await;
    let (name, held) = numbers[1];
    let by_hand = read_out(case.dir.path(), &[at.clone(), at], name, held);
    assert_eq!(written, by_hand);
    case.names_none();
}

/// The signals that `allocate` adds to the allocation's history, as the engine holds them: one for a
/// change at the standing version, and none for a repeat, a refused change or, with the worker
/// gone, a change whose read had no answer. Rejects a command that sends ahead of its read.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_repeat_and_a_refused_change_add_no_signal_to_the_history() {
    let mut case = Case::allocating("signals-added").await;
    let until = Instant::now() + BOUND;
    for (name, held) in [("first", (2, 2, 60)), ("second", (3, 1, 30))] {
        case.dir.write(&format!("{name}.json"), &limits(name, held));
    }
    case.start_worker();
    // Each row's file, the version it expects, the status by hand and the signals it adds.
    let rows = [
        ("first", "first.json", 0, 0, 1),
        ("repeat", "first.json", 0, 0, 0),
        ("behind", "second.json", 0, 1, 0),
        ("ahead", "second.json", 7, 1, 0),
        ("standing", "second.json", 1, 0, 1),
        ("no-worker", "first.json", 2, 3, 0),
    ];
    let mut held = 0;
    let mut found = Vec::new();
    for (row, file, expect, status, _) in rows {
        if status == 3 {
            drop(case.worker.take());
        }
        let (code, _) = case.allocated(row, file, expect, until).await;
        let events = within(until, case.history(ALLOCATION_ID)).await;
        let signals = driver::count(&events, EventType::WorkflowExecutionSignaled);
        found.push((row, code, signals - held));
        held = signals;
    }
    let by_hand = rows.map(|(row, _, _, status, added)| (row, status, added));
    assert_eq!(found, by_hand);
}

/// `record` where the server took the connection and answered the question for the namespace by
/// another status than a not-found ends at 3 with the line of that answer; in that namespace,
/// which the server does not hold, it ends at 1 with the line that says so. Neither prints a
/// record or writes an entry at or beside `--out`. Rejects a failed question reported at 1, which
/// a script reads as the engine's end of the update or as no update of the id, and a namespace
/// that the server does not hold read at 3, which the same command again never settles.
#[test]
#[ignore = "needs the stack that ./check.sh starts"]
fn a_record_with_no_answer_for_its_namespace_ends_at_3_and_writes_nothing() {
    let dir = TempDir::new();
    let namespace = support::namespace("unconfirmed-record");
    let (relay, server) = (first_answers_alone(1, true).to_string(), address());
    let failed = format!(
        "factory-runtime: the server at {relay} did not confirm the namespace {namespace}: The \
         operation was cancelled\n"
    );
    let missing = format!(
        "factory-runtime: the server at {server} holds no namespace {namespace}, and the runtime \
         creates none: register the namespace on the server, or name one it holds in \
         TEMPORAL_NAMESPACE\n"
    );
    for (at, status, line) in [(relay, 3, failed), (server, 1, missing)] {
        let ended = Command::new(env!("CARGO_BIN_EXE_factory-runtime"))
            .args(["record", "--request", "an-id", "--out", "record.json"])
            .current_dir(dir.path())
            .env("TEMPORAL_ADDRESS", at)
            .env("TEMPORAL_NAMESPACE", &namespace)
            .output()
            .expect("run the binary");
        let printed = [ended.stdout, ended.stderr].map(|text| String::from_utf8(text).unwrap());
        assert_eq!(
            (ended.status.code(), printed),
            (Some(status), ["".into(), line])
        );
    }
    let left = fs::read_dir(dir.path()).expect("read the directory");
    assert_eq!(left.count(), 0, "an entry stands beside --out");
}

/// An allocation that ended. With the worker at work on a duty that `request` started, and no
/// change sent, `allocation` ends at 1 with no allocation standing; the first change starts the
/// allocation, whose history opens with that change's signal on a queue other than the duties'.
/// Four inputs then reach it from a client other than `allocate`, the last three holding a change
/// of the present form that expects version 1 with other limits: a payload that is no JSON, that
/// change with a further field, that change in a payload of another encoding, and two of it in one
/// input; a cancel request follows them. None changes anything and none fails a task, so the first
/// file's change that expects
/// version 1 ends at 0 at version 2. Behind the allocation's end from outside, by a termination,
/// `allocate` that expects version 0 and one that expects version 2 each end at 1 with the line of
/// an ended allocation, and `allocation` ends at 1 with that line and writes nothing. Rejects an
/// allocation started by the worker or by `request`, one started on the duties' queue, whatever
/// build the two-build stage hands, a signal whose payload fails the task, a change read from an
/// object with a further field, from a payload of any encoding or from the first of several, a wait
/// that a cancel request ends, a first change that starts a new
/// allocation behind an ended one while the engine keeps the closed run, and an ended allocation
/// read as no allocation or as no outcome.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_ended_allocation_refuses_each_change_and_its_read_out() {
    let id = "ended-allocation";
    let case = Case::new(Some(&request(id, 20, 120)), None).await;
    let until = Instant::now() + BOUND;
    let file = case.dir.write("limits.json", &limits("first", (2, 2, 60)));
    let _duty = case.request();
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    let none = "factory-runtime: no allocation stands\n";
    assert_eq!(
        case.allocation("allocation-ahead", until).await,
        (1, none.into())
    );

    let first = case.allocated("first", "limits.json", 0, until).await;
    assert_eq!(first, (0, "allocation: version 1\n".into()));
    let events = within(until, case.history(ALLOCATION_ID)).await;
    let opened: Vec<EventType> = events
        .iter()
        .take(2)
        .map(HistoryEvent::event_type)
        .collect();
    let started = [
        EventType::WorkflowExecutionStarted,
        EventType::WorkflowExecutionSignaled,
    ];
    assert_eq!(
        opened, started,
        "the allocation's run opened with no change"
    );
    assert_eq!(signalled(&events[1]).as_deref(), file.to_str());
    let queue = match &events[0].attributes {
        Some(Attributes::WorkflowExecutionStartedEventAttributes(run)) => run.task_queue.as_ref(),
        _ => None,
    };
    let queue = &queue.expect("the run's task queue").name;
    assert_ne!(queue, TASK_QUEUE, "the run stands on the duties' queue");

    let handle = case.client.get_workflow_handle::<Allocation>(ALLOCATION_ID);
    let payload = |encoding: &str, data: String| Payload {
        metadata: [("encoding".to_owned(), encoding.as_bytes().to_vec())].into(),
        data: data.into_bytes(),
        ..Default::default()
    };
    let other = serde_json::json!({
        "path": file.to_str(), "text": limits("other", (3, 1, 30)), "expect": 1
    });
    let mut further = other.clone();
    further["note"] = "a further field".into();
    let unread = [
        vec![payload("json/plain", "no change".into())],
        vec![payload("json/plain", further.to_string())],
        vec![payload("binary/plain", other.to_string())],
        vec![payload("json/plain", other.to_string()); 2],
    ];
    for payloads in unread {
        let options = WorkflowSignalOptions::default();
        let signal = handle.signal(Allocation::change, RawValue::new(payloads), options);
        within(until, signal).await.expect("send the payload");
    }
    let cancel = handle.cancel(WorkflowCancelOptions::builder().build());
    within(until, cancel)
        .await
        .expect("send the cancel request");
    let second = case.allocated("second", "limits.json", 1, until).await;
    assert_eq!(second, (0, "allocation: version 2\n".into()));
    let failed = |e: &HistoryEvent| e.event_type() == EventType::WorkflowTaskFailed;
    let events = within(until, case.history(ALLOCATION_ID)).await;
    assert!(!events.iter().any(failed), "a task failed");

    let reason = "the case ends the allocation from outside";
    let options = WorkflowTerminateOptions::builder().reason(reason).build();
    let terminate = handle.terminate(options);
    within(until, terminate)
        .await
        .expect("terminate the allocation");
    let ended = "factory-runtime: the allocation of this namespace has ended\n";
    for expect in [0, 2] {
        let log = format!("ended-{expect}");
        let refused = case.allocated(&log, "limits.json", expect, until).await;
        assert_eq!(refused, (1, ended.into()));
    }
    assert_eq!(
        case.allocation("allocation-ended", until).await,
        (1, ended.into())
    );
    assert!(!case.path("out.json").exists());
    case.names_none();
}

/// A read of the allocation leaves a worker of an earlier build at work. The head's worker takes
/// a first change and stops at its TERM. A worker of the earlier build that `./check.sh` hands,
/// one that takes no task of the allocation, then polls the namespace alone and lays the owner's
/// instruction of one request, the case's control. The head's `allocation` then ends at 1 with
/// the line of no worker, and a change that expects version 1, sent a second behind that read,
/// which leaves that read with no change ahead of it, at 3 with the line of no outcome;
/// behind them the earlier worker lays the owner's instruction of a second request inside 20
/// seconds, and ends inside 20 seconds of its TERM. With no earlier build handed, and with one
/// that gives the read-out, the case says so in one line and holds nothing more. Rejects an
/// allocation on the duties' task queue whose read stops a worker that holds none, which then
/// serves no further duty of the namespace and outlives its TERM.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_read_of_the_allocation_leaves_an_earlier_build_s_worker_at_work() {
    let Some(earlier) = std::env::var_os(EARLIER).map(PathBuf::from) else {
        println!("no earlier build was handed in {EARLIER}: the case holds nothing");
        return;
    };
    let id = "earlier-worker-read";
    let mut case = Case::without_worker(Some(&request(id, 300, 600)), None).await;
    let until = Instant::now() + BOUND;
    case.dir
        .write("limits.json", &limits("earlier", (2, 2, 60)));
    case.start_worker();
    let first = case.allocated("first", "limits.json", 0, until).await;
    assert_eq!(first, (0, "allocation: version 1\n".into()));
    let mut head = case.worker.take().expect("the head's worker");
    head.terminate();
    assert!(head.wait(until).await.success(), "the head's worker");

    let start = |name: &str, args: &[&str]| {
        Process::start(&earlier, name, case.dir.path(), &case.namespace, args)
    };
    let serve = [
        "worker",
        "--apply",
        "sh apply.sh",
        "--verify",
        "sh verify.sh",
    ];
    let mut worker = start("earlier-worker", &serve);
    let _control = start("request-control", &["request", "request.json"]);
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;

    let mut read = case.start("read", &["allocation", "--out", "out.json"]);
    tokio::time::sleep(Duration::from_secs(1)).await;
    let mut second = case.allocate("second", "limits.json", 1);
    let read = case.printed("read", read.wait(until).await);
    if read.0 == 0 {
        println!("the earlier build gives the allocation's read-out: the case holds nothing more");
        return;
    }
    assert_eq!(read, (1, NO_WORKER.into()));
    let second = case.printed("second", second.wait(until).await);
    assert_eq!(second, (3, NO_OUTCOME.into()));

    let behind = format!("{id}-behind");
    let text = request(&behind, 300, 600).replace("result.json", "behind.json");
    case.dir.write("behind-request.json", &text);
    let _behind = start("request-behind", &["request", "behind-request.json"]);
    let laid = case.path(&format!("assignments/ada/{behind}.md"));
    let soon = Instant::now() + Duration::from_secs(20);
    while !laid.is_file() {
        assert!(
            Instant::now() < soon,
            "behind a read of the allocation, which ended with {read:?}, the earlier build's \
             worker laid no instruction of a further request in 20 seconds"
        );
        tokio::time::sleep(POLL).await;
    }
    worker.terminate();
    let soon = Instant::now() + Duration::from_secs(20);
    worker.wait(soon).await;
}

/// Starts on `queue` a workflow that no worker holds, whose first task, ahead of which the engine
/// asks no run a query, the client completes itself while no worker of `queue` polls, and returns
/// the id of its run and the query of it, which fails the run of the worker that takes it, each
/// time it is sent; the task that sends one is returned, and its abort takes back a query that no
/// worker took.
pub(super) async fn unheld(
    case: &Case,
    queue: &str,
) -> (String, impl Fn() -> tokio::task::JoinHandle<()> + use<>) {
    let options = WorkflowStartOptions::new(queue, format!("unheld-{queue}")).build();
    let kind = UntypedWorkflow::new("held-by-no-worker");
    let run = case.client.start_workflow(kind, RawValue::empty(), options);
    let run = std::sync::Arc::new(run.await.expect("start the workflow"));
    complete_first_task(case, queue).await;
    let id = run.run_id().expect("the engine's id of the run").to_owned();
    let read = move || {
        let (run, query) = (run.clone(), UntypedQuery::new("state"));
        let options = WorkflowQueryOptions::default();
        tokio::spawn(async move { drop(run.query(query, RawValue::empty(), options).await) })
    };
    (id, read)
}

/// Completes the first task that stands on `queue` by a client of the case's own, with no command,
/// while no worker of `queue` polls.
pub(super) async fn complete_first_task(case: &Case, queue: &str) {
    let mut poll = service::PollWorkflowTaskQueueRequest::default();
    poll.namespace.clone_from(&case.namespace);
    poll.task_queue.get_or_insert_default().name = queue.to_owned();
    let mut client = case.client.clone();
    let task = client.poll_workflow_task_queue(tonic::Request::new(poll));
    let mut done = service::RespondWorkflowTaskCompletedRequest::default();
    done.namespace.clone_from(&case.namespace);
    done.task_token = task.await.expect("the first task").into_inner().task_token;
    let done = client.respond_workflow_task_completed(tonic::Request::new(done));
    done.await.expect("complete the first task");
}

/// What the worker's line says of its run that the query of the run `run` of [`unheld`] failed,
/// by hand from the contract's part 6, with the library's word behind it.
pub(super) fn unserved(run: &str) -> String {
    format!(
        "a read reached run {run}, whose workflow this build cannot create; a worker of the build \
         that started that run serves it, and the engine names the run's workflow and type: \
         workflow activation processing failed"
    )
}

/// Fails the run of the worker of `queue`, started here, by the query of [`unheld`], whose run's
/// id it returns.
async fn fail_the_run(case: &mut Case, queue: &str) -> String {
    let (run, read) = unheld(case, queue).await;
    case.start_worker();
    read();
    run
}

/// A failed run of each of the process's two workers. The allocation's is said inside 10 seconds, and
/// a TERM then ends the process at 0, which its last line says; the duties' ends it by itself inside
/// 20 seconds, at 1 with one line. Each line names the run whose query failed it, by the id that the
/// engine gave at that run's start. Rejects a worker that awaits the library's own end behind a
/// failed run, which says nothing and outlives its TERM, a duties' end that leaves the allocation's
/// worker to serve, and a line with the library's message alone.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_failed_run_of_either_worker_ends_with_its_line() {
    let mut case = Case::allocating("failed-run").await;
    let until = Instant::now() + BOUND;
    let run = within(until, fail_the_run(&mut case, ALLOCATION_QUEUE)).await;
    let line = format!(
        "factory-runtime: the worker serves the allocation no longer, and its duties on: {}; a \
         worker started anew serves both\n",
        unserved(&run)
    );
    let soon = Instant::now() + Duration::from_secs(10);
    while !case.log("worker").contains(&line) {
        assert!(Instant::now() < soon, "{}", case.log("worker"));
        tokio::time::sleep(POLL).await;
    }
    let mut worker = case.worker.take().expect("the worker");
    worker.terminate();
    assert_eq!(worker.wait(until).await.code(), Some(0));
    let ended = line + STOPS_IDLE + HAS_ENDED;
    assert!(
        case.log("worker").ends_with(&ended),
        "{}",
        case.log("worker")
    );

    let run = within(until, fail_the_run(&mut case, TASK_QUEUE)).await;
    let mut worker = case.worker.take().expect("the worker");
    let ended = worker.wait(Instant::now() + Duration::from_secs(20)).await;
    let line = format!(
        "{UNHELD}factory-runtime: the worker stopped: {}\n",
        unserved(&run)
    );
    assert_eq!(ended.code(), Some(1));
    assert!(
        case.log("worker").ends_with(&line),
        "{}",
        case.log("worker")
    );
}

/// Behind a failed run of the allocation's worker, which serves its duties on, a worker started
/// anew beside it serves the allocation: it takes a change that expects version 0 and each of
/// four reads behind it, every command at status 0 inside the case's bound. Rejects a worker that
/// is not asked for its shutdown behind its failed run: its polls of the allocation's queue stand
/// on, and a task that one of them takes waits out its bound with nobody to run it.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_started_behind_a_failed_run_of_the_allocation_takes_each_task_of_it() {
    let mut case = Case::allocating("failed-run-beside").await;
    let until = Instant::now() + BOUND;
    let run = within(until, fail_the_run(&mut case, ALLOCATION_QUEUE)).await;
    while !case.log("worker").contains(&unserved(&run)) {
        assert!(Instant::now() < until, "{}", case.log("worker"));
        tokio::time::sleep(POLL).await;
    }
    let anew = ["worker", "--verify", "sh verify.sh", "--apply", "sh true"];
    let _second = case.start("second-worker", &anew);
    while !case.log("second-worker").ends_with('\n') {
        assert!(Instant::now() < until, "the second worker said no line");
        tokio::time::sleep(POLL).await;
    }
    case.dir.write("limits.json", &limits("beside", (2, 2, 60)));
    let first = case.allocated("first", "limits.json", 0, until).await;
    assert_eq!(first, (0, "allocation: version 1\n".into()));
    for n in 0..4 {
        let (status, printed) = case.allocation(&format!("read-{n}"), until).await;
        assert_eq!(status, 0, "read {n}: {printed}");
    }
}
