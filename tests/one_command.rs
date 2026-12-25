//! These tests run the whole of `./check.sh` on stand-ins of the programs it starts, to verify
//! what it reports and what it leaves behind: its status and the line that names a failure, the
//! processes and the files that remain, and the processes it did not start.
//!
//! A case's world holds a copy of the tree's files; stand-ins of `cargo`, of `git`, which names
//! no repository unless the world holds a file of commits, of `flock`, of `rustc`, of `strace`,
//! of the PostgreSQL programs, of `curl` and of `uname`, ahead on the `PATH`, where the last two pass a
//! call that no case names to the host's program; for a case each, stand-ins of `setsid`,
//! `mktemp`, `sha256sum` and `find`; and a cache whose archive holds stand-ins of the server's two
//! programs, with the archive's sum in the place of the platform's pinned sum in the copy.

use std::ffi::OsString;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::fd::AsFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{symlink, DirBuilderExt, PermissionsExt};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::{Duration, Instant};
mod common;

const FILES: [&str; 6] = [
    "check.sh",
    "rust-toolchain.toml",
    "Cargo.lock",
    "docs/VERSIONS.md",
    "stack/temporal.yaml",
    "stack/dynamic.yaml",
];

/// The README's count of the command's ports: ten of the stack, the frontend's the second of them,
/// and nine that the tests are handed, which the word `stack` leaves out.
const PORTS: u16 = 19;

/// A working value: how long a run of the command on the stand-ins may take, where it takes
/// about a second on a quiet host, and the cases of `QUICK` take about 2 s more of the stop's
/// waits. One that holds past this is killed and fails its test.
const RUN_WAIT: Duration = Duration::from_secs(120);

/// The commits of a world that is a repository: the first parent of its HEAD, a commit that the
/// variable names as `other`, one with no worker's program, named as `no-worker`, and one whose
/// source names no commit to its program, named as `older`.
const FIRST_PARENT: &str = "1111111111111111111111111111111111111111";
const OTHER: &str = "2222222222222222222222222222222222222222";
const NO_WORKER: &str = "0000000000000000000000000000000000000000";
const OLDER: &str = "5555555555555555555555555555555555555555";

/// The stage's line that names its build, behind `check.sh: `, with `<commit>` in the place of
/// the commit's id: the line that `docs/RELEASING.md` and `docs/UPGRADING.md` have a reader find
/// in a run that crossed a pair of releases.
const STAGE_LINE: &str = "the earlier build of <commit>, beside HEAD";

/// The worlds' copies of check.sh wait this long for a stopped job ahead of its KILL, under the
/// 30 s of the command itself, so that a `./check.sh` that runs these tests and is interrupted
/// sees each world's cleanup end ahead of its own KILL.
const STOP_WAIT: &str = "STOP_WAIT_SECONDS=10";

/// The cases whose job leaves what outwaits a TERM or a KILL, or whose stop's scan keeps failing;
/// their copies wait 1 s ahead of the KILL and 1 s behind it, where the cases of setsid and
/// pidlate rest on the 10 s.
const QUICK: [&str; 5] = ["stands", "ended", "orphan-term", "orphan-101", "scan"];

/// The triple that the stand-in of `rustc` names as its host: no machine's, and not the caller's.
const HOST: &str = "stand-in-host";

/// One script stands in for each program that check.sh starts, under that program's name, and
/// for `curl` where it fetches. It records each call, and `STAND_IN_CASE` names the one thing
/// that goes wrong in a case. The arms are read in order, so a narrower pattern stands above a
/// wider one of the same program.
const STAND_IN: &str = r#"#!/usr/bin/env bash
name=$(basename "$0")
echo "$name $*" >>"$STAND_IN_WORLD/calls"
# What the variable of a build's commit held at a call of cargo, apart from the calls.
[ "$name" != cargo ] || echo "$1 ${FACTORY_RUNTIME_COMMIT-unset}" >>"$STAND_IN_WORLD/commits-named"
# Each program but flock records it where it holds the cache's lock open. ls prints an error
# for a descriptor that closes between its listing and its look, and the cases read the output.
[ "$name" = flock ] || ! ls -l "/proc/$$/fd" 2>/dev/null | grep -q 'replay\.lock$' ||
    echo "$name holds the lock" >>"$STAND_IN_WORLD/calls"
# What a case makes go wrong on the stack, for the ignored tests and for a command in their place.
on_the_stack() {
    echo "on $TEMPORAL_ADDRESS $TEMPORAL_NAMESPACE" >>"$STAND_IN_WORLD/calls"
    # The program that the command hands the tests: its path, and the words it holds behind its
    # first line, which prints its version.
    [ ! -e "${FACTORY_RUNTIME_REPLAY_PROGRAM-}" ] || [ -x "$FACTORY_RUNTIME_REPLAY_PROGRAM" ] ||
        echo "the earlier program is not executable" >>"$STAND_IN_WORLD/calls"
    [ -z "${FACTORY_RUNTIME_REPLAY_PROGRAM+set}" ] || echo "earlier $FACTORY_RUNTIME_REPLAY_PROGRAM:" \
        $(sed 1d "$FACTORY_RUNTIME_REPLAY_PROGRAM") >>"$STAND_IN_WORLD/calls"
    case $STAND_IN_CASE in
    test) exit 101 ;;
    interrupt) sleep 600 & wait ;;
    testdir-ignored)
        # An ignored test lays a directory in its TMPDIR and waits until the TERM ends it.
        mkdir "$TMPDIR/a-test-s-directory" &&
            echo "an ignored test's directory" >>"$STAND_IN_WORLD/calls"
        sleep 600 & wait
        ;;
    group | named) exec "$STAND_IN_TEST" --exact "stand_in_$STAND_IN_CASE" ;;
    orphan-term | orphan-101)
        # A child that ignores TERM outlives this process, which the TERM or its own end at 101
        # ends. The child marks its start once it ignores TERM.
        (
            trap '' TERM
            echo "an orphan" >>"$STAND_IN_WORLD/calls"
            exec sleep 600
        ) >/dev/null 2>&1 &
        until grep -q "^an orphan" "$STAND_IN_WORLD/calls"; do sleep 0.05; done
        [ "$STAND_IN_CASE" != orphan-101 ] || exit 101
        sleep 600 & wait
        ;;
    logpipe)
        # A pipe with no writer stands at the server's log behind this command, which fails.
        rm "$TMPDIR/server.log" && mkfifo "$TMPDIR/server.log"
        exit 101
        ;;
    loglink)
        # A link to a file with a line of its own stands at the server's log behind this command.
        rm "$TMPDIR/server.log" && echo "a line behind the link" >"$TMPDIR/server.kept" &&
            ln -s server.kept "$TMPDIR/server.log"
        exit 101
        ;;
    server)
        pid=$(cat "$STAND_IN_WORLD/server.pid") && kill "$pid"
        while kill -0 "$pid" 2>/dev/null; do sleep 0.05; done
        ;;
    stands)
        # A member of this group outlives the stop's TERM and KILL, which the world's kill
        # swallows for this group; this process leads it.
        echo $$ >"$STAND_IN_WORLD/stands"
        sleep 600 >/dev/null 2>&1 &
        exit 101
        ;;
    ended)
        # A member of this group that has ended and that its parent never reaps: the parent goes
        # to a session of its own and runs sleep, which waits on no child.
        sh -c 'sleep 1 & exec setsid sleep 600' >/dev/null 2>&1 &
        echo "the parent $!" >>"$STAND_IN_WORLD/calls"
        until read -r comm <"/proc/$!/comm" && [ "$comm" = sleep ]; do sleep 0.05; done
        ;;
    esac
}
case "$name $*" in
"rustc --version")
    # The pin's channel, and in the case compiler another build of it; in the case unended no line
    # feed ends its one line. In the case two-lines an empty second line stands behind it, written
    # 0.2 s later: a reader that left at the first line has closed its end by then, so a caller
    # that pipes this output into such a reader under pipefail reads a failure.
    [ "$STAND_IN_CASE" != compiler ] || build=" 2"
    [ "$STAND_IN_CASE" != unended ] || unended=-n
    echo ${unended-} "rustc $(sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml) (stand-in${build-})"
    [ "$STAND_IN_CASE" != two-lines ] || { sleep 0.2 && echo; }
    ;;
"rustc -vV")
    # The long version as rustc prints it; in the case hostless it names no host.
    echo "rustc 0.0.0 (stand-in)"
    echo "binary: rustc"
    [ "$STAND_IN_CASE" = hostless ] || echo "host: stand-in-host"
    echo "release: 0.0.0"
    ;;
*" --version") echo "$name (PostgreSQL) $STAND_IN_MAJOR.0" ;;
"initdb --show"*) echo "share_path=$STAND_IN_WORLD/share" >&2 ;;
"initdb "*)
    for arg; do
        case $arg in --pwfile=*) password=$(cat "${arg#--pwfile=}") ;; esac
    done
    printf '%s\n' "$password" >>"$STAND_IN_WORLD/passwords"
    if [ "$STAND_IN_CASE" = log ]; then
        # A line of 1 MiB, then the password with 16,360 bytes behind it, and a failure: masked
        # ahead of the cut, the second line is printed whole.
        head -c 1048576 /dev/zero | tr '\0' x
        echo
        printf %s "$password"
        head -c 16360 /dev/zero | tr '\0' x
        echo
        exit 1
    fi
    mkdir "$2" && : >"$2/postgresql.conf"
    ;;
"pg_ctl "*" start")
    # The postmaster's stand-in works in the cluster's directory, leads a session of its own as
    # the real one does, and outlives pg_ctl.
    cd "$2" || exit
    if [ "$STAND_IN_CASE" = pidlate ]; then
        # It lays an empty record in its own session and writes its id there 2 s later, inside
        # the cleanup's 5 s; the TERM, marked in the calls, reaches the command in between.
        setsid sh -c ': >postmaster.pid; sleep 2; echo $$ >postmaster.pid; exec sleep 600' \
            >/dev/null 2>&1 &
        until [ -e postmaster.pid ]; do :; done
        echo "the late record's TERM" >>"$STAND_IN_WORLD/calls"
        kill -TERM "$PPID"
    else
        setsid sleep 600 >/dev/null 2>&1 &
        # It writes the record once the postmaster leads a group of its own: ahead of that the
        # postmaster stands in pg_ctl's session, which the job's stop ends behind pg_ctl. In the
        # case pidword the record's first line is no process id.
        until read -r _ _ _ _ group _ <"/proc/$!/stat" && [ "$group" = "$!" ]; do sleep 0.01; done
        if [ "$STAND_IN_CASE" = pidword ]; then echo "x$!"; else echo $!; fi >postmaster.pid
    fi
    ;;
"pg_ctl "*" stop")
    # In the case teardown the stop fails and its postmaster runs on. A stop that cannot end the
    # record's process fails as well, as pg_ctl fails on a record it cannot read, and one that
    # ends it says so on its standard output, as pg_ctl does.
    [ "$STAND_IN_CASE" != teardown ] || exit 1
    pid=$(head -n 1 "$2/postmaster.pid") && kill "$pid" && rm "$2/postmaster.pid" || exit 1
    # A postmaster that has ended and that no process has reaped works in no directory, where
    # kill -0 finds it for as long as it stands unreaped.
    while [ -d "/proc/$pid/cwd" ]; do sleep 0.05; done
    echo "waiting for server to shut down.... done"
    echo "server stopped"
    ;;
"cargo "*" --list") echo "a_stack_test: test" ;;
"strace -V") echo "strace -- version 6.$([ "$STAND_IN_CASE" != older ] && echo 12 || echo 5)" ;;
"strace "*) [ "$STAND_IN_CASE" != refused ] || exit 1 ;;
"cargo clippy"*) [ "$STAND_IN_CASE" != check ] || exit 101 ;;
"cargo clean "* | "cargo build "*)
    # In the case orphan the build writes its process id and waits, as one that a kill cuts.
    [ "$1 $STAND_IN_CASE" != "build orphan" ] || { echo $$ >"$STAND_IN_WORLD/pid" &&
        mv "$STAND_IN_WORLD/pid" "$STAND_IN_WORLD/cargo.pid"; exec sleep 600; }
    # The earlier build, as cargo keeps it: the package's artifact holds the names of the files of
    # the tree it was built from, and is built anew where it is missing or a file of the tree is
    # newer than it; clean removes it, and the program is a copy of it. A commit of zeros has no
    # worker's program. Where the tree holds a file kept, the build records its bytes.
    # Cargo lays its output in debug/ of the target directory, and under the triple's directory
    # there where a build target is named: --target stands ahead of CARGO_BUILD_TARGET, and that
    # ahead of build.target in .cargo/config.toml of the working directory.
    command=$1
    triple=${CARGO_BUILD_TARGET-$(sed -n 's/^target = "\(.*\)"$/\1/p' .cargo/config.toml 2>/dev/null)}
    while [ $# -gt 1 ]; do
        case $1 in
        --manifest-path) tree=$(dirname "$2") ;;
        --target-dir) target=$2 ;;
        --target) triple=$2 ;;
        esac
        shift
    done
    target=$target${triple:+/$triple}/debug
    [ "$command" = build ] || { rm -f "$target/deps/factory-runtime"; exit; }
    # The program's first line prints the commit that the build named, behind a +, as its version: a
    # commit of fives names none, in the case built-other the build names another commit, and in
    # the case failing-built the program ends above 0 behind its line.
    case $(cat "$tree/commit") in 0000*) exit 101 ;; 5555*) unset FACTORY_RUNTIME_COMMIT ;; esac
    [ "$STAND_IN_CASE" != built-other ] || FACTORY_RUNTIME_COMMIT=${FACTORY_RUNTIME_COMMIT//1/2}
    [ "$STAND_IN_CASE" != failing-built ] || ends=" 1"
    [ ! -e "$tree/kept" ] ||
        echo "kept holds $(od -An -tx1 "$tree/kept" | tr -d ' \n')" >>"$STAND_IN_WORLD/calls"
    [ -e "$target/deps/factory-runtime" ] &&
        [ -z "$(find "$tree" -type f -newer "$target/deps/factory-runtime" | head -n 1)" ] ||
        { mkdir -p "$target/deps" && { echo "echo ${FACTORY_RUNTIME_COMMIT:++$FACTORY_RUNTIME_COMMIT}; exit${ends-}"
            ls "$tree"; } >"$target/deps/factory-runtime"; }
    cp "$target/deps/factory-runtime" "$target/factory-runtime" && chmod +x "$target/factory-runtime"
    # In the case link-built the build leaves a link to its program at the program's path, and in
    # the case plain-built a program with no execute bit.
    [ "$STAND_IN_CASE" != plain-built ] || chmod -x "$target/factory-runtime"
    [ "$STAND_IN_CASE" != link-built ] ||
        { mv "$target/factory-runtime" "$target/real" && ln -s real "$target/factory-runtime"; }
    ;;
"cargo "*--exact*)
    # The outage's case stops and starts the cluster by what its stage hands it, with the stop's
    # lines kept as a test keeps them, and marks the TMPDIR it runs in.
    echo "the outage's TMPDIR $TMPDIR" >>"$STAND_IN_WORLD/calls"
    pg_ctl -D "$STACK_CLUSTER" -m fast -w stop >/dev/null &&
        pg_ctl -D "$STACK_CLUSTER" -l "$STACK_CLUSTER_LOG" -w -t 60 start
    [ "$STAND_IN_CASE" != outage ] || exit 101
    ;;
"cargo "*--ignored*)
    # In the case binary the first of two test binaries fails. Cargo's rule (cargo-test(1),
    # --no-fail-fast): it runs every test executable regardless of failure, and without the flag it
    # ends behind the first that fails; what stands behind -- is the test binaries' own.
    if [ "$STAND_IN_CASE" = binary ]; then
        echo "the first test binary failed" >>"$STAND_IN_WORLD/calls"
        words=$*
        [[ " ${words%% -- *} " != *" --no-fail-fast "* ]] ||
            echo "the test binary behind it ran" >>"$STAND_IN_WORLD/calls"
        exit 101
    fi
    on_the_stack
    ;;
"cargo bench"*)
    # A command in the place of the ignored tests records what the script handed it, and leaves
    # a file of its own in its temporary directory.
    echo "handed $FACTORY_RUNTIME_SERVER_PID $FACTORY_RUNTIME_CLUSTER $TMPDIR, where the server" \
        "is $(cat "$STAND_IN_WORLD/server.pid")" >>"$STAND_IN_WORLD/calls"
    echo "for a server $FACTORY_RUNTIME_SERVER_PROGRAMS $FACTORY_RUNTIME_SERVER_PORTS" \
        "$STACK_POSTGRES_PORT $STACK_POSTGRES_USER ${#STACK_POSTGRES_PASSWORD}" \
        >>"$STAND_IN_WORLD/calls"
    : >"$TMPDIR/a-file-of-the-command"
    # In the case mount it leaves a file system mounted below that directory, with a file in it.
    [ "$STAND_IN_CASE" != mount ] ||
        { mkdir "$TMPDIR/m" && mount -t tmpfs t "$TMPDIR/m" && : >"$TMPDIR/m/f"; }
    on_the_stack
    ;;
"cargo test"*)
    if [ "$STAND_IN_CASE" = testdir ]; then
        # A test lays a directory in its TMPDIR and waits until the TERM ends it.
        mkdir "$TMPDIR/a-test-s-directory" &&
            echo "a test's directory" >>"$STAND_IN_WORLD/calls"
        sleep 600 & wait
    fi
    ;;
"temporal-server "*)
    echo $$ >"$STAND_IN_WORLD/server.pid"
    [ "$STAND_IN_CASE" != password ] || { echo "password=$STACK_POSTGRES_PASSWORD"; exit 1; }
    exec "$STAND_IN_TEST" --exact stand_in_server
    ;;
