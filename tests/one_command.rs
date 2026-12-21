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
use std::os::unix::fs::{symlink, DirBuilderExt, PermissionsExt};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::{Duration, Instant};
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
    pid=$(head -n 1 "$2/postmaster.pid") && kill "$pid" && rm "$2/postmaster.pid"
    # A postmaster that has ended and that no process has reaped works in no directory, where
    # kill -0 finds it for as long as it stands unreaped.
    while [ -d "/proc/$pid/cwd" ]; do sleep 0.05; done
    ;;
"cargo "*--list*) echo "a_stack_test: test" ;;
"cargo clippy"*) [ "$STAND_IN_CASE" != check ] || exit 101 ;;
"cargo "*--ignored*)
    echo "on $TEMPORAL_ADDRESS $TEMPORAL_NAMESPACE" >>"$STAND_IN_WORLD/calls"
    case $STAND_IN_CASE in
    test) exit 101 ;;
    interrupt) sleep 600 & wait ;;
    server)
        pid=$(cat "$STAND_IN_WORLD/server.pid") && kill "$pid"
        while kill -0 "$pid" 2>/dev/null; do sleep 0.05; done
        ;;
    esac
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
/// ports are unset and it returns at once. The registration is the one POST: the case
/// `namespace` refuses it, `redirect` redirects it, and in `ended` the server ends behind it.
#[test]
fn stand_in_server() {
    let port = |name| std::env::var(name).ok().and_then(|port| port.parse().ok());
    let (Some(grpc), Some(http)) = (
        port("STACK_FRONTEND_PORT"),
        port("STACK_FRONTEND_HTTP_PORT"),
    ) else {
        return;
    };
    let case = std::env::var("STAND_IN_CASE").unwrap_or_default();
    let listen = |port: u16| TcpListener::bind(("127.0.0.1", port)).expect("a free port");
    let _frontend = listen(grpc);
    for stream in listen(http).incoming() {
        let mut stream = stream.expect("a connection");
        let mut request = [0; 1024];
        let _ = stream.read(&mut request);
        let registration = request.starts_with(b"POST");
        let answer: &[u8] = if registration && case == "namespace" {
            b"HTTP/1.1 500 Internal Server Error\r\ncontent-length: 2\r\n\r\n{}"
        } else if registration && case == "redirect" {
            b"HTTP/1.1 302 Found\r\nlocation: /\r\ncontent-length: 0\r\n\r\n"
        } else {
            b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n{}"
        };
        let _ = stream.write_all(answer);
        if registration && case == "ended" {
            return;
        }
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
    /// The standard output alone; `output` is the error stream.
    stdout: String,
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

    let tree = common::tree();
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
    /// Starts the command where `case` names what goes wrong, with its standard output and its
    /// error stream in files of their own, so that a process it leaves holds no pipe of the
    /// test's. The words of `given` are the command's arguments: none for the gate, `stack` for
    /// the stack alone.
    fn start(&self, case: &str, trace: bool, given: &[&str]) -> Child {
        let stdout = File::create(self.dir.join("stdout")).expect("the standard output's file");
        let output = File::create(self.dir.join("output")).expect("the output's file");
        let path = std::env::var("PATH").expect("a PATH");
        // In a case `no-<program>`, the caller's PATH less that program, and no stand-in of it.
        let path = match case.strip_prefix("no-") {
            Some(program) => {
                let _ = fs::remove_file(self.dir.join("bin").join(program));
                self.without(program, &path)
            }
            None => path,
        };
        let mut command = Command::new("bash");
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
            .stdout(stdout)
            .stderr(output)
            .spawn()
            .expect("bash runs")
    }

    /// A directory of links to the programs of the directories of `path`, the first of each name
    /// as a search of `path` finds it, save `name`, and returns it as a PATH.
    fn without(&self, name: &str, path: &str) -> String {
        let links = self.dir.join("path");
        fs::create_dir(&links).expect("the directory of the links");
        // The absolute directories alone, and their executable entries, as bash searches them.
        for dir in path.split(':').filter(|dir| dir.starts_with('/')) {
            for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
                let link = links.join(entry.file_name());
                let executable = fs::metadata(entry.path())
                    .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0);
                if executable && entry.file_name() != name && fs::symlink_metadata(&link).is_err() {
                    symlink(entry.path(), link).expect("a link to a program");
                }
            }
        }
        links.display().to_string()
    }

    /// Sends the command the signal `signal` once the world's file `file` holds `text`, and
    /// tells whether it did. A command that ends ahead of the text gets none, and one that runs
    /// 60 s without it is killed, so that the world's end follows in each case.
    fn signal_when(&self, command: &mut Child, signal: &str, file: &str, text: &str) -> bool {
        let deadline = Instant::now() + Duration::from_secs(60);
        while command.try_wait().expect("the command's state").is_none() {
            let held = fs::read_to_string(self.dir.join(file)).unwrap_or_default();
            if held.contains(text) {
                let signal = format!("-{signal}");
                output(Command::new("kill").args([&signal, &command.id().to_string()]));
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
        let stdout = read("stdout");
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
            stdout,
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

/// Asserts that the last of the command's own lines on its error stream ends with `line`.
fn ends_on(case: &str, run: &Run, line: &str) {
    let last = run
        .output
        .lines()
        .rfind(|line| line.starts_with("check.sh: "));
    assert!(
        last.is_some_and(|last| last.ends_with(line)),
        "{case} does not end on {line:?}: {}",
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
        ("port", 1, "the port PORT is taken; name the first of 10 free ports in FACTORY_RUNTIME_PORT_BASE", false, 1),
        ("fetched", 1, "is not at its pinned sha256", false, 0),
        ("archive", 1, "is not at its pinned sha256; it is removed", false, 0),
    ];
    for (case, status, line, started, cached) in cases {
        let run = run(case, false);
        assert_eq!(run.status.code(), Some(status), "{case}: {}", run.output);
        // The first PORT alone: the port's line names a variable with the word in it as well.
        let line = line.replacen("PORT", &(run.base + 5).to_string(), 1);
        let line = line.replace("SHARE", &run.share);
        ends_on(case, &run, &line);
        assert_eq!(
            run.calls.contains("initdb -D"),
            started,
            "{case}: {}",
            run.calls
        );
        let tested = run.calls.contains("--ignored --show-output");
        assert_eq!(tested, started, "{case}: {}", run.calls);
        // A wrong prerequisite and a taken port are named ahead of the three checks and every build.
        // Rejects a command that runs the checks ahead of the prerequisites or the ports.
        if matches!(case, "major" | "extension" | "port") {
            assert!(!run.calls.contains("cargo "), "{case}: {}", run.calls);
        }
        left_nothing(case, &run, cached);
    }
}

/// The programs that the last three of the README's prerequisites name: each word between
/// backquotes that is made of small letters, digits and `_` alone, less `bash`, the shell that
/// runs the command, and `btree_gin`, the module.
fn listed_programs(readme: &str) -> Vec<&str> {
    let (_, list) = readme
        .split_once("\nThe prerequisites of `./check.sh`:\n\n")
        .expect("the README lists the prerequisites");
    let (list, _) = list.split_once("\n\n").expect("a blank line ends the list");
    let items: Vec<&str> = list.split("\n- ").collect();
    let last = &items[items.len().saturating_sub(3)..];
    let words = last
        .iter()
        .flat_map(|item| item.split('`').skip(1).step_by(2));
    let program = |word: &&str| {
        let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
        !word.is_empty() && word.chars().all(plain) && !["bash", "btree_gin"].contains(word)
    };
    let mut programs: Vec<&str> = words.filter(program).collect();
    programs.sort_unstable();
    programs.dedup();
    programs
}

/// Each program of the README's list: on a PATH without it the command names it and the next
/// step, ahead of the three checks and every build. Rejects a command whose two first steps
/// leave a program of the list unchecked, and one that runs the checks first.
#[test]
fn each_missing_program_of_the_readmes_list_is_named_ahead_of_every_build() {
    let readme = fs::read_to_string(common::tree().join("README.md")).expect("read the README");
    let programs = listed_programs(&readme);
    // The list of the ticket that moved the step named 12, and C17 added `find` and `cmp`; a
    // later one names no fewer.
    assert!(
        programs.len() >= 14 && programs.contains(&"cmp"),
        "the README names {programs:?}"
    );
    for program in programs {
        let case = format!("no-{program}");
        let run = run(&case, false);
        assert_eq!(run.status.code(), Some(1), "{case}: {}", run.output);
        let line =
            format!("the program {program} is not on the PATH; the README lists the prerequisites");
        ends_on(&case, &run, &line);
        assert!(!run.calls.contains("initdb -D"), "{case}: {}", run.calls);
        assert!(!run.calls.contains("cargo "), "{case}: {}", run.calls);
        left_nothing(&case, &run, 1);
    }
}

/// A binary that Cargo reuses from another copy of the tree reads the tree named to the run: the
/// test of the README's list, run with an empty tree named, fails on reading the README.
#[test]
fn the_tests_read_the_tree_that_cargo_names_to_the_run() {
    let empty = common::TempDir::new();
    let name = "each_missing_program_of_the_readmes_list_is_named_ahead_of_every_build";
    let ran = Command::new(std::env::current_exe().expect("the test binary's path"))
        .args(["--exact", name])
        .env("CARGO_MANIFEST_DIR", empty.path())
        .output()
        .expect("the test binary runs");
    let printed = String::from_utf8_lossy(&ran.stdout);
    assert!(printed.contains("read the README"), "{printed}");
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
            !run.output.contains(password) && !run.stdout.contains(password),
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
        let sent = case == "platform" || world.signal_when(&mut command, "TERM", "calls", "\non ");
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

/// Whether this process ignores the signal of number `signal`. The command it starts then
/// ignores the signal as well, since a shell cannot trap a signal that it was started to
/// ignore: `./check.sh` starts `cargo test` in the background, where an INT is ignored.
fn ignored(signal: i32) -> bool {
    let status = fs::read_to_string("/proc/self/status").expect("this process's status");
    let mask = status
        .lines()
        .find_map(|line| line.strip_prefix("SigIgn:"))
        .expect("the status names the ignored signals");
    let mask = u64::from_str_radix(mask.trim(), 16).expect("a mask of signals");
    mask >> (signal - 1) & 1 == 1
}

/// With the first word `stack` the command checks the prerequisites, starts the stack, registers
/// the namespace `default` by one call on the frontend's HTTP port, prints the README's line for
/// another shell as its one line on the standard output, and serves: it calls no cargo, and a
/// HUP, an INT or a TERM ends it by the signal with nothing left. The line is the one that the
/// README shows and that the README's script holds. Rejects a command that ends behind the
/// line, one that prints anything else on the standard output, one that runs the checks or the
/// tests, one that skips the prerequisites or registers no namespace, one that leaves the stack
/// behind a signal, one that ignores one of the three while it serves, a README whose script names
/// another server than the line, and a line whose port is not the frontend's at the command's
/// default port base.
#[test]
fn the_word_stack_serves_the_stack_alone_until_a_signal_and_leaves_nothing() {
    let readme = fs::read_to_string(common::tree().join("README.md")).expect("read the README");
    let lines = readme
        .lines()
        .filter_map(|line| line.strip_prefix("    export TEMPORAL_ADDRESS="));
    let [shown, scripts] = lines.collect::<Vec<_>>()[..] else {
        panic!("the README holds the line once where it shows it and once in its script");
    };
    assert_eq!(shown, scripts, "the script's line is the line shown");
    // The frontend's port at the default port base of check.sh, which the README's line names.
    let script = fs::read_to_string(common::tree().join("check.sh")).expect("read check.sh");
    let default = script
        .lines()
        .find_map(|line| line.strip_prefix("PORT_BASE=${FACTORY_RUNTIME_PORT_BASE:-"))
        .and_then(|base| base.strip_suffix('}')?.parse::<u16>().ok())
        .expect("check.sh has a default port base");
    let frontend = (default + 1).to_string();
    for (signal, number) in [("HUP", 1), ("INT", 2), ("TERM", 15)] {
        if ignored(number) {
            println!("this process ignores {signal}, and so would the command: left out");
            continue;
        }
        let world = world(&format!("stack-{signal}"));
        // The README's line, at the world's port base for the command's default.
        let port = (world.base + 1).to_string();
        let line = format!(
            "export TEMPORAL_ADDRESS={}\n",
            shown.replace(&frontend, &port)
        );
        let registered = format!("http://127.0.0.1:{}/api/v1/namespaces\n", world.base + 3);
        let mut command = world.start("stack", false, &["stack"]);
        let served = world.signal_when(&mut command, signal, "stdout", &line);
        let run = world.end(command);
        assert!(
            served,
            "{signal}: the command did not serve: {}",
            run.output
        );
        assert_eq!(run.status.signal(), Some(number), "{}", run.output);
        assert_eq!(run.stdout, line, "{}", run.output);
        assert!(run.calls.contains("initdb --show"), "{}", run.calls);
        assert!(run.calls.contains("initdb -D"), "{}", run.calls);
        assert!(run.calls.contains(&registered), "{}", run.calls);
        let body = r#"{"namespace":"default","workflowExecutionRetentionPeriod":"86400s"}"#;
        assert!(run.calls.contains(body), "{}", run.calls);
        assert!(!run.calls.contains("cargo "), "{}", run.calls);
        left_nothing(signal, &run, 1);
    }
}

/// With the first word `stack` a step that fails ends the command above 0 with its line last and
/// nothing left, and the line for another shell is printed behind the registration alone. The
/// pins are held: a moved pin ends the command ahead of the stack. A registration that the
/// server refuses or redirects ends it at 1 with the status named, and nothing on the standard
/// output. A server that ends by itself behind the line, here at status 0, ends the command at
/// status 1. Rejects a command that holds no pin with the word, one that passes over a failed
/// registration, one that prints the line ahead of the registration, and one that ends at
/// status 0 where its server ended.
#[test]
fn the_word_stack_ends_above_0_where_a_step_fails_and_leaves_nothing() {
    // The case, its status, the end of its line, and whether the stack started and the line for
    // another shell stands on the standard output.
    let cases = [
        (
            "pin",
            1,
            "the pin `postgresql 17` is not in docs/VERSIONS.md",
            false,
            false,
        ),
        ("redirect", 1, "the frontend answered 302", true, false),
        (
            "namespace",
            1,
            "the namespace default was not registered: the frontend answered 500",
            true,
            false,
        ),
        ("ended", 1, "the server ended", true, true),
    ];
    for (case, status, line, started, printed) in cases {
        let world = world(case);
        if case == "pin" {
            let versions = world.dir.join("tree/docs/VERSIONS.md");
            let text = fs::read_to_string(&versions).expect("the copy's pins");
            assert!(text.contains("`postgresql 17`"), "the pin stands: {text}");
            fs::write(versions, text.replace("`postgresql 17`", "`postgresql 16`"))
                .expect("a moved pin");
        }
        let command = world.start(case, false, &["stack"]);
        let run = world.end(command);
        assert_eq!(run.status.code(), Some(status), "{case}: {}", run.output);
        ends_on(case, &run, line);
        assert_eq!(
            run.calls.contains("initdb -D"),
            started,
            "{case}: {}",
            run.calls
        );
        let shown = run.stdout.starts_with("export TEMPORAL_ADDRESS=");
        assert_eq!(shown, printed, "{case}: {}", run.stdout);
        assert_eq!(
            run.stdout.lines().count(),
            usize::from(printed),
            "{case}: {}",
            run.stdout
        );
        assert!(!run.calls.contains("cargo "), "{case}: {}", run.calls);
        left_nothing(case, &run, 1);
    }
}
