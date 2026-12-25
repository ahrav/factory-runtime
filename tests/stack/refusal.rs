//! The refusal at the target on the stack (the parent specification's D4): a former holder's late
//! action behind a transfer, expired authority behind the deadline's handoff, an install
//! refused under the present version, and an install that fails to its attempts' end. Each
//! expectation comes from D4 and from what a case reads at the target, in the version the target
//! stores, in the evidence files and in the record.

use super::record::read_out;
use super::*;
use factory_runtime::update::{applier_instruction, run, RunError};
use serde_json::Value;

/// The case's one made delay: a made applier that waits this long ahead of its write under
/// version 1, then runs the shipped applier; under another version it runs it at once.
const LATE_APPLIER: &str = "#!/bin/sh
[ \"$(sed -n 's/^- authority: //p' \"$1\")\" != 1 ] || sleep 4
exec sh apply.sh \"$@\"
";

impl Case {
    /// The version the target stores for the request `id`, in the example applier's file.
    pub(super) fn stored(&self, id: &str) -> Option<String> {
        fs::read_to_string(self.path(&format!("dashboard/{id}.authority"))).ok()
    }
}

/// The actions of a read-out as `(kind, version, outcome)`.
pub(super) fn actions(out: &Value) -> Vec<(&str, u64, &str)> {
    fn text<'a>(entry: &'a Value, name: &str) -> &'a str {
        entry[name].as_str().expect("a string")
    }
    let entries = out["actions"].as_array().map_or(&[][..], Vec::as_slice);
    (entries.iter())
        .map(|a| {
            let version = a["version"].as_u64().expect("a version");
            (text(a, "kind"), version, text(a, "outcome"))
        })
        .collect()
}

/// When the file `path` was last written.
fn written_at(path: &Path) -> SystemTime {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .expect("a file's time")
}

/// Group 4, a former holder's late action: the owner's answer under version 1 starts an
/// application that waits 4 seconds ahead of its write, and meanwhile `transfer` moves the duty
/// to `kai`. The record holds the late attempt `unknown` at once; `kai`'s instruction stands
/// only behind the install's return, with the target holding version 2; the late attempt is
/// refused at the target, with its evidence in its own attempt directory, leaves the dashboard
/// as it was, and stays `unknown` behind its end; behind the install's return the target is
/// read ahead of any application under version 2, and finds the change absent; `kai`'s answer
/// completes the update with the change once and one result. Rejects a version the target
/// learns from the successor's first action, which admits the late write, a late completion
/// that is counted, and an application behind the late attempt with no read.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_former_holders_late_action_is_refused_at_the_target() {
    let id = "late-action";
    let case = Case::new(Some(&request(id, 30, 40)), Some(LATE_APPLIER)).await;
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.instruction(id, "ada", until).await;
    case.answer_as(id, "ada", 1, until).await;
    let late = format!("runs/{id}/apply/attempt-1");
    case.wait_for(&format!("{late}/instruction.md"), until)
        .await;
    let status = case.transfer(id, "kai", 1).wait(until).await;
    assert!(
        status.success(),
        "transfer ended with {status}: {}",
        case.said("kai")
    );

    let instruction = case.instruction(id, "kai", until).await;
    assert!(instruction.contains("- authority: 2\n"), "{instruction}");
    assert_eq!(
        case.stored(id).as_deref(),
        Some("2\n"),
        "kai's instruction stood first"
    );
    let kai = |out: &Value| {
        let mut laid = out["instructions"].as_array().into_iter().flatten();
        laid.find(|instruction| instruction["to"] == "kai").cloned()
    };
    let held = read_out(&case, id, |out| kai(out).is_some(), until).await;
    assert_eq!(held["state"], "held");
    assert!(held["versions"][1]["installed_at"].is_string(), "{held}");
    let taken = [("apply", 1, "unknown"), ("install", 2, "completed")];
    assert!(actions(&held).starts_with(&taken), "{held}");
    let install = held["actions"][1]["evidence"]
        .as_str()
        .expect("the install's evidence");
    let laid = case.path(&format!("assignments/kai/{id}.md"));
    assert!(
        written_at(&laid) >= written_at(Path::new(install)),
        "laid ahead of the install"
    );

    // The late attempt's end stands in the history once its process has ended, its evidence
    // whole: the read behind the install fails first, finding the change absent, and the late
    // attempt's refusal second.
    case.reached(id, EventType::ActivityTaskFailed, 2, until)
        .await;
    let evidence = fs::read_to_string(case.path(&format!("{late}/evidence.md"))).unwrap();
    for item in ["- stated: 1\n", "- stored: 2\n"] {
        assert!(evidence.contains(item), "{evidence}");
    }
    assert_eq!(
        case.dashboard(),
        DASHBOARD,
        "the late action changed the target"
    );

    case.answer_as(id, "kai", 2, until).await;
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("kai"));
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let read = ("verify", 2, "failed");
    let completed = [read, ("apply", 2, "completed"), ("verify", 2, "completed")];
    assert_eq!(
        actions(&closed),
        [&taken[..], &completed].concat(),
        "the late end counted, or no read came ahead of the application"
    );
    assert_eq!(closed["actions"][0]["found"], "absent", "{closed}");
    assert!(case
        .path(&format!("runs/{id}/apply/attempt-2/evidence.md"))
        .is_file());
}