"curl "*" https://"*)
    # The fetch writes the world's archive to the file that the word ahead of the URL names.
    for arg; do
        [ "$last" != --max-filesize ] || limit=$arg
        file=$last last=$arg
    done
    if [ "$STAND_IN_CASE" = large ]; then
        # It stands for a download of 268435457 bytes: curl ends at 63 where --max-filesize is
        # under that size, and otherwise writes bytes past the archive's.
        [ "${limit:-268435457}" -ge 268435457 ] || exit 63
        cp "$STAND_IN_WORLD/fetched" "$file" && echo x >>"$file"
    else
        cp "$STAND_IN_WORLD/fetched" "$file"
    fi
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
"two_builds.sh "*)
    # The script of the two walks: what the stage named to it by environment, and in a case walk-N
    # its status N behind two lines on the error stream, the cause last.
    echo "the walk's report"
    echo "the walk's $WALK_HOLD, $WALK_SCRATCH, $WALK_TARGET, $CARGO_BUILD_TARGET, ${WALK_SOURCE:-no source}" \
        >>"$STAND_IN_WORLD/calls"
    ! PATH=${PATH#*:} flock -n "$FACTORY_RUNTIME_CACHE/replay.lock" true ||
        echo "the walk runs beside a free lock" >>"$STAND_IN_WORLD/calls"
    [[ $STAND_IN_CASE != walk-* ]] || { printf 'a line\nthe cause\n' >&2; exit "${STAND_IN_CASE#walk-}"; }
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
    # refs/remotes/origin/main, which show-ref finds by that word and whose id the walk takes as
    # its other operand, failing on another, and a line equal names a commit whose
    # source diff finds equal to HEAD's; merge-fails fails the merge base. A line whose third
    # word is tree names a tree, also behind ^{commit}, as git reads it behind a colon as the
    # path's; git peels an id of a commit's line, and of no tree's, to a commit. A line link names
    # a commit and the symbolic link its tree tracks.
    [ -f "$STAND_IN_WORLD/commits" ] || exit 0
    # Each setting ahead of git's command is passed over, and a listing by -z names the two files
    # of a commit's archive.
    while [ "$1" = -c ]; do shift 2; done
    [ "$1 $3" != "ls-tree -z" ] || { printf 'commit\0of-%s\0' "$5"; exit; }
    case "$1 $2" in
    "ls-tree -r") awk -v c="$3" '$1 == "link" && $2 == c { print "120000 blob 0\t" $3 }' "$STAND_IN_WORLD/commits" ;;
    "rev-parse --show-toplevel") pwd ;;
    # The clone's attributes file is the world's file attributes, which the case of that name lays.
    "rev-parse --git-path") echo "$STAND_IN_WORLD/attributes" ;;
    # The source of a commit holds the word of the variable under src alone, and that of a commit
    # that a line older names holds it nowhere; a search for another text, in another path or by
    # other options finds nothing, at status 1 with no word, as git's does.
    "grep -q") [ "$*" = "grep -q -F FACTORY_RUNTIME_COMMIT $5 -- src" ] &&
        ! grep -qx "older $5" "$STAND_IN_WORLD/commits" ;;
    "show-ref --exists")
        # In the case lookup the lookup fails, as git's does on a ref whose file holds no id, and
        # in the case old-git the option is none of git's, as ahead of git 2.43.
        [ "$STAND_IN_CASE" != lookup ] || { echo "error: a failed lookup" >&2; exit 1; }
        [ "$STAND_IN_CASE" != old-git ] || { echo "error: unknown option" >&2; exit 129; }
        awk -v r="$3" '$1 == r { f = 1 } END { exit f ? 0 : 2 }' "$STAND_IN_WORLD/commits" ;;
    "show-ref --verify") awk -v r="$4" '$1 == r { print $2; f = 1 } END { exit !f }' "$STAND_IN_WORLD/commits" ;;
    "merge-base HEAD") awk -v b="$3" 'BEGIN { s = 1 }
        $1 == "merge-base" { print $2; s = 0 }
        $1 == "merge-fails" { print "fatal: a bad object" >"/dev/stderr"; s = 1 }
        $1 == "refs/remotes/origin/main" && $2 != b { other = 1 }
        END { if (other) print "fatal: the operand " b " is not the id of the ref" >"/dev/stderr"
            exit other ? 128 : s }' "$STAND_IN_WORLD/commits" ;;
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
"setsid "*)
    # The case's first call sends the TERM to the command ahead of the job's own setsid, and 10 s
    # or more later the real one starts the step's program. The wait starts no process, since one
    # would outlive the TERM that ends this one and stand in the world.
    if [ "$STAND_IN_CASE" = setsid ] && [ ! -e "$STAND_IN_WORLD/signalled" ]; then
        : >"$STAND_IN_WORLD/signalled"
        kill -TERM "$PPID"
        read -r up _ </proc/uptime
        end=$((${up%.*} + 11))
        while read -r up _ </proc/uptime && [ "${up%.*}" -lt "$end" ]; do :; done
    fi
    # The real setsid starts the program on the case's PATH.
    setsid=$(PATH=${PATH#*:} command -v setsid) && exec "$setsid" "$@"
    ;;
"mktemp "*)
    # The case's call creates its entry, sends the signal to the command and to itself together,
    # as an interrupt at a terminal reaches the command's group, and then prints the entry's name:
    # the tests' directory's, the scratch directory's, or the staging file's of a fetch.
    entry=$(PATH=${PATH#*:} mktemp "$@") || exit
    case "$STAND_IN_CASE $*" in
    "mktemp-scratch-hup "*factory-runtime-check.*) signal=HUP ;;
    "mktemp-scratch-int "*factory-runtime-check.*) signal=INT ;;
    "mktemp-tests "*factory-runtime-tests.* | "mktemp-scratch "*factory-runtime-check.* | \
        "mktemp-partial "*.tar.gz.*) signal=TERM ;;
    *) signal= ;;
    esac
    if [ -n "$signal" ]; then
        kill -"$signal" "$(cat "$STAND_IN_WORLD/command.pid")" $$
    fi
    echo "$entry"
    ;;
