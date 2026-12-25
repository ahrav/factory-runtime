//! A loss of power behind one recorded update: the update's worker runs under `strace`, the
//! record is replayed on the update's directory by [`states`], and each crash state that the
//! model names behind each op is judged by the four rules of [`rules`]. `docs/VERIFICATION.md`
//! states the model, its bounds and what the case does not establish.
//!
//! The record stands in the case's temporary directory, beside the update's directory and
//! outside it, with the logs of the case's processes, and goes with that directory; the case
//! prints counts and the calls behind broken rules alone, by paths relative to the update's
//! directory.

#[path = "power/rules.rs"]
mod rules;
#[path = "power/states.rs"]
mod states;

use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use rustix::process::{kill_process, Pid, Signal};

use super::common::{example, TempDir};
use super::{support, Process, DASHBOARD, POLL};
use states::Tree;

/// A working value: how long the recorded update may take from its request to its reply, and
/// its worker to end behind its signal.
const WAIT: Duration = Duration::from_secs(60);

/// The tracer `tracer`, the program's name and any words ahead of its options, with the
/// recorder's options: it follows each thread and child, kills them where it is itself killed,
/// and shows each fd with its path and each string's bytes. Where `filtered` holds it keeps the
/// calls of [`states::TRACED`], as the recorder does.
fn strace(tracer: &[&str], filtered: bool) -> Command {
    let mut strace = Command::new(tracer[0]);
    strace.args(&tracer[1..]);
    strace.args(["-f", "-qq", "--kill-on-exit", "--seccomp-bpf", "-y", "-xx"]);
    strace.args(["-s", "1048576"]);
    if filtered {
        strace.args(["-e", states::TRACED]);
        // GNU `cat` 9 copies with `copy_file_range`, whose bytes no record can hold. Refused here, it
        // copies by reads and writes, as it does on a file system without that call.
        strace.args(["-e", "inject=copy_file_range:error=ENOSYS"]);
    }
    strace
}

/// What a tracer does here.
#[derive(Debug, PartialEq)]
enum Probe {
    /// It is absent, refuses an option of the recorder's or cannot trace a child: a fact of the
    /// host.
    NoTrace,
    /// It traces a child and refuses the recorder's filter: a fault of the filter, on every
    /// host with that tracer.
    NoFilter,
    Ready,
}

/// Probes `tracer` by two runs of `true` under it, without the recorder's filter and with it.
fn probe(tracer: &[&str]) -> Probe {
    let traces = |filtered: bool| {
        let mut probe = strace(tracer, filtered);
        probe.args(["-o", "/dev/null", "true"]);
        let probe = probe.stdout(Stdio::null()).stderr(Stdio::null()).status();
        probe.is_ok_and(|status| status.success())
    };
    match (traces(false), traces(true)) {
        (false, _) => Probe::NoTrace,
        (true, false) => Probe::NoFilter,
        (true, true) => Probe::Ready,
    }
}

/// A tracer that refuses the recorder's filter alone is no host without a tracer. Rejects a
/// probe of one run with the filter, which would tell a fault of the filter as a host's on every
/// host whose tracer refuses a name of the filter.
#[test]
fn a_tracer_that_refuses_the_filter_alone_is_told_from_a_host_with_none() {
    let stand_in = |script| ["sh", "-c", script, "strace"];
    assert_eq!(probe(&["/nonexistent/strace"]), Probe::NoTrace);
    assert_eq!(probe(&stand_in("exit 1")), Probe::NoTrace);
    let unfiltered = "for word; do [ \"$word\" != -e ] || exit 1; done";
    assert_eq!(probe(&stand_in(unfiltered)), Probe::NoFilter);
    assert_eq!(probe(&stand_in("exit 0")), Probe::Ready);
}

/// Starts the worker under the recorder, in the update's directory at `root`, with the record
/// and the log in `out`.
fn recorded_worker(root: &Path, out: &Path, namespace: &str) -> Process {
    let log = fs::File::create(out.join("worker.log")).expect("open the worker's log");
    let child = strace(&["strace"], true)
        .arg("-o")
        .arg(out.join("record"))
        .arg(env!("CARGO_BIN_EXE_factory-runtime"))
        .args([
            "worker",
            "--apply",
            "sh apply.sh",
            "--verify",
            "sh verify.sh",
        ])
        .current_dir(root)
        .env("TEMPORAL_NAMESPACE", namespace)
        .stdin(Stdio::null())
        .stdout(log.try_clone().expect("share the log"))
        .stderr(log)
        .spawn()
        .expect("start the worker under strace");
    Process {
        name: "the recorder".to_owned(),
        child,
    }
}

