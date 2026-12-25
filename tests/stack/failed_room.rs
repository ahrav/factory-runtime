//! A failed run in a worker process that has commands open: of a room, which takes workflow tasks
//! alone, in the first three cases. The fourth holds what the activities' worker does in its
//! place: the server refuses its polls, and its run does not fail; in the fifth a room fails
//! while they are refused. A room's
//! run fails by the query of `allocation::unheld`. Each case but the fifth holds layings open by
//! construction,
//! as `killed_writes.rs` does: each waits for the lock of its holder's directory of instructions,
//! which the case holds.
//!
//! The first three reject a build whose rooms run the activities as well. There a failed room
//! keeps its polls until its own commands end, so each case has every room hold a laying. In such
//! a build the engine hands a first attempt to the room whose workflow task scheduled it, with
//! that task's completion, and each later attempt to whichever poll takes it; so the first case
//! has the later attempts made: its second holder's directory takes no name, as
//! `refused_writes.rs` closes one, and each laying for that holder is refused and tried again. The
//! second fills the rooms that serve, so that a first attempt, an application, goes to a poll as
//! well. The made delays are the constants below and the second behind [`OBSERVED`] in which the
//! worker writes its lines.

use super::allocation::unheld;
use super::refused_writes::{takes_a_name, Mode};
use super::signals::attempt;
use super::*;

use temporalio_client::WorkflowTerminateOptions;

/// How many layings the first and the third case hold open ahead of the failure, and how many of
/// the second's are for `ada`: with 24 of them over 4 rooms that run the activities, the room that
/// fails holds one in 999 runs of 1,000, counted by hand as 1 - (3/4)^24.
const HELD: usize = 24;

/// How many updates the first case starts behind the failure.
const LATE: usize = 16;

/// How long a case gives the query to reach a room and fail its run.
const FAILED: Duration = Duration::from_secs(2);

/// How long the first case watches the late updates: the engine tries a refused laying again 1, 2
/// and 4 seconds behind the last try, so each that a worker takes makes three further tries in 8
/// seconds where none is lost.
const OBSERVED: Duration = Duration::from_secs(8);

/// The request `id` of the case, whose owner is `owner` and whose result is its own.
pub(super) fn of(owner: &str, id: &str) -> String {
    request(id, 100, 200)
        .replace("\"ada\"", &format!("\"{owner}\""))
        .replace("result.json", &format!("{id}.json"))
}

/// Takes the turn of the layings for `holder`, each of which waits until the turn is dropped.
pub(super) fn turn(case: &Case, holder: &str) -> fs::File {
    let holder = case.path(&format!("assignments/{holder}"));
    fs::create_dir_all(&holder).expect("make the holder's directory");
    let turn = fs::File::open(&holder).expect("open the holder's directory");
    turn.lock().expect("take the turn of its layings");
    turn
}

/// Starts the updates `<kind>-<n>`, one for each of `owners`, whose turns the case holds, and
/// waits until each update's laying is open at its first attempt.
pub(super) async fn hold(case: &Case, kind: &str, owners: &[&str], until: Instant) -> Vec<String> {
    let held: Vec<String> = (0..owners.len()).map(|n| format!("{kind}-{n}")).collect();
    for (held, owner) in held.iter().zip(owners) {
        case.start_carried(held, &of(owner, held)).await;
    }
    let assign = ActivityDefinition::name(&Activities::assign);
    for held in &held {
        while attempt(case, held, assign).await != Some((1, true)) {
            assert!(Instant::now() < until, "no open laying {held} in time");
            tokio::time::sleep(POLL).await;
        }
    }
    held
}

/// Sends one query for each room and gives them [`FAILED`]. In a build whose rooms run the
/// activities a room that fails over a laying of its own keeps its one slot of workflow tasks, so
/// each query fails another room; here the first one stops them all. A query that no room took is
/// taken back, so that none waits for a second worker.
async fn fail_each_room(read: impl Fn() -> tokio::task::JoinHandle<()>) {
    let queries: Vec<_> = (0..4).map(|_| read()).collect();
    tokio::time::sleep(FAILED).await;
    queries.iter().for_each(|query| query.abort());
}