"sha256sum "*)
    # The case's first call lays other bytes at the cache's entry, as a second run's publication
    # does, ahead of its answer; in the case unhashed each call fails, as on an error of a read.
    [ "$STAND_IN_CASE" != unhashed ] || exit 1
    if [ "${STAND_IN_CASE%-other}" = race ] && [ ! -e "$STAND_IN_WORLD/published" ]; then
        : >"$STAND_IN_WORLD/published"
        for entry in "$FACTORY_RUNTIME_CACHE"/*; do
            cp "$STAND_IN_WORLD/laid" "$entry.new" && mv -f "$entry.new" "$entry"
        done
    fi
    PATH=${PATH#*:} exec sha256sum "$@"
    ;;
"find "*)
    # The case's find refuses the one word of the probe that the case names, as a find of
    # another make refuses a test or an action it does not hold.
    for arg; do
        [ "$STAND_IN_CASE" != "find$arg" ] || { echo "find: unknown predicate $arg" >&2; exit 1; }
    done
    PATH=${PATH#*:} exec find "$@"
    ;;
"awk "*)
    # The case's awk fails the stop's scan, the one call that sets at, once the ignored tests
    # have run: each such scan in the case scan, and in the case scan-once the first alone, which
    # it marks in the calls.
    case $* in
    *" at="*)
        if grep -q -- "--ignored --show-output" "$STAND_IN_WORLD/calls" &&
            ! grep -q "^a scan failed" "$STAND_IN_WORLD/calls"; then
            [ "$STAND_IN_CASE" != scan-once ] || echo "a scan failed" >>"$STAND_IN_WORLD/calls"
            exit 2
        fi
        ;;
    esac
    PATH=${PATH#*:} exec awk "$@"
    ;;
"sync -"*)
    # The case's sync takes no option, as a sync older than GNU coreutils 8.24 takes none but
    # those of its help and its version; an operand matches no arm, and it ends at 0 for it.
    echo "sync: invalid option" >&2
    exit 1
    ;;
esac
"#;

/// The server's stand-in: the archive's script starts this test binary on this one test, which
/// listens on the frontend's two ports and answers each HTTP request. Under `cargo test` the
/// ports are unset and it returns at once. The registration is the one POST: the case
/// `namespace` refuses it, `redirect` redirects it, and in `ended` the server ends behind it. In
/// `late` it opens its ports 0.6 s late and answers each request 1.6 s late. In `second` it holds
/// the frontend's port alone, and in `handoff` it lets the HTTP port go at the registration and
/// answers it once another process holds the port. That process is this test as `second-http`,
/// which the case's test starts: it takes the HTTP port once the port is free and answers each
/// request until its input closes. In `ended` the server ends once the command's line stands.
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
    let late = |millis| {
        if case == "late" {
            std::thread::sleep(Duration::from_millis(millis));
        }
    };
    late(600);
    let listen = |port: u16| TcpListener::bind(("127.0.0.1", port));
    let _frontend = (case != "second-http").then(|| listen(grpc).expect("a free port"));
    if case == "second" {
        return std::thread::sleep(Duration::from_secs(600));
    } else if case == "second-http" {
        std::thread::spawn(|| {
            let _ = std::io::stdin().read(&mut [0]);
            std::process::exit(0)
        });
    }
    let held = loop {
        match listen(http) {
            Ok(held) => break held,
            Err(_) if case == "second-http" => std::thread::sleep(Duration::from_millis(10)),
            Err(taken) => panic!("a free port: {taken}"),
        }
    };
    while let Ok((mut stream, _)) = held.accept() {
        let mut request = [0; 1024];
        let _ = stream.read(&mut request);
        late(1600);
        let registration = request.starts_with(b"POST");
        let answer: &[u8] = if registration && case == "namespace" {
            b"HTTP/1.1 500 Internal Server Error\r\ncontent-length: 2\r\n\r\n{}"
        } else if registration && case == "redirect" {
            b"HTTP/1.1 302 Found\r\nlocation: /\r\ncontent-length: 0\r\n\r\n"
        } else {
            b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n{}"
        };
        if registration && case == "handoff" {
            drop(held);
            while TcpStream::connect(("127.0.0.1", http)).is_err() {
                std::thread::sleep(Duration::from_millis(10));
            }
            let _ = stream.write_all(answer);
            return std::thread::sleep(Duration::from_secs(600));
        }
        let _ = stream.write_all(answer);
        if registration && case == "ended" {
            let world = PathBuf::from(std::env::var_os("STAND_IN_WORLD").expect("the world"));
            while fs::metadata(world.join("stdout")).is_ok_and(|line| line.len() == 0) {
                std::thread::sleep(Duration::from_millis(10));
            }
            return;
        }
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

/// The stand-in of a test binary whose runner starts a command in a process group of its own, as
/// the runner starts each applier and verifier: in the case group it starts `sleep`, marks that in
/// the calls and waits. Under `cargo test` it returns at once.
#[test]
fn stand_in_group() {
    if std::env::var_os("STAND_IN_CASE").is_none_or(|case| case != "group") {
        return;
    }
    let mut sleep = Command::new("sleep");
    let mut sleep = sleep.arg("600").process_group(0).spawn().expect("a sleep");
    let world = PathBuf::from(std::env::var_os("STAND_IN_WORLD").expect("the world"));
    let calls = OpenOptions::new().append(true).open(world.join("calls"));
    writeln!(calls.expect("the calls"), "a group of its own").expect("the mark");
    let _ = sleep.wait();
}

/// The stand-in of a process whose name holds a line break: in the case named it writes that name
/// into its own record in one write, and then, as a world's job, marks it in the calls and waits,
/// and beside the worlds waits for the end of its input. Under `cargo test` it returns at once.
#[test]
fn stand_in_named() {
    if std::env::var_os("STAND_IN_CASE").is_none_or(|case| case != "named") {
        return;
    }
    fs::write("/proc/self/comm", "two\nlines").expect("a name with a line break");
    let Some(world) = std::env::var_os("STAND_IN_WORLD").map(PathBuf::from) else {
        let _ = std::io::stdin().read(&mut [0]);
        return;
    };
    let calls = OpenOptions::new().append(true).open(world.join("calls"));
    writeln!(calls.expect("the calls"), "a name with a line break").expect("the mark");
    std::thread::sleep(Duration::from_secs(600));
}

struct World {
    dir: PathBuf,
    /// The parent of the command's scratch directory.
    tmp: PathBuf,
    archive: PathBuf,
    /// The address of the pinned archive in the server's release.
    url: String,
    base: u16,
    /// The listener that holds the world's block of ports against a second run of these tests.
    _block: TcpListener,
    /// Processes under the names of the stack's two programs, which the command did not start.
    bystanders: Vec<Child>,
    /// Variables that the case sets for the command, over the world's own.
    vars: Vec<(&'static str, OsString)>,
    /// The directory that the command starts in, where the case names one.
    from: Option<PathBuf>,
    /// The case's own entries under `tmp`, which the scan for the command's entries reads past.
    kept: Vec<PathBuf>,
    /// The path the command is called by: `check.sh` of the world's tree, or the case's own.
    script: PathBuf,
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
    /// The file `keep` under the cache's `replay/tree`, as it stands behind the command's end.
    kept: String,
    url: String,
    /// The path of the cache's entry.
    archive: String,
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
/// to outgoing connections, and the listener that holds the block: it listens on the port
/// behind the block's nineteen, which the command does not read, so a second process of these tests
/// finds the block held and takes another. Each process starts at a block of its own count.
fn free_base() -> (u16, TcpListener) {
    /// The blocks, of nineteen ports and the holder's each, end under the README's last base.
    const BLOCKS: u32 = 600;
    static NEXT: AtomicU16 = AtomicU16::new(0);
    loop {
        let next = u32::from(NEXT.fetch_add(1, Ordering::Relaxed));
        let block = (std::process::id().wrapping_mul(37).wrapping_add(next) % BLOCKS) as u16;
        let base = 20000 + block * (PORTS + 1);
        let Ok(held) = TcpListener::bind(("127.0.0.1", base + PORTS)) else {
            continue;
        };
        if (base..base + PORTS).all(|port| TcpListener::bind(("127.0.0.1", port)).is_ok()) {
            return (base, held);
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
    for sub in [
        "tree/docs",
        "tree/stack",
        "tree/tests/replay_walk",
        "bin",
        "pack",
        "cache",
        "by",
    ] {
        fs::create_dir_all(dir.join(sub)).expect("a directory of the world");
    }
    fs::create_dir_all(dir.join("share/extension")).expect("the share directory");
    fs::write(dir.join("share/extension/btree_gin.control"), "").expect("the extension");

    let stand_in = dir.join("bin/stand-in");
    fs::write(&stand_in, STAND_IN).expect("the stand-in");
    fs::set_permissions(&stand_in, fs::Permissions::from_mode(0o755)).expect("its mode");
    for name in [
        "cargo", "curl", "flock", "git", "initdb", "pg_ctl", "postgres", "rustc", "strace", "uname",
    ] {
        symlink(&stand_in, dir.join("bin").join(name)).expect("a stand-in on the PATH");
    }
    let own: &[&str] = match case {
        "setsid" => &["setsid"],
        mktemp if mktemp.starts_with("mktemp-") => &["mktemp"],
        "race" | "race-other" | "unhashed" => &["sha256sum"],
        "find-lname" | "find-quit" => &["find"],
        "scan" | "scan-once" => &["awk"],
        // The case's sync ends at 0 for every operand, which matches no arm of the stand-in, as
        // a sync older than GNU coreutils 8.24 does.
        "sync" => &["sync"],
        _ => &[],
    };
    for name in own {
        symlink(&stand_in, dir.join("bin").join(name)).expect("the case's stand-in");
    }
    for name in ["temporal-server", "temporal-sql-tool"] {
        symlink(&stand_in, dir.join("pack").join(name)).expect("a stand-in for the archive");
    }
    let walks = dir.join("tree/tests/replay_walk/two_builds.sh");
    symlink(&stand_in, walks).expect("a stand-in of the script of two builds");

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
    let (stop, kill) = if QUICK.contains(&case) {
        ("STOP_WAIT_SECONDS=1", "KILL_WAIT_SECONDS=1")
    } else {
        (STOP_WAIT, "KILL_WAIT_SECONDS=5")
    };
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
    // The copy's waits are replaced at the script's own lines of those names, which pin finds or
    // fails the world's set-up on, so no replace passes a changed line in silence. In the cases
    // late and clock the frontend's wait is 2 s.
    let [stop_line, kill_line, frontend_line] = [
        "STOP_WAIT_SECONDS=",
        "KILL_WAIT_SECONDS=",
        "FRONTEND_WAIT_SECONDS=",
    ]
    .map(|name| format!("{name}{}", pin(name)));
    let frontend = if matches!(case, "late" | "clock") {
        "FRONTEND_WAIT_SECONDS=2"
    } else {
        &frontend_line
    };
    for file in FILES {
        let text = fs::read_to_string(tree.join(file)).expect("a file of the tree");
        fs::write(
            dir.join("tree").join(file),
            text.replace(sum, &stand_in_sum[..64])
                .replace(&stop_line, stop)
                .replace(&kill_line, kill)
                .replace(&frontend_line, frontend),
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
    let (base, block) = free_base();
    World {
        script: dir.join("tree/check.sh"),
        dir,
        tmp,
        archive,
        url,
        base,
        _block: block,
        bystanders: bystanders.into(),
        vars: Vec::new(),
        from: None,
        kept: Vec::new(),
    }
}

/// Finds and ends the processes that work in one of the world's directories: those that the
/// command started, and theirs.
fn remaining(world: &World) -> Vec<String> {
    left_in(&[&world.dir, &world.tmp])
}

/// Finds and ends the processes that work in one of `dirs`.
fn left_in(dirs: &[&Path]) -> Vec<String> {
    let mut found = Vec::new();
    for process in fs::read_dir("/proc").expect("/proc").flatten() {
        let Ok(directory) = fs::read_link(process.path().join("cwd")) else {
            continue;
        };
        if dirs.iter().any(|dir| directory.starts_with(dir)) {
            let pid = process.file_name().to_string_lossy().into_owned();
            let line = fs::read_to_string(process.path().join("cmdline")).unwrap_or_default();
            let _ = Command::new("kill").args(["-KILL", &pid]).status();
            found.push(format!("the process {pid}: {}", line.replace('\0', " ")));
        }
    }
    found
}

/// Lists in `left` each entry under `dir` that is none of the case's `kept` entries, and reads
/// into each kept directory.
fn scratch_entries(dir: &Path, kept: &[PathBuf], left: &mut Vec<String>) {
    for entry in fs::read_dir(dir)
        .expect("a directory of the scratch's parent")
        .flatten()
    {
        let path = entry.path();
        if !kept.contains(&path) {
            left.push(format!("the scratch entry {path:?}"));
        } else if entry.file_type().expect("an entry's type").is_dir() {
            scratch_entries(&path, kept, left);
        }
    }
}

impl World {
    /// The host's `PATH`, where `case` is `absent` as the one directory of links to its programs
    /// save `strace` that `without` lays.
    fn path(&self, case: &str) -> String {
        let path = std::env::var("PATH").expect("a PATH");
        if case != "absent" {
            return path;
        }
        self.without("strace", &path)
    }

    /// Starts the command where `case` names what goes wrong, with its standard output and its
    /// error stream in files of their own, so that a process it leaves holds no pipe of the
    /// test's, and its process id in `command.pid`, which the command's own shell writes ahead
    /// of its exec of bash: the id stands from the command's first step, and a failed write
    /// starts no command. The command stays in the test's process group, so that a
    /// `./check.sh` that runs these tests and is interrupted stops this command with its own
    /// jobs. The words of `given` are the command's arguments: none for the gate, `stack` for
    /// the stack alone, else the command it runs in the place of the ignored tests.
    fn start(&self, case: &str, trace: bool, given: &[&str]) -> Child {
        let stdout = File::create(self.dir.join("stdout")).expect("the standard output's file");
        let output = File::create(self.dir.join("output")).expect("the output's file");
        let path = self.path(case);
        // In a case `no-<program>`, the caller's PATH less that program, and no stand-in of it.
        let path = match case.strip_prefix("no-") {
            Some(program) => {
                let _ = fs::remove_file(self.dir.join("bin").join(program));
                self.without(program, &path)
            }
            None => path,
        };
        let mut command = Command::new(if case == "mount" { "unshare" } else { "sh" });
        command.args(IN_A_NAMESPACE.iter().filter(|_| case == "mount"));
        let exec = r#"echo $$ >"$STAND_IN_WORLD/command.pid" && exec bash "$@""#;
        command.args(["-c", exec, "sh"]);
        if trace {
            command.arg("-x");
        }
        // No setting of the test's caller that a build's record holds reaches the command.
        for (name, _) in std::env::vars_os() {
            let name = name.to_string_lossy().into_owned();
            let held = ["RUSTFLAGS", "_WRAPPER", "_LINKER", "_INCREMENTAL"];
            if held.iter().any(|end| name.ends_with(end)) || name.starts_with("CARGO_PROFILE_") {
                command.env_remove(name);
            }
        }
        command
            .arg(&self.script)
            .args(given)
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
            .env("STAND_IN_MAJOR", if case == "major" { "18" } else { "19" })
            .env(
                "STAND_IN_TEST",
                std::env::current_exe().expect("this binary"),
            );
        if let Some(from) = &self.from {
            command.current_dir(from);
        }
        command
            .stdin(Stdio::null())
            .stdout(stdout)
            .stderr(output)
            .envs(self.vars.iter().map(|(name, value)| (name, value)))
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

    /// Sends the command a TERM once the calls of the stand-ins hold `mark`, and tells whether it
    /// did, as `signal_when` does.
    fn term_at(&self, command: &mut Child, mark: &str) -> bool {
        self.signal_when(command, "TERM", "calls", mark)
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

    /// Runs the command to its end in a world that goes on, where `case` names the variable's
    /// commit, and returns its status, its output and its calls, which it clears.
    fn next(&self, case: &str) -> (Option<i32>, String, String) {
        let status = ends_within(&mut self.start(case, false, &[]), RUN_WAIT);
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
        scratch_entries(&self.tmp, &self.kept, &mut left);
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
        let kept = read("cache/replay/tree/keep");
        let archive = self.archive.display().to_string();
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
            kept,
            url: self.url,
            archive,
            share,
            base: self.base,
        }
    }
}

/// The record of a build of `commit` in `world`: the commit, the machine, the version line of
/// the stand-in compiler, which names the pin's channel, the words of the paths' compare, the
/// stand-in compiler's host, and the
/// digest of no settings, the SHA-256 of no byte, since `start` hands a world none of them; and
/// on its second line the SHA-256 of the stage's copy as it stands, by the host's `sha256sum`.
fn record(world: &World, commit: &str) -> String {
    let pin = fs::read_to_string(world.dir.join("tree/rust-toolchain.toml")).expect("the pin");
    let channel = pin
        .split("channel = \"")
        .nth(1)
        .and_then(|s| s.split('"').next());
    let (channel, arch) = (channel.expect("a channel"), std::env::consts::ARCH);
    let none = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    let copy =
        output(Command::new("sha256sum").arg(world.dir.join("cache/replay/factory-runtime")));
    let line = format!("paths compared: {commit} {arch} rustc {channel} (stand-in) {HOST}");
    format!("{line} settings {none}\n{}  -\n", &copy[..64])
}

/// Takes `port` on the loopback address for a case. Another run of these tests can hold the one
/// port of the case top-base for its own case, and lets go within seconds; a holder that stays
/// holds the port for this case as well.
fn taken(port: u16) -> Option<TcpListener> {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        match TcpListener::bind(("127.0.0.1", port)) {
            Ok(listener) => return Some(listener),
            Err(_) if Instant::now() > deadline => return None,
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

/// Runs the command to its end in a new world where `case` names what goes wrong.
fn run(case: &str, trace: bool) -> Run {
    let mut world = world(case);
    lay(&mut world, case);
    let _taken = matches!(case, "port" | "top-base").then(|| taken(world.base + 5));
    let command = world.start(case, trace, &[]);
    world.end(command)
}

/// Lays the fixture of `case` in its world, ahead of the command's start.
fn lay(world: &mut World, case: &str) {
    let fetched = world.dir.join("fetched");
    // One byte more on an archive makes its sum another.
    let grown = |path: &Path| {
        let mut archive = OpenOptions::new().append(true).open(path);
        archive
            .as_mut()
            .expect("the archive")
            .write_all(b"x")
            .expect("one more byte");
    };
    match case {
        "extension" => {
            fs::remove_file(world.dir.join("share/extension/btree_gin.control")).expect("no file");
        }
        "absent" => fs::remove_file(world.dir.join("bin/strace")).expect("no stand-in"),
        "fetch" | "large" | "mktemp-partial" => {
            fs::rename(&world.archive, &fetched).expect("an empty cache")
        }
        "fetched" => {
            fs::rename(&world.archive, &fetched).expect("an empty cache");
            grown(&fetched);
        }
        "archive" => grown(&world.archive),
        "stands" => {
            // The world's kill, a function that the command's shell takes ahead of its builtin,
            // swallows each signal but 0 to the group that the stand-in names.
            let kill = r#"kill() {
    local group=
    { read -r group <"$STAND_IN_WORLD/stands"; } 2>/dev/null || true
    [ -z "$group" ] || [ "$1" = -0 ] || [ "${*: -1}" != "-$group" ] || return 0
    builtin kill "$@"
}
"#;
            let shadow = world.dir.join("kill.sh");
            fs::write(&shadow, kill).expect("the world's kill");
            world.vars.push(("BASH_ENV", shadow.into()));
        }
        "nspid-two" | "nspid-none" | "nspid-cut" => {
            // The world's read, a function that the command's shell takes ahead of its builtin,
            // answers the read of the row NSpid as a mount of an ancestor's namespace does where
            // the shell's number is the same in both, with that number twice, or as a kernel older
            // than 4.1, with no such row, or from a status that ends at the shell's id with no line
            // end.
            let read = r#"read() {
    builtin read "$@" || return
    [ "${2-}" = key ] && [ "$key" = NSpid: ] || return 0
    case $STAND_IN_CASE in
    nspid-two) ids="$ids"$'\t'"$ids" ;;
    nspid-none) key=Other: ;;
    nspid-cut) exec < <(printf 'NSpid:\t%s' "$$") && builtin read "$@" ;;
    esac
}
"#;
            let shadow = world.dir.join("read.sh");
            fs::write(&shadow, read).expect("the world's read");
            world.vars.push(("BASH_ENV", shadow.into()));
        }
        "clock" => {
            // The world's read answers the clock of the readiness wait, the reads of
            // now_hundredths at the script's top level: the first, which sets the deadline, as the
            // kernel gives it, and each later one 1.99 s behind the first, marked in the calls.
            let read = r#"read() {
    builtin read "$@" || return
    [ "${FUNCNAME[1]-}" = now_hundredths ] && [ "${FUNCNAME[2]-}" = main ] || return 0
    if [ -e "$STAND_IN_WORLD/clock" ]; then
        builtin read -r uptime <"$STAND_IN_WORLD/clock"
        echo "the clock stands 1.99 s into the wait" >>"$STAND_IN_WORLD/calls"
    else
        local at=$((10#${uptime/./} + 199))
        printf '%d.%02d\n' $((at / 100)) $((at % 100)) >"$STAND_IN_WORLD/clock"
    fi
}
"#;
            let shadow = world.dir.join("read.sh");
            fs::write(&shadow, read).expect("the world's read");
            world.vars.push(("BASH_ENV", shadow.into()));
        }
        "high-base" => world.base = 32750,
        "top-base" => world.base = 32749,
        "fifo" => {
            let versions = world.dir.join("tree/docs/VERSIONS.md");
            fs::remove_file(&versions).expect("the copy of docs/VERSIONS.md");
            output(Command::new("mkfifo").arg(&versions));
        }
        "race" => {
            fs::copy(&world.archive, world.dir.join("laid")).expect("the bytes to lay");
            grown(&world.archive);
        }
        "race-other" => {
            // The laid bytes are neither the failed copy's nor of the pinned sum.
            grown(&world.archive);
            fs::copy(&world.archive, world.dir.join("laid")).expect("the bytes to lay");
            grown(&world.dir.join("laid"));
        }
        "linked" => {
            let elsewhere = world.dir.join("elsewhere.tar.gz");
            fs::rename(&world.archive, &elsewhere).expect("the archive moved");
            symlink(&elsewhere, &world.archive).expect("a link at the cache's entry");
        }
        "dangling" => {
            fs::rename(&world.archive, &fetched).expect("an empty cache");
            let nowhere = world.dir.join("nowhere");
            symlink(nowhere, &world.archive).expect("a dangling link at the cache's entry");
        }
        "directory" => {
            fs::rename(&world.archive, &fetched).expect("an empty cache");
            fs::create_dir(&world.archive).expect("a directory at the cache's entry");
        }
        "dot-git" => fs::create_dir(world.dir.join("tree/.git")).expect("a .git"),
        "hostless" | "two-lines" | "unended" | "built-other" | "failing-built" | "link-built"
        | "plain-built" | "lookup" | "attributes" | "attributes-link" | "attributes-linked" => {
            let commits = format!("HEAD^1 {FIRST_PARENT}\nHEAD {OTHER}\n");
            fs::write(world.dir.join("commits"), commits).expect("the commits");
            let attributes = world.dir.join("attributes");
            match case {
                "attributes" => fs::write(attributes, "* -text\n").expect("the clone's attributes"),
                // A link at the clone's attributes file: to no file, and to an empty plain file.
                "attributes-link" => symlink("nowhere", attributes).expect("a dangling link"),
                "attributes-linked" => {
                    fs::write(world.dir.join("empty"), "").expect("an empty plain file");
                    symlink("empty", attributes).expect("a link to it");
                }
                _ => {}
            }
        }
        "walk-1" | "walk-2" | "walk-137" => {
            let commits = format!("HEAD^1 {FIRST_PARENT}\n");
            fs::write(world.dir.join("commits"), commits).expect("the commits");
        }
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
    let entry = match case {
        "id-link" => Some("id".to_owned()),
        "script-lock-link" => Some("target/replay-walk.lock".to_owned()),
        "target-link" => Some("target".to_owned()),
        "debug-link" => Some("target/debug".to_owned()),
        "host-link" => Some(format!("target/{HOST}")),
        "host-debug-link" => Some(format!("target/{HOST}/debug")),
        _ => None,
    };
    if entry.is_some() || matches!(case, "replay-link" | "lock-fifo") || case.starts_with("mark-") {
        let (theirs, replay) = (world.dir.join("theirs"), world.dir.join("cache/replay"));
        fs::create_dir(&theirs).expect("a directory of the caller's");
        let fifo = |at: PathBuf| drop(output(Command::new("mkfifo").arg(at)));
        let mark = "factory-runtime check.sh: the earlier build's directory\n";
        match case {
            "mark-fifo" => fifo(theirs.join("mark")),
            // A NUL byte behind the mark's line, which a shell's value of the file drops.
            "mark-tail" => fs::write(theirs.join("mark"), format!("{mark}\0")).expect("a mark"),
            _ => fs::write(theirs.join("mark"), mark).expect("the stage's mark"),
        }
        match case {
            "replay-link" => symlink(&theirs, &replay).expect("a link at replay"),
            "lock-fifo" => fifo(world.dir.join("cache/replay.lock")),
            _ => fs::rename(&theirs, &replay).expect("the stage's directory"),
        }
        if let Some(entry) = entry {
            let at = replay.join(entry);
            let parent = at.parent().expect("an entry of replay");
            fs::create_dir_all(parent).expect("the entry's directory");
            symlink(&theirs, at).expect("a link in replay");
        }
        let commits = format!("HEAD^1 {FIRST_PARENT}\n");
        fs::write(world.dir.join("commits"), commits).expect("the commits");
    }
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
fn ends_with_line(case: &str, run: &Run, line: &str) {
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
        .stdout(Stdio::null())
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

/// A passing run ends at status 0 on the line `check.sh: passed`, with the ignored tests run on
/// the stack, and prints the lines of its steps and no other: the pins, the prerequisites, the
/// tracer, the ports, the three checks, the stack, the two-build runs passed over, the schema, the
/// server, the ignored tests and the outage's case, as the steps of `check.sh` name them, and
/// nothing on the standard output.
/// Rejects a command whose probe or whose stop prints a line of its own on a run that passes.
#[test]
fn a_passing_run_ends_at_0_with_the_ignored_tests_run_and_leaves_nothing() {
    let run = run("pass", false);
    assert_eq!(run.status.code(), Some(0), "{}", run.output);
    assert!(run.output.contains("check.sh: passed"), "{}", run.output);
    let tests = format!(
        "cargo test --workspace --all-features --locked --no-fail-fast -- --ignored --show-output\n\
         on 127.0.0.1:{} factory-runtime-check\n",
        run.base + 1
    );
    assert!(run.calls.contains(&tests), "{}", run.calls);
    // The scratch directory's name is the run's own; each other word is the script's.
    let stack = "check.sh: the stack in ";
    let scratch = run.output.lines().find_map(|line| line.strip_prefix(stack));
    let scratch = scratch.expect("the run names its scratch directory");
    assert!(scratch.contains("/factory-runtime-check."), "{scratch}");
    let printed = format!(
        "check.sh: the pins against docs/VERSIONS.md\n\
         check.sh: the prerequisites\n\
         check.sh: the tracer\n\
         check.sh: the ports from {}\n\
         check.sh: the three checks\n\
         {stack}{scratch}\n\
         check.sh: the two-build runs did not run: the tree is the top level of no repository\n\
         check.sh: the schema\n\
         check.sh: the server\n\
         check.sh: the ignored tests on 127.0.0.1:{}, namespace factory-runtime-check\n\
         check.sh: the outage's case alone on the stack\n\
         check.sh: passed\n",
        run.base,
        run.base + 1
    );
    assert_eq!(run.output, printed);
    assert_eq!(run.stdout, "");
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

/// The outage's stage on a passing run: behind the ignored tests the command starts one case by
/// its exact name, which a test of `tests/stack/outage.rs` bears, and hands it the cluster's
/// directory and the log of its start. The case's stand-in stops the cluster and starts it by
/// them, in the words of the command's own start, and the cleanup stops the cluster that the
/// case started. It runs in the tests' own TMPDIR, the command's `factory-runtime-tests.` entry
/// under the caller's, which the cleanup removes. Rejects a stage that names no case of the
/// tree, which passes with no test run, one that hands on nothing or another cluster, and one
/// that runs in the caller's TMPDIR.
#[test]
fn the_outage_stage_runs_its_one_case_behind_the_ignored_tests_on_the_commands_cluster() {
    let run = run("stage", false);
    assert_eq!(run.status.code(), Some(0), "{}", run.output);
    let case = "an_outage_of_the_database_over_an_ending_applier_is_read_and_completes_once";
    let cases = include_str!("stack/outage.rs");
    assert!(cases.contains(&format!("async fn {case}(")), "no {case}");
    let stage = format!(
        "on 127.0.0.1:{} factory-runtime-check\n\
         cargo test --workspace --all-features --locked --test stack_update -- --ignored --exact \
         --show-output outage::{case}\n",
        run.base + 1
    );
    assert!(run.calls.contains(&stage), "{}", run.calls);
    let mark = "the outage's TMPDIR ";
    let marked = run.calls.lines().find_map(|l| l.strip_prefix(mark));
    let tmpdir = Path::new(marked.expect("the case marks its TMPDIR"));
    let world = format!("factory-runtime-one_command-{}-stage", std::process::id());
    let parent = tmpdir.parent().and_then(Path::file_name);
    assert_eq!(parent, Some(world.as_ref()), "{}", run.calls);
    let name = tmpdir.file_name().map(|n| n.to_string_lossy());
    let ours = name.is_some_and(|n| n.starts_with("factory-runtime-tests."));
    assert!(ours, "{}", run.calls);
    let ending = |end: &'static str| {
        let ends = move |line: &&str| line.starts_with("pg_ctl -D ") && line.ends_with(end);
        run.calls.lines().filter(ends).collect::<Vec<_>>()
    };
    let (starts, stops) = (ending(" start"), ending(" stop"));
    assert_eq!((starts.len(), stops.len()), (2, 2), "{}", run.calls);
    assert_eq!(starts[0], starts[1], "the case starts another cluster");
    left_nothing("stage", &run, 1);
}

/// The two commands that `docs/RELEASING.md` and `docs/UPGRADING.md` give for a pair of releases,
/// each a line of its own: the form that issue 262 states, with the base named, and behind it the
/// case that the design note's D2 names for the kind, the replay's and then the rehearsal's; and
/// each name is an ignored case of the stack's sources. Each document also quotes the stage's line
/// that a run of either command must hold to count for the pair, as the command prints it. Rejects
/// a tree whose stack case bears
/// another name than the documents, a command with no `--ignored` or of another test binary, either
/// of which runs no case and ends at status 0, one that names no base and so runs the head alone,
/// a document that gives one case twice, and one that quotes another line than the stage's, by
/// which a reader would count a run that crossed the pair as one that compares nothing.
#[test]
fn the_documented_commands_of_a_pair_name_cases_of_the_stack() {
    let form = "FACTORY_RUNTIME_REPLAY_BASE=v<earlier version> ./check.sh cargo test --locked \
                --test stack_update -- --ignored --exact --show-output";
    let cases = [
        "replay::an_update_ends_under_the_other_build_with_its_history_replayed",
        "rehearsal::an_update_moves_between_the_two_builds_each_way_and_applies_once",
    ];
    for document in ["docs/RELEASING.md", "docs/UPGRADING.md"] {
        let text = fs::read_to_string(common::tree().join(document)).expect("the document");
        let lines = text.lines().map(str::trim_start);
        let commands: Vec<&str> = lines.filter(|line| line.contains(" --exact ")).collect();
        assert_eq!(
            commands,
            cases.map(|case| format!("{form} {case}")),
            "{document}"
        );
        // The quote, whichever of its spaces ends a line of the document.
        let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let quote = format!("`{STAGE_LINE}`");
        assert!(words.contains(&quote), "{document}: no {quote}");
    }
    for name in cases {
        let (module, case) = name.split_once("::").expect("a module and its case");
        let source = common::tree().join(format!("tests/stack/{module}.rs"));
        let source = fs::read_to_string(source).expect("the module's source");
        let case =
            format!("#[ignore = \"needs the stack that ./check.sh starts\"]\nasync fn {case}(");
        assert!(source.contains(&case), "no ignored case {name}");
    }
}

/// The reader's sum of one run's counts, as `docs/RELEASING.md` gives it under "The records", on
/// four logs made up by hand in the lines that the command prints ahead of its steps, each behind
/// two binaries of plain tests: the whole command's that passed, the whole command's with a failed
/// test binary and one behind it, a test's given as a command, and the workload's. By hand, from
/// that section: a cell names the plain tests' counts, then as stack cases the counts behind the
/// line of the ignored tests or of a command given, where there are any, then those behind the
/// outage's line. Rejects a sum that reads the line of the ignored tests alone, which adds a given
/// command's counts to the plain tests', and one that names stack cases for a command that counts
/// none.
#[test]
fn the_documented_sum_tells_a_commands_counts_from_the_plain_tests() {
    let text = fs::read_to_string(common::tree().join("docs/RELEASING.md")).expect("the document");
    let program = text.split_once("\n    awk '");
    let program = program.and_then(|(_, rest)| rest.split_once("' <log>\n"));
    let program = program.expect("the document's sum").0;
    // A test binary's last line, as the harness prints it.
    let result = |passed: u32, failed: u32, ignored: u32| {
        let word = if failed == 0 { "ok" } else { "FAILED" };
        format!(
            "test result: {word}. {passed} passed; {failed} failed; {ignored} ignored; 0 measured; \
             0 filtered out; finished in 0.00s\n"
        )
    };
    let plain = format!(
        "check.sh: the three checks\n{}{}",
        result(3, 0, 1),
        result(2, 0, 2)
    );
    let on = "on 127.0.0.1:17231, namespace factory-runtime-check\n";
    let outage = "check.sh: the outage's case alone on the stack\n";
    #[rustfmt::skip]
    let logs = [
        (format!("{plain}check.sh: the ignored tests {on}{}{}{outage}{}check.sh: passed\n", result(1, 0, 0), result(2, 0, 0), result(1, 0, 3)),
            "plain tests: 5 passed, 0 failed, 3 ignored; stack cases: 3 passed, 0 failed; the outage's case alone: 1 passed, 0 failed\n"),
        (format!("{plain}check.sh: the ignored tests {on}{}{}check.sh: the ignored tests failed\n", result(1, 2, 0), result(4, 0, 0)),
            "plain tests: 5 passed, 0 failed, 3 ignored; stack cases: 5 passed, 2 failed\n"),
        (format!("{plain}check.sh: the command cargo test {on}{}check.sh: passed\n", result(1, 0, 169)),
            "plain tests: 5 passed, 0 failed, 3 ignored; stack cases: 1 passed, 0 failed\n"),
        (format!("{plain}check.sh: the command cargo bench {on}check.sh: passed\n"),
            "plain tests: 5 passed, 0 failed, 3 ignored\n"),
    ];
    let dir = common::TempDir::new();
    for (log, cell) in logs {
        let log = dir.write("log", &log);
        assert_eq!(output(Command::new("awk").arg(program).arg(log)), cell);
    }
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
/// The earlier build is given its own commit in `FACTORY_RUNTIME_COMMIT`, and each other call of
/// cargo the caller's value (issue #156): rejects a stage that names the caller's commit to the
/// earlier build, or the earlier one to the head's.
#[test]
fn the_tests_get_a_copy_of_the_program_built_from_the_named_commit() {
    let mut world = world("built");
    world
        .vars
        .push(("FACTORY_RUNTIME_COMMIT", "the-callers".into()));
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
    // The earlier build's last line: the last of the command's own between the line of the scratch
    // directory and the line of the walks, or of the schema.
    let line = |output: &str| {
        let own = output.lines().filter_map(|l| l.strip_prefix("check.sh: "));
        let stage = own.skip_while(|l| !l.starts_with("the stack in ")).skip(1);
        stage
            .take_while(|l| *l != "the schema" && !l.starts_with("the walks of "))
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
    let commits = format!("{commits}older {OLDER}\nHEAD {}\n", "6".repeat(40));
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
        ("old-git", 0, format!("the earlier build of {FIRST_PARENT} is kept"), Some(FIRST_PARENT), Some(FIRST_PARENT)),
        ("base-other", 0, format!("the earlier build of {OTHER} took "), Some(OTHER), Some(OTHER)),
        ("base-older", 0, format!("the earlier build of {OLDER} took "), Some(OLDER), Some(OLDER)),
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
        let named = world.dir.join("commits-named");
        let told = fs::read_to_string(&named).expect("the commits named to cargo");
        fs::remove_file(named).expect("clear the commits named");
        for (call, commit) in told.lines().filter_map(|told| told.split_once(' ')) {
            let built = match case {
                "base-other" => OTHER,
                "base-older" => OLDER,
                "base-no-worker" => NO_WORKER,
                _ => FIRST_PARENT,
            };
            let expected = if call == "build" {
                built
            } else {
                "the-callers"
            };
            assert_eq!(commit, expected, "{case}: cargo {call}");
        }
        let builds = told.lines().any(|told| told.starts_with("build "));
        assert_eq!(builds, calls.contains("cargo build "), "{case}: {told}");
        let line = line(&output).unwrap_or_default();
        assert!(line.starts_with(&start), "{case}: {output}");
        // An older commit's program names no commit, and the stage says that it cannot tell it.
        let untold = output.contains("so the stage cannot tell that program from another commit's");
        assert_eq!(untold, case == "base-older", "{case}: {output}");
        // A line of the stage names the rule that gave the commit.
        let variable =
            "check.sh: the earlier commit is the commit that FACTORY_RUNTIME_REPLAY_BASE";
        let (parent, set) = (
            "check.sh: the earlier commit is the first parent of HEAD\n",
            case.starts_with("base-"),
        );
        let rules = [parent, variable].map(|rule| output.contains(rule));
        assert!(code != 0 || rules == [!set, set], "{case}: {output}");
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
    let other = replay.join(format!("target/{HOST}/debug/factory-runtime"));
    fs::write(other, "another").expect("cargo's output");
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
    // The record is compared whole, byte for byte, and names the compiler: a record with one
    // more line's end, one with a NUL byte behind its line, and a build by another compiler, are
    // built anew.
    for (tail, case) in [("\n", "built"), ("\0", "built"), ("", "compiler")] {
        fs::write(replay.join("id"), record(&world, FIRST_PARENT) + tail).expect("a record");
        let (_, output, calls) = world.next(case);
        let rebuilt = line(&output).is_some_and(|l| l.starts_with(&took));
        assert!(rebuilt, "{case}: {output}");
        assert!(calls.contains("cargo build "), "{case}: {calls}");
    }
    // A record that the stage wrote ahead of its compare of the tree's paths lacks the words of
    // that compare, so the copy beside it, here of other bytes, is built anew and then kept.
    let earlier = record(&world, FIRST_PARENT).replace("paths compared: ", "");
    fs::write(replay.join("id"), earlier).expect("an earlier stage's record");
    fs::write(replay.join("factory-runtime"), "stale\n").expect("an earlier stage's copy");
    let (_, output, calls) = world.next("built");
    let ours = Some(format!("commit of-{FIRST_PARENT}"));
    assert_eq!(handed(&calls), ours, "an earlier stage's record: {output}");
    let (_, output, calls) = world.next("built");
    let kept = output.contains(&format!("the earlier build of {FIRST_PARENT} is kept"));
    assert!(kept, "the build anew is not kept: {output}");
    assert_eq!(handed(&calls), ours, "{output}");
    // A copy of other bytes under this commit's record, here one that names another commit, as a
    // writer that outlived a killed run leaves it, is no kept build: the tests get this commit's
    // program, built anew.
    let theirs = format!("echo +{OTHER}; exit\ncommit\nof-{OTHER}\n");
    fs::write(replay.join("factory-runtime"), theirs).expect("another commit's program");
    let (_, output, calls) = world.next("built");
    let rebuilt = line(&output).is_some_and(|l| l.starts_with(&took));
    assert!(rebuilt, "{output}");
    assert_eq!(handed(&calls), ours, "{output}");
    // The record holds the caller's settings by their values: a run under a RUSTFLAGS builds
    // anew, the next run under the same value keeps that build, and one under another value
    // builds anew.
    for (flags, word) in [("-C x", "took "), ("-C x", "is kept"), ("-C y", "took ")] {
        world.vars.retain(|(name, _)| *name != "RUSTFLAGS");
        world.vars.push(("RUSTFLAGS", flags.into()));
        let (_, output, _) = world.next("built");
        let start = format!("the earlier build of {FIRST_PARENT} {word}");
        let stage = line(&output).is_some_and(|l| l.starts_with(&start));
        assert!(stage, "under the RUSTFLAGS {flags}, {word}: {output}");
    }
    // Where refs/remotes/origin/main resolves, the default is HEAD's merge base with it, unless
    // that is HEAD; the stage names a pair of equal source. The ref's own commit is another than
    // the merge base, and a git older than 2.43, which knows no `show-ref --exists`, reads the ref
    // by its id alone.
    let commits = format!("HEAD^1 {FIRST_PARENT}\nmerge-base {OTHER}\nequal {OTHER}\n");
    let commits = format!("{commits}refs/remotes/origin/main {OLDER}\n");
    let heads = [
        (FIRST_PARENT, OTHER),
        (OTHER, FIRST_PARENT),
        (FIRST_PARENT, OTHER),
    ];
    for (case, (head, built)) in ["built", "built", "old-git"].into_iter().zip(heads) {
        fs::write(world.dir.join("commits"), format!("{commits}HEAD {head}\n")).expect("commits");
        let (status, output, calls) = world.next(case);
        let words = format!("commit of-{built}");
        assert_eq!((status, handed(&calls)), (Some(0), Some(words)), "{output}");
        let by_base = "the earlier commit is the merge base of HEAD and refs/remotes/origin/main\n";
        let (equal, by_base) = (output.contains("are equal"), output.contains(by_base));
        assert_eq!(
            (equal, by_base),
            (built == OTHER, built == OTHER),
            "{output}"
        );
    }
    // Where git fails to compute the merge base for another reason than no common commit, the
    // command ends with git's own line.
    let commits = format!("{commits}merge-fails\nHEAD {FIRST_PARENT}\n");
    fs::write(world.dir.join("commits"), commits).expect("commits");
    let (status, output, _) = world.next("built");
    let failed = line(&output).is_some_and(|l| l.ends_with("failed: fatal: a bad object"));
    assert!(status == Some(1) && failed, "{output}");
    fs::remove_file(world.dir.join("commits")).expect("no repository");
    let last = world.start("pass", false, &[]);
    let run = world.end(last);
    assert_eq!(run.status.code(), Some(0), "{}", run.output);
    left_nothing("built", &run, 3);
}

/// The stage has the script of two builds walk the earlier commit and HEAD under the lock of the
/// earlier build, with its files in the command's scratch directory, the earlier build's own
/// target directory and build target, and no walk's file of the caller's. It names the base
/// `default` where the commit is the one that the default finds, also where the variable names
/// it, else `hand`. Where the script ends at 3 the command says that the walk did not run, by the
/// script's last line, and goes on. A command given calls no walk, also under a commit named by
/// the variable. Rejects a stage that reads the variable alone for the base,
/// one that takes `HEAD^1` for the default beside a merge base, or names a base where git computes
/// none, one that builds elsewhere, one that keeps an earlier build behind a failed script, and one
/// that calls the script for a command given.
#[test]
fn the_walks_of_two_builds_are_called_with_the_stages_settings_and_its_base() {
    let mut world = world("walked");
    world.vars.push(("WALK_SOURCE", "the-callers".into()));
    let commits = format!("HEAD {NO_WORKER}\nHEAD^1 {FIRST_PARENT}\nother {OTHER}\n");
    let merged = format!("{commits}merge-base {OTHER}\nrefs/remotes/origin/main {OTHER}\n");
    let landed = format!("{commits}merge-base {NO_WORKER}\nrefs/remotes/origin/main {OTHER}\n");
    for (commits, case, earlier, base) in [
        (&commits, "walked", FIRST_PARENT, "default"),
        (&commits, "base-other", OTHER, "hand"),
        (&commits, "base-HEAD^1", FIRST_PARENT, "default"),
        (&merged, "base-other", OTHER, "default"),
        (&merged, "base-HEAD^1", FIRST_PARENT, "hand"),
        (&landed, "base-HEAD^1", FIRST_PARENT, "default"),
        (&landed, "base-other", OTHER, "hand"),
    ] {
        fs::write(world.dir.join("commits"), commits).expect("the commits");
        let (status, output, calls) = world.next(case);
        assert_eq!(status, Some(0), "{case}: {output}");
        let scratch = (output.lines()).find_map(|l| l.strip_prefix("check.sh: the stack in "));
        let target = world.dir.join("cache/replay/target");
        let call = format!(
            "two_builds.sh {earlier} HEAD\nthe walk's {base}, {}/walk, {}, {HOST}, no source\n",
            scratch.expect("the scratch directory's line"),
            target.display()
        );
        assert!(calls.contains(&call), "{case}: {call}{calls}");
        let lock = ["holds the lock", "beside a free lock"].map(|mark| calls.contains(mark));
        assert_eq!(lock, [false; 2], "{case}: {calls}");
    }
    // A merge base that git fails to compute names no base. A failure of the script leaves no
    // record of the earlier build, whose tree this clone laid as well.
    let id = world.dir.join("cache/replay/id");
    assert!(id.exists(), "the record of the last build");
    let (status, output, _) = world.next("walk-2");
    assert_eq!((status, id.exists()), (Some(1), false), "{output}");
    let fails = format!("{merged}merge-fails\n");
    fs::write(world.dir.join("commits"), fails).expect("the commits");
    let (status, output, calls) = world.next("base-other");
    let line = output.ends_with("check.sh: git merge-base failed: fatal: a bad object\n");
    assert!(status == Some(1) && line, "{output}");
    assert!(!calls.contains("two_builds.sh"), "{calls}");
    fs::write(world.dir.join("commits"), &commits).expect("the commits");
    let last = world.start("walk-3", false, &[]);
    let run = world.end(last);
    assert_eq!(run.status.code(), Some(0), "{}", run.output);
    let over = "check.sh: the walk of two builds did not run: the cause\ncheck.sh: the schema\n";
    assert!(run.output.contains(over), "{}", run.output);
    left_nothing("walked", &run, 3);

    let world = self::world("walk-given");
    fs::write(world.dir.join("commits"), commits).expect("the commits");
    let given = world.start("base-other", false, &GIVEN);
    let run = world.end(given);
    assert_eq!(run.status.code(), Some(0), "{}", run.output);
    assert!(!run.calls.contains("two_builds.sh"), "{}", run.calls);
}

/// Under a commit that the variable names the stage looks the default's ref up as well, to tell
/// whether that commit is the default's: a lookup that fails for another reason than an absent
/// ref ends the command with git's line, as with no commit named. Rejects a stage that reads it
/// as an absent ref there, takes `HEAD^1` for the default by a guess and builds.
#[test]
fn a_failed_lookup_of_the_ref_ends_the_command_under_a_named_commit_as_well() {
    let mut world = world("lookup-named");
    lay(&mut world, "lookup");
    let named = ("FACTORY_RUNTIME_REPLAY_BASE", "HEAD^1".into());
    world.vars.push(named);
    let command = world.start("lookup", false, &[]);
    let run = world.end(command);
    let line = "git show-ref failed: error: a failed lookup";
    ends_on("lookup-named", &run, 1, line, false, 1);
}

/// D1 under a caller's build target. Cargo lays a build's output under the triple's directory
/// where `--target`, else `CARGO_BUILD_TARGET`, else `build.target` of a configuration file names
/// one (the Cargo Book, "Build cache"; shown on cargo 1.99.0), and the stand-in lays it there.
/// Rejects a stage that reads the program at `debug/` of the target directory whatever the
/// caller's cargo builds for; one that clears the variable and reads no file, or follows the
/// caller's triple; one that takes the host from the machine's name; and one that names the
/// target to the build and not to the clean.
#[test]
fn the_earlier_build_stands_under_a_caller_s_build_target() {
    for case in ["target-variable", "target-file"] {
        let mut world = world(case);
        let commits = format!("HEAD^1 {FIRST_PARENT}\n");
        fs::write(world.dir.join("commits"), commits).expect("the commits");
        if case == "target-variable" {
            let triple = "the-caller-s-triple".into();
            world.vars.push(("CARGO_BUILD_TARGET", triple));
        } else {
            let config = world.dir.join("tree/.cargo");
            fs::create_dir(&config).expect("the tree's .cargo");
            let target = "[build]\ntarget = \"the-caller-s-triple\"\n";
            fs::write(config.join("config.toml"), target).expect("the caller's file");
        }
        let mut command = world.start(case, false, &[]);
        let _ = ends_within(&mut command, RUN_WAIT);
        // Cargo's output, read ahead of the world's end: under the host's triple, none under the
        // caller's.
        let target = world.dir.join("cache/replay/target");
        let program = target.join(HOST).join("debug/factory-runtime");
        let laid = [program, target.join("the-caller-s-triple")].map(|at| at.exists());
        let run = world.end(command);
        assert_eq!(run.status.code(), Some(0), "{case}: {}", run.output);
        let handed = format!(": commit of-{FIRST_PARENT}");
        let earlier = run.calls.lines().find(|l| l.starts_with("earlier "));
        let got = earlier.is_some_and(|l| l.ends_with(&handed));
        assert!(got, "{case}: {}", run.calls);
        assert_eq!(laid, [true, false], "{case}: cargo's output");
        let named = format!(" --target {HOST} ");
        for call in ["cargo clean ", "cargo build "] {
            let mut calls = run.calls.lines().filter(|l| l.starts_with(call));
            let all = calls.next().is_some_and(|l| l.contains(&named))
                && calls.all(|l| l.contains(&named));
            assert!(all, "{case}: {call}names no target: {}", run.calls);
        }
        left_nothing(case, &run, 3);
    }
}

/// D1: the stage works in the cache's directory under a lock, for the ignored tests and for a
/// command given where the variable names the commit. The test holds that lock by
/// flock(2), as the stand-in of `flock` takes it. Rejects a stage that takes no lock, which lays
/// and builds beside the holder, and one that takes it for the ignored tests alone.
#[test]
fn the_earlier_build_waits_for_the_lock_of_the_caches_directory() {
    waits_for_the_lock("locked", &[]);
    waits_for_the_lock("base-HEAD^1", &GIVEN);
}

/// Starts the command with the words `given` in a world whose lock the test holds, where `case`
/// names the variable's commit, and holds it to its wait for the lock.
fn waits_for_the_lock(case: &str, given: &[&str]) {
    let world = world("locked");
    fs::write(
        world.dir.join("commits"),
        format!("HEAD^1 {FIRST_PARENT}\n"),
    )
    .expect("the commits");
    let lock = File::create(world.dir.join("cache/replay.lock")).expect("the lock's file");
    lock.lock().expect("the lock");
    let mut command = world.start(case, false, given);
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
    left_nothing(case, &run, 3);
}

/// C2: the kernel ends a child of the stage with the command's shell. The test kills the shell
/// by SIGKILL while the stand-in of cargo waits. Rejects a stage whose child outlives its shell,
/// which can lay its commit's program behind a later run for another commit.
#[test]
fn a_build_ends_with_the_commands_shell_and_the_next_run_keeps_its_own_build() {
    let world = world("orphan");
    let commits = format!("HEAD^1 {FIRST_PARENT}\nother {OTHER}\n");
    fs::write(world.dir.join("commits"), commits).expect("the commits");
    let mut command = world.start("orphan", false, &[]);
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
    let other = (
        record(&world, OTHER),
        format!("echo +{OTHER}; exit\ncommit\nof-{OTHER}\n"),
    );
    let last = world.start("pass", false, &[]);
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
    fs::write(&list, "22 1 259:1 / / rw - ext4 /dev/root rw\n")
        .expect("a list with no mount there");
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
    let program = format!("echo +{FIRST_PARENT}; exit\ncommit\nof-{FIRST_PARENT}\n");
    let kept = (record(&world, FIRST_PARENT), program);
    let last = world.start("pass", false, &[]);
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
    // The case, its status, the end of its line as `ends_on` reads it, whether the stack started,
    // and the cache's entries behind it.
    #[rustfmt::skip]
    let cases = [
        ("check", 101, "the three checks", false, 1),
        ("absent", 1, "the program strace is absent from the PATH", false, 1),
        ("older", 1, "strace is of version 6.5, older than 6.6", false, 1),
        ("refused", 1, "strace refused the trace of a child with the recorder's options", false, 1),
        ("test", 101, "the ignored tests failed", true, 1),
        ("server", 1, "the server ended during the tests", true, 1),
        ("outage", 101, "the outage's case failed", true, 1),
        ("major", 1, "initdb is of PostgreSQL 18, where the pin is 19", false, 1),
        ("extension", 1, "btree_gin is not installed under SHARE", false, 1),
        ("port", 1, "the port PORT is taken; name the first of 19 free ports in FACTORY_RUNTIME_PORT_BASE", false, 1),
        ("fetched", 1, "is not at its pinned sha256", false, 0),
        ("archive", 1, "is not at its pinned sha256; it is removed", false, 0),
        ("replay-base", 1, "FACTORY_RUNTIME_REPLAY_BASE is set, and the tree is the top level of no repository", false, 1),
        ("dot-git", 1, "the tree holds .git, and git reads it as the top level of no repository (git: )", false, 1),
        ("unmarked", 1, "/cache/replay stands without the mark of the earlier build's directory; it is left as it stands", false, 3),
        ("replay-link", 1, "/cache/replay is a symbolic link or no plain directory; it is left as it stands", false, 3),
        ("lock-fifo", 1, "/cache/replay.lock is a symbolic link or no plain file; it is left as it stands", false, 2),
        ("mark-fifo", 1, "/cache/replay/mark is a symbolic link or no plain file; it is left as it stands", false, 3),
        ("mark-tail", 1, "/cache/replay stands without the mark of the earlier build's directory; it is left as it stands", false, 3),
        ("id-link", 1, "/cache/replay/id is a symbolic link or no plain file; it is left as it stands", false, 3),
        ("script-lock-link", 1, "/cache/replay/target/replay-walk.lock is a symbolic link or no plain file; it is left as it stands", false, 3),
        ("target-link", 1, "/cache/replay/target is a symbolic link or no plain directory; it is left as it stands", false, 3),
        ("debug-link", 1, "/cache/replay/target/debug is a symbolic link or no plain directory; it is left as it stands", false, 3),
        ("host-link", 1, "/cache/replay/target/HOST is a symbolic link or no plain directory; it is left as it stands", false, 3),
        ("host-debug-link", 1, "/cache/replay/target/HOST/debug is a symbolic link or no plain directory; it is left as it stands", false, 3),
        ("hostless", 1, "the compiler names no host in the output of rustc -vV", false, 1),
        ("two-lines", 1, "the compiler's version is not one line in the output of rustc --version", false, 1),
        ("unended", 1, "the compiler's version is not one line in the output of rustc --version", false, 1),
        ("built-other", 1, "failed: its program does not print that commit as its version and end at 0", false, 3),
        ("failing-built", 1, "failed: its program does not print that commit as its version and end at 0", false, 3),
        ("link-built", 1, "failed: its program factory-runtime was not built", false, 3),
        ("plain-built", 1, "failed: its program factory-runtime was not built", false, 3),
        ("lookup", 1, "git show-ref failed: error: a failed lookup", false, 1),
        ("attributes", 1, "/attributes holds lines that git archive obeys, or is no plain file; no earlier tree is laid under it", false, 1),
        ("attributes-link", 1, "/attributes holds lines that git archive obeys, or is no plain file; no earlier tree is laid under it", false, 1),
        ("attributes-linked", 1, "/attributes holds lines that git archive obeys, or is no plain file; no earlier tree is laid under it", false, 1),
        ("walk-1", 1, "the walks of the two builds were refused, as the lines above say", false, 3),
        ("walk-2", 1, "the walk of two builds failed: the cause", false, 3),
        ("walk-137", 1, "the walk of two builds failed: the cause", false, 3),
    ];
    for (case, status, line, started, cached) in cases {
        let run = run(case, false);
        ends_on(case, &run, status, line, started, cached);
        // The script's report, a refusal's lines among it, reaches the command's reader.
        let report = if case.starts_with("walk-") {
            "the walk's report\n"
        } else {
            ""
        };
        assert!(run.stdout.ends_with(report), "{case}: {}", run.stdout);
        // The tracer's step comes ahead of every build.
        let tracer = ["absent", "older", "refused"].contains(&case);
        let built = run.calls.contains("cargo ");
        assert!(!(tracer && built), "{case}: {}", run.calls);
        // A refused entry and a compiler with no host end the stage ahead of its clean and build.
        let refused = case.ends_with("-link") || case == "hostless";
        let worked = ["cargo clean", "cargo build"].map(|call| run.calls.contains(call));
        assert!(!refused || worked == [false; 2], "{case}: {}", run.calls);
        // An unmarked `replay` keeps the caller's file whole.
        let kept = if case == "unmarked" {
            "the caller's"
        } else {
            ""
        };
        assert_eq!(run.kept, kept, "{case}: {}", run.output);
        // A wrong prerequisite and a taken port are named ahead of the three checks and every build.
        // Rejects a command that runs the checks ahead of the prerequisites or the ports.
        if matches!(case, "major" | "extension" | "port") {
            assert!(!run.calls.contains("cargo "), "{case}: {}", run.calls);
        }
    }
}

/// S1 of issue 261. The first of two binaries of ignored tests fails: the one behind it runs all
/// the same, by cargo's `--no-fail-fast`, and the command ends at cargo's status, 101, on the line of
/// its failed step, with the outage's step not started and nothing left. It holds with no earlier
/// build and beside one, as the whole command over a pair of releases makes it. Rejects a step that
/// hands cargo no such flag, one that hands it to the test binaries, behind `--`, and one that
/// hands it to cargo only where no earlier build was made.
#[test]
fn a_failed_test_binary_hides_no_binary_behind_it_and_fails_its_step() {
    // No repository, and one with an earlier commit: the stage's directory and its lock stay.
    for (commits, cached) in [(None, 1), (Some(format!("HEAD^1 {FIRST_PARENT}\n")), 3)] {
        let world = world("binary");
        if let Some(commits) = commits {
            fs::write(world.dir.join("commits"), commits).expect("the commits");
        }
        let command = world.start("binary", false, &[]);
        let run = world.end(command);
        ends_on(
            "binary",
            &run,
            101,
            "the ignored tests failed",
            true,
            cached,
        );
        let ran = [
            "the first test binary failed",
            "the test binary behind it ran",
        ];
        let ran = ran.map(|mark| run.calls.lines().any(|line| line == mark));
        assert_eq!(ran, [true; 2], "{}", run.calls);
        assert!(!run.calls.contains("the outage's"), "{}", run.calls);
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
        let line =
            format!("the program {program} is not on the PATH; the README lists the prerequisites");
        ends_on(&case, &run, 1, &line, false, 1);
        assert!(!run.calls.contains("cargo "), "{case}: {}", run.calls);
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

/// A twin that an earlier test process of this id left under Cargo's directory for a test's files
/// is no later `TempDir`'s. The test lays a twin with a file at each of the four names behind a
/// `TempDir`'s that no other test has taken, makes a `TempDir` and drops it. By hand: the
/// directory of its programs stands in no twin that holds the file, and each laid twin stands
/// with its file behind the drop. Rejects a twin taken by `create_dir_all` with what it holds.
#[test]
fn a_twin_that_an_earlier_test_process_left_is_no_later_temp_dir_s() {
    let first = common::TempDir::new();
    let name = first.path().file_name().expect("a name").to_string_lossy();
    let (stem, number) = name.rsplit_once('-').expect("a number at the name's end");
    let number: u64 = number.parse().expect("a number");
    let twins = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let next = (1..).map(|n| twins.join(format!("{stem}-{}", number + n)));
    let laid: Vec<PathBuf> = next
        .filter(|twin| fs::create_dir(twin).is_ok())
        .take(4)
        .collect();
    // A failed write fails the case behind the laid twins' removal.
    let wrote = laid
        .iter()
        .all(|twin| fs::write(twin.join("left"), "").is_ok());
    let dir = common::TempDir::new();
    let own = dir.programs("bin");
    let taken = own.parent().is_some_and(|twin| twin.join("left").exists());
    drop(dir);
    let stand = laid.iter().all(|twin| twin.join("left").exists());
    for twin in &laid {
        let _ = fs::remove_dir_all(twin);
    }
    assert!(
        wrote && !taken && stand,
        "taken: {taken}, all stand: {stand}"
    );
}

/// Where the system's temporary directory is Cargo's directory for a test's files, a `TempDir`'s
/// twin is the directory itself. The case above, run there, ends at 0 inside 30 seconds. Rejects
/// a `TempDir` that passes over each name whose twin stands, its own directory's among them.
#[test]
fn a_temp_dir_whose_twin_is_the_directory_itself_is_made() {
    let name = "a_twin_that_an_earlier_test_process_left_is_no_later_temp_dir_s";
    let mut case = Command::new(std::env::current_exe().expect("the test binary's path"));
    case.args(["--exact", name]).stdout(Stdio::null());
    let case = case.env("TMPDIR", env!("CARGO_TARGET_TMPDIR")).spawn();
    let status = ends_within(
        &mut case.expect("the test binary runs"),
        Duration::from_secs(30),
    );
    assert!(status.is_some_and(|status| status.success()), "{status:?}");
}

/// Asserts that a run of `case` ended at `status` with its last line of the command ending on
/// `line`, where PORT stands for the taken port, SHARE for the world's extension directory,
/// ENTRY for the cache's entry, ARCHIVE for its name and HOST for the stand-in compiler's host;
/// that the stack started where `started`
/// says; and P2 with `cached` entries in the cache.
fn ends_on(case: &str, run: &Run, status: i32, line: &str, started: bool, cached: usize) {
    assert_eq!(run.status.code(), Some(status), "{case}: {}", run.output);
    let name = run.url.rsplit('/').next().expect("the archive's name");
    // The first PORT alone: the port's line names a variable with the word in it as well.
    let line = line.replacen("PORT", &(run.base + 5).to_string(), 1);
    let line = line.replace("HOST", HOST);
    let line = line.replace("SHARE", &run.share);
    let line = line.replace("ENTRY", &run.archive);
    let line = line.replace("ARCHIVE", name);
    ends_with_line(case, run, &line);
    assert_eq!(
        run.calls.contains("initdb -D"),
        started,
        "{case}: {}",
        run.calls
    );
    let tested = run.calls.contains("--ignored --show-output");
    assert_eq!(tested, started, "{case}: {}", run.calls);
    left_nothing(case, run, cached);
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
        let sent = case == "platform" || world.term_at(&mut command, "\non ");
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
/// tests, one that builds the earlier commit that the caller's variable names, which the TERM's
/// world sets, one that reads the variable and refuses a value that names no commit, which the
/// INT's world sets, one that skips the prerequisites or registers no namespace, one that leaves
/// the stack
/// behind a signal, one that ignores one of the three while it serves, a README whose script names
/// another server than the line, a run that asks for the nine ports of the tests, the first of
/// which is held here, and a line whose port is not the frontend's at the command's
/// default port base. The TERM's run comes once more as a caller's with `TAR_OPTIONS=-v` and a
/// `CDPATH` at the directory it calls `tree/check.sh` from: tar would name the archive's two
/// programs on the standard output, and cd the tree. Rejects a command under which the caller's
/// options reach the archive's tar, and one whose cd into its tree reads the caller's CDPATH.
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
    // Each signal's world, with what its caller's variable names for an earlier build. The
    // TERM's world comes twice.
    let worlds = [
        ("HUP", 1, None),
        ("INT", 2, Some("missing")),
        ("TERM", 15, Some("HEAD^1")),
        ("TERM", 15, Some("HEAD^1")),
    ];
    for (nth, (signal, number, base)) in worlds.into_iter().enumerate() {
        if ignored(number) {
            println!("this process ignores {signal}, and so would the command: left out");
            continue;
        }
        let mut world = world(&format!("stack-{signal}"));
        if nth == 3 {
            // The last run's caller holds options of tar and a CDPATH at the directory it is in.
            world.vars.push(("TAR_OPTIONS", "-v".into()));
            world.vars.push(("CDPATH", world.dir.clone().into()));
            world.from = Some(world.dir.clone());
            world.script = "tree/check.sh".into();
        }
        let _held = taken(world.base + 10).expect("a free port");
        // A repository with an earlier commit, which the word builds no program of, also where the
        // variable names it, as in the last of the three; the second's names no commit, and the
        // word reads none.
        let commits = format!("HEAD^1 {FIRST_PARENT}\n");
        fs::write(world.dir.join("commits"), commits).expect("the commits");
        if let Some(base) = base {
            world
                .vars
                .push(("FACTORY_RUNTIME_REPLAY_BASE", base.into()));
        }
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
        assert!(!run.output.contains("two-build"), "{}", run.output);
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
            "the pin `postgresql 19` is not in docs/VERSIONS.md",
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
        // The world's name differs from the gate's cases of the same word, such as `ended`.
        let world = world(&format!("stack-{case}"));
        if case == "pin" {
            let versions = world.dir.join("tree/docs/VERSIONS.md");
            let text = fs::read_to_string(&versions).expect("the copy's pins");
            assert!(text.contains("`postgresql 19`"), "the pin stands: {text}");
            fs::write(versions, text.replace("`postgresql 19`", "`postgresql 18`"))
                .expect("a moved pin");
        }
        let command = world.start(case, false, &["stack"]);
        let run = world.end(command);
        assert_eq!(run.status.code(), Some(status), "{case}: {}", run.output);
        ends_with_line(case, &run, line);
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

/// The command holds the frontend's HTTP port to its own server, as it holds the frontend's port,
/// behind the wait and once more behind the registration's answer. A second process, which the
/// test starts behind the case's mark in the calls, takes the HTTP port and answers each request
/// with 200: in `second` the server never holds the port, and in `handoff` it lets the port go at
/// the registration and answers once the second process holds it. By hand: the command ends at 1
/// on the line that names the port, the world's base plus 3, with 0 bytes on its standard output,
/// 0 registrations in `second` and the 1 in `handoff`, and the second process runs on. Rejects a
/// wait that asks the HTTP port by curl alone, which registers at the other process and prints
/// the line for another shell, one that waits out its deadline behind such an answer, and a
/// command that prints the line where the port changed hands over the registration.
#[test]
fn the_word_stack_ends_at_once_where_another_process_holds_the_http_port() {
    for (case, mark, registrations) in [
        ("second", "temporal-server ", 0),
        ("handoff", "/api/v1/namespaces", 1),
    ] {
        let mut world = world(case);
        let mut command = world.start(case, false, &["stack"]);
        let marked = || fs::read_to_string(world.dir.join("calls")).is_ok_and(|c| c.contains(mark));
        while !marked() && command.try_wait().expect("the command's state").is_none() {
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut second = Command::new(std::env::current_exe().expect("this binary"));
        second.args(["--exact", "stand_in_server"]);
        second.env("STAND_IN_CASE", "second-http");
        second.env("STACK_FRONTEND_PORT", (world.base + 1).to_string());
        second.env("STACK_FRONTEND_HTTP_PORT", (world.base + 3).to_string());
        second.stdin(Stdio::piped()).stdout(Stdio::null());
        world
            .bystanders
            .push(second.spawn().expect("a second process"));
        let run = world.end(command);
        assert_eq!(run.status.code(), Some(1), "{case}: {}", run.output);
        let port = run.base + 3;
        let line = format!("the port {port} answers, and the server holds no listener on it");
        ends_with_line(case, &run, &line);
        assert_eq!(run.stdout, "", "{case}: {}", run.output);
        let registered = run.calls.matches("/api/v1/namespaces").count();
        assert_eq!(registered, registrations, "{case}: {}", run.calls);
        left_nothing(case, &run, 1);
    }
}

// The cases of the repairs of issue 24's rows. Each expects the observable failure that its
// repair ends, and each repair's cases run in a test of their own, so that one can be run alone.

/// The server keeps each membership port in a column of PostgreSQL's smallint, so without the
/// limit a base whose last port is 32768 would pass on the stand-ins and fail at the server on
/// the real stack; the port check refuses it. The base below it, the last of the README's range,
/// passes the limit and reaches the listeners, where the test holds one of its ports.
#[test]
fn a_port_base_whose_last_port_is_above_32767_is_refused_at_the_port_check() {
    ends_on(
        "high-base",
        &run("high-base", false),
        1,
        "its 19 ports outside 1024 to 32767, the limit of the server's membership ports: 32750",
        false,
        1,
    );
    let top = run("top-base", false);
    let line =
        "the port PORT is taken; name the first of 19 free ports in FACTORY_RUNTIME_PORT_BASE";
    ends_on("top-base", &top, 1, line, false, 1);
}

/// grep would wait on a FIFO for a writer that never comes.
#[test]
fn a_versions_file_that_is_no_regular_file_is_refused_by_name() {
    let line = "docs/VERSIONS.md is no regular file";
    ends_on("fifo", &run("fifo", false), 1, line, false, 1);
}

/// curl's stand-in stands for a download larger than the limit: under the limit it ends at 63
/// and writes nothing, and with no limit it writes bytes that the sum would refuse, at status 1.
#[test]
fn a_download_above_the_limit_ends_the_fetch_ahead_of_the_sum() {
    ends_on(
        "large",
        &run("large", false),
        63,
        "fetching ARCHIVE",
        false,
        0,
    );
}

/// The copy of a damaged entry fails its sum, and ahead of that answer the stand-in of
/// sha256sum lays other bytes at the entry: the archive's own, as a second run's publication
/// does (race), and bytes of neither sum (race-other). An entry whose copy's sum cannot be read
/// stays as well (unhashed).
#[test]
fn a_failed_sum_keeps_an_entry_that_another_run_laid_ahead_of_the_compare() {
    let line = "is not at its pinned sha256; the cache's entry changed or went since its copy, \
                and check.sh leaves it";
    for case in ["race", "race-other", "unhashed"] {
        ends_on(case, &run(case, false), 1, line, false, 1);
    }
}

/// A link at the cache's entry is refused, whether it leads to a file of the pinned sum or to
/// nothing, and so is a directory there; each stays where it stands.
#[test]
fn a_link_at_the_cache_s_entry_is_refused_with_the_entry_named() {
    let line =
        "the cache's entry ENTRY is a link or no regular file; check.sh takes a regular file";
    for case in ["linked", "dangling", "directory"] {
        ends_on(case, &run(case, false), 1, line, false, 1);
    }
}

/// TMPDIR leads through a link and `..` into a directory whose name holds a space: its words
/// name no such directory, and the kernel resolves the path there.
#[test]
fn a_tmpdir_is_checked_where_it_resolves() {
    let mut world = world("tmpdir");
    let spaced = world.tmp.join("a b");
    let inner = spaced.join("inner");
    let link = world.tmp.join("link");
    fs::create_dir_all(&inner).expect("a directory whose name holds a space");
    symlink(&inner, &link).expect("a link into it");
    world.vars.push(("TMPDIR", link.join("..").into()));
    world.kept = vec![spaced.clone(), inner, link];
    let command = world.start("tmpdir", false, &[]);
    let run = world.end(command);
    let line = format!("A-Z a-z 0-9 / . _ + - alone: {}", spaced.display());
    ends_on("tmpdir", &run, 1, &line, false, 1);
    let checked = run.calls.lines().any(|line| line.starts_with("cargo "));
    assert!(!checked, "the three checks ran: {}", run.calls);
}

/// A TMPDIR that names no directory ends the command at its start, with the caller's words for
/// it in the line.
#[test]
fn a_tmpdir_that_names_no_directory_is_refused_by_the_caller_s_words() {
    let mut world = world("tmpdir-absent");
    let absent = world.tmp.join("absent");
    world.vars.push(("TMPDIR", absent.clone().into()));
    let command = world.start("tmpdir-absent", false, &[]);
    let run = world.end(command);
    let line = format!("TMPDIR names no directory: {}", absent.display());
    ends_on("tmpdir-absent", &run, 1, &line, false, 1);
}

/// The command works in the tree that holds it, whatever CDPATH the caller's environment holds.
/// It is called as `tree/check.sh` from a directory that holds a copy of the world's tree whose
/// toolchain file names the channel 9.9.9, with a CDPATH that names the world's directory, where
/// the world's tree stands under the same name with its pins whole. By hand: the called tree's
/// `docs/VERSIONS.md` holds no pin of that channel, so the first step ends the command. Rejects
/// a command whose cd into its tree reads the caller's CDPATH: it enters the world's tree, holds
/// its pins and runs its checks and its stack there.
#[test]
fn the_command_reads_the_tree_that_holds_it_whatever_cdpath_the_caller_holds() {
    let mut world = world("cdpath");
    let from = world.dir.join("called");
    fs::create_dir(&from).expect("the directory the command is called from");
    let mut copy = Command::new("cp");
    output(
        copy.arg("-R")
            .arg(world.dir.join("tree"))
            .arg(from.join("tree")),
    );
    let toolchain = "[toolchain]\nchannel = \"9.9.9\"\n";
    fs::write(from.join("tree/rust-toolchain.toml"), toolchain).expect("the called tree's file");
    world.vars.push(("CDPATH", world.dir.clone().into()));
    world.from = Some(from);
    world.script = "tree/check.sh".into();
    let command = world.start("cdpath", false, &[]);
    let run = world.end(command);
    let line = "the pin `rust 9.9.9` is not in docs/VERSIONS.md";
    ends_on("cdpath", &run, 1, line, false, 1);
}

/// The earlier build is of its commit's whole tree, whatever options of tar the caller's
/// environment holds. By hand: the stand-in of git archives a commit as the two files `commit`
/// and `of-<commit>`, and the stand-in of cargo writes the names of the tree's files into the
/// program, so the program that the tests get holds both names. Rejects a command under which
/// the caller's `TAR_OPTIONS` reaches tar: one option leaves a file out of the laid tree, so the
/// earlier build is of another tree than its commit's, and the other leaves the pinned archive's
/// schema tool out of the stack's programs, so the command ends above 0 at the schema.
#[test]
fn the_earlier_tree_is_laid_by_no_option_of_tar_in_the_callers_environment() {
    let mut world = world("tar-options");
    let options = "--exclude=of-* --exclude=temporal-sql-tool";
    world.vars.push(("TAR_OPTIONS", options.into()));
    let commits = format!("HEAD^1 {FIRST_PARENT}\n");
    fs::write(world.dir.join("commits"), commits).expect("the commits");
    let command = world.start("tar-options", false, &[]);
    let run = world.end(command);
    assert_eq!(run.status.code(), Some(0), "{}", run.output);
    let words = format!(": commit of-{FIRST_PARENT}");
    let handed = run.calls.lines().find(|line| line.starts_with("earlier "));
    assert!(
        handed.is_some_and(|line| line.ends_with(&words)),
        "{}",
        run.calls
    );
    left_nothing("tar-options", &run, 3);
}

/// The earlier build is of its commit's whole tree, whatever the caller's git configuration asks
/// for, and no tree that lacks a path of its commit is built. The world's tree is a repository of
/// the host's git, in the stand-in's place, whose first commit holds the files `commit`, `kept`
/// and one whose name is a line feed, of one line each. The caller's configuration, the file
/// `.gitconfig` of its home, names an attributes file of the one line `kept export-ignore` and
/// sets `core.autocrlf`. By hand: the laid tree holds `kept`, so the program that the tests get,
/// which holds the names of its tree's files, holds `commit kept`, and `kept` holds the seven
/// bytes of `a line` and its line feed. Then, with no build kept, the clone's own attributes file
/// names the path of the line feed. By hand: the command ends at 1 on the line that names that
/// file, ahead of the archive. Then that file is a commit's own `.gitattributes`, with a head
/// behind it. By hand: the command ends at 1 by the path it leaves out, written
/// `?`, ahead of the earlier build. Rejects a command whose `git archive` reads the caller's
/// attributes file or converts line ends, one that archives under the clone's own attributes
/// file, and one that builds a tree which lacks a path, also
/// where it reads the paths by lines, in which that name is none.
#[test]
fn the_earlier_tree_is_laid_by_nothing_of_the_callers_git_configuration() {
    let mut world = world("configuration");
    let (home, tree) = (world.dir.clone(), world.dir.join("tree"));
    fs::remove_file(home.join("bin/git")).expect("the stand-in of git goes");
    for name in ["commit", "kept", "\n"] {
        fs::write(tree.join(name), "a line\n").expect("a file of the commit");
    }
    fs::write(home.join("attributes"), "kept export-ignore\n").expect("the attributes file");
    let git = |words: &[&str]| {
        let mut git = Command::new("git");
        // No variable of a git around the run, as around a hook, names another repository.
        let git = git.current_dir(&tree).env_clear().env("HOME", &home);
        let git = git.env("PATH", std::env::var_os("PATH").expect("a PATH"));
        let git = git.env("GIT_CONFIG_NOSYSTEM", "1");
        let git = git.args(["-c", "user.name=t", "-c", "user.email=t"]);
        output(git.args(words));
    };
    git(&["init", "--quiet"]);
    git(&["add", "commit", "kept", "\n"]);
    git(&["commit", "--quiet", "-m", "the earlier commit"]);
    git(&["commit", "--quiet", "--allow-empty", "-m", "the head"]);
    let text = |path: PathBuf| path.into_os_string().into_string().expect("a path of text");
    let (config, named) = (text(home.join(".gitconfig")), text(home.join("attributes")));
    git(&["config", "--file", &config, "core.attributesFile", &named]);
    git(&["config", "--file", &config, "core.autocrlf", "true"]);
    // The caller's home and configuration directory, for a git of any age, and its global file.
    world.vars.push(("HOME", home.clone().into()));
    let xdg = home.join("xdg").into();
    world.vars.push(("XDG_CONFIG_HOME", xdg));
    world.vars.push(("GIT_CONFIG_GLOBAL", config.into()));
    let (status, output, calls) = world.next("configuration");
    assert_eq!(status, Some(0), "{output}");
    let handed = calls.lines().find(|line| line.starts_with("earlier "));
    let whole = handed.is_some_and(|line| line.ends_with(": commit kept"));
    assert!(whole, "{calls}");
    assert!(calls.contains("kept holds 61206c696e650a\n"), "{calls}");
    fs::create_dir_all(tree.join(".git/info")).expect("the clone's directory");
    fs::write(tree.join(".git/info/attributes"), "\"\\n\" export-ignore\n").expect("its file");
    let (status, output, calls) = world.next("configuration");
    let named = " .git/info/attributes holds lines that git archive obeys";
    assert!(status == Some(1) && output.contains(named), "{output}");
    let kept = home.join("cache/replay/id").exists() && !calls.contains("cargo clean ");
    assert!(kept, "the kept build went: {calls}");
    let own = tree.join(".git/info/attributes");
    fs::rename(own, tree.join(".gitattributes")).expect("the commit's own file");
    git(&["add", ".gitattributes"]);
    git(&["commit", "--quiet", "-m", "its own attributes"]);
    git(&["commit", "--quiet", "--allow-empty", "-m", "the head"]);
    let command = world.start("configuration", false, &[]);
    let run = world.end(command);
    let line = "the earlier tree is not the commit's at the path ?";
    assert_eq!(run.status.code(), Some(1), "{}", run.output);
    ends_with_line("configuration", &run, line);
    assert!(!run.calls.contains("cargo build "), "{}", run.calls);
}

/// A relative TMPDIR is the caller's: it resolves against the directory the command starts in,
/// ahead of the command's own cd, and a name that cd reads as a word of its own, `-`, names the
/// directory of that name. The stack works under it.
#[test]
fn a_relative_tmpdir_resolves_against_the_directory_the_command_starts_in() {
    let mut world = world("relative");
    let named = world.tmp.join("-");
    fs::create_dir(&named).expect("a directory named -");
    world.vars.push(("TMPDIR", "-".into()));
    world.from = Some(world.tmp.clone());
    world.kept = vec![named.clone()];
    let command = world.start("relative", false, &[]);
    let run = world.end(command);
    assert_eq!(run.status.code(), Some(0), "{}", run.output);
    let used = format!("initdb -D {}/factory-runtime-check.", named.display());
    assert!(run.calls.contains(&used), "{}", run.calls);
    left_nothing("relative", &run, 1);
}

/// A `/proc` of another pid namespace can make `find` probe a different process's file
/// descriptors, and `running` read another process's parent. The check of `/proc` stands at the
/// head of the command, ahead of its first job and of the probe of `find`. The test reads
/// `check.sh` as text because the host can refuse unprivileged pid namespaces.
#[test]
fn the_check_of_proc_s_namespace_stands_ahead_of_the_probe_of_find() {
    let tree = common::tree();
    let script = fs::read_to_string(tree.join("check.sh")).expect("check.sh");
    let at = |text| script.find(text).expect("check.sh holds the text");
    let (check, probe) = (at("</proc/self/status"), at("find \"/proc/$$/fd\""));
    assert!(check < probe, "the probe of find stands first");
    assert!(
        check < at("    run cargo fmt"),
        "a job stands ahead of the check"
    );
}

/// The stop holds every signal to the job's start, since a job's id can pass to another process
/// once the job is reaped. No stand-in can give a job's id away, so this case runs the head of
/// `check.sh` on a process that leads a group: a stop that names another start sends it nothing,
/// and a stop that names its own start ends it.
#[test]
fn the_stop_signals_no_process_whose_start_is_not_the_job_s() {
    const STOPS: &str = r#"
STOP_WAIT_SECONDS=1
setsid sleep 600 >/dev/null 2>&1 &
holder=$!
until kill -0 -- "-$holder" 2>/dev/null; do sleep 0.05; done
start_of "$holder" start
stop "$holder" "-$holder" "$((start + 1))"
! kill -0 "$holder" 2>/dev/null || echo "another start: the process runs on"
stop "$holder" "-$holder" "$start"
kill -0 "$holder" 2>/dev/null || echo "its own start: the process has ended"
kill -KILL "$holder" 2>/dev/null || true
"#;
    let (_, output, _) = behind_the_head("stop", STOPS);
    assert_eq!(
        output,
        "another start: the process runs on\nits own start: the process has ended\n"
    );
}

/// Runs `script` behind the head of `check.sh`, what stands ahead of step 1, as `tests/pins.rs`
/// runs step 1, in a directory of its own and in a process group of its own, with its output in
/// a file. It returns the status, the output and each process left in the directory.
fn behind_the_head(case: &str, script: &str) -> (Option<ExitStatus>, String, Vec<String>) {
    let tree = common::tree();
    let text = fs::read_to_string(tree.join("check.sh")).expect("check.sh");
    let step_1 = text.find("\n# 1. ").expect("check.sh has its step 1");
    let name = format!("one_command-{}-{case}", std::process::id());
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::create_dir(&dir).expect("a new directory for the case");
    let dir = dir.canonicalize().expect("the case's path");
    let head = format!("{}{script}", &text[..step_1]);
    fs::write(dir.join("check.sh"), head).expect("the head of check.sh");
    let output = File::create(dir.join("output")).expect("the output's file");
    let mut bash = Command::new("bash");
    bash.arg(dir.join("check.sh")).process_group(0);
    bash.stdout(output.try_clone().expect("the output's file"));
    let mut child = bash.stderr(output).spawn().expect("bash runs");
    let status = ends_within(&mut child, RUN_WAIT);
    let left = left_in(&[&dir]);
    let output = fs::read_to_string(dir.join("output")).unwrap_or_default();
    let _ = fs::remove_dir_all(&dir);
    (status, output, left)
}

/// A start read in a command substitution was lost to a TERM sent to the command's group: the
/// substitution's shell ended by it, the start stood empty and the stop skipped the live job.
/// The stand-in of `read` holds the read of the start open: once the job runs `sleep` it sends
/// the TERM to the command's group, and then reads. The job leads a session of its own, and the
/// server's stand-in, in the command's group, ignores the TERM until the stop's KILL.
#[test]
fn a_term_to_the_command_s_group_while_a_job_s_start_is_read_leaves_nothing() {
    const HELD: &str = r#"
STOP_WAIT_SECONDS=1
read() {
    if [ -n "${holding:-}" ]; then
        holding=
        until builtin read -r comm </proc/"$!"/comm && [ "$comm" = sleep ]; do sleep 0.05; done
        kill -TERM -- "-$$"
    fi
    builtin read "$@"
}
holding=1
"#;
    for spawn in [
        "spawn job setsid sleep 600",
        "spawn server_pid sh -c 'trap \"\" TERM; exec sleep 600'",
    ] {
        let (status, output, left) = behind_the_head("held", &format!("{HELD}{spawn}\n"));
        let status = status.and_then(|status| status.signal());
        assert_eq!(status, Some(15), "{spawn}: {output}");
        assert!(left.is_empty(), "{spawn} left {left:?}: {output}");
    }
}

/// Step 8 reads the server's sockets by find, and the cleanup reads the postmaster's record and
/// directory by head and readlink. The case's PATH holds the stand-ins and a link to each
/// program of the host's PATH, the first of each name, save one.
#[test]
fn a_missing_program_of_the_probe_or_the_cleanup_is_named_at_the_prerequisites() {
    for missing in ["find", "head", "readlink"] {
        let case = format!("no-{missing}");
        // The README's case runs the same cases beside this one, so the worlds here have other names.
        let world = world(&format!("probe-{missing}"));
        let command = world.start(&case, false, &[]);
        let run = world.end(command);
        let line =
            format!("the program {missing} is not on the PATH; the README lists the prerequisites");
        ends_on(&case, &run, 1, &line, false, 1);
    }
}

/// find's stand-in refuses one word of the probe, the test `-lname` or the action `-quit`,
/// with which step 9 would never see the server listen.
#[test]
fn a_find_without_a_word_of_the_probe_is_refused_at_the_prerequisites() {
    let line = "find does not take the test -lname and the actions -print and -quit";
    for case in ["find-lname", "find-quit"] {
        ends_on(case, &run(case, false), 1, line, false, 1);
    }
}

/// initdb's stand-in writes a line of 1 MiB to its log, then the password with 16,360 bytes
/// behind it, and fails. Masked ahead of the cut, the second line is printed whole; cut ahead of
/// the mask, the cut takes the password's start and its end stands unmasked.
#[test]
fn a_failure_prints_at_most_16384_bytes_of_a_log_cut_behind_the_mask() {
    let run = run("log", false);
    let start = run.output.get(..400).unwrap_or(&run.output);
    assert_eq!(run.status.code(), Some(1), "{start}");
    let printed = run
        .output
        .lines()
        .filter(|line| !line.starts_with("check.sh: "));
    let bytes: usize = printed.map(|line| line.len() + 1).sum();
    assert!(
        bytes <= 16384,
        "the failure printed {bytes} bytes of the log"
    );
    let password = run.passwords.trim_end();
    let masked = format!("<password>{}\n", "x".repeat(16360));
    assert!(run.output.contains(&masked), "{start}");
    assert!(
        !run.output.contains(&password[password.len() - 16..]),
        "the output holds the password's end"
    );
    assert!(run.output.ends_with("check.sh: initdb failed\n"), "{start}");
    left_nothing("log", &run, 1);
}

/// Runs the command in a new world where `case` names what goes wrong, sends it a TERM once the
/// calls of the stand-ins hold `mark` (with no mark, a stand-in sends it), and asserts that it
/// ended by the TERM and left nothing, with `cached` entries in the cache.
fn ends_by_term(case: &str, mark: Option<&str>, cached: usize) -> Run {
    ends_by(case, 15, mark, cached)
}

/// As `ends_by_term`, for a run that ends by the signal of the number `signal`.
fn ends_by(case: &str, signal: i32, mark: Option<&str>, cached: usize) -> Run {
    let mut world = world(case);
    lay(&mut world, case);
    let mut command = world.start(case, false, &[]);
    let sent = mark.is_none_or(|mark| world.term_at(&mut command, mark));
    let run = world.end(command);
    assert!(sent, "{case}: no TERM was sent: {}", run.output);
    assert_eq!(run.status.signal(), Some(signal), "{case}: {}", run.output);
    left_nothing(case, &run, cached);
    run
}

/// The stand-in of cargo's ignored tests leaves a child that ignores TERM, and the test sends
/// the command a TERM during the tests.
#[test]
fn a_child_of_a_job_that_ignores_term_is_stopped_behind_a_term() {
    ends_by_term("orphan-term", Some("an orphan"), 1);
}

/// The stand-in of cargo's ignored tests leaves a child that ignores TERM, and ends at 101.
#[test]
fn a_child_of_a_job_that_ignores_term_is_stopped_behind_the_job_s_end() {
    let run = run("orphan-101", false);
    ends_on("orphan-101", &run, 101, "the ignored tests failed", true, 1);
}

/// The stand-in of cargo's ignored tests starts a command in a process group of its own, inside
/// the job's session, and the test sends the command a TERM once that command sleeps. Beside the
/// run, a process whose name holds a line break stands through the stop's scan of the host.
#[test]
fn a_command_in_a_group_of_its_own_inside_a_job_is_stopped_behind_a_term() {
    let mut named = Command::new(std::env::current_exe().expect("this binary"));
    named
        .args(["--exact", "stand_in_named"])
        .stdin(Stdio::piped());
    named
        .env("STAND_IN_CASE", "named")
        .env_remove("STAND_IN_WORLD");
    let mut named = named.stdout(Stdio::null()).spawn().expect("a process");
    let comm = format!("/proc/{}/comm", named.id());
    let deadline = Instant::now() + Duration::from_secs(10);
    while fs::read_to_string(&comm).ok().as_deref() != Some("two\nlines\n") {
        assert!(Instant::now() < deadline, "no name: {comm}");
        std::thread::sleep(Duration::from_millis(10));
    }
    ends_by_term("group", Some("a group of its own"), 1);
    let ran_on = named.try_wait().expect("its state").is_none();
    drop(named.stdin.take());
    let _ = named.wait();
    assert!(ran_on, "the process whose name holds a line break ended");
}

/// The stand-in of cargo's ignored tests writes a name with a line break into its own record, as
/// the job's leader, and the test sends the command a TERM once it has.
#[test]
fn a_job_whose_name_holds_a_line_break_is_stopped_behind_a_term() {
    ends_by_term("named", Some("a name with a line break"), 1);
}

/// The stand-in of cargo's ignored tests ends at 101 and leaves a member of its group that runs
/// on through the stop's KILL, which the world's kill swallows. The command names the job, keeps
/// its two directories and ends above 0; the member is listed as left.
#[test]
fn a_job_that_stands_behind_its_kill_is_named_and_its_directories_stay() {
    let run = run("stands", false);
    assert_eq!(run.status.code(), Some(101), "{}", run.output);
    let ours = |line: &&str| line.starts_with("check.sh: ");
    let last = run.output.lines().rfind(ours).unwrap_or_default();
    assert!(last.starts_with("check.sh: the job "), "{}", run.output);
    assert!(last.contains(" did not stop; "), "{}", run.output);
    for kept in ["/factory-runtime-check.", "/factory-runtime-tests."] {
        assert!(last.contains(kept), "{kept}: {}", run.output);
        let stays = run.left.iter().any(|left| left.contains(kept));
        assert!(stays, "{kept} went: {:?}", run.left);
    }
    assert_eq!(run.left.len(), 3, "{:?}", run.left);
}

/// The stand-in of cargo's ignored tests ends at 0 and leaves a member of its group that has
/// ended and that its parent, gone to a session of its own, never reaps. The step passes and the
/// command leaves nothing of its own; the parent, outside the job's session, is listed as left.
#[test]
fn a_job_that_leaves_an_ended_member_in_its_group_passes_its_step() {
    let mut run = run("ended", false);
    assert_eq!(run.status.code(), Some(0), "{}", run.output);
    let mut lines = run.calls.lines();
    let called = lines.find_map(|line| line.strip_prefix("the parent "));
    let parent = format!("the process {}: ", called.expect("the parent's id"));
    let left = run.left.len();
    run.left.retain(|left| !left.starts_with(&parent));
    assert_eq!(run.left.len() + 1, left, "the parent: {:?}", run.left);
    left_nothing("ended", &run, 1);
}

/// setsid's stand-in sends the TERM to the command, then 10 s or more later starts the real
/// setsid, which would start the step's program.
#[test]
fn a_term_ahead_of_a_job_s_setsid_ends_the_job_ahead_of_its_program() {
    let run = ends_by_term("setsid", None, 1);
    let started = run.calls.lines().any(|line| line.starts_with("cargo "));
    assert!(!started, "the step's program started: {}", run.calls);
}

/// pg_ctl's stand-in starts a postmaster that lays an empty record and writes its id there
/// 2 s later, and sends the command a TERM in between, marked in the calls. The bound runs from
/// the mark to the command's end, 8 s: above the cleanup's wait for the record, at most 5 s and
/// here 2 s, and the postmaster's stop behind it; under the world's `STOP_WAIT_SECONDS`, 10 s
/// ahead of the KILL, with `KILL_WAIT_SECONDS`, 5 s, behind it, that a stop would wait for a job
/// which the job table lists after the shell has reaped it, behind which the late record would
/// stand and be read.
#[test]
fn a_postmaster_that_writes_its_record_late_is_stopped() {
    let world = world("pidlate");
    let mut command = world.start("pidlate", false, &[]);
    let (calls, mark) = (world.dir.join("calls"), "the late record's TERM");
    let deadline = Instant::now() + RUN_WAIT;
    while !fs::read_to_string(&calls)
        .unwrap_or_default()
        .contains(mark)
        && command.try_wait().expect("the command's state").is_none()
        && Instant::now() < deadline
    {
        std::thread::sleep(Duration::from_millis(1));
    }
    let signalled = Instant::now();
    let _ = ends_within(&mut command, RUN_WAIT);
    let took = signalled.elapsed();
    let run = world.end(command);
    assert!(run.calls.contains(mark), "no TERM was sent: {}", run.output);
    assert_eq!(run.status.signal(), Some(15), "{}", run.output);
    left_nothing("pidlate", &run, 1);
    assert!(took < Duration::from_secs(8), "the stop took {took:?}");
}

/// mktemp's stand-in creates the entry, sends the TERM to the command and to itself together,
/// with the command's id that the command's own shell wrote ahead of its exec, and then prints
/// the name: for the tests' directory, for the scratch directory, and for the cache's staging
/// file of a fetch.
#[test]
fn a_term_between_mktemp_s_entry_and_its_name_leaves_no_entry() {
    ends_by_term("mktemp-tests", None, 1);
    ends_by_term("mktemp-scratch", None, 1);
    ends_by_term("mktemp-partial", None, 0);
}

/// The same at the scratch directory for the other two signals that the command's mktemp
/// ignores: a HUP, and an INT, which an interrupt at a terminal sends. A process that ignores a
/// signal hands that on to each process it starts, and a shell cannot trap a signal it was
/// started ignoring: so runs each job of a shell without job control for INT, the one command's
/// own tests among them, and each process under nohup for HUP. There no command under this test
/// could end by the signal, and its case is left out.
#[test]
fn a_hup_or_an_int_between_mktemp_s_entry_and_its_name_leaves_no_entry() {
    let status = fs::read_to_string("/proc/self/status").expect("this process's status");
    let ignored = status.lines().find_map(|line| line.strip_prefix("SigIgn:"));
    let ignored = ignored.expect("the signals this process ignores").trim();
    let ignored = u64::from_str_radix(ignored, 16).expect("a mask in hexadecimal");
    for (case, signal) in [("mktemp-scratch-hup", 1), ("mktemp-scratch-int", 2)] {
        if ignored & (1 << (signal - 1)) == 0 {
            ends_by(case, signal, None, 1);
        }
    }
}

/// Both test stand-ins leave a directory in their assigned `TMPDIR` to exercise cleanup on `TERM`.
#[test]
fn a_test_s_directory_goes_with_the_cleanup_behind_an_interrupt() {
    ends_by_term("testdir", Some("a test's directory"), 1);
    ends_by_term("testdir-ignored", Some("an ignored test's directory"), 1);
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

/// The word `cases` leaves out the three checks and nothing else of a run with no argument, so the
/// checks of one host and the cases of another are one whole run. Rejects a word that passes over
/// the earlier build, the list of the ignored tests or the outage's case.
#[test]
fn the_word_cases_does_all_of_a_run_but_the_three_checks() {
    let cargo = |name: &str, given: &[&str]| {
        let world = world(name);
        let command = world.start("stage", false, given);
        let run = world.end(command);
        assert_eq!(run.status.code(), Some(0), "{}", run.output);
        left_nothing(name, &run, 1);
        let steps = run.output.lines().filter(|l| l.starts_with("check.sh: "));
        let steps: Vec<_> = steps
            .map(|l| l.split(" in /").next().unwrap().to_owned())
            .collect();
        let calls = run.calls.lines().filter(|l| l.starts_with("cargo "));
        (
            steps,
            calls.map(str::to_owned).collect::<Vec<_>>(),
            run.base,
        )
    };
    let (mut steps, mut calls, base) = cargo("cases-whole", &[]);
    let (cases, called, other) = cargo("cases-word", &["cases"]);
    let checks = [
        "cargo fmt --all --check",
        "cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
        "cargo test --workspace --all-features --locked",
    ];
    for check in checks {
        let at = calls.iter().position(|call| call == check);
        calls.remove(at.unwrap_or_else(|| panic!("a whole run calls {check}: {calls:?}")));
    }
    steps.retain(|step| step != "check.sh: the three checks");
    assert_eq!(called, calls);
    let ports = |steps: Vec<String>, base: u16| -> Vec<String> {
        let of = |step: String| step.replace(&(base + 1).to_string(), "F");
        let each = steps.into_iter().map(of);
        each.map(|s| s.replace(&base.to_string(), "B")).collect()
    };
    assert_eq!(ports(cases, other), ports(steps, base));
}

/// A first word that starts with `-`, by one dash or by two, is refused as no command's name,
/// ahead of every step and of `setsid`, which would take it as an option of its own: the script
/// ends at status 1 on its one line, which holds none of the caller's words, and starts no program
/// of its steps. Rejects a seam that hands `setsid` the word, whose `--version` and `-V` end the
/// script at status 0 with no command run, and one that refuses it behind the checks, the builds
/// and the stack's start.
#[test]
fn a_command_given_whose_first_word_starts_with_a_dash_is_refused() {
    for (name, word) in [("given-option", "--version"), ("given-letter", "-V")] {
        let world = world(name);
        let command = world.start("pass", false, &[word]);
        let run = world.end(command);
        assert_eq!(run.status.code(), Some(1), "{word}: {}", run.output);
        let refusal = "check.sh: the command given starts with -, which no command's name does\n";
        assert_eq!((run.output.as_str(), run.calls.as_str()), (refusal, ""));
        left_nothing("an option given", &run, 1);
    }
}

/// The script names a command given by one label and by none of its words: with
/// `env TOKEN=s3cret` ahead of the workload's command, no line of the script's holds the value,
/// where the command passes, where it fails and where the server ends behind it, and each such line
/// says "the command given". Rejects a label made of the command's first words, which writes the
/// value into the script's error stream, and so into the log of whoever keeps it.
#[test]
fn a_command_given_stands_in_no_line_of_the_scripts_own() {
    let command = [&["env", "TOKEN=s3cret"], &GIVEN[..]].concat();
    for (case, line) in [
        ("pass", "check.sh: passed"),
        ("test", "check.sh: the command given failed"),
        (
            "server",
            "check.sh: the server ended during the command given",
        ),
    ] {
        let world = world(&format!("given-secret-{case}"));
        let started = world.start(case, false, &command);
        let run = world.end(started);
        assert_eq!(last_line(&run), line, "{case}: {}", run.output);
        assert!(!run.output.contains("s3cret"), "{case}: {}", run.output);
        let step = "check.sh: the command given on 127.0.0.1:";
        assert!(run.output.contains(step), "{case}: {}", run.output);
    }
}

/// Behind a command that failed, a server's log that is no regular file is named and not read: the
/// command lays a pipe with no writer at the log's name, or a link to a file, and fails, and the
/// script ends at the command's status with its line last, no line of the linked file and nothing
/// left. Rejects a script that reads whatever stands at the name, which waits on the pipe for
/// good, its stack with it, and one that follows a link there to a file that is no log of its own.
#[test]
fn a_log_that_is_no_regular_file_is_not_read_behind_a_command_that_failed() {
    for case in ["logpipe", "loglink"] {
        let run = run_given(case);
        assert_eq!(run.status.code(), Some(101), "{case}: {}", run.output);
        let unread = "check.sh: server.log is no regular file; its lines are not printed\n\
                      check.sh: the command given failed\n";
        assert!(run.output.ends_with(unread), "{case}: {}", run.output);
        assert!(!run.output.contains("behind the link"), "{}", run.output);
        left_nothing(case, &run, 1);
    }
}

/// The last line of the script's own in the output of `run`.
fn last_line(run: &Run) -> &str {
    let own = |line: &&str| line.starts_with("check.sh: ");
    let last = run.output.lines().rfind(own);
    last.unwrap_or_else(|| panic!("the script printed no line: {}", run.output))
}

/// Given a command, the script runs it on the stack in the place of the ignored tests, with
/// the address and the namespace they get, the server's process id, the cluster's directory and
/// the scratch directory as its temporary directory, and what a case needs for a server of its
/// own: the directory of the archive's two programs, the first of the nine ports behind the
/// stack's ten, and the cluster's port, user and password, here by its 48 hex digits' count. Its
/// status is the script's. Rejects a
/// seam that runs the ignored tests as well, one that hands the command another process id or
/// directory, one that leaves the command the caller's temporary directory, where the file
/// it leaves would stay, and one that builds an earlier commit where the variable names none.
#[test]
fn a_command_given_runs_on_the_stack_in_the_place_of_the_ignored_tests_and_leaves_nothing() {
    // A repository with an earlier commit, which no variable names.
    let world = world("given-pass");
    let commits = format!("HEAD^1 {FIRST_PARENT}\n");
    fs::write(world.dir.join("commits"), commits).expect("the commits");
    let command = world.start("pass", false, &GIVEN);
    let run = world.end(command);
    assert_eq!(run.status.code(), Some(0), "{}", run.output);
    assert_eq!(last_line(&run), "check.sh: passed");
    let earlier = ["cargo build", "earlier "].map(|call| run.calls.contains(call));
    assert_eq!(earlier, [false; 2], "{}", run.calls);
    assert!(!run.output.contains("two-build"), "{}", run.output);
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
    let own = format!(
        "for a server {scratch} {} {} check 48",
        run.base + 10,
        run.base
    );
    assert_eq!(line("for a server "), own);
    left_nothing("a command given", &run, 1);
}

/// S2 of issue 261. Given a command where the variable names an earlier commit, the script builds
/// that commit in the stage's one directory of the cache and hands the command a copy of its
/// program, in the scratch directory, and runs no ignored test; where the tree is no repository, or
/// its repository holds no commit of that name, it refuses the variable, as with no command given.
/// Rejects a stage that passes over the variable for a command, one that builds `HEAD^1` in its
/// place, one whose program the command does not get, one that builds for a command in a second
/// directory of the cache, one that names its build by another line than the documents quote, and
/// one that runs the command with no earlier build where the variable
/// is refused.
#[test]
fn a_command_given_gets_the_program_of_the_earlier_commit_that_the_variable_names() {
    let world = world("given-base");
    let commits = format!("HEAD^1 {FIRST_PARENT}\nother {OTHER}\n");
    fs::write(world.dir.join("commits"), commits).expect("the commits");
    let tmp = world.tmp.clone();
    let mut command = world.start("base-other", false, &GIVEN);
    // The stage's record of its build, read behind the command's end and ahead of the world's.
    let _ = ends_within(&mut command, RUN_WAIT);
    let recorded = fs::read_to_string(world.dir.join("cache/replay/id")).ok();
    let record = record(&world, OTHER);
    let run = world.end(command);
    assert_eq!(run.status.code(), Some(0), "{}", run.output);
    assert_eq!(last_line(&run), "check.sh: passed");
    assert_eq!(recorded, Some(record), "{}", run.output);
    // The line by which a reader tells that the run crossed the pair.
    let stage = format!("check.sh: {}", STAGE_LINE.replace("<commit>", OTHER));
    let crossed = run.output.lines().any(|line| line == stage);
    assert!(crossed, "no line {stage}: {}", run.output);
    let built = format!("check.sh: the earlier build of {OTHER} took ");
    let named = run.output.lines().any(|line| line.starts_with(&built));
    assert!(named, "{}", run.output);
    // The program holds the names of the files of the tree it was built from.
    let handed = run.calls.lines().find_map(|l| l.strip_prefix("earlier "));
    let (program, words) = handed.and_then(|l| l.split_once(": ")).expect(&run.calls);
    assert_eq!(words, format!("commit of-{OTHER}"), "{}", run.calls);
    assert!(Path::new(program).starts_with(&tmp), "{program}");
    assert!(!run.calls.contains("not executable"), "{}", run.calls);
    assert!(
        !run.calls.contains("--ignored --show-output"),
        "{}",
        run.calls
    );
    // The archive, the stage's directory and its lock.
    left_nothing("a command given with the base named", &run, 3);

    // The variable's two refusals: in a tree that is no repository, and in one whose commits hold
    // none of its name.
    let refusals = [
        (
            "replay-base",
            None,
            "is set, and the tree is the top level of no repository",
        ),
        (
            "base-missing",
            Some(format!("HEAD^1 {FIRST_PARENT}\n")),
            "names no commit: missing",
        ),
    ];
    for (case, commits, refusal) in refusals {
        let world = crate::world(&format!("given-{case}"));
        if let Some(commits) = commits {
            fs::write(world.dir.join("commits"), commits).expect("the commits");
        }
        let command = world.start(case, false, &GIVEN);
        let refused = world.end(command);
        assert_eq!(refused.status.code(), Some(1), "{}", refused.output);
        let line = format!("check.sh: FACTORY_RUNTIME_REPLAY_BASE {refusal}");
        assert_eq!(last_line(&refused), line);
        assert!(!refused.calls.contains("cargo bench"), "{}", refused.calls);
    }
}

/// Given a command, the script runs it in the place of the outage's case as well: no call of the
/// case's exact name stands behind the command, the case's stand-in marks no TMPDIR, and the
/// cluster is started once. Rejects a seam that runs the outage's step behind a command given,
/// whose stand-in stops and starts the cluster a second time.
#[test]
fn a_command_given_runs_in_the_place_of_the_outage_s_case_as_well() {
    let world = world("given-outage");
    let command = world.start("pass", false, &GIVEN);
    let run = world.end(command);
    assert_eq!(run.status.code(), Some(0), "{}", run.output);
    assert_eq!(last_line(&run), "check.sh: passed");
    assert!(
        !run.calls.contains("--exact --show-output"),
        "{}",
        run.calls
    );
    assert!(!run.calls.contains("the outage's TMPDIR "), "{}", run.calls);
    let starts = run
        .calls
        .lines()
        .filter(|l| l.starts_with("pg_ctl -D ") && l.ends_with(" start"));
    assert_eq!(starts.count(), 1, "{}", run.calls);
    assert!(
        !run.output.contains("the outage's case alone"),
        "{}",
        run.output
    );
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
        ("test", 101, "the command given failed"),
        ("server", 1, "the server ended during the command given"),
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
/// on the error stream, the case's output, whether the file under the case's mount stands, and
/// unmounts it ahead of the namespace's end.
#[rustfmt::skip]
const IN_A_NAMESPACE: [&str; 7] = ["--user", "--map-root-user", "--mount", "bash", "-c", r#"
bash "$@"; status=$? mount=$(echo "$TMPDIR"/*/m)
[ ! -f "$mount/f" ] || echo "the file under the mount stands" >&2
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
    // A list clears a directory, at status 0, only where it reads and names no mount there: a
    // list with no line, one whose line is cut ahead of its mount point or behind the blank
    // ahead of it, one with two blanks ahead of a mount point there, and a mount below the
    // root in a list with no line of the root give status 1 each. Rejects a reading that takes a
    // list it could not read as one with no mount, one that takes an empty fifth field as a
    // mount point elsewhere, and one that looks below the root for a name of two slashes.
    for (at, list, named) in &lists {
        fs::create_dir_all(at).expect("the directory");
        let status = (*named != Some(false)) as i32;
        assert_eq!(named_as(at, list), Some(status), "{at} in\n{list:?}");
    }
    let (at, list) = (format!("/{}", lists[1].0), &lists[1].1);
    assert_eq!(named_as(&at, list), Some(1), "{at} in\n{list}");
    // A mount at a directory of two leading slashes, and at one whose name ends in a line's end,
    // which the list writes \012: by hand, status 1 each. Rejects a name read less its last byte.
    let ended = lists[0].1.replace("/d rw", "/d\\012 rw");
    let [slashes, end] = [format!("/{}", lists[0].0), format!("{}\n", lists[0].0)];
    for (at, list) in [(slashes, &lists[0].1), (end, &ended)] {
        fs::create_dir_all(&at).expect("the directory");
        assert_eq!(named_as(&at, list), Some(1), "{at:?} in\n{list}");
    }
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