/// Group 5, expired authority, a step of the case of the stopped lead behind the deadline's
/// handoff, once the successor's instruction stands: the target stores version 2 for the
/// request `id`, and the shipped applier, run through the process runner under version 1 with no
/// workflow in the path, ends at status 3 and leaves the dashboard as it was. Rejects a handoff
/// that installs nothing.
pub(super) fn expired_authority_is_refused(case: &Case, id: &str) {
    assert_eq!(
        case.stored(id).as_deref(),
        Some("2\n"),
        "the handoff installed nothing"
    );
    let request = Request::read(&case.path("request.json")).expect("the request reads");
    let command = [PathBuf::from("sh"), case.path("apply.sh")];
    let instruction = applier_instruction(&request, 1);
    let limit = Duration::from_secs(60);
    let stage = case.path("former-holder");
    match run(&command, &instruction, &stage, limit, request.modes()) {
        Err(RunError::Failed(failure)) => assert_eq!(failure.status.code(), Some(3)),
        other => panic!("the former version's application was not refused: {other:?}"),
    }
    assert_eq!(case.dashboard(), DASHBOARD);
}

/// A refusal under the present version fails its stage at once (the parent's D4): the target
/// holds version 9 for the request ahead of its start, as no course of this runtime leaves it,
/// and `transfer` moves the duty to version 2. Its install is refused at the target, its entry
/// reads `refused`, and the update fails at its assignment well ahead of the duty's deadline,
/// with the dashboard as it was. Rejects a refusal taken for another failure, which leaves the
/// duty moving until the request's deadline.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_install_refused_under_the_present_version_fails_its_stage() {
    let id = "refused-install";
    let case = Case::new(Some(&request(id, 20, 30)), None).await;
    case.dir.write(&format!("dashboard/{id}.authority"), "9\n");
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;
    let accepted = case.accepted(id, until).await;

    case.instruction(id, "ada", until).await;
    let status = case.transfer(id, "kai", 1).wait(until).await;
    assert!(status.success(), "transfer ended with {status}");
    let status = request.wait(until).await;
    assert!(!status.success(), "request ended with {status}");
    assert_eq!(case.result(id).outcome, Outcome::Failed(Stage::Assignment));
    assert!(
        case.written() < accepted + duty,
        "the refusal waited for a deadline"
    );
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    assert_eq!(actions(&closed), [("install", 2, "refused")]);
    let again = case.path(&format!("runs/{id}/install/attempt-2"));
    assert!(!again.exists(), "the refused install was tried again");
    assert_eq!(case.dashboard(), DASHBOARD);
    assert_eq!(case.stored(id).as_deref(), Some("9\n"));
}