/// The end of a worker at status 1 inside 30 seconds of the last turn's drop, with `why` as its
/// last line. A worker that ended ahead of that drop, over its open layings, fails the case.
async fn ends(case: &Case, mut worker: Process, last: fs::File, why: &str) {
    let ended = worker.child.try_wait().expect("look at the worker");
    assert_eq!(ended, None, "the worker ended over its open layings");
    drop(last);
    let ended = worker.wait(Instant::now() + Duration::from_secs(30)).await;
    let line = format!("factory-runtime: the worker stopped: {why}\n");
    assert_eq!(ended.code(), Some(1));
    assert!(
        case.log("worker").ends_with(&line),
        "{}",
        case.log("worker")
    );
}

/// The library's word of a room's run that the query failed.
const ROOM: &str = "workflow activation processing failed";

/// A room that fails while layings are open takes no attempt that nothing runs. 24 updates'
/// layings for `ada` wait for their turn, which the case holds; a query of a workflow that no
/// worker holds then fails one room's run. 16 updates started 2 seconds behind that query are
/// for `bea`, whose directory takes no name, so the engine tries each laying that a worker takes
/// again and again. 8 seconds on, the worker has said the refusal of each attempt of theirs that
/// has ended, one line an attempt by the engine's number: each attempt that the engine handed
/// this worker was run by it. The case then gives the held layings their turn, and the worker ends
/// at status 1 with the line of its failed run. Rejects a failed room that is asked for its
/// shutdown only once its own commands have ended and keeps its polls until then: the engine
/// hands it attempts that no code runs, each of which waits out its heartbeat timeout with no
/// line said.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_room_that_fails_over_an_open_laying_takes_no_attempt_that_nothing_runs() {
    let id = "failed-room";
    let mut case = Case::without_worker(Some(&request(id, 100, 200)), None).await;
    let held = turn(&case, "ada");
    fs::create_dir(case.path("assignments/bea")).expect("make the second holder's directory");
    let closed = Mode::set(case.path("assignments/bea"), 0o500);
    if takes_a_name(&case.path("assignments/bea")) {
        println!("the mode binds nothing, as for root: the case holds nothing");
        return;
    }
    let read = unheld(&case, TASK_QUEUE).await;
    case.start_worker();
    let until = Instant::now() + Duration::from_secs(20);
    hold(&case, &format!("{id}-held"), &["ada"; HELD], until).await;

    read();
    tokio::time::sleep(FAILED).await;
    for n in 0..LATE {
        let late = format!("{id}-late-{n}");
        case.start_carried(&late, &of("bea", &late)).await;
    }
    tokio::time::sleep(OBSERVED).await;
    let assign = ActivityDefinition::name(&Activities::assign);
    let mut open = Vec::new();
    for n in 0..LATE {
        let late = format!("{id}-late-{n}");
        let at = attempt(&case, &late, assign).await.map_or(1, |(at, _)| at);
        open.push((late, at));
    }
    // Each ended attempt's line was handed over ahead of its report, which the engine has read.
    tokio::time::sleep(Duration::from_secs(1)).await;
    let said = case.log("worker");
    let mut unsaid = Vec::new();
    for (late, at) in &open {
        let line = |n: i32| format!("factory-runtime: request {late}: lay failed at attempt {n}: ");
        unsaid.extend((1..*at).filter(|n| !said.contains(&line(*n))).map(line));
    }

    drop(closed);
    let worker = case.worker.take().expect("the worker");
    ends(&case, worker, held, ROOM).await;
    assert!(
        unsaid.is_empty(),
        "the engine handed the worker {} attempts that it did not run, each ended by the engine: \
         {unsaid:#?}",
        unsaid.len()
    );
}

/// How many layings fill one worker: its activity slots.
const FULL: usize = 100;

/// How many updates the second case has wait at their application.
const ASKED: usize = 4;

/// How long the second case waits behind its answers for the applications to be handed out.
const ANSWERED: Duration = Duration::from_secs(5);