// The cases of the repairs of issue 112's rows and of one row of issue 70. Each expects the
// failure that its row states, and fails on the tree ahead of its repair.

/// The guard on `/proc` reads the row NSpid of the shell's status, which lists the shell's id in
/// the pid namespace of the mount and then in each namespace below it, a row that Linux writes
/// since 4.1. The world's read answers it with two ids, the shell's number in an ancestor's
/// namespace and in its own, the same in both, as a mount of the ancestor's namespace gives where
/// the numbers coincide, and with no such row, as an older kernel gives: the command ends at
/// status 1 on the guard's line, ahead of its first job, with no call. Rejects a guard that
/// compares the id of `/proc/self/stat` with the shell's, or either id of the row alone.
#[test]
fn a_proc_of_another_namespace_or_with_no_nspid_row_ends_the_command_ahead_of_its_jobs() {
    for case in ["nspid-two", "nspid-none"] {
        let run = run(case, false);
        let line = "/proc is not of this shell's pid namespace";
        ends_on(case, &run, 1, line, false, 1);
        assert!(run.calls.is_empty(), "{case}: {}", run.calls);
    }
}

/// A status whose last bytes are the row's key and the shell's id, with no line end, can have lost
/// the row's further ids: the command ends at status 1 on the guard's line, ahead of its first
/// job, with no call. Rejects a guard that takes what a failed read left for a whole row.
#[test]
fn a_status_cut_short_at_the_shell_s_id_ends_the_command_ahead_of_its_jobs() {
    let run = run("nspid-cut", false);
    let line = "/proc is not of this shell's pid namespace";
    ends_on("nspid-cut", &run, 1, line, false, 1);
    assert!(run.calls.is_empty(), "{}", run.calls);
}