/// A made applier that ends at status 1 with no evidence; the case below runs it for an install
/// alone.
const FAILING_APPLIER: &str = "#!/bin/sh
exit 1
";

/// An install that fails to its attempts' end fails the update at the original deadline (the
/// parent's D4): `transfer` moves the duty to the successor, so that the duty's deadline hands
/// nothing on, and the install of version 2 fails at each attempt. Each of its 3 entries, one an
/// attempt (D5), ends `failed` and the version states no return of its install; no instruction
/// is laid for the successor and
/// the target stores nothing; and the update fails at its assignment no earlier than the
/// request's deadline, with the dashboard as it was. Rejects a driver or a record that takes a
/// failed install as returned, which lays the successor's instruction over a target that never
/// took the version, and one that fails the update where the install ends.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_install_that_fails_to_its_attempts_end_fails_the_update_at_the_original_deadline() {
    let id = "failed-install";
    let case = Case::new(Some(&request(id, 6, 12)), Some(FAILING_APPLIER)).await;
    let (duty, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline + duty;
    let accepted = case.accepted(id, until).await;

    case.instruction(id, "ada", until).await;
    let status = case.transfer(id, "lin", 1).wait(until).await;
    assert!(status.success(), "transfer ended with {status}");
    let status = request.wait(until).await;
    assert!(!status.success(), "request ended with {status}");
    assert_eq!(case.result(id).outcome, Outcome::Failed(Stage::Assignment));
    assert!(
        case.replied(id).await >= accepted + deadline,
        "the update failed ahead of the request's deadline"
    );
    assert_eq!(
        case.assignments(),
        [format!("ada/{id}.md")],
        "an instruction was laid under a version the target never took"
    );
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    assert_eq!(actions(&closed), [("install", 2, "failed"); 3]);
    assert!(closed["versions"][1]["installed_at"].is_null(), "{closed}");
    assert_eq!(case.dashboard(), DASHBOARD);
    assert_eq!(case.stored(id), None);
    // The worker says each failed install in one line, as an install and by the number of its
    // attempt's directory (issue #156), written by hand. Rejects an install told as an
    // application, whose directory holds no such attempt, and one numbered by the engine's
    // attempt, which is 1 for all three.
    let runs = case.path(&format!("runs/{id}/install"));
    let lines = (1..=3).map(|n| {
        format!(
            "factory-runtime: request {id}: install failed at attempt {n}: the process ended with \
             exit status: 1 and wrote no evidence; its output stands in {}/attempt-{n}/output.log\n",
            runs.display()
        )
    });
    let said = serves(&case) + &lines.collect::<String>();
    assert_eq!(case.worker_log(4, until).await, said);
}

/// A made applier that fails every run while the file `target-away` stands beside the request,
/// with no evidence, and is the shipped applier once it is gone.
const AWAY_APPLIER: &str = "#!/bin/sh
[ ! -e target-away ] || exit 1
exec sh apply.sh \"$@\"
";

