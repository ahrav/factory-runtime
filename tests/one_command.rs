//! These tests run the whole of `./check.sh` on stand-ins of the programs it starts, to verify
//! what it reports and what it leaves behind: its status and the line that names a failure, the
//! processes and the files that remain, and the processes it did not start.
//!
//! A case's world holds a copy of the tree's files; stand-ins of `cargo`, of `git`, which names
//! no repository unless the world holds a file of commits, of `flock`, of the PostgreSQL programs
//! and of `rustc`, and, for a case each, of `curl` and `uname`, ahead on the `PATH`; and a cache whose
//! archive holds stand-ins of the server's two programs, with the archive's sum in the place of
//! the platform's pinned sum in the copy.

use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::fd::AsFd;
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

/// The commits of a world that is a repository: the first parent of its HEAD, a commit that the
/// variable names as `other`, and one with no worker's program, named as `no-worker`.
const FIRST_PARENT: &str = "1111111111111111111111111111111111111111";
const OTHER: &str = "2222222222222222222222222222222222222222";
const NO_WORKER: &str = "0000000000000000000000000000000000000000";

/// One script stands in for each program that check.sh starts, under that program's name, and
/// for `curl` where it fetches. It records each call, and `STAND_IN_CASE` names the one thing
/// that goes wrong in a case.
const STAND_IN: &str = r#"#!/usr/bin/env bash
name=$(basename "$0")
echo "$name $*" >>"$STAND_IN_WORLD/calls"
# Each program but flock records it where it holds the cache's lock open.
[ "$name" = flock ] || ! ls -l "/proc/$$/fd" | grep -q 'replay\.lock$' ||
    echo "$name holds the lock" >>"$STAND_IN_WORLD/calls"
case "$name $*" in
"rustc --version")
    # The pin's channel, and in the case compiler another build of it.
    [ "$STAND_IN_CASE" != compiler ] || build=" 2"
    echo "rustc $(sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml) (stand-in${build-})"
    ;;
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
"cargo "*" --list") echo "a_stack_test: test" ;;
"cargo clippy"*) [ "$STAND_IN_CASE" != check ] || exit 101 ;;
"cargo clean "* | "cargo build "*)
    # In the case orphan the build writes its process id and waits, as one that a kill cuts.
    [ "$1 $STAND_IN_CASE" != "build orphan" ] || { echo $$ >"$STAND_IN_WORLD/pid" &&
        mv "$STAND_IN_WORLD/pid" "$STAND_IN_WORLD/cargo.pid"; exec sleep 600; }
    # The earlier build, as cargo keeps it: the package's artifact holds the names of the files of
    # the tree it was built from, and is built anew where it is missing or a file of the tree is
    # newer than it; clean removes it, and the program is a copy of it. A commit of zeros has no
    # worker's program.
    command=$1
    while [ $# -gt 1 ]; do
        case $1 in
        --manifest-path) tree=$(dirname "$2") ;;
        --target-dir) target=$2/debug ;;
        esac
        shift
    done
    [ "$command" = build ] || { rm -f "$target/deps/factory-runtime"; exit; }
    case $(cat "$tree/commit") in 0000*) exit 101 ;; esac
    [ -e "$target/deps/factory-runtime" ] &&
        [ -z "$(find "$tree" -type f -newer "$target/deps/factory-runtime" | head -n 1)" ] ||
        { mkdir -p "$target/deps" && ls "$tree" >"$target/deps/factory-runtime"; }
    cp "$target/deps/factory-runtime" "$target/factory-runtime" && chmod +x "$target/factory-runtime"
    ;;