/// The head of the next two cases: a stop's wait of 1 s, and a process that leads a group of its
/// own with a second member and is no child of the shell, whose id stands in `other`. Its parent
/// is a child of the shell that waits for it, so an ended leader leaves its id on every host, also
/// on one whose first process reaps no adopted child.
const OTHER_LEADER: &str = r#"
STOP_WAIT_SECONDS=1
(setsid sh -c 'echo $$ >other; sleep 600 & exec sleep 600' & wait) >/dev/null 2>&1 &
until [ -s other ] && read -r other <other && kill -0 -- "-$other" 2>/dev/null; do sleep 0.05; done
"#;

/// A job that has ended and been reaped leaves its id, and the shell's first read of the job's
/// start can read the record of the process that took the id. The world's read hands that read
/// the record of a group's leader that is no child of the shell; the job then ends, and its id
/// stands for the leader's: spawn records no start, a start of `-`, and the stop of the job sends
/// the leader nothing; once the leader has ended, the stop sends its group nothing either. A child
/// of the shell still has its start taken. Rejects a spawn that takes the start of a process whose
/// parent is not the shell, with which the stop takes the leader for the job and ends its group;
/// one that leaves the start empty, with which the stop takes the group of the ended leader for
/// the job's; and one that takes no start at all.
#[test]
fn a_spawn_handed_a_process_that_is_no_child_records_no_start_and_the_stop_spares_it() {
    const HANDED: &str = r#"
spawn mine sleep 0.2
[[ ! $mine_start =~ ^[0-9]+$ ]] || echo "a child's start"
wait "$mine"
read() {
    if [ -n "${handed:-}" ]; then
        handed=
        builtin read "$@" </proc/"$other"/stat
        return
    fi
    builtin read "$@"
}
handed=1
spawn job sleep 0.2
[ "$job_start" != - ] || echo "no start"
wait "$job"
job=$other
stop "$job" "-$job" "$job_start"
! kill -0 "$other" 2>/dev/null || echo "the other process runs on"
kill -KILL "$other"
while kill -0 "$other" 2>/dev/null; do sleep 0.05; done
stop "$job" "-$job" "$job_start"
! kill -0 -- "-$other" 2>/dev/null || echo "its group runs on"
kill -KILL -- "-$other" 2>/dev/null || true
"#;
    let (_, output, _) = behind_the_head("handed", &format!("{OTHER_LEADER}{HANDED}"));
    assert_eq!(
        output,
        "a child's start\nno start\nthe other process runs on\nits group runs on\n"
    );
}