/// The way on behind spent installs: where the duty is `moving` and all three installs of the
/// standing version have ended without success, a transfer to the holder that stands, under the
/// standing version as its `--expect`, takes the next version for that holder and starts its
/// install. `transfer` moves the duty to kai while the target is away, so the three installs of
/// version 2 fail and the duty stays `moving` with kai as its holder; the target comes back, and
/// nothing starts again by itself. The same holder is then named again under `--expect 2`: the
/// case expects status 0, version 3 in kai's name by a transfer with its install returned, kai's
/// instruction under version 3 and no instruction for a third name, and the update completed
/// behind kai's answer. Rejects a record that refuses the holder that stands over spent installs
/// as holding the duty already, which leaves an operator a third name, two versions and that
/// name's instruction for the time between.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_transfer_to_the_standing_holder_behind_spent_installs_takes_the_next_version() {
    let id = "spent-installs";
    let mut case = Case::without_worker(Some(&request(id, 60, 120)), Some(AWAY_APPLIER)).await;
    case.dir.write("target-away", "");
    case.start_worker();
    let (_, deadline) = case.deadlines();
    let (mut request, started, _) = case.request();
    let until = started + deadline;

    case.instruction(id, "ada", until).await;
    let status = case.transfer(id, "kai", 1).wait(until).await;
    assert!(status.success(), "transfer ended with {status}");
    let spent = |out: &Value| actions(out) == [("install", 2, "failed"); 3];
    let moving = read_out(&case, id, spent, until).await;
    assert_eq!(moving["state"], "moving", "{moving}");
    assert_eq!(moving["holder"], "kai", "{moving}");

    // The target comes back, and the operator names the holder that stands once more.
    fs::remove_file(case.path("target-away")).expect("remove the mark");
    let status = case.transfer(id, "kai", 2).wait(until).await;
    assert!(
        status.success(),
        "the transfer to the holder that stands ended with {status}: {}",
        case.said("kai")
    );
    let text = case.instruction(id, "kai", until).await;
    assert!(text.contains("\n- authority: 3\n"), "{text}");
    case.answer_as(id, "kai", 3, until).await;
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");

    let result = case.result(id);
    assert_eq!(result.outcome, Outcome::Completed);
    assert_eq!(result.answered_by.as_deref(), Some("kai"));
    assert_eq!(
        case.assignments(),
        [format!("ada/{id}.md"), format!("kai/{id}.md")]
    );
    let closed = read_out(&case, id, |out| out["state"] == "closed", until).await;
    let versions = closed["versions"].as_array().expect("the versions");
    let third = &versions[2];
    assert_eq!(third["holder"], "kai", "{closed}");
    assert_eq!(third["cause"], "transfer", "{closed}");
    assert!(!third["installed_at"].is_null(), "{closed}");
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
}

/// How many transfers the update `id` took in: a refusal at its door leaves no event.
async fn taken_in(case: &Case, id: &str) -> usize {
    let accepted = EventType::WorkflowExecutionUpdateAccepted;
    let events = case.history(id).await;
    events.iter().filter(|e| e.event_type() == accepted).count()
}

/// The last line that the transfers to `name` wrote on standard output, or else on standard error.
fn last(case: &Case, status: ExitStatus, name: &str) -> String {
    let log = match status.success() {
        true => case.out(&format!("transfer-{name}")),
        false => case.log(&format!("transfer-{name}")),
    };
    log.lines().last().unwrap_or_default().to_owned()
}

/// Waits until the three installs of version 2 have failed and brings the target back.
async fn spent(case: &Case, id: &str, until: Instant) {
    let spent = |out: &Value| actions(out) == [("install", 2, "failed"); 3];
    read_out(case, id, spent, until).await;
    fs::remove_file(case.path("target-away")).expect("remove the mark");
}

/// Holds the transfer of `id` to `name` that ended with `status` to version 3, taken, behind `mark`.
fn takes(case: &Case, id: &str, name: &str, status: ExitStatus, mark: &str) {
    let line = last(case, status, name);
    let taken = format!("request {id}: {mark}version 3");
    assert!(status.success() && line.starts_with(&taken), "{line}");
}

/// Runs the transfer of `id` to `name` that expects version 2 once more, behind the one that took
/// version 3: it ends at 0 with the first outcome's line, and the update completes under its one
/// request id with one install of version 3.
async fn taken_once(case: &Case, id: &str, name: &str, mut request: Process, until: Instant) {
    let status = case.transfer(id, name, 2).wait(until).await;
    takes(case, id, name, status, "replayed: ");
    case.answer_as(id, name, 3, until).await;
    let status = request.wait(until).await;
    assert!(status.success(), "request ended with {status}");
    let result = case.result(id);
    assert_eq!(
        (result.outcome, result.answered_by.as_deref()),
        (Outcome::Completed, Some(name))
    );
    let closed = read_out(case, id, |out| out["state"] == "closed", until).await;
    let installs = actions(&closed);
    let third = installs
        .iter()
        .filter(|(kind, version, _)| (*kind, *version) == ("install", 3));
    assert_eq!(third.count(), 1, "{closed}");
    assert_eq!(
        closed["versions"].as_array().map(Vec::len),
        Some(3),
        "{closed}"
    );
    assert_eq!(case.dashboard(), format!("{DASHBOARD}{}\n", line(id)));
}

