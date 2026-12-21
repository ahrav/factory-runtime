//! These tests run the whole of `./check.sh` on stand-ins of the programs it starts, to verify
//! what it reports and what it leaves behind: its status and the line that names a failure, the
//! processes and the files that remain, and the processes it did not start.
//!
//! A case's world holds a copy of the tree's files; stand-ins of `cargo`, of the PostgreSQL
//! programs and, for a case each, of `curl` and `uname`, ahead on the `PATH`; and a cache whose
//! archive holds stand-ins of the server's two programs, with the archive's sum in the place of
//! the platform's pinned sum in the copy.

use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{symlink, DirBuilderExt, PermissionsExt};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::{Duration, Instant};

#[allow(dead_code)]
mod common;

const FILES: [&str; 5] = [
    "check.sh",
    "rust-toolchain.toml",
    "Cargo.lock",
    "docs/VERSIONS.md",
    "stack/temporal.yaml",
];

/// The README's count of the command's ports; the frontend's is the second of them.
const PORTS: u16 = 10;

/// A working value: how long a run of the command on the stand-ins may take, where it takes
/// about a second on a quiet host. One that holds past this is killed and fails its test.
const RUN_WAIT: Duration = Duration::from_secs(120);

/// One script stands in for each program that check.sh starts, under that program's name, and
/// for `curl` where it fetches. It records each call, and `STAND_IN_CASE` names the one thing
/// that goes wrong in a case.
const STAND_IN: &str = r#"#!/bin/sh
name=$(basename "$0")
echo "$name $*" >>"$STAND_IN_WORLD/calls"
# What a case makes go wrong on the stack, for the ignored tests and for a command in their place.
on_the_stack() {
    echo "on $TEMPORAL_ADDRESS $TEMPORAL_NAMESPACE" >>"$STAND_IN_WORLD/calls"
    case $STAND_IN_CASE in
    test) exit 101 ;;
    interrupt) sleep 600 & wait ;;
    server)
        pid=$(cat "$STAND_IN_WORLD/server.pid") && kill "$pid"
        while kill -0 "$pid" 2>/dev/null; do sleep 0.05; done
        ;;
    esac
}
case "$name $*" in
*" --version") echo "$name (PostgreSQL) $STAND_IN_MAJOR.0" ;;
"initdb --show"*) echo "share_path=$STAND_IN_WORLD/share" >&2 ;;
"initdb "*)
    mkdir "$2" && : >"$2/postgresql.conf"
    for arg; do
        case $arg in --pwfile=*) cat "${arg#--pwfile=}" >>"$STAND_IN_WORLD/passwords" ;; esac
    done
    ;;
"pg_ctl "*" start")
    # The postmaster's stand-in works in the cluster's directory and outlives pg_ctl.
    cd "$2" && { sleep 600 >/dev/null 2>&1 & echo $! >postmaster.pid; }
    ;;
"pg_ctl "*" stop")
    # In the case teardown the stop fails and its postmaster runs on.
    [ "$STAND_IN_CASE" != teardown ] || exit 1
    pid=$(head -n 1 "$2/postmaster.pid") && kill "$pid" && rm "$2/postmaster.pid"
    # A postmaster that has ended and that no process has reaped works in no directory, where
    # kill -0 finds it for as long as it stands unreaped.
    while [ -d "/proc/$pid/cwd" ]; do sleep 0.05; done
    ;;
"cargo "*--list*) echo "a_stack_test: test" ;;
"cargo clippy"*) [ "$STAND_IN_CASE" != check ] || exit 101 ;;
"cargo "*--ignored*) on_the_stack ;;
"cargo bench"*)
    # A command in the place of the ignored tests records what the script handed it, and leaves
    # a file of its own in its temporary directory.
    echo "handed $FACTORY_RUNTIME_SERVER_PID $FACTORY_RUNTIME_CLUSTER $TMPDIR, where the server" \
        "is $(cat "$STAND_IN_WORLD/server.pid")" >>"$STAND_IN_WORLD/calls"
    : >"$TMPDIR/a-file-of-the-command"
    # In the case mount it leaves a file system mounted below that directory, with a file in it.
    [ "$STAND_IN_CASE" != mount ] ||
        { mkdir "$TMPDIR/m" && mount -t tmpfs t "$TMPDIR/m" && : >"$TMPDIR/m/f"; }
    on_the_stack
    ;;