/// A record that cannot be read, as under a `/proc` mounted with `hidepid` that hides a process
/// the caller may still signal, such as a set-user-id program it started, was taken for no
/// process at the id, and the stop then signalled the group of the process that held it.
/// Here the id names a group's leader whose start is not the job's, and the world's read fails
/// each read of a process's record, and marks that it did: a signal 0 finds a process at the id,
/// and the stop sends it nothing. Rejects an ownership check that takes a record it cannot read
/// for no process, and a world whose read hides no record, on which the case would judge nothing.
#[test]
fn a_process_whose_record_is_hidden_and_whose_start_is_another_s_runs_on_behind_a_stop() {
    const HIDDEN: &str = r#"
start_of "$other" start
read() {
    [ "${*: -1}" != stat ] || { hidden=1; stat=; return 1; }
    builtin read "$@"
}
stop "$other" "-$other" "$((start + 1))"
[ -z "${hidden:-}" ] || echo "a record was hidden"
! kill -0 "$other" 2>/dev/null || echo "the process runs on"
kill -KILL -- "-$other" 2>/dev/null || true
"#;
    let (_, output, _) = behind_the_head("hidden", &format!("{OTHER_LEADER}{HIDDEN}"));
    assert_eq!(output, "a record was hidden\nthe process runs on\n");
}