/// The same command ahead of the third install's end and behind it (issue 220): while the installs of
/// version 2 fail one behind the other, `transfer --to kai --expect 2` ends at status 1, says that kai
/// holds the duty and leaves no event of an update; once they are spent it takes version 3, and once
/// more it gives that outcome back ([`taken_once`]). Rejects a rule that takes the transfer over one
/// failed install, a refusal at the door that spends the transfer's id, and a repeat that takes a
/// further version.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn the_same_transfer_ahead_of_the_third_installs_end_leaves_no_event_and_is_taken_behind_it()
{
    let id = "spent-same";
    let mut case = Case::without_worker(Some(&request(id, 60, 120)), Some(AWAY_APPLIER)).await;
    case.dir.write("target-away", "");
    case.start_worker();
    let (_, deadline) = case.deadlines();
    let (request, started, _) = case.request();
    let until = started + deadline;
    case.instruction(id, "ada", until).await;
    let status = case.transfer(id, "kai", 1).wait(until).await;
    assert!(status.success(), "transfer ended with {status}");

    let status = case.transfer(id, "kai", 2).wait(until).await;
    let same = format!(
        "factory-runtime: request {id}: same: kai holds the duty at version 2; nothing is to do"
    );
    assert_eq!((status.code(), last(&case, status, "kai")), (Some(1), same));
    assert_eq!(
        taken_in(&case, id).await,
        1,
        "the refusal at the door left an event"
    );
    spent(&case, id, until).await;
    let status = case.transfer(id, "kai", 2).wait(until).await;
    takes(&case, id, "kai", status, "");
    taken_once(&case, id, "kai", request, until).await;
    assert_eq!(taken_in(&case, id).await, 2);
}

/// The corner of the command (issue 220): a transfer to the successor that expects the version the
/// duty's deadline takes is judged in the handoff's own task, so its refusal stays the outcome of its
/// id. The same command, once that version's installs are spent, says that it sends the transfer
/// again, takes version 3 under its further id, and once more gives that outcome back
/// ([`taken_once`]). Rejects a command that ends at the kept refusal for good, and one that sends a
/// third time.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_transfer_refused_in_the_handoffs_task_is_taken_once_its_installs_are_spent() {
    let id = "spent-handoff";
    let mut case = Case::without_worker(Some(&request(id, 2, 60)), Some(AWAY_APPLIER)).await;
    case.dir.write("target-away", "");
    let (duty, deadline) = case.deadlines();
    let (request, started, _) = case.request();
    let until = started + deadline;
    // The first task stands behind the duty's deadline and holds the transfer.
    case.sleep_behind_start(id, duty + Duration::from_secs(1), until)
        .await;
    let mut lin = case.transfer(id, "lin", 2);
    tokio::time::sleep(super::transfer::AHEAD).await;
    case.start_worker();
    let status = lin.wait(until).await;
    let kept = format!(
        "factory-runtime: request {id}: same: refused at version 2: lin holds the duty at version 2; \
         nothing is to do"
    );
    assert_eq!((status.code(), last(&case, status, "lin")), (Some(1), kept));
    assert_eq!(
        taken_in(&case, id).await,
        1,
        "the refusal is no update's outcome"
    );
    spent(&case, id, until).await;
    let status = case.transfer(id, "lin", 2).wait(until).await;
    takes(&case, id, "lin", status, "");
    assert_eq!(
        case.log("transfer-lin").lines().last(),
        Some(&*sent_again(id, "lin"))
    );
    taken_once(&case, id, "lin", request, until).await;
    assert_eq!(taken_in(&case, id).await, 2);
}

/// The notice of a transfer of `id` to `name` that is sent again over version 2's spent installs.
fn sent_again(id: &str, name: &str) -> String {
    format!(
        "factory-runtime: request {id}: {name} holds the duty at version 2, whose installs failed; \
         the transfer is sent again, once, for the version behind it"
    )
}

