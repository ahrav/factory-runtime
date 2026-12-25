//! The client library's own check of the namespace, refused on a further connection of a
//! worker's start: two cases, each on a relay of its own. A worker asks the server for its
//! namespace on its first connection, and then opens one connection for each of its rooms past the
//! first and, last, one for its activities. On each of them the library asks for the namespace
//! itself: a task that it starts with its worker and the check at the start of the worker's run
//! share one answer of the server, a refusal is kept for neither, and a run whose own question is
//! refused fails ahead of its first poll. The relay hands the first connection on whole, so the
//! server confirms the namespace there, and answers the library's question on one further
//! connection as a server answers for a namespace that it does not hold. An update is open ahead
//! of the worker's start, so a room that passed its check has a task to take as the stop comes.
//! Every expectation is read from the worker's status and its lines, written out here, and from
//! the update's status at the server. The cases show a refusal that comes at once, and none that
//! the server holds back while the other rooms serve.

use super::failed_room::relayed;
use super::*;
use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

/// The path of the question for a namespace as the client library's HTTP/2 writes it among a
/// call's headers, a string in the Huffman code of HPACK (RFC 7541, section 5.2 and Appendix B):
/// the byte of that code's flag and the length 48, and the 48 bytes that the code makes of
/// `/temporal.api.workflowservice.v1.WorkflowService/DescribeNamespace`. A library that wrote the
/// path otherwise would have the relay refuse nothing, and the worker would serve on.
const QUESTION: &[u8] = b"\xb0\x61\x25\xa6\xb3\xd8\x3a\x17\x1d\x66\x5f\xc1\xec\xeb\x2d\x07\xf0\x82\
    \xd9\xdc\xc4\x2a\xfd\xc2\xbf\x23\xd9\xd6\x5a\x0f\xe3\x71\x6c\xee\x62\x15\x8b\xe5\x41\x2c\x34\
    \x65\xd2\x3a\x4a\x8a\xc6\x42\xff";

/// One frame of HTTP/2 read whole from `from`: the 9 bytes of its head, which are 3 of its
/// length, its type, its flags and 4 of its stream, and its body.
fn frame(mut from: &TcpStream) -> std::io::Result<Vec<u8>> {
    let mut frame = vec![0; 9];
    from.read_exact(&mut frame)?;
    let length = u32::from_be_bytes([0, frame[0], frame[1], frame[2]]) as usize;
    frame.resize(9 + length, 0);
    from.read_exact(&mut frame[9..])?;
    Ok(frame)
}

/// A relay to the stack's server, with its address. It hands each connection on whole, save the
/// one it takes as its `nth`, counted from 0: that one it hands on frame by frame up to the first
/// call whose path is [`QUESTION`]. From that call on it ends its link to the server and answers
/// each call of the connection itself, as the stack's server answers a call for a namespace that
/// it does not hold: by `:status: 200`, `content-type: application/grpc`, `grpc-status: 5`, which
/// is NOT_FOUND, and the message `Namespace <namespace> is not found.`, in headers that end the
/// stream. The server's detail of that refusal, which the library's check does not read, is left
/// out; the relay acknowledges a ping and the settings, and reads the calls' bodies with no
/// window update, which the few calls of a failed run do not need.
fn relay(nth: usize, namespace: &str) -> SocketAddr {
    let server = factory_runtime::connection::Target::from_env().expect("the server's variables");
    let relay = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = relay.local_addr().expect("the relay's address");
    let message = format!("Namespace%20{namespace}%20is%20not%20found.");
    assert!(message.len() < 127, "the message's length takes one byte");
    // An indexed `:status: 200`, then three literals that enter no table of the connection.
    let refusal = [
        &b"\x88\x0f\x10\x10application/grpc\0\x0bgrpc-status\x015\0\x0cgrpc-message"[..],
        &[message.len() as u8],
        message.as_bytes(),
    ]
    .concat();
    std::thread::spawn(move || {
        for (n, client) in relay.incoming().map_while(Result::ok).enumerate() {
            let server = TcpStream::connect(&server.address).expect("the server");
            let again = |end: &TcpStream| end.try_clone().expect("the connection's other half");
            if n != nth {
                for (mut from, mut to) in [(again(&client), again(&server)), (server, client)] {
                    std::thread::spawn(move || {
                        let _ = std::io::copy(&mut from, &mut to);
                        let _ = to.shutdown(Shutdown::Both);
                    });
                }
                continue;
            }
            for end in [&client, &server] {
                end.set_nodelay(true).expect("no delay of the relay's own");
            }
            // The client's writing half, and whether the relay answers on it: each frame is
            // written whole under the lock, the server's last ahead of the relay's first.
            let answers = Arc::new(Mutex::new((again(&client), false)));
            let (to_client, from_server) = (answers.clone(), again(&server));
            std::thread::spawn(move || {
                while let Ok(frame) = frame(&from_server) {
                    let mut to = to_client.lock().expect("the client's half");
                    if to.1 || to.0.write_all(&frame).is_err() {
                        break;
                    }
                }
            });
            let refusal = refusal.clone();
            std::thread::spawn(move || {
                // It ends as the client's connection does.
                let _ = refuse(&client, &server, &answers, &refusal);
                let _ = server.shutdown(Shutdown::Both);
            });
        }
    });
    address
}