/// The recorder's one child, the worker, by its process id and its start time.
pub(super) fn worker(recorder: &Process) -> (i32, u64) {
    let id = recorder.child.id();
    let children = fs::read_to_string(format!("/proc/{id}/task/{id}/children"));
    let children = children.expect("read the recorder's children");
    let pid = children.split_whitespace().next().map(str::parse);
    let pid = pid.and_then(Result::ok).expect("the worker's process id");
    (pid, start_of(pid).expect("the worker's start time"))
}

/// The start time of the process `pid`, in clock ticks since boot: `None` where it is gone.
fn start_of(pid: i32) -> Option<u64> {
    start_time(&fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)
}

/// The 22nd field of a line of `/proc/<pid>/stat`, read behind the name's last `)`, since the
/// name may hold spaces and `)`.
fn start_time(stat: &str) -> Option<u64> {
    let (_, fields) = stat.rsplit_once(')')?;
    fields.split_whitespace().nth(19)?.parse().ok()
}

/// The start time is read behind the name, and a process that ended and was waited for has
/// none. Rejects a reading that splits the line from its start, which such a name shifts.
#[test]
fn a_processs_start_time_is_read_behind_its_name() {
    let stat = "7 (a) b c) S 1 7 7 0 -1 4194560 1 2 3 4 5 6 7 8 20 0 1 0 4242 8 9\n";
    assert_eq!(start_time(stat), Some(4242));
    let mut child = Command::new("true").spawn().expect("start true");
    let pid = child.id().try_into().expect("a pid");
    child.wait().expect("wait for true");
    assert_eq!(start_of(pid), None);
}

/// Sends the worker `(pid, start)` SIGTERM where that process id still names the process that
/// started then, and waits for the recorder and the worker to end.
pub(super) async fn end(mut recorder: Process, (pid, start): (i32, u64)) {
    let ended = recorder.child.try_wait().expect("look at the recorder");
    assert!(
        ended.is_none(),
        "the recorder ended ahead of its signal: {ended:?}"
    );
    let now = start_of(pid);
    assert_eq!(
        now,
        Some(start),
        "process {pid} is gone or is no longer the worker: no signal is sent"
    );
    let worker = Pid::from_raw(pid).expect("a pid");
    kill_process(worker, Signal::TERM).expect("signal the worker");
    let status = recorder.wait(Instant::now() + WAIT).await;
    assert!(status.success(), "the recorder ended with {status}");
}

/// The bytes of the file at `path`, which the case calls `name`; fails the case by that name
/// where the file holds more than [`states::MOST`] bytes.
fn read_bounded(path: &Path, name: &str) -> Vec<u8> {
    let file = fs::File::open(path).unwrap_or_else(|e| panic!("open {name}: {e}"));
    let mut bytes = Vec::new();
    let read = file.take(states::MOST as u64 + 1).read_to_end(&mut bytes);
    read.unwrap_or_else(|e| panic!("read {name}: {e}"));
    let most = states::MOST;
    assert!(bytes.len() <= most, "{name} holds more than {most} bytes");
    bytes
}

/// A file above the bound fails the snapshot by its name. Rejects a read with no bound.
#[test]
#[should_panic(expected = "big holds more than")]
fn a_file_above_the_bound_fails_the_snapshot_by_its_name() {
    let dir = TempDir::new();
    fs::write(dir.path().join("big"), vec![b'x'; states::MOST + 1]).expect("write a file");
    read_tree(dir.path());
}

/// The tree below `dir`, each path relative to it.
fn read_tree(dir: &Path) -> Tree {
    let mut tree = Tree::new();
    let mut dirs = vec![(dir.to_path_buf(), String::new())];
    while let Some((dir, prefix)) = dirs.pop() {
        for entry in fs::read_dir(&dir).expect("list a directory") {
            let entry = entry.expect("an entry");
            let name = entry.file_name().into_string().expect("a UTF-8 name");
            let path = match prefix.as_str() {
                "" => name,
                _ => format!("{prefix}/{name}"),
            };
            let kind = entry.file_type().expect("an entry's type");
            assert!(
                kind.is_dir() || kind.is_file(),
                "{path} is neither file nor dir"
            );
            let file = kind.is_file().then(|| read_bounded(&entry.path(), &path));
            if kind.is_dir() {
                dirs.push((entry.path(), path.clone()));
            }
            tree.insert(path, file);
        }
    }
    tree
}