/// A relay to the stack's server for one command, which hands both ways on whole but for the
/// command's calls behind its first ones: it holds each of those until it is let go, one by one.
struct Held {
    address: std::net::SocketAddr,
    /// The command's calls that came to the relay, the held one among them.
    calls: std::sync::Arc<std::sync::atomic::AtomicU32>,
    /// Each message lets one held call go.
    go: std::sync::mpsc::Sender<()>,
}

impl Held {
    /// The relay that holds each call behind the first `free` ones.
    fn behind(free: u32) -> Self {
        use std::io::{copy, Read, Write};
        use std::sync::atomic::Ordering::SeqCst;
        let server =
            factory_runtime::connection::Target::from_env().expect("the server's variables");
        let relay = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
        let address = relay.local_addr().expect("the relay's address");
        let (go, gone) = std::sync::mpsc::channel();
        let calls = std::sync::Arc::<std::sync::atomic::AtomicU32>::default();
        let seen = calls.clone();
        std::thread::spawn(move || {
            let (mut client, _) = relay.accept().expect("the command's connection");
            let mut server = std::net::TcpStream::connect(server.address).expect("the server");
            let ends = (server.try_clone(), client.try_clone());
            let (mut from, mut to) = (ends.0.expect("the server"), ends.1.expect("the client"));
            std::thread::spawn(move || copy(&mut from, &mut to));
            // The preface of HTTP/2, then frames: 3 bytes of the length, the type and the flags, 4
            // of the stream, and the body. A call opens the next odd stream by its headers, type 1.
            let mut preface = [0; 24];
            client.read_exact(&mut preface).expect("the preface");
            server.write_all(&preface).expect("hand the preface on");
            let mut head = [0; 9];
            while client.read_exact(&mut head).is_ok() {
                let mut frame = head.to_vec();
                let body = u32::from_be_bytes([0, head[0], head[1], head[2]]);
                let _ = (&mut client).take(body.into()).read_to_end(&mut frame);
                let stream = u32::from_be_bytes([head[5], head[6], head[7], head[8]]);
                let call = stream.div_ceil(2);
                if head[3] == 1 && call > seen.load(SeqCst) {
                    seen.store(call, SeqCst);
                    if call > free {
                        let _ = gone.recv();
                    }
                }
                if server.write_all(&frame).is_err() {
                    return;
                }
            }
        });
        Self { address, calls, go }
    }

    /// Starts the transfer of `id` to `name` that expects version 2, by the relay.
    fn transfer(&self, case: &mut Case, id: &str, name: &str) -> Process {
        case.server = Some(self.address.to_string());
        let sent = case.transfer(id, name, 2);
        case.server = None;
        sent
    }