"cargo "*--ignored*)
    echo "on $TEMPORAL_ADDRESS $TEMPORAL_NAMESPACE" >>"$STAND_IN_WORLD/calls"
    # The program that the command hands the tests: its path, and the words it holds.
    [ ! -e "${FACTORY_RUNTIME_REPLAY_PROGRAM-}" ] || [ -x "$FACTORY_RUNTIME_REPLAY_PROGRAM" ] ||
        echo "the earlier program is not executable" >>"$STAND_IN_WORLD/calls"
    [ -z "${FACTORY_RUNTIME_REPLAY_PROGRAM+set}" ] || echo "earlier $FACTORY_RUNTIME_REPLAY_PROGRAM:" \
        $(cat "$FACTORY_RUNTIME_REPLAY_PROGRAM") >>"$STAND_IN_WORLD/calls"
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
"flock "*)
    # The descriptor, the last word, is the stand-in's input, and its variable holds the mode.
    for fd; do :; done
    [ "$1" = -n ] && mode=-n || mode=wait
    STAND_IN_FLOCK=$mode exec "$STAND_IN_TEST" --exact stand_in_flock <&"$fd"
    ;;
"git "*)
    # The world names another repository by GIT_DIR and GIT_WORK_TREE, as a git hook's caller has
    # them, and a shallow file and a graft file; the call records each of them that reaches git.
    [ -z "${GIT_DIR+set}${GIT_WORK_TREE+set}${GIT_SHALLOW_FILE+set}${GIT_GRAFT_FILE+set}" ] ||
        echo "git reads GIT_DIR=${GIT_DIR-} GIT_WORK_TREE=${GIT_WORK_TREE-}" >>"$STAND_IN_WORLD/calls"
    # A call that would read replacement refs records it.
    [ "${GIT_NO_REPLACE_OBJECTS-}" = 1 ] || echo "git reads replacement refs" >>"$STAND_IN_WORLD/calls"
    # Where the world holds the file commits, git names the tree as a repository's top level and
    # each revision of the file as the commit beside it, and archives a commit as a tree of two
    # files, of which one is named for the commit, with a time of the year 2000, as a commit's
    # time lies ahead of a build's. Its line merge-base names HEAD's merge base with the ref
    # refs/remotes/origin/main, which show-ref finds by that word, and a line equal names a commit whose
    # source diff finds equal to HEAD's; merge-fails fails the merge base. A line whose third
    # word is tree names a tree, also behind ^{commit}, as git reads it behind a colon as the
    # path's; git peels an id of a commit's line, and of no tree's, to a commit. A line link names
    # a commit and the symbolic link its tree tracks.
    [ -f "$STAND_IN_WORLD/commits" ] || exit 0
    case "$1 $2" in
    "ls-tree -r") awk -v c="$3" '$1 == "link" && $2 == c { print "120000 blob 0\t" $3 }' "$STAND_IN_WORLD/commits" ;;
    "rev-parse --show-toplevel") pwd ;;
    "show-ref --verify") awk -v r="$4" '$1 == r { print $2; f = 1 } END { exit !f }' "$STAND_IN_WORLD/commits" ;;
    "merge-base HEAD") awk 'BEGIN { s = 1 }
        $1 == "merge-base" { print $2; s = 0 }
        $1 == "merge-fails" { print "fatal: a bad object" >"/dev/stderr"; s = 1 }
        END { exit s }' "$STAND_IN_WORLD/commits" ;;
    "diff --quiet") grep -qx "equal $3" "$STAND_IN_WORLD/commits" ;;
    "rev-parse --verify")
        revision=${4%"^{commit}"} && not=${revision%%[!^]*} revision=${revision#^} awk '
            $1 == ENVIRON["revision"] { print ENVIRON["not"] $2; found = 1 } END { exit !found }
            $2 == ENVIRON["revision"] && $3 != "tree" { print ENVIRON["not"] $2; found = 1; exit }
        ' "$STAND_IN_WORLD/commits"
        ;;
    "archive "*)
        laid=$STAND_IN_WORLD/laid
        mkdir "$laid" && echo "$4" >"$laid/commit" && : >"$laid/of-$4" &&
            touch -t 200001010000 "$laid/commit" "$laid/of-$4" &&
            tar -cf "${3#--output=}" -C "$laid" commit "of-$4" && rm -r "$laid"
        ;;
    esac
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