/// An application beside failed rooms waits for a worker that runs it. A first worker lays the
/// instructions of 4 updates for `bea`, and then holds 100 layings that wait for their turn, 24
/// for `ada` and 76 for `cy`, which fill it; a query for each of its 4 rooms, of a workflow that
/// no worker holds, then fails them. A second worker starts and holds 100 layings for `ada`, which
/// fill it. The case gives `cy` its turn, so the first worker has free slots again, and the 4
/// updates are answered: the second worker takes each answer and has no free slot, so the engine
/// hands the application to a poll, and only a worker with a free slot polls. Once the case gives
/// `ada` its turn, the first worker ends at status 1 and each of the 4 updates completes, its
/// applier run. Rejects failed rooms that keep their polls, where each room holds a laying for
/// `ada` in all but 13 runs of 10,000, counted by hand as 4 times the product of (76-i)/(100-i)
/// for i from 0 to 24: the engine hands them the applications, which no code runs, and each
/// update fails at `application` with no applier run.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_application_beside_failed_rooms_waits_for_a_room_that_runs_it() {
    let id = "failed-rooms";
    let mut case = Case::without_worker(Some(&request(id, 100, 200)), None).await;
    let (kept, given) = (turn(&case, "ada"), turn(&case, "cy"));
    let read = unheld(&case, TASK_QUEUE).await;
    case.start_worker();
    let apply = ActivityDefinition::name(&Activities::apply);
    let until = Instant::now() + Duration::from_secs(40);
    let asked: Vec<String> = (0..ASKED).map(|n| format!("{id}-asked-{n}")).collect();
    for asked in &asked {
        case.start_carried(asked, &of("bea", asked)).await;
    }
    for asked in &asked {
        case.wait_for(&format!("assignments/bea/{asked}.md"), until)
            .await;
    }
    let mut owners = ["cy"; FULL];
    owners[..HELD].fill("ada");
    let first = hold(&case, &format!("{id}-first"), &owners, until).await;
    fail_each_room(read).await;
    let serve = [
        "worker",
        "--verify",
        "sh verify.sh",
        "--apply",
        "sh apply.sh",
    ];
    let _second = case.start("second-worker", &serve);
    while !case.log("second-worker").contains("the worker serves") {
        assert!(Instant::now() < until, "no second worker in time");
        tokio::time::sleep(POLL).await;
    }
    hold(&case, &format!("{id}-second"), &["ada"; FULL], until).await;
    drop(given);
    let assign = ActivityDefinition::name(&Activities::assign);
    for held in &first[HELD..] {
        while attempt(&case, held, assign).await.is_some() {
            assert!(
                Instant::now() < until,
                "the laying {held} did not end in time"
            );
            tokio::time::sleep(POLL).await;
        }
    }

    for asked in &asked {
        let answered = factory_runtime::workflow::answer(
            &case.client,
            asked,
            "bea".into(),
            None,
            factory_runtime::workflow::token(),
        );
        answered.await.expect("answer in the owner's name");
    }
    tokio::time::sleep(ANSWERED).await;
    let mut taken = Vec::new();
    for asked in &asked {
        let ran = case.path(&format!("runs/{asked}/apply")).is_dir();
        if attempt(&case, asked, apply).await == Some((1, true)) && !ran {
            taken.push(asked);
        }
    }
    let worker = case.worker.take().expect("the first worker");
    ends(&case, worker, kept, ROOM).await;

    let until = Instant::now() + Duration::from_secs(60);
    let mut ends = Vec::new();
    for asked in &asked {
        case.closed(asked, until).await;
        let result = UpdateResult::read(&case.path(&format!("{asked}.json")));
        let result = result.expect("the update's result");
        let ran = case.path(&format!("runs/{asked}/apply")).is_dir();
        ends.push((result.outcome, result.effect, ran));
    }
    let completed = (Outcome::Completed, None, true);
    assert!(
        ends.iter().all(|end| *end == completed),
        "the engine handed these applications to a room that ran none, {taken:?}, and the \
         updates ended as (outcome, effect, whether an applier ran): {ends:?}"
    );
}

/// The made applier of the third case: it records the start of an application, not of an
/// install, and then applies as the shipped applier does.
const TOLD_APPLIER: &str = "#!/bin/sh
if grep -q '^- change: ' \"$1\"; then echo started >> applications.log; fi
exec sh apply.sh \"$1\" \"$2\"
";

