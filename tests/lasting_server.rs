//! `stack/keep.sh`: a Temporal server on a database of its own that holds its state behind a kill.
//! The case takes PostgreSQL's programs from the PATH, as `./check.sh` does.

mod common;

use common::TempDir;
use std::net::TcpListener;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

const KEEP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/stack/keep.sh");
/// `init` lays this many listeners behind its base.
const PORTS: u16 = 10;
const BOUND: Duration = Duration::from_secs(90);

/// The first base from 20000 on whose ports are all free.
fn free_base() -> u16 {
    (20_000..32_000)
        .step_by(usize::from(PORTS))
        .find(|base| {
            (*base..base + PORTS).all(|port| TcpListener::bind(("127.0.0.1", port)).is_ok())
        })
        .expect("ten free ports in a row")
}

fn keep(command: &str, dir: &Path, more: &[&str]) -> Output {
    Command::new(KEEP)
        .arg(command)
        .arg(dir)
        .args(more)
        .output()
        .expect("keep.sh runs")
}

/// A foreground command in a process group of its own, which the drop kills whole.
struct Part(Child);

impl Part {
    fn start(command: &str, dir: &Path) -> Self {
        let child = Command::new(KEEP)
            .arg(command)
            .arg(dir)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .expect("keep.sh starts");
        Self(child)
    }
}

impl Drop for Part {
    fn drop(&mut self) {
        let _ = Command::new("kill")
            .args(["-KILL", "--", &format!("-{}", self.0.id())])
            .status();
        let _ = self.0.wait();
    }
}

/// Registers `name` until the server answers, and returns that answer.
fn register(dir: &Path, name: &str) -> Output {
    let start = Instant::now();
    loop {
        let out = keep("namespace", dir, &[name]);
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        if out.status.success() || said.contains("already") {
            return out;
        }
        assert!(start.elapsed() < BOUND, "the server did not answer: {said}");
        std::thread::sleep(Duration::from_millis(500));
    }
}

#[test]
#[ignore = "needs PostgreSQL's programs and the pinned server; ./check.sh runs it"]
fn a_kept_server_holds_its_namespace_behind_a_kill_of_the_server_and_of_the_database() {
    let temp = TempDir::new();
    let dir = temp.path().join("server");
    let base = free_base().to_string();
    let made = keep("init", &dir, &[&base]);
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let again = keep("init", &dir, &[&base]);
    assert_eq!(
        again.status.code(),
        Some(1),
        "a directory that stands is refused"
    );

    // The server starts ahead of the database and waits for it.
    let server = Part::start("server", &dir);
    let database = Part::start("postgres", &dir);
    let first = register(&dir, "decisions");
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    drop(server);
    drop(database);

    let _database = Part::start("postgres", &dir);
    let _server = Part::start("server", &dir);
    let second = register(&dir, "decisions");
    assert_eq!(
        second.status.code(),
        Some(1),
        "the namespace stands behind the kill"
    );

    let dump = temp.path().join("dump.gz");
    let dumped = keep("dump", &dir, &[dump.to_str().unwrap()]);
    assert!(
        dumped.status.success(),
        "{}",
        String::from_utf8_lossy(&dumped.stderr)
    );
    let text = Command::new("gzip")
        .arg("-dc")
        .arg(&dump)
        .output()
        .unwrap()
        .stdout;
    let text = String::from_utf8_lossy(&text);
    assert!(text.contains("\\connect temporal_visibility") && text.contains("decisions"));

    // The dump goes into a new directory ahead of its server's first start, and into no other.
    let file = dump.to_str().unwrap();
    let used = keep("load", &dir, &[file]);
    let said = String::from_utf8_lossy(&used.stderr).into_owned();
    assert_eq!(used.status.code(), Some(1), "{said}");
    assert!(said.contains("a server has started"), "{said}");
    let further = temp.path().join("further");
    let made = keep("init", &further, &[&free_base().to_string()]);
    assert!(made.status.success());
    let _further_database = Part::start("postgres", &further);
    let loaded = keep("load", &further, &[file]);
    let said = String::from_utf8_lossy(&loaded.stderr).into_owned();
    assert!(loaded.status.success(), "{said}");
    let _further_server = Part::start("server", &further);
    let stood = register(&further, "decisions");
    assert_eq!(
        stood.status.code(),
        Some(1),
        "the namespace came with the dump"
    );

    let env = keep("env", &dir, &["decisions"]);
    let port = base.parse::<u16>().unwrap() + 1;
    assert!(String::from_utf8_lossy(&env.stdout).starts_with(&format!(
        "TEMPORAL_ADDRESS=127.0.0.1:{port}\nTEMPORAL_NAMESPACE=decisions\n"
    )));
}