/// The stand-in of `flock`: the script starts this test binary on this one test, with the
/// command's descriptor as its input, which takes flock(2) on it, as `flock` does, at once where
/// the mode is `-n`, ending at 1 where it is held, and else waiting. Under `cargo test` it returns
/// at once.
#[test]
fn stand_in_flock() {
    let Ok(mode) = std::env::var("STAND_IN_FLOCK") else {
        return;
    };
    // A copy of the input's descriptor shares the command's open file and its lock, which the
    // command's shell goes on holding behind this process's end.
    let input = std::io::stdin().as_fd().try_clone_to_owned();
    let lock = File::from(input.expect("the descriptor"));
    if mode != "-n" {
        lock.lock().expect("the lock");
    } else if lock.try_lock().is_err() {
        std::process::exit(1);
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
    /// The file `keep` under the cache's `replay/tree`, as it stands behind the command's end.
    kept: String,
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
    for name in [
        "cargo", "curl", "flock", "git", "initdb", "pg_ctl", "postgres", "rustc", "uname",
    ] {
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
    /// Starts the command where `case` names what goes wrong, with its output in a file, so that
    /// a process it leaves holds no pipe of the test's.
    fn start(&self, case: &str, trace: bool) -> Child {
        let output = File::create(self.dir.join("output")).expect("the output's file");
        let path = std::env::var("PATH").expect("a PATH");
        let mut command = Command::new("bash");
        if trace {
            command.arg("-x");
        }
        command
            .arg(self.dir.join("tree/check.sh"))
            .env_remove("RUSTC")
            .env("PATH", format!("{}:{path}", self.dir.join("bin").display()))
            .env("TMPDIR", &self.tmp)
            .env("FACTORY_RUNTIME_CACHE", self.dir.join("cache"))
            .env("FACTORY_RUNTIME_PORT_BASE", self.base.to_string())
            .env("GIT_DIR", self.dir.join("other/.git"))
            .env("GIT_WORK_TREE", self.dir.join("other"))
            .env("GIT_SHALLOW_FILE", self.dir.join("other/shallow"))
            .env("GIT_GRAFT_FILE", self.dir.join("other/grafts"))
            // The world names a program of the caller's, as a caller's environment can.
            .env(
                "FACTORY_RUNTIME_REPLAY_PROGRAM",
                self.dir.join("callers-program"),
            )
            .env(
                "FACTORY_RUNTIME_REPLAY_BASE",
                match case {
                    "replay-base" => "HEAD",
                    _ => case.strip_prefix("base-").unwrap_or(""),
                },
            )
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

    /// Runs the command to its end in a world that goes on, where `case` names the variable's
    /// commit, and returns its status, its output and its calls, which it clears.
    fn next(&self, case: &str) -> (Option<i32>, String, String) {
        let status = ends_within(&mut self.start(case, false), RUN_WAIT);
        let output = fs::read_to_string(self.dir.join("output")).expect("the output");
        let calls = fs::read_to_string(self.dir.join("calls")).expect("the calls");
        fs::remove_file(self.dir.join("calls")).expect("clear the calls");
        let status = status.unwrap_or_else(|| panic!("{case} did not end: {output}"));
        (status.code(), output, calls)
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
        let kept = read("cache/replay/tree/keep");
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
            kept,
            url: self.url,
            share,
            base: self.base,
        }
    }
}

/// The record of a build of `commit` in `world`: the commit, the machine, and the version line of
/// the stand-in compiler, which names the pin's channel.
fn record(world: &World, commit: &str) -> String {
    let pin = fs::read_to_string(world.dir.join("tree/rust-toolchain.toml")).expect("the pin");
    let channel = pin
        .split("channel = \"")
        .nth(1)
        .and_then(|s| s.split('"').next());
    let (channel, arch) = (channel.expect("a channel"), std::env::consts::ARCH);
    format!("{commit} {arch} rustc {channel} (stand-in)\n")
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
        "dot-git" => fs::create_dir(world.dir.join("tree/.git")).expect("a .git"),
        "unmarked" => {
            let caller = world.dir.join("cache/replay/tree");
            fs::create_dir_all(&caller).expect("a replay directory of the caller's");
            fs::write(caller.join("keep"), "the caller's").expect("a file of the caller's");
            fs::write(
                world.dir.join("commits"),
                format!("HEAD^1 {FIRST_PARENT}\n"),
            )
            .expect("the commits");
        }
        _ => {}
    }
    // The stage's entries where they are links or no plain files, with its mark where it stands.
    if let "linked" | "lock-fifo" | "mark-fifo" | "id-link" | "target-link" = case {
        let (theirs, replay) = (world.dir.join("theirs"), world.dir.join("cache/replay"));
        fs::create_dir(&theirs).expect("a directory of the caller's");
        let fifo = |at: PathBuf| drop(output(Command::new("mkfifo").arg(at)));
        let mark = "factory-runtime check.sh: the earlier build's directory\n";
        match case {
            "mark-fifo" => fifo(theirs.join("mark")),
            _ => fs::write(theirs.join("mark"), mark).expect("the stage's mark"),
        }
        match case {
            "linked" => symlink(&theirs, &replay).expect("a link at replay"),
            "lock-fifo" => fifo(world.dir.join("cache/replay.lock")),
            _ => fs::rename(&theirs, &replay).expect("the stage's directory"),
        }
        if let Some(at) = case.strip_suffix("-link") {
            symlink(&theirs, replay.join(at)).expect("a link in replay");
        }
        let commits = format!("HEAD^1 {FIRST_PARENT}\n");
        fs::write(world.dir.join("commits"), commits).expect("the commits");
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
    let command = world.start(case, trace);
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
    // git's stand-in names no top level of a repository, so the two-build runs are passed over
    // in one line, and no earlier build starts.
    let over: Vec<_> = run
        .output
        .lines()
        .filter(|l| l.contains("two-build"))
        .collect();
    assert_eq!(
        over,
        ["check.sh: the two-build runs did not run: the tree is the top level of no repository"],
        "{}",
        run.output
    );
    assert!(!run.calls.contains("cargo build"), "{}", run.calls);
    // The command hands the tests no program, the caller's neither.
    assert!(!run.calls.contains("earlier "), "{}", run.calls);
    // check.sh clears the caller's git variables ahead of its git calls.
    assert!(run.calls.contains("git rev-parse"), "{}", run.calls);
    assert!(!run.calls.contains("git reads"), "{}", run.calls);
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

/// D1 and V4, in a world that is a repository: the command hands the tests a copy, in its
/// scratch directory, of the program built from the tree of the commit it names, laid whole.
/// Rejects a stage that hands on no program, a caller's or the cache's own path; that keeps
/// another commit's program, lays a tree over the one before or in the cache, or neither cleans
/// the package's artifacts nor lays the tree with the time of its laying; that builds `HEAD` or
/// reads no variable; that goes on without a program that was not built or behind a variable
/// that names no commit; and that passes over a clone with no first parent without its line.
#[test]
fn the_tests_get_a_copy_of_the_program_built_from_the_named_commit() {
    let world = world("built");
    let replay = world.dir.join("cache/replay");
    // The words of the program that the tests were handed.
    let handed = |calls: &str| {
        let line = calls.lines().find_map(|l| l.strip_prefix("earlier "))?;
        let (path, words) = line.split_once(": ").unwrap_or((line, ""));
        assert!(
            Path::new(path).starts_with(&world.tmp),
            "the program handed on stands outside the scratch directory: {path}"
        );
        Some(words.to_owned())
    };
    // The stage's last line: the last of the command's own between the line of the scratch
    // directory and the line of the schema.
    let line = |output: &str| {
        let own = output.lines().filter_map(|l| l.strip_prefix("check.sh: "));
        let stage = own.skip_while(|l| !l.starts_with("the stack in ")).skip(1);
        stage
            .take_while(|l| *l != "the schema")
            .last()
            .map(str::to_owned)
    };

    fs::write(world.dir.join("commits"), "").expect("a repository with no commit");
    let (status, output, calls) = world.next("built");
    assert_eq!(status, Some(0), "{output}");
    let over = "the two-build runs did not run: HEAD has no first parent in this clone";
    assert_eq!(line(&output).as_deref(), Some(over), "{output}");
    assert_eq!(handed(&calls), None, "{calls}");

    let commits = format!("HEAD^1 {FIRST_PARENT}\nother {OTHER}\nno-worker {NO_WORKER}\n");
    // A revision behind a colon that names a tree.
    let commits = format!("{commits}HEAD:sample 3333333333333333333333333333333333333333 tree\n");
    let linked = "4".repeat(40);
    let commits = format!("{commits}linked {linked}\nlink {linked} sample\n");
    fs::write(world.dir.join("commits"), commits).expect("the commits");
    // The variable's commit by the case's name, the status, the start of the step's line, the
    // commit whose program the tests get, and the commit whose id and program the cache holds.
    #[rustfmt::skip]
    let steps = [
        ("built", 0, format!("the earlier build of {FIRST_PARENT} took "), Some(FIRST_PARENT), Some(FIRST_PARENT)),
        ("built", 0, format!("the earlier build of {FIRST_PARENT} is kept"), Some(FIRST_PARENT), Some(FIRST_PARENT)),
        ("base-other", 0, format!("the earlier build of {OTHER} took "), Some(OTHER), Some(OTHER)),
        ("base-no-worker", 1, format!("the earlier build of {NO_WORKER} failed: its program factory-runtime was not built"), None, None),
        ("built", 0, format!("the earlier build of {FIRST_PARENT} took "), Some(FIRST_PARENT), Some(FIRST_PARENT)),
        ("base-missing", 1, "FACTORY_RUNTIME_REPLAY_BASE names no commit: missing".to_owned(), None, Some(FIRST_PARENT)),
        ("base-^other", 1, "FACTORY_RUNTIME_REPLAY_BASE names no commit: ^other".to_owned(), None, Some(FIRST_PARENT)),
        ("base-HEAD:sample", 1, "FACTORY_RUNTIME_REPLAY_BASE names no commit: HEAD:sample".to_owned(), None, Some(FIRST_PARENT)),
        ("base-linked", 1, format!("the earlier commit {linked} tracks the symbolic link sample"), None, Some(FIRST_PARENT)),
    ];
    for (case, code, start, program, kept) in steps {
        let (status, output, calls) = world.next(case);
        assert_eq!(status, Some(code), "{case}: {output}");
        let line = line(&output).unwrap_or_default();
        assert!(line.starts_with(&start), "{case}: {output}");
        // The program holds the names of the files of the tree it was built from.
        let words = program.map(|commit| format!("commit of-{commit}"));
        assert_eq!(handed(&calls), words, "{case}: {calls}");
        assert!(!calls.contains("holds the lock"), "{case}: {calls}");
        assert!(!calls.contains("git reads"), "{case}: {calls}");
        assert!(!calls.contains("not executable"), "{case}: {calls}");
        let id = fs::read_to_string(replay.join("id")).ok();
        assert_eq!(id, kept.map(|commit| record(&world, commit)), "{case}");
        let built = replay.join("factory-runtime").exists();
        assert_eq!(built, kept.is_some(), "{case}: the cache's program");
        // A rebuild lays its tree in the scratch directory, and `replay` holds no tree.
        for build in calls.lines().filter_map(|l| l.strip_prefix("cargo build ")) {
            let mut words = build.split(' ').skip_while(|w| *w != "--manifest-path");
            let tree = Path::new(words.nth(1).unwrap_or_default());
            let laid = tree.starts_with(&world.tmp);
            assert!(laid, "{case}: a tree outside the scratch: {build}");
        }
        let laid = ["tree", "tree.tar"].map(|name| replay.join(name).exists());
        assert_eq!(laid, [false; 2], "{case}: replay holds a tree or tree.tar");
    }
    // The tests get a copy of the stage's own copy: another program at cargo's output path behind
    // a kept build reaches no test, and a record with no copy is rebuilt.
    fs::write(replay.join("target/debug/factory-runtime"), "another").expect("cargo's output");
    let ours = format!("commit of-{FIRST_PARENT}");
    let (_, output, calls) = world.next("built");
    assert_eq!(handed(&calls).as_deref(), Some(ours.as_str()), "{output}");
    fs::remove_file(replay.join("factory-runtime")).expect("the stage's copy");
    let (_, output, calls) = world.next("built");
    let took = format!("the earlier build of {FIRST_PARENT} took ");
    let rebuilt = line(&output).is_some_and(|l| l.starts_with(&took));
    assert!(rebuilt, "{output}");
    assert_eq!(handed(&calls), Some(ours), "{output}");
    // A copy that cannot be started is no kept build.
    let mode = fs::Permissions::from_mode(0o644);
    fs::set_permissions(replay.join("factory-runtime"), mode).expect("the copy's mode");
    let (_, output, _) = world.next("built");
    let rebuilt = line(&output).is_some_and(|l| l.starts_with(&took));
    assert!(rebuilt, "{output}");
    // The record is compared whole, and names the compiler: a record with one more line's end,
    // and a build by another compiler, are built anew.
    fs::write(replay.join("id"), record(&world, FIRST_PARENT) + "\n").expect("a padded record");
    for case in ["built", "compiler"] {
        let (_, output, _) = world.next(case);
        let rebuilt = line(&output).is_some_and(|l| l.starts_with(&took));
        assert!(rebuilt, "{case}: {output}");
    }
    // Where refs/remotes/origin/main resolves, the default is HEAD's merge base with it, unless
    // that is HEAD; the stage names a pair of equal source.
    let commits = format!("HEAD^1 {FIRST_PARENT}\nmerge-base {OTHER}\nequal {OTHER}\n");
    let commits = format!("{commits}refs/remotes/origin/main {OTHER}\n");
    for (head, built) in [(FIRST_PARENT, OTHER), (OTHER, FIRST_PARENT)] {
        fs::write(world.dir.join("commits"), format!("{commits}HEAD {head}\n")).expect("commits");
        let (status, output, calls) = world.next("built");
        let words = format!("commit of-{built}");
        assert_eq!((status, handed(&calls)), (Some(0), Some(words)), "{output}");
        assert_eq!(output.contains("are equal"), built == OTHER, "{output}");
    }
    // Where git fails to compute the merge base for another reason than no common commit, the
    // command ends with git's own line.
    let commits = format!("{commits}merge-fails\nHEAD {FIRST_PARENT}\n");
    fs::write(world.dir.join("commits"), commits).expect("commits");
    let (status, output, _) = world.next("built");
    let failed = line(&output).is_some_and(|l| l.ends_with("failed: fatal: a bad object"));
    assert!(status == Some(1) && failed, "{output}");
    fs::remove_file(world.dir.join("commits")).expect("no repository");
    let last = world.start("pass", false);
    let run = world.end(last);
    assert_eq!(run.status.code(), Some(0), "{}", run.output);
    left_nothing("built", &run, 3);
}

/// D1: the stage works in the cache's directory under a lock. The test holds that lock by
/// flock(2), as the stand-in of `flock` takes it. Rejects a stage that takes no lock, which lays
/// and builds beside the holder.
#[test]
fn the_earlier_build_waits_for_the_lock_of_the_caches_directory() {
    let world = world("locked");
    fs::write(
        world.dir.join("commits"),
        format!("HEAD^1 {FIRST_PARENT}\n"),
    )
    .expect("the commits");
    let lock = File::create(world.dir.join("cache/replay.lock")).expect("the lock's file");
    lock.lock().expect("the lock");
    let mut command = world.start("locked", false);
    let read = |name| fs::read_to_string(world.dir.join(name)).unwrap_or_default();
    // The command ends, or is killed, where it does not wait: the world's end follows either way.
    let deadline = Instant::now() + Duration::from_secs(60);
    while !read("output").contains("check.sh: the earlier build waits for the lock of ")
        && command.try_wait().expect("the command's state").is_none()
    {
        if Instant::now() > deadline {
            let _ = command.kill();
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let (waits, built) = (read("output"), read("calls").contains("cargo build"));
    let made = world.dir.join("cache/replay").exists();
    lock.unlock().expect("the lock's release");
    let run = world.end(command);
    assert!(
        waits.contains("check.sh: the earlier build waits for the lock of "),
        "the command did not wait for the lock: {}",
        run.output
    );
    assert!(!built && !made, "the stage worked while the lock was held");
    assert_eq!(run.status.code(), Some(0), "{}", run.output);
    assert!(run.calls.contains("cargo build"), "{}", run.calls);
    left_nothing("locked", &run, 3);
}

/// C2: the kernel ends a child of the stage with the command's shell. The test kills the shell
/// by SIGKILL while the stand-in of cargo waits. Rejects a stage whose child outlives its shell,
/// which can lay its commit's program behind a later run for another commit.
#[test]
fn a_build_ends_with_the_commands_shell_and_the_next_run_keeps_its_own_build() {
    let world = world("orphan");
    let commits = format!("HEAD^1 {FIRST_PARENT}\nother {OTHER}\n");
    fs::write(world.dir.join("commits"), commits).expect("the commits");
    let mut command = world.start("orphan", false);
    let pid = world.dir.join("cargo.pid");
    let deadline = Instant::now() + Duration::from_secs(60);
    while !pid.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    command.kill().expect("the shell's SIGKILL");
    command.wait().expect("the shell's end");
    let pid = fs::read_to_string(pid)
        .unwrap_or_default()
        .trim()
        .to_owned();
    // A process that has ended stands as a zombie until its new parent reaps it.
    let stat = format!("/proc/{pid}/stat");
    let alive = || {
        fs::read_to_string(&stat).is_ok_and(|s| !s.rsplit(')').next().unwrap().starts_with(" Z"))
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    while alive() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    let outlived = alive();
    // The killed shell ran no teardown, so the test removes its scratch directory.
    for entry in fs::read_dir(&world.tmp).expect("the parent").flatten() {
        fs::remove_dir_all(entry.path()).expect("the killed run's scratch");
    }
    let (status, output, _) = world.next("base-other");
    let replay = world.dir.join("cache/replay");
    let read = |name: &str| fs::read_to_string(replay.join(name)).unwrap_or_default();
    let kept = (read("id"), read("factory-runtime"));
    let other = (record(&world, OTHER), format!("commit\nof-{OTHER}\n"));
    let last = world.start("pass", false);
    let run = world.end(last);
    assert!(
        !pid.is_empty() && !outlived,
        "the child {pid} outlived its shell"
    );
    let built = format!("check.sh: the earlier build of {OTHER} took ");
    assert!(status == Some(0) && output.contains(&built), "{output}");
    assert_eq!(kept, other, "the id and the program behind the next run");
    left_nothing("orphan", &run, 3);
}

/// C7: the stage's own call of `unmounted`. The world's copy of the command reads the list of
/// mounts from a file the test writes, which names a mount at `replay/target`. Rejects a guard
/// that reads the list for a part of `replay` alone, under which the rebuild removes the program.
#[test]
fn a_rebuild_removes_nothing_where_a_mount_stands_at_the_caches_target() {
    let world = world("mounted");
    let (copy, list) = (world.dir.join("tree/check.sh"), world.dir.join("mountinfo"));
    let script = fs::read_to_string(&copy).expect("the copy");
    let script = script.replace("/proc/self/mountinfo", list.to_str().expect("UTF-8"));
    fs::write(&copy, script).expect("the copy");
    fs::write(&list, "").expect("a list with no mount");
    let commits = format!("HEAD^1 {FIRST_PARENT}\nother {OTHER}\n");
    fs::write(world.dir.join("commits"), commits).expect("the commits");
    let (first, _, _) = world.next("built");
    let replay = world.dir.join("cache/replay");
    let mount = format!("36 22 0:40 / {}/target rw - tmpfs t rw\n", replay.display());
    fs::write(&list, mount).expect("the list");
    let read = |name: &str| fs::read_to_string(replay.join(name)).unwrap_or_default();
    let before = (read("id"), read("factory-runtime"));
    let (status, output, _) = world.next("base-other");
    let after = (read("id"), read("factory-runtime"));
    let program = format!("commit\nof-{FIRST_PARENT}\n");
    let kept = (record(&world, FIRST_PARENT), program);
    let last = world.start("pass", false);
    let run = world.end(last);
    let line = format!(
        "check.sh: {}: nothing was removed, since a file system",
        replay.display()
    );
    let last = output.lines().rfind(|l| l.starts_with("check.sh: "));
    let failed = last.is_some_and(|last| last.starts_with(&line));
    assert!(first == Some(0) && status == Some(1) && failed, "{output}");
    assert_eq!((&before, &after), (&kept, &kept), "the id and the program");
    left_nothing("mounted", &run, 3);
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
        ("replay-base", 1, "FACTORY_RUNTIME_REPLAY_BASE is set, and the tree is the top level of no repository", false, 1),
        ("dot-git", 1, "the tree holds .git, and git reads it as the top level of no repository (git: )", false, 1),
        ("unmarked", 1, "/cache/replay stands without the mark of the earlier build's directory; it is left as it stands", false, 3),
        ("linked", 1, "/cache/replay is a symbolic link or no plain directory; it is left as it stands", false, 3),
        ("lock-fifo", 1, "/cache/replay.lock is a symbolic link or no plain file; it is left as it stands", false, 2),
        ("mark-fifo", 1, "/cache/replay/mark is a symbolic link or no plain file; it is left as it stands", false, 3),
        ("id-link", 1, "/cache/replay/id is a symbolic link or no plain file; it is left as it stands", false, 3),
        ("target-link", 1, "/cache/replay/target is a symbolic link or no plain directory; it is left as it stands", false, 3),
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
        // An unmarked `replay` keeps the caller's file whole.
        let kept = if case == "unmarked" {
            "the caller's"
        } else {
            ""
        };
        assert_eq!(run.kept, kept, "{case}: {}", run.output);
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
        let mut command = world.start(case, false);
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

/// The teardown's reading of the list of mounts, the function `unmounted` as it stands in the
/// script, over the lists of `common::mount_lists` on its input, for directories it makes; on
/// every host. Rejects the readings that the drop's case of `tests/workload.rs` names.
#[test]
fn the_teardown_reads_a_list_of_mounts_as_naming_one_at_the_directory_or_below_it() {
    let script = fs::read_to_string(common::tree().join("check.sh")).expect("the script");
    let start = script.find("\nunmounted() {\n").expect("the function");
    let end = start + script[start..].find("\n}\n").expect("its end") + 3;
    let dir = common::TempDir::new();
    let base = fs::canonicalize(dir.path()).expect("the case's directory");
    for (at, list, named) in common::mount_lists(base.to_str().expect("a path in UTF-8")) {
        fs::create_dir_all(&at).expect("the directory");
        let list_file = File::open(dir.write("list", &list)).expect("the list");
        let read = format!("{}unmounted \"$1\"", &script[start..end]);
        let mut shell = Command::new("bash");
        shell.args(["-c", &read, "bash", &at]).stdin(list_file);
        let named_as = shell.status().expect("bash runs").code();
        assert_eq!(named_as, Some(named as i32), "{at} in\n{list}");
    }
}