/// Hands the frames of `client` on to `server` up to the first call whose path is [`QUESTION`],
/// then ends the link to `server` and answers that call and each one behind it by `refusal`, on
/// `answers`, the client's writing half with whether the relay answers on it.
fn refuse(
    mut client: &TcpStream,
    mut server: &TcpStream,
    answers: &Mutex<(TcpStream, bool)>,
    refusal: &[u8],
) -> std::io::Result<()> {
    let mut preface = [0; 24];
    client.read_exact(&mut preface)?;
    server.write_all(&preface)?;
    let asks =
        |frame: &[u8]| frame[3] == 1 && frame.windows(QUESTION.len()).any(|at| at == QUESTION);
    let mut call = frame(client)?;
    while !asks(&call) {
        server.write_all(&call)?;
        call = frame(client)?;
    }
    answers.lock().expect("the client's half").1 = true;
    // At this point a link that the server has ended already is no fault; ahead of it, a frame
    // that the relay could not hand on ends the relay with no answer of its own.
    let _ = server.shutdown(Shutdown::Both);
    loop {
        let answer = match call[3..5] {
            // Headers, each call's own: the refusal, in headers that end the stream.
            [1, _] => {
                let length = (refusal.len() as u32).to_be_bytes();
                [&length[1..], b"\x01\x05", &call[5..9], refusal].concat()
            }
            // The settings and a ping, each acknowledged.
            [4, 0] => b"\0\0\0\x04\x01\0\0\0\0".to_vec(),
            [6, 0] => [b"\0\0\x08\x06\x01\0\0\0\0", &call[9..]].concat(),
            _ => Vec::new(),
        };
        (answers.lock().expect("the client's half").0).write_all(&answer)?;
        call = frame(client)?;
    }
}

/// The worker's last line where a run of it fails by the library's check of the namespace: the
/// library's words, the description of the code NOT_FOUND and the message of the relay's refusal.
fn stopped(namespace: &str) -> String {
    format!(
        "factory-runtime: the worker stopped: worker validation failed: namespace {namespace} \
         was not found or otherwise could not be described: code: 'Some requested entity was not \
         found', message: \"Namespace {namespace} is not found.\"\n"
    )
}

/// Starts the update `id` and then a worker whose connection `nth` the relay refuses the
/// namespace, and holds the worker's end: by itself, inside 30 seconds of its start, at status 1,
/// behind two lines of its standard error and no other, the line of its start, which the
/// confirmation on its first connection lets it say, and the library's line of the refusal, its
/// standard output empty. The update stands open behind that end, for a worker started anew.
async fn ends_by_the_refusal(id: &str, nth: usize) {
    let text = request(id, 100, 200);
    let case = Case::without_worker(Some(&text), None).await;
    case.start_carried(id, &text).await;
    let relay = relay(nth, &case.namespace);
    let mut worker = relayed(&case, "worker", relay);
    let ended = worker.wait(Instant::now() + Duration::from_secs(30)).await;
    let said = case.log("worker");
    assert_eq!(ended.code(), Some(1), "{said}");
    let serves = serves(&case).replace(&address(), &relay.to_string());
    assert_eq!(said, format!("{serves}{}", stopped(&case.namespace)));
    assert_eq!(case.out("worker"), "");
    assert_eq!(case.status(id).await, WorkflowExecutionStatus::Running);
}

/// A room whose check of the namespace is refused ends the worker: the relay refuses the
/// question on the connection that the worker opens second, its second room's. Rejects a worker
/// in which a failed run stops no other, whose stop hangs behind the room that failed its check
/// while it serves on with that room missing and says no line of it, and one that takes a failed
/// check for a drained run and ends at status 0.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_room_whose_check_of_the_namespace_is_refused_ends_the_worker_at_status_1() {
    ends_by_the_refusal("unheld-room", 1).await;
}

/// The worker of the activities whose check of the namespace is refused ends the worker: the
/// relay refuses the question on the connection that the worker opens fifth and last, behind its
/// first and those of its three further rooms. Rejects the same two workers, and one that drives
/// each run by the library's `run_until`: behind a failed check of a worker that registers
/// activities, that call did not return inside these 30 seconds.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_worker_of_the_activities_whose_check_is_refused_ends_the_worker_at_status_1() {
    ends_by_the_refusal("unheld-activities", 4).await;
}