/// How long the third case leaves the application's directory closed behind its update's end:
/// past the second in which the answer to a heartbeat brings the engine's word of that end.
const ENDED: Duration = Duration::from_secs(5);

/// How long the third case watches for an applier behind the directory's opening: an application
/// that rides the closed directory out makes its attempt's files again each second.
const OPENED: Duration = Duration::from_secs(4);

/// An application in a process whose rooms failed starts no applier behind its update's end. The
/// update's directory of applications takes no name, so its application, which the first worker
/// takes, makes its attempt's files again each second; that worker's rooms then fail, while 24
/// layings wait for their turn. The case then ends that update from outside, by a termination, so
/// that no reply writes a result: no entry stands at the result's path, at which the application's
/// own look would end it, and the engine's word is all that can. The directory takes names again 5
/// seconds behind that end, and in the 4 seconds behind that no applier of the update starts: the
/// application read the engine's word of the end, as the answer to its heartbeat tells it.
/// Rejects a failed room whose actions hear no word of the engine, which the room's dropped run
/// would hand them, where each room holds a laying in all but 4 runs of 1,000, counted by hand as
/// 4 times (3/4)^24: such an application rides on to the end of its own 60 seconds and starts its
/// applier where the directory opens by then.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn an_application_in_a_failed_room_starts_no_applier_behind_its_updates_end() {
    let id = "deaf-room";
    let mut case = Case::without_worker(Some(&request(id, 100, 200)), Some(TOLD_APPLIER)).await;
    let held = turn(&case, "ada");
    let read = unheld(&case, TASK_QUEUE).await;
    case.start_worker();
    let apply = ActivityDefinition::name(&Activities::apply);
    let until = Instant::now() + Duration::from_secs(20);
    let asked = format!("{id}-asked");
    let text = request(&asked, 100, 200)
        .replace("\"ada\"", "\"bea\"")
        .replace("result.json", &format!("{asked}.json"));
    case.start_carried(&asked, &text).await;
    case.wait_for(&format!("assignments/bea/{asked}.md"), until)
        .await;
    let applications = case.path(&format!("runs/{asked}/apply"));
    fs::create_dir_all(&applications).expect("make the directory of applications");
    let closed = Mode::set(applications.clone(), 0o555);
    if takes_a_name(&applications) {
        println!("the mode binds nothing, as for root: the case holds nothing");
        return;
    }
    hold(&case, &format!("{id}-held"), &["ada"; HELD], until).await;
    let answered = factory_runtime::workflow::answer(
        &case.client,
        &asked,
        "bea".into(),
        None,
        factory_runtime::workflow::token(),
    );
    answered.await.expect("answer in the owner's name");
    while attempt(&case, &asked, apply).await != Some((1, true)) {
        assert!(Instant::now() < until, "no open application in time");
        tokio::time::sleep(POLL).await;
    }
    fail_each_room(read).await;
    let handle = case.client.get_workflow_handle::<TargetUpdate>(&asked);
    let ended = handle.terminate(WorkflowTerminateOptions::default()).await;
    ended.expect("the server ends the update");
    tokio::time::sleep(ENDED).await;
    let rode = !case.path("applications.log").exists();
    drop(closed);
    tokio::time::sleep(OPENED).await;
    let late = case.path("applications.log").exists();
    let entry = fs::symlink_metadata(case.path(&format!("{asked}.json")));
    let worker = case.worker.take().expect("the first worker");
    ends(&case, worker, held, ROOM).await;
    let absent = entry.is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
    assert!(absent, "an entry stands at the result's path");
    assert!(rode, "an applier started in a directory that took no name");
    assert!(
        !late,
        "an applier of the update started more than 5 seconds behind the update's end; the \
         target {}",
        if case.dashboard() == DASHBOARD {
            "stands as it stood"
        } else {
            "is changed"
        }
    );
}

/// The moments at which a relay answered a poll for activities by its refusal, in their order.
pub(super) type Polls = std::sync::Arc<std::sync::Mutex<Vec<Instant>>>;

