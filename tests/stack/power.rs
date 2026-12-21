//! A loss of power behind one recorded update: the update's worker runs under `strace`, the
//! record is replayed on the update's directory by [`states`], and each crash state that the
//! model names behind each call is judged by the four rules of [`rules`]. `docs/VERIFICATION.md`
//! states the model, its bounds and what the case does not establish.
//!
//! The record stays in the case's temporary directory, beside the update's directory and outside
//! it, with the logs of the case's processes; the case prints counts and the calls behind broken
//! rules alone, by paths relative to the update's directory.

#[path = "power/rules.rs"]
mod rules;
#[path = "power/states.rs"]
mod states;

use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use factory_runtime::update::Request;
use rustix::process::{kill_process, Pid, Signal};

use super::common::{example, TempDir};
use super::{support, Process, DASHBOARD, POLL};
use states::Tree;

/// A working value: how long the recorded update may take from its request to its reply, and
/// its worker to end behind its signal.
const WAIT: Duration = Duration::from_secs(60);

/// The calls that `strace` keeps: each that makes, writes, cuts, links, renames or removes a
/// file or a directory, or syncs one. A name marked `?` may be absent from the platform.
const TRACED: &str = "trace=openat,?open,?creat,mkdirat,?mkdir,write,writev,linkat,?link,\
                      unlinkat,?unlink,?rmdir,fsync,fdatasync,ftruncate,?truncate,?renameat,\
                      ?renameat2,?rename,?symlinkat,?symlink,?mknodat,?mknod,?pwrite64,\
                      ?pwritev,?pwritev2,?fallocate,?copy_file_range,?sendfile,?sync_file_range";

/// The worker under `strace`, which kills it where it is itself killed.
struct Traced(Child);

impl Traced {
    fn start(root: &Path, out: &Path, namespace: &str) -> Traced {
        let log = fs::File::create(out.join("worker.log")).expect("open the worker's log");
        let child = Command::new("strace")
            .args(["-f", "-qq", "--kill-on-exit", "--seccomp-bpf", "-y", "-xx"])
            .args(["-s", "1048576", "-e", TRACED, "-o"])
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
        Traced(child)
    }

    /// Sends the worker SIGTERM, and waits for it and the recorder to end.
    fn end(mut self) {
        let id = self.0.id();
        let children = fs::read_to_string(format!("/proc/{id}/task/{id}/children"));
        let worker = children.expect("read the recorder's children");
        let worker = worker
            .split_whitespace()
            .next()
            .and_then(|pid| pid.parse().ok());
        let worker = Pid::from_raw(worker.expect("the worker's process id")).expect("a pid");
        kill_process(worker, Signal::TERM).expect("signal the worker");
        let until = Instant::now() + WAIT;
        while self.0.try_wait().expect("look at the recorder").is_none() {
            assert!(Instant::now() < until, "the worker did not end in time");
            std::thread::sleep(POLL);
        }
    }
}

impl Drop for Traced {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Whether `strace` stands on the `PATH` and traces a child here.
fn traces() -> bool {
    let mut probe = Command::new("strace");
    probe.args(["-f", "-qq", "-o", "/dev/null", "true"]);
    let probe = probe.stdout(Stdio::null()).stderr(Stdio::null()).status();
    probe.is_ok_and(|status| status.success())
}

/// The tree below `dir`, each path relative to it.
fn tree(dir: &Path) -> Tree {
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
            let file = kind
                .is_file()
                .then(|| fs::read(entry.path()).expect("read a file"));
            if kind.is_dir() {
                dirs.push((entry.path(), path.clone()));
            }
            tree.insert(path, file);
        }
    }
    tree
}

/// The recorded update: the shipped example, the owner's one answer and a result in the update's
/// own directory, which stands ahead of the worker. 0 crash states break a rule, and each count
/// of a rule's reach stands above 0. Rejects a stage's end told ahead of the sync of its
/// evidence, a verifier that reads the target ahead of its sync, a publication with a name above
/// it left open, and a record that does not replay to the directory behind the reply.
#[tokio::test]
#[ignore = "needs the stack that ./check.sh starts"]
async fn no_crash_state_of_a_recorded_update_breaks_a_rule() {
    if !traces() {
        eprintln!(
            "strace is absent or cannot trace a child here: the recorded update is passed over"
        );
        return;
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
    let before = tree(&root);
    let namespace = support::namespace(id);
    let _client = support::client(&namespace).await;
    let worker = Traced::start(&root, &out, &namespace);

    let started = Instant::now();
    let file = root.join("request.json");
    let file = file.to_str().expect("a UTF-8 path");
    let mut request = Process::start("request", &out, &namespace, &["request", file]);
    let instruction = root.join(format!("assignments/ada/{id}.md"));
    while !instruction.is_file() {
        assert!(started.elapsed() < WAIT, "no instruction in time");
        tokio::time::sleep(POLL).await;
    }
    let args = ["answer", "--request", id, "--as", "ada"];
    let mut answered = Process::start("answer", &out, &namespace, &args);
    assert!(answered.wait(started + WAIT).await.success());
    let status = request.wait(started + WAIT).await;
    assert!(status.success(), "request ended with {status}");
    worker.end();
    let after = tree(&root);

    let judging = Instant::now();
    let request = Request::read(&root.join("request.json")).expect("the request reads");
    fs::create_dir(out.join("judge")).expect("the judge's directory");
    let judge = rules::Judge {
        root: root.clone(),
        request,
        scratch: out.join("judge"),
        verifier: example("verify.sh"),
    };
    let record = fs::read_to_string(out.join("record")).expect("read the record");
    let root_name = root.to_str().expect("a UTF-8 path");
    let replay = states::replay(&record, root_name, &before, &after, &judge.names());
    let replay = replay.unwrap_or_else(|refused| panic!("the record is refused: {refused}"));
    let judged = judge.judge(&replay);
    let report = rules::report(&replay, &judged);
    println!("{report}judged in {:.1} s", judging.elapsed().as_secs_f64());
    assert!(judged.broken.is_empty(), "{report}");
    let reached = [
        judged.stands,
        judged.completed,
        judged.evidence,
        judged.published,
    ];
    assert!(
        reached.iter().all(|&count| count > 0),
        "a rule is not reached: {report}"
    );
}