/// A record that cannot be read at the spawn leaves the job's start empty, not the `-` of a
/// process that is no child, and an empty start takes a running child: the world's read fails
/// the spawn's read of the record alone, and the stop ends the job. Rejects a spawn that records
/// `-` for a start it could not read, with which the stop sends the job nothing.
#[test]
fn a_job_whose_start_could_not_be_read_at_its_spawn_is_stopped_as_a_running_child() {
    const UNREAD: &str = r#"
STOP_WAIT_SECONDS=1
read() {
    if [ -n "${unread:-}" ] && [ "${*: -1}" = stat ]; then
        unread=
        stat=
        return 1
    fi
    builtin read "$@"
}
unread=1
spawn job setsid sleep 600
[ -n "$unread$job_start" ] || echo "the start is empty"
stop "$job" "-$job" "$job_start"
kill -0 "$job" 2>/dev/null || echo "the stop ended the job"
kill -KILL "$job" 2>/dev/null || true
"#;
    let (_, output, _) = behind_the_head("unread", UNREAD);
    assert_eq!(output, "the start is empty\nthe stop ended the job\n");
}

/// The stand-in of `pg_ctl start` writes a record whose first line is no process id: the cleanup
/// cannot tell the cluster stopped, so it tries its stops, the fast one and behind its failure
/// the immediate one, keeps the scratch directory with its line and ends the command at status 1.
/// Rejects a cleanup that reads such a record as a stopped cluster and removes the directory
/// under the postmaster, and one that tries no second stop behind a first that failed.
#[test]
fn a_postmaster_pid_whose_first_line_is_no_process_id_keeps_the_scratch_directory() {
    let run = run("pidword", false);
    assert_eq!(run.status.code(), Some(1), "{}", run.output);
    ends_with_line("pidword", &run, "did not stop; its directory stays");
    // The cleanup's two stops are the last calls of pg_ctl, behind the outage's stop.
    let pg_ctl = |line: &&str| line.starts_with("pg_ctl -D ");
    let mut last = run.calls.lines().filter(pg_ctl).rev();
    let (second, first) = (last.next(), last.next());
    let fast = first.is_some_and(|line| line.ends_with(" -m fast -w stop"));
    let immediate = second.is_some_and(|line| line.ends_with(" -m immediate -w stop"));
    assert!(fast && immediate, "{}", run.calls);
    let scratch = |left: &String| left.contains("/factory-runtime-check.");
    assert!(run.left.iter().any(scratch), "{:?}", run.left);
}