    fn calls(&self) -> u32 {
        self.calls.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Waits until the relay holds the call behind its first `free` ones.
    async fn holds(&self, free: u32, until: Instant) {
        while self.calls() <= free {
            assert!(Instant::now() < until, "{} calls came", self.calls());
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

/// The door's refusal over installs that are spent by the command's read behind it (issue 220): a
/// relay holds that read, the fourth call of the command behind the two of its connection and its
/// transfer, until the third install has failed. The refusal left no outcome under the transfer's id,
/// so the second sending goes under that id again and takes version 3, by five calls in all, and the
/// same command again gives that outcome back ([`taken_once`]). Rejects a second sending under the
/// further id, behind which the same command again reads `stale`, "expected version 2, the duty
/// stands at version 3", of a transfer that was taken.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_transfer_refused_at_the_door_is_sent_again_under_its_own_id_over_spent_installs() {
    let id = "spent-door";
    let mut case = Case::without_worker(Some(&request(id, 60, 120)), Some(AWAY_APPLIER)).await;
    case.dir.write("target-away", "");
    case.start_worker();
    let (_, deadline) = case.deadlines();
    let (request, started, _) = case.request();
    let until = started + deadline;
    case.instruction(id, "ada", until).await;
    let status = case.transfer(id, "kai", 1).wait(until).await;
    assert!(status.success(), "transfer ended with {status}");

    let held = Held::behind(3);
    let mut kai = held.transfer(&mut case, id, "kai");
    held.holds(3, until).await;
    assert_eq!(
        taken_in(&case, id).await,
        1,
        "the refusal at the door left an event"
    );
    spent(&case, id, until).await;
    held.go.send(()).expect("let the read go");
    held.go.send(()).expect("let the second sending go");
    let status = kai.wait(until).await;
    takes(&case, id, "kai", status, "");
    assert_eq!(
        case.log("transfer-kai").lines().last(),
        Some(&*sent_again(id, "kai"))
    );
    assert_eq!(held.calls(), 5);
    taken_once(&case, id, "kai", request, until).await;
    assert_eq!(taken_in(&case, id).await, 2);
}

/// Holds the second sending of the transfer `sent` of `id` to `name` at the relay, which has said that
/// it sends again, while a transfer to rue takes version 3, and lets it go: the door refuses it, the
/// command ends at status 1 by that refusal as its fifth call and its last, and it leaves no event.
async fn overtaken(
    case: &Case,
    held: &Held,
    id: &str,
    name: &str,
    mut sent: Process,
    until: Instant,
) {
    held.holds(4, until).await;
    let status = case.transfer(id, "rue", 2).wait(until).await;
    takes(case, id, "rue", status, "");
    let events = taken_in(case, id).await;
    held.go.send(()).expect("let the second sending go");
    let status = sent.wait(until).await;
    let log = case.log(&format!("transfer-{name}"));
    let stale = format!(
        "factory-runtime: request {id}: stale: expected version 2, the duty stands at version 3; "
    );
    let lines: Vec<&str> = log.lines().rev().take(2).collect();
    assert_eq!((status.code(), lines[1]), (Some(1), &*sent_again(id, name)));
    assert!(lines[0].starts_with(&stale), "{log}");
    assert_eq!(held.calls(), 5, "{log}");
    assert_eq!(
        taken_in(case, id).await,
        events,
        "the second refusal left an event"
    );
}

/// A second refusal ends the transfer to the holder that stands, in both courses (issue 220): where
/// the door refused the first sending and the second goes under the same id, and where the handoff's
/// task refused the first, whose outcome stands, and the second goes under the further id
/// ([`overtaken`]). Rejects a command that sends a third time in either course.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_second_refusal_over_spent_installs_ends_the_transfer_with_no_third_sending() {
    let id = "overtaken-door";
    let mut case = Case::without_worker(Some(&request(id, 60, 120)), Some(AWAY_APPLIER)).await;
    case.dir.write("target-away", "");
    case.start_worker();
    let (_, deadline) = case.deadlines();
    let (_door, started, _) = case.request();
    let until = started + deadline;
    case.instruction(id, "ada", until).await;
    let status = case.transfer(id, "kai", 1).wait(until).await;
    assert!(status.success(), "transfer ended with {status}");
    let held = Held::behind(3);
    let kai = held.transfer(&mut case, id, "kai");
    held.holds(3, until).await;
    spent(&case, id, until).await;
    held.go.send(()).expect("let the read go");
    overtaken(&case, &held, id, "kai", kai, until).await;

    let id = "overtaken-kept";
    let mut case = Case::without_worker(Some(&request(id, 2, 60)), Some(AWAY_APPLIER)).await;
    case.dir.write("target-away", "");
    let (duty, deadline) = case.deadlines();
    let (_kept, started, _) = case.request();
    let until = started + deadline;
    case.sleep_behind_start(id, duty + Duration::from_secs(1), until)
        .await;
    let mut lin = case.transfer(id, "lin", 2);
    tokio::time::sleep(super::transfer::AHEAD).await;
    case.start_worker();
    assert_eq!(lin.wait(until).await.code(), Some(1));
    spent(&case, id, until).await;
    let held = Held::behind(4);
    let lin = held.transfer(&mut case, id, "lin");
    overtaken(&case, &held, id, "lin", lin, until).await;
}