/// A relay to the stack's server, with its address: it hands each connection on whole until the
/// first returned function is called, which ends the connection taken last. The relay answers each
/// connection behind that itself: every call ends by the status PERMISSION_DENIED, at which the
/// client library sends a poll again 10 seconds behind each refusal up to 60 seconds behind that
/// poll's first, and hands the next refusal on. The second function ends the connections so
/// answered, and the relay hands each one behind it on whole again; it returns that moment. Last
/// comes the relay's count of the polls for activities that it refused.
pub(super) fn relay() -> (
    std::net::SocketAddr,
    impl FnOnce(),
    impl FnOnce() -> Instant,
    Polls,
) {
    use std::net::{Shutdown, TcpListener, TcpStream};
    let server = factory_runtime::connection::Target::from_env().expect("the server's variables");
    let relay = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = relay.local_addr().expect("the relay's address");
    let last = std::sync::Arc::new(std::sync::Mutex::new((
        false,
        None::<TcpStream>,
        Vec::new(),
    )));
    let (taken, healed) = (last.clone(), last.clone());
    let polls = Polls::default();
    let counted = polls.clone();
    std::thread::spawn(move || {
        for client in relay.incoming().map_while(Result::ok) {
            let mut last = taken.lock().expect("the last connection");
            let again = |end: &TcpStream| end.try_clone().expect("the connection's other half");
            if last.0 {
                last.2.push(again(&client));
                let polls = counted.clone();
                std::thread::spawn(move || refuse(client, &polls));
                continue;
            }
            let server = TcpStream::connect(&server.address).expect("the server");
            for (mut from, mut to) in [(again(&client), again(&server)), (server, again(&client))] {
                std::thread::spawn(move || {
                    let _ = std::io::copy(&mut from, &mut to);
                    let _ = to.shutdown(Shutdown::Both);
                });
            }
            last.1 = Some(client);
        }
    });
    let cut = move || {
        let mut last = last.lock().expect("the last connection");
        last.0 = true;
        let ended = last
            .1
            .take()
            .expect("a connection")
            .shutdown(Shutdown::Both);
        ended.expect("end the last connection");
    };
    let heal = move || {
        let mut last = healed.lock().expect("the last connection");
        last.0 = false;
        for refused in last.2.drain(..) {
            // One that the worker has closed is ended already.
            let _ = refused.shutdown(Shutdown::Both);
        }
        Instant::now()
    };
    (address, cut, heal, polls)
}

/// Starts a worker of the case, the process `name`, that reaches the server at `address`, a
/// relay's, and applies by the case's applier.
pub(super) fn relayed(case: &Case, name: &str, address: std::net::SocketAddr) -> Process {
    let serve = [
        &*format!("TEMPORAL_ADDRESS={address}"),
        env!("CARGO_BIN_EXE_factory-runtime"),
        "worker",
        "--verify",
        "sh verify.sh",
        "--apply",
        &format!("sh {}", case.applier),
    ];
    let dir = case.dir.path();
    Process::start(Path::new("env"), name, dir, &case.namespace, &serve)
}

/// The path of a poll for activities as the client library's HTTP/2 writes it among a call's
/// headers, a string in the Huffman code of HPACK (RFC 7541, section 5.2 and Appendix B): the
/// byte of that code's flag and the length 51, and the 51 bytes that the code makes of
/// `/temporal.api.workflowservice.v1.WorkflowService/PollActivityTaskQueue`. A library that wrote
/// the path otherwise would have the relay count no poll, which ends a case at [`refused`].
const ACTIVITY_POLL: &[u8] = b"\xb3\x61\x25\xa6\xb3\xd8\x3a\x17\x1d\x66\x5f\xc1\xec\xeb\x2d\x07\
    \xf0\x82\xd9\xdc\xc4\x2a\xfd\xc2\xbf\x23\xd9\xd6\x5a\x0f\xe3\x71\x6c\xee\x62\x15\x8d\x67\xa2\
    \x88\x48\x93\x77\x32\x7d\x6f\x1a\x3a\xec\xb4\xb6\x97";