/// The cleanup's reading of a postmaster's record, the function `postmaster_running` as it stands
/// in the script, over records laid by hand in a directory that stands for the cluster's. A
/// record that holds bytes and whose first line is no process id, or cannot be read, is a cluster
/// that runs; an empty or absent record is a stopped one; and an id names the cluster's
/// postmaster where its process works in that directory. A postmaster writes its id on the first
/// of several lines, and the rows with an id hold such lines behind it. Rejects a reading that
/// takes an empty first line, a 0, digits with a tail or a line that cannot be read for a stopped
/// cluster; one that takes an empty record for a cluster that runs; one that reads the record
/// whole; and one that takes an id whose holder works elsewhere for the cluster's.
#[test]
fn the_cleanup_reads_a_postmaster_s_record_by_its_first_line_and_its_process_s_directory() {
    let script = fs::read_to_string(common::tree().join("check.sh")).expect("check.sh");
    let start = script
        .find("\npostmaster_running() {\n")
        .expect("the function");
    let end = start + script[start..].find("\n}\n").expect("its end") + 3;
    let dir = common::TempDir::new();
    let cluster = fs::canonicalize(dir.path()).expect("the cluster's directory");
    let mut inside = Command::new("sleep");
    inside
        .arg("600")
        .current_dir(&cluster)
        .stdout(Stdio::null());
    let mut inside = inside
        .spawn()
        .expect("a process in the cluster's directory");
    let mut ended = Command::new("true").spawn().expect("a process");
    ended.wait().expect("the process ends");
    let (inside_id, gone, own) = (inside.id(), ended.id(), std::process::id());
    let rest = "/the/data/directory\n1766361600\n5432\n/tmp\n127.0.0.1\n  1234567  0\nready   \n";
    let record = |first: String| Some(format!("{first}\n{rest}"));
    // The record's bytes, where one stands; whether the read of its first line fails; and the
    // function's status, 0 for a cluster that runs.
    #[rustfmt::skip]
    let rows = [
        ("no record", None, false, 1),
        ("an empty record", Some(String::new()), false, 1),
        ("a word", record(format!("x{inside_id}")), false, 0),
        ("an empty first line", record(String::new()), false, 0),
        ("a 0", record("0".into()), false, 0),
        ("digits with a tail", record(format!("{inside_id}x")), false, 0),
        ("a line that cannot be read", record(inside_id.to_string()), true, 0),
        ("the id of a process in the directory", record(inside_id.to_string()), false, 0),
        ("the id of a process elsewhere", record(own.to_string()), false, 1),
        ("an id that no process holds", record(gone.to_string()), false, 1),
    ];
    let read = rows.map(|(row, record, unread, expected)| {
        let path = cluster.join("postmaster.pid");
        let _ = fs::remove_file(&path);
        if let Some(record) = record {
            fs::write(&path, record).expect("the record");
        }
        // The row's head stands in for a read that fails, as on an error of the disk.
        let head = if unread { "head() { return 1; }" } else { "" };
        let reading = format!("{head}{}postmaster_running", &script[start..end]);
        let mut shell = Command::new("bash");
        shell.args(["-c", &reading]).env("cluster", &cluster);
        (row, shell.status().expect("bash runs").code(), expected)
    });
    let _ = inside.kill();
    let _ = inside.wait();
    for (row, status, expected) in read {
        assert_eq!(status, Some(expected), "{row}");
    }
}

/// The waits read the clock `now_hundredths`. Where they read `now`, of whole seconds, two reads
/// inside one second were one, and a wait could end up to a second short of its interval. The case
/// reads first just behind a second's edge, by the kernel's clock of `/proc/uptime`, and again
/// 0.3 s later, inside that second: the two reads differ. Rejects a waits' clock of whole seconds.
#[test]
fn two_reads_of_the_waits_clock_0_3_seconds_apart_differ() {
    const READS: &str = r#"
read -r up _ </proc/uptime
edge=${up%.*}
until read -r up _ </proc/uptime && [ "${up%.*}" != "$edge" ]; do :; done
first=$(now_hundredths)
sleep 0.3
[ "$(now_hundredths)" = "$first" ] || echo "the two reads differ"
"#;
    let (_, output, _) = behind_the_head("now", READS);
    assert_eq!(output, "the two reads differ\n");
}

/// The stop of a job that ignores its TERM sends the KILL once `STOP_WAIT_SECONDS`, here 1 s,
/// have passed, by the kernel's clock of `/proc/uptime`, read around the stop by a world's kill
/// that marks the KILL. The stop starts past the middle of a second, where whole seconds would
/// end its wait at the next second's edge. The stop probes each half second, so the KILL comes
/// within that of the wait's end, and the case takes it within a second. The stop's own clock is
/// the kernel's set ahead by the world's read, so that its count gains a digit half a second into
/// the wait, beside a second field that runs sixteen times as fast, as the idle time of sixteen
/// processors does. Rejects a stop's deadline of whole seconds, one that counts the wait in
/// hundredths without its factor of 100, one that stands a second or more behind the wait, one
/// that is compared with the clock as text, and a clock read from the idle time.
#[test]
fn a_stop_sends_the_kill_once_its_whole_wait_has_passed() {
    const WAITS: &str = r#"
STOP_WAIT_SECONDS=1
KILL_WAIT_SECONDS=1
spawn job setsid sh -c 'trap "" TERM; : >ignoring; exec sleep 600'
until [ -e ignoring ]; do sleep 0.05; done
kill() {
    [ "$1" != -KILL ] || { builtin read -r up _ </proc/uptime; killed=${up/./}; }
    builtin kill "$@"
}
until builtin read -r up _ </proc/uptime && hundredths=${up#*.} &&
    [ "${hundredths#0}" -ge 55 ] && [ "${hundredths#0}" -lt 90 ]; do :; done
started=${up/./}
ahead=$((10 ** ${#started} - 50 - 10#$started))
read() {
    [ "${FUNCNAME[1]-}" = now_hundredths ] || { builtin read "$@"; return; }
    local at
    builtin read -r at _ || return
    at=$((10#${at/./} + ahead))
    : >set-ahead
    builtin read "$@" <<<"$((at / 100)).$((at % 100 / 10))$((at % 10)) $((at * 16 / 100)).00"
}
# The shell's word on the job that the KILL ends goes where the output does not.
exec 2>/dev/null
stop "$job" "-$job" "$job_start"
[ -e set-ahead ] || echo "the stop read no clock of the world's"
[ $((10#$killed - 10#$started)) -lt 100 ] || echo "the KILL came behind the whole wait"
[ $((10#$killed - 10#$started)) -ge 200 ] || echo "and within a second of its end"
"#;
    let (_, output, _) = behind_the_head("waits", WAITS);
    assert_eq!(
        output,
        "the KILL came behind the whole wait\nand within a second of its end\n"
    );
}

/// Under a wait of 2 s the server's stand-in opens its ports 0.6 s late and answers 1.6 s late,
/// so the first probe that succeeds ends behind the deadline: the command ends at status 1 on the
/// wait's line, no sooner than the wait, and leaves nothing. Rejects a readiness loop that reads
/// the clock behind a failed probe alone, which takes the late success for a frontend that
/// serves, and a deadline that counts the wait in hundredths without its factor of 100.
#[test]
fn a_frontend_that_answers_behind_the_deadline_did_not_serve() {
    let started = Instant::now();
    let run = run("late", false);
    let took = started.elapsed();
    assert_eq!(run.status.code(), Some(1), "{}", run.output);
    ends_with_line("late", &run, "the frontend did not serve in 2s");
    assert!(took >= Duration::from_secs(2), "it gave up after {took:?}");
    left_nothing("late", &run, 1);
}

/// The passing sibling of the case above, by the world's clock: under the same wait of 2 s the
/// world's read answers each read of the clock behind the wait's first with 1.99 s more than the
/// first, so the probe that succeeds is read 1.99 s into the wait, inside it by a hundredth: the
/// frontend serves, and the command passes and leaves nothing. Rejects a clock of whole seconds,
/// which reads 1.99 s into the wait as the wait's end behind a probe that failed, and a deadline
/// that stands a hundredth of a second or more short of the wait: one that counts the wait in
/// hundredths without its factor of 100, and one that gives the frontend up a second or half a
/// second early.
#[test]
fn a_frontend_that_serves_1_99_seconds_into_a_wait_of_2_seconds_is_served() {
    let run = run("clock", false);
    assert_eq!(run.status.code(), Some(0), "{}", run.output);
    assert_eq!(last_line(&run), "check.sh: passed");
    let read = run
        .calls
        .contains("the clock stands 1.99 s into the wait\n");
    assert!(read, "the wait read no clock of the world's: {}", run.calls);
    left_nothing("clock", &run, 1);
}

/// The stand-in of `awk` fails the stop's scan of the host's records once the ignored tests have
/// run, so no scan behind their job tells whether a member of its session stands: the command
/// names the job, keeps its two directories and ends above 0. Rejects a scan that reads a failed
/// awk as no member, with which the step passes and the directories go.
#[test]
fn a_stop_whose_scan_keeps_failing_names_the_job_and_keeps_both_directories() {
    let run = run("scan", false);
    assert_eq!(run.status.code(), Some(1), "{}", run.output);
    let last = last_line(&run);
    assert!(last.starts_with("check.sh: the job "), "{}", run.output);
    assert!(last.contains(" did not stop; "), "{}", run.output);
    for kept in ["/factory-runtime-check.", "/factory-runtime-tests."] {
        assert!(last.contains(kept), "{kept}: {}", run.output);
        let stays = run.left.iter().any(|left| left.contains(kept));
        assert!(stays, "{kept} went: {:?}", run.left);
    }
    assert_eq!(run.left.len(), 2, "{:?}", run.left);
}

/// The passing sibling of the case above: the stand-in of `awk` fails the first scan behind the
/// ignored tests alone, and marks it in the calls. The stop's next probe scans again and finds
/// no member, so the command passes and leaves nothing. Rejects a stop that a first failed scan
/// ends above 0, with no second scan.
#[test]
fn a_stop_whose_scan_fails_once_scans_again_and_the_command_passes() {
    let run = run("scan-once", false);
    assert_eq!(run.status.code(), Some(0), "{}", run.output);
    assert_eq!(last_line(&run), "check.sh: passed");
    let failed = run.calls.contains("\na scan failed\n");
    assert!(failed, "no scan failed: {}", run.calls);
    left_nothing("scan-once", &run, 1);
}

/// The scan itself, the function `members_of` behind the head of `check.sh`, on a process that
/// leads a session of its own. A `grep` that ends at 2 behind its lines, as where a process's
/// record goes during the scan, leaves the scan whole: the member is read, here from a list that
/// holds its record alone. An `awk` that prints the member and fails tells that a member stands
/// and leaves none to signal. Rejects a scan that a `grep` above 0 fails, with which a healthy
/// stop ends as a job that did not stop, and a failed scan that hands the stop members to signal:
/// those of the scan before it, or what its `awk` printed.
#[test]
fn a_scan_reads_past_grep_s_status_and_a_failed_one_leaves_no_member_to_signal() {
    const SCANS: &str = r#"
setsid sleep 600 >/dev/null 2>&1 &
holder=$!
until kill -0 -- "-$holder" 2>/dev/null; do sleep 0.05; done
grep() { command grep -aH '' "/proc/$holder/stat"; return 2; }
members_of "$holder" && [ "${members[*]}" = "$holder" ] &&
    echo "behind grep's 2 the member is read"
awk() { echo "$holder"; return 2; }
members_of "$holder" && [ "${#members[@]}" -eq 0 ] &&
    echo "behind awk's failure a member stands"
kill "$holder"
"#;
    let (_, output, _) = behind_the_head("scans", SCANS);
    assert_eq!(
        output,
        "behind grep's 2 the member is read\nbehind awk's failure a member stands\n"
    );
}

/// A scan whose list the shell cannot read, behind a scan that found the member. The world's read
/// refuses the list and leaves the array as it was, as the shell does where it cannot make the
/// here-string. The stop tells that the job stands and signals no process that the scan before it
/// found; once the list is read again, the stop ends the job. Rejects a scan that keeps the
/// members of the one before it, with which the stop's TERM reaches the process, one that reads a
/// refused list as no member, and one that takes each list for a refused one.
#[test]
fn a_scan_whose_list_cannot_be_read_signals_no_member_of_the_scan_before_it() {
    const REFUSED: &str = r#"
STOP_WAIT_SECONDS=1
KILL_WAIT_SECONDS=1
setsid sleep 600 >/dev/null 2>&1 &
holder=$!
until kill -0 -- "-$holder" 2>/dev/null; do sleep 0.05; done
start_of "$holder" start
members_of "$holder" && [ "${members[*]}" = "$holder" ] && echo "a scan finds the process"
read() {
    [ -z "$refused" ] || [ "${*: -1}" != members ] || return 1
    builtin read "$@"
}
refused=1
stop "$holder" session "$start" || echo "behind refused lists the job stands"
! kill -0 "$holder" 2>/dev/null || echo "and no signal reached the process"
refused=
stop "$holder" session "$start" && ! kill -0 "$holder" 2>/dev/null && echo "a list read ends it"
kill -KILL "$holder" 2>/dev/null || true
"#;
    let (_, output, _) = behind_the_head("unread-list", REFUSED);
    assert_eq!(
        output,
        "a scan finds the process\nbehind refused lists the job stands\n\
         and no signal reached the process\na list read ends it\n"
    );
}

/// A record cut inside its session's id, whose digits so far are the job's id. The world's grep
/// gives the job's own record as the kernel holds it and, behind it, the record of a process in a
/// session of its own, cut where the kernel's line would go on with the id's further digits: the
/// stop ends the job and sends that process nothing. Rejects a scan that compares the last field
/// that a record holds, which can lack digits, and one that passes the job's whole record over.
#[test]
fn a_record_cut_inside_its_session_s_id_is_no_member_and_its_process_gets_no_signal() {
    const CUT: &str = r#"
STOP_WAIT_SECONDS=1
KILL_WAIT_SECONDS=1
setsid sleep 600 >/dev/null 2>&1 &
holder=$!
setsid sleep 600 >/dev/null 2>&1 &
other=$!
until kill -0 -- "-$holder" && kill -0 -- "-$other"; do sleep 0.05; done 2>/dev/null
start_of "$holder" start
grep() {
    command grep -aH '' "/proc/$holder/stat"
    echo "/proc/$other/stat:$other (sleep) S $$ $other $holder"
}
stop "$holder" session "$start" || true
kill -0 "$holder" 2>/dev/null || echo "the stop ends the job"
! kill -0 "$other" 2>/dev/null || echo "the process of the cut record runs on"
kill "$holder" "$other" 2>/dev/null || true
"#;
    let (_, output, _) = behind_the_head("cut", CUT);
    assert_eq!(
        output,
        "the stop ends the job\nthe process of the cut record runs on\n"
    );
}

/// A record cut inside its start, whose digits so far are the job's start. The id names a group's
/// leader that is not the job and that started later, at a time that begins with those digits, and
/// the world's read cuts its record there: the stop sends it nothing. Read whole, the record holds
/// the leader to its own start, by which the stop ends it. Rejects a reader that takes a record's
/// last field for a whole start, and one that takes no record for a whole one.
#[test]
fn a_record_cut_inside_its_start_is_not_the_job_s_and_its_process_gets_no_signal() {
    const CUT: &str = r#"
start_of "$other" whole
job_start=${whole%?}
read() {
    [ "${*: -1}" = stat ] || { builtin read "$@"; return; }
    builtin read "$@" || true
    stat="${stat%% "$whole" *} $job_start" cut=1
}
stop "$other" "-$other" "$job_start" || true
[ -z "${cut:-}" ] || echo "a record was cut"
! kill -0 "$other" 2>/dev/null || echo "the process runs on"
unset -f read
stop "$other" "-$other" "$whole" || true
kill -0 "$other" 2>/dev/null || echo "its own start: the stop ends it"
kill -KILL -- "-$other" 2>/dev/null || true
"#;
    let (_, output, _) = behind_the_head("cut-start", &format!("{OTHER_LEADER}{CUT}"));
    assert_eq!(
        output,
        "a record was cut\nthe process runs on\nits own start: the stop ends it\n"
    );
}

/// A record of the twenty fields that end at its start, of an id that the shell's job table lists.
/// The table can still list a job that the shell has reaped, whose id another process can hold: the
/// world's read cuts each record behind its start, and a stop given a start that is not the
/// record's sends the process nothing, while the record's own start still names a running job. Read
/// whole, by its own start, the stop ends it. Rejects a `running` that takes a record of twenty
/// fields for one whose start could not be read, which is any start's, and one that takes it for
/// no job.
#[test]
fn a_listed_job_s_record_of_twenty_fields_is_held_to_its_start_and_another_s_gets_no_signal() {
    const LISTED: &str = r#"
sleep 600 >/dev/null 2>&1 &
child=$!
start_of "$child" whole
earlier=$((whole - 1))
read() {
    [ "${*: -1}" = stat ] || { builtin read "$@"; return; }
    builtin read "$@" || true
    stat="${stat%% "$whole" *} $whole" cut=$(wc -w <<<"${stat##*) }")
}
[ "$(jobs -pr)" != "$child" ] || echo "the job table lists the process"
running "$child" "$earlier" || echo "by another start it is no running job"
stop "$child" "$child" "$earlier" || true
echo "a record was cut to ${cut:-no} fields"
! kill -0 "$child" 2>/dev/null || echo "the process runs on"
! running "$child" "$whole" || echo "by its own start it is a running job"
unset -f read
stop "$child" "$child" "$whole" || true
kill -0 "$child" 2>/dev/null || echo "read whole, by its own start, the stop ends it"
kill -KILL %1 2>/dev/null || true
"#;
    let (_, output, _) = behind_the_head("listed", LISTED);
    assert_eq!(
        output,
        "the job table lists the process\nby another start it is no running job\n\
         a record was cut to 20 fields\nthe process runs on\n\
         by its own start it is a running job\nread whole, by its own start, the stop ends it\n"
    );
}

/// The stand-in of `sync` ends at 0 for every operand and takes no option, as a `sync` older than
/// GNU coreutils 8.24 does with its operand unread: the command ends at status 1 at the
/// prerequisites, ahead of every build, with no argument and with the word `stack`. Rejects a
/// step 2 that asks for a `sync` on the `PATH` alone, one that passes the probe over with the
/// word `stack`, and a probe by an option, which such a `sync` refuses whatever its operand.
#[test]
fn a_sync_that_passes_a_file_that_does_not_stand_is_refused_at_the_prerequisites() {
    let line = "sync ends at 0 for a file that does not stand; sync FILE asks for GNU coreutils \
                8.24 or later";
    // With no argument, and with the word `stack`, which serves the stack of the example.
    let given: [&[&str]; 2] = [&[], &["stack"]];
    for given in given {
        let world = world("sync");
        let command = world.start("sync", false, given);
        let run = world.end(command);
        ends_on("sync", &run, 1, line, false, 1);
        assert!(!run.calls.contains("cargo "), "{}", run.calls);
    }
}