/// The recorded update: the shipped example, the owner's one answer and a result in the update's
/// own directory, which stands ahead of the worker. 0 crash states break a rule, the result and
/// the owner's instruction are among the publications, and each count of a rule's reach stands
/// above 0. Rejects a stage's end told ahead of the sync of its evidence, a verifier that reads
/// the target ahead of its sync, a publication with a name above it left open, and a record that
/// does not replay to the directory behind the reply. A host with no working tracer fails the
/// case, as a tracer that refuses the recorder's filter alone does, each by its own line.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn no_crash_state_of_a_recorded_update_breaks_a_rule() {
    match probe(&["strace"]) {
        Probe::NoTrace => panic!("strace is absent, older than 6.6 or cannot trace a child here"),
        Probe::NoFilter => panic!("strace traces a child here and refuses the recorder's filter"),
        Probe::Ready => {}
    }
    let id = "loss-of-power";
    let case = TempDir::new();
    let out = case.path().canonicalize().expect("the case's path");
    let root = out.join("update");
    fs::create_dir_all(root.join("dashboard")).expect("create the update's directory");
    for name in ["apply.sh", "verify.sh"] {
        fs::copy(example(name), root.join(name)).expect("copy the example");
    }
    fs::write(root.join("request.json"), super::request(id, 20, 60)).expect("the request");
    fs::write(root.join("dashboard/dashboard.md"), DASHBOARD).expect("the target");
    let before = read_tree(&root);
    let judge = rules::Judge::new(root.clone(), out.join("judge"));
    let namespace = support::namespace(id);
    let _client = support::client(&namespace).await;
    let mut recorder = recorded_worker(&root, &out, &namespace);

    let head = Path::new(env!("CARGO_BIN_EXE_factory-runtime"));
    let started = Instant::now();
    let file = root.join("request.json");
    let file = file.to_str().expect("a UTF-8 path");
    let mut request = Process::start(head, "request", &out, &namespace, &["request", file]);
    let instruction = root.join(format!("assignments/ada/{id}.md"));
    while !instruction.is_file() {
        let ended = recorder.child.try_wait().expect("look at the recorder");
        assert!(
            ended.is_none(),
            "the recorder ended ahead of the instruction: {ended:?}"
        );
        assert!(started.elapsed() < WAIT, "no instruction in time");
        tokio::time::sleep(POLL).await;
    }
    let worker = worker(&recorder);
    let args = ["answer", "--request", id, "--as", "ada"];
    let mut answer = Process::start(head, "answer", &out, &namespace, &args);
    let answered = answer.wait(started + WAIT).await;
    assert!(answered.success(), "answer ended with {answered}");
    let status = request.wait(started + WAIT).await;
    assert!(status.success(), "request ended with {status}");
    end(recorder, worker).await;
    let after = read_tree(&root);

    let judging = Instant::now();
    let record = read_bounded(&out.join("record"), "the record");
    let record = String::from_utf8(record).expect("a UTF-8 record");
    let replay = judge.replay(&record, &before, &after);
    let replay = replay.unwrap_or_else(|refused| panic!("the record is refused: {refused}"));
    let published: Vec<&str> = replay.published.iter().map(|p| p.name.as_str()).collect();
    for name in ["result.json".to_owned(), format!("assignments/ada/{id}.md")] {
        assert!(
            published.contains(&name.as_str()),
            "{name} is no publication: {published:?}"
        );
    }
    let judged = judge.judge(&replay);
    let report = rules::report(&replay, &judged);
    println!("{report}judged in {:.1} s", judging.elapsed().as_secs_f64());
    assert!(judged.broken.is_empty(), "{report}");
    let reached = [
        ("in which a result stands", judged.stands),
        ("in which a result reads completed", judged.completed),
        ("in which a result names evidence", judged.names_evidence),
        ("behind a publication", judged.behind_publication),
    ];
    for (states, count) in reached {
        assert!(count > 0, "no state {states}: {report}");
    }
}