/// Answers each call of `client`, a connection of HTTP/2, by `:status: 200` and `grpc-status: 7`,
/// and counts in `polls` each poll for activities so answered.
fn refuse(mut client: std::net::TcpStream, polls: &Polls) -> std::io::Result<()> {
    use std::io::{Read, Write};
    client.read_exact(&mut [0; 24])?;
    client.write_all(b"\0\0\0\x04\0\0\0\0\0")?;
    // A frame of HTTP/2: 3 bytes of its length, its type and flags, 4 of its stream, its body.
    let mut head = [0; 9];
    loop {
        client.read_exact(&mut head)?;
        let mut body = vec![0; u32::from_be_bytes([0, head[0], head[1], head[2]]) as usize];
        client.read_exact(&mut body)?;
        match head[3..5] {
            // Headers, each call's own; the settings; a ping.
            [1, _] => {
                let ends = [
                    b"\0\0\x10\x01\x05",
                    &head[5..],
                    b"\x88\0\x0bgrpc-status\x017",
                ];
                client.write_all(&ends.concat())?;
                let mut heads = body.windows(ACTIVITY_POLL.len());
                if heads.any(|head| head == ACTIVITY_POLL) {
                    let mut polls = polls.lock().expect("the refused polls");
                    polls.push(Instant::now());
                }
            }
            [4, 0] => client.write_all(b"\0\0\0\x04\x01\0\0\0\0")?,
            [6, 0] => client.write_all(&[b"\0\0\x08\x06\x01\0\0\0\0", &body[..]].concat())?,
            _ => {}
        }
    }
}

/// How long behind a poll's first refusal the client library still sends that poll again.
const SENT_AGAIN: Duration = Duration::from_secs(60);

/// The bound of [`refused`], a case's own: twice those 60 seconds.
const REFUSED: Duration = Duration::from_secs(120);

/// Waits until the relay's count shows a refusal that outlasts the client library's sends of one
/// poll: a poll for activities refused 60 seconds or more behind the first one refused, and one
/// more behind it. The refusals then span the time across which the client sends a refused poll
/// again, and a refused poll stands behind them. Fails the case where `worker` ends first or the
/// count shows no such state inside [`REFUSED`], and says what the relay counted.
pub(super) async fn refused(polls: &Polls, worker: &mut Process) {
    let until = Instant::now() + REFUSED;
    loop {
        let seen = polls.lock().expect("the refused polls").clone();
        let late = |at: &&Instant| at.duration_since(seen[0]) >= SENT_AGAIN;
        let late = seen.iter().filter(late).count();
        if late > 1 {
            return;
        }
        let ended = worker.child.try_wait().expect("look at the worker");
        assert!(
            ended.is_none() && Instant::now() < until,
            "the relay refused {} polls for activities, {late} of them 60 seconds or more behind \
             the first, where the case waits for 2 such: the worker ended ({ended:?}) or the \
             bound of {REFUSED:?} passed",
            seen.len()
        );
        tokio::time::sleep(POLL).await;
    }
}

/// The poller's longest pause behind a refusal that the client handed on, 10 seconds and a fifth,
/// and 1 more: so long behind the moment at which a relay hands the link on again, no poll stands
/// in a pause whose refusal a stop would hand the worker, and a stop there ends at status 0.
pub(super) const PAUSED: Duration = Duration::from_secs(13);

/// How long the fourth case watches the worker behind the held laying's turn, and the case of a
/// stop in `healed_link.rs` behind its relay's count.
pub(super) const SERVED_ON: Duration = Duration::from_secs(5);

/// How long the fourth case gives a worker whose polls are taken again to lay a waiting
/// instruction: the 10 seconds that the client library leaves behind a poll's last refusal before
/// it sends that poll again, which it spreads by nothing, or the poller's pause behind a poll that
/// the client handed on, at most 10 seconds with a spread of a fifth, so 12; and the laying.
const TAKEN_AGAIN: Duration = Duration::from_secs(20);