"temporal-server "*)
    echo $$ >"$STAND_IN_WORLD/server.pid"
    [ "$STAND_IN_CASE" != password ] || { echo "password=$STACK_POSTGRES_PASSWORD"; exit 1; }
    exec "$STAND_IN_TEST" --exact stand_in_server
    ;;
"curl "*" https://"*)
    # The fetch writes the world's archive to the file that the word ahead of the URL names.
    for arg; do
        file=$last last=$arg
    done
    cp "$STAND_IN_WORLD/fetched" "$file"
    ;;
"curl "*) PATH=${PATH#*:} exec curl "$@" ;;
"uname "*)
    # bash runs a command substitution's one command in the substitution's own process, so this
    # script's parent is the command, and the TERM reaches it while it reads the platform.
    [ "$STAND_IN_CASE" != platform ] || kill -TERM "$PPID"
    PATH=${PATH#*:} exec uname "$@"
    ;;
esac
"#;

/// The server's stand-in: the archive's script starts this test binary on this one test, which
/// listens on the frontend's two ports and answers each HTTP request. Under `cargo test` the
/// ports are unset and it returns at once.
#[test]
fn stand_in_server() {
    let port = |name| std::env::var(name).ok().and_then(|port| port.parse().ok());
    let (Some(grpc), Some(http)) = (
        port("STACK_FRONTEND_PORT"),
        port("STACK_FRONTEND_HTTP_PORT"),
    ) else {
        return;
    };
    let listen = |port: u16| TcpListener::bind(("127.0.0.1", port)).expect("a free port");
    let _frontend = listen(grpc);
    for stream in listen(http).incoming() {
        let mut stream = stream.expect("a connection");
        let _ = stream.read(&mut [0; 1024]);
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n");
    }
}

struct World {
    dir: PathBuf,
    /// The parent of the command's scratch directory.
    tmp: PathBuf,
    archive: PathBuf,
    /// The address of the pinned archive in the server's release.
    url: String,
    base: u16,
    /// Processes under the names of the stack's two programs, which the command did not start.
    bystanders: Vec<Child>,
}

/// What a run of the command gave and what it left.
struct Run {
    status: ExitStatus,
    output: String,
    calls: String,
    passwords: String,
    /// Each process and scratch entry of the command's that remains, and each bystander it ended.
    left: Vec<String>,
    /// The count of the cache's entries.
    cached: usize,
    url: String,
    /// The directory of the world's PostgreSQL extensions.
    share: String,
    base: u16,
}

fn output(command: &mut Command) -> String {
    let output = command.output().expect("the program runs");
    assert!(output.status.success(), "{command:?}: {output:?}");
    String::from_utf8(output.stdout).expect("text")
}

/// Waits for `child` and returns its status. Once `limit` has passed it kills the child, and
/// `None` tells that it did not end by itself.
fn ends_within(child: &mut Child, limit: Duration) -> Option<ExitStatus> {
    let deadline = Instant::now() + limit;
    loop {
        if let Some(status) = child.try_wait().expect("the child's state") {
            return Some(status);
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A block of ports that are free on the loopback address, below the range that the kernel gives
/// to outgoing connections. Each case of each test process takes a block of its own.
fn free_base() -> u16 {
    static NEXT: AtomicU16 = AtomicU16::new(0);
    loop {
        let block = NEXT.fetch_add(1, Ordering::Relaxed);
        let base = 20000 + (std::process::id() % 100) as u16 * 100 + block * PORTS;
        if (base..base + PORTS).all(|port| TcpListener::bind(("127.0.0.1", port)).is_ok()) {
            return base;
        }
    }
}

fn world(case: &str) -> World {
    let name = format!("one_command-{}-{case}", std::process::id());
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(&name);
    fs::create_dir(&dir).expect("a new directory for the world");
    // The scratch directory's parent stands where a caller's does, since check.sh refuses a
    // TMPDIR with a character outside its set, which the path of a checkout can hold.
    let tmp = std::env::temp_dir().join(format!("factory-runtime-{name}"));
    DirBuilder::new()
        .mode(0o700)
        .create(&tmp)
        .expect("a new parent for the scratch directory");
    // The kernel names a process's directory by its path without symbolic links.
    let dir = dir.canonicalize().expect("the world's path");
    let tmp = tmp.canonicalize().expect("the parent's path");
    for sub in ["tree/docs", "tree/stack", "bin", "pack", "cache", "by"] {
        fs::create_dir_all(dir.join(sub)).expect("a directory of the world");
    }
    fs::create_dir_all(dir.join("share/extension")).expect("the share directory");
    fs::write(dir.join("share/extension/btree_gin.control"), "").expect("the extension");

    let stand_in = dir.join("bin/stand-in");
    fs::write(&stand_in, STAND_IN).expect("the stand-in");
    fs::set_permissions(&stand_in, fs::Permissions::from_mode(0o755)).expect("its mode");
    for name in ["cargo", "curl", "initdb", "pg_ctl", "postgres", "uname"] {
        symlink(&stand_in, dir.join("bin").join(name)).expect("a stand-in on the PATH");
    }
    for name in ["temporal-server", "temporal-sql-tool"] {
        symlink(&stand_in, dir.join("pack").join(name)).expect("a stand-in for the archive");
    }

    let tree = Path::new(env!("CARGO_MANIFEST_DIR"));
    let script = fs::read_to_string(tree.join("check.sh")).expect("check.sh");
    let pin = |name: &str| {
        let line = script.lines().find_map(|line| line.strip_prefix(name));
        line.unwrap_or_else(|| panic!("check.sh has no {name}"))
    };
    let (arch, sum) = match std::env::consts::ARCH {
        "aarch64" => ("arm64", pin("TEMPORAL_SHA256_LINUX_ARM64=")),
        "x86_64" => ("amd64", pin("TEMPORAL_SHA256_LINUX_AMD64=")),
        other => panic!("check.sh pins no archive for {other}"),
    };
    let version = pin("TEMPORAL_VERSION=");
    let name = format!("temporal_{version}_linux_{arch}.tar.gz");
    let url = format!("https://github.com/temporalio/temporal/releases/download/v{version}/{name}");
    let archive = dir.join("cache").join(name);
    let mut tar = Command::new("tar");
    tar.arg("-czf")
        .arg(&archive)
        .arg("-C")
        .arg(dir.join("pack"));
    output(tar.args(["temporal-server", "temporal-sql-tool"]));
    let stand_in_sum = output(Command::new("sha256sum").arg(&archive));
    for file in FILES {
        let text = fs::read_to_string(tree.join(file)).expect("a file of the tree");
        fs::write(
            dir.join("tree").join(file),
            text.replace(sum, &stand_in_sum[..64]),
        )
        .expect("the copy of a file");
    }

    // A shell under each program's name, held by its open input, so nothing is written and run.
    let bystanders = ["postgres", "temporal-server"].map(|name| {
        symlink("/bin/sh", dir.join("by").join(name)).expect("a bystander's name");
        Command::new(dir.join("by").join(name))
            .args(["-c", "read -r line"])
            .stdin(Stdio::piped())
            .spawn()
            .expect("a bystander")
    });
    World {
        dir,
        tmp,
        archive,
        url,
        base: free_base(),
        bystanders: bystanders.into(),
    }
}

/// Finds and ends the processes that work in one of the world's directories: those that the
/// command started, and theirs.
fn remaining(world: &World) -> Vec<String> {
    let mut found = Vec::new();
    for process in fs::read_dir("/proc").expect("/proc").flatten() {
        let Ok(directory) = fs::read_link(process.path().join("cwd")) else {
            continue;
        };
        if directory.starts_with(&world.dir) || directory.starts_with(&world.tmp) {
            let pid = process.file_name().to_string_lossy().into_owned();
            let line = fs::read_to_string(process.path().join("cmdline")).unwrap_or_default();
            let _ = Command::new("kill").args(["-KILL", &pid]).status();
            found.push(format!("the process {pid}: {}", line.replace('\0', " ")));
        }
    }
    found
}

impl World {
    /// Starts the command where `case` names what goes wrong, with its output in a file, so that
    /// a process it leaves holds no pipe of the test's. The words of `given` are the command's
    /// arguments: none for the gate, else the command it runs in the place of the ignored tests.
    fn start(&self, case: &str, trace: bool, given: &[&str]) -> Child {
        let output = File::create(self.dir.join("output")).expect("the output's file");
        let path = std::env::var("PATH").expect("a PATH");
        let mut command = Command::new(if case == "mount" { "unshare" } else { "bash" });
        command.args(IN_A_NAMESPACE.iter().filter(|_| case == "mount"));
        if trace {
            command.arg("-x");
        }
        command
            .arg(self.dir.join("tree/check.sh"))
            .args(given)
            .env_remove("RUSTC")
            .env("PATH", format!("{}:{path}", self.dir.join("bin").display()))
            .env("TMPDIR", &self.tmp)
            .env("FACTORY_RUNTIME_CACHE", self.dir.join("cache"))
            .env("FACTORY_RUNTIME_PORT_BASE", self.base.to_string())
            .env("STAND_IN_WORLD", &self.dir)
            .env("STAND_IN_CASE", case)
            .env("STAND_IN_MAJOR", if case == "major" { "16" } else { "17" })
            .env(
                "STAND_IN_TEST",
                std::env::current_exe().expect("this binary"),
            )
            .stdin(Stdio::null())
            .stdout(output.try_clone().expect("the output's file"))
            .stderr(output)
            .spawn()
            .expect("bash runs")
    }

    /// Sends the command a TERM once the tests run on the stack, and tells whether it did. A
    /// command that ends ahead of the tests gets none, and one that runs 60 s without them is
    /// killed, so that the world's end follows in each case.
    fn term_at_the_tests(&self, command: &mut Child) -> bool {
        let deadline = Instant::now() + Duration::from_secs(60);
        while command.try_wait().expect("the command's state").is_none() {
            let calls = fs::read_to_string(self.dir.join("calls")).unwrap_or_default();
            if calls.contains("\non ") {
                output(Command::new("kill").args(["-TERM", &command.id().to_string()]));
                return true;
            }
            if Instant::now() > deadline {
                let _ = command.kill();
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    }

    /// Waits for the command and removes the world. A command that does not end within
    /// [`RUN_WAIT`] is killed, and behind the world's end the test fails by that.
    fn end(mut self, mut command: Child) -> Run {
        let ended = ends_within(&mut command, RUN_WAIT);
        let mut left = remaining(&self);
        for entry in fs::read_dir(&self.tmp).expect("the parent").flatten() {
            left.push(format!("the scratch entry {:?}", entry.file_name()));
        }
        for bystander in &mut self.bystanders {
            if bystander.try_wait().expect("a bystander's state").is_some() {
                left.push("a process that the command did not start has ended".into());
            }
            let _ = bystander.kill();
            let _ = bystander.wait();
        }
        let read = |name| fs::read_to_string(self.dir.join(name)).unwrap_or_default();
        let (output, calls, passwords) = (read("output"), read("calls"), read("passwords"));
        let cached = fs::read_dir(self.dir.join("cache"))
            .expect("the cache")
            .count();
        let share = self.dir.join("share/extension").display().to_string();
        let _ = fs::remove_dir_all(&self.dir);
        let _ = fs::remove_dir_all(&self.tmp);
        let Some(status) = ended else {
            panic!("the command did not end within {RUN_WAIT:?} and was killed: {output}")
        };
        Run {
            status,
            output,
            calls,
            passwords,
            left,
            cached,
            url: self.url,
            share,
            base: self.base,
        }
    }
}

/// Runs the command to its end in a new world where `case` names what goes wrong.
fn run(case: &str, trace: bool) -> Run {
    let world = world(case);
    let _taken = (case == "port").then(|| {
        TcpListener::bind(("127.0.0.1", world.base + 5)).expect("the port that the case takes")
    });
    let fetched = world.dir.join("fetched");
    match case {
        "extension" => {
            fs::remove_file(world.dir.join("share/extension/btree_gin.control")).expect("no file");
        }
        "fetch" | "fetched" => fs::rename(&world.archive, &fetched).expect("an empty cache"),
        _ => {}
    }
    if case == "archive" || case == "fetched" {
        let path = if case == "archive" {
            &world.archive
        } else {
            &fetched
        };
        let mut archive = OpenOptions::new().append(true).open(path);
        archive
            .as_mut()
            .expect("the archive")
            .write_all(b"x")
            .expect("one more byte");
    }
    let command = world.start(case, trace, &[]);
    world.end(command)
}

/// Asserts P2 of a run: 0 processes and scratch entries of its own remain, the processes it did
/// not start run on, and the cache holds `cached` entries.
fn left_nothing(case: &str, run: &Run, cached: usize) {
    assert!(
        run.left.is_empty(),
        "{case} left {:?}: {}",
        run.left,
        run.output
    );
    assert_eq!(
        run.cached, cached,
        "{case}, the cache's entries: {}",
        run.output
    );
}

/// A postmaster that has ended stays in the kernel's table until its parent reaps it. The
/// stand-in's own postmaster outlives `pg_ctl`, so its parent is the host's first process, or a
/// container's, which may reap no process it did not start. Here the test is the parent and
/// reaps nothing until the stop has ended.
#[test]
fn the_stand_in_of_pg_ctl_stops_a_postmaster_that_no_process_reaps() {
    let name = format!("one_command-{}-unreaped", std::process::id());
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let cluster = dir.join("cluster");
    fs::create_dir(&dir).expect("a new directory for the case");
    fs::create_dir(&cluster).expect("the cluster's directory");
    fs::write(dir.join("pg_ctl"), STAND_IN).expect("the stand-in");
    let mut postmaster = Command::new("sleep")
        .arg("600")
        .current_dir(&cluster)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("a postmaster");
    fs::write(
        cluster.join("postmaster.pid"),
        format!("{}\n", postmaster.id()),
    )
    .expect("the postmaster's record");
    // The words are those of check.sh's cleanup.
    let mut stop = Command::new("sh")
        .arg(dir.join("pg_ctl"))
        .arg("-D")
        .arg(&cluster)
        .args(["-m", "fast", "-w", "stop"])
        .env("STAND_IN_WORLD", &dir)
        .spawn()
        .expect("the stand-in runs");
    let stopped = ends_within(&mut stop, Duration::from_secs(10));
    // The postmaster has its TERM from the stop; the kill covers a stop that sent none.
    let _ = postmaster.kill();
    let ended = postmaster.wait().expect("the postmaster ends");
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(
        stopped.and_then(|status| status.code()),
        Some(0),
        "the stop did not end while its postmaster stood unreaped"
    );
    assert_eq!(ended.signal(), Some(15), "the stop ended the postmaster");
}

#[test]
fn a_passing_run_ends_at_0_with_the_ignored_tests_run_and_leaves_nothing() {
    let run = run("pass", false);
    assert_eq!(run.status.code(), Some(0), "{}", run.output);
    assert!(run.output.contains("check.sh: passed"), "{}", run.output);
    let tests = format!(
        "cargo test --workspace --all-features --locked -- --ignored --show-output\n\
         on 127.0.0.1:{} factory-runtime-check\n",
        run.base + 1
    );
    assert!(run.calls.contains(&tests), "{}", run.calls);
    left_nothing("pass", &run, 1);
}

#[test]
fn a_run_on_an_empty_cache_fetches_the_archive_from_its_release_and_caches_it() {
    let run = run("fetch", false);
    assert_eq!(run.status.code(), Some(0), "{}", run.output);
    assert!(
        run.calls.contains(&format!(" {}\n", run.url)),
        "{}",
        run.calls
    );
    left_nothing("fetch", &run, 1);
}

#[test]
fn each_failing_step_ends_above_0_with_its_line_last_and_leaves_nothing() {
    // The case, its status, the end of its line (PORT stands for the taken port and SHARE for the
    // world's extension directory), whether the stack started, and the cache's entries behind it.
    #[rustfmt::skip]
    let cases = [
        ("check", 101, "the three checks", false, 1),
        ("test", 101, "the ignored tests failed", true, 1),
        ("server", 1, "the server ended during the tests", true, 1),
        ("major", 1, "initdb is of PostgreSQL 16, where the pin is 17", false, 1),
        ("extension", 1, "btree_gin is not installed under SHARE", false, 1),
        ("port", 1, "the port PORT is taken", false, 1),
        ("fetched", 1, "is not at its pinned sha256", false, 0),
        ("archive", 1, "is not at its pinned sha256; it is removed", false, 0),
    ];
    for (case, status, line, started, cached) in cases {
        let run = run(case, false);
        assert_eq!(run.status.code(), Some(status), "{case}: {}", run.output);
        let line = line.replace("PORT", &(run.base + 5).to_string());
        let line = line.replace("SHARE", &run.share);
        let last = run
            .output
            .lines()
            .rfind(|line| line.starts_with("check.sh: "));
        assert!(
            last.is_some_and(|last| last.ends_with(&line)),
            "{case} does not end on {line:?}: {}",
            run.output
        );
        assert_eq!(
            run.calls.contains("initdb -D"),
            started,
            "{case}: {}",
            run.calls
        );
        let tested = run.calls.contains("--ignored --show-output");
        assert_eq!(tested, started, "{case}: {}", run.calls);
        left_nothing(case, &run, cached);
    }
}

#[test]
fn the_password_is_made_for_each_run_and_stands_in_no_line_of_the_output() {
    // The server's stand-in prints the password it was given and ends; the second run traces.
    let runs = [run("password", false), run("password", true)];
    for run in &runs {
        assert_eq!(run.status.code(), Some(1), "{}", run.output);
        // 128 bits are 32 hexadecimal digits.
        let password = run.passwords.trim_end();
        assert!(
            password.len() >= 32,
            "a password of {} characters",
            password.len()
        );
        assert!(run.output.contains("password=<password>"), "{}", run.output);
        assert!(
            !run.output.contains(password),
            "the output holds the password"
        );
        assert!(
            !run.calls.contains(password),
            "a command line holds the password"
        );
        left_nothing("password", run, 1);
    }
    assert_ne!(
        runs[0].passwords, runs[1].passwords,
        "two runs, one password"
    );
}

#[test]
fn a_term_ends_the_command_by_it_and_leaves_nothing() {
    // The test sends the TERM once the tests run on the stack (interrupt), and uname's stand-in
    // sends it while the command reads the platform, ahead of the stack (platform).
    for case in ["interrupt", "platform"] {
        let world = world(case);
        let mut command = world.start(case, false, &[]);
        let sent = case == "platform" || world.term_at_the_tests(&mut command);
        let run = world.end(command);
        assert!(sent, "{case}: the tests did not start: {}", run.output);
        assert_eq!(run.status.signal(), Some(15), "{case}: {}", run.output);
        assert_eq!(
            run.calls.contains("initdb -D"),
            case == "interrupt",
            "{}",
            run.calls
        );
        left_nothing(case, &run, 1);
    }
}

/// The command that `./bench.sh` hands the script, which the stand-in of `cargo` runs.
const GIVEN: [&str; 5] = ["cargo", "bench", "--locked", "--bench", "workload"];

/// Runs the script with the command [`GIVEN`] to its end in a new world, where `case` names
/// what goes wrong.
fn run_given(case: &str) -> Run {
    let world = world(&format!("given-{case}"));
    let command = world.start(case, false, &GIVEN);
    world.end(command)
}

/// A first word that starts with `-` is refused as no command's name, behind the stack's
/// start and ahead of `setsid`, which would take it as an option of its own: the script ends at
/// status 1 on the refusal and leaves nothing. Rejects a seam that hands `setsid` the word,
/// whose `--version` ends the script at status 0 with no command run.
#[test]
fn a_command_given_whose_first_word_starts_with_a_dash_is_refused() {
    let world = world("given-option");
    let command = world.start("pass", false, &["--version"]);
    let run = world.end(command);
    assert_eq!(run.status.code(), Some(1), "{}", run.output);
    let refusal = "check.sh: the command --version starts with -, which no command's name does";
    assert_eq!(last_line(&run), refusal);
    left_nothing("an option given", &run, 1);
}

/// The last line of the script's own in the output of `run`.
fn last_line(run: &Run) -> &str {
    let own = |line: &&str| line.starts_with("check.sh: ");
    let last = run.output.lines().rfind(own);
    last.unwrap_or_else(|| panic!("the script printed no line: {}", run.output))
}

/// Given a command, the script runs it on the stack in the place of the ignored tests, with
/// the address and the namespace they get, the server's process id, the cluster's directory and
/// the scratch directory as its temporary directory, and its status is the script's. Rejects a
/// seam that runs the ignored tests as well, one that hands the command another process id or
/// directory, and one that leaves the command the caller's temporary directory, where the file
/// it leaves would stay.
#[test]
fn a_command_given_runs_on_the_stack_in_the_place_of_the_ignored_tests_and_leaves_nothing() {
    let run = run_given("pass");
    assert_eq!(run.status.code(), Some(0), "{}", run.output);
    assert_eq!(last_line(&run), "check.sh: passed");
    let tests = "--ignored --show-output";
    assert!(!run.calls.contains(tests), "{}", run.calls);
    let address = format!("\non 127.0.0.1:{} factory-runtime-check\n", run.base + 1);
    assert!(run.calls.contains(&address), "{}", run.calls);
    let line = |start: &str| {
        let line = run.calls.lines().find(|line| line.starts_with(start));
        line.unwrap_or_else(|| panic!("no call {start}: {}", run.calls))
    };
    // The cluster is the directory that pg_ctl started, and the scratch directory its parent.
    let cluster = line("pg_ctl -D ").split(' ').nth(2).expect("the cluster");
    let scratch = cluster.strip_suffix("/cluster").expect("the scratch");
    let handed: Vec<&str> = line("handed ").split(' ').collect();
    let server = handed.last().expect("the server's process id");
    let expected = format!("handed {server} {cluster} {scratch}, where the server is {server}");
    assert_eq!(line("handed "), expected);
    left_nothing("a command given", &run, 1);
}

/// Behind a command given the script ends with the first that failed of the command's status,
/// the server's end and the teardown. Rejects a seam that passes behind a command that
/// failed, one that passes where the server ended behind a command that passed, and a teardown
/// whose failure behind both leaves the script at status 0.
#[test]
fn behind_a_command_given_the_script_ends_with_the_first_failure_of_command_server_and_teardown() {
    // The case, its status and the end of the script's last line.
    #[rustfmt::skip]
    let cases = [
        ("test", 101, "the command cargo bench failed"),
        ("server", 1, "the server ended during the command cargo bench"),
        ("teardown", 1, "did not stop; its directory stays"),
    ];
    for (case, status, line) in cases {
        let run = run_given(case);
        assert_eq!(run.status.code(), Some(status), "{case}: {}", run.output);
        let last = last_line(&run);
        assert!(
            last.ends_with(line),
            "{case} ends on {last:?}: {}",
            run.output
        );
        if case == "teardown" {
            // The command passed and the server ran on; the cluster that did not stop stays.
            assert!(run.output.contains("check.sh: passed"), "{}", run.output);
            let stays = |left: &String| left.starts_with("the scratch entry");
            assert!(run.left.iter().any(stays), "{case} left {:?}", run.left);
        } else {
            left_nothing(case, &run, 1);
        }
    }
}

/// The script in a user namespace with a mount namespace of its own, where a shell behind it says
/// whether the file under the case's mount stands, and unmounts it ahead of the namespace's end.
#[rustfmt::skip]
const IN_A_NAMESPACE: [&str; 7] = ["--user", "--map-root-user", "--mount", "bash", "-c", r#"
bash "$@"; status=$? mount=$(echo "$TMPDIR"/*/m)
[ ! -f "$mount/f" ] || echo "the file under the mount stands"
umount "$mount"; exit $status"#, "bash"];

/// Where the command given leaves a file system mounted below the scratch directory, the
/// teardown removes nothing of the directory, names it, and ends the script at 1, and the file
/// under the mount stands behind it; passed over where the host refuses the namespace. Rejects a
/// teardown that removes the directory across the mount, deleting the file.
#[test]
fn a_scratch_directory_with_a_mount_below_it_is_left_and_named() {
    let run = run_given("mount");
    if run.output.starts_with("unshare: ") {
        return eprintln!("passed over, the host refuses it: {}", run.output);
    }
    assert_eq!(run.status.code(), Some(1), "{}", run.output);
    let named = "was not removed, since a file system is mounted at it or below it";
    assert!(last_line(&run).ends_with(named), "{}", run.output);
    let stands = run.output.contains("the file under the mount stands");
    assert!(stands, "{}", run.output);
}

/// The teardown's reading of the list of mounts, the function `unmounted` as it stands in the
/// script, over the lists of `common::mount_lists` on its input, for directories it makes, and over
/// a mount below a directory spelled with two leading slashes; on every host. Rejects the readings
/// that the drop's case of `tests/workload.rs` names, and one that compares the directory as bash
/// spells it, with the two slashes the kernel's list never writes.
#[test]
fn the_teardown_reads_a_list_of_mounts_as_naming_one_at_the_directory_or_below_it() {
    let script = fs::read_to_string("check.sh").expect("the script");
    let start = script.find("\nunmounted() {\n").expect("the function");
    let end = start + script[start..].find("\n}\n").expect("its end") + 3;
    let dir = common::TempDir::new();
    let base = fs::canonicalize(dir.path()).expect("the case's directory");
    let named_as = |at: &str, list: &str| {
        let list_file = File::open(dir.write("list", list)).expect("the list");
        let read = format!("{}unmounted \"$1\"", &script[start..end]);
        let mut shell = Command::new("bash");
        shell.args(["-c", &read, "bash", at]).stdin(list_file);
        shell.status().expect("bash runs").code()
    };
    let lists = common::mount_lists(base.to_str().expect("a path in UTF-8"));
    for (at, list, named) in &lists {
        fs::create_dir_all(at).expect("the directory");
        assert_eq!(named_as(at, list), Some(*named as i32), "{at} in\n{list}");
    }
    let (at, list) = (format!("/{}", lists[1].0), &lists[1].1);
    assert_eq!(named_as(&at, list), Some(1), "{at} in\n{list}");
}

/// The same function under a locale of UTF-8, which the script hands it from its caller, over a
/// list that names a mount at a directory whose name holds the byte E9, no character of UTF-8,
/// beside the character `é` of two bytes: it reads the directory as mounted, since the kernel's
/// list writes those bytes as they stand; passed over where the host holds no locale of UTF-8.
/// Rejects a reading that builds the kernel's spelling of the name one character of the caller's
/// locale at a time.
#[test]
fn the_teardown_reads_a_name_outside_the_callers_locale_as_mounted() {
    let locales = Command::new("locale").arg("-a").output();
    let locales = locales.map(|out| String::from_utf8_lossy(&out.stdout).into_owned());
    let utf8 = |name: &&str| {
        let name = name.to_ascii_lowercase();
        name.ends_with(".utf8") || name.ends_with(".utf-8")
    };
    let Some(locale) = locales
        .as_deref()
        .unwrap_or("")
        .lines()
        .find(utf8)
        .map(str::to_owned)
    else {
        return eprintln!("passed over, the host holds no locale of UTF-8");
    };
    let script = fs::read_to_string("check.sh").expect("the script");
    let start = script.find("\nunmounted() {\n").expect("the function");
    let end = start + script[start..].find("\n}\n").expect("its end") + 3;
    let dir = common::TempDir::new();
    let base = fs::canonicalize(dir.path()).expect("the case's directory");
    let at = base.join(std::ffi::OsStr::from_bytes(b"x\xe9\xc3\xa9y"));
    fs::create_dir(&at).expect("the directory");
    let mut list =
        b"22 1 259:1 / / rw,relatime shared:1 - ext4 /dev/root rw\n36 22 0:40 / ".to_vec();
    list.extend_from_slice(at.as_os_str().as_bytes());
    list.extend_from_slice(b" rw - tmpfs t rw\n");
    let list_path = dir.path().join("list");
    fs::write(&list_path, &list).expect("the list");
    let read = format!("{}unmounted \"$1\"", &script[start..end]);
    let mut shell = Command::new("bash");
    shell
        .args(["-c", &read, "bash"])
        .arg(&at)
        .env("LC_ALL", &locale);
    let status = shell
        .stdin(File::open(&list_path).expect("the list"))
        .status();
    let shown = String::from_utf8_lossy(&list);
    assert_eq!(
        status.expect("bash runs").code(),
        Some(1),
        "{locale}: {shown}"
    );
}