/// A worker whose polls for activities the server refuses rides the refusal out: it does not end,
/// says no line of a stop, its rooms serve on, and it runs what waits once the server takes its
/// polls again. The worker reaches the server by a relay, which refuses each call of the
/// connection opened last, the one of the activities' worker, while a laying waits for its turn.
/// Once the relay's count shows refusals across the 60 seconds in which the client library sends
/// a refused poll again, and one poll behind them ([`refused`]), the
/// rooms serve a new update up to its laying, which no poll takes. The held laying then has its
/// turn, and 5 seconds on the worker still runs and the new laying still waits. The relay hands
/// the connection on again, the worker lays the new update's instruction itself, and at a SIGTERM,
/// 13 seconds behind that moment or later ([`PAUSED`]),
/// it ends at status 0. Rejects a worker whose run of the activities fails over refused polls:
/// its process ends at status 1 behind the held laying, and a poll of it that the server takes
/// again brings its attempt to no code.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_whose_polls_for_activities_are_refused_serves_on_and_runs_what_waits() {
    let id = "refused-polls";
    let case = Case::without_worker(Some(&request(id, 100, 200)), None).await;
    let held = turn(&case, "ada");
    let (address, cut, heal, polls) = relay();
    let mut worker = relayed(&case, "worker", address);
    let until = Instant::now() + Duration::from_secs(20);
    hold(&case, &format!("{id}-held"), &["ada"], until).await;
    cut();
    refused(&polls, &mut worker).await;

    let late = format!("{id}-late");
    case.start_carried(&late, &of("bea", &late)).await;
    let assign = ActivityDefinition::name(&Activities::assign);
    let until = Instant::now() + Duration::from_secs(10);
    while attempt(&case, &late, assign).await.is_none() {
        assert!(
            Instant::now() < until,
            "no laying of the new update waits for a worker"
        );
        tokio::time::sleep(POLL).await;
    }
    drop(held);
    tokio::time::sleep(SERVED_ON).await;
    let ended = worker.child.try_wait().expect("look at the worker");
    let said = case.log("worker");
    assert_eq!(ended, None, "the worker ended over refused polls: {said}");
    assert!(!said.contains("the worker stop"), "{said}");
    assert_eq!(attempt(&case, &late, assign).await, Some((1, false)));

    let healed = heal();
    case.wait_for(
        &format!("assignments/bea/{late}.md"),
        Instant::now() + TAKEN_AGAIN,
    )
    .await;
    tokio::time::sleep_until((healed + PAUSED).into()).await;
    worker.terminate();
    let ended = worker.wait(Instant::now() + Duration::from_secs(30)).await;
    assert_eq!(ended.code(), Some(0), "{}", case.log("worker"));
}

/// A room that fails while the polls for activities are refused ends the process with the room's
/// line. The worker reaches the server by a relay; once it has laid an instruction, so that its
/// worker of the activities serves, the relay refuses each call of the activities' connection,
/// and once it has refused a poll for activities, a query of a workflow that no worker
/// holds fails a room's run, which stops the other rooms and the activities' worker. The run of
/// the activities ends by the error of its first refused poll that the client library hands on,
/// 70 seconds behind that poll's first refusal at the latest, and the process ends at status 1
/// inside 80 seconds of the query, its last line the room's: the first error of its workers'
/// runs. Rejects a process that reports the last error of those runs, or that of the refused
/// polls wherever one came.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_room_that_fails_while_the_polls_for_activities_are_refused_ends_with_its_own_line() {
    let id = "refused-room";
    let case = Case::without_worker(Some(&request(id, 100, 200)), None).await;
    let read = unheld(&case, TASK_QUEUE).await;
    let (address, cut, _, polls) = relay();
    let mut worker = relayed(&case, "worker", address);
    let (_request, started, _) = case.request();
    let until = started + Duration::from_secs(60);
    case.wait_for(&format!("assignments/ada/{id}.md"), until)
        .await;
    cut();
    while polls.lock().expect("the refused polls").is_empty() {
        assert!(Instant::now() < until, "the relay refused no poll in time");
        tokio::time::sleep(POLL).await;
    }
    let until = Instant::now() + Duration::from_secs(80);
    fail_each_room(read).await;
    let ended = worker.wait(until).await;
    let said = case.log("worker");
    assert_eq!(ended.code(), Some(1), "{said}");
    let line = format!("factory-runtime: the worker stopped: {ROOM}\n");
    assert!(said.ends_with(&line), "{said}");
}
